//! C-745: `moai cc|glm` gains `-r/--resume [<id>]` and `-c/--continue`. A resume passes
//! `--resume [<id>]` to the host with the same permission mode, model, effort and key helper
//! as a new launch and keeps the session name; `--continue` passes `--continue`; giving both
//! is refused; `--dry-run` shows the composed command line. A stand-in claude records the
//! argv of a real launch (temporary HOME, synthetic project only).
#![cfg(unix)]
mod common;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn project() -> &'static Path {
    static PROJECT: OnceLock<tempfile::TempDir> = OnceLock::new();
    PROJECT
        .get_or_init(|| {
            let p = tempfile::Builder::new()
                .prefix("launcher-resume-project-")
                .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
                .unwrap();
            let init = common::git::command()
                .args(["init", "-q"])
                .current_dir(p.path())
                .status()
                .unwrap();
            assert!(init.success());
            p
        })
        .path()
}

/// A stand-in claude that appends its argv to a log file and exits 0; the launcher resolves
/// the host binary as `claude`, so the stand-in wins through `PATH`.
fn stand_in(dir: &Path) -> PathBuf {
    let at = dir.join("claude");
    let log = dir.join("argv.log");
    fs::write(
        &at,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >> {}\nexit 0\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
    at
}

fn bin(home: &Path, stand_in_dir: &Path) -> Command {
    let mut cmd = Command::new(crate::common::MOAI_BIN);
    cmd.current_dir(project())
        .env("HOME", home)
        .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
        .env(
            "PATH",
            format!(
                "{}:{}",
                stand_in_dir.display(),
                std::env::var("PATH").unwrap()
            ),
        );
    cmd
}

/// The synthetic glm key of the test environment: `glm` verifies a key before it composes
/// anything, and the launcher never prints or stores the value.
const TEST_TOKEN: &str = "moai-test-token-not-real";

fn dry_run(home: &Path, args: &[&str]) -> Value {
    let out = Command::new(crate::common::MOAI_BIN)
        .current_dir(project())
        .env("HOME", home)
        .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
        .args(args)
        .output()
        .expect("moai runs");
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("no json: {}", String::from_utf8_lossy(&out.stderr)));
    v
}

fn argv_of(v: &Value) -> Vec<String> {
    v["argv"]
        .as_array()
        .expect("argv array")
        .iter()
        .map(|s| s.as_str().unwrap_or("").to_string())
        .collect()
}

/// A lane resumed by id keeps the lane shape — bypass, model, effort — and hands the host
/// `--resume <id>`; the first input `/moai agent` is not sent to a resumed conversation.
#[test]
fn a_lane_resume_with_an_id_passes_resume_and_skips_the_first_input() {
    let home = tempfile::TempDir::new().unwrap();
    let v = dry_run(
        home.path(),
        &[
            "glm",
            "-a",
            "--name",
            "agent-resume",
            "-r",
            "sess-123",
            "--dry-run",
        ],
    );
    let argv = argv_of(&v);
    assert!(argv.contains(&"--resume".to_string()), "{v}");
    let at = argv.iter().position(|a| a == "--resume").unwrap();
    assert_eq!(argv[at + 1], "sess-123", "the id follows --resume: {v}");
    assert!(
        argv.contains(&"--dangerously-skip-permissions".to_string()),
        "{v}"
    );
    assert!(argv.contains(&"--model".to_string()), "{v}");
    assert!(
        !argv.iter().any(|a| a == "/moai agent"),
        "no first input to a resumed conversation: {v}"
    );
    assert_eq!(v["name"], json!("agent-resume"), "{v}");
}

/// A bare `--resume` opens the host's session picker: the flag goes through with no id.
#[test]
fn a_bare_resume_opens_the_host_picker() {
    let home = tempfile::TempDir::new().unwrap();
    let v = dry_run(home.path(), &["cc", "--resume", "--dry-run"]);
    let argv = argv_of(&v);
    let count = argv.iter().filter(|a| *a == "--resume").count();
    assert_eq!(count, 1, "the picker flag has no id argument: {v}");
    assert!(
        !argv.contains(&"--continue".to_string()),
        "resume does not add --continue: {v}"
    );
}

