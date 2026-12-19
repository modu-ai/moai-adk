//! The landing gate on GitHub (SPEC-20261212-land-gate-ci).
//!
//! A landing that has a join to check pushes the join commit to `candidate/land-<join12>-on-<tip12>`
//! and waits for the run of `.github/workflows/land-gate.yml` on that head (REQ-1). The run checks
//! the join on Linux and on Windows. [`attempt`] answers one of three things:
//!
//! - [`Outcome::Green`]: the run ended `success` and both targets' jobs ended green; the Linux
//!   job's `summary.txt` line is the check receipt of the join (REQ-3, REQ-4).
//! - [`Outcome::Red`]: the run ended `failure`, or was cancelled after its Linux job failed (or
//!   with jobs that cannot be read, SPEC-20261213-landing-pipeline-waste); the failing tests its
//!   `land-gate-failed-tests` artifact names (when it left one) go to the batch's triage in place
//!   of a local log (REQ-5, REQ-6).
//! - [`Outcome::Unanswered`]: Actions cannot answer (origin is no github.com remote, the join has
//!   no workflow file, the push was refused, no run appeared in the startup window, the source
//!   cannot be reached, the run ended with no result, or the wait passed its timeout). The caller
//!   runs the local wide check as before and names the reason (REQ-2).
//!
//! The branch it pushed is deleted before [`attempt`] returns, whatever the answer (REQ-7); a
//! branch that cannot be deleted is named in [`Attempt::left`] (REQ-8). Nothing here runs when the
//! project's `work_flow.land_gate` is `local` or a check program of the test seam is set (REQ-10);
//! [`enabled`] reads the setting and the caller reads the seam.

use crate::card::ci_check::{self, Stop};
use crate::card::run_record;
use crate::forge::policy::{Clock, SystemClock};
use crate::forge::transport::{GhTransport, HttpRequest, Transport};
use serde_json::Value;
use std::cell::RefCell;
use std::path::Path;

/// The workflow the pushed join starts, and the name its runs carry.
pub(super) const WORKFLOW_FILE: &str = ".github/workflows/land-gate.yml";
pub(super) const WORKFLOW_NAME: &str = "land gate";
/// The branches a landing pushes; `candidate.yml` leaves this prefix alone (REQ-13).
pub(super) const BRANCH_PREFIX: &str = "candidate/land-";
/// How long the wait lasts for a run that appeared: the longest the Windows target takes with
/// room to spare. A run that is still going then is no answer and the local check decides.
pub(super) const TIMEOUT_SECS: u64 = 3600;
/// The file of the failing-tests artifact: nextest's `FAIL [..] <binary> <test>` lines.
const FAILED_TESTS_FILE: &str = "failed-tests.txt";
/// The most a failing-tests file may hold before its tail is cut: a log is no unbounded input.
const MAX_FAILED_BYTES: u64 = 256 * 1024;
/// How deep the artifact folder is searched for failing-tests files.
const FAILED_DEPTH: usize = 4;

/// What the gate answered for one join.
pub(super) enum Outcome {
    /// Both targets are green; `line` is the Linux job's one summary line.
    Green { line: String },
    /// A target is red; `failed` is the text of the failing-tests artifact, when the run left one.
    Red { failed: Option<String> },
    /// Actions cannot answer: the local wide check decides, and `why` is named.
    Unanswered { why: String },
}

/// One attempt: the answer and what the push left behind.
pub(super) struct Attempt {
    pub(super) outcome: Outcome,
    /// The branch this attempt pushed (or found on the remote), when there was one.
    pub(super) branch: Option<String>,
    /// The run that answered, when one did.
    pub(super) run_id: Option<u64>,
    /// The branch that stayed on the remote because it could not be deleted (REQ-8).
    pub(super) left: Option<String>,
}

/// The branch a landing pushes for a join on a tip: both are named by their first twelve hex
/// digits, and the workflow reads the range from the name.
pub(super) fn branch_name(join: &str, tip: &str) -> String {
    format!(
        "{BRANCH_PREFIX}{}-on-{}",
        ci_check::short(join),
        ci_check::short(tip)
    )
}

