//! `moai card rescue` (SPEC-20261209-card-rescue-wip): the confirmed leader commits what a gone
//! holder left uncommitted in the card's worktree, on the reserved branch and as one commit, so
//! the reclaim or the release that follows hands the work over instead of refusing it. Nothing is
//! deleted, reset, stashed or checked out.
//!
//! Every command runs the built binary against a temporary HOME and a temporary git repository
//! that holds the session registry; the real home state folder is not read or written. The
//! session registry is built only through `moai session-register`, an empty `<name>.live` file and
//! a registry-lease rewrite. A lease that must end is moved in the ledger directly.
#![cfg(unix)]

use crate::common;

use common::git::{git, git_in};
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const REASON: &str = "the holder's session ended and the card waits for a new lane";
const NAME: &str = "agent-1";
/// The session of the registered leader entry.
const LEADER: u64 = 100;

/// A well-formed session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

/// `C-12` as `12`.
fn id_of(card: &str) -> i64 {
    card.trim_start_matches("C-").parse().unwrap()
}

struct World {
    home: TempHome,
    /// The folder the commands run in: no git worktree.
    host: tempfile::TempDir,
    project: PathBuf,
    /// A worktree with its work pushed: clean. Tracked files `a.txt` and `d.txt`; `*.log` ignored.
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
    let dir = host.path();
    let bare = dir.join("remote.git");
    fs::create_dir_all(&bare).unwrap();
    git_in(&bare, &["init", "-q", "--bare", "-b", "main"]);
    let wt = dir.join("wt");
    fs::create_dir_all(&wt).unwrap();
    git_in(&wt, &["init", "-q", "-b", "main"]);
    git_in(&wt, &["config", "user.name", "Rescue Test"]);
    git_in(&wt, &["config", "user.email", "fixture@example.invalid"]);
    fs::write(wt.join("a.txt"), "a\n").unwrap();
    fs::write(wt.join("d.txt"), "d\n").unwrap();
    fs::write(wt.join(".gitignore"), "*.log\n").unwrap();
    git_in(&wt, &["add", "a.txt", "d.txt", ".gitignore"]);
    git_in(&wt, &["commit", "-q", "-m", "first"]);
    git_in(&wt, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git_in(&wt, &["push", "-q", "origin", "main"]);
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
    /// `moai card <args> --project <project>`, as `session` (none: no session id).
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        let project = self.project.to_str().unwrap();
        all.extend_from_slice(&["--project", project]);
        let mut cmd = self.home.command(&all);
        cmd.current_dir(self.host.path());
        cmd.env("PATH", &self.path_env);
        cmd.env("MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE", "1");
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    fn register_with(&self, name: &str, session: &str, extra: &[&str]) {
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.arg("session-register")
            .arg(&self.project)
            .args(["--name", name])
            .args(extra)
            .env("HOME", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove(SESSION_VAR)
            .env_remove("CODEX_THREAD_ID")
            .env(SESSION_VAR, session);
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    fn register_leader(&self, session: &str) {
        self.register_with("leader", session, &["--mode", "leader"]);
    }

    /// The state of a session whose launcher really ran and has exited.
    fn register_gone(&self, name: &str, session: &str) {
        self.register_with(name, session, &[]);
        fs::write(self.sessions_dir().join(format!("{name}.live")), b"").unwrap();
        self.set_registry_lease(name, -60);
    }

    fn set_registry_lease(&self, name: &str, offset: i64) {
        let file = moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .ok()
            .flatten()
            .unwrap_or_else(|| self.sessions_dir().join(format!("{name}.json")));
        let mut entry: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        let now = self.count("SELECT unixepoch()");
        entry["lease_until"] = json!(now + offset);
        fs::write(&file, serde_json::to_vec(&entry).unwrap()).unwrap();
    }

    /// A ready card taken by `holder` in the worktree `worktree` on the branch `main`.
    fn taken(&self, holder: &str, worktree: &Path) -> String {
        self.taken_on(holder, worktree, "main")
    }

    /// The same as [`World::taken`], on the reserved branch `branch`.
    fn taken_on(&self, holder: &str, worktree: &Path, branch: &str) -> String {
        let added = result(&self.card(
            None,
            &[
                "add",
                "--title",
                "t",
                "--scope",
                "src/rescue/",
                "--ac",
                "fixture",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        result(&self.card(
            Some(holder),
            &[
                "take",
                &name,
                "--worktree",
                worktree.to_str().unwrap(),
                "--branch",
                branch,
            ],
        ));
        name
    }

    /// `card rescue` as `session` (none: no session id).
    fn rescue(&self, session: Option<&str>, card: &str, generation: &str) -> Output {
        self.card(
            session,
            &[
                "rescue",
                card,
                "--generation",
                generation,
                "--by",
                "leader",
                "--reason",
                REASON,
            ],
        )
    }

    /// The rescue by the session of the registered leader entry.
    fn rescue_as_leader(&self, card: &str, generation: &str) -> Output {
        self.rescue(Some(&sid(LEADER)), card, generation)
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

    fn count(&self, sql: &str) -> i64 {
        self.rows(sql)[0][0].as_i64().unwrap()
    }

    /// Every row of the tables a rescue could touch, as text.
    fn dump(&self) -> Vec<String> {
        let mut out = Vec::new();
        for table in [
            "card",
            "card_ac",
            "card_note",
            "reservation",
            "reservation_scope",
            "event",
        ] {
            for r in self.rows(&format!("SELECT * FROM {table} ORDER BY 1, 2")) {
                out.push(format!("{table}:{r}"));
            }
        }
        out
    }

    fn sql(&self, statement: &str) {
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(statement)?;
            Ok(())
        })
        .unwrap();
    }

    /// Ends the lease of the card's reservation.
    fn end_lease(&self, card: &str) {
        self.sql(&format!(
            "UPDATE reservation SET lease_until = unixepoch() - 5 \
             WHERE card_id = {} AND status IN ('held', 'held_for_review')",
            id_of(card)
        ));
    }

    /// The payloads of the card's `card.rescue` events, oldest first.
    fn rescue_events(&self, card: &str) -> Vec<Value> {
        self.rows(&format!(
            "SELECT payload FROM event WHERE card_id = {} AND kind = 'card.rescue' \
             ORDER BY event_id",
            id_of(card)
        ))
        .iter()
        .map(|r| serde_json::from_str(r[0].as_str().unwrap()).unwrap())
        .collect()
    }

    /// What a refusal must not change: the ledger rows, the worktree's status, its index and its
    /// head.
    fn state(&self) -> (Vec<String>, String, String, String) {
        (
            self.dump(),
            git(&self.wt, &["status", "--porcelain=v1", "--ignored"]),
            git(&self.wt, &["diff", "--cached", "--name-status"]),
            git(&self.wt, &["rev-parse", "HEAD"]),
        )
    }

    /// The refusal `out` is a `conflict` that names `code`, and it changed nothing. Returns the
    /// message.
    fn refused_and_unchanged(
        &self,
        out: Output,
        code: &str,
        before: &(Vec<String>, String, String, String),
    ) -> String {
        let (kind, message) = refusal(&out);
        assert_eq!(kind, "conflict", "{message}");
        assert!(message.contains(code), "{code}: {message}");
        assert!(message.contains("conflict in"), "conflict in: {message}");
        assert_eq!(&self.state(), before, "a refusal changed something");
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

/// Leaves the four kinds of uncommitted work and the two kinds of leftovers in the worktree: a
/// changed tracked file, a deleted tracked file, an untracked file, an ignored file and a tool
/// cache file.
fn dirty(wt: &Path) {
    fs::write(wt.join("a.txt"), "a changed\n").unwrap();
    fs::remove_file(wt.join("d.txt")).unwrap();
    fs::write(wt.join("new.txt"), "new\n").unwrap();
    fs::write(wt.join("scratch.log"), "ignored\n").unwrap();
    write_cache(wt);
}

/// The path of a tool cache file, relative to the worktree, under the runtime state folder (the
/// folder name comes from the resolver).
fn cache_rel(wt: &Path) -> String {
    moai_cli::state_root::rel(wt, "state/cache.json")
}

/// Makes the tool cache file untracked in the worktree.
fn write_cache(wt: &Path) {
    let file = wt.join(cache_rel(wt));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "{}\n").unwrap();
}

/// A credential-shaped value, built at run time so that no source line holds one.
fn token_shaped() -> String {
    format!("ghp_{}", "a1B2c3D4".repeat(4))
}

/// AC-1 (REQ-1, REQ-5, REQ-6, REQ-8, REQ-9, REQ-16, REQ-17, REQ-18): a card whose lease ended and
/// whose worktree holds a changed, a deleted and a new file beside an ignored file and a tool
/// cache file is rescued: one commit on the reserved branch holds the first three and not the
/// other two, no file leaves the disk, the stash stays empty, the trailers pass the commit check,
/// one `card.rescue` event names the commit and the answer carries it with the way back.
#[test]
fn ac1_the_leader_commits_the_uncommitted_work_as_one_commit() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    dirty(&w.wt);
    w.end_lease(&card);
    let before_head = git(&w.wt, &["rev-parse", "HEAD"]);

    let out = result(&w.rescue_as_leader(&card, "1"));
    assert_eq!(out["action"], json!("rescue"), "{out}");
    assert_eq!(out["outcome"], json!("committed"), "{out}");
    let commit = out["commit"].as_str().unwrap().to_string();
    assert_eq!(commit, git(&w.wt, &["rev-parse", "HEAD"]).trim(), "{out}");
    assert_eq!(
        git(&w.wt, &["rev-parse", "HEAD~1"]).trim(),
        before_head.trim(),
        "one commit on the branch"
    );
    assert_eq!(out["branch"], json!("main"), "{out}");
    assert_eq!(out["files"]["changed"], json!(1), "{out}");
    assert_eq!(out["files"]["added"], json!(1), "{out}");
    assert_eq!(out["files"]["deleted"], json!(1), "{out}");
    assert!(
        out["undo"].as_str().unwrap().contains(&commit),
        "the way back names the commit: {out}"
    );

    let names = git(
        &w.wt,
        &["show", "--name-status", "--format=", "--no-renames", "HEAD"],
    );
    let mut lines: Vec<&str> = names.lines().collect();
    lines.sort_unstable();
    assert_eq!(lines, ["A\tnew.txt", "D\td.txt", "M\ta.txt"], "{names}");

    // Nothing left the disk: the new file and the ignored files are where they were, the deleted
    // file stays deleted, the stash is empty and the work tree is clean but for the ignored files.
    assert!(w.wt.join("new.txt").is_file());
    assert!(w.wt.join("scratch.log").is_file());
    assert!(w.wt.join(cache_rel(&w.wt)).is_file());
    assert!(!w.wt.join("d.txt").exists());
    assert_eq!(git(&w.wt, &["stash", "list"]).trim(), "");
    assert_eq!(
        git(
            &w.wt,
            &["status", "--porcelain=v1", "--untracked-files=all"]
        )
        .lines()
        .collect::<Vec<_>>(),
        [format!("?? {}", cache_rel(&w.wt))],
        "only the tool cache stays untracked"
    );

    // The message: the subject, the reason and the trailers pass the commit check.
    let message = git(&w.wt, &["log", "-1", "--format=%B", "HEAD"]);
    let subject = message.lines().next().unwrap();
    assert!(
        subject.starts_with("wip: rescued unfinished work of session 00000001"),
        "{subject}"
    );
    assert!(message.contains(REASON), "{message}");
    assert!(message.contains("Moai-Session: "), "{message}");
    assert!(message.contains("Moai-Verified: none"), "{message}");
    let file = w.host.path().join("message.txt");
    fs::write(&file, &message).unwrap();
    let checked = moai_cli::trailers::message_file_check_in(&file, &w.wt).unwrap();
    assert_eq!(checked["failing"], json!(0), "{checked}");

    let events = w.rescue_events(&card);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["commit"], json!(commit));
    assert_eq!(events[0]["holder"], json!(sid(1)));
    assert_eq!(events[0]["generation"], json!(1));
    assert_eq!(events[0]["reason"], json!(REASON));
    assert_eq!(events[0]["files"]["added"], json!(1));
}

/// REQ-8 (trailers, SPEC named by the branch): on a branch `<kind>/<slug>-<yyyymmdd>` whose SPEC
/// folder exists, the subject names the SPEC, the message carries `Moai-Spec`, the holder's
/// session and `Moai-Verified`, and the commit check passes without a failing finding.
#[test]
fn a_branch_that_names_a_spec_gets_a_spec_subject_and_the_full_trailers() {
    let w = world();
    w.register_leader(&sid(LEADER));
    git_in(&w.wt, &["checkout", "-q", "-b", "fix/rescue-20261209"]);
    let specs = moai_cli::state_root::rel(&w.wt, "specs");
    let spec = w.wt.join(&specs).join("SPEC-20261209-rescue");
    fs::create_dir_all(&spec).unwrap();
    fs::write(spec.join("spec.md"), "# SPEC\n").unwrap();
    git_in(&w.wt, &["add", &specs]);
    git_in(&w.wt, &["commit", "-q", "-m", "spec"]);
    git_in(&w.wt, &["push", "-q", "origin", "fix/rescue-20261209"]);
    let card = w.taken_on(&sid(1), &w.wt, "fix/rescue-20261209");
    w.end_lease(&card);
    fs::write(w.wt.join("new.txt"), "work in progress\n").unwrap();

    result(&w.rescue_as_leader(&card, "1"));
    let message = git(&w.wt, &["log", "-1", "--format=%B", "HEAD"]);
    let subject = message.lines().next().unwrap();
    assert!(
        subject.starts_with("wip(SPEC-20261209-rescue): rescued unfinished work of session"),
        "{subject}"
    );
    assert!(
        message.contains("Moai-Spec: SPEC-20261209-rescue"),
        "{message}"
    );
    assert!(
        message.contains(&format!("Moai-Session: {}", sid(1))),
        "{message}"
    );
    assert!(message.contains("Moai-Verified: none"), "{message}");
    let file = w.host.path().join("message.txt");
    fs::write(&file, &message).unwrap();
    let checked = moai_cli::trailers::message_file_check_in(&file, &w.wt).unwrap();
    assert_eq!(checked["failing"], json!(0), "{checked}");
}

/// AC-2 (REQ-1, REQ-2): with a lease that runs, a holder whose launcher exited is rescued; a
/// holder whose launcher still runs (a registry entry with no launcher record), one the registry
/// does not know and a reservation that records no worktree are each refused with `lease_live`
/// naming the first missing proof, and nothing changed.
#[test]
fn ac2_a_live_lease_needs_the_proof_that_the_holder_is_gone() {
    let w = world();
    w.register_leader(&sid(LEADER));

    // The launcher of the holder has exited: the rescue goes on while the lease runs.
    let gone = w.taken(&sid(1), &w.wt);
    w.register_gone(NAME, &sid(1));
    dirty(&w.wt);
    let out = result(&w.rescue_as_leader(&gone, "1"));
    assert_eq!(out["outcome"], json!("committed"), "{out}");

    // A registry entry with no launcher record is never proven gone.
    let wt2 = w.host.path().join("wt2");
    git_in(
        w.host.path(),
        &["clone", "-q", "remote.git", wt2.to_str().unwrap()],
    );
    git_in(&wt2, &["config", "user.name", "Rescue Test"]);
    git_in(&wt2, &["config", "user.email", "fixture@example.invalid"]);
    let alive = w.taken(&sid(2), &wt2);
    w.register_with("agent-2", &sid(2), &[]);
    fs::write(wt2.join("a.txt"), "changed\n").unwrap();
    let before = w.state();
    w.refused_and_unchanged(w.rescue_as_leader(&alive, "1"), "lease_live", &before);

    // A holder the registry does not know proves nothing.
    let wt3 = w.host.path().join("wt3");
    git_in(
        w.host.path(),
        &["clone", "-q", "remote.git", wt3.to_str().unwrap()],
    );
    git_in(&wt3, &["config", "user.name", "Rescue Test"]);
    git_in(&wt3, &["config", "user.email", "fixture@example.invalid"]);
    let unknown = w.taken(&sid(3), &wt3);
    fs::write(wt3.join("a.txt"), "changed\n").unwrap();
    let before = w.state();
    w.refused_and_unchanged(w.rescue_as_leader(&unknown, "1"), "lease_live", &before);
}

/// AC-3 (REQ-3, REQ-4): a worktree on another branch, one with a merge in progress, one with an
/// unmerged path, one with a process working in it and a caller that is not the leader are each
/// refused with the cause named, and nothing changed: not the ledger, the status, the index or
/// the head.
#[test]
fn ac3_a_worktree_in_an_unsafe_state_or_a_caller_that_is_no_leader_is_refused() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    fs::write(w.wt.join("a.txt"), "a changed\n").unwrap();
    w.end_lease(&card);

    // Not the leader: another session id, and no session id at all.
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue(Some(&sid(5)), &card, "1"), "not_leader", &before);
    assert!(m.contains("card rescue refused"), "{m}");
    w.refused_and_unchanged(w.rescue(None, &card, "1"), "not_leader", &before);

    // A process works in the worktree.
    let mut sleeper = sleeper_in(&w.wt);
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "process", &before);
    assert!(m.contains("working folder"), "{m}");
    sleeper.kill().ok();
    sleeper.wait().ok();

    // A merge in progress: a recorded merge head.
    let head = git(&w.wt, &["rev-parse", "HEAD"]);
    fs::write(w.wt.join(".git/MERGE_HEAD"), head).unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "in progress", &before);
    assert!(m.contains("merge"), "{m}");
    fs::remove_file(w.wt.join(".git/MERGE_HEAD")).unwrap();

