//! The memory of a head that a failed join check dropped for named tests
//! (SPEC-20261213-landing-pipeline-waste REQ-1 to REQ-8).
//!
//! A batch that drops a head for such a check appends one `card.gate_red` event: the card, the
//! full head, the failing tests and the reason of the drop. `card land-queue` reads it
//! ([`recorded`]) and keeps that head out of its groups until the card has another head.
//! `card land-batch` never reads it, so a head named by hand is judged again (REQ-8).

use super::super::check;
use super::Item;
use crate::card::input::{self, CardRef};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;

/// The `event.kind` of the record.
const KIND: &str = "card.gate_red";

/// The most tests a queue reason names; the event holds them all.
const SHOWN: usize = 12;

/// The head failures of a failed run whose text is `text`, as `<binary> <test>`, the way the
/// triage answer shows them: every failing test but the ones whose output names the machine and
/// the ones a retry passed. No text: none.
pub(super) fn head_failures(text: Option<&str>) -> Vec<String> {
    let Some(text) = text else {
        return Vec::new();
    };
    let failed = check::failed_tests(text);
    let machine = check::machine_failures(text, &failed);
    let passed = passed_on_retry(text);
    failed
        .iter()
        .filter(|t| !machine.contains(t) && !passed.contains(t))
        .map(|(binary, test)| format!("{binary} {test}"))
        .collect()
}

/// The tests a retry passed (nextest `TRY <n> PASS [..] <binary> <test>`). The check runs with
/// `--flaky-result pass`, so such a test did not fail the run, although its first try reads as a
/// failure.
fn passed_on_retry(log: &str) -> Vec<(String, String)> {
    log.lines()
        .filter_map(|line| {
            let (_, rest) = line.trim().strip_prefix("TRY ")?.split_once(' ')?;
            let (_, rest) = rest.trim_start().strip_prefix("PASS [")?.split_once(']')?;
            let rest = rest.trim_start();
            let rest = match rest.strip_prefix('(') {
                Some(column) => column.split_once(')')?.1,
                None => rest,
            };
            let mut words = rest.split_whitespace();
            Some((words.next()?.to_string(), words.next()?.to_string()))
        })
        .collect()
}

/// One probe of a triage record: the cards it joined and the tests it listed as failing.
struct Probe<'a> {
    cards: Vec<&'a str>,
    listed: Vec<&'a str>,
    /// The list was cut: the probe may have failed more tests than it lists.
    cut: bool,
}

fn probes(record: &Value) -> Vec<Probe<'_>> {
    record["probes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|probe| {
            let words = |key: &str| -> Vec<&str> {
                probe[key]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect()
            };
            // The triage ends a long list with `... <n> more`, which is no test.
            let (more, listed): (Vec<&str>, Vec<&str>) = words("failed")
                .into_iter()
                .partition(|t| t.starts_with("... "));
            Probe {
                cards: words("heads"),
                listed,
                cut: !more.is_empty(),
            }
        })
        .collect()
}

/// The tests that the probes of a triage hold against the head of `card` it dropped, out of the
/// head failures `join` of the check: the ones it failed alone, or, for a head dropped from a
/// failing pair, the ones its pair failed that no head fails alone. A test that every head of a
/// probed set of two or more fails alone is no head's own and is left out (REQ-3); a probe whose
/// list was cut may hold it too.
pub(super) fn probed(record: &Value, join: &[String], card: &str) -> Vec<String> {
    let probes = probes(record);
    let alone: Vec<&Probe> = probes.iter().filter(|p| p.cards.len() == 1).collect();
    let listed_by = |p: &Probe, test: &str| p.listed.contains(&test);
    let everyones =
        |test: &str| alone.len() >= 2 && alone.iter().all(|p| p.cut || listed_by(p, test));
    let hit: Vec<&String> = join
        .iter()
        .filter(|t| alone.iter().any(|p| p.cards[0] == card && listed_by(p, t)))
        .collect();
    if !hit.is_empty() {
        return hit.into_iter().filter(|t| !everyones(t)).cloned().collect();
    }
    let together: Vec<&String> = join
        .iter()
        .filter(|t| !alone.iter().any(|p| listed_by(p, t)))
        .collect();
    probes
        .iter()
        .filter(|p| p.cards.len() == 2 && p.cards[1] == card)
        .map(|p| {
            together
                .iter()
                .filter(|t| listed_by(p, t))
                .map(|t| t.to_string())
                .collect::<Vec<_>>()
        })
        .find(|hit| !hit.is_empty())
        .unwrap_or_default()
}

