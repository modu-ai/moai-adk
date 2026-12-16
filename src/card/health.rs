//! The round health signals of `moai card orchestrate plan`
//! (SPEC-20261213-leader-round-health): ten read-only `attention` items that say where the flow
//! has stalled, so the coordination window sees it before a person has to point at it.
//!
//! Every signal is a function of ledger rows, the passes the landing queue already holds, the
//! failing-test lists the land gate kept, and read-only git questions. Three signals
//! (SPEC-20261216-leader-round-check-place) also read the project profile file and the heavy-slot
//! records under the home. Nothing here writes a ledger row, a ref, an index or a file. The
//! thresholds are constants; the clock is the one reading the plan took.

use super::overlap::{judge_merge, Merge};
use crate::landcore;
use crate::ledger::workflow::unfinished_prerequisites;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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
/// The folder under the cache root where the heavy slots keep their records — the shape
/// `heavy_slot` writes (its `default_dir`), mirrored here, never called.
const SLOT_FOLDER: [&str; 2] = ["moai", "heavy-slots"];

/// The kinds in the order the plan lists them.
const KINDS: [&str; 10] = [
    "pass_unlanded",
    "gate_repeat_red",
    "prerequisite_landed",
    "lane_silent",
    "landed_open",
    "needs_rejoin",
    "queue_long",
    "land_gate_local",
    "card_check_local",
    "slot_stalled",
];

/// What the signals read.
pub(super) struct Input<'a> {
    pub conn: &'a Connection,
    pub project: &'a Path,
    /// The home the plan's command ran with; the heavy-slot records live under its cache folder.
    pub home: &'a Path,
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
    found.extend(land_gate_local(input));
    found.extend(card_check_local(input));
    found.extend(slot_stalled(input));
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
/// reopened since.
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
                 AND kind = 'card.reopen')",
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

/// REQ-3: a card that is not done and whose `blocks` prerequisites are all done, whose newest prerequisite
/// landing is newer than anything its holders did on it (a note by a session that holds or held
/// the card, or the start of a reservation). A note by the leader is no activity of a holder, and
/// a lease renewal is none either.
fn prerequisite_landed(input: &Input) -> Result<Vec<Value>, String> {
    let conn = input.conn;
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT l.to_card FROM card_link l JOIN card c ON c.card_id = l.to_card \
             WHERE l.kind = 'blocks' AND l.state = 'active' AND c.state <> 'done' \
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

/// `${XDG_CACHE_HOME:-<home>/.cache}/moai/heavy-slots`, the folder the heavy slots keep their
/// records in. The same rule `heavy_slot::cache_dir` applies, asked with the plan's home.
fn slot_folder(home: &Path) -> PathBuf {
    let root = match std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        Some(x) => PathBuf::from(x),
        None => home.join(".cache"),
    };
    root.join(SLOT_FOLDER[0]).join(SLOT_FOLDER[1])
}

