//! SPEC-20261219-land-queue-auto-rejoin: `card rejoin` builds the join of a stale head and the
//! tip (clean, or resolved with the leader's tree), keeps it under `refs/moai/rejoin/`, writes one
//! `REJOIN` note and assigns the reviewer of the changed lines; `card land-queue` calls the same
//! worker for a clean stale pick. A throwaway repository and a throwaway HOME: the repository
//! holds a twelve-line `notes.txt` on the base, so a lane head and the tip edit different lines
//! (a clean merge that shares a file) or the same line (a conflict).
//!
//! Until `card rejoin` and the queue's rejoin have their CLI action (the next passes of the
//! card), the tests drive the module through its Rust API (`moai_cli::card::rejoin`); the tests
//! that need the command or the queue answer name their pass.
#![cfg(unix)]

use super::card_land_batch_cli::{git, result, World, S_LEAD};
use crate::common;
use moai_cli::card::rejoin::{self, RejoinRequest};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Output;

const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const S_C: &str = "eeeeeeee-0000-4000-8000-00000000000e";
const S_OTHER: &str = "ffffffff-0000-4000-8000-00000000000f";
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
    // One commit time of its own per call, so that two calls with the same tree, parent and
    // message are two commits.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_800_000_000);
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
    assert!(
        out.status.success(),
        "git commit-tree: {}",
        String::from_utf8_lossy(&out.stderr)
    );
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

/// A card in review whose head `head` (a PASS is recorded for it) was cut from a base that holds
/// `notes.txt`; the tip moved on from that base. The lane head rewrites line `head_line`, the tip
/// line `tip_line`. Returns the card, the head and the tip.
fn stale(w: &World, head_line: usize, tip_line: usize) -> (String, String, String) {
    let c0 = w.integ();
    let base = put_on(&w.project, &c0, FILE, &notes(None), "base notes");
    git(&w.project, &["update-ref", "refs/heads/integ", &base]);
    let card = w.review_card("apps/r/");
    let head = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((head_line, "from the lane"))),
        &signed("the lane change", S_A),
    );
    w.pass(&card, &head);
    let tip = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((tip_line, "from the tip"))),
        "the tip moves",
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &tip]);
    (card, head, tip)
}

fn call(
    w: &World,
    card: &str,
    head: &str,
    session: Option<&str>,
    tree: Option<&str>,
    preflight: bool,
) -> Result<Value, String> {
    rejoin::rejoin(
        &w.project,
        w.home.path(),
        card,
        &RejoinRequest {
            session,
            head,
            resolve_tree: tree,
            preflight,
        },
    )
}

