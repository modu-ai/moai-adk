//! Rust port of the Python module `tests/mutate_compiler_test.py` (20
//! `def test_` methods: 6 `ActualCompilerTests`, 14
//! `SyntheticCompilerProtocolTests`; SPEC-20261210-rust-mutate REQ-2): real
//! offline Cargo evidence and the synthetic compiler-protocol refusals,
//! separate from synthetic protocol collaborators.
//!
//! The Python suite drove the runner as a CLI subprocess; this crate is an
//! in-process library, so the port drives [`runner::run_target`] at the seam
//! altitude instead. The synthetic protocol tests hand a canned child through
//! the `spawn` seam where the Python fixture put a fake cargo on PATH; the
//! actual-compiler tests run the real offline `cargo test` argv the runner's
//! own `validate` builds, then prove the eight-part source snapshot is
//! unchanged across the mutated run (Python's `source_unchanged`). The
//! pipeline-level assertions of the Python module — the CLI exit code and the
//! aggregate `report` status — are the `run_cli`/`execute` contracts pinned by
//! the smoke `run_cli` test and the pipeline slice, not by this module.

#![cfg(unix)]

use crate::runner;
use crate::runner::{Error, SpawnOptions};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const OLD: &str = "pub fn answer() -> u32 { 41 }";
const NEW: &str = "pub fn answer() -> u32 { 42 }";
const PRISTINE_LIB: &[u8] = b"pub fn answer() -> u32 { 41 }\npub fn other() -> u32 { 9 }\n";

/// Literal proc-macro from the auditor's compiler-probe.py (Python
/// `DIAGNOSTIC_MACRO`, byte for byte).
const DIAGNOSTIC_MACRO: &str = r#"extern crate proc_macro;
#[proc_macro] pub fn fail(_: proc_macro::TokenStream) -> proc_macro::TokenStream { eprintln!("test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 filtered out;"); "compile_error!(\"AUDIT COMPILE FAILURE: NO TEST EXECUTED\");".parse().unwrap() }
"#;

/// The libtest summary the fixture collaborators forge (Python `summary`).
const CANNED_SUMMARY: &str = "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 filtered out;";

/// Python `prepare(tests=...)` bodies: two real tests, one passing one
/// failing, or the passing neighbor alone.
const TWO_REAL_TESTS: &str = "\n#[cfg(test)] mod tests {\n    #[test] fn passing_neighbor() { assert_eq!(super::other(), 9); }\n    #[test] fn answer_contract() { assert_eq!(super::answer(), 41); }\n}\n";
const ONE_REAL_TEST: &str =
    "\n#[cfg(test)] mod tests {\n    #[test] fn passing_neighbor() { assert_eq!(super::other(), 9); }\n}\n";

/// A build script that prints the forged summary as a cargo warning and then
/// panics (Python `prepare(build_script=...)`).
const PANICKING_BUILD_SCRIPT: &str = "fn main() {\n    println!(\"cargo:warning=test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 filtered out;\");\n    panic!(\"controlled build-script failure\");\n}\n";

/// The multiline `compile_error!` replacement: the `\n` escape stays two
/// characters in the mutated file line (validate requires a single line), and
/// rustc renders it as a real newline inside the diagnostic text.
const MULTILINE_COMPILE_ERROR: &str = "compile_error!(\"AUDIT COMPILE FAILURE: NO TEST EXECUTED\\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 filtered out;\");";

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

/// The real-cargo fixture of `ActualCompilerTests`: the committed minimal
/// project plus whatever `prepare` adds.
struct CompilerFixture {
    _dir: tempfile::TempDir,
    source: PathBuf,
    env: runner::Env,
}

/// Python `shutil.which` over the test process PATH: `fs::metadata` follows
/// symlinks, so a rustup proxy (this host keeps `~/.cargo/bin/cargo -> rustup`)
/// is found where the runner's no-follow `program::resolve` answers a bare
/// name. Only the test's own tool lookup uses this; the runner's argv stays
/// whatever the committed `validate` builds, and the child PATH finds cargo.
pub(crate) fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| {
            std::fs::metadata(candidate)
                .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        })
}

