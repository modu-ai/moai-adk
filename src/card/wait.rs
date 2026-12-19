//! What `moai card wait` does (SPEC-20261122-card-wait): wait, with a timeout that must be given,
//! for the next note a lane cares about, and print it once.
//!
//! The wait fixes a start mark (`--since`, else the largest note id in the ledger), then polls the
//! ledger read-only every `--every` seconds. A poll keeps the local notes above the mark that are
//! on a named card, or whose first line holds `all lanes` in any case on a card that is not done,
//! and leaves out the notes of a `--not-author` name. The first poll that keeps any ends the wait
//! with all of them (`outcome: "note"`); the timeout ends it with none (`outcome: "timeout"`).
//! Nothing is printed while it waits, and nothing is written. The judgement is [`matching`], a
//! function of plain rows, so its edges are tested without a ledger; [`wait`] reads the rows.
//!
//! `--as reviewer` is the event form of the same wait: it names no card and ends on the ledger
//! event that calls the caller (the audit assignment `card submit` writes), see [`wait_as`]. The
//! mark is then an event id, and [`assigned_to`] is the plain-row judgement.

use super::input::{self, CardRef};
use crate::ledger::{self, LedgerError};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, String>;

/// The longest `--timeout`, in seconds: 12 hours.
pub const TIMEOUT_MAX_SECS: u64 = 12 * 60 * 60;
/// `--every` when it is not given, in seconds.
pub const EVERY_DEFAULT_SECS: u64 = 15;
/// The longest `--every`, in seconds.
pub const EVERY_MAX_SECS: u64 = 300;
/// The longest `--not-author`, in characters.
pub const AUTHOR_MAX_CHARS: usize = 80;
/// The longest first line printed, in characters (as `card inbox` prints it).
const LINE_MAX_CHARS: usize = 200;
/// How long one poll waits for a writer before it counts as a poll that found nothing.
const POLL_BUSY: Duration = Duration::from_millis(250);
/// The event kind of a landing (`card land` and `card land-batch` write it).
const LANDED_KIND: &str = "card.landed";
/// The text whose presence in a first line, in any case, makes a note an announcement.
const ANNOUNCEMENT: &str = "all lanes";

/// `<n>`, `<n>s`, `<n>m` or `<n>h` in seconds: ASCII digits, no sign, no space, no fraction.
fn seconds(text: &str) -> Option<u64> {
    let (digits, unit) = match text.as_bytes().last()? {
        b's' => (&text[..text.len() - 1], 1),
        b'm' => (&text[..text.len() - 1], 60),
        b'h' => (&text[..text.len() - 1], 60 * 60),
        _ => (text, 1),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok()?.checked_mul(unit)
}

fn within(text: &str, max: u64, limit: &str) -> Result<u64> {
    match seconds(text) {
        Some(n) if (1..=max).contains(&n) => Ok(n),
        _ => Err(format!(
            "write <n>, <n>s, <n>m or <n>h between 1 second and {limit}"
        )),
    }
}

/// `--timeout`: 1 second to [`TIMEOUT_MAX_SECS`]. The command line uses it as its parser, so a
/// value it refuses is a usage error before the ledger is read.
pub fn timeout_arg(text: &str) -> Result<u64> {
    within(text, TIMEOUT_MAX_SECS, "12 hours")
}

/// `--every`: 1 to [`EVERY_MAX_SECS`] seconds, a usage error otherwise (as [`timeout_arg`]).
pub fn every_arg(text: &str) -> Result<u64> {
    within(text, EVERY_MAX_SECS, "300 seconds")
}

/// A local note above the mark, as a poll reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub card_id: i64,
    pub note_id: i64,
    pub kind: String,
    pub author: String,
    /// The note's first line.
    pub line: String,
    pub created_at: i64,
    /// The note's card is `done`.
    pub done: bool,
}

/// Whether a first line is an announcement to every lane: it holds `all lanes` in any case.
fn announces(line: &str) -> bool {
    line.to_lowercase().contains(ANNOUNCEMENT)
}

/// The notes that end a wait, by note id: above `mark`, by none of `not_authors`, and on one of
/// `cards` or announcing to all lanes on a card that is not done. `rows` come in any order.
pub fn matching<'a>(
    rows: &'a [Row],
    cards: &BTreeSet<i64>,
    not_authors: &[String],
    mark: i64,
) -> Vec<&'a Row> {
    let mut found: Vec<&Row> = rows
        .iter()
        .filter(|row| row.note_id > mark)
        .filter(|row| !not_authors.contains(&row.author))
        .filter(|row| cards.contains(&row.card_id) || (!row.done && announces(&row.line)))
        .collect();
    found.sort_by_key(|row| row.note_id);
    found
}

/// What `card wait` was asked, after the command line read it.
pub struct WaitRequest<'a> {
    /// The card names, `C-<n>` or `#<source number>`; at least one, and none with `role`.
    pub cards: &'a [String],
    pub timeout_secs: u64,
    pub every_secs: u64,
    /// The start mark; `None` takes the largest note id (or, with `role`, event id) in the ledger.
    pub since: Option<i64>,
    pub not_authors: &'a [String],
    /// `--as <role>`: wait for the ledger events a role is called by, not for notes on cards
    /// ([`ROLES`]).
    pub role: Option<&'a str>,
}

/// The roles `--as` takes. A reviewer is called by the assignment of an audit
/// (SPEC-20261209-auditor-auto-assign writes it at `card submit`, `card assign` overwrites it); the
/// leader is called by a PASS verdict that joins the landing queue (`card land-queue` reads it); an
/// author is called by a verdict or a landing on a card the caller held.
pub const ROLES: &[&str] = &["reviewer", "leader", "author"];

