//! SPEC-20261221-host-procstart-forms AC-12 (REQ-15): the leader's early release of a card whose
//! holder's host session record has a `procStart` of clock ticks (the form the host writes on
//! Linux). A holder whose process runs keeps the card; one whose process ended loses it. The
//! ticks are read from a real `/proc`, so both tests run on Linux only and are ignored elsewhere.
//!
//! Every command runs against a temporary HOME and a temporary git repository; the holder is a
//! `sleep` child of the test, never a session of this machine.
#![cfg(unix)]
mod common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const REASON: &str = "the holder's terminal is gone and the card waits for a new lane";
const LEADER: u64 = 100;

/// A well-formed host session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

struct World {
    home: TempHome,
    /// The folder the commands run in: no git worktree.
    host: tempfile::TempDir,
    project: PathBuf,
    /// A worktree with its work pushed: clean.
    wt: PathBuf,
    path_env: std::ffi::OsString,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git_in(&project, &["add", "a.txt"]);
    git_in(&project, &["commit", "-q", "-m", "init"]);
    let host = tempfile::Builder::new()
        .prefix("moai-test-host-")
        .tempdir()
        .unwrap();
    let bare = host.path().join("remote.git");
    fs::create_dir_all(&bare).unwrap();
    git_in(&bare, &["init", "-q", "--bare", "-b", "main"]);
    let wt = host.path().join("wt");
    fs::create_dir_all(&wt).unwrap();
    git_in(&wt, &["init", "-q", "-b", "main"]);
    fs::write(wt.join("a.txt"), "a\n").unwrap();
    git_in(&wt, &["add", "a.txt"]);
    git_in(&wt, &["commit", "-q", "-m", "first"]);
    git_in(&wt, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git_in(&wt, &["push", "-q", "origin", "main"]);
    // The registry lookup spawns `git`, so the directory of this runner's `git` goes back into
    // a minimal PATH.
    let mut path_env = std::env::var_os("PATH")
        .and_then(|p| {
            std::env::split_paths(&p)
                .find(|d| d.join("git").is_file())
                .map(|d| d.into_os_string())
        })
        .unwrap_or_default();
    path_env.push(":/usr/bin:/bin");
    World {
        home,
        host,
        project,
        wt,
        path_env,
    }
}

impl World {
    /// `moai card <args> --project <project>`, as `session` (none: no session id).
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        let project = self.project.to_str().unwrap();
        all.extend_from_slice(&["--project", project]);
        let mut cmd = self.home.command(&all);
        cmd.current_dir(self.host.path());
        cmd.env("PATH", &self.path_env);
        // A runner's own helper process whose working folder `/proc` refuses must not decide a
        // fixture's answer; a debug build skips it with this set.
        cmd.env("MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE", "1");
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    /// The registry entry of the leader window: name `leader`, mode `leader`.
    fn register_leader(&self, session: &str) {
        let out = Command::new(common::MOAI_BIN)
            .arg("session-register")
            .arg(&self.project)
            .args(["--name", "leader", "--mode", "leader"])
            .env("HOME", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("CODEX_THREAD_ID")
            .env(SESSION_VAR, session)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    /// A host session record of `session` for process `pid` with the `procStart` text `start`,
    /// in the default config root under the temporary HOME.
    fn host_record(&self, session: &str, pid: u32, start: &str) {
        let dir = self.home.path().join(".claude").join("sessions");
        fs::create_dir_all(&dir).unwrap();
        let record = json!({"sessionId": session, "pid": pid, "procStart": start});
        fs::write(
            dir.join(format!("{pid}.json")),
            serde_json::to_vec(&record).unwrap(),
        )
        .unwrap();
    }

    /// A ready card taken by `holder` in `worktree` on the branch `main`.
    fn taken(&self, holder: &str, scope: &str) -> String {
        let added = result(&self.card(
            None,
            &["add", "--title", "t", "--scope", scope, "--ac", "fixture"],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        result(&self.card(
            Some(holder),
            &[
                "take",
                &name,
                "--worktree",
                self.wt.to_str().unwrap(),
                "--branch",
                "main",
            ],
        ));
        name
    }

    /// `card release --by leader` as the registered leader session.
    fn release_as_leader(&self, card: &str) -> Output {
        self.card(
            Some(&sid(LEADER)),
            &[
                "release",
                card,
                "--generation",
                "1",
                "--by",
                "leader",
                "--reason",
                REASON,
            ],
        )
    }

    fn rows(&self, sql: &str) -> Vec<Value> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l.conn().prepare(sql).unwrap();
        let n = st.column_count();
        st.query_map([], |r| {
            Ok(Value::Array(
                (0..n)
                    .map(|i| match r.get_ref(i).unwrap() {
                        rusqlite::types::ValueRef::Integer(v) => json!(v),
                        rusqlite::types::ValueRef::Text(t) => {
                            json!(String::from_utf8_lossy(t).to_string())
                        }
                        _ => Value::Null,
                    })
                    .collect(),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// The payload of the card's `reserve` event.
    fn reserve_payload(&self) -> Value {
        let rows = self.rows("SELECT payload FROM event WHERE kind = 'reserve' ORDER BY event_id");
        serde_json::from_str(rows[0][0].as_str().unwrap()).unwrap()
    }
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn result(out: &Output) -> Value {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// A refusal: exit 1, `ok` false; the kind and the message.
fn refusal(out: &Output) -> (String, String) {
    assert_eq!(
        out.status.code(),
        Some(1),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    (
        v["error"]["kind"].as_str().unwrap().to_string(),
        v["error"]["message"].as_str().unwrap().to_string(),
    )
}

fn sleeper_in(dir: &Path) -> Child {
    Command::new("sleep")
        .arg("30")
        .current_dir(dir)
        .stdin(Stdio::null())
        .spawn()
        .expect("start sleep")
}

fn reap(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// The ticks form of `procStart` for a running `pid`: field 22 of its `/proc` stat.
fn ticks_of(pid: u32) -> String {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).expect("a Linux /proc");
    stat.rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .nth(19)
        .unwrap()
        .to_string()
}

/// A holder whose host record has ticks and whose process still runs keeps the card: the leader's
/// early release is refused and nothing changes.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "reads a real /proc")]
fn early_reclaim_keeps_a_live_holder_with_a_numeric_start() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let mut host = sleeper_in(w.host.path());
    w.host_record(&sid(1), host.id(), &ticks_of(host.id()));
    let card = w.taken(&sid(1), "src/runs/");
    let before = w.rows("SELECT * FROM reservation");
    let refused = w.release_as_leader(&card);
    reap(&mut host);
    let (kind, message) = refusal(&refused);
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("lease_live"), "{message}");
    assert_eq!(
        w.rows("SELECT * FROM reservation"),
        before,
        "nothing was written"
    );
}

/// A holder whose host record has ticks and whose process ended loses the card: the take recorded
/// the process in the ledger form, and the release goes through.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "reads a real /proc")]
fn early_reclaim_takes_an_ended_holder_with_a_numeric_start() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let mut host = sleeper_in(w.host.path());
    w.host_record(&sid(1), host.id(), &ticks_of(host.id()));
    let card = w.taken(&sid(1), "src/exited/");
    let reserve = w.reserve_payload();
    assert_eq!(
        reserve["host_process"]["pid"],
        json!(host.id()),
        "the take records the host process: {reserve}"
    );
    reap(&mut host);
    let got = result(&w.release_as_leader(&card));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
}
