//! SPEC-20261125-session-names-project-prefix (REQ-7, REQ-8, REQ-12): `moai session-register
//! --lane-check <name>` says whether a session name is a lane of this clone's registry before the
//! leader sends it a message, and `--names` prints the names of this project. Both read only. Every
//! case runs in a temporary git project with a temporary HOME; nothing of this machine is read.
#![cfg(unix)]
mod common;

use common::CleanEnv;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Fixture {
    _root: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
}

impl Fixture {
    fn new(folder: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        let repo = base.join(folder);
        let home = base.join("home");
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(&home).unwrap();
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
        }
    }

    fn sessions(&self) -> PathBuf {
        moai_cli::session::agent_seq_dir(&self.repo).unwrap()
    }

    fn run(&self, args: &[&str]) -> (Output, Value) {
        let out = Command::new(common::MOAI_BIN)
            .arg("session-register")
            .args(args)
            .current_dir(&self.repo)
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", common::git::path_env())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        (out, v)
    }

    /// The answer's `result` of a successful command.
    fn answer(&self, args: &[&str]) -> Value {
        let (out, v) = self.run(args);
        assert!(out.status.success(), "{args:?}: {}", text(&out));
        assert_eq!(v["ok"], true, "{args:?}: {v}");
        v["result"].clone()
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Every file of `dir` with its bytes, to compare a folder before and after a read.
fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut seen = BTreeMap::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            seen.insert(
                e.file_name().to_string_lossy().into_owned(),
                fs::read(e.path()).unwrap_or_default(),
            );
        }
    }
    seen
}

/// AC-3 (REQ-8): a name whose live lock is held is a lane, and it is not any more once the lock
/// is let go.
#[test]
fn ac3_a_held_live_lock_is_a_lane() {
    let f = Fixture::new("demo");
    let held = moai_cli::session::lock_named_live(&f.sessions(), "demo-agent-ben").unwrap();
    let said = f.answer(&["--lane-check", "demo-agent-ben"]);
    assert_eq!(said["status"], "lane", "{said}");
    assert_eq!(said["basis"], "live_lock", "{said}");
    assert_eq!(said["name"], "demo-agent-ben", "{said}");
    drop(held);
    let said = f.answer(&["--lane-check", "demo-agent-ben"]);
    assert_eq!(said["status"], "not_lane", "{said}");
    assert!(
        said["reason"].as_str().is_some_and(|r| !r.is_empty()),
        "{said}"
    );
    // SPEC-20261127-launcher-session-names REQ-10: the new shape `agent-<name>` is judged by the
    // same rule: this clone's lock makes it a lane, and nothing else does.
    let held = moai_cli::session::lock_named_live(&f.sessions(), "agent-ben").unwrap();
    let said = f.answer(&["--lane-check", "agent-ben"]);
    assert_eq!(said["status"], "lane", "{said}");
    assert_eq!(said["basis"], "live_lock", "{said}");
    drop(held);
    let said = f.answer(&["--lane-check", "agent-ben"]);
    assert_eq!(said["status"], "not_lane", "{said}");
}

/// AC-3 (REQ-8): a registry entry whose lease runs is a lane; one whose lease is over is not.
#[test]
fn ac3_a_running_lease_is_a_lane_and_an_ended_one_is_not() {
    let f = Fixture::new("demo");
    let registered = f.answer(&[
        "--name",
        "demo-agent-cara",
        "--mode",
        "agent",
        "--lease-secs",
        "3600",
        f.repo.to_str().unwrap(),
    ]);
    assert!(registered["instance"].is_string(), "{registered}");
    let said = f.answer(&["--lane-check", "demo-agent-cara"]);
    assert_eq!(said["status"], "lane", "{said}");
    assert_eq!(said["basis"], "registry_lease", "{said}");
    let said = f.answer(&[
        "--lane-check",
        "demo-agent-cara",
        "--now",
        "2099-01-01T00:00:00Z",
    ]);
    assert_eq!(said["status"], "not_lane", "{said}");
}

