//! `improve-apply` (SPEC-20261121-self-improvement-loop, slice S4, AC-29..AC-32): the
//! pick-gated write of one to three saved `improve-plan` answers. The logic is in this file
//! with its unit tests; the command line tests are `tests/improve_apply_cli.rs`.

use crate::ops::improve_plan::{self, Item, Merge, Op};
use moai_cli::forge::policy::format_utc;
use moai_cli::{apply, contract, redact, state_root};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::Read;
#[cfg(any(unix, windows))]
use std::io::Write;
use std::path::{Path, PathBuf};

/// Apply saved improve plans to their targets
///
/// Reads a JSON array of one to three saved `improve-plan` answers on stdin and applies the
/// round the user picked: `--plan-digest` must be the first plan's `plan_digest` and the
/// digest the gate recomputes over the saved plan's values and its rebuilt items, every
/// target must still be at the bytes the plan read (grade A drift answers `stale_plan`,
/// grade B `conflict`), the plan-side gates are re-run over each saved plan (grade A
/// ownership, test path and front matter; every item through the same bounds
/// `improve-plan` applies), the item lines hold no secret shape, and the REQ-22 rate limits
/// of the apply log hold (one round a UTC day, three proposals a round, three items and
/// twenty measured added lines a proposal, one change of a target in seven days,
/// twenty-four replays a day). On success each target is merged with the plan's items over
/// its bytes as they are now, the merged digest must equal the plan's `new_sha256`, a
/// receipt with the before bytes is kept, one apply log line per proposal is appended as
/// soon as its publish succeeds, and one decision record is appended to
/// `improve/ledger.jsonl` after them. Every refusal writes nothing.
#[derive(clap::Args)]
pub struct Args {
    /// The project folder.
    #[arg(default_value = ".")]
    project: PathBuf,
    /// The `plan_digest` of the first saved plan on stdin.
    #[arg(long)]
    plan_digest: Option<String>,
    /// What permits this write (a card, a decision id); shown in the ledger line.
    #[arg(long)]
    permission_reference: Option<String>,
    /// The option the user picked after the preview: `apply` writes, anything else refuses.
    #[arg(long)]
    picked: Option<String>,
    /// The HOME confirmation token a blocked first run names, when the targets are HOME files.
    #[arg(long)]
    confirm_home: Option<String>,
}

pub const OPERATION: &str = "improve.apply";

/// The decision record a successful apply appends (one line per apply).
const LEDGER_REL: &str = "improve/ledger.jsonl";
/// The REQ-22 log the rate limits read and every apply or revert appends to.
pub(crate) const APPLY_LOG_REL: &str = "improve/apply-log.jsonl";
/// Same bounded-file rule as every other state file.
const LOG_BYTES: u64 = 1024 * 1024;
/// REQ-22 limits. Each holds at N and refuses at N+1 (`tests/improve_apply_cli.rs`).
const MAX_PROPOSALS: usize = 3;
const MAX_ITEMS: usize = 3;
const MAX_ADDED_LINES: i64 = 20;
const SEVEN_DAYS: i64 = 7 * 24 * 3600;
const MAX_REPLAYS: i64 = 24;

const DIGEST: &str = "digest";
const PERMISSION: &str = "permission";
const PICKED: &str = "picked";
const STALE_PLAN: &str = "stale_plan";
const CONFLICT: &str = "conflict";
const NOT_ALLOWED: &str = "not_allowed";
const TEST_WEAKENING: &str = "test_weakening";
const FRONT_MATTER: &str = "front_matter";
const BUDGET: &str = "budget";
const ITEMS: &str = "items";
const SECRET: &str = "secret";
const ADDED_LINES: &str = "added_lines";
const PROPOSALS: &str = "proposals";
const ROUNDS: &str = "rounds";
const DAYS: &str = "days";
const REPLAYS: &str = "replays";
const TARGET: &str = "target";
const PLAN: &str = "plan";

/// One failed gate: its reason word and a line that never repeats an item's text.
#[derive(Debug)]
struct Failure {
    reason: &'static str,
    detail: String,
}

fn fail(reason: &'static str, detail: impl Into<String>) -> Failure {
    Failure {
        reason,
        detail: detail.into(),
    }
}

/// The refusal message: the sorted reasons, then one detail per failure.
fn refusal(failures: &[Failure]) -> String {
    let reasons: BTreeSet<&str> = failures.iter().map(|f| f.reason).collect();
    let mut details: Vec<String> = Vec::new();
    for f in failures {
        let d = format!("{}: {}", f.reason, f.detail);
        if !details.contains(&d) {
            details.push(d);
        }
    }
    format!(
        "improve-apply refused: reasons={} · {}",
        reasons.into_iter().collect::<Vec<_>>().join(","),
        details.join(" · ")
    )
}

fn sha_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn now_secs() -> Result<i64, String> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .map_err(|_| "the clock is before 1970".into())
}

/// The UTC stamp of now, the form the REQ-22 lines carry (`format_utc` prints it).
pub(crate) fn now_utc_string() -> Result<String, String> {
    Ok(format_utc(now_secs()?))
}

/// One saved item of a saved plan: the op and id with the line as the block carries it
/// (empty for `retire`, which names an id and carries no line).
struct SavedItem {
    op: Op,
    id: String,
    line: String,
}

/// One saved plan, the JSON a session holds after `improve-plan` and feeds back on stdin.
struct SavedPlan {
    grade: String,
    target: String,
    old_sha256: String,
    new_sha256: String,
    new_lines: usize,
    items: Vec<SavedItem>,
    plan_digest: String,
}

