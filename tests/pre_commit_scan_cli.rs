//! The staged-additions secret scan of SPEC-20261217-hook-security-cleanup (AC-1 to AC-3): the
//! hidden `moai pre-commit-scan` verb reads the `+` lines of `git diff --cached`, counts the
//! lines that carry an access-token shape or a private-key header per file, and reports the
//! counts on stderr only (observe mode). The managed `pre-commit` hook text runs it after its
//! whitespace check and refuses the commit, with one fixed line, when `moai` is not on PATH.
//! Every token-shaped test string is assembled at run time from pieces, so no complete token
//! sits in this source file. Every child runs with a temporary HOME.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The body a token carries after its prefix: `len` characters of a fixed alphanumeric cycle.
fn body(len: usize) -> String {
    "aB3x".chars().cycle().take(len).collect()
}

/// A GitHub personal access token shape (`ghp_` + 36 alphanumerics), the prefix split so this
/// file never holds it whole.
fn github_token(body_len: usize) -> String {
    format!("{}{}{}", "gh", "p_", body(body_len))
}

/// The private-key block header, assembled from pieces.
fn key_header() -> String {
    format!("{}{} {}{}", "-----", "BEGIN", "RSA PRIVATE", " KEY-----")
}

fn make_repo() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let root = dir.path().join("repo");
    fs::create_dir_all(&root).expect("repo folder");
    common::git::git_ok(&root, &["init"]);
    (dir, root)
}

fn stage(root: &Path, name: &str, text: &str) {
    fs::write(root.join(name), text).expect("write file");
    common::git::git_ok(root, &["add", name]);
}

fn commit(root: &Path, message: &str) {
    common::git::git_in(root, &["commit", "-m", message]);
}

/// Runs `moai pre-commit-scan` in `root` with a temporary HOME and no inherited git location.
fn scan(root: &Path, home: &Path) -> Output {
    Command::new(common::MOAI_BIN)
        .arg("pre-commit-scan")
        .current_dir(root)
        .env("HOME", home)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .output()
        .expect("run moai pre-commit-scan")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

#[test]
fn pre_commit_scan_counts_a_staged_token_by_file_name_and_never_echoes_it() {
    let (dir, root) = make_repo();
    let token = github_token(36);
    stage(
        &root,
        "config.txt",
        &format!("clean line\nkey = {token}\nother = {token}\n"),
    );
    let out = scan(&root, dir.path());
    assert_eq!(out.status.code(), Some(0), "observe mode never fails");
    assert!(
        out.stdout.is_empty(),
        "stdout stays empty: {}",
        text(&out.stdout)
    );
    let stderr = text(&out.stderr);
    assert_eq!(
        stderr.lines().count(),
        1,
        "one line for the one file: {stderr}"
    );
    assert!(stderr.contains("config.txt"), "names the file: {stderr}");
    assert!(
        stderr.contains('2'),
        "counts the two matching lines: {stderr}"
    );
    assert!(
        !stderr.contains(&body(36)) && !stderr.contains("ghp_"),
        "no byte of the match is printed: {stderr}"
    );
}

#[test]
fn pre_commit_scan_prints_nothing_for_a_clean_or_empty_staged_diff() {
    let (dir, root) = make_repo();
    let empty = scan(&root, dir.path());
    assert_eq!(empty.status.code(), Some(0));
    assert!(empty.stdout.is_empty() && empty.stderr.is_empty());
    stage(
        &root,
        "notes.txt",
        "task-based prose and ghp_ alone\nno secret here\n",
    );
    let clean = scan(&root, dir.path());
    assert_eq!(clean.status.code(), Some(0));
    assert!(clean.stdout.is_empty(), "{}", text(&clean.stdout));
    assert!(clean.stderr.is_empty(), "{}", text(&clean.stderr));
}

#[test]
fn pre_commit_scan_reads_only_added_lines_not_removed_or_context_lines() {
    let (dir, root) = make_repo();
    let token = github_token(36);
    // The token is committed first; the staged change then removes it and edits a line two
    // lines away from it, so the diff carries it as a removed line and the neighbours as context.
    stage(
        &root,
        "app.txt",
        &format!("one\n{token}\nthree\nfour\nfive\n"),
    );
    commit(&root, "base");
    stage(&root, "app.txt", "one\nclean\nthree\nFOUR\nfive\n");
    let out = scan(&root, dir.path());
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert!(
        out.stderr.is_empty(),
        "removed and context lines are not scanned: {}",
        text(&out.stderr)
    );
}

#[test]
fn pre_commit_scan_lists_each_file_with_its_own_count_in_path_order() {
    let (dir, root) = make_repo();
    let token = github_token(36);
    stage(&root, "b file.txt", &format!("{token}\n"));
    stage(&root, "a.txt", &format!("{token}\n{token}\n{token}\n"));
    stage(&root, "c.txt", "nothing\n");
    let out = scan(&root, dir.path());
    assert_eq!(out.status.code(), Some(0));
    let stderr = text(&out.stderr);
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines.len(), 2, "only the files with a match: {stderr}");
    assert!(
        lines[0].contains("a.txt") && lines[0].contains('3'),
        "{stderr}"
    );
    assert!(
        lines[1].contains("b file.txt") && lines[1].contains('1'),
        "{stderr}"
    );
    assert!(!stderr.contains("c.txt"));
}

