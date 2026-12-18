//! SPEC-20261206-slot-share (AC-1, AC-2): the number of heavy runs at once is the machine value of
//! the slot folder's `limits.json` and nothing else, and a slot is taken from the highest number
//! of the caller's range down, so a caller with a narrow `--max` keeps its low slots beside a
//! wide caller. AC-4 and AC-8 (project key, REQ-7, REQ-8, REQ-13): a run started inside a git
//! repository records the key of its main checkout in its slot record and in its waiting file,
//! a run outside any repository records none, and `heavy-slot-status` reports the machine count,
//! the reserved slot, the project cap and the key of every held slot without writing anything.
//! AC-4 and AC-5 (project cap, REQ-9 to REQ-11): a project with as many held runs as the cap
//! waits and a run of another project starts, a run without a key is neither counted nor capped,
//! only the runs holding a slot now count, and an earlier waiter that its own project cap holds
//! back does not keep a free slot from a later caller of another project.
//! Every case uses its own temporary slot folder and a temporary HOME; the machine's
//! disk and memory are injected (`MOAI_TEST_MACHINE`); waits are bounded; a repository is a
//! throwaway one under a temporary folder, created with `git init` first and checked to exist.
#![cfg(unix)]
mod common;

use serde_json::{json, Value};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const EXE: &str = crate::common::MOAI_BIN;
const HANG: Duration = Duration::from_secs(120);
/// How long a caller that should start at once may take before the case fails (one look of
/// 200 ms when the rule holds).
const AT_ONCE: Duration = Duration::from_secs(20);
/// Roomy machine numbers (debug-only seam), so the real disk and memory never decide.
const ROOMY: &str = "free_gb=1000,swap_pct=0";

/// A wrapper in a process group of its own, killed with its command on drop.
struct Spawned {
    child: Option<Child>,
    group: i32,
}

