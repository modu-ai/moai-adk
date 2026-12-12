//! `lane-limit-resume` (SPEC-20261129-lane-limit-resume): the lanes a GLM usage limit stopped,
//! their reset instant in UTC and, once per limit, the handover of a due lane to the leader.
//! The screen reading is `lane_screen`'s and the `orca` calls are `lane_send`'s; this file calls
//! only `terminal list` and `terminal read` and never types into a terminal.

use moai_cli::forge::policy::{format_utc, parse_utc};
use moai_cli::lane_status::lane_screen::{self, Reset, ScanLimits, State};
use moai_cli::lane_status::lane_send::{check_handle, read_checked, Orca, ProcessOrca};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Report lanes a GLM usage limit stopped
///
/// Reads `orca terminal list --json` and each listed screen (`orca terminal read`, at most 200
/// screens, none started after 120 seconds). A terminal whose last 12 non-blank rows hold a GLM usage-limit
/// row (`[1308]` or `[1310]` with `reset at YYYY-MM-DD HH:MM:SS`) is listed with its handle,
/// title, branch, status and reset instant in UTC; a time with no zone is read as UTC+8 and the
/// answer says so. The status is `waiting` before that instant. From that instant it is `due`
/// when the screen, read with the word `limit` masked, waits at its input line, and otherwise
/// the state of that screen. `--claim --terminal <handle>` records a due terminal under the
/// primary checkout's state folder (`local/state/lane-limit-resume/`) and answers `claimed`;
/// later runs answer `already_claimed` with the recorded time. A terminal that cannot be judged
/// is listed in `skipped` with the reason. Types nothing into a terminal and sends no message;
/// deletes and overwrites no file. `MOAI_ORCA_BIN` overrides the program and
/// `MOAI_ORCA_TIMEOUT_SECS` the 15 second limit per call.
#[derive(clap::Args)]
pub struct Args {
    /// Record the due terminal that `--terminal` names as handed over.
    #[arg(long)]
    claim: bool,
    /// The terminal to claim, such as `term_123`.
    #[arg(long, requires = "claim", allow_hyphen_values = true)]
    terminal: Option<String>,
    /// The time to take as now, `YYYY-MM-DDTHH:MM:SSZ` (default: the clock).
    #[arg(long)]
    now: Option<String>,
    /// A folder of the repository whose primary checkout keeps the records.
    #[arg(long, default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "lane.limit_resume";

/// The codes a GLM usage-limit row carries.
const CODES: [&str; 2] = ["[1308]", "[1310]"];

/// A limit row counts within this many non-blank rows from the bottom of the screen; one further
/// up has scrolled away and is not what the lane shows now.
const WINDOW: usize = 12;

/// The zone a reset time without one is read in. Observed on 2026-11-19; Z.ai's error table
/// names no zone.
const ASSUMED_ZONE: &str = "UTC+8";

/// Seconds the screen reads may take in all.
const SCAN_SECONDS: u64 = 120;

const NO_FULL_DATE: &str =
    "the limit row has no full date and time after `reset at` (YYYY-MM-DD HH:MM:SS)";

fn clock(now: Option<&str>) -> Result<i64, String> {
    match now {
        Some(s) => Ok(parse_utc(s).ok_or("--now must be YYYY-MM-DDTHH:MM:SSZ")?),
        None => Ok(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "the clock is before 1970")?
            .as_secs() as i64),
    }
}

/// The record folder in the primary checkout of the repository of `project`.
fn records_dir(project: &Path) -> Result<PathBuf, String> {
    let common = moai_cli::card::guard::common_dir_of(project)?;
    let common = common
        .canonicalize()
        .map_err(|e| format!("the repository's git folder cannot be read: {}", e.kind()))?;
    let primary = common
        .parent()
        .filter(|_| common.file_name().is_some_and(|n| n == ".git"))
        .ok_or("the primary checkout cannot be told: the git folder is not named `.git`")?;
    Ok(moai_cli::state_root::write_path(primary, "state").join("lane-limit-resume"))
}

/// Whether `text` is `YYYY-MM-DD` (month and day of one or two digits).
fn full_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    parts.len() == 3
        && parts.iter().all(|p| digits(p))
        && parts[0].len() == 4
        && parts[1].len() <= 2
        && parts[2].len() <= 2
}

/// The reset instant one limit row states, and whether its time had no zone.
fn read_row(row: &str, now: i64) -> Result<(i64, bool), &'static str> {
    const AT: &str = "reset at ";
    let at = row.to_ascii_lowercase().find(AT).ok_or(NO_FULL_DATE)?;
    let tokens: Vec<&str> = row[at + AT.len()..].split_whitespace().collect();
    let (Some(date), Some(time)) = (tokens.first(), tokens.get(1)) else {
        return Err(NO_FULL_DATE);
    };
    let time = time.trim_end_matches(['.', ',', ';']);
    if !full_date(date) || !time.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(NO_FULL_DATE);
    }
    let zoneless = time.bytes().all(|b| b.is_ascii_digit() || b == b':')
        && tokens[2..]
            .iter()
            .all(|t| t.chars().all(|c| "().,;∙·".contains(c)));
    let text = if zoneless {
        format!("{AT}{date} {time} {ASSUMED_ZONE}")
    } else {
        row[at..].to_string()
    };
    match lane_screen::parse_reset(&text, now) {
        Reset::Utc(t) => Ok((t, zoneless)),
        Reset::Unknown { why, .. } => Err(why),
    }
}

