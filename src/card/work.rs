//! What `moai card next | note | criterion | pr | review | reopen | done | renew | check` do (card C-53
//! S1): a lane finds the next card, works it and closes it, with no GitHub Issue.
//!
//! The rules are the ledger's: `ledger::workflow` for the finish path and `ledger::reservation`
//! for the lease and the fence. This module checks what a user typed, opens the ledger and
//! prints what the ledger returned. `next` and `check` open it read-only; the others write it,
//! and none creates it.
//!
//! As in `dispatch`, the holder is never typed: a fenced action acts as **this session**
//! (`session_holder`) and needs the generation `take` or `handoff` answered with. A stale
//! generation or another session is refused with the ledger's own sentence (`conflict`). A note
//! is not fenced: a decision is answered by someone who does not hold the card.
//!
//! `pr` is the one action that reads a code host, and it does so here, through a
//! [`HostConnector`] the caller hands in: `src/ledger` never reaches a host. The holder is
//! checked before the host is asked, so a refused caller causes no request.

use super::auditor_candidates;
use super::command::{actor, open_for_write, ABSENT_HINT};
use super::dispatch::{checked_scope, reservation_json, DEFAULT_LEASE_SECS};
use super::finish;
use super::input::{self, CardRef};
use super::land;
use super::landed;
use super::note_terms;
use super::overlap;
use super::self_pull;
use super::spec_link;
use super::stale;
use super::take_scope;
use super::wip_limit;
use crate::forge::connector::{HostConnector, HostKind, PrPhase, ProjectRef};
use crate::ledger::close;
use crate::ledger::partial;
use crate::ledger::reservation;
use crate::ledger::scope_return;
use crate::ledger::workflow::{self, CriterionChange, PrTarget, SkipReason, WorkflowError};
use crate::ledger::{self, LedgerError};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

type Result<T> = std::result::Result<T, String>;

/// The card's number; a host number (`#12`) needs a lookup, so these actions refuse it.
fn card_id(action: &str, reference: &str) -> Result<i64> {
    match input::parse_ref(reference).map_err(|e| format!("card {action} refused: {e}"))? {
        CardRef::Id(n) => Ok(n),
        CardRef::SourceNumber(_) => Err(format!(
            "card {action} refused: name the card by its C-number (`card show #N` finds it)"
        )),
    }
}

/// A ledger refusal as the line the envelope classifies: a rejected value is
/// `card <action> refused: …`, everything else keeps the ledger's own sentence.
fn refusal(action: &str, error: WorkflowError) -> String {
    match error {
        WorkflowError::InvalidInput(why) => format!("card {action} refused: {why}"),
        other => other.to_string(),
    }
}

/// `card next`: the cards this session holds (`mine`), then the `ready` cards by priority and
/// number, then every card that cannot be taken with the reason. `next` points at the first held
/// card that is not in `review` (a card handed in for its audit stays in `mine` but is no longer
/// this session's next work), else at the first card it could take. Each held and ready card carries the
/// SPEC it names and that SPEC's status (`spec`), and `warnings` names each card that changes
/// the repository without an approved SPEC (SDD-4). Reads only; a project without a ledger
/// has no cards (exit 0) and nothing is created.
pub fn next(project: &Path, home: &Path, holder: Option<&str>) -> Result<Value> {
    // The command reads the repository identity in more than one place; git is asked once.
    crate::identity::with_memo(|| offer(project, home, holder))
}

/// The answer of [`next`].
fn offer(project: &Path, home: &Path, holder: Option<&str>) -> Result<Value> {
    let id = ledger::command::project_id_of(project)?;
    let ledger = match ledger::open_read_only(home, &id) {
        Ok(l) => l,
        Err(LedgerError::Absent) => {
            return Ok(json!({
                "action": "next", "project_id": id, "ledger": "absent", "holder": holder,
                "next": null, "next_is": null,
                "mine": [], "offered": [], "ready": [], "skipped": [], "warnings": [],
                "writes": false,
                "landing": landed::absent_json(), "stale": [], "partial_landing": [],
            }));
        }
        Err(e) => return Err(e.to_string()),
    };
    // A `ready` card with an empty scope is offered with the scope a take would fill it with
    // (SPEC-20261123-take-scope-stored): the same choice as `take`, so `next` never offers what
    // `take` would refuse for want of a source. A source over a limit is no fill.
    let fill = |card_id: i64| -> Option<(Vec<String>, &'static str)> {
        let (_, spec) = spec_link::kind_and_spec(ledger.conn(), card_id).ok()??;
        let fill = take_scope::choose(project, ledger.conn(), card_id, spec.as_deref()).ok()??;
        Some((fill.scope, fill.source.word()))
    };
    let mut found =
        workflow::next_filled(ledger.conn(), holder, &fill).map_err(|e| e.to_string())?;
    // A `ready` card whose landing is proven is not offered again: it leaves `ready` for
    // `skipped` with `reason: "already_landed"` and the proof. `card finish` closes it once a
    // criterion is met; a card with no counted criterion needs `card criterion-add` and `--met`
    // first, because `card finish` refuses a card with no met criterion.
    //
    // The same lookup also asks for the `active` and `review` cards, whose proof the `stale` list
    // needs (SPEC-20261124-card-fold-stale); `take_landed` only reads the proofs of `ready` cards,
    // and a SPEC trailer hint of an open card is not part of the `landing` answer.
    let stale_facts = close::stale_facts(ledger.conn(), found.now).map_err(|e| e.to_string())?;
    let mut wanted = landed::candidates(&found);
    wanted.extend(stale_facts.open.iter().map(|c| c.card_id));
    let mut landing = landed::find(project, ledger.conn(), &wanted)?;
    landing
        .spec_trailer_hints
        .retain(|card_id, _| !stale_facts.open.iter().any(|c| c.card_id == *card_id));
    let landed_skips = landed::take_landed(&mut found, &landing);
    let mut warnings: Vec<String> = Vec::new();
    // A profile that cannot be read gives the default and no warning: `warnings` is for the SPEC
    // of a card, and the project's fixtures hold unreadable profiles; the row names the days it
    // used (`threshold_days`).
    let draft_days = stale::draft_days(project).unwrap_or(stale::DEFAULT_DRAFT_DAYS);
    let grace_secs = super::sweep::grace_secs_or_default(project);
    let stale = stale::rows(
        &stale_facts,
        &landing.proofs,
        found.now,
        draft_days,
        grace_secs,
    );
    // The SPEC each card names and its status, with a warning for a card that changes the
    // repository without an approved SPEC (SDD-4), in the order the cards are listed.
    let mut spec_of = |card_id: i64| -> Result<Value> {
        let (kind, spec) = spec_link::kind_and_spec(ledger.conn(), card_id)
            .map_err(|e| LedgerError::from(e).to_string())?
            .unwrap_or_default();
        let (state, warning) =
            spec_link::status(project, &input::card_name(card_id), &kind, spec.as_deref());
        warnings.extend(warning);
        Ok(state)
    };
    let mut mine: Vec<Value> = Vec::new();
    for m in &found.mine {
        let mut v = reservation_json(&m.reservation);
        v["title"] = json!(m.title);
        v["state"] = json!(m.state);
        v["priority"] = json!(m.priority);
        v["lease_live"] = json!(m.lease_live);
        v["spec"] = spec_of(m.reservation.card_id)?;
        mine.push(v);
    }
    let mut ready: Vec<Value> = Vec::new();
    for c in &found.ready {
        let mut v = json!({
            "name": input::card_name(c.card_id), "card_id": c.card_id, "title": c.title,
            "kind": c.kind, "priority": c.priority, "write_scope": c.write_scope,
            "spec": spec_of(c.card_id)?,
        });
        if let Some(source) = c.scope_source {
            v["scope_source"] = json!(source);
        }
        ready.push(v);
    }
    let mut skipped: Vec<Value> = found
        .skipped
        .iter()
        .map(|s| {
            let mut v = json!({
                "name": input::card_name(s.card_id), "card_id": s.card_id, "title": s.title,
                "state": s.state, "priority": s.priority, "reason": s.reason.code(),
            });
            match &s.reason {
                SkipReason::Held {
                    holder,
                    generation,
                    lease_until,
                } => {
                    v["holder"] = json!(holder);
                    v["generation"] = json!(generation);
                    v["lease_until"] = json!(lease_until);
                }
                SkipReason::Hold { category, reason } => {
                    v["category"] = json!(category);
                    v["hold_reason"] = json!(reason);
                }
                SkipReason::Prerequisite { cards } => {
                    v["needs"] = json!(cards
                        .iter()
                        .map(|c| input::card_name(*c))
                        .collect::<Vec<_>>());
                }
                SkipReason::EmptyScope | SkipReason::ReviewNoHolder | SkipReason::NoCriteria => {}
            }
            v
        })
        .collect();
    skipped.extend(landed_skips);
    // The limit of cards in work and in review (SPEC-20261125-landing-moves-checkout REQ-4): at
    // it no card is offered to take; the cards that wait for an audit are named instead.
    let wip = wip_limit::read(project, ledger.conn())?;
    // A registry that cannot be read means the limit cannot be checked: `card take` refuses and
    // `card next` names no card either, a card waiting for an audit included
    // (SPEC-20261125-wip-limit-next-registry-error REQ-1).
    let audit = if wip.registry_error.is_some() {
        Vec::new()
    } else {
        wip_limit::audit_needed(ledger.conn(), holder)?
    };
    // The cards another session offered to this one with `card offer` and that an accept would
    // still take (SPEC-20261211-lane-self-pull REQ-2); read only, so `card next` writes nothing.
    let offers = self_pull::open_offers(ledger.conn(), holder, found.now)?;
    // The card to work on now: one this session already holds and has not handed in (a card in
    // `review` waits for its audit and is no longer this lane's next work; it stays in `mine`),
    // else a card offered to it that is in work (an offered card in review is only listed), at
    // the limit the first card that waits for an audit, else the first card it could take. An
    // accepted offer adds no work, so the limit does not hide it.
    let (next, next_is) = match (
        found.mine.iter().find(|m| m.state != "review"),
        offers.iter().find(|o| o.state == "active"),
        found.ready.first(),
    ) {
        (Some(m), _, _) => (
            json!(input::card_name(m.reservation.card_id)),
            json!("mine"),
        ),
        (None, Some(o), _) => (
            json!(input::card_name(o.reservation.card_id)),
            json!("offered"),
        ),
        (None, None, _) if wip.at_limit() => match audit.first() {
            Some(c) => (json!(input::card_name(c.card_id)), json!("audit")),
            None => (Value::Null, json!("limit")),
        },
        (None, None, Some(c)) => (json!(input::card_name(c.card_id)), json!("ready")),
        (None, None, None) => (Value::Null, Value::Null),
    };
    let offered: Vec<Value> = offers
        .iter()
        .map(|o| {
            let mut v = reservation_json(&o.reservation);
            v["title"] = json!(o.title);
            v["state"] = json!(o.state);
            v["priority"] = json!(o.priority);
            v["valid_until"] = json!(o.valid_until);
            v["handover"] = json!(o.handover);
            v
        })
        .collect();
    let audit_needed: Vec<Value> = audit
        .iter()
        .map(|c| json!({"name": input::card_name(c.card_id), "card_id": c.card_id, "title": c.title}))
        .collect();
    // The cards that landed and keep open criteria, apart from `ready` and `skipped`: a marked
    // slice is offered under `ready` too, and a plain landing is skipped as `already_landed`.
    let partial_landing: Vec<Value> = partial::partial_landings(ledger.conn())
        .map_err(|e| e.to_string())?
        .iter()
        .map(|p| {
            json!({
                "name": input::card_name(p.card_id), "card_id": p.card_id, "title": p.title,
                "open_criteria": p.open_criteria, "head": p.head,
            })
        })
        .collect();
    Ok(json!({
        "action": "next", "project_id": id, "ledger": "ready", "holder": holder,
        "now": found.now, "next": next, "next_is": next_is,
        "mine": mine, "offered": offered, "ready": ready, "skipped": skipped,
        "warnings": warnings, "landing": landing.json(), "stale": stale, "writes": false,
        "wip": wip.json(), "audit_needed": audit_needed, "partial_landing": partial_landing,
    }))
}

