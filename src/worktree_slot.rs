//! Fixed worktree slots (SPEC-20261123-worktree-slots slice 1; user decision 2026-11-22).
//!
//! Worktrees are the fixed slots `.claude/worktrees/lane-01..10`, `audit-1..3` and `seed` of
//! the primary checkout; only subagents use one-off worktrees. [`plan`] reads the slots and the
//! caps and writes nothing. [`ensure`] adds a missing slot detached at a commit with
//! `git worktree add --detach` (never forced) and, when the slot has no `target/` while the
//! seed has one, warms it with a copy of the seed's `target/`: an APFS clone (`cp -c -R -p`) on
//! macOS, which costs almost no disk and keeps modification times so Cargo reports the
//! dependencies `Fresh` and recompiles only the workspace crate; a plain `cp -R -p` elsewhere.
//! A slot's own `target/` is never copied into or over.
//!
//! One `ensure` runs at a time per repository: an exclusive lock on a file in the git common
//! directory covers the check, the add and the warm, so a second run for the same slot finds
//! it present. The copy goes to a temporary name beside the slot's `target/` and is renamed
//! into place only when `cp` succeeded, so a failed copy never looks like a warm build.
//!
//! Caps, checked before a slot is added: at most [`MAX_WORKTREES`] linked worktrees and at
//! least [`MIN_FREE_PERCENT`] of the disk free (from `df -P -k`, which, unlike `du`, sees the
//! blocks clones share). The 300 GB cap on `.claude/worktrees` is reported `measured: false`:
//! `du` counts every clone in full, so it waits for the cleanup slice (SPEC D-4).
//!
//! An added slot leaves `.claude/worktrees` listed in the repository's local exclude file unless
//! git already ignores it (SPEC-20261122-worktree-place REQ-10, D-15). A linked `.claude` or
//! `.claude/worktrees` is answered as `would_refuse` and the call goes on; a call that adds a
//! slot records one line (observe mode, REQ-23).

use crate::identity::scrub_git_env;
use crate::worktree_report::{parse_worktree_list, WorktreeEntry};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, String>;

/// The fixed slots, in the order the plan lists them.
pub const SLOTS: [&str; 14] = [
    "lane-01", "lane-02", "lane-03", "lane-04", "lane-05", "lane-06", "lane-07", "lane-08",
    "lane-09", "lane-10", "audit-1", "audit-2", "audit-3", "seed",
];
/// The slots' folder, relative to the primary checkout (Claude Code's own worktree place).
pub const SLOT_DIR: &str = ".claude/worktrees";
/// The slot whose `target/` warms the others.
pub const SEED: &str = "seed";
/// Linked worktrees allowed on the repository before a slot is refused.
pub const MAX_WORKTREES: usize = 25;
/// Free share of the disk, in percent, below which a slot is refused.
pub const MIN_FREE_PERCENT: u64 = 10;
/// The size cap of `.claude/worktrees`, reported but not yet enforced (SPEC D-4).
pub const SLOTS_GB: u64 = 300;
/// The lock file, in the git common directory, that serializes `ensure`.
pub const LOCK_FILE: &str = "moai-worktree-slot.lock";
/// How long `ensure` waits for another run's lock before it refuses.
pub const LOCK_WAIT: Duration = Duration::from_secs(300);
/// Shortens [`LOCK_WAIT`] to this many seconds, for tests.
pub const LOCK_WAIT_ENV: &str = "MOAI_WORKTREE_SLOT_LOCK_WAIT_SECS";
/// The temporary folders a warm or an inherit leaves only when it was killed mid-copy.
pub(crate) const TEMP_PREFIXES: [&str; 3] =
    [".target-warming-", ".target-inherit-", ".target-old-"];

/// The limits a slot is checked against; the defaults are the user decision's.
#[derive(Clone, Copy, Debug)]
pub struct Caps {
    pub max_worktrees: usize,
    pub min_free_percent: u64,
}