/// A 64-character lower-case hex digest.
fn sha_shape_ok(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn saved_item_of(v: &Value) -> Result<SavedItem, String> {
    let obj = v
        .as_object()
        .ok_or("a saved item is a JSON object".to_string())?;
    let op = match obj.get("op").and_then(Value::as_str) {
        Some("add") => Op::Add,
        Some("replace") => Op::Replace,
        Some("retire") => Op::Retire,
        _ => return Err("the op of an item is add, replace or retire".into()),
    };
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or("the id of an item is a non-empty string")?
        .to_string();
    let line = if op == Op::Retire {
        String::new()
    } else {
        obj.get("line")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or("the line of an add or replace item is a non-empty string")?
            .to_string()
    };
    Ok(SavedItem { op, id, line })
}

impl SavedPlan {
    /// The saved plan a JSON object carries; the shape the operations document fixes.
    fn of(v: &Value) -> Result<SavedPlan, String> {
        let obj = v
            .as_object()
            .ok_or("a saved plan is a JSON object".to_string())?;
        let text = |k: &str| -> Result<String, String> {
            obj.get(k)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .ok_or(format!("the {k} of a saved plan is a non-empty string"))
        };
        if obj.get("generation").and_then(Value::as_str) != Some("merge") {
            return Err("the generation of a saved plan is merge".into());
        }
        let grade = text("grade")?;
        if grade != "A" && grade != "B" {
            return Err("the grade of a saved plan is A or B".into());
        }
        for key in ["old_sha256", "new_sha256", "plan_digest"] {
            let value = text(key)?;
            if key != "plan_digest" && !sha_shape_ok(&value) {
                return Err(format!("the {key} of a saved plan is 64 hex characters"));
            }
        }
        let new_lines = obj
            .get("new_lines")
            .and_then(Value::as_u64)
            .ok_or("the new_lines of a saved plan is a count")?;
        let items = obj
            .get("items")
            .and_then(Value::as_array)
            .ok_or("the items of a saved plan are a list")?
            .iter()
            .map(saved_item_of)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SavedPlan {
            grade,
            target: text("target")?,
            old_sha256: text("old_sha256")?,
            new_sha256: text("new_sha256")?,
            new_lines: usize::try_from(new_lines)
                .map_err(|_| "the new_lines of a saved plan is a count".to_string())?,
            items,
            plan_digest: text("plan_digest")?,
        })
    }
}

/// The saved item line as an [`Item`], whose `line()` renders the same bytes again:
/// `- [{id}] {rule} | why: {reason} | source: {sources} | status: trial | helped: 0 | hurt: 0`.
fn saved_item(saved: &SavedItem) -> Result<Item, String> {
    let id = saved.id.as_str();
    if saved.op == Op::Retire {
        return Ok(Item {
            op: saved.op,
            id: id.to_string(),
            rule: String::new(),
            reason: String::new(),
            source: Vec::new(),
        });
    }
    let body = saved
        .line
        .strip_prefix(&format!("- [{id}] "))
        .ok_or("the item line does not open with its id")?;
    let (rule, rest) = body
        .split_once(" | why: ")
        .ok_or("the item line has no why part")?;
    let (reason, rest) = rest
        .split_once(" | source: ")
        .ok_or("the item line has no source part")?;
    let (source, tail) = rest
        .split_once(" | status: trial | helped: 0 | hurt: 0")
        .ok_or("the item line does not end with its trial state")?;
    if !tail.is_empty() {
        return Err("the item line continues past its trial state".into());
    }
    Ok(Item {
        op: saved.op,
        id: id.to_string(),
        rule: rule.to_string(),
        reason: reason.to_string(),
        source: source.split(", ").map(String::from).collect(),
    })
}

/// One line of the apply log, as the REQ-22 limits read it; a line without a field reads
/// with that field empty.
#[derive(Debug)]
pub(crate) struct LogLine {
    pub(crate) at: Option<i64>,
    pub(crate) kind: String,
    pub(crate) plan_digest: String,
    pub(crate) targets: Vec<String>,
}

