//! `eval` (SPEC-20261209-eval-run-score, slice A2): the registration shell of the two tracked
//! evaluation sets. `run` and `score` parse their command line and then read and validate the
//! whole set (REQ-4..REQ-7): every record carries the fields its kind needs, and the ids are
//! unique across the files and safe to name a prompt file with. Reading is bounded and never
//! follows a link, and a set that cannot be trusted refuses, naming the folder, the file or
//! the file and the record. After a set validates, `run` builds the prompts (REQ-1..REQ-3):
//! the output folder is created and proven writable before the first prompt, every `head`
//! and `base` ref is checked in the project's repository with `git cat-file -e <ref>^{commit}`
//! (lazy fetch off), and a record whose ref the repository does not hold is named `<id>:head`
//! or `<id>:base`, skipped and counted as `missing_ref`, never silently. `score` reads and
//! validates the findings file the same way (REQ-10), then scores it (REQ-9): a finding
//! counts as describing its case's bug when at least half of the answer key's distinctive
//! tokens appear in it — ASCII words of four or more characters minus the stopword list, or
//! runs of two or more Hangul syllables matched as substrings (D-3) — and the report
//! carries the held-out `recall_raw` and `recall_verdict` (style: every case), the controls'
//! over-flagging rate, the per-case descriptive counts with their roles and `missing_ref`.
//! The command line tests are `tests/eval_cli.rs`; the token rule's own tests live at the
//! end of this module.