impl Default for Caps {
    fn default() -> Self {
        Caps {
            max_worktrees: MAX_WORKTREES,
            min_free_percent: MIN_FREE_PERCENT,
        }
    }
}

/// Whether `name` is one of the fixed slots.
pub fn is_slot(name: &str) -> bool {
    SLOTS.contains(&name)
}

/// The line of git's stderr that says why it failed: the first `fatal:` or `error:` line,
/// else the last non-empty one (the first is often a progress line such as
/// `Preparing worktree`).
fn git_reason(stderr: &str) -> &str {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines
        .iter()
        .find(|l| l.starts_with("fatal:") || l.starts_with("error:"))
        .or(lines.last())
        .copied()
        .unwrap_or("")
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    cmd.args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    scrub_git_env(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("git did not start: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            git_reason(&err)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The git common directory of the repository that holds `project`.
pub(crate) fn common_dir(project: &Path) -> Result<PathBuf> {
    git(
        project,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .map(PathBuf::from)
}

/// The primary checkout of the repository whose common directory is `common`.
pub(crate) fn primary_of(common: &Path) -> Result<PathBuf> {
    let root = common
        .parent()
        .ok_or("the repository has no primary checkout")?;
    // The verbatim spelling `fs::canonicalize` answers on Windows reaches the slot
    // paths and from there the `git worktree add` argument, which git refuses
    // ("could not create leading directories"); the primary is spelled plain.
    Ok(crate::identity::plain_absolute(root))
}

pub(crate) fn same(a: &Path, b: &Path) -> bool {
    let canon = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    canon(a) == canon(b)
}

/// The linked worktrees (the primary checkout left out).
pub(crate) fn linked(primary: &Path) -> Result<Vec<WorktreeEntry>> {
    let text = git(primary, &["worktree", "list", "--porcelain"])?;
    Ok(parse_worktree_list(&text)
        .into_iter()
        .filter(|e| !same(&e.path, primary))
        .collect())
}

/// The free share of the disk that holds `path`, in whole percent. A debug build can be told the
/// share (`free_pct=<0..100>` of `MOAI_TEST_MACHINE`, see [`injected_free_percent`]); every
/// other case, and every release build, measures the disk.
pub(crate) fn free_percent(path: &Path) -> Result<u64> {
    if let Some(pct) = injected_free_percent() {
        return Ok(pct);
    }
    measured_free_percent(path)
}

/// The `free_pct` a debug build is told to have: `MOAI_TEST_MACHINE` is the same text
/// `heavy_slot` reads (a comma list of `key=value`, or `@<file>` holding it, read anew on
/// every call), of which only the `free_pct` key counts here. A missing key, a value that is
/// not a number or one over 100 is `None`, and the real measurement runs. A release build
/// never reads the variable.
fn injected_free_percent() -> Option<u64> {
    #[cfg(debug_assertions)]
    if let Ok(value) = std::env::var("MOAI_TEST_MACHINE") {
        return free_pct_of_value(&value);
    }
    None
}

/// The `free_pct` of a `MOAI_TEST_MACHINE` value: the text itself, or the text of the file an
/// `@<file>` value names (an unreadable file is an empty text).
#[cfg(any(debug_assertions, test))]
fn free_pct_of_value(value: &str) -> Option<u64> {
    match value.strip_prefix('@') {
        Some(file) => free_pct_key(&fs::read_to_string(file).unwrap_or_default()),
        None => free_pct_key(value),
    }
}

/// The `free_pct=<0..100>` key of a machine text; a later key wins, as in `heavy_slot`'s
/// parser, and a value that is not a number from 0 to 100 leaves it empty.
#[cfg(any(debug_assertions, test))]
fn free_pct_key(text: &str) -> Option<u64> {
    let mut pct = None;
    for part in text.trim().split(',') {
        if let Some(("free_pct", v)) = part.split_once('=') {
            pct = v.parse::<u64>().ok().filter(|p| *p <= 100);
        }
    }
    pct
}

/// The free share of the disk that holds `path`, in whole percent, from `df -P -k`. A `df`
/// that fails or prints no block counts refuses.
#[cfg(unix)]
fn measured_free_percent(path: &Path) -> Result<u64> {
    let out = Command::new("df")
        .args(["-P", "-k"])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("df did not start: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "df failed ({}); the free disk share is unknown",
            out.status
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().nth(1).ok_or("df printed no disk line")?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    let num = |i: usize| -> Result<u64> {
        cols.get(i)
            .and_then(|c| c.parse::<u64>().ok())
            .ok_or_else(|| "df printed no block counts".to_string())
    };
    let (total, avail) = (num(1)?, num(3)?);
    if total == 0 {
        return Err("df printed an empty disk".into());
    }
    Ok(avail.saturating_mul(100) / total)
}

/// The free share of the disk that holds `path`, in whole percent, from
/// `GetDiskFreeSpaceExW` — the user-available bytes over the total bytes, the same
/// ratio the Unix `df -P -k` branch reads. A refusal from the call or an empty disk
/// refuses (the caller then refuses the slot operation with the error's text).
#[cfg(windows)]
fn measured_free_percent(path: &Path) -> Result<u64> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut available = 0u64;
    let mut total = 0u64;
    let mut free_extra = 0u64;
    // SAFETY: `wide` is a nul-terminated wide string and the three outputs are valid
    // u64 locals that live across the call.
    let ok =
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut free_extra) };
    if ok == 0 {
        return Err("the free disk share is unknown: GetDiskFreeSpaceExW refused".into());
    }
    if total == 0 {
        return Err("the disk reports no bytes".into());
    }
    Ok(available.saturating_mul(100) / total)
}

fn caps_json(count: usize, free: u64, caps: Caps) -> Value {
    json!({
        "worktrees": {"limit": caps.max_worktrees, "count": count,
                      "ok": count < caps.max_worktrees},
        "free_percent": {"limit": caps.min_free_percent, "value": free,
                         "ok": free >= caps.min_free_percent, "source": "df -P -k"},
        "slots_gb": {"limit": SLOTS_GB, "measured": false,
                     "why": "du counts every APFS clone in full; measured by the cleanup slice"},
    })
}

fn slot_json(name: &str, path: &Path, entry: Option<&WorktreeEntry>) -> Value {
    let rel = format!("{SLOT_DIR}/{name}");
    match entry {
        Some(e) => json!({
            "name": name, "path": rel, "exists": true,
            // Registered, but its folder is gone: `git worktree prune` removes the record.
            "missing": !path.is_dir(),
            "prunable": e.prunable,
            "head": e.head,
            "branch": e.branch.as_deref()
                .map(|b| b.strip_prefix("refs/heads/").unwrap_or(b).to_string())
                .unwrap_or_else(|| "detached".into()),
            "locked": e.locked,
            "target": path.join("target").is_dir(),
        }),
        None => json!({
            "name": name, "path": rel, "exists": false,
            "folder": path.exists(),
        }),
    }
}

/// The fixed slots and the caps; writes nothing.
pub fn plan(project: &Path, caps: Caps) -> Result<Value> {
    let primary = primary_of(&common_dir(project)?)?;
    let linked = linked(&primary)?;
    let slots: Vec<Value> = SLOTS
        .iter()
        .map(|name| {
            let path = primary.join(SLOT_DIR).join(name);
            let entry = linked.iter().find(|e| same(&e.path, &path));
            slot_json(name, &path, entry)
        })
        .collect();
    let free = free_percent(&primary)?;
    Ok(json!({
        "slots": slots,
        "caps": caps_json(linked.len(), free, caps),
        "written": false,
    }))
}

/// Whether `path` is its own linked worktree of the repository whose git common dir is
/// `common`: git run in it names `path` as the top level and `common` as the common dir, and
/// its private git dir points back at `path/.git`. A plain folder (git walks up to the primary
/// checkout), another repository, or a `.git` file that borrows another worktree's git dir
/// (git would use that worktree's index) each fail, with the reason.
pub(crate) fn own_worktree(path: &Path, common: &Path) -> Result<()> {
    let canon =
        |p: &Path| fs::canonicalize(p).map_err(|e| format!("{} unreadable: {e}", p.display()));
    let me = canon(path)?;
    let top = git(path, &["rev-parse", "--show-toplevel"])
        .map_err(|e| format!("git cannot read it: {e}"))?;
    if canon(Path::new(&top))? != me {
        return Err(format!("git in it works on {top}"));
    }
    let shared = git(
        path,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .map_err(|e| format!("git cannot read it: {e}"))?;
    if canon(Path::new(&shared))? != canon(common)? {
        return Err(format!("it belongs to the repository at {shared}"));
    }
    let own = git(path, &["rev-parse", "--path-format=absolute", "--git-dir"])
        .map_err(|e| format!("git cannot read it: {e}"))?;
    let back = fs::read_to_string(Path::new(&own).join("gitdir"))
        .map_err(|_| format!("its git dir {own} names no linked worktree"))?;
    if canon(Path::new(back.trim())).ok() != Some(me.join(".git")) {
        return Err(format!(
            "its git dir {own} belongs to the worktree at {}",
            back.trim()
        ));
    }
    Ok(())
}

/// Takes the repository's exclusive `ensure` lock, waiting at most [`LOCK_WAIT`].
pub(crate) fn lock(common: &Path) -> Result<fs::File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(common.join(LOCK_FILE))
        .map_err(|e| format!("the slot lock could not be opened: {e}"))?;
    let wait = std::env::var(LOCK_WAIT_ENV)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map_or(LOCK_WAIT, Duration::from_secs);
    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(fs::TryLockError::WouldBlock) => {
                return Err(format!(
                    "another worktree-slot or audit-slot run held the slot lock for {} seconds; nothing was changed",
                    wait.as_secs()
                ))
            }
            Err(fs::TryLockError::Error(e)) => {
                return Err(format!("the slot lock could not be taken: {e}"))
            }
        }
    }
}

