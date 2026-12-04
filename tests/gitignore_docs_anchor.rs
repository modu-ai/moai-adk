//! The root `docs/` ignore rule stays anchored to the repository root (C-736).
//!
//! C-676 wrote the rule as a bare `docs/`, and a slash-less directory pattern
//! matches a folder of that name at any depth: it swallowed
//! `docs-site/src/content/docs/`, so every new page there needed `git add -f`.
//! The rule reads `/docs/` now; these fixtures pin both sides of that line
//! with the repository's own `.gitignore` bytes, through the shared git
//! runner (`tests/common/git.rs`), never against the real repository's state.

mod common;

use common::git::git_raw;
use std::fs;
use tempfile::TempDir;

/// Builds a fresh fixture repository whose `.gitignore` is the repository's
/// real file, with the two paths the criterion names inside it.
fn fixture_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    common::git::git_ok(dir.path(), &["init", "-q"]);
    let gitignore = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/.gitignore"));
    fs::write(dir.path().join(".gitignore"), gitignore).unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();
    let page = dir.path().join("docs-site/src/content/docs/ko/x.md");
    fs::create_dir_all(page.parent().unwrap()).unwrap();
    fs::write(dir.path().join("docs/x.md"), "internal\n").unwrap();
    fs::write(&page, "guide\n").unwrap();
    dir
}

#[test]
fn the_root_docs_rule_ignores_only_the_root_docs_folder() {
    let dir = fixture_repo();

    // A file under the root `docs/` is ignored, by the anchored `/docs/` rule.
    let root = git_raw(
        dir.path(),
        &["check-ignore", "--no-index", "-v", "docs/x.md"],
    );
    assert!(
        root.success,
        "root docs/x.md must be ignored: {} / {}",
        root.stdout, root.stderr
    );
    assert!(
        root.stdout.contains("/docs/\tdocs/x.md"),
        "the matching rule must be the anchored /docs/ line: {}",
        root.stdout
    );

    // A guide page under docs-site is not ignored: git takes it normally.
    let site = git_raw(
        dir.path(),
        &[
            "check-ignore",
            "--no-index",
            "-v",
            "docs-site/src/content/docs/ko/x.md",
        ],
    );
    assert!(
        !site.success,
        "docs-site/src/content/docs/ko/x.md must not be ignored: {} / {}",
        site.stdout, site.stderr
    );

    // And `git status` agrees with both answers above.
    let status = common::git::git(dir.path(), &["status", "--porcelain"]);
    assert!(
        status.contains("?? docs-site/"),
        "the guide page must show as untracked: {status:?}"
    );
    assert!(
        !status.contains("docs/x.md"),
        "the internal page must not show in status: {status:?}"
    );
}
