//! SPEC-20261215-lane-foreground: a lane launch (`moai cc|glm -a`, a resumed one, or the agent
//! role) hands the host `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1` and `BASH_MAX_TIMEOUT_MS=3600000`
//! unless the caller's environment already carries the name; every other launch adds neither.
//! A stand-in `claude` records the environment it was started with. Every case runs in a
//! temporary git project with a temporary HOME; no real host is started. The session that runs
//! the tests may carry both variables itself, so every launcher command starts without them.
#![cfg(unix)]

mod common;
use common::CleanEnv;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

const TOKEN: &str = "dummy-token-for-tests";
const BACKGROUND: &str = "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS";
const TIMEOUT: &str = "BASH_MAX_TIMEOUT_MS";

/// A temporary git project, the temporary HOME the launcher sees and the stand-in host.
struct Fixture {
    _root: tempfile::TempDir,
    project: PathBuf,
    home: tempfile::TempDir,
    stub: tempfile::TempDir,
    seen: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("foreground");
        fs::create_dir_all(&project).unwrap();
        assert!(common::git::command()
            .args(["init", "-q"])
            .current_dir(&project)
            .status()
            .unwrap()
            .success());
        let stub = tempfile::tempdir().unwrap();
        let seen = stub.path().join("host-env");
        let path = stub.path().join("claude");
        fs::write(&path, format!("#!/bin/sh\nenv > '{}'\n", seen.display())).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Fixture {
            _root: root,
            project,
            home: tempfile::tempdir().unwrap(),
            stub,
            seen,
        }
    }

    /// The launcher with neither variable in its environment, then `caller`'s own values.
    fn command(&self, args: &[&str], caller: &[(&str, &str)]) -> Command {
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.args(args)
            .current_dir(&self.project)
            .clean_env()
            .env_remove(BACKGROUND)
            .env_remove(TIMEOUT)
            .env("HOME", self.home.path())
            .env("ANTHROPIC_AUTH_TOKEN", TOKEN)
            .env("PATH", common::git::path_env_with(&[self.stub.path()]))
            .envs(caller.iter().copied());
        cmd
    }

    /// A real launch; the two variables as the stand-in host saw them (`None` is unset).
    fn host_sees(&self, args: &[&str], caller: &[(&str, &str)]) -> [Option<String>; 2] {
        let _ = fs::remove_file(&self.seen);
        let out = self.command(args, caller).output().unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let env = fs::read_to_string(&self.seen)
            .unwrap_or_else(|e| panic!("{args:?}: the host did not run: {e}"));
        [BACKGROUND, TIMEOUT].map(|name| {
            env.lines()
                .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
                .map(str::to_string)
        })
    }

    /// `env_keys` of the `--dry-run` answer.
    fn env_keys(&self, args: &[&str], caller: &[(&str, &str)]) -> Vec<String> {
        let out = self
            .command(args, caller)
            .arg("--dry-run")
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| panic!("{args:?}: {}", String::from_utf8_lossy(&out.stderr)));
        serde_json::from_value(v["env_keys"].clone())
            .unwrap_or_else(|_| panic!("{args:?}: no env_keys: {v}"))
    }
}

fn both(background: &str, timeout: &str) -> [Option<String>; 2] {
    [Some(background.to_string()), Some(timeout.to_string())]
}

/// SPEC-20261215-lane-foreground AC-1
#[test]
fn lane_gets_both() {
    let f = Fixture::new();
    for args in [
        &["cc", "-a"][..],
        &["glm", "-a"],
        &["cc", "-a", "-r", "agent-resumed-lane"],
        &["glm", "-a", "-r", "agent-resumed-lane"],
    ] {
        assert_eq!(f.host_sees(args, &[]), both("1", "3600000"), "{args:?}");
    }
}

/// SPEC-20261215-lane-foreground AC-2
#[test]
fn callers_value_wins() {
    let f = Fixture::new();
    for args in [&["cc", "-a"][..], &["glm", "-a"]] {
        for (background, timeout) in [("0", "7200000"), ("", "")] {
            assert_eq!(
                f.host_sees(args, &[(BACKGROUND, background), (TIMEOUT, timeout)]),
                both(background, timeout),
                "{args:?}"
            );
        }
        // One name carried by the caller leaves the launcher's other one in place.
        assert_eq!(
            f.host_sees(args, &[(TIMEOUT, "7200000")]),
            both("1", "7200000"),
            "{args:?}"
        );
        assert_eq!(
            f.host_sees(args, &[(BACKGROUND, "0")]),
            both("0", "3600000"),
            "{args:?}"
        );
    }
}

/// SPEC-20261215-lane-foreground AC-3
#[test]
fn others_unchanged() {
    let f = Fixture::new();
    for args in [&["cc", "-l"][..], &["glm", "-l"], &["cc"], &["glm"]] {
        assert_eq!(f.host_sees(args, &[]), [None, None], "{args:?}");
    }
    // A leader started from a shell that carries the names keeps the shell's values.
    assert_eq!(
        f.host_sees(&["cc", "-l"], &[(BACKGROUND, "0"), (TIMEOUT, "5")]),
        both("0", "5")
    );
}

/// SPEC-20261215-lane-foreground AC-4
#[test]
fn dry_run_env_keys() {
    let f = Fixture::new();
    let has = |keys: &[String], name: &str| keys.iter().any(|k| k == name);
    // The last one is the legacy form, whose role (`agent` by default) makes it a lane.
    for args in [
        &["cc", "-a"][..],
        &["glm", "-a"],
        &["session", "--name", "agent-by-role"],
    ] {
        let keys = f.env_keys(args, &[]);
        assert!(
            has(&keys, BACKGROUND) && has(&keys, TIMEOUT),
            "{args:?}: {keys:?}"
        );
        // Only the names the launch will add are listed, never one the caller carries.
        let keys = f.env_keys(args, &[(TIMEOUT, "")]);
        assert!(
            has(&keys, BACKGROUND) && !has(&keys, TIMEOUT),
            "{args:?}: {keys:?}"
        );
    }
    for args in [
        &["cc", "-l"][..],
        &["glm", "-l"],
        &["cc"],
        &["glm"],
        &["session", "--role", "leader", "--name", "leader-by-role"],
    ] {
        let keys = f.env_keys(args, &[]);
        assert!(
            !has(&keys, BACKGROUND) && !has(&keys, TIMEOUT),
            "{args:?}: {keys:?}"
        );
    }
}
