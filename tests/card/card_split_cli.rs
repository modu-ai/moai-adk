//! `moai card split` (card C-783): the criteria still open on a card whose head landed move to a
//! new card, and the old card closes on the landing. Every test runs the built binary on a
//! temporary home and a temporary repository whose integration branch is `integ`; nothing here
//! touches the real ledger.
#![cfg(unix)]

use crate::common;
use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
/// The lane that holds the card, and the leader that splits it.
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
/// The reviewer whose PASS verdict the landed head carries.
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const WORKTREE_KEY: &str = "0123456789ab";
const SPEC: &str = "SPEC-20261124-fixture";
const PROFILE: &str = r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture",
    "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"],
    "work_flow": {"flow": "m-flow", "integration_branch": "integ"}}"#;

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

fn git_executable() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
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

/// Asserts exit 0 and a success envelope, and unwraps the result.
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

/// Asserts exit 1 and a refusal; returns its message.
fn refusal(out: &Output) -> String {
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

fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str("filled");
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

fn number(card: &str) -> i64 {
    card.trim_start_matches("C-").parse().unwrap()
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    scripts: tempfile::TempDir,
    c0: String,
}

impl World {
    /// A repository whose first commit holds the fixture SPEC, `integ` at that commit and the
    /// leader session registered.
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        git(&project, &["config", "user.name", "fixture"]);
        git(
            &project,
            &["config", "user.email", "fixture@example.invalid"],
        );
        fs::write(project.join("a.txt"), "a\n").unwrap();
        fs::write(project.join("Cargo.toml"), "[workspace]\n").unwrap();
        let made = home
            .command(&[
                "spec",
                "new",
                "fixture",
                "--title",
                "t",
                "--minimal",
                "--date",
                "2026-11-24",
                "--project",
                project.to_str().unwrap(),
            ])
            .stdin(Stdio::null())
            .output()
            .expect("run moai spec new");
        let spec_rel = result(&made)["path"].as_str().unwrap().to_string();
        let spec_file = project.join(&spec_rel);
        fs::write(&spec_file, filled(&fs::read_to_string(&spec_file).unwrap())).unwrap();
        git(&project, &["add", "a.txt", "Cargo.toml", &spec_rel]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            scripts: tempfile::tempdir().unwrap(),
            c0,
        };
        let out = w.run(
            Some(S_LEAD),
            &[
                "session-register",
                &w.p,
                "--name",
                "leader",
                "--mode",
                "leader",
            ],
        );
        assert_eq!(out.status.code(), Some(0));
        w
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env("MOAI_GIT_BIN", git_executable());
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, PROFILE).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all)
    }

    /// A card in `review` with the criteria `texts`, taken by `S_A`, linked to the fixture SPEC.
    fn review_card(&self, texts: &[&str]) -> String {
        self.review_card_in(texts, false)
    }

    /// [`World::review_card`]; with `dirty` the recorded worktree is a git folder that holds an
    /// uncommitted file, so a reclaim of the card is refused.
    fn review_card_in(&self, texts: &[&str], dirty: bool) -> String {
        let mut args = vec![
            "add",
            "--title",
            "fixture card",
            "--kind",
            "task",
            "--scope",
            "src/fixture/",
        ];
        for text in texts {
            args.extend(["--ac", text]);
        }
        let name = result(&self.card(None, &args))["name"]
            .as_str()
            .unwrap()
            .to_string();
        self.insert_event(
            &name,
            S_LEAD,
            "card.spec",
            &json!({"from": null, "to": SPEC}),
        );
        result(&self.card(None, &["ready", &name]));
        let tree = self.scripts.path().join(&name);
        if dirty {
            fs::create_dir_all(&tree).unwrap();
            git(&tree, &["init", "-q", "-b", "lane"]);
            fs::write(tree.join("unsaved.txt"), "work in progress\n").unwrap();
        }
        let tree = tree.to_str().unwrap();
        result(&self.card(Some(S_A), &["take", &name, "--worktree", tree]));
        result(&self.card(Some(S_A), &["review", &name, "--generation", "1"]));
        name
    }

    fn met(&self, card: &str, seq: i64) {
        let seq = seq.to_string();
        result(&self.card(
            Some(S_A),
            &[
                "criterion",
                card,
                &seq,
                "--generation",
                "1",
                "--met",
                "--evidence",
                "the fixture's evidence",
            ],
        ));
    }

    /// The reservation of the card as a landed review card is left: `released`.
    fn release(&self, card: &str) {
        self.sql(&format!(
            "UPDATE reservation SET status = 'released' WHERE card_id = {}",
            number(card)
        ));
    }

    fn end_lease(&self, card: &str) {
        self.sql(&format!(
            "UPDATE reservation SET lease_until = unixepoch() - 100 WHERE card_id = {}",
            number(card)
        ));
    }

    fn sql(&self, sql: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        conn.execute_batch(sql).unwrap();
    }

    fn insert_event(&self, card: &str, actor: &str, kind: &str, payload: &Value) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, ?4, ?5)",
            rusqlite::params![
                format!("test-event-{rows}"),
                actor,
                number(card),
                kind,
                payload.to_string()
            ],
        )
        .unwrap();
    }

    /// A lane head on the base commit that adds `path`, with the integration branch moved to it:
    /// the head has landed.
    fn landed_head(&self) -> String {
        fs::write(self.project.join("notes.md"), "lane\n").unwrap();
        git(&self.project, &["add", "notes.md"]);
        let message = format!(
            "the lane change\n\nMoai-Spec: {SPEC}\nMoai-Session: {S_A}:{WORKTREE_KEY}\nMoai-Verified: none"
        );
        git(&self.project, &["commit", "-q", "-m", &message]);
        let head = git(&self.project, &["rev-parse", "HEAD"]);
        git(&self.project, &["update-ref", "refs/heads/integ", &head]);
        head
    }

    /// A PASS verdict of `head` by the reviewer that holds the criteria `open` open, as the
    /// landing of a real card carries; a verdict pushes the lease back, so the caller ends it
    /// afterwards.
    fn pass(&self, card: &str, head: &str, open: &[&str]) {
        let mut args = vec![
            "verdict",
            card,
            "--head",
            head,
            "--base",
            &self.c0,
            "--verdict",
            "pass",
            "--tier",
            "0",
            "--evidence",
            "the fixture's evidence",
        ];
        for n in open {
            args.extend(["--open", n]);
        }
        result(&self.card(Some(S_AUD), &args));
    }

    fn split(&self, card: &str, head: &str) -> Output {
        self.card(
            Some(S_LEAD),
            &["split", card, "--head", head, "--by", "leader"],
        )
    }

    fn query<T: rusqlite::types::FromSql>(&self, sql: &str) -> T {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn state(&self, card: &str) -> String {
        self.query(&format!(
            "SELECT state FROM card WHERE card_id = {}",
            number(card)
        ))
    }

    fn cards(&self) -> i64 {
        self.query("SELECT count(*) FROM card")
    }

    /// `(text, status, withdrawn_reason)` of every criterion of the card, in order.
    fn criteria(&self, card: &str) -> Vec<(String, String, Option<String>)> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare(
                "SELECT text, status, withdrawn_reason FROM card_ac WHERE card_id = ?1 \
                 ORDER BY seq",
            )
            .unwrap();
        st.query_map([number(card)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }
}

/// AC-1: the open criteria move to a new draft card, each is withdrawn on the old card with the
/// new card's name, and the old card closes on the landing because one criterion was met.
#[test]
fn split_moves_the_open_criteria_and_closes_the_old_card() {
    let w = World::new();
    let card = w.review_card(&["one", "two", "three"]);
    w.met(&card, 1);
    let head = w.landed_head();
    w.pass(&card, &head, &["2", "3"]);
    w.end_lease(&card);
    let answer = result(&w.split(&card, &head));
    let new = answer["new_card"].as_str().unwrap().to_string();
    assert_eq!(answer["moved"], json!([2, 3]), "{answer}");
    assert_eq!(answer["closed"], json!(true), "{answer}");
    assert_eq!(answer["closed_by"], json!("finish"), "{answer}");
    assert_eq!(w.state(&card), "done");
    let reason = format!("moved to {new}");
    assert_eq!(
        w.criteria(&card),
        vec![
            ("one".into(), "met".into(), None),
            ("two".into(), "withdrawn".into(), Some(reason.clone())),
            ("three".into(), "withdrawn".into(), Some(reason)),
        ]
    );
    assert_eq!(w.state(&new), "draft");
    let texts: Vec<String> = w.criteria(&new).into_iter().map(|c| c.0).collect();
    assert_eq!(texts, ["two", "three"]);
    assert_eq!(w.cards(), 2);
}

/// AC-2: a card none of whose criteria was met cannot close, so it is withdrawn, and the new
/// card carries every criterion. A withdrawal needs a lease that ended, so there is no reclaim
/// and the old criteria stay open on the withdrawn card.
#[test]
fn split_withdraws_a_card_with_no_met_criterion() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    let head = w.landed_head();
    w.end_lease(&card);
    let answer = result(&w.split(&card, &head));
    let new = answer["new_card"].as_str().unwrap().to_string();
    assert_eq!(answer["closed_by"], json!("withdraw"), "{answer}");
    assert_eq!(answer["criteria_left_open"], json!(true), "{answer}");
    assert_eq!(answer["moved"], json!([1, 2]), "{answer}");
    assert_eq!(w.state(&card), "hold");
    assert_eq!(w.state(&new), "draft");
    let texts: Vec<String> = w.criteria(&new).into_iter().map(|c| c.0).collect();
    assert_eq!(texts, ["one", "two"]);
    let statuses: Vec<String> = w.criteria(&card).into_iter().map(|c| c.1).collect();
    assert_eq!(statuses, ["open", "open"]);
    assert_eq!(w.cards(), 2);
}

