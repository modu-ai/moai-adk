//! SPEC-20261202-claude-code-cli-hints: the Claude Code hint at the ask sites a session reaches.
//!
//! What this file proves: when a `moai` command declines to ask a person a question because
//! stdin and stderr are not both terminals, it prints exactly one hint line on stderr when the
//! run is a Claude Code session (`CLAUDECODE=1`, or `CLAUDE_CODE_CHILD_SESSION=1` alone), and no
//! hint line at all when neither variable is set. Five ask sites are driven end to end through
//! the real binary in temporary worlds: the `moai update` confirm, the `moai update` model
//! questions, the `moai update` agent-file conflict chooser, the `key-remove` confirm, and the
//! `language-setup` interactive questions. The hint sentence itself is not written yet, so the
//! tests judge it by a stable marker (below): the AC-1 and AC-2 tests fail until the hint
//! exists, and the AC-3 test passes today and pins the output this SPEC keeps.
//!
//! No judged command hangs: stdin ends at once (a null device, which reads end of input
//! immediately), except the `language-setup` cases, which are fed four empty answers so their
//! four question prompts are all exercised; their input then ends and the command ends on the
//! suggested defaults. Every spawn runs under `output_within`'s time limit, which kills a
//! command that is still running instead of waiting for it.
//!
//! The env-pin rule: the session that runs these tests is itself a Claude Code session
//! (`CLAUDECODE=1` and `CLAUDE_CODE_CHILD_SESSION=1` are set on this process), and every spawned
//! binary would inherit them. Every spawn therefore calls `CleanEnv::clean_env()`, which clears
//! the inherited environment, and then sets exactly the variables its case needs — `PATH`,
//! `HOME`, `LC_ALL`, and the case's session variable, nothing else. No assertion may pass
//! because of an inherited variable: the outside cases remove both names explicitly.
//!
//! The marker contract (until the hint sentence lands): a hint line is a stderr line that
//! contains the exact substring `Claude Code` and the word `terminal`, both case-sensitive.
//! Exactly one such line is required inside a session and zero outside; nothing these commands
//! print today carries both, so the count moves from 0 to exactly 1 when the sentence lands.
//! The sentence this file waits for must NOT contain the substring `(en/ko/ja/zh)`: another
//! test counts those (`tests/language_three_questions.rs::the_terminal_step_asks_four_prompts`
//! counts four, the four question prompts).

#![cfg(unix)]

mod common;
use common::pty::output_within;
use common::CleanEnv;

use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread::sleep,
    time::Duration,
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;
/// The person's flat agent file: it matches neither the record nor the render nor the package
/// file (the same bytes `tests/update_flat_agents_tty.rs` keeps).
const MINE: &str = "my own old copy\n";
/// One more line than the install wrote: the package beside the binary then differs from the
/// home's installed copy, so the next `update` has something to apply and the confirm question
/// is reached (the reference fixture's shape).
const ADDED: &str = "\nA line added after the install.\n";

/// Which Claude Code session variables a spawn sees. `clean_env` has already cleared the
/// environment this test process inherited, and the two names are removed explicitly so each
/// case's contract stays readable in the code.
enum Session {
    /// Neither variable: a person's pipe, the outside of Claude Code.
    Outside,
    /// `CLAUDECODE=1` only.
    Code,
    /// `CLAUDE_CODE_CHILD_SESSION=1` only, with `CLAUDECODE` removed.
    ChildSession,
}

impl Session {
    fn apply(self, cmd: &mut Command) {
        cmd.env_remove("CLAUDECODE");
        cmd.env_remove("CLAUDE_CODE_CHILD_SESSION");
        match self {
            Session::Outside => {}
            Session::Code => {
                cmd.env("CLAUDECODE", "1");
            }
            Session::ChildSession => {
                cmd.env("CLAUDE_CODE_CHILD_SESSION", "1");
            }
        }
    }
}

/// One `moai` spawn: clean environment, `PATH`, `HOME`, `LC_ALL` and the case's session
/// variables only; stdin ends at once unless `input` is given (the four empty answers of the
/// language case); all three streams are piped; the spawn is under `output_within`'s kill limit
/// so a judged command can never hang the test.
fn run_in(
    exe: &Path,
    cwd: &Path,
    home: &Path,
    session: Session,
    args: &[&str],
    input: Option<&[u8]>,
) -> Output {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .clean_env()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home)
        .env("LC_ALL", "C")
        .env("GIT_CEILING_DIRECTORIES", home)
        .current_dir(cwd);
    session.apply(&mut cmd);
    output_within(&mut cmd, input)
}

