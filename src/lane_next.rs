//! `lane-next` (#2831 C1): the one thing a lane should do next, and why, without a leader.
//!
//! Lanes learned their next task only from the leader reading their screens: a delta re-audit
//! whose head had moved went unnoticed (#2821), a decision already posted was still awaited
//! (#2827 6868439066), a re-audit request was missed (#2820). This reads GitHub (open pull
//! requests and their comments, the lane's claim threads, a few open Issues) and the tip's CI,
//! and picks one task in the order of the user's priority list (#1975 6855190942):
//!
//! 1. P0 the tip is red (`gate_collect::tip_ci`, the D8(a) judgment the merge gate uses);
//! 2. P1 the lane's own pull request: its head moved past an audit FAIL with no re-audit
//!    request since (#2933 S3), an audit FAIL on its head, a conflict, a failed CI; then a
//!    claimed card whose pull request merged with no close table posted (SYNC, #2880 W3);
//! 3. P1 a pull request the lane reserved to audit: not judged yet, its head moved past the
//!    lane's verdict (an update-branch too) or a re-audit was asked for — with the head now;
//! 4. P1 another lane's pull request no auditor reserved; then a reservation with no verdict
//!    for 30:00 whose lane is silent — ask for a second auditor with one takeover-request line
//!    (#2933 S4 ④; only the leader's handoff makes it effective); then a pull request with a
//!    PASS on its head and green CI that is still open — read the gate's reason (#2933 S3);
//!    then a FAIL nobody repairs for 30:00 whose author lane is silent — offer repair help with
//!    one line (#2933 S5 ⑤; a push needs the author's consent or the leader's handoff);
//! 5. a `LANE-BLOCKED kind=decision` of the lane that a `LEADER-DECISION` now answers;
//! 6. P2 the next step of a card the lane claims (no open pull request of its own for it);
//! 7. P2–P4 an open Issue nobody claims.
//!
//! Steps 6 and 7 take only a startable card ([`crate::startable::judge`], the judgment
//! `goal-block` and `queue-free` share, #2901): one on hold or waiting for a decision, left out
//! by the active goal, an epic or blocked is named under `skipped` with its reason, and the
//! list goes on. `end_condition` is the lane-wide end: no open pull request and no startable
//! open Issue.
//!
//! A lane that waits for CI, an audit, a shell or a reply leaves one line `waiting: <what> since
//! <UTC>` and goes on; `waiting` lists it as `lane_waiting` (#2933 S6). It is information only:
//! it never makes, blocks or reorders a task.
//!
//! Writes no GitHub state (leader decision D1): reservations and comments stay with the
//! existing commands. The one local write is the target it offers a registered lane, kept for
//! a short lease so another lane is not offered the same one (#3015 C2, [`crate::lane_proposal`]).
//! One collection sends at most [`API_BUDGET`] GitHub requests (D4), taking the higher
//! priorities first; what the budget left unread is named in `partial`, never guessed. The open
//! pull requests with their comments, the lane's threads and the open Issues come from a few
//! GraphQL requests, not one request per pull request (#2873 N1), so a long list no longer
//! spends the budget before the lower priorities are read.

use crate::audit_claim::{holder_of, same_lane, Holder};
use crate::forge::policy::Clock;
use crate::forge::transport::{HttpRequest, Transport};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// GitHub requests one collection may send (#2831 D4): ten lanes polling stay far below the
/// 5,000-per-hour limit of one token.
pub const API_BUDGET: u32 = 30;
/// Startable open Issues (the oldest) whose comments are read to find one nobody claims: one
/// detail request ([`ISSUES_PER_QUERY`]), so five claimed ones at the front no longer leave the
/// result empty (#2933 P-3).
pub const FREE_ISSUE_SCAN: usize = 25;
/// Live claims on open cards (not merged, no close table) at which a lane takes no new Issue
/// (#2933 E).
pub const CARD_CAP: usize = 2;
/// Lanes assumed to poll at once with one GitHub token (they all read as one account), unless
/// `--shared-lanes` names the number (#2873 N9).
pub const SHARED_LANES: u64 = 10;
/// The most lanes `--shared-lanes` accepts: the poll interval then stays below
/// [`MAX_WAIT_SECS`] (3600 × 30 × 50 / 2500 = 2160).
pub const MAX_SHARED_LANES: u64 = 50;
/// The part of GitHub's 5,000 requests per hour per token the lanes' polling may use: half,
/// so the leader loop and the merge gate keep the other half (#2856 audit B1).
pub const HOURLY_SHARE: u64 = 2_500;
// The share is at most half of GitHub's 5,000 per hour, checked when the crate compiles.
const _: () = assert!(HOURLY_SHARE * 2 <= 5_000);
/// Seconds between two collections while `--wait` waits, derived from the budget so that
/// `shared_lanes` lanes each sending `API_BUDGET` requests per collection stay within
/// `HOURLY_SHARE` per hour: ⌈3600 × 30 × lanes / 2500⌉.
pub const fn poll_secs(shared_lanes: u64) -> u64 {
    (3600 * API_BUDGET as u64 * shared_lanes).div_ceil(HOURLY_SHARE)
}
/// The interval for the default [`SHARED_LANES`]: 3600 × 30 × 10 / 2500 = 432.
pub const POLL_SECS: u64 = poll_secs(SHARED_LANES);
/// The longest `--wait` accepted (seconds).
pub const MAX_WAIT_SECS: u64 = 3600;
/// The `partial` note for a run with no `--tip` and no open pull request: the base the tip is
/// judged on is unknown, so no tip is judged. It is always there when nothing is open, so the
/// idle count ([`crate::lane_idle::classify`]) does not take it for a read that failed.
pub const TIP_BASE_UNKNOWN: &str = "tip: no --tip and no open pull request to take the base from";

/// Whether a `partial` note is only the comment window ("#1975: only the newest 100 comments
/// read"): the newest comments, the ones a decision is made on, were read. A busy Issue always
/// carries it, so the idle count ([`crate::lane_idle::classify`]) does not take it for a read
/// that failed.
pub fn is_comment_window_note(note: &str) -> bool {
    // The two shapes `collect` writes: `#<n>: <window>` and `PR #<n>: <window>`, nothing before
    // or after (a failure note that merely ends with the words is a failure).
    let window = format!("only the newest {COMMENTS_READ} comments read");
    let rest = note.strip_prefix("PR ").unwrap_or(note);
    let Some(rest) = rest.strip_prefix('#') else {
        return false;
    };
    let Some((digits, tail)) = rest.split_once(": ") else {
        return false;
    };
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && tail == window
}

/// One comment as read: its id and body (oldest first within a thread).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Comment {
    pub id: u64,
    pub body: String,
    /// When it was posted (ISO 8601 UTC); empty when unknown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub at: String,
}

/// One open pull request as read.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Pr {
    pub number: u64,
    #[serde(default)]
    pub title: String,
    /// The head commit now, 40 hex.
    pub head: String,
    #[serde(default)]
    pub draft: bool,
    /// The branch it targets (`baseRefName`); empty when not read.
    #[serde(default)]
    pub base: String,
    /// GitHub's `authorAssociation` of its author (`OWNER`, `MEMBER`, `COLLABORATOR`,
    /// `CONTRIBUTOR`, …); empty when not read.
    #[serde(default)]
    pub author_association: String,
    /// The lane whose claim the body's `Moai-Claim:` names; `None` when unknown.
    #[serde(default)]
    pub author_lane: Option<String>,
    /// The Issue the body's `Moai-Claim:` names.
    #[serde(default)]
    pub claim_issue: Option<u64>,
    /// `true` when GitHub reports a merge conflict (`mergeable: false` / state `dirty`); read
    /// only for the lane's own pull requests.
    #[serde(default)]
    pub conflicting: Option<bool>,
    /// The head's check runs: `green`, `red`, `pending` or `unknown`; read only for the lane's
    /// own pull requests.
    #[serde(default)]
    pub ci: Option<String>,
    /// The failed checks with their run ids, when `ci` is `red`.
    #[serde(default)]
    pub ci_detail: Option<String>,
    /// The workflow run of a passed check on the head, when `ci` was read (#2933 S3).
    #[serde(default)]
    pub ci_run: Option<u64>,
    /// The body carries a `moai-tip-repair:` line: the pull request that repairs a red tip.
    #[serde(default)]
    pub tip_repair: bool,
    #[serde(default)]
    pub comments: Vec<Comment>,
}

/// A merged pull request that refers to a thread, with the claim its body's `Moai-Claim:`
/// names (#2873 N8).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MergedPr {
    pub number: u64,
    #[serde(default)]
    pub claim: Option<u64>,
    /// When it was merged (ISO 8601 UTC); empty when unknown.
    #[serde(default)]
    pub merged_at: String,
}

/// An Issue thread read for the lane's claims and decision requests.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Thread {
    pub number: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub comments: Vec<Comment>,
    /// Merged pull requests that refer to this thread.
    #[serde(default)]
    pub merged: Vec<MergedPr>,
    /// The body, for its `Blocked-By:` line (#2901).
    #[serde(default)]
    pub body: String,
    /// Sub-issues GitHub reports still open (#2901).
    #[serde(default)]
    pub open_children: u64,
    /// Open Issues GitHub reports as blocking this one (#2901).
    #[serde(default)]
    pub blocked_by: Vec<u64>,
}

/// What [`crate::startable::judge`] reads of a thread.
fn card(t: &Thread) -> crate::startable::Card<'_> {
    crate::startable::Card {
        number: t.number,
        title: &t.title,
        labels: &t.labels,
        body: &t.body,
        open_children: t.open_children,
        blocked_by: &t.blocked_by,
    }
}

/// The highest Issue number of the open list when it was read only in part (oldest first,
/// `cards_truncated`); `None` when the list is whole or was not read. A `Blocked-By:`
/// reference above it is of unknown state (PR #2916 review).
fn read_through(snap: &Snapshot) -> Option<u64> {
    if !snap.cards_truncated {
        return None;
    }
    Some(
        snap.cards
            .iter()
            .flatten()
            .map(|t| t.number)
            .max()
            .unwrap_or(0),
    )
}

/// The tip's CI as the merge gate judges it (`gate::TipCi` fields).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Tip {
    pub state: String,
    #[serde(default)]
    pub tip: String,
    #[serde(default)]
    pub decided_by: Option<String>,
    #[serde(default)]
    pub detail: String,
}

/// Everything one decision reads. Tests and `--snapshot` give it as JSON; `collect` reads it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    /// When it was read (`YYYY-MM-DDTHH:MM:SSZ`): given by a saved snapshot, or set from the
    /// clock by [`run`]; echoed as `now` (#2933 S1).
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub tip: Option<Tip>,
    /// The integration branch the tip was read from; `None` when not known.
    #[serde(default)]
    pub tip_branch: Option<String>,
    #[serde(default)]
    pub prs: Vec<Pr>,
    /// Issue threads: the lane's claim threads and threads holding its decision requests.
    #[serde(default)]
    pub threads: Vec<Thread>,
    /// Open Issues read as candidates for unclaimed work, oldest first: the oldest startable
    /// ones of `cards` (#2901).
    #[serde(default)]
    pub open_issues: Vec<Thread>,
    /// Every open Issue the list request returned, without comments, oldest first — what the
    /// startable judgment and the end condition read (#2901); `None` when the list was not read
    /// (a snapshot saved before #2901 too).
    #[serde(default)]
    pub cards: Option<Vec<Thread>>,
    /// More open Issues exist than `cards` holds.
    #[serde(default)]
    pub cards_truncated: bool,
    /// The active goal's exclusions (`goal-show`, read from the local clone).
    #[serde(default)]
    pub keep_set: Vec<crate::goal::Exclusion>,
    /// What the request budget or a failed read left unread.
    #[serde(default)]
    pub partial: Vec<String>,
    #[serde(default)]
    pub api_calls: u32,
    /// Targets offered to other live lanes whose short lease still runs (#3015 C2); read from
    /// the local proposal folder by [`crate::lane_proposal`], empty when none or not read.
    #[serde(default)]
    pub proposals: Vec<ActiveProposal>,
    /// Comments left out because no repository member wrote them (Issue #3052). Set by the
    /// collectors, which filter where the raw answer first becomes a [`Comment`]; a saved
    /// snapshot is the output of such a collection and does not carry it.
    #[serde(skip)]
    pub ignored: crate::comment_authority::Dropped,
}

/// A target `lane-next` offered to `lane` a moment ago (#3015 C2), kept so another lane is not
/// offered the same one before the claim or reservation comment shows on GitHub.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ActiveProposal {
    pub lane: String,
    /// The task kind: `reserve_audit` or `pick_issue`.
    pub kind: String,
    pub number: u64,
    /// The pull request head a `reserve_audit` was offered for.
    #[serde(default)]
    pub head: Option<String>,
    /// Unix seconds the offer ends (the lane is offered the target again after it).
    pub lease_until: i64,
}

/// The offer to another lane that covers this target, if any.
fn proposed_elsewhere<'a>(
    snap: &'a Snapshot,
    lane: &str,
    kind: &str,
    number: u64,
    head: Option<&str>,
) -> Option<&'a ActiveProposal> {
    snap.proposals.iter().find(|p| {
        p.lane != lane && p.kind == kind && p.number == number && p.head.as_deref() == head
    })
}

// --- comment lines -----------------------------------------------------------------------

fn lines(c: &Comment) -> impl Iterator<Item = &str> {
    c.body.lines().map(str::trim)
}

fn first_line(c: &Comment) -> &str {
    c.body.lines().next().unwrap_or("").trim()
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_whitespace()
        .find_map(|w| w.strip_prefix(key)?.strip_prefix('='))
}

fn is_hex40(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `moai-audit-claim: lane=<lane> head=<40hex>` lines of a comment.
pub(crate) fn audit_claim(c: &Comment) -> Option<(String, String)> {
    lines(c).find_map(|l| {
        let rest = l.strip_prefix("moai-audit-claim:")?;
        Some((
            field(rest, "lane")?.to_string(),
            field(rest, "head")?.to_string(),
        ))
    })
}

/// A verdict comment: first line `AUDIT #<n> … head <40hex> … verdict: PASS|FAIL`.
pub(crate) fn verdict(c: &Comment) -> Option<(String, &'static str)> {
    let l = first_line(c);
    if !l.starts_with("AUDIT #") {
        return None;
    }
    let words: Vec<&str> = l.split_whitespace().collect();
    let head = words
        .windows(2)
        .find(|w| w[0] == "head" && is_hex40(w[1]))
        .map(|w| w[1].to_string())?;
    let v = if l.contains("verdict: PASS") {
        "PASS"
    } else if l.contains("verdict: FAIL") {
        "FAIL"
    } else {
        return None;
    };
    Some((head, v))
}

/// The newest comment that records an audit of `pr`'s head now in a form [`verdict`] does not
/// read (#2973 T2): a heading such as `## 독립 감사 델타 … head a0f30f686`, or a short head. It is
/// neither a verdict nor a reservation, and it is never counted as a PASS or FAIL — only as a
/// reason not to ask a lane to reserve an audit that someone already wrote. The first line must
/// say `감사` or `audit` and carry `head <hex>` (at least 7 hex digits) that begins the head now;
/// a record of an older head does not count.
fn foreign_audit_record(pr: &Pr) -> Option<u64> {
    let head = pr.head.to_ascii_lowercase();
    pr.comments.iter().rev().find_map(|c| {
        // A takeover request (#2933 S4) names the head and says `audit`, yet records no audit.
        // A repair-help offer (#2933 S5) names the head too, and its lane may say `audit`.
        if verdict(c).is_some()
            || audit_claim(c).is_some()
            || takeover_request(c).is_some()
            || help_offer(c).is_some()
        {
            return None;
        }
        let line = first_line(c)
            .to_lowercase()
            .replace(['=', ':', '(', ')', ',', '`', '*', '[', ']'], " ");
        if !(line.contains("감사") || line.contains("audit")) {
            return None;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        words
            .windows(2)
            .any(|w| {
                w[0] == "head"
                    && (7..=40).contains(&w[1].len())
                    && w[1].bytes().all(|b| b.is_ascii_hexdigit())
                    && head.starts_with(w[1])
            })
            .then_some(c.id)
    })
}

/// A comment asking the auditor to look again (a repair note or a re-audit request).
fn reaudit_request(c: &Comment) -> bool {
    let l = first_line(c);
    l.starts_with("REPAIR")
        || l.contains("재감사 요청")
        || l.to_lowercase().contains("re-audit request")
}

/// `moai-claim: session=<lane> …` — the claiming lane.
fn claim_session(c: &Comment) -> Option<String> {
    lines(c).find_map(|l| Some(field(l.strip_prefix("moai-claim:")?, "session")?.to_string()))
}

/// The claim comment ids a thread releases or hands off. A release or handoff line closes only
/// an earlier comment of the thread that is a `moai-claim:` line, the rule `claim-verify`
/// follows (a line that names no earlier claim closes nothing; #3015 C7c).
fn closed_claims(thread: &[Comment]) -> Vec<u64> {
    thread
        .iter()
        .flat_map(|c| lines(c).map(move |l| (c.id, l)))
        .filter_map(|(at, l)| {
            let rest = l
                .strip_prefix("moai-claim-release:")
                .or_else(|| l.strip_prefix("moai-claim-handoff:"))?;
            let target: u64 = field(rest, "comment")?.parse().ok()?;
            thread
                .iter()
                .any(|k| k.id == target && k.id < at && claim_session(k).is_some())
                .then_some(target)
        })
        .collect()
}

/// The lane's live claim in a thread: its comment id, when one is not released or handed off.
pub(crate) fn live_claim(thread: &[Comment], lane: &str) -> Option<u64> {
    let closed = closed_claims(thread);
    thread
        .iter()
        .rev()
        .find(|c| claim_session(c).as_deref() == Some(lane) && !closed.contains(&c.id))
        .map(|c| c.id)
}

/// A `LANE-BLOCKED` line of this lane: it names the lane, or it sits in a thread the lane
/// claims (lines written before the lane name was required).
fn blocked_line<'a>(c: &'a Comment, lane: &str, claimed: bool) -> Option<&'a str> {
    lines(c).find(|l| {
        l.starts_with("LANE-BLOCKED")
            && l.contains("kind=decision")
            && (claimed
                || l.split_whitespace()
                    .any(|w| w == lane || w == format!("lane={lane}")))
    })
}

fn leader_decision(c: &Comment) -> bool {
    first_line(c).starts_with("LEADER-DECISION")
}

/// A `DECISION-APPLIED <decision comment id>` line: the lane has acted on that decision, so it
/// is no longer a task (#2873 N11).
fn decision_applied(c: &Comment, decision: u64) -> bool {
    lines(c).any(|l| {
        l.strip_prefix("DECISION-APPLIED")
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|id| id.parse::<u64>().ok())
            == Some(decision)
    })
}