/// The epoch seconds of a `YYYY-MM-DDTHH:MM:SSZ` stamp: `format_utc` read backwards.
fn parse_utc(stamp: &str) -> Option<i64> {
    let b = stamp.as_bytes();
    if b.len() != 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
    {
        return None;
    }
    let n = |a: usize, z: usize| -> Option<i64> { stamp.get(a..z)?.parse().ok() };
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (hh, mm, ss) = (n(11, 13)?, n(14, 16)?, n(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3_600 + mm * 60 + ss)
}

fn same_utc_day(at: Option<i64>, now: i64) -> bool {
    at.is_some_and(|at| at.div_euclid(86_400) == now.div_euclid(86_400))
}

fn within_seven_days(at: Option<i64>, now: i64) -> bool {
    at.is_some_and(|at| now >= at && now - at <= SEVEN_DAYS)
}

/// The REQ-22 lines of `improve/apply-log.jsonl`; a line the shape does not hold is skipped.
pub(crate) fn read_apply_log(root: &Path) -> Result<Vec<LogLine>, String> {
    let path = state_root::path(root, APPLY_LOG_REL);
    let refused = |why: String| format!("improve-apply refused: the apply log {why}");
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(refused("cannot be inspected".into())),
    };
    if meta.file_type().is_symlink() {
        return Err(refused("is a symbolic link; it is not followed".into()));
    }
    if !meta.is_file() {
        return Err(refused("is not a regular file".into()));
    }
    if meta.len() > LOG_BYTES {
        return Err(refused("is larger than the read limit of 1 MiB".into()));
    }
    let bytes = std::fs::read(&path).map_err(|_| refused("cannot be read".into()))?;
    Ok(bytes
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .filter_map(|l| serde_json::from_slice::<Value>(l).ok())
        .map(|v| LogLine {
            at: v.get("at").and_then(Value::as_str).and_then(parse_utc),
            kind: v
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            plan_digest: v
                .get("plan_digest")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            targets: v
                .get("targets")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|t| t.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect())
}

/// The REQ-22 failures of one round: the log as it stands, the measured added-line counts
/// gate (c) produced and the plans. Every limit passes at N and refuses at N+1. A proposal
/// is a replay when an earlier apply line carries its plan's own digest: the day limit
/// holds unless every proposal of the round is a replay, the seven-day exemption covers
/// the replaying proposal's own target only, and the replay cap counts each replaying
/// digest's applies of the day.
fn rate_limit_failures(
    plans: &[SavedPlan],
    added: &[Option<i64>],
    log: &[LogLine],
    now: i64,
) -> Vec<Failure> {
    let mut out = Vec::new();
    let is_replay: Vec<bool> = plans
        .iter()
        .map(|p| {
            log.iter()
                .any(|l| l.kind == "apply" && l.plan_digest == p.plan_digest)
        })
        .collect();

    // One round a UTC day: a round whose every proposal is a replay of a logged plan is exempt.
    if !is_replay.iter().all(|&r| r)
        && log
            .iter()
            .any(|l| l.kind == "apply" && same_utc_day(l.at, now))
    {
        out.push(fail(
            ROUNDS,
            "one improve round is applied per UTC day; applying a saved plan again (a replay) is exempt",
        ));
    }
    // Three proposals a round, one to three.
    if plans.is_empty() {
        out.push(fail(PROPOSALS, "the round holds no proposal"));
    }
    if plans.len() > MAX_PROPOSALS {
        out.push(fail(PROPOSALS, "the round holds more than three proposals"));
    }
    for (n, plan) in plans.iter().enumerate() {
        // Three items a proposal.
        if plan.items.is_empty() || plan.items.len() > MAX_ITEMS {
            out.push(fail(ITEMS, "a proposal carries one to three items"));
        }
        // Twenty added lines a proposal, measured on the merged text the gates read (the
        // plan's own new_lines is only a consistency check, never the number the limit uses).
        if let Some(added) = added.get(n).copied().flatten() {
            if added > MAX_ADDED_LINES {
                out.push(fail(
                    ADDED_LINES,
                    format!("the proposal adds {added} lines, over the twenty a proposal adds"),
                ));
            }
        }
    }
    // One change of a target in seven days: a revert line is not a change, and a replay
    // exempts the replaying proposal's own target only.
    for (n, plan) in plans.iter().enumerate() {
        if is_replay[n] {
            continue;
        }
        if log.iter().any(|l| {
            l.kind == "apply"
                && within_seven_days(l.at, now)
                && l.targets.iter().any(|t| t == &plan.target)
        }) {
            out.push(fail(
                DAYS,
                format!("{} waits seven days after its last apply", plan.target),
            ));
        }
    }
    // Twenty-four replays a day, per replaying digest: the applies of that digest today,
    // the round included.
    for (n, plan) in plans.iter().enumerate() {
        if !is_replay[n] {
            continue;
        }
        let today = log
            .iter()
            .filter(|l| {
                l.kind == "apply" && l.plan_digest == plan.plan_digest && same_utc_day(l.at, now)
            })
            .count() as i64;
        if today > MAX_REPLAYS {
            out.push(fail(
                REPLAYS,
                format!(
                    "the day already holds {today} applies of this plan; twenty-four replays pass"
                ),
            ));
        }
    }
    out
}

/// The bytes of `text` outside the managed block: everything through the BEGIN line and
/// everything from the END marker. `None` when the block is not one begin before one end.
fn outside_block(text: &str) -> Option<(&str, &str)> {
    let begin = text.find(improve_plan::BEGIN)?;
    let end = text.find(improve_plan::END)?;
    if begin >= end {
        return None;
    }
    let head_end = text[begin..]
        .find('\n')
        .map_or(text.len(), |i| begin + i + 1);
    Some((&text[..head_end], &text[end..]))
}

/// Grade B: only the inside of the block may differ; the bytes outside both blocks must be
/// the same. A file without the block gains one (the merged digest is then the check).
fn region_unchanged(old: &str, merged: &str) -> bool {
    match (outside_block(old), outside_block(merged)) {
        (Some(a), Some(b)) => a == b,
        (None, None) => true,
        _ => false,
    }
}

/// The items merged over `text` and the merged bytes verified before anything is written:
/// grade B keeps every byte outside the block, the merged sha-256 is the saved plan's
/// `new_sha256`, and the plan's `new_lines` matches the measured merged line count (the
/// self-asserted count is only a consistency check, never the number the limits use).
/// Gate (c) runs this over the bytes it read, and the write phase again over the bytes as
/// they stand at the write. Returns the merged text and its measured line count.
fn verified_merge(
    plan: &SavedPlan,
    text: &str,
    items: &[Item],
) -> Result<(String, usize), Failure> {
    let merged = match improve_plan::merge(text, items) {
        Ok(merged) => merged,
        Err(Merge::Markers) => {
            return Err(if plan.grade == "B" {
                fail(
                    CONFLICT,
                    format!(
                        "conflict in {}: the managed block markers do not allow the merge",
                        plan.target
                    ),
                )
            } else {
                fail(
                    STALE_PLAN,
                    "stale or altered plan: the managed block markers do not allow the merge",
                )
            });
        }
        Err(Merge::Items(why)) => {
            return Err(fail(ITEMS, format!("the merge refused an item: {why}")))
        }
    };
    // Grade B: outside the block, every byte of the file stays as it was.
    if plan.grade == "B" && !region_unchanged(text, &merged) {
        return Err(fail(
            CONFLICT,
            format!(
                "conflict in {}: the merge changed bytes outside the block",
                plan.target
            ),
        ));
    }
    // The saved plan's digest is plain hex; the receipt carries the engine's form, the one
    // `apply::recover` compares against when it reverts.
    if sha_hex(merged.as_bytes()) != plan.new_sha256 {
        return Err(fail(
            STALE_PLAN,
            "stale or altered plan: the merged bytes are not the plan's new bytes",
        ));
    }
    let lines = merged.lines().count();
    if lines != plan.new_lines {
        return Err(fail(
            STALE_PLAN,
            "stale or altered plan: the plan's new_lines does not match the merged bytes",
        ));
    }
    Ok((merged, lines))
}

/// The failure of the recomputed plan digest: the digest over the plan's declared values,
/// the resolved baseline and the rebuilt items must equal the saved `plan_digest`, so the
/// digest argument binds the items the user previewed. A baseline that could not be
/// resolved (the ownership failure) is skipped: that failure already refuses the proposal.
fn digest_failure(plan: &SavedPlan, baseline: Option<&str>, items: &[Item]) -> Option<Failure> {
    let baseline = baseline?;
    let recomputed = improve_plan::plan_digest(
        &plan.target,
        &plan.old_sha256,
        &plan.new_sha256,
        baseline,
        items,
    );
    (recomputed != plan.plan_digest).then(|| {
        fail(
            STALE_PLAN,
            "stale or altered plan: the plan digest does not bind the saved items",
        )
    })
}

/// What gate (c) passes for one proposal: the rebuilt items the write phase merges and the
/// measured added-line count the limits and the apply log carry.
struct GatePass {
    items: Vec<Item>,
    added: i64,
}

/// Gate (c) for one proposal: the target's spelling canonical, the path bounded and
/// readable, the bytes the ones the plan read (grade A drift answers `stale_plan`,
/// grade B `conflict`), and the plan-side gates re-run over the saved plan — grade A
/// ownership, test path and front matter; every item rebuilt and checked through the same
/// bounds `parse_item` applies; the merge verified over the bytes the gate read, so a
/// proposal that cannot apply refuses before any write; and the plan digest recomputed
/// over the rebuilt items.
fn proposal_gate(root: &Path, n: usize, plan: &SavedPlan) -> Result<GatePass, Vec<Failure>> {
    let mut failures: Vec<Failure> = Vec::new();
    // The REQ-22 seven-day limit compares the target with the spellings on the log, so the
    // spelling is canonical here: no `./`, no `//`, no trailing `/`. An absolute path is
    // refused by `relative_ok` below, as before.
    if plan.target.contains("./") || plan.target.contains("//") || plan.target.ends_with('/') {
        failures.push(fail(
            TARGET,
            format!("{} is not a canonical relative path", plan.target),
        ));
    }
    if !apply::relative_ok(&plan.target) {
        failures.push(fail(
            TARGET,
            format!("{} is not a bounded relative path", plan.target),
        ));
        return Err(failures);
    }
    let path = match apply::target(root, &plan.target) {
        Ok(p) => p,
        Err(why) => {
            failures.push(fail(TARGET, format!("{}: {why}", plan.target)));
            return Err(failures);
        }
    };
    let old = match apply::read_opt(&path) {
        Ok(bytes) => bytes,
        Err(_) => {
            failures.push(fail(TARGET, format!("{} cannot be read", plan.target)));
            return Err(failures);
        }
    };
    let drifted = |plan: &SavedPlan| {
        if plan.grade == "B" {
            fail(
                CONFLICT,
                format!(
                    "conflict in {}: the target is not at the bytes the plan read (grade B)",
                    plan.target
                ),
            )
        } else {
            fail(
                STALE_PLAN,
                "stale or altered plan: the target is not at the bytes the plan read",
            )
        }
    };
    let (text, old_lines) = match &old {
        None => {
            failures.push(drifted(plan));
            return Err(failures);
        }
        Some(bytes) => match std::str::from_utf8(bytes) {
            Err(_) => {
                failures.push(fail(TARGET, format!("{} is not UTF-8 text", plan.target)));
                return Err(failures);
            }
            Ok(text) => {
                // The saved plan carries plain hex digests (the saved-plan contract).
                if sha_hex(bytes) != plan.old_sha256 {
                    failures.push(drifted(plan));
                }
                (text, text.lines().count())
            }
        },
    };

    // The plan-side gates over the saved plan. Grade A resolves the manifest baseline the
    // digest binds; grade B has no manifest entry, so the digest's baseline input is the
    // plan's own old_sha256 — the grade-B plan producer, a later slice, stamps the digest
    // over the same value.
    let baseline = if plan.grade == "A" {
        match improve_plan::read_manifest(root)
            .and_then(|m| improve_plan::owned_entry(&m, &plan.target))
        {
            Some((_, baseline)) if improve_plan::is_project_path(&plan.target) => Some(baseline),
            _ => {
                failures.push(fail(
                    NOT_ALLOWED,
                    "the target is not a project skill or agent file the generated-files record owns",
                ));
                None
            }
        }
    } else {
        Some(plan.old_sha256.clone())
    };
    if plan.grade == "A" && improve_plan::is_test_path(&plan.target) {
        failures.push(fail(
            TEST_WEAKENING,
            "the target is a test or an evaluation set file",
        ));
    }
    if plan.grade == "A" {
        if let Err(detail) = improve_plan::front_matter(text) {
            failures.push(fail(FRONT_MATTER, detail));
        }
    }

    // The item lines: the secret-shape gate, then the line form, then the bounds
    // `parse_item` applies, then no repeated id.
    let shaped = |s: &str| redact::redact_secret_shapes(s) != s;
    if plan.items.iter().any(|i| shaped(&i.line) || shaped(&i.id)) {
        failures.push(fail(SECRET, "an item holds a word shaped like a secret"));
    }
    let items = match plan
        .items
        .iter()
        .map(saved_item)
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(items) => {
            let mut ids: Vec<&str> = Vec::new();
            for (m, item) in items.iter().enumerate() {
                if let Err(why) = improve_plan::check_item(item) {
                    failures.push(fail(ITEMS, format!("item {}: {why}", m + 1)));
                }
                if ids.contains(&item.id.as_str()) {
                    failures.push(fail(ITEMS, format!("item {} repeats an id", m + 1)));
                }
                ids.push(&item.id);
            }
            items
        }
        Err(why) => {
            failures.push(fail(ITEMS, format!("proposal {}: {why}", n + 1)));
            Vec::new()
        }
    };

    // The merge verified over the bytes as they stand: a proposal that cannot apply
    // refuses here, before any write, and the added-line count the limits use is measured
    // on the merged bytes.
    let added = match verified_merge(plan, text, &items) {
        Ok((_, merged_lines)) => {
            let budget = improve_plan::budget_for(&plan.target);
            if !improve_plan::within_budget(merged_lines, budget) {
                failures.push(fail(
                    BUDGET,
                    format!("the new file has {merged_lines} lines, over the budget of {budget}"),
                ));
            }
            Some(merged_lines as i64 - old_lines as i64)
        }
        Err(f) => {
            failures.push(f);
            None
        }
    };

    // The plan digest recomputed over what the plan declares and what this gate rebuilt.
    if let Some(f) = digest_failure(plan, baseline.as_deref(), &items) {
        failures.push(f);
    }

    if failures.is_empty() {
        return Ok(GatePass {
            items,
            added: added.expect("a verified merge has a measured added count"),
        });
    }
    Err(failures)
}

pub fn run(args: Args) -> Result<Value, String> {
    // Gate (a): the three inputs, before anything is read.
    let mut failures: Vec<Failure> = Vec::new();
    let digest = match args.plan_digest.as_deref() {
        Some(d) if !d.is_empty() => d.to_string(),
        Some(_) => {
            failures.push(fail(DIGEST, "the plan digest argument is empty"));
            String::new()
        }
        None => {
            failures.push(fail(DIGEST, "the plan digest argument is missing"));
            String::new()
        }
    };
    let permission = match args.permission_reference.as_deref() {
        Some(p) if contract::permission_reference_ok(p) => p.to_string(),
        Some(_) => {
            failures.push(fail(
                PERMISSION,
                "the permission reference argument is empty or not usable",
            ));
            String::new()
        }
        None => {
            failures.push(fail(
                PERMISSION,
                "the permission reference argument is missing",
            ));
            String::new()
        }
    };
    let picked = match args.picked.as_deref() {
        Some("apply") => "apply".to_string(),
        Some(_) => {
            failures.push(fail(
                PICKED,
                "the pick is apply, after the preview was shown and accepted",
            ));
            String::new()
        }
        None => {
            failures.push(fail(PICKED, "the picked option argument is missing"));
            String::new()
        }
    };
    if !failures.is_empty() {
        return Err(refusal(&failures));
    }

    let root = std::fs::canonicalize(&args.project)
        .map_err(|_| contract::PROJECT_PATH_UNAVAILABLE.to_string())?;
    // The saved plans on stdin; the bytes stay, the HOME gate binds its token to them.
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(super::super::PLAN_INPUT_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "stdin read failed")?;
    if bytes.len() > super::super::PLAN_INPUT_LIMIT {
        return Err("plan input exceeds 16 MiB".into());
    }
    let plans: Vec<Value> = contract::typed_json(&bytes)?;

    // The plans of the round.
    let mut saved: Vec<SavedPlan> = Vec::new();
    for (n, v) in plans.iter().enumerate() {
        match SavedPlan::of(v) {
            Ok(p) => saved.push(p),
            Err(why) => failures.push(fail(PLAN, format!("proposal {}: {why}", n + 1))),
        }
    }
    let round_digest = saved
        .first()
        .map(|p| p.plan_digest.clone())
        .unwrap_or_default();

    // Gate (b): the digest names the first plan.
    if !saved.is_empty() && digest != round_digest {
        failures.push(fail(
            STALE_PLAN,
            "stale or altered plan: the plan digest argument is not the first plan's plan_digest",
        ));
    }

    // Gate (c) per proposal: the target at the bytes the plan read (grade A answers
    // `stale_plan`, grade B `conflict`), the plan-side gates re-run over the saved plan,
    // and the merge verified over the bytes as they stand, so a proposal that cannot
    // apply refuses before any write. The items are parsed here, so the write phase
    // merges what the gates saw.
    let mut plan_items: Vec<Vec<Item>> = Vec::new();
    let mut added: Vec<Option<i64>> = Vec::new();
    for (n, plan) in saved.iter().enumerate() {
        match proposal_gate(&root, n, plan) {
            Ok(pass) => {
                plan_items.push(pass.items);
                added.push(Some(pass.added));
            }
            Err(fs) => {
                failures.extend(fs);
                plan_items.push(Vec::new());
                added.push(None);
            }
        }
    }

    // Gate (e): the REQ-22 rate limits of the apply log.
    let now = now_secs()?;
    let log = read_apply_log(&root)?;
    failures.extend(rate_limit_failures(&saved, &added, &log, now));
    if !failures.is_empty() {
        return Err(refusal(&failures));
    }
    // Every proposal past the gates carries a measured added-line count: the apply log
    // records it, never the plan's self-asserted new_lines.
    let added: Vec<i64> = added
        .into_iter()
        .map(|a| a.expect("a proposal past the gates has a measured added count"))
        .collect();

    // The HOME gate (SPEC-20261202-home-root-apply-confirm): only a real HOME file asks,
    // and it reads every target before the first write.
    let mut writes: Vec<apply::HomeWrite> = saved
        .iter()
        .map(|p| apply::HomeWrite::at(&root, "replace", &p.target))
        .collect();
    writes.push(apply::HomeWrite::receipt(&root)?);
    apply::confirm_home_writes(
        &root,
        OPERATION,
        &bytes,
        &writes,
        apply::HomeAsk::Ask(args.confirm_home.as_deref()),
    )?;

    // The stamp of this round is taken before the first write: a published change is never
    // left without its log line for want of a clock.
    let at = now_utc_string()?;
    let request_id = apply::new_request_id(OPERATION, &round_digest);
    let mut receipt = apply::Receipt::new(&request_id, OPERATION, &root);
    let mut applied: Vec<String> = Vec::new();
    for (n, plan) in saved.iter().enumerate() {
        let step = || -> Result<String, String> {
            let rel = plan.target.as_str();
            let path = apply::target(&root, rel)?;
            let old = apply::read_opt(&path)?
                .ok_or_else(|| "stale or altered plan: the target is gone".to_string())?;
            apply::save_before_bytes(&root, &request_id, rel, &old)?;
            let text = std::str::from_utf8(&old)
                .map_err(|_| "the target is not UTF-8 text".to_string())?;
            // The same verification gate (c) ran, now over the bytes as they stand at the
            // write: the target may have moved between the gate and this read.
            let (merged, _) = verified_merge(plan, text, &plan_items[n]).map_err(|f| f.detail)?;
            apply::publish_replace(&path, Some(old.as_slice()), merged.as_bytes())?;
            // The receipt carries the engine's digest form, the one `apply::recover`
            // compares against when it reverts; the saved plan's digest is plain hex.
            Ok(moai_cli::digest(merged.as_bytes()))
        };
        match step() {
            Ok(after) => {
                receipt.entry(
                    &plan.target,
                    "merge",
                    Some(&format!("sha256:{}", plan.old_sha256)),
                    Some(&after),
                    true,
                    None,
                );
                applied.push(plan.target.clone());
                // The REQ-22 line goes to the apply log at once, before the receipt save
                // and the ledger: a failure later in the round must not leave published
                // changes the rate limits never counted.
                let line = json!({
                    "v": 1, "at": at, "kind": "apply",
                    "plan_digest": plan.plan_digest,
                    "targets": [plan.target],
                    "items": plan.items.len(),
                    "added_lines": added[n],
                });
                append_apply_log_line(&root, &line.to_string()).map_err(|e| {
                    format!(
                        "published {} but the apply log line was not recorded: {e}",
                        plan.target
                    )
                })?;
            }
            Err(message) => {
                receipt.entry(
                    &plan.target,
                    "merge",
                    Some(&format!("sha256:{}", plan.old_sha256)),
                    None,
                    false,
                    Some(message.clone()),
                );
                receipt.status = "partial".into();
                if let Err(se) = receipt.save(&root) {
                    return Err(format!(
                        "partial apply: applied [{}]; failed at {}: {message}; receipt not recorded: {se}",
                        applied.join(", "),
                        plan.target
                    ));
                }
                return Err(format!(
                    "partial apply: applied [{}]; failed at {}: {message}",
                    applied.join(", "),
                    plan.target
                ));
            }
        }
        receipt
            .save(&root)
            .map_err(|e| format!("published files but the receipt was not recorded: {e}"))?;
    }
    receipt.status = "complete".into();
    receipt
        .save(&root)
        .map_err(|e| format!("published files but the receipt was not recorded: {e}"))?;

    // The decision record: one line per apply, the fields a decision record carries. The
    // ledger append is ordered after the apply-log lines, so the log already counts every
    // published change the record describes.
    let targets: Vec<String> = {
        let mut seen = Vec::new();
        for t in &applied {
            if !seen.contains(t) {
                seen.push(t.clone());
            }
        }
        seen
    };
    let items_total: usize = saved.iter().map(|p| p.items.len()).sum();
    let record = json!({
        "v": 1,
        "operation": OPERATION,
        "what": format!(
            "applied {} item(s) to {} from saved plan {round_digest}",
            items_total,
            targets.join(", ")
        ),
        "options": ["apply", "reject", "needs_human"],
        "default": "reject",
        "picked": picked,
        "reversible": true,
        "category": "none",
        "deadline": "",
        "decider": "user",
        "permission_reference": permission,
        "receipt": request_id,
        "plan_digest": round_digest,
        "at": at,
    });
    append_line(&root, LEDGER_REL, &record.to_string())?;

    Ok(json!({
        "receipt": request_id,
        "targets": targets,
        "items": items_total,
        "ledger": LEDGER_REL,
        "writes": true,
    }))
}

// ---------------------------------------------------------------------------------------------
// The state appends, without following a link (the pattern of `improve-note`).

/// Refuses a project whose state folder is a symbolic link, under the name this generation
/// writes and under the name the resolver answers.
fn refuse_state_link(root: &Path) -> Result<(), String> {
    for name in [state_root::MOAI_DIR, state_root::dir(root)] {
        if std::fs::symlink_metadata(root.join(name)).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!(
                "improve-apply refused: the state folder {name} is a symbolic link; it is not followed"
            ));
        }
    }
    Ok(())
}

