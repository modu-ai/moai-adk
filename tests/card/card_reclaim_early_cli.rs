//! `moai card reclaim` before the lease ends (SPEC-20261120-reclaim-dead-holder): a reservation
//! whose holder session is proven gone is taken over while its lease still runs, and only then.
//! The proof has three parts: the liveness lookup of the holder session answers launcher-exited,
//! the recorded worktree is gone or clean, and no process has it as its working folder.
//!
//! Every command runs against a temporary HOME and a temporary git repository that holds the
//! session registry; the real `~/.moai` is not read or written. The holder is the session id in
//! the environment (`CLAUDE_CODE_SESSION_ID`).
#![cfg(unix)]

use crate::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const REASON: &str = "the holder's terminal is gone";
const NAME: &str = "agent-1";

/// A well-formed session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

struct World {
    home: TempHome,
    host: tempfile::TempDir,
    project: PathBuf,
    /// A worktree with its work pushed: clean.
    wt: PathBuf,
    path_env: std::ffi::OsString,
}

/// The seam that keeps a runner's own helper process out of the fixtures' answers: on a hosted
/// Linux runner one process of this user has a working folder `/proc` refuses, and the product
/// rightly calls that unproven (C-873). A debug build skips such a process when this is set;
/// macOS `lsof` never listed one. The calls that run inside this process ask for the same on
/// their own thread (`world()`), so no process-wide variable changes.
const SKIP_UNREADABLE: (&str, &str) = ("MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE", "1");

fn world() -> World {
    moai_cli::card::early_reclaim::skip_unreadable_in_this_thread();
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    // The project is a git repository: it holds the session registry.
    git_in(&project, &["init", "-q", "-b", "main"]);
    let host = tempfile::Builder::new()
        .prefix("moai-test-host-")
        .tempdir()
        .unwrap();
    let base = host.path();
    let bare = base.join("remote.git");
    fs::create_dir_all(&bare).unwrap();
    git_in(&bare, &["init", "-q", "--bare", "-b", "main"]);
    let wt = base.join("wt");
    fs::create_dir_all(&wt).unwrap();
    git_in(&wt, &["init", "-q", "-b", "main"]);
    fs::write(wt.join("a.txt"), "a\n").unwrap();
    git_in(&wt, &["add", "a.txt"]);
    git_in(&wt, &["commit", "-q", "-m", "first"]);
    git_in(&wt, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git_in(&wt, &["push", "-q", "origin", "main"]);
    // The command runs with a clean environment; the registry lookup spawns `git`, so the
    // directory of this runner's `git` goes back into a minimal PATH.
    let git_dir = std::env::var_os("PATH")
        .and_then(|p| {
            std::env::split_paths(&p)
                .find(|d| d.join("git").is_file())
                .map(|d| d.into_os_string())
        })
        .unwrap_or_default();
    let mut path_env = git_dir;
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
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_env(session, args, &[])
    }

    /// The same, with `extra` variables added to the command's environment.
    fn card_env(&self, session: Option<&str>, args: &[&str], extra: &[(&str, &str)]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        let project = self.project.to_str().unwrap();
        all.extend_from_slice(&["--project", project]);
        let mut cmd = self.home.command(&all);
        // A folder that is no git worktree: a take without `--worktree` records the worktree of
        // the folder it runs in (SPEC-20261125-card-take-records-worktree).
        cmd.current_dir(self.host.path());
        cmd.env("PATH", &self.path_env);
        cmd.env(SKIP_UNREADABLE.0, SKIP_UNREADABLE.1);
        cmd.envs(extra.iter().copied());
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    /// `moai session-register` for `name`, as the host session `session` (none: no id).
    fn register(&self, name: &str, session: Option<&str>) {
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.arg("session-register")
            .arg(&self.project)
            .args(["--name", name])
            .env("HOME", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove(SESSION_VAR)
            .env_remove("CODEX_THREAD_ID");
        if let Some(s) = session {
            cmd.env(SESSION_VAR, s);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    /// The state of a session whose launcher really ran and has exited: registered under
    /// `name`, a `.live` file nobody locks, and a registry lease that has ended. Nothing but
    /// this state is a proof that a session is gone (audit of the early reclaim, B1).
    fn register_gone(&self, name: &str, session: &str) {
        self.register(name, Some(session));
        fs::write(self.sessions_dir().join(format!("{name}.live")), b"").unwrap();
        self.set_registry_lease(name, -60);
    }

    /// Moves the registry lease of `name` to `offset` seconds from now (negative: ended).
    fn set_registry_lease(&self, name: &str, offset: i64) {
        let file = moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .ok()
            .flatten()
            .unwrap_or_else(|| self.sessions_dir().join(format!("{name}.json")));
        let mut entry: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        let now = self.rows("SELECT unixepoch()")[0][0].as_i64().unwrap();
        entry["lease_until"] = json!(now + offset);
        fs::write(&file, serde_json::to_vec(&entry).unwrap()).unwrap();
    }

    /// A ready card taken by `holder` with the worktree `worktree` (none: no worktree).
    fn taken(&self, holder: &str, worktree: Option<&Path>, scope: &str) -> String {
        self.taken_on(holder, worktree, scope, "main")
    }

    /// The same, with the reservation naming the branch `branch`.
    fn taken_on(&self, holder: &str, worktree: Option<&Path>, scope: &str, branch: &str) -> String {
        let added = result(&self.card(
            None,
            &["add", "--title", "t", "--scope", scope, "--ac", "fixture"],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        let wt = worktree.map(|w| w.to_str().unwrap().to_string());
        let mut args = vec!["take", name.as_str()];
        if let Some(w) = wt.as_deref() {
            args.extend_from_slice(&["--worktree", w, "--branch", branch]);
        }
        result(&self.card(Some(holder), &args));
        name
    }

    fn reclaim_with(&self, session: &str, card: &str, generation: &str, reason: &str) -> Output {
        self.card(
            Some(session),
            &[
                "reclaim",
                card,
                "--generation",
                generation,
                "--by",
                "leader",
                "--reason",
                reason,
            ],
        )
    }

    fn reclaim(&self, session: &str, card: &str, generation: &str) -> Output {
        self.reclaim_with(session, card, generation, REASON)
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

    /// Every row of the tables a reclaim could touch, as text.
    fn dump(&self) -> Vec<String> {
        let mut out = Vec::new();
        for table in ["card", "reservation", "reservation_scope", "event"] {
            for r in self.rows(&format!("SELECT * FROM {table} ORDER BY 1, 2")) {
                out.push(format!("{table}:{r}"));
            }
        }
        out
    }

    /// The registry files with their bytes: what the proof must leave as it was.
    fn registry_bytes(&self) -> Vec<(String, Vec<u8>)> {
        let mut v = Vec::new();
        if let Ok(rd) = fs::read_dir(self.sessions_dir()) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() {
                    v.push((
                        e.file_name().to_string_lossy().into_owned(),
                        fs::read(&p).unwrap_or_default(),
                    ));
                }
            }
        }
        v.sort();
        v
    }

    /// Runs `statement` against the ledger directly: the only way to end a lease (its length is
    /// at least 60 seconds) or to leave a reservation in a status no command leaves it in.
    fn sql(&self, statement: &str) {
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(statement)?;
            Ok(())
        })
        .unwrap();
    }

    fn refused_and_unchanged(&self, out: Output, needle: &str, before: &[String]) -> String {
        let (kind, message) = refusal(&out);
        assert_eq!(kind, "conflict", "{message}");
        assert!(message.contains(needle), "{needle}: {message}");
        assert_eq!(&self.dump(), before, "a refusal wrote something");
        message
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

/// AC-1 (REQ-1, REQ-5): the holder's launcher has exited, the worktree is clean and nobody is
/// in it: the live lease is reclaimed, the new holder gets the next generation with the same
/// scope, worktree and branch, and the reason carries the proof.
#[test]
fn early_reclaim_succeeds() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/early/");
    w.register_gone(NAME, &sid(1));
    let lease_before = w.rows("SELECT lease_until FROM reservation WHERE generation = 1");
    let now = w.rows("SELECT unixepoch()")[0][0].as_i64().unwrap();
    assert!(
        lease_before[0][0].as_i64().unwrap() > now + 3000,
        "the lease is live: {lease_before:?}"
    );

    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));
    assert_eq!(got["reservation"]["status"], json!("held"));
    assert_eq!(got["reservation"]["write_scope"], json!(["src/early/"]));
    assert_eq!(got["previous"]["status"], json!("reclaimed"));
    let reason = got["reason"].as_str().unwrap();
    assert!(reason.starts_with(REASON), "{reason}");
    assert!(
        reason.contains(
            "early reclaim: launcher exited (session agent-1); worktree clean; no process in it"
        ),
        "{reason}"
    );
}

/// A worktree that is gone is a proof too; the reason says so.
#[test]
fn early_reclaim_with_a_gone_worktree() {
    let w = world();
    let gone = w.host.path().join("not-here");
    let card = w.taken(&sid(1), Some(&gone), "src/gone/");
    w.register_gone(NAME, &sid(1));
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    let reason = got["reason"].as_str().unwrap();
    assert!(
        reason.contains("worktree gone; no process in it"),
        "{reason}"
    );
}

/// AC-2 (REQ-2): an alive answer and an unknown answer each leave the live lease refused, with
/// nothing written and the registry as it was.
#[test]
fn refused_without_the_liveness_proof() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/alive/");
    let before = w.dump();

    // Unknown: no registry entry names the holder session.
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "lease", &before);
    assert!(m.contains("liveness is unknown"), "{m}");

    // Unknown: an entry exists but it carries another session's id.
    w.register(NAME, Some(&sid(9)));
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "lease", &before);
    assert!(m.contains("liveness is unknown"), "{m}");

    // Unknown: an entry without any session id.
    w.register("agent-2", None);
    w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "lease", &before);

    // Alive: the entry names the holder session and its launcher holds the lock.
    w.register("agent-3", Some(&sid(1)));
    let held = moai_cli::session::lock_named_live(&w.sessions_dir(), "agent-3").unwrap();
    let bytes = w.registry_bytes();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "lease", &before);
    assert!(m.contains("launcher is still running"), "{m}");
    assert_eq!(
        w.registry_bytes(),
        bytes,
        "the proof wrote into the registry"
    );
    drop(held);
}