/// The seed's `target/` to warm from, or `None` when there is no seed build. A seed folder that
/// is not a worktree of this repository, or a seed `target` that is not a real folder (a link
/// to a shared build folder, a file), refuses: copying it would share a build folder.
fn seed_target(primary: &Path, linked: &[WorktreeEntry]) -> Result<Option<PathBuf>> {
    let seed = primary.join(SLOT_DIR).join(SEED);
    if fs::symlink_metadata(&seed).is_err() {
        return Ok(None);
    }
    if !linked.iter().any(|e| same(&e.path, &seed)) {
        return Err(format!(
            "{SLOT_DIR}/{SEED} exists but is not a worktree of this repository; nothing was added"
        ));
    }
    let target = seed.join("target");
    match fs::symlink_metadata(&target) {
        Err(_) => Ok(None),
        Ok(m) if m.file_type().is_dir() => Ok(Some(target)),
        Ok(_) => Err(format!(
            "{SLOT_DIR}/{SEED}/target is not a real folder (a link or a file); nothing was added"
        )),
    }
}

/// Copies the seed's `target/` to a temporary name beside the slot's `target/`, then renames
/// it into place. Returns the method; on failure the temporary copy is removed and the slot
/// has no `target/`. macOS keeps the `cp -c` clone fast path; other Unix systems use `cp -R`.
#[cfg(unix)]
fn warm(seed_target: &Path, slot: &Path) -> Result<&'static str> {
    let (method, flags): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("clone", &["-c", "-R", "-p"])
    } else {
        ("copy", &["-R", "-p"])
    };
    let temp = slot.join(format!(".target-warming-{}", std::process::id()));
    let status = Command::new("cp")
        .args(flags)
        .arg(seed_target)
        .arg(&temp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("cp did not start: {e}"))?;
    let renamed = if status.success() {
        fs::rename(&temp, slot.join("target"))
            .map_err(|e| format!("the warm copy could not be put in place: {e}"))
    } else {
        Err(format!("cp of the seed's target/ ended with {status}"))
    };
    if renamed.is_err() {
        // Only this run's own temporary copy inside the slot.
        unlock_tree(&temp);
        let _ = fs::remove_dir_all(&temp);
    }
    renamed.map(|()| method)
}

