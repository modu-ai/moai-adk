//! The smoke harness's command-line behavior (SPEC-20261210-rust-smoke-harness), ported from
//! the deleted Python suite `tests/smoke_harness_test.py` (the suite of
//! SPEC-20261119-smoke-harness).
//!
//! These tests run the real harness the way the Python tests did: `bash tools/smoke/run.sh
//! <area> --bin <fake>` as a child process with a caller environment of only PATH and a decoy
//! HOME (plus the env a test names). The decoy is a temp folder with sentinel files and a
//! before/after snapshot: a harness that read or wrote the caller's HOME would change the
//! decoy or leak its path. The fake binaries are shell scripts under temp folders; run.sh
//! finds the built harness itself through `MOAI_SMOKE_BIN`.
//!
//! A shell script is no program on Windows (nothing reads its `#!` line, so starting it fails
//! with os error 193): the tests that need a scripted binary to answer run on Unix only, and
//! `ac1_on_windows_a_script_is_no_program_and_fails_the_version_step` pins what the harness
//! answers there. The real binary's Windows run is the release `Smoke` step (SPEC D-3, AC-8).
//!
//! The test names carry the acceptance criteria they prove (`ac1_` the failure grade, `ac2_`
//! the isolation grade, `ac4_` the usage grade of this SPEC; the Python suite's own AC names
//! in its docstrings are the earlier SPEC's). The full 23-method mapping lives in the SPEC
//! Result: the 20 command-line methods ported here, the 3 direct-call identity methods as the
//! `smoke_` unit tests in `src/smoke.rs`, and the removal-mock method
//! (`test_a_root_that_cannot_be_removed_is_named_and_fails_the_run`) covered by design — its
//! `mock.patch` of the remover is unreachable through the command line, and it pins REQ-14's
//! removal-failure path, which no weaker CLI test can reach.

mod common;
use common::CleanEnv;
use std::collections::BTreeMap;
use std::fs;
#[cfg(unix)]
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

/// The worktree root the test binary is built from; `tools/smoke/run.sh` sits under it.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn run_sh() -> PathBuf {
    repo_root().join("tools").join("smoke").join("run.sh")
}

/// One entry under a snapshotted folder: a folder by name, a file by its exact bytes (the
/// Python snapshot hashed the bytes; the comparison is the same, without the digest).
#[derive(Debug, PartialEq)]
enum Entry {
    Dir,
    File(Vec<u8>),
}

/// Every entry under `folder` (files by content, folders by name; links are not followed):
/// what a read-only caller leaves unchanged. This only ever walks the temporary decoy folder.
fn snapshot(folder: &Path) -> BTreeMap<String, Entry> {
    let mut seen = BTreeMap::new();
    visit(folder, "", &mut seen);
    seen
}

fn visit(current: &Path, relative: &str, seen: &mut BTreeMap<String, Entry>) {
    let mut names: Vec<(String, PathBuf)> = match fs::read_dir(current) {
        Ok(listing) => listing
            .filter_map(|entry| entry.ok())
            .map(|entry| {
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    entry.path(),
                )
            })
            .collect(),
        Err(_) => return,
    };
    names.sort();
    for (name, path) in names {
        let rel = if relative.is_empty() {
            name
        } else {
            format!("{relative}/{name}")
        };
        let is_dir = fs::symlink_metadata(&path)
            .map(|meta| meta.is_dir())
            .unwrap_or(false);
        if is_dir {
            seen.insert(rel.clone(), Entry::Dir);
            visit(&path, &rel, seen);
        } else if let Ok(bytes) = fs::read(&path) {
            seen.insert(rel, Entry::File(bytes));
        }
    }
}

/// A folder standing for the caller's real HOME, with sentinel files (`Decoy` there).
struct Decoy {
    _guard: tempfile::TempDir,
    path: String,
    before: BTreeMap<String, Entry>,
}

impl Decoy {
    fn new() -> Self {
        let guard = tempfile::tempdir().expect("the decoy HOME temp folder is created");
        let path = fs::canonicalize(guard.path())
            .expect("the decoy path resolves")
            .display()
            .to_string();
        let root = Path::new(&path);
        fs::create_dir(root.join(".claude")).expect("the decoy .claude folder is created");
        fs::write(
            root.join(".claude").join("settings.json"),
            "{\"decoy\":true}\n",
        )
        .expect("the decoy settings file is written");
        fs::write(root.join("sentinel.txt"), "do not touch\n")
            .expect("the decoy sentinel file is written");
        let before = snapshot(root);
        Self {
            _guard: guard,
            path,
            before,
        }
    }

