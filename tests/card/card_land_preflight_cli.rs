//! SPEC-20261206-land-preflight (REQ-1 to REQ-6): a head that leaves a batch before the first check
//! is named on standard error as it leaves, and `land-batch --preflight` and `land --preflight`
//! judge with the refusals of the landing and write nothing. The fixture is the one of
//! `card_land_batch_cli`: a throwaway repository, a throwaway HOME and a shell script as the check
//! program; the real checks, HOME and slots are never used.
#![cfg(unix)]

use crate::card_land_batch_cli::{envelope, names, result, World, CHECK, S_LEAD};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

/// A check program that logs its range and copies what the command has written to standard error
/// so far, so a test can tell whether a line came before the check started.
const SNAPSHOT_CHECK: &str = "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\ncat \"$STDERR_FILE\" > \"$STDERR_SNAPSHOT\"\nexit 0\n";

/// The files a batch's standard error goes to and the check program's copy of it; the world's
/// commands get both paths in their environment.
fn watch(w: &World) -> (PathBuf, PathBuf) {
    let stderr = w.scripts.path().join("batch.stderr");
    let snapshot = w.scripts.path().join("stderr.snapshot");
    let mut env = w.extra_env.borrow_mut();
    env.push(("STDERR_FILE", stderr.clone().into_os_string()));
    env.push(("STDERR_SNAPSHOT", snapshot.clone().into_os_string()));
    (stderr, snapshot)
}

/// `card land-batch` of `pairs` as the leader session; standard error goes to `stderr` when given.
fn batch(
    w: &World,
    pairs: &[(&str, &str)],
    check: &Path,
    stderr: Option<&Path>,
    extra: &[&str],
) -> Output {
    let joined: Vec<String> = pairs.iter().map(|(c, h)| format!("{c}={h}")).collect();
    let mut args = vec!["land-batch"];
    args.extend(joined.iter().map(String::as_str));
    args.extend(["--by", "leader"]);
    args.extend_from_slice(extra);
    w.card_to(Some(S_LEAD), &args, Some(check), stderr)
}

/// The number of ledger events: a preview must leave it as it was.
fn events(w: &World) -> i64 {
    let ledger = moai_cli::ledger::open_read_only(w.home.path(), "demo").unwrap();
    ledger
        .conn()
        .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
        .unwrap()
}

/// The reason `card` carries in the list `key` of an answer.
fn reason_in(r: &Value, key: &str, card: &str) -> String {
    r[key]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["card"] == card)
        .unwrap_or_else(|| panic!("{card} is not in {key}: {r}"))["reason"]
        .as_str()
        .unwrap()
        .to_string()
}

/// REQ-1, REQ-6: the one line `drop <card> <short head>: <reason>` is on standard error with the
/// reason the answer carries, and the check program had already seen it when it started.
fn assert_notice(r: &Value, card: &str, head: &str, stderr: &Path, snapshot: &Path) {
    let reason = reason_in(r, "dropped", card);
    let line = format!("drop {card} {}: {reason}", &head[..12]);
    let written = fs::read_to_string(stderr).unwrap();
    assert_eq!(
        written.lines().filter(|l| l.starts_with("drop ")).count(),
        1,
        "{written}"
    );
    assert!(
        written.lines().any(|l| l == line),
        "no `{line}` in {written}"
    );
    let seen = fs::read_to_string(snapshot)
        .unwrap_or_else(|e| panic!("the check program never ran ({e}): {r}"));
    assert!(
        seen.lines().any(|l| l == line),
        "the check program started before the line: {seen}"
    );
}

// ---- AC-1: the notice ---------------------------------------------------------------------

