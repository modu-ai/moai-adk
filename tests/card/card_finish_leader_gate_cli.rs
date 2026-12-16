//! `card finish --by leader` is accepted only from the session of the registry's live leader
//! entry (SPEC-20261217-session-registry-cleanup REQ-1, REQ-2, REQ-3, D-1): the word `--by
//! leader` alone proves nothing, the refusal names the holder of the live entry, and with no
//! live leader entry the refusal is the one the other leader-gated commands give today. Every
//! refusal writes nothing (REQ-13).
//!
//! Every command runs against a temporary HOME and a temporary git repository; the real home
//! folder and the real session registry are never read or written. Leases are judged against
//! the real clock, so a live entry is registered at `--now` in 2100 and an ended one in 2020.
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
const LEADER: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const OTHER: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
/// A lease registered at this `--now` still runs when the tests run.
const LIVE_NOW: &str = "2100-01-01T00:00:00Z";
/// A lease registered at this `--now` has ended before the tests run.
const ENDED_NOW: &str = "2020-01-01T00:00:00Z";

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

    /// `moai <args>` in the project folder as the host session `session`.
    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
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
        let out = self.run(session, args);
        let v = Self::envelope(&out);
        assert_eq!(out.status.code(), Some(0), "{v}");
        assert_eq!(v["ok"], true, "{v}");
        v
    }

    fn refused(&self, session: Option<&str>, args: &[&str]) -> String {
        let out = self.run(session, args);
        let v = Self::envelope(&out);
        assert_ne!(out.status.code(), Some(0), "{v}");
        v["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    /// Registers `name` in mode `mode` for the host session `session`, judged at `now`.
    fn register(&self, session: &str, name: &str, mode: &str, now: &str) -> Value {
        let project = self.project.to_str().unwrap();
        let v = self.ok(
            Some(session),
            &[
                "session-register",
                project,
                "--name",
                name,
                "--mode",
                mode,
                "--now",
                now,
            ],
        );
        assert_eq!(v["result"]["status"], "registered", "{v}");
        v
    }

    /// One active card, taken by `session`.
    fn active_card(&self, session: &str) -> String {
        let added = self.ok(
            None,
            &[
                "card",
                "add",
                "--title",
                "fixture",
                "--kind",
                "task",
                "--scope",
                "apps/a/**",
                "--ac",
                "fixture",
                "--project",
                self.project.to_str().unwrap(),
            ],
        );
        let name = added["result"]["name"].as_str().unwrap().to_string();
        self.ok(
            None,
            &[
                "card",
                "ready",
                &name,
                "--project",
                self.project.to_str().unwrap(),
            ],
        );
        let taken = self.ok(
            Some(session),
            &[
                "card",
                "take",
                &name,
                "--project",
                self.project.to_str().unwrap(),
            ],
        );
        assert_eq!(taken["result"]["state"], "active", "{taken}");
        name
    }

    fn finish(&self, session: &str, name: &str, extra: &[&str]) -> Output {
        let mut all = vec!["card", "finish", name, "--by", "leader"];
        all.extend_from_slice(extra);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(Some(session), &all)
    }

    /// The state of the card, read back after a refusal.
    fn card_state(&self, name: &str) -> String {
        let v = self.ok(
            None,
            &[
                "card",
                "show",
                name,
                "--project",
                self.project.to_str().unwrap(),
            ],
        );
        v["result"]["state"].as_str().unwrap().to_string()
    }
}

/// REQ-1, REQ-2 (D-1): `--by leader` from a session the live leader entry does not name is
/// refused, and the refusal names the holder of the entry it found. Nothing was changed
/// (REQ-13): the card stays `active`.
#[test]
fn ac1_finish_by_leader_from_another_session_refuses_and_names_the_holder() {
    let w = World::new();
    w.register(LEADER, "leader-demo", "leader", LIVE_NOW);
    let name = w.active_card(OTHER);
    let message = w.refused(
        Some(OTHER),
        &[
            "card",
            "finish",
            &name,
            "--by",
            "leader",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(
        message.contains("not the session of the registered leader entry"),
        "{message}"
    );
    assert!(message.contains("leader-demo"), "{message}");
    assert!(
        message.contains(LEADER),
        "the refusal names the holder: {message}"
    );
    assert!(message.contains("nothing was changed"), "{message}");
    assert_eq!(w.card_state(&name), "active", "REQ-13: nothing was changed");
}

/// REQ-1: the session the live leader entry names passes the gate. The call is refused later,
/// by the card's own rules — never by the leader gate.
#[test]
fn ac1_finish_by_leader_from_the_leader_session_passes_the_gate() {
    let w = World::new();
    w.register(LEADER, "leader-demo", "leader", LIVE_NOW);
    let name = w.active_card(OTHER);
    let message = w.refused(
        Some(LEADER),
        &[
            "card",
            "finish",
            &name,
            "--by",
            "leader",
            "--met",
            "1=note:1",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(
        !message.contains("registered leader entry"),
        "the leader gate must not refuse its own session: {message}"
    );
    assert!(!message.contains("no live leader entry"), "{message}");
}

/// REQ-3: with no live leader entry the refusal is the one the other leader-gated commands
/// give today — the register command the leader window runs, printed as it runs.
#[test]
fn ac3_finish_by_leader_without_a_live_leader_entry_refuses_as_today() {
    let w = World::new();
    let name = w.active_card(OTHER);
    let message = w.refused(
        Some(OTHER),
        &[
            "card",
            "finish",
            &name,
            "--by",
            "leader",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(
        message.contains("no live leader entry in mode `leader` for this session is registered"),
        "{message}"
    );
    assert!(
        message.contains("session-register . --name leader-demo --mode leader"),
        "{message}"
    );
}

/// REQ-3: an ended leader entry of the calling session is named with its expiry and the renew
/// command, the shape `card land-batch` refuses with today.
#[test]
fn ac3_finish_by_leader_with_an_ended_own_leader_entry_names_the_expiry() {
    let w = World::new();
    w.register(LEADER, "leader-demo", "leader", ENDED_NOW);
    let name = w.active_card(OTHER);
    let message = w.refused(
        Some(LEADER),
        &[
            "card",
            "finish",
            &name,
            "--by",
            "leader",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(
        message.contains("no live leader entry in mode `leader` for this session is registered"),
        "{message}"
    );
    assert!(
        message.contains("expired at 2020-01-01T04:00:00Z"),
        "{message}"
    );
    assert!(
        message.contains("session-register . --name leader-demo --mode leader"),
        "{message}"
    );
    assert_eq!(w.card_state(&name), "active", "REQ-13: nothing was changed");
}

/// REQ-1: a call with no session id is refused too — the gate has nothing to compare.
#[test]
fn ac1_finish_by_leader_without_a_session_id_refuses() {
    let w = World::new();
    w.register(LEADER, "leader-demo", "leader", LIVE_NOW);
    let name = w.active_card(OTHER);
    let message = w.refused(
        None,
        &[
            "card",
            "finish",
            &name,
            "--by",
            "leader",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(message.contains("no session id"), "{message}");
    assert!(message.contains("nothing was changed"), "{message}");
}

/// `--by <anything else>` is not the gate's word: the call reaches the card's own refusals.
#[test]
fn a_non_leader_by_word_is_not_judged_by_the_gate() {
    let w = World::new();
    w.register(LEADER, "leader-demo", "leader", LIVE_NOW);
    let name = w.active_card(OTHER);
    let message = w.refused(
        Some(OTHER),
        &[
            "card",
            "finish",
            &name,
            "--by",
            "agent-martha",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(
        !message.contains("registered leader entry"),
        "the gate judges only `--by leader`: {message}"
    );
}
