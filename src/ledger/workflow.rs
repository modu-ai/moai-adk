//! The work on a card after it is taken (card C-53 S1): which card comes next, notes, the
//! state of an acceptance criterion, the pull request link, `active -> review`, `review -> done`
//! and the write-boundary predicate. The reservation rules stay in [`super::reservation`]; this
//! module is the SQL of the finish path and nothing else.
//!
//! - [`next`] only reads: the cards a holder holds, the `ready` cards it could take (priority,
//!   then number) and every card it cannot take, with the reason.
//! - [`add_note`] appends one note. Notes are not fenced: a decision is answered by someone who
//!   does not hold the card. Every note gets a `ref` that is unique on its card, and its event
//!   records the session that wrote it next to the author it is signed with.
//! - [`add_criteria_as`] (and [`add_criteria`], the call without a session) appends criteria to a
//!   card that exists (card C-108). It is not fenced either: a criterion changes nothing a lane may
//!   write, and a card nobody holds (a migrated Issue card) must be able to get one. A `done` card
//!   is refused. Its event records the session that added the criteria next to the author it is
//!   signed with (`null` without one, card C-125), and the total it answers is the card's row
//!   count.
//! - [`reopen`] is `review -> active` for the holder, the way back after a failed review.
//! - [`set_criterion`], [`link_pr`], [`review`] and [`done`] are fenced writers: they accept only
//!   the current generation of the offered holder, and a refusal is recorded as a
//!   `fence_reject` event like every other fenced call. [`set_criterion`] and [`review`] need a
//!   live lease; [`link_pr`] and [`done`] do not, like `release`: a pull request can be merged
//!   after the lease ended, and nothing reclaims a card yet.
//! - [`done`] checks what the schema's `card_done_guard` checks, in the same order and with the
//!   same sentences, before it writes; the trigger stays the last word.
//! - [`finish`] closes a `ready`, `active` or `review` card in one write transaction that is not
//!   fenced: every check comes before its first write, so a refusal leaves every table as it was
//!   (a fenced refusal commits a `fence_reject` event). [`finish_gate`] is its reservation rule
//!   as a pure function; [`landing_facts`] reads what the ledger records about landings.
//!
//! The schema is not changed here. The state of a pull request is a value the caller passes in:
//! nothing in this module reads a code host.

use super::reservation::{self, FenceError, Reservation};
use super::{LedgerError, WriteLedger};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// The kinds a note can have (the schema's list).
pub const NOTE_KINDS: [&str; 4] = ["decision", "report", "observation", "comment"];
/// Largest note body, in bytes (1 MiB, the limit of a card body).
pub const MAX_NOTE_BYTES: usize = 1_048_576;
/// Longest note `ref`, evidence reference or withdrawal reason, in characters.
pub const MAX_LINE_CHARS: usize = 500;
/// Longest note author, in characters.
pub const MAX_AUTHOR_CHARS: usize = 200;
/// Longest report path [`finish`] stores (the resolved form of a path typed in at most
/// [`MAX_LINE_CHARS`] characters), in characters.
pub const MAX_STORED_PATH_CHARS: usize = 4096;

/// Why a call of this module did not do what was asked. [`WorkflowError::code`] is the stable
/// word; `Display` keeps the prefixes `contract::classify` reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowError {
    /// A value is out of its limits or malformed. Nothing was read or written.
    InvalidInput(String),
    CardNotFound(i64),
    /// The caller is not the current holder at the current generation (or the lease ended).
    Fence(FenceError),
    /// The card has no criterion with this number.
    CriterionNotFound {
        card_id: i64,
        seq: i64,
    },
    /// The card already has a note with this `ref`.
    DuplicateRef {
        card_id: i64,
        reference: String,
    },
    /// The card is not in the state the action starts from.
    WrongState {
        card_id: i64,
        state: String,
        needs: &'static str,
        action: &'static str,
    },
    /// `card landed` was refused for the card's state or, on a `ready` card, for the PASS the
    /// record needs (SPEC-20261125-card-ready-pass-landing-path); `code` is `wrong_state` or
    /// `landing_refused` and `why` is the sentence after "card conflict in state:".
    LandingRefused {
        code: &'static str,
        why: String,
    },
    /// `done` was refused by one of the three closing rules; the text is the schema's own.
    NotClosable(String),
    /// The card is `done`: a closed card keeps the criteria it had.
    Closed {
        card_id: i64,
    },
    /// The card's link to this pull request was retired; it is not made live again.
    LinkRetired {
        card_id: i64,
        target: String,
    },
    /// `finish` was refused by one of its own rules (criteria, evidence); the text names it.
    FinishRefused(String),
    /// `finish` found another session's reservation whose lease has not ended.
    FinishHeld {
        card_id: i64,
        holder: String,
        generation: i64,
        lease_until: i64,
        now: i64,
    },
    /// A close found criteria a reviewer's verdict still holds
    /// (SPEC-20261213-finish-verdict-holds); the text names each hold. It shares the code
    /// `finish_held` with [`WorkflowError::FinishHeld`].
    VerdictHeld(String),
    /// The ledger itself failed (busy, unavailable, constraint ...).
    Ledger(LedgerError),
}

impl WorkflowError {
    pub fn code(&self) -> &'static str {
        match self {
            WorkflowError::InvalidInput(_) => "invalid_input",
            WorkflowError::CardNotFound(_) => "card_not_found",
            WorkflowError::Fence(e) => e.code(),
            WorkflowError::CriterionNotFound { .. } => "criterion_not_found",
            WorkflowError::DuplicateRef { .. } => "duplicate_ref",
            WorkflowError::WrongState { .. } => "wrong_state",
            WorkflowError::LandingRefused { code, .. } => code,
            WorkflowError::NotClosable(_) => "not_closable",
            WorkflowError::Closed { .. } => "closed",
            WorkflowError::LinkRetired { .. } => "link_retired",
            WorkflowError::FinishRefused(_) => "finish_refused",
            WorkflowError::FinishHeld { .. } | WorkflowError::VerdictHeld(_) => "finish_held",
            WorkflowError::Ledger(e) => e.code(),
        }
    }
}

impl std::fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkflowError::InvalidInput(why) => write!(f, "invalid card input: {why}"),
            WorkflowError::CardNotFound(id) => write!(f, "card not found: C-{id}"),
            WorkflowError::Fence(e) => e.fmt(f),
            WorkflowError::CriterionNotFound { card_id, seq } => {
                write!(f, "criterion not found: C-{card_id} has no criterion {seq}")
            }
            WorkflowError::DuplicateRef { card_id, reference } => write!(
                f,
                "card conflict in note ref: C-{card_id} already has a note with ref {reference:?}"
            ),
            WorkflowError::WrongState {
                card_id,
                state,
                needs,
                action,
            } => write!(
                f,
                "card conflict in state: C-{card_id} is `{state}`; only a `{needs}` card can be {action}"
            ),
            WorkflowError::LandingRefused { why, .. } => {
                write!(f, "card conflict in state: {why}; nothing was written")
            }
            WorkflowError::NotClosable(why) => write!(f, "card done refused: {why}"),
            WorkflowError::Closed { card_id } => write!(
                f,
                "card conflict in state: C-{card_id} is `done`; a closed card keeps the criteria it had"
            ),
            WorkflowError::LinkRetired { card_id, target } => write!(
                f,
                "card conflict in pr link: C-{card_id}'s link to {target} is retired; a retired link is not linked again"
            ),
            WorkflowError::FinishRefused(why) => write!(f, "card finish refused: {why}"),
            WorkflowError::FinishHeld {
                card_id,
                holder,
                generation,
                lease_until,
                now,
            } => write!(
                f,
                "reservation conflict in card: C-{card_id} is held by {holder} at generation {generation} until {lease_until} (now {now}); finish needs your own or an ended lease"
            ),
            WorkflowError::VerdictHeld(holds) => {
                write!(f, "card conflict in state: finish_held: {holds}")
            }
            WorkflowError::Ledger(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for WorkflowError {}

impl From<LedgerError> for WorkflowError {
    fn from(e: LedgerError) -> Self {
        WorkflowError::Ledger(e)
    }
}

impl From<FenceError> for WorkflowError {
    fn from(e: FenceError) -> Self {
        match e {
            FenceError::Ledger(inner) => WorkflowError::Ledger(inner),
            FenceError::CardNotFound(id) => WorkflowError::CardNotFound(id),
            other => WorkflowError::Fence(other),
        }
    }
}

// ---- next --------------------------------------------------------------------------------------

/// A card the holder holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mine {
    pub reservation: Reservation,
    pub title: String,
    pub state: String,
    pub priority: String,
    /// Whether the lease has not ended (DB clock).
    pub lease_live: bool,
}

/// A `ready` card the holder could take now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub card_id: i64,
    pub title: String,
    pub kind: String,
    pub priority: String,
    pub write_scope: Vec<String>,
    /// Set when `write_scope` is not the card's own but what a take would fill it with
    /// (`spec` or `last_reservation`); `None` for a card that has its own scope.
    pub scope_source: Option<&'static str>,
}

/// What a take would fill an empty scope with, by card: the scope and where it came from.
pub type ScopeFill<'a> = &'a dyn Fn(i64) -> Option<(Vec<String>, &'static str)>;

/// Why a card is not offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// Another holder has a reservation on it.
    Held {
        holder: String,
        generation: i64,
        lease_until: i64,
    },
    /// It has no write scope, and a reservation needs one.
    EmptyScope,
    /// It is in `review` and nobody holds it, so nobody can close or reopen it.
    ReviewNoHolder,
    /// It has no criterion that counts ([`counted_criteria`] is 0), so `take` refuses it
    /// (SPEC-20261124-card-next-skips-no-criteria).
    NoCriteria,
    /// A `card.hold` event is in force on it (SPEC-20261121-card-hold-gate): only a person's
    /// `card.unhold` lifts it.
    Hold { category: String, reason: String },
    /// It needs cards that are not done: an active `blocks` link comes in from each of them.
    Prerequisite { cards: Vec<i64> },
}

impl SkipReason {
    pub fn code(&self) -> &'static str {
        match self {
            SkipReason::Held { .. } => "held",
            SkipReason::EmptyScope => "empty_scope",
            SkipReason::ReviewNoHolder => "review_no_holder",
            SkipReason::NoCriteria => "no_criteria",
            SkipReason::Hold { .. } => "hold",
            SkipReason::Prerequisite { .. } => "prerequisite",
        }
    }
}

/// How many criterion rows of the card count: the rows whose status is not `withdrawn`. A card
/// with 0 can never be closed, so `card take` refuses it and `card next` skips it; both ask this
/// one function, so the two cannot drift apart (SPEC-20261124-card-next-skips-no-criteria).
pub fn counted_criteria(conn: &Connection, card_id: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT count(*) FROM card_ac WHERE card_id = ?1 AND status <> 'withdrawn'",
        [card_id],
        |r| r.get(0),
    )
}

/// A card that is not offered, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub card_id: i64,
    pub title: String,
    pub state: String,
    pub priority: String,
    pub reason: SkipReason,
}

/// What [`next`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    /// The DB clock of the read.
    pub now: i64,
    pub mine: Vec<Mine>,
    pub ready: Vec<Candidate>,
    pub skipped: Vec<Skipped>,
}

/// The cards `holder` holds, then the `ready` cards it could take (priority, then number), then
/// the cards it cannot take. Read-only; `holder` is `None` for a caller without a session id,
/// who holds nothing.
pub fn next(conn: &Connection, holder: Option<&str>) -> Result<Next, LedgerError> {
    next_filled(conn, holder, &|_| None)
}

/// [`next`], where a `ready` card with an empty scope is offered when `fill` names the scope a
/// take would give it (SPEC-20261123-take-scope-stored). The filled scope goes through the same
/// overlap check as an own scope, and nothing is written. A card `fill` gives nothing for stays
/// skipped as `empty_scope`.
pub fn next_filled(
    conn: &Connection,
    holder: Option<&str>,
    fill: ScopeFill<'_>,
) -> Result<Next, LedgerError> {
    let now: i64 = conn.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    let mut stmt = conn.prepare(
        "SELECT card_id, title, kind, state, priority, write_scope FROM card \
         WHERE state <> 'done' ORDER BY priority, card_id",
    )?;
    let cards: Vec<(i64, String, String, String, String, String)> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut out = Next {
        now,
        mine: Vec::new(),
        ready: Vec::new(),
        skipped: Vec::new(),
    };
    for (card_id, title, kind, state, priority, write_scope) in cards {
        if let Some(held) = reservation::current(conn, card_id)? {
            if holder == Some(held.holder.as_str()) {
                out.mine.push(Mine {
                    lease_live: held.lease_until > now,
                    reservation: held,
                    title,
                    state,
                    priority,
                });
            } else {
                out.skipped.push(Skipped {
                    card_id,
                    title,
                    state,
                    priority,
                    reason: SkipReason::Held {
                        holder: held.holder,
                        generation: held.generation,
                        lease_until: held.lease_until,
                    },
                });
            }
            continue;
        }
        if state == "review" {
            // Nobody can close or reopen it: `review`, `done` and `reopen` all need the holder.
            out.skipped.push(Skipped {
                card_id,
                title,
                state,
                priority,
                reason: SkipReason::ReviewNoHolder,
            });
            continue;
        }
        if state != "ready" {
            continue;
        }
        // A HOLD or an unfinished prerequisite comes before every scope reason: `take` refuses
        // the card for them too, and both ask the same two functions
        // (SPEC-20261121-card-hold-gate).
        let not_offered = match current_hold(conn, card_id)? {
            Some(hold) => Some(SkipReason::Hold {
                category: hold.category,
                reason: hold.reason,
            }),
            None => {
                let cards = unfinished_prerequisites(conn, card_id)?;
                (!cards.is_empty()).then_some(SkipReason::Prerequisite { cards })
            }
        };
        if let Some(reason) = not_offered {
            out.skipped.push(Skipped {
                card_id,
                title,
                state,
                priority,
                reason,
            });
            continue;
        }
        // A scope that is not a list of strings is no scope: `take` could not use it either.
        let mut scope: Vec<String> = serde_json::from_str(&write_scope).unwrap_or_default();
        let mut scope_source = None;
        if scope.is_empty() {
            if let Some((filled, source)) = fill(card_id) {
                scope = filled;
                scope_source = Some(source);
            }
        }
        // A scope that overlaps another card's reservation is no reason to skip a card
        // (SPEC-20261125-card-no-file-locks); `take` answers the overlap.
        let mut reason = if scope.is_empty() {
            Some(SkipReason::EmptyScope)
        } else {
            None
        };
        // A card `take` would refuse for want of a criterion is not offered. The check comes after
        // the reasons above, so a card they skip keeps its reason.
        if reason.is_none() && counted_criteria(conn, card_id)? == 0 {
            reason = Some(SkipReason::NoCriteria);
        }
        match reason {
            Some(reason) => out.skipped.push(Skipped {
                card_id,
                title,
                state,
                priority,
                reason,
            }),
            None => out.ready.push(Candidate {
                card_id,
                title,
                kind,
                priority,
                write_scope: scope,
                scope_source,
            }),
        }
    }
    Ok(out)
}

// ---- notes -------------------------------------------------------------------------------------

/// One stored note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub note_id: i64,
    pub card_id: i64,
    pub kind: String,
    pub author: String,
    pub reference: String,
    pub created_at: i64,
    pub bytes: usize,
}

/// Appends one note to the card, with a `card.note` event. `reference` names the note on its
/// card; without one a random one is made (`note:<card>:<32 hex digits>`). `author` is the name
/// the note is signed with and `session` the id of the session that writes it (`None` for a
/// caller without one): the event keeps both, so a note signed `leader` still says which
/// session wrote it.
pub fn add_note(
    w: &mut WriteLedger,
    card_id: i64,
    kind: &str,
    author: &str,
    session: Option<&str>,
    body: &str,
    reference: Option<&str>,
) -> Result<Note, WorkflowError> {
    write_note(w, card_id, kind, author, session, body, reference, false)
}

/// [`add_note`] for a `withdraw-criteria:` note that `card note` took from the live leader
/// session: the `card.note` event of the same transaction records that it passed that check, and
/// a marker line releases a hold only with that record (SPEC-20261226-landed-card-close REQ-8).
pub fn add_leader_checked_note(
    w: &mut WriteLedger,
    card_id: i64,
    kind: &str,
    author: &str,
    session: Option<&str>,
    body: &str,
    reference: Option<&str>,
) -> Result<Note, WorkflowError> {
    write_note(w, card_id, kind, author, session, body, reference, true)
}