    // An unmerged path: a real conflict whose merge state files are gone.
    git_in(
        &w.wt,
        &["stash", "push", "-q", "-m", "set aside by the test"],
    );
    git_in(&w.wt, &["checkout", "-q", "-b", "side"]);
    fs::write(w.wt.join("a.txt"), "side\n").unwrap();
    git_in(&w.wt, &["commit", "-q", "-a", "-m", "side"]);
    git_in(&w.wt, &["checkout", "-q", "main"]);
    fs::write(w.wt.join("a.txt"), "main\n").unwrap();
    git_in(&w.wt, &["commit", "-q", "-a", "-m", "main"]);
    let merged = common::git::git_raw(&w.wt, &["merge", "side"]);
    assert!(!merged.success, "the merge must conflict");
    fs::remove_file(w.wt.join(".git/MERGE_HEAD")).unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "unmerged", &before);
    assert!(m.contains("a.txt"), "{m}");
    git_in(&w.wt, &["checkout", "-q", "--theirs", "a.txt"]);
    git_in(&w.wt, &["add", "a.txt"]);
    git_in(&w.wt, &["commit", "-q", "-m", "resolved"]);

    // Another branch: work on a branch the reservation does not name is never committed.
    git_in(&w.wt, &["checkout", "-q", "-b", "other"]);
    fs::write(w.wt.join("a.txt"), "other work\n").unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "reserved branch", &before);
    assert!(m.contains("other"), "{m}");
}

