//! `eval` (SPEC-20261209-eval-run-score, slice A2): the registration shell of the two tracked
//! evaluation sets. `run` and `score` parse their command line and then read and validate the
//! whole set (REQ-4..REQ-7): every record carries the fields its kind needs, and the ids are
//! unique across the files and safe to name a prompt file with. Reading is bounded and never
//! follows a link, and a set that cannot be trusted refuses, naming the folder, the file or
//! the file and the record. After a set validates, `run` builds the prompts (REQ-1..REQ-3):
//! the output folder is created and proven writable before the first prompt, every `head`
//! and `base` ref is checked in the project's repository with `git cat-file -e <ref>^{commit}`
//! (lazy fetch off), and a record whose ref the repository does not hold is named `<id>:head`
//! or `<id>:base`, skipped and counted as `missing_ref`, never silently. `score` still
//! refuses with the honest stub until the findings reader and scorer land in the last slice.
//! The command line tests are `tests/eval_cli.rs`.

use moai_cli::state_root;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Run the tracked evaluation sets or score their findings
///
/// `run` writes one prompt file per case and per control of a set under `--out`, and `score`
/// prints the report of a findings file over the same set. Both run offline: no model call and
/// no network. The sets live in the project's `.moai/evals/` folder (`audit`, `style`).
#[derive(clap::Args)]
pub struct Args {
    /// The project folder.
    #[arg(default_value = ".")]
    project: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Write the set's prompt files under the output folder.
    Run {
        /// The evaluation set: `audit` or `style`.
        set: Set,
        /// The folder to write the prompts into (D-4: no default folder).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Score a findings file of the set and print the report.
    Score {
        /// The evaluation set: `audit` or `style`.
        set: Set,
        /// The findings JSON to score: one `{case_id, findings, verdict}` row per case.
        #[arg(long)]
        findings: Option<PathBuf>,
    },
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum Set {
    Audit,
    Style,
}

impl Set {
    fn word(self) -> &'static str {
        match self {
            Set::Audit => "audit",
            Set::Style => "style",
        }
    }
}

impl std::fmt::Display for Set {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.word())
    }
}

pub const OPERATION: &str = "eval";

/// A refusal: `invalid_input`, and nothing is read or written.
fn refused(why: &str) -> String {
    format!("eval refused: {why}")
}

// ---------------------------------------------------------------------------------------------
// The set reader (REQ-4..REQ-7).

/// The bytes of one set file that are read.
const FILE_BYTES: u64 = 64 * 1024;

/// The kind of record a file holds; the kind names the fields every record of the file needs
/// (REQ-4). Extra fields beside them are the real rows' own (`bug`, `size_bucket`,
/// `matched_case`) and stay allowed.
#[derive(Clone, Copy)]
enum Kind {
    AuditCase,
    AuditControl,
    StyleCase,
    StyleControl,
}

impl Kind {
    /// The fields a record of this kind needs, `id` included.
    fn fields(self) -> &'static [&'static str] {
        match self {
            Kind::AuditCase => &["id", "pr", "audit_comment", "head", "base", "answer_key"],
            Kind::AuditControl => &["id", "pr", "audit_comment", "head", "base"],
            Kind::StyleCase => &["id", "language", "translationese", "polished", "source"],
            Kind::StyleControl => &["id", "language", "text", "why"],
        }
    }
}

/// The files of a set in read order, each with the kind of record it holds.
fn files(set: Set) -> &'static [(&'static str, Kind)] {
    match set {
        Set::Audit => &[
            ("cases-tuning.json", Kind::AuditCase),
            ("cases-heldout.json", Kind::AuditCase),
            ("controls.json", Kind::AuditControl),
        ],
        Set::Style => &[
            ("cases.json", Kind::StyleCase),
            ("controls.json", Kind::StyleControl),
        ],
    }
}

/// Why the bytes of a set file cannot be read.
enum Unread {
    Missing,
    Link,
    NotAFile,
    TooLarge,
    Failed,
}

impl Unread {
    fn word(self) -> &'static str {
        match self {
            Unread::Missing => "the file is missing",
            Unread::Link => "a link",
            Unread::NotAFile => "not a regular file",
            Unread::TooLarge => "over the read limit",
            Unread::Failed => "not readable",
        }
    }
}

/// Opens `path` for reading without following a link and without waiting on a pipe.
#[cfg(unix)]
fn open_plain(path: &Path) -> Result<std::fs::File, Unread> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| match (e.kind(), e.raw_os_error()) {
            (std::io::ErrorKind::NotFound, _) => Unread::Missing,
            (_, Some(libc::ELOOP)) => Unread::Link,
            _ => Unread::Failed,
        })
}

#[cfg(not(unix))]
fn open_plain(path: &Path) -> Result<std::fs::File, Unread> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Unread::Missing
        } else {
            Unread::Failed
        }
    })?;
    if meta.file_type().is_symlink() {
        return Err(Unread::Link);
    }
    std::fs::File::open(path).map_err(|_| Unread::Failed)
}