fn run_moai(fx: &Fx, session: Session, args: &[&str], input: Option<&[u8]>) -> Output {
    run_in(&fx.exe, &fx.home, &fx.home, session, args, input)
}

/// The envelope of a success: `ok` on the top level, the command's `result` returned.
fn envelope(out: &Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "envelope JSON on stdout: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn stderr_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The stable marker of the hint line, until the sentence lands: a stderr line that carries the
/// exact substring `Claude Code` and the word `terminal`, both case-sensitive.
///
/// @cc:careful the hint sentence this file waits for must contain both marker words and must
/// NOT contain `(en/ko/ja/zh)` — `tests/language_three_questions.rs` counts those four prompts.
fn hint_lines(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|l| l.contains("Claude Code") && l.contains("terminal"))
        .collect()
}

/// Exactly one marker line on `stderr`, and that line does not carry the language-code list
/// another test counts.
fn assert_exactly_one_hint(case: &str, stderr: &str) {
    let lines = hint_lines(stderr);
    assert_eq!(
        lines.len(),
        1,
        "{case}: want exactly one hint line, saw {}:\n{stderr}",
        lines.len()
    );
    assert!(
        !lines[0].contains("(en/ko/ja/zh)"),
        "{case}: the hint line must not carry the language-code list: {}",
        lines[0]
    );
}

/// No marker line at all: the outside-of-Claude-Code output is as before this SPEC.
fn assert_no_hint(case: &str, stderr: &str) {
    let lines = hint_lines(stderr);
    assert!(
        lines.is_empty(),
        "{case}: want no hint line outside Claude Code, saw {}:\n{stderr}",
        lines.len()
    );
}

/// A decline stays quiet, as before this SPEC: no `[y/N]` prompt anywhere on stderr.
fn assert_no_question(case: &str, stderr: &str) {
    assert!(
        !stderr.contains("[y/N]"),
        "{case}: a question prompt was written: {stderr}"
    );
}

struct Fx {
    _tmp: TempDir,
    home: PathBuf,
    exe: PathBuf,
    version: PathBuf,
}

impl Fx {
    /// The person's flat agent file beside the installed nested one.
    fn flat_impl(&self) -> PathBuf {
        self.home.join(".claude/agents/moai-impl.md")
    }
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_tree(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}

/// A temporary HOME holding a copy of the binary in a version folder with the real skill package
/// and agent sources beside it, after one scripted `update --confirm` has applied everything:
/// the base agents are installed nested and the next `update` has nothing to apply (the fixture
/// of `tests/update_flat_agents_tty.rs`, spawned through this file's pinned helper). The
/// fixture's own spawns run with neither session variable, so the hint never reaches them.
fn installed() -> Fx {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let version = moai_cli::home_root::path(&home).join("versions/a");
    fs::create_dir_all(version.join("bin")).unwrap();
    let exe = version.join("bin/moai-cli");
    common::copy_executable(Path::new(EXE), &exe);
    fs::hard_link(&exe, version.join("bin/moai")).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    copy_tree(&repo.join("skills/moai"), &version.join("skills/moai"));
    copy_tree(&repo.join("agents"), &version.join("agents"));
    let fx = Fx {
        _tmp: tmp,
        home,
        exe,
        version,
    };
    let preview = envelope(&run_moai(&fx, Session::Outside, &["update"], None));
    let digest = preview["plan_digest"].as_str().unwrap().to_string();
    let applied = envelope(&run_moai(
        &fx,
        Session::Outside,
        &["update", "--confirm", &digest],
        None,
    ));
    assert_eq!(applied["mode"], json!("applied"), "{applied}");
    assert_eq!(applied["agents_result"]["state"], json!("applied"));
    sleep(Duration::from_millis(1100)); // receipts carry second-resolution timestamps
    let again = envelope(&run_moai(&fx, Session::Outside, &["update"], None));
    assert_eq!(again["nothing_to_apply"], json!(true), "{again}");
    fx
}

/// A temporary HOME and, inside it, a working directory that is not a git work tree (the world
/// of `tests/key_vault_cli.rs`): the vault entry is picked with `--shared`.
fn key_world() -> (TempDir, PathBuf, PathBuf) {
    let dir = TempDir::new().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    let work = home.join("work");
    fs::create_dir(&work).unwrap();
    (dir, home, work)
}

/// A temporary HOME and a fresh project for `language-setup`: a profile without a `language`
/// value (the command refuses a folder without a profile at all) and nothing else. The shape of
/// `tests/language_three_questions.rs`.
fn language_world() -> (TempDir, PathBuf, PathBuf) {
    let dir = TempDir::new().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap().join("home");
    fs::create_dir(&home).unwrap();
    let root = fs::canonicalize(dir.path()).unwrap().join("project");
    fs::create_dir_all(root.join(".moai-cli")).unwrap();
    let decision = |id: &str, value: &str| json!({"id": id, "topic": id, "value": value, "source": "user", "scope": "project"});
    let profile = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "interview_revision": "r1",
        "decisions": [
            decision("review_blocks", "a change without a test"),
            decision("protected", "the billing module"),
        ],
    });
    let mut bytes = serde_json::to_vec_pretty(&profile).unwrap();
    bytes.push(b'\n');
    fs::write(root.join(".moai-cli/project.yaml"), bytes).unwrap();
    (dir, home, root)
}

