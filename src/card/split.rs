//! `card split C-n --head <40hex> --by <name>` (card C-783): a card whose head landed but whose
//! criteria are not all met gets a way out. The criteria still open move to a new draft card and
//! the old card closes on the landing, or is withdrawn when none of its criteria was ever met.
//!
//! It is the same four steps the leader used to type by hand (reclaim, withdraw each criterion,
//! finish), in one command that reads the real generation from the ledger and stops at the first
//! refusal, so a refused reclaim never leads to a guessed generation. Each step is the existing
//! command, so every gate it has still holds: a live lease held for the audit, an old worktree
//! with changes and a head that is not inside the integration branch all refuse as before.
//!
//! Order, chosen so that a stop leaves the least behind:
//! 1. The landing is proven and recorded (`card finish` with no `--met`); nothing is moved yet.
//! 2. The reservation is taken over when it is not this session's live one (`card reclaim`).
//! 3. The new card is added, with the open criteria as its own.
//! 4. Each open criterion of the old card is withdrawn with the new card's name as the reason.
//! 5. The old card closes (`card finish --head`), or `card withdraw` when no criterion is met.
//!
//! A card none of whose criteria was met takes a shorter way: `card withdraw` refuses a lease
//! that still runs, and a reclaim makes the lease live, so there is no reclaim and the criteria
//! are copied, not withdrawn one by one. The card is refused first unless its lease ended; its
//! criteria stay open on the withdrawn card and its withdrawal names the new card.
//!
//! A `review` card whose reservation is `released` has nothing to reclaim
//! (SPEC-20261226-landed-card-close): only `--by leader` splits it. With a met criterion step 1
//! asks every gate of the close and writes nothing, and steps 4 and 5 are one write: the close
//! withdraws the moved criteria and drops the holds on them, which do not follow to the new card.
//!
//! Every gate of the close of step 5 that does not depend on the moved criteria is asked before
//! step 1, so a split the close would refuse adds no card.
//!
//! A stop after step 2 leaves this session holding the card; a stop after step 3 leaves the new
//! card beside the old criteria. A second run reads the ledger again, moves only what is still
//! open and moves it to the card the earlier run added: no second card, no criterion twice.

use super::command::{self, open_for_write, AddRequest};
use super::dispatch::{self, ReclaimRequest};
use super::finish::{self, FinishRequest, Withdrawal};
use super::input::{self, CardRef};
use super::{spec_link, work};
use crate::ledger::workflow::{self, CriterionChange, LEADER_BY};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// What `card split` was given.
pub struct SplitRequest<'a> {
    /// This session's id: the holder of the reservation the split works under.
    pub session: &'a str,
    /// `--head`: the landed head (40 lowercase hex).
    pub head: &'a str,
    /// `--by`: who splits the card.
    pub by: &'a str,
    /// `--title`: the new card's title; the old card's name and "remaining criteria" when absent.
    pub title: Option<&'a str>,
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card split refused: {why}")
}

/// What the ledger says about the card before anything is written.
struct Before {
    state: String,
    kind: String,
    spec: Option<String>,
    write_scope: Vec<String>,
    /// The open criteria, as (number, text).
    open: Vec<(i64, String)>,
    met: i64,
    /// The newest reservation: (generation, holder, status, lease still running).
    reservation: Option<(i64, String, String, bool)>,
    /// The refusal for a `met` criterion a verdict still holds, when there is one.
    held: Option<String>,
    /// The cards an earlier run split from this one, newest first, withdrawn and folded ones
    /// left out.
    earlier: Vec<Earlier>,
}

/// A card an earlier `card split` added for the card that is split now.
struct Earlier {
    card_id: i64,
    state: String,
    criteria: Vec<String>,
}

