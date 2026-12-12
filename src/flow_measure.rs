//! `moai flow-measure` (SPEC-20261125-flow-measure): how long the stages of the card flow took,
//! read and never written. The stages come from the ledger; the parts of each landing
//! (SPEC-20261129-flow-measure-landing-parts) also read git, the summary logs `card
//! land-batch` leaves and the time record beside each (SPEC-20261129-landing-check-times). A part
//! with no source says why instead of carrying a number.
//!
//! A window also counts the check receipts of the clone by the step that failed: the
//! `target/check-affected-*/summary.txt` files of every worktree git lists now, each placed in the
//! window by its own modification time. A removed worktree took its files with it, and nothing in a
//! file tells a receipt from any other bare or `--card` run of `check affected`; a `--lane` run
//! says so in its line and is counted apart. A link is not followed and only a small regular file
//! of one line is read.
//!
//! The definitions are those of the workflow audit report. A submit is the newest hand-back note
//! (`LANE-READY-INTEGRATION`, `REPAIRED` or `READY `, judged by [`marker_of_line`], not written by
//! the leader and not a decision) at or before the verdict; a verdict is a `card.verdict` event
//! that says `pass`, its actor being the auditor session; done is the `card.finish` event; the
//! return is the moment the reservation left `held`.
//!
//! The one way it reads: open the ledger read-only with a short wait, run the statements below
//! inside one read transaction, close it, and only then compute. An open read transaction holds a
//! writer's commit for as long as it lives, so nothing is sorted or rendered while it is open.
//! Git, the batch logs and the summary files are read after that, into plain rows too. [`compute`]
//! is a function of plain rows, so its edges are tested without a ledger.

use crate::card::input::{self, CardRef};
use crate::card::ready_receipt::{marker_of_line, SUMMARY_FILE};
use crate::ledger::{self, LedgerError};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

type Result<T> = std::result::Result<T, String>;

/// How long the read connection waits for a writer before it answers `ledger busy`.
pub const WAIT: Duration = Duration::from_millis(250);
/// The longest window, in hours (ten years).
pub const MAX_HOURS: i64 = 24 * 365 * 10;

/// The events the measure reads. `event` has no `card_id` index, so one read filters by kind; only
/// the payloads of a verdict and of the two landing events are read.
const EVENTS_SQL: &str = "SELECT event_id, at, actor, card_id, kind, \
        CASE WHEN kind IN ('card.verdict', 'card.landed', 'card.land_started') THEN payload END \
    FROM event \
    WHERE kind IN ('card.add', 'card.landed', 'card.land_started', 'card.finish', 'card.verdict') \
    ORDER BY event_id";

/// The notes the measure reads: hand-back notes and blocks, by the start of the body (a superset:
/// the Rust side judges the first line again). Only the first line leaves the database.
const NOTES_SQL: &str = "SELECT card_id, note_id, kind, author, created_at, \
        substr(CASE WHEN instr(body, char(10)) > 0 \
                    THEN substr(body, 1, instr(body, char(10)) - 1) \
                    ELSE body END, 1, 2000) \
    FROM card_note \
    WHERE body LIKE 'LANE-READY-INTEGRATION%' OR body LIKE 'REPAIRED%' \
       OR body LIKE 'READY %' OR body LIKE 'LANE-BLOCKED%' \
    ORDER BY note_id";

const RESERVATIONS_SQL: &str = "SELECT card_id, generation, status, acquired_at, updated_at \
    FROM reservation ORDER BY card_id, generation";

/// What the command was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub cards: Vec<i64>,
    pub hours: Option<i64>,
    pub now: Option<i64>,
}

/// Reads the arguments: card names (`C-<number>`), an optional window and an optional end time.
pub fn parse_request(cards: &[String], hours: Option<&str>, now: Option<i64>) -> Result<Request> {
    let mut named: Vec<i64> = Vec::new();
    for text in cards {
        match input::parse_ref(text) {
            Ok(CardRef::Id(n)) => {
                if !named.contains(&n) {
                    named.push(n);
                }
            }
            _ => {
                return Err(format!(
                "flow-measure refused: the card name `{text}` is not valid; write it as C-<number>"
            ))
            }
        }
    }
    let hours = match hours {
        None => None,
        Some(text) => {
            let n = text
                .parse::<i64>()
                .ok()
                .filter(|n| (1..=MAX_HOURS).contains(n));
            match n {
                Some(n) => Some(n),
                None => {
                    return Err(format!(
                    "flow-measure refused: --hours must be a whole number from 1 to {MAX_HOURS}, \
                         not `{text}`"
                ))
                }
            }
        }
    };
    if named.is_empty() && hours.is_none() {
        return Err(
            "flow-measure refused: give a card name (C-<number>) or --hours <N>, or both"
                .to_string(),
        );
    }
    Ok(Request {
        cards: named,
        hours,
        now,
    })
}

#[derive(Debug, Clone)]
struct Verdict {
    id: i64,
    at: i64,
    actor: String,
    card: i64,
    pass: bool,
    head: Option<String>,
}

#[derive(Debug, Clone)]
struct Stamp {
    card: i64,
    at: i64,
}

/// A `card.landed` or `card.land_started` event; `head` is the commit that landed or was about
/// to.
#[derive(Debug, Clone)]
struct Landing {
    card: i64,
    at: i64,
    head: Option<String>,
}

#[derive(Debug, Clone)]
struct Submit {
    card: i64,
    note_id: i64,
    at: i64,
}

#[derive(Debug, Clone)]
struct Block {
    at: i64,
    kind: String,
}

#[derive(Debug, Clone)]
struct Reservation {
    card: i64,
    generation: i64,
    status: String,
    acquired: i64,
    updated: i64,
}

/// The rows the measure works from.
#[derive(Debug, Default)]
struct Data {
    added: Vec<i64>,
    landed: Vec<Landing>,
    started: Vec<Landing>,
    finished: Vec<Stamp>,
    verdicts: Vec<Verdict>,
    unreadable_verdicts: usize,
    submits: Vec<Submit>,
    blocks: Vec<Block>,
    reservations: Vec<Reservation>,
    cards: BTreeMap<i64, String>,
}

