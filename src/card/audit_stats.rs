//! What `moai card audit-stats` and `moai card exposed` do (card C-935): how well the review
//! filters, counted per period from the ledger.
//!
//! `card verdict` records the defects a reviewer found and whether the findings were written
//! first (`defects`, `findings_first` of the `card.verdict` payload); `card exposed` records a CI
//! or release run that found defects in a card the review had passed (`card.exposed`). `audit-stats`
//! reads both, with the `held` list of each `card.landed` event, and prints for every period:
//! the verdicts (pass, fail), the defects found, the criteria left open after a landed PASS and the
//! defects the runs outside the review exposed. It writes nothing; a project without a ledger
//! prints zeros (`ledger: "absent"`) and nothing is created.
//!
//! One read transaction collects the rows; the periods are computed after it closes. A verdict
//! counts once for each card, head and reviewer, by the newest event, so the same review repeated
//! with other counts is not counted twice.

use super::command::open_for_write;
use super::input::{self, CardRef};
use crate::ledger::workflow::{self, NewExposure, VerdictMeasure, WorkflowError};
use crate::ledger::{self, LedgerError};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

const DAY: i64 = 86_400;
/// The default look-back, in days.
pub const DEFAULT_DAYS: i64 = 28;
/// The longest look-back, in days.
pub const MAX_DAYS: i64 = 3650;

/// The length of one period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bucket {
    Day,
    /// A week from Monday, UTC.
    Week,
}

/// What `card audit-stats` was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub days: i64,
    pub bucket: Bucket,
    /// The time to count back from; the ledger's own clock when `None` (tests pass one).
    pub now: Option<i64>,
}

/// Reads the options: `days` 1 to [`MAX_DAYS`] (default [`DEFAULT_DAYS`]) and `bucket` `day` or
/// `week` (default `week`).
pub fn parse_request(days: Option<i64>, bucket: Option<&str>, now: Option<i64>) -> Result<Request> {
    let days = days.unwrap_or(DEFAULT_DAYS);
    if !(1..=MAX_DAYS).contains(&days) {
        return Err(format!(
            "card audit-stats refused: --days is 1 to {MAX_DAYS}, not {days}"
        ));
    }
    let bucket = match bucket.map(str::trim) {
        None | Some("week") => Bucket::Week,
        Some("day") => Bucket::Day,
        Some(other) => {
            return Err(format!(
                "card audit-stats refused: --bucket is `day` or `week`, not `{other}`"
            ))
        }
    };
    Ok(Request { days, bucket, now })
}

fn db(e: rusqlite::Error) -> String {
    LedgerError::from(e).to_string()
}

/// The start of the period that holds `at` (Unix seconds, UTC). A week starts on Monday; the day
/// count of 1970-01-01, a Thursday, is what the `+ 3` accounts for.
fn bucket_start(at: i64, bucket: Bucket) -> i64 {
    let day = at.div_euclid(DAY);
    match bucket {
        Bucket::Day => day * DAY,
        Bucket::Week => (day - (day + 3).rem_euclid(7)) * DAY,
    }
}

/// `YYYY-MM-DD` of a period start.
fn label(start: i64) -> String {
    let (y, m, d) = crate::headver::civil_from_days(start.div_euclid(DAY));
    format!("{y:04}-{m:02}-{d:02}")
}

/// One verdict as the count reads it.
struct VerdictRow {
    at: i64,
    card: i64,
    head: String,
    reviewer: String,
    pass: bool,
    measure: VerdictMeasure,
}

/// One landing as the count reads it: the criteria the verdicts held open at that landing.
struct LandedRow {
    at: i64,
    card: i64,
    held: i64,
}

/// One CI or release run that exposed defects.
struct ExposedRow {
    at: i64,
    card: i64,
    kind: String,
    run: String,
    defects: i64,
}

