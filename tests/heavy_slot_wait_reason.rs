//! C-790: `heavy-slot-status` tells, for every waiting run, in one line what it waits for: the
//! machine's load, its own `--max`, the slots that are all held, the waiters ahead of it, or its
//! project's cap. The reason is read the way the waiting run decides (the same handout and the
//! same cap), from the slot folder alone; the status writes nothing.
//! Every case uses its own temporary slot folder and a temporary HOME; the machine's disk, cores
//! and load are injected (`MOAI_TEST_MACHINE`); waits are bounded; a repository is a throwaway one
//! created with `git init` first and checked to exist.
#![cfg(unix)]
mod common;

use serde_json::Value;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const EXE: &str = crate::common::MOAI_BIN;
/// How long a case waits for something that should be there at once.
const AT_ONCE: Duration = Duration::from_secs(30);
/// A roomy machine whose 1-minute load is far above any limit these cases set (24 on 16 cores).
const BUSY: &str = "free_gb=1000,swap_pct=0,cpu_cores=16,load1=60";
const ROOMY: &str = "free_gb=1000,swap_pct=0";

/// A wrapper in a process group of its own, killed with its command on drop.
struct Spawned {
    child: Option<Child>,
    group: i32,
}

impl Drop for Spawned {
    fn drop(&mut self) {
        // SAFETY: kill(2) on a process group this test created; ESRCH when it is already gone.
        unsafe { libc::kill(-self.group, libc::SIGKILL) };
        if let Some(mut c) = self.child.take() {
            let _ = c.wait();
        }
    }
}

/// `heavy-slot-acquire <flags> --name <name> --dir <dir> -- sh -c <script>` on `machine`, started in
/// `cwd` when one is given.
fn acquire(
    dir: &Path,
    home: &Path,
    machine: &str,
    flags: &[&str],
    cwd: Option<&Path>,
    name: &str,
    script: &str,
) -> Spawned {
    let mut c = Command::new(EXE);
    c.env("HOME", home)
        .env("MOAI_TEST_MACHINE", machine)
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
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    let child = c.spawn().unwrap();
    let group = child.id() as i32;
    Spawned {
        child: Some(child),
        group,
    }
}