/// `flow-measure`. Reads only; a project without a ledger answers `ledger: "absent"` with empty
/// lists (exit 0) and nothing is created.
pub fn measure(project: &Path, home: &Path, request: &Request) -> Result<Value> {
    let id = ledger::command::project_id_of(project)?;
    let (clock, data) = match ledger::open::open_read_only_within(home, &id, WAIT) {
        Ok(ledger) => {
            let (clock, data) = read(&ledger)?;
            (clock, Some(data))
        }
        Err(LedgerError::Absent) => (system_clock(), None),
        Err(other) => return Err(other.to_string()),
    };
    let now = request.now.unwrap_or(clock);
    let present = data.is_some();
    let mut data = data.unwrap_or_default();
    data.landed.sort_by_key(|l| l.at);
    if present {
        for card in &request.cards {
            if !data.cards.contains_key(card) {
                return Err(format!(
                    "flow-measure refused: card not found: there is no {}",
                    input::card_name(*card)
                ));
            }
        }
    }
    let outside = read_outside(project, &data, request, now);
    let receipts = request.hours.map(|_| read_receipts(project));
    let mut answer = compute(&data, &outside, receipts.as_ref(), request, now)?;
    answer["project_id"] = json!(id);
    answer["ledger"] = json!(if present { "present" } else { "absent" });
    Ok(answer)
}

fn system_clock() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The statements, one read transaction, no rendering while it is open.
fn read(ledger: &ledger::ReadLedger) -> Result<(i64, Data)> {
    let db = |e: rusqlite::Error| LedgerError::from(e).to_string();
    let tx = ledger.conn().unchecked_transaction().map_err(db)?;
    let now: i64 = tx
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(db)?;
    let mut data = Data::default();

    let mut stmt = tx.prepare("SELECT card_id, state FROM card").map_err(db)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(db)?;
    for row in rows {
        let (id, state) = row.map_err(db)?;
        data.cards.insert(id, state);
    }
    drop(stmt);

    let mut stmt = tx.prepare(EVENTS_SQL).map_err(db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(db)?;
    for row in rows {
        let (id, at, actor, card, kind, payload) = row.map_err(db)?;
        match (kind.as_str(), card) {
            ("card.add", _) => data.added.push(at),
            ("card.landed", Some(card)) => data.landed.push(Landing {
                card,
                at,
                head: head_of_payload(payload.as_deref()),
            }),
            ("card.land_started", Some(card)) => data.started.push(Landing {
                card,
                at,
                head: head_of_payload(payload.as_deref()),
            }),
            ("card.finish", Some(card)) => data.finished.push(Stamp { card, at }),
            ("card.verdict", Some(card)) => match verdict_of(payload.as_deref()) {
                Some((pass, head)) => data.verdicts.push(Verdict {
                    id,
                    at,
                    actor,
                    card,
                    pass,
                    head,
                }),
                None => data.unreadable_verdicts += 1,
            },
            _ => {}
        }
    }
    drop(stmt);

    let mut stmt = tx.prepare(NOTES_SQL).map_err(db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .map_err(db)?;
    for row in rows {
        let (card, note_id, kind, author, at, line) = row.map_err(db)?;
        if line.starts_with("LANE-BLOCKED") {
            data.blocks.push(Block {
                at,
                kind: block_kind(&line),
            });
        } else if marker_of_line(&line).is_some()
            && kind != "decision"
            && !author.starts_with("leader")
        {
            data.submits.push(Submit { card, note_id, at });
        }
    }
    drop(stmt);

    let mut stmt = tx.prepare(RESERVATIONS_SQL).map_err(db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Reservation {
                card: r.get(0)?,
                generation: r.get(1)?,
                status: r.get(2)?,
                acquired: r.get(3)?,
                updated: r.get(4)?,
            })
        })
        .map_err(db)?;
    for row in rows {
        data.reservations.push(row.map_err(db)?);
    }
    drop(stmt);
    drop(tx);
    Ok((now, data))
}

/// `(pass, head)` of a verdict payload; `None` when it does not read.
fn verdict_of(payload: Option<&str>) -> Option<(bool, Option<String>)> {
    let v: Value = serde_json::from_str(payload?).ok()?;
    let pass = match v.get("verdict")?.as_str()? {
        "pass" => true,
        "fail" => false,
        _ => return None,
    };
    let head = v.get("head").and_then(Value::as_str).map(str::to_string);
    Some((pass, head))
}

/// The `head` of a landing payload.
fn head_of_payload(payload: Option<&str>) -> Option<String> {
    let v: Value = serde_json::from_str(payload?).ok()?;
    v.get("head").and_then(Value::as_str).map(str::to_string)
}

/// What git and the batch logs say about one landing: each side is a time, or the reason there
/// is none.
#[derive(Debug, Clone)]
struct Outside {
    /// The committer time of the join commit that landed.
    joined_at: Result<i64>,
    /// Each passing batch log that covers the landed head.
    check_ends: Result<Vec<CheckEnd>>,
    /// When the push that brought the head to the remote ran, as [`push_time`] reads it.
    pushed_at: Result<i64>,
}

impl Outside {
    fn unread(why: &str) -> Self {
        Outside {
            joined_at: Err(why.to_string()),
            check_ends: Err(why.to_string()),
            pushed_at: Err(why.to_string()),
        }
    }
}

/// One read-only git call with the scrubbed environment; `Err` carries git's first error line.
fn git(project: &Path, args: &[&str]) -> Result<String> {
    // `MOAI_GIT_BIN` names the git program for a runner whose child carries no `PATH`.
    let program = std::env::var("MOAI_GIT_BIN").unwrap_or_else(|_| "git".to_string());
    let mut cmd = Command::new(program);
    crate::identity::scrub_git_env(&mut cmd);
    let out = cmd
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(project)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git could not run: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let why = stderr
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default();
    Err(format!("git {} failed: {}", args[0], why.trim()))
}

