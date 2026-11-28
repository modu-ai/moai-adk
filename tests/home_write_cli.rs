//! The shared HOME write check against the HOMEs that real commands leave behind, and against the
//! commands its refusal text names. Temporary HOMEs only: nothing of the caller's own HOME is
//! read or written, and no test spells the state folder name (the resolver constants name it).
#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::home_write::{self, Way};
use moai_cli::state_root::{classify_home, MOAI_DIR, NEW_MARKER};
use moai_cli::ui_text::Lang;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const PERMISSION: &str = "test-permission-ref";

fn write(home: &Path, rel: &str, body: &str) {
    let path = home.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

/// The JSON envelope a `moai` command printed; a command that printed none fails the test with
/// what it printed.
fn envelope(out: std::process::Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// A HOME that holds a Go project the earlier generation deployed: a manifest with two recorded
/// files, so the move has something to take.
fn go_project_home() -> TempHome {
    let home = TempHome::new();
    let digest = |body: &str| format!("sha256:{:x}", Sha256::digest(body.as_bytes()));
    let section = "a: 1\n";
    let workflow = "# w\n";
    write(
        home.path(),
        &format!("{MOAI_DIR}/config/sections/a.yaml"),
        section,
    );
    write(home.path(), ".claude/workflows/w.md", workflow);
    let record = |body: &str| {
        let hash = digest(body);
        json!({"provenance": "template_managed", "template_hash": hash,
               "deployed_hash": hash, "current_hash": hash})
    };
    let manifest = json!({
        "version": "v3.2.1-rc.6",
        "deployed_at": "2026-11-01T00:00:00Z",
        "files": {
            format!("{MOAI_DIR}/config/sections/a.yaml"): record(section),
            ".claude/workflows/w.md": record(workflow),
        },
    });
    write(
        home.path(),
        &format!("{MOAI_DIR}/manifest.json"),
        &manifest.to_string(),
    );
    home
}

/// Runs the Go folder move on the HOME the way the earlier generation did, then stops it where a
/// crash can: after the receipt is written and before the marker is. Returns the backup stamp.
fn stop_the_move_after_its_receipt(home: &TempHome) -> String {
    let project = home.path().to_str().unwrap();
    let plan = envelope(home.command(&["go-state-plan", project]).output().unwrap());
    assert_eq!(plan["ok"], json!(true), "{plan}");
    let digest = plan["result"]["plan_digest"].as_str().unwrap();
    let applied = envelope(
        home.command(&[
            "go-state-apply",
            project,
            "--plan-digest",
            digest,
            "--permission-reference",
            PERMISSION,
        ])
        .output()
        .unwrap(),
    );
    assert_eq!(applied["ok"], json!(true), "{applied}");
    let stamp = applied["result"]["backup"].as_str().unwrap().to_string();
    fs::remove_file(home.path().join(MOAI_DIR).join(NEW_MARKER)).unwrap();
    stamp
}

#[test]
fn an_interrupted_home_with_a_backup_and_a_receipt_gets_the_revert_preview() {
    let home = go_project_home();
    let stamp = stop_the_move_after_its_receipt(&home);

    // The HOME is what the review found: a Go backup beside a state folder that holds the
    // receipt of the move that did not finish.
    let verdict = classify_home(home.path());
    assert_eq!(verdict.generation, "interrupted", "{verdict:?}");
    assert_eq!(verdict.moai_dir, "folder", "{verdict:?}");
    assert!(!verdict.interrupted.is_empty(), "{verdict:?}");

    // The state folder already exists, so naming a rename back to it cannot help: the way out is
    // the preview of undoing the move.
    let refused = home_write::check(home.path()).unwrap_err();
    assert_eq!(refused.generation, "interrupted");
    assert_eq!(refused.way, Way::FinishRevert, "{refused:?}");
    for text in [refused.text(Lang::En), refused.text(Lang::Ko)] {
        assert!(text.contains("go-state-revert-plan"), "{text}");
        assert!(text.contains("--backup"), "{text}");
    }

    // The command the text names runs in that very state and answers for the stamp the move
    // left, taking the HOME as its project.
    let before = home.snapshot();
    let preview = envelope(
        home.command(&[
            "go-state-revert-plan",
            home.path().to_str().unwrap(),
            "--backup",
            &stamp,
        ])
        .output()
        .unwrap(),
    );
    assert_eq!(preview["ok"], json!(true), "{preview}");
    assert_eq!(home.snapshot(), before, "a preview writes nothing");
}
