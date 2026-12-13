//! The verdict check of `card land` (SPEC-20261123-landing-reads-verdict): whether the exact
//! candidate head has an independent PASS in the verdict events of the card, read before the
//! landing writes anything.
//!
//! The rules, in the order a PASS meets them:
//!
//! 1. the card has verdict events at all (`no_verdict`) and some for this head
//!    (`verdict_other_head`);
//! 2. no reviewer's newest verdict on the head is a FAIL (`verdict_fail`; the rule of the pull
//!    request gate, SPEC D-4);
//! 3. the authors of the head are known (`authors_unknown`): a commit of the range that counts as
//!    authored carries a `Moai-Session` trailer. A merge commit whose tree is the clean merge of
//!    its two parents is a join and is no authorship (D-10);
//! 4. the reviewer is none of the authors and held no reservation of the card (`self_verdict`);
//! 5. the effective tier is the higher of the stated tier and the floor of the changed paths
//!    (`gate::tier_of`); at tier 1 and 2 the reviewer is not the lander, and a landing with no
//!    session cannot be told from the reviewer (`lander_review`, D-11);
//! 6. at tier 1 and 2 the PASS cites a receipt of this head with a step and every step at exit 0
//!    (`receipt_missing`).
//!
//! A reader that cannot read git or the ledger answers an error text, never a verdict: enforce
//! mode refuses with it, observe mode reports it as `would_refuse` with the code
//! `check_unreadable` and the landing goes on.

use crate::audit_gate::sessions_of;
use crate::gate;
use crate::landcore;
use crate::ledger::workflow::{self, VerdictEvent};
use crate::trailers;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// What `work_flow.land_verdict` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Report the refusal the landing would get and land as before.
    Observe,
    /// Refuse.
    Enforce,
}

/// The mode of the project: the profile's `work_flow.land_verdict`, `observe` when it names none.
pub fn mode(project: &Path) -> Result<Mode> {
    let (profile, _) = crate::profile::read_profile(project)
        .map_err(|_| "the project profile cannot be read".to_string())?;
    Ok(
        match profile.work_flow.and_then(|w| w.land_verdict).as_deref() {
            Some("enforce") => Mode::Enforce,
            _ => Mode::Observe,
        },
    )
}

/// The verdict a landing relied on, as the start row, the landing event and the answer name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relied {
    pub event: i64,
    pub reviewer: String,
    /// The effective tier.
    pub tier: u8,
    pub lander: Option<String>,
    /// `Some("receipt")` for a head of tier 0 or 1 that landed on its card-set check with no
    /// verdict on it ([`super::receipt`]); `event` is 0 then and `reviewer` names no session.
    pub via: Option<&'static str>,
}

impl Relied {
    pub fn json(&self) -> Value {
        let mut out = json!({
            "event": self.event, "reviewer": self.reviewer, "tier": self.tier,
            "lander": self.lander,
        });
        if let Some(via) = self.via {
            out["via"] = json!(via);
        }
        out
    }
}

/// A refusal: its code and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub why: String,
}

impl Refusal {
    fn new(code: &'static str, why: impl Into<String>) -> Self {
        Refusal {
            code,
            why: why.into(),
        }
    }

    pub fn json(&self) -> Value {
        json!({"code": self.code, "why": self.why})
    }

    pub fn text(&self) -> String {
        format!("{}: {}", self.code, self.why)
    }
}

/// What the check decided.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Relied(Relied),
    Refused(Refusal),
}

/// What the check reads.
pub struct Input<'a> {
    pub project: &'a Path,
    pub conn: &'a Connection,
    pub card_id: i64,
    /// The candidate head, 40 lowercase hex.
    pub head: &'a str,
    /// The head the verdict events name: the candidate itself, or the audited head a clean join
    /// candidate was made of (SPEC-20261124-card-select-batch-land D-5).
    pub verdict_head: &'a str,
    /// The integration tip read for this landing.
    pub tip: &'a str,
    /// Whether the head stands on the tip (the landing moves the branch); false when the head is
    /// already inside it.
    pub on_tip: bool,
    /// The session that runs the landing, when it has one.
    pub lander: Option<&'a str>,
}

fn same_session(a: &str, b: &str) -> bool {
    trailers::same_identity(a, b)
}

/// What the landing reads before its first write.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// The verdict the landing relies on (the `Relied` object of [`Relied::json`], or the object
    /// the start row of an earlier call names).
    pub relied: Option<Value>,
    /// In observe mode, the refusal the landing would have had: `{code, why}`.
    pub would_refuse: Option<Value>,
}

/// The code `would_refuse` carries in observe mode when the check could not read git or the
/// ledger (REQ-14): the landing goes on as it did before the check existed.
pub const CHECK_UNREADABLE: &str = "check_unreadable";

