//! Smoke tests for the ported runner core (SPEC-20261210-rust-mutate): the
//! path layer, the snapshot/cleanliness contract, validation, the libtest
//! verdict parser, the run_target seams, and the REQ-3 group-only cleanup.
//! They run on macOS/POSIX hosts; the Windows-only pieces are exercised by
//! the release run (AC-4), exactly as the Python suite deferred them.

#![cfg(unix)]

use crate::runner;
use crate::runner::{Error, Root, SpawnOptions};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const OLD: &str = "pub fn answer() -> u32 { 41 }";
const NEW: &str = "pub fn answer() -> u32 { 42 }";

/// The canned stdout of the Python deadline fixture's helper child: one lib
/// compiler-artifact, one successful build-finished, one libtest summary.
const HELPER_OK_STDOUT: &str = concat!(
    r#"{"reason": "compiler-artifact", "package_id": "fixture 0.1.0", "#,
    r#""manifest_path": "Cargo.toml", "target": {"name": "fixture", "kind": ["lib"], "#,
    r#""crate_types": ["lib"]}, "profile": {"test": true}, "executable": "fixture", "#,
    r#""filenames": [], "fresh": false}"#,
    "\n",
    r#"{"reason": "build-finished", "success": true}"#,
    "\n",
    "test result: ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;\n",
);

fn test_env(home: &Path) -> runner::Env {
    let mut env = runner::Env::new();
    env.insert("HOME".into(), home.to_string_lossy().into_owned());
    env.insert("GIT_CONFIG_NOSYSTEM".into(), "1".into());
    env.insert("GIT_CONFIG_GLOBAL".into(), "/dev/null".into());
    env.insert("GIT_CONFIG_SYSTEM".into(), "/dev/null".into());
    env.insert("GIT_TERMINAL_PROMPT".into(), "0".into());
    if let Some(path) = std::env::var_os("PATH") {
        env.insert("PATH".into(), path.to_string_lossy().into_owned());
    }
    env
}

