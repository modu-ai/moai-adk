//! SPEC-20261201-force-push-line-continuation: a command split by a backslash-newline gets the
//! answer the same command gets on one line, because the shell runs the same command. Every case
//! runs the real binary (`hook-dispatch --host claude --event tool-preflight`) against a
//! temporary world: a primary checkout on the integration branch and the session's own linked
//! worktree, under a temporary HOME in this crate's `target/` folder (the system temporary folder
//! is a boundary root of the bypass judgment). No judged command is ever executed: the hook only
//! reads the text.
#![cfg(unix)]
mod common;

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The two kinds of session the preflight answers differently.
const MODES: [&str; 2] = ["default", "bypassPermissions"];

/// A forced push on one line, and the same command split. `\\\n` is the backslash-newline.
const FORCE_PUSH: [(&str, &str); 7] = [
    // Right after `--force`.
    (
        "git push --force origin feature",
        "git push --force\\\n origin feature",
    ),
    // Before `:ref` and `+ref`.
    ("git push -f origin :old", "git push -f origin \\\n:old"),
    ("git push origin +feature", "git push origin \\\n+feature"),
    // Before the flag and before the verb.
    (
        "git push -f origin feature",
        "git push \\\n-f origin feature",
    ),
    (
        "git push -f origin feature",
        "git \\\npush -f origin feature",
    ),
    // Inside an option, bare and inside double quotes.
    (
        "git push --force origin feature",
        "git push --for\\\nce origin feature",
    ),
    (
        "git push \"--force\" origin feature",
        "git push \"--for\\\nce\" origin feature",
    ),
];
/// Other commands the preflight refuses or asks about on one line.
const OTHERS: [(&str, &str); 19] = [
    // A `#` after a quoted or escaped character is part of the word and starts no comment.
    (
        "echo \"a>\"#; git clean -fd",
        "echo \"a>\"#; git clean \\\n-fd",
    ),
    ("echo 'a<'#; git clean -fd", "echo 'a<'#; git clean \\\n-fd"),
    ("echo \\>#; git clean -fd", "echo \\>#; git clean \\\n-fd"),
    ("echo '`'#; git clean -fd", "echo '`'#; git clean \\\n-fd"),
    (
        "echo \"x\n\"#; git clean -fd",
        "echo \"x\n\"#; git clean \\\n-fd",
    ),
    // The line after a comment continues, also when the comment ended in a backslash.
    (
        "eval true # \\\ngit clean -fd",
        "eval true # \\\ngit clean \\\n-fd",
    ),
    // In double quotes the line continues unless a substitution and a `#` may make a comment.
    (
        "eval \"x #1; git clean -fd\"",
        "eval \"x #1; git clean \\\n-fd\"",
    ),
    // Spaces on both sides of the continuation.
    ("git reset --hard", "git reset \\\n --hard"),
    // A `#` inside quotes or inside a word starts no comment.
    (
        "echo \"a #b\"; git clean -fd",
        "echo \"a #b\"; git clean \\\n-fd",
    ),
    ("echo a#b; git clean -fd", "echo a#b; git clean \\\n-fd"),
    // A comment ends at its newline: the next line continues again.
    (
        "true # note\ngit clean -fd",
        "true # note\ngit clean \\\n-fd",
    ),
    (
        "git push --force origin main",
        "git push --force origin \\\nmain",
    ),
    (
        "git push --force origin main",
        "git push --force\\\n origin main",
    ),
    (
        "git push --force origin NeXT",
        "git push --force origin \\\nNeXT",
    ),
    (
        "git push --force origin NeXT",
        "git push --force\\\n origin NeXT",
    ),
    ("rm -rf /", "rm -rf \\\n/"),
    ("rm -rf /", "rm \\\n-rf /"),
    ("git reset --hard", "git reset \\\n--hard"),
    ("git clean -fd", "git clean \\\n-fd"),
];
/// Whether the preflight answers each line: a backslash-newline in single quotes stays in the
/// word, an escaped backslash does not continue the line, a plain newline starts the next
/// command, and a continued harmless command stays allowed.
const KEPT: [(&str, bool); 4] = [
    ("git push '--for\\\nce' origin feature", false),
    ("echo a\\\\\ngit push -f origin feature", true),
    ("git status\ngit push -f origin feature", true),
    ("git status \\\n--short", false),
];