/// The body line that marks a tip-repair pull request.
fn is_tip_repair(body: &str) -> bool {
    body.lines()
        .any(|l| l.trim_start().starts_with("moai-tip-repair:"))
}

/// An external pull request (#2664 E1): its author is not the repository's `OWNER`, a
/// `MEMBER` or a `COLLABORATOR`, or it targets another branch than the integration branch.
/// A value that was not read (empty, or no tip branch known) never makes it external.
fn is_external(pr: &Pr, tip_branch: Option<&str>) -> bool {
    let outsider = !pr.author_association.is_empty()
        && !matches!(
            pr.author_association.as_str(),
            "OWNER" | "MEMBER" | "COLLABORATOR"
        );
    let elsewhere = match tip_branch {
        Some(tip) => !pr.base.is_empty() && pr.base != tip,
        None => false,
    };
    outsider || elsewhere
}

// --- decision ----------------------------------------------------------------------------

fn task(priority: &str, kind: &str, target: Value, action: String, evidence: Value) -> Value {
    json!({"priority": priority, "kind": kind, "target": target, "action": action, "evidence": evidence})
}

fn pr_target(pr: &Pr) -> Value {
    json!({"type": "pull_request", "number": pr.number, "head": pr.head})
}

/// The newest verdict on the head now: its comment id and `PASS` or `FAIL`.
fn head_verdict(pr: &Pr) -> Option<(u64, &'static str)> {
    pr.comments.iter().rev().find_map(|c| {
        let (head, v) = verdict(c)?;
        (head == pr.head).then_some((c.id, v))
    })
}

/// The lane's own pull request: what blocks it, if anything (a FAIL on an older head with no
/// re-audit request after it, an audit FAIL on this head, conflict, failed CI — in that order).
fn own_pr_task(pr: &Pr) -> Option<Value> {
    // #2933 S3 ①: the newest verdict is a FAIL on an older head — the head moved since — and
    // no comment after it asks for the re-audit.
    let newest = pr
        .comments
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, c)| verdict(c).map(|(head, v)| (i, c.id, head, v)));
    if let Some((i, id, fail_head, "FAIL")) = newest {
        if fail_head != pr.head && !pr.comments[i + 1..].iter().any(reaudit_request) {
            return Some(task(
                "P1",
                "request_reaudit",
                pr_target(pr),
                format!(
                    "ask the auditor of PR #{} for a re-audit: the FAIL was on {fail_head}, the head is now {} (a comment starting `REPAIR` that names the head)",
                    pr.number, pr.head
                ),
                json!({"fail_comment": id, "fail_head": fail_head, "head": pr.head}),
            ));
        }
    }
    let fail = head_verdict(pr);
    if let Some((id, "FAIL")) = fail {
        return Some(task(
            "P1",
            "repair_audit_fail",
            pr_target(pr),
            format!("repair the audit findings on PR #{} and push", pr.number),
            json!({"verdict_comment": id}),
        ));
    }
    if pr.conflicting == Some(true) {
        return Some(task(
            "P1",
            "resolve_conflict",
            pr_target(pr),
            format!(
                "merge the tip into PR #{} and resolve the conflict",
                pr.number
            ),
            json!({"mergeable": false}),
        ));
    }
    if pr.ci.as_deref() == Some("red") {
        return Some(task(
            "P1",
            "repair_ci",
            pr_target(pr),
            format!("repair the failed CI on PR #{}", pr.number),
            json!({"ci": pr.ci_detail}),
        ));
    }
    None
}

/// A pull request this lane reserved to audit: whether it owes a verdict now.
fn audit_task(pr: &Pr, lane: &str) -> Option<Value> {
    // The leader's handoff moved the hold (#2933 S4): to another lane — then this lane, the one
    // that reserved first included, has nothing to audit — or to this lane, which audits the head
    // now from the handoff comment on, with no new claim (`audit-claim` reports it holds it).
    let handed = head_holder(pr).filter(|h| h.via_handoff);
    if handed.as_ref().is_some_and(|h| !same_lane(&h.lane, lane)) {
        return None;
    }
    let (claim_idx, claim_head) = match &handed {
        Some(h) => (
            pr.comments
                .iter()
                .position(|c| i64::try_from(c.id) == Ok(h.comment_id))?,
            pr.head.clone(),
        ),
        None => pr.comments.iter().enumerate().rev().find_map(|(i, c)| {
            let (l, h) = audit_claim(c)?;
            same_lane(&l, lane).then_some((i, h))
        })?,
    };
    let after = &pr.comments[claim_idx + 1..];
    // The latest verdict after the reservation: a re-audit's verdict replaces the first one.
    let mine = after
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, c)| verdict(c).map(|v| (i, c.id, v)));
    let Some((vi, vid, (vhead, v))) = mine else {
        let kind = if claim_head == pr.head {
            "audit"
        } else {
            "audit_new_head"
        };
        return Some(task(
            "P1",
            kind,
            pr_target(pr),
            format!(
                "audit PR #{} at head {}{}",
                pr.number,
                pr.head,
                if kind == "audit" {
                    ""
                } else {
                    " (post a new moai-audit-claim for this head first)"
                }
            ),
            json!({"audit_claim_head": claim_head}),
        ));
    };
    if vhead != pr.head {
        return Some(task(
            "P1",
            "reaudit_head_moved",
            pr_target(pr),
            format!(
                "delta re-audit PR #{}: your {v} verdict was on {vhead}, the head is now {} (post a new moai-audit-claim for it)",
                pr.number, pr.head
            ),
            json!({"verdict_comment": vid, "verdict_head": vhead}),
        ));
    }
    let request = after[vi + 1..].iter().find(|c| reaudit_request(c));
    request.map(|c| {
        task(
            "P1",
            "reaudit_requested",
            pr_target(pr),
            format!(
                "re-audit PR #{} at head {}: asked in comment {}",
                pr.number, pr.head, c.id
            ),
            json!({"request_comment": c.id, "verdict_comment": vid}),
        )
    })
}

/// #2933 S3 ⑥: the PASS comment of a pull request (not a draft) whose newest verdict on the
/// head now is a PASS — the pull requests whose CI another lane reads (leader decision C).
fn pass_on_head(pr: &Pr) -> Option<u64> {
    match head_verdict(pr) {
        Some((id, "PASS")) if !pr.draft => Some(id),
        _ => None,
    }
}

/// #2933 S3 ⑥: a PASS on the head now and that head's CI green, yet still open — the merge
/// gate stopped on something; the lane reads why without writing and does what it can.
fn unstick_task(pr: &Pr) -> Option<Value> {
    let pass = pass_on_head(pr)?;
    if pr.ci.as_deref() != Some("green") {
        return None;
    }
    Some(task(
        "P1",
        "unstick_passed_pr",
        pr_target(pr),
        format!(
            "PR #{} has a PASS on its head and green CI but is not merged: run `moai gate-loop --once --dry-run` (writes nothing) to read the gate's stop reason for it, and do what can be done (for example ask its author for an update-branch)",
            pr.number
        ),
        json!({"pass_comment": pass, "head": pr.head, "ci_run": pr.ci_run}),
    ))
}

/// The newest audit reservation of a pull request: its comment id and lane.
fn latest_audit_claim(pr: &Pr) -> Option<(u64, String)> {
    pr.comments
        .iter()
        .rev()
        .find_map(|c| audit_claim(c).map(|(lane, _)| (c.id, lane)))
}

/// `moai-audit-takeover-request: comment=<reservation comment> lane=<lane> head=<40hex>` of a
/// comment (#2933 S4, decision B): the reservation comment id, the asking lane and the head.
fn takeover_request(c: &Comment) -> Option<(u64, String, String)> {
    lines(c).find_map(|l| {
        let rest = l.strip_prefix("moai-audit-takeover-request:")?;
        Some((
            field(rest, "comment")?.parse().ok()?,
            field(rest, "lane")?.to_string(),
            field(rest, "head")?.to_string(),
        ))
    })
}

/// A comment "under a lane's name" (#2933 decision A): every lane posts as the same GitHub
/// account, so a word of the comment must be the lane's name, bare or after `=` (`lane=`,
/// `session=`, `by=`), compared as `audit-claim` compares lanes ([`same_lane`]): the session
/// spellings `agent-3-59cb6a` and `agent-3` are one lane, `agent-3` is not `agent-33`.
fn names_lane(c: &Comment, lane: &str) -> bool {
    c.body.split_whitespace().any(|w| {
        let w = w.trim_matches(|ch: char| {
            matches!(
                ch,
                ',' | '.' | ';' | ':' | '(' | ')' | '[' | ']' | '`' | '*' | '"' | '\''
            )
        });
        same_lane(w, lane) || w.split_once('=').is_some_and(|(_, v)| same_lane(v, lane))
    })
}

/// Who holds the audit of `pr`'s head now, by the rule `audit-claim` follows
/// ([`crate::audit_claim::holder_of`], not a second reading): the lowest reservation on the
/// head, moved by the leader's `moai-claim-handoff: comment=<reservation> to=<lane> by=leader`
/// line. `None` when no reservation names the head now.
fn head_holder(pr: &Pr) -> Option<Holder> {
    holder_in(&pr.comments, &pr.head)
}

/// [`head_holder`] over any run of a pull request's comments: step ⑤ asks who held the head at
/// the moment of a FAIL by passing the comments before it (#2933 S5).
fn holder_in(comments: &[Comment], head: &str) -> Option<Holder> {
    let comments: Vec<crate::lane_status::Comment> = comments
        .iter()
        .map(|c| crate::lane_status::Comment {
            id: i64::try_from(c.id).unwrap_or(i64::MAX),
            created_at: c.at.clone(),
            body: c.body.clone(),
        })
        .collect();
    holder_of(&comments, head)
}

/// The reservation a pull request is passed over for: the comment that gives the hold and the
/// lane that holds the head now (a handoff moves both); for a reservation of an older head
/// only, the newest one.
fn reserved_by(pr: &Pr) -> Option<(u64, String)> {
    match head_holder(pr) {
        Some(h) => Some((u64::try_from(h.comment_id).unwrap_or(0), h.lane)),
        None => latest_audit_claim(pr),
    }
}

/// Seconds a reservation may stand with no verdict, its lane silent, before a second auditor
/// is asked for (#2933 S4 ④, decision A): 30:00 is enough, 29:59 is not.
pub const SECOND_AUDIT_SECS: i64 = 1800;

/// What step ④ finds on a reserved pull request.
enum Second {
    /// The task to post a takeover request.
    Ask(Value),
    /// A request exists (mine, or a lower one): the leader's handoff decides.
    Wait(Value),
}

/// #2933 S4 ④: the holder of the head now ([`head_holder`]: the reservation, or the lane the
/// leader's handoff moved it to) has no verdict on it, and neither the holder's comments nor a
/// push (the head would differ, so no reservation would name it) followed the hold for
/// [`SECOND_AUDIT_SECS`]; the count starts at the comment that gave the hold, so a freshly handed-off
/// auditor is not replaced at once. Then `lane` may ask for the second audit with one request
/// line; of the requests after that comment the lowest comment id wins, and it takes effect
/// only after the leader's `moai-claim-handoff … by=leader` line (gate G2 is unchanged, a lane
/// never takes over on its own). `None` when it does not hold, or when the clock or the hold's
/// time is unknown.
fn second_audit(pr: &Pr, lane: &str, now: Option<&str>) -> Option<Second> {
    let now = crate::forge::policy::parse_utc(now?)?;
    let holder = head_holder(pr)?;
    // The holder never takes its own hold over; a verdict, or an audit record in another form,
    // on the head answers it.
    if same_lane(&holder.lane, lane)
        || head_verdict(pr).is_some()
        || foreign_audit_record(pr).is_some()
    {
        return None;
    }
    let idx = pr
        .comments
        .iter()
        .position(|c| i64::try_from(c.id) == Ok(holder.comment_id))?;
    let mut quiet_since = crate::forge::policy::parse_utc(&pr.comments[idx].at)?;
    for c in pr.comments[idx + 1..]
        .iter()
        .filter(|c| names_lane(c, &holder.lane))
    {
        // A comment of the lane with no readable time counts as now: silence is not proven.
        quiet_since = quiet_since.max(crate::forge::policy::parse_utc(&c.at).unwrap_or(now));
    }
    let idle = now - quiet_since;
    if idle < SECOND_AUDIT_SECS {
        return None;
    }
    // The leader's handoff line names the reservation, so a request does too; one posted
    // before the hold's comment belongs to an earlier round.
    let reservation = u64::try_from(holder.reservation_id).unwrap_or(0);
    let by = &holder.lane;
    let winner = pr.comments[idx + 1..]
        .iter()
        .filter_map(|c| {
            let (comment, asker, head) = takeover_request(c)?;
            (comment == reservation && head == pr.head && !same_lane(&asker, by))
                .then_some((c.id, asker))
        })
        .min();
    if let Some((request, asker)) = winner {
        let reason = if same_lane(&asker, lane) {
            "takeover_requested"
        } else {
            "takeover_lost"
        };
        return Some(Second::Wait(json!({"number": pr.number, "reason": reason,
            "comment": reservation, "request_comment": request, "by": asker, "head": pr.head})));
    }
    Some(Second::Ask(task(
        "P1",
        "request_second_audit",
        pr_target(pr),
        format!(
            "PR #{n}: the audit reservation of {by} (comment {reservation}) has no verdict and {by} has been silent for {idle} s: post exactly one line `moai-audit-takeover-request: comment={reservation} lane={lane} head={head}` on the PR and wait. The lowest request wins and takes effect only after the leader's `moai-claim-handoff … by=leader` line; then you run the normal audit (`moai audit-claim` reports you already hold the head, no new claim); never take over on your own",
            n = pr.number,
            head = pr.head,
        ),
        json!({"reservation_comment": reservation, "reserved_by": by, "head": pr.head,
               "idle_secs": idle}),
    )))
}

/// `moai-repair-help-offer: pr=<n> lane=<lane> fail=<verdict comment> head=<40hex>` of a comment
/// (#2933 S5): the pull request, the offering lane, the FAIL it answers and the head.
fn help_offer(c: &Comment) -> Option<(u64, String, u64, String)> {
    lines(c).find_map(|l| {
        let rest = l.strip_prefix("moai-repair-help-offer:")?;
        Some((
            field(rest, "pr")?.parse().ok()?,
            field(rest, "lane")?.to_string(),
            field(rest, "fail")?.parse().ok()?,
            field(rest, "head")?.to_string(),
        ))
    })
}

/// Seconds a FAIL may stand with no comment of the author lane before repair help is offered
/// (#2933 S5 ⑤, decision A): 30:00 is enough, 29:59 is not.
pub const REPAIR_HELP_SECS: i64 = 1800;

/// What step ⑤ finds on a pull request that failed its audit.
enum Help {
    /// The task to post an offer line.
    Offer(Value),
    /// An offer exists (mine, or a lower one): the author's consent or the leader decides.
    Wait(Value),
}

/// #2933 S5 ⑤: the newest verdict of `pr` is a FAIL on the head now (so no push and no later
/// verdict followed it), and the author lane has not commented on the pull request for
/// [`REPAIR_HELP_SECS`] after it. Then `lane` — neither the author nor the lane that held the
/// audit when it failed ([`holder_in`] on the comments before the FAIL; lanes are compared as
/// [`same_lane`]) — may offer repair help with one line; the lowest offer comment id
/// stands. The line is only an offer: the author's consent in a comment, or the leader's
/// `moai-claim-handoff … by=leader` line, must come before any push to the author's branch.
/// `None` when it does not hold, or when the clock, the FAIL's time, the author lane or the
/// auditor is unknown (silence is not proven).
fn repair_help(pr: &Pr, lane: &str, now: Option<&str>) -> Option<Help> {
    let now = crate::forge::policy::parse_utc(now?)?;
    let author = pr.author_lane.as_deref()?;
    let (idx, fail, head, v) = pr
        .comments
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, c)| verdict(c).map(|(head, v)| (i, c, head, v)))?;
    if v != "FAIL" || head != pr.head {
        return None;
    }
    // The lane that held the audit of the head when the FAIL was posted keeps the re-audit: the
    // holder as `audit-claim` reads it from the comments before the FAIL (the lowest
    // reservation, moved by a leader handoff posted before it). Without one the auditor is not
    // known and nothing is offered.
    let auditor = holder_in(&pr.comments[..idx], &pr.head)?.lane;
    if same_lane(author, lane) || same_lane(&auditor, lane) {
        return None;
    }
    let mut quiet_since = crate::forge::policy::parse_utc(&fail.at)?;
    for c in pr.comments[idx + 1..]
        .iter()
        .filter(|c| names_lane(c, author))
    {
        // A comment of the author with no readable time counts as now: silence is not proven.
        quiet_since = quiet_since.max(crate::forge::policy::parse_utc(&c.at).unwrap_or(now));
    }
    let idle = now - quiet_since;
    if idle < REPAIR_HELP_SECS {
        return None;
    }
    let winner = pr.comments[idx + 1..]
        .iter()
        .filter_map(|c| {
            let (number, asker, on, at_head) = help_offer(c)?;
            (number == pr.number
                && on == fail.id
                && at_head == pr.head
                && !same_lane(&asker, author))
            .then_some((c.id, asker))
        })
        .min();
    if let Some((offer, asker)) = winner {
        let reason = if same_lane(&asker, lane) {
            "help_offered"
        } else {
            "help_offer_lost"
        };
        return Some(Help::Wait(json!({"number": pr.number, "reason": reason,
            "comment": fail.id, "offer_comment": offer, "by": asker, "head": pr.head})));
    }
    Some(Help::Offer(task(
        "P1",
        "offer_repair_help",
        pr_target(pr),
        format!(
            "PR #{n}: the audit FAIL (comment {id}, audit held by {auditor}) has stood for {idle} s with no comment of its author {author}: post exactly one line `moai-repair-help-offer: pr={n} lane={lane} fail={id} head={head}` on the PR. It is only an offer: never push to {author}'s branch until {author} agrees in a comment on the PR or the leader names you with a `moai-claim-handoff … by=leader` line. The lowest offer wins",
            n = pr.number,
            id = fail.id,
            head = pr.head,
        ),
        json!({"fail_comment": fail.id, "failed_by": auditor, "author_lane": author,
               "head": pr.head, "idle_secs": idle}),
    )))
}

/// What a claimed card's thread says after the claim: the newest merged pull request whose
/// body names the claim (#2873 N8), a `pr-wait:` line still waiting, and whether a close table
/// is posted (#2880 W3).
struct CardState<'a> {
    merged: Option<&'a MergedPr>,
    wait: Option<&'a Comment>,
    closed: bool,
}

