//! `moai card land-batch` (SPEC-20261124-card-select-batch-land): 2 to 8 audited heads are joined
//! one after another onto the integration tip, the wide check runs once on the last join in a
//! private worktree, and each head lands through [`super::land`] in the given order.
//!
//! The loop, so that one wide run serves as many heads as it can and no result outlives its tip:
//!
//! 1. the tip is read and the pending heads are joined onto it in order (a head the tip already
//!    holds or stands on needs no join; a head that cannot be joined is dropped);
//! 2. every head is judged with the landing's read-only refusals before the first check, and a
//!    refused head leaves with no check run for it (SPEC-20261206-batch-landing-reuse). A head
//!    that leaves before a check writes one line to standard error as it leaves, and
//!    `--preflight` stops at this step and answers `would_land`, `dropped` and `unjudged` for
//!    every head ([`preview`], SPEC-20261206-land-preflight);
//! 3. the check runs on the last join, in the one private worktree of the batch that each run
//!    moves to its join, under the one heavy slot the batch holds ([`Checker`]). The worktree
//!    stands in a per-run workshop folder ([`new_workshop`]): under the project's
//!    `target/land-workshop/`, or under the system temp while the primary checkout's root holds a
//!    `node_modules` (SPEC-20261214-land-check-environment REQ-1, REQ-3), so no module resolution
//!    of the check reaches the primary checkout's own dependencies by walking up
//!    (SPEC-20261210-land-join-private-worktree REQ-1). The processes of the check see no session
//!    variable of the landing ([`without_session`]). The join tree's own dependencies are
//!    installed at the workshop root before the check. What it runs is
//!    the delta rule of SPEC-20261210-land-delta: the full join set when the landings since the
//!    ledger's newest full-set record reach `work_flow.full_set_every` (default 5) or no record
//!    exists, else only the part of the join selection that the moving heads' qualified receipts
//!    do not cover — a qualified receipt is the head's bare full-run PASS or its card-set PASS
//!    (`selection=card`, written with today's selection rule, `card_rule=4`) with its base an
//!    ancestor and the ledger's runner row confirming the
//!    line ([`cover`]), and a file two or more moving heads changed forces its targets back in.
//!    When the receipts cover every join target, no check runs, unless the join holds declared
//!    checks: no receipt's targets name those, so the run goes ahead for them with no Rust target,
//!    and when it passes, the scans stay covered as the receipts covered them
//!    (SPEC-20261221-declared-checks-with-rust REQ-19 to REQ-21). On PASS the heads land in order,
//!    each by its own compare-and-swap; the tip has moved, so what is still pending is joined and
//!    checked again. A tip that moved between the run and the landing sends the same set through
//!    step 1 again;
//! 4. on FAIL a set of one head drops that head. The log folder of the failed run is kept under
//!    `target/land-batch/`; when its failing tests belong to the file one head changed
//!    ([`check::suspect_of`]), the set without that head runs once, and a passing set lands and
//!    drops the suspect. Otherwise a larger set is cut to its first half and that half runs on its
//!    own. A passing half lands; the rest is checked again on the new tip. A head dropped for
//!    named failing tests is recorded ([`gate_red`], SPEC-20261213-landing-pipeline-waste), which
//!    `card land-queue` reads and this command never does.
//!
//! Each head is judged by the landing itself (verdict, scans, stale tip): a refusal stops the
//! batch at that head and the heads after it are reported as not run. A join candidate is landed
//! with its audited head named, so the verdict of the audited head covers it.
//!
//! A head whose card names no SPEC takes part only below tier 2 and while the tip does not hold it
//! ([`below_tier_two_reason`], SPEC-20261129-batch-lands-specless-heads); its join commit is named for the
//! head alone, and a drop names the check that refused it.
//!
//! Who may call it, what a run covers and when it gives up (SPEC revision 3):
//!
//! - the calling session must be the session of a live leader-mode entry of the lane registry
//!   ([`confirm_leader`]; the entry's name is not read); `--by leader` alone is a word anyone can
//!   type;
//! - a wide run that passed on the last join leaves a summary line in its private worktree; a
//!   full-selection PASS line of that join covers the scans the merge tree needs, so the heads land
//!   in enforce mode without a scan receipt of their own ([`receipt_covers`]). A delta run never
//!   covers the scans (SPEC-20261210-land-delta REQ-9): only a full join run does, and the batch's
//!   own full PASS is the ledger's next full-set record ([`Checker::run`], REQ-4). What the
//!   receipts of the heads cover stays covered when a run for the declared checks alone passes;
//!   that coverage is theirs, not the run's (step 3);
//! - a tip that moves after a check passed sends the heads through the join and the check again,
//!   at most [`MAX_TIP_MOVES`] times.

use super::{check, ci_gate, p0_fast_path, LandRequest};
use crate::card::input::{self, CardRef};
use crate::card::landed::{self, Containment, Standing};
use crate::landcore;
use crate::ledger::workflow::{self, LEADER_BY};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub mod bisect;
pub(in crate::card::land) mod gate_red;
pub(in crate::card::land) mod land_check;
mod precompile;
mod triage;

type Result<T> = std::result::Result<T, String>;

/// The most heads one batch lands (the card says 2 to 8).
pub const MAX_HEADS: usize = 8;

/// The most times a passing check is thrown away because the integration branch moved before the
/// heads landed. Every re-run is a cold build, so a branch that moves after each check ends the
/// batch (`tip_kept_moving`) instead of looping.
pub const MAX_TIP_MOVES: usize = 3;

/// What `card land-batch` was given.
pub struct BatchRequest<'a> {
    pub session: Option<&'a str>,
    pub by: &'a str,
    /// Each `C-n=<head>`: a card and its audited head (40 lowercase hex).
    pub pairs: &'a [String],
    /// The check program: it gets `<tip>..<join>` as its one argument, runs in a private worktree
    /// at the join and passes with exit 0. `None` runs the wide `check affected` in this process.
    /// The command line has no flag for it: the tests set it through the environment.
    pub check_cmd: Option<&'a Path>,
    /// `--preflight`: judge every head with the refusals of the landing and answer for each head,
    /// with no check, no ledger row and no ref moved (SPEC-20261206-land-preflight REQ-2, REQ-4).
    pub preflight: bool,
}

#[derive(Clone, Debug)]
struct Item {
    name: String,
    head: String,
    /// The SPEC the card names, or none: the join commit of its head is named for it.
    spec: Option<String>,
}

/// One head of a set after the join: the commit that lands for it.
struct Candidate {
    item: Item,
    commit: String,
    joined: bool,
}

fn refused(why: impl std::fmt::Display) -> String {
    refusal_of("land-batch", why)
}

/// The refusal text of the command `what`: `card <what> refused: <why>; nothing was changed`.
fn refusal_of(what: &str, why: impl std::fmt::Display) -> String {
    format!("card {what} refused: {why}; nothing was changed")
}

fn parse_pairs(pairs: &[String]) -> Result<Vec<Item>> {
    if !(2..=MAX_HEADS).contains(&pairs.len()) {
        return Err(refused(format!(
            "give 2 to {MAX_HEADS} `C-n=<head>` pairs, got {}",
            pairs.len()
        )));
    }
    let mut items: Vec<Item> = Vec::new();
    for pair in pairs {
        let Some((card, head)) = pair.split_once('=') else {
            return Err(refused(format!("`{pair}` is not `C-n=<40 hex head>`")));
        };
        if !crate::gate::is_full_sha(head) {
            return Err(refused(format!(
                "the head of `{pair}` must be 40 lowercase hex"
            )));
        }
        let name = match input::parse_ref(card).map_err(refused)? {
            CardRef::Id(n) => input::card_name(n),
            CardRef::SourceNumber(_) => {
                return Err(refused("name each card by its C-number"));
            }
        };
        if items.iter().any(|i| i.name == name || i.head == head) {
            return Err(refused(format!("`{pair}` repeats a card or a head")));
        }
        items.push(Item {
            name,
            head: head.to_string(),
            spec: None,
        });
    }
    Ok(items)
}

/// Fill each item's SPEC from the ledger. A card that names none stays in the batch only below
/// tier 2 ([`below_tier_two_reason`]); otherwise it is dropped with the reason of the refusing
/// check, since a tier 2 change lands under a SPEC. `notify` writes the line of [`leaves_now`] for
/// each drop as it is found (SPEC-20261206-land-preflight REQ-1).
fn attach_specs(
    project: &Path,
    home: &Path,
    branch: &str,
    items: Vec<Item>,
    notify: bool,
) -> Result<(Vec<Item>, Vec<Value>)> {
    let (_, ledger) = crate::card::command::open_for_write(project, home).map_err(refused)?;
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    // One tip, read for the first card with no SPEC, measures the floor of every such head.
    let mut start_tip: Option<String> = None;
    for mut item in items {
        let CardRef::Id(id) = input::parse_ref(&item.name).map_err(refused)? else {
            return Err(refused("name each card by its C-number"));
        };
        item.spec = crate::card::spec_link::kind_and_spec(ledger.conn(), id)
            .map_err(|e| refused(e.to_string()))?
            .and_then(|(_, spec)| spec);
        if item.spec.is_none() {
            let tip = match start_tip.take() {
                Some(tip) => tip,
                None => landed::tip_of(project, branch).map_err(refused)?,
            };
            let reason = below_tier_two_reason(project, ledger.conn(), id, &tip, &item.head);
            start_tip = Some(tip);
            if let Some(reason) = reason {
                dropped.push(if notify {
                    leaves_now(&item, &reason)
                } else {
                    entry(&item, Some(&reason))
                });
                continue;
            }
        }
        kept.push(item);
    }
    Ok((kept, dropped))
}

/// Why the head of a card with no SPEC may not join a batch, or `None` when it may: `tip` does
/// not hold it yet, no verdict record of the card states tier 2 (whatever its head, reviewer or
/// answer), and the head changes no tier 2 floor path, by the floor rule of the landing: neither
/// all it changed since it left `tip` nor any commit it brings in
/// ([`every_commit_below_tier_two`]). A verdict row, a commit or a changed path that cannot be
/// read answers the reason that says so. The decision is the one [`below_tier_two_reason`] has
/// always made; only the reason names its branch now.
// @cc:careful read once, when the batch starts: a tier 2 verdict recorded while the check runs is
// not seen (a new FAIL still stops the landing). A head the tip already holds is refused because the
// range from the tip to it is empty, so a floor path it changed would read as no change at all.
fn below_tier_two_reason(
    project: &Path,
    conn: &Connection,
    card_id: i64,
    tip: &str,
    head: &str,
) -> Option<String> {
    if matches!(
        landed::contained(project, head, tip),
        Ok(Containment::Inside) | Err(_)
    ) {
        return Some(
            "no_spec: the integration tip already holds the head, so there is no change to judge"
                .into(),
        );
    }
    let rows = conn.query_row(
        "SELECT count(*) FROM event WHERE card_id = ?1 AND kind = ?2",
        rusqlite::params![card_id, workflow::VERDICT_KIND],
        |r| r.get::<_, i64>(0),
    );
    let (Ok(rows), Ok(verdicts)) = (rows, workflow::verdict_events(conn, card_id)) else {
        return Some(
            "no_spec: a verdict record of the card cannot be read, so the floor cannot be judged"
                .into(),
        );
    };
    // `verdict_events` leaves unreadable rows out without a word, so the counts must agree.
    if usize::try_from(rows) != Ok(verdicts.len()) {
        return Some(
            "no_spec: a verdict record of the card cannot be read, so the floor cannot be judged"
                .into(),
        );
    }
    let stated = verdicts.iter().map(|v| v.tier).max().unwrap_or(0);
    if stated >= 2 {
        return Some(format!(
            "no_spec: a verdict of the card states tier {stated}, so its join needs a SPEC-approved head"
        ));
    }
    match super::check::floor_tier(project, tip, head, stated) {
        Err(_) => {
            return Some(
                "no_spec: the changed paths of the head cannot be read, so the floor cannot be judged"
                    .into(),
            );
        }
        Ok(tier) if tier >= 2 => {
            let paths = floor_paths_between_base_of(project, tip, head).unwrap_or_default();
            return Some(format!(
                "no_spec: the head changes tier 2 floor paths ({}): a SPEC approval is needed for its join",
                listed_paths(&paths)
            ));
        }
        Ok(_) => {}
    }
    commit_floor_reason(project, tip, head, stated)
}

/// The tier 2 floor paths a change from `base_of` (the merge base of the tip and the head, as
/// [`super::check::floor_tier`] reads it) to `head` touches, for the drop reason's prose. The
/// decision stays with [`super::check::floor_tier`]; this only names what it saw.
fn floor_paths_between_base_of(
    project: &Path,
    tip: &str,
    head: &str,
) -> std::result::Result<Vec<String>, ()> {
    let files_base = landcore::merge_base_text(project, tip, head)
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| tip.to_string());
    floor_paths_between(project, &files_base, head)
}

/// The tier 2 floor paths the change from `base` to `head` touches, by the prefix list of the
/// floor. A path that cannot be read answers an error, not an empty list.
fn floor_paths_between(
    project: &Path,
    base: &str,
    head: &str,
) -> std::result::Result<Vec<String>, ()> {
    let names = landcore::changed_names(project, base, head).map_err(|_| ())?;
    Ok(names
        .split('\0')
        .filter(|p| !p.is_empty())
        .filter(|p| crate::gate::on_floor(p))
        .map(str::to_string)
        .collect())
}

/// At most three paths, then the count of the rest.
fn listed_paths(paths: &[String]) -> String {
    let shown: Vec<&str> = paths.iter().take(3).map(String::as_str).collect();
    let mut text = shown.join("; ");
    if paths.len() > 3 {
        text.push_str(&format!("; and {} more", paths.len() - 3));
    }
    text
}

/// The drop reason for a head whose every-commit read refuses: the first commit that brings in a
/// tier 2 floor path, named by kind, with its paths when they can be read.
fn commit_floor_reason(project: &Path, tip: &str, head: &str, stated: u8) -> Option<String> {
    if every_commit_below_tier_two(project, tip, head, stated) {
        return None;
    }
    match commit_floor_offender(project, tip, head) {
        Err(()) => Some(
            "no_spec: a commit the head brings in cannot be read, so the floor cannot be judged"
                .into(),
        ),
        Ok(Some((true, _))) => Some(
            "no_spec: a merge the head brings in changes tier 2 floor paths: a SPEC approval is needed for its join"
                .into(),
        ),
        Ok(Some((false, paths))) => Some(format!(
            "no_spec: a commit the head brings in changes tier 2 floor paths ({}): a SPEC approval is needed for its join",
            listed_paths(&paths)
        )),
        Ok(None) => Some(
            "no_spec: a commit the head brings in changes tier 2 floor paths: a SPEC approval is needed for its join"
                .into(),
        ),
    }
}

/// The first commit `tip..head` holds that touches a tier 2 floor path by its own change, as
/// `(is a merge, the paths)`; `None` when every commit is clean. A commit, a merge tree or a
/// changed path that cannot be read is an error, so the reason says "cannot be read".
fn commit_floor_offender(
    project: &Path,
    tip: &str,
    head: &str,
) -> std::result::Result<Option<(bool, Vec<String>)>, ()> {
    let log = landcore::log_messages(project, &format!("{tip}..{head}")).map_err(|_| ())?;
    for record in log
        .split('\u{1e}')
        .map(|r| r.trim_start_matches('\n'))
        .filter(|r| !r.trim().is_empty())
    {
        let mut fields = record.splitn(3, '\u{1f}');
        let (Some(commit), Some(parents)) = (fields.next(), fields.next()) else {
            return Err(());
        };
        match parents.split_whitespace().collect::<Vec<_>>()[..] {
            [parent] => {
                let paths = floor_paths_between(project, parent, commit)?;
                if !paths.is_empty() {
                    return Ok(Some((false, paths)));
                }
            }
            [first, second] => {
                let out = landcore::merge_tree(project, first, second).map_err(|_| ())?;
                if !matches!(out.status.code(), Some(0 | 1)) {
                    return Err(());
                }
                let text = String::from_utf8_lossy(&out.stdout);
                let Some(merged) = text.lines().next().map(str::trim).filter(|l| !l.is_empty())
                else {
                    return Err(());
                };
                let paths = floor_paths_between(project, merged, commit)?;
                if !paths.is_empty() {
                    return Ok(Some((true, paths)));
                }
            }
            _ => return Err(()),
        }
    }
    Ok(None)
}