#[derive(Default)]
struct Data {
    verdicts: Vec<VerdictRow>,
    landed: Vec<LandedRow>,
    exposed: Vec<ExposedRow>,
    /// The criteria still open of each card that has landed, by card.
    open_now: BTreeMap<i64, i64>,
    unreadable_verdicts: i64,
    unreadable_landed: i64,
    unreadable_exposed: i64,
}

fn parse_verdict(at: i64, actor: &str, card: i64, payload: &str) -> Option<VerdictRow> {
    let v: Value = serde_json::from_str(payload).ok()?;
    let pass = match v.get("verdict")?.as_str()? {
        "pass" => true,
        "fail" => false,
        _ => return None,
    };
    Some(VerdictRow {
        at,
        card,
        head: v.get("head")?.as_str()?.to_string(),
        reviewer: v
            .get("reviewer")
            .and_then(Value::as_str)
            .unwrap_or(actor)
            .to_ascii_lowercase(),
        pass,
        measure: workflow::verdict_measure_of(&v),
    })
}

fn parse_landed(at: i64, card: i64, payload: &str) -> Option<LandedRow> {
    let v: Value = serde_json::from_str(payload).ok()?;
    let held = match v.get("held") {
        None | Some(Value::Null) => 0,
        Some(list) => i64::try_from(list.as_array()?.len()).ok()?,
    };
    Some(LandedRow { at, card, held })
}

fn parse_exposed(at: i64, card: i64, payload: &str) -> Option<ExposedRow> {
    let v: Value = serde_json::from_str(payload).ok()?;
    Some(ExposedRow {
        at,
        card,
        kind: v.get("kind")?.as_str()?.to_string(),
        run: v.get("run")?.as_str()?.to_string(),
        defects: i64::try_from(v.get("defects")?.as_u64()?).ok()?,
    })
}