/// AC-1 (REQ-1): a head whose card names no SPEC and has a tier 2 verdict is named on standard
/// error before the check starts, and is still listed in `dropped` of the answer.
#[test]
fn notice_a_head_with_no_spec_at_tier_two_is_named_before_the_check() {
    let w = World::new();
    let first = w.review_card("apps/first/");
    let second = w.review_card_linked("apps/second/", None);
    let h_first = w.lane("notes/first.md", "ok\n");
    let h_second = w.lane("notes/second.md", "ok\n");
    w.pass(&first, &h_first);
    w.verdict_row(&second, &w.verdict(&h_second, "pass", 2));
    let (stderr, snapshot) = watch(&w);
    let check = w.script("check.sh", SNAPSHOT_CHECK);
    let r = result(&batch(
        &w,
        &[(&first, &h_first), (&second, &h_second)],
        &check,
        Some(&stderr),
        &[],
    ));
    assert_eq!(names(&r["dropped"]), vec![second.clone()], "{r}");
    assert!(
        reason_in(&r, "dropped", &second)
            .starts_with("no_spec: a verdict of the card states tier 2"),
        "{r}"
    );
    assert_eq!(names(&r["landed"]), vec![first.clone()], "{r}");
    assert_notice(&r, &second, &h_second, &stderr, &snapshot);
}

/// REQ-1: a head that cannot be joined is named before the check as well.
#[test]
fn notice_a_head_that_cannot_join_is_named_before_the_check() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let c2 = w.review_card("apps/2/");
    let c3 = w.review_card("apps/3/");
    // Both heads add the same new file with different text: an add/add conflict at tier 0.
    let h1 = w.lane("notes/shared.md", "one\n");
    let h2 = w.lane("notes/shared.md", "two\n");
    let h3 = w.lane("notes/3.md", "ok\n");
    for (c, h) in [(&c1, &h1), (&c2, &h2), (&c3, &h3)] {
        w.pass(c, h);
    }
    let (stderr, snapshot) = watch(&w);
    let check = w.script("check.sh", SNAPSHOT_CHECK);
    let r = result(&batch(
        &w,
        &[(&c1, &h1), (&c2, &h2), (&c3, &h3)],
        &check,
        Some(&stderr),
        &[],
    ));
    assert_eq!(names(&r["dropped"]), vec![c2.clone()], "{r}");
    assert!(
        reason_in(&r, "dropped", &c2).starts_with("join_failed"),
        "{r}"
    );
    assert_notice(&r, &c2, &h2, &stderr, &snapshot);
}

/// REQ-1: a head the landing would refuse (here no verdict) is named before the check, which runs
/// only for the heads that can land.
#[test]
fn notice_a_head_the_landing_would_refuse_is_named_before_the_check() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let c2 = w.review_card("apps/2/");
    let c3 = w.review_card("apps/3/");
    let h1 = w.lane("notes/1.md", "ok\n");
    let h2 = w.lane("notes/2.md", "ok\n");
    let h3 = w.lane("notes/3.md", "ok\n");
    w.pass(&c1, &h1);
    w.pass(&c3, &h3);
    let (stderr, snapshot) = watch(&w);
    let check = w.script("check.sh", SNAPSHOT_CHECK);
    let r = result(&batch(
        &w,
        &[(&c1, &h1), (&c2, &h2), (&c3, &h3)],
        &check,
        Some(&stderr),
        &[],
    ));
    assert_eq!(names(&r["dropped"]), vec![c2.clone()], "{r}");
    assert!(
        reason_in(&r, "dropped", &c2).starts_with("land_refused: card land refused: no_pass"),
        "{r}"
    );
    assert_eq!(names(&r["landed"]), vec![c1.clone(), c3.clone()], "{r}");
    assert_notice(&r, &c2, &h2, &stderr, &snapshot);
}

// ---- AC-2: the batch preview ---------------------------------------------------------------

