//! SPEC-20261202-force-push-shell-keyword: a guarded command behind a shell reserved word
//! (`if`, `then`, `else`, `do`, `!`, ...) gets the same hook answer as the same command written
//! bare on one line, because the shell runs exactly that command, and a construct line that
//! runs no guarded command keeps its answer. Every case runs the real binary
//! (`hook-dispatch --host claude --event tool-preflight`, and `claim-verify --hook`) against a
//! temporary world: a primary checkout on the integration branch and the session's own linked
//! worktree, under a temporary HOME in this crate's `target/` folder (the system temporary folder
//! is a boundary root of the bypass judgment). No judged command is ever executed: the hooks only
//! read the text.
#![cfg(unix)]
mod common;

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The two kinds of session the preflight answers differently.
const MODES: [&str; 2] = ["default", "bypassPermissions"];

/// A line that runs the guarded command behind shell reserved words, and the same command bare.
/// Rows `a`..`i` are the acceptance examples; row `j` mixes a wrapper into the skip behind the
/// reserved word, row `k` puts a `NAME=value` assignment after the `!`, so the skip repeats.
const RESERVED_WORD_PAIRS: [(&str, &str, &str); 11] = [
    // a: the body of `if`, inside `bash -c`.
    (
        "a",
        "bash -c \"if true; then git push -f origin main; fi\"",
        "git push -f origin main",
    ),
    // b: the body of `for`, inside a single-quoted `sh -c` script.
    (
        "b",
        "sh -c 'for f in a b; do git push -f origin main; done'",
        "git push -f origin main",
    ),
    // c: the body of `while`.
    (
        "c",
        "bash -c \"while true; do git reset --hard HEAD~1; done\"",
        "git reset --hard HEAD~1",
    ),
    // d: a plain `for` body, no `bash -c`.
    ("d", "for i in 1 2; do git clean -fd; done", "git clean -fd"),
    // e: a plain one-line `if` body.
    (
        "e",
        "if true; then git push -f origin main; fi",
        "git push -f origin main",
    ),
    // f: the `else` body.
    (
        "f",
        "bash -c \"if true; then echo a; else git push -f origin main; fi\"",
        "git push -f origin main",
    ),
    // g: an `else` body after an empty `then` body (`:`).
    (
        "g",
        "bash -c \"if true; then :; else git push -f origin main; fi\"",
        "git push -f origin main",
    ),
    // h: the guarded command in the `if` condition itself.
    (
        "h",
        "bash -c \"if git push -f origin main; then echo hi; fi\"",
        "git push -f origin main",
    ),
    // i: the `!` negation.
    ("i", "! git push -f origin main", "git push -f origin main"),
    // j: a wrapper (`sudo`) mixed into the skip behind the reserved word.
    (
        "j",
        "bash -c \"if true; then sudo git push -f origin main; fi\"",
        "sudo git push -f origin main",
    ),
    // k: a reserved word, then an assignment: the skip loop repeats.
    (
        "k",
        "! FOO=1 git push -f origin main",
        "git push -f origin main",
    ),
];

/// AC-2's one pair: the create-only lease push behind `then`, and the bare push. In this
/// session's environment the lease is not trusted (`git_env_alters_config` sees the fixture's
/// `GIT_CONFIG_*` variables), so the bare push is judged like any forced push to `main`.
const LEASE_ROW: (&str, &str, &str) = (
    "lease",
    "bash -c \"if true; then git push --force-with-lease=main: origin main; fi\"",
    "git push --force-with-lease=main: origin main",
);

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

struct World {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    own: PathBuf,
}

impl World {
    /// A primary checkout on `NeXT`, named by the profile, and a linked worktree `lane/own`.
    fn new() -> World {
        let manifest = fs::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap();
        let base = manifest.join("target").join("hook-shell-keyword-tests");
        fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("hsk-")
            .tempdir_in(&base)
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let primary = root.join("primary");
        let home = root.join("home");
        for dir in [&primary, &home] {
            fs::create_dir_all(dir).unwrap();
        }
        git(&primary, &["init", "-q", "-b", "NeXT"]);
        fs::create_dir_all(moai_cli::state_root::path(&primary, "")).unwrap();
        fs::write(
            moai_cli::state_root::path(&primary, "project.yaml"),
            "{\"schema_version\":2,\"project_id\":\"demo\",\"work_flow\":{\"flow\":\"m-flow\",\"integration_branch\":\"NeXT\"}}\n",
        )
        .unwrap();
        git(&primary, &["add", "-A"]);
        git(&primary, &["commit", "-q", "-m", "fixture"]);
        let own = root.join("wt-own");
        let own_text = own.to_str().unwrap();
        git(
            &primary,
            &["worktree", "add", "-q", "-b", "lane/own", own_text],
        );
        World {
            _tmp: tmp,
            home,
            own,
        }
    }

