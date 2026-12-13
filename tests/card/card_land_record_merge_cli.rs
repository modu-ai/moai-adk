//! SPEC-20261213-record-merge-authors: the record-only merge of `origin/main` into the integration
//! branch after a release has a tree equal to the integration tip and only merge commits in its
//! range, so no commit of the range counts as authored. The verdict check reads the
//! `Moai-Session` trailer of such a head as its author; every other range is read as before.
//!
//! The fixture is the one of `card_land_join_cli`: a throwaway HOME and a throwaway repository
//! whose integration branch is `integ`. The profile asks for the verdict check (`enforce`).
#![cfg(unix)]

use crate::card_land_join_cli::{git, real_git, refusal, result, World, S_LEAD};
use serde_json::{json, Value};
use std::fs;
use std::process::Output;

/// The session that wrote the record merge, and the independent reviewer.
const S_REC: &str = "ffffffff-0000-4000-8000-00000000000f";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const WORKTREE_KEY: &str = "0123456789ab";

/// A merge commit of `parents` with the tree of `tree_of` and `message`.
fn merge(w: &World, tree_of: &str, parents: [&str; 2], message: &str) -> String {
    let tree = git(&w.project, &["rev-parse", &format!("{tree_of}^{{tree}}")]);
    git(
        &w.project,
        &[
            "commit-tree",
            &tree,
            "-p",
            parents[0],
            "-p",
            parents[1],
            "-m",
            message,
        ],
    )
}

/// The record merge of a release: `integ` is the tip, the second parent is the merge commit the
/// pull request made on the main side (its parents: an older commit the tip holds, and the tip),
/// and the head merges that into the tip with the tree of the tip. Returns the card, the tip and
/// the head; `message` is the commit message of the head.
fn record_merge(w: &World, message: &str) -> (String, String, String) {
    let card = w.review_card("apps/a/", None);
    let older = w.integ();
    let tip = w.lane(&older, &[("notes/t.md", "t\n")]);
    w.point("integ", &tip);
    let main = merge(w, &tip, [&older, &tip], "Merge release (PR)");
    let head = merge(w, &tip, [&tip, &main], message);
    (card, tip, head)
}

/// A commit message that carries the trailer of `session`.
fn signed(subject: &str, session: &str) -> String {
    format!("{subject}\n\nMoai-Session: {session}:{WORKTREE_KEY}")
}

/// One PASS of `reviewer` on `head`, written as `card verdict` writes it.
fn pass(w: &World, card: &str, head: &str, tip: &str, reviewer: &str) {
    let verdict = json!({
        "head": head, "base": tip, "verdict": "pass", "tier": 0,
        "evidence": "the fixture's evidence", "receipt": Value::Null, "reviewer": reviewer,
    });
    w.insert_event(card, reviewer, "card.verdict", verdict);
}

/// `card land` of `head` as the lander, with the profile that asks for the verdict check.
fn land(w: &World, card: &str, head: &str) -> Output {
    let profile = json!({
        "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
        "development_methods": ["sdd"], "hosts": ["claude"],
        "work_flow": {"flow": "m-flow", "integration_branch": "integ", "land_verdict": "enforce"}
    });
    let cfg = moai_cli::state_root::path(&w.project, "project.yaml");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(&cfg, profile.to_string()).unwrap();
    w.run(
        &real_git(),
        Some(S_LEAD),
        &[
            "card",
            "land",
            card,
            "--head",
            head,
            "--by",
            "leader",
            "--project",
            &w.p,
        ],
        &[],
    )
}

/// AC-1 (REQ-1): a record merge with its own session lands on an independent PASS.
#[test]
fn a_record_merge_reads_its_own_session_as_its_author_and_lands() {
    let w = World::new();
    let (card, tip, head) = record_merge(&w, &signed("record main", S_REC));
    pass(&w, &card, &head, &tip, S_AUD);

    let r = result(&land(&w, &card, &head));
    assert_eq!(&r["moved"], &json!(true), "{r}");
    assert_eq!(w.integ(), head, "the branch moved to the record merge");
    assert_eq!(w.card_state(&card), "done");
}

/// AC-2 (REQ-2): the same shape with no session trailer leaves the authors unknown.
#[test]
fn a_record_merge_with_no_session_trailer_is_refused_as_authors_unknown() {
    let w = World::new();
    let (card, tip, head) = record_merge(&w, "record main");
    pass(&w, &card, &head, &tip, S_AUD);

    let (_, message) = refusal(&land(&w, &card, &head));
    assert!(message.contains("authors_unknown"), "{message}");
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(w.card_state(&card), "review");
}

/// AC-3 (REQ-3): a range that holds an ordinary commit with no trailer is read as before, even
/// when the head has the tree of the tip and its own trailer; a range of merge commits whose
/// head has another tree than the tip is refused as before.
#[test]
fn a_range_with_an_ordinary_commit_or_an_edited_tree_is_read_as_before() {
    let w = World::new();
    let (card, tip, _) = record_merge(&w, "unused");
    // The ordinary commit (no trailer) holds the tree of the tip; the head merges it in.
    let plain = git(
        &w.project,
        &[
            "commit-tree",
            &git(&w.project, &["rev-parse", &format!("{tip}^{{tree}}")]),
            "-p",
            &tip,
            "-m",
            "an ordinary commit with no trailer",
        ],
    );
    let head = merge(&w, &tip, [&tip, &plain], &signed("record main", S_REC));
    pass(&w, &card, &head, &tip, S_AUD);
    let (_, message) = refusal(&land(&w, &card, &head));
    assert!(message.contains("authors_unknown"), "{message}");
    assert_eq!(w.integ(), tip, "the refused call moved integ");

    // Merge commits only, but the tree of the head is not the tree of the tip: the first merge
    // edits the tree and has no trailer, the head is a clean join of it and carries a trailer.
    let edited = w.lane(&tip, &[("notes/edit.md", "e\n")]);
    let first = merge(
        &w,
        &edited,
        [&w.c0, &tip],
        "an edited merge with no trailer",
    );
    let head = merge(&w, &first, [&tip, &first], &signed("join of it", S_REC));
    pass(&w, &card, &head, &tip, S_AUD);
    let (_, message) = refusal(&land(&w, &card, &head));
    assert!(message.contains("authors_unknown"), "{message}");
    assert_eq!(w.integ(), tip, "the refused call moved integ");
}

/// AC-4 (REQ-4): the session that wrote the record merge does not review it.
#[test]
fn the_author_of_a_record_merge_cannot_pass_it() {
    let w = World::new();
    let (card, tip, head) = record_merge(&w, &signed("record main", S_REC));
    pass(&w, &card, &head, &tip, S_REC);

    let (_, message) = refusal(&land(&w, &card, &head));
    assert!(message.contains("self_verdict"), "{message}");
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(w.card_state(&card), "review");
}
