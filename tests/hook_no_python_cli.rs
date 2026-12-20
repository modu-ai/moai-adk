//! SPEC-20261218-python-hook-guard: `moai hook bash-boundary` refuses Python commands in a project
//! whose profile declares `work_flow.deny_python`, in every kind of session. Every case runs the
//! real binary against a temporary world: a primary checkout (a plain session) and a linked
//! worktree (a lane) of a MoAI project, under a temporary HOME. No command of a case is ever
//! executed: the hook only judges the text.
#![cfg(unix)]
mod common;

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The declared line of the cases; the denial must show it.
const DECLARED: &str = "No Python: user order, tools and tests are Rust and shell only";

/// REQ-4: the command word itself, with its version-suffixed forms.
const DIRECT: &[&str] = &[
    "python",
    "python2 x.py",
    "python3 -c 0",
    "/usr/bin/python3 x.py",
    "python3.12 x.py",
    "pythonw x.pyw",
    "pip install x",
    "pip3 install x",
    "pip3.11 list",
    "py -3 x.py",
    "FOO=1 python3 x.py",
];

/// REQ-5: the same command word behind a wrapper, a string, a substitution, a runner or a list.
const WRAPPED: &[&str] = &[
    "env FOO=1 python3 -c 0",
    "command python3 -c 0",
    "exec python3 x.py",
    "nohup python3 x.py &",
    "nice -n 5 python3 x.py",
    "time python3 x.py",
    "sudo python3 x.py",
    "sh -c 'python3 -c 0'",
    "bash -c \"echo hi; python3 -c 0\"",
    "zsh -c 'pip3 list'",
    "eval \"python3 -c 0\"",
    "echo $(python3 -c 0)",
    "echo `python3 -c 0`",
    "ls && python3 x.py",
    "ls || python3 x.py",
    "echo a; python3 x.py",
    "ls | python3",
    "echo x | xargs python3",
    "xargs -n1 python3 < list.txt",
    "find . -name '*.txt' -exec python3 {} \\;",
    "parallel python3 ::: a b",
    "'python3' -c 0",
    "py\"\"thon3 -c 0",
];

/// REQ-3, REQ-6: lines that hold a Python word without running it.
const NOT_RUN: &[&str] = &[
    "git log --grep python",
    "echo python3",
    "grep -r pip src/",
    "cat python.md",
    "ls pip",
    "echo 'run python3 later'",
    "cargo build",
    "git status",
    "xargs -n1 echo < python.txt",
    "find . -name 'python*' -print",
    "pytest -q",
    "pipx list",
    "pyenv versions",
    "python-config --libs",
    "pipenv --version",
];

#[derive(Clone, Copy, Debug)]
enum Session {
    /// The primary checkout of the project: a plain session.
    Primary,
    /// A linked worktree of the project: a lane.
    Lane,
}

struct World {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    primary: PathBuf,
    lane: PathBuf,
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

impl World {
    /// A project whose profile declares `deny_python` as the given text, or does not at all.
    fn new(declared: Option<&str>) -> World {
        let tmp = tempfile::Builder::new().prefix("hnp-").tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let primary = root.join("primary");
        for dir in [&home, &primary] {
            fs::create_dir_all(dir).unwrap();
        }
        git(&primary, &["init", "-q", "-b", "NeXT"]);
        fs::create_dir_all(moai_cli::state_root::path(&primary, "")).unwrap();
        let mut work_flow = json!({"flow": "m-flow", "integration_branch": "NeXT"});
        if let Some(text) = declared {
            work_flow["deny_python"] = json!(text);
        }
        let profile = json!({"schema_version": 2, "project_id": "demo", "work_flow": work_flow});
        fs::write(
            moai_cli::state_root::path(&primary, "project.yaml"),
            format!("{profile}\n"),
        )
        .unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        git(&primary, &["add", "-A"]);
        git(&primary, &["commit", "-q", "-m", "fixture"]);
        let lane = root.join("wt-lane");
        git(
            &primary,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane/own",
                lane.to_str().unwrap(),
            ],
        );
        World {
            _tmp: tmp,
            home,
            primary,
            lane,
        }
    }

    fn folder(&self, s: Session) -> &Path {
        match s {
            Session::Primary => &self.primary,
            Session::Lane => &self.lane,
        }
    }

