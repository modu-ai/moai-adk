//! SPEC-20261128-docs-capture slice 2 (REQ-5, REQ-6): `docs-inbox` writes a SPEC's `## Docs` text
//! to the guide inbox and writes nothing when it refuses. Temporary projects and HOMEs only.

mod common;

use common::home::TempHome;
use moai_cli::spec_doc::{render, NewSpec, SPECS_DIR};
use moai_cli::state_root::{marker_bytes, MOAI_DIR};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const ID: &str = "SPEC-20261129-login-fix";
const TEXT: &str =
    "A valid password logs in again.\n\nExample: sign in with your usual password.\n\n```\nlogin \"me\"\n```";
const BODY: &str = "## Requirements\n\n- REQ-1: When a user sends a valid password, the server \
     shall accept the login.\n- REQ-2 (REQ-1): IF the password check fails, THEN the server shall \
     refuse the login.\n\n## Acceptance\n\n- AC-1 (REQ-1, REQ-2): A valid password logs in · \
     verify: `cargo test --test login`\n\n## Scope\n\n- write: `src/login.rs`\n\n## Plan\n\n1. Fix \
     the comparison.\n";

fn project(home: &TempHome) -> PathBuf {
    let p = home.path().join("proj");
    let state = p.join(MOAI_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("moai.json"), marker_bytes("test", &[])).unwrap();
    p
}

fn write_spec(project: &Path, id: &str, docs: Option<&str>) {
    let dir = project.join(SPECS_DIR).join(id);
    fs::create_dir_all(&dir).unwrap();
    let docs = docs.map_or(String::new(), |d| format!("## Docs\n\n{d}\n\n"));
    fs::write(
        dir.join("spec.md"),
        format!(
            "---\nid: {id}\ntitle: \"Fix \\\"login\\\"\"\nstatus: draft\nrevision: 1\n\
             created: 2026-11-29\n---\n\n# Fix login\n\n## Intent\n\nLogins fail.\n\n{docs}{BODY}"
        ),
    )
    .unwrap();
}

