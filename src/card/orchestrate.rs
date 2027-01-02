//! What `moai card orchestrate plan` does (SPEC-20261124-orchestrate-plan): the coordination
//! window's round as one read-only plan. It reads the ledger, the lane registry and, when a file
//! is given, the host state in the shape of `claude agents --json`, and prints what a round would
//! do: the lanes and whether each is free, the dispatches, the clears, the audit requests, the
//! landing queue, apart from it the passed heads that are no longer their card's current head
//! (`superseded`, SPEC-20261126-orchestrate-superseded-heads) and what waits for the user. It
//! never sends, starts, audits or lands anything, and it starts no host program.
//!
//! Every part is a function of rows the ledger and the registry already hold, of one question to
//! git (is a handed-back head inside the integration tip), asked with read-only commands, and of
//! what the host session folder each lane's entry records says about the lane's session, for
//! which `ps` may run (SPEC-20261222-auditor-live-lanes). A lane whose session has no running
//! process is `gone`, only a lane the host lists is told to clear, and an assigned auditor that
//! cannot answer is listed under `attention`.
//! Only the round health items of `attention` (`health`, SPEC-20261213-leader-round-health) read
//! the clock, for ages; two plans of an unchanged state taken in the same second are byte for
//! byte equal. The round-health items also read the project profile file and the heavy-slot
//! state folder under the home (SPEC-20261216-leader-round-check-place), reading only.

use super::{auditor_candidates, health, inbox, input, landed, spec_link, work};
use crate::host_wake::HostSession as HostState;
use crate::lane_registry::{self, SessionEntry};
use crate::ledger::workflow::{self, VerdictEvent, AUDIT_ASSIGNED_KIND};
use crate::ledger::{self, LedgerError};
use crate::trailers::same_identity;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The largest host file read, in bytes.
const MAX_HOST_BYTES: u64 = 4 * 1024 * 1024;
/// How much of a note's text is read to find its head and base.
pub(super) const NOTE_READ_CHARS: usize = 2000;
/// Reservation statuses that hold a card.
pub(super) const HOLDING: [&str; 3] = ["held", "held_for_review", "expired_candidate"];
/// Why a `clear` has no channel on the native host.
const NO_CLEAR_CHANNEL: &str = "a message never runs /clear: it reaches the lane as plain text";
/// The rule an audit request carries about its runner.
const RUNNER_RULE: &str = "the runner session differs from every author session of the card";
/// Where a decision or a block waits for its answer.
const NOTE_ANSWERED_AT: &str =
    "a card note by the leader, or the user's selection in the session the user talks to";

/// A card as the plan reads it.
struct CardRow {
    id: i64,
    state: String,
    priority: String,
}

/// A reservation row, any status.
struct Reservation {
    id: i64,
    card_id: i64,
    generation: i64,
    holder: String,
    status: String,
    acquired_at: i64,
}

/// One session of the host file.
struct HostSession {
    id: Option<String>,
    session: Option<String>,
    name: Option<String>,
    state: Option<String>,
    status: Option<String>,
    waiting_for: Option<String>,
}

/// What the host file gave.
enum Host {
    NotRead,
    Read(Vec<HostSession>),
    Unread(String),
}

fn text_of(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// The host file in the shape of `claude agents --json`: a JSON array of objects. Nothing of the
/// path or of the file's text is carried into the reason.
fn read_host(path: Option<&Path>) -> Host {
    let Some(path) = path else {
        return Host::NotRead;
    };
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) => return Host::Unread(format!("the host file cannot be read ({:?})", e.kind())),
    };
    if !meta.is_file() {
        return Host::Unread("the host file is not a regular file".into());
    }
    if meta.len() > MAX_HOST_BYTES {
        return Host::Unread(format!(
            "the host file is larger than {MAX_HOST_BYTES} bytes"
        ));
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return Host::Unread(format!("the host file cannot be read ({:?})", e.kind())),
    };
    let value: Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => return Host::Unread(format!("the host file is not JSON ({e})")),
    };
    let Some(list) = value.as_array() else {
        return Host::Unread("the host file is not a JSON array".into());
    };
    Host::Read(
        list.iter()
            .filter(|item| item.is_object())
            .map(|item| HostSession {
                id: text_of(item, "id"),
                session: text_of(item, "sessionId"),
                name: text_of(item, "name"),
                state: text_of(item, "state"),
                status: text_of(item, "status"),
                waiting_for: text_of(item, "waitingFor"),
            })
            .collect(),
    )
}

/// The sort key of a lane name: `agent-2` before `agent-10`.
pub(super) fn lane_key(name: &str) -> (String, u64, String) {
    if let Some((prefix, number)) = name.rsplit_once('-') {
        if let Ok(n) = number.parse::<u64>() {
            return (prefix.to_string(), n, name.to_string());
        }
    }
    (name.to_string(), 0, name.to_string())
}

