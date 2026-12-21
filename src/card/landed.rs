//! What the project's git and the ledger together say about a card whose change already landed
//! (SPEC-20261121-card-finish). `card next` uses [`find`] and [`take_landed`] to stop offering a
//! `ready` card that already landed; `card finish` uses [`integration_branch`], [`tip_of`] and
//! [`contained`] to prove a landing head.
//!
//! A proof names the card. Three are accepted, strongest first:
//! - a merged pull request link on the card (the ledger only, no git);
//! - the newest recorded landed head of the card is an ancestor of the integration branch tip;
//! - the `Moai-Spec` trailer of the card's linked SPEC sits on a commit reachable from the tip,
//!   read in one `git log` pass of at most [`COMMIT_LIMIT`] commits (`truncated` says the pass
//!   stopped at the limit).
//!
//! A card number in a commit message is never a proof: a text match is a hypothesis. A SPEC that
//! several cards share lets the trailer proof hide a sibling, so the skip entry names its proof
//! and one explicit `card take` still works.
//!
//! The git proofs need the integration branch ([`integration_branch`]: the record in the common
//! git folder, then the profile's NeXT-Flow value). Without it (or when git cannot read it) only the
//! recorded proofs are used and the answer says so in `landing`. Every git
//! command is an operation of `crate::landcore`, whose runner goes through `scrub_git_env` and
//! takes its program from `MOAI_GIT_BIN` when that is set; all of them are read-only except
//! [`move_branch`], the one reference update of `card land` (SPEC-20261121-card-land).

use super::input;
use super::spec_link;
use crate::landcore;
use crate::ledger::workflow::{self, Next, SkipReason};
use crate::ledger::LedgerError;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The most commits one trailer pass reads from the tip.
pub const COMMIT_LIMIT: usize = 20_000;

/// What proved that a card landed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proof {
    /// The newest recorded landed head is inside the integration branch tip.
    Head { head: String },
    /// An active merged pull request link of the card.
    MergedPr { pr: String, merge_ref: String },
}

impl Proof {
    fn via(&self) -> &'static str {
        match self {
            Proof::Head { .. } => "landed_head",
            Proof::MergedPr { .. } => "merged_pull_request",
        }
    }
}

/// What [`find`] looked at and found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Whether the git proofs could be used: the profile names an integration branch and git
    /// read it. When false only the merged pull request proof applies.
    pub checked: bool,
    pub branch: Option<String>,
    /// The trailer pass stopped at [`COMMIT_LIMIT`] commits.
    pub truncated: bool,
    /// Why `checked` is false.
    pub note: Option<String>,
    /// The proof of each card that landed, by card number.
    pub proofs: BTreeMap<i64, Proof>,
    /// The card's linked SPEC is the `Moai-Spec` trailer of this commit, reachable from the tip:
    /// by card number, the SPEC and the commit. A hint only: a SPEC with several slices has a
    /// trailer on the tip before its last card is done, so it never marks a card landed.
    pub spec_trailer_hints: BTreeMap<i64, (String, String)>,
}

impl Report {
    /// The `landing` key of the `card next` answer.
    pub fn json(&self) -> Value {
        let hints: Vec<Value> = self
            .spec_trailer_hints
            .iter()
            .map(|(card_id, (spec, commit))| {
                json!({
                    "name": input::card_name(*card_id), "card_id": card_id,
                    "spec": spec, "commit": commit,
                })
            })
            .collect();
        json!({
            "checked": self.checked, "branch": self.branch,
            "truncated": self.truncated, "note": self.note,
            "spec_trailer_hints": hints,
        })
    }
}

/// The `landing` key when there is no ledger and so no card was looked at.
pub fn absent_json() -> Value {
    json!({
        "checked": false, "branch": null, "truncated": false,
        "note": "the project has no ledger, so no card was looked at",
        "spec_trailer_hints": [],
    })
}

// ---- git ---------------------------------------------------------------------------------------

/// The runner for the card commands outside the landing files.
pub(super) use crate::landcore::git;

/// The integration branch of the repository, or the reason there is none: the record in the
/// common git folder first (one value for every worktree, SPEC-20261121-ref-guard), and for a
/// repository with no record the profile's value.
pub fn integration_branch(project: &Path) -> Result<String, String> {
    if let Some(recorded) = super::guard::recorded_branch(project) {
        return Ok(recorded);
    }
    profile_branch(project)
}

/// The profile's integration branch, or the reason there is none: only a NeXT-Flow profile with
/// an `integration_branch` has one. The profile is a tracked file, so this is the value of the
/// worktree's own branch; [`integration_branch`] prefers the record.
pub fn profile_branch(project: &Path) -> Result<String, String> {
    let Ok((profile, _)) = crate::profile::read_profile(project) else {
        return Err("the project profile cannot be read".to_string());
    };
    let Some(flow) = profile
        .work_flow
        .filter(|w| crate::profile::is_local_flow(&w.flow))
    else {
        return Err("the profile's work_flow is not NeXT-Flow".to_string());
    };
    flow.integration_branch
        .ok_or_else(|| "the profile's NeXT-Flow work_flow names no integration_branch".to_string())
}

