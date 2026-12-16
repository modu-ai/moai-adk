//! `moai card triage` (SPEC-20261215-card-triage): one proposal for each card `card stats` proposes
//! for, with the evidence behind it and the next step in words. It reads only: the ledger, the
//! project's SPEC files and the local git references. It decides nothing that may land; a person
//! or the leader acts on a pick.
//!
//! A close proposal needs proof. What cannot be read is named on the card and never counts as
//! proof (REQ-6).

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use super::land::check;
use super::{dispatch, input, landed, similar, spec_link, stats, wip_limit};
use crate::ledger::{self, workflow};

type Result<T> = std::result::Result<T, String>;

fn db(e: rusqlite::Error) -> String {
    e.to_string()
}

/// The words that make an open criterion one that waits for a release (D-5).
const RELEASE_WORDS: [&str; 2] = ["릴리스", "release"];

/// What the ledger holds about one card.
struct Card {
    id: i64,
    state: String,
    title: String,
    body: String,
    scope: Vec<String>,
    spec: Option<String>,
}

struct Criterion {
    seq: i64,
    text: String,
    open: bool,
    updated_at: i64,
}

/// The integration branch tip and the cards it holds.
struct Landings {
    /// `None` when the tip cannot be read, so no card can be shown landed or unlanded.
    tip: Option<String>,
    /// Card number to the newest recorded landing head, or the passed head when there is none.
    recorded: BTreeMap<i64, String>,
    /// The cards whose recorded head is inside the tip.
    held: BTreeMap<i64, String>,
}

/// Reads the triage of the project at `project` from the ledger under `home`.
pub fn triage(project: &Path, home: &Path) -> Result<Value> {
    let seen = stats::stats(project, home)?;
    let mut out = json!({
        "action": "triage",
        "project_id": seen["project_id"],
        "writes": false,
        "cards": [],
        "unread": seen["unread"],
    });
    if seen["ledger"] == json!("absent") {
        out["ledger"] = json!("absent");
        return Ok(out);
    }
    let id = ledger::command::project_id_of(project)?;
    let ledger = ledger::open_read_only(home, &id).map_err(|e| e.to_string())?;
    let conn = ledger.conn();

    let proposals = seen["proposals"].as_array().cloned().unwrap_or_default();
    let landings = landings(project, conn, &proposals)?;
    let mut cards = Vec::new();
    for proposal in &proposals {
        let Some(card_id) = proposal["card_id"].as_i64() else {
            continue;
        };
        let waiting = seen["waiting_to_land"]["cards"]
            .as_array()
            .and_then(|list| list.iter().find(|c| c["card_id"] == json!(card_id)));
        let mut entry = judge(project, conn, &landings, card_id, waiting)?;
        entry["card"] = json!(input::card_name(card_id));
        entry["card_id"] = json!(card_id);
        entry["situation"] = proposal["situation"].clone();
        cards.push(entry);
    }
    out["cards"] = Value::Array(cards);
    Ok(out)
}

