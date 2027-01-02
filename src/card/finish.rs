//! `moai card finish` (SPEC-20261121-card-finish): a leader closes a `ready`, `active` or
//! `review` card in one transaction, with no reservation of its own to take and no pull request
//! to wait for. What each kind of card closes on:
//!
//! - a card that changes the repository (every kind but `research` and `audit`) closes on a
//!   landing: `--head <sha>` (or the newest head `card landed` recorded, or a merged pull request
//!   link) that git proves is an ancestor of the profile's integration branch tip, and, when the
//!   card names a SPEC, that SPEC passes `spec_link::judge`, the check `card done` makes, read
//!   from the tip git proved the landing against (not from the working tree); a call that closes
//!   the card on such a head also needs an independent PASS of that exact head, the verdict
//!   check of `card land` read in every mode (SPEC-20261125-integration-guard-install);
//! - a `research` or `audit` card closes on exactly one of `--evidence-report PATH` (a regular
//!   file under the reports folder of the user level home or under the project folder) or
//!   `--evidence-note REF` (a report or decision note of the card), and refuses `--head`.
//!
//! A repository-changing card that ended with no commit of its own has no landing to close on
//! (an empty range carries no `Moai-Session` trailer, so a landing close refuses): with no
//! `--head` and exactly one evidence option, the note, it closes on `--evidence-note` when the
//! card carries no landing evidence of its own and the ledger holds a pass verdict of it
//! whose audited range had no commits (the verdict's head equals its base) and whose audited
//! head git proves inside the integration branch, that no reviewer superseded with a FAIL and
//! that is not the calling session's own, and the SPEC it names passes the `card done` judge.
//! Without these the landing refusal stands; a card with a recorded landing closes on that
//! landing (`--head`).
//!
//! Every open criterion needs one `--met N=REF` to close the card. A card that changes the
//! repository whose open criterion has no met option still has its proven landing recorded (once)
//! and the answer says `closed: false` and which criteria are open; a research or audit card
//! refuses instead. `--generation N` is checked against the card's newest reservation. All checks
//! come before the first write (the git proof and the files here, the criteria, the generation,
//! the reservation, the notes and the verdict holds in [`workflow::finish_with_ancestry`]), so a
//! refusal leaves every ledger table as it was.
//!
//! A call that would close a card whose criteria a verdict still holds is refused with
//! `finish_held` (SPEC-20261213-finish-verdict-holds); [`hold_ancestry`] tells the ledger which
//! later heads contain a held one.
//!
//! `--withdraw N=REASON` entries (SPEC-20261216-finish-withdraw-criteria), run through
//! [`finish_with_withdrawals`], are the leader's close of a proven-landed card: the named open
//! criteria are marked `withdrawn` with their reasons in the same close, out of the close's
//! tally, so the card closes when every other open criterion is met. Only `--by leader` is
//! accepted, and every reason names, by number, a `USER-DECISION` note of the card. When a
//! verdict holds a withdrawn criterion, the hold is released only if a named note has a
//! `withdraw-criteria:` line listing it (SPEC-20261226-landed-card-close).
//!
//! `--release-hold N=NOTE` (SPEC-20261218-verdict-hold-release), run through
//! [`finish_releasing`], is the leader's release of a standing verdict hold on criterion N in the
//! call that closes the card: `--by leader`, a `USER-DECISION` note of the card that names N, and
//! either N `met` with its evidence or the holding reviewers proven ended with another reviewer's
//! PASS of an equal or containing head that git shows. One `card.hold_released` event per
//! released PASS is written with the finish event.
//!
//! `--by leader` is accepted only from the session of the registry's live leader entry
//! (SPEC-20261217-session-registry-cleanup REQ-1 to REQ-3, D-1): the word alone proves nothing,
//! the refusal names the holder of the live entry, and with no live leader entry it is the
//! refusal the other leader-gated commands give today. Every gate refusal comes before any
//! write.

use super::command::open_for_write;
use super::input::{self, CardRef};
use super::land::check;
use super::landed::{self, Containment};
use super::spec_link;
use crate::ledger::partial;
use crate::ledger::reservation::Reservation;
use crate::ledger::workflow::{self, FinishEvidence, WorkflowError, LEADER_BY, MAX_AUTHOR_CHARS};
use crate::ledger::LedgerError;
use crate::spec_doc;
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The longest report path, in characters (the limit of every one-line value of a card).
pub const MAX_REPORT_PATH_CHARS: usize = workflow::MAX_LINE_CHARS;

/// What `card finish` was given.
pub struct FinishRequest<'a> {
    /// This session's id, when it has one: its own reservation passes the gate.
    pub session: Option<&'a str>,
    /// `--head`: the landed head (40 lowercase hex).
    pub head: Option<&'a str>,
    /// Each `--met N=REF`.
    pub met: &'a [String],
    /// `--evidence-report`: a report file.
    pub evidence_report: Option<&'a str>,
    /// `--evidence-note`: the `ref` of a note of the card.
    pub evidence_note: Option<&'a str>,
    /// `--generation`: the generation of the card's newest reservation the caller expects.
    pub generation: Option<i64>,
    /// `--by`: who finishes the card.
    pub by: &'a str,
}

/// The evidence the card layer has proven, owned.
enum Proven {
    Landing { head: String, tip: String },
    MergedPr,
    Report { path: String },
    Note { reference: String },
}

impl Proven {
    fn evidence(&self) -> FinishEvidence<'_> {
        match self {
            Proven::Landing { head, tip } => FinishEvidence::Landing { head, tip },
            Proven::MergedPr => FinishEvidence::MergedPr,
            Proven::Report { path } => FinishEvidence::Report { path },
            Proven::Note { reference } => FinishEvidence::Note { reference },
        }
    }
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card finish refused: {why}")
}

/// A refusal that comes before any write.
fn unchanged(why: impl std::fmt::Display) -> String {
    refused(format!("{why}; nothing was changed"))
}