    /// The deny reason of the hook for one Bash command, or `None` for no decision. `agent` adds
    /// the `agent_id` a subagent's call carries.
    fn reason(&self, s: Session, command: &str, agent: bool) -> Option<String> {
        let cwd = self.folder(s);
        let mut input = json!({
            "session_id": "fixture",
            "cwd": cwd,
            "permission_mode": "default",
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "tool_input": { "command": command },
        });
        if agent {
            input["agent_id"] = json!("subagent-fixture");
            input["agent_type"] = json!("moai-impl");
        }
        let mut child = Command::new(common::MOAI_BIN)
            .args(["hook", "bash-boundary"])
            .current_dir(cwd)
            .env("HOME", &self.home)
            .env_remove("CLAUDE_PROJECT_DIR")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        common::feed_stdin(&mut child, input.to_string().as_bytes());
        let out = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let what = format!("{s:?} agent={agent}: {command:?}");
        assert_eq!(out.status.code(), Some(0), "exit code for {what}: {stderr}");
        assert!(stderr.is_empty(), "stderr for {what}: {stderr}");
        if stdout.trim().is_empty() {
            return None;
        }
        let value: Value = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|e| panic!("stdout for {what} is not JSON ({e}): {stdout}"));
        let inner = &value["hookSpecificOutput"];
        assert_eq!(inner["permissionDecision"], "deny", "{what}");
        Some(
            inner["permissionDecisionReason"]
                .as_str()
                .unwrap()
                .to_owned(),
        )
    }
}

fn class_of(reason: &str) -> &str {
    reason
        .strip_prefix("moai-boundary/")
        .and_then(|rest| rest.split(':').next())
        .unwrap_or_else(|| panic!("a boundary reason: {reason}"))
}

/// AC-3 (REQ-4, REQ-5): every case is denied as `no-python` in a plain session, a lane and a
/// subagent call of each.
fn assert_denied(w: &World, commands: &[&str]) {
    for command in commands {
        for (s, agent) in [
            (Session::Primary, false),
            (Session::Lane, false),
            (Session::Primary, true),
            (Session::Lane, true),
        ] {
            let reason = w
                .reason(s, command, agent)
                .unwrap_or_else(|| panic!("{command:?} must be denied ({s:?}, agent={agent})"));
            assert_eq!(class_of(&reason), "no-python", "{command:?}: {reason}");
        }
    }
}

/// AC-3 (REQ-4).
#[test]
fn no_python_ac3_the_command_word_is_denied_in_every_kind_of_session() {
    assert_denied(&World::new(Some(DECLARED)), DIRECT);
}

/// AC-3 (REQ-5).
#[test]
fn no_python_ac3_a_wrapped_command_word_is_denied_too() {
    assert_denied(&World::new(Some(DECLARED)), WRAPPED);
}

/// AC-2 (REQ-6): a Python word that nothing runs is no reason to deny.
#[test]
fn no_python_ac2_a_word_that_nothing_runs_passes_with_the_declaration_on() {
    let w = World::new(Some(DECLARED));
    for command in NOT_RUN {
        for (s, agent) in [(Session::Primary, false), (Session::Lane, true)] {
            assert_eq!(
                w.reason(s, command, agent),
                None,
                "{command:?} must pass ({s:?}, agent={agent})"
            );
        }
    }
}

/// AC-2 (REQ-3): with no declaration the hook answers as before, whatever the command.
#[test]
fn no_python_ac2_without_the_declaration_nothing_is_denied() {
    let w = World::new(None);
    for command in DIRECT.iter().chain(WRAPPED).chain(NOT_RUN) {
        for (s, agent) in [
            (Session::Primary, false),
            (Session::Lane, false),
            (Session::Lane, true),
        ] {
            assert_eq!(
                w.reason(s, command, agent),
                None,
                "{command:?} must pass with no declaration ({s:?}, agent={agent})"
            );
        }
    }
}

/// AC-4 (REQ-7): the denial names the class and shows the declared text.
#[test]
fn no_python_ac4_the_denial_shows_the_declared_text() {
    let w = World::new(Some(DECLARED));
    let reason = w.reason(Session::Lane, "python3 -c 0", false).unwrap();
    assert!(reason.starts_with("moai-boundary/no-python: "), "{reason}");
    assert!(reason.contains(DECLARED), "{reason}");
}

/// AC-4 (REQ-7): a long text is cut, and a secret-shaped text is not repeated at all.
#[test]
fn no_python_ac4_a_long_or_secret_shaped_text_is_cut_or_left_out() {
    let long = format!("No Python {}", "x".repeat(150));
    let w = World::new(Some(&long));
    let reason = w.reason(Session::Primary, "python3", false).unwrap();
    assert_eq!(class_of(&reason), "no-python", "{reason}");
    assert!(!reason.contains(&long), "{reason}");
    assert!(reason.contains('…'), "{reason}");

    let secret = "token sk-abcdefghijklmnopqrstuvwxyz0123 must not show";
    let w = World::new(Some(secret));
    let reason = w.reason(Session::Primary, "python3", false).unwrap();
    assert_eq!(class_of(&reason), "no-python", "{reason}");
    assert!(!reason.contains("sk-"), "{reason}");
}