/// A leader resumed by id keeps the leader shape and its session name.
#[test]
fn a_leader_resume_keeps_the_leader_name_and_bypass() {
    let home = tempfile::TempDir::new().unwrap();
    // An explicit `--name` beside `-l` is held the same way (D-3); the test's own name keeps it
    // free of the live leader session this machine runs.
    let v = dry_run(
        home.path(),
        &[
            "cc",
            "-l",
            "--name",
            "leader-test-resume",
            "-r",
            "sess-abc",
            "--dry-run",
        ],
    );
    let argv = argv_of(&v);
    assert!(
        argv.contains(&"--resume".to_string()) && argv.contains(&"sess-abc".to_string()),
        "{v}"
    );
    assert!(
        argv.contains(&"--dangerously-skip-permissions".to_string()),
        "{v}"
    );
    assert_eq!(v["name"], json!("leader-test-resume"), "{v}");
}

/// `--continue` passes `--continue` through.
#[test]
fn a_continue_passes_continue_to_the_host() {
    let home = tempfile::TempDir::new().unwrap();
    let v = dry_run(home.path(), &["cc", "--continue", "--dry-run"]);
    assert!(
        argv_of(&v).contains(&"--continue".to_string()),
        "{}",
        serde_json::to_string_pretty(&v).unwrap()
    );
}

/// `--resume` and `--continue` together are refused before anything starts.
#[test]
fn resume_and_continue_together_are_refused() {
    let home = tempfile::TempDir::new().unwrap();
    let out = Command::new(crate::common::MOAI_BIN)
        .current_dir(project())
        .env("HOME", home.path())
        .args(["cc", "-r", "sess-1", "--continue"])
        .output()
        .expect("moai runs");
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.contains("--resume") && text.contains("--continue"),
        "the refusal names both flags: {text}"
    );
}

/// A real launch through a stand-in claude records `--resume <id>` on the host command line.
#[test]
fn a_real_launch_records_the_resume_flag_in_the_host_argv() {
    let home = tempfile::TempDir::new().unwrap();
    let stand_in_dir = tempfile::TempDir::new().unwrap();
    stand_in(stand_in_dir.path());
    let status = bin(home.path(), stand_in_dir.path())
        .args(["glm", "-a", "--name", "agent-resume", "-r", "sess-live"])
        .status()
        .expect("moai runs");
    assert!(status.success());
    let log = fs::read_to_string(stand_in_dir.path().join("argv.log")).unwrap();
    assert!(log.contains("--resume"), "{log}");
    assert!(log.contains("sess-live"), "{log}");
}

/// A roleless resume is a plain launch of this folder: it lands in the host's own mode (the
/// `cc` default is auto), never in the role bypass — the role flags key the bypass, not the
/// resume mode (a bypass through `-r` alone would be a permission escalation).
#[test]
fn a_roleless_resume_stays_in_the_hosts_own_mode() {
    let home = tempfile::TempDir::new().unwrap();
    let by_id = dry_run(home.path(), &["cc", "-r", "sess-9", "--dry-run"]);
    let argv = argv_of(&by_id);
    assert!(
        argv.contains(&"--permission-mode".to_string()) && argv.contains(&"auto".to_string()),
        "the cc default stays auto: {by_id}"
    );
    assert!(
        !argv.contains(&"--dangerously-skip-permissions".to_string()),
        "no role bypass without a role flag: {by_id}"
    );
    let continued = dry_run(home.path(), &["cc", "--continue", "--dry-run"]);
    let argv = argv_of(&continued);
    assert!(
        argv.contains(&"--permission-mode".to_string())
            && !argv.contains(&"--dangerously-skip-permissions".to_string()),
        "--continue is a plain launch too: {continued}"
    );
}

/// The resume id names a session, never a flag: a value that starts with `-` is refused.
#[test]
fn a_resume_id_cannot_start_with_a_dash() {
    let home = tempfile::TempDir::new().unwrap();
    let out = Command::new(crate::common::MOAI_BIN)
        .current_dir(project())
        .env("HOME", home.path())
        .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
        .args(["cc", "--resume=--continue"])
        .output()
        .expect("moai runs");
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.contains("cannot start with") || !text.contains("--continue"),
        "the flag-shaped id is refused, not passed through: {text}"
    );
}

/// The saved models of the test HOME: the agent and leader rows of `claude`, each a supported
/// id of the support table.
fn write_saved_rows(home: &Path) {
    let config = home.join(".moai/config");
    fs::create_dir_all(&config).unwrap();
    // `user_launcher` returns the value of the `launcher` key, so the models live under it.
    // The agent row carries values the roleless defaults cannot produce, so this test also
    // proves the saved row was read at all.
    fs::write(
        config.join("launcher.yaml"),
        r#"{"launcher":{"models":{"claude":{"agent":{"model":"claude-haiku-5-5","effort":"xhigh"},"leader":{"model":"claude-opus-5-5","effort":"max"}}}}}"#,
    )
    .unwrap();
}

