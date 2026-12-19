//! SPEC-20261219-rejoin-note-binding: a `REJOIN` note is the leader's own. `card note` refuses a
//! body whose first non-blank line starts with `REJOIN ` from a session that is not a registered
//! leader session, and `card rejoin` reuses only a note whose `card.note` event names a leader
//! session (the entry's `session` or one of its `previous_sessions`). A throwaway repository and a
//! throwaway HOME; the notes a lane could forge are written straight into the throwaway ledger,
//! because the command now refuses them.
#![cfg(unix)]

use super::card_land_batch_cli::{git, World, S_LEAD};
use crate::common;
use moai_cli::card::rejoin::{self, RejoinRequest};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Output, Stdio};

const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_OLD: &str = "99999999-0000-4000-8000-000000000009";
const WORKTREE_KEY: &str = "0123456789ab";
const FILE: &str = "notes.txt";

fn signed(subject: &str, session: &str) -> String {
    format!(
        "{subject}\n\nMoai-Spec: SPEC-20261124-fixture\nMoai-Session: {session}:{WORKTREE_KEY}\nMoai-Verified: none"
    )
}

/// A commit on `parent` that adds or changes `path`; no ref moves.
fn put_on(project: &Path, parent: &str, path: &str, content: &str, message: &str) -> String {
    let blob_file = project.join("put-on-blob.tmp");
    fs::write(&blob_file, content).unwrap();
    let blob = git(project, &["hash-object", "-w", "put-on-blob.tmp"]);
    fs::remove_file(&blob_file).unwrap();
    let index = project.join(".git/put-on-index");
    let with_index = |args: &[&str]| -> String {
        let out = common::git::command()
            .arg("-C")
            .arg(project)
            .args(args)
            .env("GIT_INDEX_FILE", &index)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    with_index(&["read-tree", parent]);
    with_index(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("100644,{blob},{path}"),
    ]);
    let tree = with_index(&["write-tree"]);
    fs::remove_file(&index).unwrap();
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_800_100_000);
    let date = format!(
        "{} +0000",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let out = common::git::command()
        .arg("-C")
        .arg(project)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit-tree",
            &tree,
            "-p",
            parent,
            "-m",
            message,
        ])
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .unwrap();
    assert!(out.status.success(), "git commit-tree");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The twelve-line file with line `n` rewritten as `text` when given.
fn notes(change: Option<(usize, &str)>) -> String {
    let lines: Vec<String> = (1..=12)
        .map(|n| match change {
            Some((at, text)) if at == n => text.to_string(),
            _ => format!("line {n}"),
        })
        .collect();
    lines.join("\n") + "\n"
}

/// A card in review whose head was cut from a base that holds `notes.txt`; the tip moved on. The
/// lane head and the tip edit different lines, so the join is clean. Returns card, head, tip.
fn stale(w: &World) -> (String, String, String) {
    let c0 = w.integ();
    let base = put_on(&w.project, &c0, FILE, &notes(None), "base notes");
    git(&w.project, &["update-ref", "refs/heads/integ", &base]);
    let card = w.review_card("apps/r/");
    let head = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((2, "from the lane"))),
        &signed("the lane change", S_A),
    );
    w.pass(&card, &head);
    let tip = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((9, "from the tip"))),
        "tip change",
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &tip]);
    (card, head, tip)
}

fn call(w: &World, card: &str, head: &str, session: &str) -> Result<Value, String> {
    rejoin::rejoin(
        &w.project,
        w.home.path(),
        card,
        &RejoinRequest {
            session: Some(session),
            head,
            resolve_tree: None,
            preflight: false,
        },
    )
}

