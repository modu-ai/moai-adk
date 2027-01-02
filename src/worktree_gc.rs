//! `worktree.gc.plan` (WT-4, Issue #2380; design `docs/worktree-strategy-2026-11-10.md`
//! §D5, §D8). Read-only: for every linked worktree it lists whether its cargo build output
//! may be trimmed or the whole worktree removed, with the reasons, and a digest of the list.
//! The plan deletes nothing. `worktree.gc.apply` ([`apply`], #2498) acts on a plan only when
//! the recomputed digest is the same. Two callers run it: the `worktree-gc-apply` command, which
//! under the user decision of 2026-11-10 (#2389 comment 6774899518, item 2) is the leader's step
//! on the user's own machine after the user confirms; and `card land`, through
//! [`crate::worktree_cleanup`], which removes the closed card's own merged, clean worktrees on
//! the digest of the plan it just read, with no confirmation step of its own.
//!
//! Fail closed: a fact that cannot be established (git failed, no process table, the time
//! budget spent) makes the worktree `skip` with a named reason, never a candidate.
//!
//! Two data-loss guards found while designing this card:
//! - lanes keep notes, PR bodies and audit logs under the ignored `target/<name>/`, so a
//!   trim covers only cargo-owned entries of `target/` (profile folders marked by
//!   `.cargo-lock`, target-triple folders marked by their own `CACHEDIR.TAG`, plus
//!   `CACHEDIR.TAG`, `.rustc_info.json` and `tmp`); everything else is listed as preserved;
//! - `git worktree remove` without `--force` deletes ignored files of a clean worktree, so a
//!   worktree is a `remove` candidate only with no untracked file and no ignored file outside
//!   the cargo build output.
//!
//! "In use" evidence: a process whose working directory is inside the worktree (`lsof` cwd
//! list, `/proc/*/cwd` on Linux) and a recent change. Most lanes claim on Issues and do not
//! lock worktrees, so locks only add a reason. The change age is a proxy: the newest
//! modification time among the worktree's git admin files (`index`, `HEAD`, `logs/HEAD`),
//! its top folder, its `target/` and the cargo folders inside — commits, checkouts, builds
//! and new files show there; an uncommitted edit shows as a tracked change instead.
//!
//! The place (SPEC-20261129-worktree-build-trim): under [`Pace::trim_place`], which only the
//! two commands turn on, a worktree directly in the primary checkout's `.claude/worktrees/`
//! that is no fixed slot is `trim` (its cargo build folders, [`build_folders`]) or `skip`,
//! never `remove`. It must be merged and idle as above, have made the commit its HEAD last
//! moved to, be named by no reservation by path or branch, and have no file held open inside.
//! [`Pace::claude_place_only`] (SPEC-20261201-cargo-gc-prune) narrows a plan, and so its apply,
//! to the worktrees directly in that folder.
//!
//! The install (SPEC-20261214-worktree-node-cleanup): for a worktree of the place judged by the
//! trim plan or the removal preview, a top-level `node_modules` that a tracked lockfile can
//! rebuild ([`rebuildable_install`], any doubt answers no) may be trimmed or go with the removal.
//! The plan binds its entry count and newest time, and the apply reads them again before it
//! deletes. The landing removal and every worktree outside the place keep it.
//!
//! The landing's proof (SPEC-20261209-card-land-removes-card-worktree): under
//! [`Pace::place_removal`] a worktree directly in that folder is judged for removal under the
//! same guards as [`Pace::remove_place`] — but only when a pair of the closing card proves it
//! kit-made (the same canonical path, HEAD attached to the reserved branch, no fixed slot, no
//! link at the path). Any other worktree of the folder keeps `preserved_location` and gains the
//! guidance reason `not_kit_made`. A fact that cannot be read keeps the worktree, as everywhere
//! in this plan.
//!
//! What the plan does not check, against design §D5 and the WT-4 card row (audit FAIL
//! 6811382861 B2). `worktree.gc.apply` (#2498) re-checks open files right before it deletes;
//! claim leases still need the network and stay unchecked by both:
//! - claim leases: §D5 counts a live claim lease as "in use", but the plan uses no network and
//!   cannot read Issue comments, so a worktree with a live lease and no other sign can still
//!   be a candidate;
//! - open files: §D5 also counts a process holding a file open inside the worktree, but
//!   outside the place above only working directories are read; a process working elsewhere
//!   with a file open inside (the audit's `tail -f` on `target/debug/deps/blob`) is not seen;
//! - "pushed": the card's push condition is replaced by "HEAD is contained in the local
//!   integration ref" (`merged`), which needs no network and implies the commits already sit
//!   on the integration branch; a pushed but unmerged worktree is `skip` with `not_merged`.

use crate::identity::scrub_git_env;
use crate::worktree_report::{bytes_under, parse_worktree_list};
use serde_json::{json, Value};
use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, String>;

/// Default "recent change" window: 120 minutes (design §D5).
pub const DEFAULT_RECENT_MINUTES: u64 = 120;
/// Smallest accepted window (#2498 N2): half the design default. A smaller value would turn
/// the recent-change protection off for work that pauses between builds; it is refused, not
/// clamped, so the caller sees it.
pub const MIN_RECENT_MINUTES: u64 = 60;
/// An empty merged worktree (nothing but its checkout) is kept while its last change is under
/// this many seconds old — a lane may have just made it and not started (#2498 N3) — and
/// removed after that (#2879: 283 such worktrees, about 4 GB, sat on this machine).
pub const EMPTY_KEEP_SECS: u64 = 86_400;
/// Default time budget for the whole plan.
pub const DEFAULT_BUDGET_MS: u64 = 120_000;

/// What was observed about one worktree. `None` means the fact could not be established.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub primary: bool,
    pub preserved_location: bool,
    /// A direct child of the place that is no fixed slot, planned under [`Pace::place_removal`],
    /// that no pair of the closing card proves kit-made (SPEC-20261209-card-land-removes-card-
    /// worktree REQ-6): it keeps `preserved_location` and gains `not_kit_made`, which tells the
    /// reader of the list why it is not a removal candidate. Guidance, not a guard.
    pub unproven_place: bool,
    pub current_directory: bool,
    pub locked: bool,
    pub prunable: bool,
    pub budget_spent: bool,
    pub merged: Option<bool>,
    pub tracked_dirty: Option<bool>,
    pub untracked: Option<usize>,
    pub ignored_outside_build: Option<usize>,
    pub in_use: Option<bool>,
    pub change_age_secs: Option<u64>,
    pub has_build_output: bool,
    /// A real `node_modules` folder sits at the top (#3010 audit F1 on #3058): the worktree is
    /// never a `remove` candidate, whatever the file census says about what is inside.
    pub install_dir: bool,
    /// The trim plan or the removal preview judges this worktree of the place, so its install may
    /// be reclaimed (SPEC-20261214-worktree-node-cleanup).
    pub(crate) judged_install: bool,
    /// What the walk of a rebuildable `node_modules` found; set only when `judged_install`, and
    /// in a `build_only` entry only when nothing else keeps the install (REQ-4).
    pub(crate) install: Option<Install>,
    /// Another linked worktree sits inside this one (SPEC-20261123-worktree-slots REQ-8):
    /// removing it would take the nested checkout with it.
    pub nested: bool,
    /// An active card reservation names this worktree (REQ-8).
    pub live_claim: bool,
    /// The ledger exists but could not be read, so a claim cannot be ruled out.
    pub claim_unknown: bool,
    /// One of the fixed slots of `<primary>/.claude/worktrees/` (REQ-7): never removed.
    pub fixed_slot: bool,
    /// Every reservation of the card that worked here has ended (a landing closed it). Time then
    /// says nothing more about whether a lane is still at work: the recent-change window and the
    /// empty-worktree guard do not apply. Every other reason still does.
    pub settled: bool,
    /// A worktree directly in the primary checkout's `.claude/worktrees/` under
    /// [`Pace::trim_place`] (SPEC-20261129-worktree-build-trim): `trim` or `skip`, never
    /// `remove`; `has_build_output` then means a cargo build folder ([`build_folders`]).
    pub build_only: bool,
    /// The same place under [`Pace::remove_place`] (SPEC-20261201-worktree-remove-confirm):
    /// the whole worktree is the removal candidate, so the file census decides in
    /// [`decide`]'s tail and the trim-only reasons (`no_own_commit`, `own_commit_unknown`,
    /// `no_build_output`) do not apply. Never set together with `build_only`.
    pub removable: bool,
    /// A process holds a file open inside (read only when `build_only`).
    pub open_files: Option<bool>,
    /// The worktree made the commit its HEAD last moved to (read only when `build_only`).
    pub own_commit: Option<bool>,
    /// The ignored-file census, a change-age input, could not be read (`build_only`).
    pub census_failed: bool,
    /// Every kept entry of the census is moai's own recognized evidence and every entry has a
    /// resolvable destination (SPEC-20261204-worktree-gc-moai-evidence REQ-1, REQ-2): the
    /// `(untracked 0, ignored > 0)` tail of [`decide`] then answers `remove` instead of skip.
    /// Fail closed: one human entry, an unreadable census or an unresolvable reports folder
    /// leaves it false and today's skip stands.
    pub evidence_only: bool,
    /// The recognized entries with the destination an apply moves each to, in the kept census
    /// order (read only when [`Facts::evidence_only`]). Crate-private: [`EvidenceMove`] is.
    pub(crate) evidence: Vec<EvidenceMove>,
    /// An ignored entry outside the cargo build output and every accepted folder carries a
    /// credential file name and is not the primary checkout's same-bytes copy
    /// (SPEC-20261231-landing-cleanup-same-rules REQ-8): the worktree is kept with the reason
    /// `secret_name` and the path alone. The census then names only this one path.
    pub(crate) secret_name: Option<String>,
    /// The accepted folders beyond the top-level `node_modules` (SPEC-20261231-landing-
    /// cleanup-same-rules REQ-7): workspace `node_modules` and `node_modules`-ruled build
    /// outputs, each with what its walk found. The digest, the re-check and the delete take
    /// them; the census skips them.
    pub(crate) installs: Vec<(String, Install)>,
}

/// True when a change `age_secs` old falls inside the window.
pub fn is_recent(age_secs: u64, window_secs: u64) -> bool {
    age_secs < window_secs
}

/// The decision for one worktree: `remove`, `trim` or `skip`, with every reason that held.
/// A removable entry ([`Facts::removable`], SPEC-20261201-worktree-remove-confirm) reaches the
/// same tail as any linked worktree: the shared guards decide, the open-file fact counts with
/// the trim facts, and only the trim-only reasons stay out.
pub fn decide(f: &Facts, window_secs: u64) -> (&'static str, Vec<&'static str>) {
    let mut reasons = Vec::new();
    for (hit, why) in [
        (f.primary, "primary"),
        (f.preserved_location, "preserved_location"),
        (f.unproven_place, "not_kit_made"),
        (f.current_directory, "current_directory"),
        (f.locked, "locked"),
        (f.prunable, "prunable"),
        (f.budget_spent, "budget_spent"),
        (f.fixed_slot, "fixed_slot"),
        (f.nested, "nested_worktree"),
        (f.live_claim, "live_claim"),
        (f.claim_unknown, "claim_check_unavailable"),
        (f.secret_name.is_some(), "secret_name"),
    ] {
        if hit {
            reasons.push(why);
        }
    }
    match f.merged {
        Some(true) => {}
        Some(false) => reasons.push("not_merged"),
        None => reasons.push("merged_unknown"),
    }
    match f.tracked_dirty {
        Some(false) => {}
        Some(true) => reasons.push("tracked_changes"),
        None => reasons.push("status_unknown"),
    }
    match f.in_use {
        Some(false) => {}
        Some(true) => reasons.push("process_in_use"),
        None => reasons.push("process_check_unavailable"),
    }
    if f.build_only || f.removable {
        match f.open_files {
            Some(false) => {}
            Some(true) => reasons.push("file_open_in_use"),
            None => reasons.push("open_file_check_unavailable"),
        }
    }
    match f.change_age_secs {
        _ if f.settled => {}
        Some(age) if is_recent(age, window_secs) => reasons.push("recent_change"),
        Some(_) => {}
        None => reasons.push("change_age_unknown"),
    }
    if f.build_only {
        match f.own_commit {
            Some(true) => {}
            Some(false) => reasons.push("no_own_commit"),
            None => reasons.push("own_commit_unknown"),
        }
        if f.census_failed {
            reasons.push("file_census_unknown");
        }
        if !f.has_build_output && f.install.is_none() {
            reasons.push("no_build_output");
        }
    }
    if !reasons.is_empty() {
        return ("skip", reasons);
    }
    // The place is never removed, whatever else the worktree holds (REQ-1).
    if f.build_only {
        return ("trim", reasons);
    }
    match (f.untracked, f.ignored_outside_build) {
        // #2498 N3: a worktree with nothing in it but its checkout — never built, no files
        // of its own — looks exactly like one a lane has just created and not started; it
        // frees almost nothing, so it is kept.
        (Some(0), Some(0))
            if !f.settled
                && !f.has_build_output
                && f.install.is_none()
                && f.change_age_secs.is_some_and(|a| a < EMPTY_KEEP_SECS) =>
        {
            reasons.push("empty_worktree");
            return ("skip", reasons);
        }
        // An install folder keeps the worktree out of `remove`, even when every file in it is
        // one the per-file rules call safe (the primary checkout's own bytes, logs, nothing at
        // all): the preview says "installed", so the decision must not say "remove" (leader
        // decision 6895403187, B).
        // SPEC-20261214-worktree-node-cleanup REQ-6, REQ-7: only a rebuildable install gets past
        // this arm, and in a judged worktree the evidence arm below never passes an install
        // the walk did not accept.
        (Some(0), Some(i))
            if f.install_dir
                && f.install.is_none()
                && (i == 0 || (f.judged_install && f.evidence_only)) =>
        {
            reasons.push("install_folder");
            return ("skip", reasons);
        }
        (Some(0), Some(0)) => return ("remove", reasons),
        // SPEC-20261204-worktree-gc-moai-evidence REQ-2, D-7: a worktree whose kept entries
        // are all moai's own recognized evidence is a `remove` candidate — its apply moves the
        // evidence to the reports folder before the removal. Every guard above kept its place
        // and its effect: this arm is reached only when the worktree is merged, tracked-clean,
        // without a process or a held-open file, outside the recent window, no install folder
        // and not inside the young empty-worktree window.
        // @cc:later the move-and-remove apply of these candidates is the next slice (SPEC
        // step 4): until it lands, `worktree-remove-apply` refuses the removal the way it
        // refuses any worktree with ignored files today, and the apply fixture test
        // (`apply_moves_the_evidence_bytes_and_removes_the_worktree`) stays red on purpose.
        (Some(0), Some(i)) if i > 0 && f.evidence_only => return ("remove", reasons),
        (u, i) => {
            if u.is_none() || i.is_none() {
                reasons.push("file_census_unknown");
            }
            if u.is_some_and(|n| n > 0) {
                reasons.push("untracked_files");
            }
            if i.is_some_and(|n| n > 0) {
                reasons.push("ignored_files_outside_build_output");
            }
        }
    }
    // A removable entry never comes out of the tail a `trim`: whatever the census held, the
    // whole worktree goes or nothing does (SPEC-20261201-worktree-remove-confirm).
    if f.removable {
        return ("skip", reasons);
    }
    if f.has_build_output {
        ("trim", reasons)
    } else {
        reasons.push("no_build_output");
        ("skip", reasons)
    }
}

/// Splits the children of a `target/` folder into cargo-owned entries and others. A `target`
/// that is not a real folder — a symlink (possibly to a shared build folder outside the
/// worktree) or a file — has no cargo-owned entries and counts as one file outside the build
/// output, so the plan never trims through it (audit B1 on PR #2557). A folder or an entry that
/// cannot be read is an entry of its own in the second list, so it is never read as empty.
pub fn split_target(target: &Path) -> (Vec<PathBuf>, Vec<String>) {
    /// No file can be called this and be mistaken for a record.
    const UNREADABLE: &str = "?unreadable";
    let (mut cargo, mut other) = (Vec::new(), Vec::new());
    match fs::symlink_metadata(target) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => {
            other.push("target".to_string());
            return (cargo, other);
        }
        Err(_) => return (cargo, other),
    }
    let Ok(rd) = fs::read_dir(target) else {
        other.push(UNREADABLE.to_string());
        return (cargo, other);
    };
    for e in rd {
        let Ok(e) = e else {
            other.push(UNREADABLE.to_string());
            continue;
        };
        let name = e.file_name().to_string_lossy().into_owned();
        let path = e.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            other.push(name);
            continue;
        };
        let owned = if meta.is_dir() {
            name == "tmp"
                || path.join(".cargo-lock").is_file()
                || path.join("CACHEDIR.TAG").is_file()
        } else {
            meta.is_file() && (name == "CACHEDIR.TAG" || name == ".rustc_info.json")
        };
        if owned {
            cargo.push(path);
        } else {
            other.push(name);
        }
    }
    cargo.sort();
    other.sort();
    (cargo, other)
}

/// [`split_target`] as a whole removal reads it (SPEC-20261231-landing-cleanup-same-rules
/// REQ-5, REQ-12): a `check-affected-` receipt folder and its earlier-run copies are records even
/// under a cargo tag, so they move instead of going as build output. The default plan and the
/// sweep read them as [`split_target`] does.
fn records_apart(
    (mut cargo, mut other): (Vec<PathBuf>, Vec<String>),
) -> (Vec<PathBuf>, Vec<String>) {
    cargo.retain(|path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let record = path.is_dir()
            && name
                .strip_prefix("check-affected-")
                .is_some_and(|s| short_hash(s) || run_folder_suffix(s));
        if record {
            other.push(name.to_string());
        }
        !record
    });
    other.sort();
    (cargo, other)
}

/// What cargo did not write directly inside a `target/` folder it tagged (`CACHEDIR.TAG`, as a
/// `--target-dir` root is), worktree-relative: a note or a report put there would go with the
/// folder unread. A profile folder (`.cargo-lock` alone) holds binaries of any name and is not
/// judged.
fn cargo_strangers(wt: &Path) -> Vec<String> {
    const FILES: &[&str] = &[
        "CACHEDIR.TAG",
        ".rustc_info.json",
        ".cargo-lock",
        ".future-incompat-report.json",
        ".rustdoc_fingerprint.json",
    ];
    const FOLDERS: &[&str] = &["doc", "package", "tmp", "cargo-timings", "nextest"];
    let profile = |dir: &Path| dir.join(".cargo-lock").is_file();
    // A `--target` triple folder: its profile folders are one step down.
    let triple =
        |dir: &Path| fs::read_dir(dir).is_ok_and(|rd| rd.flatten().any(|e| profile(&e.path())));
    let shown = |path: &Path| rel_text(path.strip_prefix(wt).unwrap_or(path));
    let mut out = Vec::new();
    // A receipt folder and its earlier-run copies are records, judged as records.
    for root in records_apart(split_target(&wt.join("target"))).0 {
        if !root.join("CACHEDIR.TAG").is_file() {
            continue;
        }
        let Ok(rd) = fs::read_dir(&root) else {
            out.push(shown(&root));
            continue;
        };
        for e in rd {
            let Ok(e) = e else {
                out.push(shown(&root));
                continue;
            };
            let (name, path) = (e.file_name(), e.path());
            let made = match fs::symlink_metadata(&path) {
                Ok(m) if m.is_file() => FILES.iter().any(|f| name == *f),
                Ok(m) if m.is_dir() => {
                    FOLDERS.iter().any(|f| name == *f) || profile(&path) || triple(&path)
                }
                _ => false,
            };
            if !made {
                out.push(shown(&path));
            }
        }
    }
    out.sort();
    out
}

/// The freed file count of a trim (SPEC-20261204-worktree-gc-moai-evidence REQ-8): the regular
/// files the trim paths name — a file entry counts one, a folder counts the files it holds.
/// Links are not followed (the rule [`bytes_under`] walks by); a missing or unreadable path
/// counts nothing. Bounded by `deadline` like [`bytes_under`]: past it the count stops, so the
/// figure is a lower bound.
fn count_files_under(paths: &[PathBuf], deadline: Instant) -> u64 {
    let mut total = 0u64;
    let mut stack: Vec<PathBuf> = Vec::new();
    for p in paths {
        stack.push(p.clone());
        while let Some(path) = stack.pop() {
            if Instant::now() >= deadline {
                return total;
            }
            match fs::symlink_metadata(&path) {
                Ok(m) if m.is_dir() => {
                    if let Ok(rd) = fs::read_dir(&path) {
                        stack.extend(rd.flatten().map(|e| e.path()));
                    }
                }
                Ok(m) if m.is_file() => total += 1,
                _ => {}
            }
        }
    }
    total
}

/// The cargo build folders of `wt` (SPEC-20261129-worktree-build-trim D-10): real folders that
/// hold a real `.cargo-lock` file at `target/<name>` or `target/<name>/<name>`, with no link on
/// the way. `target/tmp` is never looked into, and a `CACHEDIR.TAG` alone makes no build folder:
/// a separate `--target-dir` folder may hold notes beside its build.
fn build_folders(wt: &Path) -> Vec<PathBuf> {
    let real_dir = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    let locked = |p: &Path| fs::symlink_metadata(p.join(".cargo-lock")).is_ok_and(|m| m.is_file());
    let folders = |p: &Path| -> Vec<PathBuf> {
        fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|c| real_dir(c))
            .collect()
    };
    let target = wt.join("target");
    if !real_dir(&target) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for dir in folders(&target) {
        if dir.file_name().is_some_and(|n| n == "tmp") {
            continue;
        }
        if locked(&dir) {
            found.push(dir);
        } else {
            found.extend(folders(&dir).into_iter().filter(|c| locked(c)));
        }
    }
    found.sort();
    found
}

/// Whether the last line of `wt`'s own HEAD log that moved HEAD to another commit records a
/// commit made in `wt` (D-8): a new worktree, or one moved to a tip or another head by a
/// checkout, reset, rebase or fast-forward, has none. `None` when the log cannot be read.
fn own_commit(wt: &Path) -> Option<bool> {
    let gitdir = git_out(wt, &["rev-parse", "--absolute-git-dir"])?;
    let log = fs::read(Path::new(gitdir.trim()).join("logs/HEAD")).ok()?;
    let log = String::from_utf8_lossy(&log);
    let last_move = log.lines().rev().find_map(|line| {
        let (head, message) = line.split_once('\t').unwrap_or((line, ""));
        let mut ids = head.split(' ');
        let (old, new) = (ids.next()?, ids.next()?);
        (old != new).then(|| message.starts_with("commit") || message.contains("Merge made by"))
    });
    Some(last_move.unwrap_or(false))
}

/// The order a [`Pace::trim_place`] run examines linked worktrees in (REQ-7): those with a cargo
/// build folder first, the oldest change in whole days first, within a day more entries in the
/// `deps` folders first. A stable sort keeps the listing order among equals. Only file times and
/// folder listings are read; the ignored-file census waits for the examination.
fn examination_key(wt: &Path, now: u64, installed: bool) -> (bool, Reverse<u64>, Reverse<usize>) {
    let build = build_folders(wt);
    if build.is_empty() && !installed {
        return (true, Reverse(0), Reverse(0));
    }
    let target = wt.join("target");
    let (mut cargo, _) = split_target(&target);
    cargo.extend(build.iter().cloned());
    let days = newest_change(wt, &target, &cargo, None, true)
        .map_or(0, |changed| now.saturating_sub(changed) / 86_400);
    let deps = build
        .iter()
        .filter_map(|folder| fs::read_dir(folder.join("deps")).ok())
        .map(Iterator::count)
        .sum();
    (false, Reverse(days), Reverse(deps))
}

