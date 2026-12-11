//! Rust port of the Python module `tests/mutate_deadline_test.py` (11
//! `def test_` methods; SPEC-20261210-rust-mutate REQ-2): the handshake-driven
//! deadline contracts of `run_target`. No wall-clock startup assumption is
//! made anywhere: the deadline reads an injected clock, and a real helper
//! child proves each ordering through ordinary IPC (a READY line out, one `X`
//! byte in), never through elapsed time or an OS kill.
//!
//! Altitude moves, the way the sibling modules document theirs:
//! - The Python helper was an inline `python -I -c` program; the port's
//!   helper is a POSIX sh script spawned through the same seam (`sh -c`), so
//!   the module is unix-only like its siblings. The Windows `cargo.bat` shim
//!   the Python CLI test wrote has no counterpart here; the release run
//!   measures Windows (SPEC AC-4).
//! - Python's `faulthandler.dump_traceback_later` watchdog (card C-910) has no
//!   in-process Rust equivalent. Every wait in this module is bounded by
//!   construction instead: the helper exits on stdin EOF, [`HelperChild`]
//!   waits for it with a 30 second budget and kills its own child after that,
//!   and no test blocks on a read it cannot satisfy.
//! - Python's `ProcessProxy.__getattr__` delegation is the
//!   [`runner::SpawnedChild`] trait, and the test case's attributes are one
//!   shared [`Harness`] the fake spawn, started and stop seams all write.
//! - The actual-CLI test patched `runner.run_target` with a function that
//!   injected the seams; the port installs the same function through
//!   [`runner::install_target_hook`], which [`runner::execute`] consults at
//!   its single `run_target` call.
//! - The CLI test owns process `cwd`/env surgery, so (like the source-safety
//!   module) it re-execs this harness with only itself selected; the parent
//!   pins the child's own `1 passed;` summary so a vacuous selection fails
//!   loudly.

#![cfg(unix)]

use crate::runner::{self, CommunicateFailure, Env, Error, Root, SpawnOptions, SpawnedChild};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What the target hook saw per call: the cargo argv, the clone it ran in and the timeout.
type ObservedCalls = Vec<(Vec<String>, PathBuf, f64)>;

const OLD: &str = "pub fn answer() -> u32 { 41 }";
const NEW: &str = "pub fn answer() -> u32 { 42 }";
const OTHER_LINE: &str = "pub fn other() -> u32 { 9 }";
const SENTINEL_BYTES: &[u8] = b"external bytes must survive\n";

/// The re-exec marker distinguishing an isolated child harness from the
/// parent that spawned it.
const ISOLATION_MARKER: &str = "MUTATE_DEADLINE_ISOLATED";

/// How long a test waits for its own helper to exit before killing it.
const HELPER_EXIT_BUDGET: Duration = Duration::from_secs(30);

/// Python `HELPER`: this real child waits for ordinary IPC. It prints READY,
/// reads one byte that must be `X`, then prints cargo-protocol output (one
/// compiler artifact, `build-finished`) and a failing libtest summary, and
/// exits 101. Only shell builtins run, so the child needs no PATH.
const HELPER: &str = r#"printf 'READY\n'
IFS= read -r c || :
[ "$c" = X ] || exit 3
printf '%s\n' '{"reason": "compiler-artifact", "package_id": "fixture 0.1.0", "manifest_path": "Cargo.toml", "target": {"name": "fixture", "kind": ["lib"], "crate_types": ["lib"]}, "profile": {"test": true}, "executable": "fixture", "filenames": [], "fresh": false}'
printf '%s\n' '{"reason": "build-finished", "success": true}'
printf 'test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 filtered out;\n'
exit 101
"#;

/// One recorded seam event (Python's `self.events` tuples).
#[derive(Clone, Debug, PartialEq)]
enum Event {
    /// `("spawn", clock)`.
    Spawn(f64),
    /// `("ready", clock)`.
    Ready(f64),
    /// `("communicate", timeout)`.
    Communicate(Option<f64>),
    /// `("stop", force)`.
    Stop(bool),
}

/// What the harness observed about one spawned helper (Python
/// `ProcessProxy`'s `calls`, `released` and `ready`).
#[derive(Default)]
struct Observed {
    /// The `timeout` of every `communicate` call, in order.
    calls: Vec<Option<f64>>,
    released: bool,
    ready: bool,
}