#[test]
fn pre_commit_scan_judges_the_token_table_at_its_edges() {
    let (dir, root) = make_repo();
    // The last passing length (35) and the first failing length are the table's `min` of 36.
    stage(&root, "short.txt", &format!("{}\n", github_token(35)));
    stage(&root, "exact.txt", &format!("{}\n", github_token(36)));
    // A word-start shape needs a non-alphanumeric character before it; a sentence may carry it.
    let openai = format!("{}{}{}", "s", "k-", body(32));
    stage(&root, "inside.txt", &format!("task{openai}\n"));
    stage(&root, "sentence.txt", &format!("the key is {openai}\n"));
    let out = scan(&root, dir.path());
    assert_eq!(out.status.code(), Some(0));
    let stderr = text(&out.stderr);
    assert!(
        !stderr.contains("short.txt"),
        "35 characters is no token: {stderr}"
    );
    assert!(stderr.contains("exact.txt"), "36 characters is: {stderr}");
    assert!(!stderr.contains("inside.txt"), "no word start: {stderr}");
    assert!(
        stderr.contains("sentence.txt"),
        "a prefix inside a sentence counts: {stderr}"
    );
}

#[test]
fn pre_commit_scan_counts_a_private_key_header_and_a_plus_plus_line() {
    let (dir, root) = make_repo();
    stage(&root, "key.txt", &format!("{}\nbody\n", key_header()));
    // An added line that starts with `++ ` shows in the diff as `+++ ...`; it is content, not
    // the file header, and is scanned like any other added line.
    let token = github_token(36);
    stage(&root, "plus.txt", &format!("++ {token}\n"));
    let out = scan(&root, dir.path());
    assert_eq!(out.status.code(), Some(0));
    let stderr = text(&out.stderr);
    assert!(stderr.contains("key.txt"), "{stderr}");
    assert!(stderr.contains("plus.txt"), "{stderr}");
    assert!(
        !stderr.contains("PRIVATE"),
        "the header is never echoed: {stderr}"
    );
}

#[test]
fn pre_commit_scan_outside_a_repository_says_so_once_and_exits_zero() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let work = dir.path().join("plain");
    fs::create_dir_all(&work).expect("folder");
    let out = Command::new(common::MOAI_BIN)
        .arg("pre-commit-scan")
        .current_dir(&work)
        .env("HOME", dir.path())
        .env("GIT_CEILING_DIRECTORIES", dir.path())
        .env_remove("GIT_DIR")
        .stdin(Stdio::null())
        .output()
        .expect("run");
    assert_eq!(out.status.code(), Some(0), "observe mode never fails");
    assert!(out.stdout.is_empty());
    assert_eq!(
        text(&out.stderr).lines().count(),
        1,
        "{}",
        text(&out.stderr)
    );
}

// --- the hook text -------------------------------------------------------------------------

