//! The leader session's registry lease (C-739, SPEC-20261208-leader-lease-renew-same-session).
//! The lease of the leader window ends quietly. `card land-batch` renews an entry of the
//! caller's own session before it judges the gate, the refusal for a session with no entry names
//! a register command that works as printed, and a session that registers the name of its own
//! live entry renews it. The other leader gates keep refusing an ended lease.
//!
//! Every test runs on a temporary home and a temporary repository whose registry holds the
//! leader entry; nothing here touches the real ledger or the real repository.

mod common;

use common::home::TempHome;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const S_OTHER: &str = "cccccccc-0000-4000-8000-00000000000c";

/// Seconds since the epoch.
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The text of a leader entry `name` of the session `session` with the lease `lease`.
fn entry_text(name: &str, session: &str, lease: i64) -> String {
    json!({
        "schema_version": 1, "name": name, "instance": "1".repeat(32),
        "lease_until": lease, "registered_at": 0, "mode": "leader", "session": session,
    })
    .to_string()
}

/// A fixture repository whose registry holds the given entries, and the project folder the
/// commands run against. The registry folder is resolved exactly as the product resolves it:
/// the clone's git common dir plus the clone state folder.
fn world(entries: &[(&str, String)]) -> (TempHome, PathBuf) {
    let home = TempHome::new();
    let project = home.project("demo");
    common::git::git_ok(&project, &["init", "-q", "-b", "main"]);
    let sessions = moai_cli::clone_root::path(&project.join(".git")).join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    for (file, text) in entries {
        fs::write(sessions.join(file), text).unwrap();
    }
    (home, project)
}

/// `card land-batch --by leader` with two placeholder pairs (the pair count is checked after the
/// leader gate, so the gate's answer is what this test reads), as the leader session.
fn batch(home: &TempHome, project: &Path) -> Output {
    let mut cmd = home.command(&[
        "card",
        "land-batch",
        &format!("C-9001={}", "1".repeat(40)),
        &format!("C-9002={}", "2".repeat(40)),
        "--by",
        "leader",
        "--project",
    ]);
    cmd.arg(project)
        .env(SESSION_VAR, S_LEAD)
        .stdin(Stdio::null());
    cmd.output().expect("run moai card land-batch")
}