    fn home(&self) -> &str {
        &self.path
    }

    fn assert_untouched(&self, context: &str) {
        let after = snapshot(Path::new(&self.path));
        assert_eq!(self.before, after, "the caller's HOME changed\n{context}");
    }
}

/// An executable shell script standing for the binary under test (`fake_binary` there); the
/// guard keeps the folder alive for the run.
fn fake_binary(body: &str) -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().expect("the fake binary temp folder is created");
    let script = guard.path().join("moai-cli");
    fs::write(&script, format!("#!/bin/sh\n{body}")).expect("the fake script is written");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
            .expect("the fake script is made executable");
    }
    (guard, script)
}

/// A binary whose `cc -a --dry-run` answers and whose `cc -a` starts the fake host the way
/// `host_line` says (the harness puts that host first on the step PATH; `launcher_fake`). Only
/// the Unix-only launcher tests use it.
#[cfg(unix)]
fn launcher_fake(host_line: &str) -> (tempfile::TempDir, PathBuf) {
    fake_binary(
        r#"case "$1" in
  cc) case "$*" in
    *--dry-run*) echo '{"host":"claude","argv":["claude"],"executed":false}';;
    *) @HOST_LINE@;;
  esac;;
esac
"#
        .replace("@HOST_LINE@", host_line)
        .as_str(),
    )
}

/// `tools/smoke/run.sh` with a caller environment that has only PATH and the decoy HOME
/// (plus `extra_env`), as a lane's shell would (`smoke` there).
fn smoke(args: &[&str], home: &str, extra_env: &[(&str, &str)]) -> Output {
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string());
    Command::new("bash")
        .arg(run_sh())
        .args(args)
        .clean_env()
        .env("PATH", path)
        .env("HOME", home)
        .envs(extra_env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run.sh runs")
}

fn stdout_str(result: &Output) -> String {
    String::from_utf8_lossy(&result.stdout).into_owned()
}

fn stderr_str(result: &Output) -> String {
    String::from_utf8_lossy(&result.stderr).into_owned()
}

fn all_text(result: &Output) -> String {
    format!("{}{}", stdout_str(result), stderr_str(result))
}

/// The last non-empty stdout line (the summary line).
fn last_line(result: &Output) -> String {
    stdout_str(result)
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .to_string()
}

/// A trace line `[<mark>] <name> ...` — the Python regexes `(?m)^\[ok\] +stage-package ` in
/// kind; pass `name` with its trailing space.
fn has_line(out: &str, mark: &str, name: &str) -> bool {
    out.lines()
        .any(|line| line.starts_with(mark) && line[mark.len()..].trim_start().starts_with(name))
}

/// A FAIL line for `name` whose reason holds `reason_contains` (empty matches any reason) —
/// the Python regexes `(?m)^\[FAIL\] +<name> .*<reason>` in kind.
fn fail_line(out: &str, name: &str, reason_contains: &str) -> bool {
    out.lines().any(|line| {
        line.starts_with("[FAIL]")
            && line["[FAIL]".len()..].trim_start().starts_with(name)
            && line.contains(reason_contains)
    })
}

/// The temporary root named on a start line (`smoke: start area=... bin=... root=<path>`).
fn root_of_line(line: &str) -> PathBuf {
    assert!(
        line.starts_with("smoke: start "),
        "the first line is the start line: {line}"
    );
    let rest = line
        .split(" root=")
        .nth(1)
        .expect("the start line names the root");
    PathBuf::from(rest.split_whitespace().next().expect("the root is spelled"))
}

fn root_of(result: &Output) -> PathBuf {
    let first = stdout_str(result)
        .lines()
        .next()
        .expect("the start line is printed")
        .to_string();
    root_of_line(&first)
}

