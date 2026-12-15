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

use super::command::open_for_write;
use super::input::{self, CardRef};
use super::land::check;
use super::landed::{self, Containment};
use super::spec_link;
use crate::ledger::partial;
use crate::ledger::reservation::Reservation;
use crate::ledger::workflow::{self, FinishEvidence, WorkflowError, MAX_AUTHOR_CHARS};
use crate::ledger::LedgerError;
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

/// Whether this call would close the card: every open criterion is named by a `--met` option
/// (the rule of [`workflow::finish`]; a call that leaves one open only records the landing).
fn closes_card(conn: &rusqlite::Connection, card_id: i64, met: &[(i64, String)]) -> Result<bool> {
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
        .all(|seq| met.iter().any(|(named, _)| named == seq)))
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

/// `card finish C-n`: see the module comment. Every refusal leaves the ledger as it was.
pub fn finish(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &FinishRequest<'_>,
) -> Result<Value> {
    let card_id = card_id(reference)?;
    check_by(req.by)?;
    let met = parse_met(req.met).map_err(refused)?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let (kind, spec) = spec_link::kind_and_spec(ledger.conn(), card_id)
        .map_err(|e| LedgerError::from(e).to_string())?
        .ok_or_else(|| WorkflowError::CardNotFound(card_id).to_string())?;

    let proven = if spec_link::changes_repository(&kind) {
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
                if closes_card(ledger.conn(), card_id, &met)? {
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
    let contains = hold_ancestry(project, ledger.conn(), card_id)?;
    let done = workflow::finish_with_ancestry(
        &mut ledger,
        card_id,
        req.session,
        req.by,
        &evidence,
        &met,
        req.generation,
        &contains,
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
    Ok(json!({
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
    }))
}