fn fixture_git(dir: &Path, args: &[&str]) {
    let mut cmd = std::process::Command::new(moai_cli::program::resolve("git"));
    cmd.args([
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ])
    .args(args)
    .current_dir(dir);
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    if let Some(path) = std::env::var_os("PATH") {
        cmd.env("PATH", path);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The minimal committed source repository `validate` and the snapshot
/// contract run against (MutationCLI.setUp's tracked files, nothing more).
struct Fixture {
    _dir: tempfile::TempDir,
    source: PathBuf,
    env: runner::Env,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    std::fs::create_dir_all(source.join("src")).unwrap();
    std::fs::write(
        source.join("src/lib.rs"),
        format!("{OLD}\npub fn other() -> u32 {{ 9 }}\n"),
    )
    .unwrap();
    std::fs::write(
        source.join("Cargo.toml"),
        "[package]\nname=\"fixture\"\nversion=\"0.1.0\"\nedition=\"2021\"\n",
    )
    .unwrap();
    std::fs::write(source.join("Cargo.lock"), "version = 3\n").unwrap();
    std::fs::write(source.join(".gitignore"), "/target/\n").unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let env = test_env(&home);
    fixture_git(&source, &["init", "-q"]);
    fixture_git(&source, &["add", "."]);
    fixture_git(&source, &["commit", "-qm", "fixture"]);
    Fixture {
        _dir: dir,
        source,
        env,
    }
}

fn mutation() -> Value {
    json!({"id": "answer", "file": "src/lib.rs", "old": OLD, "new": NEW,
           "targets": [{"kind": "lib"}]})
}

#[test]
fn digest_and_sha1_answer_the_blob_framing() {
    // Standard sha256 test vector for the Python `digest` helper.
    assert_eq!(
        runner::digest(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    // Standard sha1 vector ("abc").
    assert_eq!(
        runner::sha1_hex(b"abc"),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    // The blob framing matches git itself, the source of truth for oids.
    let dir = tempfile::tempdir().unwrap();
    let env = test_env(&dir.path().join("home"));
    std::fs::create_dir(dir.path().join("home")).unwrap();
    let mut cmd = std::process::Command::new(moai_cli::program::resolve("git"));
    cmd.args(["hash-object", "-t", "blob", "--stdin"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped());
    cmd.envs(&env);
    let mut child = cmd.spawn().unwrap();
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(b"abc\n").unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let expected = String::from_utf8_lossy(out.stdout.trim_ascii()).into_owned();
    assert_eq!(runner::sha1_hex(b"blob 4\0abc\n"), expected);
}

#[test]
fn index_entries_parse_stage_zero_and_refuse_the_rest() {
    let raw = b"H 100644 e69de29bb2d1d6434b8b29ae775ad8c2e48c5391 0\tsrc/lib.rs\0\
                H 100755 e69de29bb2d1d6434b8b29ae775ad8c2e48c5391 0\tbin.sh\0";
    let entries = runner::index_entries(raw).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries["src/lib.rs"].tag, "H");
    assert_eq!(entries["bin.sh"].mode, "100755");
    // A non-zero stage is refused with the Python wording.
    let staged = b"H 100644 e69de29bb2d1d6434b8b29ae775ad8c2e48c5391 1\tsrc/lib.rs\0";
    let err = runner::index_entries(staged).unwrap_err();
    assert_eq!(
        err.message(),
        "source index must contain only stage-zero entries"
    );
    // A duplicate path is refused the same way.
    let dup = b"H 100644 e69de29bb2d1d6434b8b29ae775ad8c2e48c5391 0\ta\0\
                H 100644 e69de29bb2d1d6434b8b29ae775ad8c2e48c5391 0\ta\0";
    assert_eq!(
        runner::index_entries(dup).unwrap_err().message(),
        "source index must contain only stage-zero entries"
    );
}

#[test]
fn relative_parts_keep_pure_posix_semantics() {
    assert_eq!(
        runner::relative_parts("src/lib.rs").unwrap(),
        vec!["src".to_string(), "lib.rs".to_string()]
    );
    for bad in [
        "",
        "/abs",
        "a/../b",
        "..",
        "a//b",
        "./x",
        "back\\slash",
        "nul\0x",
    ] {
        let err = runner::relative_parts(bad).unwrap_err();
        assert!(err.is_blocked(), "{bad:?}");
        assert_eq!(
            err.message(),
            "tracked path must be relative without traversal",
            "{bad:?}"
        );
    }
}

#[test]
fn read_regular_traverses_without_following_and_keeps_the_mode() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::Path(dir.path().to_path_buf());
    std::fs::create_dir(dir.path().join("real")).unwrap();
    std::fs::write(dir.path().join("real/file"), b"bytes\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            dir.path().join("real/file"),
            std::fs::Permissions::from_mode(0o640),
        )
        .unwrap();
    }
    let (data, mode) = runner::read_regular(&root, "real/file").unwrap();
    assert_eq!(data, b"bytes\n");
    assert_eq!(mode, 0o640);
    // A symlink leaf is refused without being followed.
    #[cfg(unix)]
    std::os::unix::fs::symlink("real/file", dir.path().join("leaf-link")).unwrap();
    let err = runner::read_regular(&root, "leaf-link").unwrap_err();
    assert!(
        !err.is_blocked(),
        "Python let the ELOOP OSError escape: {err:?}"
    );
    // A symlink parent is refused the same way.
    #[cfg(unix)]
    std::os::unix::fs::symlink("real", dir.path().join("dir-link")).unwrap();
    let err = runner::read_regular(&root, "dir-link/file").unwrap_err();
    assert!(!err.is_blocked(), "{err:?}");
    // Traversal in the parent is a Blocked refusal before any open.
    let err = runner::read_regular(&root, "../outside").unwrap_err();
    assert_eq!(
        err.message(),
        "tracked path must be relative without traversal"
    );
    // A FIFO leaf is opened (O_NONBLOCK) and then refused as non-regular.
    let fifo = dir.path().join("pipe");
    unsafe {
        let c = std::ffi::CString::new(fifo.to_string_lossy().as_bytes()).unwrap();
        assert_eq!(libc::mkfifo(c.as_ptr(), 0o644), 0);
    }
    let err = runner::read_regular(&root, "pipe").unwrap_err();
    assert_eq!(err.message(), "mutation path is not a regular file: pipe");
}

#[test]
fn read_tracked_entry_reports_the_leaf_kind() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::Path(dir.path().to_path_buf());
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("sub/file"), b"content").unwrap();
    std::os::unix::fs::symlink("sub/file", dir.path().join("link")).unwrap();
    match runner::read_tracked_entry(&root, "sub/file").unwrap() {
        runner::TrackedLeaf::File { mode, content } => {
            assert_eq!(mode, 0o644 & 0o7777);
            assert_eq!(content, b"content");
        }
        other => panic!("file came back as {other:?}"),
    }
    match runner::read_tracked_entry(&root, "link").unwrap() {
        runner::TrackedLeaf::Symlink { target } => assert_eq!(target, b"sub/file"),
        other => panic!("symlink came back as {other:?}"),
    }
    match runner::read_tracked_entry(&root, "sub").unwrap() {
        runner::TrackedLeaf::Directory { .. } => {}
        other => panic!("directory came back as {other:?}"),
    }
}

#[test]
fn git_failures_are_blocked_with_the_python_wording() {
    let dir = tempfile::tempdir().unwrap();
    let env = test_env(&dir.path().join("home"));
    std::fs::create_dir(dir.path().join("home")).unwrap();
    let out =
        runner::git_unchecked(&Root::Path(dir.path().to_path_buf()), &env, &["status"]).unwrap();
    assert_ne!(out.returncode, 0);
    let err = runner::git(&Root::Path(dir.path().to_path_buf()), &env, &["status"]).unwrap_err();
    assert!(err.is_blocked());
    assert!(
        err.message().starts_with("git status: "),
        "got {}",
        err.message()
    );
}

#[test]
fn source_snapshot_and_require_clean_source_enforce_the_baseline() {
    let f = fixture();
    let root = Root::Path(f.source.clone());
    let clean = runner::source_snapshot(&root, &f.env, &[]).unwrap();
    runner::require_clean_source(&clean).unwrap();

    // An untracked file is visible to the snapshot and refused by name class.
    std::fs::write(f.source.join("user-note"), "retain me").unwrap();
    let dirty = runner::source_snapshot(&root, &f.env, &[]).unwrap();
    runner::require_clean_source(&clean).unwrap(); // the earlier snapshot stays valid
    let err = runner::require_clean_source(&dirty).unwrap_err();
    assert_eq!(
        err.message(),
        "source index/worktree must be clean, including untracked files"
    );
    std::fs::remove_file(f.source.join("user-note")).unwrap();

    // A hidden assume-unchanged flag is refused even with a clean status.
    fixture_git(
        &f.source,
        &["update-index", "--assume-unchanged", "src/lib.rs"],
    );
    std::fs::write(f.source.join("src/lib.rs"), "hidden bytes\n").unwrap();
    let hidden = runner::source_snapshot(&root, &f.env, &[]).unwrap();
    let err = runner::require_clean_source(&hidden).unwrap_err();
    assert_eq!(
        err.message(),
        "source index has assume-unchanged/skip-worktree flags: src/lib.rs"
    );
}

#[test]
fn validate_accepts_the_contract_shape_and_builds_cargo_commands() {
    let f = fixture();
    let root = Root::Path(f.source.clone());
    let (prepared, timeout) = runner::validate(
        &json!({"schema_version": 1, "mutations": [mutation()]}),
        &root,
        &f.env,
    )
    .unwrap();
    assert_eq!(timeout, 300.0);
    assert_eq!(prepared.len(), 1);
    assert_eq!(
        String::from_utf8(prepared[0].replacement.clone()).unwrap(),
        format!("{NEW}\npub fn other() -> u32 {{ 9 }}\n")
    );
    let command = &prepared[0].commands[0];
    assert_eq!(
        &command[1..6],
        [
            "test",
            "--offline",
            "--locked",
            "--message-format=json",
            "--lib"
        ]
    );
    assert!(
        command[0].ends_with("cargo"),
        "resolved cargo: {}",
        command[0]
    );
    // A float timeout passes through, as Python's int-or-float accepted it.
    let (_, timeout) = runner::validate(
        &json!({"schema_version": 1, "timeout_seconds": 0.5, "mutations": [mutation()]}),
        &root,
        &f.env,
    )
    .unwrap();
    assert_eq!(timeout, 0.5);
}

#[test]
fn validate_refuses_the_python_refusal_set() {
    let f = fixture();
    let root = Root::Path(f.source.clone());
    let reject = |spec: Value, message: &str| {
        let err = runner::validate(&spec, &root, &f.env).unwrap_err();
        assert!(err.is_blocked(), "{message}: got {err:?}");
        assert_eq!(err.message(), message, "{message}");
    };
    let bad = |changes: Value| {
        let mut m = mutation();
        m.as_object_mut().unwrap().extend(
            changes
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone())),
        );
        json!({"schema_version": 1, "mutations": [m]})
    };
    reject(
        json!({"schema_version": 2, "mutations": [mutation()]}),
        "spec requires schema_version 1",
    );
    reject(
        json!({"schema_version": 1, "mutations": []}),
        "mutations must be a nonempty array",
    );
    reject(
        bad(json!({"id": ""})),
        "mutation ids must be nonempty and unique",
    );
    reject(
        json!({"schema_version": 1, "mutations": [mutation(), mutation()]}),
        "mutation ids must be nonempty and unique",
    );
    reject(
        bad(json!({"file": "../sentinel"})),
        "file must be a relative path without traversal",
    );
    reject(
        bad(json!({"file": "/etc/passwd"})),
        "file must be a relative path without traversal",
    );
    reject(
        bad(json!({"file": "missing.rs"})),
        "file must be a tracked regular file: missing.rs",
    );
    reject(
        bad(json!({"targets": []})),
        "targets must be a nonempty array",
    );
    reject(
        bad(json!({"targets": [{"kind": "all"}]})),
        "invalid target kind",
    );
    reject(
        bad(json!({"targets": [{"kind": "test"}]})),
        "target name must be a simple literal",
    );
    reject(
        bad(json!({"targets": [{"kind": "test", "name": "--all"}]})),
        "target name must be a simple literal",
    );
    reject(
        bad(json!({"targets": [{"kind": "lib", "name": "bad"}]})),
        "lib must not have a name",
    );
    reject(
        bad(json!({"targets": [{"kind": "bin", "name": "../bad"}]})),
        "target name must be a simple literal",
    );
    reject(
        bad(json!({"targets": [{"kind": "bench", "name": "*"}]})),
        "target name must be a simple literal",
    );
    reject(
        bad(json!({"targets": [{"kind": "lib", "filter": "--ignored"}]})),
        "filter must be nonempty and not an option",
    );
    reject(
        bad(json!({"targets": [{"kind": "lib", "filter": ""}]})),
        "filter must be nonempty and not an option",
    );
    reject(
        bad(json!({"old": ""})),
        "old/new must be distinct nonempty single lines",
    );
    reject(
        bad(json!({"new": OLD})),
        "old/new must be distinct nonempty single lines",
    );
    reject(
        bad(json!({"old": format!("{OLD}\nsecond")})),
        "old/new must be distinct nonempty single lines",
    );
    reject(
        bad(json!({"old": "// guard"})),
        "mutation must replace code, not comment/attribute lines",
    );
    reject(
        bad(json!({"old": "    /// docs"})),
        "mutation must replace code, not comment/attribute lines",
    );
    reject(
        bad(json!({"old": "absent"})),
        "old must occur uniquely as a complete line: src/lib.rs",
    );
    // Timeout variants.
    for timeout in [0, -1] {
        reject(
            json!({"schema_version": 1, "timeout_seconds": timeout, "mutations": [mutation()]}),
            "timeout_seconds must be positive and finite",
        );
    }
    reject(
        json!({"schema_version": 1, "timeout_seconds": "soon", "mutations": [mutation()]}),
        "timeout_seconds must be positive and finite",
    );
}