fn short_sha(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

/// The primary checkout of the clone: the first entry of `git worktree list`.
fn primary_checkout(project: &Path) -> Result<PathBuf> {
    git(project, &["worktree", "list", "--porcelain"])?
        .lines()
        .find_map(|l| l.strip_prefix("worktree "))
        .map(PathBuf::from)
        .ok_or_else(|| "git names no primary checkout".to_string())
}

/// One passing batch log: when it was written and what the time record beside it says.
#[derive(Debug, Clone)]
struct CheckEnd {
    at: i64,
    /// The modification time at full precision and the path: they pick among logs of one second,
    /// whatever order the folder lists them in.
    written: SystemTime,
    path: PathBuf,
    slot_wait: Result<i64>,
    test: Result<i64>,
}

/// The most bytes a time record may have; `card land-batch` writes under a hundred.
const MAX_RECORD_BYTES: u64 = 4096;
const NO_RECORD: &str =
    "not recorded: there is no time record beside the batch log; the time is inside `check`";
const BAD_RECORD: &str =
    "not recorded: the time record beside the batch log cannot be read; the time is inside `check`";
const NOT_MEASURED: &str =
    "not recorded: the check did not measure it (null in the time record); the time is inside \
     `check`";
const OLD_RECORD: &str =
    "not recorded: the time record is older than its batch log; the time is inside `check`";

/// The time record of the log written at `log_written`: the file of the same stem. A link, a FIFO
/// or an oversized file is not opened; a record older than its log is of an earlier run.
fn time_record(log: &Path, log_written: SystemTime) -> Result<Value> {
    let path = log.with_extension("times.json");
    let bad = |_| BAD_RECORD.to_string();
    let meta = std::fs::symlink_metadata(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => NO_RECORD.to_string(),
        _ => BAD_RECORD.to_string(),
    })?;
    if !meta.is_file() || meta.len() > MAX_RECORD_BYTES {
        return Err(BAD_RECORD.to_string());
    }
    if meta.modified().map_err(bad)? < log_written {
        return Err(OLD_RECORD.to_string());
    }
    let text = std::fs::read_to_string(&path).map_err(bad)?;
    serde_json::from_str(&text).map_err(|_| BAD_RECORD.to_string())
}

/// The whole seconds `key` of a time record holds, or why there is no number.
fn recorded_seconds(record: &Result<Value>, key: &str) -> Result<i64> {
    match record.as_ref().map_err(Clone::clone)?.get(key) {
        Some(Value::Null) => Err(NOT_MEASURED.to_string()),
        value => value
            .and_then(Value::as_u64)
            .and_then(|n| i64::try_from(n).ok())
            .ok_or_else(|| BAD_RECORD.to_string()),
    }
}

/// `(base, head, written)` of a summary line of a passing run.
fn passing_log(path: &Path) -> Option<(String, String, SystemTime)> {
    if path.extension().and_then(|e| e.to_str()) != Some("log") {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.lines().find(|l| l.starts_with("check-affected "))?;
    let word = |key: &str| line.split_whitespace().find_map(|w| w.strip_prefix(key));
    if word("result=") != Some("PASS") {
        return None;
    }
    let sha = |key: &str| {
        word(key)
            .filter(|s| s.len() >= 7 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_string)
    };
    let written = std::fs::metadata(path).ok()?.modified().ok()?;
    Some((sha("base=")?, sha("head=")?, written))
}

/// Which commits each passing batch log covers (the first-parent chain from its head down to its
/// base), with when it was written and its time record.
fn batch_logs(project: &Path) -> Result<HashMap<String, Vec<CheckEnd>>> {
    let dir = primary_checkout(project)?.join("target/land-batch");
    let mut covered: HashMap<String, Vec<CheckEnd>> = HashMap::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(covered);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some((base, head, written)) = passing_log(&path) else {
            continue;
        };
        let since_epoch = written.duration_since(std::time::UNIX_EPOCH);
        let Some(at) = since_epoch
            .ok()
            .and_then(|d| i64::try_from(d.as_secs()).ok())
        else {
            continue;
        };
        // A log whose commits git no longer knows covers nothing.
        let range = format!("{base}..{head}");
        let Ok(list) = git(project, &["rev-list", "--first-parent", &range, "--"]) else {
            continue;
        };
        let record = time_record(&path, written);
        let end = CheckEnd {
            at,
            written,
            path: path.clone(),
            slot_wait: recorded_seconds(&record, "slot_wait_sec"),
            test: recorded_seconds(&record, "test_step_sec"),
        };
        for commit in list.lines() {
            covered
                .entry(commit.to_string())
                .or_default()
                .push(end.clone());
        }
    }
    Ok(covered)
}

/// One reflog entry of a remote-tracking ref.
#[derive(Debug)]
struct RefEntry {
    at: i64,
    sha: String,
    pushed: bool,
}

/// The reflogs of the integration branch's remote-tracking refs, each oldest first.
struct RemoteLogs {
    branch: String,
    refs: Vec<Vec<RefEntry>>,
}

fn remote_logs(project: &Path) -> Result<RemoteLogs> {
    let branch = crate::card::landed::integration_branch(project)?;
    let pattern = format!("refs/remotes/*/{branch}");
    let names = git(project, &["for-each-ref", "--format=%(refname)", &pattern])?;
    let mut refs = Vec::new();
    for name in names.lines() {
        let log = git(
            project,
            &[
                "log",
                "-g",
                "--date=unix",
                "--format=%H%x09%gd%x09%gs",
                name,
                "--",
            ],
        )?;
        let mut entries: Vec<RefEntry> = log
            .lines()
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let sha = fields.next()?.to_string();
                let (_, time) = fields.next()?.split_once("@{")?;
                let at = time.trim_end_matches('}').parse().ok()?;
                let pushed = fields.next() == Some("update by push");
                Some(RefEntry { at, sha, pushed })
            })
            .collect();
        entries.reverse();
        refs.push(entries);
    }
    Ok(RemoteLogs { branch, refs })
}

/// The committer time of `head` when it is a join of the audited head onto a tip.
fn join_time(project: &Path, head: &str, audited: Option<&str>) -> Result<i64> {
    let line = git(project, &["log", "-1", "--format=%ct %P", head, "--"])?;
    let mut words = line.split_whitespace();
    let at = words.next().and_then(|w| w.parse::<i64>().ok());
    let parents: Vec<&str> = words.collect();
    let Some(audited) = audited else {
        return Err("no pass verdict before the landing names an audited head".to_string());
    };
    match (at, parents.as_slice()) {
        (Some(at), [_, second]) if *second == audited => Ok(at),
        _ => Err(format!(
            "no join commit: {} is not a join of the audited head",
            short_sha(head)
        )),
    }
}

/// The time of the push that brought `head` to a remote-tracking ref. The first entry since the
/// landing that holds the head counts only when it is a push and the entry before it does not hold
/// the head; otherwise the time of the push is unknown, and a later push is not it.
fn push_time(project: &Path, logs: &Result<RemoteLogs>, head: &str, landed_at: i64) -> Result<i64> {
    let logs = logs.as_ref().map_err(Clone::clone)?;
    let holds = |e: &RefEntry| git(project, &["merge-base", "--is-ancestor", head, &e.sha]).is_ok();
    logs.refs
        .iter()
        .filter_map(|entries| {
            let i = entries.iter().position(|e| e.at >= landed_at && holds(e))?;
            let before = &entries[i.checked_sub(1)?];
            (entries[i].pushed && !holds(before)).then_some(entries[i].at)
        })
        .min()
        .ok_or_else(|| {
            format!(
                "no `update by push` is seen bringing the head to a remote-tracking `{}` since \
                 the landing",
                logs.branch
            )
        })
}

