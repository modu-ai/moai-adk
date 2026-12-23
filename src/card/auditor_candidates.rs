//! The candidate rule for a card's auditor (SPEC-20261209-auditor-auto-assign). One function,
//! [`evaluate`], says which registered agent lane may audit a card and why another may not; three
//! callers read it: `card auditor-candidates` ([`candidates`], read only), `card assign` (the
//! `commit_author` check of `roles::assign`, through [`ready_range`] and [`commit_authors`]) and
//! the automatic assignment `card review` makes after a READY ([`auto_assign`]). The plan of
//! `card orchestrate plan` calls [`evaluate`] for each audit request.
//!
//! The rule reads ledger rows, the lane registry, one read-only `git log` of the READY range and
//! the host session folder each lane's entry records, which tells whether the lane's session has a
//! running process (SPEC-20261222-auditor-live-lanes). The host's idle or busy display is never
//! read: a lane is free when the ledger says it holds no card, the same definition
//! `card orchestrate plan` uses for `free`.

use super::command::open_for_write;
use super::input;
use super::orchestrate::{hands_back, held_by, hex40_after, lane_key, HOLDING, NOTE_READ_CHARS};
use super::roles;
use crate::host_wake::HostSession;
use crate::lane_registry::{self, SessionEntry};
use crate::ledger::workflow::{self, AUDIT_ASSIGNED_KIND, VERDICT_KIND};
use crate::ledger::{self, LedgerError};
use crate::trailers::same_identity;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The event actor and `by` of an assignment the ledger makes by itself.
const AUTO_BY: &str = "auto";
/// The `Moai-Session` trailer key of a commit.
const TRAILER_KEY: &str = "Moai-Session";

fn db(e: rusqlite::Error) -> String {
    LedgerError::from(e).to_string()
}

/// The READY range of a card: the head its newest hand-back note names, and its base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    pub head: String,
    pub base: Option<String>,
}

/// A lane that may audit the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub lane: String,
    pub session: String,
    /// Cards in `review` assigned to the lane (any of its sessions) that have no verdict yet.
    pub open_assigned: usize,
}

/// A lane the rule excluded, with the first reason that applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excluded {
    pub lane: String,
    pub session: Option<String>,
    pub reason: &'static str,
}

/// What the rule says about one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evaluation {
    pub card_id: i64,
    pub range: Option<Range>,
    /// `no_ready_range` when the card has no READY range.
    pub range_note: Option<&'static str>,
    /// Why the commit authors of the range could not be read.
    pub range_error: Option<String>,
    pub candidates: Vec<Candidate>,
    pub excluded: Vec<Excluded>,
    /// The auditor of the card's newest `card.audit_assigned` event.
    pub assigned: Option<String>,
    /// Why the registry could not be read; no lane is judged then.
    pub registry_error: Option<String>,
}

impl Evaluation {
    /// Why a card with no candidate has none: the registry, the range or the lanes.
    pub fn unassigned_reason(&self) -> &'static str {
        if self.registry_error.is_some() {
            "registry_unread"
        } else if self.range_error.is_some() {
            "range_unreadable"
        } else if self.range.is_none() {
            "no_ready_range"
        } else {
            "no_candidate"
        }
    }
}

/// Whether `body` is a `REJOIN` note of `card rejoin`: its first line, blanks before it skipped,
/// starts with the marker and a space. The note names the join as its `head=` and the tip as its
/// `base=`, so the READY range reads it like a hand-back note (SPEC-20261219-land-queue-auto-rejoin).
pub(super) fn is_rejoin_note(body: &str) -> bool {
    body.lines()
        .next()
        .unwrap_or("")
        .trim_start()
        .starts_with("REJOIN ")
}