/// 40 lowercase hex characters following `key` in `text`.
pub(super) fn hex40_after(text: &str, key: &str) -> Option<String> {
    let at = text.find(key)? + key.len();
    let candidate: String = text[at..].chars().take(40).collect();
    (candidate.len() == 40
        && candidate
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
    .then_some(candidate)
}

pub(super) fn held_by(sessions: &[String], holder: &str) -> bool {
    sessions.iter().any(|s| same_identity(s, holder))
}

fn all_cards(conn: &Connection) -> Result<BTreeMap<i64, CardRow>> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare("SELECT card_id, state, priority FROM card")
        .map_err(db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(CardRow {
                id: r.get(0)?,
                state: r.get(1)?,
                priority: r.get(2)?,
            })
        })
        .map_err(db)?;
    let mut out = BTreeMap::new();
    for row in rows {
        let row = row.map_err(db)?;
        out.insert(row.id, row);
    }
    Ok(out)
}

fn all_reservations(conn: &Connection) -> Result<Vec<Reservation>> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare(
            "SELECT reservation_id, card_id, generation, holder, status, acquired_at \
             FROM reservation ORDER BY reservation_id",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Reservation {
                id: r.get(0)?,
                card_id: r.get(1)?,
                generation: r.get(2)?,
                holder: r.get(3)?,
                status: r.get(4)?,
                acquired_at: r.get(5)?,
            })
        })
        .map_err(db)?;
    rows.collect::<std::result::Result<Vec<_>, _>>().map_err(db)
}

/// What a note that hands a head back starts with. The same table as `MARKERS` of
/// `ready_receipt::marker_of_line`, which lives on the integration tip and not on the base this
/// slice was cut from; `READY` needs its space so that a longer word is no marker. The landing
/// side swaps this for a call of that function (SPEC-20261124-orchestrate-plan, D-10).
const HAND_BACK_MARKERS: [&str; 3] = ["LANE-READY-INTEGRATION", "REPAIRED", "READY "];

/// A note hands a head back when its first line, blanks before it skipped, starts with a marker.
pub(super) fn hands_back(body: &str) -> bool {
    let first = body.lines().next().unwrap_or("").trim_start();
    HAND_BACK_MARKERS.iter().any(|m| first.starts_with(m))
}

/// The newest hand-back note (`LANE-READY-INTEGRATION`, `REPAIRED` or `READY`) of each card that
/// is not done and names a head: that head and its base.
fn ready_heads(conn: &Connection) -> Result<BTreeMap<i64, (String, Option<String>)>> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    // The SQL only narrows the rows; `hands_back` decides.
    let mut stmt = conn
        .prepare(
            "SELECT n.card_id, substr(n.body, 1, ?1) FROM card_note n \
               JOIN card c ON c.card_id = n.card_id \
              WHERE n.origin = 'local' AND c.state <> 'done' \
                AND (n.body LIKE '%READY%' OR n.body LIKE '%REPAIRED%') \
              ORDER BY n.note_id",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([NOTE_READ_CHARS as i64], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(db)?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (card_id, body) = row.map_err(db)?;
        if !hands_back(&body) {
            continue;
        }
        // The newest note wins; a note with no head names nothing and hides no older one.
        if let Some(head) = hex40_after(&body, "head=") {
            out.insert(card_id, (head, hex40_after(&body, "base=")));
        }
    }
    Ok(out)
}

/// The verdict events of every card that has any, oldest first.
fn all_verdicts(conn: &Connection) -> Result<BTreeMap<i64, Vec<VerdictEvent>>> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT card_id FROM event \
              WHERE kind = ?1 AND card_id IS NOT NULL ORDER BY card_id",
        )
        .map_err(db)?;
    let ids = stmt
        .query_map([workflow::VERDICT_KIND], |r| r.get::<_, i64>(0))
        .map_err(db)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(db)?;
    let mut out = BTreeMap::new();
    for id in ids {
        out.insert(
            id,
            workflow::verdict_events(conn, id).map_err(|e| e.to_string())?,
        );
    }
    Ok(out)
}

/// When each verdict event was recorded (`event.at`), by event id.
fn verdict_times(conn: &Connection) -> Result<BTreeMap<i64, i64>> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare("SELECT event_id, at FROM event WHERE kind = ?1")
        .map_err(db)?;
    let rows = stmt
        .query_map([workflow::VERDICT_KIND], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(db)?;
    rows.collect::<std::result::Result<BTreeMap<i64, i64>, _>>()
        .map_err(db)
}

/// The newest verdict any of `sessions` recorded, on any card: its time, its event id and the
/// card.
fn newest_verdict(
    verdicts: &BTreeMap<i64, Vec<VerdictEvent>>,
    times: &BTreeMap<i64, i64>,
    sessions: &[String],
) -> Option<(i64, i64, i64)> {
    verdicts
        .iter()
        .flat_map(|(card_id, events)| events.iter().map(move |e| (*card_id, e)))
        .filter(|(_, e)| held_by(sessions, &e.reviewer))
        .filter_map(|(card_id, e)| Some((*times.get(&e.event_id)?, e.event_id, card_id)))
        .max()
}

