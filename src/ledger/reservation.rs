//! Reservations, generations, write scopes and the fence (Issue #3068 P3; contract comments
//! 6896940106, 6897392517 and 6904689241).
//!
//! A card is worked by one holder at a time. [`reserve`] takes a `ready` card, issues the next
//! generation (`card.generation + 1`), records the holder, the lease and the write scope, and
//! moves the card `ready -> active`, all in one `BEGIN IMMEDIATE` transaction. The unique index
//! `reservation_one_active` makes a second holder of the same card impossible. There is no
//! file-level write lock between cards (SPEC-20261125-card-no-file-locks): a take or a widening
//! whose scope overlaps another card's reservation is made, and [`overlaps`] lists the pairs for
//! the answer. [`overlaps`] asks [`crate::scope::card_overlap`]: [`crate::scope::overlap`]
//! ("could both write this path", case folded) minus a pair in which one side is exactly a
//! generated shared path (case kept), which two cards may both list.
//!
//! The generation is the fence: [`renew`], [`release`], [`handoff`] and [`fence`] accept only
//! the current generation, held by the offered holder, with a lease that has not ended (a
//! release and a renew do not need a live lease: the holder of an ended lease that nobody
//! reclaimed renews it at the same generation). A lower generation, another holder, a
//! reservation that is no longer `held` or, for [`handoff`] and [`fence`], an ended lease is
//! rejected with a [`FenceError`], and the rejection is
//! written to `event` (kind `fence_reject`) in the same transaction that finds it, which then
//! commits: the record survives the rejection.
//!
//! Every time is the DB clock (`unixepoch()` read after the write lock was won); no caller
//! passes a time. Nothing here creates a file, calls `git` or reads the network.
//!
//! What a rejected call leaves behind is in `docs/design-review/appendix/ledger_reservation.md`.

use super::{new_event_key, LedgerError, ReadLedger, WriteLedger};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// Shortest lease a caller may ask for, in seconds.
pub const MIN_LEASE_SECS: i64 = 60;
/// Longest lease a caller may ask for, in seconds (24 hours).
pub const MAX_LEASE_SECS: i64 = 86_400;
/// Most write-scope patterns one reservation may hold.
pub const MAX_SCOPE_PATTERNS: usize = 64;
/// Longest write-scope pattern, in characters.
pub const MAX_PATTERN_LEN: usize = 512;
/// Longest holder name, in characters (shortest is 1).
pub const MAX_HOLDER_LEN: usize = 200;
/// Longest worktree path or branch name, in characters.
pub const MAX_FIELD_LEN: usize = 512;

/// Longest `by` of a [`reclaim`], in characters (the same limit as every `--by`).
pub const MAX_BY_LEN: usize = 80;
/// Longest `reason` of a [`reclaim`], in characters.
pub const MAX_REASON_LEN: usize = 500;

/// The host word an event records (SPEC-20261219-card-host-record REQ-2, REQ-6): exactly `claude`
/// or `glm` pass, anything else (unset, empty, another host, a long text) is `unknown`, so no
/// other value reaches an event.
pub fn session_host_of(value: Option<&str>) -> &'static str {
    match value {
        Some("claude") => "claude",
        Some("glm") => "glm",
        _ => "unknown",
    }
}

/// The host of the session that runs this command, read from the variable the launcher sets
/// (`crate::session::SESSION_HOST_VAR`); `unknown` when it is not exactly `claude` or `glm`.
pub fn session_host() -> &'static str {
    session_host_of(
        std::env::var(crate::session::SESSION_HOST_VAR)
            .ok()
            .as_deref(),
    )
}

/// The `event.kind` of a rejected fence-checked call.
pub const EVENT_FENCE_REJECT: &str = "fence_reject";

/// The statuses that count as "someone holds the card" (the partial unique index).
pub(super) const ACTIVE_STATUSES: &str = "('held','expired_candidate','held_for_review')";

/// One row of `reservation` with its write scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reservation {
    pub reservation_id: i64,
    pub card_id: i64,
    pub generation: i64,
    pub holder: String,
    /// `held`, `released`, `expired_candidate`, `reclaimed` or `held_for_review`.
    pub status: String,
    pub acquired_at: i64,
    /// First second at which the lease no longer holds (DB clock).
    pub lease_until: i64,
    pub updated_at: i64,
    pub worktree: Option<String>,
    pub branch: Option<String>,
    /// The write-scope patterns, sorted and without duplicates.
    pub write_scope: Vec<String>,
}

/// What [`release`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Released {
    /// The reservation as it is now (`status: released`).
    pub reservation: Reservation,
    /// The card's state after the call: `ready` when it was `active`, otherwise unchanged.
    pub card_state: String,
}

// ---- errors ------------------------------------------------------------------------------------

/// Why [`reserve`] did not make a reservation. [`ReserveError::code`] is the stable word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReserveError {
    /// A value is out of its limits or malformed. Nothing was read or written.
    InvalidInput(String),
    /// The write scope is empty: an overlap with other cards cannot be shown for no pattern.
    EmptyScope,
    CardNotFound(i64),
    /// The card is not `ready`.
    CardNotReady {
        state: String,
        /// Why the card is on hold, as the phrase the refusal ends with, from its latest
        /// `card.withdraw` or `card.fold` event: `withdrawn: <reason>` or `folded into C-<n>:
        /// <reason>` (`None` on a plain hold card, or whenever the card's state is not `hold`).
        withdraw_reason: Option<String>,
    },
    /// The card already has an active reservation (another holder, or this one again).
    AlreadyHeld {
        holder: String,
        generation: i64,
    },
    /// The card has a HOLD in force or a prerequisite that is not done, found inside the
    /// reservation transaction by the gate of `card take` (the two sweeping entry points). The
    /// text is the refusal `card take` also gives before it reserves, so both read the same.
    HoldGate(String),
    /// The last release of the card handed its worktree and branch over, and the reservation
    /// names another worktree or branch while that folder still exists
    /// (SPEC-20261206-lane-restart-takeover REQ-10).
    HandoverPinned {
        worktree: String,
        branch: String,
    },
    /// The ledger itself failed (busy, unavailable, constraint ...).
    Ledger(LedgerError),
}

impl ReserveError {
    pub fn code(&self) -> &'static str {
        match self {
            ReserveError::HandoverPinned { .. } => "handover_pinned",
            ReserveError::InvalidInput(_) => "invalid_input",
            ReserveError::EmptyScope => "empty_scope",
            ReserveError::CardNotFound(_) => "card_not_found",
            ReserveError::CardNotReady { .. } => "card_not_ready",
            ReserveError::AlreadyHeld { .. } => "already_held",
            ReserveError::HoldGate(_) => "hold_gate",
            ReserveError::Ledger(e) => e.code(),
        }
    }
}

impl std::fmt::Display for ReserveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReserveError::InvalidInput(why) => write!(f, "invalid reservation input: {why}"),
            ReserveError::EmptyScope => f.write_str(
                "invalid reservation input: the write scope is empty; name at least one path",
            ),
            ReserveError::CardNotFound(id) => write!(f, "card not found: C-{id}"),
            ReserveError::CardNotReady {
                state,
                withdraw_reason: Some(reason),
            } => write!(
                f,
                "reservation conflict in card: the card is `{state}` and {reason}"
            ),
            ReserveError::CardNotReady { state, .. } => write!(
                f,
                "reservation conflict in card: the card is `{state}`, only a `ready` card can be reserved"
            ),
            ReserveError::AlreadyHeld { holder, generation } => write!(
                f,
                "reservation conflict in card: already held by {holder:?} at generation {generation}"
            ),
            ReserveError::HoldGate(why) => f.write_str(why),
            ReserveError::HandoverPinned { worktree, branch } => write!(
                f,
                "reservation conflict in card: the work in worktree {worktree} on branch {branch} \
                 was handed over by the last release, so the next reservation must use that \
                 worktree and branch while the folder exists (pass --worktree {worktree} \
                 --branch {branch}); nothing was taken"
            ),
            ReserveError::Ledger(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ReserveError {}

impl From<LedgerError> for ReserveError {
    fn from(e: LedgerError) -> Self {
        ReserveError::Ledger(e)
    }
}

/// Why [`renew`], [`release`], [`handoff`] or [`fence`] refused. Every variant that names a
/// reservation problem (all but `InvalidInput`, `CardNotFound`, `CardInReview` and `Ledger`) is
/// also written to `event` as `fence_reject`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FenceError {
    /// A value is out of its limits or malformed. Nothing was read or written.
    InvalidInput(String),
    CardNotFound(i64),
    /// The card has never had a reservation.
    NoReservation,
    /// The offered generation is lower than the current one: a newer holder exists or existed.
    StaleGeneration {
        offered: i64,
        current: i64,
    },
    /// The offered generation was never issued.
    UnknownGeneration {
        offered: i64,
        current: i64,
    },
    /// The current reservation is not `held` (released, a reclaim candidate, reclaimed ...).
    NotHeld {
        status: String,
    },
    /// The current reservation belongs to another holder.
    WrongHolder {
        held_by: String,
    },
    /// The current reservation's lease ended at `lease_until` (DB clock `now`). The caller is the
    /// holder (the holder check comes first), so `card renew` of this card and generation keeps
    /// the reservation (SPEC-20261127-waiting-card-lease REQ-4).
    LeaseExpired {
        card_id: i64,
        generation: i64,
        lease_until: i64,
        now: i64,
    },
    /// [`release`] only: the caller is the holder, but the card is `review`. Given back, it
    /// would have nobody who can close or reopen it. Not a reservation problem, so no event.
    /// `lease_live` says whether `card reopen` (which needs a live lease) is still a way out.
    CardInReview {
        card_id: i64,
        generation: i64,
        lease_live: bool,
    },
    /// The ledger itself failed (busy, unavailable, constraint ...).
    Ledger(LedgerError),
}

impl FenceError {
    pub fn code(&self) -> &'static str {
        match self {
            FenceError::InvalidInput(_) => "invalid_input",
            FenceError::CardNotFound(_) => "card_not_found",
            FenceError::NoReservation => "no_reservation",
            FenceError::StaleGeneration { .. } => "stale_generation",
            FenceError::UnknownGeneration { .. } => "unknown_generation",
            FenceError::NotHeld { .. } => "not_held",
            FenceError::WrongHolder { .. } => "wrong_holder",
            FenceError::LeaseExpired { .. } => "lease_expired",
            FenceError::CardInReview { .. } => "card_in_review",
            FenceError::Ledger(e) => e.code(),
        }
    }

    /// Whether this refusal is a reservation problem that gets an `event` row.
    fn is_recorded(&self) -> bool {
        !matches!(
            self,
            FenceError::InvalidInput(_)
                | FenceError::CardNotFound(_)
                | FenceError::CardInReview { .. }
                | FenceError::Ledger(_)
        )
    }
}

