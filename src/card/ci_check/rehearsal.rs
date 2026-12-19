//! `moai card ci-check <card> --generation <g> --rehearsal` (SPEC-20261217-release-rehearsal
//! REQ-13, REQ-14, REQ-24, REQ-25): a push of HEAD to `candidate/release-dry-<head12>` starts
//! `release-rehearsal.yml`, which runs the release's check set and release build without
//! numbering, tagging or publishing. The command waits for the run of that head, reads the result
//! of every job of the run and writes one summary line to `target/rehearsal-<head12>/summary.txt`
//! and one line per job to `jobs.txt` beside it; the pushed branch is deleted when the run ends.
//!
//! The answer is evidence of its own commit and never a gate receipt: no local substitute runs.
//! When the push is refused, origin is no github.com remote, the tree has no workflow file, no run
//! appears, the run source cannot be reached or the wait passes its timeout, the command prints
//! `rehearsal: UNKNOWN <reason>` and exits non-zero (REQ-14). Before it pushes, it reads the
//! queued and in-progress runs of `release.yml` and `release-rehearsal.yml` and refuses to push
//! while one exists, because macOS allows only five concurrent jobs (REQ-24); a list it cannot
//! read is `UNKNOWN` and pushes nothing (REQ-25).
//!
//! The judgement of a run list and of a job list is a pure function here, tested without git or
//! GitHub; the run source is the forge transport (a `gh api` subprocess) and the clock is the one
//! `wait_for_named_run` takes.

use super::{
    delete_branch, file_in_tree, git_ok, owner_repo, push_head, refused, remote_branch, short,
    wait_for_named_run, Stop,
};
use crate::forge::policy::Clock;
use crate::forge::transport::{GhTransport, HttpRequest, Transport};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The pushed branch's prefix: `candidate/release-dry-<join12>` for the release set,
/// `candidate/release-dry-<join12>-on-<tip12>` for the release set plus the Linux wide check.
pub const BRANCH_PREFIX: &str = "candidate/release-dry-";

/// The workflow file the pushed tree must carry for a run to exist.
pub const WORKFLOW_FILE: &str = ".github/workflows/release-rehearsal.yml";

/// The run name of the rehearsal workflow (its `name:` key).
///
/// @cc:careful this is the contract with `.github/workflows/release-rehearsal.yml`: the run list
/// is matched by this name or by the file path.
pub const WORKFLOW_NAME: &str = "release rehearsal";

/// The release workflow whose queued or running run keeps a rehearsal from pushing (REQ-24).
const RELEASE_FILE: &str = ".github/workflows/release.yml";
/// The run name of the release workflow.
const RELEASE_NAME: &str = "release";

/// The statuses of a run that has not ended and holds runner slots.
const BUSY_STATUSES: [&str; 2] = ["queued", "in_progress"];

/// The file of the receipt folder that holds the summary line.
pub const SUMMARY_FILE: &str = "summary.txt";
/// The file of the receipt folder that holds one line per job.
pub const JOBS_FILE: &str = "jobs.txt";

/// How many jobs one jobs request asks for; a run that holds more is not judged.
const JOBS_PER_PAGE: u64 = 100;

/// The job names the aggregate rehearsal must hold in mode `full` (REQ-18): the plan, the three
/// checks, the jobs of the release build and the aggregate itself. Each is a prefix of a job name
/// of the run; `docs-site` is not here because mode `full` skips it.
pub const REQUIRED_JOBS: [&str; 10] = [
    "rehearsal / plan",
    "rehearsal / check / linux-x86_64",
    "rehearsal / check / macos-arm64",
    "rehearsal / check / windows-x86_64",
    "rehearsal / build",
    "glibc ceiling",
    "baseline container",
    "binary version",
    "v3 archive",
    "installer archive",
];

/// The jobs a run holds that the build set and the aggregate add: they must be present too.
pub const REQUIRED_PARTS: [&str; 2] = ["v3 checksums", "build set"];