/// Windows: there is no `cp`, so the same contract runs as a plain recursive copy through
/// the standard library — a temporary directory beside the slot's `target/`, renamed into
/// place; on failure the temporary copy is removed and the slot has no `target/`. A
/// symlinked or special entry inside a target/ tree refuses the copy like the Unix `cp -R`
/// refusing the same, and the caller's rollback covers it.
#[cfg(windows)]
fn warm(seed_target: &Path, slot: &Path) -> Result<&'static str> {
    let temp = slot.join(format!(".target-warming-{}", std::process::id()));
    let copied = copy_dir_std(seed_target, &temp)
        .map_err(|e| format!("the seed's target/ could not be copied: {e}"));
    let renamed = copied.and_then(|()| {
        fs::rename(&temp, slot.join("target"))
            .map_err(|e| format!("the warm copy could not be put in place: {e}"))
    });
    if renamed.is_err() {
        // Only this run's own temporary copy inside the slot.
        unlock_tree(&temp);
        let _ = fs::remove_dir_all(&temp);
    }
    renamed.map(|()| "copy")
}

/// The std-library recursive copy behind the Windows warm branch and the audit slot's lane
/// inherit: directories first (created), then files copied byte by byte (`fs::copy` keeps the
/// modification time on Windows). Symlinks and other special entries error, which the caller
/// treats like a failed `cp`.
#[cfg(windows)]
pub(crate) fn copy_dir_std(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dest = to.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_std(&entry.path(), &dest)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), &dest)?;
        } else {
            return Err(std::io::Error::other(format!(
                "not a regular file or folder: {}",
                entry.path().display()
            )));
        }
    }
    Ok(())
}