#[allow(clippy::too_many_arguments)]
fn write_note(
    w: &mut WriteLedger,
    card_id: i64,
    kind: &str,
    author: &str,
    session: Option<&str>,
    body: &str,
    reference: Option<&str>,
    leader_checked: bool,
) -> Result<Note, WorkflowError> {
    let invalid = WorkflowError::InvalidInput;
    if !NOTE_KINDS.contains(&kind) {
        return Err(invalid(format!(
            "the note kind is one of {}",
            NOTE_KINDS.join(", ")
        )));
    }
    one_line("the note author", author, MAX_AUTHOR_CHARS).map_err(invalid)?;
    if let Some(session) = session {
        one_line("the session id", session, MAX_AUTHOR_CHARS).map_err(invalid)?;
    }
    if body.trim().is_empty() {
        return Err(invalid("the note text is empty".into()));
    }
    if body.contains('\0') {
        return Err(invalid("the note text contains a NUL character".into()));
    }
    // C-68 AC-3: Windows line endings become line feeds, so a note written on one system is
    // stored one way; a carriage return that is not part of a line ending is judged below.
    let body = &body.replace("\r\n", "\n");
    // A note is shown on terminals and written out by `card export`: an escape sequence or a
    // carriage return could repaint what a reader sees. Tabs and line breaks are text.
    if body.contains('\r') {
        return Err(invalid(
            "the note text contains a control character: a carriage return outside a line \
             ending; normalise Windows line endings"
                .into(),
        ));
    }
    if body
        .chars()
        .any(|c| c.is_control() && c != '\t' && c != '\n')
    {
        return Err(invalid(
            "the note text contains a control character; only tabs and line breaks are kept".into(),
        ));
    }
    if body.chars().any(is_directional) {
        return Err(invalid(
            "the note text contains a directional or formatting character \
             (U+2028–U+202E, U+2066–U+2069); take it out"
                .into(),
        ));
    }
    if body.len() > MAX_NOTE_BYTES {
        return Err(invalid(format!(
            "the note text is {} bytes, at most {MAX_NOTE_BYTES}",
            body.len()
        )));
    }
    if let Some(r) = reference {
        one_line("the note ref", r, MAX_LINE_CHARS).map_err(invalid)?;
    }
    w.with_write_tx(|tx, now| {
        if !card_exists(tx, card_id)? {
            return Ok(Err(WorkflowError::CardNotFound(card_id)));
        }
        let reference: String = match reference {
            Some(r) => {
                let taken: i64 = tx.query_row(
                    "SELECT count(*) FROM card_note WHERE card_id = ?1 AND ref = ?2",
                    params![card_id, r],
                    |row| row.get(0),
                )?;
                if taken > 0 {
                    return Ok(Err(WorkflowError::DuplicateRef {
                        card_id,
                        reference: r.to_string(),
                    }));
                }
                r.to_string()
            }
            None => tx.query_row(
                "SELECT 'note:' || ?1 || ':' || lower(hex(randomblob(16)))",
                [card_id],
                |row| row.get(0),
            )?,
        };
        tx.execute(
            "INSERT INTO card_note (card_id, kind, author, body, ref, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![card_id, kind, author, body, reference, now],
        )?;
        let note_id = tx.last_insert_rowid();
        // `session` is who wrote the note, whatever `author` claims; `null` without one.
        let mut payload = json!({
            "note_id": note_id, "kind": kind, "ref": reference, "bytes": body.len(),
            "author": author, "session": session,
        });
        if leader_checked {
            payload["leader_checked"] = json!(true);
        }
        reservation::add_event(tx, now, author, card_id, "card.note", &payload)?;
        Ok(Ok(Note {
            note_id,
            card_id,
            kind: kind.to_string(),
            author: author.to_string(),
            reference,
            created_at: now,
            bytes: body.len(),
        }))
    })?
}

// ---- criteria ----------------------------------------------------------------------------------

/// What to do with a criterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriterionChange<'a> {
    Met { evidence: &'a str },
    Withdrawn { reason: &'a str },
}

/// A criterion after [`set_criterion`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Criterion {
    pub card_id: i64,
    pub seq: i64,
    /// The status before the call.
    pub from: String,
    pub status: String,
    pub evidence_ref: Option<String>,
    pub withdrawn_reason: Option<String>,
}

/// Marks criterion `seq` of the card met (with its evidence) or withdrawn (with the reason), as
/// the current holder at `generation` with a live lease.
pub fn set_criterion(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    seq: i64,
    change: CriterionChange<'_>,
) -> Result<Criterion, WorkflowError> {
    if seq < 1 {
        return Err(WorkflowError::InvalidInput(
            "a criterion number is 1 or more".into(),
        ));
    }
    match change {
        CriterionChange::Met { evidence } => one_line("the evidence", evidence, MAX_LINE_CHARS),
        CriterionChange::Withdrawn { reason } => one_line("the reason", reason, MAX_LINE_CHARS),
    }
    .map_err(WorkflowError::InvalidInput)?;
    reservation::fenced(
        w,
        "criterion",
        card_id,
        holder,
        generation,
        true,
        |tx, now, _| {
            let Some(from) = tx
                .query_row(
                    "SELECT status FROM card_ac WHERE card_id = ?1 AND seq = ?2",
                    params![card_id, seq],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
            else {
                return Ok(Err(WorkflowError::CriterionNotFound { card_id, seq }));
            };
            // A met criterion drops an old withdrawal reason; a withdrawn one keeps the
            // evidence it had, so the history of the claim stays readable.
            let status = match change {
                CriterionChange::Met { evidence } => {
                    tx.execute(
                        "UPDATE card_ac SET status = 'met', evidence_ref = ?1, \
                         withdrawn_reason = NULL, updated_at = ?2 WHERE card_id = ?3 AND seq = ?4",
                        params![evidence, now, card_id, seq],
                    )?;
                    "met"
                }
                CriterionChange::Withdrawn { reason } => {
                    tx.execute(
                        "UPDATE card_ac SET status = 'withdrawn', withdrawn_reason = ?1, \
                         updated_at = ?2 WHERE card_id = ?3 AND seq = ?4",
                        params![reason, now, card_id, seq],
                    )?;
                    "withdrawn"
                }
            };
            let (evidence_ref, withdrawn_reason): (Option<String>, Option<String>) = tx.query_row(
                "SELECT evidence_ref, withdrawn_reason FROM card_ac \
                     WHERE card_id = ?1 AND seq = ?2",
                params![card_id, seq],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            reservation::add_event(
                tx,
                now,
                holder,
                card_id,
                "card.criterion",
                &json!({
                    "seq": seq, "from": from, "status": status, "generation": generation,
                    "evidence_ref": evidence_ref, "withdrawn_reason": withdrawn_reason,
                }),
            )?;
            Ok(Ok(Criterion {
                card_id,
                seq,
                from,
                status: status.to_string(),
                evidence_ref,
                withdrawn_reason,
            }))
        },
    )?
}

/// What [`add_criteria`] stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriteriaAdded {
    pub card_id: i64,
    /// The numbers the new criteria got, in the order given.
    pub added: Vec<i64>,
    /// How many criteria the card has now (withdrawn ones included).
    pub total: i64,
    pub rev: i64,
}

/// Appends `texts` to the card as `open` criteria, numbered after the card's highest criterion
/// number (a withdrawn criterion keeps its number), and writes one `card.criterion_add` event
/// with who added them, the first number, the count and `session` as `null` (this call has no
/// session id; [`add_criteria_as`] records one). Nobody has to hold the card: the
/// criteria change nothing a lane may write, so there is no fence. A `done` card is refused.
/// The texts are one line each, checked by the caller (`card::input`); an empty list is refused.
/// The call without a session (card C-125): [`add_criteria_as`] with `None`.
pub fn add_criteria(
    w: &mut WriteLedger,
    card_id: i64,
    by: &str,
    texts: &[String],
) -> Result<CriteriaAdded, WorkflowError> {
    add_criteria_as(w, card_id, by, None, texts)
}

/// [`add_criteria`] that also records the session that adds the criteria (card C-125, C-108 audit
/// N1): the event payload carries `session` next to `first` and `count`, `null` when the caller
/// has no session id, as `card.note` records its session. `by` stays the author the event is signed
/// with (free text); `session` is the id the host gave, one line within the author limit, checked
/// before anything is written. `total` is the number of criterion rows the card has after the add
/// (card C-125, audit N3), not its highest number.
pub fn add_criteria_as(
    w: &mut WriteLedger,
    card_id: i64,
    by: &str,
    session: Option<&str>,
    texts: &[String],
) -> Result<CriteriaAdded, WorkflowError> {
    one_line("the author", by, MAX_AUTHOR_CHARS).map_err(WorkflowError::InvalidInput)?;
    if let Some(session) = session {
        one_line("the session id", session, MAX_AUTHOR_CHARS)
            .map_err(WorkflowError::InvalidInput)?;
    }
    if texts.is_empty() {
        return Err(WorkflowError::InvalidInput(
            "there is no criterion to add".into(),
        ));
    }
    w.with_write_tx(|tx, now| {
        if !card_exists(tx, card_id)? {
            return Ok(Err(WorkflowError::CardNotFound(card_id)));
        }
        if card_state(tx, card_id)? == "done" {
            return Ok(Err(WorkflowError::Closed { card_id }));
        }
        // The highest number over every row, withdrawn included: rows are never deleted, so a
        // number is never given twice.
        let highest: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), 0) FROM card_ac WHERE card_id = ?1",
            [card_id],
            |r| r.get(0),
        )?;
        let mut added = Vec::with_capacity(texts.len());
        for (offset, text) in texts.iter().enumerate() {
            let seq = highest + 1 + offset as i64;
            tx.execute(
                "INSERT INTO card_ac (card_id, seq, text, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![card_id, seq, text, now],
            )?;
            added.push(seq);
        }
        reservation::add_event(
            tx,
            now,
            by,
            card_id,
            "card.criterion_add",
            &json!({"first": added[0], "count": added.len(), "session": session}),
        )?;
        // The rows the card has now, read after the inserts in this transaction: the highest
        // number says how many rows there are only while the numbers have no gap.
        let total: i64 = tx.query_row(
            "SELECT COUNT(*) FROM card_ac WHERE card_id = ?1",
            [card_id],
            |r| r.get(0),
        )?;
        Ok(Ok(CriteriaAdded {
            card_id,
            total,
            added,
            rev: card_rev(tx, card_id)?,
        }))
    })?
}

// ---- withdraw ----------------------------------------------------------------------------------

/// Why a card withdraw did not happen. Its own type: nothing outside this module matches it
/// exhaustively, so the variants can grow without touching the callers' matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WithdrawError {
    CardNotFound(i64),
    /// The card is past the withdrawable states (`draft`, `ready`).
    WrongState {
        card_id: i64,
        state: String,
    },
    /// A live reservation holds the card.
    Held {
        card_id: i64,
        holder: String,
        generation: i64,
    },
    InvalidInput(String),
    Ledger(LedgerError),
}

impl std::fmt::Display for WithdrawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WithdrawError::CardNotFound(id) => write!(f, "card not found: C-{id}"),
            WithdrawError::WrongState { card_id, state } => write!(
                f,
                "the card C-{card_id} is `{state}`, only a `draft` or `ready` card can be withdrawn"
            ),
            WithdrawError::Held {
                card_id,
                holder,
                generation,
            } => write!(
                f,
                "the card C-{card_id} is held by {holder:?} at generation {generation}"
            ),
            WithdrawError::InvalidInput(why) => write!(f, "{why}"),
            WithdrawError::Ledger(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for WithdrawError {}

impl From<LedgerError> for WithdrawError {
    fn from(e: LedgerError) -> Self {
        WithdrawError::Ledger(e)
    }
}

/// Withdraws a `draft` or `ready` card that nobody holds: the card moves to `hold` and one
/// `card.withdraw` event records the reason and the by, with the session that wrote it
/// (`None` without one) as the event's session. There is no `withdrawn` state value: the
/// schema CHECK pins the six values the card table accepts, so a withdrawn card reuses
/// `hold` and the marker is the event — `card take` refuses it naming the reason, and the
/// default `card list` hides it. Nothing is deleted; input bounds are checked before
/// anything is read.
pub fn withdraw(
    w: &mut WriteLedger,
    card_id: i64,
    reason: &str,
    by: &str,
    session: Option<&str>,
) -> Result<(), WithdrawError> {
    one_line("the reason", reason, MAX_LINE_CHARS).map_err(WithdrawError::InvalidInput)?;
    one_line("the by", by, MAX_AUTHOR_CHARS).map_err(WithdrawError::InvalidInput)?;
    if let Some(session) = session {
        one_line("the session id", session, MAX_AUTHOR_CHARS)
            .map_err(WithdrawError::InvalidInput)?;
    }
    w.with_write_tx(|tx, now| {
        let state = match tx
            .query_row(
                "SELECT state FROM card WHERE card_id = ?1",
                [card_id],
                |r| r.get(0),
            )
            .optional()?
        {
            Some(state) => state,
            None => return Ok(Err(WithdrawError::CardNotFound(card_id))),
        };
        if let Some(active) = reservation::current(tx, card_id)? {
            return Ok(Err(WithdrawError::Held {
                card_id,
                holder: active.holder,
                generation: active.generation,
            }));
        }
        if state != "draft" && state != "ready" {
            return Ok(Err(WithdrawError::WrongState { card_id, state }));
        }
        tx.execute(
            "UPDATE card SET state = 'hold', updated_at = ?2 WHERE card_id = ?1",
            params![card_id, now],
        )?;
        reservation::add_event(
            tx,
            now,
            session.unwrap_or("user"),
            card_id,
            "card.withdraw",
            &json!({"reason": reason, "by": by}),
        )?;
        Ok(Ok(()))
    })
    .map_err(WithdrawError::from)?
}

// ---- hold and prerequisite ---------------------------------------------------------------------

/// The kinds of HOLD (SPEC-20261121-card-hold-gate D2).
pub const HOLD_CATEGORIES: [&str; 6] = [
    "money",
    "legal",
    "external_contract",
    "secret",
    "real_data",
    "other",
];

/// The HOLD in force on a card: the newest hold event is a `card.hold`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoldInfo {
    pub category: String,
    pub reason: String,
    pub by: String,
    pub at: i64,
}

/// The query that reads the newest hold event of a card (`?1` is the card id). It is a constant so
/// a test can ask SQLite for its plan: the lookup must go through the `event_card_kind` index and
/// not read the whole `event` table (SPEC-20261127-card-prereq-remove REQ-12).
pub const HOLD_READ_SQL: &str = "SELECT kind, payload, at FROM event \
     WHERE card_id = ?1 AND kind IN ('card.hold', 'card.unhold') \
     ORDER BY event_id DESC LIMIT 1";

/// The HOLD in force on a card, or `None` when its newest hold event is a `card.unhold` or it has
/// none. Only the two event kinds are read: free text in a note or a body never counts, and no
/// code but [`unhold`] writes a `card.unhold`.
pub fn current_hold(conn: &Connection, card_id: i64) -> rusqlite::Result<Option<HoldInfo>> {
    let newest: Option<(String, String, i64)> = conn
        .query_row(HOLD_READ_SQL, [card_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    Ok(newest.and_then(|(kind, payload, at)| {
        if kind != "card.hold" {
            return None;
        }
        let p: serde_json::Value = serde_json::from_str(&payload).ok()?;
        let text = |key: &str| p[key].as_str().unwrap_or_default().to_string();
        Some(HoldInfo {
            category: text("category"),
            reason: text("reason"),
            by: text("by"),
            at,
        })
    }))
}

/// The cards `card_id` waits for: those with an active `blocks` link to it that are not `done`,
/// in card order. A withdrawn card (state `hold` whose newest `card.withdraw` or `card.fold` event
/// is a `card.withdraw`) no longer counts: its work is given up. A folded card still counts, since
/// its work moved to another card, and so does a plain `hold` card with neither event
/// (SPEC-20261127-card-prereq-remove REQ-9, REQ-10). `COALESCE` keeps a card with no such event
/// counting: a bare `NOT (… = …)` over a missing event would drop the row.
pub fn unfinished_prerequisites(conn: &Connection, card_id: i64) -> rusqlite::Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT l.from_card FROM card_link l JOIN card c ON c.card_id = l.from_card \
         WHERE l.kind = 'blocks' AND l.state = 'active' AND l.to_card = ?1 AND c.state <> 'done' \
         AND NOT (c.state = 'hold' AND COALESCE((SELECT e.kind FROM event e \
                  WHERE e.card_id = c.card_id AND e.kind IN ('card.withdraw', 'card.fold') \
                  ORDER BY e.event_id DESC LIMIT 1), '') = 'card.withdraw') \
         ORDER BY l.from_card",
    )?;
    let rows = stmt.query_map([card_id], |r| r.get(0))?;
    rows.collect()
}

/// The refusal for a card with a HOLD in force or a prerequisite that is not done, or `None`. A
/// free-text HOLD is never read: only the `card.hold` event and the `blocks` links are. `card
/// take` calls it before it reserves and the reservation transaction calls it again inside its
/// write transaction, so the words and the order (HOLD first) are one.
pub fn hold_gate_refusal(conn: &Connection, card_id: i64) -> rusqlite::Result<Option<String>> {
    let name = format!("C-{card_id}");
    if let Some(hold) = current_hold(conn, card_id)? {
        return Ok(Some(format!(
            "card take refused: {name} is on HOLD ({}): {}; lift it with `moai card unhold {name} \
             --reason <why> --by <name>` only when the decision is made; nothing was taken",
            hold.category, hold.reason
        )));
    }
    let needs = unfinished_prerequisites(conn, card_id)?;
    if needs.is_empty() {
        return Ok(None);
    }
    let names: Vec<String> = needs.iter().map(|c| format!("C-{c}")).collect();
    Ok(Some(format!(
        "card take refused: {name} waits for {}, which {} not done; nothing was taken",
        names.join(", "),
        if names.len() == 1 { "is" } else { "are" }
    )))
}