impl std::fmt::Display for FenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FenceError::InvalidInput(why) => write!(f, "invalid reservation input: {why}"),
            FenceError::CardNotFound(id) => write!(f, "card not found: C-{id}"),
            FenceError::NoReservation => {
                f.write_str("reservation conflict in card: the card has no reservation")
            }
            FenceError::StaleGeneration { offered, current } => write!(
                f,
                "reservation conflict in card: generation {offered} is stale, the current generation is {current}"
            ),
            FenceError::UnknownGeneration { offered, current } => write!(
                f,
                "reservation conflict in card: generation {offered} was never issued, the current generation is {current}"
            ),
            FenceError::NotHeld { status } => write!(
                f,
                "reservation conflict in card: the current reservation is `{status}`, not `held`"
            ),
            FenceError::WrongHolder { held_by } => write!(
                f,
                "reservation conflict in card: the current reservation is held by {held_by:?}"
            ),
            FenceError::LeaseExpired {
                card_id,
                generation,
                lease_until,
                now,
            } => write!(
                f,
                "reservation conflict in card: the lease ended at {lease_until} (now {now}); \
                 the holder keeps the card at this generation with `moai card renew C-{card_id} \
                 --generation {generation}`, no reclaim needed"
            ),
            FenceError::CardInReview {
                card_id,
                generation,
                lease_live: true,
            } => write!(
                f,
                "card conflict in state: C-{card_id} is `review`, and a review card that is given \
                 back has nobody who can close it; run `card reopen C-{card_id} --generation \
                 {generation}` and release it then, or `card done` after the merge"
            ),
            FenceError::CardInReview {
                card_id,
                generation,
                lease_live: false,
            } => write!(
                f,
                "card conflict in state: C-{card_id} is `review` and its lease has ended, so it \
                 can neither be reopened nor given back; reclaim it with `card reclaim C-{card_id} \
                 --generation {generation} --by <who> --reason <text>` and then close it, or \
                 `card done` after the merge"
            ),
            FenceError::Ledger(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for FenceError {}

impl From<LedgerError> for FenceError {
    fn from(e: LedgerError) -> Self {
        FenceError::Ledger(e)
    }
}

// ---- input checks ------------------------------------------------------------------------------

fn check_text(what: &str, value: &str, max: usize) -> Result<(), String> {
    let n = value.chars().count();
    if n == 0 {
        Err(format!("{what} is empty"))
    } else if n > max {
        Err(format!("{what} is longer than {max} characters ({n})"))
    } else if value.chars().any(char::is_control) {
        Err(format!("{what} contains a control character"))
    } else {
        Ok(())
    }
}

fn check_holder(holder: &str) -> Result<(), String> {
    check_text("holder", holder, MAX_HOLDER_LEN)?;
    if holder != holder.trim() {
        return Err("holder starts or ends with a space".into());
    }
    Ok(())
}

fn check_lease(lease_secs: i64) -> Result<(), String> {
    if (MIN_LEASE_SECS..=MAX_LEASE_SECS).contains(&lease_secs) {
        Ok(())
    } else {
        Err(format!(
            "lease_secs {lease_secs} is outside {MIN_LEASE_SECS}..={MAX_LEASE_SECS}"
        ))
    }
}

fn check_optional(what: &str, value: Option<&str>) -> Result<(), String> {
    match value {
        Some(v) => check_text(what, v, MAX_FIELD_LEN),
        None => Ok(()),
    }
}

/// The scope as stored: not empty, at most [`MAX_SCOPE_PATTERNS`] patterns of 1 to
/// [`MAX_PATTERN_LEN`] characters, sorted, duplicates dropped (the count limit applies to the
/// list as given).
fn check_scope(write_scope: &[String]) -> Result<Vec<String>, ReserveError> {
    check_scope_counted(write_scope, write_scope.len())
}

/// [`check_scope`] with the number of patterns of `write_scope` that the cap counts given by
/// the caller. Only a line lease counts fewer than all of them
/// (SPEC-20261130-card-scope-cap REQ-1).
fn check_scope_counted(
    write_scope: &[String],
    counted: usize,
) -> Result<Vec<String>, ReserveError> {
    if write_scope.is_empty() {
        return Err(ReserveError::EmptyScope);
    }
    if counted > MAX_SCOPE_PATTERNS {
        return Err(ReserveError::InvalidInput(format!(
            "write scope has {counted} patterns, at most {MAX_SCOPE_PATTERNS}"
        )));
    }
    let mut out: Vec<String> = Vec::with_capacity(write_scope.len());
    for pattern in write_scope {
        check_text("write-scope pattern", pattern, MAX_PATTERN_LEN)
            .map_err(ReserveError::InvalidInput)?;
        out.push(pattern.clone());
    }
    out.sort();
    out.dedup();
    Ok(out)
}

// ---- reads -------------------------------------------------------------------------------------

fn card_row(conn: &Connection, card_id: i64) -> Result<Option<(String, i64)>, LedgerError> {
    Ok(conn
        .query_row(
            "SELECT state, generation FROM card WHERE card_id = ?1",
            [card_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub(super) fn load_reservation(
    conn: &Connection,
    card_id: i64,
    generation: i64,
) -> Result<Option<Reservation>, LedgerError> {
    load_where(
        conn,
        "card_id = ?1 AND generation = ?2",
        params![card_id, generation],
    )
}

fn load_where(
    conn: &Connection,
    clause: &str,
    args: impl rusqlite::Params,
) -> Result<Option<Reservation>, LedgerError> {
    let row = conn
        .query_row(
            &format!(
                "SELECT reservation_id, card_id, generation, holder, status, acquired_at, \
                 lease_until, updated_at, worktree, branch FROM reservation WHERE {clause} \
                 ORDER BY generation DESC LIMIT 1"
            ),
            args,
            |r| {
                Ok(Reservation {
                    reservation_id: r.get(0)?,
                    card_id: r.get(1)?,
                    generation: r.get(2)?,
                    holder: r.get(3)?,
                    status: r.get(4)?,
                    acquired_at: r.get(5)?,
                    lease_until: r.get(6)?,
                    updated_at: r.get(7)?,
                    worktree: r.get(8)?,
                    branch: r.get(9)?,
                    write_scope: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut reservation) = row else {
        return Ok(None);
    };
    let mut stmt = conn.prepare(
        "SELECT pattern FROM reservation_scope WHERE reservation_id = ?1 ORDER BY pattern",
    )?;
    reservation.write_scope = stmt
        .query_map([reservation.reservation_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(Some(reservation))
}

/// The reservation that holds the card now (`held`, `expired_candidate` or `held_for_review`),
/// if any. Read-only: it works on a [`ReadLedger::conn`] too.
pub fn current(conn: &Connection, card_id: i64) -> Result<Option<Reservation>, LedgerError> {
    load_where(
        conn,
        &format!("card_id = ?1 AND status IN {ACTIVE_STATUSES}"),
        [card_id],
    )
}

/// [`current`] for every card: each reservation that holds a card now, by card number.
/// Read-only: it works on a [`ReadLedger::conn`] too.
pub fn current_all(conn: &Connection) -> Result<Vec<Reservation>, LedgerError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT card_id FROM reservation WHERE status IN {ACTIVE_STATUSES} ORDER BY card_id"
    ))?;
    let cards: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::with_capacity(cards.len());
    for card_id in cards {
        out.extend(current(conn, card_id)?);
    }
    Ok(out)
}

/// The heartbeat of the reservation of `holder` on a card (SPEC-20261119-live-lease-takeover
/// REQ-1): the later of the reservation's `updated_at` (a take, a renew, a widening) and the `at`
/// of the latest event of the card that `holder` wrote (a note, a criterion, a rejected write).
/// An event written by another session is no sign that the holder works. Read-only.
pub fn heartbeat_at(
    conn: &Connection,
    card_id: i64,
    holder: &str,
    updated_at: i64,
) -> Result<i64, LedgerError> {
    let latest: Option<i64> = conn.query_row(
        "SELECT MAX(at) FROM event WHERE card_id = ?1 AND actor = ?2",
        params![card_id, holder],
        |r| r.get(0),
    )?;
    Ok(latest.map_or(updated_at, |at| at.max(updated_at)))
}

/// The worktrees that active reservations name (`held`, `expired_candidate` or
/// `held_for_review`), each with its card, ordered by card. A `held` reservation whose lease has
/// ended still names its worktree here: a lane's lease can end during a long run, and the
/// cleanup that reads this (SPEC-20261123-worktree-slots REQ-8) keeps the worktree rather than
/// guess. Read-only: it works on a [`ReadLedger::conn`] too.
pub fn active_worktrees(conn: &Connection) -> Result<Vec<(i64, String)>, LedgerError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT card_id, worktree FROM reservation \
         WHERE status IN {ACTIVE_STATUSES} AND worktree IS NOT NULL ORDER BY card_id"
    ))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// The branches that active reservations record (the same statuses as [`active_worktrees`]),
/// ordered by card. The cleanup that trims build folders keeps a worktree whose checked-out
/// branch is one of them (SPEC-20261129-worktree-build-trim D-9): a reservation taken without
/// a worktree names only its branch. Read-only.
pub fn active_branches(conn: &Connection) -> Result<Vec<String>, LedgerError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT branch FROM reservation \
         WHERE status IN {ACTIVE_STATUSES} AND branch IS NOT NULL ORDER BY card_id"
    ))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Every worktree a reservation of the card named, in any generation and status, each once and
/// sorted. A released reservation still names the worktree the card was worked in, which is what
/// the cleanup after a landing needs (SPEC-20261123-worktree-slots REQ-12). Read-only.
pub fn worktrees_of_card(conn: &Connection, card_id: i64) -> Result<Vec<String>, LedgerError> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT worktree FROM reservation \
         WHERE card_id = ?1 AND worktree IS NOT NULL ORDER BY worktree",
    )?;
    let rows = stmt
        .query_map([card_id], |r| r.get::<_, String>(0))?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// The cards that ever held a reservation on the branch `branch` (a short name, as `card take
/// --branch` stored it), by card number. Read-only.
pub fn cards_of_branch(conn: &Connection, branch: &str) -> Result<Vec<i64>, LedgerError> {
    let mut stmt = conn
        .prepare("SELECT DISTINCT card_id FROM reservation WHERE branch = ?1 ORDER BY card_id")?;
    let rows = stmt
        .query_map([branch], |r| r.get::<_, i64>(0))?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Every reservation of the card, oldest generation first. Read-only.
pub fn history(conn: &Connection, card_id: i64) -> Result<Vec<Reservation>, LedgerError> {
    let mut stmt =
        conn.prepare("SELECT generation FROM reservation WHERE card_id = ?1 ORDER BY generation")?;
    let generations: Vec<i64> = stmt
        .query_map([card_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::with_capacity(generations.len());
    for g in generations {
        out.extend(load_reservation(conn, card_id, g)?);
    }
    Ok(out)
}

// ---- writes ------------------------------------------------------------------------------------

pub(super) fn add_event(
    conn: &Connection,
    now: i64,
    actor: &str,
    card_id: i64,
    kind: &str,
    payload: &Value,
) -> Result<(), LedgerError> {
    let key = new_event_key(conn, kind, Some(card_id))?;
    conn.execute(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![key, now, actor, card_id, kind, payload.to_string()],
    )?;
    Ok(())
}

/// One pair of a pattern of a take or a widening and a pattern of another card's active
/// reservation that could be written under both, and who holds that other reservation.
/// Informational: nothing refuses on it (SPEC-20261125-card-no-file-locks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlap {
    pub other_card: i64,
    pub mine: String,
    pub theirs: String,
    pub holder: String,
    pub lease_until: i64,
    pub status: String,
}

/// One pattern of another card's reservation: card, pattern, holder, lease end and status.
type OtherPattern = (i64, String, String, i64, String);

/// The active reservations of every card but `card_id` that still keep other cards off their
/// paths at `now` ([`blocks_new_claims`]): card, pattern, holder, lease end and status of each
/// pattern, in card and pattern order. A `held` reservation whose lease has ended is not listed.
fn other_patterns(
    conn: &Connection,
    now: i64,
    card_id: i64,
) -> Result<Vec<OtherPattern>, LedgerError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT r.card_id, s.pattern, r.holder, r.lease_until, r.status FROM reservation r \
         JOIN reservation_scope s ON s.reservation_id = r.reservation_id \
         WHERE r.status IN {ACTIVE_STATUSES} AND r.card_id <> ?1 \
         ORDER BY r.card_id, s.pattern"
    ))?;
    let rows: Vec<OtherPattern> = stmt
        .query_map([card_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, _, lease_until, status)| blocks_new_claims(status, *lease_until, now))
        .collect())
}

/// Every pair of a pattern in `mine` and a pattern of another card's active reservation that
/// [`crate::scope::card_overlap`] says could be written under both, in card and pattern order:
/// [`crate::scope::overlap`] without the pairs that name a generated shared file (C-118).
pub fn overlaps(
    conn: &Connection,
    now: i64,
    card_id: i64,
    mine: &[String],
) -> Result<Vec<Overlap>, LedgerError> {
    let mut found = Vec::new();
    for (other_card, theirs, holder, lease_until, status) in other_patterns(conn, now, card_id)? {
        for m in mine {
            if crate::scope::card_overlap(m, &theirs) {
                found.push(Overlap {
                    other_card,
                    mine: m.clone(),
                    theirs: theirs.clone(),
                    holder: holder.clone(),
                    lease_until,
                    status: status.clone(),
                });
            }
        }
    }
    Ok(found)
}