/// AC-3 (REQ-3), SPEC-20261209-card-rescue-wip AC-7 (REQ-12): a worktree with an uncommitted
/// change leaves the live lease refused, and the refusal names `card rescue`; the same work
/// committed is handed over with the launcher proof as `kept_commits`; and a reservation that
/// records no worktree is refused.
#[test]
fn refused_without_the_worktree_proof() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/dirty/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();

    fs::write(w.wt.join("new.txt"), "x\n").unwrap();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "worktree dirty", &before);
    assert!(m.contains("holds 1 uncommitted change(s)"), "{m}");
    assert!(
        m.contains("card rescue"),
        "the refusal names the way out: {m}"
    );
    git_in(&w.wt, &["add", "new.txt"]);
    git_in(&w.wt, &["commit", "-q", "-m", "second"]);
    // Committed, on no remote, with the proof that the holder is gone: the commit stays in the
    // worktree for the new holder and the answer names it.
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["kept_commits"]["count"], json!(1), "{got}");
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");

    // No worktree recorded: nothing shows that no work is left.
    let other = w.taken(&sid(3), None, "src/nowt/");
    w.register_gone("agent-4", &sid(3));
    let before = w.dump();
    let m = w.refused_and_unchanged(w.reclaim(&sid(4), &other, "1"), "lease", &before);
    assert!(m.contains("records no worktree"), "{m}");
}

/// SPEC-20261124-card-help-gates AC-3 (REQ-2): the help says that unpushed commits stop the
/// takeover of a live lease and do not stop the takeover of an ended one.
#[test]
fn the_reclaim_help_says_when_unpushed_commits_stop_the_takeover() {
    let w = world();
    let out = w
        .home
        .command(&["card", "reclaim", "--help"])
        .stdin(Stdio::null())
        .output()
        .expect("run moai");
    assert_eq!(out.status.code(), Some(0));
    let help = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for phrase in [
        "Once the lease has ended, commits that sit on no remote-tracking ref do not stop the takeover",
        "While the lease is still live, such commits stop it",
    ] {
        assert!(help.contains(phrase), "`{phrase}` is not in the help: {help}");
    }
}

/// SPEC-20261124-card-help-gates AC-4 (REQ-6): only a `held` reservation whose lease has ended
/// keeps unpushed commits; an `expired_candidate` or `held_for_review` one with the same ended
/// lease goes through the strict gate, which refuses them. Without the `held` test of the gate
/// the takeover gate would let it pass and the ledger would refuse with another sentence.
#[test]
fn a_reservation_that_is_not_held_goes_through_the_strict_gate() {
    // The cases share nothing (each builds its own world in its own temporary HOME), so they
    // run side by side; every assertion stays inside its own case thread.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for status in ["held_for_review", "expired_candidate"] {
            handles.push((
                status,
                s.spawn(move || {
                    let w = world();
                    let card = w.taken(&sid(1), Some(&w.wt), "src/status/");
                    fs::write(w.wt.join("new.txt"), "x\n").unwrap();
                    git_in(&w.wt, &["add", "new.txt"]);
                    git_in(&w.wt, &["commit", "-q", "-m", "second"]);
                    w.sql(&format!(
                    "UPDATE reservation SET status = '{status}', lease_until = unixepoch() - 5 \
                     WHERE status = 'held'"
                ));
                    let before = w.dump();
                    let m = w.refused_and_unchanged(
                        w.reclaim(&sid(2), &card, "1"),
                        "1 unpushed",
                        &before,
                    );
                    assert!(m.contains("worktree dirty"), "{status}: {m}");
                }),
            ));
        }
        let mut failed = Vec::new();
        for (name, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{name}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing case(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// AC-4 (REQ-4): a process whose working folder is inside the worktree leaves the live lease
/// refused; a process in a folder that only starts with the same name does not.
#[test]
fn process_in_the_worktree() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/proc/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();

    let mut inside = sleeper_in(&w.wt);
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "lease", &before);
    assert!(m.contains("running process"), "{m}");
    let _ = inside.kill();
    let _ = inside.wait();

    let sibling = w.host.path().join("wt-2");
    fs::create_dir_all(&sibling).unwrap();
    let mut beside = sleeper_in(&sibling);
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
    let _ = beside.kill();
    let _ = beside.wait();
}