/// Whether this call would close the card: every open criterion is named by a `--met` option or
/// a `--withdraw` entry (the rule of [`workflow::finish`]; a call that leaves one open only
/// records the landing).
fn closes_card(
    conn: &rusqlite::Connection,
    card_id: i64,
    met: &[(i64, String)],
    withdraw: &[i64],
) -> Result<bool> {
    let sql_err = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare("SELECT seq FROM card_ac WHERE card_id = ?1 AND status = 'open'")
        .map_err(sql_err)?;
    let open: Vec<i64> = stmt
        .query_map([card_id], |r| r.get(0))
        .map_err(sql_err)?
        .collect::<std::result::Result<_, _>>()
        .map_err(sql_err)?;
    Ok(open
        .iter()
        .all(|seq| met.iter().any(|(named, _)| named == seq) || withdraw.contains(seq)))
}

/// The card's number; a host number (`#12`) needs a lookup, so finish refuses it.
fn card_id(reference: &str) -> Result<i64> {
    match input::parse_ref(reference).map_err(refused)? {
        CardRef::Id(n) => Ok(n),
        CardRef::SourceNumber(_) => Err(refused(
            "name the card by its C-number (`card show #N` finds it)",
        )),
    }
}

/// `--by`: one line of 1 to [`MAX_AUTHOR_CHARS`] characters that is not only blanks.
fn check_by(by: &str) -> Result<()> {
    if by.trim().is_empty()
        || by.chars().count() > MAX_AUTHOR_CHARS
        || by.chars().any(char::is_control)
    {
        return Err(refused(format!(
            "--by is required and must be one line of 1 to {MAX_AUTHOR_CHARS} characters"
        )));
    }
    Ok(())
}

/// The leader proof of `card finish --by leader` (SPEC-20261217-session-registry-cleanup
/// REQ-1 to REQ-3, D-1): the registry holds a live entry in mode `leader` and its session is
/// the caller's — the proof `card land-batch` asks for, since the word alone proves nothing.
/// The refusal names the holder of the entry it found (REQ-2); with no live leader entry it is
/// the refusal the other leader-gated commands give today, the register command printed as it
/// runs (REQ-3). Reads only; the caller refuses before any write (REQ-13).
fn confirm_leader_session(project: &Path, session: Option<&str>, now: i64) -> Result<()> {
    let Some(me) = session else {
        return Err(unchanged(
            "this call has no session id, and only the registered leader session closes a card",
        ));
    };
    let entries = crate::lane_registry::session_entries(project)
        .map_err(|why| unchanged(format!("the lane registry cannot be read ({why})")))?;
    let live: Vec<_> = entries
        .iter()
        .filter(|e| e.mode.as_deref() == Some("leader") && e.lease_until > now)
        .collect();
    // Fail closed on a state the registry refuses to write but a hand or a race could leave
    // behind: every live leader entry of another session refuses the call, whichever entry the
    // file order names first (the security review of this SPEC, 2026-12-17).
    if let Some(other) = live.iter().find(|e| e.session.as_deref() != Some(me)) {
        return Err(unchanged(format!(
            "this session is not the session of the registered leader entry: the entry `{name}` \
             is held by session `{holder}`",
            name = other.name,
            holder = other.session.as_deref().unwrap_or("(no session id)"),
        )));
    }
    if live.is_empty() {
        let ended = entries
            .iter()
            .filter(|e| e.mode.as_deref() == Some("leader") && e.session.as_deref() == Some(me))
            .max_by_key(|e| e.lease_until);
        let said = "no live leader entry in mode `leader` for this session is registered:";
        return Err(unchanged(match ended {
            Some(entry) => format!(
                "{said} its entry `{name}` expired at {at}; the leader window renews it with \
                 `moai session-register . --name {name} --mode leader` (`/moai leader`)",
                name = entry.name,
                at = crate::baseline::utc_from_epoch(entry.lease_until),
            ),
            None => format!(
                "{said} the leader window registers itself with `moai session-register . \
                 --name leader-{} --mode leader` (`/moai leader`)",
                crate::session::project_names(project).current
            ),
        }));
    }
    Ok(())
}

/// Each `--met N=REF` as (criterion number, reference); the error is the bare reason, so each
/// command puts its own refusal prefix on it. The reference is cut at the first `=`, so it may
/// hold another; its length and line rules are the ledger's, its secret screen is the one every
/// card text passes.
pub(super) fn parse_met(entries: &[String]) -> Result<Vec<(i64, String)>> {
    let mut met = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some((number, reference)) = entry.split_once('=') else {
            return Err(
                "--met takes N=REF: a criterion number, an equals sign and the evidence"
                    .to_string(),
            );
        };
        let seq = number
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|n| *n >= 1)
            .ok_or_else(|| "--met names a criterion by a number of 1 or more".to_string())?;
        let at = input::secret_positions(reference);
        if !at.is_empty() {
            return Err(format!(
                "the --met reference of criterion {seq} has {}",
                input::secret_refusal(&at)
            ));
        }
        met.push((seq, reference.to_string()));
    }
    Ok(met)
}

/// Each `--withdraw N=REASON` as (criterion number, reason), the sibling of [`parse_met`] the
/// CLI's `--withdraw` values go through before [`finish_with_withdrawals`]: the same split at
/// the first `=` (the reason may hold another), the same criterion number rule and the same
/// secret screen on the reason. The error is the bare reason, so the caller puts its own
/// refusal prefix on it.
pub fn parse_withdraw(entries: &[String]) -> Result<Vec<(i64, String)>> {
    let mut withdraw = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some((number, reason)) = entry.split_once('=') else {
            return Err(
                "--withdraw takes N=REASON: a criterion number, an equals sign and the reason"
                    .to_string(),
            );
        };
        let seq = number
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|n| *n >= 1)
            .ok_or_else(|| "--withdraw names a criterion by a number of 1 or more".to_string())?;
        let at = input::secret_positions(reason);
        if !at.is_empty() {
            return Err(format!(
                "the --withdraw reason of criterion {seq} has {}",
                input::secret_refusal(&at)
            ));
        }
        withdraw.push((seq, reason.to_string()));
    }
    Ok(withdraw)
}

/// What a refusal of a repository-changing card tells the person who has no landing to give: the
/// route that already closes a card that ended with no commit of its own (`finish` reads it
/// through `pass_verdict_reviewer`). It names the route and changes no rule.
const NO_COMMIT_ROUTE: &str =
    "; a card with no commit of its own closes on --evidence-note once a \
     session other than its authors has recorded a pass verdict whose head equals its base inside \
     the integration branch (`card verdict --head <tip> --base <tip> --verdict pass`)";

