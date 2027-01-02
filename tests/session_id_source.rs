//! SPEC-20261213-lane-renewal-follows-host-session: the session id of a lane is one value. The
//! registration, `session-current` and the holder of a card taken in the same environment are the
//! same id, and a renewal with the entry's `--instance` by the lane's own restarted session
//! writes the lane's current id into the entry and keeps the replaced id in `previous_sessions`.
//! A renewal without the proof that `--continue` accepts (another worktree, a folder outside
//! git) and a leader entry keep the entry as it was.
//!
//! Every command runs the real binary against a temporary HOME and a temporary git repository
//! with real linked worktrees; the real home folder and the real session registry are never read
//! or written. The session is the id in the environment (`CLAUDE_CODE_SESSION_ID`).
#![cfg(unix)]

mod common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const NAME: &str = "agent-1";

/// A well-formed host session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

struct World {
    home: TempHome,
    _host: tempfile::TempDir,
    project: PathBuf,
    /// The lane's worktree: a linked worktree of `project`.
    wt_a: PathBuf,
    /// Another worktree of the same clone.
    wt_b: PathBuf,
    /// A folder outside any git repository.
    outside: PathBuf,
    path_env: std::ffi::OsString,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git_in(&project, &["add", "-A"]);
    git_in(&project, &["commit", "-q", "-m", "first"]);
    let host = tempfile::Builder::new()
        .prefix("moai-test-host-")
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(host.path()).unwrap();
    let bare = base.join("remote.git");
    fs::create_dir_all(&bare).unwrap();
    git_in(&bare, &["init", "-q", "--bare", "-b", "main"]);
    git_in(
        &project,
        &["remote", "add", "origin", bare.to_str().unwrap()],
    );
    git_in(&project, &["push", "-q", "origin", "main"]);
    let mut worktrees = Vec::new();
    for name in ["lane-a", "lane-b"] {
        let path = base.join(name);
        git_in(
            &project,
            &["worktree", "add", "-q", "-b", name, path.to_str().unwrap()],
        );
        worktrees.push(fs::canonicalize(path).unwrap());
    }
    let outside = base.join("outside");
    fs::create_dir_all(&outside).unwrap();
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
        _host: host,
        project,
        wt_b: worktrees.pop().unwrap(),
        wt_a: worktrees.pop().unwrap(),
        outside: fs::canonicalize(outside).unwrap(),
        path_env,
    }
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "envelope on stdout; stderr {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn result(out: &Output) -> Value {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

impl World {
    /// `moai <args>` in `cwd` as the host session `session` (none: no id).
    fn run(&self, cwd: &Path, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.env("PATH", &self.path_env).current_dir(cwd);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    /// `moai card <args> --project <project>`, run in the project folder.
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(&self.project, session, &all)
    }