#[test]
fn validate_refuses_a_working_file_that_differs_from_head() {
    let f = fixture();
    let root = Root::Path(f.source.clone());
    std::fs::write(f.source.join("src/lib.rs"), "user edit\n").unwrap();
    let err = runner::validate(
        &json!({"schema_version": 1, "mutations": [mutation()]}),
        &root,
        &f.env,
    )
    .unwrap_err();
    assert_eq!(err.message(), "working file differs from HEAD: src/lib.rs");
}

/// One synthetic cargo row for the verdict parser, in the shape of the
/// Python fixture's FAKE_CARGO modes.
fn cargo_row(stdout: &str, exit: i64, kind: &str, name: Option<&str>) -> Value {
    let mut argv = vec![
        "cargo".to_string(),
        "test".to_string(),
        "--offline".to_string(),
        "--locked".to_string(),
        "--message-format=json".to_string(),
        format!("--{kind}"),
    ];
    if let Some(name) = name {
        argv.push(name.to_string());
    }
    json!({
        "argv": argv, "exit": exit, "stdout": stdout, "stderr": "",
        "passed": Value::Null, "failed": Value::Null, "status": "error",
        "build_success": Value::Null, "test_executed": false, "timed_out": false,
    })
}

fn artifact_line(kind: &str, name: &str) -> String {
    format!(
        r#"{{"reason": "compiler-artifact", "target": {{"name": "{name}", "kind": ["{kind}"]}}, "profile": {{"test": true}}, "executable": "fixture", "fresh": false}}"#
    )
}

