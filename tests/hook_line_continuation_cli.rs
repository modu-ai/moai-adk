//! SPEC-20261201-force-push-line-continuation: a command split by a backslash-newline gets at
//! least the answer the same command gets on one line, because the shell runs the same command,
//! and never a weaker answer than before this SPEC. Every case runs the real binary
//! (`hook-dispatch --host claude --event tool-preflight`, and `claim-verify --hook`) against a
//! temporary world: a primary checkout on the integration branch and the session's own linked
//! worktree, under a temporary HOME in this crate's `target/` folder (the system temporary folder
//! is a boundary root of the bypass judgment). No judged command is ever executed: the hooks only
//! read the text.
#![cfg(unix)]
mod common;

use moai_cli::claim_verify::{hook_cli, is_commit_or_push};
use moai_cli::forge::policy::SystemClock;
use moai_cli::forge::transport::RecordedTransport;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The timeout of the generated hook (`src/hooks.rs`): the host drops an answer that takes
/// longer, and the call goes on.
const HOOK_TIMEOUT: Duration = Duration::from_secs(10);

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
/// The decisions of the default mode and of the permission bypass, the same as before this SPEC:
/// a backslash-newline in single quotes stays in the word, an escaped backslash does not
/// continue the line, a plain newline starts the next command, and a continued harmless command
/// stays allowed.
const KEPT: [(&str, &str, &str); 4] = [
    ("git push '--for\\\nce' origin feature", "allow", "allow"),
    ("echo a\\\\\ngit push -f origin feature", "ask", "deny"),
    ("git status\ngit push -f origin feature", "ask", "deny"),
    ("git status \\\n--short", "allow", "allow"),
];

/// Lines of a split command and the same command on one line, with the decisions of both modes.
/// The reading that keeps comments unjoined cannot rule a comment out here: after a closing
/// backtick, and in double quotes that hold a substitution and a `#`.
const UNSURE: [(&str, &str, &str, &str); 4] = [
    (
        "echo `x`#; git clean -fd",
        "echo `x`#; git clean \\\n-fd",
        "ask",
        "ask",
    ),
    (
        "echo `x`#; git push -f origin feature",
        "echo `x`#; git push \\\n-f origin feature",
        "ask",
        "deny",
    ),
    (
        "eval \"echo ' #' $(true); git clean -fd\"",
        "eval \"echo ' #' $(true); git clean \\\n-fd\"",
        "ask",
        "deny",
    ),
    (
        "eval \"echo ' #' `true`; git push -f origin feature\"",
        "eval \"echo ' #' `true`; git push \\\n-f origin feature\"",
        "ask",
        "deny",
    ),
];

/// Lines that only one of the readings judges this strongly, with the decisions of both modes.
const STRONGEST: [(&str, &str, &str); 10] = [
    // Only the earlier reading sees the command after the shell keyword.
    ("eval \"if true; then \\\nrm -rf /; fi\"", "deny", "deny"),
    (
        "bash -c \"if true; then \\\ngit push -f origin main; fi\"",
        "deny",
        "deny",
    ),
    (
        "bash -c \"if true; then \\\ngit push -f origin feature; fi\"",
        "ask",
        "deny",
    ),
    // Only the earlier reading misses `-n`, so a preview split from its flag stays asked.
    ("git clean -fd \\\n-n", "ask", "ask"),
    ("git clean -fd \\\n--dry-run", "ask", "ask"),
    // Only the joining reading asks when a quote opens in a comment and runs past its end.
    ("true # '\n'\ngit clean \\\n-fd", "ask", "deny"),
    ("true # \"\n\"\ngit clean \\\n-fd", "ask", "deny"),
    ("true # \"\\\n\"\ngit clean \\\n-fd", "ask", "deny"),
    // Only the comment-keeping reading finds the command split again after a comment.
    (
        "eval true # \\\ngit push \\\n-f origin feature",
        "ask",
        "deny",
    ),
    // The earlier reading misses a script in single quotes that its own shell joins.
    ("bash -c 'git push \\\n-f origin main'", "deny", "deny"),
];