/// The verdict step of a landing (REQ-6, REQ-14, REQ-15).
///
/// A head the integration branch already holds (`on_tip` is false) is closed on the verdict its
/// start row names, so a FAIL recorded after the move does not stop the close (REQ-17). A head that
/// still stands on the tip has not moved the branch, whatever an earlier call that was stopped
/// before the move wrote: its verdicts are judged again now, so a FAIL recorded in between refuses
/// (REQ-8).
///
/// A refusal is an `Err` in enforce mode. In observe mode it is reported in `would_refuse`, and so
/// is a git or ledger read that failed inside the check, as [`CHECK_UNREADABLE`].
pub fn read(input: &Input<'_>, mode: Mode) -> Result<Reading> {
    read_start_row(input, mode, false)
}

/// [`read`] for a call that closes the card with nothing held: a start row's PASS that held a
/// criterion never closes it, so the verdicts are judged again once the hold is released
/// (SPEC-20261126-land-open-criteria).
pub fn read_for_close(input: &Input<'_>, mode: Mode) -> Result<Reading> {
    read_start_row(input, mode, true)
}

/// Whether the verdict `named` by a start row holds a criterion.
fn named_holds(input: &Input<'_>, named: &Value) -> Result<bool> {
    let events = workflow::verdict_events(input.conn, input.card_id).map_err(|e| e.to_string())?;
    Ok(events
        .iter()
        .any(|e| named["event"].as_i64() == Some(e.event_id) && !e.open.is_empty()))
}

fn read_start_row(input: &Input<'_>, mode: Mode, closes: bool) -> Result<Reading> {
    if !input.on_tip {
        if let Some(named) = workflow::land_started_verdict(input.conn, input.card_id, input.head)
            .map_err(|e| e.to_string())?
        {
            if !(closes && named_holds(input, &named)?) {
                return Ok(Reading {
                    relied: Some(named),
                    would_refuse: None,
                });
            }
        }
    }
    let refusal = match judge(input) {
        Ok(Outcome::Relied(relied)) => {
            return Ok(Reading {
                relied: Some(relied.json()),
                would_refuse: None,
            })
        }
        Ok(Outcome::Refused(refusal)) => refusal,
        Err(why) => match mode {
            Mode::Enforce => return Err(why),
            Mode::Observe => Refusal::new(CHECK_UNREADABLE, why),
        },
    };
    match mode {
        Mode::Enforce => Err(refusal.text()),
        Mode::Observe => Ok(Reading {
            relied: None,
            would_refuse: Some(refusal.json()),
        }),
    }
}

/// Decides the landing from the verdict events.
pub fn judge(input: &Input<'_>) -> Result<Outcome> {
    let events = workflow::verdict_events(input.conn, input.card_id).map_err(|e| e.to_string())?;
    let Some(newest_any) = events.last() else {
        return Ok(or_receipt(
            input,
            refused(
                "no_verdict",
                "the card has no verdict record (a session that audited the head records one \
                 with `card verdict`; the text of a note is not read)",
            ),
        ));
    };
    let on_head: Vec<&VerdictEvent> = events
        .iter()
        .filter(|e| e.head == input.verdict_head)
        .collect();
    if on_head.is_empty() {
        return Ok(or_receipt(
            input,
            refused(
                "verdict_other_head",
                format!(
                    "the card has verdicts only for other heads; the newest is for {} (a \
                     verdict names one exact head)",
                    newest_any.head
                ),
            ),
        ));
    }
    // Each reviewer's newest verdict on the head, newest first.
    let mut newest: Vec<&VerdictEvent> = Vec::new();
    for event in on_head.iter().rev() {
        if !newest
            .iter()
            .any(|n| n.reviewer.eq_ignore_ascii_case(&event.reviewer))
        {
            newest.push(event);
        }
    }
    if let Some(fail) = newest.iter().find(|e| !e.pass) {
        return Ok(refused(
            "verdict_fail",
            format!(
                "the newest verdict of {} on this head is FAIL (event {}); the same reviewer \
                 passes it with a later verdict",
                fail.reviewer, fail.event_id
            ),
        ));
    }
    let mut first: Option<Refusal> = None;
    for event in newest {
        match judge_pass(input, event)? {
            Ok(relied) => return Ok(Outcome::Relied(relied)),
            Err(refusal) => {
                first.get_or_insert(refusal);
            }
        }
    }
    let refusal = first.unwrap_or_else(|| Refusal::new("no_verdict", "no PASS on this head"));
    Ok(Outcome::Refused(refusal))
}