/// The cards the `card.add` record of [`command::add_split`] names as split from `name`, with the
/// criteria still open on each. The body of a card says nothing here: anyone can write it.
fn earlier_splits(conn: &rusqlite::Connection, name: &str) -> rusqlite::Result<Vec<Earlier>> {
    let mut stmt = conn.prepare(
        "SELECT c.card_id, c.state FROM card c WHERE EXISTS (SELECT 1 FROM event a \
                  WHERE a.card_id = c.card_id AND a.kind = 'card.add' \
                  AND json_extract(a.payload, '$.split_from') = ?1) \
         AND NOT (c.state = 'hold' AND EXISTS (SELECT 1 FROM event e \
                  WHERE e.card_id = c.card_id AND e.kind IN ('card.withdraw', 'card.fold'))) \
         ORDER BY c.card_id DESC",
    )?;
    let cards = stmt
        .query_map([name], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(i64, String)>>>()?;
    let mut texts = conn
        .prepare("SELECT text FROM card_ac WHERE card_id = ?1 AND status = 'open' ORDER BY seq")?;
    cards
        .into_iter()
        .map(|(card_id, state)| {
            let criteria = texts
                .query_map([card_id], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            Ok(Earlier {
                card_id,
                state,
                criteria,
            })
        })
        .collect()
}

fn read_before(project: &Path, home: &Path, card_id: i64) -> Result<Before> {
    let (_, ledger) = open_for_write(project, home)?;
    let conn = ledger.conn();
    let sql = |e: rusqlite::Error| crate::ledger::LedgerError::from(e).to_string();
    let (state, scope_json): (String, String) = conn
        .query_row(
            "SELECT state, write_scope FROM card WHERE card_id = ?1",
            [card_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                refused(format!("there is no {}", input::card_name(card_id)))
            }
            other => sql(other),
        })?;
    let (kind, spec) = spec_link::kind_and_spec(conn, card_id)
        .map_err(sql)?
        .ok_or_else(|| refused(format!("there is no {}", input::card_name(card_id))))?;
    let mut stmt = conn
        .prepare("SELECT seq, text, status FROM card_ac WHERE card_id = ?1 ORDER BY seq")
        .map_err(sql)?;
    let rows = stmt
        .query_map([card_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(sql)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(sql)?;
    let met = rows.iter().filter(|(_, _, s)| s == "met").count() as i64;
    let open = rows
        .into_iter()
        .filter(|(_, _, s)| s == "open")
        .map(|(n, t, _)| (n, t))
        .collect();
    let reservation = conn
        .query_row(
            "SELECT generation, holder, status, lease_until > unixepoch() FROM reservation \
             WHERE card_id = ?1 ORDER BY generation DESC LIMIT 1",
            [card_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, bool>(3)?,
                ))
            },
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(sql(other)),
        })?;
    let contains = finish::hold_ancestry(project, conn, card_id)?;
    let held = workflow::verdict_hold_refusal(conn, card_id, &contains, true)
        .map_err(|e| e.to_string())?
        .map(|refusal| refusal.to_string());
    let earlier = earlier_splits(conn, &input::card_name(card_id)).map_err(sql)?;
    Ok(Before {
        state,
        kind,
        spec,
        write_scope: serde_json::from_str(&scope_json).unwrap_or_default(),
        open,
        met,
        reservation,
        held,
        earlier,
    })
}

/// The new card's number from the answer of `card add`.
fn new_card_id(answer: &Value) -> Result<i64> {
    answer["card_id"]
        .as_i64()
        .ok_or_else(|| refused("the new card's number is missing from the answer of card add"))
}