/// The Python test case's attributes: the injected clock, the recorded events
/// and the behaviour switches the seams read.
struct Harness {
    /// Python `Clock.value`, starting at 100.0.
    clock: Cell<f64>,
    events: RefCell<Vec<Event>>,
    /// One entry per spawned helper (Python `self.processes`).
    processes: RefCell<Vec<Rc<RefCell<Observed>>>>,
    handshake_elapsed: Cell<f64>,
    spawn_elapsed: Cell<f64>,
    expired_before_communicate: Cell<bool>,
    communicate_times_out: Cell<bool>,
    communication_error: Cell<bool>,
    refuse_cleanup: Cell<bool>,
}

fn harness() -> Rc<Harness> {
    Rc::new(Harness {
        clock: Cell::new(100.0),
        events: RefCell::new(Vec::new()),
        processes: RefCell::new(Vec::new()),
        handshake_elapsed: Cell::new(0.0),
        spawn_elapsed: Cell::new(0.0),
        expired_before_communicate: Cell::new(false),
        communicate_times_out: Cell::new(false),
        communication_error: Cell::new(false),
        refuse_cleanup: Cell::new(false),
    })
}

/// Python `ProcessProxy` around a real helper `Popen`: the helper is a real
/// child with piped stdin/stdout/stderr, and the proxy records every
/// `communicate` budget the runner hands it.
struct HelperChild {
    case: Rc<Harness>,
    observed: Rc<RefCell<Observed>>,
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    stderr: Option<ChildStderr>,
    exit: Option<i32>,
}

impl HelperChild {
    /// Python `ProcessProxy.release`: the helper's only way forward is this
    /// byte on its stdin.
    fn release(&mut self) {
        if self.observed.borrow().released {
            return;
        }
        assert!(
            self.observed.borrow().ready,
            "cleanup must follow the READY handshake"
        );
        let mut stdin = self.stdin.take().expect("the helper's stdin is still open");
        stdin.write_all(b"X").expect("write the release byte");
        stdin.flush().expect("flush the release byte");
        // Dropping the handle closes the pipe, so the helper's read ends.
        drop(stdin);
        self.observed.borrow_mut().released = true;
    }

