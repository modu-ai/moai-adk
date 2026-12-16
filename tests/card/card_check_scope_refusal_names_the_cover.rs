//! `card check` refusing a path outside the reservation scope names the open card whose
//! reservation covers that path (SPEC-20261217-session-registry-cleanup REQ-12, D-5), so the
//! writer knows who holds it before asking. When nothing covers the path the refusal carries
//! no card name, and every refusal writes nothing (REQ-13).
//!
//! Every command runs against a temporary HOME and a temporary git repository; the real home
//! folder and the real session registry are never read or written.
#![cfg(unix)]

use crate::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";

struct World {
    home: TempHome,
    project: PathBuf,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git_in(&project, &["init", "-q", "-b", "main"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        git_in(&project, &["add", "a.txt"]);
        git_in(&project, &["commit", "-q", "-m", "init"]);
        World { home, project }
    }

    /// `moai card <args> --project <project>` as `session`.
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        let mut cmd = self.home.command(&all);
        cmd.current_dir(&self.project).stdin(Stdio::null());
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.output().expect("run moai")
    }

    fn envelope(out: &Output) -> Value {
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "stdout is not JSON ({e}): {}",
                String::from_utf8_lossy(&out.stderr)
            )
        })
    }

    fn ok(&self, session: Option<&str>, args: &[&str]) -> Value {
        let out = self.card(session, args);
        let v = Self::envelope(&out);
        assert_eq!(out.status.code(), Some(0), "{v}");
        assert_eq!(v["ok"], true, "{v}");
        v
    }

    fn refused(&self, session: Option<&str>, args: &[&str]) -> String {
        let out = self.card(session, args);
        let v = Self::envelope(&out);
        assert_ne!(out.status.code(), Some(0), "{v}");
        v["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    /// One active card taken by `session`, reserved for `scope`.
    fn held_card(&self, session: &str, scope: &str) -> String {
        let added = self.ok(
            None,
            &[
                "card", "add", "--title", "fixture", "--kind", "task", "--scope", scope, "--ac",
                "fixture",
            ],
        );
        let name = added["result"]["name"].as_str().unwrap().to_string();
        self.ok(None, &["card", "ready", &name]);
        let taken = self.ok(Some(session), &["card", "take", &name]);
        assert_eq!(taken["result"]["state"], "active", "{taken}");
        name
    }
}

/// REQ-12 (D-5): the refusal for a path outside the reservation names the open card whose
/// reservation covers the path, with its pattern and holder.
#[test]
fn ac5_the_scope_refusal_names_the_open_card_that_covers_the_path() {
    let w = World::new();
    let cover = w.held_card(S_A, "apps/a/**");
    let mine = w.held_card(S_B, "docs/**");

    let message = w.refused(
        Some(S_B),
        &[
            "check",
            &mine,
            "--generation",
            "1",
            "--path",
            "apps/a/thing.rs",
        ],
    );
    assert!(
        message.contains("reservation conflict in write scope"),
        "{message}"
    );
    assert!(
        message.contains(&cover),
        "the covering card is named: {message}"
    );
    assert!(
        message.contains("apps/a/**"),
        "the pattern that covers is named: {message}"
    );
    assert!(message.contains(S_A), "the holder is named: {message}");
}

/// REQ-12: with no open reservation covering the path, the refusal names no card — the message
/// is the widen hint it always gave.
#[test]
fn ac5_a_path_no_open_reservation_covers_is_refused_without_a_card_name() {
    let w = World::new();
    let cover = w.held_card(S_A, "apps/a/**");
    let mine = w.held_card(S_B, "docs/**");

    let message = w.refused(
        Some(S_B),
        &["check", &mine, "--generation", "1", "--path", "notes/a.md"],
    );
    assert!(
        message.contains("reservation conflict in write scope"),
        "{message}"
    );
    assert!(
        !message.contains(&cover),
        "no card covers this path, so none is named: {message}"
    );
    assert!(
        message.contains("to widen it run"),
        "the widen hint stays: {message}"
    );
}

/// REQ-13: a refused check writes nothing — the covering reservation is as it was.
#[test]
fn ac5_a_refused_check_writes_nothing() {
    let w = World::new();
    let cover = w.held_card(S_A, "apps/a/**");
    let mine = w.held_card(S_B, "docs/**");
    let before = w.ok(None, &["show", &cover]);

    let _ = w.refused(
        Some(S_B),
        &[
            "check",
            &mine,
            "--generation",
            "1",
            "--path",
            "apps/a/thing.rs",
        ],
    );
    let after = w.ok(None, &["show", &cover]);
    assert_eq!(before["result"]["rev"], after["result"]["rev"], "REQ-13");
    assert_eq!(
        before["result"]["reservation"], after["result"]["reservation"],
        "REQ-13"
    );
}