fn refused(code: &'static str, why: impl Into<String>) -> Outcome {
    Outcome::Refused(Refusal::new(code, why))
}

/// A head with no verdict on it: the route of a head of tier 0 or 1 that lands on its card-set
/// check ([`super::receipt::route`], SPEC-20261207-lean-checks-auto-landing REQ-11), or `refusal`
/// when the head is not on that route. Called only when the card has no verdict for this head.
fn or_receipt(input: &Input<'_>, refusal: Outcome) -> Outcome {
    match super::receipt::route(input) {
        super::receipt::Route::NotOnRoute => refusal,
        super::receipt::Route::Relied(relied) => Outcome::Relied(relied),
        super::receipt::Route::Held(held) => Outcome::Refused(held),
    }
}

/// One PASS against rules 3 to 6: `Ok(Ok(..))` relies on it, `Ok(Err(..))` is its refusal.
fn judge_pass(
    input: &Input<'_>,
    event: &VerdictEvent,
) -> Result<std::result::Result<Relied, Refusal>> {
    // The range the head added: from the tip when the landing moves the branch, from the base
    // the reviewer named when the head is already inside it (D-12).
    let range_base = if input.on_tip {
        input.tip
    } else {
        event.base.as_str()
    };
    let authors = authors_of(input.project, range_base, input.verdict_head)?;
    if !authors.any_trailer {
        return Ok(Err(Refusal::new(
            "authors_unknown",
            format!(
                "no commit between {range_base} and the head that counts as authored carries a \
                 `Moai-Session` trailer, so the authors of the head are unknown"
            ),
        )));
    }
    let holders =
        workflow::reservation_holders(input.conn, input.card_id).map_err(|e| e.to_string())?;
    if authors
        .sessions
        .iter()
        .chain(holders.iter())
        .any(|a| same_session(a, &event.reviewer))
    {
        return Ok(Err(Refusal::new(
            "self_verdict",
            format!(
                "the PASS of {} comes from a session that wrote a commit of the head or held a \
                 reservation of the card",
                event.reviewer
            ),
        )));
    }
    let mut tier = floor_tier(input.project, range_base, input.verdict_head, event.tier)?;
    // A landing that writes a join also writes what the merge made of the head's changes (a tip
    // rename, another merge base), so that range raises the tier too
    // (SPEC-20261130-land-floor-merge-bases REQ-1). Its first parent, not the tip: in a batch the
    // heads before this one are on that side.
    if input.on_tip && input.head != input.verdict_head {
        let first_parent = format!("{}^1", input.head);
        tier = floor_tier(input.project, &first_parent, input.head, tier)?;
    }
    if tier >= 1
        && input
            .lander
            .is_none_or(|lander| same_session(lander, &event.reviewer))
    {
        return Ok(Err(Refusal::new(
            "lander_review",
            format!(
                "the head is tier {tier}: the PASS of {} counts only from a session other than \
                 the one that lands (a landing with no session cannot show that it is another)",
                event.reviewer
            ),
        )));
    }
    if tier >= 1 && !receipt_ok(event) {
        return Ok(Err(Refusal::new(
            "receipt_missing",
            format!(
                "the head is tier {tier}: the PASS must cite a receipt of this head with at \
                 least one step and every step at exit 0"
            ),
        )));
    }
    Ok(Ok(Relied {
        event: event.event_id,
        reviewer: event.reviewer.clone(),
        tier,
        lander: input.lander.map(str::to_string),
        via: None,
    }))
}

fn receipt_ok(event: &VerdictEvent) -> bool {
    event.receipt.as_ref().is_some_and(|r| {
        r.head == event.head && !r.steps.is_empty() && r.steps.iter().all(|s| s.exit == 0)
    })
}

/// One criterion a verdict holds open (SPEC-20261126-land-open-criteria): its number, the
/// reviewer who holds it, that reviewer's verdict event and the head the verdict names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub seq: i64,
    pub reviewer: String,
    pub event: i64,
    pub head: String,
}

impl Hold {
    pub fn json(&self) -> Value {
        json!({"seq": self.seq, "reviewer": self.reviewer, "event": self.event})
    }
}