    /// Python `process.wait(timeout=30)`: bounded, then the harness kills its
    /// own helper and fails loudly instead of hanging the suite.
    fn wait(&mut self) {
        if self.exit.is_some() {
            return;
        }
        let started = Instant::now();
        loop {
            match self.child.try_wait().expect("poll the helper") {
                Some(status) => {
                    self.exit = Some(status.code().unwrap_or(-1));
                    return;
                }
                None if started.elapsed() > HELPER_EXIT_BUDGET => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    panic!("the helper did not exit within {HELPER_EXIT_BUDGET:?}");
                }
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }
}

impl Drop for HelperChild {
    /// Python `cleanup_helpers`: even a controlled cleanup-refusal test
    /// disposes of its own helper through IPC — closing stdin ends the
    /// helper's read — and no host kill is retried or bypassed (the bounded
    /// kill below only ever targets this one helper process).
    fn drop(&mut self) {
        self.stdin = None;
        if self.exit.is_some() {
            return;
        }
        let started = Instant::now();
        while self.child.try_wait().ok().flatten().is_none() {
            if started.elapsed() > HELPER_EXIT_BUDGET {
                let _ = self.child.kill();
                let _ = self.child.wait();
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl SpawnedChild for HelperChild {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }

    fn communicate(
        &mut self,
        timeout: Option<f64>,
    ) -> Result<(Vec<u8>, Vec<u8>), CommunicateFailure> {
        self.observed.borrow_mut().calls.push(timeout);
        self.case
            .events
            .borrow_mut()
            .push(Event::Communicate(timeout));
        assert!(self.observed.borrow().ready, "communicate before READY");
        if self.case.expired_before_communicate.get() {
            assert!(
                self.observed.borrow().released,
                "expired deadline must stop before even calling communicate"
            );
            assert!(
                timeout.is_none(),
                "expired deadline must not carry a budget"
            );
        }
        if timeout.is_some() && self.case.communication_error.get() {
            return Err(CommunicateFailure::Io(
                "controlled communicate failure".into(),
            ));
        }
        if timeout.is_some() && self.case.communicate_times_out.get() {
            return Err(CommunicateFailure::Timeout {
                stdout: Vec::new(),
                stderr: Vec::new(),
            });
        }
        self.release();
        // The requested budget belongs to the injected clock, not OS wall
        // time. Timeout/error outcomes above are controlled; IPC drain is
        // functional.
        let mut stdout = Vec::new();
        self.stdout
            .read_to_end(&mut stdout)
            .map_err(|e| CommunicateFailure::Io(e.to_string()))?;
        let mut stderr = Vec::new();
        if let Some(mut pipe) = self.stderr.take() {
            pipe.read_to_end(&mut stderr)
                .map_err(|e| CommunicateFailure::Io(e.to_string()))?;
        }
        self.wait();
        Ok((stdout, stderr))
    }

    fn exit_code(&self) -> Option<i32> {
        self.exit
    }

    fn reap_if_exited(&mut self) -> bool {
        match self.child.try_wait() {
            Ok(Some(status)) => {
                self.exit = Some(status.code().unwrap_or(-1));
                true
            }
            _ => false,
        }
    }

    fn read_stdout_line(&mut self) -> Option<String> {
        let mut line = String::new();
        match self.stdout.read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_string()),
        }
    }
}

impl Harness {
    /// Python `DeadlineHandshakeTests.spawn`: record the event, run the
    /// requested argv with piped stdin (the test owns the helper's input),
    /// then advance the clock by `spawn_elapsed`.
    fn spawn(self: &Rc<Self>, options: &SpawnOptions) -> Result<Box<dyn SpawnedChild>, Error> {
        self.events
            .borrow_mut()
            .push(Event::Spawn(self.clock.get()));
        let mut command = Command::new(&options.argv[0]);
        command
            .args(&options.argv[1..])
            .current_dir(&options.cwd)
            .env_clear()
            .envs(&options.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if options.new_session {
            command.process_group(0);
        }
        let mut child = command.spawn().map_err(|e| Error::Io(e.to_string()))?;
        let observed = Rc::new(RefCell::new(Observed::default()));
        self.processes.borrow_mut().push(Rc::clone(&observed));
        self.clock.set(self.clock.get() + self.spawn_elapsed.get());
        Ok(Box::new(HelperChild {
            case: Rc::clone(self),
            observed,
            stdin: child.stdin.take(),
            stdout: BufReader::new(child.stdout.take().expect("piped stdout")),
            stderr: child.stderr.take(),
            child,
            exit: None,
        }))
    }

    /// Python `DeadlineHandshakeTests.started`: the READY handshake, then
    /// the clock advances by `handshake_elapsed`.
    fn started(&self, process: &mut dyn SpawnedChild) {
        let line = process.read_stdout_line();
        assert_eq!(line.as_deref(), Some("READY"));
        let helper = process
            .as_any()
            .downcast_mut::<HelperChild>()
            .expect("the harness only spawns helpers");
        helper.observed.borrow_mut().ready = true;
        self.events
            .borrow_mut()
            .push(Event::Ready(self.clock.get()));
        self.clock
            .set(self.clock.get() + self.handshake_elapsed.get());
    }

    /// Python `DeadlineHandshakeTests.stop`: record, optionally refuse, else
    /// release the helper and wait for it.
    fn stop(&self, process: &mut dyn SpawnedChild, force: bool) -> Result<(), Error> {
        self.events.borrow_mut().push(Event::Stop(force));
        if self.refuse_cleanup.get() {
            return Err(Error::UnsafeProcess("controlled cleanup refusal".into()));
        }
        let helper = process
            .as_any()
            .downcast_mut::<HelperChild>()
            .expect("the harness only spawns helpers");
        helper.release();
        helper.wait();
        Ok(())
    }

    /// `run_target` with the harness seams injected (Python `invoke`), plus
    /// the contract every outcome shares.
    fn run(self: &Rc<Self>, argv: &[String], workspace: &Path, env: &Env, timeout: f64) -> Value {
        let clock_case = Rc::clone(self);
        let clock = move || clock_case.clock.get();
        let started_case = Rc::clone(self);
        let mut started = move |p: &mut dyn SpawnedChild| started_case.started(p);
        let spawn_case = Rc::clone(self);
        let mut spawn = move |o: &SpawnOptions| spawn_case.spawn(o);
        let stop_case = Rc::clone(self);
        let mut stop = move |p: &mut dyn SpawnedChild, force: bool| stop_case.stop(p, force);
        let (row, interrupted) = runner::run_target(
            argv,
            workspace,
            env,
            timeout,
            Some(&clock),
            Some(&mut started),
            Some(&mut spawn),
            Some(&mut stop),
        );
        assert!(!interrupted);
        assert!(row["timed_out"].is_boolean(), "row: {row}");
        row
    }

    /// The process the test observed (Python `self.processes[0]`).
    fn process(&self, index: usize) -> Rc<RefCell<Observed>> {
        Rc::clone(&self.processes.borrow()[index])
    }

    fn has_stop(&self, force: Option<bool>) -> bool {
        self.events
            .borrow()
            .iter()
            .any(|event| match (event, force) {
                (Event::Stop(_), None) => true,
                (Event::Stop(f), Some(wanted)) => *f == wanted,
                _ => false,
            })
    }
}

fn helper_argv() -> Vec<String> {
    ["sh", "-c", HELPER, "--lib"]
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

fn process_env() -> Env {
    std::env::vars().collect()
}

/// Python `invoke(timeout=10)` for the unit-level cases.
fn invoke(case: &Rc<Harness>, workspace: &Path) -> Value {
    case.run(&helper_argv(), workspace, &process_env(), 10.0)
}

/// Python `assert_expired`: the deadline is gone before `communicate` runs,
/// so the runner stops the child first and never reports an executed target.
fn assert_expired(case: &Rc<Harness>, workspace: &Path, elapsed: f64) -> Value {
    case.handshake_elapsed.set(elapsed);
    case.expired_before_communicate.set(true);
    let row = invoke(case, workspace);
    assert_eq!(row["timed_out"], true, "row: {row}");
    assert_eq!(row["status"], "error");
    assert!(row["error"].as_str().unwrap().contains("timed out"));
    assert!(case.has_stop(Some(true)), "events: {:?}", case.events);
    assert!(case.process(0).borrow().released);
    assert!(case.process(0).borrow().calls.iter().all(Option::is_none));
    // A summary produced during cleanup is not evidence of an executed target.
    assert_ne!(row["status"], "FAILED");
    row
}

#[test]
fn expired_deadline_stops_before_communicate() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    assert_expired(&case, dir.path(), 11.0);
}

#[test]
fn exact_deadline_is_expired_before_communicate() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    assert_expired(&case, dir.path(), 10.0);
}

#[test]
fn not_expired_uses_remaining_budget() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    case.handshake_elapsed.set(2.0);
    let row = invoke(&case, dir.path());
    assert_eq!(row["timed_out"], false, "row: {row}");
    assert_eq!(case.process(0).borrow().calls, vec![Some(8.0)]);
    assert_eq!(
        (&row["status"], &row["passed"], &row["failed"]),
        (&json!("FAILED"), &json!(1), &json!(1))
    );
    assert!(case.has_stop(None));
}

#[test]
fn slow_ready_startup_expires_without_wall_clock_assumption() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    assert_expired(&case, dir.path(), 10000.0);
    let kinds: Vec<Event> = case.events.borrow().iter().take(2).cloned().collect();
    assert_eq!(kinds, vec![Event::Spawn(100.0), Event::Ready(100.0)]);
}