/// The evidence of a card that changes the repository: a landing that git proves, or, off an
/// NeXT-Flow profile, the merged pull request link the card already has. An explicit `--head` comes
/// first, then a merged link, then the newest head `card landed` recorded. On a NeXT-Flow profile
/// the link alone is no evidence, the same as for `card done`: a landing git proves is needed.
fn landing_evidence(
    project: &Path,
    conn: &rusqlite::Connection,
    card_id: i64,
    head: Option<&str>,
) -> Result<Proven> {
    let sql_err = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let head = match head {
        Some(head) => head.to_string(),
        None => {
            let mflow = landed::integration_branch(project).is_ok();
            let linked: i64 = conn
                .query_row(
                    "SELECT count(*) FROM card_link WHERE from_card = ?1 AND kind = 'pr' \
                     AND state = 'active' AND pr_state = 'merged'",
                    [card_id],
                    |r| r.get(0),
                )
                .map_err(sql_err)?;
            if linked > 0 && !mflow {
                return Ok(Proven::MergedPr);
            }
            let recorded: Option<String> = conn
                .query_row(
                    "SELECT json_extract(payload, '$.head') FROM event \
                     WHERE card_id = ?1 AND kind = 'card.landed' \
                       AND json_type(payload, '$.head') = 'text' \
                     ORDER BY event_id DESC LIMIT 1",
                    [card_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(sql_err)?;
            recorded.ok_or_else(|| {
                if mflow {
                    unchanged(format!(
                        "no landing is recorded for the card (`card landed` after the merge, or \
                         give the landed commit as --head <sha>); a merged pull request link alone \
                         does not close a card on a NeXT-Flow profile{NO_COMMIT_ROUTE}"
                    ))
                } else {
                    unchanged(format!(
                        "no landing is recorded for the card: give the landed commit as --head \
                         <sha>, or link its merged pull request{NO_COMMIT_ROUTE}"
                    ))
                }
            })?
        }
    };
    if !crate::gate::is_full_sha(&head) {
        return Err(refused("the head must be 40 lowercase hex"));
    }
    let branch = landed::integration_branch(project).map_err(|why| {
        unchanged(format!(
            "a landing is proven against the integration branch, and the profile gives none ({why})"
        ))
    })?;
    let tip = landed::tip_of(project, &branch).map_err(unchanged)?;
    match landed::contained(project, &head, &tip).map_err(unchanged)? {
        Containment::Inside => Ok(Proven::Landing { head, tip }),
        Containment::Outside => Err(unchanged(format!(
            "the head {head} is not contained in the integration branch {branch}"
        ))),
        Containment::NotACommit => Err(unchanged(format!(
            "the head {head} is not a commit of this repository"
        ))),
    }
}

/// Every run of ASCII digits in `text`, as a number (a run too long for a `note_id` names none).
fn digit_runs(text: &str) -> Vec<i64> {
    let mut runs = Vec::new();
    let mut run = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            run.push(c);
        } else if !run.is_empty() {
            if let Ok(n) = run.parse::<i64>() {
                runs.push(n);
            }
            run.clear();
        }
    }
    runs
}

/// The `note_id` of every note of the card whose body starts with `USER-DECISION `, the
/// detection `card triage` makes.
fn user_decision_notes(conn: &rusqlite::Connection, card_id: i64) -> Result<Vec<i64>> {
    let sql_err = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare(
            "SELECT note_id FROM card_note \
             WHERE card_id = ?1 AND body LIKE 'USER-DECISION %' ORDER BY note_id",
        )
        .map_err(sql_err)?;
    let notes = stmt
        .query_map([card_id], |r| r.get(0))
        .map_err(sql_err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(sql_err)?;
    Ok(notes)
}

/// REQ-2: the reason of each `--withdraw` entry names, by number, a `USER-DECISION` note of the
/// card: at least one run of ASCII digits in the reason is such a note's `note_id`. Refuses
/// before any write.
fn check_user_decision_notes(
    conn: &rusqlite::Connection,
    card_id: i64,
    withdraw: &[(i64, String)],
) -> Result<()> {
    let notes = user_decision_notes(conn, card_id)?;
    for (seq, reason) in withdraw {
        if !digit_runs(reason).into_iter().any(|n| notes.contains(&n)) {
            return Err(unchanged(format!(
                "the reason of criterion {seq} names no USER-DECISION note of C-{card_id}; take \
                 the number of one of the card's notes whose body starts with USER-DECISION"
            )));
        }
    }
    Ok(())
}

/// The line a leader writes in a `USER-DECISION` note to name the criteria whose verdict holds a
/// `--withdraw` may release (SPEC-20261226-landed-card-close D-1): `withdraw-criteria: 8, 9`.
const WITHDRAW_MARKER: &str = "withdraw-criteria:";

/// Whether a note body has a marker line, whatever follows the marker. `card note` asks, so that
/// only the leader writes one (REQ-6).
pub(super) fn has_withdraw_marker(body: &str) -> bool {
    body.lines()
        .any(|line| line.trim_start().starts_with(WITHDRAW_MARKER))
}

/// The criterion numbers the marker lines of `body` list. A line that holds anything but
/// comma-separated numbers after the marker lists none.
fn marked_criteria(body: &str) -> Vec<i64> {
    body.lines()
        .filter_map(|line| line.trim().strip_prefix(WITHDRAW_MARKER))
        .filter_map(|rest| {
            rest.split(',')
                .map(|n| n.trim().parse::<i64>().ok().filter(|n| *n >= 1))
                .collect::<Option<Vec<_>>>()
        })
        .flatten()
        .collect()
}

/// The holds a `--withdraw` call may release (REQ-3 of SPEC-20261226-landed-card-close): the
/// entries for which a `USER-DECISION` note of the card that the reason names has a marker line
/// listing the criterion. A criterion no such note lists keeps its holds.
fn marked_releases(
    conn: &rusqlite::Connection,
    card_id: i64,
    withdraw: &[(i64, String)],
) -> Result<Vec<workflow::HoldRelease>> {
    let notes = user_decision_notes(conn, card_id)?;
    let mut releases = Vec::new();
    for (seq, reason) in withdraw {
        for note in digit_runs(reason).into_iter().filter(|n| notes.contains(n)) {
            // Only a note the ledger records as passed by the leader's gate of `card note`
            // releases (REQ-8): one written before that record, by another command or brought
            // in by `card import` releases nothing.
            let body: Option<String> = conn
                .query_row(
                    "SELECT body FROM card_note \
                     WHERE card_id = ?1 AND note_id = ?2 AND origin = 'local' \
                     AND EXISTS (SELECT 1 FROM event e WHERE e.card_id = ?1 \
                                 AND e.kind = 'card.note' \
                                 AND json_extract(e.payload, '$.note_id') = ?2 \
                                 AND json_extract(e.payload, '$.leader_checked') = 1)",
                    rusqlite::params![card_id, note],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| LedgerError::from(e).to_string())?;
            if body.is_some_and(|body| marked_criteria(&body).contains(seq)) {
                releases.push(workflow::HoldRelease {
                    seq: *seq,
                    note: Some(note),
                    ended: Vec::new(),
                    basis: workflow::ReleaseBasis::Withdrawn,
                });
                break;
            }
        }
    }
    Ok(releases)
}

/// What the `withdraw` entries of a close rest on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Withdrawal {
    /// `card finish --withdraw`: each reason names a `USER-DECISION` note of the card.
    Decision,
    /// `card split`: the criteria move to a new card (SPEC-20261226-landed-card-close REQ-1).
    /// With `check_only` every gate of the close runs and nothing is written, so the split adds
    /// no card for a close that would be refused (REQ-2).
    Moved { check_only: bool },
}

