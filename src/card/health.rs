//! The round health signals of `moai card orchestrate plan`
//! (SPEC-20261213-leader-round-health): seven read-only `attention` items that say where the flow
//! has stalled, so the coordination window sees it before a person has to point at it.
//!
//! Every signal is a function of ledger rows, the passes the landing queue already holds, the
//! failing-test lists the land gate kept, and read-only git questions. Nothing here writes a
//! ledger row, a ref, an index or a file. The thresholds are constants; the clock is the one
//! reading the plan took.

use super::overlap::{judge_merge, Merge};
use crate::landcore;
use crate::ledger::workflow::unfinished_prerequisites;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A `PASS` of a current head that no landing contains is stalled after this many seconds.
const PASS_UNLANDED_SECS: i64 = 20 * 60;
/// A card that landed and is still open is stalled after this many seconds.
const LANDED_OPEN_SECS: i64 = 20 * 60;
/// A held card with no note since its reservation began is silent after this many seconds.
const LANE_SILENT_SECS: i64 = 60 * 60;
/// A landing queue whose oldest `PASS` is older than this (about one gate run) is not draining.
const QUEUE_LONG_SECS: i64 = 30 * 60;
/// How many queued heads are asked about a merge with the tip, and about the files they change.
const HEADS_LOOKED_AT: usize = 20;
/// How many kept gate failure folders are read, and the largest list read from one.
const GATE_FOLDERS_READ: usize = 300;
const GATE_LIST_BYTES: u64 = 1024 * 1024;
/// The folder the land batch keeps gate failure lists in, and the list's name.
const GATE_ROOT: [&str; 2] = ["target", "land-batch"];
const GATE_LIST: &str = "gate-failed-tests.log";

/// The kinds in the order the plan lists them.
const KINDS: [&str; 7] = [
    "pass_unlanded",
    "gate_repeat_red",
    "prerequisite_landed",
    "lane_silent",
    "landed_open",
    "needs_rejoin",
    "queue_long",
];

/// What the signals read.
pub(super) struct Input<'a> {
    pub conn: &'a Connection,
    pub project: &'a Path,
    pub now: i64,
    /// The tip of the integration branch, when git could read it.
    pub tip: Option<&'a str>,
    /// The plan's landing queue: current heads with a `PASS` that no landing contains.
    pub land_queue: &'a [Value],
}

fn card_name(id: i64) -> String {
    format!("C-{id}")
}

/// One attention item in the shape every item of the plan has.
fn item(
    kind: &str,
    card: Option<&str>,
    reason: String,
    evidence: Value,
    answered_at: &str,
    key: String,
) -> Value {
    json!({
        "kind": kind, "card": card, "reason": reason, "evidence": evidence,
        "answer": null, "answered_at": answered_at, "key": key,
    })
}

/// The signals in the order of [`KINDS`], then by key. A read the ledger refuses is the error.
pub(super) fn signals(input: &Input) -> Result<Vec<Value>, String> {
    let mut found: Vec<Value> = Vec::new();
    let queue = queue_ages(input)?;
    found.extend(pass_unlanded(input, &queue));
    found.extend(gate_repeat_red(input));
    found.extend(prerequisite_landed(input)?);
    found.extend(lane_silent(input)?);
    found.extend(landed_open(input)?);
    found.extend(needs_rejoin(input));
    found.extend(queue_long(input, &queue));
    found.sort_by_key(|v| {
        let rank = KINDS
            .iter()
            .position(|k| Some(*k) == v["kind"].as_str())
            .unwrap_or(KINDS.len());
        (rank, v["key"].as_str().unwrap_or_default().to_string())
    });
    Ok(found)
}

fn sql_err(e: rusqlite::Error) -> String {
    format!("the ledger cannot be read: {e}")
}

/// One queued head with the time of its judgement.
struct Queued<'a> {
    card: &'a str,
    head: &'a str,
    reviewer: &'a str,
    at: i64,
}