/// Why a HOLD was not set or lifted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoldError {
    CardNotFound(i64),
    /// Only a `draft` or `ready` card takes a HOLD.
    WrongState {
        card_id: i64,
        state: String,
    },
    /// A live reservation holds the card.
    Held {
        card_id: i64,
        holder: String,
        generation: i64,
    },
    /// A `card.hold` is already in force.
    AlreadyOnHold {
        card_id: i64,
    },
    /// There is no `card.hold` in force to lift.
    NotOnHold {
        card_id: i64,
    },
    InvalidInput(String),
    Ledger(LedgerError),
}

impl std::fmt::Display for HoldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HoldError::CardNotFound(id) => write!(f, "card not found: C-{id}"),
            HoldError::WrongState { card_id, state } => write!(
                f,
                "the card C-{card_id} is `{state}`, only a `draft` or `ready` card takes a HOLD"
            ),
            HoldError::Held {
                card_id,
                holder,
                generation,
            } => write!(
                f,
                "the card C-{card_id} is held by {holder:?} at generation {generation}"
            ),
            HoldError::AlreadyOnHold { card_id } => {
                write!(f, "the card C-{card_id} is already on HOLD")
            }
            HoldError::NotOnHold { card_id } => {
                write!(f, "the card C-{card_id} has no HOLD to lift")
            }
            HoldError::InvalidInput(why) => write!(f, "{why}"),
            HoldError::Ledger(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for HoldError {}

impl From<LedgerError> for HoldError {
    fn from(e: LedgerError) -> Self {
        HoldError::Ledger(e)
    }
}

fn check_hold_text(reason: &str, by: &str, session: Option<&str>) -> Result<(), HoldError> {
    one_line("the reason", reason, MAX_LINE_CHARS).map_err(HoldError::InvalidInput)?;
    one_line("the by", by, MAX_AUTHOR_CHARS).map_err(HoldError::InvalidInput)?;
    if let Some(session) = session {
        one_line("the session id", session, MAX_AUTHOR_CHARS).map_err(HoldError::InvalidInput)?;
    }
    Ok(())
}

/// Puts a HOLD on a `draft` or `ready` card nobody holds: one `card.hold` event with the
/// category, the reason and the by. The card keeps its state (the schema pins the six values);
/// `card next` skips it and `card take` refuses it until a person calls [`unhold`].
pub fn hold(
    w: &mut WriteLedger,
    card_id: i64,
    category: &str,
    reason: &str,
    by: &str,
    session: Option<&str>,
) -> Result<(), HoldError> {
    if !HOLD_CATEGORIES.contains(&category) {
        return Err(HoldError::InvalidInput(format!(
            "the category `{category}` is not one of {}",
            HOLD_CATEGORIES.join(", ")
        )));
    }
    check_hold_text(reason, by, session)?;
    w.with_write_tx(|tx, now| {
        let state: String = match tx
            .query_row(
                "SELECT state FROM card WHERE card_id = ?1",
                [card_id],
                |r| r.get(0),
            )
            .optional()?
        {
            Some(state) => state,
            None => return Ok(Err(HoldError::CardNotFound(card_id))),
        };
        if let Some(active) = reservation::current(tx, card_id)? {
            return Ok(Err(HoldError::Held {
                card_id,
                holder: active.holder,
                generation: active.generation,
            }));
        }
        if state != "draft" && state != "ready" {
            return Ok(Err(HoldError::WrongState { card_id, state }));
        }
        if current_hold(tx, card_id)?.is_some() {
            return Ok(Err(HoldError::AlreadyOnHold { card_id }));
        }
        reservation::add_event(
            tx,
            now,
            session.unwrap_or("user"),
            card_id,
            "card.hold",
            &json!({"category": category, "reason": reason, "by": by}),
        )?;
        Ok(Ok(()))
    })
    .map_err(HoldError::from)?
}

/// Lifts the HOLD in force on a card: one `card.unhold` event. Nothing else writes that event;
/// a person calls this, and no note, no state change and no landing lifts a HOLD.
pub fn unhold(
    w: &mut WriteLedger,
    card_id: i64,
    reason: &str,
    by: &str,
    session: Option<&str>,
) -> Result<(), HoldError> {
    check_hold_text(reason, by, session)?;
    w.with_write_tx(|tx, now| {
        let exists: bool = tx.query_row(
            "SELECT count(*) > 0 FROM card WHERE card_id = ?1",
            [card_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Ok(Err(HoldError::CardNotFound(card_id)));
        }
        if current_hold(tx, card_id)?.is_none() {
            return Ok(Err(HoldError::NotOnHold { card_id }));
        }
        reservation::add_event(
            tx,
            now,
            session.unwrap_or("user"),
            card_id,
            "card.unhold",
            &json!({"reason": reason, "by": by}),
        )?;
        Ok(Ok(()))
    })
    .map_err(HoldError::from)?
}

/// Why a prerequisite was not added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrereqError {
    CardNotFound(i64),
    /// A card cannot need itself.
    SelfNeed(i64),
    /// `needs` already needs `card_id`, directly or through other cards, so the cards of the loop
    /// would wait for each other. `path` is the loop in order, from `card_id` through `needs`
    /// back to `card_id`: each card needs the next one.
    Cycle {
        card_id: i64,
        needs: i64,
        path: Vec<i64>,
    },
    InvalidInput(String),
    Ledger(LedgerError),
}

impl std::fmt::Display for PrereqError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PrereqError::CardNotFound(id) => write!(f, "card not found: C-{id}"),
            PrereqError::SelfNeed(id) => write!(f, "the card C-{id} cannot need itself"),
            // Two cards keep the words they always had.
            PrereqError::Cycle {
                card_id,
                needs,
                path,
            } if path.len() <= 3 => write!(
                f,
                "C-{needs} already needs C-{card_id}, so they would wait for each other"
            ),
            PrereqError::Cycle { path, .. } => {
                let names: Vec<String> = path.iter().map(|c| format!("C-{c}")).collect();
                write!(
                    f,
                    "the cards would wait for each other in a loop ({}); remove one link with \
                     `moai card prereq <card> --needs <card> --remove --by <name>` first",
                    names.join(" -> ")
                )
            }
            PrereqError::InvalidInput(why) => write!(f, "{why}"),
            PrereqError::Ledger(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PrereqError {}

impl From<LedgerError> for PrereqError {
    fn from(e: LedgerError) -> Self {
        PrereqError::Ledger(e)
    }
}

/// The loop that `card_id` needing `needs` would close, or `None`. It follows the active `blocks`
/// links breadth first from `needs` (a card's prerequisites are the `from_card` of the links that
/// reach it) and stops when it reaches `card_id`; every active link counts whatever the state of
/// the cards on it. The answer is `card_id, needs, …, card_id`: each card needs the next one.
/// Retired links are not followed. Each card is visited once, so the walk ends on any ledger.
fn prerequisite_loop(
    conn: &Connection,
    card_id: i64,
    needs: i64,
) -> rusqlite::Result<Option<Vec<i64>>> {
    let mut stmt = conn.prepare(
        "SELECT from_card FROM card_link \
         WHERE kind = 'blocks' AND state = 'active' AND to_card = ?1 ORDER BY from_card",
    )?;
    let mut parent: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    let mut queue = std::collections::VecDeque::from([needs]);
    parent.insert(needs, card_id);
    while let Some(card) = queue.pop_front() {
        let next: Vec<i64> = stmt
            .query_map([card], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for prerequisite in next {
            if prerequisite == card_id {
                // `card` needs `card_id`. Walk back from `card` to `needs` through the cards that
                // discovered each one, then put `card_id` at both ends.
                let mut middle = vec![card];
                while *middle.last().expect("one card") != needs {
                    middle.push(parent[middle.last().expect("one card")]);
                }
                middle.reverse();
                let mut path = vec![card_id];
                path.extend(middle);
                path.push(card_id);
                return Ok(Some(path));
            }
            if let std::collections::hash_map::Entry::Vacant(slot) = parent.entry(prerequisite) {
                slot.insert(card);
                queue.push_back(prerequisite);
            }
        }
    }
    Ok(None)
}

/// Records that `card_id` needs `needs` done first: one active `blocks` link from `needs` to
/// `card_id` and one `card.prereq` event. `Ok(false)` when the link is already there (nothing
/// is written). A card that needs itself, or one that `needs` needs back through any number of
/// cards, is refused and the answer names the loop.
pub fn add_prerequisite(
    w: &mut WriteLedger,
    card_id: i64,
    needs: i64,
    by: &str,
    session: Option<&str>,
) -> Result<bool, PrereqError> {
    one_line("the by", by, MAX_AUTHOR_CHARS).map_err(PrereqError::InvalidInput)?;
    if let Some(session) = session {
        one_line("the session id", session, MAX_AUTHOR_CHARS).map_err(PrereqError::InvalidInput)?;
    }
    if card_id == needs {
        return Err(PrereqError::SelfNeed(card_id));
    }
    w.with_write_tx(|tx, now| {
        for id in [card_id, needs] {
            let exists: bool = tx.query_row(
                "SELECT count(*) > 0 FROM card WHERE card_id = ?1",
                [id],
                |r| r.get(0),
            )?;
            if !exists {
                return Ok(Err(PrereqError::CardNotFound(id)));
            }
        }
        let link = |from: i64, to: i64| -> rusqlite::Result<Option<String>> {
            tx.query_row(
                "SELECT state FROM card_link WHERE kind = 'blocks' AND from_card = ?1 \
                 AND to_card = ?2",
                [from, to],
                |r| r.get(0),
            )
            .optional()
        };
        let existing = link(needs, card_id)?;
        if existing.as_deref() == Some("active") {
            return Ok(Ok(false));
        }
        if let Some(path) = prerequisite_loop(tx, card_id, needs)? {
            return Ok(Err(PrereqError::Cycle {
                card_id,
                needs,
                path,
            }));
        }
        if existing.is_some() {
            tx.execute(
                "UPDATE card_link SET state = 'active', updated_at = ?3 \
                 WHERE kind = 'blocks' AND from_card = ?1 AND to_card = ?2",
                params![needs, card_id, now],
            )?;
        } else {
            tx.execute(
                "INSERT INTO card_link (from_card, kind, to_card, created_at, updated_at) \
                 VALUES (?1, 'blocks', ?2, ?3, ?3)",
                params![needs, card_id, now],
            )?;
        }
        reservation::add_event(
            tx,
            now,
            session.unwrap_or("user"),
            card_id,
            "card.prereq",
            &json!({"needs": needs, "by": by}),
        )?;
        Ok(Ok(true))
    })
    .map_err(PrereqError::from)?
}

/// Takes back that `card_id` needs `needs`: the active `blocks` link from `needs` to `card_id`
/// becomes `retired` (the row stays, the schema forbids deleting it) and one
/// `card.prereq_remove` event records `needs` and the by. `Ok(false)` when there is no active
/// link (nothing is written). A later [`add_prerequisite`] for the same pair makes the same row
/// active again after the loop check. SPEC-20261127-card-prereq-remove REQ-3 to REQ-6.
pub fn retire_prerequisite(
    w: &mut WriteLedger,
    card_id: i64,
    needs: i64,
    by: &str,
    session: Option<&str>,
) -> Result<bool, PrereqError> {
    one_line("the by", by, MAX_AUTHOR_CHARS).map_err(PrereqError::InvalidInput)?;
    if let Some(session) = session {
        one_line("the session id", session, MAX_AUTHOR_CHARS).map_err(PrereqError::InvalidInput)?;
    }
    w.with_write_tx(|tx, now| {
        for id in [card_id, needs] {
            let exists: bool = tx.query_row(
                "SELECT count(*) > 0 FROM card WHERE card_id = ?1",
                [id],
                |r| r.get(0),
            )?;
            if !exists {
                return Ok(Err(PrereqError::CardNotFound(id)));
            }
        }
        let changed = tx.execute(
            "UPDATE card_link SET state = 'retired', updated_at = ?3 \
             WHERE kind = 'blocks' AND from_card = ?1 AND to_card = ?2 AND state = 'active'",
            params![needs, card_id, now],
        )?;
        if changed == 0 {
            return Ok(Ok(false));
        }
        reservation::add_event(
            tx,
            now,
            session.unwrap_or("user"),
            card_id,
            "card.prereq_remove",
            &json!({"needs": needs, "by": by}),
        )?;
        Ok(Ok(true))
    })
    .map_err(PrereqError::from)?
}

// ---- pull request link -------------------------------------------------------------------------

/// The pull request a card is linked to, as the caller read it from the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrTarget<'a> {
    /// `github` or `gitlab`.
    pub host: &'a str,
    /// Lower case, as `card.source_project` is stored.
    pub project: &'a str,
    pub number: i64,
    /// `open`, `merged` or `closed`.
    pub pr_state: &'a str,
    /// The merge commit; required when `pr_state` is `merged`.
    pub merge_ref: Option<&'a str>,
}

/// A `pr` link after [`link_pr`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrLink {
    pub link_id: i64,
    pub card_id: i64,
    pub host: String,
    pub project: String,
    pub number: i64,
    pub pr_state: String,
    pub merge_ref: Option<String>,
    /// Whether the link is new (`false`: an existing link got the new state).
    pub created: bool,
}

/// The fence check alone, for a caller that must ask a code host between the check and the
/// write: `Ok` only for the current holder at `generation`. A refusal is recorded as
/// `fence_reject` with `op`; a pass writes nothing.
pub fn holder_check(
    w: &mut WriteLedger,
    op: &str,
    card_id: i64,
    holder: &str,
    generation: i64,
    need_live: bool,
) -> Result<(), WorkflowError> {
    Ok(reservation::fenced(
        w,
        op,
        card_id,
        holder,
        generation,
        need_live,
        |_, _, _| Ok(()),
    )?)
}

/// Links the card to a pull request, or stores the new state of a link it already has, as the
/// current holder at `generation` (a live lease is not needed). A link that was retired stays
/// retired: the call is refused and nothing changes.
pub fn link_pr(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    target: &PrTarget<'_>,
) -> Result<PrLink, WorkflowError> {
    let invalid = |why: &str| Err(WorkflowError::InvalidInput(why.to_string()));
    let t = *target;
    if !["github", "gitlab", "other"].contains(&t.host) {
        return invalid("the host is `github`, `gitlab` or `other`");
    }
    if t.project.is_empty()
        || t.project != t.project.to_lowercase()
        || t.project.chars().any(|c| c == ' ' || c.is_control())
        || t.project.chars().count() > MAX_LINE_CHARS
    {
        return invalid("the host project is a lower-case name without spaces");
    }
    if t.number < 1 {
        return invalid("a pull request number is 1 or more");
    }
    if !["open", "merged", "closed"].contains(&t.pr_state) {
        return invalid("the pull request state is `open`, `merged` or `closed`");
    }
    if let Some(merge_ref) = t.merge_ref {
        one_line("the merge commit", merge_ref, MAX_LINE_CHARS)
            .map_err(WorkflowError::InvalidInput)?;
    }
    if t.pr_state == "merged" && t.merge_ref.is_none() {
        return invalid("a merged pull request needs its merge commit");
    }
    // Only a merged pull request has a merge commit worth keeping.
    let merge_ref = t.merge_ref.filter(|_| t.pr_state == "merged");
    reservation::fenced(w, "pr", card_id, holder, generation, false, |tx, now, _| {
        let existing: Option<(i64, String)> = tx
            .query_row(
                "SELECT link_id, state FROM card_link WHERE from_card = ?1 AND kind = 'pr' \
                     AND target_host = ?2 AND target_project = ?3 AND target_number = ?4",
                params![card_id, t.host, t.project, t.number],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let link_id = match &existing {
            // Retiring a link is a decision; reading the host again does not undo it.
            Some((_, state)) if state != "active" => {
                return Ok(Err(WorkflowError::LinkRetired {
                    card_id,
                    target: format!("{}:{}#{}", t.host, t.project, t.number),
                }));
            }
            Some((link_id, _)) => {
                tx.execute(
                    "UPDATE card_link SET pr_state = ?1, merge_ref = ?2, updated_at = ?3 \
                     WHERE link_id = ?4",
                    params![t.pr_state, merge_ref, now, link_id],
                )?;
                *link_id
            }
            None => {
                tx.execute(
                    "INSERT INTO card_link (from_card, kind, target_host, target_project, \
                         target_number, pr_state, merge_ref, created_at, updated_at) \
                         VALUES (?1, 'pr', ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                    params![card_id, t.host, t.project, t.number, t.pr_state, merge_ref, now],
                )?;
                tx.last_insert_rowid()
            }
        };
        reservation::add_event(
            tx,
            now,
            holder,
            card_id,
            "card.pr",
            &json!({
                "link_id": link_id, "host": t.host, "project": t.project,
                "number": t.number, "pr_state": t.pr_state, "merge_ref": merge_ref,
                "generation": generation, "created": existing.is_none(),
            }),
        )?;
        Ok(Ok(PrLink {
            link_id,
            card_id,
            host: t.host.to_string(),
            project: t.project.to_string(),
            number: t.number,
            pr_state: t.pr_state.to_string(),
            merge_ref: merge_ref.map(str::to_string),
            created: existing.is_none(),
        }))
    })?
}

// ---- review and done ---------------------------------------------------------------------------

/// A card after [`review`], [`reopen`] or [`done`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub card_id: i64,
    pub from: String,
    pub state: String,
    pub rev: i64,
    /// Set by [`done`].
    pub closed_at: Option<i64>,
    /// The holder's reservation after the call: still `held` after [`review`], `released`
    /// after [`done`].
    pub reservation: Reservation,
}

/// `active -> review`, as the current holder at `generation` with a live lease. The reservation
/// stays `held`.
pub fn review(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
) -> Result<Moved, WorkflowError> {
    reservation::fenced(
        w,
        "review",
        card_id,
        holder,
        generation,
        true,
        |tx, now, row| {
            let from = card_state(tx, card_id)?;
            if from != "active" {
                return Ok(Err(WorkflowError::WrongState {
                    card_id,
                    state: from,
                    needs: "active",
                    action: "sent to review",
                }));
            }
            tx.execute(
                "UPDATE card SET state = 'review', updated_at = ?2 WHERE card_id = ?1",
                params![card_id, now],
            )?;
            reservation::add_event(
                tx,
                now,
                holder,
                card_id,
                "card.review",
                &json!({"from": from, "generation": generation}),
            )?;
            Ok(Ok(Moved {
                card_id,
                from,
                state: "review".to_string(),
                rev: card_rev(tx, card_id)?,
                closed_at: None,
                reservation: row,
            }))
        },
    )?
}

/// `review -> active`, as the current holder at `generation` with a live lease: the way back
/// after a review that found something to repair. The reservation stays `held`. A reservation
/// without paths (a review without `--keep` gave them all back) is filled from the card's own
/// scope; this plain form leaves no path out for a shared file, because it does not know the
/// profile: [`reopen_filling`] does.
pub fn reopen(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
) -> Result<Moved, WorkflowError> {
    reopen_filling(w, card_id, holder, generation, &[]).map(|(moved, _)| moved)
}

/// [`reopen`] with the shared files of the project profile, which a fill of an empty reservation
/// leaves out. The second answer is what the fill reserved and left out, `None` when the
/// reservation had paths (SPEC-20261125-review-lease-hold REQ-5, REQ-6).
pub fn reopen_filling(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    shared: &[String],
) -> Result<(Moved, Option<reservation::ScopeFill>), WorkflowError> {
    reservation::fenced(
        w,
        "reopen",
        card_id,
        holder,
        generation,
        true,
        |tx, now, row| {
            let from = card_state(tx, card_id)?;
            if from != "review" {
                return Ok(Err(WorkflowError::WrongState {
                    card_id,
                    state: from,
                    needs: "review",
                    action: "reopened",
                }));
            }
            tx.execute(
                "UPDATE card SET state = 'active', updated_at = ?2 WHERE card_id = ?1",
                params![card_id, now],
            )?;
            let fill = reservation::fill_empty_scope(tx, now, card_id, row.reservation_id, shared)?;
            let mut payload = json!({"from": from, "generation": generation});
            if let Some(f) = &fill {
                payload["scope_filled"] = json!(f.filled);
                payload["scope_left_out"] = json!(f
                    .left_out
                    .iter()
                    .map(|l| json!({"path": l.path, "reason": l.reason}))
                    .collect::<Vec<_>>());
            }
            reservation::add_event(tx, now, holder, card_id, "card.reopen", &payload)?;
            let reservation = match &fill {
                Some(_) => reservation::current(tx, card_id)?
                    .ok_or_else(|| LedgerError::Sql("the reservation cannot be read".into()))?,
                None => row,
            };
            Ok(Ok((
                Moved {
                    card_id,
                    from,
                    state: "active".to_string(),
                    rev: card_rev(tx, card_id)?,
                    closed_at: None,
                    reservation,
                },
                fill,
            )))
        },
    )?
}

/// The local landing evidence a M-Flow project closes on (SPEC-20261120-card-done-mflow):
/// the landed head and the integration branch tip that contains it, checked at done time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landing {
    pub head: String,
    pub tip: String,
}