/// Whether the project's `work_flow.land_gate` lets a landing ask GitHub: `actions` (the default,
/// also with no readable profile: the fallback runs the local check) yes, `local` no.
pub(super) fn enabled(project: &Path) -> bool {
    let setting = crate::profile::read_profile(project)
        .ok()
        .and_then(|(p, _)| p.work_flow)
        .and_then(|w| w.land_gate);
    setting.as_deref() != Some("local")
}

/// What a finished run's conclusion and jobs make of it.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Green,
    Red,
    /// The run ended with no usable result; the words say why.
    Unusable(String),
}

/// A `success` run is green only when its jobs name a Linux and a Windows job that both ended
/// `success`: a workflow edit that dropped or skipped a target is no green (REQ-17). `failure` is
/// red. So is a `cancelled` run whose Linux job ended `failure` or whose jobs cannot be read: the
/// workflow cancels the run when the Linux job fails, and the local check could pass what only
/// Linux fails (SPEC-20261213-landing-pipeline-waste REQ-12, REQ-13). Every other ending (a
/// cancel with no failed Linux job, timed out, skipped) is no result.
fn verdict(conclusion: &str, jobs: Option<&[(String, String)]>) -> Verdict {
    match conclusion {
        "success" => {
            let Some(jobs) = jobs else {
                return Verdict::Unusable("the jobs of the run could not be read".to_string());
            };
            for target in ["linux", "windows"] {
                let named: Vec<&(String, String)> = jobs
                    .iter()
                    .filter(|(name, _)| name.to_lowercase().contains(target))
                    .collect();
                if named.is_empty() {
                    return Verdict::Unusable(format!("the run lists no {target} job"));
                }
                if named.iter().any(|(_, ended)| ended != "success") {
                    return Verdict::Unusable(format!("the {target} job did not end `success`"));
                }
            }
            Verdict::Green
        }
        "failure" => Verdict::Red,
        "cancelled"
            if jobs.is_none_or(|jobs| {
                jobs.iter().any(|(name, ended)| {
                    name.to_lowercase().contains("linux") && ended == "failure"
                })
            }) =>
        {
            Verdict::Red
        }
        other => Verdict::Unusable(format!("the run ended `{other}`, which is no result")),
    }
}

