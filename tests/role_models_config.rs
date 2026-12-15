//! SPEC-20261215-config-models (AC-1 to AC-4): the launcher takes the leader values for `-l` and a
//! launch without a role flag and the agent values for `-a`, from `launcher.models.<tool>.leader`
//! and `.agent` of the user launcher settings file; a flat `{model, effort}` entry serves the
//! leader only (D-2 B), and a saved role entry is taken before a flat value (D-3 A). Every case
//! uses `--dry-run` with a synthetic HOME and a temporary git project; no host is started and no
//! real settings file is read.

#![cfg(unix)]

mod common;

use serde_json::Value;
use std::fs;
use std::process::{Command, Output};

struct Fixture {
    project: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let project = tempfile::tempdir().unwrap();
        assert!(common::git::command()
            .args(["init", "-q"])
            .current_dir(project.path())
            .status()
            .unwrap()
            .success());
        Fixture {
            project,
            home: tempfile::tempdir().unwrap(),
        }
    }

    fn config_path(&self) -> std::path::PathBuf {
        moai_cli::home_root::path(self.home.path()).join("config/launcher.yaml")
    }

    fn config(&self, text: &str) {
        let path = self.config_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(common::MOAI_BIN)
            .args(args)
            .arg("--dry-run")
            .current_dir(self.project.path())
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("ZAI_API_KEY")
            .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
            .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real")
            .output()
            .unwrap()
    }

    fn dry(&self, args: &[&str]) -> Value {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }

    /// The model and effort the dry run of `args` passes to the host.
    fn launched(&self, args: &[&str]) -> (String, String) {
        let v = self.dry(args);
        let argv: Vec<String> = serde_json::from_value(v["argv"].clone()).unwrap();
        let value = |flag: &str| {
            let at = argv.iter().position(|a| a == flag);
            argv[at.unwrap_or_else(|| panic!("{args:?}: no {flag}: {argv:?}")) + 1].clone()
        };
        (value("--model"), value("--effort"))
    }
}

fn pair(model: &str, effort: &str) -> (String, String) {
    (model.to_string(), effort.to_string())
}

const ROLE_FILE: &str = r#"{"launcher":{"models":{
    "claude":{"model":"claude-haiku-5-5","effort":"low",
        "leader":{"model":"claude-opus-5-5","effort":"xhigh"},
        "agent":{"model":"claude-fable-5-2","effort":"max"}},
    "glm":{
        "leader":{"model":"zai/glm-5.4[1m]","effort":"high"},
        "agent":{"model":"zai/glm-5.3","effort":"low"}}}}}"#;

#[test]
fn each_role_reads_its_own_saved_entry() {
    let f = Fixture::new();
    f.config(ROLE_FILE);
    for (host, tool, leader, agent) in [
        (
            "cc",
            "claude",
            pair("claude-opus-5-5", "xhigh"),
            pair("claude-fable-5-2", "max"),
        ),
        (
            "glm",
            "glm",
            pair("glm-5.4[1m]", "high"),
            pair("glm-5.3", "low"),
        ),
    ] {
        for (args, want, role) in [
            (vec![host], &leader, "leader"),
            (vec![host, "--name", "lane-1"], &leader, "leader"),
            (vec![host, "-l"], &leader, "leader"),
            (vec![host, "-a"], &agent, "agent"),
        ] {
            assert_eq!(&f.launched(&args), want, "{args:?}");
            let notes = f.dry(&args)["notes"].to_string();
            let key = format!("launcher.models.{tool}.{role}");
            assert!(notes.contains(&key), "{args:?}: {notes}");
        }
        // A given flag is taken first, each over its own half.
        for flag_role in ["-l", "-a"] {
            let saved = if flag_role == "-a" { &agent } else { &leader };
            assert_eq!(
                f.launched(&[host, flag_role, "--model", "opus"]),
                pair("opus", &saved.1),
                "{host} {flag_role}"
            );
            assert_eq!(
                f.launched(&[host, flag_role, "--effort", "max"]),
                pair(&saved.0, "max"),
                "{host} {flag_role}"
            );
        }
    }
}

