//! `moai card release-finish` (SPEC-20261214-release-finish-command): after the release pull
//! request is merged on the remote, the leader records that merge of `main` in the integration
//! branch and makes the local `main` name the same commit.
//!
//! The order of a call, so that nothing is written until everything that can be known is known
//! (every refusal before the first write ends with `nothing was changed`):
//!
//! 1. `--by leader`, the registered leader session, a full release head, an integration branch
//!    that is not `main`;
//! 2. `refs/heads/main` of `origin` is read and its objects are fetched with no credential prompt;
//! 3. that commit is a merge of exactly two parents whose second is the release head and whose
//!    tree is the release head's tree;
//! 4. the integration tip: drift, the guard's record, a case variant of the branch, and whether
//!    the tip holds `main` already. When it does not, the release head is inside the tip and the
//!    three-way merge of the tip and `main` gives the tip's tree, so the record changes no file;
//! 5. the local `main`: no symbolic ref, no case variant, no commit `origin/main` lacks, not
//!    checked out;
//! 6. the writes: the ledger row `card.sync_started`, the intent record, one compare-and-swap of
//!    the integration branch, the worktree follow, the row `card.synced`, then `refs/heads/main`
//!    (read again, moved by compare-and-swap).
//!
//! A call that stopped after any write is finished by the same call run again. No check program
//! runs, `main` is never pushed and no ref is deleted or forced. The remote copy of the
//! integration branch is the caller's last step.

use super::batch;
use crate::card::command::open_for_write;
use crate::card::drift::{self, SyncRow};
use crate::card::follow;
use crate::card::guard;
use crate::card::landed::{self, Containment, RefMove};
use crate::landcore;
use crate::ledger::workflow::LEADER_BY;
use crate::ledger::WriteLedger;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

const REMOTE: &str = "origin";
const MAIN_REF: &str = "refs/heads/main";
/// What the ledger rows name as the source of the merge (D-6).
const SOURCE: &str = "origin/main";
const ZERO: &str = "0000000000000000000000000000000000000000";
/// How many differing paths a refusal names.
const SHOWN_PATHS: usize = 20;

/// What `card release-finish` was given.
pub struct Request<'a> {
    /// This session's id, when it has one.
    pub session: Option<&'a str>,
    /// `--by`: only the leader word is accepted.
    pub by: &'a str,
    /// `--head`: the release head, 40 hex digits.
    pub head: &'a str,
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card release-finish refused: {why}")
}

/// A refusal that comes before any write.
fn unchanged(why: impl std::fmt::Display) -> String {
    refused(format!("{why}; nothing was changed"))
}

fn after_start_row(why: impl std::fmt::Display) -> String {
    refused(format!(
        "{why}; only the start row was written to the ledger and the branch did not move"
    ))
}

fn after_move(why: impl std::fmt::Display, branch: &str, merge: &str) -> String {
    refused(format!(
        "{why}; the integration branch {branch} already moved to {merge}, run the same call \
         again to close it"
    ))
}

/// The record stands and only the local `main` is left.
fn main_left(why: impl std::fmt::Display, branch: &str) -> String {
    refused(format!(
        "{why}; the record in the integration branch {branch} stands and refs/heads/main was \
         left as it is; run the same call again to finish"
    ))
}

fn text(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn git_said(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).trim().to_string()
}

/// `main` of `origin` as it stands now, with its objects in this repository.
fn remote_main(project: &Path) -> Result<String> {
    let listed = landcore::ls_remote_branch(project, REMOTE, MAIN_REF)?;
    if !listed.status.success() {
        return Err(format!("`{REMOTE}` cannot be read: {}", git_said(&listed)));
    }
    let main = String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(|(_, name)| *name == MAIN_REF)
        .map(|(sha, _)| sha.trim().to_string())
        .filter(|sha| crate::gate::is_full_sha(sha))
        .ok_or_else(|| format!("`{REMOTE}` has no {MAIN_REF}"))?;
    let fetched = landcore::fetch_branch(project, REMOTE, MAIN_REF)?;
    if !fetched.status.success() {
        return Err(format!(
            "the fetch of {MAIN_REF} from `{REMOTE}` failed: {}",
            git_said(&fetched)
        ));
    }
    let known = landcore::verify(project, &format!("{main}^{{commit}}"))?;
    if !known.status.success() {
        return Err(format!(
            "{MAIN_REF} of `{REMOTE}` moved while it was read ({main} was not fetched); run the \
             call again"
        ));
    }
    Ok(main)
}