/// The patterns of other cards' active reservations that cover `path` ([`super::workflow::covers`]),
/// as (card, pattern, holder): what `card check` reports next to an allowed path.
pub fn overlaps_on_path(
    conn: &Connection,
    now: i64,
    card_id: i64,
    path: &str,
) -> Result<Vec<(i64, String, String)>, LedgerError> {
    Ok(other_patterns(conn, now, card_id)?
        .into_iter()
        .filter(|(_, pattern, _, _, _)| super::workflow::covers(pattern, path))
        .map(|(other, pattern, holder, _, _)| (other, pattern, holder))
        .collect())
}

/// Takes a `ready` card: next generation, a `held` reservation for `holder` with a lease of
/// `lease_secs` from the DB clock, the (deduplicated) `write_scope`, the card moved
/// `ready -> active`, and a `reserve` event, in one transaction.
///
/// Rejected, with nothing written: bad input, an empty scope, an unknown card, a card that is
/// not `ready`, a card that already has an active reservation (checked first, so the losers of
/// a race see [`ReserveError::AlreadyHeld`]). A scope that overlaps another card's active
/// reservation is no reason to refuse: [`overlaps`] lists it. The generation a rolled-back call would have used is issued again.
pub fn reserve(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    write_scope: &[String],
    lease_secs: i64,
    worktree: Option<&str>,
    branch: Option<&str>,
) -> Result<Reservation, ReserveError> {
    check_holder(holder).map_err(ReserveError::InvalidInput)?;
    check_lease(lease_secs).map_err(ReserveError::InvalidInput)?;
    check_optional("worktree", worktree).map_err(ReserveError::InvalidInput)?;
    check_optional("branch", branch).map_err(ReserveError::InvalidInput)?;
    let scope = check_scope(write_scope)?;
    reserve_in_tx(
        w,
        card_id,
        holder,
        Some(scope),
        lease_secs,
        worktree,
        branch,
        None,
        false,
    )
}

/// [`reserve`] that first sweeps the card when it is `active` and its `held` lease ended at least
/// `grace_secs` ago (SPEC-20261124-ended-lease-sweep REQ-12): the sweep and the take are one
/// transaction. A card whose lease is inside the grace period, or that is not `active`, is judged
/// as [`reserve`] judges it. A take that the scope check refuses after a sweep leaves the card
/// swept: it is `ready`, which is what it is.
#[allow(clippy::too_many_arguments)]
pub fn reserve_sweeping(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    write_scope: &[String],
    lease_secs: i64,
    worktree: Option<&str>,
    branch: Option<&str>,
    grace_secs: i64,
) -> Result<Reservation, ReserveError> {
    check_holder(holder).map_err(ReserveError::InvalidInput)?;
    check_lease(lease_secs).map_err(ReserveError::InvalidInput)?;
    check_optional("worktree", worktree).map_err(ReserveError::InvalidInput)?;
    check_optional("branch", branch).map_err(ReserveError::InvalidInput)?;
    let scope = check_scope(write_scope)?;
    reserve_in_tx(
        w,
        card_id,
        holder,
        Some(scope),
        lease_secs,
        worktree,
        branch,
        Some(grace_secs),
        true,
    )
}

/// [`reserve`] with the card's own write scope, read inside the same write transaction, so a
/// scope change that commits at the same moment is either seen whole or refused (it needs a
/// card nobody holds) — never half: the reservation always gets the scope the card has when
/// it is taken (card C-53 audit B1). An empty or malformed own scope is refused as `reserve`
/// refuses that scope ([`ReserveError::EmptyScope`] first, then the checks in order).
pub fn reserve_own_scope(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    lease_secs: i64,
    worktree: Option<&str>,
    branch: Option<&str>,
) -> Result<Reservation, ReserveError> {
    check_holder(holder).map_err(ReserveError::InvalidInput)?;
    check_lease(lease_secs).map_err(ReserveError::InvalidInput)?;
    check_optional("worktree", worktree).map_err(ReserveError::InvalidInput)?;
    check_optional("branch", branch).map_err(ReserveError::InvalidInput)?;
    reserve_in_tx(
        w, card_id, holder, None, lease_secs, worktree, branch, None, false,
    )
}

/// [`reserve_own_scope`] that sweeps first, as [`reserve_sweeping`] does.
pub fn reserve_own_scope_sweeping(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    lease_secs: i64,
    worktree: Option<&str>,
    branch: Option<&str>,
    grace_secs: i64,
) -> Result<Reservation, ReserveError> {
    check_holder(holder).map_err(ReserveError::InvalidInput)?;
    check_lease(lease_secs).map_err(ReserveError::InvalidInput)?;
    check_optional("worktree", worktree).map_err(ReserveError::InvalidInput)?;
    check_optional("branch", branch).map_err(ReserveError::InvalidInput)?;
    reserve_in_tx(
        w,
        card_id,
        holder,
        None,
        lease_secs,
        worktree,
        branch,
        Some(grace_secs),
        true,
    )
}

/// The transaction of [`reserve`] and [`reserve_own_scope`]: `scope` is the checked scope the
/// caller gave, or `None` for the card's own, read here. With `sweep_grace_secs` an `active`
/// card whose `held` lease ended at least that long ago is swept first, in this transaction. With
/// `gate` the HOLD and the unfinished prerequisites of the card are read here too, after the
/// `ready` check and before any write, so a hold or a prerequisite that lands between the early
/// check of `card take` and this transaction still refuses the take
/// (SPEC-20261127-card-prereq-remove REQ-11). Only the two sweeping entry points, which `card
/// take` uses, pass it; `adopt` and the plain entry points keep their behaviour.
#[allow(clippy::too_many_arguments)]
fn reserve_in_tx(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    scope: Option<Vec<String>>,
    lease_secs: i64,
    worktree: Option<&str>,
    branch: Option<&str>,
    sweep_grace_secs: Option<i64>,
    gate: bool,
) -> Result<Reservation, ReserveError> {
    let host_process = crate::host_wake::recorded_host_process(holder);
    let host = session_host();
    w.with_write_tx(|tx, now| {
        let Some((mut state, generation)) = card_row(tx, card_id)? else {
            return Ok(Err(ReserveError::CardNotFound(card_id)));
        };
        if let (Some(grace), "active") = (sweep_grace_secs, state.as_str()) {
            let signed = super::sweep::Signed {
                by: "take",
                actor: holder,
                note_author: holder,
            };
            // A card left as it is (inside the grace period, renewed, in another state) falls
            // through to the refusals below.
            if super::sweep::sweep_in_tx(tx, now, card_id, None, grace, &signed)?.is_ok() {
                state = "ready".to_string();
            }
        }
        let scope = match scope {
            Some(scope) => scope,
            None => {
                let own: String = tx.query_row(
                    "SELECT write_scope FROM card WHERE card_id = ?1",
                    [card_id],
                    |r| r.get(0),
                )?;
                // The column is a JSON array (schema CHECK); anything but strings is no scope.
                let own: Vec<String> = serde_json::from_str(&own).unwrap_or_default();
                match check_scope(&own) {
                    Ok(scope) => scope,
                    Err(e) => return Ok(Err(e)),
                }
            }
        };
        if let Some(active) = current(tx, card_id)? {
            return Ok(Err(ReserveError::AlreadyHeld {
                holder: active.holder,
                generation: active.generation,
            }));
        }
        if state != "ready" {
            // The withdrawal reason names the current hold only: a card that left hold again
            // (or sits in another state) keeps the plain refusal (audit N-2).
            let withdraw_reason: Option<String> = if state == "hold" {
                tx.query_row(
                    // A fold names the card it went into (SPEC-20261124-card-fold-stale).
                    "SELECT CASE kind \
                              WHEN 'card.fold' THEN 'folded into ' || json_extract(payload, '$.into') \
                                   || ': ' || json_extract(payload, '$.reason') \
                              ELSE 'withdrawn: ' || json_extract(payload, '$.reason') END \
                     FROM event \
                     WHERE card_id = ?1 AND kind IN ('card.withdraw', 'card.fold') \
                     ORDER BY event_id DESC LIMIT 1",
                    [card_id],
                    |r| r.get(0),
                )
                .optional()?
            } else {
                None
            };
            return Ok(Err(ReserveError::CardNotReady {
                state,
                withdraw_reason,
            }));
        }
        if gate {
            if let Some(why) = super::workflow::hold_gate_refusal(tx, card_id)? {
                return Ok(Err(ReserveError::HoldGate(why)));
            }
        }
        // A card whose last release handed its work over continues in that worktree and branch
        // while the folder exists (REQ-10); a reservation that names none takes the pinned ones.
        let pinned = handover_pin(tx, card_id, generation)?;
        let (worktree, branch) = match &pinned {
            Some((pinned_wt, pinned_branch)) => {
                let other_wt = worktree.is_some_and(|w| !same_folder(w, pinned_wt));
                let other_branch = branch.is_some_and(|b| b != pinned_branch);
                if other_wt || other_branch {
                    return Ok(Err(ReserveError::HandoverPinned {
                        worktree: pinned_wt.clone(),
                        branch: pinned_branch.clone(),
                    }));
                }
                (Some(pinned_wt.as_str()), Some(pinned_branch.as_str()))
            }
            None => (worktree, branch),
        };
        let next = generation + 1;
        tx.execute(
            "UPDATE card SET generation = ?1, state = 'active' WHERE card_id = ?2",
            params![next, card_id],
        )?;
        tx.execute(
            "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
             lease_until, updated_at, worktree, branch) \
             VALUES (?1, ?2, ?3, 'held', ?4, ?5, ?4, ?6, ?7)",
            params![
                card_id,
                next,
                holder,
                now,
                now + lease_secs,
                worktree,
                branch
            ],
        )?;
        let reservation_id = tx.last_insert_rowid();
        for pattern in &scope {
            tx.execute(
                "INSERT INTO reservation_scope (reservation_id, pattern) VALUES (?1, ?2)",
                params![reservation_id, pattern],
            )?;
        }
        add_event(
            tx,
            now,
            holder,
            card_id,
            "reserve",
            &json!({
                "generation": next,
                "holder": holder,
                "lease_until": now + lease_secs,
                "write_scope": scope,
                "worktree": worktree,
                "branch": branch,
                "host_process": host_process,
                "host": host,
            }),
        )?;
        let made = load_reservation(tx, card_id, next)?.ok_or_else(|| {
            LedgerError::Sql("the reservation just inserted cannot be read".into())
        })?;
        Ok(Ok(made))
    })?
}

/// The worktree and branch the leader's release of reservation `generation` handed over, while
/// that worktree folder still exists; `None` when the release marked nothing, when there was no
/// such release, or when the folder is gone (the ordinary rules apply then). A folder whose
/// existence cannot be read counts as existing.
fn handover_pin(
    tx: &Connection,
    card_id: i64,
    generation: i64,
) -> Result<Option<(String, String)>, LedgerError> {
    let payload: Option<String> = tx
        .query_row(
            "SELECT payload FROM event WHERE card_id = ?1 AND kind = 'card.release' \
             AND json_extract(payload, '$.from_generation') = ?2 \
             ORDER BY event_id DESC LIMIT 1",
            params![card_id, generation],
            |r| r.get(0),
        )
        .optional()?;
    let Some(payload) = payload else {
        return Ok(None);
    };
    let Ok(payload) = serde_json::from_str::<Value>(&payload) else {
        return Ok(None);
    };
    let handed = &payload["handed_over"];
    let (Some(worktree), Some(branch)) = (handed["worktree"].as_str(), handed["branch"].as_str())
    else {
        return Ok(None);
    };
    if !std::path::Path::new(worktree).try_exists().unwrap_or(true) {
        return Ok(None);
    }
    Ok(Some((worktree.to_string(), branch.to_string())))
}