/// What the verdicts on `heads` hold open: the union of the `open` numbers of each reviewer's
/// newest PASS on each of them, the PASS the landing relies on or not, without the criteria
/// withdrawn since. A reviewer releases its hold with a newer PASS of the same head. Ordered by
/// criterion number, then event. Read in every mode: a hold only keeps a card open.
pub fn held(conn: &Connection, card_id: i64, heads: &[&str]) -> Result<Vec<Hold>> {
    let events = workflow::verdict_events(conn, card_id).map_err(|e| e.to_string())?;
    let mut seen: Vec<(&str, &str)> = Vec::new();
    let mut holds = Vec::new();
    for event in events.iter().rev() {
        if !heads.contains(&event.head.as_str())
            || !event.pass
            || seen.iter().any(|(head, reviewer)| {
                *head == event.head && reviewer.eq_ignore_ascii_case(&event.reviewer)
            })
        {
            continue;
        }
        seen.push((&event.head, &event.reviewer));
        holds.extend(event.open.iter().map(|&seq| Hold {
            seq,
            reviewer: event.reviewer.clone(),
            event: event.event_id,
            head: event.head.clone(),
        }));
    }
    if holds.is_empty() {
        return Ok(holds);
    }
    let mut stmt = conn
        .prepare("SELECT seq FROM card_ac WHERE card_id = ?1 AND status <> 'withdrawn'")
        .map_err(|e| e.to_string())?;
    let standing = stmt
        .query_map([card_id], |r| r.get::<_, i64>(0))
        .and_then(Iterator::collect::<std::result::Result<Vec<_>, _>>)
        .map_err(|e| e.to_string())?;
    holds.retain(|h| standing.contains(&h.seq));
    holds.sort_by_key(|h| (h.seq, h.event));
    Ok(holds)
}

/// The second parent of `commit` when it is a merge of two parents.
pub(crate) fn second_parent(project: &Path, commit: &str) -> Result<Option<String>> {
    let line = landcore::parents_line(project, commit)?;
    let ids: Vec<&str> = line.split_whitespace().collect();
    Ok((ids.len() == 3).then(|| ids[2].to_string()))
}

/// A FAIL on the head recorded after the verdict the landing relied on: `{event, reviewer}` of
/// the newest one (REQ-17). The landing is not undone; the answer names it.
pub fn late_fail(conn: &Connection, card_id: i64, head: &str, after: i64) -> Result<Option<Value>> {
    let events = workflow::verdict_events(conn, card_id).map_err(|e| e.to_string())?;
    Ok(events
        .iter()
        .rev()
        .find(|e| e.head == head && !e.pass && e.event_id > after)
        .map(|e| json!({"event": e.event_id, "reviewer": e.reviewer})))
}

// ---- git ---------------------------------------------------------------------------------------

/// The authors of a range: the `Moai-Session` values of the commits that count as authored.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Authors {
    pub(crate) sessions: Vec<String>,
    /// Whether any commit that counts as authored carries a session trailer.
    pub(crate) any_trailer: bool,
}

/// The text runner for the commands outside the landing files.
pub(crate) use crate::landcore::git_text;

/// The commits of `base..head` that count as authored and their sessions. A merge commit counts
/// as authored unless it is a clean join ([`is_clean_join`]).
pub(crate) fn authors_of(project: &Path, base: &str, head: &str) -> Result<Authors> {
    let range = format!("{base}..{head}");
    let log = landcore::log_messages(project, &range)?;
    let mut authors = Authors::default();
    for record in log.split('\u{1e}') {
        let record = record.trim_start_matches('\n');
        if record.trim().is_empty() {
            continue;
        }
        let mut fields = record.splitn(3, '\u{1f}');
        let (Some(hash), Some(parents), Some(message)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return Err("git log answered a record this check cannot read".to_string());
        };
        let parents: Vec<&str> = parents.split_whitespace().collect();
        if parents.len() == 2 && is_clean_join(project, hash, parents[0], parents[1]) {
            continue;
        }
        let sessions = sessions_of(message);
        authors.any_trailer |= !sessions.is_empty();
        authors.sessions.extend(sessions);
    }
    if !authors.any_trailer {
        let sessions = record_merge_sessions(project, base, head)?;
        authors.any_trailer = !sessions.is_empty();
        authors.sessions.extend(sessions);
    }
    Ok(authors)
}

/// The `Moai-Session` values of `head` when it is a record-only merge of `base..head`
/// (SPEC-20261213-record-merge-authors REQ-1): a merge commit whose tree is the tree of `base`
/// and whose range holds no commit that is not a merge commit, as the merge of `origin/main` into
/// the integration branch after a release is. Every commit of such a range is a clean join, so
/// none counts as authored; the lane that made the record merge signed its own commit, and that
/// session is the author. Any other range answers no session (REQ-3).
fn record_merge_sessions(project: &Path, base: &str, head: &str) -> Result<Vec<String>> {
    let parents = landcore::parents_line(project, head)?;
    // The commit and its two parents on one line.
    if parents.split_whitespace().count() != 3 {
        return Ok(Vec::new());
    }
    if landcore::tree_of(project, head)?.trim() != landcore::tree_of(project, base)?.trim() {
        return Ok(Vec::new());
    }
    let ordinary = git_text(
        project,
        &["rev-list", "--no-merges", &format!("{base}..{head}")],
    )?;
    if !ordinary.trim().is_empty() {
        return Ok(Vec::new());
    }
    let message = git_text(project, &["log", "-1", "--format=%B", head])?;
    Ok(sessions_of(&message))
}