/// AC-10 (REQ-12): a worktree whose only untracked file is a tool cache (the statusline's GitHub
/// counts, under the runtime state folder) counts as clean; an untracked file outside that
/// folder, one beside it and a changed tracked file each keep it dirty
/// (SPEC-20261122-test-defects-session-reclaim REQ-3, REQ-4 widened the one file to the folder).
#[test]
fn a_listed_tool_cache_is_not_work() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/cache/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();

    // The state folder comes from the resolver (leader rule: tests never spell it).
    let cache_dir = moai_cli::state_root::path(&w.wt, "state/github");
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(cache_dir.join("counts.json"), "{\"open_issues\":1}\n").unwrap();

    // The cache plus one real untracked file: the file is work, the count names only it.
    fs::write(w.wt.join("new.txt"), "x\n").unwrap();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "worktree dirty", &before);
    assert!(m.contains("holds 1 uncommitted change(s)"), "{m}");
    fs::remove_file(w.wt.join("new.txt")).unwrap();

    // An untracked file beside the state folder, not under it, is work (REQ-4).
    let beside = moai_cli::state_root::path(&w.wt, "other.json");
    fs::write(&beside, "{}\n").unwrap();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "worktree dirty", &before);
    assert!(m.contains("holds 1 uncommitted change(s)"), "{m}");
    fs::remove_file(&beside).unwrap();

    // A tracked file that changed is work even when a listed cache sits beside it.
    fs::write(w.wt.join("a.txt"), "changed\n").unwrap();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "worktree dirty", &before);
    assert!(m.contains("holds 1 uncommitted change(s)"), "{m}");
    git_in(&w.wt, &["checkout", "--", "a.txt"]);

    // Only the listed cache is left: the reclaim goes through and the cache file stays.
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
    assert!(
        cache_dir.join("counts.json").exists(),
        "the proof deleted a file"
    );
}

/// SPEC REQ-3 (AC-2): every untracked file under the runtime state folder is tool state, not
/// work: the counts file, another file beside it, a file in a folder below, and the earlier
/// generation's state folder. The reclaim goes through and no file is touched.
#[test]
fn a_runtime_state_folder_is_not_work() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/cache/");
    w.register_gone(NAME, &sid(1));
    // The current state folder from the resolver (read before any file is made), and the
    // earlier generation's `.moai/state/` through its constant.
    let state = |sub: &str| moai_cli::state_root::rel(&w.wt, sub);
    let files = [
        state("state/github/counts.json"),
        state("state/github/other.json"),
        state("state/deep/er/inner.txt"),
        format!("{}/state/earlier.json", moai_cli::state_root::MOAI_DIR),
    ];
    for f in &files {
        let p = w.wt.join(f);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "{}\n").unwrap();
    }
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
    for f in &files {
        assert!(w.wt.join(f).exists(), "the proof deleted {f}");
    }
}

/// SPEC-20261218-target-output-clean AC-3, AC-4 (REQ-1, REQ-2): in a worktree whose ignore list
/// has no `target/` line, the tool's own untracked output under the root `target/` is not work
/// and the reclaim goes through with the files left in place; a file beside it, a name that
/// only starts like `target/` and a `target/` below another folder are still work.
#[test]
fn a_target_output_is_not_uncommitted_work() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/out/");
    w.register_gone(NAME, &sid(1));
    let files = [
        "target/check-affected-abc123def456/summary.txt",
        "target/land-batch/x.log",
    ];
    for f in files {
        let p = w.wt.join(f);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "out\n").unwrap();
    }
    for work in ["target-x/a.txt", "sub/target/a.txt"] {
        let p = w.wt.join(work);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "work\n").unwrap();
        let before = w.dump();
        let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "worktree dirty", &before);
        assert!(m.contains("holds 1 uncommitted change(s)"), "{work}: {m}");
        fs::remove_file(&p).unwrap();
    }
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
    for f in files {
        assert!(w.wt.join(f).exists(), "the proof deleted {f}");
    }
}

/// SPEC-20261122-test-defects-session-reclaim AC-6 (REQ-5, REQ-6): a worktree that ignores its
/// runtime state folder, as this repository does, holds an ignored file there: tool state, so
/// the early reclaim goes through and the file stays. An ignored file outside that folder still
/// refuses it and is named.
#[test]
fn an_ignored_state_folder_file_is_not_work() {
    let w = world();
    // The state folder from the resolver, read before any file is made (tests never spell it).
    let state = moai_cli::state_root::rel(&w.wt, "state");
    fs::write(w.wt.join(".gitignore"), format!("{state}/\nscratch/\n")).unwrap();
    git_in(&w.wt, &["add", ".gitignore"]);
    git_in(&w.wt, &["commit", "-q", "-m", "ignore list"]);
    git_in(&w.wt, &["push", "-q", "origin", "main"]);
    let card = w.taken(&sid(1), Some(&w.wt), "src/work/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();

    let counts = w.wt.join(&state).join("github/counts.json");
    fs::create_dir_all(counts.parent().unwrap()).unwrap();
    fs::write(&counts, "{\"open_issues\":1}\n").unwrap();

    // An ignored file outside the state folder is still a draft, and it is the one named.
    fs::create_dir_all(w.wt.join("scratch")).unwrap();
    fs::write(w.wt.join("scratch/draft.md"), "x\n").unwrap();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "ignored entry", &before);
    assert!(m.contains("scratch/"), "{m}");
    fs::remove_file(w.wt.join("scratch/draft.md")).unwrap();
    fs::remove_dir(w.wt.join("scratch")).unwrap();

    // Only the ignored state folder file is left: the reclaim goes through and it stays.
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
    assert!(counts.exists(), "the proof deleted a file");
}

/// SPEC-20261122-test-defects-session-reclaim AC-8 (REQ-9, REQ-10): an untracked folder git
/// cannot open (mode 000) makes `git status` exit 0 with only a warning and list nothing for
/// it; the worktree is unreadable, not clean, so the reclaim is refused and changes nothing.
#[test]
fn an_unreadable_folder_is_not_a_clean_worktree() {
    use std::os::unix::fs::PermissionsExt;
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/locked/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();

    let locked = w.wt.join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("draft.md"), "x\n").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let out = w.reclaim(&sid(2), &card, "1");
    // Opened again before any assertion, so the temporary folder can always be removed.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let m = w.refused_and_unchanged(out, "could not be read", &before);
    assert!(m.contains("worktree unknown"), "{m}");
    // The refusal carries git's own line (AC-14, REQ-18).
    assert!(m.contains("could not open directory"), "{m}");
}

/// AC-9 (REQ-3, REQ-4): an untracked name with a space is read as written (git quotes it in
/// its line form): under the runtime state folder it is tool state, outside it is one
/// uncommitted change.
#[test]
fn a_name_with_a_space_is_read_as_written() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/spaced/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();

    let spaced = w.wt.join("my notes.md");
    fs::write(&spaced, "x\n").unwrap();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "worktree dirty", &before);
    assert!(m.contains("holds 1 uncommitted change(s)"), "{m}");
    fs::remove_file(&spaced).unwrap();

    let cache = moai_cli::state_root::path(&w.wt, "state/github/my counts.json");
    fs::create_dir_all(cache.parent().unwrap()).unwrap();
    fs::write(&cache, "{}\n").unwrap();
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
    assert!(cache.exists(), "the proof deleted a file");
}

