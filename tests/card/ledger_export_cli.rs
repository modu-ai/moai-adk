//! The red-step tests of SPEC-20261202-ledger-git-export: `moai ledger-export` commits one
//! JSON file per ledger event to the dedicated hidden ref `refs/moai/ledger` of the
//! repository of the current directory. Every test builds its own temporary HOME ledger
//! through the real binary's card commands and its own throwaway git repository; the real
//! HOME, the real `~/.moai` and any repository of the developer are never read or written.
//!
//! @cc:later (green step): the binary answers "unknown command" today, so every test here is
//! expected red until `src/ops/ledger_export.rs` lands. Two contracts this file pins for the
//! green step: the answer is JSON carrying the counts under the field names `exported` and
//! `already` (at any depth of the answer), and the debug seam `MOAI_TEST_EXPORT_PAUSE_AFTER_READ`
//! pauses the export between reading the ref and its compare-and-swap for as long as the file
//! it names exists. The green step moved this file into the `card` area crate (its first word
//! `ledger` belongs there), so it now runs as a module of the `card` target.

use crate::common;

use crate::common::home::TempHome;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

const PROJECT: &str = "demo";
const REF: &str = "refs/moai/ledger";
const SEAM: &str = "MOAI_TEST_EXPORT_PAUSE_AFTER_READ";

/// The seven fields an exported file holds: the event table's row, in full
/// (`src/ledger/schema.rs`, the `event` table).
const RECORD_FIELDS: [&str; 7] = [
    "event_id",
    "event_key",
    "at",
    "actor",
    "card_id",
    "kind",
    "payload",
];

/// Synthetic key tails for the events the tests insert through the ledger's own library
/// path; real keys carry random tails of the same shape.
const TAIL_A: &str = "0123456789abcdef0123456789abcdef";
const TAIL_B: &str = "fedcba9876543210fedcba9876543210";
const TAIL_C: &str = "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6";

/// A session-id-shaped value the shaped fixture embeds (a `CLAUDE_CODE_SESSION_ID` value is
/// a UUID of this shape); written whole so the export screen's needle is a real id shape.
const SESSION_ID_SHAPED: &str = "00000000-1111-4222-8333-444444444444";

// ---- fixtures -----------------------------------------------------------------------------------

/// A temporary HOME with the project folder and its registered ledger: the fixture the
/// existing card CLI tests build (`tests/card/card_cli.rs`, `registered`).
fn fixture() -> (TempHome, String) {
    let home = TempHome::new();
    let project = home.project(PROJECT);
    moai_cli::ledger::register(home.path(), PROJECT).expect("register the fixture ledger");
    (home, project.to_str().unwrap().to_string())
}

/// The fixture's only card, `C-1`; the name is built here so no card id sits in this file.
fn card_name(n: i64) -> String {
    format!("C-{n}")
}

/// `moai card add --title T --project P` through the real binary. The command's success is
/// asserted here, so a fixture break names itself and never masquerades as the export's red.
fn add_card(home: &TempHome, project: &str, title: &str) {
    let out = home
        .command(&["card", "add", "--title", title, "--project", project])
        .output()
        .expect("run moai card add");
    assert_eq!(out.status.code(), Some(0), "card add: {}", both(&out));
}

