//! `card assign --auditor` resolves its value through the clone's session registry, by full
//! session id or by lane name (SPEC-20261217-session-registry-cleanup REQ-6, REQ-7, REQ-8,
//! D-3): the stored identity stays the session that writes the verdict, a value that resolves
//! to neither refuses naming what it tried, a short id is never expanded, and an entry whose
//! lease has ended refuses with the lease state. Every refusal writes nothing (REQ-13).
//!
//! Every command runs against a temporary HOME and a temporary git repository; the real home
//! folder and the real session registry are never read or written. Leases are judged against
//! the real clock, so a live entry is registered at `--now` in 2100 and an ended one in 2020.
#![cfg(unix)]

use crate::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const AUTHOR: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const AUDITOR: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const ENDED: &str = "cccccccc-0000-4000-8000-00000000000c";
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

    /// Registers `name` in mode `agent` for the host session `session`, judged at `now`.
    fn register(&self, session: &str, name: &str, now: &str) {
        let project = self.project.to_str().unwrap();
        let v = self.ok(
            Some(session),
            &[
                "session-register",
                project,
                "--name",
                name,
                "--mode",
                "agent",
                "--now",
                now,
            ],
        );
        assert_eq!(v["result"]["status"], "registered", "{v}");
    }

    /// One card in `review`, authored by nobody of the registry above.
    fn review_card(&self) -> String {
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
        let project = self.project.to_str().unwrap();
        self.ok(None, &["card", "ready", &name, "--project", project]);
        let taken = self.ok(Some(AUTHOR), &["card", "take", &name, "--project", project]);
        assert_eq!(taken["result"]["state"], "active", "{taken}");
        let reviewed = self.ok(
            Some(AUTHOR),
            &[
                "card",
                "review",
                &name,
                "--generation",
                "1",
                "--project",
                project,
            ],
        );
        assert_eq!(reviewed["result"]["state"], "review", "{reviewed}");
        name
    }

    /// `card assign <card> --auditor <auditor> --by leader`.
    fn assign(&self, card: &str, auditor: &str) -> Output {
        self.run(
            None,
            &[
                "card",
                "assign",
                card,
                "--auditor",
                auditor,
                "--by",
                "leader",
                "--project",
                self.project.to_str().unwrap(),
            ],
        )
    }

    /// The assigned auditor the card's roles carry (`card show`).
    fn auditor_of(&self, card: &str) -> Value {
        let v = self.ok(
            None,
            &[
                "card",
                "show",
                card,
                "--project",
                self.project.to_str().unwrap(),
            ],
        );
        v["result"]["roles"]["auditor"].clone()
    }
}

/// REQ-6 (D-3): a lane name resolves through the registry to the session that writes the
/// verdict; the lane name itself is never stored.
#[test]
fn ac3_assign_resolves_a_lane_name_to_its_registry_session() {
    let w = World::new();
    w.register(AUDITOR, "agent-9", LIVE_NOW);
    let name = w.review_card();
    let out = w.assign(&name, "agent-9");
    let v = World::envelope(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["result"]["written"], true, "{v}");
    assert_eq!(
        w.auditor_of(&name),
        json!(AUDITOR),
        "the session is stored, never the lane name"
    );
}

/// REQ-6: a full session id resolves as it did; its worktree key is kept as it was given.
#[test]
fn ac3_assign_resolves_a_full_session_id_with_its_worktree_key() {
    let w = World::new();
    w.register(AUDITOR, "agent-9", LIVE_NOW);
    let name = w.review_card();
    let bare = w.assign(&name, AUDITOR);
    assert_eq!(bare.status.code(), Some(0), "{}", World::envelope(&bare));
    assert_eq!(w.auditor_of(&name), json!(AUDITOR));

    let keyed = format!("{AUDITOR}:0123456789ab");
    let name2 = w.review_card();
    let out = w.assign(&name2, &keyed);
    assert_eq!(out.status.code(), Some(0), "{}", World::envelope(&out));
    assert_eq!(w.auditor_of(&name2), json!(keyed), "the key is kept");
}

/// REQ-8: an entry whose lease has ended is refused with the lease state — by its lane name
/// and by its session id alike.
#[test]
fn ac3_assign_refuses_an_ended_lease_with_the_lease_state() {
    let w = World::new();
    w.register(ENDED, "agent-8", ENDED_NOW);
    let name = w.review_card();
    let message = w.refused(
        None,
        &[
            "card",
            "assign",
            &name,
            "--auditor",
            "agent-8",
            "--by",
            "leader",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(message.contains("lease ended"), "{message}");
    assert!(message.contains("2020-01-01T04:00:00Z"), "{message}");
    assert!(message.contains("nothing was written"), "{message}");
    assert_eq!(w.auditor_of(&name), Value::Null, "REQ-13");

    let message = w.refused(
        None,
        &[
            "card",
            "assign",
            &name,
            "--auditor",
            ENDED,
            "--by",
            "leader",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(message.contains("lease ended"), "{message}");
    assert_eq!(w.auditor_of(&name), Value::Null, "REQ-13");
}

/// REQ-7 (D-3): a value that resolves to neither a lane name nor a named session refuses
/// naming what it tried; a short id is never expanded to a full one.
#[test]
fn ac3_assign_refuses_a_value_that_resolves_to_neither() {
    let w = World::new();
    w.register(AUDITOR, "agent-9", LIVE_NOW);
    let name = w.review_card();
    let message = w.refused(
        None,
        &[
            "card",
            "assign",
            &name,
            "--auditor",
            "agent-404",
            "--by",
            "leader",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(
        message.contains("neither a lane name") && message.contains("session id"),
        "{message}"
    );
    assert!(message.contains("nothing was written"), "{message}");
    assert_eq!(w.auditor_of(&name), Value::Null, "REQ-13");

    // A short id is not expanded: it names no entry, so it refuses the same way.
    let message = w.refused(
        None,
        &[
            "card",
            "assign",
            &name,
            "--auditor",
            "bbbbbbbb",
            "--by",
            "leader",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    assert!(message.contains("nothing was written"), "{message}");
    assert_eq!(w.auditor_of(&name), Value::Null, "REQ-13");
    assert!(
        !message.contains(AUDITOR),
        "a short id must not be expanded to its full id: {message}"
    );
}
