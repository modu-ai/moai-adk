//! #2592 S-C: `moai-cli session-register` on synthetic repositories in a temporary folder with
//! a temporary HOME only. No real registry of this machine is read or written.
#![cfg(unix)]
mod common;

use serde_json::{json, Value};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = crate::common::MOAI_BIN;
const T0: &str = "2026-11-13T10:00:00Z";

fn git(dir: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    all.extend_from_slice(args);
    common::git::git(dir, &all)
}

struct Fixture {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(dir.path()).unwrap();
        let repo = base.join("repo");
        let home = base.join("home");
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(&home).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "base"]);
        Fixture {
            _dir: dir,
            repo,
            home,
        }
    }
    fn sessions(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.repo.join(".git")).join("sessions")
    }
    /// The entry file of the lane `name`, in either file form (named by the lane or by the host
    /// session that registered it, SPEC-20261125-session-registry-session-key). Where no readable
    /// entry holds the name — a file about to be written, one that is broken or linked, or one
    /// that was removed — it is the name-keyed path `<name>.json`.
    fn entry(&self, name: &str) -> PathBuf {
        moai_cli::lane_registry::entry_file(&self.sessions(), name)
            .ok()
            .flatten()
            .unwrap_or_else(|| self.sessions().join(format!("{name}.json")))
    }
}

/// The one place that builds a command for the binary under test: a temporary HOME and no git
/// configuration of the machine (SPEC REQ-1).
fn registrar(fx: &Fixture) -> Command {
    let mut c = Command::new(BIN);
    c.env("HOME", &fx.home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        // The registrar records a `session` key from this variable; a lane shell sets it, and
        // the tests expect the entry without it.
        .env_remove("CLAUDE_CODE_SESSION_ID");
    c
}

/// REQ-1, REQ-2: a child of these tests never inherits the session id of the shell that runs
/// them. The command says it by name: the variable is removed, not left to the environment.
#[test]
fn session_registry_children_do_not_inherit_the_shell_session_id() {
    let fx = Fixture::new();
    let cmd = registrar(&fx);
    let removed = cmd
        .get_envs()
        .any(|(k, v)| k == "CLAUDE_CODE_SESSION_ID" && v.is_none());
    assert!(
        removed,
        "the command leaves CLAUDE_CODE_SESSION_ID to the shell"
    );
}

/// SPEC-20261122-test-defects-session-reclaim AC-5 (REQ-2): every command of this file is built
/// in `registrar`, so the variable it removes is removed for every child; a command built
/// anywhere else fails here with its line.
#[test]
fn every_child_is_built_by_the_one_helper() {
    let text = include_str!("session_registry_cli.rs");
    // Split so this line is not a match of its own.
    let needle = concat!("Command", "::new(");
    let at: Vec<usize> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| l.contains(needle))
        .map(|(i, _)| i + 1)
        .collect();
    let helper = text
        .lines()
        .position(|l| l.starts_with("fn registrar("))
        .expect("the registrar helper")
        + 1;
    assert_eq!(
        at,
        vec![helper + 1],
        "commands are built at lines {at:?}; only registrar (line {helper}) may build one"
    );
}

fn run_in(fx: &Fixture, cwd: &Path, args: &[&str]) -> Output {
    registrar(fx)
        .arg("session-register")
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

fn run(fx: &Fixture, args: &[&str]) -> Output {
    let repo = fx.repo.to_str().unwrap().to_string();
    let mut all = vec![repo.as_str()];
    all.extend_from_slice(args);
    run_in(fx, &fx.repo, &all)
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "envelope on stdout; stderr {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn ok(out: &Output) -> Value {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["operation"], "session.register");
    v["result"].clone()
}

/// The error kind of a refused call, which also must exit 1.
fn refused(out: &Output) -> (String, String) {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(1), "{v}");
    assert_eq!(v["ok"], false, "{v}");
    (
        v["error"]["kind"].as_str().unwrap_or_default().to_string(),
        v["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    )
}

#[test]
fn a_name_is_registered_once_and_refused_to_another_instance() {
    let fx = Fixture::new();
    let first = ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    assert_eq!(first["status"], "registered");
    assert_eq!(first["previous"], "none");
    // The default lease is four hours (#3015 C3).
    assert_eq!(first["lease_until"], "2026-11-13T14:00:00Z");
    let instance = first["instance"].as_str().unwrap().to_string();
    assert_eq!(instance.len(), 32);
    let stored: Value = serde_json::from_slice(&fs::read(fx.entry("agent-8")).unwrap()).unwrap();
    assert_eq!(stored["instance"], instance.as_str());
    let before = fs::read(fx.entry("agent-8")).unwrap();

    // A second session under the same name, without the instance, is refused and writes nothing.
    let (kind, message) = refused(&run(&fx, &["--name", "agent-8", "--now", T0]));
    assert_eq!(kind, "conflict");
    assert!(message.contains("until 2026-11-13T14:00:00Z"), "{message}");
    assert!(
        !message.contains(&instance),
        "the holder's instance is not shown"
    );
    assert_eq!(fs::read(fx.entry("agent-8")).unwrap(), before);

    // Another made-up instance is refused the same way.
    let other = "0".repeat(32);
    let (kind, _) = refused(&run(
        &fx,
        &["--name", "agent-8", "--instance", &other, "--now", T0],
    ));
    assert_eq!(kind, "conflict");

    // Another name is independent.
    assert_eq!(
        ok(&run(&fx, &["--name", "agent-9", "--now", T0]))["status"],
        "registered"
    );
}

#[test]
fn the_holder_renews_with_its_instance() {
    let fx = Fixture::new();
    let first = ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let instance = first["instance"].as_str().unwrap();
    let renewed = ok(&run(
        &fx,
        &[
            "--name",
            "agent-8",
            "--instance",
            instance,
            "--now",
            "2026-11-13T10:30:00Z",
        ],
    ));
    assert_eq!(renewed["status"], "renewed");
    assert_eq!(renewed["previous"], "same_instance");
    assert_eq!(renewed["instance"], instance);
    assert_eq!(renewed["lease_until"], "2026-11-13T14:30:00Z");
}

/// Boundary: one second before the lease ends the name is still held; at the end it is free.
#[test]
fn a_lease_holds_until_its_end_second() {
    let fx = Fixture::new();
    ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let (kind, _) = refused(&run(
        &fx,
        &["--name", "agent-8", "--now", "2026-11-13T13:59:59Z"],
    ));
    assert_eq!(kind, "conflict");
    let taken = ok(&run(
        &fx,
        &["--name", "agent-8", "--now", "2026-11-13T14:00:00Z"],
    ));
    assert_eq!(taken["status"], "registered");
    assert_eq!(taken["previous"], "expired");
}

/// #3015 C3: `--show` without PROJECT reads the clone of the current folder (the primary
/// checkout or a worktree) and writes nothing; every other mode still needs PROJECT.
#[test]
fn show_without_a_project_reads_the_clone_of_the_current_folder() {
    let fx = Fixture::new();
    let first = ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let wt = fx.repo.join(".moai-cli/worktrees/lane");
    git(
        &fx.repo,
        &["worktree", "add", "-q", "--detach", wt.to_str().unwrap()],
    );
    for cwd in [&fx.repo, &wt] {
        let shown = ok(&run_in(
            &fx,
            cwd,
            &["--show", "--name", "agent-8", "--now", T0],
        ));
        assert_eq!(shown["status"], "held", "{}", cwd.display());
        assert_eq!(shown["instance"], first["instance"]);
        assert_eq!(shown["lease_until"], "2026-11-13T14:00:00Z");
        let free = ok(&run_in(
            &fx,
            cwd,
            &["--show", "--name", "agent-9", "--now", T0],
        ));
        assert_eq!(free["status"], "free");
    }
    assert!(!fx.entry("agent-9").exists(), "--show writes nothing");
    assert!(!moai_cli::state_root::path(&wt, "sessions").exists());
    // A folder that is no clone is refused, not read as "free".
    let plain = fx.home.join("plain");
    fs::create_dir_all(&plain).unwrap();
    let out = run_in(&fx, &plain, &["--show", "--name", "agent-8", "--now", T0]);
    assert_ne!(out.status.code(), Some(0), "{}", envelope(&out));
    assert_eq!(envelope(&out)["ok"], false);
    // A PROJECT that is given wins over the current folder: from a folder that is no clone,
    // `--show PROJECT` still reads that project's registry.
    let repo = fx.repo.to_str().unwrap();
    let named = ok(&run_in(
        &fx,
        &plain,
        &[repo, "--show", "--name", "agent-8", "--now", T0],
    ));
    assert_eq!(named["status"], "held");
    assert_eq!(named["instance"], first["instance"]);
    // Registering and releasing still name the project.
    for args in [
        vec!["--name", "agent-8", "--now", T0],
        vec![
            "--name",
            "agent-8",
            "--instance",
            &"a".repeat(32),
            "--release",
            "--now",
            T0,
        ],
    ] {
        let out = run_in(&fx, &fx.repo, &args);
        assert_ne!(out.status.code(), Some(0), "{args:?}");
        let v = envelope(&out);
        assert_eq!(v["ok"], false, "{v}");
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap()
                .contains("PROJECT is required"),
            "{v}"
        );
    }
}

#[test]
fn every_worktree_of_the_clone_sees_one_registry() {
    let fx = Fixture::new();
    let wt = fx.repo.join(".moai-cli/worktrees/lane");
    git(
        &fx.repo,
        &["worktree", "add", "-q", "--detach", wt.to_str().unwrap()],
    );
    ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let (kind, _) = refused(&run_in(
        &fx,
        &wt,
        &[wt.to_str().unwrap(), "--name", "agent-8", "--now", T0],
    ));
    assert_eq!(kind, "conflict");
    assert!(!moai_cli::state_root::path(&wt, "sessions").exists());
}

#[test]
fn only_the_holder_releases_and_then_the_name_is_free() {
    let fx = Fixture::new();
    let first = ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let instance = first["instance"].as_str().unwrap();
    let other = "f".repeat(32);
    let (kind, _) = refused(&run(
        &fx,
        &[
            "--name",
            "agent-8",
            "--instance",
            &other,
            "--release",
            "--now",
            T0,
        ],
    ));
    assert_eq!(kind, "conflict");
    assert!(fx.entry("agent-8").exists());
    let released = ok(&run(
        &fx,
        &[
            "--name",
            "agent-8",
            "--instance",
            instance,
            "--release",
            "--now",
            T0,
        ],
    ));
    assert_eq!(released["status"], "released");
    assert!(!fx.entry("agent-8").exists());
    let again = ok(&run(
        &fx,
        &[
            "--name",
            "agent-8",
            "--instance",
            instance,
            "--release",
            "--now",
            T0,
        ],
    ));
    assert_eq!(again["status"], "already_free");
    assert_eq!(
        ok(&run(&fx, &["--name", "agent-8", "--now", T0]))["previous"],
        "none"
    );
}

/// Boundaries as literals: 59 refused / 60 accepted, 86400 accepted / 86401 refused.
#[test]
fn the_lease_is_bounded() {
    let fx = Fixture::new();
    for (secs, accepted) in [
        ("59", false),
        ("60", true),
        ("86400", true),
        ("86401", false),
    ] {
        let name = format!("lane-{secs}");
        let out = run(&fx, &["--name", &name, "--lease-secs", secs, "--now", T0]);
        if accepted {
            ok(&out);
        } else {
            assert_eq!(refused(&out).0, "invalid_input", "{secs}");
            assert!(!fx.entry(&name).exists(), "{secs}");
        }
    }
}

#[test]
fn unsafe_names_and_bad_instances_are_refused_before_any_write() {
    let fx = Fixture::new();
    for name in ["", ".hidden", "../x", "a/b", "a b", "x.json/.."] {
        let (kind, _) = refused(&run(&fx, &["--name", name, "--now", T0]));
        assert_eq!(kind, "invalid_input", "{name:?}");
    }
    let (kind, _) = refused(&run(
        &fx,
        &["--name", "agent-8", "--instance", "ABC", "--now", T0],
    ));
    assert_eq!(kind, "invalid_input");
    assert!(!fx.sessions().exists(), "nothing was created");
}

#[test]
fn a_symlinked_or_malformed_entry_is_refused_and_kept() {
    let fx = Fixture::new();
    fs::create_dir_all(fx.sessions()).unwrap();
    let target = fx.home.join("elsewhere.json");
    fs::write(&target, "keep").unwrap();
    std::os::unix::fs::symlink(&target, fx.entry("agent-8")).unwrap();
    let (kind, message) = refused(&run(&fx, &["--name", "agent-8", "--now", T0]));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("symlink"), "{message}");
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep");

    fs::write(fx.entry("agent-9"), "{not json").unwrap();
    let (kind, message) = refused(&run(&fx, &["--name", "agent-9", "--now", T0]));
    assert_eq!(kind, "invalid_input", "{message}");
    assert_eq!(
        fs::read_to_string(fx.entry("agent-9")).unwrap(),
        "{not json"
    );

    // An entry recorded for another name is not taken as this name's.
    fs::write(
        fx.entry("agent-7"),
        format!(
            r#"{{"schema_version":1,"name":"agent-6","instance":"{}","lease_until":1,"registered_at":0}}"#,
            "0".repeat(32)
        ),
    )
    .unwrap();
    assert_eq!(
        refused(&run(&fx, &["--name", "agent-7", "--now", T0])).0,
        "invalid_input"
    );
}

