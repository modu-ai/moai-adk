//! The record of every landing check a batch ran (SPEC-20261214-land-gate-precompile REQ-6 to
//! REQ-9): one `card.land_check` event per executed check run, no card of its own, with the heads
//! the run covered, the way it was decided (the compile check, the gate on GitHub or the local
//! wide check), its result and the failures it named. `card land-queue` reads the newest two
//! events and stops when both are red with a failure in common: the same fault twice in a row is
//! no case for a third run of the same set.

use super::gate_red;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

/// The ledger event kind of one landing check.
pub(in crate::card::land) const KIND: &str = "card.land_check";

/// How a landing check was decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Via {
    /// The compile check before the gate push found the join broken.
    Precompile,
    /// The landing gate on GitHub answered.
    Gate,
    /// The local wide check decided.
    Local,
}

impl Via {
    fn word(self) -> &'static str {
        match self {
            Via::Precompile => "precompile",
            Via::Gate => "gate",
            Via::Local => "local",
        }
    }
}

/// The failures a red run names: the head failures of its text (`<binary> <test>`) and, for a
/// compile red, the first compiler error line with its file, as `compile: <line> (<file>)`.
/// A run that names none (a machine failure, an unreadable log) has no signature.
pub(super) fn signatures(
    failure: Option<&str>,
    compile: Option<(&str, Option<&str>)>,
) -> Vec<String> {
    if let Some((first, file)) = compile {
        return vec![match file {
            Some(file) => format!("compile: {first} ({file})"),
            None => format!("compile: {first}"),
        }];
    }
    gate_red::head_failures(failure)
}

/// Writes the `card.land_check` events of a batch; a row that cannot be written changes nothing
/// else and is named in the answer under `land_check_unrecorded`.
pub(super) struct Recorder<'a> {
    project: &'a Path,
    home: &'a Path,
    actor: &'a str,
    unrecorded: Vec<Value>,
}

impl<'a> Recorder<'a> {
    pub(super) fn new(project: &'a Path, home: &'a Path, session: Option<&'a str>) -> Self {
        Recorder {
            project,
            home,
            actor: session.unwrap_or(crate::ledger::workflow::LEADER_BY),
            unrecorded: Vec::new(),
        }
    }

    /// Records one executed check run over `cards` (card and head): green, or red with
    /// `signatures`.
    pub(super) fn record(
        &mut self,
        cards: &[(String, String)],
        via: Via,
        red: bool,
        signatures: &[String],
    ) {
        if let Err(why) = self.write(cards, via, red, signatures) {
            self.unrecorded.push(json!({
                "cards": cards.iter().map(|(card, _)| card.as_str()).collect::<Vec<_>>(),
                "why": why,
            }));
        }
    }

    fn write(
        &self,
        cards: &[(String, String)],
        via: Via,
        red: bool,
        signatures: &[String],
    ) -> Result<(), String> {
        let payload = json!({
            "cards": cards
                .iter()
                .map(|(card, head)| json!({"card": card, "head": head}))
                .collect::<Vec<_>>(),
            "via": via.word(),
            "result": if red { "red" } else { "green" },
            "signatures": signatures,
        });
        let (_, mut ledger) = crate::card::command::open_for_write(self.project, self.home)?;
        ledger
            .with_write_tx(|tx, now| {
                let key = crate::ledger::new_event_key(tx, KIND, None)?;
                tx.execute(
                    "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                     VALUES (?1, ?2, ?3, NULL, ?4, ?5)",
                    params![key, now, self.actor, KIND, payload.to_string()],
                )?;
                Ok(())
            })
            .map_err(|e| e.to_string())
    }

    /// Names the rows that could not be written in `answer`; nothing when all were.
    pub(super) fn report(self, answer: &mut Value) {
        if !self.unrecorded.is_empty() {
            answer["land_check_unrecorded"] = Value::from(self.unrecorded);
        }
    }
}

/// One landing check as the ledger holds it.
pub(in crate::card::land) struct Entry {
    pub(in crate::card::land) at: i64,
    pub(in crate::card::land) red: bool,
    pub(in crate::card::land) signatures: Vec<String>,
    pub(in crate::card::land) cards: Vec<String>,
}