fn card_state(t: &Thread, claim: u64) -> CardState<'_> {
    let merged = t
        .merged
        .iter()
        .filter(|m| m.claim == Some(claim))
        .max_by(|a, b| a.merged_at.cmp(&b.merged_at));
    let after = t
        .comments
        .iter()
        .position(|c| c.id == claim)
        .map_or(&[][..], |i| &t.comments[i + 1..]);
    // A branch whose pull request merged after the `pr-wait` line is not waiting any more; with
    // a time missing on either side the merge is taken as later, so no second pull request is
    // suggested for work already merged.
    let wait = after
        .iter()
        .rev()
        .find(|c| first_line(c).starts_with("pr-wait:"))
        .filter(|w| {
            merged.is_none_or(|m| !w.at.is_empty() && !m.merged_at.is_empty() && m.merged_at < w.at)
        });
    let closed = after
        .iter()
        .any(|c| first_line(c).starts_with("CLOSE-TABLE"));
    CardState {
        merged,
        wait,
        closed,
    }
}

/// Step 5 listed a decision request of the lane on `number` that no leader decision answers.
fn decision_pending(waiting: &[Value], number: u64) -> bool {
    waiting
        .iter()
        .any(|w| w["number"] == json!(number) && w.get("blocked_comment").is_some())
}

/// The most characters of `<what>` a wait record keeps (#2933 S6); the rest is cut.
pub const WAIT_WHAT_MAX: usize = 160;

/// What one `waiting:` line says.
enum WaitLine {
    /// `waiting: <what> since <UTC>`.
    Record { what: String, since: String },
    /// `waiting: done` or `waiting: -`: the lane waits for nothing any more.
    Clear,
}

/// `YYYY-MM-DDTHH:MM:SSZ` with digits only where digits belong, as seconds since the epoch.
pub(crate) fn strict_utc(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let shaped = b.len() == 20
        && b.iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7 | 10 | 13 | 16 | 19) || c.is_ascii_digit());
    if shaped {
        crate::forge::policy::parse_utc(s)
    } else {
        None
    }
}

/// A wait line (#2933 S6): `waiting: <what> since <UTC>` starting at column 0 of the line.
/// `<what>` loses its control characters (nothing a comment says reaches a terminal raw) and is
/// cut at [`WAIT_WHAT_MAX`] characters. A line with no `since`, or a `since` that is not a UTC
/// time, is no record; only `done` and `-` may come without one.
fn wait_line(line: &str) -> Option<WaitLine> {
    let rest = line.strip_prefix("waiting:")?.trim();
    let (what, since) = match rest.rsplit_once(" since ") {
        Some((what, since)) => (what, Some(since.trim())),
        None => (rest, None),
    };
    let what: String = what.chars().filter(|c| !c.is_control()).collect();
    let what = what.trim();
    if matches!(what, "done" | "-") && since.is_none_or(|s| strict_utc(s).is_some()) {
        return Some(WaitLine::Clear);
    }
    let since = since.filter(|s| strict_utc(s).is_some())?;
    if what.is_empty() {
        return None;
    }
    Some(WaitLine::Record {
        what: what.chars().take(WAIT_WHAT_MAX).collect(),
        since: since.to_string(),
    })
}

/// The lane's wait records (#2933 S6): on each Issue the lane holds a live claim on, and each
/// pull request the lane authored or reserved the audit of, the newest `waiting:` line of a
/// comment that names the lane — every lane posts as one account, so the name decides
/// ([`names_lane`]). A later `waiting: done` line clears it; any other later comment does not.
/// Information only: `decide` adds these to `waiting` after the task is chosen.
fn wait_records(lane: &str, snap: &Snapshot) -> Vec<Value> {
    let now = snap
        .now
        .as_deref()
        .and_then(crate::forge::policy::parse_utc);
    let issues = snap
        .threads
        .iter()
        .filter(|t| live_claim(&t.comments, lane).is_some())
        .map(|t| (t.number, &t.comments));
    let prs = snap
        .prs
        .iter()
        .filter(|p| {
            p.author_lane.as_deref() == Some(lane)
                || reserved_by(p).is_some_and(|(_, by)| same_lane(&by, lane))
        })
        .map(|p| (p.number, &p.comments));
    let mut found: Vec<Value> = issues
        .chain(prs)
        .filter_map(|(number, comments)| {
            let mut record = None;
            for c in comments.iter().filter(|c| names_lane(c, lane)) {
                for line in c.body.lines() {
                    match wait_line(line) {
                        Some(WaitLine::Record { what, since }) => {
                            record = Some((what, since, c.id))
                        }
                        Some(WaitLine::Clear) => record = None,
                        None => {}
                    }
                }
            }
            let (what, since, comment) = record?;
            let age = now
                .zip(crate::forge::policy::parse_utc(&since))
                .map(|(now, at)| (now - at).max(0));
            Some(
                json!({"reason": "lane_waiting", "number": number, "what": what,
                "since": since, "age_secs": age, "comment": comment}),
            )
        })
        .collect();
    found.sort_by_key(|w| w["number"].as_u64());
    found
}

/// Decides the next task of `lane` from `snap`. Pure: the same snapshot gives the same bytes.
pub fn decide(lane: &str, snap: &Snapshot) -> Value {
    let mut waiting = Vec::new();
    // Pull requests passed over in steps 2 and 4, each with its reason (#2933 S1).
    let mut pr_skipped: Vec<Value> = Vec::new();
    // The lane's own open pull requests passed over because nothing in them needs the lane
    // now — drafts included, which `pr_skipped` names `draft` like anyone's draft (#3005 P8).
    let mut own_open_prs: Vec<u64> = Vec::new();
    // Cards passed over in steps 6 and 7, each with its reason (#2901), once per Issue.
    let mut skipped: Vec<Value> = Vec::new();
    let mut skip = |entry: Value| {
        if !skipped.iter().any(|s| s["issue"] == entry["issue"]) {
            skipped.push(entry);
        }
    };
    // One judgment for both steps and the end condition (#2901): a `Blocked-By:` reference is
    // open when the open Issue list holds it.
    let open: std::collections::BTreeSet<u64> = snap
        .cards
        .iter()
        .flatten()
        .chain(&snap.open_issues)
        .map(|t| t.number)
        .collect();
    let read_through = read_through(snap);
    let judge =
        |t: &Thread| crate::startable::judge_within(&card(t), &open, read_through, &snap.keep_set);
    let next = (|| {
        // 1. P0: a red tip stops everything else — until a tip-repair pull request is open.
        // Then one lane repairs: its author goes on with it as its own pull request (2.), the
        // others are told it is open and go on down the list (#2873 N2).
        if let Some(tip) = snap.tip.as_ref().filter(|t| t.state == "red") {
            let repairs: Vec<&Pr> = snap.prs.iter().filter(|p| p.tip_repair).collect();
            if repairs.is_empty() {
                return Some(task(
                    "P0",
                    "tip_red",
                    json!({"type": "tip", "head": tip.tip}),
                    "repair the red tip (a PR with a `moai-tip-repair:` line)".into(),
                    json!({"decided_by": tip.decided_by, "detail": tip.detail}),
                ));
            }
            for p in repairs {
                waiting.push(json!({"number": p.number, "reason": "tip_repair_open",
                    "tip": tip.tip, "author_lane": p.author_lane}));
            }
        }
        let mut prs: Vec<&Pr> = snap.prs.iter().collect();
        prs.sort_by_key(|p| p.number);
        // An external pull request is the leader's to report to the user, never lane work
        // (#2664 E1): listed once, then left out of every step below.
        prs.retain(|p| {
            let external = is_external(p, snap.tip_branch.as_deref());
            if external {
                waiting.push(json!({"number": p.number, "reason": "external_pr",
                    "author_association": p.author_association, "base": p.base}));
            }
            !external
        });
        // 2. P1: the lane's own pull requests.
        for pr in prs
            .iter()
            .filter(|p| p.author_lane.as_deref() == Some(lane))
        {
            if let Some(t) = own_pr_task(pr) {
                return Some(t);
            }
            // A PASS with green CI is still work (4b), not passed over.
            if unstick_task(pr).is_some() {
                continue;
            }
            let reason = if pr.draft { "draft" } else { "own_no_blocker" };
            pr_skipped.push(json!({"pr": pr.number, "reason": reason}));
            own_open_prs.push(pr.number);
        }
        // 2b. P1: SYNC — a claimed card whose pull request merged and whose close table is not
        // posted yet: close it before new work (#2880 W3). A card with another open pull
        // request of the lane is still in progress.
        let mut claimed: Vec<&Thread> = snap.threads.iter().collect();
        claimed.sort_by_key(|t| t.number);
        for t in claimed {
            let Some(claim) = live_claim(&t.comments, lane) else {
                continue;
            };
            let open_pr = prs
                .iter()
                .any(|p| p.author_lane.as_deref() == Some(lane) && p.claim_issue == Some(t.number));
            let card = card_state(t, claim);
            if let (Some(m), None, false, false) = (card.merged, card.wait, card.closed, open_pr) {
                return Some(task(
                    "P1",
                    "card_pr_merged",
                    json!({"type": "issue", "number": t.number}),
                    format!(
                        "PR #{} for your claim on #{} is merged: post the close table (first line CLOSE-TABLE #{}) and release the claim (moai-claim-release: comment={claim} by={lane}) before new work; if the card's criteria are not all met yet, say so there and continue the card",
                        m.number, t.number, t.number
                    ),
                    json!({"claim_comment": claim, "merged_pr": m.number}),
                ));
            }
        }
        // 3. P1: audits the lane reserved.
        for pr in prs
            .iter()
            .filter(|p| p.author_lane.as_deref() != Some(lane))
        {
            if let Some(t) = audit_task(pr, lane) {
                return Some(t);
            }
        }
        // 4. P1: another lane's pull request with no auditor; a draft or a reserved one is
        // named with its reason and the list goes on.
        let mut second_ask: Option<Value> = None;
        let mut help_ask: Option<Value> = None;
        for pr in prs
            .iter()
            .filter(|p| p.author_lane.as_deref() != Some(lane))
        {
            if pr.draft {
                pr_skipped.push(json!({"pr": pr.number, "reason": "draft"}));
                continue;
            }
            if let Some((comment, by)) = reserved_by(pr) {
                if unstick_task(pr).is_some() {
                    continue;
                }
                // ④ (#2933 S4): a reservation nobody judges is not "passed over" but a
                // request for a second auditor (taken after this loop, so ③ comes first) or a
                // wait for the leader's handoff.
                match second_audit(pr, lane, snap.now.as_deref()) {
                    Some(Second::Ask(t)) => {
                        second_ask.get_or_insert(t);
                        continue;
                    }
                    Some(Second::Wait(entry)) => {
                        waiting.push(entry);
                        continue;
                    }
                    None => {}
                }
                // ⑤ (#2933 S5): a FAIL nobody repairs is not "passed over" either: an offer of
                // repair help (taken after ④ and 4b) or a wait for the author's consent.
                match repair_help(pr, lane, snap.now.as_deref()) {
                    Some(Help::Offer(t)) => {
                        help_ask.get_or_insert(t);
                        continue;
                    }
                    Some(Help::Wait(entry)) => {
                        waiting.push(entry);
                        continue;
                    }
                    None => {}
                }
                pr_skipped.push(json!({"pr": pr.number, "reason": "audit_reserved",
                    "by": by, "comment": comment}));
                continue;
            }
            // #2973 T2: an audit record in another form already points at this head: ask for no
            // second reservation, and do not read the record as a verdict (the gate does not).
            if let Some(comment) = foreign_audit_record(pr) {
                waiting.push(
                    json!({"number": pr.number, "reason": "foreign_audit_record",
                    "comment": comment, "head": pr.head}),
                );
                continue;
            }
            // #3015 C2: another live lane was offered this head a moment ago; its reservation
            // comment is not on GitHub yet. Offer this lane the next one.
            if let Some(p) =
                proposed_elsewhere(snap, lane, "reserve_audit", pr.number, Some(&pr.head))
            {
                pr_skipped.push(json!({"pr": pr.number, "reason": "proposed_to_other_lane",
                    "by": p.lane, "lease_until": p.lease_until}));
                continue;
            }
            return Some(task(
                "P1",
                "reserve_audit",
                pr_target(pr),
                format!(
                    "reserve the audit of PR #{} (moai-audit-claim: lane={lane} head={}) after checking you wrote no commit in it",
                    pr.number, pr.head
                ),
                json!({"author_lane": pr.author_lane}),
            ));
        }
        // 4a. P1: ④ ask for a second auditor of a reservation nobody judges (#2933 S4), after
        // every pull request with no auditor (③) was offered.
        if let Some(t) = second_ask {
            return Some(t);
        }
        // 4b. P1: a pull request with a PASS on its head and green CI that is still open (#2933
        // S3 ⑥) — another lane's, or the lane's own: its author can act on the gate's reason too.
        if let Some(t) = prs.iter().find_map(|p| unstick_task(p)) {
            return Some(t);
        }
        // 4c. P1: ⑤ offer repair help for a FAIL nobody repairs (#2933 S5), after every audit
        // step and the passed pull requests, before any Issue.
        if let Some(t) = help_ask {
            return Some(t);
        }
        // 5. A decision request of the lane that a leader decision now answers.
        let threads = snap
            .threads
            .iter()
            .map(|t| {
                (
                    t.number,
                    &t.comments,
                    live_claim(&t.comments, lane).is_some(),
                )
            })
            .chain(prs.iter().map(|p| {
                (
                    p.number,
                    &p.comments,
                    p.author_lane.as_deref() == Some(lane),
                )
            }));
        for (number, comments, claimed) in threads {
            let Some(bi) = comments
                .iter()
                .rposition(|c| blocked_line(c, lane, claimed).is_some())
            else {
                continue;
            };
            let blocked = &comments[bi];
            let after = &comments[bi + 1..];
            match after.iter().find(|c| leader_decision(c)) {
                Some(d) if after.iter().any(|c| decision_applied(c, d.id)) => {}
                Some(d) => {
                    return Some(task(
                        "P1",
                        "resume_decision",
                        json!({"type": "thread", "number": number}),
                        format!(
                            "resume #{number} with the leader decision in comment {}",
                            d.id
                        ),
                        json!({"blocked_comment": blocked.id, "decision_comment": d.id,
                               "decision": first_line(d)}),
                    ))
                }
                None => waiting.push(json!({"number": number, "blocked_comment": blocked.id,
                    "line": blocked_line(blocked, lane, claimed)})),
            }
        }
        // The lane's live claims on open cards — not merged, no close table — its own pull
        // request waiting included (#2933 E). A card that is not startable (on hold, …) or waits
        // for a decision is not counted (#2954 audit B1). At the cap no new Issue is taken.
        let mut live_cards: Vec<u64> = snap
            .threads
            .iter()
            .filter(|t| judge(t).is_none() && !decision_pending(&waiting, t.number))
            .filter(|t| {
                live_claim(&t.comments, lane).is_some_and(|claim| {
                    let card = card_state(t, claim);
                    card.merged.is_none() && !card.closed
                })
            })
            .map(|t| t.number)
            .collect();
        live_cards.sort_unstable();
        let at_cap = live_cards.len() >= CARD_CAP;
        if at_cap {
            waiting.push(json!({"reason": "card_cap", "cards": live_cards, "limit": CARD_CAP}));
        }
        // 6. P2: the next step of a card the lane claims.
        let own_pr_issues: Vec<u64> = prs
            .iter()
            .filter(|p| p.author_lane.as_deref() == Some(lane))
            .filter_map(|p| p.claim_issue)
            .collect();
        let mut threads: Vec<&Thread> = snap.threads.iter().collect();
        threads.sort_by_key(|t| t.number);
        for t in &threads {
            let Some(claim) = live_claim(&t.comments, lane) else {
                continue;
            };
            if own_pr_issues.contains(&t.number) {
                continue;
            }
            if decision_pending(&waiting, t.number) {
                continue;
            }
            // A claimed card on hold, left out by the goal, an epic or blocked is not the next
            // step (#2901 AC1, the #2345 case): it is named and the list goes on.
            if let Some(s) = judge(t) {
                skip(s.entry(t.number));
                continue;
            }
            let card = card_state(t, claim);
            // A pushed branch held back by the open-PR limit (`pr-wait:` after the claim, no pull
            // request of the lane for the card): open it as a draft now instead of waiting for
            // a slot — the merge gate marks a draft ready once it has its PASS (leader decision
            // #1975 6870150891, #2856 audit B2).
            if let Some(w) = card.wait {
                return Some(task(
                    "P2",
                    "open_draft_pr",
                    json!({"type": "issue", "number": t.number}),
                    format!(
                        "open the pushed branch of #{} as a draft pull request (gh pr create --draft); the open-PR limit does not hold a draft",
                        t.number
                    ),
                    json!({"claim_comment": claim, "pr_wait_comment": w.id}),
                ));
            }
            // Merged: step 2b named it, or its close table is posted (the release follows).
            if card.merged.is_some() {
                continue;
            }
            return Some(task(
                "P2",
                "continue_card",
                json!({"type": "issue", "number": t.number}),
                format!("continue your claimed card #{} ({})", t.number, t.title),
                json!({"claim_comment": claim}),
            ));
        }
        // 7. P2–P4: an open Issue that is startable and nobody claims. The open Issues the
        // collection did not read in detail because they are not startable are named first.
        if at_cap {
            return None;
        }
        for t in snap.cards.iter().flatten() {
            if let Some(s) = judge(t) {
                skip(s.entry(t.number));
            }
        }
        for t in &snap.open_issues {
            if let Some(s) = judge(t) {
                skip(s.entry(t.number));
                continue;
            }
            if let Some(c) = t.comments.iter().find(|c| claim_session(c).is_some()) {
                skip(json!({"issue": t.number, "reason": "claimed", "claim_comment": c.id}));
                continue;
            }
            // #3015 C2: offered to another live lane a moment ago, claim not yet on GitHub.
            if let Some(p) = proposed_elsewhere(snap, lane, "pick_issue", t.number, None) {
                skip(
                    json!({"issue": t.number, "reason": "proposed_to_other_lane",
                    "by": p.lane, "lease_until": p.lease_until}),
                );
                continue;
            }
            return Some(task(
                "P2",
                "pick_issue",
                json!({"type": "issue", "number": t.number}),
                format!(
                    "claim open Issue #{} ({}) after reading its newest comments",
                    t.number, t.title
                ),
                json!({"labels": t.labels}),
            ));
        }
        None
    })();
    // The lane's own wait records (#2933 S6) come last and change nothing above.
    waiting.extend(wait_records(lane, snap));
    // The lane-wide end (#2901, #2515): shared with `leader-round` through [`end_condition`]
    // (#2902 O3b), which judges with the same `judge_within`, open set and read-through.
    let mut v = json!({
        "lane": lane,
        "next": next,
        "waiting": waiting,
        "skipped": skipped,
        "pr_skipped": pr_skipped,
        "own_open_prs": own_open_prs,
        "end_condition": end_condition(snap),
        "partial": snap.partial,
        "api_calls": snap.api_calls,
        "writes": false,
    });
    if let Some(now) = &snap.now {
        v["now"] = json!(now);
    }
    if !snap.ignored.is_empty() {
        v["ignored_control_lines"] = snap.ignored.to_json();
    }
    v
}