/// AC-10 (REQ-11, REQ-12): git writes to its standard error when a trace variable is set, and
/// the reclaim reads any such line as an unreadable worktree; the trace variables of the shell
/// that runs the reclaim never reach the git children, so a clean worktree is still reclaimed
/// and a dirty one is still refused for its work, not for the trace.
#[test]
fn a_git_trace_variable_does_not_make_a_worktree_unreadable() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/traced/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();
    let trace = [
        ("GIT_TRACE", "1"),
        ("GIT_TRACE2", "1"),
        ("GIT_TRACE_SETUP", "1"),
    ];
    let reclaim = |generation: &str| {
        w.card_env(
            Some(&sid(2)),
            &[
                "reclaim",
                &card,
                "--generation",
                generation,
                "--by",
                "leader",
                "--reason",
                REASON,
            ],
            &trace,
        )
    };

    fs::write(w.wt.join("draft.md"), "x\n").unwrap();
    let m = w.refused_and_unchanged(reclaim("1"), "worktree dirty", &before);
    assert!(m.contains("holds 1 uncommitted change(s)"), "{m}");
    fs::remove_file(w.wt.join("draft.md")).unwrap();

    let got = result(&reclaim("1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// AC-12 (REQ-16): git's own configuration can switch the trace2 target to standard error
/// (`trace2.normalTarget`), which the reclaim reads as an unreadable worktree; the git children
/// switch the target off, so a clean worktree is still reclaimed.
#[test]
fn a_trace2_config_does_not_make_a_worktree_unreadable() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/traced2/");
    w.register_gone(NAME, &sid(1));
    // The user-level configuration of the temporary home, which every git child reads.
    fs::write(
        w.home.path().join(".gitconfig"),
        "[trace2]\n\tnormalTarget = 2\n",
    )
    .unwrap();

    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// A clean worktree whose user-level git configuration sends the trace2 target `key` to standard
/// error (`2`) is still reclaimed: the git children switch every trace2 target off.
fn a_trace2_target_config_is_switched_off(key: &str) {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/traced2/");
    w.register_gone(NAME, &sid(1));
    fs::write(
        w.home.path().join(".gitconfig"),
        format!("[trace2]\n\t{key} = 2\n"),
    )
    .unwrap();
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// AC-19 (REQ-15, REQ-16): the event target of the user's git configuration.
#[test]
fn a_trace2_event_target_config_does_not_make_a_worktree_unreadable() {
    a_trace2_target_config_is_switched_off("eventTarget");
}

/// AC-19 (REQ-15, REQ-16): the perf target of the user's git configuration.
#[test]
fn a_trace2_perf_target_config_does_not_make_a_worktree_unreadable() {
    a_trace2_target_config_is_switched_off("perfTarget");
}

/// AC-15 (REQ-19): git writes one line for a name in an attributes file that is not a valid
/// attribute name, exits 0 and lists the worktree completely; the line is noise, so a clean
/// worktree with such a file is reclaimed. The test file is rewritten with the same bytes so git
/// compares its content, reads the attributes and writes the line.
#[test]
fn an_invalid_attribute_line_does_not_make_a_worktree_unreadable() {
    let w = world();
    fs::write(w.wt.join(".gitattributes"), "a.txt we!rd\n").unwrap();
    git_in(&w.wt, &["add", ".gitattributes"]);
    git_in(&w.wt, &["commit", "-q", "-m", "attributes"]);
    git_in(&w.wt, &["push", "-q", "origin", "main"]);
    fs::write(w.wt.join("a.txt"), "a\n").unwrap();
    let card = w.taken(&sid(1), Some(&w.wt), "src/attr/");
    w.register_gone(NAME, &sid(1));

    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// AC-16 (REQ-20, REQ-21): a `core.fsmonitor` hook that does not exist makes git write two
/// `fatal:` lines on every read and exit 0 with the lists complete; the reads switch the monitor
/// off, so a clean worktree with such a configuration is reclaimed.
#[test]
fn a_missing_fsmonitor_hook_does_not_make_a_worktree_unreadable() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/monitor/");
    w.register_gone(NAME, &sid(1));
    git_in(
        &w.wt,
        &[
            "config",
            "core.fsmonitor",
            "/nonexistent/moai-test-fsmonitor-hook",
        ],
    );

    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// A worktree that ignores `scratch/` (committed and pushed), for the two ignored-file reads.
fn ignoring_scratch() -> World {
    let w = world();
    fs::write(w.wt.join(".gitignore"), "scratch/\n").unwrap();
    git_in(&w.wt, &["add", ".gitignore"]);
    git_in(&w.wt, &["commit", "-q", "-m", "ignore list"]);
    git_in(&w.wt, &["push", "-q", "origin", "main"]);
    w
}

/// AC-18 (REQ-9, REQ-24): an ignored folder git cannot open (mode 000) is seen by the
/// ignored-entry read alone: the plain status read does not look into ignored folders and stays
/// silent. The early reclaim refuses it as unreadable and carries git's line.
#[test]
fn an_unreadable_ignored_folder_is_not_a_clean_worktree() {
    use std::os::unix::fs::PermissionsExt;
    let w = ignoring_scratch();
    let card = w.taken(&sid(1), Some(&w.wt), "src/ignored-locked/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();

    let scratch = w.wt.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    fs::write(scratch.join("f"), "x\n").unwrap();
    fs::set_permissions(&scratch, fs::Permissions::from_mode(0o000)).unwrap();
    let out = w.reclaim(&sid(2), &card, "1");
    // Opened again before any assertion, so the temporary folder can always be removed.
    fs::set_permissions(&scratch, fs::Permissions::from_mode(0o755)).unwrap();
    let m = w.refused_and_unchanged(out, "could not read the ignored files", &before);
    assert!(m.contains("could not open directory"), "{m}");
}

/// AC-18 (REQ-24): the ignored-file list read (`ls-files --others --ignored`) is the second read
/// of an ignored folder entry; no real situation made it warn while the entry read stayed silent
/// (SPEC R-4), so a stand-in git (`MOAI_GIT_BIN`) writes a warning for that command alone. The
/// early reclaim refuses as unreadable, and not as a draft listed by a read that ignored it.
#[test]
fn a_warning_of_the_ignored_file_list_refuses() {
    use std::os::unix::fs::PermissionsExt;
    let w = ignoring_scratch();
    let card = w.taken(&sid(1), Some(&w.wt), "src/ignored-list/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();
    fs::create_dir_all(w.wt.join("scratch")).unwrap();
    fs::write(w.wt.join("scratch/f"), "x\n").unwrap();

    let real = std::env::split_paths(&w.path_env)
        .map(|d| d.join("git"))
        .find(|g| g.is_file())
        .expect("a git program");
    let stand_in = w.host.path().join("git-stand-in");
    fs::write(
        &stand_in,
        format!(
            "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = ls-files ]; then\n    \
             echo 'warning: stand-in git warns on the file list' >&2\n  fi\ndone\n\
             exec '{}' \"$@\"\n",
            real.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o755)).unwrap();

    let out = w.card_env(
        Some(&sid(2)),
        &[
            "reclaim",
            &card,
            "--generation",
            "1",
            "--by",
            "leader",
            "--reason",
            REASON,
        ],
        &[("MOAI_GIT_BIN", stand_in.to_str().unwrap())],
    );
    let m = w.refused_and_unchanged(out, "could not read the ignored files", &before);
    assert!(m.contains("stand-in git warns on the file list"), "{m}");
}

/// AC-5 (REQ-5, REQ-7): the event keeps its kind, carries the proof in its own field, and the
/// ledger tables and the schema version are what they were; an ordinary reclaim of an ended
/// lease carries no such field.
#[test]
fn event_names_the_proof() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/event/");
    w.register_gone(NAME, &sid(1));
    let schema = |w: &World| {
        (
            w.rows("SELECT type, name FROM sqlite_master ORDER BY 1, 2"),
            w.rows("PRAGMA user_version"),
        )
    };
    let before = schema(&w);
    result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(schema(&w), before, "the schema is untouched");

    let rows = w.rows("SELECT kind, payload FROM event WHERE kind LIKE '%reclaim%'");
    assert_eq!(rows.len(), 1, "one reclaim event: {rows:?}");
    assert_eq!(rows[0][0], json!("card.reclaim"));
    let payload: Value = serde_json::from_str(rows[0][1].as_str().unwrap()).unwrap();
    assert_eq!(payload["from_holder"], json!(sid(1)));
    assert!(
        payload["reason"]
            .as_str()
            .unwrap()
            .contains("early reclaim: launcher exited"),
        "{payload}"
    );
    assert_eq!(
        payload["early_proof"],
        json!({
            "liveness": "launcher-exited",
            "session_name": NAME,
            "live_file": true,
            "registry_lease_ended": true,
            "worktree": "clean",
            "processes_in_worktree": 0
        }),
        "{payload}"
    );

    // An ended lease needs no proof and the event has no such field.
    let other = w.taken(&sid(5), Some(&w.wt), "src/ended/");
    let mut l = ledger::open_write(w.home.path(), "demo").unwrap();
    l.with_write_tx(|tx, _| {
        tx.execute_batch(
            "UPDATE reservation SET lease_until = unixepoch() - 5 \
             WHERE status = 'held' AND holder = '00000005-0000-4000-8000-000000000005'",
        )?;
        Ok(())
    })
    .unwrap();
    drop(l);
    result(&w.reclaim(&sid(6), &other, "1"));
    let rows = w.rows(
        "SELECT payload FROM event WHERE kind = 'card.reclaim' ORDER BY event_id DESC LIMIT 1",
    );
    let payload: Value = serde_json::from_str(rows[0][0].as_str().unwrap()).unwrap();
    assert!(payload.get("early_proof").is_none(), "{payload}");
}

/// AC-7 (REQ-7): an early reclaim counts toward the limit of three, so a fourth is refused with
/// the limit, and the new lease is the four-hour default.
#[test]
fn early_reclaim_counts() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/limit/");
    for n in 1..=4u64 {
        w.register_gone(&format!("agent-{n}"), &sid(n));
    }
    for n in 1..=3u64 {
        let g = n.to_string();
        let got = result(&w.reclaim(&sid(n + 1), &card, &g));
        assert_eq!(got["reservation"]["generation"], json!(n + 1));
    }
    let lease = w.rows("SELECT lease_until - acquired_at FROM reservation WHERE generation = 4");
    assert_eq!(lease[0][0], json!(14_400), "the lease default is unchanged");
    let before = w.dump();
    let (kind, message) = refusal(&w.reclaim(&sid(5), &card, "4"));
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("reclaim limit"), "{message}");
    assert_eq!(w.dump(), before, "the fourth reclaim wrote something");
}

/// Its own live lease is no early reclaim: the holder is not "gone".
#[test]
fn own_live_lease_is_not_an_early_reclaim() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/own/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();
    w.refused_and_unchanged(w.reclaim(&sid(1), &card, "1"), "lease", &before);
}

/// AC-9 (REQ-11): a reason that fits alone but not with the proof is refused before any write;
/// one that fits exactly is taken.
#[test]
fn reason_too_long() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/long/");
    w.register_gone(NAME, &sid(1));
    let suffix =
        " [early reclaim: launcher exited (session agent-1); worktree clean; no process in it]";
    let room = 500 - suffix.chars().count();
    let before = w.dump();
    let too_long = "a".repeat(room + 1);
    let (kind, message) = refusal(&w.reclaim_with(&sid(2), &card, "1", &too_long));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("early-reclaim proof"), "{message}");
    assert_eq!(w.dump(), before, "a refusal wrote something");
    let fits = "a".repeat(room);
    let got = result(&w.reclaim_with(&sid(2), &card, "1", &fits));
    assert_eq!(got["reason"].as_str().unwrap().chars().count(), 500);
}