fn open(w: &World) -> Connection {
    Connection::open(moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"))
        .expect("open ledger")
}

fn count(w: &World, sql: &str) -> i64 {
    open(w).query_row(sql, [], |r| r.get(0)).expect("count")
}

fn card_id(card: &str) -> i64 {
    card.trim_start_matches("C-").parse().unwrap()
}

/// `card note <card> --kind report --by <by>` as `session` (none: no session id), the body on
/// standard input.
fn note_as(w: &World, session: Option<&str>, card: &str, by: &str, body: &str) -> Output {
    // The profile the card commands read is written by the world's own card helper.
    w.card(Some(S_LEAD), &["show", card]);
    let project = w.project.to_str().unwrap();
    let mut cmd = w.home.command(&[
        "card",
        "note",
        card,
        "--kind",
        "report",
        "--by",
        by,
        "--project",
        project,
    ]);
    if let Some(id) = session {
        cmd.env("CLAUDE_CODE_SESSION_ID", id);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("run moai");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(body.as_bytes())
        .unwrap();
    child.wait_with_output().expect("moai output")
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// What a refused call leaves as it was: the event rows and the note rows.
fn rows(w: &World) -> (i64, i64) {
    (
        count(w, "SELECT count(*) FROM event"),
        count(w, "SELECT count(*) FROM card_note"),
    )
}

/// A `REJOIN` note as a lane could leave it: the note row and the `card.note` event that names
/// `session` (JSON null for none), written into the ledger directly.
fn forge(w: &World, card: &str, author: &str, session: Option<&str>, body: &str) {
    let conn = open(w);
    conn.execute(
        "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
         VALUES (?1, 'report', ?2, 'local', ?3, 1)",
        rusqlite::params![card_id(card), author, body],
    )
    .expect("forge a note");
    let note_id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES (?1, 1, ?2, ?3, 'card.note', ?4)",
        rusqlite::params![
            format!("forged-note-{note_id}"),
            author,
            card_id(card),
            json!({"note_id": note_id, "kind": "report", "author": author, "session": session})
                .to_string()
        ],
    )
    .expect("forge its event");
}

/// The newest `REJOIN` note body of the card.
fn newest_rejoin(w: &World, card: &str) -> String {
    open(w)
        .query_row(
            "SELECT body FROM card_note WHERE card_id = ?1 AND body LIKE 'REJOIN %' \
             ORDER BY note_id DESC LIMIT 1",
            [card_id(card)],
            |r| r.get(0),
        )
        .expect("a REJOIN note")
}

/// The leader's registry entry as a JSON file.
fn leader_entry(w: &World) -> std::path::PathBuf {
    let dir = moai_cli::clone_root::path(&w.project.join(".git")).join("sessions");
    moai_cli::lane_registry::entry_file(&dir, "leader")
        .ok()
        .flatten()
        .expect("the leader entry")
}

const REJOIN_BODY: &str = "REJOIN C-1 head=0000000000000000000000000000000000000000 \
base=0000000000000000000000000000000000000000 audited=0000000000000000000000000000000000000000 \
kind=clean review=none\npaths: none\n";

/// AC-1 (REQ-1, REQ-2, REQ-4, REQ-6): a `REJOIN` body from a session that is no leader session is
/// refused whatever `--by` says, nothing is written, and the same body from the leader session,
/// or a body with `REJOIN` on a later line from anyone, is written.
#[test]
fn write_a_lane_cannot_write_a_rejoin_note() {
    let w = World::new();
    let card = w.review_card("apps/r/");
    let before = rows(&w);
    for (session, by) in [
        (Some(S_A), "leader"),
        (Some(S_A), "agent-lane"),
        (None, "leader"),
        (Some(S_OLD), "leader"),
    ] {
        let out = note_as(&w, session, &card, by, REJOIN_BODY);
        assert_eq!(
            out.status.code(),
            Some(1),
            "{session:?} {by}: {}",
            said(&out)
        );
        assert!(said(&out).contains("card note refused"), "{}", said(&out));
        assert!(said(&out).contains("REJOIN"), "{}", said(&out));
        assert_eq!(rows(&w), before, "{session:?} {by}");
    }
    // Blank lines before the marker do not hide it.
    let hidden = format!("\n\n  {REJOIN_BODY}");
    let out = note_as(&w, Some(S_A), &card, "leader", &hidden);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert_eq!(rows(&w), before);
}

#[test]
fn write_the_leader_and_a_quote_are_written() {
    let w = World::new();
    let card = w.review_card("apps/r/");
    let before = rows(&w);
    let out = note_as(&w, Some(S_LEAD), &card, "leader", REJOIN_BODY);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert_eq!(rows(&w).1, before.1 + 1);
    // REQ-6: the marker is not the first line, so any session writes it.
    let quote = "report of the join\nREJOIN C-1 is the note the leader wrote\n";
    let out = note_as(&w, Some(S_A), &card, "agent-lane", quote);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let text = "see REJOIN notes of the leader\n";
    let out = note_as(&w, Some(S_A), &card, "agent-lane", text);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
}

/// REQ-1: a session in the leader entry's `previous_sessions` is a leader session too; an entry
/// whose lease has ended is not live, and its sessions write no `REJOIN` note.
#[test]
fn write_a_previous_leader_session_counts_and_an_ended_lease_does_not() {
    let w = World::new();
    let card = w.review_card("apps/r/");
    let path = leader_entry(&w);
    let mut entry: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    entry["previous_sessions"] = json!([S_OLD]);
    fs::write(&path, entry.to_string()).unwrap();
    for session in [S_LEAD, S_OLD] {
        let out = note_as(&w, Some(session), &card, "leader", REJOIN_BODY);
        assert_eq!(out.status.code(), Some(0), "{session}: {}", said(&out));
    }
    entry["lease_until"] = json!(1);
    fs::write(&path, entry.to_string()).unwrap();
    let before = rows(&w);
    for session in [S_LEAD, S_OLD] {
        let out = note_as(&w, Some(session), &card, "leader", REJOIN_BODY);
        assert_eq!(out.status.code(), Some(1), "{session}: {}", said(&out));
        assert_eq!(rows(&w), before, "{session}");
    }
}

/// AC-2 (REQ-3, REQ-4): a forged `REJOIN` note newer than the real one hides nothing. The real
/// join is reused with the real paths; with only the forged note, the join is built again.
#[test]
fn reuse_a_forged_note_is_skipped() {
    let w = World::new();
    let (card, head, tip) = stale(&w);
    let first = call(&w, &card, &head, S_LEAD).expect("a join");
    assert_eq!(first["reused"], json!(false), "{first}");
    let real = newest_rejoin(&w, &card);
    let forged = real.replace("paths: ", "paths: forged-path.txt, ");
    assert_ne!(forged, real, "the fixture note carries a paths line");
    // Signed `leader` and newer, but a lane wrote it.
    forge(&w, &card, "leader", Some(S_A), &forged);
    let again = call(&w, &card, &head, S_LEAD).expect("the real join again");
    assert_eq!(again["reused"], json!(true), "{again}");
    assert_eq!(again["join"], first["join"], "{again}");
    assert!(
        !again.to_string().contains("forged-path"),
        "the forged note was read: {again}"
    );
    assert_eq!(
        git(
            &w.project,
            &[
                "rev-parse",
                &format!("{}^1", first["join"].as_str().unwrap())
            ]
        ),
        tip
    );
}

/// A stale card, and the `REJOIN` note body that claims a genuine join of its tip and head (the
/// parents are right, so the parent check alone would trust it). Returns card, head, body.
fn claimed_join(w: &World) -> (String, String, String) {
    let (card, head, tip) = stale(w);
    let merged = common::git::git_raw(
        &w.project,
        &["merge-tree", "--write-tree", "--no-messages", &tip, &head],
    );
    assert!(merged.success, "the fixture merges clean");
    let tree = merged.stdout.lines().next().unwrap().trim().to_string();
    let join = git(
        &w.project,
        &[
            "commit-tree",
            &tree,
            "-p",
            &tip,
            "-p",
            &head,
            "-m",
            "a join",
        ],
    );
    let body = format!(
        "REJOIN {card} head={join} base={tip} audited={head} kind=clean review=none\npaths: none\n"
    );
    (card, head, body)
}

/// REQ-3, REQ-4: a note that claims a genuine join but was written by a lane, or by no session,
/// is not reused: the leader builds the join and writes its own note.
#[test]
fn reuse_only_a_forged_note_builds_the_join_again() {
    for session in [Some(S_A), None] {
        let w = World::new();
        let (card, head, body) = claimed_join(&w);
        forge(&w, &card, "leader", session, &body);
        let r = call(&w, &card, &head, S_LEAD).expect("a join");
        assert_eq!(r["reused"], json!(false), "{session:?} {r}");
        assert!(
            r["note_id"].is_number(),
            "{session:?} the leader wrote its own: {r}"
        );
    }
}

/// AC-2 (REQ-3): a note written by an earlier session of the leader entry (in its
/// `previous_sessions`) is reused; the same note is not reused once that session is out of the
/// list.
#[test]
fn reuse_a_note_of_a_previous_leader_session() {
    for listed in [true, false] {
        let w = World::new();
        let (card, head, body) = claimed_join(&w);
        if listed {
            let path = leader_entry(&w);
            let mut entry: Value =
                serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            entry["previous_sessions"] = json!([S_OLD]);
            fs::write(&path, entry.to_string()).unwrap();
        }
        forge(&w, &card, "leader", Some(S_OLD), &body);
        let r = call(&w, &card, &head, S_LEAD).expect("a join");
        assert_eq!(r["reused"], json!(listed), "listed={listed} {r}");
        assert_eq!(r["note_id"].is_null(), listed, "listed={listed} {r}");
    }
}

/// AC-3 (REQ-5): the READY range that `card auditor-candidates` reads takes a `REJOIN` note only
/// from a leader session. A forged `REJOIN` note newer than the READY note does not move the
/// range; the same note written by the leader session does.
#[test]
fn range_a_forged_rejoin_note_does_not_move_the_range() {
    let w = World::new();
    let card = w.review_card("apps/r/");
    let (ready, joined, base) = ("a".repeat(40), "b".repeat(40), "c".repeat(40));
    forge(
        &w,
        &card,
        "agent-lane",
        Some(S_A),
        &format!("LANE-READY-INTEGRATION {card} head={ready}\nbase={base}\n"),
    );
    let rejoin = format!(
        "REJOIN {card} head={joined} base={base} audited={ready} kind=clean review=none\npaths: none\n"
    );
    let range_head = |w: &World| -> Value {
        let out = w.card(Some(S_LEAD), &["auditor-candidates", &card]);
        let answer = super::card_land_batch_cli::result(&out);
        answer["range"]["head"].clone()
    };
    assert_eq!(range_head(&w), json!(ready));
    forge(&w, &card, "leader", Some(S_A), &rejoin);
    forge(&w, &card, "leader", None, &rejoin);
    assert_eq!(
        range_head(&w),
        json!(ready),
        "a forged note moved the range"
    );
    forge(&w, &card, "leader", Some(S_LEAD), &rejoin);
    assert_eq!(
        range_head(&w),
        json!(joined),
        "the leader's own note counts"
    );
}
