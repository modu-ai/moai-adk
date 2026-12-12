//! The ledger row of the check runner (SPEC-20261206-batch-runner-row).
//!
//! `moai check affected` writes `<out>/summary.txt`, a file the lane owns and can write by hand.
//! A batch that skips its wide check on such a file would let a made-up PASS open the gate. The
//! runner therefore appends one `check.run` event row when it ends: the head and the base its
//! summary line names and the sha256 digest of that line. A batch reuses a lane's file only when a
//! row names the file's head and holds the digest of the file's line ([`confirms`]).
//!
//! This ties the reuse to a tool-written record. It is no signature: a session that can write the
//! ledger file itself can write the row too (SPEC Non-goals).

use rusqlite::params;
use serde_json::{json, Value};
use std::path::Path;

/// The `event.kind` of a runner row.
pub const KIND: &str = "check.run";

/// The `event.actor` of a runner row.
const ACTOR: &str = "check-affected";

/// Why a lane's file is not confirmed by the ledger. The words are the `why` of `receipts_refused`.
pub const NO_ROW: &str = "no_runner_row";
pub const DIGEST_DIFFERS: &str = "digest_differs";
pub const LEDGER_UNREADABLE: &str = "ledger_unreadable";

/// The sha256 digest of a summary line, read the same way when the row is written and when the
/// file is read back: the line without its closing line feed.
pub fn line_digest(line: &str) -> String {
    crate::digest(line.strip_suffix('\n').unwrap_or(line).as_bytes())
}

/// The value of the first `<key>=` word of a summary line.
fn word<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key}=");
    line.split(' ')
        .find_map(|w| w.strip_prefix(prefix.as_str()))
}

/// Appends the `check.run` row of a finished run: `summary` is the line the run wrote to `out`.
/// The event key names the head and the digest, so the same line is written once. Answers what to
/// put in the run's answer (`written`, or the reason none was); a failure never changes the result
/// of the run it follows.
pub fn record(project: &Path, home: &Path, out: &Path, summary: &str) -> Value {
    record_with(project, home, out, summary, None)
}

/// [`record`] for the landing batch's own full-set PASS (SPEC-20261210-land-delta REQ-4): the
/// payload names `pick: "full"`, the mark the cadence reader counts landings after. Rows without
/// the mark — the runner's own rows, which name no pick — are no full-set records.
pub fn record_full(project: &Path, home: &Path, out: &Path, summary: &str) -> Value {
    record_with(project, home, out, summary, Some("full"))
}

fn record_with(
    project: &Path,
    home: &Path,
    out: &Path,
    summary: &str,
    pick: Option<&str>,
) -> Value {
    let line = summary.strip_suffix('\n').unwrap_or(summary);
    let (Some(head), Some(base)) = (word(line, "head"), word(line, "base")) else {
        return json!({"written": false, "why": "the summary line names no head or no base"});
    };
    let digest = line_digest(line);
    let mut payload = json!({
        "head": head, "base": base, "summary_digest": digest, "out": out.to_string_lossy(),
    });
    if let Some(pick) = pick {
        payload["pick"] = json!(pick);
    }
    let key = format!("{KIND}:{head}:{digest}");
    let wrote = crate::card::command::open_for_write(project, home).and_then(|(_, mut ledger)| {
        ledger
            .with_write_tx(|tx, now| {
                tx.execute(
                    "INSERT OR IGNORE INTO event (event_key, at, actor, card_id, kind, payload) \
                     VALUES (?1, ?2, ?3, NULL, ?4, ?5)",
                    params![key, now, ACTOR, KIND, payload.to_string()],
                )?;
                Ok(())
            })
            .map_err(|e| e.to_string())
    });
    match wrote {
        Ok(()) => json!({"written": true, "head": head, "digest": digest}),
        Err(why) => json!({"written": false, "why": why}),
    }
}

/// Whether the ledger holds a runner row for the head `head12` whose digest is that of `line`:
/// `Ok` when it does, else the reason as one of [`NO_ROW`], [`DIGEST_DIFFERS`] and
/// [`LEDGER_UNREADABLE`]. Nothing is written.
pub fn confirms(project: &Path, home: &Path, head12: &str, line: &str) -> Result<(), &'static str> {
    let id = crate::ledger::command::project_id_of(project).map_err(|_| LEDGER_UNREADABLE)?;
    let ledger = crate::ledger::open_read_only(home, &id).map_err(|_| LEDGER_UNREADABLE)?;
    let mut stmt = ledger
        .conn()
        .prepare(
            "SELECT json_extract(payload, '$.summary_digest') FROM event \
             WHERE kind = ?1 AND json_extract(payload, '$.head') = ?2",
        )
        .map_err(|_| LEDGER_UNREADABLE)?;
    let digests: Vec<Option<String>> = stmt
        .query_map(params![KIND, head12], |r| r.get(0))
        .and_then(|rows| rows.collect())
        .map_err(|_| LEDGER_UNREADABLE)?;
    if digests.is_empty() {
        return Err(NO_ROW);
    }
    let wanted = line_digest(line);
    if digests.iter().flatten().any(|d| *d == wanted) {
        Ok(())
    } else {
        Err(DIGEST_DIFFERS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb targets=2 scans=none \
                        test-threads=4 diff_check=0 fmt=0 test=0 result=PASS";

    #[test]
    fn the_digest_ignores_the_closing_line_feed_only() {
        assert_eq!(line_digest(LINE), line_digest(&format!("{LINE}\n")));
        assert_ne!(
            line_digest(LINE),
            line_digest(&LINE.replace("fmt=0", "fmt=1"))
        );
    }

    #[test]
    fn the_head_and_the_base_come_from_the_line() {
        assert_eq!(word(LINE, "head"), Some("bbbbbbbbbbbb"));
        assert_eq!(word(LINE, "base"), Some("aaaaaaaaaaaa"));
        assert_eq!(word(LINE, "reused_of"), None);
    }

    #[test]
    fn a_line_without_a_head_writes_no_row() {
        let dir = std::env::temp_dir();
        let answer = record(
            &dir,
            &dir,
            &dir,
            "check-affected base=aaaaaaaaaaaa result=PASS",
        );
        assert_eq!(answer["written"], json!(false), "{answer}");
    }
}