/// The newest landing checks, newest first, at most two. Reads only.
pub(in crate::card::land) fn newest_two(conn: &Connection) -> rusqlite::Result<Vec<Entry>> {
    let mut stmt = conn
        .prepare("SELECT at, payload FROM event WHERE kind = ?1 ORDER BY event_id DESC LIMIT 2")?;
    let rows = stmt.query_map(params![KIND], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (at, text) = row?;
        let payload: Value = serde_json::from_str(&text).unwrap_or_default();
        let strings = |v: &Value| -> Vec<String> {
            v.as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        };
        out.push(Entry {
            at,
            red: payload["result"] == json!("red"),
            signatures: strings(&payload["signatures"]),
            cards: payload["cards"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c["card"].as_str().map(String::from))
                .collect(),
        });
    }
    Ok(out)
}

/// The failures two newest landing checks have in common.
pub(in crate::card::land) struct Repeat {
    pub(in crate::card::land) signatures: Vec<String>,
}

/// `Some` when both of `entries` (newest first) are red and name a failure in common: the shared
/// failures, in the order of the newest check. A green newest check, an older one that is green,
/// and two reds with no failure in common are no repeat.
pub(in crate::card::land) fn repeated(entries: &[Entry]) -> Option<Repeat> {
    let [newest, older] = entries else {
        return None;
    };
    if !newest.red || !older.red {
        return None;
    }
    let shared: Vec<String> = newest
        .signatures
        .iter()
        .filter(|s| older.signatures.contains(s))
        .cloned()
        .collect();
    (!shared.is_empty()).then_some(Repeat { signatures: shared })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(red: bool, signatures: &[&str]) -> Entry {
        Entry {
            at: 0,
            red,
            signatures: signatures.iter().map(|s| s.to_string()).collect(),
            cards: vec!["C-1".to_string()],
        }
    }

    /// SPEC-20261214-land-gate-precompile REQ-7, REQ-8.
    #[test]
    fn land_repeat_needs_two_reds_with_a_failure_in_common() {
        let red_a = || entry(true, &["moai::card a", "moai::card b"]);
        let shared = repeated(&[red_a(), entry(true, &["moai::card b", "moai::card c"])]).unwrap();
        assert_eq!(shared.signatures, vec!["moai::card b".to_string()]);
        assert!(repeated(&[red_a(), entry(true, &["moai::card z"])]).is_none());
        assert!(repeated(&[entry(false, &[]), red_a()]).is_none());
        assert!(repeated(&[red_a(), entry(false, &[])]).is_none());
        assert!(repeated(&[entry(true, &[]), entry(true, &[])]).is_none());
        assert!(repeated(&[red_a()]).is_none());
        assert!(repeated(&[]).is_none());
    }

    #[test]
    fn land_repeat_a_compile_red_names_its_error_and_file() {
        assert_eq!(
            signatures(
                None,
                Some(("error[E0425]: cannot find value `x`", Some("src/lib.rs")))
            ),
            vec!["compile: error[E0425]: cannot find value `x` (src/lib.rs)".to_string()]
        );
        assert_eq!(
            signatures(None, Some(("error: linking failed", None))),
            vec!["compile: error: linking failed".to_string()]
        );
        assert!(signatures(None, None).is_empty());
    }

    /// A row that cannot be written (a HOME with no ledger) is named and nothing else changes.
    #[test]
    fn land_repeat_a_record_that_cannot_be_written_is_named() {
        let home = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let mut recorder = Recorder::new(project.path(), home.path(), None);
        recorder.record(
            &[("C-1".to_string(), "a".repeat(40))],
            Via::Local,
            true,
            &["moai::card t".to_string()],
        );
        let mut answer = json!({});
        recorder.report(&mut answer);
        assert_eq!(answer["land_check_unrecorded"][0]["cards"], json!(["C-1"]));
        assert!(answer["land_check_unrecorded"][0]["why"].is_string());
    }
}
