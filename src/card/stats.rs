//! What `moai card stats` does (SPEC-20261206-dead-session-blockers REQ-12 to REQ-16): one JSON
//! object that tells the leader what needs a hand, read from the ledger, the session registry and
//! the reservations only, and one read-only git question: which passed heads the integration
//! branch already holds (C-830). It writes nothing.
//!
//! The parts: the open count (one definition, [`close::OPEN_CARD_WHERE`]), the cards that wait to
//! land with the oldest age (a passed head the integration branch already holds is counted apart as
//! `landed_open_criteria`, a card that landed and still has criteria open), the reservations whose
//! holder session has ended, the assigned
//! auditors that have ended, the decision requests nobody answered, and the proposals. A part that
//! cannot be read is named in `unread` and printed as `null`; the others are printed as usual.
//!
//! A proposal is a function of plain facts ([`proposals`]): a card that has stayed in a situation
//! longer than that situation's limit ([`Situation::limit_secs`], the one table of D-1) gets one
//! proposal that names the action and the exact command or the question for the user. A card in
//! several situations gets the one with the smallest [`Situation::rank`] (D-3).

use super::{ended_holders, inbox, input, wip_limit};
use crate::ledger::{self, close, workflow, LedgerError};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The leader's note author when nobody says another: the one `card inbox` uses.
const LEADER: &str = inbox::DEFAULT_LEADER;
/// The longest note line printed, in characters.
const LINE_MAX_CHARS: usize = 200;

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// A situation in which a card waits for a hand, with its data. The order of the variants is the
/// order of [`Situation::rank`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Situation {
    /// A decision request without an answer.
    Decision { line: String },
    /// The current head of a card in review passed its audit and nobody landed it.
    PassWaiting { head: String },
    /// The session that holds the card has ended.
    EndedReservation { generation: i64 },
    /// The auditor assigned to a card in review has ended.
    EndedAuditor { auditor: String },
    /// A card in review that no auditor was assigned.
    ReviewUnassigned,
    /// A card that landed and keeps open criteria.
    Partial,
    /// A `ready` card nobody took.
    ReadyIdle,
    /// A `draft` card.
    Draft,
}

impl Situation {
    /// The order a card in several situations is judged in (D-3): the smaller first.
    fn rank(&self) -> u8 {
        match self {
            Situation::Decision { .. } => 0,
            Situation::PassWaiting { .. } => 1,
            Situation::EndedReservation { .. } => 2,
            Situation::EndedAuditor { .. } => 3,
            Situation::ReviewUnassigned => 4,
            Situation::Partial => 5,
            Situation::ReadyIdle => 6,
            Situation::Draft => 7,
        }
    }

    /// The name printed as `situation`.
    fn code(&self) -> &'static str {
        match self {
            Situation::Decision { .. } => "decision_unanswered",
            Situation::PassWaiting { .. } => "pass_waiting_to_land",
            Situation::EndedReservation { .. } => "holder_ended",
            Situation::EndedAuditor { .. } => "auditor_ended",
            Situation::ReviewUnassigned => "review_unassigned",
            Situation::Partial => "partial_landing",
            Situation::ReadyIdle => "ready_idle",
            Situation::Draft => "draft_idle",
        }
    }

    /// How long a card may stay in the situation before it gets a proposal, in seconds: the one
    /// table of D-1. `0` means at once.
    fn limit_secs(&self) -> i64 {
        match self {
            Situation::Decision { .. } => HOUR,
            Situation::PassWaiting { .. } => 2 * HOUR,
            Situation::EndedReservation { .. } | Situation::EndedAuditor { .. } => 0,
            Situation::ReviewUnassigned => 4 * HOUR,
            Situation::Partial => DAY,
            Situation::ReadyIdle => DAY,
            Situation::Draft => 7 * DAY,
        }
    }

    /// Whether `age_secs` is past the limit.
    fn is_over(&self, age_secs: i64) -> bool {
        let limit = self.limit_secs();
        limit == 0 || age_secs > limit
    }
}

/// A card and how long it has been in a situation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub card_id: i64,
    pub age_secs: i64,
    pub situation: Situation,
}

/// The age in the unit a person reads: minutes below an hour, hours below two days, else days.
fn human(age_secs: i64) -> String {
    if age_secs < HOUR {
        format!("{} minutes", age_secs / 60)
    } else if age_secs < 2 * DAY {
        format!("{} hours", age_secs / HOUR)
    } else {
        format!("{} days", age_secs / DAY)
    }
}