/// The queue's entries with the time their `PASS` was recorded (the verdict event's or the audit
/// note's), oldest first. An entry whose time cannot be read is left out.
fn queue_ages<'a>(input: &'a Input) -> Result<Vec<Queued<'a>>, String> {
    let mut out: Vec<Queued> = Vec::new();
    for entry in input.land_queue {
        let (Some(card), Some(head)) = (entry["card"].as_str(), entry["head"].as_str()) else {
            continue;
        };
        let at: Option<i64> = if let Some(id) = entry["event"].as_i64() {
            input
                .conn
                .query_row("SELECT at FROM event WHERE event_id = ?1", [id], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(sql_err)?
        } else if let Some(id) = entry["note"].as_i64() {
            input
                .conn
                .query_row(
                    "SELECT created_at FROM card_note WHERE note_id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(sql_err)?
        } else {
            None
        };
        if let Some(at) = at {
            out.push(Queued {
                card,
                head,
                reviewer: entry["reviewer"].as_str().unwrap_or_default(),
                at,
            });
        }
    }
    out.sort_by(|a, b| (a.at, a.card, a.head).cmp(&(b.at, b.card, b.head)));
    Ok(out)
}

/// REQ-1: a `PASS` older than [`PASS_UNLANDED_SECS`] that no landing contains.
fn pass_unlanded(input: &Input, queue: &[Queued]) -> Vec<Value> {
    queue
        .iter()
        .filter(|q| input.now - q.at > PASS_UNLANDED_SECS)
        .map(|q| {
            let age = input.now - q.at;
            item(
                "pass_unlanded",
                Some(q.card),
                format!("{} holds a PASS that no landing contains", q.card),
                json!({"head": q.head, "reviewer": q.reviewer, "age_secs": age, "verdict_at": q.at}),
                "the leader: moai card land-queue --by leader",
                format!("attention:pass_unlanded:{}:{}", q.card, q.head),
            )
        })
        .collect()
}

/// REQ-7: the queue is not empty and its oldest `PASS` is older than [`QUEUE_LONG_SECS`].
fn queue_long(input: &Input, queue: &[Queued]) -> Vec<Value> {
    let Some(oldest) = queue.first() else {
        return Vec::new();
    };
    let age = input.now - oldest.at;
    if age <= QUEUE_LONG_SECS {
        return Vec::new();
    }
    vec![item(
        "queue_long",
        Some(oldest.card),
        format!(
            "the landing queue holds {} head(s) and its oldest PASS is older than one gate run",
            queue.len()
        ),
        json!({"queue": queue.len(), "oldest_card": oldest.card, "oldest_age_secs": age}),
        "the leader: read the last gate run and its failing tests before the next batch",
        "attention:queue_long".to_string(),
    )]
}

/// REQ-6: a queued head that does not merge cleanly into the tip. A head git cannot judge gives
/// no item; only the first [`HEADS_LOOKED_AT`] heads are asked.
fn needs_rejoin(input: &Input) -> Vec<Value> {
    let Some(tip) = input.tip else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in input.land_queue.iter().take(HEADS_LOOKED_AT) {
        let (Some(card), Some(head)) = (entry["card"].as_str(), entry["head"].as_str()) else {
            continue;
        };
        if let Merge::Conflict(paths) = judge_merge(input.project, tip, head) {
            out.push(item(
                "needs_rejoin",
                Some(card),
                format!("the head of {card} conflicts with the integration tip"),
                json!({"head": head, "paths": paths}),
                "the lander joins the head onto the tip once: moai card land --resolve-tree",
                format!("attention:needs_rejoin:{card}:{head}"),
            ));
        }
    }
    out
}

/// REQ-5: a card that is not done, landed more than [`LANDED_OPEN_SECS`] ago, and was not
/// reopened or taken again since.
fn landed_open(input: &Input) -> Result<Vec<Value>, String> {
    let conn = input.conn;
    let mut stmt = conn
        .prepare(
            "SELECT c.card_id, c.state, \
                    (SELECT e.event_id FROM event e WHERE e.card_id = c.card_id \
                       AND e.kind = 'card.landed' ORDER BY e.event_id DESC LIMIT 1), \
                    (SELECT count(*) FROM card_ac a WHERE a.card_id = c.card_id \
                       AND a.status = 'open') \
             FROM card c WHERE c.state <> 'done' ORDER BY c.card_id",
        )
        .map_err(sql_err)?;
    let rows: Vec<(i64, String, Option<i64>, i64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(sql_err)?
        .collect::<Result<_, _>>()
        .map_err(sql_err)?;
    let mut out = Vec::new();
    for (card, state, landed_event, open) in rows {
        let Some(landed_event) = landed_event else {
            continue;
        };
        let landed_at: i64 = conn
            .query_row(
                "SELECT at FROM event WHERE event_id = ?1",
                [landed_event],
                |r| r.get(0),
            )
            .map_err(sql_err)?;
        if input.now - landed_at <= LANDED_OPEN_SECS {
            continue;
        }
        let later: bool = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM event WHERE card_id = ?1 AND event_id > ?2 \
                 AND kind IN ('card.reopen', 'reserve'))",
                [card, landed_event],
                |r| r.get(0),
            )
            .map_err(sql_err)?;
        if later {
            continue;
        }
        let name = card_name(card);
        out.push(item(
            "landed_open",
            Some(&name),
            format!("{name} landed and is still {state}"),
            json!({"landed_at": landed_at, "state": state, "open_criteria": open}),
            "the leader: moai card finish with the landed head, or name the open criteria",
            format!("attention:landed_open:{name}"),
        ));
    }
    Ok(out)
}

