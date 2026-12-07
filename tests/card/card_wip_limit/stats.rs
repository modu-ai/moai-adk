//! `moai card stats` (SPEC-20261206-dead-session-blockers REQ-12 to REQ-16): what needs a hand,
//! read from the ledger, the session registry and the reservations only.
//!
//! This module (`card_wip_limit/stats.rs`) is a child of `card_wip_limit`, so it reuses that file's world: the lanes of the
//! registry, a card in review that a reviewer passed, and a holder whose launcher left. Ages are
//! set with SQL, so the limit of each situation is crossed exactly. Every command runs against a
//! temporary HOME; the real home folder and the real session registry are never read or written.
#![cfg(unix)]

use super::*;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// The `card stats` object of the fixture.
fn stats_of(w: &World) -> Value {
    result(&w.card(None, &["stats"]))
}

/// A draft card with its own scope; its name.
fn draft_card(w: &World, title: &str) -> String {
    let scope = format!("src/{title}/");
    let added = result(&w.card(None, &["add", "--title", title, "--scope", &scope]));
    added["name"].as_str().unwrap().to_string()
}

/// The card was last changed `secs` seconds ago.
fn age_card(w: &World, card: &str, secs: i64) {
    sql(
        w,
        &format!(
            "UPDATE card SET updated_at = unixepoch() - {secs}, rev = rev + 1 \
             WHERE card_id = {}",
            card_id(card)
        ),
    );
}

/// The verdicts of the card were written `secs` seconds ago. The event table refuses updates in
/// a real ledger, so the guard is lifted in this throwaway one.
fn age_verdict(w: &World, card: &str, secs: i64) {
    sql(
        w,
        &format!(
            "DROP TRIGGER IF EXISTS event_no_update; \
             UPDATE event SET at = unixepoch() - {secs} \
             WHERE card_id = {} AND kind = 'card.verdict'",
            card_id(card)
        ),
    );
}

/// Every note of the card was written `secs` seconds ago. The note table refuses updates in a
/// real ledger, so the guard is lifted in this throwaway one.
fn age_notes(w: &World, card: &str, secs: i64) {
    sql(
        w,
        &format!(
            "DROP TRIGGER IF EXISTS card_note_no_update; \
             UPDATE card_note SET created_at = unixepoch() - {secs} WHERE card_id = {}",
            card_id(card)
        ),
    );
}

/// Closes the card the way `withdraw` (`kind` `card.withdraw`) or `fold` (`card.fold`) does: the
/// state `hold` and the close event behind it.
fn close_by_hand(w: &World, card: &str, kind: &str) {
    let id = card_id(card);
    sql(
        w,
        &format!(
            "UPDATE card SET state = 'hold' WHERE card_id = {id}; \
             INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (lower(hex(randomblob(16))), unixepoch(), 'by-hand', {id}, '{kind}', '{{}}')"
        ),
    );
}

/// The proposal of `card` in a `card stats` object, when there is one.
fn proposal_of<'a>(got: &'a Value, card: &str) -> Option<&'a Value> {
    got["proposals"]
        .as_array()
        .unwrap_or_else(|| panic!("no `proposals` list: {got}"))
        .iter()
        .find(|p| p["card"].as_str() == Some(card))
}

/// The names in a list of entries that carry a `card` key.
fn cards_in(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap_or_else(|| panic!("not a list: {list}"))
        .iter()
        .map(|e| e["card"].as_str().unwrap().to_string())
        .collect()
}

/// AC-7 (REQ-14): a ledger with no card prints every field empty, and nothing is unread.
#[test]
fn stats_an_empty_ledger_prints_every_field() {
    let w = world(None);
    let got = stats_of(&w);
    assert_eq!(got["action"], json!("stats"), "{got}");
    assert_eq!(got["writes"], json!(false), "{got}");
    assert_eq!(got["open"], json!(0), "{got}");
    assert_eq!(got["closed"], json!(0), "{got}");
    assert_eq!(got["waiting_to_land"]["count"], json!(0), "{got}");
    assert_eq!(
        got["waiting_to_land"]["oldest_age_secs"],
        Value::Null,
        "{got}"
    );
    assert_eq!(got["landed_open_criteria"]["count"], json!(0), "{got}");
    assert_eq!(got["landed_open_criteria"]["cards"], json!([]), "{got}");
    assert_eq!(got["ended_reservations"], json!([]), "{got}");
    assert_eq!(got["ended_auditors"], json!([]), "{got}");
    assert_eq!(got["decisions"], json!([]), "{got}");
    assert_eq!(got["proposals"], json!([]), "{got}");
    assert_eq!(got["unread"], json!([]), "{got}");
}

