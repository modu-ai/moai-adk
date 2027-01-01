//! A lane pulls its next card itself (SPEC-20261211-lane-self-pull): with a live leader entry
//! registered, `card next` points a lane that handed a card in at the card it can take, names a
//! card the leader offered to it before the ready order, and every refusal of `card take`
//! (the work-in-progress limit, a HOLD, a prerequisite) stays as it is.
//!
//! Every command runs against a temporary HOME and a temporary git repository; the real home
//! folder and the real session registry are never read or written.
#![cfg(unix)]

// check-affected: when-changed src/card/work.rs
use crate::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger::{self, workflow};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";

/// A well-formed host session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

fn profile(wip_limit: Option<u32>) -> Vec<u8> {
    let limit = wip_limit.map_or(String::new(), |n| format!(", \"wip_limit\": {n}"));
    format!(
        "{{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {{\"flow\": \"m-flow\", \"integration_branch\": \"integ\"{limit}}}}}"
    )
    .into_bytes()
}

struct World {
    home: TempHome,
    project: PathBuf,
}

/// A project with a live leader entry `leader-1` (the session `sid(9)`) registered.
fn world(wip_limit: Option<u32>) -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git_in(&project, &["add", "-A"]);
    git_in(&project, &["commit", "-q", "-m", "first"]);
    git_in(&project, &["switch", "-q", "-c", "integ"]);
    let cfg = moai_cli::state_root::path(&project, "project.yaml");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(&cfg, profile(wip_limit)).unwrap();
    let w = World { home, project };
    result(&w.register("leader-1", &sid(9), &["--mode", "leader"]));
    w
}

impl World {
    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project);
        cmd.env("MOAI_TEST_MACHINE", "cpu_cores=64,load1=0");
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(session, &all)
    }

    /// `moai card next <project>` as `session`.
    fn next(&self, session: &str) -> Output {
        self.run(
            Some(session),
            &["card", "next", self.project.to_str().unwrap()],
        )
    }

    fn register(&self, name: &str, session: &str, extra: &[&str]) -> Output {
        let mut args = vec![
            "session-register",
            self.project.to_str().unwrap(),
            "--name",
            name,
        ];
        args.extend_from_slice(extra);
        self.run(Some(session), &args)
    }

    /// A lane entry of the session registry, as `session-register` writes it.
    fn lane(&self, name: &str, session: &str) {
        result(&self.register(name, session, &[]));
    }

    /// A ready card with one criterion, its own write scope and `priority`; returns its name.
    fn ready_card_with(&self, scope: &str, priority: &str) -> String {
        let added = result(&self.card(
            None,
            &[
                "add",
                "--title",
                "t",
                "--scope",
                scope,
                "--ac",
                "one",
                "--priority",
                priority,
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        name
    }

    fn ready_card(&self, scope: &str) -> String {
        self.ready_card_with(scope, "p2")
    }

    fn take(&self, session: &str, card: &str) -> Output {
        self.card(Some(session), &["take", card])
    }

    /// `n` cards taken by `session`, each in `active`.
    fn working(&self, session: &str, n: usize) -> Vec<String> {
        (0..n)
            .map(|i| {
                let card = self.ready_card(&format!("src/w{i}/"));
                result(&self.take(session, &card));
                card
            })
            .collect()
    }

    /// `card review <card> --generation 1` as `session`: the card is handed in.
    fn review(&self, session: &str, card: &str) {
        result(&self.card(Some(session), &["review", card, "--generation", "1"]));
    }

    /// `card offer <card> --generation 1 --to <to>` (plus `extra`) as `session`.
    fn offer(&self, session: &str, card: &str, extra: &[&str]) -> Output {
        let mut args = vec!["offer", card, "--generation", "1"];
        args.extend_from_slice(extra);
        self.card(Some(session), &args)
    }

    fn sql(&self, statement: &str) {
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(statement)?;
            Ok(())
        })
        .unwrap();
    }

    fn events(&self) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap()
    }
}

