//! `lane-safe-to-reset` (Issue #2669): may a lane's session be cleared (`/clear`) or its work
//! dispatched to another lane without losing anything? Read-only.
//!
//! The leader must not clear or redispatch a lane before checking, for that lane: which
//! worktrees it works in, whether any of them holds uncommitted, unpushed or stashed work,
//! whether its screen still runs a background job, and whether every open claim has a resume
//! note. This module gathers what the local repository can tell and takes the rest — the
//! lane's open claims with their resume notes, its session folder, its screen — from an
//! observations file the caller fills from the forge and the terminal, each with its source.
//!
//! The answer is `safe` only when every check ran and found nothing; any finding makes it
//! `not_safe`; a check that could not run (no observation, git failed, an observation too old)
//! makes it `unknown` with the reason. Nothing is written: git runs with
//! `--no-optional-locks` (a plain `status` may rewrite another lane's index) and a scrubbed
//! environment, and no fetch is made — "unpushed" means "not on any local remote-tracking
//! ref", which a stale clone can overstate but never understate.
//!
//! Where the profile's work flow is NeXT-Flow (SPEC-20261213-lane-reset-ledger) nothing is read
//! from GitHub and no lane pushes: the lane's sessions come from the session registry, its cards
//! from the card ledger's reservations, and a commit is saved once the integration tip holds it.

use crate::forge::transport::Transport;
use crate::identity::scrub_git_env;
use crate::lane_registry::SessionEntry;
use crate::lane_state::{CardFacts, OpenCard};
use crate::ledger::reservation::{self, Reservation};
use crate::ledger::LedgerError;
use crate::worktree_report::{parse_worktree_list, WorktreeEntry};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

type Result<T> = std::result::Result<T, String>;

/// Longest age, in seconds, of a screen observation the verdict may rely on.
pub const SCREEN_MAX_AGE_SECS: i64 = 600;

/// The observations file (typed JSON, unknown keys rejected). Every part is optional; a
/// missing part leaves its check `unknown`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observations {
    pub schema_version: u32,
    #[serde(default)]
    pub claims: Option<ClaimsObservation>,
    #[serde(default)]
    pub session_cwd: Option<CwdObservation>,
    #[serde(default)]
    pub screen: Option<ScreenObservation>,
}