fn paths(nul: &str) -> Vec<&str> {
    nul.split('\0').filter(|p| !p.is_empty()).collect()
}

fn listed(paths: &[&str]) -> String {
    let shown: Vec<&str> = paths.iter().copied().take(SHOWN_PATHS).collect();
    shown.join(", ")
}

/// REQ-6 to REQ-9: `main` is the merge of the release head, and holds its tree.
fn shape_of(project: &Path, main: &str, head: &str) -> Result<()> {
    let line = landcore::parents_line(project, main)?;
    let parents: Vec<&str> = line.split_whitespace().skip(1).collect();
    if parents.len() != 2 || parents[1] != head {
        return Err(format!(
            "origin/main {main} is not a two-parent merge of the release head {head}: its \
             parents are {}",
            if parents.is_empty() {
                "none".to_string()
            } else {
                parents.join(" ")
            }
        ));
    }
    let main_tree = landcore::tree_of(project, main)?;
    let head_tree = landcore::tree_of(project, head)?;
    if main_tree.trim() != head_tree.trim() {
        let out = landcore::tree_diff_names(project, head, main)?;
        let differ = paths(&out);
        return Err(format!(
            "origin/main {main} and the release head {head} differ in {} paths (first {}: {}); \
             `git diff {head} {main}` shows the whole difference; stop and report it",
            differ.len(),
            differ.len().min(SHOWN_PATHS),
            listed(&differ)
        ));
    }
    Ok(())
}

/// The local `main` as the checks found it.
struct LocalMain {
    /// The commit it names, `None` when there is no local `main`.
    at: Option<String>,
}

/// REQ-18: the local `main` can be made to name `main` without losing anything.
fn local_main(project: &Path, main: &str) -> Result<LocalMain> {
    let symbolic = landcore::symbolic_target(project, MAIN_REF)?;
    if symbolic.status.success() {
        return Err(format!(
            "the local {MAIN_REF} is a symbolic ref to {}",
            text(&symbolic)
        ));
    }
    let variants = guard::variants(project, MAIN_REF)?;
    if !variants.is_empty() {
        return Err(format!(
            "a branch differs from `main` only in letter case: {}",
            variants.join(", ")
        ));
    }
    let out = landcore::verify(project, &format!("{MAIN_REF}^{{commit}}"))?;
    let at = out.status.success().then(|| text(&out));
    if let Some(at) = &at {
        if landed::contained(project, at, main)? != Containment::Inside {
            return Err(format!(
                "the local main {at} holds a commit origin/main {main} lacks"
            ));
        }
    }
    let trees = landed::checked_out_at(project, MAIN_REF)?;
    if !trees.is_empty() {
        return Err(format!(
            "the local main is checked out in {}",
            trees.join(", ")
        ));
    }
    Ok(LocalMain { at })
}

/// REQ-13: a guard record that is there but cannot be read protects nothing, so it refuses.
fn guard_record_readable(project: &Path) -> Result<()> {
    let path = guard::common_dir_of(project)?.join(guard::RECORD_FILE);
    if std::fs::symlink_metadata(&path).is_ok() && guard::recorded_branch(project).is_none() {
        return Err(format!(
            "the protection record {} cannot be read",
            path.display()
        ));
    }
    Ok(())
}