/// `card landed`: record that this card's head landed on the local integration branch
/// (M-Flow). The card must be in `review`, or in `ready` with a PASS of the head
/// ([`ready_landing_refusal`]); one free-form `card.landed` event carries the head and the by
/// (and `from_state` `ready` for a `ready` card), with the writing session as the actor.
pub fn land(
    w: &mut WriteLedger,
    card_id: i64,
    head: &str,
    by: &str,
    session: Option<&str>,
) -> Result<(), WorkflowError> {
    if !crate::gate::is_full_sha(head) {
        return Err(WorkflowError::InvalidInput(
            "the head must be 40 lowercase hex".to_string(),
        ));
    }
    one_line("the by", by, MAX_AUTHOR_CHARS).map_err(WorkflowError::InvalidInput)?;
    w.with_write_tx(|tx, now| {
        let from: Option<String> = tx
            .query_row(
                "SELECT state FROM card WHERE card_id = ?1",
                [card_id],
                |r| r.get(0),
            )
            .optional()?;
        let from = match from {
            Some(state) => state,
            None => return Ok(Err(WorkflowError::CardNotFound(card_id))),
        };
        // A `review` card is recorded as it always was; a `ready` card (sent back after its
        // audit) only on the PASS the leader's record needs (SPEC-20261125-card-ready-pass-
        // landing-path); any other state is refused naming both.
        let mut payload = json!({"head": head, "by": by});
        match from.as_str() {
            "review" => {}
            "ready" => {
                if let Some(why) = ready_landing_refusal(tx, card_id, head, by)? {
                    return Ok(Err(WorkflowError::LandingRefused {
                        code: "landing_refused",
                        why,
                    }));
                }
                payload["from_state"] = json!("ready");
            }
            _ => {
                return Ok(Err(WorkflowError::LandingRefused {
                    code: "wrong_state",
                    why: format!(
                        "C-{card_id} is `{from}`; only a `review` card, or a `ready` card with a \
                         PASS verdict of the head, can be landed"
                    ),
                }));
            }
        }
        reservation::add_event(
            tx,
            now,
            session.unwrap_or("user"),
            card_id,
            "card.landed",
            &payload,
        )?;
        Ok(Ok(()))
    })?
}

/// Why a `ready` card may not take the landing record of `head`, or `None` when it may
/// (SPEC-20261125-card-ready-pass-landing-path): the caller is the leader, a verdict of the
/// card names exactly `head`, the newest verdict of every reviewer on it is a PASS, and no
/// reviewer held a reservation of the card. It reads the ledger only; the landing gate of
/// `card land` (authors, tier, receipt) is not repeated here.
fn ready_landing_refusal(
    conn: &Connection,
    card_id: i64,
    head: &str,
    by: &str,
) -> Result<Option<String>, LedgerError> {
    if by != LEADER_BY {
        return Ok(Some(format!(
            "C-{card_id} is `ready`; a `ready` card is recorded as landed only by the leader: \
             give --by {LEADER_BY}"
        )));
    }
    let events = verdict_events(conn, card_id)?;
    let on_head: Vec<&VerdictEvent> = events.iter().filter(|e| e.head == head).collect();
    if on_head.is_empty() {
        return Ok(Some(format!(
            "C-{card_id} is `ready`; a `ready` card is recorded as landed only on a PASS verdict \
             of the exact head, and no verdict of the card names {head}"
        )));
    }
    // Each reviewer's newest verdict on the head, newest first.
    let mut newest: Vec<&VerdictEvent> = Vec::new();
    for event in on_head.iter().rev() {
        if !newest
            .iter()
            .any(|n| n.reviewer.eq_ignore_ascii_case(&event.reviewer))
        {
            newest.push(event);
        }
    }
    if let Some(fail) = newest.iter().find(|e| !e.pass) {
        return Ok(Some(format!(
            "C-{card_id} is `ready`; the newest verdict of {} on {head} is a FAIL (event {})",
            fail.reviewer, fail.event_id
        )));
    }
    let holders = reservation_holders(conn, card_id)?;
    if let Some(reviewer) = newest
        .iter()
        .map(|e| &e.reviewer)
        .find(|r| holders.iter().any(|h| crate::trailers::same_identity(h, r)))
    {
        return Ok(Some(format!(
            "C-{card_id} is `ready`; the PASS of {reviewer} comes from a session that held a \
             reservation of the card, and the agent that implemented a change never audits it"
        )));
    }
    Ok(None)
}

/// `review -> done`, as the current holder at `generation` (a live lease is not needed). Needs
/// what `card_done_guard` needs: a met criterion, no open criterion and — unless the caller
/// passes local [`Landing`] evidence (M-Flow) — an active `pr` link whose state is `merged`.
/// No verdict may hold a criterion ([`verdict_hold_refusal`]); this call knows no ancestry, so
/// only a newer PASS of the held head lifts a hold. The reservation ends (`released`) in the same
/// transaction.
pub fn done(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    landing: Option<Landing>,
) -> Result<Moved, WorkflowError> {
    done_with_ancestry(w, card_id, holder, generation, landing, &[])
}

/// [`done`], with the `(held head, later head)` pairs the caller proved with git: the later head
/// contains the held one.
pub fn done_with_ancestry(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    landing: Option<Landing>,
    contains: &[(String, String)],
) -> Result<Moved, WorkflowError> {
    // SPEC-20261210-landed-reservations REQ-6: a card whose landing released its reservation
    // closes without one — the landing is the close's own authority (D-2), so the holder
    // fence does not apply when the reservation is already `released` and the offered
    // generation is the card's newest (the same staleness check the fence makes).
    let released = match reservation::current(w.conn(), card_id)? {
        Some(r) => r.generation == generation && r.status == "released",
        None => false,
    };
    if released {
        return w
            .with_write_tx(|tx, now| {
                Ok(close_body(
                    tx,
                    now,
                    card_id,
                    holder,
                    generation,
                    landing.as_ref(),
                    contains,
                ))
            })
            .map_err(WorkflowError::from)?;
    }
    reservation::fenced(
        w,
        "done",
        card_id,
        holder,
        generation,
        false,
        |tx, now, _| {
            Ok(close_body(
                tx,
                now,
                card_id,
                holder,
                generation,
                landing.as_ref(),
                contains,
            ))
        },
    )?
}

/// The close body of [`done`]: the state check, the three close rules, the `done` write and
/// the reservation release, the `card.done` event and the cleanup request — one transaction's
/// worth, shared by the holder-fenced close and the released-reservation close.
fn close_body(
    tx: &rusqlite::Connection,
    now: i64,
    card_id: i64,
    holder: &str,
    generation: i64,
    landing: Option<&Landing>,
    contains: &[(String, String)],
) -> Result<Moved, WorkflowError> {
    {
        let from = card_state(tx, card_id)?;
        if from != "review" {
            return Err(WorkflowError::WrongState {
                card_id,
                state: from,
                needs: "review",
                action: "closed",
            });
        }
        // The three rules of `card_done_guard`, in its order and with its sentences.
        let count = |sql: &str| -> Result<i64, LedgerError> {
            Ok(tx.query_row(sql, [card_id], |r| r.get(0))?)
        };
        let refusal =
            if count("SELECT count(*) FROM card_ac WHERE card_id = ?1 AND status = 'met'")? == 0 {
                Some("cannot close: the card has no acceptance criterion that is met")
            } else if count("SELECT count(*) FROM card_ac WHERE card_id = ?1 AND status = 'open'")?
                > 0
            {
                Some("cannot close: an acceptance criterion is still open")
            } else if landing.is_none()
                && count(
                    "SELECT count(*) FROM card_link WHERE from_card = ?1 AND kind = 'pr' \
                 AND state = 'active' AND pr_state = 'merged'",
                )? == 0
            {
                Some("cannot close: no merged pull request is linked")
            } else {
                None
            };
        if let Some(why) = refusal {
            return Err(WorkflowError::NotClosable(why.to_string()));
        }
        // Read here, in the transaction that closes the card
        // (SPEC-20261213-finish-verdict-holds REQ-8).
        if let Some(held) = verdict_hold_refusal(tx, card_id, contains, false)? {
            return Err(held);
        }
        tx.execute(
            "UPDATE card SET state = 'done', closed_at = ?2, updated_at = ?2 WHERE card_id = ?1",
            params![card_id, now],
        )
        .map_err(|e| LedgerError::Sql(e.to_string()))?;
        tx.execute(
            "UPDATE reservation SET status = 'released', updated_at = ?1 \
             WHERE card_id = ?2 AND generation = ?3",
            params![now, card_id, generation],
        )
        .map_err(|e| LedgerError::Sql(e.to_string()))?;
        reservation::add_event(
            tx,
            now,
            holder,
            card_id,
            "card.done",
            &json!({
                "from": from, "generation": generation, "closed_at": now,
                "mflow": landing.as_ref().map(|l| json!({"head": l.head, "tip": l.tip})),
            }),
        )?;
        // The cleanup request goes in the transaction that closes the card
        // (SPEC-20261123-cleanup-outbox REQ-1).
        super::cleanup_outbox::record_request(tx, now, holder, card_id, "done")?;
        let reservation =
            reservation::load_reservation(tx, card_id, generation)?.ok_or_else(|| {
                LedgerError::Sql("the closed card's reservation cannot be read".into())
            })?;
        Ok(Moved {
            card_id,
            from,
            state: "done".to_string(),
            rev: card_rev(tx, card_id)?,
            closed_at: Some(now),
            reservation,
        })
    }
}

// ---- verdict holds -----------------------------------------------------------------------------

/// The refusal for what the verdicts of the card still hold
/// (SPEC-20261213-finish-verdict-holds), or `None` when nothing is held. A reviewer holds a
/// criterion while its newest PASS of a head names the number under `open`. The hold is lifted by
/// a newer PASS of that head, which replaces it, or by a later PASS of the same reviewer that
/// leaves the number out, on a head that `contains` shows to hold the held one. Nothing else
/// lifts it: not another reviewer, not a FAIL, not another branch. A withdrawn criterion is held
/// by nobody. With `met_only` only the holds on `met` criteria count (`card split`, which moves
/// the open ones away).
pub fn verdict_hold_refusal(
    conn: &Connection,
    card_id: i64,
    contains: &[(String, String)],
    met_only: bool,
) -> Result<Option<WorkflowError>, LedgerError> {
    let holds = verdict_holds(conn, card_id, contains, met_only)?;
    if holds.is_empty() {
        return Ok(None);
    }
    Ok(Some(held_refusal(&holds)))
}

/// The refusal that names each of `holds` (sorted as [`verdict_holds`] answers them).
fn held_refusal(holds: &[(i64, VerdictEvent)]) -> WorkflowError {
    let named: Vec<String> = holds
        .iter()
        .map(|(seq, e)| {
            format!(
                "criterion {seq} held by reviewer {} (verdict {}, head {})",
                e.reviewer, e.event_id, e.head
            )
        })
        .collect();
    WorkflowError::VerdictHeld(named.join(", "))
}

/// The holds that stand on the card, as `(criterion, the PASS that holds it)`, sorted by
/// criterion and verdict number: what [`verdict_hold_refusal`] refuses by.
fn verdict_holds(
    conn: &Connection,
    card_id: i64,
    contains: &[(String, String)],
    met_only: bool,
) -> Result<Vec<(i64, VerdictEvent)>, LedgerError> {
    let events = verdict_events(conn, card_id)?;
    let mut newest: Vec<&VerdictEvent> = Vec::new();
    let mut holds: Vec<(i64, &VerdictEvent)> = Vec::new();
    for (n, event) in events.iter().enumerate().rev() {
        if !event.pass
            || newest
                .iter()
                .any(|e| e.head == event.head && e.reviewer.eq_ignore_ascii_case(&event.reviewer))
        {
            continue;
        }
        newest.push(event);
        let later = &events[n + 1..];
        for &seq in &event.open {
            let lifted = later.iter().any(|l| {
                l.pass
                    && l.reviewer.eq_ignore_ascii_case(&event.reviewer)
                    && !l.open.contains(&seq)
                    && contains
                        .iter()
                        .any(|(held, by)| *held == event.head && *by == l.head)
            });
            if !lifted {
                holds.push((seq, event));
            }
        }
    }
    if holds.is_empty() {
        return Ok(Vec::new());
    }
    let mut st = conn.prepare(
        "SELECT seq FROM card_ac WHERE card_id = ?1 \
         AND (status = 'met' OR (?2 = 0 AND status <> 'withdrawn'))",
    )?;
    let counted = st
        .query_map(params![card_id, met_only], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    holds.retain(|(seq, _)| counted.contains(seq));
    holds.sort_by_key(|(seq, event)| (*seq, event.event_id));
    Ok(holds
        .into_iter()
        .map(|(seq, event)| (seq, event.clone()))
        .collect())
}

/// Why a finish may drop the standing hold on a criterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseBasis {
    /// `--release-hold`: the criterion is met or every reviewer that holds it ended
    /// (SPEC-20261218-verdict-hold-release).
    Evidence,
    /// `--withdraw` of a criterion that a `withdraw-criteria:` line of a `USER-DECISION` note
    /// lists (SPEC-20261226-landed-card-close REQ-3).
    Withdrawn,
    /// `card split`: the open criterion moves to a new card, where it stays open
    /// (SPEC-20261226-landed-card-close D-3).
    Moved,
}

