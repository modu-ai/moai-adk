//! SPEC-20261128-docs-capture slice 2 (REQ-7): `docs-status` lists the inbox items not yet folded
//! into the guide and the SPECs with `## Docs` text that are nowhere, and writes nothing. Temporary
//! projects and HOMEs only.

mod common;

use common::home::TempHome;
use moai_cli::spec_doc::SPECS_DIR;
use moai_cli::state_root::{marker_bytes, MOAI_DIR};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const BODY: &str = "## Requirements\n\n- REQ-1: When a user sends a valid password, the server \
     shall accept the login.\n- REQ-2 (REQ-1): IF the password check fails, THEN the server shall \
     refuse the login.\n\n## Acceptance\n\n- AC-1 (REQ-1, REQ-2): A valid password logs in · \
     verify: `cargo test --test login`\n\n## Scope\n\n- write: `src/login.rs`\n\n## Plan\n\n1. Fix \
     the comparison.\n";
const INBOXED: &str = "SPEC-20261129-inboxed";
const LEFT: &str = "SPEC-20261129-left";
const QUIET: &str = "SPEC-20261129-quiet";
const PLAIN: &str = "SPEC-20261101-plain";

fn project(home: &TempHome) -> PathBuf {
    let p = home.path().join("proj");
    let state = p.join(MOAI_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("moai.json"), marker_bytes("test", &[])).unwrap();
    for (id, docs) in [
        (INBOXED, Some("Sign in works again.")),
        (LEFT, Some("Sign out works again.")),
        (QUIET, Some("none: only the internal test layout changes")),
        (PLAIN, None),
    ] {
        let dir = p.join(SPECS_DIR).join(id);
        fs::create_dir_all(&dir).unwrap();
        let docs = docs.map_or(String::new(), |d| format!("## Docs\n\n{d}\n\n"));
        fs::write(
            dir.join("spec.md"),
            format!(
                "---\nid: {id}\ntitle: \"Title of {id}\"\nstatus: draft\nrevision: 1\n\
                 created: 2026-11-29\n---\n\n# t\n\n## Intent\n\nx\n\n{docs}{BODY}"
            ),
        )
        .unwrap();
    }
    p
}

fn write(project: &Path, rel: &str, text: &str) {
    let at = project.join(rel);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, text).unwrap();
}

fn inbox_item(project: &Path, id: &str) {
    write(
        project,
        &format!("docs/guide/_inbox/{id}.md"),
        &format!("---\nspec: {id}\ntitle: \"Title of {id}\"\ncreated: 2026-11-29\nsha256: 0\n---\n\nSign in works again.\n"),
    );
}

fn status(home: &TempHome, project: &Path) -> Value {
    let p = project.to_str().unwrap();
    let out = home
        .command(&["docs-status", "--project", p])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert_eq!(out.status.code(), Some(0), "{v}");
    v["result"].clone()
}

fn specs(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap_or_else(|| panic!("not a list: {list}"))
        .iter()
        .map(|i| i["spec"].as_str().unwrap().to_string())
        .collect()
}

/// An absent guide lists no inbox item, still names the SPECs with text, and creates nothing.
#[test]
fn an_absent_guide_lists_no_items() {
    let home = TempHome::new();
    let p = project(&home);
    let r = status(&home, &p);
    assert_eq!(r["unfolded"], json!([]), "{r}");
    assert_eq!(specs(&r["missing"]), vec![INBOXED, LEFT], "{r}");
    assert!(!p.join("docs").exists(), "writes nothing");
}

/// AC-5: an inbox item is unfolded, a SPEC with text that is nowhere is missing.
#[test]
fn an_inbox_item_is_unfolded_and_the_rest_missing() {
    let home = TempHome::new();
    let p = project(&home);
    inbox_item(&p, INBOXED);
    let r = status(&home, &p);
    assert_eq!(specs(&r["unfolded"]), vec![INBOXED], "{r}");
    assert_eq!(
        r["unfolded"][0]["title"],
        format!("Title of {INBOXED}"),
        "{r}"
    );
    assert_eq!(specs(&r["missing"]), vec![LEFT], "{r}");
}

/// AC-5: a guide page whose `sources:` names the SPEC takes it out of both lists, written either
/// as a flow list or a block list.
#[test]
fn a_page_that_names_the_source_folds_it() {
    let home = TempHome::new();
    let p = project(&home);
    inbox_item(&p, INBOXED);
    write(
        &p,
        "docs/guide/concepts/sign-in.md",
        &format!("---\ntitle: Sign in\nsources: [{INBOXED}]\n---\n\n# Sign in\n"),
    );
    write(
        &p,
        "docs/guide/sign-out.md",
        &format!("---\nsources:\n  - {LEFT}\n---\n\n# Sign out\n"),
    );
    let r = status(&home, &p);
    assert_eq!(r["unfolded"], json!([]), "{r}");
    assert_eq!(r["missing"], json!([]), "{r}");
}

/// A link inside the guide is not followed: neither an inbox item nor a source comes through it.
#[cfg(unix)]
#[test]
fn a_link_in_the_guide_is_not_followed() {
    let home = TempHome::new();
    let p = project(&home);
    let outside = home.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(
        outside.join("page.md"),
        format!("---\nsources: [{INBOXED}, {LEFT}]\n---\n"),
    )
    .unwrap();
    fs::create_dir_all(p.join("docs/guide/_inbox")).unwrap();
    std::os::unix::fs::symlink(outside.join("page.md"), p.join("docs/guide/page.md")).unwrap();
    std::os::unix::fs::symlink(
        outside.join("page.md"),
        p.join(format!("docs/guide/_inbox/{LEFT}.md")),
    )
    .unwrap();
    std::os::unix::fs::symlink(&outside, p.join("docs/guide/linked")).unwrap();
    let r = status(&home, &p);
    assert_eq!(r["unfolded"], json!([]), "{r}");
    assert_eq!(specs(&r["missing"]), vec![INBOXED, LEFT], "{r}");
}