#[test]
fn handshake_does_not_reset_original_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    case.handshake_elapsed.set(7.0);
    let row = invoke(&case, dir.path());
    assert_eq!(row["timed_out"], false);
    assert_eq!(case.process(0).borrow().calls, vec![Some(3.0)]);
}

#[test]
fn deadline_begins_after_owned_process_creation() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    case.spawn_elapsed.set(10000.0);
    case.handshake_elapsed.set(2.0);
    let row = invoke(&case, dir.path());
    assert_eq!(row["timed_out"], false);
    assert_eq!(case.process(0).borrow().calls, vec![Some(8.0)]);
}

#[test]
fn communicate_timeout_sets_observable_timed_out() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    case.handshake_elapsed.set(2.0);
    case.communicate_times_out.set(true);
    let row = invoke(&case, dir.path());
    assert_eq!(row["timed_out"], true, "row: {row}");
    assert_eq!(row["status"], "error");
    assert_eq!(case.process(0).borrow().calls[0], Some(8.0));
    assert!(case.has_stop(Some(true)), "events: {:?}", case.events);
}

#[test]
fn expired_deadline_cleanup_refusal_is_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    case.handshake_elapsed.set(11.0);
    case.expired_before_communicate.set(true);
    case.refuse_cleanup.set(true);
    let row = invoke(&case, dir.path());
    assert_eq!(row["timed_out"], true, "row: {row}");
    assert_eq!(row["status"], "error");
    assert_eq!(row["quiescent"], false);
    assert!(row["error"]
        .as_str()
        .unwrap()
        .contains("controlled cleanup refusal"));
    assert!(case.process(0).borrow().calls.is_empty());
    assert!(!case.process(0).borrow().released);
}