fn card_id(card: &str) -> i64 {
    card.trim_start_matches("C-").parse().unwrap()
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

fn refusal(out: &Output) -> (String, String) {
    assert_eq!(
        out.status.code(),
        Some(1),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    (
        v["error"]["kind"].as_str().unwrap().to_string(),
        v["error"]["message"].as_str().unwrap().to_string(),
    )
}

/// The card `card next` of `session` points at, and why.
fn pointed(w: &World, session: &str) -> (Value, Value) {
    let got = result(&w.next(session));
    (got["next"].clone(), got["next_is"].clone())
}

/// AC-1 (REQ-1): a lane that handed a card in (state `review`, reservation still held) is pointed
/// at the ready card instead of the card it handed in, the handed-in card stays in `mine`, and
/// the take of the ready card goes through while the leader entry is registered.
#[test]
fn handed_in_lane_is_pointed_at_the_ready_card_and_takes_it() {
    let w = world(None);
    w.lane("agent-1", &sid(1));
    let a = w.working(&sid(1), 1).remove(0);
    let b = w.ready_card("src/b/");
    w.review(&sid(1), &a);

    let got = result(&w.next(&sid(1)));
    assert_eq!(got["next"], json!(b), "{got}");
    assert_eq!(got["next_is"], json!("ready"), "{got}");
    let mine = got["mine"].as_array().unwrap();
    let held = mine
        .iter()
        .find(|m| m["name"] == json!(a))
        .unwrap_or_else(|| panic!("{a} left `mine`: {got}"));
    assert_eq!(held["state"], json!("review"), "{got}");

    result(&w.take(&sid(1), &b));
}

/// AC-1 (REQ-1): a card in work that the session holds comes before a card in review that sorts
/// first.
#[test]
fn an_active_card_in_hand_comes_before_a_review_card_that_sorts_first() {
    let w = world(Some(4));
    w.lane("agent-1", &sid(1));
    let held = w.working(&sid(1), 2);
    w.review(&sid(1), &held[0]);

    let (next, next_is) = pointed(&w, &sid(1));
    assert_eq!(next, json!(held[1]));
    assert_eq!(next_is, json!("mine"));
}

/// AC-1 (REQ-1): a lane with only a card in review in hand and no ready card is pointed at
/// nothing.
#[test]
fn only_a_review_card_in_hand_and_nothing_ready_names_nothing() {
    let w = world(None);
    w.lane("agent-1", &sid(1));
    let a = w.working(&sid(1), 1).remove(0);
    w.review(&sid(1), &a);

    let (next, next_is) = pointed(&w, &sid(1));
    assert_eq!(next, Value::Null);
    assert_eq!(next_is, Value::Null);
}

/// AC-3 (REQ-3): at the work-in-progress limit a lane whose cards are all in review is told
/// `limit` and no card, and the take of the ready card refuses as it does today.
#[test]
fn at_the_limit_a_lane_with_only_review_cards_is_told_limit_and_take_refuses() {
    let w = world(None);
    w.lane("agent-1", &sid(1));
    for card in w.working(&sid(1), 2) {
        w.review(&sid(1), &card);
    }
    let ready = w.ready_card("src/ready/");

    let got = result(&w.next(&sid(1)));
    assert_eq!(got["wip"]["at_limit"], json!(true), "{got}");
    assert_eq!(got["next_is"], json!("limit"), "{got}");
    assert_eq!(got["next"], Value::Null, "{got}");

    let (kind, message) = refusal(&w.take(&sid(1), &ready));
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("work-in-progress limit"), "{message}");
}

/// AC-3 (REQ-3): a card on HOLD and a card with an unfinished prerequisite are skipped by
/// `card next` with their reasons and refused by `card take`, as before; the free card is the
/// one `next` points at.
#[test]
fn hold_and_prerequisite_still_refuse_take_and_next_skips_them() {
    let w = world(None);
    w.lane("agent-1", &sid(1));
    let held = w.ready_card("src/held/");
    let waits = w.ready_card("src/waits/");
    let first = w.ready_card("src/first/");
    {
        let mut l = ledger::open_write(w.home.path(), "demo").unwrap();
        let by = sid(9);
        workflow::hold(
            &mut l,
            card_id(&held),
            "secret",
            "token not issued",
            "leader",
            Some(by.as_str()),
        )
        .unwrap();
        workflow::add_prerequisite(
            &mut l,
            card_id(&waits),
            card_id(&first),
            "leader",
            Some(by.as_str()),
        )
        .unwrap();
    }

    let got = result(&w.next(&sid(1)));
    let reason = |card: &str| -> Value {
        got["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == json!(card))
            .unwrap_or_else(|| panic!("{card} is not skipped: {got}"))["reason"]
            .clone()
    };
    assert_eq!(reason(&held), json!("hold"), "{got}");
    assert_eq!(reason(&waits), json!("prerequisite"), "{got}");
    assert_eq!(got["next"], json!(first), "{got}");
    assert_eq!(got["next_is"], json!("ready"), "{got}");

    let (kind, message) = refusal(&w.take(&sid(1), &held));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("is on HOLD"), "{message}");
    let (kind, message) = refusal(&w.take(&sid(1), &waits));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("waits for"), "{message}");
    assert!(message.contains(&first), "{message}");
}

