//! `moai card add` and the similar-open-card screen (user order 2026-12-07): an open card that
//! looks like the new one refuses the add with the candidates and writes nothing; naming every
//! candidate with `--differs-from` and a reason adds the card and keeps the reason on the
//! `card.add` event; a card that is `done` or withdrawn, and a card on another outcome, never
//! make the screen react. Every command runs against a temporary HOME and project.

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Output;

const TITLE: &str = "release CI macOS: tests fail only on the runner and the check hits its limit";

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn ok(out: &Output) -> Value {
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

/// The refusal: exit 1 and its message.
fn refused(out: &Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(1),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"].as_str().unwrap().to_string()
}

struct World {
    home: TempHome,
    project: PathBuf,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        World { home, project }
    }

    fn card(&self, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.home.command(&all).output().expect("run moai")
    }

    /// `card add --title <title> --ac fixture <extra…>`.
    fn add(&self, title: &str, extra: &[&str]) -> Output {
        let mut args = vec!["add", "--title", title, "--ac", "fixture"];
        args.extend_from_slice(extra);
        self.card(&args)
    }

    fn count(&self, sql: &str) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn cards(&self) -> i64 {
        self.count("SELECT count(*) FROM card")
    }

    fn add_events(&self) -> i64 {
        self.count("SELECT count(*) FROM event WHERE kind = 'card.add'")
    }

    /// The payload of the `card.add` event of `card_id`.
    fn add_payload(&self, card_id: i64) -> Value {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let text: String = l
            .conn()
            .query_row(
                "SELECT payload FROM event WHERE kind = 'card.add' AND card_id = ?1",
                [card_id],
                |r| r.get(0),
            )
            .unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// Closes card `n` the way a landing leaves it.
    fn close(&self, n: i64) {
        let raw =
            rusqlite::Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap())
                .unwrap();
        raw.execute_batch(&format!(
            "UPDATE card_ac SET status = 'met', evidence_ref = 'test' WHERE card_id = {n}; \
             INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES ('card.landed:{n}:test', unixepoch(), 'test', {n}, 'card.landed', '{{}}'); \
             UPDATE card SET state = 'ready' WHERE card_id = {n}; \
             UPDATE card SET state = 'active' WHERE card_id = {n}; \
             UPDATE card SET state = 'review' WHERE card_id = {n}; \
             UPDATE card SET state = 'done', closed_at = unixepoch() WHERE card_id = {n};"
        ))
        .unwrap();
    }
}

/// AC-1: an open card that looks like the new one refuses the add, lists it, and writes nothing.
#[test]
fn ac1_a_card_like_an_open_one_is_refused_with_the_candidate_and_nothing_is_written() {
    let w = World::new();
    ok(&w.add(TITLE, &[]));
    assert_eq!((w.cards(), w.add_events()), (1, 1));

    let why = refused(&w.add(TITLE, &[]));
    assert!(why.contains("card add refused"), "{why}");
    assert!(why.contains("C-1 (draft)"), "{why}");
    assert!(why.contains(TITLE), "{why}");
    assert!(why.contains("[title"), "{why}");
    assert!(why.contains("nothing was written"), "{why}");
    assert!(
        why.contains("--differs-from C-1 --differs-because"),
        "the way on is named: {why}"
    );
    assert_eq!((w.cards(), w.add_events()), (1, 1), "the refusal wrote");

    // A reworded title that names the same outcome is caught by its words, and so is a card
    // that shares the write scope and part of the words.
    let reworded = refused(&w.add(
        "the check of the release CI on macOS hits its limit and tests fail on the runner",
        &[],
    ));
    assert!(reworded.contains("C-1"), "{reworded}");
    assert_eq!(w.cards(), 1);
}

/// AC-2: naming the candidate and a reason adds the card and the reason stays on the event.
#[test]
fn ac2_a_different_card_is_added_with_its_reason_kept_on_the_card_add_event() {
    let w = World::new();
    ok(&w.add(TITLE, &[]));

    let made = ok(&w.add(
        TITLE,
        &[
            "--differs-from",
            "C-1",
            "--differs-because",
            "this one is the Linux job, the other is macOS",
        ],
    ));
    assert_eq!(made["name"], json!("C-2"), "{made}");
    assert_eq!(w.cards(), 2);
    assert_eq!(
        w.add_payload(2),
        json!({
            "title": TITLE,
            "criteria": 1,
            "differs_from": ["C-1"],
            "differs_because": "this one is the Linux job, the other is macOS",
        })
    );
    // The first card's event keeps the shape it always had.
    assert_eq!(w.add_payload(1), json!({"title": TITLE, "criteria": 1}));
}