/// The folder as the project-relative path a refusal names.
fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// Appends `line` and a newline to the state file `rel` of `root` (e.g.
/// `improve/ledger.jsonl`), one folder at a time and without following a link; the file is
/// created with the owner's bits only and stays under the size limit.
fn append_line(root: &Path, rel: &str, line: &str) -> Result<(), String> {
    refuse_state_link(root)?;
    let state_rel = state_root::rel(root, rel);
    let path = Path::new(&state_rel);
    let mut folders = path
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(p) => Some(p.to_os_string()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let file_name = folders
        .pop()
        .ok_or_else(|| format!("improve-apply refused: {rel} is empty"))?;
    let mut cur = root.to_path_buf();
    for part in &folders {
        cur.push(part);
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!(
                    "improve-apply refused: {} is a symbolic link; it is not followed",
                    shown(root, &cur)
                ));
            }
            Ok(m) if !m.is_dir() => {
                return Err(format!(
                    "improve-apply refused: {} is not a folder",
                    shown(root, &cur)
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(&cur).map_err(|_| {
                    format!(
                        "improve-apply refused: {} cannot be created",
                        shown(root, &cur)
                    )
                })?;
            }
            Err(_) => {
                return Err(format!(
                    "improve-apply refused: {} cannot be inspected",
                    shown(root, &cur)
                ));
            }
        }
    }
    write_line(&cur.join(file_name), line)
}

