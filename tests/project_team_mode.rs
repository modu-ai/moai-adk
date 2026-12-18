//! SPEC-20261218-project-team-mode: `/moai project` asks solo or team once the local flow is
//! picked, and asks whether the card check runs on GitHub Actions. A team pick records
//! `work_flow.team_mode` and the integration branch `next/<name>`; the leader text names the pull
//! request to the default branch after a landing. The text tests read the PROJECT workflow, the
//! question bank and the leader route as files; the plan tests run `project-plan` and
//! `project-apply` with the built binary in a temporary repository and a temporary HOME.

#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::PROJECT_STATE_DIR;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The three skill texts, compiled in: the build reruns when one changes.
const PROJECT: &str = include_str!("../skills/moai/workflows/project.md");
const BANK: &str = include_str!("../skills/moai/references/internal/interview.md");
const LEADER: &str = include_str!("../skills/moai/workflows/leader.md");

/// The table row of the bank whose first cell is `name`.
fn bank_row(name: &str) -> String {
    let head = format!("| {name} |");
    BANK.lines()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no row {name:?} in {BANK}"))
        .to_string()
}

/// A temporary git project with a temporary HOME; `moai` runs inside it.
struct Fx {
    home: TempHome,
    repo: tempfile::TempDir,
}

impl Fx {
    fn new() -> Self {
        let fx = Fx {
            home: TempHome::new(),
            repo: tempfile::Builder::new()
                .prefix("moai-test-team-mode-")
                .tempdir()
                .unwrap(),
        };
        let init = Command::new("git")
            .args(["init", "-q", "-b", "main"])
            .arg(fx.repo.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(init.status.success(), "git init failed");
        assert!(fx.repo.path().join(".git").exists(), "no repository");
        fx
    }

    fn moai(&self, args: &[&str], stdin: &Value) -> Value {
        let mut cmd = self.home.command(args);
        cmd.current_dir(self.repo.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("run moai");
        common::feed_stdin(&mut child, stdin.to_string().as_bytes());
        let out = child.wait_with_output().expect("wait for moai");
        let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "{args:?}: no envelope: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(envelope["ok"], json!(true), "{args:?}: {envelope}");
        envelope["result"].clone()
    }

    fn repo_arg(&self) -> &str {
        self.repo.path().to_str().unwrap()
    }

    /// Step 4 of the route: `project-plan`, then `project-apply` of the plan as printed.
    /// Answers the plan.
    fn apply(&self, profile: &Value) -> Value {
        let plan = self.moai(&["project-plan", self.repo_arg()], profile);
        let digest = plan["plan_digest"].as_str().expect("a digest").to_string();
        self.moai(
            &[
                "project-apply",
                self.repo_arg(),
                "--plan-digest",
                &digest,
                "--permission-reference",
                "approved-by-test",
            ],
            &plan,
        );
        plan
    }

    fn profile_path(&self) -> PathBuf {
        self.repo
            .path()
            .join(PROJECT_STATE_DIR)
            .join("project.yaml")
    }

    /// The `work_flow` object the applied profile file holds.
    fn work_flow(&self) -> Value {
        let text = fs::read_to_string(self.profile_path()).expect("the applied profile");
        // The profile file is JSON, which is also valid YAML.
        let file: Value = serde_json::from_str(&text).expect("a profile");
        file["work_flow"].clone()
    }
}

fn profile(work_flow: Value) -> Value {
    json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Fixture",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "work_flow": work_flow,
    })
}