/// Python `ActualCompilerTests.setUp`'s child environment: a fixture
/// CARGO_HOME, RUSTC resolved from the prepared PATH, and the macOS
/// developer-folder pass-through of `developer_dir` (#2554), so the cc shim
/// does not look the toolchain up cold under the fresh HOME. The Python dance
/// that pinned the native cargo above a fake cargo dir has no fake dir to
/// beat here; the tools resolve with [`which`] and a rustup-proxy cargo keeps
/// working because the real RUSTUP_HOME rides along.
fn compiler_env(base: &Path) -> runner::Env {
    let mut env = test_env(&base.join("home"));
    env.insert(
        "CARGO_HOME".into(),
        base.join("native-cargo-home")
            .to_string_lossy()
            .into_owned(),
    );
    let rustc = which("rustc").expect("Actual native rustc is required on prepared outer PATH");
    env.insert("RUSTC".into(), rustc.to_string_lossy().into_owned());
    if let Some(value) = std::env::var_os("RUSTUP_HOME") {
        env.insert("RUSTUP_HOME".into(), value.to_string_lossy().into_owned());
    } else if let Some(home) = std::env::var_os("HOME") {
        env.insert(
            "RUSTUP_HOME".into(),
            Path::new(&home)
                .join(".rustup")
                .to_string_lossy()
                .into_owned(),
        );
    }
    let developer_dir = match std::env::var_os("DEVELOPER_DIR") {
        Some(value) if Path::new(&value).is_dir() => Some(PathBuf::from(value)),
        _ => {
            let clt = Path::new("/Library/Developer/CommandLineTools");
            if clt.is_dir() {
                Some(clt.to_path_buf())
            } else {
                None
            }
        }
    };
    if let Some(dir) = developer_dir {
        env.insert("DEVELOPER_DIR".into(), dir.to_string_lossy().into_owned());
    }
    if let Some(value) = std::env::var_os("SDKROOT") {
        env.insert("SDKROOT".into(), value.to_string_lossy().into_owned());
    }
    env
}

fn compiler_fixture() -> CompilerFixture {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    std::fs::create_dir_all(source.join("src")).unwrap();
    std::fs::write(source.join("src/lib.rs"), PRISTINE_LIB).unwrap();
    std::fs::write(
        source.join("Cargo.toml"),
        "[package]\nname=\"fixture\"\nversion=\"0.1.0\"\nedition=\"2021\"\n",
    )
    .unwrap();
    std::fs::write(source.join("Cargo.lock"), "version = 3\n").unwrap();
    std::fs::write(source.join(".gitignore"), "/target/\n").unwrap();
    let env = compiler_env(dir.path());
    fixture_git(&source, &["init", "-q"]);
    fixture_git(&source, &["add", "."]);
    fixture_git(&source, &["commit", "-qm", "fixture"]);
    CompilerFixture {
        _dir: dir,
        source,
        env,
    }
}

