//! `moai card land-queue` (SPEC-20261207-lean-checks-auto-landing REQ-4 to REQ-8): the leader's
//! one command picks the heads of the cards in review, groups them 2 to 8 at a time and lands each
//! group through the batch. The tests run the real binary on a temporary project, a temporary
//! HOME and a recording check script; the integration branch is a local ref of the fixture and no
//! user state is read or written.
#![cfg(unix)]

use super::card_land_batch_cli::{git, names, World, CHECK, S_LEAD};
use crate::common;
use serde_json::{json, Value};
use std::fs;
use std::process::Output;

const S_OTHER: &str = "aaaaaaaa-0000-4000-8000-00000000000a";

/// The answer envelope of a `card land-queue` call.
fn answer(out: &Output) -> Value {
    super::card_land_batch_cli::result(out)
}

/// The text a call printed on both streams.
fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// `n` cards in review, each with its own lane head and a PASS of that head.
fn many(w: &World, n: usize) -> Vec<(String, String)> {
    (0..n)
        .map(|i| {
            let card = w.review_card(&format!("apps/{i}/"));
            let head = w.lane(&format!("notes/{i}.md"), "ok\n");
            w.pass(&card, &head);
            (card, head)
        })
        .collect()
}

fn events_in_ledger(w: &World) -> i64 {
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    conn.query_row("SELECT count(*) FROM event", [], |r| r.get(0))
        .expect("count events")
}

fn queue(w: &World, session: Option<&str>, extra: &[&str], check: &std::path::Path) -> Output {
    let mut args = vec!["land-queue", "--by", "leader"];
    args.extend_from_slice(extra);
    w.card_with(session, &args, Some(check))
}

