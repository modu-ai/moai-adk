//! SPEC-20261219-card-host-record: `card take` and `card verdict` record the host of the session
//! that ran them (`claude`, `glm`, or `unknown`) in the `reserve` and `card.verdict` events, read
//! from the `MOAI_SESSION_HOST` variable the launcher sets, and `card show` shows both under
//! `roles`. Every command runs the built binary against a temporary HOME and a temporary
//! repository; the real home state folder is not read or written, and the `moai` child gets a
//! clean environment, so only the variable a test sets reaches it.
use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const HOST_VAR: &str = "MOAI_SESSION_HOST";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";

/// The profile of an m-flow project whose integration branch is `main` (the verdict cleanup
/// measures "merged" against it), the one `card_verdict_cli` uses.
const PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"main\"}}";

/// The values a session may carry in `MOAI_SESSION_HOST` and what the ledger records for each
/// (SPEC REQ-2, REQ-6): the two hosts pass; unset, empty, another host and a long text do not.
fn cases() -> Vec<(Option<String>, &'static str)> {
    vec![
        (Some("claude".to_string()), "claude"),
        (Some("glm".to_string()), "glm"),
        (Some(String::new()), "unknown"),
        (Some("codex".to_string()), "unknown"),
        (Some("claude ".repeat(200)), "unknown"),
        (None, "unknown"),
    ]
}