pub(crate) fn git_out(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    scrub_git_env(&mut cmd);
    let out = cmd
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `Some(true)` when `head` is an ancestor of (or equal to) `tip`, `Some(false)` when not.
fn merged(primary: &Path, head: &str, tip: &str) -> Option<bool> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    scrub_git_env(&mut cmd);
    let st = cmd
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(primary)
        .args(["merge-base", "--is-ancestor", head, tip])
        .status()
        .ok()?;
    match st.code() {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

/// Squash-merge test (#2724), network-free: `Some(true)` when every path the branch changed
/// since its merge base with `tip` has, at `tip`, exactly the content it has at `head` (a
/// path the branch deleted is absent at `tip` too). `Some(false)` when one differs or the
/// branch changed nothing (an empty branch is not "merged by squash"); `None` when git
/// failed. Renames are off so a renamed file lists both its old and its new path.
pub fn squash_merged(primary: &Path, head: &str, tip: &str) -> Option<bool> {
    let base = git_out(primary, &["merge-base", head, tip])?;
    let base = base.trim();
    let changed = git_out(
        primary,
        &[
            "diff",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--name-only",
            "-z",
            base,
            head,
        ],
    )?;
    let paths: Vec<String> = changed
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(|p| format!(":(literal){p}"))
        .collect();
    if paths.is_empty() {
        return Some(false);
    }
    let mut cmd = Command::new(crate::program::resolve("git"));
    scrub_git_env(&mut cmd);
    let st = cmd
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(primary)
        .args([
            "diff",
            "--quiet",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            head,
            tip,
            "--",
        ])
        .args(&paths)
        .status()
        .ok()?;
    match st.code() {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

/// The `lsof` options both process scans share: no warnings, no host or port name lookups and no
/// kernel calls that may block. The names of open files and working folders are the same; on a
/// loaded Mac the whole-machine scan drops from about 6 s to under 1 s with them.
const LSOF_CHEAP: [&str; 4] = ["-w", "-n", "-P", "-b"];

/// The longest an `lsof` may run. It takes 0.7 to 6 s on a loaded Mac; a stuck one is stopped and
/// the table is reported as unavailable, which every caller treats as "in use" (it refuses).
const LSOF_TIMEOUT: Duration = Duration::from_secs(60);

/// What the processes this user can see use at one moment: their working folders as written and
/// the files they hold open, canonicalised (`lsof` lists a working folder among the open files).
pub(crate) struct Snapshot {
    cwds: Vec<PathBuf>,
    open: Vec<PathBuf>,
}

/// The working folders and the open files of one `lsof -F fn` listing: a `f` line names the
/// descriptor (`cwd` for a working folder) and the `n` line after it the file. Only names that
/// are absolute paths count as open files; sockets and pipes carry other names.
fn parse_listing(text: &str) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut cwds, mut open) = (Vec::new(), Vec::new());
    let mut in_cwd = false;
    for line in text.lines() {
        if let Some(fd) = line.strip_prefix('f') {
            in_cwd = fd == "cwd";
        } else if let Some(name) = line.strip_prefix('n') {
            if in_cwd {
                cwds.push(PathBuf::from(name));
            }
            if name.starts_with('/') {
                open.push(PathBuf::from(name));
            }
            in_cwd = false;
        } else if line.starts_with('p') {
            in_cwd = false;
        }
    }
    (cwds, open)
}

/// Test builds only: `MOAI_TEST_PROCESS_TABLE` replaces the real table. `real` injects nothing
/// (the test judges a program that uses a folder, so the real scan runs); `empty` is a table
/// nobody uses anything in; any other value is a file with the lines `cwd <path>` (a working
/// folder, also counted as an open file as `lsof` does) and `open <path>`. The outer `Some` says
/// a table was injected; the inner `None` is a table that cannot be read (unavailable).
#[cfg(debug_assertions)]
fn env_injected_table() -> Option<Option<Snapshot>> {
    let v = std::env::var_os("MOAI_TEST_PROCESS_TABLE")?;
    if v == "real" {
        return None;
    }
    if v == "empty" {
        return Some(Some(Snapshot {
            cwds: Vec::new(),
            open: Vec::new(),
        }));
    }
    Some(fs::read_to_string(&v).ok().map(|text| {
        let (mut cwds, mut open) = (Vec::new(), Vec::new());
        for line in text.lines() {
            if let Some(p) = line.strip_prefix("cwd ") {
                cwds.push(PathBuf::from(p));
                open.push(PathBuf::from(p));
            } else if let Some(p) = line.strip_prefix("open ") {
                open.push(PathBuf::from(p));
            }
        }
        Snapshot { cwds, open }
    }))
}

#[cfg(not(debug_assertions))]
fn env_injected_table() -> Option<Option<Snapshot>> {
    None
}

/// The table a read uses in place of the real one: the empty table a unit test holds for its own
/// thread ([`use_empty_table`]), else the one `MOAI_TEST_PROCESS_TABLE` names. A unit test cannot
/// set that variable, which every thread of the process would see.
fn injected_table() -> Option<Option<Snapshot>> {
    #[cfg(test)]
    if thread_table_held() {
        return Some(Some(Snapshot {
            cwds: Vec::new(),
            open: Vec::new(),
        }));
    }
    env_injected_table()
}

#[cfg(test)]
thread_local! {
    static THREAD_EMPTY_TABLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this thread holds an empty process table.
#[cfg(test)]
fn thread_table_held() -> bool {
    THREAD_EMPTY_TABLE.with(|held| held.get())
}

#[cfg(test)]
fn set_thread_table(on: bool) {
    THREAD_EMPTY_TABLE.with(|held| held.set(on));
}

/// The empty table of one unit test's thread, held until this value is dropped.
#[cfg(test)]
struct EmptyTable;

#[cfg(test)]
impl Drop for EmptyTable {
    fn drop(&mut self) {
        set_thread_table(false);
    }
}

/// For a unit test that judges files and folders and not processes: every re-check on this thread
/// reads a table nobody uses anything in, instead of the whole machine through `lsof`.
#[cfg(test)]
fn use_empty_table() -> EmptyTable {
    set_thread_table(true);
    EmptyTable
}

/// The time limit of one `lsof`; a debug build lets a test shorten it.
fn lsof_timeout() -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("MOAI_TEST_LSOF_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        return Duration::from_millis(ms);
    }
    LSOF_TIMEOUT
}

/// One `lsof` listing with the given extra arguments. `None` when it cannot start, prints
/// nothing or does not answer within the time limit (it is stopped then). lsof exits 1 when some
/// processes cannot be read; its listing is still usable, so the exit code is not looked at.
fn lsof_listing(args: &[&str]) -> Option<String> {
    use std::io::Read;
    let mut child = Command::new("lsof")
        .args(LSOF_CHEAP)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    // Read while it runs: a listing is megabytes and a full pipe would stop it.
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + lsof_timeout();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let bytes = reader.join().ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Reads the working folders now: the `/proc` cwd pass on Linux, the cwd descriptors of one
/// `lsof` elsewhere. The open files are not read and their paths are not canonicalised here —
/// the working-folder check never pays for them.
fn read_cwds() -> Option<Vec<PathBuf>> {
    if let Some(injected) = injected_table() {
        return injected.map(|s| s.cwds);
    }
    if Path::new("/proc/self/fd").exists() {
        let mut cwds = Vec::new();
        for e in fs::read_dir("/proc").ok()?.flatten() {
            if let Ok(p) = fs::read_link(e.path().join("cwd")) {
                cwds.push(p);
            }
        }
        return Some(cwds);
    }
    let (cwds, _) = parse_listing(&lsof_listing(&["-a", "-d", "cwd", "-F", "fn"])?);
    Some(cwds)
}

/// Reads the open files now, canonicalised: the `/proc` fd pass on Linux, one machine-wide
/// `lsof` elsewhere. Its listing also names the working folders, which seed the command cache
/// of the working-folder check (a command that asks for both never scans twice for them).
fn read_open() -> Option<(Vec<PathBuf>, Vec<PathBuf>)> {
    let (open, cwds) = if let Some(injected) = injected_table() {
        let s = injected?;
        (s.open, s.cwds)
    } else if Path::new("/proc/self/fd").exists() {
        let mut open = Vec::new();
        for e in fs::read_dir("/proc").ok()?.flatten() {
            if let Ok(fds) = fs::read_dir(e.path().join("fd")) {
                open.extend(fds.flatten().filter_map(|fd| fs::read_link(fd.path()).ok()));
            }
        }
        (open, Vec::new())
    } else {
        // parse_listing answers `(working folders, open files)`; here the open files lead.
        let (listing_cwds, open) = parse_listing(&lsof_listing(&["-F", "fn"])?);
        (open, listing_cwds)
    };
    let open = open
        .into_iter()
        .map(|p| fs::canonicalize(&p).unwrap_or(p))
        .collect();
    Some((open, cwds))
}

/// One answer per command: the slot holds the last successful read, and a later question of
/// the same command answers from it without a new scan. A failed read is not kept, so the
/// next question reads again.
struct OnceCache<T> {
    slot: std::sync::Mutex<Option<std::sync::Arc<T>>>,
}

impl<T> OnceCache<T> {
    const fn new() -> OnceCache<T> {
        OnceCache {
            slot: std::sync::Mutex::new(None),
        }
    }

    /// The last read when there is one, else a new one from `scan`.
    fn get(&self, scan: impl FnOnce() -> Option<T>) -> Option<std::sync::Arc<T>> {
        let mut slot = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = slot.as_ref() {
            return Some(v.clone());
        }
        let v = std::sync::Arc::new(scan()?);
        *slot = Some(v.clone());
        Some(v)
    }
}

static CWDS_CACHE: OnceCache<Vec<PathBuf>> = OnceCache::new();
static OPEN_CACHE: OnceCache<(Vec<PathBuf>, Vec<PathBuf>)> = OnceCache::new();

/// Working directories of the processes this user can see; `None` without a source. The scan
/// reads only the cwd descriptors and runs once per command: the command cache answers the
/// later questions of the same command.
pub fn process_cwds() -> Option<Vec<PathBuf>> {
    CWDS_CACHE.get(read_cwds).map(|v| v.to_vec())
}

/// Paths of the files the processes this user can see hold open (`/proc/*/fd` on Linux,
/// `lsof` elsewhere), canonicalised; `None` without a source. Read only when a caller asks
/// for open files, once per command (the command cache answers a later question of the same
/// command). `apply` reads the files again right before it deletes (#2498); the plan reads them
/// only for a worktree of the place ([`Pace::trim_place`]).
pub(crate) fn open_file_paths() -> Option<Vec<PathBuf>> {
    let pair = OPEN_CACHE.get(read_open)?;
    let (open, cwds) = &*pair;
    // The machine listing also names the working folders: seed the other cache with them,
    // so one command that asks for both never runs two scans for the same information.
    if !cwds.is_empty() {
        let mut slot = CWDS_CACHE.slot.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            *slot = Some(std::sync::Arc::new(cwds.clone()));
        }
    }
    Some(open.to_vec())
}

/// Fresh reads for other modules' right-before-it-moves checks: the same scans [`busy_now`]
/// runs for its own deletions — never the command cache, which holds the table the command
/// read at its start.
pub(crate) fn process_cwds_fresh() -> Option<Vec<PathBuf>> {
    read_cwds()
}

/// The open files read now, not from the command cache (see [`process_cwds_fresh`]).
pub(crate) fn open_file_paths_fresh() -> Option<Vec<PathBuf>> {
    read_open().map(|(open, _)| open)
}

fn unix_secs(t: SystemTime) -> Option<u64> {
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// Newest modification time (Unix seconds) among the change-age proxy paths and `safe_newest`,
/// the newest of the ignored files counted safe to lose (audit B2 on PR #2896). `top` counts
/// the worktree folder itself among the proxies — a created or deleted file shows there; the
/// removal preview leaves it out, because its census reasons already name file activity and
/// the folder alone would answer `recent_change` for exactly the worktree an untracked file
/// was made in (SPEC-20261201-worktree-remove-confirm AC-2).
fn newest_change(
    wt: &Path,
    target: &Path,
    cargo: &[PathBuf],
    safe_newest: Option<u64>,
    top: bool,
) -> Option<u64> {
    let gitdir = git_out(wt, &["rev-parse", "--absolute-git-dir"])?;
    let gitdir = PathBuf::from(gitdir.trim());
    let mut paths = vec![
        gitdir.join("index"),
        gitdir.join("HEAD"),
        gitdir.join("logs/HEAD"),
    ];
    if top {
        paths.push(wt.to_path_buf());
    }
    paths.push(target.to_path_buf());
    for c in cargo {
        paths.push(c.clone());
        paths.push(c.join("deps"));
        paths.push(c.join("incremental"));
    }
    paths
        .iter()
        .filter_map(|p| fs::symlink_metadata(p).ok())
        .filter_map(|m| m.modified().ok())
        .filter_map(unix_secs)
        .chain(safe_newest)
        .max()
}

/// `(untracked, ignored entries outside target/)` from one porcelain status.
pub(crate) fn census(wt: &Path) -> Option<(usize, usize, bool)> {
    let s = git_out(
        wt,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=normal",
            "--ignored=traditional",
        ],
    )?;
    let (mut untracked, mut ignored, mut target_ignored) = (0, 0, false);
    for rec in s.split('\0').filter(|r| r.len() > 3) {
        let (code, path) = rec.split_at(3);
        match code {
            "?? " => untracked += 1,
            "!! " if path == "target/" => target_ignored = true,
            "!! " => ignored += 1,
            _ => {}
        }
    }
    Some((untracked, ignored, target_ignored))
}

/// Ignored files a merged worktree may lose (#2879 D2) — the one table. Regenerable caches,
/// a lane's temporary files and byte-identical copies of the primary checkout's same path
/// (what the worktree include list copied). Anything else keeps the worktree: a `.moai/` report that
/// exists only in the worktree, or differs from the primary's copy, is user data (measured
/// 2026-11-14 on 41 merged worktrees: 34 held a differing file, 6 a file the primary lacks).
const REGENERABLE_DIRS: &[&str] = &["__pycache__", ".ruff_cache", ".pytest_cache", ".mypy_cache"];
const REGENERABLE_EXTS: &[&str] = &["pyc", "pyo"];
const LANE_TEMP_EXTS: &[&str] = &["log"];
/// State the statusline rewrites on its next run (session context use, GitHub counts).
const REGENERABLE_PREFIXES: &[&str] = &[".moai/state/context-usage/", ".moai/state/github/"];
/// More ignored files than this in one worktree and the census is unknown (fail closed).
const IGNORED_FILE_LIMIT: usize = 20_000;

/// How one disposable rule matches a path relative to the worktree, with `/` as the separator.
#[derive(Clone, Copy)]
enum Match {
    /// This one file.
    File(&'static str),
    /// Any file below this folder (the string ends in `/`).
    Folder(&'static str),
    /// Any file below this folder (the string ends in `/`) of the earlier project state folder,
    /// whose name comes from the product's constant and is never spelled here.
    EarlierStateFolder(&'static str),
    /// Any file below a folder of `target/` whose name starts with this.
    TargetFolderStarting(&'static str),
}

/// SPEC-20261211-worktree-remove-disposable-ignored D-1: the ignored files a merged (ancestor)
/// worktree may lose with its removal — the one table, by the user's decision 233. Each rule is an
/// exact file or a folder prefix, never an extension or a bare name, and only a regular file
/// matches. Used by the removal preview and its apply re-check only ([`ignored_split`] with
/// `disposable`); the trim plan and every other caller keep [`ignored_file_is_safe`] alone.
const DISPOSABLE_RULES: &[(&str, Match)] = &[
    // The earlier name of the state folder: the statusline rewrites it on its next run.
    (
        "old_state_github",
        Match::EarlierStateFolder("state/github/"),
    ),
    // Copies the worktree include list made, which the primary has since moved past.
    (
        "local_settings_copy",
        Match::File(".claude/settings.local.json"),
    ),
    ("local_claude_md_copy", Match::File("CLAUDE.local.md")),
    // Results `check affected` writes into the build folder and that are not build output.
    (
        "check_affected_folders",
        Match::TargetFolderStarting("check-affected-"),
    ),
    (
        "hook_test_scratch",
        Match::Folder("target/hook-bash-boundary-tests/"),
    ),
    ("nextest_git_bin", Match::Folder("target/.nextest-git-bin/")),
    // Stand-in tools `check affected` writes for its Windows run, and the editor's cargo check
    // output: both are made again by the next run (SPEC-20261221-gc-plan-merged-clean REQ-6).
    (
        "windows_stand_ins",
        Match::Folder("target/windows-stand-ins/"),
    ),
    ("flycheck_cache", Match::Folder("target/flycheck0/")),
    ("astro_cache", Match::Folder("docs-site/.astro/")),
    // The built site: `docs-site` builds it again.
    ("docs_site_dist", Match::Folder("docs-site/dist/")),
    (
        "check_flaky_log",
        Match::File(".moai/local/check-flaky.jsonl"),
    ),
    // The SPEC trailer cache the trailer guard rewrites on its next run
    // (SPEC-20261231-landing-cleanup-same-rules REQ-6).
    (
        "spec_trailer_cache",
        Match::File(".moai/local/cache/spec-trailers.json"),
    ),
];

/// The name of the disposable rule `shown` (a path relative to the worktree, `/`-separated)
/// matches, if any.
fn disposable_rule(shown: &str) -> Option<&'static str> {
    DISPOSABLE_RULES.iter().find_map(|(name, m)| {
        let hit = match m {
            Match::File(f) => shown == *f,
            Match::Folder(p) => shown.starts_with(p) && shown.len() > p.len(),
            Match::EarlierStateFolder(p) => shown
                .strip_prefix(crate::state_root::EARLIER_PROJECT_DIR)
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|rest| rest.starts_with(p) && rest.len() > p.len()),
            Match::TargetFolderStarting(start) => shown
                .strip_prefix("target/")
                .and_then(|rest| rest.split_once('/'))
                .is_some_and(|(dir, file)| {
                    dir.starts_with(start)
                        && !file.is_empty()
                        // A folder of the receipt form is the evidence SPEC's: it is disposable
                        // only once the classifier recognized it ([`disposable_split`]).
                        && !dir.strip_prefix("check-affected-").is_some_and(short_hash)
                        // A `.run-<n>` folder of a receipt is a record too: the classifier moves
                        // it (REQ-6), and the table never deletes it.
                        && !dir.strip_prefix("check-affected-").is_some_and(run_folder_suffix)
                }),
        };
        hit.then_some(*name)
    })
}

/// One entry below a disposable folder: a regular file, or — only under the rule
/// `nextest_git_bin`, whose folder holds a link to the real `git` — a link, judged by its own
/// metadata and never followed (SPEC-20261221-gc-plan-merged-clean REQ-2, REQ-3). A link under
/// any other rule, and a special file under every rule, is not disposable.
fn disposable_entry_ok(path: &Path, rule: &str) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|m| m.is_file() || (rule == "nextest_git_bin" && m.file_type().is_symlink()))
}

/// A `target/` entry that is a lane's own temporary folder: `agent-9`, `agent9`, `lane-3`.
pub(crate) fn lane_temp_dir(name: &str) -> bool {
    ["agent", "lane"].iter().any(|p| {
        name.strip_prefix(p).is_some_and(|rest| {
            let digits = rest.strip_prefix('-').unwrap_or(rest);
            !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
        })
    })
}

/// Whether every component of `rel` below `base` exists and is no link (a Windows junction
/// included). Asked right before a path is compared, moved or deleted: a check of the last name
/// alone follows a parent that is a link.
fn no_link_on_the_way(base: &Path, rel: &Path) -> bool {
    let mut at = base.to_path_buf();
    rel.components().all(|c| {
        at.push(c);
        fs::symlink_metadata(&at).is_ok_and(|m| !m.file_type().is_symlink())
    })
}

/// `file` has a copy of its bytes in the `primary` checkout at `rel`. A link on the way to the
/// copy makes it no copy: it can lead back to `file` itself.
fn same_bytes(file: &Path, primary: &Path, rel: &Path) -> bool {
    let copy = primary.join(rel);
    let (Ok(ma), Ok(mb)) = (fs::symlink_metadata(file), fs::symlink_metadata(&copy)) else {
        return false;
    };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() || !no_link_on_the_way(primary, rel) {
        return false;
    }
    matches!((fs::read(file), fs::read(&copy)), (Ok(x), Ok(y)) if x == y)
}

/// A worktree-relative path as `/`-separated text. Only Windows separates with a backslash; on
/// Unix it is part of a name, and replacing it would let a file match a rule of another path.
fn rel_text(rel: &Path) -> String {
    let text = rel.to_string_lossy();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    }
}

/// Inside a `node_modules`, `.next`, `.turbo` or `.astro` that no walk accepted (an accepted one
/// is skipped before its files are read). The top-level `node_modules` has its own arm
/// (`install_folder`) and a path the disposable table names stays the table's.
fn in_refused_install(shown: &str) -> bool {
    !shown.starts_with("node_modules/")
        && disposable_rule(shown).is_none()
        && shown
            .split('/')
            .any(|c| matches!(c, "node_modules" | ".next" | ".turbo" | ".astro"))
}

/// One ignored file (path relative to the worktree): safe to lose, or kept.
fn ignored_file_is_safe(wt: &Path, primary: &Path, rel: &Path) -> bool {
    let path = wt.join(rel);
    if fs::symlink_metadata(&path).map_or(true, |m| !m.is_file()) {
        return false; // links and special files are never counted safe
    }
    let regenerable = rel.components().any(|c| {
        REGENERABLE_DIRS
            .iter()
            .any(|d| c.as_os_str() == std::ffi::OsStr::new(d))
    });
    let ext = rel.extension().and_then(|e| e.to_str()).unwrap_or("");
    let shown = rel_text(rel);
    regenerable
        || REGENERABLE_PREFIXES.iter().any(|p| shown.starts_with(p))
        || REGENERABLE_EXTS.contains(&ext)
        || LANE_TEMP_EXTS.contains(&ext)
        || same_bytes(&path, primary, rel)
}

/// The files under `top` (not following links), walked within the shared `seen` limit. A
/// `.git` entry (a nested clone or linked worktree, folder or file) is not walked into but
/// returned in `git_marks`. `None` past [`IGNORED_FILE_LIMIT`] or when a folder cannot be read.
fn walk_files(
    top: PathBuf,
    seen: &mut usize,
    git_marks: &mut Vec<PathBuf>,
) -> Option<Vec<PathBuf>> {
    let mut files = Vec::new();
    if !fs::symlink_metadata(&top).is_ok_and(|m| m.is_dir()) {
        files.push(top);
        return Some(files);
    }
    let mut stack = vec![top];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).ok()? {
            let e = e.ok()?;
            let p = e.path();
            // Any case: a case-insensitive file system gives `.GIT` to git as `.git`.
            if e.file_name().eq_ignore_ascii_case(".git") {
                git_marks.push(p);
            } else if fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) {
                stack.push(p);
            } else {
                files.push(p);
            }
            *seen += 1;
            if *seen > IGNORED_FILE_LIMIT {
                return None;
            }
        }
    }
    Some(files)
}

/// A credential file name (REQ-8): the shared rule of `check_tree` on the file's own name, or a
/// secret-shaped component anywhere in the worktree-relative path.
fn credential_named(shown: &str) -> bool {
    let name = shown.rsplit('/').next().unwrap_or(shown);
    crate::check_tree::secret_name_here(name) || crate::go_state::has_secret_component(shown)
}

/// Whether an ignored entry of `wt` is a folder the accepted-folder rule may take (REQ-7): its
/// last name is `node_modules`, `.next`, `.turbo` or `.astro`, and no disposable rule names the
/// folder (the table is asked first, so `docs-site/.astro/` stays the table's).
fn accepted_folder_name(entry: &str) -> bool {
    if entry.starts_with("target/") {
        return false;
    }
    let last = entry.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    matches!(last, "node_modules" | ".next" | ".turbo" | ".astro")
        && disposable_rule(&format!("{entry}x")).is_none()
}

/// The ignored entries of `wt` the accepted-folder rule may judge (REQ-7), from one porcelain
/// status: the `!!` entries ending in `node_modules`, `.next`, `.turbo` or `.astro` that no
/// disposable rule names, trailing slash kept as git lists them. The top-level `node_modules`
/// is not among them: the plan judges it through [`accepted_install`] as the plan's own
/// `rebuildable_install` record. `None` when git fails.
fn install_candidates(wt: &Path) -> Option<Vec<String>> {
    let s = git_out(
        wt,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=normal",
            "--ignored=traditional",
        ],
    )?;
    let mut found = Vec::new();
    for rec in s.split('\0').filter(|r| r.len() > 3) {
        let (code, entry) = rec.split_at(3);
        if code == "!! "
            && entry.ends_with('/')
            && entry != "node_modules/"
            && accepted_folder_name(entry)
        {
            found.push(entry.to_string());
        }
    }
    found.sort();
    Some(found)
}

/// The ignored files of `wt` outside its cargo build output, split into a safe count, the
/// kept paths and the newest modification time among the safe files (#2879 D2; audit B1·B2
/// on PR #2896). `preserved` are the non-cargo entries of `target/`; a lane's temporary
/// folder there is walked and its files are safe. A `.git` anywhere (a nested clone or
/// worktree) and another worktree of this clone inside `wt` are kept. `None` when git fails
/// or there are too many files.
///
/// With `disposable` (the removal judgement of a landing and of the removal preview and its
/// apply re-check, for a merged worktree only; SPEC-20261211-worktree-remove-disposable-ignored,
/// shared with the landing by SPEC-20261231-landing-cleanup-same-rules REQ-1) a regular file
/// that [`disposable_rule`] names is neither kept nor counted safe: it goes into
/// [`IgnoredSplit::disposed`] with its rule, and its modification time still counts toward the
/// newest time (D-5). A `target/` folder of the table is walked and is disposable only whole —
/// one file that matches no rule, a link, or a `.git` inside keeps the folder, as it is kept
/// today.
///
/// The order per entry (SPEC-20261231-landing-cleanup-same-rules REQ-8): a regular file with
/// the same bytes as the primary checkout's file at the same path is safe; then an entry with a
/// credential file name is kept and named as the split's `secret`, before any other safe or
/// disposable rule.
///
/// `skip` names the accepted folders (entries as git lists them, trailing slash): exactly those
/// entries are neither walked nor counted.
pub(crate) fn ignored_split(
    wt: &Path,
    primary: &Path,
    preserved: &[String],
    disposable: bool,
    skip: &[String],
) -> Option<IgnoredSplit> {
    let s = git_out(
        wt,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=normal",
            "--ignored=traditional",
        ],
    )?;
    let (mut safe, mut kept, mut seen) = (0usize, Vec::new(), 0usize);
    let (mut git_marks, mut safe_files) = (Vec::new(), Vec::new());
    let mut disposed_files: Vec<PathBuf> = Vec::new();
    let (mut disposed, mut rules): (Vec<String>, Vec<&'static str>) = (Vec::new(), Vec::new());
    let mut secret: Option<String> = None;
    for rec in s.split('\0').filter(|r| r.len() > 3) {
        let (code, entry) = rec.split_at(3);
        if code != "!! " || entry == "target/" || skip.iter().any(|s| s == entry) {
            continue;
        }
        let top = wt.join(entry.trim_end_matches('/'));
        for f in walk_files(top, &mut seen, &mut git_marks)? {
            let rel = f.strip_prefix(wt).ok()?.to_path_buf();
            let shown = rel_text(&rel);
            // REQ-2: the removal judgement keeps what it cannot vouch for, whatever its bytes
            // are: an entry that is no regular file (the link of `nextest_git_bin` excepted) and
            // anything inside an install or build folder no walk accepted.
            let doubt = disposable
                && (in_refused_install(&shown)
                    || !(fs::symlink_metadata(&f).is_ok_and(|m| m.is_file())
                        || (disposable_rule(&shown) == Some("nextest_git_bin")
                            && disposable_entry_ok(&f, "nextest_git_bin"))));
            // The same bytes as the primary's copy first: a same-bytes `.env` is safe (D-6, B).
            let same_as_primary = same_bytes(&f, primary, &rel);
            if same_as_primary && !doubt {
                safe += 1;
                safe_files.push(f);
            } else if disposable && !same_as_primary && credential_named(&shown) {
                // A credential name keeps the worktree with `secret_name` and the path alone,
                // before any other safe or disposable rule (REQ-8).
                kept.push(shown.clone());
                if secret.is_none() {
                    secret = Some(shown);
                }
            } else if doubt {
                kept.push(shown);
            } else if ignored_file_is_safe(wt, primary, &rel) {
                safe += 1;
                safe_files.push(f);
            } else if let Some(rule) = disposable
                .then(|| disposable_rule(&shown))
                .flatten()
                .filter(|_| fs::symlink_metadata(&f).is_ok_and(|m| m.is_file()))
            {
                rules.push(rule);
                disposed.push(shown);
                disposed_files.push(f);
            } else {
                kept.push(rel.to_string_lossy().into_owned());
            }
        }
    }
    for name in preserved {
        let dir = wt.join("target").join(name);
        let is_dir = fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir());
        if lane_temp_dir(name) && is_dir {
            // Audit B1 on PR #2896: the lane folder is walked like any other ignored folder, and
            // the same per-file order holds (REQ-8): the primary's same-bytes copy is safe, then
            // a credential-named file keeps the worktree.
            let files = walk_files(dir, &mut seen, &mut git_marks)?;
            for f in files {
                let rel = f.strip_prefix(wt).ok()?.to_path_buf();
                let shown = rel_text(&rel);
                if same_bytes(&f, primary, &rel) {
                    safe += 1;
                    safe_files.push(f);
                } else if disposable && credential_named(&shown) {
                    kept.push(shown.clone());
                    if secret.is_none() {
                        secret = Some(shown);
                    }
                } else if disposable && !fs::symlink_metadata(&f).is_ok_and(|m| m.is_file()) {
                    // REQ-2: a link or a special file is no file of the lane's notes.
                    kept.push(shown);
                } else {
                    safe += 1;
                    safe_files.push(f);
                }
            }
        } else if let Some(folder_rule) = disposable
            .then(|| disposable_rule(&format!("target/{name}/x")))
            .flatten()
            .filter(|_| is_dir)
        {
            let mut inner_marks = Vec::new();
            let files = walk_files(dir, &mut seen, &mut inner_marks)?;
            // REQ-8: a credential-named file keeps the worktree before any disposable rule, so a
            // folder that holds one is not wholly disposable.
            let whole = inner_marks.is_empty()
                && files.iter().all(|f| {
                    f.strip_prefix(wt).ok().is_some_and(|rel| {
                        let shown = rel_text(rel);
                        !credential_named(&shown)
                            && disposable_rule(&shown)
                                .is_some_and(|rule| disposable_entry_ok(f, rule))
                    })
                });
            if whole {
                rules.push(folder_rule);
                disposed.push(format!("target/{name}"));
                disposed_files.extend(files);
            } else {
                kept.push(format!("target/{name}"));
                // REQ-8: a credential-named file inside a kept preserved entry names the path.
                if disposable && secret.is_none() {
                    for f in &files {
                        let rel = f.strip_prefix(wt).ok()?.to_path_buf();
                        let shown = rel_text(&rel);
                        // D-6 (B): the primary's same-bytes copy is no secret to name.
                        if credential_named(&shown) && !same_bytes(f, primary, &rel) {
                            kept.push(shown.clone());
                            secret = Some(shown);
                            break;
                        }
                    }
                }
            }
        } else {
            kept.push(format!("target/{name}"));
            // REQ-8: a credential-named file inside a kept preserved entry names the path, and
            // the entry is never a record that moves ([`evidence_kind`] refuses it too).
            if disposable && secret.is_none() {
                let mut marks = Vec::new();
                if let Some(inner) = walk_files(dir, &mut seen, &mut marks) {
                    for f in inner {
                        let rel = f.strip_prefix(wt).ok()?.to_path_buf();
                        let shown = rel_text(&rel);
                        if credential_named(&shown) && !same_bytes(&f, primary, &rel) {
                            kept.push(shown.clone());
                            secret = Some(shown);
                            break;
                        }
                    }
                }
            }
        }
    }
    for g in &git_marks {
        kept.push(g.strip_prefix(wt).ok()?.to_string_lossy().into_owned());
    }
    // Another worktree of this clone inside `wt` (in a lane folder, a cargo folder, anywhere)
    // goes with it on removal, so it keeps `wt`.
    let listing = git_out(wt, &["worktree", "list", "--porcelain"])?;
    let here = fs::canonicalize(wt).unwrap_or_else(|_| wt.to_path_buf());
    for e in parse_worktree_list(&listing) {
        let p = fs::canonicalize(&e.path).unwrap_or(e.path);
        if p != here && p.starts_with(&here) {
            kept.push(p.strip_prefix(&here).ok()?.to_string_lossy().into_owned());
        }
    }
    let newest_of = |files: &[PathBuf]| {
        files
            .iter()
            .filter_map(|f| fs::symlink_metadata(f).ok())
            .filter_map(|m| m.modified().ok())
            .filter_map(unix_secs)
            .max()
    };
    let newest = newest_of(&safe_files);
    let disposed_newest = newest_of(&disposed_files);
    kept.sort();
    kept.dedup();
    rules.sort_unstable();
    rules.dedup();
    Some(IgnoredSplit {
        safe,
        kept,
        newest,
        disposed,
        disposed_newest,
        rules,
        secret,
    })
}

/// What [`ignored_split`] read: the safe count, the kept paths, the newest modification time
/// among the safe files, and — only with `disposable` — the disposed entries (a
/// file's path, or `target/<folder>` for a whole disposable folder, in the form the kept list
/// uses) with the sorted, distinct names of the rules that matched. `secret` names the one
/// credential-named entry that keeps the worktree (REQ-8), when there is one.
pub(crate) struct IgnoredSplit {
    pub(crate) safe: usize,
    pub(crate) kept: Vec<String>,
    pub(crate) newest: Option<u64>,
    pub(crate) disposed: Vec<String>,
    /// The newest modification time among the disposed files: they still count toward the
    /// recent-change window (D-5) unless the evidence classifier takes the entries over.
    pub(crate) disposed_newest: Option<u64>,
    pub(crate) rules: Vec<&'static str>,
    pub(crate) secret: Option<String>,
}

/// [`ignored_split`] with the disposable table on, for a merged worktree of the removal preview
/// or its apply re-check, or of a landing (SPEC-20261231-landing-cleanup-same-rules REQ-1),
/// with the evidence SPEC's classifier applied (SPEC-20261211-worktree-remove-disposable-ignored
/// D-2): when the kept and disposed entries together are all moai evidence, the evidence path
/// keeps them — its receipts are moved, never dropped — and nothing is disposed. A receipt the
/// classifier does not recognize (another head named in its summary, a missing record) stays
/// kept, as the evidence SPEC pins. There is no road from a recognized receipt to the disposed
/// list any more: a receipt beside disposable files only is moved, never deleted (D-1 of
/// SPEC-20261231-landing-cleanup-same-rules).
///
/// Without a `tip` or a `reports` folder nothing is recognized, so every receipt-form folder
/// stays kept (fail closed).
fn disposable_split(
    wt: &Path,
    primary: &Path,
    preserved: &[String],
    tip: Option<&str>,
    reports: Option<&Path>,
    skip: &[String],
) -> Option<IgnoredSplit> {
    let mut split = ignored_split(wt, primary, preserved, true, skip)?;
    let Some(tip) = tip else {
        return Some(split);
    };
    let mut all = split.kept.clone();
    all.extend(split.disposed.iter().cloned());
    if !all.is_empty() && evidence_moves(wt, &all, reports, primary, tip, true).is_some() {
        split.kept = all;
        split.disposed.clear();
        split.disposed_newest = None;
        split.rules.clear();
    }
    Some(split)
}

// ---- moai evidence recognition (SPEC-20261204-worktree-gc-moai-evidence REQ-1, REQ-2,
// D-1, D-3). A kept entry is evidence only by its record, never its name alone; every entry
// that fails its rule, and every entry the rules do not name (`.git` marks, nested
// worktrees), stays a human kept entry — fail closed. The removal preview of an
// ancestor-merged worktree alone (`notes`) also takes a lane's records: a loose file of
// `target/`, a notes folder and the later receipt forms
// (SPEC-20261222-worktree-remove-merged-records). The summary word rules are re-implemented
// here because the receipt judge (`src/card/ready_receipt.rs`) is private and outside this
// card's write scope.

/// One recognized evidence entry of a worktree and where the apply of its plan moves it
/// (REQ-2).
#[derive(Clone, Debug)]
pub(crate) struct EvidenceMove {
    /// Which record recognized the entry: `check_affected`, `audit` or `submit` (D-1).
    pub kind: &'static str,
    /// The entry's path relative to the worktree (`target/check-affected-<12hex>`).
    pub source: String,
    /// The absolute destination under the project's reports folder (D-3).
    pub destination: PathBuf,
}

/// A 12-character hex commit abbreviation: the suffix shape of `check-affected-` and
/// `submit-` folders, and of the `base=`/`head=` words a summary line carries.
fn short_hash(s: &str) -> bool {
    s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The `<12hex>.run-<n>` suffix of a receipt's earlier-run copy: a 12-hex head, a `.run-`
/// separator and a run number.
fn run_folder_suffix(s: &str) -> bool {
    let Some((head, run)) = s.split_once(".run-") else {
        return false;
    };
    short_hash(head) && !run.is_empty() && run.bytes().all(|b| b.is_ascii_digit())
}

/// The word rules a genuine `check affected` summary line holds, checked against `head12`,
/// the 12-hex suffix of the receipt folder: one line, first word `check-affected`, a `head=`
/// word equal to the suffix, a 12-hex `base=` word, the `result=` word last, and never
/// `selection=lane` (a `--lane` run checks only a part — the same rule the receipt judge of
/// `src/card/ready_receipt.rs` applies). With `later`, a reused result also reads: exactly one
/// `result=` word with only `reused_of=` and `reuse_wait=` words after it
/// (SPEC-20261222-worktree-remove-merged-records REQ-2).
fn is_receipt_summary(text: &str, head12: &str, later: bool) -> bool {
    let line = text.strip_suffix('\n').unwrap_or(text);
    if line.contains('\n') {
        return false;
    }
    let words: Vec<&str> = line.split(' ').collect();
    if words.first() != Some(&"check-affected") || words.contains(&"selection=lane") {
        return false;
    }
    let head = words.iter().find_map(|w| w.strip_prefix("head="));
    let base = words.iter().find_map(|w| w.strip_prefix("base="));
    let verdict_last = words
        .last()
        .and_then(|w| w.strip_prefix("result="))
        .is_some_and(|verdict| !verdict.is_empty());
    let reused = || {
        crate::card::ready_receipt::result_of(&words).is_ok_and(|v| !v.is_empty())
            && words
                .iter()
                .skip_while(|w| !w.starts_with("result="))
                .skip(1)
                .all(|w| w.starts_with("reused_of=") || w.starts_with("reuse_wait="))
    };
    head == Some(head12) && base.is_some_and(short_hash) && (verdict_last || (later && reused()))
}

/// The labels a `submit-<12hex>` gate log of any generation may carry
/// (SPEC-20261221-gc-plan-merged-clean REQ-4): read from the file names of the earlier forms,
/// never from their contents. A label the table does not list keeps the folder a human entry.
const SUBMIT_GATE_LABELS: &[&str] = &[
    "diff_check",
    "fmt",
    "ops_rustfmt",
    "tables",
    "trailers",
    "check_affected",
];

/// Files an earlier `check affected` generation left beside its step logs: the per-OS result
/// notes of the Actions run. Real files only.
const EARLIER_RECEIPT_FILES: &[&str] = &["os-windows.txt", "os-macos.txt", "os-linux.txt"];

/// Whether `name` is `NN-<label>.log` of a listed submit gate label, `NN` two digits.
fn is_submit_gate_log(name: &str) -> bool {
    let Some((num, rest)) = name.split_once('-') else {
        return false;
    };
    let Some(label) = rest.strip_suffix(".log") else {
        return false;
    };
    num.len() == 2 && num.bytes().all(|b| b.is_ascii_digit()) && SUBMIT_GATE_LABELS.contains(&label)
}

/// One entry a genuine receipt folder may hold (REQ-1): a step log `NN-<label>.log` — the
/// name `check affected` writes, a two-digit position and a lowercase label (letters,
/// digits, underscores; the writer maps `:` and `/` to `_`), the `summary.txt` the word
/// rules read, the optional `heavy-slot.log` and `flaky.txt`, and the optional
/// `windows-stand-ins/` folder. Files must be real files and the folder a real directory —
/// no link on the way. With `later`, also the downloaded `actions-artifacts/` and
/// `os-artifacts/` folders, the `merged-NN.log` files and a step label holding `-`
/// (SPEC-20261222-worktree-remove-merged-records REQ-1); what those folders hold is the
/// caller's walk ([`receipt_folder`]). Anything else makes the receipt folder a human entry.
fn is_receipt_child(entry: fs::DirEntry, later: bool) -> bool {
    let path = entry.path();
    let real = |file: bool| {
        fs::symlink_metadata(&path).is_ok_and(|m| if file { m.is_file() } else { m.is_dir() })
    };
    let name = entry.file_name();
    let name = name.to_string_lossy();
    if name == "summary.txt"
        || name == "heavy-slot.log"
        || name == "flaky.txt"
        || EARLIER_RECEIPT_FILES.contains(&name.as_ref())
    {
        return real(true);
    }
    if name == "windows-stand-ins" {
        return real(false);
    }
    if later && (name == "actions-artifacts" || name == "os-artifacts") {
        return real(false);
    }
    let Some(step) = name.strip_suffix(".log") else {
        return false;
    };
    let Some((num, label)) = step.split_once('-') else {
        return false;
    };
    let two_digits = |n: &str| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit());
    if later && num == "merged" {
        return two_digits(label) && real(true);
    }
    two_digits(num)
        && !label.is_empty()
        && label.bytes().all(|b| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || b == b'_'
                || b == b'.'
                || (later && b == b'-')
        })
        && real(true)
}