/// The one guidance sentence the `spec new` template writes under `## Docs`.
fn guidance() -> String {
    let new = render(&NewSpec {
        id: ID,
        title: "Fix login",
        created: "2026-11-29",
        parent: None,
        minimal: true,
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

fn inbox(home: &TempHome, project: &Path, id: &str) -> (i32, Value) {
    let p = project.to_str().unwrap();
    let out = home
        .command(&["docs-inbox", id, "--project", p])
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
    )
}

fn target(project: &Path) -> PathBuf {
    project.join("docs/guide/_inbox").join(format!("{ID}.md"))
}

fn expected(text: &str) -> String {
    let sha: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!(
        "---\nspec: {ID}\ntitle: \"Fix \\\"login\\\"\"\ncreated: 2026-11-29\nsha256: {sha}\n---\n\n{text}\n"
    )
}

fn refused(home: &TempHome, project: &Path, id: &str, why: &str) {
    let (code, v) = inbox(home, project, id);
    assert_eq!(code, 1, "{why}: {v}");
    let message = v["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains(why), "{why}: {message}");
}

/// REQ-5: the header and the section verbatim, and a second run writes the same bytes.
#[test]
fn writes_the_header_and_the_section_the_same_every_time() {
    let home = TempHome::new();
    let p = project(&home);
    write_spec(&p, ID, Some(TEXT));
    let (code, v) = inbox(&home, &p, ID);
    assert_eq!(code, 0, "{v}");
    assert_eq!(fs::read_to_string(target(&p)).unwrap(), expected(TEXT));
    let (code, v) = inbox(&home, &p, ID);
    assert_eq!(code, 0, "{v}");
    assert_eq!(fs::read_to_string(target(&p)).unwrap(), expected(TEXT));
    let left: Vec<_> = fs::read_dir(p.join("docs/guide/_inbox"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 1, "no temporary file stays: {left:?}");
}

/// A title with quotes and a backslash stays one quoted header value, and `docs-status` reads it
/// back as the title it was.
#[test]
fn a_title_with_quotes_is_escaped_in_the_header_and_read_back() {
    let home = TempHome::new();
    let p = project(&home);
    write_spec(&p, ID, Some(TEXT));
    let spec = p.join(SPECS_DIR).join(ID).join("spec.md");
    let text = fs::read_to_string(&spec).unwrap();
    let single = text.replacen(
        "title: \"Fix \\\"login\\\"\"",
        "title: 'Add \"docs\" under C:\\tmp'",
        1,
    );
    assert_ne!(single, text);
    fs::write(&spec, single).unwrap();
    let (code, v) = inbox(&home, &p, ID);
    assert_eq!(code, 0, "{v}");
    let written = fs::read_to_string(target(&p)).unwrap();
    assert_eq!(
        written.lines().nth(2),
        Some("title: \"Add \\\"docs\\\" under C:\\\\tmp\""),
        "{written}"
    );
    let out = home
        .command(&["docs-status", "--project", p.to_str().unwrap()])
        .output()
        .unwrap();
    let status: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        status["result"]["unfolded"][0]["title"], "Add \"docs\" under C:\\tmp",
        "{status}"
    );
}

/// The template's guidance sentence is never carried as user text.
#[test]
fn the_template_guidance_is_not_user_text() {
    let home = TempHome::new();
    let p = project(&home);
    write_spec(&p, ID, Some(&guidance()));
    refused(&home, &p, ID, "no user text");
    assert!(!p.join("docs").exists(), "nothing written");
    write_spec(&p, ID, Some(&format!("{}\n\n{TEXT}", guidance())));
    let (code, v) = inbox(&home, &p, ID);
    assert_eq!(code, 0, "{v}");
    assert_eq!(fs::read_to_string(target(&p)).unwrap(), expected(TEXT));
}

/// REQ-6: a missing SPEC, a missing section and a `none:` section are refused and write nothing.
#[test]
fn refuses_a_spec_without_user_text() {
    let home = TempHome::new();
    let p = project(&home);
    refused(&home, &p, ID, "spec not found");
    write_spec(&p, ID, None);
    refused(&home, &p, ID, "no user text");
    write_spec(&p, ID, Some("none: only the internal test layout changes"));
    refused(&home, &p, ID, "none:");
    assert!(!p.join("docs").exists(), "nothing written");
}

/// REQ-6: a link or a non-regular entry on the way is refused and nothing is written through it.
#[cfg(unix)]
#[test]
fn refuses_a_link_on_the_way_without_writing() {
    use std::os::unix::fs::symlink;
    for case in [
        "docs",
        "docs/guide",
        "docs/guide/_inbox",
        "target-link",
        "target-folder",
    ] {
        let home = TempHome::new();
        let p = project(&home);
        write_spec(&p, ID, Some(TEXT));
        let outside = home.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        match case {
            "target-link" => {
                fs::create_dir_all(p.join("docs/guide/_inbox")).unwrap();
                fs::write(outside.join("kept.md"), "kept").unwrap();
                symlink(outside.join("kept.md"), target(&p)).unwrap();
            }
            "target-folder" => fs::create_dir_all(target(&p)).unwrap(),
            link => {
                let at = p.join(link);
                fs::create_dir_all(at.parent().unwrap()).unwrap();
                symlink(&outside, &at).unwrap();
            }
        }
        refused(&home, &p, ID, "docs-inbox refused");
        let outside_files: Vec<_> = fs::read_dir(&outside)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        if case == "target-link" {
            assert_eq!(outside_files, vec!["kept.md".to_string()], "{case}");
            assert_eq!(fs::read_to_string(outside.join("kept.md")).unwrap(), "kept");
        } else {
            assert!(outside_files.is_empty(), "{case}: {outside_files:?}");
        }
    }
}
