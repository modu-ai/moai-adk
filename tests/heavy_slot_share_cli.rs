//! SPEC-20261206-slot-share (AC-1, AC-2): the number of heavy runs at once is the machine value of
//! the slot folder's `limits.json` and nothing else, and a slot is taken from the highest number
//! of the caller's range down, so a caller with a narrow `--max` keeps its low slots beside a
//! wide caller. Every case uses its own temporary slot folder and a temporary HOME; the machine's
//! disk and memory are injected (`MOAI_TEST_MACHINE`); waits are bounded.
#![cfg(unix)]
mod common;

use serde_json::Value;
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
    let mut c = Command::new(EXE);
    c.env("HOME", home)
        .env("MOAI_TEST_MACHINE", ROOMY)
        .env_remove("XDG_CACHE_HOME")
        .env_remove("MOAI_HEAVY_SLOT_FD")
        .arg("heavy-slot-acquire");
    if let Some(max) = max {
        c.args(["--max", max]);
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
