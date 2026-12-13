//! The round health signals of `moai card orchestrate plan` (SPEC-20261213-leader-round-health):
//! seven read-only `attention` items that say where the flow has stalled.
//!
//! Every command runs against a temporary HOME and a temporary git project; the user's real
//! state folder is not read or written. Ledger rows are inserted with SQL so their times are
//! exactly what a case needs, relative to the clock the plan reads.
#![cfg(unix)]

// check-affected: when-changed src/card/orchestrate.rs
use crate::common;

use common::git::git;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const S_ONE: &str = "11111111-0000-4000-8000-000000000001";
const S_LEADER: &str = "eeeeeeee-0000-4000-8000-00000000000e";
const HEAD_A: &str = "0123456789abcdef0123456789abcdef01234567";
const HEAD_B: &str = "89abcdef0123456789abcdef0123456789abcdef";
const BASE: &str = "ffffffffffffffffffffffffffffffffffffffff";

const KINDS: [&str; 7] = [
    "pass_unlanded",
    "gate_repeat_red",
    "prerequisite_landed",
    "lane_silent",
    "landed_open",
    "needs_rejoin",
    "queue_long",
];

struct World {
    home: TempHome,
    project: PathBuf,
    events: std::cell::Cell<i64>,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    git(&project, &["init", "-q", "-b", "main"]);
    ledger::register(home.path(), "demo").unwrap();
    World {
        home,
        project,
        events: std::cell::Cell::new(0),
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

impl World {
    fn plan(&self) -> Value {
        let project = self.project.to_str().unwrap().to_string();
        let out = self
            .home
            .command(&["card", "orchestrate", "plan", &project])
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .output()
            .expect("run moai");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    fn items(&self, kind: &str) -> Vec<Value> {
        self.plan()["attention"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == json!(kind))
            .cloned()
            .collect()
    }

    fn sql(&self, sql: &str, params: impl rusqlite::Params) -> i64 {
        let w = ledger::open_write(self.home.path(), "demo").unwrap();
        w.conn().execute(sql, params).unwrap();
        w.conn().last_insert_rowid()
    }

    fn card(&self, id: i64, state: &str, open_criteria: bool) {
        self.sql(
            "INSERT INTO card (card_id, title, kind, state, priority, write_scope, created_by, \
             created_at, updated_at, closed_at) \
             VALUES (?1, ?2, 'research', ?3, 'p1', '[]', 'tester', 1, 2, CASE WHEN ?3 = 'done' THEN 3 END)",
            rusqlite::params![id, format!("card {id}"), state],
        );
        self.sql(
            "INSERT INTO card_ac (card_id, seq, text, status, evidence_ref, updated_at) \
             VALUES (?1, 1, 'one criterion', ?2, CASE WHEN ?2 = 'met' THEN 'ref' END, 2)",
            rusqlite::params![id, if open_criteria { "open" } else { "met" }],
        );
    }

    fn reserve(&self, card: i64, holder: &str, acquired_at: i64) {
        self.sql(
            "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
             lease_until, updated_at, worktree, branch) \
             VALUES (?1, 1, ?2, 'held', ?3, 99999999999, ?3, NULL, NULL)",
            rusqlite::params![card, holder, acquired_at],
        );
    }

    fn note(&self, card: i64, author: &str, body: &str, at: i64) -> i64 {
        self.sql(
            "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
             VALUES (?1, 'report', ?2, 'local', ?3, ?4)",
            rusqlite::params![card, author, body, at],
        )
    }

    fn event(&self, card: i64, kind: &str, at: i64, payload: Value) -> i64 {
        let n = self.events.get() + 1;
        self.events.set(n);
        self.sql(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, ?2, 'tester', ?3, ?4, ?5)",
            rusqlite::params![format!("health-{n}"), at, card, kind, payload.to_string()],
        )
    }

    /// A passing verdict event of `head` at `at`; the card is handed back with that head.
    fn pass(&self, card: i64, head: &str, at: i64) {
        self.note(
            card,
            "agent-1",
            &format!("LANE-READY-INTEGRATION C-{card} head={head}\nbase={BASE}\nchecks passed"),
            at - 60,
        );
        self.event(
            card,
            "card.verdict",
            at,
            json!({"head": head, "base": BASE, "verdict": "pass", "tier": 1,
                   "evidence": "read and ran", "receipt": null, "reviewer": S_LEADER}),
        );
    }

    fn landed(&self, card: i64, at: i64) -> i64 {
        self.event(card, "card.landed", at, json!({"head": HEAD_B}))
    }

    fn link(&self, from: i64, to: i64) {
        self.sql(
            "INSERT INTO card_link (from_card, kind, to_card, state, created_at, updated_at) \
             VALUES (?1, 'blocks', ?2, 'active', 1, 1)",
            rusqlite::params![from, to],
        );
    }

    fn profile(&self) {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(
            &cfg,
            br#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"], "work_flow": {"flow": "m-flow", "integration_branch": "integ"}}"#,
        )
        .unwrap();
    }

    fn commit_file(&self, path: &str, content: &str, message: &str) -> String {
        let file = self.project.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, content).unwrap();
        git(&self.project, &["add", path]);
        git(
            &self.project,
            &[
                "-c",
                "user.name=tester",
                "-c",
                "user.email=t@example.invalid",
                "commit",
                "-q",
                "-m",
                message,
            ],
        );
        git(&self.project, &["rev-parse", "HEAD"])
    }