/// The proposal of one fact: its action and either the exact command or the question for the user.
fn proposal(fact: &Fact) -> Value {
    let name = input::card_name(fact.card_id);
    let (action, command, question): (&str, Option<String>, Option<String>) = match &fact.situation
    {
        Situation::Decision { line } => (
            "answer_decision",
            None,
            Some(format!(
                "{name}: a decision request has waited {} for an answer: {line} What is the \
                     answer?",
                human(fact.age_secs)
            )),
        ),
        Situation::PassWaiting { head } => (
            "land",
            // A head that qualifies lands through the batch command; a single `card land` wide checks it too.
            Some(format!("moai card land-batch {name}={head} --by leader")),
            None,
        ),
        Situation::EndedReservation { generation } => (
            "release",
            Some(format!(
                "moai card release {name} --generation {generation} --by leader --reason \
                     \"holder session ended\""
            )),
            None,
        ),
        Situation::EndedAuditor { .. } | Situation::ReviewUnassigned => (
            "assign_auditor",
            Some(format!(
                "moai card assign {name} --auditor <session id of the new auditor> --by leader"
            )),
            None,
        ),
        Situation::Partial => (
            "next_slice_or_finish",
            None,
            Some(format!(
                "{name} landed {} ago and keeps open criteria. Dispatch the next slice, or \
                     close it with `moai card finish`?",
                human(fact.age_secs)
            )),
        ),
        Situation::ReadyIdle => (
            "dispatch_or_withdraw",
            None,
            Some(format!(
                "{name} has been ready for {} and nobody took it. Dispatch it to a lane, or \
                     withdraw it with `moai card withdraw {name} --by leader --reason <why>`?",
                human(fact.age_secs)
            )),
        ),
        Situation::Draft => (
            "ready_or_withdraw",
            None,
            Some(format!(
                "{name} has been a draft for {}. Make it ready, or withdraw it with `moai card \
                     withdraw {name} --by leader --reason <why>`?",
                human(fact.age_secs)
            )),
        ),
    };
    json!({
        "card": name, "card_id": fact.card_id,
        "situation": fact.situation.code(), "age_secs": fact.age_secs,
        "limit_secs": fact.situation.limit_secs(),
        "action": action, "command": command, "question": question,
    })
}

/// The fact each card is proposed for: the card has stayed in that situation longer than its
/// limit, and a card in several situations keeps the one of the smallest rank (REQ-16). By card
/// number. [`proposals`] and [`needs_a_hand`] both start here, so they name the same cards.
fn due(facts: &[Fact]) -> BTreeMap<i64, &Fact> {
    let mut best: BTreeMap<i64, &Fact> = BTreeMap::new();
    for fact in facts.iter().filter(|f| f.situation.is_over(f.age_secs)) {
        best.entry(fact.card_id)
            .and_modify(|current| {
                if fact.situation.rank() < current.situation.rank() {
                    *current = fact;
                }
            })
            .or_insert(fact);
    }
    best
}

/// One proposal for each card that has stayed in a situation longer than its limit, by card
/// number. A card in several situations gets the one of the smallest rank (REQ-16).
pub fn proposals(facts: &[Fact]) -> Vec<Value> {
    due(facts).values().map(|fact| proposal(fact)).collect()
}

/// How many cards need a hand and the first of them: what `card stats` prints as `needs_a_hand`
/// and the status line draws (REQ-17). The count is the number of proposals; the first is the
/// card of the smallest rank (the D-3 order: a decision request before a landing and so on), the
/// oldest first within a rank, then the smallest card number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hand {
    pub count: usize,
    /// The card number and the situation name of the first card (`card stats` prints the same
    /// name as `situation`).
    pub first: Option<(i64, &'static str)>,
}

/// The [`Hand`] of the facts, from the same cards [`proposals`] makes a proposal for.
pub fn needs_a_hand(facts: &[Fact]) -> Hand {
    let over = due(facts);
    let first = over
        .values()
        .min_by_key(|f| (f.situation.rank(), std::cmp::Reverse(f.age_secs), f.card_id))
        .map(|f| (f.card_id, f.situation.code()));
    Hand {
        count: over.len(),
        first,
    }
}

