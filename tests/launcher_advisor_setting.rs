//! Issue #2476 (user decision 2026-11-12, replacing the 2026-11-08 "advisor fable" default):
//! a Claude session gets no `--advisor` unless CLI `--advisor <model>` or the user-only HOME
//! state file `config/launcher.yaml` key `launcher.advisor` asks for one. Precedence is
//! `--no-advisor` / `--advisor` > `launcher.advisor` > none. Every home is a temporary
//! directory; real launches run a stub `claude` executable from a temporary PATH.
#![cfg(unix)]
mod common;
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const HOSTS: [&str; 2] = ["cc", "glm"];
/// An unnamed launch and a launch named with `--name`.
const NAMES: [&[&str]; 2] = [&[], &["--name", "lane-1"]];
/// Rejected `launcher.advisor` values and broken files. `SECRET` must never reach stderr.
const INVALID: [&str; 14] = [
    r#"{"launcher":{"advisor":"SECRET-unknown-advisor"}}"#,
    r#"{"launcher":{"advisor":null}}"#,
    r#"{"launcher":{"advisor":7}}"#,
    r#"{"launcher":{"advisor":true}}"#,
    r#"{"launcher":{"advisor":[]}}"#,
    r#"{"launcher":{"advisor":["fable"]}}"#,
    r#"{"launcher":{"advisor":{}}}"#,
    r#"{"launcher":{"advisor":""}}"#,
    r#"{"launcher":{"advisor":"Fable"}}"#,
    r#"{"launcher":{"advisor":"claude-SECRET with-space"}}"#,
    r#"{"launcher":{"advisor":"SECRET-claude-opus"}}"#,
    r#"{"launcher":{"advisor":"fable","role_access":"SECRET-bad-access"}}"#,
    "{ SECRET-malformed",
    "launcher:\n  advisor: SECRET-plain-yaml\n",
];

/// The note a launch carries when the advisor came from `launcher.advisor`.
const SOURCE_NOTE: &str = "--advisor comes from the user setting launcher.advisor";

struct Fixture {
    project: tempfile::TempDir,
    bin: tempfile::TempDir,
    home: tempfile::TempDir,
}

fn fixture() -> Fixture {
    let project = tempfile::tempdir().unwrap();
    assert!(common::git::command()
        .args(["init", "-q"])
        .current_dir(project.path())
        .status()
        .unwrap()
        .success());
    let bin = tempfile::tempdir().unwrap();
    let path = bin.path().join("claude");
    fs::write(
        &path,
        "#!/bin/sh\nprintf started > \"$MOAI_TEST_HOST_MARKER\"\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    Fixture {
        project,
        bin,
        home: tempfile::tempdir().unwrap(),
    }
}

fn config(home: &Path, text: &str) {
    let dir = moai_cli::home_root::path(home).join("config");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("launcher.yaml"), text).unwrap();
}

fn command(f: &Fixture, args: &[&str]) -> Command {
    let mut c = Command::new(crate::common::MOAI_BIN);
    c.args(args)
        .current_dir(f.project.path())
        .env("PATH", format!("{}:/usr/bin:/bin", f.bin.path().display()))
        .env("HOME", f.home.path())
        .env("USERPROFILE", f.home.path())
        .env("MOAI_TEST_HOST_MARKER", f.home.path().join("host-started"))
        .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real")
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL");
    c
}

fn dry(f: &Fixture, args: &[&str]) -> Value {
    let out = command(f, args).arg("--dry-run").output().unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    without_settings(serde_json::from_slice(&out.stdout).unwrap())
}

/// A GLM lane's argv carries one inline `--settings` object (SPEC-20261122-glm-profile). These
/// tests judge the rest of the command, so the pair is taken out of the answer's argv.
fn without_settings(mut v: Value) -> Value {
    if let Some(argv) = v["argv"].as_array_mut() {
        if let Some(at) = argv.iter().position(|a| a == "--settings") {
            argv.drain(at..=at + 1);
        }
    }
    v
}