/// Whether two worktree paths name the same folder: the same text, or the same folder once both
/// are resolved.
fn same_folder(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// The host process the holder recorded for the reservation at `generation`: the newest event of
/// the holder's own writes (a take, an adoption, a reclaim or a renew) that carries a
/// `host_process` key. Events written for another actor (the review lease extension) carry no
/// such key and never replace it. `None` when nothing was recorded, or when the newest record is
/// blank: an earlier record belongs to an earlier process of the session and says nothing about
/// the current one.
pub fn host_process_of(
    conn: &Connection,
    card_id: i64,
    generation: i64,
    holder: &str,
) -> Option<crate::host_wake::HostProcess> {
    let (pid, start): (Option<i64>, Option<String>) = conn
        .query_row(
            "SELECT json_extract(payload, '$.host_process.pid'), \
                    json_extract(payload, '$.host_process.start') \
             FROM event \
             WHERE card_id = ?1 AND kind IN ('reserve', 'card.adopt', 'card.reclaim', 'renew') \
               AND json_extract(payload, '$.generation') = ?2 \
               AND json_extract(payload, '$.holder') = ?3 \
               AND json_type(payload, '$.host_process') IS NOT NULL \
             ORDER BY event_id DESC LIMIT 1",
            params![card_id, generation, holder],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .ok()??;
    let pid = u32::try_from(pid?).ok().filter(|p| *p > 0)?;
    let start = start.filter(|s| !s.trim().is_empty())?;
    Some(crate::host_wake::HostProcess { pid, start })
}

/// Whether a lease has ended at ledger-clock second `now`: the lease-end second itself no longer
/// holds (`lease_until <= now`). The fence, `release` and `reclaim` all decide with this one
/// function, so a lease the fence calls expired is one `reclaim` may take and `release` may
/// report as not live.
pub fn lease_ended(lease_until: i64, now: i64) -> bool {
    lease_until <= now
}

/// Whether a reservation keeps other cards off its paths at ledger-clock second `now`: a `held`
/// reservation whose lease has ended does not (a take or a widening yields its paths; a card in
/// the `review` state has such a reservation too), and a `held_for_review` one (what `recover`
/// leaves for a row it could not confirm) or an expired candidate always does.
pub fn blocks_new_claims(status: &str, lease_until: i64, now: i64) -> bool {
    status != "held" || !lease_ended(lease_until, now)
}

/// The shared check of renew, release, handoff and fence: the offered `(holder, generation)`
/// must be the current reservation, `held`, and (when `need_live`) with a lease that has not
/// ended. Returns the reservation, or the refusal; a SQL failure is the outer `Err`.
fn evaluate(
    conn: &Connection,
    card_id: i64,
    holder: &str,
    offered: i64,
    now: i64,
    need_live: bool,
) -> Result<Result<Reservation, FenceError>, LedgerError> {
    let Some((_, current)) = card_row(conn, card_id)? else {
        return Ok(Err(FenceError::CardNotFound(card_id)));
    };
    if current == 0 {
        return Ok(Err(FenceError::NoReservation));
    }
    if offered < current {
        return Ok(Err(FenceError::StaleGeneration { offered, current }));
    }
    if offered > current {
        return Ok(Err(FenceError::UnknownGeneration { offered, current }));
    }
    let Some(row) = load_reservation(conn, card_id, current)? else {
        return Ok(Err(FenceError::NoReservation));
    };
    if row.status != "held" {
        return Ok(Err(FenceError::NotHeld { status: row.status }));
    }
    if row.holder != holder {
        return Ok(Err(FenceError::WrongHolder {
            held_by: row.holder,
        }));
    }
    if need_live && lease_ended(row.lease_until, now) {
        return Ok(Err(FenceError::LeaseExpired {
            card_id,
            generation: current,
            lease_until: row.lease_until,
            now,
        }));
    }
    Ok(Ok(row))
}

/// Writes the `fence_reject` event of a refusal into the transaction that found it.
fn record_rejection(
    conn: &Connection,
    now: i64,
    op: &str,
    card_id: i64,
    holder: &str,
    offered: i64,
    error: &FenceError,
) -> Result<(), LedgerError> {
    let current = card_row(conn, card_id)?.map_or(0, |(_, g)| g);
    add_event(
        conn,
        now,
        holder,
        card_id,
        EVENT_FENCE_REJECT,
        &json!({
            "op": op,
            "card_id": card_id,
            "holder": holder,
            "offered_generation": offered,
            "current_generation": current,
            "reason": error.code(),
        }),
    )
}

/// Runs `body` after `evaluate` in one write transaction. A refusal is recorded and the
/// transaction commits (only the event is new); a SQL failure rolls everything back.
pub(super) fn fenced<T>(
    w: &mut WriteLedger,
    op: &str,
    card_id: i64,
    holder: &str,
    offered: i64,
    need_live: bool,
    body: impl FnOnce(&Connection, i64, Reservation) -> Result<T, LedgerError>,
) -> Result<T, FenceError> {
    w.with_write_tx(
        |tx, now| match evaluate(tx, card_id, holder, offered, now, need_live)? {
            Ok(row) => Ok(Ok(body(tx, now, row)?)),
            Err(e) => {
                if e.is_recorded() {
                    record_rejection(tx, now, op, card_id, holder, offered, &e)?;
                }
                Ok(Err(e))
            }
        },
    )?
}

/// Extends the lease of the current `held` reservation of `holder` at `generation`: the new
/// `lease_until` is the DB clock plus `lease_secs`, but never earlier than the lease it
/// already has. The lease may have ended as long as nobody reclaimed the reservation (the
/// generation is still the current one and the status `held`): the holder then keeps its card
/// at the same generation instead of reclaiming it from itself.
pub fn renew(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    lease_secs: i64,
) -> Result<Reservation, FenceError> {
    check_holder(holder).map_err(FenceError::InvalidInput)?;
    check_lease(lease_secs).map_err(FenceError::InvalidInput)?;
    let host_process = crate::host_wake::recorded_host_process(holder);
    fenced(
        w,
        "renew",
        card_id,
        holder,
        generation,
        false,
        |tx, now, row| {
            let was_ended = lease_ended(row.lease_until, now);
            let until = row.lease_until.max(now + lease_secs);
            tx.execute(
            "UPDATE reservation SET lease_until = ?1, updated_at = ?2 WHERE reservation_id = ?3",
            params![until, now, row.reservation_id],
        )?;
            add_event(
                tx,
                now,
                holder,
                card_id,
                "renew",
                &json!({"generation": generation, "holder": holder, "lease_until": until, "was_ended": was_ended, "host_process": host_process}),
            )?;
            load_reservation(tx, card_id, generation)?
                .ok_or_else(|| LedgerError::Sql("the renewed reservation cannot be read".into()))
        },
    )
}

/// The new values `card repair` sets: each `Some` replaces what the reservation recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepairChange<'a> {
    pub branch: Option<&'a str>,
    pub worktree: Option<&'a str>,
}

/// Corrects the branch or the worktree path recorded on the current `held` reservation of
/// `holder` at `generation` (SPEC-20261127-reservation-repair REQ-2). Only those columns and
/// `updated_at` change; the scope, the lease, the generation and the holder stay. One
/// `card.repair` event, signed by `by`, names the old and the new value of each changed field,
/// the generation, the holder and `reason`. The lease must still hold: a holder whose lease
/// ended renews first. A refusal writes nothing, not even the `fence_reject` event the other
/// fenced calls leave. The answer is the reservation as it is now.
pub fn repair(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    change: &RepairChange<'_>,
    by: &str,
    reason: &str,
) -> Result<Reservation, FenceError> {
    check_holder(holder).map_err(FenceError::InvalidInput)?;
    if change.branch.is_none() && change.worktree.is_none() {
        return Err(FenceError::InvalidInput(
            "repair needs a branch or a worktree".into(),
        ));
    }
    check_optional("branch", change.branch).map_err(FenceError::InvalidInput)?;
    check_optional("worktree", change.worktree).map_err(FenceError::InvalidInput)?;
    check_text("by", by, MAX_HOLDER_LEN).map_err(FenceError::InvalidInput)?;
    check_text("reason", reason, MAX_REASON_LEN).map_err(FenceError::InvalidInput)?;
    if reason.trim().is_empty() {
        return Err(FenceError::InvalidInput("reason is blank".into()));
    }
    w.with_write_tx(
        |tx, now| match evaluate(tx, card_id, holder, generation, now, true)? {
            Err(e) => Ok(Err(e)),
            Ok(row) => {
                let branch = change.branch.map(str::to_string).or(row.branch.clone());
                let worktree = change.worktree.map(str::to_string).or(row.worktree.clone());
                tx.execute(
                    "UPDATE reservation SET branch = ?1, worktree = ?2, updated_at = ?3 \
                     WHERE reservation_id = ?4",
                    params![branch, worktree, now, row.reservation_id],
                )?;
                tx.execute(
                    "UPDATE card SET updated_at = ?2 WHERE card_id = ?1",
                    params![card_id, now],
                )?;
                let mut payload = json!({
                    "generation": generation, "holder": holder, "by": by, "reason": reason,
                });
                if let Some(to) = change.branch {
                    payload["branch"] = json!({"from": row.branch, "to": to});
                }
                if let Some(to) = change.worktree {
                    payload["worktree"] = json!({"from": row.worktree, "to": to});
                }
                add_event(tx, now, by, card_id, "card.repair", &payload)?;
                let repaired = load_reservation(tx, card_id, generation)?.ok_or_else(|| {
                    LedgerError::Sql("the repaired reservation cannot be read".into())
                })?;
                Ok(Ok(repaired))
            }
        },
    )?
}

/// How long a card in `review` keeps its lease from the moment it is sent there, in seconds: the
/// longest lease a reservation can have (SPEC-20261125-review-lease-hold REQ-1, D-4).
pub const REVIEW_HOLD_SECS: i64 = MAX_LEASE_SECS;

/// How long the lease of a card in `review` runs from the moment a verdict is recorded on it, in
/// seconds (SPEC-20261125-review-lease-hold REQ-2).
pub const VERDICT_HOLD_SECS: i64 = 14_400;

/// The one place that holds a lease for an audit: when the card is in `review` and its current
/// reservation is `held`, the lease ends no earlier than `now + secs` (a lease that already ends
/// later is left as it is). One `renew` event, signed by `actor` and carrying `reason`, records a
/// lease that moved; the answer is the lease end after the call, or `None` when the card is not
/// in `review` or holds no `held` reservation (SPEC-20261125-review-lease-hold REQ-1, REQ-2).
pub fn hold_in_tx(
    tx: &Connection,
    now: i64,
    card_id: i64,
    secs: i64,
    actor: &str,
    reason: &str,
) -> Result<Option<i64>, LedgerError> {
    let Some((state, _)) = card_row(tx, card_id)? else {
        return Ok(None);
    };
    if state != "review" {
        return Ok(None);
    }
    let Some(row) = current(tx, card_id)?.filter(|r| r.status == "held") else {
        return Ok(None);
    };
    let until = row.lease_until.max(now + secs);
    if until != row.lease_until {
        tx.execute(
            "UPDATE reservation SET lease_until = ?1, updated_at = ?2 WHERE reservation_id = ?3",
            params![until, now, row.reservation_id],
        )?;
        add_event(
            tx,
            now,
            actor,
            card_id,
            "renew",
            &json!({
                "generation": row.generation,
                "holder": row.holder,
                "lease_until": until,
                "was_ended": lease_ended(row.lease_until, now),
                "reason": reason,
            }),
        )?;
    }
    Ok(Some(until))
}

/// Extends the lease of a card that was just sent to `review` to a day, at the generation the
/// sender holds (REQ-1). The answer is the reservation as it is now.
pub fn hold_for_review(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
) -> Result<Reservation, FenceError> {
    check_holder(holder).map_err(FenceError::InvalidInput)?;
    fenced(
        w,
        "review",
        card_id,
        holder,
        generation,
        true,
        |tx, now, _row| {
            hold_in_tx(tx, now, card_id, REVIEW_HOLD_SECS, holder, "review")?;
            current(tx, card_id)?
                .ok_or_else(|| LedgerError::Sql("the held reservation cannot be read".into()))
        },
    )
}

/// What [`widen_in_tx`] did: the reservation as it is now, what it had, what it gained.
pub struct Widened {
    pub reservation: Reservation,
    pub from: Vec<String>,
    pub added: Vec<String>,
}

/// Why [`widen_in_tx`] refused. Every variant means nothing was written; the text of each is
/// classed by `contract.rs` through its words (`conflict in `, `refused`, `invalid`).
#[derive(Debug)]
pub enum WidenError {
    /// The card has no active reservation (the caller read one a moment ago, so this is a race).
    NotHeld(i64),
    /// Patterns the reservation has are missing from the new list: a held card only grows.
    Narrowing { left_out: Vec<String> },
    /// Every entry of the new list is already in the reservation.
    NothingNew,
    /// A pattern is malformed or the list is over its limits.
    InvalidInput(String),
}

impl std::fmt::Display for WidenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WidenError::NotHeld(id) => write!(
                f,
                "card conflict in state: C-{id} has no active reservation any more; it was \
                 released or reclaimed a moment ago"
            ),
            WidenError::Narrowing { left_out } => write!(
                f,
                "card conflict in scope: a held card's scope only grows; the new list leaves \
                 out {}; name them again, or release the card and take it with a smaller scope",
                left_out
                    .iter()
                    .map(|p| format!("{p:?}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            WidenError::NothingNew => f.write_str(
                "card scope refused: every entry is already in the reservation's scope; there \
                 is nothing to add",
            ),
            WidenError::InvalidInput(why) => write!(f, "invalid reservation input: {why}"),
        }
    }
}