impl Hand {
    /// The JSON `card stats` prints as `needs_a_hand`.
    fn to_json(self) -> Value {
        json!({
            "count": self.count,
            "first": self.first.map(|(card_id, situation)| json!({
                "card": input::card_name(card_id), "card_id": card_id,
                "situation": situation,
            })),
        })
    }
}

/// Names a part that could not be read and gives its value back when it could.
fn part<T>(name: &str, unread: &mut Vec<String>, read: Result<T>) -> Option<T> {
    match read {
        Ok(value) => Some(value),
        Err(_) => {
            unread.push(name.to_string());
            None
        }
    }
}

fn db(e: rusqlite::Error) -> String {
    LedgerError::from(e).to_string()
}

/// The open cards and the closed ones (withdrawn or folded), by [`close::OPEN_CARD_WHERE`].
fn counts(conn: &Connection) -> Result<(i64, i64)> {
    let open: i64 = conn
        .query_row(
            &format!("SELECT count(*) FROM card WHERE {}", close::OPEN_CARD_WHERE),
            [],
            |r| r.get(0),
        )
        .map_err(db)?;
    let closed: i64 = conn
        .query_row(
            &format!(
                "SELECT count(*) FROM card WHERE card.state <> 'done' AND NOT {}",
                close::OPEN_CARD_WHERE
            ),
            [],
            |r| r.get(0),
        )
        .map_err(db)?;
    Ok((open, closed))
}

/// The ids of the open cards.
fn open_ids(conn: &Connection) -> Result<BTreeSet<i64>> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT card_id FROM card WHERE {}",
            close::OPEN_CARD_WHERE
        ))
        .map_err(db)?;
    let ids = stmt
        .query_map([], |r| r.get::<_, i64>(0))
        .map_err(db)?
        .collect::<std::result::Result<BTreeSet<_>, _>>()
        .map_err(db)?;
    Ok(ids)
}

/// The heads among `heads` that the integration branch already holds. Empty when the branch or
/// git cannot be read: nothing is then split off and the caller's list stays as it was.
fn heads_held_by_the_branch(project: &Path, heads: &[&str]) -> BTreeSet<String> {
    let held = || -> std::result::Result<BTreeSet<String>, String> {
        let branch = super::landed::integration_branch(project)?;
        let tip = super::landed::tip_of(project, &branch)?;
        let inside = super::landed::contained_many(project, heads, &tip)?;
        Ok(inside
            .into_iter()
            .filter(|(_, at)| *at == super::landed::Containment::Inside)
            .map(|(head, _)| head)
            .collect())
    };
    held().unwrap_or_default()
}

/// A card in review with its passed head and the age of its newest verdict, in seconds.
type PassedCard = (i64, String, i64);

/// The cards in review whose current head is passed, each with that head and the age of its
/// newest verdict: first those that still wait to land, then those whose head the integration
/// branch already holds (landed, criteria still open).
fn waiting_to_land(
    project: &Path,
    conn: &Connection,
    open: &BTreeSet<i64>,
    now: i64,
) -> Result<(Vec<PassedCard>, Vec<PassedCard>)> {
    let mut stmt = conn
        .prepare("SELECT card_id FROM card WHERE state = 'review' ORDER BY card_id")
        .map_err(db)?;
    let ids = stmt
        .query_map([], |r| r.get::<_, i64>(0))
        .map_err(db)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(db)?;
    let mut out = Vec::new();
    for id in ids.into_iter().filter(|id| open.contains(id)) {
        let Some(head) = wip_limit::passed_head(conn, id)? else {
            continue;
        };
        let at: i64 = conn
            .query_row(
                "SELECT coalesce(max(at), ?2) FROM event WHERE card_id = ?1 AND kind = ?3",
                params![id, now, workflow::VERDICT_KIND],
                |r| r.get(0),
            )
            .map_err(db)?;
        out.push((id, head, (now - at).max(0)));
    }
    let heads: Vec<&str> = out.iter().map(|(_, head, _)| head.as_str()).collect();
    let held = heads_held_by_the_branch(project, &heads);
    let (landed, waiting): (Vec<_>, Vec<_>) = out
        .into_iter()
        .partition(|(_, head, _)| held.contains(head));
    Ok((waiting, landed))
}

