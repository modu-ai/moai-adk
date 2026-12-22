//! SPEC-20261210-card-check-actions REQ-3 (D-6): the tool-preflight rule that lets a lane session
//! push only a plain `candidate/**` branch. Every case runs the real binary in a temporary
//! repository with a temporary HOME; the session registry entries are written by
//! `session-register`, so what the rule reads is what a lane really has.
#![cfg(unix)]
mod common;

use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;
const LANE: &str = "0000000a-0000-4000-8000-00000000000a";
const LEADER: &str = "0000000b-0000-4000-8000-00000000000b";
const PLAIN: &str = "0000000c-0000-4000-8000-00000000000c";

struct Repo {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}

fn repo() -> Repo {
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap().join("demo");
    fs::create_dir_all(root.join("home")).unwrap();
    let git = |args: &[&str]| {
        let out = common::git::command()
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .arg("-C")
            .arg(&root)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    fs::write(root.join("a.txt"), "a\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "first"]);
    let r = Repo { _tmp: tmp, root };
    r.register("agent-fixture", LANE, "agent");
    r.register("leader-fixture", LEADER, "leader");
    r
}

impl Repo {
    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn register(&self, name: &str, session: &str, mode: &str) {
        let out = Command::new(BIN)
            .args(["session-register"])
            .arg(&self.root)
            .args(["--name", name, "--mode", mode])
            .current_dir(&self.root)
            .env("HOME", self.home())
            .env("CLAUDE_CODE_SESSION_ID", session)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
    }

    /// The tool-preflight verdict for a Bash line typed by `session`.
    fn verdict(&self, session: &str, command: &str) -> (i32, String) {
        let input: Value = json!({
            "session_id": session,
            "cwd": self.root,
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "tool_input": { "command": command },
        });
        let mut child = Command::new(BIN)
            .args([
                "hook-dispatch",
                "--host",
                "claude",
                "--event",
                "tool-preflight",
            ])
            .current_dir(&self.root)
            .env("HOME", self.home())
            .env_remove("CLAUDE_CODE_SESSION_ID")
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
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }

    fn denied(&self, session: &str, command: &str) -> bool {
        let (code, stdout) = self.verdict(session, command);
        code == 0 && stdout.contains("\"permissionDecision\":\"deny\"")
    }

    fn allowed(&self, session: &str, command: &str) -> bool {
        let (code, stdout) = self.verdict(session, command);
        code == 0 && !stdout.contains("\"permissionDecision\"")
    }
}

#[test]
fn a_lane_session_pushes_only_a_plain_candidate_branch() {
    let r = repo();
    // The candidate push exists only in a project on `actions` (REQ-7).
    r.set_card_check(Some("actions"));
    assert!(
        r.allowed(
            LANE,
            "git push origin HEAD:candidate/C-1-0123456789ab-from-fedcba098765"
        ),
        "the candidate push is allowed"
    );
    for line in [
        "git push origin HEAD:NeXT",
        "git push origin HEAD:release/v4.2650.0",
        "git push origin HEAD:v4",
        "git push --force origin HEAD:candidate/C-1-x",
        "git push origin :candidate/C-1-x",
        "git push upstream HEAD:candidate/C-1-x",
        "git push",
    ] {
        assert!(r.denied(LANE, line), "{line}");
    }
    // The refusal says what the lane may push.
    let (_, stdout) = r.verdict(LANE, "git push origin HEAD:NeXT");
    assert!(stdout.contains("candidate/"), "{stdout}");
}

#[test]
fn a_session_that_is_not_a_lane_is_not_judged_by_this_rule() {
    let r = repo();
    // The leader entry and a session with no entry push as they did before this rule.
    for session in [LEADER, PLAIN] {
        assert!(
            r.allowed(session, "git push origin HEAD:NeXT"),
            "{session} is not a lane"
        );
    }
}

#[test]
fn a_lane_session_runs_every_other_command_as_before() {
    let r = repo();
    for line in [
        "git status",
        "git commit -m x",
        "git log origin/NeXT",
        "echo git push origin HEAD:NeXT",
    ] {
        assert!(r.allowed(LANE, line), "{line}");
    }
}

impl Repo {
    /// Writes the project profile with `work_flow.card_check` set to `card_check` (no key when
    /// `None`), the file the rule reads (SPEC-20261210-card-check-actions REQ-7, D-5).
    fn set_card_check(&self, card_check: Option<&str>) {
        let setting = card_check
            .map(|v| format!(", \"card_check\": \"{v}\""))
            .unwrap_or_default();
        let text = format!(
            "{{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
             \"tools\": [\"rust\"], \"development_methods\": [\"tdd\"], \"hosts\": [\"claude\"], \
             \"work_flow\": {{\"flow\": \"next-flow\", \"integration_branch\": \"main\"{setting}}}}}"
        );
        let file = moai_cli::state_root::path(&self.root, "project.yaml");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

/// REQ-7: the candidate push exists only in a project on `actions`. A project with the key
/// `local`, with no key and with no profile at all refuses a lane's candidate push and says why;
/// `actions` allows it as before, and every other push stays refused whatever the setting is.
#[test]
fn a_lane_candidate_push_is_allowed_only_when_card_check_is_actions() {
    let r = repo();
    let candidate = "git push origin HEAD:candidate/C-1-0123456789ab-from-fedcba098765";
    // No profile: the default is the local check.
    assert!(r.denied(LANE, candidate), "no profile");
    let (_, stdout) = r.verdict(LANE, candidate);
    assert!(stdout.contains("work_flow.card_check"), "{stdout}");
    assert!(stdout.contains("moai check affected --card"), "{stdout}");

    r.set_card_check(None);
    assert!(r.denied(LANE, candidate), "key absent");
    r.set_card_check(Some("local"));
    assert!(r.denied(LANE, candidate), "local");
    r.set_card_check(Some("actions"));
    assert!(r.allowed(LANE, candidate), "actions");

    // The other pushes stay refused on `actions`, and the leader and a plain session are never
    // judged by this rule on `local`.
    assert!(r.denied(LANE, "git push origin HEAD:NeXT"), "actions, NeXT");
    r.set_card_check(Some("local"));
    for session in [LEADER, PLAIN] {
        assert!(r.allowed(session, "git push origin HEAD:NeXT"), "{session}");
    }
}
