//! `improve-eval` (SPEC-20261121-self-improvement-loop, slice S3): lists the project's evaluation
//! cases with a digest, and judges recorded before and after runs with deterministic checkers.
//! It reads only: it writes nothing, starts no process, calls no model and uses no network. The
//! command line tests are `tests/improve_eval_cli.rs`.

use moai_cli::{redact, state_root};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Judge recorded runs against the evaluation cases
///
/// Without `--results`, lists the regular `*.json` cases of the project's evaluation folder (at
/// most 20) with their sha-256 values and an `eval_digest`. With `--results` and that digest,
/// checks the recorded before and after runs of each case and prints one verdict: `accept`,
/// `reject`, `needs_human` or `blocked`. Nothing is run and nothing is written (`writes: false`);
/// the exit code is 0 for every verdict.
#[derive(clap::Args)]
pub struct Args {
    /// The project folder.
    #[arg(default_value = ".")]
    project: PathBuf,
    /// The recorded runs of each case before and after the change, a JSON file.
    #[arg(long, requires = "eval_digest")]
    results: Option<PathBuf>,
    /// The `eval_digest` the listing printed before the runs were made.
    #[arg(long, requires = "results")]
    eval_digest: Option<String>,
    /// The triggering case: a case file outside the evaluation folder.
    #[arg(long)]
    trigger: Option<PathBuf>,
}

pub const OPERATION: &str = "improve.eval";

/// The folder of the cases below the project state folder.
const EVALS: &str = "improve/evals";
/// The bytes of a case file and of the results file that are read.
const CASE_BYTES: u64 = 64 * 1024;
const RESULTS_BYTES: u64 = 4 * 1024 * 1024;
/// The most cases the folder may hold.
const MAX_CASES: usize = 20;
/// The runs of one phase of a case, and how many of them decide it.
const RUNS: usize = 3;
const MAJORITY: usize = 2;
/// The limits of the case and result shapes.
const MAX_CHECKS: usize = 8;
const MAX_LINES: usize = 200;
const ADVICE_CHARS: usize = 200;
const ID_CHARS: usize = 40;
const TITLE_CHARS: usize = 120;
const INPUT_CHARS: usize = 4096;

/// A refusal: `invalid_input`, and no verdict is printed.
fn refused(why: &str) -> String {
    format!("improve-eval refused: {why}")
}

// ---------------------------------------------------------------------------------------------
// Cases and checks.

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Regression,
    Trigger,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Regression => "regression",
            Kind::Trigger => "trigger",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Check {
    ExitCode(i64),
    FileExists(String),
    FileAbsent(String),
    FileSha256(String, String),
    LineEquals(String),
    LineContains(String),
}

#[derive(Debug, Clone, PartialEq)]
struct Case {
    id: String,
    kind: Kind,
    checks: Vec<Check>,
}

/// A case with the name (as bytes) and the hash of the file it was read from.
struct Listed {
    file: Vec<u8>,
    sha256: String,
    case: Case,
}

impl Listed {
    fn json(&self) -> Value {
        json!({
            "id": self.case.id, "kind": self.case.kind.word(),
            "checks": self.case.checks.len(), "sha256": self.sha256,
        })
    }
}

#[derive(Debug, PartialEq)]
enum CaseFault {
    Invalid,
    UnknownCheck,
}