/// A card none of whose criteria was met and whose lease still runs is refused before any write:
/// no landing record, no new card.
#[test]
fn a_withdrawn_card_with_a_live_lease_moves_nothing() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    let head = w.landed_head();
    let why = refusal(&w.split(&card, &head));
    assert!(why.contains("nothing was moved"), "{why}");
    assert!(why.contains("still runs"), "{why}");
    assert_eq!(w.cards(), 1);
    assert_eq!(w.state(&card), "review");
}

/// AC-3 (the measured case of 2026-12-07, C-507 and C-815): a refused reclaim stops the command.
/// The old worktree holds an uncommitted file, so the reclaim is refused after the landing is
/// recorded: no new card, no withdrawn criterion, and the answer says so. The by-hand run went on
/// with a guessed generation and multiplied the refusals.
#[test]
fn a_refused_reclaim_stops_with_nothing_moved() {
    let w = World::new();
    let card = w.review_card_in(&["one", "two"], true);
    w.met(&card, 1);
    let head = w.landed_head();
    // The close would pass, so the split reaches the reclaim.
    w.pass(&card, &head, &[]);
    w.end_lease(&card);
    let why = refusal(&w.split(&card, &head));
    assert!(
        why.contains("the criteria and the card are unchanged"),
        "{why}"
    );
    assert_eq!(w.cards(), 1);
    assert_eq!(w.state(&card), "review");
    let statuses: Vec<String> = w.criteria(&card).into_iter().map(|c| c.1).collect();
    assert_eq!(statuses, ["met", "open"]);
}