/// `--explain` (#2933 S1): one line for each pull request passed over, one for each Issue
/// skipped, and a last line for the end condition.
pub fn explain_lines(v: &Value) -> Vec<String> {
    let none = Vec::new();
    let prs = v["pr_skipped"].as_array().unwrap_or(&none).iter().map(|p| {
        let by = match (p["by"].as_str(), p["comment"].as_u64()) {
            (Some(by), Some(c)) => format!(" by {by} (comment {c})"),
            _ => String::new(),
        };
        format!(
            "PR #{} passed over: {}{by}",
            p["pr"],
            p["reason"].as_str().unwrap_or("?")
        )
    });
    let issues = v["skipped"].as_array().unwrap_or(&none).iter().map(|s| {
        format!(
            "Issue #{} skipped: {}",
            s["issue"],
            s["reason"].as_str().unwrap_or("?")
        )
    });
    let end = &v["end_condition"];
    prs.chain(issues)
        .chain(std::iter::once(format!(
            "end_condition: open_prs={} startable={} met={}",
            end["open_prs"], end["startable"], end["met"]
        )))
        .collect()
}

/// The lane-wide end (#2901, #2515) of `snap`: no open pull request and no startable open
/// Issue, a claimed one included — a claimed card is still work. Unknown while the list was
/// not read or read in part. `lane-next` and `leader-round` (#2902) read the same judgment.
pub fn end_condition(snap: &Snapshot) -> Value {
    let open: std::collections::BTreeSet<u64> = snap
        .cards
        .iter()
        .flatten()
        .chain(&snap.open_issues)
        .map(|t| t.number)
        .collect();
    let through = read_through(snap);
    let startable = snap.cards.as_ref().and_then(|cards| {
        let n = cards
            .iter()
            .filter(|t| {
                crate::startable::judge_within(&card(t), &open, through, &snap.keep_set).is_none()
            })
            .count() as u64;
        (n > 0 || !snap.cards_truncated).then_some(n)
    });
    let open_prs = (snap.cards.is_some() || !snap.prs.is_empty()).then_some(snap.prs.len() as u64);
    crate::startable::end_condition(open_prs, startable)
}

/// The one-line summary for a terminal (D2): stderr only. It carries no text read from GitHub
/// (titles, comment lines) — only fixed words, numbers and a hex head — so nothing a comment
/// says can reach the terminal as a control sequence (#2799 6867586011).
pub fn summary_line(v: &Value) -> String {
    match v["next"].as_object() {
        Some(n) => {
            let number = n["target"]["number"]
                .as_u64()
                .map_or(String::new(), |x| format!(" #{x}"));
            let head = n["target"]["head"]
                .as_str()
                .filter(|h| is_hex40(h))
                .map_or(String::new(), |h| format!(" head {}", &h[..10]));
            format!(
                "lane-next: {} {}{number}{head}",
                n["priority"].as_str().unwrap_or("?"),
                n["kind"].as_str().unwrap_or("?"),
            )
        }
        None => format!(
            "lane-next: nothing to do now ({} waiting, {} skipped, {} PRs passed)",
            v["waiting"].as_array().map_or(0, Vec::len),
            v["skipped"].as_array().map_or(0, Vec::len),
            v["pr_skipped"].as_array().map_or(0, Vec::len)
        ),
    }
}

// --- collection --------------------------------------------------------------------------

/// The repository and lane a collection reads for.
pub struct Target<'a> {
    pub owner: &'a str,
    pub repo: &'a str,
    pub lane: &'a str,
    /// The integration branch whose CI is P0; `None` takes the base most open pull requests
    /// target (the integration branch while one is in use).
    pub tip_branch: Option<&'a str>,
    /// The local clone `git rev-list` walks for the tip judgment.
    pub dir: &'a Path,
}

/// Sends at most [`API_BUDGET`] requests; the next one is refused with `budget`.
struct Budgeted<'t, T: Transport> {
    inner: &'t T,
    used: Cell<u32>,
}

impl<T: Transport> Transport for Budgeted<'_, T> {
    fn send(&self, req: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
        if self.used.get() >= API_BUDGET {
            return Err("budget".into());
        }
        self.used.set(self.used.get() + 1);
        self.inner.send(req)
    }
}

/// GitHub's GraphQL endpoint: one request reads many lists, and it is limited by its own
/// points per hour, apart from the REST requests (GitHub Docs, "Rate limits and query limits
/// for the GraphQL API").
const GRAPHQL_URL: &str = "https://api.github.com/graphql";
/// Issues read in one GraphQL request.
pub const ISSUES_PER_QUERY: usize = 25;
/// Newest comments read per thread (GraphQL's largest page).
const COMMENTS_READ: u64 = 100;

/// What the startable judgment reads of an Issue (#2901): body, labels, open sub-issues and
/// the Issues GitHub reports as blocking it.
macro_rules! card_fields {
    () => {
        "number title body labels(first:20){nodes{name}} \
subIssuesSummary{total completed} blockedBy(first:20){nodes{number state}}"
    };
}

/// Open pull requests with their newest comments, the lane's two searches and the oldest
/// hundred open Issues with what the startable judgment reads (#2901), in one request.
const LISTS_QUERY: &str = concat!(
    "query($owner:String!,$repo:String!,$claims:String!,$blocked:String!){\
repository(owner:$owner,name:$repo){\
pullRequests(states:OPEN,first:100,orderBy:{field:CREATED_AT,direction:ASC}){totalCount nodes{\
number title body headRefOid isDraft mergeable baseRefName authorAssociation \
comments(last:100){totalCount nodes{databaseId authorAssociation body createdAt}}}}\
issues(states:OPEN,first:100,orderBy:{field:CREATED_AT,direction:ASC}){totalCount nodes{",
    card_fields!(),
    "}}}\
claims:search(query:$claims,type:ISSUE,first:30){nodes{...on Issue{number} ...on PullRequest{number}}}\
blocked:search(query:$blocked,type:ISSUE,first:30){nodes{...on Issue{number} ...on PullRequest{number}}}}"
);

/// One Issue's startable fields, newest comments and the merged pull requests that refer to
/// it.
fn issue_fields(n: u64) -> String {
    format!(
        "i{n}:issue(number:{n}){{{} \
comments(last:{COMMENTS_READ}){{totalCount nodes{{databaseId authorAssociation body createdAt}}}} \
timelineItems(itemTypes:[CROSS_REFERENCED_EVENT],last:50){{nodes{{...on CrossReferencedEvent{{\
source{{...on PullRequest{{number merged mergedAt body}}}}}}}}}}}}",
        card_fields!()
    )
}

/// Sends one GraphQL query; the `data` and, when GitHub also answered errors next to the data,
/// their messages (a missing Issue, for example).
fn graphql<T: Transport>(t: &T, query: &str, variables: Value) -> Result<(Value, Option<String>)> {
    let req = HttpRequest::new("POST", GRAPHQL_URL)
        .with_body(json!({"query": query, "variables": variables}));
    let resp = t.send(&req)?;
    if resp.status != 200 {
        return Err(format!("GraphQL returned HTTP {}", resp.status));
    }
    let body = resp.body.unwrap_or(Value::Null);
    let errors = body["errors"]
        .as_array()
        .filter(|e| !e.is_empty())
        .map(|e| {
            e.iter()
                .map(|x| x["message"].as_str().unwrap_or("error"))
                .collect::<Vec<_>>()
                .join("; ")
        });
    if !body["data"].is_object() {
        return Err(errors.unwrap_or_else(|| "GraphQL answered without data".into()));
    }
    Ok((body["data"].clone(), errors))
}

/// The comments of a GraphQL connection, oldest first, and whether older ones were left out.
///
/// Only a comment a repository member wrote is returned (Issue #3052); `ignored` takes what was
/// left out. `more` compares the total with the nodes GitHub sent, before anything is left out.
fn gql_comments(
    conn: &Value,
    ignored: &mut crate::comment_authority::Dropped,
) -> (Vec<Comment>, bool) {
    let mut nodes: Vec<Value> = conn["nodes"].as_array().cloned().unwrap_or_default();
    let read = nodes.len() as u64;
    ignored.merge(crate::comment_authority::retain_graphql(&mut nodes));
    let list: Vec<Comment> = nodes
        .iter()
        .map(|c| Comment {
            id: c["databaseId"].as_u64().unwrap_or(0),
            body: c["body"].as_str().unwrap_or("").to_string(),
            at: c["createdAt"].as_str().unwrap_or("").to_string(),
        })
        .collect();
    let more = conn["totalCount"].as_u64().unwrap_or(0) > read;
    (list, more)
}