#[test]
fn runtime_result_decides_status_from_real_counts_and_exit() {
    let base = || {
        format!(
            "{}\n{{\"reason\": \"build-finished\", \"success\": true}}\n",
            artifact_line("lib", "fixture")
        )
    };
    let summary = |s: &str| format!("{}test result: {s}\n", base());

    let mut row = cargo_row(
        &summary("ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;"),
        0,
        "lib",
        None,
    );
    runner::runtime_result(&mut row);
    assert_eq!(row["status"], "survived");
    assert_eq!(row["passed"], 2);
    assert_eq!(row["failed"], 0);
    assert_eq!(row["build_success"], true);
    assert_eq!(row["test_executed"], true);

    let mut row = cargo_row(
        &summary("FAILED. 1 passed; 1 failed; 0 ignored; 0 filtered out;"),
        101,
        "lib",
        None,
    );
    runner::runtime_result(&mut row);
    assert_eq!(row["status"], "FAILED");
    assert_eq!(
        (row["passed"].as_u64(), row["failed"].as_u64()),
        (Some(1), Some(1))
    );

    let mut row = cargo_row(
        &summary("ok. 0 passed; 0 failed; 0 ignored; 8 filtered out;"),
        0,
        "lib",
        None,
    );
    runner::runtime_result(&mut row);
    assert_eq!(row["status"], "not_run");
    assert_eq!(row["test_executed"], false);

    let mut row = cargo_row(
        &summary("FAILED. 0 passed; 1 failed; 0 ignored; 0 filtered out;"),
        101,
        "lib",
        None,
    );
    runner::runtime_result(&mut row);
    assert_eq!(row["status"], "not_run");

    // A failed build cannot be overridden by a later success marker.
    let failed_build = format!(
        "{}\n{{\"reason\": \"build-finished\", \"success\": false}}\n{{\"reason\": \"build-finished\", \"success\": true}}\n",
        artifact_line("lib", "fixture")
    );
    let mut row = cargo_row(&failed_build, 101, "lib", None);
    runner::runtime_result(&mut row);
    assert_eq!(row["status"], "error");
    assert_eq!(row["error"], "Cargo reported an unsuccessful build");
    assert_eq!(row["build_success"], false);

    // No build-finished marker at all.
    let mut row = cargo_row(
        &format!(
            "{}\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;\n",
            artifact_line("lib", "fixture")
        ),
        101,
        "lib",
        None,
    );
    runner::runtime_result(&mut row);
    assert_eq!(
        row["error"],
        "missing or invalid Cargo build-finished marker"
    );

    // A non-boolean success marker is malformed.
    let malformed = format!(
        "{}\n{{\"reason\": \"build-finished\"}}\n",
        artifact_line("lib", "fixture")
    );
    let mut row = cargo_row(&malformed, 101, "lib", None);
    runner::runtime_result(&mut row);
    assert_eq!(
        row["error"],
        "missing or invalid Cargo build-finished marker"
    );

    // No selected artifact.
    let mut row = cargo_row(
        &summary("ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;"),
        0,
        "lib",
        None,
    );
    row["stdout"] = json!(format!(
        "{{\"reason\": \"build-finished\", \"success\": true}}\n"
    ));
    runner::runtime_result(&mut row);
    assert_eq!(
        row["error"],
        "expected exactly one selected test compiler-artifact with executable"
    );

    // Wrong kind or non-test profile is not selected; a bin target needs its name.
    let bin_line = artifact_line("bin", "other");
    let bin_stdout = format!("{bin_line}\n{{\"reason\": \"build-finished\", \"success\": true}}\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;\n");
    let mut row = cargo_row(&bin_stdout, 0, "bin", Some("fixture"));
    runner::runtime_result(&mut row);
    assert_eq!(
        row["error"],
        "expected exactly one selected test compiler-artifact with executable"
    );

    let mut row = cargo_row(
        &summary("ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;"),
        101,
        "lib",
        None,
    );
    row["exit"] = json!(101);
    // Summary says ok but the exit disagrees.
    runner::runtime_result(&mut row);
    assert_eq!(row["error"], "libtest summary and target exit disagree");

    // Exit without any stdout summary after the build (artifact + build
    // marker, then nothing).
    let built = format!(
        "{}\n{{\"reason\": \"build-finished\", \"success\": true}}\n",
        artifact_line("lib", "fixture")
    );
    let mut row = cargo_row(&built, 0, "lib", None);
    runner::runtime_result(&mut row);
    assert_eq!(row["status"], "not_run");
    assert_eq!(row["passed"], Value::Null);
    let mut row = cargo_row(&built, 101, "lib", None);
    runner::runtime_result(&mut row);
    assert_eq!(
        row["error"],
        "target exited without a stdout libtest summary after the build"
    );

    // Selector and name contract.
    let mut row = cargo_row(
        &summary("ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;"),
        0,
        "lib",
        Some("x"),
    );
    row["argv"] = json!(["cargo", "test", "--lib", "--bin", "x"]);
    runner::runtime_result(&mut row);
    assert_eq!(
        row["error"],
        "target requires exactly one Cargo target selector"
    );

    let mut row = cargo_row(
        &summary("ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;"),
        0,
        "bin",
        None,
    );
    row["argv"] = json!(["cargo", "test", "--bin"]);
    runner::runtime_result(&mut row);
    assert_eq!(row["error"], "missing Cargo target name");
}