/// Appends one REQ-22 line to `improve/apply-log.jsonl`. Shared with `improve-revert`,
/// whose revert line the limits read as exempt.
pub(crate) fn append_apply_log_line(root: &Path, line: &str) -> Result<(), String> {
    append_line(root, APPLY_LOG_REL, line)
}

/// Opens the file for the append without following a link, checks that it is a regular file
/// and that the line fits under the limit, then writes the line (and a newline before it
/// when the file does not end with one) in one call.
#[cfg(unix)]
fn write_line(path: &Path, line: &str) -> Result<(), String> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let refused = |why: &str| format!("improve-apply refused: the state file {why}");
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| match e.raw_os_error() {
            Some(code) if code == libc::ELOOP => refused("is a symbolic link; it is not followed"),
            _ => refused("cannot be opened"),
        })?;
    let meta = file
        .metadata()
        .map_err(|_| refused("cannot be inspected"))?;
    if !meta.is_file() {
        return Err(refused("is not a regular file"));
    }
    let mut data = Vec::with_capacity(line.len() + 2);
    if meta.size() > 0 && !ends_with_newline(&file)? {
        data.push(b'\n');
    }
    data.extend_from_slice(line.as_bytes());
    data.push(b'\n');
    if meta
        .size()
        .checked_add(data.len() as u64)
        .is_none_or(|total| total > LOG_BYTES)
    {
        return Err(refused("would pass 1 MiB"));
    }
    file.write_all(&data)
        .map_err(|_| refused("cannot be written"))?;
    Ok(())
}

