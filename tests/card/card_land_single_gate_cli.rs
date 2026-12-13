//! SPEC-20261213-land-single-gate: a single `card land` of a head that stands on the integration
//! tip runs the wide check of the range tip..head before it moves the branch, with the same check
//! the join and the batch run. A red or unstartable check refuses with nothing written; a green
//! one lands and the answer names the run; a preview, a rerun of a head the branch already holds
//! and a landing with no check program in a debug build (the test switch) run nothing.
//!
//! The fixture is the one of `card_land_join_cli`: a throwaway HOME, a throwaway repository whose
//! integration branch is `integ` and a shell script as the check program, so no test runs cargo.
#![cfg(unix)]

use crate::card_land_join_cli::{refusal, result, World, S_LEAD};
use serde_json::json;
use std::ffi::OsString;
use std::time::{Duration, Instant};

/// Another reviewer's session: the one that records a FAIL while the check runs.
const S_LATE: &str = "eeeeeeee-0000-4000-8000-00000000000e";

/// A card in review whose submitted head stands on the tip, with an independent PASS of that head.
/// Returns the card, the tip and the head.
fn on_tip(w: &World) -> (String, String, String) {
    let card = w.review_card("apps/a/", None);
    let tip = w.integ();
    let head = w.lane(&tip, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);
    (card, tip, head)
}

/// AC-1 (REQ-1, REQ-3): the check ends red on a head that stands on the tip, so the call refuses
/// as `check_failed` naming the exit code, the branch stays on the tip, the card stays in review
/// and the ledger gets no row.
#[test]
fn a_red_wide_check_refuses_a_head_on_the_tip_before_any_write() {
    let w = World::new();
    let (card, tip, head) = on_tip(&w);
    let state = w.card_state(&card);
    let since = w.last_event();

    let (_, message) = refusal(&w.land(Some(S_LEAD), &card, &head, &w.red_check_env()));
    assert!(
        message.contains("check_failed"),
        "the check result is named: {message}"
    );
    assert!(
        message.contains("exited 3"),
        "the exit code is named: {message}"
    );
    assert!(
        message.contains(&head),
        "the head the check ran on is named: {message}"
    );
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(
        w.card_state(&card),
        state,
        "the refused call moved the card"
    );
    assert_eq!(w.last_event(), since, "the refused call wrote a ledger row");
}

/// AC-2 (REQ-1, REQ-2, REQ-5): the check passes, so the head lands as it did before and the answer
/// names the one run: the range tip..head, the exit code and the log.
#[test]
fn a_green_wide_check_lands_a_head_on_the_tip_and_the_answer_names_the_run() {
    let w = World::new();
    let (card, tip, head) = on_tip(&w);

    let r = result(&w.land(Some(S_LEAD), &card, &head, &w.ok_check_env()));
    assert_eq!(&r["moved"], &json!(true), "{r}");
    assert_eq!(&r["closed"], &json!(true), "{r}");
    assert_eq!(w.integ(), head, "the branch moved to the head");
    assert_eq!(w.card_state(&card), "done");
    let runs = r["runs"].as_array().expect("the answer names the runs");
    assert_eq!(runs.len(), 1, "{r}");
    assert_eq!(runs[0]["exit"], json!(0), "{r}");
    assert_eq!(runs[0]["range"], json!(format!("{tip}..{head}")), "{r}");
    assert!(runs[0]["log"].as_str().is_some(), "{r}");
}

/// AC-3 (REQ-3): a check program that cannot start refuses as `check_not_started` and moves
/// nothing.
#[test]
fn a_check_that_cannot_start_refuses_a_head_on_the_tip_before_any_write() {
    let w = World::new();
    let (card, tip, head) = on_tip(&w);
    let state = w.card_state(&card);
    let since = w.last_event();
    let missing = w.scripts.path().join("no-such-check.sh");

    let (_, message) = refusal(&w.land(
        Some(S_LEAD),
        &card,
        &head,
        &[("MOAI_TEST_LAND_CHECK", missing.into_os_string())],
    ));
    assert!(
        message.contains("check_not_started"),
        "the refusal names the start failure: {message}"
    );
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(w.card_state(&card), state);
    assert_eq!(w.last_event(), since, "the refused call wrote a ledger row");
}