/// Whether each commit `head` brings in beyond `tip` stays below the tier 2 floor by itself. A
/// merge of two parents is judged by what it changes itself ([`merge_below_tier_two`]); a merge of
/// more parents, a commit with no parent and a log that cannot be read answer no.
// @cc:careful the range from the tip to the head shows the net change only. A head that holds a
// floor change of another card and takes it back shows none there, yet landing both drops that
// card's file, so every commit is read.
fn every_commit_below_tier_two(project: &Path, tip: &str, head: &str, stated: u8) -> bool {
    let Ok(log) = landcore::log_messages(project, &format!("{tip}..{head}")) else {
        return false;
    };
    log.split('\u{1e}')
        .map(|record| record.trim_start_matches('\n'))
        .filter(|record| !record.trim().is_empty())
        .all(|record| {
            let mut fields = record.splitn(3, '\u{1f}');
            let (Some(commit), Some(parents)) = (fields.next(), fields.next()) else {
                return false;
            };
            match parents.split_whitespace().collect::<Vec<_>>()[..] {
                [parent] => super::check::floor_tier(project, parent, commit, stated)
                    .is_ok_and(|tier| tier < 2),
                [first, second] => merge_below_tier_two(project, commit, [first, second], stated),
                _ => false,
            }
        })
}