/// A reservation whose holder session has ended: the card, its state, the holder, the generation
/// and the time the lease would run out.
struct Ended {
    card_id: i64,
    state: String,
    holder: String,
    generation: i64,
    release_at: i64,
}

/// The cards with a live lease whose holder session is proven gone, as the work limit reads them.
fn ended_reservations(
    project: &Path,
    conn: &Connection,
    open: &BTreeSet<i64>,
) -> Result<Vec<Ended>> {
    let cards = wip_limit::in_work(project, conn)?;
    let mut out = Vec::new();
    for card in cards
        .into_iter()
        .filter(|c| c.lease == wip_limit::Lease::HolderEnded && open.contains(&c.card_id))
    {
        let (holder, generation, release_at): (String, i64, i64) = conn
            .query_row(
                "SELECT r.holder, r.generation, r.lease_until FROM reservation r \
                   JOIN card c ON c.card_id = r.card_id AND c.generation = r.generation \
                  WHERE r.card_id = ?1",
                [card.card_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(db)?;
        out.push(Ended {
            card_id: card.card_id,
            state: card.state,
            holder,
            generation,
            release_at,
        });
    }
    Ok(out)
}

/// The auditor assigned to the card by its newest `card.audit_assigned` event, as assigned.
pub(super) fn assigned_auditor(conn: &Connection, card_id: i64) -> Result<Option<String>> {
    let payload: Option<String> = conn
        .query_row(
            "SELECT payload FROM event WHERE card_id = ?1 AND kind = ?2 \
             ORDER BY event_id DESC LIMIT 1",
            params![card_id, workflow::AUDIT_ASSIGNED_KIND],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
        .map_err(db)?;
    Ok(payload
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v.get("auditor")?.as_str().map(str::to_string)))
}

/// What the cards in review say about their auditor.
struct AuditorFacts {
    /// The cards whose assigned auditor has ended, with that auditor as assigned.
    ended: Vec<(i64, String)>,
    /// The cards with no auditor assigned.
    unassigned: Vec<i64>,
}

/// The assigned auditors that have ended and the cards in review with no auditor assigned. An
/// auditor counts as ended only on the three-part proof the work limit uses for a holder
/// ([`super::early_reclaim::holder_launcher_proof`]: the launcher exited, its `.live` file exists
/// and is free, its registry lease ended); a part that is missing, unknown or unreadable leaves
/// the auditor alive. A card whose head is passed is not asked about.
fn auditors(
    project: &Path,
    conn: &Connection,
    open: &BTreeSet<i64>,
    now: i64,
) -> Result<AuditorFacts> {
    let mut stmt = conn
        .prepare("SELECT card_id FROM card WHERE state = 'review' ORDER BY card_id")
        .map_err(db)?;
    let ids = stmt
        .query_map([], |r| r.get::<_, i64>(0))
        .map_err(db)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(db)?;
    let mut ended = Vec::new();
    let mut unassigned = Vec::new();
    for id in ids.into_iter().filter(|id| open.contains(id)) {
        if wip_limit::passed_head(conn, id)?.is_some() {
            continue;
        }
        match assigned_auditor(conn, id)? {
            None => unassigned.push(id),
            Some(auditor) => {
                // The assigned identity is a session id, optionally `:<12hex>`.
                let session = auditor.split(':').next().unwrap_or(&auditor);
                if super::early_reclaim::holder_launcher_proof(project, session, now).is_ok() {
                    ended.push((id, auditor));
                }
            }
        }
    }
    Ok(AuditorFacts { ended, unassigned })
}

/// The decision requests nobody answered: a `DECISION-QUESTION` note, or a `LANE-BLOCKED` note of
/// kind `decision`, that `card inbox` lists as waiting. Each with the card, the note, its age and
/// its first line.
pub(super) fn decisions(
    conn: &Connection,
    open: &BTreeSet<i64>,
    now: i64,
) -> Result<Vec<(i64, i64, i64, String)>> {
    let (rows, _) = inbox::read_rows(conn)?;
    Ok(inbox::pending(&rows, LEADER)
        .into_iter()
        .filter(|(family, row)| {
            open.contains(&row.card_id)
                && (*family == inbox::Family::DecisionQuestion
                    || (*family == inbox::Family::Blocked && row.line.contains("kind=decision")))
        })
        .map(|(_, row)| {
            (
                row.card_id,
                row.note_id,
                (now - row.created_at).max(0),
                row.line.trim_end().chars().take(LINE_MAX_CHARS).collect(),
            )
        })
        .collect())
}

/// The cards that stay in `draft`, `ready` or a partial landing, each with the seconds since the
/// card's last change: the stored `updated_at`.
fn idle_ages(conn: &Connection, open: &BTreeSet<i64>, now: i64) -> Result<Vec<Fact>> {
    let partial: BTreeSet<i64> = ledger::partial::partial_landings(conn)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|p| p.card_id)
        .collect();
    let mut stmt = conn
        .prepare(
            "SELECT card_id, state, updated_at FROM card \
              WHERE state IN ('draft', 'ready', 'active', 'review') ORDER BY card_id",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })
        .map_err(db)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(db)?;
    let mut out = Vec::new();
    for (card_id, state, updated_at) in rows {
        if !open.contains(&card_id) {
            continue;
        }
        let age_secs = (now - updated_at).max(0);
        let situation = if partial.contains(&card_id) {
            Situation::Partial
        } else if state == "ready" {
            Situation::ReadyIdle
        } else if state == "draft" {
            Situation::Draft
        } else {
            continue;
        };
        out.push(Fact {
            card_id,
            age_secs,
            situation,
        });
    }
    Ok(out)
}