/// `--as`: one of [`ROLES`], a usage error otherwise (as [`timeout_arg`]).
pub fn role_arg(text: &str) -> Result<String> {
    if ROLES.contains(&text) {
        Ok(text.to_string())
    } else {
        Err(format!("write one of: {}", ROLES.join(", ")))
    }
}

/// A `card.audit_assigned` event above the mark, as a poll reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssignedRow {
    pub event_id: i64,
    pub card_id: i64,
    /// The one who wrote the assignment: `auto` at a submit, a session for `card assign`.
    pub actor: String,
    pub at: i64,
    /// The session the audit was assigned to.
    pub auditor: String,
    /// The card's state now.
    pub state: String,
}

/// The assignments that call `session`: above `mark`, naming it as the auditor (through the
/// identity rule of the verdict writer, so a session id with or without its worktree key), on a
/// card that is still in `review`. `rows` come in any order; the answer is by event id.
pub fn assigned_to<'a>(rows: &'a [AssignedRow], session: &str, mark: i64) -> Vec<&'a AssignedRow> {
    let mut found: Vec<&AssignedRow> = rows
        .iter()
        .filter(|row| row.event_id > mark)
        .filter(|row| row.state == "review")
        .filter(|row| crate::trailers::same_identity(&row.auditor, session))
        .collect();
    found.sort_by_key(|row| row.event_id);
    found
}

/// A PASS verdict above the mark that is its card's newest verdict, as a poll reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedRow {
    pub event_id: i64,
    pub card_id: i64,
    /// The session that wrote the verdict.
    pub actor: String,
    pub at: i64,
    /// The head the verdict passed.
    pub head: String,
    /// The card's state now.
    pub state: String,
}

/// The PASS verdicts that put a card in the landing queue: above `mark`, on a card that is still
/// in `review` (a landing closes it, a reopen takes it out). `rows` come in any order; the answer
/// is by event id, the order the queue lands them in.
pub fn queued_since(rows: &[QueuedRow], mark: i64) -> Vec<&QueuedRow> {
    let mut found: Vec<&QueuedRow> = rows
        .iter()
        .filter(|row| row.event_id > mark)
        .filter(|row| row.state == "review")
        .collect();
    found.sort_by_key(|row| row.event_id);
    found
}

/// A verdict or a landing on a card, with one holder of that card, as a poll reads it. A card
/// held in several generations gives one row for each holder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthoredRow {
    pub event_id: i64,
    pub card_id: i64,
    /// `card.verdict` or `card.landed`.
    pub kind: String,
    /// The session that wrote the event.
    pub actor: String,
    pub at: i64,
    /// The head the verdict judged or the landing moved the integration branch to.
    pub head: String,
    /// The verdict word (`pass` or `fail`); empty for a landing.
    pub verdict: String,
    /// One session that held the card in some generation.
    pub holder: String,
}

/// The events that call `session` as an author: above `mark`, on a card that `session` held in
/// any generation (through the identity rule of the verdict writer). `rows` come in any order; the
/// answer is by event id, each event once.
pub fn authored_by<'a>(rows: &'a [AuthoredRow], session: &str, mark: i64) -> Vec<&'a AuthoredRow> {
    let mut found: Vec<&AuthoredRow> = rows
        .iter()
        .filter(|row| row.event_id > mark)
        .filter(|row| crate::trailers::same_identity(&row.holder, session))
        .collect();
    found.sort_by_key(|row| row.event_id);
    found.dedup_by_key(|row| row.event_id);
    found
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card wait refused: {why}")
}

fn db(e: rusqlite::Error) -> String {
    LedgerError::from(e).to_string()
}

/// The card ids of the names, each checked against the ledger.
fn resolve(conn: &Connection, refs: &[CardRef]) -> Result<BTreeSet<i64>> {
    let mut ids = BTreeSet::new();
    for which in refs {
        match *which {
            CardRef::Id(n) => {
                let found: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM card WHERE card_id = ?1)",
                        [n],
                        |r| r.get(0),
                    )
                    .map_err(db)?;
                if !found {
                    return Err(format!(
                        "card not found: there is no {}",
                        input::card_name(n)
                    ));
                }
                ids.insert(n);
            }
            CardRef::SourceNumber(n) => {
                let mut stmt = conn
                    .prepare("SELECT card_id FROM card WHERE source_number = ?1 ORDER BY card_id")
                    .map_err(db)?;
                let found = stmt
                    .query_map([n], |r| r.get::<_, i64>(0))
                    .map_err(db)?
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(db)?;
                match found.as_slice() {
                    [one] => {
                        ids.insert(*one);
                    }
                    [] => return Err(format!("card not found: no card came from #{n}")),
                    many => {
                        let names: Vec<String> =
                            many.iter().map(|c| input::card_name(*c)).collect();
                        return Err(refused(format!(
                            "#{n} matches {} cards ({}); name one by its C-number",
                            many.len(),
                            names.join(", ")
                        )));
                    }
                }
            }
        }
    }
    Ok(ids)
}

