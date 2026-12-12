//! SPEC-20261128-docs-capture slice 1: `spec check` knows the `## Docs` section, warns on a new
//! SPEC without it and on a card number inside it, and the `spec new` templates carry it. Library
//! calls with SPEC texts written here; one command run in a temporary project and HOME for the exit
//! code. No real SPEC, template file or HOME is read.

mod common;

use common::home::TempHome;
use moai_cli::spec_doc::{parse, render, Finding, NewSpec, Options, Severity, SpecDoc, SPECS_DIR};
use moai_cli::state_root::{marker_bytes, MOAI_DIR};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const ID: &str = "SPEC-20261129-login-fix";
const BODY: &str = "## Intent\n\nLogins fail for valid passwords.\n\n## Requirements\n\n- REQ-1: \
     When a user sends a valid password, the server shall accept the login.\n- REQ-2 (REQ-1): IF \
     the password check fails, THEN the server shall refuse the login.\n\n## Acceptance\n\n- AC-1 \
     (REQ-1, REQ-2): A valid password logs in · verify: `cargo test --test login`\n\n## Scope\n\n\
     - write: `src/login.rs`\n\n## Plan\n\n1. Fix the comparison.\n\n";
const DOCS: &str = "## Docs\n\nA valid password logs in again.\n\n";

/// A card number written at run time, so this file holds no card number of its own.
fn card(n: u32) -> String {
    format!("C-{n}")
}

fn text(created: &str, rest: &str) -> String {
    format!(
        "---\nid: {ID}\ntitle: \"Fix login\"\nstatus: draft\nrevision: 1\ncreated: {created}\n\
         ---\n\n# Fix login\n\n{BODY}{rest}"
    )
}

fn doc(text: &str) -> SpecDoc {
    parse(text, &Options::default())
}

fn found<'a>(d: &'a SpecDoc, code: &str) -> Vec<&'a Finding> {
    d.findings.iter().filter(|f| f.code == code).collect()
}

fn errors(d: &SpecDoc) -> Vec<&'static str> {
    d.findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .map(|f| f.code)
        .collect()
}

/// AC-1: `## Docs` is a known section, another unknown heading still is not.
#[test]
fn docs_is_a_known_section() {
    let with = doc(&text("2026-11-29", DOCS));
    assert!(
        found(&with, "section_unknown").is_empty(),
        "{:?}",
        with.findings
    );
    assert!(
        with.sections.iter().any(|s| s == "Docs"),
        "{:?}",
        with.sections
    );
    let other = doc(&text("2026-11-29", "## Notes\n\nx\n"));
    assert_eq!(
        found(&other, "section_unknown").len(),
        1,
        "{:?}",
        other.findings
    );
    let twice = doc(&text("2026-11-29", &format!("{DOCS}{DOCS}")));
    assert_eq!(
        errors(&twice),
        vec!["section_duplicate"],
        "{:?}",
        twice.findings
    );
}

/// AC-2 (REQ-2): a SPEC created on or after 2026-11-29 without user text in `## Docs` is warned,
/// never failed; an earlier one and a `none:` line are not.
#[test]
fn a_new_spec_without_docs_text_is_warned_from_the_date() {
    for (created, rest) in [
        ("2026-11-29", ""),
        ("2026-11-29", "## Docs\n\n\n"),
        ("2027-01-02", ""),
    ] {
        let d = doc(&text(created, rest));
        let w = found(&d, "docs_missing");
        assert_eq!(w.len(), 1, "{created} {rest:?}: {:?}", d.findings);
        assert_eq!(w[0].severity, Severity::Warning);
        assert!(errors(&d).is_empty(), "{:?}", d.findings);
    }
    for (created, rest) in [
        ("2026-11-28", ""),
        ("2026-11-29", DOCS),
        (
            "2026-11-29",
            "## Docs\n\nnone: only the internal test layout changes\n\n",
        ),
    ] {
        let d = doc(&text(created, rest));
        assert!(
            found(&d, "docs_missing").is_empty(),
            "{created} {rest:?}: {:?}",
            d.findings
        );
    }
}

/// AC-2 (REQ-3): a card number inside `## Docs` is warned; one outside it is not this warning.
#[test]
fn a_card_number_in_the_docs_section_is_warned() {
    let inside = format!("## Docs\n\nThe login works again, see {}.\n\n", card(12));
    let d = doc(&text("2026-11-28", &inside));
    let w = found(&d, "docs_card_number");
    assert_eq!(w.len(), 1, "{:?}", d.findings);
    assert_eq!(w[0].severity, Severity::Warning);
    assert!(errors(&d).is_empty(), "{:?}", d.findings);
    let outside = format!(
        "{DOCS}## Risks\n\n- See {}.\n\n## Non-goals\n\n- Not signup.\n",
        card(7)
    );
    let d = doc(&text("2026-11-29", &outside));
    assert!(found(&d, "docs_card_number").is_empty(), "{:?}", d.findings);
}

/// AC-3 (REQ-4): both templates carry the section, and a new SPEC from them is not warned.
#[test]
fn the_templates_carry_the_docs_section() {
    for minimal in [false, true] {
        let new = render(&NewSpec {
            id: ID,
            title: "Fix login",
            created: "2026-11-29",
            parent: None,
            minimal,
        })
        .unwrap();
        let d = doc(&new);
        assert!(
            d.sections.iter().any(|s| s == "Docs"),
            "minimal={minimal}: {:?}",
            d.sections
        );
        assert!(found(&d, "docs_missing").is_empty(), "{:?}", d.findings);
        assert!(found(&d, "docs_card_number").is_empty(), "{:?}", d.findings);
        assert!(found(&d, "section_unknown").is_empty(), "{:?}", d.findings);
        assert!(errors(&d).is_empty(), "{:?}", d.findings);
    }
}

fn project(home: &TempHome) -> PathBuf {
    let p = home.path().join("proj");
    let state = p.join(MOAI_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("moai.json"), marker_bytes("test", &[])).unwrap();
    p
}

fn check(home: &TempHome, project: &Path) -> (i32, Value) {
    let p = project.to_str().unwrap();
    let out = home
        .command(&["spec", "check", ID, "--project", p])
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        serde_json::from_slice(&out.stdout).unwrap(),
    )
}

/// AC-2: the warnings never change the exit code of the command.
#[test]
fn spec_check_exits_zero_with_the_docs_warnings() {
    let home = TempHome::new();
    let p = project(&home);
    let dir = p.join(SPECS_DIR).join(ID);
    fs::create_dir_all(&dir).unwrap();
    for rest in [
        String::new(),
        format!("## Docs\n\nSee {} for the change.\n", card(5)),
    ] {
        fs::write(dir.join("spec.md"), text("2026-11-29", &rest)).unwrap();
        let (code, v) = check(&home, &p);
        let codes: Vec<&str> = v["result"]["files"][0]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|f| f["code"].as_str())
            .collect();
        assert_eq!(code, 0, "{v}");
        let want = if rest.is_empty() {
            "docs_missing"
        } else {
            "docs_card_number"
        };
        assert!(codes.contains(&want), "{want}: {codes:?}");
    }
}