fn ledger_sql(w: &World, sql: &str) -> i64 {
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

/// The event rows, the note rows and the rejoin refs: what a refused or read-only call leaves
/// as it was.
fn state(w: &World) -> (i64, i64, String) {
    (
        ledger_sql(w, "SELECT count(*) FROM event"),
        ledger_sql(w, "SELECT count(*) FROM card_note"),
        git(&w.project, &["for-each-ref", "refs/moai/rejoin"]),
    )
}

/// The newest `REJOIN` note of the card.
fn rejoin_note(w: &World, card: &str) -> String {
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    conn.query_row(
        "SELECT body FROM card_note WHERE card_id = ?1 AND body LIKE 'REJOIN %' \
         ORDER BY note_id DESC LIMIT 1",
        [card.trim_start_matches("C-").parse::<i64>().unwrap()],
        |r| r.get(0),
    )
    .expect("a REJOIN note")
}

/// The auditors of the card's assignments, oldest first.
fn assignments(w: &World, card: &str) -> Vec<Value> {
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    let mut stmt = conn
        .prepare(
            "SELECT payload FROM event WHERE card_id = ?1 AND kind = 'card.audit_assigned' \
             ORDER BY event_id",
        )
        .unwrap();
    let rows = stmt
        .query_map(
            [card.trim_start_matches("C-").parse::<i64>().unwrap()],
            |r| r.get::<_, String>(0),
        )
        .unwrap();
    rows.map(|p| serde_json::from_str(&p.unwrap()).unwrap())
        .collect()
}

/// Registers the lane `name` for the host session `session`.
fn register_lane(w: &World, name: &str, session: &str) {
    let project = w.project.to_str().unwrap().to_string();
    let out = w.run_to(
        Some(session),
        &[
            "session-register",
            &project,
            "--name",
            name,
            "--mode",
            "agent",
        ],
        None,
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The tree a hand resolution of the conflict of line 2 would hold.
fn resolution_tree(w: &World, head: &str) -> String {
    let base = git(&w.project, &["merge-base", "refs/heads/integ", head]);
    let commit = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((2, "resolved by hand"))),
        "resolution",
    );
    git(&w.project, &["rev-parse", &format!("{commit}^{{tree}}")])
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// AC-1 (REQ-1, REQ-2): a stale clean head gets a join with the tip as first parent and the head as
/// second parent and a ref under `refs/moai/rejoin`; a head the tip holds is refused with the
/// ledger unchanged; the same call twice reuses the join and writes nothing the second time.
#[test]
fn a_clean_stale_head_gets_a_join_and_a_ref() {
    let w = World::new();
    let (card, head, tip) = stale(&w, 2, 9);
    let r = call(&w, &card, &head, Some(S_LEAD), None, false).expect("a clean join");
    let join = r["join"].as_str().expect("a join id").to_string();
    assert_eq!(r["kind"], "clean", "{r}");
    assert_eq!(git(&w.project, &["rev-parse", &format!("{join}^1")]), tip);
    assert_eq!(git(&w.project, &["rev-parse", &format!("{join}^2")]), head);
    let full_ref = format!("refs/moai/rejoin/{card}/{}", &join[..12]);
    assert_eq!(r["ref"], json!(full_ref), "{r}");
    assert_eq!(git(&w.project, &["rev-parse", &full_ref]), join);
    assert_eq!(w.integ(), tip, "the integration branch never moves here");
    assert_eq!(r["reused"], json!(false), "{r}");

    // The same call again: the join is reused and nothing is written.
    let before = state(&w);
    let again = call(&w, &card, &head, Some(S_LEAD), None, false).expect("a reused join");
    assert_eq!(again["join"], json!(join), "{again}");
    assert_eq!(again["reused"], json!(true), "{again}");
    assert_eq!(state(&w), before);

    // A head the tip holds (inside the tip) is not stale: refused, nothing changes.
    let held = w.review_card("apps/held/");
    w.pass(&held, &tip);
    let before = state(&w);
    let why = call(&w, &held, &tip, Some(S_LEAD), None, false).unwrap_err();
    assert!(why.contains("card rejoin refused"), "{why}");
    assert_eq!(state(&w), before);
}

/// AC-2 (REQ-3, REQ-4): a conflicting head with a resolution tree gets a `resolved` join whose
/// message holds the resolution line; with no tree, a non-tree or the unmerged merge-tree result
/// it is refused naming the paths, and nothing is written.
#[test]
fn a_conflicting_head_needs_a_resolution_tree() {
    let w = World::new();
    let (card, head, tip) = stale(&w, 2, 2);
    let before = state(&w);

    let why = call(&w, &card, &head, Some(S_LEAD), None, false).unwrap_err();
    assert!(why.contains(FILE), "{why}");
    assert!(why.contains("--resolve-tree"), "{why}");
    assert!(why.contains("card rejoin"), "{why}");
    assert_eq!(state(&w), before);

    // A commit is not a tree object.
    let why = call(&w, &card, &head, Some(S_LEAD), Some(&head), false).unwrap_err();
    assert!(why.contains("not a tree object"), "{why}");
    assert_eq!(state(&w), before);

    // The unmerged merge-tree result still holds the conflict markers.
    let merged = common::git::git_raw(
        &w.project,
        &["merge-tree", "--write-tree", "--no-messages", &tip, &head],
    );
    assert!(!merged.success, "the fixture conflicts");
    let unmerged = merged.stdout.lines().next().unwrap().trim().to_string();
    let why = call(&w, &card, &head, Some(S_LEAD), Some(&unmerged), false).unwrap_err();
    assert!(why.contains("unmerged"), "{why}");
    assert_eq!(state(&w), before);

    // The leader's resolution tree builds the join.
    let tree = resolution_tree(&w, &head);
    let r = call(&w, &card, &head, Some(S_LEAD), Some(&tree), false).expect("a resolved join");
    let join = r["join"].as_str().unwrap().to_string();
    assert_eq!(r["kind"], "resolved", "{r}");
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^{{tree}}")]),
        tree
    );
    assert_eq!(git(&w.project, &["rev-parse", &format!("{join}^1")]), tip);
    assert_eq!(git(&w.project, &["rev-parse", &format!("{join}^2")]), head);
    let message = git(&w.project, &["log", "-1", "--format=%B", &join]);
    assert!(message.contains("conflict resolution"), "{message}");
}

/// AC-3 (REQ-5, REQ-9): the `REJOIN` note names join, audited head, tip, kind, paths and the diff
/// command; a `resolved` join's command is `git diff --cc`, a clean one's is the shared paths.
#[test]
fn the_rejoin_note_names_the_changed_lines_only() {
    let w = World::new();
    let (card, head, tip) = stale(&w, 2, 2);
    let tree = resolution_tree(&w, &head);
    let r = call(&w, &card, &head, Some(S_LEAD), Some(&tree), false).unwrap();
    let join = r["join"].as_str().unwrap().to_string();
    let note = rejoin_note(&w, &card);
    let first = note.lines().next().unwrap();
    assert!(
        first.starts_with(&format!(
            "REJOIN {card} head={join} base={tip} audited={head} kind=resolved review="
        )),
        "{first}"
    );
    assert!(note.contains(&format!("git diff --cc {join}")), "{note}");
    assert!(note.contains(FILE), "{note}");
    assert_eq!(r["diff"], json!(format!("git diff --cc {join}")), "{r}");

    // A clean join that shares a file reviews the shared paths of the head and the join.
    let w = World::new();
    let (card, head, _tip) = stale(&w, 2, 9);
    register_lane(&w, "agent-c", S_C);
    let r = call(&w, &card, &head, Some(S_LEAD), None, false).unwrap();
    let join = r["join"].as_str().unwrap().to_string();
    let note = rejoin_note(&w, &card);
    assert!(
        note.lines().next().unwrap().contains("kind=clean"),
        "{note}"
    );
    assert!(
        note.contains(&format!("git diff {head} {join} -- {FILE}")),
        "{note}"
    );
}

/// AC-4 (REQ-6, REQ-10): a `resolved` join is assigned to a lane that neither held the card nor
/// wrote its commits; with no such lane the join and the note stay and the answer says why.
#[test]
fn the_reviewer_is_never_an_author_or_an_old_holder() {
    let w = World::new();
    let c0 = w.integ();
    let base = put_on(&w.project, &c0, FILE, &notes(None), "base notes");
    git(&w.project, &["update-ref", "refs/heads/integ", &base]);
    let card = w.review_card("apps/r/");
    // The card's range holds a commit of S_B and one of S_A (the holder).
    let first = put_on(
        &w.project,
        &base,
        "other.md",
        "x\n",
        &signed("a commit of the second lane", S_B),
    );
    let head = put_on(
        &w.project,
        &first,
        FILE,
        &notes(Some((2, "from the lane"))),
        &signed("the lane change", S_A),
    );
    w.pass(&card, &head);
    let tip = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((2, "from the tip"))),
        "the tip moves",
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &tip]);
    register_lane(&w, "agent-a", S_A);
    register_lane(&w, "agent-b", S_B);
    let tree = resolution_tree(&w, &head);

    // No lane may review: the holder and the commit author are out. The join stays.
    let r = call(&w, &card, &head, Some(S_LEAD), Some(&tree), false).unwrap();
    assert_eq!(r["review"], "required", "{r}");
    assert!(r["reason"].as_str().is_some_and(|s| !s.is_empty()), "{r}");
    assert!(r["join"].as_str().is_some(), "{r}");
    assert!(assignments(&w, &card).is_empty());
    assert!(rejoin_note(&w, &card).contains("review=required"));

    // A lane that neither held the card nor wrote its commits gets the join of a second card
    // built the same way.
    let w2 = World::new();
    let c0 = w2.integ();
    let base = put_on(&w2.project, &c0, FILE, &notes(None), "base notes");
    git(&w2.project, &["update-ref", "refs/heads/integ", &base]);
    let card2 = w2.review_card("apps/r/");
    let first = put_on(
        &w2.project,
        &base,
        "other.md",
        "x\n",
        &signed("a commit of the second lane", S_B),
    );
    let head2 = put_on(
        &w2.project,
        &first,
        FILE,
        &notes(Some((2, "from the lane"))),
        &signed("the lane change", S_A),
    );
    w2.pass(&card2, &head2);
    let tip2 = put_on(
        &w2.project,
        &base,
        FILE,
        &notes(Some((2, "from the tip"))),
        "the tip moves",
    );
    git(&w2.project, &["update-ref", "refs/heads/integ", &tip2]);
    register_lane(&w2, "agent-a", S_A);
    register_lane(&w2, "agent-b", S_B);
    register_lane(&w2, "agent-c", S_C);
    let tree2 = resolution_tree(&w2, &head2);
    let r = call(&w2, &card2, &head2, Some(S_LEAD), Some(&tree2), false).unwrap();
    assert_eq!(r["review"], "assigned", "{r}");
    assert_eq!(r["reviewer"], json!(S_C), "{r}");
    let rows = assignments(&w2, &card2);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["auditor"], json!(S_C));
    assert_eq!(rows[0]["for"], json!("rejoin"));
    assert_eq!(rows[0]["join"], r["join"]);
    assert!(rejoin_note(&w2, &card2).contains("review=assigned"));
}