/// `Path::resolve()` as the Python test used it: resolve what exists, keep a missing tail —
/// the run removes its root before this reads the step's HOME back, so the tail is gone by
/// then and a strict resolution would fail. Only the Unix-only isolation test uses it.
#[cfg(unix)]
fn resolve_loose(path: &Path) -> PathBuf {
    match fs::canonicalize(path) {
        Ok(resolved) => resolved,
        Err(_) => {
            let mut tail: Vec<std::ffi::OsString> = Vec::new();
            let mut probe = path.to_path_buf();
            loop {
                match probe.parent() {
                    Some(parent) => {
                        if let Some(name) = probe.file_name() {
                            tail.push(name.to_os_string());
                        }
                        if let Ok(resolved) = fs::canonicalize(parent) {
                            let mut resolved = resolved;
                            for part in tail.iter().rev() {
                                resolved.push(part);
                            }
                            return resolved;
                        }
                        probe = parent.to_path_buf();
                    }
                    None => return path.to_path_buf(),
                }
            }
        }
    }
}

/// Removes a folder on drop, even through an assertion failure (`addCleanup(rmtree, …)`).
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        make_removable(&self.0);
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Give every folder under `path` back its owner permissions (the test-side twin of the
/// harness's own recovery, used only on an unexpected leftover).
#[cfg(unix)]
fn make_removable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if fs::symlink_metadata(path)
        .map(|meta| meta.is_dir())
        .unwrap_or(false)
    {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
        if let Ok(listing) = fs::read_dir(path) {
            for entry in listing.filter_map(|entry| entry.ok()) {
                make_removable(&entry.path());
            }
        }
    }
}

#[cfg(not(unix))]
fn make_removable(_path: &Path) {}

// AC-1 (the Python FailureTest): a failing step names itself and shows its command, exit code
// and output; the run stops there, the trace keeps its shape and the caller's HOME stays
// untouched.

#[test]
#[cfg(unix)]
fn ac1_a_binary_that_fails_stops_at_its_first_step() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary("echo \"boom: $*\" >&2\nexit 3\n");
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(has_line(&out, "[ok]", "stage-package "), "{out}");
    assert!(has_line(&out, "[FAIL]", "version "), "{out}");
    assert!(
        out.lines().any(|line| {
            line.starts_with("  command: ")
                && line.contains("moai-cli")
                && line.ends_with(" --version")
        }),
        "{out}"
    );
    assert!(out.lines().any(|line| line == "  exit: 3"), "{out}");
    assert!(out.contains("boom: --version"), "{out}");
    assert!(!has_line(&out, "[ok]", "install-inspect"), "{out}");
    assert!(
        last_line(&result).starts_with("smoke: install fail steps=2 failed=version "),
        "{out}"
    );
    decoy.assert_untouched(&out);
}

#[test]
#[cfg(unix)]
fn ac1_an_answer_that_is_not_the_expected_json_names_the_step_and_shows_it() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary(
        r#"case "$1" in --version) echo "moai-cli 0.0.0 (rust)";; *) echo "not json at all";; esac
"#,
    );
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(has_line(&out, "[ok]", "version "), "{out}");
    assert!(fail_line(&out, "install-inspect ", ""), "{out}");
    assert!(out.contains("not json at all"), "{out}");
    assert!(
        last_line(&result).contains("failed=install-inspect "),
        "{out}"
    );
}

#[test]
#[cfg(unix)]
fn ac1_a_binary_of_the_wrong_generation_fails_the_version_step() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary("echo \"moai 2.0.0 (go)\"\n");
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(fail_line(&out, "version ", "Rust signature"), "{out}");
    assert!(out.contains("moai 2.0.0 (go)"), "{out}");
    assert!(last_line(&result).contains("failed=version "), "{out}");
}

/// On Windows a script stand-in cannot be started, and the failure grade still holds: the version
/// step is named, its command is shown, the run stops there with exit 1 and the caller's HOME
/// stays untouched. This is the part of AC-1 a script reaches there; the scripted answers of the
/// other `ac1_` and `ac2_` tests need a Unix kernel.
#[test]
#[cfg(windows)]
fn ac1_on_windows_a_script_is_no_program_and_fails_the_version_step() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary("exit 0\n");
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(has_line(&out, "[ok]", "stage-package "), "{out}");
    assert!(fail_line(&out, "version ", "could not run it"), "{out}");
    assert!(
        out.lines()
            .any(|line| line.starts_with("  command: ") && line.ends_with(" --version")),
        "{out}"
    );
    assert!(last_line(&result).contains("failed=version "), "{out}");
    decoy.assert_untouched(&out);
}

#[test]
#[cfg(unix)]
fn ac1_an_install_inspection_that_writes_into_the_home_is_a_failure() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary(
        r#"case "$1" in
  --version) echo "moai-cli 0.0.0 (rust)";;
  install-inspect) echo leak > "$HOME/leak.txt"
    echo "{\"ok\":true,\"result\":{\"home_state_root\":\"$HOME/.moai-cli\"}}";;
