//! `moai key-helper` (SPEC-20261122-glm-profile, REQ-8 and REQ-9, AC-6): the command Claude
//! Code runs as `apiKeyHelper`. It prints the stored key and nothing else, only to a stdout that
//! is not a terminal, and fails closed with one plain line on stderr. Every case uses a
//! temporary HOME, a temporary working directory and a synthetic key made at run time; the real
//! home and the real vault are never read, and no answer may hold the key except the one
//! stdout of the success case.
#![cfg(unix)]

mod common;
use common::pty::{env_with, piped, stdout_on_terminal, Env, Seen};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;

/// A synthetic key that cannot be a real one.
fn synthetic(tag: &str) -> String {
    format!("moai-test-key-{}-{}", std::process::id(), tag)
}

/// A temporary HOME and, inside it, a working directory that is not a git work tree.
fn home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::TempDir::new().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir(home.join("work")).unwrap();
    (dir, home)
}

fn env(home: &Path) -> Env {
    let path = std::env::var("PATH").unwrap_or_default();
    env_with(
        &[
            ("HOME", home.to_str().unwrap()),
            ("GIT_CEILING_DIRECTORIES", home.to_str().unwrap()),
            ("PATH", path.as_str()),
        ],
        &[],
    )
}

/// `key-set glm` with the value on stdin, from `cwd`; `args` are added after the provider.
fn store(home: &Path, cwd: &Path, args: &[&str], key: &str) {
    let mut child = Command::new(BIN)
        .args(["key-set", "glm"])
        .args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .env("GIT_CEILING_DIRECTORIES", home)
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(key.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "key-set failed: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// A git work tree inside the temporary HOME, so the vault has a project folder for it.
fn repo(home: &Path) -> PathBuf {
    let repo = home.join("My Repo");
    fs::create_dir(&repo).unwrap();
    let init = common::git::command()
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap();
    assert!(init.success());
    repo
}

fn shared_entry(home: &Path) -> PathBuf {
    moai_cli::home_root::path(home).join("vault/_shared/glm.key")
}

/// A refusal: a non-zero exit, nothing on stdout, one plain line on stderr, and no key text.
fn assert_refused(seen: &Seen, key: &str) {
    assert!(
        matches!(seen.code, Some(code) if code != 0),
        "a refusal exits non-zero: {seen:?}"
    );
    assert_eq!(seen.stdout.trim(), "", "stdout of a refusal: {seen:?}");
    let line = seen.stderr.trim();
    assert!(!line.is_empty(), "a refusal says why on stderr: {seen:?}");
    assert_eq!(line.lines().count(), 1, "one line: {seen:?}");
    assert!(!seen.stdout.contains(key) && !seen.stderr.contains(key));
}

#[test]
fn a_pipe_gets_exactly_the_key() {
    let (_d, home) = home();
    let work = home.join("work");
    let key = synthetic("pipe");
    store(&home, &work, &["--shared"], &key);
    let seen = piped(BIN, &work, &env(&home), &["key-helper", "glm"]);
    assert_eq!(seen.code, Some(0), "{seen:?}");
    assert_eq!(seen.stdout, key, "exactly the key, no newline or label");
    assert_eq!(seen.stderr, "", "nothing on stderr");
}

#[test]
fn a_terminal_stdout_is_refused_without_the_key() {
    let (_d, home) = home();
    let work = home.join("work");
    let key = synthetic("tty");
    store(&home, &work, &["--shared"], &key);
    let seen = stdout_on_terminal(BIN, &work, &env(&home), &["key-helper", "glm"]);
    assert_refused(&seen, &key);
}

#[test]
fn a_missing_entry_fails_closed() {
    let (_d, home) = home();
    let work = home.join("work");
    let seen = piped(BIN, &work, &env(&home), &["key-helper", "glm"]);
    assert_refused(&seen, "moai-test-key");
}

#[test]
fn a_blocked_entry_fails_closed_and_names_no_value() {
    let (_d, home) = home();
    let work = home.join("work");
    let key = synthetic("blocked");
    store(&home, &work, &["--shared"], &key);
    fs::set_permissions(shared_entry(&home), fs::Permissions::from_mode(0o644)).unwrap();
    let seen = piped(BIN, &work, &env(&home), &["key-helper", "glm"]);
    assert_refused(&seen, &key);
}

#[test]
fn a_provider_name_cannot_leave_the_vault() {
    let (_d, home) = home();
    let work = home.join("work");
    let key = synthetic("name");
    store(&home, &work, &["--shared"], &key);
    let seen = piped(BIN, &work, &env(&home), &["key-helper", "../glm"]);
    assert_refused(&seen, &key);
    assert_eq!(
        seen.stderr.trim(),
        "key-helper: the provider name is not valid",
        "refused by name, before any path is built"
    );
}

#[test]
fn a_vault_that_cannot_be_resolved_does_not_echo_the_argument() {
    // The state folder moved away and linked back: the project cannot be resolved, and the
    // read's own advice names the provider. The helper must not repeat what was typed.
    let (_d, home) = home();
    fs::create_dir(home.join(moai_cli::HOME_STATE_DIR)).unwrap();
    let project = repo(&home);
    store(&home, &project, &["--shared"], &synthetic("linked"));
    let state = moai_cli::home_root::path(&home);
    let moved = home.join("state-fixture");
    fs::rename(&state, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &state).unwrap();

    let typed = "k3y-typed-by-mistake";
    let seen = piped(BIN, &project, &env(&home), &["key-helper", typed]);
    assert_refused(&seen, typed);
}

#[test]
fn a_key_typed_as_the_argument_is_not_echoed() {
    // A short lower-case key passes the provider name rule, so no refusal may repeat the
    // argument: with no entry for it the line says so without naming what was typed.
    let (_d, home) = home();
    let work = home.join("work");
    let typed = "k3y-typed-by-mistake";
    let seen = piped(BIN, &work, &env(&home), &["key-helper", typed]);
    assert_refused(&seen, typed);
}

#[test]
fn the_helper_reads_the_entry_the_launcher_reads() {
    // The launcher's read (`key_vault::read_here_from`): the project's entry first, then the
    // shared one; a folder that is no project reads the shared entry.
    let (_d, home) = home();
    let work = home.join("work");
    let project = repo(&home);
    let shared = synthetic("shared");
    let own = synthetic("project");
    store(&home, &work, &["--shared"], &shared);

    let seen = piped(BIN, &project, &env(&home), &["key-helper", "glm"]);
    assert_eq!(seen.stdout, shared, "no project entry yet: {seen:?}");

    store(&home, &project, &[], &own);
    let seen = piped(BIN, &project, &env(&home), &["key-helper", "glm"]);
    assert_eq!(seen.stdout, own, "the project's entry wins: {seen:?}");

    let seen = piped(BIN, &work, &env(&home), &["key-helper", "glm"]);
    assert_eq!(seen.stdout, shared, "a folder that is no project: {seen:?}");
}