/// AC-3 (REQ-7, REQ-8): a name with neither, a name the registry refuses, an unreadable entry and
/// a symlinked sessions folder all answer `not_lane` with the reason, and never `lane`.
#[test]
fn ac3_every_other_name_is_not_a_lane() {
    let f = Fixture::new("demo");
    let said = f.answer(&["--lane-check", "demo-agent-dana"]);
    assert_eq!(said["status"], "not_lane", "{said}");
    let said = f.answer(&["--lane-check", "bad name"]);
    assert_eq!(said["status"], "not_lane", "{said}");
    // An old shape of a name is judged by the same rule, not by its spelling: no lock, no lane.
    let said = f.answer(&["--lane-check", "agent-ben"]);
    assert_eq!(said["status"], "not_lane", "{said}");
    // An entry that cannot be read is no proof of a lane.
    fs::create_dir_all(f.sessions()).unwrap();
    fs::write(f.sessions().join("demo-agent-eli.json"), "{not json").unwrap();
    let said = f.answer(&["--lane-check", "demo-agent-eli"]);
    assert_eq!(said["status"], "not_lane", "{said}");
    assert!(
        said["reason"].as_str().is_some_and(|r| !r.is_empty()),
        "{said}"
    );
    // A sessions folder that is a link never answers `lane`, even with a lock held inside it.
    // The entry is a good one with a running lease: only the link makes the answer `not_lane`.
    let g = Fixture::new("linked");
    g.answer(&[
        "--name",
        "linked-agent-ben",
        "--mode",
        "agent",
        g.repo.to_str().unwrap(),
    ]);
    assert_eq!(
        g.answer(&["--lane-check", "linked-agent-ben"])["status"],
        "lane"
    );
    let target = g._root.path().join("elsewhere");
    let sessions = g.sessions();
    fs::rename(&sessions, &target).unwrap();
    std::os::unix::fs::symlink(&target, &sessions).unwrap();
    let said = g.answer(&["--lane-check", "linked-agent-ben"]);
    assert_eq!(said["status"], "not_lane", "{said}");
    assert!(
        said["reason"]
            .as_str()
            .is_some_and(|r| r.contains("symlink")),
        "{said}"
    );
}

/// AC-3 (REQ-8): the check writes nothing: it makes no sessions folder and changes no file.
#[test]
fn ac3_the_check_writes_nothing() {
    let f = Fixture::new("demo");
    assert!(!f.sessions().exists());
    f.answer(&["--lane-check", "demo-agent-ben"]);
    f.answer(&["--names"]);
    assert!(!f.sessions().exists(), "the check made the sessions folder");
    let _held = moai_cli::session::lock_named_live(&f.sessions(), "demo-agent-ben").unwrap();
    fs::write(f.sessions().join("demo-agent-cara.json"), "{}").unwrap();
    let before = snapshot(&f.sessions());
    f.answer(&["--lane-check", "demo-agent-ben"]);
    f.answer(&["--lane-check", "demo-agent-cara"]);
    f.answer(&["--names"]);
    assert_eq!(before, snapshot(&f.sessions()));
}

/// AC-3 (REQ-12): `--names` prints the project name the launcher uses, the leader session name and
/// the agent name prefix of this project; outside a git repository it is an error that says so.
#[test]
fn ac3_names_prints_the_names_of_this_project() {
    let f = Fixture::new("some folder");
    let said = f.answer(&["--names"]);
    assert_eq!(said["project"], "some-folder", "{said}");
    assert_eq!(said["leader"], "leader-some-folder", "{said}");
    assert_eq!(said["agent_prefix"], "agent-", "{said}");
    // SPEC-20261127-launcher-session-names REQ-9: the earlier project-prefixed forms stay readable.
    assert_eq!(said["earlier"]["leader"], "some-folder-leader", "{said}");
    assert_eq!(
        said["earlier"]["agent_prefix"], "some-folder-agent-",
        "{said}"
    );
    let state = f.repo.join(moai_cli::PROJECT_STATE_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("project.yaml"), "{\"project_id\": \"demo\"}\n").unwrap();
    let said = f.answer(&["--names"]);
    assert_eq!(said["project"], "demo", "{said}");
    assert_eq!(said["leader"], "leader-demo", "{said}");
    assert_eq!(said["agent_prefix"], "agent-", "{said}");
    assert_eq!(said["earlier"]["leader"], "demo-leader", "{said}");
    assert_eq!(said["earlier"]["agent_prefix"], "demo-agent-", "{said}");
    let plain = tempfile::tempdir().unwrap();
    let out = Command::new(common::MOAI_BIN)
        .args(["session-register", "--names"])
        .current_dir(plain.path())
        .clean_env()
        .env("HOME", &f.home)
        .env("PATH", common::git::path_env())
        .env("GIT_CEILING_DIRECTORIES", plain.path().parent().unwrap())
        .output()
        .unwrap();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("git repository"), "{}", text(&out));
}

/// SPEC-20261209-lane-name-resume AC-7, AC-8 (REQ-7, REQ-8): every newly written registry
/// entry records the caller's resolved configuration folder (`CLAUDE_CONFIG_DIR`, absolute),
/// and `session-register --lane-check` on a lane whose recorded folder differs from the
/// caller's names the mismatch in the answer and prints one line that says messages cannot
/// reach that lane; the caller's own folder, and an entry recorded without a folder, say
/// nothing.
mod config_dir {
    use super::*;

    /// Two absolute configuration folders of the fixture, `a` and `b`.
    fn config_folders(f: &Fixture) -> (PathBuf, PathBuf) {
        let a = f._root.path().join("config-a");
        let b = f._root.path().join("config-b");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        (a, b)
    }