/// The rows, in one read transaction, and the ledger's clock.
fn read(conn: &Connection) -> Result<(i64, Data)> {
    let tx = conn.unchecked_transaction().map_err(db)?;
    let now: i64 = tx
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(db)?;
    let mut data = Data::default();

    let mut st = tx
        .prepare(
            "SELECT at, actor, card_id, kind, payload FROM event \
             WHERE card_id IS NOT NULL AND kind IN (?1, ?2, ?3) ORDER BY event_id",
        )
        .map_err(db)?;
    let rows = st
        .query_map(
            [
                workflow::VERDICT_KIND,
                "card.landed",
                workflow::EXPOSED_KIND,
            ],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .map_err(db)?;
    for row in rows {
        let (at, actor, card, kind, payload) = row.map_err(db)?;
        match kind.as_str() {
            workflow::VERDICT_KIND => match parse_verdict(at, &actor, card, &payload) {
                Some(v) => data.verdicts.push(v),
                None => data.unreadable_verdicts += 1,
            },
            "card.landed" => match parse_landed(at, card, &payload) {
                Some(l) => data.landed.push(l),
                None => data.unreadable_landed += 1,
            },
            _ => match parse_exposed(at, card, &payload) {
                Some(e) => data.exposed.push(e),
                None => data.unreadable_exposed += 1,
            },
        }
    }
    drop(st);

    let mut st = tx
        .prepare(
            "SELECT card_id, count(*) FROM card_ac WHERE status = 'open' AND card_id IN \
             (SELECT card_id FROM event WHERE kind = 'card.landed' AND card_id IS NOT NULL) \
             GROUP BY card_id",
        )
        .map_err(db)?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
        .map_err(db)?;
    for row in rows {
        let (card, open) = row.map_err(db)?;
        data.open_now.insert(card, open);
    }
    drop(st);
    drop(tx);
    Ok((now, data))
}

/// The numbers of one period, or of all of them.
#[derive(Clone, Copy, Default)]
struct Tally {
    pass: i64,
    fail: i64,
    blocking: i64,
    non_blocking: i64,
    /// The verdicts that recorded defect counts.
    with_defects: i64,
    first_yes: i64,
    first_no: i64,
    held_at_landing: i64,
    landings: i64,
    open_now: i64,
    open_now_cards: i64,
    ci_runs: i64,
    ci_defects: i64,
    release_runs: i64,
    release_defects: i64,
}

impl Tally {
    fn add(&mut self, other: &Tally) {
        self.pass += other.pass;
        self.fail += other.fail;
        self.blocking += other.blocking;
        self.non_blocking += other.non_blocking;
        self.with_defects += other.with_defects;
        self.first_yes += other.first_yes;
        self.first_no += other.first_no;
        self.held_at_landing += other.held_at_landing;
        self.landings += other.landings;
        self.open_now += other.open_now;
        self.open_now_cards += other.open_now_cards;
        self.ci_runs += other.ci_runs;
        self.ci_defects += other.ci_defects;
        self.release_runs += other.release_runs;
        self.release_defects += other.release_defects;
    }

    fn to_json(self) -> Value {
        let verdicts = self.pass + self.fail;
        json!({
            "verdicts": {"pass": self.pass, "fail": self.fail, "total": verdicts},
            "defects": {
                "blocking": self.blocking, "non_blocking": self.non_blocking,
                "recorded": self.with_defects, "unrecorded": verdicts - self.with_defects,
            },
            "findings_first": {
                "yes": self.first_yes, "no": self.first_no,
                "unrecorded": verdicts - self.first_yes - self.first_no,
            },
            "landed_open_criteria": {
                "held_at_landing": self.held_at_landing, "landings": self.landings,
                "open_now": self.open_now, "open_now_cards": self.open_now_cards,
            },
            "exposed": {
                "ci": {"runs": self.ci_runs, "defects": self.ci_defects},
                "release": {"runs": self.release_runs, "defects": self.release_defects},
            },
        })
    }
}

/// The newest verdict of each card, head and reviewer: the rows in event order, a later one
/// replacing an earlier one.
fn newest_verdicts(rows: &[VerdictRow]) -> Vec<&VerdictRow> {
    let mut newest: BTreeMap<(i64, &str, &str), &VerdictRow> = BTreeMap::new();
    for row in rows {
        newest.insert((row.card, row.head.as_str(), row.reviewer.as_str()), row);
    }
    newest.into_values().collect()
}

/// The period of `at` when `at` lies inside the window `(since, now)`, both ends included.
fn slot(
    periods: &mut BTreeMap<i64, Tally>,
    at: i64,
    (since, now): (i64, i64),
    bucket: Bucket,
) -> Option<&mut Tally> {
    if at >= since && at <= now {
        periods.get_mut(&bucket_start(at, bucket))
    } else {
        None
    }
}

/// The periods and their numbers.
fn tally(data: &Data, now: i64, req: &Request) -> BTreeMap<i64, Tally> {
    let since = now - req.days * DAY;
    let mut out: BTreeMap<i64, Tally> = BTreeMap::new();
    // Every period of the window is printed, an empty one with zeros.
    let step = match req.bucket {
        Bucket::Day => DAY,
        Bucket::Week => 7 * DAY,
    };
    let last = bucket_start(now, req.bucket);
    let mut start = bucket_start(since, req.bucket);
    while start <= last {
        out.insert(start, Tally::default());
        start += step;
    }
    let window = (since, now);

    for v in newest_verdicts(&data.verdicts) {
        let Some(t) = slot(&mut out, v.at, window, req.bucket) else {
            continue;
        };
        if v.pass {
            t.pass += 1;
        } else {
            t.fail += 1;
        }
        if let Some((blocking, non_blocking)) = v.measure.defects {
            t.blocking += i64::from(blocking);
            t.non_blocking += i64::from(non_blocking);
            t.with_defects += 1;
        }
        match v.measure.findings_first {
            Some(true) => t.first_yes += 1,
            Some(false) => t.first_no += 1,
            None => {}
        }
    }

    let mut newest_landing: BTreeMap<i64, i64> = BTreeMap::new();
    for l in &data.landed {
        let at = newest_landing.entry(l.card).or_insert(l.at);
        *at = (*at).max(l.at);
        if let Some(t) = slot(&mut out, l.at, window, req.bucket) {
            t.held_at_landing += l.held;
            t.landings += 1;
        }
    }
    // The open criteria are today's: each card counts in the period of its newest landing.
    for (card, open) in &data.open_now {
        let Some(at) = newest_landing.get(card) else {
            continue;
        };
        if let Some(t) = slot(&mut out, *at, window, req.bucket) {
            t.open_now += open;
            t.open_now_cards += 1;
        }
    }

    // A run counts once for each card, kind and run, by its first event.
    let mut seen: BTreeMap<(i64, &str, &str), ()> = BTreeMap::new();
    for e in &data.exposed {
        if seen
            .insert((e.card, e.kind.as_str(), e.run.as_str()), ())
            .is_some()
        {
            continue;
        }
        let Some(t) = slot(&mut out, e.at, window, req.bucket) else {
            continue;
        };
        match e.kind.as_str() {
            "ci" => {
                t.ci_runs += 1;
                t.ci_defects += e.defects;
            }
            "release" => {
                t.release_runs += 1;
                t.release_defects += e.defects;
            }
            _ => {}
        }
    }
    out
}

/// `card audit-stats`. Reads only; a project without a ledger prints zeros (`ledger: "absent"`,
/// exit 0) and nothing is created.
pub fn audit_stats(project: &Path, home: &Path, req: &Request) -> Result<Value> {
    let id = ledger::command::project_id_of(project)?;
    let (state, now, periods, unreadable) = match ledger::open_read_only(home, &id) {
        Ok(ledger) => {
            let (db_now, data) = read(ledger.conn())?;
            let now = req.now.unwrap_or(db_now);
            let unreadable = json!({
                "verdicts": data.unreadable_verdicts, "landed": data.unreadable_landed,
                "exposed": data.unreadable_exposed,
            });
            ("present", Some(now), tally(&data, now, req), unreadable)
        }
        Err(LedgerError::Absent) => (
            "absent",
            None,
            BTreeMap::new(),
            json!({"verdicts": 0, "landed": 0, "exposed": 0}),
        ),
        Err(e) => return Err(e.to_string()),
    };
    let mut total = Tally::default();
    let mut rows = Vec::new();
    for (start, t) in &periods {
        total.add(t);
        let mut row = t.to_json();
        row["start"] = json!(label(*start));
        row["start_unix"] = json!(start);
        rows.push(row);
    }
    let mut totals = total.to_json();
    if let Some(now) = now {
        totals["from"] = json!(label(now - req.days * DAY));
    }
    Ok(json!({
        "action": "audit-stats", "project_id": id, "ledger": state, "writes": false,
        "now": now, "days": req.days,
        "bucket": match req.bucket { Bucket::Day => "day", Bucket::Week => "week" },
        "periods": rows, "total": totals, "unreadable": unreadable,
        "basis": {
            "verdicts": "the newest verdict of each card, head and reviewer, by its time",
            "defects": "the counts the verdicts recorded (card verdict --defects-blocking \
                        and --defects-nonblocking); a verdict without them is `unrecorded`",
            "landed_open_criteria": "held_at_landing is exact: the criteria the verdicts held \
                        open at each landing of the period; open_now is a snapshot of the \
                        criteria open today, counted in the period of the card's newest landing",
            "exposed": "the CI and release runs recorded with `card exposed`, once for each card, \
                        kind and run",
        },
    }))
}

/// What `card exposed` was given.
pub struct ExposedRequest<'a> {
    /// The host's session id, when the session has one (`user` is the actor without one).
    pub session: Option<&'a str>,
    /// `ci` or `release`.
    pub kind: &'a str,
    /// The run as its host names it.
    pub run: &'a str,
    /// How many defects the run exposed.
    pub defects: u32,
    /// The head the run judged; the newest passed head of the card when `None`.
    pub head: Option<&'a str>,
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card exposed refused: {why}")
}