/// A hold a finish may release, in the call that closes the card. The caller made the proofs the
/// ledger cannot make (git, the session registry, the note text); the transaction checks them
/// against the holds as they stand when it writes.
#[derive(Debug, Clone)]
pub struct HoldRelease {
    /// The criterion whose hold is released.
    pub seq: i64,
    /// The `note_id` of the `USER-DECISION` note of the card; `None` for a move.
    pub note: Option<i64>,
    /// The reviewer sessions the caller proved ended (read for [`ReleaseBasis::Evidence`]).
    pub ended: Vec<String>,
    /// Why the hold may be dropped.
    pub basis: ReleaseBasis,
}

/// How a release was proven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReleaseRoute {
    /// The criterion is `met` with an evidence reference.
    Met,
    /// Every holding reviewer ended and another reviewer's PASS leaves the criterion out of `open`.
    Ended,
    /// The call withdraws the criterion on a decision note that lists it.
    Withdrawn,
    /// The call closes the card after the criterion moved to a new card.
    Moved,
}

impl ReleaseRoute {
    fn word(self) -> &'static str {
        match self {
            ReleaseRoute::Met => "met",
            ReleaseRoute::Ended => "ended",
            ReleaseRoute::Withdrawn => "withdrawn",
            ReleaseRoute::Moved => "moved",
        }
    }
}

/// The holds a finish releases: `(criterion, the PASS that held it, the proof used)`.
type Lifted = Vec<(i64, VerdictEvent, ReleaseRoute)>;

/// The holds `releases` release, as `(criterion, holding PASS, route)` (one row per PASS that
/// holds the criterion), or the refusal. `contains` holds the `(held head, later head)` pairs git
/// showed, the other reviewers' PASS heads included. Reads the ledger only, so it runs before the
/// first write.
fn release_holds(
    conn: &Connection,
    card_id: i64,
    by: &str,
    releases: &[HoldRelease],
    contains: &[(String, String)],
    holds: &[(i64, VerdictEvent)],
    met: &[(i64, String)],
) -> Result<Result<Lifted, WorkflowError>, LedgerError> {
    let refused = |why: String| Ok(Err(WorkflowError::FinishRefused(why)));
    if by != LEADER_BY {
        return refused(format!(
            "only the leader releases a verdict hold: give --by {LEADER_BY}; nothing was changed"
        ));
    }
    let events = verdict_events(conn, card_id)?;
    let mut out = Vec::new();
    for (n, release) in releases.iter().enumerate() {
        let seq = release.seq;
        if releases[..n].iter().any(|earlier| earlier.seq == seq) {
            return refused(format!(
                "criterion {seq} is named twice by --release-hold; nothing was changed"
            ));
        }
        let standing: Vec<&(i64, VerdictEvent)> = holds.iter().filter(|(s, _)| *s == seq).collect();
        // A withdrawal or a move takes the criterion off this card whether or not a verdict
        // holds it, so there is nothing to prove beyond what the caller read.
        let dropped = match release.basis {
            ReleaseBasis::Evidence => None,
            ReleaseBasis::Withdrawn => Some(ReleaseRoute::Withdrawn),
            ReleaseBasis::Moved => Some(ReleaseRoute::Moved),
        };
        if let Some(route) = dropped {
            out.extend(standing.iter().map(|(_, held)| (seq, held.clone(), route)));
            continue;
        }
        if standing.is_empty() {
            return refused(format!(
                "criterion {seq} has no standing verdict hold to release; nothing was changed"
            ));
        }
        let evidence: Option<String> = conn
            .query_row(
                "SELECT evidence_ref FROM card_ac WHERE card_id = ?1 AND seq = ?2 \
                 AND status = 'met'",
                params![card_id, seq],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        // The same call's `--met N=REF` is the Met proof too (REQ-7): a card whose reservation
        // ended cannot take `card criterion`, so the close writes the evidence itself. It is
        // tried after the ended-reviewer proof, which keeps the route a release names.
        let called = met
            .iter()
            .any(|(s, text)| *s == seq && !text.trim().is_empty());
        let route = if evidence.is_some_and(|text| !text.trim().is_empty()) {
            Some(ReleaseRoute::Met)
        } else if standing.iter().all(|(_, held)| {
            release
                .ended
                .iter()
                .any(|gone| gone.eq_ignore_ascii_case(&held.reviewer))
                && events.iter().any(|other| {
                    other.pass
                        && !standing
                            .iter()
                            .any(|(_, h)| h.reviewer.eq_ignore_ascii_case(&other.reviewer))
                        && !other.open.contains(&seq)
                        && (other.head == held.head
                            || contains
                                .iter()
                                .any(|(inner, outer)| *inner == held.head && *outer == other.head))
                })
        }) {
            Some(ReleaseRoute::Ended)
        } else if called {
            Some(ReleaseRoute::Met)
        } else {
            None
        };
        let Some(route) = route else {
            return refused(format!(
                "criterion {seq} has no release evidence: it is not met with an evidence \
                 reference, and not every reviewer that holds it is proven ended with another \
                 reviewer's PASS of an equal or containing head that leaves it out of open; \
                 nothing was changed"
            ));
        };
        for (_, held) in standing {
            out.push((seq, held.clone(), route));
        }
    }
    Ok(Ok(out))
}

// ---- finish ------------------------------------------------------------------------------------

/// What a finish closes on. The git proof of a landing is made by the caller before the call:
/// the ledger never spawns a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinishEvidence<'a> {
    /// A landed head the caller proved to be inside the integration branch tip.
    Landing { head: &'a str, tip: &'a str },
    /// The card has a merged pull request link, which is the evidence the schema accepts.
    MergedPr,
    /// A report file the caller checked (research and audit cards).
    Report { path: &'a str },
    /// A report or decision note of the card, by its `ref` (research and audit cards).
    Note { reference: &'a str },
}

/// A card after [`finish`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub card_id: i64,
    /// The state the card had before the call.
    pub from: String,
    /// Whether the call closed the card. `false` for a landing-only call: an open criterion had
    /// no met option, so only the landing was recorded and [`Finished::open_criteria`] names
    /// what is still open.
    pub closed: bool,
    /// The state the card has after the call (`done` when it closed, `from` otherwise).
    pub state: String,
    pub rev: i64,
    /// When the card closed; `None` for a landing-only call.
    pub closed_at: Option<i64>,
    /// The numbers of the criteria that are still open after the call (empty when it closed).
    pub open_criteria: Vec<i64>,
    /// The reservation the card had before the call, when it had one.
    pub previous: Option<Reservation>,
    /// Whether that reservation was marked `released` by the call.
    pub released: bool,
    /// The events the call wrote: the landing event (unless the same head is already recorded
    /// or a merged pull request is the evidence) and, when the card closed, the finish event.
    pub events: i64,
}

/// The reservation rule of [`finish`] as a pure function: `finish` passes a reservation the
/// caller holds and one whose lease has ended at `now` (the lease-end second itself counts as
/// ended, as in [`reservation::lease_ended`]); another session's live lease is refused. A caller
/// without a session id holds nothing, so only an ended lease passes.
pub fn finish_gate(
    held: &Reservation,
    session: Option<&str>,
    now: i64,
) -> Result<(), WorkflowError> {
    if session == Some(held.holder.as_str()) || reservation::lease_ended(held.lease_until, now) {
        Ok(())
    } else {
        Err(WorkflowError::FinishHeld {
            card_id: held.card_id,
            holder: held.holder.clone(),
            generation: held.generation,
            lease_until: held.lease_until,
            now,
        })
    }
}

/// The `--by` of the leader: only it, or the holder of the card, may record a landing that
/// closes nothing (`card finish` with an open criterion and no met option for it).
pub const LEADER_BY: &str = "leader";

/// What the checks of a finish decided: everything the writes need, and nothing written.
#[derive(Debug, Clone)]
struct FinishPlan {
    from: String,
    newest_generation: i64,
    previous: Option<Reservation>,
    uncovered: Vec<i64>,
    landing_only: bool,
    record_landing: bool,
}

/// The checks of [`finish`] that need no ledger: the shape of `by`, of each met option, of each
/// withdraw entry and of the evidence.
fn finish_input_checks(
    by: &str,
    met: &[(i64, String)],
    evidence: &FinishEvidence<'_>,
    withdrawals: &[(i64, String)],
) -> Result<(), WorkflowError> {
    one_line("the by", by, MAX_AUTHOR_CHARS).map_err(WorkflowError::InvalidInput)?;
    for (n, (seq, text)) in met.iter().enumerate() {
        if *seq < 1 {
            return Err(WorkflowError::InvalidInput(
                "a criterion number is 1 or more".into(),
            ));
        }
        one_line("the evidence", text, MAX_LINE_CHARS).map_err(WorkflowError::InvalidInput)?;
        if met[..n].iter().any(|(earlier, _)| earlier == seq) {
            return Err(WorkflowError::FinishRefused(format!(
                "criterion {seq} is named twice by --met; each open criterion takes one"
            )));
        }
    }
    for (n, (seq, reason)) in withdrawals.iter().enumerate() {
        if *seq < 1 {
            return Err(WorkflowError::InvalidInput(
                "a criterion number is 1 or more".into(),
            ));
        }
        one_line("the reason", reason, MAX_LINE_CHARS).map_err(WorkflowError::InvalidInput)?;
        if withdrawals[..n].iter().any(|(earlier, _)| earlier == seq) {
            return Err(WorkflowError::FinishRefused(format!(
                "criterion {seq} is named twice by --withdraw; each open criterion takes one"
            )));
        }
        if met.iter().any(|(named, _)| named == seq) {
            return Err(WorkflowError::FinishRefused(format!(
                "criterion {seq} is named by both --met and --withdraw; each open criterion \
                 takes one of the two"
            )));
        }
    }
    let screened = match evidence {
        // The path is stored in its resolved form, which a link or a symlinked parent (`/var` on
        // macOS) can make longer than the 500 characters the caller was typed; the caller
        // applies that limit to what was typed.
        FinishEvidence::Report { path: given } => {
            one_line("the report path", given, MAX_STORED_PATH_CHARS)
        }
        FinishEvidence::Note { reference } => one_line("the note ref", reference, MAX_LINE_CHARS),
        FinishEvidence::Landing { .. } | FinishEvidence::MergedPr => Ok(()),
    };
    screened.map_err(WorkflowError::InvalidInput)?;
    Ok(())
}

/// Every ledger check of [`finish`], in one place and with no write: the write transaction runs
/// it first, and [`finish_preflight`] runs it with nothing held, so the two cannot drift.
#[allow(clippy::too_many_arguments)]
fn finish_plan(
    conn: &Connection,
    card_id: i64,
    session: Option<&str>,
    by: &str,
    evidence: &FinishEvidence<'_>,
    met: &[(i64, String)],
    generation: Option<i64>,
    held: &[i64],
    withdrawals: &[(i64, String)],
    now: i64,
) -> Result<Result<FinishPlan, WorkflowError>, LedgerError> {
    let refused = |why: String| Ok(Err(WorkflowError::FinishRefused(why)));
    if !card_exists(conn, card_id)? {
        return Ok(Err(WorkflowError::CardNotFound(card_id)));
    }
    let from = card_state(conn, card_id)?;
    if !matches!(from.as_str(), "ready" | "active" | "review") {
        return Ok(Err(WorkflowError::WrongState {
            card_id,
            state: from,
            needs: "ready, active or review",
            action: "finished",
        }));
    }
    // The generation of the newest reservation, released and expired ones included (a ready
    // card keeps the number of the reservation it had; a card that never had one is at 0).
    let newest_generation: i64 = conn.query_row(
        "SELECT COALESCE(MAX(generation), 0) FROM reservation WHERE card_id = ?1",
        [card_id],
        |r| r.get(0),
    )?;
    if let Some(given) = generation {
        if given != newest_generation {
            return refused(format!(
                "--generation {given} does not match generation {newest_generation}, the \
                 card's newest reservation (0 when it never had one); nothing was changed"
            ));
        }
    }
    let previous = reservation::current(conn, card_id)?;
    if let Some(held) = &previous {
        // A lane holds its review card with a live lease right after it reported the merge
        // ready, and that is when the leader closes it: a landing git proved passes for the
        // leader word or the holder session, and the holder's reservation is released below
        // like any other.
        let owner = by == LEADER_BY || session == Some(held.holder.as_str());
        let proven_review =
            from == "review" && owner && matches!(evidence, FinishEvidence::Landing { .. });
        if !proven_review {
            if let Err(e) = finish_gate(held, session, now) {
                return Ok(Err(e));
            }
        }
    }
    // Every open criterion is named by exactly one met option, and only open ones are. A criterion
    // a verdict holds open counts as open even when it is marked met
    // (SPEC-20261126-land-open-criteria): the landing opens it again.
    let open: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT seq, status FROM card_ac WHERE card_id = ?1 AND status IN ('open', 'met') \
             ORDER BY seq",
        )?;
        let rows = stmt.query_map([card_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|(seq, status)| status == "open" || held.contains(seq))
            .map(|(seq, _)| seq)
            .collect()
    };
    // A criterion the call withdraws must be open now (REQ-5 of
    // SPEC-20261216-finish-withdraw-criteria): the close marks it withdrawn, and it counts out
    // of the close's tally from here on.
    if let Some((seq, _)) = withdrawals.iter().find(|(seq, _)| !open.contains(seq)) {
        return refused(format!(
            "criterion {seq} is not an open criterion of C-{card_id}; --withdraw names open \
             criteria only"
        ));
    }
    let open: Vec<i64> = open
        .into_iter()
        .filter(|seq| !withdrawals.iter().any(|(w, _)| w == seq))
        .collect();
    if let Some((seq, _)) = met.iter().find(|(seq, _)| !open.contains(seq)) {
        return refused(format!(
            "criterion {seq} is not an open criterion of C-{card_id}; --met names open criteria only"
        ));
    }
    // An open criterion with no met option: a card that closes on a landing records the
    // landing and says what is open; a report or a verdict closes the card or nothing.
    let uncovered: Vec<i64> = open
        .iter()
        .copied()
        .filter(|seq| !met.iter().any(|(named, _)| named == seq))
        .collect();
    let landing_only = !uncovered.is_empty()
        && matches!(
            evidence,
            FinishEvidence::Landing { .. } | FinishEvidence::MergedPr
        );
    // A call with --withdraw closes the card (REQ-5): a criterion left open is a refusal, so
    // the withdrawal is never the half-applied record of a landing-only call.
    if !withdrawals.is_empty() {
        if let Some(seq) = uncovered.first() {
            return refused(format!(
                "criterion {seq} is an open criterion and no --met names it; --withdraw closes \
                 the card, so every remaining open criterion takes one --met N=REF"
            ));
        }
    }
    if landing_only {
        let holder = previous
            .as_ref()
            .is_some_and(|held| session == Some(held.holder.as_str()));
        if by != LEADER_BY && !holder {
            return refused(format!(
                "a call that records a landing and closes nothing is for the leader or the \
                 holder of the card: give --by {LEADER_BY}, or call with the holder's session; \
                 nothing was changed"
            ));
        }
    }
    if let (false, Some(seq)) = (landing_only, uncovered.first()) {
        return refused(format!(
            "criterion {seq} is an open criterion and no --met names it; every open criterion needs one --met N=REF"
        ));
    }
    if !landing_only {
        let already_met: i64 = conn.query_row(
            "SELECT count(*) FROM card_ac WHERE card_id = ?1 AND status = 'met'",
            [card_id],
            |r| r.get(0),
        )?;
        if already_met + (met.len() as i64) == 0 {
            return refused("the card has no acceptance criterion that is met".into());
        }
    }
    // The evidence the card layer could not check against the ledger.
    let mut record_landing = true;
    match evidence {
        FinishEvidence::Landing { head, .. } => {
            let recorded: i64 = conn.query_row(
                "SELECT count(*) FROM event WHERE card_id = ?1 AND kind = 'card.landed' \
                 AND json_extract(payload, '$.head') = ?2",
                params![card_id, head],
                |r| r.get(0),
            )?;
            record_landing = recorded == 0;
        }
        FinishEvidence::MergedPr => {
            let linked: i64 = conn.query_row(
                "SELECT count(*) FROM card_link WHERE from_card = ?1 AND kind = 'pr' \
                 AND state = 'active' AND pr_state = 'merged'",
                [card_id],
                |r| r.get(0),
            )?;
            if linked == 0 {
                return refused("no merged pull request is linked to the card".into());
            }
            record_landing = false;
        }
        FinishEvidence::Note { reference } => {
            let kind: Option<String> = conn
                .query_row(
                    "SELECT kind FROM card_note WHERE card_id = ?1 AND ref = ?2",
                    params![card_id, reference],
                    |r| r.get(0),
                )
                .optional()?;
            match kind.as_deref() {
                None => {
                    return refused(format!(
                        "the card has no note with ref {reference:?}; --evidence-note names a report or decision note of this card"
                    ))
                }
                Some("report" | "decision") => {}
                Some(other) => {
                    return refused(format!(
                        "note {reference:?} is a {other} note; --evidence-note needs a report or decision note of this card"
                    ))
                }
            }
        }
        FinishEvidence::Report { .. } => {}
    }
    Ok(Ok(FinishPlan {
        from,
        newest_generation,
        previous,
        uncovered,
        landing_only,
        record_landing,
    }))
}

