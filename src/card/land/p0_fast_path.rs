//! The p0 fast path of the landing (SPEC-20261217-release-rehearsal REQ-16 to REQ-22).
//!
//! A release-blocking fix needs a green rehearsal of the release set anyway. For one p0 head, with
//! `work_flow.p0_fast_path: rehearsal` and `card land --p0-rehearsal`, the landing pushes its join
//! to `candidate/release-dry-<join12>-on-<tip12>` instead of `candidate/land-<join12>-on-<tip12>`
//! and takes a complete green run of `release-rehearsal.yml` on exactly that commit as the answer
//! of the gate: the rehearsal calls the same Linux wide check job as the land gate, so its
//! summary is the check receipt of the join.
//!
//! The fast path changes the source of the gate answer and nothing else (REQ-21): the verdicts,
//! the weakened-test scan, the SPEC and criteria checks, `stale_base` and the compare-and-swap run
//! as without it. Any answer but a complete green run — a busy runner, no workflow file, a refused
//! push, a red or partial run, a run that does not end — is no answer here, and the caller runs
//! the ordinary land gate (REQ-17 to REQ-20); a missing answer is never green.

use super::ci_gate::{self, Attempt, Outcome, Recording};
use crate::card::ci_check::{self, rehearsal, Stop};
use crate::card::run_record;
use crate::forge::policy::{Clock, SystemClock};
use crate::forge::transport::GhTransport;
use std::cell::RefCell;
use std::path::Path;

/// How long the wait lasts for a run that appeared: the rehearsal holds the slowest macOS legs
/// and the release build, so it is longer than the land gate's.
pub(super) const TIMEOUT_SECS: u64 = 5400;

/// The artifact of the rehearsal run that holds the Linux wide check's summary (the reusable job
/// uploads it under the prefix the rehearsal gives).
const SUMMARY_ARTIFACT: &str = "rehearsal-land-gate-linux";

/// The branch a p0 landing pushes for a join on a tip: both are named by their first twelve hex
/// digits, and the workflow reads the tip from the name (REQ-17).
pub(super) fn branch_name(join: &str, tip: &str) -> String {
    format!(
        "{}{}-on-{}",
        rehearsal::BRANCH_PREFIX,
        ci_check::short(join),
        ci_check::short(tip)
    )
}

/// Whether this landing takes the fast path (REQ-16, REQ-19, REQ-22): the leader asked for it
/// (`asked`), the profile's `p0_fast_path` is `rehearsal` and the card is p0. A single landing is
/// one head by nature, so the head count of REQ-19 never reaches here (the batch never asks).
/// `Err` names the reason it does not, and the landing runs the ordinary land gate.
pub(super) fn decide(asked: bool, setting: Option<&str>, priority: &str) -> Result<bool, String> {
    if !asked {
        return Ok(false);
    }
    if setting != Some("rehearsal") {
        return Err(format!(
            "work_flow.p0_fast_path is `{}`, not `rehearsal`",
            setting.unwrap_or("off")
        ));
    }
    if priority != "p0" {
        return Err(format!("the card is {priority}, not p0"));
    }
    Ok(true)
}

/// The profile's `work_flow.p0_fast_path`, `None` for no key or no readable profile.
pub(super) fn setting(project: &Path) -> Option<String> {
    crate::profile::read_profile(project)
        .ok()
        .and_then(|(p, _)| p.work_flow)
        .and_then(|w| w.p0_fast_path)
}

