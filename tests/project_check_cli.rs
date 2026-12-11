//! `project-check` (SPEC-20261122-project-ci-design REQ-5): the local check of a project, run
//! through the binary in temporary folders with a temporary HOME of its own. The library is
//! tested in `project_check_lib.rs`; here the answer's shape and the exit behaviour are.

mod common;
use common::home::TempHome;
use serde_json::{json, Value};
use std::{fs, process::Output};
use tempfile::TempDir;

fn project(checks: Value) -> TempDir {
    let root = TempDir::new().unwrap();
    let profile = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small tool",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "checks": checks
    });
    let path = root
        .path()
        .join(moai_cli::state_root::rel(root.path(), "project.yaml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(&profile).unwrap()).unwrap();
    root
}

/// The folder of the machine's Git for Windows `sh`. `TempHome::command` pins a Windows child's
/// PATH to git's own folder (`...\Git\cmd`) and the system folders, which hold no `sh`, so the
/// declared commands of a project check — shell commands — would not start (exit 127). The
/// `sh` sits in `bin` or `usr\bin` of the Git folder above the one `git.exe` is in.
#[cfg(windows)]
fn sh_dir() -> std::path::PathBuf {
    let git = common::git::git_executable();
    git.ancestors()
        .skip(1)
        .take(3)
        .flat_map(|dir| [dir.join("bin"), dir.join("usr").join("bin")])
        .find(|dir| dir.join("sh.exe").is_file())
        .expect("a Git for Windows `sh` beside the git on PATH")
}

/// A `project-check` child with a temporary HOME. On Windows its PATH also reaches the `sh` the
/// declared commands run in.
#[cfg(windows)]
fn check_command(args: &[&str]) -> std::process::Command {
    let mut command = TempHome::new().command(args);
    command.env("PATH", common::git::path_env_with(&[sh_dir().as_path()]));
    command
}

#[cfg(not(windows))]
fn check_command(args: &[&str]) -> std::process::Command {
    TempHome::new().command(args)
}

fn run(args: &[&str]) -> Output {
    check_command(args).output().unwrap()
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON: {e}\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// The answer names every step, ends with one summary line and says PASS.
#[test]
fn the_check_runs_the_declared_commands_and_answers_in_one_summary() {
    let root = project(json!([
        {"id": "build", "command": "echo one >> out.txt"},
        {"id": "test", "command": "echo two >> out.txt"}
    ]));
    let out = run(&["project-check", root.path().to_str().unwrap()]);
    let v = envelope(&out);
    assert_eq!(v["operation"], "project.check", "{v}");
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["result"]["result"], "PASS", "{v}");
    assert_eq!(
        v["result"]["summary"], "project-check build=0 test=0 result=PASS",
        "{v}"
    );
    assert_eq!(
        fs::read_to_string(root.path().join("out.txt")).unwrap(),
        "one\ntwo\n"
    );
}

/// A failing step makes the answer FAIL, as `check affected` answers: the envelope is ok and the
/// summary line carries the result; every step still ran.
#[test]
fn a_failing_step_is_a_fail_answer_and_every_step_still_ran() {
    let root = project(json!([
        {"id": "lint", "command": "exit 4"},
        {"id": "test", "command": "touch ran"}
    ]));
    let out = run(&["project-check", root.path().to_str().unwrap()]);
    let v = envelope(&out);
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["result"]["result"], "FAIL", "{v}");
    assert_eq!(
        v["result"]["summary"], "project-check lint=4 test=0 result=FAIL",
        "{v}"
    );
    assert!(root.path().join("ran").exists());
}

/// A project with no declared checks is refused with the plain explanation and the operation
/// named; nothing is run.
#[test]
fn a_project_without_declared_checks_is_refused_in_plain_words() {
    let root = project(Value::Null);
    let out = run(&["project-check", root.path().to_str().unwrap()]);
    let v = envelope(&out);
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["operation"], "project.check", "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no declared checks"),
        "{v}"
    );
}

/// The run does not read git's repository variables from the caller's environment: a check
/// that runs `git` sees the project's own repository. The variable is set on the child only.
#[test]
fn the_steps_see_the_project_repository_not_the_callers() {
    let root = project(json!([
        {"id": "where", "command": "printf '%s' \"${GIT_DIR-unset}\" > git_dir.txt"}
    ]));
    let out = check_command(&["project-check", root.path().to_str().unwrap()])
        .env("GIT_DIR", "/nonexistent")
        .output()
        .unwrap();
    let v = envelope(&out);
    assert_eq!(v["result"]["result"], "PASS", "{v}");
    assert_eq!(
        fs::read_to_string(root.path().join("git_dir.txt")).unwrap(),
        "unset"
    );
}

/// The per-command limit is an option, and a command that hangs is stopped by it.
#[test]
fn the_limit_option_stops_a_hanging_command() {
    let root = project(json!([{"id": "hang", "command": "sleep 30"}]));
    let started = std::time::Instant::now();
    let out = run(&[
        "project-check",
        root.path().to_str().unwrap(),
        "--timeout-secs",
        "1",
    ]);
    assert!(started.elapsed().as_secs() < 20);
    let v = envelope(&out);
    assert_eq!(v["result"]["steps"][0]["timed_out"], true, "{v}");
    assert_eq!(v["result"]["result"], "FAIL", "{v}");
}
