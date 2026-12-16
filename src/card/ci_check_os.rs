//! The card check on Windows and macOS runners (SPEC-20261211-candidate-os-check): what `moai
//! card ci-check --os win|mac|all` does and how the two sides of one OS are compared.
//!
//! As the lane that holds the card, the command pushes HEAD to
//! `candidate/os-<card>-<head12>-from-<base12>` (a name the push guard of
//! SPEC-20261210-card-check-actions already allows, D-1), waits for the run of
//! `.github/workflows/candidate-os.yml`, downloads its artifacts and compares, for each OS, the
//! failing test ids of the head side with those of the base side (D-2): an id that fails at the
//! head and not at the base is `new`, one that fails on both sides is `known`. It writes
//! `target/check-affected-<head12>/os-<windows|macos>.txt` (REQ-8) and deletes the pushed branch
//! (REQ-9). The result is evidence only and never the gate receipt (D-3): the local receipt flow
//! is untouched and no fallback to a local check exists here (REQ-7), because a local macOS run
//! says nothing about Windows.
//!
//! A side that did not finish, a log that cannot be read, a run that never appeared: the result
//! is `UNKNOWN` with the reason (REQ-5, REQ-7), never `PASS`. What the command judges, the nextest
//! log reading and the two-sided compare, are pure functions, tested without git or GitHub.

use super::ci_check::{self, CiCheckRequest};
use super::run_record;
use crate::check_affected::TEST_GROUPS;
use crate::forge::policy::Clock;
use crate::forge::transport::GhTransport;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

/// The prefix of the branch this command pushes: inside the push guard's `candidate/` rule.
pub const OS_BRANCH_PREFIX: &str = "candidate/os-";

/// The workflow file the pushed tree must carry for a run to exist.
pub const OS_WORKFLOW_FILE: &str = ".github/workflows/candidate-os.yml";

/// The run name that matches: the `name:` of the OS workflow, a different one from the Linux
/// workflow so a wait never takes the other workflow's run for its own.
///
/// @cc:careful this is the contract with `.github/workflows/candidate-os.yml`: its `name:` key
/// must be exactly this text. A mismatch never fabricates a result: the wait ends in the startup
/// window and every OS reads `UNKNOWN`.
pub const OS_WORKFLOW_NAME: &str = "candidate os card check";

/// The folder of the receipt folder that holds the downloaded run artifacts.
const ARTIFACT_DIR: &str = "os-artifacts";
/// The most bytes read of one test log; a larger log is not read.
const MAX_LOG_BYTES: u64 = 64 * 1024 * 1024;
/// How deep the finder walks into one downloaded artifact.
const LOG_DEPTH: usize = 8;
/// The longest reason kept on the result file's comment line.
const MAX_REASON_CHARS: usize = 300;

/// The two operating systems the workflow runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsKind {
    Windows,
    Macos,
}

impl OsKind {
    /// The word in file names, artifact names and the runner word.
    pub fn word(self) -> &'static str {
        match self {
            OsKind::Windows => "windows",
            OsKind::Macos => "macos",
        }
    }

    /// The runner field of the result line (`runner=actions-<os>`).
    pub fn runner_word(self) -> String {
        format!("runner=actions-{}", self.word())
    }

    /// The name of the artifact one side of this OS uploads (`os-<os>-<head|base>`).
    pub fn artifact(self, side: &str) -> String {
        format!("os-{}-{side}", self.word())
    }

    /// The result file of this OS in the receipt folder.
    pub fn file_name(self) -> String {
        format!("os-{}.txt", self.word())
    }
}

/// The systems `--os` named, in the order the result files and the answer list them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsSelection(pub Vec<OsKind>);

/// `--os win|mac|all`. The command line uses it as its parser, so a value it refuses is a usage
/// error before anything is read.
pub fn os_arg(text: &str) -> Result<OsSelection> {
    match text.trim() {
        "win" => Ok(OsSelection(vec![OsKind::Windows])),
        "mac" => Ok(OsSelection(vec![OsKind::Macos])),
        "all" => Ok(OsSelection(vec![OsKind::Windows, OsKind::Macos])),
        _ => Err("write win, mac or all".to_string()),
    }
}