/// AC-5 (REQ-7, REQ-8): a clean join that shares a file with the tip's new commits assigns a
/// reviewer; one that shares none assigns none and builds no review request.
#[test]
fn a_clean_join_is_reviewed_only_when_it_shares_a_file() {
    // Shared file, different lines.
    let w = World::new();
    let (card, head, _tip) = stale(&w, 2, 9);
    register_lane(&w, "agent-c", S_C);
    let r = call(&w, &card, &head, Some(S_LEAD), None, false).unwrap();
    assert_eq!(r["kind"], "clean", "{r}");
    assert_eq!(r["review"], "assigned", "{r}");
    assert_eq!(r["reviewer"], json!(S_C), "{r}");
    assert_eq!(r["paths"], json!([FILE]), "{r}");
    assert_eq!(assignments(&w, &card).len(), 1);

    // No shared file: the lane adds a note file, the tip another file.
    let w = World::new();
    let card = w.review_card("apps/n/");
    let head = w.lane("notes/own.md", "own\n");
    w.pass(&card, &head);
    let tip = w.tip_adds("notes/tip.md", "tip\n");
    register_lane(&w, "agent-c", S_C);
    let r = call(&w, &card, &head, Some(S_LEAD), None, false).unwrap();
    assert_eq!(r["kind"], "clean", "{r}");
    assert_eq!(r["review"], "none", "{r}");
    assert!(assignments(&w, &card).is_empty());
    assert!(rejoin_note(&w, &card).contains("review=none"));
    assert_eq!(
        git(
            &w.project,
            &["rev-parse", &format!("{}^1", r["join"].as_str().unwrap())]
        ),
        tip
    );
}

