//! #2677 (AC-1, AC-2): `heavy-slot-acquire` / `heavy-slot-status` — a machine-wide limit on
//! concurrent heavy runs, the product port of the removed `tools/heavy_check_slot.py` (#2491),
//! whose cases without a Rust twin were ported here before it went. Every case
//! uses its own temporary slot folder (`--dir`, or a temporary HOME and `XDG_CACHE_HOME` for
//! the default folder); nothing under the real HOME cache is touched.
//! Waits are bounded by progress markers plus a generous hang guard, never a bare budget.
#![cfg(unix)]
mod common;

use common::CleanEnv;
use serde_json::Value;
use std::{
    fs,
    io::Read,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant},
};

const EXE: &str = crate::common::MOAI_BIN;
/// The hang guard of every wait. Wide enough for a machine at ten times its quiet load (a spawn
/// of the wrapper alone takes seconds then), and under the 300 s that the fast group of the
/// check allows a test (`.config/nextest.toml`), so a stuck wait ends as a failure that names
/// itself before nextest has to terminate the process.
const HANG: Duration = Duration::from_secs(240);
/// How long `Spawned::finish` waits for a pipe to reach its end once the wrapper has ended: a
/// process that still holds it (a command that leads a group of its own, which the group kill
/// does not reach) must not hold the test.
const PIPE_GRACE: Duration = Duration::from_secs(10);
/// The ceiling for waiting for the child's "waiting for CPU headroom" line: 20x the worst
/// measured wrapper startup (2.9 s, five sibling tests, load ~35, card C-941 note 14193),
/// below the file's HANG so the hang guard stays the outer bound, below the fast profile's
/// 300 s nextest limit so a broken gate fails under this test's own name, and below the
/// product's CPU_WAIT_CAP = 300 s so the hold cannot already be released by the cap when the
/// `!started` assertion runs.
const WAIT_LINE: Duration = Duration::from_secs(60);

/// Reads `pipe` to its end on a thread of its own; the receiver answers what was read.
fn drain(pipe: Option<impl Read + Send + 'static>) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = std::sync::mpsc::channel();
    match pipe {
        Some(mut p) => {
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                let _ = p.read_to_end(&mut bytes);
                let _ = tx.send(bytes);
            });
        }
        None => {
            let _ = tx.send(Vec::new());
        }
    }
    rx
}

/// Reads `pipe` to its end on a thread of its own and answers two receivers: the first gets
/// every completed line (`\n` boundary) as a lossy String the moment it arrives, so a caller
/// can wait for a marker while the wrapper still runs; the second gets the full bytes at the
/// end, the same payload `drain` returns. `None` yields one empty bytes send.
fn drain_with_lines(
    pipe: Option<impl Read + Send + 'static>,
) -> (
    std::sync::mpsc::Receiver<String>,
    std::sync::mpsc::Receiver<Vec<u8>>,
) {
    let (lines_tx, lines_rx) = std::sync::mpsc::channel();
    let (bytes_tx, bytes_rx) = std::sync::mpsc::channel();
    match pipe {
        Some(mut p) => {
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                let mut buf = [0u8; 8192];
                let mut start = 0;
                loop {
                    match p.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            bytes.extend_from_slice(&buf[..n]);
                            while let Some(pos) = bytes[start..].iter().position(|&b| b == b'\n') {
                                let end = start + pos;
                                let _ = lines_tx
                                    .send(String::from_utf8_lossy(&bytes[start..end]).into_owned());
                                start = end + 1;
                            }
                        }
                    }
                }
                let _ = bytes_tx.send(bytes);
            });
        }
        None => {
            let _ = bytes_tx.send(Vec::new());
        }
    }
    (lines_rx, bytes_rx)
}

/// A spawned wrapper in a process group of its own. Whatever happens to the test — a failed
/// assertion, a hang — the whole group (the wrapper and the command it started) is killed on
/// drop, so no holder loop outlives the test (an earlier run left orphans looping for hours).
struct Spawned {
    child: Option<Child>,
    group: i32,
    /// Live stdout subscription after `stdout_lines`. A `Receiver` is not `Clone`, so the
    /// caller owns the lines handle this pair came from; the lines slot parked here is a dead
    /// receiver, and `finish` reads only the bytes slot.
    stdout_tee: Option<(
        std::sync::mpsc::Receiver<String>,
        std::sync::mpsc::Receiver<Vec<u8>>,
    )>,
}

fn spawn(mut c: Command) -> Spawned {
    c.process_group(0);
    let child = c.spawn().unwrap();
    let group = child.id() as i32;
    Spawned {
        child: Some(child),
        group,
        stdout_tee: None,
    }
}

fn kill_group(group: i32) {
    // SAFETY: kill(2) on a process group this test created; ESRCH when it is already gone.
    unsafe { libc::kill(-group, libc::SIGKILL) };
}

impl Spawned {
    fn id(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }

    /// Subscribes to the child's stdout live: completed lines arrive on the returned receiver
    /// while the wrapper still runs. The tee keeps the bytes handle so `finish` still collects
    /// the full output. Tests that never call this behave exactly as before.
    fn stdout_lines(&mut self) -> std::sync::mpsc::Receiver<String> {
        let (lines, bytes) = drain_with_lines(self.child.as_mut().unwrap().stdout.take());
        // A `Receiver` is not `Clone`: the caller owns the live lines handle, so the tee parks
        // a dead receiver in its lines slot and keeps the bytes handle for `finish`.
        let (dead_tx, dead_rx) = std::sync::mpsc::channel::<String>();
        drop(dead_tx);
        self.stdout_tee = Some((dead_rx, bytes));
        lines
    }

    /// Waits for the wrapper (bounded by the hang guard), kills what is left of its group, and
    /// returns its output.
    fn finish(mut self) -> Output {
        let mut child = self.child.take().unwrap();
        let start = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break s;
            }
            if start.elapsed() > HANG {
                kill_group(self.group);
                let _ = child.wait();
                panic!("hang guard: the wrapper did not end");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        kill_group(self.group);
        // The pipes are read on threads and waited for a bounded time: a command the wrapper
        // started leads a group of its own, so the kill above may not reach it, and it keeps
        // the pipe open for as long as it runs.
        let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
        let stdout = match self.stdout_tee.take() {
            // The live subscription holds the lines handle; the tee answers the full bytes.
            Some((_, bytes)) => bytes.recv_timeout(PIPE_GRACE).unwrap_or_default(),
            None => out.recv_timeout(PIPE_GRACE).unwrap_or_default(),
        };
        let stderr = err.recv_timeout(PIPE_GRACE).unwrap_or_default();
        Output {
            status,
            stdout,
            stderr,
        }
    }

    fn kill_wrapper_only(&mut self) {
        let c = self.child.as_mut().unwrap();
        c.kill().unwrap();
        c.wait().unwrap();
    }

    /// Waits for the wrapper alone (bounded by the hang guard) and leaves the rest of its group
    /// running; the drop of `self` kills the group, so a surviving descendant never outlives
    /// the test.
    fn wait_wrapper_only(&mut self) -> std::process::ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(s) = self.child.as_mut().unwrap().try_wait().unwrap() {
                return s;
            }
            if start.elapsed() > HANG {
                kill_group(self.group);
                panic!("hang guard: the wrapper did not end");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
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

/// Kills one process on drop (a waiter started outside `spawn`), so a failed case leaves none.
struct KillOnDrop(i32);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        // SAFETY: kill(2) on a pid this test started; ESRCH when it already ended.
        unsafe { libc::kill(self.0, libc::SIGKILL) };
    }
}

/// Runs `c` to the end in its own process group, bounded by the hang guard.
fn run(mut c: Command) -> Output {
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    spawn(c).finish()
}

/// Roomy machine numbers for every case that is not about the limits: the test machine's real
/// disk (a CI runner has well under 50 GB) must not decide the outcome (debug-only seam).
const ROOMY: &str = "free_gb=1000,swap_pct=0";

// @cc:careful both helpers drop the outer wrapper variables: the product keeps a wrapper the
// caller set, and `moai check affected` runs the tests with RUSTC_WRAPPER set, so the tests would
// read the outer value. A test that wants a wrapper sets it with `.env` after the helper.
fn acquire(dir: &Path, max: &str, name: &str, cmd: &[&str]) -> Command {
    let mut c = Command::new(EXE);
    c.env("MOAI_TEST_MACHINE", ROOMY)
        .env_remove("RUSTC_WRAPPER")
        .env_remove("CARGO_BUILD_RUSTC_WRAPPER")
        .args(["heavy-slot-acquire", "--max", max, "--name", name, "--dir"])
        .arg(dir)
        .arg("--")
        .args(cmd);
    c
}

fn acquire_short(dir: &Path, max: &str, name: &str, cmd: &[&str]) -> Command {
    let mut c = Command::new(EXE);
    c.env("MOAI_TEST_MACHINE", ROOMY)
        .env_remove("RUSTC_WRAPPER")
        .env_remove("CARGO_BUILD_RUSTC_WRAPPER")
        .args([
            "heavy-slot-acquire",
            "--short",
            "--max",
            max,
            "--name",
            name,
            "--dir",
        ])
        .arg(dir)
        .arg("--")
        .args(cmd);
    c
}

/// A folder holding the stand-ins of REQ-7: a `sccache` that records every call, and a `cargo`
/// that dumps the environment it saw, so the test reads what the slot handed to the child.
fn cache_tools() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    let sccache = t.path().join("sccache");
    fs::write(
        &sccache,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexit 0\n",
            t.path().join("sccache.calls").display()
        ),
    )
    .unwrap();
    let cargo = t.path().join("cargo");
    fs::write(
        &cargo,
        format!(
            "#!/bin/sh\nenv > '{}'\nexit 0\n",
            t.path().join("cargo.env").display()
        ),
    )
    .unwrap();
    for p in [&sccache, &cargo] {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    }
    t
}

/// The `RUSTC_WRAPPER` value the slot handed to a `cargo` child, read back from the
/// environment dump the stand-in `cargo` wrote. `None` when no wrapper reached the child.
fn wrapper_of(env_log: &Path) -> Option<String> {
    let text = fs::read_to_string(env_log).unwrap_or_default();
    text.lines()
        .find(|l| l.starts_with("RUSTC_WRAPPER="))
        .map(|l| l.trim_start_matches("RUSTC_WRAPPER=").to_string())
}

fn status(dir: &Path) -> Value {
    let out = Command::new(EXE)
        .args(["heavy-slot-status", "--dir"])
        .arg(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["operation"], "heavy_slot.status", "{v}");
    v["result"].clone()
}

/// Waits (bounded by the hang guard) until `cond` holds.
fn wait_for(what: &str, mut cond: impl FnMut() -> bool) {
    let start = Instant::now();
    while !cond() {
        assert!(start.elapsed() < HANG, "hang guard: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A shell command that touches `started`, then waits until `release` exists.
fn hold(started: &Path, release: &Path) -> String {
    format!(
        "touch '{}'; while [ ! -e '{}' ]; do sleep 0.05; done",
        started.display(),
        release.display()
    )
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The command's own exit code comes back: 0, 3, and 128 + the signal for a signal death.
#[test]
fn the_commands_exit_code_comes_back() {
    let d = tempfile::tempdir().unwrap();
    for (cmd, code) in [("exit 0", 0), ("exit 3", 3), ("kill -TERM $$", 128 + 15)] {
        let out = run(acquire(d.path(), "2", "t", &["sh", "-c", cmd]));
        assert_eq!(out.status.code(), Some(code), "{cmd}: {}", text(&out));
    }
    assert_eq!(status(d.path())["held"], serde_json::json!([]));
}

/// AC-2: a failing command is reported with the load averages and the free disk space of the
/// working folder (a passing one too since SPEC-20261122-heavy-slot-exit-line).
#[test]
fn a_failure_reports_load_and_disk() {
    let d = tempfile::tempdir().unwrap();
    let out = run(acquire(d.path(), "1", "lane-x", &["sh", "-c", "exit 1"]));
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("lane-x exited 1"), "{err}");
    assert!(err.contains("load "), "{err}");
    assert!(err.contains("disk free "), "{err}");
}

/// SPEC-20261122-heavy-slot-exit-line AC-1: a started command's end is always announced with one
/// exit line, 0 included, so a shell waiting for that line ends on success too; the command's
/// own exit code and stdout come back unchanged.
#[test]
fn a_started_command_prints_its_exit_line_on_success_and_on_failure() {
    let d = tempfile::tempdir().unwrap();
    for (cmd, code) in [("echo out; exit 0", 0), ("echo out; exit 4", 4)] {
        let out = run(acquire(d.path(), "1", "lane-x", &["sh", "-c", cmd]));
        assert_eq!(out.status.code(), Some(code), "{cmd}: {}", text(&out));
        assert_eq!(String::from_utf8_lossy(&out.stdout), "out\n", "{cmd}");
        let err = String::from_utf8_lossy(&out.stderr);
        let want = format!("heavy-slot: lane-x exited {code}; ");
        let lines: Vec<&str> = err.lines().filter(|l| l.starts_with(&want)).collect();
        assert_eq!(lines.len(), 1, "{cmd}: {err}");
        assert!(
            lines[0].contains("load ") && lines[0].contains("disk free "),
            "{cmd}: {err}"
        );
        assert_eq!(
            err.lines().filter(|l| l.contains(" exited ")).count(),
            1,
            "{cmd}: {err}"
        );
    }
    assert_eq!(status(d.path())["held"], serde_json::json!([]));
}

/// AC-1: with one slot the second caller waits — printing its place with load and disk — and
/// runs only after the first ends; `status` names the holder meanwhile.
#[test]
fn with_one_slot_the_second_caller_waits_its_turn() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1, s2) = (
        m.path().join("s1"),
        m.path().join("r1"),
        m.path().join("s2"),
    );
    let mut c = acquire(d.path(), "1", "first", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let first = spawn(c);
    wait_for("first started", || s1.exists());
    let held = status(d.path());
    assert_eq!(held["held"][0]["name"], "first", "{held}");
    assert_eq!(held["held"][0]["slot"], 0);
    // #3033 D1: a live wrapper's slot reports its pid alive.
    assert_eq!(held["held"][0]["alive"], true, "{held}");
    assert!(held["held"][0].get("holders").is_none(), "{held}");

    let mut c = acquire(
        d.path(),
        "1",
        "second",
        &["sh", "-c", &format!("touch '{}'", s2.display())],
    );
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let second = spawn(c);
    // The second registers as a waiter; it never starts while the first holds the slot.
    wait_for("second waiting", || {
        fs::read_dir(d.path().join("waiting"))
            .map(|r| r.count() == 1)
            .unwrap_or(false)
    });
    assert!(!s2.exists(), "second ran while the slot was held");
    fs::write(&r1, "").unwrap();
    let a = first.finish();
    let b = second.finish();
    assert!(a.status.success(), "{}", text(&a));
    assert!(b.status.success(), "{}", text(&b));
    assert!(s2.exists());
    let waited = text(&b);
    assert!(
        waited.contains("heavy-slot: waiting 1 of 1 for 1 slot(s)"),
        "{waited}"
    );
    assert!(
        waited.contains("load ") && waited.contains("disk free "),
        "{waited}"
    );
    assert_eq!(status(d.path())["held"], serde_json::json!([]));
}

/// The lock lives on the file handed to the command: killing the wrapper with SIGKILL keeps
/// the slot held while the command runs, and the slot is free once the command ends. No
/// second caller is involved here, so nothing is taken back; that case is
/// `a_dead_holders_slot_is_taken_back_by_the_next_acquire` (C-778).
#[test]
fn the_slot_stays_held_by_the_command_after_the_wrapper_is_killed() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1) = (m.path().join("s1"), m.path().join("r1"));
    let mut c = acquire(d.path(), "1", "w", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::null()).stderr(Stdio::null());
    let mut wrapper = spawn(c);
    wait_for("command started", || s1.exists());
    wrapper.kill_wrapper_only();
    assert_eq!(status(d.path())["held"].as_array().unwrap().len(), 1);
    fs::write(&r1, "").unwrap();
    wait_for("slot released", || {
        status(d.path())["held"].as_array().unwrap().is_empty()
    });
}

/// Whether `pid` names a live process (kill(2) with signal 0).
fn pid_is_alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists and may be signalled.
    unsafe { libc::kill(pid, 0) == 0 }
}

/// #3033 D2 on a held entry whose recorded pid is dead: `holders` lists the process with the
/// slot file open (`pid`, `comm`, no argv), read from `/proc` (Linux) or `lsof`. Where neither
/// source exists the entry says `unavailable` with `holders` null — never an empty list.
fn assert_holder(entry: &Value, pid: i32, comm: Option<&str>) {
    let source = entry["holders_source"].as_str().unwrap();
    if source == "unavailable" {
        if cfg!(target_os = "linux") {
            panic!("/proc must work on Linux: {entry}");
        }
        assert!(
            Command::new("lsof").arg("-v").output().is_err(),
            "lsof is installed but the entry says unavailable: {entry}"
        );
        assert!(entry["holders"].is_null(), "{entry}");
        eprintln!("skipped: no /proc and no lsof on this machine");
        return;
    }
    assert!(["proc", "lsof"].contains(&source), "{entry}");
    if cfg!(target_os = "linux") {
        assert_eq!(source, "proc", "{entry}");
    }
    let found = entry["holders"].as_array().unwrap();
    let hit = found
        .iter()
        .find(|h| h["pid"] == pid)
        .unwrap_or_else(|| panic!("pid {pid} is not among the holders: {entry}"));
    if let Some(comm) = comm {
        assert_eq!(hit["comm"], comm, "{entry}");
    }
    assert!(hit["comm"].is_string(), "{entry}");
    assert_eq!(
        hit.as_object().unwrap().len(),
        2,
        "a holder is pid and comm only, no argv: {entry}"
    );
}

/// SPEC-20261125-heavy-slot-release-on-exit AC-1 (the dangerous path itself): the lock is on the
/// open file and a background child the command leaves behind inherits it, but the holder gives
/// the slot back when it ends. While the child is alive `status` lists no held slot and a second
/// caller runs at once. (The child's stdio is null so no pipe waits on it.)
#[test]
fn release_ac1_a_command_that_leaves_a_background_child_gives_the_slot_back() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (pidfile, s2) = (m.path().join("child.pid"), m.path().join("s2"));
    let script = format!(
        "sleep 600 </dev/null >/dev/null 2>&1 & echo $! > '{}'",
        pidfile.display()
    );
    let mut c = acquire(d.path(), "1", "leaver", &["sh", "-c", &script]);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut wrapper = spawn(c);
    // The wrapper ends with the command's own code once `sh` has exited.
    assert_eq!(wrapper.wait_wrapper_only().code(), Some(0));
    let child_pid: i32 = fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let _child = KillOnDrop(child_pid);
    assert!(
        pid_is_alive(child_pid),
        "the background child must be alive"
    );

    // The child still has the slot file open, yet the slot is free.
    assert_eq!(
        status(d.path())["held"],
        serde_json::json!([]),
        "the leftover child keeps the slot"
    );

    // A second caller runs at once, while the child is still alive.
    let mut c = acquire(
        d.path(),
        "1",
        "next",
        &["sh", "-c", &format!("touch '{}'", s2.display())],
    );
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = spawn(c).finish();
    assert!(out.status.success(), "{}", text(&out));
    assert!(s2.exists(), "the second caller did not run");
    assert!(
        pid_is_alive(child_pid),
        "the child was alive during the second run"
    );
}

/// AC-2: a nested caller reuses the slot its outer holder passed down and does not release it
/// when it ends — the outer slot stays held while the outer command still runs.
#[test]
fn release_ac2_a_nested_caller_leaves_the_outer_slot_held() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (inner_done, release) = (m.path().join("inner-done"), m.path().join("release"));
    let script = format!(
        "'{exe}' heavy-slot-acquire --max 1 --name inner --dir '{dir}' -- true; touch '{done}'; while [ ! -e '{rel}' ]; do sleep 0.05; done",
        exe = EXE,
        dir = d.path().display(),
        done = inner_done.display(),
        rel = release.display()
    );
    let mut c = acquire(d.path(), "1", "outer", &["sh", "-c", &script]);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let outer = spawn(c);
    wait_for("inner ended", || inner_done.exists());
    let held = status(d.path())["held"].clone();
    assert_eq!(held.as_array().unwrap().len(), 1, "{held}");
    assert_eq!(held[0]["name"], "outer", "{held}");
    assert_eq!(held[0]["alive"], true, "{held}");
    fs::write(&release, "").unwrap();
    let out = outer.finish();
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains("inner reuses slot 0 it inherited"),
        "the inner caller did not reuse the slot: {}",
        text(&out)
    );
    assert_eq!(status(d.path())["held"], serde_json::json!([]));
}

/// AC-2: a wrapper killed with SIGKILL cannot give the slot back, so the command that still runs
/// keeps it, and the slot is free once the command ends.
#[test]
fn release_ac2_a_wrapper_killed_by_sigkill_keeps_the_slot_while_the_command_runs() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1) = (m.path().join("s1"), m.path().join("r1"));
    let mut c = acquire(d.path(), "1", "w", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::null()).stderr(Stdio::null());
    let mut wrapper = spawn(c);
    wait_for("command started", || s1.exists());
    wrapper.kill_wrapper_only();
    let held = status(d.path())["held"].clone();
    assert_eq!(held.as_array().unwrap().len(), 1, "{held}");
    assert_eq!(held[0]["alive"], false, "{held}");
    fs::write(&r1, "").unwrap();
    wait_for("slot released", || {
        status(d.path())["held"].as_array().unwrap().is_empty()
    });
}

/// The pids a hang-family fixture recorded: the shell first, its background sleeper second.
fn recorded_pids(pids: &Path) -> Vec<i32> {
    fs::read_to_string(pids)
        .unwrap()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect()
}

/// The shell of the hang family: it records its own pid, starts a background sleeper (the
/// wrapper's grandchild, in the shell's group) and waits for it.
fn hang_family(pids: &Path, secs: &str) -> String {
    format!(
        "echo $$ > '{}'; sleep {secs} & echo $! >> '{}'; wait",
        pids.display(),
        pids.display()
    )
}

/// C-778: `--time-limit 2` ends a run that passes it — the command and the process group it
/// led (its background sleeper included) get TERM, then KILL — and the wrapper answers 124
/// with the limit named in the exit line. A bystander the test started outside the group is
/// never touched.
#[test]
fn a_time_limit_ends_a_stuck_child_and_its_grandchild() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let pids = m.path().join("pids");
    // A process of the test's own, in a group of its own: no wrapper may reach it.
    let mut bystander = {
        let mut c = Command::new("sleep");
        c.arg("60").process_group(0);
        c.spawn().unwrap()
    };
    let bystander_pid = i32::try_from(bystander.id()).unwrap();
    let _keep = KillOnDrop(bystander_pid);
    assert!(
        pid_is_alive(bystander_pid),
        "the bystander must start alive"
    );

    let script = hang_family(&pids, "30");
    let mut c = Command::new(EXE);
    c.env("MOAI_TEST_MACHINE", ROOMY)
        .args([
            "heavy-slot-acquire",
            "--max",
            "1",
            "--name",
            "stuck",
            "--dir",
        ])
        .arg(d.path())
        .args(["--time-limit", "2"])
        .args(["--", "sh", "-c", &script]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let out = spawn(c).finish();
    assert_eq!(out.status.code(), Some(124), "{}", text(&out));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("exited 124 (time limit 2s)"), "{err}");

    // The group kill reached the grandchild: both recorded pids are dead.
    let recorded = recorded_pids(&pids);
    assert_eq!(recorded.len(), 2, "shell and sleeper pids: {recorded:?}");
    for pid in &recorded {
        wait_for(&format!("pid {pid} is dead"), || !pid_is_alive(*pid));
    }
    // The test's own bystander, in another group, is untouched.
    assert!(
        pid_is_alive(bystander_pid),
        "the bystander was killed with the run"
    );
    let _ = bystander.kill();
    let _ = bystander.wait();
}