esac
"#,
    );
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(has_line(&out, "[ok]", "install-inspect "), "{out}");
    assert!(
        fail_line(&out, "home-untouched ", "holds 1 entries"),
        "{out}"
    );
    assert!(
        last_line(&result).contains("failed=home-untouched "),
        "{out}"
    );
}

#[test]
#[cfg(unix)]
fn ac1_a_host_that_gets_no_terminal_fails_the_launcher_step() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = launcher_fake("claude --name agent-1 < /dev/null");
    let result = smoke(
        &["launcher", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(has_line(&out, "[ok]", "dry-run "), "{out}");
    assert!(
        fail_line(&out, "host-in-pty ", "did not get a terminal"),
        "{out}"
    );
    assert!(last_line(&result).contains("failed=host-in-pty "), "{out}");
}

#[test]
#[cfg(unix)]
fn ac1_a_host_that_sees_another_home_fails_the_launcher_step() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = launcher_fake("HOME=/nonexistent-elsewhere claude --name agent-1");
    let result = smoke(
        &["launcher", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(
        fail_line(&out, "host-in-pty ", "did not see the temporary HOME"),
        "{out}"
    );
}

#[test]
#[cfg(unix)]
fn ac1_an_update_preview_that_writes_into_the_home_is_a_failure() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary(
        r#"case "$1" in
  --version) echo "moai-cli 0.0.0 (rust)";;
  update) echo leak > "$HOME/leak.txt"
    echo '{"ok":true,"result":{"applied":false,"nothing_to_apply":false,"plan_digest":"sha256:abc"}}';;
esac
"#,
    );
    let result = smoke(
        &["update", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(fail_line(&out, "preview ", "wrote 1 entries"), "{out}");
    assert!(last_line(&result).contains("failed=preview "), "{out}");
    decoy.assert_untouched(&out);
}

#[test]
#[cfg(unix)]
fn ac1_a_new_folder_or_link_in_the_home_counts_as_a_write() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary(
        r#"case "$1" in
  --version) echo "moai-cli 0.0.0 (rust)";;
  install-inspect) mkdir "$HOME/newdir"; ln -s /nonexistent "$HOME/link"
    echo "{\"ok\":true,\"result\":{\"home_state_root\":\"$HOME/.moai-cli\"}}";;
esac
"#,
    );
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(
        fail_line(&out, "home-untouched ", "holds 2 entries"),
        "{out}"
    );
    assert!(
        last_line(&result).contains("failed=home-untouched "),
        "{out}"
    );
}

/// The trigger is an unreadable file, the Unix shape REQ-8's unexpected error covers; on a
/// platform without file modes the copy succeeds and this trigger does not exist.
#[test]
#[cfg(unix)]
fn ac1_an_error_the_harness_did_not_expect_is_a_failed_step_with_the_final_line() {
    let decoy = Decoy::new();
    let repo_guard = tempfile::tempdir().expect("the probe repo temp folder is created");
    let repo = repo_guard.path().to_path_buf();
    fs::create_dir(repo.join("agents")).expect("the probe agents folder is created");
    fs::create_dir_all(repo.join("skills").join("moai"))
        .expect("the probe skills folder is created");
    let secret = repo.join("skills").join("moai").join("secret.md");
    fs::write(&secret, "unreadable\n").expect("the probe secret file is written");
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o000))
            .expect("the probe secret file is made unreadable");
    }
    let (_bin_guard, binary) = fake_binary("exit 0\n");
    let result = smoke(
        &[
            "install",
            "--bin",
            binary.to_str().unwrap(),
            "--repo",
            repo.to_str().unwrap(),
        ],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(fail_line(&out, "stage-package ", "unexpected"), "{out}");
    assert!(
        last_line(&result).starts_with("smoke: install fail steps=1 failed=stage-package "),
        "{out}"
    );
    assert!(
        !all_text(&result).contains("Traceback"),
        "an unexpected error is a failed step, never a panic trace:\n{}",
        all_text(&result)
    );
    let root = root_of(&result);
    assert!(!root.exists(), "the root is left behind: {out}");
    decoy.assert_untouched(&out);
}

// AC-2 (the Python IsolationTest): the caller's HOME and environment never reach a step.

