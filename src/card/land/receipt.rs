//! The landing route of a head of tier 0 or 1 that has no verdict on it
//! (SPEC-20261207-lean-checks-auto-landing REQ-9, REQ-11, REQ-12).
//!
//! A head with no verdict at all on it (the card has none, or only for other heads) lands without
//! a second session's PASS when all of this holds, read before anything is written:
//!
//! 1. the newest READY-class note of the card names this exact head and states `audit-tier: 0` or
//!    `1` (no stated tier is tier 2: unknown is audited);
//! 2. the tier by code, the higher of that stated tier and the floor of the paths the head
//!    changes against the integration tip ([`super::check::floor_tier`]), is below 2;
//! 3. a worktree of the repository that has the head as its HEAD holds the receipt of a
//!    card-set check of it: the summary line of `moai check affected` in
//!    `target/check-affected-<head12>/summary.txt`, `result=PASS` for this head with every step
//!    at exit 0, no `stopped_at=`, no `selection=lane` and no result that stands on an earlier run
//!    (`rerun_of=`, `reused_of=`);
//! 4. the weakened-test scan of the head's own diff reads and reports nothing.
//!
//! A head that fails 1 or 2 is not on this route and keeps the refusal of the verdict check. A
//! head on the route that fails 3 is refused with `receipt_missing`, and one that fails 4 with
//! `weakened_test` or `scan_unreadable`: the head is held for a review. A verdict on the head, a
//! FAIL included, is never overridden here: the route is read only when none exists.
//!
//! The receipt file is a check against going on without the run, not a security boundary: like
//! the READY note gate, it can be written by hand.

use super::check::{floor_tier, git_text, Input, Refusal, Relied};
use crate::card::ready_receipt;
use crate::gate;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

/// The summary line is one short line; a larger file is not one.
const MAX_RECEIPT_BYTES: u64 = 4096;

/// What the route decided.
#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    /// The head is not on the route: the verdict check's own refusal stands.
    NotOnRoute,
    /// The head lands on its receipt.
    Relied(Relied),
    /// The head is on the route and is held back, with the reason.
    Held(Refusal),
}

fn short(head: &str) -> &str {
    head.get(..12).unwrap_or(head)
}

/// The newest READY-class note of the card that names `head`: its text, newest first. A note whose
/// first line is a malformed marker names no head.
pub fn ready_note_of(conn: &Connection, card_id: i64, head: &str) -> Result<Option<String>> {
    let name = crate::card::input::card_name(card_id);
    Ok(note_bodies(conn, card_id)?
        .into_iter()
        .find(|body| matches!(ready_receipt::marker_head(body, &name), Ok(Some(h)) if h == head)))
}

/// The head the newest READY-class note of the card names, if it names one.
pub fn newest_ready_head(conn: &Connection, card_id: i64) -> Result<Option<String>> {
    let name = crate::card::input::card_name(card_id);
    Ok(note_bodies(conn, card_id)?
        .iter()
        .find_map(|body| ready_receipt::marker_head(body, &name).ok().flatten()))
}

/// The texts of the notes of the card, newest first.
fn note_bodies(conn: &Connection, card_id: i64) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare("SELECT body FROM card_note WHERE card_id = ?1 ORDER BY note_id DESC")
        .map_err(|e| e.to_string())?;
    let bodies = stmt
        .query_map([card_id], |r| r.get::<_, String>(0))
        .and_then(Iterator::collect::<std::result::Result<Vec<_>, _>>)
        .map_err(|e| e.to_string())?;
    Ok(bodies)
}

/// The worktrees of the repository that have `head` as their HEAD (`git worktree list
/// --porcelain`).
fn worktrees_at(project: &Path, head: &str) -> Result<Vec<PathBuf>> {
    let text = git_text(project, &["worktree", "list", "--porcelain"])?;
    let mut found = Vec::new();
    for block in text.split("\n\n") {
        let path = block.lines().find_map(|l| l.strip_prefix("worktree "));
        let at = block.lines().find_map(|l| l.strip_prefix("HEAD "));
        if let (Some(path), Some(at)) = (path, at) {
            if at == head {
                found.push(PathBuf::from(path));
            }
        }
    }
    Ok(found)
}