/// The aggregate job, by its exact name: every other job name holds the word `rehearsal` too.
const AGGREGATE: &str = "rehearsal";

/// The one job of the workflow that mode `full` skips.
const DOCS_SITE: &str = "rehearsal / docs-site";

/// The Linux wide check job, by name prefix: required with a tip, skipped by design without one.
const LAND_GATE: &str = "rehearsal / land gate";

/// The branch a rehearsal of `head` is pushed to.
pub fn branch_name(head: &str) -> String {
    format!("{BRANCH_PREFIX}{}", short(head))
}

/// The refusal line a busy runner names: the run and why it holds slots.
pub fn busy_runs(runs: &[Value]) -> Vec<String> {
    runs.iter()
        .filter_map(|run| {
            let status = run["status"].as_str()?;
            if !BUSY_STATUSES.contains(&status) {
                return None;
            }
            let path = run["path"]
                .as_str()
                .map(|p| p.split('@').next().unwrap_or(p));
            let name = run["name"].as_str();
            let which = if path == Some(RELEASE_FILE) || name == Some(RELEASE_NAME) {
                "release.yml"
            } else if path == Some(WORKFLOW_FILE) || name == Some(WORKFLOW_NAME) {
                "release-rehearsal.yml"
            } else {
                return None;
            };
            let id = run["id"].as_u64()?;
            Some(format!("{which} run {id} ({status})"))
        })
        .collect()
}

/// `UNKNOWN`'s line: the one sentence a lane quotes, never a pass.
pub fn unknown_line(reason: &str) -> String {
    let reason: String = reason
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(300)
        .collect();
    format!("rehearsal: UNKNOWN {reason}")
}

/// The job lines of a jobs answer: `(name, conclusion)` for each job; a job that has not ended
/// has the conclusion `in_progress` or `queued`. `None` when the body is not a jobs list or holds
/// fewer jobs than it counts (the run is then not judged).
pub fn job_results(body: &Value) -> Option<Vec<(String, String)>> {
    let jobs = body.get("jobs")?.as_array()?;
    if let Some(total) = body.get("total_count").and_then(Value::as_u64) {
        if total > jobs.len() as u64 {
            return None;
        }
    }
    jobs.iter()
        .map(|job| {
            let name = job["name"].as_str()?.to_string();
            let result = match job["conclusion"].as_str() {
                Some(c) => c.to_string(),
                None => job["status"].as_str().unwrap_or("unknown").to_string(),
            };
            Some((name, result))
        })
        .collect()
}

/// What a run's jobs say. `problems` is empty only when the run is a complete green rehearsal.
#[derive(Debug, PartialEq, Eq)]
pub struct Judgement {
    pub problems: Vec<String>,
}

impl Judgement {
    pub fn passed(&self) -> bool {
        self.problems.is_empty()
    }
}

/// Judges the jobs of a run that ended as `conclusion` (REQ-18): every job except the docs-site
/// job ended `success`, every required job is present, and with `with_tip` the Linux wide check
/// (`rehearsal / land gate`) is among them. A job that is missing, skipped, cancelled, timed out or
/// failed is a problem, named with its result; without `with_tip` the land gate job may be skipped.
/// Mode `docs` skips the checks, so it never passes.
pub fn judge(jobs: &[(String, String)], conclusion: &str, with_tip: bool) -> Judgement {
    let mut problems = Vec::new();
    if conclusion != "success" {
        problems.push(format!("the run concluded `{conclusion}`"));
    }
    for (name, result) in jobs {
        if name == DOCS_SITE {
            continue;
        }
        // A plain rehearsal branch has no tip to check, so its land gate job is skipped by design.
        if !with_tip && result == "skipped" && name.starts_with(LAND_GATE) {
            continue;
        }
        if result != "success" {
            problems.push(format!("{name}: {result}"));
        }
    }
    let present = |part: &str| {
        jobs.iter()
            .any(|(name, _)| name != DOCS_SITE && (name == part || name.contains(part)))
    };
    let mut required: Vec<&str> = REQUIRED_JOBS.to_vec();
    required.extend(REQUIRED_PARTS);
    if with_tip {
        required.push(LAND_GATE);
    }
    for part in required {
        if !present(part) {
            problems.push(format!("no job `{part}` in the run"));
        }
    }
    if !jobs.iter().any(|(name, _)| name == AGGREGATE) {
        problems.push(format!("no job `{AGGREGATE}` in the run"));
    }
    Judgement { problems }
}