/// The full reference of the integration branch `branch`: `refs/heads/` names the branch (a tag
/// with the same name would win a bare name), and a profile that names any other `refs/` path (a
/// tag) names no branch.
pub fn branch_ref(branch: &str) -> Result<String, String> {
    if branch.starts_with("refs/heads/") {
        Ok(branch.to_string())
    } else if branch.starts_with("refs/") {
        Err(format!(
            "the integration branch {branch} is not a branch name: only a name under refs/heads/ \
             or a plain branch name is read as a branch"
        ))
    } else {
        Ok(format!("refs/heads/{branch}"))
    }
}

/// The commit the integration branch points at now.
pub fn tip_of(project: &Path, branch: &str) -> Result<String, String> {
    let full = branch_ref(branch)?;
    let spec = format!("{full}^{{commit}}");
    let out = landcore::verify(project, &spec)?;
    let tip = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() && crate::gate::is_full_sha(&tip) {
        Ok(tip)
    } else {
        Err(format!(
            "the integration branch {branch} does not point at a commit of this repository"
        ))
    }
}

/// What a hand-back note says about files that moved on the integration branch under a lane
/// (SPEC-20261125-card-no-file-locks REQ-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipOverlap {
    /// The files that both the lane (base to head) and the integration branch (base to tip)
    /// changed, sorted; empty when none.
    Checked(Vec<String>),
    /// Git or the ledger could not say; the reason. The note is kept anyway.
    NotChecked(String),
}

/// The files `head` and the integration tip both changed since their merge base. Reads only.
pub fn tip_overlap(project: &Path, head: &str) -> TipOverlap {
    let names = |from: &str, to: &str| -> Result<Vec<String>, String> {
        let range = format!("{from}..{to}");
        let out = landcore::diff_names(project, &range)?;
        if !out.status.success() {
            return Err(format!("git diff {range} failed"));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect())
    };
    let run = || -> Result<Vec<String>, String> {
        let branch = integration_branch(project)?;
        let tip = tip_of(project, &branch)?;
        let out = landcore::merge_base(project, &tip, head)?;
        let base = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !out.status.success() || !crate::gate::is_full_sha(&base) {
            return Err(format!("no merge base of {head} and the tip of {branch}"));
        }
        let lane = names(&base, head)?;
        let moved = names(&base, &tip)?;
        let mut both: Vec<String> = lane.into_iter().filter(|p| moved.contains(p)).collect();
        both.sort();
        both.dedup();
        Ok(both)
    };
    match run() {
        Ok(paths) => TipOverlap::Checked(paths),
        Err(why) => TipOverlap::NotChecked(why),
    }
}

/// The text of `path` (relative to the project folder) as `commit` holds it, or `None` when the
/// commit has no such file.
pub fn show_at(project: &Path, commit: &str, path: &str) -> Result<Option<String>, String> {
    let out = landcore::show_file(project, commit, path)?;
    if out.status.success() {
        Ok(Some(String::from_utf8_lossy(&out.stdout).into_owned()))
    } else {
        Ok(None)
    }
}

/// Where a head sits against the integration branch tip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Containment {
    Inside,
    Outside,
    /// The head names no commit of the repository.
    NotACommit,
}