/// Lines where the backslash-newline stands in a comment, which the shell does not continue,
/// each with the decision of the default mode and of the permission bypass. These are the
/// decisions the same lines got before this SPEC.
const COMMENTED: [(&str, &str, &str); 22] = [
    // The shell sees a comment where a reader that follows quotes loses its place: after a
    // `$'...'` word with an escaped quote, or after a quote inside a substitution.
    ("git clean -fd -e $'\\'' # ' \\\n-n", "ask", "ask"),
    (
        "git clean -fd -e \"$(echo \"'\")\" # ' \\\n-n",
        "ask",
        "ask",
    ),
    (
        "git push --force origin main 2>$'\\'' # ' \\\n-calias.push=status",
        "deny",
        "deny",
    ),
    ("eval : $'\\'\\'' # ' \\\nrm -rf /", "deny", "deny"),
    // A comment inside a substitution that holds double quotes of its own.
    ("eval \"$(echo \"a\" # \\\nrm -rf /)\"", "deny", "deny"),
    (
        "eval \"$(echo \"a\" # \\\ngit push -f origin feature)\"",
        "ask",
        "deny",
    ),
    // A `#` directly after an unquoted redirection sign starts a comment.
    ("git clean -fd >#x \\\n-n", "ask", "ask"),
    // A quote that opens in a comment and runs past its end leaves every later line as before.
    ("true # '\n'\ngit clean \\\n-fd", "allow", "deny"),
    ("true # \"\n\"\ngit clean \\\n-fd", "allow", "deny"),
    ("true # \"\\\n\"\ngit clean \\\n-fd", "allow", "deny"),
    // A comment inside a backtick substitution in double quotes.
    ("eval \"`# \\\ngit push -f origin feature`\"", "ask", "deny"),
    // The second reading of `eval` finds the command after the newline.
    ("eval true # \\\nrm -rf /", "deny", "deny"),
    ("eval true # \\\ngit push -f origin feature", "ask", "deny"),
    // A word after the newline is no option of the command before the comment.
    (
        "git push --force origin main # \\\n-calias.push=status",
        "deny",
        "deny",
    ),
    ("git clean -fd # \\\n-n", "ask", "ask"),
    ("git clean -fd # \\\n--dry-run", "ask", "ask"),
    // A comment that starts the line after a comment.
    (
        "eval true # a \\\n# b \\\ngit push -f origin feature",
        "ask",
        "deny",
    ),
    // A comment inside a substitution, in double quotes and in backticks.
    (
        "eval \"$(true # \\\ngit push -f origin feature)\"",
        "ask",
        "deny",
    ),
    (
        "eval true `# \\\ngit push -f origin feature`",
        "ask",
        "deny",
    ),
    // An escaped backtick may open a substitution inside another one.
    (
        "eval true \\`# \\\ngit push -f origin feature\\`",
        "ask",
        "deny",
    ),
    // A quote inside a comment, closed on the same line and on a later one.
    ("git clean -fd # \"\\\n-n\"", "ask", "deny"),
    (
        "eval true # \"\nx # \"\\\ngit push -f origin feature",
        "ask",
        "deny",
    ),
];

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
        let base = manifest.join("target").join("hook-line-continuation-tests");
        fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("hlc-")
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
}

/// Every split line gets the answer of its one-line form, which is itself refused or asked.
fn split_answers_like_one_line(pairs: &[(&str, &str)]) {
    let world = World::new();
    let mut wrong = Vec::new();
    for mode in MODES {
        for (one_line, split) in pairs {
            let want = world.answer(one_line, mode);
            assert_ne!(want.0, "allow", "{mode}: {one_line:?} proves nothing");
            let got = world.answer(split, mode);
            if got != want {
                wrong.push(format!(
                    "{mode} {split:?}: {} {:?}; on one line: {}",
                    got.0, got.1, want.0
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "answered unlike the one-line command:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn a_force_push_split_by_a_line_continuation_is_answered_like_one_line() {
    split_answers_like_one_line(&FORCE_PUSH);
}

#[test]
fn a_refused_or_asked_command_split_by_a_line_continuation_keeps_its_answer() {
    split_answers_like_one_line(&OTHERS);
    // A substitution without a `#` leaves the double-quoted line continued. The boundary reader
    // words its refusal of the split form its own way, so only the decisions are compared.
    let world = World::new();
    for mode in MODES {
        let want = world.answer("eval \"$(true); git clean -fd\"", mode).0;
        assert_ne!(want, "allow", "{mode}: the one-line command proves nothing");
        let got = world.answer("eval \"$(true); git clean \\\n-fd\"", mode).0;
        assert_eq!(got, want, "{mode}: the split form of the substituted line");
    }
}

#[test]
fn a_backslash_newline_in_a_comment_keeps_the_earlier_answer() {
    let world = World::new();
    let mut wrong = Vec::new();
    for (command, default, bypass) in COMMENTED {
        for (mode, want) in MODES.into_iter().zip([default, bypass]) {
            let got = world.answer(command, mode);
            if got.0 != want {
                wrong.push(format!("{mode} {command:?}: {} instead of {want}", got.0));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "lines judged unlike before:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn a_newline_the_shell_keeps_is_read_as_before() {
    let world = World::new();
    for mode in MODES {
        for (command, judged) in KEPT {
            let got = world.answer(command, mode);
            assert_eq!(
                got.0 != "allow",
                judged,
                "{mode} {command:?}: {} {:?}",
                got.0,
                got.1
            );
        }
    }
}