/// The one summary line of a rehearsal run, written to `summary.txt` (REQ-13) and quoted by the
/// READY note: the run, its head, its conclusion, the verdict word and each failing job.
pub fn summary_line(run_id: u64, head: &str, conclusion: &str, judgement: &Judgement) -> String {
    let result = if judgement.passed() { "PASS" } else { "FAIL" };
    let failing = if judgement.problems.is_empty() {
        "none".to_string()
    } else {
        judgement.problems.join("; ").replace(['\n', '\r'], " ")
    };
    format!("rehearsal run={run_id} head={head} conclusion={conclusion} result={result} problems={failing}")
}

/// The line the READY note carries (REQ-15): `rehearsal: <run id> head=<40hex> <result>`.
pub fn ready_line(run_id: u64, head: &str, passed: bool) -> String {
    format!(
        "rehearsal: {run_id} head={head} {}",
        if passed { "PASS" } else { "FAIL" }
    )
}

/// `target/rehearsal-<head12>/` of the worktree: the folder the summary and the job lines live in.
pub fn out_dir(project: &Path, head: &str) -> std::path::PathBuf {
    project
        .join("target")
        .join(format!("rehearsal-{}", short(head)))
}

/// The queued and in-progress runs of the release workflows (REQ-24), read through `transport`.
/// `Err` is the reason the list could not be read (REQ-25).
pub(crate) fn busy_now<T: Transport>(
    transport: &T,
    owner: &str,
    repo: &str,
) -> Result<Vec<String>> {
    let mut busy = Vec::new();
    for status in BUSY_STATUSES {
        let url = format!(
            "https://api.github.com/repos/{owner}/{repo}/actions/runs?status={status}&per_page=100"
        );
        let resp = transport.send(&HttpRequest::new("GET", &url))?;
        if resp.status != 200 {
            return Err(format!(
                "the list of {status} runs answered HTTP {}",
                resp.status
            ));
        }
        let runs = resp
            .body
            .as_ref()
            .and_then(|b| b.get("workflow_runs"))
            .and_then(Value::as_array)
            .ok_or_else(|| format!("the list of {status} runs has no workflow_runs"))?;
        busy.extend(busy_runs(runs));
    }
    Ok(busy)
}

/// The jobs of one run, read through `transport` (REQ-13).
pub(crate) fn run_jobs<T: Transport>(
    transport: &T,
    owner: &str,
    repo: &str,
    run_id: u64,
) -> Result<Vec<(String, String)>> {
    let url = format!(
        "https://api.github.com/repos/{owner}/{repo}/actions/runs/{run_id}/jobs?per_page={JOBS_PER_PAGE}"
    );
    let resp = transport.send(&HttpRequest::new("GET", &url))?;
    if resp.status != 200 {
        return Err(format!(
            "the jobs of run {run_id} answered HTTP {}",
            resp.status
        ));
    }
    resp.body
        .as_ref()
        .and_then(job_results)
        .ok_or_else(|| format!("the jobs of run {run_id} could not be read in full"))
}