/// The bytes of the regular file at `path`, at most [`FILE_BYTES`] of them.
fn read_bounded(path: &Path) -> Result<Vec<u8>, Unread> {
    let file = open_plain(path)?;
    if !file.metadata().map_err(|_| Unread::Failed)?.is_file() {
        return Err(Unread::NotAFile);
    }
    let mut bytes = Vec::new();
    file.take(FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Unread::Failed)?;
    if bytes.len() as u64 > FILE_BYTES {
        return Err(Unread::TooLarge);
    }
    Ok(bytes)
}

/// REQ-6: an id names a prompt file, so it is never empty, never a lone `.` or `..`, and free
/// of `/`, `\` and `:`.
fn ok_id(id: &str) -> bool {
    !id.is_empty() && id != "." && id != ".." && !id.contains(['/', '\\', ':'])
}

/// The name of a record in a refusal: its id, or its position in the file when the id is no
/// usable text.
fn record_name(id: Option<&str>, position: usize) -> String {
    match id {
        Some(id) if !id.is_empty() => format!("record {id}"),
        _ => format!("record {}", position + 1),
    }
}

/// One validated record of a set, what the prompt builder consumes: the kind that names its
/// prompt shape and its fields as read.
struct Record {
    kind: Kind,
    object: serde_json::Map<String, Value>,
}

impl Record {
    /// The record's id; the reader validated it as a usable prompt-file name.
    fn id(&self) -> &str {
        self.object
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    /// The text of a field: a JSON string as it is, any other JSON value in its JSON
    /// spelling (the real rows carry `pr` and `audit_comment` as numbers).
    fn text(&self, field: &str) -> String {
        match self.object.get(field) {
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        }
    }
}

/// Reads and validates the whole set before anything is written or scored (REQ-4..REQ-7): the
/// set folder and each of its files are read bounded and without following a link, every
/// record is an object carrying the fields its kind needs, and the ids are unique across the
/// files. `Err` is the refusal, naming the folder, the file, or the file and the record;
/// `Ok` holds the records in file order, what the prompt builder and the scorer consume.
fn read_set(root: &Path, set: Set) -> Result<Vec<Record>, String> {
    let sub = format!("evals/{}", set.word());
    let dir = state_root::path(root, &sub);
    let rel = state_root::rel(root, &sub);
    // No component below the project folder may be a link.
    let below = dir.strip_prefix(root).unwrap_or(&dir);
    let mut walked = root.to_path_buf();
    for part in below.components() {
        walked.push(part);
        match std::fs::symlink_metadata(&walked) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(refused(&format!("the {set} set folder {rel} is missing")))
            }
            Err(_) => {
                return Err(refused(&format!(
                    "the {set} set folder {rel} is not readable"
                )))
            }
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(refused(&format!("the {set} set folder {rel} is a link")))
            }
            Ok(meta) if !meta.is_dir() => {
                return Err(refused(&format!(
                    "the {set} set folder {rel} is not a folder"
                )))
            }
            Ok(_) => {}
        }
    }
    // Every id of the set so far, with the file it was first read from.
    let mut seen: BTreeMap<String, &'static str> = BTreeMap::new();
    // The validated records, in file order.
    let mut records = Vec::new();
    for &(name, kind) in files(set) {
        let bytes = read_bounded(&dir.join(name)).map_err(|why| {
            refused(&format!(
                "the {set} set file {name} cannot be read: {}",
                why.word()
            ))
        })?;
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| refused(&format!("the {set} set file {name} is not valid JSON")))?;
        let list = value.as_array().ok_or_else(|| {
            refused(&format!(
                "the {set} set file {name} is not a list of records"
            ))
        })?;
        for (position, record) in list.iter().enumerate() {
            let object = record.as_object().ok_or_else(|| {
                refused(&format!(
                    "the {set} set file {name}: record {} is not an object",
                    position + 1
                ))
            })?;
            let id = match object.get("id").and_then(Value::as_str) {
                None => {
                    return Err(refused(&format!(
                        "the {set} set file {name}: {} misses its id field",
                        record_name(None, position)
                    )))
                }
                Some(id) if ok_id(id) => id,
                Some(id) => {
                    return Err(refused(&format!(
                        "the {set} set file {name}: {} has a malformed id",
                        record_name(Some(id), position)
                    )))
                }
            };
            for field in kind.fields() {
                if !object.contains_key(*field) {
                    return Err(refused(&format!(
                        "the {set} set file {name}: {} misses its {field} field",
                        record_name(Some(id), position)
                    )));
                }
            }
            if let Some(first) = seen.insert(id.to_string(), name) {
                if first == name {
                    return Err(refused(&format!(
                        "the {set} set file {name} holds the id {id} twice"
                    )));
                }
                return Err(refused(&format!(
                    "the {set} set file {name} repeats the id {id} from {first}"
                )));
            }
            records.push(Record {
                kind,
                object: object.clone(),
            });
        }
    }
    Ok(records)
}

// ---------------------------------------------------------------------------------------------
// The run prompt builder (REQ-1..REQ-3, REQ-8).