/// The entry `name` of the fixture registry, as JSON.
fn entry_of(project: &Path, name: &str) -> Value {
    let dir = moai_cli::clone_root::path(&project.join(".git")).join("sessions");
    let file = moai_cli::lane_registry::entry_file(&dir, name)
        .ok()
        .flatten()
        .expect("the entry file exists");
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

/// `session-register` of `name` as leader, by the session `session`, with no instance.
fn register(home: &TempHome, project: &Path, name: &str, session: &str) -> Output {
    let mut cmd = home.command(&["session-register"]);
    cmd.arg(project)
        .args(["--mode", "leader", "--name", name])
        .env(SESSION_VAR, session)
        .current_dir(project.as_os_str())
        .stdin(Stdio::null());
    cmd.output().expect("run moai session-register")
}

/// REQ-1: the batch of a session whose leader lease ended is renewed at the gate and proceeds
/// past it: the refusal is the next one (the fixture has no profile), not "no live leader
/// entry", and the registry entry carries a lease past the old one.
#[test]
fn an_ended_leader_lease_is_renewed_by_the_batch() {
    let (home, project) = world(&[("leader.json", entry_text("leader", S_LEAD, 100))]);
    let refused = String::from_utf8_lossy(&batch(&home, &project).stderr).into_owned();
    assert!(
        !refused.contains("no live leader entry"),
        "the batch must renew an ended lease of its own entry: {refused}"
    );
    let entry = entry_of(&project, "leader");
    assert!(
        entry["lease_until"]
            .as_i64()
            .is_some_and(|until| until > now()),
        "the renewed entry carries a lease past now: {entry}"
    );
}

/// REQ-2: the one-live-leader invariant survives the renewal: a live leader entry of another
/// name means another coordination window is in charge, and the ended stale entry stays ended.
#[test]
fn a_live_leader_entry_of_another_name_stops_the_renewal() {
    let (home, project) = world(&[
        ("leader.json", entry_text("leader", S_LEAD, 100)),
        (
            "leader-demo.json",
            entry_text("leader-demo", S_OTHER, now() + 3_600),
        ),
    ]);
    let refused = String::from_utf8_lossy(&batch(&home, &project).stderr).into_owned();
    assert!(
        refused.contains("leader-demo") && refused.contains("one coordination window"),
        "the refusal names the live entry: {refused}"
    );
    let stale = entry_of(&project, "leader");
    assert!(
        stale["lease_until"]
            .as_i64()
            .is_some_and(|until| until <= 100),
        "the stale entry must stay ended: {stale}"
    );
}

/// REQ-3: a session with no leader entry is refused, and the register command the refusal
/// names works as printed: running its arguments registers the leader entry.
#[test]
fn the_refusal_names_a_register_command_that_works_as_printed() {
    let (home, project) = world(&[]);
    let refused = String::from_utf8_lossy(&batch(&home, &project).stderr).into_owned();
    assert!(
        refused.contains("no live leader entry in mode `leader`"),
        "{refused}"
    );
    assert!(
        refused.contains("--name leader-demo --mode leader"),
        "the refusal names the project's own leader name: {refused}"
    );
    // The command as printed, with the same arguments the refusal spelled: it registers.
    let printed = refused
        .split('`')
        .find(|part| part.starts_with("moai session-register"))
        .expect("the refusal names a register command")
        .to_string();
    let mut args: Vec<&str> = Vec::new();
    let mut words = printed.split_whitespace();
    while let Some(word) = words.next() {
        match word {
            "moai" => {}
            "--name" | "--mode" => args.extend([word, words.next().expect("a value")]),
            other => args.push(other),
        }
    }
    let mut cmd = home.command(&args);
    cmd.env(SESSION_VAR, S_LEAD)
        .current_dir(project.as_os_str())
        .stdin(Stdio::null());
    let registered = cmd.output().expect("run the printed register command");
    assert!(
        registered.status.success(),
        "the printed command registers: {}",
        String::from_utf8_lossy(&registered.stderr)
    );
    assert_eq!(entry_of(&project, "leader-demo")["mode"], json!("leader"));
}

/// REQ-5: the session that holds a live entry registers its own name again with no instance and
/// gets the entry renewed, not "in use by another instance".
#[test]
fn a_session_renews_the_live_entry_of_its_own_name() {
    let soon = now() + 600;
    let (home, project) = world(&[("leader-demo.json", entry_text("leader-demo", S_LEAD, soon))]);
    let out = register(&home, &project, "leader-demo", S_LEAD);
    assert!(
        out.status.success(),
        "a renewal of the own live entry: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let entry = entry_of(&project, "leader-demo");
    assert!(
        entry["lease_until"].as_i64().is_some_and(|u| u > soon),
        "the renewed entry carries a longer lease: {entry}"
    );
    assert_eq!(entry["session"], json!(S_LEAD), "{entry}");
}

/// REQ-6: the live entry of another host session keeps the name: the refusal is the one the
/// registry gives today.
#[test]
fn another_session_cannot_take_a_live_name() {
    let soon = now() + 600;
    let (home, project) = world(&[("leader-demo.json", entry_text("leader-demo", S_OTHER, soon))]);
    let out = register(&home, &project, "leader-demo", S_LEAD);
    assert!(!out.status.success());
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(text.contains("is in use by another instance"), "{text}");
    assert_eq!(
        entry_of(&project, "leader-demo")["lease_until"],
        json!(soon),
        "the other session's entry is left as it was"
    );
}