/// The `--model` and `--effort` values of a dry run.
fn model_and_effort(v: &Value) -> (String, String) {
    let argv = argv_of(v);
    let after = |flag: &str| {
        let at = argv
            .iter()
            .position(|a| a == flag)
            .unwrap_or_else(|| panic!("no {flag}: {v}"));
        argv[at + 1].clone()
    };
    (after("--model"), after("--effort"))
}

/// A resumed `-a -r` takes the model and effort a new `moai cc -a` takes: the saved agent row
/// (the review finding F1: it must not fall back to the roleless defaults).
#[test]
fn a_lane_resume_takes_the_model_and_effort_of_a_new_lane_launch() {
    let home = tempfile::TempDir::new().unwrap();
    write_saved_rows(home.path());
    let base = ["cc", "-a", "--name", "agent-resume", "--dry-run"];
    let new = dry_run(home.path(), &base);
    let resumed = dry_run(home.path(), &[&base[..], &["-r", "sess-123"]].concat());
    let saved = ("claude-haiku-5-5".to_string(), "xhigh".to_string());
    assert_eq!(model_and_effort(&new), saved, "{new}");
    assert_eq!(model_and_effort(&resumed), saved, "{resumed}");
    assert!(
        !resumed["notes"].to_string().contains("no role"),
        "a resumed lane session is not reported as roleless: {resumed}"
    );
}

/// A resumed `-l -r` takes the model and effort a new `moai cc -l` takes. Neither reads a saved
/// `leader` row (SPEC-20261124-launcher-retire-role-flags REQ-5, SPEC-20261125-agent-team-
/// session-names AC-5): `-l` keeps the flat entry or the host default.
#[test]
fn a_leader_resume_takes_the_model_and_effort_of_a_new_leader_launch() {
    let home = tempfile::TempDir::new().unwrap();
    write_saved_rows(home.path());
    let base = ["cc", "-l", "--name", "leader-test-resume", "--dry-run"];
    let new = dry_run(home.path(), &base);
    let resumed = dry_run(home.path(), &[&base[..], &["-r", "sess-abc"]].concat());
    let default = ("opus".to_string(), "medium".to_string());
    assert_eq!(model_and_effort(&new), default, "{new}");
    assert_eq!(model_and_effort(&resumed), default, "{resumed}");
}

/// A resumed lane whose name the launcher cannot know is refused: a resume never picks a new
/// lane name. The refusal shows the command to run again.
#[test]
fn a_lane_resume_without_a_known_name_is_refused_with_the_command_to_run() {
    let home = tempfile::TempDir::new().unwrap();
    for (resume, again) in [
        (
            &["-r", "sess-123"][..],
            "moai cc -a -r sess-123 --name agent-<name>",
        ),
        (&["-r"][..], "moai cc -a -r --name agent-<name>"),
        (&["--continue"][..], "moai cc -a -c --name agent-<name>"),
    ] {
        let out = Command::new(crate::common::MOAI_BIN)
            .current_dir(project())
            .env("HOME", home.path())
            .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
            .args(["cc", "-a"])
            .args(resume)
            .arg("--dry-run")
            .output()
            .expect("moai runs");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!out.status.success(), "{resume:?}: {said}");
        // The error is printed as JSON too, which escapes nothing in this command line.
        assert!(said.contains(again), "{resume:?}: {said}");
        assert!(!said.contains("\"argv\""), "{resume:?}: {said}");
    }
}

/// A resume value that is a lane name is that lane's name: no `--name` is needed and no other
/// name is picked.
#[test]
fn a_lane_resume_by_a_lane_name_keeps_that_name() {
    let home = tempfile::TempDir::new().unwrap();
    let v = dry_run(
        home.path(),
        &["cc", "-a", "-r", "agent-resume-by-name", "--dry-run"],
    );
    assert_eq!(v["name"], json!("agent-resume-by-name"), "{v}");
    let argv = argv_of(&v);
    let at = argv.iter().position(|a| a == "--name").expect("--name");
    assert_eq!(argv[at + 1], "agent-resume-by-name", "{v}");
}