/// `moai card note C-1 --kind K --by A --project P` with `body` on stdin, through the real
/// binary; the command writes one `card.note` event (metadata in the payload, body not).
fn add_note(home: &TempHome, project: &str, kind: &str, by: &str, body: &str) {
    let mut child = home
        .command(&[
            "card",
            "note",
            &card_name(1),
            "--kind",
            kind,
            "--by",
            by,
            "--project",
            project,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn moai card note");
    common::feed_stdin(&mut child, body.as_bytes());
    let out = child.wait_with_output().expect("wait for moai card note");
    assert_eq!(out.status.code(), Some(0), "card note: {}", both(&out));
}

/// Inserts one event through the ledger's own library path, the way the existing ledger
/// tests seed events a card command would not write (`tests/spec_take_cli.rs`,
/// `legacy_link`). The ledger's own screen is narrower than the export's, so the shaped
/// fixtures of AC-3 enter here.
fn insert_event(home: &TempHome, key: &str, payload: &Value) {
    let raw =
        rusqlite::Connection::open(moai_cli::ledger::ledger_path(home.path(), PROJECT).unwrap())
            .unwrap();
    raw.execute(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES (?1, unixepoch(), 'fixture', NULL, 'card.note', ?2)",
        rusqlite::params![key, payload.to_string()],
    )
    .expect("insert the shaped event");
}

/// An empty git work tree of its own: the repository of the current directory for an export.
fn work_repo() -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().expect("create the fixture repository");
    git(dir.path(), &["init", "-q"]);
    dir
}

/// Removes the seam's pause file on every path out of the test, so the export child is never
/// left waiting and the run never hangs.
struct PauseFile(PathBuf);

impl Drop for PauseFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

// ---- running commands ---------------------------------------------------------------------------

/// Both streams of one command, as the tests' assertion messages show them.
fn both(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The author the export's `git commit-tree` writes with. The command runs with a clean
/// environment and a temporary HOME, so the identity must come from here: a runner without a
/// dotted host name cannot make one up, and `commit-tree` ends with 128 (C-873).
const AUTHOR: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "fixture"),
    ("GIT_AUTHOR_EMAIL", "fixture@example.invalid"),
    ("GIT_COMMITTER_NAME", "fixture"),
    ("GIT_COMMITTER_EMAIL", "fixture@example.invalid"),
];

/// `moai ledger-export` with the temporary HOME, run inside `repo` (the export reads the
/// repository of the current directory and the ledger of the HOME).
fn run_export(home: &TempHome, repo: &Path) -> Output {
    home.command(&["ledger-export"])
        .envs(AUTHOR)
        .current_dir(repo)
        .output()
        .expect("run moai ledger-export")
}

/// The answer's JSON; every message shows the command's real output.
fn answer(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("the answer is not JSON ({e}): {}", both(out)))
}

/// The first value the answer holds under `name`, at any depth.
fn field<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    match v {
        Value::Object(map) => map
            .get(name)
            .or_else(|| map.values().find_map(|child| field(child, name))),
        Value::Array(items) => items.iter().find_map(|child| field(child, name)),
        _ => None,
    }
}

/// The count the answer reports under `name` (`exported`, `already`).
fn count_field(answer: &Value, name: &str) -> u64 {
    field(answer, name)
        .and_then(|f| f.as_u64())
        .unwrap_or_else(|| panic!("the answer carries no {name} count: {answer}"))
}

/// One git call in `dir` with the fixture guards and identity; the trimmed stdout, panicking
/// with the stderr when the call fails (`tests/common/git.rs` conventions).
fn git(dir: &Path, args: &[&str]) -> String {
    let out = common::git::command()
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Every file of one plain folder (relative path and bytes), sorted; the export tests compare
/// two snapshots of a non-HOME folder to prove nothing appeared there.
fn folder_state(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        for entry in
            fs::read_dir(&folder).unwrap_or_else(|e| panic!("read {}: {e}", folder.display()))
        {
            let path = entry.expect("read an entry").path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(dir)
                    .expect("a file under the folder")
                    .to_string_lossy()
                    .into_owned();
                out.push((rel, fs::read(&path).expect("read the file")));
            }
        }
    }
    out.sort();
    out
}

