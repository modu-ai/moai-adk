//! The fast path changes only the source of the gate answer (SPEC-20261217-release-rehearsal
//! REQ-21, REQ-22): with the switch on and the flag given, a head without an independent PASS, a
//! head whose verdict is a FAIL and a call that only previews are refused or judged as before, with
//! nothing pushed to GitHub; a profile with no key holds the switch `off`. The fixture is the one
//! of `card_land_p0_fast_path`.
#![cfg(unix)]

// check-affected: when-changed src/card/land/p0_fast_path.rs
use crate::card_land_batch_cli::{result, S_LEAD};
use crate::card_land_p0_fast_path::{stderr, LAND_GATE, NO_KEY, ON, P0};
use serde_json::json;

/// AC-7 (REQ-21): a head with no verdict is refused before the check, with or without the flag:
/// the same refusal, no branch pushed, the integration branch and the card unmoved.
#[test]
fn the_flag_does_not_land_a_head_without_an_independent_pass() {
    for flag in [false, true] {
        let p = P0::new(ON, true);
        p.both_green();
        let card = p.w.review_card(".github/");
        p.make_p0(&card);
        let head = p.w.lane(LAND_GATE, "name: land gate\n");
        let tip = p.w.integ();
        let out = p.land(&card, &head, flag);
        assert_ne!(
            out.status.code(),
            Some(0),
            "flag {flag}: landed with no verdict"
        );
        assert!(
            p.received().is_empty(),
            "flag {flag}: nothing may be pushed"
        );
        assert_eq!(p.w.integ(), tip, "flag {flag}: the branch moved");
        assert_eq!(p.w.state(&card), "review", "flag {flag}");
    }
}

/// AC-7 (REQ-21): a recorded FAIL of the head keeps the landing refused with the flag, and no
/// gate answer is asked for.
#[test]
fn the_flag_does_not_land_a_head_with_a_fail_verdict() {
    let p = P0::new(ON, true);
    p.both_green();
    let card = p.w.review_card(".github/");
    p.make_p0(&card);
    let head = p.w.lane(LAND_GATE, "name: land gate\n");
    p.w.verdict_row(&card, &p.w.verdict(&head, "fail", 0));
    let tip = p.w.integ();
    let out = p.land(&card, &head, true);
    assert_ne!(out.status.code(), Some(0), "landed with a FAIL verdict");
    assert!(p.received().is_empty(), "nothing may be pushed");
    assert_eq!(p.w.integ(), tip);
    assert_eq!(p.w.state(&card), "review");
}

/// AC-7 (REQ-21): the preview names what the landing would do and runs no gate at all, with or
/// without the flag.
#[test]
fn the_preview_runs_no_gate_with_the_flag() {
    let p = P0::new(ON, true);
    p.both_green();
    let (card, head) = p.card(true);
    let out = p.w.card(
        Some(S_LEAD),
        &[
            "land",
            &card,
            "--head",
            &head,
            "--by",
            "leader",
            "--preflight",
            "--p0-rehearsal",
        ],
    );
    let r = result(&out);
    assert_eq!(r["would_land"], json!(true), "{r}");
    assert!(p.received().is_empty(), "the preview pushed: {r}");
    assert!(!p.gh_calls().contains("actions/runs"), "{}", p.gh_calls());
    assert_eq!(p.w.state(&card), "review");
}

/// AC-7 (REQ-22): a fresh profile holds no key and the switch is `off`: a call with the flag asks
/// the land gate, says so, and never pushes a rehearsal branch.
#[test]
fn a_profile_with_no_key_keeps_the_fast_path_off() {
    let p = P0::new(NO_KEY, true);
    p.both_green();
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_eq!(p.w.state(&card), "done", "{r}");
    assert!(
        p.pushed().iter().all(|b| b.starts_with("candidate/land-")),
        "{:?}",
        p.pushed()
    );
    assert!(stderr(&out).contains("`off`"), "{}", stderr(&out));
}