/// The start rows of this command's merges of `main` that no `card.synced` row closes, newest
/// first.
fn open_rows(conn: &Connection, branch: &str, main: &str) -> Result<Vec<SyncRow>> {
    let mut stmt = conn
        .prepare(
            "SELECT json_extract(s.payload, '$.merge'), json_extract(s.payload, '$.old_tip') \
             FROM event s WHERE s.kind = ?1 \
               AND json_extract(s.payload, '$.branch') = ?2 \
               AND json_extract(s.payload, '$.from') = ?3 \
               AND json_extract(s.payload, '$.from_tip') = ?4 \
               AND NOT EXISTS (SELECT 1 FROM event c WHERE c.kind = ?5 \
                     AND json_extract(c.payload, '$.branch') = ?2 \
                     AND json_extract(c.payload, '$.merge') = json_extract(s.payload, '$.merge') \
                     AND json_extract(c.payload, '$.old_tip') \
                         = json_extract(s.payload, '$.old_tip')) \
             ORDER BY s.event_id DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(
            params![drift::SYNC_STARTED, branch, SOURCE, main, drift::SYNCED],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .map_err(|e| e.to_string())?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|(merge, old_tip)| row(branch, main, &merge, &old_tip))
        .collect())
}

fn row(branch: &str, main: &str, merge: &str, old_tip: &str) -> SyncRow {
    SyncRow {
        branch: branch.to_string(),
        merge: merge.to_string(),
        from: SOURCE.to_string(),
        from_tip: main.to_string(),
        old_tip: old_tip.to_string(),
        spec: None,
    }
}

/// REQ-11: the merge of the tip and `main` is the tip's own tree.
fn record_tree(project: &Path, tip: &str, head: &str, main: &str) -> Result<String> {
    if landed::contained(project, head, tip)? != Containment::Inside {
        return Err(format!(
            "the release head {head} is not inside the integration tip {tip}: land the release \
             commits first"
        ));
    }
    let tip_tree = landcore::tree_of(project, tip)?.trim().to_string();
    let out = landcore::merge_tree(project, tip, main)?;
    let merged = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_string();
    match out.status.code() {
        Some(0) if merged == tip_tree => Ok(tip_tree),
        Some(0) => {
            let out = landcore::tree_diff_names(project, &tip_tree, &merged)?;
            let differ = paths(&out);
            Err(format!(
                "the merge of origin/main {main} into the tip {tip} would change {} files: {}",
                differ.len(),
                listed(&differ)
            ))
        }
        Some(1) => {
            let out = landcore::merge_tree_names(project, tip, main)?;
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            let conflicts: Vec<&str> = text.lines().skip(1).take_while(|l| !l.is_empty()).collect();
            Err(format!(
                "the merge of origin/main {main} into the tip {tip} conflicts in: {}",
                listed(&conflicts)
            ))
        }
        _ => Err(format!(
            "git could not merge origin/main {main} into the tip {tip}: {}",
            git_said(&out)
        )),
    }
}

/// The merge commit of the record: an earlier call's when the tip has not moved since, else a new
/// one.
fn record_merge(
    project: &Path,
    session: Option<&str>,
    open: &[SyncRow],
    tree: &str,
    tip: &str,
    main: &str,
    branch: &str,
) -> Result<String> {
    for row in open.iter().filter(|r| r.old_tip == tip) {
        let line = landcore::parents_line(project, &row.merge);
        if line.is_ok_and(|l| l.split_whitespace().skip(1).eq([tip, main])) {
            return Ok(row.merge.clone());
        }
    }
    let mut message = format!(
        "merge(next-flow): record origin/main in {branch}, head {}\n\n",
        batch::short(main)
    );
    if let (Some(id), Some(key)) = (session, crate::trailers::worktree_key(project)) {
        message.push_str(&format!("Moai-Session: {id}:{key}\n"));
    }
    message.push_str("Moai-Verified: none\n");
    Ok(landcore::commit_tree(project, tree, tip, main, &message)?
        .trim()
        .to_string())
}