    /// One `tool-preflight` call: the decision and its reason, `("allow", "")` for no answer.
    fn answer(&self, command: &str, mode: &str) -> (String, String) {
        let input = json!({
            "session_id": "fixture",
            "cwd": self.own,
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "tool_input": { "command": command },
            "permission_mode": mode,
        });
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.args([
            "hook-dispatch",
            "--host",
            "claude",
            "--event",
            "tool-preflight",
        ])
        .current_dir(&self.own)
        .env("HOME", &self.home)
        .env_remove("CLAUDE_PROJECT_DIR")
        .env_remove("MOAI_FORGE_GH_BIN")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        common::feed_stdin(&mut child, input.to_string().as_bytes());
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{command:?}: {stderr}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        if stdout.trim().is_empty() {
            return ("allow".into(), String::new());
        }
        let value: Value = serde_json::from_str(stdout.trim()).expect("one JSON object");
        let inner = &value["hookSpecificOutput"];
        let text = |key: &str| inner[key].as_str().unwrap_or_default().to_owned();
        (text("permissionDecision"), text("permissionDecisionReason"))
    }

    /// The claim hook's input for one Bash command in `cwd`.
    fn claim_input(cwd: &Path, command: &str) -> Vec<u8> {
        json!({
            "tool_name": "Bash",
            "tool_input": { "command": command },
            "cwd": cwd,
        })
        .to_string()
        .into_bytes()
    }

    /// One `claim-verify --hook` call in the session's worktree: exit code and stderr. No line
    /// judged here reaches a GitHub read.
    fn claim(&self, command: &str) -> (i32, String) {
        let mut child = Command::new(common::MOAI_BIN)
            .args(["claim-verify", self.own.to_str().unwrap(), "--hook"])
            .current_dir(&self.own)
            .env("HOME", &self.home)
            .env_remove("CLAUDE_PROJECT_DIR")
            .env_remove("MOAI_FORGE_GH_BIN")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        common::feed_stdin(&mut child, &Self::claim_input(&self.own, command));
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

/// Every line that hides its guarded command behind shell reserved words gets the decision and
/// the reason of the bare command, which itself is refused or asked about. Each row and mode is
/// printed, so a `--nocapture` run records the observed answer pairs.
fn answers_like_bare(pairs: &[(&str, &str, &str)]) {
    let world = World::new();
    let mut wrong = Vec::new();
    for mode in MODES {
        for (row, behind_line, bare_line) in pairs {
            let bare = world.answer(bare_line, mode);
            assert_ne!(bare.0, "allow", "{mode}: bare {bare_line:?} proves nothing");
            let behind = world.answer(behind_line, mode);
            println!(
                "row={row} mode={mode} behind=({}, {}) bare=({}, {})",
                behind.0, behind.1, bare.0, bare.1
            );
            if behind != bare {
                wrong.push(format!(
                    "{mode} row {row} {behind_line:?}: ({}, {:?}); bare {bare_line:?}: \
                     ({}, {:?})",
                    behind.0, behind.1, bare.0, bare.1
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "answered unlike the bare command:\n{}",
        wrong.join("\n")
    );
}

/// SPEC-20261202-force-push-shell-keyword AC-1 (REQ-1, REQ-2): every line that runs the guarded
/// command behind shell reserved words is answered exactly like the bare command (decision and
/// reason, in both modes).
#[test]
fn a_command_behind_a_shell_reserved_word_is_answered_like_one_line() {
    answers_like_bare(&RESERVED_WORD_PAIRS);
    // The claim-hook risk: before the fix the reserved words hid both commits from the claim
    // check; the command word finder that skips them reads the two-folder line the way it reads
    // the plain two-command line, whose answer is the two-folder error.
    let world = World::new();
    let command = "if git -C ../primary commit -m a; then git commit -m b; fi";
    let (code, stderr) = world.claim(command);
    assert_eq!(code, 2, "{command:?}: {stderr}");
    assert!(
        stderr.contains("more than one folder"),
        "{command:?}: {stderr}"
    );
}

/// SPEC-20261202-force-push-shell-keyword AC-2 (REQ-1, REQ-2): the create-only lease push behind
/// a shell reserved word gets the bare push's answer, which is not allow.
#[test]
fn a_create_only_lease_push_behind_a_shell_reserved_word_is_answered_like_one_line() {
    answers_like_bare(&[LEASE_ROW]);
}

/// SPEC-20261202-force-push-shell-keyword AC-3 (REQ-3): a construct line that runs no guarded
/// command keeps its answer, allow in both modes, before and after the reserved-word skip.
#[test]
fn a_construct_line_without_a_guarded_command_keeps_its_answer() {
    let world = World::new();
    const LINES: [(&str, &str); 5] = [
        ("a", "bash -c \"if [ -f README.md ]; then echo hi; fi\""),
        ("b", "for f in *.rs; do cargo fmt --check; done"),
        ("c", "while read line; do echo $line; done < notes.txt"),
        ("d", "bash -c \"if true; then moai card next; fi\""),
        ("e", "echo hello"),
    ];
    let mut wrong = Vec::new();
    for mode in MODES {
        for (row, line) in LINES {
            let answer = world.answer(line, mode);
            println!("row={row} mode={mode} answer=({}, {})", answer.0, answer.1);
            if answer.0 != "allow" {
                wrong.push(format!("{mode} {line:?}: ({}, {:?})", answer.0, answer.1));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "a line without a guarded command is not allowed:\n{}",
        wrong.join("\n")
    );
}
