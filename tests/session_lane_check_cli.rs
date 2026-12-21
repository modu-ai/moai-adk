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

// ---- renaming a resumed conversation's registry entry ----
// SPEC-20261210-launcher-name-ownership AC-5 (REQ-10, REQ-11): a `-a` resume that names the
// conversation with an explicit `--name` different from the one its registry entry records
// renames that entry and resumes under the new name, while the card reservation stays; a new
// name another project owns, a launcher holds, or another entry of the clone already carries
// refuses the launch without renaming. A launcher-level module of its own: a stub `claude`
// that marks its start and logs its argv, a temporary git project with its settings present,
// and a temporary HOME — the shape tests/launcher_machine_names_cli.rs runs, which shares no
// helper with this file.
mod rename_resume {
    use super::*;
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt;

    /// A well-formed host session id for `n` (the shape `session-current` resolves).
    fn sid(n: u64) -> String {
        format!("{n:08x}-0000-4000-8000-{n:012x}")
    }

    /// A host stub that leaves a start mark and appends its argv to a log, so a test can
    /// read the session name and the resume id the host was started with.
    const STUB: &str = "#!/bin/sh
printf started > \"$MOAI_TEST_HOST_MARKER\"
for a in \"$@\"; do
  printf '%s\\n' \"$a\" >> \"$MOAI_TEST_HOST_ARGS\"
done
exit 0
";

    /// One temporary HOME and one stub `claude` on a temporary PATH. The HOME carries the
    /// skill copy a real install has (`SKILL.md` at the projection root), so the launch's
    /// skill-install offer is not part of what these tests read on stderr.
    struct Env {
        home: tempfile::TempDir,
        bin: tempfile::TempDir,
    }