/// AC-2 (REQ-2, REQ-4, REQ-6): a head that would land, a head with no PASS and a head with no SPEC
/// at tier 2 are answered, the check program never runs, the ledger and the integration branch
/// are as they were, and the real batch then gives the same reasons.
#[test]
fn batch_preview_answers_each_head_and_changes_nothing() {
    let w = World::new();
    let ok = w.review_card("apps/ok/");
    let no_pass = w.review_card("apps/no-pass/");
    let no_spec = w.review_card_linked("apps/no-spec/", None);
    let h_ok = w.lane("notes/ok.md", "ok\n");
    let h_no_pass = w.lane("notes/no-pass.md", "ok\n");
    let h_no_spec = w.lane("notes/no-spec.md", "ok\n");
    w.pass(&ok, &h_ok);
    w.verdict_row(&no_spec, &w.verdict(&h_no_spec, "pass", 2));
    let pairs = [
        (ok.as_str(), h_ok.as_str()),
        (no_pass.as_str(), h_no_pass.as_str()),
        (no_spec.as_str(), h_no_spec.as_str()),
    ];
    let check = w.script("check.sh", CHECK);
    let (tip, rows) = (w.integ(), events(&w));

    let r = result(&batch(&w, &pairs, &check, None, &["--preflight"]));
    assert_eq!(r["preflight"], json!(true), "{r}");
    assert_eq!(names(&r["would_land"]), vec![ok.clone()], "{r}");
    assert!(r["unjudged"].as_array().unwrap().is_empty(), "{r}");
    let mut dropped = names(&r["dropped"]);
    dropped.sort();
    let mut expected = vec![no_pass.clone(), no_spec.clone()];
    expected.sort();
    assert_eq!(dropped, expected, "{r}");
    let preview_no_pass = reason_in(&r, "dropped", &no_pass);
    let preview_no_spec = reason_in(&r, "dropped", &no_spec);
    assert!(
        preview_no_pass.starts_with("land_refused: card land refused: no_pass"),
        "{r}"
    );
    assert!(
        preview_no_spec.starts_with("no_spec: a verdict of the card states tier 2"),
        "{r}"
    );
    assert_eq!(r["checks_run"], json!(0), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    // REQ-4: no check ran, no ledger row was written and no ref moved.
    assert!(w.ranges().is_empty(), "{:?}", w.ranges());
    assert_eq!(events(&w), rows);
    assert_eq!(w.integ(), tip);
    for card in [&ok, &no_pass, &no_spec] {
        assert_ne!(w.state(card), "done");
    }

    // REQ-6: the landing's own batch gives the same text for the same heads.
    let real = result(&batch(&w, &pairs, &check, None, &[]));
    assert_eq!(reason_in(&real, "dropped", &no_pass), preview_no_pass);
    assert_eq!(reason_in(&real, "dropped", &no_spec), preview_no_spec);
    assert_eq!(names(&real["landed"]), vec![ok.clone()], "{real}");
}

/// REQ-2: a head after a refused one is judged on a join without the refused head, so the heads
/// that can land all answer `would_land`.
#[test]
fn batch_preview_judges_the_heads_after_a_refused_one_without_it() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let c2 = w.review_card("apps/2/");
    let c3 = w.review_card("apps/3/");
    let h1 = w.lane("notes/1.md", "ok\n");
    let h2 = w.lane("notes/2.md", "ok\n");
    let h3 = w.lane("notes/3.md", "ok\n");
    w.pass(&c1, &h1);
    w.pass(&c3, &h3);
    let check = w.script("check.sh", CHECK);
    let (tip, rows) = (w.integ(), events(&w));
    let r = result(&batch(
        &w,
        &[(&c1, &h1), (&c2, &h2), (&c3, &h3)],
        &check,
        None,
        &["--preflight"],
    ));
    assert_eq!(names(&r["would_land"]), vec![c1.clone(), c3.clone()], "{r}");
    assert_eq!(names(&r["dropped"]), vec![c2.clone()], "{r}");
    assert!(r["unjudged"].as_array().unwrap().is_empty(), "{r}");
    assert!(w.ranges().is_empty(), "{:?}", w.ranges());
    assert_eq!(events(&w), rows);
    assert_eq!(w.integ(), tip);
}

/// REQ-3: a head whose refusal cannot be read is `unjudged` with the reason, never `would_land`.
#[test]
fn batch_preview_a_head_whose_refusal_cannot_be_read_is_unjudged() {
    let w = World::new();
    let ok = w.review_card("apps/ok/");
    let unread = w.review_card_linked("apps/unread/", None);
    let h_ok = w.lane("notes/ok.md", "ok\n");
    let h_unread = w.lane("notes/unread.md", "ok\n");
    w.pass(&ok, &h_ok);
    // A verdict row that does not read might state tier 2, so the floor cannot be judged.
    w.verdict_row(&unread, &json!({"verdict": "pass"}));
    w.pass(&unread, &h_unread);
    let check = w.script("check.sh", CHECK);
    let (tip, rows) = (w.integ(), events(&w));
    let r = result(&batch(
        &w,
        &[(&ok, &h_ok), (&unread, &h_unread)],
        &check,
        None,
        &["--preflight"],
    ));
    assert_eq!(names(&r["would_land"]), vec![ok.clone()], "{r}");
    assert_eq!(names(&r["unjudged"]), vec![unread.clone()], "{r}");
    assert!(
        reason_in(&r, "unjudged", &unread).contains("cannot be read"),
        "{r}"
    );
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(w.ranges().is_empty(), "{:?}", w.ranges());
    assert_eq!(events(&w), rows);
    assert_eq!(w.integ(), tip);
}