impl Spawned {
    /// Waits for the wrapper (bounded by the hang guard) and returns its output.
    fn finish(mut self) -> Output {
        let mut child = self.child.take().unwrap();
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > HANG {
                kill_group(self.group);
                let _ = child.wait();
                panic!("hang guard: the wrapper did not end");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        child.wait_with_output().unwrap()
    }
}

impl Drop for Spawned {
    fn drop(&mut self) {
        kill_group(self.group);
        if let Some(mut c) = self.child.take() {
            let _ = c.wait();
        }
    }
}

fn kill_group(group: i32) {
    // SAFETY: kill(2) on a process group this test created; ESRCH when it is already gone.
    unsafe { libc::kill(-group, libc::SIGKILL) };
}

/// `heavy-slot-acquire [--max <max>] --name <name> --dir <dir> -- sh -c <script>`, its stdout
/// going to `stdout` (a file the test reads while it runs).
fn acquire(
    dir: &Path,
    home: &Path,
    max: Option<&str>,
    name: &str,
    script: &str,
    stdout: &Path,
) -> Spawned {
    let max_flag: Vec<&str> = max.map_or_else(Vec::new, |m| vec!["--max", m]);
    acquire_with(dir, home, &max_flag, None, name, script, stdout)
}

/// [`acquire`] with the flags before `--name` given as they are (`--max 2`, `--short`) and the
/// working folder the wrapper starts in (`cwd`; the test's own when `None`): the project key is
/// read from there.
fn acquire_with(
    dir: &Path,
    home: &Path,
    flags: &[&str],
    cwd: Option<&Path>,
    name: &str,
    script: &str,
    stdout: &Path,
) -> Spawned {
    let mut c = Command::new(EXE);
    c.env("HOME", home)
        .env("MOAI_TEST_MACHINE", ROOMY)
        .env_remove("XDG_CACHE_HOME")
        .env_remove("MOAI_HEAVY_SLOT_FD")
        .arg("heavy-slot-acquire")
        .args(flags);
    if let Some(cwd) = cwd {
        c.current_dir(cwd);
    }
    c.args(["--name", name, "--dir"])
        .arg(dir)
        .args(["--", "sh", "-c", script])
        .stdin(Stdio::null())
        .stdout(fs::File::create(stdout).unwrap())
        .stderr(Stdio::piped())
        .process_group(0);
    let child = c.spawn().unwrap();
    let group = child.id() as i32;
    Spawned {
        child: Some(child),
        group,
    }
}

/// Waits until `cond` holds; fails with `why` after `limit`.
fn wait_within(limit: Duration, why: &str, mut cond: impl FnMut() -> bool) {
    let start = Instant::now();
    while !cond() {
        assert!(start.elapsed() < limit, "{why}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn text(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_default()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A slot folder whose `limits.json` allows `max` heavy runs.
fn slots_with(max: usize) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), format!(r#"{{"max":{max}}}"#)).unwrap();
    d
}

/// Slot `i` of `dir` held by this test (a process apart from every wrapper).
fn hold_slot(dir: &Path, i: usize) -> fs::File {
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(format!("slot-{i}")))
        .unwrap();
    f.lock().unwrap();
    f
}

/// `heavy-slot-status --dir <dir>` as JSON.
fn status(dir: &Path, home: &Path) -> Value {
    let o = Command::new(EXE)
        .args(["heavy-slot-status", "--dir"])
        .arg(dir)
        .env("HOME", home)
        .env("MOAI_TEST_MACHINE", ROOMY)
        .env_remove("XDG_CACHE_HOME")
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {o:?}"));
    assert_eq!(v["operation"], "heavy_slot.status", "{v}");
    v["result"].clone()
}

fn marker(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

/// AC-1 (REQ-1): a `--max` above the `max` of `limits.json` is cut to it, with the note. Three
/// slots are held, so the waiting line of the caller names the count it really asked for.
#[test]
fn share_ac1_a_max_above_limits_json_is_cut_to_it_with_the_note() {
    let d = slots_with(3);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let held: Vec<fs::File> = (0..3).map(|i| hold_slot(d.path(), i)).collect();
    let out = marker(m.path(), "out");
    let caller = acquire(d.path(), home.path(), Some("4"), "wide", "true", &out);
    wait_within(AT_ONCE, "the caller never waited", || {
        text(&out).contains("heavy-slot: waiting")
    });
    assert!(
        text(&out).contains("for 3 slot(s)"),
        "the caller asked for the cut count: {}",
        text(&out)
    );
    drop(held);
    let o = caller.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(
        stderr(&o).contains("heavy-slot: --max 4 is looser than limits.json (3); using 3"),
        "{}",
        stderr(&o)
    );
}

/// AC-1 (REQ-1, REQ-2): with no `--max` the machine value is used and no note is printed.
#[test]
fn share_ac1_no_max_uses_the_machine_value_and_prints_no_looser_than() {
    let d = slots_with(3);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let held: Vec<fs::File> = (0..3).map(|i| hold_slot(d.path(), i)).collect();
    let out = marker(m.path(), "out");
    let caller = acquire(d.path(), home.path(), None, "plain", "true", &out);
    wait_within(AT_ONCE, "the caller never waited", || {
        text(&out).contains("heavy-slot: waiting")
    });
    assert!(
        text(&out).contains("for 3 slot(s)"),
        "the machine value is the count: {}",
        text(&out)
    );
    drop(held);
    let o = caller.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(
        !stderr(&o).contains("looser than"),
        "no note without a --max: {}",
        stderr(&o)
    );
}

/// The lines of the help entry of `--max` (its own flag line down to the next flag).
fn max_help(args: &[&str]) -> Vec<String> {
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(EXE)
        .args(args)
        .arg("--help")
        .env("HOME", home.path())
        .output()
        .unwrap();
    assert!(o.status.success(), "{args:?}: {o:?}");
    let help = String::from_utf8_lossy(&o.stdout).into_owned();
    let mut lines = help.lines().skip_while(|l| l.trim() != "--max <MAX>");
    assert!(lines.next().is_some(), "{args:?}: no --max in\n{help}");
    lines
        .take_while(|l| !l.trim_start().starts_with('-'))
        .map(String::from)
        .collect()
}

/// AC-1 (REQ-2): `check affected`, `check fast` and `audit-prep` ask for no slot count of their
/// own, so the machine value applies and the "looser than" note never shows by default.
#[test]
fn share_ac1_the_max_of_check_affected_check_fast_and_audit_prep_has_no_default() {
    for args in [
        &["check", "affected"][..],
        &["check", "fast"][..],
        &["audit-prep"][..],
    ] {
        let entry = max_help(args);
        assert!(
            entry.iter().all(|l| !l.contains("[default:")),
            "{args:?}: --max still has a default: {entry:?}"
        );
    }
}

/// AC-2 (REQ-3): a wide caller holds a slot; a `--max 1` caller, whose range has a free slot,
/// starts at once. The wide caller took the highest slot of its range, so slot 0 was free. The
/// machine has 4 slots, so the `--max 3` caller's range is whole: the top slot (3) is the
/// landing's and does not cut it (AC-3).
#[test]
fn share_ac2_a_narrow_caller_starts_at_once_beside_a_wide_holder() {
    let d = slots_with(4);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ready = marker(m.path(), "ready");
    let wide = acquire(
        d.path(),
        home.path(),
        Some("3"),
        "wide",
        &format!("touch '{}'; sleep 120", ready.display()),
        &marker(m.path(), "wide-out"),
    );
    wait_within(AT_ONCE, "the wide caller never started", || ready.exists());
    let ran = marker(m.path(), "ran");
    let narrow = acquire(
        d.path(),
        home.path(),
        Some("1"),
        "narrow",
        &format!("touch '{}'", ran.display()),
        &marker(m.path(), "narrow-out"),
    );
    wait_within(
        AT_ONCE,
        "the narrow caller waited although slot 0 was free",
        || ran.exists(),
    );
    let o = narrow.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(
        stderr(&o).contains("slot 0 taken by narrow"),
        "{}",
        stderr(&o)
    );
    // The wide caller, still running, holds the highest slot of its range.
    let held = status(d.path(), home.path())["held"].clone();
    assert_eq!(held.as_array().unwrap().len(), 1, "{held}");
    assert_eq!(held[0]["slot"], 2, "{held}");
    assert_eq!(held[0]["name"], "wide", "{held}");
    drop(wide);
}

/// AC-2 (REQ-4): with every slot free, a caller takes the highest slot of its own range. The
/// machine has 4 slots, so no `--max` here reaches the top slot, which is the landing's (AC-3).
#[test]
fn share_ac2_an_uncontended_caller_takes_the_highest_slot_of_its_range() {
    let d = slots_with(4);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    for (max, name, slot) in [("3", "three", 2), ("2", "two", 1), ("1", "one", 0)] {
        let o = acquire(
            d.path(),
            home.path(),
            Some(max),
            name,
            "true",
            &marker(m.path(), &format!("{name}-out")),
        )
        .finish();
        assert!(o.status.success(), "{o:?}");
        assert!(
            stderr(&o).contains(&format!("slot {slot} taken by {name}")),
            "--max {max}: {}",
            stderr(&o)
        );
    }
}

/// How long a caller that must keep waiting is watched: several looks of 200 ms.
const STAYS_WAITING: Duration = Duration::from_millis(1000);

/// AC-3 (REQ-5): with slots 0 and 1 held and the top slot 2 free, a lane caller whose range is
/// the whole `--max 3` waits; the top slot is the landing's, and the lane never opens it. A
/// caller named `leader` is a lane here too: only the registered leader's `check affected
/// --full` and the landing's check queue as the landing. When slot 1 frees, the lane takes it.
#[test]
fn share_ac3_a_lane_waits_although_only_the_top_slot_is_free() {
    for name in ["lane", "leader"] {
        let d = slots_with(3);
        let m = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let mut held = vec![hold_slot(d.path(), 0), hold_slot(d.path(), 1)];
        let out = marker(m.path(), "out");
        let ran = marker(m.path(), "ran");
        let caller = acquire(
            d.path(),
            home.path(),
            Some("3"),
            name,
            &format!("touch '{}'", ran.display()),
            &out,
        );
        wait_within(AT_ONCE, "the caller never waited", || {
            text(&out).contains("heavy-slot: waiting")
        });
        std::thread::sleep(STAYS_WAITING);
        assert!(!ran.exists(), "{name}: ran on the reserved slot");
        assert!(
            !d.path().join("slot-2").exists(),
            "{name}: the reserved slot was opened by a lane"
        );
        // Slot 1 frees; the lane takes it and still leaves slot 2 alone.
        drop(held.pop());
        let o = caller.finish();
        assert!(o.status.success(), "{name}: {o:?}");
        assert!(
            stderr(&o).contains(&format!("slot 1 taken by {name}")),
            "{name}: {}",
            stderr(&o)
        );
        assert!(ran.exists(), "{name}: the command did not run");
        assert!(!d.path().join("slot-2").exists(), "{name}: slot 2 appeared");
        drop(held);
    }
}

/// AC-3 (REQ-5): on a three-slot machine two lane callers fill slots 1 and 0, a third waits
/// (slot 2 is free and stays the landing's), and it starts on slot 1 once the first lane ends.
#[test]
fn share_ac3_two_lanes_fill_the_slots_below_the_top_one_and_a_third_waits() {
    let d = slots_with(3);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let (ready_a, ready_b) = (marker(m.path(), "ready-a"), marker(m.path(), "ready-b"));
    let a = acquire(
        d.path(),
        home.path(),
        None,
        "a",
        &format!("touch '{}'; sleep 120", ready_a.display()),
        &marker(m.path(), "a-out"),
    );
    wait_within(AT_ONCE, "lane a never started", || ready_a.exists());
    let b = acquire(
        d.path(),
        home.path(),
        None,
        "b",
        &format!("touch '{}'; sleep 120", ready_b.display()),
        &marker(m.path(), "b-out"),
    );
    wait_within(AT_ONCE, "lane b never started", || ready_b.exists());
    let (ran, out_c) = (marker(m.path(), "ran"), marker(m.path(), "c-out"));
    let c = acquire(
        d.path(),
        home.path(),
        None,
        "c",
        &format!("touch '{}'", ran.display()),
        &out_c,
    );
    wait_within(AT_ONCE, "lane c never waited", || {
        text(&out_c).contains("heavy-slot: waiting")
    });
    std::thread::sleep(STAYS_WAITING);
    assert!(!ran.exists(), "a third lane ran on the reserved slot");
    let held = status(d.path(), home.path())["held"].clone();
    let mut slots: Vec<u64> = held
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["slot"].as_u64().unwrap())
        .collect();
    slots.sort_unstable();
    assert_eq!(slots, vec![0, 1], "{held}");
    // Lane a took the highest slot it was offered, 1; ending it frees that slot for lane c.
    drop(a);
    wait_within(AT_ONCE, "lane c did not start on the freed slot", || {
        ran.exists()
    });
    let o = c.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(stderr(&o).contains("slot 1 taken by c"), "{}", stderr(&o));
    drop(b);
}

/// AC-3 (REQ-5): a two-slot machine keeps its top slot too, so one lane runs at a time (slot 0)
/// and a second lane waits with slot 1 free.
#[test]
fn share_ac3_with_two_slots_a_lane_gets_slot_zero_and_the_next_lane_waits() {
    let d = slots_with(2);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ready = marker(m.path(), "ready");
    let a = acquire(
        d.path(),
        home.path(),
        None,
        "a",
        &format!("touch '{}'; sleep 120", ready.display()),
        &marker(m.path(), "a-out"),
    );
    wait_within(AT_ONCE, "lane a never started", || ready.exists());
    let held = status(d.path(), home.path())["held"].clone();
    assert_eq!(held.as_array().unwrap().len(), 1, "{held}");
    assert_eq!(held[0]["slot"], 0, "{held}");
    let (ran, out_b) = (marker(m.path(), "ran"), marker(m.path(), "b-out"));
    let b = acquire(
        d.path(),
        home.path(),
        None,
        "b",
        &format!("touch '{}'", ran.display()),
        &out_b,
    );
    wait_within(AT_ONCE, "lane b never waited", || {
        text(&out_b).contains("heavy-slot: waiting")
    });
    std::thread::sleep(STAYS_WAITING);
    assert!(!ran.exists(), "a second lane ran on the reserved slot");
    assert!(!d.path().join("slot-1").exists(), "slot 1 was opened");
    drop(a);
    wait_within(AT_ONCE, "lane b did not start on slot 0", || ran.exists());
    let o = b.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(stderr(&o).contains("slot 0 taken by b"), "{}", stderr(&o));
}

/// AC-3 (REQ-5, last words): with one slot on the machine nothing is reserved; the lane takes
/// slot 0 at once.
#[test]
fn share_ac3_with_one_slot_nothing_is_reserved() {
    let d = slots_with(1);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let o = acquire(
        d.path(),
        home.path(),
        None,
        "solo",
        "true",
        &marker(m.path(), "out"),
    )
    .finish();
    assert!(o.status.success(), "{o:?}");
    assert!(
        stderr(&o).contains("slot 0 taken by solo"),
        "{}",
        stderr(&o)
    );
}

/// A throwaway repository with one commit at `<parent>/<name>`: `git init` comes first and its
/// result is checked before anything else runs. Returns the real path of the repository.
fn make_repo(parent: &Path, name: &str) -> PathBuf {
    let repo = parent.join(name);
    fs::create_dir_all(&repo).unwrap();
    crate::common::git::git_in(&repo, &["init", "-q"]);
    assert!(
        repo.join(".git").exists(),
        "git init made no .git in {}",
        repo.display()
    );
    crate::common::git::git_in(&repo, &["commit", "-q", "--allow-empty", "-m", "first"]);
    fs::canonicalize(&repo).unwrap()
}

/// A folder in which git finds no repository. A temporary folder normally has none above it; when
/// the temporary root lies inside a repository (a scratch folder under a worktree), a gitfile that
/// leads nowhere makes git refuse in this folder instead of looking further up. Either way the
/// folder is checked with git itself before it is returned.
fn folder_without_repo(parent: &Path) -> PathBuf {
    let dir = parent.join("no-repo");
    fs::create_dir_all(&dir).unwrap();
    let finds = |d: &Path| crate::common::git::git_raw(d, &["rev-parse", "--git-dir"]).success;
    if finds(&dir) {
        fs::write(dir.join(".git"), "gitdir: ./missing\n").unwrap();
    }
    assert!(
        !finds(&dir),
        "git still finds a repository at {}",
        dir.display()
    );
    fs::canonicalize(&dir).unwrap()
}

/// The command a holder runs: it marks that it started, then stays until the test ends it.
fn hold_script(ready: &Path) -> String {
    format!("touch '{}'; sleep 120", ready.display())
}

/// A held run of `name` started from `cwd` with `flags`, and the wait until it runs.
fn start_holder(
    dir: &Path,
    home: &Path,
    flags: &[&str],
    cwd: &Path,
    name: &str,
    scratch: &Path,
) -> Spawned {
    let ready = marker(scratch, &format!("ready-{name}"));
    let holder = acquire_with(
        dir,
        home,
        flags,
        Some(cwd),
        name,
        &hold_script(&ready),
        &marker(scratch, &format!("out-{name}")),
    );
    wait_within(AT_ONCE, &format!("the run {name} never started"), || {
        ready.exists()
    });
    holder
}

/// The `held` entry of `status` for the run named `name`.
fn held_named(dir: &Path, home: &Path, name: &str) -> Value {
    let held = status(dir, home)["held"].clone();
    held.as_array()
        .unwrap()
        .iter()
        .find(|h| h["name"] == name)
        .cloned()
        .unwrap_or_else(|| panic!("no held run named {name}: {held}"))
}

/// AC-4 (REQ-7, REQ-8): `status` names, per held run, the project key of a run started inside a
/// git repository (from a subfolder of it too), and `null` for a run started where git finds no
/// repository. The expected key is what the product makes of the repository's real path.
#[test]
fn share_ac4_status_names_the_project_of_a_run_in_a_repository_and_null_outside() {
    let d = slots_with(4);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo = make_repo(m.path(), "keyed-project");
    let inside_dir = repo.join("src");
    fs::create_dir_all(&inside_dir).unwrap();
    let bare = folder_without_repo(m.path());
    let key = moai_cli::heavy_slot::project_key_of(&repo);
    assert!(key.starts_with("keyed-project-"), "{key}");
    let inside = start_holder(d.path(), home.path(), &[], &inside_dir, "inside", m.path());
    let outside = start_holder(d.path(), home.path(), &[], &bare, "outside", m.path());
    assert_eq!(
        held_named(d.path(), home.path(), "inside")["project"],
        json!(key)
    );
    let out = held_named(d.path(), home.path(), "outside");
    assert!(out["project"].is_null(), "{out}");
    assert!(
        out.as_object().unwrap().contains_key("project"),
        "the key is there, as null: {out}"
    );
    drop((inside, outside));
}

/// AC-4 (REQ-7, D-8): every worktree of one repository, and every folder inside it, gives the
/// key of the main checkout, so a linked worktree counts with the project it belongs to.
#[test]
fn share_ac4_a_linked_worktree_has_the_key_of_its_main_checkout() {
    let d = slots_with(4);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo = make_repo(m.path(), "main-checkout");
    let linked = m.path().join("linked-tree");
    crate::common::git::git_in(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            linked.to_str().unwrap(),
        ],
    );
    assert!(
        linked.join(".git").exists(),
        "git worktree add made no tree"
    );
    let linked = fs::canonicalize(&linked).unwrap();
    let key = moai_cli::heavy_slot::project_key_of(&repo);
    let from_linked = start_holder(d.path(), home.path(), &[], &linked, "linked", m.path());
    let from_main = start_holder(d.path(), home.path(), &[], &repo, "main", m.path());
    for name in ["linked", "main"] {
        assert_eq!(
            held_named(d.path(), home.path(), name)["project"],
            json!(key),
            "{name}"
        );
    }
    drop((from_linked, from_main));
}

/// AC-4 (REQ-13): `status` reports the machine's slot count, the slot kept for the landing (the
/// top one from two slots up, else `null`) and the project cap (half of the count, rounded up),
/// for the count of `limits.json`; without a file the default count; `null` for all three when
/// the file cannot be used. Every key `status` had is still there.
#[test]
fn share_ac4_status_reports_the_machine_count_the_reserved_slot_and_the_project_cap() {
    let home = tempfile::tempdir().unwrap();
    for (max, reserved, cap) in [
        (1usize, None::<usize>, 1usize),
        (2, Some(1), 1),
        (3, Some(2), 2),
        (5, Some(4), 3),
    ] {
        let d = slots_with(max);
        let s = status(d.path(), home.path());
        assert_eq!(s["machine_max"], json!(max), "max {max}: {s}");
        assert_eq!(s["reserved_slot"], json!(reserved), "max {max}: {s}");
        assert_eq!(s["project_cap"], json!(cap), "max {max}: {s}");
    }
    // No limits file: the default count (3), whose top slot is 2 and whose cap is 2.
    let d = tempfile::tempdir().unwrap();
    let s = status(d.path(), home.path());
    assert_eq!(
        s["machine_max"],
        json!(moai_cli::heavy_slot::DEFAULT_MAX),
        "{s}"
    );
    assert_eq!(s["reserved_slot"], json!(2), "{s}");
    assert_eq!(s["project_cap"], json!(2), "{s}");
    // A limits file `acquire` would refuse: the three values are `null`, like the jobs cap.
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), r#"{"bogus":1}"#).unwrap();
    let s = status(d.path(), home.path());
    for key in ["machine_max", "reserved_slot", "project_cap"] {
        assert!(s.as_object().unwrap().contains_key(key), "{key}: {s}");
        assert!(s[key].is_null(), "{key}: {s}");
    }
    // Nothing `status` had before is gone.
    for key in [
        "folder",
        "heavy_runs",
        "held",
        "warnings",
        "refused",
        "build_jobs_cap",
        "cpu_free_pct",
        "cpu_cores",
        "min_cpu_free_pct",
        "stale_waiting",
        "machine",
        "writes",
    ] {
        assert!(s.as_object().unwrap().contains_key(key), "{key}: {s}");
    }
    assert_eq!(s["writes"], json!(false), "{s}");
}

