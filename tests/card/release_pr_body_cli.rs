//! SPEC-20261216-release-procedure-cleanup REQ-4 and REQ-7: `moai pr-body-render --release`
//! renders the release pull request body from the release facts alone — no claim record, the
//! `audit-tier:` line first, and a refusal when the render would lose the tier or the
//! candidate.

use crate::common;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let out = common::git::command()
        .args(args)
        .current_dir(dir)
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A one-commit repository: its head is the candidate SHA the render names.
fn init_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["config", "user.email", "t@example.com"]);
    git(dir.path(), &["config", "user.name", "t"]);
    std::fs::write(dir.path().join("f.txt"), "one\n").unwrap();
    git(dir.path(), &["add", "f.txt"]);
    git(dir.path(), &["commit", "-q", "-m", "one"]);
    dir
}

fn head(dir: &Path) -> String {
    let out = common::git::command()
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Runs the binary with `HOME` named at a temporary folder: the home isolation scan
/// requires every binary run in a test to name a temporary HOME.
fn run(home: &Path, dir: &Path, args: &[&str]) -> Output {
    let out = Command::new(common::MOAI_BIN)
        .args(args)
        .current_dir(dir)
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", home)
        .env("USERPROFILE", home)
        .output()
        .unwrap();
    Output {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        code: out.status.code(),
    }
}

struct Output {
    stdout: String,
    stderr: String,
    code: Option<i32>,
}

impl Output {
    fn result(&self) -> serde_json::Value {
        let envelope: serde_json::Value = serde_json::from_str(&self.stdout)
            .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {}", self.stdout));
        envelope["result"].clone()
    }
}

fn render_args(project: &Path, base: &str) -> Vec<String> {
    // The claim-mode args that clap requires (`--receipts`, `--default-branch`) are passed
    // with harmless values in the release mode: the release render reads none of them.
    let receipts = project.join("receipts.json");
    std::fs::write(&receipts, "[]").unwrap();
    [
        "pr-body-render",
        project.to_str().unwrap(),
        "--release",
        "--receipts",
        receipts.to_str().unwrap(),
        "--default-branch",
        "main",
        "--base-branch",
        "main",
        "--base-sha",
        base,
        "--release-branch",
        "release/v4.2651.0",
        "--audit-tier",
        "2",
        "--check",
        "ci=0",
        "--check",
        "audit-gate=0",
        "--not-run",
        "windows_clippy: not_run on the Linux runner",
        "--marker",
        "<!-- moai-op pr_create:1:k:1 -->",
    ]
    .iter()
    .copied()
    .map(String::from)
    .collect()
}

/// REQ-4: the body is rendered from the release facts alone — the audit-tier line first, the
/// exact SHAs, the checks with exits, the review slot, the not_run list and the marker.
#[test]
fn release_body_carries_the_tier_the_shas_the_checks_and_the_marker() {
    let repo = init_repo();
    let home = tempfile::tempdir().unwrap();
    let base = head(repo.path());
    let args = render_args(repo.path(), &base);
    let out = run(
        home.path(),
        repo.path(),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    assert_eq!(out.code, Some(0), "{} {}", out.stdout, out.stderr);
    let result = out.result();
    let body = result["body"].as_str().unwrap();
    let first = body.lines().next().unwrap();
    assert_eq!(first, "audit-tier: 2", "the first line is the tier line");
    assert!(body.contains(&base), "the body names the base SHA");
    assert!(
        body.contains("release/v4.2651.0"),
        "the body names the release branch: {body}"
    );
    assert!(body.contains("| ci | 0 |"), "the ci row: {body}");
    assert!(
        body.contains("| audit-gate | 0 |"),
        "the audit-gate row: {body}"
    );
    assert!(
        body.contains("windows_clippy: not_run on the Linux runner"),
        "the not_run line: {body}"
    );
    assert!(
        body.contains("<!-- moai-op pr_create:1:k:1 -->"),
        "the marker: {body}"
    );
    assert_eq!(
        result["closing_keywords"],
        serde_json::json!(0),
        "no closing keyword is rendered"
    );
}

/// REQ-7: a render that lacks the audit-tier argument is refused before anything.
#[test]
fn release_render_needs_the_audit_tier() {
    let repo = init_repo();
    let home = tempfile::tempdir().unwrap();
    let base = head(repo.path());
    let mut args = render_args(repo.path(), &base);
    let tier_at = args
        .iter()
        .position(|a| a.as_str() == "--audit-tier")
        .unwrap();
    args.drain(tier_at..=tier_at + 1);
    let out = run(
        home.path(),
        repo.path(),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    assert_eq!(out.code, Some(1), "{} {}", out.stdout, out.stderr);
    assert!(
        out.stderr.contains("--release needs --audit-tier"),
        "{}",
        out.stderr
    );
}

/// REQ-7: a base SHA that is not 40 lowercase hex is refused.
#[test]
fn release_render_refuses_a_short_base_sha() {
    let repo = init_repo();
    let home = tempfile::tempdir().unwrap();
    let base = head(repo.path());
    let short = &base[..12];
    let mut args = render_args(repo.path(), &base);
    let sha_at = args.iter().position(|a| *a == base).unwrap();
    args[sha_at] = short.to_string();
    let out = run(
        home.path(),
        repo.path(),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    assert_eq!(out.code, Some(1), "{} {}", out.stdout, out.stderr);
    assert!(
        out.stderr.contains("must be 40 lowercase hex"),
        "{}",
        out.stderr
    );
}