/// The text of `card note` from `reader` (stdin), without the blanks and line breaks at its
/// end. The limit ([`workflow::MAX_NOTE_BYTES`]) is on that text, so a note of exactly the limit
/// is kept whatever a pipe adds after it, and reading stops at the first byte that makes the
/// text too large: nothing is ever cut short without a word, and no more than the limit is held
/// in memory.
pub fn read_note_text(mut reader: impl std::io::Read) -> Result<Vec<u8>> {
    let max = workflow::MAX_NOTE_BYTES;
    // `kept` ends at the last byte that is not a blank; `blanks` are the blanks since then,
    // stored only while they could still be followed by text that fits.
    let mut kept: Vec<u8> = Vec::new();
    let mut blanks: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buffer)
            .map_err(|e| format!("card note refused: stdin could not be read ({e})"))?;
        if n == 0 {
            return Ok(kept);
        }
        for &byte in &buffer[..n] {
            if byte.is_ascii_whitespace() {
                if kept.len() + blanks.len() <= max {
                    blanks.push(byte);
                }
            } else {
                if kept.len() + blanks.len() + 1 > max {
                    return Err(format!(
                        "card note refused: the note text is larger than {max} bytes"
                    ));
                }
                kept.append(&mut blanks);
                kept.push(byte);
            }
        }
    }
}

/// What `card note` was given. `text` is what stdin held.
pub struct NoteRequest<'a> {
    pub kind: &'a str,
    pub text: &'a [u8],
    pub reference: Option<&'a str>,
    /// `--by`.
    pub by: Option<&'a str>,
    /// This session's id, when it has one: the author when `--by` is not given.
    pub session: Option<&'a str>,
}