    /// Runs `session-register` with the caller's configuration folder set. Under the
    /// temporary HOME the relocation variable counts only beside `MOAI_ACCOUNT_HOME` naming
    /// that HOME (`host_home::resolve`), so both go into the environment.
    fn run_with_config(f: &Fixture, args: &[&str], config_dir: &Path) -> (Output, Value) {
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.arg("session-register")
            .args(args)
            .current_dir(&f.repo)
            .clean_env()
            .env("HOME", &f.home)
            .env("PATH", common::git::path_env())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("MOAI_ACCOUNT_HOME", &f.home)
            .env("CLAUDE_CONFIG_DIR", config_dir);
        let out = cmd.output().unwrap();
        let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        (out, v)
    }

    /// The entry file written for `name`.
    fn entry_of(f: &Fixture, name: &str) -> PathBuf {
        moai_cli::lane_registry::entry_file(&f.sessions(), name)
            .ok()
            .flatten()
            .unwrap_or_else(|| panic!("no entry for {name}"))
    }

    /// Every string value in `v`, at any depth.
    fn string_values(v: &Value) -> Vec<&str> {
        match v {
            Value::String(s) => vec![s.as_str()],
            Value::Array(a) => a.iter().flat_map(string_values).collect(),
            Value::Object(o) => o.values().flat_map(string_values).collect(),
            _ => Vec::new(),
        }
    }

    /// Rewrites the entry file without the recorded configuration folder: what an entry
    /// written before the folder was recorded looks like.
    fn drop_recorded_config_folder(file: &Path, folder: &str) {
        let mut entry: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        if let Some(map) = entry.as_object_mut() {
            let doomed: Vec<String> = map
                .iter()
                .filter(|(_, v)| v.as_str() == Some(folder))
                .map(|(k, _)| k.clone())
                .collect();
            for k in doomed {
                map.remove(&k);
            }
        }
        fs::write(file, serde_json::to_vec(&entry).unwrap()).unwrap();
    }

    /// AC-7 (REQ-7): a newly written registry entry records the caller's resolved
    /// configuration folder, the absolute `CLAUDE_CONFIG_DIR` of the registering session.
    #[test]
    fn ac7_a_new_entry_records_the_callers_config_folder() {
        let f = Fixture::new("demo");
        let (a, _) = config_folders(&f);
        let (out, _) = run_with_config(
            &f,
            &["--name", "demo-agent-ben", f.repo.to_str().unwrap()],
            &a,
        );
        assert!(out.status.success(), "{}", text(&out));
        let entry: Value =
            serde_json::from_str(&fs::read_to_string(entry_of(&f, "demo-agent-ben")).unwrap())
                .unwrap();
        assert!(
            string_values(&entry).contains(&a.to_str().unwrap()),
            "the entry records the caller's folder: {entry}"
        );
    }

    /// AC-8 (REQ-8): a lane whose recorded configuration folder differs from the caller's
    /// names the mismatch in the answer and prints the line that says messages cannot reach
    /// it; the caller's own folder, and an entry recorded without a folder, say nothing.
    #[test]
    fn ac8_a_lane_check_names_a_config_folder_mismatch() {
        let f = Fixture::new("demo");
        let (a, b) = config_folders(&f);
        let (out, _) = run_with_config(
            &f,
            &["--name", "demo-agent-ben", f.repo.to_str().unwrap()],
            &a,
        );
        assert!(out.status.success(), "{}", text(&out));
        let entry_file = entry_of(&f, "demo-agent-ben");
        let (a_s, b_s) = (a.to_str().unwrap(), b.to_str().unwrap());

        // Another folder on the caller's side: the mismatch is named, the line printed.
        let (out, v) = run_with_config(&f, &["--lane-check", "demo-agent-ben"], &b);
        assert!(out.status.success(), "{}", text(&out));
        let said = text(&out);
        assert!(
            said.contains("메시지가 닿지 않아요"),
            "the warning line: {said}"
        );
        assert!(
            string_values(&v).contains(&a_s) || string_values(&v).contains(&b_s),
            "the answer names the mismatch: {v}"
        );

        // The caller's own folder: no warning.
        let (out, v) = run_with_config(&f, &["--lane-check", "demo-agent-ben"], &a);
        assert!(out.status.success(), "{}", text(&out));
        assert!(
            !text(&out).contains("메시지가 닿지 않아요"),
            "the same folder warns nothing: {}",
            text(&out)
        );
        assert!(
            !string_values(&v).contains(&b_s),
            "no other folder is named: {v}"
        );

        // An entry recorded without a folder (written before the field existed): no warning.
        drop_recorded_config_folder(&entry_file, a_s);
        let (out, _) = run_with_config(&f, &["--lane-check", "demo-agent-ben"], &b);
        assert!(out.status.success(), "{}", text(&out));
        assert!(
            !text(&out).contains("메시지가 닿지 않아요"),
            "an entry without a folder warns nothing: {}",
            text(&out)
        );
    }
}