// ---- the verdict record (SPEC-20261123-landing-reads-verdict) ---------------------------------

/// The event kind of one verdict.
pub const VERDICT_KIND: &str = "card.verdict";

/// One step of the check receipt a verdict cites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerdictStep {
    pub name: String,
    pub exit: i64,
}

/// The check receipt a verdict cites: the head it was made on and each step with its exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerdictReceipt {
    pub head: String,
    pub steps: Vec<VerdictStep>,
}

impl VerdictReceipt {
    fn json(&self) -> serde_json::Value {
        json!({
            "head": self.head,
            "steps": self.steps.iter()
                .map(|s| json!({"name": s.name, "exit": s.exit}))
                .collect::<Vec<_>>(),
        })
    }

    fn from_json(v: &serde_json::Value) -> Option<VerdictReceipt> {
        let head = v.get("head")?.as_str()?.to_string();
        let steps = v
            .get("steps")?
            .as_array()?
            .iter()
            .map(|s| {
                Some(VerdictStep {
                    name: s.get("name")?.as_str()?.to_string(),
                    exit: s.get("exit")?.as_i64()?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(VerdictReceipt { head, steps })
    }
}

/// What `card verdict` records.
#[derive(Debug, Clone)]
pub struct NewVerdict<'a> {
    pub head: &'a str,
    pub base: &'a str,
    pub pass: bool,
    pub tier: u8,
    pub evidence: &'a str,
    pub receipt: Option<&'a VerdictReceipt>,
    /// The session that records the verdict, read from the host's session id.
    pub reviewer: &'a str,
    /// The criteria this verdict holds open, sorted and without repeats
    /// (SPEC-20261126-land-open-criteria): `card land` marks none of them met and keeps the card
    /// open. Empty for a verdict that holds nothing.
    pub open: &'a [i64],
}

/// One verdict event as `card land` reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerdictEvent {
    pub event_id: i64,
    pub reviewer: String,
    pub head: String,
    pub base: String,
    pub pass: bool,
    pub tier: u8,
    pub evidence: String,
    pub receipt: Option<VerdictReceipt>,
    /// The criteria this verdict holds open.
    pub open: Vec<i64>,
}

/// The answer of [`record_verdict`]: the event and whether this call wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerdictRecorded {
    pub event_id: i64,
    pub written: bool,
}

/// What a reviewer measured about the review itself (card C-935): the defects found and whether
/// the findings were written down before the verdict was chosen. Each part is optional, and a
/// verdict recorded without them has no key for them, so an earlier call still finds its event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VerdictMeasure {
    /// The defects found: blocking, then non-blocking.
    pub defects: Option<(u32, u32)>,
    /// Whether the findings were written before the verdict.
    pub findings_first: Option<bool>,
}

impl VerdictMeasure {
    /// Whether nothing was measured.
    pub fn is_empty(&self) -> bool {
        self.defects.is_none() && self.findings_first.is_none()
    }
}

/// The measure a stored verdict payload holds: the parts it does not have, or that do not read as
/// numbers or a boolean, stay `None`.
pub fn verdict_measure_of(payload: &serde_json::Value) -> VerdictMeasure {
    let count = |key: &str| {
        payload
            .get("defects")?
            .get(key)?
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
    };
    VerdictMeasure {
        defects: count("blocking").zip(count("non_blocking")),
        findings_first: payload.get("findings_first").and_then(|v| v.as_bool()),
    }
}

impl NewVerdict<'_> {
    fn payload(&self, measure: &VerdictMeasure) -> serde_json::Value {
        let mut payload = json!({
            "head": self.head, "base": self.base,
            "verdict": if self.pass { "pass" } else { "fail" },
            "tier": self.tier, "evidence": self.evidence,
            "receipt": self.receipt.map(VerdictReceipt::json),
            "reviewer": self.reviewer,
            "host": reservation::session_host(),
        });
        // No key for no hold, so a repeat of an earlier verdict still finds its event.
        if !self.open.is_empty() {
            payload["open"] = json!(self.open);
        }
        // The same for the measure: a call without it writes the payload it always wrote.
        if let Some((blocking, non_blocking)) = measure.defects {
            payload["defects"] = json!({"blocking": blocking, "non_blocking": non_blocking});
        }
        if let Some(first) = measure.findings_first {
            payload["findings_first"] = json!(first);
        }
        payload
    }
}

/// The stored `open` of a verdict: absent is no hold; anything but a list of positive numbers is
/// unreadable, and then the whole event is no verdict.
fn held_of(payload: &serde_json::Value) -> Option<Vec<i64>> {
    match payload.get("open") {
        None => Some(Vec::new()),
        Some(open) => open
            .as_array()?
            .iter()
            .map(|n| n.as_i64().filter(|n| *n >= 1))
            .collect(),
    }
}

/// Why a verdict cannot hold `verdict.open`, or `None` when it can: only a PASS holds, and only
/// criteria the card has and has not withdrawn.
fn hold_refusal(
    conn: &Connection,
    card_id: i64,
    verdict: &NewVerdict<'_>,
) -> Result<Option<String>, LedgerError> {
    if !verdict.open.is_empty() && !verdict.pass {
        return Ok(Some(
            "--open is only for a `pass` verdict: a `fail` verdict already stops the landing; \
             nothing was written"
                .to_string(),
        ));
    }
    let name = format!("C-{card_id}");
    for seq in verdict.open {
        let status: Option<String> = conn
            .query_row(
                "SELECT status FROM card_ac WHERE card_id = ?1 AND seq = ?2",
                params![card_id, seq],
                |r| r.get(0),
            )
            .optional()?;
        match status.as_deref() {
            None => {
                return Ok(Some(format!(
                    "--open names criterion {seq}, and {name} has no such criterion; nothing was \
                     written"
                )))
            }
            Some("withdrawn") => {
                return Ok(Some(format!(
                    "--open names criterion {seq}, which is withdrawn on {name}; nothing was \
                     written"
                )))
            }
            Some(_) => {}
        }
    }
    Ok(None)
}

fn verdict_from_row(event_id: i64, actor: &str, payload: &str) -> Option<VerdictEvent> {
    let v: serde_json::Value = serde_json::from_str(payload).ok()?;
    let word = v.get("verdict")?.as_str()?;
    let pass = match word {
        "pass" => true,
        "fail" => false,
        _ => return None,
    };
    let receipt = match v.get("receipt") {
        Some(r) if !r.is_null() => Some(VerdictReceipt::from_json(r)?),
        _ => None,
    };
    Some(VerdictEvent {
        event_id,
        reviewer: v
            .get("reviewer")
            .and_then(|r| r.as_str())
            .unwrap_or(actor)
            .to_string(),
        head: v.get("head")?.as_str()?.to_string(),
        base: v.get("base")?.as_str()?.to_string(),
        pass,
        tier: u8::try_from(v.get("tier")?.as_u64()?).ok()?,
        evidence: v.get("evidence")?.as_str()?.to_string(),
        receipt,
        open: held_of(&v)?,
    })
}

/// Whether `verdict` is a PASS that holds other criteria than the newest verdict of its reviewer
/// on its head, that one a PASS too. A FAIL in between is never undone by a repeat.
fn changes_a_hold(
    conn: &Connection,
    card_id: i64,
    verdict: &NewVerdict<'_>,
) -> Result<bool, LedgerError> {
    let events = verdict_events(conn, card_id)?;
    let newest = events
        .iter()
        .rev()
        .find(|e| e.head == verdict.head && e.reviewer.eq_ignore_ascii_case(verdict.reviewer));
    Ok(verdict.pass && newest.is_some_and(|e| e.pass && e.open != verdict.open))
}

/// Appends one `card.verdict` event of the card, or finds the one a repeat of the same call
/// wrote (the same head, base, verdict, tier, evidence, receipt and reviewer): then nothing is
/// written, unless the call changes the reviewer's hold ([`changes_a_hold`]). The checks of the
/// values (hex shape, commits, secret screen) are the caller's.
pub fn record_verdict(
    w: &mut WriteLedger,
    card_id: i64,
    verdict: &NewVerdict<'_>,
) -> Result<VerdictRecorded, WorkflowError> {
    record_verdict_with(w, card_id, verdict, &VerdictMeasure::default())
}

/// [`record_verdict`] with what the reviewer measured about the review (card C-935). A repeat is
/// the same call with the same measure; a call with other counts is another event, and the
/// readers of the measure take the newest event of a reviewer on a head.
pub fn record_verdict_with(
    w: &mut WriteLedger,
    card_id: i64,
    verdict: &NewVerdict<'_>,
    measure: &VerdictMeasure,
) -> Result<VerdictRecorded, WorkflowError> {
    one_line("the evidence", verdict.evidence, MAX_LINE_CHARS)
        .map_err(WorkflowError::InvalidInput)?;
    one_line("the reviewer", verdict.reviewer, MAX_AUTHOR_CHARS)
        .map_err(WorkflowError::InvalidInput)?;
    let payload = verdict.payload(measure);
    w.with_write_tx(|tx, now| {
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM card WHERE card_id = ?1)",
            [card_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Ok(Err(WorkflowError::CardNotFound(card_id)));
        }
        // SPEC-20261122-card-roles REQ-2 and REQ-6: the writer of a verdict is none of the
        // card's authors and, when the leader assigned an auditor, is that auditor. Read in the
        // write transaction, so a reservation or an assignment made in between cannot slip by.
        if let Some(why) = verdict_writer_refusal(tx, card_id, verdict.reviewer)? {
            return Ok(Err(WorkflowError::InvalidInput(why)));
        }
        let mut st = tx.prepare(
            "SELECT event_id, payload FROM event WHERE card_id = ?1 AND kind = ?2 \
             ORDER BY event_id",
        )?;
        let rows = st.query_map(params![card_id, VERDICT_KIND], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut repeated = None;
        for row in rows {
            let (event_id, text) = row?;
            if serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .as_ref()
                == Some(&payload)
            {
                repeated = Some(event_id);
            }
        }
        drop(st);
        // A repeat of an earlier call writes nothing, unless it changes what the reviewer holds
        // now: a hold set again after a release, or a release repeated after a new hold.
        if let Some(event_id) = repeated {
            if !changes_a_hold(tx, card_id, verdict)? {
                return Ok(Ok(VerdictRecorded {
                    event_id,
                    written: false,
                }));
            }
        }
        // Judged after the repeat above: a repeat writes nothing, so a criterion withdrawn since
        // does not turn it into a refusal.
        if let Some(why) = hold_refusal(tx, card_id, verdict)? {
            return Ok(Err(WorkflowError::InvalidInput(why)));
        }
        reservation::add_event(tx, now, verdict.reviewer, card_id, VERDICT_KIND, &payload)?;
        let event_id = tx.last_insert_rowid();
        // The card waited in `review` for this verdict; its lane needs time to act on it
        // (SPEC-20261125-review-lease-hold REQ-2). Only a verdict that was written extends.
        reservation::hold_in_tx(
            tx,
            now,
            card_id,
            reservation::VERDICT_HOLD_SECS,
            verdict.reviewer,
            "verdict",
        )?;
        Ok(Ok(VerdictRecorded {
            event_id,
            written: true,
        }))
    })?
}

/// The event kind of a defect that a check outside the review exposed on a passed card
/// (`card exposed`, card C-935).
pub const EXPOSED_KIND: &str = "card.exposed";

/// The runs a defect can be exposed by.
pub const EXPOSURE_KINDS: [&str; 2] = ["ci", "release"];

/// What `card exposed` records: a CI or release run that found `defects` defects in the work of a
/// card whose head the review passed.
#[derive(Debug, Clone)]
pub struct NewExposure<'a> {
    /// `ci` or `release` ([`EXPOSURE_KINDS`]).
    pub kind: &'a str,
    /// The run, as its host names it (one line).
    pub run: &'a str,
    /// The head the run judged (40 lowercase hex); the newest passed head of the card when `None`.
    pub head: Option<&'a str>,
    /// How many defects the run exposed.
    pub defects: u32,
    /// The session that records it (`user` when it has none).
    pub actor: &'a str,
}

/// The answer of [`record_exposure`]: the event, whether this call wrote it, and the head it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExposureRecorded {
    pub event_id: i64,
    pub written: bool,
    pub head: String,
}

/// Appends one `card.exposed` event of the card, or finds the one an earlier call of the same
/// card, kind and run wrote: then nothing is written (the run is counted once, whatever its
/// other values say). The card needs a readable PASS verdict, because a defect is exposed *after*
/// a pass; the head the call names defaults to the newest passed head.
pub fn record_exposure(
    w: &mut WriteLedger,
    card_id: i64,
    exposure: &NewExposure<'_>,
) -> Result<ExposureRecorded, WorkflowError> {
    if !EXPOSURE_KINDS.contains(&exposure.kind) {
        return Err(WorkflowError::InvalidInput(format!(
            "the kind of an exposure is `ci` or `release`, not `{}`; nothing was written",
            exposure.kind
        )));
    }
    if exposure.run.trim().is_empty() {
        return Err(WorkflowError::InvalidInput(
            "the run is empty: name the run that exposed the defects; nothing was written"
                .to_string(),
        ));
    }
    one_line("the run", exposure.run, MAX_LINE_CHARS).map_err(WorkflowError::InvalidInput)?;
    one_line("the actor", exposure.actor, MAX_AUTHOR_CHARS).map_err(WorkflowError::InvalidInput)?;
    w.with_write_tx(|tx, now| {
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM card WHERE card_id = ?1)",
            [card_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Ok(Err(WorkflowError::CardNotFound(card_id)));
        }
        // The run is counted once: an earlier event of the same kind and run answers.
        let mut st = tx.prepare(
            "SELECT event_id, payload FROM event WHERE card_id = ?1 AND kind = ?2 \
             ORDER BY event_id",
        )?;
        let rows = st.query_map(params![card_id, EXPOSED_KIND], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut earlier = None;
        for row in rows {
            let (event_id, text) = row?;
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            if v.get("kind").and_then(|k| k.as_str()) == Some(exposure.kind)
                && v.get("run").and_then(|k| k.as_str()) == Some(exposure.run)
            {
                let head = v
                    .get("head")
                    .and_then(|h| h.as_str())
                    .unwrap_or_default()
                    .to_string();
                earlier = Some((event_id, head));
                break;
            }
        }
        drop(st);
        if let Some((event_id, head)) = earlier {
            return Ok(Ok(ExposureRecorded {
                event_id,
                written: false,
                head,
            }));
        }
        let passed = verdict_events(tx, card_id)?
            .into_iter()
            .rev()
            .find(|e| e.pass);
        let Some(passed) = passed else {
            return Ok(Err(WorkflowError::InvalidInput(format!(
                "C-{card_id} has no PASS verdict, and a defect is exposed after a pass: record \
                 the verdict with `moai card verdict` first; nothing was written"
            ))));
        };
        let head = exposure.head.unwrap_or(&passed.head).to_string();
        let payload = json!({
            "kind": exposure.kind, "run": exposure.run, "head": head,
            "defects": exposure.defects,
        });
        reservation::add_event(tx, now, exposure.actor, card_id, EXPOSED_KIND, &payload)?;
        let event_id = tx.last_insert_rowid();
        Ok(Ok(ExposureRecorded {
            event_id,
            written: true,
            head,
        }))
    })?
}

/// The event kind of an audit assignment (`card assign`, SPEC-20261122-card-roles).
pub const AUDIT_ASSIGNED_KIND: &str = "card.audit_assigned";

/// Why a session may not write a verdict of the card ([`verdict_writer_block`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerdictWriterBlock {
    /// The session holds or ever held a reservation of the card.
    Author,
    /// An auditor was assigned and it is another session: its identity as assigned.
    OtherAuditor(String),
}

/// The reason a session may not write a verdict of the card, or `None` when it may: it holds or
/// ever held a reservation of the card (the agent that implemented a change never writes its
/// verdict), or an auditor was assigned and it is another session.
fn verdict_writer_refusal(
    conn: &Connection,
    card_id: i64,
    reviewer: &str,
) -> Result<Option<String>, LedgerError> {
    Ok(verdict_writer_block(conn, card_id, reviewer)?.map(|block| block.refusal(card_id)))
}