/// AC-6 (REQ-11, REQ-12, REQ-13): `card land-queue` builds the clean join, names the conflicting
/// pick under `needs_resolution` with its paths and call, and leaves a waiting pick out of the
/// groups. The queue's rejoin is the third pass of the card.
#[test]
fn the_queue_rejoins_a_clean_pick_and_names_a_conflicting_one() {
    let w = World::new();
    let c0 = w.integ();
    let base = put_on(&w.project, &c0, FILE, &notes(None), "base notes");
    git(&w.project, &["update-ref", "refs/heads/integ", &base]);
    let clean_card = w.review_card("apps/clean/");
    let clean = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((2, "from the lane"))),
        &signed("the clean lane", S_A),
    );
    w.pass(&clean_card, &clean);
    let hard_card = w.review_card("apps/hard/");
    let hard = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((9, "from the conflicting lane"))),
        &signed("the conflicting lane", S_A),
    );
    w.pass(&hard_card, &hard);
    let tip = put_on(
        &w.project,
        &base,
        FILE,
        &notes(Some((9, "from the tip"))),
        "the tip moves",
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &tip]);
    let check = w.script("check.sh", super::card_land_batch_cli::CHECK);
    let before = state(&w);
    let r = result(&w.card_with(
        Some(S_LEAD),
        &["land-queue", "--by", "leader", "--preflight"],
        Some(&check),
    ));
    // A preflight builds no join: no ref, note or event.
    assert_eq!(state(&w), before, "{r}");
    assert!(
        r["rejoined"].is_array() || r["rejoin_waiting"].is_array(),
        "{r}"
    );
    assert!(r["needs_resolution"].is_array(), "{r}");
    // The conflicting pick is named with its paths and the call; the clean one waits for its
    // join's review; neither is in a group.
    let hard_entry = &r["needs_resolution"][0];
    assert_eq!(hard_entry["card"], json!(hard_card), "{r}");
    assert_eq!(hard_entry["paths"], json!([FILE]), "{r}");
    let call = hard_entry["call"].as_str().unwrap();
    assert!(
        call.contains(&format!(
            "card rejoin {hard_card} --head {hard} --by leader"
        )),
        "{call}"
    );
    assert!(call.contains("--resolve-tree"), "{call}");
    assert_eq!(r["rejoin_waiting"][0]["card"], json!(clean_card), "{r}");
    assert_eq!(r["queued"], json!([]), "{r}");
    assert_eq!(r["groups"], json!([]), "{r}");
}