/// A child seam fake in the shape of the Python deadline tests' ProcessProxy:
/// it records the timeouts it was handed, answers the bounded communicate
/// from `bounded`, and the blocking drain from `blocking`. The call recorder
/// is shared, so the test sees the instance the runner actually talked to.
struct FakeChild {
    pid: u32,
    bounded: Result<(Vec<u8>, Vec<u8>), runner::CommunicateFailure>,
    blocking: (Vec<u8>, Vec<u8>),
    exit: Option<i32>,
    timeouts: Rc<RefCell<Vec<Option<f64>>>>,
}

type Calls = Rc<RefCell<Vec<Option<f64>>>>;

impl runner::SpawnedChild for FakeChild {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn pid(&self) -> u32 {
        self.pid
    }

    fn communicate(
        &mut self,
        timeout: Option<f64>,
    ) -> Result<(Vec<u8>, Vec<u8>), runner::CommunicateFailure> {
        self.timeouts.borrow_mut().push(timeout);
        match timeout {
            None => {
                self.exit = Some(0);
                Ok(self.blocking.clone())
            }
            Some(_) => match &self.bounded {
                Ok((stdout, stderr)) => {
                    self.exit = Some(0);
                    Ok((stdout.clone(), stderr.clone()))
                }
                Err(runner::CommunicateFailure::Timeout { stdout, stderr }) => {
                    Err(runner::CommunicateFailure::Timeout {
                        stdout: stdout.clone(),
                        stderr: stderr.clone(),
                    })
                }
                Err(runner::CommunicateFailure::Io(m)) => {
                    Err(runner::CommunicateFailure::Io(m.clone()))
                }
            },
        }
    }