use moai_cli::state_root;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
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
    ///
    /// Examples:{n}  moai eval run audit --out target/eval-audit-prompts
    Run {
        /// The evaluation set: `audit` or `style`.
        set: Set,
        /// The folder to write the prompts into (D-4: no default folder).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Score a findings file of the set and print the report.
    ///
    /// Examples:{n}  moai eval score audit --findings findings.json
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

/// One validated record of a set, what the prompt builder and the scorer consume: the kind
/// that names its prompt shape, the set file it was read from — the held-out file is what
/// makes an audit case a recall case (D-6) — and its fields as read.
struct Record {
    kind: Kind,
    file: &'static str,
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

    /// The record's role in the score report (D-6): the held-out audit cases score into the
    /// recalls and the tuning cases show their counts only, the style cases all score into
    /// the recalls, and the controls carry the over-flagging yard.
    fn role(&self) -> &'static str {
        match self.kind {
            Kind::AuditControl | Kind::StyleControl => "control",
            Kind::StyleCase => "case",
            Kind::AuditCase if self.file == "cases-heldout.json" => "heldout",
            Kind::AuditCase => "tuning",
        }
    }

    /// The answer key the record is scored against (REQ-9): the audit case's `answer_key`,
    /// the style case's `polished`. Only a case reaches this; a control carries no key.
    fn answer_key(&self) -> String {
        match self.kind {
            Kind::AuditCase => self.text("answer_key"),
            _ => self.text("polished"),
        }
    }

    /// Whether the record's role scores into the recalls (D-6): the audit held-out cases
    /// and every style case.
    fn enters_recall(&self) -> bool {
        matches!(self.role(), "heldout" | "case")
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
                file: name,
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
    let mut cmd = std::process::Command::new("git");
    cmd.args(["cat-file", "-e", &format!("{ref_name}^{{commit}}")])
        .current_dir(root)
        .env("GIT_NO_LAZY_FETCH", "1");
    scrub_git_env(&mut cmd);
    cmd.output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

/// The caller variables that would point git at another repository, inject configuration or
/// change how it discovers one: the same names the library's `moai_cli::identity` readers
/// remove with their `scrub_git_env`. That helper is `pub(crate)` of the library, so this
/// operation file keeps its own copy with the same list, switches the trace2 targets off
/// and fixes the locale the same way; the repository scan
/// `every_git_subprocess_in_src_is_scrubbed` reads this call by name.
///
/// @cc:careful: the two lists are kept in step by hand; change both or neither.
fn scrub_git_env(cmd: &mut std::process::Command) {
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

// ---------------------------------------------------------------------------------------------
// The scorer's token rule (REQ-9, D-3, ported from the removed `tools/audit_eval.py`).

/// The fraction of an answer key's distinctive tokens a finding must carry to count as
/// describing the bug (D-3, the removed tool's `TOKEN_FRACTION`): a ruler for comparing
/// runs, not a truth.
const DESCRIPTIVE_FRACTION: f64 = 0.5;

/// Words too common to carry a bug's identity (D-3, the removed tool's `STOPWORDS`,
/// recovered from history at `6a1934954f:tools/audit_eval.py`): only tokens of four or more
/// characters are distinctive at all.
const STOPWORDS: [&str; 26] = [
    "that", "this", "with", "from", "when", "then", "them", "there", "their", "into", "only",
    "never", "every", "have", "been", "were", "will", "would", "cannot", "could", "should",
    "still", "some", "more", "most", "over",
];

/// Whether `c` is a precomposed Hangul syllable (U+AC00..=U+D7A3), the block D-3 tokenizes;
/// jamo and older forms are out of the rule.
fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

/// Ends an ASCII run in [`distinctive_tokens`]: four or more characters outside the
/// stopword list become a token.
fn push_ascii_token(run: &str, tokens: &mut Vec<String>) {
    if run.len() >= 4 && !STOPWORDS.contains(&run) {
        tokens.push(run.to_string());
    }
}

/// Ends a Hangul run in [`distinctive_tokens`]: two or more syllables become one token
/// (D-3).
fn push_hangul_token(run: &str, tokens: &mut Vec<String>) {
    if run.chars().count() >= 2 {
        tokens.push(run.to_string());
    }
}

/// The distinctive tokens of an answer key (D-3): the ASCII words of four or more characters
/// the key holds, lowercased, minus the stopword list — and every run of two or more Hangul
/// syllables, which the scorer matches as a substring.
fn distinctive_tokens(answer_key: &str) -> Vec<String> {
    let lower = answer_key.to_lowercase();
    let mut tokens = Vec::new();
    let mut ascii = String::new();
    let mut hangul = String::new();
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
            push_hangul_token(&hangul, &mut tokens);
            hangul.clear();
            ascii.push(c);
        } else if is_hangul(c) {
            push_ascii_token(&ascii, &mut tokens);
            ascii.clear();
            hangul.push(c);
        } else {
            push_ascii_token(&ascii, &mut tokens);
            push_hangul_token(&hangul, &mut tokens);
            ascii.clear();
            hangul.clear();
        }
    }
    push_ascii_token(&ascii, &mut tokens);
    push_hangul_token(&hangul, &mut tokens);
    tokens
}

/// Whether `c` can extend a token run inside a finding: an ASCII word character or a Hangul
/// syllable, the two kinds the rule tokenizes. Every other character is a boundary.
fn token_word_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || is_hangul(c)
}

/// Whether `token` appears in the lowercased finding `low` (D-3): a Hangul token matches as
/// a plain substring; an ASCII token must stand as a word, with no ASCII word character and
/// no Hangul syllable beside it — `guard` never matches inside `safeguards`.
fn token_appears(low: &str, token: &str) -> bool {
    if token.starts_with(is_hangul) {
        return low.contains(token);
    }
    let mut from = 0;
    while let Some(at) = low[from..].find(token) {
        let start = from + at;
        let end = start + token.len();
        let beside = |c: Option<char>| c.is_some_and(token_word_char);
        if !beside(low[..start].chars().next_back()) && !beside(low[end..].chars().next()) {
            return true;
        }
        from = end;
    }
    false
}