/// A synthetic key that cannot be a real one.
fn synthetic_key() -> String {
    format!("moai-test-key-{}-{}", std::process::id(), line!())
}

/// Edits the package copy beside the fixture's binary, so the next `update` has a write pending
/// and the confirm question is reached.
fn add_a_pending_write(fx: &Fx) {
    let skill = fx.version.join("skills/moai/SKILL.md");
    let text = fs::read_to_string(&skill).unwrap();
    fs::write(&skill, format!("{text}{ADDED}")).unwrap();
}

/// SPEC-20261202-claude-code-cli-hints AC-1 (REQ-1, REQ-2): with `CLAUDECODE=1` and stdin and
/// stderr not terminals, each of the five ask sites declines quietly exactly as today and adds
/// exactly one hint line on stderr, naming the question it skipped. Fails until the hint
/// exists; the marker count seen today is 0 for every case.
#[test]
fn a_declined_question_inside_claude_code_gets_one_hint_line() {
    let mut seen: Vec<(&str, String)> = Vec::new();

    // (a) the `update` confirm decline: a write is pending, so a person at a terminal would be
    // asked; the piped run keeps the preview envelope.
    {
        let fx = installed();
        add_a_pending_write(&fx);
        let out = run_moai(&fx, Session::Code, &["update"], None);
        assert!(
            out.status.success(),
            "update confirm: {}",
            stderr_text(&out)
        );
        let v = envelope(&out);
        assert_eq!(v["mode"], json!("preview"), "update confirm: {v}");
        assert_eq!(v["nothing_to_apply"], json!(false), "update confirm: {v}");
        let stderr = stderr_text(&out);
        assert_no_question("update confirm", &stderr);
        seen.push(("update confirm decline", stderr));
    }

    // (b) the model questions decline: nothing to apply and no saved model setting, so a person
    // at a terminal would be asked; the piped envelope keeps its `nothing_to_apply` answer and
    // no `models` part.
    {
        let fx = installed();
        let out = run_moai(&fx, Session::Code, &["update"], None);
        assert!(
            out.status.success(),
            "model questions: {}",
            stderr_text(&out)
        );
        let v = envelope(&out);
        assert_eq!(v["mode"], json!("preview"), "model questions: {v}");
        assert_eq!(v["nothing_to_apply"], json!(true), "model questions: {v}");
        assert_eq!(v.get("models"), None, "model questions: {v}");
        seen.push(("update model questions decline", stderr_text(&out)));
    }

    // (c) the agent-file conflict chooser decline: the person's flat file differs from the
    // package; the confirmed apply keeps it, answers `partial`, and only the chooser's hint may
    // appear (a scripted run never opens the model questions).
    {
        let fx = installed();
        fs::create_dir_all(fx.home.join(".claude/agents")).unwrap();
        fs::write(fx.flat_impl(), MINE).unwrap();
        let preview = envelope(&run_moai(&fx, Session::Outside, &["update"], None));
        let digest = preview["plan_digest"].as_str().unwrap().to_string();
        let out = run_moai(&fx, Session::Code, &["update", "--confirm", &digest], None);
        assert!(
            out.status.success(),
            "conflict chooser: {}",
            stderr_text(&out)
        );
        let v = envelope(&out);
        assert_eq!(v["mode"], json!("applied"), "conflict chooser: {v}");
        assert_eq!(
            v["agents_result"]["state"],
            json!("partial"),
            "conflict chooser: {v}"
        );
        assert_eq!(
            v["agents_result"]["kept"],
            json!(["claude:moai-impl.md"]),
            "conflict chooser: {v}"
        );
        assert_eq!(fs::read_to_string(fx.flat_impl()).unwrap(), MINE);
        let stderr = stderr_text(&out);
        assert_no_question("conflict chooser", &stderr);
        seen.push(("update agent conflict chooser decline", stderr));
    }

    // (d) the `key-remove` confirm decline: one stored entry and no `--yes`, so a person at a
    // terminal would be asked; the preview JSON answers as before.
    {
        let (_dir, home, work) = key_world();
        let key = synthetic_key();
        let set = run_in(
            Path::new(EXE),
            &work,
            &home,
            Session::Outside,
            &["key-set", "glm", "--shared"],
            Some(key.as_bytes()),
        );
        assert!(set.status.success(), "key set: {}", stderr_text(&set));
        let entry = moai_cli::home_root::path(&home).join("vault/_shared/glm.key");
        assert!(entry.exists(), "the key-set fixture stored nothing");
        let out = run_in(
            Path::new(EXE),
            &work,
            &home,
            Session::Code,
            &["key-remove", "glm", "--shared"],
            None,
        );
        assert!(out.status.success(), "key remove: {}", stderr_text(&out));
        let v = envelope(&out);
        assert_eq!(v["exists"], json!(true), "key remove: {v}");
        assert_eq!(v["removed"], json!(false), "key remove: {v}");
        assert!(entry.exists(), "the declined remove deleted the entry");
        let stderr = stderr_text(&out);
        assert_no_question("key remove", &stderr);
        seen.push(("key-remove confirm decline", stderr));
    }

    // (e) the `language-setup` questions decline: the four prompts are written and the empty
    // answers keep the suggested values, exactly as today; one hint line joins them.
    {
        let (_dir, home, root) = language_world();
        let root_str = root.to_str().unwrap().to_string();
        let out = run_in(
            Path::new(EXE),
            &root,
            &home,
            Session::Code,
            &["language-setup", root_str.as_str()],
            Some(b"\n\n\n\n"),
        );
        assert!(
            out.status.success(),
            "language setup: {}",
            stderr_text(&out)
        );
        let v = envelope(&out);
        assert_eq!(v["profile_written"], json!(false), "language setup: {v}");
        assert_eq!(
            v["language"],
            json!({
                "user_chat": "en",
                "commit_messages": "en",
                "instruction_files": "en",
                "documents": "en",
            }),
            "language setup: {v}"
        );
        let stderr = stderr_text(&out);
        assert_eq!(
            stderr.matches("(en/ko/ja/zh)").count(),
            4,
            "four question prompts: {stderr}"
        );
        seen.push(("language-setup questions decline", stderr));
    }

    // One report over all five cases, so a red run shows every case's count at once.
    let report: Vec<String> = seen
        .iter()
        .map(|(name, stderr)| {
            format!(
                "{name}: marker lines = {} (want 1)\nstderr:\n{stderr}",
                hint_lines(stderr).len()
            )
        })
        .collect();
    assert!(
        seen.iter().all(|(_, s)| hint_lines(s).len() == 1),
        "the hint marker count per case, as the runs saw it:\n{}",
        report.join("\n---\n")
    );
    for (name, stderr) in &seen {
        assert_exactly_one_hint(name, stderr);
    }
}

