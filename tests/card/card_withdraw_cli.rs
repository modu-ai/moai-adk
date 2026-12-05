//! `card withdraw` (no schema change): a withdrawn card is refused by `card take` with its
//! withdrawal reason, and the default `card list` omits it while an explicit state filter
//! still answers as before. The withdrawn mark is the free event kind `card.withdraw` beside
//! the existing `hold` state, written through the wired `card withdraw` CLI action or the
//! ledger function it calls. Every case runs in a temporary HOME; the real `~/.moai` is not
//! read or written.

use crate::common;

use common::home::TempHome;
use moai_cli::ledger::{self, WriteLedger};
use serde_json::{json, Value};
use std::process::Output;

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";

fn run(home: &TempHome, args: &[&str]) -> Output {
    home.command(args)
        .env(SESSION_VAR, S_A)
        .output()
        .expect("run moai")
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
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// Asserts exit 1 and returns the whole refusal envelope.
fn refusal(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    v
}

/// A registered project with two ready cards: C-1 and C-2, both plain.
fn two_ready_cards() -> (TempHome, String) {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    let p = project.to_str().unwrap().to_string();
    for title in ["withdraw me", "plain card"] {
        let added = result(&run(
            &home,
            &[
                "card",
                "add",
                "--title",
                title,
                "--ac",
                "fixture",
                "--scope",
                "apps/demo/",
                "--project",
                &p,
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&run(&home, &["card", "ready", &name, "--project", &p]));
    }
    (home, p)
}

/// [`two_ready_cards`] with C-1 withdrawn through the ledger function the CLI action calls.
fn world() -> (TempHome, String) {
    let (home, p) = two_ready_cards();
    let mut w: WriteLedger = ledger::open_write(home.path(), "demo").unwrap();
    moai_cli::ledger::workflow::withdraw(
        &mut w,
        1,
        "superseded by another card",
        "leader",
        Some(S_A),
    )
    .unwrap();
    drop(w);
    (home, p)
}

/// SPEC-20261124-card-help-gates AC-6 (REQ-4): the refusal of a withdrawn card still says
/// `withdrawn: <reason>`; only a folded card's refusal says `folded into` instead.
#[test]
fn take_of_a_withdrawn_card_still_says_withdrawn() {
    let (home, p) = world();
    let v = refusal(&run(&home, &["card", "take", "C-1", "--project", &p]));
    let message = v["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("withdrawn: superseded by another card"),
        "{message}"
    );
    assert!(!message.contains("folded"), "{message}");
}

#[test]
fn take_on_a_withdrawn_card_names_the_reason_and_keeps_the_kind() {
    let (home, p) = world();
    let v = refusal(&run(&home, &["card", "take", "C-1", "--project", &p]));
    assert_eq!(v["error"]["kind"], json!("conflict"), "{v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("superseded by another card"),
        "the refusal names the withdrawal reason: {message}"
    );
}

#[test]
fn list_omits_the_withdrawn_card_until_all_is_asked() {
    let (home, p) = world();
    let before = home.snapshot();
    let listed = result(&run(&home, &["card", "list", &p]));
    assert_eq!(listed["count"], json!(1), "{listed}");
    assert_eq!(listed["cards"][0]["name"], json!("C-2"), "{listed}");
    let all = result(&run(&home, &["card", "list", "--all", &p]));
    assert_eq!(all["count"], json!(2), "{all}");
    assert_eq!(home.snapshot(), before, "reading the list wrote nothing");
}

#[test]
fn a_hold_card_without_a_withdraw_keeps_the_plain_refusal() {
    let (home, p) = world();
    {
        let mut w: WriteLedger = ledger::open_write(home.path(), "demo").unwrap();
        w.with_write_tx(|tx, now| {
            Ok(tx.execute(
                "UPDATE card SET state = 'hold', updated_at = ?2 WHERE card_id = 2",
                rusqlite::params![2, now],
            )?)
        })
        .unwrap();
    }
    let v = refusal(&run(&home, &["card", "take", "C-2", "--project", &p]));
    assert_eq!(v["error"]["kind"], json!("conflict"), "{v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(
        !message.contains("withdrawn"),
        "a plain hold card keeps the plain wording: {message}"
    );
}

/// The wired `card withdraw` action end to end: the card moves to hold, take refuses naming
/// the reason, the default list hides it, and an explicit state filter still answers as
/// before (pins audit findings B-1 and B-2). `card show` and the kept row name the close on
/// their `state` keys (`withdrawn`, C-795) while the stored state stays `hold`.
#[test]
fn the_wired_withdraw_action_refuses_take_and_hides_from_the_default_list() {
    let (home, p) = two_ready_cards();
    // `project` is the positional argument of `card withdraw` (default ".").
    let v = result(&run(
        &home,
        &[
            "card",
            "withdraw",
            "C-1",
            "--reason",
            "superseded by a newer card",
            "--by",
            "leader",
            &p,
        ],
    ));
    assert_eq!(v["state"], json!("hold"), "{v}");
    // C-795: `card show` names the close (`withdrawn`) on the `state` key.
    let shown = result(&run(&home, &["card", "show", "C-1", "--project", &p]));
    assert_eq!(shown["state"], json!("withdrawn"), "{shown}");
    let r = refusal(&run(&home, &["card", "take", "C-1", "--project", &p]));
    assert_eq!(r["error"]["kind"], json!("conflict"), "{r}");
    assert!(
        r["error"]["message"]
            .as_str()
            .unwrap()
            .contains("superseded by a newer card"),
        "{r}"
    );
    let listed = result(&run(&home, &["card", "list", &p]));
    assert_eq!(listed["count"], json!(1), "{listed}");
    // An explicit state filter behaves as before: the withdrawn card is shown when asked.
    let holds = result(&run(&home, &["card", "list", "--state", "hold", &p]));
    assert_eq!(holds["count"], json!(1), "{holds}");
    assert_eq!(holds["cards"][0]["name"], json!("C-1"), "{holds}");
    // C-795: the row the state filter keeps names the close (`withdrawn`) on its `state` key.
    assert_eq!(holds["cards"][0]["state"], json!("withdrawn"), "{holds}");
}

/// A withdrawn card whose state leaves `hold` shows in the default list again — the hiding
/// belongs to the withdrawn hold, not to the event forever — and its take refusal keeps the
/// plain wording, without the stale withdrawal reason (audit N-2).
#[test]
fn a_withdrawn_card_that_leaves_hold_shows_in_the_default_list_again() {
    let (home, p) = world();
    {
        let mut w: WriteLedger = ledger::open_write(home.path(), "demo").unwrap();
        w.with_write_tx(|tx, now| {
            Ok(tx.execute(
                "UPDATE card SET state = 'ready', updated_at = ?2 WHERE card_id = 1",
                rusqlite::params![1, now],
            )?)
        })
        .unwrap();
    }
    let listed = result(&run(&home, &["card", "list", &p]));
    assert_eq!(listed["count"], json!(2), "{listed}");
    let names: Vec<&str> = listed["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"C-1"), "{listed}");
    // Back to draft, the refusal is the plain one: no stale withdrawal reason.
    {
        let mut w: WriteLedger = ledger::open_write(home.path(), "demo").unwrap();
        w.with_write_tx(|tx, now| {
            Ok(tx.execute(
                "UPDATE card SET state = 'draft', updated_at = ?2 WHERE card_id = 1",
                rusqlite::params![1, now],
            )?)
        })
        .unwrap();
    }
    let r = refusal(&run(&home, &["card", "take", "C-1", "--project", &p]));
    let message = r["error"]["message"].as_str().unwrap();
    assert!(
        !message.contains("withdrawn:"),
        "no stale withdrawal reason: {message}"
    );
    assert!(message.contains("`draft`"), "{message}");
}

/// The help of `take` and `withdraw` keeps each command's own first line — a variant
/// inserted between another's doc lines regressed both (audit D-B3).
#[test]
fn the_take_and_withdraw_help_first_lines_stay_apart() {
    let home = TempHome::new();
    let take_out = run(&home, &["card", "take", "--help"]);
    let take = String::from_utf8_lossy(&take_out.stdout);
    assert!(take.contains("Take a ready card for a holder"), "{take}");
    assert!(
        !take.contains("Withdraw a draft, ready, active or review card"),
        "take's help carries withdraw's first line: {take}"
    );
    let withdraw_out = run(&home, &["card", "withdraw", "--help"]);
    let withdraw = String::from_utf8_lossy(&withdraw_out.stdout);
    assert!(
        withdraw.contains("Withdraw a draft, ready, active or review card"),
        "{withdraw}"
    );
    assert!(
        !withdraw.contains("Take a ready card for a holder"),
        "withdraw's help carries take's first line: {withdraw}"
    );
}

// ---- SPEC-20261124-card-fold-stale: a card whose lease ended ----------------------------------

use moai_cli::ledger::close::{self, CloseError};

fn sql(home: &TempHome, statement: &str) {
    let mut w: WriteLedger = ledger::open_write(home.path(), "demo").unwrap();
    w.with_write_tx(|tx, _| {
        tx.execute_batch(statement)?;
        Ok(())
    })
    .unwrap();
}

fn rows(home: &TempHome, query: &str) -> Vec<String> {
    let l = ledger::open_read_only(home.path(), "demo").unwrap();
    let mut st = l.conn().prepare(query).unwrap();
    st.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// The parts of the ledger a withdraw writes, as text.
fn dump(home: &TempHome) -> Vec<String> {
    let mut all = Vec::new();
    for query in [
        "SELECT card_id || ':' || state || ':' || rev FROM card ORDER BY card_id",
        "SELECT event_id || ':' || kind || ':' || ifnull(card_id, '') FROM event ORDER BY event_id",
        "SELECT card_id || ':' || generation || ':' || status || ':' || lease_until \
         FROM reservation ORDER BY reservation_id",
    ] {
        all.extend(rows(home, query));
    }
    all
}

fn withdraw_as(home: &TempHome, card: i64, by: &str) -> Result<(), CloseError> {
    let mut w: WriteLedger = ledger::open_write(home.path(), "demo").unwrap();
    close::withdraw(&mut w, card, "lease ended, nobody works on it", by, None)
}

/// AC-6 and AC-7: the leader withdraws an `active` card whose `held` lease ended in one step; a
/// live lease and a caller that is not the leader are refused and write nothing; the lane's
/// worktree folder is left as it is.
#[test]
fn the_leader_withdraws_a_card_whose_lease_ended_and_a_live_lease_is_refused() {
    let (home, p) = two_ready_cards();
    let worktree = home.path().join("lane-worktree");
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::write(worktree.join("keep.txt"), "work in progress\n").unwrap();
    result(&run(
        &home,
        &[
            "card",
            "take",
            "C-1",
            "--worktree",
            worktree.to_str().unwrap(),
            "--project",
            &p,
        ],
    ));

    let before = dump(&home);
    let err = withdraw_as(&home, 1, "leader").unwrap_err();
    assert!(
        matches!(err, CloseError::Held { .. }),
        "a live lease: {err:?}"
    );
    assert!(dump(&home) == before, "a refused withdraw wrote something");

    sql(
        &home,
        "UPDATE reservation SET lease_until = unixepoch() - 5 WHERE card_id = 1",
    );
    let before = dump(&home);
    let err = withdraw_as(&home, 1, "lane").unwrap_err();
    assert!(matches!(err, CloseError::LeaderOnly { .. }), "{err:?}");
    assert!(dump(&home) == before, "a refused withdraw wrote something");

    withdraw_as(&home, 1, "leader").unwrap();
    assert_eq!(
        rows(&home, "SELECT state FROM card WHERE card_id = 1"),
        ["hold"]
    );
    assert_eq!(
        rows(&home, "SELECT status FROM reservation WHERE card_id = 1"),
        ["released"]
    );
    let events = rows(
        &home,
        "SELECT payload FROM event WHERE card_id = 1 AND kind = 'card.withdraw'",
    );
    assert_eq!(events.len(), 1, "{events:?}");
    let payload: Value = serde_json::from_str(&events[0]).unwrap();
    assert_eq!(payload["released"]["holder"], json!(S_A), "{payload}");
    assert_eq!(payload["released"]["generation"], json!(1), "{payload}");
    assert!(payload["released"]["lease_until"].is_i64(), "{payload}");
    assert!(
        worktree.join("keep.txt").is_file(),
        "the withdraw leaves the worktree folder alone"
    );

    let v = refusal(&run(&home, &["card", "take", "C-1", "--project", &p]));
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("lease ended, nobody works on it"),
        "take names the reason: {v}"
    );
}

/// AC-7: a reservation that is not `held` belongs to `recover`; the withdraw refuses it.
#[test]
fn a_reservation_that_is_not_held_is_refused() {
    for status in ["held_for_review", "expired_candidate"] {
        let (home, p) = two_ready_cards();
        result(&run(&home, &["card", "take", "C-1", "--project", &p]));
        sql(
            &home,
            &format!(
                "UPDATE reservation SET status = '{status}', lease_until = unixepoch() - 5 \
                 WHERE card_id = 1"
            ),
        );
        let before = dump(&home);
        let err = withdraw_as(&home, 1, "leader").unwrap_err();
        assert!(
            matches!(err, CloseError::ReservationNotHeld { .. }),
            "{status}: {err:?}"
        );
        assert!(
            dump(&home) == before,
            "{status}: a refused withdraw wrote something"
        );
    }
}

/// D-6: a `review` card nobody holds can be withdrawn without the leader word; a `done` card
/// cannot; a `draft` and a `ready` card nobody holds are withdrawn as before.
#[test]
fn a_review_card_nobody_holds_is_withdrawn_and_a_done_card_is_not() {
    let (home, p) = two_ready_cards();
    result(&run(&home, &["card", "take", "C-1", "--project", &p]));
    result(&run(
        &home,
        &[
            "card",
            "review",
            "C-1",
            "--generation",
            "1",
            "--project",
            &p,
        ],
    ));
    sql(
        &home,
        "UPDATE reservation SET status = 'released' WHERE card_id = 1",
    );
    withdraw_as(&home, 1, "lane").unwrap();
    assert_eq!(
        rows(&home, "SELECT state FROM card WHERE card_id = 1"),
        ["hold"]
    );

    sql(
        &home,
        "INSERT INTO card (title, state, created_by, created_at, updated_at, closed_at) \
         VALUES ('done card', 'done', 'fixture', 1, 1, 1)",
    );
    let before = dump(&home);
    let err = withdraw_as(&home, 3, "leader").unwrap_err();
    assert!(matches!(err, CloseError::WrongState { .. }), "{err:?}");
    assert!(dump(&home) == before, "a refused withdraw wrote something");

    withdraw_as(&home, 2, "lane").unwrap();
    assert_eq!(
        rows(&home, "SELECT state FROM card WHERE card_id = 2"),
        ["hold"]
    );
}

/// AC-6 and AC-7 through the wired action: a lapsed lease is refused for a caller that is not the
/// leader and withdrawn for the leader in one call; a live lease is refused.
#[cfg(unix)]
#[test]
fn the_wired_withdraw_ends_a_lapsed_lease_only_for_the_leader() {
    let (home, p) = two_ready_cards();
    // The lane's worktree folder holds work in progress and, beside it, a link to a folder
    // outside it: the withdraw ends a reservation and deletes nothing, link or not.
    let worktree = home.path().join("lane-worktree");
    let outside = home.path().join("outside");
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(worktree.join("keep.txt"), "work in progress\n").unwrap();
    std::fs::write(outside.join("other.txt"), "not the lane's\n").unwrap();
    std::os::unix::fs::symlink(&outside, worktree.join("link")).unwrap();
    result(&run(
        &home,
        &[
            "card",
            "take",
            "C-1",
            "--worktree",
            worktree.to_str().unwrap(),
            "--project",
            &p,
        ],
    ));
    let call = |by: &str| {
        run(
            &home,
            &[
                "card",
                "withdraw",
                "C-1",
                "--reason",
                "the lane is gone",
                "--by",
                by,
                &p,
            ],
        )
    };
    let v = refusal(&call("leader"));
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("lease has not ended"),
        "a live lease: {v}"
    );

    sql(
        &home,
        "UPDATE reservation SET lease_until = unixepoch() - 5 WHERE card_id = 1",
    );
    let before = dump(&home);
    let v = refusal(&call("lane"));
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--by leader"),
        "{v}"
    );
    assert!(dump(&home) == before, "a refused withdraw wrote something");

    let v = result(&call("leader"));
    assert_eq!(v["state"], json!("hold"), "{v}");
    assert_eq!(
        rows(&home, "SELECT status FROM reservation WHERE card_id = 1"),
        ["released"]
    );
    assert!(worktree.join("keep.txt").is_file(), "the worktree is kept");
    assert!(
        worktree.join("link").is_symlink() && outside.join("other.txt").is_file(),
        "the link and what it points at are kept"
    );
}

/// REQ-10: the wired withdraw still takes a card by the source number it was imported with.
#[test]
fn the_wired_withdraw_takes_a_card_by_its_source_number() {
    let (home, p) = two_ready_cards();
    sql(
        &home,
        "INSERT INTO card (title, created_by, created_at, updated_at, source_host, \
                           source_project, source_number) \
         VALUES ('imported', 'x', 1, 1, 'github', 'o/a', 3066)",
    );
    let v = result(&run(
        &home,
        &[
            "card",
            "withdraw",
            "#3066",
            "--reason",
            "not needed",
            "--by",
            "lane",
            &p,
        ],
    ));
    assert_eq!(v["card"], json!("C-3"), "{v}");
    assert_eq!(
        rows(&home, "SELECT state FROM card WHERE card_id = 3"),
        ["hold"]
    );
}

// ---- the legacy `hold` card (C-752): a state of `hold` with no close event behind it ------------
//
// The historical ledger carries cards whose state is `hold` with no `card.withdraw` or
// `card.fold` event behind it and no structured HOLD in force. Closing such a card is the
// leader's: a non-leader is refused naming `--by leader`, a structured HOLD names `card
// unhold`, and a card that already carries its close event keeps the plain wrong-state refusal.

/// A legacy `hold` card nobody holds is withdrawn only by the leader: the non-leader call is
/// refused naming `--by leader` and writes nothing; the leader's call keeps the state `hold`
/// and writes one `card.withdraw` carrying the reason and the by and no `released` part
/// (nothing held the card); the default `card list` then hides the card while `--all` keeps
/// showing it, and `card take` refuses it naming the reason.
#[test]
fn a_legacy_hold_card_is_withdrawn_only_by_the_leader() {
    let (home, p) = two_ready_cards();
    sql(
        &home,
        "UPDATE card SET state = 'hold', updated_at = unixepoch() WHERE card_id = 2",
    );
    let call = |by: &str| {
        run(
            &home,
            &[
                "card",
                "withdraw",
                "C-2",
                "--reason",
                "closed long ago as a legacy hold",
                "--by",
                by,
                &p,
            ],
        )
    };

    let before = dump(&home);
    let v = refusal(&call("lane"));
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--by leader"),
        "the refusal names the leader word: {v}"
    );
    assert!(dump(&home) == before, "a refused withdraw wrote something");
    assert_eq!(
        rows(
            &home,
            "SELECT CAST(count(*) AS TEXT) FROM event \
             WHERE card_id = 2 AND kind = 'card.withdraw'"
        ),
        ["0"]
    );

    let v = result(&call("leader"));
    assert_eq!(v["state"], json!("hold"), "{v}");
    let events = rows(
        &home,
        "SELECT payload FROM event WHERE card_id = 2 AND kind = 'card.withdraw'",
    );
    assert_eq!(events.len(), 1, "{events:?}");
    let payload: Value = serde_json::from_str(&events[0]).unwrap();
    assert_eq!(
        payload["reason"],
        json!("closed long ago as a legacy hold"),
        "{payload}"
    );
    assert_eq!(payload["by"], json!("leader"), "{payload}");
    assert!(
        payload["released"].is_null(),
        "no reservation existed: {payload}"
    );

    let listed = result(&run(&home, &["card", "list", &p]));
    assert_eq!(listed["count"], json!(1), "{listed}");
    assert_eq!(listed["cards"][0]["name"], json!("C-1"), "{listed}");
    let all = result(&run(&home, &["card", "list", "--all", &p]));
    assert_eq!(all["count"], json!(2), "{all}");

    let r = refusal(&run(&home, &["card", "take", "C-2", "--project", &p]));
    assert!(
        r["error"]["message"]
            .as_str()
            .unwrap()
            .contains("withdrawn: closed long ago as a legacy hold"),
        "{r}"
    );
}

/// A legacy `hold` card whose reservation lease lapsed ends that reservation in the same
/// close: the reservation is `released` and the event carries the former holder, generation
/// and lease; the state stays `hold`. A caller that is not the leader is refused naming
/// `--by leader` and writes nothing.
#[test]
fn a_legacy_hold_card_with_a_lapsed_lease_ends_the_reservation_for_the_leader() {
    let (home, p) = two_ready_cards();
    result(&run(&home, &["card", "take", "C-1", "--project", &p]));
    sql(
        &home,
        "UPDATE card SET state = 'hold', updated_at = unixepoch() WHERE card_id = 1; \
         UPDATE reservation SET lease_until = unixepoch() - 5 WHERE card_id = 1",
    );

    let before = dump(&home);
    let err = withdraw_as(&home, 1, "lane").unwrap_err();
    assert!(
        err.to_string().contains("--by leader"),
        "the refusal names the leader word: {err}"
    );
    assert!(dump(&home) == before, "a refused withdraw wrote something");

    withdraw_as(&home, 1, "leader").unwrap();
    assert_eq!(
        rows(&home, "SELECT state FROM card WHERE card_id = 1"),
        ["hold"]
    );
    assert_eq!(
        rows(&home, "SELECT status FROM reservation WHERE card_id = 1"),
        ["released"]
    );
    let events = rows(
        &home,
        "SELECT payload FROM event WHERE card_id = 1 AND kind = 'card.withdraw'",
    );
    assert_eq!(events.len(), 1, "{events:?}");
    let payload: Value = serde_json::from_str(&events[0]).unwrap();
    assert_eq!(payload["released"]["holder"], json!(S_A), "{payload}");
    assert_eq!(payload["released"]["generation"], json!(1), "{payload}");
    assert!(payload["released"]["lease_until"].is_i64(), "{payload}");
}

/// A legacy `hold` state with a structured HOLD still in force is not closable: the leader's
/// withdraw is refused naming `card unhold` and writes nothing; after the HOLD is lifted the
/// same call succeeds.
#[test]
fn a_structured_hold_still_requires_unhold() {
    let (home, p) = two_ready_cards();
    result(&run(
        &home,
        &[
            "card",
            "hold",
            "C-1",
            "--category",
            "other",
            "--reason",
            "waiting on the decision",
            "--by",
            "goos",
            "--project",
            &p,
        ],
    ));
    // The historical shape: the state moved to `hold` while the HOLD stayed in force.
    sql(
        &home,
        "UPDATE card SET state = 'hold', updated_at = unixepoch() WHERE card_id = 1",
    );

    let before = dump(&home);
    let err = withdraw_as(&home, 1, "leader").unwrap_err();
    assert!(
        err.to_string().contains("card unhold"),
        "the refusal names the lift: {err}"
    );
    assert!(dump(&home) == before, "a refused withdraw wrote something");

    result(&run(
        &home,
        &[
            "card",
            "unhold",
            "C-1",
            "--reason",
            "the decision is made",
            "--by",
            "goos",
            "--project",
            &p,
        ],
    ));
    withdraw_as(&home, 1, "leader").unwrap();
    assert_eq!(
        rows(&home, "SELECT state FROM card WHERE card_id = 1"),
        ["hold"]
    );
    assert_eq!(
        rows(
            &home,
            "SELECT CAST(count(*) AS TEXT) FROM event \
             WHERE card_id = 1 AND kind = 'card.withdraw'"
        ),
        ["1"]
    );
}

/// C-795: a legacy `hold` card with no close event behind it keeps showing `hold` on the
/// `state` key — the derived label belongs to a close (`card.withdraw` or `card.fold`), not
/// to the stored state — and no structured HOLD reads beside it.
#[test]
fn a_legacy_hold_without_a_close_event_still_shows_hold() {
    let (home, p) = two_ready_cards();
    sql(
        &home,
        "UPDATE card SET state = 'hold', updated_at = unixepoch() WHERE card_id = 2",
    );
    let shown = result(&run(&home, &["card", "show", "C-2", "--project", &p]));
    assert_eq!(shown["state"], json!("hold"), "{shown}");
    assert!(
        shown["hold"].is_null(),
        "no structured HOLD in force: {shown}"
    );
    let all = result(&run(&home, &["card", "list", "--all", &p]));
    let row = all["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == json!("C-2"))
        .unwrap();
    assert_eq!(row["state"], json!("hold"), "{row}");
}

/// C-795: a structured HOLD in force on a `hold` card with no close event keeps the plain
/// `hold` label on the `state` key, and the card's `hold` field stays visible beside it.
#[test]
fn a_structured_hold_without_a_close_event_still_shows_hold() {
    let (home, p) = two_ready_cards();
    result(&run(
        &home,
        &[
            "card",
            "hold",
            "C-1",
            "--category",
            "money",
            "--reason",
            "waiting on the contract",
            "--by",
            "goos",
            "--project",
            &p,
        ],
    ));
    // The historical shape: the state moved to `hold` while the HOLD stayed in force.
    sql(
        &home,
        "UPDATE card SET state = 'hold', updated_at = unixepoch() WHERE card_id = 1",
    );
    let shown = result(&run(&home, &["card", "show", "C-1", "--project", &p]));
    assert_eq!(shown["state"], json!("hold"), "{shown}");
    assert_eq!(shown["hold"]["category"], json!("money"), "{shown}");
    assert_eq!(
        shown["hold"]["reason"],
        json!("waiting on the contract"),
        "{shown}"
    );
    let holds = result(&run(&home, &["card", "list", "--state", "hold", &p]));
    let row = holds["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == json!("C-1"))
        .unwrap();
    assert_eq!(row["state"], json!("hold"), "{row}");
}