/// AC-6 (REQ-6): the ledger transaction of an early reclaim refuses a proof that was made for
/// another holder than the current one and writes nothing; with the right holder the live
/// lease is taken and the event keeps the proof.
#[test]
fn reclaim_early_holder_must_match() {
    use moai_cli::ledger::reservation::{self, EarlyProof, ReclaimError};
    let home = TempHome::new();
    ledger::register(home.path(), "demo").unwrap();
    let mut w = ledger::open_write(home.path(), "demo").unwrap();
    let card = w
        .with_write_tx(|tx, now| {
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                 VALUES ('card', 'ready', 'test', ?1, ?1)",
                rusqlite::params![now],
            )?;
            Ok(tx.last_insert_rowid())
        })
        .unwrap();
    reservation::reserve(
        &mut w,
        card,
        "holder-a",
        &["zone/".to_string()],
        3600,
        None,
        None,
    )
    .unwrap();
    let detail = json!({"liveness": "launcher-exited"});
    let count = |w: &mut ledger::WriteLedger| -> i64 {
        w.with_write_tx(|tx, _| Ok(tx.query_row("SELECT COUNT(*) FROM event", [], |r| r.get(0))?))
            .unwrap()
    };
    let events = count(&mut w);

    let wrong = EarlyProof {
        holder: "holder-b",
        detail: &detail,
    };
    let err = reservation::reclaim_early(&mut w, card, "heir", 1, "leader", "r", 3600, &wrong)
        .unwrap_err();
    assert!(matches!(err, ReclaimError::HolderChanged { .. }), "{err}");
    assert_eq!(err.code(), "holder_changed");
    assert_eq!(count(&mut w), events, "a refusal wrote an event");

    let right = EarlyProof {
        holder: "holder-a",
        detail: &detail,
    };
    let got =
        reservation::reclaim_early(&mut w, card, "heir", 1, "leader", "r", 3600, &right).unwrap();
    assert_eq!(got.reservation.generation, 2);
    assert_eq!(got.reservation.holder, "heir");
    assert_eq!(count(&mut w), events + 1);
    // Without a proof the live lease of the new holder is still refused.
    let plain = reservation::reclaim(&mut w, card, "other", 2, "leader", "r", 3600).unwrap_err();
    assert!(matches!(plain, ReclaimError::LeaseLive { .. }), "{plain}");
    assert_eq!(count(&mut w), events + 1, "a refusal wrote an event");
}