/// Whether `object` holds each key of `required` and nothing but those and `optional`.
fn keys_are(object: &Map<String, Value>, required: &[&str], optional: &[&str]) -> bool {
    required.iter().all(|k| object.contains_key(*k))
        && object
            .keys()
            .all(|k| required.contains(&k.as_str()) || optional.contains(&k.as_str()))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= ID_CHARS
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A relative path of plain components only: no root, no `.` and no `..`.
fn plain_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\0')
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

fn text_of(value: &Value, limit: usize) -> Option<&str> {
    value.as_str().filter(|s| s.chars().count() <= limit)
}

fn parse_check(value: &Value) -> Result<Check, CaseFault> {
    let object = value.as_object().ok_or(CaseFault::Invalid)?;
    let kind = object
        .get("kind")
        .and_then(Value::as_str)
        .ok_or(CaseFault::Invalid)?;
    let word = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or(CaseFault::Invalid)
    };
    let check = match kind {
        "exit_code" if keys_are(object, &["kind", "equals"], &[]) => {
            Check::ExitCode(object["equals"].as_i64().ok_or(CaseFault::Invalid)?)
        }
        "file" => {
            let path = word("path")?;
            if !plain_relative(&path) {
                return Err(CaseFault::Invalid);
            }
            if keys_are(object, &["kind", "path", "state"], &[]) {
                match word("state")?.as_str() {
                    "exists" => Check::FileExists(path),
                    "absent" => Check::FileAbsent(path),
                    _ => return Err(CaseFault::Invalid),
                }
            } else if keys_are(object, &["kind", "path", "sha256"], &[]) {
                let sha = word("sha256")?;
                if !is_hex64(&sha) {
                    return Err(CaseFault::Invalid);
                }
                Check::FileSha256(path, sha)
            } else {
                return Err(CaseFault::Invalid);
            }
        }
        "output_line" if keys_are(object, &["kind", "equals"], &[]) => {
            Check::LineEquals(word("equals")?)
        }
        "output_line" if keys_are(object, &["kind", "contains"], &[]) => {
            Check::LineContains(word("contains")?)
        }
        "exit_code" | "output_line" => return Err(CaseFault::Invalid),
        _ => return Err(CaseFault::UnknownCheck),
    };
    Ok(check)
}

/// The case file v1 (SPEC D15).
fn parse_case(bytes: &[u8]) -> Result<Case, CaseFault> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| CaseFault::Invalid)?;
    let object = value.as_object().ok_or(CaseFault::Invalid)?;
    if !keys_are(
        object,
        &["v", "id", "kind", "title", "input", "checks"],
        &[],
    ) || object["v"].as_u64() != Some(1)
        || text_of(&object["title"], TITLE_CHARS).is_none()
        || text_of(&object["input"], INPUT_CHARS).is_none()
    {
        return Err(CaseFault::Invalid);
    }
    let id = object["id"]
        .as_str()
        .filter(|id| valid_id(id))
        .ok_or(CaseFault::Invalid)?;
    let kind = match object["kind"].as_str() {
        Some("regression") => Kind::Regression,
        Some("trigger") => Kind::Trigger,
        _ => return Err(CaseFault::Invalid),
    };
    let checks = object["checks"].as_array().ok_or(CaseFault::Invalid)?;
    if checks.is_empty() || checks.len() > MAX_CHECKS {
        return Err(CaseFault::Invalid);
    }
    Ok(Case {
        id: id.to_string(),
        kind,
        checks: checks.iter().map(parse_check).collect::<Result<_, _>>()?,
    })
}

// ---------------------------------------------------------------------------------------------
// Reading, never following a link.

#[derive(Debug)]
enum Unread {
    Link,
    NotAFile,
    TooLarge,
    Failed,
}

impl Unread {
    fn word(&self) -> &'static str {
        match self {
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
        .map_err(|e| {
            if e.raw_os_error() == Some(libc::ELOOP) {
                Unread::Link
            } else {
                Unread::Failed
            }
        })
}

#[cfg(not(unix))]
fn open_plain(path: &Path) -> Result<std::fs::File, Unread> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| Unread::Failed)?;
    if meta.file_type().is_symlink() {
        return Err(Unread::Link);
    }
    std::fs::File::open(path).map_err(|_| Unread::Failed)
}

/// The bytes of the regular file at `path`, at most `limit` of them.
fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, Unread> {
    let file = open_plain(path)?;
    if !file.metadata().map_err(|_| Unread::Failed)?.is_file() {
        return Err(Unread::NotAFile);
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Unread::Failed)?;
    if bytes.len() as u64 > limit {
        return Err(Unread::TooLarge);
    }
    Ok(bytes)
}

fn sha_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The cases of the folder sorted by file name, or why they cannot be trusted.
struct Folder {
    cases: Vec<Listed>,
    blocked: Vec<String>,
}

impl Folder {
    fn blocked(reason: String) -> Self {
        Folder {
            cases: Vec::new(),
            blocked: vec![reason],
        }
    }
}