impl std::error::Error for WidenError {}

/// Widens the active reservation of `card_id` inside the caller's write transaction: the new
/// list (the whole scope the caller wants, so it must keep every pattern the reservation has)
/// gives the added patterns, which are inserted as new `reservation_scope` rows of the same
/// reservation (an overlap with another card's reservation is no reason to refuse).
/// Generation, holder, lease, worktree, branch and status stay; rows are never deleted, so a
/// scope only grows. One `card.scope` event records `by`, `reason`, the generation, the holder
/// and both scopes. A refusal returns before the first write.
pub fn widen_in_tx(
    tx: &Connection,
    now: i64,
    card_id: i64,
    new_scope: &[String],
    by: &str,
    reason: &str,
) -> Result<Result<Widened, WidenError>, LedgerError> {
    widen_counted_in_tx(tx, now, card_id, new_scope, new_scope.len(), by, reason)
}

/// [`widen_in_tx`] with the number of patterns of `new_scope` that the cap counts
/// ([`check_scope_counted`]); a line lease is the one caller that counts fewer than all.
pub(super) fn widen_counted_in_tx(
    tx: &Connection,
    now: i64,
    card_id: i64,
    new_scope: &[String],
    counted: usize,
    by: &str,
    reason: &str,
) -> Result<Result<Widened, WidenError>, LedgerError> {
    let new = match check_scope_counted(new_scope, counted) {
        Ok(scope) => scope,
        Err(ReserveError::InvalidInput(why)) => return Ok(Err(WidenError::InvalidInput(why))),
        Err(other) => return Ok(Err(WidenError::InvalidInput(other.to_string()))),
    };
    let Some(active) = current(tx, card_id)? else {
        return Ok(Err(WidenError::NotHeld(card_id)));
    };
    let from = active.write_scope.clone();
    let left_out: Vec<String> = from.iter().filter(|p| !new.contains(p)).cloned().collect();
    if !left_out.is_empty() {
        return Ok(Err(WidenError::Narrowing { left_out }));
    }
    let added: Vec<String> = new.iter().filter(|p| !from.contains(p)).cloned().collect();
    if added.is_empty() {
        return Ok(Err(WidenError::NothingNew));
    }
    // `src/scope.rs` folds case when it judges what a pattern covers (`to_lowercase`), so a
    // spelling that differs from one already held, or from one added earlier in this call, only
    // by letter case is the same pattern, not a new one (SPEC-20261119-card-scope-widen-followup
    // REQ-3).
    let mut seen: Vec<(String, &String)> = from.iter().map(|p| (p.to_lowercase(), p)).collect();
    for pattern in &added {
        let key = pattern.to_lowercase();
        if let Some((_, held)) = seen.iter().find(|(k, _)| *k == key) {
            return Ok(Err(WidenError::InvalidInput(format!(
                "`{pattern}` differs from `{held}` only by letter case, so it is not a new \
                 pattern; leave one spelling out"
            ))));
        }
        seen.push((key, pattern));
    }
    for pattern in &added {
        tx.execute(
            "INSERT INTO reservation_scope (reservation_id, pattern) VALUES (?1, ?2)",
            params![active.reservation_id, pattern],
        )?;
    }
    tx.execute(
        "UPDATE reservation SET updated_at = ?1 WHERE reservation_id = ?2",
        params![now, active.reservation_id],
    )?;
    add_event(
        tx,
        now,
        by,
        card_id,
        "card.scope",
        &json!({
            "from": from,
            "to": new,
            "held": true,
            "generation": active.generation,
            "holder": active.holder,
            "reason": reason,
        }),
    )?;
    let reservation = load_reservation(tx, card_id, active.generation)?
        .ok_or_else(|| LedgerError::Sql("the widened reservation cannot be read".into()))?;
    Ok(Ok(Widened {
        reservation,
        from,
        added,
    }))
}

/// Ends the current reservation of `holder` at `generation` (`released`). A live lease is not
/// needed: a holder whose lease ran out can still give the card back while nobody reclaimed
/// it. The card goes `active -> ready`; a card that has meanwhile moved on (`hold`, `done` ...)
/// keeps its state.
///
/// A `review` card is refused ([`FenceError::CardInReview`]) and nothing is written: given
/// back, it would have nobody who can close or reopen it; a holder whose lease ended is
/// replaced by [`reclaim`] instead. The state is read inside the transaction that would release, after the fence, so
/// a `review` that commits at the same moment cannot slip between the check and the write
/// (card C-68 N-a), and a caller who is not the holder gets the fence refusal first.
pub fn release(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
) -> Result<Released, FenceError> {
    check_holder(holder).map_err(FenceError::InvalidInput)?;
    fenced(
        w,
        "release",
        card_id,
        holder,
        generation,
        false,
        |tx, now, row| {
            let (state, _) = card_row(tx, card_id)?.ok_or_else(|| {
                LedgerError::Sql("the card vanished inside the transaction".into())
            })?;
            if state == "review" {
                return Ok(Err(FenceError::CardInReview {
                    card_id,
                    generation,
                    // The same test as the fence's `LeaseExpired`.
                    lease_live: !lease_ended(row.lease_until, now),
                }));
            }
            tx.execute(
            "UPDATE reservation SET status = 'released', updated_at = ?1 WHERE reservation_id = ?2",
            params![now, row.reservation_id],
        )?;
            let card_state = if state == "active" {
                tx.execute(
                    "UPDATE card SET state = 'ready' WHERE card_id = ?1",
                    [card_id],
                )?;
                "ready".to_string()
            } else {
                state
            };
            add_event(
                tx,
                now,
                holder,
                card_id,
                "release",
                &json!({"generation": generation, "holder": holder, "card_state": card_state}),
            )?;
            let reservation = load_reservation(tx, card_id, generation)?.ok_or_else(|| {
                LedgerError::Sql("the released reservation cannot be read".into())
            })?;
            Ok(Ok(Released {
                reservation,
                card_state,
            }))
        },
    )?
}

/// SPEC-20261210-landed-reservations REQ-4: releases the held reservation of a card that
/// `card land` just landed without closing (open criteria remain — decision 202-1). The
/// landing is the release's own authority: the leader that landed the head calls this, so
/// there is no holder fence and no lease check, and the card keeps its state and its
/// criteria (REQ-5) — no `ready` flip. Releases nothing (`Ok(None)`) when the card holds
/// no `held` reservation. The worktree and branch the released row recorded are handed
/// over by the same fields every release frees, so no other card's take, scope or check
/// collides with them any more.
pub fn release_at_landing(
    w: &mut WriteLedger,
    card_id: i64,
    by: &str,
    head: &str,
    held_open: &[i64],
) -> Result<Option<Reservation>, LedgerError> {
    // Decision 202-1's letter (note 14407): a landing whose PASS verdict holds criteria
    // open leaves lane work behind — the reservation stays `held` so the lane can mark its
    // criteria; only a card whose remaining criteria are verification-only releases.
    if !held_open.is_empty() {
        return Ok(None);
    }
    w.with_write_tx(|tx, now| {
        let generation: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(generation), 0) FROM reservation WHERE card_id = ?1",
                [card_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        if generation == 0 {
            return Ok(None);
        }
        let Some(old) = load_reservation(tx, card_id, generation)? else {
            return Ok(None);
        };
        if old.status != "held" {
            return Ok(None);
        }
        tx.execute(
            "UPDATE reservation SET status = 'released', updated_at = ?1 \
             WHERE reservation_id = ?2",
            params![now, old.reservation_id],
        )?;
        add_event(
            tx,
            now,
            by,
            card_id,
            "release",
            &json!({
                "generation": generation, "holder": old.holder,
                "card_state": "review", "reason": "landed", "head": head,
            }),
        )?;
        let reservation = load_reservation(tx, card_id, generation)?
            .ok_or_else(|| LedgerError::Sql("the released reservation cannot be read".into()))?;
        Ok(Some(reservation))
    })
}

/// Passes the card from `holder` to `to_holder` in one step: the old reservation becomes
/// `released` and a new `held` one with generation + 1, the same scope, worktree, branch and
/// lease end is inserted for `to_holder`. The card stays as it is (`active`). From then on the
/// old generation is stale for every call. Needs a live lease.
pub fn handoff(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    to_holder: &str,
) -> Result<Reservation, FenceError> {
    check_holder(holder).map_err(FenceError::InvalidInput)?;
    check_holder(to_holder).map_err(|why| FenceError::InvalidInput(format!("to_holder: {why}")))?;
    if to_holder == holder {
        return Err(FenceError::InvalidInput(
            "to_holder is the holder itself".into(),
        ));
    }
    fenced(
        w,
        "handoff",
        card_id,
        holder,
        generation,
        true,
        |tx, now, row| {
            tx.execute(
            "UPDATE reservation SET status = 'released', updated_at = ?1 WHERE reservation_id = ?2",
            params![now, row.reservation_id],
        )?;
            let next = generation + 1;
            tx.execute(
                "UPDATE card SET generation = ?1 WHERE card_id = ?2",
                params![next, card_id],
            )?;
            tx.execute(
                "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
             lease_until, updated_at, worktree, branch) \
             VALUES (?1, ?2, ?3, 'held', ?4, ?5, ?4, ?6, ?7)",
                params![
                    card_id,
                    next,
                    to_holder,
                    now,
                    row.lease_until,
                    row.worktree,
                    row.branch
                ],
            )?;
            let new_id = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO reservation_scope (reservation_id, pattern) \
             SELECT ?1, pattern FROM reservation_scope WHERE reservation_id = ?2",
                params![new_id, row.reservation_id],
            )?;
            add_event(
                tx,
                now,
                holder,
                card_id,
                "handoff",
                &json!({
                    "from": holder,
                    "to": to_holder,
                    "from_generation": generation,
                    "generation": next,
                    "lease_until": row.lease_until,
                }),
            )?;
            load_reservation(tx, card_id, next)?
                .ok_or_else(|| LedgerError::Sql("the new reservation cannot be read".into()))
        },
    )
}

// ---- reclaim -----------------------------------------------------------------------------------

/// What [`reclaim`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reclaimed {
    /// The reservation that ended, as it is now (`status: reclaimed`).
    pub previous: Reservation,
    /// The new `held` reservation of the reclaimer, one generation up.
    pub reservation: Reservation,
    /// The card's state, which a reclaim does not change.
    pub card_state: String,
    /// Whether this reclaim is one of the card's three (SPEC-20261125-review-lease-hold REQ-7:
    /// the first reclaim after a FAIL verdict is not).
    pub counted: bool,
    /// The reclaims the allowance has counted so far, this one included when it counted.
    pub reclaims_counted: i64,
    /// What the new reservation was filled with when it came without paths (REQ-5, REQ-6).
    pub scope_fill: Option<ScopeFill>,
}

/// The lifetime allowance of reclaims of one card (SPEC-20261119-card-reclaim-guard REQ-5).
pub const RECLAIM_ALLOWANCE: i64 = 3;

/// A path of the card's own scope that a fill did not reserve, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOutPath {
    pub path: String,
    pub reason: String,
}

/// What a reclaim or a reopen put into a reservation that came back without paths: the paths of
/// the card's own scope it reserved and the ones it left out
/// (SPEC-20261125-review-lease-hold REQ-5, REQ-6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeFill {
    pub filled: Vec<String>,
    pub left_out: Vec<LeftOutPath>,
}