/// The `(name, conclusion)` of each job of a run, or `None` when the run source cannot say.
fn read_jobs<T: Transport>(
    transport: &T,
    owner: &str,
    repo: &str,
    run_id: u64,
) -> Option<Vec<(String, String)>> {
    let url = format!(
        "https://api.github.com/repos/{owner}/{repo}/actions/runs/{run_id}/jobs?per_page=100"
    );
    let response = transport.send(&HttpRequest::new("GET", &url)).ok()?;
    if response.status != 200 {
        return None;
    }
    let jobs = response.body.as_ref()?.get("jobs")?.as_array()?;
    Some(
        jobs.iter()
            .map(|job| {
                (
                    job["name"].as_str().unwrap_or_default().to_string(),
                    job["conclusion"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect(),
    )
}

/// How the wait for the run of a pushed join ended.
#[derive(Debug, PartialEq, Eq)]
enum Waited {
    Done { run_id: u64, verdict: Verdict },
    Stopped(String),
}

/// Waits for the run of `join` and reads what it ended in. The run source and the clock are
/// parameters so the unanswered cases are tested without a network or a real wait.
fn wait<T: Transport, C: Clock>(
    transport: &T,
    clock: &C,
    owner: &str,
    repo: &str,
    join: &str,
    timeout_secs: u64,
) -> Waited {
    let stop = ci_check::wait_for_named_run(
        transport,
        clock,
        owner,
        repo,
        join,
        clock.now(),
        timeout_secs,
        (WORKFLOW_NAME, WORKFLOW_FILE),
    );
    match stop {
        Stop::Completed { run, conclusion } => {
            let Some(run_id) = run["id"].as_u64() else {
                return Waited::Stopped("the finished run names no id".to_string());
            };
            let jobs = matches!(conclusion.as_str(), "success" | "cancelled")
                .then(|| read_jobs(transport, owner, repo, run_id))
                .flatten();
            Waited::Done {
                run_id,
                verdict: verdict(&conclusion, jobs.as_deref()),
            }
        }
        Stop::NoRun { why } | Stop::TimedOut { why } | Stop::Unreachable { why } => {
            Waited::Stopped(why)
        }
    }
}

/// Appends one line to the gate's own log; a log that cannot be written never changes an answer.
pub(super) fn note(log: &Path, text: &str) {
    use std::io::Write;
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .and_then(|mut file| writeln!(file, "land gate: {text}"));
    let _ = written;
}

/// The one summary line of the downloaded Linux job: a `check-affected` line of a single line that
/// ends in `result=PASS`. Anything else is no receipt.
pub(super) fn green_line(
    gh_bin: &str,
    owner: &str,
    repo: &str,
    run_id: u64,
    artifact: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    download_fresh(gh_bin, owner, repo, run_id, artifact, out)?;
    let line = ci_check::find_summary(out)?;
    let one = line.strip_suffix('\n').unwrap_or(&line);
    if one.contains('\n') || !one.starts_with("check-affected ") || !one.ends_with(" result=PASS") {
        return Err(format!(
            "the summary of the Linux job is no PASS line of `check-affected`: {one}"
        ));
    }
    Ok(line)
}

/// Downloads the artifacts of the run into a folder that this call empties first, so the files
/// read afterwards are the run's and never an earlier attempt's.
fn download_fresh(
    gh_bin: &str,
    owner: &str,
    repo: &str,
    run_id: u64,
    artifact: Option<&str>,
    out: &Path,
) -> Result<(), String> {
    if out.exists() {
        std::fs::remove_dir_all(out).map_err(|e| format!("cannot clear {}: {e}", out.display()))?;
    }
    ci_check::download_artifacts_named(gh_bin, owner, repo, run_id, artifact, out)
}

/// The text of every failing-tests file under `dir` (a regular file named [`FAILED_TESTS_FILE`],
/// links never followed), or `None` when there is none or they hold no text.
fn failed_tests_text(dir: &Path) -> Option<String> {
    let mut text = String::new();
    collect_failed(dir, 0, &mut text);
    (!text.trim().is_empty()).then_some(text)
}

fn collect_failed(dir: &Path, depth: usize, text: &mut String) {
    use std::io::Read;
    if depth > FAILED_DEPTH {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_failed(&path, depth + 1, text);
        } else if path.file_name().is_some_and(|n| n == FAILED_TESTS_FILE) {
            let Ok(file) = std::fs::File::open(&path) else {
                continue;
            };
            let mut bytes = Vec::new();
            if file.take(MAX_FAILED_BYTES).read_to_end(&mut bytes).is_ok() {
                text.push_str(&String::from_utf8_lossy(&bytes));
                text.push('\n');
            }
        }
    }
}

/// What the run record of an attempt names (SPEC-20261215-lane-status-line REQ-6): the HOME it
/// is written under (`None` writes none) and the cards of the join.
pub(super) struct Recording<'a> {
    pub(super) home: Option<&'a Path>,
    pub(super) cards: &'a [String],
}

/// Pushes the join, waits for its run and reads the answer; `on_remote` names the branch that is
/// on the remote when this returns, for the caller to delete.
#[allow(clippy::too_many_arguments)]
fn drive(
    project: &Path,
    recording: &Recording<'_>,
    tip: &str,
    join: &str,
    out: &Path,
    log: &Path,
    on_remote: &mut Option<String>,
    run_id: &mut Option<u64>,
    before_wait: &mut dyn FnMut(),
) -> Outcome {
    let unanswered = |why: String| Outcome::Unanswered { why };
    let (owner, repo) = match ci_check::owner_repo(project) {
        Ok(found) => found,
        Err(why) => return unanswered(why),
    };
    match ci_check::file_in_tree(project, join, WORKFLOW_FILE) {
        Ok(true) => {}
        Ok(false) => {
            return unanswered(format!(
                "the workflow file {WORKFLOW_FILE} is not in the join's tree, so no Actions run \
                 can handle this push"
            ))
        }
        Err(why) => return unanswered(format!("git could not read the join's tree: {why}")),
    }
    let transport = match GhTransport::from_env() {
        Ok(t) => t,
        Err(why) => return unanswered(why),
    };
    let branch = branch_name(join, tip);
    match ci_check::remote_branch(project, &branch) {
        Err(why) => {
            return unanswered(format!(
                "the remote could not be asked about {branch}: {why}"
            ))
        }
        Ok(Some(_)) => {
            note(
                log,
                &format!("{branch} is on origin already: its run is waited for"),
            );
            *on_remote = Some(branch.clone());
        }
        Ok(None) => match ci_check::push_rev(project, join, &branch) {
            Ok(('!', why)) | Err(why) => {
                return unanswered(format!("the push of {branch} was refused: {why}"))
            }
            Ok(_) => {
                note(log, &format!("pushed {join} to {branch}"));
                *on_remote = Some(branch.clone());
            }
        },
    }
    let record = RefCell::new(run_record::Writer::open(
        project,
        recording.home,
        run_record::LAND_GATE,
        recording.cards,
        join,
        SystemClock.now(),
    ));
    // The branch is on the remote and the wait starts: the caller needs no local slot from here
    // (SPEC-20261218-batch-slot-idle-release REQ-1). An attempt that ended above never gets here.
    before_wait();
    let waited = {
        let tracked = run_record::Tracked {
            inner: &transport,
            writer: &record,
            clock: &SystemClock,
            workflow: (WORKFLOW_NAME, WORKFLOW_FILE),
        };
        wait(&tracked, &SystemClock, &owner, &repo, join, TIMEOUT_SECS)
    };
    let ended = match &waited {
        Waited::Done { .. } => "completed",
        Waited::Stopped(_) => "stopped",
    };
    record.borrow_mut().close(ended, SystemClock.now());
    match waited {
        Waited::Stopped(why) => unanswered(why),
        Waited::Done {
            run_id: id,
            verdict,
        } => {
            *run_id = Some(id);
            match verdict {
                Verdict::Unusable(why) => unanswered(format!("run {id}: {why}")),
                Verdict::Red => {
                    // The artifact is a help, never a requirement: no artifact is the rule that
                    // holds for a log that names no test (REQ-6).
                    let failed = match download_fresh(&transport.bin, &owner, &repo, id, None, out)
                    {
                        Ok(()) => failed_tests_text(out),
                        Err(why) => {
                            note(log, &format!("run {id} is red and its artifacts: {why}"));
                            None
                        }
                    };
                    Outcome::Red { failed }
                }
                Verdict::Green => match green_line(&transport.bin, &owner, &repo, id, None, out) {
                    Ok(line) => Outcome::Green { line },
                    Err(why) => unanswered(format!("run {id} ended green and {why}")),
                },
            }
        }
    }
}

/// One attempt to have GitHub check `join`, which lands on `tip`. The artifacts of the run go to
/// `out`; what happened goes to `log`. The pushed branch is deleted before this returns.
pub(super) fn attempt(
    project: &Path,
    recording: &Recording<'_>,
    tip: &str,
    join: &str,
    out: &Path,
    log: &Path,
    before_wait: &mut dyn FnMut(),
) -> Attempt {
    let mut on_remote = None;
    let mut run_id = None;
    let outcome = drive(
        project,
        recording,
        tip,
        join,
        out,
        log,
        &mut on_remote,
        &mut run_id,
        before_wait,
    );
    let mut left = None;
    if let Some(branch) = &on_remote {
        match ci_check::delete_branch(project, branch) {
            Ok(()) => note(log, &format!("deleted {branch} from origin")),
            Err(why) => {
                note(log, &format!("left {branch} on origin: {why}"));
                left = Some(branch.clone());
            }
        }
    }
    Attempt {
        outcome,
        branch: on_remote,
        run_id,
        left,
    }
}

/// The gate's record in the answer of a run: what it said and the log that names it.
pub(super) fn record(attempt: &Attempt, why: Option<&str>, log: &Path) -> Value {
    let mut gate = serde_json::json!({
        "outcome": match &attempt.outcome {
            Outcome::Green { .. } => "green",
            Outcome::Red { .. } => "red",
            Outcome::Unanswered { .. } => "unanswered",
        },
        "log": log.to_string_lossy(),
    });
    if let Some(branch) = &attempt.branch {
        gate["branch"] = Value::from(branch.as_str());
    }
    if let Some(id) = attempt.run_id {
        gate["run_id"] = Value::from(id);
    }
    if let Some(why) = why {
        gate["why"] = Value::from(why);
    }
    if let Some(left) = &attempt.left {
        gate["left"] = Value::from(left.as_str());
    }
    gate
}

/// What one bisect half's gate answer is (SPEC-20261216-land-gate-github-bisect REQ-2): only a
/// Green or Red verdict decides; an Unanswered or Unusable run is no answer — its reason goes
/// to the gate's log — and the bisect hands the set to the local path over it (REQ-7).
pub(super) enum HalfAnswer {
    Green,
    Red,
    Undecided,
}

/// Pushes one bisect half's join to its `candidate/land-` branch — reusing the branch that is on
/// the remote already — and waits for nothing: a bisect pushes both halves before it waits for
/// either (SPEC-20261216-land-gate-github-bisect D-2), so this is [`drive`]'s push part alone.
/// The workflow file must be in the join's tree, and a branch that cannot be pushed is `Err`: no
/// run can answer for the half then.
pub(super) fn push_bisect_join(
    project: &Path,
    tip: &str,
    join: &str,
    log: &Path,
) -> std::result::Result<String, String> {
    match ci_check::file_in_tree(project, join, WORKFLOW_FILE) {
        Ok(true) => {}
        Ok(false) => {
            return Err(format!(
                "the workflow file {WORKFLOW_FILE} is not in the join's tree, so no Actions run \
                 can handle this push"
            ))
        }
        Err(why) => return Err(format!("git could not read the join's tree: {why}")),
    }
    let branch = branch_name(join, tip);
    match ci_check::remote_branch(project, &branch) {
        Err(why) => Err(format!(
            "the remote could not be asked about {branch}: {why}"
        )),
        Ok(Some(_)) => {
            note(
                log,
                &format!("{branch} is on origin already: its run is waited for"),
            );
            Ok(branch)
        }
        Ok(None) => match ci_check::push_rev(project, join, &branch) {
            Ok(('!', why)) | Err(why) => Err(format!("the push of {branch} was refused: {why}")),
            Ok(_) => {
                note(log, &format!("pushed {join} to {branch}"));
                Ok(branch)
            }
        },
    }
}

/// Waits for the run of a pushed bisect half — the run matched by the join's head sha — and maps
/// its ending (SPEC-20261216-land-gate-github-bisect REQ-2): a Green or Red verdict is decided,
/// an Unanswered or Unusable run is [`HalfAnswer::Undecided`] (REQ-7). No artifact is read and
/// no summary is downloaded: the bisect's verdicts need no failing-test text (REQ-8), and a
/// green half needs no receipt, because the reduced set re-joins and is gated again by the batch
/// (REQ-5). The run is recorded like every gate run, and the branch stays for the bisect's
/// cleanup to delete (REQ-10).
pub(super) fn wait_bisect_join(
    project: &Path,
    recording: &Recording<'_>,
    join: &str,
    log: &Path,
) -> HalfAnswer {
    let undecided = |why: String| {
        note(
            log,
            &format!("the half join of the bisect gave no answer: {why}"),
        );
        HalfAnswer::Undecided
    };
    let (owner, repo) = match ci_check::owner_repo(project) {
        Ok(found) => found,
        Err(why) => return undecided(why),
    };
    let transport = match GhTransport::from_env() {
        Ok(t) => t,
        Err(why) => return undecided(why),
    };
    let record = RefCell::new(run_record::Writer::open(
        project,
        recording.home,
        run_record::LAND_GATE,
        recording.cards,
        join,
        SystemClock.now(),
    ));
    let waited = {
        let tracked = run_record::Tracked {
            inner: &transport,
            writer: &record,
            clock: &SystemClock,
            workflow: (WORKFLOW_NAME, WORKFLOW_FILE),
        };
        wait(&tracked, &SystemClock, &owner, &repo, join, TIMEOUT_SECS)
    };
    let ended = match &waited {
        Waited::Done { .. } => "completed",
        Waited::Stopped(_) => "stopped",
    };
    record.borrow_mut().close(ended, SystemClock.now());
    match waited {
        Waited::Stopped(why) => undecided(why),
        Waited::Done { run_id, verdict } => match verdict {
            Verdict::Green => HalfAnswer::Green,
            Verdict::Red => HalfAnswer::Red,
            Verdict::Unusable(why) => undecided(format!("run {run_id}: {why}")),
        },
    }
}

/// Deletes the branches a bisect pushed, in push order, and returns the ones that stayed on the
/// remote because they could not be deleted (SPEC-20261216-land-gate-github-bisect REQ-10, and
/// the branch rule of REQ-8 in SPEC-20261212-land-gate-ci).
pub(super) fn delete_bisect_branches(
    project: &Path,
    branches: &[String],
    log: &Path,
) -> Vec<String> {
    let mut left = Vec::new();
    for branch in branches {
        match ci_check::delete_branch(project, branch) {
            Ok(()) => note(log, &format!("deleted {branch} from origin")),
            Err(why) => {
                note(log, &format!("left {branch} on origin: {why}"));
                left.push(branch.clone());
            }
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::transport::{Exchange, HttpResponse, RecordedTransport};
    use serde_json::json;
    use std::cell::{Cell, RefCell};

    const JOIN: &str = "0123456789abcdef0123456789abcdef01234567";
    const TIP: &str = "fedcba0987654321fedcba0987654321fedcba09";
    const RUNS_URL: &str = "https://api.github.com/repos/o/r/actions/runs?head_sha=0123456789abcdef0123456789abcdef01234567&per_page=100";
    const JOBS_URL: &str = "https://api.github.com/repos/o/r/actions/runs/7/jobs?per_page=100";

    /// A clock moved by hand: `sleep` moves the time and records the pause.
    struct FakeClock {
        now: Cell<i64>,
        slept: RefCell<Vec<u64>>,
    }

    impl Clock for FakeClock {
        fn now(&self) -> i64 {
            self.now.get()
        }
        fn sleep(&self, secs: u64) {
            self.slept.borrow_mut().push(secs);
            self.now.set(self.now.get() + secs as i64);
        }
    }

    fn clock() -> FakeClock {
        FakeClock {
            now: Cell::new(1_000),
            slept: RefCell::new(Vec::new()),
        }
    }

    fn ok(url: &str, body: Value) -> Exchange {
        Exchange {
            request: HttpRequest::new("GET", url),
            response: HttpResponse::new(200)
                .with_header("x-ratelimit-limit", "5000")
                .with_header("x-ratelimit-remaining", "4999")
                .with_body(body),
        }
    }

    fn run(status: &str, conclusion: Value) -> Value {
        json!({"workflow_runs": [{"id": 7, "name": WORKFLOW_NAME, "path": WORKFLOW_FILE,
                                   "status": status, "conclusion": conclusion}]})
    }

    fn jobs(listed: &[(&str, &str)]) -> Value {
        json!({"jobs": listed.iter()
            .map(|(n, c)| json!({"name": n, "conclusion": c}))
            .collect::<Vec<_>>()})
    }

    fn waited(exchanges: Vec<Exchange>, timeout: u64) -> Waited {
        wait(
            &RecordedTransport::new(exchanges),
            &clock(),
            "o",
            "r",
            JOIN,
            timeout,
        )
    }

    fn pairs(listed: &[(&str, &str)]) -> Vec<(String, String)> {
        listed
            .iter()
            .map(|(n, c)| (n.to_string(), c.to_string()))
            .collect()
    }

    #[test]
    fn the_branch_name_carries_the_join_and_the_tip() {
        assert_eq!(
            branch_name(JOIN, TIP),
            "candidate/land-0123456789ab-on-fedcba098765"
        );
    }

    #[test]
    fn a_success_run_is_green_only_with_both_targets_green() {
        let both = pairs(&[("linux", "success"), ("windows / check", "success")]);
        assert_eq!(verdict("success", Some(&both)), Verdict::Green);
        // A job that ended `skipped` or `failure`, or a target the workflow no longer lists, is
        // no green: the run's own conclusion alone would be.
        let skipped = pairs(&[("linux", "success"), ("windows / check", "skipped")]);
        assert!(matches!(
            verdict("success", Some(&skipped)),
            Verdict::Unusable(why) if why.contains("windows")
        ));
        let no_windows = pairs(&[("linux", "success")]);
        assert!(matches!(
            verdict("success", Some(&no_windows)),
            Verdict::Unusable(why) if why.contains("no windows job")
        ));
        let no_linux = pairs(&[("windows / check", "success")]);
        assert!(matches!(
            verdict("success", Some(&no_linux)),
            Verdict::Unusable(why) if why.contains("no linux job")
        ));
        assert!(matches!(
            verdict("success", None),
            Verdict::Unusable(why) if why.contains("could not be read")
        ));
    }

    /// A `cancelled` run is judged by its jobs, in the test of the cancelled run below.
    #[test]
    fn a_failure_is_red_and_every_other_ending_is_no_result() {
        assert_eq!(verdict("failure", None), Verdict::Red);
        for ending in ["timed_out", "skipped", "neutral", "action_required"] {
            assert!(
                matches!(verdict(ending, None), Verdict::Unusable(why) if why.contains(ending)),
                "{ending}"
            );
        }
    }

    /// SPEC-20261213-landing-pipeline-waste AC-8 (REQ-12 to REQ-14): the gate workflow cancels a
    /// run whose Linux job failed, so a cancelled run with that job, or with jobs that cannot be
    /// read, is red; a cancelled run with no failed Linux job is no result, and only a `success`
    /// run with both targets green is green.
    #[test]
    fn a_cancelled_run_after_a_red_linux_job_is_red() {
        let red_linux = pairs(&[("linux", "failure"), ("windows / check", "cancelled")]);
        assert_eq!(verdict("cancelled", Some(&red_linux)), Verdict::Red);
        assert_eq!(verdict("cancelled", None), Verdict::Red);
        for jobs in [
            pairs(&[("linux", "cancelled"), ("windows / check", "failure")]),
            pairs(&[("linux", "success"), ("windows / check", "cancelled")]),
            pairs(&[]),
        ] {
            assert!(
                matches!(verdict("cancelled", Some(&jobs)), Verdict::Unusable(why)
                    if why.contains("cancelled")),
                "{jobs:?}"
            );
        }
        let both = pairs(&[("linux", "success"), ("windows / check", "success")]);
        assert!(matches!(
            verdict("cancelled", Some(&both)),
            Verdict::Unusable(_)
        ));
        let windows_skipped = pairs(&[("linux", "success"), ("windows / check", "skipped")]);
        assert_ne!(verdict("success", Some(&windows_skipped)), Verdict::Green);
        assert_eq!(verdict("success", Some(&both)), Verdict::Green);

        // The wait reads the jobs of a cancelled run, and a source that cannot give them is red.
        let listed = jobs(&[("linux", "success"), ("windows / check", "cancelled")]);
        let got = waited(
            vec![
                ok(RUNS_URL, run("completed", json!("cancelled"))),
                ok(JOBS_URL, listed),
            ],
            600,
        );
        assert!(
            matches!(
                &got,
                Waited::Done {
                    verdict: Verdict::Unusable(_),
                    ..
                }
            ),
            "{got:?}"
        );
        for exchanges in [
            vec![
                ok(RUNS_URL, run("completed", json!("cancelled"))),
                ok(JOBS_URL, jobs(&[("linux", "failure")])),
            ],
            vec![ok(RUNS_URL, run("completed", json!("cancelled")))],
        ] {
            assert_eq!(
                waited(exchanges, 600),
                Waited::Done {
                    run_id: 7,
                    verdict: Verdict::Red
                }
            );
        }
    }

    #[test]
    fn a_completed_green_run_reads_its_jobs() {
        let got = waited(
            vec![
                ok(RUNS_URL, run("completed", json!("success"))),
                ok(
                    JOBS_URL,
                    jobs(&[("linux", "success"), ("windows / check", "success")]),
                ),
            ],
            600,
        );
        assert_eq!(
            got,
            Waited::Done {
                run_id: 7,
                verdict: Verdict::Green
            }
        );
    }

    /// SPEC-20261215-lane-status-line AC-3: the gate's wait records its run through the tracked
    /// transport and the record closes; without a project home folder the wait answers the same.
    #[test]
    fn run_records_of_the_gate_wait_hold_the_run_and_never_change_it() {
        let project = tempfile::tempdir().unwrap();
        let profile = crate::state_root::path(project.path(), "project.yaml");
        std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
        std::fs::write(
            profile,
            r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture",
                "tools": ["rust"], "development_methods": ["tdd"], "hosts": ["claude"]}"#,
        )
        .unwrap();
        for registered in [true, false] {
            let home = tempfile::tempdir().unwrap();
            if registered {
                crate::ledger::register(home.path(), "demo").unwrap();
            }
            let recorded =
                RecordedTransport::new(vec![ok(RUNS_URL, run("completed", json!("failure")))]);
            let time = clock();
            let writer = RefCell::new(run_record::Writer::open(
                project.path(),
                Some(home.path()),
                run_record::LAND_GATE,
                &["C-1".to_string()],
                JOIN,
                time.now(),
            ));
            let tracked = run_record::Tracked {
                inner: &recorded,
                writer: &writer,
                clock: &time,
                workflow: (WORKFLOW_NAME, WORKFLOW_FILE),
            };
            let got = wait(&tracked, &time, "o", "r", JOIN, 600);
            writer.borrow_mut().close("completed", time.now());
            assert_eq!(
                got,
                Waited::Done {
                    run_id: 7,
                    verdict: Verdict::Red
                }
            );
            let records = run_record::read_all(home.path(), "demo").unwrap().records;
            if !registered {
                assert!(records.is_empty(), "{records:?}");
                continue;
            }
            assert_eq!(records.len(), 1, "{records:?}");
            assert_eq!(records[0].run_id, Some(7));
            assert_eq!(
                records[0].link.as_deref(),
                Some("https://github.com/o/r/actions/runs/7")
            );
            assert_eq!(records[0].pid, std::process::id());
            assert_eq!(records[0].closed_at, Some(1_000));
        }
    }

    #[test]
    fn a_completed_red_run_needs_no_jobs() {
        let got = waited(vec![ok(RUNS_URL, run("completed", json!("failure")))], 600);
        assert_eq!(
            got,
            Waited::Done {
                run_id: 7,
                verdict: Verdict::Red
            }
        );
    }

    #[test]
    fn no_run_in_the_startup_window_is_unanswered() {
        // Seven empty lists cover the 90 s startup window at one poll every 15 s.
        let empty = || ok(RUNS_URL, json!({"workflow_runs": []}));
        match waited((0..7).map(|_| empty()).collect(), 3600) {
            Waited::Stopped(why) => assert!(why.contains("appeared"), "{why}"),
            other => panic!("no run was no answer: {other:?}"),
        }
    }

    #[test]
    fn a_run_that_never_ends_is_unanswered_at_the_timeout() {
        let going = || ok(RUNS_URL, run("in_progress", Value::Null));
        match waited(vec![going(), going()], 30) {
            Waited::Stopped(why) => assert!(why.contains("did not end"), "{why}"),
            other => panic!("a running run was no answer: {other:?}"),
        }
    }

    #[test]
    fn a_dead_run_source_is_unanswered() {
        // No exchange is recorded, so every poll fails: three failures end the wait.
        match waited(Vec::new(), 600) {
            Waited::Stopped(why) => assert!(why.contains("unexpected request"), "{why}"),
            other => panic!("a dead source was no answer: {other:?}"),
        }
    }

    #[test]
    fn the_failing_tests_of_every_artifact_are_read() {
        let dir = tempfile::tempdir().unwrap();
        for (folder, text) in [
            ("land-gate-failed-tests", "FAIL [ 0.1s] moai::card a::one\n"),
            (
                "land-gate-failed-tests-windows",
                "FAIL [ 0.2s] moai::card b::two\n",
            ),
        ] {
            let sub = dir.path().join(folder);
            std::fs::create_dir_all(&sub).unwrap();
            std::fs::write(sub.join(FAILED_TESTS_FILE), text).unwrap();
        }
        // Another file of the same folder is no failing-tests file.
        std::fs::write(
            dir.path().join("other.txt"),
            "FAIL [ 0.3s] moai::card c::three\n",
        )
        .unwrap();
        let text = failed_tests_text(dir.path()).unwrap();
        assert!(text.contains("a::one") && text.contains("b::two"), "{text}");
        assert!(!text.contains("c::three"), "{text}");
        let empty = tempfile::tempdir().unwrap();
        assert!(failed_tests_text(empty.path()).is_none());
    }
}
