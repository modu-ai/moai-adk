//! Which commit a build came from (SPEC-20261203-build-commit-metadata). `build.rs` includes
//! this file and bakes the resolved value as `MOAI_BUILD_COMMIT`; the crate reads it as
//! [`BUILD_COMMIT`] and shows it on `--version`'s second line, in the install receipt
//! (schema version 2, the new `build_commit` field) and in `install-inspect` — always the
//! same one string (D-1): `<40 lowercase hex>`, or that with `-dirty`, or nothing at all.

use std::path::Path;
use std::process::{Command, Stdio};

/// The environment variable a caller (a CI build) sets to hand the build its commit (REQ-2).
pub const CALLER_ENV: &str = "MOAI_BUILD_COMMIT";

/// The commit this binary was built from (REQ-1): `Some` when the build recorded one, `None`
/// for a build that could not name a commit (REQ-3, never a placeholder). A CI build carries
/// the caller's value verbatim (REQ-2).
pub const BUILD_COMMIT: Option<&'static str> = option_env!("MOAI_BUILD_COMMIT");

/// Resolves the commit a build records (D-2): the caller's `MOAI_BUILD_COMMIT` value wins
/// verbatim, without running git (REQ-2); otherwise the full 40 lowercase hex of
/// `git rev-parse HEAD` in `dir`, plus `-dirty` when that work tree holds uncommitted
/// changes (REQ-1); `None` when git is unavailable or `dir` is not a work tree, never a
/// placeholder (REQ-3).
pub fn resolve(caller: Option<&str>, dir: &Path) -> Option<String> {
    // REQ-2: a non-empty caller value wins verbatim and git never runs. The empty string is
    // no value, so it falls through to the git read.
    if let Some(value) = caller.filter(|value| !value.is_empty()) {
        return Some(value.to_string());
    }
    // REQ-3: a failed or malformed HEAD read records nothing — the sources may be a tarball
    // or git may be absent; a placeholder would lie about the provenance.
    let head = git(dir, &["rev-parse", "HEAD"])?;
    if !is_hex(&head) {
        return None;
    }
    // REQ-1: uncommitted changes mark the value `-dirty`. Failure mapping (the build's own
    // choice, the REQs pin only the success cases): a failed `status` read proves neither a
    // clean nor a dirty tree, so the whole value is dropped rather than present a HEAD whose
    // dirtiness is unproven.
    match git(dir, &["status", "--porcelain"]) {
        Some(status) if status.is_empty() => Some(head),
        Some(_) => Some(format!("{head}-dirty")),
        None => None,
    }
}

/// The trimmed stdout of one successful plain git call in `dir`; `None` when git is missing,
/// fails, or the output is not UTF-8.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout)
        .ok()
        .map(|s| s.trim().to_string())
}

/// The shape a recorded commit may take (D-1): exactly 40 lowercase hex, optionally with a
/// `-dirty` suffix. Receipts validate their recorded value against this, so a malformed
/// caller value can never enter a receipt; the hex-and-dash alphabet already excludes
/// control characters and credential shapes.
pub fn well_formed(value: &str) -> bool {
    let hex = value.strip_suffix("-dirty").unwrap_or(value);
    is_hex(hex)
}

/// Exactly 40 lowercase hex digits (D-1's commit shape, without the `-dirty` suffix).
fn is_hex(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use tempfile::TempDir;

    /// One guarded git call in `dir` (the tests/common/git.rs pattern: no user or system
    /// config, no background maintenance, English messages); asserts success, returns stdout.
    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("LC_ALL", "C")
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A git repository with one committed file in a fresh temp dir. Every git child runs
    /// with the guarded environment and a `-c` identity, so no real config is read and
    /// nothing outside the temp dir is touched.
    fn committed_repo() -> (TempDir, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().to_path_buf();
        git(&dir, &["init", "-q"]);
        fs::write(dir.join("file.txt"), "one\n").unwrap();
        let identity = [
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ];
        let mut add = identity.to_vec();
        add.extend(["add", "file.txt"]);
        git(&dir, &add);
        let mut commit = identity.to_vec();
        commit.extend(["commit", "-q", "-m", "one"]);
        git(&dir, &commit);
        (tmp, dir)
    }

    // SPEC-20261203-build-commit-metadata AC-4 (REQ-2), EXPECTED_RED on the stub: the caller's
    // value is returned verbatim and git never runs.
    #[test]
    fn the_commit_resolution_prefers_the_caller_value_without_running_git() {
        let (_tmp, dir) = committed_repo();
        let caller = "ci-not-a-value-git-could-produce";
        assert_eq!(resolve(Some(caller), &dir).as_deref(), Some(caller));
    }

    // SPEC-20261203-build-commit-metadata AC-4 (REQ-3), EXPECTED_RED on the stub: a folder
    // that is not a git work tree records no commit.
    #[test]
    fn a_source_tree_without_git_records_no_commit() {
        let tmp = TempDir::new().unwrap();
        assert_eq!(resolve(None, tmp.path()), None);
    }

    // Extra guard for REQ-1's dirty clause (not an AC), EXPECTED_RED on the stub: a work tree
    // with uncommitted changes records `<head>-dirty`.
    #[test]
    fn a_dirty_source_tree_records_the_head_with_dirty() {
        let (_tmp, dir) = committed_repo();
        let head = git(&dir, &["rev-parse", "HEAD"]);
        fs::write(dir.join("file.txt"), "two\n").unwrap();
        assert_eq!(
            resolve(None, &dir).as_deref(),
            Some(format!("{head}-dirty").as_str())
        );
    }
}