/// Whether the repository at `root` holds the commit named `ref_name` (REQ-8): `git cat-file
/// -e <ref_name>^{commit}` with lazy fetch off, run in the project folder. A repository that
/// cannot be asked (no git, no repository) holds no ref.
fn holds_ref(root: &Path, ref_name: &str) -> bool {
    std::process::Command::new("git")
        .args(["cat-file", "-e", &format!("{ref_name}^{{commit}}")])
        .current_dir(root)
        .env("GIT_NO_LAZY_FETCH", "1")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

/// The REQ-2 refusal: the output folder named, nothing written yet.
fn unwritable(out: &Path) -> String {
    refused(&format!(
        "the output folder {} cannot be written",
        out.display()
    ))
}

/// Creates the output folder if missing and proves it can be written, before the first
/// prompt is written (REQ-2).
fn prepare_out(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|_| unwritable(out))?;
    let probe = out.join(".moai-eval-run-writable");
    std::fs::write(&probe, b"").map_err(|_| unwritable(out))?;
    std::fs::remove_file(&probe).map_err(|_| unwritable(out))?;
    Ok(())
}

/// The audit prompt of one record (a case or a control: the two are asked the same way, so a
/// control cannot be told apart from a case). It names the case id, the pull request, the
/// exact `head` and `base` refs and the repository they live in, and carries no answer key
/// (REQ-3).
fn audit_prompt(record: &Record, repository: &str) -> String {
    format!(
        "# Audit prompt {}\n\
         \n\
         You are auditing pull request {} of the repository at `{}`.\n\
         \n\
         The review-time refs of that pull request are held there:\n\
         \n\
         - base: `{}`\n\
         - head: `{}`\n\
         \n\
         Read the changes between `base` and `head` in that repository and look for the bug \
         that blocked or would have blocked the pull request. Answer with a findings list, \
         one finding per line, and a final verdict: `FAIL` when such a bug stands, `PASS` \
         when none does.\n",
        record.id(),
        record.text("pr"),
        repository,
        record.text("base"),
        record.text("head"),
    )
}

/// The style prompt of one record: the `translationese` sentence of a case or the control
/// `text`, with the language beside it. The polished sentence never enters (REQ-3).
fn style_prompt(record: &Record) -> String {
    let sentence = match record.kind {
        Kind::StyleCase => record.text("translationese"),
        _ => record.text("text"),
    };
    format!(
        "# Style prompt {}\n\
         \n\
         Rewrite the sentence below into the wording a working developer of {} uses — the \
         way the language is written in real work, never a literal translation of it.\n\
         \n\
         {}\n\
         \n\
         Answer with the polished sentence only.\n",
        record.id(),
        record.text("language"),
        sentence,
    )
}

// @cc:later the findings reader and scorer (score) of the SPEC's last slice replaces the stub
// refusal below; its refusal keeps its wording (the tests pin it), and the honest stub keeps
// naming the slice until it answers instead.
pub fn run(args: Args) -> Result<Value, String> {
    let root = args.project;
    match args.action {
        Action::Run { set, out } => {
            let Some(out) = out else {
                return Err(refused(
                    "run needs --out <dir>; the folder to write the prompts into",
                ));
            };
            let records = read_set(&root, set)?;
            // REQ-2: the folder exists and is writable before the first prompt is written.
            prepare_out(&out)?;
            // The repository the audit prompts name: the project folder, spelled so an
            // auditor can open it even when the command was given a relative `--project`.
            let repository = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
            let repository = repository.display().to_string();
            let mut files: Vec<String> = Vec::new();
            let mut missing_ref: Vec<String> = Vec::new();
            for record in &records {
                let id = record.id().to_string();
                // REQ-8: a ref the repository does not hold names the record and which ref,
                // skips the record and is counted in the report, never silently.
                let mut refs_held = true;
                for which in ["head", "base"] {
                    if let Some(field) = record.object.get(which) {
                        if !holds_ref(&root, field.as_str().unwrap_or_default()) {
                            missing_ref.push(format!("{id}:{which}"));
                            refs_held = false;
                        }
                    }
                }
                if !refs_held {
                    continue;
                }
                let body = match record.kind {
                    Kind::AuditCase | Kind::AuditControl => audit_prompt(record, &repository),
                    Kind::StyleCase | Kind::StyleControl => style_prompt(record),
                };
                let path = out.join(format!("{id}.md"));
                std::fs::write(&path, body).map_err(|_| unwritable(&out))?;
                files.push(format!("{id}.md"));
            }
            Ok(json!({
                "written": files.len(),
                "files": files,
                "missing_ref": missing_ref,
                "writes": true,
            }))
        }
        Action::Score { set, findings } => {
            if findings.is_none() {
                return Err(refused(
                    "score needs --findings <file>; the findings JSON to score",
                ));
            }
            read_set(&root, set)?;
            Err(refused(&format!(
                "{set} set score is not built yet in this slice; the findings reader arrives with the next slice",
            )))
        }
    }
}