#[test]
fn outside_a_repository_it_is_refused() {
    let fx = Fixture::new();
    let plain = fx.home.join("plain");
    fs::create_dir_all(&plain).unwrap();
    let out = run_in(
        &fx,
        &plain,
        &[plain.to_str().unwrap(), "--name", "agent-8", "--now", T0],
    );
    refused(&out);
    assert!(!moai_cli::state_root::path(&plain, "").exists());
}

/// Eight concurrent registrations of one name, with the read-to-write window widened: exactly
/// one is registered, the other seven are conflicts.
#[test]
fn concurrent_registrations_admit_one() {
    let fx = Fixture::new();
    let repo = fx.repo.to_str().unwrap().to_string();
    let children: Vec<_> = (0..8)
        .map(|_| {
            registrar(&fx)
                .args(["session-register", &repo, "--name", "agent-8", "--now", T0])
                .current_dir(&fx.repo)
                .env("MOAI_TEST_SESSION_REGISTRY_HOLD_MS", "150")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let outs: Vec<Output> = children
        .into_iter()
        .map(|c| c.wait_with_output().unwrap())
        .collect();
    let wins = outs.iter().filter(|o| o.status.code() == Some(0)).count();
    let conflicts = outs
        .iter()
        .filter(|o| o.status.code() == Some(1) && envelope(o)["error"]["kind"] == "conflict")
        .count();
    assert_eq!((wins, conflicts), (1, 7));
}

/// A well-formed entry for `name` with `instance`, `lease_until` and `schema_version`, padded
/// with trailing spaces to exactly `len` bytes when `len` is given.
fn entry_text(
    name: &str,
    instance: &str,
    lease_until: i64,
    schema: u64,
    len: Option<usize>,
) -> String {
    let mut s = format!(
        r#"{{"schema_version":{schema},"name":"{name}","instance":"{instance}","lease_until":{lease_until},"registered_at":0}}"#
    );
    if let Some(n) = len {
        assert!(s.len() <= n);
        s.push_str(&" ".repeat(n - s.len()));
    }
    s
}

/// Audit B2 A1 (boundary): an entry of 4096 bytes is read; one of 4097 bytes is refused and
/// kept as it is.
#[test]
fn an_entry_over_four_kib_is_refused_and_kept() {
    let fx = Fixture::new();
    fs::create_dir_all(fx.sessions()).unwrap();
    let held = "1".repeat(32);
    fs::write(
        fx.entry("lane-a"),
        entry_text("lane-a", &held, 1, 1, Some(4096)),
    )
    .unwrap();
    assert_eq!(
        ok(&run(&fx, &["--name", "lane-a", "--now", T0]))["previous"],
        "expired",
        "4096 bytes are read"
    );
    let big = entry_text("lane-b", &held, 1, 1, Some(4097));
    fs::write(fx.entry("lane-b"), &big).unwrap();
    assert_eq!(
        refused(&run(&fx, &["--name", "lane-b", "--now", T0])).0,
        "invalid_input"
    );
    assert_eq!(fs::read_to_string(fx.entry("lane-b")).unwrap(), big);
}

/// Audit B2 A2: a registry folder that is a symlink is refused; nothing is written through it.
#[test]
fn a_symlinked_registry_folder_is_refused_and_its_target_untouched() {
    let fx = Fixture::new();
    let elsewhere = fx.home.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::create_dir_all(fx.sessions().parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, fx.sessions()).unwrap();
    let (kind, message) = refused(&run(&fx, &["--name", "agent-8", "--now", T0]));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("symlink"), "{message}");
    assert_eq!(
        fs::read_dir(&elsewhere).unwrap().count(),
        0,
        "nothing written there"
    );
}

/// #2912 audit I2: `--show` refuses a symlinked registry folder even when the folder it points
/// to holds a valid live entry; the holder there is never reported.
#[test]
fn show_refuses_a_symlinked_registry_folder() {
    let fx = Fixture::new();
    ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let elsewhere = fx.home.join("elsewhere");
    fs::rename(fx.sessions(), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, fx.sessions()).unwrap();
    let (kind, message) = refused(&run(&fx, &["--show", "--name", "agent-8", "--now", T0]));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("symlink"), "{message}");
}