fn is_hash(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `card exposed C-n --kind ci|release --run ID [--defects N] [--head H]`: records that a CI or
/// release run found `defects` defects in a card whose head the review passed. The same card,
/// kind and run again writes nothing.
pub fn record_exposed(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &ExposedRequest<'_>,
) -> Result<Value> {
    let card = match input::parse_ref(reference).map_err(refused)? {
        CardRef::Id(n) => n,
        CardRef::SourceNumber(_) => {
            return Err(refused(
                "name the card by its C-number (`card show #N` finds it)",
            ))
        }
    };
    if !workflow::EXPOSURE_KINDS.contains(&req.kind) {
        return Err(refused(format!(
            "--kind is `ci` or `release`, not `{}`",
            req.kind
        )));
    }
    if req.run.trim().is_empty() {
        return Err(refused("--run names the run that exposed the defects"));
    }
    if let Some(head) = req.head {
        if !is_hash(head) {
            return Err(refused(format!(
                "--head must be a full commit id (40 lowercase hex), not `{head}`"
            )));
        }
    }
    let at = input::secret_positions(req.run);
    if !at.is_empty() {
        return Err(refused(format!(
            "the run has {}",
            input::secret_refusal(&at)
        )));
    }
    let (id, mut ledger) = open_for_write(project, home)?;
    let recorded = workflow::record_exposure(
        &mut ledger,
        card,
        &NewExposure {
            kind: req.kind,
            run: req.run,
            head: req.head,
            defects: req.defects,
            actor: req.session.unwrap_or("user"),
        },
    )
    .map_err(|e| match e {
        WorkflowError::InvalidInput(why) => refused(why),
        other => other.to_string(),
    })?;
    let mut answer = json!({
        "action": "exposed", "project_id": id,
        "name": input::card_name(card), "card_id": card,
        "event": recorded.event_id, "written": recorded.written,
        "kind": req.kind, "run": req.run, "head": recorded.head,
        "events": u8::from(recorded.written), "writes": recorded.written,
    });
    // A repeat answers the first event, whose count may differ from the one just given.
    if recorded.written {
        answer["defects"] = json!(req.defects);
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks_start_on_monday_utc() {
        // 2026-12-07 was a Monday (the Sunday before it is 2026-12-06).
        let monday = 1_796_601_600; // 2026-12-07 00:00:00 UTC
        assert_eq!(label(monday), "2026-12-07");
        assert_eq!(bucket_start(monday, Bucket::Week), monday);
        assert_eq!(bucket_start(monday - 1, Bucket::Week), monday - 7 * DAY);
        assert_eq!(
            bucket_start(monday + 6 * DAY + 86_399, Bucket::Week),
            monday
        );
        assert_eq!(
            bucket_start(monday + 7 * DAY, Bucket::Week),
            monday + 7 * DAY
        );
        assert_eq!(bucket_start(monday + 5, Bucket::Day), monday);
    }

    #[test]
    fn the_options_are_read_with_their_limits() {
        assert_eq!(parse_request(None, None, None).unwrap().days, DEFAULT_DAYS);
        assert_eq!(parse_request(Some(1), Some("day"), None).unwrap().days, 1);
        assert_eq!(
            parse_request(Some(MAX_DAYS), None, None).unwrap().days,
            MAX_DAYS
        );
        assert!(parse_request(Some(0), None, None).is_err());
        assert!(parse_request(Some(MAX_DAYS + 1), None, None).is_err());
        assert!(parse_request(None, Some("month"), None).is_err());
    }
}