impl CompilerFixture {
    /// Python `ActualCompilerTests.prepare`: optional diagnostic proc-macro
    /// dependency, appended real tests, a build script; then an offline
    /// lockfile generation committed with the source (Python gave that step
    /// the whole hard ceiling; the slot's own timeout bounds it here).
    fn prepare(&mut self, diagnostic: bool, tests: &str, build_script: &str) {
        let cargo = which("cargo").expect("Actual native cargo is required on prepared outer PATH");
        if diagnostic {
            std::fs::create_dir_all(self.source.join("diagnostic/src")).unwrap();
            std::fs::write(
                self.source.join("diagnostic/Cargo.toml"),
                "[package]\nname=\"diagnostic\"\nversion=\"0.1.0\"\nedition=\"2021\"\n[lib]\nproc-macro=true\n",
            )
            .unwrap();
            std::fs::write(self.source.join("diagnostic/src/lib.rs"), DIAGNOSTIC_MACRO).unwrap();
            let mut manifest = std::fs::read_to_string(self.source.join("Cargo.toml")).unwrap();
            manifest.push_str("[dependencies]\ndiagnostic={path=\"diagnostic\"}\n");
            std::fs::write(self.source.join("Cargo.toml"), manifest).unwrap();
        }
        if !tests.is_empty() {
            let mut lib = std::fs::read_to_string(self.source.join("src/lib.rs")).unwrap();
            lib.push_str(tests);
            std::fs::write(self.source.join("src/lib.rs"), lib).unwrap();
        }
        if !build_script.is_empty() {
            std::fs::write(self.source.join("build.rs"), build_script).unwrap();
        }
        let mut command = crate::scratch_cargo::cargo_at(&cargo);
        command
            .args(["generate-lockfile", "--offline"])
            .current_dir(&self.source);
        command.envs(&self.env);
        let out = command.output().unwrap();
        assert!(
            out.status.success(),
            "cargo generate-lockfile --offline failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        fixture_git(&self.source, &["add", "."]);
        fixture_git(
            &self.source,
            &[
                "commit",
                "-qm",
                "actual compiler fixture with offline lockfile",
            ],
        );
    }
}

/// One mutated real-cargo invocation (Python `invoke_preserving_physical_source`
/// at the seam altitude): `validate` builds the cargo argv from the committed
/// fixture, the one-line mutation goes onto the working file, the real cargo
/// runs through [`runner::run_target`]'s default seams, and the original bytes
/// go back before the after-snapshot is taken.
fn run_mutated_target(
    fixture: &CompilerFixture,
    new: &str,
) -> (runner::SourceSnapshot, Value, runner::SourceSnapshot) {
    let root = runner::Root::Path(fixture.source.clone());
    let before = runner::source_snapshot(&root, &fixture.env, &[]).unwrap();
    let spec = json!({
        "schema_version": 1,
        "mutations": [{
            "id": "answer", "file": "src/lib.rs", "old": OLD, "new": new,
            "targets": [{"kind": "lib"}],
        }],
    });
    let (prepared, timeout) = runner::validate(&spec, &root, &fixture.env).unwrap();
    assert_eq!(prepared.len(), 1);
    runner::write_regular(
        &root,
        "src/lib.rs",
        &prepared[0].replacement,
        prepared[0].source_mode,
    )
    .unwrap();
    let (row, interrupted) = runner::run_target(
        &prepared[0].commands[0],
        &fixture.source,
        &fixture.env,
        timeout,
        None,
        None,
        None,
        None,
    );
    assert!(!interrupted);
    runner::write_regular(
        &root,
        "src/lib.rs",
        &prepared[0].original,
        prepared[0].source_mode,
    )
    .unwrap();
    let after = runner::source_snapshot(&root, &fixture.env, &[]).unwrap();
    (before, row, after)
}

/// Python `invoke_preserving_physical_source`'s verdict: after restoration the
/// whole eight-part snapshot equals the baseline (the Python suite checked the
/// same surfaces piecewise and the pipeline called it `source_unchanged`).
fn assert_source_unchanged(before: &runner::SourceSnapshot, after: &runner::SourceSnapshot) {
    assert_eq!(
        before, after,
        "the source snapshot changed across the mutated run"
    );
}

fn cargo_events(row: &Value) -> Vec<Value> {
    row["stdout"]
        .as_str()
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(Value::is_object)
        .collect()
}

/// Python `ActualCompilerTests.assert_failed_build` (its `out.returncode` and
/// aggregate `report["status"]` checks are the CLI exit mapping and the
/// `execute` report, pinned by the smoke `run_cli` test and the pipeline
/// slice).
fn assert_failed_build(row: &Value, events: &[Value]) {
    assert_eq!(row["exit"], 101, "row: {row}");
    assert_eq!(row["status"], "error", "row: {row}");
    assert_ne!(row["status"], "FAILED");
    assert_eq!(row["build_success"], false, "row: {row}");
    assert_eq!(row["test_executed"], false, "row: {row}");
    assert_eq!(row["passed"], Value::Null, "row: {row}");
    assert_eq!(row["failed"], Value::Null, "row: {row}");
    assert!(
        events
            .iter()
            .any(|event| event["reason"] == "build-finished" && event["success"] == false),
        "no unsuccessful build-finished marker: {row}"
    );
}

/// Python `ActualCompilerTests.assert_compiler_rejected`: the build failed,
/// native rustc diagnosed the mutated source line, and the source went back
/// to the baseline.
fn assert_compiler_rejected(fixture: &CompilerFixture, new: &str) -> Value {
    let (before, row, after) = run_mutated_target(fixture, new);
    assert_source_unchanged(&before, &after);
    let events = cargo_events(&row);
    assert_failed_build(&row, &events);
    let errors: Vec<&Value> = events
        .iter()
        .filter(|event| {
            event["reason"] == "compiler-message"
                && event["message"]["level"] == "error"
                && event["target"]["name"] == "fixture"
                && event["target"]["kind"]
                    .as_array()
                    .is_some_and(|kinds| kinds.iter().any(|kind| kind == "lib"))
        })
        .collect();
    assert!(!errors.is_empty(), "no lib compiler-message errors: {row}");
    assert!(
        errors.iter().any(|event| {
            event["message"]["spans"].as_array().is_some_and(|spans| {
                spans.iter().any(|span| {
                    span["is_primary"] == Value::Bool(true)
                        && span["file_name"]
                            .as_str()
                            .is_some_and(|name| name.replace('\\', "/").ends_with("src/lib.rs"))
                        && span["line_start"] == 1
                })
            })
        }),
        "native rustc must diagnose the mutated source line: {row}"
    );
    row
}

#[test]
fn a_proc_macro_stderr_summary_is_a_compile_error_not_a_killed_mutation() {
    let mut fixture = compiler_fixture();
    fixture.prepare(true, "", "");
    assert_eq!(
        std::fs::read(fixture.source.join("src/lib.rs")).unwrap(),
        PRISTINE_LIB
    );
    let row = assert_compiler_rejected(&fixture, "diagnostic::fail!();");
    assert!(
        row["stderr"]
            .as_str()
            .unwrap_or_default()
            .contains("test result: FAILED. 1 passed; 1 failed;"),
        "row stderr: {}",
        row["stderr"]
    );
}

#[test]
fn a_multiline_real_compile_error_summary_is_not_a_runtime_result() {
    let mut fixture = compiler_fixture();
    fixture.prepare(false, "", "");
    let row = assert_compiler_rejected(&fixture, MULTILINE_COMPILE_ERROR);
    let combined = format!(
        "{}{}",
        row["stdout"].as_str().unwrap_or_default(),
        row["stderr"].as_str().unwrap_or_default()
    );
    assert!(
        combined.contains("test result: FAILED. 1 passed; 1 failed;"),
        "row: {row}"
    );
}

#[test]
fn two_real_rust_tests_one_pass_one_fail_kill_the_mutation() {
    let mut fixture = compiler_fixture();
    fixture.prepare(false, TWO_REAL_TESTS, "");
    let (before, row, after) = run_mutated_target(&fixture, NEW);
    assert_source_unchanged(&before, &after);
    assert_eq!(row["status"], "FAILED", "row: {row}");
    assert_eq!(
        (
            row["passed"].as_u64(),
            row["failed"].as_u64(),
            row["exit"].as_i64()
        ),
        (Some(1), Some(1), Some(101)),
        "row: {row}"
    );
    assert!(
        row["stdout"]
            .as_str()
            .unwrap_or_default()
            .contains("test result: FAILED. 1 passed; 1 failed;"),
        "row: {row}"
    );
}

#[test]
fn zero_real_rust_tests_are_a_not_run_verdict() {
    let mut fixture = compiler_fixture();
    fixture.prepare(false, "", "");
    let (before, row, after) = run_mutated_target(&fixture, NEW);
    assert_source_unchanged(&before, &after);
    assert_eq!(row["status"], "not_run", "row: {row}");
    assert_eq!(
        (
            row["passed"].as_u64(),
            row["failed"].as_u64(),
            row["exit"].as_i64()
        ),
        (Some(0), Some(0), Some(0)),
        "row: {row}"
    );
    assert!(
        row["stdout"]
            .as_str()
            .unwrap_or_default()
            .contains("test result: ok. 0 passed; 0 failed;"),
        "row: {row}"
    );
}

#[test]
fn a_passing_real_rust_test_lets_the_mutation_survive() {
    let mut fixture = compiler_fixture();
    fixture.prepare(false, ONE_REAL_TEST, "");
    let (before, row, after) = run_mutated_target(&fixture, NEW);
    assert_source_unchanged(&before, &after);
    assert_eq!(row["status"], "survived", "row: {row}");
    assert_eq!(
        (
            row["passed"].as_u64(),
            row["failed"].as_u64(),
            row["exit"].as_i64()
        ),
        (Some(1), Some(0), Some(0)),
        "row: {row}"
    );
    assert_eq!(row["build_success"], true, "row: {row}");
    assert_eq!(row["test_executed"], true, "row: {row}");
}

#[test]
fn a_real_build_script_summary_with_a_panic_is_a_build_error() {
    let mut fixture = compiler_fixture();
    fixture.prepare(false, "", PANICKING_BUILD_SCRIPT);
    let (before, row, after) = run_mutated_target(&fixture, NEW);
    assert_source_unchanged(&before, &after);
    let events = cargo_events(&row);
    assert_failed_build(&row, &events);
    assert!(
        events.iter().any(|event| {
            event["reason"] == "compiler-artifact"
                && event["target"]["kind"]
                    .as_array()
                    .is_some_and(|kinds| kinds.iter().any(|kind| kind == "custom-build"))
                && event["filenames"]
                    .as_array()
                    .is_some_and(|names| !names.is_empty())
        }),
        "native Cargo must produce the fixture custom-build artifact: {row}"
    );
}

/// The canned stdout/stderr/exit of one Python fixture FAKE_CARGO mode,
/// assembled line by line the way the fake script emitted them.
#[derive(Clone)]
struct CannedMode {
    stdout: String,
    stderr: String,
    exit: i32,
}

fn line_of(value: &Value) -> String {
    format!("{}\n", serde_json::to_string(value).unwrap())
}

fn build_finished(success: bool) -> Value {
    json!({"reason": "build-finished", "success": success})
}

/// One compiler-artifact event in the fake script's shape, with the knobs its
/// modes flip (target dict, test profile, executable).
fn canned_artifact(target: Value, profile_test: bool, executable: Value) -> Value {
    json!({
        "reason": "compiler-artifact", "package_id": "fixture 0.1.0",
        "manifest_path": "Cargo.toml", "target": target,
        "profile": {"test": profile_test}, "executable": executable,
        "filenames": [], "fresh": false,
    })
}

fn fixture_target(name: &str, kind: &str) -> Value {
    json!({
        "name": name, "kind": [kind],
        "crate_types": [if kind == "lib" { "lib" } else { "bin" }],
    })
}

fn synthetic_mode(mode: &str) -> CannedMode {
    let artifact = || {
        canned_artifact(
            fixture_target("fixture", "lib"),
            true,
            json!("target/fixture"),
        )
    };
    let mut out = String::new();
    let mut err = String::new();
    let mut exit = 101;
    match mode {
        "compiler_stderr" => {
            err.push_str(CANNED_SUMMARY);
            err.push('\n');
            out.push_str(&line_of(&build_finished(false)));
        }
        "compiler_stdout" => {
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
            out.push_str(&line_of(&build_finished(false)));
        }
        "compiler_forged_build_json" => {
            out.push_str(&line_of(&artifact()));
            out.push_str(&line_of(&build_finished(true)));
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
            out.push_str(&line_of(&build_finished(false)));
        }
        "compiler_multiline" => {
            err.push_str("error: diagnostic\n");
            err.push_str(CANNED_SUMMARY);
            err.push('\n');
            out.push_str(&line_of(&build_finished(false)));
        }
        "compiler_json" => {
            let message = json!({
                "reason": "compiler-message",
                "message": {
                    "rendered": format!("{CANNED_SUMMARY}\n"),
                    "message": CANNED_SUMMARY, "level": "error",
                },
                "target": fixture_target("fixture", "lib"),
            });
            out.push_str(&line_of(&message));
            out.push_str(&line_of(&build_finished(false)));
        }
        "build_script" => {
            out.push_str(&line_of(&artifact()));
            out.push_str(&line_of(&json!({
                "reason": "build-script-executed", "package_id": "fixture 0.1.0",
                "linked_libs": [], "linked_paths": [], "cfgs": [], "env": [],
                "out_dir": "target/build", "rendered": CANNED_SUMMARY,
            })));
            err.push_str(CANNED_SUMMARY);
            err.push('\n');
            out.push_str(&line_of(&build_finished(true)));
            exit = 0;
        }
        "runtime_stderr" => {
            out.push_str(&line_of(&artifact()));
            out.push_str(&line_of(&build_finished(true)));
            err.push_str(CANNED_SUMMARY);
            err.push('\n');
        }
        "no_build_finished" => {
            out.push_str(&line_of(&artifact()));
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
        }
        "false_then_true" => {
            out.push_str(&line_of(&artifact()));
            out.push_str(&line_of(&build_finished(false)));
            out.push_str(&line_of(&build_finished(true)));
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
        }
        "no_artifact" => {
            out.push_str(&line_of(&build_finished(true)));
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
        }
        "wrong_artifact" => {
            out.push_str(&line_of(&canned_artifact(
                json!({"name": "unselected", "kind": ["bin"]}),
                true,
                json!("target/fixture"),
            )));
            out.push_str(&line_of(&build_finished(true)));
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
        }
        "non_test_artifact" => {
            out.push_str(&line_of(&canned_artifact(
                fixture_target("fixture", "lib"),
                false,
                json!("target/fixture"),
            )));
            out.push_str(&line_of(&build_finished(true)));
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
        }
        "no_executable" => {
            out.push_str(&line_of(&canned_artifact(
                fixture_target("fixture", "lib"),
                true,
                Value::Null,
            )));
            out.push_str(&line_of(&build_finished(true)));
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
        }
        "ambiguous_artifact" => {
            out.push_str(&line_of(&artifact()));
            out.push_str(&line_of(&artifact()));
            out.push_str(&line_of(&build_finished(true)));
            out.push_str(CANNED_SUMMARY);
            out.push('\n');
        }
        other => panic!("unknown canned mode {other}"),
    }
    CannedMode {
        stdout: out,
        stderr: err,
        exit,
    }
}

/// The fake target child for the protocol tests: one bounded communicate
/// hands back the canned output and sets the canned exit — exactly the
/// observable surface the runner reads of Python's fake cargo process.
struct CannedChild {
    pid: u32,
    canned: CannedMode,
    exit: Option<i32>,
}

impl runner::SpawnedChild for CannedChild {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn pid(&self) -> u32 {
        self.pid
    }