/// Audit B2 A3: a `registry.lock` that is a symlink is refused; its target is not opened for
/// writing and no entry is written.
#[test]
fn a_symlinked_lock_is_refused_and_its_target_untouched() {
    let fx = Fixture::new();
    fs::create_dir_all(fx.sessions()).unwrap();
    let target = fx.home.join("lock-target");
    fs::write(&target, "keep").unwrap();
    std::os::unix::fs::symlink(&target, fx.sessions().join("registry.lock")).unwrap();
    let (kind, message) = refused(&run(&fx, &["--name", "agent-8", "--now", T0]));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("symlink"), "{message}");
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
    assert!(!fx.entry("agent-8").exists());
}

/// Audit B2 A5 and A9: an entry whose `instance` is not 32 lowercase hex, or whose
/// `schema_version` is not 1, is refused and kept.
#[test]
fn an_entry_with_a_bad_instance_or_schema_is_refused_and_kept() {
    let fx = Fixture::new();
    fs::create_dir_all(fx.sessions()).unwrap();
    let cases = [
        ("lane-i", entry_text("lane-i", &"Z".repeat(32), 1, 1, None)),
        ("lane-s", entry_text("lane-s", &"1".repeat(32), 1, 2, None)),
    ];
    for (name, text) in &cases {
        fs::write(fx.entry(name), text).unwrap();
        assert_eq!(
            refused(&run(&fx, &["--name", name, "--now", T0])).0,
            "invalid_input",
            "{name}"
        );
        assert_eq!(&fs::read_to_string(fx.entry(name)).unwrap(), text, "{name}");
    }
}

/// Audit B2 A7 (boundary): another instance's release is a conflict one second before the
/// lease ends and `already_free` at the end second.
#[test]
fn a_release_sees_the_lease_end_second_as_free() {
    let fx = Fixture::new();
    ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let other = "e".repeat(32);
    let release_at = |now: &str| {
        run(
            &fx,
            &[
                "--name",
                "agent-8",
                "--instance",
                &other,
                "--release",
                "--now",
                now,
            ],
        )
    };
    assert_eq!(refused(&release_at("2026-11-13T13:59:59Z")).0, "conflict");
    assert!(fx.entry("agent-8").exists());
    assert_eq!(
        ok(&release_at("2026-11-13T14:00:00Z"))["status"],
        "already_free"
    );
}

/// #2902 O3a: `--show` reports the live holder (or `free`) and writes nothing, not even the
/// registry folder or its lock.
#[test]
fn show_reports_the_holder_and_writes_nothing() {
    let fx = Fixture::new();
    let free = ok(&run(&fx, &["--show", "--name", "agent-8", "--now", T0]));
    assert_eq!(free, json!({"status": "free", "name": "agent-8"}));
    assert!(!fx.sessions().exists(), "show creates no registry folder");

    let first = ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let before = fs::read(fx.entry("agent-8")).unwrap();
    let held = ok(&run(&fx, &["--show", "--name", "agent-8", "--now", T0]));
    assert_eq!(
        held,
        json!({
            "status": "held",
            "name": "agent-8",
            "instance": first["instance"],
            "lease_until": "2026-11-13T14:00:00Z",
        })
    );
    assert_eq!(fs::read(fx.entry("agent-8")).unwrap(), before);
    // At the lease end second the name is free again, as for a registration.
    let ended = ok(&run(
        &fx,
        &[
            "--show",
            "--name",
            "agent-8",
            "--now",
            "2026-11-13T14:00:00Z",
        ],
    ));
    assert_eq!(ended["status"], "free");
    assert!(fx.entry("agent-8").exists(), "show removes nothing");
    // `--show` takes no instance and does not combine with a release.
    let zeros = "0".repeat(32);
    for extra in [
        vec!["--instance", zeros.as_str()],
        vec!["--release", "--instance", zeros.as_str()],
    ] {
        let mut args = vec!["--show", "--name", "agent-8", "--now", T0];
        args.extend_from_slice(&extra);
        assert_eq!(run(&fx, &args).status.code(), Some(2), "{args:?}");
    }
    let (kind, _) = refused(&run(&fx, &["--show", "--name", "../x", "--now", T0]));
    assert_eq!(kind, "invalid_input");
}

fn release_by_leader(fx: &Fixture, instance: &str, now: &str) -> Output {
    run(
        fx,
        &[
            "--release",
            "--by",
            "leader",
            "--name",
            "agent-8",
            "--instance",
            instance,
            "--now",
            now,
        ],
    )
}

/// #2902 O3a: the leader releases the instance it read with `--show`; the release is still
/// compare-and-delete, so a name registered again since then is a conflict and is kept.
#[test]
fn the_leader_releases_the_instance_it_saw() {
    let fx = Fixture::new();
    ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let seen = ok(&run(&fx, &["--show", "--name", "agent-8", "--now", T0]));
    let seen = seen["instance"].as_str().unwrap().to_string();
    let released = ok(&release_by_leader(&fx, &seen, T0));
    assert_eq!(
        released,
        json!({"status": "released", "name": "agent-8", "released_by": "leader"})
    );
    assert!(!fx.entry("agent-8").exists());

    // The leader reads the holder, then the lane's lease ends and it registers again.
    let stale = ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let stale = stale["instance"].as_str().unwrap().to_string();
    let later = "2026-11-13T14:00:00Z";
    let fresh = ok(&run(&fx, &["--name", "agent-8", "--now", later]));
    assert_eq!(fresh["previous"], "expired");
    let fresh = fresh["instance"].as_str().unwrap().to_string();
    assert_ne!(fresh, stale);
    let before = fs::read(fx.entry("agent-8")).unwrap();
    let (kind, message) = refused(&release_by_leader(&fx, &stale, later));
    assert_eq!(kind, "conflict");
    assert!(!message.contains(&fresh), "{message}");
    assert_eq!(fs::read(fx.entry("agent-8")).unwrap(), before);

    // An ended lease, or no entry, is `already_free` and records no release.
    let ended = ok(&release_by_leader(&fx, &fresh, "2026-11-13T18:00:00Z"));
    assert_eq!(ended, json!({"status": "already_free", "name": "agent-8"}));
    let fx2 = Fixture::new();
    assert_eq!(
        ok(&release_by_leader(&fx2, &"0".repeat(32), T0)),
        json!({"status": "already_free", "name": "agent-8"})
    );
}

/// `--by` accepts only `leader`, and only with `--release`; a plain `--release` keeps its
/// output byte for byte.
#[test]
fn by_accepts_only_leader_and_plain_release_is_unchanged() {
    let fx = Fixture::new();
    let first = ok(&run(&fx, &["--name", "agent-8", "--now", T0]));
    let instance = first["instance"].as_str().unwrap();
    for by in ["other", "Leader", "lane", ""] {
        let out = run(
            &fx,
            &[
                "--release",
                "--by",
                by,
                "--name",
                "agent-8",
                "--instance",
                instance,
                "--now",
                T0,
            ],
        );
        assert_eq!(out.status.code(), Some(2), "--by {by:?}");
        assert_eq!(envelope(&out)["error"]["kind"], "usage");
    }
    let out = run(
        &fx,
        &[
            "--by",
            "leader",
            "--name",
            "agent-8",
            "--instance",
            instance,
            "--now",
            T0,
        ],
    );
    assert_eq!(out.status.code(), Some(2), "--by without --release");
    assert!(fx.entry("agent-8").exists());

    let out = run(
        &fx,
        &[
            "--release",
            "--name",
            "agent-8",
            "--instance",
            instance,
            "--now",
            T0,
        ],
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "{\"protocol_version\":1,\"operation\":\"session.register\",\"ok\":true,\"result\":{\"status\":\"released\",\"name\":\"agent-8\"}}\n"
    );
}

fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