/// Reads the evaluation folder. `Err` is a refusal (more than [`MAX_CASES`] cases); a link or
/// anything that is no case blocks. No folder means no case.
fn read_folder(root: &Path) -> Result<Folder, String> {
    let dir = state_root::path(root, EVALS);
    // No component below the project folder may be a link.
    let below = dir.strip_prefix(root).unwrap_or(&dir);
    let mut walked = root.to_path_buf();
    for part in below.components() {
        walked.push(part);
        match std::fs::symlink_metadata(&walked) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Folder {
                    cases: Vec::new(),
                    blocked: Vec::new(),
                })
            }
            Err(_) => return Ok(Folder::blocked("not_a_folder: unreadable".into())),
            Ok(meta) if meta.file_type().is_symlink() => {
                return Ok(Folder::blocked(
                    "link: the evaluation folder or one above it".into(),
                ))
            }
            Ok(meta) if !meta.is_dir() => {
                return Ok(Folder::blocked(
                    "not_a_folder: the evaluation folder".into(),
                ))
            }
            Ok(_) => {}
        }
    }
    let unlisted = || refused("the evaluation folder cannot be listed");
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|_| unlisted())? {
        let name = entry.map_err(|_| unlisted())?.file_name();
        if Path::new(&name).extension().is_some_and(|e| e == "json") {
            names.push(name);
        }
    }
    if names.len() > MAX_CASES {
        return Err(refused(&format!(
            "the evaluation folder holds more than {MAX_CASES} cases"
        )));
    }
    names.sort();
    let mut folder = Folder {
        cases: Vec::new(),
        blocked: Vec::new(),
    };
    let mut ids = BTreeSet::new();
    for name in names {
        let path = dir.join(&name);
        let shown = name.to_string_lossy().into_owned();
        // Looked at before the open, so a folder or a pipe is named for what it is.
        let read = match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => Err(Unread::Link),
            Ok(meta) if !meta.is_file() => Err(Unread::NotAFile),
            _ => read_bounded(&path, CASE_BYTES),
        };
        let bytes = match read {
            Ok(bytes) => bytes,
            Err(why) => {
                let code = match why {
                    Unread::Link => "link",
                    Unread::TooLarge => "case_too_large",
                    Unread::NotAFile | Unread::Failed => "not_a_file",
                };
                folder.blocked.push(format!("{code}: {shown}"));
                continue;
            }
        };
        match parse_case(&bytes) {
            Err(CaseFault::UnknownCheck) => folder.blocked.push(format!("unknown_check: {shown}")),
            Err(CaseFault::Invalid) => folder.blocked.push(format!("invalid_case: {shown}")),
            Ok(case) if !ids.insert(case.id.clone()) => folder
                .blocked
                .push(format!("invalid_case: {shown} repeats an id")),
            Ok(case) => folder.cases.push(Listed {
                file: name.as_encoded_bytes().to_vec(),
                sha256: sha_hex(&bytes),
                case,
            }),
        }
    }
    Ok(folder)
}

/// The digest of the folder: the file names and hashes in name order.
fn eval_digest(cases: &[Listed]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"improve-eval@1\0");
    for listed in cases {
        hasher.update(&listed.file);
        hasher.update([0]);
        hasher.update(listed.sha256.as_bytes());
        hasher.update([0]);
    }
    format!("sha256:{:x}", hasher.finalize())
}

fn read_trigger(path: &Path) -> Result<Listed, String> {
    let bytes = read_bounded(path, CASE_BYTES).map_err(|why| match why {
        Unread::TooLarge => refused("the trigger is over 64 KiB"),
        why => refused(&format!("the trigger is {}", why.word())),
    })?;
    let case = parse_case(&bytes).map_err(|_| refused("the trigger is not a case file"))?;
    Ok(Listed {
        file: Vec::new(),
        sha256: sha_hex(&bytes),
        case,
    })
}

// ---------------------------------------------------------------------------------------------
// The recorded runs.

#[derive(Debug, Default, Clone, PartialEq)]
struct Run {
    exit_code: Option<i64>,
    /// Per relative path: whether it was there and, when recorded, its sha-256.
    files: BTreeMap<String, (bool, Option<String>)>,
    output: Option<Vec<String>>,
}

#[derive(Debug, Default)]
struct Recorded {
    before: Vec<Run>,
    after: Vec<Run>,
}

struct Results {
    plan_digest: String,
    advice: Option<String>,
    cases: BTreeMap<String, Recorded>,
}

fn shape(what: &str) -> String {
    refused(&format!("the results file {what}"))
}