    fn exit_code(&self) -> Option<i32> {
        self.exit
    }
}

/// A clock seam over a fixed sequence (Python's Clock object): the first
/// call answers the first value and the rest follow; a single value repeats.
fn clock_of(values: Vec<f64>) -> impl Fn() -> f64 {
    let seq = RefCell::new(values);
    move || {
        let mut values = seq.borrow_mut();
        if values.is_empty() {
            0.0
        } else if values.len() == 1 {
            values[0]
        } else {
            values.remove(0)
        }
    }
}

/// A fresh calls recorder plus a spawn seam handing the runner a fake that
/// shares it (Python's `spawn=self.spawn` with its ProcessProxy bookkeeping).
fn fake_spawn(
    bounded: Result<(Vec<u8>, Vec<u8>), runner::CommunicateFailure>,
    blocking: (Vec<u8>, Vec<u8>),
    calls: Calls,
) -> (
    Calls,
    impl FnMut(&SpawnOptions) -> Result<Box<dyn runner::SpawnedChild>, Error>,
) {
    let timeouts = calls.clone();
    let spawn = move |_options: &SpawnOptions| -> Result<Box<dyn runner::SpawnedChild>, Error> {
        Ok(Box::new(FakeChild {
            pid: 424242,
            bounded: bounded.clone(),
            blocking: blocking.clone(),
            exit: None,
            timeouts: timeouts.clone(),
        }))
    };
    (calls, spawn)
}

#[test]
fn run_target_reports_a_surviving_target_through_the_seams() {
    let stops: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
    let clock = clock_of(vec![100.0, 100.0]);
    let mut started = |_child: &mut dyn runner::SpawnedChild| {};
    let canned = (HELPER_OK_STDOUT.as_bytes().to_vec(), Vec::new());
    let (calls, mut spawn) = fake_spawn(
        Ok(canned.clone()),
        canned,
        Rc::new(RefCell::new(Vec::new())),
    );
    let stops_seam = stops.clone();
    let mut stop = move |_child: &mut dyn runner::SpawnedChild, force: bool| -> Result<(), Error> {
        stops_seam.borrow_mut().push(force);
        Ok(())
    };
    let (row, interrupted) = runner::run_target(
        &["cargo".to_string(), "test".to_string(), "--lib".to_string()],
        Path::new("/unused"),
        &runner::Env::new(),
        10.0,
        Some(&clock),
        Some(&mut started),
        Some(&mut spawn),
        Some(&mut stop),
    );
    assert!(!interrupted);
    assert_eq!(row["status"], "survived");
    assert_eq!(row["passed"], 2);
    assert_eq!(row["exit"], 0);
    assert_eq!(row["timed_out"], false);
    assert_eq!(row["quiescent"], true);
    assert_eq!(stops.borrow().as_slice(), [false]);
    // The child saw the remaining budget, never a blocking call.
    assert_eq!(calls.borrow().as_slice(), [Some(10.0)]);
}