/// The newest `card.audit_assigned` event of each card that names an auditor: its event id and
/// the auditor.
fn newest_assignments(conn: &Connection) -> Result<BTreeMap<i64, (i64, String)>> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare(
            "SELECT card_id, event_id, payload FROM event \
              WHERE kind = ?1 AND card_id IS NOT NULL ORDER BY event_id",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([AUDIT_ASSIGNED_KIND], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(db)?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (card_id, event_id, payload) = row.map_err(db)?;
        let payload: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
        match payload["auditor"].as_str() {
            Some(auditor) => out.insert(card_id, (event_id, auditor.to_string())),
            None => out.remove(&card_id),
        };
    }
    Ok(out)
}

/// A verdict a card note carries: its first line reads `AUDIT … head <40 hex> base <40 hex> —
/// verdict: <word>` (`gate::parse_verdict`).
struct NoteVerdict {
    note_id: i64,
    author: String,
    head: String,
    pass: bool,
}

/// The AUDIT notes of every card that is not done, oldest first. Only the first line of a note
/// is a verdict: a line quoted further down, a line that is not in the verdict shape and a
/// note that does not start with `AUDIT ` judge nothing.
fn audit_notes(conn: &Connection) -> Result<BTreeMap<i64, Vec<NoteVerdict>>> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare(
            "SELECT n.card_id, n.note_id, n.author, substr(n.body, 1, ?1) FROM card_note n \
               JOIN card c ON c.card_id = n.card_id \
              WHERE n.origin = 'local' AND c.state <> 'done' AND n.body LIKE 'AUDIT %' \
              ORDER BY n.note_id",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([NOTE_READ_CHARS as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(db)?;
    let mut out: BTreeMap<i64, Vec<NoteVerdict>> = BTreeMap::new();
    for row in rows {
        let (card_id, note_id, author, body) = row.map_err(db)?;
        let line = body.lines().next().unwrap_or("");
        if !line.starts_with("AUDIT ") {
            continue;
        }
        let Some((head, _base, word)) = crate::gate::parse_verdict(line) else {
            continue;
        };
        out.entry(card_id).or_default().push(NoteVerdict {
            note_id,
            author,
            head,
            // Conditions make a verdict FAIL: only the word PASS passes.
            pass: word == "PASS",
        });
    }
    Ok(out)
}

/// The cards the plan's work must not name (SPEC-20261216-landing-ledger-rules REQ-1): state
/// `hold` — folded or withdrawn, a legacy hold too — or a structured HOLD in force, the newest
/// `card.hold`/`card.unhold` event of the card being a `card.hold` (`workflow::current_hold` in
/// its per-card form; this is its one bulk read). A structured HOLD card stays visible as a
/// `blocked` action with reason `hold`: that word is `card next`'s own, and a HOLD nobody sees is
/// a decision nobody answers.
/// @cc:careful a legacy `hold` (C-752) card leaves the plan too while `card list` still counts it
/// open: the quiet plan for such a card is approved here (SPEC-20261216-landing-ledger-rules),
/// and `card list` is where the leader looks for it.
fn held_cards(conn: &Connection, cards: &BTreeMap<i64, CardRow>) -> Result<BTreeSet<i64>> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let mut stmt = conn
        .prepare(
            "SELECT e.card_id FROM event e \
              JOIN (SELECT card_id, MAX(event_id) AS event_id FROM event \
                     WHERE card_id IS NOT NULL AND kind IN ('card.hold', 'card.unhold') \
                     GROUP BY card_id) newest \
                ON newest.card_id = e.card_id AND newest.event_id = e.event_id \
              WHERE e.kind = 'card.hold'",
        )
        .map_err(db)?;
    let rows = stmt.query_map([], |r| r.get::<_, i64>(0)).map_err(db)?;
    let mut holds = BTreeSet::new();
    for row in rows {
        holds.insert(row.map_err(db)?);
    }
    Ok(cards
        .values()
        .filter(|c| c.state == "hold" || holds.contains(&c.id))
        .map(|c| c.id)
        .collect())
}

/// What judges a head (SPEC-20261124-orchestrate-plan, revision 3, "Judgement of a head").
struct Judgement {
    pass: bool,
    reviewer: String,
    /// `event` or `note`.
    source: &'static str,
    event: Option<i64>,
    note: Option<i64>,
    tier: Option<u8>,
}

/// The newest `card.verdict` event of `head` on the card; with none, the newest AUDIT note of the
/// card that names the head. An event always wins over a note.
fn judgement(
    verdicts: &BTreeMap<i64, Vec<VerdictEvent>>,
    notes: &BTreeMap<i64, Vec<NoteVerdict>>,
    card_id: i64,
    head: &str,
) -> Option<Judgement> {
    let event = verdicts
        .get(&card_id)
        .and_then(|events| events.iter().rev().find(|e| e.head == head));
    if let Some(e) = event {
        return Some(Judgement {
            pass: e.pass,
            reviewer: e.reviewer.clone(),
            source: "event",
            event: Some(e.event_id),
            note: None,
            tier: Some(e.tier),
        });
    }
    let note = notes
        .get(&card_id)
        .and_then(|list| list.iter().rev().find(|n| n.head == head))?;
    Some(Judgement {
        pass: note.pass,
        reviewer: note.author.clone(),
        source: "note",
        event: None,
        note: Some(note.note_id),
        tier: None,
    })
}

/// Whether a head is landed: inside the tip of the integration branch, read with the functions
/// `landed::find` is built from. The tip is read once and each head asked once; a branch git
/// cannot read leaves every head not landed and the reason in `unread`.
struct Landing<'a> {
    project: &'a Path,
    tip: Option<Option<String>>,
    asked: BTreeMap<String, bool>,
    unread: Option<String>,
}