/// Whether `head` (40 lowercase hex) is an ancestor of `tip` (or equal to it).
pub fn contained(project: &Path, head: &str, tip: &str) -> Result<Containment, String> {
    if !crate::gate::is_full_sha(head) {
        return Ok(Containment::NotACommit);
    }
    let spec = format!("{head}^{{commit}}");
    let known = landcore::verify(project, &spec)?;
    if !known.status.success() {
        return Ok(Containment::NotACommit);
    }
    let out = landcore::is_ancestor(project, head, tip)?;
    match out.status.code() {
        Some(0) => Ok(Containment::Inside),
        Some(1) => Ok(Containment::Outside),
        _ => Err(format!(
            "git could not tell whether {head} is inside {tip}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )),
    }
}

/// [`contained`] for many heads in two git commands instead of two per head: one
/// `cat-file --batch-check` tells which heads name a commit, and one
/// `rev-list <known heads> --not <tip>` lists the commits that reach a head but not the tip, so a
/// known head is `Outside` exactly when it is in that list. The answer holds one entry per distinct
/// `heads` element; the order of `heads` does not matter.
pub fn contained_many(
    project: &Path,
    heads: &[&str],
    tip: &str,
) -> Result<BTreeMap<String, Containment>, String> {
    let mut answer: BTreeMap<String, Containment> = BTreeMap::new();
    let mut asked: Vec<&str> = Vec::new();
    for head in heads {
        if answer.contains_key(*head) {
            continue;
        }
        if crate::gate::is_full_sha(head) {
            // Settled below; a placeholder keeps the head from being asked twice.
            answer.insert((*head).to_string(), Containment::NotACommit);
            asked.push(head);
        } else {
            answer.insert((*head).to_string(), Containment::NotACommit);
        }
    }
    if asked.is_empty() {
        return Ok(answer);
    }
    let input: String = asked.iter().map(|h| format!("{h}^{{commit}}\n")).collect();
    let checked = landcore::batch_check(project, &input)?;
    if !checked.status.success() {
        return Err(format!(
            "git could not tell which heads are commits: {}",
            String::from_utf8_lossy(&checked.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&checked.stdout).into_owned();
    // One output line per input line, in order: `<sha> commit <size>` or `<spec> missing`.
    let known: Vec<&str> = asked
        .iter()
        .zip(text.lines())
        .filter(|(_, line)| line.split(' ').nth(1) == Some("commit"))
        .map(|(head, _)| *head)
        .collect();
    if text.lines().count() != asked.len() {
        return Err("git cat-file answered a different number of lines than heads asked".into());
    }
    if known.is_empty() {
        return Ok(answer);
    }
    let listed = landcore::rev_list_not(project, &known, tip)?;
    if !listed.status.success() {
        return Err(format!(
            "git could not tell which heads are inside {tip}: {}",
            String::from_utf8_lossy(&listed.stderr).trim()
        ));
    }
    let listed_text = String::from_utf8_lossy(&listed.stdout).into_owned();
    let outside: BTreeSet<&str> = listed_text.lines().collect();
    for head in known {
        let verdict = if outside.contains(head) {
            Containment::Outside
        } else {
            Containment::Inside
        };
        answer.insert(head.to_string(), verdict);
    }
    Ok(answer)
}

/// Where a candidate sits against the integration tip, for a landing (SPEC-20261121-card-land).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The candidate is the tip or an ancestor of it: there is nothing to move.
    Inside,
    /// The tip is on the candidate's first-parent line: the branch can move to the candidate.
    OnTip,
    /// The tip is not on the first-parent line (the candidate branched from an older tip, or
    /// holds the tip only on a second parent).
    Stale,
}

/// [`Standing`] of `candidate` (40 lowercase hex, a commit) against `tip`. With the tip an
/// ancestor of the candidate, the oldest commit of `git rev-list --first-parent <tip>..<candidate>`
/// has the tip as its first parent exactly when the tip is on the first-parent line.
pub fn standing(project: &Path, candidate: &str, tip: &str) -> Result<Standing, String> {
    let inside = landcore::is_ancestor(project, candidate, tip)?;
    match inside.status.code() {
        Some(0) => return Ok(Standing::Inside),
        Some(1) => {}
        _ => {
            return Err(format!(
                "git could not tell whether {candidate} is inside {tip}: {}",
                String::from_utf8_lossy(&inside.stderr).trim()
            ))
        }
    }
    let range = format!("{tip}..{candidate}");
    let listed = landcore::first_parent_list(project, &range)?;
    if !listed.status.success() {
        return Err(format!(
            "git could not list {range}: {}",
            String::from_utf8_lossy(&listed.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&listed.stdout).into_owned();
    let Some(oldest) = text.lines().last().map(str::trim).filter(|l| !l.is_empty()) else {
        return Ok(Standing::Stale);
    };
    let parent = landcore::verify(project, &format!("{oldest}^1"))?;
    let parent = String::from_utf8_lossy(&parent.stdout).trim().to_string();
    Ok(if parent == tip {
        Standing::OnTip
    } else {
        Standing::Stale
    })
}

/// The paths of the worktrees that have `full_ref` (a `refs/heads/…` name) checked out.
pub fn checked_out_at(project: &Path, full_ref: &str) -> Result<Vec<String>, String> {
    let out = landcore::worktree::list(project)?;
    if !out.status.success() {
        return Err(format!(
            "git could not list the worktrees: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut found = Vec::new();
    let mut path = String::new();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            path = p.to_string();
        } else if line.strip_prefix("branch ") == Some(full_ref) {
            found.push(path.clone());
        }
    }
    Ok(found)
}

/// What a compare-and-swap of a branch reference came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefMove {
    Moved,
    /// Git refused: the reference was not at the expected commit any more (or could not be
    /// written); the text is git's reason.
    Lost(String),
}

/// Moves `full_ref` to `new` only while it still points at `old` (`git update-ref`'s own
/// compare-and-swap), with `message` as the reference-log entry. Unlike every other command here
/// this one writes, in the repository's own reference store and nowhere else.
pub fn move_branch(
    project: &Path,
    full_ref: &str,
    new: &str,
    old: &str,
    message: &str,
) -> Result<RefMove, String> {
    let out = landcore::update_ref(project, message, full_ref, new, old)?;
    if out.status.success() {
        Ok(RefMove::Moved)
    } else {
        Ok(RefMove::Lost(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ))
    }
}

/// The commits reachable from `tip` and not from `base`, newest first, as the first 12 hex digits
/// of the commit, a space and the subject; at most `limit` of them. Read-only.
pub fn dropped_by(
    project: &Path,
    tip: &str,
    base: &str,
    limit: usize,
) -> Result<Vec<String>, String> {
    let out = landcore::log_subjects(project, tip, base, limit)?;
    if !out.status.success() {
        return Err(format!(
            "git could not list the commits of {tip} that are not in {base}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.len() > 12)
        .map(|l| l[..12].to_string() + &l[40.min(l.len())..])
        .collect())
}

/// The `Moai-Spec` trailers of the commits reachable from `tip`, newest first, in one pass: each
/// SPEC id with the newest commit that names it, and whether the pass stopped at the limit.
///
/// The pass is cached by tip (C-1158, criterion 5 of C-507): the answer of one tip is kept in the
/// project's local cache folder, and a tip that moved forward reads only the commits it added. The
/// answer is the one a full pass would give.
fn trailer_commits(project: &Path, tip: &str) -> Result<(BTreeMap<String, String>, bool), String> {
    let pass = match read_trailer_cache(project) {
        Some((cached_tip, cached)) if cached_tip == tip => cached,
        Some((cached_tip, cached)) => {
            let pass = match trailer_pass_since(project, tip, &cached_tip, &cached) {
                Some(pass) => pass,
                None => trailer_pass_full(project, tip)?,
            };
            write_trailer_cache(project, tip, &pass);
            pass
        }
        None => {
            let pass = trailer_pass_full(project, tip)?;
            write_trailer_cache(project, tip, &pass);
            pass
        }
    };
    Ok((
        pass.found
            .into_iter()
            .map(|(spec, (sha, _))| (spec, sha))
            .collect(),
        pass.commits >= COMMIT_LIMIT,
    ))
}

/// One trailer pass: for each SPEC id the newest commit that names it and that commit's place in
/// the pass (0 is the newest commit), and how many commits the pass read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TrailerPass {
    found: BTreeMap<String, (String, usize)>,
    commits: usize,
}

/// The whole pass over the last [`COMMIT_LIMIT`] commits reachable from `tip`.
fn trailer_pass_full(project: &Path, tip: &str) -> Result<TrailerPass, String> {
    let out = landcore::log_spec_trailers(project, tip, COMMIT_LIMIT)?;
    if !out.status.success() {
        return Err(format!(
            "git could not read the history of {tip}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(parse_pass(&String::from_utf8_lossy(&out.stdout)))
}

/// The pass of `tip` from the pass of `cached_tip`, which must be an ancestor of `tip`: only the
/// commits `cached_tip..tip` are read. `None` when the cache cannot be used (the old tip is not an
/// ancestor or git cannot say), and the caller reads the whole pass.
fn trailer_pass_since(
    project: &Path,
    tip: &str,
    cached_tip: &str,
    cached: &TrailerPass,
) -> Option<TrailerPass> {
    let inside = landcore::is_ancestor(project, cached_tip, tip).ok()?;
    if !inside.status.success() {
        return None;
    }
    let limit = format!("--max-count={COMMIT_LIMIT}");
    let range = format!("{cached_tip}..{tip}");
    let out = git(
        project,
        &[
            "log",
            &limit,
            "--format=%H%x1f%(trailers:key=Moai-Spec,valueonly,separator=%x1e)",
            "--end-of-options",
            &range,
            "--",
        ],
    )
    .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(extend_pass(
        parse_pass(&String::from_utf8_lossy(&out.stdout)),
        cached,
    ))
}

/// The pass `added` (the commits a tip gained) in front of the pass `old` of the tip before: the
/// added commits come first, and an old commit moves back by their number and drops out once it
/// is [`COMMIT_LIMIT`] places or more from the newest.
fn extend_pass(added: TrailerPass, old: &TrailerPass) -> TrailerPass {
    let shift = added.commits;
    let mut found = added.found;
    for (spec, (sha, place)) in &old.found {
        let place = place + shift;
        if place < COMMIT_LIMIT && !found.contains_key(spec) {
            found.insert(spec.clone(), (sha.clone(), place));
        }
    }
    TrailerPass {
        found,
        commits: (old.commits + shift).min(COMMIT_LIMIT),
    }
}

/// The lines of one trailer pass as SPEC id to newest commit, and whether there were
/// [`COMMIT_LIMIT`] of them.
#[cfg(test)]
fn parse_trailers(output: &str) -> (BTreeMap<String, String>, bool) {
    let pass = parse_pass(output);
    (
        pass.found
            .into_iter()
            .map(|(spec, (sha, _))| (spec, sha))
            .collect(),
        pass.commits >= COMMIT_LIMIT,
    )
}

fn parse_pass(output: &str) -> TrailerPass {
    let mut found: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let mut commits = 0;
    for line in output.lines().filter(|l| !l.is_empty()) {
        let place = commits;
        commits += 1;
        let Some((sha, values)) = line.split_once('\x1f') else {
            continue;
        };
        for value in values
            .split('\x1e')
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            found
                .entry(value.to_string())
                .or_insert_with(|| (sha.to_string(), place));
        }
    }
    TrailerPass { found, commits }
}

/// The cache file of the trailer pass, in the project's local cache folder (never in git).
const TRAILER_CACHE: &str = "spec-trailers.json";

fn trailer_cache_path(project: &Path) -> std::path::PathBuf {
    crate::state_root::write_path(project, "cache").join(TRAILER_CACHE)
}

/// The cached pass and the tip it was read at, or `None` for no file or one that does not read as
/// a pass made by this build (another version, another limit, a value that is not a commit id).
fn read_trailer_cache(project: &Path) -> Option<(String, TrailerPass)> {
    let path = trailer_cache_path(project);
    if std::fs::symlink_metadata(&path)
        .ok()?
        .file_type()
        .is_symlink()
    {
        return None;
    }
    let value: Value = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
    if value["version"] != json!(1) || value["limit"] != json!(COMMIT_LIMIT) {
        return None;
    }
    let tip = value["tip"]
        .as_str()
        .filter(|t| crate::gate::is_full_sha(t))?;
    let commits = usize::try_from(value["commits"].as_u64()?).ok()?;
    let mut found = BTreeMap::new();
    for (spec, entry) in value["specs"].as_object()? {
        let sha = entry
            .get(0)?
            .as_str()
            .filter(|s| crate::gate::is_full_sha(s))?;
        let place = usize::try_from(entry.get(1)?.as_u64()?).ok()?;
        if place >= commits {
            return None;
        }
        found.insert(spec.clone(), (sha.to_string(), place));
    }
    Some((tip.to_string(), TrailerPass { found, commits }))
}

/// Writes the cache, best effort: no state folder, a link in the way or a failed write leaves the
/// answer as it is and the next call reads the whole pass. The file is written beside its place
/// and renamed, so a reader never sees half of it.
fn write_trailer_cache(project: &Path, tip: &str, pass: &TrailerPass) {
    if !crate::state_root::path(project, "").is_dir() {
        return;
    }
    let path = trailer_cache_path(project);
    let Some(folder) = path.parent() else { return };
    if std::fs::symlink_metadata(&path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
        || std::fs::create_dir_all(folder).is_err()
    {
        return;
    }
    let specs: serde_json::Map<String, Value> = pass
        .found
        .iter()
        .map(|(spec, (sha, place))| (spec.clone(), json!([sha, place])))
        .collect();
    let body = json!({
        "version": 1, "limit": COMMIT_LIMIT, "tip": tip, "commits": pass.commits, "specs": specs,
    });
    let Ok(bytes) = serde_json::to_vec(&body) else {
        return;
    };
    let beside = folder.join(format!("{TRAILER_CACHE}.{}.tmp", std::process::id()));
    if std::fs::write(&beside, bytes).is_err() || std::fs::rename(&beside, &path).is_err() {
        let _ = std::fs::remove_file(&beside);
    }
}

// ---- card next ---------------------------------------------------------------------------------

/// The `ready` cards `card next` would offer or has skipped only for a scope reason or for want of
/// a criterion: the ones a landing proof can still remove.
pub fn candidates(found: &Next) -> Vec<i64> {
    let mut ids: Vec<i64> = found.ready.iter().map(|c| c.card_id).collect();
    ids.extend(
        found
            .skipped
            .iter()
            .filter(|s| is_landable_skip(s))
            .map(|s| s.card_id),
    );
    ids
}

/// Whether a landing proof replaces the skip reason of `s`. A card with no counted criterion is in
/// the set: its proof wins over `no_criteria`, because the proof says what to do with the card
/// (SPEC-20261124-card-next-skip-reason).
fn is_landable_skip(s: &workflow::Skipped) -> bool {
    s.state == "ready" && matches!(s.reason, SkipReason::EmptyScope | SkipReason::NoCriteria)
}

/// Looks for a proof of landing for each of `candidates`. No git command runs unless a card has
/// a recorded head or a linked SPEC and no merged pull request link; git trouble never fails the
/// call, it turns `checked` off and says why.
pub fn find(project: &Path, conn: &Connection, candidates: &[i64]) -> Result<Report, String> {
    let wanted: BTreeSet<i64> = candidates.iter().copied().collect();
    let facts = workflow::landing_facts(conn).map_err(|e| e.to_string())?;
    let specs: BTreeMap<i64, String> = spec_link::linked_specs(conn)
        .map_err(|e| LedgerError::from(e).to_string())?
        .into_iter()
        .collect();
    let mut report = Report {
        checked: false,
        branch: None,
        truncated: false,
        note: None,
        proofs: BTreeMap::new(),
        spec_trailer_hints: BTreeMap::new(),
    };
    // The proof that needs no git.
    let mut pending: Vec<(i64, Option<String>, Option<String>)> = Vec::new();
    for fact in facts.iter().filter(|f| wanted.contains(&f.card_id)) {
        if let Some((pr, merge_ref)) = &fact.merged_pr {
            report.proofs.insert(
                fact.card_id,
                Proof::MergedPr {
                    pr: pr.clone(),
                    merge_ref: merge_ref.clone(),
                },
            );
            continue;
        }
        // A slice landed with `--keep-open` stays open on purpose, so its head proves no finished
        // card and `next` keeps offering it (SPEC-20261124-land-closes-card REQ-10).
        let head = fact
            .head
            .clone()
            .filter(|h| crate::gate::is_full_sha(h) && !fact.keep_open);
        let spec = specs.get(&fact.card_id).cloned();
        if head.is_some() || spec.is_some() {
            pending.push((fact.card_id, head, spec));
        }
    }
    let branch = match integration_branch(project) {
        Ok(branch) => branch,
        Err(reason) => {
            report.note = Some(format!(
                "git proofs were not checked: {reason}; only recorded merged pull request links were used"
            ));
            return Ok(report);
        }
    };
    report.branch = Some(branch.clone());
    if pending.is_empty() {
        report.checked = true;
        return Ok(report);
    }
    let tip = match tip_of(project, &branch) {
        Ok(tip) => tip,
        Err(reason) => {
            report.note = Some(format!(
                "git proofs were not checked: {reason}; only recorded merged pull request links were used"
            ));
            return Ok(report);
        }
    };
    let mut problem: Option<String> = None;
    // The distinct heads are checked together, in two git commands.
    let heads: Vec<&str> = pending
        .iter()
        .filter_map(|(_, head, _)| head.as_deref())
        .collect();
    let inside: BTreeMap<String, Containment> = if heads.is_empty() {
        BTreeMap::new()
    } else {
        match contained_many(project, &heads, &tip) {
            Ok(found) => found,
            Err(why) => {
                problem.get_or_insert(why);
                BTreeMap::new()
            }
        }
    };
    for (card_id, head, _) in &pending {
        let Some(head) = head else { continue };
        if inside.get(head) == Some(&Containment::Inside) {
            report
                .proofs
                .insert(*card_id, Proof::Head { head: head.clone() });
        }
    }
    // One trailer pass for the cards that name a SPEC and are not proven yet.
    if pending
        .iter()
        .any(|(id, _, spec)| spec.is_some() && !report.proofs.contains_key(id))
    {
        match trailer_commits(project, &tip) {
            Ok((commits, truncated)) => {
                report.truncated = truncated;
                for (card_id, _, spec) in &pending {
                    let Some(spec) = spec else { continue };
                    if report.proofs.contains_key(card_id) {
                        continue;
                    }
                    if let Some(commit) = commits.get(spec) {
                        report
                            .spec_trailer_hints
                            .insert(*card_id, (spec.clone(), commit.clone()));
                    }
                }
            }
            Err(why) => {
                problem.get_or_insert(why);
            }
        }
    }
    match problem {
        None => report.checked = true,
        Some(why) => {
            report.note = Some(format!(
                "git proofs were only partly checked: {why}; the proofs found are listed"
            ))
        }
    }
    Ok(report)
}

/// Moves every card of `found` that has a proof out of `ready` and out of the skips a proof
/// replaces, and returns its `skipped` entry (`reason: "already_landed"`, `via` and the proof's
/// own key), in card order. The answer's other keys stay as they were.
pub fn take_landed(found: &mut Next, report: &Report) -> Vec<Value> {
    let mut taken: Vec<(i64, Value)> = Vec::new();
    let mut entry = |card_id: i64, title: &str, priority: &str, proof: &Proof| {
        let mut v = json!({
            "name": input::card_name(card_id), "card_id": card_id, "title": title,
            "state": "ready", "priority": priority, "reason": "already_landed",
            "via": proof.via(),
        });
        match proof {
            Proof::Head { head } => v["head"] = json!(head),
            Proof::MergedPr { pr, merge_ref } => {
                v["pr"] = json!(pr);
                v["merge_ref"] = json!(merge_ref);
            }
        }
        taken.push((card_id, v));
    };
    found.ready.retain(|c| match report.proofs.get(&c.card_id) {
        Some(proof) => {
            entry(c.card_id, &c.title, &c.priority, proof);
            false
        }
        None => true,
    });
    found
        .skipped
        .retain(|s| match report.proofs.get(&s.card_id) {
            Some(proof) if is_landable_skip(s) => {
                entry(s.card_id, &s.title, &s.priority, proof);
                false
            }
            _ => true,
        });
    taken.sort_by_key(|(card_id, _)| *card_id);
    taken.into_iter().map(|(_, v)| v).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trailer_pass_keeps_the_newest_commit_of_each_spec() {
        let out = "c3\x1fSPEC-1\x1eSPEC-2\nc2\x1f\nc1\x1fSPEC-1\n";
        let (found, truncated) = parse_trailers(out);
        assert_eq!(found["SPEC-1"], "c3");
        assert_eq!(found["SPEC-2"], "c3");
        assert_eq!(found.len(), 2);
        assert!(!truncated);
    }

    #[test]
    fn a_trailer_pass_of_the_limit_is_truncated_and_one_fewer_is_not() {
        let line = |n: usize| format!("{n:040x}\x1f\n");
        let full: String = (0..COMMIT_LIMIT).map(line).collect();
        let short: String = (0..COMMIT_LIMIT - 1).map(line).collect();
        assert!(parse_trailers(&full).1);
        assert!(!parse_trailers(&short).1);
        assert!(!parse_trailers("").1);
    }

    fn sha(n: usize) -> String {
        format!("{n:040x}")
    }

    /// The `git log` text of commits `range` (newest first), where commit `n` names the SPECs
    /// `names(n)`.
    fn log_text(range: std::ops::Range<usize>, names: impl Fn(usize) -> Vec<String>) -> String {
        range
            .rev()
            .map(|n| format!("{}\x1f{}\n", sha(n), names(n).join("\x1e")))
            .collect()
    }

    #[test]
    fn a_pass_extended_by_the_new_commits_equals_the_whole_pass() {
        let names = |n: usize| match n % 7 {
            0 => vec![format!("SPEC-{}", n % 5)],
            3 => vec!["SPEC-a".to_string(), format!("SPEC-{}", n % 3)],
            _ => vec![],
        };
        let old = parse_pass(&log_text(0..40, names));
        let added = parse_pass(&log_text(40..52, names));
        assert_eq!(
            extend_pass(added, &old),
            parse_pass(&log_text(0..52, names))
        );
    }

    #[test]
    fn an_extended_pass_forgets_a_commit_the_limit_pushes_out() {
        // The old pass is the limit long and its oldest commit alone names SPEC-old. One new
        // commit moves it to place COMMIT_LIMIT, where a whole pass would no longer read it.
        let old_names = |n: usize| {
            if n == 0 {
                vec!["SPEC-old".to_string()]
            } else {
                vec![]
            }
        };
        let old = parse_pass(&log_text(0..COMMIT_LIMIT, old_names));
        assert_eq!(old.found["SPEC-old"].1, COMMIT_LIMIT - 1);
        let added = parse_pass(&log_text(COMMIT_LIMIT..COMMIT_LIMIT + 1, |_| vec![]));
        let both = extend_pass(added, &old);
        assert!(both.found.is_empty());
        assert_eq!(both.commits, COMMIT_LIMIT);
        let again = parse_pass(&log_text(1..COMMIT_LIMIT + 1, old_names));
        assert_eq!(both, again);
    }

    fn git_in(dir: &Path, args: &[&str]) -> String {
        let mut cmd = std::process::Command::new("git");
        crate::identity::scrub_git_env(&mut cmd);
        let out = cmd
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit_naming(dir: &Path, spec: Option<&str>) -> String {
        let message = match spec {
            Some(id) => format!("change\n\nMoai-Spec: {id}\n"),
            None => "change\n".to_string(),
        };
        git_in(dir, &["commit", "--allow-empty", "-m", &message]);
        git_in(dir, &["rev-parse", "HEAD"])
    }

    fn repo_with_state_folder() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        git_in(tmp.path(), &["init", "-q", "-b", "main"]);
        std::fs::create_dir_all(crate::state_root::path(tmp.path(), "")).unwrap();
        tmp
    }

    #[test]
    fn the_cached_trailer_pass_answers_like_a_whole_pass_while_the_tip_moves() {
        let tmp = repo_with_state_folder();
        let dir = tmp.path();
        let first = commit_naming(dir, Some("SPEC-1"));
        let tip1 = commit_naming(dir, None);
        let whole = |tip: &str| trailer_commits(dir, tip).unwrap();
        assert_eq!(whole(&tip1).0["SPEC-1"], first);
        assert!(trailer_cache_path(dir).is_file());
        assert_eq!(read_trailer_cache(dir).unwrap().0, tip1);
        // A tip that moved on reads only what it added, and a newer commit of a SPEC wins.
        let second = commit_naming(dir, Some("SPEC-1"));
        let tip2 = commit_naming(dir, Some("SPEC-2"));
        let moved = whole(&tip2);
        assert_eq!(moved.0["SPEC-1"], second);
        assert_eq!(moved.0["SPEC-2"], tip2);
        assert!(!moved.1);
        assert_eq!(read_trailer_cache(dir).unwrap().0, tip2);
        let fresh = trailer_pass_full(dir, &tip2).unwrap();
        assert_eq!(read_trailer_cache(dir).unwrap().1, fresh);
    }

    #[test]
    fn a_cached_tip_that_is_not_an_ancestor_is_read_again_in_full() {
        let tmp = repo_with_state_folder();
        let dir = tmp.path();
        commit_naming(dir, Some("SPEC-base"));
        git_in(dir, &["checkout", "-q", "-b", "side"]);
        let side = commit_naming(dir, Some("SPEC-side"));
        trailer_commits(dir, &side).unwrap();
        git_in(dir, &["checkout", "-q", "main"]);
        let main_tip = commit_naming(dir, Some("SPEC-main"));
        let (found, _) = trailer_commits(dir, &main_tip).unwrap();
        assert!(found.contains_key("SPEC-main") && found.contains_key("SPEC-base"));
        assert!(
            !found.contains_key("SPEC-side"),
            "a commit the tip cannot reach is no proof"
        );
        assert_eq!(read_trailer_cache(dir).unwrap().0, main_tip);
    }

    #[test]
    fn a_trailer_cache_that_does_not_read_is_ignored_and_rewritten() {
        let tmp = repo_with_state_folder();
        let dir = tmp.path();
        let tip = commit_naming(dir, Some("SPEC-1"));
        let path = trailer_cache_path(dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for bad in [
            "not json".to_string(),
            r#"{"version":2,"limit":20000,"tip":"x","commits":1,"specs":{}}"#.to_string(),
            format!(
                r#"{{"version":1,"limit":20000,"tip":"{tip}","commits":1,"specs":{{"SPEC-1":["zz",0]}}}}"#
            ),
            format!(
                r#"{{"version":1,"limit":20000,"tip":"{tip}","commits":1,"specs":{{"SPEC-1":["{tip}",5]}}}}"#
            ),
        ] {
            std::fs::write(&path, &bad).unwrap();
            assert!(read_trailer_cache(dir).is_none(), "{bad}");
            let (found, _) = trailer_commits(dir, &tip).unwrap();
            assert_eq!(found["SPEC-1"], tip);
            assert_eq!(read_trailer_cache(dir).unwrap().0, tip);
        }
    }

    #[test]
    fn no_state_folder_means_no_cache_file_and_the_same_answer() {
        let tmp = tempfile::tempdir().unwrap();
        git_in(tmp.path(), &["init", "-q", "-b", "main"]);
        let tip = commit_naming(tmp.path(), Some("SPEC-1"));
        let (found, truncated) = trailer_commits(tmp.path(), &tip).unwrap();
        assert_eq!(found["SPEC-1"], tip);
        assert!(!truncated);
        assert!(!crate::state_root::path(tmp.path(), "").exists());
    }

    fn skipped(card_id: i64, reason: SkipReason) -> workflow::Skipped {
        workflow::Skipped {
            card_id,
            title: format!("card {card_id}"),
            state: "ready".to_string(),
            priority: "p3".to_string(),
            reason,
        }
    }

    /// `take_landed` takes a skip for its proof only when `is_landable_skip` says a proof can
    /// replace it. `candidates` never looks a held card's proof up, so the gate cannot be reached
    /// from `card next`; this test hands `take_landed` a proof for a held card and for a card with
    /// no counted criterion to pin the gate on its own (SPEC-20261124-card-next-skip-reason, REQ-3).
    #[test]
    fn a_proof_replaces_a_landable_skip_and_never_a_held_one() {
        let held = SkipReason::Held {
            holder: "holder".to_string(),
            generation: 1,
            lease_until: 1,
        };
        let mut found = Next {
            now: 0,
            mine: Vec::new(),
            ready: Vec::new(),
            skipped: vec![
                skipped(1, held),
                skipped(2, SkipReason::NoCriteria),
                skipped(3, SkipReason::EmptyScope),
            ],
        };
        let head = "a".repeat(40);
        let mut report = Report {
            checked: true,
            branch: Some("integ".to_string()),
            truncated: false,
            note: None,
            proofs: BTreeMap::new(),
            spec_trailer_hints: BTreeMap::new(),
        };
        for card_id in [1, 2, 3] {
            report
                .proofs
                .insert(card_id, Proof::Head { head: head.clone() });
        }
        let taken = take_landed(&mut found, &report);
        let taken_ids: Vec<i64> = taken
            .iter()
            .map(|v| v["card_id"].as_i64().unwrap())
            .collect();
        assert_eq!(taken_ids, vec![2, 3], "{taken:?}");
        let left: Vec<i64> = found.skipped.iter().map(|s| s.card_id).collect();
        assert_eq!(left, vec![1], "the held card stays held");
    }
}
