//! SPEC-20261128-docs-capture slice 2 (REQ-8): `docs-collect` prints one block per SPEC with user
//! text, byte for byte, and the SPECs that say `none:`, and writes nothing. Temporary projects and
//! HOMEs only.

mod common;

use common::home::TempHome;
use moai_cli::spec_doc::{render, NewSpec, SPECS_DIR};
use moai_cli::state_root::{marker_bytes, MOAI_DIR};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const BODY: &str = "## Requirements\n\n- REQ-1: When a user sends a valid password, the server \
     shall accept the login.\n- REQ-2 (REQ-1): IF the password check fails, THEN the server shall \
     refuse the login.\n\n## Acceptance\n\n- AC-1 (REQ-1, REQ-2): A valid password logs in · \
     verify: `cargo test --test login`\n\n## Scope\n\n- write: `src/login.rs`\n\n## Plan\n\n1. Fix \
     the comparison.\n";
const A: &str = "SPEC-20261129-a-inbox";
const B: &str = "SPEC-20261129-b-folded";
const C: &str = "SPEC-20261129-c-only-spec";
const NONE: &str = "SPEC-20261129-d-none";
const GUIDE_ONLY: &str = "SPEC-20261129-e-guidance";
const NO_SECTION: &str = "SPEC-20261101-f-plain";
const TEXT_A: &str =
    "첫 줄: `sign in` 이 다시 돼요.\n\n    indented example\n- a list item  \nlast";

/// The guidance sentence of the `spec new` template.
fn guidance() -> String {
    let new = render(&NewSpec {
        id: A,
        title: "t",
        created: "2026-11-29",
        parent: None,
        minimal: false,
    })
    .unwrap();
    new.split("## Docs")
        .nth(1)
        .unwrap()
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap()
        .to_string()
}

fn project(home: &TempHome) -> PathBuf {
    let p = home.path().join("proj");
    let state = p.join(MOAI_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("moai.json"), marker_bytes("test", &[])).unwrap();
    let guidance = guidance();
    for (id, status, docs) in [
        (C, "draft", Some("Third.")),
        (B, "draft", Some("Second.")),
        (A, "completed", Some(TEXT_A)),
        (
            NONE,
            "draft",
            Some("none: only the internal test layout changes"),
        ),
        (GUIDE_ONLY, "draft", Some(guidance.as_str())),
        (NO_SECTION, "draft", None),
    ] {
        let dir = p.join(SPECS_DIR).join(id);
        fs::create_dir_all(&dir).unwrap();
        let docs = docs.map_or(String::new(), |d| format!("## Docs\n\n{d}\n\n"));
        fs::write(
            dir.join("spec.md"),
            format!(
                "---\nid: {id}\ntitle: \"Title of {id}\"\nstatus: {status}\nrevision: 1\n\
                 created: 2026-11-29\n---\n\n# t\n\n## Intent\n\nx\n\n{docs}{BODY}"
            ),
        )
        .unwrap();
    }
    fs::create_dir_all(p.join("docs/guide/_inbox")).unwrap();
    fs::write(
        p.join(format!("docs/guide/_inbox/{A}.md")),
        format!("---\nspec: {A}\ntitle: \"t\"\ncreated: 2026-11-29\nsha256: 0\n---\n\nx\n"),
    )
    .unwrap();
    fs::write(
        p.join("docs/guide/page.md"),
        format!("---\nsources: [{B}]\n---\n\n# Page\n"),
    )
    .unwrap();
    p
}

fn collect(home: &TempHome, project: &Path, extra: &[&str]) -> (i32, Value) {
    let p = project.to_str().unwrap();
    let mut args = vec!["docs-collect", "--project", p];
    args.extend_from_slice(extra);
    let out = home.command(&args).output().unwrap();
    (
        out.status.code().unwrap(),
        serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
    )
}

fn files(root: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
    for e in fs::read_dir(root).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push((path.clone(), fs::read(&path).unwrap()));
        }
    }
    out.sort();
}

/// AC-6: blocks sorted by SPEC id, the text byte for byte, where each stands, the `none:` SPECs
/// with their reasons; template guidance is no user text; nothing is written.
#[test]
fn prints_every_block_and_the_none_reasons() {
    let home = TempHome::new();
    let p = project(&home);
    let mut before = Vec::new();
    files(&p, &mut before);
    let (code, v) = collect(&home, &p, &[]);
    assert_eq!(code, 0, "{v}");
    let r = &v["result"];
    let got: Vec<(&str, &str, &str)> = r["blocks"]
        .as_array()
        .unwrap_or_else(|| panic!("{v}"))
        .iter()
        .map(|b| {
            (
                b["spec"].as_str().unwrap(),
                b["where"].as_str().unwrap(),
                b["text"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (A, "inbox", TEXT_A),
            (B, "folded", "Second."),
            (C, "spec", "Third."),
        ],
        "{v}"
    );
    assert_eq!(r["blocks"][0]["title"], format!("Title of {A}"), "{v}");
    assert_eq!(r["blocks"][0]["status"], "completed", "{v}");
    assert_eq!(r["blocks"][0]["created"], "2026-11-29", "{v}");
    assert_eq!(
        r["none"],
        json!([{"spec": NONE, "reason": "only the internal test layout changes"}]),
        "{v}"
    );
    let mut after = Vec::new();
    files(&p, &mut after);
    assert_eq!(before, after, "writes nothing");
}

/// REQ-8: `--spec` prints only that SPEC; a SPEC that does not exist is refused.
#[test]
fn the_spec_option_filters_to_one() {
    let home = TempHome::new();
    let p = project(&home);
    let (code, v) = collect(&home, &p, &["--spec", B]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["blocks"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["result"]["blocks"][0]["spec"], B, "{v}");
    assert_eq!(v["result"]["none"], json!([]), "{v}");
    let (code, v) = collect(&home, &p, &["--spec", NONE]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["blocks"], json!([]), "{v}");
    assert_eq!(v["result"]["none"][0]["spec"], NONE, "{v}");
    let (code, v) = collect(&home, &p, &["--spec", "SPEC-20261129-nope"]);
    assert_eq!(code, 1, "{v}");
    let message = v["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("spec not found"), "{v}");
}