/// AC-7 (REQ-14): a fixture ledger prints each field: the open and closed counts, the passed card
/// that waits to land with its head and age, the reservation of an ended session with its holder,
/// generation and the time its lease runs out, and a decision request nobody answered. The ended
/// session has a proposal at once; the cards inside their limits have none.
#[test]
fn stats_prints_every_field_of_a_fixture_ledger() {
    let (w, c, passed) = passed_world();
    age_verdict(&w, &passed, 30 * MINUTE);
    w.lane("agent-2", &sid(2));
    let ended = w.working(&sid(2), 1).remove(0);
    launcher_left_behind(&w, "agent-2");
    let ready = w.ready_card("src/ready/");
    let draft = draft_card(&w, "draft");
    let gone = draft_card(&w, "gone");
    close_by_hand(&w, &gone, "card.withdraw");
    note_by(
        &w,
        &draft,
        "comment",
        "agent-1",
        "DECISION-QUESTION which one?",
    );
    age_notes(&w, &draft, 10 * MINUTE);

    let got = stats_of(&w);
    assert_eq!(got["writes"], json!(false), "{got}");
    assert_eq!(
        got["open"],
        json!(4),
        "passed, ended, ready and draft are open: {got}"
    );
    assert_eq!(got["closed"], json!(1), "{got}");
    assert_eq!(
        cards_in(&got["waiting_to_land"]["cards"]),
        vec![passed.clone()],
        "{got}"
    );
    let waiting = &got["waiting_to_land"]["cards"][0];
    assert_eq!(waiting["head"], json!(c.a), "{got}");
    let age = waiting["age_secs"].as_i64().unwrap();
    assert!(
        (30 * MINUTE..30 * MINUTE + 60).contains(&age),
        "age {age}: {got}"
    );
    assert_eq!(
        got["waiting_to_land"]["oldest_age_secs"],
        json!(age),
        "{got}"
    );
    assert_eq!(
        cards_in(&got["ended_reservations"]),
        vec![ended.clone()],
        "{got}"
    );
    let entry = &got["ended_reservations"][0];
    assert_eq!(entry["holder"], json!(sid(2)), "{got}");
    assert_eq!(entry["generation"], json!(1), "{got}");
    assert!(entry["release_at"].as_i64().unwrap() > 0, "{got}");
    assert_eq!(cards_in(&got["decisions"]), vec![draft.clone()], "{got}");
    assert_eq!(
        got["decisions"][0]["line"],
        json!("DECISION-QUESTION which one?"),
        "{got}"
    );
    assert_eq!(got["unread"], json!([]), "{got}");

    // Only the ended session is past its limit (none): no other card has a proposal yet.
    let only =
        proposal_of(&got, &ended).unwrap_or_else(|| panic!("no proposal for {ended}: {got}"));
    assert_eq!(only["action"], json!("release"), "{got}");
    assert!(
        only["command"].as_str().unwrap().starts_with(&format!(
            "moai card release {ended} --generation 1 --by leader"
        )),
        "{got}"
    );
    assert_eq!(got["proposals"].as_array().unwrap().len(), 1, "{got}");
    for inside in [&passed, &ready, &draft] {
        assert!(
            proposal_of(&got, inside).is_none(),
            "{inside} is inside its limit: {got}"
        );
    }
}