/// What the integration step did.
struct Recorded {
    merge: Option<String>,
    to_tip: String,
    moved: bool,
    closed_previous: bool,
    worktree_follow: Value,
}

/// `main` is inside the tip: nothing to merge; an open record of an earlier call is closed.
fn close_earlier(
    project: &Path,
    ledger: &mut WriteLedger,
    open: Vec<SyncRow>,
    full: &str,
    branch: &str,
    tip: &str,
) -> Result<Recorded> {
    let mut done = Recorded {
        merge: None,
        to_tip: tip.to_string(),
        moved: false,
        closed_previous: false,
        worktree_follow: follow::none(),
    };
    for row in open {
        if landed::contained(project, &row.merge, tip).map_err(unchanged)? != Containment::Inside {
            continue;
        }
        let stopped = |why: String| after_move(why, branch, &row.merge);
        match follow::rerun_from(project, &row.old_tip, full, branch, &row.merge)
            .map_err(stopped)?
        {
            follow::Rerun::Needed(plan) => {
                follow::apply(&plan).map_err(stopped)?;
                done.worktree_follow =
                    follow::answer(Some(&plan.tree), "finished", &plan.from, &plan.to, None);
            }
            follow::Rerun::Nothing(seen) => done.worktree_follow = seen,
        }
        drift::record_synced(ledger, &row).map_err(stopped)?;
        done.closed_previous = true;
        done.merge = Some(row.merge);
        break;
    }
    Ok(done)
}

/// The writes of the record, in order: the start row, the intent record and the compare-and-swap
/// of the branch, the worktree follow, the closing row.
fn move_and_record(
    project: &Path,
    ledger: &mut WriteLedger,
    row: &SyncRow,
    full: &str,
    plan: Option<follow::Plan>,
) -> Result<Recorded> {
    let (branch, tip, merge) = (&row.branch, &row.old_tip, &row.merge);
    let again = landed::tip_of(project, branch).map_err(unchanged)?;
    if again != *tip {
        return Err(unchanged(format!(
            "stale_base: the integration branch {branch} moved from {tip} to {again}; run the \
             call again"
        )));
    }
    guard::protected(project, true).map_err(unchanged)?;
    let common = guard::common_dir_of(project).map_err(unchanged)?;
    drift::record_sync_started(ledger, row).map_err(unchanged)?;
    guard::write_intent(&common, full, tip, merge).map_err(after_start_row)?;
    let message = format!("moai card release-finish {}", batch::short(merge));
    let attempt = landed::move_branch(project, full, merge, tip, &message);
    guard::remove_intent(&common);
    if let RefMove::Lost(why) = attempt.map_err(after_start_row)? {
        return Err(after_start_row(format!(
            "git refused to move the integration branch {branch} from {tip} to {merge}: {why}"
        )));
    }
    let mut worktree_follow = follow::none();
    if let Some(plan) = &plan {
        follow::apply(plan).map_err(|why| after_move(why, branch, merge))?;
        worktree_follow = follow::answer(Some(&plan.tree), "followed", &plan.from, &plan.to, None);
    }
    drift::record_synced(ledger, row).map_err(|why| after_move(why, branch, merge))?;
    Ok(Recorded {
        merge: Some(merge.clone()),
        to_tip: merge.clone(),
        moved: true,
        closed_previous: false,
        worktree_follow,
    })
}

/// REQ-17 and REQ-19: the local `main` names `main`, moved by compare-and-swap after a second
/// look.
fn move_local_main(
    project: &Path,
    seen: &LocalMain,
    main: &str,
    branch: &str,
) -> Result<&'static str> {
    let now = local_main(project, main).map_err(|why| main_left(why, branch))?;
    if now.at != seen.at {
        return Err(main_left(
            "the local main changed after it was checked",
            branch,
        ));
    }
    if now.at.as_deref() == Some(main) {
        return Ok("unchanged");
    }
    let old = now.at.as_deref().unwrap_or(ZERO);
    let message = format!("moai card release-finish {}", batch::short(main));
    let out = landcore::update_ref_no_deref(project, &message, MAIN_REF, main, old)
        .map_err(|why| main_left(why, branch))?;
    if !out.status.success() {
        return Err(main_left(
            format!("git refused to move the local main: {}", git_said(&out)),
            branch,
        ));
    }
    Ok(if now.at.is_none() {
        "created"
    } else {
        "fast_forwarded"
    })
}

