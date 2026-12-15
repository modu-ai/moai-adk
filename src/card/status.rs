//! One line per registered lane and open card: stage, time in it, last measured activity, wait
//! reason, next action and CI run link (SPEC-20261215-lane-status-line REQ-1..5, REQ-8, REQ-9).
//!
//! Reads only: the ledger is opened read-only, and the registry, run records and heavy-slot
//! records are read without writing. A source that cannot be read makes the lines that need it
//! `unknown` and is named; it never fails the command. Elapsed quiet time is never evidence that
//! a process stopped: nothing here reclaims, kills or writes.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use super::inbox::{self, Family};
use super::run_record::{self, RunRecord};
use super::{early_reclaim, input, wip_limit};
use crate::lane_registry::{self, Liveness, SessionEntry};
use crate::ledger::{self, command::project_id_of, LedgerError};

/// The longest wait reason a line carries, in characters.
const REASON_MAX_CHARS: usize = 120;

/// The stage of a line. The order of the variants is the precedence of REQ-3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Done,
    Blocked,
    Ci,
    LocalTest,
    MergeWait,
    ReviewWait,
    Running,
    Ended,
    NotStarted,
    Idle,
    Unknown,
}

impl Stage {
    /// The name a line prints.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Done => "done",
            Stage::Blocked => "blocked",
            Stage::Ci => "ci",
            Stage::LocalTest => "local_test",
            Stage::MergeWait => "merge_wait",
            Stage::ReviewWait => "review_wait",
            Stage::Running => "running",
            Stage::Ended => "ended",
            Stage::NotStarted => "not_started",
            Stage::Idle => "idle",
            Stage::Unknown => "unknown",
        }
    }

    /// What is to happen next for a line of this stage.
    pub fn next_action(self) -> &'static str {
        match self {
            Stage::Done => "none",
            Stage::Blocked => "answer the block",
            Stage::Ci => "wait for the remote run",
            Stage::LocalTest => "wait for the local check",
            Stage::MergeWait => "land",
            Stage::ReviewWait => "review",
            Stage::Running => "submit",
            Stage::Ended => "take over",
            Stage::NotStarted => "take the card",
            Stage::Idle => "dispatch",
            Stage::Unknown => "check again",
        }
    }
}

/// The plain evidence of one line. Each flag means the evidence was read and holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The card is `done`.
    pub done: bool,
    /// A block note with no later note of the leader.
    pub blocked: bool,
    /// An open run record names the card.
    pub ci: bool,
    /// A live heavy-slot holder or waiter is linked to the line.
    pub local_test: bool,
    /// The card is in `review` and its head carries a passing verdict.
    pub merge_wait: bool,
    /// The card is in `review`.
    pub review_wait: bool,
    /// A held reservation of an `active` card whose holder is alive.
    pub running: bool,
    /// The dead-holder proof of the WIP limit holds for the holder.
    pub ended: bool,
    /// A dispatched card nobody has reserved.
    pub not_started: bool,
    /// A registered lane with no held reservation of an active card and no live run.
    pub idle: bool,
    /// The sources that could not be read, by name.
    pub unreadable: Vec<String>,
}

/// The stage of `facts`: `unknown` when a source could not be read (REQ-2), else the first stage
/// that fits in the order of REQ-3, and `unknown` when none does.
pub fn stage(facts: &Facts) -> Stage {
    if !facts.unreadable.is_empty() {
        return Stage::Unknown;
    }
    [
        (facts.done, Stage::Done),
        (facts.blocked, Stage::Blocked),
        (facts.ci, Stage::Ci),
        (facts.local_test, Stage::LocalTest),
        (facts.merge_wait, Stage::MergeWait),
        (facts.review_wait, Stage::ReviewWait),
        (facts.running, Stage::Running),
        (facts.ended, Stage::Ended),
        (facts.not_started, Stage::NotStarted),
        (facts.idle, Stage::Idle),
    ]
    .into_iter()
    .find_map(|(holds, stage)| holds.then_some(stage))
    .unwrap_or(Stage::Unknown)
}

/// One printed line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The lane, `-` when no lane holds the card.
    pub lane: String,
    /// The card, `-` for a lane with none.
    pub card: String,
    pub stage: Stage,
    /// Seconds in this stage, when a start was recorded.
    pub in_stage_secs: Option<i64>,
    /// Seconds since the last recorded sign of activity.
    pub activity_secs: Option<i64>,
    /// Why the line waits. Holds no counter, so that `--watch` can compare it.
    pub wait_reason: Option<String>,
    pub link: Option<String>,
    /// A dispatch of the leader that no reservation answered (REQ-9).
    pub unacknowledged: bool,
    pub unreadable: Vec<String>,
}