/// What a result says (REQ-4, REQ-5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Both sides finished and no test id fails at the head alone.
    Pass,
    /// Both sides finished and at least one test id fails at the head alone.
    Fail,
    /// A side did not finish, was unreadable, or no run existed.
    Unknown,
}

impl Verdict {
    /// The `result=` value.
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
            Verdict::Unknown => "UNKNOWN",
        }
    }
}

/// The result for one OS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsResult {
    pub os: OsKind,
    pub verdict: Verdict,
    /// Test ids that fail at the head and not at the base.
    pub new: Vec<String>,
    /// Test ids that fail on both sides.
    pub known: Vec<String>,
    /// Why the verdict is `UNKNOWN`.
    pub reason: Option<String>,
}

/// The branch a lane pushes for the OS check of this card, head and base: the range the workflow
/// checks is read from the name (D-1).
pub fn os_branch_name(card: &str, head: &str, base: &str) -> String {
    format!(
        "{OS_BRANCH_PREFIX}{}-{}-from-{}",
        card,
        ci_check::short(head),
        ci_check::short(base)
    )
}

/// `text` without its ANSI colour sequences (`ESC [ … letter`).
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The number written just before the word `after` in a nextest summary line (`2 failed`,
/// `1 timed out`), or `None` when the word or its number is absent.
fn count_before(tokens: &[&str], after: &[&str]) -> Option<u64> {
    let clean = |t: &str| {
        t.trim_matches(|c: char| c == ',' || c == '(' || c == ')')
            .to_string()
    };
    for i in 1..tokens.len() {
        let fits = after
            .iter()
            .enumerate()
            .all(|(k, w)| tokens.get(i + k).is_some_and(|t| clean(t) == *w));
        if fits {
            if let Ok(n) = clean(tokens[i - 1]).parse::<u64>() {
                return Some(n);
            }
        }
    }
    None
}

/// What one stretch of nextest output holds: its failing ids in log order and the counts its
/// `Summary` lines state.
struct Block {
    ids: Vec<String>,
    failed: u64,
    timed_out: u64,
    summaries: usize,
}

impl Block {
    /// The ids found are the failures the summaries count (timeouts counted with them or apart).
    fn cross_checked(&self) -> bool {
        let found = self.ids.len() as u64;
        found == self.failed || found == self.failed + self.timed_out
    }
}

/// Reads one stretch of nextest output that has no colour sequences left. A test counts by its
/// status line (`FAIL`, `TIMEOUT`, `SIGABRT`, `SIGSEGV`); a `TRY <n> ` prefix is stripped first
/// (SPEC-20261216-landing-ledger-rules REQ-4, mirroring `nextest_failure` in
/// `src/card/land/check.rs`), so a test that fails every attempt counts from its `TRY n FAIL`
/// lines, and a test the same log later reports `TRY n PASS` or `FLAKY` leaves the ids again.
///
/// @cc:careful the exclusion names are a retry `PASS` and a `FLAKY` line only. A plain `PASS [`
/// line removes nothing: real nextest prints a retry-passed test as `TRY n PASS` plus `FLAKY`,
/// and a log that pairs `TRY n FAIL` with a later plain `PASS` for one test reads as more
/// failures than its `Summary` counts (`failing_ids` then answers `None`).
fn parse_block(log: &str) -> Block {
    let mut ids: Vec<String> = Vec::new();
    let mut passed: Vec<String> = Vec::new();
    let mut failed_total: u64 = 0;
    let mut timed_out_total: u64 = 0;
    let mut summaries = 0usize;
    for line in log.lines() {
        let line = line.trim_start();
        if line.starts_with("Summary [") {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            summaries += 1;
            failed_total += count_before(&tokens, &["failed"]).unwrap_or(0);
            timed_out_total += count_before(&tokens, &["timed", "out"]).unwrap_or(0);
            continue;
        }
        // A retry line names its status after the attempt number (`TRY`, blanks, digits, blanks);
        // the same status-word match then applies to what follows. Any other line keeps its text.
        let (retry, line) = match line.strip_prefix("TRY ") {
            Some(rest) => match rest.split_once(' ') {
                Some((attempt, after))
                    if !attempt.is_empty() && attempt.bytes().all(|b| b.is_ascii_digit()) =>
                {
                    (true, after.trim_start())
                }
                _ => (false, line),
            },
            None => (false, line),
        };
        let flaky = line.split(' ').next() == Some("FLAKY");
        let Some(status) = ["FAIL", "TIMEOUT", "SIGABRT", "SIGSEGV"]
            .into_iter()
            .find(|s| line.starts_with(&format!("{s} [")))
            .or_else(|| match (flaky, retry && line.starts_with("PASS [")) {
                (true, _) => Some("FLAKY"),
                (false, true) => Some("PASS"),
                _ => None,
            })
        else {
            continue;
        };
        let after = line[status.len()..].split_once("] ").map(|(_, r)| r);
        let Some(after) = after else { continue };
        // `FAIL [   0.123s] ( 1/10) <binary id> <test name>`: the id is the last two words.
        let words: Vec<&str> = after.split_whitespace().collect();
        let [.., binary, test] = words.as_slice() else {
            continue;
        };
        let id = format!("{binary} {test}");
        if flaky || status == "PASS" {
            if !passed.contains(&id) {
                passed.push(id);
            }
        } else if !ids.contains(&id) {
            ids.push(id);
        }
    }
    for id in passed {
        ids.retain(|kept| kept != &id);
    }
    Block {
        ids,
        failed: failed_total,
        timed_out: timed_out_total,
        summaries,
    }
}

/// The failing test ids of a nextest log, one `<binary> <test>` text each, once each, in log
/// order. The ids are cross-checked against the `Summary` lines: a log with no summary (the run
/// did not finish), or whose count of failing ids is not the count the summaries state, is not
/// read (`None`), because a half-read list would turn a missing failure into a new pass. This
/// function does not tell the test groups apart, so it cannot say whether every group ran:
/// that is [`read_groups`].
///
/// @cc:proves a run stopped inside its test step gives `None`, never an empty (passing) list.
pub fn failing_ids(log: &str) -> Option<Vec<String>> {
    let block = parse_block(&strip_ansi(log));
    (block.summaries > 0 && block.cross_checked()).then_some(block.ids)
}

/// One nextest group of a test log (`== group <name>: <command>` opens it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRead {
    pub name: String,
    /// The group ran to its end: its `Summary` line is in the log, or another group started
    /// after it (`check affected` starts the next group only after a group that exited 0).
    pub finished: bool,
    /// The failing test ids of the group, in log order.
    pub ids: Vec<String>,
}