/// AC-3b: a card whose holder's lease still runs is refused by the reclaim, before any write
/// other than the landing record, whoever asks.
#[test]
fn a_live_lease_of_another_session_moves_nothing() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    w.met(&card, 1);
    let head = w.landed_head();
    w.pass(&card, &head, &[]);
    let why = refusal(&w.split(&card, &head));
    assert!(
        why.contains("the criteria and the card are unchanged"),
        "{why}"
    );
    assert_eq!(w.cards(), 1);
    assert_eq!(w.state(&card), "review");
    let statuses: Vec<String> = w.criteria(&card).into_iter().map(|c| c.1).collect();
    assert_eq!(statuses, ["met", "open"]);
}

/// A card with no open criterion has nothing to move: the refusal names `card finish`.
#[test]
fn a_card_without_an_open_criterion_is_sent_to_finish() {
    let w = World::new();
    let card = w.review_card(&["one"]);
    w.met(&card, 1);
    let head = w.landed_head();
    w.end_lease(&card);
    let why = refusal(&w.split(&card, &head));
    assert!(why.contains("card finish"), "{why}");
    assert_eq!(w.cards(), 1);
}

/// A head that is not inside the integration branch refuses before anything moves.
#[test]
fn a_head_outside_the_integration_branch_moves_nothing() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    w.met(&card, 1);
    let head = w.landed_head();
    git(&w.project, &["update-ref", "refs/heads/integ", &w.c0]);
    w.end_lease(&card);
    let why = refusal(&w.split(&card, &head));
    assert!(why.contains("nothing was moved"), "{why}");
    assert_eq!(w.cards(), 1);
    let statuses: Vec<String> = w.criteria(&card).into_iter().map(|c| c.1).collect();
    assert_eq!(statuses, ["met", "open"]);
}