impl VerdictWriterBlock {
    /// The refusal text of a verdict write that this block stops.
    pub fn refusal(&self, card_id: i64) -> String {
        let name = format!("C-{card_id}");
        match self {
            VerdictWriterBlock::Author => format!(
                "this session held {name}, and the agent that implemented a change never writes \
                 its verdict; nothing was written"
            ),
            VerdictWriterBlock::OtherAuditor(auditor) => format!(
                "the auditor assigned to {name} is {auditor}, not this session; nothing was \
                 written"
            ),
        }
    }
}

/// The typed form of [`verdict_writer_refusal`]: why `reviewer` may not write a verdict of the
/// card, or `None` when it may. `card verdict` reads it again after a refusal, to say more about
/// the assigned auditor (SPEC-20261206-dead-session-blockers REQ-3).
pub fn verdict_writer_block(
    conn: &Connection,
    card_id: i64,
    reviewer: &str,
) -> Result<Option<VerdictWriterBlock>, LedgerError> {
    let holders = reservation_holders(conn, card_id)?;
    if holders
        .iter()
        .any(|h| crate::trailers::same_identity(h, reviewer))
    {
        return Ok(Some(VerdictWriterBlock::Author));
    }
    let assigned: Option<String> = conn
        .query_row(
            "SELECT payload FROM event WHERE card_id = ?1 AND kind = ?2 \
             ORDER BY event_id DESC LIMIT 1",
            params![card_id, AUDIT_ASSIGNED_KIND],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| v.get("auditor")?.as_str().map(str::to_string));
    Ok(match assigned {
        Some(auditor) if !crate::trailers::same_identity(&auditor, reviewer) => {
            Some(VerdictWriterBlock::OtherAuditor(auditor))
        }
        _ => None,
    })
}

/// The verdict events of the card, oldest first. A row whose payload is not a verdict (a hand
/// written row) is left out.
pub fn verdict_events(conn: &Connection, card_id: i64) -> Result<Vec<VerdictEvent>, LedgerError> {
    let mut st = conn.prepare(
        "SELECT event_id, actor, payload FROM event WHERE card_id = ?1 AND kind = ?2 \
         ORDER BY event_id",
    )?;
    let rows = st.query_map(params![card_id, VERDICT_KIND], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (event_id, actor, payload) = row?;
        out.extend(verdict_from_row(event_id, &actor, &payload));
    }
    Ok(out)
}

/// Every session that held a reservation of the card, in any generation and status.
pub fn reservation_holders(conn: &Connection, card_id: i64) -> Result<Vec<String>, LedgerError> {
    let mut st =
        conn.prepare("SELECT DISTINCT holder FROM reservation WHERE card_id = ?1 ORDER BY holder")?;
    let holders = st
        .query_map([card_id], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(holders)
}

/// The `verdict` object of the newest `card.land_started` row of the card and head, when the
/// row has one: the verdict the landing relied on (REQ-15).
pub fn land_started_verdict(
    conn: &Connection,
    card_id: i64,
    head: &str,
) -> Result<Option<serde_json::Value>, LedgerError> {
    let text: Option<String> = conn
        .query_row(
            "SELECT json_extract(payload, '$.verdict') FROM event \
             WHERE card_id = ?1 AND kind = 'card.land_started' \
               AND json_extract(payload, '$.head') = ?2 \
               AND json_type(payload, '$.verdict') = 'object' \
             ORDER BY event_id DESC LIMIT 1",
            params![card_id, head],
            |r| r.get(0),
        )
        .optional()?;
    Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
}

/// The ledger row `card land` writes before it moves the integration branch (SPEC-20261121-ref-guard,
/// D-8): the free event kind `card.land_started` with the branch, the tip that was read, the
/// candidate head and the caller, and, when the landing relied on a verdict, that verdict
/// (SPEC-20261123-landing-reads-verdict, REQ-13). It is written in one transaction that runs
/// every check of [`finish`], so it is refused for the same reasons and a refused call leaves
/// no row; one row exists per card, head and tip (a rerun finds it and writes none). Returns
/// whether a row was written. A close refused after the move leaves the row as the ledger's
/// record of the move.
#[allow(clippy::too_many_arguments)]
pub fn record_land_started(
    w: &mut WriteLedger,
    card_id: i64,
    session: Option<&str>,
    by: &str,
    evidence: &FinishEvidence<'_>,
    met: &[(i64, String)],
    generation: Option<i64>,
    held: &[i64],
    branch: &str,
    from_tip: &str,
    verdict: Option<&serde_json::Value>,
) -> Result<bool, WorkflowError> {
    finish_input_checks(by, met, evidence, &[])?;
    w.with_write_tx(|tx, now| {
        let plan = finish_plan(
            tx,
            card_id,
            session,
            by,
            evidence,
            met,
            generation,
            held,
            &[],
            now,
        )?;
        if let Err(e) = plan {
            return Ok(Err(e));
        }
        let FinishEvidence::Landing { head, .. } = evidence else {
            return Ok(Ok(false));
        };
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM event WHERE card_id = ?1 AND kind = 'card.land_started' \
             AND json_extract(payload, '$.head') = ?2 AND json_extract(payload, '$.tip') = ?3)",
            params![card_id, head, from_tip],
            |r| r.get(0),
        )?;
        if exists {
            return Ok(Ok(false));
        }
        let mut payload = json!({"branch": branch, "tip": from_tip, "head": head, "by": by});
        if let Some(verdict) = verdict {
            payload["verdict"] = verdict.clone();
        }
        reservation::add_event(
            tx,
            now,
            session.unwrap_or("user"),
            card_id,
            "card.land_started",
            &payload,
        )?;
        Ok(Ok(true))
    })?
}

/// The ledger row `card drift --restore --apply` writes after it moved the integration branch back
/// to the commit the ledger recorded: the free event kind `card.tip_restored` on the card of the
/// landing that commit belongs to, with the branch, the tip it was moved from, the commit it was
/// moved to and the permission reference of the user's yes.
pub fn record_tip_restored(
    w: &mut WriteLedger,
    card_id: i64,
    by: &str,
    branch: &str,
    from: &str,
    to: &str,
    reference: &str,
) -> Result<(), WorkflowError> {
    w.with_write_tx(|tx, now| {
        reservation::add_event(
            tx,
            now,
            by,
            card_id,
            "card.tip_restored",
            &json!({"branch": branch, "from": from, "to": to, "reference": reference, "by": by}),
        )?;
        Ok(Ok(()))
    })?
}

/// What [`finish`] would refuse before its first write, asked without writing anything: the same
/// checks, run against the ledger as it is now. `Ok(())` is no promise: a call that gets in
/// between can change the ledger, and the write transaction checks again. `card land` uses it so
/// that a refusal comes before the integration branch moves.
#[allow(clippy::too_many_arguments)]
pub fn finish_preflight(
    conn: &Connection,
    card_id: i64,
    session: Option<&str>,
    by: &str,
    evidence: &FinishEvidence<'_>,
    met: &[(i64, String)],
    generation: Option<i64>,
    held: &[i64],
) -> Result<(), WorkflowError> {
    finish_input_checks(by, met, evidence, &[])?;
    let now: i64 = conn
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(LedgerError::from)?;
    finish_plan(
        conn,
        card_id,
        session,
        by,
        evidence,
        met,
        generation,
        held,
        &[],
        now,
    )??;
    Ok(())
}

/// Closes a `ready`, `active` or `review` card in one write transaction: each open criterion is
/// marked met with the reference `met` gives for it, the evidence is recorded, the card walks
/// the rows of the transition table to `done`, a held reservation is marked `released`, and two
/// events are written (`card.landed` and `card.finish`; only the finish event when the same head
/// is already recorded or a merged pull request is the evidence). The landing event records the
/// head, the tip, the generation of the card's newest reservation and `by`.
///
/// When an open criterion has no met option and the evidence is a landing (a `Landing` head or
/// a `MergedPr` link: a card that changes the repository), the call is a landing-only call: it
/// writes the landing event once (nothing when the same head is already recorded), changes
/// nothing else and answers `closed: false` with the open criteria. Report and note evidence
/// keep the refusal. A met option that names a criterion that is not open, or one twice, is
/// refused in both cases.
///
/// `generation`, when given, must equal the generation of the card's newest reservation (0 for a
/// card that never had one); another number is refused before any write.
///
/// This is not a fenced write: a fence refusal commits a `fence_reject` event and a finish
/// refusal must write nothing, so every check comes before the first write, inside the one
/// write transaction that takes the write lock first (`BEGIN IMMEDIATE`): of two calls that
/// reach one card at the same time the second reads the first one's result and is refused. A
/// `ready` card has no reservation, so none is made and no generation is spent.
///
/// A call that would close a card whose criteria a verdict still holds is refused
/// ([`verdict_hold_refusal`]); this call knows no ancestry, so only a newer PASS of the held head
/// lifts a hold.
pub fn finish(
    w: &mut WriteLedger,
    card_id: i64,
    session: Option<&str>,
    by: &str,
    evidence: &FinishEvidence<'_>,
    met: &[(i64, String)],
    generation: Option<i64>,
) -> Result<Finished, WorkflowError> {
    finish_with_ancestry(w, card_id, session, by, evidence, met, generation, &[], &[])
}

/// [`finish`], with the `(held head, later head)` pairs the caller proved with git: the later head
/// contains the held one, and the `--withdraw N=REASON` entries the close applies
/// (SPEC-20261216-finish-withdraw-criteria): each names an open criterion, which the close marks
/// `withdrawn` with its reason, out of the close's tally, in the same transaction.
#[allow(clippy::too_many_arguments)]
pub fn finish_with_ancestry(
    w: &mut WriteLedger,
    card_id: i64,
    session: Option<&str>,
    by: &str,
    evidence: &FinishEvidence<'_>,
    met: &[(i64, String)],
    generation: Option<i64>,
    contains: &[(String, String)],
    withdrawals: &[(i64, String)],
) -> Result<Finished, WorkflowError> {
    finish_releasing(
        w,
        card_id,
        session,
        by,
        evidence,
        met,
        generation,
        contains,
        withdrawals,
        &[],
    )
}

/// [`finish_with_ancestry`], with the `--release-hold N=NOTE` entries
/// (SPEC-20261218-verdict-hold-release): the leader releases the named standing holds in the call
/// that closes the card. Each release must have a standing hold and one of the two proofs
/// ([`release_holds`]); a call that closes nothing, or that also withdraws, is refused before any
/// write. A released hold writes one `card.hold_released` event per holding PASS, in the
/// transaction of the `card.finish` event. A hold no entry names refuses the close as before.
#[allow(clippy::too_many_arguments)]
pub fn finish_releasing(
    w: &mut WriteLedger,
    card_id: i64,
    session: Option<&str>,
    by: &str,
    evidence: &FinishEvidence<'_>,
    met: &[(i64, String)],
    generation: Option<i64>,
    contains: &[(String, String)],
    withdrawals: &[(i64, String)],
    releases: &[HoldRelease],
) -> Result<Finished, WorkflowError> {
    let by_evidence = releases.iter().any(|r| r.basis == ReleaseBasis::Evidence);
    if by_evidence && !withdrawals.is_empty() {
        return Err(WorkflowError::FinishRefused(
            "--release-hold and --withdraw cannot be used in one call; nothing was changed".into(),
        ));
    }
    // A hold is dropped as withdrawn or moved only for a criterion this call withdraws.
    if releases
        .iter()
        .any(|r| r.basis != ReleaseBasis::Evidence && !withdrawals.iter().any(|w| w.0 == r.seq))
    {
        return Err(WorkflowError::FinishRefused(
            "a hold is dropped for a criterion the call does not withdraw; nothing was changed"
                .into(),
        ));
    }
    finish_writing(
        w,
        card_id,
        session,
        by,
        evidence,
        met,
        generation,
        LandedVerdict::StartRow,
        false,
        &[],
        Some(contains),
        withdrawals,
        releases,
    )
}

/// Which verdict the `card.landed` event of a close names.
#[derive(Clone, Copy, Debug)]
pub enum LandedVerdict<'a> {
    /// The verdict of the newest start row of the head (what a close that judged nothing says).
    StartRow,
    /// The verdict this call relied on (or none): `card land` names what it read, so a rerun that
    /// judged the verdicts again before the move does not write the PASS an earlier call's start
    /// row names (SPEC-20261123-landing-reads-verdict, REQ-13).
    Relied(Option<&'a serde_json::Value>),
}

/// [`finish`], with the verdict the landing event names given by the caller. `keep_open` marks
/// the landing event as a slice that stays open on purpose (`card land --keep-open`,
/// SPEC-20261124-land-closes-card): the payload gets `keep_open` true, and `card next` does not
/// skip the card for it. `held` are the criteria the verdicts of the head hold open
/// (SPEC-20261126-land-open-criteria): the one that is `met` is `open` again after the landing
/// event is written, in the same transaction, and the event names the evidence it had. This is
/// the close of `card land`, which judges the holds of the landing itself (`held`), so it does not
/// read [`verdict_hold_refusal`].
#[allow(clippy::too_many_arguments)]
pub fn finish_naming(
    w: &mut WriteLedger,
    card_id: i64,
    session: Option<&str>,
    by: &str,
    evidence: &FinishEvidence<'_>,
    met: &[(i64, String)],
    generation: Option<i64>,
    named: LandedVerdict<'_>,
    keep_open: bool,
    held: &[i64],
) -> Result<Finished, WorkflowError> {
    finish_writing(
        w,
        card_id,
        session,
        by,
        evidence,
        met,
        generation,
        named,
        keep_open,
        held,
        None,
        &[],
        &[],
    )
}