/// AC-3 (REQ-4, REQ-7): three qualifying heads land as one group with one check, each by the
/// landing's own compare-and-swap, and their cards close.
#[test]
fn qualifying_heads_land_as_one_batch_through_card_land() {
    let w = World::new();
    let cards = many(&w, 3);
    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(
        names(&r["landed"]),
        cards.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert_eq!(r["groups"].as_array().unwrap().len(), 1, "{r}");
    assert!(r["exceptions"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["waiting"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    assert_eq!(r["writes"], json!(true), "{r}");
    // One wide check, on the range from the tip to the last join.
    let ranges = w.ranges();
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    for (card, head) in &cards {
        assert!(w.is_ancestor(head, &w.integ()), "{head}");
        assert_eq!(w.state(card), "done", "{card}");
    }
}

/// AC-4 (REQ-5, REQ-8): a head that does not qualify is an exception with its card and a reason
/// and does not stop the rest; `--preflight` writes nothing.
#[test]
fn a_head_that_does_not_qualify_is_an_exception_and_preflight_writes_nothing() {
    let w = World::new();
    let good = many(&w, 2);
    // No verdict at all.
    let silent = w.review_card("apps/silent/");
    // The newest verdict is a FAIL.
    let failed = w.review_card("apps/failed/");
    let failed_head = w.lane("notes/failed.md", "x\n");
    w.verdict_row(&failed, &w.verdict(&failed_head, "fail", 0));
    // A tier 2 PASS that carries no check receipt.
    let bare = w.review_card("apps/bare/");
    let bare_head = w.lane("notes/bare.md", "x\n");
    let mut payload = w.verdict(&bare_head, "pass", 2);
    payload.as_object_mut().unwrap().remove("receipt");
    w.verdict_row(&bare, &payload);

    let check = w.script("check.sh", CHECK);
    let before_events = events_in_ledger(&w);
    let before_tip = w.integ();
    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    assert_eq!(r["preflight"], json!(true), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    let excepted: Vec<String> = names(&r["exceptions"]);
    for card in [&silent, &failed, &bare] {
        assert!(excepted.contains(card), "{card} in {r}");
    }
    for e in r["exceptions"].as_array().unwrap() {
        assert!(
            !e["reason"].as_str().unwrap_or("").is_empty(),
            "every exception says why: {e}"
        );
    }
    // The queue's own step names the two causes it reads from the ledger, before the batch is
    // asked, so a card whose verdict is missing or a FAIL never reaches the batch.
    let reason = |card: &str| -> String {
        r["exceptions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["card"] == json!(card))
            .map(|e| e["reason"].as_str().unwrap().to_string())
            .unwrap_or_else(|| panic!("{card} in {r}"))
    };
    assert!(reason(&silent).starts_with("no_verdict:"), "{r}");
    assert!(reason(&failed).starts_with("verdict_fail:"), "{r}");
    assert!(
        r["groups"].as_array().unwrap().iter().all(|g| {
            let cards = g["cards"].as_array().unwrap();
            !cards.iter().any(|c| {
                let c = c.as_str().unwrap();
                c.starts_with(&format!("{silent}=")) || c.starts_with(&format!("{failed}="))
            })
        }),
        "neither card is asked of the batch: {r}"
    );
    for (card, _) in &good {
        assert!(!excepted.contains(card), "{card} qualifies: {r}");
    }
    // Nothing was written: no ledger row, no moved ref, no check, no state change.
    assert_eq!(events_in_ledger(&w), before_events);
    assert_eq!(w.integ(), before_tip);
    assert!(w.ranges().is_empty(), "no check ran");
    for (card, _) in &good {
        assert_eq!(w.state(card), "review", "{card}");
    }

    // The real run lands the two that qualify and reports the same exceptions.
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(
        names(&r["landed"]),
        good.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    let excepted: Vec<String> = names(&r["exceptions"]);
    for card in [&silent, &failed, &bare] {
        assert!(excepted.contains(card), "{card} in {r}");
        assert_eq!(w.state(card), "review", "{card}");
    }
}

/// A card with a HOLD in force is an exception whose reason names the hold.
#[test]
fn a_card_on_hold_is_an_exception_that_names_the_hold() {
    let w = World::new();
    let cards = many(&w, 3);
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    let id: i64 = cards[2].0.trim_start_matches("C-").parse().unwrap();
    conn.execute(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES ('test-hold-1', unixepoch(), ?1, ?2, 'card.hold', ?3)",
        rusqlite::params![
            S_LEAD,
            id,
            json!({"category": "decision", "reason": "waits for the user", "by": "leader"})
                .to_string()
        ],
    )
    .unwrap();
    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    let held = r["exceptions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["card"] == json!(cards[2].0))
        .unwrap_or_else(|| panic!("{r}"));
    assert!(
        held["reason"].as_str().unwrap().starts_with("hold:"),
        "{held}"
    );
    assert!(
        held["reason"]
            .as_str()
            .unwrap()
            .contains("waits for the user"),
        "{held}"
    );
}

/// AC-5 (REQ-6): the queue is the leader's: a session with no id, a session that is not the
/// registered leader and a call that does not say `--by leader` are all refused before anything
/// is read or written.
#[test]
fn only_the_leader_runs_it() {
    let w = World::new();
    let cards = many(&w, 2);
    let check = w.script("check.sh", CHECK);
    let tip = w.integ();
    for (session, args) in [
        (None, vec!["land-queue", "--by", "leader"]),
        (Some(S_OTHER), vec!["land-queue", "--by", "leader"]),
        (Some(S_LEAD), vec!["land-queue", "--by", "agent"]),
        (
            Some(S_OTHER),
            vec!["land-queue", "--by", "leader", "--preflight"],
        ),
    ] {
        let out = w.card_with(session, &args, Some(&check));
        let text = said(&out);
        assert!(!out.status.success(), "{args:?} {text}");
        assert!(text.contains("card land-queue refused"), "{args:?} {text}");
    }
    assert_eq!(w.integ(), tip);
    assert!(w.ranges().is_empty(), "no check ran");
    for (card, _) in &cards {
        assert_eq!(w.state(card), "review", "{card}");
    }
}

/// A head that qualifies alone has no partner: a batch is 2 to 8 heads and a single landing skips
/// the wide check, so it waits and is named.
#[test]
fn a_single_head_waits_for_a_partner() {
    let w = World::new();
    let cards = many(&w, 1);
    let check = w.script("check.sh", CHECK);
    let tip = w.integ();
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["waiting"][0]["card"], json!(cards[0].0), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(w.integ(), tip);
    assert_eq!(w.state(&cards[0].0), "review");
}

/// Nothing in review: nothing lands and the answer says so.
#[test]
fn nothing_in_review_lands_nothing_and_says_so() {
    let w = World::new();
    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["queued"].as_array().unwrap().is_empty(), "{r}");
    assert!(
        r["note"].as_str().unwrap().contains("nothing qualifies"),
        "{r}"
    );
}

/// Five heads fit one batch of up to 8: one group, one check.
#[test]
fn five_heads_land_as_one_group() {
    let w = World::new();
    let cards = many(&w, 5);
    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    let groups = r["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 1, "{r}");
    assert_eq!(groups[0]["cards"].as_array().unwrap().len(), 5, "{r}");
    assert_eq!(
        names(&r["landed"]),
        cards.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert_eq!(w.ranges().len(), 1, "one check for the one group");
}

/// Nine heads exceed one batch of 8: two groups of 5 and 4, never 8 and 1, each with its own check.
#[test]
fn nine_heads_land_as_a_group_of_five_and_a_group_of_four() {
    let w = World::new();
    let cards = many(&w, 9);
    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    let groups = r["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2, "{r}");
    assert_eq!(groups[0]["cards"].as_array().unwrap().len(), 5, "{r}");
    assert_eq!(groups[1]["cards"].as_array().unwrap().len(), 4, "{r}");
    assert_eq!(
        names(&r["landed"]),
        cards.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert_eq!(w.ranges().len(), 2, "one check per group");
}

/// SPEC-20261213-land-queue-tip-only AC-1 (REQ-1 to REQ-3): a head the tip already holds is named
/// under `landed_open`, is in no group and no exception, and `--preflight` writes nothing for it;
/// the real run lands the others and leaves the held card in review.
#[test]
fn a_head_the_tip_holds_is_reported_open_and_never_grouped() {
    let w = World::new();
    let good = many(&w, 2);
    let held = w.review_card("apps/held/");
    let h_held = w.lane("notes/held.md", "ok\n");
    w.pass(&held, &h_held);
    git(&w.project, &["update-ref", "refs/heads/integ", &h_held]);
    let check = w.script("check.sh", CHECK);
    let before_events = events_in_ledger(&w);
    let before_tip = w.integ();

    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    assert_eq!(names(&r["landed_open"]), vec![held.clone()], "{r}");
    assert_eq!(r["landed_open"][0]["head"], json!(h_held), "{r}");
    assert!(!names(&r["exceptions"]).contains(&held), "{r}");
    for g in r["groups"].as_array().unwrap() {
        let in_group = g["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c.as_str().unwrap().starts_with(&format!("{held}=")));
        assert!(!in_group, "the held card is in no group: {r}");
    }
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(events_in_ledger(&w), before_events);
    assert_eq!(w.integ(), before_tip);
    assert!(w.ranges().is_empty(), "no check ran");

    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(
        names(&r["landed"]),
        good.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert_eq!(names(&r["landed_open"]), vec![held.clone()], "{r}");
    assert_eq!(w.state(&held), "review", "the queue never closes it");
}

/// When every head that qualifies is already in the tip, the answer says nothing is left to land
/// and points at `landed_open`, not at an empty review column.
#[test]
fn when_every_head_is_in_the_tip_the_note_names_the_open_list() {
    let w = World::new();
    let held = many(&w, 1);
    git(&w.project, &["update-ref", "refs/heads/integ", &held[0].1]);
    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    assert_eq!(names(&r["landed_open"]), vec![held[0].0.clone()], "{r}");
    assert!(r["queued"].as_array().unwrap().is_empty(), "{r}");
    let note = r["note"].as_str().expect("a note");
    assert!(note.contains("landed_open"), "{note}");
    assert!(!note.contains("nothing qualifies"), "{note}");
}

/// SPEC-20261213-land-queue-tip-only AC-2 (REQ-4, REQ-5): a head that does not join the tip is named
/// under `needs_rejoin` with the join's reason, is no exception, and no check range names it; the
/// heads that join land.
#[test]
fn a_head_that_does_not_join_the_tip_is_reported_for_a_new_join_and_never_checked() {
    let w = World::new();
    let good = many(&w, 2);
    let clash = w.review_card("apps/clash/");
    let h_clash = w.lane("notes/clash.md", "lane\n");
    w.pass(&clash, &h_clash);
    // The tip added the same new file with other text: an add/add conflict on the join.
    w.tip_adds("notes/clash.md", "tip\n");
    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(names(&r["needs_rejoin"]), vec![clash.clone()], "{r}");
    assert!(
        r["needs_rejoin"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("join_failed"),
        "{r}"
    );
    assert!(!names(&r["exceptions"]).contains(&clash), "{r}");
    assert_eq!(
        names(&r["landed"]),
        good.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert!(
        w.ranges().iter().all(|range| !range.contains(&h_clash)),
        "no check range names the head that does not join: {:?}",
        w.ranges()
    );
    assert_eq!(w.state(&clash), "review");
}

/// The call needs no HOME of its own beyond the fixture's: a second world is untouched by the
/// first (the queue reads only the ledger of the project it is given).
#[test]
fn the_queue_reads_only_the_project_it_is_given() {
    let a = World::new();
    let b = World::new();
    many(&a, 2);
    let check = b.script("check.sh", CHECK);
    let r = answer(&queue(&b, Some(S_LEAD), &[], &check));
    assert!(r["queued"].as_array().unwrap().is_empty(), "{r}");
}

// ---- SPEC-20261213-landing-pipeline-waste: a head a failed check dropped stays out -----------

/// A check that logs its range and, where the checkout holds `notes/bad.md`, fails and names one
/// failing test the way nextest does.
const NAMED_RED_CHECK: &str = "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\nif [ -e notes/bad.md ]; then echo '  TRY 3 FAIL [   0.1s] moai::card shared::the_bad_one'; exit 3; fi\nexit 0\n";

/// One card in review with a PASS of a head that adds `notes/<name>.md`.
fn passed(w: &World, scope: &str, name: &str) -> (String, String) {
    let card = w.review_card(scope);
    let head = w.lane(&format!("notes/{name}.md"), "ok\n");
    w.pass(&card, &head);
    (card, head)
}

/// Two good heads and one the check drops for a named test: one real queue run lands the good
/// ones and drops the bad one, which stays in review. Answers the dropped card and its head.
fn drop_one_head(w: &World, check: &std::path::Path) -> (String, String) {
    let good = [passed(w, "apps/g0/", "g0"), passed(w, "apps/g1/", "g1")];
    let bad = passed(w, "apps/bad/", "bad");
    let r = answer(&queue(w, Some(S_LEAD), &[], check));
    assert_eq!(
        names(&r["landed"]),
        good.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert_eq!(names(&r["exceptions"]), vec![bad.0.clone()], "{r}");
    assert_eq!(w.state(&bad.0), "review");
    bad
}

/// The reason of the exception of `card`, or a panic that shows the answer.
fn exception_of(r: &Value, card: &str) -> String {
    r["exceptions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["card"] == json!(card))
        .map(|e| e["reason"].as_str().unwrap().to_string())
        .unwrap_or_else(|| panic!("{card} is no exception in {r}"))
}

fn grouped(r: &Value, card: &str) -> bool {
    r["groups"].as_array().unwrap().iter().any(|g| {
        g["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c.as_str().unwrap().starts_with(&format!("{card}=")))
    })
}

/// SPEC-20261213-landing-pipeline-waste AC-1 (REQ-1, REQ-5, REQ-6): a head that a failed check
/// dropped for a named test is in no group of the next queue and is listed with `gate_red:` and
/// the test; the other heads land as before and `--preflight` writes nothing.
#[test]
fn a_head_dropped_by_a_failed_check_is_not_queued_again() {
    let w = World::new();
    let check = w.script("check.sh", NAMED_RED_CHECK);
    let (bad, bad_head) = drop_one_head(&w, &check);
    let more = [passed(&w, "apps/m0/", "m0"), passed(&w, "apps/m1/", "m1")];

    let before_events = events_in_ledger(&w);
    let before_checks = w.ranges().len();
    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    let reason = exception_of(&r, &bad);
    assert!(reason.starts_with("gate_red:"), "{reason}");
    assert!(reason.contains("shared::the_bad_one"), "{reason}");
    assert!(!names(&r["queued"]).contains(&bad), "{r}");
    assert!(!grouped(&r, &bad), "{r}");
    assert_eq!(events_in_ledger(&w), before_events);
    assert_eq!(w.ranges().len(), before_checks, "no check ran");

    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(
        names(&r["landed"]),
        more.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert!(exception_of(&r, &bad).starts_with("gate_red:"), "{r}");
    assert!(!grouped(&r, &bad), "{r}");
    assert_eq!(
        w.ranges().len(),
        before_checks + 1,
        "one check, for the two new heads: {:?}",
        w.ranges()
    );
    assert_eq!(w.state(&bad), "review");
    assert!(!w.is_ancestor(&bad_head, &w.integ()));
}

/// SPEC-20261213-landing-pipeline-waste AC-2 (REQ-7): a new head of a card whose earlier head was
/// dropped is judged like any other head.
#[test]
fn a_new_head_of_a_gate_red_card_is_queued() {
    let w = World::new();
    let check = w.script("check.sh", NAMED_RED_CHECK);
    let (bad, _) = drop_one_head(&w, &check);
    let partner = passed(&w, "apps/p/", "p");
    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    assert!(exception_of(&r, &bad).starts_with("gate_red:"), "{r}");

    let fixed = w.lane("notes/fixed.md", "ok\n");
    w.pass(&bad, &fixed);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert!(r["exceptions"].as_array().unwrap().is_empty(), "{r}");
    let landed = names(&r["landed"]);
    assert!(landed.contains(&bad) && landed.contains(&partner.0), "{r}");
    assert!(w.is_ancestor(&fixed, &w.integ()));
    assert_eq!(w.state(&bad), "done");
}

/// SPEC-20261213-landing-pipeline-waste AC-3 (REQ-2): a failed check that names no test records
/// nothing, so the next queue asks the batch about the same head again.
#[test]
fn a_failure_that_names_no_test_is_not_remembered() {
    let w = World::new();
    // This check fails where the checkout holds `notes/poison.md` and prints no test.
    let check = w.script("check.sh", CHECK);
    let good = passed(&w, "apps/g0/", "g0");
    let bad = passed(&w, "apps/bad/", "poison");
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(names(&r["landed"]), vec![good.0.clone()], "{r}");
    assert!(exception_of(&r, &bad.0).starts_with("check_failed"), "{r}");
    assert_eq!(w.gate_red_rows(), Vec::new());

    passed(&w, "apps/m0/", "m0");
    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    assert!(names(&r["queued"]).contains(&bad.0), "{r}");
    assert!(grouped(&r, &bad.0), "{r}");
    assert!(r["exceptions"].as_array().unwrap().is_empty(), "{r}");
}

// ---- REQ-11, REQ-12: a head of tier 0 or 1 on its READY note and its card-set check -----------

/// A READY-class note of `card` for `head` that states `tier`.
fn ready_note(w: &World, card: &str, head: &str, tier: u8) {
    let body =
        format!("LANE-READY-INTEGRATION {card} head={head}\naudit-tier: {tier}\nleftovers: none\n");
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    conn.execute(
        "INSERT INTO card_note (card_id, kind, author, body, created_at) \
         VALUES (?1, 'report', 'agent-fixture', ?2, unixepoch())",
        rusqlite::params![card.trim_start_matches("C-").parse::<i64>().unwrap(), body],
    )
    .expect("insert note");
}

/// A linked worktree at `head` that holds the passing card-set summary of that head.
fn receipt_worktree(w: &World, name: &str, head: &str) {
    let base = git(&w.project, &["rev-parse", &format!("{head}^")]);
    let at = fs::canonicalize(w.home.path()).unwrap().join(name);
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            at.to_str().unwrap(),
            head,
        ],
    );
    let folder = at
        .join("target")
        .join(format!("check-affected-{}", &head[..12]));
    fs::create_dir_all(&folder).unwrap();
    let line = format!(
        "check-affected base={} head={} targets=3 scans=listed:0 selection=card diff_check=0 \
         fmt=0 test=0 result=PASS\n",
        &base[..12],
        &head[..12]
    );
    fs::write(folder.join("summary.txt"), line).unwrap();
}

/// A card in review whose head is `path` with `content`, a READY note that states `tier` and a
/// passing card-set check of that head: no verdict is recorded.
fn on_receipt(w: &World, n: usize, path: &str, content: &str, tier: u8) -> (String, String) {
    let card = w.review_card(&format!("apps/r{n}/"));
    let head = w.lane(path, content);
    ready_note(w, &card, &head, tier);
    receipt_worktree(w, &format!("wt-r{n}"), &head);
    (card, head)
}

/// REQ-11: the queue lands the heads of tier 0 or 1 that stand on a READY note and a passing
/// card-set check, with no verdict, and still lands the heads that stand on a PASS in the same
/// run.
#[test]
fn heads_on_a_receipt_and_heads_on_a_pass_land_in_one_queue() {
    let w = World::new();
    let passed = many(&w, 1);
    let on_receipt: Vec<(String, String)> = (0..2)
        .map(|n| on_receipt(&w, n, &format!("notes/r{n}.md"), "ok\n", 0))
        .collect();
    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    let mut want: Vec<String> = passed.iter().map(|(c, _)| c.clone()).collect();
    want.extend(on_receipt.iter().map(|(c, _)| c.clone()));
    assert_eq!(names(&r["landed"]), want, "{r}");
    assert!(r["exceptions"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["groups"].as_array().unwrap().len(), 1, "{r}");
    for (card, head) in passed.iter().chain(&on_receipt) {
        assert!(w.is_ancestor(head, &w.integ()), "{head}");
        assert_eq!(w.state(card), "done", "{card}");
    }
}

/// AC-9 (REQ-12): a head of tier 0 or 1 that weakens a test, and one whose weakened-test scan
/// cannot be read, are not landed by the queue: each is an exception with its reason and its card
/// stays in review. The same run lands the heads that read clean; `--preflight` says the same and
/// writes nothing.
#[test]
fn a_weakened_test_or_an_unreadable_scan_holds_a_low_tier_head() {
    let w = World::new();
    let clean: Vec<(String, String)> = (0..2)
        .map(|n| on_receipt(&w, n, &format!("notes/c{n}.md"), "ok\n", 1))
        .collect();
    let (weak, weak_head) =
        on_receipt(&w, 2, "tests/weak.rs", "#[test]\n#[ignore]\nfn t() {}\n", 0);
    // A diff longer than the scan reads is unknown, never an empty list.
    let big = "x".repeat(9 * 1024 * 1024);
    let (huge, huge_head) = on_receipt(&w, 3, "docs/big.txt", &big, 0);

    let check = w.script("check.sh", CHECK);
    let before_events = events_in_ledger(&w);
    let before_tip = w.integ();
    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(events_in_ledger(&w), before_events);
    assert_eq!(w.integ(), before_tip);
    let reason_of = |r: &Value, card: &str| -> String {
        r["exceptions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["card"] == json!(card))
            .map(|e| e["reason"].as_str().unwrap().to_string())
            .unwrap_or_else(|| panic!("{card} in {r}"))
    };
    assert!(reason_of(&r, &weak).contains("weakened_test"), "{r}");
    assert!(reason_of(&r, &huge).contains("scan_unreadable"), "{r}");

    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(
        names(&r["landed"]),
        clean.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert!(reason_of(&r, &weak).contains("weakened_test"), "{r}");
    assert!(reason_of(&r, &huge).contains("scan_unreadable"), "{r}");
    for (card, head) in [(&weak, &weak_head), (&huge, &huge_head)] {
        assert_eq!(w.state(card), "review", "{card}");
        assert!(!w.is_ancestor(head, &w.integ()), "{head}");
    }
    for (card, _) in &clean {
        assert_eq!(w.state(card), "done", "{card}");
    }
}

/// SPEC-20261212-low-tier-auto-landing REQ-3, REQ-4: the check-result route is for a head that
/// states tier 0 or 1, reaches no tier 2 floor path and has a passing card-set check. A head that
/// states tier 2, one whose paths reach the floor and one with no check result are exceptions, so
/// they never land without an independent PASS; the run still lands the heads that qualify.
#[test]
fn only_a_low_tier_head_with_a_check_result_lands_without_a_verdict() {
    let w = World::new();
    let clean: Vec<(String, String)> = (0..2)
        .map(|n| on_receipt(&w, n, &format!("notes/ok{n}.md"), "ok\n", n as u8))
        .collect();
    let (stated, stated_head) = on_receipt(&w, 2, "notes/stated.md", "ok\n", 2);
    let (floor, floor_head) = on_receipt(&w, 3, "src/gate.rs", "// moved\n", 0);
    // States tier 0 and reads clean, but no worktree holds a check result of the head.
    let bare = w.review_card("apps/r4/");
    let bare_head = w.lane("notes/bare.md", "ok\n");
    ready_note(&w, &bare, &bare_head, 0);

    let check = w.script("check.sh", CHECK);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(
        names(&r["landed"]),
        clean.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    let excepted = names(&r["exceptions"]);
    for card in [&stated, &floor, &bare] {
        assert!(excepted.contains(card), "{card} in {r}");
        assert_eq!(w.state(card), "review", "{card}");
    }
    for head in [&stated_head, &floor_head, &bare_head] {
        assert!(!w.is_ancestor(head, &w.integ()), "{head}");
    }
}

// ---- SPEC-20261214-land-gate-precompile REQ-6 to REQ-10: a failure that repeats stops the queue --

/// A check that fails the same named test for every join and every head alone.
const EVERYWHERE_RED_CHECK: &str = "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\necho '  TRY 3 FAIL [   0.1s] moai::card shared::everywhere'; exit 3\n";

/// One `card.land_check` row, as the batch writes it: `result` red or green, `signatures` the
/// failures it names.
fn land_check_row(w: &World, key: &str, result: &str, signatures: &[&str], cards: &[&str]) {
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    let cards: Vec<Value> = cards
        .iter()
        .map(|c| json!({"card": c, "head": "0".repeat(40)}))
        .collect();
    conn.execute(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES (?1, unixepoch(), ?2, NULL, 'card.land_check', ?3)",
        rusqlite::params![
            key,
            S_LEAD,
            json!({"cards": cards, "via": "gate", "result": result, "signatures": signatures})
                .to_string()
        ],
    )
    .expect("insert land_check");
}

/// Two heads in review, ready for a queue run, and a check that passes.
fn two_in_review(w: &World) -> (Vec<(String, String)>, std::path::PathBuf) {
    (many(w, 2), w.script("check.sh", CHECK))
}

/// AC-2 (REQ-7, REQ-9): two real queue runs that fail the same test leave two red landing checks
/// with that test in common; the third queue run sends no group and runs no check, names the
/// shared failure and what to do, holds the heads as `not_run`, and says it writes nothing.
#[test]
fn land_repeat_the_same_failure_twice_stops_the_queue_before_any_check() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "b"]);
    let check = w.script("check.sh", EVERYWHERE_RED_CHECK);
    for round in 0..2 {
        let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
        assert_eq!(
            r["stopped"]["code"],
            json!("check_failed_everywhere"),
            "{round} {r}"
        );
        assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    }
    let before_checks = w.ranges().len();
    let before_tip = w.integ();

    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(r["stopped"]["code"], json!("repeated_failure"), "{r}");
    assert!(
        r["stopped"]["signatures"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s.as_str().is_some_and(|s| s.contains("shared::everywhere"))),
        "{r}"
    );
    assert!(
        r["stopped"]["next"]
            .as_str()
            .unwrap()
            .contains("shared::everywhere"),
        "{r}"
    );
    assert_eq!(r["stopped"]["checks"].as_array().unwrap().len(), 2, "{r}");
    assert!(r["groups"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    let held: Vec<String> = names(&r["not_run"]);
    assert_eq!(
        held,
        cards.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    for e in r["not_run"].as_array().unwrap() {
        assert_eq!(e["reason"], json!("repeated_failure"), "{r}");
    }
    assert_eq!(w.ranges().len(), before_checks, "no check ran");
    assert_eq!(w.integ(), before_tip);

    // `--preflight` answers the same and writes nothing.
    let before_events = events_in_ledger(&w);
    let r = answer(&queue(&w, Some(S_LEAD), &["--preflight"], &check));
    assert_eq!(r["stopped"]["code"], json!("repeated_failure"), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(events_in_ledger(&w), before_events);

    // REQ-10: the batch never reads the stop: the same heads land through `card land-batch` once
    // the check passes.
    let green = w.script("green.sh", CHECK);
    let args = [
        "land-batch".to_string(),
        "--by".to_string(),
        "leader".to_string(),
        format!("{}={}", cards[0].0, cards[0].1),
        format!("{}={}", cards[1].0, cards[1].1),
    ];
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = super::card_land_batch_cli::result(&w.card_with(Some(S_LEAD), &args, Some(&green)));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
}

/// AC-2 (REQ-7): the same compile error twice in a row also stops the queue.
#[test]
fn land_repeat_the_same_compile_error_twice_stops_the_queue() {
    let w = World::new();
    let (_cards, check) = two_in_review(&w);
    let signature = "compile: error[E0425]: cannot find value `pace` in this scope (src/lib.rs)";
    land_check_row(&w, "t-1", "red", &[signature], &["C-1", "C-2"]);
    land_check_row(&w, "t-2", "red", &[signature], &["C-1", "C-3"]);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert_eq!(r["stopped"]["code"], json!("repeated_failure"), "{r}");
    assert_eq!(r["stopped"]["signatures"], json!([signature]), "{r}");
    assert!(w.ranges().is_empty(), "no check ran");
}

/// AC-2 (REQ-8): two reds with different failures, a green after a red, one red alone and a red
/// that names no failure are no repeat: the queue runs.
#[test]
fn land_repeat_other_histories_do_not_stop_the_queue() {
    type History<'a> = Vec<(&'a str, Vec<&'a str>)>;
    let cases: [(&str, History); 4] = [
        (
            "different signatures",
            vec![
                ("red", vec!["moai::card one"]),
                ("red", vec!["moai::card two"]),
            ],
        ),
        (
            "green last",
            // A green newest check stops nothing, even where an older red one shares its list.
            vec![
                ("red", vec!["moai::card one"]),
                ("green", vec!["moai::card one"]),
            ],
        ),
        ("one red only", vec![("red", vec!["moai::card one"])]),
        ("no named failure", vec![("red", vec![]), ("red", vec![])]),
    ];
    for (name, rows) in cases {
        let w = World::new();
        let (cards, check) = two_in_review(&w);
        for (i, (result, signatures)) in rows.iter().enumerate() {
            land_check_row(&w, &format!("t-{i}"), result, signatures, &["C-1"]);
        }
        let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
        assert!(r["stopped"].is_null(), "{name}: {r}");
        assert_eq!(
            names(&r["landed"]),
            cards.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
            "{name}: {r}"
        );
    }
}

/// AC-2 (REQ-9): fewer than two heads wait for a partner as before; the stop needs a queue the
/// batch would run.
#[test]
fn land_repeat_a_single_waiting_head_is_not_a_stop() {
    let w = World::new();
    let check = w.script("check.sh", CHECK);
    many(&w, 1);
    let signature = "moai::card shared::everywhere";
    land_check_row(&w, "t-1", "red", &[signature], &["C-1"]);
    land_check_row(&w, "t-2", "red", &[signature], &["C-1"]);
    let r = answer(&queue(&w, Some(S_LEAD), &[], &check));
    assert!(r["stopped"].is_null(), "{r}");
    assert_eq!(r["waiting"].as_array().unwrap().len(), 1, "{r}");
}

// ---- SPEC-20261231-landing-cleanup-same-rules: the queue's cleanup block and retry -------------

/// A done card whose reservation names a real kit worktree of the place, and the pending
/// cleanup request a landing would have left. Returns the worktree path and its branch.
fn pending_cleanup(w: &World, name: &str) -> (std::path::PathBuf, String) {
    let at = w.project.join(".claude/worktrees").join(name);
    let branch = format!("lane/{name}");
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            &branch,
            at.to_str().unwrap(),
            "integ",
        ],
    );
    let card = w.review_card(&format!("apps/{name}/"));
    let id: i64 = card[2..].parse().expect("card number");
    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    // The done guard fires on every close: a met criterion and, in place of a merged pull
    // request link, the `card.landed` event a landing would have left.
    conn.execute(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES (?1, unixepoch(), 'fixture', ?2, 'card.landed', ?3)",
        rusqlite::params![
            format!("card.landed:fixture:{id}"),
            id,
            json!({"head": Value::Null}).to_string()
        ],
    )
    .unwrap();
    conn.execute(
        "UPDATE card SET state = 'done', closed_at = unixepoch() WHERE card_id = ?1",
        [id],
    )
    .unwrap(); // Generation 2: the take of `review_card` already holds (card_id, generation 1).
    conn.execute(
        "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
         lease_until, updated_at, worktree, branch) \
         VALUES (?1, 2, 'fixture', 'released', 0, 0, 0, ?2, ?3)",
        rusqlite::params![id, at.to_str().unwrap(), branch],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES (?1, unixepoch(), 'fixture', ?2, 'cleanup.requested', ?3)",
        rusqlite::params![
            format!("cleanup.requested:fixture:{id}"),
            id,
            serde_json::json!({
                "via": "done",
                "worktrees": [at.to_str().unwrap()],
                "branches": [branch],
                "head": Value::Null,
            })
            .to_string()
        ],
    )
    .unwrap();
    (at, branch)
}

/// The entry of `card_id` in the retry answer of the queue's cleanup block.
fn retried_entry(r: &Value, id: i64) -> &Value {
    r["cleanup"]["retried"]["requests"]
        .as_array()
        .and_then(|list| list.iter().rev().find(|e| e["card_id"] == json!(id)))
        .unwrap_or_else(|| panic!("no retry entry for C-{id}: {r}"))
}

/// The next commands read the process table in `lines` (`cwd <path>` lines).
fn table_for(w: &World, lines: &str) {
    let at = w.home.path().join("process-table");
    fs::write(&at, lines).unwrap();
    let mut env = w.extra_env.borrow_mut();
    env.retain(|(k, _)| *k != common::PROCESS_TABLE_SWITCH);
    env.push((common::PROCESS_TABLE_SWITCH, at.into_os_string()));
}

fn no_table(w: &World) {
    w.extra_env
        .borrow_mut()
        .retain(|(k, _)| *k != common::PROCESS_TABLE_SWITCH);
}

/// AC-7 (REQ-9): a queue run with nothing to land retries a pending cleanup deferred by a live
/// process, without the sweep; a `--preflight` before it names the same block and writes no
/// event; after the process ends the next run removes the worktree and the branch.
#[test]
fn land_queue_retries_a_pending_cleanup_and_names_the_kept_reason() {
    let w = World::new();
    let (wt, branch) = pending_cleanup(&w, "retry-one");
    let id: i64 = {
        let conn = rusqlite::Connection::open(
            moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
        )
        .unwrap();
        conn.query_row(
            "SELECT card_id FROM card WHERE state = 'done' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    table_for(&w, &format!("cwd {}\n", wt.display()));

    let r = answer(&w.card_with(Some(S_LEAD), &["land-queue", "--by", "leader"], None));
    println!("cleanup block: {}", r["cleanup"]);
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert!(
        wt.is_dir(),
        "the worktree went while the process lives: {r}"
    );
    let counts = r["cleanup"]["counts"].as_object().expect("counts");
    assert_eq!(counts.get("process_in_use"), Some(&json!(1)), "{r}");
    assert_eq!(r["cleanup"]["retried"]["sweep_runs"], json!(0), "{r}");
    assert_eq!(r["writes"], json!(false), "nothing was removed yet: {r}");
    let entry = retried_entry(&r, id);
    assert_eq!(entry["status"], json!("pending"), "{r}");
    assert!(entry["cleanup"]["sweep"].is_null(), "the retry swept: {r}");

    let mid = events_in_ledger(&w);
    let p = answer(&w.card_with(
        Some(S_LEAD),
        &["land-queue", "--by", "leader", "--preflight"],
        None,
    ));
    assert_eq!(p["cleanup"]["retried"], json!(null), "{p}");
    assert_eq!(p["cleanup"]["counts"], r["cleanup"]["counts"], "{p}");
    assert_eq!(events_in_ledger(&w), mid, "the preflight wrote events");

    no_table(&w);
    let r3 = answer(&w.card_with(Some(S_LEAD), &["land-queue", "--by", "leader"], None));
    assert!(
        !wt.exists(),
        "the worktree stayed after the process ended: {r3}"
    );
    assert!(
        git(&w.project, &["branch", "--list", &branch]).is_empty(),
        "the branch stayed: {r3}"
    );
    assert_eq!(r3["cleanup"]["retried"]["sweep_runs"], json!(0), "{r3}");
    assert_eq!(r3["writes"], json!(true), "the retry removed: {r3}");
}

/// AC-8 (REQ-10): the queue counts the kept worktrees per reason, names the blocking paths,
/// leaves out a worktree git no longer lists, and caps the rows with the full count.
#[test]
fn land_queue_names_kept_worktrees_by_reason_with_capped_rows() {
    let w = World::new();
    let exclude = w.project.join(".git/info/exclude");
    fs::write(&exclude, "blockers.md\n").unwrap();
    for i in 0..22 {
        let (wt, _) = pending_cleanup(&w, &format!("kept-{i}"));
        fs::write(wt.join("blockers.md"), "keep\n").unwrap();
    }
    let r = answer(&w.card_with(Some(S_LEAD), &["land-queue", "--by", "leader"], None));
    assert_eq!(
        r["cleanup"]["counts"],
        json!({"ignored_files_outside_build_output": 22}),
        "{r}"
    );
    assert_eq!(r["cleanup"]["rows"].as_array().unwrap().len(), 20, "{r}");
    assert_eq!(r["cleanup"]["total"], json!(22), "{r}");

    // One worktree git no longer lists: it goes cleanly, ignored files and all, by hand.
    let gone = w.project.join(".claude/worktrees/kept-21");
    fs::remove_file(gone.join("blockers.md")).unwrap();
    git(&w.project, &["worktree", "remove", gone.to_str().unwrap()]);
    let r2 = answer(&w.card_with(
        Some(S_LEAD),
        &["land-queue", "--by", "leader", "--preflight"],
        None,
    ));
    let counts = r2["cleanup"]["counts"].as_object().expect("counts");
    assert_eq!(
        counts.get("ignored_files_outside_build_output"),
        Some(&json!(21)),
        "{r2}"
    );
    assert_eq!(r2["cleanup"]["total"], json!(21), "{r2}");
    assert_eq!(r2["cleanup"]["rows"].as_array().unwrap().len(), 20, "{r2}");
    for row in r2["cleanup"]["rows"].as_array().unwrap() {
        assert!(
            !row["path"].as_str().unwrap().ends_with("kept-21"),
            "the removed worktree is listed: {r2}"
        );
        assert_eq!(row["blocked"], json!(["blockers.md"]), "{r2}");
        assert_eq!(
            row["reasons"],
            json!(["ignored_files_outside_build_output"]),
            "{r2}"
        );
    }
}

/// REQ-10: a later result of the same worktree replaces the earlier one, whatever its status.
#[test]
fn land_queue_names_kept_only_the_newest_result() {
    let w = World::new();
    fs::write(w.project.join(".git/info/exclude"), "blockers.md\n").unwrap();
    let (wt, _) = pending_cleanup(&w, "kept-then-gone");
    fs::write(wt.join("blockers.md"), "keep\n").unwrap();
    let r = answer(&w.card_with(Some(S_LEAD), &["land-queue", "--by", "leader"], None));
    assert_eq!(r["cleanup"]["total"], json!(1), "{r}");

    let conn = rusqlite::Connection::open(
        moai_cli::ledger::ledger_path(w.home.path(), "demo").expect("ledger path"),
    )
    .expect("open ledger");
    let added = conn
        .execute(
            "INSERT INTO event(event_key, at, actor, card_id, kind, payload) \
             SELECT event_key || '-later', at + 1, actor, card_id, kind, \
             json_set(payload, '$.status', 'removed') FROM event \
             WHERE kind = 'cleanup.step' AND json_extract(payload, '$.kind') = 'worktree' \
             ORDER BY event_id DESC LIMIT 1",
            [],
        )
        .expect("a later step");
    assert_eq!(added, 1);
    let p = answer(&w.card_with(
        Some(S_LEAD),
        &["land-queue", "--by", "leader", "--preflight"],
        None,
    ));
    assert_eq!(p["cleanup"]["total"], json!(0), "{p}");
}

/// REQ-10: a blocking path that holds `, ` is one path.
#[test]
fn land_queue_names_kept_a_path_with_a_comma_whole() {
    let w = World::new();
    fs::write(w.project.join(".git/info/exclude"), "memo*\n").unwrap();
    let (wt, _) = pending_cleanup(&w, "kept-comma");
    fs::write(wt.join("memo, draft.md"), "keep\n").unwrap();
    let r = answer(&w.card_with(Some(S_LEAD), &["land-queue", "--by", "leader"], None));
    assert_eq!(
        r["cleanup"]["rows"][0]["blocked"],
        json!(["memo, draft.md"]),
        "{r}"
    );
}

/// REQ-10: an install folder that cannot be deleted keeps the worktree under a reason word. A
/// folder without write permission stops the delete of what is in it.
#[cfg(unix)]
#[test]
fn land_queue_names_kept_a_failed_install_delete() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new();
    fs::write(w.project.join(".git/info/exclude"), ".next\n").unwrap();
    let (wt, branch) = pending_cleanup(&w, "kept-install");
    fs::write(wt.join("package.json"), "{}\n").unwrap();
    git(&wt, &["add", "package.json"]);
    git(&wt, &["commit", "-q", "-m", "a package"]);
    git(
        &w.project,
        &[
            "update-ref",
            "refs/heads/integ",
            &format!("refs/heads/{branch}"),
        ],
    );
    let shut = wt.join(".next/shut");
    fs::create_dir_all(&shut).unwrap();
    fs::write(shut.join("page.js"), "x\n").unwrap();
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o555)).unwrap();

    let r = answer(&w.card_with(Some(S_LEAD), &["land-queue", "--by", "leader"], None));
    // Before the asserts, so that the temporary folder can be removed whatever they say.
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(wt.is_dir(), "{r}");
    assert_eq!(r["cleanup"]["counts"], json!({"apply_failed": 1}), "{r}");
    assert_eq!(
        r["cleanup"]["rows"][0]["reasons"],
        json!(["apply_failed"]),
        "{r}"
    );
}

/// REQ-10: a worktree the apply itself refuses is counted under a reason word. The plan sees a
/// clean worktree; `git worktree remove` refuses one with an initialized submodule.
#[test]
fn land_queue_names_kept_an_apply_refusal() {
    let w = World::new();
    let module = w.home.path().join("module");
    fs::create_dir_all(&module).unwrap();
    git(&module, &["init", "-q", "-b", "main"]);
    git(&module, &["commit", "-q", "--allow-empty", "-m", "module"]);
    let (wt, branch) = pending_cleanup(&w, "kept-submodule");
    git(
        &wt,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            module.to_str().unwrap(),
            "sub",
        ],
    );
    git(&wt, &["commit", "-q", "-m", "a submodule"]);
    git(
        &w.project,
        &[
            "update-ref",
            "refs/heads/integ",
            &format!("refs/heads/{branch}"),
        ],
    );
    let r = answer(&w.card_with(Some(S_LEAD), &["land-queue", "--by", "leader"], None));
    assert_eq!(r["cleanup"]["counts"]["remove_refused"], json!(1), "{r}");
    assert!(wt.join("sub").is_dir(), "{r}");
}