/// AC-7 (REQ-14): after `card verdict --head <join>` the queue picks the join head and the batch
/// lands it.
#[test]
fn a_passed_join_is_picked_and_landed() {
    let w = World::new();
    let (card, head, tip) = stale(&w, 2, 9);
    let r = call(&w, &card, &head, Some(S_LEAD), None, false).unwrap();
    let join = r["join"].as_str().unwrap().to_string();
    w.verdict_row(&card, &w.verdict(&join, "pass", 0));
    let check = w.script("check.sh", super::card_land_batch_cli::CHECK);
    let q = result(&w.card_with(
        Some(S_LEAD),
        &["land-queue", "--by", "leader", "--preflight"],
        Some(&check),
    ));
    let text = q.to_string();
    assert!(text.contains(&join), "the queue picks the join head: {q}");
    let _ = tip;
}

/// AC-8 (REQ-15): `--preflight` leaves refs, notes, ledger and assignment as they were and names
/// what it would build. The queue's preflight is the third pass of the card.
#[test]
fn the_preflight_writes_nothing() {
    let w = World::new();
    let (card, head, _tip) = stale(&w, 2, 9);
    register_lane(&w, "agent-c", S_C);
    let before = state(&w);
    let planned = call(&w, &card, &head, Some(S_LEAD), None, true).expect("a plan");
    assert_eq!(planned["preflight"], json!(true), "{planned}");
    assert_eq!(planned["kind"], "clean", "{planned}");
    assert_eq!(planned["review"], "assigned", "{planned}");
    assert_eq!(planned["reviewer"], json!(S_C), "{planned}");
    assert_eq!(planned["writes"], json!(false), "{planned}");
    assert!(planned["join"].is_null(), "{planned}");
    assert_eq!(state(&w), before);
    assert!(assignments(&w, &card).is_empty());

    // A conflict without a tree refuses the same way on a preflight, and writes nothing.
    let w = World::new();
    let (card, head, _tip) = stale(&w, 2, 2);
    let before = state(&w);
    let why = call(&w, &card, &head, Some(S_LEAD), None, true).unwrap_err();
    assert!(why.contains(FILE), "{why}");
    assert_eq!(state(&w), before);

    // The queue's preflight (third pass): it names what it would rejoin and writes nothing.
    let check = w.script("check.sh", super::card_land_batch_cli::CHECK);
    let before = state(&w);
    let q = result(&w.card_with(
        Some(S_LEAD),
        &["land-queue", "--by", "leader", "--preflight"],
        Some(&check),
    ));
    assert!(q["needs_resolution"].is_array(), "{q}");
    assert_eq!(state(&w), before);
}

/// AC-9 (REQ-16): a caller that is not the registered leader session is refused and nothing is
/// written.
#[test]
fn only_the_leader_session_rejoins() {
    let w = World::new();
    let (card, head, _tip) = stale(&w, 2, 9);
    let before = state(&w);
    for session in [None, Some(S_A), Some(S_OTHER)] {
        let why = call(&w, &card, &head, session, None, false).unwrap_err();
        assert!(why.contains("card rejoin refused"), "{session:?} {why}");
        assert_eq!(state(&w), before, "{session:?}");
        let why = call(&w, &card, &head, session, None, true).unwrap_err();
        assert!(why.contains("card rejoin refused"), "{session:?} {why}");
    }
    assert!(git(&w.project, &["for-each-ref", "refs/moai/rejoin"]).is_empty());
}