fn span(secs: i64) -> String {
    let secs = secs.max(0);
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        _ => format!("{}h{}m", secs / 3600, secs % 3600 / 60),
    }
}

impl Line {
    /// The line as printed.
    pub fn text(&self) -> String {
        let mut out = format!("{} {} {}", self.lane, self.card, self.stage.name());
        if let Some(secs) = self.in_stage_secs {
            out.push_str(&format!(" · {}", span(secs)));
        }
        match self.activity_secs {
            Some(secs) => out.push_str(&format!(" · last activity {} ago", span(secs))),
            None => out.push_str(" · last activity -"),
        }
        if let Some(reason) = &self.wait_reason {
            out.push_str(&format!(" · wait: {reason}"));
        }
        out.push_str(&format!(" · next: {}", self.stage.next_action()));
        if let Some(link) = &self.link {
            out.push_str(&format!(" · {link}"));
        }
        if self.unacknowledged {
            out.push_str(" · dispatch not acknowledged");
        }
        if !self.unreadable.is_empty() {
            out.push_str(&format!(" · unreadable: {}", self.unreadable.join(", ")));
        }
        out
    }

    fn json(&self) -> Value {
        json!({
            "lane": self.lane,
            "card": self.card,
            "stage": self.stage.name(),
            "in_stage_secs": self.in_stage_secs,
            "last_activity_secs": self.activity_secs,
            "wait_reason": self.wait_reason,
            "next_action": self.stage.next_action(),
            "run_link": self.link,
            "dispatch_unacknowledged": self.unacknowledged,
            "unreadable": self.unreadable,
            "text": self.text(),
        })
    }
}

/// What `--watch` printed for the lines of the last poll: per lane and card, the stage and the
/// wait reason.
#[derive(Debug, Default)]
pub struct Shown(BTreeMap<(String, String), (Stage, Option<String>)>);

impl Shown {
    /// The lines of one poll that differ from what was printed. A line whose source could not be
    /// read is not printed, and such a poll forgets nothing (REQ-8). A lane that leaves a card
    /// and later returns to it is printed again.
    pub fn changed<'a>(&mut self, lines: &'a [Line]) -> Vec<&'a Line> {
        if lines.iter().all(|l| l.unreadable.is_empty()) {
            self.0
                .retain(|(lane, card), _| lines.iter().any(|l| l.lane == *lane && l.card == *card));
        }
        lines
            .iter()
            .filter(|l| l.unreadable.is_empty())
            .filter(|l| {
                let now = (l.stage, l.wait_reason.clone());
                self.0.insert((l.lane.clone(), l.card.clone()), now.clone()) != Some(now)
            })
            .collect()
    }
}

/// A live heavy-slot holder or waiter.
struct Slot {
    name: Option<String>,
    card: Option<String>,
    secs: Option<i64>,
    waiting: bool,
}

#[cfg(unix)]
fn slots() -> Result<Vec<Slot>, String> {
    let folder = crate::heavy_slot::default_dir().map_err(|e| e.to_string())?;
    let status = crate::heavy_slot::status(&folder).map_err(|e| e.to_string())?;
    let text = |v: &Value| v.as_str().map(str::to_string);
    let held = status["held"].as_array().into_iter().flatten();
    let mut out: Vec<Slot> = held
        .filter(|h| h["alive"] == json!(true))
        .map(|h| Slot {
            name: text(&h["name"]),
            card: text(&h["card"]),
            secs: h["held_secs"].as_i64(),
            waiting: false,
        })
        .collect();
    out.extend(
        status["waiting"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|w| Slot {
                name: None,
                card: text(&w["card"]),
                secs: w["wait_secs"].as_i64(),
                waiting: true,
            }),
    );
    Ok(out)
}

/// No heavy slot exists on this platform, so no run is linked through one.
#[cfg(not(unix))]
fn slots() -> Result<Vec<Slot>, String> {
    Ok(Vec::new())
}

/// The sources outside the ledger, read once for all lines.
struct Sources {
    lanes: Vec<SessionEntry>,
    entries: Vec<SessionEntry>,
    records: Vec<RunRecord>,
    slots: Vec<Slot>,
    unreadable: Vec<String>,
}