/// The Windows branch: the same checks with the platform's own facts. The open passes
/// `FILE_FLAG_OPEN_REPARSE_POINT`, so the handle names the link itself when the path is one,
/// and the reparse attribute on the handle then refuses (the unix `O_NOFOLLOW`). The new file
/// inherits its folder's ACL; Windows has no mode bits to set.
#[cfg(windows)]
fn write_line(path: &Path, line: &str) -> Result<(), String> {
    use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
    let refused = |why: &str| format!("improve-apply refused: the state file {why}");
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0200_0000;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|_| refused("cannot be opened"))?;
    let meta = file
        .metadata()
        .map_err(|_| refused("cannot be inspected"))?;
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(refused("is a symbolic link; it is not followed"));
    }
    if !meta.is_file() {
        return Err(refused("is not a regular file"));
    }
    let mut data = Vec::with_capacity(line.len() + 2);
    if meta.len() > 0 && !ends_with_newline(&file)? {
        data.push(b'\n');
    }
    data.extend_from_slice(line.as_bytes());
    data.push(b'\n');
    if meta
        .len()
        .checked_add(data.len() as u64)
        .is_none_or(|total| total > LOG_BYTES)
    {
        return Err(refused("would pass 1 MiB"));
    }
    file.write_all(&data)
        .map_err(|_| refused("cannot be written"))?;
    Ok(())
}

#[cfg(not(any(unix, windows)))]
fn write_line(_path: &Path, _line: &str) -> Result<(), String> {
    Err("improve-apply refused: this platform is not supported".into())
}

/// Whether the last byte of the file is a newline (read through the append handle).
#[cfg(unix)]
fn ends_with_newline(file: &std::fs::File) -> Result<bool, String> {
    use std::os::unix::fs::FileExt;
    let len = file
        .metadata()
        .map_err(|_| "improve-apply refused: the state file cannot be inspected".to_string())?
        .len();
    let mut last = [0u8; 1];
    file.read_exact_at(&mut last, len - 1)
        .map_err(|_| "improve-apply refused: the state file cannot be read".to_string())?;
    Ok(last[0] == b'\n')
}