/// The positions in `data.landed` the request reports.
fn wanted_landings(data: &Data, request: &Request, now: i64) -> BTreeSet<usize> {
    let since = request
        .hours
        .map(|h| now.saturating_sub(h.saturating_mul(3600)));
    data.landed
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            request.cards.contains(&l.card) || since.is_some_and(|s| l.at >= s && l.at <= now)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Reads git and the batch logs for the wanted landings. Runs with no ledger transaction open.
fn read_outside(
    project: &Path,
    data: &Data,
    request: &Request,
    now: i64,
) -> HashMap<usize, Outside> {
    let wanted = wanted_landings(data, request, now);
    let mut outside = HashMap::new();
    if wanted.is_empty() {
        return outside;
    }
    if let Err(why) = git(project, &["rev-parse", "--git-dir"]) {
        for i in wanted {
            outside.insert(i, Outside::unread(&why));
        }
        return outside;
    }
    let index = Index::new(data);
    let logs = batch_logs(project);
    let remotes = remote_logs(project);
    for i in wanted {
        let landing = &data.landed[i];
        let one = match landing.head.as_deref() {
            Some(head) if crate::gate::is_full_sha(head) => {
                let audited = index
                    .pass_before(landing.card, landing.at)
                    .and_then(|p| p.head.as_deref());
                Outside {
                    joined_at: join_time(project, head, audited),
                    check_ends: logs.as_ref().map_err(Clone::clone).and_then(|l| {
                        match l.get(head) {
                            Some(ends) => Ok(ends.clone()),
                            None => Err("no passing batch log covers the head".to_string()),
                        }
                    }),
                    pushed_at: push_time(project, &remotes, head, landing.at),
                }
            }
            _ => Outside::unread("the landing names no head"),
        };
        outside.insert(i, one);
    }
    outside
}

/// What one `check affected` summary line says.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ReceiptLine {
    /// A `--lane` run, which is no receipt.
    Lane,
    Pass,
    /// A failed run, with the steps whose exit code is not zero.
    Fail(BTreeSet<String>),
    /// Any other last word, for example `result=not_run`.
    Other,
}

/// Reads the text of one `summary.txt`; `None` when it is not one line whose first word is
/// `check-affected`. A step failed when its word is `<label>=<integer other than 0>`.
fn receipt_line(text: &str) -> Option<ReceiptLine> {
    let line = text.strip_suffix('\n').unwrap_or(text);
    if line.contains('\n') {
        return None;
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.first() != Some(&"check-affected") {
        return None;
    }
    if words.contains(&"selection=lane") {
        return Some(ReceiptLine::Lane);
    }
    Some(match words.last().copied() {
        Some("result=PASS") => ReceiptLine::Pass,
        Some("result=FAIL") => ReceiptLine::Fail(
            words
                .iter()
                .filter_map(|word| word.split_once('='))
                .filter(|(key, value)| {
                    !key.is_empty()
                        && !crate::check_affected::NOT_STEP_WORDS.contains(key)
                        && value.parse::<i64>().is_ok_and(|code| code != 0)
                })
                .map(|(key, _)| key.to_string())
                .collect(),
        ),
        _ => ReceiptLine::Other,
    })
}

/// The most bytes a `summary.txt` may have to be read; it holds one line.
const MAX_SUMMARY_BYTES: u64 = 4096;

/// One `summary.txt` of a check folder.
#[derive(Debug)]
struct SummaryFile {
    /// Its own modification time in whole unix seconds; `None` when it cannot be asked for.
    at: Option<i64>,
    /// What it says; `None` when it is not read.
    line: Option<ReceiptLine>,
}

/// The summary files of the clone: how many worktrees git lists, and what their folders hold.
#[derive(Debug)]
struct Receipts {
    worktrees: usize,
    files: Vec<SummaryFile>,
}

/// The summary file of a check folder, or `None` when there is none. A link, a FIFO or an
/// oversized file is not opened.
fn summary_file(folder: &Path) -> Option<SummaryFile> {
    let path = folder.join(SUMMARY_FILE);
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => {
            return Some(SummaryFile {
                at: None,
                line: None,
            })
        }
    };
    let line = (meta.is_file() && meta.len() <= MAX_SUMMARY_BYTES)
        .then(|| std::fs::read_to_string(&path).ok())
        .flatten()
        .and_then(|text| receipt_line(&text));
    let at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok());
    Some(SummaryFile { at, line })
}

/// The summary files of one worktree: those of the `check-affected-*` folders of its `target/`.
/// Neither `target` nor such a folder is followed when it is a link.
fn worktree_summaries(worktree: &Path) -> Vec<SummaryFile> {
    let target = worktree.join("target");
    if !std::fs::symlink_metadata(&target).is_ok_and(|m| m.is_dir()) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(&target) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("check-affected-")
        })
        // The type of a folder entry is that of the entry, not of what a link names.
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| summary_file(&e.path()))
        .collect()
}

/// Reads the summary files of every worktree git lists for the project, the primary checkout
/// included. `Err` says why git could not list them.
fn read_receipts(project: &Path) -> Result<Receipts> {
    let list = git(project, &["worktree", "list", "--porcelain"])?;
    let worktrees: Vec<&Path> = list
        .lines()
        .filter_map(|l| l.strip_prefix("worktree "))
        .map(Path::new)
        .collect();
    Ok(Receipts {
        worktrees: worktrees.len(),
        files: worktrees
            .iter()
            .flat_map(|w| worktree_summaries(w))
            .collect(),
    })
}

