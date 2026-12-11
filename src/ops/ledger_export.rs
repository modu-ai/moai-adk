//! `ledger-export` (SPEC-20261202-ledger-git-export): commits the ledger's events, one JSON
//! file per event, onto the dedicated hidden ref `refs/moai/ledger` of the repository of the
//! current directory.
//!
//! The ledger lives under the HOME state root and is read read-only through
//! `moai_cli::ledger`; a run never writes the HOME state. The git side is the git binary
//! alone (`rev-parse`, `ls-tree`, `hash-object`, `mktree`, `commit-tree`, one `update-ref`
//! compare-and-swap): no git library, no checkout, no index and no working-tree write. The
//! ref moves forward only: if it moved while the command ran, the command rereads it,
//! recomputes and retries, and after three conflicts it refuses without moving the ref
//! backwards. An event whose record holds a word with the shape of a secret (the same word
//! screen the card text applies at write time), this machine's HOME path or a session-id
//! shape refuses the whole export before anything is written, naming those event keys.

use moai_cli::ledger::EventRow;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Commit the ledger events to the repository's ledger ref
///
/// Run inside a git work tree: every event that is not on the ref yet is committed there as
/// one JSON file named `<event_id>-<event key>-<first 12 hex of the payload hash>.json`,
/// holding the event's full record (`event_id`, `event_key`, `at`, `actor`, `card_id`,
/// `kind`, `payload`). Files the ref already holds are never written again; they are
/// reported as already exported. The ledger is read read-only and the HOME state is never
/// written. See the ref with `git for-each-ref refs/moai`.
#[derive(clap::Args)]
pub struct Args {
    /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
    #[arg(long)]
    home: Option<PathBuf>,
}

pub const OPERATION: &str = "ledger.export";

/// The ref the export commits to: outside `refs/heads`, so `git branch` never lists it.
const REF: &str = "refs/moai/ledger";

/// The old value `git update-ref` verifies when a ref must come into being: the zero object
/// id makes the first export a compare-and-swap on the ref's absence too.
const ZERO_OID: &str = "0000000000000000000000000000000000000000";

/// Conflicts the export tolerates before it refuses: the value `git update-ref` found
/// differs from the one this run read, three attempts in a row.
const MAX_CONFLICTS: usize = 3;

/// One event ready for export: its record as JSON text and its file name by the rule.
struct Export {
    /// The event key, as the answer names exported and offending events.
    key: String,
    /// `<event_id>-<sanitized event key>-<first 12 hex of the payload sha256>.json`. The
    /// event id makes the name unique, so the same payload twice is still two files.
    name: String,
    /// The record: exactly the event table's fields, with the payload kept as the stored
    /// JSON value. This text is what is hashed, written and screened.
    text: String,
}

pub fn run(args: Args) -> Result<Value, String> {
    // Outside a git work tree nothing is read and nothing is written.
    let cwd = std::env::current_dir()
        .map_err(|e| format!("ledger blocked: the working folder is unavailable: {e}"))?;
    inside_work_tree(&cwd)?;
    let home = moai_cli::ledger::command::resolve_home(args.home)?;
    // The ledger connection is opened read-only and dropped before any git child runs.
    let ledgers = read_ledgers(&home)?;
    export(&cwd, &home, ledgers)
}

/// REQ: the repository of the current directory is found by git itself; a folder outside a
/// git work tree refuses before anything is read.
fn inside_work_tree(cwd: &Path) -> Result<(), String> {
    match git_text(cwd, &["rev-parse", "--show-toplevel"]) {
        Ok(top) if !top.is_empty() => Ok(()),
        _ => Err(
            "ledger blocked: the current folder is not inside a git work tree; run the export \
             inside the repository the events belong to"
                .into(),
        ),
    }
}