fn sources(project: &Path, home: &Path, id: &str, now: i64) -> Sources {
    let mut unreadable = Vec::new();
    let entries = lane_registry::session_entries(project).unwrap_or_else(|_| {
        unreadable.push("session registry".to_string());
        Vec::new()
    });
    let lanes = entries
        .iter()
        .filter(|e| e.mode.as_deref() == Some("agent") && e.lease_until > now)
        .cloned()
        .collect();
    let records = match run_record::read_all(home, id) {
        Ok(r) => {
            if !r.unreadable.is_empty() {
                unreadable.push("run records".to_string());
            }
            r.records
        }
        Err(_) => {
            unreadable.push("run records".to_string());
            Vec::new()
        }
    };
    let slots = slots().unwrap_or_else(|_| {
        unreadable.push("heavy slots".to_string());
        Vec::new()
    });
    Sources {
        lanes,
        entries,
        records,
        slots,
        unreadable,
    }
}

fn sessions_of(entry: &SessionEntry) -> Vec<String> {
    entry
        .session
        .iter()
        .chain(entry.previous_sessions.iter())
        .cloned()
        .collect()
}

fn lane_of<'a>(entries: &'a [SessionEntry], holder: &str) -> Option<&'a str> {
    entries
        .iter()
        .find(|e| e.mode.as_deref() == Some("agent") && sessions_of(e).iter().any(|s| s == holder))
        .map(|e| e.name.as_str())
}

fn is_leader(author: &str) -> bool {
    author == inbox::DEFAULT_LEADER || author.starts_with("leader-")
}

/// The local notes of a card, oldest first: author, first line, time.
fn notes(conn: &Connection, card: i64) -> rusqlite::Result<Vec<(String, String, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT author, substr(body, 1, 2000), created_at FROM card_note
          WHERE card_id = ?1 AND origin = 'local' ORDER BY note_id",
    )?;
    let rows = stmt
        .query_map([card], |r| {
            let body: String = r.get(1)?;
            let first = body.lines().next().unwrap_or("").to_string();
            Ok((r.get(0)?, first, r.get(2)?))
        })?
        .collect();
    rows
}

/// The block that waits for the leader: its first line and time.
fn block(notes: &[(String, String, i64)]) -> Option<(String, i64)> {
    for (author, line, at) in notes.iter().rev() {
        if is_leader(author) {
            return None;
        }
        if inbox::family_of(line) == Some(Family::Blocked) {
            return Some((line.chars().take(REASON_MAX_CHARS).collect(), *at));
        }
    }
    None
}

/// The time of the newest `DISPATCH <card>` note of the leader that no reservation of the card is
/// newer than.
fn dispatch(
    conn: &Connection,
    card: i64,
    notes: &[(String, String, i64)],
) -> rusqlite::Result<Option<i64>> {
    let name = input::card_name(card);
    let Some(at) = notes.iter().rev().find_map(|(author, line, at)| {
        let mut words = line.split_whitespace();
        (is_leader(author)
            && words.next() == Some("DISPATCH")
            && words.next() == Some(name.as_str()))
        .then_some(*at)
    }) else {
        return Ok(None);
    };
    let taken: Option<i64> = conn.query_row(
        "SELECT MAX(acquired_at) FROM reservation WHERE card_id = ?1",
        [card],
        |r| r.get(0),
    )?;
    Ok(taken.is_none_or(|t| at > t).then_some(at))
}

/// One card as the ledger holds it, with its newest reservation.
struct Card {
    id: i64,
    state: String,
    updated_at: i64,
    closed_at: Option<i64>,
    reservation: Option<Held>,
}

struct Held {
    holder: String,
    status: String,
    acquired_at: i64,
    updated_at: i64,
}

fn card_row(conn: &Connection, id: i64) -> rusqlite::Result<Card> {
    let reservation = conn
        .query_row(
            "SELECT holder, status, acquired_at, updated_at FROM reservation
              WHERE card_id = ?1 ORDER BY reservation_id DESC LIMIT 1",
            [id],
            |r| {
                Ok(Held {
                    holder: r.get(0)?,
                    status: r.get(1)?,
                    acquired_at: r.get(2)?,
                    updated_at: r.get(3)?,
                })
            },
        )
        .optional()?;
    conn.query_row(
        "SELECT state, updated_at, closed_at FROM card WHERE card_id = ?1",
        [id],
        |r| {
            Ok(Card {
                id,
                state: r.get(0)?,
                updated_at: r.get(1)?,
                closed_at: r.get(2)?,
                reservation,
            })
        },
    )
}