/// Whether what the merge `commit` changes itself stays below the tier 2 floor: the paths where its
/// tree differs from the tree git makes of its two parents, conflicted or not. A merge that took a
/// side over a change of the other differs there. A merge git cannot compute answers no.
// @cc:careful never compare with the parents: a merge that picks one parent's file takes the other's
// change back and equals a parent. [`super::check::floor_tier`] takes the tree as its range base,
// as no merge base of a tree exists.
fn merge_below_tier_two(project: &Path, commit: &str, parents: [&str; 2], stated: u8) -> bool {
    let Ok(out) = landcore::merge_tree(project, parents[0], parents[1]) else {
        return false;
    };
    if !matches!(out.status.code(), Some(0 | 1)) {
        return false;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(merged) = text.lines().next().map(str::trim).filter(|l| !l.is_empty()) else {
        return false;
    };
    super::check::floor_tier(project, merged, commit, stated).is_ok_and(|tier| tier < 2)
}

pub(super) fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

/// The session confirms itself as the leader (SPEC D-12; the rule of `internal/loop.md`, "The
/// confirmed leader"): the lane registry holds a live entry in mode `leader`, and its `session`
/// is the session that made this call — the entry's name is not read
/// (SPEC-20261203-release-leader-name D-1). The name of a session, its folder or the word
/// `--by leader` prove nothing; an unreadable registry is a refusal, never an answer of "yes".
pub(crate) fn confirm_leader(project: &Path, session: Option<&str>, now: i64) -> Result<()> {
    leader_reason(project, session, now, "land-batch")
}

/// The host session ids of the registered leader entries (SPEC-20261219-rejoin-note-binding D-1):
/// the `session` of each entry in mode `leader` and its `previous_sessions`, so a note the leader
/// wrote before a restart is still the leader's. `live_at` set keeps only the entries whose lease
/// runs past that time (the gate of a write); `None` keeps every leader entry (the read of an
/// old note). An unreadable registry is an error, never an empty list.
pub fn leader_session_ids(project: &Path, live_at: Option<i64>) -> Result<Vec<String>> {
    let entries = crate::lane_registry::session_entries(project)
        .map_err(|why| format!("the lane registry cannot be read ({why})"))?;
    Ok(entries
        .iter()
        .filter(|e| e.mode.as_deref() == Some("leader"))
        .filter(|e| live_at.is_none_or(|now| e.lease_until > now))
        .flat_map(|e| e.session.iter().chain(&e.previous_sessions))
        .cloned()
        .collect())
}

/// The one leader gate of the card commands that move the integration branch beyond the head a
/// card submitted: [`confirm_leader`] for `land-batch` and `land-sync`, and the internal join of
/// a single `card land` (SPEC-20261209-land-join-shared-files REQ-5). `what` is the command's
/// name (`land-batch`, `land-sync`, `land`); it starts the refusal (`card <what> refused: ...`)
/// and picks what only the leader may do there. The gate binds mode, a live lease and the
/// session, and reads no entry name (SPEC-20261203-release-leader-name D-1); the four causes and
/// their words are the same for all.
pub(super) fn leader_reason(
    project: &Path,
    session: Option<&str>,
    now: i64,
    what: &str,
) -> Result<()> {
    let refused = |why: String| refusal_of(what, why);
    let does = match what {
        "land-batch" => "lands a batch",
        "land-sync" => "syncs a branch",
        "release-finish" => "records a release",
        "land" => "lands a card by its internal join",
        _ => "runs this command",
    };
    let Some(me) = session else {
        return Err(refused(format!(
            "this call has no session id, and only the registered leader session {does}"
        )));
    };
    let entries = crate::lane_registry::session_entries(project)
        .map_err(|why| refused(format!("the lane registry cannot be read ({why})")))?;
    let live = entries
        .iter()
        .find(|e| e.mode.as_deref() == Some("leader") && e.lease_until > now);
    match live {
        None => {
            // The newest leader entry of this very session whose lease ended: the refusal names
            // when it ended and the command that renews it under its own name. Without one the
            // command carries a `--name` placeholder: `session-register` refuses a call with no
            // name, so a command typed as written must name it.
            let ended = entries
                .iter()
                .filter(|e| e.mode.as_deref() == Some("leader") && e.session.as_deref() == Some(me))
                .max_by_key(|e| e.lease_until);
            let said = "no live leader entry in mode `leader` for this session is registered:";
            Err(refused(match ended {
                Some(entry) => format!(
                    "{said} its entry `{name}` expired at {at}; the leader window renews it with \
                     `moai session-register . --name {name} --mode leader` (`/moai leader`)",
                    name = entry.name,
                    at = crate::baseline::utc_from_epoch(entry.lease_until),
                ),
                // REQ-3: with no entry at all the command names the project's own leader name,
                // so it works as printed.
                None => format!(
                    "{said} the leader window registers itself with `moai session-register . \
                     --name leader-{} --mode leader` (`/moai leader`)",
                    crate::session::project_names(project).current
                ),
            }))
        }
        Some(entry) if entry.session.as_deref() == Some(me) => Ok(()),
        Some(_) => Err(refused(
            "this session is not the session of the registered leader entry".to_string(),
        )),
    }
}

/// Whether `line` is the summary of a full wide run of `last`: a `check-affected` line that names
/// the head `last` (12 hex digits), ends in `result=PASS`, carries no `selection=` word (a
/// `--card` or `--lane` run checked a part) and no `delta=` word (the landing batch's narrowed
/// run checked a part too, SPEC-20261210-land-delta REQ-9). Such a run ran every listed scan on
/// the tree that lands, so its receipt covers the scans of the heads it holds (SPEC D-11).
pub(super) fn receipt_covers(line: &str, last: &str) -> bool {
    let line = line.strip_suffix('\n').unwrap_or(line);
    if line.contains('\n') {
        return false;
    }
    let words: Vec<&str> = line.split(' ').collect();
    words.first() == Some(&"check-affected")
        && words
            .iter()
            .any(|w| w.strip_prefix("head=") == Some(short(last)))
        && words.last() == Some(&"result=PASS")
        && !words.iter().any(|w| w.starts_with("selection="))
        && !words.iter().any(|w| w.starts_with("delta="))
}

/// Whether a summary line names a landing batch's delta run: the `delta=` word the narrowed run
/// writes on its own line (SPEC-20261210-land-delta REQ-9). Such a line is no receipt of any
/// kind — it ran a part, and its own word says so.
fn delta_line(line: &str) -> bool {
    line.strip_suffix('\n')
        .unwrap_or(line)
        .split(' ')
        .any(|w| w.starts_with("delta="))
}

/// Writes the summary line of an in-process run where `moai check affected` writes it for its
/// caller (`<out>/summary.txt`), so that [`read_run_receipt`] finds it. The command line does this
/// after the run returns; a direct call of `check_affected::run_timed` does not.
/// The options of the wide check of a batch: the full selection, and no earlier run is read —
/// the wide check is the safety net (SPEC-20261125-check-affected-rerun REQ-11).
pub(super) fn wide_options() -> crate::check_affected::RunOptions {
    crate::check_affected::RunOptions {
        slot_dir: None,
        max: None,
        // No caller floor: the wide check follows the machine's `limits.json`, else 50 GB.
        min_free_gb: None,
        out: None,
        pick: crate::check_affected::Pick::Full,
        integration_ref: None,
        full: true,
    }
}

pub(super) fn record_summary(answer: &Value) {
    if let (Some(out), Some(summary)) = (answer["out"].as_str(), answer["summary"].as_str()) {
        let _ = crate::card::ready_receipt::write_summary(Path::new(out), summary);
    }
}

/// Writes what an in-process run measured beside its log, under the same stem
/// (SPEC-20261129-landing-check-times). A write error is ignored: a measurement never changes a
/// landing, so a reader cannot count on a record, nor on it belonging to the log beside it.
fn record_times(log: &Path, times: crate::check_affected::Times) {
    let record = json!({
        "slot_wait_sec": times.slot_wait_sec,
        "test_step_sec": times.test_step_sec,
    });
    let _ = std::fs::write(log.with_extension("times.json"), format!("{record}\n"));
}

/// The summary line a wide run left in its private worktree `work` for the join `last`, or
/// `None` when there is none or it is not a small regular file.
pub(super) fn read_run_receipt(work: &Path, last: &str) -> Option<String> {
    let file = work
        .join("target")
        .join(format!("check-affected-{}", short(last)))
        .join("summary.txt");
    let meta = std::fs::symlink_metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    std::fs::read_to_string(&file).ok()
}

/// The trailers of a join commit: its SPEC, the lander's session and no verification kind.
pub(super) fn trailers(project: &Path, session: Option<&str>, spec: &str) -> String {
    format!("Moai-Spec: {spec}\n{}", session_trailers(project, session))
}

/// The trailers of a join commit that names no SPEC: the lander's session and no verification kind.
fn session_trailers(project: &Path, session: Option<&str>) -> String {
    let mut text = String::new();
    if let (Some(id), Some(key)) = (session, crate::trailers::worktree_key(project)) {
        text.push_str(&format!("Moai-Session: {id}:{key}\n"));
    }
    text.push_str("Moai-Verified: none\n");
    text
}

/// The message of a join commit of `head` (12 digits shown) that lands for `spec`: named for the
/// SPEC, or for the head alone when there is none. Never a card number. The one form the batch's
/// joins and the single land's internal join use (SPEC-20261209-land-join-shared-files D-4).
pub(super) fn join_message(
    project: &Path,
    session: Option<&str>,
    branch: &str,
    spec: Option<&str>,
    head: &str,
) -> String {
    let head = short(head);
    match spec {
        Some(spec) => format!(
            "merge(next-flow): {spec} into {branch}, head {head}\n\n{}",
            trailers(project, session, spec)
        ),
        None => format!(
            "merge(next-flow): head {head} into {branch}\n\n{}",
            session_trailers(project, session)
        ),
    }
}

/// The heads that joined and the heads that did not, each with its reason.
type Joined = (Vec<Candidate>, Vec<(Item, String)>);

/// Join `items` in order onto `tip`. A head the cursor already holds or stands on lands as it is;
/// any other is merged with `git merge-tree --write-tree` and a merge commit that has the cursor
/// as its first parent. The heads that cannot be joined come back with the reason.
fn join(
    project: &Path,
    session: Option<&str>,
    branch: &str,
    tip: &str,
    items: &[Item],
) -> Result<Joined> {
    let mut cursor = tip.to_string();
    let mut out = Vec::new();
    let mut bad = Vec::new();
    for item in items {
        match landed::contained(project, &item.head, &cursor)? {
            Containment::NotACommit => {
                bad.push((
                    item.clone(),
                    format!(
                        "not_a_commit: {} is not a commit of this repository",
                        item.head
                    ),
                ));
                continue;
            }
            Containment::Inside => {
                out.push(Candidate {
                    item: item.clone(),
                    commit: item.head.clone(),
                    joined: false,
                });
                continue;
            }
            Containment::Outside => {}
        }
        if landed::standing(project, &item.head, &cursor)? == Standing::OnTip {
            cursor = item.head.clone();
            out.push(Candidate {
                item: item.clone(),
                commit: item.head.clone(),
                joined: false,
            });
            continue;
        }
        let tree = match landcore::merge_tree_text(project, &cursor, &item.head) {
            Ok(text) => text.lines().next().unwrap_or("").trim().to_string(),
            Err(why) => {
                // A conflict says which paths and which card or tip it conflicts with; any other
                // failure keeps git's own text (SPEC-20261209-card-overlap-merge-tree REQ-10).
                let before: Vec<(&str, &str)> = out
                    .iter()
                    .map(|c: &Candidate| (c.item.name.as_str(), c.item.head.as_str()))
                    .collect();
                let why = super::super::overlap::conflict_reason(
                    project, tip, &cursor, &item.name, &item.head, &before,
                )
                .unwrap_or(why);
                bad.push((item.clone(), format!("join_failed: {why}")));
                continue;
            }
        };
        let message = join_message(project, session, branch, item.spec.as_deref(), &item.head);
        let commit = landcore::commit_tree(project, &tree, &cursor, &item.head, &message)
            .map_err(|why| {
                format!(
                    "join_failed: the merge commit of {} cannot be made: {why}",
                    item.name
                )
            })?
            .trim()
            .to_string();
        cursor = commit.clone();
        out.push(Candidate {
            item: item.clone(),
            commit,
            joined: true,
        });
    }
    Ok((out, bad))
}

/// What one check run gave.
pub(super) struct Run {
    pub(super) exit: i32,
    pub(super) log: PathBuf,
    /// The run passed and left a full-selection PASS summary of the join: its scans are covered.
    pub(super) scans_covered: bool,
    /// A failed run: where its log folder was kept (SPEC-20261206-batch-landing-reuse REQ-9).
    pub(super) logs: Option<PathBuf>,
    /// A failed run whose logs were not kept: why.
    pub(super) logs_note: Option<String>,
    /// What the landing gate on GitHub did for this run, when it was asked (SPEC-20261212-land-gate-ci):
    /// its outcome, the branch and run it used, the reason it fell back and the log that names them.
    pub(super) gate: Option<Value>,
}

/// The variable that the boundary suite of the hook reads (`tests/hook_bash_boundary_cli.rs`,
/// `tests/hook_preflight_bypass_cli.rs`): a checkout under a temporary root builds its fixture
/// world only in the folder this names, because a sibling folder it calls "outside" would lie
/// "inside" a temporary root. The private worktree of a landing check can stand in a folder
/// under the system temp ([`new_workshop`]), so every wide check names it
/// (SPEC-20261211-land-workshop-boundary-world REQ-1).
const BOUNDARY_WORLD_VAR: &str = "MOAI_BOUNDARY_TEST_WORLD";

/// The folder under the project's `target/` that a landing check names as that world. The reader
/// of the variable makes the folder; the checker makes none.
const BOUNDARY_WORLD_DIR: &str = "land-boundary-world";

/// A variable of this process that every check inherits, set for as long as the guard lives and
/// only when the caller named none (SPEC-20261211-land-workshop-boundary-world REQ-2); when the
/// guard goes, the process holds what it held before (REQ-3): the variable was unset, so it is
/// unset again.
struct EnvDefault {
    name: &'static str,
    /// The guard set the variable, so it takes it out again.
    set: bool,
}

impl EnvDefault {
    fn unless_named(name: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
        let set = std::env::var_os(name).is_none();
        if set {
            std::env::set_var(name, value);
        }
        EnvDefault { name, set }
    }
}

impl Drop for EnvDefault {
    fn drop(&mut self) {
        if self.set {
            std::env::remove_var(self.name);
        }
    }
}

/// Variables of this process taken out for as long as the guard lives; when it goes, each one
/// that was set holds its value again and an unset one stays unset
/// (SPEC-20261214-land-check-environment REQ-4, REQ-5).
struct EnvHidden {
    held: Vec<(&'static str, std::ffi::OsString)>,
}

impl EnvHidden {
    fn of(names: &[&'static str]) -> Self {
        let held: Vec<_> = names
            .iter()
            .filter_map(|&name| std::env::var_os(name).map(|value| (name, value)))
            .collect();
        for (name, _) in &held {
            std::env::remove_var(name);
        }
        EnvHidden { held }
    }
}

impl Drop for EnvHidden {
    fn drop(&mut self) {
        for (name, value) in &self.held {
            std::env::set_var(name, value);
        }
    }
}

/// Runs `step`, which starts processes of a landing check, with the session variables of this
/// process taken out, so no check depends on the session that lands (REQ-4). They are back when
/// `step` returns, before anything is recorded (REQ-5).
fn without_session<T>(step: impl FnOnce() -> T) -> T {
    let _hidden = EnvHidden::of(&crate::session_current::SOURCES);
    step()
}

/// The per-run workshop folder of a landing check (SPEC-20261214-land-check-environment REQ-1,
/// REQ-3). While the root of the primary checkout holds a `node_modules` entry, a link included,
/// it is made under the system temp, so no walk up from the check reaches that entry; else under
/// `<project>/target/land-workshop/`, which is no temporary folder.
fn new_workshop(project: &Path) -> std::io::Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("moai-land-workshop-");
    if std::fs::symlink_metadata(project.join("node_modules")).is_ok() {
        return builder.tempdir();
    }
    let parent = project.join("target").join("land-workshop");
    std::fs::create_dir_all(&parent)?;
    builder.tempdir_in(parent)
}

/// What one batch keeps across its checks (SPEC-20261206-batch-landing-reuse): the heavy slot of
/// its in-process checks, taken once with the queue's front place, and the one private worktree,
/// which each later check moves to its join so that the build folder of the earlier check carries
/// over. The worktree stands in a per-run workshop folder ([`new_workshop`]); the folder goes
/// when the batch ends, and only what the batch created inside it is removed
/// (SPEC-20261210-land-join-private-worktree REQ-9). Both go back when the batch ends:
/// the explicit [`Checker::finish`] says what stayed, and dropping the value on an error path
/// does the same without an answer.
pub(super) struct Checker<'a> {
    project: &'a Path,
    /// The ledger's HOME the batch's own full-set PASS is recorded in
    /// (SPEC-20261210-land-delta REQ-4); `None` records nothing, for the one private run of
    /// `card land` and `card land-sync`, which is no batch record.
    home: Option<&'a Path>,
    /// The HOME and the cards the gate's run record names
    /// (SPEC-20261215-lane-status-line REQ-6), apart from `home`: a single landing records its
    /// run and no batch row.
    record_home: Option<PathBuf>,
    record_cards: Vec<String>,
    work: Option<PathBuf>,
    /// The join `work` is checked out at: a place for the same join is no git call at all.
    placed: Option<String>,
    /// The workshop folder of this run ([`new_workshop`]): the parent of the private
    /// worktree. It is made when the first worktree is placed and removed, its content
    /// included, when the batch ends (REQ-9).
    workshop: Option<tempfile::TempDir>,
    /// The worktree was newly made or replaced and its dependencies are not installed yet
    /// (SPEC-20261210-land-join-private-worktree REQ-7). The coverage read of
    /// SPEC-20261210-land-delta places the worktree before the run that installs, so the
    /// placement and the install are apart: the next run installs once, inside its held slot.
    install_pending: bool,
    slot: Option<crate::heavy_slot::Held>,
    /// The seconds the batch queued for its slot, recorded with the first run that used it.
    slot_wait: Option<u64>,
    env_set: bool,
    /// The world folder this process names for its checks while the batch runs, unless the caller
    /// named one (SPEC-20261211-land-workshop-boundary-world REQ-1 to REQ-3).
    world: Option<EnvDefault>,
    /// The landing takes the p0 fast path (SPEC-20261217-release-rehearsal REQ-16): a complete
    /// green rehearsal run of the join answers the gate before the land gate is asked. Only a
    /// single landing sets it; the batch never does.
    p0: bool,
}

impl<'a> Checker<'a> {
    pub(super) fn new(project: &'a Path, home: Option<&'a Path>) -> Self {
        Checker {
            project,
            home,
            record_home: home.map(Path::to_path_buf),
            record_cards: Vec::new(),
            work: None,
            placed: None,
            workshop: None,
            install_pending: false,
            slot: None,
            slot_wait: None,
            env_set: false,
            p0: false,
            world: None,
        }
    }

    /// Takes the heavy slot of the batch once: the leader's front place, held until the batch ends,
    /// and handed to each in-process check by the variable that `check affected` reads, so no check
    /// queues again (REQ-3). A refusal is `check_not_started` and nothing lands (REQ-4).
    fn take_slot(&mut self, base: &Path, last: &str) -> Result<()> {
        let opts = wide_options();
        let folder = crate::heavy_slot::default_dir()
            .map_err(|e| format!("check_not_started: no folder for the heavy slot: {e}"))?;
        let (max, limits, _) = crate::heavy_slot::resolve(
            &folder,
            opts.max.map(|m| m as usize),
            opts.min_free_gb.map(u64::from),
            None,
            None,
        )
        .map_err(|e| format!("check_not_started: the heavy slot is refused: {e}"))?;
        let mut progress: Box<dyn std::io::Write> =
            match std::fs::File::create(base.join(format!("{}-slot.log", short(last)))) {
                Ok(file) => Box::new(file),
                Err(_) => Box::new(std::io::sink()),
            };
        let command: Vec<String> = std::env::args_os()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let asked = std::time::Instant::now();
        let held = crate::heavy_slot::hold_ordered(
            &folder,
            max,
            "land-batch",
            &command,
            limits,
            &mut *progress,
            true,
        )
        .map_err(|code| {
            format!("check_not_started: no heavy slot (exit {code}); nothing was landed")
        })?;
        if !held.inherited() {
            self.slot_wait = Some(asked.elapsed().as_secs());
        }
        std::env::set_var(crate::heavy_slot::SLOT_FD_ENV, held.env_value());
        self.env_set = true;
        self.slot = Some(held);
        Ok(())
    }

    /// Gives the batch's heavy slot back while no local check runs: the batch waits for the remote
    /// gate, or its heads are landing (SPEC-20261218-batch-slot-idle-release REQ-1). The variable
    /// that hands the slot to an in-process check goes with it. A later local check takes the
    /// slot again at the front place (REQ-3: `prepare` sees no slot), and a slot that cannot be
    /// taken then is that check's `check_not_started` (REQ-2). A batch that holds no slot (a
    /// check program of the test seam, or the slot already given back) changes nothing.
    pub(super) fn give_slot_back(&mut self) {
        Self::release_slot(&mut self.slot, &mut self.env_set);
    }

    /// [`Checker::give_slot_back`] on the two fields it changes, so a closure can hold them while
    /// the rest of the checker is borrowed.
    fn release_slot(slot: &mut Option<crate::heavy_slot::Held>, env_set: &mut bool) {
        if *env_set {
            std::env::remove_var(crate::heavy_slot::SLOT_FD_ENV);
            *env_set = false;
        }
        *slot = None;
    }

    /// The private worktree at `last`, placed without running anything: the tree the batch
    /// re-derives the coverage of its receipts on, and the tree the check runs on
    /// (SPEC-20261210-land-delta REQ-1). A run reuses what this placed. The worktree stands in
    /// this run's workshop folder ([`new_workshop`]).
    fn worktree(&mut self, last: &str, number: usize) -> Result<PathBuf> {
        self.place(last, number)
    }

    /// The private worktree at `last`: the first check makes it, each later one moves it (REQ-5);
    /// a worktree that cannot be moved is replaced by a new one at the join (REQ-6). A place for
    /// the join it already sits at is no git call: the coverage read and the run share it. The
    /// worktree stands in this run's workshop folder ([`new_workshop`]), and a folder that cannot
    /// be made is `check_not_started`. A worktree newly made or replaced marks its dependencies
    /// as not yet installed, so they are installed once per placement
    /// (SPEC-20261210-land-join-private-worktree REQ-7).
    fn place(&mut self, last: &str, number: usize) -> Result<PathBuf> {
        if let Some(work) = self.work.clone() {
            if self.placed.as_deref() == Some(last) {
                return Ok(work);
            }
            if landcore::worktree::move_detached(&work, last).is_ok() {
                self.placed = Some(last.to_string());
                return Ok(work);
            }
            let text = work.to_string_lossy().to_string();
            let _ = landcore::worktree::remove(self.project, &text);
            let _ = landcore::worktree::prune(self.project);
            self.work = None;
            self.placed = None;
        }
        let workshop = match self.workshop.as_ref() {
            Some(dir) => dir.path().to_path_buf(),
            None => {
                let dir = new_workshop(self.project).map_err(|e| {
                    format!("check_not_started: the workshop folder cannot be made: {e}")
                })?;
                let path = dir.path().to_path_buf();
                self.workshop = Some(dir);
                path
            }
        };
        let work = workshop.join(format!("{}-{number}", short(last)));
        let text = work.to_string_lossy().to_string();
        landcore::worktree::add_detached(self.project, &text, last).map_err(|why| {
            format!("check_not_started: the private worktree cannot be made: {why}")
        })?;
        self.placed = Some(last.to_string());
        self.work = Some(work.clone());
        self.install_pending = true;
        Ok(work)
    }

    /// Removes the private worktree. `Some(folder)` names a folder that stayed (REQ-8).
    pub(super) fn finish(mut self) -> Option<String> {
        self.release()
    }

    fn release(&mut self) -> Option<String> {
        if self.env_set {
            std::env::remove_var(crate::heavy_slot::SLOT_FD_ENV);
            self.env_set = false;
        }
        self.slot = None;
        self.world = None;
        self.placed = None;
        self.install_pending = false;
        let work = self.work.take()?;
        let text = work.to_string_lossy().to_string();
        let _ = landcore::worktree::remove(self.project, &text);
        let _ = landcore::worktree::prune(self.project);
        let left = std::fs::symlink_metadata(&work).is_ok().then_some(text);
        // The workshop folder itself goes with everything it still holds, before the answer is
        // made; only this run's own folder is removed, nothing outside it
        // (SPEC-20261210-land-join-private-worktree REQ-9). A workshop that could not be emptied
        // (a worktree that stayed) is the folder the answer names above.
        self.workshop = None;
        left
    }

    /// What every check of the batch needs before it starts: the heavy slot of the in-process
    /// checks (none for a check program of the test seam), the world folder of the boundary suite,
    /// and the private worktree at `last`. The compile check before the gate shares it with the
    /// wide check, so both start from one setup.
    fn prepare(
        &mut self,
        base: &Path,
        last: &str,
        number: usize,
        check: Option<&Path>,
    ) -> Result<PathBuf> {
        if check.is_none() && self.slot.is_none() {
            self.take_slot(base, last)?;
        }
        // The world folder of the boundary suite, named for every check this checker starts, the
        // program of the test seam and the steps of the wide run alike; the placement of the
        // private worktree and its removal are not touched by it (REQ-1, REQ-4).
        if self.world.is_none() {
            self.world = Some(EnvDefault::unless_named(
                BOUNDARY_WORLD_VAR,
                self.project.join("target").join(BOUNDARY_WORLD_DIR),
            ));
        }
        self.place(last, number)
    }

    /// Run the check on `last` in the private worktree of the batch. `Err` means the check could
    /// not start; an exit code other than 0 is a FAIL, and the log folder of a failed run is moved
    /// under `<project>/target/land-batch/` before the worktree moves on (REQ-9). A `delta`
    /// selection narrows the in-process run to exactly those targets
    /// (SPEC-20261210-land-delta REQ-1); `None` runs the full join set.
    pub(super) fn run(
        &mut self,
        check: Option<&Path>,
        tip: &str,
        last: &str,
        number: usize,
        delta: Option<&crate::check_affected::Selection>,
    ) -> Result<Run> {
        let project = self.project;
        let base = project.join("target").join("land-batch");
        std::fs::create_dir_all(&base)
            .map_err(|e| format!("check_not_started: cannot create {}: {e}", base.display()))?;
        let work = self.prepare(&base, last, number, check)?;
        let log = base.join(format!("{}-{number}.log", short(last)));
        let range = format!("{tip}..{last}");
        let slot_wait = self.slot_wait.take();
        // The dependencies of a workshop that was just made or replaced: installed at its root,
        // inside the held slot, before the check (SPEC-20261210-land-join-private-worktree
        // REQ-5, REQ-7). The placement may have come from the coverage read before this run
        // (SPEC-20261210-land-delta REQ-1), so the pending mark, not this call's placement,
        // decides. A refusal here is `check_not_started` and nothing lands (REQ-6).
        if self.install_pending {
            without_session(|| install_dependencies(&work, &log))?;
            self.install_pending = false;
        }
        let result = match check {
            Some(program) => {
                // The log may already hold the install of this run, so the check's own output
                // is appended, never truncated (REQ-5).
                without_session(|| run_logged(program, &[range.as_str()], &work, &log)).and_then(
                    |started| {
                        started.map(|s| s.code().unwrap_or(1)).map_err(|e| {
                            format!("check_not_started: {} cannot run: {e}", program.display())
                        })
                    },
                )
            }
            None => {
                let opts = wide_options();
                let started = without_session(|| match delta {
                    Some(sel) => {
                        crate::check_affected::run_timed_delta(&work, &range, &opts, Some(sel))
                    }
                    None => crate::check_affected::run_timed(&work, &range, &opts),
                });
                match started {
                    Ok((answer, mut times)) => {
                        let summary = answer["summary"].as_str().unwrap_or_default();
                        append_log(&log, &format!("{summary}\n"));
                        record_summary(&answer);
                        // The check inherited the slot the batch took, so its own wait is none; the
                        // first run records the wait of the batch for it.
                        if times.slot_wait_sec.is_none() {
                            times.slot_wait_sec = slot_wait;
                        }
                        record_times(&log, times);
                        // REQ-4: the batch's own full PASS is the ledger's next full-set record; a
                        // delta run records none. A row that cannot be written changes no result.
                        if delta.is_none() && answer["result"] == "PASS" {
                            if let (Some(home), Some(out)) = (self.home, answer["out"].as_str()) {
                                let _ = super::runner_row::record_full(
                                    project,
                                    home,
                                    Path::new(out),
                                    summary,
                                );
                            }
                        }
                        Ok(i32::from(answer["result"] != "PASS"))
                    }
                    Err(why) => Err(format!("check_not_started: {why}")),
                }
            }
        };
        // The receipt of the run is read before the worktree goes (SPEC D-11). Only this program's own
        // wide run covers the scans (REQ-20): a replaced check program may write any line, and a
        // delta run claims no scan coverage at all (REQ-9).
        let scans_covered = check.is_none()
            && delta.is_none()
            && matches!(result, Ok(0))
            && read_run_receipt(&work, last).is_some_and(|line| receipt_covers(&line, last));
        // A failed run keeps its log folder before the worktree moves on or goes (REQ-9, REQ-10).
        let (logs, logs_note) = match &result {
            Ok(exit) if *exit != 0 => keep_logs(&work, &base, last, number),
            _ => (None, None),
        };
        result.map(|exit| Run {
            exit,
            log,
            scans_covered,
            logs,
            logs_note,
            gate: None,
        })
    }
}

impl Checker<'_> {
    /// The landing's check of a join (SPEC-20261212-land-gate-ci): the run of the gate on GitHub
    /// when the project asks for it and no check program of the test seam is set (REQ-10), the
    /// local wide check otherwise and wherever the gate cannot answer (REQ-2). A gate run is a
    /// full run whatever `delta` says: its Linux job runs the whole selection of the join. A green
    /// run's Linux line is the check receipt of the join (REQ-3, REQ-4) and, when it passes
    /// [`receipt_covers`], the ledger's next full-set record (REQ-9); a red run keeps the failing
    /// tests its artifact names in a folder the triage reads like a local log folder (REQ-5).
    pub(super) fn run_gated(
        &mut self,
        check: Option<&Path>,
        tip: &str,
        last: &str,
        number: usize,
        delta: Option<&crate::check_affected::Selection>,
    ) -> Result<Run> {
        if check.is_some() || !ci_gate::enabled(self.project) {
            return self.run(check, tip, last, number, delta);
        }
        let base = self.project.join("target").join("land-batch");
        std::fs::create_dir_all(&base)
            .map_err(|e| format!("check_not_started: cannot create {}: {e}", base.display()))?;
        let stem = format!("{}-{number}", short(last));
        let gate_log = base.join(format!("{stem}-gate.log"));
        let out = base.join(format!("{stem}-gate"));
        // A join that does not compile is found here, in this worktree, and never pushed
        // (SPEC-20261214-land-gate-precompile REQ-1, REQ-2).
        if let Some(broken) = self.precompile(last, number, &base)? {
            return Ok(broken);
        }
        let recording = ci_gate::Recording {
            home: self.record_home.as_deref(),
            cards: &self.record_cards,
        };
        let log = base.join(format!("{stem}.log"));
        // The p0 fast path (SPEC-20261217-release-rehearsal REQ-16 to REQ-20): a complete green
        // rehearsal run of this join answers the gate; every other answer, with its reason in the
        // gate log, goes on to the ordinary land gate below.
        if self.p0 {
            let p0_out = base.join(format!("{stem}-p0"));
            let tried =
                p0_fast_path::attempt(self.project, &recording, tip, last, &p0_out, &gate_log);
            if let ci_gate::Outcome::Green { line } = &tried.outcome {
                append_log(&log, line);
                let scans_covered = receipt_covers(line, last);
                if scans_covered {
                    if let Some(home) = self.home {
                        let _ = super::runner_row::record_full(self.project, home, &p0_out, line);
                    }
                }
                let mut gate = ci_gate::record(&tried, None, &gate_log);
                gate["source"] = serde_json::Value::from("p0-rehearsal");
                return Ok(Run {
                    exit: 0,
                    log,
                    scans_covered,
                    logs: None,
                    logs_note: None,
                    gate: Some(gate),
                });
            }
            let why = match &tried.outcome {
                ci_gate::Outcome::Unanswered { why } => why.clone(),
                _ => "the run gave no green answer".to_string(),
            };
            append_log(
                &gate_log,
                &format!("p0 rehearsal: no answer: {why}; the land gate decides\n"),
            );
            eprintln!("moai: p0 rehearsal: {why}; asking the land gate instead");
        }
        // The remote run needs no local slot: it goes back once the branch is pushed and the
        // wait starts, and is taken again only when the gate gives no answer and the local wide
        // check decides. An attempt that ends before the push (no GitHub remote, no workflow
        // file) keeps the slot, which the local check then inherits.
        let slot = &mut self.slot;
        let env_set = &mut self.env_set;
        let mut give_back = || {
            Self::release_slot(slot, env_set);
        };
        let attempt = ci_gate::attempt(
            self.project,
            &recording,
            tip,
            last,
            &out,
            &gate_log,
            &mut give_back,
        );
        match &attempt.outcome {
            ci_gate::Outcome::Green { line } => {
                append_log(&log, line);
                let scans_covered = receipt_covers(line, last);
                if scans_covered {
                    if let Some(home) = self.home {
                        let _ = super::runner_row::record_full(self.project, home, &out, line);
                    }
                }
                Ok(Run {
                    exit: 0,
                    log,
                    scans_covered,
                    logs: None,
                    logs_note: None,
                    gate: Some(ci_gate::record(&attempt, None, &gate_log)),
                })
            }
            ci_gate::Outcome::Red { failed } => {
                append_log(&log, "land gate: the run of the join ended red\n");
                let (logs, logs_note) = keep_gate_failures(&base, last, number, failed.as_deref());
                Ok(Run {
                    exit: 1,
                    log,
                    scans_covered: false,
                    logs,
                    logs_note,
                    gate: Some(ci_gate::record(&attempt, None, &gate_log)),
                })
            }
            ci_gate::Outcome::Unanswered { why } => {
                append_log(
                    &gate_log,
                    &format!("land gate: unanswered: {why}; the local wide check decides\n"),
                );
                eprintln!("moai: land gate: {why}; running the local wide check instead");
                let mut run = self.run(None, tip, last, number, delta)?;
                run.gate = Some(ci_gate::record(&attempt, Some(why), &gate_log));
                Ok(run)
            }
        }
    }
}