/// The groups of the test logs of one side, in log order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideRead {
    pub groups: Vec<GroupRead>,
}

impl SideRead {
    /// The group `name` ran to its end on this side.
    pub fn finished(&self, name: &str) -> bool {
        self.groups.iter().any(|g| g.name == name && g.finished)
    }

    /// The test groups of `check affected` that did not run to their end on this side.
    pub fn not_finished(&self) -> Vec<&'static str> {
        TEST_GROUPS
            .iter()
            .copied()
            .filter(|g| !self.finished(g))
            .collect()
    }

    /// The failing ids of the groups `names`, once each, in log order.
    pub fn ids_of(&self, names: &[&str]) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for group in self
            .groups
            .iter()
            .filter(|g| names.contains(&g.name.as_str()))
        {
            for id in &group.ids {
                if !ids.contains(id) {
                    ids.push(id.clone());
                }
            }
        }
        ids
    }

    /// Adds the groups of another log of the same side; a group named twice has run to its end
    /// only when both runs of it did.
    fn merge(&mut self, other: SideRead) {
        for group in other.groups {
            match self.groups.iter_mut().find(|g| g.name == group.name) {
                Some(have) => {
                    have.finished &= group.finished;
                    for id in group.ids {
                        if !have.ids.contains(&id) {
                            have.ids.push(id);
                        }
                    }
                }
                None => self.groups.push(group),
            }
        }
    }
}