/// Lines where the backslash-newline stands in a comment, which the shell does not continue,
/// each with the decision of the default mode and of the permission bypass. These are the
/// decisions the same lines got before this SPEC.
const COMMENTED: [(&str, &str, &str); 19] = [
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

    /// The `would_block` lines of the direct-merge rule, in the engine log of the project
    /// folder or of its HOME folder.
    fn merge_blocks(&self) -> usize {
        let logs = [
            moai_cli::state_root::path(&self.own, "receipts/hook-engine.jsonl"),
            moai_cli::home_root::path(&self.home).join("projects/demo/receipts/hook-engine.jsonl"),
        ];
        logs.iter()
            .map(|log| fs::read_to_string(log).unwrap_or_default())
            .flat_map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>())
            .map(|line| serde_json::from_str::<Value>(&line).unwrap())
            .filter(|line| line["kind"] == "would_block" && line["rule"] == "merge_confirm")
            .count()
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

/// Each line gets the decisions of its row, in the default mode and in the permission bypass.
fn assert_decisions(rows: &[(&str, &str, &str)], what: &str) {
    let world = World::new();
    let mut wrong = Vec::new();
    for (command, default, bypass) in rows {
        for (mode, want) in MODES.into_iter().zip([default, bypass]) {
            let got = world.answer(command, mode);
            if got.0 != *want {
                wrong.push(format!("{mode} {command:?}: {} instead of {want}", got.0));
            }
        }
    }
    assert!(wrong.is_empty(), "{what}:\n{}", wrong.join("\n"));
}

#[test]
fn a_backslash_newline_in_a_comment_keeps_the_earlier_answer() {
    assert_decisions(&COMMENTED, "lines judged unlike before");
}

#[test]
fn a_newline_the_shell_keeps_is_read_as_before() {
    assert_decisions(&KEPT, "lines judged unlike before");
}

#[test]
fn a_line_the_comment_keeping_reading_leaves_unjoined_is_answered_like_one_line() {
    let rows: Vec<(&str, &str, &str)> = UNSURE
        .iter()
        .flat_map(|(one_line, split, default, bypass)| {
            [(*one_line, *default, *bypass), (*split, *default, *bypass)]
        })
        .collect();
    assert_decisions(&rows, "answered unlike the one-line command");
}

#[test]
fn a_line_only_one_reading_judges_gets_the_strongest_answer() {
    assert_decisions(&STRONGEST, "lines without the strongest answer");
}

/// The claim hook looks at a line when any reading finds a commit or push in it, and refuses it
/// when the check under any of them refuses.
#[test]
fn a_continuation_line_reaches_the_claim_check_under_every_reading() {
    let world = World::new();
    // The first push only the earlier reading finds, the second only a joining one.
    // A pass of the hook prints nothing, so its reason is read through the library.
    for command in [
        "bash -c \"true # c \\\ngit push -f origin feature\"",
        "git \\\npush origin feature",
    ] {
        // The command line asks this before it runs the check at all.
        assert!(is_commit_or_push(command), "{command:?} stops at the gate");
        let transport = RecordedTransport::new(vec![]);
        let input = World::claim_input(&world.own, command);
        let verdict = hook_cli(&world.own, &input, &transport, &SystemClock).unwrap();
        let reason = verdict["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("the branch is not issue/<n>"),
            "{command:?} was not checked: {verdict}"
        );
    }
    // Only the reading that joins every line sees git commit in two folders here.
    let command = "echo `x`#; git -C ../primary commit -m a; git \\\ncommit -m b";
    let (code, stderr) = world.claim(command);
    assert_eq!(code, 2, "{command:?}: {stderr}");
    assert!(
        stderr.contains("more than one folder"),
        "{command:?}: {stderr}"
    );
}

/// A double-quoted word of about 48 KB with 12,000 continuations, followed by `tail`. The run
/// of `#` and the substitution make the comment-keeping reading ask at every continuation
/// whether the text may hold a comment.
fn long_continued(tail: &str) -> String {
    let size = 24_000;
    format!(
        "echo \"a{}$(x){}\"{tail}",
        "#".repeat(size),
        "\\\n".repeat(size / 2)
    )
}

/// Reading a long continued line takes time in proportion to its length, so both hooks answer
/// it before the host stops waiting.
#[test]
fn a_long_continued_command_is_answered_inside_the_hook_timeout() {
    let world = World::new();
    let mut took = Vec::new();
    let command = long_continued("; git push -f origin feature");
    for (mode, want) in MODES.into_iter().zip(["ask", "deny"]) {
        let start = Instant::now();
        let got = world.answer(&command, mode);
        took.push((mode, start.elapsed()));
        assert_eq!(got.0, want, "{mode}: {}", got.1);
    }
    let command = long_continued("; git -C ../primary commit -m a; git commit -m b");
    let start = Instant::now();
    let (code, stderr) = world.claim(&command);
    took.push(("claim-verify", start.elapsed()));
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("more than one folder"), "{stderr}");
    assert!(
        took.iter().all(|(_, time)| *time < HOOK_TIMEOUT),
        "answered after the hook timeout: {took:?}"
    );
}

/// Two readings find the merge in this line; the observed rule still writes it down once.
#[test]
fn a_continued_merge_line_writes_one_log_line() {
    let world = World::new();
    let answer = world.answer("gh pr \\\nmerge 5", MODES[0]);
    assert_eq!(answer.0, "allow", "observe lets the call go on: {answer:?}");
    assert_eq!(world.merge_blocks(), 1);
}