/// `--generation` on a command that needs no reservation (`card note`, `card spec`), as `card
/// scope` takes it (card C-608): the other card commands take the option, so a lane gives it by
/// habit. Given, the card's live reservation must be at that generation, else a `conflict` that
/// names the generation the card has (or that it is not held); the holder and the lease are not
/// asked, because these commands have no fence. `what` ends the refusal: the thing that needs no
/// reservation. Read-only, so it works on a write transaction's connection too.
pub fn check_generation(
    conn: &rusqlite::Connection,
    card_id: i64,
    want: i64,
    what: &str,
) -> std::result::Result<(), String> {
    use rusqlite::OptionalExtension;
    let name = input::card_name(card_id);
    match reservation::current(conn, card_id).map_err(|e| e.to_string())? {
        Some(held) if held.generation == want => Ok(()),
        Some(held) => Err(format!(
            "card conflict in generation: {name} is at generation {}, not {want}; read the card \
             again (`card show`), or leave --generation out: {what} needs no reservation",
            held.generation
        )),
        None => {
            let state: Option<String> = conn
                .query_row(
                    "SELECT state FROM card WHERE card_id = ?1",
                    [card_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            match state {
                None => Err(format!("card not found: there is no {name}")),
                Some(state) => Err(format!(
                    "card conflict in generation: {name} is `{state}` and not held, so there is \
                     no generation {want}; leave --generation out: {what} needs no reservation"
                )),
            }
        }
    }
}

/// Whether the first non-blank line of a note body starts with the `REJOIN ` marker of `card
/// rejoin` (blanks before the marker are skipped): the shape the readers of the join note take for
/// one (SPEC-20261219-rejoin-note-binding D-2). The marker on a later line is text.
fn opens_with_rejoin_marker(text: &str) -> bool {
    text.lines()
        .find(|l| !l.trim().is_empty())
        .is_some_and(|l| l.trim_start().starts_with("REJOIN "))
}

/// The refusal of a note body that only a leader writes, from a session that is not a session of
/// a live leader entry (the entry's `session` or one of its `previous_sessions`), and `Ok` for
/// one that is; `rule` says which body it is. A call with no session id, an unreadable registry
/// and an expired lease are refusals, never a pass.
fn refuse_unless_leader(project: &Path, session: Option<&str>, rule: &str) -> Result<()> {
    let refused = |why: &str| format!("card note refused: {rule}; {why}");
    let Some(me) = session else {
        return Err(refused("this call has no session id"));
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let leaders = land::batch::leader_session_ids(project, Some(now))
        .map_err(|why| refused(&format!("the leader sessions cannot be read ({why})")))?;
    if leaders.iter().any(|s| s == me) {
        Ok(())
    } else {
        Err(refused(
            "this session is not a session of the live leader entry",
        ))
    }
}

/// `card note C-n --kind K`: appends the text as one note. The line breaks and blanks a pipe
/// leaves at the end are not part of the note.
pub fn note(project: &Path, home: &Path, reference: &str, req: &NoteRequest<'_>) -> Result<Value> {
    note_at(project, home, reference, req, None)
}

/// [`note`] with the `--generation` the caller read: given, the card's live reservation must be
/// at it ([`check_generation`]) and nothing is written otherwise; left out, nothing is checked.
/// A note stays unfenced: neither the holder nor the lease is asked.
pub fn note_at(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &NoteRequest<'_>,
    generation: Option<i64>,
) -> Result<Value> {
    let card_id = card_id("note", reference)?;
    let text = std::str::from_utf8(req.text)
        .map_err(|_| "card note refused: the note text on stdin is not UTF-8 text".to_string())?
        .trim_end();
    // A decision is acted on by other sessions, so it is never signed by default.
    if req.kind == "decision" && req.by.is_none() {
        return Err(
            "card note refused: a decision note needs --by NAME: say who decided".to_string(),
        );
    }
    // The one card text screen (`input::secret_positions`, SPEC-20261119-card-secret-screen and
    // SPEC-20261120-card-secret-followups): a note is kept for good and `card export` writes it
    // out. The text is not repeated, and a word is counted once.
    let at = input::secret_positions(text);
    if !at.is_empty() {
        return Err(format!(
            "card note refused: the note text has {}",
            input::secret_refusal(&at)
        ));
    }
    // The Korean coinage screen (SPEC-20261204-plain-terms-source REQ-3): the user's word list
    // replaced these words; a note is kept for good, so the refusal names the replacement.
    if let Some(why) = note_terms::refusal(text) {
        return Err(format!("card note refused: {why}"));
    }
    // SPEC-20261219-rejoin-note-binding REQ-1, REQ-2: a `REJOIN` note is the leader's own, so a
    // body that opens with the marker is written only by a session of a live leader entry; the
    // `--by` name proves nothing.
    if opens_with_rejoin_marker(text) {
        refuse_unless_leader(
            project,
            req.session,
            "a note that starts with `REJOIN ` is written by `card rejoin` for the registered \
             leader session only",
        )?;
    }
    // SPEC-20261226-landed-card-close REQ-6: a `withdraw-criteria:` line releases verdict holds,
    // so only the leader writes one.
    let marker = super::finish::has_withdraw_marker(text);
    if marker {
        refuse_unless_leader(
            project,
            req.session,
            "a note with a `withdraw-criteria:` line is written by the registered leader session \
             only",
        )?;
    }
    // C-68 AC-3: the one-line fields pass the same screen as the body.
    if let Some(r) = req.reference {
        let at = input::secret_positions(r);
        if !at.is_empty() {
            return Err(format!(
                "card note refused: the note ref has {}",
                input::secret_refusal(&at)
            ));
        }
    }
    // SPEC-20261124-ready-receipt-gate: a READY or REPAIRED note needs the PASS receipt of its
    // head, and nothing is written without it.
    // Its warnings (a rerun receipt that skipped a test group) go in the answer; none refuses.
    let receipt_warnings =
        super::ready_receipt::check_note_warned(project, &input::card_name(card_id), text)?;
    // SPEC-20261124-lane-leftovers: the same notes carry one `leftovers:` line.
    super::ready_leftovers::check_note(&input::card_name(card_id), text)?;
    let hand_back_head = match super::ready_receipt::marker_head(text, &input::card_name(card_id)) {
        Ok(Some(head)) => Some(head),
        _ => None,
    };
    let hand_back = hand_back_head.is_some();
    let author = match (req.by, req.session) {
        (Some(by), _) => actor(Some(by), "note")?,
        (None, Some(session)) => session.to_string(),
        (None, None) => actor(None, "note")?,
    };
    let (id, mut ledger) = open_for_write(project, home)?;
    if let Some(want) = generation {
        check_generation(ledger.conn(), card_id, want, "a note")?;
    }
    // The record of the leader check goes into the same transaction as the note (REQ-8).
    let add = if marker {
        workflow::add_leader_checked_note
    } else {
        workflow::add_note
    };
    let note = add(
        &mut ledger,
        card_id,
        req.kind,
        &author,
        req.session,
        text,
        req.reference,
    )
    .map_err(|e| refusal("note", e))?;
    let mut answer = json!({
        "action": "note", "project_id": id,
        "name": input::card_name(card_id), "card_id": card_id,
        "note_id": note.note_id, "kind": note.kind, "author": note.author,
        "session": req.session,
        "ref": note.reference, "bytes": note.bytes, "created_at": note.created_at,
        "events": 1, "writes": true,
    });
    // The times the text names, against the server clock the note was stamped with: a hand-typed
    // time that is hours off or still has an `x` is called out; the note is kept whatever it finds.
    let mut warnings = input::time_warnings(text, note.created_at);
    warnings.extend(receipt_warnings);
    answer["warnings"] = json!(warnings);
    if let Some(head) = &hand_back_head {
        // SPEC-20261125-card-no-file-locks: the files the integration branch changed since the
        // lane's base that the lane changed too; the note is kept whatever it finds.
        match super::landed::tip_overlap(project, head) {
            super::landed::TipOverlap::Checked(paths) => answer["tip_overlap"] = json!(paths),
            super::landed::TipOverlap::NotChecked(why) => {
                answer["tip_overlap"] = json!("not_checked");
                answer["tip_overlap_reason"] = json!(why);
            }
        }
    }
    if hand_back {
        // SPEC-20261124-lane-leftovers (observe): what appeared in the primary checkout since the
        // card was reserved goes in the answer; the note is kept whatever it finds.
        use super::ready_leftovers::{shared_checkout_new, Shared};
        let since = reservation::current(ledger.conn(), card_id);
        // The scan reads the file system; the ledger is not held while it runs.
        drop(ledger);
        let shared = match since {
            Ok(Some(held)) => shared_checkout_new(project, held.acquired_at),
            Ok(None) => Shared::NotChecked("the card holds no reservation".to_string()),
            Err(e) => Shared::NotChecked(e.to_string()),
        };
        match shared {
            Shared::Checked(paths) => {
                answer["shared_checkout"] = json!("checked");
                answer["shared_checkout_new"] = json!(paths);
            }
            Shared::NotChecked(why) => {
                answer["shared_checkout"] = json!("not_checked");
                answer["shared_checkout_reason"] = json!(why);
                answer["shared_checkout_new"] = json!([]);
            }
        }
    }
    Ok(answer)
}

/// `card criterion C-n N --met --evidence REF | --withdraw --reason TEXT`.
pub fn criterion(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
    seq: i64,
    change: CriterionChange<'_>,
) -> Result<Value> {
    let card_id = card_id("criterion", reference)?;
    // C-68 AC-3: the one-line fields pass the same screen as the note body.
    let (what, at, text) = match &change {
        CriterionChange::Met { evidence } => {
            ("the evidence", input::secret_positions(evidence), *evidence)
        }
        CriterionChange::Withdrawn { reason } => {
            ("the reason", input::secret_positions(reason), *reason)
        }
    };
    if !at.is_empty() {
        return Err(format!(
            "card criterion refused: {what} has {}",
            input::secret_refusal(&at)
        ));
    }
    // The Korean coinage screen (SPEC-20261204-plain-terms-source REQ-3): the criterion text is
    // the card's evidence for good, so the refusal names the replacement word.
    if let Some(why) = note_terms::refusal(text) {
        return Err(format!("card criterion refused: {what}: {why}"));
    }
    let (id, mut ledger) = open_for_write(project, home)?;
    let c = workflow::set_criterion(&mut ledger, card_id, holder, generation, seq, change)
        .map_err(|e| refusal("criterion", e))?;
    Ok(json!({
        "action": "criterion", "project_id": id,
        "name": input::card_name(card_id), "card_id": card_id,
        "seq": c.seq, "from": c.from, "status": c.status,
        "evidence_ref": c.evidence_ref, "withdrawn_reason": c.withdrawn_reason,
        "events": 1, "writes": true,
    }))
}

/// What `card pr` was given.
pub struct PrRequest<'a> {
    pub holder: &'a str,
    pub generation: i64,
    pub number: u64,
    /// `--from`: the host (`github` when not given, or the host the card came from).
    pub from: Option<&'a str>,
    /// `--repo owner/repo`; without it the project the card came from.
    pub repo: Option<&'a str>,
}

/// The host project of the card's pull request: what was typed, else where the card came from.
fn pr_project(
    conn: &rusqlite::Connection,
    card_id: i64,
    req: &PrRequest<'_>,
) -> Result<ProjectRef> {
    let refused = |why: String| format!("card pr refused: {why}");
    let source: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT source_host, source_project FROM card WHERE card_id = ?1",
            [card_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(LedgerError::from(other).to_string()),
        })?;
    let Some((source_host, source_project)) = source else {
        return Err(format!("card not found: there is no C-{card_id}"));
    };
    let host_word = req
        .from
        .map(str::to_string)
        .or_else(|| source_host.clone())
        .unwrap_or_else(|| HostKind::Github.as_str().to_string());
    let host = HostKind::parse(&host_word)
        .and_then(HostKind::require_implemented)
        .map_err(|e| refused(e.to_string()))?;
    let repo = match (req.repo, &source_project) {
        (Some(repo), _) => repo.to_string(),
        (None, Some(project)) => project.clone(),
        (None, None) => {
            return Err(refused(format!(
                "C-{card_id} did not come from a code host; name the project with --repo owner/repo"
            )))
        }
    };
    let named = ProjectRef::parse(host, &repo).map_err(|e| refused(e.to_string()))?;
    // A card that came from a host project is closed by a pull request of that project: a
    // merged pull request anywhere else is not this card's work.
    if let (Some(from_host), Some(from_project)) = (source_host, source_project) {
        if named.host().as_str() != from_host || named.source_project() != from_project {
            return Err(refused(format!(
                "C-{card_id} came from {from_host}:{from_project}; its pull request is in that \
                 project, not in {}:{}",
                named.host().as_str(),
                input::echo(&named.source_project())
            )));
        }
    }
    Ok(named)
}

/// `card pr C-n NUMBER`: reads the pull request's state from the host (one GET through the
/// connector) and stores the link with that state. The holder is checked first; the write
/// checks it again in its own transaction.
pub fn pr(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &PrRequest<'_>,
    connector: &impl HostConnector,
) -> Result<Value> {
    let card_id = card_id("pr", reference)?;
    let number = i64::try_from(req.number)
        .ok()
        .filter(|n| *n >= 1)
        .ok_or("card pr refused: a pull request number is 1 or more")?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let host_project = pr_project(ledger.conn(), card_id, req)?;
    workflow::holder_check(
        &mut ledger,
        "pr",
        card_id,
        req.holder,
        req.generation,
        false,
    )
    .map_err(|e| refusal("pr", e))?;
    let state = connector
        .pr_state(&host_project, req.number)
        .map_err(|e| e.to_string())?;
    let pr_state = match state.phase {
        PrPhase::Open => "open",
        PrPhase::Merged => "merged",
        PrPhase::Closed => "closed",
    };
    if state.phase == PrPhase::Merged && state.merge_commit.is_none() {
        return Err(format!(
            "card pr refused: the host says #{} is merged but gave no merge commit; nothing was recorded",
            req.number
        ));
    }
    let project_name = host_project.source_project();
    let link = workflow::link_pr(
        &mut ledger,
        card_id,
        req.holder,
        req.generation,
        &PrTarget {
            host: host_project.host().as_str(),
            project: &project_name,
            number,
            pr_state,
            merge_ref: state.merge_commit.as_deref(),
        },
    )
    .map_err(|e| refusal("pr", e))?;
    Ok(json!({
        "action": "pr", "project_id": id,
        "name": input::card_name(card_id), "card_id": card_id,
        "link_id": link.link_id,
        "to": format!("{}:{}#{}", link.host, link.project, link.number),
        "pr_state": link.pr_state, "merge_ref": link.merge_ref, "head": state.head,
        "created": link.created, "events": 1, "writes": true,
    }))
}

/// What `card pr --merged-url … --merge-commit …` was given
/// (SPEC-20261218-card-pr-merged-record).
pub struct MergedPrRequest<'a> {
    pub holder: &'a str,
    pub generation: i64,
    pub url: &'a str,
    pub merge_commit: &'a str,
}