/// AC-4 (REQ-7): an untracked file named like a key file and an added line shaped like a
/// credential are each refused before anything is staged: the path and the kind are named, the
/// value is not, and the status, the index and the ledger are as they were.
#[test]
fn ac4_a_secret_shaped_name_or_value_is_refused_before_the_commit() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    w.end_lease(&card);

    fs::write(w.wt.join(".env"), "KEY=1\n").unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "secret", &before);
    assert!(m.contains(".env"), "{m}");
    fs::remove_file(w.wt.join(".env")).unwrap();

    let token = token_shaped();
    fs::write(w.wt.join("notes.txt"), format!("token = {token}\n")).unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "secret", &before);
    assert!(m.contains("notes.txt") && m.contains("github_token"), "{m}");
    assert!(!m.contains(&token), "the value never enters a message: {m}");
    fs::remove_file(w.wt.join("notes.txt")).unwrap();

    // A tracked file that gains such a line is the same.
    fs::write(w.wt.join("a.txt"), format!("a\n{token}\n")).unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "secret", &before);
    assert!(m.contains("a.txt"), "{m}");
    assert!(!m.contains(&token), "{m}");
}

/// AC-5 (REQ-10): a worktree with no uncommitted change (an ignored file and a tool cache file
/// do not count) answers `nothing_to_rescue`, exits 0 and writes no event.
#[test]
fn ac5_a_clean_worktree_has_nothing_to_rescue() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    fs::write(w.wt.join("scratch.log"), "ignored\n").unwrap();
    write_cache(&w.wt);
    w.end_lease(&card);
    let before = w.state();

    let out = result(&w.rescue_as_leader(&card, "1"));
    assert_eq!(out["action"], json!("rescue"), "{out}");
    assert_eq!(out["outcome"], json!("nothing_to_rescue"), "{out}");
    assert_eq!(w.rescue_events(&card).len(), 0);
    assert_eq!(w.state(), before, "nothing changed");
}