/// #2928 S-2 (decision D1 = (A)): `--mode leader|agent` is stored in the entry only when it is
/// given, is written again on a same-instance renew, and `--show` prints it. A registration and
/// a `--show` without it keep their output and their entry key for key.
#[test]
fn register_mode_is_stored_and_renewed() {
    let fx = Fixture::new();
    let first = ok(&run(&fx, &["--name", "leader", "--now", T0]));
    assert_eq!(
        keys(&first),
        [
            "status",
            "previous",
            "name",
            "instance",
            "lease_until",
            "entry"
        ],
        "no --mode: the output is unchanged"
    );
    let stored: Value = serde_json::from_slice(&fs::read(fx.entry("leader")).unwrap()).unwrap();
    assert_eq!(
        keys(&stored),
        [
            "schema_version",
            "name",
            "instance",
            "lease_until",
            "registered_at",
            // SPEC-20261209-lane-name-resume REQ-7: every registration records the caller's
            // resolved configuration folder, so `--lane-check` can warn across folders.
            "config_dir",
            // SPEC-20261123-lane-continues-card REQ-3: every registration inside a git worktree
            // records it; `mode` still appears only when given.
            "worktree"
        ],
        "no --mode: the entry holds no `mode` key"
    );
    let show = ok(&run(&fx, &["--show", "--name", "leader", "--now", T0]));
    assert_eq!(keys(&show), ["status", "name", "instance", "lease_until"]);
    let instance = first["instance"].as_str().unwrap().to_string();

    // The same instance renews and records the mode. A leader registration names the host
    // session (SPEC-20261123-leader-registration-lease REQ-1), so this one runs as a session.
    let repo = repo_arg(&fx);
    let renewed = ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[
            &repo,
            "--name",
            "leader",
            "--instance",
            &instance,
            "--mode",
            "leader",
            "--now",
            T0,
        ],
    ));
    assert_eq!(renewed["status"], "renewed");
    assert_eq!(renewed["mode"], "leader");
    let stored: Value = serde_json::from_slice(&fs::read(fx.entry("leader")).unwrap()).unwrap();
    assert_eq!(stored["mode"], "leader");
    let show = ok(&run(&fx, &["--show", "--name", "leader", "--now", T0]));
    assert_eq!(show["mode"], "leader", "{show}");

    // A later renew with another mode replaces it, but a live leader entry answers only to its
    // own session whatever mode the caller asks for (SPEC-20261123-leader-registration-lease
    // REQ-4): a call from no session is refused and the entry is as it was.
    let held = fs::read(fx.entry("leader")).unwrap();
    let stranger = run(
        &fx,
        &[
            "--name",
            "leader",
            "--instance",
            &instance,
            "--mode",
            "agent",
            "--now",
            T0,
        ],
    );
    assert_eq!(refused(&stranger).0, "invalid_input");
    assert_eq!(fs::read(fx.entry("leader")).unwrap(), held);
    ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[
            &repo,
            "--name",
            "leader",
            "--instance",
            &instance,
            "--mode",
            "agent",
            "--now",
            T0,
        ],
    ));
    let show = ok(&run(&fx, &["--show", "--name", "leader", "--now", T0]));
    assert_eq!(show["mode"], "agent", "{show}");

    // A first registration takes it too.
    let lane = ok(&run(
        &fx,
        &["--name", "agent-8", "--mode", "agent", "--now", T0],
    ));
    assert_eq!(lane["status"], "registered");
    assert_eq!(lane["mode"], "agent");

    // Only `leader` and `agent`, never with `--show` or `--release`; a refusal writes nothing.
    let before = fs::read(fx.entry("leader")).unwrap();
    for bad in ["boss", "Leader", ""] {
        let out = run(
            &fx,
            &[
                "--name",
                "leader",
                "--instance",
                &instance,
                "--mode",
                bad,
                "--now",
                T0,
            ],
        );
        assert_eq!(out.status.code(), Some(2), "--mode {bad:?}");
        assert_eq!(envelope(&out)["error"]["kind"], "usage");
    }
    for extra in [
        vec!["--show"],
        vec!["--release", "--instance", instance.as_str()],
    ] {
        let mut args = vec!["--name", "leader", "--mode", "leader", "--now", T0];
        args.extend_from_slice(&extra);
        assert_eq!(run(&fx, &args).status.code(), Some(2), "{args:?}");
    }
    assert_eq!(fs::read(fx.entry("leader")).unwrap(), before);
}

/// #2928 S-3: `--show` prints only a mode it accepts; a hand-written entry with any other mode
/// text (a made-up word, or terminal escapes) shows no `mode` at all.
#[test]
fn show_never_prints_a_hand_written_mode() {
    let fx = Fixture::new();
    fs::create_dir_all(fx.sessions()).unwrap();
    let held = "1".repeat(32);
    let lease = 1_800_000_000; // 2027, after T0
    for mode in ["boss", "\u{1b}]0;leader\u{7}", "Leader"] {
        let text = entry_text("leader", &held, lease, 1, None).replace(
            '}',
            &format!(",\"mode\":{}}}", serde_json::to_string(mode).unwrap()),
        );
        fs::write(fx.entry("leader"), &text).unwrap();
        let show = ok(&run(&fx, &["--show", "--name", "leader", "--now", T0]));
        assert_eq!(show["status"], "held");
        assert!(show.get("mode").is_none(), "{mode:?}: {show}");
    }
    // The accepted word is shown, so the refusals above are about the text.
    let text = entry_text("leader", &held, lease, 1, None).replace('}', ",\"mode\":\"leader\"}");
    fs::write(fx.entry("leader"), &text).unwrap();
    let show = ok(&run(&fx, &["--show", "--name", "leader", "--now", T0]));
    assert_eq!(show["mode"], "leader", "{show}");
}

// ---- `--name leader` finds the launcher's `leader-<project>` (SPEC-20261215-leader-lookup) ----

/// Registers the leader under the launcher's name; returns the name and the answer.
fn launched_leader(fx: &Fixture) -> (String, Value) {
    let name = moai_cli::session::leader_session_name(&fx.repo);
    let got = ok(&run(fx, &["--name", &name, "--now", T0]));
    (name, got)
}

fn show_leader(fx: &Fixture, now: &str) -> Value {
    ok(&run(fx, &["--show", "--name", "leader", "--now", now]))
}

/// SPEC-20261215-leader-lookup REQ-1, REQ-2
#[test]
fn leader_lookup_show_finds_the_project_leader_or_is_free() {
    let fx = Fixture::new();
    assert_eq!(
        show_leader(&fx, T0),
        json!({"status": "free", "name": "leader"})
    );
    let (name, first) = launched_leader(&fx);
    let shown = show_leader(&fx, T0);
    assert_eq!(shown["status"], "held", "{shown}");
    assert_eq!(shown["name"], name.as_str());
    assert_eq!(shown["instance"], first["instance"]);
    // At the lease end second neither is held.
    assert_eq!(
        show_leader(&fx, "2026-11-13T14:00:00Z"),
        json!({"status": "free", "name": "leader"})
    );
}

/// SPEC-20261215-leader-lookup REQ-2
#[test]
fn leader_lookup_a_live_literal_leader_wins() {
    let fx = Fixture::new();
    let literal = ok(&run(&fx, &["--name", "leader", "--now", T0]));
    launched_leader(&fx);
    let shown = show_leader(&fx, T0);
    assert_eq!(shown["name"], "leader", "{shown}");
    assert_eq!(shown["instance"], literal["instance"]);
}

/// SPEC-20261215-leader-lookup REQ-1
#[test]
fn leader_lookup_renew_and_release_act_on_the_project_leader() {
    let fx = Fixture::new();
    let (name, first) = launched_leader(&fx);
    let instance = first["instance"].as_str().unwrap();
    let renewed = ok(&run(
        &fx,
        &["--name", "leader", "--instance", instance, "--now", T0],
    ));
    assert_eq!(renewed["status"], "renewed", "{renewed}");
    assert_eq!(renewed["name"], name.as_str());
    let released = ok(&run(
        &fx,
        &[
            "--name",
            "leader",
            "--instance",
            instance,
            "--release",
            "--now",
            T0,
        ],
    ));
    assert_eq!(released["status"], "released", "{released}");
    assert_eq!(released["name"], name.as_str());
    assert!(!fx.entry(&name).exists());
}

/// SPEC-20261215-leader-lookup REQ-3
#[test]
fn leader_lookup_another_session_cannot_take_the_project_leader() {
    let fx = Fixture::new();
    let (name, _) = launched_leader(&fx);
    let before = registry_files(&fx);
    let (kind, message) = refused(&run(&fx, &["--name", "leader", "--now", T0]));
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains(&name), "{message}");
    let other = "0".repeat(32);
    for extra in [vec![], vec!["--release"]] {
        let mut args = vec!["--name", "leader", "--instance", &other, "--now", T0];
        args.extend_from_slice(&extra);
        assert_eq!(refused(&run(&fx, &args)).0, "conflict", "{args:?}");
    }
    assert_eq!(registry_files(&fx), before);
}

// ---- `--continue`: a lane keeps its entry across a /clear (SPEC-20261123-lane-continues-card) ----

/// A well-formed host session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

/// `session-register` run in `cwd` as the host session `session` (none: the host gave no id).
fn run_as(fx: &Fixture, cwd: &Path, session: Option<&str>, args: &[&str]) -> Output {
    let mut cmd = registrar(fx);
    cmd.arg("session-register")
        .args(args)
        .current_dir(cwd)
        .env_remove("CODEX_THREAD_ID");
    if let Some(s) = session {
        cmd.env("CLAUDE_CODE_SESSION_ID", s);
    }
    cmd.output().unwrap()
}