/// REQ-4: a held, working card with no note since its reservation began for [`LANE_SILENT_SECS`].
fn lane_silent(input: &Input) -> Result<Vec<Value>, String> {
    let conn = input.conn;
    let mut stmt = conn
        .prepare(
            "SELECT c.card_id, r.holder, r.acquired_at, \
                    (SELECT max(n.created_at) FROM card_note n WHERE n.card_id = c.card_id) \
             FROM card c JOIN reservation r ON r.card_id = c.card_id \
             WHERE c.state = 'active' AND r.status IN ('held', 'expired_candidate') \
             ORDER BY c.card_id",
        )
        .map_err(sql_err)?;
    let rows: Vec<(i64, String, i64, Option<i64>)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(sql_err)?
        .collect::<Result<_, _>>()
        .map_err(sql_err)?;
    let mut out = Vec::new();
    for (card, holder, acquired_at, last_note) in rows {
        let since = acquired_at.max(last_note.unwrap_or(0));
        let silent = input.now - since;
        if silent <= LANE_SILENT_SECS {
            continue;
        }
        let name = card_name(card);
        out.push(item(
            "lane_silent",
            Some(&name),
            format!("{name} is held and has no note since its reservation began"),
            json!({"holder": holder, "silent_secs": silent, "last_note_at": last_note}),
            "the leader: read the lane's screen, then ask for a note or reclaim the card",
            format!("attention:lane_silent:{name}"),
        ));
    }
    Ok(out)
}