/// An Issue read by [`issue_fields`] as a thread.
fn gql_thread(i: &Value, ignored: &mut crate::comment_authority::Dropped) -> (Thread, bool) {
    let (comments, more) = gql_comments(&i["comments"], ignored);
    let merged = i["timelineItems"]["nodes"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|e| &e["source"])
                .filter(|pr| pr["merged"].as_bool() == Some(true))
                .filter_map(|pr| {
                    Some(MergedPr {
                        number: pr["number"].as_u64()?,
                        claim: body_claim(pr["body"].as_str().unwrap_or("")).map(|(_, c)| c),
                        merged_at: pr["mergedAt"].as_str().unwrap_or("").to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let labels = i["labels"]["nodes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|l| l["name"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let children = &i["subIssuesSummary"];
    let blocked_by = i["blockedBy"]["nodes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|b| b["state"].as_str() == Some("OPEN"))
                .filter_map(|b| b["number"].as_u64())
                .collect()
        })
        .unwrap_or_default();
    (
        Thread {
            number: i["number"].as_u64().unwrap_or(0),
            title: i["title"].as_str().unwrap_or("").to_string(),
            labels,
            comments,
            merged,
            body: i["body"].as_str().unwrap_or("").to_string(),
            open_children: children["total"]
                .as_u64()
                .unwrap_or(0)
                .saturating_sub(children["completed"].as_u64().unwrap_or(0)),
            blocked_by,
        },
        more,
    )
}

/// `Moai-Claim: <issue>#<comment>` in a body.
/// A bare line wins; without one, the first inline `Moai-Claim: <digits>#<digits>` (in a list
/// item or code span) counts, the way the merge gate's G11 reads the marker anywhere in the
/// body (`gate_collect::has_body_claim`; WF-OBS 6874554271, #2401).
pub(crate) fn body_claim(body: &str) -> Option<(u64, u64)> {
    let bare = body.lines().find_map(|l| {
        let rest = l.trim().strip_prefix("Moai-Claim:")?.trim();
        let (issue, comment) = rest.split_once('#')?;
        Some((issue.trim().parse().ok()?, comment.trim().parse().ok()?))
    });
    bare.or_else(|| {
        body.match_indices("Moai-Claim:").find_map(|(at, m)| {
            let rest = body[at + m.len()..].trim_start();
            let digits = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
            let n = digits(rest);
            let tail = rest[n..].strip_prefix('#')?;
            let k = digits(tail);
            Some((rest[..n].parse().ok()?, tail[..k].parse().ok()?))
        })
    })
}

/// The tip's state as #2831 states P0 (D8(a)) — the merge gate's own judgment, one copy
/// (#2856 D3, merged as `gate_collect::d8a_judgment` by #2869).
pub use crate::gate_collect::d8a_judgment;

/// P0 input: the tip commit judged by [`d8a_judgment`]; while it reads `pending` (running, or
/// only cancelled), the earlier first-parent tip commits are read in turn, at most
/// `gate_collect::TIP_WALK`, and the first with a completed judgment decides. When the local
/// clone lacks the newest tip (no fetch here: reads only), the tip commit alone is judged and
/// the returned note says so.
fn tip_d8a<T: Transport>(
    t: &T,
    base: &str,
    dir: &Path,
    tip: &str,
) -> Result<(Tip, Option<String>)> {
    let walk = crate::audit_delta::command(dir)
        .args([
            "rev-list",
            "--first-parent",
            &format!("--max-count={}", crate::gate_collect::TIP_WALK),
            tip,
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let (shas, note): (Vec<String>, Option<String>) = match &walk {
        Some(out) => (out.lines().map(str::to_string).collect(), None),
        None => (
            vec![tip.to_string()],
            Some(format!(
                "tip CI: {tip} is not in the local clone; judged the tip commit alone, without earlier commits"
            )),
        ),
    };
    for sha in &shas {
        let j = d8a_judgment(&crate::gate_collect::tip_runs(t, base, sha)?);
        let state = j["state"].as_str().unwrap_or("unknown").to_string();
        if state == "pending" {
            continue;
        }
        return Ok((
            Tip {
                state,
                tip: tip.to_string(),
                decided_by: Some(sha.clone()),
                detail: j.get("failed").map(Value::to_string).unwrap_or_default(),
            },
            note,
        ));
    }
    Ok((
        Tip {
            state: "unknown".into(),
            tip: tip.to_string(),
            decided_by: None,
            detail: format!("no completed job on the last {} tip commit(s)", shas.len()),
        },
        note,
    ))
}

/// Reads one snapshot for `target`, higher priorities first, within [`API_BUDGET`] requests:
/// one GraphQL request for the lists, the tip's CI (REST), one GraphQL request per
/// [`ISSUES_PER_QUERY`] Issues, then the CI of the lane's own pull requests and of the others
/// with a PASS on their head now (REST).
pub fn collect<T: Transport>(target: &Target<'_>, transport: &T) -> Snapshot {
    let t = Budgeted {
        inner: transport,
        used: Cell::new(0),
    };
    let base = format!(
        "https://api.github.com/repos/{}/{}",
        target.owner, target.repo
    );
    let mut snap = Snapshot::default();
    let miss = |what: String, e: String, snap: &mut Snapshot| {
        snap.partial.push(if e == "budget" {
            format!("{what}: request budget ({API_BUDGET}) spent")
        } else {
            format!("{what}: {e}")
        });
    };
    // P1 and 5–7: the lists, in one request.
    let search = |text: String| {
        format!(
            "repo:{}/{} is:open in:comments \"{text}\"",
            target.owner, target.repo
        )
    };
    let vars = json!({"owner": target.owner, "repo": target.repo,
        "claims": search(format!("session={}", target.lane)),
        "blocked": search(format!("LANE-BLOCKED {}", target.lane))});
    let lists = match graphql(&t, LISTS_QUERY, vars) {
        Ok((data, errors)) => {
            if let Some(e) = errors {
                snap.partial.push(format!("lists: {e}"));
            }
            data
        }
        Err(e) => {
            miss("open pull requests and Issues".into(), e, &mut snap);
            Value::Null
        }
    };
    let repo = &lists["repository"];
    let pulls = repo["pullRequests"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if repo["pullRequests"]["totalCount"].as_u64().unwrap_or(0) > pulls.len() as u64 {
        snap.partial.push(format!(
            "only the oldest {} open pull requests read",
            pulls.len()
        ));
    }
    // P0: the tip — the named branch, else the base most open pull requests target.
    let mut bases: BTreeMap<&str, usize> = BTreeMap::new();
    for p in &pulls {
        if let Some(b) = p["baseRefName"].as_str() {
            *bases.entry(b).or_default() += 1;
        }
    }
    let tip_branch = target.tip_branch.map(str::to_string).or_else(|| {
        bases
            .iter()
            .max_by_key(|(_, n)| **n)
            .map(|(b, _)| (*b).to_string())
    });
    snap.tip_branch = tip_branch.clone();
    match tip_branch {
        None => snap.partial.push(TIP_BASE_UNKNOWN.into()),
        Some(tip_branch) => {
            match crate::gate_collect::get_json(&t, &format!("{base}/branches/{tip_branch}")) {
                Ok((b, _)) => {
                    let sha = b["commit"]["sha"].as_str().unwrap_or("").to_string();
                    match tip_d8a(&t, &base, target.dir, &sha) {
                        Ok((tip, note)) => {
                            snap.tip = Some(tip);
                            if let Some(n) = note {
                                snap.partial.push(n);
                            }
                        }
                        Err(e) => miss("tip CI".into(), e, &mut snap),
                    }
                }
                Err(e) => miss("tip branch".into(), e, &mut snap),
            }
        }
    }
    let mut claims: Vec<(u64, u64)> = Vec::new();
    for p in &pulls {
        let number = p["number"].as_u64().unwrap_or(0);
        let body = p["body"].as_str().unwrap_or("");
        let (comments, more) = gql_comments(&p["comments"], &mut snap.ignored);
        if more {
            snap.partial.push(format!(
                "PR #{number}: only the newest {COMMENTS_READ} comments read"
            ));
        }
        let claim = body_claim(body);
        if let Some(c) = claim {
            claims.push(c);
        }
        snap.prs.push(Pr {
            number,
            title: p["title"].as_str().unwrap_or("").to_string(),
            head: p["headRefOid"].as_str().unwrap_or("").to_string(),
            draft: p["isDraft"].as_bool().unwrap_or(false),
            base: p["baseRefName"].as_str().unwrap_or("").to_string(),
            author_association: p["authorAssociation"].as_str().unwrap_or("").to_string(),
            claim_issue: claim.map(|(i, _)| i),
            conflicting: match p["mergeable"].as_str() {
                Some("CONFLICTING") => Some(true),
                Some("MERGEABLE") => Some(false),
                _ => None,
            },
            tip_repair: is_tip_repair(body),
            comments,
            ..Pr::default()
        });
    }
    // 5–7: the Issues to read — the claim Issues of the pull requests (for their authors), the
    // lane's threads and the oldest open Issues.
    let pr_numbers: Vec<u64> = snap.prs.iter().map(|p| p.number).collect();
    let mut own: Vec<u64> = ["claims", "blocked"]
        .iter()
        .flat_map(|k| lists[*k]["nodes"].as_array().cloned().unwrap_or_default())
        .filter_map(|n| n["number"].as_u64())
        .filter(|n| !pr_numbers.contains(n))
        .collect();
    own.sort_unstable();
    own.dedup();
    // #2901: every open Issue of the list is judged with what the list already carries (no
    // request more), and only the oldest startable ones are read in detail — five held ones
    // at the front no longer hide the sixth.
    if let Some(nodes) = repo["issues"]["nodes"].as_array() {
        let cards: Vec<Thread> = nodes
            .iter()
            .map(|i| gql_thread(i, &mut snap.ignored).0)
            .collect();
        if repo["issues"]["totalCount"].as_u64().unwrap_or(0) > cards.len() as u64 {
            snap.cards_truncated = true;
            snap.partial
                .push(format!("only the oldest {} open Issues read", cards.len()));
        }
        snap.cards = Some(cards);
    }
    // The active goal's exclusions, from the local clone (no request).
    match crate::goal::show(target.dir) {
        Ok(g) if g["state"] == "active" => {
            match serde_json::from_value(g["goal"]["exclusions"].clone()) {
                Ok(keep) => snap.keep_set = keep,
                Err(e) => snap.partial.push(format!("goal exclusions: {e}")),
            }
        }
        Ok(_) => {}
        Err(e) => snap.partial.push(format!("goal exclusions: {e}")),
    }
    let open: std::collections::BTreeSet<u64> =
        snap.cards.iter().flatten().map(|t| t.number).collect();
    let through = read_through(&snap);
    let mut free: Vec<u64> = snap
        .cards
        .iter()
        .flatten()
        .filter(|t| {
            crate::startable::judge_within(&card(t), &open, through, &snap.keep_set).is_none()
        })
        .map(|t| t.number)
        .collect();
    if free.len() > FREE_ISSUE_SCAN {
        free.truncate(FREE_ISSUE_SCAN);
        snap.partial.push(format!(
            "only the oldest {FREE_ISSUE_SCAN} startable open Issues read in detail"
        ));
    }
    let mut wanted: Vec<u64> = claims.iter().map(|(i, _)| *i).collect();
    wanted.extend(&own);
    wanted.extend(&free);
    let mut seen = std::collections::BTreeSet::new();
    wanted.retain(|n| seen.insert(*n));
    let mut issues: BTreeMap<u64, (Thread, bool)> = BTreeMap::new();
    for chunk in wanted.chunks(ISSUES_PER_QUERY) {
        let fields: String = chunk.iter().map(|n| issue_fields(*n)).collect();
        let query = format!(
            "query($owner:String!,$repo:String!){{repository(owner:$owner,name:$repo){{{fields}}}}}"
        );
        match graphql(
            &t,
            &query,
            json!({"owner": target.owner, "repo": target.repo}),
        ) {
            Ok((data, errors)) => {
                if let Some(e) = errors {
                    snap.partial.push(format!("Issues: {e}"));
                }
                for n in chunk {
                    let i = &data["repository"][format!("i{n}")];
                    if i.is_object() {
                        issues.insert(*n, gql_thread(i, &mut snap.ignored));
                    }
                }
            }
            Err(e) => miss(
                format!(
                    "Issues {}",
                    chunk
                        .iter()
                        .map(|n| format!("#{n}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
                e,
                &mut snap,
            ),
        }
    }
    // Who wrote each pull request: the lane of the claim its body names, read in the claim
    // Issue; a claim older than the comments read there is read by itself (REST).
    let mut claim_lane: BTreeMap<u64, Option<String>> = BTreeMap::new();
    for (idx, p) in pulls.iter().enumerate() {
        let number = snap.prs[idx].number;
        let Some((issue, comment)) = body_claim(p["body"].as_str().unwrap_or("")) else {
            continue;
        };
        if let std::collections::btree_map::Entry::Vacant(slot) = claim_lane.entry(comment) {
            let read = issues
                .get(&issue)
                .and_then(|(th, _)| th.comments.iter().find(|c| c.id == comment))
                .map(claim_session);
            let lane = match read {
                Some(lane) => lane,
                None => match crate::gate_collect::get_json(
                    &t,
                    &format!("{base}/issues/comments/{comment}"),
                ) {
                    Ok((c, _)) => {
                        // Issue #3052: a claim line counts only when a member wrote it.
                        let mut one = vec![c];
                        snap.ignored
                            .merge(crate::comment_authority::retain_rest(&mut one));
                        one.first().and_then(|c| {
                            claim_session(&Comment {
                                id: comment,
                                body: c["body"].as_str().unwrap_or("").to_string(),
                                ..Comment::default()
                            })
                        })
                    }
                    Err(e) => {
                        miss(
                            format!("claim comment {comment} of PR #{number}"),
                            e,
                            &mut snap,
                        );
                        None
                    }
                },
            };
            slot.insert(lane);
        }
        snap.prs[idx].author_lane = claim_lane[&comment].clone();
    }
    let take = |n: u64, snap: &mut Snapshot| -> Option<Thread> {
        match issues.get(&n) {
            Some((th, more)) => {
                let note = format!("#{n}: only the newest {COMMENTS_READ} comments read");
                if *more && !snap.partial.contains(&note) {
                    snap.partial.push(note);
                }
                Some(th.clone())
            }
            None => {
                if !snap.partial.iter().any(|p| p.contains(&format!("#{n}"))) {
                    snap.partial.push(format!("#{n}: not read"));
                }
                None
            }
        }
    };
    for n in own {
        if let Some(th) = take(n, &mut snap) {
            snap.threads.push(th);
        }
    }
    for n in free {
        if let Some(th) = take(n, &mut snap) {
            snap.open_issues.push(th);
        }
    }
    // The CI of the lane's own pull requests, then of the others with a PASS on their head now
    // (#2933 S3 ⑥, leader decision C): what the budget leaves unread is named in `partial`.
    let own_first: Vec<usize> = (0..snap.prs.len())
        .filter(|i| snap.prs[*i].author_lane.as_deref() == Some(target.lane))
        .chain((0..snap.prs.len()).filter(|i| {
            let p = &snap.prs[*i];
            p.author_lane.as_deref() != Some(target.lane)
                && pass_on_head(p).is_some()
                && !is_external(p, snap.tip_branch.as_deref())
        }))
        .collect();
    for i in own_first {
        let pr = &mut snap.prs[i];
        match crate::gate_collect::tip_runs(&t, &base, &pr.head) {
            Ok(runs) => {
                let j = crate::gate_collect::completed_judgment(&runs);
                pr.ci = j["state"].as_str().map(str::to_string);
                pr.ci_detail = j.get("failed").map(Value::to_string);
                pr.ci_run = runs
                    .iter()
                    .filter(|r| r["conclusion"].as_str() == Some("success"))
                    .find_map(|r| {
                        let rest = r["details_url"].as_str()?.split("/runs/").nth(1)?;
                        rest.split('/').next()?.parse().ok()
                    });
            }
            Err(e) => snap.partial.push(if e == "budget" {
                format!(
                    "CI of PR #{}: request budget ({API_BUDGET}) spent",
                    pr.number
                )
            } else {
                format!("CI of PR #{}: {e}", pr.number)
            }),
        }
    }
    snap.api_calls = t.used.get();
    snap
}

/// The open pull requests with their newest comments, and the first fifty open Issues with
/// theirs.
const FLEET_FIRST_QUERY: &str = concat!(
    "query($owner:String!,$repo:String!){repository(owner:$owner,name:$repo){\
pullRequests(states:OPEN,first:100,orderBy:{field:CREATED_AT,direction:ASC}){totalCount nodes{\
number title body headRefOid isDraft mergeable \
comments(last:100){totalCount nodes{databaseId authorAssociation body createdAt}}}}\
issues(states:OPEN,first:50,orderBy:{field:CREATED_AT,direction:ASC}){totalCount \
pageInfo{hasNextPage endCursor} nodes{",
    card_fields!(),
    " comments(last:100){totalCount nodes{databaseId authorAssociation body createdAt}}}}}}"
);

/// The next fifty open Issues, after `$after`.
const FLEET_PAGE_QUERY: &str = concat!(
    "query($owner:String!,$repo:String!,$after:String!){repository(owner:$owner,name:$repo){\
issues(states:OPEN,first:50,after:$after,orderBy:{field:CREATED_AT,direction:ASC}){totalCount \
pageInfo{hasNextPage endCursor} nodes{",
    card_fields!(),
    " comments(last:100){totalCount nodes{databaseId authorAssociation body createdAt}}}}}}"
);

/// One fleet-wide read for `leader-round` (#2902 O3b): the open pull requests with their
/// comments and every open Issue with its newest comments, in [`Snapshot::threads`] (and, for
/// the startable judgment, in [`Snapshot::cards`] without comments). One collection for all
/// lanes instead of one `collect` per lane, within the same [`API_BUDGET`]; what the budget or
/// a failed read left unread is named in `partial`. Reads only: GraphQL `query` requests, no
/// mutation and no REST write. The tip's CI is not read (the round does not judge it).
pub fn collect_fleet<T: Transport>(owner: &str, repo: &str, dir: &Path, transport: &T) -> Snapshot {
    let t = Budgeted {
        inner: transport,
        used: Cell::new(0),
    };
    let mut snap = Snapshot::default();
    // False when a list came back with errors, without its nodes or with pull requests left
    // out: the cards then stay unknown, so the end condition is never met on a gap (#2948
    // audit I2). Issues left past the budget are `cards_truncated` instead.
    let mut lists_whole = true;
    let vars = json!({"owner": owner, "repo": repo});
    let first = match graphql(&t, FLEET_FIRST_QUERY, vars.clone()) {
        Ok((data, errors)) => {
            if let Some(e) = errors {
                snap.partial.push(format!("lists: {e}"));
                lists_whole = false;
            }
            data
        }
        Err(e) => {
            snap.partial.push(if e == "budget" {
                format!("open pull requests and Issues: request budget ({API_BUDGET}) spent")
            } else {
                format!("open pull requests and Issues: {e}")
            });
            snap.api_calls = t.used.get();
            return snap;
        }
    };
    if !first["repository"]["pullRequests"]["nodes"].is_array()
        || !first["repository"]["issues"]["nodes"].is_array()
    {
        snap.partial
            .push("lists: the answer holds no open pull request or Issue list".into());
        lists_whole = false;
    }
    let pulls = first["repository"]["pullRequests"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if first["repository"]["pullRequests"]["totalCount"]
        .as_u64()
        .unwrap_or(0)
        > pulls.len() as u64
    {
        snap.partial.push(format!(
            "only the oldest {} open pull requests read",
            pulls.len()
        ));
        lists_whole = false;
    }
    let mut issues: Vec<Thread> = Vec::new();
    let mut page = first["repository"]["issues"].clone();
    let total = page["totalCount"].as_u64().unwrap_or(0);
    loop {
        for node in page["nodes"].as_array().into_iter().flatten() {
            let (th, more) = gql_thread(node, &mut snap.ignored);
            if more {
                snap.partial.push(format!(
                    "#{}: only the newest {COMMENTS_READ} comments read",
                    th.number
                ));
            }
            issues.push(th);
        }
        let next = page["pageInfo"]["hasNextPage"].as_bool() == Some(true);
        let cursor = page["pageInfo"]["endCursor"].as_str().map(str::to_string);
        let (true, Some(after)) = (next, cursor) else {
            if next {
                snap.partial
                    .push("open Issues: the page had no cursor to read on from".into());
            }
            break;
        };
        let mut vars = vars.clone();
        vars["after"] = json!(after);
        match graphql(&t, FLEET_PAGE_QUERY, vars) {
            Ok((data, errors)) => {
                if let Some(e) = errors {
                    snap.partial.push(format!("open Issues: {e}"));
                    lists_whole = false;
                }
                page = data["repository"]["issues"].clone();
            }
            Err(e) => {
                snap.partial.push(if e == "budget" {
                    format!(
                        "open Issues after the oldest {}: request budget ({API_BUDGET}) spent",
                        issues.len()
                    )
                } else {
                    format!("open Issues after the oldest {}: {e}", issues.len())
                });
                break;
            }
        }
    }
    if total > issues.len() as u64 {
        snap.cards_truncated = true;
        snap.partial
            .push(format!("only the oldest {} open Issues read", issues.len()));
    }
    for p in &pulls {
        let body = p["body"].as_str().unwrap_or("");
        let (comments, more) = gql_comments(&p["comments"], &mut snap.ignored);
        let number = p["number"].as_u64().unwrap_or(0);
        if more {
            snap.partial.push(format!(
                "PR #{number}: only the newest {COMMENTS_READ} comments read"
            ));
        }
        let claim = body_claim(body);
        // The author lane, from the claim comment when its Issue was read (no request more).
        let author_lane = claim.and_then(|(issue, comment)| {
            issues
                .iter()
                .find(|th| th.number == issue)?
                .comments
                .iter()
                .find(|c| c.id == comment)
                .and_then(claim_session)
        });
        snap.prs.push(Pr {
            number,
            title: p["title"].as_str().unwrap_or("").to_string(),
            head: p["headRefOid"].as_str().unwrap_or("").to_string(),
            draft: p["isDraft"].as_bool().unwrap_or(false),
            author_lane,
            claim_issue: claim.map(|(i, _)| i),
            conflicting: match p["mergeable"].as_str() {
                Some("CONFLICTING") => Some(true),
                Some("MERGEABLE") => Some(false),
                _ => None,
            },
            tip_repair: is_tip_repair(body),
            comments,
            ..Pr::default()
        });
    }
    match crate::goal::show(dir) {
        Ok(g) if g["state"] == "active" => {
            match serde_json::from_value(g["goal"]["exclusions"].clone()) {
                Ok(keep) => snap.keep_set = keep,
                Err(e) => snap.partial.push(format!("goal exclusions: {e}")),
            }
        }
        Ok(_) => {}
        Err(e) => snap.partial.push(format!("goal exclusions: {e}")),
    }
    snap.cards = lists_whole.then(|| {
        issues
            .iter()
            .map(|th| Thread {
                comments: Vec::new(),
                ..th.clone()
            })
            .collect()
    });
    snap.threads = issues;
    snap.api_calls = t.used.get();
    snap
}

/// Collects and decides; with `wait_secs` > 0, collects again every [`poll_secs`]
/// (`shared_lanes`) seconds until a task appears or the wait is over (at most
/// [`MAX_WAIT_SECS`]).
pub fn run<T: Transport, C: Clock>(
    target: &Target<'_>,
    transport: &T,
    clock: &C,
    wait_secs: u64,
    shared_lanes: u64,
) -> Result<Value> {
    run_counting(target, transport, clock, wait_secs, shared_lanes, None)
}

/// [`run`] that also counts empty reads for the idle limit (#3005 P8). Each read is sorted
/// ([`crate::lane_idle::classify`]); the wait ends at the read that brings the count to the
/// limit instead of at the end of the wait, and the result carries `idle_read` (what the
/// reads of the call counted) for [`crate::lane_idle::apply`] to save and remove.
pub fn run_counting<T: Transport, C: Clock>(
    target: &Target<'_>,
    transport: &T,
    clock: &C,
    wait_secs: u64,
    shared_lanes: u64,
    idle: Option<crate::lane_idle::IdleBudget>,
) -> Result<Value> {
    run_with_store(
        target,
        transport,
        clock,
        wait_secs,
        shared_lanes,
        None,
        idle,
    )
}

/// [`run_counting`] that also keeps the target it offers in the local proposal folder `store`
/// (the registry folder; #3015 C2), so a second lane calling a moment later is offered another
/// one.
pub fn run_with_store<T: Transport, C: Clock>(
    target: &Target<'_>,
    transport: &T,
    clock: &C,
    wait_secs: u64,
    shared_lanes: u64,
    store: Option<&std::path::Path>,
    idle: Option<crate::lane_idle::IdleBudget>,
) -> Result<Value> {
    if wait_secs > MAX_WAIT_SECS {
        return Err(format!("--wait accepts at most {MAX_WAIT_SECS} seconds"));
    }
    if !(1..=MAX_SHARED_LANES).contains(&shared_lanes) {
        return Err(format!(
            "--shared-lanes accepts 1 to {MAX_SHARED_LANES} lanes"
        ));
    }
    let poll = poll_secs(shared_lanes);
    let deadline = clock.now() + wait_secs as i64;
    let mut rounds = 0u32;
    let mut tally = crate::lane_idle::Tally::default();
    loop {
        rounds += 1;
        let mut snap = collect(target, transport);
        snap.now
            .get_or_insert_with(|| crate::forge::policy::format_utc(clock.now()));
        let mut v = match store {
            Some(dir) => {
                crate::lane_proposal::decide_and_record(dir, target.lane, &mut snap, || clock.now())
            }
            None => decide(target.lane, &snap),
        };
        let at_limit = idle.is_some_and(|budget| {
            tally.add(crate::lane_idle::classify(&v));
            budget.reached(&tally)
        });
        let done = !v["next"].is_null() || at_limit || clock.now() + poll as i64 > deadline;
        if done {
            v["rounds"] = json!(rounds);
            v["poll_secs"] = json!(poll);
            if idle.is_some() {
                crate::lane_idle::attach(&mut v, &tally);
            }
            return Ok(v);
        }
        clock.sleep(poll);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: u64, body: &str) -> Comment {
        Comment {
            id,
            body: body.into(),
            ..Comment::default()
        }
    }

    /// #2933 S4 ④: the reserving lane never gets the second audit of its own reservation, however
    /// old (the step-4 loop is reached for it only after a verdict, so this pins the function).
    #[test]
    fn the_reserving_lane_never_asks_for_a_second_audit_of_its_own_reservation() {
        let head = "a".repeat(40);
        let mut claim = c(500, &format!("moai-audit-claim: lane=agent-3 head={head}"));
        claim.at = "2026-11-14T10:00:00Z".into();
        let pr = Pr {
            number: 5,
            head,
            comments: vec![claim],
            ..Pr::default()
        };
        let now = Some("2026-11-14T12:00:00Z");
        assert!(second_audit(&pr, "agent-3", now).is_none());
        assert!(matches!(
            second_audit(&pr, "agent-4", now),
            Some(Second::Ask(_))
        ));
    }

    /// #2933 S4: a lane's name is a whole word, bare or after `=`.
    #[test]
    fn a_comment_names_a_lane_by_whole_word_only() {
        assert!(names_lane(&c(1, "agent-3: reading"), "agent-3"));
        assert!(names_lane(&c(1, "x\nlane=agent-3 files"), "agent-3"));
        assert!(names_lane(&c(1, "by=agent-3."), "agent-3"));
        assert!(!names_lane(&c(1, "agent-33 and agent-3x"), "agent-3"));
        assert!(!names_lane(&c(1, "magent-3"), "agent-3"));
        // The session spellings `audit-claim` compares lanes by (`crate::audit_claim::same_lane`).
        assert!(names_lane(&c(1, "session=agent-3-59cb6a"), "agent-3"));
        assert!(names_lane(&c(1, "agent-3-hBp17: reading"), "agent-3"));
        assert!(names_lane(&c(1, "agent-3: reading"), "agent-3-59cb6a"));
        assert!(!names_lane(&c(1, "session=agent-33-59cb6a"), "agent-3"));
        assert!(!names_lane(&c(1, "agent-30-2293"), "agent-3"));
    }

    /// #2973 T2: a record in another form counts only when its first line says audit and names
    /// the head now by at least 7 hex digits that begin it; it is never a verdict.
    #[test]
    fn a_foreign_audit_record_must_name_the_head_now() {
        let head = "a0f30f6865e273a42e39c6a2e818d772704496be";
        let pr = |comments: Vec<Comment>| Pr {
            number: 872,
            head: head.into(),
            comments,
            ..Pr::default()
        };
        let rec = |line: &str| foreign_audit_record(&pr(vec![c(5, &format!("{line}\n\nbody"))]));
        // The reported record, a short head of exactly 7, the whole head, `head=` and uppercase.
        assert_eq!(
            rec("## 독립 감사 델타 (리드 배정 · lane-14) head a0f30f686"),
            Some(5)
        );
        assert_eq!(rec("audit delta head a0f30f6"), Some(5));
        assert_eq!(rec(&format!("Audit (lane-14) head={head}")), Some(5));
        assert_eq!(rec("**감사** HEAD `A0F30F6865`"), Some(5));
        // Edges: 6 digits, a head that is not this one, an older head, no `head`, no audit word.
        assert_eq!(rec("감사 head a0f30f"), None);
        assert_eq!(rec("감사 head b0f30f6865"), None);
        assert_eq!(
            rec("감사 head a0f30f6865e273a42e39c6a2e818d772704496bf"),
            None
        );
        assert_eq!(rec("감사 a0f30f6865"), None);
        assert_eq!(rec("리뷰 head a0f30f6865"), None);
        assert_eq!(rec("감사 head a0f30f6865zz"), None, "not hex");
        // A short head in an `AUDIT #` line is no verdict but is a record.
        assert_eq!(rec("AUDIT #5 head a0f30f6865 — verdict: PASS"), Some(5));
        assert!(verdict(&c(1, "AUDIT #5 head a0f30f6865 — verdict: PASS")).is_none());
        // A real verdict and a reservation are not "foreign"; only the newest record answers.
        let real = format!("AUDIT #5 (x) head {head} base {head} — verdict: PASS");
        assert_eq!(foreign_audit_record(&pr(vec![c(1, &real)])), None);
        assert_eq!(
            foreign_audit_record(&pr(vec![c(
                1,
                &format!("moai-audit-claim: lane=a head={head}\n감사 head a0f30f6865")
            )])),
            None
        );
        assert_eq!(
            foreign_audit_record(&pr(vec![
                c(1, "감사 head a0f30f6865"),
                c(2, "감사 head a0f30f6865e"),
                c(3, "아무 말")
            ])),
            Some(2)
        );
        assert_eq!(foreign_audit_record(&pr(vec![])), None);
    }

    /// GitHub as GraphQL and REST answer it: `prs` open pull requests, each naming claim
    /// `n` on Issue `1000 + n`; Issue 3000 found by the lane's search, with a merged and an
    /// unmerged pull request referring to it; ten open Issues. With `claims_in_issue` false
    /// the claim comments are older than the comments an Issue read returns, so each is read
    /// by itself. Counts requests.
    struct Hub {
        prs: u64,
        claims_in_issue: bool,
        /// The `author_association` the REST read of a claim comment answers (Issue #3052).
        rest_association: &'static str,
        sent: Cell<u32>,
    }

    impl Transport for Hub {
        fn send(&self, req: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
            self.sent.set(self.sent.get() + 1);
            let ok = |b: Value| Ok(crate::forge::transport::HttpResponse::new(200).with_body(b));
            if req.url == GRAPHQL_URL {
                assert_eq!(req.method, "POST");
                let q = req.body.as_ref().unwrap()["query"]
                    .as_str()
                    .unwrap()
                    .to_string();
                if q.contains("pullRequests") {
                    let prs: Vec<Value> = (1..=self.prs)
                        .map(|n| {
                            let tip = if n == 1 { "\nmoai-tip-repair: tip red" } else { "" };
                            json!({"number": n, "title": format!("pr {n}"),
                                "body": format!("Moai-Claim: {}#{n}{tip}", 1000 + n),
                                "headRefOid": "a".repeat(40), "isDraft": false,
                                "mergeable": if n == 2 { "CONFLICTING" } else { "MERGEABLE" },
                                "baseRefName": "main",
                                "authorAssociation": if n == 2 { "CONTRIBUTOR" } else { "MEMBER" },
                                "comments": {"totalCount": 1, "nodes": [
                                    {"databaseId": 5000 + n, "authorAssociation": "MEMBER", "body": "note", "createdAt": "2026-11-14T00:00:00Z"}]}})
                        })
                        .collect();
                    return ok(json!({"data": {
                        "repository": {"pullRequests": {"totalCount": self.prs, "nodes": prs},
                            "issues": {"nodes": (0..10).map(|k| json!({"number": 2000 + k})).collect::<Vec<_>>()}},
                        "claims": {"nodes": [{"number": 3000}, {"number": 1}]},
                        "blocked": {"nodes": []}}}));
                }
                let mut repo = serde_json::Map::new();
                for part in q.split(":issue(number:").skip(1) {
                    let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
                    let n: u64 = digits.parse().unwrap();
                    assert!(q.contains(&format!("i{n}:issue(number:{n})")));
                    let comments = if n == 3000 {
                        vec![
                            json!({"databaseId": 77, "authorAssociation": "MEMBER", "body": "moai-claim: session=agent-10 epoch=1"}),
                        ]
                    } else if (1001..2000).contains(&n) && self.claims_in_issue {
                        vec![
                            json!({"databaseId": n - 1000, "authorAssociation": "MEMBER", "body": "moai-claim: session=agent-x epoch=1"}),
                        ]
                    } else {
                        vec![]
                    };
                    let timeline = if n == 3000 {
                        json!([
                            {"source": {"number": 90, "merged": true, "mergedAt": "2026-11-14T03:00:00Z",
                                "body": "x\nMoai-Claim: 3000#77"}},
                            {"source": {"number": 91, "merged": false, "body": "Moai-Claim: 3000#77"}},
                            {}
                        ])
                    } else {
                        json!([])
                    };
                    repo.insert(
                        format!("i{n}"),
                        json!({"number": n, "title": format!("issue {n}"),
                        "labels": {"nodes": [{"name": "P3"}]},
                        "comments": {"totalCount": comments.len(), "nodes": comments},
                        "timelineItems": {"nodes": timeline}}),
                    );
                }
                return ok(json!({"data": {"repository": repo}}));
            }
            assert_eq!(req.method, "GET");
            if req.url.contains("/branches/") {
                ok(json!({"commit": {"sha": "b".repeat(40)}}))
            } else if req.url.contains("/issues/comments/") {
                ok(json!({"author_association": self.rest_association,
                          "body": "moai-claim: session=agent-x epoch=1"}))
            } else {
                ok(json!({"check_runs": []}))
            }
        }
    }

    fn target(dir: &Path) -> Target<'_> {
        Target {
            owner: "o",
            repo: "r",
            lane: "agent-10",
            tip_branch: None,
            dir,
        }
    }

    /// #2873 N1: forty open pull requests with their comments, their authors, the lane's thread
    /// and the open Issues come from a fixed handful of requests — nothing left unread.
    #[test]
    fn forty_pull_requests_are_read_in_a_few_requests() {
        let dir = tempfile::TempDir::new().unwrap();
        for prs in [1u64, 40] {
            let t = Hub {
                prs,
                claims_in_issue: true,
                rest_association: "MEMBER",
                sent: Cell::new(0),
            };
            let snap = collect(&target(dir.path()), &t);
            // lists + tip branch + tip check runs + Issue reads (ISSUES_PER_QUERY each).
            // Ten open Issues exist.
            let free = FREE_ISSUE_SCAN.min(10);
            let issue_reads = (prs as usize + 1 + free).div_ceil(ISSUES_PER_QUERY);
            assert_eq!(snap.api_calls, 3 + issue_reads as u32, "{:?}", snap.partial);
            assert_eq!(t.sent.get(), snap.api_calls);
            assert!(
                !snap
                    .partial
                    .iter()
                    .any(|p| p.contains("budget") || p.contains("not read")),
                "{:?}",
                snap.partial
            );
            assert_eq!(snap.prs.len() as u64, prs);
            assert!(snap
                .prs
                .iter()
                .all(|p| p.author_lane.as_deref() == Some("agent-x") && p.comments.len() == 1));
            assert_eq!(snap.open_issues.len(), free);
            assert_eq!(snap.open_issues[0].labels, vec!["P3".to_string()]);
            // The search hit that is an open pull request is not read again as a thread.
            assert_eq!(
                snap.threads.iter().map(|t| t.number).collect::<Vec<_>>(),
                vec![3000]
            );
            // N8: only the merged pull request, with the claim its body names.
            assert_eq!(
                snap.threads[0].merged,
                vec![MergedPr {
                    number: 90,
                    claim: Some(77),
                    merged_at: "2026-11-14T03:00:00Z".into()
                }]
            );
            // N2: the tip-repair line and the conflict come from the same read.
            assert!(snap.prs[0].tip_repair);
            if prs > 1 {
                assert_eq!(snap.prs[1].conflicting, Some(true));
                assert!(!snap.prs[1].tip_repair);
            }
            assert_eq!(snap.prs[0].conflicting, Some(false));
            // #2664 E1: the base, the author association and the tip branch come from the
            // same read.
            assert_eq!(snap.tip_branch.as_deref(), Some("main"));
            assert_eq!(snap.prs[0].base, "main");
            assert_eq!(snap.prs[0].author_association, "MEMBER");
            if prs > 1 {
                assert_eq!(snap.prs[1].author_association, "CONTRIBUTOR");
            }
        }
        assert!(LISTS_QUERY.contains(" authorAssociation "));
        assert_eq!(ISSUES_PER_QUERY, 25);
    }

    /// Issue #3052: every query that reads comments asks for the author's association, because
    /// a node without it is read as "not a member".
    #[test]
    fn every_comment_query_asks_for_the_authors_association() {
        const NODES: &str = "nodes{databaseId authorAssociation body createdAt}";
        for (name, query) in [
            ("LISTS_QUERY", LISTS_QUERY.to_string()),
            ("FLEET_FIRST_QUERY", FLEET_FIRST_QUERY.to_string()),
            ("FLEET_PAGE_QUERY", FLEET_PAGE_QUERY.to_string()),
            ("issue_fields", issue_fields(7)),
        ] {
            assert!(query.contains(NODES), "{name} does not ask for it");
            assert!(
                !query.contains("nodes{databaseId body"),
                "{name} has a comment selection without it"
            );
        }
    }

    /// #3015 C7c: a release or handoff line closes an earlier `moai-claim:` comment of the
    /// thread and nothing else, the rule `claim-verify` follows.
    #[test]
    fn a_release_or_handoff_closes_only_an_earlier_claim_comment() {
        let claim = |id| {
            c(
                id,
                "moai-claim: session=agent-1 epoch=1 lease_until=2026-11-15T10:00:00Z",
            )
        };
        // A release that names a claim and comes after it closes it.
        let released = [
            claim(10),
            c(11, "moai-claim-release: comment=10 by=agent-1"),
        ];
        assert_eq!(live_claim(&released, "agent-1"), None);
        let handed = [
            claim(10),
            c(11, "moai-claim-handoff: comment=10 to=agent-2 by=leader"),
        ];
        assert_eq!(live_claim(&handed, "agent-1"), None);
        // The line stands among other lines of the same comment.
        let among = [claim(10), c(11, "thanks\nmoai-claim-release: comment=10")];
        assert_eq!(live_claim(&among, "agent-1"), None);
        // A line that names a comment which is not a claim closes nothing.
        let not_a_claim = [
            claim(10),
            c(12, "just text"),
            c(13, "moai-claim-release: comment=12"),
        ];
        assert_eq!(live_claim(&not_a_claim, "agent-1"), Some(10));
        // A line that names an id no comment of the thread has closes nothing.
        let unknown = [claim(10), c(11, "moai-claim-release: comment=999")];
        assert_eq!(live_claim(&unknown, "agent-1"), Some(10));
        // A line posted before the claim it names cannot close it (the claim is not earlier).
        let before = [c(9, "moai-claim-release: comment=10"), claim(10)];
        assert_eq!(live_claim(&before, "agent-1"), Some(10));
        // A line that names itself closes nothing.
        let itself = [claim(10), c(11, "moai-claim-release: comment=11")];
        assert_eq!(live_claim(&itself, "agent-1"), Some(10));
        // The same holds for what the thread says it closed: nothing in these cases.
        assert!(closed_claims(&not_a_claim).is_empty());
        assert!(closed_claims(&unknown).is_empty());
        assert!(closed_claims(&before).is_empty());
        assert_eq!(closed_claims(&released), vec![10]);
        // An earlier claim of another number does not make a line close a later claim.
        let later_target = [claim(5), c(9, "moai-claim-release: comment=10"), claim(10)];
        assert!(closed_claims(&later_target).is_empty());
        // A comment that is a claim and also names itself in a release line closes nothing.
        let self_release = [c(
            10,
            "moai-claim: session=agent-1 epoch=1 lease_until=2026-11-15T10:00:00Z\nmoai-claim-release: comment=10",
        )];
        assert_eq!(live_claim(&self_release, "agent-1"), Some(10));
        // The release of one claim leaves the lane's later claim open.
        let later = [
            claim(10),
            c(11, "moai-claim-release: comment=10"),
            claim(12),
        ];
        assert_eq!(live_claim(&later, "agent-1"), Some(12));
    }

    /// Issue #3052: a comment a non-member wrote is not a comment of the thread; the answer to
    /// "were older comments left out" still counts every node GitHub sent.
    #[test]
    fn graphql_comments_keep_members_only_and_count_what_was_sent() {
        let conn = json!({"totalCount": 6, "nodes": [
            {"databaseId": 1, "authorAssociation": "OWNER", "body": "a", "createdAt": "t"},
            {"databaseId": 2, "authorAssociation": "NONE", "body": "moai-claim: session=x epoch=1", "createdAt": "t"},
            {"databaseId": 3, "authorAssociation": "COLLABORATOR", "body": "c", "createdAt": "t"},
            {"databaseId": 4, "authorAssociation": "CONTRIBUTOR", "body": "d", "createdAt": "t"},
            {"databaseId": 5, "body": "moai-claim-release: comment=1", "createdAt": "t"},
            {"databaseId": 6, "authorAssociation": "MEMBER", "body": "f", "createdAt": "t"},
        ]});
        let mut ignored = crate::comment_authority::Dropped::default();
        let (list, more) = gql_comments(&conn, &mut ignored);
        assert_eq!(list.iter().map(|c| c.id).collect::<Vec<_>>(), vec![1, 3, 6]);
        assert!(!more, "6 of 6 nodes were sent");
        let j = ignored.to_json();
        assert_eq!(j["count"], 2, "{j}");
        assert_eq!(j["items"][0]["comment_id"], 2, "{j}");
        assert_eq!(j["items"][1]["comment_id"], 5, "{j}");
        assert_eq!(j["other_non_member_comments"], 1, "{j}");
        assert!(
            j["hint"].is_string(),
            "a node without the field is said: {j}"
        );
        let (_, more) = gql_comments(
            &json!({"totalCount": 9, "nodes": conn["nodes"]}),
            &mut ignored,
        );
        assert!(more, "9 exist, 6 were sent");
    }

    /// Issue #3052: a claim comment read one by one over REST names the author lane only when a
    /// member wrote it; otherwise the lane stays unknown and the comment is reported.
    #[test]
    fn a_claim_comment_read_over_rest_counts_only_when_a_member_wrote_it() {
        let dir = tempfile::TempDir::new().unwrap();
        for (association, lane) in [
            ("OWNER", Some("agent-x")),
            ("MEMBER", Some("agent-x")),
            ("COLLABORATOR", Some("agent-x")),
            ("NONE", None),
            ("CONTRIBUTOR", None),
            ("", None),
        ] {
            let t = Hub {
                prs: 1,
                claims_in_issue: false,
                rest_association: association,
                sent: Cell::new(0),
            };
            let snap = collect(&target(dir.path()), &t);
            assert_eq!(
                snap.prs[0].author_lane.as_deref(),
                lane,
                "association {association:?}: {:?}",
                snap.partial
            );
            assert_eq!(
                snap.ignored.is_empty(),
                lane.is_some(),
                "association {association:?}"
            );
        }
    }

    /// D4: one collection still sends at most API_BUDGET requests — claims older than the
    /// comments read are read one by one until the budget is spent — and names what it left
    /// unread instead of guessing.
    #[test]
    fn a_collection_stops_at_its_request_budget() {
        let t = Hub {
            prs: 40,
            claims_in_issue: false,
            rest_association: "MEMBER",
            sent: Cell::new(0),
        };
        let dir = tempfile::TempDir::new().unwrap();
        let snap = collect(&target(dir.path()), &t);
        assert_eq!(t.sent.get(), API_BUDGET, "{snap:?}");
        assert_eq!(snap.api_calls, API_BUDGET);
        assert!(
            snap.partial
                .iter()
                .any(|p| p.contains("request budget (30) spent")),
            "{:?}",
            snap.partial
        );
        // The tip and the pull request list came first.
        assert!(snap.tip.is_some());
        assert_eq!(snap.prs.len(), 40);
        assert_eq!(API_BUDGET, 30, "the leader's number (#2831 D4)");
    }

    /// `prs` open pull requests of other lanes (no claim in their bodies), head `{n:040x}`; the
    /// numbers in `passed` carry a PASS on that head, 2 a PASS on an older head and 3 is a
    /// draft with a PASS on its head. Every check run read is green (run 77). Records the
    /// commits whose check runs were asked for.
    struct PassedHeads {
        prs: u64,
        passed: Vec<u64>,
        read: std::cell::RefCell<Vec<String>>,
    }

    fn head_of(n: u64) -> String {
        format!("{n:040x}")
    }

    impl Transport for PassedHeads {
        fn send(&self, req: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
            let ok = |b: Value| Ok(crate::forge::transport::HttpResponse::new(200).with_body(b));
            if req.url == GRAPHQL_URL {
                let pass = |head: &str| json!({"databaseId": 1, "authorAssociation": "MEMBER", "body": format!("AUDIT #1 (x) head {head} — verdict: PASS")});
                let prs: Vec<Value> = (1..=self.prs)
                    .map(|n| {
                        let comments = if n == 2 {
                            vec![pass(&"e".repeat(40))]
                        } else if n == 3 || self.passed.contains(&n) {
                            vec![pass(&head_of(n))]
                        } else {
                            vec![]
                        };
                        json!({"number": n, "title": "t", "body": "", "headRefOid": head_of(n),
                            "isDraft": n == 3, "mergeable": "MERGEABLE", "baseRefName": "main",
                            "authorAssociation": "MEMBER",
                            "comments": {"totalCount": comments.len(), "nodes": comments}})
                    })
                    .collect();
                return ok(json!({"data": {
                    "repository": {"pullRequests": {"totalCount": self.prs, "nodes": prs},
                        "issues": {"totalCount": 0, "nodes": []}},
                    "claims": {"nodes": []}, "blocked": {"nodes": []}}}));
            }
            if req.url.contains("/branches/") {
                return ok(json!({"commit": {"sha": "b".repeat(40)}}));
            }
            let sha = req.url.split("/commits/").nth(1).unwrap_or("");
            let sha = sha.split('/').next().unwrap_or("").to_string();
            if sha != "b".repeat(40) {
                self.read.borrow_mut().push(sha);
            }
            ok(
                json!({"check_runs": [{"name": "ci", "status": "completed", "conclusion": "success",
                "details_url": "https://github.com/o/r/actions/runs/77/job/1"}]}),
            )
        }
    }

    /// #2933 S3 ⑥ (leader decision C default): another lane's check runs are read only for a
    /// pull request with a PASS on its head now — not one with a PASS on an older head, not a
    /// draft, not one without a verdict — and only within the request budget: after the list,
    /// the tip branch and the tip's check runs, 27 reads fit; the 28th is named in `partial`.
    #[test]
    fn other_lanes_ci_is_read_only_for_a_pass_on_the_head_within_the_budget() {
        let dir = tempfile::TempDir::new().unwrap();
        // No verdict (1), the older-head PASS (2), the draft (3), 27 passed (4–30), no verdict
        // (31).
        let passed: Vec<u64> = (4..4 + 27).collect();
        let t = PassedHeads {
            prs: 31,
            passed: passed.clone(),
            read: Default::default(),
        };
        let snap = collect(&target(dir.path()), &t);
        assert_eq!(
            *t.read.borrow(),
            passed.iter().map(|n| head_of(*n)).collect::<Vec<_>>()
        );
        assert_eq!(snap.api_calls, API_BUDGET);
        assert!(
            !snap.partial.iter().any(|p| p.contains("budget")),
            "{:?}",
            snap.partial
        );
        assert_eq!(snap.prs[3].ci.as_deref(), Some("green"));
        assert_eq!(snap.prs[3].ci_run, Some(77));
        assert_eq!(snap.prs[0].ci, None);
        // One more passed pull request than the budget holds: named, not guessed.
        let passed: Vec<u64> = (4..4 + 28).collect();
        let t = PassedHeads {
            prs: 31,
            passed: passed.clone(),
            read: Default::default(),
        };
        let snap = collect(&target(dir.path()), &t);
        assert_eq!(t.read.borrow().len(), 27);
        assert_eq!(
            snap.partial
                .iter()
                .filter(|p| p.contains("request budget (30) spent"))
                .cloned()
                .collect::<Vec<_>>(),
            vec!["CI of PR #31: request budget (30) spent".to_string()]
        );
        assert_eq!(snap.prs[30].ci, None);
    }

    /// No open pull request; `held` of the `issues` oldest open Issues carry `HOLD`, the rest
    /// none, and the next `claimed` carry another lane's claim; `total` open Issues exist.
    /// Records the Issues each detail read asks for.
    struct HeldOldest {
        issues: u64,
        held: u64,
        claimed: u64,
        total: u64,
        sent: Cell<u32>,
        read: std::cell::RefCell<Vec<u64>>,
    }

    impl Transport for HeldOldest {
        fn send(&self, req: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
            self.sent.set(self.sent.get() + 1);
            let ok = |b: Value| Ok(crate::forge::transport::HttpResponse::new(200).with_body(b));
            assert_eq!(
                req.url, GRAPHQL_URL,
                "no REST request without a pull request"
            );
            let q = req.body.as_ref().unwrap()["query"].as_str().unwrap();
            let labels = |n: u64| {
                if n - 2000 <= self.held {
                    json!({"nodes": [{"name": "HOLD"}]})
                } else {
                    json!({"nodes": []})
                }
            };
            if q.contains("pullRequests") {
                let nodes: Vec<Value> = (2001..=2000 + self.issues)
                    .map(|n| {
                        json!({"number": n, "title": format!("issue {n}"), "body": "",
                        "labels": labels(n)})
                    })
                    .collect();
                return ok(json!({"data": {
                    "repository": {"pullRequests": {"totalCount": 0, "nodes": []},
                        "issues": {"totalCount": self.total, "nodes": nodes}},
                    "claims": {"nodes": []}, "blocked": {"nodes": []}}}));
            }
            let mut repo = serde_json::Map::new();
            for part in q.split(":issue(number:").skip(1) {
                let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
                let n: u64 = digits.parse().unwrap();
                self.read.borrow_mut().push(n);
                let comments: Vec<Value> = if n - 2000 > self.held
                    && n - 2000 <= self.held + self.claimed
                {
                    vec![
                        json!({"databaseId": n, "authorAssociation": "MEMBER", "body": "moai-claim: session=agent-x epoch=1"}),
                    ]
                } else {
                    vec![]
                };
                repo.insert(
                    format!("i{n}"),
                    json!({"number": n, "title": format!("issue {n}"), "labels": labels(n),
                        "comments": {"totalCount": comments.len(), "nodes": comments},
                        "timelineItems": {"nodes": []}}),
                );
            }
            ok(json!({"data": {"repository": repo}}))
        }
    }

    /// #2901 AC3/AC4: the five oldest open Issues all on hold do not hide the sixth — the
    /// comments read are the oldest *startable* ones, the held ones are named under `skipped`,
    /// and the request count stays the same (one list request, one Issue read), held or not.
    #[test]
    fn held_oldest_issues_do_not_hide_a_free_one() {
        let dir = tempfile::TempDir::new().unwrap();
        for held in [5u64, 0] {
            let t = HeldOldest {
                issues: 6,
                held,
                claimed: 0,
                total: 6,
                sent: Cell::new(0),
                read: Default::default(),
            };
            let snap = collect(&target(dir.path()), &t);
            assert_eq!(snap.api_calls, 2, "held {held}: {:?}", snap.partial);
            assert_eq!(t.sent.get(), 2);
            let want: Vec<u64> = (2001 + held..=2006).take(FREE_ISSUE_SCAN).collect();
            assert_eq!(*t.read.borrow(), want, "held {held}");
            let v = decide("agent-10", &snap);
            assert_eq!(v["next"]["kind"], json!("pick_issue"), "{v}");
            assert_eq!(v["next"]["target"]["number"], json!(2001 + held));
            let skipped: Vec<u64> = v["skipped"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s["issue"].as_u64().unwrap())
                .collect();
            assert_eq!(skipped, (2001..2001 + held).collect::<Vec<_>>(), "{v}");
            assert_eq!(
                v["end_condition"],
                json!({"open_prs": 0, "startable": 6 - held, "met": false})
            );
        }
        // Every open Issue on hold: the loop's end condition is met — unless more open Issues
        // exist than the list read, which leaves it open.
        for (total, met) in [(6u64, json!(true)), (7, Value::Null)] {
            let t = HeldOldest {
                issues: 6,
                held: 6,
                claimed: 0,
                total,
                sent: Cell::new(0),
                read: Default::default(),
            };
            let snap = collect(&target(dir.path()), &t);
            assert_eq!(
                snap.api_calls, 1,
                "nothing startable, nothing read in detail"
            );
            let v = decide("agent-10", &snap);
            assert_eq!(v["next"], Value::Null, "{v}");
            assert_eq!(v["end_condition"]["met"], met, "{v}");
        }
    }

    /// #2933 P-3: the five oldest startable Issues claimed by other lanes do not hide a sixth
    /// nobody claims — with no pull request work the result is that Issue.
    #[test]
    fn startable_issues_past_claimed_oldest_are_picked() {
        let dir = tempfile::TempDir::new().unwrap();
        let t = HeldOldest {
            issues: 6,
            held: 0,
            claimed: 5,
            total: 6,
            sent: Cell::new(0),
            read: Default::default(),
        };
        let snap = collect(&target(dir.path()), &t);
        assert_eq!(*t.read.borrow(), (2001..=2006).collect::<Vec<_>>());
        let v = decide("agent-10", &snap);
        assert_eq!(v["next"]["kind"], json!("pick_issue"), "{v}");
        assert_eq!(v["next"]["target"]["number"], json!(2006));
    }

    /// #2933 D: the oldest 25 startable Issues are read in detail in one request; a 26th is
    /// not, and `partial` says so in fixed words.
    #[test]
    fn free_issue_scan_reads_25_and_names_the_rest() {
        let dir = tempfile::TempDir::new().unwrap();
        let note = "only the oldest 25 startable open Issues read in detail";
        for (issues, named) in [(25u64, false), (26, true)] {
            let t = HeldOldest {
                issues,
                held: 0,
                claimed: 0,
                total: issues,
                sent: Cell::new(0),
                read: Default::default(),
            };
            let snap = collect(&target(dir.path()), &t);
            assert_eq!(snap.api_calls, 2, "{issues}: {:?}", snap.partial);
            assert_eq!(*t.read.borrow(), (2001..=2025).collect::<Vec<_>>());
            assert_eq!(
                snap.partial.iter().any(|p| p == note),
                named,
                "{issues}: {:?}",
                snap.partial
            );
        }
        assert_eq!(FREE_ISSUE_SCAN, ISSUES_PER_QUERY, "one detail request");
    }

    /// Answers every GET with an empty list: never a task.
    struct Quiet;
    impl Transport for Quiet {
        fn send(&self, _: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
            Ok(crate::forge::transport::HttpResponse::new(200).with_body(json!([])))
        }
    }

    struct FakeClock {
        now: Cell<i64>,
        slept: Cell<u64>,
    }
    impl Clock for FakeClock {
        fn now(&self) -> i64 {
            self.now.get()
        }
        fn sleep(&self, secs: u64) {
            self.slept.set(self.slept.get() + secs);
            self.now.set(self.now.get() + secs as i64);
        }
    }

    /// `--wait`: with nothing to do it reads again every POLL_SECS until the wait is over, and
    /// a wait above MAX_WAIT_SECS is refused.
    #[test]
    fn wait_reads_again_until_the_wait_is_over() {
        let dir = tempfile::TempDir::new().unwrap();
        let target = Target {
            owner: "o",
            repo: "r",
            lane: "agent-10",
            tip_branch: Some("main"),
            dir: dir.path(),
        };
        let clock = FakeClock {
            now: Cell::new(0),
            slept: Cell::new(0),
        };
        let v = run(&target, &Quiet, &clock, 900, SHARED_LANES).unwrap();
        assert_eq!(v["next"], Value::Null);
        assert_eq!(v["rounds"], json!(3));
        assert_eq!(v["poll_secs"], json!(432));
        assert_eq!(clock.slept.get(), 2 * POLL_SECS);
        let once = run(&target, &Quiet, &clock, 0, SHARED_LANES).unwrap();
        assert_eq!(once["rounds"], json!(1));
        assert!(run(&target, &Quiet, &clock, MAX_WAIT_SECS + 1, SHARED_LANES).is_err());
        assert_eq!((POLL_SECS, MAX_WAIT_SECS), (432, 3600));
        // #2873 N9: twenty lanes on the token poll half as often.
        clock.slept.set(0);
        let v = run(&target, &Quiet, &clock, 900, 20).unwrap();
        assert_eq!(
            (v["rounds"].clone(), v["poll_secs"].clone()),
            (json!(2), json!(864))
        );
        assert_eq!(clock.slept.get(), 864);
    }

    /// #3005 P8 N1: with an idle budget a `--wait` ends at the read that brings the count to the
    /// limit, not at the end of the wait; reads already saved count, and a budget that cannot
    /// be reached (`max` 0, or reads that are not full answers) waits the whole time.
    #[test]
    fn a_wait_ends_at_the_read_that_reaches_the_idle_limit() {
        use crate::lane_idle::{classify, IdleBudget, Read};
        let dir = tempfile::TempDir::new().unwrap();
        let target = Target {
            owner: "o",
            repo: "r",
            lane: "agent-10",
            tip_branch: None,
            dir: dir.path(),
        };
        let fresh = || FakeClock {
            now: Cell::new(0),
            slept: Cell::new(0),
        };
        // A full read with nothing to do: an empty card list from GitHub, and a git folder so
        // the goal file is readable too (`partial` stays empty).
        let mut init = std::process::Command::new(crate::program::resolve("git"));
        init.args(["init", "-q"]).current_dir(dir.path());
        crate::identity::scrub_git_env(&mut init);
        assert!(init.status().unwrap().success());
        let none = HeldOldest {
            issues: 0,
            held: 0,
            claimed: 0,
            total: 0,
            sent: Cell::new(0),
            read: Default::default(),
        };
        let go = |clock: &FakeClock, budget: Option<IdleBudget>| {
            run_counting(&target, &none, clock, 3600, SHARED_LANES, budget).unwrap()
        };
        let clock = fresh();
        let plain = go(&clock, None);
        assert_eq!(
            classify(&plain),
            Read::Empty,
            "the read is a full empty one: {plain}"
        );
        assert!(plain.get("idle_read").is_none(), "no budget, no tally");
        assert_eq!(plain["rounds"], json!(9), "the whole wait without a budget");
        let clock = fresh();
        let v = go(&clock, Some(IdleBudget { max: 3, already: 0 }));
        assert_eq!(v["rounds"], json!(3), "{v}");
        assert_eq!(v["idle_read"], json!({"empty": 3, "reset": false}));
        assert_eq!(
            clock.slept.get(),
            2 * POLL_SECS,
            "slept between reads 1-2-3 only"
        );
        let clock = fresh();
        let v = go(&clock, Some(IdleBudget { max: 3, already: 2 }));
        assert_eq!(
            v["rounds"],
            json!(1),
            "two already saved: the first read is the third"
        );
        let clock = fresh();
        let v = go(
            &clock,
            Some(IdleBudget {
                max: 1000,
                already: 0,
            }),
        );
        assert_eq!(
            v["rounds"],
            json!(9),
            "a limit not reached waits the whole time"
        );
        // Reads GitHub answered in part are not empty: even `max` 1 waits the whole time and
        // the tally counts nothing.
        let clock = fresh();
        let v = run_counting(
            &target,
            &Quiet,
            &clock,
            3600,
            SHARED_LANES,
            Some(IdleBudget { max: 1, already: 0 }),
        )
        .unwrap();
        assert_eq!(classify(&v), Read::Unreadable, "{v}");
        assert_eq!(v["rounds"], json!(9), "{v}");
        assert_eq!(v["idle_read"], json!({"empty": 0, "reset": false}), "{v}");
    }

    /// #3015 C2 with #3005 P8: a run that keeps its offer in the proposal folder and counts
    /// empty reads does both — the answer carries `proposal` and `idle_read`; without a
    /// registry the offer is not kept (`unavailable`) and the count still runs.
    #[test]
    fn a_run_can_keep_its_offer_and_count_its_reads() {
        use crate::lane_idle::IdleBudget;
        let dir = tempfile::TempDir::new().unwrap();
        let mut init = std::process::Command::new(crate::program::resolve("git"));
        init.args(["init", "-q"]).current_dir(dir.path());
        crate::identity::scrub_git_env(&mut init);
        assert!(init.status().unwrap().success());
        let target = Target {
            owner: "o",
            repo: "r",
            lane: "agent-10",
            tip_branch: None,
            dir: dir.path(),
        };
        let clock = FakeClock {
            now: Cell::new(0),
            slept: Cell::new(0),
        };
        let budget = Some(IdleBudget { max: 5, already: 0 });
        let go = |store: Option<&std::path::Path>| {
            run_with_store(&target, &Quiet, &clock, 0, SHARED_LANES, store, budget).unwrap()
        };
        let none = go(None);
        assert!(
            none.get("proposal").is_none(),
            "no store, no proposal: {none}"
        );
        assert_eq!(none["idle_read"]["reset"], json!(false), "{none}");
        crate::lane_registry::register(dir.path(), "agent-10", None, 3600, None, 0).unwrap();
        let registry = crate::lane_registry::registry_dir(dir.path()).unwrap();
        let kept = go(Some(&registry));
        assert_eq!(kept["proposal"]["status"], json!("none"), "{kept}");
        assert!(kept.get("idle_read").is_some(), "{kept}");
        let missing = dir.path().join("no-such-registry");
        let lost = go(Some(&missing));
        assert_eq!(lost["proposal"]["status"], json!("unavailable"), "{lost}");
        assert!(lost.get("idle_read").is_some(), "{lost}");
    }

    /// #3015 C3 (N-M7): the offer's lease runs from the clock of the run, not from 0: with a
    /// clock that is not zero, an Issue offered to a registered lane ends 600 seconds later.
    #[test]
    fn the_offer_lease_runs_from_the_clock_of_the_run() {
        let dir = tempfile::TempDir::new().unwrap();
        let mut init = std::process::Command::new(crate::program::resolve("git"));
        init.args(["init", "-q"]).current_dir(dir.path());
        crate::identity::scrub_git_env(&mut init);
        assert!(init.status().unwrap().success());
        let target = Target {
            owner: "o",
            repo: "r",
            lane: "agent-10",
            tip_branch: None,
            dir: dir.path(),
        };
        const START: i64 = 1_800_000_000;
        let clock = FakeClock {
            now: Cell::new(START),
            slept: Cell::new(0),
        };
        crate::lane_registry::register(dir.path(), "agent-10", None, 3600, None, START).unwrap();
        let registry = crate::lane_registry::registry_dir(dir.path()).unwrap();
        let one_issue = HeldOldest {
            issues: 1,
            held: 0,
            claimed: 0,
            total: 1,
            sent: Cell::new(0),
            read: Default::default(),
        };
        let v = run_with_store(
            &target,
            &one_issue,
            &clock,
            0,
            SHARED_LANES,
            Some(&registry),
            None,
        )
        .unwrap();
        assert_eq!(v["next"]["kind"], json!("pick_issue"), "{v}");
        assert_eq!(v["proposal"]["status"], json!("recorded"), "{v}");
        assert_eq!(
            v["proposal"]["lease_until"],
            json!(START + crate::lane_proposal::PROPOSAL_LEASE_SECS),
            "{v}"
        );
    }

    /// #2873 N9: `--shared-lanes` accepts 1 to 50 — 0 and 51 are refused.
    #[test]
    fn shared_lanes_are_bounded() {
        let dir = tempfile::TempDir::new().unwrap();
        let clock = FakeClock {
            now: Cell::new(0),
            slept: Cell::new(0),
        };
        let t = Target {
            tip_branch: Some("main"),
            ..target(dir.path())
        };
        for (lanes, ok) in [(0, false), (1, true), (50, true), (51, false)] {
            assert_eq!(run(&t, &Quiet, &clock, 0, lanes).is_ok(), ok, "{lanes}");
        }
        assert_eq!(MAX_SHARED_LANES, 50);
        assert_eq!((poll_secs(1), poll_secs(50)), (44, 2160));
    }

    /// #2933 S1: the time a decision was made comes from the snapshot, or — when reading
    /// GitHub — from the clock.
    #[test]
    fn now_comes_from_the_snapshot_or_the_clock() {
        let snap = Snapshot {
            now: Some("2026-11-14T12:00:00Z".into()),
            ..Snapshot::default()
        };
        assert_eq!(
            decide("agent-10", &snap)["now"],
            json!("2026-11-14T12:00:00Z")
        );
        assert!(decide("agent-10", &Snapshot::default())
            .get("now")
            .is_none());
        let dir = tempfile::TempDir::new().unwrap();
        let clock = FakeClock {
            now: Cell::new(crate::forge::policy::parse_utc("2026-11-14T12:34:56Z").unwrap()),
            slept: Cell::new(0),
        };
        let t = Target {
            tip_branch: Some("main"),
            ..target(dir.path())
        };
        let v = run(&t, &Quiet, &clock, 0, SHARED_LANES).unwrap();
        assert_eq!(v["now"], json!("2026-11-14T12:34:56Z"), "{v}");
    }

    /// #2933 S1: with nothing to do the terminal line counts what was waited on, skipped and
    /// passed over — fixed words and numbers only.
    #[test]
    fn the_summary_counts_what_was_passed_over() {
        let v = json!({"next": null, "waiting": [],
            "skipped": [{"issue": 7, "reason": "held"}],
            "pr_skipped": [{"pr": 5, "reason": "draft"}, {"pr": 6, "reason": "draft"}]});
        assert_eq!(
            summary_line(&v),
            "lane-next: nothing to do now (0 waiting, 1 skipped, 2 PRs passed)"
        );
    }

    /// #2856 audit B1: ten lanes polling with one token stay within half of GitHub's 5,000
    /// requests per hour (literals, so a changed number fails here).
    #[test]
    fn polling_stays_within_the_shared_hourly_budget() {
        assert_eq!((API_BUDGET, SHARED_LANES, HOURLY_SHARE), (30, 10, 2_500));
        for lanes in 1..=MAX_SHARED_LANES {
            let poll = poll_secs(lanes);
            let per_hour = lanes * API_BUDGET as u64 * 3600 / poll;
            assert!(
                per_hour <= HOURLY_SHARE,
                "{lanes} lanes: {per_hour} per hour"
            );
            // One second less would go over (or reach the share exactly).
            assert!(
                lanes * API_BUDGET as u64 * 3600 / (poll - 1) >= HOURLY_SHARE,
                "{lanes}"
            );
            assert!(poll <= MAX_WAIT_SECS);
        }
    }

    /// The tip branch, and a failed check run on the tip commit; nothing else.
    struct RedTip;
    impl Transport for RedTip {
        fn send(&self, req: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
            let body = if req.url.contains("/branches/") {
                json!({"commit": {"sha": "c".repeat(40)}})
            } else if req.url.contains("/check-runs") {
                json!({"check_runs": [{"name": "ci / macos-arm64", "status": "completed",
                    "conclusion": "failure",
                    "details_url": "https://github.com/o/r/actions/runs/9/job/1"}]})
            } else {
                json!([])
            };
            Ok(crate::forge::transport::HttpResponse::new(200).with_body(body))
        }
    }

    /// The local clone lacks the newest tip (no fetch: reads only): the tip commit's own check
    /// runs still decide, `partial` says the walk was skipped, and a red tip is P0.
    #[test]
    fn a_tip_the_clone_lacks_is_judged_from_its_own_check_runs() {
        let dir = tempfile::TempDir::new().unwrap();
        let target = Target {
            owner: "o",
            repo: "r",
            lane: "agent-10",
            tip_branch: Some("main"),
            dir: dir.path(),
        };
        let snap = collect(&target, &RedTip);
        let tip = snap.tip.clone().expect("judged");
        assert_eq!(tip.state, "red", "{snap:?}");
        assert_eq!(tip.tip, "c".repeat(40));
        assert!(
            snap.partial
                .iter()
                .any(|p| p.contains("judged the tip commit alone")),
            "{:?}",
            snap.partial
        );
        assert_eq!(decide("agent-10", &snap)["next"]["kind"], json!("tip_red"));
    }

    fn check(name: &str, conclusion: &str) -> Value {
        json!({"name": name, "status": "completed", "conclusion": conclusion,
               "details_url": "https://github.com/o/r/actions/runs/7/job/1"})
    }

    /// #2831 D8(a): a newer push cancels the macOS jobs and the aggregate `ci` then reads
    /// `failure`; that is not red. Only a job that itself failed is (run 43550300926 shape).
    #[test]
    fn the_aggregate_and_cancelled_jobs_do_not_make_the_tip_red() {
        let cancelled_by_newer_push = [
            check("ci", "failure"),
            check("ci / linux-x86_64", "success"),
            check("ci / linux-arm64", "success"),
            check("windows-build", "success"),
            check("ci / macos-x86_64", "cancelled"),
            check("ci / macos-arm64", "cancelled"),
        ];
        assert_eq!(
            d8a_judgment(&cancelled_by_newer_push)["state"],
            json!("green")
        );
        let job_failed = [
            check("ci", "failure"),
            check("ci / linux-x86_64", "success"),
            check("ci / macos-arm64", "failure"),
        ];
        let j = d8a_judgment(&job_failed);
        assert_eq!(j["state"], json!("red"), "{j}");
        assert!(j["failed"].to_string().contains("ci / macos-arm64"));
        // Only cancelled or only the aggregate: nothing judged yet.
        assert_eq!(
            d8a_judgment(&[
                check("ci", "failure"),
                check("ci / macos-arm64", "cancelled")
            ])["state"],
            json!("pending")
        );
        // A failure a re-run turned green on the same commit is flaky, not red.
        assert_eq!(
            d8a_judgment(&[
                check("ci / macos-arm64", "failure"),
                check("ci / macos-arm64", "success")
            ])["state"],
            json!("flaky")
        );
        assert_eq!(
            d8a_judgment(&[
                check("rc-ci", "failure"),
                check("ci / linux-x86_64", "success")
            ])["state"],
            json!("green")
        );
    }

    /// Answers `commits/<sha>/check-runs` from a table; every other commit has no runs.
    struct WalkRuns(std::collections::HashMap<String, Vec<Value>>);
    impl Transport for WalkRuns {
        fn send(&self, req: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
            let sha = req
                .url
                .split("/commits/")
                .nth(1)
                .and_then(|r| r.split('/').next())
                .unwrap_or("");
            let runs = self.0.get(sha).cloned().unwrap_or_default();
            Ok(crate::forge::transport::HttpResponse::new(200)
                .with_body(json!({"check_runs": runs})))
        }
    }

    /// A temporary repository with `n` empty commits; their SHAs, newest first.
    fn commits(dir: &Path, n: usize) -> Vec<String> {
        let git = |args: &[&str]| {
            let out = crate::audit_delta::command(dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            String::from_utf8(out.stdout).unwrap()
        };
        git(&["init", "-q", "-b", "main"]);
        for i in 0..n {
            git(&["commit", "-q", "--allow-empty", "-m", &format!("c{i}")]);
        }
        git(&["rev-list", "--first-parent", "HEAD"])
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// #2856 delta re-audit B1: while the tip commit reads `pending` (only cancelled, or still
    /// running), the earlier first-parent commits decide — a real failure one commit back is
    /// red, decided by that commit.
    #[test]
    fn a_pending_tip_walks_back_to_the_commit_that_decides() {
        let d = tempfile::TempDir::new().unwrap();
        let shas = commits(d.path(), 3);
        let runs = std::collections::HashMap::from([
            (
                shas[0].clone(),
                vec![
                    check("ci / macos-arm64", "cancelled"),
                    check("ci", "failure"),
                ],
            ),
            (
                shas[1].clone(),
                vec![
                    check("ci / linux-x86_64", "success"),
                    check("ci / macos-arm64", "failure"),
                ],
            ),
            (shas[2].clone(), vec![check("ci / linux-x86_64", "success")]),
        ]);
        let (tip, note) = tip_d8a(
            &WalkRuns(runs),
            "https://api.github.com/repos/o/r",
            d.path(),
            &shas[0],
        )
        .unwrap();
        assert_eq!(tip.state, "red", "{tip:?}");
        assert_eq!(tip.tip, shas[0]);
        assert_eq!(tip.decided_by.as_deref(), Some(shas[1].as_str()));
        assert_eq!(note, None, "the walk ran in the local clone");
    }

    /// The walk reads at most `TIP_WALK` (10) commits: a decision on the 10th is used, one on
    /// the 11th is beyond the walk and the tip stays `unknown`.
    #[test]
    fn the_walk_stops_at_ten_commits() {
        assert_eq!(crate::gate_collect::TIP_WALK, 10);
        let d = tempfile::TempDir::new().unwrap();
        let shas = commits(d.path(), 11);
        for (decider, want) in [(9usize, "red"), (10, "unknown")] {
            let runs = std::collections::HashMap::from([(
                shas[decider].clone(),
                vec![check("ci / macos-arm64", "failure")],
            )]);
            let (tip, _) = tip_d8a(
                &WalkRuns(runs),
                "https://api.github.com/repos/o/r",
                d.path(),
                &shas[0],
            )
            .unwrap();
            assert_eq!(
                tip.state,
                want,
                "decision on commit {}: {tip:?}",
                decider + 1
            );
            if want == "red" {
                assert_eq!(tip.decided_by.as_deref(), Some(shas[decider].as_str()));
            }
        }
    }

    #[test]
    fn comment_lines_are_read_strictly() {
        let h = "a".repeat(40);
        assert_eq!(
            audit_claim(&c(1, &format!("moai-audit-claim: lane=agent-10 head={h}"))),
            Some(("agent-10".into(), h.clone()))
        );
        assert_eq!(
            verdict(&c(
                2,
                &format!("AUDIT #5 (x) head {h} base {h} — verdict: FAIL\nbody")
            )),
            Some((h.clone(), "FAIL"))
        );
        assert_eq!(verdict(&c(3, "AUDIT #5 head short — verdict: PASS")), None);
        assert_eq!(
            verdict(&c(
                4,
                &format!("not first\nAUDIT #5 head {h} verdict: PASS")
            )),
            None
        );
        assert_eq!(
            claim_session(&c(5, "moai-claim: session=agent-10 epoch=1 lease_until=x")),
            Some("agent-10".into())
        );
        assert_eq!(
            body_claim("x\nMoai-Claim: 2817#6867074561\n"),
            Some((2817, 6867074561))
        );
    }

    /// WF-OBS 6874554271 (#2401): a body that names its claim only inside a list item or code
    /// span still names its author lane, as the merge gate's G11 (`has_body_claim`) already
    /// reads it anywhere; a bare line wins over an inline mention, and a placeholder is no claim.
    #[test]
    fn body_claim_reads_an_inline_token_when_no_bare_line_exists() {
        assert_eq!(
            body_claim("## 요약\n- claim 토큰: `Moai-Claim: 2825#6873551363`\n"),
            Some((2825, 6873551363))
        );
        assert_eq!(
            body_claim("see `Moai-Claim: 1#2` above\nMoai-Claim: 2825#6873551363\n"),
            Some((2825, 6873551363))
        );
        assert_eq!(body_claim("- token `Moai-Claim: <n>#<id>`\n"), None);
        assert_eq!(body_claim("- token `Moai-Claim: 2825#`\n"), None);
        assert_eq!(body_claim("- token `Moai-Claim: #6873551363`\n"), None);
        assert_eq!(
            body_claim("- `Moai-Claim: <n>#<id>` then `Moai-Claim:2825#7`\n"),
            Some((2825, 7))
        );
    }

    /// A fleet of `pages` pages of two open Issues each (#2902 O3b): one open pull request,
    /// Issue 1 holding a close table. Records every request it is sent.
    struct Fleet {
        pages: u64,
        sent: std::cell::RefCell<Vec<HttpRequest>>,
    }

    impl Transport for Fleet {
        fn send(&self, req: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
            self.sent.borrow_mut().push(req.clone());
            let body = req.body.clone().unwrap_or(Value::Null);
            let page: u64 = body["variables"]["after"]
                .as_str()
                .map_or(0, |c| c.trim_start_matches('c').parse::<u64>().unwrap() + 1);
            let issues: Vec<Value> = (0..2)
                .map(|k| {
                    let n = page * 2 + k + 1;
                    let comments = if n == 1 {
                        vec![json!({"databaseId": 10, "authorAssociation": "MEMBER", "body": "CLOSE-TABLE #1\n| AC | ok |"})]
                    } else {
                        vec![]
                    };
                    json!({"number": n, "title": format!("issue {n}"), "body": "",
                        "labels": {"nodes": []},
                        "comments": {"totalCount": comments.len(), "nodes": comments}})
                })
                .collect();
            let conn = json!({"totalCount": self.pages * 2,
                "pageInfo": {"hasNextPage": page + 1 < self.pages, "endCursor": format!("c{page}")},
                "nodes": issues});
            let mut repo = json!({"issues": conn});
            if page == 0 {
                repo["pullRequests"] = json!({"totalCount": 1, "nodes": [
                    {"number": 50, "title": "pr", "body": "Moai-Claim: 1#9",
                     "headRefOid": "a".repeat(40), "isDraft": false, "mergeable": "MERGEABLE",
                     "comments": {"totalCount": 0, "nodes": []}}]});
            }
            Ok(crate::forge::transport::HttpResponse::new(200)
                .with_body(json!({"data": {"repository": repo}})))
        }
    }

    /// A request that cannot change anything: a REST GET, or a GraphQL `query` (never a
    /// `mutation`) posted to the GraphQL endpoint.
    fn read_only(req: &HttpRequest) -> bool {
        let query = req
            .body
            .as_ref()
            .and_then(|b| b["query"].as_str())
            .unwrap_or("");
        match req.method.as_str() {
            "GET" => req.body.is_none(),
            "POST" => {
                req.url == GRAPHQL_URL
                    && query.trim_start().starts_with("query")
                    && !query.contains("mutation")
            }
            _ => false,
        }
    }

    /// #2902 AC14: the fleet read reads every open Issue with its comments, page by page, and
    /// sends only read requests.
    #[test]
    fn the_fleet_read_reads_every_open_issue_with_reads_only() {
        let t = Fleet {
            pages: 3,
            sent: Default::default(),
        };
        let dir = tempfile::TempDir::new().unwrap();
        let snap = collect_fleet("o", "r", dir.path(), &t);
        let sent = t.sent.borrow();
        assert_eq!(sent.len(), 3, "{snap:?}");
        assert!(sent.iter().all(read_only), "{sent:?}");
        assert_eq!(snap.api_calls, 3);
        let numbers: Vec<u64> = snap.threads.iter().map(|th| th.number).collect();
        assert_eq!(numbers, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(snap.threads[0].comments[0].id, 10);
        let cards = snap.cards.as_ref().unwrap();
        assert_eq!(cards.len(), 6);
        assert!(cards.iter().all(|c| c.comments.is_empty()));
        assert!(!snap.cards_truncated);
        // The temporary folder is no clone, so only the goal exclusions are missing.
        assert_eq!(
            snap.partial,
            vec!["goal exclusions: the goal file requires a git repository".to_string()]
        );
        assert_eq!(snap.prs.len(), 1);
        assert_eq!(snap.prs[0].claim_issue, Some(1));
        assert_eq!(
            end_condition(&snap),
            json!({"open_prs": 1, "startable": 6, "met": false})
        );
    }

    /// #2902 AC14: a fleet longer than the budget stops at exactly [`API_BUDGET`] requests,
    /// all reads, and names the open Issues it left unread.
    #[test]
    fn the_fleet_read_stops_at_its_request_budget() {
        let t = Fleet {
            pages: 1_000,
            sent: Default::default(),
        };
        let dir = tempfile::TempDir::new().unwrap();
        let snap = collect_fleet("o", "r", dir.path(), &t);
        let sent = t.sent.borrow();
        assert_eq!(sent.len() as u32, API_BUDGET, "{:?}", snap.partial);
        assert_eq!(snap.api_calls, API_BUDGET);
        assert!(sent.iter().all(read_only));
        assert_eq!(snap.threads.len(), 60);
        assert!(snap.cards_truncated);
        assert!(
            snap.partial
                .iter()
                .any(|p| p.contains("open Issues after the oldest 60: request budget (30) spent")),
            "{:?}",
            snap.partial
        );
        // Startable cards were read, so the end is not met although the list is partial.
        assert_eq!(end_condition(&snap)["met"], json!(false));
    }

    /// A repository GitHub cannot resolve: HTTP 200 with `repository: null` and `errors`.
    struct NoRepo;

    impl Transport for NoRepo {
        fn send(&self, _: &HttpRequest) -> Result<crate::forge::transport::HttpResponse> {
            Ok(
                crate::forge::transport::HttpResponse::new(200).with_body(json!({
                    "data": {"repository": null},
                    "errors": [{"type": "NOT_FOUND", "path": ["repository"],
                        "message": "Could not resolve to a Repository with the name 'o/r'."}]
                })),
            )
        }
    }

    /// #2948 audit I2: a list read that failed leaves the cards unknown, so the end condition
    /// is unknown (never met) and the leader's round reports its shared parts as partial.
    #[test]
    fn a_failed_fleet_read_leaves_the_end_unknown() {
        let dir = tempfile::TempDir::new().unwrap();
        let snap = collect_fleet("o", "r", dir.path(), &NoRepo);
        assert!(
            snap.partial.iter().any(|p| p.starts_with("lists: ")),
            "{:?}",
            snap.partial
        );
        assert!(snap.cards.is_none());
        assert_eq!(
            end_condition(&snap),
            json!({"open_prs": null, "startable": null, "met": null})
        );
        let r = crate::leader_round::round(Some(&snap), Some("o/r"), dir.path(), 0);
        assert_eq!(r["end_condition"]["met"], Value::Null, "{r}");
        assert_eq!(r["end_condition"]["status"], "partial", "{r}");
    }

    /// The read-only check itself refuses a mutation, a REST write and a GraphQL GET body.
    #[test]
    fn the_read_only_check_refuses_writes() {
        let q =
            |query: &str| HttpRequest::new("POST", GRAPHQL_URL).with_body(json!({"query": query}));
        assert!(read_only(&q("query{viewer{login}}")));
        assert!(!read_only(&q(
            "mutation{addComment(input:{}){clientMutationId}}"
        )));
        assert!(!read_only(
            &HttpRequest::new("POST", "https://api.github.com/repos/o/r/issues/1/comments")
                .with_body(json!({"body": "x"}))
        ));
        assert!(!read_only(&HttpRequest::new(
            "PATCH",
            "https://api.github.com/repos/o/r/issues/1"
        )));
        assert!(read_only(&HttpRequest::new(
            "GET",
            "https://api.github.com/repos/o/r"
        )));
    }
}