/// C-778: a holder killed with SIGKILL cannot unlock, so the next caller takes the slot
/// back — it ends the dead holder's leftover shell and its background sleeper (the recorded
/// process group included) and then runs its own command. The old pin above stays: without
/// a second caller the slot stays held until the leftovers end by themselves.
#[test]
fn a_dead_holders_slot_is_taken_back_by_the_next_acquire() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let pids = m.path().join("pids");
    let script = hang_family(&pids, "60");
    let mut c = acquire(d.path(), "1", "holder", &["sh", "-c", &script]);
    c.stdout(Stdio::null()).stderr(Stdio::null());
    let mut wrapper = spawn(c);
    wait_for("the hang family is up", || {
        fs::read_to_string(&pids)
            .map(|s| s.lines().count() == 2)
            .unwrap_or(false)
    });
    // Whatever happens below, the leftovers do not outlive the test.
    let _leftovers: Vec<KillOnDrop> = recorded_pids(&pids).into_iter().map(KillOnDrop).collect();
    wrapper.kill_wrapper_only();
    let held = status(d.path());
    assert_eq!(held["held"].as_array().unwrap().len(), 1, "{held}");
    assert_eq!(held["held"][0]["name"], "holder", "{held}");
    assert_eq!(held["held"][0]["alive"], false, "{held}");

    // The next acquire ends the leftovers and takes the slot; its hang guard turns a
    // non-reclaiming regression into a failure, not a hang.
    let mut c = acquire(d.path(), "1", "next", &["true"]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let out = spawn(c).finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));

    for pid in recorded_pids(&pids) {
        wait_for(&format!("leftover pid {pid} is dead"), || {
            !pid_is_alive(pid)
        });
    }
    assert_eq!(status(d.path())["held"], serde_json::json!([]));

    // C-838: the take-back wrote one line to the slot folder's log, naming the caller, the
    // dead holder and the processes it ended, and nothing of the command.
    let log = fs::read_to_string(d.path().join("reclaim.log")).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 1, "{log}");
    for want in ["slot-0", "by=next", "holder"] {
        assert!(lines[0].contains(want), "{want} is missing: {log}");
    }
    assert!(
        !lines[0].contains("sleep"),
        "the command is in the log: {log}"
    );
}

/// AC-3: a leftover child that asks for a slot with the descriptor and `MOAI_HEAVY_SLOT_FD` it
/// inherited waits in the queue while another caller holds the slot, and runs after that caller
/// ends. It never takes the slot the other caller holds.
#[test]
fn release_ac3_a_leftover_childs_inherited_descriptor_queues_like_any_caller() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (go, ran, started, release) = (
        m.path().join("go"),
        m.path().join("ran"),
        m.path().join("b-started"),
        m.path().join("b-release"),
    );
    let script = format!(
        "( while [ ! -e '{go}' ]; do sleep 0.05; done; '{exe}' heavy-slot-acquire --max 1 --name leftover --dir '{dir}' -- touch '{ran}' ) </dev/null >/dev/null 2>&1 &",
        go = go.display(),
        exe = EXE,
        dir = d.path().display(),
        ran = ran.display()
    );
    let mut c = acquire(d.path(), "1", "leaver", &["sh", "-c", &script]);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut wrapper = spawn(c);
    assert_eq!(wrapper.wait_wrapper_only().code(), Some(0));
    // The leftover child is alive with the descriptor, and the slot is already free.
    assert_eq!(status(d.path())["held"], serde_json::json!([]));

    // Another caller takes the slot; only then does the leftover child ask for one.
    let mut c = acquire(d.path(), "1", "b", &["sh", "-c", &hold(&started, &release)]);
    c.stdout(Stdio::null()).stderr(Stdio::null());
    let b = spawn(c);
    wait_for("b started", || started.exists());
    fs::write(&go, "").unwrap();
    wait_for("the leftover child queued", || {
        fs::read_dir(d.path().join("waiting"))
            .map(|r| r.count() == 1)
            .unwrap_or(false)
    });
    assert!(
        !ran.exists(),
        "the leftover child ran while b held the slot"
    );
    assert_eq!(status(d.path())["held"][0]["name"], "b");
    fs::write(&release, "").unwrap();
    wait_for("the leftover child ran", || ran.exists());
    drop(b);
}

/// AC-4: after a wrapper is killed while its command still runs, `status` says the slot is held
/// by a process other than the recorded one: `alive` false, `holders`, one warning line on the
/// slot and the same line in the top-level `warnings`. A slot of a live pid adds none.
#[test]
fn release_ac4_status_warns_about_a_slot_a_leftover_process_holds() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1, pidfile) = (
        m.path().join("s1"),
        m.path().join("r1"),
        m.path().join("sh.pid"),
    );
    let script = format!(
        "echo $$ > '{}'; touch '{}'; while [ ! -e '{}' ]; do sleep 0.05; done",
        pidfile.display(),
        s1.display(),
        r1.display()
    );
    let mut c = acquire(d.path(), "1", "w", &["sh", "-c", &script]);
    c.stdout(Stdio::null()).stderr(Stdio::null());
    let mut wrapper = spawn(c);
    let wrapper_pid = wrapper.id();
    wait_for("command started", || s1.exists());
    // Alive: no warning, and `warnings` is there as an empty list.
    let live = status(d.path());
    assert_eq!(live["held"][0]["alive"], true, "{live}");
    assert!(live["held"][0].get("warning").is_none(), "{live}");
    assert_eq!(live["warnings"], serde_json::json!([]), "{live}");

    wrapper.kill_wrapper_only();
    let sh_pid: u32 = fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let dead = status(d.path());
    assert_eq!(dead["held"][0]["alive"], false, "{dead}");
    let line = dead["held"][0]["warning"].as_str().unwrap_or_else(|| {
        panic!("no warning on the slot entry: {dead}");
    });
    let warnings = dead["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{dead}");
    assert_eq!(warnings[0].as_str().unwrap(), line, "{dead}");
    assert!(line.contains("slot 0"), "{line}");
    assert!(line.contains(&wrapper_pid.to_string()), "{line}");
    // The process name is the shell's own (`sh`, or `bash` where `sh` is bash).
    assert!(line.contains(&format!("{sh_pid} ")), "{line}");
    assert!(
        !line.contains(m.path().to_str().unwrap()),
        "no argv in the line: {line}"
    );
    fs::write(&r1, "").unwrap();
    wait_for("slot released", || {
        status(d.path())["held"].as_array().unwrap().is_empty()
    });
    assert_eq!(status(d.path())["warnings"], serde_json::json!([]));
}

/// AC-6: the module documentation states the release at holder exit, the case it cannot cover
/// and the `warnings` array.
#[test]
fn release_ac6_the_module_documentation_names_the_release_the_sigkill_case_and_warnings() {
    let src = include_str!("../src/heavy_slot.rs");
    let head: String = src
        .lines()
        .take_while(|l| l.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "unlocks the slot when the holder ends",
        "SIGKILL",
        "`warnings`",
    ] {
        assert!(head.contains(needle), "the module doc lacks {needle:?}");
    }
}

/// A slot file `slot-0` in `dir` holding `body`, with its lock held by this test for as long as
/// the returned file lives (a lock on another open file description, so `status` in another
/// process sees it as held).
fn held_slot(dir: &Path, body: &str) -> fs::File {
    let path = dir.join("slot-0");
    fs::write(&path, body).unwrap();
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    f.try_lock().unwrap();
    f
}