/// Whether one finding describes `answer_key`'s bug (REQ-9): at least half of the key's
/// distinctive tokens appear in it. A key with no distinctive token describes nothing —
/// there is nothing to match against.
fn describes(answer_key: &str, finding: &str) -> bool {
    let tokens = distinctive_tokens(answer_key);
    if tokens.is_empty() {
        return false;
    }
    let low = finding.to_lowercase();
    let hits = tokens.iter().filter(|t| token_appears(&low, t)).count();
    hits as f64 / tokens.len() as f64 >= DESCRIPTIVE_FRACTION
}

/// How many of `findings` describe `answer_key`'s bug (REQ-9).
fn descriptive_count(answer_key: &str, findings: &[String]) -> usize {
    findings.iter().filter(|f| describes(answer_key, f)).count()
}

/// The recall pair over the scored cases (REQ-9, AC-8): the fraction of cases a finding
/// describes (`recall_raw`) and the fraction where a describing finding and a `FAIL`
/// verdict stand together (`recall_verdict`), or `null` twice when no case is scored. An
/// empty-findings `FAIL` enters neither numerator; a describing finding under `PASS` enters
/// the raw one only.
fn recalls(cases: &[(usize, Option<&str>)]) -> (Value, Value) {
    if cases.is_empty() {
        return (Value::Null, Value::Null);
    }
    let raw = cases.iter().filter(|(described, _)| *described > 0).count();
    let verdict = cases
        .iter()
        .filter(|(described, verdict)| *described > 0 && *verdict == Some("FAIL"))
        .count();
    let total = cases.len() as f64;
    (json!(raw as f64 / total), json!(verdict as f64 / total))
}

// ---------------------------------------------------------------------------------------------
// The findings reader (REQ-10).

/// One findings row (REQ-10): the final verdict of the case it names and the findings list.
struct FindingsRow {
    verdict: String,
    findings: Vec<String>,
}

/// The keys a findings row carries, exactly (REQ-10).
const FINDINGS_KEYS: [&str; 3] = ["case_id", "findings", "verdict"];