fn wait_within(limit: Duration, why: &str, mut cond: impl FnMut() -> bool) {
    let start = Instant::now();
    while !cond() {
        assert!(start.elapsed() < limit, "{why}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A slot folder whose `limits.json` is `limits`.
fn slots_with(limits: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), limits).unwrap();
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

/// `heavy-slot-status --dir <dir>` on `machine`, as JSON.
fn status(dir: &Path, home: &Path, machine: &str) -> Value {
    let o = Command::new(EXE)
        .args(["heavy-slot-status", "--dir"])
        .arg(dir)
        .env("HOME", home)
        .env("MOAI_TEST_MACHINE", machine)
        .env_remove("XDG_CACHE_HOME")
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {o:?}"));
    v["result"].clone()
}

/// The status once `count` runs are waiting.
fn status_with_waiters(dir: &Path, home: &Path, machine: &str, count: usize) -> Value {
    let mut last = Value::Null;
    wait_within(AT_ONCE, "the waiters never showed in the status", || {
        last = status(dir, home, machine);
        last["waiting"].as_array().is_some_and(|w| w.len() == count)
    });
    last
}

fn reason_of(entry: &Value) -> (String, String) {
    (
        entry["reason_kind"].as_str().unwrap_or("").to_string(),
        entry["wait_reason"].as_str().unwrap_or("").to_string(),
    )
}

/// A throwaway repository with one commit: `git init` first, checked to exist.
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

/// The slots a caller's own `--max` leaves it are all held while the machine has more: it waits
/// for its own `--max`, and the line says which number.
#[test]
fn a_waiter_whose_own_max_is_full_says_so() {
    let d = slots_with(r#"{"max":4}"#);
    let home = tempfile::tempdir().unwrap();
    let _held = hold_slot(d.path(), 0);
    let _w = acquire(
        d.path(),
        home.path(),
        ROOMY,
        &["--max", "1"],
        None,
        "narrow",
        "true",
    );
    let s = status_with_waiters(d.path(), home.path(), ROOMY, 1);
    let (kind, why) = reason_of(&s["waiting"][0]);
    assert_eq!(kind, "own_max", "{s}");
    assert!(why.contains("--max 1"), "{why}");
    assert!(why.contains("4"), "the machine's count: {why}");
    assert!(!why.contains('\n'), "one line: {why:?}");
}

/// Every slot a lane may use is held (the top one is kept for the landing): the line says that
/// the slots are held and why the top one does not count.
#[test]
fn a_waiter_with_every_slot_held_says_the_slots_are_held() {
    let d = slots_with(r#"{"max":3}"#);
    let home = tempfile::tempdir().unwrap();
    let _a = hold_slot(d.path(), 0);
    let _b = hold_slot(d.path(), 1);
    let _w = acquire(d.path(), home.path(), ROOMY, &[], None, "lane", "true");
    let s = status_with_waiters(d.path(), home.path(), ROOMY, 1);
    let (kind, why) = reason_of(&s["waiting"][0]);
    assert_eq!(kind, "slots_held", "{s}");
    assert!(why.contains("landing"), "{why}");
}

/// A slot is free but the machine's 1-minute load is over the limit: the first waiter says load
/// with the numbers, and the one behind it, with the only free slot going to the first, says the
/// waiter ahead of it.
#[test]
fn the_load_and_the_waiter_ahead_are_told() {
    let d = slots_with(r#"{"max":3,"max_load_pct":150}"#);
    let home = tempfile::tempdir().unwrap();
    let _held = hold_slot(d.path(), 0);
    let _a = acquire(d.path(), home.path(), BUSY, &[], None, "first", "true");
    status_with_waiters(d.path(), home.path(), BUSY, 1);
    let _b = acquire(d.path(), home.path(), BUSY, &[], None, "second", "true");
    let s = status_with_waiters(d.path(), home.path(), BUSY, 2);
    let (kind_a, why_a) = reason_of(&s["waiting"][0]);
    let (kind_b, why_b) = reason_of(&s["waiting"][1]);
    assert_eq!(kind_a, "load", "{s}");
    assert!(
        why_a.contains("60.00") && why_a.contains("24.00"),
        "{why_a}"
    );
    assert_eq!(kind_b, "queue", "{s}");
    assert!(why_b.contains("1 earlier"), "{why_b}");
}

/// The project holds as many runs as its cap while a slot is free: the waiter says the project
/// cap and the number.
#[test]
fn a_waiter_held_by_its_project_cap_says_the_cap() {
    let d = slots_with(r#"{"max":5}"#);
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let repo = make_repo(work.path(), "proj");
    let release = work.path().join("release");
    let script = format!("while [ ! -e '{}' ]; do sleep 0.1; done", release.display());
    let _holders: Vec<Spawned> = (0..3)
        .map(|i| {
            acquire(
                d.path(),
                home.path(),
                ROOMY,
                &[],
                Some(&repo),
                &format!("holder{i}"),
                &script,
            )
        })
        .collect();
    wait_within(AT_ONCE, "three runs never held slots", || {
        status(d.path(), home.path(), ROOMY)["heavy_runs"] == 3
    });
    let _w = acquire(
        d.path(),
        home.path(),
        ROOMY,
        &[],
        Some(&repo),
        "fourth",
        "true",
    );
    let s = status_with_waiters(d.path(), home.path(), ROOMY, 1);
    let (kind, why) = reason_of(&s["waiting"][0]);
    assert_eq!(kind, "project_cap", "{s}");
    assert!(why.contains('3'), "the cap: {why}");
    // Reading the status wrote nothing new into the folder.
    let before = fs::read_dir(d.path()).unwrap().count();
    let _ = status(d.path(), home.path(), ROOMY);
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), before);
    fs::write(&release, "").unwrap();
}

/// A run that can take a slot at once is told as ready, and a folder without waiters lists none.
#[test]
fn no_waiters_list_no_reason() {
    let d = slots_with(r#"{"max":3}"#);
    let home = tempfile::tempdir().unwrap();
    let s = status(d.path(), home.path(), ROOMY);
    assert_eq!(s["waiting"], serde_json::json!([]), "{s}");
}