fn argv(v: &Value) -> Vec<String> {
    v["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

/// A refused launch: exit 1, nothing on stdout, no echo of the rejected value.
fn rejected(out: &Output) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(!stderr.contains("SECRET"), "value echoed: {stderr}");
    stderr
}

fn host_started(f: &Fixture) -> bool {
    f.home.path().join("host-started").exists()
}
fn live_file(f: &Fixture) -> std::path::PathBuf {
    moai_cli::clone_root::path(&f.project.path().join(".git")).join("sessions/lane-1.live")
}

/// Literal complete argv with no advisor: the decided default of a host (index 0 = no name,
/// 1 = `--name lane-1`).
fn plain(host: &str, named: usize) -> Vec<&'static str> {
    let mut argv = vec!["claude"];
    if named == 1 {
        argv.extend(["--name", "lane-1"]);
    }
    // The host defaults (SPEC-20261124-launcher-retire-role-flags REQ-13, REQ-15): `cc` starts
    // in auto mode at effort medium, `glm` in the bypass at effort high.
    if host == "glm" {
        argv.extend([
            "--model",
            "opus",
            "--effort",
            "high",
            "--dangerously-skip-permissions",
        ]);
    } else {
        argv.extend([
            "--model",
            "opus",
            "--effort",
            "medium",
            "--permission-mode",
            "auto",
        ]);
    }
    argv
}