/// Whether the `check-affected-<head12>` folder `dir` is a receipt: a summary of its head, or
/// for a folder without one a head on the integration line, and only receipt entries. `later`
/// reads the forms of SPEC-20261222-worktree-remove-merged-records too.
fn receipt_folder(dir: &Path, head12: &str, primary: &Path, tip: &str, later: bool) -> bool {
    let summary = dir.join("summary.txt");
    if fs::symlink_metadata(&summary).is_ok_and(|m| m.is_file()) {
        let Ok(bytes) = fs::read(&summary) else {
            return false;
        };
        if !is_receipt_summary(&String::from_utf8_lossy(&bytes), head12, later) {
            return false;
        }
    } else if merged(primary, head12, tip) != Some(true) {
        // An earlier generation wrote no summary: the head the folder names must be on the
        // integration line, where its checked work is, and no other record is read
        // (SPEC-20261221-gc-plan-merged-clean REQ-4).
        return false;
    }
    fs::read_dir(dir).is_ok_and(|mut rd| rd.all(|e| e.is_ok_and(|e| is_receipt_child(e, later))))
}

/// An ignored regular file below a real `docs/` folder (REQ-6): every path component from
/// `docs` down to the file is a real folder (no link on the way) and the file itself is a
/// regular file.
fn docs_record(wt: &Path, rel: &str) -> bool {
    let mut cur = wt.to_path_buf();
    let comps: Vec<&std::ffi::OsStr> = Path::new(rel).components().map(|c| c.as_os_str()).collect();
    for (at, comp) in comps.iter().enumerate() {
        cur.push(comp);
        let Ok(meta) = fs::symlink_metadata(&cur) else {
            return false;
        };
        if at + 1 == comps.len() {
            return meta.is_file();
        }
        if !meta.is_dir() {
            return false;
        }
    }
    false
}

/// The record one kept entry carries, or `None` when it stays a human kept entry (REQ-1,
/// D-1): a `check-affected-<12hex>` folder by its summary line and its folder shapes; an
/// `audit-<name>` folder by a real `findings.json` that parses to the review-check schema
/// (`schema_version` 1, a `findings` array); a `submit-<12hex>` folder when its commit is an
/// ancestor of the integration `tip` and the folder holds exactly the five gate logs.
/// `primary` is the primary checkout, for that ancestor test ([`merged`]). With `notes`, a
/// regular file directly in `target/`, a folder of plain files and an `audit-` folder without
/// `findings.json` are a lane's notes, a receipt's `.run-<n>` copy is a record
/// (SPEC-20261231-landing-cleanup-same-rules REQ-6), and an ignored regular file below a real
/// `docs/` folder is a `docs_copy` record. Nothing is read through a linked `target`.
fn evidence_kind(
    wt: &Path,
    rel: &str,
    primary: &Path,
    tip: &str,
    notes: bool,
) -> Option<&'static str> {
    // REQ-6: a `docs/` excerpt is a record, whatever it is named — for the removal judgement
    // only (REQ-12), and never a file of a folder no walk accepted (REQ-2).
    if rel.starts_with("docs/") {
        return (notes && !in_refused_install(rel) && docs_record(wt, rel)).then_some("docs_copy");
    }
    let name = rel.strip_prefix("target/")?;
    if name.contains('/') {
        return None; // preserved `target/` entries are direct children; a deeper path is human
    }
    // A `.git` mark is never a record, whether it is a file or a folder.
    if name.eq_ignore_ascii_case(".git") {
        return None;
    }
    let target = wt.join("target");
    if !fs::symlink_metadata(&target).is_ok_and(|m| m.is_dir()) {
        return None;
    }
    let dir = target.join(name);
    // A link or a special file is never recognized, so a plan never reads through one. A loose
    // file is a record only for the removal judgement, and a credential-named one is never a
    // record (REQ-8).
    let meta = fs::symlink_metadata(&dir).ok()?;
    if meta.is_file() {
        return (notes && !credential_named(name)).then_some("lane_notes");
    }
    if !meta.is_dir() {
        return None;
    }
    if let Some(head12) = name.strip_prefix("check-affected-") {
        if short_hash(head12) {
            // A folder that needs a later form is walked whole: a link, a special file or a
            // `.git` entry anywhere in it keeps it.
            (receipt_folder(&dir, head12, primary, tip, false)
                || (notes
                    && receipt_folder(&dir, head12, primary, tip, true)
                    && lane_notes_folder(&dir)))
            .then_some("check_affected")
        } else if notes && run_folder_suffix(head12) && lane_notes_folder(&dir) {
            // REQ-6: a receipt's earlier-run copy of plain files and folders is a record, moved
            // whole like the lane's notes.
            Some("lane_notes")
        } else {
            None
        }
    } else if name.starts_with("audit-") {
        let findings = dir.join("findings.json");
        match fs::symlink_metadata(&findings) {
            Ok(m) if m.is_file() => {
                let parsed: Value = serde_json::from_slice(&fs::read(&findings).ok()?).ok()?;
                let schema = parsed.get("schema_version").and_then(Value::as_u64);
                (schema == Some(1)
                    && parsed.get("findings").is_some_and(Value::is_array)
                    && (!notes || lane_notes_folder(&dir)))
                .then_some("audit")
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                (notes && lane_notes_folder(&dir)).then_some("lane_notes")
            }
            _ => None,
        }
    } else if let Some(head12) = name.strip_prefix("submit-") {
        if !short_hash(head12) || merged(primary, head12, tip) != Some(true) {
            return None;
        }
        // The five gate logs of today and the earlier forms of the same record: a gate log is
        // `NN-<label>.log` with a label the table lists, every entry a real file, at least one
        // (SPEC-20261221-gc-plan-merged-clean REQ-4, REQ-5).
        let mut have = 0usize;
        for e in fs::read_dir(&dir).ok()? {
            let e = e.ok()?;
            let real_file = fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_file());
            if !real_file || !is_submit_gate_log(&e.file_name().to_string_lossy()) {
                return None;
            }
            have += 1;
        }
        (have > 0).then_some("submit")
    } else if notes && disposable_rule(&format!("target/{name}/x")).is_none() {
        // SPEC-20261221-gc-plan-merged-clean REQ-9: only the removal preview of an ancestor-merged
        // worktree asks for this class. A folder no rule names is a lane's notes and logs: moved
        // whole to the reports folder like the other evidence, never deleted, and only when it is
        // plain files and folders — a link, a special file or a `.git` inside keeps it human. A
        // folder a disposable rule names is that rule's, deleted and never moved.
        lane_notes_folder(&dir).then_some("lane_notes")
    } else {
        None
    }
}

/// Whether `dir` holds only real files and folders, no `.git` mark, no credential-named file
/// (REQ-8: a notes folder that holds one is not a record) and few enough of them to be walked
/// ([`IGNORED_FILE_LIMIT`]). Nothing is followed and nothing is read.
fn lane_notes_folder(dir: &Path) -> bool {
    let (mut seen, mut marks) = (0usize, Vec::new());
    walk_files(dir.to_path_buf(), &mut seen, &mut marks).is_some_and(|files| {
        marks.is_empty()
            && files.iter().all(|f| {
                fs::symlink_metadata(f).is_ok_and(|m| m.is_file())
                    && f.file_name()
                        .is_some_and(|n| !credential_named(&n.to_string_lossy()))
            })
    })
}

/// The project's reports folder, named after the folder of the `primary` checkout — whatever
/// form the project argument took (SPEC-20261222-worktree-remove-apply-recheck REQ-3) — under
/// the plan's own `home` when the caller gave one and the process environment's otherwise (the
/// resolution [`work_roots`] already uses). `Err` says why when no home resolves or the folder
/// has no usable name: every worktree then keeps today's decision (fail closed, REQ-2, REQ-4).
fn evidence_reports_dir(home: Option<&Path>, primary: &Path) -> Result<PathBuf> {
    let home = match home {
        Some(h) => h.to_path_buf(),
        None => crate::home_workdir::home()?,
    };
    crate::home_workdir::reports_dir(&home, primary)
}

/// The evidence moves of one worktree: every kept entry recognized and placed under
/// `reports/worktree-evidence/<worktree folder>/<original relative path>` (D-3). `None` when
/// the reports folder is unresolved or one kept entry stays human — one human entry keeps
/// today's skip (REQ-2, REQ-4).
fn evidence_moves(
    wt: &Path,
    kept: &[String],
    reports: Option<&Path>,
    primary: &Path,
    tip: &str,
    notes: bool,
) -> Option<Vec<EvidenceMove>> {
    let reports = reports?;
    let folder = wt.file_name()?.to_str()?;
    // Moving a file git tracks would leave the worktree changed, so one keeps it. An unread
    // index keeps it too. The `docs/` records of SPEC-20261231-landing-cleanup-same-rules
    // (REQ-6) are checked against the index like the `target/` ones.
    let tracked = if notes {
        git_out(wt, &["ls-files", "-z", "--", "target", "docs"])?
    } else {
        String::new()
    };
    let mut out = Vec::with_capacity(kept.len());
    for rel in kept {
        if tracked.split('\0').any(|t| Path::new(t).starts_with(rel)) {
            return None;
        }
        let kind = evidence_kind(wt, rel, primary, tip, notes)?;
        let destination = reports.join("worktree-evidence").join(folder).join(rel);
        out.push(EvidenceMove {
            kind,
            source: rel.clone(),
            destination,
        });
    }
    Some(out)
}

/// The candidate JSON of an entry's evidence moves: every pair with its kind, source and
/// destination (uncapped — the digest and a later apply need them all, REQ-2), `null` for a
/// candidate that is not evidence-only.
fn evidence_moves_json(f: &Facts) -> Value {
    if !f.evidence_only {
        return Value::Null;
    }
    Value::Array(
        f.evidence
            .iter()
            .map(|m| {
                json!({
                    "kind": m.kind,
                    "source": m.source,
                    "destination": m.destination.to_string_lossy(),
                })
            })
            .collect(),
    )
}

/// The kinds of [`evidence_moves_json`], in the same order; `null` for a candidate that is
/// not evidence-only.
fn evidence_kinds_json(f: &Facts) -> Value {
    if !f.evidence_only {
        return Value::Null;
    }
    Value::Array(f.evidence.iter().map(|m| json!(m.kind)).collect())
}

/// How far one plan goes (#2879 D2): at most `max_checked` worktrees are examined, starting
/// after `cursor` (a candidate `path` of an earlier plan) and wrapping around. The default
/// examines all of them, as before.
#[derive(Clone, Debug, Default)]
pub struct Pace {
    pub max_checked: Option<usize>,
    pub cursor: Option<String>,
    /// When not empty, only these worktrees are planned (#2879 D1: a lane cleans its own card
    /// worktrees and never another lane's). Each must be a worktree of this clone.
    pub only: Vec<PathBuf>,
    /// The worktree cap the `cap` block reports against; `None` is
    /// [`crate::worktree_slot::MAX_WORKTREES`].
    pub max_worktrees: Option<usize>,
    /// SPEC-20261129-worktree-build-trim (D-2): a worktree directly in the primary checkout's
    /// `.claude/worktrees/` that is no fixed slot may have its build folders trimmed (never be
    /// removed); worktrees with a build folder are examined first and every decision is made
    /// before sizes are measured. Off by default: only `worktree-gc-plan` and
    /// `worktree-gc-apply` turn it on, so `card land`, `optimize` and `hygiene` stay as before.
    pub trim_place: bool,
    /// SPEC-20261201-cargo-gc-prune (REQ-1, REQ-2): only linked worktrees directly in the primary
    /// checkout's `.claude/worktrees/` are candidates. Every other worktree, the primary included,
    /// is neither listed nor examined, counts against neither `max_checked` nor `remaining`, and
    /// so is never touched by an apply. `totals` and the removable list of the `cap` block cover
    /// the candidates only; `cap.count` and the nesting check still see every worktree. Off by
    /// default: only the `--claude-place-only` option of the two commands turns it on.
    pub claude_place_only: bool,
    /// SPEC-20261201-worktree-remove-confirm (D-3): a worktree directly in the primary
    /// checkout's `.claude/worktrees/` that is no fixed slot is a `remove` candidate under the
    /// same guards as the trim plan, with the whole worktree the thing that goes. The listing
    /// is the place's own: the fixed slots and the deeper paths of the folder stay listed as
    /// `skip` (`fixed_slot`/`preserved_location`), and the primary and every worktree outside
    /// the folder is neither listed nor examined. Off by default: only `worktree-remove-plan`
    /// and `worktree-remove-apply` turn it on, so `worktree-gc-plan`/`-apply`, `card land`,
    /// `optimize` and `hygiene` stay as before.
    pub remove_place: bool,
    /// SPEC-20261209-card-land-removes-card-worktree (D-3): pairs of a worktree path and the
    /// branch a reservation row of the closing card names for it. A direct child of the primary
    /// checkout's `.claude/worktrees/` that is no fixed slot and matches a pair (the same
    /// canonical path, HEAD attached to that branch) is proven kit-made and planned for removal
    /// under the guards of [`Pace::remove_place`]; every other worktree is planned as before.
    /// `None` by default: only the landing cleanup of a closing card sets it.
    pub place_removal: Option<Vec<(PathBuf, String)>>,
}

/// The home worktree folder and the Go generation's folder (#2811), each as written and as
/// resolved; empty when no home is known.
fn work_roots() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let Ok(home) = crate::home_workdir::home() else {
        return (Vec::new(), Vec::new());
    };
    let both = |p: PathBuf| {
        let mut v = vec![p.clone()];
        if let Ok(real) = fs::canonicalize(&p) {
            if real != p {
                v.push(real);
            }
        }
        v
    };
    (
        both(crate::home_workdir::worktrees_root(&home)),
        both(crate::home_workdir::go_worktrees_root(&home)),
    )
}

pub(crate) fn shown(path: &Path, root: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rel) if rel.as_os_str().is_empty() => ".".into(),
        Ok(rel) => rel.to_string_lossy().into_owned(),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

/// Lock reasons written by `worktree-apply` are `moai claim <task_key> e<epoch>`; returns the
/// key and the epoch, or `None` for any other reason (a hand-written lock is never ours).
pub fn parse_moai_lock(reason: &str) -> Option<(String, u64)> {
    let rest = reason.strip_prefix("moai claim ")?;
    let (key, epoch) = rest.rsplit_once(" e")?;
    let epoch: u64 = epoch.parse().ok()?;
    (!key.is_empty() && !key.contains(char::is_whitespace)).then(|| (key.to_string(), epoch))
}

/// The Issue number a worktree belongs to: the digits before `#` in a claim key such as
/// `3005#6886837864`, else the number in an `issue/<n>-…` branch, else `None`.
pub fn issue_of(claim_key: Option<&str>, branch: Option<&str>) -> Option<u64> {
    let from_key = claim_key
        .and_then(|k| k.split_once('#'))
        .and_then(|(n, _)| n.parse().ok());
    from_key.or_else(|| {
        let rest = branch?.strip_prefix("issue/")?;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
}

/// Lockfiles whose tracked presence means an install folder can be rebuilt from the repo.
const INSTALL_LOCKFILES: [&str; 6] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
];

/// Whether the top-level `node_modules` of `wt` is a real folder (a link may point anywhere, so
/// it is not one). One `lstat`, no git: the decision and the re-check use it (#3010).
pub(crate) fn has_install_dir(wt: &Path) -> bool {
    fs::symlink_metadata(wt.join("node_modules")).is_ok_and(|m| m.is_dir())
}

/// `(real install folder, lockfile tracked)` for the top-level `node_modules` of `wt`. The
/// folder counts only as a real folder (a symlink may point anywhere), and the lockfile counts
/// only when it is in the index (#3010). A fact for the preview (`lifecycle`), never a reason
/// to remove: an install folder keeps its worktree (leader decision 6895403187, B).
pub(crate) fn install_proof(wt: &Path) -> (bool, bool) {
    let install_dir = has_install_dir(wt);
    let lockfile_tracked = install_dir
        && git_out(
            wt,
            &[&["ls-files", "--"][..], &INSTALL_LOCKFILES[..]].concat(),
        )
        .is_some_and(|s| !s.trim().is_empty());
    (install_dir, lockfile_tracked)
}

/// The package managers' own files at the top of `node_modules` (SPEC-20261214 REQ-3).
const INSTALL_OWN_FILES: [&str; 6] = [
    ".package-lock.json",
    ".modules.yaml",
    ".yarn-integrity",
    ".yarn-state.yml",
    ".pnpm-workspace-state.json",
    ".pnpm-workspace-state-v1.json",
];

/// What the walk of a rebuildable `node_modules` found: the number of entries below it and the
/// newest modification time (Unix nanoseconds) of the folder and of them. A plan binds both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Install {
    entries: u64,
    newest_ns: u64,
}

/// SPEC-20261214-worktree-node-cleanup REQ-1 to REQ-3: the top-level `node_modules` of `wt` can
/// be rebuilt — a real folder, a tracked root lockfile, nothing below it in the index, no mount
/// point, and a walk ([`walk_install`]) that met nothing but an install. `None` is any doubt.
/// The plan and the apply both ask here. This is the trim plan's rule; the removal judgement of
/// a landing and of the removal preview asks [`accepted_install`] (REQ-7 of
/// SPEC-20261231-landing-cleanup-same-rules).
fn rebuildable_install(wt: &Path, deadline: Instant) -> Option<Install> {
    let top = wt.join("node_modules");
    let wt_meta = fs::symlink_metadata(wt).ok()?;
    if !has_install_dir(wt) {
        return None;
    }
    let listed = git_out(
        wt,
        &[&["ls-files", "-z", "--"][..], &INSTALL_LOCKFILES[..]].concat(),
    )?;
    if !listed.split('\0').any(|p| INSTALL_LOCKFILES.contains(&p)) {
        return None;
    }
    // `icase`: a case-insensitive file system gives a tracked `Node_Modules/x` the same folder.
    let tracked = git_out(wt, &["ls-files", "-z", "--", ":(icase)node_modules"])?;
    if !tracked.is_empty() || holds_mount(&top) {
        return None;
    }
    match walk_install(&top, device_of(&wt_meta), deadline, true) {
        InstallWalk::Accepted(install) => Some(install),
        _ => None,
    }
}

/// What the walk of one folder found (REQ-7): `Accepted` binds what the plan and the apply
/// compare, `Refused` is any doubt, and `Spent` is a walk that ran out of its budget — the
/// worktree answers `budget_spent` and stays pending then, instead of being kept for its files.
enum InstallWalk {
    Accepted(Install),
    Refused,
    Spent,
}

impl std::fmt::Debug for InstallWalk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // The numbers bind a plan; a debug print of them is noise.
            InstallWalk::Accepted(_) => f.write_str("Accepted(Install)"),
            InstallWalk::Refused => f.write_str("Refused"),
            InstallWalk::Spent => f.write_str("Spent"),
        }
    }
}

/// The removal judgement of one folder (SPEC-20261231-landing-cleanup-same-rules REQ-7): a real
/// folder that git ignores and that holds no tracked path, the neighbour rule — for a
/// `node_modules` a tracked and unchanged lock file beside it or in a folder above it inside
/// the worktree, for a `.next`, `.turbo` or `.astro` a tracked `package.json` beside it — and
/// the walk of [`walk_install`], which judges a `node_modules` by its top entries and a build
/// output without that check. `folder` is worktree-relative with no trailing slash; the
/// top-level `node_modules` asks here too, in the removal judgement.
fn accepted_install(wt: &Path, folder: &str, deadline: Instant) -> InstallWalk {
    let top = wt.join(folder);
    let Ok(wt_meta) = fs::symlink_metadata(wt) else {
        return InstallWalk::Refused;
    };
    let Ok(meta) = fs::symlink_metadata(&top) else {
        return InstallWalk::Refused;
    };
    if !meta.is_dir() {
        return InstallWalk::Refused;
    }
    let build_output = matches!(
        Path::new(folder).file_name().and_then(|n| n.to_str()),
        Some(".next") | Some(".turbo") | Some(".astro")
    );
    // No tracked path under the folder: the top-level `node_modules` asks case-insensitively
    // (a case-insensitive file system gives a tracked `Node_Modules/x` the same folder), a
    // workspace folder or a build output literally — a bare `node_modules` pathspec would
    // never match a deeper folder's tracked files.
    let tracked = if !build_output && folder == "node_modules" {
        git_out(wt, &["ls-files", "-z", "--", ":(icase)node_modules"])
    } else {
        git_out(
            wt,
            &["ls-files", "-z", "--", &format!(":(literal){folder}")],
        )
    };
    if !tracked.is_some_and(|s| s.is_empty()) || holds_mount(&top) {
        return InstallWalk::Refused;
    }
    if !neighbour_ok(wt, folder, build_output) {
        return InstallWalk::Refused;
    }
    walk_install(&top, device_of(&wt_meta), deadline, !build_output)
}

/// The neighbour rule of REQ-7: for a `node_modules`, a tracked and unchanged lock file — a
/// regular file with the index tag `H` of `git ls-files -v` — beside the folder or in a folder
/// above it, inside the worktree; for a build output, a tracked `package.json` beside it. The
/// paths go to git literally, so a name with glob letters is still one path.
fn neighbour_ok(wt: &Path, folder: &str, build_output: bool) -> bool {
    let mut ancestor = PathBuf::from(folder);
    if build_output {
        ancestor.set_file_name("package.json");
        let rel = ancestor.to_string_lossy();
        return git_out(wt, &["ls-files", "-z", "--", &format!(":(literal){rel}")])
            .is_some_and(|s| !s.is_empty())
            && fs::symlink_metadata(wt.join(&ancestor)).is_ok_and(|m| m.is_file());
    }
    while ancestor.pop() {
        if tracked_lock_file(wt, &ancestor) {
            return true;
        }
    }
    false
}

/// A tracked and unchanged lock file (the tag `H` of `git ls-files -v`) directly in `dir`, a
/// regular file on disk: one whose file name is one of [`INSTALL_LOCKFILES`]. A lock hidden by
/// `assume-unchanged` carries `h` and is no lock file of this rule (REQ-7, m10). The empty
/// `dir` is the worktree root: `git ls-files` then runs without a pathspec.
fn tracked_lock_file(wt: &Path, dir: &Path) -> bool {
    let listing = if dir.as_os_str().is_empty() {
        git_out(wt, &["ls-files", "-v", "-z"])
    } else {
        git_out(
            wt,
            &[
                "ls-files",
                "-v",
                "-z",
                "--",
                &format!(":(literal){}", dir.to_string_lossy()),
            ],
        )
    };
    let Some(listing) = listing else {
        return false;
    };
    listing.split('\0').any(|entry| {
        let Some(rest) = entry.strip_prefix("H ") else {
            return false;
        };
        let path = Path::new(rest);
        // Directly in `dir`: a lock of a folder below it belongs to another package.
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        path.parent() == Some(dir)
            && INSTALL_LOCKFILES.contains(&name)
            && fs::symlink_metadata(wt.join(rest)).is_ok_and(|m| m.is_file())
    })
}

/// The walk of [`rebuildable_install`] and [`accepted_install`] (REQ-2, REQ-3):
/// [`InstallWalk::Refused`] on a `.git` entry, a socket, FIFO or other special file, a folder
/// that cannot be read, anything on another `device`, a stranger at the top; a spent budget is
/// [`InstallWalk::Spent`]. Links (Windows junctions included) are counted and never followed.
/// `top_entries` asks [`install_top_entry`] of the top level (a `node_modules` rule); a build
/// output walk skips it.
fn walk_install(top: &Path, device: u64, deadline: Instant, top_entries: bool) -> InstallWalk {
    let Ok(meta) = fs::symlink_metadata(top) else {
        return InstallWalk::Refused;
    };
    if !meta.is_dir() || device_of(&meta) != device {
        return InstallWalk::Refused;
    }
    let Some(newest) = mtime_ns(&meta) else {
        return InstallWalk::Refused;
    };
    let mut found = Install {
        entries: 0,
        newest_ns: newest,
    };
    let mut stack = vec![top.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            return InstallWalk::Refused;
        };
        for entry in rd {
            if Instant::now() >= deadline {
                return InstallWalk::Spent;
            }
            let Ok(entry) = entry else {
                return InstallWalk::Refused;
            };
            let name = entry.file_name();
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                return InstallWalk::Refused;
            };
            let kind = meta.file_type();
            if name.eq_ignore_ascii_case(".git")
                || device_of(&meta) != device
                || !(kind.is_symlink() || kind.is_dir() || kind.is_file())
                || (top_entries
                    && dir == top
                    && !install_top_entry(&path, &name.to_string_lossy(), kind))
            {
                return InstallWalk::Refused;
            }
            found.entries += 1;
            match mtime_ns(&meta) {
                Some(at) => found.newest_ns = found.newest_ns.max(at),
                None => return InstallWalk::Refused,
            }
            if kind.is_dir() {
                stack.push(path);
            }
        }
    }
    InstallWalk::Accepted(found)
}

/// REQ-3: what an install puts at the top of `node_modules` — a link, a package folder (a
/// `package.json` inside), an `@scope` or dot folder, or a package manager's own file.
fn install_top_entry(path: &Path, name: &str, kind: fs::FileType) -> bool {
    if kind.is_symlink() {
        true
    } else if kind.is_dir() {
        name.starts_with('@')
            || name.starts_with('.')
            || fs::symlink_metadata(path.join("package.json")).is_ok_and(|m| m.is_file())
    } else {
        INSTALL_OWN_FILES.contains(&name)
    }
}

#[cfg(unix)]
fn device_of(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.dev()
}

/// Windows: a volume mounted in a folder is a reparse point, which neither the walk nor the
/// delete follows.
#[cfg(not(unix))]
fn device_of(_: &fs::Metadata) -> u64 {
    0
}

/// A mount point at or below `folder` in a `/proc/self/mountinfo` text: a bind mount of the same
/// file system keeps its device, so the device check alone does not see it. A line that does not
/// read as one counts as a mount (fail closed).
#[cfg(any(target_os = "linux", all(test, unix)))]
fn mount_under(mountinfo: &str, folder: &Path) -> bool {
    mountinfo.lines().any(|line| {
        line.split(' ').nth(4).is_none_or(|point| {
            let point = point
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\012", "\n")
                .replace("\\134", "\\");
            Path::new(&point).starts_with(folder)
        })
    })
}

#[cfg(target_os = "linux")]
fn holds_mount(folder: &Path) -> bool {
    fs::read("/proc/self/mountinfo").map_or(true, |bytes| {
        mount_under(&String::from_utf8_lossy(&bytes), folder)
    })
}

#[cfg(not(target_os = "linux"))]
fn holds_mount(_: &Path) -> bool {
    false
}

fn mtime_ns(meta: &fs::Metadata) -> Option<u64> {
    let at = meta.modified().ok()?;
    // A time before 1970 is old, not unknown.
    Some(
        at.duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)),
    )
}

/// The `rebuildable_install` of a candidate, as the apply compares it and the digest binds it.
fn planned_install(c: &Value) -> Option<Install> {
    let found = c.get("rebuildable_install")?;
    Some(Install {
        entries: found["entries"].as_u64().unwrap_or(0),
        newest_ns: found["newest_mtime_ns"].as_u64().unwrap_or(0),
    })
}

/// The accepted folders of a candidate (REQ-7), as the apply compares them and the digest binds
/// them.
fn planned_installs(c: &Value) -> Vec<(String, Install)> {
    c["workspace_installs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|found| {
            let path = found["path"].as_str()?.to_string();
            Some((
                path,
                Install {
                    entries: found["entries"].as_u64().unwrap_or(0),
                    newest_ns: found["newest_mtime_ns"].as_u64().unwrap_or(0),
                },
            ))
        })
        .collect()
}

/// Whether `folders` appear as consecutive folder names of `path` with at least one more
/// component after them (`a/.claude/worktrees/x` has `.claude/worktrees` before a child, `a/.claude/worktrees`
/// does not). It compares components, so the platform's separator never decides the answer;
/// matching the path as `/`-joined text missed every Windows path.
fn has_folders_before_a_child(path: &Path, folders: &[&str]) -> bool {
    let parts: Vec<&std::ffi::OsStr> = path.components().map(|c| c.as_os_str()).collect();
    parts.windows(folders.len() + 1).any(|run| {
        run.iter()
            .zip(folders)
            .all(|(part, folder)| *part == std::ffi::OsStr::new(folder))
    })
}

/// Whether `path` is a worktree Codex made: `<home>/.codex/worktrees/<id>/<repo>`. A host-made
/// worktree is shown in the preview and never deleted (user decision 6892859628, #3010).
fn is_codex_worktree(path: &Path) -> bool {
    let parts: Vec<_> = path.components().map(|c| c.as_os_str()).collect();
    // ASCII case-insensitive: a case-insensitive file system names `.Codex/Worktrees` the same
    // folders (audit on #3058)
    parts
        .windows(2)
        .any(|w| w[0].eq_ignore_ascii_case(".codex") && w[1].eq_ignore_ascii_case("worktrees"))
}

/// Lifecycle facts of one worktree (#3010 P1). Read-only and additive: none of this enters the
/// plan digest. The one fact a decision also reads is `install_dir`, and only to keep a worktree
/// out of `remove` (`decide`, `busy_now`). Every
/// value is an observation or a derivation from one; `created_by` is `null` unless the lock
/// reason proves `worktree-apply` made it, and `admin_age_secs` is an estimate (the mtime of
/// the worktree's `.git/worktrees/<name>/gitdir`, which `git worktree repair` or `move` can
/// reset) — neither is a creation record.
fn lifecycle(
    path: &Path,
    origin: &str,
    branch: Option<&str>,
    lock_reason: Option<&str>,
    locked: bool,
    now: u64,
) -> Value {
    let moai_lock = lock_reason.and_then(parse_moai_lock);
    let claim_key = moai_lock.as_ref().map(|(k, _)| k.as_str());
    let (install_dir, lockfile_tracked) = install_proof(path);
    let mut classes: Vec<&str> = Vec::new();
    if locked && moai_lock.is_some() {
        classes.push("locked_by_moai");
    }
    if install_dir && lockfile_tracked {
        classes.push("regenerable_install");
    }
    let admin_age = fs::read_to_string(path.join(".git"))
        .ok()
        .and_then(|t| {
            t.trim()
                .strip_prefix("gitdir:")
                .map(|g| PathBuf::from(g.trim()))
        })
        .and_then(|admin| fs::metadata(admin.join("gitdir")).ok())
        .and_then(|m| m.modified().ok())
        .and_then(unix_secs)
        .map(|t| now.saturating_sub(t));
    json!({
        "origin": origin,
        "issue": issue_of(claim_key, branch),
        "created_by": if moai_lock.is_some() { json!("worktree-apply") } else { Value::Null },
        "claim_key": claim_key,
        "claim_epoch": moai_lock.as_ref().map(|(_, e)| *e),
        "locked": locked,
        "lock_reason": lock_reason,
        "install_dir": install_dir,
        "install_lockfile_tracked": lockfile_tracked,
        "classes": classes,
        "admin_age_secs": admin_age,
        "admin_age_note": "estimate: mtime of .git/worktrees/<name>/gitdir, not a creation record",
    })
}

/// What active card reservations name: worktree paths, resolved, and branches.
#[derive(Default)]
struct Claims {
    worktrees: Vec<PathBuf>,
    branches: Vec<String>,
}

impl Claims {
    /// Whether a reservation records `branch` (a short name or a full `refs/heads/` one).
    fn names_branch(&self, branch: &str) -> bool {
        let short = |b: &str| b.strip_prefix("refs/heads/").unwrap_or(b).to_string();
        let wanted = short(branch);
        self.branches.iter().any(|b| short(b) == wanted)
    }
}

/// The claims of active card reservations (SPEC-20261123-worktree-slots REQ-8). A relative
/// worktree path is read against the `primary` checkout, whatever the current directory is
/// (SPEC-20261129-worktree-build-trim REQ-10). A project without a profile or without a ledger
/// has none. A profile or a ledger that exists but cannot be read is `Err`, and every linked
/// worktree is then kept as `claim_check_unavailable`. The ledger is the one of `home`
/// (`$HOME` when `None`).
fn read_claims(top: &Path, primary: &Path, home: Option<&Path>) -> std::result::Result<Claims, ()> {
    let real = fs::canonicalize(top).map_err(|_| ())?;
    let Some(id) = crate::project_id::read(&real).map_err(|_| ())? else {
        return Ok(Claims::default());
    };
    let home = crate::ledger::command::resolve_home(home.map(Path::to_path_buf)).map_err(|_| ())?;
    let file = crate::ledger::ledger_path(&home, &id).map_err(|_| ())?;
    if !file.is_file() {
        return Ok(Claims::default());
    }
    let read = crate::ledger::open_read_only(&home, &id).map_err(|_| ())?;
    let rows = crate::ledger::reservation::active_worktrees(read.conn()).map_err(|_| ())?;
    let worktrees = rows
        .into_iter()
        .map(|(_, w)| {
            // `join` keeps an absolute path as it is.
            let p = primary.join(w);
            fs::canonicalize(&p).unwrap_or(p)
        })
        .collect();
    let branches = crate::ledger::reservation::active_branches(read.conn()).map_err(|_| ())?;
    Ok(Claims {
        worktrees,
        branches,
    })
}