#[test]
fn an_expired_deadline_stops_before_communicate_and_never_waits() {
    // Deadline 110, clock already at 120 when the remaining budget is asked:
    // the bounded communicate never runs, the stop is forced, and the drain
    // blocks with no budget (Python's ProcessProxy.calls assertion).
    let stops: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
    let clock = clock_of(vec![100.0, 120.0]);
    let mut started = |_child: &mut dyn runner::SpawnedChild| {};
    let (calls, mut spawn) = fake_spawn(
        Err(runner::CommunicateFailure::Timeout {
            stdout: b"partial\n".to_vec(),
            stderr: Vec::new(),
        }),
        (b"drained\n".to_vec(), Vec::new()),
        Rc::new(RefCell::new(Vec::new())),
    );
    let stops_seam = stops.clone();
    let mut stop = move |_child: &mut dyn runner::SpawnedChild, force: bool| -> Result<(), Error> {
        stops_seam.borrow_mut().push(force);
        Ok(())
    };
    let (row, _interrupted) = runner::run_target(
        &["cargo".to_string(), "test".to_string(), "--lib".to_string()],
        Path::new("/unused"),
        &runner::Env::new(),
        10.0,
        Some(&clock),
        Some(&mut started),
        Some(&mut spawn),
        Some(&mut stop),
    );
    assert_eq!(row["timed_out"], true);
    assert_eq!(row["status"], "error");
    assert_eq!(row["error"], "target timed out");
    assert_eq!(row["quiescent"], true);
    assert_eq!(stops.borrow().as_slice(), [true]);
    // The drain call arrived with no budget at all.
    assert_eq!(calls.borrow().as_slice(), [None]);
    assert_eq!(row["stdout"], "drained\n");
}

#[test]
fn a_cleanup_refusal_after_an_expired_deadline_is_fail_closed() {
    // The stop seam refuses: the error becomes the refusal text, quiescent is
    // false, and no communicate ran at all (Python's calls == []).
    let clock = clock_of(vec![100.0, 200.0]);
    let mut started = |_child: &mut dyn runner::SpawnedChild| {};
    let (calls, mut spawn) = fake_spawn(
        Err(runner::CommunicateFailure::Timeout {
            stdout: b"partial\n".to_vec(),
            stderr: Vec::new(),
        }),
        (b"drained\n".to_vec(), Vec::new()),
        Rc::new(RefCell::new(Vec::new())),
    );
    let mut stop = |_child: &mut dyn runner::SpawnedChild, _force: bool| -> Result<(), Error> {
        Err(Error::UnsafeProcess("controlled cleanup refusal".into()))
    };
    let (row, _interrupted) = runner::run_target(
        &["cargo".to_string(), "test".to_string(), "--lib".to_string()],
        Path::new("/unused"),
        &runner::Env::new(),
        10.0,
        Some(&clock),
        Some(&mut started),
        Some(&mut spawn),
        Some(&mut stop),
    );
    assert_eq!(row["timed_out"], true);
    assert_eq!(row["status"], "error");
    assert_eq!(row["error"], "controlled cleanup refusal");
    assert_eq!(row["quiescent"], false);
    assert_eq!(calls.borrow().as_slice(), [] as [Option<f64>; 0]);
}

#[test]
fn a_failing_spawn_is_not_a_timeout_and_never_reaches_the_stop() {
    let stops: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
    let mut spawn = |_options: &SpawnOptions| -> Result<Box<dyn runner::SpawnedChild>, Error> {
        Err(Error::Io("controlled creation failure".into()))
    };
    let stops_seam = stops.clone();
    let mut stop = move |_child: &mut dyn runner::SpawnedChild, force: bool| -> Result<(), Error> {
        stops_seam.borrow_mut().push(force);
        Ok(())
    };
    let (row, _interrupted) = runner::run_target(
        &["cargo".to_string(), "test".to_string(), "--lib".to_string()],
        Path::new("/unused"),
        &runner::Env::new(),
        10.0,
        None,
        None,
        Some(&mut spawn),
        Some(&mut stop),
    );
    assert_eq!(row["timed_out"], false);
    assert_eq!(row["status"], "error");
    assert_eq!(row["error"], "controlled creation failure");
    assert_eq!(row["exit"], Value::Null);
    assert!(row.get("quiescent").is_none(), "no stop ran: {row}");
    assert!(stops.borrow().is_empty());
}

#[test]
fn run_cli_reports_the_argparse_contract() {
    let (report, code) = runner::run_cli(&[]);
    assert_eq!(code, 1);
    assert_eq!(report["status"], "blocked");
    assert_eq!(
        report["errors"][0],
        "the following arguments are required: --spec"
    );
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["mutations"], json!([]));

    let (report, code) = runner::run_cli(&["--spec".to_string()]);
    assert_eq!(code, 1);
    assert_eq!(report["status"], "blocked");
    assert_eq!(
        report["errors"][0],
        "argument --spec: expected one argument"
    );

    let (report, code) =
        runner::run_cli(&["--spec".to_string(), "x".to_string(), "--bogus".to_string()]);
    assert_eq!(code, 1);
    assert_eq!(report["status"], "blocked");
    assert_eq!(report["errors"][0], "unrecognized arguments: --bogus");
}