/// A linked worktree of the fixture's repository, next to it, on its own branch.
fn linked_worktree(fx: &Fixture, name: &str) -> PathBuf {
    let wt = fx.repo.parent().unwrap().join(name);
    git(
        &fx.repo,
        &["worktree", "add", "-q", "-b", name, wt.to_str().unwrap()],
    );
    fs::canonicalize(wt).unwrap()
}

/// The entry of the lane `name`, found in either file form (`Fixture::entry`).
fn entry_json(fx: &Fixture, name: &str) -> Value {
    serde_json::from_slice(&fs::read(fx.entry(name)).unwrap()).unwrap()
}

fn repo_arg(fx: &Fixture) -> String {
    fx.repo.to_str().unwrap().to_string()
}

/// AC-1 (REQ-1, REQ-3): after a simulated /clear — the same name, the same worktree, another host
/// session id — `--continue` answers `continued`, the entry holds the new session id, the
/// worktree and the old id first in `previous_sessions`; a third session lists both old ids
/// newest first, and the ninth id drops the oldest.
#[test]
fn ac1_continue_takes_the_entry_over_and_keeps_the_old_ids() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    let canon = fs::canonicalize(&fx.repo).unwrap();
    let first = ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[&repo, "--name", "agent-9"],
    ));
    assert_eq!(first["status"], "registered", "{first}");
    let e = entry_json(&fx, "agent-9");
    assert_eq!(e["session"], sid(1).as_str());
    assert_eq!(e["worktree"], canon.to_str().unwrap(), "REQ-3: {e}");
    assert!(e["previous_sessions"].is_null(), "a first entry has none");

    let second = ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(2)),
        &[&repo, "--name", "agent-9", "--continue"],
    ));
    assert_eq!(second["status"], "continued", "{second}");
    assert_ne!(second["instance"], first["instance"], "a fresh instance");
    let e = entry_json(&fx, "agent-9");
    assert_eq!(e["session"], sid(2).as_str());
    assert_eq!(e["instance"], second["instance"]);
    assert_eq!(e["worktree"], canon.to_str().unwrap());
    assert_eq!(e["previous_sessions"], json!([sid(1)]));

    ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(3)),
        &[&repo, "--name", "agent-9", "--continue"],
    ));
    assert_eq!(
        entry_json(&fx, "agent-9")["previous_sessions"],
        json!([sid(2), sid(1)])
    );

    // Nine continuations in all: the list keeps eight ids, newest first, and drops sid(1).
    for n in 4..=10 {
        ok(&run_as(
            &fx,
            &fx.repo,
            Some(&sid(n)),
            &[&repo, "--name", "agent-9", "--continue"],
        ));
    }
    let e = entry_json(&fx, "agent-9");
    let kept: Vec<String> = e["previous_sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(kept.len(), 8, "{e}");
    assert_eq!(kept[0], sid(9));
    assert_eq!(kept[7], sid(2));
    assert_eq!(e["session"], sid(10).as_str());
}

/// AC-1 (REQ-3): a registration from a linked worktree records that worktree, not the clone's
/// main folder.
#[test]
fn ac1_a_registration_records_the_worktree_of_the_running_folder() {
    let fx = Fixture::new();
    let wt = linked_worktree(&fx, "lane-a");
    ok(&run_as(
        &fx,
        &wt,
        Some(&sid(1)),
        &[&repo_arg(&fx), "--name", "agent-9"],
    ));
    assert_eq!(entry_json(&fx, "agent-9")["worktree"], wt.to_str().unwrap());
}

/// AC-1: a renewal with the instance keeps the session, worktree and previous sessions the
/// entry had; they are not lost when the whole entry is written again.
#[test]
fn ac1_a_renewal_keeps_the_worktree_and_the_old_ids() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[&repo, "--name", "agent-9"],
    ));
    let second = ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(2)),
        &[&repo, "--name", "agent-9", "--continue"],
    ));
    let instance = second["instance"].as_str().unwrap().to_string();
    let before = entry_json(&fx, "agent-9");
    let renewed = ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(2)),
        &[&repo, "--name", "agent-9", "--instance", &instance],
    ));
    assert_eq!(renewed["status"], "renewed", "{renewed}");
    let after = entry_json(&fx, "agent-9");
    for key in ["session", "worktree", "previous_sessions", "instance"] {
        assert_eq!(after[key], before[key], "{key}");
    }
}

/// AC-2 (REQ-2): the same call without `--continue` still ends in `conflict`.
#[test]
fn ac2_a_plain_registration_over_a_live_entry_still_conflicts() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[&repo, "--name", "agent-9"],
    ));
    let before = fs::read(fx.entry("agent-9")).unwrap();
    let (kind, message) = refused(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(2)),
        &[&repo, "--name", "agent-9"],
    ));
    assert_eq!(kind, "conflict", "{message}");
    assert!(
        message.contains("conflict in session registry"),
        "{message}"
    );
    assert_eq!(fs::read(fx.entry("agent-9")).unwrap(), before);
}

/// AC-2 (REQ-2): a `--continue` call without a proof refuses naming the missing proof and the
/// entry file is byte for byte as it was.
#[test]
fn ac2_continue_without_a_proof_refuses_and_leaves_the_entry() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    let other = linked_worktree(&fx, "lane-b");
    ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[&repo, "--name", "agent-9"],
    ));
    let before = fs::read(fx.entry("agent-9")).unwrap();
    let outside_git = tempfile::tempdir().unwrap();
    let cases: Vec<(&str, PathBuf, Option<String>, &str)> = vec![
        (
            "another worktree",
            other,
            Some(sid(2)),
            "records another worktree",
        ),
        (
            "no session id",
            fx.repo.clone(),
            None,
            "this session has no host session id",
        ),
        (
            "a folder outside git",
            outside_git.path().to_path_buf(),
            Some(sid(2)),
            "not inside a git worktree",
        ),
        (
            "the same session",
            fx.repo.clone(),
            Some(sid(1)),
            "already names this session",
        ),
    ];
    for (label, cwd, session, needle) in cases {
        let (kind, message) = refused(&run_as(
            &fx,
            &cwd,
            session.as_deref(),
            &[&repo, "--name", "agent-9", "--continue"],
        ));
        assert_eq!(kind, "invalid_input", "{label}: {message}");
        assert!(message.contains(needle), "{label}: {message}");
        assert_eq!(fs::read(fx.entry("agent-9")).unwrap(), before, "{label}");
    }
}

/// AC-2 (REQ-2): an entry that records no worktree, or names no session id (an entry an older
/// build wrote), cannot be continued.
#[test]
fn ac2_an_entry_without_a_worktree_or_a_session_cannot_be_continued() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    fs::create_dir_all(fx.sessions()).unwrap();
    let lease = 4_102_444_800_i64; // 2100
    let instance = "1".repeat(32);
    let cases = [
        (
            format!(
                r#"{{"schema_version":1,"name":"agent-9","instance":"{instance}","lease_until":{lease},"registered_at":0,"session":"{}"}}"#,
                sid(1)
            ),
            "records no worktree",
        ),
        (
            format!(
                r#"{{"schema_version":1,"name":"agent-9","instance":"{instance}","lease_until":{lease},"registered_at":0,"worktree":"{}"}}"#,
                fs::canonicalize(&fx.repo).unwrap().display()
            ),
            "names no host session id",
        ),
    ];
    for (text, needle) in cases {
        fs::write(fx.entry("agent-9"), &text).unwrap();
        let (kind, message) = refused(&run_as(
            &fx,
            &fx.repo,
            Some(&sid(2)),
            &[&repo, "--name", "agent-9", "--continue"],
        ));
        assert_eq!(kind, "invalid_input", "{message}");
        assert!(message.contains(needle), "{message}");
        assert_eq!(fs::read_to_string(fx.entry("agent-9")).unwrap(), text);
    }
}

/// With no entry there is nothing to continue: the call is an ordinary registration and says so
/// (`registered`, never `continued`).
#[test]
fn continue_with_no_entry_is_an_ordinary_registration() {
    let fx = Fixture::new();
    let got = ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[&repo_arg(&fx), "--name", "agent-9", "--continue"],
    ));
    assert_eq!(got["status"], "registered", "{got}");
    assert_eq!(got["previous"], "none");
    assert!(entry_json(&fx, "agent-9")["previous_sessions"].is_null());
}

// ---- evidence a held reservation keeps (SPEC-20261206-lane-restart-takeover) ----

const PROJECT_ID: &str = "demo";
/// After the four-hour lease of a registration made at `T0`.
const LATER: &str = "2026-11-13T15:00:00Z";