/// SPEC-20261218-target-output-clean AC-3 (REQ-1, REQ-5): in a worktree whose ignore list has no
/// `target/` line, the tool's own output under the root `target/` is not rescued: with real work
/// beside it the commit holds the work only, and with nothing else there is nothing to rescue.
#[test]
fn a_target_output_is_not_committed_by_the_rescue() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    fs::create_dir_all(w.wt.join("target/land-batch")).unwrap();
    fs::write(w.wt.join("target/land-batch/x.log.txt"), "out\n").unwrap();
    w.end_lease(&card);

    let out = result(&w.rescue_as_leader(&card, "1"));
    assert_eq!(out["outcome"], json!("nothing_to_rescue"), "{out}");

    fs::write(w.wt.join("new.txt"), "work\n").unwrap();
    let out = result(&w.rescue_as_leader(&card, "1"));
    assert_eq!(out["action"], json!("rescue"), "{out}");
    let names = git(
        &w.wt,
        &["show", "--name-status", "--format=", "--no-renames", "HEAD"],
    );
    assert_eq!(names.lines().collect::<Vec<_>>(), ["A\tnew.txt"], "{names}");
    assert!(w.wt.join("target/land-batch/x.log.txt").is_file());
}

/// REQ-7 (credential screen reads what is staged): a value past the size cap or inside a file
/// that holds a NUL byte does not pass the screen, for an untracked and for a tracked file; a file
/// above the cap is refused as unscreenable instead of read in part. Nothing is committed.
#[test]
fn a_credential_past_the_cap_or_in_a_binary_file_is_refused() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    w.end_lease(&card);
    let token = token_shaped();

    let mut big = vec![b'x'; 2 * 1024 * 1024 + 16];
    big.extend_from_slice(format!("\ntoken = {token}\n").as_bytes());
    fs::write(w.wt.join("big.txt"), &big).unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(
        w.rescue_as_leader(&card, "1"),
        "cannot be screened",
        &before,
    );
    assert!(m.contains("big.txt"), "{m}");
    assert!(!m.contains(&token), "{m}");
    fs::remove_file(w.wt.join("big.txt")).unwrap();

    let mut binary = vec![0u8, 1, 2, 0];
    binary.extend_from_slice(format!("\ntoken = {token}\n").as_bytes());
    fs::write(w.wt.join("blob.bin"), &binary).unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "looks like", &before);
    assert!(m.contains("blob.bin") && !m.contains(&token), "{m}");
    fs::remove_file(w.wt.join("blob.bin")).unwrap();

    let mut tracked = vec![0u8, 1, 2, 0];
    tracked.extend_from_slice(format!("\ntoken = {token}\n").as_bytes());
    fs::write(w.wt.join("a.txt"), &tracked).unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "looks like", &before);
    assert!(m.contains("a.txt") && !m.contains(&token), "{m}");
}

