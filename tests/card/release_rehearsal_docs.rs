//! SPEC-20261217-release-rehearsal AC-8 (REQ-23): the changed paragraphs are in the six places the
//! Docs table names, `CLAUDE.md` stays under 200 lines, and the other flow texts name no second
//! path to the land gate (a gate answer comes from `land-gate.yml` or, for one p0 head, from a
//! rehearsal run of the join, and from nothing else).

use std::{fs, path::Path};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const NEXT_FLOW: &str = "skills/moai/references/flows/next-flow.md";
const LANDING_RELEASE: &str = "skills/moai/references/flows/landing-release.md";

fn read(rel: &str) -> String {
    fs::read_to_string(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The numbered item of `CLAUDE.md` that starts with `n. `, up to the next numbered item.
fn flow_item(claude: &str, n: u32) -> String {
    let start = format!("\n{n}. ");
    let from = claude
        .find(&start)
        .unwrap_or_else(|| panic!("no Flow item {n}"))
        + 1;
    let rest = &claude[from..];
    let next = format!("\n{}. ", n + 1);
    let end = rest.find(&next).map(|i| i + 1).unwrap_or(rest.len());
    rest[..end].to_string()
}

fn has_all(text: &str, what: &str, words: &[&str]) {
    for word in words {
        assert!(text.contains(word), "{what} does not carry `{word}`");
    }
}

/// The six places carry the changed paragraphs: each names the command or setting it adds.
#[test]
fn the_changed_paragraphs_are_in_the_six_places() {
    let claude = read("CLAUDE.md");
    has_all(
        &flow_item(&claude, 5),
        "CLAUDE.md Flow 5",
        &[
            "`rehearsal: <run id> head=<40hex> <result>`",
            "ci-check <card> --generation <g> --rehearsal",
            "gap line",
            "`enforce`",
        ],
    );
    has_all(
        &flow_item(&claude, 7),
        "CLAUDE.md Flow 7",
        &[
            "work_flow.p0_fast_path: rehearsal",
            "--p0-rehearsal",
            "candidate/release-dry-<join12>-on-<tip12>",
            "every review rule",
        ],
    );
    has_all(
        &flow_item(&claude, 8),
        "CLAUDE.md Flow 8",
        &[
            "`candidate/release-dry-**`",
            "`release-rehearsal.yml`",
            "SPEC-20261217-release-rehearsal",
            "macOS allows five concurrent jobs",
            "the release run still runs in full",
        ],
    );
    let verify = claude
        .lines()
        .find(|l| l.starts_with("- `moai check affected <base>..<head>`"))
        .expect("the first Verify bullet");
    has_all(
        verify,
        "CLAUDE.md Verify",
        &["--rehearsal", "release-set path"],
    );
    has_all(
        &read(NEXT_FLOW),
        "next-flow.md Landing",
        &[
            "- Rehearsal:",
            "ci-check <card> --generation <g> --rehearsal",
            "`UNKNOWN` is no pass",
            "- P0 fast path (`work_flow.p0_fast_path: rehearsal`, default `off`)",
            "the compare-and-swap are unchanged",
        ],
    );
    let landing = read(LANDING_RELEASE);
    has_all(
        &landing,
        "landing-release.md",
        &[
            "from `land-gate.yml` or, for one p0 head under `work_flow.p0_fast_path: rehearsal`",
            "A rehearsal run is evidence of its own commit only",
            "posts no `ci` check",
        ],
    );
}

/// `CLAUDE.md` keeps its length limit.
#[test]
fn claude_md_stays_under_two_hundred_lines() {
    let lines = read("CLAUDE.md").lines().count();
    assert!(lines < 200, "CLAUDE.md has {lines} lines");
}

/// No flow text names a second path to the land gate: the only places that say what answers the
/// gate of a landing are the two this SPEC names, and each lists exactly `land-gate.yml` and the
/// rehearsal. A release run, a card check or any other workflow never answers it.
#[test]
fn the_flow_texts_name_no_second_path_to_the_land_gate() {
    for rel in [
        "CLAUDE.md",
        NEXT_FLOW,
        LANDING_RELEASE,
        "skills/moai/references/flows/leader.md",
    ] {
        let path = Path::new(ROOT).join(rel);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for (n, line) in text.lines().enumerate() {
            let lower = line.to_lowercase();
            if lower.contains("replaces the land gate")
                || lower.contains("instead of the land gate")
                || lower.contains("skips the land gate")
                || lower.contains("without the land gate")
            {
                panic!("{rel}:{}: a second path to the land gate: {line}", n + 1);
            }
        }
    }
    // The fast path is gated twice in the text: the setting and the flag, never one alone.
    let next = read(NEXT_FLOW);
    assert!(next.contains("default `off`"));
    let claude = read("CLAUDE.md");
    assert!(claude.contains("`work_flow.p0_fast_path: rehearsal`"));
    assert!(claude.contains("`--p0-rehearsal`"));
}
