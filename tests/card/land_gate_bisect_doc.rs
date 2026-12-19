//! SPEC-20261216-land-gate-github-bisect AC-8 (REQ-11): the landing flow reference names the
//! GitHub bisect as the red-gate path of a batch, with the local suspect-and-triage path as its
//! fallback. The test reads the checked-in flow file at run time; no host, no HOME and no
//! command runs here.
// check-affected: when-changed skills/moai/references/flows/landing-release.md
use std::fs;

fn read(path: &str) -> String {
    fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn landing_release() -> String {
    read("skills/moai/references/flows/landing-release.md")
}

/// The paragraph that describes the wide check of a landing on GitHub: the red-gate area the
/// bisect sentence joins.
fn red_gate_paragraph() -> String {
    landing_release()
        .lines()
        .find(|l| l.contains("The wide check of a landing runs on GitHub"))
        .unwrap_or_else(|| panic!("landing-release.md has no GitHub wide-check paragraph"))
        .to_string()
}

/// The sentence of `paragraph` that contains `marker`.
fn sentence_with(paragraph: &str, marker: &str) -> String {
    paragraph
        .split(". ")
        .find(|s| s.contains(marker))
        .unwrap_or_else(|| panic!("no sentence carries: {marker}"))
        .to_string()
}

/// SPEC-20261216-land-gate-github-bisect AC-8: the red-gate path of a batch is the GitHub
/// bisect, and the local suspect-and-triage path stays as the fallback.
#[test]
fn the_flow_reference_names_the_github_bisect() {
    let paragraph = red_gate_paragraph();
    // The bisect is named where the red run is described, not anywhere in the file.
    for phrase in [
        "`card land-batch` bisects the set on GitHub",
        "`candidate/land-<join12>-on-<tip12>`",
    ] {
        assert!(
            paragraph.contains(phrase),
            "the red-gate paragraph lacks: {phrase}"
        );
    }
    // The fallback words sit in the bisect sentence itself: one sentence names the GitHub path
    // and its local fallback together.
    let bisect = sentence_with(&paragraph, "bisects the set on GitHub");
    for word in ["bisect", "candidate/land-", "triage", "fallback"] {
        assert!(bisect.contains(word), "the bisect sentence lacks: {word}");
    }
}