/// The one write of [`finish`] and [`finish_naming`]. With `holds_contains` a call that would
/// close the card reads the verdict holds first, in the same transaction.
#[allow(clippy::too_many_arguments)]
fn finish_writing(
    w: &mut WriteLedger,
    card_id: i64,
    session: Option<&str>,
    by: &str,
    evidence: &FinishEvidence<'_>,
    met: &[(i64, String)],
    generation: Option<i64>,
    named: LandedVerdict<'_>,
    keep_open: bool,
    held: &[i64],
    holds_contains: Option<&[(String, String)]>,
    withdrawals: &[(i64, String)],
    releases: &[HoldRelease],
) -> Result<Finished, WorkflowError> {
    finish_input_checks(by, met, evidence, withdrawals)?;
    w.with_write_tx(|tx, now| {
        let FinishPlan {
            from,
            newest_generation,
            previous,
            uncovered,
            landing_only,
            record_landing,
        } = match finish_plan(
            tx, card_id, session, by, evidence, met, generation, held, withdrawals, now,
        )? {
            Ok(plan) => plan,
            Err(e) => return Ok(Err(e)),
        };

        // A close is refused while a verdict holds a criterion, before the first write
        // (SPEC-20261213-finish-verdict-holds REQ-1). A landing-only call closes nothing.
        // A release (SPEC-20261218-verdict-hold-release) is made in the call that closes the card
        // and by nothing else; the holds it names are read here too, so the proofs are judged
        // against the holds as they stand in this transaction.
        let mut lifted: Lifted = Vec::new();
        let by_evidence = releases.iter().any(|r| r.basis == ReleaseBasis::Evidence);
        if by_evidence && landing_only {
            return Ok(Err(WorkflowError::FinishRefused(
                "--release-hold releases a hold only in a call that closes the card; this call \
                 closes nothing because an open criterion has no --met; nothing was changed"
                    .into(),
            )));
        }
        if let (false, Some(contains)) = (landing_only, holds_contains) {
            let holds = verdict_holds(tx, card_id, contains, false)?;
            if !releases.is_empty() {
                match release_holds(tx, card_id, by, releases, contains, &holds, met)? {
                    Ok(done) => lifted = done,
                    Err(e) => return Ok(Err(e)),
                }
            }
            let kept: Vec<(i64, VerdictEvent)> = holds
                .into_iter()
                .filter(|(seq, _)| !releases.iter().any(|r| r.seq == *seq))
                .collect();
            if !kept.is_empty() {
                // The leader's way out is named in the refusal (REQ-12).
                return Ok(Err(match held_refusal(&kept) {
                    WorkflowError::VerdictHeld(text) => WorkflowError::VerdictHeld(format!(
                        "{text}; the leader releases a hold with `card finish --release-hold \
                         N=<USER-DECISION note number>`, or withdraws the criterion with \
                         `--withdraw`, naming a USER-DECISION note that has a \
                         `withdraw-criteria: N` line and that `card note` recorded as the \
                         leader's: one written before that record, or imported, releases \
                         nothing, so write a new one"
                    )),
                    other => other,
                }));
            }
        }

        // The writes. A landing-only call writes the landing event and nothing else.
        let actor = session.unwrap_or("user");
        let (via, head, tip, report, note) = match evidence {
            FinishEvidence::Landing { head, tip } => {
                ("landing", Some(*head), Some(*tip), None, None)
            }
            FinishEvidence::MergedPr => ("merged_pr", None, None, None, None),
            FinishEvidence::Report { path } => ("report", None, None, Some(*path), None),
            FinishEvidence::Note { reference } => ("note", None, None, None, Some(*reference)),
        };
        let mut events = 0;
        if record_landing {
            let mut payload = json!({
                "head": head, "tip": tip, "generation": newest_generation, "by": by,
                "report": report, "note": note,
                "via": "finish", "no_code": head.is_none(),
            });
            // The verdict the landing relied on: the one the caller names, or the one the newest
            // start row of the head names.
            let verdict = match (named, head) {
                (LandedVerdict::Relied(verdict), _) => verdict.cloned(),
                (LandedVerdict::StartRow, Some(head)) => land_started_verdict(tx, card_id, head)?,
                (LandedVerdict::StartRow, None) => None,
            };
            if let Some(verdict) = verdict {
                payload["verdict"] = verdict;
            }
            if keep_open {
                payload["keep_open"] = json!(true);
            }
            if !held.is_empty() {
                payload["held"] = json!(held);
                let reopened = reopen_held(tx, card_id, held, now)?;
                if !reopened.is_empty() {
                    payload["reopened"] = json!(reopened);
                }
            }
            reservation::add_event(tx, now, actor, card_id, "card.landed", &payload)?;
            events += 1;
        } else if !held.is_empty() {
            // The landing event of this head is already recorded, so a held criterion marked met
            // since is opened again with an event of its own that keeps the replaced evidence.
            let reopened = reopen_held(tx, card_id, held, now)?;
            if !reopened.is_empty() {
                let payload = json!({
                    "head": head, "held": held, "reopened": reopened, "by": by,
                });
                reservation::add_event(tx, now, actor, card_id, HELD_REOPENED_KIND, &payload)?;
                events += 1;
            }
        }
        if landing_only {
            return Ok(Ok(Finished {
                card_id,
                state: from.clone(),
                from,
                closed: false,
                rev: card_rev(tx, card_id)?,
                closed_at: None,
                open_criteria: uncovered,
                previous,
                released: false,
                events,
            }));
        }
        // The criteria the call withdraws (SPEC-20261216-finish-withdraw-criteria REQ-5): marked
        // withdrawn with the reason in the same close, keeping the evidence they had (the rule
        // of [`set_criterion`]), so they count out of the close's tally. The hold check above
        // read the ledger before this write, so a criterion a verdict holds refused the call
        // before any write (REQ-7).
        for (seq, reason) in withdrawals {
            tx.execute(
                "UPDATE card_ac SET status = 'withdrawn', withdrawn_reason = ?1, updated_at = ?2 \
                 WHERE card_id = ?3 AND seq = ?4 AND status = 'open'",
                params![reason, now, card_id, seq],
            )?;
        }
        for (seq, text) in met {
            tx.execute(
                "UPDATE card_ac SET status = 'met', evidence_ref = ?1, withdrawn_reason = NULL, \
                 updated_at = ?2 WHERE card_id = ?3 AND seq = ?4 AND status = 'open'",
                params![text, now, card_id, seq],
            )?;
        }
        let steps: &[&str] = match from.as_str() {
            "ready" => &["active", "review", "done"],
            "active" => &["review", "done"],
            _ => &["done"],
        };
        for step in steps {
            if *step == "done" {
                tx.execute(
                    "UPDATE card SET state = 'done', closed_at = ?2, updated_at = ?2 \
                     WHERE card_id = ?1",
                    params![card_id, now],
                )?;
            } else {
                tx.execute(
                    "UPDATE card SET state = ?2, updated_at = ?3 WHERE card_id = ?1",
                    params![card_id, step, now],
                )?;
            }
        }
        let released = previous.is_some();
        if let Some(held) = &previous {
            tx.execute(
                "UPDATE reservation SET status = 'released', updated_at = ?1 \
                 WHERE card_id = ?2 AND generation = ?3",
                params![now, card_id, held.generation],
            )?;
        }
        // One event per PASS whose hold the call released, in the transaction of the finish
        // event (SPEC-20261218-verdict-hold-release REQ-1).
        for (seq, held, route) in &lifted {
            let note = releases.iter().find(|r| r.seq == *seq).and_then(|r| r.note);
            reservation::add_event(
                tx,
                now,
                actor,
                card_id,
                HOLD_RELEASED_KIND,
                &json!({
                    "seq": seq, "reviewer": held.reviewer, "verdict": held.event_id,
                    "head": held.head, "route": route.word(), "note": note, "by": by,
                }),
            )?;
            events += 1;
        }
        let mut payload = json!({
            "from": from, "by": by, "session": session, "via": via,
            "head": head, "tip": tip, "report": report, "note": note,
            "met": met.iter().map(|(seq, text)| json!({"seq": seq, "evidence": text})).collect::<Vec<_>>(),
            "previous": previous.as_ref().map(|p| json!({
                "holder": p.holder, "generation": p.generation, "lease_until": p.lease_until,
            })),
            "released": released, "closed_at": now,
        });
        if !withdrawals.is_empty() {
            payload["withdrawn"] = json!(withdrawals
                .iter()
                .map(|(seq, reason)| json!({"seq": seq, "reason": reason}))
                .collect::<Vec<_>>());
        }
        reservation::add_event(tx, now, actor, card_id, "card.finish", &payload)?;
        events += 1;
        super::cleanup_outbox::record_request(tx, now, actor, card_id, "finish")?;
        Ok(Ok(Finished {
            card_id,
            from,
            closed: true,
            state: "done".to_string(),
            rev: card_rev(tx, card_id)?,
            closed_at: Some(now),
            open_criteria: Vec::new(),
            previous,
            released,
            events,
        }))
    })?
}

/// The event of a verdict hold the leader released in the call that closed the card.
pub const HOLD_RELEASED_KIND: &str = "card.hold_released";

/// The event of held criteria opened again on a rerun, when the landing event is already there.
const HELD_REOPENED_KIND: &str = "card.held_reopened";

/// Sets each held criterion that is `met` back to `open` and returns `{seq, evidence}` for each,
/// the evidence it had. The caller's transaction writes the event that records them with it.
fn reopen_held(
    conn: &Connection,
    card_id: i64,
    held: &[i64],
    now: i64,
) -> Result<Vec<serde_json::Value>, LedgerError> {
    let mut reopened = Vec::new();
    for seq in held {
        let evidence: Option<String> = conn
            .query_row(
                "SELECT evidence_ref FROM card_ac \
                 WHERE card_id = ?1 AND seq = ?2 AND status = 'met'",
                params![card_id, seq],
                |r| r.get(0),
            )
            .optional()?;
        let Some(evidence) = evidence else {
            continue;
        };
        conn.execute(
            "UPDATE card_ac SET status = 'open', evidence_ref = NULL, updated_at = ?1 \
             WHERE card_id = ?2 AND seq = ?3",
            params![now, card_id, seq],
        )?;
        reopened.push(json!({"seq": seq, "evidence": evidence}));
    }
    Ok(reopened)
}

/// What the ledger records about a landing of one card that is not `done`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandingFacts {
    pub card_id: i64,
    pub state: String,
    /// The head of the newest `card.landed` event that names one. An event with no head (a
    /// report close) is never a head.
    pub head: Option<String>,
    /// Whether that event carries `keep_open` true: the card was landed as a slice that stays
    /// open on purpose (SPEC-20261124-land-closes-card), so the head proves no finished card.
    pub keep_open: bool,
    /// The newest active merged pull request link: `<host>:<project>#<number>` and its merge ref.
    pub merged_pr: Option<(String, String)>,
}

/// The landing facts of every card that is not `done`, in card order. Read-only: it names no
/// SPEC and runs nothing outside the ledger.
pub fn landing_facts(conn: &Connection) -> Result<Vec<LandingFacts>, LedgerError> {
    let mut stmt = conn.prepare(
        "SELECT card_id, state, \
           (SELECT json_extract(e.payload, '$.head') FROM event e \
             WHERE e.card_id = card.card_id AND e.kind = 'card.landed' \
               AND json_type(e.payload, '$.head') = 'text' \
             ORDER BY e.event_id DESC LIMIT 1), \
           (SELECT COALESCE(json_extract(e.payload, '$.keep_open') = 1, 0) FROM event e \
             WHERE e.card_id = card.card_id AND e.kind = 'card.landed' \
               AND json_type(e.payload, '$.head') = 'text' \
             ORDER BY e.event_id DESC LIMIT 1), \
           (SELECT l.target_host || ':' || l.target_project || '#' || l.target_number \
              FROM card_link l WHERE l.from_card = card.card_id AND l.kind = 'pr' \
               AND l.state = 'active' AND l.pr_state = 'merged' ORDER BY l.link_id DESC LIMIT 1), \
           (SELECT l.merge_ref FROM card_link l WHERE l.from_card = card.card_id \
               AND l.kind = 'pr' AND l.state = 'active' AND l.pr_state = 'merged' \
             ORDER BY l.link_id DESC LIMIT 1) \
         FROM card WHERE state <> 'done' ORDER BY card_id",
    )?;
    let rows = stmt.query_map([], |r| {
        let keep_open: Option<bool> = r.get(3)?;
        let target: Option<String> = r.get(4)?;
        let merge_ref: Option<String> = r.get(5)?;
        Ok(LandingFacts {
            card_id: r.get(0)?,
            state: r.get(1)?,
            head: r.get(2)?,
            keep_open: keep_open.unwrap_or(false),
            merged_pr: target.zip(merge_ref),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

// ---- write boundary ----------------------------------------------------------------------------

/// True when the repository path `path` lies under the write-scope pattern `pattern`: the
/// pattern itself, anything below a plain pattern, `*` inside one segment, `**` for any number
/// of segments. Both are compared lower-cased with `.` and `..` resolved, as
/// [`crate::scope::overlap`] does; a path or pattern that climbs out of the repository is never
/// covered, and neither is a folder above the pattern.
pub fn covers(pattern: &str, path: &str) -> bool {
    let (Some(pattern), Some(path)) = (segments(pattern), segments(path)) else {
        return false;
    };
    if pattern.is_empty() || path.is_empty() {
        return false;
    }
    covers_from(&pattern, &path)
}

/// The segments of a path, lower-cased, with `.` and `..` resolved; `None` when a `..` climbs
/// out of the repository.
fn segments(path: &str) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for s in path.trim().split('/') {
        match s {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            _ => out.push(s.to_lowercase()),
        }
    }
    Some(out)
}

fn covers_from(pattern: &[String], path: &[String]) -> bool {
    match pattern.split_first() {
        // The pattern is used up: it covers itself and everything below it.
        None => true,
        Some((first, rest)) if first == "**" => {
            (0..=path.len()).any(|skip| covers_from(rest, &path[skip..]))
        }
        Some((first, rest)) => match path.split_first() {
            // The path ends above the pattern: a folder that holds more than the pattern.
            None => false,
            Some((name, below)) => segment_matches(first, name) && covers_from(rest, below),
        },
    }
}

/// `*` in a pattern segment stands for any run of characters of one path segment.
fn segment_matches(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if name.len() < first.len() + last.len() || !name.starts_with(first) || !name.ends_with(last) {
        return false;
    }
    let mut rest = &name[first.len()..name.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// The check `card check` makes for one path: the first pattern of the reservation's scope that
/// [`covers`] it.
pub fn covering_pattern<'a>(reservation: &'a Reservation, path: &str) -> Option<&'a str> {
    reservation
        .write_scope
        .iter()
        .map(String::as_str)
        .find(|p| covers(p, path))
}

// ---- shared ------------------------------------------------------------------------------------

/// One line of 1 to `max` characters that is not only blanks.
fn one_line(what: &str, value: &str, max: usize) -> Result<(), String> {
    let n = value.chars().count();
    if value.trim().is_empty() {
        Err(format!("{what} is empty"))
    } else if n > max {
        Err(format!("{what} is longer than {max} characters ({n})"))
    } else if value.chars().any(char::is_control) {
        Err(format!("{what} is not one line"))
    } else if value.chars().any(is_directional) {
        Err(format!(
            "{what} holds a directional or formatting character (U+2028–U+202E, U+2066–U+2069)"
        ))
    } else {
        Ok(())
    }
}

/// A bidi or directional character (C-68 AC-3): one of these changes how the text around it
/// is drawn, whatever it claims to be, the same set `decide`'s normaliser refuses.
fn is_directional(c: char) -> bool {
    matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn card_exists(conn: &Connection, card_id: i64) -> Result<bool, LedgerError> {
    Ok(conn
        .query_row("SELECT 1 FROM card WHERE card_id = ?1", [card_id], |_| {
            Ok(())
        })
        .optional()?
        .is_some())
}

fn card_state(conn: &Connection, card_id: i64) -> Result<String, LedgerError> {
    Ok(conn.query_row(
        "SELECT state FROM card WHERE card_id = ?1",
        [card_id],
        |r| r.get(0),
    )?)
}

fn card_rev(conn: &Connection, card_id: i64) -> Result<i64, LedgerError> {
    Ok(
        conn.query_row("SELECT rev FROM card WHERE card_id = ?1", [card_id], |r| {
            r.get(0)
        })?,
    )
}

/// SPEC-20261210-landed-reservations REQ-3: the review-state cards that carry a landed
/// record (a `card.landed` event) and still hold open criteria — the "landed, awaiting
/// verification" group the leader reads. Each row names the card, the head its newest
/// `card.landed` event recorded and its open-criteria count. Reads only.
pub fn landed_awaiting(conn: &Connection) -> Result<Vec<Value>, LedgerError> {
    let mut stmt = conn
        .prepare(
            "SELECT c.card_id, c.title, \
                    (SELECT json_extract(e.payload, '$.head') FROM event e \
                     WHERE e.card_id = c.card_id AND e.kind = 'card.landed' \
                       AND json_type(e.payload, '$.head') = 'text' \
                     ORDER BY e.event_id DESC LIMIT 1), \
                    (SELECT count(*) FROM card_ac a \
                     WHERE a.card_id = c.card_id AND a.status = 'open') \
             FROM card c \
             WHERE c.state = 'review' \
               AND EXISTS (SELECT 1 FROM event e2 \
                           WHERE e2.card_id = c.card_id AND e2.kind = 'card.landed') \
               AND EXISTS (SELECT 1 FROM card_ac a2 \
                           WHERE a2.card_id = c.card_id AND a2.status = 'open') \
             ORDER BY c.card_id",
        )
        .map_err(LedgerError::from)?;
    let rows = stmt
        .query_map([], |r| {
            let card_id: i64 = r.get(0)?;
            let title: String = r.get(1)?;
            let head: Option<String> = r.get(2)?;
            let open: i64 = r.get(3)?;
            Ok(json!({
                "card": format!("C-{card_id}"),
                "title": title,
                "landed_head": head,
                "open_criteria": open,
            }))
        })
        .map_err(LedgerError::from)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(LedgerError::from)
}

/// SPEC-20261210-landed-reservations REQ-8: one command for the leader that releases the
/// held reservation of every review-state card carrying a landed record — the landed head
/// is each release's own authority, exactly like [`reservation::release_at_landing`]. A
/// review card without a landed record is not touched (that is the refusal of its
/// release). One transaction: every release commits together or nothing does.
pub fn release_landed(w: &mut WriteLedger, by: &str) -> Result<Value, LedgerError> {
    w.with_write_tx(|tx, now| {
        let mut stmt = tx
            .prepare(
                "SELECT c.card_id, r.holder, r.generation, r.reservation_id \
                 FROM card c JOIN reservation r ON r.card_id = c.card_id \
                 WHERE c.state = 'review' AND r.status = 'held' \
                   AND r.generation = (SELECT MAX(r2.generation) FROM reservation r2 \
                                       WHERE r2.card_id = c.card_id) \
                   AND EXISTS (SELECT 1 FROM event e \
                               WHERE e.card_id = c.card_id AND e.kind = 'card.landed') \
                 ORDER BY c.card_id",
            )
            .map_err(LedgerError::from)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })
            .map_err(LedgerError::from)?;
        let mut released = Vec::new();
        for row in rows {
            let (card_id, holder, generation, reservation_id) = row.map_err(LedgerError::from)?;
            tx.execute(
                "UPDATE reservation SET status = 'released', updated_at = ?1 \
                 WHERE reservation_id = ?2",
                params![now, reservation_id],
            )
            .map_err(LedgerError::from)?;
            let head: Option<String> = tx
                .query_row(
                    "SELECT json_extract(payload, '$.head') FROM event \
                     WHERE card_id = ?1 AND kind = 'card.landed' \
                       AND json_type(payload, '$.head') = 'text' \
                     ORDER BY event_id DESC LIMIT 1",
                    [card_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(LedgerError::from)?
                .flatten();
            reservation::add_event(
                tx,
                now,
                by,
                card_id,
                "release",
                &json!({
                    "generation": generation, "holder": holder,
                    "card_state": "review", "reason": "landed", "head": head,
                }),
            )?;
            released.push(json!({
                "card": format!("C-{card_id}"),
                "holder": holder,
                "generation": generation,
                "landed_head": head,
            }));
        }
        Ok(json!({"released": released, "count": released.len(), "by": by}))
    })
}