    /// A kept land-gate failure list holding `lines`.
    fn gate_failures(&self, folder: &str, lines: &[&str]) {
        let dir = self.project.join("target/land-batch").join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("gate-failed-tests.log"), lines.join("\n")).unwrap();
    }
}

const FAIL_A: &str =
    "  TRY 1 FAIL [   3.055s] (─────────) moai::selection_replay samples_select_every_target";
const FAIL_A_RETRY: &str =
    "  TRY 2 FAIL [   3.209s] (4812/8950) moai::selection_replay samples_select_every_target";
const FAIL_OTHER: &str =
    "  TRY 1 FAIL [  12.317s] (─────────) moai::cli_success_terminal reads_human_at_a_terminal";

// ---- pass_unlanded (REQ-1) ---------------------------------------------------------------------

#[test]
fn pass_unlanded_names_a_pass_older_than_twenty_minutes_and_not_a_younger_one() {
    let w = world();
    w.card(1, "review", true);
    w.card(2, "review", true);
    w.pass(1, HEAD_A, now() - 1500);
    w.pass(2, HEAD_B, now() - 1140);
    let items = w.items("pass_unlanded");
    assert_eq!(items.len(), 1, "{items:?}");
    let item = &items[0];
    assert_eq!(item["card"], json!("C-1"));
    assert_eq!(item["evidence"]["head"], json!(HEAD_A));
    assert_eq!(item["evidence"]["reviewer"], json!(S_LEADER));
    let age = item["evidence"]["age_secs"].as_i64().unwrap();
    assert!((1500..1560).contains(&age), "age {age}");
    assert_eq!(
        item["key"],
        json!(format!("attention:pass_unlanded:C-1:{HEAD_A}"))
    );
}

// ---- gate_repeat_red (REQ-2) -------------------------------------------------------------------

#[test]
fn gate_repeat_red_names_a_test_that_failed_in_two_gate_runs() {
    let w = world();
    w.profile();
    let base = w.commit_file("a.txt", "one\n", "base");
    git(&w.project, &["branch", "integ", &base]);
    let head = w.commit_file(
        "tests/selection_replay.rs",
        "// changed\n",
        "touch the test",
    );
    w.card(1, "review", true);
    w.pass(1, &head, now() - 100);
    w.gate_failures("aaaaaaaaaaaa-1-failed", &[FAIL_A, FAIL_A_RETRY, FAIL_OTHER]);
    w.gate_failures("bbbbbbbbbbbb-1-failed", &[FAIL_A]);
    let items = w.items("gate_repeat_red");
    assert_eq!(items.len(), 1, "{items:?}");
    let item = &items[0];
    assert_eq!(
        item["evidence"]["test"],
        json!("moai::selection_replay samples_select_every_target")
    );
    assert_eq!(item["evidence"]["runs"], json!(2));
    assert_eq!(
        item["evidence"]["touched_by"],
        json!([{"card": "C-1", "head": head}])
    );
    assert_eq!(item["card"], json!("C-1"));
}

#[test]
fn gate_repeat_red_stays_quiet_for_a_test_that_failed_in_one_run_only() {
    let w = world();
    w.card(1, "review", true);
    w.gate_failures("aaaaaaaaaaaa-1-failed", &[FAIL_A, FAIL_A_RETRY]);
    w.gate_failures("bbbbbbbbbbbb-1-failed", &[FAIL_OTHER]);
    assert!(w.items("gate_repeat_red").is_empty());
}