/// AC-2: every candidate has to be named; one left out refuses the add again and lists it.
#[test]
fn ac2_a_candidate_left_out_of_differs_from_refuses_again() {
    let w = World::new();
    ok(&w.add(TITLE, &[]));
    ok(&w.add(
        TITLE,
        &[
            "--differs-from",
            "C-1",
            "--differs-because",
            "the Linux job",
        ],
    ));
    assert_eq!(w.cards(), 2);

    let why = refused(&w.add(
        TITLE,
        &[
            "--differs-from",
            "C-1",
            "--differs-because",
            "the Windows job",
        ],
    ));
    assert!(why.contains("beyond the ones named"), "{why}");
    assert!(why.contains("C-2 (draft)"), "{why}");
    assert!(
        !why.contains("C-1 (draft)"),
        "a named card is not listed: {why}"
    );
    assert_eq!(w.cards(), 2);

    ok(&w.add(
        TITLE,
        &[
            "--differs-from",
            "C-1",
            "--differs-from",
            "C-2",
            "--differs-because",
            "the Windows job",
        ],
    ));
    assert_eq!(w.cards(), 3);
}

/// AC-2: the two options go together, name cards by number, and name a card that exists.
#[test]
fn ac2_differs_options_are_checked_before_anything_is_written() {
    let w = World::new();
    ok(&w.add(TITLE, &[]));
    for extra in [
        vec!["--differs-from", "C-1"],
        vec!["--differs-because", "why"],
    ] {
        let out = w.add(TITLE, &extra);
        assert_ne!(out.status.code(), Some(0), "{extra:?}");
        assert!(out.stdout.is_empty() || envelope(&out)["ok"] == json!(false));
    }
    for (from, because, expect) in [
        ("#3066", "why", "not a card number"),
        ("12", "why", "not a card number"),
        ("C-1", "two\nlines", "one line"),
        ("C-1", "시험 결과", "literal coinage"),
        ("C-99", "why", "names no card"),
    ] {
        let why = refused(&w.add(
            "an unrelated gizmo polishing",
            &["--differs-from", from, "--differs-because", because],
        ));
        assert!(why.contains(expect), "{from}: {why}");
    }
    assert_eq!((w.cards(), w.add_events()), (1, 1));
}

/// AC-3: a `done` card and a withdrawn card never make the screen react; a new card with the same
/// title is added plainly.
#[test]
fn ac3_done_and_withdrawn_cards_are_not_candidates() {
    let w = World::new();
    ok(&w.add(TITLE, &[]));
    ok(&w.card(&[
        "withdraw",
        "C-1",
        "--reason",
        "folded into another card",
        "--by",
        "user",
    ]));
    let second = ok(&w.add(TITLE, &[]));
    assert_eq!(second["name"], json!("C-2"), "{second}");
    w.close(2);
    let third = ok(&w.add(TITLE, &[]));
    assert_eq!(third["name"], json!("C-3"), "{third}");
    assert_eq!(w.cards(), 3);
    // The third card is open now: a fourth with the same title is refused, naming it alone.
    let why = refused(&w.add(TITLE, &[]));
    assert!(why.contains("C-3 (draft)"), "{why}");
    assert!(!why.contains("C-1 (") && !why.contains("C-2 ("), "{why}");
}

/// AC-3: cards on other outcomes are never flagged, also when they share common words and the
/// words of the card ledger itself.
#[test]
fn ac3_cards_on_other_outcomes_are_not_flagged() {
    let w = World::new();
    for title in [
        "card add refuses a card that looks like an open card",
        "card list shows the state of every card",
        "card export writes a private folder for the card ledger",
        "릴리스 CI macOS 테스트 실패와 시간 제한",
        "문서 게이트와 README 링크 검사",
        "flaky: a_tools_change_selects_the_tests_that_name_the_path",
        "flaky: a_land_boundary_golden_selects_its_boundary_test",
        "heavy slot floor comes from the limits file",
    ] {
        ok(&w.add(title, &[]));
    }
    assert_eq!(w.cards(), 8);
}