/// Gives the fixture's repository the profile that names its ledger.
fn with_profile(fx: &Fixture) {
    let state = fx.repo.join(moai_cli::PROJECT_STATE_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("project.yaml"),
        format!("{{\"schema_version\":2,\"project_id\":\"{PROJECT_ID}\"}}\n"),
    )
    .unwrap();
}

/// A profile and an empty ledger in the fixture's temporary HOME.
fn with_ledger(fx: &Fixture) {
    with_profile(fx);
    moai_cli::ledger::register(&fx.home, PROJECT_ID).unwrap();
}

/// A new card that `holder` holds, its reservation recording `worktree`.
fn hold_card(fx: &Fixture, holder: &str, worktree: Option<&Path>, scope: &str) -> i64 {
    let mut w = moai_cli::ledger::open_write(&fx.home, PROJECT_ID).unwrap();
    let card = w
        .with_write_tx(|tx, now| {
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                 VALUES ('card', 'ready', 'test', ?1, ?1)",
                [now],
            )?;
            Ok(tx.last_insert_rowid())
        })
        .unwrap();
    moai_cli::ledger::reservation::reserve(
        &mut w,
        card,
        holder,
        &[scope.to_string()],
        3600,
        worktree.map(|p| p.to_str().unwrap()),
        Some("lane"),
    )
    .unwrap();
    card
}

/// `session-register` for `name` from the main checkout as `session`, judged at `now`.
fn register_at(
    fx: &Fixture,
    session: &str,
    name: &str,
    now: &str,
    extra: &[&str],
) -> std::process::Output {
    let repo = repo_arg(fx);
    let mut args = vec![repo.as_str(), "--name", name, "--now", now];
    args.extend_from_slice(extra);
    run_as(fx, &fx.repo, Some(session), &args)
}

/// Every file of the registry folder with its bytes.
fn registry_files(fx: &Fixture) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = fs::read_dir(fx.sessions())
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

/// A refusal that keeps the registry byte for byte; returns its message.
fn kept(fx: &Fixture, out: &Output, before: &[(String, Vec<u8>)], label: &str) -> String {
    let (kind, message) = refused(out);
    assert_eq!(kind, "conflict", "{label}: {message}");
    assert_eq!(
        registry_files(fx),
        before,
        "{label}: the registry is as it was"
    );
    message
}

/// SPEC-20261206-lane-restart-takeover AC-1 (REQ-1): a plain registration that would drop the
/// session id of a held card is refused, names `--continue` and each worktree, and leaves the
/// entry as it was; the continuation it names goes through.
#[test]
fn keep_evidence_a_plain_registration_over_a_held_reservation_is_refused() {
    let fx = Fixture::new();
    with_ledger(&fx);
    let wt_a = linked_worktree(&fx, "lane-a");
    let wt_b = linked_worktree(&fx, "lane-b");
    let first = ok(&register_at(&fx, &sid(1), "agent-9", T0, &[]));
    hold_card(&fx, &sid(1), Some(&wt_a), "src/a/");
    hold_card(&fx, &sid(1), Some(&wt_b), "src/b/");
    let before = registry_files(&fx);

    let instance = first["instance"].as_str().unwrap();
    let cases: [(&str, &str, &[&str]); 2] = [
        ("an ended lease", LATER, &[]),
        (
            "an ended lease with its instance",
            LATER,
            &["--instance", instance],
        ),
    ];
    for (label, now, extra) in cases {
        let out = register_at(&fx, &sid(2), "agent-9", now, extra);
        let message = kept(&fx, &out, &before, label);
        for needle in ["--continue", wt_a.to_str().unwrap(), wt_b.to_str().unwrap()] {
            assert!(message.contains(needle), "{label}: {needle}: {message}");
        }
    }

    let got = ok(&register_at(
        &fx,
        &sid(2),
        "agent-9",
        LATER,
        &["--continue"],
    ));
    assert_eq!(got["status"], "continued", "{got}");
    assert_eq!(
        entry_json(&fx, "agent-9")["previous_sessions"],
        json!([sid(1)])
    );
}

/// AC-1 (REQ-1): an id the entry only lists as a previous session is evidence too.
#[test]
fn keep_evidence_a_listed_previous_session_is_kept_too() {
    let fx = Fixture::new();
    with_ledger(&fx);
    let wt = linked_worktree(&fx, "lane-a");
    ok(&register_at(&fx, &sid(1), "agent-9", T0, &[]));
    ok(&register_at(&fx, &sid(2), "agent-9", T0, &["--continue"]));
    hold_card(&fx, &sid(1), Some(&wt), "src/a/");
    let before = registry_files(&fx);
    let out = register_at(&fx, &sid(3), "agent-9", LATER, &[]);
    let message = kept(&fx, &out, &before, "a previous session");
    assert!(message.contains(wt.to_str().unwrap()), "{message}");
}

/// AC-1 (REQ-1): a session that registers another name has its old entry removed, with the ids
/// that entry lists; that removal is refused the same way.
#[test]
fn keep_evidence_a_registration_under_another_name_keeps_them_too() {
    let fx = Fixture::new();
    with_ledger(&fx);
    let wt = linked_worktree(&fx, "lane-a");
    ok(&register_at(&fx, &sid(1), "agent-9", T0, &[]));
    ok(&register_at(&fx, &sid(2), "agent-9", T0, &["--continue"]));
    hold_card(&fx, &sid(1), Some(&wt), "src/a/");
    let before = registry_files(&fx);
    let out = register_at(&fx, &sid(2), "agent-8", T0, &[]);
    let message = kept(&fx, &out, &before, "another name");
    assert!(message.contains("agent-9"), "{message}");
}

/// AC-1 (REQ-1): a plain re-registration by the session the entry already names keeps the ids
/// the entry lists, so it removes nothing and is not refused.
#[test]
fn keep_evidence_a_same_session_registration_keeps_the_old_ids() {
    let fx = Fixture::new();
    with_ledger(&fx);
    let wt = linked_worktree(&fx, "lane-a");
    ok(&register_at(&fx, &sid(1), "agent-9", T0, &[]));
    ok(&register_at(&fx, &sid(2), "agent-9", T0, &["--continue"]));
    hold_card(&fx, &sid(1), Some(&wt), "src/a/");
    let got = ok(&register_at(&fx, &sid(2), "agent-9", LATER, &[]));
    assert_eq!(got["status"], "registered", "{got}");
    assert_eq!(got["previous"], "expired", "{got}");
    let entry = entry_json(&fx, "agent-9");
    assert_eq!(entry["session"], sid(2).as_str(), "{entry}");
    assert_eq!(entry["previous_sessions"], json!([sid(1)]), "{entry}");
}

/// AC-1 (REQ-2): when it cannot be told whether the removed id holds a card, the registration is
/// refused; a registration that removes no id does not need the ledger.
#[test]
fn keep_evidence_an_unreadable_ledger_refuses() {
    for label in [
        "a ledger that is no database",
        "a profile with no project id",
    ] {
        let fx = Fixture::new();
        with_ledger(&fx);
        ok(&register_at(&fx, &sid(1), "agent-9", T0, &[]));
        if label == "a ledger that is no database" {
            let path = moai_cli::ledger::ledger_path(&fx.home, PROJECT_ID).unwrap();
            fs::write(path, "not a database").unwrap();
        } else {
            let state = fx.repo.join(moai_cli::PROJECT_STATE_DIR);
            fs::write(state.join("project.yaml"), "{}\n").unwrap();
        }
        let before = registry_files(&fx);
        let out = register_at(&fx, &sid(2), "agent-9", LATER, &[]);
        let message = kept(&fx, &out, &before, label);
        assert!(message.contains("--continue"), "{label}: {message}");
        assert!(message.contains("cannot be read"), "{label}: {message}");

        let got = ok(&register_at(&fx, &sid(1), "agent-9", LATER, &[]));
        assert_eq!(got["status"], "registered", "{label}: {got}");
    }
}