/// Writes the summary line and the job lines into `out`.
fn write_files(out: &Path, line: &str, jobs: &[(String, String)]) -> Result<()> {
    fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    fs::write(out.join(SUMMARY_FILE), format!("{line}\n"))
        .map_err(|e| format!("cannot write {}: {e}", out.join(SUMMARY_FILE).display()))?;
    let mut text = String::new();
    for (name, result) in jobs {
        text.push_str(&format!("{result}\t{name}\n"));
    }
    fs::write(out.join(JOBS_FILE), text)
        .map_err(|e| format!("cannot write {}: {e}", out.join(JOBS_FILE).display()))
}

/// The clock the wait runs on: the system clock. A debug build's tests can set
/// `MOAI_TEST_REHEARSAL_CLOCK` to swap in a clock whose sleep only moves its reading, so a wait
/// that ends by its timeout or its startup window is tested without waiting; a release build
/// does not read the variable at all.
enum WaitClock {
    System(crate::forge::policy::SystemClock),
    #[cfg(debug_assertions)]
    Fast(std::cell::Cell<i64>),
}

impl Clock for WaitClock {
    fn now(&self) -> i64 {
        match self {
            WaitClock::System(clock) => clock.now(),
            #[cfg(debug_assertions)]
            WaitClock::Fast(now) => now.get(),
        }
    }

    fn sleep(&self, secs: u64) {
        match self {
            WaitClock::System(clock) => clock.sleep(secs),
            #[cfg(debug_assertions)]
            WaitClock::Fast(now) => now.set(now.get() + secs as i64),
        }
    }
}

fn wait_clock() -> WaitClock {
    #[cfg(debug_assertions)]
    if std::env::var_os("MOAI_TEST_REHEARSAL_CLOCK").is_some() {
        return WaitClock::Fast(std::cell::Cell::new(
            crate::forge::policy::SystemClock.now(),
        ));
    }
    WaitClock::System(crate::forge::policy::SystemClock)
}

/// What the push and the wait ended in.
enum Waited {
    Completed { run_id: u64, conclusion: String },
    Unknown(String),
    Busy(Vec<String>),
}

/// The refusal of a command that could not answer: the `UNKNOWN` line is printed and is the
/// error text, so the exit is non-zero (REQ-14).
fn unknown(reason: &str) -> String {
    let line = unknown_line(reason);
    eprintln!("moai: {line}");
    line
}

/// `card ci-check --rehearsal`: the guard clauses of `ci_check::run` (a lane session, the card
/// held at its generation) are already settled. Pushes HEAD once, waits for the run, reads its
/// jobs, writes the files and deletes the branch whatever the run answered.
pub fn run(
    project: &Path,
    home: &Path,
    card: &str,
    card_id: i64,
    timeout_secs: u64,
) -> Result<Value> {
    let head = git_ok(project, &["rev-parse", "HEAD"]).map_err(refused)?;
    if !crate::gate::is_full_sha(&head) {
        return Err(refused("git did not name a full commit for HEAD"));
    }
    let branch = branch_name(&head);
    let mut on_remote = false;
    let waited = push_and_wait(
        project,
        home,
        card,
        &branch,
        &head,
        timeout_secs,
        &mut on_remote,
    );
    let mut answer = json!({
        "action": "ci-check",
        "card": card, "card_id": card_id,
        "head": head, "branch": branch,
        "rehearsal": true,
        "pushed": on_remote,
        "writes": true,
    });
    let outcome = match waited {
        Waited::Busy(runs) => Err(format!(
            "rehearsal: REFUSED nothing was pushed: {} holds the macOS runners \
             (five concurrent jobs); run it again when it has ended",
            runs.join(", ")
        )),
        Waited::Unknown(reason) => Err(unknown(&reason)),
        Waited::Completed { run_id, conclusion } => {
            read_run(project, home, &head, run_id, &conclusion, &mut answer)
        }
    };
    // REQ-13: the run ended or the wait stopped; the branch goes.
    if on_remote {
        if let Err(why) = delete_branch(project, &branch) {
            eprintln!("moai: warning: the branch {branch} could not be deleted: {why}");
            answer["branch_delete_why"] = json!(why);
        } else {
            answer["branch_deleted"] = json!(true);
        }
    }
    outcome.map(|()| answer)
}

