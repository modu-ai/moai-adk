//! `moai card ci-check` (SPEC-20261210-card-check-actions): the guard clauses of the lane's
//! Actions card check, the local-setting refusal, the branch-name rule and the local fallback.
//!
//! Every command runs against a temporary HOME and a temporary git repository; the real home
//! folder, the real session registry and the network are never read or written. The Actions
//! wait and the receipt of a real run are pinned by the unit tests of `src/card/ci_check.rs`
//! (an injected transport, an injected clock and a stand-in `gh`); this module pins what the
//! wired command refuses and how its fallback runs the local check.
#![cfg(unix)]

// check-affected: when-changed src/card/ci_check.rs
use crate::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const WORKFLOW_FILE: &str = ".github/workflows/candidate.yml";

/// A well-formed host session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

/// The project profile: the work-flow settings a lane has, with `card_check` only when the
/// caller names one.
fn profile(card_check: Option<&str>) -> Vec<u8> {
    let setting = card_check
        .map(|v| format!(", \"card_check\": \"{v}\""))
        .unwrap_or_default();
    format!(
        "{{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
         \"tools\": [\"rust\"], \"development_methods\": [\"tdd\"], \"hosts\": [\"claude\"], \
         \"work_flow\": {{\"flow\": \"next-flow\", \"integration_branch\": \"main\"{setting}}}}}"
    )
    .into_bytes()
}

struct World {
    home: TempHome,
    project: PathBuf,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git_in(&project, &["add", "-A"]);
    git_in(&project, &["commit", "-q", "-m", "first"]);
    let w = World { home, project };
    w.set_profile(None);
    w
}