/// AC-1 of SPEC-20261226-landed-card-close (REQ-1): a landed `review` card whose reservation is
/// `released` is split by the leader. The held open criteria move (their holds do not follow,
/// and each dropped hold is recorded), and the old card closes on the landing.
#[test]
fn split_closes_a_landed_review_card_with_a_released_reservation() {
    let w = World::new();
    let card = w.review_card(&["one", "two", "three"]);
    w.met(&card, 1);
    let head = w.landed_head();
    w.pass(&card, &head, &["2", "3"]);
    w.release(&card);
    let answer = result(&w.split(&card, &head));
    let new = answer["new_card"].as_str().unwrap().to_string();
    assert_eq!(answer["moved"], json!([2, 3]), "{answer}");
    assert_eq!(answer["closed"], json!(true), "{answer}");
    assert_eq!(answer["closed_by"], json!("finish"), "{answer}");
    assert_eq!(w.state(&card), "done");
    let reason = format!("moved to {new}");
    assert_eq!(
        w.criteria(&card),
        vec![
            ("one".into(), "met".into(), None),
            ("two".into(), "withdrawn".into(), Some(reason.clone())),
            ("three".into(), "withdrawn".into(), Some(reason)),
        ]
    );
    assert_eq!(w.state(&new), "draft");
    let texts: Vec<String> = w.criteria(&new).into_iter().map(|c| c.0).collect();
    assert_eq!(texts, ["two", "three"]);
    let dropped: i64 = w.query(
        "SELECT count(*) FROM event WHERE kind = 'card.hold_released' \
         AND json_extract(payload, '$.route') = 'moved'",
    );
    assert_eq!(dropped, 2);
}

/// AC-1: a released card with no met criterion is withdrawn and the new card carries them all.
#[test]
fn split_withdraws_a_released_review_card_with_no_met_criterion() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    let head = w.landed_head();
    w.release(&card);
    let answer = result(&w.split(&card, &head));
    let new = answer["new_card"].as_str().unwrap().to_string();
    assert_eq!(answer["closed_by"], json!("withdraw"), "{answer}");
    assert_eq!(answer["moved"], json!([1, 2]), "{answer}");
    assert_eq!(w.state(&card), "hold");
    let texts: Vec<String> = w.criteria(&new).into_iter().map(|c| c.0).collect();
    assert_eq!(texts, ["one", "two"]);
}

/// AC-2 (REQ-2): a released card with no met criterion is withdrawn, not closed, so no close
/// asks who calls; the split itself refuses a `--by` other than the leader.
#[test]
fn a_released_split_is_the_leaders_alone() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    let head = w.landed_head();
    w.release(&card);
    let events: i64 = w.query("SELECT count(*) FROM event");
    let why = refusal(&w.card(
        Some(S_A),
        &["split", &card, "--head", &head, "--by", "agent"],
    ));
    assert!(why.contains("only the leader splits"), "{why}");
    assert_eq!(w.cards(), 1);
    assert_eq!(w.query::<i64>("SELECT count(*) FROM event"), events);
}