/// The newest hand-back note (`LANE-READY-INTEGRATION`, `REPAIRED`, `READY` or the `REJOIN` of a
/// join) of the card that names a head: that head and its base. The same notes, read the same
/// way, as the plan's `ready_heads`, with the `REJOIN` note added.
///
/// A `REJOIN` note counts only when the session its `card.note` event names is a session of a
/// registered leader entry or one of its earlier ones (SPEC-20261219-rejoin-note-binding REQ-5):
/// the `author` of a note is a name anyone can sign with. A note by another session, by none, or
/// read while the registry cannot be read, is skipped, and it hides no older note.
pub(super) fn ready_range(
    project: &Path,
    conn: &Connection,
    card_id: i64,
) -> Result<Option<Range>> {
    let leaders = crate::card::land::batch::leader_session_ids(project, None).unwrap_or_default();
    let mut stmt = conn
        .prepare(
            "SELECT substr(n.body, 1, ?2), json_extract(e.payload, '$.session') \
               FROM card_note n \
               LEFT JOIN event e ON e.card_id = n.card_id AND e.kind = 'card.note' \
                                AND json_extract(e.payload, '$.note_id') = n.note_id \
              WHERE n.card_id = ?1 AND n.origin = 'local' \
                AND (n.body LIKE '%READY%' OR n.body LIKE '%REPAIRED%' \
                     OR n.body LIKE 'REJOIN %') \
              ORDER BY n.note_id",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map(rusqlite::params![card_id, NOTE_READ_CHARS as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })
        .map_err(db)?;
    let mut out = None;
    for row in rows {
        let (body, session) = row.map_err(db)?;
        if !hands_back(&body) && !is_rejoin_note(&body) {
            continue;
        }
        if is_rejoin_note(&body) && !session.is_some_and(|s| leaders.contains(&s)) {
            continue;
        }
        // The newest note wins; a note with no head names nothing and hides no older one.
        if let Some(head) = hex40_after(&body, "head=") {
            // Both base forms the hand-back notes carry: the hand-written `base=<40hex>` and
            // the `base: <40hex>` line `card submit` writes (C-942) — either one names the
            // range, so the candidates answer from the same note the receipt judges.
            out = Some(Range {
                head,
                base: hex40_after(&body, "base=").or_else(|| hex40_after(&body, "base: ")),
            });
        }
    }
    Ok(out)
}

/// The sessions named by a `Moai-Session` trailer of a non-merge commit of `base..head`, once
/// each. A range with no base, a git that fails or a base that is no commit is an error that says
/// why; nothing is ever guessed.
pub(super) fn commit_authors(project: &Path, range: &Range) -> Result<Vec<String>> {
    let Some(base) = range.base.as_deref() else {
        return Err("the READY note names no base".to_string());
    };
    let out = crate::audit_delta::command(project)
        .arg("log")
        .arg("--no-merges")
        .arg(format!(
            "--format=%(trailers:key={TRAILER_KEY},valueonly,unfold,separator=%x03)"
        ))
        .arg(format!("{base}..{}", range.head))
        .arg("--")
        .output()
        .map_err(|e| format!("git cannot run ({:?})", e.kind()))?;
    if !out.status.success() {
        return Err(format!(
            "git log of {base}..{} failed: {}",
            range.head,
            crate::identity::failure_summary(&out.stderr)
        ));
    }
    let mut authors: Vec<String> = Vec::new();
    for value in String::from_utf8_lossy(&out.stdout).split(['\u{3}', '\n']) {
        let value = value.trim();
        if !value.is_empty() && !authors.iter().any(|a| a == value) {
            authors.push(value.to_string());
        }
    }
    Ok(authors)
}

/// The auditor of the card's newest `card.audit_assigned` event, if any.
pub(super) fn assigned_auditor(conn: &Connection, card_id: i64) -> Result<Option<String>> {
    roles::auditor_of(conn, card_id)
}

/// The auditors of the cards in `review` other than `except` whose newest assignment has no
/// verdict yet: one entry per such card.
fn open_assignments(conn: &Connection, except: i64) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare(
            "SELECT e.payload FROM event e \
              WHERE e.kind = ?1 \
                AND e.card_id IN (SELECT card_id FROM card WHERE state = 'review' AND card_id <> ?2) \
                AND e.event_id = (SELECT max(event_id) FROM event \
                                   WHERE card_id = e.card_id AND kind = ?1) \
                AND NOT EXISTS (SELECT 1 FROM event v WHERE v.card_id = e.card_id AND v.kind = ?3)",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map(
            rusqlite::params![AUDIT_ASSIGNED_KIND, except, VERDICT_KIND],
            |r| r.get::<_, String>(0),
        )
        .map_err(db)?;
    let mut out = Vec::new();
    for row in rows {
        let payload: Value = serde_json::from_str(&row.map_err(db)?).unwrap_or(Value::Null);
        if let Some(auditor) = payload["auditor"].as_str() {
            out.push(auditor.to_string());
        }
    }
    Ok(out)
}

/// Every session the card was ever offered to: each `card.offer` event's `to`, a cancelled one
/// included. An offer moves no reservation row, so the reservation rows never name these sessions;
/// the rule counts them as authors all the same (SPEC-20261209-auditor-auto-assign REQ-2, AC-2).
pub(super) fn offered_to(conn: &Connection, card_id: i64) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT json_extract(payload, '$.to') FROM event \
              WHERE card_id = ?1 AND kind = 'card.offer' \
                AND json_type(payload, '$.to') = 'text'",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([card_id], |r| r.get::<_, String>(0))
        .map_err(db)?;
    rows.collect::<std::result::Result<Vec<_>, _>>().map_err(db)
}