/// Gives the owner read, write and search rights on every folder of `root`, so that a copy which
/// kept a folder's mode (`cp -p` of a folder with mode 000 on Linux) can be listed and removed.
/// Best effort; only a temporary copy of this run or of a killed run goes through it.
#[cfg(unix)]
fn unlock_tree(root: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(meta) = fs::symlink_metadata(root) else {
        return;
    };
    if !meta.file_type().is_dir() {
        return;
    }
    let mode = meta.permissions().mode();
    if mode & 0o700 != 0o700 {
        let _ = fs::set_permissions(root, fs::Permissions::from_mode(mode | 0o700));
    }
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            unlock_tree(&entry.path());
        }
    }
}

#[cfg(not(unix))]
fn unlock_tree(_root: &Path) {}

/// Removes the temporary copies a killed warm or inherit left in a present slot. The caller holds
/// the slot lock, so no other run is copying into the slot now. Returns the names removed.
fn clean_leftovers(slot: &Path) -> Result<Vec<String>> {
    let removed = leftovers(slot)?;
    for name in &removed {
        let p = slot.join(name);
        let gone = match fs::symlink_metadata(&p) {
            Ok(m) if m.file_type().is_dir() => {
                unlock_tree(&p);
                fs::remove_dir_all(&p)
            }
            _ => fs::remove_file(&p),
        };
        gone.map_err(|e| format!("{} could not be removed: {e}", p.display()))?;
    }
    Ok(removed)
}