// ---- prerequisite_landed (REQ-3) ---------------------------------------------------------------

#[test]
fn prerequisite_landed_names_a_card_nobody_took_up_after_its_prerequisite_landed() {
    let w = world();
    w.card(1, "done", false);
    w.landed(1, now() - 3000);
    w.card(2, "active", true);
    w.reserve(2, S_ONE, now() - 9000);
    w.note(2, S_ONE, "waits for C-1", now() - 8000);
    // A lease renewal after the landing is no activity on the card.
    w.sql(
        "UPDATE reservation SET updated_at = ?1 WHERE card_id = 2",
        [now() - 100],
    );
    w.link(1, 2);
    // The leader's note is no activity of the card's holder.
    w.note(2, "leader", "a round note", now() - 600);
    let items = w.items("prerequisite_landed");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["card"], json!("C-2"));
    assert_eq!(items[0]["evidence"]["prerequisite"], json!("C-1"));
    assert_eq!(
        items[0]["key"],
        json!("attention:prerequisite_landed:C-2:C-1")
    );
}

#[test]
fn prerequisite_landed_stays_quiet_after_the_holder_acts_or_while_a_prerequisite_is_open() {
    let w = world();
    w.card(1, "done", false);
    w.landed(1, now() - 3000);
    w.card(2, "active", true);
    w.reserve(2, S_ONE, now() - 9000);
    w.link(1, 2);
    w.note(2, S_ONE, "took it up", now() - 100);
    w.card(3, "ready", true);
    w.card(4, "ready", true);
    w.link(4, 3);
    assert!(w.items("prerequisite_landed").is_empty());
}

#[test]
fn prerequisite_landed_names_a_card_that_is_not_done_in_any_working_state() {
    // REQ-3 says "not done": a card nobody holds (draft, ready) or that waits in review counts
    // as much as an active one.
    let w = world();
    w.card(1, "done", false);
    w.landed(1, now() - 3000);
    for (id, state) in [(2, "draft"), (3, "ready"), (4, "review"), (5, "active")] {
        w.card(id, state, true);
        w.link(1, id);
    }
    // A closed card is not named.
    w.card(6, "done", false);
    w.link(1, 6);
    let cards: Vec<String> = w
        .items("prerequisite_landed")
        .iter()
        .map(|i| i["card"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(cards, vec!["C-2", "C-3", "C-4", "C-5"]);
}

// ---- lane_silent (REQ-4) -----------------------------------------------------------------------

#[test]
fn lane_silent_names_a_held_card_without_a_note_for_sixty_minutes() {
    let w = world();
    w.card(1, "active", true);
    w.reserve(1, S_ONE, now() - 4000);
    w.card(2, "active", true);
    w.reserve(2, S_ONE, now() - 4000);
    w.note(2, S_ONE, "progress", now() - 600);
    w.card(3, "active", true);
    w.reserve(3, S_ONE, now() - 600);
    let items = w.items("lane_silent");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["card"], json!("C-1"));
    assert_eq!(items[0]["evidence"]["holder"], json!(S_ONE));
    let silent = items[0]["evidence"]["silent_secs"].as_i64().unwrap();
    assert!((4000..4060).contains(&silent), "silent {silent}");
}

// ---- landed_open (REQ-5) -----------------------------------------------------------------------

#[test]
fn landed_open_names_a_landed_card_that_stays_open() {
    let w = world();
    w.card(1, "review", true);
    w.landed(1, now() - 3000);
    w.card(2, "done", false);
    w.landed(2, now() - 3000);
    w.card(3, "review", true);
    w.landed(3, now() - 100);
    w.card(4, "review", true);
    let landed = w.landed(4, now() - 3000);
    assert!(landed > 0);
    w.event(4, "card.reopen", now() - 2000, json!({"from": "review"}));
    let items = w.items("landed_open");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["card"], json!("C-1"));
    assert_eq!(items[0]["evidence"]["state"], json!("review"));
    assert_eq!(items[0]["evidence"]["open_criteria"], json!(1));
}

#[test]
fn landed_open_keeps_naming_a_card_that_was_reserved_again_after_its_landing() {
    // REQ-5 leaves out a reopened card only: a card that was taken again and then given back
    // is still landed and still open, so it stays on the list.
    let w = world();
    w.card(1, "review", true);
    w.landed(1, now() - 3000);
    w.event(1, "reserve", now() - 2000, json!({"holder": S_ONE}));
    w.event(1, "release", now() - 1000, json!({"holder": S_ONE}));
    let items = w.items("landed_open");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["card"], json!("C-1"));
}