/// `window.receipts`: the summary files whose own time lies in the window, counted. One whose time
/// cannot be asked for cannot be placed and is `unreadable` in every window.
fn receipts_report(receipts: &Result<Receipts>, since: i64, now: i64) -> Value {
    let receipts = match receipts {
        Ok(receipts) => receipts,
        Err(why) => return json!({"not_read": why}),
    };
    let (mut pass, mut fail, mut other, mut lane_runs, mut unreadable) = (0usize, 0, 0, 0, 0);
    let mut failed_steps: BTreeMap<&str, usize> = BTreeMap::new();
    for file in &receipts.files {
        if file.at.is_some_and(|at| at < since || at > now) {
            continue;
        }
        match file.at.and(file.line.as_ref()) {
            None => unreadable += 1,
            Some(ReceiptLine::Lane) => lane_runs += 1,
            Some(ReceiptLine::Pass) => pass += 1,
            Some(ReceiptLine::Other) => other += 1,
            Some(ReceiptLine::Fail(steps)) => {
                fail += 1;
                for step in steps {
                    *failed_steps.entry(step.as_str()).or_default() += 1;
                }
            }
        }
    }
    json!({
        "worktrees": receipts.worktrees,
        "read": pass + fail + other,
        "pass": pass,
        "fail": fail,
        "other": other,
        "lane_runs": lane_runs,
        "unreadable": unreadable,
        "failed_steps": failed_steps,
    })
}

/// The table lines of `window.receipts`.
fn receipt_table(r: &Value) -> Vec<String> {
    if let Some(why) = r["not_read"].as_str() {
        return vec![format!("receipts not read: {why}")];
    }
    let steps: Vec<String> = r["failed_steps"]
        .as_object()
        .map(|o| o.iter().map(|(k, n)| format!("{k} {n}")).collect())
        .unwrap_or_default();
    let steps = if steps.is_empty() {
        "none".to_string()
    } else {
        steps.join(", ")
    };
    vec![
        format!(
            "receipts  read {} · PASS {} · FAIL {} · other {} · lane runs {} · unreadable {} \
             (summary files of the worktrees that exist now)",
            r["read"], r["pass"], r["fail"], r["other"], r["lane_runs"], r["unreadable"]
        ),
        format!("receipt failed steps  {steps}"),
    ]
}

/// The `kind=<word>` of a `LANE-BLOCKED` line, or `unspecified`.
fn block_kind(line: &str) -> String {
    let word = line
        .split_whitespace()
        .find_map(|w| w.strip_prefix("kind="))
        .map(|w| {
            w.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect::<String>()
        })
        .unwrap_or_default();
    if word.is_empty() {
        "unspecified".to_string()
    } else {
        word
    }
}

/// The value at nearest rank `ceil(p * n / 100)` of an ascending list; `None` for no sample.
fn nearest_rank(sorted: &[i64], percent: usize) -> Option<i64> {
    let n = sorted.len();
    if n == 0 {
        return None;
    }
    let rank = (percent * n).div_ceil(100).max(1);
    sorted.get(rank - 1).copied()
}

/// `{n, p50_sec, p90_sec}` and, when `raw`, the ascending raw values.
fn summary(values: &[i64], raw: bool) -> Value {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mut out = json!({
        "n": sorted.len(),
        "p50_sec": nearest_rank(&sorted, 50),
        "p90_sec": nearest_rank(&sorted, 90),
    });
    if raw {
        out["values_sec"] = json!(sorted);
    }
    out
}

/// The rows grouped by card, each group in time order.
struct Index<'a> {
    submits: HashMap<i64, Vec<&'a Submit>>,
    verdicts: HashMap<i64, Vec<&'a Verdict>>,
    passes: HashMap<i64, Vec<&'a Verdict>>,
    finishes: HashMap<i64, Vec<&'a Stamp>>,
    reservations: HashMap<i64, Vec<&'a Reservation>>,
}

impl<'a> Index<'a> {
    fn new(data: &'a Data) -> Self {
        let mut submits: Vec<&Submit> = data.submits.iter().collect();
        submits.sort_by_key(|s| (s.at, s.note_id));
        let mut verdicts: Vec<&Verdict> = data.verdicts.iter().collect();
        verdicts.sort_by_key(|v| (v.at, v.id));
        let mut finishes: Vec<&Stamp> = data.finished.iter().collect();
        finishes.sort_by_key(|s| s.at);
        let mut index = Index {
            submits: HashMap::new(),
            verdicts: HashMap::new(),
            passes: HashMap::new(),
            finishes: HashMap::new(),
            reservations: HashMap::new(),
        };
        for s in submits {
            index.submits.entry(s.card).or_default().push(s);
        }
        for v in verdicts {
            index.verdicts.entry(v.card).or_default().push(v);
            if v.pass {
                index.passes.entry(v.card).or_default().push(v);
            }
        }
        for f in finishes {
            index.finishes.entry(f.card).or_default().push(f);
        }
        for r in &data.reservations {
            index.reservations.entry(r.card).or_default().push(r);
        }
        for list in index.reservations.values_mut() {
            list.sort_by_key(|r| r.generation);
        }
        index
    }

    /// The newest hand-back note of a card at or before `at`.
    fn submit_before(&self, card: i64, at: i64) -> Option<&'a Submit> {
        newest_at_or_before(self.submits.get(&card)?, at, |s| s.at)
    }

    /// The newest `pass` verdict of a card at or before `at`.
    fn pass_before(&self, card: i64, at: i64) -> Option<&'a Verdict> {
        newest_at_or_before(self.passes.get(&card)?, at, |v| v.at)
    }
}

fn newest_at_or_before<'a, T>(
    sorted: &[&'a T],
    at: i64,
    at_of: impl Fn(&T) -> i64,
) -> Option<&'a T> {
    let upto = sorted.partition_point(|x| at_of(x) <= at);
    upto.checked_sub(1).map(|i| sorted[i])
}

/// The seconds between two ends, when both are observed.
fn span(from: Option<i64>, to: Option<i64>) -> Option<i64> {
    match (from, to) {
        (Some(a), Some(b)) => Some(b - a),
        _ => None,
    }
}

/// One card, by the definitions of the module.
fn card_report(data: &Data, index: &Index<'_>, card: i64) -> Value {
    let pass = index.passes.get(&card).and_then(|p| p.last()).copied();
    let submit = pass.and_then(|p| index.submit_before(card, p.at));
    let done = pass.and_then(|p| {
        index
            .finishes
            .get(&card)?
            .iter()
            .find(|f| f.at >= p.at)
            .copied()
    });
    let fail_count = index
        .verdicts
        .get(&card)
        .map_or(0, |v| v.iter().filter(|v| !v.pass).count());
    let reservation = index
        .reservations
        .get(&card)
        .and_then(|r| r.last())
        .map(|r| {
            let left = matches!(r.status.as_str(), "released" | "reclaimed").then_some(r.updated);
            json!({"generation": r.generation, "status": r.status, "left_held_at": left})
        });
    json!({
        "card": input::card_name(card),
        "state": data.cards.get(&card),
        "submit_note": submit.map(|s| s.note_id),
        "submit_at": submit.map(|s| s.at),
        "verdict_at": pass.map(|p| p.at),
        "done_at": done.map(|d| d.at),
        "submit_to_verdict_sec": span(submit.map(|s| s.at), pass.map(|p| p.at)),
        "pass_to_done_sec": span(pass.map(|p| p.at), done.map(|d| d.at)),
        "fail_count": fail_count,
        "auditor": pass.map(|p| p.actor.as_str()),
        "head": pass.and_then(|p| p.head.as_deref()),
        "reservation": reservation,
    })
}