/// Each `--release-hold N=NOTE` as (criterion number, note number), the sibling of
/// [`parse_withdraw`] (SPEC-20261218-verdict-hold-release): the note is the `note_id` of a
/// `USER-DECISION` note of the card. The error is the bare reason.
pub fn parse_release_hold(entries: &[String]) -> Result<Vec<(i64, i64)>> {
    let mut releases = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some((number, note)) = entry.split_once('=') else {
            return Err(
                "--release-hold takes N=NOTE: a criterion number, an equals sign and the number \
                 of a USER-DECISION note of the card"
                    .to_string(),
            );
        };
        let positive = |text: &str| text.trim().parse::<i64>().ok().filter(|n| *n >= 1);
        let seq = positive(number).ok_or_else(|| {
            "--release-hold names a criterion by a number of 1 or more".to_string()
        })?;
        let note = positive(note).ok_or_else(|| {
            format!("the --release-hold note of criterion {seq} is a note number of 1 or more")
        })?;
        releases.push((seq, note));
    }
    Ok(releases)
}

/// REQ-3 of SPEC-20261218-verdict-hold-release: each release names a `USER-DECISION` note of the
/// card, by its `note_id`, whose body names the criterion by number (a run of digits that is the
/// criterion's number). Refuses before any write.
fn check_release_notes(
    conn: &rusqlite::Connection,
    card_id: i64,
    release: &[(i64, i64)],
) -> Result<()> {
    let notes = user_decision_notes(conn, card_id)?;
    for (seq, note) in release {
        let body: Option<String> = if notes.contains(note) {
            conn.query_row(
                "SELECT body FROM card_note WHERE card_id = ?1 AND note_id = ?2",
                rusqlite::params![card_id, note],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::from(e).to_string())?
        } else {
            None
        };
        if !body.is_some_and(|body| digit_runs(&body).contains(seq)) {
            return Err(unchanged(format!(
                "note {note} is no USER-DECISION note of C-{card_id} that names criterion {seq}; \
                 --release-hold needs the number of a note of the card whose body starts with \
                 USER-DECISION and names the criterion by number"
            )));
        }
    }
    Ok(())
}

/// Whether the session of a reviewer is proven ended (SPEC-20261218-verdict-hold-release D-5,
/// the proofs of `card stats --ended-holders`): nothing shows it alive (its launcher lock is not
/// held and no host session record names a process that runs), and then its launcher exited, its
/// host process records all exited, or its registry lease ended. What cannot be read proves
/// nothing.
fn reviewer_ended(project: &Path, conn: &rusqlite::Connection, reviewer: &str) -> bool {
    use crate::host_wake::{host_config_dir, host_records_of, process_state, ProcessState};
    if matches!(
        crate::lane_registry::liveness_of_session(project, reviewer).0,
        crate::lane_registry::Liveness::Alive
    ) {
        return false;
    }
    let Ok(records) = host_records_of(&host_config_dir(), reviewer) else {
        return false;
    };
    let exited = |r: &crate::host_wake::HostRecord| {
        r.start
            .as_deref()
            .is_some_and(|start| process_state(r.pid, start) == ProcessState::Exited)
    };
    if !records.iter().all(exited) {
        return false;
    }
    if super::early_reclaim::holder_launcher_exit_proof(project, reviewer).is_ok()
        || !records.is_empty()
    {
        return true;
    }
    let now: Option<i64> = conn.query_row("SELECT unixepoch()", [], |r| r.get(0)).ok();
    match (
        crate::lane_registry::launcher_trace_of_session(project, reviewer),
        now,
    ) {
        (Ok(trace), Some(now)) => trace.lease_until <= now,
        _ => false,
    }
}

/// The proofs of a release: the `(held head, other head)` pairs and the reviewers proven ended.
type ReleaseProofs = (Vec<(String, String)>, Vec<String>);