/// Fills the reservation `reservation_id` of the card from the card's own scope when it holds no
/// path, as a take does: a path that overlaps a shared file (`shared`, the profile's list) or a
/// path another card's live reservation holds is left out and named, the rest is reserved. The
/// answer is `None` when the reservation already has paths or the card has no scope of its own:
/// nothing is changed then.
pub fn fill_empty_scope(
    tx: &Connection,
    now: i64,
    card_id: i64,
    reservation_id: i64,
    shared: &[String],
) -> Result<Option<ScopeFill>, LedgerError> {
    let held: i64 = tx.query_row(
        "SELECT COUNT(*) FROM reservation_scope WHERE reservation_id = ?1",
        [reservation_id],
        |r| r.get(0),
    )?;
    if held > 0 {
        return Ok(None);
    }
    let own_text: String = tx.query_row(
        "SELECT write_scope FROM card WHERE card_id = ?1",
        [card_id],
        |r| r.get(0),
    )?;
    // The column is a JSON array (schema CHECK); anything but strings is no scope.
    let own: Vec<String> = serde_json::from_str(&own_text).unwrap_or_default();
    if own.is_empty() {
        return Ok(None);
    }
    let mut fill = ScopeFill {
        filled: Vec::new(),
        left_out: Vec::new(),
    };
    for path in own {
        if let Some(hit) = shared.iter().find(|s| crate::scope::overlap(&path, s)) {
            fill.left_out.push(LeftOutPath {
                reason: format!(
                    "`{path}` overlaps the shared file `{hit}` (`shared_files` of the project \
                     profile); write it in short with `card line-lease`"
                ),
                path,
            });
            continue;
        }
        if let Some(other) = overlaps(tx, now, card_id, std::slice::from_ref(&path))?.first() {
            fill.left_out.push(LeftOutPath {
                reason: format!(
                    "C-{} holds `{}` with a live reservation",
                    other.other_card, other.theirs
                ),
                path,
            });
            continue;
        }
        tx.execute(
            "INSERT INTO reservation_scope (reservation_id, pattern) VALUES (?1, ?2)",
            params![reservation_id, path],
        )?;
        fill.filled.push(path);
    }
    Ok(Some(fill))
}

/// Why [`reclaim`] refused. Every refusal leaves the ledger as it was: no `fence_reject`
/// event is written, because the caller is not the holder the fence checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReclaimError {
    /// A value is out of its limits or malformed. Nothing was read or written.
    InvalidInput(String),
    CardNotFound(i64),
    /// The card is `done`: nothing is left to reclaim.
    CardDone(i64),
    /// The card has never had a reservation.
    NoReservation,
    /// The offered generation is lower than the current one.
    StaleGeneration {
        offered: i64,
        current: i64,
    },
    /// The offered generation was never issued.
    UnknownGeneration {
        offered: i64,
        current: i64,
    },
    /// The current reservation is not `held` (released, reclaimed, held for review ...).
    NotHeld {
        status: String,
    },
    /// The lease has not ended: its end is later than the ledger clock.
    LeaseLive {
        lease_until: i64,
        now: i64,
    },
    /// The lease has not ended and the card is in `review`: the lease is held for the audit
    /// (SPEC-20261125-review-lease-hold REQ-4). Its code is `lease_live`, like [`LeaseLive`].
    LeaseHeldForAudit {
        lease_until: i64,
        now: i64,
    },
    /// The card already carries three counted `card.reclaim` events; a fourth would exceed the
    /// lifetime allowance (SPEC-20261119-card-reclaim-guard REQ-5).
    ReclaimLimit {
        card_id: i64,
        reclaims: i64,
    },
    /// An early reclaim was proven for one holder and the reservation is now held by another
    /// (SPEC-20261120-reclaim-dead-holder REQ-6).
    HolderChanged {
        proven: String,
        current: String,
    },
    /// The card is in `review` and its newest verdict is `pass`: the audited head is landed, so
    /// the leader's release refuses it (SPEC-20261125-card-take-records-worktree REQ-13).
    VerdictPass {
        card_id: i64,
    },
    /// The ledger itself failed (busy, unavailable, constraint ...).
    Ledger(LedgerError),
}

impl ReclaimError {
    pub fn code(&self) -> &'static str {
        match self {
            ReclaimError::InvalidInput(_) => "invalid_input",
            ReclaimError::CardNotFound(_) => "card_not_found",
            ReclaimError::CardDone(_) => "card_done",
            ReclaimError::NoReservation => "no_reservation",
            ReclaimError::StaleGeneration { .. } => "stale_generation",
            ReclaimError::UnknownGeneration { .. } => "unknown_generation",
            ReclaimError::NotHeld { .. } => "not_held",
            ReclaimError::LeaseLive { .. } | ReclaimError::LeaseHeldForAudit { .. } => "lease_live",
            ReclaimError::ReclaimLimit { .. } => "reclaim_limit",
            ReclaimError::HolderChanged { .. } => "holder_changed",
            ReclaimError::VerdictPass { .. } => "verdict_pass",
            ReclaimError::Ledger(e) => e.code(),
        }
    }
}

impl std::fmt::Display for ReclaimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReclaimError::InvalidInput(why) => write!(f, "invalid reservation input: {why}"),
            ReclaimError::CardNotFound(id) => write!(f, "card not found: C-{id}"),
            ReclaimError::CardDone(id) => write!(
                f,
                "card conflict in state: C-{id} is `done`; a finished card has nothing to reclaim"
            ),
            ReclaimError::NoReservation => {
                f.write_str("reservation conflict in card: the card has no reservation")
            }
            ReclaimError::StaleGeneration { offered, current } => write!(
                f,
                "reservation conflict in card: generation {offered} is stale, the current generation is {current}"
            ),
            ReclaimError::UnknownGeneration { offered, current } => write!(
                f,
                "reservation conflict in card: generation {offered} was never issued, the current generation is {current}"
            ),
            ReclaimError::NotHeld { status } => write!(
                f,
                "reservation conflict in card: the current reservation is `{status}`, not `held`; \
                 only a `held` reservation whose lease ended is reclaimed"
            ),
            ReclaimError::LeaseLive { lease_until, now } => write!(
                f,
                "reservation conflict in card: the lease runs until {lease_until} (now {now}); \
                 only an ended lease is reclaimed"
            ),
            ReclaimError::LeaseHeldForAudit { lease_until, now } => write!(
                f,
                "reservation conflict in card: the lease is held for the audit of this card in \
                 review and runs until {lease_until} (now {now}); it is reclaimed once it ends, \
                 which a recorded verdict pushes back"
            ),
            ReclaimError::ReclaimLimit { card_id, reclaims } => write!(
                f,
                "card conflict in reclaim limit: C-{card_id} was already reclaimed {reclaims} time(s); \
                 a card is reclaimed three times at most (SPEC-20261119-card-reclaim-guard)"
            ),
            ReclaimError::HolderChanged { proven, current } => write!(
                f,
                "reservation conflict in holder: the proof that the holder is gone was made for \
                 session {proven}, but the reservation is now held by session {current}"
            ),
            ReclaimError::VerdictPass { card_id } => write!(
                f,
                "card conflict in verdict: verdict_pass: C-{card_id} is in `review` and its newest \
                 verdict is `pass`; the audited head is landed with `card land`, its reservation \
                 is not released"
            ),
            ReclaimError::Ledger(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ReclaimError {}

impl From<LedgerError> for ReclaimError {
    fn from(e: LedgerError) -> Self {
        ReclaimError::Ledger(e)
    }
}

/// A `by` or `reason`: one line of 1 to `max` characters with something visible in it.
fn check_label(what: &str, value: &str, max: usize) -> Result<(), ReclaimError> {
    check_text(what, value, max).map_err(ReclaimError::InvalidInput)?;
    if value.trim().is_empty() {
        return Err(ReclaimError::InvalidInput(format!("{what} is blank")));
    }
    Ok(())
}

/// Takes over a card whose reservation has ended: the reservation at `generation` becomes
/// `reclaimed` and `to_holder` gets a new `held` one at generation + 1 with the same write
/// scope, worktree and branch and a lease of `lease_secs` from the DB clock. The card keeps its
/// state, notes, criteria and links; one `card.reclaim` event, signed by `by`, names the
/// previous holder, generation and lease end, the new holder and generation, and `reason`.
/// From then on the old generation is stale for every call.
///
/// Only the current reservation can be reclaimed, only while it is `held`, and only once its
/// lease has ended (`lease_until <= now`, the fence's own test, so the lease-end second counts
/// as ended). Rejected, with nothing written: bad input, an unknown or `done` card, a card
/// with no reservation, a generation that is not the current one, a reservation that is not
/// `held` (released, reclaimed, `held_for_review` ...) and a lease that has not ended. The
/// holder may reclaim its own ended lease. Nothing checks that the old holder is really gone;
/// the caller says what it found in `reason` (SPEC-20261119-card-reclaim, Risks).
pub fn reclaim(
    w: &mut WriteLedger,
    card_id: i64,
    to_holder: &str,
    generation: i64,
    by: &str,
    reason: &str,
    lease_secs: i64,
) -> Result<Reclaimed, ReclaimError> {
    reclaim_with(
        w,
        card_id,
        to_holder,
        generation,
        by,
        reason,
        lease_secs,
        ReclaimOptions::default(),
    )
}

/// [`reclaim`] or [`reclaim_early`] (`early`) that also records what the takeover keeps: the
/// caller measured the commits of the recorded worktree that no remote-tracking ref holds, and
/// `kept` goes into the `card.reclaim` event as `kept_commits`
/// (SPEC-20261124-reclaim-keeps-worktree REQ-3). The reservation moves on with the same
/// worktree and branch, so nothing is dropped; the ledger only writes down what it was told.
#[allow(clippy::too_many_arguments)]
pub fn reclaim_keeping(
    w: &mut WriteLedger,
    card_id: i64,
    to_holder: &str,
    generation: i64,
    by: &str,
    reason: &str,
    lease_secs: i64,
    early: Option<&EarlyProof<'_>>,
    kept: &Value,
) -> Result<Reclaimed, ReclaimError> {
    reclaim_with(
        w,
        card_id,
        to_holder,
        generation,
        by,
        reason,
        lease_secs,
        ReclaimOptions {
            early,
            kept: Some(kept),
            ..ReclaimOptions::default()
        },
    )
}

/// What an early reclaim carries: the holder session the proof was made for and the proof as it
/// goes into the event payload (`early_proof`).
pub struct EarlyProof<'a> {
    pub holder: &'a str,
    pub detail: &'a Value,
}

/// [`reclaim`] for a reservation whose lease has NOT ended, when the caller holds proof that
/// the holder session is gone (SPEC-20261120-reclaim-dead-holder). The lease check is replaced
/// by a check that the reservation is still held by the holder the proof names; everything
/// else is the same transaction: the generation rules, the lifetime limit of three reclaims
/// (an early reclaim counts), the new lease, the one `card.reclaim` event. The proof itself is
/// gathered by the caller (`card::early_reclaim`); the ledger only keeps it in the event.
#[allow(clippy::too_many_arguments)]
pub fn reclaim_early(
    w: &mut WriteLedger,
    card_id: i64,
    to_holder: &str,
    generation: i64,
    by: &str,
    reason: &str,
    lease_secs: i64,
    proof: &EarlyProof<'_>,
) -> Result<Reclaimed, ReclaimError> {
    reclaim_with(
        w,
        card_id,
        to_holder,
        generation,
        by,
        reason,
        lease_secs,
        ReclaimOptions {
            early: Some(proof),
            ..ReclaimOptions::default()
        },
    )
}

/// [`reclaim`], [`reclaim_early`] and [`reclaim_keeping`] in one call, for a caller that also
/// knows the git worktree of the folder it runs in: when the reservation it takes over records no
/// worktree, the new one records `worktree_if_missing` and the `card.reclaim` event says
/// `worktree_filled`; a recorded worktree is never replaced
/// (SPEC-20261125-card-take-records-worktree REQ-3, REQ-4, REQ-5).
#[allow(clippy::too_many_arguments)]
pub fn reclaim_recording(
    w: &mut WriteLedger,
    card_id: i64,
    to_holder: &str,
    generation: i64,
    by: &str,
    reason: &str,
    lease_secs: i64,
    early: Option<&EarlyProof<'_>>,
    kept: Option<&Value>,
    worktree_if_missing: Option<&str>,
    shared: &[String],
) -> Result<Reclaimed, ReclaimError> {
    reclaim_with(
        w,
        card_id,
        to_holder,
        generation,
        by,
        reason,
        lease_secs,
        ReclaimOptions {
            early,
            kept,
            worktree_if_missing,
            shared,
        },
    )
}

