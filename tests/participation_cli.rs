//! SPEC-20261208-improvement-participation: the recorded answer, and what a panic does for a
//! participating user at a terminal. Every case runs the built binary with a temporary HOME and
//! a fake `gh`; the real HOME is never read or written and nothing leaves the machine. The panic
//! comes from `MOAI_TEST_PANIC`, a file holding the message, which only a debug build reads.

#![cfg(unix)]

mod common;

use common::pty::{Screen, Terminal};
use common::CleanEnv as _;
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::PathBuf,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const EXE: &str = common::MOAI_BIN;
const NEW_ISSUE: &str = "https://github.com/modu-ai/moai-adk/issues/new";
const FILE: &str = "config/participation.yaml";

const FAKE_GH: &str = r#"#!/bin/sh
dir=${0%/*}
printf '%s\n' "$*" >> "$dir/calls"
if [ "$1" = auth ]; then
    if [ -f "$dir/signed-out" ]; then exit 1; fi
    exit 0
fi
if [ "$1 $2" = "issue create" ]; then
    printf 'GH_REPO=%s GH_HOST=%s\n' "${GH_REPO-unset}" "${GH_HOST-unset}" > "$dir/env"
    cat > "$dir/body"
    if [ -f "$dir/slow" ]; then exec sleep 30; fi
    if [ -f "$dir/fail" ]; then exit 1; fi
    echo "https://github.com/modu-ai/moai-adk/issues/1"
fi
"#;

struct World {
    _dir: TempDir,
    home: PathBuf,
    project: PathBuf,
    gh: PathBuf,
}

impl World {
    fn new() -> World {
        let dir = TempDir::new().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let home = root.join("quincyhome");
        let project = root.join("Acme-Secret-Project");
        let gh = root.join("fake-bin");
        for p in [&home, &project, &gh] {
            fs::create_dir(p).unwrap();
        }
        fs::create_dir(moai_cli::home_root::path(&home)).unwrap();
        let exe = gh.join("gh");
        fs::write(&exe, FAKE_GH).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        World {
            _dir: dir,
            home,
            project,
            gh,
        }
    }

    fn state_file(&self) -> PathBuf {
        moai_cli::home_root::path(&self.home).join(FILE)
    }

    fn path_with_gh(&self) -> String {
        format!("{}:/usr/bin:/bin", self.gh.display())
    }

    /// `moai <args>` with pipes, as a script runs it.
    fn call(&self, args: &[&str]) -> (i32, Value, String) {
        let out = Command::new(EXE)
            .args(args)
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", "/usr/bin:/bin")
            .current_dir(&self.project)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn join(&self) {
        let (code, json, err) = self.call(&["participation", "on"]);
        assert_eq!(code, 0, "{json} {err}");
    }

    /// A panicking `moai <args>` at a terminal, with `message` as the panic text.
    fn terminal(&self, message: &str, args: &[&str]) -> Terminal {
        let file = self.gh.join("panic-message");
        fs::write(&file, message).unwrap();
        Terminal::new(EXE)
            .args(args)
            .cwd(&self.project)
            .env("HOME", &self.home)
            .env("PATH", self.path_with_gh())
            .env("MOAI_LANG", "en")
            .env("MOAI_TEST_PANIC", &file)
    }

    fn panic(&self, message: &str, answer: &str) -> Screen {
        self.terminal(message, &["card", "note"])
            .answer(answer)
            .run()
    }

    fn gh_calls(&self) -> Vec<String> {
        fs::read_to_string(self.gh.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn creates(&self) -> usize {
        self.gh_calls()
            .iter()
            .filter(|c| c.starts_with("issue create"))
            .count()
    }

    fn flag(&self, name: &str) {
        fs::write(self.gh.join(name), "").unwrap();
    }
}

/// The part of a screen from the draft on; today's panic message is above it.
fn draft_part(screen: &Screen) -> &str {
    let at = screen
        .text
        .find("Title: ")
        .unwrap_or_else(|| panic!("no draft on screen:\n{}", screen.text));
    &screen.text[at..]
}

fn no_draft(w: &World, screen: &Screen, case: &str) {
    assert_eq!(screen.code, Some(101), "{case}: {}", screen.text);
    assert!(
        screen.text.contains("a plain failure"),
        "{case}: {}",
        screen.text
    );
    for unwanted in ["Title: ", "[y/N]", NEW_ISSUE] {
        assert!(!screen.text.contains(unwanted), "{case}: {}", screen.text);
    }
    assert_eq!(w.gh_calls(), Vec::<String>::new(), "{case}");
}

// --- consent (AC-4) ----------------------------------------------------------------------

#[test]
fn consent_is_recorded_shown_and_changed() {
    let w = World::new();
    let (code, json, err) = w.call(&["participation"]);
    assert_eq!(code, 0, "{json} {err}");
    assert_eq!(json["result"]["recorded"], Value::Null, "{json}");
    assert!(!w.state_file().exists(), "a status read writes nothing");

    for (word, recorded) in [("on", "on"), ("off", "off"), ("on", "on")] {
        let (code, json, err) = w.call(&["participation", word]);
        assert_eq!(code, 0, "{json} {err}");
        assert_eq!(json["result"]["written"], true, "{json}");
        let (_, json, _) = w.call(&["participation"]);
        assert_eq!(json["result"]["recorded"], recorded, "{json}");
    }
}

#[test]
fn consent_if_absent_keeps_a_recorded_answer() {
    let w = World::new();
    let (_, json, _) = w.call(&["participation", "off", "--if-absent"]);
    assert_eq!(json["result"]["written"], true, "{json}");
    let before = fs::read(w.state_file()).unwrap();
    let (code, json, _) = w.call(&["participation", "on", "--if-absent"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["result"]["written"], false, "{json}");
    assert_eq!(json["result"]["reason"], "exists", "{json}");
    assert_eq!(fs::read(w.state_file()).unwrap(), before);
}

#[test]
fn consent_creates_no_home_state_folder() {
    let w = World::new();
    fs::remove_dir(moai_cli::home_root::path(&w.home)).unwrap();
    let (code, json, err) = w.call(&["participation", "on"]);
    assert_eq!(code, 0, "{json} {err}");
    assert_eq!(json["result"]["written"], false, "{json}");
    assert_eq!(json["result"]["reason"], "no_home_state", "{json}");
    assert!(!moai_cli::home_root::path(&w.home).exists());
}

#[test]
fn consent_file_that_is_a_link_a_folder_or_broken_is_never_written() {
    for kind in ["link", "folder", "broken"] {
        let w = World::new();
        let file = w.state_file();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let target = w.home.join("elsewhere");
        match kind {
            "link" => {
                fs::write(&target, r#"{"participation":{"enabled":true}}"#).unwrap();
                symlink(&target, &file).unwrap();
            }
            "folder" => fs::create_dir(&file).unwrap(),
            _ => fs::write(&file, "not json").unwrap(),
        }
        let (code, json, _) = w.call(&["participation", "on"]);
        assert_eq!(code, 1, "{kind}: {json}");
        let (_, json, _) = w.call(&["participation"]);
        assert_eq!(json["result"]["recorded"], Value::Null, "{kind}: {json}");
        if kind == "broken" {
            assert_eq!(fs::read_to_string(&file).unwrap(), "not json");
        }
        no_draft(&w, &w.panic("a plain failure", "y\n"), kind);
    }
}

// --- silence (AC-5) ----------------------------------------------------------------------

#[test]
fn silent_without_a_recorded_yes() {
    let w = World::new();
    no_draft(&w, &w.panic("a plain failure", "y\n"), "no answer recorded");
    assert!(!w.state_file().exists());
    w.call(&["participation", "off"]);
    let before = fs::read(w.state_file()).unwrap();
    no_draft(&w, &w.panic("a plain failure", "y\n"), "recorded no");
    assert_eq!(fs::read(w.state_file()).unwrap(), before);
}

#[test]
fn silent_when_the_run_is_not_interactive() {
    let w = World::new();
    w.join();
    let before = fs::read(w.state_file()).unwrap();
    let args = ["card", "note"];
    let run = |t: Terminal| t.answer("y\n").run();
    let term = || w.terminal("a plain failure", &args);

    let piped_in = run(term().stdin_not_a_terminal());
    no_draft(&w, &piped_in, "stdin is not a terminal");

    let piped_err = term().stderr_not_a_terminal().answer("y\n").run();
    assert_eq!(piped_err.code, Some(101));
    assert!(
        !piped_err.stderr.contains("Title: "),
        "{}",
        piped_err.stderr
    );
    assert_eq!(w.gh_calls(), Vec::<String>::new());

    for (name, value) in [
        ("CI", "true"),
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_CHILD_SESSION", "1"),
        ("MOAI_OUTPUT", "quiet"),
    ] {
        no_draft(&w, &run(term().env(name, value)), name);
    }
    no_draft(
        &w,
        &run(w.terminal("a plain failure", &["card", "list", "--json"])),
        "--json",
    );
    no_draft(
        &w,
        &run(w.terminal("a plain failure", &["hook-dispatch"])),
        "hook",
    );
    assert_eq!(fs::read(w.state_file()).unwrap(), before);
}

// --- the draft (AC-6) ---------------------------------------------------------------------

#[test]
fn draft_holds_no_path_value_secret_name_or_argument() {
    let w = World::new();
    w.join();
    // Built at run time, so no token-shaped text sits in the repository.
    let prefix = moai_cli::redact::secret_shapes()
        .into_iter()
        .find(|s| s.starts_with("gh"))
        .unwrap();
    let token = format!("{prefix}abcdefghijklmnopqrstuvwx");
    let message = format!(
        "failed in Acme-Secret-Project for zelda-user quincyhome with env hunter2value \
         token {token} mail someone@example.org value \"Private Customer\" key=topsecret \
         at /Users/zelda/Secret Client/notes.md\nsecond-line-never-shown"
    );
    let screen = w
        .terminal(&message, &["card", "note", "C-1", "--body", "ARGVALUE123"])
        .env("USER", "zelda-user")
        .env("MY_SETTING", "hunter2value")
        .answer("n\n")
        .run();
    let draft = draft_part(&screen);
    for secret in [
        "Acme-Secret-Project",
        "zelda",
        "quincyhome",
        "hunter2value",
        token.as_str(),
        "someone@example.org",
        "Private Customer",
        "topsecret",
        "Secret Client",
        "notes.md",
        "second-line-never-shown",
        "ARGVALUE123",
        "C-1",
    ] {
        assert!(!draft.contains(secret), "{secret} is in:\n{draft}");
    }
    assert!(draft.contains("\nCommand: card note\n"), "{draft}");
    assert!(
        draft.contains("\nLocation: src/participation.rs:"),
        "{draft}"
    );
    assert!(draft.contains("\nmoai version: "), "{draft}");
    assert!(draft.contains("\nOS: "), "{draft}");
    assert!(draft.contains("\nError: failed in "), "{draft}");
}

#[test]
fn draft_error_line_is_at_most_300_characters() {
    let w = World::new();
    w.join();
    let screen = w.panic(&"word ".repeat(200), "n\n");
    let line = draft_part(&screen)
        .lines()
        .find_map(|l| l.strip_prefix("Error: "))
        .unwrap();
    assert!(line.chars().count() <= 300, "{}", line.chars().count());
}

// --- sending (AC-7) -----------------------------------------------------------------------

#[test]
fn send_only_on_yes() {
    for answer in ["n\n", "\n", "nope\n"] {
        let w = World::new();
        w.join();
        let screen = w.panic("a plain failure", answer);
        assert_eq!(screen.code, Some(101), "{}", screen.text);
        assert!(screen.text.contains("[y/N] "), "{}", screen.text);
        assert!(
            screen
                .text
                .contains("public repository github.com/modu-ai/moai-adk"),
            "{}",
            screen.text
        );
        assert_eq!(w.creates(), 0, "{answer:?}: {:?}", w.gh_calls());
    }
}

#[test]
fn send_runs_gh_once_with_the_shown_body() {
    let w = World::new();
    w.join();
    let screen = w
        .terminal("a plain failure", &["card", "note"])
        .env("GH_REPO", "someone/else")
        .env("GH_HOST", "example.org")
        .answer("y\n")
        .run();
    assert_eq!(screen.code, Some(101), "{}", screen.text);
    assert_eq!(w.creates(), 1, "{:?}", w.gh_calls());
    let create = w
        .gh_calls()
        .into_iter()
        .find(|c| c.starts_with("issue create"))
        .unwrap();
    assert!(
        create.contains("--repo github.com/modu-ai/moai-adk"),
        "{create}"
    );
    assert!(create.contains("--body-file -"), "{create}");
    assert_eq!(
        fs::read_to_string(w.gh.join("env")).unwrap(),
        "GH_REPO=unset GH_HOST=unset\n"
    );
    let body = fs::read_to_string(w.gh.join("body")).unwrap();
    assert!(body.starts_with("moai version: "), "{body}");
    assert!(
        draft_part(&screen).contains(&body),
        "{body}\n{}",
        screen.text
    );
    assert!(
        screen
            .text
            .contains("https://github.com/modu-ai/moai-adk/issues/1"),
        "{}",
        screen.text
    );
}

// --- what goes wrong (AC-8) ---------------------------------------------------------------

#[test]
fn failure_without_gh_or_signed_out_shows_the_address_and_asks_nothing() {
    for case in ["missing", "signed-out"] {
        let w = World::new();
        w.join();
        if case == "missing" {
            fs::remove_file(w.gh.join("gh")).unwrap();
        } else {
            w.flag("signed-out");
        }
        let screen = w
            .terminal("a plain failure", &["card", "note"])
            .env("PATH", w.gh.display().to_string())
            .run();
        assert_eq!(screen.code, Some(101), "{case}: {}", screen.text);
        assert!(draft_part(&screen).contains(NEW_ISSUE), "{}", screen.text);
        assert!(!screen.text.contains("[y/N]"), "{case}: {}", screen.text);
        assert_eq!(w.creates(), 0, "{case}");
    }
}

#[test]
fn failure_of_gh_is_reported_and_not_retried() {
    for case in ["fail", "slow"] {
        let w = World::new();
        w.join();
        w.flag(case);
        let screen = w
            .terminal("a plain failure", &["card", "note"])
            .env("MOAI_TEST_GH_TIMEOUT_MS", "2000")
            .answer("y\n")
            .run();
        assert_eq!(screen.code, Some(101), "{case}: {}", screen.text);
        assert!(
            screen.text.contains("may not have been created"),
            "{case}: {}",
            screen.text
        );
        assert!(screen.text.contains(NEW_ISSUE), "{case}: {}", screen.text);
        assert_eq!(w.creates(), 1, "{case}: {:?}", w.gh_calls());
    }
}

#[test]
fn failure_already_shown_is_not_shown_again() {
    let w = World::new();
    w.join();
    draft_part(&w.panic("a plain failure", "n\n"));
    let again = w.panic("a plain failure", "y\n");
    assert_eq!(again.code, Some(101), "{}", again.text);
    assert!(!again.text.contains("Title: "), "{}", again.text);
    assert_eq!(w.creates(), 0, "{:?}", w.gh_calls());
    // Another failure is still offered.
    draft_part(&w.panic("a different failure", "n\n"));
    let (_, json, _) = w.call(&["participation"]);
    assert_eq!(json["result"]["recorded"], "on", "{json}");
}

#[test]
fn failure_of_a_draft_that_cannot_be_recorded_keeps_the_exit_code() {
    let w = World::new();
    w.join();
    let config = w.state_file().parent().unwrap().to_path_buf();
    fs::set_permissions(&config, fs::Permissions::from_mode(0o500)).unwrap();
    let screen = w.panic("a plain failure", "n\n");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(screen.code, Some(101), "{}", screen.text);
    assert_eq!(w.creates(), 0);
}