/// The window: events counted apart, the stage summaries, the first verdicts and the blocks.
fn window_report(data: &Data, index: &Index<'_>, hours: i64, now: i64) -> Value {
    let since = now.saturating_sub(hours.saturating_mul(3600));
    let inside = |at: i64| at >= since && at <= now;

    let mut take_to_submit: Vec<i64> = Vec::new();
    for list in index.reservations.values() {
        for (i, r) in list.iter().enumerate() {
            let until = list.get(i + 1).map_or(i64::MAX, |next| next.acquired);
            let first = index
                .submits
                .get(&r.card)
                .and_then(|s| s.iter().find(|s| s.at >= r.acquired && s.at < until));
            if let Some(s) = first.filter(|s| inside(s.at)) {
                take_to_submit.push(s.at - r.acquired);
            }
        }
    }
    let submit_to_verdict: Vec<i64> = data
        .verdicts
        .iter()
        .filter(|v| inside(v.at))
        .filter_map(|v| index.submit_before(v.card, v.at).map(|s| v.at - s.at))
        .collect();
    let pass_to_landed: Vec<i64> = data
        .landed
        .iter()
        .filter(|l| inside(l.at))
        .filter_map(|l| index.pass_before(l.card, l.at).map(|p| l.at - p.at))
        .collect();
    let pass_to_done: Vec<i64> = data
        .finished
        .iter()
        .filter(|f| inside(f.at))
        .filter_map(|f| index.pass_before(f.card, f.at).map(|p| f.at - p.at))
        .collect();

    let mut first_n = 0usize;
    let mut first_fail = 0usize;
    for list in index.verdicts.values() {
        if let Some(first) = list.first().filter(|v| inside(v.at)) {
            first_n += 1;
            if !first.pass {
                first_fail += 1;
            }
        }
    }
    let fail_rate = (first_n > 0).then(|| {
        let share = first_fail as f64 / first_n as f64;
        (share * 100.0).round() / 100.0
    });

    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut total = 0usize;
    for b in data.blocks.iter().filter(|b| inside(b.at)) {
        *kinds.entry(b.kind.as_str()).or_default() += 1;
        total += 1;
    }
    let kinds: Map<String, Value> = kinds
        .into_iter()
        .map(|(k, n)| (k.to_string(), json!(n)))
        .collect();

    json!({
        "hours": hours, "since": since, "until": now,
        "issued": data.added.iter().filter(|a| inside(**a)).count(),
        "landed": data.landed.iter().filter(|l| inside(l.at)).count(),
        "finished": data.finished.iter().filter(|f| inside(f.at)).count(),
        "stages": {
            "take_to_submit": summary(&take_to_submit, false),
            "submit_to_verdict": summary(&submit_to_verdict, false),
            "pass_to_landed": summary(&pass_to_landed, false),
            "pass_to_done": summary(&pass_to_done, false),
        },
        "first_verdict": {"n": first_n, "fail": first_fail, "fail_rate": fail_rate},
        "lane_blocked": {"total": total, "kinds": kinds},
    })
}

/// The parts of a landing, in the order they happen; `slot_wait` and `test` lie inside `check`.
const PARTS: [&str; 7] = [
    "join",
    "slot_wait",
    "check",
    "test",
    "preflight",
    "ledger_write",
    "push",
];
/// The fewest samples a part needs before it gets a percentile.
pub const MIN_SAMPLES: usize = 5;
const NO_START: &str = "no card.land_started event for the landing";

/// The seconds from one end to the other, or why there is no number. Never a made-up zero.
fn part(from: Result<i64>, to: Result<i64>) -> Value {
    match (from, to) {
        (Ok(a), Ok(b)) if b >= a => json!({"sec": b - a}),
        (Ok(_), Ok(_)) => unread("its ends are out of order"),
        (Err(why), _) | (_, Err(why)) => unread(&why),
    }
}

fn unread(why: &str) -> Value {
    json!({"sec": Value::Null, "not_read": why})
}

/// One landing split into its parts.
fn landing_row(data: &Data, index: &Index<'_>, landing: &Landing, outside: &Outside) -> Value {
    let pass = index
        .pass_before(landing.card, landing.at)
        .map(|p| p.at)
        .ok_or_else(|| "no pass verdict before the landing".to_string());
    let started = data
        .started
        .iter()
        .filter(|s| s.card == landing.card && s.head == landing.head && s.at <= landing.at)
        .map(|s| s.at)
        .max()
        .ok_or_else(|| NO_START.to_string());
    // The end of the check is the newest passing log written before the landing began; its time
    // record, and no other, gives `slot_wait` and `test`.
    let latest = *started.as_ref().unwrap_or(&landing.at);
    let chosen = outside.check_ends.as_ref().map_err(Clone::clone);
    let chosen = chosen.and_then(|ends| {
        ends.iter()
            .filter(|end| end.at <= latest)
            .max_by_key(|end| (end.written, &end.path))
            .ok_or_else(|| {
                "its ends are out of order: the batch log is newer than the landing".to_string()
            })
    });
    let recorded = |value: fn(&CheckEnd) -> &Result<i64>| match &chosen {
        Ok(end) => match value(end) {
            Ok(sec) => json!({"sec": sec}),
            Err(why) => unread(why),
        },
        Err(why) => unread(&format!(
            "not recorded: no batch log to read a time record beside ({why}); the time is inside \
             `check`"
        )),
    };
    let check_end = chosen.as_ref().map(|end| end.at).map_err(Clone::clone);
    let joined = outside.joined_at.clone();
    let parts = json!({
        "join": part(pass.clone(), joined.clone()),
        "slot_wait": recorded(|end| &end.slot_wait),
        "check": part(joined, check_end.clone()),
        "test": recorded(|end| &end.test),
        "preflight": part(check_end, started.clone()),
        "ledger_write": part(started, Ok(landing.at)),
        "push": part(Ok(landing.at), outside.pushed_at.clone()),
    });
    json!({
        "card": input::card_name(landing.card),
        "head": landing.head,
        "landed_at": landing.at,
        "pass_to_landed_sec": pass.ok().map(|p| landing.at - p),
        "parts": parts,
    })
}