/// What a release needs from git and the session registry (SPEC-20261218-verdict-hold-release
/// REQ-5, REQ-6): the `(held head, other head)` pairs where the head of another reviewer's PASS
/// contains the head of a PASS that holds a released criterion, and the reviewers of those PASSes
/// that are proven ended. A pair git cannot show is left out, so the release is refused.
fn release_proofs(
    project: &Path,
    conn: &rusqlite::Connection,
    card_id: i64,
    release: &[(i64, i64)],
) -> Result<ReleaseProofs> {
    let events = workflow::verdict_events(conn, card_id).map_err(|e| e.to_string())?;
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut ended: Vec<String> = Vec::new();
    let mut checked: Vec<String> = Vec::new();
    for held in events
        .iter()
        .filter(|e| e.pass && release.iter().any(|(seq, _)| e.open.contains(seq)))
    {
        if !checked
            .iter()
            .any(|r| r.eq_ignore_ascii_case(&held.reviewer))
        {
            checked.push(held.reviewer.clone());
            if reviewer_ended(project, conn, &held.reviewer) {
                ended.push(held.reviewer.clone());
            }
        }
        for other in events
            .iter()
            .filter(|o| o.pass && !o.reviewer.eq_ignore_ascii_case(&held.reviewer))
        {
            let pair = (held.head.clone(), other.head.clone());
            if other.head != held.head
                && !pairs.contains(&pair)
                && matches!(
                    landed::contained(project, &held.head, &other.head),
                    Ok(Containment::Inside)
                )
            {
                pairs.push(pair);
            }
        }
    }
    Ok((pairs, ended))
}

/// The report path of `--evidence-report` as a canonical path: a regular file under the reports
/// folder of `home` or under the project folder. A relative path is read from the project
/// folder. A link, a `..` and a folder that lead out of both are refused after they are resolved.
fn report_path(project: &Path, home: &Path, given: &str) -> Result<String> {
    let chars = given.chars().count();
    if chars > MAX_REPORT_PATH_CHARS {
        return Err(unchanged(format!(
            "the report path is longer than {MAX_REPORT_PATH_CHARS} characters ({chars})"
        )));
    }
    if given.trim().is_empty() || given.chars().any(char::is_control) {
        return Err(unchanged(
            "the report path must be one line that is not blank",
        ));
    }
    let wanted = Path::new(given);
    let full = if wanted.is_absolute() {
        wanted.to_path_buf()
    } else {
        project.join(wanted)
    };
    let canonical = std::fs::canonicalize(&full).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            unchanged(format!("the report {given} does not exist"))
        } else {
            unchanged(format!("the report path {given} cannot be resolved ({e})"))
        }
    })?;
    if !canonical.is_file() {
        return Err(unchanged(format!(
            "the report {given} is not a regular file"
        )));
    }
    let reports = crate::home_workdir::reports_root(home);
    let under =
        |root: &Path| std::fs::canonicalize(root).is_ok_and(|root| canonical.starts_with(root));
    if !under(&reports) && !under(project) {
        return Err(unchanged(format!(
            "the report {given} is not under the reports folder (<HOME>/.moai/reports) or the \
             project folder"
        )));
    }
    Ok(canonical.to_string_lossy().into_owned())
}

pub(super) fn previous_json(previous: &Option<Reservation>) -> Value {
    match previous {
        Some(p) => json!({
            "holder": p.holder, "generation": p.generation, "lease_until": p.lease_until,
            "status": p.status,
        }),
        None => Value::Null,
    }
}

/// The `ref` that `--evidence-note` names: a value of the `note:<card>:<hash>` shape as given, or a
/// note number (the `note_id` that `card note` and `card show` print) of this card turned into its
/// `ref`. A number of another card, or of a note without a `ref`, is not found, so the check that
/// follows refuses it as it refuses an unknown `ref` (C-314).
fn note_reference(conn: &rusqlite::Connection, card_id: i64, given: &str) -> Result<String> {
    if given.is_empty() || !given.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(given.to_string());
    }
    let Ok(number) = given.parse::<i64>() else {
        return Ok(given.to_string());
    };
    let found: Option<Option<String>> = conn
        .query_row(
            "SELECT ref FROM card_note WHERE card_id = ?1 AND note_id = ?2",
            rusqlite::params![card_id, number],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| LedgerError::from(e).to_string())?;
    Ok(found.flatten().unwrap_or_else(|| given.to_string()))
}

