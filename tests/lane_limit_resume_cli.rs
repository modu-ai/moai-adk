//! SPEC-20261129-lane-limit-resume: `moai lane-limit-resume` finds the lanes a GLM usage limit
//! stopped, tells their reset instant in UTC and hands a due lane to the leader once. It never
//! types into a terminal.
//!
//! The Orca program is a fake shell script (`MOAI_ORCA_BIN`) that logs every call it receives,
//! prints `list.json` for `terminal list` and `read-<handle>.json` for `terminal read`, and fails
//! a read with no such file. The screens are synthetic (written here in the shape of a lane's
//! rendered screen); the limit line is the one observed on 2026-11-19. Nothing here touches a
//! real terminal or session.
#![cfg(unix)]
mod common;

use common::git::git_in;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = crate::common::MOAI_BIN;

/// The observed line has no zone; read as UTC+8 it is 2026-11-19T09:30:55Z.
const LINE: &str =
    "429 [1308] Usage limit reached for 5 hour. Your limit will reset at 2026-11-19 17:30:55";
const RESET: &str = "2026-11-19T09:30:55Z";
const BEFORE: &str = "2026-11-19T09:30:54Z";
const AFTER: &str = "2026-11-19T09:31:00Z";

const FAKE_ORCA: &str = r#"#!/bin/sh
d="$FAKE_ORCA_DIR"
printf '%s\n' "$*" >> "$d/calls.log"
case "$2" in
list)
  cat "$d/list.json"
  ;;
read)
  if [ -f "$d/read-$4.json" ]; then cat "$d/read-$4.json"; else echo "terminal not found" >&2; exit 3; fi
  ;;
*)
  exit 9
  ;;
esac
"#;