/// The groups of one test log, each with the failing ids it holds and whether it ran to its end.
/// `check affected` runs the groups of `TEST_GROUPS` one after the other and starts none after a
/// group that failed, so a log can end after any of them: a side is complete only when every
/// group is `finished`. A finished group whose ids do not match its summary is not read (`None`),
/// as in [`failing_ids`]. Text before the first group header belongs to no group and is ignored.
///
/// @cc:proves a log that stopped after a failed group lists the groups that did not run.
pub fn read_groups(log: &str) -> Option<SideRead> {
    let log = strip_ansi(log);
    let mut blocks: Vec<(String, String)> = Vec::new();
    for line in log.lines() {
        if let Some(rest) = line.strip_prefix("== group ") {
            let name = rest.split(':').next().unwrap_or("").trim();
            blocks.push((name.to_string(), String::new()));
        } else if let Some((_, text)) = blocks.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    let mut side = SideRead::default();
    let count = blocks.len();
    for (i, (name, text)) in blocks.into_iter().enumerate() {
        let block = parse_block(&text);
        let finished = block.summaries > 0 || i + 1 < count;
        if finished && !block.cross_checked() {
            return None;
        }
        side.merge(SideRead {
            groups: vec![GroupRead {
                name,
                finished,
                ids: block.ids,
            }],
        });
    }
    Some(side)
}

/// Splits the head side's failing ids by the base side's (D-2): `(new, known)`, each in the head
/// side's order. An id that fails only at the base is neither (REQ-4).
pub fn compare(head: &[String], base: &[String]) -> (Vec<String>, Vec<String>) {
    let at_base: HashSet<&str> = base.iter().map(String::as_str).collect();
    let mut new = Vec::new();
    let mut known = Vec::new();
    for id in head {
        if at_base.contains(id.as_str()) {
            known.push(id.clone());
        } else {
            new.push(id.clone());
        }
    }
    (new, known)
}

/// The result of one OS from what its two sides gave (REQ-4, REQ-5): both read gives `Pass` or
/// `Fail`, a side that was not read gives `Unknown` and says which and why.
pub fn judge(os: OsKind, head: Result<Vec<String>>, base: Result<Vec<String>>) -> OsResult {
    match (head, base) {
        (Ok(head), Ok(base)) => {
            let (new, known) = compare(&head, &base);
            OsResult {
                os,
                verdict: if new.is_empty() {
                    Verdict::Pass
                } else {
                    Verdict::Fail
                },
                new,
                known,
                reason: None,
            }
        }
        (head, base) => {
            let mut parts = Vec::new();
            if let Err(why) = head {
                parts.push(format!("head side: {why}"));
            }
            if let Err(why) = base {
                parts.push(format!("base side: {why}"));
            }
            unknown(os, parts.join("; "))
        }
    }
}

/// The result of one OS from the test groups of its two sides (REQ-4, REQ-5). `check affected`
/// starts no group after a failed one, so the two sides may have run different groups, and a
/// group that did not run on a side says nothing about its failures. Only the groups that ran to
/// their end on both sides are compared: a new failure there is `Fail`. With no new failure there,
/// any group that did not run on either side makes the result `Unknown` and names it, and only
/// when every group ran on both sides is the result `Pass`.
///
/// @cc:proves two runs that stop in the same group never give a pass for the groups after it.
pub fn judge_groups(os: OsKind, head: Result<SideRead>, base: Result<SideRead>) -> OsResult {
    let (head, base) = match (head, base) {
        (Ok(head), Ok(base)) => (head, base),
        (head, base) => {
            return judge(os, head.map(|_| Vec::new()), base.map(|_| Vec::new()));
        }
    };
    let both: Vec<&str> = TEST_GROUPS
        .iter()
        .copied()
        .filter(|g| head.finished(g) && base.finished(g))
        .collect();
    let result = judge(os, Ok(head.ids_of(&both)), Ok(base.ids_of(&both)));
    let (cut_head, cut_base) = (head.not_finished(), base.not_finished());
    if result.verdict == Verdict::Fail || (cut_head.is_empty() && cut_base.is_empty()) {
        return result;
    }
    let side = |name: &str, cut: &[&str]| {
        if cut.is_empty() {
            String::new()
        } else {
            format!("{name} side did not run to the end of: {}; ", cut.join("+"))
        }
    };
    let read = if both.is_empty() {
        "no group ran on both sides".to_string()
    } else {
        format!(
            "the groups run on both sides ({}) have no new failure",
            both.join("+")
        )
    };
    unknown(
        os,
        format!(
            "{}{}{read}",
            side("head", &cut_head),
            side("base", &cut_base)
        ),
    )
}

/// An `Unknown` result with its reason.
pub fn unknown(os: OsKind, reason: impl Into<String>) -> OsResult {
    OsResult {
        os,
        verdict: Verdict::Unknown,
        new: Vec::new(),
        known: Vec::new(),
        reason: Some(reason.into()),
    }
}

/// The result file's text (REQ-8): the line `runner=actions-<os> new=<n> known=<n>
/// result=PASS|FAIL|UNKNOWN`, a `# reason:` line when the result is `UNKNOWN`, and the new test
/// ids below it, one per line.
pub fn result_text(r: &OsResult) -> String {
    let mut out = format!(
        "{} new={} known={} result={}\n",
        r.os.runner_word(),
        r.new.len(),
        r.known.len(),
        r.verdict.word()
    );
    if let Some(why) = &r.reason {
        let one: String = why
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(MAX_REASON_CHARS)
            .collect();
        out.push_str(&format!("# reason: {one}\n"));
    }
    for id in &r.new {
        out.push_str(id);
        out.push('\n');
    }
    out
}

/// The test logs of one downloaded artifact: regular (never linked) `*-test.log` files, the step
/// log `check affected` writes for its test step.
fn test_logs(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth > LOG_DEPTH {
        return;
    }
    let Ok(read) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue; // a link at an artifact's place sends the read somewhere else
        }
        if meta.is_dir() {
            test_logs(&path, depth + 1, found);
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with("-test.log"))
        {
            found.push(path);
        }
    }
}