/// The newest GLM usage-limit row in the last [`WINDOW`] non-blank rows, read; `None` when the
/// screen holds no such row.
fn limit_reset(rows: &[String], now: i64) -> Option<Result<(i64, bool), &'static str>> {
    rows.iter()
        .rev()
        .filter(|r| !r.trim().is_empty())
        .take(WINDOW)
        .find(|r| CODES.iter().any(|code| r.contains(code)))
        .map(|r| read_row(r, now))
}

/// `row` with every `limit`, in any case, blanked, so the classifier reads what the screen waits
/// for instead of stopping at the usage-limit message.
fn mask_limit(row: &str) -> String {
    const WORD: &str = "limit";
    let mut out = row.to_string();
    for (at, _) in row.to_ascii_lowercase().match_indices(WORD) {
        out.replace_range(at..at + WORD.len(), "_____");
    }
    out
}

/// Creates the record as a new file; `false` when it is already there. Nothing is overwritten.
fn write_record(path: &Path, body: &Value) -> Result<bool, String> {
    let failed = |e: std::io::Error| {
        format!(
            "the claim was not recorded: {}: {}; send nothing",
            path.display(),
            e.kind()
        )
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(failed(e)),
    };
    writeln!(file, "{body}").map_err(failed)?;
    Ok(true)
}

/// The time an existing record names, `null` when it cannot be read.
fn claimed_at(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map_or(Value::Null, |v| v["claimed_at"].clone())
}

pub fn run(args: Args) -> Result<Value, String> {
    // Refusals come before any `orca` call.
    let claim = match (args.claim, args.terminal.as_deref()) {
        (true, None) => {
            return Err("--claim needs --terminal <handle>: one lane is claimed at a time".into())
        }
        (true, Some(handle)) => {
            check_handle(handle)
                .map_err(|d| d.trim_start_matches("lane send refused: ").to_string())?;
            Some(handle)
        }
        (false, _) => None,
    };
    let now = clock(args.now.as_deref())?;
    let records = records_dir(&args.project)?;

    let orca = ProcessOrca::from_env();
    let limits = ScanLimits {
        deadline: Some((
            Instant::now() + Duration::from_secs(SCAN_SECONDS),
            SCAN_SECONDS,
        )),
        max_terminals: None,
    };
    let list = orca.list().map_err(|d| lane_screen::list_error(&d))?;
    // `scan` checks the list, reads the screens under the time limit and makes the titles safe to
    // show; the raw screen of each terminal is kept for the reading below.
    let mut screens: HashMap<String, String> = HashMap::new();
    let scanned = lane_screen::scan(
        &list,
        &mut |handle| {
            let out = read_checked(&orca, handle)?;
            screens.insert(handle.to_string(), out.clone());
            Ok(out)
        },
        now,
        &limits,
    )?;
    let listed: Value =
        serde_json::from_str(&list).map_err(|_| lane_screen::list_error("not JSON"))?;
    let (Some(listed), Some(rows)) = (
        listed["result"]["terminals"].as_array(),
        scanned["terminals"].as_array(),
    ) else {
        return Err(lane_screen::list_error(
            "the answer holds no `terminals` list",
        ));
    };

    let mut terminals = Vec::new();
    let mut skipped = Vec::new();
    // Both lists hold the listed terminals in the same order.
    for (term, row) in listed.iter().zip(rows) {
        let raw = term["handle"].as_str();
        // The exact handle is what `--terminal` takes; any other text is shown as `scan` made it.
        let handle = match raw.filter(|h| check_handle(h).is_ok()) {
            Some(h) => json!(h),
            None => row["handle"].clone(),
        };
        let skip =
            |reason: Value| json!({"handle": handle, "title": row["title"], "reason": reason});
        let Some((raw, out)) = raw.and_then(|h| screens.get(h).map(|out| (h, out))) else {
            skipped.push(skip(row["reason"].clone()));
            continue;
        };
        let screen = lane_screen::read_input(out);
        if screen.source != "orca:screen" || screen.verdict.is_some() {
            skipped.push(skip(row["reason"].clone()));
            continue;
        }
        let (reset, zoneless) = match limit_reset(&screen.rows, now) {
            None => continue,
            Some(Err(why)) => {
                skipped.push(skip(json!(why)));
                continue;
            }
            Some(Ok(found)) => found,
        };
        let masked: Vec<String> = screen.rows.iter().map(|r| mask_limit(r)).collect();
        let state = lane_screen::classify(&masked).state;
        let record = records.join(format!("{raw}.{reset}.json"));
        let mut claimed = Value::Null;
        let status = if std::fs::symlink_metadata(&record).is_ok() {
            claimed = claimed_at(&record);
            "already_claimed"
        } else if reset > now {
            "waiting"
        } else if state != State::Idle {
            state.as_str()
        } else if claim != Some(raw) {
            "due"
        } else {
            let body = json!({
                "terminal": raw,
                "reset_utc": format_utc(reset),
                "claimed_at": format_utc(now),
            });
            if write_record(&record, &body)? {
                claimed = json!(format_utc(now));
                "claimed"
            } else {
                claimed = claimed_at(&record);
                "already_claimed"
            }
        };
        terminals.push(json!({
            "handle": handle,
            "title": row["title"],
            "branch": row["branch"],
            "status": status,
            "state": state.as_str(),
            "reset": {
                "utc": format_utc(reset),
                "assumed_zone": zoneless.then_some(ASSUMED_ZONE),
            },
            "claimed_at": claimed,
        }));
    }
    Ok(json!({
        "now": format_utc(now),
        "terminals": terminals,
        "skipped": skipped,
        "total": scanned["total"],
        "truncated": scanned["truncated"],
    }))
}