/// Whether a file name is `slot-<digits>`, the name a held slot writes its record to.
fn slot_file_name(name: &str) -> bool {
    match name.strip_prefix("slot-") {
        Some(rest) => !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

/// One valid slot record of the folder: a regular `slot-<digits>` file whose JSON carries a
/// string `name`, a string-array `command` and a number `started_unix`. A folder that cannot be
/// read, a file of another name, a non-regular file and bytes that do not parse, or parse to a
/// record of another shape, are skipped without failing
/// (SPEC-20261216-leader-round-check-place REQ-8). The files are read directly, never through
/// `heavy_slot::status`, which probes processes (D-3); nothing here starts a process.
struct SlotRecord {
    file: String,
    name: String,
    command: Vec<String>,
    started_unix: i64,
    project: Option<String>,
}

/// The folder's records that parse to a valid shape, sorted by file name.
fn slot_records(home: &Path) -> Vec<SlotRecord> {
    let read = match std::fs::read_dir(&slot_folder(home)) {
        Ok(read) => read,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    for entry in read.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if !slot_file_name(&file) {
            continue;
        }
        let path = entry.path();
        if !std::fs::symlink_metadata(&path)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
        {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let (Some(name), Some(command), Some(started_unix)) = (
            value["name"].as_str(),
            value["command"].as_array().and_then(|words| {
                words
                    .iter()
                    .map(|w| w.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
            }),
            value["started_unix"].as_i64(),
        ) else {
            continue;
        };
        out.push(SlotRecord {
            file,
            name: name.to_string(),
            command,
            started_unix,
            project: value["project"].as_str().map(str::to_string),
        });
    }
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

/// The first argument of `command` in the shape `C-<digits>` (D-5), or none.
fn command_card(command: &[String]) -> Option<String> {
    command.iter().find_map(|word| {
        let digits = word.strip_prefix("C-")?;
        (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then(|| word.clone())
    })
}

/// Whether `command` runs the card check locally: `check affected` as two adjacent words — the
/// binary's own name before them is ignored — and a `--card` argument anywhere.
fn is_card_check(command: &[String]) -> bool {
    command.windows(2).any(|pair| pair == ["check", "affected"])
        && command.iter().any(|word| word == "--card")
}

/// The 1-based number and value of the first line of `text` that holds `key` as a whole word
/// followed by its colon — directly (`land_gate: "local"`) or over a JSON key's closing quote
/// (`"land_gate": "local"`); the text between the word and the colon may hold quotes and spaces
/// only. The value is the text after the colon, trimmed, one trailing comma dropped (it rides
/// outside the closing quote), its surrounding quotes removed, trimmed again
/// (`"card_check": "actions",` reads `actions`).
fn work_flow_entry(text: &str, key: &str) -> Option<(usize, String)> {
    for (no, line) in text.lines().enumerate() {
        let mut from = 0;
        while let Some(at) = line[from..].find(key) {
            let at = from + at;
            let after = at + key.len();
            let whole = !line[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            let rest = &line[after..];
            let colon = rest.find(':');
            let gap_is_entry =
                colon.is_some_and(|colon| rest[..colon].chars().all(|c| c == '"' || c == ' '));
            if whole && gap_is_entry {
                let colon = colon.unwrap_or_default();
                // The trailing comma of a JSON member rides outside the closing quote, so it
                // comes off before the quotes are trimmed (`"actions",` is `actions`).
                let value = rest[colon + 1..].trim();
                let value = value.strip_suffix(',').unwrap_or(value);
                let value = value.trim().trim_matches(['"', '\'']).trim();
                return Some((no + 1, value.to_string()));
            }
            from = after;
        }
    }
    None
}

/// The profile's `land_gate` entry, when the profile file reads.
fn profile_entry(input: &Input, key: &str) -> Option<(usize, String)> {
    let text =
        std::fs::read_to_string(crate::state_root::path(input.project, "project.yaml")).ok()?;
    work_flow_entry(&text, key)
}

/// REQ-1 (SPEC-20261216-leader-round-check-place): the profile's `land_gate` entry still reads
/// `local`, so the land gate runs on this machine although GitHub is the gate. A profile that
/// cannot be read, or an entry of another value or none, gives no item.
fn land_gate_local(input: &Input) -> Vec<Value> {
    let Some((line, value)) = profile_entry(input, "land_gate") else {
        return Vec::new();
    };
    if value != "local" {
        return Vec::new();
    }
    let path = crate::state_root::path(input.project, "project.yaml");
    vec![item(
        "land_gate_local",
        None,
        "the profile keeps the land gate local although GitHub is the gate".to_string(),
        json!({"profile": path.display().to_string(), "line": line, "value": value}),
        "the leader: read the project's decisions log for the land-gate decision, then remove the line or record why it stays",
        "attention:land_gate_local".to_string(),
    )]
}

/// REQ-2: a slot of this project runs the card check (`check affected` with `--card`) while the
/// profile says `card_check: actions`, so the card check runs on this machine although GitHub
/// runs it. A record counts only when its `project` key equals this project's slot key (D-6).
fn card_check_local(input: &Input) -> Vec<Value> {
    if profile_entry(input, "card_check")
        .map(|(_, value)| value)
        .as_deref()
        != Some("actions")
    {
        return Vec::new();
    }
    let Some(project) = crate::heavy_slot::project_key(input.project) else {
        return Vec::new();
    };
    slot_records(input.home)
        .into_iter()
        .filter(|r| r.project.as_deref() == Some(project.as_str()))
        .filter(|r| is_card_check(&r.command))
        .map(|r| {
            let card = command_card(&r.command);
            let evidence = json!({
                "slot": &r.name, "file": &r.file, "card": &card,
                "held_secs": input.now - r.started_unix,
            });
            item(
                "card_check_local",
                card.as_deref(),
                format!(
                    "{} runs the card check locally although the profile says actions",
                    r.name
                ),
                evidence,
                "the leader: read the lane's screen and its check result; the card's receipt is moai card ci-check",
                format!("attention:card_check_local:{}", r.file),
            )
        })
        .collect()
}

/// REQ-3: a slot of this project has held its slot for [`crate::heavy_slot::STALLED_AFTER_SECS`]
/// or more (D-2). A slot this names may also be named by [`card_check_local`]; the two are
/// separate readings of one record. Held seconds are counted on the ledger clock the plan read;
/// a negative count is below the threshold.
fn slot_stalled(input: &Input) -> Vec<Value> {
    let Some(project) = crate::heavy_slot::project_key(input.project) else {
        return Vec::new();
    };
    slot_records(input.home)
        .into_iter()
        .filter(|r| r.project.as_deref() == Some(project.as_str()))
        .filter(|r| input.now - r.started_unix >= crate::heavy_slot::STALLED_AFTER_SECS as i64)
        .map(|r| {
            let held = input.now - r.started_unix;
            let card = command_card(&r.command);
            let evidence = json!({
                "slot": &r.name, "file": &r.file, "card": &card, "lane": &r.name,
                "held_secs": held,
            });
            item(
                "slot_stalled",
                card.as_deref(),
                // The reason names the threshold, never the moving count: two plans of an
                // unchanged state stay word for word equal (REQ-5), the evidence holds the count.
                format!(
                    "{} has held its slot for {}s or more",
                    r.name,
                    crate::heavy_slot::STALLED_AFTER_SECS
                ),
                evidence,
                "the leader: read the holder's screen, then ask for a note or reclaim the slot's run",
                format!("attention:slot_stalled:{}", r.file),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_work_flow_entry_reads_json_and_bare_lines_alike() {
        // JSON: the closing quote of the key sits between the word and the colon, a trailing
        // comma rides on the value.
        let text = "{\n  \"work_flow\": {\n    \"land_gate\": \"local\",\n    \"card_check\": \"actions\"\n  }\n}\n";
        assert_eq!(
            work_flow_entry(text, "land_gate"),
            Some((3, "local".to_string()))
        );
        assert_eq!(
            work_flow_entry(text, "card_check"),
            Some((4, "actions".to_string()))
        );
        // A bare word line, quoted or plain, with or without space before the colon.
        assert_eq!(
            work_flow_entry("work_flow:\n  card_check: \"actions\"", "card_check"),
            Some((2, "actions".to_string()))
        );
        assert_eq!(
            work_flow_entry("land_gate : local", "land_gate"),
            Some((1, "local".to_string()))
        );
        // No entry: a longer key asked, a partial word on either side, no colon, empty text.
        assert_eq!(work_flow_entry(text, "land_gate_local"), None);
        assert_eq!(work_flow_entry("land_gates: \"local\"", "land_gate"), None);
        assert_eq!(
            work_flow_entry("my_land_gate: \"local\"", "land_gate"),
            None
        );
        assert_eq!(work_flow_entry("\"land_gate_x\": 1", "land_gate"), None);
        assert_eq!(work_flow_entry("land_gate has no colon", "land_gate"), None);
        assert_eq!(work_flow_entry("", "land_gate"), None);
    }

    #[test]
    fn a_missing_profile_or_slot_folder_gives_no_item() {
        let dir = tempfile::tempdir().unwrap();
        let conn = Connection::open_in_memory().unwrap();
        let input = Input {
            conn: &conn,
            project: dir.path(),
            home: dir.path(),
            now: 0,
            tip: None,
            land_queue: &[],
        };
        // No profile file (the plan refuses such a project before the signals run; the read
        // stays quiet all the same) and no slot folder: nothing matches, nothing fails.
        assert!(land_gate_local(&input).is_empty());
        assert!(card_check_local(&input).is_empty());
        // `project_key` is None outside a git repository, so no slot record can match (D-6).
        assert!(slot_stalled(&input).is_empty());
    }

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