/// AC-1 (REQ-1, REQ-4): the bank lists the solo-or-team row with solo first and recommended, and
/// the PROJECT workflow puts it into the first follow-up call, which stays at three questions.
#[test]
fn interview_lists_team_row() {
    let row = bank_row("Solo or team");
    let solo = row.find("Solo (recommended)").expect("solo is recommended");
    let team = row.find("Team").expect("a team option");
    assert!(solo < team, "solo comes first: {row}");
    assert!(row.contains("`work_flow.team_mode`"), "{row}");
    assert!(row.contains("`next/<name>`"), "{row}");
    assert!(row.contains("git config user.name"), "{row}");

    let step = PROJECT
        .lines()
        .find(|l| l.contains("NeXT-Flow follow-up (SPEC-20261126-project-next-flow-setup)"))
        .expect("the follow-up step");
    assert!(
        step.contains("Solo or team"),
        "the first call names the row: {step}"
    );
    assert!(
        step.contains("three questions or fewer"),
        "the call limit stays: {step}"
    );
}

/// AC-2 (REQ-2, REQ-3): a team plan writes `integration_branch` `next/<name>` and `team_mode`
/// true; an answer set without them leaves the branch as the profile held it and adds no key. The
/// bank says that a name that cannot be derived is typed or nothing is recorded.
#[test]
fn team_pick_records_branch_and_flag() {
    let team = Fx::new();
    team.apply(&profile(json!({
        "flow": "next-flow", "integration_branch": "next/ada-lovelace", "team_mode": true,
    })));
    let kept = team.work_flow();
    assert_eq!(
        kept["integration_branch"],
        json!("next/ada-lovelace"),
        "{kept}"
    );
    assert_eq!(kept["team_mode"], json!(true), "{kept}");

    let unnamed = Fx::new();
    unnamed.apply(&profile(json!({
        "flow": "next-flow", "integration_branch": "NeXT",
    })));
    let kept = unnamed.work_flow();
    assert_eq!(kept["integration_branch"], json!("NeXT"), "{kept}");
    assert!(kept.get("team_mode").is_none(), "{kept}");

    let row = bank_row("Solo or team");
    assert!(
        row.contains("records nothing"),
        "an underivable name records nothing: {row}"
    );
}

/// AC-3 (REQ-4): the plan of a solo pick is the plan of a profile that never held the key: the
/// same answers apply, and a second plan of them reads `unchanged`.
#[test]
fn solo_pick_changes_nothing() {
    let solo = Fx::new();
    let answers = profile(json!({"flow": "next-flow", "integration_branch": "NeXT"}));
    solo.apply(&answers);
    let before = fs::read(solo.profile_path()).unwrap();
    let again = solo.moai(&["project-plan", solo.repo_arg()], &answers);
    assert_eq!(again["action"], json!("unchanged"), "{again}");
    let after = fs::read(solo.profile_path()).unwrap();
    assert_eq!(before, after, "the profile file moved");
    let kept = solo.work_flow();
    assert!(kept.get("team_mode").is_none(), "{kept}");
    assert_eq!(kept["integration_branch"], json!("NeXT"), "{kept}");
}

/// AC-5 (REQ-7): the leader route tells the leader, for a team profile, to name the pull request
/// to the default branch after a landing, and says no command opens it.
#[test]
fn leader_text_names_main_pr() {
    let text = LEADER;
    let line = text
        .lines()
        .find(|l| l.contains("gh pr create --base main --head"))
        .expect("the leader text names the pull request step");
    assert!(line.contains("`work_flow.team_mode`"), "{line}");
    assert!(line.contains("integration branch"), "{line}");
    assert!(line.contains("landing"), "{line}");
}

/// AC-6 (REQ-8): the bank carries the Actions question with its condition and its plain-words
/// cost note, and the answer's key.
#[test]
fn interview_lists_actions_row() {
    let row = bank_row("Card check on Actions");
    assert!(row.contains("GitHub remote"), "{row}");
    assert!(row.contains("`gh` login"), "{row}");
    assert!(row.contains("public repositories run free"), "{row}");
    assert!(row.contains("Actions minutes"), "{row}");
    assert!(row.contains("`work_flow.card_check`"), "{row}");
    assert!(
        PROJECT.contains("Card check on Actions"),
        "the second call names the row"
    );
}