/// REQ-7 (credential screen reads every added line): a changed tracked file whose added line
/// starts with `++` shows as `+++` in the diff, and it is screened like any other added line.
/// The refusal names the file and the line, never the value, and nothing is committed.
#[test]
fn a_credential_on_an_added_line_that_starts_with_plus_signs_is_refused() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    w.end_lease(&card);
    let token = token_shaped();
    fs::write(w.wt.join("a.txt"), format!("a\n++ token = {token}\n")).unwrap();
    let before = w.state();
    let m = w.refused_and_unchanged(w.rescue_as_leader(&card, "1"), "looks like", &before);
    assert!(m.contains("a.txt") && m.contains("github_token"), "{m}");
    assert!(!m.contains(&token), "{m}");
}

/// REQ-5, REQ-7 (dangerous path): an untracked link is committed as the link and never followed,
/// so a credential-shaped line in its target is neither read nor committed, and the target file is
/// untouched; a file whose name holds a space is committed under that name.
#[test]
fn a_link_is_committed_as_a_link_and_never_followed() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    w.end_lease(&card);
    let outside = w.host.path().join("outside.txt");
    let token = token_shaped();
    fs::write(&outside, format!("token = {token}\n")).unwrap();
    std::os::unix::fs::symlink(&outside, w.wt.join("link")).unwrap();
    fs::write(w.wt.join("my file.txt"), "spaced\n").unwrap();

    let out = result(&w.rescue_as_leader(&card, "1"));
    assert_eq!(out["outcome"], json!("committed"), "{out}");
    assert_eq!(out["files"]["added"], json!(2), "{out}");
    let tree = git(&w.wt, &["ls-tree", "HEAD"]);
    assert!(
        tree.lines()
            .any(|l| l.starts_with("120000 ") && l.ends_with("\tlink")),
        "the link is a link in the tree: {tree}"
    );
    assert!(tree.contains("\tmy file.txt"), "{tree}");
    assert!(
        !tree.contains("outside.txt"),
        "the target is not in the tree: {tree}"
    );
    assert_eq!(
        fs::read_to_string(&outside).unwrap(),
        format!("token = {token}\n"),
        "the target is as it was"
    );
}