/// REQ-3 smoke: the runner's cleanup kills only its own process group — the
/// target child and its descendant die, a bystander group survives.
#[test]
fn cleanup_kills_only_the_runners_own_group() {
    use std::os::unix::process::CommandExt;
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("grandchild");
    let env = test_env(&dir.path().join("home"));
    std::fs::create_dir(dir.path().join("home")).unwrap();

    // A bystander in its own group, asleep for the test's duration.
    let mut bystander_cmd = std::process::Command::new("/bin/sleep");
    bystander_cmd.arg("30").process_group(0);
    let mut bystander = bystander_cmd.spawn().unwrap();

    // The target child leads its own group and holds a grandchild asleep in
    // the same group; it records the grandchild's pid in a file first, so the
    // test knows the tree exists before any cleanup runs.
    // The leader ignores SIGTERM, so the cleanup must reach its KILL phase
    // exactly as Python's TERM-then-KILL group stop does; the assert below
    // then observes the Python-observable KILL death (exit -9).
    let script = format!(
        "trap '' TERM; sleep 60 & echo $! > {}; wait",
        pid_file.to_string_lossy()
    );
    let mut boxed = runner::default_spawn(&SpawnOptions {
        argv: vec!["/bin/sh".into(), "-c".into(), script],
        cwd: dir.path().to_path_buf(),
        env: env.clone(),
        new_session: true,
        creation_flags: 0,
        stdin_piped: false,
    })
    .unwrap();

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let grandchild: u32 = loop {
        if let Ok(text) = std::fs::read_to_string(&pid_file) {
            if let Ok(pid) = text.trim().parse::<u32>() {
                break pid;
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "grandchild pid never appeared"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    };

    runner::quiesce(boxed.as_mut(), false).unwrap();
    // Python's POSIX quiesce leaves the reaping to communicate.
    let (out, _) = boxed.communicate(None).unwrap();
    assert_eq!(boxed.exit_code(), Some(-9), "the leader died by SIGKILL");
    let _ = out;

    // The whole group is gone: leader and grandchild.
    let gone = loop {
        let rc = unsafe { libc::kill(grandchild as libc::pid_t, 0) };
        if rc == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
            break true;
        }
        if std::time::Instant::now() > deadline + std::time::Duration::from_secs(2) {
            break false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(gone, "grandchild {grandchild} of the target group survived");

    // The bystander's group was never touched.
    let rc = unsafe { libc::kill(bystander.id() as libc::pid_t, 0) };
    assert_eq!(rc, 0, "the bystander group must survive the cleanup");
    unsafe {
        libc::kill(bystander.id() as libc::pid_t, libc::SIGKILL);
    }
    let _ = bystander.wait();
}

#[test]
fn a_real_child_reports_its_libtest_shape_through_run_target() {
    // The real spawn/clock/stop seams end to end on this host, with a helper
    // that prints one artifact, one build marker, one FAILED summary and
    // exits like a killed mutant.
    let dir = tempfile::tempdir().unwrap();
    let env = test_env(&dir.path().join("home"));
    std::fs::create_dir(dir.path().join("home")).unwrap();
    let helper = dir.path().join("fake-cargo");
    std::fs::write(
        &helper,
        format!(
            "#!/bin/sh\ncat <<'EOF'\n{}\nEOF\nexit 101\n",
            HELPER_OK_STDOUT
                .replacen("ok. 2 passed", "FAILED. 1 passed", 1)
                .replacen("0 failed;", "1 failed;", 1)
                .trim_end_matches('\n')
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let argv = vec![helper.to_string_lossy().into_owned(), "--lib".to_string()];
    let (row, interrupted) =
        runner::run_target(&argv, dir.path(), &env, 30.0, None, None, None, None);
    assert!(!interrupted);
    assert_eq!(row["status"], "FAILED", "row: {row}");
    assert_eq!(
        (row["passed"].as_u64(), row["failed"].as_u64()),
        (Some(1), Some(1)),
        "row: {row}"
    );
    assert_eq!(row["exit"], 101, "row: {row}");
    assert_eq!(row["build_success"], true, "row: {row}");
    assert_eq!(row["test_executed"], true, "row: {row}");
    assert_eq!(row["quiescent"], true, "row: {row}");
}
