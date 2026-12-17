//! `moai card triage` (SPEC-20261215-card-triage): read-only proposals about unfinished cards.
//!
//! Every command runs against a temporary HOME and a temporary git repository; the real home
//! folder and the real session registry are never read or written.
#![cfg(unix)]

use crate::common;

use common::git::{git, git_in};
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Output, Stdio};

const SPEC: &str = "SPEC-20261201-triage";
const DAY: i64 = 24 * 60 * 60;

struct World {
    home: TempHome,
    project: PathBuf,
}

fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(
        moai_cli::state_root::path(&project, "project.yaml"),
        "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
         \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \
         \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}",
    )
    .unwrap();
    let spec_dir = moai_cli::state_root::path(&project, "specs").join(SPEC);
    fs::create_dir_all(&spec_dir).unwrap();
    fs::write(
        spec_dir.join("spec.md"),
        format!("---\nid: {SPEC}\ntitle: \"fixture\"\nstatus: approved\n---\n\n# fixture\n"),
    )
    .unwrap();
    git_in(&project, &["add", "-A"]);
    git_in(&project, &["commit", "-q", "-m", "first"]);
    git_in(&project, &["branch", "integ"]);
    World { home, project }
}

impl World {
    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project);
        if let Some(id) = session {
            cmd.env("CLAUDE_CODE_SESSION_ID", id);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(session, &all)
    }

    fn triage_output(&self) -> Output {
        self.card(None, &["triage"])
    }

    fn triage(&self) -> Value {
        result(&self.triage_output())
    }

    fn sql(&self, statement: &str) {
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(statement)?;
            Ok(())
        })
        .unwrap();
    }

    /// A new card with a scope of its own and the criteria `criteria`; its name.
    fn add(&self, title: &str, criteria: &[&str]) -> String {
        let scope = format!("src/{}/", title.split(' ').next().unwrap());
        let mut args = vec!["add", "--title", title, "--scope", &scope];
        for c in criteria {
            args.extend_from_slice(&["--ac", c]);
        }
        let added = result(&self.card(None, &args));
        added["name"].as_str().unwrap().to_string()
    }

    fn ready(&self, title: &str, criteria: &[&str]) -> String {
        let card = self.add(title, criteria);
        result(&self.card(None, &["ready", &card]));
        card
    }

    /// A commit on `main`; the integration branch moves to it when `into_integ`.
    fn commit(&self, message: &str, into_integ: bool) -> String {
        git_in(
            &self.project,
            &["commit", "-q", "--allow-empty", "-m", message],
        );
        if into_integ {
            git_in(&self.project, &["branch", "-f", "integ", "HEAD"]);
        }
        git(&self.project, &["rev-parse", "HEAD"])
    }

    fn event(&self, card: &str, kind: &str, payload: &Value) {
        self.sql(&format!(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (lower(hex(randomblob(16))), unixepoch(), 'fixture', {}, '{kind}', '{payload}')",
            number(card)
        ));
    }

    fn landed(&self, card: &str, head: &str) {
        self.event(card, "card.landed", &json!({ "head": head }));
    }

    fn link_spec(&self, card: &str) {
        self.event(card, "card.spec", &json!({ "to": SPEC }));
    }

    fn met_all(&self, card: &str) {
        self.sql(&format!(
            "UPDATE card_ac SET status = 'met', evidence_ref = 'fixture' WHERE card_id = {}",
            number(card)
        ));
    }

    /// The card's criteria were last changed 100 s ago, and the user decided after that.
    fn decided(&self, card: &str) {
        self.sql(&format!(
            "UPDATE card_ac SET updated_at = unixepoch() - 100 WHERE card_id = {}",
            number(card)
        ));
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        ledger::workflow::add_note(
            &mut l,
            number(card),
            "decision",
            "leader-demo",
            None,
            "USER-DECISION drop the last criterion",
            None,
        )
        .unwrap();
    }

    /// The card was last changed `secs` seconds ago.
    fn age(&self, card: &str, secs: i64) {
        self.sql(&format!(
            "UPDATE card SET updated_at = unixepoch() - {secs}, rev = rev + 1 WHERE card_id = {}",
            number(card)
        ));
    }

    /// A card handed back and passed 3 hours ago, not yet inside the integration branch.
    fn waiting(&self) -> (String, String) {
        let card = self.ready("waiting landing pass", &["one"]);
        let base = git(&self.project, &["rev-parse", "HEAD"]);
        // The commit lives on a side branch, so a later move of the integration branch to the
        // main line never holds it.
        git_in(&self.project, &["checkout", "-q", "-b", "waiting-side"]);
        let head = self.commit("waiting change", false);
        git_in(&self.project, &["checkout", "-q", "main"]);
        result(&self.card(Some(&sid(1)), &["take", &card]));
        crate::ready_receipt::add_note_unchecked(
            self.home.path(),
            "demo",
            &card,
            &format!("LANE-READY-INTEGRATION {card} head={head}"),
        );
        result(&self.card(Some(&sid(1)), &["review", &card, "--generation", "1"]));
        result(&self.card(
            Some(&sid(7)),
            &[
                "verdict",
                &card,
                "--head",
                &head,
                "--base",
                &base,
                "--verdict",
                "pass",
                "--tier",
                "1",
                "--evidence",
                "read the diff",
                "--receipt-head",
                &head,
                "--receipt-step",
                "test=0",
            ],
        ));
        self.sql(&format!(
            "DROP TRIGGER IF EXISTS event_no_update; \
             UPDATE event SET at = unixepoch() - {} WHERE card_id = {} AND kind = 'card.verdict'",
            3 * 60 * 60,
            number(&card)
        ));
        (card, head)
    }
}