/// Reads and validates the findings file (REQ-10) before anything is scored: a bounded,
/// link-free read like the set files', then a JSON list of objects carrying exactly the keys
/// `case_id`, `findings` and `verdict`, `findings` a list of strings, `verdict` the word
/// `PASS` or `FAIL`, and every `case_id` a record of the set. `Err` is the refusal naming
/// the file and the row — its `case_id` where one stands, its position where none does. Two
/// rows naming one case score that case by the last row, as the removed tool read them.
fn read_findings(
    path: &Path,
    set: Set,
    known: &BTreeSet<String>,
) -> Result<BTreeMap<String, FindingsRow>, String> {
    let named = path.display().to_string();
    let bytes = read_bounded(path).map_err(|why| {
        refused(&format!(
            "the findings file {named} cannot be read: {}",
            why.word()
        ))
    })?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|_| refused(&format!("the findings file {named} is not valid JSON")))?;
    let list = value.as_array().ok_or_else(|| {
        refused(&format!(
            "the findings file {named} is not a list of findings rows"
        ))
    })?;
    let mut rows = BTreeMap::new();
    for (position, row) in list.iter().enumerate() {
        let object = row.as_object().ok_or_else(|| {
            refused(&format!(
                "the findings file {named}: record {} is not an object",
                position + 1
            ))
        })?;
        if object.len() != FINDINGS_KEYS.len()
            || FINDINGS_KEYS.iter().any(|key| !object.contains_key(*key))
        {
            let id = object.get("case_id").and_then(Value::as_str);
            return Err(refused(&format!(
                "the findings file {named}: {} does not carry exactly the keys case_id, \
                 findings and verdict",
                record_name(id, position)
            )));
        }
        let case_id = &object["case_id"];
        let held = case_id.as_str().is_some_and(|s| known.contains(s));
        if !held {
            let named_case = case_id
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| case_id.to_string());
            return Err(refused(&format!(
                "the findings file {named}: record {} names the case {named_case} the {set} \
                 set does not hold",
                position + 1
            )));
        }
        let case_id = case_id.as_str().unwrap_or_default();
        let findings = &object["findings"];
        let findings = match findings.as_array() {
            Some(list) if list.iter().all(Value::is_string) => list
                .iter()
                .map(|f| f.as_str().unwrap_or_default().to_string())
                .collect::<Vec<String>>(),
            _ => {
                return Err(refused(&format!(
                    "the findings file {named}: {} has findings that are not a list of strings",
                    record_name(Some(case_id), position)
                )));
            }
        };
        let verdict = &object["verdict"];
        let verdict_word = verdict
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| verdict.to_string());
        if verdict_word != "PASS" && verdict_word != "FAIL" {
            return Err(refused(&format!(
                "the findings file {named}: {} has the verdict {verdict_word}, not PASS or FAIL",
                record_name(Some(case_id), position)
            )));
        }
        rows.insert(
            case_id.to_string(),
            FindingsRow {
                verdict: verdict_word,
                findings,
            },
        );
    }
    Ok(rows)
}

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
            let Some(findings) = findings else {
                return Err(refused(
                    "score needs --findings <file>; the findings JSON to score",
                ));
            };
            let records = read_set(&root, set)?;
            // REQ-10: every row of the findings file names a record the set holds.
            let known: BTreeSet<String> = records.iter().map(|r| r.id().to_string()).collect();
            let rows = read_findings(&findings, set, &known)?;
            // REQ-8, as in run: a ref the repository does not hold names the record and
            // which ref, skips the record and is counted in the report, never silently.
            let mut missing_ref = Vec::new();
            let mut skipped: BTreeSet<&str> = BTreeSet::new();
            for record in &records {
                for which in ["head", "base"] {
                    if let Some(field) = record.object.get(which) {
                        if !holds_ref(&root, field.as_str().unwrap_or_default()) {
                            missing_ref.push(format!("{}:{which}", record.id()));
                            skipped.insert(record.id());
                        }
                    }
                }
            }
            // The report (REQ-9, D-6): every record left shows with its role — a case with
            // its descriptive-finding count and verdict, a control with its over-flagging —
            // the recalls run over the held-out audit cases and every style case, and the
            // over-flagging rate runs over the controls.
            let mut cases = Vec::new();
            let mut recall_cases: Vec<(usize, Option<&str>)> = Vec::new();
            let mut controls = 0usize;
            let mut flagged = 0usize;
            for record in &records {
                let id = record.id();
                if skipped.contains(id) {
                    continue;
                }
                if record.role() == "control" {
                    let flagged_row = rows.get(id).is_some_and(|row| !row.findings.is_empty());
                    if flagged_row {
                        flagged += 1;
                    }
                    controls += 1;
                    cases.push(json!({"id": id, "role": "control", "flagged": flagged_row}));
                } else {
                    let role = record.role();
                    let key = record.answer_key();
                    let (described, verdict) = match rows.get(id) {
                        Some(row) => (
                            descriptive_count(&key, &row.findings),
                            Some(row.verdict.as_str()),
                        ),
                        None => (0, None),
                    };
                    if record.enters_recall() {
                        recall_cases.push((described, verdict));
                    }
                    cases.push(json!({
                        "id": id,
                        "role": role,
                        "described": described,
                        "verdict": verdict,
                    }));
                }
            }
            let (recall_raw, recall_verdict) = recalls(&recall_cases);
            let controls_over_flagged = if controls > 0 {
                json!(flagged as f64 / controls as f64)
            } else {
                Value::Null
            };
            Ok(json!({
                "action": "score",
                "set": set.word(),
                "recall_raw": recall_raw,
                "recall_verdict": recall_verdict,
                "controls_over_flagged": controls_over_flagged,
                "cases": cases,
                "missing_ref": missing_ref,
                "writes": false,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-3: the ASCII tokens of a key are its `[a-z0-9_]{4,}` words lowercased, minus the
    /// stopword list; shorter words and stopwords never carry a token.
    #[test]
    fn ascii_tokens_are_long_words_minus_the_stopwords() {
        assert_eq!(
            distinctive_tokens("The guard never blocks the delete"),
            ["guard", "blocks", "delete"]
        );
        // Upper case folds; underscore and digits stay word characters; three characters
        // stay short.
        assert_eq!(distinctive_tokens("GUARD_2 x5 held"), ["guard_2", "held"]);
        // A stopword on its own names nothing: `cannot` drops out of the tokens.
        assert_eq!(
            distinctive_tokens("the write cannot be undone"),
            ["write", "undone"]
        );
    }

    /// D-3: in a Korean key the tokens are the runs of two or more Hangul syllables, taken
    /// whole; a lone syllable is no token; the two kinds mix.
    #[test]
    fn korean_tokens_are_whole_runs_of_two_or_more_syllables() {
        assert_eq!(
            distinctive_tokens("새 브랜치를 만들었어요"),
            ["브랜치를", "만들었어요"]
        );
        // A lone syllable names nothing; two syllables already do.
        assert_eq!(distinctive_tokens("새"), Vec::<String>::new());
        assert_eq!(distinctive_tokens("새 가지"), ["가지"]);
        assert_eq!(
            distinctive_tokens("cargo test 돌려서 깨졌어요"),
            ["cargo", "test", "돌려서", "깨졌어요"]
        );
    }

    /// REQ-9: a finding describes when at least half of the key's distinctive tokens appear
    /// in it — two of three carries, one of three does not, one of two carries (the 0.5
    /// boundary is "at least"), an ASCII token never matches inside a longer word, a Hangul
    /// token matches as a plain substring, and a key with no distinctive token describes
    /// nothing even verbatim.
    #[test]
    fn a_finding_describes_at_half_the_tokens() {
        let key = "the guard never blocks the delete";
        assert!(describes(key, "guard and delete"));
        assert!(!describes(key, "the guard held"));
        assert!(!describes(key, "nothing lands here"));
        let two = "guard blocks";
        assert!(describes(two, "the guard held"));
        assert!(!describes(two, "nothing lands here"));
        // The word boundary: `guard` inside `safeguards` and `blocks` inside `unblocks`
        // name nothing.
        assert!(!describes(two, "safeguards unblocks"));
        // The Hangul tokens are substrings: one of the two runs carries.
        let ko = "새 브랜치를 만들었어요";
        assert!(describes(ko, "가지를 새로 만들었어요"));
        assert!(!describes(ko, "가지를 새로 만들었네요"));
        // No distinctive token, nothing describes.
        assert!(!describes("to be or not to be", "to be or not to be"));
        // The per-case count is the describing findings of one case.
        assert_eq!(
            descriptive_count(
                key,
                &[
                    "guard and delete".to_string(),
                    "nothing lands here".to_string()
                ]
            ),
            1
        );
    }

    /// REQ-9 (AC-8): the recalls count describing findings and FAIL verdicts separately — a
    /// describing finding under `PASS` enters `recall_raw` only, an empty-findings `FAIL`
    /// enters neither numerator (the case still sits in the denominator), and no scored
    /// case at all is `null` twice.
    #[test]
    fn the_recalls_split_describing_from_the_verdict() {
        // Per scored case: a describing FAIL, an empty FAIL, a describing PASS, an empty
        // PASS.
        let cases = [
            (1usize, Some("FAIL")),
            (0usize, Some("FAIL")),
            (1usize, Some("PASS")),
            (0usize, Some("PASS")),
        ];
        let (raw, verdict) = recalls(&cases);
        assert_eq!(raw, json!(0.5));
        assert_eq!(verdict, json!(0.25));
        assert_eq!(recalls(&[]), (Value::Null, Value::Null));
    }
}