#[test]
#[cfg(unix)]
fn ac2_a_step_gets_only_the_harness_path_and_its_own_tmpdir() {
    let decoy = Decoy::new();
    let marker_guard = tempfile::tempdir().expect("the caller PATH marker is created");
    let marker = fs::canonicalize(marker_guard.path()).expect("the marker path resolves");
    let caller_tmp_guard = tempfile::tempdir().expect("the caller TMPDIR marker is created");
    let caller_tmp = fs::canonicalize(caller_tmp_guard.path()).expect("the caller TMPDIR resolves");
    let log = marker.join("calls.log");
    let body = format!(
        "env >> \"{}\"\ncase \"$1\" in --version) echo \"moai-cli 0.0.0 (rust)\";; *) exit 9;; esac\n",
        log.display()
    );
    let (_bin_guard, binary) = fake_binary(&body);
    let caller_path = format!(
        "{}:{}",
        marker.display(),
        std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string())
    );
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[
            ("PATH", caller_path.as_str()),
            ("TMPDIR", caller_tmp.to_str().unwrap()),
        ],
    );
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        stdout_str(&result),
        stderr_str(&result)
    );
    let root = root_of(&result);
    let text = fs::read_to_string(&log).expect("the step env log is readable");
    let paths: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("PATH="))
        .map(|line| &line["PATH=".len()..])
        .collect();
    let tmps: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("TMPDIR="))
        .map(|line| &line["TMPDIR=".len()..])
        .collect();
    assert!(!paths.is_empty() && !tmps.is_empty(), "{text}");
    for value in &paths {
        assert_eq!(
            value,
            &format!("{}/fakebin:/usr/bin:/bin", root.display()),
            "{text}"
        );
    }
    for value in &tmps {
        assert_eq!(value, &format!("{}/tmp", root.display()), "{text}");
    }
    decoy.assert_untouched(&text);
}

#[test]
#[cfg(unix)]
fn ac2_an_install_inspection_that_names_a_state_root_outside_the_home_fails() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary(
        r#"case "$1" in
  --version) echo "moai-cli 0.0.0 (rust)";;
  install-inspect) echo '{"ok":true,"result":{"home_state_root":"/nonexistent-outside/.moai-cli"}}';;
esac
"#,
    );
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let out = stdout_str(&result);
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        out,
        stderr_str(&result)
    );
    assert!(
        fail_line(&out, "install-inspect ", "not inside the temporary HOME"),
        "{out}"
    );
    assert!(
        last_line(&result).contains("failed=install-inspect "),
        "{out}"
    );
}

#[test]
#[cfg(unix)]
fn ac2_no_step_sees_the_callers_home_or_environment() {
    let decoy = Decoy::new();
    let log_guard = tempfile::tempdir().expect("the step env log folder is created");
    let log = log_guard.path().join("calls.log");
    let body = format!(
        "{{ echo \"HOME=$HOME\"; echo \"PWD=$PWD\"; env; }} >> \"{}\"\ncase \"$1\" in --version) echo \"moai-cli 0.0.0 (rust)\";; *) exit 9;; esac\n",
        log.display()
    );
    let (_bin_guard, binary) = fake_binary(&body);
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[
            ("PROBE_CALLER_VALUE", "leak-me-1"),
            ("CLAUDE_CODE_SESSION_ID", "leak-me-2"),
        ],
    );
    assert_eq!(
        result.status.code(),
        Some(1),
        "{}{}",
        stdout_str(&result),
        stderr_str(&result)
    );
    let text = fs::read_to_string(&log).expect("the step env log is readable");
    assert!(!text.contains("leak-me-1"), "{text}");
    assert!(!text.contains("leak-me-2"), "{text}");
    assert!(!text.contains(&decoy.path), "{text}");
    let homes: Vec<String> = text
        .lines()
        .filter(|line| line.starts_with("HOME="))
        .map(|line| line["HOME=".len()..].to_string())
        .collect();
    assert!(!homes.is_empty(), "{text}");
    for home in &homes {
        let real = resolve_loose(Path::new(home));
        assert_ne!(real.display().to_string(), decoy.path, "{text}");
        assert_eq!(
            real.file_name(),
            Some(std::ffi::OsStr::new("home")),
            "{text}"
        );
    }
    decoy.assert_untouched(&text);
}

