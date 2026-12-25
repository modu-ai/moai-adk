//! SPEC-20261223-lane-rename-follow (GitHub #3268 item 4): `moai session-register
//! --await-rename` waits until the host's session record of this session carries an `agent-`
//! name and then registers that name, so `/rename` needs no further line. Every case runs in a
//! temporary git project with a temporary HOME and configuration folder; nothing of this machine
//! is read.
#![cfg(unix)]
mod common;

use common::CleanEnv;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const ME: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";
/// The listed name of a window nobody has renamed.
const PROVISIONAL: &str = "moai-adk-3f";
/// Longer than any answer below needs; a command still running then is killed and the test fails.
const LIMIT: Duration = Duration::from_secs(30);

struct Fixture {
    _root: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
    config: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        let repo = base.join("project");
        let home = base.join("home");
        let config = base.join("config");
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(config.join("sessions")).unwrap();
        assert!(common::git::command()
            .args(["init", "-q"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success());
        Fixture {
            _root: root,
            repo,
            home,
            config,
        }
    }

    fn command(&self, session: Option<&str>, args: &[&str]) -> Command {
        let mut command = Command::new(common::MOAI_BIN);
        command
            .arg("session-register")
            .args(args)
            .current_dir(&self.repo)
            .clean_env()
            .env("HOME", &self.home)
            .env("CLAUDE_CONFIG_DIR", &self.config)
            .env("PATH", common::git::path_env())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(id) = session {
            command.env("CLAUDE_CODE_SESSION_ID", id);
        }
        command
    }

    /// The `result` of a successful command of `session`.
    fn answer(&self, session: &str, args: &[&str]) -> Value {
        finish(self.spawn(Some(session), args)).result()
    }

    fn spawn(&self, session: Option<&str>, args: &[&str]) -> Child {
        self.command(session, args).spawn().unwrap()
    }

    /// The waiting command of this session, with `secs` to wait.
    fn wait(&self, secs: &str) -> Child {
        self.spawn(Some(ME), &[".", "--await-rename", "--wait-secs", secs])
    }

    fn register(&self, session: &str, name: &str) -> Value {
        self.answer(session, &[".", "--name", name, "--mode", "agent"])
    }

    fn record_file(&self, pid: u32) -> PathBuf {
        self.config.join("sessions").join(format!("{pid}.json"))
    }

    /// The host's record of this session under `pid`, replaced in one step.
    fn record(&self, pid: u32, name: &str) {
        let body = serde_json::json!({"sessionId": ME, "pid": pid, "name": name});
        let tmp = self.config.join("sessions").join(format!("{pid}.tmp"));
        fs::write(&tmp, body.to_string()).unwrap();
        fs::rename(tmp, self.record_file(pid)).unwrap();
    }

    fn registry(&self) -> PathBuf {
        moai_cli::lane_registry::registry_dir(&self.repo).unwrap()
    }

    /// Every file of the registry with its bytes, the lock file aside.
    fn snapshot(&self) -> BTreeMap<String, Vec<u8>> {
        let Ok(entries) = fs::read_dir(self.registry()) else {
            return BTreeMap::new();
        };
        entries
            .map(|e| e.unwrap())
            .filter(|e| e.file_type().unwrap().is_file())
            .map(|e| {
                (
                    e.file_name().to_string_lossy().into_owned(),
                    fs::read(e.path()).unwrap(),
                )
            })
            .filter(|(name, _)| name.ends_with(".json") || name.ends_with(".sessions"))
            .collect()
    }

    fn entries(&self) -> Vec<Value> {
        self.answer(ME, &["--list"])["entries"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn lane_check(&self, name: &str) -> String {
        self.answer(ME, &["--lane-check", name])["status"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

struct Done {
    success: bool,
    json: Value,
    text: String,
}

impl Done {
    fn result(&self) -> Value {
        assert!(self.success, "{}", self.text);
        assert_eq!(self.json["ok"], true, "{}", self.text);
        self.json["result"].clone()
    }
}

fn finish(mut child: Child) -> Done {
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > LIMIT {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("the command was still running after {LIMIT:?}");
        }
        sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().unwrap();
    Done {
        success: out.status.success(),
        json: serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
        text: format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

/// Gives a started command time to read once, and shows it is still waiting.
fn still_waiting(child: &mut Child) {
    sleep(Duration::from_millis(1500));
    assert!(
        child.try_wait().unwrap().is_none(),
        "the command ended before the name changed"
    );
}

/// The pid of a process that has ended.
fn exited_pid() -> u32 {
    let mut child = Command::new("true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

fn assert_no_rename(done: &Done, reason: &str) {
    let result = done.result();
    assert_eq!(result["status"], "no_rename", "{result}");
    assert_eq!(result["reason"], reason, "{result}");
}

#[test]
fn await_rename_registers_the_new_name_and_drops_the_provisional_entry() {
    let fx = Fixture::new();
    let pid = std::process::id();
    fx.record(pid, PROVISIONAL);
    fx.register(ME, PROVISIONAL);
    let mut waiting = fx.wait("600");
    still_waiting(&mut waiting);
    fx.record(pid, "agent-heron");

    let result = finish(waiting).result();

    assert_eq!(result["name"], "agent-heron", "{result}");
    assert_eq!(result["mode"], "agent", "{result}");
    assert_eq!(fx.lane_check("agent-heron"), "lane");
    assert_eq!(fx.lane_check(PROVISIONAL), "not_lane");
    assert_eq!(fx.entries().len(), 1);
    assert!(!fx
        .registry()
        .join(format!("{PROVISIONAL}.sessions"))
        .exists());
    // REQ-5: no name record, nor anything else, is made under HOME.
    let under_home = fs::read_dir(&fx.home).unwrap().count();
    assert_eq!(under_home, 0, "the run wrote under HOME");
}

#[test]
fn await_rename_times_out_and_writes_nothing() {
    let fx = Fixture::new();
    fx.record(std::process::id(), PROVISIONAL);
    fx.register(ME, PROVISIONAL);
    let before = fx.snapshot();

    let done = finish(fx.wait("2"));

    assert_no_rename(&done, "timeout");
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn await_rename_ends_when_its_record_is_gone() {
    let fx = Fixture::new();
    let pid = std::process::id();
    fx.record(pid, PROVISIONAL);
    fx.register(ME, PROVISIONAL);
    let before = fx.snapshot();
    let mut waiting = fx.wait("600");
    still_waiting(&mut waiting);
    fs::remove_file(fx.record_file(pid)).unwrap();

    let done = finish(waiting);

    assert_no_rename(&done, "session_gone");
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn await_rename_ends_when_its_process_has_exited() {
    let fx = Fixture::new();
    fx.record(exited_pid(), PROVISIONAL);
    fx.register(ME, PROVISIONAL);
    let before = fx.snapshot();

    let done = finish(fx.wait("600"));

    assert_no_rename(&done, "session_gone");
    assert_eq!(fx.snapshot(), before);
}

/// A record left by an earlier process of the same session (a resume) keeps its old name; only
/// a record whose process has not exited says what the session is called now.
#[test]
fn await_rename_ignores_the_name_of_an_exited_record() {
    let fx = Fixture::new();
    fx.record(std::process::id(), PROVISIONAL);
    fx.record(exited_pid(), "agent-stale");

    let done = finish(fx.wait("2"));

    assert_no_rename(&done, "timeout");
    assert!(fx.snapshot().is_empty());
}

#[test]
fn await_rename_refuses_a_held_name() {
    let fx = Fixture::new();
    let pid = std::process::id();
    fx.register(OTHER, "agent-heron");
    fx.record(pid, PROVISIONAL);
    fx.register(ME, PROVISIONAL);
    let before = fx.snapshot();
    let mut waiting = fx.wait("600");
    still_waiting(&mut waiting);
    fx.record(pid, "agent-heron");

    let done = finish(waiting);

    assert!(!done.success, "{}", done.text);
    assert!(
        done.text.contains("in use by another instance"),
        "{}",
        done.text
    );
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn await_rename_without_a_session_id_refuses() {
    let fx = Fixture::new();
    fx.record(std::process::id(), "agent-heron");

    let done = finish(fx.spawn(None, &[".", "--await-rename", "--wait-secs", "600"]));

    assert!(!done.success, "{}", done.text);
    assert!(done.text.contains("no host session id"), "{}", done.text);
    assert!(fx.snapshot().is_empty());
}

#[test]
fn a_registration_after_the_wait_keeps_one_entry() {
    let fx = Fixture::new();
    fx.record(std::process::id(), "agent-heron");

    let first = finish(fx.wait("600")).result();
    let again = fx.register(ME, "agent-heron");

    assert_eq!(again["status"], "renewed", "{again}");
    assert_eq!(again["instance"], first["instance"], "{again}");
    assert_eq!(fx.entries().len(), 1);
}

#[test]
fn two_waits_of_one_session_end_in_one_entry() {
    let fx = Fixture::new();
    let pid = std::process::id();
    fx.record(pid, PROVISIONAL);
    let mut one = fx.wait("600");
    let mut two = fx.wait("600");
    still_waiting(&mut one);
    still_waiting(&mut two);
    fx.record(pid, "agent-heron");

    let (one, two) = (finish(one).result(), finish(two).result());

    assert_eq!(one["instance"], two["instance"], "{one} {two}");
    assert_eq!(fx.entries().len(), 1);
}