/// The bisect's gate over the real GitHub attempts (SPEC-20261216-land-gate-github-bisect): a
/// half join is built on the tip, precompiled (REQ-8, D-6 — a join that does not compile is
/// never pushed) and pushed without waiting (D-2); the answers are read after both pushes, and
/// every branch pushed is deleted before the bisect goes on (REQ-10). It is the provider of
/// [`bisect::decide`], whose decision rules live in [`bisect`].
struct BisectGate<'a, 'b, 'c> {
    project: &'a Path,
    session: Option<&'a str>,
    branch: &'a str,
    tip: &'a str,
    checker: &'c mut Checker<'b>,
    /// The HOME the runs of the halves are recorded under.
    record_home: Option<PathBuf>,
    /// The folder the half joins' precompile logs and worktrees are named under.
    base: PathBuf,
    /// The gate log of the red answer the bisect narrows.
    log: PathBuf,
    /// The `(join, branch)` pairs pushed and not yet deleted, in push order: `answer` waits in
    /// this order (D-2), `cleanup` deletes every branch of them (REQ-10).
    pushed: std::collections::VecDeque<(String, String)>,
    /// The pushes `answer` has waited for already, so it asks for the next one.
    awaited: usize,
    /// The branches that stayed on the remote (SPEC-20261212-land-gate-ci REQ-8).
    left: Vec<String>,
    /// The rounds this bisect ran: one cleanup is one round.
    rounds: usize,
    /// The next number of the private worktree and the logs a half's precompile names; the
    /// batch's own runs take `runs.len() + n`, so each red run's bisect takes a block of its own.
    seq: usize,
}

impl bisect::GateAnswers<Item> for BisectGate<'_, '_, '_> {
    fn push(&mut self, half: &[Item]) -> std::result::Result<(), String> {
        let (cands, bad) = join(self.project, self.session, self.branch, self.tip, half)
            .map_err(|why| format!("the half join cannot be read: {why}"))?;
        if let Some((item, why)) = bad.first() {
            return Err(format!(
                "the half join cannot be made: {} leaves it: {why}",
                item.name
            ));
        }
        let commit = chain_end(self.project, self.tip, &cands);
        self.seq += 1;
        if let Some(broken) = self
            .checker
            .precompile(&commit, self.seq, &self.base)
            .map_err(|why| format!("check_not_started: {why}"))?
        {
            let why = broken
                .gate
                .as_ref()
                .and_then(|g| g["error"].as_str())
                .unwrap_or("the compile check found no error line");
            return Err(format!(
                "the half join does not compile, so no run can answer for it: {why}"
            ));
        }
        let branch = ci_gate::push_bisect_join(self.project, self.tip, &commit, &self.log)?;
        self.pushed.push_back((commit, branch));
        Ok(())
    }

    fn answer(&mut self, half: &[Item]) -> bisect::Answer {
        let join = match self.pushed.get(self.awaited) {
            Some((join, _)) => join.clone(),
            None => return bisect::Answer::Undecided,
        };
        self.awaited += 1;
        let cards: Vec<String> = half.iter().map(|i| i.name.clone()).collect();
        let recording = ci_gate::Recording {
            home: self.record_home.as_deref(),
            cards: &cards,
        };
        match ci_gate::wait_bisect_join(self.project, &recording, &join, &self.log) {
            ci_gate::HalfAnswer::Green => bisect::Answer::Green,
            ci_gate::HalfAnswer::Red => bisect::Answer::Red,
            ci_gate::HalfAnswer::Undecided => bisect::Answer::Undecided,
        }
    }

    fn cleanup(&mut self) {
        let branches: Vec<String> = self.pushed.drain(..).map(|(_, branch)| branch).collect();
        self.awaited = 0;
        self.rounds += 1;
        self.left.extend(ci_gate::delete_bisect_branches(
            self.project,
            &branches,
            &self.log,
        ));
    }
}

/// Keeps the failing tests a red gate run named in a folder of its own under `base`, with one
/// `*test*.log` file the triage reads like the test log of a local run (REQ-5). No list: the
/// answer says so, and the batch takes the rule that holds for a log that names no test (REQ-6).
fn keep_gate_failures(
    base: &Path,
    last: &str,
    number: usize,
    failed: Option<&str>,
) -> (Option<PathBuf>, Option<String>) {
    let Some(text) = failed else {
        return (
            None,
            Some("the gate run left no failing-test list".to_string()),
        );
    };
    for n in 0..100 {
        let stem = format!("{}-{number}-failed", short(last));
        let to = base.join(if n == 0 { stem } else { format!("{stem}-{n}") });
        if std::fs::symlink_metadata(&to).is_ok() {
            continue;
        }
        let written = std::fs::create_dir_all(&to)
            .and_then(|()| std::fs::write(to.join("gate-failed-tests.log"), text));
        return match written {
            Ok(()) => (Some(to), None),
            Err(e) => (
                None,
                Some(format!("the failing-test list cannot be kept: {e}")),
            ),
        };
    }
    (
        None,
        Some("no free name for the failing-test folder".to_string()),
    )
}

/// What one probe gave (SPEC-20261211-land-batch-triage): its exit and the text its failing tests
/// are read from.
pub(super) struct ProbeRun {
    pub(super) exit: i32,
    pub(super) text: String,
}

impl Checker<'_> {
    /// Runs the check with the test targets `targets` on `join` in the private worktree of the
    /// batch, which moves to the join like for a check (REQ-4, REQ-11): the delta run of
    /// SPEC-20261210-land-delta with a selection of nothing but those targets, so the one
    /// process this file starts is still the check program and the in-process check does the
    /// rest. A probe is no landing check: its result drops a head and never stands for a
    /// landing (D-5), and it records no full-set row. `Err` means the probe could not start.
    pub(super) fn probe(
        &mut self,
        check: Option<&Path>,
        tip: &str,
        join: &str,
        seq: usize,
        targets: &BTreeSet<String>,
    ) -> Result<ProbeRun> {
        let selection = crate::check_affected::Selection {
            rust: targets.clone(),
            scans: crate::check_affected::Scans::None,
            areas: std::collections::BTreeMap::new(),
            units: Vec::new(),
            whole: BTreeSet::new(),
            lib_tests: BTreeSet::new(),
        };
        let run = self.run(check, tip, join, seq, Some(&selection))?;
        let text = check::failure_text(run.logs.as_deref(), &run.log).unwrap_or_default();
        Ok(ProbeRun {
            exit: run.exit,
            text,
        })
    }
}

/// One check in a private worktree of its own, removed when the check ended: what `card land-sync`
/// needs, a single run with nothing to carry over. No full-set record: one head's check is no
/// batch record (SPEC-20261210-land-delta REQ-4).
pub(super) fn run_check(
    project: &Path,
    recording: &ci_gate::Recording<'_>,
    check: Option<&Path>,
    tip: &str,
    last: &str,
    number: usize,
) -> Result<Run> {
    run_check_with(project, recording, check, tip, last, number, false)
}

/// [`run_check`] with the p0 fast path of a single landing (`p0`, SPEC-20261217-release-rehearsal
/// REQ-16): a complete green rehearsal run of the join answers the gate first.
pub(super) fn run_check_with(
    project: &Path,
    recording: &ci_gate::Recording<'_>,
    check: Option<&Path>,
    tip: &str,
    last: &str,
    number: usize,
    p0: bool,
) -> Result<Run> {
    let mut checker = Checker::new(project, None);
    checker.p0 = p0;
    checker.record_home = recording.home.map(Path::to_path_buf);
    checker.record_cards = recording.cards.to_vec();
    let run = checker.run_gated(check, tip, last, number, None);
    let _ = checker.finish();
    run
}

/// Appends `text` to `log`, creating it. A run log may already hold the install of the same run
/// (REQ-5), and a log that cannot be written never changes a result.
fn append_log(log: &Path, text: &str) {
    use std::io::Write;
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .and_then(|mut file| file.write_all(text.as_bytes()));
    let _ = written;
}

/// The tool and its arguments for the package-manager lockfile at the root of the join tree
/// (SPEC-20261210-land-join-private-worktree REQ-5): the first lockfile of the table wins. A tree
/// with none at its root (a Rust-only project) gets no install step.
fn install_command(root: &Path) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    const TABLE: &[(&str, &str, &[&str])] = &[
        ("bun.lock", "bun", &["install", "--frozen-lockfile"]),
        ("bun.lockb", "bun", &["install", "--frozen-lockfile"]),
        ("package-lock.json", "npm", &["ci"]),
        ("pnpm-lock.yaml", "pnpm", &["install", "--frozen-lockfile"]),
        ("yarn.lock", "yarn", &["install", "--immutable"]),
    ];
    TABLE
        .iter()
        .find(|(lock, _, _)| root.join(lock).is_file())
        .map(|(lock, tool, args)| (*lock, *tool, *args))
}

/// The wide check of a single `card land` whose head stands on the tip
/// (SPEC-20261213-land-single-gate REQ-1): the range `tip..head` through the same
/// [`run_check`] the join and the batch use, so the landing gate on GitHub, its local fallback,
/// the private worktree and the log are one code path. `Ok(None)` is the debug build's test
/// switch (REQ-7): no run.
pub(super) fn run_single_check(
    project: &Path,
    recording: &ci_gate::Recording<'_>,
    check: Option<&Path>,
    tip: &str,
    head: &str,
    p0: bool,
) -> Result<Option<Run>> {
    if own_check_skipped(check) {
        return Ok(None);
    }
    run_check_with(project, recording, check, tip, head, 1, p0).map(Some)
}

/// The test switch that skips the wide check of a single landing (SPEC-20261213-land-single-gate
/// REQ-7, REQ-8): the one place that reads it, only in a debug build, and only when no check
/// program is named, so a test that names one always gets it run. A release build does not read
/// the variable at all, like the other `MOAI_TEST_*` switches. The command line has no flag for it.
fn own_check_skipped(check: Option<&Path>) -> bool {
    #[cfg(debug_assertions)]
    {
        check.is_none()
            && std::env::var_os("MOAI_TEST_LAND_GATE").is_some_and(|value| value == "skip")
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = check;
        false
    }
}

/// The tests' seam for the install command (REQ-5): the one place that reads it, and a release
/// build does not read the variable at all, like the check seams of `ops/card.rs`. The command
/// line has no flag for it. When it names a program, that program replaces the install tool and
/// runs at the workshop root with the lockfile's arguments.
fn install_seam() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        std::env::var_os("MOAI_TEST_LAND_INSTALL").map(PathBuf::from)
    }
    #[cfg(not(debug_assertions))]
    {
        None
    }
}

/// Starts `program` with `args` in `dir`, its output appended to `log` (created when missing), and
/// waits for it. The one process this file starts, as the landing boundary scan allows: the check
/// program and the dependency install of the workshop both run through it. The outer `Err` is a
/// log that cannot be written, the inner one a program that cannot start; each caller words its
/// own refusal.
fn run_logged(
    program: &Path,
    args: &[&str],
    dir: &Path,
    log: &Path,
) -> Result<std::io::Result<std::process::ExitStatus>> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|e| format!("check_not_started: cannot write {}: {e}", log.display()))?;
    let again = file
        .try_clone()
        .map_err(|e| format!("check_not_started: {e}"))?;
    Ok(Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(again)
        .status())
}

/// Installs the join tree's dependencies at the workshop root `work`, before the check, while the
/// batch holds its heavy slot (REQ-5, REQ-7). The output goes beside the check's into the run
/// log. A tool that cannot start or exits non-zero refuses the run as `check_not_started`,
/// naming the tool the lockfile names and the error; nothing is landed (REQ-6). A tree with no
/// lockfile at its root is installed by no step.
fn install_dependencies(work: &Path, log: &Path) -> Result<()> {
    let Some((lock, tool, args)) = install_command(work) else {
        return Ok(());
    };
    let program = install_seam().unwrap_or_else(|| PathBuf::from(tool));
    let status = run_logged(&program, args, work, log)?.map_err(|e| {
        format!(
            "check_not_started: the join tree holds {lock}, and the install with {tool} \
             does not start: {e}; nothing was landed"
        )
    })?;
    match status.code() {
        Some(0) => Ok(()),
        Some(code) => Err(format!(
            "check_not_started: the join tree holds {lock}, and the install with {tool} \
             exited {code}; nothing was landed"
        )),
        None => Err(format!(
            "check_not_started: the join tree holds {lock}, and the install with {tool} \
             ended as {status}; nothing was landed"
        )),
    }
}

impl Drop for Checker<'_> {
    /// An error path leaves the batch without [`Checker::finish`]: the worktree and the slot still
    /// go back.
    fn drop(&mut self) {
        let _ = self.release();
    }
}

/// Moves the log folder of the failed run of `last` out of the private worktree to a free name
/// under `base`, which is under the primary checkout's `target/land-batch/`. The worktree can
/// stand under the system temp, so a rename can cross a device; when it does, the folder is
/// copied into place and deleted from the workshop
/// (SPEC-20261210-land-join-private-worktree REQ-4). The answer is the new path, or why there is
/// none.
fn keep_logs(
    work: &Path,
    base: &Path,
    last: &str,
    number: usize,
) -> (Option<PathBuf>, Option<String>) {
    let from = work
        .join("target")
        .join(format!("check-affected-{}", short(last)));
    if !from.is_dir() {
        return (None, Some("the run left no log folder".to_string()));
    }
    for n in 0..100 {
        let stem = format!("{}-{number}-failed", short(last));
        let to = base.join(if n == 0 { stem } else { format!("{stem}-{n}") });
        if std::fs::symlink_metadata(&to).is_ok() {
            continue;
        }
        return match std::fs::rename(&from, &to) {
            Ok(()) => (Some(to), None),
            Err(e) if cross_device(&e) => match copy_tree(&from, &to) {
                Ok(()) => match std::fs::remove_dir_all(&from) {
                    Ok(()) => (Some(to), None),
                    Err(e) => (
                        Some(to),
                        Some(format!(
                            "the log folder was copied into place, and its original in the \
                             workshop cannot be deleted: {e}"
                        )),
                    ),
                },
                Err(e) => (
                    None,
                    Some(format!("the log folder cannot be copied into place: {e}")),
                ),
            },
            Err(e) => (None, Some(format!("the log folder cannot be moved: {e}"))),
        };
    }
    (None, Some("no free name for the log folder".to_string()))
}

/// Whether `e` is the error a rename gives when it would cross a device: `EXDEV` (Linux/macOS
/// errno 18) or `ERROR_NOT_SAME_DEVICE` (Windows 17), as `apply.rs` reads it.
fn cross_device(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(18) | Some(17))
}

/// Copies the folder `from` to `to`, folders and files included, for the cross-device fallback of
/// [`keep_logs`]. A link is copied by its target's content, so a link whose target cannot be read
/// fails the copy, and the note names it.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

fn entry(item: &Item, why: Option<&str>) -> Value {
    match why {
        Some(why) => json!({"card": item.name, "head": item.head, "reason": why}),
        None => json!({"card": item.name, "head": item.head}),
    }
}

/// The entry of a head that leaves the batch before a check runs and, as it leaves, one line on
/// standard error: `drop <card> <short head>: <reason>`. The reason is the text the answer carries
/// for the head, so the line and the answer cannot differ (SPEC-20261206-land-preflight REQ-1,
/// REQ-6). A line that cannot be written changes nothing: the drop stays in the answer.
fn leaves_now(item: &Item, why: &str) -> Value {
    use std::io::Write;
    let _ = writeln!(
        std::io::stderr(),
        "drop {} {}: {why}",
        item.name,
        short(&item.head)
    );
    entry(item, Some(why))
}

