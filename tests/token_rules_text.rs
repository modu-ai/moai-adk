//! SPEC-20261213-token-saving-rules: the text half. The question bank holds one row for the
//! leader's auto-compact window and the project workflow names it; the loop reference states the
//! round pace, the clearing of a finished lane and the review context rules; the leader workflow,
//! the NeXT-Flow reference and `CLAUDE.md` each point to it, and no size cap grew to make room.
//! The texts are read from the checked-in tree; no process is started.

use std::fs;
use std::path::Path;

fn read(rel: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const BANK: &str = "skills/moai/references/internal/interview.md";
const PROJECT: &str = "skills/moai/workflows/project.md";
const LOOP: &str = "skills/moai/references/internal/loop.md";
const LEADER: &str = "skills/moai/workflows/leader.md";
const NEXT_FLOW: &str = "skills/moai/references/flows/next-flow.md";
const CLAUDE_MD: &str = "CLAUDE.md";

/// AC-7 (REQ-9, REQ-10): the question bank holds no Leader window row, the project workflow names
/// no leader window question and no profile key for it, and the second follow-up call keeps the
/// two rows it asks.
#[test]
fn interview_row_removed() {
    let bank = read(BANK);
    assert!(
        !bank.lines().any(|l| l.starts_with("| Leader window |")),
        "the question bank still has a Leader window row"
    );
    assert!(
        !bank.contains("Leader window"),
        "the bank names the question"
    );
    assert!(
        bank.contains("the minimal checks and the Landing check in the second"),
        "the section names the rows of its second call"
    );
    assert!(
        bank.contains("A value the profile already holds is shown in the confirmation and asked again only when the user marks it wrong."),
        "a held value is shown, not asked"
    );

    let project = read(PROJECT);
    let follow_up = project
        .lines()
        .find(|l| l.starts_with("   - NeXT-Flow follow-up"))
        .expect("the follow-up step");
    assert!(!follow_up.contains("Leader window"), "{follow_up}");
    assert!(!follow_up.contains("leader_autocompact"), "{follow_up}");
    for text in [
        "none of the three rows",
        "A follow-up value the profile already holds is shown in the confirmation and asked again only when the user marks it wrong.",
    ] {
        assert!(follow_up.contains(text), "{text:?} is missing from: {follow_up}");
    }
}

/// AC-8 (REQ-12): the loop reference, `CLAUDE.md` and the help source say a role launch passes a
/// window only when the user gives `--autocompact`, and none names the removed key or a default.
#[test]
fn window_text_names_the_user_choice_only() {
    for (name, text) in [
        (LOOP, read(LOOP)),
        (CLAUDE_MD, read(CLAUDE_MD)),
        ("src/main.rs", read("src/main.rs")),
        ("src/help.rs", read("src/help.rs")),
    ] {
        assert!(!text.contains("work_flow.leader_autocompact"), "{name}");
    }
    assert!(read(LOOP).contains("only when the user gives `--autocompact`"));
    assert!(read(CLAUDE_MD).contains("the user's choice (`moai cc|glm -l --autocompact`)"));
    assert!(!read(CLAUDE_MD).contains("400k here"));
    assert!(!read(".moai/project.yaml").contains("leader_autocompact"));
}

/// AC-9 (REQ-13, REQ-14, REQ-15): the loop reference states the three rule groups.
#[test]
fn loop_rules_state_pace_clear_and_review_context() {
    let text = read(LOOP);
    for needle in [
        // REQ-14
        "repeats every 20 minutes",
        "handled when it arrives",
        "short instruction",
        "one shell call and one line",
        // REQ-13
        "clears the lane with `/clear`",
        "only when the terminal app has a command that sends text to a terminal",
        "the lane's terminal handle is confirmed from its screen",
        "tells the user in one line to type `/clear`",
        // REQ-15
        "Each review starts in a fresh context",
        "may use a smaller model",
    ] {
        assert!(text.contains(needle), "the loop reference lacks: {needle}");
    }
}

/// AC-9 (REQ-16): each of the three files points at the loop reference.
#[test]
fn each_entry_points_to_the_loop_reference() {
    assert!(read(LEADER).contains("`internal/loop`"));
    assert!(read("skills/moai/workflows/agent.md").contains("`internal/loop`"));
    assert!(read(NEXT_FLOW).contains("`internal/loop`"));
    assert!(read(CLAUDE_MD).contains("skills/moai/references/internal/loop.md"));
}

/// AC-9 (REQ-16): the size caps stayed where they were; the room came from shorter text.
#[test]
fn no_size_cap_grew() {
    assert!(read(LEADER).len() <= 10880, "leader.md grew past its cap");
    assert!(
        read(NEXT_FLOW).len() <= 8192,
        "next-flow.md grew past its cap"
    );
    assert!(
        read("skills/moai/references/audit.md").len() <= 8192,
        "audit.md grew past its cap"
    );
    assert!(
        read(CLAUDE_MD).lines().count() <= 200,
        "CLAUDE.md has too many lines"
    );
}