/// Reads a merged pull request's URL: the link's host word (`github`, `gitlab`, or `other` for any
/// other host), the lower-case project and the pull request number. `github.com` reads
/// `/owner/repo/pull/N`, `gitlab.com` reads `/group/…/project/(-/)merge_requests/N`, any other
/// host gives `<host>/<every path segment before the number>`. The URL is `https`, has no space
/// or control character, and ends with a number of 1 or more; a query and a fragment are
/// ignored. Nothing is asked of the host.
pub fn parse_merged_url(url: &str) -> Result<(String, String, u64)> {
    let refused = |why: &str| format!("card pr refused: --merged-url {why}");
    if url.chars().any(|c| c == ' ' || c.is_control()) {
        return Err(refused("has a space or a control character"));
    }
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| refused("must start with https://"))?;
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if host.is_empty() || host.contains('@') {
        return Err(refused("names no host (or carries a user name)"));
    }
    let host = host.to_lowercase();
    let mut segments: Vec<String> = path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect();
    let number: u64 = segments
        .pop()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| *n >= 1)
        .ok_or_else(|| refused("must end with a pull request number of 1 or more"))?;
    let (word, project) = match host.as_str() {
        "github.com" => {
            if segments.len() != 3 || segments[2] != "pull" {
                return Err(refused("on github.com must read /owner/repo/pull/<number>"));
            }
            ("github", segments[..2].join("/"))
        }
        "gitlab.com" => {
            if segments.last().map(String::as_str) != Some("merge_requests") {
                return Err(refused(
                    "on gitlab.com must read /group/project/-/merge_requests/<number>",
                ));
            }
            segments.pop();
            if segments.last().map(String::as_str) == Some("-") {
                segments.pop();
            }
            if segments.len() < 2 {
                return Err(refused("on gitlab.com names no group and project"));
            }
            ("gitlab", segments.join("/"))
        }
        _ => {
            if segments.is_empty() {
                return Err(refused("names no project before the number"));
            }
            ("other", format!("{host}/{}", segments.join("/")))
        }
    };
    Ok((word.to_string(), project, number))
}

/// The full id of `merge_commit` when it names a commit of the local repository that the profile's
/// integration branch contains; otherwise the reason. Written by git alone, so any code host gives
/// the same answer. The profile's branch is read whatever the flow is.
fn proven_merge_commit(project: &Path, merge_commit: &str) -> Result<String> {
    let refused = |why: String| format!("card pr refused: {why}; nothing was recorded");
    let (profile, _) = crate::profile::read_profile(project).map_err(|e| {
        refused(format!(
            "the project profile cannot be read ({e}), so there is no integration_branch to check the merge commit against"
        ))
    })?;
    let branch = profile
        .work_flow
        .and_then(|w| w.integration_branch)
        .ok_or_else(|| {
            refused(
                "the project profile names no work_flow.integration_branch to check the merge commit against"
                    .to_string(),
            )
        })?;
    if !(4..=40).contains(&merge_commit.len())
        || !merge_commit.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err(refused(format!(
            "--merge-commit `{}` is not a commit id (4 to 40 hex characters)",
            input::echo(merge_commit)
        )));
    }
    let mut cmd = Command::new(crate::program::resolve("git"));
    cmd.arg("-C")
        .arg(project)
        .args(["rev-parse", "--verify", "--quiet"])
        .arg(format!("{}^{{commit}}", merge_commit.to_lowercase()));
    crate::identity::scrub_git_env(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| refused(format!("git could not run: {e}")))?;
    let full = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || !crate::gate::is_full_sha(&full) {
        return Err(refused(format!(
            "the merge commit {} is not a commit of this repository (fetch it first, or the id is ambiguous)",
            input::echo(merge_commit)
        )));
    }
    let tip = landed::tip_of(project, &branch).map_err(refused)?;
    match landed::contained(project, &full, &tip).map_err(refused)? {
        landed::Containment::Inside => Ok(full),
        _ => Err(refused(format!(
            "the merge commit {full} is not contained in the integration branch {branch}; update that branch from the host (fetch and fast-forward) when the pull request was merged there"
        ))),
    }
}

/// `card pr C-n --merged-url URL --merge-commit SHA`: records a merged pull request link without
/// asking any host (SPEC-20261218-card-pr-merged-record). The evidence is the local repository:
/// the merge commit must be a commit that the integration branch of the profile contains, so a
/// squash merge counts. A card that came from a host project takes only that project's URL. The
/// URL, the holder and the git proof are all checked before the one write.
pub fn pr_merged(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &MergedPrRequest<'_>,
) -> Result<Value> {
    let card_id = card_id("pr", reference)?;
    let (word, host_project, number) = parse_merged_url(req.url)?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let source: Option<(Option<String>, Option<String>)> = ledger
        .conn()
        .query_row(
            "SELECT source_host, source_project FROM card WHERE card_id = ?1",
            [card_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(LedgerError::from(other).to_string()),
        })?;
    let Some((source_host, source_project)) = source else {
        return Err(format!("card not found: there is no C-{card_id}"));
    };
    // A card that came from a host project is closed by a pull request of that project.
    if let (Some(from_host), Some(from_project)) = (source_host, source_project) {
        if word != from_host || host_project != from_project {
            return Err(format!(
                "card pr refused: C-{card_id} came from {from_host}:{from_project}; its pull \
                 request is in that project, not in {word}:{}",
                input::echo(&host_project)
            ));
        }
    }
    workflow::holder_check(
        &mut ledger,
        "pr",
        card_id,
        req.holder,
        req.generation,
        false,
    )
    .map_err(|e| refusal("pr", e))?;
    let merge_ref = proven_merge_commit(project, req.merge_commit)?;
    let number_i64 = i64::try_from(number)
        .map_err(|_| "card pr refused: the pull request number is too large")?;
    let link = workflow::link_pr(
        &mut ledger,
        card_id,
        req.holder,
        req.generation,
        &PrTarget {
            host: &word,
            project: &host_project,
            number: number_i64,
            pr_state: "merged",
            merge_ref: Some(&merge_ref),
        },
    )
    .map_err(|e| refusal("pr", e))?;
    Ok(json!({
        "action": "pr", "project_id": id,
        "name": input::card_name(card_id), "card_id": card_id,
        "link_id": link.link_id,
        "to": format!("{}:{}#{}", link.host, link.project, link.number),
        "pr_state": link.pr_state, "merge_ref": link.merge_ref, "head": Value::Null,
        "recorded_from": "local git", "created": link.created, "events": 1, "writes": true,
    }))
}

fn moved_json(action: &str, id: &str, moved: &workflow::Moved) -> Value {
    json!({
        "action": action, "project_id": id,
        "name": input::card_name(moved.card_id), "card_id": moved.card_id,
        "from": moved.from, "state": moved.state, "rev": moved.rev,
        "closed_at": moved.closed_at,
        "reservation": reservation_json(&moved.reservation),
        "events": 1, "writes": true,
    })
}

/// `card review C-n`: `active` becomes `review`; the reservation stays, and every path of its
/// scope is given back (no `--keep`, SPEC-20261120-card-shared-line-lease).
pub fn review(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
) -> Result<Value> {
    review_keeping(project, home, reference, holder, generation, &[])
}

/// `card review C-n [--keep PATH]…`: `active` becomes `review` and every path of the reservation
/// that no `--keep` names is given back in the same transaction, so another card can take it
/// the moment the review is recorded. A `--keep` path the reservation does not hold refuses the
/// call and writes nothing. The answer lists `given_back` and `kept`; the `card.review` event
/// names both. A card sent back with `card reopen` widens its scope again with `card scope`.
pub fn review_keeping(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
    keep: &[String],
) -> Result<Value> {
    review_keeping_with_hold(
        project,
        home,
        reference,
        holder,
        generation,
        keep,
        &reservation::hold_for_review,
    )
}

/// The step after the review that keeps the lease for the audit: what `card review` runs, and
/// what a test replaces with a step that fails.
pub type HoldFn<'a> = dyn Fn(
        &mut ledger::WriteLedger,
        i64,
        &str,
        i64,
    ) -> std::result::Result<reservation::Reservation, reservation::FenceError>
    + 'a;