/// Whether the merge commit `commit` is a clean join: its tree is the tree `git merge-tree
/// --write-tree` makes of its two parents. A conflicting merge, an edited one and a git that
/// cannot compute the tree are not joins.
pub(crate) fn is_clean_join(project: &Path, commit: &str, first: &str, second: &str) -> bool {
    let Ok(merged) = landcore::merge_tree_text(project, first, second) else {
        return false;
    };
    let Some(merged) = merged.lines().next().map(str::trim) else {
        return false;
    };
    landcore::tree_of(project, commit).is_ok_and(|tree| tree.trim() == merged)
}

/// The paths of a merge commit that [`join_of`] names before it adds "and N more".
const LISTED_PATHS: usize = 20;

/// How a merge commit stands against the clean merge of its two parents
/// (SPEC-20261125-land-closes-audited-merge).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Join {
    /// Its tree is the tree `git merge-tree --write-tree` makes of the parents.
    Clean,
    /// The parents conflict, so no clean merge exists and the commit holds a resolution.
    Conflicts,
    /// Its tree differs from the clean merge: the first paths that differ and how many there are.
    Differs(Vec<String>, usize),
    /// git could not tell; the reason.
    Unreadable(String),
}

/// Reads how `commit`, a merge of `first` and `second`, stands against their clean merge.
pub(crate) fn join_of(project: &Path, commit: &str, first: &str, second: &str) -> Join {
    let out = match landcore::merge_tree(project, first, second) {
        Ok(out) => out,
        Err(why) => return Join::Unreadable(why),
    };
    match out.status.code() {
        Some(0) => {}
        Some(1) => return Join::Conflicts,
        _ => {
            return Join::Unreadable(format!(
                "git merge-tree failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let Some(merged) = stdout
        .lines()
        .next()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    else {
        return Join::Unreadable("git merge-tree named no tree".to_string());
    };
    let own = match landcore::tree_of(project, commit) {
        Ok(tree) => tree.trim().to_string(),
        Err(why) => return Join::Unreadable(why),
    };
    if own == merged {
        return Join::Clean;
    }
    match landcore::tree_diff_names(project, merged, &own) {
        Ok(text) => {
            let paths: Vec<String> = text
                .split('\0')
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect();
            let total = paths.len();
            Join::Differs(paths.into_iter().take(LISTED_PATHS).collect(), total)
        }
        Err(why) => Join::Unreadable(why),
    }
}

/// The tier a landing judges a head by: the tier the verdict states, raised by the floor of what
/// the head changed since it left `range_base` (the tip's own changes are not the head's). A
/// change that only grows the scan registry does not set the tier 2 floor by its path, the same
/// rule `moai bundle check` and the `audit-gate` job read
/// (SPEC-20261124-registry-line-add-tier REQ-7).
pub fn floor_tier(project: &Path, range_base: &str, head: &str, stated: u8) -> Result<u8> {
    let files_base = landcore::merge_base_text(project, range_base, head)
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| range_base.to_string());
    let paths = changed_paths(project, &files_base, head)?;
    let files = gate::changed_files_with_text(paths, Some(&files_base), head, |rev, path| {
        landcore::regular_file_text(project, rev, path)
    });
    Ok(gate::tier_of_changes(Some(stated), &files))
}

/// The paths `base..head` changes, for the floor of the tier: without rename detection, so a
/// renamed file is listed by its old and its new name (REQ-10).
fn changed_paths(project: &Path, base: &str, head: &str) -> Result<Vec<String>> {
    let out = landcore::changed_names(project, base, head)?;
    Ok(out
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect())
}

// ---- the head a failed check points at (SPEC-20261206-batch-landing-reuse) ------------------------

/// The head a failed check of a batch points at: the card, the failing test that names it and the
/// file that test maps to.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Suspect {
    pub(super) card: String,
    pub(super) test: String,
    pub(super) file: String,
}

/// The most failing tests the estimate reads: a log that fails more says the failure is wide.
const MAX_FAILED: usize = 64;

/// The most bytes of one log file the estimate reads.
const MAX_LOG_BYTES: u64 = 32 * 1024 * 1024;

/// The tests a test log reports as failed, as `(binary, test)`: nextest `FAIL [..] <binary> <test>`
/// lines (a retry's `TRY n` prefix and the `(..)` column that may follow the time are skipped) and
/// libtest `test <name> ... FAILED` lines, whose binary is empty. Each test is listed once, in the
/// order it was first reported.
pub(super) fn failed_tests(log: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in log.lines() {
        let line = line.trim();
        let found = nextest_failure(line).or_else(|| {
            let name = line.strip_prefix("test ")?.strip_suffix(" ... FAILED")?;
            Some((String::new(), name.trim().to_string()))
        });
        if let Some(found) = found {
            if !found.1.is_empty() && !out.contains(&found) {
                out.push(found);
            }
        }
    }
    out
}

fn nextest_failure(line: &str) -> Option<(String, String)> {
    let mut rest = line;
    if let Some(after) = rest.strip_prefix("TRY ") {
        rest = after.split_once(' ')?.1.trim_start();
    }
    let rest = rest.strip_prefix("FAIL [")?;
    let mut rest = rest.split_once(']')?.1.trim_start();
    if rest.starts_with('(') {
        rest = rest.split_once(')')?.1.trim_start();
    }
    let mut words = rest.split_whitespace();
    let binary = words.next()?;
    let test = words.next()?;
    Some((binary.to_string(), test.to_string()))
}

/// The failing tests that the test logs in `folder` report, or `None` when the folder holds no
/// readable test log.
pub(super) fn failed_tests_in(folder: &Path) -> Option<Vec<(String, String)>> {
    test_log_text(folder).map(|text| failed_tests(&text))
}

/// The text of the test logs in `folder` (every `*test*.log`), or `None` when the folder holds no
/// readable test log.
fn test_log_text(folder: &Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    let mut read_any = false;
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.ends_with(".log") && name.contains("test")) {
            continue;
        }
        let Ok(file) = std::fs::File::open(entry.path()) else {
            continue;
        };
        let mut bytes = Vec::new();
        if file.take(MAX_LOG_BYTES).read_to_end(&mut bytes).is_ok() {
            read_any = true;
            text.push_str(&String::from_utf8_lossy(&bytes));
            text.push('\n');
        }
    }
    read_any.then_some(text)
}