/// The test groups of one downloaded side (an artifact folder). `Err` says in words why the
/// side is not read: the folder is absent, holds no test log, a log is too large or not UTF-8
/// text, or a finished group's failing ids do not match its summary ([`read_groups`]). A run that
/// stopped before some group is read; [`judge_groups`] decides what that means.
pub fn read_side(dir: &Path) -> Result<SideRead> {
    if !dir.is_dir() {
        return Err(format!("the artifact {} was not downloaded", dir.display()));
    }
    let mut logs = Vec::new();
    test_logs(dir, 0, &mut logs);
    if logs.is_empty() {
        return Err("no test step log (the run stopped before its test step)".to_string());
    }
    let mut side = SideRead::default();
    for log in &logs {
        let meta =
            fs::metadata(log).map_err(|e| format!("{} cannot be read ({e})", log.display()))?;
        if meta.len() > MAX_LOG_BYTES {
            return Err(format!("{} is too large to read", log.display()));
        }
        let bytes = fs::read(log).map_err(|e| format!("{} cannot be read ({e})", log.display()))?;
        let text =
            String::from_utf8(bytes).map_err(|_| format!("{} is not UTF-8 text", log.display()))?;
        side.merge(read_groups(&text).ok_or_else(|| {
            format!(
                "{}: a finished test group's failing ids do not match its summary",
                log.display()
            )
        })?);
    }
    Ok(side)
}

/// The result of `os` from the artifacts downloaded into `artifacts` (REQ-3, REQ-4, REQ-5): the
/// head side and the base side are the artifact folders `os-<os>-head` and `os-<os>-base`.
pub fn collect(artifacts: &Path, os: OsKind) -> OsResult {
    judge_groups(
        os,
        read_side(&artifacts.join(os.artifact("head"))),
        read_side(&artifacts.join(os.artifact("base"))),
    )
}

/// Writes the result file of `r` into the receipt folder `out` (REQ-8); the path.
pub fn write_result(out: &Path, r: &OsResult) -> Result<PathBuf> {
    let path = out.join(r.os.file_name());
    fs::write(&path, result_text(r))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}

/// The range this command checks, already validated by `ci_check::run`.
pub struct Range<'a> {
    pub card: &'a str,
    pub card_id: i64,
    /// The full commit id of HEAD.
    pub head: &'a str,
    /// The full commit id the range starts from (an ancestor of `head`).
    pub base: &'a str,
}