impl<'a> Landing<'a> {
    fn new(project: &'a Path) -> Self {
        Landing {
            project,
            tip: None,
            asked: BTreeMap::new(),
            unread: None,
        }
    }

    fn tip(&mut self) -> Option<String> {
        if self.tip.is_none() {
            let read = landed::integration_branch(self.project)
                .and_then(|branch| landed::tip_of(self.project, &branch));
            self.tip = Some(match read {
                Ok(tip) => Some(tip),
                Err(reason) => {
                    self.unread = Some(reason);
                    None
                }
            });
        }
        self.tip.clone().flatten()
    }

    fn is_landed(&mut self, head: &str) -> bool {
        if let Some(known) = self.asked.get(head) {
            return *known;
        }
        let inside = match self.tip() {
            None => false,
            Some(tip) => match landed::contained(self.project, head, &tip) {
                Ok(c) => c == landed::Containment::Inside,
                Err(_) => {
                    self.unread.get_or_insert(
                        "git could not tell whether a head is inside the tip".into(),
                    );
                    false
                }
            },
        };
        self.asked.insert(head.to_string(), inside);
        inside
    }
}

/// The live leader entry, found by its mode and lease, whatever its name
/// (SPEC-20270101-leader-contract REQ-7).
fn live_leader(entries: &[SessionEntry], now: i64) -> Option<&SessionEntry> {
    entries
        .iter()
        .find(|e| e.mode.as_deref() == Some("leader") && e.lease_until > now)
}

/// Whether the entry is this session's own.
fn is_mine(entry: &SessionEntry) -> bool {
    matches!(
        (&lane_registry::running_session(), &entry.session),
        (Some(a), Some(b)) if same_identity(a, b)
    )
}

/// REQ-8: a registered leader whose window is no longer in the primary checkout on the
/// integration branch. Its own plan reads where it stands now; another session reads the folder
/// the entry was registered from. An entry that names no folder says nothing.
fn misplaced_leader(entries: &[SessionEntry], project: &Path, now: i64) -> Option<Value> {
    use crate::leader_round::registration::{check_leader_place, check_place};
    let entry = live_leader(entries, now)?;
    let why = if is_mine(entry) {
        check_leader_place(project).err()?
    } else {
        check_place(Path::new(entry.worktree.as_deref()?)).err()?
    };
    Some(json!({
        "kind": "leader_place", "card": null, "reason": why,
        "evidence": {"leader": entry.name, "worktree": entry.worktree},
        "answer": null, "answered_at": "the leader", "key": "attention:leader_place",
    }))
}

/// The window part: who holds the leader entry of the registry, read without writing.
fn window(entries: &std::result::Result<Vec<SessionEntry>, String>, now: i64) -> Value {
    let Ok(entries) = entries else {
        return json!({"status": "unread", "reason": "the session registry cannot be read"});
    };
    let Some(entry) = live_leader(entries, now) else {
        return json!({"status": "none"});
    };
    let mut out = json!({
        "status": if is_mine(entry) { "registered" } else { "other" },
        "lease_until": crate::forge::policy::format_utc(entry.lease_until),
    });
    if let Some(s) = &entry.session {
        out["session"] = json!(s);
    }
    out
}

/// One lane as the plan reads it.
struct Lane {
    name: String,
    session: Option<String>,
    /// The current and the previous sessions: what `busy`, `last_card`, a held card and the
    /// host file are read by.
    sessions: Vec<String>,
    /// Every session the lane name has had: `sessions` and `lane_sessions`.
    had: Vec<String>,
    /// What the host says about the current session.
    host: HostState,
}

/// What the host says about the current session of an entry, read from the folder the entry
/// records and never from the caller's own, as the auditor candidate rule reads it: an entry
/// without a session id or an absolute folder is `unknown` (SPEC-20261222-auditor-live-lanes
/// REQ-3, REQ-18).
fn host_state(entry: &SessionEntry) -> HostState {
    match (
        entry.session.as_deref(),
        entry.config_dir.as_deref().map(Path::new),
    ) {
        (Some(session), Some(folder)) if folder.is_absolute() => {
            crate::host_wake::host_session_state(folder, session)
        }
        _ => HostState::Unknown,
    }
}