/// AC-2 (REQ-2): every gate refuses a split of a released card before the first write: not the
/// leader, a head outside the integration branch, no PASS verdict, a card HOLD and a held `met`
/// criterion.
#[test]
fn a_refused_split_of_a_released_card_writes_nothing() {
    let cases = ["not leader", "not landed", "no verdict", "hold", "held met"];
    for case in cases {
        let w = World::new();
        let card = w.review_card(&["one", "two"]);
        w.met(&card, 1);
        let head = w.landed_head();
        match case {
            "no verdict" => {}
            "held met" => w.pass(&card, &head, &["1"]),
            _ => w.pass(&card, &head, &[]),
        }
        w.release(&card);
        if case == "not landed" {
            git(&w.project, &["update-ref", "refs/heads/integ", &w.c0]);
        }
        if case == "hold" {
            // `card hold` takes no `review` card, so the HOLD is the event it writes.
            w.insert_event(
                &card,
                S_LEAD,
                "card.hold",
                &json!({"category": "money", "reason": "waiting", "by": "leader"}),
            );
        }
        let state = w.state(&card);
        let events: i64 = w.query("SELECT count(*) FROM event");
        let out = if case == "not leader" {
            w.card(
                Some(S_A),
                &["split", &card, "--head", &head, "--by", "leader"],
            )
        } else {
            w.split(&card, &head)
        };
        let why = refusal(&out);
        assert_eq!(w.cards(), 1, "{case}: {why}");
        assert_eq!(w.state(&card), state, "{case}: {why}");
        assert_eq!(
            w.query::<i64>("SELECT count(*) FROM event"),
            events,
            "{case}: {why}"
        );
        let statuses: Vec<String> = w.criteria(&card).into_iter().map(|c| c.1).collect();
        assert_eq!(statuses, ["met", "open"], "{case}: {why}");
    }
}

/// Card C-1215: a run that stops after the new card was added leaves it behind; the next run
/// moves the criteria to that card and adds no second one. Here the withdrawal of the old card
/// fails once (a released card with no met criterion).
#[test]
fn a_rerun_after_a_failed_withdrawal_reuses_the_new_card() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    let head = w.landed_head();
    w.release(&card);
    w.sql(
        "CREATE TRIGGER injected BEFORE INSERT ON event WHEN NEW.kind = 'card.withdraw' \
         BEGIN SELECT RAISE(ABORT, 'injected'); END;",
    );
    let why = refusal(&w.split(&card, &head));
    assert!(why.contains("is not closed"), "{why}");
    assert_eq!(w.cards(), 2);
    w.sql("DROP TRIGGER injected;");

    let answer = result(&w.split(&card, &head));
    assert_eq!(w.cards(), 2, "{answer}");
    assert_eq!(answer["reused"], json!(true), "{answer}");
    assert_eq!(w.state(&card), "hold");
}

/// The same for a run that stops between two withdrawals of criteria: the criteria still open
/// move to the card the first run added.
#[test]
fn a_rerun_after_a_partial_move_reuses_the_new_card() {
    let w = World::new();
    let card = w.review_card(&["one", "two", "three"]);
    w.met(&card, 1);
    let head = w.landed_head();
    w.pass(&card, &head, &["2", "3"]);
    w.end_lease(&card);
    w.sql(&format!(
        "CREATE TRIGGER injected BEFORE UPDATE ON card_ac WHEN NEW.card_id = {} AND NEW.seq = 3 \
         AND NEW.status = 'withdrawn' BEGIN SELECT RAISE(ABORT, 'injected'); END;",
        number(&card)
    ));
    let why = refusal(&w.split(&card, &head));
    assert!(why.contains("run the same command again"), "{why}");
    assert_eq!(w.cards(), 2);
    w.sql("DROP TRIGGER injected;");

    let answer = result(&w.split(&card, &head));
    assert_eq!(w.cards(), 2, "{answer}");
    assert_eq!(answer["reused"], json!(true), "{answer}");
    assert_eq!(answer["moved"], json!([3]), "{answer}");
    assert_eq!(w.state(&card), "done");
    let new = answer["new_card"].as_str().unwrap().to_string();
    let texts: Vec<String> = w.criteria(&new).into_iter().map(|c| c.0).collect();
    assert_eq!(texts, ["two", "three"]);
}