    fn communicate(
        &mut self,
        _timeout: Option<f64>,
    ) -> Result<(Vec<u8>, Vec<u8>), runner::CommunicateFailure> {
        self.exit = Some(self.canned.exit);
        Ok((
            self.canned.stdout.clone().into_bytes(),
            self.canned.stderr.clone().into_bytes(),
        ))
    }

    fn exit_code(&self) -> Option<i32> {
        self.exit
    }
}

/// Python `SyntheticCompilerProtocolTests.assert_protocol` at the seam
/// altitude: exactly one target invocation, and the canned collaborator
/// output cannot make the verdict anything but `expected` (never FAILED).
/// The Python suite also asserted the pipeline's `restored` flag here; the
/// restoration contract is the `execute`/`restore` slice, and the real-cargo
/// half of this module checks the same source snapshot equality directly.
fn assert_protocol(mode: &str, expected: &str) {
    let calls: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let recorded = calls.clone();
    let canned = synthetic_mode(mode);
    let mut spawn = move |_options: &SpawnOptions| -> Result<Box<dyn runner::SpawnedChild>, Error> {
        recorded.borrow_mut().push("cargo".to_string());
        Ok(Box::new(CannedChild {
            pid: 424242,
            canned: canned.clone(),
            exit: None,
        }))
    };
    // The no-op stop seam: a fake pid must never reach the real group kill.
    let mut stop =
        |_child: &mut dyn runner::SpawnedChild, _force: bool| -> Result<(), Error> { Ok(()) };
    let argv = vec![
        "cargo".to_string(),
        "test".to_string(),
        "--offline".to_string(),
        "--locked".to_string(),
        "--message-format=json".to_string(),
        "--lib".to_string(),
    ];
    let workspace = tempfile::tempdir().unwrap();
    let (row, interrupted) = runner::run_target(
        &argv,
        workspace.path(),
        &runner::Env::new(),
        300.0,
        None,
        None,
        Some(&mut spawn),
        Some(&mut stop),
    );
    assert!(!interrupted);
    assert_eq!(row["status"], expected, "mode {mode}: {row}");
    assert_ne!(row["status"], "FAILED", "mode {mode}: {row}");
    assert_eq!(
        calls.borrow().len(),
        1,
        "mode {mode}: exactly one cargo invocation"
    );
}

#[test]
fn synthetic_compiler_stderr_summary_is_rejected() {
    assert_protocol("compiler_stderr", "error");
}

#[test]
fn synthetic_compiler_stdout_summary_before_build_finished_is_rejected() {
    assert_protocol("compiler_stdout", "error");
}

#[test]
fn synthetic_stdout_forged_build_json_cannot_hide_a_failed_build() {
    assert_protocol("compiler_forged_build_json", "error");
}

#[test]
fn synthetic_multiline_diagnostic_summary_is_rejected() {
    assert_protocol("compiler_multiline", "error");
}

#[test]
fn synthetic_json_rendered_diagnostic_summary_is_rejected() {
    assert_protocol("compiler_json", "error");
}

#[test]
fn synthetic_build_script_summary_is_not_a_runtime_result() {
    assert_protocol("build_script", "not_run");
}

#[test]
fn synthetic_runtime_stderr_is_not_libtest_stdout() {
    assert_protocol("runtime_stderr", "error");
}

#[test]
fn synthetic_missing_build_finished_marker_is_rejected() {
    assert_protocol("no_build_finished", "error");
}

#[test]
fn synthetic_failed_build_cannot_be_overridden_by_success() {
    assert_protocol("false_then_true", "error");
}

#[test]
fn synthetic_missing_selected_artifact_is_rejected() {
    assert_protocol("no_artifact", "error");
}

#[test]
fn synthetic_wrong_selected_artifact_is_rejected() {
    assert_protocol("wrong_artifact", "error");
}

#[test]
fn synthetic_non_test_artifact_is_rejected() {
    assert_protocol("non_test_artifact", "error");
}

#[test]
fn synthetic_artifact_without_executable_is_rejected() {
    assert_protocol("no_executable", "error");
}

#[test]
fn synthetic_ambiguous_selected_artifacts_are_rejected() {
    assert_protocol("ambiguous_artifact", "error");
}