fn number(card: &str) -> i64 {
    card.trim_start_matches("C-").parse().unwrap()
}

fn result(out: &Output) -> Value {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

#[track_caller]
fn entry<'a>(got: &'a Value, card: &str) -> &'a Value {
    let found: Vec<&Value> = got["cards"]
        .as_array()
        .unwrap_or_else(|| panic!("no `cards` list: {got}"))
        .iter()
        .filter(|c| c["card"].as_str() == Some(card))
        .collect();
    assert_eq!(found.len(), 1, "{card} is listed exactly once: {got}");
    found[0]
}

/// AC-1 (REQ-1, REQ-4, REQ-5, REQ-7 to REQ-11): each of the five proposals, with its evidence.
#[test]
fn five_proposals_each_carry_evidence() {
    let w = world();
    let (waiting, waiting_head) = w.waiting();

    let released = w.ready("released product tag", &["ships in the next release"]);
    let released_head = w.commit("released change", true);
    w.landed(&released, &released_head);
    git_in(&w.project, &["tag", "moai-adk-v4.2650.0"]);
    w.age(&released, 2 * DAY);

    let done = w.ready("criteria already proven", &["one"]);
    let done_head = w.commit("proven change", true);
    w.landed(&done, &done_head);
    w.met_all(&done);
    w.age(&done, 2 * DAY);

    let drop = w.ready("decided leftover criterion", &["kept", "dropped"]);
    let drop_head = w.commit("decided change", true);
    w.landed(&drop, &drop_head);
    w.link_spec(&drop);
    w.decided(&drop);
    w.age(&drop, 2 * DAY);

    let same_spec = w.ready("unrelated banana harvest", &["one"]);
    w.link_spec(&same_spec);
    w.age(&same_spec, 2 * DAY);

    // A landed, closed card that only the similar-card search links to `similar`.
    w.sql(
        "INSERT INTO card (title, kind, state, created_by, created_at, updated_at, closed_at) \
         VALUES ('session ledger compaction routine', 'task', 'done', 'fixture', 0, 0, 0)",
    );
    let closed: i64 = ledger::open_read_only(w.home.path(), "demo")
        .unwrap()
        .conn()
        .query_row("SELECT max(card_id) FROM card", [], |r| r.get(0))
        .unwrap();
    let closed = format!("C-{closed}");
    let closed_head = w.commit("closed change", true);
    w.landed(&closed, &closed_head);
    let similar = w.ready("placeholder for similar", &["one"]);
    w.sql(&format!(
        "UPDATE card SET title = 'session ledger compaction routine' WHERE card_id = {}",
        number(&similar)
    ));
    w.age(&similar, 2 * DAY);

    let going = w.ready("plain ongoing effort", &["first", "second"]);
    let blocker = w.ready("blocking prerequisite work", &["one"]);
    w.sql(&format!(
        "INSERT INTO card_link (from_card, kind, to_card, created_at, updated_at) \
         VALUES ({}, 'blocks', {}, 0, 0)",
        number(&blocker),
        number(&going)
    ));
    w.age(&going, 2 * DAY);

    let got = w.triage();
    assert_eq!(got["writes"], json!(false), "{got}");
    assert_eq!(got["unread"], json!([]), "{got}");

    let e = entry(&got, &waiting);
    assert_eq!(e["proposal"], json!("waiting_to_land"), "{e}");
    assert_eq!(e["state"], json!("review"), "{e}");
    assert_eq!(e["situation"], json!("pass_waiting_to_land"), "{e}");
    assert_eq!(e["evidence"]["head"], json!(waiting_head), "{e}");
    assert!(
        e["evidence"]["age_secs"].as_i64().unwrap() >= 3 * 60 * 60,
        "{e}"
    );
    assert!(!e["next_step"].as_str().unwrap().is_empty(), "{e}");

    let e = entry(&got, &released);
    assert_eq!(e["proposal"], json!("close_satisfied"), "{e}");
    assert_eq!(e["evidence"]["head"], json!(released_head), "{e}");
    assert_eq!(e["evidence"]["tag"], json!("moai-adk-v4.2650.0"), "{e}");

    let e = entry(&got, &done);
    assert_eq!(e["proposal"], json!("close_satisfied"), "{e}");
    assert_eq!(e["evidence"]["head"], json!(done_head), "{e}");

    let e = entry(&got, &drop);
    assert_eq!(e["proposal"], json!("withdraw_criteria"), "{e}");
    assert_eq!(e["evidence"]["spec"], json!(SPEC), "{e}");
    assert!(e["evidence"]["note_id"].as_i64().unwrap() > 0, "{e}");
    assert_eq!(e["evidence"]["criteria"], json!([1, 2]), "{e}");

    let e = entry(&got, &same_spec);
    assert_eq!(e["proposal"], json!("close_superseded"), "{e}");
    assert_eq!(e["evidence"]["card"], json!(drop), "{e}");
    assert_eq!(e["evidence"]["signals"], json!(["same SPEC"]), "{e}");
    assert_eq!(e["evidence"]["head"], json!(drop_head), "{e}");

    let e = entry(&got, &similar);
    assert_eq!(e["proposal"], json!("close_superseded"), "{e}");
    assert_eq!(e["evidence"]["card"], json!(closed), "{e}");
    assert_eq!(e["evidence"]["head"], json!(closed_head), "{e}");
    assert!(
        e["evidence"]["signals"]
            .as_array()
            .unwrap()
            .contains(&json!("title")),
        "{e}"
    );

    let e = entry(&got, &going);
    assert_eq!(e["proposal"], json!("continue"), "{e}");
    assert_eq!(e["evidence"]["open_count"], json!(2), "{e}");
    assert_eq!(e["evidence"]["total_count"], json!(2), "{e}");
    assert_eq!(e["evidence"]["open"][0]["text"], json!("first"), "{e}");
    assert_eq!(e["evidence"]["blockers"], json!([blocker]), "{e}");
}