// ---- AC-3: the single preview --------------------------------------------------------------

fn land_args<'a>(card: &'a str, head: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["land", card, "--head", head, "--by", "leader"];
    args.extend_from_slice(extra);
    args
}

fn message(out: &Output) -> String {
    envelope(out)["error"]["message"]
        .as_str()
        .unwrap()
        .to_string()
}

/// AC-3 (REQ-5): a landable head answers `would_land` and nothing is written or moved.
#[test]
fn single_preview_a_landable_head_would_land_and_writes_nothing() {
    let w = World::new();
    let card = w.review_card("apps/one/");
    let head = w.lane("notes/one.md", "ok\n");
    w.pass(&card, &head);
    let (tip, rows) = (w.integ(), events(&w));
    let r = result(&w.card(Some(S_LEAD), &land_args(&card, &head, &["--preflight"])));
    assert_eq!(r["would_land"], json!(true), "{r}");
    assert_eq!(r["preflight"], json!(true), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(w.integ(), tip);
    assert_eq!(events(&w), rows);
    assert_ne!(w.state(&card), "done");
}

/// AC-3 (REQ-5, REQ-6): a head with no PASS is refused with the very text a real `card land` gives,
/// and neither call writes.
#[test]
fn single_preview_a_head_with_no_pass_is_refused_with_the_text_of_the_landing() {
    let w = World::new();
    let card = w.review_card("apps/one/");
    let head = w.lane("notes/one.md", "ok\n");
    let (tip, rows) = (w.integ(), events(&w));
    let preview = w.card(Some(S_LEAD), &land_args(&card, &head, &["--preflight"]));
    let real = w.card(Some(S_LEAD), &land_args(&card, &head, &[]));
    for out in [&preview, &real] {
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(envelope(out)["ok"], json!(false));
    }
    let (from_preview, from_landing) = (message(&preview), message(&real));
    assert!(from_preview.contains("no_pass"), "{from_preview}");
    assert_eq!(from_preview, from_landing);
    assert_eq!(w.integ(), tip);
    assert_eq!(events(&w), rows);
}

/// C-822: a card that is already done with this very head is answered as done by a real landing,
/// and nothing would land, so the preview says `would_land: false` with the reason `already_done`.
#[test]
fn single_preview_a_card_already_done_with_the_head_does_not_say_would_land() {
    let w = World::new();
    let card = w.review_card("apps/one/");
    let head = w.lane("notes/one.md", "ok\n");
    w.pass(&card, &head);
    let landed = w.card(Some(S_LEAD), &land_args(&card, &head, &[]));
    assert_eq!(envelope(&landed)["ok"], json!(true), "{landed:?}");
    assert_eq!(w.state(&card), "done");
    let (tip, rows) = (w.integ(), events(&w));

    let r = result(&w.card(Some(S_LEAD), &land_args(&card, &head, &["--preflight"])));
    assert_eq!(r["would_land"], json!(false), "{r}");
    assert_eq!(r["reason"], json!("already_done"), "{r}");
    assert_eq!(r["preflight"], json!(true), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(w.integ(), tip);
    assert_eq!(events(&w), rows);
}

/// C-822: the batch preview assumes the scans of a PASS (D-3) and its answer says so.
#[test]
fn batch_preview_says_that_the_scans_were_assumed() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let c2 = w.review_card("apps/2/");
    let h1 = w.lane("notes/1.md", "ok\n");
    let h2 = w.lane("notes/2.md", "ok\n");
    w.pass(&c1, &h1);
    w.pass(&c2, &h2);
    let check = w.script("check.sh", CHECK);
    let r = result(&batch(
        &w,
        &[(&c1, &h1), (&c2, &h2)],
        &check,
        None,
        &["--preflight"],
    ));
    assert_eq!(names(&r["would_land"]), vec![c1.clone(), c2.clone()], "{r}");
    assert_eq!(r["scans_assumed"], json!(true), "{r}");
}