/// SPEC-20261202-claude-code-cli-hints AC-2 (REQ-1): with only `CLAUDE_CODE_CHILD_SESSION=1` set
/// (`CLAUDECODE` removed), the same update-confirm case gets the same one hint line. Fails until
/// the hint exists.
#[test]
fn a_hint_is_gated_on_the_child_session_variable_too() {
    let fx = installed();
    add_a_pending_write(&fx);
    let out = run_moai(&fx, Session::ChildSession, &["update"], None);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let v = envelope(&out);
    assert_eq!(v["mode"], json!("preview"), "{v}");
    assert_eq!(v["nothing_to_apply"], json!(false), "{v}");
    let stderr = stderr_text(&out);
    assert_no_question("child session only", &stderr);
    assert_exactly_one_hint("child session only", &stderr);
}

/// SPEC-20261202-claude-code-cli-hints AC-3 (REQ-3): with neither variable set, the same five
/// commands print no hint line, and every answer and printed line is as before this SPEC. The
/// `language-setup` case still shows its four question prompts — the existing behavior this
/// SPEC keeps. Passes today; it pins what the hint must not disturb.
#[test]
fn a_hint_is_absent_outside_claude_code() {
    // (a) the update confirm: the preview envelope, no question, no hint.
    {
        let fx = installed();
        add_a_pending_write(&fx);
        let out = run_moai(&fx, Session::Outside, &["update"], None);
        assert!(
            out.status.success(),
            "update confirm: {}",
            stderr_text(&out)
        );
        let v = envelope(&out);
        assert_eq!(v["mode"], json!("preview"), "update confirm: {v}");
        assert_eq!(v["nothing_to_apply"], json!(false), "update confirm: {v}");
        let stderr = stderr_text(&out);
        assert_no_question("update confirm", &stderr);
        assert_no_hint("update confirm", &stderr);
    }

    // (b) the model questions: nothing to apply, no `models` part, no hint.
    {
        let fx = installed();
        let out = run_moai(&fx, Session::Outside, &["update"], None);
        assert!(
            out.status.success(),
            "model questions: {}",
            stderr_text(&out)
        );
        let v = envelope(&out);
        assert_eq!(v["nothing_to_apply"], json!(true), "model questions: {v}");
        assert_eq!(v.get("models"), None, "model questions: {v}");
        assert_no_hint("model questions", &stderr_text(&out));
    }

    // (c) the agent-file conflict chooser: kept, `partial`, no hint.
    {
        let fx = installed();
        fs::create_dir_all(fx.home.join(".claude/agents")).unwrap();
        fs::write(fx.flat_impl(), MINE).unwrap();
        let preview = envelope(&run_moai(&fx, Session::Outside, &["update"], None));
        let digest = preview["plan_digest"].as_str().unwrap().to_string();
        let out = run_moai(
            &fx,
            Session::Outside,
            &["update", "--confirm", &digest],
            None,
        );
        assert!(
            out.status.success(),
            "conflict chooser: {}",
            stderr_text(&out)
        );
        let v = envelope(&out);
        assert_eq!(v["mode"], json!("applied"), "conflict chooser: {v}");
        assert_eq!(
            v["agents_result"]["state"],
            json!("partial"),
            "conflict chooser: {v}"
        );
        assert_eq!(
            v["agents_result"]["kept"],
            json!(["claude:moai-impl.md"]),
            "conflict chooser: {v}"
        );
        assert_eq!(fs::read_to_string(fx.flat_impl()).unwrap(), MINE);
        assert_no_hint("conflict chooser", &stderr_text(&out));
    }

    // (d) the key-remove confirm: the preview answers, the entry stays, no hint.
    {
        let (_dir, home, work) = key_world();
        let key = synthetic_key();
        let set = run_in(
            Path::new(EXE),
            &work,
            &home,
            Session::Outside,
            &["key-set", "glm", "--shared"],
            Some(key.as_bytes()),
        );
        assert!(set.status.success(), "key set: {}", stderr_text(&set));
        let entry = moai_cli::home_root::path(&home).join("vault/_shared/glm.key");
        assert!(entry.exists(), "the key-set fixture stored nothing");
        let out = run_in(
            Path::new(EXE),
            &work,
            &home,
            Session::Outside,
            &["key-remove", "glm", "--shared"],
            None,
        );
        assert!(out.status.success(), "key remove: {}", stderr_text(&out));
        let v = envelope(&out);
        assert_eq!(v["exists"], json!(true), "key remove: {v}");
        assert_eq!(v["removed"], json!(false), "key remove: {v}");
        assert!(entry.exists(), "the declined remove deleted the entry");
        let stderr = stderr_text(&out);
        assert_no_question("key remove", &stderr);
        assert_no_hint("key remove", &stderr);
    }

    // (e) language-setup: the four prompts still appear, the profile outcome is unchanged, and
    // no hint joins them.
    {
        let (_dir, home, root) = language_world();
        let root_str = root.to_str().unwrap().to_string();
        let out = run_in(
            Path::new(EXE),
            &root,
            &home,
            Session::Outside,
            &["language-setup", root_str.as_str()],
            Some(b"\n\n\n\n"),
        );
        assert!(
            out.status.success(),
            "language setup: {}",
            stderr_text(&out)
        );
        let v = envelope(&out);
        assert_eq!(v["profile_written"], json!(false), "language setup: {v}");
        assert_eq!(
            v["language"],
            json!({
                "user_chat": "en",
                "commit_messages": "en",
                "instruction_files": "en",
                "documents": "en",
            }),
            "language setup: {v}"
        );
        let stderr = stderr_text(&out);
        assert_eq!(
            stderr.matches("(en/ko/ja/zh)").count(),
            4,
            "four question prompts: {stderr}"
        );
        assert_no_hint("language setup", &stderr);
    }
}