/// The lane's open claims as read from the forge.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimsObservation {
    pub source: String,
    pub items: Vec<OpenClaim>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenClaim {
    pub issue: u64,
    pub claim_comment: u64,
    /// The comment holding the resume note for this claim, if one exists.
    #[serde(default)]
    pub resume_note: Option<u64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CwdObservation {
    pub source: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenObservation {
    pub source: String,
    /// `YYYY-MM-DDTHH:MM:SSZ`.
    pub observed_at: String,
    pub background_jobs: u64,
}

/// An observations file that holds every part, as `--help` and the error text show it (#3015
/// C1). A test parses it, so the text cannot drift from the schema.
pub const OBSERVATIONS_EXAMPLE: &str = r#"{"schema_version":1,"claims":{"source":"github","items":[{"issue":7,"claim_comment":70,"resume_note":71}]},"session_cwd":{"source":"orca","path":"/path/to/the/lane/worktree"},"screen":{"source":"orca","observed_at":"2026-11-15T02:30:00Z","background_jobs":0}}"#;

/// The field types the example does not show by itself.
pub const OBSERVATIONS_TYPES: &str = "schema_version: 1; claims.items[].issue, claim_comment, resume_note: numbers (resume_note may be left out); session_cwd.path: text; screen.observed_at: YYYY-MM-DDTHH:MM:SSZ; screen.background_jobs: a number (not a list); no other keys. Every part except schema_version may be left out";

/// Reads an observations file's text; a refusal names the schema and the example.
pub fn parse_observations(text: &str) -> Result<Observations> {
    serde_json::from_str(text).map_err(|e| {
        format!(
            "invalid observations: {e}. Types: {OBSERVATIONS_TYPES}. Example: {OBSERVATIONS_EXAMPLE}"
        )
    })
}

/// One comment of an Issue thread as the claim reading needs it.
#[derive(Clone, Debug)]
pub struct ClaimComment {
    pub id: u64,
    pub author: String,
    pub body: String,
}

/// An Issue number with its comments, oldest first.
#[derive(Clone, Debug)]
pub struct IssueComments {
    pub issue: u64,
    pub comments: Vec<ClaimComment>,
}

/// The lane's open claims in the threads: the live `moai-claim: session=<lane>` comment (not
/// released or handed off, the rule of `lane-next`) with the newest `moai-resume:` note that
/// names this lane, this Issue and this claim and was written by the claim's author.
pub fn claims_from_threads(lane: &str, threads: &[IssueComments]) -> Vec<OpenClaim> {
    let mut items: Vec<OpenClaim> = threads
        .iter()
        .filter_map(|t| {
            let list: Vec<crate::lane_next::Comment> = t
                .comments
                .iter()
                .map(|c| crate::lane_next::Comment {
                    id: c.id,
                    body: c.body.clone(),
                    at: String::new(),
                })
                .collect();
            let claim = crate::lane_next::live_claim(&list, lane)?;
            let author = t.comments.iter().find(|c| c.id == claim)?.author.as_str();
            let resume_note = t
                .comments
                .iter()
                .rev()
                .filter(|c| c.author == author)
                .find(|c| {
                    crate::lane_loop::parse(&c.body)
                        .is_ok_and(|n| n.lane == lane && n.claim == claim && n.issue == t.issue)
                })
                .map(|c| c.id);
            Some(OpenClaim {
                issue: t.issue,
                claim_comment: claim,
                resume_note,
            })
        })
        .collect();
    items.sort_by_key(|i| i.issue);
    items
}

/// Most threads the search returns in its one page (GitHub's per-page limit is 100; the
/// lane holds a handful of claims, so 30 is plenty and a larger count is reported as partial).
const SEARCH_PAGE: u64 = 30;

/// What reading the lane's claims from the forge gave.
#[derive(Clone, Debug)]
pub struct ClaimsRead {
    pub claims: ClaimsObservation,
    /// Why the reading may be incomplete (search result cut or flagged incomplete).
    pub partial: Option<String>,
    /// Comments of non-members that were left out of the reading (Issue #3052).
    pub ignored: crate::comment_authority::Dropped,
}

/// `text` with everything but unreserved characters percent-encoded.
pub fn encode_query(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Reads the lane's open claims from GitHub (GET only): one search for open threads that
/// mention `session=<lane>`, plus the threads in `extra` (the Issues the lane's local
/// worktree branches name, since the search index lags behind a fresh claim), then every
/// thread's comments. A failed read is an error with its reason; a result the search shows
/// only in part is returned with `partial` set.
pub fn read_claims<T: Transport, C: crate::forge::policy::Clock>(
    owner: &str,
    repo: &str,
    lane: &str,
    extra: &[u64],
    transport: &T,
    clock: &C,
) -> Result<ClaimsRead> {
    // Nothing is asked of GitHub with a name that would change the search or the URL
    // (audit #3023 N3).
    if !valid_lane(lane) {
        return Err(format!("invalid lane name `{lane}`"));
    }
    // `repo_ok` allows dots, so `.` and `..` (a path step in the URL) are refused here.
    if !crate::lane_loop::repo_ok(&format!("{owner}/{repo}"))
        || [owner, repo].iter().any(|p| p.chars().all(|c| c == '.'))
    {
        return Err(format!("invalid repository `{owner}/{repo}`"));
    }
    let client =
        crate::forge::Client::new(transport, clock, Default::default(), Default::default());
    let query = format!("repo:{owner}/{repo} is:issue is:open in:comments \"session={lane}\"");
    let url = format!(
        "https://api.github.com/search/issues?q={}&per_page={SEARCH_PAGE}",
        encode_query(&query)
    );
    let found = client
        .get(&url, None)
        .map_err(|e| format!("the search for the lane's claims failed: {}", e.message))?;
    let body = found.body.unwrap_or(Value::Null);
    let items = body["items"]
        .as_array()
        .ok_or("the search for the lane's claims answered without a list of items")?;
    let mut numbers: BTreeSet<u64> = items.iter().filter_map(|i| i["number"].as_u64()).collect();
    // A full page whose total is not said may hide more threads (audit #3023 B2): partial.
    let shown = items.len() as u64;
    let partial = match body["total_count"].as_u64() {
        Some(total) if total > shown => Some(format!(
            "the search found {total} threads and returned {shown}"
        )),
        None if shown >= SEARCH_PAGE => Some(format!(
            "the search returned a full page of {shown} threads and did not say how many it found"
        )),
        _ if body["incomplete_results"].as_bool() == Some(true) => {
            Some("GitHub's search flagged its result as incomplete".to_string())
        }
        _ => None,
    };
    numbers.extend(extra.iter().copied());
    let mut threads = Vec::new();
    let mut ignored = crate::comment_authority::Dropped::default();
    for n in numbers {
        let url =
            format!("https://api.github.com/repos/{owner}/{repo}/issues/{n}/comments?per_page=100");
        let (mut raw, complete) = crate::lane_status::pages_with_evidence(&client, url, None)
            .map_err(|e| format!("the comments of #{n} could not be read: {e}"))?;
        // A page that is no list, or a `Link: rel="next"` that cannot be followed, is a read
        // that did not reach the end: never "no claim here" (audit #3023 B1).
        if !complete {
            return Err(format!(
                "the comments of #{n} could not be read to the end (an answer that is no list, or a next page that cannot be followed)"
            ));
        }
        // Issue #3052: a claim or resume line counts only when a repository member wrote it.
        ignored.merge(crate::comment_authority::retain_rest(&mut raw));
        threads.push(IssueComments {
            issue: n,
            comments: raw
                .iter()
                .filter_map(|c| {
                    Some(ClaimComment {
                        id: c["id"].as_u64()?,
                        author: c["user"]["login"].as_str().unwrap_or("").to_string(),
                        body: c["body"].as_str().unwrap_or("").to_string(),
                    })
                })
                .collect(),
        });
    }
    Ok(ClaimsRead {
        claims: ClaimsObservation {
            source: "github:search+issue-comments".into(),
            items: claims_from_threads(lane, &threads),
        },
        partial,
        ignored,
    })
}

/// The Issues named by the branches (`issue/<n>-…`) of the non-bare worktrees whose folder or
/// branch name carries the lane; `git worktree list --porcelain` text in, sorted numbers out.
pub fn lane_branch_issues(worktree_list: &str, lane: &str) -> Vec<u64> {
    let mut out: Vec<u64> = parse_worktree_list(worktree_list)
        .iter()
        .filter(|e| !e.bare)
        .filter(|e| {
            e.path
                .file_name()
                .is_some_and(|n| name_carries_lane(&n.to_string_lossy(), lane))
                || e.branch
                    .as_deref()
                    .is_some_and(|b| name_carries_lane(b, lane))
        })
        .filter_map(|e| e.branch.as_deref().and_then(branch_issue))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// `OWNER`/`REPO` of the project's `origin` remote when it is a GitHub repository.
pub fn origin_repo(project: &Path) -> Option<(String, String)> {
    let url = git(project, &["remote", "get-url", "origin"])?;
    crate::claim_verify::github_owner_repo(url.trim())
}

/// The Issues the lane's local worktrees name, for [`read_claims`]; empty when git fails.
pub fn local_lane_issues(project: &Path, lane: &str) -> Vec<u64> {
    git(project, &["worktree", "list", "--porcelain"])
        .map(|t| lane_branch_issues(&t, lane))
        .unwrap_or_default()
}

/// A lane name as the fleet writes it: 1 to 64 of ASCII letters, digits, `-`, `_`, `.`.
pub fn valid_lane(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    scrub_git_env(&mut cmd);
    let out = cmd
        .arg("--no-optional-locks")
        .arg("-C")
        // The verbatim prefix `fs::canonicalize` answers on Windows is one git refuses
        // as a command argument; a path without the prefix keeps its own bytes.
        .arg(crate::identity::plain_of(dir))
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Whether a worktree folder or branch name carries the lane name as a whole token
/// (`agent-26-audit-2237` carries `agent-26`, not `agent-2`). The fleet writes the same lane
/// with and without its dashes (`2636-adapters-agent22` for `agent-22`; audit FAIL 6850218012
/// on PR #2689), so the dashless spelling counts too.
pub fn name_carries_lane(name: &str, lane: &str) -> bool {
    let dashless = lane.replace('-', "");
    let bytes = name.as_bytes();
    let carries = |l: &str| {
        !l.is_empty()
            && name.match_indices(l).any(|(i, _)| {
                let end = i + l.len();
                let before = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                let after = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
                before && after
            })
    };
    carries(lane) || carries(&dashless)
}

/// The `issue/<n>-…` number of a branch name.
fn branch_issue(branch: &str) -> Option<u64> {
    let rest = branch.strip_prefix("issue/")?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    (!digits.is_empty() && rest[digits.len()..].starts_with('-'))
        .then(|| digits.parse().ok())
        .flatten()
}

/// Why each worktree belongs to the lane; empty means it does not.
fn matched_by(
    entry: &WorktreeEntry,
    lane: &str,
    claimed: &BTreeSet<u64>,
    cwd_worktree: Option<&Path>,
) -> Vec<String> {
    let mut why = Vec::new();
    if let Some(n) = entry.branch.as_deref().and_then(branch_issue) {
        if claimed.contains(&n) {
            why.push(format!("claim #{n}"));
        }
    }
    if cwd_worktree == Some(entry.path.as_path()) {
        why.push("session_cwd".into());
    }
    named_for(entry, lane, &mut why);
    why
}

/// Whether the worktree's folder or branch name carries the lane.
fn named_for(entry: &WorktreeEntry, lane: &str, why: &mut Vec<String>) {
    if entry
        .path
        .file_name()
        .is_some_and(|n| name_carries_lane(&n.to_string_lossy(), lane))
    {
        why.push("folder name".into());
    }
    // A branch named for the lane (`issue/2670-worktreeinclude-secrets-agent22`).
    if entry
        .branch
        .as_deref()
        .is_some_and(|b| name_carries_lane(b, lane))
    {
        why.push("branch name".into());
    }
}

/// Stash entries per branch name (`WIP on <b>:` / `On <b>:`); `(no branch)` for detached.
pub(crate) fn stash_counts(project: &Path) -> Option<Vec<String>> {
    let text = git(project, &["stash", "list", "--format=%gs"])?;
    Some(
        text.lines()
            .filter_map(|l| {
                let rest = l
                    .strip_prefix("WIP on ")
                    .or_else(|| l.strip_prefix("On "))?;
                Some(rest.split_once(':').map_or(rest, |(b, _)| b).to_string())
            })
            .collect(),
    )
}

fn count_lines(text: &str) -> u64 {
    text.lines().filter(|l| !l.is_empty()).count() as u64
}

/// What a worktree's commits are saved by.
#[derive(Clone, Copy)]
enum Basis<'a> {
    /// The GitHub flow: any local remote-tracking ref (no fetch is made).
    Remotes,
    /// NeXT-Flow: the integration tip, `None` when it could not be read. No other ref stands in.
    Tip(Option<&'a str>),
}

/// The commits of `rev` that `tip` does not hold.
fn unlanded(dir: &Path, tip: &str, rev: &str) -> Option<u64> {
    let range = format!("{tip}..{rev}");
    git(
        dir,
        &["--no-replace-objects", "rev-list", "--count", &range],
    )
    .and_then(|t| t.trim().parse().ok())
}

/// One line per count: a finding for work that is there, an unknown for a count that could not
/// be made.
fn tally(
    shown: &str,
    counts: &[(&str, Option<u64>)],
    findings: &mut Vec<String>,
    unknowns: &mut Vec<String>,
) {
    for (what, value) in counts {
        match value {
            None => unknowns.push(format!("{shown}: {what}s could not be read")),
            Some(0) => {}
            Some(n) => findings.push(format!("{shown}: {n} {what}(s)")),
        }
    }
}

fn stashes_on(stashes: Option<&[String]>, branch: &str) -> Option<u64> {
    stashes.map(|s| s.iter().filter(|b| *b == branch).count() as u64)
}

/// The worktree part of the answer; findings and unknowns are appended to the lists.
fn check_worktree(
    entry: &WorktreeEntry,
    why: Vec<String>,
    stashes: Option<&[String]>,
    attributed: bool,
    basis: Basis,
    findings: &mut Vec<String>,
    unknowns: &mut Vec<String>,
) -> Value {
    let shown = entry.path.display().to_string();
    let uncommitted = git(
        &entry.path,
        &["status", "--porcelain=v1", "--untracked-files=normal"],
    )
    .map(|t| count_lines(&t));
    let (what, key, commits) = match basis {
        // Commits reachable from HEAD and from no remote-tracking ref (no fetch is made).
        Basis::Remotes => (
            "unpushed commit",
            "unpushed",
            git(
                &entry.path,
                &["rev-list", "--count", "HEAD", "--not", "--remotes"],
            )
            .and_then(|t| t.trim().parse::<u64>().ok()),
        ),
        Basis::Tip(tip) => (
            "unlanded commit",
            "unlanded",
            tip.and_then(|t| unlanded(&entry.path, t, "HEAD")),
        ),
    };
    let label = entry.branch.as_deref().unwrap_or("(no branch)");
    let stash = stashes_on(stashes, label);
    let counts = [
        ("uncommitted change", uncommitted),
        (what, commits),
        ("stash entry", stash),
    ];
    tally(&shown, &counts, findings, unknowns);
    let mut row = json!({
        "attributed": attributed,
        "path": shown,
        "branch": entry.branch,
        "head": entry.head,
        "matched_by": why,
        "uncommitted": uncommitted,
        "stash": stash,
    });
    row[key] = json!(commits);
    row
}

/// Builds the answer for `lane` in the repository holding `project`, with `now` as Unix
/// seconds (injected so the screen-age check does not depend on the wall clock in tests).
pub fn check(project: &Path, lane: &str, obs: &Observations, now: i64) -> Result<Value> {
    check_with(project, lane, obs, now, None)
}

/// [`check`] with the reason the caller could not (or only in part) read the lane's claims
/// from the forge itself (#3015 C1); the reason becomes an `unknowns` entry.
pub fn check_with(
    project: &Path,
    lane: &str,
    obs: &Observations,
    now: i64,
    claims_note: Option<&str>,
) -> Result<Value> {
    check_full(project, lane, obs, now, claims_note, &Extras::default())
}

/// What the caller read besides the observations, for the lane's state (#3015 C3b). `None` is
/// "not read".
#[derive(Clone, Debug, Default)]
pub struct Extras {
    /// The open pull requests that lead to the lane's open claims.
    pub open_prs: Option<Vec<crate::lane_state::OpenPr>>,
    /// The pull request read was cut at one page.
    pub prs_partial: bool,
    /// Whether the lane's session lease still runs.
    pub session_live: Option<bool>,
}

/// [`check_with`] with [`Extras`]; the answer then carries `lane_state` as well.
pub fn check_full(
    project: &Path,
    lane: &str,
    obs: &Observations,
    now: i64,
    claims_note: Option<&str>,
    extras: &Extras,
) -> Result<Value> {
    if !valid_lane(lane) {
        return Err("invalid lane name: 1 to 64 of letters, digits, `-`, `_`, `.`".into());
    }
    if obs.schema_version != 1 {
        return Err("invalid observations: schema_version must be 1".into());
    }
    let list = git(project, &["worktree", "list", "--porcelain"])
        .ok_or("git worktree list unavailable for the project")?;
    let entries = parse_worktree_list(&list);
    Ok(match flow_of(project, &entries) {
        Flow::GitHub => check_github(project, lane, obs, now, claims_note, extras, &entries),
        Flow::Local(root) => check_local(project, &root, lane, obs, now, extras, &entries),
        Flow::Unread(why) => check_unread(&why, lane, obs, now, extras),
    })
}

/// Which flow the project follows, as the lane check reads it.
enum Flow {
    GitHub,
    /// NeXT-Flow, with the checkout whose profile says so.
    Local(PathBuf),
    /// A profile is there and cannot be read: why.
    Unread(String),
}

/// The flow of the profile at `project`'s worktree top, else of the primary checkout's; with a
/// profile in neither it is the GitHub one.
fn flow_of(project: &Path, entries: &[WorktreeEntry]) -> Flow {
    let top = git(project, &["rev-parse", "--show-toplevel"])
        .map_or_else(|| project.to_path_buf(), |t| PathBuf::from(t.trim()));
    let primary = entries.first().filter(|e| !e.bare).map(|e| e.path.clone());
    for root in std::iter::once(top).chain(primary) {
        match crate::profile::read_profile(&root) {
            Ok((profile, _)) => {
                return match profile.work_flow {
                    Some(w) if crate::profile::is_local_flow(&w.flow) => Flow::Local(root),
                    _ => Flow::GitHub,
                }
            }
            Err(why) if why == crate::profile::PROFILE_MISSING => {}
            Err(why) => return Flow::Unread(why),
        }
    }
    Flow::GitHub
}

/// Whether the lane's claims are GitHub's to tell: only where the flow is known not to be
/// NeXT-Flow. Otherwise the command asks GitHub nothing.
pub fn reads_github(project: &Path) -> bool {
    let list = git(project, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    matches!(flow_of(project, &parse_worktree_list(&list)), Flow::GitHub)
}

/// The session folder spelled as git spells paths, and the worktree that holds it. Linked
/// worktrees usually live inside the primary checkout, so the folder belongs to the deepest
/// worktree that contains it, not to every one.
fn session_folder<'a>(
    obs: &Observations,
    entries: &'a [WorktreeEntry],
) -> (Option<PathBuf>, Option<&'a Path>) {
    // git lists real paths (`/private/var/…` on macOS), so a symlinked spelling is resolved.
    // Spelled plain: git lists `C:/…` on Windows, and the verbatim `\\?\C:\…` that
    // `canonicalize` answers there never starts with it (C-986).
    let cwd = obs.session_cwd.as_ref().map(|c| real(&c.path));
    let at = cwd.as_deref().and_then(|c| {
        entries
            .iter()
            .filter(|e| !e.bare && c.starts_with(&e.path))
            .max_by_key(|e| e.path.components().count())
            .map(|e| e.path.as_path())
    });
    (cwd, at)
}

fn real(path: &Path) -> PathBuf {
    crate::install::canonical_plain(path).unwrap_or_else(|_| path.to_path_buf())
}

fn outside_every_worktree(cwd: Option<&Path>, at: Option<&Path>, unknowns: &mut Vec<String>) {
    if let (Some(c), None) = (cwd, at) {
        unknowns.push(format!(
            "session_cwd {} is in no worktree of this repository",
            c.display()
        ));
    }
}

/// The background jobs on the lane's screen: the observation as the answer shows it, and the
/// count when it is fresh enough to rely on.
fn check_screen(
    obs: &Observations,
    now: i64,
    findings: &mut Vec<String>,
    unknowns: &mut Vec<String>,
) -> (Value, Option<u64>) {
    let Some(s) = &obs.screen else {
        unknowns.push("no screen observation: background jobs unchecked".into());
        return (Value::Null, None);
    };
    let mut fresh_jobs = None;
    match crate::forge::policy::parse_utc(&s.observed_at) {
        None => unknowns.push(format!(
            "screen observed_at `{}` is not YYYY-MM-DDTHH:MM:SSZ",
            s.observed_at
        )),
        Some(at) if now - at > SCREEN_MAX_AGE_SECS || at > now => unknowns.push(format!(
            "screen observation is {} s old; the limit is {SCREEN_MAX_AGE_SECS} s",
            now - at
        )),
        Some(_) if s.background_jobs > 0 => {
            fresh_jobs = Some(s.background_jobs);
            findings.push(format!(
                "{} background job(s) still running on the lane's screen",
                s.background_jobs
            ));
        }
        Some(_) => fresh_jobs = Some(0),
    }
    let shown = json!({"source": s.source, "observed_at": s.observed_at, "background_jobs": s.background_jobs});
    (shown, fresh_jobs)
}

fn verdict_of(findings: &[String], unknowns: &[String]) -> &'static str {
    if !findings.is_empty() {
        "not_safe"
    } else if !unknowns.is_empty() {
        "unknown"
    } else {
        "safe"
    }
}

/// The answer when the profile is there and cannot be read: the flow is unknown, so neither
/// reading is made.
fn check_unread(why: &str, lane: &str, obs: &Observations, now: i64, extras: &Extras) -> Value {
    let mut findings = Vec::new();
    let mut unknowns = vec![format!(
        "the project profile cannot be read, so the work flow is unknown: {why}"
    )];
    let (screen, jobs) = check_screen(obs, now, &mut findings, &mut unknowns);
    let lane_state = crate::lane_state::classify_cards(&CardFacts {
        cards: None,
        partial: false,
        unsaved: None,
        background_jobs: jobs,
        session_live: extras.session_live,
    });
    json!({
        "lane": lane,
        "verdict": verdict_of(&findings, &unknowns),
        "lane_state": lane_state,
        "findings": findings,
        "unknowns": unknowns,
        "unattributed": [],
        "worktrees": [],
        "claims": null,
        "session_cwd": obs.session_cwd.as_ref().map(|c| json!({"source": c.source, "path": c.path})),
        "screen": screen,
    })
}

/// Every host session id a registry entry names.
fn session_ids(entry: &SessionEntry) -> impl Iterator<Item = &str> {
    entry
        .session
        .iter()
        .chain(&entry.previous_sessions)
        .map(String::as_str)
}

/// What the ledger says of the lane.
struct LaneCards {
    /// The cards it holds now, each with its reservation.
    open: Vec<(OpenCard, Reservation)>,
    /// Every reservation a session of the lane ever held that is not its open one, one per
    /// recorded worktree and branch.
    past: Vec<Reservation>,
    /// Cards not done, held by a session no registry entry names; `true` when the card is
    /// active.
    orphans: Vec<(Reservation, bool)>,
}

fn lane_cards(
    conn: &Connection,
    lane: &str,
    registered: &[SessionEntry],
    sessions: &BTreeSet<&str>,
    cwd_worktree: Option<&Path>,
) -> std::result::Result<LaneCards, LedgerError> {
    let named = |holder: &str| {
        registered
            .iter()
            .any(|e| session_ids(e).any(|id| id == holder))
    };
    let another_lanes = |holder: &str| {
        registered
            .iter()
            .any(|e| e.name != lane && session_ids(e).any(|id| id == holder))
    };
    let mut out = LaneCards {
        open: Vec::new(),
        past: Vec::new(),
        orphans: Vec::new(),
    };
    for held in reservation::current_all(conn)? {
        let state: String = conn.query_row(
            "SELECT state FROM card WHERE card_id = ?1",
            [held.card_id],
            |r| r.get(0),
        )?;
        let in_folder = cwd_worktree.is_some()
            && held
                .worktree
                .as_deref()
                .map(|w| real(Path::new(w)))
                .as_deref()
                == cwd_worktree;
        if sessions.contains(held.holder.as_str()) || (in_folder && !another_lanes(&held.holder)) {
            let card = OpenCard {
                card: format!("C-{}", held.card_id),
                generation: held.generation,
                resume_note: resume_note(conn, &held, sessions)?,
                state,
            };
            out.open.push((card, held));
        } else if state != "done" && !named(&held.holder) {
            out.orphans.push((held, state == "active"));
        }
    }
    let mut of_holder = conn.prepare("SELECT card_id FROM reservation WHERE holder = ?1")?;
    let mut once_held = BTreeSet::new();
    for session in sessions {
        for card_id in of_holder.query_map([*session], |r| r.get::<_, i64>(0))? {
            once_held.insert(card_id?);
        }
    }
    // A worktree and branch already looked at is not asked about again.
    let mut seen: BTreeSet<_> = out
        .open
        .iter()
        .map(|(_, held)| (held.worktree.clone(), held.branch.clone()))
        .collect();
    for card_id in once_held {
        let open = out
            .open
            .iter()
            .find(|(_, held)| held.card_id == card_id)
            .map(|(_, held)| held.generation);
        for row in reservation::history(conn, card_id)? {
            if sessions.contains(row.holder.as_str())
                && Some(row.generation) != open
                && seen.insert((row.worktree.clone(), row.branch.clone()))
            {
                out.past.push(row);
            }
        }
    }
    Ok(out)
}

/// The lane's resume note on a card it holds: a note by a session of the lane (or the holder),
/// written since the lane's unbroken run of reservations on the card began, whose first line
/// says where to go on.
fn resume_note(
    conn: &Connection,
    held: &Reservation,
    sessions: &BTreeSet<&str>,
) -> std::result::Result<Option<i64>, LedgerError> {
    let ours = |id: &str| id == held.holder || sessions.contains(id);
    let since = reservation::history(conn, held.card_id)?
        .iter()
        .rev()
        .take_while(|r| ours(&r.holder))
        .last()
        .map_or(held.acquired_at, |r| r.acquired_at);
    let mut stmt = conn.prepare(
        "SELECT n.note_id, json_extract(e.payload, '$.session'), n.body \
         FROM event e JOIN card_note n \
           ON n.card_id = e.card_id AND n.note_id = json_extract(e.payload, '$.note_id') \
         WHERE e.card_id = ?1 AND e.kind = 'card.note' AND n.created_at >= ?2 \
         ORDER BY n.note_id DESC",
    )?;
    let rows = stmt.query_map([held.card_id, since], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    for row in rows {
        let (note, session, body) = row?;
        let first = body.lines().next().unwrap_or("");
        if session.as_deref().is_some_and(ours)
            && (first.starts_with("moai-resume:") || first.starts_with("LANE-BLOCKED"))
        {
            return Ok(Some(note));
        }
    }
    Ok(None)
}

/// The ledger of the project at `root` under this HOME, read-only. An absent one is a failed
/// read, never "no cards".
fn open_ledger(root: &Path) -> Result<crate::ledger::ReadLedger> {
    let unread = |why: String| format!("the card ledger cannot be read: {why}");
    let id = crate::project_id::read(root)
        .map_err(unread)?
        .ok_or_else(|| unread("the profile names no project".into()))?;
    let home = crate::ledger::command::resolve_home(None).map_err(unread)?;
    crate::ledger::open_read_only(&home, &id).map_err(|e| unread(e.to_string()))
}

/// The integration branch's full name and the commit it points at, as a landing reads them.
fn integration_tip(root: &Path) -> Result<(String, String)> {
    use crate::card::landed;
    let branch = landed::integration_branch(root)?;
    Ok((landed::branch_ref(&branch)?, landed::tip_of(root, &branch)?))
}

/// Where a reservation's work is.
enum Place {
    /// A listed worktree, by its index.
    At(usize),
    /// A branch checked out nowhere.
    Branch(String),
    Gone,
}

/// The worktree the reservation names, else the one its branch is checked out in, else that
/// branch.
fn place_of(project: &Path, entries: &[WorktreeEntry], held: &Reservation) -> Place {
    if let Some(worktree) = held.worktree.as_deref() {
        let at = real(Path::new(worktree));
        if let Some(i) = entries.iter().position(|e| !e.bare && real(&e.path) == at) {
            return Place::At(i);
        }
    }
    let Some(branch) = held.branch.as_deref() else {
        return Place::Gone;
    };
    let branch = branch.strip_prefix("refs/heads/").unwrap_or(branch);
    if let Some(i) = checked_out(entries, branch) {
        return Place::At(i);
    }
    if branch_exists(project, branch) {
        Place::Branch(branch.to_string())
    } else {
        Place::Gone
    }
}

fn branch_exists(project: &Path, branch: &str) -> bool {
    let commit = format!("refs/heads/{branch}^{{commit}}");
    git(project, &["rev-parse", "--verify", "--quiet", &commit]).is_some()
}

/// The listed worktree that has `branch` checked out.
fn checked_out(entries: &[WorktreeEntry], branch: &str) -> Option<usize> {
    entries
        .iter()
        .position(|e| !e.bare && e.branch.as_deref() == Some(branch))
}

/// The reserved branch when the reservation's worktree has something else checked out. Its work
/// is in the worktree that has it checked out, else in the branch's commits and stash entries.
fn other_branch<'a>(entry: &WorktreeEntry, held: &'a Reservation) -> Option<&'a str> {
    let branch = held.branch.as_deref()?;
    let branch = branch.strip_prefix("refs/heads/").unwrap_or(branch);
    (entry.branch.as_deref() != Some(branch)).then_some(branch)
}

fn add_once(why: &mut Vec<String>, label: &str) {
    if !why.iter().any(|w| w == label) {
        why.push(label.to_string());
    }
}

fn recorded(held: &Reservation) -> String {
    format!(
        "its worktree {} or branch {}",
        held.worktree.as_deref().unwrap_or("(none)"),
        held.branch.as_deref().unwrap_or("(none)")
    )
}

/// The unlanded commits and the stash entries of a branch checked out nowhere.
fn check_branch(
    project: &Path,
    branch: &str,
    stashes: Option<&[String]>,
    tip: Option<&str>,
    findings: &mut Vec<String>,
    unknowns: &mut Vec<String>,
) -> (Option<u64>, Option<u64>) {
    let commits = tip.and_then(|t| unlanded(project, t, &format!("refs/heads/{branch}")));
    let stash = stashes_on(stashes, branch);
    let counts = [("unlanded commit", commits), ("stash entry", stash)];
    tally(&format!("branch {branch}"), &counts, findings, unknowns);
    (commits, stash)
}

/// What keeps a reservation of an unregistered holder from being set aside: the first unsaved
/// work at its worktree or branch, or why that cannot be checked.
fn left_at(
    project: &Path,
    entries: &[WorktreeEntry],
    held: &Reservation,
    stashes: Option<&[String]>,
    tip: Option<&str>,
) -> Option<String> {
    let (mut f, mut u) = (Vec::new(), Vec::new());
    match place_of(project, entries, held) {
        Place::At(i) => {
            let basis = Basis::Tip(tip);
            check_worktree(
                &entries[i],
                Vec::new(),
                stashes,
                false,
                basis,
                &mut f,
                &mut u,
            );
            if let Some(b) = other_branch(&entries[i], held) {
                match checked_out(entries, b) {
                    // Uncommitted files of the reserved branch are in that worktree.
                    Some(j) => {
                        let basis = Basis::Tip(tip);
                        let at = &entries[j];
                        check_worktree(at, Vec::new(), stashes, false, basis, &mut f, &mut u);
                    }
                    None if branch_exists(project, b) => {
                        check_branch(project, b, stashes, tip, &mut f, &mut u);
                    }
                    None => u.push(format!("its reserved branch {b} does not exist")),
                }
            }
        }
        Place::Branch(b) => {
            check_branch(project, &b, stashes, tip, &mut f, &mut u);
        }
        Place::Gone => u.push(format!("{} could not be found", recorded(held))),
    }
    f.into_iter().chain(u).next()
}

/// The NeXT-Flow reading (SPEC-20261213-lane-reset-ledger): the lane's sessions from the
/// registry, its cards from the ledger's reservations, its worktrees from both, and commits
/// counted against the integration tip. `root` is the checkout whose profile names the flow.
fn check_local(
    project: &Path,
    root: &Path,
    lane: &str,
    obs: &Observations,
    now: i64,
    extras: &Extras,
    entries: &[WorktreeEntry],
) -> Value {
    let (mut findings, mut unknowns) = (Vec::new(), Vec::new());
    let (mut worktrees, mut unattributed) = (Vec::new(), Vec::new());

    let registry = crate::lane_registry::session_entries(project);
    if let Err(why) = &registry {
        unknowns.push(why.clone());
    }
    let registered = registry.as_deref().unwrap_or_default();
    // Every session the registry has had under the lane's name.
    let sessions: BTreeSet<&str> = registered
        .iter()
        .filter(|e| e.name == lane)
        .flat_map(session_ids)
        .collect();
    if registry.is_ok() && sessions.is_empty() {
        unknowns.push(format!(
            "the session registry names no session of lane {lane}"
        ));
    }

    let (cwd, cwd_at) = session_folder(obs, entries);
    let cwd_real = cwd_at.map(real);
    let cards = open_ledger(root).and_then(|ledger| {
        lane_cards(
            ledger.conn(),
            lane,
            registered,
            &sessions,
            cwd_real.as_deref(),
        )
        .map_err(|e| format!("the card ledger cannot be read: {e}"))
    });
    let tip = integration_tip(root);
    if let Err(why) = &tip {
        unknowns.push(format!("the integration tip cannot be read: {why}"));
    }
    let tip_sha = tip.as_ref().ok().map(|(_, sha)| sha.as_str());
    let stashes = stash_counts(project);
    if stashes.is_none() {
        unknowns.push("git stash list unavailable".into());
    }
    let (mut unsaved_found, mut unsaved_unread) = (false, stashes.is_none() || tip.is_err());

    let claims = match &cards {
        Err(why) => {
            unknowns.push(why.clone());
            Value::Null
        }
        Ok(cards) => {
            for (card, _) in &cards.open {
                if !card.waits() && card.resume_note.is_none() {
                    findings.push(format!(
                        "open card {} (generation {}) has no resume note: write a card note from the lane's session whose first line starts with `moai-resume:` or `LANE-BLOCKED`",
                        card.card, card.generation
                    ));
                }
            }
            json!({"source": "ledger", "items": cards.open.iter().map(|(c, _)| c).collect::<Vec<_>>()})
        }
    };

    // Why each listed worktree, and each branch checked out nowhere, is the lane's.
    let mut why: Vec<Vec<String>> = vec![Vec::new(); entries.len()];
    let mut branches: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Ok(cards) = &cards {
        let open = cards.open.iter().map(|(_, held)| (held, ""));
        let past = cards.past.iter().map(|held| (held, "past "));
        for (held, was) in open.chain(past) {
            let label = format!("{was}card C-{}", held.card_id);
            match place_of(project, entries, held) {
                Place::At(i) => {
                    if let Some(b) = other_branch(&entries[i], held) {
                        match checked_out(entries, b) {
                            // The reserved branch's work is in that worktree.
                            Some(j) => add_once(&mut why[j], &label),
                            None if branch_exists(project, b) => {
                                let of_branch = branches.entry(b.to_string()).or_default();
                                of_branch.push(label.clone());
                            }
                            None if was.is_empty() => {
                                unsaved_unread = true;
                                unknowns.push(format!(
                                    "{label}: its reserved branch {b} does not exist"
                                ));
                            }
                            None => {}
                        }
                    }
                    add_once(&mut why[i], &label);
                }
                Place::Branch(b) => branches.entry(b).or_default().push(label),
                // A card let go may name a place long gone; an open one must be found.
                Place::Gone if was.is_empty() => {
                    unsaved_unread = true;
                    unknowns.push(format!("{label}: {} could not be found", recorded(held)));
                }
                Place::Gone => {}
            }
        }
    }
    for (i, entry) in entries.iter().enumerate().filter(|(_, e)| !e.bare) {
        if cwd_at == Some(entry.path.as_path()) {
            why[i].push("session_cwd".into());
        }
        let at = real(&entry.path);
        if registered
            .iter()
            .filter(|e| e.name == lane)
            .filter_map(|e| e.worktree.as_deref())
            .any(|w| real(Path::new(w)) == at)
        {
            why[i].push("registry worktree".into());
        }
        named_for(entry, lane, &mut why[i]);
    }
    let primary = entries
        .first()
        .filter(|e| !e.bare)
        .map(|e| e.path.as_path());
    for (entry, why) in entries.iter().zip(why).filter(|(_, why)| !why.is_empty()) {
        // The primary checkout is shared: neither the session folder nor the folder the
        // session registered from makes its changes the lane's.
        let attributed = !(primary == Some(entry.path.as_path())
            && why
                .iter()
                .all(|w| w == "session_cwd" || w == "registry worktree"));
        let (mut f, mut u) = (Vec::new(), Vec::new());
        worktrees.push(check_worktree(
            entry,
            why,
            stashes.as_deref(),
            attributed,
            Basis::Tip(tip_sha),
            &mut f,
            &mut u,
        ));
        if attributed {
            unsaved_found |= !f.is_empty();
            unsaved_unread |= !u.is_empty();
            findings.extend(f);
            unknowns.extend(u);
        } else {
            unattributed.extend(f.into_iter().chain(u));
        }
    }
    for (branch, why) in branches {
        let (mut f, mut u) = (Vec::new(), Vec::new());
        let (commits, stash) = check_branch(
            project,
            &branch,
            stashes.as_deref(),
            tip_sha,
            &mut f,
            &mut u,
        );
        worktrees.push(json!({
            "attributed": true, "path": null, "branch": branch, "head": null,
            "matched_by": why, "uncommitted": null, "unlanded": commits, "stash": stash,
        }));
        unsaved_found |= !f.is_empty();
        unsaved_unread |= !u.is_empty();
        findings.extend(f);
        unknowns.extend(u);
    }
    outside_every_worktree(cwd.as_deref(), cwd_at, &mut unknowns);

    // A card of a session nobody registered may be the lane's after all.
    let mut partial = false;
    if let (Ok(cards), true) = (&cards, registry.is_ok()) {
        for (held, active) in &cards.orphans {
            let who = format!(
                "card C-{} is held by a session no registry entry names",
                held.card_id
            );
            let left = if *active && !reservation::lease_ended(held.lease_until, now) {
                Some("its lease runs".into())
            } else {
                left_at(project, entries, held, stashes.as_deref(), tip_sha)
            };
            match left {
                Some(what) => {
                    partial = true;
                    unknowns.push(format!("{who}: {what}"));
                }
                None => unattributed.push(format!("{who}: nothing of it is unsaved")),
            }
        }
    }

    let (screen, jobs) = check_screen(obs, now, &mut findings, &mut unknowns);
    let open: Option<Vec<OpenCard>> = match &cards {
        Ok(c) if !sessions.is_empty() => {
            Some(c.open.iter().map(|(card, _)| card.clone()).collect())
        }
        _ => None,
    };
    let lane_state = crate::lane_state::classify_cards(&CardFacts {
        cards: open.as_deref(),
        partial,
        unsaved: (!unsaved_unread).then_some(unsaved_found),
        background_jobs: jobs,
        session_live: extras.session_live,
    });
    let basis = tip
        .ok()
        .map(|(name, sha)| format!("commits not in {name} at {sha}; no fetch"));
    let mut out = json!({
        "flow": "next-flow",
        "lane": lane,
        "verdict": verdict_of(&findings, &unknowns),
        "lane_state": lane_state,
        "findings": findings,
        "unknowns": unknowns,
        "unattributed": unattributed,
        "worktrees": worktrees,
        "claims": claims,
        "session_cwd": obs.session_cwd.as_ref().map(|c| json!({"source": c.source, "path": c.path})),
        "screen": screen,
        "unlanded_basis": basis,
    });
    if obs.claims.is_some() {
        out["claims_observation_ignored"] = json!(true);
    }
    out
}

/// The GitHub-flow reading: the claims are the observation's, and a commit is saved once a
/// remote-tracking ref holds it.
fn check_github(
    project: &Path,
    lane: &str,
    obs: &Observations,
    now: i64,
    claims_note: Option<&str>,
    extras: &Extras,
    entries: &[WorktreeEntry],
) -> Value {
    let (mut findings, mut unknowns) = (Vec::new(), Vec::new());

    // (4) every open claim has a resume note.
    let claimed: BTreeSet<u64> = obs
        .claims
        .as_ref()
        .map(|c| c.items.iter().map(|i| i.issue).collect())
        .unwrap_or_default();
    let claims = match &obs.claims {
        None => {
            unknowns.push(match claims_note {
                Some(why) => format!("claims could not be read from GitHub: {why}"),
                None => "no claims observation: open claims and resume notes unchecked".into(),
            });
            Value::Null
        }
        Some(c) => {
            if let Some(why) = claims_note {
                unknowns.push(format!("claims read only in part: {why}"));
            }
            for i in c.items.iter().filter(|i| i.resume_note.is_none()) {
                findings.push(format!(
                    "open claim #{} (comment {}) has no resume note",
                    i.issue, i.claim_comment
                ));
            }
            json!({
                "source": c.source,
                "items": c.items.iter().map(|i| json!({
                    "issue": i.issue,
                    "claim_comment": i.claim_comment,
                    "resume_note": i.resume_note,
                })).collect::<Vec<_>>(),
            })
        }
    };

    // (1) the lane's worktrees, (2) their uncommitted, unpushed and stashed work.
    let (cwd, cwd_worktree) = session_folder(obs, entries);
    if obs.session_cwd.is_none() {
        unknowns.push("no session_cwd observation: the session's own folder unchecked".into());
    }
    let stashes = stash_counts(project);
    if stashes.is_none() {
        unknowns.push("git stash list unavailable".into());
    }
    // For the lane's state: unsaved work in the lane's own worktrees, `None` when a check
    // of one of them could not run.
    let (mut unsaved_found, mut unsaved_unread) = (false, stashes.is_none());
    // The primary checkout is shared: lanes start there and work in linked worktrees, so its
    // changes belong to the person and the leader, not to a lane whose only tie to it is the
    // session folder (leader's first use, #2669 comment 6851881955). Its counts are reported
    // under `unattributed` and do not decide the verdict.
    // Only a non-bare first entry is a primary checkout; a bare repository has none, and its
    // first linked worktree is a lane's like any other (Codex review on PR #2715).
    let primary = entries
        .first()
        .filter(|e| !e.bare)
        .map(|e| e.path.as_path());
    let mut worktrees = Vec::new();
    let mut unattributed = Vec::new();
    for entry in entries.iter().filter(|e| !e.bare) {
        let why = matched_by(entry, lane, &claimed, cwd_worktree);
        if why.is_empty() {
            continue;
        }
        let only_cwd = why.iter().all(|w| w == "session_cwd");
        let attributed = !(only_cwd && primary == Some(entry.path.as_path()));
        let (mut f, mut u) = (Vec::new(), Vec::new());
        worktrees.push(check_worktree(
            entry,
            why,
            stashes.as_deref(),
            attributed,
            Basis::Remotes,
            &mut f,
            &mut u,
        ));
        if attributed {
            unsaved_found |= !f.is_empty();
            unsaved_unread |= !u.is_empty();
            findings.extend(f);
            unknowns.extend(u);
        } else {
            unattributed.extend(f.into_iter().chain(u));
        }
    }
    outside_every_worktree(cwd.as_deref(), cwd_worktree, &mut unknowns);
    for n in &claimed {
        let has = entries
            .iter()
            .any(|e| e.branch.as_deref().and_then(branch_issue) == Some(*n));
        if !has {
            unknowns.push(format!(
                "open claim #{n} has no local `issue/{n}-…` worktree to check"
            ));
        }
    }

    // (3) background jobs on the lane's screen.
    let (screen, fresh_jobs) = check_screen(obs, now, &mut findings, &mut unknowns);
    let verdict = verdict_of(&findings, &unknowns);
    let open_claims: Option<Vec<OpenClaim>> = obs.claims.as_ref().map(|c| c.items.clone());
    let lane_state = crate::lane_state::classify(&crate::lane_state::Facts {
        claims: open_claims.as_deref(),
        claims_partial: obs.claims.is_some() && claims_note.is_some(),
        open_prs: extras.open_prs.as_deref(),
        prs_partial: extras.prs_partial,
        unsaved: if unsaved_unread {
            None
        } else {
            Some(unsaved_found)
        },
        background_jobs: fresh_jobs,
        session_live: extras.session_live,
    });
    json!({
        "lane": lane,
        "verdict": verdict,
        "lane_state": lane_state,
        "findings": findings,
        "unknowns": unknowns,
        "unattributed": unattributed,
        "worktrees": worktrees,
        "claims": claims,
        "session_cwd": obs.session_cwd.as_ref().map(|c| json!({"source": c.source, "path": c.path})),
        "screen": screen,
        "unpushed_basis": "local remote-tracking refs; no fetch",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lane_names_match_as_whole_tokens() {
        assert!(name_carries_lane("agent-26-audit-2237", "agent-26"));
        assert!(name_carries_lane("audit-2491-agent-28", "agent-28"));
        assert!(name_carries_lane("agent-27", "agent-27"));
        assert!(!name_carries_lane("agent-26-audit-2237", "agent-2"));
        assert!(!name_carries_lane("xagent-27", "agent-27"));
        assert!(!name_carries_lane("2669-lane-safe-to-reset", "agent-27"));
        // The fleet also drops the dash (audit FAIL 6850218012 on PR #2689).
        assert!(name_carries_lane("2636-adapters-agent22", "agent-22"));
        assert!(name_carries_lane(
            "issue/2670-worktreeinclude-secrets-agent22",
            "agent-22"
        ));
        assert!(name_carries_lane("audit-2486-agent29", "agent-29"));
        assert!(!name_carries_lane("2636-adapters-agent220", "agent-22"));
        assert!(!name_carries_lane("2636-adapters-agent2", "agent-22"));
    }

    #[test]
    fn branch_numbers_need_the_issue_prefix_and_a_dash() {
        assert_eq!(branch_issue("issue/2669-lane-safe"), Some(2669));
        assert_eq!(branch_issue("issue/2669"), None);
        assert_eq!(branch_issue("feature/2669-x"), None);
        assert_eq!(branch_issue("issue/x-1"), None);
    }

    #[test]
    fn lane_name_limits() {
        assert!(valid_lane(&"a".repeat(64)));
        assert!(!valid_lane(&"a".repeat(65)));
        assert!(!valid_lane(""));
        assert!(!valid_lane("agent 27"));
        assert!(!valid_lane("../x"));
    }

    // --- #3015 C1: the tool reads the lane's claims itself ---------------------------------

    use crate::forge::transport::{HttpRequest, HttpResponse, Transport};
    use std::cell::RefCell;

    fn cc(id: u64, author: &str, body: &str) -> ClaimComment {
        ClaimComment {
            id,
            author: author.into(),
            body: body.into(),
        }
    }

    fn claim(id: u64, author: &str, lane: &str) -> ClaimComment {
        cc(
            id,
            author,
            &format!("moai-claim: session={lane} epoch=1 lease_until=2026-11-15T08:00:00Z"),
        )
    }

    fn note(id: u64, author: &str, lane: &str, issue: u64, claim: u64) -> ClaimComment {
        cc(
            id,
            author,
            &format!(
                "moai-resume: lane={lane} issue={issue} claim={claim} lease_until=2026-11-15T08:00:00Z \
branch=issue/{issue}-x head=0123456789abcdef0123456789abcdef01234567 uncommitted=0\nnext: push"
            ),
        )
    }

    fn thread(issue: u64, comments: Vec<ClaimComment>) -> IssueComments {
        IssueComments { issue, comments }
    }

    #[test]
    fn an_open_claim_with_its_resume_note_is_read_from_the_thread() {
        let t = thread(
            7,
            vec![
                claim(6000070, "Bot", "agent-9"),
                note(6000071, "Bot", "agent-9", 7, 6000070),
            ],
        );
        let items = claims_from_threads("agent-9", &[t]);
        assert_eq!(items.len(), 1);
        assert_eq!(
            (items[0].issue, items[0].claim_comment, items[0].resume_note),
            (7, 6000070, Some(6000071))
        );
    }

    #[test]
    fn a_released_or_handed_off_claim_is_not_open() {
        let released = thread(
            7,
            vec![
                claim(6000070, "Bot", "agent-9"),
                cc(6000072, "Bot", "moai-claim-release: comment=6000070"),
            ],
        );
        let handed = thread(
            8,
            vec![
                claim(6000080, "Bot", "agent-9"),
                cc(
                    6000082,
                    "Bot",
                    "moai-claim-handoff: comment=6000080 to=agent-3",
                ),
            ],
        );
        assert!(claims_from_threads("agent-9", &[released, handed]).is_empty());
    }

    /// #3015 C7c: `lane-safe-to-reset` and `claim-verify` read a release or handoff line by
    /// one rule: it closes an earlier claim comment of the thread, and only that.
    #[test]
    fn a_line_that_names_no_earlier_claim_leaves_the_claim_open_as_claim_verify_reads_it() {
        use crate::claim_verify::{evaluate, IssueComment, Verifier};
        let before_lease = crate::forge::policy::parse_utc("2026-11-15T07:00:00Z").unwrap();
        for stray in [
            "moai-claim-release: comment=6000099",
            "moai-claim-handoff: comment=6000099 to=agent-3 by=leader",
            "moai-claim-release: comment=6000072",
        ] {
            let comments = vec![claim(6000070, "Bot", "agent-9"), cc(6000072, "Bot", stray)];
            let items = claims_from_threads("agent-9", &[thread(7, comments.clone())]);
            assert_eq!(items.len(), 1, "{stray}");
            let verdict = evaluate(
                &comments
                    .iter()
                    .map(|c| IssueComment {
                        id: c.id as i64,
                        author: c.author.clone(),
                        body: c.body.clone(),
                    })
                    .collect::<Vec<_>>(),
                &Verifier {
                    session: "agent-9",
                    comment_id: Some(6000070),
                    allowed_authors: &[],
                    now: before_lease,
                },
            );
            assert_eq!(verdict["status"], "owner", "{stray}: {verdict}");
        }
    }

    #[test]
    fn another_lanes_claim_is_not_this_lanes() {
        let t = thread(7, vec![claim(6000070, "Bot", "agent-90")]);
        assert!(claims_from_threads("agent-9", &[t]).is_empty());
    }

    #[test]
    fn a_resume_note_must_name_this_lane_and_this_claim_and_come_from_the_claim_author() {
        let wrong_claim = thread(
            1,
            vec![
                claim(6000010, "Bot", "agent-9"),
                note(6000011, "Bot", "agent-9", 1, 6000099),
            ],
        );
        let wrong_lane = thread(
            2,
            vec![
                claim(6000020, "Bot", "agent-9"),
                note(6000021, "Bot", "agent-3", 2, 6000020),
            ],
        );
        let wrong_author = thread(
            3,
            vec![
                claim(6000030, "Bot", "agent-9"),
                note(6000031, "Other", "agent-9", 3, 6000030),
            ],
        );
        let plain_text = thread(
            4,
            vec![
                claim(6000040, "Bot", "agent-9"),
                cc(6000041, "Bot", "resume note - see claim"),
            ],
        );
        // A note copied from another Issue's thread names that Issue, not this one.
        let wrong_issue = thread(
            5,
            vec![
                claim(6000050, "Bot", "agent-9"),
                note(6000051, "Bot", "agent-9", 6, 6000050),
            ],
        );
        let items = claims_from_threads(
            "agent-9",
            &[
                wrong_claim,
                wrong_lane,
                wrong_author,
                plain_text,
                wrong_issue,
            ],
        );
        assert_eq!(items.len(), 5);
        assert!(items.iter().all(|i| i.resume_note.is_none()), "{items:?}");
    }

    #[test]
    fn the_newest_matching_resume_note_wins() {
        let t = thread(
            7,
            vec![
                claim(6000070, "Bot", "agent-9"),
                note(6000071, "Bot", "agent-9", 7, 6000070),
                note(6000075, "Bot", "agent-9", 7, 6000070),
            ],
        );
        assert_eq!(
            claims_from_threads("agent-9", &[t])[0].resume_note,
            Some(6000075)
        );
    }

    /// Answers GETs from a list of (url prefix, status, body); keeps what was sent.
    struct Fake {
        answers: Vec<(String, u16, serde_json::Value)>,
        sent: RefCell<Vec<(String, String)>>,
    }

    impl Transport for Fake {
        fn send(&self, req: &HttpRequest) -> std::result::Result<HttpResponse, String> {
            self.sent
                .borrow_mut()
                .push((req.method.clone(), req.url.clone()));
            let (_, status, body) = self
                .answers
                .iter()
                .find(|(prefix, _, _)| req.url.starts_with(prefix.as_str()))
                .ok_or_else(|| format!("unexpected request {} {}", req.method, req.url))?;
            Ok(HttpResponse::new(*status).with_body(body.clone()))
        }
    }

    struct Clock0;
    impl crate::forge::policy::Clock for Clock0 {
        fn now(&self) -> i64 {
            0
        }
        fn sleep(&self, _: u64) {}
    }

    const API: &str = "https://api.github.com/repos/acme/widgets";

    fn raw(id: u64, author: &str, body: &str) -> serde_json::Value {
        json!({"id": id, "user": {"login": author}, "author_association": "MEMBER", "body": body})
    }

    fn raw_outsider(id: u64, author: &str, body: &str) -> serde_json::Value {
        json!({"id": id, "user": {"login": author}, "author_association": "NONE", "body": body})
    }

    fn search(numbers: &[u64], total: u64, incomplete: bool) -> (String, u16, serde_json::Value) {
        (
            "https://api.github.com/search/issues?q=".into(),
            200,
            json!({"total_count": total, "incomplete_results": incomplete,
                   "items": numbers.iter().map(|n| json!({"number": n})).collect::<Vec<_>>()}),
        )
    }

    fn comments(n: u64, list: Vec<serde_json::Value>) -> (String, u16, serde_json::Value) {
        (
            format!("{API}/issues/{n}/comments?per_page=100"),
            200,
            json!(list),
        )
    }

    #[test]
    fn claims_are_read_by_one_search_and_one_comment_read_per_thread_with_gets_only() {
        let fake = Fake {
            answers: vec![
                search(&[7], 1, false),
                comments(
                    7,
                    vec![
                        raw(6000070, "Bot", "moai-claim: session=agent-9 epoch=1 lease_until=2026-11-15T08:00:00Z"),
                        raw(6000071, "Bot", "moai-resume: lane=agent-9 issue=7 claim=6000070 lease_until=2026-11-15T08:00:00Z branch=issue/7-x head=0123456789abcdef0123456789abcdef01234567 uncommitted=0\nnext: push"),
                    ],
                ),
            ],
            sent: RefCell::new(Vec::new()),
        };
        let got = read_claims("acme", "widgets", "agent-9", &[], &fake, &Clock0).unwrap();
        assert_eq!(got.partial, None);
        assert_eq!(got.claims.source, "github:search+issue-comments");
        assert_eq!(got.claims.items.len(), 1);
        assert_eq!(got.claims.items[0].resume_note, Some(6000071));
        let sent = fake.sent.borrow();
        assert!(sent.iter().all(|(m, _)| m == "GET"), "{sent:?}");
        assert_eq!(sent.len(), 2, "{sent:?}");
        // The search names the repository, the open state and the lane's session token.
        // The whole encoded query (audit #3023 N6): open threads, comments, the lane's token.
        assert_eq!(
            sent[0].1,
            "https://api.github.com/search/issues?q=repo%3Aacme%2Fwidgets%20is%3Aissue%20is%3Aopen%20in%3Acomments%20%22session%3Dagent-9%22&per_page=30"
        );
        assert_eq!(sent[1].1, format!("{API}/issues/7/comments?per_page=100"));
    }

    #[test]
    fn a_claim_line_from_a_non_member_is_no_claim_and_is_reported() {
        // Issue #3052: the same claim line, written by someone who is no member, opens nothing.
        let claim = "moai-claim: session=agent-9 epoch=1 lease_until=2026-11-15T08:00:00Z";
        let fake = Fake {
            answers: vec![
                search(&[7], 1, false),
                comments(7, vec![raw_outsider(6000070, "Stranger", claim)]),
            ],
            sent: RefCell::new(Vec::new()),
        };
        let got = read_claims("acme", "widgets", "agent-9", &[], &fake, &Clock0).unwrap();
        assert!(got.claims.items.is_empty(), "{:?}", got.claims.items);
        let out = got.ignored.to_json();
        assert_eq!(out["count"], 1, "{out}");
        assert_eq!(out["items"][0]["comment_id"], 6000070, "{out}");
        // The same line from a member is a claim.
        let fake = Fake {
            answers: vec![
                search(&[7], 1, false),
                comments(7, vec![raw(6000070, "Bot", claim)]),
            ],
            sent: RefCell::new(Vec::new()),
        };
        let got = read_claims("acme", "widgets", "agent-9", &[], &fake, &Clock0).unwrap();
        assert_eq!(got.claims.items.len(), 1);
        assert!(got.ignored.is_empty());
    }

    #[test]
    fn a_thread_the_search_missed_is_read_when_a_local_branch_names_it() {
        // GitHub's search index lags: a fresh claim may be missing from it.
        let fake = Fake {
            answers: vec![
                search(&[], 0, false),
                comments(
                    9,
                    vec![raw(
                        6000090,
                        "Bot",
                        "moai-claim: session=agent-9 epoch=1 lease_until=2026-11-15T08:00:00Z",
                    )],
                ),
            ],
            sent: RefCell::new(Vec::new()),
        };
        let got = read_claims("acme", "widgets", "agent-9", &[9], &fake, &Clock0).unwrap();
        assert_eq!(got.claims.items.len(), 1);
        assert_eq!(got.claims.items[0].issue, 9);
        assert_eq!(got.claims.items[0].resume_note, None);
    }

    #[test]
    fn a_search_that_does_not_show_everything_is_reported_as_partial() {
        let full = Fake {
            answers: vec![search(&[7], 31, false), comments(7, vec![])],
            sent: RefCell::new(Vec::new()),
        };
        let got = read_claims("acme", "widgets", "agent-9", &[], &full, &Clock0).unwrap();
        assert!(
            got.partial.as_deref().unwrap().contains("31"),
            "{:?}",
            got.partial
        );
        let lagging = Fake {
            answers: vec![search(&[7], 1, true), comments(7, vec![])],
            sent: RefCell::new(Vec::new()),
        };
        let got = read_claims("acme", "widgets", "agent-9", &[], &lagging, &Clock0).unwrap();
        assert!(got.partial.is_some());
        // Exactly the page size is not partial.
        let exact = Fake {
            answers: vec![search(&[7], 1, false), comments(7, vec![])],
            sent: RefCell::new(Vec::new()),
        };
        let got = read_claims("acme", "widgets", "agent-9", &[], &exact, &Clock0).unwrap();
        assert_eq!(got.partial, None);
    }

    #[test]
    fn a_read_that_fails_is_an_error_with_the_reason() {
        let down = Fake {
            answers: vec![(
                "https://api.github.com/search/issues?q=".into(),
                403,
                json!({"message": "rate limit"}),
            )],
            sent: RefCell::new(Vec::new()),
        };
        let err = read_claims("acme", "widgets", "agent-9", &[], &down, &Clock0)
            .map(|_| ())
            .unwrap_err();
        assert!(err.contains("search"), "{err}");
        let no_comments = Fake {
            answers: vec![
                search(&[7], 1, false),
                (
                    format!("{API}/issues/7/comments?per_page=100"),
                    500,
                    json!({}),
                ),
            ],
            sent: RefCell::new(Vec::new()),
        };
        let err = read_claims("acme", "widgets", "agent-9", &[], &no_comments, &Clock0)
            .map(|_| ())
            .unwrap_err();
        assert!(err.contains("#7"), "{err}");
    }

    fn search_body(count: usize, total: Option<u64>) -> (String, u16, serde_json::Value) {
        let mut body = json!({"incomplete_results": false,
            "items": (1..=count as u64).map(|n| json!({"number": n})).collect::<Vec<_>>()});
        if let Some(t) = total {
            body["total_count"] = json!(t);
        }
        ("https://api.github.com/search/issues?q=".into(), 200, body)
    }

    /// Audit #3023 B2: a full search page is partial unless its total says it was all there.
    #[test]
    fn a_full_search_page_is_partial_unless_the_total_says_otherwise() {
        let any_comments = || (format!("{API}/issues/"), 200, json!([]));
        for (count, total, partial) in [
            (30, Some(30), false),
            (30, Some(31), true),
            (30, None, true),
            (29, None, false),
            (29, Some(29), false),
            (0, None, false),
        ] {
            let fake = Fake {
                answers: vec![search_body(count, total), any_comments()],
                sent: RefCell::new(Vec::new()),
            };
            let got = read_claims("acme", "widgets", "agent-9", &[], &fake, &Clock0).unwrap();
            assert_eq!(
                got.partial.is_some(),
                partial,
                "{count} threads, total {total:?}: {:?}",
                got.partial
            );
        }
    }

    /// Answers the search with thread 7 and thread 7's comments in `pages` pages chained by
    /// `Link`; `last_link` is the `Link` the last page carries (none when the chain ends).
    struct Chain {
        pages: u32,
        last_link: Option<&'static str>,
        body: Option<serde_json::Value>,
    }

    impl Transport for Chain {
        fn send(&self, req: &HttpRequest) -> std::result::Result<HttpResponse, String> {
            if req
                .url
                .starts_with("https://api.github.com/search/issues?q=")
            {
                return Ok(HttpResponse::new(200).with_body(
                    json!({"total_count": 1, "incomplete_results": false, "items": [{"number": 7}]}),
                ));
            }
            let base = format!("{API}/issues/7/comments?per_page=100");
            let page: u32 = req
                .url
                .strip_prefix(&format!("{base}&page="))
                .map_or(1, |p| p.parse().unwrap());
            let mut resp = HttpResponse::new(200);
            resp.body = Some(self.body.clone().unwrap_or_else(|| json!([])));
            if page < self.pages {
                resp =
                    resp.with_header("link", format!("<{base}&page={}>; rel=\"next\"", page + 1));
            } else if let Some(link) = self.last_link {
                resp = resp.with_header("link", link);
            }
            Ok(resp)
        }
    }

    /// Audit #3023 B2: fifty comment pages are read; a fifty-first that is still asked for is a
    /// read that failed, never a quiet "no claim".
    #[test]
    fn the_comment_page_limit_is_fifty() {
        let ok = Chain {
            pages: 50,
            last_link: None,
            body: None,
        };
        assert!(read_claims("acme", "widgets", "agent-9", &[], &ok, &Clock0).is_ok());
        let over = Chain {
            pages: 51,
            last_link: None,
            body: None,
        };
        let err = read_claims("acme", "widgets", "agent-9", &[], &over, &Clock0)
            .map(|_| ())
            .unwrap_err();
        assert!(err.contains("#7") && err.contains("limit"), "{err}");
    }

    /// Audit #3023 B1: an answer that is no list, or a next page that cannot be followed, is
    /// a read that did not reach the end.
    #[test]
    fn comments_that_were_not_read_to_the_end_are_an_error_not_no_claim() {
        let object = Chain {
            pages: 1,
            last_link: None,
            body: Some(json!({"message": "weird object"})),
        };
        let unfollowable = Chain {
            pages: 1,
            last_link: Some("garbage; rel=\"next\""),
            body: None,
        };
        let no_body = Fake {
            answers: vec![
                search(&[7], 1, false),
                // 200 with no JSON body at all (a truncated answer).
                (
                    format!("{API}/issues/7/comments?per_page=100"),
                    200,
                    json!(null),
                ),
            ],
            sent: RefCell::new(Vec::new()),
        };
        for (what, result) in [
            (
                "an object",
                read_claims("acme", "widgets", "agent-9", &[], &object, &Clock0),
            ),
            (
                "an unfollowable next link",
                read_claims("acme", "widgets", "agent-9", &[], &unfollowable, &Clock0),
            ),
            (
                "a null body",
                read_claims("acme", "widgets", "agent-9", &[], &no_body, &Clock0),
            ),
        ] {
            let err = result.map(|_| ()).unwrap_err();
            assert!(
                err.contains("#7") && err.contains("to the end"),
                "{what}: {err}"
            );
        }
    }

    /// Audit #3023 N3: a lane name or a repository that would change the search or the URL is
    /// refused before any request.
    #[test]
    fn a_name_that_would_change_the_request_is_refused_before_it_is_sent() {
        let fake = Fake {
            answers: vec![search(&[], 0, false)],
            sent: RefCell::new(Vec::new()),
        };
        for lane in ["x\" repo:evil/other \"y", "a b", "", "a/b"] {
            assert!(
                read_claims("acme", "widgets", lane, &[], &fake, &Clock0).is_err(),
                "{lane:?}"
            );
        }
        for (owner, repo) in [
            ("acme", "widgets?x=1#"),
            ("acme", ".."),
            ("", "w"),
            ("a b", "w"),
        ] {
            assert!(
                read_claims(owner, repo, "agent-9", &[], &fake, &Clock0).is_err(),
                "{owner}/{repo}"
            );
        }
        assert!(fake.sent.borrow().is_empty(), "{:?}", fake.sent.borrow());
    }

    #[test]
    fn the_search_text_is_percent_encoded() {
        assert_eq!(
            encode_query("repo:a/b is:open \"session=x\""),
            "repo%3Aa%2Fb%20is%3Aopen%20%22session%3Dx%22"
        );
        assert_eq!(encode_query("A-z_0.9~"), "A-z_0.9~");
    }

    #[test]
    fn the_documented_example_parses_and_wrong_shapes_name_the_schema() {
        let ok: Observations = serde_json::from_str(OBSERVATIONS_EXAMPLE).unwrap();
        assert_eq!(ok.schema_version, 1);
        assert!(ok.claims.is_some() && ok.session_cwd.is_some() && ok.screen.is_some());
        let msg = parse_observations(r#"{"schema_version":1,"screen":{"source":"x","observed_at":"2026-11-15T00:00:00Z","background_jobs":[]}}"#)
            .map(|_| ())
            .unwrap_err();
        assert!(msg.starts_with("invalid observations:"), "{msg}");
        assert!(msg.contains("screen.background_jobs: a number"), "{msg}");
        assert!(msg.contains(OBSERVATIONS_TYPES), "{msg}");
        assert!(msg.contains(OBSERVATIONS_EXAMPLE), "{msg}");
        // A well-formed file passes through unchanged.
        assert!(parse_observations(OBSERVATIONS_EXAMPLE).is_ok());
    }

    /// The command's `--help` text is its doc comment, copied by `build.rs`; the example and
    /// the field types it shows must be the ones the error text shows.
    #[test]
    fn the_help_text_of_the_command_carries_the_example_and_the_types() {
        let source = include_str!("ops/lane_safe_to_reset.rs");
        assert!(source.contains(&format!("/// {OBSERVATIONS_EXAMPLE}\n")));
        assert!(source.contains(&format!("/// Observations file: {OBSERVATIONS_TYPES}\n")));
    }

    #[test]
    fn local_worktrees_of_the_lane_name_the_issues_to_read() {
        let list = "worktree /r\nHEAD aaaa\nbranch refs/heads/main\n\n\
worktree /r/wt/agent-9-card\nHEAD bbbb\nbranch refs/heads/issue/7-card\n\n\
worktree /r/wt/other\nHEAD cccc\nbranch refs/heads/issue/8-other\n\n\
worktree /r/wt/x\nHEAD dddd\nbranch refs/heads/issue/9-card-agent9\n";
        assert_eq!(lane_branch_issues(list, "agent-9"), vec![7, 9]);
    }
}