/// AC-7 (REQ-16): each situation gets its proposal after its limit and not before: a passed head
/// after 2 hours (the exact `card land-batch` command), a decision request after 1 hour (the question),
/// a ready card after a day and a draft after 7 days.
#[test]
fn stats_proposals_come_only_after_the_limit_of_each_situation() {
    let (w, c, passed) = passed_world();
    let ready = w.ready_card("src/ready/");
    let draft = draft_card(&w, "draft");
    let asked = draft_card(&w, "asked");
    note_by(
        &w,
        &asked,
        "comment",
        "agent-1",
        "DECISION-QUESTION which one?",
    );

    // Inside the limits: 1h59m, 23h, 6 days, 59 minutes.
    age_verdict(&w, &passed, 2 * HOUR - MINUTE);
    age_card(&w, &ready, DAY - HOUR);
    age_card(&w, &draft, 6 * DAY);
    age_notes(&w, &asked, HOUR - MINUTE);
    let got = stats_of(&w);
    assert_eq!(got["proposals"], json!([]), "{got}");
    assert_eq!(
        got["needs_a_hand"],
        json!({"count": 0, "first": null}),
        "{got}"
    );

    // Past the limits: 2h01m, 25h, 8 days, 61 minutes.
    age_verdict(&w, &passed, 2 * HOUR + MINUTE);
    age_card(&w, &ready, DAY + HOUR);
    age_card(&w, &draft, 8 * DAY);
    age_notes(&w, &asked, HOUR + MINUTE);
    let got = stats_of(&w);
    assert_eq!(got["proposals"].as_array().unwrap().len(), 4, "{got}");
    // REQ-17: the hand counts the same four cards and names the decision request first.
    assert_eq!(got["needs_a_hand"]["count"], json!(4), "{got}");
    assert_eq!(
        got["needs_a_hand"]["first"],
        json!({
            "card": asked, "card_id": card_id(&asked),
            "situation": "decision_unanswered",
        }),
        "{got}"
    );
    let landing = proposal_of(&got, &passed).unwrap();
    assert_eq!(landing["action"], json!("land"), "{got}");
    assert_eq!(
        landing["command"],
        json!(format!("moai card land-batch {passed}={} --by leader", c.a)),
        "{got}"
    );
    assert_eq!(landing["question"], Value::Null, "{got}");
    let decision = proposal_of(&got, &asked).unwrap();
    assert_eq!(decision["action"], json!("answer_decision"), "{got}");
    assert!(
        decision["question"]
            .as_str()
            .unwrap()
            .contains("DECISION-QUESTION which one?"),
        "{got}"
    );
    assert_eq!(decision["command"], Value::Null, "{got}");
    assert_eq!(
        proposal_of(&got, &ready).unwrap()["action"],
        json!("dispatch_or_withdraw"),
        "{got}"
    );
    assert_eq!(
        proposal_of(&got, &draft).unwrap()["action"],
        json!("ready_or_withdraw"),
        "{got}"
    );
}

/// AC-7 (REQ-16): the leader's later note answers a decision request, and the card has no
/// decision and no proposal then.
#[test]
fn stats_an_answered_decision_request_is_not_listed() {
    let w = world(None);
    let asked = draft_card(&w, "asked");
    note_by(
        &w,
        &asked,
        "comment",
        "agent-1",
        "DECISION-QUESTION which one?",
    );
    age_notes(&w, &asked, 2 * HOUR);
    let got = stats_of(&w);
    assert_eq!(cards_in(&got["decisions"]), vec![asked.clone()], "{got}");
    assert!(proposal_of(&got, &asked).is_some(), "{got}");

    note_by(&w, &asked, "decision", "leader", "take the first one");
    let got = stats_of(&w);
    assert_eq!(got["decisions"], json!([]), "{got}");
    assert!(proposal_of(&got, &asked).is_none(), "{got}");
}

/// AC-7 (REQ-16): a card in two situations gets exactly one proposal, the one that comes first:
/// a draft aged 8 days with an unanswered decision request is proposed the decision.
#[test]
fn stats_a_card_in_two_situations_gets_one_proposal() {
    let w = world(None);
    let both = draft_card(&w, "both");
    note_by(
        &w,
        &both,
        "comment",
        "agent-1",
        "DECISION-QUESTION which one?",
    );
    age_notes(&w, &both, 2 * HOUR);
    age_card(&w, &both, 8 * DAY);
    let got = stats_of(&w);
    assert_eq!(got["proposals"].as_array().unwrap().len(), 1, "{got}");
    assert_eq!(
        proposal_of(&got, &both).unwrap()["action"],
        json!("answer_decision"),
        "{got}"
    );
}