/// The session that holds the offered card: a lane, since the leader holds none
/// (SPEC-20270101-leader-contract REQ-6).
fn offerer() -> String {
    sid(8)
}

/// Two lanes (limit 4 in all) and the leader; `offerer()` holds the card P and offers
/// it to `sid(1)`; R is a ready card of better priority. Returns the world, P and R, after
/// checking that `card next` of `sid(1)` names the offer.
#[track_caller]
fn offered_world() -> (World, String, String) {
    let w = world(Some(4));
    w.lane("agent-1", &sid(1));
    w.lane("agent-2", &sid(2));
    let p = w.ready_card("src/p/");
    result(&w.take(&offerer(), &p));
    let r = w.ready_card_with("src/r/", "p0");
    result(&w.offer(&offerer(), &p, &["--to", &sid(1)]));
    let (next, next_is) = pointed(&w, &sid(1));
    assert_eq!((next, next_is), (json!(p), json!("offered")));
    (w, p, r)
}

/// AC-2 (REQ-2): the offer to this lane is named before the ready card, in `offered` with the
/// reservation row it would take over; another lane does not see it; `card next` writes no
/// event; after the accept the card is the lane's own (`mine`) and `offered` is empty.
#[test]
fn an_offer_to_this_lane_is_named_before_ready_and_accept_makes_it_mine() {
    let w = world(Some(4));
    w.lane("agent-1", &sid(1));
    w.lane("agent-2", &sid(2));
    let p = w.ready_card("src/p/");
    result(&w.take(&offerer(), &p));
    let r = w.ready_card_with("src/r/", "p0");
    assert_eq!(pointed(&w, &sid(1)), (json!(r), json!("ready")));
    result(&w.offer(&offerer(), &p, &["--to", &sid(1)]));
    let events = w.events();

    let got = result(&w.next(&sid(1)));
    assert_eq!(got["next"], json!(p), "{got}");
    assert_eq!(got["next_is"], json!("offered"), "{got}");
    let offered = got["offered"]
        .as_array()
        .unwrap_or_else(|| panic!("no `offered` list: {got}"));
    assert_eq!(offered.len(), 1, "{got}");
    let row = &offered[0];
    assert_eq!(row["name"], json!(p), "{got}");
    assert_eq!(row["card_id"], json!(card_id(&p)), "{got}");
    assert_eq!(row["generation"], json!(1), "{got}");
    assert_eq!(row["holder"], json!(offerer()), "{got}");
    assert!(row["valid_until"].is_i64(), "{got}");
    for key in [
        "status",
        "acquired_at",
        "lease_until",
        "worktree",
        "branch",
        "write_scope",
    ] {
        assert!(row.get(key).is_some(), "the row has no `{key}`: {got}");
    }

    let other = result(&w.next(&sid(2)));
    assert_eq!(other["offered"], json!([]), "{other}");
    assert_eq!(other["next"], json!(r), "{other}");
    assert_eq!(w.events(), events, "`card next` wrote an event");

    result(&w.card(Some(&sid(1)), &["accept", &p, "--generation", "1"]));
    let after = result(&w.next(&sid(1)));
    assert_eq!(after["next"], json!(p), "{after}");
    assert_eq!(after["next_is"], json!("mine"), "{after}");
    assert_eq!(after["offered"], json!([]), "{after}");
}