/// The temporary copies of a killed warm or inherit that sit at the top of the slot, by name,
/// sorted: a folder, a file or a link whose name starts with one of [`TEMP_PREFIXES`]. It reads
/// the slot folder, not `git status`, so a copy that git ignores is named too.
pub(crate) fn leftovers(slot: &Path) -> Result<Vec<String>> {
    let entries = fs::read_dir(slot).map_err(|e| format!("{} unreadable: {e}", slot.display()))?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|name| TEMP_PREFIXES.iter().any(|p| name.starts_with(p)))
        .collect();
    names.sort();
    Ok(names)
}

/// Adds the slot `name` detached at `at` when it is missing, and warms a slot without
/// `target/` from the seed. A present slot keeps its checkout; one without `target/` is warmed.
pub fn ensure(project: &Path, name: &str, at: &str, caps: Caps) -> Result<Value> {
    if !is_slot(name) {
        return Err(
            "invalid slot name: one of lane-01 to lane-10, audit-1 to audit-3 or seed".into(),
        );
    }
    let common = common_dir(project)?;
    let primary = primary_of(&common)?;
    let _lock = lock(&common)?;
    let path = primary.join(SLOT_DIR).join(name);
    let rel = format!("{SLOT_DIR}/{name}");
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!(
            "{rel} is a link, not a slot folder; refused, nothing was changed"
        ));
    }
    let linked = linked(&primary)?;
    let present = linked.iter().any(|e| same(&e.path, &path));
    if present && !path.is_dir() {
        return Err(format!(
            "{rel} is registered but its folder is missing; `git worktree prune` removes the record; nothing was added"
        ));
    }
    if !present && fs::symlink_metadata(&path).is_ok() {
        return Err(format!(
            "{rel} exists but is not a worktree of this repository; nothing was added"
        ));
    }
    if present {
        // A registered path holding a plain folder, another repository or a borrowed `.git`
        // would take the seed copy, and git in it would act on another checkout.
        own_worktree(&path, &common).map_err(|e| {
            format!("{rel} is registered but is not its own worktree ({e}); refused, nothing was changed")
        })?;
    }
    let seed = if name == SEED {
        None
    } else {
        seed_target(&primary, &linked)?
    };
    // An audit slot's leftover copy is audit-slot's to name and to discard with `done --discard`,
    // so `ensure` leaves it there for `audit_slot` to refuse on.
    let cleaned = if present && !crate::audit_slot::AUDIT_SLOTS.contains(&name) {
        clean_leftovers(&path)?
    } else {
        Vec::new()
    };
    let needs_warm = seed.is_some() && fs::symlink_metadata(path.join("target")).is_err();
    let mut commit = Value::Null;
    // REQ-23, observed: a linked `.claude` or `.claude/worktrees` is named and nothing changes
    // for it; the slot already refused a link at its own folder above.
    let would_refuse = crate::home_workdir::linked_place_report(&primary);
    let mut record_error = None;
    let mut place_exclude_error = None;
    if present && needs_warm {
        // A warm copy takes disk like an added slot does, so it meets the same floor.
        let free = free_percent(&primary)?;
        if free < caps.min_free_percent {
            return Err(format!(
                "free disk under the floor: limit {} percent, free {free} percent; {rel} was not warmed",
                caps.min_free_percent
            ));
        }
    }
    if !present {
        if linked.len() >= caps.max_worktrees {
            return Err(format!(
                "worktree cap reached: limit {}, count {}; nothing was added",
                caps.max_worktrees,
                linked.len()
            ));
        }
        let free = free_percent(&primary)?;
        if free < caps.min_free_percent {
            return Err(format!(
                "free disk under the floor: limit {} percent, free {free} percent; nothing was added",
                caps.min_free_percent
            ));
        }
        let sha = git(
            &primary,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                "--end-of-options",
                &format!("{at}^{{commit}}"),
            ],
        )
        .map_err(|_| format!("{at:?} names no commit; nothing was added"))?;
        let path_arg = path.to_string_lossy().to_string();
        git(&primary, &["worktree", "add", "--detach", &path_arg, &sha])?;
        commit = json!(sha);
        // The slot exists now, whatever the warming below does: record the observed report
        // (REQ-23) and keep the main tree's status clean (REQ-10, REQ-11). Neither failure
        // undoes the slot; the answer names it.
        record_error = would_refuse.as_ref().and_then(|report| {
            crate::hooks::append_receipt_line(
                &primary,
                crate::home_workdir::PLACE_LOG,
                &crate::home_workdir::place_receipt("worktree-slot ensure", report),
            )
            .err()
        });
        place_exclude_error = crate::home_workdir::ensure_place_ignored(&primary).err();
    }
    // A slot's own `target/` (a warm build, or one its checkout tracks) is never copied into.
    let warmed = match seed {
        Some(seed) if fs::symlink_metadata(path.join("target")).is_err() => warm(&seed, &path)
            .map_err(|e| {
                let state = if present { "present" } else { "added" };
                format!("{rel} is {state} but warming failed: {e}; it has no target/")
            })?,
        _ => "none",
    };
    let mut out = json!({
        "slot": name, "path": rel, "at": commit, "added": !present, "present": present,
        "warmed": warmed, "cleaned": cleaned,
    });
    if let Some(report) = would_refuse {
        out["would_refuse"] = report;
    }
    if let Some(err) = record_error {
        out["would_refuse_record_error"] = json!(err);
    }
    if let Some(err) = place_exclude_error {
        out["place_exclude_error"] = json!(err);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{free_pct_key, free_pct_of_value, git_reason};

    // C-1148: the `free_pct` key of a machine text, from the text or from an `@<file>`.
    #[test]
    fn free_pct_key_reads_a_valid_value_and_falls_back_on_anything_else() {
        assert_eq!(free_pct_key("free_gb=1000,free_pct=50"), Some(50));
        assert_eq!(free_pct_key(" free_pct=0 \n"), Some(0));
        assert_eq!(free_pct_key("free_pct=100"), Some(100));
        assert_eq!(free_pct_key("free_pct=101"), None);
        assert_eq!(free_pct_key("free_pct=abc"), None);
        assert_eq!(free_pct_key("free_pct=-3"), None);
        assert_eq!(free_pct_key("free_pct="), None);
        assert_eq!(free_pct_key("free_gb=1000,swap_pct=0"), None);
        assert_eq!(free_pct_key(""), None);
    }

    #[test]
    fn injected_free_percent_reads_the_at_file_form_anew_on_every_call() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("machine.txt");
        std::fs::write(&file, "free_gb=1,free_pct=42").unwrap();
        let value = format!("@{}", file.display());
        assert_eq!(free_pct_of_value(&value), Some(42));
        std::fs::write(&file, "free_pct=200").unwrap();
        assert_eq!(free_pct_of_value(&value), None);
        std::fs::write(&file, "free_pct=7").unwrap();
        assert_eq!(free_pct_of_value(&value), Some(7));
        // A file that cannot be read is an empty text: nothing is injected.
        let missing = format!("@{}", dir.path().join("none.txt").display());
        assert_eq!(free_pct_of_value(&missing), None);
        assert_eq!(free_pct_of_value("free_pct=33"), Some(33));
    }

    #[test]
    fn git_reason_keeps_the_fatal_line_over_the_progress_line() {
        let err = "Preparing worktree (detached HEAD 1234567)\nfatal: '/x' already exists\n";
        assert_eq!(git_reason(err), "fatal: '/x' already exists");
        assert_eq!(git_reason("error: bad\n"), "error: bad");
        assert_eq!(git_reason("one\n\ntwo\n\n"), "two");
        assert_eq!(git_reason(""), "");
    }
}