/// `{n, p50_sec, p90_sec}` of one part; below [`MIN_SAMPLES`] it says so instead of a number.
fn part_summary(landings: &[Value], name: &str) -> Value {
    let mut sorted: Vec<i64> = landings
        .iter()
        .filter_map(|l| l["parts"][name]["sec"].as_i64())
        .collect();
    sorted.sort_unstable();
    let n = sorted.len();
    if n < MIN_SAMPLES {
        return json!({
            "n": n,
            "p50_sec": Value::Null,
            "p90_sec": Value::Null,
            "too_few": format!("{n} of the {MIN_SAMPLES} samples a percentile needs"),
        });
    }
    summary(&sorted, false)
}

fn seconds(v: &Value) -> String {
    v.as_i64()
        .map_or_else(|| "-".to_string(), |s| format!("{s} s"))
}

fn landing_line(l: &Value) -> String {
    let parts: Vec<String> = PARTS
        .iter()
        .map(|p| format!("{p} {}", seconds(&l["parts"][*p]["sec"])))
        .collect();
    format!(
        "{} {}  {}",
        short(&l["card"], 12),
        short(&l["head"], 12),
        parts.join(" · ")
    )
}

fn part_line(name: &str, s: &Value) -> String {
    match s["too_few"].as_str() {
        Some(why) => format!("part {name}  n={}  too few samples: {why}", s["n"]),
        None => format!(
            "part {name}  n={}  P50 {}  P90 {}",
            s["n"],
            seconds(&s["p50_sec"]),
            seconds(&s["p90_sec"])
        ),
    }
}

/// The answer for plain rows: the named cards and the window, and the table lines of both.
fn compute(
    data: &Data,
    outside: &HashMap<usize, Outside>,
    receipts: Option<&Result<Receipts>>,
    request: &Request,
    now: i64,
) -> Result<Value> {
    let index = Index::new(data);
    let rows = |keep: &dyn Fn(&Landing) -> bool| -> Vec<Value> {
        let missing = Outside::unread("the landing was not read");
        data.landed
            .iter()
            .enumerate()
            .filter(|(_, l)| keep(l))
            .map(|(i, l)| landing_row(data, &index, l, outside.get(&i).unwrap_or(&missing)))
            .collect()
    };
    let mut table: Vec<String> = Vec::new();
    let mut answer = json!({
        "action": "measure",
        "now": now,
        "writes": false,
        "unreadable_verdicts": data.unreadable_verdicts,
        "cards": [],
        "pass_to_done": Value::Null,
        "window": Value::Null,
    });
    if !request.cards.is_empty() && !data.cards.is_empty() {
        let cards: Vec<Value> = request
            .cards
            .iter()
            .map(|c| {
                let mut card = card_report(data, &index, *c);
                card["landings"] = json!(rows(&|l| l.card == *c));
                card
            })
            .collect();
        let samples: Vec<i64> = cards
            .iter()
            .filter_map(|c| c["pass_to_done_sec"].as_i64())
            .collect();
        let overall = summary(&samples, true);
        table.extend(card_table(&cards, &overall));
        table.extend(
            cards
                .iter()
                .filter_map(|c| c["landings"].as_array())
                .flatten()
                .map(landing_line),
        );
        answer["cards"] = json!(cards);
        answer["pass_to_done"] = overall;
    }
    if let Some(hours) = request.hours {
        let mut window = window_report(data, &index, hours, now);
        table.extend(window_table(&window));
        let since = now.saturating_sub(hours.saturating_mul(3600));
        let landings = rows(&|l| l.at >= since && l.at <= now);
        let mut parts = Map::new();
        for name in PARTS {
            let s = part_summary(&landings, name);
            table.push(part_line(name, &s));
            parts.insert(name.to_string(), s);
        }
        table.extend(landings.iter().map(landing_line));
        window["landings"] = json!(landings);
        window["parts"] = Value::Object(parts);
        if let Some(receipts) = receipts {
            let counted = receipts_report(receipts, since, now);
            table.extend(receipt_table(&counted));
            window["receipts"] = counted;
        }
        answer["window"] = window;
    }
    answer["table"] = json!(table);
    Ok(answer)
}

/// Seconds as minutes with one decimal, or `-` for no value.
fn minutes(sec: &Value) -> String {
    match sec.as_i64() {
        Some(s) => format!("{:.1} min", s as f64 / 60.0),
        None => "-".to_string(),
    }
}

fn short(text: &Value, width: usize) -> String {
    text.as_str()
        .map_or_else(|| "-".to_string(), |t| t.chars().take(width).collect())
}

fn summary_line(name: &str, s: &Value) -> String {
    format!(
        "{name}  n={}  P50 {}  P90 {}",
        s["n"],
        minutes(&s["p50_sec"]),
        minutes(&s["p90_sec"])
    )
}

fn card_table(cards: &[Value], overall: &Value) -> Vec<String> {
    let mut lines = vec![
        "card  state  submit→verdict  pass→done  fails  auditor  head  reservation".to_string(),
    ];
    for c in cards {
        lines.push(format!(
            "{}  {}  {}  {}  {}  {}  {}  {}",
            short(&c["card"], 12),
            short(&c["state"], 8),
            minutes(&c["submit_to_verdict_sec"]),
            minutes(&c["pass_to_done_sec"]),
            c["fail_count"],
            short(&c["auditor"], 8),
            short(&c["head"], 12),
            short(&c["reservation"]["status"], 12),
        ));
    }
    lines.push(summary_line("pass_to_done", overall));
    lines
}