/// Whether the holder of a held reservation of an active card is alive or proven gone; neither is
/// an `Err` naming what is missing.
fn holder_facts(project: &Path, holder: &str, now: i64) -> Result<Stage, String> {
    let why = match early_reclaim::holder_launcher_proof(project, holder, now) {
        Ok(_) => return Ok(Stage::Ended),
        Err(why) => why,
    };
    match lane_registry::liveness_of_session(project, holder).0 {
        Liveness::Alive => Ok(Stage::Running),
        Liveness::Unknown
            if lane_registry::running_entry_of_session(project, holder, now).is_some() =>
        {
            Ok(Stage::Running)
        }
        _ => Err(format!("holder liveness ({why})")),
    }
}

/// The line of card `id` for the lane `lane` (`-` when no lane holds it).
fn card_line(
    project: &Path,
    conn: &Connection,
    sources: &Sources,
    id: i64,
    lane: &str,
    now: i64,
) -> rusqlite::Result<Line> {
    let card = card_row(conn, id)?;
    let name = input::card_name(id);
    let notes = notes(conn, id)?;
    let held = card
        .reservation
        .as_ref()
        .filter(|r| super::orchestrate::HOLDING.contains(&r.status.as_str()));
    let done = card.state == "done";
    let review = card.state == "review";
    let blocked = (!done).then(|| block(&notes)).flatten();
    let run = sources
        .records
        .iter()
        .filter(|r| r.closed_at.is_none() && r.cards.iter().any(|c| *c == name))
        .max_by_key(|r| r.started_at)
        .filter(|_| !done);
    let slot = sources
        .slots
        .iter()
        .find(|s| {
            s.card.as_deref() == Some(name.as_str())
                || (lane != "-" && s.name.as_deref() == Some(lane))
        })
        .filter(|_| !done);
    let passed = review
        && wip_limit::passed_head(conn, id)
            .ok()
            .flatten()
            .is_some_and(|h| wip_limit::current_head(conn, id).ok().flatten() == Some(h));
    let dispatched = dispatch(conn, id, &notes)?;

    let mut facts = Facts {
        done,
        blocked: blocked.is_some(),
        ci: run.is_some(),
        local_test: slot.is_some(),
        merge_wait: passed,
        review_wait: review,
        not_started: held.is_none() && dispatched.is_some() && !done && !review,
        unreadable: sources.unreadable.clone(),
        ..Facts::default()
    };
    if let Some(r) = held.filter(|_| card.state == "active") {
        match holder_facts(project, &r.holder, now) {
            Ok(Stage::Ended) => facts.ended = true,
            Ok(_) => facts.running = true,
            // Only the stages that rest on the holder need it.
            Err(why) if !(facts.blocked || facts.ci || facts.local_test) => {
                facts.unreadable.push(why);
            }
            Err(_) => {}
        }
    }
    let stage = stage(&facts);

    let (since, wait_reason) = match stage {
        Stage::Done => (card.closed_at, None),
        Stage::Blocked => blocked.map_or((None, None), |(line, at)| (Some(at), Some(line))),
        Stage::Ci => (
            run.map(|r| r.started_at),
            run.map(|r| format!("remote run {}", r.kind)),
        ),
        Stage::LocalTest => (
            slot.and_then(|s| s.secs).map(|secs| now - secs),
            slot.filter(|s| s.waiting)
                .map(|_| "waiting for a heavy slot".to_string()),
        ),
        Stage::MergeWait => (Some(card.updated_at), Some("landing".to_string())),
        Stage::ReviewWait => (
            Some(card.updated_at),
            Some("independent review".to_string()),
        ),
        Stage::Running => (held.map(|r| r.acquired_at), None),
        Stage::Ended => (held.map(|r| r.updated_at), Some("holder ended".to_string())),
        Stage::NotStarted => (dispatched, Some("not taken".to_string())),
        Stage::Idle | Stage::Unknown => (None, None),
    };
    let activity: Option<i64> = conn.query_row(
        "SELECT MAX(t) FROM (SELECT MAX(at) AS t FROM event WHERE card_id = ?1
                       UNION ALL SELECT MAX(created_at) FROM card_note WHERE card_id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    let activity = activity
        .into_iter()
        .chain(card.reservation.as_ref().map(|r| r.updated_at))
        .chain(run.map(|r| r.last_poll_at))
        .max();
    Ok(Line {
        lane: lane.to_string(),
        card: name,
        stage,
        in_stage_secs: since.map(|t| (now - t).max(0)),
        activity_secs: activity.map(|t| (now - t).max(0)),
        wait_reason,
        link: run.and_then(|r| r.link.clone()),
        unacknowledged: dispatched.is_some() && !done,
        unreadable: facts.unreadable,
    })
}

/// The line of a registered lane that no open card's line names.
fn lane_without_card(sources: &Sources, lane: &SessionEntry) -> Line {
    let slot = sources
        .slots
        .iter()
        .find(|s| s.name.as_deref() == Some(lane.name.as_str()));
    let facts = Facts {
        local_test: slot.is_some(),
        idle: true,
        unreadable: sources.unreadable.clone(),
        ..Facts::default()
    };
    Line {
        lane: lane.name.clone(),
        card: "-".to_string(),
        stage: stage(&facts),
        in_stage_secs: slot.and_then(|s| s.secs),
        activity_secs: None,
        wait_reason: None,
        link: None,
        unacknowledged: false,
        unreadable: facts.unreadable,
    }
}

fn ledger_lines(
    project: &Path,
    conn: &Connection,
    sources: &Sources,
    now: i64,
) -> rusqlite::Result<Vec<Line>> {
    let ids = |sql: &str| -> rusqlite::Result<Vec<i64>> {
        conn.prepare(sql)?.query_map([], |r| r.get(0))?.collect()
    };
    let mut lines = Vec::new();
    let mut shown = BTreeSet::new();
    let mut covered = BTreeSet::new();
    for id in ids("SELECT card_id FROM card WHERE state IN ('active','review') ORDER BY card_id")? {
        let lane = card_row(conn, id)?
            .reservation
            .filter(|r| super::orchestrate::HOLDING.contains(&r.status.as_str()))
            .and_then(|r| lane_of(&sources.entries, &r.holder).map(str::to_string));
        let lane = lane.unwrap_or_else(|| "-".to_string());
        covered.insert(lane.clone());
        shown.insert(id);
        lines.push(card_line(project, conn, sources, id, &lane, now)?);
    }
    // A lane whose last card closed shows it as done.
    for lane in sources.lanes.iter().filter(|l| !covered.contains(&l.name)) {
        let holders = serde_json::to_string(&sessions_of(lane)).unwrap_or_default();
        let last: Option<(i64, String)> = conn
            .query_row(
                "SELECT c.card_id, c.state FROM reservation r JOIN card c USING (card_id)
                  WHERE r.holder IN (SELECT value FROM json_each(?1))
                  ORDER BY r.reservation_id DESC LIMIT 1",
                [holders],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match last {
            Some((id, state)) if state == "done" => {
                lines.push(card_line(project, conn, sources, id, &lane.name, now)?);
            }
            _ => lines.push(lane_without_card(sources, lane)),
        }
    }
    // Dispatched cards nobody took.
    for id in ids("SELECT card_id FROM card WHERE state = 'ready' ORDER BY card_id")? {
        if !shown.contains(&id) && dispatch(conn, id, &notes(conn, id)?)?.is_some() {
            lines.push(card_line(project, conn, sources, id, "-", now)?);
        }
    }
    Ok(lines)
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The lines as the sources show them now. `Err` only for a folder that is no project.
pub fn lines(project: &Path, home: &Path) -> Result<Vec<Line>, String> {
    let id = project_id_of(project)?;
    let now = unix_now();
    let mut sources = sources(project, home, &id, now);
    let read = match ledger::open_read_only(home, &id) {
        Ok(ledger) => {
            ledger_lines(project, ledger.conn(), &sources, now).map_err(|e| e.to_string())
        }
        Err(LedgerError::Absent) => Ok(sources
            .lanes
            .iter()
            .map(|l| lane_without_card(&sources, l))
            .collect()),
        Err(e) => Err(e.to_string()),
    };
    Ok(read.unwrap_or_else(|_| {
        sources.unreadable.push("ledger".to_string());
        sources
            .lanes
            .iter()
            .map(|l| lane_without_card(&sources, l))
            .collect()
    }))
}

/// `card status`: the lines, without a write anywhere.
pub fn status(project: &Path, home: &Path) -> Result<Value, String> {
    let lines = lines(project, home)?;
    Ok(json!({
        "action": "status",
        "lines": lines.iter().map(Line::json).collect::<Vec<_>>(),
        "writes": false,
    }))
}

/// `card status --watch`: polls every `every` seconds and writes a line only when the stage, the
/// wait reason or the card of a lane changes (REQ-8). A poll that cannot read writes nothing.
/// Returns when `out` cannot be written.
pub fn watch(project: &Path, home: &Path, every: u64, out: &mut dyn Write) -> Result<(), String> {
    // A folder that is no project is refused once, not polled.
    project_id_of(project)?;
    let mut shown = Shown::default();
    loop {
        if let Ok(now) = lines(project, home) {
            for line in shown.changed(&now) {
                if writeln!(out, "{}", line.text()).is_err() {
                    return Ok(());
                }
            }
            if out.flush().is_err() {
                return Ok(());
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(every.max(1)));
    }
}