/// `card release-finish`: see the module comment.
pub fn release_finish(project: &Path, home: &Path, req: &Request<'_>) -> Result<Value> {
    if req.by != LEADER_BY {
        return Err(unchanged(format!(
            "only the leader records a release: give --by {LEADER_BY}"
        )));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    batch::leader_reason(project, req.session, now, "release-finish")?;
    let head = req.head;
    if !crate::gate::is_full_sha(head) {
        return Err(unchanged(format!(
            "--head `{head}` is not a full 40-hex commit id"
        )));
    }
    let branch = landed::integration_branch(project).map_err(|why| {
        unchanged(format!(
            "a release is recorded in the integration branch, and the profile gives none ({why})"
        ))
    })?;
    let full = landed::branch_ref(&branch).map_err(unchanged)?;
    if full == MAIN_REF {
        return Err(unchanged(format!(
            "the integration branch is `{branch}`: there is no record of main to make"
        )));
    }

    let main = remote_main(project).map_err(unchanged)?;
    shape_of(project, &main, head).map_err(unchanged)?;

    let (_, mut ledger) = open_for_write(project, home).map_err(unchanged)?;
    let tip = landed::tip_of(project, &branch).map_err(unchanged)?;
    guard_record_readable(project).map_err(unchanged)?;
    if let Some(why) =
        drift::landing_refusal(project, ledger.conn(), &branch, &tip).map_err(unchanged)?
    {
        return Err(unchanged(why));
    }
    guard::protected(project, false).map_err(unchanged)?;
    let variants = guard::variants(project, &full).map_err(unchanged)?;
    if !variants.is_empty() {
        return Err(unchanged(format!(
            "a branch differs from the integration branch {branch} only in letter case: {}",
            variants.join(", ")
        )));
    }

    let open = open_rows(ledger.conn(), &branch, &main).map_err(unchanged)?;
    let inside = landed::contained(project, &main, &tip).map_err(unchanged)? == Containment::Inside;
    let prepared = if inside {
        None
    } else {
        let tree = record_tree(project, &tip, head, &main).map_err(unchanged)?;
        let merge = record_merge(project, req.session, &open, &tree, &tip, &main, &branch)
            .map_err(unchanged)?;
        // A worktree that has the branch checked out follows the move: every refusal of that
        // comes before the first write.
        let plan = follow::plan(project, &full, &branch, &tip, &merge).map_err(unchanged)?;
        Some((merge, plan))
    };
    let seen = local_main(project, &main).map_err(unchanged)?;

    let recorded = match prepared {
        None => close_earlier(project, &mut ledger, open, &full, &branch, &tip)?,
        Some((merge, plan)) => {
            let row = row(&branch, &main, &merge, &tip);
            move_and_record(project, &mut ledger, &row, &full, plan)?
        }
    };
    let local = move_local_main(project, &seen, &main, &branch)?;

    let mut answer = json!({
        "action": "release-finish", "branch": branch, "head": head, "main": main,
        "merge": recorded.merge, "to_tip": recorded.to_tip, "moved": recorded.moved,
        "already_recorded": !recorded.moved, "closed_previous": recorded.closed_previous,
        "worktree_follow": recorded.worktree_follow, "local_main": local,
        "local_main_before": seen.at,
    });
    if let Some(stale) = guard::repoint::observation(project) {
        answer["guard_record_stale"] = stale;
    }
    Ok(answer)
}