/// AC-1 (REQ-1): without a `held` reservation of the removed id whose recorded worktree exists,
/// the registration is the ordinary one.
#[test]
fn keep_evidence_without_a_held_card_the_registration_is_as_before() {
    for label in [
        "no ledger",
        "no reservation",
        "another session's reservation",
        "a worktree folder that is gone",
        "a reservation with no worktree",
        "a released reservation",
        "a reservation held for review",
    ] {
        let fx = Fixture::new();
        with_profile(&fx);
        let wt = linked_worktree(&fx, "lane-a");
        ok(&register_at(&fx, &sid(1), "agent-9", T0, &[]));
        if label != "no ledger" {
            moai_cli::ledger::register(&fx.home, PROJECT_ID).unwrap();
        }
        let set_status = |status: &str| {
            let card = hold_card(&fx, &sid(1), Some(&wt), "src/a/");
            let mut w = moai_cli::ledger::open_write(&fx.home, PROJECT_ID).unwrap();
            w.with_write_tx(|tx, _| {
                tx.execute_batch(&format!(
                    "UPDATE reservation SET status = '{status}' WHERE card_id = {card}"
                ))?;
                Ok(())
            })
            .unwrap();
        };
        match label {
            "another session's reservation" => {
                hold_card(&fx, &sid(7), Some(&wt), "src/a/");
            }
            "a worktree folder that is gone" => {
                let gone = fx.repo.parent().unwrap().join("gone");
                hold_card(&fx, &sid(1), Some(&gone), "src/a/");
            }
            "a reservation with no worktree" => {
                hold_card(&fx, &sid(1), None, "src/a/");
            }
            "a released reservation" => set_status("released"),
            "a reservation held for review" => set_status("held_for_review"),
            _ => {}
        }
        let got = ok(&register_at(&fx, &sid(2), "agent-9", LATER, &[]));
        assert_eq!(got["status"], "registered", "{label}: {got}");
        assert_eq!(got["previous"], "expired", "{label}: {got}");
        assert_eq!(
            entry_json(&fx, "agent-9")["session"],
            sid(2).as_str(),
            "{label}"
        );
    }
}

/// `--continue` takes no instance, no release and no show: a usage error (exit 2).
#[test]
fn continue_does_not_combine_with_instance_release_or_show() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    let instance = "2".repeat(32);
    for extra in [
        vec!["--instance", instance.as_str()],
        vec!["--show"],
        vec!["--release", "--instance", instance.as_str()],
    ] {
        let mut args = vec![repo.as_str(), "--name", "agent-9", "--continue"];
        args.extend_from_slice(&extra);
        assert_eq!(
            run_as(&fx, &fx.repo, Some(&sid(1)), &args).status.code(),
            Some(2),
            "{args:?}"
        );
    }
}

// ---- an ended agent entry resumes across worktrees (SPEC-20261217-session-registry-cleanup REQ-9 to REQ-11) ----

/// The reservation of `card`, as the row the ledger holds.
fn reservation_row(fx: &Fixture, card: i64) -> (String, i64, i64, Option<String>) {
    let ledger = moai_cli::ledger::open_read_only(&fx.home, PROJECT_ID).unwrap();
    ledger
        .conn()
        .query_row(
            "SELECT holder, generation, lease_until, worktree FROM reservation WHERE card_id = ?1",
            [card],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap()
}

/// AC-4 (REQ-9, REQ-10, REQ-11, D-4): an ended `agent` entry resumes from a worktree the entry
/// does not record — the mode is kept and the reservation the old session holds is untouched
/// (the registry moves, the ledger stays). A live `agent` entry of another worktree still
/// refuses, and a `leader` entry keeps today's condition even when its lease has ended: its
/// name carries the `--by leader` authority.
#[test]
fn continue_resumes_an_ended_session_across_worktrees() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    let wt_a = linked_worktree(&fx, "lane-a");
    let wt_b = linked_worktree(&fx, "lane-b");

    // REQ-11: an ended `leader` entry of another worktree keeps today's refusal.
    ok(&run_as(
        &fx,
        &wt_a,
        Some(&sid(3)),
        &[
            &repo,
            "--name",
            "agent-leader",
            "--mode",
            "leader",
            "--now",
            "2020-01-01T00:00:00Z",
        ],
    ));
    let (kind, message) = refused(&run_as(
        &fx,
        &wt_b,
        Some(&sid(2)),
        &[&repo, "--name", "agent-leader", "--continue"],
    ));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("records another worktree"), "{message}");
    assert_eq!(
        entry_json(&fx, "agent-leader")["session"],
        sid(3).as_str(),
        "the refusal leaves the entry"
    );

    // Today's condition for a live `agent` entry of another worktree: refused.
    ok(&run_as(
        &fx,
        &wt_a,
        Some(&sid(4)),
        &[
            &repo,
            "--name",
            "agent-live",
            "--mode",
            "agent",
            "--now",
            "2100-01-01T00:00:00Z",
        ],
    ));
    let (_, message) = refused(&run_as(
        &fx,
        &wt_b,
        Some(&sid(2)),
        &[&repo, "--name", "agent-live", "--continue"],
    ));
    assert!(message.contains("records another worktree"), "{message}");

    // A takeover of a leader entry is a leader write too (REQ-10 keeps its mode): refused even
    // from the entry's own worktree while a live leader entry of another name exists — one
    // coordination window is in charge at a time.
    ok(&run_as(
        &fx,
        &wt_a,
        Some(&sid(5)),
        &[
            &repo,
            "--name",
            "agent-leader2",
            "--mode",
            "leader",
            "--now",
            "2100-01-01T00:00:00Z",
        ],
    ));
    let (kind, message) = refused(&run_as(
        &fx,
        &wt_a,
        Some(&sid(6)),
        &[&repo, "--name", "agent-leader", "--continue"],
    ));
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("one coordination window"), "{message}");
    assert_eq!(
        entry_json(&fx, "agent-leader")["session"],
        sid(3).as_str(),
        "the refusal leaves the entry"
    );

    // The ended `agent` entry resumes, and the ledger it holds is untouched.
    ok(&run_as(
        &fx,
        &wt_a,
        Some(&sid(1)),
        &[
            &repo,
            "--name",
            "agent-9",
            "--mode",
            "agent",
            "--now",
            "2020-01-01T00:00:00Z",
        ],
    ));
    with_ledger(&fx);
    let card = hold_card(&fx, &sid(1), Some(&wt_a), "src/a/");
    let before = reservation_row(&fx, card);
    let got = ok(&run_as(
        &fx,
        &wt_b,
        Some(&sid(2)),
        &[&repo, "--name", "agent-9", "--continue"],
    ));
    assert_eq!(got["status"], "continued", "{got}");
    let e = entry_json(&fx, "agent-9");
    assert_eq!(e["session"], sid(2).as_str());
    assert_eq!(e["mode"], "agent", "REQ-10: the mode is kept: {e}");
    assert_eq!(e["worktree"], wt_b.to_str().unwrap());
    assert_eq!(e["previous_sessions"], json!([sid(1)]));
    assert_eq!(
        reservation_row(&fx, card),
        before,
        "the reservation is untouched: the registry moved, the ledger stayed"
    );
}

/// AC-2 (REQ-4, REQ-5): a render of the leader's own session renews the leader entry's lease
/// when it has ended (the same maintenance write the `card land-batch` gate makes, C-739), and
/// a render of another session leaves the entry alone — a session that is gone renders nothing
/// and its lease ends as before.
#[test]
fn statusline_renews_a_live_leader_lease() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[
            &repo,
            "--name",
            "leader-demo",
            "--mode",
            "leader",
            "--now",
            "2020-01-01T00:00:00Z",
        ],
    ));
    let stale = entry_json(&fx, "leader-demo");
    assert_eq!(stale["lease_until"], 1_577_851_200, "{stale}");

    // The render of the leader's own session, at a clock the lease does not cover.
    let now = 1_735_689_600_i64; // 2025-01-01T00:00:00Z
    let render = |session: &str, clock: i64| {
        let mut cmd = registrar(&fx);
        cmd.arg("statusline")
            .arg("--render-budget-ms")
            .arg("3600000")
            .arg("--now-unix")
            .arg(clock.to_string())
            .current_dir(&fx.repo)
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        let stdin = json!({
            "cwd": repo,
            "session_id": session,
            "model": {"display_name": "Opus"},
        });
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    assert!(!render(&sid(1), now).is_empty(), "the render answers");
    let renewed = entry_json(&fx, "leader-demo");
    assert_eq!(
        renewed["lease_until"],
        now + moai_cli::lane_registry::DEFAULT_LEASE_SECS as i64,
        "the render renewed the ended lease: {renewed}"
    );
    assert_eq!(
        renewed["instance"], stale["instance"],
        "the same entry is renewed, not a new one"
    );
    assert_eq!(renewed["mode"], "leader", "{renewed}");
    assert_eq!(renewed["session"], sid(1).as_str(), "{renewed}");

    // REQ-5: a render of another session leaves the entry alone. The clock sits past the
    // renewed lease's end, so a renewal keyed to nothing would rewrite the entry here and the
    // pin would see it.
    let before = fs::read(fx.entry("leader-demo")).unwrap();
    assert!(!render(
        &sid(2),
        now + moai_cli::lane_registry::DEFAULT_LEASE_SECS as i64 + 10
    )
    .is_empty());
    assert_eq!(
        fs::read(fx.entry("leader-demo")).unwrap(),
        before,
        "another session's render renews nothing"
    );
}