fn window_table(w: &Value) -> Vec<String> {
    let mut lines = vec![
        format!(
            "window {} h (unix seconds {} to {})",
            w["hours"], w["since"], w["until"]
        ),
        format!(
            "issued {} · landed {} · finished {}",
            w["issued"], w["landed"], w["finished"]
        ),
    ];
    for stage in [
        "take_to_submit",
        "submit_to_verdict",
        "pass_to_landed",
        "pass_to_done",
    ] {
        lines.push(summary_line(stage, &w["stages"][stage]));
    }
    let fv = &w["first_verdict"];
    lines.push(match fv["fail_rate"].as_f64() {
        Some(rate) => format!(
            "first_verdict  fail {} of {} ({rate:.2})",
            fv["fail"], fv["n"]
        ),
        None => "first_verdict  no verdict in the window".to_string(),
    });
    let lb = &w["lane_blocked"];
    let kinds: Vec<String> = lb["kinds"]
        .as_object()
        .map(|o| o.iter().map(|(k, n)| format!("{k} {n}")).collect())
        .unwrap_or_default();
    lines.push(format!(
        "LANE-BLOCKED {}: {}",
        lb["total"],
        kinds.join(", ")
    ));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check_affected::{summary_line_full, Pick, SummaryParts, Verdict as Run};
    use crate::check_flaky::with_words;

    /// A summary line as `check affected` writes it, with a base and a head that are all digits.
    fn written(
        pick: Pick,
        verdict: Run,
        steps: &[(&str, i32)],
        stopped_at: Option<&str>,
        extra: &[&str],
    ) -> String {
        let results: Vec<(String, i32)> = steps.iter().map(|(l, c)| (l.to_string(), *c)).collect();
        let parts = SummaryParts {
            base: "123456789012",
            head: "210987654321",
            targets: 3,
            scans: "none",
            pick,
            threads: "4",
            results: &results,
            stopped_at,
            pass: verdict == Run::Pass,
        };
        let extra: Vec<String> = extra.iter().map(|s| s.to_string()).collect();
        with_words(&summary_line_full(&parts, verdict, None), &extra)
    }

    fn failed(steps: &[&str]) -> Option<ReceiptLine> {
        Some(ReceiptLine::Fail(
            steps.iter().map(|s| s.to_string()).collect(),
        ))
    }

    #[test]
    fn a_failed_receipt_names_the_steps_with_a_code_and_no_other_word() {
        let line = written(
            Pick::Full,
            Run::Fail,
            &[("clippy", 0), ("windows_clippy", 101), ("test", -1)],
            Some("clippy"),
            &["base_from=000000000001", "flaky=2", "slot_wait=7"],
        );
        assert_eq!(
            receipt_line(&line),
            failed(&["test", "windows_clippy"]),
            "{line}"
        );
        // Each word that is never a step, with a value of digits.
        for key in [
            "base",
            "head",
            "base_from",
            "targets",
            "test-threads",
            "flaky",
            "slot_wait",
            "reuse_wait",
        ] {
            let line = format!("check-affected {key}=7 result=FAIL");
            assert_eq!(receipt_line(&line), failed(&[]), "{line}");
        }
        // A word that is not on the list and has a number is read as a step, as the READY gate
        // does.
        assert_eq!(
            receipt_line("check-affected brand_new=262 test=0 result=FAIL"),
            failed(&["brand_new"])
        );
        // A step counts once however often it stands; a value that is no integer, or zero, or a
        // word with no name, is no failed step.
        assert_eq!(
            receipt_line(
                "check-affected fmt=1 fmt=2 stopped_at=clippy windows_clippy=not_run test=00 =3 \
                 result=FAIL\n"
            ),
            failed(&["fmt"])
        );
    }

    #[test]
    fn a_receipt_is_a_lane_run_a_pass_or_something_else() {
        let pass = written(Pick::Card, Run::Pass, &[("clippy", 0)], None, &[]);
        assert_eq!(receipt_line(&pass), Some(ReceiptLine::Pass), "{pass}");
        let lane = written(Pick::Lane, Run::Fail, &[("clippy", 101)], None, &[]);
        assert_eq!(receipt_line(&lane), Some(ReceiptLine::Lane), "{lane}");
        let not_run = written(Pick::Full, Run::NotRun, &[("diff_check", 0)], None, &[]);
        assert_eq!(
            receipt_line(&not_run),
            Some(ReceiptLine::Other),
            "{not_run}"
        );
        // The verdict is the last word, not a word before it.
        for line in ["check-affected result=FAIL clippy=1", "check-affected"] {
            assert_eq!(receipt_line(line), Some(ReceiptLine::Other), "{line}");
        }
    }

    #[test]
    fn a_receipt_is_one_line_that_starts_with_check_affected() {
        for text in [
            "",
            "\n",
            "result=PASS",
            "check-affected-x result=PASS",
            "note check-affected result=PASS",
            "check-affected result=PASS\nmore",
            "check-affected result=PASS\n\n",
        ] {
            assert_eq!(receipt_line(text), None, "{text:?}");
        }
    }

    #[test]
    fn nearest_rank_picks_ceil_of_p_times_n() {
        let v = [10, 20, 30, 40, 50];
        assert_eq!(nearest_rank(&v, 50), Some(30));
        assert_eq!(nearest_rank(&v, 90), Some(50));
        assert_eq!(nearest_rank(&v[..4], 50), Some(20));
        assert_eq!(nearest_rank(&v[..4], 90), Some(40));
        assert_eq!(nearest_rank(&v[..1], 50), Some(10));
        assert_eq!(nearest_rank(&[], 50), None);
    }

    #[test]
    fn a_block_kind_is_the_word_after_kind_equals() {
        assert_eq!(block_kind("LANE-BLOCKED kind=decision C-1 x"), "decision");
        assert_eq!(
            block_kind("LANE-BLOCKED kind=permission: C-1"),
            "permission"
        );
        assert_eq!(block_kind("LANE-BLOCKED C-1 no word"), "unspecified");
        assert_eq!(block_kind("LANE-BLOCKED kind= C-1"), "unspecified");
    }

    #[test]
    fn the_arguments_are_checked_by_name() {
        let cards = |c: &[&str]| c.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(parse_request(&[], None, None)
            .unwrap_err()
            .contains("--hours"));
        assert!(parse_request(&cards(&["C-x"]), None, None)
            .unwrap_err()
            .contains("C-x"));
        assert!(parse_request(&cards(&["#3"]), None, None)
            .unwrap_err()
            .contains("#3"));
        assert!(parse_request(&[], Some("0"), None)
            .unwrap_err()
            .contains("--hours"));
        assert!(parse_request(&[], Some("abc"), None)
            .unwrap_err()
            .contains("--hours"));
        let ok = parse_request(&cards(&["C-3", "C-3", "C-4"]), Some("12"), Some(5)).unwrap();
        assert_eq!(ok.cards, vec![3, 4]);
        assert_eq!((ok.hours, ok.now), (Some(12), Some(5)));
    }
}