fn install_hook(root: &Path) -> PathBuf {
    let path = root.join(".git").join("hooks").join("pre-commit");
    fs::write(&path, moai_cli::git_hooks::PRE_COMMIT_TEXT).expect("write hook");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

fn moai_path() -> String {
    format!(
        "{}:{}",
        PathBuf::from(common::MOAI_BIN)
            .parent()
            .expect("bin folder")
            .display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

/// Runs the installed hook directly in `root` with `PATH` as given and a temporary HOME.
fn run_hook(hook: &Path, root: &Path, path: &str) -> Output {
    Command::new(hook)
        .current_dir(root)
        .env("HOME", root.join("home"))
        .env("PATH", path)
        .env_remove("GIT_DIR")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .output()
        .expect("run hook")
}

#[test]
fn pre_commit_scan_hook_keeps_the_whitespace_check_and_adds_the_scan() {
    let (_dir, root) = make_repo();
    let hook = install_hook(&root);
    // The scan runs and reports; the commit goes on (observe mode).
    stage(&root, "secret.txt", &format!("{}\n", github_token(36)));
    let out = run_hook(&hook, &root, &moai_path());
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(out.stdout.is_empty(), "{}", text(&out.stdout));
    let stderr = text(&out.stderr);
    assert!(stderr.contains("secret.txt"), "{stderr}");
    assert!(!stderr.contains(&body(36)), "{stderr}");
    // The old check still refuses a whitespace error, and the scan does not hide its answer.
    stage(&root, "ws.txt", "trailing space \n");
    let out = run_hook(&hook, &root, &moai_path());
    assert_ne!(
        out.status.code(),
        Some(0),
        "git diff --cached --check still refuses"
    );
    assert!(
        text(&out.stdout).contains("ws.txt"),
        "{}",
        text(&out.stdout)
    );
}

#[test]
fn pre_commit_scan_hook_without_moai_refuses_with_one_fixed_line_and_writes_nothing() {
    let (_dir, root) = make_repo();
    let hook = install_hook(&root);
    stage(&root, "a.txt", "hello\n");
    let before = tree_listing(&root);
    let out = run_hook(&hook, &root, &common::git::path_env());
    assert_ne!(out.status.code(), Some(0), "the commit is refused");
    assert!(out.stdout.is_empty(), "{}", text(&out.stdout));
    let stderr = text(&out.stderr);
    assert_eq!(stderr.lines().count(), 1, "one fixed line: {stderr}");
    assert!(stderr.contains("git commit --no-verify"), "{stderr}");
    assert_eq!(tree_listing(&root), before, "the hook wrote nothing");
}

#[test]
fn pre_commit_scan_hook_refuses_a_real_commit_without_moai_and_no_verify_skips_it() {
    let (_dir, root) = make_repo();
    install_hook(&root);
    fs::write(root.join("a.txt"), "hello\n").expect("file");
    common::git::git_ok(&root, &["add", "a.txt"]);
    let git = |args: &[&str], path: &str| -> Output {
        common::git::command()
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.excludesFile=/dev/null",
            ])
            .args(args)
            .current_dir(&root)
            .env("HOME", root.join("home"))
            .env("PATH", path)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(Stdio::null())
            .output()
            .expect("git")
    };
    let path = common::git::path_env();
    let refused = git(&["commit", "-m", "first"], &path);
    assert_ne!(refused.status.code(), Some(0));
    assert!(
        text(&refused.stderr).contains("--no-verify"),
        "{}",
        text(&refused.stderr)
    );
    assert!(
        !git(&["rev-parse", "--verify", "HEAD"], &path)
            .status
            .success(),
        "no commit was made"
    );
    let skipped = git(&["commit", "--no-verify", "-m", "first"], &path);
    assert_eq!(skipped.status.code(), Some(0), "{}", text(&skipped.stderr));
}

/// Runs a real `git commit` with the installed hook, `moai` on PATH and a temporary HOME. Git
/// hands the hook its own `GIT_INDEX_FILE` for `commit -a` and `commit <path>`.
fn real_commit(root: &Path, args: &[&str]) -> Output {
    common::git::command()
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .arg("commit")
        .args(args)
        .current_dir(root)
        .env("HOME", root.join("home"))
        .env("PATH", moai_path())
        .env_remove("GIT_DIR")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .output()
        .expect("git commit")
}

/// A repository with the hook installed and `app.txt` committed, then changed in the work tree
/// with one token-shaped added line that is not staged.
fn repo_with_unstaged_token() -> (tempfile::TempDir, PathBuf) {
    let (dir, root) = make_repo();
    stage(&root, "app.txt", "one\ntwo\n");
    commit(&root, "base");
    install_hook(&root);
    fs::write(
        root.join("app.txt"),
        format!("one\ntwo\nkey = {}\n", github_token(36)),
    )
    .expect("modify");
    (dir, root)
}

#[test]
fn pre_commit_scan_hook_sees_the_temporary_index_of_commit_dash_a() {
    let (_dir, root) = repo_with_unstaged_token();
    let out = real_commit(&root, &["-a", "-m", "x"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let stderr = text(&out.stderr);
    assert!(
        stderr.contains("moai pre-commit-scan: app.txt: 1 added line"),
        "the scan reads the index git committed: {stderr}"
    );
    assert!(!stderr.contains(&body(36)), "{stderr}");
}

#[test]
fn pre_commit_scan_hook_sees_the_temporary_index_of_commit_with_a_path() {
    let (_dir, root) = repo_with_unstaged_token();
    let out = real_commit(&root, &["app.txt", "-m", "x"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let stderr = text(&out.stderr);
    assert!(
        stderr.contains("moai pre-commit-scan: app.txt: 1 added line"),
        "the scan reads the index git committed: {stderr}"
    );
    assert!(!stderr.contains(&body(36)), "{stderr}");
}

#[test]
fn pre_commit_scan_hook_still_reports_a_staged_token_of_a_plain_commit() {
    let (_dir, root) = make_repo();
    install_hook(&root);
    stage(&root, "secret.txt", &format!("{}\n", github_token(36)));
    let out = real_commit(&root, &["-m", "x"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(
        text(&out.stderr).contains("moai pre-commit-scan: secret.txt: 1 added line"),
        "{}",
        text(&out.stderr)
    );
}

/// Every path under `root` (the work tree and `.git`), sorted, with its size.
fn tree_listing(root: &Path) -> Vec<(String, u64)> {
    fn walk(dir: &Path, out: &mut Vec<(String, u64)>) {
        for entry in fs::read_dir(dir).expect("read dir").flatten() {
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).expect("meta");
            out.push((path.display().to_string(), meta.len()));
            if meta.is_dir() {
                walk(&path, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out.sort();
    out
}