/// The card a `clear` of the lane would name, with the mark of its key: the newest work of the
/// lane's current session, a reservation it holds or held or a verdict it recorded, so a lane has
/// at most one (REQ-15). `None` when that work is not finished. A verdict finishes with its card
/// `done` and no session of the lane holding a card (REQ-16).
fn finished_work(
    lane: &Lane,
    cards: &BTreeMap<i64, CardRow>,
    reservations: &[Reservation],
    verdicts: &BTreeMap<i64, Vec<VerdictEvent>>,
    times: &BTreeMap<i64, i64>,
) -> Option<(i64, String)> {
    let current = std::slice::from_ref(lane.session.as_ref()?);
    let done = |card_id: i64| cards.get(&card_id).is_some_and(|c| c.state == "done");
    let reserved = reservations
        .iter()
        .filter(|r| held_by(current, &r.holder))
        .max_by_key(|r| (r.acquired_at, r.id));
    match (reserved, newest_verdict(verdicts, times, current)) {
        // A reservation taken in the second of a verdict counts as the newer work.
        (r, Some((at, event_id, card_id))) if r.is_none_or(|r| at > r.acquired_at) => {
            let holds = reservations
                .iter()
                .any(|r| HOLDING.contains(&r.status.as_str()) && held_by(&lane.had, &r.holder));
            (done(card_id) && !holds).then(|| (card_id, format!("v{event_id}")))
        }
        (Some(r), _) => (done(r.card_id) || r.status == "released")
            .then(|| (r.card_id, format!("g{}", r.generation))),
        _ => None,
    }
}

/// Whether a card that is neither done nor on hold waits for a review of a session of the lane:
/// its newest assignment names one and no `PASS` of that session follows it (REQ-17). A `FAIL`
/// leaves the review open: the repaired head comes back to the same auditor.
fn owes_review(
    lane: &Lane,
    cards: &BTreeMap<i64, CardRow>,
    held: &BTreeSet<i64>,
    assignments: &BTreeMap<i64, (i64, String)>,
    verdicts: &BTreeMap<i64, Vec<VerdictEvent>>,
) -> bool {
    assignments.iter().any(|(card_id, (assigned_at, auditor))| {
        held_by(&lane.had, auditor)
            && !held.contains(card_id)
            && cards.get(card_id).is_some_and(|c| c.state != "done")
            && !verdicts
                .get(card_id)
                .into_iter()
                .flatten()
                .any(|e| e.pass && e.event_id > *assigned_at && same_identity(&e.reviewer, auditor))
    })
}

/// The lane of an assigned auditor that cannot answer (REQ-9): the current session of an agent
/// lane the host reports `absent`, or a past session of one. A session that is some lane's
/// current one is judged as that alone.
fn gone_auditor_lane<'a>(entries: &'a [SessionEntry], auditor: &str) -> Option<&'a str> {
    let mut agents = entries
        .iter()
        .filter(|e| e.mode.as_deref() == Some("agent"));
    let current = agents.clone().find(|e| {
        e.session
            .as_deref()
            .is_some_and(|s| same_identity(s, auditor))
    });
    if let Some(entry) = current {
        return (host_state(entry) == HostState::Absent).then_some(entry.name.as_str());
    }
    agents
        .find(|e| {
            e.previous_sessions
                .iter()
                .chain(&e.lane_sessions)
                .any(|s| same_identity(s, auditor))
        })
        .map(|e| e.name.as_str())
}