/// REQ-1 (audit of the early reclaim, B1): a session registered with `session-register` alone
/// has no `.live` file, and the lookup answers `launcher-exited` for it; that is no proof. A
/// session that is running, with a clean and pushed worktree, keeps its reservation. A `.live`
/// file nobody locks is still not enough while the registry lease runs; both together are the
/// dead state, and only that is reclaimed.
#[test]
fn a_session_without_a_launcher_record_is_not_gone() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/live/");
    let before = w.dump();

    // The probe of the audit: a running lease, no `.live` file, a clean pushed worktree.
    w.register(NAME, Some(&sid(1)));
    let bytes = w.registry_bytes();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "lease", &before);
    assert!(m.contains("no launcher lock file"), "{m}");
    assert_eq!(
        w.registry_bytes(),
        bytes,
        "the proof wrote into the registry"
    );

    // The lock file exists and nobody holds it, but the registry lease has not ended.
    fs::write(w.sessions_dir().join(format!("{NAME}.live")), b"").unwrap();
    let bytes = w.registry_bytes();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "lease", &before);
    assert!(m.contains("registry lease"), "{m}");
    assert!(m.contains("has not ended"), "{m}");
    assert_eq!(
        w.registry_bytes(),
        bytes,
        "the proof wrote into the registry"
    );

    // The lease ends too: the dead state, reclaimed.
    w.set_registry_lease(NAME, -1);
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// REQ-3 (audit of the early reclaim, N1): work the takeover gate leaves out keeps the live
/// lease refused: a stash entry of the worktree's branch and an ignored entry that is not on
/// the regenerable list. The regenerable ignored entries, a stash entry of another branch, an
/// unrelated local branch with unpushed commits that is checked out nowhere and another
/// worktree's own unpushed branch are no work (the reservation's own branch is the next test).
#[test]
fn work_the_takeover_gate_misses_keeps_the_early_reclaim_refused() {
    let w = world();
    fs::write(w.wt.join(".gitignore"), "scratch/\n.moai/logs/\ntarget/\n").unwrap();
    git_in(&w.wt, &["add", ".gitignore"]);
    git_in(&w.wt, &["commit", "-q", "-m", "ignore list"]);
    git_in(&w.wt, &["push", "-q", "origin", "main"]);
    let card = w.taken(&sid(1), Some(&w.wt), "src/work/");
    w.register_gone(NAME, &sid(1));
    let before = w.dump();

    // Regenerable ignored entries sit there the whole time and block nothing.
    for dir in ["target", ".moai/logs"] {
        fs::create_dir_all(w.wt.join(dir)).unwrap();
        fs::write(w.wt.join(dir).join("out.txt"), "x\n").unwrap();
    }

    // A stash entry of this worktree's branch.
    fs::write(w.wt.join("a.txt"), "draft\n").unwrap();
    git_in(&w.wt, &["stash", "push", "-q", "-m", "draft"]);
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "stash", &before);
    assert!(m.contains("branch main"), "{m}");
    git_in(&w.wt, &["stash", "drop", "-q"]);

    // An unrelated local branch with an unpushed commit, checked out nowhere: not this
    // reservation's work. A stash entry of that other branch is not either.
    git_in(&w.wt, &["checkout", "-q", "-b", "other"]);
    fs::write(w.wt.join("o.txt"), "o\n").unwrap();
    git_in(&w.wt, &["add", "o.txt"]);
    git_in(&w.wt, &["commit", "-q", "-m", "on other"]);
    fs::write(w.wt.join("o.txt"), "o draft\n").unwrap();
    git_in(&w.wt, &["stash", "push", "-q", "-m", "draft of other"]);
    git_in(&w.wt, &["checkout", "-q", "main"]);

    // An ignored file that is not on the regenerable list.
    fs::create_dir_all(w.wt.join("scratch")).unwrap();
    fs::write(w.wt.join("scratch/draft.md"), "x\n").unwrap();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "ignored entry", &before);
    assert!(m.contains("scratch/"), "{m}");
    fs::remove_file(w.wt.join("scratch/draft.md")).unwrap();
    fs::remove_dir(w.wt.join("scratch")).unwrap();

    // Another worktree's own branch with an unpushed commit is that worktree's work.
    let side = w.host.path().join("wt-side");
    git_in(
        &w.wt,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            side.to_str().unwrap(),
        ],
    );
    fs::write(side.join("s.txt"), "s\n").unwrap();
    git_in(&side, &["add", "s.txt"]);
    git_in(&side, &["commit", "-q", "-m", "on side"]);

    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// N4 of the audit: the proof's own worktree check is what refuses a dirty worktree, not the
/// takeover gate that runs before it. Asked directly, without that gate, a clean worktree is
/// proven and the same worktree with an untracked file is not.
#[test]
fn the_early_proof_checks_the_worktree_by_itself() {
    use moai_cli::card::early_reclaim::{assess, Early};
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/own/");
    w.register_gone(NAME, &sid(1));
    let id: i64 = card.trim_start_matches("C-").parse().unwrap();

    match assess(&w.project, w.home.path(), id, &sid(2)) {
        Early::Proven(proof) => assert_eq!(proof.detail["worktree"], json!("clean")),
        other => panic!("a clean worktree is proven: {other:?}"),
    }
    fs::write(w.wt.join("draft.txt"), "x\n").unwrap();
    match assess(&w.project, w.home.path(), id, &sid(2)) {
        Early::Unproven(why) => assert!(why.contains("worktree dirty"), "{why}"),
        other => panic!("a dirty worktree is not proven: {other:?}"),
    }
}

// ---- the local integration branch (REQ-13) ----

/// A project profile with the given work flow and, when named, its integration branch.
fn flow_profile(flow: &str, integration: Option<&str>) -> String {
    let branch = integration.map_or(String::new(), |b| {
        format!(", \"integration_branch\": \"{b}\"")
    });
    format!(
        "{{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
         \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \
         \"work_flow\": {{\"flow\": \"{flow}\"{branch}}}}}"
    )
}

/// One new commit in `dir` that adds the file `name`.
fn commit_file(dir: &Path, name: &str) {
    fs::write(dir.join(name), format!("{name}\n")).unwrap();
    git_in(dir, &["add", name]);
    git_in(dir, &["commit", "-q", "-m", name]);
}

impl World {
    /// Writes `profile` as the project profile of the worktree and commits and pushes it, so
    /// the worktree stays clean and nothing is ahead of the remote.
    fn commit_profile(&self, profile: &str) {
        let dir = self.wt.join(".moai-cli");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("project.yaml"), profile).unwrap();
        git_in(&self.wt, &["add", ".moai-cli/project.yaml"]);
        git_in(&self.wt, &["commit", "-q", "-m", "profile"]);
        git_in(&self.wt, &["push", "-q", "origin", "main"]);
    }

    /// `n` commits on a new branch `lane`, which the worktree has checked out afterwards.
    fn lane_commits(&self, n: u32) {
        git_in(&self.wt, &["checkout", "-q", "-b", "lane"]);
        for i in 1..=n {
            commit_file(&self.wt, &format!("lane-{i}.txt"));
        }
    }

    /// How many commits of HEAD are on no remote-tracking ref.
    fn ahead_of_remotes(&self) -> String {
        common::git::git(
            &self.wt,
            &["rev-list", "--count", "HEAD", "--not", "--remotes"],
        )
    }
}

/// AC-13 (REQ-13): the field case. A clean worktree with four commits ahead of the remote, all
/// four already in the local integration branch the m-flow profile names, has no work left:
/// the takeover gate and the early proof both let the live lease be reclaimed.
#[test]
fn commits_inside_the_integration_branch_do_not_stop_an_early_reclaim() {
    use moai_cli::card::early_reclaim::{assess, Early};
    let w = world();
    w.commit_profile(&flow_profile("m-flow", Some("integ")));
    let card = w.taken(&sid(1), Some(&w.wt), "src/landed/");
    w.register_gone(NAME, &sid(1));
    w.lane_commits(4);
    git_in(&w.wt, &["branch", "integ", "HEAD"]);
    assert_eq!(
        w.ahead_of_remotes(),
        "4",
        "four commits ahead of the remote"
    );
    let id: i64 = card.trim_start_matches("C-").parse().unwrap();

    match assess(&w.project, w.home.path(), id, &sid(2)) {
        Early::Proven(proof) => assert_eq!(proof.detail["worktree"], json!("clean")),
        other => panic!("commits inside the integration branch are no work: {other:?}"),
    }
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// AC-13 (REQ-13), N and N+1, SPEC-20261209-card-rescue-wip AC-6 (REQ-11): four contained
/// commits are no work, a fifth that is not in the integration branch is handed over with the
/// launcher proof and `kept_commits` counts exactly that one.
#[test]
fn one_commit_outside_the_integration_branch_is_kept_by_an_early_reclaim() {
    let w = world();
    w.commit_profile(&flow_profile("m-flow", Some("integ")));
    let card = w.taken_on(&sid(1), Some(&w.wt), "src/outside/", "lane");
    w.register_gone(NAME, &sid(1));
    w.lane_commits(4);
    git_in(&w.wt, &["branch", "integ", "HEAD"]);
    commit_file(&w.wt, "lane-5.txt");
    assert_eq!(w.ahead_of_remotes(), "5");
    let head = common::git::git(&w.wt, &["rev-parse", "HEAD"]);

    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");
    assert_eq!(got["kept_commits"]["count"], json!(1), "{got}");
    assert_eq!(got["kept_commits"]["ids"], json!([head.trim()]), "{got}");
}

/// SPEC-20261209-card-rescue-wip AC-7 (REQ-13): with the proof missing (the launcher of the
/// holder still runs) a live lease keeps refusing unpushed commits, with the text it always had
/// and no word about `card rescue`: nothing is uncommitted.
#[test]
fn a_missing_proof_keeps_the_refusal_over_unpushed_commits() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/alive/");
    // A registry entry with no launcher record is never proven gone.
    w.register(NAME, Some(&sid(1)));
    commit_file(&w.wt, "second.txt");
    let before = w.dump();

    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "1 unpushed", &before);
    assert!(
        m.contains("holds 0 uncommitted change(s) and 1 unpushed commit(s)"),
        "{m}"
    );
    assert!(!m.contains("card rescue"), "{m}");
}