#[test]
fn communicate_exception_is_error_not_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    case.communication_error.set(true);
    let row = invoke(&case, dir.path());
    assert_eq!(row["timed_out"], false, "row: {row}");
    assert_eq!(row["status"], "error");
    assert!(row["error"]
        .as_str()
        .unwrap()
        .contains("controlled communicate failure"));
}

#[test]
fn process_creation_error_is_not_timeout_and_has_no_child() {
    let dir = tempfile::tempdir().unwrap();
    let case = harness();
    let clock_case = Rc::clone(&case);
    let clock = move || clock_case.clock.get();
    let mut fail_spawn = |_: &SpawnOptions| -> Result<Box<dyn SpawnedChild>, Error> {
        Err(Error::Io("controlled creation failure".into()))
    };
    let (row, interrupted) = runner::run_target(
        &helper_argv(),
        dir.path(),
        &process_env(),
        10.0,
        Some(&clock),
        None,
        Some(&mut fail_spawn),
        None,
    );
    assert!(!interrupted);
    assert_eq!(row["timed_out"], false, "row: {row}");
    assert_eq!(row["status"], "error");
    assert!(row["error"]
        .as_str()
        .unwrap()
        .contains("controlled creation failure"));
    assert!(case.processes.borrow().is_empty());
    assert!(case.events.borrow().is_empty());
}

/// One test owns process `cwd`/env surgery, so it runs in a re-exec of this
/// harness with only itself selected (see the module docs).
fn isolated(name: &str, body: fn()) {
    if std::env::var_os(ISOLATION_MARKER).is_some() {
        body();
        return;
    }
    let full = format!("mutate_deadline_test::{name}");
    let out = Command::new(std::env::current_exe().expect("current test executable"))
        .args([full, "--exact".to_string()])
        .env(ISOLATION_MARKER, "1")
        .output()
        .expect("re-exec the harness");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && stdout.contains("1 passed;"),
        "the isolated child harness failed for {name}: {}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}",
        out.status
    );
}