#[test]
fn a_role_without_a_saved_entry_takes_its_default() {
    let f = Fixture::new();
    let check = |f: &Fixture| {
        for host in ["cc", "glm"] {
            assert_eq!(f.launched(&[host]), pair("opus", "medium"), "{host}");
            assert_eq!(f.launched(&[host, "-l"]), pair("opus", "medium"), "{host}");
        }
        assert_eq!(f.launched(&["cc", "-a"]), pair("claude-sonnet-5-5", "high"));
        assert_eq!(f.launched(&["glm", "-a"]), pair("glm-5.3-flash", "max"));
    };
    check(&f);
    f.config(r#"{"launcher":{"models":{"claude":{},"glm":{}}}}"#);
    check(&f);
    // An entry for one role leaves the other on its default.
    f.config(
        r#"{"launcher":{"models":{"claude":{"agent":{"model":"claude-opus-5-5","effort":"low"}}}}}"#,
    );
    assert_eq!(f.launched(&["cc"]), pair("opus", "medium"));
    assert_eq!(f.launched(&["cc", "-a"]), pair("claude-opus-5-5", "low"));
}

#[test]
fn a_flat_entry_serves_the_roles_d2_names() {
    let f = Fixture::new();
    let text = r#"{"launcher":{"models":{
        "claude":{"model":"claude-fable-5-2","effort":"max"},
        "glm":{"model":"zai/glm-5.3","effort":"low"}}}}"#;
    f.config(text);
    for (host, tool, leader, agent) in [
        (
            "cc",
            "claude",
            pair("claude-fable-5-2", "max"),
            pair("claude-sonnet-5-5", "high"),
        ),
        (
            "glm",
            "glm",
            pair("glm-5.3", "low"),
            pair("glm-5.3-flash", "max"),
        ),
    ] {
        for args in [vec![host], vec![host, "-l"]] {
            assert_eq!(f.launched(&args), leader, "{args:?}");
            let notes = f.dry(&args)["notes"].to_string();
            assert!(
                notes.contains(&format!("launcher.models.{tool} ")),
                "{args:?}: {notes}"
            );
        }
        assert_eq!(f.launched(&[host, "-a"]), agent, "{host} -a");
        let notes = f.dry(&[host, "-a"])["notes"].to_string();
        assert!(
            !notes.contains(&format!("come from launcher.models.{tool}")),
            "{host} -a: {notes}"
        );
    }
    assert_eq!(fs::read_to_string(f.config_path()).unwrap(), text);
}

#[test]
fn a_broken_role_entry_refuses_the_launch_by_key_path() {
    for role in ["leader", "agent"] {
        for entry in [
            r#"{"model":"SECRET-unknown-model","effort":"high"}"#,
            r#"{"model":"claude-opus-5-5","effort":"SECRET-effort"}"#,
            r#"{"model":"claude-opus-5-5"}"#,
        ] {
            let f = Fixture::new();
            f.config(&format!(
                r#"{{"launcher":{{"models":{{"claude":{{"{role}":{entry}}}}}}}}}"#
            ));
            let key = format!("launcher.models.claude.{role}");
            for args in [vec!["cc"], vec!["cc", "-l"], vec!["cc", "-a"]] {
                let out = f.run(&args);
                assert_eq!(out.status.code(), Some(1), "{args:?} {role} {entry}");
                assert!(out.stdout.is_empty(), "{args:?} {role} {entry}");
                let err = String::from_utf8_lossy(&out.stderr).to_string();
                assert!(err.contains(&key), "{args:?} {entry}: {err}");
                assert!(!err.contains("SECRET"), "{args:?} {entry}: {err}");
            }
        }
    }
}