/// The `cap` block (REQ-10): the linked worktree count against the cap, the `remove`
/// candidates oldest change first, and how many of them bring the count back under the cap.
/// A report only: it is not bound by the digest.
fn cap_block(linked: usize, limit: usize, candidates: &[Value]) -> Value {
    let mut removable: Vec<&Value> = candidates
        .iter()
        .filter(|c| c["action"] == "remove")
        .collect();
    removable.sort_by(|a, b| {
        let age = |c: &Value| c["change_age_secs"].as_u64().unwrap_or(0);
        age(b)
            .cmp(&age(a))
            .then_with(|| a["path"].as_str().cmp(&b["path"].as_str()))
    });
    let over = linked.saturating_sub(limit);
    json!({
        "limit": limit,
        "count": linked,
        "over": over,
        "oldest_first": removable.iter().map(|c| c["path"].clone()).collect::<Vec<_>>(),
        "needed": over.min(removable.len()),
        "enough": removable.len() >= over,
    })
}

/// The reasons of a worktree of the place that holds no build folder (REQ-9): what is known
/// without examining it, then `no_build_output`.
fn without_build_reasons(f: &Facts) -> Vec<&'static str> {
    [
        (f.current_directory, "current_directory"),
        (f.locked, "locked"),
        (f.prunable, "prunable"),
        (f.nested, "nested_worktree"),
        (f.live_claim, "live_claim"),
        (f.claim_unknown, "claim_check_unavailable"),
        (true, "no_build_output"),
    ]
    .into_iter()
    .filter_map(|(hit, why)| hit.then_some(why))
    .collect()
}

/// Builds the plan. `now_unix` overrides the clock (tests); `None` uses the system time.
/// Only an ancestor of the integration tip counts as merged here: `worktree.gc.apply`
/// recomputes this plan, and a squash merge alone never makes it remove (#2724).
pub fn plan(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
) -> Result<Value> {
    plan_with(project, integration_ref, recent, budget, now_unix, false)
}

/// [`plan`] with the squash-merge test (#2724) on or off. With `squash` on, a worktree whose
/// HEAD is not an ancestor of the tip but passes [`squash_merged`] counts as merged; every
/// candidate names `merged_by` (`ancestor`, `squash` or null) either way. Only the read-only
/// `optimize.plan` turns it on.
pub fn plan_with(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    squash: bool,
) -> Result<Value> {
    plan_paced(
        project,
        integration_ref,
        recent,
        budget,
        now_unix,
        squash,
        &Pace::default(),
    )
}

/// [`plan_with`] that examines at most `pace.max_checked` worktrees, starting after
/// `pace.cursor`; the answer says how many were left (`remaining`) and where the next run
/// goes on (`next_cursor`) — a plan cut short by its time budget says the same (#2879 D2).
pub fn plan_paced(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    squash: bool,
    pace: &Pace,
) -> Result<Value> {
    plan_settled(
        project,
        integration_ref,
        recent,
        budget,
        now_unix,
        squash,
        pace,
        &[],
        None,
    )
}

/// [`plan_paced`] where the worktrees in `settled` belong to a card whose reservations have all
/// ended (a landing closed it): for them the recent-change window and the empty-worktree guard
/// do not apply ([`Facts::settled`]). A claim, a process, a dirty or unmerged tree and every other
/// reason still keep a worktree. The card claims are read from the ledger of `home` (`$HOME` when
/// `None`): `card land --home DIR` passes DIR, the ledger the landing wrote, so another live
/// card's worktree is kept whatever `$HOME` of the process is.
#[allow(clippy::too_many_arguments)]
pub fn plan_settled(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    squash: bool,
    pace: &Pace,
    settled: &[PathBuf],
    home: Option<&Path>,
) -> Result<Value> {
    if recent.as_secs() < MIN_RECENT_MINUTES * 60 {
        return Err(format!(
            "--recent-minutes must be at least {MIN_RECENT_MINUTES}; got {}",
            recent.as_secs() / 60
        ));
    }
    let deadline = Instant::now() + budget;
    let now = now_unix
        .or_else(|| unix_secs(SystemTime::now()))
        .ok_or("system clock unavailable")?;
    let top = git_out(
        project,
        &["rev-parse", "--path-format=absolute", "--show-toplevel"],
    )
    .map(|s| PathBuf::from(s.trim()))
    .ok_or("not inside a git work tree")?;
    let spec = format!("{integration_ref}^{{commit}}");
    let tip = git_out(&top, &["rev-parse", "--verify", "--end-of-options", &spec])
        .map(|s| s.trim().to_string())
        .ok_or("integration ref not found; give a local ref such as origin/<branch>")?;
    let listing =
        git_out(&top, &["worktree", "list", "--porcelain"]).ok_or("git worktree list failed")?;
    let entries = parse_worktree_list(&listing);
    let primary = entries
        .first()
        .map(|e| fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()))
        .unwrap_or_else(|| top.clone());
    let cwd = std::env::current_dir()
        .ok()
        .and_then(|p| fs::canonicalize(p).ok());
    let cwds = process_cwds().map(|v| {
        v.into_iter()
            .map(|p| fs::canonicalize(&p).unwrap_or(p))
            .collect::<Vec<_>>()
    });
    let window = recent.as_secs();
    // #2811: the home work folders, as written and resolved, so a linked `~/.moai` still
    // names its worktrees. The Go generation's `worktrees/projects` is never touched (D8a).
    let (home_roots, go_roots) = work_roots();
    // SPEC-20261204-worktree-gc-moai-evidence REQ-2: where an apply of this plan moves a
    // recognized evidence entry. Unresolved (no HOME or no usable folder name) keeps every
    // worktree at today's decision (fail closed), and the answer says why (`evidence_reports`).
    let reports_folder = evidence_reports_dir(home, &primary);
    let evidence_reports = reports_folder.as_deref().ok();
    let claims = read_claims(&top, &primary, home);
    let slot_dir = primary.join(crate::worktree_slot::SLOT_DIR);
    let entry_paths: Vec<PathBuf> = entries
        .iter()
        .map(|e| fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()))
        .collect();

    let mut candidates = Vec::new();
    let only: Vec<PathBuf> = pace
        .only
        .iter()
        .map(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()))
        .collect();
    // #2879 D2: the primary first (unless `claude_place_only` leaves it out), then the linked
    // worktrees starting after the cursor.
    let shown_of = |e: &crate::worktree_report::WorktreeEntry| {
        shown(
            &fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()),
            &primary,
        )
    };
    let mut order: Vec<usize> = (1..entries.len()).collect();
    if pace.claude_place_only {
        // Dropped before the sort, so nothing of another worktree is even read for its order.
        order.retain(|&i| entry_paths[i].parent() == Some(slot_dir.as_path()));
    } else if pace.remove_place {
        // SPEC-20261201-worktree-remove-confirm (D-2, D-8): the preview lists the place's own
        // worktrees — the direct children, the fixed slots and the deeper paths (the deeper
        // ones answered `preserved_location` from their location alone, read no further) — and
        // nothing else; the primary and every worktree outside the place is neither listed nor
        // examined.
        order.retain(|&i| entry_paths[i].starts_with(&slot_dir));
    }
    if pace.trim_place {
        // REQ-7: the budget goes first to the worktrees that hold the most build output.
        order.sort_by_cached_key(|&i| {
            let path = &entry_paths[i];
            if only.is_empty() || only.contains(path) {
                let installed = path.parent() == Some(slot_dir.as_path())
                    && install_proof(path) == (true, true);
                examination_key(path, now, installed)
            } else {
                (true, Reverse(0), Reverse(0))
            }
        });
    }
    if let Some(c) = pace.cursor.as_deref() {
        if let Some(at) = order.iter().position(|&i| shown_of(&entries[i]) == c) {
            order.rotate_left(at + 1);
        }
    }
    if !entries.is_empty() && !pace.claude_place_only && !pace.remove_place {
        order.insert(0, 0);
    }
    let (mut checked, mut remaining, mut last_checked) = (0usize, 0usize, None::<String>);
    // Read at most once, and only for a worktree of the place: a machine-wide scan is slow.
    let mut open_list: Option<Option<Vec<PathBuf>>> = None;
    // REQ-8: under `trim_place`, sizes are measured after every worktree is decided.
    let mut unmeasured: Vec<(usize, Vec<PathBuf>)> = Vec::new();
    let settled_paths: Vec<PathBuf> = settled
        .iter()
        .map(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()))
        .collect();
    // SPEC-20261209-card-land-removes-card-worktree REQ-2: the pairs of [`Pace::place_removal`]
    // as canonical paths. A path that cannot be resolved proves nothing, so its pair is dropped
    // (fail closed).
    let proven_pairs: Vec<(PathBuf, &str)> = pace
        .place_removal
        .iter()
        .flatten()
        .filter_map(|(p, branch)| Some((fs::canonicalize(p).ok()?, branch.as_str())))
        .collect();
    for (want, given) in only.iter().zip(&pace.only) {
        let listed = entries
            .iter()
            .any(|e| &fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()) == want);
        if !listed {
            return Err(format!(
                "{} is not a worktree of this clone; nothing planned",
                given.display()
            ));
        }
    }
    for i in order {
        let e = &entries[i];
        if e.bare {
            continue;
        }
        let path = fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone());
        if !only.is_empty() && !only.contains(&path) {
            continue;
        }
        let target = path.join("target");
        let (cargo, preserved) = split_target(&target);
        let location = if i == 0 {
            "primary"
        } else {
            match crate::home_workdir::location_in(&path, &home_roots, &go_roots, &primary) {
                "other" if is_codex_worktree(&path) => "codex",
                l => l,
            }
        };
        let fixed_slot = i != 0
            && path.parent() == Some(slot_dir.as_path())
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(crate::worktree_slot::is_slot);
        // SPEC-20261209-card-land-removes-card-worktree REQ-2, D-2: kit-made is proven by the
        // closing card's reservation row alone: its last path element is a real folder (no link),
        // git lists it with HEAD attached to a branch (a detached HEAD has none), and a pair of
        // [`Pace::place_removal`] names its canonical path and exactly that branch. The trim plan
        // never takes this road (the two modes never come together). That the worktree is a
        // direct child of the place and no fixed slot (so never the primary) is `place` below.
        let kit_proven = !pace.trim_place
            && fs::symlink_metadata(&e.path).is_ok_and(|m| !m.file_type().is_symlink())
            && e.branch.as_deref().is_some_and(|attached| {
                proven_pairs
                    .iter()
                    .any(|(pair_path, reserved)| *pair_path == path && *reserved == attached)
            });
        // REQ-1, D-3: only a direct child of the primary's `.claude/worktrees/` that is no slot.
        // The removal preview (SPEC-20261201-worktree-remove-confirm) shares the geometry: its
        // candidates are the same direct children, judged for the whole worktree, not the build
        // folders ([`Pace::remove_place`]). A kit-proven worktree is judged the same way, and no
        // other worktree of the place is: an unproven one keeps `preserved_location`.
        let place = (pace.trim_place || pace.remove_place || kit_proven)
            && location == "claude"
            && !fixed_slot;
        let whole_removal = place && (pace.remove_place || kit_proven);
        let (cargo, preserved) = if whole_removal {
            records_apart((cargo, preserved))
        } else {
            (cargo, preserved)
        };
        let build = if place {
            build_folders(&path)
        } else {
            Vec::new()
        };
        // REQ-9: with nothing to trim there is nothing to examine, and no examination is used.
        // Trim mode only: the removal preview examines build-folder-less worktrees too — their
        // removal is the point (D-4), and a missing `target/` never blocked a whole-worktree
        // decision.
        // SPEC-20261214-worktree-node-cleanup: the trim plan and the removal preview may reclaim
        // the install of a place worktree; a landing's proof (`kit_proven` alone) may not.
        let judged = place && (pace.trim_place || pace.remove_place || kit_proven);
        let install_backed = judged && install_proof(&path) == (true, true);
        let nothing_to_trim = pace.trim_place && place && build.is_empty() && !install_backed;
        // D-2, D-8: a deeper path of the place is listed as a `preserved_location` skip and its
        // files are read no further — only direct children of the place are candidates.
        let listed_only = pace.remove_place && !place && !fixed_slot && path.starts_with(&slot_dir);
        let mut f = Facts {
            primary: i == 0,
            // Without a known home the Go folder's shape alone still keeps it (fail-safe).
            preserved_location: location == "go"
                || location == "codex"
                || has_folders_before_a_child(&path, &[".moai", "worktrees", "projects"])
                || (!place && has_folders_before_a_child(&path, &[".claude", "worktrees"])),
            // REQ-6, D-8: under a landing's pairs, a direct non-slot child of the place that no
            // pair proves says so beside `preserved_location`.
            unproven_place: pace.place_removal.is_some()
                && !place
                && location == "claude"
                && !fixed_slot,
            current_directory: cwd.as_ref().is_some_and(|c| c.starts_with(&path)) && i != 0,
            locked: e.locked,
            prunable: e.prunable,
            has_build_output: if place {
                !build.is_empty()
            } else {
                !cargo.is_empty()
            },
            install_dir: has_install_dir(&path),
            judged_install: judged,
            nested: i != 0
                && entry_paths
                    .iter()
                    .any(|q| q != &path && q.starts_with(&path)),
            // D-9: in the place a reservation of the checked-out branch counts too.
            live_claim: i != 0
                && claims.as_ref().is_ok_and(|c| {
                    c.worktrees.contains(&path)
                        || (place && e.branch.as_deref().is_some_and(|b| c.names_branch(b)))
                }),
            claim_unknown: i != 0 && claims.is_err(),
            fixed_slot,
            settled: i != 0 && settled_paths.contains(&path),
            build_only: pace.trim_place && place,
            removable: whole_removal,
            ..Default::default()
        };
        let mut merged_by: Option<&str> = None;
        let mut ignored_safe: Option<usize> = None;
        let mut ignored_kept: Vec<String> = Vec::new();
        let mut safe_newest: Option<u64> = None;
        let mut disposable_rules: Vec<&'static str> = Vec::new();
        let over_count = i != 0 && pace.max_checked.is_some_and(|m| checked >= m);
        if nothing_to_trim || listed_only {
            // Answered below from the facts already read.
        } else if Instant::now() >= deadline || over_count {
            f.budget_spent = true;
            if i != 0 {
                remaining += 1;
            }
        } else if !e.prunable {
            if i != 0 {
                checked += 1;
                last_checked = Some(shown(&path, &primary));
            }
            f.merged = e.head.as_deref().and_then(|h| merged(&primary, h, &tip));
            if f.merged == Some(true) {
                merged_by = Some("ancestor");
            } else if squash && f.merged == Some(false) {
                let sq = e
                    .head
                    .as_deref()
                    .and_then(|h| squash_merged(&primary, h, &tip));
                if sq == Some(true) {
                    merged_by = Some("squash");
                }
                // a squash test that could not run leaves the worktree unknown, not unmerged
                f.merged = sq;
            }
            f.tracked_dirty = git_out(&path, &["status", "--porcelain", "--untracked-files=no"])
                .map(|s| !s.trim().is_empty());
            // The walk of the install is dear, so only a merged, unchanged worktree gets it.
            // The trim plan keeps today's gate ([`install_backed`], REQ-12); the removal
            // judgement walks every accepted-folder candidate of a merged, unchanged worktree
            // (SPEC-20261231-landing-cleanup-same-rules REQ-7).
            let walk_it =
                install_backed && f.merged == Some(true) && f.tracked_dirty == Some(false);
            let removal_walk =
                f.removable && f.merged == Some(true) && f.tracked_dirty == Some(false);
            if i == 0 {
                // The primary is never removed; its ignored folders (other worktrees, build
                // output) are not walked file by file.
                if let Some((u, ign, _)) = census(&path) {
                    f.untracked = Some(u);
                    f.ignored_outside_build = Some(ign + preserved.len());
                }
            } else if !place || f.removable {
                // A removable entry's census is a decision input ([`decide`]'s tail), so it is
                // read like any linked worktree's, not only as a change-age input.
                // SPEC-20261211-worktree-remove-disposable-ignored REQ-1, shared with the
                // landing by SPEC-20261231-landing-cleanup-same-rules REQ-1: a removable entry
                // that is an ancestor of the tip is judged with the disposable table and the
                // record recognition, whatever pace drives it.
                let disposable = f.removable && merged_by == Some("ancestor");
                let mut skip: Vec<String> = Vec::new();
                if removal_walk {
                    // The top-level install first, as before; the accepted folders of REQ-7
                    // (workspace `node_modules`, the build outputs) next. A walk that runs out
                    // of time answers `budget_spent` and stays pending.
                    match accepted_install(&path, "node_modules", deadline) {
                        InstallWalk::Accepted(install) => {
                            f.install = Some(install);
                            skip.push("node_modules/".to_string());
                        }
                        InstallWalk::Spent => f.budget_spent = true,
                        InstallWalk::Refused => {}
                    }
                    if !f.budget_spent {
                        for folder in install_candidates(&path).unwrap_or_default() {
                            match accepted_install(&path, folder.trim_end_matches('/'), deadline) {
                                InstallWalk::Accepted(install) => {
                                    skip.push(folder.clone());
                                    f.installs
                                        .push((folder.trim_end_matches('/').to_string(), install));
                                }
                                InstallWalk::Spent => {
                                    f.budget_spent = true;
                                    break;
                                }
                                InstallWalk::Refused => {}
                            }
                        }
                    }
                }
                let split = if disposable {
                    disposable_split(
                        &path,
                        &primary,
                        &preserved,
                        Some(&*tip),
                        evidence_reports,
                        &skip,
                    )
                } else {
                    ignored_split(&path, &primary, &preserved, false, &skip)
                };
                if let (Some((u, _, _)), Some(split)) = (census(&path), split) {
                    let IgnoredSplit {
                        safe,
                        kept,
                        newest,
                        disposed_newest,
                        rules,
                        secret,
                        ..
                    } = split;
                    disposable_rules = rules;
                    // D-5: a disposable file's time counts toward the recent-change window.
                    let newest = newest.max(disposed_newest);
                    // REQ-2: a landing keeps what cargo did not write in a tagged build folder.
                    let mut kept = kept;
                    if kit_proven && !pace.remove_place && f.removable {
                        kept.extend(cargo_strangers(&path));
                    }
                    f.untracked = Some(u);
                    f.ignored_outside_build = Some(kept.len());
                    ignored_safe = Some(safe);
                    safe_newest = newest;
                    // REQ-8: with a credential-named entry the census names the path alone and
                    // nothing is recognized.
                    if let Some(shown) = secret {
                        f.secret_name = Some(shown.clone());
                        ignored_kept = vec![shown];
                    } else {
                        ignored_kept = kept;
                        // REQ-1, REQ-2: the census's kept entries are the evidence classifier's
                        // input. `Some` from [`evidence_moves`] already means every kept entry
                        // was recognized (fail closed), so the flag goes up only for a
                        // non-empty kept list — an empty one is the `(0, 0)` tail, not this arm.
                        if let Some(moves) = evidence_moves(
                            &path,
                            &ignored_kept,
                            evidence_reports,
                            &primary,
                            &tip,
                            disposable,
                        )
                        .filter(|_| !ignored_kept.is_empty())
                        {
                            f.evidence_only = true;
                            f.evidence = moves;
                        }
                    }
                }
            }
            f.in_use = cwds
                .as_ref()
                .map(|list| list.iter().any(|c| c.starts_with(&path)));
            if place {
                f.open_files = open_list
                    .get_or_insert_with(open_file_paths)
                    .as_ref()
                    .map(|list| list.iter().any(|p| p.starts_with(&path)));
                // The own-commit proof and the gated census are trim facts: a removable entry
                // read its census above, and its decision needs no own commit (D-4).
                if f.build_only {
                    f.own_commit = own_commit(&path);
                    // D-5: the ignored files are a change-age input and the dearest one, so only a
                    // worktree that every other check passed is walked.
                    let mut other_checks = f.clone();
                    other_checks.change_age_secs = Some(u64::MAX);
                    // `no_build_output` waits for the walk of the install.
                    other_checks.install = walk_it.then(Install::default);
                    if decide(&other_checks, window).1.is_empty() {
                        if walk_it {
                            f.install = rebuildable_install(&path, deadline);
                        }
                        let skip: Vec<String> = f
                            .install
                            .is_some()
                            .then(|| "node_modules/".to_string())
                            .into_iter()
                            .collect();
                        match ignored_split(&path, &primary, &preserved, false, &skip) {
                            Some(split) => {
                                ignored_safe = Some(split.safe);
                                ignored_kept = split.kept;
                                safe_newest = split.newest;
                            }
                            None => f.census_failed = true,
                        }
                    }
                }
            }
            // REQ-8: the newest time inside a rebuildable install counts toward the window; the
            // accepted folders of REQ-7 count the same way.
            safe_newest = safe_newest.max(f.install.map(|i| i.newest_ns / 1_000_000_000));
            for (_, install) in &f.installs {
                safe_newest = safe_newest.max(Some(install.newest_ns / 1_000_000_000));
            }
            // REQ-4, REQ-5: a trim takes the install only when nothing else is left beside it.
            if f.build_only
                && f.install.is_some()
                && (!ignored_kept.is_empty() || census(&path).is_none_or(|(u, _, _)| u != 0))
            {
                f.install = None;
            }
            let mut change_inputs = cargo.clone();
            change_inputs.extend(build.iter().cloned());
            f.change_age_secs =
                newest_change(&path, &target, &change_inputs, safe_newest, !f.removable)
                    .map(|t| now.saturating_sub(t));
        }
        let (mut action, mut reasons) = if nothing_to_trim {
            ("skip", without_build_reasons(&f))
        } else {
            decide(&f, window)
        };
        // SPEC-20261231-landing-cleanup-same-rules REQ-2: a whole removal also takes what `git
        // status` does not look at. Asked only of an entry that would go, so every other entry
        // keeps the reasons it had.
        if f.removable && action == "remove" {
            if let Some(why) = hidden_change(&path) {
                (action, reasons) = ("skip", vec![why]);
            }
        }
        let listed_install = f.install.filter(|_| action != "skip");
        let mut trim_paths = if place { build } else { cargo };
        if f.build_only && listed_install.is_some() {
            trim_paths.push(path.join("node_modules"));
        }
        let (trim_bytes, partial) = if action == "skip" || pace.trim_place {
            (0, false)
        } else {
            bytes_under(&trim_paths, deadline)
        };
        let trim_files = if action == "skip" || pace.trim_place {
            0
        } else {
            count_files_under(&trim_paths, deadline)
        };
        if pace.trim_place && action != "skip" {
            unmeasured.push((candidates.len(), trim_paths.clone()));
        }
        // SPEC-20261214-worktree-node-cleanup REQ-6, REQ-9: the reclaimable estimate and the two
        // values the digest binds and the apply reads again.
        let install_entry = listed_install.map(|found| {
            let (bytes, partial) = bytes_under(&[path.join("node_modules")], deadline);
            json!({
                "path": "node_modules",
                "bytes": bytes,
                "partial": partial,
                "entries": found.entries,
                "newest_mtime_ns": found.newest_ns,
            })
        });
        // REQ-7: the accepted folders beyond the top-level `node_modules`, each with the two
        // values the digest binds and the apply reads again.
        let workspace_installs: Vec<Value> = f
            .installs
            .iter()
            .map(|(path, found)| {
                json!({
                    "path": path,
                    "entries": found.entries,
                    "newest_mtime_ns": found.newest_ns,
                })
            })
            .collect();
        candidates.push(json!({
            "path": shown(&path, &primary),
            "location": location,
            "branch": e.branch,
            "head": e.head,
            "action": action,
            "reasons": reasons,
            "merged_by": merged_by,
            "trim_paths": trim_paths.iter().map(|c| shown(c, &path)).collect::<Vec<_>>(),
            "preserved_in_target": preserved,
            "untracked": f.untracked,
            "ignored_outside_build": f.ignored_outside_build,
            "ignored_safe": ignored_safe,
            "ignored_kept": ignored_kept.iter().take(5).collect::<Vec<_>>(),
            // SPEC-20261211-worktree-remove-disposable-ignored REQ-2: the disposable rules the
            // ignored files of a merged worktree matched (removal judgement only; empty
            // otherwise). The trim plan keeps none, so its digest does not move.
            "disposable_rules": disposable_rules,
            // SPEC-20261204-worktree-gc-moai-evidence REQ-2: the moves an apply performs for an
            // evidence-only candidate (every pair, uncapped) and their kinds; `null` otherwise.
            "evidence_moves": evidence_moves_json(&f),
            "evidence_kinds": evidence_kinds_json(&f),
            "change_age_secs": f.change_age_secs,
            "trim_bytes": trim_bytes,
            "trim_files": trim_files,
            "bytes_partial": partial,
            "lifecycle": lifecycle(
                &path,
                location,
                e.branch.as_deref(),
                e.lock_reason.as_deref(),
                e.locked,
                now,
            ),
        }));
        // Only a candidate that holds one carries the key.
        if let (Some(entry), Some(candidate)) = (install_entry, candidates.last_mut()) {
            candidate["rebuildable_install"] = entry;
        }
        // SPEC-20261231-landing-cleanup-same-rules REQ-7: the accepted folders beyond the
        // top-level `node_modules`, each with the two values the digest binds and the apply
        // reads again. Only a removal judgement carries the key (REQ-12).
        if let (true, Some(candidate)) = (f.removable, candidates.last_mut()) {
            candidate["workspace_installs"] = Value::Array(workspace_installs);
        }
        // SPEC-20261219-merged-branch-gc REQ-6: in the removal preview a candidate with a branch
        // says whether that branch is merged — its tip, which is the worktree's head, is an
        // ancestor of the integration tip — so the preview shows which branch can go with the
        // worktree. Report only: the line and plan digests do not bind it (REQ-9).
        if pace.remove_place && e.branch.is_some() {
            if let (Some(merged_now), Some(candidate)) = (f.merged, candidates.last_mut()) {
                candidate["branch_merged"] = json!(merged_now && merged_by == Some("ancestor"));
            }
        }
    }
    for (at, paths) in unmeasured {
        let (bytes, partial) = bytes_under(&paths, deadline);
        candidates[at]["trim_bytes"] = json!(bytes);
        candidates[at]["trim_files"] = json!(count_files_under(&paths, deadline));
        candidates[at]["bytes_partial"] = json!(partial);
    }
    candidates.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    // The digest binds what a later apply acts on: path, head, action, reasons and the exact
    // trim paths (#2498 N1 — a cargo folder that appears after the plan changes the digest);
    // an evidence-only candidate also binds its move pairs, so the digest binds the
    // destinations (SPEC-20261204-worktree-gc-moai-evidence REQ-2). Other candidates keep the
    // record they had, so their digests do not move.
    //
    // SPEC-20261211-worktree-remove-disposable-ignored REQ-6, REQ-8: the removal preview binds
    // only its `remove` candidates — path, head and the basis of the verdict — so a skip entry
    // that changes while the long preview runs, or the totals, leave the digest as it was. A
    // skip entry is never acted on, and the apply re-checks each removal right before it.
    //
    // SPEC-20261214-worktree-node-cleanup REQ-10: a candidate that holds a rebuildable install
    // also binds its entry count and newest time, so a change inside it after the preview makes
    // the plan stale. Other candidates keep the record they had.
    let bind_install = |record: &mut Value, c: &Value| {
        if let Some(found) = planned_install(c) {
            record["install"] = json!([found.entries, found.newest_ns]);
        }
    };
    let plan_digest = if pace.remove_place {
        // SPEC-20261213-worktree-remove-confirmed-lines REQ-1, REQ-2: each `remove` candidate
        // carries a `line_digest` of its own record, and the plan digest is the digest of those
        // line digests in path order — the code the apply checks the confirmed lines against.
        let mut lines: Vec<String> = Vec::new();
        for c in candidates.iter_mut().filter(|c| c["action"] == "remove") {
            let line = remove_line_digest(c);
            c["line_digest"] = json!(line);
            lines.push(line);
        }
        digest_of_lines(&lines)
    } else {
        let bound: Vec<Value> = candidates
            .iter()
            .map(|c| {
                let mut record = json!({"path": c["path"], "head": c["head"], "action": c["action"], "reasons": c["reasons"], "trim_paths": c["trim_paths"]});
                if c["evidence_moves"].is_array() {
                    record["evidence_moves"] = c["evidence_moves"].clone();
                }
                // SPEC-20261231-landing-cleanup-same-rules Plan 3: a landing plan binds the
                // disposable rules and the accepted folders it judged with; the trim plan holds
                // neither, so its digest does not move.
                if c["disposable_rules"].as_array().is_some_and(|rules| !rules.is_empty()) {
                    record["disposable_rules"] = c["disposable_rules"].clone();
                }
                if c["workspace_installs"].as_array().is_some_and(|list| !list.is_empty()) {
                    record["workspace_installs"] = c["workspace_installs"].clone();
                }
                bind_install(&mut record, c);
                record
            })
            .collect();
        crate::digest(serde_json::to_string(&bound).unwrap_or_default().as_bytes())
    };
    let count = |a: &str| candidates.iter().filter(|c| c["action"] == a).count();
    let linked = entries.iter().skip(1).filter(|e| !e.bare).count();
    let cap = cap_block(
        linked,
        pace.max_worktrees
            .unwrap_or(crate::worktree_slot::MAX_WORKTREES),
        &candidates,
    );
    let trim_total: u64 = candidates
        .iter()
        .filter_map(|c| c["trim_bytes"].as_u64())
        .sum();
    // SPEC-20261221-gc-plan-merged-clean REQ-1: the trim plan only trims, so a worktree it lists as
    // `skip` with `no_build_output` alone is not judged for removal here. The block counts them and
    // names the command that does; it sits outside the candidates and the digest.
    let skipped_no_build_output = candidates
        .iter()
        .filter(|c| c["action"] == "skip" && c["reasons"] == json!(["no_build_output"]))
        .count();
    let mut answer = json!({
        "schema_version": 1,
        "integration_ref": integration_ref,
        "integration_tip": tip,
        "recent_minutes": window / 60,
        "now_unix": now,
        "totals": {
            "remove": count("remove"),
            "trim": count("trim"),
            "skip": count("skip"),
            "trim_bytes": trim_total,
        },
        "candidates": candidates,
        "cap": cap,
        "remaining": remaining,
        "next_cursor": if remaining > 0 { json!(last_checked) } else { Value::Null },
        // #3010 P1: free bytes before any apply; a reclaimed figure is the later `df` minus
        // this one, never a sum of sizes (clonefile and hard links make sums wrong).
        "before_free_bytes": crate::worktree_report::disk_bytes(&top).map(|(free, _)| free),
        "plan_digest": plan_digest,
        // SPEC-20261222-worktree-remove-apply-recheck REQ-4: where the records would go, or why
        // nowhere. Text to read, outside the candidates and the digest.
        "evidence_reports": match &reports_folder {
            Ok(folder) => json!({"folder": folder.to_string_lossy()}),
            Err(reason) => json!({"folder": Value::Null, "reason": reason}),
        },
        "apply": "worktree-gc-apply with this plan_digest and a permission reference; on this machine the leader runs it only after the user confirms. card land runs the same apply for the landed card's own worktrees, without that confirmation step",
        "network": "disabled",
        "writes": false,
    });
    if !pace.remove_place {
        answer["removal_route"] = json!({
            "command": "worktree-remove-plan",
            "skipped_no_build_output": skipped_no_build_output,
            "note": "this plan only trims build output; worktree-remove-plan judges a merged, clean worktree for removal",
        });
    }
    Ok(answer)
}

fn validate_permission(permission: &str) -> Result<()> {
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    Ok(())
}

/// The moves of one `remove` candidate's `evidence_moves` (SPEC-20261204-worktree-gc-moai-evidence
/// REQ-3, D-4): every entry moves whole with the reports-move semantics, and only a candidate
/// whose every move arrived reaches the caller's `git worktree remove`. A failure refuses at
/// the first entry that cannot move; entries before it stay moved — a half-done move is
/// recovered by re-preview, the next plan re-planning exactly what is left.
fn move_evidence(wt: &Path, moves: &[&Value]) -> std::result::Result<(), String> {
    for m in moves {
        let source = m["source"].as_str().unwrap_or_default();
        let destination = m["destination"].as_str().unwrap_or_default();
        move_evidence_entry(wt, source, Path::new(destination))
            .map_err(|e| format!("evidence move of {source}: {e}"))?;
    }
    Ok(())
}