/// The text a failed run reports its failing tests in (SPEC-20261211-land-batch-triage REQ-1):
/// the test logs of the kept log folder when there is one, else the run's own log file (the
/// check program of the test seam writes its tests there). `None` when neither can be read.
pub(super) fn failure_text(folder: Option<&Path>, log: &Path) -> Option<String> {
    use std::io::Read;
    if let Some(text) = folder.and_then(test_log_text) {
        return Some(text);
    }
    let file = std::fs::File::open(log).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_LOG_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// What a failing test's output says when the machine, not the head, made it fail: the refusal of
/// `audit-prep` and the slot to build on a disk under its floor
/// (`free disk under the floor: limit 10 percent, free 9 percent`).
pub(super) const MACHINE_TEXT: &str = "free disk under the floor";

/// Whether a trimmed log line is one of nextest's per-test event lines, which end the output
/// block of the test before it.
fn nextest_event(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or("");
    matches!(
        first,
        "TRY"
            | "FAIL"
            | "PASS"
            | "SKIP"
            | "SLOW"
            | "LEAK"
            | "FLAKY"
            | "TIMEOUT"
            | "SIGABRT"
            | "SIGSEGV"
            | "SIGKILL"
            | "SIGBUS"
            | "SIGILL"
            | "SIGFPE"
            | "SIGTERM"
            | "EXECFAIL"
            | "Starting"
            | "Summary"
            | "Canceling"
            | "Cancelling"
            | "error:"
    )
}

/// The tests of `failed` whose own output carries [`MACHINE_TEXT`] in every output block it has
/// (SPEC-20261211-land-batch-triage REQ-1). A test with no output block of its own, as the
/// summary list of failures at the end of a nextest log gives, is a head failure: nothing says
/// the machine made it fail.
pub(super) fn machine_failures(log: &str, failed: &[(String, String)]) -> Vec<(String, String)> {
    use std::collections::BTreeMap;
    // test -> (output blocks that hold text, blocks that name the machine)
    let mut seen: BTreeMap<&(String, String), (usize, usize)> = BTreeMap::new();
    let lines: Vec<&str> = log.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        let found = nextest_failure(line).and_then(|f| failed.iter().find(|t| **t == f));
        i += 1;
        let Some(test) = found else {
            continue;
        };
        let mut block = String::new();
        while i < lines.len() && !nextest_event(lines[i].trim()) {
            block.push_str(lines[i]);
            block.push('\n');
            i += 1;
        }
        if block.trim().is_empty() {
            continue;
        }
        let entry = seen.entry(test).or_insert((0, 0));
        entry.0 += 1;
        if block.contains(MACHINE_TEXT) {
            entry.1 += 1;
        }
    }
    failed
        .iter()
        .filter(|t| seen.get(t).is_some_and(|(all, machine)| all == machine))
        .cloned()
        .collect()
}