/// AC-4 (REQ-6): the preview of a head on the tip runs no check, the landing runs exactly one,
/// and the rerun of the landed head runs none: the branch already holds it, so nothing moves.
#[test]
fn the_preview_and_the_rerun_of_a_landed_head_run_no_check() {
    let w = World::new();
    let (card, _tip, head) = on_tip(&w);
    let log = w.scripts.path().join("runs.log");
    let check = w.counting_check(&log);
    let runs = || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .count()
    };

    let preview = result(&w.preview(Some(S_LEAD), &card, &head, &check));
    assert_eq!(preview["would_land"], json!(true), "{preview}");
    assert_eq!(runs(), 0, "the preview ran the check");
    assert_ne!(w.integ(), head, "the preview moved integ");

    result(&w.land(Some(S_LEAD), &card, &head, &check));
    assert_eq!(runs(), 1, "the landing ran the check once");

    let again = result(&w.land(Some(S_LEAD), &card, &head, &check));
    assert_eq!(again["already_done"], json!(true), "{again}");
    assert_eq!(runs(), 1, "the rerun ran the check again");
}

/// AC-5 (REQ-7): with no check program the debug build's test switch (`clean_env` carries it)
/// lets a head on the tip land with no run, and a check program that is named still runs: the
/// switch skips nothing a test asked for.
#[test]
fn the_test_switch_skips_the_check_only_when_no_program_is_named() {
    let w = World::new();
    let (card, _tip, head) = on_tip(&w);

    let switch: Vec<(&str, OsString)> = Vec::new();
    let r = result(&w.land(Some(S_LEAD), &card, &head, &switch));
    assert_eq!(&r["moved"], &json!(true), "{r}");
    assert!(r["runs"].is_null(), "the skipped landing names no run: {r}");

    let w = World::new();
    let (card, tip, head) = on_tip(&w);
    let (_, message) = refusal(&w.land(Some(S_LEAD), &card, &head, &w.red_check_env()));
    assert!(message.contains("check_failed"), "{message}");
    assert_eq!(w.integ(), tip);
}

/// AC-4 (REQ-6): a stale head lands through its join, whose wide check the call runs once; the
/// landing of the join itself does not run it again.
#[test]
fn a_stale_head_runs_one_wide_check_for_its_join_and_none_more() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);
    let log = w.scripts.path().join("join-runs.log");

    let r = result(&w.land(Some(S_LEAD), &card, &head, &w.counting_check(&log)));
    assert_eq!(&r["moved"], &json!(true), "{r}");
    let runs = std::fs::read_to_string(&log).unwrap_or_default();
    assert_eq!(
        runs.lines().count(),
        1,
        "the join was checked once, not twice: {runs}"
    );
}

/// SPEC-20261123-landing-reads-verdict REQ-8, D-7: the wide check can run long, so a FAIL that another reviewer records while it runs is
/// read before the first write. The check program signals that it started and waits; the test
/// records the FAIL, then lets it end green. The call refuses as `verdict_fail`, the branch stays
/// on the tip, and no start row and no landing are written.
#[test]
fn a_fail_recorded_while_the_check_runs_refuses_the_landing_and_the_tip_stays() {
    let w = World::new();
    let (card, tip, head) = on_tip(&w);
    let started = w.scripts.path().join("check-started");
    let go = w.scripts.path().join("check-go");
    // The program gives up after about 30 seconds, so a test thread that fails cannot hang it.
    let script = w.script(
        "waiting-check.sh",
        &format!(
            "#!/bin/sh\ntouch '{}'\ni=0\nwhile [ ! -e '{}' ]; do\n  i=$((i+1))\n  [ \"$i\" -gt 600 ] && exit 9\n  sleep 0.05\ndone\nexit 0\n",
            started.display(),
            go.display()
        ),
    );
    let env = vec![("MOAI_TEST_LAND_CHECK", script.into_os_string())];

    let out = std::thread::scope(|scope| {
        scope.spawn(|| {
            let deadline = Instant::now() + Duration::from_secs(30);
            while !started.exists() {
                assert!(Instant::now() < deadline, "the check never started");
                std::thread::sleep(Duration::from_millis(50));
            }
            let fail = json!({
                "head": head, "base": w.c0, "verdict": "fail", "tier": 0,
                "evidence": "the fixture's evidence", "receipt": serde_json::Value::Null,
                "reviewer": S_LATE,
            });
            w.insert_event(&card, S_LATE, "card.verdict", fail);
            std::fs::write(&go, "").unwrap();
        });
        w.land(Some(S_LEAD), &card, &head, &env)
    });

    let (_, message) = refusal(&out);
    assert!(
        message.contains("verdict_fail"),
        "the FAIL recorded during the check is named: {message}"
    );
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(w.events(&card, "card.land_started"), 0, "a start row");
    assert_eq!(w.events(&card, "card.landed"), 0, "a landing");
}
