//! The cards offered to a lane (SPEC-20261211-lane-self-pull REQ-2): what `card next` names
//! before the ready order when another session offered its card to this one with `card offer`.
//!
//! This only reads. An offer is open for a session when, in one ledger read, the card is held
//! (status `held`) by another session whose lease has not ended, and the newest event of the
//! card's offer family (`card.offer` or `card.offer_cancel`) is an offer at the reservation's
//! generation that names this session and has not run out. Those are the same conditions
//! `ledger::offer::accept` checks, so a card named here is one the accept would take; the accept
//! itself stays the only writer and is never run from here.

use crate::ledger::offer::{KIND_CANCEL, KIND_OFFER};
use crate::ledger::reservation::{self, Reservation};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

/// A card offered to the asking session, with the reservation row an accept would take over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub reservation: Reservation,
    pub title: String,
    pub state: String,
    pub priority: String,
    /// First second at which the offer no longer holds (the ledger clock).
    pub valid_until: i64,
    /// The words the holder left for the one who accepts, when it gave any.
    pub handover: Option<String>,
}

/// The offers open for `holder` at `now`, by card number; none without a holder.
pub fn open_offers(
    conn: &Connection,
    holder: Option<&str>,
    now: i64,
) -> Result<Vec<Offer>, String> {
    let Some(caller) = holder else {
        return Ok(Vec::new());
    };
    let mut offers = Vec::new();
    for held in reservation::current_all(conn).map_err(|e| e.to_string())? {
        if held.status != "held" || held.holder == caller || held.lease_until <= now {
            continue;
        }
        let newest: Option<(String, String)> = conn
            .query_row(
                "SELECT kind, payload FROM event \
                 WHERE card_id = ?1 AND kind IN (?2, ?3) ORDER BY event_id DESC LIMIT 1",
                params![held.card_id, KIND_OFFER, KIND_CANCEL],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((kind, payload)) = newest else {
            continue;
        };
        if kind != KIND_OFFER {
            continue;
        }
        let payload: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
        let valid_until = payload["valid_until"].as_i64().unwrap_or(0);
        if payload["to"].as_str() != Some(caller)
            || payload["generation"].as_i64() != Some(held.generation)
            || now >= valid_until
        {
            continue;
        }
        let (title, state, priority): (String, String, String) = conn
            .query_row(
                "SELECT title, state, priority FROM card WHERE card_id = ?1",
                [held.card_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| e.to_string())?;
        offers.push(Offer {
            reservation: held,
            title,
            state,
            priority,
            valid_until,
            handover: payload["handover"].as_str().map(str::to_string),
        });
    }
    Ok(offers)
}