/// The Windows branch: the same tail byte, read through the append handle with `seek_read`
/// (the unix positioned read; an append handle writes at the end whatever the pointer is).
#[cfg(windows)]
fn ends_with_newline(file: &std::fs::File) -> Result<bool, String> {
    use std::os::windows::fs::FileExt as _;
    let len = file
        .metadata()
        .map_err(|_| "improve-apply refused: the state file cannot be inspected".to_string())?
        .len();
    let mut last = [0u8; 1];
    file.seek_read(&mut last, len - 1)
        .map_err(|_| "improve-apply refused: the state file cannot be read".to_string())?;
    Ok(last[0] == b'\n')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item_of(id: &str, rule: &str, why: &str, source: &str) -> Item {
        Item {
            op: Op::Add,
            id: id.into(),
            rule: rule.into(),
            reason: why.into(),
            source: vec![source.into()],
        }
    }

    fn saved_of(item: &Item) -> SavedItem {
        SavedItem {
            op: item.op,
            id: item.id.clone(),
            line: item.line(),
        }
    }

    fn plan_of(target: &str, digest: &str, items: usize, new_lines: usize) -> SavedPlan {
        SavedPlan {
            grade: "A".into(),
            target: target.into(),
            old_sha256: "0".repeat(64),
            new_sha256: "1".repeat(64),
            new_lines,
            items: (0..items)
                .map(|i| SavedItem {
                    op: Op::Add,
                    id: format!("i{i}"),
                    line: format!(
                        "- [i{i}] R | why: W | source: s | status: trial | helped: 0 | hurt: 0"
                    ),
                })
                .collect(),
            plan_digest: digest.into(),
        }
    }

    fn log_of(at: i64, kind: &str, digest: &str, targets: &[&str]) -> LogLine {
        LogLine {
            at: Some(at),
            kind: kind.into(),
            plan_digest: digest.into(),
            targets: targets.iter().map(|t| (*t).to_string()).collect(),
        }
    }

    fn reasons(failures: &[Failure]) -> Vec<&'static str> {
        failures.iter().map(|f| f.reason).collect()
    }

    #[test]
    fn improve_apply_the_stamp_parser_is_the_printer_read_backwards() {
        for secs in [0i64, 1, 86_399, 951_861, 1_700_000_000, 1_796_192_374] {
            let stamp = format_utc(secs);
            assert_eq!(parse_utc(&stamp), Some(secs), "{stamp}");
        }
        assert_eq!(parse_utc("2026-12-02T09:39:34"), None, "no zone is refused");
        assert_eq!(parse_utc("2026-12-02 09:39:34Z"), None);
        assert_eq!(parse_utc("2026-13-02T09:39:34Z"), None);
        assert_eq!(parse_utc("not a stamp"), None);
    }

    #[test]
    fn improve_apply_an_item_line_round_trips_through_the_saved_form() {
        let item = item_of(
            "i1",
            "Run the check first.",
            "A skipped check was claimed.",
            "failure:cargo",
        );
        let back = saved_item(&saved_of(&item)).expect("the rendered line parses");
        assert_eq!(back, item);
        assert_eq!(back.line(), item.line(), "the same bytes again");
        // A retire item needs no line; a line that is not the form is refused.
        let retire = SavedItem {
            op: Op::Retire,
            id: "old".into(),
            line: String::new(),
        };
        assert_eq!(saved_item(&retire).expect("retire").op, Op::Retire);
        assert!(saved_item(&SavedItem {
            op: Op::Add,
            id: "i1".into(),
            line: "- [i1] no delimiters".into(),
        })
        .is_err());
    }

    #[test]
    fn improve_apply_the_round_limits_hold_at_n_and_refuse_at_n_plus_one() {
        let now = 1_796_192_400;
        let today = now - 100;
        // One round a day: a fresh plan with no log passes, one apply today refuses, a replay
        // of a logged plan (an apply line with the plan's own digest) is exempt.
        let plans = [plan_of("a.md", "d1", 1, 12)];
        let added = [Some(1)];
        assert!(rate_limit_failures(&plans, &added, &[], now).is_empty());
        let log = [log_of(today, "apply", "earlier", &["docs/x.md"])];
        assert_eq!(
            reasons(&rate_limit_failures(&plans, &added, &log, now)),
            vec![ROUNDS]
        );
        let log = [log_of(today, "apply", "d1", &["docs/x.md"])];
        assert!(rate_limit_failures(&plans, &added, &log, now).is_empty());
        // Three proposals pass, four refuse, none refuses.
        let three: Vec<_> = (0..3)
            .map(|i| plan_of(&format!("a{i}.md"), "d1", 1, 12))
            .collect();
        let added = vec![Some(1); 3];
        assert!(rate_limit_failures(&three, &added, &[], now).is_empty());
        let four: Vec<_> = (0..4)
            .map(|i| plan_of(&format!("a{i}.md"), "d1", 1, 12))
            .collect();
        let added = vec![Some(1); 4];
        assert_eq!(
            reasons(&rate_limit_failures(&four, &added, &[], now)),
            vec![PROPOSALS]
        );
        assert_eq!(
            reasons(&rate_limit_failures(&[], &[], &[], now)),
            vec![PROPOSALS]
        );
        // Three items a proposal: three pass, four refuse.
        let plans = [plan_of("a.md", "d1", 3, 14)];
        let added = [Some(1)];
        assert!(rate_limit_failures(&plans, &added, &[], now).is_empty());
        let plans = [plan_of("a.md", "d1", 4, 15)];
        assert_eq!(
            reasons(&rate_limit_failures(&plans, &added, &[], now)),
            vec![ITEMS]
        );
        // Twenty measured added lines pass, twenty-one refuse; the count is the one the
        // gate measured on the merged bytes, not the plan's new_lines.
        let plans = [plan_of("a.md", "d1", 3, 11)];
        let added = [Some(20)];
        assert!(rate_limit_failures(&plans, &added, &[], now).is_empty());
        let added = [Some(21)];
        assert_eq!(
            reasons(&rate_limit_failures(&plans, &added, &[], now)),
            vec![ADDED_LINES]
        );
        // One change of a target in seven days: six days refuses, eight passes, a revert
        // line is not a change.
        let plans = [plan_of("a.md", "d1", 1, 12)];
        let added = [Some(1)];
        let log = [log_of(now - 6 * 86_400, "apply", "x", &["a.md"])];
        assert_eq!(
            reasons(&rate_limit_failures(&plans, &added, &log, now)),
            vec![DAYS]
        );
        let log = [log_of(now - 8 * 86_400, "apply", "x", &["a.md"])];
        assert!(rate_limit_failures(&plans, &added, &log, now).is_empty());
        let log = [log_of(now - 6 * 86_400, "revert", "x", &["a.md"])];
        assert!(rate_limit_failures(&plans, &added, &log, now).is_empty());
        // Twenty-four replays a day pass; the twenty-fifth refuses.
        let log: Vec<_> = (0..24)
            .map(|_| log_of(today, "apply", "d1", &["docs/x.md"]))
            .collect();
        assert!(rate_limit_failures(&plans, &added, &log, now).is_empty());
        let log: Vec<_> = (0..25)
            .map(|_| log_of(today, "apply", "d1", &["docs/x.md"]))
            .collect();
        assert_eq!(
            reasons(&rate_limit_failures(&plans, &added, &log, now)),
            vec![REPLAYS]
        );
    }

    #[test]
    fn improve_apply_a_replay_is_exempt_from_the_day_and_week_limits() {
        let now = 1_796_192_400;
        let plans = [plan_of("a.md", "d1", 1, 12)];
        let added = [Some(1)];
        // The plan's digest is on an old apply line: an apply today and a change six days
        // ago are both exempt, and the replay cap holds.
        let log = [
            log_of(now - 6 * 86_400, "apply", "d1", &["a.md"]),
            log_of(now - 100, "apply", "d1", &["docs/x.md"]),
        ];
        assert!(rate_limit_failures(&plans, &added, &log, now).is_empty());
        // A digest only on a revert line is not a replay (the lookup reads apply lines):
        // the round limit holds, and the six-day revert is not a change.
        let log = [
            log_of(now - 6 * 86_400, "revert", "d1", &["a.md"]),
            log_of(now - 100, "apply", "other", &["docs/x.md"]),
        ];
        assert_eq!(
            reasons(&rate_limit_failures(&plans, &added, &log, now)),
            vec![ROUNDS]
        );
        // The seven-day exemption of a replay covers that proposal's own target only: a
        // second proposal whose target six days ago held an apply still refuses.
        let two = [plan_of("a.md", "d1", 1, 12), plan_of("b.md", "d2", 1, 12)];
        let added = [Some(1), Some(1)];
        let log = [
            log_of(now - 6 * 86_400, "apply", "d1", &["a.md"]),
            log_of(now - 6 * 86_400, "apply", "x", &["b.md"]),
        ];
        assert_eq!(
            reasons(&rate_limit_failures(&two, &added, &log, now)),
            vec![DAYS]
        );
    }

    #[test]
    fn improve_apply_the_verified_merge_refuses_and_measures_before_any_write() {
        let begin = improve_plan::BEGIN;
        let end = improve_plan::END;
        let old_item = item_of("old", "Old rule.", "Old why.", "failure:old");
        let text = format!("{begin}\n{}\n{end}\n", old_item.line());
        let items = vec![item_of(
            "i1",
            "Run the check first.",
            "A skipped check was claimed.",
            "failure:cargo",
        )];
        let merged = improve_plan::merge(&text, &items).unwrap();
        let mut plan = SavedPlan {
            grade: "A".into(),
            target: "a.md".into(),
            old_sha256: sha_hex(text.as_bytes()),
            new_sha256: sha_hex(merged.as_bytes()),
            new_lines: merged.lines().count(),
            items: vec![saved_of(&items[0])],
            plan_digest: "sha256:d1".into(),
        };
        let rebuilt = plan
            .items
            .iter()
            .map(saved_item)
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let (verified, lines) =
            verified_merge(&plan, &text, &rebuilt).expect("an honest plan verifies");
        assert_eq!(verified, merged);
        assert_eq!(
            lines,
            merged.lines().count(),
            "the merged count is measured"
        );
        // Merged bytes that are not the plan's new bytes are stale.
        plan.new_sha256 = "2".repeat(64);
        assert_eq!(
            verified_merge(&plan, &text, &rebuilt)
                .map_err(|f| f.reason)
                .unwrap_err(),
            STALE_PLAN
        );
        // The self-asserted new_lines is a consistency check: a wrong count refuses.
        plan.new_sha256 = sha_hex(merged.as_bytes());
        plan.new_lines += 1;
        assert_eq!(
            verified_merge(&plan, &text, &rebuilt)
                .map_err(|f| f.reason)
                .unwrap_err(),
            STALE_PLAN
        );
        // Grade B verifies the same bytes when the block borders hold.
        plan.new_lines = merged.lines().count();
        plan.grade = "B".into();
        assert!(verified_merge(&plan, &text, &rebuilt).is_ok());
    }

    #[test]
    fn improve_apply_the_recomputed_digest_binds_the_saved_items() {
        let items = vec![item_of("i1", "R", "W", "s")];
        let mut plan = plan_of("a.md", "", 1, 12);
        plan.plan_digest =
            improve_plan::plan_digest("a.md", &plan.old_sha256, &plan.new_sha256, "b", &items);
        assert!(
            digest_failure(&plan, Some("b"), &items).is_none(),
            "an honest plan binds its items"
        );
        // Another item set under the saved digest no longer binds: refused.
        let other = vec![item_of("i2", "R", "W", "s")];
        assert_eq!(
            digest_failure(&plan, Some("b"), &other).map(|f| f.reason),
            Some(STALE_PLAN)
        );
        // A baseline that no longer resolves is skipped: the ownership failure refuses.
        assert!(digest_failure(&plan, None, &other).is_none());
    }

    #[test]
    fn improve_apply_the_region_check_holds_the_block_borders() {
        let begin = improve_plan::BEGIN;
        let end = improve_plan::END;
        let old = format!("head\n{begin}\nold\n{end}\ntail\n");
        let merged = format!("head\n{begin}\nold\nnew\n{end}\ntail\n");
        assert!(region_unchanged(&old, &merged));
        // A byte outside the block is a broken structure.
        let broken = format!("head changed\n{begin}\nold\nnew\n{end}\ntail\n");
        assert!(!region_unchanged(&old, &broken));
        let broken = format!("head\n{begin}\nold\nnew\n{end}\ntail changed\n");
        assert!(!region_unchanged(&old, &broken));
        // A file without the block gains one; the merged digest is then the check.
        assert!(region_unchanged("plain\n", "plain\n\nnew block\n"));
        // One marker only is a broken structure.
        assert_eq!(outside_block(&format!("{begin}\nx\n")), None);
    }
}