/// Whether the card already carries landing evidence: a recorded `card.landed` head, or (off a
/// NeXT-Flow profile) a merged pull request link — the detection [`landing_evidence`] makes
/// before its git proof. Such a card closes on that landing; a note close must not step over
/// the landing's own SPEC and verdict checks.
fn has_recorded_landing(project: &Path, conn: &rusqlite::Connection, card_id: i64) -> Result<bool> {
    let sql_err = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let linked: i64 = conn
        .query_row(
            "SELECT count(*) FROM card_link WHERE from_card = ?1 AND kind = 'pr' \
             AND state = 'active' AND pr_state = 'merged'",
            [card_id],
            |r| r.get(0),
        )
        .map_err(sql_err)?;
    if linked > 0 && landed::integration_branch(project).is_err() {
        return Ok(true);
    }
    let recorded: Option<String> = conn
        .query_row(
            "SELECT json_extract(payload, '$.head') FROM event \
             WHERE card_id = ?1 AND kind = 'card.landed' \
               AND json_type(payload, '$.head') = 'text' \
             ORDER BY event_id DESC LIMIT 1",
            [card_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql_err)?;
    Ok(recorded.is_some())
}

/// The reviewer of the pass verdict a note close relies on: each reviewer's newest verdict (by
/// event id) decides for that reviewer, the newest-per-reviewer rule the landing judge
/// (`land::check::judge`) applies, so a PASS that its own reviewer superseded with a FAIL is no
/// pass, and a reviewer whose newest verdict is a FAIL leaves no pass at all. The close then
/// relies on the newest pass in the narrow shape the note close serves (C-695, C-697): the
/// audited range had no commits (head equals base) and the audited head git proves inside the
/// integration branch. `None` when no pass meets this, so the standing refusal stands. The
/// author, lander and receipt rules of the landing judge stay with the landing; the follow-up
/// factors this mirror into `land::check`, next to `judge`.
fn pass_verdict_reviewer(
    project: &Path,
    conn: &rusqlite::Connection,
    card_id: i64,
) -> Result<Option<String>> {
    let events = workflow::verdict_events(conn, card_id).map_err(|e| e.to_string())?;
    let mut newest: Vec<&workflow::VerdictEvent> = Vec::new();
    for event in events.iter().rev() {
        if !newest.iter().any(|n| n.reviewer == event.reviewer) {
            newest.push(event);
        }
    }
    if newest.iter().any(|event| !event.pass) {
        return Ok(None);
    }
    // The proof reads git: a profile that gives no branch, a branch whose tip cannot be read
    // and a head that is no commit of the repository all leave the note branch unproven.
    let in_tip = |head: &str| -> bool {
        let Ok(branch) = landed::integration_branch(project) else {
            return false;
        };
        let Ok(tip) = landed::tip_of(project, &branch) else {
            return false;
        };
        matches!(
            landed::contained(project, head, &tip),
            Ok(Containment::Inside)
        )
    };
    Ok(newest
        .iter()
        .find(|event| event.head == event.base && in_tip(&event.head))
        .map(|event| event.reviewer.clone()))
}

/// The `(held head, later head)` pairs git proves for the card's verdicts
/// (SPEC-20261213-finish-verdict-holds): a PASS that holds a criterion, and a later PASS of the
/// same reviewer whose head contains the held one. A pair git cannot show, also when git fails,
/// is left out, so the hold stands.
pub(super) fn hold_ancestry(
    project: &Path,
    conn: &rusqlite::Connection,
    card_id: i64,
) -> Result<Vec<(String, String)>> {
    let events = workflow::verdict_events(conn, card_id).map_err(|e| e.to_string())?;
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (n, held) in events.iter().enumerate() {
        if !held.pass || held.open.is_empty() {
            continue;
        }
        for later in &events[n + 1..] {
            if !later.pass || !later.reviewer.eq_ignore_ascii_case(&held.reviewer) {
                continue;
            }
            let pair = (held.head.clone(), later.head.clone());
            if !pairs.contains(&pair)
                && matches!(
                    landed::contained(project, &held.head, &later.head),
                    Ok(Containment::Inside)
                )
            {
                pairs.push(pair);
            }
        }
    }
    Ok(pairs)
}

/// Why a close or a landing of a card whose structured HOLD is in force must refuse
/// (SPEC-20261216-landing-ledger-rules REQ-5), or `None`: the card's category, its reason and
/// the `card unhold` lift, the words `card take` refuses a reservation by
/// (`workflow::hold_gate_refusal`). One command-layer helper that `card finish` and `card land`
/// both call before any write, so the two refusals cannot drift and `src/ledger/` stays
/// unwritten. Reads the ledger through the connection it is given; the error is the bare
/// reason, so each command puts its own refusal prefix on it.
pub(super) fn hold_refusal(conn: &rusqlite::Connection, card_id: i64) -> Result<Option<String>> {
    let name = input::card_name(card_id);
    let hold =
        workflow::current_hold(conn, card_id).map_err(|e| LedgerError::from(e).to_string())?;
    Ok(hold.map(|hold| {
        format!(
            "{name} is on HOLD ({}): {}; lift it with `moai card unhold {name} --reason <why> \
             --by <name>` only when the decision is made",
            hold.category, hold.reason
        )
    }))
}

/// Why a hand-in or a landing of a card linked to SPEC `spec` must refuse
/// (SPEC-20261216-landing-ledger-rules REQ-6), or `None`: the SPEC's `## Result` holds no
/// `AC-<n>` line for every acceptance criterion it names, the `result_missing` rule `moai
/// bundle check` applies to a review bundle. The SPEC is read from the commit `head` the way
/// the SPEC link gate reads it; a SPEC the head does not carry, or one git cannot answer for,
/// is the existing SPEC gates' finding and not this check's refusal. `card submit` calls it
/// before its fast gates and `card land` beside its SPEC judgment at the candidate, so a
/// refusal starts no check and moves no branch.
pub(super) fn result_line_refusal(
    project: &Path,
    spec: Option<&str>,
    head: &str,
) -> Option<String> {
    let id = spec?;
    spec_doc::id_form(id)?;
    let path = format!("{}/{id}/spec.md", spec_doc::SPECS_DIR);
    let text = landed::show_at(project, head, &path).ok()??;
    let opts = spec_doc::Options {
        folder: Some(id.to_string()),
        closure: false,
    };
    let doc = spec_doc::parse(&text, &opts);
    let have: Vec<u32> = doc.result.iter().map(|o| o.number).collect();
    let missing: Vec<&str> = doc
        .acceptance
        .iter()
        .filter(|c| !have.contains(&c.number))
        .map(|c| c.id.as_str())
        .collect();
    (!missing.is_empty()).then(|| {
        format!(
            "its SPEC {id} has no ## Result line for {} (result_missing)",
            missing.join(", ")
        )
    })
}

/// `card finish C-n`: see the module comment. Every refusal leaves the ledger as it was.
pub fn finish(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &FinishRequest<'_>,
) -> Result<Value> {
    finish_with_withdrawals(project, home, reference, req, &[])
}

/// [`finish`] with `--withdraw N=REASON` entries, each parsed by [`parse_withdraw`]
/// (SPEC-20261216-finish-withdraw-criteria): the leader closes a proven-landed card and the
/// named open criteria are marked `withdrawn` with their reasons in the same close, out of the
/// close's tally, so the card closes when every other open criterion is met. Only `--by leader`
/// is accepted (REQ-4), only a card that changes the repository whose landing git proves inside
/// the integration tip (REQ-1, REQ-3), and every reason names, by number, a `USER-DECISION` note
/// of the card (REQ-2). Every refusal leaves the ledger as it was (REQ-6).
pub fn finish_with_withdrawals(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &FinishRequest<'_>,
    withdraw: &[(i64, String)],
) -> Result<Value> {
    finish_releasing(project, home, reference, req, withdraw, &[])
}

/// [`finish_with_withdrawals`] with `--release-hold N=NOTE` entries, each parsed by
/// [`parse_release_hold`] (SPEC-20261218-verdict-hold-release): the leader releases the standing
/// verdict hold on criterion N in the call that closes the card. Only `--by leader` (REQ-2), a
/// call that closes the card (REQ-9), no `--withdraw` beside it (REQ-10), a `USER-DECISION` note
/// of the card that names N (REQ-3); the ledger judges the standing hold and the evidence
/// (REQ-4 to REQ-8) in the write transaction, with the git and session proofs made here. Every
/// refusal leaves the ledger as it was.
pub fn finish_releasing(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &FinishRequest<'_>,
    withdraw: &[(i64, String)],
    release: &[(i64, i64)],
) -> Result<Value> {
    close(
        project,
        home,
        reference,
        req,
        withdraw,
        release,
        Withdrawal::Decision,
    )
}

/// The one close behind [`finish_releasing`] and `card split` of a card with a released
/// reservation; `basis` says what the `withdraw` entries rest on.
pub(super) fn close(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &FinishRequest<'_>,
    withdraw: &[(i64, String)],
    release: &[(i64, i64)],
    basis: Withdrawal,
) -> Result<Value> {
    let card_id = card_id(reference)?;
    check_by(req.by)?;
    // REQ-1 to REQ-3: the gate judges the leader word only, before any ledger is opened.
    if req.by == LEADER_BY {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        confirm_leader_session(project, req.session, now)?;
    }
    let met = parse_met(req.met).map_err(refused)?;
    if !release.is_empty() && !withdraw.is_empty() {
        return Err(unchanged(
            "--release-hold and --withdraw cannot be used in one call",
        ));
    }
    if !release.is_empty() && req.by != LEADER_BY {
        return Err(unchanged(format!(
            "only the leader releases a verdict hold: give --by {LEADER_BY}"
        )));
    }
    // The check `card split` asks before it moves anything writes nothing, whoever splits.
    if !withdraw.is_empty()
        && req.by != LEADER_BY
        && basis != (Withdrawal::Moved { check_only: true })
    {
        // REQ-4, the rule `card land` applies to its own call: the leader word, literally.
        return Err(unchanged(format!(
            "only the leader withdraws criteria of a landed card: give --by {LEADER_BY}"
        )));
    }
    let withdraw_seqs: Vec<i64> = withdraw.iter().map(|(seq, _)| *seq).collect();
    let (id, mut ledger) = open_for_write(project, home)?;
    // REQ-5: a structured HOLD in force stops the close before the SPEC read and any recompute,
    // with the words `card take` refuses a reservation by; nothing was written.
    if let Some(why) = hold_refusal(ledger.conn(), card_id)? {
        return Err(unchanged(why));
    }
    // REQ-9 and REQ-3: a release is made in a call that closes the card, and on a decision note
    // of the user that names the criterion; both refuse before any write.
    if !release.is_empty() {
        if !closes_card(ledger.conn(), card_id, &met, &[])? {
            return Err(unchanged(
                "--release-hold releases a hold only in a call that closes the card; this call \
                 closes nothing because an open criterion has no --met",
            ));
        }
        check_release_notes(ledger.conn(), card_id, release)?;
    }
    let (kind, spec) = spec_link::kind_and_spec(ledger.conn(), card_id)
        .map_err(|e| LedgerError::from(e).to_string())?
        .ok_or_else(|| WorkflowError::CardNotFound(card_id).to_string())?;

    let proven = if spec_link::changes_repository(&kind) {
        if !withdraw.is_empty() {
            // A withdraw close is on the proven landing alone (REQ-1): the note route and the
            // evidence options of a close on a note or a report stay out.
            for (option, given) in [
                ("--evidence-report", req.evidence_report),
                ("--evidence-note", req.evidence_note),
            ] {
                if given.is_some() {
                    return Err(unchanged(format!(
                        "{option} is for a close on a note or a report; a call with --withdraw \
                         closes on the card's proven landing and takes none"
                    )));
                }
            }
        }
        // A repository-changing card that ended with no commit of its own (its head equals its
        // base) has no landing to prove: with no `--head`, exactly one evidence option, the
        // note, and a pass verdict of this card in the narrow shape the close reads (see
        // `pass_verdict_reviewer`), it closes on that verdict like a research card. A card that
        // already carries landing evidence closes on that landing, `--head` still asks for the
        // landing path, and without such a verdict the refusal below stands as before.
        let note =
            if req.head.is_none() && req.evidence_report.is_none() && req.evidence_note.is_some() {
                if has_recorded_landing(project, ledger.conn(), card_id)? {
                    return Err(unchanged(
                        "this card has a recorded landing; close it with --head",
                    ));
                }
                match pass_verdict_reviewer(project, ledger.conn(), card_id)? {
                    Some(reviewer) if req.session == Some(reviewer.as_str()) => {
                        return Err(unchanged(format!(
                            "the pass verdict of {reviewer} is the calling session's own; a card \
                         closes on a verdict of another session"
                        )));
                    }
                    Some(_) => {
                        // The SPEC the card names must pass what `card done` asks of it, the same
                        // judge a landing close runs (the note close has no tip, so the SPEC is
                        // read from the working tree).
                        if let Some(why) = spec_link::done_refusal(
                            project,
                            &input::card_name(card_id),
                            spec.as_deref(),
                        ) {
                            return Err(unchanged(why));
                        }
                        req.evidence_note
                    }
                    None => None,
                }
            } else {
                None
            };
        if let Some(reference) = note {
            Proven::Note {
                reference: note_reference(ledger.conn(), card_id, reference)?,
            }
        } else {
            for (option, given) in [
                ("--evidence-report", req.evidence_report),
                ("--evidence-note", req.evidence_note),
            ] {
                if given.is_some() {
                    // Only the note has a route for a card with no commit of its own; the
                    // report does not.
                    let route = if option == "--evidence-note" {
                        NO_COMMIT_ROUTE
                    } else {
                        ""
                    };
                    return Err(unchanged(format!(
                        "{option} is for a research or audit card; a `{kind}` card changes the \
                         repository and closes on a landing (--head){route}"
                    )));
                }
            }
            let proven = landing_evidence(project, ledger.conn(), card_id, req.head)?;
            // REQ-3: a withdraw close is proven by git only — a merged pull request link alone
            // is no landing — and REQ-2: each reason names, by number, a USER-DECISION note of
            // the card. Both refuse before any write.
            if !withdraw.is_empty() {
                if !matches!(proven, Proven::Landing { .. }) {
                    return Err(unchanged(
                        "--withdraw needs a landing git proves inside the integration branch; a \
                         merged pull request link alone does not prove one",
                    ));
                }
                if basis == Withdrawal::Decision {
                    check_user_decision_notes(ledger.conn(), card_id, withdraw)?;
                }
            }
            // The SPEC the card names must pass what `card done` asks of it: read from the tip
            // git proved the landing against, because the checkout may not have moved to it yet.
            let name = input::card_name(card_id);
            let refusal = match &proven {
                Proven::Landing { tip, .. } => {
                    spec_link::done_refusal_at_tip(project, &name, spec.as_deref(), tip)
                }
                _ => spec_link::done_refusal(project, &name, spec.as_deref()),
            };
            if let Some(why) = refusal {
                return Err(unchanged(why));
            }
            // A close on a landed head reads the verdict step of the landing (SPEC-20261125-
            // integration-guard-install REQ-5): the same check, with the head already inside
            // the tip, in every mode. A call that only records the landing closes nothing and
            // reads none.
            if let Proven::Landing { head, tip } = &proven {
                if closes_card(ledger.conn(), card_id, &met, &withdraw_seqs)? {
                    let input = check::Input {
                        project,
                        conn: ledger.conn(),
                        card_id,
                        head,
                        verdict_head: head,
                        tip,
                        on_tip: false,
                        lander: req.session,
                    };
                    check::read(&input, check::Mode::Enforce).map_err(unchanged)?;
                }
            }
            proven
        }
    } else {
        if !withdraw.is_empty() {
            return Err(unchanged(format!(
                "--withdraw is for a card that changes the repository and has a proven landing; \
                 a `{kind}` card closes on exactly one of --evidence-report or --evidence-note"
            )));
        }
        if req.head.is_some() {
            return Err(unchanged(format!(
                "a `{kind}` card does not close on a landing head (--head); give exactly one of \
                 --evidence-report or --evidence-note"
            )));
        }
        match (req.evidence_report, req.evidence_note) {
            (Some(path), None) => Proven::Report {
                path: report_path(project, home, path)?,
            },
            (None, Some(reference)) => Proven::Note {
                reference: note_reference(ledger.conn(), card_id, reference)?,
            },
            _ => {
                return Err(unchanged(format!(
                    "a `{kind}` card closes on exactly one of --evidence-report or --evidence-note"
                )))
            }
        }
    };

    let evidence = proven.evidence();
    let mut contains = hold_ancestry(project, ledger.conn(), card_id)?;
    let mut releases: Vec<workflow::HoldRelease> = Vec::new();
    if !release.is_empty() {
        let (pairs, ended) = release_proofs(project, ledger.conn(), card_id, release)?;
        for pair in pairs {
            if !contains.contains(&pair) {
                contains.push(pair);
            }
        }
        releases = release
            .iter()
            .map(|(seq, note)| workflow::HoldRelease {
                seq: *seq,
                note: Some(*note),
                ended: ended.clone(),
                basis: workflow::ReleaseBasis::Evidence,
            })
            .collect();
    }
    match basis {
        Withdrawal::Decision => {
            releases.extend(marked_releases(ledger.conn(), card_id, withdraw)?);
        }
        Withdrawal::Moved { check_only } => {
            if check_only {
                return Ok(json!({"via": "landing"}));
            }
            releases.extend(withdraw.iter().map(|(seq, _)| workflow::HoldRelease {
                seq: *seq,
                note: None,
                ended: Vec::new(),
                basis: workflow::ReleaseBasis::Moved,
            }));
        }
    }
    let done = workflow::finish_releasing(
        &mut ledger,
        card_id,
        req.session,
        req.by,
        &evidence,
        &met,
        req.generation,
        &contains,
        withdraw,
        &releases,
    )
    .map_err(|e| match e {
        WorkflowError::InvalidInput(why) => refused(why),
        other => other.to_string(),
    })?;
    let (via, head, tip, report, note) = match &proven {
        Proven::Landing { head, tip } => ("landing", Some(head), Some(tip), None, None),
        Proven::MergedPr => ("merged_pr", None, None, None, None),
        Proven::Report { path } => ("report", None, None, Some(path), None),
        Proven::Note { reference } => ("note", None, None, None, Some(reference)),
    };
    // A landing-only call applied no met option, so it reports none.
    let applied: &[(i64, String)] = if done.closed { &met } else { &[] };
    // The open criteria that a passing audit note of the landed head names by number: a pointer
    // for the person who finishes the card (`--met N=<note ref>`), never a proof. A close, a
    // merged pull request and a report have none to name.
    let candidates = match &head {
        Some(head) if !done.open_criteria.is_empty() => {
            partial::met_candidates(ledger.conn(), card_id, head, &done.open_criteria)
                .map_err(|e| e.to_string())?
        }
        _ => Vec::new(),
    };
    // The close wrote this card's cleanup request; the executor takes it, and every older pending
    // one, after the close and never undoes it (SPEC-20261123-cleanup-outbox REQ-12).
    let outbox = if done.closed {
        super::cleanup::run_pending(
            project,
            home,
            req.session.unwrap_or(req.by),
            &super::cleanup::Options::default(),
        )
    } else {
        Value::Null
    };
    let mut answer = json!({
        "action": "finish", "project_id": id,
        "name": input::card_name(card_id), "card_id": card_id,
        "from": done.from, "state": done.state, "rev": done.rev, "closed_at": done.closed_at,
        "closed": done.closed, "open_criteria": done.open_criteria,
        "met_candidates": candidates
            .iter()
            .map(|c| json!({"criterion": c.criterion, "note": c.note}))
            .collect::<Vec<_>>(),
        "via": via, "head": head, "tip": tip, "report": report, "note": note,
        "met": applied.iter().map(|(seq, text)| json!({"seq": seq, "evidence": text})).collect::<Vec<_>>(),
        "by": req.by, "session": req.session,
        "previous": previous_json(&done.previous), "released": done.released,
        "events": done.events, "writes": done.events > 0,
        "cleanup_outbox": outbox,
    });
    if !withdraw.is_empty() {
        answer["withdrawn"] = json!(withdraw
            .iter()
            .map(|(seq, reason)| json!({"seq": seq, "reason": reason}))
            .collect::<Vec<_>>());
    }
    if !release.is_empty() {
        answer["released_holds"] = json!(release
            .iter()
            .map(|(seq, note)| json!({"seq": seq, "note": note}))
            .collect::<Vec<_>>());
    }
    Ok(answer)
}