/// The test targets a probe selects so that it runs the binaries of `failed`
/// (SPEC-20261211-land-batch-triage REQ-4): the name of `moai::<name>` is a target of its own. The
/// library and the one binary that runs tests (`moai` and `moai::bin/<name>`) run in every check,
/// so they add no name. `None` when a binary has no such form, so the batch does not guess which
/// target to run.
pub(super) fn probe_targets(failed: &[(String, String)]) -> Option<BTreeSet<String>> {
    let mut targets: BTreeSet<String> = BTreeSet::new();
    for (binary, _) in failed {
        match binary.split_once("::") {
            None if binary == "moai" => {}
            Some(("moai", rest)) => match rest.strip_prefix("bin/") {
                Some(bin) if !bin.is_empty() => {}
                Some(_) => return None,
                None if !rest.is_empty() && !rest.contains(['/', ':']) => {
                    targets.insert(rest.to_string());
                }
                None => return None,
            },
            _ => return None,
        }
    }
    Some(targets)
}

/// The paths `head` changed since it left `tip`: against the merge base, so what the tip changed
/// on its own is not the head's (the same base the floor of the tier reads).
pub(super) fn head_paths(project: &Path, tip: &str, head: &str) -> Result<Vec<String>> {
    let base = landcore::merge_base_text(project, tip, head)
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| tip.to_string());
    changed_paths(project, &base, head)
}

/// The file in `commit` that a failing test belongs to, or `None` when no file of the usual
/// places holds it. An integration test `<crate>::<bin> <module>::<test>` is in
/// `tests/<bin>/<module>.rs`, `tests/<bin>/<module>/mod.rs`, `tests/<bin>.rs` or
/// `tests/<bin>/main.rs`; a unit test `<module path>::<test>` is in the longest prefix of its
/// module path that is a file under `src/`.
fn test_file(project: &Path, commit: &str, binary: &str, test: &str) -> Option<String> {
    // A landing file hands git no argument list (the landing boundary scan): the entry of `path`
    // in `commit` comes from the landcore wrapper, and a path it does not hold lists nothing.
    let exists = |path: &str| {
        landcore::tree_entry(project, commit, path)
            .is_ok_and(|out| out.status.success() && !out.stdout.is_empty())
    };
    let segments: Vec<&str> = test.split("::").collect();
    let mut candidates: Vec<String> = Vec::new();
    if let Some((_, bin)) = binary.split_once("::") {
        if segments.len() > 1 {
            candidates.push(format!("tests/{bin}/{}.rs", segments[0]));
            candidates.push(format!("tests/{bin}/{}/mod.rs", segments[0]));
        }
        candidates.push(format!("tests/{bin}.rs"));
        candidates.push(format!("tests/{bin}/main.rs"));
    } else {
        let mut modules = &segments[..segments.len().saturating_sub(1)];
        if matches!(modules.last(), Some(&"tests") | Some(&"test")) {
            modules = &modules[..modules.len() - 1];
        }
        for n in (1..=modules.len()).rev() {
            let path = modules[..n].join("/");
            candidates.push(format!("src/{path}.rs"));
            candidates.push(format!("src/{path}/mod.rs"));
        }
    }
    candidates.into_iter().find(|path| exists(path))
}

/// Whether every test of `failed` belongs to a file of `commit` that [`test_file`] finds. A log
/// with a test that belongs to no file is no estimate, and the batch halves the set as before
/// (SPEC-20261206-batch-landing-reuse REQ-12): the triage asks no probe about it either.
pub(super) fn every_test_has_a_file(
    project: &Path,
    commit: &str,
    failed: &[(String, String)],
) -> bool {
    !failed.is_empty()
        && failed
            .iter()
            .all(|(binary, test)| test_file(project, commit, binary, test).is_some())
}

/// The one head that every failing test points at, or `None`. A test points at a head when the
/// file it belongs to ([`test_file`], read in `commit`) is among the paths the head changed
/// (`heads`: the card and the paths of its head). The estimate holds only when every failing test
/// has a file, every file was changed by some head and all of them name the same head: a test with
/// no file, a file no head changed, several heads or too many failures give `None`, and the batch
/// halves the set as before.
pub(super) fn suspect_of(
    project: &Path,
    commit: &str,
    failed: &[(String, String)],
    heads: &[(String, Vec<String>)],
) -> Option<Suspect> {
    if failed.is_empty() || failed.len() > MAX_FAILED {
        return None;
    }
    let mut found: Option<Suspect> = None;
    for (binary, test) in failed {
        let file = test_file(project, commit, binary, test)?;
        let mut owners = heads
            .iter()
            .filter(|(_, paths)| paths.contains(&file))
            .map(|(card, _)| card.as_str());
        let owner = owners.next()?;
        if owners.next().is_some() {
            return None;
        }
        match &found {
            Some(first) if first.card != owner => return None,
            Some(_) => {}
            None => {
                found = Some(Suspect {
                    card: owner.to_string(),
                    test: test.clone(),
                    file,
                })
            }
        }
    }
    found
}