/// Card C-1215: a card whose lease ended and whose head carries no PASS verdict cannot close, so
/// the split is refused before it adds a card or moves a criterion.
#[test]
fn a_split_the_close_would_refuse_adds_no_card() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    w.met(&card, 1);
    let head = w.landed_head();
    w.end_lease(&card);
    let events: i64 = w.query("SELECT count(*) FROM event");
    let why = refusal(&w.split(&card, &head));
    assert!(why.contains("nothing was moved"), "{why}");
    assert_eq!(w.cards(), 1, "{why}");
    assert_eq!(w.state(&card), "review");
    assert_eq!(
        w.query::<i64>("SELECT count(*) FROM event"),
        events,
        "{why}"
    );
    let statuses: Vec<String> = w.criteria(&card).into_iter().map(|c| c.1).collect();
    assert_eq!(statuses, ["met", "open"]);
}

/// Card C-1215: only a card `card split` recorded as split from this one is reused; a card whose
/// text only reads like one takes no criterion.
#[test]
fn a_card_that_only_reads_like_a_split_is_not_reused() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    let head = w.landed_head();
    w.release(&card);
    let texts = ["one".to_string(), "two".to_string()];
    let body = format!("Split from {card} after its head {} landed.", &head[..12]);
    moai_cli::card::command::add(
        &w.project,
        w.home.path(),
        &moai_cli::card::command::AddRequest {
            title: "reads like a split",
            body: &body,
            kind: None,
            priority: None,
            scope: &[],
            criteria: &texts,
            by: Some("someone"),
        },
    )
    .unwrap();

    let answer = result(&w.split(&card, &head));
    assert_eq!(answer["reused"], json!(false), "{answer}");
    assert_eq!(w.cards(), 3, "{answer}");
}

/// Card C-1215: a split card that no longer holds a criterion as open takes it from no rerun; the
/// run is refused with nothing moved.
#[test]
fn a_rerun_is_refused_when_the_split_card_no_longer_holds_a_criterion_open() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    let head = w.landed_head();
    w.release(&card);
    w.sql(
        "CREATE TRIGGER injected BEFORE INSERT ON event WHEN NEW.kind = 'card.withdraw' \
         BEGIN SELECT RAISE(ABORT, 'injected'); END;",
    );
    refusal(&w.split(&card, &head));
    w.sql(
        "DROP TRIGGER injected; \
         UPDATE card_ac SET status = 'withdrawn', withdrawn_reason = 'dropped' \
         WHERE card_id = 2 AND seq = 1;",
    );

    let why = refusal(&w.split(&card, &head));
    assert!(why.contains("C-2 was already split from C-1"), "{why}");
    assert!(why.contains("nothing was moved"), "{why}");
    assert_eq!(w.cards(), 2, "{why}");
    assert_eq!(w.state(&card), "review");
}

/// Card C-1215: a split card that is already done is not given criteria again; the rerun is
/// refused and adds no second card.
#[test]
fn a_rerun_is_refused_when_the_split_card_is_done() {
    let w = World::new();
    let card = w.review_card(&["one", "two"]);
    let head = w.landed_head();
    w.release(&card);
    w.sql(
        "CREATE TRIGGER injected BEFORE INSERT ON event WHEN NEW.kind = 'card.withdraw' \
         BEGIN SELECT RAISE(ABORT, 'injected'); END;",
    );
    refusal(&w.split(&card, &head));
    // The split card is worked and closed: the ledger asks for met criteria, a landing record
    // and the state steps up to `done`.
    w.insert_event("C-2", "leader", "card.landed", &json!({}));
    w.sql(
        "DROP TRIGGER injected; \
         UPDATE card_ac SET status = 'met', evidence_ref = 'checked' WHERE card_id = 2; \
         UPDATE card SET state = 'ready' WHERE card_id = 2; \
         UPDATE card SET state = 'active' WHERE card_id = 2; \
         UPDATE card SET state = 'review' WHERE card_id = 2; \
         UPDATE card SET state = 'done', closed_at = unixepoch() WHERE card_id = 2;",
    );

    let why = refusal(&w.split(&card, &head));
    assert!(why.contains("is done"), "{why}");
    assert_eq!(w.cards(), 2, "{why}");
    assert_eq!(w.state(&card), "review");
}