/// #3033 D1: every held entry says whether its recorded pid is alive — true or false by
/// `kill(pid, 0)`, null when the record names no process (missing, 0, negative, text, a number
/// beyond a pid, an unreadable or non-object record). One folder per case.
#[test]
fn status_says_whether_the_recorded_pid_is_alive() {
    let me = std::process::id();
    let mut gone = Command::new("true").spawn().unwrap();
    let reaped = gone.id();
    gone.wait().unwrap();
    let null = Value::Null;
    let cases: Vec<(String, Value)> = vec![
        (format!(r#"{{"name":"a","pid":{me}}}"#), Value::Bool(true)),
        (
            format!(r#"{{"name":"a","pid":{reaped}}}"#),
            Value::Bool(false),
        ),
        (r#"{"name":"a","pid":1}"#.into(), Value::Bool(true)),
        (r#"{"pid":2147483647}"#.into(), Value::Bool(false)),
        (r#"{"pid":2147483648}"#.into(), null.clone()),
        (r#"{"pid":0}"#.into(), null.clone()),
        (r#"{"pid":-1}"#.into(), null.clone()),
        (r#"{"pid":"1"}"#.into(), null.clone()),
        (r#"{"pid":1.5}"#.into(), null.clone()),
        (r#"{"pid":null}"#.into(), null.clone()),
        (r#"{"name":"a"}"#.into(), null.clone()),
        ("{}".into(), null.clone()),
        ("[1]".into(), null.clone()),
        ("not json".into(), null.clone()),
        (String::new(), null),
    ];
    for (body, want) in cases {
        let d = tempfile::tempdir().unwrap();
        let _lock = held_slot(d.path(), &body);
        let held = status(d.path())["held"].clone();
        assert_eq!(held.as_array().unwrap().len(), 1, "{body}: {held}");
        assert_eq!(held[0]["alive"], want, "{body}: {held}");
        if want == Value::Bool(false) {
            // This test holds the lock, so it is the process the slot file is open in.
            assert_holder(&held[0], me as i32, None);
        } else {
            // Holders are looked up only for a dead pid.
            let keys = held[0].as_object().unwrap();
            assert!(!keys.contains_key("holders"), "{body}: {held}");
            assert!(!keys.contains_key("holders_source"), "{body}: {held}");
        }
    }
    // The record's own keys come back unchanged next to `alive`. REQ-1 adds held_secs, the
    // seconds the holder has held the slot, computed at read time — a value that moves, so
    // the record is asserted field by field and held_secs only for its presence.
    let d = tempfile::tempdir().unwrap();
    let _lock = held_slot(
        d.path(),
        r#"{"name":"lane","command":["a","b"],"pid":1,"started_unix":5,"slot":0}"#,
    );
    let held = status(d.path())["held"][0].clone();
    for (key, want) in [
        ("name", serde_json::json!("lane")),
        ("command", serde_json::json!(["a", "b"])),
        ("pid", serde_json::json!(1)),
        ("started_unix", serde_json::json!(5)),
        ("slot", serde_json::json!(0)),
        ("alive", serde_json::json!(true)),
    ] {
        assert_eq!(held[key], want, "{key}: {held}");
    }
    assert!(
        held["held_secs"].is_u64(),
        "REQ-1 adds the hold seconds: {held}"
    );
}

/// `status` only reads: the slot file's bytes and modification time and the folder's names are
/// the same after it, for a live recorded pid and also for a dead one, where it looks up the
/// processes that have the file open (`holders`).
#[test]
fn status_reads_only() {
    let mut gone = Command::new("true").spawn().unwrap();
    let reaped = gone.id();
    gone.wait().unwrap();
    for (pid, alive) in [(std::process::id(), true), (reaped, false)] {
        let d = tempfile::tempdir().unwrap();
        let body = format!(r#"{{"name":"a","pid":{pid}}}"#);
        let _lock = held_slot(d.path(), &body);
        let slot = d.path().join("slot-0");
        let names = |p: &Path| {
            let mut v: Vec<String> = fs::read_dir(p)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            v
        };
        let before = (
            fs::read(&slot).unwrap(),
            fs::metadata(&slot).unwrap().modified().unwrap(),
            names(d.path()),
        );
        let result = status(d.path());
        assert_eq!(result["writes"], false, "{result}");
        assert_eq!(result["held"][0]["alive"], alive, "{result}");
        if !alive {
            // The lookup ran: the answer is a list or "unavailable", never missing.
            assert!(
                result["held"][0].get("holders_source").is_some(),
                "{result}"
            );
        }
        let after = (
            fs::read(&slot).unwrap(),
            fs::metadata(&slot).unwrap().modified().unwrap(),
            names(d.path()),
        );
        assert_eq!(before, after, "alive={alive}");
    }
}

/// SIGTERM to the wrapper reaches the command, and the wrapper returns 128 + 15.
#[test]
fn a_signal_to_the_wrapper_reaches_the_command() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, got) = (m.path().join("s1"), m.path().join("got"));
    let script = format!(
        "trap 'touch \"{}\"; exit 143' TERM; touch '{}'; while :; do sleep 0.05; done",
        got.display(),
        s1.display()
    );
    let mut c = acquire(d.path(), "1", "sig", &["sh", "-c", &script]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let wrapper = spawn(c);
    wait_for("command started", || s1.exists());
    // To the wrapper's pid only, never the group: the command must get it by forwarding.
    let pid = wrapper.id().to_string();
    assert!(Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .unwrap()
        .success());
    let out = wrapper.finish();
    assert!(
        got.exists(),
        "the command never saw SIGTERM: {}",
        text(&out)
    );
    assert_eq!(out.status.code(), Some(143), "{}", text(&out));
}

/// A slot path that is not a plain file of its own (here a symlink) is refused with 125
/// before anything is written; the command does not run and the link target is untouched.
#[test]
fn a_symlinked_slot_is_refused_before_anything_runs() {
    let d = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("victim");
    fs::write(&target, "keep\n").unwrap();
    std::os::unix::fs::symlink(&target, d.path().join("slot-0")).unwrap();
    let ran = outside.path().join("ran");
    let out = run(acquire(
        d.path(),
        "1",
        "x",
        &["sh", "-c", &format!("touch '{}'", ran.display())],
    ));
    assert_eq!(out.status.code(), Some(125), "{}", text(&out));
    assert!(text(&out).contains("not a plain file"), "{}", text(&out));
    assert!(!ran.exists());
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep\n");
    let st = status(d.path());
    assert_eq!(st["refused"], serde_json::json!(["slot-0"]), "{st}");
}

/// A slot file that is a hard link to a file elsewhere is refused the same way (mutation M5
/// survived without this case): the other file keeps its bytes and the command does not run.
#[test]
fn a_hard_linked_slot_is_refused_before_anything_runs() {
    let d = tempfile::tempdir().unwrap();
    let target = d.path().join("elsewhere");
    fs::write(&target, "keep\n").unwrap();
    fs::hard_link(&target, d.path().join("slot-0")).unwrap();
    let ran = d.path().join("ran");
    let out = run(acquire(
        d.path(),
        "1",
        "x",
        &["sh", "-c", &format!("touch '{}'", ran.display())],
    ));
    assert_eq!(out.status.code(), Some(125), "{}", text(&out));
    assert!(text(&out).contains("not a plain file"), "{}", text(&out));
    assert!(!ran.exists());
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep\n");
}

/// A dangling symlink at a slot path is refused too, and nothing is created at its target.
#[test]
fn a_dangling_symlinked_slot_creates_nothing_at_its_target() {
    let d = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("created-elsewhere");
    std::os::unix::fs::symlink(&target, d.path().join("slot-0")).unwrap();
    let ran = outside.path().join("ran");
    let out = run(acquire(
        d.path(),
        "1",
        "x",
        &["sh", "-c", &format!("touch '{}'", ran.display())],
    ));
    assert_eq!(out.status.code(), Some(125), "{}", text(&out));
    assert!(!target.exists(), "the link target was created");
    assert!(!ran.exists());
    assert!(
        d.path().join("slot-0").is_symlink(),
        "the link is left as found"
    );
}

/// A FIFO or a folder at a slot path is refused with 125 and no traceback or panic text, and
/// the command does not run (a FIFO once ended in an unhandled error).
#[test]
fn a_fifo_or_folder_slot_is_refused_without_a_crash() {
    for kind in ["fifo", "folder"] {
        let d = tempfile::tempdir().unwrap();
        let slot = d.path().join("slot-0");
        match kind {
            "fifo" => {
                let c = std::ffi::CString::new(slot.to_str().unwrap()).unwrap();
                // SAFETY: mkfifo(3) on a path inside this test's temporary folder.
                assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
            }
            _ => fs::create_dir(&slot).unwrap(),
        }
        let ran = d.path().join("ran");
        let out = run(acquire(
            d.path(),
            "1",
            "x",
            &["sh", "-c", &format!("touch '{}'", ran.display())],
        ));
        let said = text(&out);
        assert_eq!(out.status.code(), Some(125), "{kind}: {said}");
        assert!(said.contains("not a plain file"), "{kind}: {said}");
        assert!(
            !said.contains("panicked") && !said.contains("Traceback"),
            "{kind}: {said}"
        );
        assert!(!ran.exists(), "{kind}: the command ran");
    }
}

/// A symlink planted among the waiting files is never counted as a waiter and never written
/// through: the next caller waits for 1 slot as the only waiter and the link target keeps its
/// bytes.
#[test]
fn a_symlink_among_the_waiters_is_skipped_never_written() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let victim = m.path().join("victim.txt");
    fs::write(&victim, "precious\n").unwrap();
    let (s1, r1) = (m.path().join("s1"), m.path().join("r1"));
    let mut c = acquire(d.path(), "1", "holder", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let holder = spawn(c);
    wait_for("holder started", || s1.exists());
    std::os::unix::fs::symlink(&victim, d.path().join("waiting/00000000000000000000-1")).unwrap();
    let mut c = acquire(d.path(), "1", "next", &["true"]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let next = spawn(c);
    wait_for("the next caller queued beside the link", || {
        fs::read_dir(d.path().join("waiting"))
            .map(|r| r.count() == 2)
            .unwrap_or(false)
    });
    fs::write(&r1, "").unwrap();
    let out = next.finish();
    assert!(holder.finish().status.success());
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains("waiting 1 of 1 for 1 slot(s)"),
        "the link was counted as a waiter: {}",
        text(&out)
    );
    assert_eq!(fs::read_to_string(&victim).unwrap(), "precious\n");
}

/// SIGKILL of the whole run of a holder frees its slot at once: the next caller takes slot 0
/// on its first try, never queues, and nothing stays held. The command leads a process group
/// of its own now (C-778), so the fixture kills that group beside the wrapper's — the run's
/// every process dies at once and no take-back is needed.
#[test]
fn killing_a_holders_whole_group_frees_the_slot_at_once() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let pidfile = m.path().join("cmd.pid");
    // Two commands, so `sh` does not exec the sleeper and stays its group's leader: $$ is
    // the pgid the wrapper gave it.
    let script = format!("echo $$ > '{}'; sleep 60", pidfile.display());
    let mut c = acquire(d.path(), "1", "victim", &["sh", "-c", &script]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let holder = spawn(c);
    wait_for("the holder is listed", || {
        status(d.path())["held"][0]["name"] == "victim"
    });
    // The slot record is written before the command starts, so the pid file may not be there yet
    // (or may be created and still empty) when the holder is first listed: wait for the number.
    let mut cmd_pid = 0;
    wait_for("the command wrote its pid", || {
        match fs::read_to_string(&pidfile)
            .ok()
            .and_then(|t| t.trim().parse::<i32>().ok())
        {
            Some(p) => {
                cmd_pid = p;
                true
            }
            None => false,
        }
    });
    kill_group(holder.group);
    kill_group(cmd_pid);
    wait_for("the killed holder's slot is free", || {
        status(d.path())["held"] == serde_json::json!([])
    });
    let out = run(acquire(d.path(), "1", "next", &["true"]));
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(!text(&out).contains("waiting"), "{}", text(&out));
    assert!(
        text(&out).contains("slot 0 taken by next"),
        "{}",
        text(&out)
    );
    drop(holder);
}

/// Bad arguments: `--max 0` or no command is a usage error (2); nothing is created.
#[test]
fn bad_arguments_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let slots = d.path().join("slots");
    let out = run(acquire(&slots, "0", "x", &["true"]));
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    let mut c = Command::new(EXE);
    c.args(["heavy-slot-acquire", "--max", "1", "--name", "x", "--dir"])
        .arg(&slots);
    let out = run(c);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(!slots.exists());
}

/// C-778: the time-limit option is on the help screen with its default (3600) and its exit
/// code (124).
#[test]
fn the_time_limit_default_and_option_are_in_the_help() {
    let mut c = Command::new(EXE);
    c.args(["heavy-slot-acquire", "--help"]);
    let out = run(c);
    let help = String::from_utf8_lossy(&out.stdout);
    for want in ["--time-limit", "3600", "124"] {
        assert!(help.contains(want), "the help lacks {want:?}: {help}");
    }
}

/// C-778: `--time-limit 0` switches the limit off — a short run is not ended by any limit
/// and its own code comes back, with no time-limit text anywhere.
#[test]
fn a_time_limit_zero_disables() {
    let d = tempfile::tempdir().unwrap();
    let mut c = Command::new(EXE);
    c.env("MOAI_TEST_MACHINE", ROOMY)
        .args(["heavy-slot-acquire", "--max", "1", "--name", "z", "--dir"])
        .arg(d.path())
        .args(["--time-limit", "0"])
        .args(["--", "sh", "-c", "sleep 1; exit 0"]);
    let out = run(c);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(!text(&out).contains("time limit"), "{}", text(&out));
}

/// C-778: a `--time-limit` that is not a number is a usage error (2), like the other flags.
#[test]
fn a_non_numeric_time_limit_is_a_usage_error() {
    let d = tempfile::tempdir().unwrap();
    let mut c = Command::new(EXE);
    c.env("MOAI_TEST_MACHINE", ROOMY)
        .args(["heavy-slot-acquire", "--max", "1", "--name", "z", "--dir"])
        .arg(d.path())
        .args(["--time-limit", "soon", "--", "true"]);
    let out = run(c);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
}

/// Item 3 (leader's numbers, #2677 comment 6850581277): below 50 GB free or above 80 % swap
/// use nothing starts — exit 75 with the measured values, the command does not run and the
/// slot folder is not even created. The edges 50 GB and 80 % still start; a caller's flag only
/// tightens a limit, so the old `--min-free-gb 0 --max-swap-pct 100` no longer turns them off
/// (#2930 R-2) — only `limits.json` beside the slots does.
#[test]
fn a_machine_over_the_limits_starts_nothing() {
    let m = tempfile::tempdir().unwrap();
    let ran = m.path().join("ran");
    let touch = format!("touch '{}'", ran.display());
    for (machine, file, extra, starts, says) in [
        (
            "free_gb=49,swap_pct=0",
            None,
            &[][..],
            false,
            "disk free 49.0 GB",
        ),
        ("free_gb=50,swap_pct=0", None, &[][..], true, ""),
        (
            "free_gb=1000,swap_pct=81",
            None,
            &[][..],
            false,
            "swap use 81% is above 80%",
        ),
        ("free_gb=1000,swap_pct=80", None, &[][..], true, ""),
        (
            "free_gb=1,swap_pct=100",
            Some(r#"{"min_free_gb":0,"max_swap_pct":100}"#),
            &[][..],
            true,
            "",
        ),
        (
            "free_gb=1,swap_pct=0",
            None,
            &["--min-free-gb", "0", "--max-swap-pct", "100"][..],
            false,
            "below 50 GB",
        ),
        (
            "free_gb=60,swap_pct=0",
            None,
            &["--min-free-gb", "61"][..],
            false,
            "below 61 GB",
        ),
    ] {
        let _ = fs::remove_file(&ran);
        let d = tempfile::tempdir().unwrap();
        let slots = d.path().join("slots");
        if let Some(body) = file {
            fs::create_dir_all(&slots).unwrap();
            fs::write(slots.join("limits.json"), body).unwrap();
        }
        let mut c = Command::new(EXE);
        c.env("MOAI_TEST_MACHINE", machine)
            .args([
                "heavy-slot-acquire",
                "--max",
                "1",
                "--name",
                "lane-l",
                "--dir",
            ])
            .arg(&slots)
            .args(extra)
            .args(["--", "sh", "-c", &touch]);
        let out = run(c);
        if starts {
            assert_eq!(out.status.code(), Some(0), "{machine}: {}", text(&out));
            assert!(ran.exists(), "{machine}");
        } else {
            assert_eq!(out.status.code(), Some(75), "{machine}: {}", text(&out));
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(err.contains(says), "{machine}: {err}");
            assert!(err.contains("lane-l not started"), "{machine}: {err}");
            assert!(!ran.exists(), "{machine}: ran anyway");
            assert!(!slots.exists(), "{machine}: slot folder created");
        }
    }
}

/// The `machine` text `heavy-slot-status` answers on the machine `machine` describes.
fn status_machine(dir: &Path, machine: &str) -> String {
    let out = Command::new(EXE)
        .env("MOAI_TEST_MACHINE", machine)
        .args(["heavy-slot-status", "--dir"])
        .arg(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v["result"]["machine"].as_str().unwrap().to_string()
}

/// C-1193: where macOS gives a second reading, the status text and a disk refusal show both
/// values in one decimal unit.
#[test]
fn status_and_a_disk_refusal_show_both_values() {
    const BOTH: &str = "disk free 49.0 GB (120.0 GB with what macOS can reclaim) at ";
    let machine = "free_gb=49,reclaim_gb=120,swap_pct=0";
    let d = tempfile::tempdir().unwrap();
    let status = status_machine(d.path(), machine);
    assert!(status.contains(BOTH), "{status}");

    let ran = d.path().join("ran");
    let out = run(limited(&d.path().join("slots"), machine, &[], &ran));
    assert_eq!(out.status.code(), Some(75), "{}", text(&out));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("disk free 49.0 GB at "), "{err}");
    assert!(err.contains("is below 50 GB"), "{err}");
    assert!(err.contains(BOTH), "{err}");
    assert!(!ran.exists(), "ran anyway");
}

/// C-1193: the floor is judged on the space free now alone, however much macOS could reclaim.
#[test]
fn a_reclaimable_value_never_moves_the_floor() {
    for (machine, flags, starts) in [
        ("free_gb=49,reclaim_gb=500,swap_pct=0", &[][..], false),
        ("free_gb=50,reclaim_gb=500,swap_pct=0", &[][..], true),
        (
            "free_gb=59,reclaim_gb=500,swap_pct=0",
            &["--min-free-gb", "60"][..],
            false,
        ),
    ] {
        let d = tempfile::tempdir().unwrap();
        let ran = d.path().join("ran");
        let out = run(limited(&d.path().join("slots"), machine, flags, &ran));
        assert_eq!(
            out.status.code(),
            Some(if starts { 0 } else { 75 }),
            "{machine}: {}",
            text(&out)
        );
        assert_eq!(ran.exists(), starts, "{machine}");
    }
}

/// C-1193: without a usable second reading (none, 0, or less than what is free now) the
/// machine text is the one-value text in GiB.
#[test]
fn without_a_second_value_the_machine_text_is_unchanged() {
    let d = tempfile::tempdir().unwrap();
    for machine in [
        "free_gb=49,swap_pct=0",
        "free_gb=49,reclaim_gb=0,swap_pct=0",
        "free_gb=49,reclaim_gb=48,swap_pct=0",
    ] {
        let status = status_machine(d.path(), machine);
        let want = format!("; disk free 45.6 GiB at {}", d.path().display());
        assert!(status.starts_with("load "), "{machine}: {status}");
        assert!(status.ends_with(&want), "{machine}: {status}");
    }
}

/// SPEC-20261217-check-tool-rules REQ-5..REQ-7: while the user's live process count reaches
/// `limit * max_proc_pct / 100` of the user's process limit a slot refuses like the disk rule,
/// naming the measured count and the limit; under the line, without the key, and without the
/// readings the run starts.
#[test]
fn a_machine_at_the_process_limit_starts_nothing_with_the_key() {
    let m = tempfile::tempdir().unwrap();
    let ran = m.path().join("ran");
    let touch = format!("touch '{}'", ran.display());
    for (machine, file, starts, says) in [
        (
            "free_gb=1000,swap_pct=0,procs=390,proc_limit=400",
            Some(r#"{"max_proc_pct":90}"#),
            false,
            "user processes 390 of the limit 400",
        ),
        (
            // 90% of 400 is 360: exactly at the line refuses (REQ-5 says "reaches").
            "free_gb=1000,swap_pct=0,procs=360,proc_limit=400",
            Some(r#"{"max_proc_pct":90}"#),
            false,
            "reach the max_proc_pct 90% line of 360",
        ),
        (
            // One under the line starts.
            "free_gb=1000,swap_pct=0,procs=359,proc_limit=400",
            Some(r#"{"max_proc_pct":90}"#),
            true,
            "",
        ),
        (
            // The key absent keeps the rule off (REQ-7).
            "free_gb=1000,swap_pct=0,procs=399,proc_limit=400",
            None,
            true,
            "",
        ),
        (
            // A machine that gives no readings keeps the rule off (REQ-6).
            "free_gb=1000,swap_pct=0",
            Some(r#"{"max_proc_pct":90}"#),
            true,
            "",
        ),
    ] {
        let _ = fs::remove_file(&ran);
        let d = tempfile::tempdir().unwrap();
        let slots = d.path().join("slots");
        if let Some(body) = file {
            fs::create_dir_all(&slots).unwrap();
            fs::write(slots.join("limits.json"), body).unwrap();
        }
        let mut c = Command::new(EXE);
        c.env("MOAI_TEST_MACHINE", machine)
            .args([
                "heavy-slot-acquire",
                "--max",
                "1",
                "--name",
                "lane-l",
                "--dir",
            ])
            .arg(&slots)
            .args(["--", "sh", "-c", &touch]);
        let out = run(c);
        if starts {
            assert_eq!(out.status.code(), Some(0), "{machine}: {}", text(&out));
            assert!(ran.exists(), "{machine}");
        } else {
            assert_eq!(out.status.code(), Some(75), "{machine}: {}", text(&out));
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(err.contains(says), "{machine}: {err}");
            assert!(err.contains("lane-l not started"), "{machine}: {err}");
            assert!(!ran.exists(), "{machine}: ran anyway");
            // The folder may hold the limits file itself; the refusal must have taken no
            // slot and created no waiting folder.
            assert!(
                !slots.join("slot-1").exists() && !slots.join("waiting").exists(),
                "{machine}: slot folder used"
            );
        }
    }
}

/// SPEC-20261217-check-tool-rules REQ-7: a `max_proc_pct` that is not a whole number from 0 to
/// 100 is refused before anything runs, like the other keys, and the refusal names the key.
#[test]
fn a_bad_max_proc_pct_refuses_the_settings() {
    for body in [
        r#"{"max_proc_pct":101}"#,
        r#"{"max_proc_pct":-5}"#,
        r#"{"max_proc_pct":"high"}"#,
    ] {
        let d = tempfile::tempdir().unwrap();
        let slots = d.path().join("slots");
        fs::create_dir_all(&slots).unwrap();
        fs::write(slots.join("limits.json"), body).unwrap();
        let mut c = Command::new(EXE);
        c.env("MOAI_TEST_MACHINE", "free_gb=1000")
            .args([
                "heavy-slot-acquire",
                "--max",
                "1",
                "--name",
                "lane-l",
                "--dir",
            ])
            .arg(&slots)
            .args(["--", "true"]);
        let out = run(c);
        assert_eq!(out.status.code(), Some(125), "{body}: {}", text(&out));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("max_proc_pct"), "{body}: {err}");
    }
}

/// SPEC-20261121-moai-name slice 3: the machine seam is `MOAI_TEST_MACHINE`; the earlier name
/// (the same words with `CLI_` in front of `TEST_`) is read nowhere. A starved machine given
/// under the new name refuses the run and the refusal shows the number; the same value given
/// only under the earlier name is not shown, so the real machine decides and 37 GB free is not
/// what it reports. The earlier name is joined at run time so this file does not spell it.
#[test]
fn the_earlier_test_machine_name_is_not_read() {
    let earlier = concat!("MOAI_CLI_", "TEST_MACHINE");
    let starved = "free_gb=37,swap_pct=0";
    for (name, read) in [("MOAI_TEST_MACHINE", true), (earlier, false)] {
        let d = tempfile::tempdir().unwrap();
        let slots = d.path().join("slots");
        let mut c = Command::new(EXE);
        c.env_remove("MOAI_TEST_MACHINE")
            .env_remove(earlier)
            .env(name, starved)
            .args([
                "heavy-slot-acquire",
                "--max",
                "1",
                "--name",
                "lane-n",
                "--dir",
            ])
            .arg(&slots)
            .args(["--", "true"]);
        let out = run(c);
        let err = String::from_utf8_lossy(&out.stderr);
        if read {
            assert_eq!(out.status.code(), Some(75), "{name}: {}", text(&out));
            assert!(err.contains("disk free 37.0 GB"), "{name}: {err}");
        } else {
            assert!(
                !err.contains("disk free 37.0 GB"),
                "the earlier name {name} was read: {err}"
            );
        }
    }
}

/// Card C-88: a machine that reports memory pressure (macOS: `pressure=` and `mem_free_pct=`
/// in the test seam) is judged on it, not on swap — macOS keeps pages swapped long after the
/// pressure drops (measured 2026-11-17: swap 99 % used at pressure level 2 and 37 % free). The
/// edges: level 2 starts and level 4 (critical) is refused; 10 % free starts and 9 % is
/// refused; `min_mem_free_pct` in `limits.json` or `--min-mem-free-pct` moves the free edge,
/// a flag only tightening it. The refusal names the reading and the limit, and shows swap for
/// information only. A machine without those readings (Linux) keeps the swap rule.
#[test]
fn macos_is_judged_on_memory_pressure_not_swap() {
    // The rows share nothing: each row gets its own tempdir with its own `ran` marker, so
    // they run side by side and no row reads another row's marker; every assertion stays
    // inside its own row thread.
    // @cc:careful a new row must keep its own tempdir and `ran` marker path — a shared
    // marker lets a parallel row read another row's `ran`.
    let rows = [
        // The measured machine of 2026-11-17 starts.
        (
            "free_gb=1000,swap_pct=99,pressure=2,mem_free_pct=37",
            None,
            &[][..],
            true,
            &[][..],
        ),
        (
            "free_gb=1000,swap_pct=0,pressure=2,mem_free_pct=10",
            None,
            &[][..],
            true,
            &[][..],
        ),
        // Level 3 is the last value under the critical level: it starts (AUDIT B1).
        (
            "free_gb=1000,swap_pct=99,pressure=3,mem_free_pct=37",
            None,
            &[][..],
            true,
            &[][..],
        ),
        (
            "free_gb=1000,swap_pct=99,pressure=4,mem_free_pct=37",
            None,
            &[][..],
            false,
            &[
                "memory pressure level 4 is at the critical level 4",
                "swap use 99% (shown only; not a limit on macOS)",
            ][..],
        ),
        (
            "free_gb=1000,swap_pct=99,pressure=2,mem_free_pct=9",
            None,
            &[][..],
            false,
            &[
                "memory free 9% is below 10%",
                "swap use 99% (shown only; not a limit on macOS)",
            ][..],
        ),
        // One reading alone decides; the missing one never refuses (SPEC REQ-9).
        (
            "free_gb=1000,swap_pct=99,pressure=4",
            None,
            &[][..],
            false,
            &[
                "memory pressure level 4 is at the critical level 4",
                "swap use 99% (shown only; not a limit on macOS)",
            ][..],
        ),
        (
            "free_gb=1000,swap_pct=99,pressure=2",
            None,
            &[][..],
            true,
            &[][..],
        ),
        (
            "free_gb=1000,swap_pct=99,mem_free_pct=9",
            None,
            &[][..],
            false,
            &[
                "memory free 9% is below 10%",
                "swap use 99% (shown only; not a limit on macOS)",
            ][..],
        ),
        (
            "free_gb=1000,swap_pct=99,mem_free_pct=37",
            None,
            &[][..],
            true,
            &[][..],
        ),
        // Both readings at once, and the disk reason before them.
        (
            "free_gb=49,swap_pct=0,pressure=4,mem_free_pct=9",
            None,
            &[][..],
            false,
            &["is below 50 GB; memory pressure level 4 is at the critical level 4; memory free 9% is below 10%; swap use 0% (shown only; not a limit on macOS)"][..],
        ),
        // The file moves the free edge, both ways; a looser flag loses to it.
        (
            "free_gb=1000,swap_pct=0,pressure=2,mem_free_pct=19",
            Some(r#"{"min_mem_free_pct":20}"#),
            &[][..],
            false,
            &["memory free 19% is below 20%"][..],
        ),
        (
            "free_gb=1000,swap_pct=0,pressure=2,mem_free_pct=20",
            Some(r#"{"min_mem_free_pct":20}"#),
            &["--min-mem-free-pct", "5"][..],
            true,
            &["--min-mem-free-pct 5 is looser than limits.json (20); using 20"][..],
        ),
        (
            "free_gb=1000,swap_pct=0,pressure=2,mem_free_pct=0",
            Some(r#"{"min_mem_free_pct":0}"#),
            &[][..],
            true,
            &[][..],
        ),
        // A stricter flag wins over the default 10.
        (
            "free_gb=1000,swap_pct=0,pressure=2,mem_free_pct=14",
            None,
            &["--min-mem-free-pct", "15"][..],
            false,
            &["memory free 14% is below 15%"][..],
        ),
        (
            "free_gb=1000,swap_pct=0,pressure=2,mem_free_pct=15",
            None,
            &["--min-mem-free-pct", "15"][..],
            true,
            &[][..],
        ),
        // The swap flag is not a limit on macOS.
        (
            "free_gb=1000,swap_pct=99,pressure=1,mem_free_pct=50",
            None,
            &["--max-swap-pct", "10"][..],
            true,
            &[][..],
        ),
        // Linux (no pressure readings): the swap rule is unchanged and the memory limit is
        // not applied.
        (
            "free_gb=1000,swap_pct=81",
            None,
            &["--min-mem-free-pct", "90"][..],
            false,
            &["swap use 81% is above 80%"][..],
        ),
        (
            "free_gb=1000,swap_pct=80",
            None,
            &["--min-mem-free-pct", "90"][..],
            true,
            &[][..],
        ),
    ];
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (machine, file, extra, starts, says) in rows {
            handles.push((
                machine,
                s.spawn(move || {
                    let d = tempfile::tempdir().unwrap();
                    let ran = d.path().join("ran");
                    let slots = d.path().join("slots");
                    if let Some(body) = file {
                        fs::create_dir_all(&slots).unwrap();
                        fs::write(slots.join("limits.json"), body).unwrap();
                    }
                    let touch = format!("touch '{}'", ran.display());
                    let mut c = Command::new(EXE);
                    c.env("MOAI_TEST_MACHINE", machine)
                        .args([
                            "heavy-slot-acquire",
                            "--max",
                            "1",
                            "--name",
                            "lane-p",
                            "--dir",
                        ])
                        .arg(&slots)
                        .args(extra)
                        .args(["--", "sh", "-c", &touch]);
                    let out = run(c);
                    let err = String::from_utf8_lossy(&out.stderr);
                    for want in says {
                        assert!(err.contains(want), "{machine} {extra:?}: {err}");
                    }
                    if starts {
                        assert_eq!(out.status.code(), Some(0), "{machine}: {}", text(&out));
                        assert!(ran.exists(), "{machine}");
                        assert!(!err.contains("swap use"), "{machine}: {err}");
                    } else {
                        assert_eq!(out.status.code(), Some(75), "{machine}: {}", text(&out));
                        assert!(err.contains("lane-p not started"), "{machine}: {err}");
                        assert!(!ran.exists(), "{machine}: ran anyway");
                        assert!(!slots.join("slot-0").exists(), "{machine}: slot written");
                    }
                }),
            ));
        }
        let mut failed = Vec::new();
        for (machine, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{machine}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing row(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// A slot folder with only `limits.json` in it (the folder the next caller reads).
/// #2930 item 6: a run that starts with less than 100 GB free prints one warning line on
/// stderr only — stdout and the exit code are the ones of a roomy machine; the refusal below
/// the floor is the old one, without the warning. The edges: 99 GB warns, 100 and 101 do not.
#[test]
fn a_start_under_100_gb_free_warns_once_on_stderr_only() {
    let m = tempfile::tempdir().unwrap();
    let ran = m.path().join("ran");
    let touch = format!("touch '{}'", ran.display());
    for (free, flags, starts, warns) in [
        ("49", &[][..], false, false),
        ("50", &[][..], true, true),
        ("99", &[][..], true, true),
        ("100", &[][..], true, false),
        ("101", &[][..], true, false),
        ("60", &["--min-free-gb", "61"][..], false, false),
        ("61", &["--min-free-gb", "61"][..], true, true),
    ] {
        let _ = fs::remove_file(&ran);
        let d = tempfile::tempdir().unwrap();
        let mut c = Command::new(EXE);
        c.env("MOAI_TEST_MACHINE", format!("free_gb={free},swap_pct=0"))
            .args([
                "heavy-slot-acquire",
                "--max",
                "1",
                "--name",
                "lane-w",
                "--dir",
            ])
            .arg(d.path().join("slots"))
            .args(flags)
            .args(["--", "sh", "-c", &touch]);
        let out = run(c);
        let (stdout, stderr) = (
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
        let lines = stderr
            .lines()
            .filter(|l| l.contains("free disk space is under 100 GB"))
            .count();
        assert_eq!(
            out.status.code(),
            Some(if starts { 0 } else { 75 }),
            "{free}: {stderr}"
        );
        assert_eq!(ran.exists(), starts, "{free}");
        assert_eq!(lines, usize::from(warns), "{free} {flags:?}: {stderr}");
        assert!(!stdout.contains("under 100 GB"), "{free}: stdout {stdout}");
        if warns {
            let floor = flags.get(1).copied().unwrap_or("50");
            let want = format!(
                "heavy-slot: free disk space is under 100 GB (disk free {free}.0 GB at {}); the floor is {floor} GB",
                std::env::current_dir().unwrap().display()
            );
            assert!(stderr.lines().any(|l| l == want), "{free}: {stderr}");
        }
    }
}

fn limits_dir(body: &str) -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let slots = d.path().join("slots");
    fs::create_dir_all(&slots).unwrap();
    fs::write(slots.join("limits.json"), body).unwrap();
    (d, slots)
}

/// One caller on `machine` with `flags`, running `touch <ran>`.
fn limited(slots: &Path, machine: &str, flags: &[&str], ran: &Path) -> Command {
    let mut c = Command::new(EXE);
    c.env("MOAI_TEST_MACHINE", machine)
        .args([
            "heavy-slot-acquire",
            "--max",
            "2",
            "--name",
            "lane-f",
            "--dir",
        ])
        .arg(slots)
        .args(flags)
        .args(["--", "sh", "-c", &format!("touch '{}'", ran.display())]);
    c
}

/// #2930 R-2: `<slots>/limits.json` sets the machine's limits, and a caller's flag wins only
/// when it is stricter. Each pair is the edge: the first value refused (75, nothing run, no
/// slot written) and the first that starts.
#[test]
fn a_limits_file_beside_the_slots_wins_when_stricter() {
    let m = tempfile::tempdir().unwrap();
    let ran = m.path().join("ran");
    let pairs = [
        // The file's 50 GB beats the caller's 0.
        (
            r#"{"min_free_gb":50}"#,
            &["--min-free-gb", "0"][..],
            "free_gb=49,swap_pct=0",
            "free_gb=50,swap_pct=0",
            "below 50 GB",
        ),
        // No flag: the file's own 60 GB, above the default 50.
        (
            r#"{"min_free_gb":60}"#,
            &[][..],
            "free_gb=59,swap_pct=0",
            "free_gb=60,swap_pct=0",
            "below 60 GB",
        ),
        // The caller's 61 GB is stricter than the file's 50: the caller wins.
        (
            r#"{"min_free_gb":50}"#,
            &["--min-free-gb", "61"][..],
            "free_gb=60,swap_pct=0",
            "free_gb=61,swap_pct=0",
            "below 61 GB",
        ),
        // The file's 80 % beats the caller's 100 %.
        (
            r#"{"max_swap_pct":80}"#,
            &["--max-swap-pct", "100"][..],
            "free_gb=1000,swap_pct=81",
            "free_gb=1000,swap_pct=80",
            "swap use 81% is above 80%",
        ),
    ];
    // The pairs share nothing (each pair builds its own slots folder and its own `ran`
    // marker), so they run side by side; the refused run and the passing run of one pair
    // share that pair's folder, so they stay serial inside their thread.
    // @cc:careful the two runs of a pair share the pair's slots folder and marker and must
    // stay in one thread; only whole pairs are independent.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (file, flags, refused, starts, says) in pairs {
            handles.push((
                (file, flags),
                s.spawn(move || {
                    let (_d, slots) = limits_dir(file);
                    let pair = tempfile::tempdir().unwrap();
                    let ran = pair.path().join("ran");
                    let out = run(limited(&slots, refused, flags, &ran));
                    assert_eq!(
                        out.status.code(),
                        Some(75),
                        "{file} {flags:?}: {}",
                        text(&out)
                    );
                    assert!(
                        text(&out).contains(says),
                        "{file} {flags:?}: {}",
                        text(&out)
                    );
                    assert!(!ran.exists(), "{file} {flags:?}: ran anyway");
                    assert!(
                        !slots.join("slot-0").exists(),
                        "{file} {flags:?}: slot written"
                    );
                    let out = run(limited(&slots, starts, flags, &ran));
                    assert_eq!(
                        out.status.code(),
                        Some(0),
                        "{file} {flags:?}: {}",
                        text(&out)
                    );
                    assert!(ran.exists(), "{file} {flags:?}: did not run");
                }),
            ));
        }
        let mut failed = Vec::new();
        for ((file, flags), h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{file} {flags:?}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing pair(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
    // A file looser than the caller's flag says so on stderr and uses the file's value.
    let (_d, slots) = limits_dir(r#"{"min_free_gb":50}"#);
    let out = run(limited(&slots, ROOMY, &["--min-free-gb", "0"], &ran));
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("--min-free-gb 0") && err.contains("50"),
        "{err}"
    );

    // `--max` is optional: no flag and no file runs with the default count.
    let d = tempfile::tempdir().unwrap();
    let _ = fs::remove_file(&ran);
    let mut c = Command::new(EXE);
    c.env("MOAI_TEST_MACHINE", ROOMY)
        .args(["heavy-slot-acquire", "--name", "lane-f", "--dir"])
        .arg(d.path())
        .args(["--", "sh", "-c", &format!("touch '{}'", ran.display())]);
    let out = run(c);
    assert_eq!(out.status.code(), Some(0), "no --max: {}", text(&out));
    assert!(ran.exists(), "no --max: did not run");

    // `{"max":1}` beats the caller's `--max 2`: with one holder running, the second caller
    // waits instead of taking slot 1.
    let (_d, slots) = limits_dir(r#"{"max":1}"#);
    let (s1, r1, s2) = (
        m.path().join("s1"),
        m.path().join("r1"),
        m.path().join("s2"),
    );
    let mut c = acquire(&slots, "2", "first", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let first = spawn(c);
    wait_for("first started", || s1.exists());
    let mut c = acquire(
        &slots,
        "2",
        "second",
        &["sh", "-c", &format!("touch '{}'", s2.display())],
    );
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let second = spawn(c);
    wait_for("second waiting", || {
        fs::read_dir(slots.join("waiting"))
            .map(|r| r.count() == 1)
            .unwrap_or(false)
    });
    assert!(!s2.exists(), "second ran while the only slot was held");
    assert!(!slots.join("slot-1").exists(), "slot 1 was created");
    fs::write(&r1, "").unwrap();
    let (a, b) = (first.finish(), second.finish());
    assert!(a.status.success(), "{}", text(&a));
    assert!(b.status.success(), "{}", text(&b));
    assert!(
        text(&b).contains("waiting 1 of 1 for 1 slot(s)"),
        "{}",
        text(&b)
    );
    assert!(s2.exists());
}

/// #2930 R-2: a `limits.json` that is not a plain file of at most 4096 bytes holding a known,
/// valid object is refused with 125 before anything runs or is written; exactly 4096 bytes is
/// still read.
#[test]
fn a_bad_limits_file_runs_nothing() {
    let m = tempfile::tempdir().unwrap();
    let ran = m.path().join("ran");
    let valid = m.path().join("valid.json");
    fs::write(&valid, r#"{"min_free_gb":0}"#).unwrap();
    let pad = |n: usize| {
        let head = r#"{"max":2}"#;
        format!("{head}{}", " ".repeat(n - head.len()))
    };
    type Plant<'a> = Box<dyn Fn(&Path) + 'a>;
    let cases: Vec<(&str, Plant)> = vec![
        (
            "symlink to a valid file",
            Box::new(|p: &Path| std::os::unix::fs::symlink(&valid, p).unwrap()),
        ),
        ("directory", Box::new(|p: &Path| fs::create_dir(p).unwrap())),
        (
            "max 0",
            Box::new(|p: &Path| fs::write(p, r#"{"max":0}"#).unwrap()),
        ),
        (
            "unknown key",
            Box::new(|p: &Path| fs::write(p, r#"{"max":2,"min_free":1}"#).unwrap()),
        ),
        (
            "invalid JSON",
            Box::new(|p: &Path| fs::write(p, "{max:2").unwrap()),
        ),
        (
            "4097 bytes",
            Box::new(move |p: &Path| fs::write(p, pad(4097)).unwrap()),
        ),
    ];
    for (what, plant) in cases {
        let d = tempfile::tempdir().unwrap();
        let slots = d.path().join("slots");
        fs::create_dir_all(&slots).unwrap();
        plant(&slots.join("limits.json"));
        let _ = fs::remove_file(&ran);
        let out = run(limited(&slots, ROOMY, &[], &ran));
        assert_eq!(out.status.code(), Some(125), "{what}: {}", text(&out));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("heavy-slot: refused") && err.contains("COMMAND did not run"),
            "{what}: {err}"
        );
        assert!(!ran.exists(), "{what}: ran anyway");
        assert!(!slots.join("slot-0").exists(), "{what}: slot written");
        assert!(!slots.join("waiting").exists(), "{what}: queue written");
    }
    // The edge: exactly 4096 bytes is read and used.
    let (_d, slots) = limits_dir(&pad(4096));
    let out = run(limited(&slots, ROOMY, &[], &ran));
    assert_eq!(out.status.code(), Some(0), "4096 bytes: {}", text(&out));
    assert!(ran.exists());
}

/// The machine is judged again after a wait: a waiter queued while the disk was fine does not
/// start once the disk ran low meanwhile, and its slot is free for the next caller.
#[test]
fn the_limits_are_judged_again_after_a_wait() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1, ran) = (
        m.path().join("s1"),
        m.path().join("r1"),
        m.path().join("ran"),
    );
    let machine = m.path().join("machine");
    fs::write(&machine, ROOMY).unwrap();
    let mut c = acquire(d.path(), "1", "first", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let first = spawn(c);
    wait_for("first started", || s1.exists());
    let mut c = acquire(
        d.path(),
        "1",
        "second",
        &["sh", "-c", &format!("touch '{}'", ran.display())],
    );
    c.env("MOAI_TEST_MACHINE", format!("@{}", machine.display()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let second = spawn(c);
    wait_for("second waiting", || {
        fs::read_dir(d.path().join("waiting"))
            .map(|r| r.count() == 1)
            .unwrap_or(false)
    });
    fs::write(&machine, "free_gb=3,swap_pct=0").unwrap();
    fs::write(&r1, "").unwrap();
    assert!(first.finish().status.success());
    let out = second.finish();
    assert_eq!(out.status.code(), Some(75), "{}", text(&out));
    assert!(text(&out).contains("disk free 3.0 GB"), "{}", text(&out));
    assert!(!ran.exists(), "started after the disk ran low");
    assert_eq!(status(d.path())["held"], serde_json::json!([]));
}

/// Item 4: a waiter whose parent process ends leaves the queue by itself — it removes its
/// waiting entry and exits without running the command, instead of waiting on for hours.
#[test]
fn a_waiter_whose_parent_ended_leaves_the_queue() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1) = (m.path().join("s1"), m.path().join("r1"));
    let (ran, pidfile, err) = (
        m.path().join("ran"),
        m.path().join("pid"),
        m.path().join("err"),
    );
    let mut c = acquire(d.path(), "1", "holder", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::null()).stderr(Stdio::null());
    let holder = spawn(c);
    wait_for("holder started", || s1.exists());
    // A parent shell starts the waiter in the background and ends once the waiter is queued
    // (ending before the waiter even started would make it a child of pid 1 from the start).
    let script = format!(
        "MOAI_TEST_MACHINE='{ROOMY}' '{EXE}' heavy-slot-acquire --max 1 --name orphan --dir '{dir}' -- touch '{}' 2>'{}' & echo $! > '{}'; while [ -z \"$(ls '{dir}/waiting')\" ]; do sleep 0.05; done",
        ran.display(),
        err.display(),
        pidfile.display(),
        dir = d.path().display(),
    );
    // Not `spawn`: killing the parent's group would kill the waiter too and hide what is tested.
    let st = Command::new("sh")
        .args(["-c", &script])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success());
    let pid: i32 = fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let _reap = KillOnDrop(pid);
    // SAFETY: kill(pid, 0) only probes whether the waiter still exists.
    wait_for(
        "the orphaned waiter ended",
        || unsafe { libc::kill(pid, 0) } != 0,
    );
    wait_for("its waiting entry is gone", || {
        fs::read_dir(d.path().join("waiting"))
            .map(|r| r.count() == 0)
            .unwrap_or(false)
    });
    assert!(!ran.exists(), "the orphan ran its command");
    let said = fs::read_to_string(&err).unwrap();
    assert!(said.contains("orphan left the queue"), "{said}");
    fs::write(&r1, "").unwrap();
    assert!(holder.finish().status.success());
}

/// B2 of audit 6855554250: without `--dir` two callers resolve the same default folder
/// `${XDG_CACHE_HOME:-~/.cache}/moai/heavy-slots` — with the variable set, set but empty (it
/// falls back to `~/.cache`; an empty value must not become a folder relative to the working
/// directory), and unset — and take turns in it. HOME, the cache variable and the working
/// directory are all temporary; the real HOME is never read. (The Python tool this once
/// shared the folder with was removed.)
#[test]
fn without_dir_two_callers_use_the_same_default_folder() {
    for case in ["set", "empty", "unset"] {
        let home = tempfile::tempdir().unwrap();
        let xdg = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let m = tempfile::tempdir().unwrap();
        let expected = match case {
            "set" => xdg.path().join("moai/heavy-slots"),
            _ => home.path().join(".cache/moai/heavy-slots"),
        };
        let env = |c: &mut Command| {
            c.clean_env()
                .env("PATH", std::env::var_os("PATH").unwrap_or_default())
                .env("HOME", home.path())
                .env("MOAI_TEST_MACHINE", ROOMY)
                .current_dir(work.path());
            match case {
                "set" => {
                    c.env("XDG_CACHE_HOME", xdg.path());
                }
                "empty" => {
                    c.env("XDG_CACHE_HOME", "");
                }
                _ => {}
            }
        };
        let (s1, r1, s2) = (
            m.path().join("s1"),
            m.path().join("r1"),
            m.path().join("s2"),
        );

        let mut st = Command::new(EXE);
        st.arg("heavy-slot-status");
        env(&mut st);
        let out = st.output().unwrap();
        assert!(out.status.success(), "{case}: {out:?}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            v["result"]["folder"].as_str().map(PathBuf::from),
            Some(expected.clone()),
            "{case}: status names another default folder"
        );

        let mut rs = Command::new(EXE);
        rs.args(["heavy-slot-acquire", "--max", "1", "--name", "rs", "--"])
            .args(["sh", "-c", &hold(&s1, &r1)]);
        env(&mut rs);
        rs.stdout(Stdio::piped()).stderr(Stdio::piped());
        let holder = spawn(rs);
        wait_for("holder started", || s1.exists());
        assert!(
            expected.join("slot-0").is_file(),
            "{case}: the slot is not in {}",
            expected.display()
        );
        assert!(
            !work.path().join("moai").exists() && !work.path().join("moai-cli").exists(),
            "{case}: a folder relative to the working directory was used"
        );
        let cache = expected.parent().unwrap().parent().unwrap();
        assert!(
            !cache.join("moai-cli").exists(),
            "{case}: something was made under the earlier folder"
        );

        // A second caller with the same environment waits in the same default folder.
        let mut second = Command::new(EXE);
        second
            .args(["heavy-slot-acquire", "--max", "1", "--name", "rs2", "--"])
            .args(["sh", "-c", &format!("touch '{}'", s2.display())]);
        env(&mut second);
        second.stdout(Stdio::piped()).stderr(Stdio::piped());
        let waiter = spawn(second);
        wait_for("the second caller waiting in the default folder", || {
            fs::read_dir(expected.join("waiting"))
                .map(|r| r.count() == 1)
                .unwrap_or(false)
        });
        assert!(!s2.exists(), "{case}: both ran at once");
        fs::write(&r1, "").unwrap();
        let (x, y) = (holder.finish(), waiter.finish());
        assert!(x.status.success(), "{case}: {}", text(&x));
        assert!(y.status.success(), "{case}: {}", text(&y));
        assert!(s2.exists(), "{case}: the second command never ran");
    }
}

/// Runs `args` of the product with a temporary HOME and `XDG_CACHE_HOME`, so the default slot
/// folder is `<cache>/moai/heavy-slots` and the real HOME cache is never read.
fn default_folder_run(home: &Path, cache: &Path, args: &[&str]) -> Output {
    let mut c = Command::new(EXE);
    c.clean_env()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", home)
        .env("XDG_CACHE_HOME", cache)
        .env("MOAI_TEST_MACHINE", ROOMY)
        .args(args);
    run(c)
}

/// The `result` of `heavy-slot-status` of the default folder.
fn default_status(home: &Path, cache: &Path) -> Value {
    let out = default_folder_run(home, cache, &["heavy-slot-status"]);
    assert!(out.status.success(), "{}", text(&out));
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["result"].clone()
}

/// Every file under `folder` with its bytes, in name order: what "untouched" means below.
fn snapshot(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    let mut todo = vec![folder.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                all.push((p.clone(), fs::read(&p).unwrap()));
            }
        }
    }
    all.sort();
    all
}

/// The default slot folder is the `moai` folder of the cache: an acquire without `--dir` makes
/// `<cache>/moai/heavy-slots/slot-0` and nothing under `<cache>/moai-cli`.
#[test]
fn the_default_folder_is_moai_and_nothing_is_made_under_the_earlier_one() {
    let (home, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let out = default_folder_run(
        home.path(),
        cache.path(),
        &[
            "heavy-slot-acquire",
            "--max",
            "1",
            "--name",
            "t",
            "--",
            "true",
        ],
    );
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        cache.path().join("moai/heavy-slots/slot-0").is_file(),
        "no slot in the moai folder"
    );
    assert!(
        !cache.path().join("moai-cli").exists(),
        "something was made under the earlier folder"
    );
    assert_eq!(
        default_status(home.path(), cache.path())["folder"],
        cache.path().join("moai/heavy-slots").display().to_string()
    );
}

/// The earlier folder's `limits.json` is the machine owner's safety limit: it is read (never
/// written) only while the default folder holds none, by the same rules, and only for the
/// default folder.
#[test]
fn the_earlier_limits_file_is_read_until_the_new_folder_has_one() {
    let (home, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let earlier = cache.path().join("moai-cli/heavy-slots");
    let newer = cache.path().join("moai/heavy-slots");
    fs::create_dir_all(&earlier).unwrap();
    fs::write(earlier.join("limits.json"), "{\"max\": 1}").unwrap();
    let before = snapshot(&earlier);

    // Only the earlier folder has a file: its `max` is the slot count.
    let st = default_status(home.path(), cache.path());
    assert_eq!(st["build_jobs_cap"]["slots"], 1, "{st}");
    assert!(!cache.path().join("moai").exists(), "status made a folder");

    // The default folder's own file wins once it exists.
    fs::create_dir_all(&newer).unwrap();
    fs::write(newer.join("limits.json"), "{\"max\": 2}").unwrap();
    let st = default_status(home.path(), cache.path());
    assert_eq!(st["build_jobs_cap"]["slots"], 2, "{st}");
    fs::remove_file(newer.join("limits.json")).unwrap();

    // Another folder named by `--dir` never reads the earlier file.
    let other = tempfile::tempdir().unwrap();
    assert_eq!(
        status(other.path())["build_jobs_cap"]["slots"],
        3,
        "--dir read the earlier folder's limits"
    );

    // The earlier folder is exactly as the fixture made it after all the reads above.
    assert_eq!(
        snapshot(&earlier),
        before,
        "something under the earlier folder changed"
    );

    // An earlier file that breaks the rules refuses a run in the default folder, as it would
    // in the new folder: exit 125 and the command did not run.
    fs::write(earlier.join("limits.json"), "{\"bogus\": 1}").unwrap();
    let ran = cache.path().join("ran");
    let out = default_folder_run(
        home.path(),
        cache.path(),
        &[
            "heavy-slot-acquire",
            "--name",
            "t",
            "--",
            "touch",
            &ran.display().to_string(),
        ],
    );
    assert_eq!(out.status.code(), Some(125), "{}", text(&out));
    assert!(!ran.exists(), "the command ran under a refused limits file");
    assert!(
        text(&out).contains("limits.json"),
        "the refusal names no file: {}",
        text(&out)
    );
}

/// `heavy-slot-status` of the default folder shows the slots an older build still holds in the
/// earlier folder (`earlier_folder`), so a person can see whether every lane has switched; a
/// default folder without an earlier one, and a run with `--dir`, carry no such key.
#[test]
fn status_lists_the_slots_held_in_the_earlier_folder() {
    let (home, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let st = default_status(home.path(), cache.path());
    assert!(
        st.get("earlier_folder").is_none(),
        "a key without an earlier folder: {st}"
    );

    let earlier = cache.path().join("moai-cli/heavy-slots");
    let m = tempfile::tempdir().unwrap();
    let (s1, r1) = (m.path().join("s1"), m.path().join("r1"));
    let mut c = acquire(&earlier, "1", "old-build", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let holder = spawn(c);
    wait_for("the old build holds its slot", || s1.exists());

    let st = default_status(home.path(), cache.path());
    assert_eq!(
        st["earlier_folder"]["folder"],
        earlier.display().to_string(),
        "{st}"
    );
    let held = st["earlier_folder"]["held"].as_array().unwrap();
    assert_eq!(held.len(), 1, "{st}");
    assert_eq!(held[0]["name"], "old-build", "{st}");
    assert!(
        st["held"].as_array().unwrap().is_empty(),
        "the earlier slot shows as held in the new folder: {st}"
    );
    assert!(
        status(&earlier).get("earlier_folder").is_none(),
        "--dir carries the key"
    );

    fs::write(&r1, "").unwrap();
    assert!(holder.finish().status.success());
    let st = default_status(home.path(), cache.path());
    assert_eq!(
        st["earlier_folder"]["held"].as_array().map(Vec::len),
        Some(0),
        "{st}"
    );
}

/// The earlier folder's `limits.json` is still read when the default folder already exists but
/// holds none (a build of the new name made the folder before the owner moved the file): the
/// fallback is "no `limits.json` in the default folder", not "no default folder".
#[test]
fn the_earlier_limits_apply_while_the_new_folder_exists_without_limits() {
    let (home, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let earlier = cache.path().join("moai-cli/heavy-slots");
    let newer = cache.path().join("moai/heavy-slots");
    fs::create_dir_all(&earlier).unwrap();
    fs::write(earlier.join("limits.json"), "{\"max\": 1}").unwrap();
    fs::create_dir_all(&newer).unwrap();
    fs::write(newer.join("slot-0"), "").unwrap();
    let before = snapshot(&earlier);

    let st = default_status(home.path(), cache.path());
    assert_eq!(st["build_jobs_cap"]["slots"], 1, "{st}");
    assert!(
        !newer.join("limits.json").exists(),
        "a limits file was made"
    );
    assert_eq!(snapshot(&earlier), before, "the earlier folder changed");
}

/// An acquire in the default folder applies the earlier folder's limit to the run itself, not
/// only to what status prints: with an earlier `max` of 1 a second caller waits for the first.
#[test]
fn acquire_applies_the_earlier_limits_file_to_the_run() {
    let (home, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let earlier = cache.path().join("moai-cli/heavy-slots");
    fs::create_dir_all(&earlier).unwrap();
    fs::write(earlier.join("limits.json"), "{\"max\": 1}").unwrap();
    let before = snapshot(&earlier);
    let m = tempfile::tempdir().unwrap();
    let (s1, r1, s2) = (
        m.path().join("s1"),
        m.path().join("r1"),
        m.path().join("s2"),
    );
    let in_default_folder = |name: &str, body: &str| {
        let mut c = Command::new(EXE);
        c.clean_env()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", home.path())
            .env("XDG_CACHE_HOME", cache.path())
            .env("MOAI_TEST_MACHINE", ROOMY)
            .args(["heavy-slot-acquire", "--name", name, "--", "sh", "-c", body])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        spawn(c)
    };
    let first = in_default_folder("first", &hold(&s1, &r1));
    wait_for("first started", || s1.exists());
    let second = in_default_folder("second", &format!("touch '{}'", s2.display()));
    wait_for("second waiting", || {
        fs::read_dir(cache.path().join("moai/heavy-slots/waiting"))
            .map(|r| r.count() == 1)
            .unwrap_or(false)
    });
    assert!(!s2.exists(), "second ran although the earlier limit is 1");
    fs::write(&r1, "").unwrap();
    let (a, b) = (first.finish(), second.finish());
    assert!(a.status.success(), "{}", text(&a));
    assert!(b.status.success(), "{}", text(&b));
    assert!(s2.exists());
    assert!(
        text(&b).contains("waiting 1 of 1 for 1 slot(s)"),
        "{}",
        text(&b)
    );
    assert_eq!(snapshot(&earlier), before, "the earlier folder changed");
}

/// A repository `<root>/repo` with the worktrees `wt-one`, `wt-two` and `repo/.claude/worktrees/
/// agent-3`, a temporary HOME, a slot folder and a stub named `cargo` that does nothing.
struct BuildFx {
    _d: tempfile::TempDir,
    root: PathBuf,
    repo: PathBuf,
    home: PathBuf,
    slots: PathBuf,
    one: PathBuf,
    two: PathBuf,
    nested: PathBuf,
    cargo: PathBuf,
    /// The retired home build root under the fixture HOME (never made).
    build: PathBuf,
}

fn build_fx() -> BuildFx {
    use common::git::git;
    let d = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(d.path()).unwrap();
    let (repo, home, slots) = (root.join("repo"), root.join("home"), root.join("slots"));
    for p in [&repo, &home, &slots, &root.join("bin")] {
        fs::create_dir(p).unwrap();
    }
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(repo.join("f"), "x\n").unwrap();
    git(&repo, &["add", "f"]);
    git(
        &repo,
        &[
            "-c",
            "user.name=F",
            "-c",
            "user.email=f@example.invalid",
            "commit",
            "-q",
            "-m",
            "b",
        ],
    );
    let (one, two) = (root.join("wt-one"), root.join("wt-two"));
    let nested = repo.join(".claude/worktrees/agent-3");
    for (p, b) in [(&one, "one"), (&two, "two"), (&nested, "three")] {
        git(
            &repo,
            &["worktree", "add", "-q", "-b", b, p.to_str().unwrap()],
        );
    }
    let cargo = root.join("bin/cargo");
    common::write_executable(&cargo, "#!/bin/sh\nexit 0\n");
    BuildFx {
        _d: d,
        build: home.join(".moai/build"),
        root,
        repo,
        home,
        slots,
        one,
        two,
        nested,
        cargo,
    }
}

impl BuildFx {
    /// `heavy-slot-acquire` of `program` run in `cwd` with HOME `home` (none: unset, and the
    /// USERPROFILE stand-in is set to the fixture HOME) and `target` as `CARGO_TARGET_DIR`
    /// (none: unset); its stderr, after checking the command succeeded.
    fn stderr_of(
        &self,
        cwd: &Path,
        home: Option<&Path>,
        target: Option<&Path>,
        program: &Path,
    ) -> String {
        let mut c = acquire(&self.slots, "2", "agent-7", &[program.to_str().unwrap()]);
        c.current_dir(cwd);
        match home {
            Some(h) => c.env("HOME", h),
            None => c.env_remove("HOME").env("USERPROFILE", &self.home),
        };
        match target {
            Some(t) => c.env("CARGO_TARGET_DIR", t),
            None => c.env_remove("CARGO_TARGET_DIR"),
        };
        let out = run(c);
        assert!(out.status.success(), "{}", text(&out));
        String::from_utf8_lossy(&out.stderr).into_owned()
    }
}

/// A wrapped `cargo` builds in its worktree's own `target/`: it is warned about when
/// `CARGO_TARGET_DIR` names the retired per-lane folder, a folder under the retired home build
/// root under HOME (this worktree's own old folder included) or a folder inside
/// another worktree. An unset or empty value, this worktree's own `target/`, a relative `target`
/// and any other folder say nothing, and neither does another command. The warning is one line
/// that names the folder, the reason and the worktree's own `target/`, and the command still
/// runs. A stub named `cargo` stands in for cargo.
#[test]
fn a_cargo_run_is_warned_about_a_retired_or_foreign_build_folder() {
    let f = build_fx();
    let build = f.build.clone();
    let silent: Vec<(&Path, Option<PathBuf>)> = vec![
        (&f.one, None),
        (&f.one, Some(PathBuf::new())),
        (&f.one, Some(f.one.join("target"))),
        (&f.one, Some(PathBuf::from("target"))),
        (&f.nested, Some(f.nested.join("target"))),
        // Not a folder the plan names: unchanged, it is not warned about.
        (&f.one, Some(f.root.join("elsewhere-target"))),
    ];
    for (cwd, target) in silent {
        let err = f.stderr_of(cwd, Some(&f.home), target.as_deref(), &f.cargo);
        assert!(!err.contains("CARGO_TARGET_DIR"), "{target:?}: {err}");
    }
    let foreign = |w: &Path| format!("inside the worktree {}", w.display());
    let retired_home = format!("inside the retired home build root {}", build.display());
    for (cwd, target, says) in [
        (
            &f.one,
            f.root.join("moai-rc-target-agent-7"),
            "the retired per-lane folder".to_string(),
        ),
        (&f.one, build.join("repo-wt-one"), retired_home.clone()),
        (&f.one, build.join("repo-wt-two"), retired_home.clone()),
        (&f.nested, build.join("repo-agent-3"), retired_home.clone()),
        (&f.one, f.repo.join("target"), foreign(&f.repo)),
        (&f.nested, f.repo.join("target"), foreign(&f.repo)),
        (&f.nested, f.two.join("target"), foreign(&f.two)),
    ] {
        let err = f.stderr_of(cwd, Some(&f.home), Some(&target), &f.cargo);
        assert!(
            err.contains(&format!(
                "heavy-slot: CARGO_TARGET_DIR {}",
                target.display()
            )),
            "{target:?}: {err}"
        );
        assert!(err.contains(&says), "{target:?}: {err}");
        assert!(
            err.contains(&format!(
                "builds in its own target/ ({}/target)",
                cwd.display()
            )),
            "{err}"
        );
        assert!(err.contains("unset CARGO_TARGET_DIR"), "{err}");
        assert!(
            !err.contains("this worktree's build folder"),
            "the former advice is gone: {err}"
        );
        let lines = err
            .lines()
            .filter(|l| l.contains("CARGO_TARGET_DIR"))
            .count();
        assert_eq!(lines, 1, "one line: {err}");
    }
    // Not cargo: nothing to say, whatever the folder.
    let other = f.root.join("bin/not-cargo");
    common::write_executable(&other, "#!/bin/sh\nexit 0\n");
    let err = f.stderr_of(&f.one, Some(&f.home), Some(&f.repo.join("target")), &other);
    assert!(!err.contains("CARGO_TARGET_DIR"), "{err}");
    // Off Windows USERPROFILE is never the home: with HOME unset, a folder under the build
    // root of USERPROFILE is no retired home folder, while another worktree's folder is still
    // found without a HOME.
    let err = f.stderr_of(&f.one, None, Some(&build.join("repo-wt-one")), &f.cargo);
    assert!(!err.contains("CARGO_TARGET_DIR"), "{err}");
    let err = f.stderr_of(&f.one, None, Some(&f.repo.join("target")), &f.cargo);
    assert!(err.contains(&foreign(&f.repo)), "{err}");
}

/// The wrapper makes nothing under HOME: with the retired build folder named in
/// `CARGO_TARGET_DIR` and with no HOME, the temporary HOME stays empty.
#[test]
fn heavy_slot_acquire_makes_nothing_under_home() {
    let f = build_fx();
    let retired = f.build.join("repo-wt-one");
    for home in [Some(f.home.as_path()), None] {
        let err = f.stderr_of(&f.one, home, Some(&retired), &f.cargo);
        assert_eq!(
            err.contains("retired home build root"),
            home.is_some(),
            "{home:?}: {err}"
        );
        let held: Vec<_> = fs::read_dir(&f.home).unwrap().flatten().collect();
        assert!(held.is_empty(), "{home:?}: HOME holds {held:?}");
    }
}

/// N1 and N2 of the audit of SPEC-20261123-lane-env-own-target: with the state folder of the
/// fixture HOME a link to another folder, the retired home build root is recognised both by the
/// real path of that link's target (the resolved root) and by the value as written (under `f.build`),
/// also when a link inside the root leads out of it. Each way is pinned by its own value: the
/// resolved root alone misses the last one, the written root alone misses the first. The
/// wrapper makes nothing in the folder the link leads to.
#[cfg(unix)]
#[test]
fn a_home_moai_link_is_followed_and_the_value_as_written_is_kept() {
    let f = build_fx();
    let real = f.root.join("moai-real");
    let outside = f.root.join("outside-build");
    fs::create_dir_all(real.join("build")).unwrap();
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&real, f.build.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&outside, real.join("build/leads-out")).unwrap();
    let held = |dir: &Path| -> Vec<PathBuf> {
        let mut v: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        v.sort();
        v
    };
    let (home_before, real_before, build_before) =
        (held(&f.home), held(&real), held(&real.join("build")));

    // Written under the link: the root is the resolved one, the value is shown as the folder.
    let under_link = f.build.join("repo-wt-one");
    let err = f.stderr_of(&f.one, Some(&f.home), Some(&under_link), &f.cargo);
    assert!(err.contains("inside the retired home build root"), "{err}");
    // Written by the real path of the link's target: only the resolved root knows it.
    let by_real_path = real.join("build/repo-wt-one");
    let err = f.stderr_of(&f.one, Some(&f.home), Some(&by_real_path), &f.cargo);
    assert!(
        err.contains(&format!(
            "inside the retired home build root {}",
            real.join("build").display()
        )),
        "{err}"
    );
    // Written under the root, with a link inside it leading out: only the value as written
    // knows it, and the warning shows the value and the root as written.
    let leads_out = f.build.join("leads-out");
    let err = f.stderr_of(&f.one, Some(&f.home), Some(&leads_out), &f.cargo);
    assert!(
        err.contains(&format!(
            "heavy-slot: CARGO_TARGET_DIR {} is ",
            leads_out.display()
        )),
        "{err}"
    );
    assert!(
        err.contains(&format!(
            "inside the retired home build root {}",
            f.build.display()
        )),
        "{err}"
    );
    // The folder the link leads out to is no retired folder when it is named by its own path.
    let err = f.stderr_of(&f.one, Some(&f.home), Some(&outside), &f.cargo);
    assert!(!err.contains("CARGO_TARGET_DIR"), "{err}");

    assert_eq!(held(&f.home), home_before, "HOME changed");
    assert_eq!(held(&real), real_before, "the link's target changed");
    assert_eq!(
        held(&real.join("build")),
        build_before,
        "the build root changed"
    );
    assert!(
        held(&outside).is_empty(),
        "the folder the link leads out to changed"
    );
}

// SPEC-20261126-heavy-slot-cpu-free: the CPU headroom rule. The CPU reading comes from the
// debug-only `MOAI_TEST_MACHINE` keys `cpu_free_pct` and `cpu_cores`; every case here uses a
// temporary slot folder (`--dir`), a temporary HOME and the injected machine, never the real
// slot folder, the real `limits.json` or the real CPU.

/// The longest a case waits for the wrapper to print or to end: a bound for a failing run, not a
/// pace (a passing run is much quicker).
const CPU_BOUND: Duration = Duration::from_secs(20);
/// How long a held-back caller is watched to see that it still has not started.
const CPU_STAYS: Duration = Duration::from_secs(2);

/// The injected machine: roomy disk and swap, `pct` percent of the CPU free, 8 cores.
fn cpu_machine(pct: u32) -> String {
    format!("{ROOMY},cpu_free_pct={pct},cpu_cores=8")
}

/// `heavy-slot-status` of `dir` on the injected `machine` (`None` leaves the variable unset),
/// with a temporary HOME; the `result` object of the answer.
fn cpu_status(dir: &Path, machine: Option<&str>) -> Value {
    let home = tempfile::tempdir().unwrap();
    let mut c = Command::new(EXE);
    c.env("HOME", home.path())
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .args(["heavy-slot-status", "--dir"])
        .arg(dir);
    match machine {
        Some(m) => c.env("MOAI_TEST_MACHINE", m),
        None => c.env_remove("MOAI_TEST_MACHINE"),
    };
    let out = c.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["operation"], "heavy_slot.status", "{v}");
    v["result"].clone()
}

/// A real `heavy-slot-acquire --max 1 -- touch <marker>` whose stdout and stderr go to files, so
/// a case can read what it printed while it still waits. The wrapper's group is killed on drop.
struct CpuCaller {
    run: Spawned,
    out: PathBuf,
    err: PathBuf,
}

/// A caller named `name` on the injected `machine` (a text, or `@<file>`), judged against the
/// limits file already in `slots` (or none); logs and its temporary HOME live under `logs`.
fn cpu_caller(slots: &Path, machine: &str, name: &str, marker: &Path, logs: &Path) -> CpuCaller {
    let home = logs.join("home");
    fs::create_dir_all(&home).unwrap();
    let (out, err) = (
        logs.join(format!("{name}.out")),
        logs.join(format!("{name}.err")),
    );
    let mut c = Command::new(EXE);
    c.env("MOAI_TEST_MACHINE", machine)
        .env("HOME", &home)
        .env("XDG_CACHE_HOME", home.join("cache"))
        .args(["heavy-slot-acquire", "--max", "1", "--name", name, "--dir"])
        .arg(slots)
        .args(["--", "touch"])
        .arg(marker)
        .stdin(Stdio::null())
        .stdout(fs::File::create(&out).unwrap())
        .stderr(fs::File::create(&err).unwrap());
    CpuCaller {
        run: spawn(c),
        out,
        err,
    }
}

impl CpuCaller {
    fn stdout(&self) -> String {
        fs::read_to_string(&self.out).unwrap_or_default()
    }

    fn stderr(&self) -> String {
        fs::read_to_string(&self.err).unwrap_or_default()
    }

    /// Both streams, for a failure message.
    fn shown(&self) -> String {
        format!("stdout: {:?}\nstderr: {:?}", self.stdout(), self.stderr())
    }

    /// The wrapper's exit status when it has ended.
    fn exited(&mut self) -> Option<std::process::ExitStatus> {
        self.run.child.as_mut().unwrap().try_wait().unwrap()
    }

    /// The first stdout line holding `needle`, waiting (bounded) until it appears or the wrapper
    /// ends; `None` when neither happened in time or the wrapper ended without printing it.
    fn line_with(&mut self, needle: &str) -> Option<String> {
        let start = Instant::now();
        loop {
            let found = self
                .stdout()
                .lines()
                .find(|l| l.contains(needle))
                .map(str::to_owned);
            if found.is_some() || self.exited().is_some() || start.elapsed() > CPU_BOUND {
                return found;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The wrapper's exit status, waiting (bounded) for it; `None` when it did not end in time.
    fn end(&mut self) -> Option<std::process::ExitStatus> {
        let start = Instant::now();
        loop {
            if let Some(s) = self.exited() {
                return Some(s);
            }
            if start.elapsed() > CPU_BOUND {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Replaces the machine file in one step, so a reader never sees it half written.
fn set_machine_file(file: &Path, text: &str) {
    let next = file.with_extension("next");
    fs::write(&next, text).unwrap();
    fs::rename(&next, file).unwrap();
}

/// The seconds in `... waited <digits>s for CPU headroom ...`, `None` when the line has no such
/// text.
fn waited_secs(line: &str) -> Option<u64> {
    let rest = line.split_once("waited ")?.1;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || !rest[digits.len()..].starts_with("s for CPU headroom") {
        return None;
    }
    digits.parse().ok()
}

/// AC-1 (REQ-1): the status carries the four keys; given readings come back as given and the
/// limit is the default 0 when there is no limits file; nothing is held.
#[test]
fn cpu_ac1_status_reports_the_injected_cpu_reading_and_the_default_limit() {
    let d = tempfile::tempdir().unwrap();
    let v = cpu_status(d.path(), Some(&cpu_machine(37)));
    assert_eq!(v["cpu_free_pct"], 37, "{v}");
    assert_eq!(v["cpu_cores"], 8, "{v}");
    assert_eq!(v["min_cpu_free_pct"], 0, "{v}");
    assert_eq!(v["heavy_runs"], 0, "{v}");
}

/// AC-1 (REQ-1): a reading that is not given is `null` (the key is there), and the cores fall
/// back to the machine's logical CPUs, the number the status already uses for `build_jobs_cap`.
#[test]
fn cpu_ac1_a_reading_that_is_not_given_is_null_and_the_cores_are_the_machines() {
    let d = tempfile::tempdir().unwrap();
    let v = cpu_status(d.path(), Some(ROOMY));
    let keys = v.as_object().unwrap();
    assert!(
        keys.contains_key("cpu_free_pct"),
        "no cpu_free_pct key: {v}"
    );
    assert!(v["cpu_free_pct"].is_null(), "{v}");
    assert!(keys.contains_key("cpu_cores"), "no cpu_cores key: {v}");
    assert!(v["cpu_cores"].is_u64(), "cpu_cores is not a number: {v}");
    assert_eq!(v["cpu_cores"], v["build_jobs_cap"]["cpus"], "{v}");
}

/// AC-1 (REQ-1): a held slot counts in `heavy_runs`, and the count is back to 0 once it ends.
#[test]
fn cpu_ac1_a_held_slot_counts_in_heavy_runs() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1) = (m.path().join("s1"), m.path().join("r1"));
    let mut c = acquire(d.path(), "1", "holder", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let first = spawn(c);
    wait_for("holder started", || s1.exists());
    let v = cpu_status(d.path(), Some(&cpu_machine(37)));
    assert_eq!(v["heavy_runs"], 1, "{v}");
    fs::write(&r1, "").unwrap();
    assert!(first.finish().status.success());
    let v = cpu_status(d.path(), Some(&cpu_machine(37)));
    assert_eq!(v["heavy_runs"], 0, "{v}");
}

/// AC-1 (REQ-1): `heavy_runs` counts every held slot, one whose recorded pid is dead included.
#[test]
fn cpu_ac1_a_slot_held_by_a_dead_pid_counts_in_heavy_runs() {
    let d = tempfile::tempdir().unwrap();
    let mut gone = Command::new("true").spawn().unwrap();
    let dead = gone.id();
    gone.wait().unwrap();
    let _held = held_slot(d.path(), &format!(r#"{{"name":"gone","pid":{dead}}}"#));
    let v = cpu_status(d.path(), Some(&cpu_machine(37)));
    assert_eq!(v["heavy_runs"], 1, "{v}");
}

/// AC-2 (REQ-2, REQ-3): with a limit of 20 and a CPU free of 5 the caller prints a waiting line
/// with the reading and the limit, starts nothing while the reading stays low, and after the
/// reading rises to 90 it runs COMMAND, exits 0 and its exit line names the waited seconds.
#[test]
fn cpu_ac2_a_low_cpu_reading_holds_the_caller_back_until_it_rises() {
    let (_d, slots) = limits_dir(r#"{"min_cpu_free_pct":20}"#);
    let w = tempfile::tempdir().unwrap();
    let (machine, marker) = (w.path().join("machine"), w.path().join("ran"));
    set_machine_file(&machine, &cpu_machine(5));
    let mut caller = cpu_caller(
        &slots,
        &format!("@{}", machine.display()),
        "cpu2",
        &marker,
        w.path(),
    );

    let line = caller.line_with("waiting for CPU headroom");
    let line = line.unwrap_or_else(|| panic!("no waiting line was printed\n{}", caller.shown()));
    assert!(line.contains("cpu free 5%"), "{line}");
    assert!(line.contains("below 20%"), "{line}");

    std::thread::sleep(CPU_STAYS);
    assert!(
        caller.exited().is_none(),
        "ended while low\n{}",
        caller.shown()
    );
    assert!(!marker.exists(), "COMMAND ran while the CPU free was 5%");

    set_machine_file(&machine, &cpu_machine(90));
    let status = caller.end();
    assert!(
        status.is_some(),
        "still waiting after the rise\n{}",
        caller.shown()
    );
    assert_eq!(status.unwrap().code(), Some(0), "{}", caller.shown());
    assert!(marker.exists(), "COMMAND did not run\n{}", caller.shown());
    let err = caller.stderr();
    let exit_line = err
        .lines()
        .find(|l| l.starts_with("heavy-slot: cpu2 exited 0; "))
        .unwrap_or_else(|| panic!("no exit line\n{}", caller.shown()));
    assert!(waited_secs(exit_line).is_some(), "{exit_line}");
    let slot_line = err.lines().find(|l| l.contains("taken by cpu2"));
    assert!(
        slot_line.is_some_and(|l| l.contains("; cpu free 90% (limit 20%)")),
        "{}",
        caller.shown()
    );
}

/// AC-2 (REQ-3): a caller that did not wait gets no extra text on any stream.
#[test]
fn cpu_ac2_a_caller_that_did_not_wait_gets_no_cpu_text() {
    let (_d, slots) = limits_dir(r#"{"min_cpu_free_pct":20}"#);
    let w = tempfile::tempdir().unwrap();
    let marker = w.path().join("ran");
    let mut caller = cpu_caller(&slots, &cpu_machine(90), "cpu2", &marker, w.path());
    let status = caller.end();
    assert!(status.is_some(), "did not end\n{}", caller.shown());
    assert_eq!(status.unwrap().code(), Some(0), "{}", caller.shown());
    assert!(marker.exists(), "COMMAND did not run\n{}", caller.shown());
    assert!(
        caller
            .stderr()
            .lines()
            .any(|l| l.starts_with("heavy-slot: cpu2 exited 0; ")),
        "no exit line\n{}",
        caller.shown()
    );
    let (out, err) = (caller.stdout(), caller.stderr());
    assert!(!out.contains("waiting for CPU headroom"), "{out}");
    for (what, s) in [("stdout", &out), ("stderr", &err)] {
        assert!(!s.contains("for CPU headroom"), "{what}: {s}");
    }
}

/// AC-2 (REQ-2): on the real sampler a caller keeps waiting over many looks. macOS hands the
/// same tick counters to calls that follow each other closely, and a look with no new tick must
/// not read as headroom. One busy thread keeps the free share under the limit of 100. Ending a
/// caller that still waits starts nothing, and the next caller clears what it left in `waiting`.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn cpu_ac2_the_real_reading_keeps_a_caller_waiting() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let (_d, slots) = limits_dir(
        r#"{"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0,"min_cpu_free_pct":100}"#,
    );
    let w = tempfile::tempdir().unwrap();
    let marker = w.path().join("ran");
    let (out, err) = (w.path().join("out"), w.path().join("err"));
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let start = Instant::now();
            while !stop.load(Ordering::Relaxed) && start.elapsed() < CPU_BOUND * 2 {
                std::hint::spin_loop();
            }
        });
        let mut c = Command::new(EXE);
        c.env_remove("MOAI_TEST_MACHINE")
            .env("HOME", w.path())
            .args([
                "heavy-slot-acquire",
                "--max",
                "1",
                "--name",
                "real",
                "--dir",
            ])
            .arg(&slots)
            .args(["--", "touch"])
            .arg(&marker)
            .stdin(Stdio::null())
            .stdout(fs::File::create(&out).unwrap())
            .stderr(fs::File::create(&err).unwrap());
        let mut caller = CpuCaller {
            run: spawn(c),
            out: out.clone(),
            err: err.clone(),
        };
        let said = caller.line_with("waiting for CPU headroom");
        std::thread::sleep(CPU_STAYS);
        let (ended, ran) = (caller.exited(), marker.exists());
        stop.store(true, Ordering::Relaxed);
        assert!(said.is_some(), "no waiting line\n{}", caller.shown());
        assert!(
            ended.is_none() && !ran,
            "the wait ended while the limit was 100\n{}",
            caller.shown()
        );
        // SAFETY: kill(2) on the wrapper this test started and has not reaped.
        unsafe { libc::kill(caller.run.id() as i32, libc::SIGTERM) };
        let status = caller.end();
        assert_eq!(
            status.and_then(|s| std::os::unix::process::ExitStatusExt::signal(&s)),
            Some(libc::SIGTERM),
            "{}",
            caller.shown()
        );
        assert!(!marker.exists(), "COMMAND ran\n{}", caller.shown());
    });
    let left = || fs::read_dir(slots.join("waiting")).unwrap().count();
    assert_eq!(left(), 1, "the ended caller's waiting file");
    fs::write(slots.join("limits.json"), r#"{"min_cpu_free_pct":0}"#).unwrap();
    let out = run(acquire(&slots, "1", "next", &["true"]));
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(left(), 0, "{}", text(&out));
}

/// AC-3 (REQ-5): with no limits file the limit is 0, so a CPU free of 1 runs at once.
#[test]
fn cpu_ac3_a_the_default_limit_is_0_and_nothing_waits() {
    let d = tempfile::tempdir().unwrap();
    let v = cpu_status(d.path(), Some(&cpu_machine(90)));
    assert_eq!(v["min_cpu_free_pct"], 0, "{v}");

    let w = tempfile::tempdir().unwrap();
    let marker = w.path().join("ran");
    let mut caller = cpu_caller(d.path(), &cpu_machine(1), "dflt", &marker, w.path());
    let status = caller.end();
    assert_eq!(status.and_then(|s| s.code()), Some(0), "{}", caller.shown());
    assert!(marker.exists(), "COMMAND did not run\n{}", caller.shown());
    assert!(
        !caller.stdout().contains("waiting for CPU headroom"),
        "waited\n{}",
        caller.shown()
    );
}

/// The slot line of an ended caller on the injected `machine`, with `body` as the limits file
/// (`None`: no file).
fn cpu_slot_line(body: Option<&str>, machine: &str) -> String {
    let d = tempfile::tempdir().unwrap();
    if let Some(body) = body {
        fs::write(d.path().join("limits.json"), body).unwrap();
    }
    let w = tempfile::tempdir().unwrap();
    let marker = w.path().join("ran");
    let mut caller = cpu_caller(d.path(), machine, "seen", &marker, w.path());
    let status = caller.end();
    assert_eq!(status.and_then(|s| s.code()), Some(0), "{}", caller.shown());
    caller
        .stderr()
        .lines()
        .find(|l| l.contains("taken by seen"))
        .unwrap_or_else(|| panic!("no slot line\n{}", caller.shown()))
        .to_owned()
}

/// AC-8 (REQ-9): the slot line names the measured CPU free share and the limit it was held
/// against, or `rule off` when there is none; a machine that gives no reading adds nothing.
#[test]
fn cpu_ac8_the_slot_line_names_the_measured_cpu_free_share() {
    let off = cpu_slot_line(None, &cpu_machine(5));
    assert!(off.ends_with("; cpu free 5% (rule off)"), "{off}");
    let zero = cpu_slot_line(Some(r#"{"min_cpu_free_pct":0}"#), &cpu_machine(7));
    assert!(zero.ends_with("; cpu free 7% (rule off)"), "{zero}");
    let on = cpu_slot_line(Some(r#"{"min_cpu_free_pct":20}"#), &cpu_machine(90));
    assert!(on.ends_with("; cpu free 90% (limit 20%)"), "{on}");
    let none = cpu_slot_line(Some(r#"{"min_cpu_free_pct":20}"#), ROOMY);
    assert!(!none.contains("cpu free"), "{none}");
}

/// AC-8 (REQ-9): with the rule off the real machine is read once and the slot line shows it.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn cpu_ac8_the_real_reading_is_on_the_slot_line_with_the_rule_off() {
    let (_d, slots) = limits_dir(r#"{"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#);
    let mut c = acquire(&slots, "1", "seen", &["true"]);
    c.env_remove("MOAI_TEST_MACHINE");
    let out = run(c);
    assert!(out.status.success(), "{}", text(&out));
    let err = String::from_utf8_lossy(&out.stderr);
    let line = err
        .lines()
        .find(|l| l.contains("taken by seen"))
        .unwrap_or_default();
    assert!(
        line.contains("; cpu free ") && line.ends_with("% (rule off)"),
        "{}",
        text(&out)
    );
}

/// AC-3 (REQ-5): a file value wins over the default.
#[test]
fn cpu_ac3_b_a_limits_file_value_is_the_limit() {
    let (_d, slots) = limits_dir(r#"{"min_cpu_free_pct":30}"#);
    let v = cpu_status(&slots, Some(&cpu_machine(90)));
    assert_eq!(v["min_cpu_free_pct"], 30, "{v}");
}

/// AC-3 (REQ-2): the edge of the limit 20: a CPU free of 19 waits, 20 runs at once.
#[test]
fn cpu_ac3_c_a_cpu_free_of_19_waits_and_20_runs_at_once() {
    let (_d, slots) = limits_dir(r#"{"min_cpu_free_pct":20}"#);
    let w = tempfile::tempdir().unwrap();
    let marker = w.path().join("ran-19");
    let mut low = cpu_caller(&slots, &cpu_machine(19), "edge19", &marker, w.path());
    let line = low.line_with("waiting for CPU headroom");
    let line = line.unwrap_or_else(|| panic!("19 did not wait\n{}", low.shown()));
    assert!(line.contains("cpu free 19%"), "{line}");
    assert!(line.contains("below 20%"), "{line}");
    std::thread::sleep(CPU_STAYS);
    assert!(low.exited().is_none(), "19 ended\n{}", low.shown());
    assert!(!marker.exists(), "COMMAND ran at a CPU free of 19%");
    drop(low);

    let marker = w.path().join("ran-20");
    let mut edge = cpu_caller(&slots, &cpu_machine(20), "edge20", &marker, w.path());
    let status = edge.end();
    assert!(status.is_some(), "20 did not end\n{}", edge.shown());
    assert_eq!(status.unwrap().code(), Some(0), "{}", edge.shown());
    assert!(marker.exists(), "COMMAND did not run\n{}", edge.shown());
    assert!(
        !edge.stdout().contains("waiting for CPU headroom"),
        "20 waited\n{}",
        edge.shown()
    );
}

/// AC-3 (REQ-2): a limit of 0 switches the rule off; a CPU free of 1 still runs at once.
#[test]
fn cpu_ac3_d_a_limit_of_0_switches_the_rule_off() {
    let (_d, slots) = limits_dir(r#"{"min_cpu_free_pct":0}"#);
    let w = tempfile::tempdir().unwrap();
    let marker = w.path().join("ran");
    let mut caller = cpu_caller(&slots, &cpu_machine(1), "off", &marker, w.path());
    let status = caller.end();
    assert!(status.is_some(), "did not end\n{}", caller.shown());
    assert_eq!(status.unwrap().code(), Some(0), "{}", caller.shown());
    assert!(marker.exists(), "COMMAND did not run\n{}", caller.shown());
    assert!(
        !caller.stdout().contains("waiting for CPU headroom"),
        "waited\n{}",
        caller.shown()
    );
}

/// Runs one caller on a roomy machine with `body` as its limits file and returns it ended, with
/// the marker path it would touch.
fn cpu_limit_run(body: &str, name: &str, w: &Path) -> (CpuCaller, PathBuf, PathBuf) {
    let d = w.join(format!("{name}-folder"));
    let slots = d.join("slots");
    fs::create_dir_all(&slots).unwrap();
    fs::write(slots.join("limits.json"), body).unwrap();
    let marker = w.join(format!("{name}-ran"));
    let logs = w.join(format!("{name}-logs"));
    fs::create_dir_all(&logs).unwrap();
    let mut caller = cpu_caller(&slots, &cpu_machine(100), name, &marker, &logs);
    let _ = caller.end();
    (caller, marker, slots)
}

/// AC-3 (REQ-6): the edge of the range: 100 is read (a CPU free of 100 is not below it) and
/// runs, 101 is refused with 125 before anything runs or is written.
#[test]
fn cpu_ac3_e_a_limit_of_100_is_read_and_101_is_refused() {
    let w = tempfile::tempdir().unwrap();
    let (mut ok, marker, _) = cpu_limit_run(r#"{"min_cpu_free_pct":100}"#, "n100", w.path());
    assert_eq!(
        ok.exited().and_then(|s| s.code()),
        Some(0),
        "{}",
        ok.shown()
    );
    assert!(marker.exists(), "100 did not run\n{}", ok.shown());

    let (mut bad, marker, slots) = cpu_limit_run(r#"{"min_cpu_free_pct":101}"#, "n101", w.path());
    assert_eq!(
        bad.exited().and_then(|s| s.code()),
        Some(125),
        "{}",
        bad.shown()
    );
    let err = bad.stderr();
    assert!(
        err.contains("min_cpu_free_pct") && err.contains("COMMAND did not run"),
        "{}",
        bad.shown()
    );
    assert!(!marker.exists(), "101 ran anyway");
    assert!(!slots.join("slot-0").exists(), "slot written");
    assert!(!slots.join("waiting").exists(), "queue written");
}

/// AC-3 (REQ-6): a negative number and a text are refused like 101 (125, nothing run), while the
/// same file shape with a valid value runs.
#[test]
fn cpu_ac3_f_a_negative_or_text_limit_is_refused() {
    let w = tempfile::tempdir().unwrap();
    let (mut ok, marker, _) = cpu_limit_run(r#"{"min_cpu_free_pct":20}"#, "valid", w.path());
    assert_eq!(
        ok.exited().and_then(|s| s.code()),
        Some(0),
        "{}",
        ok.shown()
    );
    assert!(marker.exists(), "a valid value did not run\n{}", ok.shown());

    for (i, body) in [
        r#"{"min_cpu_free_pct":-1}"#,
        r#"{"min_cpu_free_pct":"high"}"#,
    ]
    .into_iter()
    .enumerate()
    {
        let (mut bad, marker, slots) = cpu_limit_run(body, &format!("bad{i}"), w.path());
        assert_eq!(
            bad.exited().and_then(|s| s.code()),
            Some(125),
            "{body}: {}",
            bad.shown()
        );
        let err = bad.stderr();
        assert!(
            err.contains("min_cpu_free_pct") && err.contains("COMMAND did not run"),
            "{body}: {}",
            bad.shown()
        );
        assert!(!marker.exists(), "{body}: ran anyway");
        assert!(!slots.join("slot-0").exists(), "{body}: slot written");
    }
}

/// AC-6 (REQ-8): the module documentation names the CPU rule's limit key, the 300-second cap and
/// the waited seconds.
#[test]
fn cpu_ac6_the_module_documentation_names_the_cpu_rule_the_cap_and_the_waited_seconds() {
    let src = include_str!("../src/heavy_slot.rs");
    let head: String = src
        .lines()
        .take_while(|l| l.starts_with("//!"))
        .map(|l| l.trim_start_matches("//!"))
        .collect::<Vec<_>>()
        .join(" ")
        .replace(|c: char| !c.is_ascii(), " ");
    for needle in ["min_cpu_free_pct", "waited"] {
        assert!(head.contains(needle), "the module doc lacks {needle:?}");
    }
    // "300" and the word "cap" are said together, not only somewhere in the same text.
    let together = head.match_indices("300").any(|(at, _)| {
        let (lo, hi) = (at.saturating_sub(100), (at + 103).min(head.len()));
        head[lo..hi].to_ascii_lowercase().contains("cap")
    });
    assert!(together, "the module doc names no cap of 300 seconds");
}

/// SPEC-20261205-heavy-slot-guards D-4: the short-run folder has two slots at most, whatever the
/// limits file and `--max` name, so a third short run waits until one of the two is free.
#[test]
fn the_short_folder_gives_two_slots_at_most() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    // The short folder is a sibling of the slot folder, so both stay inside the tempdir.
    let slots = d.path().join("slots");
    fs::create_dir(&slots).unwrap();
    fs::write(slots.join("limits.json"), r#"{"max":4}"#).unwrap();
    let started: Vec<PathBuf> = (1..=3).map(|n| m.path().join(format!("s{n}"))).collect();
    let release: Vec<PathBuf> = (1..=3).map(|n| m.path().join(format!("r{n}"))).collect();
    let short = |n: usize| {
        let mut c = acquire_short(
            &slots,
            "4",
            &format!("short-{n}"),
            &["sh", "-c", &hold(&started[n], &release[n])],
        );
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        spawn(c)
    };
    let first = short(0);
    wait_for("first started", || started[0].exists());
    let second = short(1);
    wait_for("second started", || started[1].exists());
    let third = short(2);
    let waiting = d.path().join("slots-short").join("waiting");
    wait_for("third queued or started", || {
        started[2].exists() || fs::read_dir(&waiting).is_ok_and(|r| r.count() == 1)
    });
    let started_early = started[2].exists();

    fs::write(&release[0], "").unwrap();
    wait_for("third started", || started[2].exists());
    fs::write(&release[1], "").unwrap();
    fs::write(&release[2], "").unwrap();
    for run in [first, second, third] {
        let out = run.finish();
        assert!(out.status.success(), "{}", text(&out));
    }
    assert!(!started_early, "a third short run took a slot of its own");
}

/// SPEC-20261205-heavy-slot-guards REQ-5: a short run takes a slot of its reserved short-run
/// folder at once while long runs hold every main slot, and the short folder's slot is never
/// taken by a long run.
#[test]
fn a_short_run_takes_its_reserved_slot_while_long_runs_hold_the_main_ones() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1, s2, s3, r3) = (
        m.path().join("s1"),
        m.path().join("r1"),
        m.path().join("s2"),
        m.path().join("s3"),
        m.path().join("r3"),
    );
    let mut c = acquire(d.path(), "1", "long", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let long = spawn(c);
    wait_for("long started", || s1.exists());

    let mut c2 = acquire(
        d.path(),
        "1",
        "long-2",
        &["sh", "-c", &hold(&s2, &m.path().join("r2"))],
    );
    c2.stdout(Stdio::piped()).stderr(Stdio::piped());
    let long2 = spawn(c2);
    wait_for("long-2 waiting", || {
        fs::read_dir(d.path().join("waiting"))
            .map(|r| r.count() == 1)
            .unwrap_or(false)
    });

    // The short run skips the whole main folder — the holder and the queue alike. If it ends
    // without starting, its stderr names the refusal instead of hiding it behind the guard.
    let mut c3 = acquire_short(d.path(), "1", "short", &["sh", "-c", &hold(&s3, &r3)]);
    c3.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut short = spawn(c3);
    {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !s3.exists() && Instant::now() < deadline {
            let ended = short
                .child
                .as_mut()
                .and_then(|child| child.try_wait().ok().flatten());
            if ended.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !s3.exists() {
            kill_group(short.group);
            let out = short
                .child
                .take()
                .map(|c| c.wait_with_output())
                .expect("short child lost")
                .expect("short run lost");
            panic!(
                "short run ended without starting (stderr: {} | stdout: {})",
                String::from_utf8_lossy(&out.stderr),
                String::from_utf8_lossy(&out.stdout)
            );
        }
    }

    // A long run never reaches the short folder: it still queues in the main one.
    wait_for("long-2 still waiting", || {
        fs::read_dir(d.path().join("waiting"))
            .map(|r| r.count() == 1)
            .unwrap_or(false)
    });

    fs::write(&r3, "").unwrap();
    let sh = short.finish();
    assert!(sh.status.success(), "{}", text(&sh));
    // long-2 was parked in the main queue on purpose and never gets its release file. It is
    // ended while `long` still holds the slot, so it has not started its command: the command
    // leads a group of its own, which the wrapper's group kill does not reach, and a long-2 that
    // took the slot after `long` ended would leave a loop running that holds its pipes open
    // (this test once stood for over an hour on a loaded machine for that reason). The killed
    // wrapper's status carries no success to assert.
    kill_group(long2.group);
    let _ = long2.finish();
    assert!(!s2.exists(), "long-2 started although the slot was held");
    fs::write(&r1, "").unwrap();
    let a = long.finish();
    assert!(a.status.success(), "{}", text(&a));
}
#[test]
fn a_slot_record_carries_the_wait_the_kind_and_the_hold_seconds() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1, s2, r2) = (
        m.path().join("s1"),
        m.path().join("r1"),
        m.path().join("s2"),
        m.path().join("r2"),
    );
    let mut c = acquire(d.path(), "1", "first", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let first = spawn(c);
    wait_for("first started", || s1.exists());
    // The first holder took a free slot at once: its record names the kind and no wait.
    let held = status(d.path());
    assert_eq!(held["held"][0]["name"], "first", "{held}");
    assert_eq!(held["held"][0]["kind"], "acquired", "{held}");
    // `wait_secs` counts the whole start of the wrapper, so a machine at ten times its quiet load
    // can show a second or two without any queueing (a card check failed on 1 here at load 27);
    // `kind` is what says that nobody waited.
    let wait = held["held"][0]["wait_secs"].as_u64();
    assert!(wait.is_some_and(|w| w < 30), "{held}");
    assert!(held["held"][0]["held_secs"].is_u64(), "{held}");

    let mut c = acquire(d.path(), "1", "second", &["sh", "-c", &hold(&s2, &r2)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let second = spawn(c);
    wait_for("second waiting", || {
        fs::read_dir(d.path().join("waiting"))
            .map(|r| r.count() == 1)
            .unwrap_or(false)
    });
    fs::write(&r1, "").unwrap();
    wait_for("second started", || s2.exists());
    // The queued caller's record names the kind, the wait it went through, and the hold.
    let held = status(d.path());
    assert_eq!(held["held"][0]["name"], "second", "{held}");
    assert_eq!(held["held"][0]["kind"], "queued", "{held}");
    assert!(held["held"][0]["wait_secs"].is_u64(), "{held}");
    assert!(held["held"][0]["held_secs"].is_u64(), "{held}");
    let a = first.finish();
    fs::write(&r2, "").unwrap();
    let b = second.finish();
    assert!(a.status.success(), "{}", text(&a));
    assert!(b.status.success(), "{}", text(&b));
    assert_eq!(status(d.path())["held"], serde_json::json!([]));
}

/// SPEC-20261205-heavy-slot-guards REQ-7: a `cargo` child under a slot gets the build cache
/// (RUSTC_WRAPPER pointing at the machine's sccache) automatically — the 2026-11-22 user
/// decision — unless the caller already set the wrapper or asked for a release build.
#[test]
fn a_cargo_child_under_a_slot_gets_the_build_cache_automatically() {
    let tools = cache_tools();
    let env_log = tools.path().join("cargo.env");
    let d = tempfile::tempdir().unwrap();
    let mut c = acquire(d.path(), "1", "user", &["cargo", "test", "--locked"]);
    let real_path = std::env::var_os("PATH").unwrap_or_default();
    let fake = format!("{}:{}", tools.path().display(), real_path.to_string_lossy());
    c.env("PATH", fake);
    let out = run(c);
    assert!(out.status.success(), "{}", text(&out));
    let wrapper = wrapper_of(&env_log).expect("no wrapper reached the cargo child");
    assert!(
        wrapper.contains(&tools.path().join("sccache").display().to_string()),
        "the wrapper names the sccache on the PATH: {wrapper}"
    );
}

/// A release build is not the test-and-check build the cache is for (D-6): no wrapper.
#[test]
fn a_release_build_does_not_get_the_wrapper() {
    let tools = cache_tools();
    let env_log = tools.path().join("cargo.env");
    let d = tempfile::tempdir().unwrap();
    let mut c = acquire(d.path(), "1", "user", &["cargo", "build", "--release"]);
    let real_path = std::env::var_os("PATH").unwrap_or_default();
    let fake = format!("{}:{}", tools.path().display(), real_path.to_string_lossy());
    c.env("PATH", fake);
    let out = run(c);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        wrapper_of(&env_log),
        None,
        "a release build got the wrapper"
    );
}

/// A wrapper the caller set is kept as it is — the slot never overwrites the caller's pick.
#[test]
fn a_wrapper_the_caller_set_is_kept() {
    let tools = cache_tools();
    let env_log = tools.path().join("cargo.env");
    let d = tempfile::tempdir().unwrap();
    let mut c = acquire(d.path(), "1", "user", &["cargo", "test", "--locked"]);
    let real_path = std::env::var_os("PATH").unwrap_or_default();
    let fake = format!("{}:{}", tools.path().display(), real_path.to_string_lossy());
    c.env("PATH", fake).env("RUSTC_WRAPPER", "/caller/one");
    let out = run(c);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        wrapper_of(&env_log).as_deref(),
        Some("/caller/one"),
        "the caller's wrapper was overwritten"
    );
}

/// A machine without sccache on its PATH runs exactly as before, quietly: no wrapper reaches
/// the child.
#[test]
fn without_sccache_on_the_path_the_slot_starts_nothing() {
    let d = tempfile::tempdir().unwrap();
    let env_log = tempfile::tempdir().unwrap().path().join("cargo.env");
    let mut c = acquire(d.path(), "1", "user", &["cargo", "test", "--locked"]);
    // A PATH that holds the stand-in cargo but not any sccache.
    let bare = tempfile::tempdir().unwrap();
    fs::write(
        bare.path().join("cargo"),
        format!("#!/bin/sh\nenv > '{}'\nexit 0\n", env_log.display()),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(bare.path().join("cargo"), fs::Permissions::from_mode(0o755)).unwrap();
    let real_path = std::env::var_os("PATH").unwrap_or_default();
    let fake = format!("{}:{}", bare.path().display(), real_path.to_string_lossy());
    c.env("PATH", fake);
    let out = run(c);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        wrapper_of(&env_log),
        None,
        "a machine without sccache still got a wrapper"
    );
}

/// A release build in any spelling — the `--release` flag, its short `-r`, or a release or
/// dist profile in either `--profile` spelling — is not the build the cache is for (D-6):
/// no wrapper reaches any of them, while the same command without one does.
#[test]
fn a_release_profile_build_in_any_spelling_does_not_get_the_wrapper() {
    // The same command without the release spelling keeps the cache: the refusal is
    // about the profile, not about the build command. Its assertions are identical in
    // every spelling, so this control runs once, outside the loop.
    let tools = cache_tools();
    let env_log = tools.path().join("cargo.env");
    let d = tempfile::tempdir().unwrap();
    let mut c = acquire(d.path(), "1", "user", &["cargo", "build"]);
    let real_path = std::env::var_os("PATH").unwrap_or_default();
    let fake = format!("{}:{}", tools.path().display(), real_path.to_string_lossy());
    c.env("PATH", fake);
    let out = run(c);
    assert!(out.status.success(), "{}", text(&out));
    let wrapper = wrapper_of(&env_log).expect("the plain build lost the wrapper");
    assert!(
        wrapper.contains(&tools.path().join("sccache").display().to_string()),
        "the plain build lost the wrapper path: {wrapper}"
    );

    // The spellings share nothing (each builds its own cache tools and slot folder), so
    // they run side by side; every assertion stays inside its own case thread.
    // @cc:careful a spelling case must keep its own cache_tools() and slot folder: the
    // stand-in cargo writes its environment dump under its own tempdir.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for flags in [
            vec!["--release"],
            vec!["-r"],
            vec!["--profile", "release"],
            vec!["--profile=release"],
            vec!["--profile", "dist"],
        ] {
            handles.push((
                flags.clone(),
                s.spawn(move || {
                    let tools = cache_tools();
                    let env_log = tools.path().join("cargo.env");
                    let d = tempfile::tempdir().unwrap();
                    let mut command = vec!["cargo", "build"];
                    command.extend(flags.iter().copied());
                    let mut c = acquire(d.path(), "1", "user", &command);
                    let real_path = std::env::var_os("PATH").unwrap_or_default();
                    let fake =
                        format!("{}:{}", tools.path().display(), real_path.to_string_lossy());
                    c.env("PATH", fake);
                    let out = run(c);
                    assert!(out.status.success(), "{flags:?}: {}", text(&out));
                    assert_eq!(
                        wrapper_of(&env_log),
                        None,
                        "a release build in {flags:?} got the wrapper"
                    );
                }),
            ));
        }
        let mut failed = Vec::new();
        for (flags, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{flags:?}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing release spelling(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// AC-9 (REQ-1, REQ-4, REQ-5, REQ-9, REQ-12 of SPEC-20261206-slot-share): the module documentation
/// of `src/heavy_slot.rs` and `skills/moai/references/internal/build-slots.md` say the machine's
/// slot count, the slot kept for the landing, the highest-slot-first rule, the project cap and the
/// one parallelism function in the same words. Removing a phrase from either text fails this test.
#[test]
fn share_ac9_the_module_doc_and_build_slots_name_the_same_rules() {
    // The words of a text with one space between them, so a phrase may cross a line break.
    fn one_spaced(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    let module_doc = include_str!("../src/heavy_slot.rs")
        .lines()
        .take_while(|l| l.starts_with("//!"))
        .map(|l| l.trim_start_matches("//!"))
        .collect::<Vec<_>>()
        .join(" ");
    let build_slots = include_str!("../skills/moai/references/internal/build-slots.md");
    let docs = [
        (
            "the module doc of src/heavy_slot.rs",
            one_spaced(&module_doc),
        ),
        ("build-slots.md", one_spaced(build_slots)),
    ];
    for phrase in [
        "`limits.json`",
        "machine's slot count is `max` of `limits.json` (default 3), in that one place",
        "a caller's `--max` can only narrow it",
        "takes the highest slot of its range",
        "the top slot is kept for the landing",
        "`check affected --full`",
        "the `--short` folder",
        "project cap",
        "half of the machine's slot count, rounded up",
        "the first 12 hex digits of the sha256 of its full path",
        "neither counted nor capped",
        "`machine_max`",
        "`reserved_slot`",
        "`project_cap`",
        "one function, `heavy_slot::parallelism`",
        "which every heavy command uses",
        "the build jobs are the cores shared out over the slots, at least 2",
        "the test threads are 4",
    ] {
        for (name, text) in &docs {
            assert!(text.contains(phrase), "{name} lacks {phrase:?}");
        }
    }
}

/// A 16-core, 128 GB machine with the given 1-minute load, for the C-854 cases below.
fn sized_machine(load1: &str) -> String {
    format!("free_gb=1000,swap_pct=0,cpu_cores=16,mem_gb=128,load1={load1}")
}

/// `heavy-slot-status` on `slots` for the machine `machine` (the debug seam), as its JSON result.
fn status_on(slots: &Path, machine: &str) -> Value {
    let out = Command::new(EXE)
        .env("MOAI_TEST_MACHINE", machine)
        .args(["heavy-slot-status", "--dir"])
        .arg(slots)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v["result"].clone()
}

/// C-854 criterion 1 and 3: `{"max":"auto"}` sizes the machine's slots from its cores and
/// memory (16 cores, 128 GB: 4), switches the load rule on at 150 percent of the cores (24), and
/// `status` says how.
#[test]
fn auto_max_sizes_the_slots_from_the_machine_and_status_says_so() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), r#"{"max":"auto"}"#).unwrap();
    let s = status_on(d.path(), &sized_machine("1.0"));
    assert_eq!(s["slots_auto"], true, "{s}");
    assert_eq!(s["machine_max"], 4, "{s}");
    assert_eq!(s["max_load_pct"], 150, "{s}");
    assert_eq!(s["load_limit"], 24.0, "{s}");
    assert_eq!(s["load_1m"], 1.0, "{s}");
    assert_eq!(s["allowed_now"], 4, "{s}");
    let reason = s["slots_reason"].as_str().unwrap();
    for want in ["auto", "16 cores", "128 GB", "= 4"] {
        assert!(reason.contains(want), "{reason}");
    }
}

/// C-854 criterion 3: over the load limit `status` allows no new run (`allowed_now` is the runs
/// that hold a slot) and gives the reason; the slot count itself does not change.
#[test]
fn status_allows_no_new_run_while_the_load_is_over_the_limit() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), r#"{"max":"auto"}"#).unwrap();
    let s = status_on(d.path(), &sized_machine("40.0"));
    assert_eq!(s["machine_max"], 4, "{s}");
    assert_eq!(s["heavy_runs"], 0, "{s}");
    assert_eq!(s["allowed_now"], 0, "{s}");
    let why = s["allowed_reason"].as_str().unwrap();
    assert!(why.contains("40.00") && why.contains("24.00"), "{why}");
}

/// C-854 criterion 4: without `auto` the count and the rules stay as they were: the default
/// folder says 3 with the load rule off, whatever the load.
#[test]
fn without_auto_status_keeps_the_fixed_count_and_the_load_rule_off() {
    let d = tempfile::tempdir().unwrap();
    let s = status_on(d.path(), &sized_machine("500.0"));
    assert_eq!(s["slots_auto"], false, "{s}");
    assert_eq!(s["machine_max"], 3, "{s}");
    assert_eq!(s["max_load_pct"], 0, "{s}");
    assert_eq!(s["load_limit"], Value::Null, "{s}");
    assert_eq!(s["allowed_now"], 3, "{s}");
    fs::write(d.path().join("limits.json"), r#"{"max":2}"#).unwrap();
    let s = status_on(d.path(), &sized_machine("500.0"));
    assert_eq!(
        (s["machine_max"].clone(), s["allowed_now"].clone()),
        (2.into(), 2.into())
    );
    assert!(
        s["slots_reason"].as_str().unwrap().starts_with("fixed"),
        "{s}"
    );
}

/// C-854 criterion 2: a caller waits for CPU headroom while the load is over the limit (with the
/// load in the line), takes its slot once the load falls, and says how long it waited.
#[test]
fn a_caller_waits_while_the_load_is_over_the_limit_and_runs_once_it_falls() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), r#"{"max":"auto"}"#).unwrap();
    let machine = m.path().join("machine");
    fs::write(&machine, sized_machine("40.0")).unwrap();
    let started = m.path().join("started");
    let mut c = acquire(
        d.path(),
        "1",
        "loaded",
        &["sh", "-c", &format!("touch '{}'", started.display())],
    );
    c.env("MOAI_TEST_MACHINE", format!("@{}", machine.display()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut run = spawn(c);
    // The caller could take a slot, so the load holds it: the gate proves itself engaged by
    // printing the hold line while load 40.0 still stands, which makes the started-absence
    // assert below a confirmed judgement instead of a race against the child's startup.
    let lines = run.stdout_lines();
    let start = Instant::now();
    loop {
        match lines.recv_timeout(WAIT_LINE.saturating_sub(start.elapsed())) {
            Ok(line) if line.contains("waiting for CPU headroom") => break,
            Ok(_) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!(
                "the wrapper printed no \"waiting for CPU headroom\" line within {WAIT_LINE:?}"
            ),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                panic!("the wrapper ended without a \"waiting for CPU headroom\" line")
            }
        }
    }
    assert!(
        !started.exists(),
        "the command started under a load over the limit"
    );
    fs::write(&machine, sized_machine("2.0")).unwrap();
    wait_for("the command started once the load fell", || {
        started.exists()
    });
    let out = run.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let all = text(&out);
    assert!(
        all.contains("waiting for CPU headroom; load 40.00 is above 24.00 (150% of 16 cores)"),
        "{all}"
    );
    assert!(all.contains("for CPU headroom"), "{all}");
}

/// C-854 criterion 4: a numeric `max` runs at once however high the load, as before.
#[test]
fn a_numeric_max_is_not_held_back_by_the_load() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), r#"{"max":2}"#).unwrap();
    let mut c = acquire(d.path(), "1", "calm", &["true"]);
    c.env("MOAI_TEST_MACHINE", sized_machine("500.0"));
    let out = run(c);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(!text(&out).contains("CPU headroom"), "{}", text(&out));
}

/// C-841 (C-803 criterion 1): a caller that the holder's own command started, whose environment no
/// longer carries `MOAI_HEAVY_SLOT_FD` (a test fixture's clean environment, `env -i`), is still
/// inside the holder's process tree. It reuses the slot of its ancestor at once and never queues
/// behind it: that wait is a deadlock, because the ancestor waits for the caller to end. The
/// helper script bounds the nested call at 10 s so a missing fix shows as exit 7, not as a hang.
#[test]
fn a_nested_caller_that_lost_the_environment_reuses_its_ancestors_slot() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let marker = m.path().join("inner-ran");
    let script = m.path().join("inner.sh");
    fs::write(
        &script,
        format!(
            "env -i MOAI_TEST_MACHINE='{ROOMY}' '{EXE}' heavy-slot-acquire --max 1 --name inner \
             --dir '{dir}' -- /bin/sh -c ': > \"$0\"' '{marker}' &\n\
             pid=$!\n\
             i=0\n\
             while kill -0 $pid 2>/dev/null && [ $i -lt 200 ]; do sleep 0.05; i=$((i+1)); done\n\
             if kill -0 $pid 2>/dev/null; then kill $pid; wait $pid; exit 7; fi\n\
             wait $pid\n",
            dir = d.path().display(),
            marker = marker.display(),
        ),
    )
    .unwrap();
    let out = run(acquire(
        d.path(),
        "1",
        "outer",
        &["sh", script.to_str().unwrap()],
    ));
    let all = text(&out);
    assert_eq!(
        out.status.code(),
        Some(0),
        "the nested caller queued behind its own ancestor: {all}"
    );
    assert!(marker.exists(), "the nested command did not run: {all}");
    assert!(
        all.contains("heavy-slot: inner reuses slot 0 it inherited"),
        "{all}"
    );
    // The slot was the outer holder's all along: it is free again once the outer run ended.
    assert_eq!(status(d.path())["held"], serde_json::json!([]));
}

/// C-841 (C-803 criterion 1): the tree rule is about ancestors only. A caller with the same lost
/// environment that is not under the holder's command still waits its turn, so the shortcut
/// never lets a stranger share a held slot.
#[test]
fn a_caller_outside_the_holders_tree_still_waits_without_the_environment() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1, marker) = (
        m.path().join("s1"),
        m.path().join("r1"),
        m.path().join("outsider-ran"),
    );
    let mut c = acquire(d.path(), "1", "holder", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let holder = spawn(c);
    wait_for("the holder started", || s1.exists());
    let mut c = acquire(
        d.path(),
        "1",
        "outsider",
        &["/bin/sh", "-c", &format!(": > '{}'", marker.display())],
    );
    c.clean_env()
        .env("MOAI_TEST_MACHINE", ROOMY)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let outsider = spawn(c);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        !marker.exists(),
        "a caller outside the tree took a held slot"
    );
    fs::write(&r1, "").unwrap();
    let h = holder.finish();
    let o = outsider.finish();
    assert!(h.status.success(), "{}", text(&h));
    assert!(o.status.success(), "{}", text(&o));
    assert!(marker.exists());
    assert!(!text(&o).contains("inherited"), "{}", text(&o));
}

/// C-841 (C-803 criterion 4): a plain `cargo nextest run` ends a hung test too: the default
/// profile has a slow-timeout that terminates a test after ten periods of sixty seconds.
#[test]
fn the_default_nextest_profile_ends_a_hung_test() {
    // Read at compile time: a run-time read of a rule file needs a row in the repo scans table.
    let doc: toml_edit::DocumentMut = include_str!("../.config/nextest.toml").parse().unwrap();
    let limit = doc["profile"]["default"]["slow-timeout"]
        .as_inline_table()
        .expect("profile.default has a slow-timeout");
    assert_eq!(limit.get("period").and_then(|v| v.as_str()), Some("60s"));
    assert_eq!(
        limit.get("terminate-after").and_then(|v| v.as_integer()),
        Some(10)
    );
    // The two profiles of the check keep their own, shorter limits.
    let fast = doc["profile"]["fast"]["slow-timeout"].as_inline_table();
    assert_eq!(
        fast.and_then(|t| t.get("terminate-after"))
            .and_then(|v| v.as_integer()),
        Some(5)
    );
}

/// C-841 (C-803 criterion 3): a caller that has queued long says which holder has had the slot
/// the longest, with its name, slot, hold time, pid and program, and none of its arguments.
#[test]
fn a_long_queue_names_the_slot_held_the_longest_and_never_the_arguments() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1) = (m.path().join("s1"), m.path().join("r1"));
    let mut c = acquire(
        d.path(),
        "1",
        "holder-lane",
        &["sh", "-c", &hold(&s1, &r1), "--token=hunter2"],
    );
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let holder = spawn(c);
    wait_for("the holder started", || s1.exists());
    let mut c = acquire(d.path(), "1", "late", &["true"]);
    // A queued caller says it after one second here instead of after ten minutes.
    c.env("MOAI_TEST_MACHINE", format!("{ROOMY},long_wait_secs=1"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let late = spawn(c);
    std::thread::sleep(Duration::from_millis(3500));
    fs::write(&r1, "").unwrap();
    let h = holder.finish();
    let l = late.finish();
    assert!(h.status.success(), "{}", text(&h));
    assert_eq!(l.status.code(), Some(0), "{}", text(&l));
    let said = text(&l);
    let line = said
        .lines()
        .find(|l| l.contains("the longest holder is"))
        .unwrap_or_else(|| panic!("no long-wait line: {said}"));
    for want in [
        "heavy-slot: waited ",
        "s for a slot; the longest holder is holder-lane in slot 0, held ",
        "(pid ",
        ", sh)",
    ] {
        assert!(line.contains(want), "{want:?} missing: {line}");
    }
    assert!(!line.contains("hunter2") && !line.contains("-c"), "{line}");
    // A queue that is not long says nothing of the kind.
    assert!(!text(&h).contains("the longest holder is"), "{}", text(&h));
}

/// C-841 (C-803 criteria 3 and 6): `status` lists the callers in the queue with how long each has
/// waited and the end of its slot range, and a slot held a short while is not marked stalled.
#[test]
fn status_lists_the_queued_callers_with_their_wait_and_no_early_stalled_mark() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (s1, r1) = (m.path().join("s1"), m.path().join("r1"));
    assert_eq!(status(d.path())["waiting"], serde_json::json!([]));
    let mut c = acquire(d.path(), "1", "first", &["sh", "-c", &hold(&s1, &r1)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let first = spawn(c);
    wait_for("the first started", || s1.exists());
    let mut c = acquire(d.path(), "1", "second", &["true"]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let second = spawn(c);
    let second_pid = i64::from(second.id());
    wait_for("the second is listed as waiting", || {
        status(d.path())["waiting"]
            .as_array()
            .is_some_and(|w| w.len() == 1)
    });
    std::thread::sleep(Duration::from_millis(1200));
    let s = status(d.path());
    let waiter = &s["waiting"][0];
    assert_eq!(waiter["pid"], second_pid, "{s}");
    assert!(waiter["wait_secs"].as_u64().is_some_and(|w| w >= 1), "{s}");
    assert_eq!(waiter["max"], 1, "{s}");
    assert_eq!(s["held"][0]["stalled"], false, "{s}");
    fs::write(&r1, "").unwrap();
    assert!(first.finish().status.success());
    assert!(second.finish().status.success());
    assert_eq!(status(d.path())["waiting"], serde_json::json!([]));
}

/// C-841 (C-803 criterion 7): a run from the `--short` folder ends at the short cap even when it
/// asked for no time limit, and exits 124 with the limit named; the same command in the main
/// folder, with the same machine, is not cut.
#[test]
fn a_short_run_ends_at_the_short_cap_but_a_run_in_the_main_folder_does_not() {
    let machine = format!("{ROOMY},short_limit_secs=1");
    let run_with = |short: bool, dir: &Path, cmd: &[&str]| {
        let mut c = Command::new(EXE);
        c.env("MOAI_TEST_MACHINE", &machine)
            .env_remove("RUSTC_WRAPPER")
            .env_remove("CARGO_BUILD_RUSTC_WRAPPER")
            .arg("heavy-slot-acquire");
        if short {
            c.arg("--short");
        }
        c.args([
            "--time-limit",
            "0",
            "--max",
            "1",
            "--name",
            "quick",
            "--dir",
        ])
        .arg(dir)
        .arg("--")
        .args(cmd);
        run(c)
    };
    let d = tempfile::tempdir().unwrap();
    let started = Instant::now();
    let out = run_with(true, d.path(), &["sleep", "30"]);
    assert_eq!(out.status.code(), Some(124), "{}", text(&out));
    assert!(
        text(&out).contains("(time limit 1s)"),
        "the cap is named: {}",
        text(&out)
    );
    assert!(
        started.elapsed() < Duration::from_secs(25),
        "the run was not cut"
    );
    // The main folder keeps `--time-limit 0` meaning no limit.
    let d = tempfile::tempdir().unwrap();
    let out = run_with(false, d.path(), &["sleep", "2"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(!text(&out).contains("time limit"), "{}", text(&out));
}

// ---------------------------------------------------------------------------------------------
// Card C-945: the queue order by card priority (first batch of its tests). Every case injects the
// rank through the `card` and `priority` keys of `MOAI_TEST_MACHINE`: the debug seam never reads
// the ledger then, so no case needs a ledger, and every child runs under a temporary HOME. A
// waiter is observed through its waiting file's name, `status` and the order its command ran in,
// never through a fixed sleep.
// ---------------------------------------------------------------------------------------------

/// The machine string of a caller queued for the card `card` with the priority label `priority`.
fn ranked_machine(card: &str, priority: &str) -> String {
    format!("{ROOMY},card={card},priority={priority}")
}

/// A caller on `dir` that runs the shell `script` once it has a slot. `machine` is its whole
/// `MOAI_TEST_MACHINE`, `cwd` its working folder and `home` its temporary HOME; its output is piped.
fn queued(
    dir: &Path,
    max: &str,
    name: &str,
    machine: &str,
    cwd: &Path,
    home: &Path,
    script: &str,
) -> Spawned {
    let mut c = acquire(dir, max, name, &["sh", "-c", script]);
    c.env("MOAI_TEST_MACHINE", machine)
        .env("HOME", home)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    spawn(c)
}

/// The names in the `waiting` folder of `dir`, sorted as text, which is the order of the queue.
fn waiting_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir.join("waiting"))
        .map(|r| {
            r.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// The pid a waiting file's name carries (`<stamp>-<pid>-<end>`).
fn name_pid(name: &str) -> u32 {
    name.split('-').nth(1).unwrap().parse().unwrap()
}

/// The waiting file of the waiter whose wrapper has the pid `pid`.
fn waiting_name_of(dir: &Path, pid: u32) -> String {
    waiting_names(dir)
        .into_iter()
        .find(|n| name_pid(n) == pid)
        .unwrap_or_else(|| panic!("no waiting file for pid {pid}: {:?}", waiting_names(dir)))
}

/// The pids `status` lists as waiting, in its order.
fn status_waiting_pids(dir: &Path) -> Vec<u32> {
    status(dir)["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["pid"].as_u64().unwrap() as u32)
        .collect()
}

/// The lines of the file `path`, empty while it does not exist.
fn lines_of(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

/// Holds slot 0 of a one-slot caller range on `dir` until `release` exists, and answers once it
/// runs.
fn start_holder(dir: &Path, m: &Path, release: &Path) -> Spawned {
    let started = m.join("holder-started");
    let mut c = acquire(dir, "1", "holder", &["sh", "-c", &hold(&started, release)]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let holder = spawn(c);
    wait_for("the holder started", || started.exists());
    holder
}

/// Queues one caller per `(tag, machine)` on `dir`, one after the other (each is listed as
/// waiting before the next starts, so their arrival order is the order given), every command
/// appending its tag to `order`. Answers the callers with their tags.
fn queue_in_order<'a>(
    dir: &Path,
    m: &Path,
    order: &Path,
    callers: &[(&'a str, String)],
) -> Vec<(&'a str, Spawned)> {
    let mut started = Vec::new();
    for (i, (tag, machine)) in callers.iter().enumerate() {
        let script = format!("echo '{tag}' >> '{}'", order.display());
        let c = queued(dir, "1", tag, machine, m, m, &script);
        started.push((*tag, c));
        wait_for("the caller is registered", || {
            waiting_names(dir).len() == i + 1
        });
    }
    started
}

/// C-945 criterion 1 (C1): on one held slot an unranked waiter arrives first, a p2 waiter second
/// and a p0 waiter last. The queue lists them p0, p2, unranked, and after the holder ends they run
/// in that order.
#[test]
fn prio_c1_a_later_p0_waiter_runs_before_an_earlier_p2_and_an_unranked_one() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    let callers = queue_in_order(
        d.path(),
        m.path(),
        &order,
        &[
            ("none", ROOMY.to_string()),
            ("p2", ranked_machine("C-32", "p2")),
            ("p0", ranked_machine("C-10", "p0")),
        ],
    );
    wait_for("all three are listed as waiting", || {
        status_waiting_pids(d.path()).len() == 3
    });
    let pid = |tag: &str| callers.iter().find(|(t, _)| *t == tag).unwrap().1.id();
    // The names carry the class, and sorted as text they put p0 first and the unranked last.
    // A caller that tells no target count queues in the last size band of its class
    // (SPEC-20261219-queue-size-order), so the class is the first three digits.
    assert!(waiting_name_of(d.path(), pid("p0")).starts_with("001"));
    assert!(waiting_name_of(d.path(), pid("p2")).starts_with("003"));
    assert!(waiting_name_of(d.path(), pid("none")).starts_with("01"));
    let by_name: Vec<u32> = waiting_names(d.path())
        .iter()
        .map(|n| name_pid(n))
        .collect();
    assert_eq!(by_name, [pid("p0"), pid("p2"), pid("none")]);
    assert_eq!(
        status_waiting_pids(d.path()),
        [pid("p0"), pid("p2"), pid("none")]
    );
    assert!(!order.exists(), "a waiter ran while the slot was held");
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
    assert_eq!(lines_of(&order), ["p0", "p2", "none"]);
    assert_eq!(waiting_names(d.path()), Vec::<String>::new());
}

/// C-945 criterion 1 (C1b): p0 passes p1 and p1 passes p2 whatever their arrival, and two p0
/// waiters keep their arrival order.
#[test]
fn prio_c1b_the_classes_run_p0_then_p1_then_p2_and_a_class_keeps_its_arrival_order() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    let callers = queue_in_order(
        d.path(),
        m.path(),
        &order,
        &[
            ("p2", ranked_machine("C-32", "p2")),
            ("p1", ranked_machine("C-21", "p1")),
            ("p0-first", ranked_machine("C-10", "p0")),
            ("p0-second", ranked_machine("C-11", "p0")),
        ],
    );
    wait_for("all four are listed as waiting", || {
        status_waiting_pids(d.path()).len() == 4
    });
    let pid = |tag: &str| callers.iter().find(|(t, _)| *t == tag).unwrap().1.id();
    let by_name: Vec<u32> = waiting_names(d.path())
        .iter()
        .map(|n| name_pid(n))
        .collect();
    assert_eq!(
        by_name,
        [pid("p0-first"), pid("p0-second"), pid("p1"), pid("p2")]
    );
    for (tag, class) in [("p0-first", "001"), ("p0-second", "001"), ("p1", "002")] {
        let name = waiting_name_of(d.path(), pid(tag));
        assert!(name.starts_with(class), "{tag}: {name}");
    }
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
    assert_eq!(lines_of(&order), ["p0-first", "p0-second", "p1", "p2"]);
}

/// C-945 criterion 2 (C4): the priority orders the waiters and never changes when a slot is free.
/// On a two-slot machine the top slot is kept for the landing, so a lane caller that asks for two
/// slots has one: with slot 0 held it waits although slot 1 is free, ranked or not, and starts only
/// once slot 0 is free.
#[test]
fn prio_c4_a_p0_caller_waits_for_the_same_slots_as_an_unranked_one() {
    for (label, machine) in [
        ("unranked", ROOMY.to_string()),
        ("p0", ranked_machine("C-12", "p0")),
    ] {
        let d = tempfile::tempdir().unwrap();
        let m = tempfile::tempdir().unwrap();
        fs::write(d.path().join("limits.json"), r#"{"max":2}"#).unwrap();
        let (started, release, marker) = (
            m.path().join("holder-started"),
            m.path().join("release"),
            m.path().join("ran"),
        );
        let mut c = acquire(
            d.path(),
            "2",
            "holder",
            &["sh", "-c", &hold(&started, &release)],
        );
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        let holder = spawn(c);
        wait_for("the holder started", || started.exists());
        let s = status(d.path());
        assert_eq!(s["reserved_slot"], 1, "{label}: {s}");
        assert_eq!(s["held"].as_array().unwrap().len(), 1, "{label}: {s}");
        assert_eq!(s["held"][0]["slot"], 0, "{label}: {s}");

        let script = format!("touch '{}'", marker.display());
        let mut caller = queued(
            d.path(),
            "2",
            "caller",
            &machine,
            m.path(),
            m.path(),
            &script,
        );
        // The caller has looked at the slots and says where it stands in the queue.
        let lines = caller.stdout_lines();
        let begun = Instant::now();
        loop {
            match lines.recv_timeout(WAIT_LINE.saturating_sub(begun.elapsed())) {
                Ok(line) if line.starts_with("heavy-slot: waiting ") => break,
                Ok(_) => continue,
                Err(e) => panic!("{label}: no waiting line from the caller: {e:?}"),
            }
        }
        assert!(!marker.exists(), "{label}: the caller ran with slot 0 held");
        let s = status(d.path());
        assert_eq!(
            s["held"].as_array().unwrap().len(),
            1,
            "{label}: the top slot stays free and untaken: {s}"
        );
        assert_eq!(s["waiting"].as_array().unwrap().len(), 1, "{label}: {s}");
        fs::write(&release, "").unwrap();
        assert!(holder.finish().status.success(), "{label}");
        let out = caller.finish();
        assert!(out.status.success(), "{label}: {}", text(&out));
        assert!(marker.exists(), "{label}: the caller never ran");
    }
}

/// C-945 criterion 2 (C5): a p0 waiter is held back like any other while the 1-minute load is over
/// the limit, keeps its p0 place meanwhile, and runs once the load falls.
#[test]
fn prio_c5_a_p0_waiter_is_held_back_while_the_load_is_over_the_limit() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), r#"{"max":"auto"}"#).unwrap();
    let machine = m.path().join("machine");
    let p0 = |load: &str| format!("{},card=C-12,priority=p0", sized_machine(load));
    fs::write(&machine, p0("40.0")).unwrap();
    let started = m.path().join("started");
    let script = format!("touch '{}'", started.display());
    let mut run = queued(
        d.path(),
        "1",
        "loaded-p0",
        &format!("@{}", machine.display()),
        m.path(),
        m.path(),
        &script,
    );
    let lines = run.stdout_lines();
    let begun = Instant::now();
    loop {
        match lines.recv_timeout(WAIT_LINE.saturating_sub(begun.elapsed())) {
            Ok(line) if line.contains("waiting for CPU headroom") => break,
            Ok(_) => continue,
            Err(e) => panic!("no \"waiting for CPU headroom\" line from the p0 waiter: {e:?}"),
        }
    }
    assert!(
        !started.exists(),
        "a p0 command started under a load over the limit"
    );
    let names = waiting_names(d.path());
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].starts_with("001"), "{names:?}");
    fs::write(&machine, p0("2.0")).unwrap();
    wait_for("the p0 command started once the load fell", || {
        started.exists()
    });
    let out = run.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("waiting for CPU headroom; load 40.00 is above 24.00"),
        "{}",
        text(&out)
    );
}

/// C-945 criterion 2 (C6): five callers, ranked and unranked, on a machine whose lanes have two
/// slots: no more than two run at once, two do run together, and all five run. The runs end one at
/// a time, so each start that follows is observed and counted.
#[test]
fn prio_c6_mixed_ranked_and_unranked_callers_never_run_more_than_the_slots_allow() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    // Three slots on the machine: the top one is kept for the landing, so two serve the lanes.
    fs::write(d.path().join("limits.json"), r#"{"max":3}"#).unwrap();
    let (log, rel) = (m.path().join("log"), m.path().join("rel"));
    fs::create_dir(&rel).unwrap();
    let plan: [(&str, String); 5] = [
        ("a", ranked_machine("C-30", "p2")),
        ("b", ROOMY.to_string()),
        ("c", ranked_machine("C-10", "p0")),
        ("d", ROOMY.to_string()),
        ("e", ranked_machine("C-20", "p1")),
    ];
    let callers: Vec<(&str, Spawned)> = plan
        .iter()
        .map(|(tag, machine)| {
            let script = format!(
                "echo '+ {tag}' >> '{log}'; while [ ! -e '{rel}/{tag}' ]; do sleep 0.05; done; echo '- {tag}' >> '{log}'",
                log = log.display(),
                rel = rel.display()
            );
            (
                *tag,
                queued(d.path(), "2", tag, machine, m.path(), m.path(), &script),
            )
        })
        .collect();
    let starts = |lines: &[String]| lines.iter().filter(|l| l.starts_with("+ ")).count();
    wait_for("two callers run and three wait", || {
        starts(&lines_of(&log)) == 2 && status_waiting_pids(d.path()).len() == 3
    });
    let mut released: Vec<String> = Vec::new();
    while released.len() < 5 {
        let now = lines_of(&log);
        let running: Vec<String> = now
            .iter()
            .filter_map(|l| l.strip_prefix("+ "))
            .filter(|t| !now.contains(&format!("- {t}")))
            .map(str::to_string)
            .collect();
        assert!(running.len() <= 2, "{running:?} run at once: {now:?}");
        let pick = running
            .first()
            .unwrap_or_else(|| panic!("no run to end: {now:?}"))
            .clone();
        fs::write(rel.join(&pick), "").unwrap();
        released.push(pick.clone());
        let want_starts = (released.len() + 2).min(5);
        wait_for("the run ended and the next one started", || {
            let l = lines_of(&log);
            l.contains(&format!("- {pick}")) && starts(&l) == want_starts
        });
    }
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
    // The most runs open at once, read back from the log.
    let (mut open, mut most) = (0i32, 0i32);
    for l in lines_of(&log) {
        open += if l.starts_with("+ ") { 1 } else { -1 };
        most = most.max(open);
    }
    assert_eq!(most, 2, "{:?}", lines_of(&log));
    assert_eq!(starts(&lines_of(&log)), 5);
}

/// C-945 criterion 4 (C8): `status` lists the priority, the card and the reason of each waiter:
/// the reason names the card of a p0 or p1 waiter and says arrival order for an unranked one.
#[test]
fn prio_c8_status_shows_priority_card_and_reason_of_each_waiter() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    let callers = queue_in_order(
        d.path(),
        m.path(),
        &order,
        &[
            ("none", ROOMY.to_string()),
            ("p1", ranked_machine("C-34", "p1")),
            ("p0", ranked_machine("C-12", "p0")),
        ],
    );
    let pid = |tag: &str| callers.iter().find(|(t, _)| *t == tag).unwrap().1.id();
    // The ranked waiters' notes are written a moment after their files appear: wait for the cards.
    wait_for("the two cards are listed", || {
        let w = status(d.path())["waiting"].clone();
        w.as_array().is_some_and(|w| {
            w.len() == 3 && w.iter().filter(|e| e["card"].is_string()).count() == 2
        })
    });
    let s = status(d.path());
    let waiting = s["waiting"].as_array().unwrap();
    assert_eq!(
        waiting
            .iter()
            .map(|w| w["pid"].as_u64().unwrap() as u32)
            .collect::<Vec<_>>(),
        [pid("p0"), pid("p1"), pid("none")],
        "{s}"
    );
    let of = |tag: &str| {
        waiting
            .iter()
            .find(|w| w["pid"].as_u64() == Some(u64::from(pid(tag))))
            .unwrap()
    };
    for (tag, label, card) in [("p0", "p0", "C-12"), ("p1", "p1", "C-34")] {
        let w = of(tag);
        assert_eq!(w["priority"], label, "{w}");
        assert_eq!(w["card"], card, "{w}");
        assert_eq!(w["aged"], false, "{w}");
        let reason = w["reason"].as_str().unwrap();
        assert!(reason.contains(card) && reason.contains(label), "{reason}");
    }
    let none = of("none");
    assert_eq!(none["priority"], Value::Null, "{none}");
    assert_eq!(none["card"], Value::Null, "{none}");
    assert_eq!(none["aged"], false, "{none}");
    let reason = none["reason"].as_str().unwrap();
    assert!(reason.contains("arrival order"), "{reason}");
    assert!(!reason.contains("C-"), "{reason}");
    // The keys that were there before stay.
    for w in waiting {
        assert!(w["wait_secs"].is_u64() && w["max"] == 1, "{w}");
    }
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
}

/// C-945 criterion 2 (C10): with `MOAI_TEST_MACHINE` set the ledger is never read, so a caller
/// that runs in a checkout of this repository and names no `card` and `priority` queues unranked
/// (a name that starts `01`), whatever card the real ledger holds for that checkout. Only the two
/// keys together, with a priority from p0 to p2, rank it (a name that starts `001`).
#[test]
fn prio_c10_a_machine_without_the_rank_keys_queues_unranked_inside_a_checkout() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
    let holder = start_holder(d.path(), m.path(), &release);
    let plan: [(&str, String, &str); 5] = [
        ("no-keys", ROOMY.to_string(), "01"),
        ("card-only", format!("{ROOMY},card=C-12"), "01"),
        ("priority-only", format!("{ROOMY},priority=p0"), "01"),
        ("p3", ranked_machine("C-12", "p3"), "01"),
        ("card-and-p0", ranked_machine("C-12", "p0"), "001"),
    ];
    let mut callers = Vec::new();
    for (i, (tag, machine, _)) in plan.iter().enumerate() {
        let script = format!("echo '{tag}' >> '{}'", order.display());
        callers.push((
            *tag,
            queued(d.path(), "1", tag, machine, checkout, m.path(), &script),
        ));
        wait_for("the caller is registered", || {
            waiting_names(d.path()).len() == i + 1
        });
    }
    for ((tag, c), (_, _, prefix)) in callers.iter().zip(plan.iter()) {
        let name = waiting_name_of(d.path(), c.id());
        assert!(
            name.starts_with(prefix),
            "{tag}: {name} should start {prefix}"
        );
    }
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
    // The ranked one ran first; the rest keep their arrival order.
    assert_eq!(
        lines_of(&order),
        ["card-and-p0", "no-keys", "card-only", "priority-only", "p3"]
    );
}

/// C-945 criterion 2 (C11): the note in a ranked waiting file is still the note an older reader
/// understands: `project` and `landing` as before, read by `parse_queue_note` to the same
/// `QueueNote` as an unranked waiter of the same checkout gives, with `card` and `priority` added
/// beside them and nothing else.
#[test]
fn prio_c11_a_ranked_note_reads_as_the_same_queue_note_for_an_older_reader() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
    let holder = start_holder(d.path(), m.path(), &release);
    let mut callers = Vec::new();
    for (i, (tag, machine)) in [
        ("none", ROOMY.to_string()),
        ("p0", ranked_machine("C-12", "p0")),
    ]
    .into_iter()
    .enumerate()
    {
        let script = format!("echo '{tag}' >> '{}'", order.display());
        callers.push((
            tag,
            queued(d.path(), "1", tag, &machine, checkout, m.path(), &script),
        ));
        wait_for("the caller is registered", || {
            waiting_names(d.path()).len() == i + 1
        });
    }
    let note_of = |tag: &str| -> (String, Value) {
        let pid = callers.iter().find(|(t, _)| *t == tag).unwrap().1.id();
        let path = d
            .path()
            .join("waiting")
            .join(waiting_name_of(d.path(), pid));
        let mut parsed = None;
        wait_for("the note is written", || {
            let body = fs::read_to_string(&path).unwrap_or_default();
            parsed = serde_json::from_str::<Value>(&body).ok().map(|v| (body, v));
            parsed.is_some()
        });
        parsed.unwrap()
    };
    let (plain_text, plain) = note_of("none");
    let (ranked_text, ranked) = note_of("p0");
    let keys = |v: &Value| -> Vec<String> {
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(keys(&plain), ["landing", "project"], "{plain_text}");
    assert_eq!(
        keys(&ranked),
        ["card", "landing", "priority", "project"],
        "{ranked_text}"
    );
    assert_eq!(ranked["card"], "C-12");
    assert_eq!(ranked["priority"], "p0");
    assert_eq!(ranked["landing"], false);
    assert_eq!(ranked["project"], plain["project"], "the same checkout");
    // The older reader's view: the same project, never the landing.
    let old_reader = moai_cli::heavy_slot::parse_queue_note(ranked_text.as_bytes());
    assert_eq!(
        old_reader,
        moai_cli::heavy_slot::parse_queue_note(plain_text.as_bytes())
    );
    assert_eq!(
        old_reader,
        moai_cli::heavy_slot::QueueNote {
            project: plain["project"]
                .as_str()
                .filter(|p| !p.is_empty())
                .map(str::to_string),
            landing: false,
        }
    );
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
}

/// Appends the completed lines `rx` has received so far to `seen`, without waiting.
fn drain_lines(rx: &std::sync::mpsc::Receiver<String>, seen: &mut Vec<String>) {
    while let Ok(line) = rx.try_recv() {
        seen.push(line);
    }
}

/// How many times `needle` occurs in the lines of `out` (stdout and stderr).
fn lines_with(out: &Output, needle: &str) -> usize {
    text(out).lines().filter(|l| l.contains(needle)).count()
}

/// Asserts that `waiting/` holds exactly one file per waiter in `pids`, and no other: a move to a
/// new place never leaves a second file behind.
fn assert_one_file_per_waiter(dir: &Path, pids: &[u32]) {
    let names = waiting_names(dir);
    let mut found: Vec<u32> = names.iter().map(|n| name_pid(n)).collect();
    found.sort_unstable();
    let mut want = pids.to_vec();
    want.sort_unstable();
    assert_eq!(found, want, "one waiting file per waiter: {names:?}");
}

/// C-945 criterion 3 (C7): a waiter that has queued for the age cap takes the p0 place and keeps
/// its own first arrival. With `age_cap_secs=2` an unranked waiter arrives first, a p0 waiter
/// second and a second unranked waiter (default cap) last. Once the cap has passed the first
/// waiter's file is named for p0, it is still the one file of that waiter, `status` lists it as
/// aged with the p0 priority and the age-cap reason, and its progress line is printed once. After
/// the holder ends it runs before the p0 waiter that arrived after it, and the waiter that never
/// aged runs last. The control run without the cap keeps the unranked waiter behind the p0 one
/// however long it has waited.
#[test]
fn prio_c7_a_waiter_past_the_age_cap_takes_the_p0_place_and_keeps_its_arrival() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    let plan: [(&str, String); 3] = [
        ("aged", format!("{ROOMY},age_cap_secs=2")),
        (
            "p0",
            // A small plan puts it in p0 band 0, the one place that never ages.
            format!("{},age_cap_secs=2", sized_ranked_machine("C-12", "p0", 10)),
        ),
        ("late", ROOMY.to_string()),
    ];
    let mut callers: Vec<(&str, Spawned)> = Vec::new();
    let mut live: Vec<std::sync::mpsc::Receiver<String>> = Vec::new();
    for (i, (tag, machine)) in plan.iter().enumerate() {
        let script = format!("echo '{tag}' >> '{}'", order.display());
        let mut c = queued(d.path(), "1", tag, machine, m.path(), m.path(), &script);
        live.push(c.stdout_lines());
        callers.push((*tag, c));
        wait_for("the caller is registered", || {
            waiting_names(d.path()).len() == i + 1
        });
    }
    let pid = |tag: &str| callers.iter().find(|(t, _)| *t == tag).unwrap().1.id();
    let (aged, p0, late) = (pid("aged"), pid("p0"), pid("late"));
    // The cap is read from each waiter's own wait: observe the move, never sleep for it.
    wait_for("the first waiter took the p0 place", || {
        waiting_names(d.path())
            .iter()
            .any(|n| name_pid(n) == aged && n.starts_with("0010"))
    });
    wait_for("status lists the first waiter as aged", || {
        status(d.path())["waiting"].as_array().is_some_and(|w| {
            w.iter()
                .any(|e| e["pid"].as_u64() == Some(u64::from(aged)) && e["aged"] == true)
        })
    });
    let mut seen: Vec<String> = Vec::new();
    wait_for("the first waiter printed its age-cap line", || {
        drain_lines(&live[0], &mut seen);
        seen.iter().any(|l| l.contains("past the 2s age cap"))
    });
    assert_one_file_per_waiter(d.path(), &[aged, p0, late]);
    assert!(waiting_name_of(d.path(), aged).starts_with("0010"));
    assert!(waiting_name_of(d.path(), p0).starts_with("001"));
    assert!(
        waiting_name_of(d.path(), late).starts_with("01"),
        "the waiter that has not reached its cap stays unranked: {:?}",
        waiting_names(d.path())
    );
    // Both are p0 now and the first arrival comes first.
    let by_name: Vec<u32> = waiting_names(d.path())
        .iter()
        .map(|n| name_pid(n))
        .collect();
    assert_eq!(by_name, [aged, p0, late]);
    let s = status(d.path());
    let waiting = s["waiting"].as_array().unwrap();
    assert_eq!(
        waiting
            .iter()
            .map(|w| w["pid"].as_u64().unwrap() as u32)
            .collect::<Vec<_>>(),
        [aged, p0, late],
        "{s}"
    );
    let of = |p: u32| {
        waiting
            .iter()
            .find(|w| w["pid"].as_u64() == Some(u64::from(p)))
            .unwrap()
    };
    let w = of(aged);
    assert_eq!(w["priority"], "p0", "{w}");
    assert_eq!(w["aged"], true, "{w}");
    assert_eq!(
        w["card"],
        Value::Null,
        "an unranked waiter has no card: {w}"
    );
    assert!(
        w["reason"].as_str().unwrap().contains("age cap"),
        "the reason names the cap: {w}"
    );
    assert_eq!(of(p0)["priority"], "p0", "{s}");
    assert_eq!(of(p0)["aged"], false, "{s}");
    assert_eq!(of(late)["priority"], Value::Null, "{s}");
    assert_eq!(of(late)["aged"], false, "{s}");
    assert!(!order.exists(), "a waiter ran while the slot was held");
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    let mut outs = Vec::new();
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
        outs.push((tag, out));
    }
    // The aged waiter passed the p0 waiter that arrived after it; the one that never aged is last.
    assert_eq!(lines_with(&outs[0].1, "past the 2s age cap"), 1);
    assert_eq!(lines_with(&outs[1].1, "age cap"), 0, "p0 never ages");
    assert_eq!(lines_with(&outs[2].1, "age cap"), 0, "no cap was reached");
    assert_eq!(lines_of(&order), ["aged", "p0", "late"]);
    assert_eq!(waiting_names(d.path()), Vec::<String>::new());

    // The control: the same two arrivals without a cap. Even after the waiter has queued for
    // longer than the cap above, it keeps its unranked name and runs behind the p0 waiter.
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    let callers = queue_in_order(
        d.path(),
        m.path(),
        &order,
        &[
            ("unranked", ROOMY.to_string()),
            ("p0", ranked_machine("C-12", "p0")),
        ],
    );
    let (unranked, p0) = (callers[0].1.id(), callers[1].1.id());
    wait_for(
        "the unranked waiter has queued past the capped run's cap",
        || {
            status(d.path())["waiting"].as_array().is_some_and(|w| {
                w.iter().any(|e| {
                    e["pid"].as_u64() == Some(u64::from(unranked))
                        && e["wait_secs"].as_u64().is_some_and(|s| s >= 3)
                })
            })
        },
    );
    assert_one_file_per_waiter(d.path(), &[unranked, p0]);
    assert!(waiting_name_of(d.path(), unranked).starts_with("01"));
    assert!(waiting_name_of(d.path(), p0).starts_with("001"));
    let s = status(d.path());
    for w in s["waiting"].as_array().unwrap() {
        assert_eq!(w["aged"], false, "{s}");
    }
    assert_eq!(
        status_waiting_pids(d.path()),
        [p0, unranked],
        "the p0 waiter stays first: {s}"
    );
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
        assert_eq!(lines_with(&out, "age cap"), 0, "{tag}: {}", text(&out));
    }
    assert_eq!(lines_of(&order), ["p0", "unranked"]);
}

/// A caller on `dir` that runs the shell `script` once it has a slot, with a clean environment:
/// its HOME is `home` (the folder of the ledger it looks its card up in), git is on its PATH, and
/// its machine asks for the real ledger lookup (`rank_from=ledger`) without naming a card or a
/// priority. Its output is piped.
fn ledger_waiter(dir: &Path, name: &str, cwd: &Path, home: &Path, script: &str) -> Spawned {
    let mut c = Command::new(EXE);
    c.clean_env()
        .env("MOAI_TEST_MACHINE", format!("{ROOMY},rank_from=ledger"))
        .env("HOME", home)
        .env("PATH", common::git::path_env())
        .args(["heavy-slot-acquire", "--max", "1", "--name", name, "--dir"])
        .arg(dir)
        .args(["--", "sh", "-c", script])
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    spawn(c)
}

/// `moai <args>` in `cwd` under the temporary HOME `home`, as the host session `session`.
fn moai_in_home(home: &common::home::TempHome, cwd: &Path, session: &str, args: &[&str]) -> Value {
    let mut c = home.command(args);
    c.env("PATH", common::git::path_env())
        .env("CLAUDE_CODE_SESSION_ID", session)
        .current_dir(cwd)
        .stdin(Stdio::null());
    let out = c.output().expect("run moai");
    assert_eq!(out.status.code(), Some(0), "{args:?}: {}", text(&out));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!("{args:?}: stdout is not JSON ({e}): {}", text(&out));
    });
    assert_eq!(v["ok"], true, "{v}");
    v["result"].clone()
}

/// Waits until `waiting/` of `dir` holds `n` files, for at most `bound`: the caller whose card
/// lookup fails must still queue, and quickly.
fn registered_within(dir: &Path, n: usize, bound: Duration) {
    let begun = Instant::now();
    while waiting_names(dir).len() < n {
        assert!(
            begun.elapsed() < bound,
            "caller {n} did not queue within {bound:?}: {:?}",
            waiting_names(dir)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// C-945 criterion 4 (C9): a caller finds its card in the real ledger. The fixture is a temporary
/// HOME with a registered project, a git repository with two linked worktrees, a p0 card taken for
/// the first worktree and recorded under a spelling that is not the resolved path of the folder.
/// A caller with the machine key `rank_from=ledger` (and no `card` or `priority` key) queues as p0
/// with that card from the worktree, from a subfolder of it, and through a link to it. A caller in
/// the other worktree (no reservation), in a project that has no ledger, and in a folder that is
/// no git worktree all queue unranked, each within a bound, and the ledger of the project without
/// one is not created.
#[test]
fn prio_c9_a_caller_finds_its_card_in_the_real_ledger_and_a_failed_lookup_queues_unranked() {
    use common::git::git_in;
    use common::home::TempHome;
    use std::os::unix::fs::symlink;

    let home = TempHome::new();
    let project = home.project("demo");
    moai_cli::ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    assert!(project.join(".git").is_dir(), "git init made no repository");
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git_in(&project, &["add", "-A"]);
    git_in(&project, &["commit", "-q", "-m", "first"]);
    let work = home.path().join("work");
    let (lane_a, lane_b) = (work.join("lane-a"), work.join("lane-b"));
    for (lane, branch) in [(&lane_a, "lane-a"), (&lane_b, "lane-b")] {
        git_in(
            &project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                lane.to_str().unwrap(),
            ],
        );
        assert!(
            lane.join(".git").is_file(),
            "{branch} is no linked worktree"
        );
    }
    let sub = lane_a.join("sub");
    fs::create_dir_all(&sub).unwrap();
    let link = work.join("link-a");
    symlink(&lane_a, &link).unwrap();
    // A project that has a profile and a repository but was never registered: no ledger at all.
    let bare = home.project("noledger");
    git_in(&bare, &["init", "-q", "-b", "main"]);
    assert!(bare.join(".git").is_dir(), "git init made no repository");
    // A folder that is no git worktree.
    let plain = work.join("plain");
    fs::create_dir_all(&plain).unwrap();

    // The p0 card, taken for the first worktree under the spelling the fixture built it with.
    let project_arg = project.to_str().unwrap();
    let added = moai_in_home(
        &home,
        &project,
        "00000001-0000-4000-8000-000000000001",
        &[
            "card",
            "add",
            "--title",
            "t",
            "--priority",
            "p0",
            "--scope",
            "src/one/",
            "--ac",
            "one",
            "--project",
            project_arg,
        ],
    );
    let card = added["name"].as_str().unwrap().to_string();
    assert!(card.starts_with("C-"), "{added}");
    let session = "00000001-0000-4000-8000-000000000002";
    moai_in_home(
        &home,
        &project,
        session,
        &["card", "ready", &card, "--project", project_arg],
    );
    let taken = moai_in_home(
        &home,
        &project,
        session,
        &[
            "card",
            "take",
            &card,
            "--worktree",
            lane_a.to_str().unwrap(),
            "--branch",
            "lane-a",
            "--project",
            project_arg,
        ],
    );
    assert_eq!(
        taken["reservation"]["worktree"],
        lane_a.to_str().unwrap(),
        "the reservation names the worktree: {taken}"
    );

    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    // Arrival order interleaves the callers that find a card with the ones that do not.
    let plan: [(&str, &Path, bool); 6] = [
        ("no-reservation", lane_b.as_path(), false),
        ("worktree", lane_a.as_path(), true),
        ("no-ledger", bare.as_path(), false),
        ("subfolder", sub.as_path(), true),
        ("no-git", plain.as_path(), false),
        ("link", link.as_path(), true),
    ];
    let mut callers: Vec<(&str, Spawned)> = Vec::new();
    for (i, (tag, cwd, _)) in plan.iter().enumerate() {
        let script = format!("echo '{tag}' >> '{}'", order.display());
        callers.push((
            *tag,
            ledger_waiter(d.path(), tag, cwd, home.path(), &script),
        ));
        registered_within(d.path(), i + 1, WAIT_LINE);
    }
    for ((tag, c), (_, _, ranked)) in callers.iter().zip(plan.iter()) {
        let name = waiting_name_of(d.path(), c.id());
        let prefix = if *ranked { "001" } else { "01" };
        assert!(
            name.starts_with(prefix),
            "{tag}: {name} should start {prefix}"
        );
    }
    // `status` names the card of each ranked waiter once its note is written.
    wait_for("the three cards are listed", || {
        status(d.path())["waiting"]
            .as_array()
            .is_some_and(|w| w.iter().filter(|e| e["card"].is_string()).count() == 3)
    });
    let s = status(d.path());
    for (tag, c) in &callers {
        let pid = u64::from(c.id());
        let w = s["waiting"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["pid"].as_u64() == Some(pid))
            .unwrap();
        let ranked = plan.iter().find(|(t, _, _)| t == tag).unwrap().2;
        if ranked {
            assert_eq!(w["priority"], "p0", "{tag}: {w}");
            assert_eq!(w["card"], card.as_str(), "{tag}: {w}");
            assert!(w["reason"].as_str().unwrap().contains(&card), "{tag}: {w}");
        } else {
            assert_eq!(w["priority"], Value::Null, "{tag}: {w}");
            assert_eq!(w["card"], Value::Null, "{tag}: {w}");
        }
        assert_eq!(w["aged"], false, "{tag}: {w}");
    }
    assert!(!order.exists(), "a waiter ran while the slot was held");
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
    // The cards ran first in arrival order, then the callers without one in theirs.
    assert_eq!(
        lines_of(&order),
        [
            "worktree",
            "subfolder",
            "link",
            "no-reservation",
            "no-ledger",
            "no-git"
        ]
    );
    // Looking a card up writes nothing: the project without a ledger has none now either.
    let made: Vec<String> = home
        .snapshot()
        .into_iter()
        .map(|e| e.path)
        .filter(|p| !p.starts_with("work/") && p.contains("noledger"))
        .collect();
    assert!(made.is_empty(), "the lookup created {made:?}");
}

// ---------------------------------------------------------------------------------------------
// SPEC-20261219-queue-size-order: inside a class, a waiter with fewer planned test targets is
// served first. A debug build takes the count from the `targets` key of `MOAI_TEST_MACHINE`
// (the seam of the `card` and `priority` keys); a caller with no count queues in band 9.
// ---------------------------------------------------------------------------------------------

/// The machine string of a caller queued for `card` with `priority` and a plan of `targets`.
fn sized_ranked_machine(card: &str, priority: &str, targets: u32) -> String {
    format!("{},targets={targets}", ranked_machine(card, priority))
}

/// AC-1 (REQ-3, REQ-4, REQ-5, REQ-9): on one held slot a p1 waiter with many targets arrives
/// first, a p1 waiter with no count second, a p1 waiter with few targets third, another with few
/// targets fourth and a p2 waiter with the fewest targets last. A p0 waiter with many targets
/// arrives after them all. They run p0, then p1 by band (few targets, few targets in arrival
/// order, many targets, no count), then p2: the class decides before the band, the band before the
/// arrival, and the arrival inside a band. Bands, from the edges of the source: 10 and 15 targets
/// are band 0, 400 is band 8, no count is band 9.
#[test]
fn size_s1_a_smaller_check_runs_before_a_bigger_one_of_the_same_class() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    let callers = queue_in_order(
        d.path(),
        m.path(),
        &order,
        &[
            ("p1-big", sized_ranked_machine("C-21", "p1", 400)),
            ("p1-unknown", ranked_machine("C-22", "p1")),
            ("p1-small-a", sized_ranked_machine("C-23", "p1", 10)),
            ("p1-small-b", sized_ranked_machine("C-24", "p1", 15)),
            ("p2-tiny", sized_ranked_machine("C-30", "p2", 1)),
            ("p0-big", sized_ranked_machine("C-10", "p0", 400)),
        ],
    );
    wait_for("all six are listed as waiting", || {
        status_waiting_pids(d.path()).len() == 6
    });
    let pid = |tag: &str| callers.iter().find(|(t, _)| *t == tag).unwrap().1.id();
    for (tag, prefix) in [
        ("p0-big", "0018"),
        ("p1-small-a", "0020"),
        ("p1-small-b", "0020"),
        ("p1-big", "0028"),
        ("p1-unknown", "0029"),
        ("p2-tiny", "0030"),
    ] {
        let name = waiting_name_of(d.path(), pid(tag));
        assert!(
            name.starts_with(prefix),
            "{tag}: {name} should start {prefix}"
        );
    }
    let want = [
        "p0-big",
        "p1-small-a",
        "p1-small-b",
        "p1-big",
        "p1-unknown",
        "p2-tiny",
    ];
    let by_name: Vec<u32> = waiting_names(d.path())
        .iter()
        .map(|n| name_pid(n))
        .collect();
    assert_eq!(by_name, want.map(pid));
    // `status` lists the same order and shows the band beside the priority; the waiter with no
    // count shows band 9.
    let s = status(d.path());
    let listed = s["waiting"].as_array().unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|w| w["pid"].as_u64().unwrap() as u32)
            .collect::<Vec<_>>(),
        want.map(pid),
        "{s}"
    );
    let band_of = |tag: &str| {
        listed
            .iter()
            .find(|w| w["pid"].as_u64() == Some(u64::from(pid(tag))))
            .map(|w| (w["priority"].clone(), w["size_band"].clone()))
            .unwrap()
    };
    assert_eq!(band_of("p1-big"), (Value::from("p1"), Value::from(8)));
    assert_eq!(band_of("p1-unknown"), (Value::from("p1"), Value::from(9)));
    assert_eq!(band_of("p1-small-a"), (Value::from("p1"), Value::from(0)));
    assert!(!order.exists(), "a waiter ran while the slot was held");
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
    assert_eq!(lines_of(&order), want);
}

/// AC-4 (REQ-6): a p1 waiter with many targets (band 8) that has queued for the age cap takes the
/// p0 place with band 0 and its own first arrival: its waiting file keeps the sixteen arrival
/// digits, `status` lists it in band 0, and it runs before a p0 waiter with few targets that
/// arrived after it, though that waiter was ahead of it until the cap passed.
#[test]
fn size_s3_a_big_waiter_past_the_age_cap_takes_the_p0_place_in_band_0_with_its_arrival() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    let plan: [(&str, String); 2] = [
        (
            "big",
            format!("{},age_cap_secs=3", sized_ranked_machine("C-21", "p1", 400)),
        ),
        ("p0-small", sized_ranked_machine("C-10", "p0", 10)),
    ];
    let mut callers: Vec<(&str, Spawned)> = Vec::new();
    for (i, (tag, machine)) in plan.iter().enumerate() {
        let script = format!("echo '{tag}' >> '{}'", order.display());
        callers.push((
            *tag,
            queued(d.path(), "1", tag, machine, m.path(), m.path(), &script),
        ));
        wait_for("the caller is registered", || {
            waiting_names(d.path()).len() == i + 1
        });
    }
    let (big, small) = (callers[0].1.id(), callers[1].1.id());
    // The arrival digits of the big waiter, as they stand right after it queued.
    let arrival = |n: &str| n.split('-').next().unwrap()[4..].to_string();
    let first = arrival(&waiting_name_of(d.path(), big));
    wait_for("the big waiter took the p0 place", || {
        waiting_names(d.path())
            .iter()
            .any(|n| name_pid(n) == big && n.starts_with("0010"))
    });
    let moved = waiting_name_of(d.path(), big);
    assert_eq!(arrival(&moved), first, "the first arrival is kept: {moved}");
    assert_one_file_per_waiter(d.path(), &[big, small]);
    // Band 0 of p0 against the p0 waiter that arrived later: the arrival decides.
    let small_name = waiting_name_of(d.path(), small);
    assert!(small_name.starts_with("0010"), "{small_name}");
    let by_name: Vec<u32> = waiting_names(d.path())
        .iter()
        .map(|n| name_pid(n))
        .collect();
    assert_eq!(by_name, [big, small]);
    let s = status(d.path());
    let w = s["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["pid"].as_u64() == Some(u64::from(big)))
        .unwrap();
    assert_eq!(
        (&w["priority"], &w["size_band"]),
        (&Value::from("p0"), &Value::from(0)),
        "{s}"
    );
    assert_eq!(w["aged"], true, "{s}");
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
    }
    assert_eq!(lines_of(&order), ["big", "p0-small"]);
}

/// AC-4 (REQ-6): a p0 waiter with many targets (band 8) is not exempt from the age cap. It queues
/// behind a p0 waiter with few targets (band 0) that arrived after it; once it has waited the cap
/// it takes band 0 of the p0 place with its own first arrival, prints the age-cap line once, and
/// runs first. A p0 waiter already in band 0 never ages (`prio_c7`).
#[test]
fn size_s4_a_p0_waiter_in_band_8_past_the_age_cap_takes_band_0_with_its_arrival() {
    let d = tempfile::tempdir().unwrap();
    let m = tempfile::tempdir().unwrap();
    let (release, order) = (m.path().join("release"), m.path().join("order"));
    let holder = start_holder(d.path(), m.path(), &release);
    let plan: [(&str, String); 2] = [
        (
            "p0-big",
            format!("{},age_cap_secs=3", sized_ranked_machine("C-11", "p0", 400)),
        ),
        ("p0-small", sized_ranked_machine("C-10", "p0", 10)),
    ];
    let mut callers: Vec<(&str, Spawned)> = Vec::new();
    let mut live: Vec<std::sync::mpsc::Receiver<String>> = Vec::new();
    for (i, (tag, machine)) in plan.iter().enumerate() {
        let script = format!("echo '{tag}' >> '{}'", order.display());
        let mut c = queued(d.path(), "1", tag, machine, m.path(), m.path(), &script);
        live.push(c.stdout_lines());
        callers.push((*tag, c));
        wait_for("the caller is registered", || {
            waiting_names(d.path()).len() == i + 1
        });
    }
    let (big, small) = (callers[0].1.id(), callers[1].1.id());
    let arrival = |n: &str| n.split('-').next().unwrap()[4..].to_string();
    let first = arrival(&waiting_name_of(d.path(), big));
    let mut seen: Vec<String> = Vec::new();
    wait_for("the big p0 waiter printed its age-cap line", || {
        drain_lines(&live[0], &mut seen);
        seen.iter().any(|l| l.contains("past the 3s age cap"))
    });
    let moved = waiting_name_of(d.path(), big);
    assert!(moved.starts_with("0010"), "band 0 of p0: {moved}");
    assert_eq!(arrival(&moved), first, "the first arrival is kept: {moved}");
    assert_one_file_per_waiter(d.path(), &[big, small]);
    assert!(waiting_name_of(d.path(), small).starts_with("0010"));
    let by_name: Vec<u32> = waiting_names(d.path())
        .iter()
        .map(|n| name_pid(n))
        .collect();
    assert_eq!(by_name, [big, small]);
    let s = status(d.path());
    let w = s["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["pid"].as_u64() == Some(u64::from(big)))
        .unwrap();
    assert_eq!(
        (&w["priority"], &w["size_band"]),
        (&Value::from("p0"), &Value::from(0)),
        "{s}"
    );
    fs::write(&release, "").unwrap();
    assert!(holder.finish().status.success());
    let mut outs = Vec::new();
    for (tag, c) in callers {
        let out = c.finish();
        assert!(out.status.success(), "{tag}: {}", text(&out));
        outs.push(out);
    }
    assert_eq!(lines_with(&outs[0], "past the 3s age cap"), 1);
    assert_eq!(lines_of(&order), ["p0-big", "p0-small"]);
}