/// Every registered ledger under the HOME state root, read-only: for each project folder
/// there, its events in `event_id` order. A project folder without a ledger file is skipped
/// (the ledger is absent for it); any other open failure refuses. The connections are
/// dropped here, so no ledger handle is held while the git side runs.
fn read_ledgers(home: &Path) -> Result<Vec<(String, Vec<EventRow>)>, String> {
    let root = moai_cli::home_workdir::projects_root(home);
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(moai_cli::ledger::LedgerError::Absent.to_string());
        }
        Err(e) => {
            return Err(format!(
                "ledger blocked: {} could not be read: {e}",
                root.display()
            ))
        }
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut out = Vec::new();
    for id in names {
        match moai_cli::ledger::open_read_only(home, &id) {
            Ok(ledger) => {
                let events = ledger.all_events().map_err(|e| e.to_string())?;
                out.push((id, events));
            }
            // A project folder without its ledger file holds nothing to export.
            Err(moai_cli::ledger::LedgerError::Absent) => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    if out.is_empty() {
        return Err(moai_cli::ledger::LedgerError::Absent.to_string());
    }
    Ok(out)
}

/// The export loop: read the ref, read the exported set, screen and write what is missing,
/// and move the ref by one compare-and-swap. A lost swap rereads and retries; three lost
/// swaps refuse without moving the ref backwards.
fn export(cwd: &Path, home: &Path, ledgers: Vec<(String, Vec<EventRow>)>) -> Result<Value, String> {
    let mut projects = Vec::new();
    let mut events: Vec<Export> = Vec::new();
    for (id, rows) in ledgers {
        projects.push(json!(id));
        for row in rows {
            events.push(Export {
                key: row.event_key.clone(),
                name: file_name(&row),
                text: record_text(&row)?,
            });
        }
    }
    // The needle for the HOME screen: the literal HOME folder this ledger lives under.
    let home_path = home.to_string_lossy().into_owned();

    let mut conflicts = 0usize;
    loop {
        if conflicts >= MAX_CONFLICTS {
            return Err(
                "ledger blocked: the ref moved on three consecutive attempts; nothing was \
                 written and the ref was not moved backwards"
                    .into(),
            );
        }
        let old = read_ref(cwd)?;
        pause_after_read();
        // The exported set: the file names the ref's tree already holds (empty while the
        // ref does not exist). A retry recomputes it from the ref as it is now. Every file
        // the ref already holds is reported as already exported and never written again:
        // this ledger's events among them are named by their key, a file another writer
        // left there by its file name, the only handle this command has for it.
        let exported_names = match old.as_deref() {
            Some(commit) => ls_tree_names(cwd, commit)?,
            None => Vec::new(),
        };
        let already_keys: Vec<String> = exported_names
            .iter()
            .map(|name| {
                events
                    .iter()
                    .find(|other| other.name == *name)
                    .map(|other| other.key.clone())
                    .unwrap_or_else(|| name.clone())
            })
            .collect();
        let fresh: Vec<&Export> = events
            .iter()
            .filter(|event| !exported_names.contains(&event.name))
            .collect();
        // One shaped record refuses the whole export, named by event key only.
        let offending: Vec<&str> = fresh
            .iter()
            .filter(|event| shaped(event, &home_path))
            .map(|event| event.key.as_str())
            .collect();
        if !offending.is_empty() {
            return Err(format!(
                "ledger blocked: the export refused: {} event(s) hold a word with the shape of \
                 a secret, or this machine's HOME path, or a session id: {}",
                offending.len(),
                offending.join(", ")
            ));
        }
        if fresh.is_empty() {
            // Everything is on the ref already; the ref stays where it is.
            return Ok(answer_json(
                &projects,
                old.as_deref(),
                None,
                0,
                &[],
                &already_keys,
                false,
            ));
        }
        // The new files, then the tree: the ref's own entries plus the new ones, so a
        // commit on a moved ref keeps every file that was already there.
        let mut entries: Vec<String> = match old.as_deref() {
            Some(commit) => tree_entries(cwd, commit)?,
            None => Vec::new(),
        };
        for event in &fresh {
            let blob = git_feed(
                cwd,
                &["hash-object", "-w", "--stdin"],
                event.text.as_bytes(),
            )?;
            entries.push(format!("100644 blob {blob}\t{}", event.name));
        }
        entries.sort_by(|a, b| entry_name(a).cmp(entry_name(b)));
        let mut tree_input = String::new();
        for entry in &entries {
            tree_input.push_str(entry);
            tree_input.push('\n');
        }
        let tree = git_feed(cwd, &["mktree"], tree_input.as_bytes())?;
        let message = format!("ledger export: {} event(s)", fresh.len());
        let mut commit_args: Vec<&str> = vec!["commit-tree", tree.as_str(), "-m", message.as_str()];
        if let Some(parent) = old.as_deref() {
            commit_args.push("-p");
            commit_args.push(parent);
        }
        let commit = git_text(cwd, &commit_args)?;
        // One compare-and-swap: the old value this run read, or the zero id when the ref
        // must not exist yet. A mismatch is a conflict; the loop rereads and retries.
        let cas: [&str; 4] = match old.as_deref() {
            Some(value) => ["update-ref", REF, commit.as_str(), value],
            None => ["update-ref", REF, commit.as_str(), ZERO_OID],
        };
        match git_text(cwd, &cas) {
            Ok(_) => {
                let exported_keys: Vec<String> =
                    fresh.iter().map(|event| event.key.clone()).collect();
                return Ok(answer_json(
                    &projects,
                    old.as_deref(),
                    Some(commit.as_str()),
                    fresh.len(),
                    &exported_keys,
                    &already_keys,
                    true,
                ));
            }
            Err(_) => conflicts += 1,
        }
    }
}

/// The answer: the counts and keys of what was written and what was already on the ref, and
/// the ref's old and new value (`new` is null when nothing was written).
fn answer_json(
    projects: &[Value],
    old: Option<&str>,
    new: Option<&str>,
    exported: usize,
    exported_keys: &[String],
    already_keys: &[String],
    written: bool,
) -> Value {
    json!({
        "ref": REF,
        "projects": projects,
        "old": old,
        "new": new,
        "written": written,
        "exported": exported,
        "already": already_keys.len(),
        "exported_keys": exported_keys,
        "already_keys": already_keys,
    })
}

/// The event's full record as one JSON object: exactly the event table's fields, with the
/// payload kept as the stored JSON value.
fn record_text(row: &EventRow) -> Result<String, String> {
    let payload: Value = serde_json::from_str(&row.payload).map_err(|e| {
        format!(
            "ledger blocked: the payload of {} is not the JSON the schema stores: {e}",
            row.event_key
        )
    })?;
    let record = json!({
        "event_id": row.event_id,
        "event_key": row.event_key,
        "at": row.at,
        "actor": row.actor,
        "card_id": row.card_id,
        "kind": row.kind,
        "payload": payload,
    });
    serde_json::to_string(&record).map_err(|e| format!("ledger export encode failed: {e}"))
}

/// `<event_id>-<sanitized event key>-<first 12 hex of the payload sha256>.json`.
fn file_name(row: &EventRow) -> String {
    let hash = format!("{:x}", Sha256::digest(row.payload.as_bytes()));
    format!(
        "{}-{}-{}.json",
        row.event_id,
        sanitize(&row.event_key),
        &hash[..12]
    )
}

/// `key` with every character outside `a-z`, `0-9` and `-` replaced by `-`; the stored keys
/// are lower-case already, so the name shows the key's own letters.
fn sanitize(key: &str) -> String {
    key.chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// REQ: whether the record holds something the export must not write — a word with the shape
/// of a secret (the one word screen the card text applies at write time), this machine's
/// HOME path, or a session id's shape. The text is judged, never echoed.
fn shaped(event: &Export, home_path: &str) -> bool {
    !moai_cli::card::input::secret_positions(&event.text).is_empty()
        || holds_home_path(&event.text, home_path)
        || holds_session_id_shape(&event.text)
}

/// Whether `text` names the HOME folder `home_path`. The record text is JSON, where every
/// backslash of a Windows path is escaped (`C:\Users\x` reads `C:\\Users\\x`), so the escaped
/// spelling is looked for too; on unix the two spellings are the same string.
fn holds_home_path(text: &str, home_path: &str) -> bool {
    !home_path.is_empty()
        && (text.contains(home_path) || text.contains(&home_path.replace('\\', "\\\\")))
}

/// Whether `text` holds a session id's shape anywhere: eight, four, four, four and twelve
/// hex digits joined by hyphens (a `CLAUDE_CODE_SESSION_ID` value is a UUID of this shape).
fn holds_session_id_shape(text: &str) -> bool {
    fn shaped(w: &[u8]) -> bool {
        let groups = [8usize, 4, 4, 4, 12];
        let mut at = 0;
        for (i, n) in groups.iter().enumerate() {
            if i > 0 {
                if w[at] != b'-' {
                    return false;
                }
                at += 1;
            }
            if !w[at..at + n].iter().all(u8::is_ascii_hexdigit) {
                return false;
            }
            at += n;
        }
        at == 36
    }
    let bytes = text.as_bytes();
    bytes.len() >= 36 && (0..=bytes.len() - 36).any(|start| shaped(&bytes[start..start + 36]))
}

/// The commit `refs/moai/ledger` points at, or `None` while the ref does not exist (the
/// first export). A failed verify here is only the absent ref; a run whose read was wrong
/// loses the compare-and-swap below and rereads.
fn read_ref(cwd: &Path) -> Result<Option<String>, String> {
    match git_text(cwd, &["rev-parse", "--verify", REF]) {
        Ok(commit) if commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()) => {
            Ok(Some(commit))
        }
        Ok(other) => Err(format!(
            "ledger export git failed: rev-parse answered an unexpected value for {REF}: {other}"
        )),
        Err(_) => Ok(None),
    }
}

/// The file names the commit's tree holds, at every level (the exported set).
fn ls_tree_names(cwd: &Path, commit: &str) -> Result<Vec<String>, String> {
    let text = git_text(cwd, &["ls-tree", "-r", "--name-only", commit])?;
    Ok(text.lines().map(str::to_string).collect())
}

/// The commit's top-level tree entries in `ls-tree` form, which `mktree` reads back as
/// input; the new entries are appended to these.
fn tree_entries(cwd: &Path, commit: &str) -> Result<Vec<String>, String> {
    let text = git_text(cwd, &["ls-tree", commit])?;
    Ok(text.lines().map(str::to_string).collect())
}

/// The name half of an `ls-tree` entry line (`mode SP type SP sha TAB name`).
fn entry_name(entry: &str) -> &str {
    entry.split('\t').next_back().unwrap_or(entry)
}

/// Test seam of SPEC-20261202-ledger-git-export: `MOAI_TEST_EXPORT_PAUSE_AFTER_READ=<file>`
/// holds the export between reading the ref and its compare-and-swap for as long as the
/// file exists, polled and capped, so a test can move the ref underneath the run. Debug
/// builds only; a release build never reads the variable.
fn pause_after_read() {
    #[cfg(debug_assertions)]
    {
        /// How long the pause waits for its file to disappear before the export goes on.
        const PAUSE_CAP: std::time::Duration = std::time::Duration::from_secs(60);
        if let Ok(path) = std::env::var("MOAI_TEST_EXPORT_PAUSE_AFTER_READ") {
            if !path.is_empty() {
                let file = PathBuf::from(path);
                let started = std::time::Instant::now();
                while file.exists() && started.elapsed() < PAUSE_CAP {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
        }
    }
}

/// One git child of the export, run in `dir` (the repository of the current directory): the
/// caller's git redirects are scrubbed, the index is never refreshed and git never prompts.
/// The answer is the trimmed stdout; a failure names the command and the exit code and never
/// repeats git's own text, so no repository path reaches the answer.
fn git_text(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new(moai_cli::program::resolve("git"));
    scrub_git_env(&mut cmd);
    let out = cmd
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| git_spawn_failed(args, &e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(git_exit(args, &out))
    }
}

/// [`git_text`] with `input` on stdin (`hash-object --stdin`, `mktree`). Both children
/// answer one short line, so writing the whole input before reading cannot deadlock.
fn git_feed(dir: &Path, args: &[&str], input: &[u8]) -> Result<String, String> {
    use std::io::Write as _;
    let mut cmd = Command::new(moai_cli::program::resolve("git"));
    scrub_git_env(&mut cmd);
    let mut child = cmd
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| git_spawn_failed(args, &e))?;
    child
        .stdin
        .as_mut()
        .expect("stdin was piped")
        .write_all(input)
        .map_err(|e| git_io_failed(args, &e))?;
    let _ = child.stdin.take();
    let out = child
        .wait_with_output()
        .map_err(|e| git_io_failed(args, &e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(git_exit(args, &out))
    }
}

fn git_spawn_failed(args: &[&str], e: &std::io::Error) -> String {
    format!(
        "ledger export git failed: git {} could not run: {e}",
        args.first().unwrap_or(&"")
    )
}

fn git_io_failed(args: &[&str], e: &std::io::Error) -> String {
    format!(
        "ledger export git failed: git {} failed: {e}",
        args.first().unwrap_or(&"")
    )
}

fn git_exit(args: &[&str], out: &std::process::Output) -> String {
    let code = out
        .status
        .code()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "a signal".into());
    format!(
        "ledger export git failed: git {} exited {code}",
        args.first().unwrap_or(&"")
    )
}

/// The caller variables that would point git at another repository, inject configuration or
/// change how it discovers one: the same names the library's `moai_cli::identity` readers
/// remove with their `scrub_git_env`. That helper is `pub(crate)` of the library, so this
/// operation file keeps its own copy with the same list, switches the trace2 targets off
/// and fixes the locale the same way; the repository scan
/// `every_git_subprocess_in_src_is_scrubbed` reads this call by name.
///
/// @cc:careful: the two lists are kept in step by hand; change both or neither.
fn scrub_git_env(cmd: &mut Command) {
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_NAMESPACE",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_COUNT",
        "GIT_CEILING_DIRECTORIES",
        "GIT_DISCOVERY_ACROSS_FILESYSTEM",
    ] {
        cmd.env_remove(key);
    }
    // The numbered config pairs and the trace variables are matched by prefix, as the
    // library's helper matches them.
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        if name.starts_with("GIT_CONFIG_KEY_")
            || name.starts_with("GIT_CONFIG_VALUE_")
            || name.starts_with("GIT_TRACE")
        {
            cmd.env_remove(&key);
        }
    }
    for key in ["GIT_TRACE2", "GIT_TRACE2_EVENT", "GIT_TRACE2_PERF"] {
        cmd.env(key, "0");
    }
    cmd.env("LC_ALL", "C");
}

#[cfg(test)]
mod tests {
    use super::holds_home_path;

    #[test]
    fn the_home_screen_reads_a_plain_path_as_before() {
        // A unix HOME has no backslash: the screen is the plain substring test it always was.
        assert!(holds_home_path("at /home/dev/work now", "/home/dev"));
        assert!(!holds_home_path("at /home/other now", "/home/dev"));
        assert!(!holds_home_path("anything", ""));
    }

    #[test]
    fn the_home_screen_also_reads_a_windows_path_as_json_escapes_it() {
        let home = r"C:\Users\dev\home";
        // The record text is JSON: each backslash of the path is doubled there.
        assert!(holds_home_path(r#"{"note":"C:\\Users\\dev\\home"}"#, home));
        assert!(holds_home_path(r"plain C:\Users\dev\home text", home));
        assert!(!holds_home_path(r"C:\\Users\\other", home));
    }
}