fn git_out(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {:?}", out.stderr);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

impl World {
    fn set_profile(&self, card_check: Option<&str>) {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, profile(card_check)).unwrap();
    }

    fn run(&self, session: Option<&str>, extra: &[(&str, &str)], args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        for (name, value) in extra {
            cmd.env(name, value);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(session, &[], &all)
    }

    /// A session-registry entry of `session`, as `session-register --mode` writes it.
    fn lane(&self, name: &str, session: &str, mode: &str) {
        let out = self.run(
            Some(session),
            &[],
            &[
                "session-register",
                self.project.to_str().unwrap(),
                "--name",
                name,
                "--mode",
                mode,
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    /// `moai card take C-1` as `session`, in this fixture worktree: the card is readied first,
    /// because `take` accepts a `ready` card only.
    fn take(&self, session: &str) {
        let out = self.card(Some(session), &["ready", "C-1"]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let out = self.card(
            Some(session),
            &[
                "take",
                "C-1",
                "--scope",
                "a.txt",
                "--worktree",
                self.project.to_str().unwrap(),
                "--branch",
                "ci-check-fixture",
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    /// `moai card ci-check C-1 --generation <g>` as `session`, with `extra` env and `args` more.
    fn ci_check(
        &self,
        session: Option<&str>,
        generation: &str,
        extra: &[(&str, &str)],
        args: &[&str],
    ) -> Output {
        let mut all = vec!["card", "ci-check", "C-1", "--generation", generation];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(session, extra, &all)
    }

    fn head(&self) -> String {
        git_out(&self.project, &["rev-parse", "HEAD"])
    }
}

fn text(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(out)))
}

fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["operation"], json!("card"), "{v}");
    v["result"].clone()
}

fn refusal(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"].as_str().unwrap().to_string()
}

/// A fake local check for the fallback seam: records its arguments and the session variable it
/// saw, then writes the summary line the verdict names.
fn seam_script(dir: &std::path::Path) -> PathBuf {
    let script = dir.join("fake-check.sh");
    fs::write(
        &script,
        "#!/bin/sh\n\
         {\n\
         printf '%s|%s|%s|%s\\n' \"$1\" \"$2\" \"$3\" \"$4\"\n\
         if [ -n \"$CLAUDE_CODE_SESSION_ID\" ]; then echo session-set; else echo session-unset; fi\n\
         } > \"$MOAI_CI_SEAM_LOG\"\n\
         mkdir -p \"$4\"\n\
         printf 'check-affected base=%.12s head=%.12s targets=1 scans=none selection=card test=0 result=%s\\n' \\\n\
         \"$2\" \"$3\" \"$MOAI_CI_SEAM_VERDICT\" > \"$4/summary.txt\"\n\
         exit 0\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    script
}

#[test]
fn a_session_that_is_not_a_lane_is_refused() {
    let w = world();
    // No host variable carries a session id: the refusal names the rule and the variables.
    let out = w.ci_check(None, "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("no host session id"), "{message}");
    assert!(message.contains("lane"), "{message}");
    assert!(message.contains("CLAUDE_CODE_SESSION_ID"), "{message}");

    // A session id the registry holds no live `agent` entry for: the same rule, its own words.
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("no live `agent` entry"), "{message}");
    assert!(message.contains("D-6"), "{message}");

    // A leader entry is refused like no entry: only `agent` is a lane (D-6).
    w.lane("leader-x", &sid(2), "leader");
    let before = w.home.snapshot();
    let out = w.ci_check(Some(&sid(2)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("registered as `leader`"), "{message}");
    assert_eq!(w.home.snapshot(), before, "nothing was written");
}

#[test]
fn a_card_not_held_by_this_session_at_the_generation_is_refused() {
    let w = world();
    // The card exists but nobody holds it: the fence answers, whatever the generation.
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "checked on Actions", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("not held by this session"), "{message}");
    assert!(message.contains("has no reservation"), "{message}");

    // Another generation was never issued.
    w.take(&sid(1));
    let out = w.ci_check(Some(&sid(1)), "2", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("not held by this session"), "{message}");
    assert!(message.contains("never issued"), "{message}");

    // Another lane session holds nothing: the holder is the session's own id.
    w.lane("agent-b", &sid(3), "agent");
    let out = w.ci_check(Some(&sid(3)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("not held by this session"), "{message}");

    // A `#number` name is refused before the ledger is read.
    let mut numbered = vec!["card", "ci-check", "#1", "--generation", "1"];
    numbered.extend_from_slice(&["--project", w.project.to_str().unwrap()]);
    let out = w.run(Some(&sid(1)), &[], &numbered);
    let message = refusal(&out);
    assert!(
        message.contains("name the card by its C-number"),
        "{message}"
    );
}

#[test]
fn a_project_whose_card_check_is_not_actions_refuses_the_command() {
    let w = world();
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "checked on Actions", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    w.take(&sid(1));
    // The key is absent: the default is the local check (REQ-7), and the refusal names the
    // local evidence.
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(
        message.contains("runs locally per the project setting"),
        "{message}"
    );
    assert!(message.contains("moai check affected --card"), "{message}");
    assert!(message.contains("REQ-7"), "{message}");

    // The key set to `local` is the same refusal (D-5).
    w.set_profile(Some("local"));
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(
        message.contains("runs locally per the project setting"),
        "{message}"
    );
}

/// The fallback (REQ-5): the workflow file is not in the pushed tree, so the command says so and
/// runs the local check through the seam — its receipt lands in the worktree in the local shape,
/// with no runner word, and a PASS answers while a FAIL is the command's failure.
#[test]
fn without_the_workflow_file_the_command_falls_back_to_the_local_check() {
    let w = world();
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "checked on Actions", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    w.take(&sid(1));
    // The setting is only turned on after the take, so the fixture's profile stays one the
    // ledger commands read too.
    w.set_profile(Some("actions"));
    let seam = seam_script(w.home.path());
    let log = w.home.path().join("seam-log.txt");
    let head = w.head();
    let base = head.clone();

    // PASS: exit 0, the answer names the fallback and the local receipt, the seam ran in the
    // worktree with the range and the receipt folder, and the session id was unset for it.
    let out = w.ci_check(
        Some(&sid(1)),
        "1",
        &[
            ("MOAI_TEST_CI_CHECK", seam.to_str().unwrap()),
            ("MOAI_CI_SEAM_LOG", log.to_str().unwrap()),
            ("MOAI_CI_SEAM_VERDICT", "PASS"),
        ],
        &["--base", &base],
    );
    let r = result(&out);
    assert_eq!(r["action"], json!("ci-check"), "{r}");
    assert_eq!(r["outcome"], json!("fallback"), "{r}");
    assert_eq!(r["runner"], json!("local"), "{r}");
    assert_eq!(r["pushed"], json!(false), "{r}");
    assert!(
        r["fallback_reason"]
            .as_str()
            .unwrap()
            .contains(WORKFLOW_FILE),
        "{r}"
    );
    let receipt = w
        .project
        .join(format!("target/check-affected-{}", &head[..12]))
        .join("summary.txt");
    let line = fs::read_to_string(&receipt).unwrap();
    assert!(line.ends_with("result=PASS\n"), "{line}");
    assert!(
        !line.contains("runner="),
        "the local receipt names no runner: {line}"
    );
    assert_eq!(r["receipt"], json!(receipt.to_string_lossy()), "{r}");
    let seam_seen = fs::read_to_string(&log).unwrap();
    let mut lines = seam_seen.lines();
    assert_eq!(
        lines.next().unwrap(),
        format!("{}|{base}|{head}|{}", w.project.display(), {
            w.project
                .join(format!("target/check-affected-{}", &head[..12]))
                .display()
        }),
        "{seam_seen}"
    );
    assert_eq!(lines.next().unwrap(), "session-unset", "{seam_seen}");

    // FAIL: the receipt keeps the verdict, the command exits non-zero and quotes the line.
    let out = w.ci_check(
        Some(&sid(1)),
        "1",
        &[
            ("MOAI_TEST_CI_CHECK", seam.to_str().unwrap()),
            ("MOAI_CI_SEAM_LOG", log.to_str().unwrap()),
            ("MOAI_CI_SEAM_VERDICT", "FAIL"),
        ],
        &["--base", &base],
    );
    let message = refusal(&out);
    assert!(message.contains("does not say PASS"), "{message}");
    assert!(message.contains("result=FAIL"), "{message}");
    let line = fs::read_to_string(&receipt).unwrap();
    assert!(line.ends_with("result=FAIL\n"), "{line}");
}

/// The branch-name rule (D-1, D-3) the command pushes under: the range is read from the name,
/// and a name the remote already holds is waited for, never pushed again.
#[test]
fn the_branch_name_carries_the_range_and_a_held_name_is_not_pushed_again() {
    let head = "0123456789abcdef0123456789abcdef01234567";
    let base = "fedcba0987654321fedcba0987654321fedcba09";
    let name = moai_cli::card::ci_check::branch_name("C-960", head, base);
    assert_eq!(name, "candidate/C-960-0123456789ab-from-fedcba098765");
    // D-3: the exact name on the remote means "wait for that run".
    let listing = format!("ffffffffffffffffffffffffffffffffffffffff\trefs/heads/{name}\n");
    assert!(moai_cli::card::ci_check::branch_on_remote(&listing, &name));
    assert!(!moai_cli::card::ci_check::branch_on_remote("", &name));
    // The runner word of the Actions receipt (D-2) stands before the result word.
    let line = "check-affected base=fedcba098765 head=0123456789ab targets=1 test=0 result=PASS";
    let got =
        moai_cli::card::ci_check::insert_runner_word(line, moai_cli::card::ci_check::RUNNER_WORD)
            .unwrap();
    assert!(got.ends_with(" runner=actions-linux result=PASS"), "{got}");
}

#[test]
fn the_usage_errors_are_refused_before_anything_is_read() {
    let home = TempHome::new();
    let project = home.project("demo").to_str().unwrap().to_string();
    let run = |extra: &[&str]| {
        let mut args = vec!["card", "ci-check", "C-1", "--generation", "1"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--project", project.as_str()]);
        home.command(&args).output().unwrap()
    };
    // A timeout outside 1..=120 minutes is a usage error (exit 2), before the ledger is read.
    for bad in [
        vec!["--timeout", "0"],
        vec!["--timeout", "121"],
        vec!["--timeout", "x"],
        vec!["--timeout", "30m"],
    ] {
        let out = run(&bad);
        assert_eq!(out.status.code(), Some(2), "{bad:?}: {}", text(&out));
        assert_eq!(envelope(&out)["error"]["kind"], json!("usage"), "{bad:?}");
    }
    // The last value that passes gets past the command line and is refused with exit 1 (no
    // ledger in this bare HOME).
    for edge in [vec!["--timeout", "1"], vec!["--timeout", "120"]] {
        let out = run(&edge);
        assert_eq!(out.status.code(), Some(1), "{edge:?}: {}", text(&out));
        let message = envelope(&out)["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(message.contains("card ci-check refused"), "{message}");
    }
    // `--generation` is required, and the help names what the command is for.
    let out = home
        .command(&["card", "ci-check", "C-1", "--project", &project])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    let help = home
        .command(&["card", "ci-check", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success());
    let head = String::from_utf8_lossy(&help.stdout).into_owned();
    let first = head.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    assert!(first.starts_with("Pushes and waits."), "{first}");
}