/// SPEC-20261218-continue-keeps-mode AC-1 (REQ-1): `--continue` onto a `leader` entry whose
/// lease has not ended is refused, from the entry's own worktree too, and writes nothing. The
/// name carries the `--by leader` authority; only an ended lease may be taken over.
#[test]
fn continue_refuses_a_live_leader_entry() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    ok(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(1)),
        &[&repo, "--name", "leader-demo", "--mode", "leader"],
    ));
    let before = registry_files(&fx);
    let (kind, message) = refused(&run_as(
        &fx,
        &fx.repo,
        Some(&sid(2)),
        &[&repo, "--name", "leader-demo", "--continue"],
    ));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("live leader entry"), "{message}");
    assert_eq!(registry_files(&fx), before, "the refusal writes nothing");
}

/// AC-2 (REQ-2, REQ-3): a continuation of an ended `leader` entry keeps the mode `leader`, and a
/// `--mode` that differs from the entry's mode is refused with the registry unchanged.
#[test]
fn continue_keeps_the_mode_of_the_entry() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    for (name, mode, other) in [
        ("leader-demo", "leader", "agent"),
        ("agent-9", "agent", "leader"),
    ] {
        ok(&run_as(
            &fx,
            &fx.repo,
            Some(&sid(1)),
            &[
                &repo,
                "--name",
                name,
                "--mode",
                mode,
                "--now",
                "2020-01-01T00:00:00Z",
            ],
        ));
        let before = registry_files(&fx);
        let (kind, message) = refused(&run_as(
            &fx,
            &fx.repo,
            Some(&sid(2)),
            &[&repo, "--name", name, "--mode", other, "--continue"],
        ));
        assert_eq!(kind, "invalid_input", "{name}: {message}");
        assert!(message.contains("mode"), "{name}: {message}");
        assert_eq!(registry_files(&fx), before, "{name}: nothing is written");

        let got = ok(&run_as(
            &fx,
            &fx.repo,
            Some(&sid(2)),
            &[&repo, "--name", name, "--continue"],
        ));
        assert_eq!(got["status"], "continued", "{name}: {got}");
        let e = entry_json(&fx, name);
        assert_eq!(e["mode"], mode, "REQ-2: the mode stays: {e}");
        assert_eq!(e["session"], sid(2).as_str(), "{e}");
        assert_eq!(e["previous_sessions"], json!([sid(1)]), "{e}");
    }
}

/// A host session record of `session` in the fixture's host folder (`$HOME/.claude/sessions`,
/// where `registrar` makes the commands look). The pid is this test's own process, which runs.
fn host_record(fx: &Fixture, session: &str) {
    let folder = fx.home.join(".claude").join("sessions");
    fs::create_dir_all(&folder).unwrap();
    let body = json!({"sessionId": session, "pid": std::process::id()});
    fs::write(
        folder.join(format!("{session}.json")),
        serde_json::to_vec(&body).unwrap(),
    )
    .unwrap();
}

/// AC-3 (REQ-4, REQ-5): a live `agent` entry whose recorded host session has no running process
/// in a readable host folder (`host_session: absent`) is continued from another worktree and the
/// old id goes first into `previous_sessions`; a listed session, or a folder that cannot be read
/// (`unknown`), keeps today's worktree proof.
#[test]
fn continue_takes_a_lane_whose_host_session_is_absent() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    let wt_a = linked_worktree(&fx, "lane-a");
    let wt_b = linked_worktree(&fx, "lane-b");
    let register = |name: &str, session: &str| {
        ok(&run_as(
            &fx,
            &wt_a,
            Some(session),
            &[&repo, "--name", name, "--mode", "agent"],
        ));
    };
    let continue_from_b = |name: &str, session: &str| {
        run_as(
            &fx,
            &wt_b,
            Some(session),
            &[&repo, "--name", name, "--continue"],
        )
    };

    // REQ-5: no host folder at all reads `unknown`; the worktree proof refuses.
    register("agent-unknown", &sid(1));
    let before = registry_files(&fx);
    let (_, message) = refused(&continue_from_b("agent-unknown", &sid(11)));
    assert!(message.contains("records another worktree"), "{message}");
    assert_eq!(
        registry_files(&fx),
        before,
        "unknown refuses, writes nothing"
    );

    // REQ-5: a running process of the entry's session reads `listed`; the worktree proof refuses.
    host_record(&fx, &sid(2));
    register("agent-listed", &sid(2));
    let before = registry_files(&fx);
    let (_, message) = refused(&continue_from_b("agent-listed", &sid(12)));
    assert!(message.contains("records another worktree"), "{message}");
    assert_eq!(
        registry_files(&fx),
        before,
        "listed refuses, writes nothing"
    );

    // REQ-4: the folder holds a record of another session and none of the entry's: `absent`.
    register("agent-absent", &sid(3));
    let got = ok(&continue_from_b("agent-absent", &sid(13)));
    assert_eq!(got["status"], "continued", "{got}");
    let e = entry_json(&fx, "agent-absent");
    assert_eq!(e["session"], sid(13).as_str(), "{e}");
    assert_eq!(e["worktree"], wt_b.to_str().unwrap(), "{e}");
    assert_eq!(e["mode"], "agent", "{e}");
    assert_eq!(e["previous_sessions"], json!([sid(3)]), "{e}");
}

/// A host session record of `session` for process `pid` with the `procStart` text `start`.
fn host_record_of(fx: &Fixture, session: &str, pid: u32, start: &str) {
    let folder = fx.home.join(".claude").join("sessions");
    fs::create_dir_all(&folder).unwrap();
    let body = json!({"sessionId": session, "pid": pid, "procStart": start});
    fs::write(
        folder.join(format!("{pid}.json")),
        serde_json::to_vec(&body).unwrap(),
    )
    .unwrap();
}

/// `sleep` and `ps` are not the binary under test, so they are not built by `registrar` (which
/// removes the session variable only a moai command reads); the alias keeps them out of the
/// `every_child_is_built_by_the_one_helper` count of moai commands.
use std::process::Command as Tool;

/// A child that runs until it is killed.
fn sleeper() -> std::process::Child {
    Tool::new("sleep")
        .arg("600")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// The start of `pid` the way `ps -o lstart=` prints it in UTC (the date form of `procStart`).
fn date_start_of(pid: u32) -> String {
    let out = Tool::new("ps")
        .args(["-p", &pid.to_string(), "-o", "lstart="])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The ticks form of `procStart` for a running `pid`: field 22 of its `/proc` stat on Linux, and
/// a made-up number where there is no `/proc` (the probe answers `unknown` for it there).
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

/// SPEC-20261221-host-procstart-forms AC-11 (REQ-16): a live lane whose recorded host session
/// has a ticks `procStart` and a running process is not taken over from another worktree, and the
/// registry files stay as they are.
#[test]
fn continue_refuses_a_live_numeric_start_lane_from_another_worktree() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    let wt_a = linked_worktree(&fx, "lane-a");
    let wt_b = linked_worktree(&fx, "lane-b");
    let mut child = sleeper();
    host_record_of(&fx, &sid(21), child.id(), &ticks_start_of(child.id()));
    ok(&run_as(
        &fx,
        &wt_a,
        Some(&sid(21)),
        &[&repo, "--name", "agent-num", "--mode", "agent"],
    ));
    let before = registry_files(&fx);
    let out = run_as(
        &fx,
        &wt_b,
        Some(&sid(31)),
        &[&repo, "--name", "agent-num", "--continue"],
    );
    child.kill().unwrap();
    child.wait().unwrap();
    let (_, message) = refused(&out);
    assert!(message.contains("records another worktree"), "{message}");
    assert_eq!(registry_files(&fx), before, "a refusal writes nothing");
}

/// AC-11 (REQ-6): a lane whose recorded host session has a date `procStart` of a process that has
/// exited is still taken over from another worktree.
#[test]
fn continue_takes_a_lane_whose_dated_process_has_exited() {
    let fx = Fixture::new();
    let repo = repo_arg(&fx);
    let wt_a = linked_worktree(&fx, "lane-a");
    let wt_b = linked_worktree(&fx, "lane-b");
    let mut gone = sleeper();
    let start = date_start_of(gone.id());
    host_record_of(&fx, &sid(22), gone.id(), &start);
    gone.kill().unwrap();
    gone.wait().unwrap();
    ok(&run_as(
        &fx,
        &wt_a,
        Some(&sid(22)),
        &[&repo, "--name", "agent-dated", "--mode", "agent"],
    ));
    let got = ok(&run_as(
        &fx,
        &wt_b,
        Some(&sid(32)),
        &[&repo, "--name", "agent-dated", "--continue"],
    ));
    assert_eq!(got["status"], "continued", "{got}");
    let e = entry_json(&fx, "agent-dated");
    assert_eq!(e["previous_sessions"], json!([sid(22)]), "{e}");
}