/// REQ-3: an active card whose `blocks` prerequisites are all done, whose newest prerequisite
/// landing is newer than anything its holders did on it (a note by a session that holds or held
/// the card, or the start of a reservation). A note by the leader is no activity of a holder, and
/// a lease renewal is none either.
fn prerequisite_landed(input: &Input) -> Result<Vec<Value>, String> {
    let conn = input.conn;
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT l.to_card FROM card_link l JOIN card c ON c.card_id = l.to_card \
             WHERE l.kind = 'blocks' AND l.state = 'active' AND c.state = 'active' \
             ORDER BY l.to_card",
        )
        .map_err(sql_err)?;
    let cards: Vec<i64> = stmt
        .query_map([], |r| r.get(0))
        .map_err(sql_err)?
        .collect::<Result<_, _>>()
        .map_err(sql_err)?;
    let mut out = Vec::new();
    for card in cards {
        if !unfinished_prerequisites(conn, card)
            .map_err(sql_err)?
            .is_empty()
        {
            continue;
        }
        let mut prereqs = conn
            .prepare(
                "SELECT l.from_card, COALESCE((SELECT max(e.at) FROM event e \
                   WHERE e.card_id = l.from_card AND e.kind = 'card.landed'), c.closed_at, 0) \
                 FROM card_link l JOIN card c ON c.card_id = l.from_card \
                 WHERE l.kind = 'blocks' AND l.state = 'active' AND l.to_card = ?1 \
                   AND c.state = 'done' ORDER BY l.from_card",
            )
            .map_err(sql_err)?;
        let landings: Vec<(i64, i64)> = prereqs
            .query_map([card], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(sql_err)?
            .collect::<Result<_, _>>()
            .map_err(sql_err)?;
        let Some((prereq, landed_at)) = landings.into_iter().max_by_key(|(id, at)| (*at, -*id))
        else {
            continue;
        };
        let activity: i64 = conn
            .query_row(
                "SELECT COALESCE(max( \
                   COALESCE((SELECT max(n.created_at) FROM card_note n \
                      WHERE n.card_id = ?1 AND n.author IN \
                        (SELECT holder FROM reservation WHERE card_id = ?1)), 0), \
                   COALESCE((SELECT max(r.acquired_at) FROM reservation r \
                      WHERE r.card_id = ?1), 0)), 0)",
                [card],
                |r| r.get(0),
            )
            .map_err(sql_err)?;
        if landed_at <= activity {
            continue;
        }
        let (name, waited) = (card_name(card), card_name(prereq));
        out.push(item(
            "prerequisite_landed",
            Some(&name),
            format!("{waited} landed and nobody on {name} acted since"),
            json!({"prerequisite": waited, "landed_at": landed_at, "last_activity_at": activity}),
            "the leader: tell the holder, or reclaim the card for a lane that is free",
            format!("attention:prerequisite_landed:{name}:{waited}"),
        ));
    }
    Ok(out)
}

/// The test of one `FAIL [time] (progress) <binary> <test>` line of a kept gate failure list:
/// the text after the progress group, or `None` for any other line.
fn failed_test(line: &str) -> Option<String> {
    let at = line.find("FAIL [")?;
    let after = &line[at..];
    let close = after.find(']')?;
    let mut rest = after[close + 1..].trim_start();
    if rest.starts_with('(') {
        rest = rest[rest.find(')')? + 1..].trim_start();
    }
    let rest = rest.trim();
    (!rest.is_empty()).then(|| rest.to_string())
}

/// The failing tests of every kept gate run, each with the folders (runs) it appeared in.
fn gate_failures(project: &Path) -> BTreeMap<String, BTreeSet<String>> {
    use std::io::Read;
    let root = project.join(GATE_ROOT[0]).join(GATE_ROOT[1]);
    let mut dirs: Vec<std::path::PathBuf> = match std::fs::read_dir(&root) {
        Ok(read) => read.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return BTreeMap::new(),
    };
    dirs.sort();
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut read = 0;
    for dir in dirs {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if !name.contains("-failed") {
            continue;
        }
        read += 1;
        if read > GATE_FOLDERS_READ {
            break;
        }
        let list = dir.join(GATE_LIST);
        let regular = std::fs::symlink_metadata(&list)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false);
        if !regular {
            continue;
        }
        let Ok(file) = std::fs::File::open(&list) else {
            continue;
        };
        let mut text = String::new();
        if file
            .take(GATE_LIST_BYTES)
            .read_to_string(&mut text)
            .is_err()
        {
            continue;
        }
        for line in text.lines() {
            if let Some(test) = failed_test(line) {
                out.entry(test).or_default().insert(name.clone());
            }
        }
    }
    out
}