/// Literal complete `cc` argv with `--advisor <a>` in its documented place.
fn with_advisor(named: usize, advisor: &'static str) -> Vec<&'static str> {
    let mut argv = vec!["claude"];
    if named == 1 {
        argv.extend(["--name", "lane-1"]);
    }
    argv.extend([
        "--model",
        "opus",
        "--effort",
        "medium",
        "--advisor",
        advisor,
        "--permission-mode",
        "auto",
    ]);
    argv
}

fn args_for<'a>(host: &'a str, flags: &[&'a str], extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![host];
    args.extend_from_slice(flags);
    args.extend_from_slice(extra);
    args
}

/// AC-1: no setting file → no `--advisor` on cc/glm, named or not.
/// A file without the key, or `none`, gives byte-identical output.
#[test]
fn no_setting_means_no_advisor_on_every_host_and_role() {
    let f = fixture();
    let mut baseline = Vec::new();
    for host in HOSTS {
        for (role, flags) in NAMES.iter().enumerate() {
            let args = args_for(host, flags, &[]);
            let v = dry(&f, &args);
            assert_eq!(v["argv"], serde_json::json!(plain(host, role)), "{args:?}");
            assert!(
                !v["notes"].to_string().contains("usage credits"),
                "{args:?}: {}",
                v["notes"]
            );
            baseline.push(command(&f, &args).arg("--dry-run").output().unwrap());
        }
    }
    for text in [
        "{}",
        r#"{"launcher":{}}"#,
        r#"{"launcher":{"advisor":"none"}}"#,
    ] {
        config(f.home.path(), text);
        let mut i = 0;
        for host in HOSTS {
            for flags in NAMES {
                let out = command(&f, &args_for(host, flags, &[]))
                    .arg("--dry-run")
                    .output()
                    .unwrap();
                assert_eq!(out.stdout, baseline[i].stdout, "{text} {host} {flags:?}");
                assert_eq!(out.stderr, baseline[i].stderr);
                i += 1;
            }
        }
    }
}

/// AC-2: `--advisor` and `launcher.advisor` each attach the advisor; CLI beats the setting;
/// `--no-advisor` switches the setting off; glm drops it.
#[test]
fn cli_and_setting_enable_the_advisor_with_cli_precedence() {
    let f = fixture();
    for (role, flags) in NAMES.iter().enumerate() {
        let v = dry(&f, &args_for("cc", flags, &["--advisor", "fable"]));
        assert_eq!(v["argv"], serde_json::json!(with_advisor(role, "fable")));
        assert!(
            v["notes"].to_string().contains("usage credits"),
            "{}",
            v["notes"]
        );
    }
    config(f.home.path(), r#"{"launcher":{"advisor":"fable"}}"#);
    for (role, flags) in NAMES.iter().enumerate() {
        let v = dry(&f, &args_for("cc", flags, &[]));
        assert_eq!(v["argv"], serde_json::json!(with_advisor(role, "fable")));
        let notes = v["notes"].to_string();
        assert!(notes.contains("usage credits"), "{notes}");
        assert!(notes.contains(SOURCE_NOTE), "{notes}");
        // CLI over setting.
        let v = dry(&f, &args_for("cc", flags, &["--advisor", "opus"]));
        assert_eq!(v["argv"], serde_json::json!(with_advisor(role, "opus")));
        assert!(!v["notes"].to_string().contains(SOURCE_NOTE));
        // `--no-advisor` over setting.
        let v = dry(&f, &args_for("cc", flags, &["--no-advisor"]));
        assert_eq!(v["argv"], serde_json::json!(plain("cc", role)));
        // glm: the advisor is Anthropic API only.
        let v = dry(&f, &args_for("glm", flags, &[]));
        assert_eq!(v["argv"], serde_json::json!(plain("glm", role)));
        assert!(v["notes"].to_string().contains("--advisor omitted on glm"));
    }
    // A full id from the setting.
    config(
        f.home.path(),
        r#"{"launcher":{"advisor":"claude-fable-5-2"}}"#,
    );
    assert_eq!(
        dry(&f, &["cc"])["argv"],
        serde_json::json!(with_advisor(0, "claude-fable-5-2"))
    );
    // Both access and advisor from the one user file.
    config(
        f.home.path(),
        r#"{"launcher":{"role_access":"prompt","advisor":"fable"}}"#,
    );
    assert_eq!(
        argv(&dry(&f, &["cc", "--name", "lane-1"])),
        [
            "claude",
            "--name",
            "lane-1",
            "--model",
            "opus",
            "--effort",
            "medium",
            "--advisor",
            "fable"
        ]
    );
}

/// SPEC-20261126-lane-advisor-opt-in AC-3: a lane launch follows the setting like any launch,
/// and an `--advisor` without a model is refused beside `--no-advisor` and left out on glm with
/// the note.
#[test]
fn a_lane_follows_the_setting_and_a_bare_option_keeps_the_rules() {
    let f = fixture();
    let passed = |v: &Value, model: &str| argv(v).windows(2).any(|w| w == ["--advisor", model]);
    let v = dry(&f, &["glm", "-a", "--advisor"]);
    assert!(!argv(&v).contains(&"--advisor".to_string()), "{v}");
    assert!(
        v["notes"].to_string().contains("--advisor omitted on glm"),
        "{v}"
    );
    let out = command(&f, &["cc", "-a", "--advisor", "--no-advisor", "--dry-run"])
        .output()
        .unwrap();
    assert!(rejected(&out).contains("--no-advisor"));
    config(f.home.path(), r#"{"launcher":{"advisor":"fable"}}"#);
    let v = dry(&f, &["cc", "-a"]);
    assert!(passed(&v, "fable"), "{v}");
    let v = dry(&f, &["cc", "-a", "--advisor"]);
    assert!(passed(&v, "opus"), "{v}");
    let v = dry(&f, &["cc", "-a", "--no-advisor"]);
    assert!(!argv(&v).contains(&"--advisor".to_string()), "{v}");
}

/// AC-2: `--advisor` with `--no-advisor` is refused before a host starts or a lock is taken.
#[test]
fn advisor_and_no_advisor_together_are_refused() {
    let f = fixture();
    for setting in [None, Some(r#"{"launcher":{"advisor":"fable"}}"#)] {
        if let Some(text) = setting {
            config(f.home.path(), text);
        }
        for host in HOSTS {
            for flags in NAMES {
                for dry_run in [true, false] {
                    let mut c = command(
                        &f,
                        &args_for(host, flags, &["--advisor", "fable", "--no-advisor"]),
                    );
                    if dry_run {
                        c.arg("--dry-run");
                    }
                    let stderr = rejected(&c.output().unwrap());
                    assert!(stderr.contains("--no-advisor"), "{stderr}");
                    assert!(!host_started(&f), "{host} {flags:?}");
                    assert!(!live_file(&f).exists(), "{host} {flags:?}");
                }
            }
        }
    }
}

/// AC-3: an invalid setting is refused for every host, named or not, also when the CLI decides
/// (`--advisor`, `--no-advisor`); no host starts, no lock is taken, nothing is echoed.
#[test]
fn invalid_setting_is_refused_without_host_or_number() {
    for bad in INVALID {
        let f = fixture();
        config(f.home.path(), bad);
        for host in HOSTS {
            for flags in NAMES {
                for cli in [&[][..], &["--advisor", "fable"][..], &["--no-advisor"][..]] {
                    let args = args_for(host, flags, cli);
                    rejected(&command(&f, &args).arg("--dry-run").output().unwrap());
                    rejected(&command(&f, &args).output().unwrap());
                    assert!(!host_started(&f), "{bad} {args:?}");
                    assert!(!live_file(&f).exists(), "{bad} {args:?}");
                }
            }
        }
    }
}

/// AC-3: a setting that names a lower-ranked advisor than the main model is refused at
/// compose time, still before a lock is taken.
#[test]
fn lower_ranked_setting_is_refused_before_numbering() {
    let f = fixture();
    config(f.home.path(), r#"{"launcher":{"advisor":"sonnet"}}"#);
    // An opus main model ranks above the sonnet advisor, so the launch is refused.
    let stderr = rejected(
        &command(&f, &["cc", "--name", "lane-1", "--model", "opus"])
            .output()
            .unwrap(),
    );
    assert!(stderr.contains("rank"), "{stderr}");
    assert!(!host_started(&f));
    assert!(!live_file(&f).exists());
    // A lower main model makes the same setting valid.
    let v = dry(&f, &["cc", "--name", "lane-1", "--model", "sonnet"]);
    assert_eq!(
        argv(&v),
        [
            "claude",
            "--name",
            "lane-1",
            "--model",
            "sonnet",
            "--effort",
            "medium",
            "--advisor",
            "sonnet",
            "--permission-mode",
            "auto"
        ]
    );
}

/// The project file cannot turn the advisor on; only the user file can.
#[test]
fn project_setting_cannot_enable_the_advisor() {
    let f = fixture();
    fs::create_dir_all(f.project.path().join(".moai-cli")).unwrap();
    fs::write(
        f.project.path().join(".moai-cli/project.yaml"),
        r#"{"launcher":{"advisor":"fable"}}"#,
    )
    .unwrap();
    for host in HOSTS {
        for (role, flags) in NAMES.iter().enumerate() {
            assert_eq!(
                dry(&f, &args_for(host, flags, &[]))["argv"],
                serde_json::json!(plain(host, role))
            );
        }
    }
}

/// A real launch with the setting starts the stub host with the advisor argv and holds the lock
/// of its name.
#[test]
fn real_launch_uses_the_setting() {
    let f = fixture();
    config(f.home.path(), r#"{"launcher":{"advisor":"fable"}}"#);
    let out = command(&f, &["cc", "--name", "lane-1"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["argv"], serde_json::json!(with_advisor(1, "fable")));
    assert_eq!(v["executed"], serde_json::json!(true));
    assert!(host_started(&f));
    assert!(live_file(&f).is_file());
}

/// SPEC-20261127-home-write-check AC-5 under SPEC-20261123-home-state-retire REQ-16: a state
/// root that is a file holds no launcher setting, so the dry run answers; a launch writes nothing
/// under HOME, and a role launch is refused by the write check.
#[test]
fn a_state_root_that_is_a_file_dry_runs_and_a_launch_writes_nothing_under_home() {
    let f = fixture();
    let root = moai_cli::home_root::path(f.home.path());
    fs::write(&root, "mine\n").unwrap();
    for host in HOSTS {
        assert_eq!(dry(&f, &[host])["argv"], serde_json::json!(plain(host, 0)));
    }
    dry(&f, &["cc", "-l"]);
    for args in [&["cc"][..], &["cc", "-l"]] {
        let out = command(&f, args)
            .env("MOAI_TEST_HOST_MARKER", f.bin.path().join("started"))
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(fs::read(&root).unwrap(), b"mine\n", "{args:?}: {stderr}");
        let entries: Vec<_> = fs::read_dir(f.home.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries, [root.file_name().unwrap()], "{args:?}: {stderr}");
        if args.len() > 1 {
            assert!(!out.status.success(), "{args:?}: {stderr}");
            assert!(stderr.contains("Nothing was written"), "{args:?}: {stderr}");
        }
    }
}