/// Whether a reason says that the judgment could not be made, rather than what it found: the
/// preview answers such a head `unjudged`, never `would_land` (SPEC-20261206-land-preflight REQ-3).
fn says_unreadable(why: &str) -> bool {
    why.contains("cannot be read")
}

/// `land-batch --preflight` (SPEC-20261206-land-preflight REQ-2 to REQ-4, REQ-6): the heads that
/// [`attach_specs`] kept are joined (commit objects only, no ref moves) and judged by the landing's
/// own refusals ([`refused_by_landing`]), the way the batch judges them before its first check; a
/// refused head leaves the set and the rest is joined and judged again, so every head ends in
/// `would_land`, `dropped` or `unjudged`. The scans a PASS would cover are assumed (D-3), and the
/// answer says so with `scans_assumed: true`. No check starts, no ledger row is written and no ref
/// moves; the landing judges again with the state of its own time.
fn preview(
    project: &Path,
    home: &Path,
    req: &BatchRequest<'_>,
    branch: &str,
    mut set: Vec<Item>,
    first_drops: Vec<Value>,
) -> Result<Value> {
    let (mut unjudged, mut dropped): (Vec<Value>, Vec<Value>) = first_drops
        .into_iter()
        .partition(|e| e["reason"].as_str().is_some_and(says_unreadable));
    let mut would_land: Vec<Value> = Vec::new();
    // Each pass settles the set or takes one head out of it, so the loop ends.
    while !set.is_empty() {
        let tip = landed::tip_of(project, branch).map_err(refused)?;
        let (cands, bad) = join(project, req.session, branch, &tip, &set)?;
        let mut leaving: Vec<(Item, String)> = bad;
        if leaving.is_empty() && cands.iter().any(|c| landed_moves(project, &c.commit, &tip)) {
            if let Some((item, why)) = refused_by_landing(project, home, req, &cands, &tip, true) {
                leaving.push((item, format!("land_refused: {why}")));
            }
        }
        if leaving.is_empty() {
            would_land = cands.iter().map(|c| entry(&c.item, None)).collect();
            break;
        }
        for (item, why) in leaving {
            set.retain(|p| p.name != item.name);
            let sorted = entry(&item, Some(&why));
            if says_unreadable(&why) {
                unjudged.push(sorted);
            } else {
                dropped.push(sorted);
            }
        }
    }
    let mut answer = json!({
        "action": "land-batch", "preflight": true, "branch": branch,
        "would_land": would_land, "dropped": dropped, "unjudged": unjudged,
        "scans_assumed": true, "checks_run": 0, "writes": false,
    });
    super::warn_in_linked_worktree(&mut answer);
    Ok(answer)
}

/// `card land-batch`: see the module comment.
pub fn land_batch(project: &Path, home: &Path, req: &BatchRequest<'_>) -> Result<Value> {
    if req.by != LEADER_BY {
        return Err(refused(format!(
            "only the leader lands a card until the typed verdict exists: give --by {LEADER_BY}"
        )));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    // C-739 (SPEC-20261208-leader-lease-renew-same-session REQ-1, REQ-2): the leader window's own
    // lease ends quietly, and a batch refused for it stops every landing. An ended entry of this
    // session is renewed here and nowhere else: `land-sync`, `card release` and `check affected`
    // share the gate below and keep refusing an ended lease (REQ-4).
    if let Some(me) = req.session {
        crate::lane_registry::renew_leader_lease(project, me, now)
            .map_err(|why| refused(format!("the leader lease cannot be renewed ({why})")))?;
    }
    confirm_leader(project, req.session, now)?;
    let parsed = parse_pairs(req.pairs)?;
    let branch = landed::integration_branch(project).map_err(|why| {
        refused(format!(
            "a landing is made on the integration branch, and the profile gives none ({why})"
        ))
    })?;
    let (mut pending, mut dropped) = attach_specs(project, home, &branch, parsed, !req.preflight)?;
    if req.preflight {
        return preview(project, home, req, &branch, pending, dropped);
    }

    let mut landed_cards: Vec<Value> = Vec::new();
    let mut runs: Vec<Value> = Vec::new();
    let mut stopped: Value = Value::Null;
    let mut not_run: Vec<Value> = Vec::new();
    let mut moved_tips = 0usize;
    // The lane receipts that stood in for a check, for the heads that then landed.
    let mut receipts_used: Vec<Value> = Vec::new();
    // The lane receipts that qualified but that the ledger does not confirm, with the reason
    // (SPEC-20261206-batch-runner-row REQ-3).
    let mut receipts_refused: Vec<Value> = Vec::new();
    // The join targets the receipts reused and the ones the batch ran, over every check of the
    // batch (SPEC-20261210-land-delta REQ-5).
    let mut reused_total = 0usize;
    let mut ran_total = 0usize;
    // The gate branches that stayed on the remote because they could not be deleted
    // (SPEC-20261212-land-gate-ci REQ-8).
    let mut gate_left: Vec<String> = Vec::new();
    let mut checker = Checker::new(project, Some(home));
    // The heads a failed check drops for named tests are remembered, so the next queue leaves
    // them out (SPEC-20261213-landing-pipeline-waste REQ-1 to REQ-4).
    let mut red_heads = gate_red::Recorder::new(project, home, req.session);
    let mut land_checks = land_check::Recorder::new(project, home, req.session);

    'outer: while !pending.is_empty() {
        // The heads this round checks, in landing order, and the head left out of the set for the
        // estimate run (SPEC-20261206-batch-landing-reuse REQ-11).
        let mut set: Vec<Item> = pending.clone();
        let mut aside: Option<Cut> = None;
        loop {
            let tip = landed::tip_of(project, &branch).map_err(refused)?;
            let (cands, bad) = join(project, req.session, &branch, &tip, &set)?;
            if !bad.is_empty() {
                for (item, why) in &bad {
                    dropped.push(leaves_now(item, why));
                    pending.retain(|p| p.name != item.name);
                }
                continue 'outer;
            }
            let last = chain_end(project, &tip, &cands);
            // Heads the tip already holds need no check; a set of them lands as it is.
            let moves = cands.iter().any(|c| landed_moves(project, &c.commit, &tip));
            // Every head is judged before the first check, with what the landing refuses without
            // a write: a head that would be refused after the check leaves now, with no check run
            // for it (REQ-1). The scans a PASS covers are only known after the check, so this
            // judgment assumes them; the judgment after the check is the real one (REQ-2).
            if moves {
                if let Some((item, why)) =
                    refused_by_landing(project, home, req, &cands, &tip, true)
                {
                    dropped.push(leaves_now(&item, &format!("land_refused: {why}")));
                    pending.retain(|p| p.name != item.name);
                    continue 'outer;
                }
            }
            let mut scans_covered = false;
            // Set by a run that only the declared checks force, in place of a skip: the scan
            // coverage that skip would have reported, which holds when the run passes.
            let mut skip_scans = false;
            let mut used_now: Vec<Value> = Vec::new();
            // What this round's check does (SPEC-20261210-land-delta REQ-1 to REQ-4): the full
            // join set when the landings recorded since the ledger's newest full-set record
            // reach the period or no record exists; else only the delta of the join selection
            // that the qualified receipts do not cover, with the targets a file two or more
            // moving heads changed forced back in; nothing at all when every target is covered.
            enum Round {
                /// No branch move: nothing to check.
                Still,
                /// Every join target is covered and the join holds no declared check: no check
                /// runs, as the whole-set skip of SPEC-20261206-batch-landing-reuse did, now per
                /// target.
                Skip,
                /// The full join set: the cadence said so, or the join selection cannot be read.
                Full,
                /// The named delta of the join selection.
                Delta(crate::check_affected::Selection),
            }
            let mut reused_now = 0usize;
            let mut ran_now = 0usize;
            let mut failed_logs: Option<PathBuf> = None;
            let round = if !moves {
                Round::Still
            } else {
                let number = runs.len() + 1;
                // The tree of the join: the coverage is re-derived on it, so the delta matches
                // what a run on the join would pick (REQ-1).
                let work = match checker.worktree(&last, number) {
                    Ok(work) => work,
                    Err(why) => {
                        stopped = json!({"code": "check_not_started", "why": why});
                        break 'outer;
                    }
                };
                let join_range = format!("{tip}..{last}");
                // What a run on the join would pick, with the same function the run uses (REQ-1).
                let join = crate::check_affected::choose_facts(
                    &work,
                    &join_range,
                    crate::check_affected::Pick::Full,
                );
                let forced_full = match landings_after_full_record(home, project) {
                    None => true,
                    Some(n) => n >= full_set_every(project) as usize,
                };
                match join {
                    // The join selection cannot be read: the wide check runs as before, and its
                    // own answer names what could not be read.
                    Err(_) => Round::Full,
                    Ok((join_facts, _, join_chosen)) => {
                        ran_now = join_chosen.selection.rust.len();
                        // The receipts are read whatever the cadence decided, so a file that
                        // stands as a receipt without the ledger's row is named
                        // (SPEC-20261206-batch-runner-row REQ-3) whether the check runs or not.
                        let cov = cover(project, home, &tip, &cands, &work, &join_facts);
                        for refused in cov.refused {
                            if !receipts_refused.contains(&refused) {
                                receipts_refused.push(refused);
                            }
                        }
                        if forced_full {
                            // The cadence said so: the wide check runs and no receipt stands in.
                            Round::Full
                        } else {
                            used_now = cov.used;
                            let mut delta: BTreeSet<String> = join_chosen
                                .selection
                                .rust
                                .difference(&cov.covered)
                                .cloned()
                                .collect();
                            delta.extend(cov.forced);
                            let covered = cov.all_qualified && delta.is_empty();
                            // @cc:careful a declared check has no Rust target, so no receipt
                            // covers it: skipping would land a join its checks never ran on.
                            if covered && !join_facts.stack.has_declared() {
                                // Every join target is covered: no check runs, as the whole-set
                                // skip did, now per target. Only bare full-run receipts stand in
                                // for the scans (REQ-9).
                                reused_now = join_chosen.selection.rust.len();
                                ran_now = 0;
                                scans_covered = cov.all_bare;
                                Round::Skip
                            } else {
                                skip_scans = covered && cov.all_bare;
                                reused_now =
                                    join_chosen.selection.rust.len().saturating_sub(delta.len());
                                ran_now = delta.len();
                                Round::Delta(crate::check_affected::Selection {
                                    rust: delta,
                                    ..join_chosen.selection.clone()
                                })
                            }
                        }
                    }
                }
            };
            let exit = match round {
                Round::Still | Round::Skip => 0,
                Round::Full | Round::Delta(_) => {
                    let narrowed = match &round {
                        Round::Delta(sel) => Some(sel),
                        _ => None,
                    };
                    checker.record_cards = set.iter().map(|i| i.name.clone()).collect();
                    match checker.run_gated(req.check_cmd, &tip, &last, runs.len() + 1, narrowed) {
                        Ok(run) => {
                            let mut record = json!({
                                "cards": set.iter().map(|i| i.name.clone()).collect::<Vec<_>>(),
                                "range": format!("{tip}..{last}"),
                                "exit": run.exit,
                                "log": run.log.to_string_lossy(),
                                "scans_covered": run.scans_covered,
                                "reused": reused_now,
                                "ran": ran_now,
                            });
                            // A gate run that answered was a full run: it names no delta.
                            let gate_ran = run
                                .gate
                                .as_ref()
                                .is_some_and(|g| g["outcome"] != "unanswered");
                            if let Round::Delta(sel) = &round {
                                if !gate_ran {
                                    record["delta"] = json!(sel.rust.len());
                                }
                            }
                            if let Some(gate) = &run.gate {
                                record["gate"] = gate.clone();
                                if let Some(left) = gate["left"].as_str() {
                                    gate_left.push(left.to_string());
                                }
                            }
                            if run.exit != 0 {
                                record["logs"] =
                                    json!(run.logs.as_ref().map(|p| p.to_string_lossy()));
                                if let Some(note) = &run.logs_note {
                                    record["logs_note"] = json!(note);
                                }
                            }
                            // SPEC-20261214-land-gate-precompile REQ-4, REQ-6: a join that did not
                            // compile keeps its first error in the record; every executed check
                            // run is one `card.land_check` event.
                            let compile = run
                                .gate
                                .as_ref()
                                .filter(|g| g["outcome"] == "precompile_red")
                                .map(|g| (g["error"].as_str().unwrap_or(""), g["file"].as_str()));
                            if let Some((first, file)) = compile {
                                record["precompile"] = json!({"error": first, "file": file});
                            }
                            let via = if compile.is_some() {
                                land_check::Via::Precompile
                            } else if run
                                .gate
                                .as_ref()
                                .is_some_and(|g| g["outcome"] != "unanswered")
                            {
                                land_check::Via::Gate
                            } else {
                                land_check::Via::Local
                            };
                            let signatures = if run.exit != 0 {
                                let text = check::failure_text(run.logs.as_deref(), &run.log);
                                land_check::signatures(text.as_deref(), compile)
                            } else {
                                Vec::new()
                            };
                            land_checks.record(
                                &set.iter()
                                    .map(|i| (i.name.clone(), i.head.clone()))
                                    .collect::<Vec<_>>(),
                                via,
                                run.exit != 0,
                                &signatures,
                            );
                            runs.push(record);
                            scans_covered = run.scans_covered || (skip_scans && run.exit == 0);
                            failed_logs = run.logs;
                            run.exit
                        }
                        Err(why) => {
                            stopped = json!({"code": "check_not_started", "why": why});
                            break 'outer;
                        }
                    }
                }
            };
            reused_total += reused_now;
            ran_total += ran_now;
            if exit != 0 {
                // SPEC-20261211-land-batch-triage: what the failing tests say, read once. A run
                // whose failures all name the machine is no verdict on a head (REQ-2).
                let failure = runs
                    .last()
                    .and_then(|r| r["log"].as_str())
                    .and_then(|log| check::failure_text(failed_logs.as_deref(), Path::new(log)));
                // SPEC-20261216-land-gate-github-bisect REQ-1: a red answer of the GitHub gate
                // for a join of two or more heads is bisected on GitHub — both half joins are
                // pushed at once, exactly one red half narrows the set, and the culprit is
                // dropped while the rest re-joins here (REQ-3 to REQ-5). Every other red takes
                // today's local path below, and a bisect that names no culprit hands the set to
                // it unchanged (REQ-6, REQ-7, REQ-9).
                if req.check_cmd.is_none()
                    && ci_gate::enabled(project)
                    && set.len() >= 2
                    && runs.last().and_then(|r| r["gate"]["outcome"].as_str()) == Some("red")
                {
                    let record_home = checker.record_home.clone();
                    let base = project.join("target").join("land-batch");
                    let log = runs
                        .last()
                        .and_then(|r| r["gate"]["log"].as_str())
                        .map(PathBuf::from)
                        .unwrap_or_default();
                    let mut gate = BisectGate {
                        project,
                        session: req.session,
                        branch: &branch,
                        tip: &tip,
                        checker: &mut checker,
                        record_home,
                        base,
                        log,
                        pushed: std::collections::VecDeque::new(),
                        awaited: 0,
                        left: Vec::new(),
                        rounds: 0,
                        seq: runs.len() * 1000,
                    };
                    let outcome = bisect::decide(&set, &mut gate);
                    gate_left.append(&mut gate.left);
                    let rounds = gate.rounds;
                    if let Some(last_run) = runs.last_mut() {
                        last_run["bisect"] = match &outcome {
                            bisect::Decision::Culprit { drop, .. } => json!({
                                "outcome": "drop",
                                "card": drop.name.as_str(),
                                "rounds": rounds,
                            }),
                            bisect::Decision::Local { why } => json!({
                                "outcome": "local",
                                "rounds": rounds,
                                "why": why.as_str(),
                            }),
                        };
                    }
                    match outcome {
                        bisect::Decision::Culprit { drop, why, land } => {
                            let tests = gate_red::head_failures(failure.as_deref());
                            red_heads.record(&drop, &tests, &why);
                            dropped.push(entry(&drop, Some(&why)));
                            pending.retain(|p| p.name != drop.name);
                            set = land;
                            continue;
                        }
                        bisect::Decision::Local { .. } => {}
                    }
                }
                if let Some(text) = failure.as_deref() {
                    let failed = check::failed_tests(text);
                    let machine = check::machine_failures(text, &failed);
                    if !failed.is_empty() && machine.len() == failed.len() {
                        if let Some(last_run) = runs.last_mut() {
                            last_run["triage"] = json!({
                                "failed": triage::show(&failed),
                                "machine": triage::show(&machine),
                                "stopped": "check_environment",
                            });
                        }
                        stopped = json!({
                            "code": "check_environment",
                            "why": format!(
                                "every failing test of the check says `{}`: the machine, not a \
                                 head, failed it, so no head is dropped and nothing landed; free \
                                 the disk and run the batch again",
                                check::MACHINE_TEXT
                            ),
                            "tests": triage::show(&machine),
                        });
                        break 'outer;
                    }
                }
                if set.len() == 1 {
                    let item = set[0].clone();
                    pending.retain(|p| p.name != item.name);
                    // The kept failed-detail folder is named beside the record's log line, so
                    // the details a TSCONFIG_ERROR class of failure holds are found without
                    // guessing (SPEC-20261210-land-join-private-worktree REQ-8, D-3).
                    let kept = match failed_logs.as_ref() {
                        Some(folder) => format!("; its kept folder is {}", folder.display()),
                        None => String::new(),
                    };
                    let compile_error = runs
                        .last()
                        .and_then(|r| r["precompile"]["error"].as_str())
                        .map(String::from);
                    let (why, tests) = match compile_error {
                        Some(first) => (
                            format!(
                                "check_failed: the join of this head alone does not compile: {first}"
                            ),
                            vec![format!("compile: {first}")],
                        ),
                        None => (
                            format!(
                                "check_failed: the check exited {exit} on the join of this head alone{kept}"
                            ),
                            gate_red::head_failures(failure.as_deref()),
                        ),
                    };
                    red_heads.record(&item, &tests, &why);
                    dropped.push(entry(&item, Some(&why)));
                    continue 'outer;
                }
                if let Some(cut) = aside.take() {
                    // The set without the suspect failed too: the suspect is not the cause alone.
                    // It goes back and the set it was cut from is halved (REQ-12).
                    set = cut.before;
                    set.truncate(set.len().div_ceil(2));
                    continue;
                }
                // A join that does not compile names no failing test, so there is no suspect and
                // no probe to ask: the set is halved, and each half is compiled before its own
                // push (SPEC-20261214-land-gate-precompile REQ-4).
                if runs.last().is_some_and(|r| r["precompile"].is_object()) {
                    set.truncate(set.len().div_ceil(2));
                    continue;
                }
                let estimate = failed_logs
                    .as_deref()
                    .and_then(check::failed_tests_in)
                    .and_then(|failed| {
                        let heads: Vec<(String, Vec<String>)> = set
                            .iter()
                            .map(|i| {
                                Some((
                                    i.name.clone(),
                                    check::head_paths(project, &tip, &i.head).ok()?,
                                ))
                            })
                            .collect::<Option<_>>()?;
                        check::suspect_of(project, &last, &failed, &heads)
                    });
                if let Some(found) = estimate {
                    if let Some(item) = set.iter().find(|i| i.name == found.card).cloned() {
                        let before = set.clone();
                        set.retain(|i| i.name != found.card);
                        aside = Some(Cut {
                            item,
                            test: found.test,
                            file: found.file,
                            before,
                            failures: gate_red::head_failures(failure.as_deref()),
                        });
                        continue;
                    }
                }
                // REQ-4 to REQ-8: no one head owns the failing tests' files, so the failing tests
                // themselves name the head before the set is halved. The suspect above costs one
                // check, a probe per head more, so the suspect keeps its place where it names a
                // head (SPEC-20261206-batch-landing-reuse REQ-11 to REQ-13 stay as they were).
                if aside.is_none() {
                    // A log that names no failing test, or a failing test that belongs to no file,
                    // is no estimate and has nothing to ask a probe about: the set is halved as
                    // before (REQ-9).
                    let named = failure.as_deref().filter(|t| {
                        let failed = check::failed_tests(t);
                        let machine = check::machine_failures(t, &failed);
                        let heads: Vec<_> = failed
                            .into_iter()
                            .filter(|f| !machine.contains(f))
                            .collect();
                        check::every_test_has_a_file(project, &last, &heads)
                    });
                    if let Some(text) = named {
                        match triage::triage(
                            &mut checker,
                            project,
                            req.session,
                            &branch,
                            req.check_cmd,
                            &tip,
                            &set,
                            text,
                            runs.len(),
                        ) {
                            triage::Outcome::Environment { why, record } => {
                                if let Some(last_run) = runs.last_mut() {
                                    last_run["triage"] = record;
                                }
                                stopped = json!({"code": "check_environment", "why": why});
                                break 'outer;
                            }
                            triage::Outcome::Named { drops, record } => {
                                let join_failures = gate_red::head_failures(Some(text));
                                for (item, why) in drops {
                                    let tests =
                                        gate_red::probed(&record, &join_failures, &item.name);
                                    red_heads.record(&item, &tests, &why);
                                    pending.retain(|p| p.name != item.name);
                                    set.retain(|s| s.name != item.name);
                                    dropped.push(entry(&item, Some(&why)));
                                }
                                if let Some(last_run) = runs.last_mut() {
                                    last_run["triage"] = record;
                                }
                                if set.is_empty() {
                                    continue 'outer;
                                }
                                continue;
                            }
                            triage::Outcome::Everywhere { tests, record } => {
                                if let Some(last_run) = runs.last_mut() {
                                    last_run["triage"] = record;
                                }
                                stopped = json!({
                                    "code": "check_failed_everywhere",
                                    "why": "every head of the set fails the same tests on its own \
                                            join: the cause is the tip or the join, not a head, so \
                                            no head is dropped and nothing landed; fix the failing \
                                            tests, then run the batch again",
                                    "tests": triage::show(&tests),
                                });
                                break 'outer;
                            }
                            triage::Outcome::Fallback { record } => {
                                if let Some(last_run) = runs.last_mut() {
                                    last_run["triage"] = record;
                                }
                            }
                        }
                    }
                }
                set.truncate(set.len().div_ceil(2));
                continue;
            }
            // A tip that moved since the run has no say in this result: join and check again.
            if landed::tip_of(project, &branch).map_err(refused)? != tip {
                moved_tips += 1;
                if moved_tips >= MAX_TIP_MOVES {
                    stopped = json!({
                        "code": "tip_kept_moving",
                        "why": format!(
                            "the integration branch moved {moved_tips} times after a check \
                             passed, so no result could be used; nothing landed from those runs: \
                             run the batch again when the branch is quiet"
                        ),
                    });
                    break 'outer;
                }
                continue;
            }
            // Every head is judged before the first one lands: a head that the landing would
            // refuse is dropped now, while the branch is still where it was, and the rest is
            // joined and checked again. Otherwise the branch would stop at a join of the first
            // heads that no check ever ran on. The heads then land in order, each on the way to
            // the join that was checked.
            if let Some((item, why)) =
                refused_by_landing(project, home, req, &cands, &tip, scans_covered)
            {
                dropped.push(entry(&item, Some(&format!("land_refused: {why}"))));
                pending.retain(|p| p.name != item.name);
                continue 'outer;
            }
            receipts_used.append(&mut used_now);
            // The checks are done when every head still pending lands in this round: the
            // landings and what follows them run no check, so the slot goes back now. A head
            // left for a later check keeps the slot, which the next run inherits (REQ-3 of
            // SPEC-20261206-batch-landing-reuse); the landings in between are short.
            if pending
                .iter()
                .all(|p| cands.iter().any(|c| c.item.name == p.name))
            {
                checker.give_slot_back();
            }
            for cand in &cands {
                let answer = super::land_in_batch(
                    project,
                    home,
                    &cand.item.name,
                    &LandRequest {
                        session: req.session,
                        head: &cand.commit,
                        met: &[],
                        generation: None,
                        by: req.by,
                        keep_open: false,
                        audited: cand.joined.then_some(cand.item.head.as_str()),
                        check_cmd: None,
                        internal_join: false,
                        p0_rehearsal: false,
                    },
                    scans_covered,
                );
                match answer {
                    Ok(done) => {
                        let mut e = entry(&cand.item, None);
                        e["candidate"] = json!(cand.commit);
                        e["moved"] = done["moved"].clone();
                        e["closed"] = done["closed"].clone();
                        // A held head stays open: the batch says which verdicts hold it. A card
                        // with an open criterion that no `--met` names stays open too (C-833):
                        // the entry lists those criteria, as the landing's own answer does.
                        if let Some(held) = done.get("held") {
                            e["held"] = held.clone();
                        }
                        let open_left = done["open_criteria"]
                            .as_array()
                            .is_some_and(|left| !left.is_empty());
                        if done.get("held").is_some() || open_left {
                            e["open_criteria"] = done["open_criteria"].clone();
                        }
                        // What the Docs check would have refused under `enforce`.
                        if let Some(docs) = done.get("docs_would_refuse") {
                            e["docs_would_refuse"] = docs.clone();
                        }
                        landed_cards.push(e);
                        pending.retain(|p| p.name != cand.item.name);
                    }
                    Err(why) => {
                        stopped = json!({
                            "code": "land_refused", "card": cand.item.name, "why": why,
                        });
                        break 'outer;
                    }
                }
            }
            // The set without the suspect passed and landed: the suspect leaves this batch, with
            // the test and the file that named it (REQ-13). It is not checked alone; whoever
            // submits it again gets that check.
            if let Some(cut) = aside.take() {
                pending.retain(|p| p.name != cut.item.name);
                let why = format!(
                    "suspect_check_failed: the set failed on {} and passed without this head, \
                     which changed {}",
                    cut.test, cut.file
                );
                red_heads.record(&cut.item, &cut.failures, &why);
                dropped.push(entry(&cut.item, Some(&why)));
            }
            continue 'outer;
        }
    }
    for item in &pending {
        not_run.push(entry(
            item,
            Some("not run: the batch stopped before this head"),
        ));
    }
    let worktree_left = checker.finish();
    // REQ-5: what the batch reused from receipts and what it ran, and the landings left before
    // the next full set — read from the ledger of this moment, after the batch's own landings.
    let until_full = match landings_after_full_record(home, project) {
        None => 0,
        Some(n) => (full_set_every(project) as usize).saturating_sub(n),
    };
    let mut answer = json!({
        "action": "land-batch", "branch": branch,
        "landed": landed_cards, "dropped": dropped, "not_run": not_run,
        "runs": runs, "checks_run": runs.len(), "stopped": stopped,
        "receipts_used": receipts_used,
        "receipts_refused": receipts_refused,
        "reused": reused_total, "ran": ran_total,
        "landings_until_full": until_full,
        "writes": !landed_cards.is_empty(),
    });
    // A gate_red record that could not be written is named (REQ-4).
    red_heads.report(&mut answer);
    land_checks.report(&mut answer);
    // A gate branch that could not be deleted is named (SPEC-20261212-land-gate-ci REQ-8).
    if !gate_left.is_empty() {
        answer["left"] = json!(gate_left);
    }
    // A private worktree that could not be removed is named, so it is not lost (REQ-8).
    if let Some(folder) = worktree_left {
        answer["worktree_left"] = json!(folder);
    }
    // RC1 observes a record that names another branch than the profile and refuses nothing.
    if let Some(stale) = crate::card::guard::repoint::observation(project) {
        answer["guard_record_stale"] = stale;
    }
    super::warn_in_linked_worktree(&mut answer);
    Ok(answer)
}