/// What a caller may add to a reclaim: the early proof, the kept commits, the worktree to record
/// when the old reservation has none, and the shared files of the profile a scope fill leaves out.
#[derive(Default)]
struct ReclaimOptions<'a> {
    early: Option<&'a EarlyProof<'a>>,
    kept: Option<&'a Value>,
    worktree_if_missing: Option<&'a str>,
    shared: &'a [String],
}

#[allow(clippy::too_many_arguments)]
fn reclaim_with(
    w: &mut WriteLedger,
    card_id: i64,
    to_holder: &str,
    generation: i64,
    by: &str,
    reason: &str,
    lease_secs: i64,
    options: ReclaimOptions<'_>,
) -> Result<Reclaimed, ReclaimError> {
    let ReclaimOptions {
        early,
        kept,
        worktree_if_missing,
        shared,
    } = options;
    check_holder(to_holder)
        .map_err(|why| ReclaimError::InvalidInput(format!("to_holder: {why}")))?;
    check_label("by", by, MAX_BY_LEN)?;
    check_label("reason", reason, MAX_REASON_LEN)?;
    check_lease(lease_secs).map_err(ReclaimError::InvalidInput)?;
    let host_process = crate::host_wake::recorded_host_process(to_holder);
    w.with_write_tx(|tx, now| {
        let Some((state, current)) = card_row(tx, card_id)? else {
            return Ok(Err(ReclaimError::CardNotFound(card_id)));
        };
        if state == "done" {
            return Ok(Err(ReclaimError::CardDone(card_id)));
        }
        if current == 0 {
            return Ok(Err(ReclaimError::NoReservation));
        }
        if generation < current {
            return Ok(Err(ReclaimError::StaleGeneration {
                offered: generation,
                current,
            }));
        }
        if generation > current {
            return Ok(Err(ReclaimError::UnknownGeneration {
                offered: generation,
                current,
            }));
        }
        let Some(old) = load_reservation(tx, card_id, current)? else {
            return Ok(Err(ReclaimError::NoReservation));
        };
        if old.status != "held" {
            return Ok(Err(ReclaimError::NotHeld { status: old.status }));
        }
        match early {
            // The ordinary rule: only an ended lease is reclaimed.
            // A card in `review` keeps its lease for the audit and says so
            // (SPEC-20261125-review-lease-hold REQ-4).
            None if !lease_ended(old.lease_until, now) && state == "review" => {
                return Ok(Err(ReclaimError::LeaseHeldForAudit {
                    lease_until: old.lease_until,
                    now,
                }));
            }
            None if !lease_ended(old.lease_until, now) => {
                return Ok(Err(ReclaimError::LeaseLive {
                    lease_until: old.lease_until,
                    now,
                }));
            }
            // The early rule: the proof was made for this holder or it is worth nothing.
            Some(p) if old.holder != p.holder => {
                return Ok(Err(ReclaimError::HolderChanged {
                    proven: p.holder.to_string(),
                    current: old.holder,
                }));
            }
            _ => {}
        }
        // REQ-5 (SPEC-20261119-card-reclaim-guard): three reclaims are a card's lifetime
        // allowance, counted from its own events so the cap survives any caller; the fourth
        // is refused in this transaction and nothing is written.
        //
        // SPEC-20261125-review-lease-hold REQ-7, REQ-8: a reclaim whose event says
        // `counted: false` is not one of the three, and the first reclaim after a FAIL verdict
        // is such a reclaim: the verdict means a repair is coming, and the allowance must not
        // stand in its way. The event of that reclaim is newer than the verdict, so one verdict
        // frees one reclaim.
        let reclaims: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM event WHERE card_id = ?1 AND kind = 'card.reclaim' \
                 AND COALESCE(json_extract(payload, '$.counted'), 1) <> 0",
                [card_id],
                |r| r.get(0),
            )
            .map_err(LedgerError::from)?;
        let after_fail: bool = tx
            .query_row(
                "SELECT EXISTS ( \
                   SELECT 1 FROM event v WHERE v.card_id = ?1 AND v.kind = ?2 \
                     AND json_extract(v.payload, '$.verdict') = 'fail' \
                     AND NOT EXISTS ( \
                       SELECT 1 FROM event r WHERE r.card_id = ?1 AND r.kind = 'card.reclaim' \
                         AND r.event_id > v.event_id))",
                params![card_id, super::workflow::VERDICT_KIND],
                |r| r.get(0),
            )
            .map_err(LedgerError::from)?;
        let counted = !after_fail;
        if counted && reclaims >= RECLAIM_ALLOWANCE {
            return Ok(Err(ReclaimError::ReclaimLimit { card_id, reclaims }));
        }
        tx.execute(
            "UPDATE reservation SET status = 'reclaimed', updated_at = ?1 WHERE reservation_id = ?2",
            params![now, old.reservation_id],
        )?;
        let next = current + 1;
        // A recorded worktree goes on as it is; only a missing one is filled.
        let recorded = old.worktree.clone().filter(|w| !w.is_empty());
        let filled = recorded.is_none() && worktree_if_missing.is_some_and(|w| !w.is_empty());
        let worktree = if filled {
            worktree_if_missing.map(str::to_string)
        } else {
            old.worktree.clone()
        };
        tx.execute(
            "UPDATE card SET generation = ?1 WHERE card_id = ?2",
            params![next, card_id],
        )?;
        tx.execute(
            "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
             lease_until, updated_at, worktree, branch) \
             VALUES (?1, ?2, ?3, 'held', ?4, ?5, ?4, ?6, ?7)",
            params![
                card_id,
                next,
                to_holder,
                now,
                now + lease_secs,
                worktree,
                old.branch
            ],
        )?;
        let new_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO reservation_scope (reservation_id, pattern) \
             SELECT ?1, pattern FROM reservation_scope WHERE reservation_id = ?2",
            params![new_id, old.reservation_id],
        )?;
        // A review without `--keep` gave every path back, so the copy above can be empty: the
        // card's own scope comes back, as a take fills it (REQ-5, REQ-6).
        let scope_fill = fill_empty_scope(tx, now, card_id, new_id, shared)?;
        let mut payload = json!({
            "from_holder": old.holder,
            "from_generation": current,
            "from_lease_until": old.lease_until,
            "holder": to_holder,
            "generation": next,
            "lease_until": now + lease_secs,
            "by": by,
            "reason": reason,
            "card_state": state,
            "worktree": worktree,
            "branch": old.branch,
            "counted": counted,
            "host_process": host_process,
        });
        if filled {
            payload["worktree_filled"] = json!(true);
        }
        if let Some(fill) = &scope_fill {
            payload["scope_filled"] = json!(fill.filled);
            payload["scope_left_out"] = json!(fill
                .left_out
                .iter()
                .map(|l| json!({"path": l.path, "reason": l.reason}))
                .collect::<Vec<_>>());
        }
        if let Some(p) = early {
            payload["early_proof"] = p.detail.clone();
        }
        if let Some(k) = kept {
            payload["kept_commits"] = k.clone();
        }
        add_event(tx, now, by, card_id, "card.reclaim", &payload)?;
        let previous = load_reservation(tx, card_id, current)?
            .ok_or_else(|| LedgerError::Sql("the reclaimed reservation cannot be read".into()))?;
        let reservation = load_reservation(tx, card_id, next)?
            .ok_or_else(|| LedgerError::Sql("the new reservation cannot be read".into()))?;
        Ok(Ok(Reclaimed {
            previous,
            reservation,
            card_state: state,
            counted,
            reclaims_counted: reclaims + i64::from(counted),
            scope_fill,
        }))
    })?
}

/// What [`release_by_leader`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderReleased {
    /// The reservation that ended, as it is now (`status: released`).
    pub previous: Reservation,
    /// The card's state before the release.
    pub card_state_before: String,
    /// The card's state after it: `ready` for an `active` or `review` card, otherwise unchanged.
    pub card_state_after: String,
}

/// Ends the current reservation of another session at the confirmed leader's word
/// (SPEC-20261125-card-take-records-worktree REQ-8 to REQ-14). The caller has already shown that
/// it is the registered leader session; this function judges the ledger side.
///
/// The reservation at `generation` must be the current one and `held`. A card in `review` whose
/// newest verdict is `pass` is refused ([`ReclaimError::VerdictPass`]): its audited head is landed,
/// not released. Without `early` the lease must have ended; with `early` (the proof that the
/// holder is gone, [`EarlyProof`]) a live lease is released too, as long as the reservation is
/// still held by the holder the proof names. The reservation becomes `released` and keeps its
/// holder, generation, lease end, worktree and branch as the record; the card returns to `ready`
/// (`review` goes through `active`, both transitions are in the table). One `card.release` event
/// names the old holder, generation and lease end, `by`, `reason` and the card's states.
///
/// This is no reclaim: no `card.reclaim` event is written and the allowance of three reclaims is
/// not read or used. Every refusal writes nothing, not even a `fence_reject` event: the caller is
/// not the holder the fence checks, so this does not go through [`fenced`].
pub fn release_by_leader(
    w: &mut WriteLedger,
    card_id: i64,
    generation: i64,
    by: &str,
    reason: &str,
    early: Option<&EarlyProof<'_>>,
) -> Result<LeaderReleased, ReclaimError> {
    check_label("by", by, MAX_BY_LEN)?;
    check_label("reason", reason, MAX_REASON_LEN)?;
    w.with_write_tx(|tx, now| {
        let Some((state, current)) = card_row(tx, card_id)? else {
            return Ok(Err(ReclaimError::CardNotFound(card_id)));
        };
        if state == "done" {
            return Ok(Err(ReclaimError::CardDone(card_id)));
        }
        if current == 0 {
            return Ok(Err(ReclaimError::NoReservation));
        }
        if generation < current {
            return Ok(Err(ReclaimError::StaleGeneration {
                offered: generation,
                current,
            }));
        }
        if generation > current {
            return Ok(Err(ReclaimError::UnknownGeneration {
                offered: generation,
                current,
            }));
        }
        let Some(old) = load_reservation(tx, card_id, current)? else {
            return Ok(Err(ReclaimError::NoReservation));
        };
        if old.status != "held" {
            return Ok(Err(ReclaimError::NotHeld { status: old.status }));
        }
        if state == "review" {
            // The newest verdict of the card decides: a `fail` after a `pass` frees the release.
            let newest: Option<String> = tx
                .query_row(
                    "SELECT json_extract(payload, '$.verdict') FROM event \
                     WHERE card_id = ?1 AND kind = ?2 ORDER BY event_id DESC LIMIT 1",
                    params![card_id, super::workflow::VERDICT_KIND],
                    |r| r.get(0),
                )
                .optional()
                .map_err(LedgerError::from)?
                .flatten();
            if newest.as_deref() == Some("pass") {
                return Ok(Err(ReclaimError::VerdictPass { card_id }));
            }
        }
        match early {
            None if !lease_ended(old.lease_until, now) && state == "review" => {
                return Ok(Err(ReclaimError::LeaseHeldForAudit {
                    lease_until: old.lease_until,
                    now,
                }));
            }
            None if !lease_ended(old.lease_until, now) => {
                return Ok(Err(ReclaimError::LeaseLive {
                    lease_until: old.lease_until,
                    now,
                }));
            }
            Some(p) if old.holder != p.holder => {
                return Ok(Err(ReclaimError::HolderChanged {
                    proven: p.holder.to_string(),
                    current: old.holder,
                }));
            }
            _ => {}
        }
        tx.execute(
            "UPDATE reservation SET status = 'released', updated_at = ?1 WHERE reservation_id = ?2",
            params![now, old.reservation_id],
        )?;
        let state_after = match state.as_str() {
            "active" => {
                tx.execute(
                    "UPDATE card SET state = 'ready' WHERE card_id = ?1",
                    [card_id],
                )?;
                "ready".to_string()
            }
            // `review -> ready` is no transition: the card goes back to `active` first.
            "review" => {
                tx.execute(
                    "UPDATE card SET state = 'active' WHERE card_id = ?1",
                    [card_id],
                )?;
                tx.execute(
                    "UPDATE card SET state = 'ready' WHERE card_id = ?1",
                    [card_id],
                )?;
                "ready".to_string()
            }
            _ => state.clone(),
        };
        let mut payload = json!({
            "from_holder": old.holder,
            "from_generation": current,
            "from_lease_until": old.lease_until,
            "by": by,
            "reason": reason,
            "card_state": state,
            "card_state_after": state_after,
        });
        if let Some(p) = early {
            payload["early_proof"] = p.detail.clone();
            // The proof found work in the worktree and let the release go on: the worktree and
            // branch are marked as handed over, and the next reservation of the card must use
            // them while the folder exists (`handover_pin`).
            if p.detail.get("handover").is_some_and(Value::is_object) {
                payload["handed_over"] = json!({"worktree": old.worktree, "branch": old.branch});
            }
        }
        add_event(tx, now, by, card_id, "card.release", &payload)?;
        let previous = load_reservation(tx, card_id, current)?
            .ok_or_else(|| LedgerError::Sql("the released reservation cannot be read".into()))?;
        Ok(Ok(LeaderReleased {
            previous,
            card_state_before: state,
            card_state_after: state_after,
        }))
    })?
}