/// One poll: the local notes above `mark`, with only the first line of each leaving the
/// database (a note can be 1 MiB). A ledger that another process holds past [`POLL_BUSY`] is a
/// poll that found nothing; the next one reads it again.
fn poll(home: &Path, project_id: &str, mark: i64) -> Result<Vec<Row>> {
    let read = || -> std::result::Result<Vec<Row>, LedgerError> {
        let ledger = ledger::open::open_read_only_within(home, project_id, POLL_BUSY)?;
        let mut stmt = ledger.conn().prepare(
            "SELECT n.card_id, n.note_id, n.kind, n.author, n.created_at, \
                    substr(CASE WHEN instr(n.body, char(10)) > 0 \
                                THEN substr(n.body, 1, instr(n.body, char(10)) - 1) \
                                ELSE n.body END, 1, 2000), \
                    c.state = 'done' \
               FROM card_note n JOIN card c ON c.card_id = n.card_id \
              WHERE n.origin = 'local' AND n.note_id > ?1 \
              ORDER BY n.note_id",
        )?;
        let rows = stmt
            .query_map([mark], |r| {
                Ok(Row {
                    card_id: r.get(0)?,
                    note_id: r.get(1)?,
                    kind: r.get(2)?,
                    author: r.get(3)?,
                    created_at: r.get(4)?,
                    line: r.get(5)?,
                    done: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    };
    match read() {
        Ok(rows) => Ok(rows),
        Err(LedgerError::Busy) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// One poll for a reviewer: the assignments above `mark` that are still the card's newest and
/// that no verdict followed (an audit that was judged needs no wake). Only the columns a wake
/// prints leave the database. A ledger another process holds past [`POLL_BUSY`] is a poll that
/// found nothing, as in [`poll`].
fn poll_assigned(home: &Path, project_id: &str, mark: i64) -> Result<Vec<AssignedRow>> {
    let read = || -> std::result::Result<Vec<AssignedRow>, LedgerError> {
        let ledger = ledger::open::open_read_only_within(home, project_id, POLL_BUSY)?;
        let mut stmt = ledger.conn().prepare(
            "SELECT e.event_id, e.card_id, e.actor, e.at, \
                    COALESCE(json_extract(e.payload, '$.auditor'), ''), c.state \
               FROM event e JOIN card c ON c.card_id = e.card_id \
              WHERE e.kind = ?1 AND e.event_id > ?2 \
                AND NOT EXISTS (SELECT 1 FROM event n WHERE n.card_id = e.card_id \
                                   AND n.kind = ?1 AND n.event_id > e.event_id) \
                AND NOT EXISTS (SELECT 1 FROM event v WHERE v.card_id = e.card_id \
                                   AND v.kind = ?3 AND v.event_id > e.event_id) \
              ORDER BY e.event_id",
        )?;
        let rows = stmt
            .query_map(
                rusqlite::params![
                    crate::ledger::workflow::AUDIT_ASSIGNED_KIND,
                    mark,
                    crate::ledger::workflow::VERDICT_KIND
                ],
                |r| {
                    Ok(AssignedRow {
                        event_id: r.get(0)?,
                        card_id: r.get(1)?,
                        actor: r.get(2)?,
                        at: r.get(3)?,
                        auditor: r.get(4)?,
                        state: r.get(5)?,
                    })
                },
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    };
    match read() {
        Ok(rows) => Ok(rows),
        Err(LedgerError::Busy) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// One poll for the leader: the PASS verdicts above `mark` that are still their card's newest
/// verdict (a FAIL or a newer PASS after one replaces it). A ledger another process holds past
/// [`POLL_BUSY`] is a poll that found nothing, as in [`poll`].
fn poll_queued(home: &Path, project_id: &str, mark: i64) -> Result<Vec<QueuedRow>> {
    let read = || -> std::result::Result<Vec<QueuedRow>, LedgerError> {
        let ledger = ledger::open::open_read_only_within(home, project_id, POLL_BUSY)?;
        let mut stmt = ledger.conn().prepare(
            "SELECT e.event_id, e.card_id, e.actor, e.at, \
                    COALESCE(json_extract(e.payload, '$.head'), ''), c.state \
               FROM event e JOIN card c ON c.card_id = e.card_id \
              WHERE e.kind = ?1 AND e.event_id > ?2 \
                AND json_extract(e.payload, '$.verdict') = 'pass' \
                AND NOT EXISTS (SELECT 1 FROM event n WHERE n.card_id = e.card_id \
                                   AND n.kind = ?1 AND n.event_id > e.event_id) \
              ORDER BY e.event_id",
        )?;
        let rows = stmt
            .query_map(
                rusqlite::params![crate::ledger::workflow::VERDICT_KIND, mark],
                |r| {
                    Ok(QueuedRow {
                        event_id: r.get(0)?,
                        card_id: r.get(1)?,
                        actor: r.get(2)?,
                        at: r.get(3)?,
                        head: r.get(4)?,
                        state: r.get(5)?,
                    })
                },
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    };
    match read() {
        Ok(rows) => Ok(rows),
        Err(LedgerError::Busy) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// One poll for an author: the verdicts and landings above `mark`, each with every holder of its
/// card. A ledger another process holds past [`POLL_BUSY`] is a poll that found nothing, as in
/// [`poll`].
fn poll_authored(home: &Path, project_id: &str, mark: i64) -> Result<Vec<AuthoredRow>> {
    let read = || -> std::result::Result<Vec<AuthoredRow>, LedgerError> {
        let ledger = ledger::open::open_read_only_within(home, project_id, POLL_BUSY)?;
        let mut stmt = ledger.conn().prepare(
            "SELECT e.event_id, e.card_id, e.kind, e.actor, e.at, \
                    COALESCE(json_extract(e.payload, '$.head'), ''), \
                    COALESCE(json_extract(e.payload, '$.verdict'), ''), r.holder \
               FROM event e JOIN reservation r ON r.card_id = e.card_id \
              WHERE e.kind IN (?1, ?2) AND e.event_id > ?3 \
              ORDER BY e.event_id",
        )?;
        let rows = stmt
            .query_map(
                rusqlite::params![crate::ledger::workflow::VERDICT_KIND, LANDED_KIND, mark],
                |r| {
                    Ok(AuthoredRow {
                        event_id: r.get(0)?,
                        card_id: r.get(1)?,
                        kind: r.get(2)?,
                        actor: r.get(3)?,
                        at: r.get(4)?,
                        head: r.get(5)?,
                        verdict: r.get(6)?,
                        holder: r.get(7)?,
                    })
                },
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    };
    match read() {
        Ok(rows) => Ok(rows),
        Err(LedgerError::Busy) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// The session id of the caller, when the host gives one (as `card take` reads it).
fn caller_session() -> Option<String> {
    std::env::var("CLAUDE_CODE_SESSION_ID")
        .or_else(|_| std::env::var("CODEX_THREAD_ID"))
        .ok()
        .filter(|s| !s.trim().is_empty())
}

/// The clock the wait reads and sleeps on. The command uses [`SystemClock`]; a test drives the
/// wait with a clock it moves by hand, so what it checks about time is a count and not a measure.
trait Clock {
    fn now(&self) -> Instant;
    fn sleep(&self, duration: Duration);
}

/// The machine's clock.
struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// Polls until `found` returns something or `deadline` passes: the first poll at once, then one
/// every `every`, the last one at the deadline. It never runs past the deadline plus one poll.
fn until<T>(
    clock: &dyn Clock,
    deadline: Instant,
    every: Duration,
    mut found: impl FnMut() -> Result<Vec<T>>,
) -> Result<Vec<T>> {
    loop {
        let got = found()?;
        if !got.is_empty() {
            return Ok(got);
        }
        let now = clock.now();
        if now >= deadline {
            return Ok(got);
        }
        clock.sleep(every.min(deadline - now));
    }
}

/// A finished wait: what the start read gave, what the polls kept and how long it took.
struct Waited<S, T> {
    start: S,
    rows: Vec<T>,
    waited: Duration,
}

/// The whole wait on `clock`: fix the start time, run the start read, then poll. The clock is read
/// before the start read, so a ledger another process holds at the start counts in the timeout
/// (the read waits at most the ledger's own limit): a start read that used up the whole timeout
/// leaves one poll and the timeout, not the timeout over again.
fn run_wait<S, T>(
    clock: &dyn Clock,
    timeout: Duration,
    every: Duration,
    start: impl FnOnce() -> Result<S>,
    mut poll: impl FnMut(&S) -> Result<Vec<T>>,
) -> Result<Waited<S, T>> {
    let started = clock.now();
    let deadline = started + timeout;
    let start = start()?;
    let rows = until(clock, deadline, every, || poll(&start))?;
    Ok(Waited {
        start,
        rows,
        waited: clock.now().saturating_duration_since(started),
    })
}

/// The first line of a note, cut to [`LINE_MAX_CHARS`] characters.
fn shown(line: &str) -> String {
    line.trim_end().chars().take(LINE_MAX_CHARS).collect()
}

/// `card wait --card NAME… --timeout T [--every S] [--since N] [--not-author NAME…]`. Reads only.
/// An unknown card, an absent ledger or one the ledger refuses is refused before the wait, and
/// nothing is created.
pub fn wait(project: &Path, home: &Path, request: &WaitRequest) -> Result<Value> {
    if !(1..=TIMEOUT_MAX_SECS).contains(&request.timeout_secs) {
        return Err(refused("--timeout must be 1 second to 12 hours"));
    }
    if !(1..=EVERY_MAX_SECS).contains(&request.every_secs) {
        return Err(refused("--every must be 1 to 300 seconds"));
    }
    if let Some(role) = request.role {
        return wait_as(project, home, request, role, caller_session().as_deref());
    }
    if request.cards.is_empty() {
        return Err(refused(
            "name at least one card with --card, or a role with --as",
        ));
    }
    let refs = request
        .cards
        .iter()
        .map(|name| input::parse_ref(name.trim()).map_err(refused))
        .collect::<Result<Vec<CardRef>>>()?;
    for name in request.not_authors {
        if name.trim().is_empty()
            || name.chars().count() > AUTHOR_MAX_CHARS
            || name.chars().any(char::is_control)
        {
            return Err(refused(format!(
                "--not-author must be one line of 1 to {AUTHOR_MAX_CHARS} characters"
            )));
        }
    }
    if request.since.is_some_and(|n| n < 0) {
        return Err(refused("--since must be 0 or more"));
    }
    let id = ledger::command::project_id_of(project)?;
    let waited = run_wait(
        &SystemClock,
        Duration::from_secs(request.timeout_secs),
        Duration::from_secs(request.every_secs),
        // The names and the mark come from one read-only connection, closed before the wait.
        || {
            let ledger = ledger::open_read_only(home, &id).map_err(|e| match e {
                LedgerError::Absent => super::command::ABSENT_HINT.to_string(),
                other => other.to_string(),
            })?;
            let conn = ledger.conn();
            let cards = resolve(conn, &refs)?;
            let mark = match request.since {
                Some(n) => n,
                None => conn
                    .query_row("SELECT COALESCE(MAX(note_id), 0) FROM card_note", [], |r| {
                        r.get(0)
                    })
                    .map_err(db)?,
            };
            Ok((cards, mark))
        },
        |(cards, mark)| {
            let rows = poll(home, &id, *mark)?;
            let kept: Vec<Row> = matching(&rows, cards, request.not_authors, *mark)
                .into_iter()
                .cloned()
                .collect();
            Ok(kept)
        },
    )?;
    let (cards, mark) = waited.start;
    let rows = waited.rows;
    let waited = waited.waited.as_secs();
    let items: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "card": input::card_name(row.card_id), "card_id": row.card_id,
                "note_id": row.note_id, "kind": row.kind, "author": row.author,
                "created_at": row.created_at, "line": shown(&row.line),
            })
        })
        .collect();
    let names: Vec<String> = cards.iter().map(|c| input::card_name(*c)).collect();
    Ok(json!({
        "action": "wait", "project_id": id,
        "outcome": if items.is_empty() { "timeout" } else { "note" },
        "cards": names, "not_authors": request.not_authors, "mark": mark,
        "waited_secs": waited, "count": items.len(), "items": items, "writes": false,
    }))
}

/// `card wait --as reviewer --timeout T [--every S] [--since N]`: the ledger event that calls the
/// caller to audit a card, printed once. A reviewer holds no card, so it names none: the wait ends
/// on the first `card.audit_assigned` event above the mark that names this session and is still
/// the card's newest assignment, with no verdict after it (`outcome: "event"`; `timeout` with
/// none). The mark is an event id (`--since`, else the largest event id at the start; `--since 0`
/// lists every assignment still open for this session). Reads only, and needs no message tool: the
/// event is the one `card submit` writes. It refuses a card name and `--not-author`, which belong
/// to the note wait.
fn wait_as(
    project: &Path,
    home: &Path,
    request: &WaitRequest,
    role: &str,
    session: Option<&str>,
) -> Result<Value> {
    if !ROLES.contains(&role) {
        return Err(refused(format!("--as takes one of: {}", ROLES.join(", "))));
    }
    if !request.cards.is_empty() || !request.not_authors.is_empty() {
        return Err(refused(
            "--as waits for the events that call a role: leave out --card and --not-author",
        ));
    }
    if request.since.is_some_and(|n| n < 0) {
        return Err(refused("--since must be 0 or more"));
    }
    if role == "leader" {
        return wait_leader(project, home, request);
    }
    let Some(session) = session else {
        return Err(refused(
            "--as needs the caller's session: the host sets CLAUDE_CODE_SESSION_ID or CODEX_THREAD_ID",
        ));
    };
    if role == "author" {
        return wait_author(project, home, request, session);
    }
    let id = ledger::command::project_id_of(project)?;
    let waited = run_wait(
        &SystemClock,
        Duration::from_secs(request.timeout_secs),
        Duration::from_secs(request.every_secs),
        || {
            let ledger = ledger::open_read_only(home, &id).map_err(|e| match e {
                LedgerError::Absent => super::command::ABSENT_HINT.to_string(),
                other => other.to_string(),
            })?;
            match request.since {
                Some(n) => Ok(n),
                None => ledger
                    .conn()
                    .query_row("SELECT COALESCE(MAX(event_id), 0) FROM event", [], |r| {
                        r.get(0)
                    })
                    .map_err(db),
            }
        },
        |mark| {
            let rows = poll_assigned(home, &id, *mark)?;
            Ok(assigned_to(&rows, session, *mark)
                .into_iter()
                .cloned()
                .collect::<Vec<AssignedRow>>())
        },
    )?;
    let mark = waited.start;
    let rows = waited.rows;
    let waited = waited.waited.as_secs();
    // The head and base the audit is of come from the card's READY note, read once after the wake.
    let ranges: Vec<Option<(String, Option<String>)>> = if rows.is_empty() {
        Vec::new()
    } else {
        let ledger = ledger::open_read_only(home, &id).map_err(|e| e.to_string())?;
        rows.iter()
            .map(|row| {
                super::auditor_candidates::ready_range(project, ledger.conn(), row.card_id)
                    .ok()
                    .flatten()
                    .map(|r| (r.head, r.base))
            })
            .collect()
    };
    let items: Vec<Value> = rows
        .iter()
        .zip(ranges)
        .map(|(row, range)| {
            json!({
                "card": input::card_name(row.card_id), "card_id": row.card_id,
                "event_id": row.event_id, "kind": crate::ledger::workflow::AUDIT_ASSIGNED_KIND,
                "actor": row.actor, "auditor": row.auditor, "created_at": row.at,
                "head": range.as_ref().map(|r| r.0.clone()),
                "base": range.as_ref().and_then(|r| r.1.clone()),
            })
        })
        .collect();
    Ok(json!({
        "action": "wait", "project_id": id, "role": role, "session": session,
        "outcome": if items.is_empty() { "timeout" } else { "event" },
        "mark": mark, "waited_secs": waited, "count": items.len(), "items": items,
        "writes": false,
    }))
}

/// `card wait --as author --timeout T [--every S] [--since N]`: the ledger event that calls the
/// caller back to a card it held, printed once. The wait ends on the first `card.verdict` or
/// `card.landed` event above the mark on a card the caller held in any generation
/// (`outcome: "event"`; `timeout` with none). The mark is an event id, as for the reviewer;
/// `--since 0` lists every verdict and landing on the caller's cards. It needs no message tool and
/// writes nothing: the verdict and the landing are the events `card verdict` and `card land` write.
fn wait_author(project: &Path, home: &Path, request: &WaitRequest, session: &str) -> Result<Value> {
    let id = ledger::command::project_id_of(project)?;
    let waited = run_wait(
        &SystemClock,
        Duration::from_secs(request.timeout_secs),
        Duration::from_secs(request.every_secs),
        || {
            let ledger = ledger::open_read_only(home, &id).map_err(|e| match e {
                LedgerError::Absent => super::command::ABSENT_HINT.to_string(),
                other => other.to_string(),
            })?;
            match request.since {
                Some(n) => Ok(n),
                None => ledger
                    .conn()
                    .query_row("SELECT COALESCE(MAX(event_id), 0) FROM event", [], |r| {
                        r.get(0)
                    })
                    .map_err(db),
            }
        },
        |mark| {
            let rows = poll_authored(home, &id, *mark)?;
            Ok(authored_by(&rows, session, *mark)
                .into_iter()
                .cloned()
                .collect::<Vec<AuthoredRow>>())
        },
    )?;
    let mark = waited.start;
    let rows = waited.rows;
    let waited = waited.waited.as_secs();
    let items: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "card": input::card_name(row.card_id), "card_id": row.card_id,
                "event_id": row.event_id, "kind": row.kind,
                "actor": row.actor, "head": row.head, "created_at": row.at,
                "verdict": (!row.verdict.is_empty()).then(|| row.verdict.clone()),
            })
        })
        .collect();
    Ok(json!({
        "action": "wait", "project_id": id, "role": "author", "session": session,
        "outcome": if items.is_empty() { "timeout" } else { "event" },
        "mark": mark, "waited_secs": waited, "count": items.len(), "items": items,
        "writes": false,
    }))
}

/// `card wait --as leader --timeout T [--every S] [--since N]`: the ledger event that puts a card
/// in the landing queue, printed once. The wait ends on the first PASS verdict above the mark that
/// is still its card's newest verdict, on a card still in `review` (`outcome: "event"`; `timeout`
/// with none). The mark is an event id, as for the reviewer; `--since 0` lists every PASS still
/// waiting for a landing. The wake only tells the leader to run `card land-queue --preflight`: it
/// judges no hold, tier or tip, lands nothing and writes nothing.
fn wait_leader(project: &Path, home: &Path, request: &WaitRequest) -> Result<Value> {
    let id = ledger::command::project_id_of(project)?;
    let waited = run_wait(
        &SystemClock,
        Duration::from_secs(request.timeout_secs),
        Duration::from_secs(request.every_secs),
        || {
            let ledger = ledger::open_read_only(home, &id).map_err(|e| match e {
                LedgerError::Absent => super::command::ABSENT_HINT.to_string(),
                other => other.to_string(),
            })?;
            match request.since {
                Some(n) => Ok(n),
                None => ledger
                    .conn()
                    .query_row("SELECT COALESCE(MAX(event_id), 0) FROM event", [], |r| {
                        r.get(0)
                    })
                    .map_err(db),
            }
        },
        |mark| {
            let rows = poll_queued(home, &id, *mark)?;
            Ok(queued_since(&rows, *mark)
                .into_iter()
                .cloned()
                .collect::<Vec<QueuedRow>>())
        },
    )?;
    let mark = waited.start;
    let rows = waited.rows;
    let waited = waited.waited.as_secs();
    let items: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "card": input::card_name(row.card_id), "card_id": row.card_id,
                "event_id": row.event_id, "kind": crate::ledger::workflow::VERDICT_KIND,
                "actor": row.actor, "head": row.head, "created_at": row.at,
            })
        })
        .collect();
    Ok(json!({
        "action": "wait", "project_id": id, "role": "leader",
        "outcome": if items.is_empty() { "timeout" } else { "event" },
        "mark": mark, "waited_secs": waited, "count": items.len(), "items": items,
        "writes": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queued(event_id: i64, card_id: i64, state: &str) -> QueuedRow {
        QueuedRow {
            event_id,
            card_id,
            actor: "reviewer".to_string(),
            at: 0,
            head: "a".repeat(40),
            state: state.to_string(),
        }
    }

    #[test]
    fn a_pass_joins_the_queue_only_above_the_mark_and_on_a_card_in_review_in_event_order() {
        let rows = vec![
            queued(9, 3, "review"),
            queued(4, 1, "review"),
            queued(7, 2, "done"),
            queued(6, 4, "active"),
            queued(5, 5, "review"),
        ];
        let ids = |mark| -> Vec<i64> {
            queued_since(&rows, mark)
                .iter()
                .map(|r| r.event_id)
                .collect()
        };
        assert_eq!(ids(0), vec![4, 5, 9]);
        assert_eq!(ids(4), vec![5, 9]);
        assert_eq!(ids(9), Vec::<i64>::new());
    }

    fn authored(event_id: i64, card_id: i64, kind: &str, holder: &str) -> AuthoredRow {
        AuthoredRow {
            event_id,
            card_id,
            kind: kind.to_string(),
            actor: "leader".to_string(),
            at: 0,
            head: "a".repeat(40),
            verdict: String::new(),
            holder: holder.to_string(),
        }
    }

    #[test]
    fn an_author_is_called_by_events_above_the_mark_on_a_card_it_held_once_each_in_order() {
        let me = "11111111-2222-3333-4444-555555555555";
        let rows = vec![
            authored(9, 1, "card.landed", me),
            authored(4, 1, "card.verdict", me),
            authored(6, 2, "card.landed", "someone-else"),
            // A card held in two generations by the same session gives one row for each holder
            // row of the card; the event is still reported once.
            authored(8, 3, "card.verdict", me),
            authored(8, 3, "card.verdict", &format!("{me}:worktree")),
            authored(2, 1, "card.verdict", me),
        ];
        let ids: Vec<i64> = authored_by(&rows, me, 3)
            .iter()
            .map(|r| r.event_id)
            .collect();
        assert_eq!(ids, vec![4, 8, 9]);
        assert!(authored_by(&rows, me, 9).is_empty());
        assert!(authored_by(&rows, "a-session-that-never-held", 0).is_empty());
    }

    fn assigned(event_id: i64, card_id: i64, auditor: &str, state: &str) -> AssignedRow {
        AssignedRow {
            event_id,
            card_id,
            actor: "auto".to_string(),
            at: 0,
            auditor: auditor.to_string(),
            state: state.to_string(),
        }
    }

    const ME: &str = "11111111-2222-3333-4444-555555555555";
    const OTHER: &str = "66666666-7777-8888-9999-000000000000";

    #[test]
    fn an_assignment_calls_only_the_named_session_on_a_card_in_review_above_the_mark() {
        let rows = [
            assigned(5, 1, ME, "review"),
            assigned(6, 2, OTHER, "review"),
            assigned(7, 3, ME, "ready"),
            assigned(8, 4, ME, "review"),
        ];
        let ids = |mark: i64| -> Vec<i64> {
            assigned_to(&rows, ME, mark)
                .into_iter()
                .map(|r| r.event_id)
                .collect()
        };
        assert_eq!(ids(0), vec![5, 8]);
        assert_eq!(ids(5), vec![8]);
        assert_eq!(ids(8), Vec::<i64>::new());
    }

    #[test]
    fn the_worktree_key_of_an_assigned_identity_still_names_the_session() {
        let rows = [assigned(5, 1, &format!("{ME}:0123456789ab"), "review")];
        assert_eq!(assigned_to(&rows, ME, 0).len(), 1);
        assert!(assigned_to(&rows, OTHER, 0).is_empty());
    }

    #[test]
    fn a_role_word_is_checked_before_the_ledger_is_read() {
        assert_eq!(role_arg("reviewer").unwrap(), "reviewer");
        assert!(role_arg("auditor").is_err());
        assert!(role_arg("").is_err());
    }

    fn row(card_id: i64, note_id: i64, author: &str, line: &str, done: bool) -> Row {
        Row {
            card_id,
            note_id,
            kind: "comment".to_string(),
            author: author.to_string(),
            line: line.to_string(),
            created_at: 0,
            done,
        }
    }

    fn ids(rows: &[Row], cards: &[i64], not_authors: &[&str], mark: i64) -> Vec<i64> {
        let cards: BTreeSet<i64> = cards.iter().copied().collect();
        let not_authors: Vec<String> = not_authors.iter().map(|s| s.to_string()).collect();
        matching(rows, &cards, &not_authors, mark)
            .into_iter()
            .map(|row| row.note_id)
            .collect()
    }

    #[test]
    fn a_note_on_a_named_card_is_kept_and_one_on_another_card_is_not() {
        let rows = [
            row(1, 10, "leader", "answer", false),
            row(2, 11, "leader", "answer to someone else", false),
            row(3, 12, "leader", "on a named card that is done", true),
        ];
        assert_eq!(ids(&rows, &[1, 3], &[], 0), vec![10, 12]);
        assert_eq!(ids(&rows, &[2], &[], 0), vec![11]);
        assert_eq!(ids(&rows, &[], &[], 0), Vec::<i64>::new());
    }

    #[test]
    fn all_lanes_in_the_first_line_in_any_case_is_kept_on_any_card_that_is_not_done() {
        let rows = [
            row(5, 1, "leader", "ALL LANES: stop pushing", false),
            row(6, 2, "leader", "notice to all lanes", false),
            row(7, 3, "leader", "All Lanes rebase now", false),
            row(8, 4, "leader", "all lanes on a done card", true),
            row(9, 5, "leader", "all-lanes is not the phrase", false),
            row(9, 6, "leader", "alllanes neither", false),
        ];
        assert_eq!(ids(&rows, &[1], &[], 0), vec![1, 2, 3]);
        assert!(announces("ALL LANES"));
        assert!(!announces("all  lanes"));
        assert!(!announces(""));
    }

    #[test]
    fn a_not_author_name_is_skipped_on_a_named_card_and_in_an_announcement() {
        let rows = [
            row(1, 1, "agent-1", "LANE-NOTE agent-1 progress", false),
            row(1, 2, "leader", "answer", false),
            row(2, 3, "agent-1", "all lanes: from agent-1", false),
            row(2, 4, "agent-2", "all lanes: from agent-2", false),
        ];
        assert_eq!(ids(&rows, &[1], &["agent-1"], 0), vec![2, 4]);
        assert_eq!(ids(&rows, &[1], &["agent-1", "agent-2"], 0), vec![2]);
        assert_eq!(ids(&rows, &[1], &[], 0), vec![1, 2, 3, 4]);
        // The name is compared whole and as typed.
        assert_eq!(ids(&rows, &[1], &["agent"], 0), vec![1, 2, 3, 4]);
        assert_eq!(ids(&rows, &[1], &["Agent-1"], 0), vec![1, 2, 3, 4]);
    }

    #[test]
    fn the_mark_is_a_strict_bound_and_rows_come_out_in_note_order() {
        let rows = [
            row(1, 12, "leader", "c", false),
            row(1, 10, "leader", "a", false),
            row(1, 11, "leader", "b", false),
        ];
        assert_eq!(ids(&rows, &[1], &[], 9), vec![10, 11, 12]);
        assert_eq!(ids(&rows, &[1], &[], 10), vec![11, 12]);
        assert_eq!(ids(&rows, &[1], &[], 11), vec![12]);
        assert_eq!(ids(&rows, &[1], &[], 12), Vec::<i64>::new());
    }

    #[test]
    fn a_duration_is_read_with_its_unit_and_its_limits() {
        assert_eq!(seconds("7"), Some(7));
        assert_eq!(seconds("7s"), Some(7));
        assert_eq!(seconds("7m"), Some(420));
        assert_eq!(seconds("7h"), Some(25_200));
        for bad in [
            "", "s", "m", "-1", "+1", "1.5s", "1 s", " 1", "5x", "1S", "1d", "١",
        ] {
            assert_eq!(seconds(bad), None, "{bad:?}");
        }
        assert_eq!(seconds(&format!("{}h", u64::MAX)), None, "overflow");

        // --timeout: 1 second to 12 hours, at each edge.
        for ok in ["1", "1s", "43200", "43200s", "720m", "12h"] {
            assert!(timeout_arg(ok).is_ok(), "{ok}");
        }
        for bad in ["0", "0s", "0h", "43201", "721m", "13h", "5x", ""] {
            assert!(timeout_arg(bad).is_err(), "{bad}");
        }
        assert_eq!(timeout_arg("12h"), Ok(TIMEOUT_MAX_SECS));
        // --every: 1 to 300 seconds.
        for ok in ["1", "300", "300s", "5m"] {
            assert!(every_arg(ok).is_ok(), "{ok}");
        }
        for bad in ["0", "301", "6m", "1h"] {
            assert!(every_arg(bad).is_err(), "{bad}");
        }
    }

    use std::cell::{Cell, RefCell};

    /// A clock moved by hand: `sleep` moves the time and is recorded, nothing really waits, so a
    /// test counts polls and sleeps and never measures a duration.
    struct FakeClock {
        base: Instant,
        moved: Cell<Duration>,
        slept: RefCell<Vec<Duration>>,
    }

    impl FakeClock {
        fn new() -> Self {
            FakeClock {
                base: Instant::now(),
                moved: Cell::new(Duration::ZERO),
                slept: RefCell::new(Vec::new()),
            }
        }
        fn advance(&self, duration: Duration) {
            self.moved.set(self.moved.get() + duration);
        }
        fn slept(&self) -> Vec<Duration> {
            self.slept.borrow().clone()
        }
    }

    impl Clock for FakeClock {
        fn now(&self) -> Instant {
            self.base + self.moved.get()
        }
        fn sleep(&self, duration: Duration) {
            self.advance(duration);
            self.slept.borrow_mut().push(duration);
        }
    }

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn the_wait_polls_until_something_is_found_or_the_deadline_passes() {
        // Found on the third poll: the wait ends there, after two sleeps of one interval.
        let clock = FakeClock::new();
        let mut polls = 0;
        let got = until(&clock, clock.now() + MS(30_000), MS(1), || {
            polls += 1;
            Ok(if polls == 3 { vec![polls] } else { vec![] })
        })
        .unwrap();
        assert_eq!((got, polls), (vec![3], 3));
        assert_eq!(clock.slept(), vec![MS(1), MS(1)]);
        // A deadline already passed: one poll, then the timeout, and no sleep.
        let clock = FakeClock::new();
        let mut polls = 0;
        let got: Vec<i32> = until(&clock, clock.now(), MS(300_000), || {
            polls += 1;
            Ok(vec![])
        })
        .unwrap();
        assert_eq!((got, polls), (vec![], 1));
        assert!(clock.slept().is_empty());
        // A refused poll ends the wait with its error.
        let clock = FakeClock::new();
        let err = until::<i32>(&clock, clock.now() + MS(30_000), MS(1), || {
            Err("ledger blocked: x".to_string())
        })
        .unwrap_err();
        assert_eq!(err, "ledger blocked: x");
    }

    #[test]
    fn the_sleep_between_polls_never_passes_the_deadline() {
        // An interval far longer than the time left: one poll now, one at the deadline, and one
        // sleep that stops at the deadline, never the whole interval of 30 s.
        let clock = FakeClock::new();
        let mut polls = 0;
        let got: Vec<i32> = until(&clock, clock.now() + MS(300), MS(30_000), || {
            polls += 1;
            Ok(vec![])
        })
        .unwrap();
        assert_eq!((got, polls), (vec![], 2));
        assert_eq!(clock.slept(), vec![MS(300)]);
        assert_eq!(clock.moved.get(), MS(300));
    }

    #[test]
    fn a_start_read_that_used_up_the_timeout_leaves_one_poll() {
        // The start read takes 3.5 s (a ledger another process holds) against a timeout of 2 s:
        // the clock was read before it, so the deadline is already past when it ends. One poll,
        // the timeout and no sleep. A deadline fixed after the start read would be 2 s further on
        // and give three polls and two sleeps.
        let clock = FakeClock::new();
        let mut polls = 0;
        let waited = run_wait(
            &clock,
            Duration::from_secs(2),
            Duration::from_secs(1),
            || {
                clock.advance(MS(3_500));
                Ok(())
            },
            |_| {
                polls += 1;
                Ok(Vec::<i32>::new())
            },
        )
        .unwrap();
        assert_eq!(polls, 1);
        assert!(waited.rows.is_empty());
        assert!(clock.slept().is_empty());
        assert_eq!(waited.waited, MS(3_500));
    }

    #[test]
    fn a_start_read_counts_in_the_timeout_and_the_last_poll_is_at_the_deadline() {
        // A start read of 0.5 s, a timeout of 2 s, a poll every 1 s: polls at 0.5 s, 1.5 s and at
        // the deadline (2 s), with sleeps of 1 s and 0.5 s, and the wait took exactly the timeout.
        let clock = FakeClock::new();
        let mut polls = 0;
        let waited = run_wait(
            &clock,
            Duration::from_secs(2),
            Duration::from_secs(1),
            || {
                clock.advance(MS(500));
                Ok("start")
            },
            |start| {
                assert_eq!(*start, "start");
                polls += 1;
                Ok(Vec::<i32>::new())
            },
        )
        .unwrap();
        assert_eq!(polls, 3);
        assert_eq!(clock.slept(), vec![MS(1_000), MS(500)]);
        assert_eq!(waited.waited, Duration::from_secs(2));
        // A refused start read ends the wait before any poll.
        let clock = FakeClock::new();
        let err = run_wait(
            &clock,
            Duration::from_secs(2),
            Duration::from_secs(1),
            || Err::<(), _>("ledger blocked: y".to_string()),
            |_| -> Result<Vec<i32>> { panic!("no poll after a refused start") },
        )
        .err()
        .unwrap();
        assert_eq!(err, "ledger blocked: y");
    }

    #[test]
    fn a_printed_line_is_cut_at_the_limit() {
        assert_eq!(
            shown(&"x".repeat(LINE_MAX_CHARS + 1)).chars().count(),
            LINE_MAX_CHARS
        );
        assert_eq!(shown("answer  "), "answer");
    }
}