/// The file names a failing test lives in: `tests/<binary>.rs`, `tests/<binary>/` and, for a
/// module path, `tests/<binary>/<module>.rs` (the binary is the part of the first word after the
/// last `::`).
fn test_paths(test: &str) -> (String, String, Option<String>) {
    let mut words = test.split_whitespace();
    let binary = words
        .next()
        .and_then(|b| b.rsplit("::").next())
        .unwrap_or_default()
        .to_string();
    let module = words
        .next()
        .and_then(|t| t.split("::").next().filter(|_| t.contains("::")))
        .map(|m| format!("tests/{binary}/{m}.rs"));
    (
        format!("tests/{binary}.rs"),
        format!("tests/{binary}/"),
        module,
    )
}

/// REQ-2: a test that failed in the kept lists of two or more gate runs, with the queued cards
/// whose head changes its test file.
fn gate_repeat_red(input: &Input) -> Vec<Value> {
    let failures = gate_failures(input.project);
    let repeated: Vec<(&String, &BTreeSet<String>)> = failures
        .iter()
        .filter(|(_, runs)| runs.len() >= 2)
        .collect();
    if repeated.is_empty() {
        return Vec::new();
    }
    let mut changed: Vec<(String, String, Vec<String>)> = Vec::new();
    if let Some(tip) = input.tip {
        for entry in input.land_queue.iter().take(HEADS_LOOKED_AT) {
            let (Some(card), Some(head)) = (entry["card"].as_str(), entry["head"].as_str()) else {
                continue;
            };
            let range = format!("{tip}...{head}");
            let Ok(out) = landcore::diff_names(input.project, &range) else {
                continue;
            };
            if !out.status.success() {
                continue;
            }
            let names = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::to_string)
                .collect();
            changed.push((card.to_string(), head.to_string(), names));
        }
    }
    repeated
        .into_iter()
        .map(|(test, runs)| {
            let (file, dir, module) = test_paths(test);
            let touched: Vec<Value> = changed
                .iter()
                .filter(|(_, _, names)| {
                    names.iter().any(|n| {
                        *n == file
                            || module.as_deref() == Some(n.as_str())
                            || (module.is_none() && n.starts_with(&dir))
                    })
                })
                .map(|(card, head, _)| json!({"card": card, "head": head}))
                .collect();
            let card = touched.first().and_then(|t| t["card"].as_str());
            item(
                "gate_repeat_red",
                card,
                format!("`{test}` failed in {} land gate runs", runs.len()),
                json!({"test": test, "runs": runs.len(), "touched_by": touched}),
                "the leader: keep the heads that touch the test out of the next batch until it is fixed",
                format!("attention:gate_repeat_red:{}", test.replace(' ', "_")),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_line_gives_the_test_after_the_progress_group() {
        assert_eq!(
            failed_test("  TRY 3 FAIL [   3.159s] (4812/8950) moai::sel_replay case_one")
                .as_deref(),
            Some("moai::sel_replay case_one")
        );
        assert_eq!(
            failed_test("  TRY 1 FAIL [   3.055s] (─────────) moai::sel_replay case_one")
                .as_deref(),
            Some("moai::sel_replay case_one")
        );
        assert_eq!(failed_test("     Summary [  1.0s] 5 tests run"), None);
        assert_eq!(failed_test("  FAIL [   1.0s]"), None);
    }

    #[test]
    fn a_test_names_its_binary_file_and_its_module_file() {
        assert_eq!(
            test_paths("moai::card orchestrate_cli::lanes_are_busy"),
            (
                "tests/card.rs".to_string(),
                "tests/card/".to_string(),
                Some("tests/card/orchestrate_cli.rs".to_string())
            )
        );
        assert_eq!(
            test_paths("moai::selection_replay samples_select"),
            (
                "tests/selection_replay.rs".to_string(),
                "tests/selection_replay/".to_string(),
                None
            )
        );
    }
}