/// `dir` as a path that means the same folder from any working directory, made on disk first.
/// `gh run download` is started inside the folder it fills, so a relative `--dir` was taken
/// twice and the artifacts went to `<dir>/<dir>/…`: no side was ever found and every OS read
/// `UNKNOWN`, whatever the run did (card C-1016, run 48923134510). The path is joined, not
/// canonicalised, so a Windows path keeps its plain form.
pub fn download_dir(dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    if dir.is_absolute() {
        return Ok(dir.to_path_buf());
    }
    let here = std::env::current_dir().map_err(|e| format!("cannot read the folder: {e}"))?;
    Ok(here.join(dir))
}

/// A completed run of the OS workflow and what the download needs.
struct Completed {
    run_id: u64,
    conclusion: String,
    gh_bin: String,
    owner: String,
    repo: String,
}

/// Pushes `branch` once and waits for the OS workflow's run of `head`. `on_remote` is set as soon
/// as the branch is on the remote, so the caller deletes it whatever this answers. `Err` is the
/// reason the run is not there (REQ-7).
fn push_and_wait(
    project: &Path,
    home: &Path,
    card: &str,
    branch: &str,
    head: &str,
    timeout_secs: u64,
    on_remote: &mut bool,
) -> Result<Completed> {
    if !ci_check::file_in_tree(project, head, OS_WORKFLOW_FILE)? {
        return Err(format!(
            "the workflow file {OS_WORKFLOW_FILE} is not in the pushed commit's tree, so no \
             Actions run can handle this push"
        ));
    }
    let held = ci_check::remote_branch(project, branch)
        .map_err(|why| format!("the remote could not be asked about {branch}: {why}"))?;
    if held.is_none() {
        if let ('!', why) = ci_check::push_head(project, branch)? {
            return Err(format!("the push of {branch} was refused: {why}"));
        }
    }
    *on_remote = true;
    let (owner, repo) = ci_check::owner_repo(project)?;
    let transport = GhTransport::from_env()?;
    let gh_bin = transport.bin.clone();
    let clock = crate::forge::policy::SystemClock;
    let record = std::cell::RefCell::new(run_record::Writer::open(
        project,
        Some(home),
        run_record::CI_CHECK_OS,
        &[card.to_string()],
        head,
        clock.now(),
    ));
    let tracked = run_record::Tracked {
        inner: &transport,
        writer: &record,
        clock: &clock,
        workflow: (OS_WORKFLOW_NAME, OS_WORKFLOW_FILE),
    };
    let stop = ci_check::wait_for_named_run(
        &tracked,
        &clock,
        &owner,
        &repo,
        head,
        clock.now(),
        timeout_secs,
        (OS_WORKFLOW_NAME, OS_WORKFLOW_FILE),
    );
    record.borrow_mut().close(stop.word(), clock.now());
    match stop {
        ci_check::Stop::Completed { run, conclusion } => Ok(Completed {
            run_id: run["id"].as_u64().unwrap_or(0),
            conclusion,
            gh_bin,
            owner,
            repo,
        }),
        ci_check::Stop::NoRun { why }
        | ci_check::Stop::TimedOut { why }
        | ci_check::Stop::Unreachable { why } => Err(why),
    }
}