/// One attempt to have a rehearsal of `join`, which lands on `tip`, answer the gate. The summary
/// artifact goes to `out`; what happened goes to `log`. The pushed branch is deleted before this
/// returns, whatever the answer. Only [`Outcome::Green`] is used by the caller; every other
/// outcome names why the ordinary gate runs.
pub(super) fn attempt(
    project: &Path,
    recording: &Recording<'_>,
    tip: &str,
    join: &str,
    out: &Path,
    log: &Path,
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
    );
    let mut left = None;
    if let Some(branch) = &on_remote {
        match ci_check::delete_branch(project, branch) {
            Ok(()) => ci_gate::note(log, &format!("p0 rehearsal: deleted {branch} from origin")),
            Err(why) => {
                ci_gate::note(
                    log,
                    &format!("p0 rehearsal: left {branch} on origin: {why}"),
                );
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
) -> Outcome {
    let unanswered = |why: String| Outcome::Unanswered { why };
    let (owner, repo) = match ci_check::owner_repo(project) {
        Ok(found) => found,
        Err(why) => return unanswered(why),
    };
    match ci_check::file_in_tree(project, join, rehearsal::WORKFLOW_FILE) {
        Ok(true) => {}
        Ok(false) => {
            return unanswered(format!(
                "the workflow file {} is not in the join's tree, so no Actions run can handle \
                 this push",
                rehearsal::WORKFLOW_FILE
            ))
        }
        Err(why) => return unanswered(format!("git could not read the join's tree: {why}")),
    }
    let transport = match GhTransport::from_env() {
        Ok(t) => t,
        Err(why) => return unanswered(why),
    };
    // The macOS slot rule (REQ-24, REQ-25) holds here too: nothing is pushed while a release or
    // rehearsal run holds the runners, and a list that cannot be read is no answer.
    match rehearsal::busy_now(&transport, &owner, &repo) {
        Ok(runs) if runs.is_empty() => {}
        Ok(runs) => {
            return unanswered(format!(
                "a release or rehearsal run holds the runners: {}",
                runs.join(", ")
            ))
        }
        Err(why) => return unanswered(format!("the list of busy runs cannot be read: {why}")),
    }
    let branch = branch_name(join, tip);
    match ci_check::remote_branch(project, &branch) {
        Err(why) => {
            return unanswered(format!(
                "the remote could not be asked about {branch}: {why}"
            ))
        }
        Ok(Some(_)) => {
            ci_gate::note(
                log,
                &format!("p0 rehearsal: {branch} is on origin already: its run is waited for"),
            );
            *on_remote = Some(branch.clone());
        }
        Ok(None) => match ci_check::push_rev(project, join, &branch) {
            Ok(('!', why)) | Err(why) => {
                return unanswered(format!("the push of {branch} was refused: {why}"))
            }
            Ok(_) => {
                ci_gate::note(log, &format!("p0 rehearsal: pushed {join} to {branch}"));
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
    let stop = {
        let tracked = run_record::Tracked {
            inner: &transport,
            writer: &record,
            clock: &SystemClock,
            workflow: (rehearsal::WORKFLOW_NAME, rehearsal::WORKFLOW_FILE),
        };
        ci_check::wait_for_named_run(
            &tracked,
            &SystemClock,
            &owner,
            &repo,
            join,
            SystemClock.now(),
            TIMEOUT_SECS,
            (rehearsal::WORKFLOW_NAME, rehearsal::WORKFLOW_FILE),
        )
    };
    record.borrow_mut().close(stop.word(), SystemClock.now());
    let (run, conclusion) = match stop {
        Stop::Completed { run, conclusion } => (run, conclusion),
        Stop::NoRun { why } | Stop::TimedOut { why } | Stop::Unreachable { why } => {
            return unanswered(why)
        }
    };
    let Some(id) = run["id"].as_u64() else {
        return unanswered("the finished run names no id".to_string());
    };
    *run_id = Some(id);
    // REQ-17: the run is on the join commit itself, in full — the name's twelve digits alone
    // are no proof.
    if run["head_sha"].as_str() != Some(join) {
        return unanswered(format!(
            "run {id} is not on the join commit {join} (it names {})",
            run["head_sha"].as_str().unwrap_or("no commit")
        ));
    }
    let jobs = match rehearsal::run_jobs(&transport, &owner, &repo, id) {
        Ok(jobs) => jobs,
        Err(why) => return unanswered(format!("run {id}: {why}")),
    };
    let judged = rehearsal::judge(&jobs, &conclusion, true);
    if !judged.passed() {
        return unanswered(format!(
            "run {id} is no complete green rehearsal: {}",
            judged.problems.join("; ")
        ));
    }
    match ci_gate::green_line(
        &transport.bin,
        &owner,
        &repo,
        id,
        Some(SUMMARY_ARTIFACT),
        out,
    ) {
        Ok(line) => Outcome::Green { line },
        Err(why) => unanswered(format!("run {id} ended green and {why}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_branch_is_the_rehearsal_prefix_the_join_and_the_tip() {
        let join = "0123456789abcdef0123456789abcdef01234567";
        let tip = "fedcba9876543210fedcba9876543210fedcba98";
        assert_eq!(
            branch_name(join, tip),
            "candidate/release-dry-0123456789ab-on-fedcba987654"
        );
    }

    #[test]
    fn the_fast_path_needs_the_flag_the_setting_and_a_p0_card() {
        assert_eq!(decide(false, Some("rehearsal"), "p0"), Ok(false));
        assert_eq!(decide(false, None, "p2"), Ok(false));
        assert_eq!(decide(true, Some("rehearsal"), "p0"), Ok(true));
        let off = decide(true, None, "p0").unwrap_err();
        assert!(off.contains("`off`"), "{off}");
        let explicit = decide(true, Some("off"), "p0").unwrap_err();
        assert!(explicit.contains("`off`"), "{explicit}");
        let other = decide(true, Some("rehearsal"), "p1").unwrap_err();
        assert!(other.contains("p1") && other.contains("not p0"), "{other}");
    }
}