/// AC-7 (REQ-14, REQ-16): a withdrawn or folded card is not open, is counted as closed and gets no
/// proposal, however long it has stood.
#[test]
fn stats_a_withdrawn_or_folded_card_is_closed_and_has_no_proposal() {
    let w = world(None);
    let withdrawn = draft_card(&w, "withdrawn");
    let folded = draft_card(&w, "folded");
    let open = draft_card(&w, "open");
    age_card(&w, &withdrawn, 30 * DAY);
    age_card(&w, &folded, 30 * DAY);
    close_by_hand(&w, &withdrawn, "card.withdraw");
    close_by_hand(&w, &folded, "card.fold");
    let got = stats_of(&w);
    assert_eq!(got["open"], json!(1), "{got}");
    assert_eq!(got["closed"], json!(2), "{got}");
    assert!(proposal_of(&got, &withdrawn).is_none(), "{got}");
    assert!(proposal_of(&got, &folded).is_none(), "{got}");
    assert!(proposal_of(&got, &open).is_none(), "{got}");
}

/// AC-7 (REQ-14): the auditor assigned to a card in review is listed and proposed at once with the
/// `card assign` command when the three-part proof of the work limit holds (the launcher exited,
/// its lock file is there and free, its registry lease ended); an auditor whose launcher holds its
/// lock, or whose registry lease still runs, is not.
#[test]
fn stats_an_ended_auditor_is_listed_and_a_live_one_is_not() {
    let w = world(None);
    let c = commits(&w);
    w.lane("agent-1", &sid(1));
    let card = handed_back(&w, "src/review/", &c.a);
    w.lane("agent-9", &sid(9));
    sql(
        &w,
        &format!(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (lower(hex(randomblob(16))), unixepoch(), 'leader', {}, \
                     'card.audit_assigned', '{{\"auditor\": \"{}\"}}')",
            card_id(&card),
            sid(9)
        ),
    );

    let lock = hold_lock(&w, "agent-9");
    let got = stats_of(&w);
    assert_eq!(
        got["ended_auditors"],
        json!([]),
        "a held lock is a live auditor: {got}"
    );
    assert!(proposal_of(&got, &card).is_none(), "{got}");
    drop(lock);

    // The lock is free and the lock file is there, but the registry lease still runs: the proof
    // the work limit uses has one part missing, so the auditor stays alive.
    let got = stats_of(&w);
    assert_eq!(
        got["ended_auditors"],
        json!([]),
        "an auditor whose registry lease has not ended is alive: {got}"
    );
    assert!(proposal_of(&got, &card).is_none(), "{got}");

    w.expire("agent-9");
    let got = stats_of(&w);
    assert_eq!(
        cards_in(&got["ended_auditors"]),
        vec![card.clone()],
        "{got}"
    );
    assert_eq!(got["ended_auditors"][0]["auditor"], json!(sid(9)), "{got}");
    let entry = proposal_of(&got, &card).unwrap_or_else(|| panic!("no proposal: {got}"));
    assert_eq!(entry["action"], json!("assign_auditor"), "{got}");
    assert!(
        entry["command"]
            .as_str()
            .unwrap()
            .starts_with(&format!("moai card assign {card} --auditor")),
        "{got}"
    );
}