// ---- needs_rejoin (REQ-6) ----------------------------------------------------------------------

#[test]
fn needs_rejoin_names_a_queued_head_that_conflicts_with_the_tip() {
    let w = world();
    w.profile();
    let base = w.commit_file("a.txt", "one\n", "base");
    git(&w.project, &["branch", "integ", &base]);
    git(&w.project, &["checkout", "-q", "-b", "side"]);
    let side = w.commit_file("a.txt", "side\n", "side change");
    git(&w.project, &["checkout", "-q", "integ"]);
    w.commit_file("a.txt", "tip\n", "tip change");
    git(&w.project, &["checkout", "-q", "main"]);
    git(&w.project, &["checkout", "-q", &base]);
    let clean = w.commit_file("b.txt", "other\n", "clean change");
    w.card(1, "review", true);
    w.pass(1, &side, now() - 100);
    w.card(2, "review", true);
    w.pass(2, &clean, now() - 100);
    let items = w.items("needs_rejoin");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["card"], json!("C-1"));
    assert_eq!(items[0]["evidence"]["head"], json!(side));
    assert_eq!(items[0]["evidence"]["paths"], json!(["a.txt"]));
}

// ---- queue_long (REQ-7) ------------------------------------------------------------------------

#[test]
fn queue_long_names_a_queue_whose_oldest_pass_is_older_than_thirty_minutes() {
    let w = world();
    w.card(1, "review", true);
    w.pass(1, HEAD_A, now() - 2000);
    w.card(2, "review", true);
    w.pass(2, HEAD_B, now() - 300);
    let items = w.items("queue_long");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["evidence"]["queue"], json!(2));
    assert_eq!(items[0]["evidence"]["oldest_card"], json!("C-1"));
    assert_eq!(items[0]["key"], json!("attention:queue_long"));
}

#[test]
fn queue_long_stays_quiet_for_a_young_queue() {
    let w = world();
    w.card(1, "review", true);
    w.pass(1, HEAD_A, now() - 1700);
    assert!(w.items("queue_long").is_empty());
}

// ---- every item (REQ-8, REQ-9, REQ-10) ---------------------------------------------------------

#[test]
fn items_are_complete_stable_and_read_only() {
    let w = world();
    w.card(1, "review", true);
    w.pass(1, HEAD_A, now() - 3000);
    w.card(2, "review", true);
    w.landed(2, now() - 3000);
    w.card(3, "active", true);
    w.reserve(3, S_ONE, now() - 9000);
    let before = w.home.snapshot();
    let first = w.plan();
    let second = w.plan();
    assert_eq!(before, w.home.snapshot(), "the plan writes nothing");
    let pick = |plan: &Value| -> Vec<Value> {
        plan["attention"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| KINDS.contains(&i["kind"].as_str().unwrap_or("")))
            .cloned()
            .collect()
    };
    let (a, b) = (pick(&first), pick(&second));
    // The ages are the one thing that moves with the clock between two plans.
    let without_ages = |items: &[Value]| -> Vec<Value> {
        items
            .iter()
            .cloned()
            .map(|mut i| {
                for age in ["age_secs", "silent_secs", "oldest_age_secs"] {
                    i["evidence"].as_object_mut().unwrap().remove(age);
                }
                i
            })
            .collect()
    };
    assert_eq!(
        without_ages(&a),
        without_ages(&b),
        "two plans of an unchanged ledger agree"
    );
    let kinds: Vec<&str> = a.iter().map(|i| i["kind"].as_str().unwrap()).collect();
    for expected in ["pass_unlanded", "queue_long", "landed_open", "lane_silent"] {
        assert!(kinds.contains(&expected), "{expected} in {kinds:?}");
    }
    for item in &a {
        assert!(item["card"].is_string() || item["card"].is_null(), "{item}");
        assert!(item["evidence"].is_object(), "{item}");
        assert_eq!(item["answer"], json!(null), "{item}");
        assert!(
            !item["answered_at"].as_str().unwrap_or("").is_empty(),
            "{item}"
        );
        assert!(
            item["key"].as_str().unwrap().starts_with("attention:"),
            "{item}"
        );
        assert!(!item["reason"].as_str().unwrap_or("").is_empty(), "{item}");
    }
}