/// A record must not arrive inside the worktree that is about to go: `destination` is read
/// with every link on it resolved, from its nearest existing part. What cannot be resolved
/// refuses too.
fn outside_of(wt: &Path, destination: &Path) -> std::result::Result<(), String> {
    let inside = || -> std::io::Result<bool> {
        let wt = fs::canonicalize(wt)?;
        for at in destination.ancestors() {
            match fs::symlink_metadata(at) {
                Ok(_) => return Ok(fs::canonicalize(at)?.starts_with(&wt)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(true)
    };
    match inside() {
        Ok(false) => Ok(()),
        _ => Err(format!(
            "destination is not clearly outside the worktree: {}",
            destination.display()
        )),
    }
}

/// Moves one evidence entry (a `target/` folder or loose file of `wt`) to `destination`: every
/// regular file hard-linked when possible, else copied `create_new` 0600, under destination
/// folders made private (0700); an existing destination name refuses the whole entry before anything is
/// written for it; a source file goes only after the destination holds the same bytes; and
/// the emptied source tree is taken down so a worktree whose removal still fails re-plans as
/// a plain `remove` candidate (REQ-3). The rules are the verified move of
/// `src/reports_move.rs` (`move_one`, `create_private_dirs`, its walk), re-implemented here
/// because that module is outside this slice's write scope.
/// @cc:later fold this and `reports_move::move_one` back into one shared move.
fn move_evidence_entry(
    wt: &Path,
    source: &str,
    destination: &Path,
) -> std::result::Result<(), String> {
    let rel = Path::new(source);
    if source.is_empty()
        || rel.is_absolute()
        || rel
            .components()
            .any(|c| c.as_os_str() == std::ffi::OsStr::new(".."))
    {
        return Err(format!("{source:?} is not a worktree-relative entry path"));
    }
    if !destination.is_absolute() {
        return Err(format!(
            "{} is not an absolute destination",
            destination.display()
        ));
    }
    let entry = wt.join(rel);
    let gone = || format!("{} is gone or no file or folder", entry.display());
    // A linked folder on the way would move a file of another place.
    if !no_link_on_the_way(wt, rel) {
        return Err(gone());
    }
    let meta = fs::symlink_metadata(&entry).map_err(|_| gone())?;
    if meta.is_file() {
        outside_of(wt, destination)?;
        if let Some(parent) = destination.parent() {
            create_private_dirs(parent)?;
        }
        return move_one_report(&entry, destination)?
            .then_some(())
            .ok_or_else(|| format!("destination name exists: {}", destination.display()));
    }
    if !meta.is_dir() {
        return Err(gone());
    }
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    entry_files(&entry, &mut files, &mut dirs)?;
    outside_of(wt, destination)?;
    for dir in &dirs {
        if let Ok(below) = dir.strip_prefix(&entry) {
            outside_of(wt, &destination.join(below))?;
        }
    }
    let mut planned = Vec::with_capacity(files.len());
    for (from, name) in &files {
        let to = destination.join(name);
        if fs::symlink_metadata(&to).is_ok() {
            return Err(format!("destination name exists: {}", to.display()));
        }
        outside_of(wt, &to)?;
        planned.push((from, to));
    }
    for (from, to) in &planned {
        if let Some(parent) = to.parent() {
            create_private_dirs(parent)?;
        }
        if !move_one_report(from, to)? {
            return Err(format!("destination name exists: {}", to.display()));
        }
    }
    // An empty folder of the record arrives too, before its source goes.
    create_private_dirs(destination)?;
    for dir in &dirs {
        if let Ok(below) = dir.strip_prefix(&entry) {
            create_private_dirs(&destination.join(below))?;
        }
    }
    // The entry moved whole: its husk goes, deepest first with the entry's own folder last, so
    // the census of a worktree whose removal failed names no entry whose record is already at
    // the destination — the next plan answers a plain `remove` (REQ-3 recovery). A directory
    // that meanwhile grew a file refuses the plain removal and stays whole.
    dirs.sort_by_key(|d| d.components().count());
    for d in dirs.iter().rev() {
        let _ = fs::remove_dir(d);
    }
    let _ = fs::remove_dir(&entry);
    Ok(())
}

/// Lists every regular file of `root` as `(path, path relative to root)` and every real
/// subfolder, folders descended and never a link. An entry that is a link, a special file or
/// a `.git` of its own refuses the entry: the reports-move rules never follow or move one,
/// and an entry holding one is not fully movable.
fn entry_files(
    root: &Path,
    files: &mut Vec<(PathBuf, PathBuf)>,
    dirs: &mut Vec<PathBuf>,
) -> std::result::Result<(), String> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut names = fs::read_dir(&dir)
            .and_then(|rd| rd.collect::<std::io::Result<Vec<_>>>())
            .map_err(|e| format!("{} could not be read: {e}", dir.display()))?;
        names.sort_by_key(|e| e.file_name());
        for e in names {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case(".git") {
                return Err(format!(
                    "{} holds a git repository of its own",
                    path.display()
                ));
            }
            let meta = fs::symlink_metadata(&path)
                .map_err(|e| format!("{} could not be read: {e}", path.display()))?;
            if meta.file_type().is_symlink() || (!meta.is_dir() && !meta.is_file()) {
                return Err(format!(
                    "{} is a link or a special file; it never moves",
                    path.display()
                ));
            }
            if meta.is_dir() {
                dirs.push(path.clone());
                stack.push(path);
            } else {
                let rel = path.strip_prefix(root).map(PathBuf::from).map_err(|_| {
                    format!(
                        "{} is not under its entry {}",
                        path.display(),
                        root.display()
                    )
                })?;
                files.push((path, rel));
            }
        }
    }
    Ok(())
}

/// One file's reports move (`src/reports_move.rs` `move_one`): a hard link when the
/// destination can take one, else a copy opened `create_new` 0600 whose bytes are read back
/// before the source goes; an existing destination name is never replaced (`Ok(false)`);
/// the moved file keeps no group or other bits.
fn move_one_report(from: &Path, to: &Path) -> std::result::Result<bool, String> {
    // A source with another name elsewhere keeps that name's mode: it is copied, not linked.
    #[cfg(unix)]
    let shared = {
        use std::os::unix::fs::MetadataExt;
        fs::symlink_metadata(from).is_ok_and(|m| m.nlink() > 1)
    };
    #[cfg(not(unix))]
    let shared = false;
    let linked = if shared {
        Err(std::io::Error::from(std::io::ErrorKind::Other))
    } else {
        fs::hard_link(from, to)
    };
    match linked {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(_) => {
            // Another file system (or a link refused there): copy, verify, then remove.
            let bytes =
                fs::read(from).map_err(|e| format!("cannot read {}: {e}", from.display()))?;
            let mut out = fs::OpenOptions::new();
            out.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                out.mode(0o600);
            }
            let mut file = match out.open(to) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
                Err(e) => return Err(format!("cannot create {}: {e}", to.display())),
            };
            std::io::Write::write_all(&mut file, &bytes)
                .map_err(|e| format!("cannot write {}: {e}", to.display()))?;
            drop(file);
            if fs::read(to).map_err(|e| format!("cannot read {}: {e}", to.display()))? != bytes {
                let _ = fs::remove_file(to);
                return Err(format!(
                    "{} differs after the copy; the source stays",
                    to.display()
                ));
            }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(to)
            .map_err(|e| format!("cannot read {}: {e}", to.display()))?
            .permissions()
            .mode();
        fs::set_permissions(to, fs::Permissions::from_mode(mode & 0o700))
            .map_err(|e| format!("cannot set the permissions of {}: {e}", to.display()))?;
    }
    // A source written or replaced since it was taken stays where it is.
    let arrived = fs::read(to).map_err(|e| format!("cannot read {}: {e}", to.display()))?;
    if fs::read(from).map_err(|e| format!("cannot read {}: {e}", from.display()))? != arrived {
        return Err(format!(
            "{} changed while it moved; the source stays",
            from.display()
        ));
    }
    fs::remove_file(from).map_err(|e| format!("cannot remove {}: {e}", from.display()))?;
    Ok(true)
}

/// Creates `dir` and its missing parents owner-only (`src/reports_move.rs`).
fn create_private_dirs(dir: &Path) -> std::result::Result<(), String> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(dir)
        .map_err(|e| format!("cannot create {}: {e}", dir.display()))
}

/// Why `wt` must not be touched right now, re-checked just before each deletion: a process
/// working inside it, a tracked change, or (for a removal) any untracked file or ignored file
/// outside the cargo build output. An unknown fact refuses too.
/// `primary` is the primary checkout, for the copy check of the ignored files when removing.
/// The removal's recognition of moai's own evidence (SPEC-20261204-worktree-gc-moai-evidence
/// REQ-3) runs through [`recheck_entry`], which passes the classifier's context; this
/// function's own removal census keeps today's refusal, its callers passing none.
pub(crate) fn busy_now(wt: &Path, removing: bool, primary: Option<&Path>) -> Option<&'static str> {
    // Fresh reads, never the command cache: this runs right before each deletion or move.
    let cwds = match read_cwds() {
        Some(v) => v,
        None => return Some("process_check_unavailable"),
    };
    if cwds
        .into_iter()
        .map(|p| fs::canonicalize(&p).unwrap_or(p))
        .any(|c| c.starts_with(wt))
    {
        return Some("process_in_use");
    }
    match read_open().map(|(open, _)| open) {
        Some(paths) if paths.iter().any(|p| p.starts_with(wt)) => return Some("file_open_in_use"),
        Some(_) => {}
        None => return Some("open_file_check_unavailable"),
    }
    match git_out(wt, &["status", "--porcelain", "--untracked-files=no"]) {
        Some(s) if s.trim().is_empty() => {}
        Some(_) => return Some("tracked_changes"),
        None => return Some("status_unknown"),
    }
    if removing {
        // An install folder keeps the worktree whatever its files are, as in the plan: one that
        // appeared after the plan was made is not deleted either (audit F1 on #3058).
        if has_install_dir(wt) {
            return Some("install_folder");
        }
        // The same split the plan used (#2879 D2): only safe ignored files may go with it.
        return removal_file_refusal(wt, primary, None, None, &[], false, &[]);
    }
    None
}

/// The removal half of [`busy_now`]'s file check, with the evidence recognition of
/// SPEC-20261204-worktree-gc-moai-evidence (REQ-3): the census the plan read, re-read here,
/// passes when its kept entries are exactly the entries the plan recognized, each by its record
/// with a resolvable destination ([`evidence_only_now`]) — so none when the plan named none
/// (SPEC-20261222-worktree-remove-apply-recheck REQ-2). `skip` names the plan's accepted
/// folders, which are judged again by their own walks ([`install_changed`]).
/// `tip` is the integration tip the recomputed plan was built against and `reports` the
/// resolved reports folder; a `None` in either, a human kept entry, an untracked file or an
/// unreadable census keeps today's refusal (fail closed).
fn removal_file_refusal(
    wt: &Path,
    primary: Option<&Path>,
    tip: Option<&str>,
    reports: Option<&Path>,
    planned: &[String],
    removal_preview: bool,
    skip: &[String],
) -> Option<&'static str> {
    let split = split_target(&wt.join("target"));
    let (_, preserved) = if removal_preview {
        records_apart(split)
    } else {
        split
    };
    // SPEC-20261211-worktree-remove-disposable-ignored REQ-5, one rule set with the landing
    // since SPEC-20261231-landing-cleanup-same-rules REQ-1, REQ-8: the disposable table applies
    // again, with the plan's own conditions — the apply is the removal judgement's (the
    // removal_preview flag, which a landing's proven worktree carries too) and the worktree is
    // still an ancestor of the tip. An entry that names evidence moves is read the same way,
    // because the plan lists its records and its disposable files side by side
    // (SPEC-20261222-worktree-remove-apply-recheck REQ-1).
    let ancestor_of_tip = removal_preview
        && primary.zip(tip).is_some_and(|(p, t)| {
            git_out(wt, &["rev-parse", "HEAD"])
                .is_some_and(|head| merged(p, head.trim(), t) == Some(true))
        });
    let split = primary.and_then(|p| {
        if ancestor_of_tip {
            disposable_split(wt, p, &preserved, tip, reports, skip)
        } else {
            ignored_split(wt, p, &preserved, false, skip)
        }
    });
    if split.as_ref().is_some_and(|split| split.secret.is_some()) {
        // REQ-8: a credential-named entry keeps the worktree with its reason word.
        return Some("secret_name");
    }
    match (census(wt), split) {
        // @cc:careful nothing kept passes only for a plan that named no record: with records
        // planned and gone, the split can count what is left of them disposable, and the
        // removal would delete it where the plan said to move it.
        (Some((0, _, _)), Some(split)) if split.kept.is_empty() && planned.is_empty() => {}
        (Some((0, _, _)), Some(split))
            if evidence_only_now(
                wt,
                &split.kept,
                planned,
                primary,
                tip,
                reports,
                ancestor_of_tip,
            ) => {}
        (Some(_), Some(_)) => return Some("files_outside_build_output"),
        _ => return Some("file_census_unknown"),
    }
    None
}

/// Whether the fresh census's kept entries are exactly the entries the plan recognized as
/// moai's own evidence, each by its record ([`evidence_moves`], REQ-1) with a resolvable
/// destination. A `None` primary, tip or reports answers false, so the refusal stands.
fn evidence_only_now(
    wt: &Path,
    kept: &[String],
    planned: &[String],
    primary: Option<&Path>,
    tip: Option<&str>,
    reports: Option<&Path>,
    notes: bool,
) -> bool {
    let (Some(primary), Some(tip)) = (primary, tip) else {
        return false;
    };
    if kept.is_empty() || kept.len() != planned.len() {
        return false;
    }
    let mut kept_sorted: Vec<&str> = kept.iter().map(String::as_str).collect();
    let mut planned_sorted: Vec<&str> = planned.iter().map(String::as_str).collect();
    kept_sorted.sort_unstable();
    planned_sorted.sort_unstable();
    kept_sorted == planned_sorted
        && evidence_moves(wt, kept, reports, primary, tip, notes).is_some()
}

/// The re-check `apply` runs right before it acts on one entry: only a `remove` asks for the
/// file and install-folder check, a `trim` leaves those files alone (#3010, audit of #3058).
/// A `remove` whose fresh census holds only the plan's recognized evidence passes when the
/// classifier's context is given ([`removal_file_refusal`]): `tip`, the integration tip the
/// recomputed plan was built against; `reports`, the resolved reports folder; and `planned`,
/// the entries its `evidence_moves` name. A `None` context keeps today's refusal (fail
/// closed, SPEC-20261204-worktree-gc-moai-evidence REQ-3).
#[allow(clippy::too_many_arguments)]
fn recheck_entry(
    wt: &Path,
    action: &str,
    primary: &Path,
    tip: Option<&str>,
    reports: Option<&Path>,
    planned: &[String],
    removal_preview: bool,
    skip: &[String],
) -> Option<&'static str> {
    if action != "remove" {
        return busy_now(wt, false, Some(primary));
    }
    busy_now(wt, false, Some(primary))
        .or_else(|| has_install_dir(wt).then_some("install_folder"))
        .or_else(|| {
            removal_file_refusal(
                wt,
                Some(primary),
                tip,
                reports,
                planned,
                removal_preview,
                skip,
            )
        })
}

/// SPEC-20261214-worktree-node-cleanup REQ-9, REQ-10, with the accepted folders of
/// SPEC-20261231-landing-cleanup-same-rules REQ-7: the re-check of an entry whose plan listed a
/// rebuildable install (and any accepted folder), the last one before its delete. The rest of
/// the worktree answers as the plan required (no untracked file and no kept ignored entry
/// outside the installs, or only the planned evidence of a removal), and every install is still
/// accepted with its planned entry count and newest time — each one again before the first one
/// goes.
#[allow(clippy::too_many_arguments)]
fn recheck_install(
    wt: &Path,
    action: &str,
    primary: &Path,
    tip: Option<&str>,
    reports: Option<&Path>,
    planned: &[String],
    removal_preview: bool,
    skip: &[String],
    expected: Option<Install>,
    expected_installs: &[(String, Install)],
) -> Option<&'static str> {
    busy_now(wt, false, Some(primary))
        .or_else(|| {
            let preview = action == "remove" && removal_preview;
            removal_file_refusal(wt, Some(primary), tip, reports, planned, preview, skip)
        })
        .or_else(|| {
            let deadline = Instant::now() + Duration::from_millis(DEFAULT_BUDGET_MS);
            install_changed(wt, expected, expected_installs, removal_preview, deadline)
        })
}

/// The install half of [`recheck_install`] (REQ-1 to REQ-3 and the two planned values): the
/// top-level `node_modules` as the plan judged it, and every accepted folder of REQ-7. A re-walk
/// that runs out of `deadline` answers `budget_spent`: nothing was found to have changed.
fn install_changed(
    wt: &Path,
    expected: Option<Install>,
    expected_installs: &[(String, Install)],
    removal: bool,
    deadline: Instant,
) -> Option<&'static str> {
    let judge = |found: InstallWalk, expected: Install| match found {
        InstallWalk::Accepted(found) if found == expected => None,
        InstallWalk::Spent => Some("budget_spent"),
        _ => Some("node_modules_changed"),
    };
    if let Some(expected) = expected {
        let why = if removal {
            judge(accepted_install(wt, "node_modules", deadline), expected)
        } else {
            (rebuildable_install(wt, deadline) != Some(expected)).then_some("node_modules_changed")
        };
        if why.is_some() {
            return why;
        }
    }
    expected_installs
        .iter()
        .find_map(|(folder, expected)| judge(accepted_install(wt, folder, deadline), *expected))
}

/// The commit and the branch the plan read, read again: a worktree that was switched or
/// committed to since is not the one the plan judged. A caller's entry without them asks nothing.
fn moved_since_plan(wt: &Path, c: &Value) -> Option<&'static str> {
    let head = c["head"].as_str()?;
    let at = git_out(wt, &["rev-parse", "HEAD"]);
    let on = git_out(wt, &["symbolic-ref", "-q", "HEAD"]);
    let branch = on
        .as_deref()
        .map(str::trim)
        .and_then(|r| r.strip_prefix("refs/heads/"));
    (at.as_deref().map(str::trim) != Some(head) || branch != c["branch"].as_str())
        .then_some("head_moved")
}

/// A tracked file on disk that `git status` does not look at (`assume-unchanged`, a lower-case
/// tag of `git ls-files -v`; `skip-worktree`, the tag `S`): its changes would go with the
/// worktree unseen. A file that is not on disk, as in a sparse checkout, holds nothing — and only
/// "not found" says so: an unreadable path keeps, and so does a name that is no UTF-8 (it reads
/// back as another name).
fn hidden_change(wt: &Path) -> Option<&'static str> {
    let Some(listing) = git_out(wt, &["ls-files", "-v", "-z"]) else {
        return Some("status_unknown");
    };
    listing
        .split('\0')
        .filter_map(|entry| entry.split_once(' '))
        .any(|(tag, path)| {
            (tag == "S" || tag.starts_with(|t: char| t.is_ascii_lowercase()))
                && (path.contains('\u{fffd}')
                    || !matches!(
                        fs::symlink_metadata(wt.join(path)),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound
                    ))
        })
        .then_some("tracked_changes")
}

/// The ledger and nesting facts the plan read, read again right before `apply` acts on `wt`
/// (SPEC-20261123-worktree-slots REQ-8): a card claim made after the plan, a ledger that can no
/// longer be read, or a worktree added inside `wt` since, each refuse. `worktrees` is the list
/// `apply` read, canonical paths with the primary first. The claims are read from the ledger of
/// `home` (`$HOME` when `None`), the same one the plan read.
fn recheck_claims_and_nesting(
    wt: &Path,
    top: &Path,
    worktrees: &[PathBuf],
    home: Option<&Path>,
) -> Option<&'static str> {
    if worktrees.iter().any(|q| q != wt && q.starts_with(wt)) {
        return Some("nested_worktree");
    }
    let primary = worktrees.first().map_or(top, PathBuf::as_path);
    match read_claims(top, primary, home) {
        Ok(claims) if claims.worktrees.iter().any(|c| c == wt) => Some("live_claim"),
        Ok(_) => None,
        Err(()) => Some("claim_check_unavailable"),
    }
}

/// A landing cleanup's addition to [`recheck_claims_and_nesting`]: git's list read again, for a
/// worktree added inside `wt` after `apply` read its list, as during an install delete. The other
/// modes do not ask (SPEC-20261231-landing-cleanup-same-rules REQ-12).
fn nested_since(wt: &Path, top: &Path) -> Option<&'static str> {
    let Some(listing) = git_out(top, &["worktree", "list", "--porcelain"]) else {
        return Some("status_unknown");
    };
    parse_worktree_list(&listing)
        .into_iter()
        .filter(|e| !e.bare)
        .map(|e| fs::canonicalize(&e.path).unwrap_or(e.path))
        .any(|q| q != wt && q.starts_with(wt))
        .then_some("nested_worktree")
}

/// SPEC-20261129-worktree-build-trim REQ-12: for a worktree of the place, a reservation of the
/// branch checked out in it right now refuses too.
fn recheck_branch_claim(
    wt: &Path,
    top: &Path,
    primary: &Path,
    home: Option<&Path>,
) -> Option<&'static str> {
    let head = git_out(wt, &["rev-parse", "--symbolic-full-name", "HEAD"]);
    let (Some(head), Ok(claims)) = (head, read_claims(top, primary, home)) else {
        return Some("claim_check_unavailable");
    };
    // A detached HEAD reads as `HEAD`, which no reservation records.
    claims.names_branch(head.trim()).then_some("live_claim")
}

#[cfg(test)]
thread_local!(static BETWEEN_STEPS: std::cell::RefCell<Option<Box<dyn Fn()>>> =
    const { std::cell::RefCell::new(None) });

/// Test seam: what happens in the worktree after the record moves and after the install delete,
/// on this thread only. The tests that set it are unix only.
#[cfg(all(test, unix))]
fn between_steps(hook: Option<Box<dyn Fn()>>) {
    BETWEEN_STEPS.with(|h| *h.borrow_mut() = hook);
}

/// SPEC-20261214-worktree-node-cleanup REQ-11, with the accepted folders of
/// SPEC-20261231-landing-cleanup-same-rules REQ-7: `remove_dir_all` follows no symlink and no
/// Windows junction, so nothing a link in an install points at is touched. Every accepted
/// folder must still be a real folder right before it goes; a link or a file refuses the entry.
fn delete_install(
    wt: &Path,
    delete_top: bool,
    installs: &[(String, Install)],
) -> std::result::Result<(), String> {
    let top = delete_top.then_some("node_modules");
    for folder in top
        .into_iter()
        .chain(installs.iter().map(|(f, _)| f.as_str()))
    {
        let path = wt.join(folder);
        // A link at the folder or above it would send the delete somewhere else.
        if !no_link_on_the_way(wt, Path::new(folder))
            || !fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir())
        {
            return Err(format!("{folder} is no longer a real folder"));
        }
        fs::remove_dir_all(&path).map_err(|e| format!("{folder} could not be removed: {e}"))?;
    }
    Ok(())
}

/// The delete of a worktree of the place: each listed path must still be one of its cargo build
/// folders ([`build_folders`], which follows no link) right before it goes.
fn trim_build_folders(wt: &Path, trim_paths: &[String]) -> std::result::Result<(), String> {
    let build = build_folders(wt);
    for rel in trim_paths {
        let path = wt.join(rel);
        if !build.contains(&path) {
            return Err(format!(
                "{rel} is no longer a cargo build folder under target/"
            ));
        }
        fs::remove_dir_all(&path).map_err(|_| format!("{rel} could not be removed"))?;
    }
    Ok(())
}

/// Deletes the cargo-owned trim paths of `wt` that the plan listed. Each path must still sit
/// directly in `wt/target`, not be a symlink, and still be cargo-owned.
fn trim(wt: &Path, trim_paths: &[String]) -> std::result::Result<(), String> {
    let target = wt.join("target");
    // Audit B1 on PR #2557: never delete through a linked `target` — it may point outside
    // the worktree (a shared build folder). `wt` itself is the canonical worktree path.
    let target_meta = fs::symlink_metadata(&target).map_err(|_| "target/ unavailable")?;
    if !target_meta.is_dir() {
        return Err("target/ is a symlink or not a folder; refused".into());
    }
    let (owned, _) = split_target(&target);
    for rel in trim_paths {
        let path = wt.join(rel);
        if path.parent() != Some(target.as_path()) || !owned.contains(&path) {
            return Err(format!("{rel} is no longer a cargo-owned entry of target/"));
        }
        let meta = fs::symlink_metadata(&path).map_err(|_| format!("{rel} unavailable"))?;
        if meta.file_type().is_symlink() {
            return Err(format!("{rel} is a symlink; refused"));
        }
        let removed = if meta.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        removed.map_err(|_| format!("{rel} could not be removed"))?;
    }
    Ok(())
}

/// What `apply` does with one entry of the recomputed plan, after the digest matched: the
/// linked-worktree check, the re-check right before acting ([`recheck_entry`], asked with the
/// entry's own `action` and, for a removal, the classifier's context — `tip`, `reports` and
/// the entries the plan's `evidence_moves` name), then the evidence moves and the trim or the
/// removal. Its own function so a test can hand it a plan entry whose worktree changed after
/// the plan (audit B2 on #3083).
#[allow(clippy::too_many_arguments)]
fn act_on(
    c: &Value,
    action: &str,
    shown_path: &str,
    primary: &Path,
    top: &Path,
    worktrees: &[PathBuf],
    home: Option<&Path>,
    tip: Option<&str>,
    reports: Option<&Path>,
    pace: &Pace,
) -> std::result::Result<&'static str, String> {
    let wt =
        fs::canonicalize(primary.join(shown_path)).unwrap_or_else(|_| primary.join(shown_path));
    let planned: Vec<String> = c["evidence_moves"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["source"].as_str().map(str::to_string))
        .collect();
    // A `claude` entry that is acted on is one of the place: the plan keeps every other one.
    let place = c["location"] == "claude";
    // SPEC-20261214-worktree-node-cleanup: the plan listed a rebuildable install. Its accepted
    // folders (REQ-7 of SPEC-20261231-landing-cleanup-same-rules) ride with it.
    let install = planned_install(c);
    let installs = planned_installs(c);
    // The removal judgement's re-check takes the disposable table for a proven worktree of a
    // landing exactly as for the removal preview (REQ-1); the accepted folders the plan named
    // are skipped by the file check and judged again by their own walks (REQ-7).
    let removal_preview = pace.remove_place || (place && pace.place_removal.is_some());
    let mut skip: Vec<String> = Vec::new();
    if install.is_some() {
        skip.push("node_modules/".to_string());
    }
    for (folder, _) in &installs {
        skip.push(format!("{folder}/"));
    }
    if wt == primary || !worktrees.contains(&wt) {
        return Err("not a linked worktree of this repository".to_string());
    }
    // SPEC-20261231-landing-cleanup-same-rules REQ-3: everything the plan required, read again.
    // Asked before the first write, after the record moves (with no record left to expect) and
    // after the install folders go (with none left to skip or to walk: one that is there again
    // is a file like any other).
    let landing = place && pace.place_removal.is_some() && !pace.remove_place;
    let recheck = |planned: &[String], installs_gone: bool| -> Option<&'static str> {
        recheck_claims_and_nesting(&wt, top, worktrees, home)
            .or_else(|| {
                // Only a landing hands pairs; it removes worktrees outside the place too.
                pace.place_removal
                    .is_some()
                    .then(|| nested_since(&wt, top))
                    .flatten()
            })
            .or_else(|| {
                place
                    .then(|| recheck_branch_claim(&wt, top, primary, home))
                    .flatten()
            })
            .or_else(|| {
                // A candidate whose plan listed any install — the top-level `node_modules` or an
                // accepted folder of REQ-7 — is re-checked with the install walks; the rest with
                // the plain entry check.
                if !installs_gone && (install.is_some() || !installs.is_empty()) {
                    recheck_install(
                        &wt,
                        action,
                        primary,
                        tip,
                        reports,
                        planned,
                        removal_preview,
                        &skip,
                        install,
                        &installs,
                    )
                } else {
                    recheck_entry(
                        &wt,
                        action,
                        primary,
                        tip,
                        reports,
                        planned,
                        removal_preview,
                        if installs_gone { &[] } else { &skip },
                    )
                }
            })
            .or_else(|| {
                (action == "remove")
                    .then(|| {
                        moved_since_plan(&wt, c)
                            .or_else(|| removal_preview.then(|| hidden_change(&wt)).flatten())
                            .or_else(|| {
                                (landing && !cargo_strangers(&wt).is_empty())
                                    .then_some("files_outside_build_output")
                            })
                    })
                    .flatten()
            })
    };
    if let Some(why) = recheck(&planned, false) {
        Err(format!("refused: {why}"))
    } else if action == "trim" {
        let mut paths: Vec<String> = c["trim_paths"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p.as_str().map(str::to_string))
            .collect();
        // The install goes first, right after its re-check.
        if install.is_some() {
            paths.retain(|p| p != "node_modules");
            delete_install(&wt, true, &[])?;
        }
        let trimmed = if place {
            trim_build_folders(&wt, &paths)
        } else {
            trim(&wt, &paths)
        };
        trimmed.map(|()| "trimmed")
    } else {
        // SPEC-20261204-worktree-gc-moai-evidence REQ-3, D-4: the evidence moves run first,
        // each entry whole or this entry refuses with the reason naming the move, and only a
        // fully moved candidate reaches the removal — still without `--force`. The HOME write
        // check ran once for the whole apply before this first write ([`apply_settled`]).
        let moves: Vec<&Value> = c["evidence_moves"]
            .as_array()
            .map(|m| m.iter().collect())
            .unwrap_or_default();
        if !moves.is_empty() {
            if let Err(why) = move_evidence(&wt, &moves) {
                return Err(format!("refused: {why}"));
            }
            #[cfg(test)]
            BETWEEN_STEPS.with(|h| {
                if let Some(hook) = h.borrow().as_ref() {
                    hook();
                }
            });
            // The moves took time.
            if let Some(why) = recheck(&[], false) {
                return Err(format!("refused: {why}"));
            }
        }
        if install.is_some() || !installs.is_empty() {
            delete_install(&wt, install.is_some(), &installs)?;
            // And so did the install folders.
            #[cfg(test)]
            BETWEEN_STEPS.with(|h| {
                if let Some(hook) = h.borrow().as_ref() {
                    hook();
                }
            });
            if let Some(why) = recheck(&[], true) {
                return Err(format!("refused: {why}"));
            }
        }
        let mut cmd = Command::new(crate::program::resolve("git"));
        scrub_git_env(&mut cmd);
        match cmd
            .arg("-C")
            .arg(primary)
            .args(["worktree", "remove"])
            .arg(&wt)
            .output()
        {
            Ok(o) if o.status.success() => Ok("removed"),
            Ok(o) => Err(format!(
                "git worktree remove refused: {}",
                String::from_utf8_lossy(&o.stderr).trim()
            )),
            Err(_) => Err("git worktree remove could not run".to_string()),
        }
    }
}

/// `worktree.gc.apply` (#2498, WT-9): recomputes the plan with the same inputs and refuses
/// before any write unless its digest equals `plan_digest`. Then, in the plan's order, it
/// acts only on the `trim` and `remove` entries — `trim` deletes the listed cargo-owned
/// paths, `remove` runs `git worktree remove` without `--force` (git refuses a dirty tree;
/// the branch is kept) — after re-checking each worktree right before touching it
/// ([`busy_now`]). A refused or failed entry is reported and the rest go on; nothing is
/// retried.
///
/// Who may run it: the `worktree-gc-apply` command is a user-confirmed step the leader takes on
/// the user's own machine. `card land` also reaches it, through [`crate::worktree_cleanup`], with
/// no confirmation step of its own: once a landing closes a card, its merged, clean worktrees
/// outside `.claude/worktrees/`, and those directly in it that a reservation row of the card
/// proves kit-made ([`Pace::place_removal`]), are removed by this function on the digest of the
/// plan just read (`git worktree remove` without `--force`; the branch stays). The `cleanup` key
/// of the landing answer reports what it did.
#[allow(clippy::too_many_arguments)]
pub fn apply(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    pace: &Pace,
    plan_digest: &str,
    permission_reference: &str,
) -> Result<Value> {
    apply_settled(
        project,
        integration_ref,
        recent,
        budget,
        now_unix,
        pace,
        &[],
        None,
        plan_digest,
        permission_reference,
    )
}

