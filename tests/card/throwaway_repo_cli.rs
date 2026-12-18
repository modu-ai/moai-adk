//! SPEC-20261217-check-tool-rules REQ-8..REQ-12: `moai throwaway-repo` makes one verified
//! staging repository under the worktree's own `target/throwaway`, refuses a taken folder and
//! a name that spells a path, and names no option that forces, deletes or resets anything.

use crate::common;

use common::CleanEnv;
use serde_json::{json, Value};
use std::process::Command;
use tempfile::{tempdir, TempDir};

/// A fixture checkout: one plain git repository in a temp folder.
fn fixture_repo() -> TempDir {
    let dir = tempdir().unwrap();
    let out = common::git::command()
        .args(["init", "-q"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "git init failed in the fixture");
    dir
}

/// Runs `moai <args> --project <project>` with a temporary HOME and no session environment;
/// the output and its answer envelope parsed (`ok` is not asserted here).
fn run(project: &std::path::Path, args: &[&str]) -> (std::process::Output, Value) {
    let home = TempDir::new().unwrap();
    let out = Command::new(common::MOAI_BIN)
        .args(args)
        .arg("--project")
        .arg(project)
        .clean_env()
        .env("HOME", home.path())
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "no envelope for `moai {}`: {e}; stderr: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out, v)
}

/// REQ-8, REQ-10: the staging folder exists under the project's own `target/throwaway`, holds
/// a `.git` folder, and the answer's path and top level name the same place.
#[test]
fn makes_a_verified_staging_repository() {
    let project = fixture_repo();
    let (out, v) = run(project.path(), &["throwaway-repo", "danger-1"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(v["ok"], json!(true), "{v}");
    let path = project.path().join("target/throwaway/danger-1");
    // The answer's path is git-resolved, so a symlinked temp root differs textually on macOS;
    // compare the real places.
    assert_eq!(
        std::fs::canonicalize(std::path::Path::new(v["result"]["path"].as_str().unwrap())).unwrap(),
        std::fs::canonicalize(&path).unwrap(),
        "{v}"
    );
    assert_eq!(v["result"]["first_child"], json!("git init"), "{v}");
    assert!(
        path.join(".git").is_dir(),
        "no .git folder at {}",
        path.display()
    );
    assert_eq!(v["result"]["git_dir"], json!(true), "{v}");
    let made = std::fs::canonicalize(&path).unwrap();
    let top = std::fs::canonicalize(std::path::Path::new(
        v["result"]["toplevel"].as_str().unwrap(),
    ))
    .unwrap();
    assert_eq!(
        made, top,
        "the answer's top level is not the staging folder"
    );
}

/// REQ-11: a taken folder refuses with the reason and is left as it was; a name that spells a
/// path or a nested place refuses before anything is made.
#[test]
fn refuses_a_taken_folder_and_a_path_name() {
    let project = fixture_repo();
    let (_, first) = run(project.path(), &["throwaway-repo", "danger-1"]);
    assert_eq!(first["ok"], json!(true), "{first}");
    let (out, second) = run(project.path(), &["throwaway-repo", "danger-1"]);
    assert!(
        !out.status.success(),
        "a taken folder must refuse: {second}"
    );
    assert_eq!(second["ok"], json!(false), "{second}");
    let message = second["error"]["message"].as_str().unwrap();
    assert!(message.contains("already exists"), "{message}");
    assert!(
        message.contains("nothing was changed there"),
        "the refusal must say the folder was left as it was: {message}"
    );
    let (out, nested) = run(project.path(), &["throwaway-repo", "danger-2/sub"]);
    assert!(!out.status.success(), "a path name must refuse: {nested}");
    assert!(
        nested["error"]["message"]
            .as_str()
            .unwrap()
            .contains("only lower-case letters"),
        "{nested}"
    );
    assert!(
        !project.path().join("target/throwaway/danger-2").exists(),
        "a refused name must make nothing"
    );
}

/// REQ-12: the help names no dashed option that forces, deletes, resets, removes or prunes.
#[test]
fn help_names_no_destructive_option() {
    let home = TempDir::new().unwrap();
    let out = Command::new(common::MOAI_BIN)
        .args(["throwaway-repo", "--help"])
        .clean_env()
        .env("HOME", home.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "`moai throwaway-repo --help` failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    for flag in ["--force", "--delete", "--reset", "--remove", "--prune"] {
        assert!(!text.contains(flag), "the help names {flag}: {text}");
    }
    assert!(
        text.contains("--project"),
        "the help lost --project: {text}"
    );
}