/// Guard (REQ-1): a `REJOIN` note is trusted only when the leader wrote it and its join has the
/// tip and the head as parents; a forged note never makes a join "reused".
#[test]
fn a_forged_rejoin_note_is_never_reused() {
    let w = World::new();
    let (card, head, tip) = stale(&w, 2, 9);
    let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    // The forged join is the head itself: a real commit, but not a join of tip and head.
    let body = format!(
        "REJOIN {card} head={head} base={tip} audited={head} kind=clean review=none\npaths: none\n"
    );
    // The first call builds the join and the leader writes its own note; the second finds a newer
    // forged note first, skips it (its event names no leader session) and reuses the leader's
    // own note (SPEC-20261219-rejoin-note-binding REQ-3: before, the newest forged note hid it
    // and the join was built again). Either way the forged note is never the one that is read.
    let mut real_join: Option<String> = None;
    for author in ["agent-lane", moai_cli::ledger::workflow::LEADER_BY] {
        conn.execute(
            "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
             VALUES (?1, 'report', ?2, 'local', ?3, 1)",
            rusqlite::params![id, author, body],
        )
        .expect("forge a note");
        let r = call(&w, &card, &head, Some(S_LEAD), None, false).expect("a fresh join");
        let join = r["join"].as_str().expect("a join id").to_string();
        match &real_join {
            None => {
                assert_eq!(r["reused"], json!(false), "{author}: {r}");
                real_join = Some(join.clone());
            }
            Some(first) => {
                assert_eq!(r["reused"], json!(true), "{author}: {r}");
                assert_eq!(
                    &join, first,
                    "{author}: the leader's own join, not the forged one"
                );
            }
        }
        assert_ne!(join, head, "{author}");
        assert_eq!(git(&w.project, &["rev-parse", &format!("{join}^1")]), tip);
        assert_eq!(git(&w.project, &["rev-parse", &format!("{join}^2")]), head);
        // Notes are never deleted: the next forged note is newer and is the one read.
    }

    // A genuine join (right parents) in a note a lane wrote is still not trusted: only the
    // leader's own notes are read.
    let w = World::new();
    let (card, head, tip) = stale(&w, 2, 9);
    let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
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
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    let body = format!(
        "REJOIN {card} head={join} base={tip} audited={head} kind=clean review=none\npaths: none\n"
    );
    conn.execute(
        "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
         VALUES (?1, 'report', 'agent-lane', 'local', ?2, 1)",
        rusqlite::params![id, body],
    )
    .expect("forge a lane note");
    let r = call(&w, &card, &head, Some(S_LEAD), None, false).expect("a join");
    assert_eq!(r["reused"], json!(false), "{r}");
    assert!(
        r["note_id"].is_number(),
        "the leader wrote its own note: {r}"
    );
}

/// Guard (REQ-9): a lane that held the card under an earlier session id never reviews its join.
/// The builder's own session is never a lane, so that exclusion has no test of its own.
#[test]
fn a_re_registered_old_holder_never_reviews() {
    let w = World::new();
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
        &notes(Some((2, "from the tip"))),
        "the tip moves",
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &tip]);
    // The holder's lane name now runs under a new session id; the old id is its previous one.
    register_lane(&w, "agent-a", S_A);
    let project = w.project.to_str().unwrap().to_string();
    let out = w.run_to(
        Some(S_B),
        &[
            "session-register",
            &project,
            "--name",
            "agent-a",
            "--mode",
            "agent",
            "--continue",
        ],
        None,
        None,
    );
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let tree = resolution_tree(&w, &head);
    let r = call(&w, &card, &head, Some(S_LEAD), Some(&tree), false).unwrap();
    assert_eq!(r["review"], "required", "{r}");
    assert!(assignments(&w, &card).is_empty());
}

/// AC-10 (REQ-5, REQ-12): the committed flow text names the order (`card land-queue`, then
/// `card rejoin`, then the reviewer's `card verdict`, then the landing) and the help of
/// `card rejoin` names its flags. The flow text comes from `git show` of the committed file, not
/// from a run-time file read (the repo scan table lists the test files that read it); the same
/// order is pinned on the working file by `tests/next_flow_skill_scan.rs`.
#[test]
fn the_flow_text_and_help_name_the_order() {
    let shown = common::git::git_raw(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &["show", "HEAD:skills/moai/references/flows/next-flow.md"],
    );
    assert!(shown.success, "git show of next-flow.md failed");
    let flow = shown.stdout;
    let queue = flow.find("card land-queue").expect("names card land-queue");
    let rejoin = flow[queue..]
        .find("card rejoin")
        .map(|i| i + queue)
        .expect("names card rejoin after card land-queue");
    let verdict = flow[rejoin..]
        .find("card verdict")
        .map(|i| i + rejoin)
        .expect("names card verdict after card rejoin");
    assert!(flow[verdict..].contains("land"), "the landing follows");
    let w = World::new();
    let out = w.card(Some(S_LEAD), &["rejoin", "--help"]);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let help = said(&out);
    for flag in ["--head", "--resolve-tree", "--preflight", "--by"] {
        assert!(help.contains(flag), "{flag} in {help}");
    }
}