fn parse_run(value: &Value) -> Result<Run, String> {
    let bad = || shape("holds a run of another shape");
    let object = value.as_object().ok_or_else(bad)?;
    if !keys_are(object, &[], &["exit_code", "files", "output"]) {
        return Err(bad());
    }
    let mut run = Run::default();
    if let Some(code) = object.get("exit_code") {
        run.exit_code = Some(code.as_i64().ok_or_else(bad)?);
    }
    if let Some(files) = object.get("files") {
        for (path, seen) in files.as_object().ok_or_else(bad)? {
            let seen = seen.as_object().ok_or_else(bad)?;
            if !keys_are(seen, &["exists"], &["sha256"]) {
                return Err(bad());
            }
            let exists = seen["exists"].as_bool().ok_or_else(bad)?;
            let sha = match seen.get("sha256") {
                None => None,
                Some(sha) => Some(sha.as_str().filter(|s| is_hex64(s)).ok_or_else(bad)?),
            };
            run.files
                .insert(path.clone(), (exists, sha.map(str::to_string)));
        }
    }
    if let Some(output) = object.get("output") {
        let lines = output.as_array().ok_or_else(bad)?;
        if lines.len() > MAX_LINES {
            return Err(shape("holds a run with more than 200 output lines"));
        }
        let lines = lines
            .iter()
            .map(|l| l.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>();
        run.output = Some(lines.ok_or_else(bad)?);
    }
    Ok(run)
}

fn parse_phase(value: &Value) -> Result<Vec<Run>, String> {
    let runs = value
        .as_array()
        .ok_or_else(|| shape("holds a phase that is not a list"))?;
    if runs.len() > RUNS {
        return Err(shape(&format!("holds a phase with more than {RUNS} runs")));
    }
    runs.iter().map(parse_run).collect()
}

/// The results file v1 (SPEC D15). No refusal repeats a value of the file.
fn parse_results(bytes: &[u8]) -> Result<Results, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| shape("is not JSON"))?;
    let object = value.as_object().ok_or_else(|| shape("is not an object"))?;
    if !keys_are(object, &["v", "plan_digest", "cases"], &["advice"])
        || object["v"].as_u64() != Some(1)
    {
        return Err(shape("has a missing or unknown field, or another version"));
    }
    let plan_digest = object["plan_digest"]
        .as_str()
        .filter(|d| d.strip_prefix("sha256:").is_some_and(is_hex64))
        .ok_or_else(|| shape("has a plan_digest that is no sha256 value"))?;
    let advice = match object.get("advice") {
        None => None,
        Some(advice) => Some(
            advice
                .as_str()
                .ok_or_else(|| shape("has an advice that is no text"))?,
        ),
    };
    let mut cases = BTreeMap::new();
    let listed = object["cases"]
        .as_array()
        .ok_or_else(|| shape("has cases that are not a list"))?;
    for case in listed {
        let case = case
            .as_object()
            .filter(|c| keys_are(c, &["id", "before", "after"], &[]))
            .ok_or_else(|| shape("holds a case of another shape"))?;
        let id = case["id"]
            .as_str()
            .filter(|id| valid_id(id))
            .ok_or_else(|| shape("holds a case id of another shape"))?;
        let recorded = Recorded {
            before: parse_phase(&case["before"])?,
            after: parse_phase(&case["after"])?,
        };
        if cases.insert(id.to_string(), recorded).is_some() {
            return Err(shape("names a case twice"));
        }
    }
    Ok(Results {
        plan_digest: plan_digest.to_string(),
        advice: advice.map(str::to_string),
        cases,
    })
}

// ---------------------------------------------------------------------------------------------
// The checkers: recorded values only, never a path or a command.

#[derive(Debug, Clone, Copy, PartialEq)]
enum Outcome {
    Pass,
    Fail,
    Undecided,
}

impl Outcome {
    fn word(self) -> &'static str {
        match self {
            Outcome::Pass => "pass",
            Outcome::Fail => "fail",
            Outcome::Undecided => "undecided",
        }
    }

    fn of(holds: bool) -> Self {
        if holds {
            Outcome::Pass
        } else {
            Outcome::Fail
        }
    }
}