fn git(dir: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    all.extend_from_slice(args);
    common::git::git(dir, &all)
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn result(out: &Output) -> Value {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

struct World {
    home: TempHome,
    p: String,
    base: String,
    head: String,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        fs::write(
            project
                .join(moai_cli::PROJECT_STATE_DIR)
                .join("project.yaml"),
            PROFILE,
        )
        .unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "a.txt"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let base = git(&project, &["rev-parse", "HEAD"]);
        fs::write(project.join("b.txt"), "b\n").unwrap();
        git(&project, &["add", "b.txt"]);
        git(&project, &["commit", "-q", "-m", "the card's change"]);
        let head = git(&project, &["rev-parse", "HEAD"]);
        World {
            p: project.to_str().unwrap().to_string(),
            home,
            base,
            head,
        }
    }

    /// `moai card <args> --project <project>` as `session`, with `MOAI_SESSION_HOST` set to
    /// `host` when it is `Some` (an empty string is set, not unset).
    fn card(&self, session: Option<&str>, host: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        let mut cmd: Command = self.home.command(&all);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        if let Some(host) = host {
            cmd.env(HOST_VAR, host);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    /// A `ready` card with one criterion and a scope; returns its name.
    fn ready_card(&self) -> String {
        let name = result(&self.card(
            None,
            None,
            &[
                "add",
                "--title",
                "host record",
                "--kind",
                "task",
                "--scope",
                "apps/a/",
                "--ac",
                "one",
            ],
        ))["name"]
            .as_str()
            .unwrap()
            .to_string();
        result(&self.card(None, None, &["ready", &name]));
        name
    }

    fn take(&self, name: &str, host: Option<&str>) -> Output {
        self.card(
            Some(S_A),
            host,
            &[
                "take",
                name,
                "--worktree",
                // A folder that exists on every platform: `card take` refuses a worktree that
                // is not an existing folder, and a fixed POSIX path is none on Windows.
                &self.p,
                "--branch",
                "card/host-record",
            ],
        )
    }

    fn verdict(&self, name: &str, host: Option<&str>) -> Output {
        self.card(
            Some(S_AUD),
            host,
            &[
                "verdict",
                name,
                "--head",
                &self.head,
                "--base",
                &self.base,
                "--verdict",
                "pass",
                "--tier",
                "0",
                "--evidence",
                "read the diff",
            ],
        )
    }

    fn raw(&self) -> Connection {
        Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap()
    }

    /// The payloads of the events of `kind` of card `C-1`, oldest first.
    fn payloads(&self, kind: &str) -> Vec<Value> {
        let conn = self.raw();
        let mut st = conn
            .prepare("SELECT payload FROM event WHERE card_id = 1 AND kind = ?1 ORDER BY event_id")
            .unwrap();
        st.query_map([kind], |r| r.get::<_, String>(0))
            .unwrap()
            .map(|p| serde_json::from_str(&p.unwrap()).unwrap())
            .collect()
    }

    fn shown_roles(&self) -> Value {
        result(&self.card(None, None, &["show", "C-1"]))["roles"].clone()
    }
}

/// AC-2 (REQ-2, REQ-6): the `reserve` event of `card take` carries the host the variable names,
/// and `unknown` for every other value, which stays out of the event.
#[test]
fn take_records_the_host_of_the_session() {
    for (value, want) in cases() {
        let w = World::new();
        let name = w.ready_card();
        result(&w.take(&name, value.as_deref()));
        let reserves = w.payloads("reserve");
        assert_eq!(reserves.len(), 1, "{value:?}: {reserves:?}");
        assert_eq!(reserves[0]["host"], json!(want), "{value:?}: {reserves:?}");
        if let Some(v) = value.filter(|v| !v.is_empty() && v != want) {
            assert!(
                !reserves[0].to_string().contains(v.trim()),
                "the value {v:?} reached the event: {}",
                reserves[0]
            );
        }
    }
}

/// AC-3 (REQ-3, REQ-6, REQ-7): the `card.verdict` event carries the host by the same rule; the
/// same call again writes nothing, and the same call from another host is another event (the
/// repeat check compares the payload, host included).
#[test]
fn verdict_records_the_host_and_a_repeat_writes_nothing() {
    for (value, want) in cases() {
        let w = World::new();
        let name = w.ready_card();
        let first = result(&w.verdict(&name, value.as_deref()));
        assert_eq!(first["written"], json!(true), "{value:?}: {first}");
        let verdicts = w.payloads("card.verdict");
        assert_eq!(verdicts.len(), 1, "{value:?}: {verdicts:?}");
        assert_eq!(verdicts[0]["host"], json!(want), "{value:?}: {verdicts:?}");
        if let Some(v) = value.clone().filter(|v| !v.is_empty() && v != want) {
            assert!(
                !verdicts[0].to_string().contains(v.trim()),
                "the value {v:?} reached the event: {}",
                verdicts[0]
            );
        }
        let again = result(&w.verdict(&name, value.as_deref()));
        assert_eq!(again["written"], json!(false), "{value:?}: {again}");
        assert_eq!(w.payloads("card.verdict").len(), 1, "{value:?}");
    }
}

/// REQ-7: the host takes part in the repeat check, so a call from a session of another host is
/// written as its own event.
#[test]
fn verdict_from_another_host_is_another_event() {
    let w = World::new();
    let name = w.ready_card();
    result(&w.verdict(&name, Some("claude")));
    let other = result(&w.verdict(&name, Some("glm")));
    assert_eq!(other["written"], json!(true), "{other}");
    let hosts: Vec<Value> = w
        .payloads("card.verdict")
        .iter()
        .map(|p| p["host"].clone())
        .collect();
    assert_eq!(hosts, vec![json!("claude"), json!("glm")]);
}

/// AC-4 (REQ-4): the author took the card on `glm` and the auditor wrote the verdict on
/// `claude`; `card show` names both.
#[test]
fn show_names_the_author_host_and_the_auditor_host() {
    let w = World::new();
    let name = w.ready_card();
    result(&w.take(&name, Some("glm")));
    result(&w.verdict(&name, Some("claude")));
    let roles = w.shown_roles();
    assert_eq!(roles["author_host"], json!("glm"), "{roles}");
    assert_eq!(roles["auditor_host"], json!("claude"), "{roles}");
}

/// AC-4 (REQ-4): a card nobody held and nobody judged has no host: both are JSON null, not
/// `unknown`.
#[test]
fn show_gives_null_for_a_card_never_held_or_judged() {
    let w = World::new();
    w.ready_card();
    let roles = w.shown_roles();
    assert_eq!(roles["author_host"], Value::Null, "{roles}");
    assert_eq!(roles["auditor_host"], Value::Null, "{roles}");
}

/// AC-4 (REQ-5): the newest event of each kind decides, and an event written before this change
/// (no `host` key) reads `unknown`.
#[test]
fn show_reads_an_event_without_a_host_as_unknown() {
    let w = World::new();
    let name = w.ready_card();
    result(&w.take(&name, Some("glm")));
    result(&w.verdict(&name, Some("claude")));
    // Events are append-only: the older-format events are newer rows with no `host` key.
    let mut l = ledger::open_write(w.home.path(), "demo").unwrap();
    l.with_write_tx(|tx, now| {
        for (kind, payload) in [
            ("reserve", json!({"generation": 1, "holder": S_A})),
            (
                "card.verdict",
                json!({"head": w.head, "base": w.base, "verdict": "pass", "tier": 0,
                       "evidence": "old", "receipt": null, "reviewer": S_AUD}),
            ),
        ] {
            let key = ledger::new_event_key(tx, kind, Some(1))?;
            tx.execute(
                "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                 VALUES (?1, ?2, ?3, 1, ?4, ?5)",
                rusqlite::params![key, now, S_A, kind, payload.to_string()],
            )?;
        }
        Ok(())
    })
    .unwrap();
    let roles = w.shown_roles();
    assert_eq!(roles["author_host"], json!("unknown"), "{roles}");
    assert_eq!(roles["auditor_host"], json!("unknown"), "{roles}");
}

/// AC-5 (REQ-2, REQ-3): no option of `card take` or `card verdict` carries a host: the help does
/// not list one, and a call that tries is refused and writes nothing.
#[test]
fn no_host_option_on_take_or_verdict() {
    let w = World::new();
    for sub in ["take", "verdict"] {
        let help = w.home.command(&["card", sub, "--help"]).output().unwrap();
        let text = String::from_utf8_lossy(&help.stdout).to_string();
        assert!(
            !text.contains("--host") && !text.contains("--session-host"),
            "card {sub} lists a host option: {text}"
        );
    }
    let name = w.ready_card();
    let out = w.card(
        Some(S_A),
        None,
        &[
            "take",
            &name,
            "--worktree",
            &w.p,
            "--branch",
            "card/host-record",
            "--host",
            "glm",
        ],
    );
    assert_ne!(out.status.code(), Some(0));
    assert!(w.payloads("reserve").is_empty(), "a refused take wrote");
    let out = w.card(
        Some(S_AUD),
        None,
        &[
            "verdict",
            &name,
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "0",
            "--evidence",
            "read the diff",
            "--host",
            "glm",
        ],
    );
    assert_ne!(out.status.code(), Some(0));
    assert!(
        w.payloads("card.verdict").is_empty(),
        "a refused verdict wrote"
    );
}