/// `card orchestrate plan [--agents-json FILE]`. Reads only; a project without a ledger has an
/// empty plan (exit 0) and nothing is created.
pub fn plan(project: &Path, home: &Path, agents_json: Option<&Path>) -> Result<Value> {
    let id = ledger::command::project_id_of(project)?;
    let ledger = match ledger::open_read_only(home, &id) {
        Ok(l) => l,
        Err(LedgerError::Absent) => {
            return Ok(json!({
                "action": "orchestrate", "project_id": id, "ledger": "absent", "writes": false,
                "window": {"status": "none"}, "lanes": [], "actions": [], "land_queue": [],
                "superseded": [], "attention": [], "host": {"status": "not_read"},
            }));
        }
        Err(e) => return Err(e.to_string()),
    };
    let conn = ledger.conn();
    let now: i64 = conn
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(|e| LedgerError::from(e).to_string())?;
    let cards = all_cards(conn)?;
    let reservations = all_reservations(conn)?;
    let heads = ready_heads(conn)?;
    let verdicts = all_verdicts(conn)?;
    let times = verdict_times(conn)?;
    let assignments = newest_assignments(conn)?;
    let notes = audit_notes(conn)?;
    let held = held_cards(conn, &cards)?;
    let mut landing = Landing::new(project);
    let entries = lane_registry::session_entries(project);
    let host = read_host(agents_json);

    let mut attention: Vec<Value> = Vec::new();
    let mut actions: Vec<Value> = Vec::new();

    // ---- lanes ----------------------------------------------------------------------------
    let mut lanes: Vec<Lane> = Vec::new();
    match &entries {
        Ok(list) => {
            for e in list {
                if e.mode.as_deref() == Some("agent") && e.lease_until > now {
                    let mut sessions: Vec<String> = e.session.iter().cloned().collect();
                    sessions.extend(e.previous_sessions.iter().cloned());
                    let had = sessions.iter().chain(&e.lane_sessions).cloned().collect();
                    lanes.push(Lane {
                        name: e.name.clone(),
                        session: e.session.clone(),
                        sessions,
                        had,
                        host: host_state(e),
                    });
                }
            }
        }
        Err(_) => attention.push(json!({
            "kind": "registry", "status": "unread",
            "reason": "the session registry cannot be read", "answer": null,
            "answered_at": "the person who owns the registry folder",
            "key": "attention:registry:unread",
        })),
    }
    lanes.sort_by_key(|l| lane_key(&l.name));

    if let Ok(list) = &entries {
        attention.extend(misplaced_leader(list, project, now));
    }

    let mut lane_json: Vec<Value> = Vec::new();
    let mut free: Vec<&Lane> = Vec::new();
    let mut clears: Vec<Value> = Vec::new();
    for lane in &lanes {
        let mut v = json!({"name": lane.name, "session": lane.session});
        v["last_audit"] = json!(newest_verdict(&verdicts, &times, &lane.had)
            .map(|(_, _, card_id)| input::card_name(card_id)));
        if lane.session.is_none() {
            v["state"] = json!("unknown");
            v["reason"] = json!("the registry entry carries no host session id");
        } else {
            let mine: Vec<&Reservation> = reservations
                .iter()
                .filter(|r| held_by(&lane.sessions, &r.holder))
                .collect();
            let holding: BTreeSet<i64> = mine
                .iter()
                .filter(|r| HOLDING.contains(&r.status.as_str()))
                .map(|r| r.card_id)
                .collect();
            let last = mine.iter().max_by_key(|r| r.id);
            v["last_card"] = json!(last.map(|r| input::card_name(r.card_id)));
            if !holding.is_empty() {
                v["cards"] = json!(holding
                    .iter()
                    .map(|c| input::card_name(*c))
                    .collect::<Vec<_>>());
            }
            // REQ-8: a lane whose session has no running process takes no dispatch and no clear.
            if lane.host == HostState::Absent {
                v["state"] = json!("gone");
            } else if !holding.is_empty() {
                v["state"] = json!("busy");
            } else {
                v["state"] = json!("free");
                free.push(lane);
                let finished = finished_work(lane, &cards, &reservations, &verdicts, &times)
                    .filter(|_| !owes_review(lane, &cards, &held, &assignments, &verdicts));
                if let Some((card_id, mark)) = finished {
                    // REQ-18, REQ-19: a lane that may be at work is never told to clear.
                    if lane.host == HostState::Listed {
                        let card = input::card_name(card_id);
                        clears.push(json!({
                            "kind": "clear", "lane": lane.name, "card": card,
                            "channel": "none", "reason": NO_CLEAR_CHANNEL,
                            "key": format!("clear:{}:{}.{}", lane.name, card, mark),
                        }));
                    } else {
                        v["clear_withheld"] = json!("host_unknown");
                    }
                }
            }
        }
        if let Host::Read(sessions) = &host {
            let found = sessions.iter().find(|s| {
                s.session
                    .as_deref()
                    .is_some_and(|sid| held_by(&lane.sessions, sid))
                    || s.name.as_deref() == Some(lane.name.as_str())
            });
            if let Some(s) = found {
                v["host"] = json!({
                    "state": s.state, "status": s.status, "waitingFor": s.waiting_for,
                });
            }
        }
        lane_json.push(v);
    }
    actions.extend(clears);

    // ---- dispatches and blocked cards -------------------------------------------------------
    let next = work::next(project, home, None)?;
    let mut candidates: Vec<i64> = Vec::new();
    let mut blocked: BTreeMap<i64, String> = BTreeMap::new();
    for c in next["ready"].as_array().into_iter().flatten() {
        let Some(card_id) = c["card_id"].as_i64() else {
            continue;
        };
        let kind = c["kind"].as_str().unwrap_or("task");
        if spec_link::changes_repository(kind) && c["spec"]["approved"] != json!(true) {
            blocked.insert(card_id, "spec_not_approved".into());
        } else {
            candidates.push(card_id);
        }
    }
    for s in next["skipped"].as_array().into_iter().flatten() {
        let (Some(card_id), Some(reason)) = (s["card_id"].as_i64(), s["reason"].as_str()) else {
            continue;
        };
        // A card a registered lane holds is that lane's work, not a block; `already_landed`
        // is for `card finish`.
        let lane_holds = reason == "held"
            && s["holder"]
                .as_str()
                .is_some_and(|h| lanes.iter().any(|l| held_by(&l.sessions, h)));
        if reason != "already_landed" && !lane_holds {
            blocked.insert(card_id, reason.to_string());
        }
    }
    // A card whose newest hand-back head is landed, waits for an audit (no judgement) or waits
    // for its landing (newest judgement `pass`) is not work for a new lane; a `fail` sends it
    // back to repair. A lane that hands a card back gives its reservation back, so such a card
    // is `ready` or `active`, whatever `card next` ranks.
    let mut audits: Vec<Value> = Vec::new();
    let mut waiting: BTreeSet<i64> = BTreeSet::new();
    for (card_id, (head, base)) in &heads {
        // A held card's stale hand-back note asks for nothing (REQ-1): no audit, no
        // `audit_unassigned`.
        if held.contains(card_id) {
            continue;
        }
        if landing.is_landed(head) {
            waiting.insert(*card_id);
            continue;
        }
        match judgement(&verdicts, &notes, *card_id, head) {
            Some(verdict) => {
                if verdict.pass {
                    waiting.insert(*card_id);
                }
            }
            None => {
                waiting.insert(*card_id);
                let authors: BTreeSet<&str> = reservations
                    .iter()
                    .filter(|r| r.card_id == *card_id)
                    .map(|r| r.holder.as_str())
                    .collect();
                let name = input::card_name(*card_id);
                let mut audit = json!({
                    "kind": "audit", "card": name, "head": head, "base": base,
                    "author_sessions": authors, "runner_rule": RUNNER_RULE,
                    "key": format!("audit:{name}:{head}"),
                });
                // The auditor the card has, or the lanes the candidate rule names, in its order
                // (SPEC-20261209-auditor-auto-assign REQ-8). A card with neither waits for the
                // leader: it is listed under `attention`.
                if let Some(auditor) = auditor_candidates::assigned_auditor(conn, *card_id)? {
                    audit["assigned"] = json!(auditor);
                } else {
                    let ev = auditor_candidates::evaluate(project, conn, *card_id, now, &entries)?;
                    audit["candidates"] =
                        json!(ev.candidates.iter().map(|c| &c.lane).collect::<Vec<_>>());
                    if ev.candidates.is_empty() {
                        attention.push(json!({
                            "kind": "audit_unassigned", "card": name, "head": head, "base": base,
                            "reason": ev.unassigned_reason(),
                            "excluded": ev.excluded.iter()
                                .map(|e| json!({"lane": e.lane, "reason": e.reason}))
                                .collect::<Vec<_>>(),
                            "answer": null,
                            "answered_at": format!(
                                "the leader: moai card assign {name} --auditor <session> --by leader"
                            ),
                            "key": format!("attention:audit_unassigned:{name}:{head}"),
                        }));
                    }
                }
                audits.push(audit);
            }
        }
    }
    candidates.retain(|card_id| !waiting.contains(card_id));
    for (lane, card_id) in free.iter().zip(candidates.iter()) {
        let card = input::card_name(*card_id);
        actions.push(json!({
            "kind": "dispatch", "lane": lane.name,
            "key": format!("dispatch:{}:{}", lane.name, card), "card": card,
        }));
    }
    actions.extend(audits);

    // ---- assigned auditors that cannot answer (REQ-9) ---------------------------------------
    if let Ok(list) = &entries {
        for (card_id, (_, auditor)) in &assignments {
            let in_review = cards.get(card_id).is_some_and(|c| c.state == "review");
            if !in_review || held.contains(card_id) {
                continue;
            }
            let Some(lane) = gone_auditor_lane(list, auditor) else {
                continue;
            };
            let name = input::card_name(*card_id);
            let ev = auditor_candidates::evaluate(project, conn, *card_id, now, &entries)?;
            let to = ev
                .candidates
                .first()
                .map_or("<session>", |c| c.lane.as_str());
            attention.push(json!({
                "kind": "auditor_gone", "card": name, "lane": lane, "auditor": auditor,
                "reason": "the assigned auditor is a past or ended session of the lane",
                "answer": null,
                "answered_at": format!(
                    "the leader: moai card assign {name} --auditor {to} --by leader"
                ),
                "key": format!("attention:auditor_gone:{name}:{auditor}"),
            }));
        }
    }

    // ---- blocked cards ----------------------------------------------------------------------
    for (card_id, reason) in &blocked {
        let name = input::card_name(*card_id);
        actions.push(json!({
            "kind": "blocked", "card": name, "reason": reason,
            "key": format!("blocked:{name}:{reason}"),
        }));
    }

    // ---- landing queue and superseded heads --------------------------------------------------
    let mut queue: Vec<(String, i64, i64, Value)> = Vec::new();
    let judged_cards: BTreeSet<i64> = verdicts.keys().chain(notes.keys()).copied().collect();
    for card_id in &judged_cards {
        let Some(card) = cards.get(card_id).filter(|c| c.state != "done") else {
            continue;
        };
        // A held card waits in no landing queue and no superseded list (REQ-1); the check sits
        // here, above the `land`/`superseded` partition.
        if held.contains(card_id) {
            continue;
        }
        let authors: Vec<String> = reservations
            .iter()
            .filter(|r| r.card_id == *card_id)
            .map(|r| r.holder.clone())
            .collect();
        let judged_heads: BTreeSet<&str> = verdicts
            .get(card_id)
            .into_iter()
            .flatten()
            .map(|e| e.head.as_str())
            .chain(
                notes
                    .get(card_id)
                    .into_iter()
                    .flatten()
                    .map(|n| n.head.as_str()),
            )
            .collect();
        let newest_head = verdicts
            .get(card_id)
            .and_then(|events| events.last())
            .map(|e| e.head.as_str())
            .or_else(|| {
                notes
                    .get(card_id)
                    .and_then(|list| list.last())
                    .map(|n| n.head.as_str())
            });
        let ready_head = heads.get(card_id).map(|(h, _)| h.as_str());
        for head in judged_heads {
            let Some(j) = judgement(&verdicts, &notes, *card_id, head) else {
                continue;
            };
            if !j.pass || held_by(&authors, &j.reviewer) || landing.is_landed(head) {
                continue;
            }
            let name = input::card_name(*card_id);
            let current = ready_head.map_or(newest_head == Some(head), |h| h == head);
            let mut entry = json!({
                "card": name, "head": head, "reviewer": j.reviewer, "source": j.source,
                "tier": j.tier, "event": j.event, "note": j.note, "current": current,
            });
            // Only the current head of a card carries a line that lands it.
            if current {
                entry["command"] =
                    json!(format!("moai card land {name} --head {head} --by leader"));
            }
            let list = if current { "land" } else { "superseded" };
            entry["key"] = json!(format!("{list}:{name}:{head}"));
            queue.push((
                card.priority.clone(),
                *card_id,
                j.event.or(j.note).unwrap_or_default(),
                entry,
            ));
        }
    }
    queue.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
    let (land_queue, superseded): (Vec<Value>, Vec<Value>) = queue
        .into_iter()
        .map(|q| q.3)
        .partition(|entry| entry["current"] == json!(true));
    // ---- round health ----------------------------------------------------------------------
    // The tip is asked only when a head waits in the queue: a project with no integration
    // branch gets no new `integration` item from the health signals.
    let tip = if land_queue.is_empty() {
        None
    } else {
        landing.tip()
    };
    attention.extend(health::signals(&health::Input {
        conn,
        project,
        home,
        now,
        tip: tip.as_deref(),
        land_queue: &land_queue,
    })?);
    if let Some(reason) = &landing.unread {
        attention.push(json!({
            "kind": "integration", "status": "unread", "reason": reason, "answer": null,
            "answered_at": "the person who owns the repository",
            "key": "attention:integration:unread",
        }));
    }

    // ---- what waits for the user ------------------------------------------------------------
    let waiting = inbox::inbox(project, home, None)?;
    for item in waiting["items"].as_array().into_iter().flatten() {
        let family = item["family"].as_str().unwrap_or_default();
        if family != "blocked" && family != "decision_question" {
            continue;
        }
        // A held card's blocked note waits for nobody (REQ-1): the card is folded, given up or
        // on HOLD.
        if item["card_id"]
            .as_i64()
            .is_some_and(|id| held.contains(&id))
        {
            continue;
        }
        let (card, note) = (
            item["card"].as_str().unwrap_or_default(),
            item["note_id"].as_i64().unwrap_or_default(),
        );
        attention.push(json!({
            "kind": "note", "card": card, "note_id": note, "family": family,
            "line": item["line"], "answer": null, "answered_at": NOTE_ANSWERED_AT,
            "key": format!("attention:{card}:{note}"),
        }));
    }
    let host_json = match &host {
        Host::NotRead => json!({"status": "not_read"}),
        Host::Unread(reason) => {
            attention.push(json!({
                "kind": "host", "status": "unread", "reason": reason, "answer": null,
                "answered_at": "the person who owns the host file", "key": "attention:host:unread",
            }));
            json!({"status": "unread", "reason": reason})
        }
        Host::Read(sessions) => {
            for s in sessions {
                let Some(waiting_for) = &s.waiting_for else {
                    continue;
                };
                let handle =
                    s.id.as_deref()
                        .or(s.session.as_deref())
                        .unwrap_or("unknown");
                attention.push(json!({
                    "kind": "session", "session": s.session, "name": s.name, "id": s.id,
                    "waitingFor": waiting_for, "answer": null,
                    "answered_at": format!("claude attach {handle}"),
                    "key": format!("attention:{handle}:{}", waiting_for.replace(' ', "_")),
                }));
            }
            json!({"status": "read", "sessions": sessions.len()})
        }
    };

    Ok(json!({
        "action": "orchestrate", "project_id": id, "ledger": "ready", "writes": false,
        "window": window(&entries, now), "lanes": lane_json, "actions": actions,
        "land_queue": land_queue, "superseded": superseded, "attention": attention,
        "host": host_json,
    }))
}