#[cfg(test)]
mod suspect_tests {
    use super::*;

    fn test(binary: &str, name: &str) -> (String, String) {
        (binary.to_string(), name.to_string())
    }

    /// SPEC-20261211-land-batch-triage REQ-1: a failing test whose every output block names the
    /// machine is a machine failure; the list of failures a nextest log ends with has no block of
    /// its own and counts for nothing.
    #[test]
    fn a_test_whose_output_names_the_machine_is_a_machine_failure() {
        let log = "\
  TRY 3 FAIL [   0.7s] ( 5/9) moai::audit_prep_cli a_build\n\
  stderr ───\n\
    audit-prep refused .claude/worktrees/audit-1: free disk under the floor: limit 10 percent, free 9 percent\n\
\n\
  TRY 3 FAIL [   0.1s] ( 6/9) moai::card the_head_one\n\
  stderr ───\n\
    assertion failed\n\
\n\
  TRY 3 FAIL [   0.7s] ( 5/9) moai::audit_prep_cli a_build\n\
  TRY 3 FAIL [   0.1s] ( 6/9) moai::card the_head_one\n\
error: test run failed\n";
        let failed = failed_tests(log);
        assert_eq!(failed.len(), 2, "{failed:?}");
        let machine = machine_failures(log, &failed);
        assert_eq!(machine, vec![test("moai::audit_prep_cli", "a_build")]);
    }

    /// A test that fails once with the machine text and once without it is a head failure, and a
    /// test with no output block at all is too: nothing says the machine made it fail.
    #[test]
    fn one_block_without_the_machine_text_makes_a_head_failure() {
        let log = "\
  TRY 2 FAIL [   0.7s] moai::x flaky\n\
    free disk under the floor\n\
  TRY 3 FAIL [   0.7s] moai::x flaky\n\
    something else\n\
  TRY 3 FAIL [   0.7s] moai::x bare\n";
        let failed = failed_tests(log);
        assert!(machine_failures(log, &failed).is_empty(), "{failed:?}");
    }

    /// REQ-4: the probe runs the binaries of the failing tests and no other; a binary it cannot
    /// name gives no targets at all.
    #[test]
    fn the_probe_names_only_the_binaries_of_the_failing_tests() {
        let failed = vec![
            test("moai::card", "a::b"),
            test("moai", "unit::x"),
            test("moai::card", "c"),
            test("moai::go_mcp_cli", "d"),
            test("moai::bin/moai", "e"),
        ];
        let got = probe_targets(&failed).unwrap();
        assert_eq!(
            got.into_iter().collect::<Vec<_>>(),
            ["card", "go_mcp_cli"],
            "the library and the binary run in every check and add no name"
        );
        assert_eq!(probe_targets(&[test("other::x", "t")]), None);
        assert_eq!(probe_targets(&[test("weird", "t")]), None);
        assert_eq!(probe_targets(&[test("moai::a/b", "t")]), None);
    }

    /// SPEC-20261206-batch-landing-reuse REQ-11: the failing tests are read from nextest lines
    /// (with a retry prefix and the slot column) and from libtest lines, each once.
    #[test]
    fn failing_tests_are_read_from_nextest_and_libtest_lines() {
        let log = "\
        PASS [   0.1s] moai::card ok_test\n\
  TRY 1 FAIL [  17.294s] (─────────) moai::update_git_hooks_cli a_pending_hook\n\
        FAIL [   0.7s] ( 3/10) moai::card card_land_batch_cli::split_x\n\
        FAIL [   0.7s] ( 3/10) moai::card card_land_batch_cli::split_x\n\
test cli::tests::unit_y ... FAILED\n\
test cli::tests::unit_z ... ok\n\
     TIMEOUT [  60.0s] moai::card slow_one\n";
        assert_eq!(
            failed_tests(log),
            vec![
                ("moai::update_git_hooks_cli".into(), "a_pending_hook".into()),
                ("moai::card".into(), "card_land_batch_cli::split_x".into()),
                (String::new(), "cli::tests::unit_y".into()),
            ]
        );
    }
}