/// The sessions that count as authors of the card: every reservation holder of every generation
/// and status, and every session the card was offered to.
fn author_sessions(conn: &Connection, card_id: i64) -> Result<Vec<String>> {
    let mut out = workflow::reservation_holders(conn, card_id).map_err(|e| e.to_string())?;
    out.extend(offered_to(conn, card_id)?);
    Ok(out)
}

/// The holders of reservations that hold a card other than `except` now.
fn holders_elsewhere(conn: &Connection, except: i64) -> Result<Vec<String>> {
    let statuses = HOLDING
        .iter()
        .map(|s| format!("'{s}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut stmt = conn
        .prepare(&format!(
            "SELECT holder FROM reservation WHERE card_id <> ?1 AND status IN ({statuses})"
        ))
        .map_err(db)?;
    let rows = stmt
        .query_map([except], |r| r.get::<_, String>(0))
        .map_err(db)?;
    rows.collect::<std::result::Result<Vec<_>, _>>().map_err(db)
}

/// THE candidate rule. `entries` is what `lane_registry::session_entries` answered and `now` the
/// ledger clock (`SELECT unixepoch()`). Each registered agent lane is a candidate or is excluded
/// by its first matching reason, in this order: `lease_ended`, `no_session_id`, `host_absent`
/// (the host lists no running process of its session), `author` (any session the lane name has had
/// holds or ever held a reservation of the card, in any generation and status), `commit_author`
/// (any of them wrote a commit of the READY range), `history_unread` (the record of its past
/// sessions cannot be read), `no_ready_range` or `range_unreadable` (the range is missing, or its
/// commit authors could not be read), `busy` (the lane holds another card). Candidates whose
/// session the host lists come first, then fewest open assignments, then lane name order; the
/// excluded list is in lane name order.
pub fn evaluate(
    project: &Path,
    conn: &Connection,
    card_id: i64,
    now: i64,
    entries: &std::result::Result<Vec<SessionEntry>, String>,
) -> Result<Evaluation> {
    evaluate_with(project, conn, card_id, now, entries, None, &[])
}

/// What the host says about the session of an entry, read from the folder the entry records and
/// never from the caller's own: an entry without a session id or a folder is `unknown`, and so is
/// a folder that cannot be listed (SPEC-20261222-auditor-live-lanes REQ-3, REQ-10).
// @cc:careful a relative folder would be read from the caller's folder, which lists other
// sessions and would answer `absent`, so only an absolute one is read.
fn host_state(entry: &SessionEntry) -> HostSession {
    match (
        entry.session.as_deref(),
        entry.config_dir.as_deref().map(Path::new),
    ) {
        (Some(session), Some(folder)) if folder.is_absolute() => {
            crate::host_wake::host_session_state(folder, session)
        }
        _ => HostSession::Unknown,
    }
}

/// [`evaluate`] with the range given instead of read from the card's notes, and with sessions
/// that count as authors beside the card's own holders: the rule of a join's reviewer
/// (SPEC-20261219-land-queue-auto-rejoin), whose range is `tip..join` and whose builder never
/// reviews it.
pub(super) fn evaluate_with(
    project: &Path,
    conn: &Connection,
    card_id: i64,
    now: i64,
    entries: &std::result::Result<Vec<SessionEntry>, String>,
    range_override: Option<Range>,
    extra_authors: &[String],
) -> Result<Evaluation> {
    let assigned = assigned_auditor(conn, card_id)?;
    let range = match range_override {
        Some(range) => Some(range),
        None => ready_range(project, conn, card_id)?,
    };
    let (range_note, range_error, commit_by) = match &range {
        None => (Some("no_ready_range"), None, None),
        Some(r) => match commit_authors(project, r) {
            Ok(authors) => (None, None, Some(authors)),
            Err(why) => (None, Some(why), None),
        },
    };
    let mut ev = Evaluation {
        card_id,
        range,
        range_note,
        range_error,
        candidates: Vec::new(),
        excluded: Vec::new(),
        assigned,
        registry_error: None,
    };
    let entries = match entries {
        Ok(list) => list,
        Err(e) => {
            ev.registry_error = Some(e.clone());
            return Ok(ev);
        }
    };
    let mut holders = author_sessions(conn, card_id)?;
    holders.extend(extra_authors.iter().cloned());
    let elsewhere = holders_elsewhere(conn, card_id)?;
    let open = open_assignments(conn, card_id)?;
    let registry = lane_registry::registry_dir_unlinked(project).ok();
    // With each candidate, whether the host does not list its session: those come last.
    let mut ranked: Vec<(bool, Candidate)> = Vec::new();
    for entry in entries
        .iter()
        .filter(|e| e.mode.as_deref() == Some("agent"))
    {
        let mut sessions: Vec<String> = entry.session.iter().cloned().collect();
        sessions.extend(entry.previous_sessions.iter().cloned());
        // The author check reaches further back than `busy` does: every session the lane name
        // has had, in the entry or in the record a release left (REQ-7, REQ-25).
        let recorded = registry
            .as_deref()
            .and_then(|dir| lane_registry::recorded_lane_sessions(dir, &entry.name));
        let had: Vec<&String> = sessions
            .iter()
            .chain(&entry.lane_sessions)
            .chain(recorded.iter().flatten())
            .collect();
        let is_holder = had
            .iter()
            .any(|s| holders.iter().any(|h| same_identity(h, s)));
        let wrote_commit = commit_by.as_ref().is_some_and(|authors| {
            had.iter()
                .any(|s| authors.iter().any(|a| same_identity(a, s)))
        });
        let host = host_state(entry);
        let reason: Option<&'static str> = if entry.lease_until <= now {
            Some("lease_ended")
        } else if entry.session.is_none() {
            Some("no_session_id")
        } else if host == HostSession::Absent {
            Some("host_absent")
        } else if is_holder {
            Some("author")
        } else if wrote_commit {
            Some("commit_author")
        } else if recorded.is_none() {
            Some("history_unread")
        } else if ev.range.is_none() {
            Some("no_ready_range")
        } else if ev.range_error.is_some() {
            Some("range_unreadable")
        } else if elsewhere.iter().any(|h| held_by(&sessions, h)) {
            Some("busy")
        } else {
            None
        };
        match (reason, &entry.session) {
            (Some(reason), session) => ev.excluded.push(Excluded {
                lane: entry.name.clone(),
                session: session.clone(),
                reason,
            }),
            (None, Some(session)) => ranked.push((
                host != HostSession::Listed,
                Candidate {
                    lane: entry.name.clone(),
                    session: session.clone(),
                    open_assigned: open.iter().filter(|a| held_by(&sessions, a)).count(),
                },
            )),
            // A lane with no session id is excluded above.
            (None, None) => {}
        }
    }
    ranked.sort_by_key(|(unlisted, c)| (*unlisted, c.open_assigned, lane_key(&c.lane)));
    ev.candidates = ranked.into_iter().map(|(_, c)| c).collect();
    ev.excluded.sort_by_key(|e| lane_key(&e.lane));
    Ok(ev)
}

/// The assigned auditor with the lane it belongs to and the state of that lane's registry lease:
/// `live`, `ended`, or `not_registered` (no entry names the session, or the registry is unread).
fn assigned_json(
    ev: &Evaluation,
    entries: &std::result::Result<Vec<SessionEntry>, String>,
    now: i64,
) -> Value {
    let Some(session) = &ev.assigned else {
        return Value::Null;
    };
    let found = entries.as_ref().ok().and_then(|list| {
        list.iter().find(|e| {
            let mut sessions: Vec<String> = e.session.iter().cloned().collect();
            sessions.extend(e.previous_sessions.iter().cloned());
            held_by(&sessions, session)
        })
    });
    match found {
        Some(e) => json!({
            "session": session, "lane": e.name,
            "lease": if e.lease_until > now { "live" } else { "ended" },
        }),
        None => json!({"session": session, "lane": null, "lease": "not_registered"}),
    }
}

/// The answer of `card auditor-candidates` for an evaluation; `assigned` is the object of the
/// assigned auditor ([`assigned_json`]).
pub fn evaluation_json(ev: &Evaluation, assigned: Value, registry: Value) -> Value {
    json!({
        "card_id": ev.card_id,
        "range": ev.range.as_ref().map(|r| json!({"head": r.head, "base": r.base})),
        "range_note": ev.range_note,
        "range_error": ev.range_error,
        "candidates": ev.candidates.iter()
            .map(|c| json!({"lane": c.lane, "session": c.session, "open_assigned": c.open_assigned}))
            .collect::<Vec<_>>(),
        "excluded": ev.excluded.iter()
            .map(|e| json!({"lane": e.lane, "session": e.session, "reason": e.reason}))
            .collect::<Vec<_>>(),
        "assigned": assigned,
        "registry": registry,
        "writes": false,
    })
}

/// `card auditor-candidates <card>`: the candidates, each excluded lane with its reason and the
/// assigned auditor. Reads only: the ledger is opened read-only and nothing is written.
pub fn candidates(project: &Path, home: &Path, reference: &str) -> Result<Value> {
    let card_id = roles::card_id_of("auditor-candidates", reference)?;
    let id = ledger::command::project_id_of(project)?;
    let reader = ledger::open_read_only(home, &id).map_err(|e| match e {
        LedgerError::Absent => super::command::ABSENT_HINT.to_string(),
        other => other.to_string(),
    })?;
    let conn = reader.conn();
    roles::state_of(conn, "auditor-candidates", card_id)?;
    let now: i64 = conn
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(db)?;
    let entries = lane_registry::session_entries(project);
    let ev = evaluate(project, conn, card_id, now, &entries)?;
    let registry = match &ev.registry_error {
        None => json!("read"),
        Some(why) => json!(format!("unread: {why}")),
    };
    let mut answer = evaluation_json(&ev, assigned_json(&ev, &entries, now), registry);
    answer["action"] = json!("auditor-candidates");
    answer["project_id"] = json!(id);
    answer["name"] = json!(input::card_name(card_id));
    Ok(answer)
}

/// The automatic assignment after a READY (`card review`, `card submit`): at most one
/// `card.audit_assigned` event, for the first candidate, as actor `auto`. It writes nothing and
/// answers why when the card already has an auditor (`already_assigned`), the registry cannot be
/// read (`registry_unread`), the card has no READY range (`no_ready_range`) or no lane may audit
/// it (`no_candidate`, with the excluded lanes). The write re-checks, in its own transaction, that
/// the card is in `review`, has no assignment yet and that the session never held the card.
pub fn auto_assign(project: &Path, home: &Path, card_id: i64) -> Result<Value> {
    let skip = |reason: &str| json!({"assigned": null, "reason": reason});
    let (_id, mut writer) = open_for_write(project, home)?;
    let conn = writer.conn();
    let now: i64 = conn
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(db)?;
    let entries = lane_registry::session_entries(project);
    let ev = evaluate(project, conn, card_id, now, &entries)?;
    if ev.assigned.is_some() {
        return Ok(skip("already_assigned"));
    }
    if ev.registry_error.is_some() {
        return Ok(skip("registry_unread"));
    }
    if ev.range.is_none() {
        return Ok(skip("no_ready_range"));
    }
    let Some(first) = ev.candidates.first() else {
        let mut answer = skip("no_candidate");
        answer["excluded"] = json!(ev
            .excluded
            .iter()
            .map(|e| json!({"lane": e.lane, "reason": e.reason}))
            .collect::<Vec<_>>());
        if let Some(why) = &ev.range_error {
            answer["range_error"] = json!(why);
        }
        return Ok(answer);
    };
    let (lane, session) = (first.lane.clone(), first.session.clone());
    let name = input::card_name(card_id);
    let written = writer
        .with_write_tx(|tx, now| {
            let state = match roles::state_of(tx, "auto-assign", card_id) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            if state != "review" {
                return Ok(Err(format!(
                    "card conflict in auto-assign: {name} is {state}; an auditor is assigned to a \
                     card in `review`; nothing was written"
                )));
            }
            match roles::auditor_of(tx, card_id) {
                Ok(Some(_)) => return Ok(Ok(None)),
                Ok(None) => {}
                Err(e) => return Ok(Err(e)),
            }
            let holders = match author_sessions(tx, card_id) {
                Ok(h) => h,
                Err(e) => return Ok(Err(e)),
            };
            if holders.iter().any(|h| same_identity(h, &session)) {
                return Ok(Err(format!(
                    "card conflict in auto-assign: {session} held or was offered {name}, and an \
                     auditor is never one of its authors; nothing was written"
                )));
            }
            let payload = json!({"auditor": session, "by": AUTO_BY, "lane": lane});
            Ok(Ok(Some(roles::insert_assignment(
                tx, now, card_id, AUTO_BY, &payload,
            )?)))
        })
        .map_err(|e| e.to_string())??;
    Ok(match written {
        Some(event_id) => json!({
            "assigned": session, "lane": lane, "by": AUTO_BY, "event_id": event_id,
        }),
        None => skip("already_assigned"),
    })
}

/// The reviewer of a join of `card rejoin` (SPEC-20261219-land-queue-auto-rejoin REQ-6, REQ-7,
/// REQ-10): the same candidate rule as [`auto_assign`], applied to `range` (`tip..join`, so the
/// commit authors are the card's own commits only), with `extra_authors` — the session that built
/// the join — counted as authors. The card may already have an auditor: the join is a new head to
/// review, so the newest assignment is replaced, never skipped. The payload names the join.
///
/// With `preflight` the ledger is opened read-only and nothing is written; the answer is the same
/// (`assigned` is the session that would be assigned). Without a candidate the answer is
/// `{"assigned": null, "reason": ..}` and nothing is written.
pub(super) fn assign_for_join(
    project: &Path,
    home: &Path,
    card_id: i64,
    range: &Range,
    extra_authors: &[String],
    preflight: bool,
) -> Result<Value> {
    let skip = |reason: &str| json!({"assigned": null, "reason": reason});
    let entries = lane_registry::session_entries(project);
    let pick = |ev: &Evaluation| -> std::result::Result<(String, String), Value> {
        if ev.registry_error.is_some() {
            return Err(skip("registry_unread"));
        }
        if let Some(why) = &ev.range_error {
            let mut answer = skip("range_unreadable");
            answer["range_error"] = json!(why);
            return Err(answer);
        }
        match ev.candidates.first() {
            Some(first) => Ok((first.lane.clone(), first.session.clone())),
            None => {
                let mut answer = skip("no_candidate");
                answer["excluded"] = json!(ev
                    .excluded
                    .iter()
                    .map(|e| json!({"lane": e.lane, "reason": e.reason}))
                    .collect::<Vec<_>>());
                Err(answer)
            }
        }
    };
    if preflight {
        let id = ledger::command::project_id_of(project)?;
        let reader = ledger::open_read_only(home, &id).map_err(|e| match e {
            LedgerError::Absent => super::command::ABSENT_HINT.to_string(),
            other => other.to_string(),
        })?;
        let conn = reader.conn();
        let now: i64 = conn
            .query_row("SELECT unixepoch()", [], |r| r.get(0))
            .map_err(db)?;
        let ev = evaluate_with(
            project,
            conn,
            card_id,
            now,
            &entries,
            Some(range.clone()),
            extra_authors,
        )?;
        return Ok(match pick(&ev) {
            Ok((lane, session)) => json!({"assigned": session, "lane": lane, "by": AUTO_BY}),
            Err(answer) => answer,
        });
    }
    let (_id, mut writer) = open_for_write(project, home)?;
    let conn = writer.conn();
    let now: i64 = conn
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(db)?;
    let ev = evaluate_with(
        project,
        conn,
        card_id,
        now,
        &entries,
        Some(range.clone()),
        extra_authors,
    )?;
    let (lane, session) = match pick(&ev) {
        Ok(found) => found,
        Err(answer) => return Ok(answer),
    };
    let name = input::card_name(card_id);
    let join = range.head.clone();
    let extra = extra_authors.to_vec();
    let written = writer
        .with_write_tx(|tx, now| {
            let state = match roles::state_of(tx, "rejoin", card_id) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            if state != "review" {
                return Ok(Err(format!(
                    "card conflict in rejoin: {name} is {state}; a reviewer is assigned to a \
                     card in `review`; nothing was written"
                )));
            }
            let mut holders = match author_sessions(tx, card_id) {
                Ok(h) => h,
                Err(e) => return Ok(Err(e)),
            };
            holders.extend(extra);
            if holders.iter().any(|h| same_identity(h, &session)) {
                return Ok(Err(format!(
                    "card conflict in rejoin: {session} held or was offered {name}, or built \
                     this join, and a reviewer is never one of its authors; nothing was written"
                )));
            }
            let payload = json!({
                "auditor": session, "by": AUTO_BY, "lane": lane,
                "for": "rejoin", "join": join,
            });
            Ok(Ok(roles::insert_assignment(
                tx, now, card_id, AUTO_BY, &payload,
            )?))
        })
        .map_err(|e| e.to_string())??;
    Ok(json!({
        "assigned": session, "lane": lane, "by": AUTO_BY, "event_id": written,
    }))
}