/// The full-set period: `work_flow.full_set_every` of the profile, 5 without the key or without
/// the `work_flow` block (SPEC-20261210-land-delta REQ-6; the profile validation refuses 0). A
/// profile that cannot be read gives the default: the branch read refused such a project already.
fn full_set_every(project: &Path) -> u32 {
    crate::profile::read_profile(project)
        .ok()
        .and_then(|(p, _)| p.work_flow)
        .and_then(|w| w.full_set_every)
        .unwrap_or(5)
}

/// The `card.landed` events recorded after the ledger's newest `check.run` row that names a
/// full-set run (`pick: "full"`, SPEC-20261210-land-delta REQ-4), or `None` when no such row
/// exists. The batch runs the full join set when the count reaches the period or there is no row;
/// a delta run records no row, so the delta batches only let their landings count. A ledger that
/// cannot be read is no record: the full set runs. Read at the moment of the call, never cached.
fn landings_after_full_record(home: &Path, project: &Path) -> Option<usize> {
    let read = || -> std::result::Result<Option<usize>, String> {
        let id = crate::ledger::command::project_id_of(project).map_err(|e| e.to_string())?;
        let ledger = crate::ledger::open_read_only(home, &id).map_err(|e| e.to_string())?;
        let last: Option<i64> = ledger
            .conn()
            .query_row(
                "SELECT MAX(event_id) FROM event WHERE kind = ?1 \
                 AND json_extract(payload, '$.pick') = 'full'",
                [super::runner_row::KIND],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let Some(last) = last else {
            return Ok(None);
        };
        let count: i64 = ledger
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM event WHERE kind = 'card.landed' AND event_id > ?1",
                [last],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(Some(usize::try_from(count.max(0)).unwrap_or(0)))
    };
    read().ok().flatten()
}

/// Which receipt a head qualified on (SPEC-20261210-land-delta REQ-1).
enum ReceiptKind {
    /// The bare full-run PASS receipt of the lane (`ready_receipt::full_pass_receipt`): the
    /// head's own range ran the whole set on the commit before it.
    Bare,
    /// The card-set PASS receipt of the head (`receipt::card_set_receipt`, a `selection=card`
    /// line): the head's own range ran the part its card selection names.
    Card,
}

/// A qualified receipt of one moving head: its kind, the base its summary line names and the file.
struct Qualified {
    kind: ReceiptKind,
    base: String,
    file: PathBuf,
}

/// What the moving heads' qualified receipts cover and what is left to run on the join
/// (SPEC-20261210-land-delta REQ-1 to REQ-3).
struct Coverage {
    /// One entry per receipt that qualified, in landing order, for the answer's `receipts_used`.
    used: Vec<Value>,
    /// Receipts that read as receipts but that the ledger does not confirm, with the reason
    /// (SPEC-20261206-batch-runner-row REQ-3).
    refused: Vec<Value>,
    /// The union of the join targets the receipts' own ranges select, re-derived on the join tree.
    covered: BTreeSet<String>,
    /// The join targets a file that two or more moving heads changed forces back (REQ-2).
    forced: BTreeSet<String>,
    /// Whether every moving head holds a qualified receipt. One without one covers nothing
    /// (REQ-3): its own targets run.
    all_qualified: bool,
    /// Whether every qualified receipt is a bare full-run receipt: only such a stand-in covers
    /// the scans, as the whole-set skip of SPEC-20261206-batch-landing-reuse always did (REQ-9).
    all_bare: bool,
}

/// The receipts of the moving heads of `cands` that qualify, and the join targets they cover,
/// re-derived on the join tree `work` with the facts `join` of the join range
/// (SPEC-20261210-land-delta REQ-1): a bare receipt covers every join target that the range its
/// summary names selects over the full pick, a card receipt the part the card pick names there;
/// a head with no qualified receipt, a join included, covers nothing (REQ-3). The targets a file
/// two or more moving heads changed come back as forced (REQ-2): the join merges their changes,
/// so no receipt's run saw the tree that lands. Nothing runs; every read failure leaves the head
/// without its receipt. The refusals are read whatever the cadence decided, and the first ledger
/// refusal ends the receipt read: the heads after it stay unqualified, so their targets run.
fn cover(
    project: &Path,
    home: &Path,
    tip: &str,
    cands: &[Candidate],
    work: &Path,
    join: &crate::check_affected::Facts,
) -> Coverage {
    let mut parent = tip.to_string();
    let mut files_of: Vec<BTreeSet<String>> = Vec::new();
    let mut cov = Coverage {
        used: Vec::new(),
        refused: Vec::new(),
        covered: BTreeSet::new(),
        forced: BTreeSet::new(),
        all_qualified: true,
        all_bare: true,
    };
    let mut stop_receipts = false;
    for cand in cands {
        if !landed_moves(project, &cand.commit, tip) {
            continue;
        }
        // The head's own changed files, for the same-file rule (REQ-2). Every moving head counts,
        // a join included: its changes are in the join tree.
        files_of.push(head_files(project, &parent, &cand.commit));
        let qualified = if stop_receipts {
            (None, None)
        } else if cand.joined {
            // A join commit is made by this batch: no receipt can exist for it yet.
            (None, None)
        } else {
            receipt_of(project, home, cand, &parent)
        };
        match qualified {
            (None, refused) => {
                cov.all_qualified = false;
                cov.all_bare = false;
                if let Some(entry) = refused {
                    cov.refused.push(entry);
                    stop_receipts = true;
                }
                // REQ-3: the head's own targets run even when a qualified head's selection
                // also covers them: they join the forced set, a join included, so a head
                // with no qualified receipt never lands on another head's evidence alone.
                let range = format!("{}..{}", parent, cand.commit);
                if let Ok((_, sel)) = crate::check_affected::choice_for(
                    work,
                    &range,
                    crate::check_affected::Pick::Full,
                ) {
                    cov.forced.extend(sel.rust);
                }
            }
            (Some(q), refused) => {
                if let Some(entry) = refused {
                    cov.refused.push(entry);
                    stop_receipts = true;
                }
                if !matches!(q.kind, ReceiptKind::Bare) {
                    cov.all_bare = false;
                }
                // The join targets the receipt's own run covered, re-derived on the join tree
                // with the same function a run picks with (REQ-1). A card receipt counts only
                // when the choice on the join tree stays card: a range the choice would widen
                // is no evidence for the part it names.
                let pick = match q.kind {
                    ReceiptKind::Bare => crate::check_affected::Pick::Full,
                    ReceiptKind::Card => crate::check_affected::Pick::Card,
                };
                let range = format!("{}..{}", q.base, cand.commit);
                match crate::check_affected::choice_for(work, &range, pick) {
                    Ok((landed, sel)) if landed == pick => cov.covered.extend(sel.rust),
                    _ => {
                        cov.all_qualified = false;
                        cov.all_bare = false;
                    }
                }
                cov.used.push(json!({
                    "card": cand.item.name, "head": cand.commit, "base": q.base,
                    "receipt": q.file.to_string_lossy(),
                    "kind": match q.kind {
                        ReceiptKind::Bare => "full",
                        ReceiptKind::Card => "card",
                    },
                }));
            }
        }
        parent = cand.commit.clone();
    }
    // REQ-2: a file two or more moving heads changed marks every join target whose selection
    // names it as forced, receipts or not.
    let mut seen: BTreeSet<&String> = BTreeSet::new();
    let shared: Vec<&String> = files_of
        .iter()
        .flat_map(|files| files.iter())
        .filter(|f| !seen.insert(f))
        .collect();
    if !shared.is_empty() {
        let shared: Vec<String> = shared.into_iter().cloned().collect();
        // Extend, never assign: the forced set already carries the targets the unqualified
        // heads' REQ-3 extends collected, and the shared rule adds to it (C-974) — an
        // assignment would wipe them and re-open the gap C-956 closed.
        cov.forced
            .extend(crate::check_affected::targets_of(join, &shared));
    }
    cov
}

/// The files `base..head` changes, as the same-file rule reads them (REQ-2); a range that cannot
/// be read names no file.
fn head_files(project: &Path, base: &str, head: &str) -> BTreeSet<String> {
    landcore::changed_names(project, base, head)
        .map(|text| {
            text.split('\0')
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// The receipt of `cand` that qualifies (SPEC-20261210-land-delta REQ-1), read in landing order:
/// first the bare full-run PASS receipt of the lane, whose base must be `parent` (the commit
/// before it in the chain, the tip for the first) — today's qualification of
/// SPEC-20261206-batch-landing-reuse REQ-15; then the card-set PASS receipt of the head, a
/// `selection=card` line of today's selection rule ([`crate::check_affected::CARD_RULE_WORD`])
/// whose base is any ancestor of the head. Either way the line names no
/// `delta=` word and the ledger's runner row confirms it (SPEC-20261206-batch-runner-row REQ-1).
/// The second answer names a file that reads as a receipt but that the ledger does not confirm;
/// the head is unqualified either way.
fn receipt_of(
    project: &Path,
    home: &Path,
    cand: &Candidate,
    parent: &str,
) -> (Option<Qualified>, Option<Value>) {
    let head12 = short(&cand.commit);
    let entry = |why| json!({"card": cand.item.name, "head": cand.commit, "why": why});
    // The receipt's own line, when the file holds one that names no delta run.
    let line_of = |file: &Path| -> Option<String> {
        let text = std::fs::read_to_string(file).ok()?;
        let line = text.strip_suffix('\n').unwrap_or(text.as_str()).to_string();
        (!delta_line(&line)).then_some(line)
    };
    let confirmed = |line: &str| super::runner_row::confirms(project, home, head12, line);
    if let Ok((base, file)) = crate::card::ready_receipt::full_pass_receipt(project, &cand.commit) {
        if parent.starts_with(&base) {
            return match line_of(&file) {
                Some(line) => match confirmed(&line) {
                    Ok(()) => (
                        Some(Qualified {
                            kind: ReceiptKind::Bare,
                            base,
                            file,
                        }),
                        None,
                    ),
                    Err(why) => (None, Some(entry(why))),
                },
                None => (None, None),
            };
        }
    }
    let Ok((file, base)) = super::receipt::card_set_receipt(project, &cand.commit) else {
        return (None, None);
    };
    // A card receipt is a `selection=card` line: a bare line that is no chain receipt either way
    // is no card receipt. The line also names the selection rule it ran with: the cover is
    // re-derived with today's rule, so a line of an older rule, which ran fewer targets, would
    // credit targets nobody ran (SPEC-20261213-common-word-cap REQ-10).
    let Some(line) = line_of(&file) else {
        return (None, None);
    };
    let has = |word: &str| line.split(' ').any(|w| w == word);
    if !has("selection=card") || !has(crate::check_affected::CARD_RULE_WORD) {
        return (None, None);
    }
    match confirmed(&line) {
        Ok(()) => (
            Some(Qualified {
                kind: ReceiptKind::Card,
                base,
                file,
            }),
            None,
        ),
        Err(why) => (None, Some(entry(why))),
    }
}

/// A head left out of the set for the estimate run (SPEC-20261206-batch-landing-reuse REQ-11): the
/// failing test and the file that named it, and the set it was cut from, which is halved when the
/// set without it fails too.
struct Cut {
    item: Item,
    test: String,
    file: String,
    before: Vec<Item>,
    /// The head failures of the failed run the suspect was named from.
    failures: Vec<String>,
}

/// The first head of `cands` that the landing would refuse, with its reason, judged with the
/// landing's read-only checks on the chain of joins from `tip`; `None` when every head passes.
/// `scans_covered` is what the batch's own run says about the scans of the merge tree: before the
/// first check it is assumed, after the check it is read.
fn refused_by_landing(
    project: &Path,
    home: &Path,
    req: &BatchRequest<'_>,
    cands: &[Candidate],
    tip: &str,
    scans_covered: bool,
) -> Option<(Item, String)> {
    let mut parent = tip.to_string();
    for cand in cands {
        let one = LandRequest {
            session: req.session,
            head: &cand.commit,
            met: &[],
            generation: None,
            by: req.by,
            keep_open: false,
            audited: cand.joined.then_some(cand.item.head.as_str()),
            check_cmd: None,
            internal_join: false,
            p0_rehearsal: false,
        };
        match super::land_preflight(project, home, &cand.item.name, &one, &parent, scans_covered) {
            Ok(_) => {
                // A head the chain already holds moves nothing: the head after it is still judged
                // against the chain, never against the older commit of the held head
                // (SPEC-20261213-land-queue-tip-only REQ-6).
                if !holds(project, &cand.commit, &parent) {
                    parent = cand.commit.clone();
                }
            }
            Err(why) => return Some((cand.item.clone(), why)),
        }
    }
    None
}

/// Whether `chain` already holds `commit`: a commit that cannot be read is not held, so it keeps
/// its place in the chain and the landing judges it.
fn holds(project: &Path, commit: &str, chain: &str) -> bool {
    matches!(
        landed::contained(project, commit, chain),
        Ok(Containment::Inside)
    )
}

/// The end of the join chain from `tip`: the last candidate commit that the chain before it does
/// not hold. The check runs on its tree, so a head the tip already holds (its own older commit)
/// never ends the chain, whatever its place in the order (SPEC-20261213-land-queue-tip-only
/// REQ-6). `tip` itself when no candidate moves it.
fn chain_end(project: &Path, tip: &str, cands: &[Candidate]) -> String {
    let mut end = tip.to_string();
    for cand in cands {
        if !holds(project, &cand.commit, &end) {
            end = cand.commit.clone();
        }
    }
    end
}

/// Whether landing `commit` on `tip` changes the branch (it is not inside the tip).
fn landed_moves(project: &Path, commit: &str, tip: &str) -> bool {
    !matches!(
        landed::contained(project, commit, tip),
        Ok(Containment::Inside)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAST: &str = "da585ae4d507bec047ab5a6446bda6e367649282";

    /// SPEC-20261218-batch-slot-idle-release REQ-1: while the batch waits for the remote gate or
    /// its heads land, it holds no slot, and giving back twice or with no slot changes nothing.
    /// The gate and landing call sites are read in `run_gated` and `land_batch`; this test pins
    /// what they call.
    #[cfg(unix)]
    #[test]
    fn land_batch_gives_the_slot_back_while_it_runs_no_check() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("slots");
        let limits = crate::heavy_slot::Limits {
            min_free_gb: 0,
            ..crate::heavy_slot::DEFAULT_LIMITS
        };
        let mut sink = std::io::sink();
        let held = crate::heavy_slot::hold_ordered(
            &folder,
            2,
            "land-batch",
            &["land-batch".to_string()],
            limits,
            &mut sink,
            true,
        )
        .unwrap();
        let mut checker = Checker::new(dir.path(), None);
        checker.slot = Some(held);
        let held_now = |folder: &Path| {
            crate::heavy_slot::status(folder).unwrap()["heavy_runs"]
                .as_u64()
                .unwrap()
        };
        assert_eq!(held_now(&folder), 1, "the batch holds its slot");
        checker.give_slot_back();
        assert!(checker.slot.is_none());
        assert_eq!(held_now(&folder), 0, "the slot was not given back");
        checker.give_slot_back();
        assert_eq!(held_now(&folder), 0);
        // The slot is free for another caller at once.
        let again = crate::heavy_slot::hold_ordered(
            &folder,
            2,
            "next",
            &["next".to_string()],
            limits,
            &mut sink,
            true,
        );
        assert!(again.is_ok(), "the given-back slot could not be taken");
    }

    /// SPEC-20261125-check-affected-rerun AC-6: the wide check of a batch reads no earlier run.
    #[test]
    fn the_wide_check_of_a_batch_runs_full_and_reads_no_earlier_run() {
        let opts = wide_options();
        assert!(opts.full, "land-batch must not narrow its wide check");
        assert!(matches!(opts.pick, crate::check_affected::Pick::Full));
    }

    /// SPEC-20261124-card-select-batch-land REQ-24, SPEC-20261210-land-delta: the `Verify`
    /// section of `CLAUDE.md` and the flow reference say that the READY receipt is the card set,
    /// that the batch check in `card land-batch` runs only the delta the qualified card receipts
    /// do not cover, and that the full set runs every Nth landing by `work_flow.full_set_every`.
    /// The texts are compiled in, so the check reads no file at run time.
    #[test]
    fn the_verify_section_and_the_flow_reference_name_the_new_order() {
        let docs = [
            ("CLAUDE.md", include_str!("../../../CLAUDE.md")),
            (
                "next-flow.md",
                include_str!("../../../skills/moai/references/flows/next-flow.md"),
            ),
        ];
        for (file, text) in docs {
            for needle in [
                "check affected --card",
                "card land-batch",
                "work_flow.full_set_every",
            ] {
                assert!(text.contains(needle), "{file} does not say `{needle}`");
            }
        }
    }

    /// SPEC-20261211-land-workshop-boundary-world REQ-2, REQ-3: the guard sets a variable nobody
    /// named and takes it out when it goes; a variable the caller named keeps its value and stays
    /// after the guard. The names are the test's own, so no other test reads them.
    #[test]
    fn boundary_world_a_default_is_set_only_for_an_unnamed_variable_and_put_back() {
        const FREE: &str = "MOAI_TEST_ENV_DEFAULT_FREE_C1003";
        const NAMED: &str = "MOAI_TEST_ENV_DEFAULT_NAMED_C1003";
        std::env::remove_var(FREE);
        std::env::set_var(NAMED, "caller");
        {
            let _free = EnvDefault::unless_named(FREE, "given");
            let _named = EnvDefault::unless_named(NAMED, "given");
            assert_eq!(std::env::var(FREE).as_deref(), Ok("given"));
            assert_eq!(std::env::var(NAMED).as_deref(), Ok("caller"));
        }
        assert!(
            std::env::var_os(FREE).is_none(),
            "the guard left its variable set"
        );
        assert_eq!(std::env::var(NAMED).as_deref(), Ok("caller"));
        std::env::remove_var(NAMED);
    }

    /// SPEC-20261214-land-check-environment AC-3 (REQ-4, REQ-5): the guard takes out the
    /// variables that are set and puts them back when it goes, and one that was unset stays
    /// unset. The names are the test's own, so no other test reads them.
    #[test]
    fn land_check_env_the_guard_hides_and_puts_back() {
        // The constant names are long on purpose: the release scan reads every word-match of a
        // constant that holds a test-switch spelling, so a short name such as `SET` would match the
        // SQL `UPDATE ... SET` lines of this crate.
        const HIDDEN_SET_VAR: &str = "MOAI_TEST_ENV_HIDDEN_SET_C1097";
        const HIDDEN_UNSET_VAR: &str = "MOAI_TEST_ENV_HIDDEN_UNSET_C1097";
        std::env::set_var(HIDDEN_SET_VAR, "caller");
        std::env::remove_var(HIDDEN_UNSET_VAR);
        {
            let _hidden = EnvHidden::of(&[HIDDEN_SET_VAR, HIDDEN_UNSET_VAR]);
            assert!(
                std::env::var_os(HIDDEN_SET_VAR).is_none(),
                "the guard kept it"
            );
            assert!(std::env::var_os(HIDDEN_UNSET_VAR).is_none());
        }
        assert_eq!(std::env::var(HIDDEN_SET_VAR).as_deref(), Ok("caller"));
        assert!(std::env::var_os(HIDDEN_UNSET_VAR).is_none());
        std::env::remove_var(HIDDEN_SET_VAR);
    }

    /// REQ-1: the world folder is a folder of the primary checkout's `target/`, and the variable
    /// is the one the boundary suite reads.
    #[test]
    fn boundary_world_names_the_variable_the_boundary_suite_reads() {
        assert_eq!(BOUNDARY_WORLD_VAR, "MOAI_BOUNDARY_TEST_WORLD");
        let suite = include_str!("../../../tests/hook_bash_boundary_cli.rs");
        assert!(
            suite.contains(&format!("\"{BOUNDARY_WORLD_VAR}\"")),
            "the boundary suite no longer reads {BOUNDARY_WORLD_VAR}"
        );
    }

    const OTHER: &str = "0123456789abcdef0123456789abcdef01234567";

    /// The summary line of a finished run of `head`, made by the writer of `check affected` itself
    /// (`summary_line`), so the format the batch reads cannot drift from the format that is written.
    fn made(pick: crate::check_affected::Pick, head: &str, pass: bool) -> String {
        let results: Vec<(String, i32)> = ["diff_check", "fmt", "clippy", "test"]
            .iter()
            .map(|label| {
                (
                    label.to_string(),
                    i32::from(!pass && *label == "test") * 100,
                )
            })
            .collect();
        crate::check_affected::summary_line(&crate::check_affected::SummaryParts {
            base: "b0bffbbd48cc3aae17ac595f49ce10d6e3bfb011",
            head,
            targets: 150,
            scans: "listed:135",
            pick,
            threads: "5",
            results: &results,
            stopped_at: None,
            pass,
        })
    }

    #[test]
    fn a_full_pass_summary_of_the_join_covers_the_scans() {
        use crate::check_affected::Pick;
        let full = made(Pick::Full, LAST, true);
        assert!(!full.contains("selection="), "{full}");
        assert!(receipt_covers(&full, LAST), "{full}");
        assert!(receipt_covers(&format!("{full}\n"), LAST));
    }

    /// SPEC-20261213-common-word-cap AC-10 (REQ-10): the batch re-derives a card receipt's cover
    /// with today's selection rule, so a receipt whose line lacks `card_rule=4` (an older rule ran
    /// fewer targets) is no qualified receipt, though the ledger confirms it; with the word it is.
    #[test]
    fn a_card_receipt_without_the_rule_word_is_not_counted() {
        let (dir, range) = crate::check_affected::name_fixture::repo(
            crate::check_affected::name_fixture::NEW,
            &[(
                crate::project_state!("project.yaml"),
                "{\"schema_version\": 1, \"project_id\": \"demo\"}",
            )],
        );
        let (project, home) = (dir.path().join("p"), dir.path().join("home"));
        crate::ledger::register(&home, "demo").unwrap();
        let (base, head) = range.split_once("..").expect("a range");
        let results = vec![("test".to_string(), 0)];
        let written = crate::check_affected::summary_line(&crate::check_affected::SummaryParts {
            base,
            head,
            targets: 1,
            scans: "none",
            pick: crate::check_affected::Pick::Card,
            threads: "4",
            results: &results,
            stopped_at: None,
            pass: true,
        });
        let older = written.replace(" card_rule=4", "");
        let out = project
            .join("target")
            .join(format!("check-affected-{}", short(head)));
        std::fs::create_dir_all(&out).unwrap();
        let cand = Candidate {
            item: Item {
                name: "C-1".to_string(),
                head: head.to_string(),
                spec: None,
            },
            commit: head.to_string(),
            joined: false,
        };
        let counted = |line: &str| {
            std::fs::write(out.join("summary.txt"), format!("{line}\n")).unwrap();
            let row = super::super::runner_row::record(&project, &home, &out, line);
            assert_eq!(row["written"], json!(true), "{row}");
            let (qualified, refused) = receipt_of(&project, &home, &cand, base);
            assert!(refused.is_none(), "{line}: {refused:?}");
            qualified.map(|q| matches!(q.kind, ReceiptKind::Card))
        };
        assert_eq!(counted(&written), Some(true), "{written}");
        assert_eq!(counted(&older), None, "{older}");
    }

    /// SPEC-20270101-ci-scan-selection: the card set grew (linked tests, the test-switch scan), so
    /// a line the earlier rule wrote ran fewer targets than today's re-derivation credits: it is
    /// counted no more than a line with no rule word, though the ledger confirms it.
    #[test]
    fn a_card_receipt_of_the_earlier_rule_is_not_counted() {
        let (dir, range) = crate::check_affected::name_fixture::repo(
            crate::check_affected::name_fixture::NEW,
            &[(
                crate::project_state!("project.yaml"),
                "{\"schema_version\": 1, \"project_id\": \"demo\"}",
            )],
        );
        let (project, home) = (dir.path().join("p"), dir.path().join("home"));
        crate::ledger::register(&home, "demo").unwrap();
        let (base, head) = range.split_once("..").expect("a range");
        let results = vec![("test".to_string(), 0)];
        let written = crate::check_affected::summary_line(&crate::check_affected::SummaryParts {
            base,
            head,
            targets: 1,
            scans: "none",
            pick: crate::check_affected::Pick::Card,
            threads: "4",
            results: &results,
            stopped_at: None,
            pass: true,
        });
        let earlier = written.replace(crate::check_affected::CARD_RULE_WORD, "card_rule=2");
        assert_ne!(earlier, written, "the rule word has moved past 2");
        let out = project
            .join("target")
            .join(format!("check-affected-{}", short(head)));
        std::fs::create_dir_all(&out).unwrap();
        let cand = Candidate {
            item: Item {
                name: "C-1".to_string(),
                head: head.to_string(),
                spec: None,
            },
            commit: head.to_string(),
            joined: false,
        };
        std::fs::write(out.join("summary.txt"), format!("{earlier}\n")).unwrap();
        let row = super::super::runner_row::record(&project, &home, &out, &earlier);
        assert_eq!(row["written"], json!(true), "{row}");
        let (qualified, refused) = receipt_of(&project, &home, &cand, base);
        assert!(refused.is_none(), "{earlier}: {refused:?}");
        assert!(qualified.is_none(), "{earlier}");
    }

    /// SPEC-20261210-land-delta REQ-9: the summary of the batch's delta run names `delta=` and
    /// covers nothing — the scans of a landing come only from a full join run. The word is read
    /// as a failed step by the receipt readers too, so a delta line is no receipt of any kind.
    #[test]
    fn a_delta_summary_covers_nothing_and_is_no_receipt() {
        use crate::check_affected::Pick;
        let full = made(Pick::Full, LAST, true);
        let delta = crate::check_flaky::with_words(&full, &["delta=3".to_string()]);
        assert!(delta.contains(" delta=3 "), "{delta}");
        assert!(delta.ends_with("result=PASS"), "{delta}");
        assert!(!receipt_covers(&delta, LAST), "{delta}");
        // The card-set receipt reader refuses the line the same way: the delta word is no step
        // and no count the readers know.
        assert!(
            crate::card::ready_receipt::passed_run_base(&delta, LAST, true).is_err(),
            "{delta}"
        );
        assert!(delta_line(&delta), "{delta}");
        assert!(!delta_line(&full));
    }

    #[test]
    fn a_part_run_a_failure_another_head_or_a_planted_line_covers_nothing() {
        use crate::check_affected::Pick;
        for (why, text) in [
            ("a --card run", made(Pick::Card, LAST, true)),
            ("a --lane run", made(Pick::Lane, LAST, true)),
            ("a failure", made(Pick::Full, LAST, false)),
            ("another head", made(Pick::Full, OTHER, true)),
            (
                "two lines",
                format!("{}\n{}", made(Pick::Full, LAST, true), "x"),
            ),
            ("not a summary", "result=PASS".to_string()),
        ] {
            assert!(!receipt_covers(&text, LAST), "{why}");
        }
    }

    /// C-818 (C-812 REQ-16 guard): a reused result names the current head and ends in its
    /// reuse mark, so it is a READY receipt but never a cover of the landing's scans. The mark
    /// stays after the result word, and a wide reuse that also names its wait covers nothing.
    #[test]
    fn a_reused_result_covers_nothing_even_when_it_names_the_head() {
        use crate::check_affected::Pick;
        let full = made(Pick::Full, LAST, true);
        assert!(receipt_covers(&full, LAST), "{full}");
        for mark in [" reused_of=/t/out", " reused_of=/t/out reuse_wait=4"] {
            let reused = format!("{full}{mark}");
            assert!(
                reused.contains(&format!("head={}", short(LAST))),
                "{reused}"
            );
            assert!(!receipt_covers(&reused, LAST), "{reused}");
        }
    }

    /// Audit B1 of the follow-up: the in-process run of the batch returns its answer without
    /// writing `summary.txt` (the command line does), so the batch records the line itself, and
    /// what it reads back from the private worktree is the line the real writer made.
    #[test]
    fn the_summary_of_the_in_process_run_is_recorded_and_read_back_as_the_cover() {
        use crate::check_affected::Pick;
        let work = tempfile::tempdir().unwrap();
        let out = work
            .path()
            .join("target")
            .join(format!("check-affected-{}", short(LAST)));
        std::fs::create_dir_all(&out).unwrap();
        assert!(read_run_receipt(work.path(), LAST).is_none());
        let answer =
            |pick, pass| json!({"out": out.to_string_lossy(), "summary": made(pick, LAST, pass)});
        record_summary(&answer(Pick::Full, true));
        let read = read_run_receipt(work.path(), LAST).expect("the summary was recorded");
        assert!(receipt_covers(&read, LAST), "{read}");
        // A later part run or failure overwrites it and covers nothing.
        for (pick, pass) in [(Pick::Card, true), (Pick::Full, false)] {
            record_summary(&answer(pick, pass));
            let read = read_run_receipt(work.path(), LAST).unwrap();
            assert!(!receipt_covers(&read, LAST), "{read}");
        }
        // An answer with no `out` or no summary records nothing and does not fail.
        record_summary(&json!({"summary": "x"}));
        record_summary(&json!({"out": out.to_string_lossy()}));
    }

    /// The default check of the batch runs `check_affected::run_timed` in process and records its
    /// summary right after (a real run needs a Rust project and the whole test set, which no unit
    /// test starts), so the call is pinned in the text: the line after the run is the record.
    #[test]
    fn the_default_check_records_the_summary_of_its_run() {
        let source = include_str!("batch.rs");
        let lines: Vec<&str> = source.lines().collect();
        let run = lines
            .iter()
            .position(|l| l.contains("crate::check_affected::run_timed(&work, &range, &opts)"))
            .expect("the default check runs check affected in process");
        let after = lines[run + 1..run + 8].join("\n");
        assert!(
            after.contains("record_summary(&answer);"),
            "the summary of the run is not recorded:\n{after}"
        );
    }

    /// Audit B1 of the follow-up: the test seam for the check program is read only by a debug
    /// build. The line that reads `MOAI_TEST_LAND_BATCH_CHECK` stands under `cfg(debug_assertions)`
    /// and a release build takes `None` (the text is compiled in, so no file is read at run time).
    #[test]
    fn the_check_program_seam_is_read_by_debug_builds_only() {
        let source = include_str!("../../ops/card.rs");
        let reads: Vec<usize> = source
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("env(\"MOAI_TEST_LAND_BATCH_CHECK\")"))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(reads.len(), 1, "the seam is read at one place: {reads:?}");
        let lines: Vec<&str> = source.lines().collect();
        let before = lines[..reads[0]]
            .iter()
            .rev()
            .map(|l| l.trim())
            .find(|l| !l.is_empty() && !l.starts_with("//"));
        assert_eq!(before, Some("#[cfg(debug_assertions)]"));
        let after = lines[reads[0] + 1..]
            .iter()
            .map(|l| l.trim())
            .find(|l| !l.is_empty() && !l.starts_with("//"));
        assert_eq!(after, Some("#[cfg(not(debug_assertions))]"));
        assert!(
            lines[reads[0] + 2].contains("let check_cmd: Option<PathBuf> = None;"),
            "a release build takes no check program: {}",
            lines[reads[0] + 2]
        );
    }

    #[test]
    fn no_leader_entry_and_no_session_id_confirm_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path();
        let git = |args: &[&str]| {
            let mut cmd = std::process::Command::new(crate::program::resolve("git"));
            cmd.arg("-C").arg(project).args(args);
            crate::identity::scrub_git_env(&mut cmd);
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "git {args:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        let me = "dddddddd-0000-4000-8000-00000000000d";
        // No entry, no session id: refused.
        assert!(confirm_leader(project, Some(me), 100).is_err());
        assert!(confirm_leader(project, None, 100).is_err());
    }

    /// SPEC-20261203-release-leader-name AC-1: the gate accepts the session of a live entry in
    /// mode `leader` whatever that entry's name is (D-1: mode, lease and session decide, never
    /// the name) — the launcher's `leader-moai-adk` first, then the literal `leader`.
    #[test]
    fn the_leader_gate_accepts_a_live_leader_mode_entry_whatever_its_name() {
        let now = 500;
        // The named-differently entry runs first: a lookup that asks for the name `leader`
        // finds nothing here, so this premise fails before the fix.
        let named = registry(&[(
            "leader-moai-adk.json",
            entry_text("leader-moai-adk", "leader", ME, 1_000),
        )]);
        assert!(
            confirm_leader(named.path(), Some(ME), now).is_ok(),
            "a live leader-mode entry named leader-moai-adk confirms its own session"
        );
        let literal = registry(&[("leader.json", entry_text("leader", "leader", ME, 1_000))]);
        assert!(
            confirm_leader(literal.path(), Some(ME), now).is_ok(),
            "a live leader-mode entry named leader confirms its own session"
        );
    }

    /// A throwaway repository with a lane registry that holds `entries` (file name and JSON text).
    fn registry(entries: &[(&str, String)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let mut cmd = std::process::Command::new(crate::program::resolve("git"));
        cmd.arg("-C")
            .arg(dir.path())
            .args(["init", "-q", "-b", "main"]);
        crate::identity::scrub_git_env(&mut cmd);
        assert!(cmd.output().unwrap().status.success());
        let sessions = crate::clone_root::path(&dir.path().join(".git")).join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        for (file, text) in entries {
            std::fs::write(sessions.join(file), text).unwrap();
        }
        dir
    }

    /// The text of a lane registry entry of the session `session` with the lease `lease`.
    fn entry_text(name: &str, mode: &str, session: &str, lease: i64) -> String {
        json!({
            "schema_version": 1, "name": name, "instance": "1".repeat(32),
            "lease_until": lease, "registered_at": 0, "mode": mode, "session": session,
        })
        .to_string()
    }

    const ME: &str = "dddddddd-0000-4000-8000-00000000000d";
    const LANE: &str = "aaaaaaaa-0000-4000-8000-00000000000a";

    /// The four causes of the gate, as the text of a refusal of the command `what` (`prefix` is
    /// what the command's refusals start with, `words` what the leader alone may do).
    fn four_causes(prefix: &str, words: &str, call: impl Fn(&Path, Option<&str>) -> Result<()>) {
        let tail = "; nothing was changed";
        let live = entry_text("leader", "leader", ME, 1_000);
        let ok = registry(&[("leader.json", live.clone())]);
        assert!(call(ok.path(), Some(ME)).is_ok(), "the live leader passes");
        assert_eq!(
            call(ok.path(), None).unwrap_err(),
            format!(
                "{prefix}this call has no session id, and only the registered leader session \
                 {words}{tail}"
            )
        );
        assert_eq!(
            call(ok.path(), Some(LANE)).unwrap_err(),
            format!("{prefix}this session is not the session of the registered leader entry{tail}")
        );
        // No entry: the command to type names the project's own leader name, because
        // `session-register` refuses a call with no name and a placeholder would not run as
        // printed (SPEC-20261208-leader-lease-renew-same-session REQ-3).
        let none_live = |dir: &Path| {
            format!(
                "no live leader entry in mode `leader` for this session is registered: \
                 the leader window registers itself with \
                 `moai session-register . --name leader-{} --mode leader` (`/moai leader`)",
                crate::session::project_names(dir).current
            )
        };
        let nobody = registry(&[]);
        assert_eq!(
            call(nobody.path(), Some(ME)).unwrap_err(),
            format!("{prefix}{}{tail}", none_live(nobody.path()))
        );
        // The entry of this session whose lease ended: the refusal says `expired`, when the lease
        // ended and the command that renews it with the entry's own name.
        let ended = registry(&[("leader.json", entry_text("leader", "leader", ME, 100))]);
        assert_eq!(
            call(ended.path(), Some(ME)).unwrap_err(),
            format!(
                "{prefix}no live leader entry in mode `leader` for this session is registered: \
                 its entry `leader` expired at 1970-01-01T00:01:40Z; the leader window renews it \
                 with `moai session-register . --name leader --mode leader` (`/moai leader`){tail}"
            )
        );
        // An ended entry of another session is no entry of this one: the sentence of no entry.
        let other_ended = registry(&[("leader.json", entry_text("leader", "leader", LANE, 100))]);
        assert_eq!(
            call(other_ended.path(), Some(ME)).unwrap_err(),
            format!("{prefix}{}{tail}", none_live(other_ended.path()))
        );
        let lane_mode = registry(&[("leader.json", entry_text("leader", "agent", ME, 1_000))]);
        assert_eq!(
            call(lane_mode.path(), Some(ME)).unwrap_err(),
            format!("{prefix}{}{tail}", none_live(lane_mode.path()))
        );
        // A registry that is a file, not a folder, cannot be read: a refusal, never a pass.
        let broken = registry(&[]);
        let sessions = crate::clone_root::path(&broken.path().join(".git")).join("sessions");
        std::fs::remove_dir(&sessions).unwrap();
        std::fs::write(&sessions, "x").unwrap();
        let text = call(broken.path(), Some(ME)).unwrap_err();
        let (head, rest) = (
            format!("{prefix}the lane registry cannot be read ("),
            format!("){tail}"),
        );
        assert!(
            text.starts_with(&head) && text.ends_with(&rest),
            "unreadable registry: {text}"
        );
    }

    /// The words of `card land-batch` stay as they were, through the wrapper and through the new
    /// function (SPEC-20261125-land-sync-merge REQ-1: the batch wording is unchanged).
    #[test]
    fn the_four_refusals_of_the_batch_keep_their_words() {
        let prefix = "card land-batch refused: ";
        four_causes(prefix, "lands a batch", |p, s| confirm_leader(p, s, 500));
        four_causes(prefix, "lands a batch", |p, s| {
            leader_reason(p, s, 500, "land-batch")
        });
    }

    /// The same four causes name `card land-sync` and what only the leader does there; the text
    /// never says `land-batch`.
    #[test]
    fn the_four_refusals_of_the_sync_name_the_sync_command() {
        let prefix = "card land-sync refused: ";
        four_causes(prefix, "syncs a branch", |p, s| {
            leader_reason(p, s, 500, "land-sync")
        });
        let dir = registry(&[]);
        let text = leader_reason(dir.path(), None, 500, "land-sync").unwrap_err();
        assert!(!text.contains("land-batch"), "{text}");
    }

    /// SPEC-20261210-land-join-private-worktree REQ-4: the copy of the cross-device fallback
    /// takes the whole folder tree, and a run that left the workshop's folder empty-handed leaves
    /// nothing behind.
    #[test]
    fn the_log_folder_copy_takes_folders_files_and_links() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("check-affected-x");
        std::fs::create_dir_all(from.join("nested/deeper")).unwrap();
        std::fs::write(from.join("06-test.log"), "the log\n").unwrap();
        std::fs::write(
            from.join("nested/deeper/summary.txt"),
            "check-affected ...\n",
        )
        .unwrap();
        let to = dir.path().join("kept-failed");
        copy_tree(&from, &to).unwrap();
        assert_eq!(
            std::fs::read_to_string(to.join("06-test.log")).unwrap(),
            "the log\n"
        );
        assert_eq!(
            std::fs::read_to_string(to.join("nested/deeper/summary.txt")).unwrap(),
            "check-affected ...\n"
        );
        // A copy into an occupied name fails rather than mixing the two folders.
        assert!(copy_tree(&from, &to.join("06-test.log")).is_err());
        // A source that is not a folder fails; the note would name it.
        assert!(copy_tree(&to.join("06-test.log"), &dir.path().join("nope")).is_err());
    }

    /// SPEC-20261210-land-join-private-worktree REQ-4: the cross-device test names exactly the
    /// two errnos of a rename across devices, and no other error.
    #[test]
    fn the_cross_device_test_names_the_two_rename_errnos_only() {
        for code in [18, 17] {
            let e = std::io::Error::from_raw_os_error(code);
            assert!(cross_device(&e), "errno {code} is a cross-device rename");
        }
        for code in [13, 2, 20, 21] {
            let e = std::io::Error::from_raw_os_error(code);
            assert!(!cross_device(&e), "errno {code} is not");
        }
        assert!(!cross_device(&std::io::Error::other("not an errno")));
    }
}