/// One check on one run. A field the run did not record leaves it undecided.
fn check_run(check: &Check, run: &Run) -> Outcome {
    let line = |holds: &dyn Fn(&str) -> bool| match &run.output {
        None => Outcome::Undecided,
        Some(lines) => Outcome::of(lines.iter().any(|l| holds(l))),
    };
    let file = |path: &str| run.files.get(path);
    match check {
        Check::ExitCode(code) => run
            .exit_code
            .map_or(Outcome::Undecided, |got| Outcome::of(got == *code)),
        Check::FileExists(path) => {
            file(path).map_or(Outcome::Undecided, |(exists, _)| Outcome::of(*exists))
        }
        Check::FileAbsent(path) => {
            file(path).map_or(Outcome::Undecided, |(exists, _)| Outcome::of(!*exists))
        }
        Check::FileSha256(path, sha) => match file(path) {
            None => Outcome::Undecided,
            Some((false, _)) => Outcome::Fail,
            Some((true, None)) => Outcome::Undecided,
            Some((true, Some(got))) => Outcome::of(got == sha),
        },
        Check::LineEquals(text) => line(&|l| l == text),
        Check::LineContains(text) => line(&|l| l.contains(text.as_str())),
    }
}

/// What the runs of one phase say, and whether some check lacked its observation.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Phase {
    outcome: Outcome,
    missing: bool,
}

/// A run fails when a check fails, else it is undecided when a check is. Three runs are decided
/// by two of them; any other count of runs is undecided.
fn phase(checks: &[Check], runs: &[Run]) -> Phase {
    let (mut passed, mut failed, mut missing) = (0, 0, false);
    for run in runs {
        let outcomes: Vec<Outcome> = checks.iter().map(|c| check_run(c, run)).collect();
        missing |= outcomes.contains(&Outcome::Undecided);
        if outcomes.contains(&Outcome::Fail) {
            failed += 1;
        } else if !outcomes.contains(&Outcome::Undecided) {
            passed += 1;
        }
    }
    let outcome = if runs.len() != RUNS {
        Outcome::Undecided
    } else if passed >= MAJORITY {
        Outcome::Pass
    } else if failed >= MAJORITY {
        Outcome::Fail
    } else {
        Outcome::Undecided
    };
    Phase { outcome, missing }
}

struct Judged {
    verdict: &'static str,
    reasons: Vec<String>,
    cases: Vec<Value>,
}

/// The verdict over every case. A trigger case (the `--trigger` file, or a folder case of that
/// kind) has to pass after; a regression case must not turn from passing to failing. Without such
/// a reason, a person is needed when no case was judged, when anything is undecided or
/// unobserved, or when a case still fails after; only then is it `accept`.
fn judge(cases: &[(&Case, bool)], recorded: &BTreeMap<String, Recorded>) -> Judged {
    let none = Recorded::default();
    let (mut rejects, mut human, mut shown) = (Vec::new(), Vec::new(), Vec::new());
    if cases.is_empty() {
        human.push("no_case: nothing was judged".to_string());
    }
    for (case, given) in cases {
        let runs = recorded.get(&case.id).unwrap_or(&none);
        let before = phase(&case.checks, &runs.before);
        let after = phase(&case.checks, &runs.after);
        if *given || case.kind == Kind::Trigger {
            if after.outcome != Outcome::Pass {
                rejects.push(format!("trigger_not_passed: {}", case.id));
            }
        } else if before.outcome == Outcome::Pass && after.outcome == Outcome::Fail {
            rejects.push(format!("regression: {}", case.id));
        } else if before.outcome == Outcome::Fail && after.outcome == Outcome::Fail {
            human.push(format!("still_failing: {}", case.id));
        }
        for (name, seen) in [("before", before), ("after", after)] {
            if seen.outcome == Outcome::Undecided {
                human.push(format!("undecided: {} {name}", case.id));
            } else if seen.missing {
                human.push(format!("missing_observation: {} {name}", case.id));
            }
        }
        shown.push(json!({
            "id": case.id, "kind": case.kind.word(), "trigger": given,
            "before": before.outcome.word(), "after": after.outcome.word(),
        }));
    }
    let (verdict, reasons) = if !rejects.is_empty() {
        ("reject", rejects)
    } else if !human.is_empty() {
        ("needs_human", human)
    } else {
        ("accept", Vec::new())
    };
    Judged {
        verdict,
        reasons,
        cases: shown,
    }
}

/// The advice of the results file: a side record that no rule reads, redacted and then cut.
fn advice_shown(advice: &str) -> String {
    redact::redact_secret_shapes(advice)
        .chars()
        .take(ADVICE_CHARS)
        .collect()
}

fn blocked(reasons: Vec<String>) -> Value {
    json!({"action": "judge", "verdict": "blocked", "reasons": reasons, "writes": false})
}