/// Every entry below `dir` (folders too) with its bytes and modification time, in path order.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>, std::time::SystemTime)>) {
        let mut paths: Vec<PathBuf> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        paths.sort();
        for p in paths {
            let meta = fs::symlink_metadata(&p).unwrap();
            let bytes = if meta.is_dir() {
                Vec::new()
            } else {
                fs::read(&p).unwrap()
            };
            out.push((p.clone(), bytes, meta.modified().unwrap()));
            if meta.is_dir() {
                walk(&p, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out
}

/// AC-8 (REQ-13): `status` reads the project key from the slot record and the machine values
/// from `limits.json` and writes nothing: the folder's names, bytes and modification times are
/// the same after it, with a held record that names a project and a live waiting file.
#[test]
fn share_ac8_status_reports_the_recorded_project_and_leaves_the_folder_as_it_was() {
    let d = slots_with(3);
    let home = tempfile::tempdir().unwrap();
    let record = json!({
        "name": "lane",
        "command": ["a"],
        "pid": std::process::id(),
        "started_unix": 5,
        "slot": 1,
        "project": "recorded-0123456789ab",
    });
    fs::write(d.path().join("slot-1"), format!("{record}\n")).unwrap();
    let _slot = hold_slot(d.path(), 1);
    let _waiter = live_waiter(d.path(), 1, 2);
    let before = snapshot(d.path());
    let s = status(d.path(), home.path());
    let again = status(d.path(), home.path());
    assert_eq!(
        before,
        snapshot(d.path()),
        "status changed something in the slot folder"
    );
    for v in [&s, &again] {
        assert_eq!(
            v["held"][0]["project"],
            json!("recorded-0123456789ab"),
            "{v}"
        );
        assert_eq!(v["held"][0]["name"], json!("lane"), "{v}");
        assert_eq!(v["machine_max"], json!(3), "{v}");
        assert_eq!(v["writes"], json!(false), "{v}");
    }
}

/// The record `name` wrote into the slot folder `dir`, once it can be read whole (a holder
/// rewrites it when it adds the process group, so a read may catch it empty).
fn wait_for_record(dir: &Path, name: &str, slots: usize) -> Value {
    let mut found = None;
    wait_within(AT_ONCE, &format!("no readable record of {name}"), || {
        found = (0..slots).find_map(|i| {
            let v: Value = serde_json::from_str(&text(&dir.join(format!("slot-{i}")))).ok()?;
            (v["name"] == name).then_some(v)
        });
        found.is_some()
    });
    found.unwrap()
}

/// AC-8 (REQ-7, REQ-8, REQ-14): the slot record of a run started inside a repository carries the
/// project key; the one of a run started where git finds no repository has no `project` key at
/// all; and both keep exactly the keys a record had before (`pgid` joins once the command runs).
#[test]
fn share_ac8_the_slot_record_carries_the_project_key_only_for_a_run_in_a_repository() {
    let d = slots_with(4);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo = make_repo(m.path(), "recorded-project");
    let bare = folder_without_repo(m.path());
    let key = moai_cli::heavy_slot::project_key_of(&repo);
    let inside = start_holder(d.path(), home.path(), &[], &repo, "inside", m.path());
    let outside = start_holder(d.path(), home.path(), &[], &bare, "outside", m.path());
    let with = wait_for_record(d.path(), "inside", 4);
    let without = wait_for_record(d.path(), "outside", 4);
    assert_eq!(with["project"], json!(key), "{with}");
    assert!(
        !without.as_object().unwrap().contains_key("project"),
        "a run without a key records none: {without}"
    );
    let base = [
        "command",
        "kind",
        "name",
        "pid",
        "slot",
        "started_unix",
        "wait_secs",
    ];
    for (rec, extra) in [(&with, "project"), (&without, "pgid")] {
        let keys = rec.as_object().unwrap();
        for k in base {
            assert!(keys.contains_key(k), "{k} is missing: {rec}");
        }
        // SPEC-20261218-batch-slot-idle-release REQ-4: a held record states its phase.
        assert_eq!(keys.get("phase"), Some(&json!("checking")), "{rec}");
        for k in keys.keys() {
            assert!(
                base.contains(&k.as_str()) || k == "pgid" || k == "phase" || k == extra,
                "new key {k}: {rec}"
            );
        }
    }
    drop((inside, outside));
}

/// A waiting file that names a live waiter: `<ns>-<pid>-<max>`, its lock held by this test until
/// the returned file is dropped, empty as a waiter of an older build leaves it.
fn live_waiter(dir: &Path, ns: u64, max: usize) -> fs::File {
    let waiting = dir.join("waiting");
    fs::create_dir_all(&waiting).unwrap();
    let path = waiting.join(format!("{ns:020}-{}-{max}", std::process::id()));
    let f = fs::File::create(path).unwrap();
    f.lock().unwrap();
    f
}

/// AC-8 (REQ-7, REQ-8, REQ-14): a caller that has to wait leaves a waiting file that keeps its
/// name (`<20 digits>-<pid>-<end of its range>`) and holds one JSON note: the project key (an
/// empty text without one) and `landing`, false for a lane. The product's own reader gives the
/// same project back.
#[test]
fn share_ac8_a_waiting_file_carries_the_project_and_the_landing_flag() {
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo = make_repo(m.path(), "waiting-project");
    let bare = folder_without_repo(m.path());
    let key = moai_cli::heavy_slot::project_key_of(&repo);
    for (label, cwd, project) in [
        ("inside", &repo, Some(key.as_str())),
        ("outside", &bare, None),
    ] {
        // Two slots: the lane's range is slot 0 alone, held by this test, so the caller waits.
        let d = slots_with(2);
        let _slot0 = hold_slot(d.path(), 0);
        let out = marker(m.path(), &format!("{label}-wait-out"));
        let caller = acquire_with(
            d.path(),
            home.path(),
            &[],
            Some(cwd.as_path()),
            label,
            "true",
            &out,
        );
        wait_within(AT_ONCE, &format!("{label} never waited"), || {
            text(&out).contains("heavy-slot: waiting")
        });
        let names: Vec<String> = fs::read_dir(d.path().join("waiting"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 1, "{label}: {names:?}");
        let parts: Vec<&str> = names[0].split('-').collect();
        assert_eq!(
            parts.len(),
            3,
            "{label}: the name keeps its three parts: {names:?}"
        );
        assert_eq!(parts[0].len(), 20, "{label}: {names:?}");
        assert!(parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())));
        assert_eq!(
            parts[2], "1",
            "{label}: the end of the lane's range: {names:?}"
        );
        let content = text(&d.path().join("waiting").join(&names[0]));
        let note: Value = serde_json::from_str(&content)
            .unwrap_or_else(|e| panic!("{label}: the waiting file is no JSON ({e}): {content:?}"));
        assert_eq!(
            note["project"],
            json!(project.unwrap_or("")),
            "{label}: {note}"
        );
        assert_eq!(note["landing"], json!(false), "{label}: {note}");
        assert_eq!(
            moai_cli::heavy_slot::parse_queue_note(content.as_bytes()),
            moai_cli::heavy_slot::QueueNote {
                project: project.map(str::to_string),
                landing: false,
            },
            "{label}"
        );
        drop(caller);
    }
}

/// Coverage of the `--short` folder (REQ-14, D-5): it keeps no slot back for the landing, so a
/// short run takes the slot a lane's range of the main folder leaves out. Slot 0 is held in both
/// folders of a two-slot machine; a lane in the main folder has only slot 0 in its range and
/// waits, the `--short` caller takes slot 1 of its own folder at once.
#[test]
fn share_ac5_short_a_short_run_takes_the_slot_a_lane_cannot_in_the_main_folder() {
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let main = m.path().join("slots");
    let short = m.path().join("slots-short");
    fs::create_dir_all(&main).unwrap();
    fs::create_dir_all(&short).unwrap();
    fs::write(main.join("limits.json"), r#"{"max":2}"#).unwrap();
    let _main0 = hold_slot(&main, 0);
    let _short0 = hold_slot(&short, 0);
    let (ran_lane, out_lane) = (marker(m.path(), "ran-lane"), marker(m.path(), "lane-out"));
    let lane = acquire_with(
        &main,
        home.path(),
        &["--max", "2"],
        None,
        "lane",
        &format!("touch '{}'", ran_lane.display()),
        &out_lane,
    );
    wait_within(AT_ONCE, "the lane never waited", || {
        text(&out_lane).contains("heavy-slot: waiting")
    });
    std::thread::sleep(STAYS_WAITING);
    assert!(!ran_lane.exists(), "the lane ran on the landing's slot");
    let (ran_short, out_short) = (marker(m.path(), "ran-short"), marker(m.path(), "short-out"));
    let o = acquire_with(
        &main,
        home.path(),
        &["--short", "--max", "2"],
        None,
        "shorty",
        &format!("touch '{}'", ran_short.display()),
        &out_short,
    )
    .finish();
    assert!(o.status.success(), "{o:?}");
    assert!(
        stderr(&o).contains("slot 1 taken by shorty"),
        "the short folder keeps nothing back: {}",
        stderr(&o)
    );
    assert!(ran_short.exists(), "the short run did not run");
    assert!(!ran_lane.exists(), "the lane started in the meantime");
    drop(lane);
}

/// Coverage of the folder width (REQ-3, REQ-5): a lane with `--max 1` on a three-slot machine
/// still looks at the whole folder, so an earlier live waiter whose range reaches the top slot
/// (a landing) is given that slot and not the lane's own slot 0. With a width cut to the lane's
/// `--max` the earlier waiter would be given slot 0 and the lane would wait.
#[test]
fn share_ac5_width_a_narrow_caller_leaves_the_top_slot_to_an_earlier_landing_waiter() {
    let d = slots_with(3);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let landing = live_waiter(d.path(), 1, 3);
    let (ran, out) = (marker(m.path(), "ran"), marker(m.path(), "out"));
    let narrow = acquire(
        d.path(),
        home.path(),
        Some("1"),
        "narrow",
        &format!("touch '{}'", ran.display()),
        &out,
    );
    wait_within(
        AT_ONCE,
        "the narrow caller waited although the earlier waiter takes the top slot",
        || ran.exists(),
    );
    let o = narrow.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(
        stderr(&o).contains("slot 0 taken by narrow"),
        "{}",
        stderr(&o)
    );
    drop(landing);
}

// ---- AC-4 (REQ-9, REQ-10) and AC-5 (REQ-11): the project cap ---------------------------------

/// A held run whose slot ends when the file `release` exists (or after two minutes, so a run
/// the test leaves behind ends by itself): started from `cwd`, returned once it runs.
fn start_releasable(
    dir: &Path,
    home: &Path,
    cwd: &Path,
    name: &str,
    scratch: &Path,
    release: &Path,
) -> Spawned {
    let ready = marker(scratch, &format!("ready-{name}"));
    let script = format!(
        "touch '{}'; i=0; while [ ! -e '{}' ] && [ $i -lt 2400 ]; do sleep 0.05; i=$((i+1)); done",
        ready.display(),
        release.display()
    );
    let holder = acquire_with(
        dir,
        home,
        &[],
        Some(cwd),
        name,
        &script,
        &marker(scratch, &format!("out-{name}")),
    );
    wait_within(AT_ONCE, &format!("the run {name} never started"), || {
        ready.exists()
    });
    holder
}

/// Slot `i` of `dir` held by this test with a record the way a wrapper writes it: the holder's
/// `pid` and the `project` key it names.
fn plant_held(dir: &Path, i: usize, pid: i64, project: &str) -> fs::File {
    let record = json!({
        "name": format!("planted-{i}"),
        "command": ["x"],
        "pid": pid,
        "started_unix": 5,
        "slot": i,
        "project": project,
    });
    fs::write(dir.join(format!("slot-{i}")), format!("{record}\n")).unwrap();
    hold_slot(dir, i)
}

/// [`live_waiter`] with a note in the waiting file, as a waiter of this build writes it.
fn live_waiter_with(dir: &Path, ns: u64, max: usize, note: &str) -> fs::File {
    let waiting = dir.join("waiting");
    fs::create_dir_all(&waiting).unwrap();
    let path = waiting.join(format!("{ns:020}-{}-{max}", std::process::id()));
    fs::write(&path, note).unwrap();
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    f.lock().unwrap();
    f
}

/// A pid that was alive a moment ago and has been reaped.
fn dead_pid() -> i64 {
    let mut child = Command::new("true").spawn().unwrap();
    let pid = i64::from(child.id());
    child.wait().unwrap();
    pid
}

/// A live process that is no ancestor of the callers a test starts: the holder a planted slot
/// record names. The test process's own pid would not do, since every caller it starts is its
/// descendant and the process-tree rule hands such a caller the slot at once. Ended on drop.
struct Stranger(std::process::Child);

impl Stranger {
    fn start() -> Self {
        let child = Command::new("sleep")
            .arg("600")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Stranger(child)
    }

    fn pid(&self) -> i64 {
        i64::from(self.0.id())
    }
}

impl Drop for Stranger {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The names of the slots in `held` (the `held` array of `status`), sorted.
fn held_slots(held: &Value) -> Vec<u64> {
    let mut slots: Vec<u64> = held
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["slot"].as_u64().unwrap())
        .collect();
    slots.sort_unstable();
    slots
}

/// AC-4 (REQ-9): on a five-slot machine the project cap is 3 and a lane may use slots 0 to 3.
/// Three runs of one project hold slots 3, 2 and 1; a fourth run of the same project waits,
/// although slot 0 is free and inside its range, and says that the project cap holds it. When one
/// of the three ends the fourth starts.
#[test]
fn share_ac4_a_fourth_run_of_one_project_waits_until_one_of_its_runs_ends() {
    let d = slots_with(5);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo = make_repo(m.path(), "capped-project");
    let key = moai_cli::heavy_slot::project_key_of(&repo);
    assert_eq!(moai_cli::heavy_slot::project_cap(5), 3);
    let release = |name: &str| marker(m.path(), &format!("release-{name}"));
    let mut holders = Vec::new();
    for name in ["a1", "a2", "a3"] {
        holders.push(start_releasable(
            d.path(),
            home.path(),
            &repo,
            name,
            m.path(),
            &release(name),
        ));
        // The record names the project before the next run looks at the folder.
        wait_for_record(d.path(), name, 5);
        assert_eq!(
            held_named(d.path(), home.path(), name)["project"],
            json!(key),
            "{name}"
        );
    }
    let (ran, out) = (marker(m.path(), "ran-a4"), marker(m.path(), "out-a4"));
    let fourth = acquire_with(
        d.path(),
        home.path(),
        &[],
        Some(&repo),
        "a4",
        &format!("touch '{}'", ran.display()),
        &out,
    );
    wait_within(AT_ONCE, "the fourth run never waited", || {
        text(&out).contains("heavy-slot: waiting")
    });
    std::thread::sleep(STAYS_WAITING);
    assert!(
        !ran.exists(),
        "a fourth run of one project ran at the cap: {}",
        text(&out)
    );
    assert!(
        text(&out).contains("project cap"),
        "the wait does not name the project cap: {}",
        text(&out)
    );
    let held = status(d.path(), home.path())["held"].clone();
    assert_eq!(held_slots(&held), vec![1, 2, 3], "{held}");
    // One of the three ends: the project is below the cap and the fourth run starts.
    fs::write(release("a1"), "").unwrap();
    wait_within(
        AT_ONCE,
        "the fourth run did not start after a run of its project ended",
        || ran.exists(),
    );
    let o = fourth.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(stderr(&o).contains("taken by a4"), "{}", stderr(&o));
    drop(holders);
}

/// AC-4 (REQ-9): a project at its cap does not hold back another project: with three runs of one
/// project holding slots 3, 2 and 1, a run of another project starts at once on slot 0.
#[test]
fn share_ac4_a_run_of_another_project_starts_at_once_while_a_project_is_at_its_cap() {
    let d = slots_with(5);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo_a = make_repo(m.path(), "project-a");
    let repo_b = make_repo(m.path(), "project-b");
    let key_b = moai_cli::heavy_slot::project_key_of(&repo_b);
    let mut holders = Vec::new();
    for name in ["a1", "a2", "a3"] {
        holders.push(start_holder(
            d.path(),
            home.path(),
            &[],
            &repo_a,
            name,
            m.path(),
        ));
        wait_for_record(d.path(), name, 5);
    }
    // The run of the other project: `start_holder` fails the case when it does not start in time.
    holders.push(start_holder(
        d.path(),
        home.path(),
        &[],
        &repo_b,
        "b1",
        m.path(),
    ));
    let b = held_named(d.path(), home.path(), "b1");
    assert_eq!(b["project"], json!(key_b), "{b}");
    assert_eq!(b["slot"], json!(0), "{b}");
    let held = status(d.path(), home.path())["held"].clone();
    assert_eq!(held_slots(&held), vec![0, 1, 2, 3], "{held}");
    drop(holders);
}

/// AC-4 (REQ-8): a run started where git finds no repository has no project key, so it is
/// neither counted nor capped. Four such runs fill the four lane slots of a five-slot machine
/// (the cap of one project is 3), and with three runs of one project holding slots a keyless run
/// starts at once beside them.
#[test]
fn share_ac4_a_run_outside_any_repository_is_neither_counted_nor_capped() {
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let bare = folder_without_repo(m.path());
    {
        let d = slots_with(5);
        let mut holders = Vec::new();
        for name in ["k1", "k2", "k3", "k4"] {
            // A fourth keyless run that was capped would never start, and the case would fail here.
            holders.push(start_holder(
                d.path(),
                home.path(),
                &[],
                &bare,
                name,
                m.path(),
            ));
        }
        let held = status(d.path(), home.path())["held"].clone();
        assert_eq!(held_slots(&held), vec![0, 1, 2, 3], "{held}");
        drop(holders);
    }
    let d = slots_with(5);
    let repo = make_repo(m.path(), "counted-project");
    let mut holders = Vec::new();
    for name in ["a1", "a2", "a3"] {
        holders.push(start_holder(
            d.path(),
            home.path(),
            &[],
            &repo,
            name,
            m.path(),
        ));
        wait_for_record(d.path(), name, 5);
    }
    holders.push(start_holder(
        d.path(),
        home.path(),
        &[],
        &bare,
        "keyless",
        m.path(),
    ));
    let k = held_named(d.path(), home.path(), "keyless");
    assert!(k["project"].is_null(), "{k}");
    drop(holders);
}

/// AC-4 (REQ-9): only the runs that hold a slot now count. Three held slots whose records name
/// the project but whose recorded holder is dead leave the project at 0, so its caller starts at
/// once; the same three with a live holder put it at the cap, so its caller waits and says so, and
/// starts when one of the three slots is let go although that slot's record still names the project.
#[test]
fn share_ac4_a_dead_holder_or_a_slot_let_go_does_not_count_toward_the_cap() {
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo = make_repo(m.path(), "counted-project");
    let key = moai_cli::heavy_slot::project_key_of(&repo);
    // Dead holders: nothing counts.
    {
        let d = slots_with(5);
        let dead = dead_pid();
        let _held: Vec<fs::File> = (0..3)
            .map(|i| plant_held(d.path(), i, dead, &key))
            .collect();
        let o = acquire_with(
            d.path(),
            home.path(),
            &[],
            Some(&repo),
            "caller",
            "true",
            &marker(m.path(), "dead-out"),
        )
        .finish();
        assert!(o.status.success(), "{o:?}");
        assert!(
            stderr(&o).contains("slot 3 taken by caller"),
            "{}",
            stderr(&o)
        );
    }
    // Live holders: the project is at the cap until one slot is let go.
    let d = slots_with(5);
    let stranger = Stranger::start();
    let me = stranger.pid();
    let mut held: Vec<fs::File> = (0..3).map(|i| plant_held(d.path(), i, me, &key)).collect();
    let (ran, out) = (marker(m.path(), "ran-live"), marker(m.path(), "live-out"));
    let caller = acquire_with(
        d.path(),
        home.path(),
        &[],
        Some(&repo),
        "caller",
        &format!("touch '{}'", ran.display()),
        &out,
    );
    wait_within(AT_ONCE, "the caller never waited", || {
        text(&out).contains("heavy-slot: waiting")
    });
    std::thread::sleep(STAYS_WAITING);
    assert!(!ran.exists(), "the caller ran at the cap: {}", text(&out));
    assert!(text(&out).contains("project cap"), "{}", text(&out));
    drop(held.pop());
    let o = caller.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(ran.exists(), "the command did not run");
    assert!(stderr(&o).contains("taken by caller"), "{}", stderr(&o));
    drop(held);
}

/// The scene of the two fairness cases: a five-slot machine whose slots 0, 1 and 2 are held by
/// live runs of project A (the cap is 3, so A is at it), slot 3 free for a lane, slot 4 the
/// landing's. An earlier live waiter of A, with `note` as its waiting file's content, sits ahead
/// of the caller from another repository.
struct Fairness {
    d: tempfile::TempDir,
    m: tempfile::TempDir,
    home: tempfile::TempDir,
    _held: Vec<fs::File>,
    _stranger: Stranger,
    waiter: fs::File,
    caller: Spawned,
    ran: PathBuf,
    out: PathBuf,
}

fn fairness(note: &str) -> Fairness {
    let d = slots_with(5);
    let m = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let key_a = "project-a-0123456789ab";
    let stranger = Stranger::start();
    let me = stranger.pid();
    let held: Vec<fs::File> = (0..3).map(|i| plant_held(d.path(), i, me, key_a)).collect();
    // Stamp 1 sorts ahead of every real waiting file; the range ends at 4, so the waiter can
    // use slot 3 as a lane.
    let waiter = live_waiter_with(d.path(), 1, 4, note);
    let repo_b = make_repo(m.path(), "project-b");
    let (ran, out) = (marker(m.path(), "ran-b"), marker(m.path(), "out-b"));
    let caller = acquire_with(
        d.path(),
        home.path(),
        &[],
        Some(&repo_b),
        "caller-b",
        &format!("touch '{}'", ran.display()),
        &out,
    );
    Fairness {
        d,
        m,
        home,
        _held: held,
        _stranger: stranger,
        waiter,
        caller,
        ran,
        out,
    }
}

/// AC-5 (REQ-11): an earlier waiter of project A, held back by A's cap, does not keep the free
/// slot from a later caller of project B: the caller starts at once on slot 3.
#[test]
fn share_ac5_an_earlier_waiter_held_by_its_project_cap_does_not_block_another_project() {
    let note = moai_cli::heavy_slot::queue_note(Some("project-a-0123456789ab"), false);
    let f = fairness(&note);
    wait_within(
        AT_ONCE,
        "the caller of another project waited for an earlier waiter that its project cap holds back",
        || f.ran.exists(),
    );
    let o = f.caller.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(
        stderr(&o).contains("slot 3 taken by caller-b"),
        "{}",
        stderr(&o)
    );
    assert!(!text(&f.out).contains("project cap"), "{}", text(&f.out));
    drop((f.waiter, f.d, f.m, f.home));
}

/// AC-5 (REQ-11), the other direction: an earlier waiter whose waiting file says nothing (an older
/// build, no key) is not held back by any cap, so it keeps its place ahead of the later caller and
/// the free slot is its own; the caller starts only when that waiter leaves.
#[test]
fn share_ac5_an_earlier_waiter_without_a_key_keeps_its_place_before_a_later_caller() {
    let f = fairness("");
    wait_within(AT_ONCE, "the caller never waited", || {
        text(&f.out).contains("heavy-slot: waiting")
    });
    std::thread::sleep(STAYS_WAITING);
    assert!(
        !f.ran.exists(),
        "the caller passed an earlier waiter that nothing holds back: {}",
        text(&f.out)
    );
    // The waiter leaves; the free slot is the caller's.
    drop(f.waiter);
    wait_within(
        AT_ONCE,
        "the caller did not start after the earlier waiter left",
        || f.ran.exists(),
    );
    let o = f.caller.finish();
    assert!(o.status.success(), "{o:?}");
    assert!(
        stderr(&o).contains("slot 3 taken by caller-b"),
        "{}",
        stderr(&o)
    );
    drop((f.d, f.m, f.home));
}