/// AC-13 (REQ-13): without a usable integration branch every commit that is on no
/// remote-tracking ref stays unpushed work: no profile, another work flow, m-flow without a
/// branch, a branch the clone does not have and a profile that cannot be read.
#[test]
fn without_a_usable_integration_branch_an_early_reclaim_counts_every_unpushed_commit() {
    let cases: [(&str, Option<String>); 6] = [
        ("no profile", None),
        ("another work flow", Some(flow_profile("github-flow", None))),
        // The branch is named and exists locally, but the flow is not m-flow: only the flow
        // check keeps this branch out of the count.
        (
            "another work flow that names an integration branch",
            Some(flow_profile("github-flow", Some("integ"))),
        ),
        (
            "m-flow without a branch",
            Some(flow_profile("m-flow", None)),
        ),
        (
            "m-flow with a branch that is not local",
            Some(flow_profile("m-flow", Some("absent"))),
        ),
        ("an unreadable profile", Some("{not json".to_string())),
    ];
    for (label, profile) in cases {
        eprintln!("case: {label}");
        let w = world();
        if let Some(p) = &profile {
            w.commit_profile(p);
        }
        let card = w.taken_on(&sid(1), Some(&w.wt), "src/unusable/", "lane");
        w.register_gone(NAME, &sid(1));
        w.lane_commits(4);
        // A local branch with those commits exists, but the profile does not name it.
        git_in(&w.wt, &["branch", "integ", "HEAD"]);
        let got = result(&w.reclaim(&sid(2), &card, "1"));
        assert_eq!(got["kept_commits"]["count"], json!(4), "{label}: {got}");
    }
}