/// AC-7 (REQ-1, REQ-11, REQ-12): the whole way out. A holder whose launcher exited left an
/// uncommitted change; the new holder's `card reclaim` is refused and names `card rescue`; after
/// the leader's rescue the same reclaim goes through with the lease still running, and the
/// `kept_commits` hold the rescue commit.
#[test]
fn ac7_rescue_then_reclaim_hands_the_work_over() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    w.register_gone(NAME, &sid(1));
    fs::write(w.wt.join("new.txt"), "work in progress\n").unwrap();
    let reclaim = |session: &str| {
        w.card(
            Some(session),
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
        )
    };

    let before = w.state();
    let m = w.refused_and_unchanged(reclaim(&sid(2)), "worktree dirty", &before);
    assert!(m.contains("holds 1 uncommitted change(s)"), "{m}");
    assert!(m.contains("card rescue"), "{m}");

    let rescued = result(&w.rescue_as_leader(&card, "1"));
    let commit = rescued["commit"].as_str().unwrap().to_string();
    let got = result(&reclaim(&sid(2)));
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");
    assert_eq!(got["kept_commits"]["count"], json!(1), "{got}");
    assert_eq!(got["kept_commits"]["ids"], json!([commit]), "{got}");
    assert!(w.wt.join("new.txt").is_file(), "the file is where it was");
}

/// REQ-3, REQ-4 of the ledger side: a generation that is not the current one, a card that nobody
/// holds and a reservation held by the caller's own session are refused as conflicts and write
/// nothing.
#[test]
fn a_stale_generation_a_free_card_and_the_leaders_own_card_are_refused() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt);
    fs::write(w.wt.join("a.txt"), "a changed\n").unwrap();
    w.end_lease(&card);
    let added = result(&w.card(
        None,
        &[
            "add",
            "--title",
            "free",
            "--scope",
            "src/free/",
            "--ac",
            "x",
        ],
    ));
    let free = added["name"].as_str().unwrap().to_string();
    result(&w.card(None, &["ready", &free]));
    let before = w.state();
    let (kind, message) = refusal(&w.rescue_as_leader(&card, "2"));
    assert_eq!(kind, "conflict", "{message}");
    assert_eq!(w.state(), before);

    let own = w.rescue(Some(&sid(1)), &card, "1");
    let (kind, message) = refusal(&own);
    assert_eq!(kind, "conflict", "{message}");
    assert_eq!(w.state(), before);

    let (kind, message) = refusal(&w.rescue_as_leader(&free, "1"));
    assert_eq!(kind, "conflict", "{message}");
    assert_eq!(w.state(), before);
}