/// [`review_keeping`] with the step that holds the lease given.
pub fn review_keeping_with_hold(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
    keep: &[String],
    hold: &HoldFn<'_>,
) -> Result<Value> {
    let card_id = card_id("review", reference)?;
    let keep = checked_scope("review", keep)?;
    let (id, mut ledger) = open_for_write(project, home)?;
    // The SPEC link gate (SPEC-20261209-card-review-spec-link): a tier 2 head of a card with no
    // approved SPEC is refused here, before the transaction writes anything.
    let gate = review_spec_gate(project, &ledger, card_id, holder, generation);
    if let Some(gate) = &gate {
        if let Some(why) = gate.refusal(&input::card_name(card_id)) {
            return Err(format!(
                "card review refused: {}: {why}; the card was not sent to review and the ledger \
                 is unchanged",
                input::card_name(card_id)
            ));
        }
    }
    let (moved, given_back, kept) =
        scope_return::review_keeping(&mut ledger, card_id, holder, generation, &keep).map_err(
            |e| match e {
                scope_return::ReviewKeepError::Workflow(w) => refusal("review", w),
                scope_return::ReviewKeepError::Scope(s) => s.to_string(),
            },
        )?;
    let mut answer = moved_json("review", &id, &moved);
    answer["given_back"] = json!(given_back);
    answer["kept"] = json!(kept);
    let mut warnings: Vec<String> = Vec::new();
    if let Some(gate) = &gate {
        answer["spec_gate"] = spec_link::gate_json(gate);
        warnings.extend(gate.mismatch.clone());
    }
    // The card now waits for its audit: its lease runs for a day, so the lane can still close or
    // reopen it when the verdict comes (SPEC-20261125-review-lease-hold REQ-1). This is a second
    // step after the review is recorded, not part of its transaction: when it fails the review
    // stands, and the answer says that the lease was not held instead of hiding it.
    match hold(&mut ledger, card_id, holder, generation) {
        Ok(held) => answer["reservation"] = reservation_json(&held),
        Err(e) => {
            warnings.push(format!(
                "{}: the review is recorded but the lease could not be held for the audit ({e}); \
                 the lease keeps the end it had, so renew it with `card renew {} --generation \
                 {generation}` before it ends",
                input::card_name(card_id),
                input::card_name(card_id)
            ));
        }
    }
    // The third step: one auditor for the card, by the candidate rule
    // (SPEC-20261209-auditor-auto-assign REQ-7). It never fails the review: a refusal to assign is
    // an answer (`auditor.reason`) and an error is one more warning. A head that lands on its
    // card-set check result (it states tier 0 or 1, changes no floor path, and its newest
    // card-set receipt routes it to land) gets no reviewer
    // (SPEC-20261212-low-tier-auto-landing REQ-5, REQ-6; SPEC-20261216-landing-ledger-rules
    // REQ-3). The assignment runs only when the two READY-note readers name the same head; a
    // disagreement assigns nothing and names both heads, so the leader assigns by hand.
    let (lands, review_head) = lands_on_check_result(project, home, card_id);
    let assigned = if lands {
        Ok(json!({"assigned": null, "reason": "below_tier_2"}))
    } else {
        match head_disagreement(project, home, card_id, review_head.as_deref()) {
            Ok(Some((route_head, range_head))) => Ok(json!({
                "assigned": null,
                "reason": "ready_head_disagreement",
                "route_head": route_head,
                "range_head": range_head,
            })),
            Ok(None) => auditor_candidates::auto_assign(project, home, card_id),
            Err(e) => Err(e),
        }
    };
    match assigned {
        Ok(assigned) => answer["auditor"] = assigned,
        Err(e) => {
            warnings.push(format!(
                "{}: the review is recorded but no auditor was assigned ({e}); the leader assigns \
                 one with `card assign`",
                input::card_name(card_id)
            ));
        }
    }
    // The heads that wait beside this one (SPEC-20261218-land-overlap-notice REQ-1, REQ-2, REQ-8):
    // advice only, so the leader sees a clash before the queue runs.
    answer["waiting_overlaps"] = waiting_overlaps_of(project, home, card_id);
    if !warnings.is_empty() {
        answer["warnings"] = json!(warnings);
    }
    Ok(answer)
}

/// The `waiting_overlaps` of a card sent to review: its head against the head of every other card
/// that waits in `review`, as [`overlap::head_pairs`] reads them. A pure read that never fails the
/// review: whatever cannot be read, or a card with no waiting head of its own, gives `[]`.
fn waiting_overlaps_of(project: &Path, home: &Path, card_id: i64) -> Value {
    let judge = || -> Result<Vec<Value>> {
        let tip = landed::tip_of(project, &landed::integration_branch(project)?)?;
        let waiting = land::queue::waiting_heads(project, home)?;
        let Some((_, own_name, own_head)) = waiting.iter().find(|(id, _, _)| *id == card_id) else {
            return Ok(Vec::new());
        };
        let others: Vec<(String, String)> = waiting
            .iter()
            .filter(|(id, _, _)| *id != card_id)
            .map(|(_, name, head)| (name.clone(), head.clone()))
            .collect();
        Ok(overlap::head_pairs(
            project,
            &tip,
            (own_name, own_head),
            &others,
        ))
    };
    json!(judge().unwrap_or_default())
}

/// Whether the newest READY head of the card is one the landing takes on its card-set check
/// result: its note states tier 0 or 1 and the floor of the paths it changes against the
/// integration tip stays below 2, and the head's newest card-set receipt routes it to land
/// ([`land::receipt::route`]; SPEC-20261216-landing-ledger-rules REQ-3 — a held route, receipt
/// missing, scan unreadable or a weakened test, keeps the automatic assignment). Whatever cannot
/// be read answers `false`, so the head keeps the reviewer `card review` assigned before. The
/// head the judgment read comes back beside it, so the assignment can check that its own
/// READY-note reader names the same head.
///
/// @cc:careful the route is asked with `on_tip: true`: the review judges the head as a landing
/// standing on the tip would, so even a head the integration tip already holds reads its receipt
/// here and can answer held.
fn lands_on_check_result(project: &Path, home: &Path, card_id: i64) -> (bool, Option<String>) {
    let judge = || -> Result<(bool, Option<String>)> {
        let id = ledger::command::project_id_of(project)?;
        let ledger = ledger::open_read_only(home, &id).map_err(|e| e.to_string())?;
        let conn = ledger.conn();
        let Some(head) = land::receipt::newest_ready_head(conn, card_id)? else {
            return Ok((false, None));
        };
        let Some(note) = land::receipt::ready_note_of(conn, card_id, &head)? else {
            return Ok((false, Some(head)));
        };
        let Some(stated) = crate::gate::parse_body_tier(&note).filter(|t| *t <= 1) else {
            return Ok((false, Some(head)));
        };
        let tip = landed::tip_of(project, &landed::integration_branch(project)?)?;
        if land::check::floor_tier(project, &tip, &head, stated)? >= 2 {
            return Ok((false, Some(head)));
        }
        // The review judges the head as a landing standing on the tip would (`on_tip`); a route
        // that answers anything but held leaves today's judgment standing.
        let route = land::receipt::route(&land::check::Input {
            project,
            conn,
            card_id,
            head: &head,
            verdict_head: &head,
            tip: &tip,
            on_tip: true,
            lander: None,
        });
        Ok((!matches!(route, land::receipt::Route::Held(_)), Some(head)))
    };
    judge().unwrap_or((false, None))
}

/// The disagreement REQ-3 of SPEC-20261216-landing-ledger-rules refuses to assign over: the
/// automatic assignment's own READY-note reader ([`auditor_candidates::ready_range`]) derives a
/// different head than the one the review path's route reader named. `Ok(None)` when both readers
/// name the same head, when either names none (the assignment's own answer says why then), or
/// when the review path read no READY head at all. A read that fails is the error, so no lane is
/// ever chosen over heads nobody compared.
///
/// @cc:careful no test pins this branch yet: it is kept safe rather than silent, so the
/// `ready_head_disagreement` answer and both head fields it names can move when a test pins it.
fn head_disagreement(
    project: &Path,
    home: &Path,
    card_id: i64,
    route_head: Option<&str>,
) -> Result<Option<(String, String)>> {
    let Some(route_head) = route_head else {
        return Ok(None);
    };
    let id = ledger::command::project_id_of(project)?;
    let ledger = ledger::open_read_only(home, &id).map_err(|e| e.to_string())?;
    let Some(range) = auditor_candidates::ready_range(project, ledger.conn(), card_id)? else {
        return Ok(None);
    };
    if range.head == route_head {
        return Ok(None);
    }
    Ok(Some((route_head.to_string(), range.head)))
}

/// The SPEC link gate for `card review`, or `None` when the review is not the caller's to make
/// (the card is not `active`, or the live reservation is not the caller's at `generation`): that
/// stays the transaction's own refusal. A reservation that names no branch, or a worktree that is
/// not a folder, is a gate that did not run, never a refusal.
fn review_spec_gate(
    project: &Path,
    ledger: &ledger::WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
) -> Option<spec_link::SpecGate> {
    let conn = ledger.conn();
    let state: String = conn
        .query_row(
            "SELECT state FROM card WHERE card_id = ?1",
            [card_id],
            |r| r.get(0),
        )
        .ok()?;
    let held = reservation::current(conn, card_id).ok()??;
    if state != "active" || held.holder != holder || held.generation != generation {
        return None;
    }
    let (kind, linked) = spec_link::kind_and_spec(conn, card_id).ok()??;
    let name = input::card_name(card_id);
    let (Some(worktree), Some(branch)) = (held.worktree.as_deref(), held.branch.as_deref()) else {
        return Some(spec_link::SpecGate::unchecked(
            "the reservation names no worktree and branch",
        ));
    };
    if !Path::new(worktree).is_dir() {
        return Some(spec_link::SpecGate::unchecked(format!(
            "the reserved worktree {worktree} is not a folder"
        )));
    }
    Some(match landed::tip_of(project, branch) {
        Ok(head) => spec_link::spec_gate(project, &name, &kind, linked.as_deref(), &head),
        Err(why) => spec_link::SpecGate::unchecked(format!(
            "the head of the reserved branch {branch} cannot be read: {why}"
        )),
    })
}