/// `card split C-n`: see the module comment. A refusal before step 2 writes nothing but the
/// landing record that `card finish` keeps for a partly landed card.
pub fn split(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &SplitRequest<'_>,
) -> Result<Value> {
    let card_id = match input::parse_ref(reference).map_err(refused)? {
        CardRef::Id(n) => n,
        CardRef::SourceNumber(_) => {
            return Err(refused(
                "name the card by its C-number (`card show #N` finds it)",
            ))
        }
    };
    let name = input::card_name(card_id);
    let before = read_before(project, home, card_id)?;
    if !matches!(before.state.as_str(), "active" | "review") {
        return Err(refused(format!(
            "{name} is `{}`; only a card in `active` or `review` is split",
            before.state
        )));
    }
    if before.open.is_empty() {
        return Err(refused(format!(
            "{name} has no open criterion to move; close it with `card finish {name} --head \
             <40hex> --by <name>`"
        )));
    }
    // A held `met` criterion would stop the close of step 5 after the open ones had moved, so the
    // split is refused before its first write (SPEC-20261213-finish-verdict-holds REQ-12).
    if let Some(why) = &before.held {
        return Err(format!("{why}; nothing was moved"));
    }
    let head12 = req.head.get(..12).unwrap_or(req.head);
    // A landed `review` card whose reservation is `released` has nothing to reclaim
    // (SPEC-20261226-landed-card-close REQ-1): the leader splits it, and the old card closes
    // with the moved criteria withdrawn in the one write of the close.
    let released = before.state == "review"
        && matches!(&before.reservation, Some((_, _, status, _)) if status == "released");
    if released && req.by != LEADER_BY {
        return Err(refused(format!(
            "only the leader splits {name}, whose reservation is released: give --by {LEADER_BY}; \
             nothing was moved"
        )));
    }
    // A card none of whose criteria was met cannot close: it is withdrawn, and `card withdraw`
    // refuses a lease that still runs, so no reclaim comes first (a reclaim makes the lease
    // live). Its criteria are copied and stay open on the withdrawn card. The refusal comes
    // before any write.
    let withdrawn_whole = before.met == 0;
    if withdrawn_whole && !released {
        match &before.reservation {
            None => {}
            Some((_, _, status, false)) if status == "held" => {}
            Some((generation, holder, status, live)) => {
                return Err(refused(format!(
                    "{name} has no met criterion, so it is withdrawn, and only once its lease \
                     ended: generation {generation} is `{status}` for {holder}{}; nothing was \
                     moved",
                    if *live { " and still runs" } else { "" }
                )))
            }
        }
    }

    // A run that stopped after step 3 left its new card: the criteria go to that card.
    // A done card holds no open criterion (the done guard of the ledger), so it covers none.
    let reused = before.earlier.iter().find(|card| {
        before
            .open
            .iter()
            .all(|(_, text)| card.criteria.contains(text))
    });
    if let (None, Some(card)) = (reused, before.earlier.first()) {
        let split = input::card_name(card.card_id);
        let way = if card.state == "done" {
            format!(
                "is done; close {name} with `card finish {name}` on its evidence (or the \
                 leader's --withdraw) instead"
            )
        } else {
            "does not carry every criterion still open as an open one; add the missing ones to it \
             (`card criterion-add`) or `card withdraw` it, then run this again"
                .to_string()
        };
        return Err(refused(format!(
            "{split} was already split from {name} and {way}; nothing was moved"
        )));
    }

    // 1. Prove and record the landing. With no `--met` this never closes a card that has an
    // open criterion; it refuses a head that git does not show inside the integration branch.
    // A card with a met criterion closes in step 5, so every gate of that close is asked here
    // first, with nothing written (REQ-2).
    let close_released = released && !withdrawn_whole;
    let request = |generation| FinishRequest {
        session: Some(req.session),
        head: Some(req.head),
        met: &[],
        evidence_report: None,
        evidence_note: None,
        generation,
        by: req.by,
    };
    let moving = |reason: &str| -> Vec<(i64, String)> {
        before
            .open
            .iter()
            .map(|(seq, _)| (*seq, reason.to_string()))
            .collect()
    };
    let checked = (!withdrawn_whole)
        .then(|| {
            finish::close(
                project,
                home,
                reference,
                &request(None),
                &moving("moved"),
                &[],
                Withdrawal::Moved { check_only: true },
            )
        })
        .transpose()
        .map_err(|why| format!("{why}; nothing was moved"))?;
    let landing = match checked {
        Some(checked) if close_released => checked,
        _ => finish::finish(project, home, reference, &request(None))
            .map_err(|why| format!("{why}; nothing was moved"))?,
    };

    // 2. Hold the card as this session: reclaim it unless this session's own lease is live. A
    // released card is closed by the leader without a reservation.
    let generation = match &before.reservation {
        _ if withdrawn_whole || released => None,
        Some((generation, holder, status, live))
            if holder == req.session && *live && status != "reclaimed" && status != "released" =>
        {
            Some(*generation)
        }
        Some((generation, ..)) => {
            let taken = dispatch::reclaim(
                project,
                home,
                reference,
                &ReclaimRequest {
                    to_holder: req.session,
                    generation: *generation,
                    by: req.by,
                    reason: &format!(
                        "split of the criteria still open on {name} after head {head12} landed"
                    ),
                    lease_secs: None,
                    running_dir: None,
                },
            )
            .map_err(|why| {
                format!("{why}; the landing is recorded, the criteria and the card are unchanged")
            })?;
            Some(taken["reservation"]["generation"].as_i64().ok_or_else(|| {
                refused("the new generation is missing from the answer of card reclaim")
            })?)
        }
        None => {
            return Err(refused(format!(
                "{name} has no reservation to work under; `card take` it first (the landing is \
                 recorded)"
            )))
        }
    };

    // 3. The new card carries the open criteria as its own.
    let title = match req.title {
        Some(title) => title.to_string(),
        None => format!("{name}: remaining criteria"),
    };
    let body = format!(
        "Split from {name} after its head {head12} landed. The criteria below were still open on \
         {name}; each was withdrawn there with this card as the reason."
    );
    let texts: Vec<String> = before.open.iter().map(|(_, text)| text.clone()).collect();
    let add = AddRequest {
        title: &title,
        body: &body,
        kind: Some(before.kind.as_str()),
        priority: None,
        scope: &before.write_scope,
        criteria: &texts,
        by: Some(req.by),
    };
    let (new_id, new_state) = match reused {
        Some(card) => (card.card_id, card.state.clone()),
        None => {
            let added = command::add_split(project, home, &add, before.spec.as_deref(), &name)
                .map_err(|why| match generation {
                    Some(generation) => format!(
                    "{why}; this session holds {name} at generation {generation}, no criterion \
                     moved"
                ),
                    None => format!("{why}; the landing is recorded, no criterion moved"),
                })?;
            (new_card_id(&added)?, "draft".to_string())
        }
    };
    let new_name = input::card_name(new_id);

    // 4. Withdraw each moved criterion on the old card (a card that is withdrawn whole keeps
    // its criteria as they were: the withdrawal of the card says where they went).
    let reason = format!("moved to {new_name}");
    let mut moved = Vec::new();
    for (seq, _) in &before.open {
        let Some(generation) = generation else {
            moved.push(*seq);
            continue;
        };
        work::criterion(
            project,
            home,
            reference,
            req.session,
            generation,
            *seq,
            CriterionChange::Withdrawn { reason: &reason },
        )
        .map_err(|why| {
            format!(
                "{why}; {new_name} exists with the open criteria, moved so far: {moved:?}; run \
                 the same command again to move the rest"
            )
        })?;
        moved.push(*seq);
    }

    // 5. Close the old card on the landing, or withdraw it when no criterion was ever met.
    let (closed, how) = if before.met > 0 {
        let done = if close_released {
            finish::close(
                project,
                home,
                reference,
                &request(None),
                &moving(&reason),
                &[],
                Withdrawal::Moved { check_only: false },
            )
            .map_err(|why| {
                format!(
                    "{why}; {new_name} exists with the open criteria, {name} is unchanged: run \
                     the same command again once the refusal is lifted"
                )
            })?
        } else {
            finish::finish(project, home, reference, &request(generation)).map_err(|why| {
                format!("{why}; the criteria moved to {new_name}, {name} is not closed")
            })?
        };
        (done["closed"].as_bool().unwrap_or(false), "finish")
    } else {
        work::withdraw(
            project,
            home,
            reference,
            &format!("no criterion of {name} was met; all of them moved to {new_name}"),
            req.by,
        )
        .map_err(|why| format!("{why}; the criteria moved to {new_name}, {name} is not closed"))?;
        (true, "withdraw")
    };

    Ok(json!({
        "action": "split", "card": name, "card_id": card_id,
        "head": req.head, "by": req.by,
        "new_card": new_name, "new_card_id": new_id, "new_state": new_state,
        "reused": reused.is_some(),
        "moved": moved, "generation": generation,
        "criteria_left_open": withdrawn_whole,
        "closed": closed, "closed_by": how,
        "landing": landing["via"],
        "writes": true,
    }))
}