/// The landing heads of every card with a landing record and of the proposed cards with a passed
/// head, and which of them the integration branch holds.
fn landings(project: &Path, conn: &Connection, proposals: &[Value]) -> Result<Landings> {
    let mut recorded = BTreeMap::new();
    let mut stmt = conn
        .prepare(
            "SELECT card_id, json_extract(payload, '$.head') FROM event \
             WHERE kind = 'card.landed' AND json_type(payload, '$.head') = 'text' \
             ORDER BY event_id",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(db)?;
    for row in rows {
        let (card_id, head) = row.map_err(db)?;
        recorded.insert(card_id, head);
    }
    for card_id in proposals.iter().filter_map(|p| p["card_id"].as_i64()) {
        if let std::collections::btree_map::Entry::Vacant(slot) = recorded.entry(card_id) {
            if let Some(head) = wip_limit::passed_head(conn, card_id)? {
                slot.insert(head);
            }
        }
    }
    let heads: Vec<&str> = recorded.values().map(String::as_str).collect();
    let read = landed::integration_branch(project)
        .and_then(|branch| landed::tip_of(project, &branch))
        .and_then(|tip| Ok((landed::contained_many(project, &heads, &tip)?, tip)));
    let (held, tip) = match read {
        Ok((inside, tip)) => (
            recorded
                .iter()
                .filter(|(_, head)| inside.get(*head) == Some(&landed::Containment::Inside))
                .map(|(id, head)| (*id, head.clone()))
                .collect(),
            Some(tip),
        ),
        Err(_) => (BTreeMap::new(), None),
    };
    Ok(Landings {
        tip,
        recorded,
        held,
    })
}

fn card_of(conn: &Connection, card_id: i64) -> Result<Card> {
    let sql = format!(
        "SELECT state, title, body, write_scope, {} FROM card WHERE card_id = ?1",
        spec_link::LINKED_COLUMN
    );
    conn.query_row(&sql, [card_id], |r| {
        let scope: String = r.get(3)?;
        Ok(Card {
            id: card_id,
            state: r.get(0)?,
            title: r.get(1)?,
            body: r.get(2)?,
            scope: serde_json::from_str(&scope).unwrap_or_default(),
            spec: r.get(4)?,
        })
    })
    .map_err(db)
}

fn criteria_of(conn: &Connection, card_id: i64) -> Result<Vec<Criterion>> {
    let mut stmt = conn
        .prepare(
            "SELECT seq, text, status = 'open', updated_at FROM card_ac \
             WHERE card_id = ?1 ORDER BY seq",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([card_id], |r| {
            Ok(Criterion {
                seq: r.get(0)?,
                text: r.get(1)?,
                open: r.get(2)?,
                updated_at: r.get(3)?,
            })
        })
        .map_err(db)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(db)?;
    Ok(rows)
}

/// The first of the five proposals that holds, in the order of REQ-4.
fn judge(
    project: &Path,
    conn: &Connection,
    landings: &Landings,
    card_id: i64,
    waiting: Option<&Value>,
) -> Result<Value> {
    let card = card_of(conn, card_id)?;
    let mut unread: Vec<&str> = Vec::new();
    let (proposal, evidence, next_step) = if let Some(waiting) = waiting {
        (
            "waiting_to_land",
            json!({
                "head": waiting["head"],
                "age_secs": waiting["age_secs"],
                "signal": "pass_unlanded",
            }),
            "Land the audited head with `moai card land-queue --by leader`.".to_string(),
        )
    } else {
        if landings.tip.is_none() {
            unread.push("integration_branch");
        }
        let criteria = criteria_of(conn, card_id)
            .map_err(|_| unread.push("criteria"))
            .ok();
        let landed_head = landings.held.get(&card_id);
        let close = match (&criteria, landed_head) {
            (Some(criteria), Some(head)) => {
                satisfied(project, conn, card_id, head, criteria, &mut unread)
                    .or_else(|| withdrawn(project, conn, &card, criteria, &mut unread))
            }
            _ => None,
        };
        // A card with a landing record is never "superseded", whether or not the branch holds it.
        let superseded = || {
            if landings.tip.is_none() || landings.recorded.contains_key(&card_id) {
                return None;
            }
            superseded_by(conn, &card, landings)
                .map_err(|_| unread.push("landed_cards"))
                .ok()
                .flatten()
        };
        match close.or_else(superseded) {
            Some(found) => found,
            None => continuing(conn, card_id, criteria.as_deref(), &mut unread),
        }
    };
    Ok(json!({
        "state": card.state,
        "proposal": proposal,
        "evidence": evidence,
        "next_step": next_step,
        "unread": unread,
    }))
}

type Proposal = (&'static str, Value, String);

/// REQ-8: nothing is open, or every open criterion waits for a release that a local tag shows.
/// A criterion a reviewer holds open is not satisfied, whatever its status reads.
fn satisfied(
    project: &Path,
    conn: &Connection,
    card_id: i64,
    head: &str,
    criteria: &[Criterion],
    unread: &mut Vec<&'static str>,
) -> Option<Proposal> {
    let second = check::second_parent(project, head).ok().flatten();
    let mut heads = vec![head];
    heads.extend(second.as_deref());
    match check::held(conn, card_id, &heads) {
        Ok(holds) if holds.is_empty() => {}
        Ok(_) => return None,
        Err(_) => {
            unread.push("verdict_holds");
            return None;
        }
    }
    let open: Vec<&Criterion> = criteria.iter().filter(|c| c.open).collect();
    let waits = |c: &&Criterion| {
        let text = c.text.to_lowercase();
        RELEASE_WORDS.iter().any(|word| text.contains(word))
    };
    if !open.iter().all(waits) {
        return None;
    }
    let tags = dispatch::git_output(
        project,
        &["tag", "--list", "moai-adk-v*", "--contains", head],
    );
    if tags.is_none() {
        unread.push("tags");
    }
    let tag = tags.and_then(|text| text.lines().next().map(str::to_string));
    if !open.is_empty() && tag.is_none() {
        return None;
    }
    let step = if open.is_empty() {
        "Ask the user, then close the card with `moai card finish`."
    } else {
        "Run the checks of the criteria that waited for the release, record them met, then close \
         the card with `moai card finish`."
    };
    Some((
        "close_satisfied",
        json!({"head": head, "tag": tag}),
        step.to_string(),
    ))
}

/// REQ-9: the landed card's SPEC is approved and the user decided after its open criteria.
fn withdrawn(
    project: &Path,
    conn: &Connection,
    card: &Card,
    criteria: &[Criterion],
    unread: &mut Vec<&'static str>,
) -> Option<Proposal> {
    let open: Vec<&Criterion> = criteria.iter().filter(|c| c.open).collect();
    let newest = open.iter().map(|c| c.updated_at).max()?;
    let spec = card.spec.as_deref()?;
    let doc = crate::spec_doc::find(project, spec)
        .map_err(|_| unread.push("spec"))
        .ok()?;
    if doc.status_as.as_deref() != Some("approved") {
        return None;
    }
    let note: Option<i64> = conn
        .query_row(
            "SELECT note_id FROM card_note \
             WHERE card_id = ?1 AND body LIKE 'USER-DECISION %' AND created_at > ?2 \
             ORDER BY note_id DESC LIMIT 1",
            params![card.id, newest],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| unread.push("decision_notes"))
        .ok()?;
    let note = note?;
    let numbers: Vec<i64> = open.iter().map(|c| c.seq).collect();
    Some((
        "withdraw_criteria",
        json!({"spec": spec, "note_id": note, "criteria": numbers}),
        "Ask the user to withdraw these criteria with `moai card criterion <card> <n> \
         --withdraw --reason <text>`."
            .to_string(),
    ))
}

/// REQ-10: a landed card names the same SPEC, or the similar-card search matches one.
fn superseded_by(conn: &Connection, card: &Card, landings: &Landings) -> Result<Option<Proposal>> {
    let others: Vec<Card> = landings
        .held
        .keys()
        .filter(|id| **id != card.id)
        .map(|id| card_of(conn, *id))
        .collect::<Result<_>>()?;
    let same_spec = match &card.spec {
        Some(spec) => spec_link::cards_of(conn, spec)
            .map_err(db)?
            .iter()
            .filter_map(|c| c["card_id"].as_i64())
            .find(|id| *id != card.id && landings.held.contains_key(id))
            .map(|id| (id, vec!["same SPEC"])),
        None => None,
    };
    let found = same_spec.or_else(|| {
        let listed: Vec<similar::OpenCard> = others
            .iter()
            .map(|c| similar::OpenCard {
                id: c.id,
                state: c.state.clone(),
                title: c.title.clone(),
                body: c.body.clone(),
                scope: c.scope.clone(),
            })
            .collect();
        let draft = similar::Draft {
            title: &card.title,
            body: &card.body,
            scope: &card.scope,
        };
        similar::find(&draft, &listed)
            .into_iter()
            .next()
            .map(|c| (c.id, c.signals))
    });
    Ok(found.map(|(other, signals)| {
        let name = input::card_name(other);
        let step = format!("Ask the user whether to close this card as superseded by {name}.");
        (
            "close_superseded",
            json!({"card": name, "signals": signals, "head": landings.held[&other]}),
            step,
        )
    }))
}

/// REQ-11: the open criteria, the counts and what holds the card back.
fn continuing(
    conn: &Connection,
    card_id: i64,
    criteria: Option<&[Criterion]>,
    unread: &mut Vec<&'static str>,
) -> Proposal {
    let criteria = criteria.unwrap_or_default();
    let open: Vec<Value> = criteria
        .iter()
        .filter(|c| c.open)
        .map(|c| json!({"seq": c.seq, "text": c.text}))
        .collect();
    let blockers = blockers_of(conn, card_id).unwrap_or_else(|_| {
        unread.push("blockers");
        Vec::new()
    });
    let hold = workflow::current_hold(conn, card_id).unwrap_or_else(|_| {
        unread.push("hold");
        None
    });
    let step = format!(
        "Keep the card: {} of {} criteria are open.",
        open.len(),
        criteria.len()
    );
    (
        "continue",
        json!({
            "open": open,
            "open_count": open.len(),
            "total_count": criteria.len(),
            "blockers": blockers,
            "hold": hold.map(|h| h.reason),
        }),
        step,
    )
}

/// The unfinished cards that block this one.
fn blockers_of(conn: &Connection, card_id: i64) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare(
            "SELECT l.from_card FROM card_link l JOIN card c ON c.card_id = l.from_card \
             WHERE l.kind = 'blocks' AND l.state = 'active' AND l.to_card = ?1 \
               AND c.state <> 'done' ORDER BY l.from_card",
        )
        .map_err(db)?;
    let ids = stmt
        .query_map([card_id], |r| r.get::<_, i64>(0))
        .map_err(db)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(db)?;
    Ok(ids.into_iter().map(input::card_name).collect())
}