/// The text of the receipt file at `path`: a small regular file of UTF-8 text.
fn receipt_text(path: &Path) -> std::result::Result<String, String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err("missing".into()),
        Err(e) => return Err(format!("unreadable ({e})")),
    };
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    if meta.len() > MAX_RECEIPT_BYTES {
        return Err("larger than a receipt line".into());
    }
    let bytes = fs::read(path).map_err(|e| format!("unreadable ({e})"))?;
    String::from_utf8(bytes).map_err(|_| "not UTF-8 text".to_string())
}

/// Whether `line` is the PASS summary of a card-set (or full) check of `head`, in words when it is
/// not. The base the line names is returned.
fn judge_line(line: &str, head: &str) -> std::result::Result<String, String> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    if line.contains('\n') {
        return Err("not one line".into());
    }
    let words: Vec<&str> = line.split(' ').collect();
    if words.first() != Some(&"check-affected") {
        return Err("not a check-affected summary line".into());
    }
    match words.iter().find_map(|w| w.strip_prefix("head=")) {
        Some(named) if named == short(head) => {}
        Some(named) => return Err(format!("names another head ({named})")),
        None => return Err("names no head".into()),
    }
    for word in &words {
        if *word == "selection=lane" {
            return Err("a --lane run checks only a part".into());
        }
        if word.starts_with("rerun_of=") || word.starts_with("reused_of=") {
            return Err("a run that stands on an earlier run's result".into());
        }
        if word.starts_with("stopped_at=") {
            return Err("a run that stopped early".into());
        }
    }
    match ready_receipt::result_of(&words) {
        Ok("PASS") => {}
        Ok(other) => return Err(format!("result={other}")),
        Err(why) => return Err(why.into()),
    }
    // Every step word is `<key>=<exit code>`; the counts are not steps.
    for word in &words {
        if let Some((key, value)) = word.split_once('=') {
            let is_code = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
            if is_code && !["targets", "test-threads", "reuse_wait"].contains(&key) && value != "0"
            {
                return Err(format!("a step did not exit 0 ({word})"));
            }
        }
    }
    match words.iter().find_map(|w| w.strip_prefix("base=")) {
        Some(b) if (12..=40).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_hexdigit()) => {
            Ok(b.to_string())
        }
        Some(b) => Err(format!("names a base that is no commit id ({b})")),
        None => Err("names no base".into()),
    }
}

/// The card-set receipt of `head`: the file and the base its run began at, read from a worktree
/// that has `head` as its HEAD, or in words what each such worktree lacked.
fn card_set_receipt(project: &Path, head: &str) -> std::result::Result<(PathBuf, String), String> {
    let worktrees = worktrees_at(project, head)?;
    let mut seen = Vec::new();
    for wt in &worktrees {
        let path = wt
            .join("target")
            .join(format!("check-affected-{}", short(head)))
            .join("summary.txt");
        match receipt_text(&path).and_then(|text| judge_line(&text, head)) {
            Ok(base) => {
                if git_text(project, &["merge-base", "--is-ancestor", &base, head]).is_ok() {
                    return Ok((path, base));
                }
                seen.push(format!(
                    "{}: base {base} is not an ancestor of the head",
                    path.display()
                ));
            }
            Err(why) => seen.push(format!("{}: {why}", path.display())),
        }
    }
    if worktrees.is_empty() {
        seen.push(format!("no worktree has {head} as its HEAD"));
    }
    Err(seen.join("; "))
}

/// The weakened-test findings of what `head` changes against `tip`, or `None` when the diff cannot
/// be read or is too long to read (unknown is never an empty list).
fn weakened(project: &Path, tip: &str, head: &str) -> Option<Vec<String>> {
    let base = git_text(project, &["merge-base", tip, head]).ok()?;
    let diff = git_text(
        project,
        &[
            "diff",
            "--no-ext-diff",
            "--no-color",
            "--no-renames",
            "--unified=0",
            base.trim(),
            head,
        ],
    )
    .ok()?;
    crate::gate_collect::weakened_in(&diff)
}