#[test]
fn ac2_a_temp_base_inside_the_callers_home_is_refused_before_anything_is_created() {
    let decoy = Decoy::new();
    let base = Path::new(&decoy.path).join("tmp");
    fs::create_dir(&base).expect("the inside-the-home base is created");
    let before = snapshot(Path::new(&decoy.path));
    let (_bin_guard, binary) = fake_binary("exit 0\n");
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[("TMPDIR", base.to_str().unwrap())],
    );
    assert_eq!(result.status.code(), Some(2), "{}", all_text(&result));
    assert!(
        all_text(&result).contains("real home"),
        "{}",
        all_text(&result)
    );
    assert_eq!(
        before,
        snapshot(Path::new(&decoy.path)),
        "something was created inside HOME\n{}",
        all_text(&result)
    );
    // the base being the home itself is refused the same way
    let same = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[("TMPDIR", decoy.home())],
    );
    assert_eq!(same.status.code(), Some(2), "{}", all_text(&same));
    assert!(all_text(&same).contains("real home"), "{}", all_text(&same));
    assert_eq!(
        before,
        snapshot(Path::new(&decoy.path)),
        "something was created inside HOME\n{}",
        all_text(&same)
    );
}

/// C-1012: a Windows runner's default temp folder lies inside the profile, which the harness
/// refuses as a base; there run.sh makes the job's own temp folder (RUNNER_TEMP) the base, even
/// when the shell exported a TMPDIR inside the home. The refusal itself stays: the same TMPDIR
/// without the Windows runner marker is refused (the test above).
#[test]
fn ac2_on_a_windows_runner_the_jobs_temp_folder_is_the_base() {
    let decoy = Decoy::new();
    let inside = Path::new(&decoy.path).join("tmp");
    fs::create_dir(&inside).expect("the inside-the-home TMPDIR is created");
    let before = snapshot(Path::new(&decoy.path));
    let runner = tempfile::tempdir().expect("the runner temp folder is created");
    let runner_path = fs::canonicalize(runner.path()).expect("the runner temp folder resolves");
    let (_bin_guard, binary) = fake_binary("exit 0\n");
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[
            ("RUNNER_OS", "Windows"),
            ("RUNNER_TEMP", runner_path.to_str().unwrap()),
            ("TMPDIR", inside.to_str().unwrap()),
        ],
    );
    // the stand-in binary fails a step (exit 1); a refused base would be exit 2
    assert_eq!(result.status.code(), Some(1), "{}", all_text(&result));
    let root = root_of(&result);
    assert!(
        root.starts_with(&runner_path),
        "the root {} is not under the runner temp folder {}\n{}",
        root.display(),
        runner_path.display(),
        all_text(&result)
    );
    assert_eq!(before, snapshot(Path::new(&decoy.path)), "HOME changed");
}

#[test]
fn ac2_there_is_no_option_that_points_a_step_at_a_home() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary("exit 0\n");
    let result = smoke(
        &[
            "install",
            "--bin",
            binary.to_str().unwrap(),
            "--home",
            decoy.home(),
        ],
        decoy.home(),
        &[],
    );
    assert_eq!(result.status.code(), Some(2), "{}", all_text(&result));
    decoy.assert_untouched(&all_text(&result));
}

// AC-4 (the Python UsageTest): usage errors exit 2; the temporary root goes away unless
// `--keep`; a locked folder and a signal do not keep it either.