    fn env() -> Env {
        let bin = tempfile::tempdir().unwrap();
        let path = bin.path().join("claude");
        fs::write(&path, STUB).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        let home = tempfile::tempdir().unwrap();
        let skill = home.path().join(".claude").join("skills").join("moai");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "fixture skill copy\n").unwrap();
        Env { home, bin }
    }

    /// An initialized git project (settings present, so no first-launch initialization runs).
    fn project() -> tempfile::TempDir {
        let p = tempfile::tempdir().unwrap();
        assert!(common::git::command()
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "init",
                "-q"
            ])
            .current_dir(p.path())
            .status()
            .unwrap()
            .success());
        let settings = moai_cli::state_root::path(p.path(), "project.yaml");
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        fs::write(settings, "{}\n").unwrap();
        p
    }

    fn clone_sessions(p: &Path) -> PathBuf {
        moai_cli::clone_root::path(&p.join(".git")).join("sessions")
    }

    fn machine_dir(e: &Env) -> PathBuf {
        moai_cli::home_workdir::root(e.home.path()).join("session-names")
    }

    /// The clone's registry entry of the lane `lane`, in the name-keyed file form, with the
    /// host session id `session`, an ended lease, and one previous session and one key the
    /// schema does not name — what a lane that ran and ended looks like, and the fields a
    /// rename must keep.
    fn lane_entry(p: &Path, lane: &str, session: &str) {
        let dir = clone_sessions(p);
        fs::create_dir_all(&dir).unwrap();
        let entry = serde_json::json!({
            "schema_version": 1,
            "name": lane,
            "instance": "0123456789abcdef0123456789abcdef",
            "lease_until": 0,
            "mode": "agent",
            "session": session,
            "previous_sessions": ["ffff0000-0000-4000-8000-0000000000ff"],
            "config_dir": "/tmp/config-recorded",
        });
        fs::write(
            dir.join(format!("{lane}.json")),
            serde_json::to_vec(&entry).unwrap(),
        )
        .unwrap();
    }

    /// An ownership record of `name` naming `project`, with no lock anywhere.
    fn own_machine(e: &Env, name: &str, project: &str) {
        fs::create_dir_all(machine_dir(e)).unwrap();
        fs::write(
            machine_dir(e).join(format!("{name}.owner")),
            format!("project={project}\ntime=1700000000\n"),
        )
        .unwrap();
    }

    /// Another launcher's exclusive machine-wide lock of `name`, with a body naming its
    /// project, its process id and its start time.
    fn hold_machine(e: &Env, name: &str, project: &str) -> fs::File {
        fs::create_dir_all(machine_dir(e)).unwrap();
        let f = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(machine_dir(e).join(format!("{name}.live")))
            .unwrap();
        f.lock().unwrap();
        (&f).write_all(
            format!("name={name}\nproject={project}\npid=424242\ntime=1700000000\n").as_bytes(),
        )
        .unwrap();
        f
    }

    /// The project profile that names the ledger, and an empty ledger in the temporary HOME.
    fn with_ledger(e: &Env, p: &Path) {
        let profile = moai_cli::state_root::path(p, "project.yaml");
        fs::write(
            profile,
            "{\"schema_version\":2,\"project_id\":\"ac5-demo\"}\n",
        )
        .unwrap();
        moai_cli::ledger::register(e.home.path(), "ac5-demo").unwrap();
    }

    /// `moai card <args>` against the fixture's ledger, run in the project, as `holder`
    /// when given (the resume-pick fixtures' shape: `card take` is what moves a card to
    /// `active` and reservations it, which `card reserve` refuses for a non-ready card).
    fn card_run(e: &Env, p: &Path, holder: Option<&str>, args: &[&str]) -> Value {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", p.to_str().unwrap()]);
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.args(&all)
            .current_dir(p)
            .env("HOME", e.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null");
        match holder {
            Some(s) => {
                cmd.env("CLAUDE_CODE_SESSION_ID", s);
            }
            None => {
                cmd.env_remove("CLAUDE_CODE_SESSION_ID");
            }
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["ok"], true, "{v}");
        v["result"].clone()
    }

    /// An `active` card whose `held` reservation names `holder` (the resume pick reads only
    /// `active` and `review` cards), in a scope of its own: added, readied and taken as
    /// `holder`.
    fn hold_card(e: &Env, p: &Path, holder: &str, scope: &str) {
        let added = card_run(
            e,
            p,
            None,
            &["add", "--title", "t", "--scope", scope, "--ac", "fixture"],
        );
        let name = added["name"].as_str().unwrap().to_string();
        card_run(e, p, None, &["ready", &name]);
        card_run(e, p, Some(holder), &["take", &name]);
    }

    fn command(e: &Env, p: &Path, args: &[&str]) -> Command {
        let mut c = Command::new(common::MOAI_BIN);
        c.args(args)
            .current_dir(p)
            .env("PATH", format!("{}:/usr/bin:/bin", e.bin.path().display()))
            .env("HOME", e.home.path())
            .env("USERPROFILE", e.home.path())
            .env("MOAI_TEST_HOST_MARKER", p.join("host-started"))
            .env("MOAI_TEST_HOST_ARGS", p.join("host-args.log"))
            .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real");
        c
    }

    fn run(e: &Env, p: &Path, args: &[&str]) -> Output {
        command(e, p, args).output().unwrap()
    }

    /// The session name the launcher reported, after asserting it succeeded.
    fn name(out: &Output) -> String {
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v["name"].as_str().unwrap_or("").to_string()
    }

    /// A refused launch: exit 1, nothing on stdout, the message on stderr (returned).
    fn refused(out: &Output) -> String {
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        assert_eq!(out.status.code(), Some(1), "{stderr}");
        assert!(
            out.stdout.is_empty(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(!stderr.is_empty());
        stderr
    }

    fn started(p: &Path) -> bool {
        p.join("host-started").exists()
    }

    /// The argv the stub host was started with.
    fn host_argv(p: &Path) -> Vec<String> {
        fs::read_to_string(p.join("host-args.log"))
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The registry entry file of the lane `lane`, read as JSON.
    fn entry_of(p: &Path, lane: &str) -> Value {
        serde_json::from_str(
            &fs::read_to_string(clone_sessions(p).join(format!("{lane}.json"))).unwrap(),
        )
        .unwrap()
    }

    /// AC-5 (REQ-10): resuming a conversation under a different explicit `--name` renames its
    /// registry entry — the file moves with the name, every other key stays — and the host is
    /// started with the new name and the same resume id.
    #[test]
    fn ac5_a_different_name_on_a_resume_renames_the_entry() {
        let e = env();
        let p = project();
        let s = sid(1);
        lane_entry(p.path(), "agent-ann", &s);
        let out = run(&e, p.path(), &["cc", "-a", "-r", &s, "--name", "agent-bob"]);
        assert_eq!(name(&out), "agent-bob");
        assert!(started(p.path()), "the host starts");
        // The host receives the new name and the same conversation.
        let argv = host_argv(p.path());
        assert!(
            argv.windows(2)
                .any(|w| w[0] == "--name" && w[1] == "agent-bob"),
            "the host is named agent-bob: {argv:?}"
        );
        assert!(
            argv.windows(2).any(|w| w[0] == "--resume" && w[1] == s),
            "the conversation is resumed by id: {argv:?}"
        );
        // One stderr line names the rename.
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            stderr.contains("renamed agent-ann to agent-bob"),
            "{stderr}"
        );
        // The entry moved with the name; nothing else in it changed.
        let dir = clone_sessions(p.path());
        assert!(!dir.join("agent-ann.json").exists(), "the old file is gone");
        let entry = entry_of(p.path(), "agent-bob");
        assert_eq!(entry["name"], "agent-bob", "{entry}");
        assert_eq!(entry["session"], s, "{entry}");
        assert_eq!(entry["mode"], "agent", "{entry}");
        assert_eq!(
            entry["instance"], "0123456789abcdef0123456789abcdef",
            "{entry}"
        );
        assert_eq!(entry["lease_until"], 0, "{entry}");
        assert_eq!(
            entry["previous_sessions"][0], "ffff0000-0000-4000-8000-0000000000ff",
            "{entry}"
        );
        assert_eq!(entry["config_dir"], "/tmp/config-recorded", "{entry}");
    }

    /// AC-5 (REQ-10, D-5): the rename leaves the card ledger untouched — the reservation is
    /// still `held` for the same holder session and the card is still `active` — and the
    /// launcher's resume pick then resumes the card under the entry's new name.
    #[test]
    fn ac5_the_rename_leaves_the_card_reservation_untouched() {
        let e = env();
        let p = project();
        let s = sid(1);
        lane_entry(p.path(), "agent-ann", &s);
        // The holder's launcher has ended: its `.live` file is in the sessions folder with
        // nobody holding the lock, so the pick can prove the session gone.
        fs::write(clone_sessions(p.path()).join("agent-ann.live"), b"").unwrap();
        with_ledger(&e, p.path());
        hold_card(&e, p.path(), &s, "scope-a/");
        // Before the rename the pick resumes the card under the recorded name.
        let picked =
            moai_cli::card::resume_pick::scan_at(p.path(), Some(e.home.path()), 0).unwrap();
        let moai_cli::card::resume_pick::Pick::One(before) = picked else {
            panic!("the card qualifies before the rename: {picked:?}")
        };
        assert_eq!(before.holder, s);
        assert_eq!(before.holder_name, "agent-ann");

        let out = run(&e, p.path(), &["cc", "-a", "-r", &s, "--name", "agent-bob"]);
        assert_eq!(name(&out), "agent-bob");

        // The ledger rows are exactly as they were: same card, same state, same holder.
        let opened = moai_cli::ledger::open_read_only(e.home.path(), "ac5-demo").unwrap();
        let mut stmt = opened
            .conn()
            .prepare(
                "SELECT c.state, r.status, r.holder FROM reservation r \
                 JOIN card c ON c.card_id = r.card_id",
            )
            .unwrap();
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            rows,
            vec![("active".to_string(), "held".to_string(), s.clone())],
            "{rows:?}"
        );
        // And the pick now resumes the same card under the new registry name.
        let picked =
            moai_cli::card::resume_pick::scan_at(p.path(), Some(e.home.path()), 0).unwrap();
        let moai_cli::card::resume_pick::Pick::One(after) = picked else {
            panic!("the card still qualifies after the rename: {picked:?}")
        };
        assert_eq!(after.card, before.card, "the same card");
        assert_eq!(after.holder, s, "the same holder session");
        assert_eq!(after.holder_name, "agent-bob", "resumed by the new name");
    }

    /// AC-5 (REQ-11): a new name whose ownership record names another project refuses the
    /// launch with the holder project named, and the registry entry is not renamed.
    #[test]
    fn ac5_a_foreign_owned_new_name_refuses_without_renaming() {
        let e = env();
        let p = project();
        let s = sid(1);
        lane_entry(p.path(), "agent-ann", &s);
        own_machine(&e, "agent-bob", "other-project");
        let err = refused(&run(
            &e,
            p.path(),
            &["cc", "-a", "-r", &s, "--name", "agent-bob"],
        ));
        assert!(err.contains("other-project"), "{err}");
        assert!(err.contains("stop that session"), "{err}");
        assert!(!started(p.path()));
        let entry = entry_of(p.path(), "agent-ann");
        assert_eq!(entry["name"], "agent-ann", "{entry}");
        assert_eq!(entry["session"], s, "{entry}");
        assert!(
            !clone_sessions(p.path()).join("agent-bob.json").exists(),
            "no entry was created for the refused name"
        );
    }

    /// AC-5 (REQ-11): a new name whose machine-wide lock another launcher holds refuses the
    /// launch with the holder facts, and the registry entry is not renamed.
    #[test]
    fn ac5_a_live_held_new_name_refuses_without_renaming() {
        let e = env();
        let p = project();
        let s = sid(1);
        lane_entry(p.path(), "agent-ann", &s);
        let _held = hold_machine(&e, "agent-bob", "other-project");
        let err = refused(&run(
            &e,
            p.path(),
            &["cc", "-a", "-r", &s, "--name", "agent-bob"],
        ));
        assert!(err.contains("a session of project other-project"), "{err}");
        assert!(err.contains("pid 424242"), "{err}");
        assert!(!started(p.path()));
        let entry = entry_of(p.path(), "agent-ann");
        assert_eq!(entry["name"], "agent-ann", "{entry}");
        assert_eq!(entry["session"], s, "{entry}");
        assert!(
            !clone_sessions(p.path()).join("agent-bob.json").exists(),
            "no entry was created for the refused name"
        );
    }

    /// AC-5 (REQ-10): resuming under the recorded name behaves exactly as before — the entry
    /// file is not rewritten and the stderr carries no rename line.
    #[test]
    fn ac5_the_recorded_name_on_a_resume_behaves_as_before() {
        let e = env();
        let p = project();
        let s = sid(1);
        lane_entry(p.path(), "agent-ann", &s);
        let file = clone_sessions(p.path()).join("agent-ann.json");
        let before = fs::read(&file).unwrap();
        let out = run(&e, p.path(), &["cc", "-a", "-r", &s, "--name", "agent-ann"]);
        assert_eq!(name(&out), "agent-ann");
        assert!(started(p.path()));
        assert_eq!(
            before,
            fs::read(&file).unwrap(),
            "the entry is not rewritten"
        );
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        let lines: Vec<&str> = stderr.lines().collect();
        assert_eq!(lines.len(), 1, "{stderr}");
        assert!(lines[0].starts_with("moai: config folder "), "{stderr}");
    }

    /// AC-5 (REQ-11): a new name that another entry of this clone already holds — live or
    /// ended — refuses the rename; both entries are left as they were.
    #[test]
    fn ac5_a_name_another_entry_holds_refuses_the_rename() {
        let e = env();
        let p = project();
        let s = sid(1);
        lane_entry(p.path(), "agent-ann", &s);
        lane_entry(p.path(), "agent-bob", &sid(2));
        let err = refused(&run(
            &e,
            p.path(),
            &["cc", "-a", "-r", &s, "--name", "agent-bob"],
        ));
        assert!(err.contains("conflict in session registry"), "{err}");
        assert!(err.contains("agent-bob"), "{err}");
        assert!(!started(p.path()));
        let ann = entry_of(p.path(), "agent-ann");
        assert_eq!(ann["name"], "agent-ann", "{ann}");
        assert_eq!(ann["session"], s, "{ann}");
        let bob = entry_of(p.path(), "agent-bob");
        assert_eq!(bob["name"], "agent-bob", "{bob}");
        assert_eq!(bob["session"], sid(2), "{bob}");
    }
}

// ---- a lane the host stopped ----
// SPEC-20261214-lane-evict-detect AC-1 to AC-5 (REQ-1 to REQ-9): `--lane-check` on a lane answer
// carries `host_session`, whether the host's own session folder (`<config folder>/sessions`)
// lists a running process of the session the entry records. Every case runs in a temporary git
// project with a temporary HOME and temporary configuration folders; the processes are children
// of the test (`sleep`), never a session of this machine.
mod host_session {
    use super::*;
    use std::process::{Child, Stdio};

    /// A well-formed host session id for `n`.
    fn sid(n: u64) -> String {
        format!("{n:08x}-0000-4000-8000-{n:012x}")
    }

    /// Runs `session-register` with the caller's configuration folder, and the session id when
    /// there is one.
    fn run_in(
        f: &Fixture,
        args: &[&str],
        config_dir: &Path,
        session: Option<&str>,
    ) -> (Output, Value) {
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
        if let Some(session) = session {
            cmd.env("CLAUDE_CODE_SESSION_ID", session);
        }
        let out = cmd.output().unwrap();
        let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        (out, v)
    }

    /// A configuration folder of the fixture whose `sessions` folder exists.
    fn config(f: &Fixture, tag: &str) -> PathBuf {
        let dir = f._root.path().join(tag);
        fs::create_dir_all(dir.join("sessions")).unwrap();
        dir
    }

    /// Registers `name` as a lane of `session`, recorded from `config_dir`.
    fn register(f: &Fixture, name: &str, config_dir: &Path, session: &str) {
        let (out, v) = run_in(
            f,
            &["--name", name, "--mode", "agent", f.repo.to_str().unwrap()],
            config_dir,
            Some(session),
        );
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(v["ok"], true, "{v}");
    }

    /// A child process that runs until it is killed.
    fn sleeper() -> Child {
        Command::new("sleep")
            .arg("600")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// The start of process `pid` as the host session record keeps it: `ps -o lstart=` in UTC.
    fn start_of(pid: u32) -> String {
        let out = Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "lstart="])
            .env("LC_ALL", "C")
            .env("TZ", "UTC")
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// Writes the host record `<pid>.json` of `session` into `config_dir/sessions`.
    fn record(config_dir: &Path, session: &str, pid: u32, start: &str) {
        let body = serde_json::json!({"sessionId": session, "pid": pid, "procStart": start});
        fs::write(
            config_dir.join("sessions").join(format!("{pid}.json")),
            serde_json::to_vec(&body).unwrap(),
        )
        .unwrap();
    }

    fn lane_check(f: &Fixture, name: &str, config_dir: &Path) -> (Output, Value) {
        let (out, v) = run_in(f, &["--lane-check", name], config_dir, None);
        assert!(out.status.success(), "{}", text(&out));
        (out, v["result"].clone())
    }

    /// AC-1 (REQ-1, REQ-3, REQ-8): a lane whose recorded session has a running process in the
    /// host session folder answers `listed`, with no hint and the earlier fields.
    #[test]
    fn host_session_listed() {
        let f = Fixture::new("demo");
        let cfg = config(&f, "cfg");
        let mut child = sleeper();
        record(&cfg, &sid(1), child.id(), &start_of(child.id()));
        register(&f, "agent-ben", &cfg, &sid(1));
        let (out, said) = lane_check(&f, "agent-ben", &cfg);
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(said["status"], "lane", "{said}");
        assert_eq!(said["basis"], "registry_lease", "{said}");
        assert_eq!(said["host_session"], "listed", "{said}");
        assert!(said.get("hint").is_none(), "{said}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!stderr.contains("프로세스가 없어요"), "stderr: {stderr}");
    }

    /// AC-2 (REQ-4, REQ-6, REQ-7): a lane whose session no record names, and one whose only record
    /// belongs to an exited process, answer `absent` with the hint that names the lane, and the
    /// hint line reaches standard error.
    #[test]
    fn host_session_absent() {
        let f = Fixture::new("demo");
        let cfg = config(&f, "cfg");
        // Another session keeps the folder non-empty: the host is there, this lane is not.
        let mut other = sleeper();
        record(&cfg, &sid(9), other.id(), &start_of(other.id()));
        register(&f, "agent-ben", &cfg, &sid(1));
        let (out, said) = lane_check(&f, "agent-ben", &cfg);
        assert_eq!(said["status"], "lane", "{said}");
        assert_eq!(said["host_session"], "absent", "{said}");
        let hint = said["hint"].as_str().unwrap_or_default();
        assert!(
            hint.contains("agent-ben") && hint.contains("입력"),
            "{said}"
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(hint), "stderr: {stderr}");

        // A record of an exited process is no process.
        let mut gone = sleeper();
        let start = start_of(gone.id());
        record(&cfg, &sid(2), gone.id(), &start);
        gone.kill().unwrap();
        gone.wait().unwrap();
        register(&f, "agent-cara", &cfg, &sid(2));
        let (_, said) = lane_check(&f, "agent-cara", &cfg);
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!(said["host_session"], "absent", "{said}");
        assert!(said["hint"].is_string(), "{said}");
    }

    /// AC-3 (REQ-5): no folder, an empty folder, an entry without a session id each answer
    /// `unknown` and never `absent`; so does a session folder that cannot be read.
    #[test]
    fn host_session_unknown() {
        let f = Fixture::new("demo");
        // No `sessions` folder at all.
        let bare = f._root.path().join("bare");
        fs::create_dir_all(&bare).unwrap();
        register(&f, "agent-ben", &bare, &sid(1));
        let (out, said) = lane_check(&f, "agent-ben", &bare);
        assert_eq!(said["host_session"], "unknown", "{said}");
        assert!(said.get("hint").is_none() && !text(&out).contains("프로세스가 없어요"));
        // A `sessions` folder with no record.
        let empty = config(&f, "empty");
        register(&f, "agent-cara", &empty, &sid(2));
        let (_, said) = lane_check(&f, "agent-cara", &empty);
        assert_eq!(said["host_session"], "unknown", "{said}");
        // A `sessions` folder that cannot be read is no proof that the lane is gone.
        let locked = config(&f, "locked");
        let mut holder = sleeper();
        record(&locked, &sid(9), holder.id(), &start_of(holder.id()));
        register(&f, "agent-fay", &locked, &sid(4));
        let folder = locked.join("sessions");
        let open_mode = fs::metadata(&folder).unwrap().permissions();
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o000)).unwrap();
        }
        let (_, said) = lane_check(&f, "agent-fay", &locked);
        fs::set_permissions(&folder, open_mode).unwrap();
        holder.kill().unwrap();
        holder.wait().unwrap();
        assert_eq!(said["host_session"], "unknown", "{said}");
        // An entry that records no session id.
        let cfg = config(&f, "cfg");
        let mut other = sleeper();
        record(&cfg, &sid(9), other.id(), &start_of(other.id()));
        let (out, _) = run_in(
            &f,
            &[
                "--name",
                "agent-dana",
                "--mode",
                "agent",
                f.repo.to_str().unwrap(),
            ],
            &cfg,
            None,
        );
        assert!(out.status.success(), "{}", text(&out));
        let (_, said) = lane_check(&f, "agent-dana", &cfg);
        assert_eq!(said["status"], "lane", "{said}");
        assert_eq!(said["host_session"], "unknown", "{said}");
        // A record that names the session but has no start to compare: the process runs, so it is
        // listed; a record of a pid that does not run is absent only because the other session
        // is there.
        record(&cfg, &sid(3), other.id(), "");
        register(&f, "agent-eli", &cfg, &sid(3));
        let (_, said) = lane_check(&f, "agent-eli", &cfg);
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!(said["host_session"], "listed", "{said}");
    }

    /// AC-4 (REQ-2): an entry recorded from another configuration folder than the caller's is read
    /// in its own folder, so the caller's folder does not make a live lane `absent`.
    #[test]
    fn host_session_reads_the_recorded_folder() {
        let f = Fixture::new("demo");
        let mine = config(&f, "mine");
        let theirs = config(&f, "theirs");
        let mut child = sleeper();
        record(&theirs, &sid(1), child.id(), &start_of(child.id()));
        // The caller's folder has another session, so it is no empty folder.
        let mut other = sleeper();
        record(&mine, &sid(9), other.id(), &start_of(other.id()));
        register(&f, "agent-ben", &theirs, &sid(1));
        let (_, said) = lane_check(&f, "agent-ben", &mine);
        child.kill().unwrap();
        child.wait().unwrap();
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!(said["status"], "lane", "{said}");
        assert_eq!(said["host_session"], "listed", "{said}");
        assert!(said["config_dir_mismatch"].is_object(), "{said}");
    }

    /// AC-5 (REQ-9): the check changes no byte of the registry folder or of the host folder.
    #[test]
    fn host_session_check_writes_nothing() {
        let f = Fixture::new("demo");
        let cfg = config(&f, "cfg");
        let mut other = sleeper();
        record(&cfg, &sid(9), other.id(), &start_of(other.id()));
        register(&f, "agent-ben", &cfg, &sid(1));
        let before = (snapshot(&f.sessions()), snapshot(&cfg.join("sessions")));
        lane_check(&f, "agent-ben", &cfg);
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!(
            before,
            (snapshot(&f.sessions()), snapshot(&cfg.join("sessions")))
        );
    }

    /// The ticks of process `pid` as the host writes them on Linux: field 22 of its `stat`.
    #[cfg(target_os = "linux")]
    fn ticks_of(pid: u32) -> String {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
        let after = stat.rsplit_once(')').unwrap().1;
        after.split_whitespace().nth(19).unwrap().to_string()
    }

    /// SPEC-20261221-host-procstart-forms AC-8 (REQ-1): a record whose `procStart` is the ticks
    /// of a running process lists the lane, with no hint. Linux only: it reads a real `/proc`.
    #[cfg(target_os = "linux")]
    #[test]
    fn host_session_listed_with_a_numeric_start() {
        let f = Fixture::new("demo");
        let cfg = config(&f, "cfg");
        let mut child = sleeper();
        record(&cfg, &sid(1), child.id(), &ticks_of(child.id()));
        register(&f, "agent-ben", &cfg, &sid(1));
        let (_, said) = lane_check(&f, "agent-ben", &cfg);
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(said["host_session"], "listed", "{said}");
        assert!(said.get("hint").is_none(), "{said}");
    }

    /// AC-9 (REQ-3): off Linux there is no `/proc` to compare the ticks with, so a record of
    /// ticks for a running process is `unknown`, never `absent`.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn host_session_numeric_start_is_never_absent_off_linux() {
        let f = Fixture::new("demo");
        let cfg = config(&f, "cfg");
        let mut child = sleeper();
        let mut other = sleeper();
        record(&cfg, &sid(9), other.id(), &start_of(other.id()));
        record(&cfg, &sid(1), child.id(), "27455721");
        register(&f, "agent-ben", &cfg, &sid(1));
        let (_, said) = lane_check(&f, "agent-ben", &cfg);
        child.kill().unwrap();
        child.wait().unwrap();
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!(said["host_session"], "unknown", "{said}");
        assert!(said.get("hint").is_none(), "{said}");
    }

    /// `--lane-check` with `dir` in front of the `PATH`, so a stand-in `ps` answers.
    fn lane_check_with_ps_dir(f: &Fixture, name: &str, config_dir: &Path, dir: &Path) -> Value {
        let path = format!("{}:{}", dir.display(), common::git::path_env());
        let out = Command::new(common::MOAI_BIN)
            .args(["session-register", "--lane-check", name])
            .current_dir(&f.repo)
            .clean_env()
            .env("HOME", &f.home)
            .env("PATH", path)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("MOAI_ACCOUNT_HOME", &f.home)
            .env("CLAUDE_CONFIG_DIR", config_dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out));
        serde_json::from_slice::<Value>(&out.stdout).unwrap()["result"].clone()
    }

    /// AC-15 (REQ-5): a `ps` that fails, and one that succeeds with no output, leave the lane
    /// `unknown`; the probe never takes either for an exited process.
    #[test]
    fn host_session_unknown_when_ps_fails() {
        use std::os::unix::fs::PermissionsExt as _;
        let f = Fixture::new("demo");
        let cfg = config(&f, "cfg");
        let mut child = sleeper();
        record(&cfg, &sid(1), child.id(), &start_of(child.id()));
        register(&f, "agent-ben", &cfg, &sid(1));
        let mut states = Vec::new();
        for (tag, script) in [
            ("fails", "#!/bin/sh\nexit 2\n"),
            ("silent", "#!/bin/sh\nexit 0\n"),
        ] {
            let dir = f._root.path().join(format!("ps-{tag}"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("ps"), script).unwrap();
            fs::set_permissions(dir.join("ps"), fs::Permissions::from_mode(0o755)).unwrap();
            states.push(lane_check_with_ps_dir(&f, "agent-ben", &cfg, &dir));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        for said in &states {
            assert_eq!(said["host_session"], "unknown", "{said}");
            assert!(said.get("hint").is_none(), "{said}");
        }
    }

    /// Writes a project profile with `user_chat` set, or none when `chat` is `None`.
    fn set_chat(f: &Fixture, chat: Option<&str>) {
        moai_cli::launcher_init::prepare(&f.repo, "claude", false).unwrap();
        let file = moai_cli::state_root::path(&f.repo, "project.yaml");
        let mut v: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        v["language"] = match chat {
            Some(code) => serde_json::json!({ "user_chat": code }),
            None => serde_json::json!({}),
        };
        fs::write(&file, serde_json::to_vec(&v).unwrap()).unwrap();
    }

    /// The `hint` of an `absent` lane `agent-ben` in a fixture whose folder holds another record.
    fn absent_hint(f: &Fixture) -> String {
        let cfg = config(f, "cfg");
        let mut other = sleeper();
        record(&cfg, &sid(9), other.id(), &start_of(other.id()));
        register(f, "agent-ben", &cfg, &sid(1));
        let (out, said) = lane_check(f, "agent-ben", &cfg);
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!(said["host_session"], "absent", "{said}");
        let hint = said["hint"].as_str().unwrap_or_default().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(&hint), "stderr: {stderr}");
        hint
    }

    /// AC-13 (REQ-11, REQ-12): the hint follows the project's `language.user_chat`: English for
    /// `en`, the Korean sentence for `ko` and for a project with no profile or no `user_chat`.
    #[test]
    fn lane_check_hint_follows_the_project_language() {
        let is_hangul = |c: char| ('\u{ac00}'..='\u{d7a3}').contains(&c);
        let en = Fixture::new("demo");
        set_chat(&en, Some("en"));
        let hint = absent_hint(&en);
        assert!(hint.contains("agent-ben"), "{hint}");
        assert!(!hint.chars().any(is_hangul), "{hint}");
        let ko = Fixture::new("demo");
        set_chat(&ko, Some("ko"));
        let hint = absent_hint(&ko);
        assert!(
            hint.contains("agent-ben") && hint.contains("입력"),
            "{hint}"
        );
        let none = Fixture::new("demo");
        set_chat(&none, None);
        let hint = absent_hint(&none);
        assert!(
            hint.contains("agent-ben") && hint.contains("입력"),
            "{hint}"
        );
    }

    // ---- `--continue` over a host session (SPEC-20261221-host-procstart-forms AC-11) ----

    /// The `procStart` of ticks for a running `pid`: field 22 of its `/proc` stat on Linux, and a
    /// made-up number where there is no `/proc` (the probe answers `unknown` for it there).
    fn ticks_start_of(pid: u32) -> String {
        match fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(stat) => stat
                .rsplit_once(')')
                .unwrap()
                .1
                .split_whitespace()
                .nth(19)
                .unwrap()
                .to_string(),
            Err(_) => "27455721".to_string(),
        }
    }

    /// A linked worktree of the fixture's repository on its own branch; the repository gets its
    /// first commit on the way.
    fn linked_worktree(f: &Fixture, name: &str) -> PathBuf {
        let git = |args: &[&str]| {
            let mut all = vec![
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ];
            all.extend_from_slice(args);
            common::git::git(&f.repo, &all)
        };
        if !common::git::git_raw(&f.repo, &["rev-parse", "--verify", "-q", "HEAD"]).success {
            git(&["commit", "-q", "--allow-empty", "-m", "base"]);
        }
        let wt = f.repo.parent().unwrap().join(name);
        git(&["worktree", "add", "-q", "-b", name, wt.to_str().unwrap()]);
        fs::canonicalize(wt).unwrap()
    }

    /// `session-register` run in `cwd` as the host session `session`, over `config_dir`.
    fn run_at(f: &Fixture, cwd: &Path, args: &[&str], config_dir: &Path, session: &str) -> Output {
        Command::new(common::MOAI_BIN)
            .arg("session-register")
            .args(args)
            .current_dir(cwd)
            .clean_env()
            .env("HOME", &f.home)
            .env("PATH", common::git::path_env())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("MOAI_ACCOUNT_HOME", &f.home)
            .env("CLAUDE_CONFIG_DIR", config_dir)
            .env("CLAUDE_CODE_SESSION_ID", session)
            .output()
            .unwrap()
    }

    /// The registry files of the clone, as `(name, bytes)` sorted by name.
    fn registry_files(f: &Fixture) -> BTreeMap<String, Vec<u8>> {
        snapshot(&moai_cli::clone_root::path(&f.repo.join(".git")).join("sessions"))
    }

    /// A lane `name` of `session` registered from the worktree `wt`.
    fn register_from(f: &Fixture, wt: &Path, name: &str, config_dir: &Path, session: &str) {
        let repo = f.repo.to_str().unwrap();
        let out = run_at(
            f,
            wt,
            &[repo, "--name", name, "--mode", "agent"],
            config_dir,
            session,
        );
        assert!(out.status.success(), "{}", text(&out));
    }

    /// AC-11 (REQ-16): a live lane whose recorded host session has a ticks `procStart` and a
    /// running process is not taken over from another worktree, and the registry files stay as
    /// they are.
    #[test]
    fn continue_refuses_a_live_numeric_start_lane_from_another_worktree() {
        let f = Fixture::new("demo");
        let cfg = config(&f, "cfg");
        let wt_a = linked_worktree(&f, "lane-a");
        let wt_b = linked_worktree(&f, "lane-b");
        let mut child = sleeper();
        record(&cfg, &sid(21), child.id(), &ticks_start_of(child.id()));
        register_from(&f, &wt_a, "agent-num", &cfg, &sid(21));
        let before = registry_files(&f);
        let repo = f.repo.to_str().unwrap();
        let out = run_at(
            &f,
            &wt_b,
            &[repo, "--name", "agent-num", "--continue"],
            &cfg,
            &sid(31),
        );
        child.kill().unwrap();
        child.wait().unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        assert_eq!(out.status.code(), Some(1), "{v}");
        assert_eq!(v["ok"], false, "{v}");
        let message = v["error"]["message"].as_str().unwrap_or_default();
        assert!(message.contains("records another worktree"), "{message}");
        assert_eq!(registry_files(&f), before, "a refusal writes nothing");
    }

    /// AC-11 (REQ-6): a lane whose recorded host session has a date `procStart` of a process that
    /// has exited is still taken over from another worktree.
    #[test]
    fn continue_takes_a_lane_whose_dated_process_has_exited() {
        let f = Fixture::new("demo");
        let cfg = config(&f, "cfg");
        let wt_a = linked_worktree(&f, "lane-a");
        let wt_b = linked_worktree(&f, "lane-b");
        let mut gone = sleeper();
        record(&cfg, &sid(22), gone.id(), &start_of(gone.id()));
        gone.kill().unwrap();
        gone.wait().unwrap();
        register_from(&f, &wt_a, "agent-dated", &cfg, &sid(22));
        let repo = f.repo.to_str().unwrap();
        let out = run_at(
            &f,
            &wt_b,
            &[repo, "--name", "agent-dated", "--continue"],
            &cfg,
            &sid(32),
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        assert_eq!(out.status.code(), Some(0), "{v}");
        assert_eq!(v["result"]["status"], "continued", "{v}");
        let entry_file = moai_cli::lane_registry::entry_file(
            &moai_cli::clone_root::path(&f.repo.join(".git")).join("sessions"),
            "agent-dated",
        )
        .unwrap()
        .unwrap();
        let entry: Value = serde_json::from_slice(&fs::read(entry_file).unwrap()).unwrap();
        assert_eq!(
            entry["previous_sessions"],
            serde_json::json!([sid(22)]),
            "{entry}"
        );
    }
}