/// `card stats`. Reads only; a project without a ledger has nothing to count (`ledger: "absent"`,
/// exit 0) and nothing is created.
pub fn stats(project: &Path, home: &Path) -> Result<Value> {
    let id = ledger::command::project_id_of(project)?;
    let ledger = match ledger::open_read_only(home, &id) {
        Ok(l) => l,
        Err(LedgerError::Absent) => {
            return Ok(json!({
                "action": "stats", "project_id": id, "ledger": "absent", "writes": false,
                "now": null, "open": 0, "closed": 0,
                "waiting_to_land": {"count": 0, "oldest_age_secs": null, "cards": []},
                "landed_open_criteria": {"count": 0, "cards": []},
                "ended_reservations": [], "ended_auditors": [], "decisions": [],
                "proposals": [], "needs_a_hand": {"count": 0, "first": null}, "unread": [],
            }));
        }
        Err(e) => return Err(e.to_string()),
    };
    let conn = ledger.conn();
    let now: i64 = conn
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(db)?;
    let mut unread: Vec<String> = Vec::new();
    let mut facts: Vec<Fact> = Vec::new();

    let open = part("open", &mut unread, open_ids(conn));
    let counted = part("open", &mut unread, counts(conn));
    // A part that depends on the open cards cannot be told without them.
    let have_open = open.is_some() && counted.is_some();
    let open_set = open.unwrap_or_default();

    let (waiting, landed_open) = if have_open {
        part(
            "waiting_to_land",
            &mut unread,
            waiting_to_land(project, conn, &open_set, now),
        )
        .unzip()
    } else {
        (None, None)
    };
    let ended = if have_open {
        part(
            "ended_reservations",
            &mut unread,
            ended_reservations(project, conn, &open_set),
        )
    } else {
        None
    };
    let auditor_part = if have_open {
        part(
            "ended_auditors",
            &mut unread,
            auditors(project, conn, &open_set, now),
        )
    } else {
        None
    };
    let decided = if have_open {
        part("decisions", &mut unread, decisions(conn, &open_set, now))
    } else {
        None
    };
    let idle = if have_open {
        part("idle_ages", &mut unread, idle_ages(conn, &open_set, now))
    } else {
        None
    };

    let waiting_json = waiting.as_ref().map(|cards| {
        json!({
            "count": cards.len(),
            "oldest_age_secs": cards.iter().map(|(_, _, age)| *age).max(),
            "cards": cards.iter().map(|(card_id, head, age)| json!({
                "card": input::card_name(*card_id), "card_id": card_id,
                "head": head, "age_secs": age,
            })).collect::<Vec<_>>(),
        })
    });
    let landed_json = landed_open.as_ref().map(|cards| {
        json!({
            "count": cards.len(),
            "cards": cards.iter().map(|(card_id, head, age)| json!({
                "card": input::card_name(*card_id), "card_id": card_id,
                "head": head, "age_secs": age,
            })).collect::<Vec<_>>(),
        })
    });
    if let Some(cards) = &waiting {
        for (card_id, head, age) in cards {
            facts.push(Fact {
                card_id: *card_id,
                age_secs: *age,
                situation: Situation::PassWaiting { head: head.clone() },
            });
        }
    }
    let ended_json = ended.as_ref().map(|cards| {
        cards
            .iter()
            .map(|c| {
                json!({
                    "card": input::card_name(c.card_id), "card_id": c.card_id,
                    "state": c.state, "holder": c.holder, "generation": c.generation,
                    "release_at": c.release_at,
                })
            })
            .collect::<Vec<_>>()
    });
    if let Some(cards) = &ended {
        for c in cards {
            facts.push(Fact {
                card_id: c.card_id,
                age_secs: 0,
                situation: Situation::EndedReservation {
                    generation: c.generation,
                },
            });
        }
    }
    let auditors_json = auditor_part.as_ref().map(|a| {
        a.ended
            .iter()
            .map(|(card_id, auditor)| {
                json!({
                    "card": input::card_name(*card_id), "card_id": card_id, "auditor": auditor,
                })
            })
            .collect::<Vec<_>>()
    });
    if let Some(a) = &auditor_part {
        for (card_id, auditor) in &a.ended {
            facts.push(Fact {
                card_id: *card_id,
                age_secs: 0,
                situation: Situation::EndedAuditor {
                    auditor: auditor.clone(),
                },
            });
        }
        for card_id in &a.unassigned {
            let updated: Option<i64> = conn
                .query_row(
                    "SELECT updated_at FROM card WHERE card_id = ?1",
                    [card_id],
                    |r| r.get(0),
                )
                .ok();
            match updated {
                Some(at) => facts.push(Fact {
                    card_id: *card_id,
                    age_secs: (now - at).max(0),
                    situation: Situation::ReviewUnassigned,
                }),
                None => unread.push("review_unassigned".to_string()),
            }
        }
    }
    let decisions_json = decided.as_ref().map(|items| {
        items
            .iter()
            .map(|(card_id, note_id, age, line)| {
                json!({
                    "card": input::card_name(*card_id), "card_id": card_id,
                    "note_id": note_id, "age_secs": age, "line": line,
                })
            })
            .collect::<Vec<_>>()
    });
    if let Some(items) = &decided {
        for (card_id, _, age, line) in items {
            facts.push(Fact {
                card_id: *card_id,
                age_secs: *age,
                situation: Situation::Decision { line: line.clone() },
            });
        }
    }
    if let Some(ages) = idle {
        facts.extend(ages);
    }

    unread.sort();
    unread.dedup();
    let (open_count, closed_count) = counted.unzip();
    let hand = needs_a_hand(&facts).to_json();
    Ok(json!({
        "action": "stats", "project_id": id, "ledger": "ready", "writes": false,
        "now": now, "open": open_count, "closed": closed_count,
        "waiting_to_land": waiting_json,
        "landed_open_criteria": landed_json,
        "ended_reservations": ended_json,
        "ended_auditors": auditors_json,
        "decisions": decisions_json,
        "proposals": proposals(&facts),
        "needs_a_hand": hand,
        "unread": unread,
    }))
}