/// A git child with the fixture's own config isolation.
fn fixture_git(dir: &Path, args: &[&str]) {
    let mut cmd = Command::new(moai_cli::program::resolve("git"));
    cmd.args([
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ])
    .args(args)
    .current_dir(dir);
    cmd.env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY");
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    if let Some(path) = std::env::var_os("PATH") {
        cmd.env("PATH", path);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The env/cwd surgery record: everything `set` touched is restored on drop,
/// unwinding included.
struct EnvGuard {
    saved_vars: Vec<(String, Option<std::ffi::OsString>)>,
    saved_cwd: PathBuf,
}

impl EnvGuard {
    fn enter() -> EnvGuard {
        EnvGuard {
            saved_vars: Vec::new(),
            saved_cwd: std::env::current_dir().expect("current dir"),
        }
    }

    fn set(&mut self, name: &str, value: &str) {
        self.saved_vars
            .push((name.to_string(), std::env::var_os(name)));
        std::env::set_var(name, value);
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.saved_cwd);
        for (name, value) in self.saved_vars.iter().rev() {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }
}

#[test]
fn actual_cli_original_point_two_timeout_preserves_source_and_restores_clone() {
    isolated(
        "actual_cli_original_point_two_timeout_preserves_source_and_restores_clone",
        cli_original_point_two_timeout_body,
    );
}

/// Python's actual-CLI case: the auditor's Cargo command and source fixture
/// stay, only the owned Cargo collaborator is the READY/IPC helper, and the
/// original 0.2 second deadline reaches `run_target` un-inflated.
fn cli_original_point_two_timeout_body() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let source = base.join("source");
    let home = base.join("caller-home");
    let bin = base.join("bin");
    let sentinel = base.join("sentinel");
    for path in [&source, &home, &bin] {
        std::fs::create_dir(path).unwrap();
    }
    std::fs::write(&sentinel, SENTINEL_BYTES).unwrap();

    // The owned Cargo collaborator is the existing READY/IPC helper.
    std::fs::write(bin.join("cargo"), format!("#!/bin/sh\n{HELPER}")).unwrap();
    std::fs::set_permissions(bin.join("cargo"), std::fs::Permissions::from_mode(0o755)).unwrap();

    let original_text = format!("{OLD}\n{OTHER_LINE}\n");
    std::fs::create_dir(source.join("src")).unwrap();
    std::fs::write(source.join("src/lib.rs"), &original_text).unwrap();
    std::fs::write(
        source.join("Cargo.toml"),
        "[package]\nname=\"fixture\"\nversion=\"0.1.0\"\nedition=\"2021\"\n",
    )
    .unwrap();
    std::fs::write(source.join("Cargo.lock"), "version = 3\n").unwrap();
    std::fs::write(source.join(".gitignore"), "/target/\n").unwrap();
    std::fs::write(source.join(".gitattributes"), "kept.txt export-ignore\n").unwrap();
    std::fs::write(source.join("kept.txt"), "HEAD bytes, not archive output\n").unwrap();
    // The committed runner canonicalizes both before its own mkdir(exist_ok).
    std::fs::create_dir_all(source.join("target/mutation-cargo")).unwrap();
    fixture_git(&source, &["init", "-q"]);
    fixture_git(&source, &["config", "user.name", "Fixture"]);
    fixture_git(
        &source,
        &["config", "user.email", "fixture@example.invalid"],
    );
    fixture_git(&source, &["add", "."]);
    fixture_git(&source, &["commit", "-qm", "fixture"]);

    let mut env = Env::new();
    env.insert("HOME".into(), home.display().to_string());
    env.insert(
        "XDG_CONFIG_HOME".into(),
        home.join("xdg").display().to_string(),
    );
    env.insert("GIT_CONFIG_NOSYSTEM".into(), "1".into());
    env.insert("GIT_CONFIG_GLOBAL".into(), "/dev/null".into());
    env.insert("GIT_CONFIG_SYSTEM".into(), "/dev/null".into());
    env.insert("GIT_TERMINAL_PROMPT".into(), "0".into());
    let outer_path = std::env::var("PATH").unwrap_or_default();
    env.insert("PATH".into(), outer_path.clone());
    let path_value = format!("{}:{outer_path}", bin.display());
    let cargo_target = source
        .join("target/mutation-cargo")
        .to_string_lossy()
        .into_owned();

    let spec = json!({
        "schema_version": 1,
        "timeout_seconds": 0.2,
        "mutations": [{"id": "answer", "file": "src/lib.rs", "old": OLD, "new": NEW,
                       "targets": [{"kind": "lib"}]}],
    });
    let spec_path = base.join("spec.json");
    std::fs::write(&spec_path, serde_json::to_string(&spec).unwrap()).unwrap();
    let spec_bytes = std::fs::read(&spec_path).unwrap();

    let root = Root::Path(source.clone());
    let before = runner::source_snapshot(&root, &env, &[]).expect("before snapshot");
    let index = std::fs::read(source.join(".git/index")).unwrap();
    let head = std::fs::read(source.join(".git/HEAD")).unwrap();
    let refs = runner::git(&root, &env, &["show-ref"]).unwrap().stdout;
    assert_eq!(
        std::fs::read(source.join("src/lib.rs")).unwrap(),
        original_text.as_bytes()
    );

    let case = harness();
    case.handshake_elapsed.set(0.2);
    case.expired_before_communicate.set(true);
    let observed: Rc<RefCell<ObservedCalls>> = Rc::default();

    // Python `inject_private_seams`: check the un-inflated deadline and the
    // mutated clone, then run the real `run_target` with the harness seams.
    let hook_case = Rc::clone(&case);
    let hook_observed = Rc::clone(&observed);
    let hook = move |argv: &[String], workspace: &Path, hook_env: &Env, timeout: f64| {
        assert_eq!(
            timeout, 0.2,
            "the original parsed deadline must not be inflated"
        );
        assert_eq!(
            std::fs::read_to_string(workspace.join("src/lib.rs")).unwrap(),
            format!("{NEW}\n{OTHER_LINE}\n")
        );
        hook_observed
            .borrow_mut()
            .push((argv.to_vec(), workspace.to_path_buf(), timeout));
        let clock_case = Rc::clone(&hook_case);
        let clock = move || clock_case.clock.get();
        let started_case = Rc::clone(&hook_case);
        let mut started = move |p: &mut dyn SpawnedChild| started_case.started(p);
        let spawn_case = Rc::clone(&hook_case);
        let mut spawn = move |o: &SpawnOptions| spawn_case.spawn(o);
        let stop_case = Rc::clone(&hook_case);
        let mut stop = move |p: &mut dyn SpawnedChild, force: bool| stop_case.stop(p, force);
        runner::run_target(
            argv,
            workspace,
            hook_env,
            timeout,
            Some(&clock),
            Some(&mut started),
            Some(&mut spawn),
            Some(&mut stop),
        )
    };

    let (report, code) = {
        let mut guard = EnvGuard::enter();
        guard.set("PATH", &path_value);
        guard.set("CARGO_TARGET_DIR", &cargo_target);
        std::env::set_current_dir(&source).expect("enter the source cwd");
        let _hook = runner::install_target_hook(Box::new(hook));
        runner::run_cli(&[
            "--spec".to_string(),
            spec_path.to_string_lossy().into_owned(),
        ])
    };

    assert_eq!(code, 1, "report: {report}");
    assert_eq!(report["status"], "error", "report: {report}");
    assert_eq!(report["source_unchanged"], true);
    assert_eq!(observed.borrow().len(), 1);
    let (_argv, workspace, timeout) = observed.borrow()[0].clone();
    assert_eq!(timeout, 0.2);
    let mutation = &report["mutations"][0];
    assert_eq!(mutation["restored"], true);
    assert_eq!(mutation["restore_diff_exit"], 0);
    assert_eq!(mutation["targets"].as_array().unwrap().len(), 1);
    let target = &mutation["targets"][0];
    assert_eq!(target["timed_out"], true);
    assert_eq!(target["status"], "error");
    assert_ne!(target["status"], "FAILED");
    assert!(case.has_stop(Some(true)), "events: {:?}", case.events);
    assert!(case.process(0).borrow().released);
    assert!(case.process(0).borrow().calls.iter().all(Option::is_none));
    assert_eq!(
        PathBuf::from(report["workspace"].as_str().unwrap()),
        workspace
    );
    assert_eq!(
        std::fs::read(workspace.join("src/lib.rs")).unwrap(),
        original_text.as_bytes()
    );
    let diff = runner::git(&Root::Path(workspace.clone()), &env, &["diff", "HEAD"])
        .unwrap()
        .stdout;
    assert!(diff.is_empty(), "the clone must be restored");
    assert_eq!(
        runner::source_snapshot(&root, &env, &[]).expect("after snapshot"),
        before
    );
    assert_eq!(
        std::fs::read(source.join("src/lib.rs")).unwrap(),
        original_text.as_bytes()
    );
    assert_eq!(std::fs::read(source.join(".git/index")).unwrap(), index);
    assert_eq!(std::fs::read(source.join(".git/HEAD")).unwrap(), head);
    assert_eq!(
        runner::git(&root, &env, &["show-ref"]).unwrap().stdout,
        refs
    );
    assert_eq!(std::fs::read(&spec_path).unwrap(), spec_bytes);
    assert_eq!(
        serde_json::from_slice::<Value>(&spec_bytes).unwrap()["timeout_seconds"],
        0.2
    );
    assert_eq!(std::fs::read(&sentinel).unwrap(), SENTINEL_BYTES);
}
