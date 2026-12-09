//! The lane and leader workflow texts carry the rule of SPEC-20261209-card-rescue-wip: a lane
//! commits what exists after every finished step (REQ-14), and the leader names `card rescue` for
//! a holder that ended with uncommitted work (REQ-15). The texts are read from the source tree.

use std::fs;

const MANIFEST: &str = env!("CARGO_MANIFEST_DIR");

fn workflow(name: &str) -> String {
    let path = format!("{MANIFEST}/skills/moai/workflows/{name}.md");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The paragraph of `text` that holds `needle`, whole.
fn paragraph<'a>(text: &'a str, needle: &str) -> &'a str {
    text.split("\n\n")
        .find(|p| p.contains(needle))
        .unwrap_or_else(|| panic!("no paragraph holds {needle:?}"))
}

/// Whether `text` holds a card number such as `C-887`: a `C-` that does not follow a letter,
/// digit or hyphen and is followed by a digit.
fn has_card_number(text: &str) -> bool {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(2)).any(|i| {
        bytes[i] == b'C'
            && bytes[i + 1] == b'-'
            && bytes[i + 2].is_ascii_digit()
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'-'))
    })
}

/// AC-8 (REQ-14): the `agent` workflow tells a lane to commit after every finished step and before
/// it starts a check, waits or writes a `LANE-BLOCKED` note, by explicit pathspec, as
/// `wip(<SPEC id>): <step>`.
#[test]
fn the_agent_workflow_tells_a_lane_to_commit_after_every_step() {
    let text = workflow("agent");
    let wip = paragraph(&text, "**WIP commits.**");
    for needle in [
        "After every finished step of the card",
        "before it starts a check, begins to wait or writes a `LANE-BLOCKED` note",
        "by explicit pathspec",
        "`wip(<SPEC id>): <step>`",
        "moai trailers",
        "`moai card rescue`",
    ] {
        assert!(
            wip.contains(needle),
            "the WIP paragraph lacks {needle:?}: {wip}"
        );
    }
    assert!(!has_card_number(wip), "{wip}");
}

/// AC-8 (REQ-15): the `leader` workflow names `card rescue` in the row of a card held by a session
/// that is gone, with the order (rescue, then release) and what refuses it.
#[test]
fn the_leader_workflow_names_card_rescue_for_a_gone_holder() {
    let text = workflow("leader");
    let row = text
        .lines()
        .find(|l| l.starts_with("| a card held by a session that is gone |"))
        .expect("the gone-holder row");
    for needle in [
        "moai card rescue <card> --generation <g> --by leader --reason",
        "as one commit on the reserved branch",
        "deletes, resets and stashes nothing",
        "a merge in progress",
        "a credential-shaped file",
        "`kept_commits`",
    ] {
        assert!(
            row.contains(needle),
            "the gone-holder row lacks {needle:?}: {row}"
        );
    }
    assert!(!has_card_number(row), "{row}");
}

/// The card-number scan itself: a card number is found, and a SPEC id or a word that ends in `C`
/// is not.
#[test]
fn the_card_number_scan_tells_a_card_number_from_a_spec_id() {
    assert!(has_card_number("see C-887 for it"));
    assert!(has_card_number("(C-12)"));
    assert!(!has_card_number("SPEC-20261209-card-rescue-wip"));
    assert!(!has_card_number("a SPEC-C-1"));
    assert!(!has_card_number("ABC-1"));
}