/// `card stats --ended-holders` (SPEC-20261213-ended-holder-cards): [`stats`] with the
/// `ended_holders` object of [`ended_holders::read`]. A source it cannot read leaves that object
/// `null` and is named in `unread` (REQ-3); a ledger that cannot be opened leaves no other part.
pub fn stats_with_ended_holders(project: &Path, home: &Path) -> Result<Value> {
    let id = ledger::command::project_id_of(project)?;
    let mut answer = match stats(project, home) {
        Ok(answer) => answer,
        Err(why) => match ledger::open_read_only(home, &id) {
            Err(e) if !matches!(e, LedgerError::Absent) => {
                return Ok(json!({
                    "action": "stats", "project_id": id, "ledger": "unreadable", "writes": false,
                    "ended_holders": null, "unread": ["ledger"],
                }))
            }
            _ => return Err(why),
        },
    };
    match ended_holders::read(project, home) {
        Ok(found) => answer["ended_holders"] = found,
        Err(part) => {
            answer["ended_holders"] = Value::Null;
            let mut unread: BTreeSet<String> = answer["unread"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p.as_str().map(str::to_string))
                .collect();
            unread.insert(part.to_string());
            answer["unread"] = json!(unread);
        }
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(card_id: i64, age_secs: i64, situation: Situation) -> Fact {
        Fact {
            card_id,
            age_secs,
            situation,
        }
    }

    fn decision() -> Situation {
        Situation::Decision {
            line: "DECISION-QUESTION which one?".to_string(),
        }
    }

    /// REQ-16: a card is proposed only after its limit.
    #[test]
    fn stats_a_card_inside_its_limit_has_no_proposal() {
        assert!(proposals(&[fact(1, HOUR, decision())]).is_empty());
        assert_eq!(proposals(&[fact(1, HOUR + 1, decision())]).len(), 1);
        assert!(proposals(&[fact(2, 7 * DAY, Situation::Draft)]).is_empty());
        assert_eq!(
            proposals(&[fact(2, 7 * DAY + 1, Situation::Draft)]).len(),
            1
        );
    }

    /// REQ-16: an ended session needs a hand at once.
    #[test]
    fn stats_an_ended_session_is_proposed_at_once() {
        let got = proposals(&[fact(3, 0, Situation::EndedReservation { generation: 2 })]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["action"], "release");
        assert_eq!(
            got[0]["command"],
            "moai card release C-3 --generation 2 --by leader --reason \"holder session ended\""
        );
    }

    /// REQ-16: exactly one proposal for a card in two situations, the one of the smaller rank.
    #[test]
    fn stats_a_card_in_two_situations_has_one_proposal_by_rank() {
        let facts = [
            fact(4, 10 * DAY, Situation::Draft),
            fact(
                4,
                3 * HOUR,
                Situation::PassWaiting {
                    head: "a".repeat(40),
                },
            ),
            fact(4, 2 * DAY, decision()),
        ];
        let got = proposals(&facts);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["situation"], "decision_unanswered");
        assert!(got[0]["question"].is_string());
        assert!(got[0]["command"].is_null());
    }

    /// REQ-16: a landing proposal names the exact command with the head.
    #[test]
    fn stats_a_passed_head_waiting_names_the_land_command() {
        let head = "b".repeat(40);
        let got = proposals(&[fact(
            5,
            3 * HOUR,
            Situation::PassWaiting { head: head.clone() },
        )]);
        assert_eq!(
            got[0]["command"],
            format!("moai card land-batch C-5={head} --by leader")
        );
        assert!(got[0]["question"].is_null());
    }

    /// One proposal each for two cards, in card order.
    #[test]
    fn stats_proposals_come_in_card_order() {
        let facts = [
            fact(9, 8 * DAY, Situation::Draft),
            fact(2, 3 * DAY, Situation::ReadyIdle),
        ];
        let got = proposals(&facts);
        let cards: Vec<i64> = got.iter().map(|p| p["card_id"].as_i64().unwrap()).collect();
        assert_eq!(cards, vec![2, 9]);
    }

    /// REQ-17: the count is the number of proposals and the first card is the one of the
    /// smallest rank (a decision request before a draft), the oldest first within a rank.
    #[test]
    fn stats_needs_a_hand_counts_the_proposals_and_names_the_first() {
        let facts = [
            fact(9, 8 * DAY, Situation::Draft),
            fact(7, 5 * HOUR, decision()),
            fact(3, 9 * HOUR, decision()),
            // Inside its limit: no proposal, so not counted.
            fact(1, HOUR, decision()),
        ];
        let hand = needs_a_hand(&facts);
        assert_eq!(hand.count, proposals(&facts).len());
        assert_eq!(hand.count, 3);
        assert_eq!(hand.first, Some((3, "decision_unanswered")));
        assert_eq!(needs_a_hand(&[]), Hand::default());
    }

    /// REQ-17: a card in two situations is one card of the hand, named by its smaller rank.
    #[test]
    fn stats_needs_a_hand_counts_a_card_once() {
        let facts = [
            fact(4, 10 * DAY, Situation::Draft),
            fact(4, 3 * HOUR, decision()),
        ];
        let hand = needs_a_hand(&facts);
        assert_eq!(hand.count, 1);
        assert_eq!(hand.first, Some((4, "decision_unanswered")));
    }

    #[test]
    fn stats_the_age_is_worded_in_a_unit_a_person_reads() {
        assert_eq!(human(120), "2 minutes");
        assert_eq!(human(3 * HOUR), "3 hours");
        assert_eq!(human(3 * DAY), "3 days");
    }
}