/// AC-12, AC-13 (REQ-3, REQ-13): the branch the reservation names, which the worktree does not
/// have checked out, is checked with the same rule as HEAD: unpushed commits on it that are not
/// in the integration branch keep the lease refused and the refusal names the branch; once they
/// are inside the integration branch the reclaim goes through.
#[test]
fn the_reserved_branch_ahead_only_inside_the_integration_branch_is_not_work() {
    let w = world();
    w.commit_profile(&flow_profile("m-flow", Some("integ")));
    let card = w.taken_on(&sid(1), Some(&w.wt), "src/branches/", "side");
    w.register_gone(NAME, &sid(1));
    // `integ` holds two commits that no remote has; `side` is `integ` plus one more commit.
    git_in(&w.wt, &["checkout", "-q", "-b", "integ"]);
    commit_file(&w.wt, "integ-1.txt");
    commit_file(&w.wt, "integ-2.txt");
    git_in(&w.wt, &["branch", "side", "integ"]);
    git_in(&w.wt, &["checkout", "-q", "side"]);
    commit_file(&w.wt, "side-1.txt");
    git_in(&w.wt, &["checkout", "-q", "main"]);
    assert_eq!(w.ahead_of_remotes(), "0", "the worktree itself is pushed");
    let before = w.dump();

    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "branch side", &before);
    assert!(m.contains("1 unpushed commit(s)"), "{m}");

    // The commit lands in the integration branch: the reserved branch is contained in it.
    git_in(&w.wt, &["branch", "-f", "integ", "side"]);
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// AC-12 (REQ-3): a clone has many local branches that belong to nobody here (backups, old
/// work). None of them is this reservation's work, so they never block an early reclaim of a
/// clean, dead-holder worktree, with an m-flow profile or without one.
#[test]
fn an_unrelated_local_branch_with_unpushed_commits_does_not_stop_an_early_reclaim() {
    let w = world();
    let card = w.taken(&sid(1), Some(&w.wt), "src/unrelated/");
    w.register_gone(NAME, &sid(1));
    for name in ["backup-1", "old-2", "wip-3"] {
        git_in(&w.wt, &["checkout", "-q", "-b", name]);
        commit_file(&w.wt, &format!("{name}.txt"));
        git_in(&w.wt, &["checkout", "-q", "main"]);
    }
    assert_eq!(w.ahead_of_remotes(), "0", "the worktree itself is pushed");
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

// A lane worktree has no state-root marker (the marker is ignored by git), so its own profile
// is the earlier `.moai-cli/project.yaml`, which has no work flow; the m-flow profile with the
// integration branch is the project folder's. REQ-13 reads the project folder first.

impl World {
    /// Gives the project folder (not the worktree) the m-flow profile with `integration` as its
    /// integration branch, at the state root a marked project reads: the marker file and
    /// `.moai/project.yaml`. Written last, after the card commands that may rewrite a profile.
    fn mflow_project(&self, integration: &str) {
        let moai = self.project.join(".moai");
        fs::create_dir_all(&moai).unwrap();
        fs::write(
            moai.join("moai.json"),
            moai_cli::state_root::marker_bytes("test", &[]),
        )
        .unwrap();
        fs::write(
            moai.join("project.yaml"),
            flow_profile("m-flow", Some(integration)),
        )
        .unwrap();
    }
}

/// The worktree's own profile: valid, and without a work flow.
fn plain_profile() -> String {
    "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
     \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"]}"
        .to_string()
}

/// AC-13 (REQ-13): the shape of a real lane. The m-flow profile with the integration branch is
/// the project folder's, the lane worktree's own profile has no work flow, and four commits
/// ahead of the remote are all inside the local integration branch: the takeover gate and the
/// early proof both let the live lease be reclaimed.
#[test]
fn the_project_folders_integration_branch_counts_when_the_worktree_profile_has_no_work_flow() {
    use moai_cli::card::early_reclaim::{assess, Early};
    let w = world();
    w.commit_profile(&plain_profile());
    let card = w.taken(&sid(1), Some(&w.wt), "src/projectflow/");
    w.register_gone(NAME, &sid(1));
    w.mflow_project("integ");
    w.lane_commits(4);
    git_in(&w.wt, &["branch", "integ", "HEAD"]);
    assert_eq!(
        w.ahead_of_remotes(),
        "4",
        "four commits ahead of the remote"
    );
    let id: i64 = card.trim_start_matches("C-").parse().unwrap();

    match assess(&w.project, w.home.path(), id, &sid(2)) {
        Early::Proven(proof) => assert_eq!(proof.detail["worktree"], json!("clean")),
        other => panic!("commits inside the project's integration branch are no work: {other:?}"),
    }
    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// AC-13 (REQ-13), N and N+1 for the same shape: four contained commits are no work, one more
/// that is outside the integration branch is kept and `kept_commits` counts exactly that one.
#[test]
fn one_commit_outside_the_project_folders_integration_branch_is_kept_by_an_early_reclaim() {
    let w = world();
    w.commit_profile(&plain_profile());
    let card = w.taken_on(&sid(1), Some(&w.wt), "src/projectoutside/", "lane");
    w.register_gone(NAME, &sid(1));
    w.mflow_project("integ");
    w.lane_commits(4);
    git_in(&w.wt, &["branch", "integ", "HEAD"]);
    commit_file(&w.wt, "lane-5.txt");

    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");
    assert_eq!(got["kept_commits"]["count"], json!(1), "{got}");
}

// ---- the repair lane takes over a review card after a FAIL verdict (C-900) ----

/// The setup the three tests below share: the holder has taken the card in `w.wt` on the branch
/// `lane`, one local commit sits on that branch, the holder sent the card to `review`, the ledger
/// lease was ended by hand (the SQL helper is the only way a test ends a lease), and an auditor
/// session that never held the card recorded a `fail` verdict — which holds the lease again. The
/// verdict's `--head` and `--base` are two commits of the project repository, the repository the
/// verdict reads them from. Returns the card name and the local commit id.
fn reviewed_after_a_fail_verdict(w: &World, holder: &str) -> (String, String) {
    fs::write(w.project.join("a.md"), "a\n").unwrap();
    git_in(&w.project, &["add", "a.md"]);
    git_in(&w.project, &["commit", "-q", "-m", "verdict base"]);
    let base = common::git::git(&w.project, &["rev-parse", "HEAD"]);
    fs::write(w.project.join("b.md"), "b\n").unwrap();
    git_in(&w.project, &["add", "b.md"]);
    git_in(&w.project, &["commit", "-q", "-m", "verdict head"]);
    let head = common::git::git(&w.project, &["rev-parse", "HEAD"]);

    let card = w.taken_on(holder, Some(&w.wt), "src/repair/", "lane");
    w.lane_commits(1);
    let commit = common::git::git(&w.wt, &["rev-parse", "HEAD"]);
    let review = result(&w.card(Some(holder), &["review", &card, "--generation", "1"]));
    assert_eq!(review["state"], json!("review"), "{review}");
    w.sql("UPDATE reservation SET lease_until = unixepoch() - 5 WHERE status = 'held'");
    let verdict = result(&w.card(
        Some(&sid(3)),
        &[
            "verdict",
            &card,
            "--head",
            &head,
            "--base",
            &base,
            "--verdict",
            "fail",
            "--tier",
            "1",
            "--evidence",
            "read the diff and the receipt",
        ],
    ));
    assert_eq!(verdict["written"], json!(true), "{verdict}");
    (card, commit)
}

/// C-900 T1: a `fail` verdict revives the lease the ledger had ended — one `renew` event with the
/// reason `verdict`, `was_ended` true, and the lease end four hours after the verdict — and a
/// reclaim with no proof that the holder is gone says so: over the local commit the strict
/// takeover gate refuses the unpushed commit first, and once nothing is unpushed the refusal is
/// the lease held for the audit, with the early-proof hint naming what is missing. Neither
/// refusal writes anything.
#[test]
fn a_fail_verdict_revives_an_ended_lease_and_a_proofless_reclaim_says_so() {
    let w = world();
    let (card, _commit) = reviewed_after_a_fail_verdict(&w, &sid(1));

    // The verdict revived the lease.
    let revived = w.rows(
        "SELECT payload, json_extract(payload, '$.lease_until') - at FROM event \
         WHERE kind = 'renew' AND json_extract(payload, '$.reason') = 'verdict'",
    );
    assert_eq!(revived.len(), 1, "one verdict renewal: {revived:?}");
    let payload: Value = serde_json::from_str(revived[0][0].as_str().unwrap()).unwrap();
    assert_eq!(payload["reason"], json!("verdict"), "{payload}");
    assert_eq!(payload["was_ended"], json!(true), "{payload}");
    assert_eq!(payload["holder"], json!(sid(1)), "{payload}");
    assert_eq!(payload["generation"], json!(1), "{payload}");
    assert_eq!(revived[0][1], json!(14_400), "the renewal holds four hours");
    let lease = w.rows("SELECT lease_until FROM reservation WHERE generation = 1");
    assert_eq!(
        lease[0][0].as_i64().unwrap(),
        payload["lease_until"].as_i64().unwrap(),
        "the reservation carries the renewed lease end: {lease:?} {payload}"
    );

    // Without the proof, the local commit is what answers first: the takeover of a live lease is
    // judged by the strict gate.
    let before = w.dump();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "1 unpushed", &before);
    assert!(
        m.contains("holds 0 uncommitted change(s) and 1 unpushed commit(s)"),
        "{m}"
    );

    // Pushed, the worktree is clean and the ledger's own refusal speaks: the lease is held for
    // the audit, and the hint names the proof that is missing.
    git_in(&w.wt, &["push", "-q", "origin", "lane"]);
    let before = w.dump();
    let m = w.refused_and_unchanged(
        w.reclaim(&sid(2), &card, "1"),
        "held for the audit",
        &before,
    );
    assert!(
        m.contains("an early reclaim needs proof that the holder is gone"),
        "{m}"
    );
    assert!(m.contains("which a recorded verdict pushes back"), "{m}");
}

/// C-900 T2: with the holder proven gone, the repair session takes the review card over on the
/// same branch in the same worktree at generation 2; the FAIL verdict frees the takeover from the
/// lifetime allowance (`counted: false`, no counted reclaim before it), the answer names the
/// local commit as kept, the lane reopens the card to `active`, and the worktree's head is still
/// the local commit: nothing was lost.
#[test]
fn the_repair_lane_takes_over_the_review_card_on_the_same_branch() {
    let w = world();
    let (card, commit) = reviewed_after_a_fail_verdict(&w, &sid(1));
    w.register_gone(NAME, &sid(1));

    let got = result(&w.reclaim(&sid(2), &card, "1"));
    assert_eq!(got["counted"], json!(false), "{got}");
    assert_eq!(got["reclaims_counted"], json!(0), "{got}");
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");
    assert_eq!(got["reservation"]["holder"], json!(sid(2)), "{got}");
    assert_eq!(got["reservation"]["branch"], json!("lane"), "{got}");
    assert_eq!(
        got["reservation"]["worktree"],
        json!(w.wt.to_str().unwrap()),
        "{got}"
    );
    assert_eq!(got["kept_commits"]["count"], json!(1), "{got}");
    assert_eq!(
        got["kept_commits"]["ids"],
        json!([commit.as_str()]),
        "{got}"
    );

    let reopened = result(&w.card(Some(&sid(2)), &["reopen", &card, "--generation", "2"]));
    assert_eq!(reopened["state"], json!("active"), "{reopened}");
    assert_eq!(
        common::git::git(&w.wt, &["log", "--format=%H", "-n", "1"]),
        commit,
        "the local commit is still the worktree's head"
    );
}

/// C-900 T3: the other doors stay locked until the takeover. `card adopt` refuses a session the
/// registry has no entry for (`not_same_lane`), and `card take` is refused behind the live
/// reservation: on the reviewed card the reservation answers first (`already held by`); with the
/// reservation left in a status no command leaves it in, the state door says what the take always
/// says for a card that is not `ready`. Neither refusal writes anything.
#[test]
fn the_other_doors_stay_locked_until_the_takeover() {
    let w = world();
    let (card, _commit) = reviewed_after_a_fail_verdict(&w, &sid(1));

    let before = w.dump();
    let out = w.card(Some(&sid(2)), &["adopt", &card, "--generation", "1"]);
    let m = w.refused_and_unchanged(out, "not_same_lane", &before);
    assert!(m.contains("no entry in the session registry"), "{m}");

    let before = w.dump();
    let out = w.card(
        Some(&sid(2)),
        &[
            "take",
            &card,
            "--worktree",
            w.wt.to_str().unwrap(),
            "--branch",
            "lane",
        ],
    );
    let m = w.refused_and_unchanged(out, "already held by", &before);
    assert!(m.contains(&sid(1)), "{m}");
    assert!(m.contains("at generation 1"), "{m}");

    // Behind the reservation door stands the state door.
    w.sql("UPDATE reservation SET status = 'released' WHERE status = 'held'");
    let before = w.dump();
    let out = w.card(
        Some(&sid(2)),
        &[
            "take",
            &card,
            "--worktree",
            w.wt.to_str().unwrap(),
            "--branch",
            "lane",
        ],
    );
    let m = w.refused_and_unchanged(out, "only a `ready` card can be reserved", &before);
    assert!(m.contains("the card is `review`"), "{m}");
}