    /// `session-register <project> --name <name> <extra>` from `cwd` as `session`.
    fn register(&self, name: &str, session: &str, cwd: &Path, extra: &[&str]) -> Output {
        let mut args = vec![
            "session-register",
            self.project.to_str().unwrap(),
            "--name",
            name,
        ];
        args.extend_from_slice(extra);
        self.run(cwd, Some(session), &args)
    }

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    fn files(&self) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(self.sessions_dir())
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| n.ends_with(".json"))
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    /// The entry of the lane `name`, in whichever file form it is.
    fn entry(&self, name: &str) -> Value {
        let path = moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .ok()
            .flatten()
            .unwrap_or_else(|| panic!("no entry for {name}"));
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    /// A ready card with one criterion taken by `holder` in `worktree` on `branch`.
    fn taken(&self, holder: &str, worktree: &Path, branch: &str) -> String {
        let added = result(&self.card(
            None,
            &["add", "--title", "t", "--scope", "src/lane/", "--ac", "one"],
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

    fn holder_of(&self, card: &str) -> String {
        let shown = result(&self.card(None, &["show", card]));
        shown["reservation"]["holder"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    fn previous(&self, name: &str) -> Vec<String> {
        self.entry(name)["previous_sessions"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// AC-1 (REQ-1): the entry a registration writes, `session-current` and the holder of a card
/// taken in the same environment are one id.
#[test]
fn same_id_everywhere() {
    let w = world();
    let me = sid(1);
    let registered = result(&w.register(NAME, &me, &w.wt_a, &[]));
    assert_eq!(registered["status"], json!("registered"), "{registered}");
    assert_eq!(w.entry(NAME)["session"], json!(me), "entry");

    let current = result(&w.run(&w.wt_a, Some(&me), &["session-current"]));
    assert_eq!(current["source_session_id"], json!(me), "{current}");

    let card = w.taken(&me, &w.wt_a, "lane-a");
    assert_eq!(w.holder_of(&card), me, "holder of the taken card");
}

/// AC-2 (REQ-2, REQ-3): the lane's session restarts in its own worktree under a new id and
/// renews with the entry's instance: the entry follows to the new id, keeps its instance and
/// its file, and lists the replaced id first.
#[test]
fn renewal_follows_the_restarted_session() {
    let w = world();
    let first = result(&w.register(NAME, &sid(1), &w.wt_a, &[]));
    let instance = first["instance"].as_str().unwrap().to_string();
    assert_eq!(w.files(), vec![format!("{}.json", sid(1))]);

    let renewed = result(&w.register(NAME, &sid(2), &w.wt_a, &["--instance", &instance]));
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");
    assert_eq!(renewed["instance"], json!(instance), "{renewed}");
    let entry = w.entry(NAME);
    assert_eq!(entry["session"], json!(sid(2)), "{entry}");
    assert_eq!(w.previous(NAME), vec![sid(1)], "{entry}");
    assert_eq!(entry["instance"], json!(instance), "{entry}");
    // The entry moves to the file named by the new id, as a continuation does, so the readers
    // that look an id up by its file name find the lane under the id the cards now use.
    assert_eq!(w.files(), vec![format!("{}.json", sid(2))]);
    let (found, _) = moai_cli::lane_registry::liveness_of_session(&w.project, &sid(2));
    assert_ne!(
        found,
        moai_cli::lane_registry::Liveness::Unknown,
        "{found:?}"
    );

    // A second restart puts the newest replaced id first and keeps the older one behind it.
    let renewed = result(&w.register(NAME, &sid(3), &w.wt_a, &["--instance", &instance]));
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");
    assert_eq!(w.entry(NAME)["session"], json!(sid(3)));
    assert_eq!(w.previous(NAME), vec![sid(2), sid(1)]);
}

/// AC-3 (REQ-4, REQ-5): a renewal without the proof, or by the session the entry names, leaves
/// `session` and `previous_sessions` as they were.
#[test]
fn renewal_keeps_the_entry_without_the_proof() {
    let w = world();
    let first = result(&w.register(NAME, &sid(1), &w.wt_a, &[]));
    let instance = first["instance"].as_str().unwrap().to_string();
    let before = w.entry(NAME);

    // Another worktree of the same clone.
    let renewed = result(&w.register(NAME, &sid(2), &w.wt_b, &["--instance", &instance]));
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");
    // A folder outside git.
    let renewed = result(&w.register(NAME, &sid(3), &w.outside, &["--instance", &instance]));
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");
    // The session the entry names, from its own worktree.
    let renewed = result(&w.register(NAME, &sid(1), &w.wt_a, &["--instance", &instance]));
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");

    let after = w.entry(NAME);
    assert_eq!(after["session"], before["session"], "{after}");
    assert_eq!(after["previous_sessions"], before["previous_sessions"]);
    assert_eq!(after["worktree"], before["worktree"], "{after}");
}

/// AC-4 (REQ-6): a leader entry renewed by another host id keeps the session the leader rules
/// leave it.
#[test]
fn leader_renewal_keeps_the_leader_session() {
    let w = world();
    let first = result(&w.register("leader-demo", &sid(1), &w.project, &["--mode", "leader"]));
    let instance = first["instance"].as_str().unwrap().to_string();
    let files = w.files();
    // Whether the leader rules accept or refuse the renewal, the entry keeps its session, its
    // file and an empty list of earlier sessions: only a lane entry follows its host id.
    let _ = w.register(
        "leader-demo",
        &sid(2),
        &w.project,
        &["--mode", "leader", "--instance", &instance],
    );
    assert_eq!(w.entry("leader-demo")["session"], json!(sid(1)));
    assert!(w.previous("leader-demo").is_empty());
    assert_eq!(w.files(), files, "the leader entry stays in its file");
}

/// AC-4 (REQ-6): a leader entry written before the session id was recorded names none; the
/// renewing session fills it in and the entry stays in its name-keyed file and gets no list of
/// earlier sessions: it does not move as a lane entry does.
#[test]
fn leader_entry_without_a_session_stays_in_its_file() {
    let w = world();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let instance = "3".repeat(32);
    fs::create_dir_all(w.sessions_dir()).unwrap();
    let file = w.sessions_dir().join("leader-demo.json");
    let entry = json!({
        "schema_version": 1, "name": "leader-demo", "instance": instance,
        "lease_until": now + 3600, "registered_at": now, "mode": "leader",
        "worktree": w.project.to_str().unwrap(),
    });
    fs::write(&file, serde_json::to_vec(&entry).unwrap()).unwrap();

    let renewed = result(&w.register(
        "leader-demo",
        &sid(1),
        &w.project,
        &["--mode", "leader", "--instance", &instance],
    ));
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");
    assert_eq!(w.files(), vec!["leader-demo.json".to_string()]);
    assert_eq!(w.entry("leader-demo")["session"], json!(sid(1)));
    assert!(w.previous("leader-demo").is_empty());
}

/// AC-5 (REQ-7, REQ-8): after the renewal of AC-2 a card held under the old id is adoptable by
/// the new one, and the registry write that removed the old id from `session` was not refused.
#[test]
fn adopt_after_renewal() {
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a");
    let first = result(&w.register(NAME, &sid(1), &w.wt_a, &[]));
    let instance = first["instance"].as_str().unwrap().to_string();
    assert_eq!(w.holder_of(&card), sid(1));

    let renewed = result(&w.register(NAME, &sid(2), &w.wt_a, &["--instance", &instance]));
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");
    assert_eq!(w.previous(NAME), vec![sid(1)]);

    let adopted = result(&w.run(
        &w.wt_a,
        Some(&sid(2)),
        &[
            "card",
            "adopt",
            &card,
            "--generation",
            "1",
            "--project",
            w.project.to_str().unwrap(),
        ],
    ));
    assert_eq!(adopted["action"], json!("adopt"), "{adopted}");
    assert_eq!(w.holder_of(&card), sid(2));
}

/// AC-6 (REQ-2, REQ-4): the dangerous path in a throwaway: real renewals of a lane that holds a
/// card, from a worktree without the proof, from the lane's worktree and again from the same
/// session; only the proven renewal changes the entry, the entry keeps one file and a card held
/// under the replaced id stays adoptable.
#[test]
fn throwaway_renewals_change_only_the_proven_one() {
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a");
    let first = result(&w.register(NAME, &sid(1), &w.wt_a, &[]));
    let instance = first["instance"].as_str().unwrap().to_string();
    assert_eq!(w.files(), vec![format!("{}.json", sid(1))]);

    // No proof: another worktree and a folder outside git.
    result(&w.register(NAME, &sid(2), &w.wt_b, &["--instance", &instance]));
    result(&w.register(NAME, &sid(2), &w.outside, &["--instance", &instance]));
    assert_eq!(w.entry(NAME)["session"], json!(sid(1)));
    assert!(w.previous(NAME).is_empty());

    // The proof: the lane's own worktree under the new id.
    result(&w.register(NAME, &sid(2), &w.wt_a, &["--instance", &instance]));
    assert_eq!(w.entry(NAME)["session"], json!(sid(2)));
    assert_eq!(w.previous(NAME), vec![sid(1)]);

    // The same session again: nothing changes, and the list gets no duplicate.
    result(&w.register(NAME, &sid(2), &w.wt_a, &["--instance", &instance]));
    assert_eq!(w.entry(NAME)["session"], json!(sid(2)));
    assert_eq!(w.previous(NAME), vec![sid(1)]);
    assert_eq!(
        w.files(),
        vec![format!("{}.json", sid(2))],
        "one entry file, named by the new id"
    );

    let adopted = result(&w.run(
        &w.wt_a,
        Some(&sid(2)),
        &[
            "card",
            "adopt",
            &card,
            "--generation",
            "1",
            "--project",
            w.project.to_str().unwrap(),
        ],
    ));
    assert_eq!(adopted["action"], json!("adopt"), "{adopted}");
}

/// A command run without a host session id never changes the entry's session (REQ-4).
#[test]
fn a_renewal_with_no_host_id_keeps_the_entry() {
    let w = world();
    let first = result(&w.register(NAME, &sid(1), &w.wt_a, &[]));
    let instance = first["instance"].as_str().unwrap().to_string();
    let mut cmd = Command::new(common::MOAI_BIN);
    cmd.env("HOME", w.home.path())
        .env("PATH", &w.path_env)
        .env_remove(SESSION_VAR)
        .env_remove("CODEX_THREAD_ID")
        .current_dir(&w.wt_a)
        .args([
            "session-register",
            w.project.to_str().unwrap(),
            "--name",
            NAME,
            "--instance",
            &instance,
        ]);
    result(&cmd.output().unwrap());
    assert_eq!(w.entry(NAME)["session"], json!(sid(1)));
    assert!(w.previous(NAME).is_empty());
}