/// One git call with `input` on stdin (a plumbing command that reads a line, `mktree`).
fn git_with_stdin(dir: &Path, args: &[&str], input: &str) -> String {
    let mut child = common::git::command()
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn git");
    common::feed_stdin(&mut child, input.as_bytes());
    let out = child.wait_with_output().expect("wait for git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// One git call's raw bytes (a blob read).
fn git_bytes(dir: &Path, args: &[&str]) -> Vec<u8> {
    let out = common::git::command()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

// ---- the ref and its files ----------------------------------------------------------------------

/// The commit `refs/moai/ledger` points at, or `None` while the ref does not exist.
fn ledger_ref(repo: &Path) -> Option<String> {
    let listed = git(repo, &["for-each-ref", REF, "--format=%(objectname)"]);
    (!listed.is_empty()).then_some(listed)
}

/// Whether `older` is an ancestor of `newer` in `repo` (`merge-base --is-ancestor`): the ref
/// moves forward only.
fn is_ancestor(repo: &Path, older: &str, newer: &str) -> bool {
    common::git::git_raw(repo, &["merge-base", "--is-ancestor", older, newer]).success
}

/// The files of the commit the ref points at, in tree order: `(name, bytes)`.
fn ref_files(repo: &Path) -> Vec<(String, Vec<u8>)> {
    let commit = ledger_ref(repo).unwrap_or_else(|| panic!("{REF} does not exist"));
    let listing = git(repo, &["ls-tree", "-r", &commit]);
    listing
        .lines()
        .map(|line| {
            let (meta, name) = line.split_once('\t').expect("a ls-tree line");
            let parts: Vec<&str> = meta.split_whitespace().collect();
            assert_eq!(parts[1], "blob", "the tree holds only blobs: {line}");
            (
                name.to_string(),
                git_bytes(repo, &["cat-file", "blob", parts[2]]),
            )
        })
        .collect()
}

// ---- the ledger's events ------------------------------------------------------------------------

/// Every event of the fixture ledger, oldest first, as the record an exported file holds.
fn ledger_events(home: &TempHome) -> Vec<Value> {
    let ledger = moai_cli::ledger::open_read_only(home.path(), PROJECT)
        .expect("open the fixture ledger read-only");
    let mut stmt = ledger
        .conn()
        .prepare(
            "SELECT event_id, event_key, at, actor, card_id, kind, payload \
             FROM event ORDER BY event_id",
        )
        .expect("prepare the event read");
    let rows = stmt
        .query_map([], |r| {
            let payload: String = r.get(6)?;
            Ok(json!({
                "event_id": r.get::<_, i64>(0)?,
                "event_key": r.get::<_, String>(1)?,
                "at": r.get::<_, i64>(2)?,
                "actor": r.get::<_, String>(3)?,
                "card_id": r.get::<_, Option<i64>>(4)?,
                "kind": r.get::<_, String>(5)?,
                "payload": serde_json::from_str::<Value>(&payload)
                    .expect("the ledger payload is JSON"),
            }))
        })
        .expect("query the events");
    rows.map(|r| r.expect("read one event row")).collect()
}

// ---- the file name rule -------------------------------------------------------------------------

/// `key` with every character outside `a-z`, `0-9` and `-` replaced by `-`.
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

/// The first 12 hex digits of the payload's sha256, as the file name rule hashes it.
fn hash12(payload_text: &str) -> String {
    format!("{:x}", Sha256::digest(payload_text.as_bytes()))[..12].to_string()
}

/// Whether `name` names `row`'s event by the rule: `<event_id>-<sanitized key>-<12 hex>.json`.
/// The green step owns the hashed text, so the match pins the id and the sanitized key and
/// lets any 12 hex digits stand for the hash.
fn matches_name(name: &str, row: &Value) -> bool {
    let prefix = format!(
        "{}-{}-",
        row["event_id"].as_i64().unwrap(),
        sanitize(row["event_key"].as_str().unwrap())
    );
    let Some(rest) = name.strip_prefix(&prefix) else {
        return false;
    };
    let Some(stem) = rest.strip_suffix(".json") else {
        return false;
    };
    stem.len() == 12 && stem.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The one file of `files` that names `row`'s event; exactly one must match.
fn file_of<'a>(files: &'a [(String, Vec<u8>)], row: &Value) -> &'a (String, Vec<u8>) {
    let matches: Vec<&(String, Vec<u8>)> = files
        .iter()
        .filter(|(name, _)| matches_name(name, row))
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "exactly one file names the event {}: all files: {:?}",
        row["event_key"],
        files.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    matches[0]
}

/// `bytes` is the event's full record: exactly the event table's fields, equal to the row.
fn assert_record(bytes: &[u8], row: &Value, what: &str) {
    let record: Value = serde_json::from_slice(bytes)
        .unwrap_or_else(|e| panic!("{what}: the file is not JSON ({e})"));
    let mut keys: Vec<&str> = record
        .as_object()
        .unwrap_or_else(|| panic!("{what}: the file is a JSON object"))
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    let mut want = RECORD_FIELDS.to_vec();
    want.sort_unstable();
    assert_eq!(
        keys, want,
        "{what}: the record holds exactly the event's fields"
    );
    assert_eq!(&record, row, "{what}: the record is the event's full row");
}

// ---- the export screen's shapes -----------------------------------------------------------------

/// The shape needles the export must never let into a file, each joined from pieces so this
/// file holds no secret-shaped word — the same joins the card secret screen's own tests use
/// (`tests/card/card_secret_followups.rs`).
fn secret_needles() -> Vec<String> {
    vec![
        ["s", "k-ant-api03-fixture-not-a-real-key"].concat(),
        ["g", "hp_", "fixture"].concat(),
        ["github", "_pat_", "fixture"].concat(),
        ["-----", "begin"].concat(),
        ["pass", "word="].concat(),
        ["to", "ken="].concat(),
        ["api", "_key="].concat(),
    ]
}

/// The planted word of the shaped fixture: one `sk-` style credential-shaped word, long
/// enough for every screen that counts the prefix (13 characters or more).
fn planted_secret() -> String {
    format!("{}{}", ["s", "k-ant-api03-"].concat(), "a".repeat(40))
}

/// Whether `text` holds a machine session id's shape anywhere: eight, four, four, four and
/// twelve hex digits joined by hyphens (a `CLAUDE_CODE_SESSION_ID` value).
fn contains_session_id_shape(text: &str) -> bool {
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

/// A blob of a healthy ledger holds no secret shape, no HOME path and no session id.
fn assert_clean_blob(bytes: &[u8], home: &TempHome, what: &str) {
    let text = String::from_utf8(bytes.to_vec())
        .unwrap_or_else(|e| panic!("{what}: a blob is UTF-8 JSON: {e}"));
    for needle in secret_needles() {
        assert!(
            !text.contains(&needle),
            "{what}: a secret shape in the blob"
        );
    }
    let home_path = home.path().to_str().unwrap();
    assert!(
        !text.contains(home_path),
        "{what}: the HOME path in the blob"
    );
    assert!(
        !contains_session_id_shape(&text),
        "{what}: a session id shape in the blob"
    );
}

// ---- the contention fixture ---------------------------------------------------------------------

/// The DIFFERENT event the contention plants: its name by the rule (the hash over the
/// payload text the record embeds) and its full record.
fn fabricated() -> (String, Value, String) {
    let key = format!("card.import:0:{TAIL_A}");
    let payload_text = r#"{"origin":"contention fixture"}"#;
    let record = json!({
        "event_id": 9001,
        "event_key": key,
        "at": 1_700_000_000,
        "actor": "fixture",
        "card_id": json!(null),
        "kind": "card.import",
        "payload": serde_json::from_str::<Value>(payload_text).unwrap(),
    });
    let name = format!("9001-{}-{}.json", sanitize(&key), hash12(payload_text));
    (name, record, payload_text.to_string())
}

/// Creates a commit of one DIFFERENT event's file with plain git plumbing and moves
/// `refs/moai/ledger` onto it: the contention writer, another process as the export sees it.
/// Returns the commit the ref was given.
fn plant_contention(repo: &Path, staging: &Path) -> String {
    let (name, record, _payload) = fabricated();
    let file = staging.join("fabricated.json");
    fs::write(&file, serde_json::to_vec(&record).unwrap()).unwrap();
    let blob = git(repo, &["hash-object", "-w", file.to_str().unwrap()]);
    let tree = git_with_stdin(repo, &["mktree"], &format!("100644 blob {blob}\t{name}\n"));
    let commit = git(
        repo,
        &[
            "commit-tree",
            &tree,
            "-m",
            "fixture contention: another event's file",
        ],
    );
    git(repo, &["update-ref", REF, &commit]);
    commit
}

// ---- AC-1 (REQ-1, REQ-2, REQ-7) ------------------------------------------------------------------

#[test]
fn export_appends_one_file_per_event_and_never_twice() {
    let (home, project) = fixture();
    let repo = work_repo();
    add_card(&home, &project, "first card");
    add_note(&home, &project, "report", "agent-7", "fixture note one");
    add_note(&home, &project, "comment", "agent-7", "fixture note two");
    let rows = ledger_events(&home);
    assert_eq!(rows.len(), 3, "the fixture holds exactly three events");

    // The first run: the ref appears with one file per event, each the event's full record.
    let out = run_export(&home, repo.path());
    assert_eq!(out.status.code(), Some(0), "first export: {}", both(&out));
    let first = answer(&out);
    assert_eq!(count_field(&first, "exported"), 3, "{first}");
    assert_eq!(count_field(&first, "already"), 0, "{first}");
    let files = ref_files(repo.path());
    assert_eq!(
        files.len(),
        3,
        "the tree holds exactly the three event files"
    );
    for row in &rows {
        let what = format!("the file of {}", row["event_key"]);
        let (name, bytes) = file_of(&files, row);
        assert_record(bytes, row, &what);
        assert!(
            name.ends_with(".json"),
            "{what}: the name ends in .json: {name}"
        );
    }
    for (name, bytes) in &files {
        assert_clean_blob(bytes, &home, name);
    }

    // The second run: nothing is written again; the answer says 3 already, the ref is where
    // it was, and the tree still holds the same three files.
    let ref_after_one = ledger_ref(repo.path()).expect("the ref exists after the first run");
    let out = run_export(&home, repo.path());
    assert_eq!(out.status.code(), Some(0), "second export: {}", both(&out));
    let second = answer(&out);
    assert_eq!(count_field(&second, "exported"), 0, "{second}");
    assert_eq!(count_field(&second, "already"), 3, "{second}");
    assert_eq!(
        ledger_ref(repo.path()),
        Some(ref_after_one.clone()),
        "the ref did not move on the second run"
    );
    let files_after_two = ref_files(repo.path());
    assert_eq!(files_after_two.len(), 3, "still three files");
    let names_after_two: Vec<String> = files_after_two.iter().map(|(n, _)| n.clone()).collect();

    // One more event; the next run adds exactly its file and moves the ref forward, with the
    // old value an ancestor of the new one.
    add_note(
        &home,
        &project,
        "observation",
        "agent-7",
        "fixture note three",
    );
    let rows = ledger_events(&home);
    assert_eq!(rows.len(), 4, "the fixture now holds four events");
    let out = run_export(&home, repo.path());
    assert_eq!(out.status.code(), Some(0), "third export: {}", both(&out));
    let third = answer(&out);
    assert_eq!(count_field(&third, "exported"), 1, "{third}");
    assert_eq!(count_field(&third, "already"), 3, "{third}");
    let files = ref_files(repo.path());
    assert_eq!(files.len(), 4, "exactly one file was added");
    let added: Vec<&(String, Vec<u8>)> = files
        .iter()
        .filter(|(name, _)| !names_after_two.contains(name))
        .collect();
    assert_eq!(added.len(), 1, "exactly one new file: {names_after_two:?}");
    assert_record(&added[0].1, &rows[3], "the file of the fourth event");
    let ref_after_three = ledger_ref(repo.path()).expect("the ref exists after the third run");
    assert!(
        is_ancestor(repo.path(), &ref_after_one, &ref_after_three),
        "the ref moved forward: {ref_after_one} is an ancestor of {ref_after_three}"
    );
    for (name, bytes) in &files {
        assert_clean_blob(bytes, &home, name);
    }
}

// ---- AC-2 (REQ-3, REQ-8) -------------------------------------------------------------------------

#[test]
fn a_moved_ref_is_reread_and_never_moved_backwards() {
    let (home, project) = fixture();
    let repo = work_repo();
    add_card(&home, &project, "contention card");
    assert_eq!(ledger_events(&home).len(), 1, "one event in the fixture");

    // The debug seam: while the file it names exists, the export waits between reading the
    // ref and its compare-and-swap. The green step implements the seam; this test arms it.
    let staging = tempfile::TempDir::new().expect("staging folder");
    let pause = staging.path().join("pause");
    fs::write(&pause, b"hold the export").expect("arm the seam");

    let child = home
        .command(&["ledger-export"])
        .envs(AUTHOR)
        .current_dir(repo.path())
        .env(SEAM, pause.to_str().unwrap())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn moai ledger-export");
    // Every path out of the test removes the pause file, so the child never hangs the run.
    let guard = PauseFile(pause.clone());

    // The contention: while the export holds at its pause, another process moves the ref
    // forward by one commit of a DIFFERENT event's file, with plain plumbing.
    let contention = plant_contention(repo.path(), staging.path());
    let (fabricated_name, fabricated_record, _) = fabricated();

    fs::remove_file(&pause).expect("release the export");
    drop(guard);
    let out = child.wait_with_output().expect("wait for the export");

    // The export succeeded through the reread: it wrote its own event's file on top of the
    // contention commit and reported the planted file as already exported.
    assert_eq!(
        out.status.code(),
        Some(0),
        "the export succeeded via the retry: {}",
        both(&out)
    );
    let result = answer(&out);
    assert_eq!(count_field(&result, "exported"), 1, "{result}");
    assert_eq!(count_field(&result, "already"), 1, "{result}");

    let files = ref_files(repo.path());
    assert_eq!(
        files.len(),
        2,
        "the tip holds both event files: {:?}",
        files
    );
    let rows = ledger_events(&home);
    assert_eq!(rows.len(), 1);
    let (_, own_bytes) = file_of(&files, &rows[0]);
    assert_record(own_bytes, &rows[0], "the file of the export's own event");
    let planted = files
        .iter()
        .find(|(name, _)| name == &fabricated_name)
        .unwrap_or_else(|| panic!("the contention file {fabricated_name} is on the tip"));
    let planted_record: Value = serde_json::from_slice(&planted.1)
        .unwrap_or_else(|e| panic!("the contention file is JSON ({e})"));
    assert_eq!(
        planted_record, fabricated_record,
        "the contention file, whole"
    );

    // The ref never moved backwards: the pre-contention value is an ancestor of the tip.
    let final_ref = ledger_ref(repo.path()).expect("the ref exists after the retry");
    assert!(
        is_ancestor(repo.path(), &contention, &final_ref),
        "the contention commit {contention} is an ancestor of the tip {final_ref}"
    );
}

// ---- AC-3 (REQ-4) --------------------------------------------------------------------------------

#[test]
fn an_event_with_a_secret_or_home_path_refuses_the_export() {
    let (home, project) = fixture();
    let repo = work_repo();
    add_card(&home, &project, "healthy card");
    // The shaped events: the card commands' own screen refuses a secret-shaped note and a
    // note body never reaches the event payload, so each shaped event enters through the
    // ledger's own library path.
    insert_event(
        &home,
        &format!("card.note:0:{TAIL_A}"),
        &json!({"note": format!("leaked {}", planted_secret())}),
    );
    insert_event(
        &home,
        &format!("card.note:0:{TAIL_B}"),
        &json!({"note": format!("the home folder is {}", home.path().display())}),
    );
    insert_event(
        &home,
        &format!("card.note:0:{TAIL_C}"),
        &json!({"note": format!("session {}", SESSION_ID_SHAPED)}),
    );
    assert_eq!(ledger_events(&home).len(), 4, "one healthy, three shaped");
    let offending = [
        format!("card.note:0:{TAIL_A}"),
        format!("card.note:0:{TAIL_B}"),
        format!("card.note:0:{TAIL_C}"),
    ];

    // The refusal: the whole export stops, the answer names every offending event key, and
    // nothing is written — the healthy event's file is absent too.
    let first = run_export(&home, repo.path());
    assert_ne!(
        first.status.code(),
        Some(0),
        "the export refuses: {}",
        both(&first)
    );
    let text = both(&first);
    for key in &offending {
        assert!(text.contains(key), "the refusal names {key}: {text}");
    }
    assert!(
        ledger_ref(repo.path()).is_none(),
        "nothing was written: the ref does not exist"
    );

    // The refusal is stable: a second run refuses the same way.
    let second = run_export(&home, repo.path());
    assert_eq!(
        second.status.code(),
        first.status.code(),
        "the refusal exit code is stable"
    );
    let text = both(&second);
    for key in &offending {
        assert!(text.contains(key), "the second refusal names {key}: {text}");
    }

    // The negative half: a ledger of healthy events only, and no blob on the ref holds a
    // secret shape, the HOME path or a session id.
    let (clean, clean_project) = fixture();
    let clean_repo = work_repo();
    add_card(&clean, &clean_project, "clean card");
    add_note(
        &clean,
        &clean_project,
        "report",
        "agent-7",
        "a plain fixture note",
    );
    let out = run_export(&clean, clean_repo.path());
    assert_eq!(out.status.code(), Some(0), "clean export: {}", both(&out));
    let files = ref_files(clean_repo.path());
    assert_eq!(files.len(), 2, "one file per healthy event");
    for (name, bytes) in &files {
        assert_clean_blob(bytes, &clean, name);
    }
}

// ---- AC-4 (REQ-5, REQ-6, REQ-7, REQ-8) ------------------------------------------------------------

#[test]
fn the_export_refuses_outside_a_work_tree_and_reads_the_ledger_read_only() {
    let (home, project) = fixture();
    add_card(&home, &project, "one card");
    let snapshot_before = home.snapshot();

    // Outside a work tree the export refuses and writes nothing anywhere: not the ref (no
    // repository exists to hold it) and not the folder it was run in.
    let plain = tempfile::TempDir::new().expect("a plain folder");
    let before = folder_state(plain.path());
    let out = run_export(&home, plain.path());
    assert_ne!(
        out.status.code(),
        Some(0),
        "the export refuses outside a work tree: {}",
        both(&out)
    );
    let text = both(&out);
    assert!(
        ["work tree", "worktree", "repository", "git"]
            .iter()
            .any(|needle| text.contains(needle)),
        "the refusal names the cause: {text}"
    );
    assert_eq!(
        folder_state(plain.path()),
        before,
        "the plain folder is untouched"
    );
    assert!(
        !plain.path().join(".git").exists(),
        "no repository was created for the ref"
    );
    assert_eq!(
        home.snapshot(),
        snapshot_before,
        "the refusal wrote nothing to the HOME"
    );

    // Read-only ledger: a successful export in a repository leaves the HOME byte-identical.
    let repo = work_repo();
    add_note(&home, &project, "report", "agent-7", "fixture note");
    // The baseline sits after the note on purpose: the note writes a card.note event, so the
    // comparison below holds the export alone against the state it actually read.
    let snapshot_before = home.snapshot();
    let out = run_export(&home, repo.path());
    assert_eq!(out.status.code(), Some(0), "export: {}", both(&out));
    assert_eq!(
        count_field(&answer(&out), "exported"),
        2,
        "both events exported"
    );
    assert_eq!(
        home.snapshot(),
        snapshot_before,
        "the export reads the ledger and writes nothing to the HOME"
    );
}