/// Reads the jobs of a completed run into `answer` and the receipt folder. `Err` is the line the
/// command ends with: `UNKNOWN` when the jobs cannot be read, `FAIL` when the run is not green.
fn read_run(
    project: &Path,
    home: &Path,
    head: &str,
    run_id: u64,
    conclusion: &str,
    answer: &mut Value,
) -> Result<()> {
    let _ = home;
    let (owner, repo) = owner_repo(project).map_err(|why| unknown(&why))?;
    let transport = GhTransport::from_env().map_err(|why| unknown(&why))?;
    let jobs = run_jobs(&transport, &owner, &repo, run_id)
        .map_err(|why| unknown(&format!("run {run_id} ended as `{conclusion}`: {why}")))?;
    let judgement = judge(&jobs, conclusion, false);
    let line = summary_line(run_id, head, conclusion, &judgement);
    let out = out_dir(project, head);
    write_files(&out, &line, &jobs).map_err(|why| unknown(&why))?;
    answer["run_id"] = json!(run_id);
    answer["conclusion"] = json!(conclusion);
    answer["result"] = json!(if judgement.passed() { "PASS" } else { "FAIL" });
    answer["summary"] = json!(line);
    answer["ready_line"] = json!(ready_line(run_id, head, judgement.passed()));
    answer["receipt"] = json!(out.join(SUMMARY_FILE).to_string_lossy());
    answer["problems"] = json!(judgement.problems);
    if judgement.passed() {
        Ok(())
    } else {
        Err(format!(
            "{} ({})",
            ready_line(run_id, head, false),
            judgement.problems.join("; ")
        ))
    }
}