/// SPEC-20261127-home-write-check REQ-35, REQ-36: nothing below a HOME state folder is trimmed or
/// removed while that HOME is refused. Asked for the whole plan before its first entry, of the
/// HOME the caller gave and of this process's own; a plan that touches neither asks nothing.
fn check_homes_touched(plan: &Value, primary: &Path, given: Option<&Path>) -> Result<()> {
    let touched: Vec<PathBuf> = plan["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["action"] == "trim" || c["action"] == "remove")
        .map(|c| primary.join(c["path"].as_str().unwrap_or_default()))
        .collect();
    // `<HOME>/.moai/worktrees`, so the HOME is two folders up.
    let (home_roots, _) = work_roots();
    let own = home_roots.first().and_then(|root| root.ancestors().nth(2));
    for home in given.into_iter().chain(own) {
        if touched
            .iter()
            .any(|path| crate::home_write::under_state_folder(home, path))
        {
            crate::home_write::check(home)?;
        }
    }
    Ok(())
}

/// [`apply`] for a plan made by [`plan_settled`] with the same `settled` paths and `home`: the
/// recomputed plan, and so its digest, is the one that treats those worktrees as settled, and the
/// claims it reads again right before each entry come from the same `home`.
#[allow(clippy::too_many_arguments)]
pub fn apply_settled(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    pace: &Pace,
    settled: &[PathBuf],
    home: Option<&Path>,
    plan_digest: &str,
    permission_reference: &str,
) -> Result<Value> {
    apply_settled_with_plan(
        project,
        integration_ref,
        recent,
        budget,
        now_unix,
        pace,
        settled,
        home,
        plan_digest,
        permission_reference,
    )
    .map(|(_, answer)| answer)
}

/// [`apply_settled`] that also hands back the recomputed plan the apply acted on, for a caller
/// that needs what the plan said about an entry after the entry is gone (the branch of a removed
/// worktree, SPEC-20261219-merged-branch-gc).
#[allow(clippy::too_many_arguments)]
fn apply_settled_with_plan(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    pace: &Pace,
    settled: &[PathBuf],
    home: Option<&Path>,
    plan_digest: &str,
    permission_reference: &str,
) -> Result<(Value, Value)> {
    validate_permission(permission_reference)?;
    let fresh = plan_settled(
        project,
        integration_ref,
        recent,
        budget,
        now_unix,
        false,
        pace,
        settled,
        home,
    )?;
    if fresh["plan_digest"].as_str() != Some(plan_digest) {
        return Err("stale or altered plan: the recomputed digest differs; re-preview required, nothing was written".into());
    }
    let answer = apply_planned(project, &fresh, home, plan_digest, pace)?;
    Ok((fresh, answer))
}

/// Acts on the `trim` and `remove` entries of `fresh`, a plan just recomputed and already
/// accepted by the caller (the digest gate of [`apply_settled`], or the confirmed lines of
/// [`apply_remove_lines`]): the HOME checks, the re-check right before each entry, the evidence
/// moves and the trim or the removal. Its own function so both appliers share one body
/// (SPEC-20261213-worktree-remove-confirmed-lines).
fn apply_planned(
    project: &Path,
    fresh: &Value,
    home: Option<&Path>,
    plan_digest: &str,
    pace: &Pace,
) -> Result<Value> {
    let top = git_out(
        project,
        &["rev-parse", "--path-format=absolute", "--show-toplevel"],
    )
    .map(|s| PathBuf::from(s.trim()))
    .ok_or("not inside a git work tree")?;
    let listing =
        git_out(&top, &["worktree", "list", "--porcelain"]).ok_or("git worktree list failed")?;
    let entries = parse_worktree_list(&listing);
    let worktrees: Vec<PathBuf> = entries
        .iter()
        .filter(|e| !e.bare)
        .map(|e| fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()))
        .collect();
    let primary = worktrees.first().cloned().ok_or("no primary worktree")?;
    check_homes_touched(fresh, &primary, home)?;
    // SPEC-20261204-worktree-gc-moai-evidence REQ-3: the removal re-check recognizes a fresh
    // census of moai evidence with the plan's own rules, so the classifier needs its context —
    // the recomputed plan's integration tip and the resolved reports folder (the resolution
    // [`evidence_reports_dir`] made at plan time). A `None` in either keeps every entry at
    // today's refusal (fail closed).
    let tip = fresh["integration_tip"].as_str().map(str::to_string);
    let reports = evidence_reports_dir(home, &primary).ok();
    // REQ-3, D-4: the HOME write check of the reports destination, once for the whole apply
    // and before its first move — the gate `reports_move::apply` runs before its own moves
    // (`crate::home_write::check`). A HOME that refuses writes stops the apply before anything
    // is written; a HOME that cannot be resolved is left to each entry's re-check refusal.
    let moves_evidence = fresh["candidates"].as_array().is_some_and(|cs| {
        cs.iter().any(|c| {
            c["action"] == "remove"
                && c["evidence_moves"]
                    .as_array()
                    .is_some_and(|m| !m.is_empty())
        })
    });
    if moves_evidence {
        if let Some(h) = home
            .map(PathBuf::from)
            .or_else(|| crate::home_workdir::home().ok())
        {
            crate::home_write::check(&h)?;
        }
    }

    let mut results = Vec::new();
    let mut not_done = 0usize;
    for c in fresh["candidates"].as_array().into_iter().flatten() {
        let action = c["action"].as_str().unwrap_or("skip");
        if action != "trim" && action != "remove" {
            continue;
        }
        let shown_path = c["path"].as_str().unwrap_or_default().to_string();
        let outcome = act_on(
            c,
            action,
            &shown_path,
            &primary,
            &top,
            &worktrees,
            home,
            tip.as_deref(),
            reports.as_deref(),
            pace,
        );
        let (status, detail) = match outcome {
            Ok(s) => (s, Value::Null),
            Err(e) => {
                not_done += 1;
                (
                    if e.starts_with("refused") {
                        "refused"
                    } else {
                        "failed"
                    },
                    json!(e),
                )
            }
        };
        results.push(
            json!({"path": shown_path, "action": action, "status": status, "detail": detail}),
        );
    }
    Ok(json!({
        "schema_version": 1,
        "status": if results.is_empty() { "unchanged" } else if not_done == 0 { "applied" } else { "partial" },
        "plan_digest": plan_digest,
        "results": results,
        "retry": "none: a refused or failed entry is reported, never retried",
        "network": "disabled",
        "writes": !results.is_empty(),
    }))
}

// SPEC-20261201-worktree-remove-confirm: the removal preview and its apply. The place geometry
// is shared with the trim plan; only the flag pair differs ([`Pace::remove_place`] against
// [`Pace::trim_place`]), so every skip rule of [`plan_settled`] and [`apply_settled`] holds
// here too.

/// The primary checkout of the repository `project` is in, as [`plan_settled`] reads it: the
/// first entry of `git worktree list`, resolved. No apply removes it, so the ready-made apply line
/// names it (SPEC-20261222-worktree-remove-apply-recheck REQ-5).
pub fn primary_checkout(project: &Path) -> Result<PathBuf> {
    let listing =
        git_out(project, &["worktree", "list", "--porcelain"]).ok_or("git worktree list failed")?;
    parse_worktree_list(&listing)
        .first()
        .map(|e| fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()))
        .ok_or_else(|| "no primary worktree".to_string())
}

/// The removal preview of the place (SPEC-20261201-worktree-remove-confirm REQ-1, REQ-3):
/// [`plan_settled`] over the primary checkout's `.claude/worktrees/` folder with
/// [`Pace::remove_place`] on, so a merged, clean, unreserved, idle, unlocked, quiet worktree
/// directly in it is a `remove` entry and nothing else is; the folder's fixed slots and deeper
/// paths stay listed as `skip`, and no worktree outside the folder is listed. The `cap` block
/// reports against `max_worktrees`; the envelope stays read-only and its `plan_digest` binds
/// the `remove` set.
#[allow(clippy::too_many_arguments)]
pub fn plan_remove_place(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    max_worktrees: usize,
    cursor: Option<&str>,
    max_checked: Option<usize>,
) -> Result<Value> {
    plan_settled(
        project,
        integration_ref,
        recent,
        budget,
        now_unix,
        false,
        // Not `claude_place_only`: that filter lists direct children only, and the preview must
        // keep the folder's fixed slots and deeper paths visible (D-8). `remove_place` scopes
        // the listing to the folder itself. C-856 (REQ-1): the cursor and the check cap make
        // the plan a page — the answer names what it examined and what is left.
        &Pace {
            remove_place: true,
            max_worktrees: Some(max_worktrees),
            cursor: cursor.map(str::to_string),
            max_checked,
            ..Pace::default()
        },
        &[],
        None,
    )
}

/// [`apply_settled`] for the removal preview ([`plan_remove_place`]): the same Pace minus the
/// cap, so the recomputed plan — and so the digest gate — sees exactly what the plan saw.
/// REQ-10, REQ-11: when at least one entry came back `removed`, `git worktree prune` runs once
/// in the repository and its outcome is reported in the answer's `prune` key, and the
/// per-entry results stand whatever the prune did. With no removal the key says `ran: false`
/// and no prune runs.
#[allow(clippy::too_many_arguments)]
pub fn apply_remove_place(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    cursor: Option<&str>,
    max_checked: Option<usize>,
    plan_digest: &str,
    permission_reference: &str,
) -> Result<Value> {
    let (fresh, answer) = apply_settled_with_plan(
        project,
        integration_ref,
        recent,
        budget,
        now_unix,
        // C-856 (SPEC-20261210-cleanup-pages REQ-2): the plan's next_cursor and check cap
        // bound the recomputation to the page the user confirmed — the apply examines that
        // page, not a fresh page the budget might land on.
        &Pace {
            remove_place: true,
            cursor: cursor.map(str::to_string),
            max_checked,
            ..Pace::default()
        },
        &[],
        None,
        plan_digest,
        permission_reference,
    )?;
    finish_remove(project, integration_ref, &fresh, answer)
}