/// `card ci-check --os …` (REQ-6 to REQ-9): the guard clauses and the range are already settled by
/// `ci_check::run`. Answers with each selected OS's result, `PASS`, `FAIL` or `UNKNOWN`: an OS
/// result is evidence and not a gate, so a `FAIL` or an `UNKNOWN` is a normal answer and the
/// command's exit is a success; only a result file that cannot be written is a refusal.
pub fn run(project: &Path, home: &Path, req: &CiCheckRequest, range: Range) -> Result<Value> {
    let out = ci_check::receipt_dir(project, range.head);
    fs::create_dir_all(&out).map_err(|e| {
        format!(
            "card ci-check refused: cannot create {}: {e}",
            out.display()
        )
    })?;
    let branch = os_branch_name(range.card, range.head, range.base);
    let mut on_remote = false;
    let pushed = push_and_wait(
        project,
        home,
        range.card,
        &branch,
        range.head,
        req.timeout_minutes * 60,
        &mut on_remote,
    );
    let mut run_id = Value::Null;
    let mut conclusion = Value::Null;
    let results: Vec<OsResult> = match pushed {
        Ok(done) => {
            run_id = json!(done.run_id);
            conclusion = json!(done.conclusion);
            // The artifacts go to a folder of their own that this call empties first, so a side
            // read is always this run's.
            let dir = out.join(ARTIFACT_DIR);
            let downloaded = fs::remove_dir_all(&dir)
                .or_else(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(e)
                    }
                })
                .map_err(|e| format!("cannot clear {}: {e}", dir.display()))
                .and_then(|()| download_dir(&dir))
                .and_then(|absolute| {
                    ci_check::download_artifacts(
                        &done.gh_bin,
                        &done.owner,
                        &done.repo,
                        done.run_id,
                        &absolute,
                    )
                });
            match downloaded {
                Ok(()) => req.os.iter().map(|os| collect(&dir, *os)).collect(),
                Err(why) => req
                    .os
                    .iter()
                    .map(|os| {
                        unknown(
                            *os,
                            format!(
                                "the run {} of {branch} ended as `{}` but its artifacts could \
                                 not be downloaded ({why})",
                                done.run_id, done.conclusion
                            ),
                        )
                    })
                    .collect(),
            }
        }
        Err(why) => req.os.iter().map(|os| unknown(*os, why.clone())).collect(),
    };
    let mut answers = Vec::new();
    for r in &results {
        let file = write_result(&out, r)?;
        eprintln!(
            "moai: {} new={} known={} result={}{}",
            r.os.runner_word(),
            r.new.len(),
            r.known.len(),
            r.verdict.word(),
            r.reason
                .as_deref()
                .map(|w| format!(" ({w})"))
                .unwrap_or_default()
        );
        answers.push(json!({
            "os": r.os.word(),
            "result": r.verdict.word(),
            "new": r.new.len(), "known": r.known.len(),
            "new_ids": r.new,
            "reason": r.reason,
            "file": file.to_string_lossy(),
        }));
    }
    // REQ-9: the run ended or the wait stopped; the branch goes.
    let deleted = if on_remote {
        Some(ci_check::delete_branch(project, &branch))
    } else {
        None
    };
    let mut answer = json!({
        "action": "ci-check",
        "card": range.card, "card_id": range.card_id,
        "head": range.head, "base": range.base, "branch": branch,
        "pushed": on_remote,
        "os": true,
        "run_id": run_id, "conclusion": conclusion,
        "results": answers,
        "branch_deleted": deleted.as_ref().is_some_and(|d| d.is_ok()),
        "writes": true,
    });
    if let Some(Err(why)) = deleted {
        answer["branch_delete_why"] = json!(why);
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-20261216-landing-ledger-rules REQ-4: the shape real nextest 0.9.152 prints with
    /// `--retries 2` (measured, src/check_flaky.rs `REAL`): a test that fails every attempt only
    /// appears as `TRY n FAIL` lines, the recap after `Summary` repeats the last TRY lines, and a
    /// test a later retry passed prints `TRY n PASS` and `FLAKY`. The reader must count the
    /// always-failing test from its TRY lines and keep the flaky one out, so the ids are the
    /// failures the Summary counts, the log cross-checks, and the OS result does not fall to
    /// `UNKNOWN` on a retry-only log.
    #[test]
    fn try_line_only_log_reads_the_test_that_failed_every_attempt() {
        let log = "\
  TRY 1 FAIL [   0.010s] (───) moai-cli::a t_b
  TRY 1 FAIL [   0.010s] (───) moai-cli::b t_c
  TRY 2 FAIL [   0.009s] (───) moai-cli::a t_b
  TRY 2 PASS [   0.009s] (1/2) moai-cli::b t_c
  TRY 3 FAIL [   0.026s] (2/2) moai-cli::a t_b
     Summary [   0.048s] 2 tests run: 1 passed (1 flaky), 1 failed, 0 skipped
   FLAKY 2/3 [   0.009s] (1/2) moai-cli::b t_c
  TRY 3 FAIL [   0.026s] (2/2) moai-cli::a t_b
";
        let block = parse_block(log);
        assert!(
            block.cross_checked(),
            "the ids {:?} must be the {} failures ({} timed out) the Summary counts",
            block.ids,
            block.failed,
            block.timed_out
        );
        assert_eq!(failing_ids(log), Some(vec!["moai-cli::a t_b".to_string()]));
    }
}
