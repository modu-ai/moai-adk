//! SPEC-20261203-nextflow-minimal-checks: the NeXT-Flow follow-ups offer the minimal-checks
//! selection (the suggested `git diff --check` entry the user confirms, "not now" recording
//! nothing) and the follow-up questions split into two calls of three or fewer.
#![cfg(unix)]
use std::{fs, path::Path};

fn read(rel: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap()
}

fn position(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("{needle:?} is missing from: {text}"))
}

/// The `## NeXT-Flow follow-ups` section of the question bank.
fn follow_up_section() -> String {
    let bank = read("skills/moai/references/internal/interview.md");
    let rest = &bank[position(&bank, "\n## NeXT-Flow follow-ups\n") + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 3);
    rest[..end].to_string()
}

/// AC-1, AC-2 (REQ-1, REQ-2, REQ-3): the minimal-checks row is offered with its suggested
/// command text and its "not now" option, the profile destination `checks` is named, the
/// section states the two-call split, and the first call keeps the integration branch with
/// Remote copy. Fails while the row is absent.
#[test]
fn the_minimal_checks_row_is_offered_and_the_calls_stay_under_the_cap() {
    let section = follow_up_section();
    assert!(
        section.contains("Minimal checks"),
        "no Minimal checks row: {section}"
    );
    assert!(
        section.contains("git diff --check"),
        "the suggested command text is shown for confirmation: {section}"
    );
    assert!(
        section.contains("not now"),
        "the no-record option: {section}"
    );
    assert!(
        section.contains("`checks`"),
        "the profile destination is named: {section}"
    );
    assert!(
        section.contains("two follow-up calls"),
        "the section states the two-call split: {section}"
    );
    // The first call keeps the integration branch selection together with Remote copy.
    assert!(
        section
            .lines()
            .any(|l| l.contains("Remote copy") && l.contains("integration branch")),
        "the split sentence keeps the integration branch in the first call: {section}"
    );
    // The suggested entry's id, in the key shape the profile carries.
    assert!(section.contains("diff-check"), "{section}");
    assert!(
        !section.contains("checks: ["),
        "the row offers one confirmed entry, not a written list: {section}"
    );
}