pub fn run(args: Args) -> Result<Value, String> {
    let root = std::fs::canonicalize(&args.project)
        .map_err(|_| moai_cli::contract::PROJECT_PATH_UNAVAILABLE.to_string())?;
    let folder = read_folder(&root)?;
    let trigger = args.trigger.as_deref().map(read_trigger).transpose()?;
    // A folder that cannot be trusted blocks before any result is read.
    if !folder.blocked.is_empty() {
        return match args.results {
            Some(_) => Ok(blocked(folder.blocked)),
            None => Err(refused(&format!(
                "the evaluation folder cannot be listed: {}",
                folder.blocked.join(", ")
            ))),
        };
    }
    let digest = eval_digest(&folder.cases);
    // clap gives `--results` and `--eval-digest` together or not at all.
    if args.eval_digest.as_deref().is_some_and(|d| d != digest) {
        return Ok(blocked(vec![format!(
            "eval_digest_differs: the folder now holds {} cases with {digest}",
            folder.cases.len()
        )]));
    }
    let mut cases: Vec<(&Case, bool)> = folder.cases.iter().map(|l| (&l.case, false)).collect();
    if let Some(trigger) = &trigger {
        if cases.iter().any(|(c, _)| c.id == trigger.case.id) {
            return Err(refused(
                "the trigger has the same id as a case in the folder",
            ));
        }
        cases.push((&trigger.case, true));
    }
    let Some(file) = args.results.as_deref() else {
        return Ok(json!({
            "action": "list",
            "cases": folder.cases.iter().map(Listed::json).collect::<Vec<_>>(),
            "eval_digest": digest,
            "trigger": trigger.as_ref().map(Listed::json),
            "writes": false,
        }));
    };
    let bytes =
        read_bounded(file, RESULTS_BYTES).map_err(|why| shape(&format!("is {}", why.word())))?;
    let results = parse_results(&bytes)?;
    if results
        .cases
        .keys()
        .any(|id| !cases.iter().any(|(c, _)| &c.id == id))
    {
        return Err(shape("names a case that is neither listed nor the trigger"));
    }
    let judged = judge(&cases, &results.cases);
    Ok(json!({
        "action": "judge",
        "verdict": judged.verdict,
        "reasons": judged.reasons,
        "cases": judged.cases,
        "plan_digest": results.plan_digest,
        "eval_digest": digest,
        "trigger": trigger.as_ref().map(Listed::json),
        "advice": results.advice.as_deref().map(advice_shown),
        "writes": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn seen(value: Value) -> Run {
        parse_run(&value).unwrap()
    }

    #[test]
    fn improve_eval_each_check_kind_passes_fails_and_is_undecided() {
        let f = || "out/a.txt".to_string();
        let there = |sha: &str| json!({"files": {"out/a.txt": {"exists": true, "sha256": sha}}});
        let gone = json!({"files": {"out/a.txt": {"exists": false}}});
        let unhashed = json!({"files": {"out/a.txt": {"exists": true}}});
        let lines = json!({"output": ["built ok", "done"]});
        let nothing = json!({});
        use Outcome::{Fail, Pass, Undecided};
        let table: Vec<(Check, Value, Outcome)> = vec![
            (Check::ExitCode(0), json!({"exit_code": 0}), Pass),
            (Check::ExitCode(0), json!({"exit_code": 1}), Fail),
            (Check::ExitCode(0), nothing.clone(), Undecided),
            (Check::FileExists(f()), there(SHA), Pass),
            (Check::FileExists(f()), gone.clone(), Fail),
            (Check::FileExists(f()), nothing.clone(), Undecided),
            (Check::FileAbsent(f()), gone.clone(), Pass),
            (Check::FileAbsent(f()), there(SHA), Fail),
            (Check::FileAbsent(f()), nothing.clone(), Undecided),
            (Check::FileSha256(f(), SHA.into()), there(SHA), Pass),
            (Check::FileSha256(f(), SHA.into()), there(OTHER), Fail),
            (Check::FileSha256(f(), SHA.into()), gone.clone(), Fail),
            (Check::FileSha256(f(), SHA.into()), unhashed, Undecided),
            (
                Check::FileSha256(f(), SHA.into()),
                nothing.clone(),
                Undecided,
            ),
            (Check::LineEquals("done".into()), lines.clone(), Pass),
            (Check::LineEquals("built".into()), lines.clone(), Fail),
            (Check::LineEquals("done".into()), nothing.clone(), Undecided),
            (Check::LineContains("built".into()), lines.clone(), Pass),
            (Check::LineContains("red".into()), lines, Fail),
            (Check::LineContains("x".into()), json!({"output": []}), Fail),
            (Check::LineContains("x".into()), nothing, Undecided),
        ];
        for (check, run, expected) in table {
            assert_eq!(
                check_run(&check, &seen(run.clone())),
                expected,
                "{check:?} on {run}"
            );
        }
    }

    #[test]
    fn improve_eval_two_of_three_runs_decide_and_other_counts_do_not() {
        let checks = [Check::ExitCode(0)];
        let runs = |codes: &[i64]| -> Vec<Run> {
            codes
                .iter()
                .map(|c| seen(json!({"exit_code": c})))
                .collect()
        };
        let outcome = |codes: &[i64]| phase(&checks, &runs(codes)).outcome;
        assert_eq!(outcome(&[0, 0, 1]), Outcome::Pass);
        assert_eq!(outcome(&[0, 1, 1]), Outcome::Fail);
        assert_eq!(outcome(&[0, 0]), Outcome::Undecided);
        assert_eq!(outcome(&[0, 0, 0, 0]), Outcome::Undecided);
        assert_eq!(outcome(&[]), Outcome::Undecided);
        let mut split = runs(&[0, 1]);
        split.push(Run::default());
        assert_eq!(
            phase(&checks, &split),
            Phase {
                outcome: Outcome::Undecided,
                missing: true
            }
        );
    }

    #[test]
    fn improve_eval_a_failed_check_fails_its_run_and_a_missing_one_is_kept() {
        let checks = [Check::ExitCode(0), Check::LineEquals("done".into())];
        let failed = seen(json!({"exit_code": 1}));
        let got = phase(&checks, &[failed.clone(), failed.clone(), failed]);
        assert_eq!(
            got,
            Phase {
                outcome: Outcome::Fail,
                missing: true
            }
        );
    }

    #[test]
    fn improve_eval_a_case_of_another_shape_is_named_for_what_it_is() {
        let with = |checks: Value| {
            let case = json!({
                "v": 1, "id": "a", "kind": "regression", "title": "t", "input": "i",
                "checks": checks,
            });
            parse_case(case.to_string().as_bytes()).map(|c| c.checks.len())
        };
        let one = json!({"kind": "exit_code", "equals": 0});
        assert_eq!(with(json!(vec![one.clone(); 8])), Ok(8));
        assert_eq!(with(json!(vec![one.clone(); 9])), Err(CaseFault::Invalid));
        assert_eq!(with(json!([])), Err(CaseFault::Invalid));
        for invalid in [
            json!([{"kind": "exit_code", "equals": "0"}]),
            json!([{"kind": "exit_code", "equals": 0, "more": 1}]),
            json!([{"kind": "file", "path": "../x", "state": "exists"}]),
            json!([{"kind": "file", "path": "/etc/hosts", "state": "exists"}]),
            json!([{"kind": "file", "path": "x", "state": "exists", "sha256": SHA}]),
            json!([{"kind": "file", "path": "x", "sha256": "AB"}]),
            json!([{"kind": "output_line"}]),
        ] {
            assert_eq!(with(invalid.clone()), Err(CaseFault::Invalid), "{invalid}");
        }
        assert_eq!(
            with(json!([{"kind": "regex", "matches": "a"}])),
            Err(CaseFault::UnknownCheck)
        );
        let extra = json!({
            "v": 1, "id": "a", "kind": "regression", "title": "t", "input": "i",
            "checks": [one], "run": "a command",
        });
        assert_eq!(
            parse_case(extra.to_string().as_bytes()),
            Err(CaseFault::Invalid)
        );
    }

    #[test]
    fn improve_eval_the_digest_depends_on_names_and_hashes_only() {
        let listed = |file: &str, sha: &str| Listed {
            file: file.into(),
            sha256: sha.into(),
            case: Case {
                id: "a".into(),
                kind: Kind::Regression,
                checks: vec![Check::ExitCode(0)],
            },
        };
        let base = eval_digest(&[listed("a.json", SHA)]);
        assert_eq!(base, eval_digest(&[listed("a.json", SHA)]));
        assert_ne!(base, eval_digest(&[listed("b.json", SHA)]));
        assert_ne!(base, eval_digest(&[listed("a.json", OTHER)]));
        assert_ne!(base, eval_digest(&[]));
    }
}