/// `card give-back C-n --path P…`: the holder gives paths of its reservation back; they are free
/// for any card at once. A path the reservation does not hold, a stale generation or another
/// session is refused and nothing is written. One `card.scope` event names the paths.
pub fn give_back(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
    paths: &[String],
) -> Result<Value> {
    let card_id = card_id("give-back", reference)?;
    let paths = checked_scope("give-back", paths)?;
    if paths.is_empty() {
        return Err("card give-back refused: give at least one --path".to_string());
    }
    let (id, mut ledger) = open_for_write(project, home)?;
    let given = scope_return::give_back(
        &mut ledger,
        card_id,
        holder,
        generation,
        &paths,
        "give-back",
    )
    .map_err(|e| e.to_string())?;
    Ok(json!({
        "action": "give-back", "project_id": id,
        "name": input::card_name(card_id), "card_id": card_id,
        "generation": generation, "holder": holder,
        "given_back": given.given_back, "from": given.from,
        "write_scope": given.reservation.write_scope,
        "reservation": reservation_json(&given.reservation),
        "events": 1, "writes": true,
    }))
}

/// The largest `--wait-secs` `card line-lease` accepts, in seconds. The wait is no longer used
/// (SPEC-20261125-card-no-file-locks): the option stays accepted so a caller keeps working.
pub const MAX_LEASE_WAIT_SECS: u64 = 600;
/// The `--wait-secs` `card line-lease` assumes without the option, in seconds (not used).
pub const DEFAULT_LEASE_WAIT_SECS: u64 = 60;

/// `card line-lease C-n --path P… [--wait-secs N] -- COMMAND…`: a short lease of a shared file in
/// which a card needs one line. The paths the reservation does not hold are added at once (another
/// card's reservation of them is no reason to wait or refuse), `command` runs with its standard output sent
/// to standard error (the answer stays one JSON envelope), and the added paths are given back
/// whatever the command's status was. A command that exits non-zero or cannot start is refused
/// with its status named, after the paths were given back.
#[allow(clippy::too_many_arguments)]
pub fn line_lease(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
    paths: &[String],
    wait_secs: Option<u64>,
    command: &[String],
) -> Result<Value> {
    use std::process::{Command, Stdio};
    use std::time::Instant;
    let card_id = card_id("line-lease", reference)?;
    let paths = checked_scope("line-lease", paths)?;
    if paths.is_empty() {
        return Err("card line-lease refused: give at least one --path".to_string());
    }
    let Some((program, args)) = command.split_first() else {
        return Err("card line-lease refused: give the command to run after `--`".to_string());
    };
    let wait = wait_secs.unwrap_or(DEFAULT_LEASE_WAIT_SECS);
    if wait > MAX_LEASE_WAIT_SECS {
        return Err(format!(
            "card line-lease refused: --wait-secs is 0 to {MAX_LEASE_WAIT_SECS}, not {wait}"
        ));
    }
    let started = Instant::now();
    let (id, mut ledger) = open_for_write(project, home)?;
    // Another card's reservation of the same path no longer makes a lease wait or refuse
    // (SPEC-20261125-card-no-file-locks); `--wait-secs` stays accepted and is not needed.
    let shared = take_scope::shared_files(project);
    let leased =
        scope_return::lease_take(&mut ledger, card_id, holder, generation, &paths, &shared)
            .map_err(|e| e.to_string())?;
    let waited_ms = started.elapsed().as_millis() as i64;
    // No handle is kept while the command runs: it may take a while and others write the ledger.
    drop(ledger);
    let outcome = Command::new(program)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .and_then(|child| child.wait_with_output());
    let status = match &outcome {
        Ok(out) => {
            use std::io::Write;
            let _ = std::io::stderr().write_all(&out.stdout);
            Ok(out.status)
        }
        Err(e) => Err(e.to_string()),
    };
    let mut ledger = open_for_write(project, home)
        .map_err(|e| {
            format!(
                "{e}; the command has already run, so do not run it again, and the lease of {} may still be in the reservation: `card give-back` frees it",
                leased.added.join(", ")
            )
        })?
        .1;
    let released =
        scope_return::lease_release(&mut ledger, card_id, holder, generation, &leased.added)
            .map_err(|e| {
                format!(
                "{e}; the lease of {} may still be in the reservation: `card give-back` frees it",
                leased.added.join(", ")
            )
            })?;
    match status {
        Err(why) => Err(format!(
            "card line-lease refused: could not start `{program}`: {why}; the paths were given back"
        )),
        Ok(status) if !status.success() => Err(format!(
            "card line-lease refused: the command ended with status {}; the paths were given back",
            status
                .code()
                .map_or_else(|| "none (a signal ended it)".to_string(), |c| c.to_string())
        )),
        Ok(_) => {
            let reservation = released
                .as_ref()
                .map(|g| g.reservation.clone())
                .unwrap_or(leased.reservation);
            Ok(json!({
                "action": "line-lease", "project_id": id,
                "name": input::card_name(card_id), "card_id": card_id,
                "generation": generation, "holder": holder,
                "paths": paths, "added": leased.added,
                "given_back": released.map(|g| g.given_back).unwrap_or_default(),
                "exit_code": 0, "waited_ms": waited_ms,
                "reservation": reservation_json(&reservation),
                "writes": !leased.added.is_empty(),
            }))
        }
    }
}

/// `card reopen C-n`: `review` becomes `active` again; the reservation stays.
pub fn reopen(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
) -> Result<Value> {
    let card_id = card_id("reopen", reference)?;
    let (id, mut ledger) = open_for_write(project, home)?;
    // A review without `--keep` gave every path back; the reopen brings the card's own scope
    // back, leaving out the shared files of the profile (SPEC-20261125-review-lease-hold REQ-5).
    let shared = take_scope::shared_files(project);
    let (moved, fill) = workflow::reopen_filling(&mut ledger, card_id, holder, generation, &shared)
        .map_err(|e| refusal("reopen", e))?;
    let mut answer = moved_json("reopen", &id, &moved);
    super::dispatch::add_scope_fill(&mut answer, fill.as_ref());
    Ok(answer)
}

/// `card done C-n`: `review` becomes `done` when a criterion is met, none is open, no verdict
/// holds one (SPEC-20261213-finish-verdict-holds) and a merged pull request is linked; the
/// reservation ends. A card that names a SPEC closes only while
/// that SPEC passes `spec check` and every one of its acceptance criteria has a `verify:`
/// command or a `manual:` check (card C-86 slice 2, [`spec_link::done_refusal`]).
pub fn done(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
) -> Result<Value> {
    let card_id = card_id("done", reference)?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let spec = spec_link::kind_and_spec(ledger.conn(), card_id)
        .map_err(|e| LedgerError::from(e).to_string())?
        .and_then(|(_, spec)| spec);
    if let Some(why) = spec_link::done_refusal(project, &input::card_name(card_id), spec.as_deref())
    {
        return Err(format!("card done refused: {why}; nothing was changed"));
    }
    let (landing, hint) = mflow_landing(&mut ledger, project, card_id)?;
    let contains = finish::hold_ancestry(project, ledger.conn(), card_id)?;
    let moved =
        workflow::done_with_ancestry(&mut ledger, card_id, holder, generation, landing, &contains)
            .map_err(|e| {
                let refused = refusal("done", e);
                // The hint explains the landing: it belongs on the landing-related refusal only
                // (the delta audit's N1) — a card refused for an open criterion or a missing
                // reservation reads its own reason, not the profile's.
                match (&hint, refused.contains("no merged pull request is linked")) {
                    (Some(h), true) => format!("{refused}; {h}"),
                    _ => refused,
                }
            })?;
    // The close wrote this card's cleanup request; the executor takes it, and every older pending
    // one, after the close and never undoes it (SPEC-20261123-cleanup-outbox REQ-12).
    let outbox =
        super::cleanup::run_pending(project, home, holder, &super::cleanup::Options::default());
    let mut answer = moved_json("done", &id, &moved);
    answer["cleanup_outbox"] = outbox;
    Ok(answer)
}