/// AC-7 (REQ-15): a part that cannot be read is printed as `null` and named in `unread`, and every
/// other part is still printed: with the criteria table gone the age of the cards cannot be read,
/// and the ended session still gets its proposal.
#[test]
fn stats_an_unreadable_part_is_named_and_the_rest_is_printed() {
    let (w, _c, _passed) = passed_world();
    w.lane("agent-2", &sid(2));
    let ended = w.working(&sid(2), 1).remove(0);
    launcher_left_behind(&w, "agent-2");
    let draft = draft_card(&w, "draft");
    age_card(&w, &draft, 30 * DAY);

    let got = stats_of(&w);
    assert!(
        proposal_of(&got, &draft).is_some(),
        "the aged draft is proposed: {got}"
    );

    sql(&w, "DROP TABLE card_ac");
    let got = stats_of(&w);
    assert_eq!(got["unread"], json!(["idle_ages"]), "{got}");
    assert_eq!(got["open"], json!(3), "{got}");
    assert_eq!(
        cards_in(&got["ended_reservations"]),
        vec![ended.clone()],
        "{got}"
    );
    assert!(proposal_of(&got, &ended).is_some(), "{got}");
    assert!(
        proposal_of(&got, &draft).is_none(),
        "a card whose age cannot be read has no proposal: {got}"
    );
}

/// AC-6 (REQ-12): `card list` and `card stats` count the same open cards: a draft and a ready card
/// are open, a done, a withdrawn and a folded card are not.
#[test]
fn open_count_card_list_and_card_stats_agree() {
    let w = world(None);
    let _draft = draft_card(&w, "draft");
    let _ready = w.ready_card("src/ready/");
    let withdrawn = draft_card(&w, "withdrawn");
    let folded = draft_card(&w, "folded");
    close_by_hand(&w, &withdrawn, "card.withdraw");
    close_by_hand(&w, &folded, "card.fold");
    sql(
        &w,
        "INSERT INTO card (title, state, created_by, created_at, updated_at, closed_at) \
         VALUES ('done', 'done', 'tester', 1, 2, 2)",
    );

    let list = result(&w.card(None, &["list"]));
    let stats = stats_of(&w);
    assert_eq!(list["open"], json!(2), "{list}");
    assert_eq!(stats["open"], json!(2), "{stats}");
    assert_eq!(list["open"], stats["open"]);
    // The open count is the ledger's, not what a filter shows.
    let filtered = result(&w.card(None, &["list", "--state", "ready"]));
    assert_eq!(filtered["count"], json!(1), "{filtered}");
    assert_eq!(filtered["open"], json!(2), "{filtered}");
}

/// C-830 AC-1 and AC-2: a card in review whose passed head the integration branch already holds is
/// not waiting to land; it is counted apart as landed with criteria still open. A passed head the
/// branch does not hold keeps waiting. With no readable integration branch nothing is split and
/// nothing is unread.
#[test]
fn stats_a_head_the_integration_branch_holds_is_not_waiting_to_land() {
    let (w, c, landed) = passed_world();
    // No `integ` branch yet: the old answer, and the new list is there and empty.
    let got = stats_of(&w);
    assert_eq!(
        cards_in(&got["waiting_to_land"]["cards"]),
        vec![landed.clone()],
        "{got}"
    );
    assert_eq!(got["landed_open_criteria"]["count"], json!(0), "{got}");
    assert_eq!(got["landed_open_criteria"]["cards"], json!([]), "{got}");
    assert_eq!(got["unread"], json!([]), "{got}");

    // A second passed card whose head the branch will not hold.
    let waiting = handed_back(&w, "src/other/", &c.b);
    verdict(&w, &c, 7, &waiting, &c.b, "pass");
    git_in(&w.project, &["branch", "integ", &c.a]);

    let got = stats_of(&w);
    assert_eq!(
        cards_in(&got["waiting_to_land"]["cards"]),
        vec![waiting.clone()],
        "{got}"
    );
    assert_eq!(got["waiting_to_land"]["count"], json!(1), "{got}");
    assert_eq!(
        cards_in(&got["landed_open_criteria"]["cards"]),
        vec![landed.clone()],
        "{got}"
    );
    assert_eq!(got["landed_open_criteria"]["count"], json!(1), "{got}");
    let entry = &got["landed_open_criteria"]["cards"][0];
    assert_eq!(entry["head"], json!(c.a), "{got}");
    assert!(entry["age_secs"].as_i64().is_some(), "{got}");
    assert_eq!(got["unread"], json!([]), "{got}");
}