/// AC-2 (REQ-6, REQ-8 to REQ-10): without its proof a card never gets a close proposal.
#[test]
fn missing_proof_is_never_a_close() {
    let w = world();

    // A reviewer holds a criterion of the landed head, although every criterion reads met.
    let held = w.ready("reviewer keeps criterion", &["one"]);
    let held_head = w.commit("held change", true);
    w.landed(&held, &held_head);
    w.met_all(&held);
    w.event(
        &held,
        "card.verdict",
        &json!({"verdict": "pass", "reviewer": "r", "head": held_head, "base": held_head,
                "tier": 1, "evidence": "x", "open": [1]}),
    );
    w.age(&held, 2 * DAY);

    // The open criterion waits for a release and no tag holds the head.
    let untagged = w.ready("tagless delivery wait", &["ships in the next release"]);
    let untagged_head = w.commit("untagged change", true);
    w.landed(&untagged, &untagged_head);
    w.age(&untagged, 2 * DAY);

    // An approved SPEC and no decision note newer than the criteria.
    let undecided = w.ready("approved without decision", &["one"]);
    let undecided_head = w.commit("undecided change", true);
    w.landed(&undecided, &undecided_head);
    w.link_spec(&undecided);
    w.age(&undecided, 2 * DAY);

    // Two cards that look alike, neither landed.
    let first = w.ready("orchard irrigation timetable planner", &["one"]);
    let second = w.ready("placeholder twin", &["one"]);
    w.sql(&format!(
        "UPDATE card SET title = 'orchard irrigation timetable planner' WHERE card_id = {}",
        number(&second)
    ));
    w.age(&first, 2 * DAY);
    w.age(&second, 2 * DAY);

    // A landing record whose head the integration branch does not hold.
    let outside = w.ready("record without containment", &["one"]);
    let outside_head = w.commit("outside change", false);
    w.landed(&outside, &outside_head);
    w.met_all(&outside);
    w.age(&outside, 2 * DAY);

    let got = w.triage();
    for card in [&held, &untagged, &undecided, &first, &second, &outside] {
        let e = entry(&got, card);
        assert_eq!(e["proposal"], json!("continue"), "{card}: {e}");
    }
}

/// AC-3 (REQ-12): the ledger, the references and the work tree are the same after the run.
#[test]
fn triage_writes_nothing() {
    let w = world();
    w.waiting();
    let landed = w.ready("released product tag", &["ships in the next release"]);
    let head = w.commit("released change", true);
    w.landed(&landed, &head);
    git_in(&w.project, &["tag", "moai-adk-v4.2650.0"]);
    w.age(&landed, 2 * DAY);

    let before = w.home.snapshot();
    let got = w.triage();
    assert_eq!(got["cards"].as_array().unwrap().len(), 2, "{got}");
    assert!(
        before == w.home.snapshot(),
        "triage changed the HOME or project"
    );
}

/// AC-4 (REQ-2, REQ-3): no ledger answers an empty list and makes nothing; a ledger that cannot
/// be read fails and proposes nothing.
#[test]
fn absent_and_unreadable_ledger() {
    let home = TempHome::new();
    let project = home.project("demo");
    let w = World { home, project };
    let before = w.home.snapshot();
    let got = w.triage();
    assert_eq!(got["cards"], json!([]), "{got}");
    assert_eq!(got["ledger"], json!("absent"), "{got}");
    assert!(before == w.home.snapshot(), "triage made something");

    let w = world();
    fs::write(
        ledger::ledger_path(w.home.path(), "demo").unwrap(),
        "this is not a database",
    )
    .unwrap();
    let out = w.triage_output();
    assert_ne!(out.status.code(), Some(0), "an unreadable ledger fails");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(!text.contains("proposal"), "{text}");
}