/// Records one `card.rescue` event for the leader's commit of a gone holder's uncommitted work
/// (SPEC-20261209-card-rescue-wip REQ-9). The commit is made before this call; the event is
/// written only when the reservation at `generation` is still the current one, `held`, and still
/// held by `holder`, so a card that changed hands in between records nothing. `detail` is a JSON
/// object (the commit, the branch, the counts, the proof of the holder's end); the holder, the
/// generation, `by` and `reason` are added to it. The reservation, its lease and the card's state
/// are not touched. Every refusal writes nothing.
pub fn record_rescue(
    w: &mut WriteLedger,
    card_id: i64,
    generation: i64,
    holder: &str,
    by: &str,
    reason: &str,
    detail: &Value,
) -> Result<(), ReclaimError> {
    check_label("by", by, MAX_BY_LEN)?;
    check_label("reason", reason, MAX_REASON_LEN)?;
    w.with_write_tx(|tx, now| {
        let Some((_state, current)) = card_row(tx, card_id)? else {
            return Ok(Err(ReclaimError::CardNotFound(card_id)));
        };
        if current == 0 {
            return Ok(Err(ReclaimError::NoReservation));
        }
        if generation < current {
            return Ok(Err(ReclaimError::StaleGeneration {
                offered: generation,
                current,
            }));
        }
        if generation > current {
            return Ok(Err(ReclaimError::UnknownGeneration {
                offered: generation,
                current,
            }));
        }
        let Some(old) = load_reservation(tx, card_id, current)? else {
            return Ok(Err(ReclaimError::NoReservation));
        };
        if old.status != "held" {
            return Ok(Err(ReclaimError::NotHeld { status: old.status }));
        }
        if old.holder != holder {
            return Ok(Err(ReclaimError::HolderChanged {
                proven: holder.to_string(),
                current: old.holder,
            }));
        }
        let mut payload = detail.clone();
        payload["holder"] = json!(holder);
        payload["generation"] = json!(generation);
        payload["by"] = json!(by);
        payload["reason"] = json!(reason);
        add_event(tx, now, by, card_id, "card.rescue", &payload)?;
        Ok(Ok(()))
    })?
}

/// The check before a push or a write: `Ok` only when `(holder, generation)` is the current
/// `held` reservation of the card and its lease has not ended (DB clock). Any other answer is a
/// [`FenceError`], and a reservation problem is recorded as a `fence_reject` event that stays
/// even though the call is refused. A successful check writes nothing.
pub fn fence(
    w: &mut WriteLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
) -> Result<(), FenceError> {
    check_holder(holder).map_err(FenceError::InvalidInput)?;
    fenced(w, "fence", card_id, holder, generation, true, |_, _, _| {
        Ok(())
    })
}

/// The same check as [`fence`] on a read-only connection: nothing is recorded and nothing is
/// created. For a status display; a guard that refuses writes should call [`fence`].
pub fn fence_check(
    r: &ReadLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
) -> Result<(), FenceError> {
    fence_check_with(r, card_id, holder, generation, true)
}

/// [`fence_check`] with the lease rule of the write it predicts: `need_live: false` is the
/// check `card done` makes (`workflow::done`), so a caller can refuse, read-only and before any
/// write, exactly the reservation problems `card done` would refuse and record.
pub fn fence_check_with(
    r: &ReadLedger,
    card_id: i64,
    holder: &str,
    generation: i64,
    need_live: bool,
) -> Result<(), FenceError> {
    check_holder(holder).map_err(FenceError::InvalidInput)?;
    let now: i64 = r
        .conn()
        .query_row("SELECT unixepoch()", [], |row| row.get(0))
        .map_err(LedgerError::from)?;
    evaluate(r.conn(), card_id, holder, generation, now, need_live)??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{classify, Kind};

    fn scope(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("src/p{i}/")).collect()
    }

    /// SPEC-20261119-card-reclaim-followups AC-2: the one test every lease-end decision uses,
    /// pinned at N-1, N and N+1 seconds so no test needs the clock to stand still.
    #[test]
    fn lease_ended_includes_the_lease_end_second() {
        assert!(!lease_ended(100, 99), "one second left: live");
        assert!(lease_ended(100, 100), "the lease-end second: ended");
        assert!(lease_ended(100, 101), "one second past: ended");
    }

    #[test]
    fn lease_bounds_accept_n_and_refuse_n_plus_one() {
        assert!(check_lease(MIN_LEASE_SECS).is_ok());
        assert!(check_lease(MIN_LEASE_SECS - 1).is_err());
        assert!(check_lease(MAX_LEASE_SECS).is_ok());
        assert!(check_lease(MAX_LEASE_SECS + 1).is_err());
        assert!(check_lease(0).is_err());
        assert!(check_lease(-1).is_err());
        assert!(check_lease(i64::MIN).is_err());
        assert!(check_lease(i64::MAX).is_err());
    }

    #[test]
    fn holder_length_accepts_1_and_200_and_refuses_0_and_201() {
        assert!(check_holder("a").is_ok());
        assert!(check_holder(&"a".repeat(MAX_HOLDER_LEN)).is_ok());
        assert!(check_holder("").is_err());
        assert!(check_holder(&"a".repeat(MAX_HOLDER_LEN + 1)).is_err());
        // Characters, not bytes: 200 multi-byte characters are inside the limit.
        assert!(check_holder(&"가".repeat(MAX_HOLDER_LEN)).is_ok());
        assert!(check_holder(&"가".repeat(MAX_HOLDER_LEN + 1)).is_err());
        assert!(check_holder(" lane").is_err());
        assert!(check_holder("lane ").is_err());
        assert!(check_holder("la\nne").is_err());
        assert!(check_holder("la\0ne").is_err());
    }

    #[test]
    fn pattern_count_and_length_accept_n_and_refuse_n_plus_one() {
        assert_eq!(check_scope(&scope(MAX_SCOPE_PATTERNS)).unwrap().len(), 64);
        assert!(matches!(
            check_scope(&scope(MAX_SCOPE_PATTERNS + 1)),
            Err(ReserveError::InvalidInput(_))
        ));
        assert_eq!(check_scope(&[]), Err(ReserveError::EmptyScope));
        let long = "a".repeat(MAX_PATTERN_LEN);
        assert!(check_scope(std::slice::from_ref(&long)).is_ok());
        assert!(matches!(
            check_scope(&[format!("{long}a")]),
            Err(ReserveError::InvalidInput(_))
        ));
        assert!(matches!(
            check_scope(&[String::new()]),
            Err(ReserveError::InvalidInput(_))
        ));
        assert!(matches!(
            check_scope(&["a\nb".to_string()]),
            Err(ReserveError::InvalidInput(_))
        ));
    }

    #[test]
    fn duplicate_patterns_are_dropped_and_count_before_dropping() {
        let dup = vec![
            "src/a".to_string(),
            "src/b".to_string(),
            "src/a".to_string(),
        ];
        assert_eq!(check_scope(&dup).unwrap(), vec!["src/a", "src/b"]);
        // 65 entries that are all the same still exceed the count limit.
        let many = vec!["src/a".to_string(); MAX_SCOPE_PATTERNS + 1];
        assert!(check_scope(&many).is_err());
    }

    #[test]
    fn worktree_and_branch_length_accept_n_and_refuse_n_plus_one() {
        let at = "a".repeat(MAX_FIELD_LEN);
        assert!(check_optional("worktree", Some(&at)).is_ok());
        assert!(check_optional("worktree", Some(&format!("{at}a"))).is_err());
        assert!(check_optional("branch", None).is_ok());
        assert!(check_optional("branch", Some("")).is_err());
    }

    #[test]
    fn every_error_has_a_distinct_code_and_a_kind_the_envelope_can_use() {
        let reserve: Vec<(ReserveError, &str, Kind)> = vec![
            (
                ReserveError::InvalidInput("x".into()),
                "invalid_input",
                Kind::InvalidInput,
            ),
            (ReserveError::EmptyScope, "empty_scope", Kind::InvalidInput),
            (
                ReserveError::CardNotFound(3),
                "card_not_found",
                Kind::NotFound,
            ),
            (
                ReserveError::CardNotReady {
                    state: "draft".into(),
                    withdraw_reason: None,
                },
                "card_not_ready",
                Kind::Conflict,
            ),
            (
                ReserveError::AlreadyHeld {
                    holder: "a".into(),
                    generation: 1,
                },
                "already_held",
                Kind::Conflict,
            ),
            (ReserveError::Ledger(LedgerError::Busy), "busy", Kind::Io),
        ];
        let mut seen = std::collections::HashSet::new();
        for (error, code, kind) in reserve {
            assert_eq!(error.code(), code);
            assert!(seen.insert(code), "{code} is used twice");
            assert_eq!(classify(&error.to_string()), kind, "{error}");
        }
        let fence: Vec<(FenceError, &str, Kind)> = vec![
            (
                FenceError::InvalidInput("x".into()),
                "invalid_input",
                Kind::InvalidInput,
            ),
            (
                FenceError::CardNotFound(3),
                "card_not_found",
                Kind::NotFound,
            ),
            (FenceError::NoReservation, "no_reservation", Kind::Conflict),
            (
                FenceError::StaleGeneration {
                    offered: 1,
                    current: 2,
                },
                "stale_generation",
                Kind::Conflict,
            ),
            (
                FenceError::UnknownGeneration {
                    offered: 3,
                    current: 2,
                },
                "unknown_generation",
                Kind::Conflict,
            ),
            (
                FenceError::NotHeld {
                    status: "released".into(),
                },
                "not_held",
                Kind::Conflict,
            ),
            (
                FenceError::WrongHolder {
                    held_by: "b".into(),
                },
                "wrong_holder",
                Kind::Conflict,
            ),
            (
                FenceError::LeaseExpired {
                    card_id: 1,
                    generation: 1,
                    lease_until: 1,
                    now: 2,
                },
                "lease_expired",
                Kind::Conflict,
            ),
            (FenceError::Ledger(LedgerError::Busy), "busy", Kind::Io),
        ];
        let mut seen = std::collections::HashSet::new();
        for (error, code, kind) in fence {
            assert_eq!(error.code(), code);
            assert!(seen.insert(code), "{code} is used twice");
            assert_eq!(classify(&error.to_string()), kind, "{error}");
        }
    }

    #[test]
    fn only_reservation_problems_are_recorded() {
        assert!(!FenceError::InvalidInput("x".into()).is_recorded());
        assert!(!FenceError::CardNotFound(1).is_recorded());
        assert!(!FenceError::Ledger(LedgerError::Busy).is_recorded());
        // The holder's own `release` of a `review` card is a state refusal, not a fence one.
        assert!(!FenceError::CardInReview {
            card_id: 1,
            generation: 1,
            lease_live: true
        }
        .is_recorded());
        assert!(FenceError::NoReservation.is_recorded());
        assert!(FenceError::StaleGeneration {
            offered: 1,
            current: 2
        }
        .is_recorded());
        assert!(FenceError::LeaseExpired {
            card_id: 1,
            generation: 1,
            lease_until: 1,
            now: 2
        }
        .is_recorded());
    }
}