#[test]
fn ac4_an_unknown_area_is_a_usage_error() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary("exit 0\n");
    let result = smoke(
        &["nope", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    assert_eq!(result.status.code(), Some(2), "{}", all_text(&result));
    assert!(
        all_text(&result).contains("unknown area"),
        "{}",
        all_text(&result)
    );
}

#[test]
fn ac4_a_missing_or_non_executable_binary_is_a_usage_error() {
    let decoy = Decoy::new();
    let missing = smoke(
        &["install", "--bin", "/no/such/moai-cli"],
        decoy.home(),
        &[],
    );
    assert_eq!(missing.status.code(), Some(2), "{}", all_text(&missing));
    assert!(
        all_text(&missing).contains("binary"),
        "{}",
        all_text(&missing)
    );
    let plain_guard = tempfile::tempdir().expect("the plain file temp folder is created");
    let plain = plain_guard.path().join("moai-cli");
    fs::write(&plain, "not executable\n").expect("the plain file is written");
    {
        let mut perms = fs::metadata(&plain)
            .expect("the plain file is stat-ed")
            .permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            perms.set_mode(0o644);
        }
        #[cfg(not(unix))]
        perms.set_readonly(true);
        fs::set_permissions(&plain, perms).expect("the plain file loses its exec permission");
    }
    let result = smoke(
        &["install", "--bin", plain.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    assert_eq!(result.status.code(), Some(2), "{}", all_text(&result));
    assert!(
        all_text(&result).contains("executable"),
        "{}",
        all_text(&result)
    );
}

#[test]
fn ac4_the_temporary_root_is_removed_and_kept_with_keep() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary("exit 3\n");
    let gone = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let root = root_of(&gone);
    assert!(!root.exists(), "{}", stdout_str(&gone));
    let kept = smoke(
        &["install", "--bin", binary.to_str().unwrap(), "--keep"],
        decoy.home(),
        &[],
    );
    let kept_root = root_of(&kept);
    let _cleanup = Cleanup(kept_root.clone());
    assert!(kept_root.is_dir(), "{}", stdout_str(&kept));
    assert!(kept_root.join("home").is_dir(), "{}", stdout_str(&kept));
    decoy.assert_untouched(&all_text(&gone));
}

/// The mode-000 folder is the Unix shape REQ-13's recovery covers; the harness's recovery is a
/// no-op on a platform without file modes, so this trigger does not exist there.
#[test]
#[cfg(unix)]
fn ac4_a_folder_a_step_locked_does_not_keep_the_root_alive() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary(
        r#"case "$1" in
  --version) mkdir "$TMPDIR/locked"; echo x > "$TMPDIR/locked/f"
    chmod 000 "$TMPDIR/locked"; echo "moai-cli 0.0.0 (rust)";;
  *) exit 9;;
esac
"#,
    );
    let result = smoke(
        &["install", "--bin", binary.to_str().unwrap()],
        decoy.home(),
        &[],
    );
    let root = root_of(&result);
    if root.exists() {
        make_removable(&root);
        let _ = fs::remove_dir_all(&root);
        panic!(
            "the root with a mode-000 folder was left behind:\n{}",
            stdout_str(&result)
        );
    }
    assert!(
        last_line(&result).contains("failed=install-inspect "),
        "{}",
        stdout_str(&result)
    );
}

/// The interrupted-run shape is the Unix SIGTERM disposition REQ-15 covers; the harness
/// installs its handler on Unix only, so a terminated run there cannot clean up.
#[test]
#[cfg(unix)]
fn ac4_a_terminated_run_removes_its_root_and_says_it_was_interrupted() {
    let decoy = Decoy::new();
    let (_bin_guard, binary) = fake_binary(
        r#"case "$1" in --version) exec sleep 60;; *) exit 9;; esac
"#,
    );
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string());
    let mut child = Command::new("bash")
        .arg(run_sh())
        .arg("install")
        .arg("--bin")
        .arg(binary.to_str().unwrap())
        .clean_env()
        .env("PATH", path)
        .env("HOME", decoy.home())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run.sh starts");
    let mut stdout = std::io::BufReader::new(child.stdout.take().expect("stdout is piped"));
    let start = read_line(&mut stdout);
    let root = root_of_line(&start);
    loop {
        let line = read_line(&mut stdout);
        if line.contains("stage-package") {
            break;
        }
    }
    // run.sh exec's the harness, so the child pid is the harness's own; SIGTERM it there.
    let signaled = unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
    assert_eq!(signaled, 0, "SIGTERM is delivered to the running harness");
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    break child.wait().expect("the killed child is reaped");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => panic!("waiting for the run failed: {e}"),
        }
    };
    let mut rest_out = String::new();
    let _ = stdout.read_to_string(&mut rest_out);
    let mut rest_err = Vec::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_end(&mut rest_err);
    }
    let rest = format!("{rest_out}{}", String::from_utf8_lossy(&rest_err));
    assert_eq!(status.code(), Some(1), "{rest}");
    let last = rest_out
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    assert!(last.contains("failed=interrupted"), "{rest}");
    assert!(
        !root.exists(),
        "the root is left behind after SIGTERM: {rest}"
    );
    decoy.assert_untouched(&rest);
}

/// One trace line, read promptly (the harness flushes each line; `readline` there).
#[cfg(unix)]
fn read_line(stdout: &mut impl BufRead) -> String {
    let mut line = String::new();
    let read = stdout
        .read_line(&mut line)
        .expect("the trace line is readable");
    assert!(read > 0, "the trace ended before its next line");
    line
}