/// The push and the wait. `on_remote` is set as soon as the branch is on the remote, so the
/// caller deletes it whatever this answers.
fn push_and_wait(
    project: &Path,
    home: &Path,
    card: &str,
    branch: &str,
    head: &str,
    timeout_secs: u64,
    on_remote: &mut bool,
) -> Waited {
    let in_tree = match file_in_tree(project, head, WORKFLOW_FILE) {
        Ok(found) => found,
        Err(why) => return Waited::Unknown(why),
    };
    if !in_tree {
        return Waited::Unknown(format!(
            "the workflow file {WORKFLOW_FILE} is not in the pushed commit's tree, so no \
             Actions run can handle this push"
        ));
    }
    let (owner, repo) = match owner_repo(project) {
        Ok(found) => found,
        Err(why) => return Waited::Unknown(why),
    };
    let transport = match GhTransport::from_env() {
        Ok(t) => t,
        Err(why) => return Waited::Unknown(why),
    };
    // REQ-24 and REQ-25: nothing is pushed while a release run holds the runners or when the
    // list of runs cannot be read.
    match busy_now(&transport, &owner, &repo) {
        Ok(runs) if runs.is_empty() => {}
        Ok(runs) => return Waited::Busy(runs),
        Err(why) => return Waited::Unknown(format!("the list of busy runs cannot be read: {why}")),
    }
    match remote_branch(project, branch) {
        Ok(Some(_)) => {}
        Ok(None) => match push_head(project, branch) {
            Ok(('!', why)) => {
                return Waited::Unknown(format!("the push of {branch} was refused: {why}"))
            }
            Ok(_) => {}
            Err(why) => return Waited::Unknown(format!("the push of {branch} failed: {why}")),
        },
        Err(why) => {
            return Waited::Unknown(format!(
                "the remote could not be asked about {branch}: {why}"
            ))
        }
    }
    *on_remote = true;
    let clock = wait_clock();
    let record = std::cell::RefCell::new(crate::card::run_record::Writer::open(
        project,
        Some(home),
        crate::card::run_record::CI_CHECK,
        &[card.to_string()],
        head,
        clock.now(),
    ));
    let tracked = crate::card::run_record::Tracked {
        inner: &transport,
        writer: &record,
        clock: &clock,
        workflow: (WORKFLOW_NAME, WORKFLOW_FILE),
    };
    let stop = wait_for_named_run(
        &tracked,
        &clock,
        &owner,
        &repo,
        head,
        clock.now(),
        timeout_secs,
        (WORKFLOW_NAME, WORKFLOW_FILE),
    );
    record.borrow_mut().close(stop.word(), clock.now());
    match stop {
        Stop::Completed { run, conclusion } => Waited::Completed {
            run_id: run["id"].as_u64().unwrap_or(0),
            conclusion,
        },
        Stop::NoRun { why } | Stop::TimedOut { why } | Stop::Unreachable { why } => {
            Waited::Unknown(why)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jobs(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|(n, r)| (n.to_string(), r.to_string()))
            .collect()
    }

    /// The jobs a green rehearsal of a join holds, with the Linux wide check.
    fn green(with_tip: bool) -> Vec<(String, String)> {
        let mut names = vec![
            "rehearsal / plan",
            "rehearsal / check / linux-x86_64 / test",
            "rehearsal / check / macos-arm64 / test",
            "rehearsal / check / windows-x86_64 / test",
            "rehearsal / build / build / linux-x86_64",
            "rehearsal / build / glibc ceiling / linux-x86_64",
            "rehearsal / build / baseline container / linux-x86_64",
            "rehearsal / build / binary version / linux-x86_64",
            "rehearsal / build / v3 archive / linux-x86_64",
            "rehearsal / build / installer archive / linux-x86_64",
            "rehearsal / build / v3 checksums",
            "rehearsal / build / build set",
            "rehearsal",
        ];
        if with_tip {
            names.push("rehearsal / land gate / linux");
        }
        let mut all: Vec<(String, String)> = names
            .into_iter()
            .map(|n| (n.to_string(), "success".to_string()))
            .collect();
        all.push((DOCS_SITE.to_string(), "skipped".to_string()));
        all
    }

    #[test]
    fn a_rehearsal_branch_is_the_prefix_and_the_first_twelve() {
        let head = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(branch_name(head), "candidate/release-dry-0123456789ab");
    }

    #[test]
    fn busy_runs_names_each_queued_or_running_run_of_the_two_workflows() {
        let runs = vec![
            json!({"id": 1, "status": "in_progress", "name": "release", "path": ".github/workflows/release.yml"}),
            json!({"id": 2, "status": "queued", "name": "release rehearsal", "path": ".github/workflows/release-rehearsal.yml@refs/heads/x"}),
            json!({"id": 3, "status": "completed", "name": "release", "path": ".github/workflows/release.yml"}),
            json!({"id": 4, "status": "in_progress", "name": "candidate card check", "path": ".github/workflows/candidate.yml"}),
        ];
        assert_eq!(
            busy_runs(&runs),
            [
                "release.yml run 1 (in_progress)",
                "release-rehearsal.yml run 2 (queued)"
            ]
        );
        assert!(busy_runs(&[]).is_empty());
    }

    #[test]
    fn a_complete_green_run_passes_with_and_without_a_tip() {
        assert!(judge(&green(false), "success", false).passed());
        assert!(judge(&green(true), "success", true).passed());
    }

    #[test]
    fn a_missing_failed_skipped_or_cancelled_job_is_a_problem() {
        let mut jobs_all = green(false);
        jobs_all.retain(|(n, _)| !n.contains("glibc ceiling"));
        let j = judge(&jobs_all, "success", false);
        assert!(
            j.problems.iter().any(|p| p.contains("glibc ceiling")),
            "{j:?}"
        );
        for result in [
            "failure",
            "skipped",
            "cancelled",
            "timed_out",
            "in_progress",
        ] {
            let mut all = green(false);
            all[1].1 = result.to_string();
            let j = judge(&all, "success", false);
            assert!(!j.passed(), "{result}");
            assert!(
                j.problems.iter().any(|p| p.contains(result)),
                "{result}: {j:?}"
            );
        }
        assert!(!judge(&green(false), "failure", false).passed());
    }

    #[test]
    fn the_land_gate_job_is_required_only_with_a_tip() {
        let j = judge(&green(false), "success", true);
        assert!(j
            .problems
            .iter()
            .any(|p| p.contains("rehearsal / land gate")));
        assert!(judge(&green(true), "success", false).passed());
    }

    #[test]
    fn a_plain_rehearsal_branch_does_not_count_a_skipped_land_gate_as_a_problem() {
        let mut all = green(false);
        all.push(("rehearsal / land gate".to_string(), "skipped".to_string()));
        let j = judge(&all, "success", false);
        assert!(j.passed(), "{j:?}");
        // another job's skip stays a problem on a plain branch
        let mut other = all.clone();
        other[1].1 = "skipped".to_string();
        assert!(!judge(&other, "success", false).passed());
    }

    #[test]
    fn a_tip_rehearsal_branch_fails_without_a_green_land_gate_job() {
        assert!(judge(&green(true), "success", true).passed());
        let mut skipped = green(false);
        skipped.push(("rehearsal / land gate".to_string(), "skipped".to_string()));
        assert!(!judge(&skipped, "success", true).passed());
        let mut failed = green(false);
        failed.push(("rehearsal / land gate".to_string(), "failure".to_string()));
        assert!(!judge(&failed, "success", true).passed());
        assert!(!judge(&green(false), "success", true).passed());
    }

    #[test]
    fn a_docs_mode_run_never_passes() {
        let all = jobs(&[
            ("rehearsal / plan", "success"),
            ("rehearsal / check / linux-x86_64 / test", "skipped"),
            ("rehearsal / docs-site", "success"),
            ("rehearsal", "success"),
        ]);
        assert!(!judge(&all, "success", false).passed());
    }

    #[test]
    fn job_results_reads_the_conclusion_or_the_status_and_refuses_a_cut_list() {
        let body = json!({"total_count": 2, "jobs": [
            {"name": "a", "status": "completed", "conclusion": "success"},
            {"name": "b", "status": "in_progress", "conclusion": null},
        ]});
        assert_eq!(
            job_results(&body),
            Some(jobs(&[("a", "success"), ("b", "in_progress")]))
        );
        let cut = json!({"total_count": 3, "jobs": [
            {"name": "a", "status": "completed", "conclusion": "success"},
        ]});
        assert_eq!(job_results(&cut), None);
        assert_eq!(job_results(&json!({"jobs": "x"})), None);
    }

    #[test]
    fn the_unknown_line_is_one_line_with_the_reason() {
        assert_eq!(
            unknown_line("no run\nappeared  within 90 s"),
            "rehearsal: UNKNOWN no run appeared within 90 s"
        );
    }

    #[test]
    fn the_summary_and_ready_lines_name_the_run_head_and_result() {
        let head = "0123456789abcdef0123456789abcdef01234567";
        let j = judge(&green(false), "success", false);
        assert_eq!(
            summary_line(7, head, "success", &j),
            format!("rehearsal run=7 head={head} conclusion=success result=PASS problems=none")
        );
        assert_eq!(
            ready_line(7, head, true),
            format!("rehearsal: 7 head={head} PASS")
        );
        let bad = judge(&green(false), "failure", false);
        assert!(summary_line(7, head, "failure", &bad).contains("result=FAIL"));
        assert_eq!(
            ready_line(7, head, false),
            format!("rehearsal: 7 head={head} FAIL")
        );
    }
}