/// The NeXT-Flow landing evidence for `card done` (SPEC-20261120-card-done-mflow): when the
/// project's profile names the NeXT-Flow work_flow with an integration branch, the newest
/// `card.landed` event's head must be an ancestor of that branch's tip — checked here with
/// git, because the ledger never spawns commands. `None` for any other flow, which keeps the
/// merged-pull-request rule. The profile problem is never swallowed silently
/// (SPEC-20261121-mixed-profile-read): the second value is a hint for the merged-pull-request
/// refusal of a card with a landing on record whose profile could not be read, or was read but
/// does not name the NeXT-Flow work_flow with an integration branch: which profile, and why. A
/// project whose profile is only a stub (the card commands write one) keeps the old rule and
/// closes through a merged pull request.
fn mflow_landing(
    ledger: &mut ledger::WriteLedger,
    project: &Path,
    card_id: i64,
) -> Result<(Option<workflow::Landing>, Option<String>)> {
    let newest_head = |ledger: &mut ledger::WriteLedger| -> Option<String> {
        ledger
            .conn()
            .query_row(
                "SELECT json_extract(payload, '$.head') FROM event \
                 WHERE card_id = ?1 AND kind = 'card.landed' \
                 ORDER BY event_id DESC LIMIT 1",
                [card_id],
                |r| r.get(0),
            )
            .ok()
    };
    let profile_rel = crate::profile::read_rel(project);
    let recorded = |detail: String, ledger: &mut ledger::WriteLedger| -> Option<String> {
        newest_head(ledger).map(|_| {
            format!(
                "a local landing is recorded for this card, but {detail}, so the landing was not \
                 used"
            )
        })
    };
    let profile = match crate::profile::read_profile(project) {
        Ok((p, _)) => p,
        Err(e) if e == crate::profile::PROFILE_MISSING => return Ok((None, None)),
        Err(e) => {
            let hint = recorded(
                format!("the project profile {profile_rel} could not be read ({e})"),
                ledger,
            );
            return Ok((None, hint));
        }
    };
    let not_used = |why: String, ledger: &mut ledger::WriteLedger| -> Option<String> {
        recorded(
            format!(
                "the project profile {profile_rel} does not name the NeXT-Flow work_flow with an \
                 integration branch ({why})"
            ),
            ledger,
        )
    };
    let wf = match profile.work_flow {
        Some(w) if crate::profile::is_local_flow(&w.flow) => w,
        Some(w) => {
            let hint = not_used(format!("its work_flow is {}", w.flow), ledger);
            return Ok((None, hint));
        }
        None => {
            let hint = not_used("it has no work_flow".to_string(), ledger);
            return Ok((None, hint));
        }
    };
    let Some(branch) = wf.integration_branch else {
        let hint = not_used(
            "its NeXT-Flow work_flow has no integration_branch".to_string(),
            ledger,
        );
        return Ok((None, hint));
    };
    let head: Option<String> = newest_head(ledger);
    let Some(head) = head else {
        return Err(
            "card done refused: cannot close: no local landing is linked (`card landed` after \
             the merge); nothing was changed"
                .to_string(),
        );
    };
    let git_out = |args: &[&str]| -> Result<String> {
        let mut cmd = Command::new(crate::program::resolve("git"));
        cmd.arg("-C").arg(project).args(args);
        crate::identity::scrub_git_env(&mut cmd);
        let o = cmd
            .output()
            .map_err(|e| format!("card done refused: git could not run: {e}"))?;
        if !o.status.success() {
            return Err(format!(
                "card done refused: git {} failed: {}",
                args.first().unwrap_or(&"git"),
                String::from_utf8_lossy(&o.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let tip = git_out(&["rev-parse", "--verify", &branch])?;
    let mut cmd = Command::new(crate::program::resolve("git"));
    cmd.arg("-C")
        .arg(project)
        .args(["merge-base", "--is-ancestor", &head, &tip]);
    crate::identity::scrub_git_env(&mut cmd);
    let o = cmd
        .output()
        .map_err(|e| format!("card done refused: git could not run: {e}"))?;
    if !o.status.success() {
        return Err(format!(
            "card done refused: cannot close: the landed head is not contained in the \
             integration branch {branch}; nothing was changed"
        ));
    }
    Ok((Some(workflow::Landing { head, tip }), None))
}

/// `card landed C-n --head <sha>`: record that this card's head landed on the local
/// integration branch (NeXT-Flow, SPEC-20261120-card-done-mflow). The card must be in `review`;
/// one `card.landed` event names the head and the by, with the writing session as the actor.
pub fn landed(project: &Path, home: &Path, reference: &str, head: &str, by: &str) -> Result<Value> {
    let card_id = card_id("landed", reference)?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let session = std::env::var("CLAUDE_CODE_SESSION_ID")
        .or_else(|_| std::env::var("CODEX_THREAD_ID"))
        .ok();
    workflow::land(&mut ledger, card_id, head, by, session.as_deref())
        .map_err(|e| format!("card landed refused: {e}"))?;
    Ok(json!({
        "action": "landed", "project_id": id,
        "card": input::card_name(card_id), "writes": true,
    }))
}

/// The card number of `reference` (`C-12`, or `#3066` as the source number the card was imported
/// with). A source number that names no card or several is refused naming the card instead.
fn card_or_source(ledger: &ledger::WriteLedger, action: &str, reference: &str) -> Result<i64> {
    match input::parse_ref(reference).map_err(|e| format!("card {action} refused: {e}"))? {
        CardRef::Id(n) => Ok(n),
        CardRef::SourceNumber(n) => {
            let sql_err = |e: rusqlite::Error| LedgerError::from(e).to_string();
            let mut stmt = ledger
                .conn()
                .prepare("SELECT card_id FROM card WHERE source_number = ?1 ORDER BY card_id")
                .map_err(sql_err)?;
            let ids: Vec<i64> = stmt
                .query_map([n], |r| r.get(0))
                .map_err(sql_err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(sql_err)?;
            match ids.as_slice() {
                [one] => Ok(*one),
                _ => Err(format!(
                    "card {action} refused: #{n} names {} cards; name the card instead",
                    ids.len()
                )),
            }
        }
    }
}

/// The session id of the caller, when the host gives one.
fn caller_session() -> Option<String> {
    std::env::var("CLAUDE_CODE_SESSION_ID")
        .or_else(|_| std::env::var("CODEX_THREAD_ID"))
        .ok()
}

/// `card withdraw C-n`: the card moves to `hold` and one `card.withdraw` event records the reason
/// and the by. A `draft` or `ready` card nobody holds, or an `active` or `review` card nobody
/// holds, is withdrawn by anyone; a card whose `held` lease ended is withdrawn only `--by
/// leader`, which ends that reservation (SPEC-20261124-card-fold-stale). A live lease is refused.
pub fn withdraw(
    project: &Path,
    home: &Path,
    reference: &str,
    reason: &str,
    by: &str,
) -> Result<Value> {
    input::parse_ref(reference).map_err(|e| format!("card withdraw refused: {e}"))?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let card_id = card_or_source(&ledger, "withdraw", reference)?;
    close::withdraw(
        &mut ledger,
        card_id,
        reason,
        by,
        caller_session().as_deref(),
    )
    .map_err(|e| format!("card withdraw refused: {e}"))?;
    Ok(json!({
        "action": "withdraw", "project_id": id,
        "card": input::card_name(card_id), "state": "hold",
        "writes": true,
    }))
}

/// `card hold C-n --category <c> --reason <t> --by <name>`: one `card.hold` event on a `draft`
/// or `ready` card nobody holds (SPEC-20261121-card-hold-gate). `card next` then skips the card
/// and `card take` refuses it until a person runs `card unhold`.
pub fn hold(
    project: &Path,
    home: &Path,
    reference: &str,
    category: &str,
    reason: &str,
    by: &str,
) -> Result<Value> {
    input::parse_ref(reference).map_err(|e| format!("card hold refused: {e}"))?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let card_id = card_or_source(&ledger, "hold", reference)?;
    workflow::hold(
        &mut ledger,
        card_id,
        category,
        reason,
        by,
        caller_session().as_deref(),
    )
    .map_err(|e| format!("card hold refused: {e}"))?;
    Ok(json!({
        "action": "hold", "project_id": id, "card": input::card_name(card_id),
        "category": category, "events": 1, "writes": true,
    }))
}

/// `card unhold C-n --reason <t> --by <name>`: one `card.unhold` event that lifts the HOLD in
/// force. This command is the only writer of that event.
pub fn unhold(
    project: &Path,
    home: &Path,
    reference: &str,
    reason: &str,
    by: &str,
) -> Result<Value> {
    input::parse_ref(reference).map_err(|e| format!("card unhold refused: {e}"))?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let card_id = card_or_source(&ledger, "unhold", reference)?;
    workflow::unhold(
        &mut ledger,
        card_id,
        reason,
        by,
        caller_session().as_deref(),
    )
    .map_err(|e| format!("card unhold refused: {e}"))?;
    Ok(json!({
        "action": "unhold", "project_id": id, "card": input::card_name(card_id),
        "events": 1, "writes": true,
    }))
}

/// `card prereq C-n --needs C-m --by <name>`: C-n waits for C-m, one active `blocks` link from
/// C-m to C-n. A second call changes nothing (`created: false`). With `remove` the link is
/// retired instead (`removed: true`, or `removed: false` when no active link exists and nothing
/// is written); a loop of any length is refused when a link is added.
pub fn prereq(
    project: &Path,
    home: &Path,
    reference: &str,
    needs: &str,
    by: &str,
    remove: bool,
) -> Result<Value> {
    input::parse_ref(reference).map_err(|e| format!("card prereq refused: {e}"))?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let card_id = card_or_source(&ledger, "prereq", reference)?;
    let needs_id = card_or_source(&ledger, "prereq", needs)?;
    if remove {
        let removed = workflow::retire_prerequisite(
            &mut ledger,
            card_id,
            needs_id,
            by,
            caller_session().as_deref(),
        )
        .map_err(|e| format!("card prereq refused: {e}"))?;
        return Ok(json!({
            "action": "prereq", "project_id": id, "card": input::card_name(card_id),
            "needs": input::card_name(needs_id), "removed": removed,
            "events": u8::from(removed), "writes": removed,
        }));
    }
    let created = workflow::add_prerequisite(
        &mut ledger,
        card_id,
        needs_id,
        by,
        caller_session().as_deref(),
    )
    .map_err(|e| format!("card prereq refused: {e}"))?;
    Ok(json!({
        "action": "prereq", "project_id": id, "card": input::card_name(card_id),
        "needs": input::card_name(needs_id), "created": created,
        "events": u8::from(created), "writes": created,
    }))
}

/// `card fold C-n --into C-m`: the card moves to `hold` with one `card.fold` event and one
/// `relates` link to C-m; its notes, criteria and links stay readable, `card next` never offers
/// it and `card take` refuses it naming C-m. The same cards may be folded as withdrawn, under
/// the same leader rule for a lapsed lease.
pub fn fold(
    project: &Path,
    home: &Path,
    reference: &str,
    into: &str,
    reason: &str,
    by: &str,
) -> Result<Value> {
    input::parse_ref(reference).map_err(|e| format!("card fold refused: {e}"))?;
    let target = card_id("fold", into)?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let card_id = card_or_source(&ledger, "fold", reference)?;
    close::fold(
        &mut ledger,
        card_id,
        target,
        reason,
        by,
        caller_session().as_deref(),
    )
    .map_err(|e| format!("card fold refused: {e}"))?;
    Ok(json!({
        "action": "fold", "project_id": id,
        "card": input::card_name(card_id), "into": input::card_name(target),
        "state": "hold", "writes": true,
    }))
}

/// `card renew C-n`: the lease ends `lease_secs` from now, never earlier than it already did.
pub fn renew(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
    lease_secs: Option<i64>,
) -> Result<Value> {
    let card_id = card_id("renew", reference)?;
    let (id, mut ledger) = open_for_write(project, home)?;
    let r = reservation::renew(
        &mut ledger,
        card_id,
        holder,
        generation,
        lease_secs.unwrap_or(DEFAULT_LEASE_SECS),
    )
    .map_err(|e| e.to_string())?;
    Ok(json!({
        "action": "renew", "project_id": id, "reservation": reservation_json(&r),
        "events": 1, "writes": true,
    }))
}

/// A path as `card check` accepts it, the way `card add --scope` reads a scope entry: relative
/// to the repository, written with `/`, one line, no blank at either end, not empty. The check
/// is on the text of the path: a symbolic link on disk is not followed.
fn check_path(path: &str) -> Result<()> {
    let bad = |why: &str| {
        Err(format!(
            "card check refused: --path {why} (`{}`)",
            input::echo(path)
        ))
    };
    if path.trim().is_empty() {
        bad("is empty")
    } else if path != path.trim() {
        bad("starts or ends with a blank")
    } else if path.contains('\\') {
        bad("must be written with `/`, not `\\`")
    } else if path.starts_with('/') {
        bad("must be relative to the repository")
    } else if path.chars().any(char::is_control) {
        bad("must be one line")
    } else {
        Ok(())
    }
}

/// `card check C-n --path P`: whether this session, at this generation, may write each path:
/// the fence (`fence_check`: current generation, this holder, a live lease) and the
/// reservation's write scope. Reads only; nothing is recorded.
pub fn check(
    project: &Path,
    home: &Path,
    reference: &str,
    holder: &str,
    generation: i64,
    paths: &[String],
) -> Result<Value> {
    let card_id = card_id("check", reference)?;
    if paths.is_empty() {
        return Err("card check refused: name at least one --path".to_string());
    }
    for path in paths {
        check_path(path)?;
    }
    let id = ledger::command::project_id_of(project)?;
    let ledger = ledger::open_read_only(home, &id).map_err(|e| match e {
        LedgerError::Absent => ABSENT_HINT.to_string(),
        other => other.to_string(),
    })?;
    reservation::fence_check(&ledger, card_id, holder, generation).map_err(|e| e.to_string())?;
    let held = reservation::current(ledger.conn(), card_id)
        .map_err(|e| e.to_string())?
        .ok_or("reservation conflict in card: the card has no reservation")?;
    let mut covered = Vec::with_capacity(paths.len());
    let mut overlaps: Vec<Value> = Vec::new();
    let now: i64 = ledger
        .conn()
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    for path in paths {
        match workflow::covering_pattern(&held, path) {
            Some(pattern) => {
                covered.push(json!({"path": path, "pattern": pattern}));
                // Another card's reservation of the same path allows nothing less
                // (SPEC-20261125-card-no-file-locks): it is named so the writer can plan the merge.
                for (other, theirs, holder) in
                    reservation::overlaps_on_path(ledger.conn(), now, card_id, path)
                        .map_err(|e| e.to_string())?
                {
                    overlaps.push(json!({
                        "path": path, "card": input::card_name(other),
                        "pattern": theirs, "holder": holder,
                    }));
                }
            }
            None => {
                let mut refusal = format!(
                    "reservation conflict in write scope: `{}` is not under what C-{card_id} reserved ({})",
                    input::echo(path),
                    held.write_scope.join(", ")
                );
                // SPEC-20261217-session-registry-cleanup REQ-12 (D-5): the open cards whose
                // reservation covers the path are named, so the writer knows who holds it
                // before asking to widen.
                let covers = reservation::overlaps_on_path(ledger.conn(), now, card_id, path)
                    .map_err(|e| e.to_string())?;
                if !covers.is_empty() {
                    let named = covers
                        .iter()
                        .map(|(other, pattern, holder)| {
                            format!("C-{other} covers it with `{pattern}` (held by `{holder}`)")
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    refusal.push_str(&format!("; {named}"));
                }
                // A shared file of the profile is written in short, never reserved whole
                // (SPEC-20261124-shared-files-profile): the refusal ends with the way to write it.
                let shared = take_scope::shared_files(project);
                if take_scope::shared_overlap(&shared, path).is_some() {
                    refusal.push_str(&format!(
                        "; a shared file is written in short with: card line-lease C-{card_id} \
                         --generation {generation} --path {path}"
                    ));
                } else {
                    // SPEC-20261206-dead-session-blockers REQ-10: a held card's scope only grows,
                    // so the command keeps every current pattern and adds the path.
                    let kept: String = held
                        .write_scope
                        .iter()
                        .map(|s| format!("--scope {s} "))
                        .collect();
                    refusal.push_str(&format!(
                        "; to widen it run: card scope C-{card_id} --generation {generation} \
                         --by <your name> --reason <why> {kept}--scope {path}\n\
                         You may widen it yourself when no other open card's scope covers the \
                         path and the path is neither a shared file nor under the tier 2 floor \
                         list; say so in --reason. Otherwise ask the leader with a LANE-BLOCKED \
                         note."
                    ));
                }
                return Err(refusal);
            }
        }
    }
    Ok(json!({
        "action": "check", "project_id": id,
        "name": input::card_name(card_id), "card_id": card_id,
        "holder": held.holder, "generation": held.generation,
        "lease_until": held.lease_until, "write_scope": held.write_scope,
        "allowed": true, "paths": covered, "overlaps": overlaps, "writes": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_path_is_relative_one_line_and_not_empty() {
        for good in ["src/a.rs", "a", "./src/a.rs", "src/../a", "with space/a"] {
            assert!(check_path(good).is_ok(), "{good:?}");
        }
        for bad in [
            "",
            " ",
            "/abs",
            "/",
            "a\nb",
            "a\0b",
            "a\tb",
            "a\\b",
            "C:\\a",
            " a",
            "a ",
            "\\\\host\\a",
        ] {
            let err = check_path(bad).unwrap_err();
            assert!(err.starts_with("card check refused: "), "{err}");
        }
    }

    #[test]
    fn a_rejected_value_is_a_refusal_of_the_action_and_other_errors_keep_their_words() {
        assert_eq!(
            refusal(
                "note",
                WorkflowError::InvalidInput("the note text is empty".into())
            ),
            "card note refused: the note text is empty"
        );
        assert_eq!(
            refusal("done", WorkflowError::CardNotFound(4)),
            "card not found: C-4"
        );
    }
}

#[cfg(test)]
mod note_text_tests {
    use super::*;

    fn read(bytes: &[u8]) -> Result<Vec<u8>> {
        read_note_text(bytes)
    }

    #[test]
    fn the_limit_is_on_the_text_without_its_trailing_blanks() {
        let max = workflow::MAX_NOTE_BYTES;
        assert_eq!(read(b"").unwrap(), b"");
        assert_eq!(read(b" \n\t\r\n").unwrap(), b"");
        assert_eq!(read(b"a\n\n b \n").unwrap(), b"a\n\n b");
        let mut edge = vec![b'a'; max];
        assert_eq!(read(&edge).unwrap().len(), max);
        edge.extend(vec![b'\n'; 3 * max]);
        assert_eq!(
            read(&edge).unwrap().len(),
            max,
            "blanks after the text do not count"
        );
        let over = vec![b'a'; max + 1];
        assert!(read(&over).unwrap_err().starts_with("card note refused: "));
        // Blanks inside the text count: the last byte is the one that does not fit.
        let mut inside = vec![b'a'; max - 2];
        inside.extend_from_slice(b"\n\nb");
        assert!(read(&inside).is_err());
        let mut fits = vec![b'a'; max - 3];
        fits.extend_from_slice(b"\n\nb");
        assert_eq!(read(&fits).unwrap().len(), max);
        // Text after more blanks than the limit is not dropped in silence.
        let mut late = b"a".to_vec();
        late.extend(vec![b' '; 2 * max]);
        late.push(b'b');
        assert!(read(&late).is_err());
    }
}