/// A lane that waits at its input line below `body`.
fn idle_screen(body: &[&str]) -> Vec<String> {
    let mut rows: Vec<String> = [
        " ▐▛███▜▌   Claude Code",
        "▝▜█████▛▘  /Users/example/project",
        "  ▘▘ ▝▝    glm",
        "",
        "● Working on the card…",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    rows.extend(body.iter().map(|s| s.to_string()));
    rows.extend(
        [
            "",
            "────────────────────────────────────────",
            "❯",
            "────────────────────────────────────────",
            "  ⏵⏵ bypass permissions on (shift+tab to cycle)",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    rows
}

/// An idle screen that shows `line` as an API error.
fn stopped(line: &str) -> Vec<String> {
    idle_screen(&[&format!("  ⎿  API Error: {line}")])
}

fn rows(text: &[&str]) -> Vec<String> {
    text.iter().map(|s| s.to_string()).collect()
}

struct Fake {
    dir: tempfile::TempDir,
    bin: PathBuf,
    project: tempfile::TempDir,
    home: tempfile::TempDir,
}

struct Run {
    code: i32,
    envelope: Value,
    stderr: String,
}

impl Run {
    fn ok(&self) -> &Value {
        assert_eq!(self.code, 0, "{} / {}", self.envelope, self.stderr);
        assert_eq!(self.envelope["ok"], json!(true), "{}", self.envelope);
        assert_eq!(self.envelope["operation"], json!("lane.limit_resume"));
        &self.envelope["result"]
    }
}

impl Fake {
    /// A fake Orca with no terminal, and a fresh repository for the project.
    fn new() -> Fake {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("orca");
        common::write_executable(&bin, FAKE_ORCA);
        let project = tempfile::tempdir().unwrap();
        git_in(project.path(), &["init", "-q"]);
        git_in(
            project.path(),
            &["commit", "-q", "--allow-empty", "-m", "seed"],
        );
        let fake = Fake {
            dir,
            bin,
            project,
            home: tempfile::tempdir().unwrap(),
        };
        fake.list(&[]);
        fake
    }

    /// Sets the terminals `terminal list` answers, each as (handle, title).
    fn list(&self, terminals: &[(&str, &str)]) {
        let listed: Vec<Value> = terminals
            .iter()
            .map(|(handle, title)| json!({"handle": handle, "title": title, "branch": "NeXT"}))
            .collect();
        let answer = json!({"id": "fixture", "ok": true, "result": {
            "terminals": listed, "totalCount": terminals.len(), "truncated": false,
        }});
        fs::write(self.dir.path().join("list.json"), answer.to_string()).unwrap();
    }

    /// Sets the rendered screen `terminal read` answers for `handle`.
    fn screen(&self, handle: &str, screen: &[String]) {
        let answer = json!({"id": "fixture", "ok": true, "result": {"terminal": {
            "handle": handle, "status": "running", "tail": screen,
            "truncated": false, "limited": false, "returnedLineCount": screen.len(),
            "source": "screen",
        }}});
        fs::write(
            self.dir.path().join(format!("read-{handle}.json")),
            answer.to_string(),
        )
        .unwrap();
    }

    /// One terminal `term_a` titled `agent-hana` showing `screen`.
    fn one(screen: &[String]) -> Fake {
        let fake = Fake::new();
        fake.list(&[("term_a", "agent-hana")]);
        fake.screen("term_a", screen);
        fake
    }

    fn run_in(&self, cwd: &Path, args: &[&str]) -> Run {
        let out = Command::new(BIN)
            .arg("lane-limit-resume")
            .args(args)
            .current_dir(cwd)
            .env("HOME", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env("MOAI_ORCA_BIN", &self.bin)
            .env("FAKE_ORCA_DIR", self.dir.path())
            .env("MOAI_ORCA_TIMEOUT_SECS", "10")
            .output()
            .unwrap();
        Run {
            code: out.status.code().unwrap(),
            envelope: serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    fn at(&self, now: &str, extra: &[&str]) -> Run {
        let mut args = vec!["--now", now];
        args.extend_from_slice(extra);
        self.run_in(self.project.path(), &args)
    }

    fn claim(&self, now: &str, handle: &str) -> Run {
        self.at(now, &["--claim", "--terminal", handle])
    }

    /// Every call the fake received, one line each.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.path().join("calls.log"))
            .map(|t| t.lines().map(String::from).collect())
            .unwrap_or_default()
    }

    fn records_dir(&self) -> PathBuf {
        records_under(self.project.path())
    }

    /// The record files, as sorted file names; empty when the folder does not exist.
    fn records(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.records_dir()) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

/// Where a checkout at `root` would keep the records.
fn records_under(root: &Path) -> PathBuf {
    moai_cli::state_root::write_path(root, "state").join("lane-limit-resume")
}

/// The row of `handle` in `terminals`.
fn row<'a>(result: &'a Value, handle: &str) -> &'a Value {
    result["terminals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["handle"] == json!(handle))
        .unwrap_or_else(|| panic!("no row for {handle}: {result}"))
}

fn skipped_reason(result: &Value, handle: &str) -> String {
    result["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["handle"] == json!(handle))
        .unwrap_or_else(|| panic!("{handle} is not skipped: {result}"))["reason"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn reset_a_zoneless_1308_line_is_read_as_utc_plus_8() {
    let fake = Fake::one(&stopped(LINE));
    let run = fake.at(AFTER, &[]);
    let result = run.ok();
    let t = row(result, "term_a");
    assert_eq!(t["reset"]["utc"], json!(RESET), "{result}");
    assert_eq!(t["reset"]["assumed_zone"], json!("UTC+8"), "{result}");
    assert_eq!(t["title"], json!("agent-hana"));
    assert_eq!(t["branch"], json!("NeXT"));
    assert_eq!(t["status"], json!("due"), "{result}");
}

#[test]
fn reset_a_1310_line_follows_the_same_rule_and_a_stated_zone_is_kept() {
    let fake = Fake::new();
    fake.list(&[("term_w", "agent-wade"), ("term_z", "agent-zed")]);
    fake.screen(
        "term_w",
        &stopped("429 [1310] Weekly/Monthly Limit Exhausted. Your limit will reset at 2026-11-20 00:00:00"),
    );
    fake.screen("term_z", &stopped(&format!("{LINE} (UTC)")));
    let run = fake.at(AFTER, &[]);
    let result = run.ok();
    let weekly = row(result, "term_w");
    assert_eq!(weekly["reset"]["utc"], json!("2026-11-19T16:00:00Z"));
    assert_eq!(weekly["reset"]["assumed_zone"], json!("UTC+8"));
    let zoned = row(result, "term_z");
    assert_eq!(zoned["reset"]["utc"], json!("2026-11-19T17:30:55Z"));
    assert_eq!(zoned["reset"]["assumed_zone"], Value::Null, "{result}");
}

#[test]
fn once_waiting_before_the_instant_records_nothing() {
    let fake = Fake::one(&stopped(LINE));
    let run = fake.claim(BEFORE, "term_a");
    let result = run.ok();
    let t = row(result, "term_a");
    assert_eq!(t["status"], json!("waiting"), "{result}");
    assert_eq!(t["reset"]["utc"], json!(RESET));
    assert!(fake.records().is_empty(), "{:?}", fake.records());
}

#[test]
fn once_only_the_first_claiming_run_gets_it() {
    let fake = Fake::one(&stopped(LINE));
    // The reset instant itself is not later than now.
    let first = fake.claim(RESET, "term_a");
    assert_eq!(row(first.ok(), "term_a")["status"], json!("claimed"));
    assert_eq!(fake.records().len(), 1);

    let again = fake.claim(AFTER, "term_a");
    let t = row(again.ok(), "term_a");
    assert_eq!(t["status"], json!("already_claimed"));
    assert_eq!(t["claimed_at"], json!(RESET));

    let listed = fake.at(AFTER, &[]);
    assert_eq!(
        row(listed.ok(), "term_a")["status"],
        json!("already_claimed")
    );
    assert_eq!(fake.records().len(), 1);

    // A new limit line with a later reset is claimed once again.
    fake.screen(
        "term_a",
        &stopped("429 [1308] Usage limit reached for 5 hour. Your limit will reset at 2026-11-19 22:30:55"),
    );
    let next = fake.claim("2026-11-19T15:00:00Z", "term_a");
    assert_eq!(row(next.ok(), "term_a")["status"], json!("claimed"));
    assert_eq!(fake.records().len(), 2);
}

#[test]
fn once_claiming_touches_only_the_named_terminal() {
    let fake = Fake::new();
    fake.list(&[("term_a", "agent-hana"), ("term_b", "agent-jared")]);
    fake.screen("term_a", &stopped(LINE));
    fake.screen("term_b", &stopped(LINE));
    let run = fake.claim(AFTER, "term_b");
    let result = run.ok();
    assert_eq!(row(result, "term_a")["status"], json!("due"));
    assert_eq!(row(result, "term_b")["status"], json!("claimed"));
    assert_eq!(fake.records().len(), 1);
}

/// Screens that hold the limit line and wait for something other than a new instruction.
fn waiting_screens() -> Vec<(&'static str, &'static str, Vec<String>)> {
    let head = format!("  ⎿  API Error: {LINE}");
    let head = head.as_str();
    vec![
        (
            "a Yes/No confirmation",
            "permission_prompt",
            rows(&[
                "● Bash(git reset --hard HEAD~1)",
                head,
                "",
                " Do you want to proceed?",
                " ❯ 1. Yes",
                "   2. No, and tell Claude what to do differently",
            ]),
        ),
        (
            "a choice dialog with a cursor",
            "input_pending",
            rows(&[
                head,
                "",
                " Select how to go on",
                "",
                " ❯ 1. Wait for the reset",
                "   2. Switch the model",
            ]),
        ),
        (
            "an esc-to-cancel footer",
            "input_pending",
            idle_screen(&[head, "", "  Pick a model with the arrows · Esc to cancel"]),
        ),
        (
            "a question near the bottom",
            "unknown",
            idle_screen(&[head, "", " Do you want to proceed? (yes/no)"]),
        ),
        (
            "a running turn",
            "working",
            idle_screen(&[head, "", "✳ Thinking… (esc to interrupt)"]),
        ),
        (
            "no input prompt",
            "unknown",
            rows(&[
                " ▐▛███▜▌   Claude Code",
                "▝▜█████▛▘  /Users/example/project",
                "  ▘▘ ▝▝    glm",
                "● Working on the card…",
                head,
                "$ ",
            ]),
        ),
    ]
}

#[test]
fn prompt_screens_with_the_limit_line_are_never_due_and_never_claimed() {
    for (what, state, screen) in waiting_screens() {
        let fake = Fake::one(&screen);
        let run = fake.claim(AFTER, "term_a");
        let result = run.ok();
        let t = row(result, "term_a");
        assert_eq!(t["status"], json!(state), "{what}: {result}");
        assert_eq!(t["state"], json!(state), "{what}: {result}");
        assert_eq!(t["reset"]["utc"], json!(RESET), "{what}");
        assert!(fake.records().is_empty(), "{what}: {:?}", fake.records());
    }
}

#[test]
fn reads_only_list_and_read_are_ever_called() {
    let mut screens = vec![stopped(LINE)];
    screens.extend(waiting_screens().into_iter().map(|(_, _, s)| s));
    for screen in screens {
        let fake = Fake::one(&screen);
        fake.claim(AFTER, "term_a").ok();
        fake.claim(AFTER, "term_a").ok();
        assert_eq!(
            fake.calls(),
            [
                "terminal list --json",
                "terminal read --terminal term_a --screen --json",
                "terminal list --json",
                "terminal read --terminal term_a --screen --json",
            ]
        );
    }
}

#[test]
fn skip_a_terminal_that_cannot_be_judged_is_named_and_the_others_go_on() {
    let fake = Fake::new();
    fake.list(&[
        ("term_gone", "agent-gone"),
        ("term_nodate", "agent-nodate"),
        ("term_zone", "agent-zone"),
        ("term_old", "agent-old"),
        ("term_quiet", "agent-quiet"),
        ("term_a", "agent-hana"),
    ]);
    fake.screen(
        "term_nodate",
        &stopped("429 [1308] Usage limit reached for 5 hour. Your limit will reset at 5pm"),
    );
    fake.screen("term_zone", &stopped(&format!("{LINE} (Mars/Olympus)")));
    // The limit line, then twelve non-blank rows below it: it is not what the lane shows now.
    let old = [
        format!("  ⎿  API Error: {LINE}"),
        "● one".into(),
        "● two".into(),
        "● three".into(),
        "● four".into(),
        "● five".into(),
        "● six".into(),
        "● seven".into(),
        "● eight".into(),
    ];
    let old: Vec<&str> = old.iter().map(String::as_str).collect();
    fake.screen("term_old", &idle_screen(&old));
    fake.screen("term_quiet", &idle_screen(&["● All 12 tests pass."]));
    fake.screen("term_a", &stopped(LINE));

    let run = fake.at(AFTER, &[]);
    let result = run.ok();
    assert_eq!(row(result, "term_a")["status"], json!("due"), "{result}");
    let listed: Vec<&str> = result["terminals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["handle"].as_str().unwrap())
        .collect();
    assert_eq!(listed, ["term_a"], "{result}");
    assert!(
        skipped_reason(result, "term_gone").contains("could not be read"),
        "{result}"
    );
    assert!(
        skipped_reason(result, "term_nodate").contains("full date"),
        "{result}"
    );
    assert!(
        skipped_reason(result, "term_zone").contains("unknown zone"),
        "{result}"
    );
    assert_eq!(result["skipped"].as_array().unwrap().len(), 3, "{result}");
    assert_eq!(result["total"], json!(6));
}

#[test]
fn skip_the_twelfth_non_blank_row_from_the_bottom_still_counts() {
    // Below the line: seven body rows and the four non-blank rows of the input frame, so the
    // limit line is the twelfth non-blank row from the bottom.
    let body = [
        format!("  ⎿  API Error: {LINE}"),
        "● one".into(),
        "● two".into(),
        "● three".into(),
        "● four".into(),
        "● five".into(),
        "● six".into(),
        "● seven".into(),
    ];
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    let fake = Fake::one(&idle_screen(&body));
    let run = fake.at(AFTER, &[]);
    assert_eq!(row(run.ok(), "term_a")["status"], json!("due"));
}

#[test]
fn claim_without_a_terminal_is_refused_before_any_orca_call() {
    let fake = Fake::one(&stopped(LINE));
    let run = fake.at(AFTER, &["--claim"]);
    assert_ne!(run.code, 0, "{}", run.envelope);
    let said = format!("{}{}", run.envelope, run.stderr);
    assert!(said.contains("--terminal"), "{said}");
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    assert!(fake.records().is_empty());

    let bad = fake.claim(AFTER, "-x");
    assert_ne!(bad.code, 0, "{}", bad.envelope);
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
}

#[test]
fn claim_from_a_linked_worktree_records_in_the_primary_checkout_and_changes_no_file() {
    let fake = Fake::one(&stopped(LINE));
    let kept = fake.records_dir().join("kept.json");
    fs::create_dir_all(fake.records_dir()).unwrap();
    fs::write(&kept, "left as it was\n").unwrap();
    let outer = tempfile::tempdir().unwrap();
    let linked = outer.path().join("lane");
    git_in(
        fake.project.path(),
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "lane",
            linked.to_str().unwrap(),
        ],
    );

    let run = fake.run_in(
        &linked,
        &["--now", AFTER, "--claim", "--terminal", "term_a"],
    );
    assert_eq!(row(run.ok(), "term_a")["status"], json!("claimed"));
    assert_eq!(fake.records().len(), 2, "{:?}", fake.records());
    assert_eq!(fs::read_to_string(&kept).unwrap(), "left as it was\n");
    assert!(!records_under(&linked).exists(), "nothing in the worktree");

    // The primary checkout sees the claim the worktree made, and rewrites nothing.
    let record = fake
        .records()
        .into_iter()
        .find(|n| n != "kept.json")
        .unwrap();
    let before = fs::read(fake.records_dir().join(&record)).unwrap();
    let again = fake.claim("2026-11-19T10:00:00Z", "term_a");
    assert_eq!(
        row(again.ok(), "term_a")["status"],
        json!("already_claimed")
    );
    assert_eq!(fs::read(fake.records_dir().join(&record)).unwrap(), before);
}

#[test]
fn leader_workflow_runs_the_command_and_claims_before_it_sends() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai/workflows/leader.md");
    let text = fs::read_to_string(path).unwrap();
    for needle in [
        "lane-terminal manager is configured",
        "`moai lane-limit-resume`",
        "`due`",
        "title is exactly one listed session name",
        "`--claim --terminal",
        "only on `claimed`",
        "due, waiting, claimed and unmatched",
    ] {
        assert!(text.contains(needle), "leader.md lacks `{needle}`");
    }
    let claim = text.find("`--claim --terminal").unwrap();
    let send = text.find("only on `claimed`").unwrap();
    assert!(claim < send, "the claim comes before the send");
    // C-712 raised this budget from 10240 with leader_route.rs: the message-route paragraph
    // it added to leader.md put the file over the old cap.
    assert!(text.len() <= 10880, "{} bytes", text.len());
}

/// SPEC-20261221-host-procstart-forms AC-14 (REQ-13, REQ-14): the Orca program is `MOAI_ORCA_BIN`,
/// else `ORCA_CLI_COMMAND`, else the name `orca` on the `PATH`; an empty value is skipped. Three
/// stand-in programs each write their tag to `who.log`, so the file says which one ran.
#[test]
fn orca_program_order_is_bin_then_command_then_name() {
    let fake = Fake::new();
    let dir = fake.dir.path();
    let tagged = |tag: &str| {
        FAKE_ORCA.replace(
            "d=\"$FAKE_ORCA_DIR\"\n",
            &format!("d=\"$FAKE_ORCA_DIR\"\necho {tag} >> \"$d/who.log\"\n"),
        )
    };
    common::write_executable(&dir.join("by-bin"), &tagged("BIN"));
    common::write_executable(&dir.join("by-command"), &tagged("COMMAND"));
    fs::create_dir_all(dir.join("on-path")).unwrap();
    common::write_executable(&dir.join("on-path").join("orca"), &tagged("NAME"));
    let who = |bin: Option<&Path>, command: Option<&Path>| -> String {
        let _ = fs::remove_file(dir.join("who.log"));
        let mut cmd = Command::new(BIN);
        cmd.args(["lane-limit-resume", "--now", AFTER])
            .current_dir(fake.project.path())
            .env("HOME", fake.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    dir.join("on-path").display(),
                    common::git::path_env()
                ),
            )
            .env("FAKE_ORCA_DIR", dir)
            .env("MOAI_ORCA_TIMEOUT_SECS", "10")
            .env_remove("MOAI_ORCA_BIN")
            .env_remove("ORCA_CLI_COMMAND");
        if let Some(bin) = bin {
            cmd.env("MOAI_ORCA_BIN", bin);
        }
        if let Some(command) = command {
            cmd.env("ORCA_CLI_COMMAND", command);
        }
        let out = cmd.output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        fs::read_to_string(dir.join("who.log")).unwrap_or_default()
    };
    let by_bin = dir.join("by-bin");
    let by_command = dir.join("by-command");
    assert_eq!(who(Some(&by_bin), Some(&by_command)), "BIN\n");
    assert_eq!(who(None, Some(&by_command)), "COMMAND\n");
    assert_eq!(who(Some(Path::new("")), Some(&by_command)), "COMMAND\n");
    assert_eq!(who(None, Some(Path::new(""))), "NAME\n");
    assert_eq!(who(None, None), "NAME\n");
}