/// The branch each `remove` candidate of `plan` had, by its shown path (`None`: a detached head).
fn planned_branches(plan: &Value) -> std::collections::BTreeMap<String, Option<String>> {
    plan["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["action"] == "remove")
        .filter_map(|c| {
            Some((
                c["path"].as_str()?.to_string(),
                c["branch"].as_str().map(str::to_string),
            ))
        })
        .collect()
}

/// The `branch` entry of one removed worktree (SPEC-20261219-merged-branch-gc REQ-1..5, REQ-7):
/// a detached worktree is `absent`; otherwise the branch the `branch_gc` plan read after the
/// prune lists as `delete` goes through `git branch -d` ([`crate::branch_gc::delete_planned`]),
/// and any other row is `kept` with the plan's own reasons. A plan that could not be read is
/// `failed`; the worktree removal stands either way.
fn branch_outcome(
    project: &Path,
    name: Option<&str>,
    branch_plan: &std::result::Result<Value, String>,
) -> Value {
    let Some(name) = name else {
        return json!({"name": Value::Null, "tip": Value::Null, "status": "absent", "reasons": []});
    };
    let outcome = |tip: Value, status: &str, reasons: Value, detail: Value| json!({"name": name, "tip": tip, "status": status, "reasons": reasons, "detail": detail});
    let plan = match branch_plan {
        Ok(plan) => plan,
        Err(e) => return outcome(Value::Null, "failed", json!([]), json!(e)),
    };
    let Some(planned) = plan["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["branch"].as_str() == Some(name))
    else {
        // No local branch of that name any more: nothing to delete.
        return outcome(Value::Null, "absent", json!([]), Value::Null);
    };
    let tip = planned["tip"].clone();
    if planned["action"] != "delete" {
        return outcome(tip, "kept", planned["reasons"].clone(), Value::Null);
    }
    match crate::branch_gc::delete_planned(project, name, tip.as_str().unwrap_or_default()) {
        Ok(deleted) => outcome(json!(deleted), "deleted", json!([]), Value::Null),
        // The branch changed after the plan, or git refused `-d`: it stays.
        Err(("refused", detail)) => outcome(tip, "kept", json!([]), json!(detail)),
        Err((_, detail)) => outcome(tip, "failed", json!([]), json!(detail)),
    }
}

/// The tail both removal appliers share: when at least one entry came back `removed`, one
/// `git worktree prune` runs and its outcome rides in the answer's `prune` key; then the branch
/// of each removed worktree is judged by one `branch_gc` plan read after the prune and goes with
/// the worktree only when that plan lists it as `delete` (SPEC-20261219-merged-branch-gc). With no
/// removal no branch command runs. `plan` is the recomputed plan the apply acted on.
fn finish_remove(
    project: &Path,
    integration_ref: &str,
    plan: &Value,
    mut answer: Value,
) -> Result<Value> {
    let removed = answer["results"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|r| r["status"] == "removed"));
    if !removed {
        answer["prune"] = json!({
            "ran": false,
            "ok": Value::Null,
            "detail": "no worktree was removed",
        });
        return Ok(answer);
    }
    let top = git_out(
        project,
        &["rev-parse", "--path-format=absolute", "--show-toplevel"],
    )
    .map(|s| PathBuf::from(s.trim()))
    .ok_or("not inside a git work tree")?;
    let mut cmd = Command::new(crate::program::resolve("git"));
    scrub_git_env(&mut cmd);
    let (prune_ok, detail) = match cmd.arg("-C").arg(&top).args(["worktree", "prune"]).output() {
        Ok(o) if o.status.success() => (true, "ok".to_string()),
        Ok(o) => {
            let raw = String::from_utf8_lossy(&o.stderr).into_owned();
            let text = raw.trim();
            let text = if text.len() > 200 {
                text.get(text.len() - 200..).unwrap_or(text)
            } else {
                text
            };
            (
                false,
                if text.is_empty() {
                    "git worktree prune failed".to_string()
                } else {
                    text.to_string()
                },
            )
        }
        Err(_) => (false, "git worktree prune could not run".to_string()),
    };
    answer["prune"] = json!({"ran": true, "ok": prune_ok, "detail": detail});

    // One branch plan for the whole run, read after the prune so the removed worktrees no longer
    // hold their branches; each removed row then carries its own `branch` entry.
    let branches = planned_branches(plan);
    let branch_of = |row: &Value| -> Option<String> {
        row["path"]
            .as_str()
            .and_then(|p| branches.get(p))
            .cloned()
            .flatten()
    };
    let rows = answer["results"].as_array().cloned().unwrap_or_default();
    let any_named = rows
        .iter()
        .any(|r| r["status"] == "removed" && branch_of(r).is_some());
    // A run whose removed worktrees were all detached reads no branch plan and runs no branch
    // command (REQ-7).
    let branch_plan = if any_named {
        crate::branch_gc::plan(project, integration_ref, None)
    } else {
        Err("no removed worktree had a branch".to_string())
    };
    if let Some(rows) = answer["results"].as_array_mut() {
        for r in rows.iter_mut().filter(|r| r["status"] == "removed") {
            let name = branch_of(r);
            r["branch"] = branch_outcome(project, name.as_deref(), &branch_plan);
        }
    }
    Ok(answer)
}

const STALE_LINES: &str = "stale or altered plan: the confirmed lines do not match the confirm code; re-preview required, nothing was written";

/// The `line_digest` of one `remove` candidate of the removal preview
/// (SPEC-20261213-worktree-remove-confirmed-lines REQ-1): the first 16 hex of the digest of its
/// path, its head and the basis of its verdict. It is a confirm code, not a security boundary:
/// the re-check right before each removal decides.
fn remove_line_digest(c: &Value) -> String {
    let mut record = json!({
        "path": c["path"],
        "head": c["head"],
        "basis": {
            "reasons": c["reasons"],
            "evidence_moves": c["evidence_moves"],
            "disposable_rules": c["disposable_rules"],
        },
    });
    // SPEC-20261214-worktree-node-cleanup REQ-10: a rebuildable install binds its entry count
    // and newest time, so a change inside it after the preview changes the line digest. The
    // accepted folders of SPEC-20261231-landing-cleanup-same-rules REQ-7 bind the same way.
    if let Some(found) = planned_install(c) {
        record["install"] = json!([found.entries, found.newest_ns]);
    }
    let installs: Vec<Value> = c["workspace_installs"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !installs.is_empty() {
        record["workspace_installs"] = Value::Array(installs);
    }
    crate::digest(
        serde_json::to_string(&record)
            .unwrap_or_default()
            .as_bytes(),
    )
    .trim_start_matches("sha256:")
    .chars()
    .take(16)
    .collect()
}

/// The plan digest of the removal preview: the digest of its line digests in path order
/// (REQ-2).
fn digest_of_lines(lines: &[String]) -> String {
    crate::digest(serde_json::to_string(lines).unwrap_or_default().as_bytes())
}

/// One confirmed line `<path>:<line_digest>` as the apply line of the removal preview prints it
/// (REQ-3); `None` for a line that is not of that shape.
fn parse_remove_line(text: &str) -> Option<(String, String)> {
    let (path, digest) = text.rsplit_once(':')?;
    (!path.is_empty() && digest.len() == 16 && digest.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| (path.to_string(), digest.to_string()))
}

/// `worktree-remove-apply` with `--line` (SPEC-20261213-worktree-remove-confirmed-lines
/// REQ-5 to REQ-9): acts on the confirmed lines only. The line digests of the given lines must
/// hash to `plan_digest` (REQ-6); then only the worktrees the lines name are planned again
/// ([`Pace::only`]), a line whose recomputed entry is still `remove` with the same
/// `line_digest` goes to the shared apply with its re-check right before the removal (REQ-7),
/// and any other line is skipped with its reason while the rest go on (REQ-8). A worktree no
/// line names is never touched (REQ-9). The prune after a removal is the same as
/// [`apply_remove_place`]'s (REQ-12).
#[allow(clippy::too_many_arguments)]
pub fn apply_remove_lines(
    project: &Path,
    integration_ref: &str,
    recent: Duration,
    budget: Duration,
    now_unix: Option<u64>,
    lines: &[String],
    plan_digest: &str,
    permission_reference: &str,
) -> Result<Value> {
    validate_permission(permission_reference)?;
    let mut given: Vec<(String, String)> = lines
        .iter()
        .map(|l| parse_remove_line(l).ok_or(STALE_LINES))
        .collect::<std::result::Result<_, _>>()?;
    given.sort();
    if given.is_empty() || given.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(STALE_LINES.into());
    }
    let line_digests: Vec<String> = given.iter().map(|(_, d)| d.clone()).collect();
    if digest_of_lines(&line_digests) != plan_digest {
        return Err(STALE_LINES.into());
    }

    let top = git_out(
        project,
        &["rev-parse", "--path-format=absolute", "--show-toplevel"],
    )
    .map(|s| PathBuf::from(s.trim()))
    .ok_or("not inside a git work tree")?;
    let listing =
        git_out(&top, &["worktree", "list", "--porcelain"]).ok_or("git worktree list failed")?;
    let listed: Vec<PathBuf> = parse_worktree_list(&listing)
        .iter()
        .filter(|e| !e.bare)
        .map(|e| fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()))
        .collect();
    let primary = listed.first().cloned().ok_or("no primary worktree")?;
    let place_of = |path: &str| {
        let at = primary.join(path);
        fs::canonicalize(&at).unwrap_or(at)
    };
    let only: Vec<PathBuf> = given
        .iter()
        .map(|(p, _)| place_of(p))
        .filter(|wt| *wt != primary && listed.contains(wt))
        .collect();
    let pace = Pace {
        remove_place: true,
        only: only.clone(),
        ..Pace::default()
    };
    let fresh = if only.is_empty() {
        json!({"candidates": [], "integration_tip": Value::Null})
    } else {
        plan_settled(
            project,
            integration_ref,
            recent,
            budget,
            now_unix,
            false,
            &pace,
            &[],
            None,
        )?
    };

    let mut confirmed: Vec<Value> = Vec::new();
    let mut skipped: Vec<(String, String)> = Vec::new();
    for (path, digest) in &given {
        let wt = place_of(path);
        if !only.contains(&wt) {
            skipped.push((
                path.clone(),
                "no longer a worktree of this clone".to_string(),
            ));
            continue;
        }
        let now_entry = fresh["candidates"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["path"].as_str() == Some(path.as_str()));
        match now_entry {
            Some(c) if c["action"] == "remove" && c["line_digest"].as_str() == Some(digest) => {
                confirmed.push(c.clone());
            }
            Some(c) => {
                let reasons: Vec<&str> = c["reasons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                skipped.push((
                    path.clone(),
                    format!(
                        "changed since the plan: now {} ({})",
                        c["action"].as_str().unwrap_or("skip"),
                        reasons.join(", ")
                    ),
                ));
            }
            None => skipped.push((
                path.clone(),
                "no longer a removal candidate of the place".to_string(),
            )),
        }
    }

    let mut acting = fresh.clone();
    acting["candidates"] = json!(confirmed);
    let mut answer = apply_planned(project, &acting, None, plan_digest, &pace)?;
    let mut results: Vec<Value> = answer["results"].as_array().cloned().unwrap_or_default();
    for (path, why) in skipped {
        results.push(
            json!({"path": path, "action": "remove", "status": "skipped", "detail": format!("skipped: {why}")}),
        );
    }
    results.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    let all_done = results
        .iter()
        .all(|r| r["status"] == "removed" || r["status"] == "trimmed");
    answer["status"] = json!(if results.is_empty() {
        "unchanged"
    } else if all_done {
        "applied"
    } else {
        "partial"
    });
    answer["results"] = json!(results);
    answer["mode"] = json!("confirmed_lines");
    finish_remove(project, integration_ref, &acting, answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serialises the tests that touch the process environment or run the scans: a stub
    /// `lsof` on the `PATH` and a filled command cache must not leak into each other.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Empties the two command caches, so a test starts its own scans.
    fn test_clear_process_caches() {
        *CWDS_CACHE.slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *OPEN_CACHE.slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// The preserved-place check reads folder names, not a `/`-joined string: a child of the folder
    /// run matches, the run itself and a near-miss spelling do not.
    #[test]
    fn a_folder_run_matches_only_before_a_child_component() {
        let run = [".claude", "worktrees"];
        assert!(has_folders_before_a_child(
            Path::new("repo/.claude/worktrees/lane-01"),
            &run
        ));
        assert!(has_folders_before_a_child(
            Path::new("repo/.claude/worktrees/lane-01/deeper"),
            &run
        ));
        assert!(!has_folders_before_a_child(
            Path::new("repo/.claude/worktrees"),
            &run
        ));
        assert!(!has_folders_before_a_child(
            Path::new("repo/x.claude/worktrees/lane-01"),
            &run
        ));
        assert!(!has_folders_before_a_child(
            Path::new("repo/.claude/other/worktrees/lane-01"),
            &run
        ));
        assert!(has_folders_before_a_child(
            Path::new("/h/.moai/worktrees/projects/p/w"),
            &[".moai", "worktrees", "projects"]
        ));
    }

    fn eligible() -> Facts {
        Facts {
            merged: Some(true),
            tracked_dirty: Some(false),
            untracked: Some(0),
            ignored_outside_build: Some(0),
            in_use: Some(false),
            change_age_secs: Some(7_200),
            has_build_output: true,
            ..Default::default()
        }
    }

    /// SPEC-20261121-cheap-process-scan REQ-3: the cheap `lsof` options still see a file another
    /// process holds open and the working folder of another process (a real `lsof` or `/proc`).
    // Windows has no lsof and the test feeds the scan a /bin/sh stand-in, so this test stays unix-only.
    #[cfg(unix)]
    #[test]
    fn the_cheap_scans_still_see_a_held_file_and_a_working_folder() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // A fresh scan each round: the command cache is per command, and this loop of one
        // test process is not one command (the file is only held open after a moment).
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let held = root.join("held.txt");
        let work = root.join("work");
        fs::write(&held, "x").unwrap();
        fs::create_dir(&work).unwrap();
        let script = format!(
            "exec 3<'{}'; cd '{}'; exec sleep 30",
            held.display(),
            work.display()
        );
        let mut child = Command::new("sh")
            .args(["-c", &script])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        let (mut file_seen, mut cwd_seen) = (false, false);
        while start.elapsed() < Duration::from_secs(20) && !(file_seen && cwd_seen) {
            test_clear_process_caches();
            file_seen = open_file_paths().is_some_and(|v| v.iter().any(|p| p == &held));
            cwd_seen = process_cwds().is_some_and(|v| {
                v.iter()
                    .any(|p| fs::canonicalize(p).unwrap_or(p.clone()) == work)
            });
            std::thread::sleep(Duration::from_millis(200));
        }
        let _ = child.kill();
        let _ = child.wait();
        assert!(file_seen, "the held file was not listed");
        assert!(cwd_seen, "the working folder was not listed");
    }

    /// A process of a listing: its id and its descriptors as `(descriptor, name)`.
    type Proc = (u32, Vec<(&'static str, &'static str)>);

    /// The one listing now read (`lsof -F fn`).
    fn render_now(procs: &[Proc]) -> String {
        let mut out = String::new();
        for (pid, files) in procs {
            out.push_str(&format!("p{pid}\n"));
            for (fd, name) in files {
                out.push_str(&format!("f{fd}\nn{name}\n"));
            }
        }
        out
    }

    /// What the earlier working-folder scan read (`lsof -a -d cwd -Fn`).
    fn render_old_cwd(procs: &[Proc]) -> String {
        let mut out = String::new();
        for (pid, files) in procs {
            out.push_str(&format!("p{pid}\n"));
            for (_, name) in files.iter().filter(|(fd, _)| *fd == "cwd") {
                out.push_str(&format!("n{name}\n"));
            }
        }
        out
    }

    /// What the earlier open-file scan read (`lsof -Fn`: every descriptor, working folder too).
    fn render_old_open(procs: &[Proc]) -> String {
        let mut out = String::new();
        for (pid, files) in procs {
            out.push_str(&format!("p{pid}\n"));
            for (_, name) in files {
                out.push_str(&format!("n{name}\n"));
            }
        }
        out
    }

    /// The two earlier parsers, as they were.
    fn old_cwds(text: &str) -> Vec<PathBuf> {
        text.lines()
            .filter_map(|l| l.strip_prefix('n'))
            .map(PathBuf::from)
            .collect()
    }

    fn old_open(text: &str) -> Vec<PathBuf> {
        text.lines()
            .filter_map(|l| l.strip_prefix('n'))
            .filter(|l| l.starts_with('/'))
            .map(PathBuf::from)
            .collect()
    }

    /// SPEC-20261121-process-scan-snapshot REQ-4, REQ-5, REQ-9: twelve situations, each read the
    /// earlier way (two listings) and the new way (one), and judged against a folder by path
    /// prefix: the same working folders, the same open files and the same verdicts.
    #[test]
    fn one_listing_gives_the_answers_of_the_two_earlier_scans_in_twelve_situations() {
        // (what a process does, the folder judged, working folder inside, open file inside)
        let situations: Vec<(&str, Vec<Proc>, &str, bool, bool)> = vec![
            (
                "a working folder inside",
                vec![(1, vec![("cwd", "/w/proj/src"), ("txt", "/bin/sh")])],
                "/w/proj",
                true,
                true,
            ),
            (
                "an open file inside",
                vec![(1, vec![("cwd", "/"), ("3r", "/w/proj/f.txt")])],
                "/w/proj",
                false,
                true,
            ),
            (
                "both",
                vec![(1, vec![("cwd", "/w/proj"), ("4w", "/w/proj/log")])],
                "/w/proj",
                true,
                true,
            ),
            (
                "neither",
                vec![(1, vec![("cwd", "/elsewhere"), ("3r", "/etc/hosts")])],
                "/w/proj",
                false,
                false,
            ),
            (
                "a path with a space",
                vec![(1, vec![("cwd", "/w/my proj/src")])],
                "/w/my proj",
                true,
                true,
            ),
            (
                "a link path is not the canonical one",
                vec![(1, vec![("cwd", "/tmp/proj/x")])],
                "/private/tmp/proj",
                false,
                false,
            ),
            (
                "a sibling whose name only starts the same",
                vec![(
                    1,
                    vec![("cwd", "/w/proj-other/x"), ("3r", "/w/proj-other/y")],
                )],
                "/w/proj",
                false,
                false,
            ),
            (
                "the parent is the working folder",
                vec![(1, vec![("cwd", "/w")])],
                "/w/proj",
                false,
                false,
            ),
            (
                "the root is the working folder",
                vec![(1, vec![("cwd", "/")])],
                "/w/proj",
                false,
                false,
            ),
            (
                "sockets and arrows beside a socket file inside",
                vec![(
                    1,
                    vec![
                        ("cwd", "/"),
                        ("5u", "*:8080"),
                        ("6u", "->0xabc"),
                        ("7u", "/w/proj/s.sock"),
                    ],
                )],
                "/w/proj",
                false,
                true,
            ),
            (
                "several processes hold one file",
                vec![
                    (1, vec![("3r", "/w/proj/f")]),
                    (2, vec![("3r", "/w/proj/f")]),
                    (3, vec![("cwd", "/x")]),
                ],
                "/w/proj",
                false,
                true,
            ),
        ];
        assert_eq!(situations.len(), 11);
        for (what, procs, folder, cwd_hit, open_hit) in &situations {
            let (cwds, open) = parse_listing(&render_now(procs));
            assert_eq!(
                cwds,
                old_cwds(&render_old_cwd(procs)),
                "{what}: working folders"
            );
            assert_eq!(
                open,
                old_open(&render_old_open(procs)),
                "{what}: open files"
            );
            let folder = Path::new(folder);
            assert_eq!(
                cwds.iter().any(|c| c.starts_with(folder)),
                *cwd_hit,
                "{what}"
            );
            assert_eq!(
                open.iter().any(|p| p.starts_with(folder)),
                *open_hit,
                "{what}"
            );
        }
        // The twelfth: nothing listed, and a listing cut off in the middle of a line.
        assert_eq!(parse_listing(""), (vec![], vec![]));
        let cut = "p1\nfcwd\nn/w/pr";
        let (cwds, open) = parse_listing(cut);
        assert_eq!(cwds, old_cwds("p1\nn/w/pr"));
        assert_eq!(open, old_open("p1\nn/w/pr"));
        assert!(!open.iter().any(|p| p.starts_with("/w/proj")));
    }

    /// The command cache answers every question of one command from one read, and a failed
    /// read is not kept (the next question reads again).
    #[test]
    fn once_cache_answers_without_a_second_read_and_drops_a_failed_read() {
        let cache = OnceCache::<Vec<PathBuf>>::new();
        let reads = std::cell::Cell::new(0u32);
        let scan = || {
            reads.set(reads.get() + 1);
            Some(Vec::<PathBuf>::new())
        };
        assert!(cache.get(scan).is_some());
        assert!(cache.get(scan).is_some());
        assert_eq!(reads.get(), 1, "the second question read the table again");
        // A failed read gives no answer and leaves nothing behind: the next question reads again.
        let fresh = OnceCache::<Vec<PathBuf>>::new();
        assert!(fresh.get(|| None).is_none());
        assert!(fresh.get(scan).is_some());
        assert_eq!(reads.get(), 2, "a failed read was kept");
    }

    /// REQ-3: a second question of the same command answers from the command cache. A value
    /// planted in the cache comes back for the second question — a real scan would return
    /// something else — and the machine listing of the open-file scan seeds the other cache,
    /// so a command that asks for both never scans twice for the same information.
    #[test]
    fn a_second_question_answers_from_the_command_cache() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        test_clear_process_caches();

        // The working-folder cache answers both questions from the planted value.
        let planted_cwds = vec![PathBuf::from("/nowhere/wt/a")];
        *CWDS_CACHE.slot.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(std::sync::Arc::new(planted_cwds.clone()));
        let a = process_cwds().unwrap();
        let b = process_cwds().unwrap();
        assert_eq!(a, planted_cwds, "the first question did not read the cache");
        assert_eq!(b, a, "the second question ran a new scan");

        // The open-file cache answers both questions, and its listing seeds the working-folder
        // cache of the same command.
        let planted_open = vec![PathBuf::from("/nowhere/open")];
        let listing_cwds = vec![PathBuf::from("/nowhere/wt/b")];
        *OPEN_CACHE.slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::sync::Arc::new((
            planted_open.clone(),
            listing_cwds.clone(),
        )));
        *CWDS_CACHE.slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let o1 = open_file_paths().unwrap();
        let o2 = open_file_paths().unwrap();
        assert_eq!(
            o1, planted_open,
            "the first open question did not read the cache"
        );
        assert_eq!(o2, o1, "the second open question ran a new scan");
        let seeded = process_cwds().unwrap();
        assert_eq!(
            seeded, listing_cwds,
            "the open listing did not seed the cwd cache"
        );

        test_clear_process_caches();
    }

    #[test]
    fn recency_boundary_is_exactly_the_window() {
        assert!(is_recent(7_199, 7_200));
        assert!(!is_recent(7_200, 7_200));
        let mut f = eligible();
        f.change_age_secs = Some(7_199);
        assert_eq!(decide(&f, 7_200), ("skip", vec!["recent_change"]));
        f.change_age_secs = Some(7_200);
        assert_eq!(decide(&f, 7_200).0, "remove");
    }

    #[test]
    fn every_unknown_or_blocking_fact_skips() {
        type Edit = fn(&mut Facts);
        let cases: [(Edit, &str); 14] = [
            (|f| f.primary = true, "primary"),
            (|f| f.preserved_location = true, "preserved_location"),
            (|f| f.current_directory = true, "current_directory"),
            (|f| f.locked = true, "locked"),
            (|f| f.prunable = true, "prunable"),
            (|f| f.budget_spent = true, "budget_spent"),
            (|f| f.merged = Some(false), "not_merged"),
            (|f| f.merged = None, "merged_unknown"),
            (|f| f.tracked_dirty = Some(true), "tracked_changes"),
            (|f| f.tracked_dirty = None, "status_unknown"),
            (|f| f.in_use = Some(true), "process_in_use"),
            (|f| f.in_use = None, "process_check_unavailable"),
            (|f| f.change_age_secs = None, "change_age_unknown"),
            (|f| f.change_age_secs = Some(0), "recent_change"),
        ];
        for (edit, why) in cases {
            let mut f = eligible();
            edit(&mut f);
            assert_eq!(decide(&f, 7_200), ("skip", vec![why]), "{why}");
        }
    }

    /// #2498: `trim` re-checks each listed path right before deleting it. A path that is no
    /// longer cargo-owned (its `.cargo-lock` marker gone, e.g. a lane folder put in its place
    /// after the plan) is refused and kept, and so is one outside `target/`.
    #[test]
    fn trim_refuses_a_path_that_is_no_longer_cargo_owned() {
        let dir = tempfile::TempDir::new().unwrap();
        let wt = dir.path();
        fs::create_dir_all(wt.join("target/debug")).unwrap();
        fs::write(wt.join("target/debug/note.md"), "lane note\n").unwrap();
        let err = trim(wt, &["target/debug".to_string()]).unwrap_err();
        assert!(err.contains("no longer a cargo-owned"), "{err}");
        assert!(wt.join("target/debug/note.md").exists());
        fs::write(wt.join("keep.txt"), "x\n").unwrap();
        assert!(trim(wt, &["keep.txt".to_string()]).is_err());
        assert!(wt.join("keep.txt").exists());
        // Control: with the marker back it is cargo-owned and trimmed.
        fs::write(wt.join("target/debug/.cargo-lock"), "").unwrap();
        trim(wt, &["target/debug".to_string()]).unwrap();
        assert!(!wt.join("target/debug").exists());
    }

    /// Audit B1 on PR #2557: `trim` itself refuses when `target` is a symlink, even if a
    /// caller passes paths that look planned — the delete never follows the link out.
    #[cfg(unix)]
    #[test]
    fn trim_refuses_a_symlinked_target_folder() {
        let dir = tempfile::TempDir::new().unwrap();
        let wt = dir.path().join("wt");
        let outside = dir.path().join("outside");
        fs::create_dir_all(outside.join("debug")).unwrap();
        fs::write(outside.join("debug/.cargo-lock"), "").unwrap();
        fs::write(outside.join("debug/other-lane.rlib"), "x").unwrap();
        fs::create_dir_all(&wt).unwrap();
        std::os::unix::fs::symlink(&outside, wt.join("target")).unwrap();
        let err = trim(&wt, &["target/debug".to_string()]).unwrap_err();
        assert!(err.contains("symlink"), "{err}");
        assert!(outside.join("debug/other-lane.rlib").exists());
        let (owned, other) = split_target(&wt.join("target"));
        assert!(owned.is_empty(), "{owned:?}");
        assert!(
            !other.is_empty(),
            "a linked target counts as files outside the build"
        );
    }

    /// #2498 N3, narrowed by #2879: clean and merged but never built and holding nothing is
    /// kept while its last change is under a day old (a lane may have just made it), and
    /// removed after that (N/N+1 at the edge).
    #[test]
    fn an_empty_worktree_is_kept_for_a_day_then_removed() {
        let mut f = eligible();
        f.has_build_output = false;
        f.change_age_secs = Some(EMPTY_KEEP_SECS - 1);
        assert_eq!(decide(&f, 7_200), ("skip", vec!["empty_worktree"]));
        f.change_age_secs = Some(EMPTY_KEEP_SECS);
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        f.has_build_output = true;
        f.change_age_secs = Some(7_200);
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
    }

    /// A settled worktree (its card's reservations ended) is judged without the recent-change
    /// window and the empty-worktree guard, and by every other reason as before.
    #[test]
    fn a_settled_worktree_ignores_time_and_nothing_else() {
        let mut f = eligible();
        f.settled = true;
        f.has_build_output = false;
        f.change_age_secs = Some(0);
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        f.change_age_secs = None;
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        f.change_age_secs = Some(0);
        f.live_claim = true;
        assert_eq!(decide(&f, 7_200), ("skip", vec!["live_claim"]));
        f.live_claim = false;
        f.in_use = Some(true);
        assert_eq!(decide(&f, 7_200), ("skip", vec!["process_in_use"]));
        f.in_use = Some(false);
        f.tracked_dirty = Some(true);
        assert_eq!(decide(&f, 7_200), ("skip", vec!["tracked_changes"]));
        f.tracked_dirty = Some(false);
        f.merged = Some(false);
        assert_eq!(decide(&f, 7_200), ("skip", vec!["not_merged"]));
        // The same facts without `settled` are kept by time.
        let mut f = eligible();
        f.has_build_output = false;
        f.change_age_secs = Some(0);
        assert_eq!(decide(&f, 7_200), ("skip", vec!["recent_change"]));
    }

    #[test]
    fn leftovers_downgrade_remove_to_trim_or_skip() {
        assert_eq!(decide(&eligible(), 7_200), ("remove", vec![]));
        let mut f = eligible();
        f.untracked = Some(1);
        assert_eq!(decide(&f, 7_200), ("trim", vec!["untracked_files"]));
        let mut f = eligible();
        f.ignored_outside_build = Some(1);
        assert_eq!(
            decide(&f, 7_200),
            ("trim", vec!["ignored_files_outside_build_output"])
        );
        let mut f = eligible();
        f.untracked = None;
        assert_eq!(decide(&f, 7_200), ("trim", vec!["file_census_unknown"]));
        f.has_build_output = false;
        assert_eq!(
            decide(&f, 7_200),
            ("skip", vec!["file_census_unknown", "no_build_output"])
        );
    }

    /// A removable entry (`Facts::removable`, SPEC-20261201-worktree-remove-confirm AC-5): the
    /// clean facts of the removal preview's place candidate. Unlike a trim-mode place entry it
    /// carries `removable`, and `build_only` stays off — the flag pair never comes together.
    fn removable() -> Facts {
        Facts {
            merged: Some(true),
            tracked_dirty: Some(false),
            untracked: Some(0),
            ignored_outside_build: Some(0),
            in_use: Some(false),
            open_files: Some(false),
            change_age_secs: Some(7_200),
            has_build_output: true,
            removable: true,
            ..Default::default()
        }
    }

    /// SPEC-20261201-worktree-remove-confirm AC-5, D-4: a removable entry decides `remove`
    /// only when every existing guard is silent, and every existing reason still blocks it —
    /// the shared guards of [`decide`], the open-file facts it now consults for a removable
    /// entry, the census reasons of the tail, and the young empty-worktree window.
    #[test]
    fn a_removable_entry_removes_only_when_every_existing_guard_is_silent() {
        assert_eq!(decide(&removable(), 7_200), ("remove", vec![]));
        type Edit = fn(&mut Facts);
        let cases: [(Edit, &str); 24] = [
            (|f| f.primary = true, "primary"),
            (|f| f.preserved_location = true, "preserved_location"),
            (|f| f.current_directory = true, "current_directory"),
            (|f| f.locked = true, "locked"),
            (|f| f.prunable = true, "prunable"),
            (|f| f.budget_spent = true, "budget_spent"),
            (|f| f.fixed_slot = true, "fixed_slot"),
            (|f| f.nested = true, "nested_worktree"),
            (|f| f.live_claim = true, "live_claim"),
            (|f| f.claim_unknown = true, "claim_check_unavailable"),
            (|f| f.merged = Some(false), "not_merged"),
            (|f| f.merged = None, "merged_unknown"),
            (|f| f.tracked_dirty = Some(true), "tracked_changes"),
            (|f| f.tracked_dirty = None, "status_unknown"),
            (|f| f.in_use = Some(true), "process_in_use"),
            (|f| f.in_use = None, "process_check_unavailable"),
            (|f| f.open_files = Some(true), "file_open_in_use"),
            (|f| f.open_files = None, "open_file_check_unavailable"),
            (|f| f.change_age_secs = Some(0), "recent_change"),
            (|f| f.change_age_secs = None, "change_age_unknown"),
            (|f| f.untracked = Some(1), "untracked_files"),
            (
                |f| f.ignored_outside_build = Some(1),
                "ignored_files_outside_build_output",
            ),
            (|f| f.install_dir = true, "install_folder"),
            // The young empty-worktree window keeps a just-made worktree whatever its census.
            (
                |f| {
                    f.has_build_output = false;
                    f.change_age_secs = Some(EMPTY_KEEP_SECS - 1);
                },
                "empty_worktree",
            ),
        ];
        for (edit, why) in cases {
            let mut f = removable();
            edit(&mut f);
            assert_eq!(decide(&f, 7_200), ("skip", vec![why]), "{why}");
        }
    }

    /// SPEC-20261201-worktree-remove-confirm D-4: `no_own_commit`, `own_commit_unknown` and
    /// `no_build_output` are trim proofs, never removal blocks — a removable entry needs no
    /// commit of its own and no build folder — while the same facts still block a trim-mode
    /// place entry as before.
    #[test]
    fn the_trim_only_reasons_never_block_a_removal() {
        let mut f = removable();
        f.own_commit = Some(false);
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        f.own_commit = None;
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        // No build folder and past the empty window: nothing keeps it.
        f.has_build_output = false;
        f.change_age_secs = Some(EMPTY_KEEP_SECS);
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        // The same facts of a trim-mode place entry stay trim reasons.
        let mut f = removable();
        f.build_only = true;
        f.own_commit = Some(false);
        assert_eq!(decide(&f, 7_200), ("skip", vec!["no_own_commit"]));
        f.own_commit = None;
        assert_eq!(decide(&f, 7_200), ("skip", vec!["own_commit_unknown"]));
        f.own_commit = Some(true);
        f.has_build_output = false;
        assert_eq!(decide(&f, 7_200), ("skip", vec!["no_build_output"]));
    }

    /// #2879 D2: only a lane's own folder names are temporary; anything else in `target/` is
    /// a note kept with the worktree.
    #[test]
    fn lane_temp_dirs_are_named_for_a_lane() {
        for ok in ["agent-9", "agent29", "lane-3", "lane12"] {
            assert!(lane_temp_dir(ok), "{ok}");
        }
        for no in [
            "agent", "agent-", "agents-9", "notes", "agent-9x", "lane-a", "pr-12",
        ] {
            assert!(!lane_temp_dir(no), "{no}");
        }
    }

    #[test]
    fn only_a_worktree_apply_lock_reason_names_a_claim() {
        assert_eq!(
            parse_moai_lock("moai claim 3005#6886837864 e1"),
            Some(("3005#6886837864".to_string(), 1))
        );
        assert_eq!(
            parse_moai_lock("moai claim k e12"),
            Some(("k".to_string(), 12))
        );
        for no in [
            "",
            "moai claim",
            "moai claim k",
            "moai claim k e",
            "moai claim k e1x",
            "moai claim k e-1",
            "moai claim  e1",
            "moai claim a b e1",
            "Moai claim k e1",
            "my own lock",
            "wip moai claim k e1",
        ] {
            assert_eq!(parse_moai_lock(no), None, "{no:?}");
        }
    }

    #[cfg(unix)]
    fn tree(files: &[&str]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for f in files {
            let p = d.path().join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "x").unwrap();
        }
        d
    }

    /// Audit B4 on #3058: a lockfile counts as tracked only when git says so; where `git
    /// ls-files` fails the answer is "not tracked", never "tracked" (a fact shown in the preview).
    #[cfg(unix)]
    #[test]
    fn a_failed_git_listing_never_counts_the_lockfile_as_tracked() {
        let d = tree(&["node_modules/a/package.json", "package-lock.json"]);
        assert_eq!(install_proof(d.path()), (true, false));
    }

    /// Audit B4 on #3058: a folder the ignored-file walk cannot read makes the walk fail (the
    /// census is then unknown and the worktree is kept); it is never skipped.
    #[cfg(unix)]
    #[test]
    fn an_unreadable_folder_fails_the_ignored_file_walk() {
        use std::os::unix::fs::PermissionsExt;
        let d = tree(&["top/ok/a.txt", "top/locked/b.txt"]);
        let locked = d.path().join("top/locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        // a process that can still read it (root) proves nothing here
        let readable = fs::read_dir(&locked).is_ok();
        let (mut seen, mut marks) = (0usize, Vec::new());
        let walked = walk_files(d.path().join("top"), &mut seen, &mut marks);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        if !readable {
            assert!(walked.is_none());
        }
    }

    #[test]
    fn a_codex_worktree_is_told_by_its_home_folder() {
        assert!(is_codex_worktree(Path::new(
            "/h/.codex/worktrees/ab12/repo"
        )));
        assert!(!is_codex_worktree(Path::new(
            "/h/worktrees/.codex/ab12/repo"
        )));
        assert!(!is_codex_worktree(Path::new("/h/.codex-x/worktrees/ab12")));
        // a case-insensitive file system names the same folders `.Codex/Worktrees` (audit on #3058)
        assert!(is_codex_worktree(Path::new(
            "/h/.Codex/worktrees/ab12/repo"
        )));
        assert!(is_codex_worktree(Path::new(
            "/h/.codex/Worktrees/ab12/repo"
        )));
    }

    #[cfg(unix)]
    fn gc_git(dir: &Path, args: &[&str]) {
        let mut cmd = Command::new(crate::program::resolve("git"));
        scrub_git_env(&mut cmd);
        let ok = cmd
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=f@example.invalid",
            ])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    /// Audit F1/F2 on #3058: the re-check right before a removal. A worktree with nothing in it
    /// is free to go; an ignored file nobody can vouch for, or any install folder (even an
    /// empty one, or one with the primary checkout's own bytes), refuses; the refusal ends when
    /// the cause is gone; a re-check of something that is not removed never asks for either.
    #[cfg(unix)]
    #[test]
    fn the_recheck_before_a_removal_refuses_files_and_an_install_folder() {
        // This test judges files and install folders, not processes. Each re-check below reads
        // the working folders and the open files of the whole machine through `lsof` unless this
        // thread holds an empty table: thirteen re-checks, two scans each.
        let _table = use_empty_table();
        assert_eq!(
            read_cwds(),
            Some(Vec::new()),
            "the re-checks read the empty table of this thread"
        );
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(
            primary.join(".gitignore"),
            "target/\nnode_modules/\nnotes.md\n",
        )
        .unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        fs::create_dir_all(primary.join("node_modules/pkg")).unwrap();
        fs::write(primary.join("node_modules/pkg/index.js"), "one\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "a.txt"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        let probe = |removing| busy_now(&wt, removing, Some(&primary));

        assert_eq!(probe(true), None, "a worktree with nothing in it");

        fs::write(wt.join("notes.md"), "mine\n").unwrap();
        assert_eq!(probe(true), Some("files_outside_build_output"));
        assert_eq!(probe(false), None, "only a removal asks for the file check");
        fs::remove_file(wt.join("notes.md")).unwrap();
        assert_eq!(probe(true), None, "the refusal ends with its cause");

        // A plain untracked file (not ignored) is the other half of the file check (#3058 audit).
        fs::write(wt.join("scratch.txt"), "mine\n").unwrap();
        assert_eq!(probe(true), Some("files_outside_build_output"));
        assert_eq!(probe(false), None, "only a removal asks for the file check");
        // `apply` asks through `recheck_entry`: a `remove` entry refuses, a `trim` entry does not.
        // A `None` classifier context keeps the refusal whatever the files are (fail closed).
        assert_eq!(
            recheck_entry(&wt, "remove", &primary, None, None, &[], false, &[]),
            Some("files_outside_build_output")
        );
        assert_eq!(
            recheck_entry(&wt, "trim", &primary, None, None, &[], false, &[]),
            None
        );
        fs::remove_file(wt.join("scratch.txt")).unwrap();
        assert_eq!(
            recheck_entry(&wt, "remove", &primary, None, None, &[], false, &[]),
            None
        );

        fs::create_dir_all(wt.join("node_modules")).unwrap();
        assert_eq!(
            probe(true),
            Some("install_folder"),
            "an empty install folder"
        );
        assert_eq!(probe(false), None);
        fs::create_dir_all(wt.join("node_modules/pkg")).unwrap();
        fs::write(wt.join("node_modules/pkg/index.js"), "one\n").unwrap();
        assert_eq!(
            probe(true),
            Some("install_folder"),
            "the same bytes as the primary checkout's"
        );
        fs::remove_dir_all(wt.join("node_modules")).unwrap();
        assert_eq!(probe(true), None);
    }

    /// SPEC-20261211-worktree-remove-disposable-ignored REQ-5: the re-check right before a
    /// removal applies the disposable table only to a worktree that is an ancestor of the tip and
    /// whose plan named no evidence moves; a file no rule names, a rule match that is a link and
    /// a `target/` folder with a stranger inside each keep the refusal.
    #[cfg(unix)]
    #[test]
    fn the_recheck_applies_the_disposable_table_to_a_merged_worktree_only() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(
            primary.join(".gitignore"),
            "target/\nCLAUDE.local.md\nstray.dat\n",
        )
        .unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "a.txt"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        let tip = Some("main");
        let recheck = |tip, planned: &[String]| {
            recheck_entry(&wt, "remove", &primary, tip, None, planned, true, &[])
        };

        fs::write(wt.join("CLAUDE.local.md"), "mine\n").unwrap();
        assert_eq!(
            recheck(tip, &[]),
            None,
            "a listed file of a merged worktree"
        );
        assert_eq!(
            recheck(None, &[]),
            Some("files_outside_build_output"),
            "no tip, no table (fail closed)"
        );
        assert_eq!(
            recheck(tip, &["target/check-affected-0123456789ab".to_string()]),
            Some("files_outside_build_output"),
            "a planned record that is not there refuses the entry"
        );
        fs::create_dir_all(wt.join("target/check-affected-x")).unwrap();
        fs::write(wt.join("target/check-affected-x/summary.txt"), "r\n").unwrap();
        assert_eq!(recheck(tip, &[]), None, "a whole disposable folder");
        std::os::unix::fs::symlink("../../a.txt", wt.join("target/check-affected-x/l")).unwrap();
        assert_eq!(
            recheck(tip, &[]),
            Some("files_outside_build_output"),
            "a link inside the folder keeps it"
        );
        fs::remove_file(wt.join("target/check-affected-x/l")).unwrap();
        fs::write(wt.join("stray.dat"), "mine\n").unwrap();
        assert_eq!(
            recheck(tip, &[]),
            Some("files_outside_build_output"),
            "a file no rule names"
        );
        fs::remove_file(wt.join("stray.dat")).unwrap();
        assert_eq!(recheck(tip, &[]), None, "the refusal ends with its cause");

        // The branch gains a commit `main` does not hold: not merged, so no table.
        fs::write(wt.join("b.txt"), "b\n").unwrap();
        gc_git(&wt, &["add", "b.txt"]);
        gc_git(&wt, &["commit", "-q", "-m", "b"]);
        assert_eq!(
            recheck(tip, &[]),
            Some("files_outside_build_output"),
            "a worktree that is not an ancestor of the tip"
        );
    }

    /// SPEC-20261231-landing-cleanup-same-rules REQ-1, REQ-2: the re-check right before a removal
    /// takes the disposable table for a proven worktree of a landing (a `claude` entry under a
    /// [`Pace::place_removal`] pace) exactly as for the removal preview, and refuses for the
    /// default `Pace` (a verdict cleanup, which hands no pairs). A listed file that appeared
    /// after the plan refuses the entry either way.
    #[cfg(unix)]
    #[test]
    fn a_proven_place_recheck_applies_the_table_and_the_default_pace_refuses() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(primary.join(".gitignore"), "CLAUDE.local.md\n").unwrap();
        gc_git(&primary, &["add", ".gitignore"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        fs::write(wt.join("CLAUDE.local.md"), "mine\n").unwrap();
        let worktrees = vec![primary.clone(), wt.clone()];
        let path = wt.to_string_lossy().to_string();
        let entry =
            json!({"path": path, "action": "remove", "trim_paths": [], "location": "claude"});
        let act = |pace: &Pace| {
            act_on(
                &entry,
                "remove",
                &path,
                &primary,
                &primary,
                &worktrees,
                None,
                Some("main"),
                None,
                pace,
            )
        };

        assert_eq!(
            act(&Pace::default()),
            Err("refused: files_outside_build_output".to_string()),
            "the default pace hands no pairs, so no table"
        );
        assert!(
            wt.join("CLAUDE.local.md").is_file(),
            "a refused entry leaves the file"
        );
        let landing = Pace {
            place_removal: Some(vec![(wt.clone(), "b".to_string())]),
            ..Pace::default()
        };
        assert_eq!(
            act(&landing),
            Ok("removed"),
            "a proven worktree takes the table"
        );
        assert!(!wt.exists(), "the removal happened");
    }

    /// SPEC-20261222-worktree-remove-apply-recheck: a merged worktree that holds the lane notes
    /// folders `notes` and a listed disposable file, the mix a removal entry names as
    /// `evidence_moves` beside `disposable_rules`.
    #[cfg(unix)]
    fn mixed_fixture(base: &Path, notes: &[&str]) -> (PathBuf, PathBuf) {
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(
            primary.join(".gitignore"),
            "target/\nCLAUDE.local.md\nstray.dat\n",
        )
        .unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "a.txt"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        fs::write(wt.join("CLAUDE.local.md"), "mine\n").unwrap();
        for folder in notes {
            fs::create_dir_all(wt.join(folder)).unwrap();
            fs::write(wt.join(folder).join("note.md"), "note\n").unwrap();
        }
        (primary, wt)
    }

    /// The removal preview's apply of a `remove` entry whose plan named the folders `planned` as
    /// evidence moves into `reports`.
    #[cfg(unix)]
    fn apply_mixed(
        primary: &Path,
        wt: &Path,
        reports: &Path,
        planned: &[String],
    ) -> std::result::Result<&'static str, String> {
        let path = wt.to_string_lossy().to_string();
        let moves: Vec<Value> = planned
            .iter()
            .map(|p| {
                json!({
                    "source": p,
                    "destination": reports.join("worktree-evidence/wt").join(p),
                })
            })
            .collect();
        let entry = json!({
            "path": path,
            "action": "remove",
            "trim_paths": [],
            "evidence_moves": moves,
        });
        let preview = Pace {
            remove_place: true,
            ..Pace::default()
        };
        act_on(
            &entry,
            "remove",
            &path,
            primary,
            primary,
            &[primary.to_path_buf(), wt.to_path_buf()],
            None,
            Some("main"),
            Some(reports),
            &preview,
        )
    }

    #[cfg(unix)]
    fn still_registered(primary: &Path, wt: &Path) -> bool {
        git_out(primary, &["worktree", "list", "--porcelain"])
            .unwrap()
            .lines()
            .any(|l| l == format!("worktree {}", wt.display()))
    }

    /// SPEC-20261222-worktree-remove-apply-recheck AC-2, the direction the re-check lets through
    /// (REQ-1): the records are the planned ones and nothing else changed, so the entry that also
    /// holds a disposable file is removed. Without this the refusals of the next test would hold
    /// for a re-check that refuses every mixed entry.
    #[cfg(unix)]
    #[test]
    fn the_recheck_of_a_mixed_entry_passes_the_planned_record_set() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (primary, wt) = mixed_fixture(&base, &["target/audit"]);
        let reports = base.join("reports");
        let planned = vec!["target/audit".to_string()];

        assert_eq!(
            recheck_entry(
                &wt,
                "remove",
                &primary,
                Some("main"),
                Some(&reports),
                &planned,
                true,
                &[],
            ),
            None,
            "the planned records beside a listed disposable file"
        );
        assert_eq!(
            apply_mixed(&primary, &wt, &reports, &planned),
            Ok("removed")
        );
        assert_eq!(
            fs::read_to_string(reports.join("worktree-evidence/wt/target/audit/note.md")).unwrap(),
            "note\n"
        );
        assert!(!wt.exists() && !still_registered(&primary, &wt));
    }

    /// SPEC-20261222-worktree-remove-apply-recheck AC-2 (REQ-2): records or files that changed
    /// after the plan refuse the entry before any move or removal.
    #[cfg(unix)]
    #[test]
    fn the_recheck_of_a_mixed_entry_refuses_a_changed_record_set() {
        let _table = use_empty_table();
        // (what changed, the folders the plan named, the folder removed, the file added)
        type Case<'a> = (&'a str, &'a [&'a str], Option<&'a str>, Option<&'a str>);
        let one: &[&str] = &["target/audit"];
        let two: &[&str] = &["target/audit", "target/logs"];
        let cases: [Case; 5] = [
            (
                "gained a notes folder",
                one,
                None,
                Some("target/more/note.md"),
            ),
            (
                "lost one of two planned folders",
                two,
                Some("target/logs"),
                None,
            ),
            (
                "lost its only planned folder",
                one,
                Some("target/audit"),
                None,
            ),
            (
                "one planned folder gone and another there",
                two,
                Some("target/logs"),
                Some("target/more/note.md"),
            ),
            ("gained a human file", one, None, Some("stray.dat")),
        ];
        for (what, folders, lost, gained) in cases {
            let d = tempfile::tempdir().unwrap();
            let base = fs::canonicalize(d.path()).unwrap();
            let (primary, wt) = mixed_fixture(&base, folders);
            let reports = base.join("reports");
            let planned: Vec<String> = folders.iter().map(|f| f.to_string()).collect();
            if let Some(folder) = lost {
                fs::remove_dir_all(wt.join(folder)).unwrap();
            }
            if let Some(file) = gained {
                fs::create_dir_all(wt.join(file).parent().unwrap()).unwrap();
                fs::write(wt.join(file), "late\n").unwrap();
            }

            assert_eq!(
                recheck_entry(
                    &wt,
                    "remove",
                    &primary,
                    Some("main"),
                    Some(&reports),
                    &planned,
                    true,
                    &[],
                ),
                Some("files_outside_build_output"),
                "{what}"
            );
            assert_eq!(
                apply_mixed(&primary, &wt, &reports, &planned),
                Err("refused: files_outside_build_output".to_string()),
                "{what}"
            );
            assert!(!reports.exists(), "{what}: a file was moved");
            for folder in folders.iter().filter(|f| Some(**f) != lost) {
                assert!(wt.join(folder).join("note.md").is_file(), "{what}");
            }
            assert!(wt.join("CLAUDE.local.md").is_file(), "{what}");
            if let Some(file) = gained {
                assert!(wt.join(file).is_file(), "{what}");
            }
            assert!(still_registered(&primary, &wt), "{what}");
        }
    }

    /// The empty table of [`use_empty_table`] is the holding thread's own: another thread of the
    /// same process (another unit test under `cargo test`) reads its own table, and the holder
    /// gives the table back when it is dropped.
    #[test]
    fn an_empty_table_belongs_to_the_thread_that_holds_it() {
        assert!(!thread_table_held(), "no table is held at the start");
        let table = use_empty_table();
        assert!(thread_table_held());
        assert!(
            !std::thread::spawn(thread_table_held).join().unwrap(),
            "another thread reads the table it holds itself"
        );
        drop(table);
        assert!(!thread_table_held(), "the table goes back when dropped");
    }

    /// Audit B2 on #3083 (condition 1 of the #3058 audit): the entry `apply` acts on carries its own
    /// action to the re-check. A plan entry says `remove` for a worktree that got an untracked file
    /// after the plan, and the entry is refused; a `trim` entry of the same worktree is not, because
    /// the file is not what a trim touches. (Through the command line the digest already differs
    /// for such a file, so this is the call `apply` makes after it matched.)
    #[cfg(unix)]
    #[test]
    fn apply_asks_the_recheck_with_the_action_of_the_entry() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(primary.join(".gitignore"), "target/\n").unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "a.txt"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        fs::create_dir_all(wt.join("target")).unwrap();
        fs::write(wt.join("scratch.txt"), "mine\n").unwrap();
        let worktrees = vec![primary.clone(), wt.clone()];
        let path = wt.to_string_lossy().to_string();
        let entry = |action: &str| json!({"path": path, "action": action, "trim_paths": []});

        assert_eq!(
            act_on(
                &entry("remove"),
                "remove",
                &path,
                &primary,
                &primary,
                &worktrees,
                None,
                None,
                None,
                &Pace::default(),
            ),
            Err("refused: files_outside_build_output".to_string())
        );
        assert!(
            wt.join("scratch.txt").exists(),
            "a refused entry leaves the worktree whole"
        );
        assert_eq!(
            act_on(
                &entry("trim"),
                "trim",
                &path,
                &primary,
                &primary,
                &worktrees,
                None,
                None,
                None,
                &Pace::default(),
            ),
            Ok("trimmed")
        );
        assert!(
            wt.join("scratch.txt").exists(),
            "a trim does not touch the file"
        );
        assert_eq!(
            act_on(
                &entry("trim"),
                "trim",
                &primary.to_string_lossy(),
                &primary,
                &primary,
                &worktrees,
                None,
                None,
                None,
                &Pace::default(),
            ),
            Err("not a linked worktree of this repository".to_string())
        );
    }

    /// SPEC-20261123-worktree-slots REQ-8: right before it acts, `apply` reads the nesting and
    /// the claims again. A worktree added inside the entry since the plan, or a project profile
    /// that can no longer be read (so the claims are unknown), refuses the entry and leaves it
    /// whole; with both gone the same entry is trimmed.
    #[cfg(unix)]
    #[test]
    fn apply_reads_nesting_and_claims_again_right_before_it_acts() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(primary.join(".gitignore"), "target/\n/inner/\n").unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "a.txt"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        let inner = wt.join("inner");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "c", inner.to_str().unwrap()],
        );
        fs::create_dir_all(wt.join("target")).unwrap();
        let path = wt.to_string_lossy().to_string();
        let entry = |action: &str| json!({"path": path, "action": action, "trim_paths": []});
        let act = |action: &str, worktrees: &[PathBuf]| {
            act_on(
                &entry(action),
                action,
                &path,
                &primary,
                &primary,
                worktrees,
                None,
                None,
                None,
                &Pace::default(),
            )
        };

        let with_inner = vec![primary.clone(), wt.clone(), inner.clone()];
        for action in ["trim", "remove"] {
            assert_eq!(
                act(action, &with_inner),
                Err("refused: nested_worktree".to_string())
            );
        }
        assert!(wt.is_dir() && inner.is_dir());

        // The list `apply` was handed refuses by itself: this path is in it and not in git's.
        let listed_only = vec![primary.clone(), wt.clone(), wt.join("ghost")];
        for action in ["trim", "remove"] {
            assert_eq!(
                act(action, &listed_only),
                Err("refused: nested_worktree".to_string())
            );
        }
        // A landing asks git again: a list that is behind does not hide the worktree inside.
        // `trim` first: it runs no file check, so that second read is all that keeps it there.
        for action in ["trim", "remove"] {
            assert_eq!(
                act_as_landing(&entry(action), action, &primary, &wt),
                Err("refused: nested_worktree".to_string()),
                "{action}"
            );
        }
        assert!(wt.is_dir() && inner.is_dir());

        let state = primary.join(crate::PROJECT_STATE_DIR);
        fs::create_dir_all(&state).unwrap();
        fs::write(state.join("project.yaml"), "not a profile").unwrap();
        let without_inner = vec![primary.clone(), wt.clone()];
        assert_eq!(
            act("trim", &without_inner),
            Err("refused: claim_check_unavailable".to_string())
        );
        fs::remove_file(state.join("project.yaml")).unwrap();
        assert_eq!(act("trim", &without_inner), Ok("trimmed"));
    }

    /// The claims `apply` reads again right before it acts come from the ledger of the `home` it was
    /// given, not from `$HOME` (`card land --home DIR`): a held card of that ledger refuses the
    /// entry, and the same worktree is not refused when the home given holds no ledger.
    #[cfg(unix)]
    #[test]
    fn the_recheck_reads_the_claims_of_the_given_home() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        gc_git(&primary, &["add", "a.txt"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        let state = primary.join(crate::PROJECT_STATE_DIR);
        fs::create_dir_all(&state).unwrap();
        fs::write(
            state.join("project.yaml"),
            "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
        )
        .unwrap();
        let ledger_home = base.join("ledger-home");
        let empty_home = base.join("empty-home");
        fs::create_dir_all(&ledger_home).unwrap();
        fs::create_dir_all(&empty_home).unwrap();
        crate::ledger::register(&ledger_home, "demo").unwrap();
        let scope = vec!["apps/one/".to_string()];
        crate::card::command::add(
            &primary,
            &ledger_home,
            &crate::card::command::AddRequest {
                title: "t",
                body: "",
                kind: None,
                priority: None,
                scope: &scope,
                criteria: &["fixture".to_string()],
                by: None,
            },
        )
        .unwrap();
        crate::card::dispatch::ready(&primary, &ledger_home, "C-1", None).unwrap();
        let wt_text = wt.to_string_lossy().to_string();
        crate::card::dispatch::take(
            &primary,
            &ledger_home,
            "C-1",
            &crate::card::dispatch::TakeRequest {
                holder: "holder-b",
                lease_secs: Some(3600),
                scope: &[],
                worktree: Some(&wt_text),
                branch: None,
                require_approved_spec: false,
                running_dir: None,
            },
        )
        .unwrap();

        let worktrees = vec![primary.clone(), wt.clone()];
        assert_eq!(
            recheck_claims_and_nesting(&wt, &primary, &worktrees, Some(&ledger_home)),
            Some("live_claim")
        );
        assert_eq!(
            recheck_claims_and_nesting(&wt, &primary, &worktrees, Some(&empty_home)),
            None
        );
        let entry = json!({"path": wt_text, "action": "remove", "trim_paths": []});
        assert_eq!(
            act_on(
                &entry,
                "remove",
                &wt_text,
                &primary,
                &primary,
                &worktrees,
                Some(&ledger_home),
                None,
                None,
                &Pace::default(),
            ),
            Err("refused: live_claim".to_string())
        );
        assert!(wt.is_dir(), "a refused entry leaves the worktree whole");
    }

    /// A primary checkout with a registered ledger and one worktree in its `.claude/worktrees/`
    /// holding a build folder, and the HOME that holds the ledger.
    #[cfg(unix)]
    fn place_fixture(base: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(primary.join(".gitignore"), "target/\n.claude/\n").unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "a.txt"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let state = primary.join(crate::PROJECT_STATE_DIR);
        fs::create_dir_all(&state).unwrap();
        fs::write(
            state.join("project.yaml"),
            "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
        )
        .unwrap();
        let home = base.join("home");
        fs::create_dir_all(&home).unwrap();
        crate::ledger::register(&home, "demo").unwrap();
        let wt = primary.join(".claude/worktrees/x");
        gc_git(
            &primary,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane/x",
                wt.to_str().unwrap(),
            ],
        );
        fs::create_dir_all(wt.join("target/debug")).unwrap();
        fs::write(wt.join("target/debug/.cargo-lock"), "").unwrap();
        (primary, wt, home)
    }

    /// The entry `apply` acts on for `wt` in the place, listing `trim_paths`.
    #[cfg(unix)]
    fn act_on_place(
        primary: &Path,
        wt: &Path,
        home: &Path,
        trim_paths: &[&str],
    ) -> std::result::Result<&'static str, String> {
        let path = wt.to_string_lossy().to_string();
        let entry = json!({
            "path": path,
            "location": "claude",
            "action": "trim",
            "trim_paths": trim_paths,
        });
        let worktrees = vec![primary.to_path_buf(), wt.to_path_buf()];
        act_on(
            &entry,
            "trim",
            &path,
            primary,
            primary,
            &worktrees,
            Some(home),
            None,
            None,
            &Pace::default(),
        )
    }

    /// SPEC-20261129-worktree-build-trim REQ-12: right before it acts on a worktree of the place,
    /// `apply` reads the claims by the checked-out branch too. A card reserved with only that
    /// branch refuses the entry; the same entry of a ledger with no such card is trimmed.
    #[cfg(unix)]
    #[test]
    fn a_place_entry_reads_the_branch_claim_again_right_before_it_acts() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let (primary, wt, home) = place_fixture(&fs::canonicalize(d.path()).unwrap());
        let scope = vec!["apps/one/".to_string()];
        crate::card::command::add(
            &primary,
            &home,
            &crate::card::command::AddRequest {
                title: "t",
                body: "",
                kind: None,
                priority: None,
                scope: &scope,
                criteria: &["fixture".to_string()],
                by: None,
            },
        )
        .unwrap();
        crate::card::dispatch::ready(&primary, &home, "C-1", None).unwrap();
        crate::card::dispatch::take(
            &primary,
            &home,
            "C-1",
            &crate::card::dispatch::TakeRequest {
                holder: "holder-b",
                lease_secs: Some(3600),
                scope: &[],
                worktree: None,
                branch: Some("lane/x"),
                require_approved_spec: false,
                running_dir: None,
            },
        )
        .unwrap();
        assert_eq!(
            act_on_place(&primary, &wt, &home, &["target/debug"]),
            Err("refused: live_claim".to_string())
        );
        assert!(wt.join("target/debug/.cargo-lock").is_file());
        let empty = primary.join("empty-home");
        fs::create_dir_all(&empty).unwrap();
        assert_eq!(
            act_on_place(&primary, &wt, &empty, &["target/debug"]),
            Ok("trimmed")
        );
        assert!(!wt.join("target/debug").exists());
    }

    /// SPEC-20261129-worktree-build-trim REQ-2: the delete of a place entry takes a cargo build
    /// folder one or two folders under `target/` and nothing reached through a link, whatever
    /// the entry lists.
    #[cfg(unix)]
    #[test]
    fn a_place_entry_deletes_a_deep_build_folder_and_nothing_through_a_link() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (primary, wt, home) = place_fixture(&base);
        let outside = base.join("outside");
        fs::create_dir_all(outside.join("debug")).unwrap();
        fs::write(outside.join("debug/.cargo-lock"), "").unwrap();
        std::os::unix::fs::symlink(&outside, wt.join("target/away")).unwrap();
        fs::create_dir_all(wt.join("target/tagged")).unwrap();
        fs::write(wt.join("target/tagged/CACHEDIR.TAG"), "Signature\n").unwrap();
        fs::create_dir_all(wt.join("target/sep/debug")).unwrap();
        fs::write(wt.join("target/sep/debug/.cargo-lock"), "").unwrap();
        for listed in ["target/away/debug", "target/tagged"] {
            let err = act_on_place(&primary, &wt, &home, &[listed]).unwrap_err();
            assert!(err.contains("no longer a cargo build folder"), "{err}");
        }
        assert!(outside.join("debug/.cargo-lock").is_file());
        assert!(wt.join("target/tagged/CACHEDIR.TAG").is_file());
        assert_eq!(
            act_on_place(&primary, &wt, &home, &["target/sep/debug"]),
            Ok("trimmed")
        );
        assert!(!wt.join("target/sep/debug").exists());
        assert!(wt.join("target/sep").is_dir());
    }

    /// Audit F1 on #3058: `decide` keeps a worktree with an install folder out of `remove` even
    /// when every other fact says it is free to go; it does not change a decision that was not
    /// `remove`.
    #[test]
    fn an_install_folder_stops_a_removal_and_nothing_else() {
        let mut f = eligible();
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        f.install_dir = true;
        assert_eq!(decide(&f, 7_200), ("skip", vec!["install_folder"]));
        // the other keepers still say their own reason alone
        f.locked = true;
        assert_eq!(decide(&f, 7_200), ("skip", vec!["locked"]));
        f.locked = false;
        // a worktree that was a trim stays a trim
        f.untracked = Some(2);
        assert_eq!(decide(&f, 7_200), ("trim", vec!["untracked_files"]));
    }

    /// SPEC-20261214-worktree-node-cleanup REQ-6, REQ-7: an accepted install lets the removal
    /// through; an evidence-only worktree of the place with an install the walk did not accept
    /// keeps it, and one outside the judged set keeps today's answer (REQ-12).
    #[test]
    fn other_files_only_an_accepted_install_passes_the_install_arms() {
        let mut f = eligible();
        f.has_build_output = false;
        f.install_dir = true;
        f.judged_install = true;
        f.install = Some(Install::default());
        f.change_age_secs = Some(7_200);
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        f.evidence_only = true;
        f.ignored_outside_build = Some(1);
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
        f.install = None;
        assert_eq!(decide(&f, 7_200), ("skip", vec!["install_folder"]));
        f.judged_install = false;
        assert_eq!(decide(&f, 7_200), ("remove", vec![]));
    }

    /// A primary with a tracked lockfile and a linked worktree `wt` holding a small install.
    #[cfg(unix)]
    fn install_fixture(base: &Path) -> (PathBuf, PathBuf) {
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(primary.join(".gitignore"), "node_modules\nnotes.md\n").unwrap();
        fs::write(primary.join("package-lock.json"), "{}\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "package-lock.json"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        fs::create_dir_all(wt.join("node_modules/pkg")).unwrap();
        fs::write(wt.join("node_modules/pkg/package.json"), "{}\n").unwrap();
        (primary, wt)
    }

    #[cfg(unix)]
    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    /// REQ-2: an entry on another device and a spent time budget each leave the install.
    #[cfg(unix)]
    #[test]
    fn git_mark_another_device_or_a_spent_budget_is_not_an_install() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (_, wt) = install_fixture(&base);
        let top = wt.join("node_modules");
        let device = device_of(&fs::symlink_metadata(&wt).unwrap());
        let found = match walk_install(&top, device, soon(), true) {
            InstallWalk::Accepted(found) => found,
            other => panic!("a plain install is accepted: {other:?}"),
        };
        assert_eq!(found.entries, 2);
        assert!(matches!(
            walk_install(&top, device.wrapping_add(1), soon(), true),
            InstallWalk::Refused
        ));
        assert!(matches!(
            walk_install(&top, device, Instant::now(), true),
            InstallWalk::Spent
        ));
    }

    /// REQ-2: a mount point at or below the folder, read from a `mountinfo` text (a bind mount
    /// keeps its device).
    #[cfg(unix)]
    #[test]
    fn git_mark_a_mount_point_below_the_folder_is_seen() {
        let folder = Path::new("/w/my wt/node_modules");
        let line = |point: &str| format!("36 35 98:0 / {point} rw,noatime - ext4 /dev/sda1 rw\n");
        assert!(mount_under(&line("/w/my\\040wt/node_modules"), folder));
        assert!(mount_under(&line("/w/my\\040wt/node_modules/dep"), folder));
        assert!(!mount_under(&line("/w/my\\040wt"), folder));
        assert!(!mount_under(&line("/w/my\\040wt/node_modules-x"), folder));
        assert!(mount_under("unreadable\n", folder));
    }

    /// REQ-1: a linked `node_modules` and a tracked path below it are each no install, asked of
    /// the eligibility function itself.
    #[cfg(unix)]
    #[test]
    fn linked_or_tracked_node_modules_is_not_an_install() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (_, wt) = install_fixture(&base);
        assert!(rebuildable_install(&wt, soon()).is_some());
        gc_git(&wt, &["add", "-f", "node_modules/pkg/package.json"]);
        assert_eq!(rebuildable_install(&wt, soon()), None, "a tracked path");
        gc_git(
            &wt,
            &["rm", "-q", "--cached", "node_modules/pkg/package.json"],
        );
        assert!(rebuildable_install(&wt, soon()).is_some());
        let outside = base.join("outside");
        fs::rename(wt.join("node_modules"), &outside).unwrap();
        std::os::unix::fs::symlink(&outside, wt.join("node_modules")).unwrap();
        assert_eq!(rebuildable_install(&wt, soon()), None, "a link");
    }

    /// SPEC-20261231-landing-cleanup-same-rules REQ-7 (m12): a workspace `node_modules` that is
    /// a link, and one that holds a tracked path, is no accepted folder of the removal
    /// judgement either; a real one with the root lock beside it (in a folder above it) is.
    #[cfg(unix)]
    #[test]
    fn a_linked_or_tracked_workspace_install_is_no_accepted_folder() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(
            primary.join(".gitignore"),
            "node_modules\nnotes.md\npackage-lock.json\n",
        )
        .unwrap();
        fs::write(primary.join("package.json"), "{}\n").unwrap();
        fs::write(primary.join("package-lock.json"), "{}\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "package.json"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        fs::write(wt.join("package-lock.json"), "{}\n").unwrap();
        gc_git(&wt, &["add", "-f", "package-lock.json"]);
        gc_git(&wt, &["commit", "-q", "-m", "lock"]);
        fs::create_dir_all(wt.join("apps/web/node_modules/pkg")).unwrap();
        fs::write(wt.join("apps/web/node_modules/pkg/package.json"), "{}\n").unwrap();
        fs::write(wt.join("apps/web/node_modules/pkg/index.js"), "x\n").unwrap();

        assert!(matches!(
            accepted_install(&wt, "apps/web/node_modules", soon()),
            InstallWalk::Accepted(_)
        ));
        // A tracked path under the folder refuses it.
        gc_git(&wt, &["add", "-f", "apps/web/node_modules/pkg/index.js"]);
        assert!(matches!(
            accepted_install(&wt, "apps/web/node_modules", soon()),
            InstallWalk::Refused
        ));
        gc_git(
            &wt,
            &["rm", "-q", "--cached", "apps/web/node_modules/pkg/index.js"],
        );
        // A linked folder refuses it, and nothing behind the link is touched.
        let outside = base.join("outside");
        fs::rename(wt.join("apps/web/node_modules"), &outside).unwrap();
        std::os::unix::fs::symlink(&outside, wt.join("apps/web/node_modules")).unwrap();
        assert!(matches!(
            accepted_install(&wt, "apps/web/node_modules", soon()),
            InstallWalk::Refused
        ));
        assert!(outside.join("pkg/index.js").is_file());
    }

    /// REQ-7: a re-walk that runs out of time says so, and does not call the folder changed.
    #[cfg(unix)]
    #[test]
    fn a_spent_re_walk_answers_budget_spent() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (_, wt) = install_fixture(&base);
        let found = rebuildable_install(&wt, soon()).unwrap();
        let folders = [("node_modules".to_string(), found)];
        assert_eq!(install_changed(&wt, None, &folders, true, soon()), None);
        for (expected, folders) in [(None, &folders[..]), (Some(found), &[][..])] {
            assert_eq!(
                install_changed(&wt, expected, folders, true, Instant::now()),
                Some("budget_spent")
            );
        }
    }

    /// REQ-2, REQ-7: the removal's re-check right before the delete walks a workspace install
    /// again even when the plan listed no top-level `node_modules`.
    #[cfg(unix)]
    #[test]
    fn a_workspace_install_changed_after_the_plan_is_refused_right_before_the_delete() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(primary.join(".gitignore"), "node_modules\n").unwrap();
        gc_git(&primary, &["add", ".gitignore"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        fs::create_dir_all(wt.join("apps/web/node_modules/pkg")).unwrap();
        fs::write(wt.join("apps/web/package.json"), "{}\n").unwrap();
        fs::write(wt.join("apps/web/package-lock.json"), "{}\n").unwrap();
        gc_git(&wt, &["add", "apps/web"]);
        gc_git(&wt, &["commit", "-q", "-m", "web package"]);
        fs::write(wt.join("apps/web/node_modules/pkg/package.json"), "{}\n").unwrap();

        let worktrees = vec![primary.clone(), wt.clone()];
        let path = wt.to_string_lossy().to_string();
        let act = |found: &Install| {
            let entry = json!({
                "path": path,
                "location": "claude",
                "action": "remove",
                "workspace_installs": [{
                    "path": "apps/web/node_modules",
                    "entries": found.entries,
                    "newest_mtime_ns": found.newest_ns,
                }],
            });
            let pace = Pace {
                remove_place: true,
                ..Pace::default()
            };
            act_on(
                &entry,
                "remove",
                &path,
                &primary,
                &primary,
                &worktrees,
                None,
                Some("b"),
                None,
                &pace,
            )
        };
        let walk = || match accepted_install(&wt, "apps/web/node_modules", soon()) {
            InstallWalk::Accepted(found) => found,
            other => panic!("not accepted: {other:?}"),
        };
        let planned = walk();
        fs::write(wt.join("apps/web/node_modules/pkg/added.js"), "new\n").unwrap();
        assert_eq!(
            act(&planned),
            Err("refused: node_modules_changed".to_string())
        );
        assert!(wt.join("apps/web/node_modules/pkg/added.js").is_file());
        // The unchanged folder goes with the worktree.
        let outcome = act(&walk());
        assert!(outcome.is_ok(), "{outcome:?}");
        assert!(!wt.exists());
    }

    /// REQ-1: without a tracked root lockfile the folder is no install, whether the file is
    /// missing, untracked or only a lockfile of a subfolder.
    #[cfg(unix)]
    #[test]
    fn no_tracked_lockfile_is_not_an_install() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (_, wt) = install_fixture(&base);
        assert!(rebuildable_install(&wt, soon()).is_some());
        gc_git(&wt, &["rm", "-q", "--cached", "package-lock.json"]);
        assert_eq!(rebuildable_install(&wt, soon()), None, "untracked");
        gc_git(&wt, &["add", "-f", "package-lock.json"]);
        fs::create_dir_all(wt.join("sub")).unwrap();
        fs::write(wt.join("sub/yarn.lock"), "\n").unwrap();
        gc_git(&wt, &["rm", "-q", "--cached", "package-lock.json"]);
        gc_git(&wt, &["add", "-f", "sub/yarn.lock"]);
        assert_eq!(
            rebuildable_install(&wt, soon()),
            None,
            "a subfolder lockfile"
        );
    }

    /// REQ-9, REQ-10: the re-check right before the delete. An entry whose planned count or time
    /// no longer matches, or whose worktree gained a file beside the install, is refused and
    /// keeps the install; the matching one deletes it.
    #[cfg(unix)]
    #[test]
    fn change_after_the_plan_is_refused_right_before_the_delete() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (primary, wt) = install_fixture(&base);
        let worktrees = vec![primary.clone(), wt.clone()];
        let path = wt.to_string_lossy().to_string();
        let found = rebuildable_install(&wt, soon()).unwrap();
        let act = |entries: u64, newest_ns: u64| {
            let entry = json!({
                "path": path,
                "location": "claude",
                "trim_paths": ["node_modules"],
                "rebuildable_install": {"entries": entries, "newest_mtime_ns": newest_ns},
            });
            act_on(
                &entry,
                "trim",
                &path,
                &primary,
                &primary,
                &worktrees,
                None,
                Some("main"),
                None,
                &Pace::default(),
            )
        };
        let changed = Err("refused: node_modules_changed".to_string());
        assert_eq!(act(found.entries + 1, found.newest_ns), changed);
        assert_eq!(act(found.entries, found.newest_ns - 1), changed);
        fs::write(wt.join("notes.md"), "mine\n").unwrap();
        assert_eq!(
            act(found.entries, found.newest_ns),
            Err("refused: files_outside_build_output".to_string())
        );
        fs::remove_file(wt.join("notes.md")).unwrap();
        assert!(wt.join("node_modules/pkg/package.json").is_file());
        assert_eq!(act(found.entries, found.newest_ns), Ok("trimmed"));
        assert!(!wt.join("node_modules").exists());
    }

    #[test]
    fn the_issue_comes_from_the_claim_key_first_then_the_branch() {
        assert_eq!(
            issue_of(Some("3005#6886837864"), Some("issue/9-x")),
            Some(3005)
        );
        assert_eq!(issue_of(Some("no-hash"), Some("issue/9-x")), Some(9));
        assert_eq!(issue_of(None, Some("issue/3010-p1-lifecycle")), Some(3010));
        for branch in ["main", "issue/", "issue/x-1", "feature/12-a", "issues/3-a"] {
            assert_eq!(issue_of(None, Some(branch)), None, "{branch}");
        }
        assert_eq!(issue_of(None, None), None);
    }

    /// A primary checkout and a clean, merged worktree on branch `b`, with its head.
    #[cfg(unix)]
    fn doubt_fixture(base: &Path, ignore: &str) -> (PathBuf, PathBuf, String) {
        let primary = base.join("primary");
        fs::create_dir_all(&primary).unwrap();
        gc_git(&primary, &["init", "-q", "-b", "main"]);
        fs::write(primary.join(".gitignore"), ignore).unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        gc_git(&primary, &["add", ".gitignore", "a.txt"]);
        gc_git(&primary, &["commit", "-q", "-m", "init"]);
        let wt = base.join("wt");
        gc_git(
            &primary,
            &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()],
        );
        let head = git_out(&wt, &["rev-parse", "HEAD"]).unwrap();
        (primary, wt, head.trim().to_string())
    }

    /// `apply`'s action on a `remove` entry of `wt`, with the head and branch its plan read.
    #[cfg(unix)]
    fn remove_entry(
        primary: &Path,
        wt: &Path,
        head: &str,
    ) -> std::result::Result<&'static str, String> {
        remove_with(primary, wt, head, Value::Null, None)
    }

    /// [`remove_entry`] for a plan that also names record moves.
    #[cfg(unix)]
    fn remove_with(
        primary: &Path,
        wt: &Path,
        head: &str,
        moves: Value,
        reports: Option<&Path>,
    ) -> std::result::Result<&'static str, String> {
        let path = wt.to_string_lossy().to_string();
        let entry = json!({
            "path": path,
            "location": "claude",
            "action": "remove",
            "head": head,
            "branch": "b",
            "evidence_moves": moves,
        });
        let pace = Pace {
            remove_place: true,
            ..Pace::default()
        };
        let worktrees = vec![primary.to_path_buf(), wt.to_path_buf()];
        act_on(
            &entry,
            "remove",
            &path,
            primary,
            primary,
            &worktrees,
            None,
            Some("main"),
            reports,
            &pace,
        )
    }

    /// REQ-3: a head that moved after the plan, and a branch switched after it, each refuse.
    #[cfg(unix)]
    #[test]
    fn a_head_or_branch_that_moved_after_the_plan_refuses() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (primary, wt, head) = doubt_fixture(&base, "target/\n");
        gc_git(&wt, &["switch", "-q", "-c", "other"]);
        assert_eq!(
            remove_entry(&primary, &wt, &head),
            Err("refused: head_moved".to_string()),
            "a switched branch"
        );
        gc_git(&wt, &["switch", "-q", "b"]);
        gc_git(&wt, &["commit", "-q", "--allow-empty", "-m", "more"]);
        assert_eq!(
            remove_entry(&primary, &wt, &head),
            Err("refused: head_moved".to_string()),
            "a moved head"
        );
        assert!(wt.is_dir());
    }

    /// REQ-2, REQ-3: what appears while the records move keeps the worktree: an ignored file,
    /// then a process working inside.
    #[cfg(unix)]
    #[test]
    fn what_appears_during_the_moves_keeps_the_worktree() {
        let _table = use_empty_table();
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (primary, wt, head) = doubt_fixture(&base, "late.dat\ntarget/\n");
        let reports = base.join("reports");
        let record = |name: &str| {
            fs::create_dir_all(wt.join("target")).unwrap();
            fs::write(wt.join("target").join(name), "notes\n").unwrap();
            let source = format!("target/{name}");
            json!([{"source": source, "destination": reports.join(name)}])
        };

        let moves = record("first.md");
        let late = wt.join("late.dat");
        between_steps(Some(Box::new(move || fs::write(&late, "mine\n").unwrap())));
        let outcome = remove_with(&primary, &wt, &head, moves, Some(&reports));
        between_steps(None);
        assert_eq!(
            outcome,
            Err("refused: files_outside_build_output".to_string())
        );
        assert!(wt.join("late.dat").is_file());
        assert!(reports.join("first.md").is_file());
        fs::remove_file(wt.join("late.dat")).unwrap();

        let moves = record("second.md");
        let inside = wt.clone();
        let child = std::rc::Rc::new(std::cell::RefCell::new(None));
        let started = child.clone();
        between_steps(Some(Box::new(move || {
            set_thread_table(false);
            let sleeper = Command::new("sleep")
                .arg("60")
                .current_dir(&inside)
                .spawn()
                .unwrap();
            *started.borrow_mut() = Some(sleeper);
        })));
        let outcome = remove_with(&primary, &wt, &head, moves, Some(&reports));
        between_steps(None);
        let mut sleeper = child.borrow_mut().take().expect("the moves ran");
        sleeper.kill().unwrap();
        sleeper.wait().unwrap();
        assert_eq!(outcome, Err("refused: process_in_use".to_string()));
        assert!(wt.is_dir());
    }

    /// REQ-3: what appears while the install folders go keeps the worktree, by the same reading
    /// as before the first write: the folder again, a hidden tracked change, a stray in a
    /// build folder.
    #[cfg(unix)]
    #[test]
    fn what_appears_during_an_install_delete_keeps_the_worktree() {
        let _table = use_empty_table();
        for (kind, refusal) in [
            ("folder", "files_outside_build_output"),
            ("hidden", "tracked_changes"),
            ("stray", "files_outside_build_output"),
            ("nested", "nested_worktree"),
        ] {
            let d = tempfile::tempdir().unwrap();
            let base = fs::canonicalize(d.path()).unwrap();
            let (primary, wt, _) = doubt_fixture(&base, "node_modules\ntarget/\n");
            fs::create_dir_all(wt.join("apps/web/node_modules/pkg")).unwrap();
            fs::write(wt.join("apps/web/package.json"), "{}\n").unwrap();
            fs::write(wt.join("apps/web/package-lock.json"), "{}\n").unwrap();
            gc_git(
                &wt,
                &["add", "apps/web/package.json", "apps/web/package-lock.json"],
            );
            gc_git(&wt, &["commit", "-q", "-m", "web package"]);
            gc_git(&primary, &["merge", "-q", "--ff-only", "b"]);
            let head = git_out(&wt, &["rev-parse", "HEAD"]).unwrap();
            let head = head.trim();
            fs::write(wt.join("apps/web/node_modules/pkg/package.json"), "{}\n").unwrap();
            let found = match accepted_install(&wt, "apps/web/node_modules", soon()) {
                InstallWalk::Accepted(found) => found,
                other => panic!("the fixture install is accepted: {other:?}"),
            };
            let entry = json!({
                "path": wt.to_string_lossy(),
                "location": "claude",
                "action": "remove",
                "head": head,
                "branch": "b",
                "workspace_installs": [{
                    "path": "apps/web/node_modules",
                    "entries": found.entries,
                    "newest_mtime_ns": found.newest_ns,
                }],
            });
            let at = wt.clone();
            between_steps(Some(Box::new(move || match kind {
                "folder" => {
                    fs::create_dir_all(at.join("apps/web/node_modules")).unwrap();
                    fs::write(at.join("apps/web/node_modules/mine.txt"), "mine\n").unwrap();
                }
                "hidden" => {
                    gc_git(&at, &["update-index", "--assume-unchanged", "a.txt"]);
                    fs::write(at.join("a.txt"), "changed\n").unwrap();
                }
                "nested" => {
                    // Inside a cargo profile folder, which the file check does not read into.
                    fs::create_dir_all(at.join("target/debug")).unwrap();
                    fs::write(at.join("target/debug/.cargo-lock"), "").unwrap();
                    let nested = ["worktree", "add", "-q", "--detach", "target/debug/nested"];
                    gc_git(&at, &nested);
                }
                _ => {
                    fs::create_dir_all(at.join("target/audit-x")).unwrap();
                    fs::write(at.join("target/audit-x/CACHEDIR.TAG"), "tag\n").unwrap();
                    fs::write(at.join("target/audit-x/findings.json"), "{}\n").unwrap();
                }
            })));
            let outcome = act_as_landing(&entry, "remove", &primary, &wt);
            between_steps(None);
            assert_eq!(outcome, Err(format!("refused: {refusal}")), "{kind}");
            assert!(wt.is_dir(), "{kind}");
        }
    }

    /// REQ-2, REQ-3: only a file that is not there is absent: an unreadable folder and a name
    /// that is no UTF-8 each keep the worktree. A file a sparse checkout left out does not.
    #[cfg(unix)]
    #[test]
    fn a_hidden_file_that_cannot_be_seen_is_not_absent() {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (_, wt, _) = doubt_fixture(&base, "target/\n");
        fs::create_dir_all(wt.join("dir")).unwrap();
        fs::write(wt.join("dir/x.txt"), "x\n").unwrap();
        gc_git(&wt, &["add", "dir/x.txt"]);
        gc_git(&wt, &["commit", "-q", "-m", "x"]);
        gc_git(&wt, &["update-index", "--skip-worktree", "dir/x.txt"]);
        fs::set_permissions(wt.join("dir"), fs::Permissions::from_mode(0o000)).unwrap();
        let unreadable = hidden_change(&wt);
        fs::set_permissions(wt.join("dir"), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(unreadable, Some("tracked_changes"), "an unreadable folder");
        fs::remove_file(wt.join("dir/x.txt")).unwrap();
        assert_eq!(hidden_change(&wt), None, "a file that is not there");

        // The index can name a file no macOS folder can hold.
        let name = std::ffi::OsStr::from_bytes(b"caf\xe9.txt");
        let blob = git_out(&wt, &["rev-parse", "HEAD:a.txt"]).unwrap();
        let mut info = std::ffi::OsString::from(format!("100644,{},", blob.trim()));
        info.push(name);
        let run = |args: &[&std::ffi::OsStr]| {
            let mut cmd = Command::new(crate::program::resolve("git"));
            scrub_git_env(&mut cmd);
            assert!(cmd
                .arg("-C")
                .arg(&wt)
                .args(args)
                .status()
                .unwrap()
                .success());
        };
        run(&[
            "update-index".as_ref(),
            "--add".as_ref(),
            "--cacheinfo".as_ref(),
            &info,
        ]);
        run(&["update-index".as_ref(), "--assume-unchanged".as_ref(), name]);
        assert_eq!(hidden_change(&wt), Some("tracked_changes"), "no UTF-8");
    }

    /// REQ-4: a record does not arrive inside the worktree that is about to go, whatever link
    /// leads there.
    #[cfg(unix)]
    #[test]
    fn a_destination_that_leads_into_the_worktree_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let wt = base.join("wt");
        fs::create_dir_all(wt.join("target/tmp")).unwrap();
        fs::create_dir_all(wt.join("target/notes/sub")).unwrap();
        fs::write(wt.join("target/note.md"), "note\n").unwrap();
        fs::write(wt.join("target/notes/sub/a.md"), "a\n").unwrap();
        let reports = base.join("reports");
        fs::create_dir_all(reports.join("notes")).unwrap();
        std::os::unix::fs::symlink(wt.join("target/tmp"), reports.join("linked")).unwrap();
        std::os::unix::fs::symlink(wt.join("target/tmp"), reports.join("notes/sub")).unwrap();
        std::os::unix::fs::symlink(base.join("nowhere"), reports.join("dangling")).unwrap();
        for (source, destination) in [
            ("target/note.md", "linked/note.md"),
            ("target/note.md", "dangling/note.md"),
            ("target/notes", "notes"),
        ] {
            assert!(
                move_evidence_entry(&wt, source, &reports.join(destination)).is_err(),
                "{destination}"
            );
        }
        assert!(wt.join("target/note.md").is_file());
        assert!(wt.join("target/notes/sub/a.md").is_file());
        assert_eq!(fs::read_dir(wt.join("target/tmp")).unwrap().count(), 0);
    }

    /// `act_on` for `entry` under the pace of a landing that proved `wt` on branch `b`.
    #[cfg(unix)]
    fn act_as_landing(
        entry: &Value,
        action: &str,
        primary: &Path,
        wt: &Path,
    ) -> std::result::Result<&'static str, String> {
        let pace = Pace {
            place_removal: Some(vec![(wt.to_path_buf(), "b".to_string())]),
            ..Pace::default()
        };
        let worktrees = vec![primary.to_path_buf(), wt.to_path_buf()];
        act_on(
            entry,
            action,
            &wt.to_string_lossy(),
            primary,
            primary,
            &worktrees,
            None,
            Some("main"),
            None,
            &pace,
        )
    }

    /// REQ-2: a parent folder turned into a link after the check deletes nothing outside.
    #[cfg(unix)]
    #[test]
    fn a_parent_turned_into_a_link_deletes_and_moves_nothing_outside() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let wt = base.join("wt");
        let outside = base.join("outside");
        fs::create_dir_all(&wt).unwrap();
        fs::create_dir_all(outside.join("web/node_modules")).unwrap();
        fs::write(outside.join("web/node_modules/keep.js"), "mine\n").unwrap();
        std::os::unix::fs::symlink(&outside, wt.join("apps")).unwrap();
        let installs = vec![("apps/web/node_modules".to_string(), Install::default())];
        assert!(delete_install(&wt, false, &installs).is_err());
        assert!(
            move_evidence_entry(&wt, "apps/web/node_modules/keep.js", &base.join("to")).is_err()
        );
        assert!(outside.join("web/node_modules/keep.js").is_file());
    }

    /// REQ-2: a `target/` that cannot be read is unknown, never empty.
    #[cfg(unix)]
    #[test]
    fn an_unreadable_target_is_kept() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("target");
        fs::create_dir_all(&target).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o000)).unwrap();
        let (cargo, other) = split_target(&target);
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(cargo.is_empty(), "{cargo:?}");
        assert!(!other.is_empty(), "an unreadable folder reads as empty");
    }

    /// REQ-2: on Unix a backslash is part of the name, so no path rule matches it.
    #[cfg(unix)]
    #[test]
    fn a_backslash_name_matches_no_rule() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (primary, wt, _) = doubt_fixture(&base, "*spec-trailers.json\n");
        let name = ".moai\\local\\cache\\spec-trailers.json";
        fs::write(wt.join(name), "mine\n").unwrap();
        let split = ignored_split(&wt, &primary, &[], true, &[]).unwrap();
        assert_eq!(split.kept, vec![name.to_string()]);
    }

    /// REQ-4: an empty record folder arrives at the destination before its source goes.
    #[cfg(unix)]
    #[test]
    fn an_empty_record_folder_arrives() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let wt = base.join("wt");
        fs::create_dir_all(wt.join("target/notes/empty")).unwrap();
        let to = base.join("reports/notes");
        move_evidence_entry(&wt, "target/notes", &to).unwrap();
        assert!(to.join("empty").is_dir());
        assert!(!wt.join("target/notes").exists());
    }

    /// A record that is also hard-linked outside keeps that name's mode; the moved copy keeps
    /// no group or other bits.
    #[cfg(unix)]
    #[test]
    fn a_hard_linked_source_keeps_its_mode_outside() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let wt = base.join("wt");
        fs::create_dir_all(wt.join("target")).unwrap();
        let source = wt.join("target/note.md");
        fs::write(&source, "note\n").unwrap();
        fs::set_permissions(&source, fs::Permissions::from_mode(0o644)).unwrap();
        let other = base.join("other-name");
        fs::hard_link(&source, &other).unwrap();
        let to = base.join("reports/note.md");
        move_evidence_entry(&wt, "target/note.md", &to).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&other), 0o644);
        assert_eq!(mode(&to), 0o600);
    }

    /// REQ-6, REQ-12: a `docs/` file is a record only where the removal judgement asks.
    #[cfg(unix)]
    #[test]
    fn the_default_pace_takes_no_docs_record() {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (primary, wt, _) = doubt_fixture(&base, "docs/\n");
        fs::create_dir_all(wt.join("docs")).unwrap();
        fs::write(wt.join("docs/x.md"), "x\n").unwrap();
        assert_eq!(
            evidence_kind(&wt, "docs/x.md", &primary, "main", false),
            None
        );
        assert!(evidence_kind(&wt, "docs/x.md", &primary, "main", true).is_some());
    }
}