/// The offer is gone for `sid(1)`: nothing in `offered`, and the ready card R is what `card next`
/// points at.
#[track_caller]
fn assert_back_to_ready(w: &World, r: &str) {
    let got = result(&w.next(&sid(1)));
    assert_eq!(got["offered"], json!([]), "{got}");
    assert_eq!(got["next"], json!(r), "{got}");
    assert_eq!(got["next_is"], json!("ready"), "{got}");
}

/// AC-2 (REQ-2): a cancelled offer is no longer named.
#[test]
fn a_cancelled_offer_is_not_named() {
    let (w, p, r) = offered_world();
    result(&w.offer(&offerer(), &p, &["--cancel"]));
    assert_back_to_ready(&w, &r);
}

/// AC-2 (REQ-2): an offer whose validity ran out is no longer named. The newest `card.offer` is
/// copied with `valid_until` in the past (the event table is append-only).
#[test]
fn an_expired_offer_is_not_named() {
    let (w, p, r) = offered_world();
    w.sql(&format!(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         SELECT event_key || '-ran-out', unixepoch(), actor, card_id, kind, \
                json_set(payload, '$.valid_until', unixepoch() - 5) \
         FROM event WHERE card_id = {} AND kind = 'card.offer' \
         ORDER BY event_id DESC LIMIT 1",
        card_id(&p)
    ));
    assert_back_to_ready(&w, &r);
}

/// AC-2 (REQ-2): a newer offer of the same card to another session replaces the earlier one: the
/// first target no longer sees it, the new target does.
#[test]
fn a_newer_offer_to_another_session_replaces_it() {
    let (w, p, r) = offered_world();
    result(&w.offer(&offerer(), &p, &["--to", &sid(2)]));
    assert_back_to_ready(&w, &r);
    let got = result(&w.next(&sid(2)));
    assert_eq!(got["next"], json!(p), "{got}");
    assert_eq!(got["next_is"], json!("offered"), "{got}");
}

/// AC-2 (REQ-2): an offer whose holder's lease ended is no longer named (the accept would be
/// refused, so the lane is not pointed at it).
#[test]
fn an_offer_of_a_holder_whose_lease_ended_is_not_named() {
    let (w, p, r) = offered_world();
    w.sql(&format!(
        "UPDATE reservation SET lease_until = unixepoch() - 5 \
         WHERE card_id = {} AND status IN ('held', 'held_for_review')",
        card_id(&p)
    ));
    assert_back_to_ready(&w, &r);
}

/// AC-2 (REQ-2): an offer of an old generation is no longer named: after a handoff the card has
/// moved on and the offer names a reservation that is gone.
#[test]
fn an_offer_of_an_old_generation_is_not_named() {
    let (w, p, r) = offered_world();
    result(&w.card(
        Some(&offerer()),
        &["handoff", &p, "--generation", "1", "--to", &sid(3)],
    ));
    assert_back_to_ready(&w, &r);
}

/// AC-2 (REQ-2): an offered card that is in review is listed in `offered`, but `card next` does
/// not point at it.
#[test]
fn an_offer_of_a_review_card_is_listed_but_not_named() {
    let (w, p, r) = offered_world();
    w.review(&offerer(), &p);
    let got = result(&w.next(&sid(1)));
    let offered = got["offered"]
        .as_array()
        .unwrap_or_else(|| panic!("no `offered` list: {got}"));
    assert_eq!(offered.len(), 1, "{got}");
    assert_eq!(offered[0]["name"], json!(p), "{got}");
    assert_eq!(got["next"], json!(r), "{got}");
    assert_ne!(got["next_is"], json!("offered"), "{got}");
}

/// AC-2 (REQ-2): an offer is named even when the lane is at the work-in-progress limit: the card
/// is already counted, so accepting it adds no work.
#[test]
fn an_offer_is_named_even_at_the_limit() {
    let w = world(None);
    w.lane("agent-1", &sid(1));
    let a = w.working(&sid(1), 1).remove(0);
    w.review(&sid(1), &a);
    let p = w.ready_card("src/p/");
    result(&w.take(&offerer(), &p));
    result(&w.offer(&offerer(), &p, &["--to", &sid(1)]));

    let got = result(&w.next(&sid(1)));
    assert_eq!(got["wip"]["at_limit"], json!(true), "{got}");
    assert_eq!(got["next"], json!(p), "{got}");
    assert_eq!(got["next_is"], json!("offered"), "{got}");
}