/// Decides the route for the head of `input`. A read that fails is `NotOnRoute`: the verdict
/// check's refusal stands and nothing lands.
pub fn route(input: &Input<'_>) -> Route {
    route_inner(input).unwrap_or(Route::NotOnRoute)
}

fn route_inner(input: &Input<'_>) -> Result<Route> {
    // A head the branch already holds has no range from the tip to judge.
    if !input.on_tip {
        return Ok(Route::NotOnRoute);
    }
    let head = input.verdict_head;
    let Some(note) = ready_note_of(input.conn, input.card_id, head)? else {
        return Ok(Route::NotOnRoute);
    };
    let Some(stated) = gate::parse_body_tier(&note).filter(|t| *t <= 1) else {
        return Ok(Route::NotOnRoute);
    };
    let mut tier = floor_tier(input.project, input.tip, head, stated)?;
    if input.head != input.verdict_head {
        let first_parent = format!("{}^1", input.head);
        tier = floor_tier(input.project, &first_parent, input.head, tier)?;
    }
    if tier >= 2 {
        return Ok(Route::NotOnRoute);
    }
    if let Err(why) = card_set_receipt(input.project, head) {
        return Ok(Route::Held(Refusal {
            code: "receipt_missing",
            why: format!(
                "the head is tier {tier} and lands on a passing card-set check of this exact \
                 head, and none was found ({why})"
            ),
        }));
    }
    match weakened(input.project, input.tip, head) {
        None => Ok(Route::Held(Refusal {
            code: "scan_unreadable",
            why: "the weakened-test scan of this head cannot be read, so the head is held for a \
                  review"
                .to_string(),
        })),
        Some(findings) if !findings.is_empty() => Ok(Route::Held(Refusal {
            code: "weakened_test",
            why: format!(
                "the head weakens a test ({}), so it is held for a review",
                findings.first().map_or("", String::as_str)
            ),
        })),
        Some(_) => Ok(Route::Relied(Relied {
            event: 0,
            reviewer: "check-receipt".to_string(),
            tier,
            lander: input.lander.map(str::to_string),
            via: Some("receipt"),
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

    fn line(extra: &str) -> String {
        format!(
            "check-affected base=a179a70d217a head=0123456789ab targets=27 scans=listed:16 \
             selection=card diff_check=0 fmt=0 clippy=0 test=0 {extra}result=PASS"
        )
    }

    #[test]
    fn a_card_set_pass_of_this_head_is_a_receipt() {
        assert_eq!(judge_line(&line(""), HEAD), Ok("a179a70d217a".to_string()));
        assert_eq!(
            judge_line(&format!("{}\n", line("")), HEAD),
            Ok("a179a70d217a".to_string())
        );
    }

    #[test]
    fn a_line_that_checks_a_part_or_stands_on_another_run_is_no_receipt() {
        for (extra, word) in [
            ("stopped_at=test_fast ", "stopped"),
            ("rerun_of=/x ", "earlier run"),
            ("reused_of=/x ", "earlier run"),
        ] {
            let why = judge_line(&line(extra), HEAD).unwrap_err();
            assert!(why.contains(word), "{extra}: {why}");
        }
        let part = line("").replace("selection=card", "selection=lane");
        assert!(judge_line(&part, HEAD).is_err());
        let failing = line("").replace("test=0", "test=100");
        assert!(judge_line(&failing, HEAD).unwrap_err().contains("exit 0"));
        let fail = line("").replace("result=PASS", "result=FAIL");
        assert!(judge_line(&fail, HEAD).unwrap_err().contains("result=FAIL"));
        let other = line("").replace("head=0123456789ab", "head=ffffffffffff");
        assert!(judge_line(&other, HEAD)
            .unwrap_err()
            .contains("another head"));
        assert!(judge_line("hello", HEAD).is_err());
        assert!(judge_line(&format!("{}\nsecond", line("")), HEAD).is_err());
    }
}