/// The `card.gate_red` rows of one batch. A row that cannot be written changes nothing else of the
/// batch; it is named in the answer (REQ-4).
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

    /// Records that the check dropped `item` for `tests` with `reason`. A drop that names no
    /// failing test is not recorded (REQ-2).
    pub(super) fn record(&mut self, item: &Item, tests: &[String], reason: &str) {
        if tests.is_empty() {
            return;
        }
        if let Err(why) = self.write(item, tests, reason) {
            self.unrecorded
                .push(json!({"card": item.name, "head": item.head, "why": why}));
        }
    }

    fn write(&self, item: &Item, tests: &[String], reason: &str) -> Result<(), String> {
        let CardRef::Id(card_id) = input::parse_ref(&item.name).map_err(|e| e.to_string())? else {
            return Err(format!("{} is no C-number", item.name));
        };
        let payload = json!({
            "card": item.name, "head": item.head, "tests": tests, "reason": reason,
        });
        let (_, mut ledger) = crate::card::command::open_for_write(self.project, self.home)?;
        ledger
            .with_write_tx(|tx, now| {
                let key = crate::ledger::new_event_key(tx, KIND, Some(card_id))?;
                tx.execute(
                    "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![key, now, self.actor, card_id, KIND, payload.to_string()],
                )?;
                Ok(())
            })
            .map_err(|e| e.to_string())
    }

    /// Names the rows that could not be written in `answer`; nothing when all were.
    pub(super) fn report(self, answer: &mut Value) {
        if !self.unrecorded.is_empty() {
            answer["gate_red_unrecorded"] = Value::from(self.unrecorded);
        }
    }
}

/// The failing tests of the newest record of `head` for the card, or `None` when the card has no
/// record of that head (REQ-7). Reads only.
pub(in crate::card::land) fn recorded(
    conn: &Connection,
    card_id: i64,
    head: &str,
) -> rusqlite::Result<Option<Vec<String>>> {
    let payload: Option<String> = conn
        .query_row(
            "SELECT payload FROM event WHERE card_id = ?1 AND kind = ?2 \
             AND json_extract(payload, '$.head') = ?3 ORDER BY event_id DESC LIMIT 1",
            params![card_id, KIND, head],
            |r| r.get(0),
        )
        .optional()?;
    Ok(payload.map(|text| {
        let payload: Value = serde_json::from_str(&text).unwrap_or_default();
        payload["tests"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect()
    }))
}

/// Why `card land-queue` leaves a recorded head out (REQ-6).
pub(in crate::card::land) fn held_reason(tests: &[String]) -> String {
    let mut named: Vec<String> = tests.iter().take(SHOWN).cloned().collect();
    if tests.len() > SHOWN {
        named.push(format!("... {} more", tests.len() - SHOWN));
    }
    format!(
        "gate_red: a failed join check dropped this head for {}; it stays out of the queue until \
         the card has a new head, and `card land-batch` by hand judges it again",
        named.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test that a retry passed is no failure of the run, so it is no reason to hold a head
    /// (REQ-1, REQ-2).
    #[test]
    fn a_test_that_passed_on_retry_is_no_failure() {
        let log = "TRY 1 FAIL [ 0.1s] (-----) moai::card flaky::one\n\
                   TRY 2 PASS [ 0.1s] (3/9) moai::card flaky::one\n\
                   TRY 3 FAIL [ 0.1s] (-----) moai::card red::two\n";
        assert_eq!(head_failures(Some(log)), ["moai::card red::two"]);
    }

    /// SPEC-20261213-landing-pipeline-waste AC-6 (REQ-4): a row that cannot be written changes
    /// nothing else of the answer and is named in it; a drop with no failing test asks for no row
    /// at all (REQ-2), so an unwritable ledger is not named for it.
    #[test]
    fn a_gate_red_record_that_cannot_be_written_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("work");
        let state = project.join(crate::PROJECT_STATE_DIR);
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(
            state.join("project.yaml"),
            "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
        )
        .unwrap();
        // This HOME holds no ledger of the project, so no row can be written.
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let item = Item {
            name: "C-7".to_string(),
            head: "a".repeat(40),
            spec: None,
        };
        let before = json!({"action": "land-batch", "dropped": [{"card": "C-7"}], "writes": false});

        let mut recorder = Recorder::new(&project, &home, Some("session"));
        recorder.record(&item, &[], "check_failed: no test named");
        let mut answer = before.clone();
        recorder.report(&mut answer);
        assert_eq!(answer, before, "no test, no row, nothing to name");

        let mut recorder = Recorder::new(&project, &home, Some("session"));
        recorder.record(&item, &["moai::card a::b".to_string()], "check_failed: x");
        let mut answer = before.clone();
        recorder.report(&mut answer);
        let named = &answer["gate_red_unrecorded"];
        assert_eq!(named.as_array().map(Vec::len), Some(1), "{answer}");
        assert_eq!(named[0]["card"], json!("C-7"), "{answer}");
        assert_eq!(named[0]["head"], json!("a".repeat(40)), "{answer}");
        assert!(
            named[0]["why"].as_str().is_some_and(|why| !why.is_empty()),
            "{answer}"
        );
        answer
            .as_object_mut()
            .unwrap()
            .remove("gate_red_unrecorded");
        assert_eq!(answer, before, "the rest of the answer is unchanged");
    }
}
