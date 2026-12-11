//! Rust port of the Python module `tests/mutate_test.py` (21 `def test_`
//! methods: 16 `MutationCLI`, 5 `DeveloperDirTest`; SPEC-20261210-rust-mutate
//! REQ-2): the `run_cli`/`execute`/`restore` pipeline contracts end to end —
//! one cargo invocation per explicit target against an independent retained
//! HEAD clone, source snapshot equality around every run, restoration
//! contracts, and the reject-before-cargo refusals.
//!
//! Altitude moves, the way the compiler module documents its own: the Python
//! suite drove `tools/mutate.py` as a CLI subprocess and parsed exactly one
//! JSON object off its stdout; this port calls [`runner::run_cli`] in process
//! and asserts the returned report — the same object the CLI prints. Python's
//! `run_with_progress_budget` harness watchdog around that child is test
//! scaffolding, not runner behaviour, and is not re-implemented here (the
//! runner's own progress-budget deadline is the mutate-deadline module's
//! contract). The recording fake cargo is a POSIX sh script placed first on
//! the test process PATH: the committed `validate` resolves cargo from the
//! process PATH exactly where the Python runner used `shutil.which`. Every
//! pipeline test holds one process-wide mutex for its cwd/env surgery, and
//! the fake delegates `generate-lockfile` to the real cargo so a concurrent
//! sibling tool lookup that lands on the fake still behaves like the real
//! tool.

#![cfg(unix)]

use crate::mutate_compiler_test::which;
use crate::runner::{self, Env, Root};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const OLD: &str = "pub fn answer() -> u32 { 41 }";
const NEW: &str = "pub fn answer() -> u32 { 42 }";
const OTHER_LINE: &str = "pub fn other() -> u32 { 9 }";

/// The pristine bytes every run must leave in place (the sentinel the
/// symlink corruption mode points at).
const SENTINEL_BYTES: &[u8] = b"external bytes must survive\n";
/// Python `CLT` (#2554 decision 6861785121).
const COMMAND_LINE_TOOLS: &str = "/Library/Developer/CommandLineTools";

/// Serializes the process-global surgery (`cwd`, `PATH`, `CARGO_TARGET_DIR`,
/// the fake's env channels) across this module's pipeline tests. Poisoning is
/// ignored on purpose: the [`EnvGuard`] restores everything on unwind, so a
/// failed test must not cascade its failure into the next one.
static PIPELINE: Mutex<()> = Mutex::new(());

/// Python `developer_dir` (#2554 decision 6861785121): the developer folder
/// the fixture's children get. The caller's `DEVELOPER_DIR` when it names an
/// existing folder, otherwise the Command Line Tools folder when it exists,
/// otherwise none.
fn developer_dir(environ: Option<&Env>, clt: &Path) -> Option<String> {
    let value = match environ {
        Some(env) => env.get("DEVELOPER_DIR").cloned(),
        None => std::env::var("DEVELOPER_DIR").ok(),
    };
    if value
        .as_deref()
        .is_some_and(|v| !v.is_empty() && Path::new(v).is_dir())
    {
        return value;
    }
    if clt.is_dir() {
        Some(clt.to_string_lossy().into_owned())
    } else {
        None
    }
}

/// Python `MutationCLI.setUp`'s caller environment, built from an explicit
/// process-environ snapshot (`environ`, already with `GIT_*`), the fixture's
/// `bin` dir first on PATH, and the developer-folder pass-through. The clt
/// path is a parameter so the helper tests can point it at a stand-in.
fn caller_env(base: &Path, environ: &Env, outer_path: &str, clt: &Path) -> Env {
    let mut env: Env = environ
        .iter()
        .filter(|(k, _)| !k.starts_with("GIT_"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let home = base.join("caller-home");
    env.insert("HOME".into(), home.display().to_string());
    env.insert(
        "XDG_CONFIG_HOME".into(),
        home.join("xdg").display().to_string(),
    );
    env.insert("GIT_CONFIG_NOSYSTEM".into(), "1".into());
    env.insert(
        "PATH".into(),
        format!("{}:{outer_path}", base.join("bin").display()),
    );
    env.insert(
        "MUTATION_LOG".into(),
        base.join("cargo.jsonl").display().to_string(),
    );
    env.insert(
        "SENTINEL".into(),
        base.join("sentinel").display().to_string(),
    );
    env.insert(
        "CARGO_TARGET_DIR".into(),
        base.join("source/target/mutation-cargo")
            .display()
            .to_string(),
    );
    // Python setUp pops the caller's DEVELOPER_DIR first; a stale value is
    // dropped, not carried, and only the helper's answer comes back.
    env.remove("DEVELOPER_DIR");
    if let Some(dir) = developer_dir(Some(environ), clt) {
        env.insert("DEVELOPER_DIR".into(), dir);
    }
    env
}

fn process_environ() -> Env {
    std::env::vars_os()
        .filter(|(k, _)| !k.to_string_lossy().starts_with("GIT_"))
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect()
}

/// A git child with the fixture's own config isolation (the sibling modules'
/// `fixture_git` shape: no real HOME, no system config).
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
    // Never inherit a redirect the way Python's fixture never had one: the
    // fixture ops always run against this fixture's own repository.
    cmd.env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY");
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

/// The recording fake cargo of the Python fixture (`FAKE_CARGO`), translated
/// to POSIX sh: the collaborator reads the actual clone checkout and Git
/// state, records one call directory per invocation under
/// `$MUTATION_LOG.calls`, and answers canned cargo protocol output per
/// `$FAKE_MODE`. All side effects stay inside the fixture tree.
pub(crate) const FAKE_CARGO: &str = r#"#!/bin/sh
set -u
p="$PWD"
# The sibling fixtures resolve this PATH entry for `cargo generate-lockfile`;
# delegate that one call to the real cargo so a concurrent lookup that lands
# on the fake still behaves exactly like the real tool.
case " $* " in
  *" generate-lockfile "*)
    exec "__REAL_CARGO__" "$@"
    ;;
esac
n=$(cat "$MUTATION_LOG" 2>/dev/null || echo 0)
d="$MUTATION_LOG.calls/$n"
mkdir -p "$d"
printf '%s\n' "$@" > "$d/argv"
pwd -P > "$d/cwd"
cat src/lib.rs > "$d/code" 2>/dev/null || : > "$d/code"
git diff --no-ext-diff -U0 HEAD > "$d/diff" 2>/dev/null || : > "$d/diff"
git rev-parse HEAD > "$d/head" 2>/dev/null || : > "$d/head"
git rev-parse --absolute-git-dir > "$d/git_dir" 2>/dev/null || : > "$d/git_dir"
git rev-parse --git-common-dir > "$d/common_dir" 2>/dev/null || : > "$d/common_dir"
git symbolic-ref -q HEAD > /dev/null 2>&1
echo $? > "$d/branch"
printf '%s' "${CARGO_TARGET_DIR-}" > "$d/target"
printf '%s' "${HOME-}" > "$d/home"
printf '%s' "${TMPDIR-}" > "$d/tmp"
printf '%s' "${XDG_CONFIG_HOME-}" > "$d/xdg"
env | grep '^GIT_' > "$d/git_env" 2>/dev/null || : > "$d/git_env"
cat kept.txt > "$d/export_ignored" 2>/dev/null || : > "$d/export_ignored"
echo $((n + 1)) > "$MUTATION_LOG"

mode=${FAKE_MODE-killed}
kind=""
name="fixture"
prev=""
for arg in "$@"; do
  case "$arg" in
    --lib) kind=lib ;;
    --bin) kind=bin ;;
    --test) kind=test ;;
    --example) kind=example ;;
    --bench) kind=bench ;;
  esac
  if [ "$kind" != lib ] && [ "$prev" = "--$kind" ]; then
    name="$arg"
  fi
  prev="$arg"
done
ct=bin
[ "$kind" = lib ] && ct=lib
summary="test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 filtered out;"

# Corruption modes: the record above captured the mutated clone; now break it
# the way the restoration tests need, then fall through to the killed output.
case "$mode" in
  directory)
    rm -f src/lib.rs
    mkdir src/lib.rs
    ;;
  symlink)
    rm -f src/lib.rs
    ln -s "$SENTINEL" src/lib.rs
    ;;
  index)
    git add src/lib.rs > /dev/null 2>&1 || :
    ;;
  assume_unchanged|skip_worktree)
    printf 'hidden clone edit\n' > kept.txt
    if [ "$mode" = assume_unchanged ]; then
      git update-index --assume-unchanged kept.txt > /dev/null 2>&1 || :
    else
      git update-index --skip-worktree kept.txt > /dev/null 2>&1 || :
    fi
    ;;
esac

case "$mode" in
  compile)
    printf '%s\n' "error[E0308]: mismatched types" >&2
    printf '%s\n' '{"reason": "build-finished", "success": false}'
    exit 101
    ;;
  unknown)
    printf '%s\n' "toolchain unavailable" >&2
    exit 7
    ;;
esac

printf '%s\n' "{\"reason\": \"compiler-artifact\", \"package_id\": \"fixture 0.1.0\", \"manifest_path\": \"$p/Cargo.toml\", \"target\": {\"name\": \"$name\", \"kind\": [\"$kind\"], \"crate_types\": [\"$ct\"]}, \"profile\": {\"test\": true}, \"executable\": \"$p/target/fixture\", \"filenames\": [], \"fresh\": false}"
printf '%s\n' '{"reason": "build-finished", "success": true}'
if [ "$mode" = missing ]; then
  exit 0
fi
case "$mode" in
  zero)
    printf '%s\n' "test result: ok. 0 passed; 0 failed; 0 ignored; 8 filtered out;"
    exit 0
    ;;
  zero_failed)
    printf '%s\n' "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 filtered out;"
    exit 101
    ;;
  survived)
    printf '%s\n' "test result: ok. 2 passed; 0 failed; 0 ignored; 0 filtered out;"
    exit 0
    ;;
esac
printf '%s\n' "$summary"
exit 101
"#;

/// Python `MutationCLI` as a Rust fixture: the committed minimal project, the
/// caller environment, and the fake cargo. The fixture pre-creates
/// `source/target/` and `source/target/mutation-cargo/` — the committed
/// runner resolves both with `canonicalize` where the Python runner's
/// `Path.resolve()` tolerated a missing folder (its own `mkdir(parents=True)`
/// created them later in the same run either way).
struct MutationFixture {
    _dir: tempfile::TempDir,
    base: PathBuf,
    source: PathBuf,
    bin: PathBuf,
    /// The call counter file (Python's one-line-per-call mutation log).
    log: PathBuf,
    /// The per-call directories the fake writes (Python's log lines).
    calls_dir: PathBuf,
    sentinel: PathBuf,
    /// The caller environment the snapshots and assertions use.
    env: Env,
    /// The PATH value the pipeline window installs (fixture bin first).
    path_value: String,
    /// Python `self.spec` as JSON text.
    default_spec: String,
}

fn mutation_default() -> Value {
    json!({"id": "answer", "file": "src/lib.rs", "old": OLD, "new": NEW,
           "targets": [{"kind": "lib"}]})
}

fn mutation_with(changes: &[(&str, Value)]) -> Value {
    let mut value = mutation_default();
    let object = value.as_object_mut().unwrap();
    for (key, change) in changes {
        object.insert((*key).to_string(), change.clone());
    }
    value
}

fn spec_text(mutations: Value) -> String {
    serde_json::to_string(&json!({"schema_version": 1, "mutations": mutations})).unwrap()
}

fn fixture() -> MutationFixture {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let source = base.join("source");
    let home = base.join("caller-home");
    let bin = base.join("bin");
    let log = base.join("cargo.jsonl");
    let calls_dir = base.join("cargo.jsonl.calls");
    let sentinel = base.join("sentinel");
    for path in [&source, &home, &bin] {
        std::fs::create_dir(path).unwrap();
    }
    std::fs::write(&sentinel, SENTINEL_BYTES).unwrap();

    let outer_path = std::env::var("PATH").unwrap_or_default();
    let environ = process_environ();
    let env = caller_env(&base, &environ, &outer_path, Path::new(COMMAND_LINE_TOOLS));
    let path_value = env["PATH"].clone();

    // The fake cargo: a regular executable file (never a symlink, so the
    // runner's no-follow resolve picks it) that delegates the one sibling
    // call back to the real tool.
    let real_cargo = which("cargo").expect("real cargo is required to build the fake");
    let script = FAKE_CARGO.replace("__REAL_CARGO__", &real_cargo.to_string_lossy());
    std::fs::write(bin.join("cargo"), script).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(bin.join("cargo"), std::fs::Permissions::from_mode(0o755)).unwrap();

    // The committed minimal project, byte-exact where the tests pin bytes.
    std::fs::create_dir(source.join("src")).unwrap();
    std::fs::write(source.join("src/lib.rs"), format!("{OLD}\n{OTHER_LINE}\n")).unwrap();
    std::fs::write(
        source.join("Cargo.toml"),
        "[package]\nname=\"fixture\"\nversion=\"0.1.0\"\nedition=\"2021\"\n",
    )
    .unwrap();
    std::fs::write(source.join("Cargo.lock"), "version = 3\n").unwrap();
    std::fs::write(source.join(".gitignore"), "/target/\n").unwrap();
    std::fs::write(source.join(".gitattributes"), "kept.txt export-ignore\n").unwrap();
    std::fs::write(source.join("kept.txt"), "HEAD bytes, not archive output\n").unwrap();
    // The committed runner canonicalizes both before its own mkdir(exist_ok).
    std::fs::create_dir_all(source.join("target/mutation-cargo")).unwrap();
    fixture_git(&source, &["init", "-q"]);
    fixture_git(&source, &["config", "user.name", "Fixture"]);
    fixture_git(
        &source,
        &["config", "user.email", "fixture@example.invalid"],
    );
    fixture_git(&source, &["add", "."]);
    fixture_git(&source, &["commit", "-qm", "fixture"]);

    MutationFixture {
        _dir: dir,
        base,
        source,
        bin,
        log,
        calls_dir,
        sentinel,
        env,
        path_value,
        default_spec: spec_text(json!([mutation_default()])),
    }
}

impl MutationFixture {
    fn calls_len(&self) -> usize {
        match std::fs::read_to_string(&self.log) {
            Ok(text) => text.trim().parse().unwrap_or(0),
            Err(_) => 0,
        }
    }

    /// Python's per-subTest log reset.
    fn clear_calls(&self) {
        let _ = std::fs::remove_file(&self.log);
        let _ = std::fs::remove_dir_all(&self.calls_dir);
    }

    fn call_dir(&self, index: usize) -> PathBuf {
        self.calls_dir.join(index.to_string())
    }

    fn call_bytes(&self, index: usize, field: &str) -> Vec<u8> {
        std::fs::read(self.call_dir(index).join(field)).unwrap_or_default()
    }

    fn call_text(&self, index: usize, field: &str) -> String {
        String::from_utf8_lossy(&self.call_bytes(index, field)).into_owned()
    }

    /// One recorded line without its trailing newline (the shell helpers
    /// `pwd -P` and `git rev-parse` print).
    fn call_line(&self, index: usize, field: &str) -> String {
        self.call_text(index, field).trim().to_string()
    }

    /// One recorded word per line (the argv the fake saw).
    fn call_argv(&self, index: usize) -> Vec<String> {
        self.call_text(index, "argv")
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn call_branch(&self, index: usize) -> i32 {
        self.call_text(index, "branch").trim().parse().unwrap()
    }

    /// The `GIT_*` environment lines the fake's own child saw.
    fn call_git_env(&self, index: usize) -> Vec<String> {
        self.call_text(index, "git_env")
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn head(&self) -> String {
        let out = runner::git(
            &Root::Path(self.source.clone()),
            &self.env,
            &["rev-parse", "HEAD"],
        )
        .unwrap();
        runner::fsdecode(out.stdout.trim_ascii())
    }
}

/// Which `CARGO_TARGET_DIR` the pipeline window installs.
enum TargetDir<'a> {
    /// The fixture's own `source/target/mutation-cargo`.
    Default,
    Set(&'a str),
    Removed,
}

/// Python's `invoke` in-process: write the spec, snapshot, run `run_cli` from
/// the source cwd with the fixture env installed on the process, restore, and
/// pin the run-level invariants (source unchanged, sentinel intact, report
/// schema) before the caller asserts on the result.
fn invoke_with(
    f: &MutationFixture,
    mode: &str,
    spec: Option<&str>,
    target_dir: TargetDir<'_>,
    extra: &[(&str, Option<String>)],
) -> (i32, Value) {
    let spec_path = f.base.join("spec.json");
    std::fs::write(&spec_path, spec.unwrap_or(&f.default_spec)).unwrap();
    let before = runner::source_snapshot(&Root::Path(f.source.clone()), &f.env, &[])
        .expect("before snapshot");
    let (report, code) = {
        let _pipeline = PIPELINE.lock().unwrap_or_else(|p| p.into_inner());
        let mut guard = EnvGuard::enter();
        guard.set("PATH", &f.path_value);
        guard.set("MUTATION_LOG", &f.log.display().to_string());
        guard.set("SENTINEL", &f.sentinel.display().to_string());
        guard.set("FAKE_MODE", mode);
        match target_dir {
            TargetDir::Default => guard.set("CARGO_TARGET_DIR", &f.env["CARGO_TARGET_DIR"]),
            TargetDir::Set(value) => guard.set("CARGO_TARGET_DIR", value),
            TargetDir::Removed => guard.remove("CARGO_TARGET_DIR"),
        }
        for (name, value) in extra {
            match value {
                Some(value) => guard.set(name, value),
                None => guard.remove(name),
            }
        }
        std::env::set_current_dir(&f.source).expect("enter the source cwd");
        let (report, code) = runner::run_cli(&[
            "--spec".to_string(),
            spec_path.to_string_lossy().into_owned(),
        ]);
        drop(guard);
        (report, code)
    };
    let after = runner::source_snapshot(&Root::Path(f.source.clone()), &f.env, &[])
        .expect("after snapshot");
    assert_eq!(
        after, before,
        "runner changed source HEAD/index/bytes/status/refs"
    );
    assert_eq!(
        std::fs::read(&f.sentinel).unwrap(),
        SENTINEL_BYTES,
        "external bytes must survive"
    );
    assert_eq!(report["schema_version"], 1, "report: {report}");
    (code, report)
}

/// The env/cwd surgery record: everything `set`/`remove` touched is restored
/// on drop, unwinding included.
struct EnvGuard {
    saved_vars: Vec<(String, Option<std::ffi::OsString>)>,
    saved_cwd: PathBuf,
}

impl EnvGuard {
    fn enter() -> EnvGuard {
        EnvGuard {
            saved_vars: Vec::new(),
            saved_cwd: std::env::current_dir().expect("current dir"),
        }
    }

    fn set(&mut self, name: &str, value: &str) {
        self.saved_vars
            .push((name.to_string(), std::env::var_os(name)));
        std::env::set_var(name, value);
    }

    fn remove(&mut self, name: &str) {
        self.saved_vars
            .push((name.to_string(), std::env::var_os(name)));
        std::env::remove_var(name);
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.saved_cwd);
        for (name, value) in self.saved_vars.iter().rev() {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }
}

fn invoke(f: &MutationFixture, mode: &str) -> (i32, Value) {
    invoke_with(f, mode, None, TargetDir::Default, &[])
}

fn invoke_spec(f: &MutationFixture, spec: &str) -> (i32, Value) {
    invoke_with(f, "killed", Some(spec), TargetDir::Default, &[])
}

/// Python `assert_rejected`: a non-zero exit, a `blocked`/`error` status,
/// at least one error, and — the point — nothing ever reached cargo.
fn assert_rejected(f: &MutationFixture, code: i32, report: &Value) {
    assert_ne!(code, 0, "report: {report}");
    assert!(
        report["status"] == "blocked" || report["status"] == "error",
        "report: {report}"
    );
    assert!(
        report["errors"]
            .as_array()
            .is_some_and(|errors| !errors.is_empty()),
        "report: {report}"
    );
    assert_eq!(f.calls_len(), 0, "invalid input reached cargo");
}

/// Python's diff change extraction: the `+`/`-` lines without the headers.
fn diff_changes(diff: &str) -> Vec<String> {
    diff.lines()
        .filter(|line| {
            (line.starts_with('+') || line.starts_with('-'))
                && !line.starts_with("+++")
                && !line.starts_with("---")
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn a_code_line_can_be_replaced_by_a_comment() {
    let f = fixture();
    let replacement = "// guard deliberately removed";
    let spec = spec_text(json!([mutation_with(&[("new", json!(replacement))])]));
    let (code, report) = invoke_spec(&f, &spec);
    assert_eq!(code, 0, "report: {report}");
    assert_eq!(report["status"], "completed");
    assert_eq!(report["source_unchanged"], true);
    assert_eq!(f.calls_len(), 1);
    assert_eq!(
        f.call_text(0, "code"),
        format!("{replacement}\n{OTHER_LINE}\n")
    );
    let expected = vec![format!("-{OLD}"), format!("+{replacement}")];
    let call_diff = f.call_text(0, "diff");
    assert_eq!(diff_changes(&call_diff), expected);
    let mutation = &report["mutations"][0];
    assert_eq!(diff_changes(mutation["diff"].as_str().unwrap()), expected);
    assert_eq!(mutation["restored"], true);
    assert_eq!(mutation["restore_diff_exit"], 0);
}

#[test]
fn clone_restoration_uses_its_own_checkout_mode() {
    let f = fixture();
    let source_file = f.source.join("src/lib.rs");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&source_file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let source_mode = std::fs::metadata(&source_file)
        .unwrap()
        .permissions()
        .mode();
    let previous_umask = unsafe { libc::umask(0o022) };
    let (code, report) = invoke(&f, "killed");
    unsafe {
        libc::umask(previous_umask);
    }
    assert_eq!(code, 0, "report: {report}");
    assert_eq!(report["status"], "completed");
    assert_eq!(report["source_unchanged"], true);
    assert_eq!(
        std::fs::metadata(&source_file)
            .unwrap()
            .permissions()
            .mode(),
        source_mode,
        "the runner must not touch the source file's mode"
    );
    let row = &report["mutations"][0];
    assert_eq!(row["restored"], true);
    assert_eq!(row["restore_diff_exit"], 0);
    let workspace = PathBuf::from(report["workspace"].as_str().unwrap());
    assert!(workspace.is_dir());
    let diff = runner::git(
        &Root::Path(workspace.clone()),
        &f.env,
        &["diff", "--no-ext-diff", "HEAD"],
    )
    .unwrap();
    assert_eq!(diff.stdout, b"", "the workspace must be clean");
}

#[test]
fn a_mutant_is_observed_once_per_explicit_target_in_an_independent_clone() {
    let f = fixture();
    let mut targets = vec![json!({"kind": "lib", "filter": "answer"})];
    for kind in ["bin", "test", "example", "bench"] {
        targets.push(json!({
            "kind": kind, "name": format!("fixture_{kind}"), "filter": "answer",
        }));
    }
    let spec = spec_text(json!([mutation_with(&[(
        "targets",
        Value::Array(targets.clone())
    )])]));
    let (code, report) = invoke_spec(&f, &spec);
    assert_eq!(code, 0, "report: {report}");
    assert_eq!(report["status"], "completed");
    assert_eq!(report["source_unchanged"], true);
    let head = f.head();
    assert_eq!(report["head"], head.as_str());

    let calls = f.calls_len();
    assert_eq!(calls, targets.len(), "one cargo call per explicit target");
    let workspace = PathBuf::from(report["workspace"].as_str().unwrap())
        .canonicalize()
        .unwrap();
    let owned = f.source.join("target/mutation-cargo");
    let actual_target = PathBuf::from(report["cargo_target_dir"].as_str().unwrap())
        .canonicalize()
        .unwrap();
    assert!(workspace.ancestors().any(|a| a == f.source.join("target")));
    assert!(actual_target.ancestors().any(|a| a == owned));
    assert_ne!(actual_target, owned);

    let mut distinct_targets = std::collections::BTreeSet::new();
    for (index, target) in targets.iter().enumerate().take(calls) {
        distinct_targets.insert(f.call_text(index, "target"));
        let argv = f.call_argv(index);
        assert_eq!(argv[0], "test");
        for flag in ["--offline", "--locked", "--message-format=json"] {
            assert!(
                argv.iter().any(|arg| arg == flag),
                "missing {flag}: {argv:?}"
            );
        }
        let selectors: Vec<&String> = argv
            .iter()
            .filter(|arg| {
                ["--lib", "--bin", "--test", "--example", "--bench"]
                    .iter()
                    .any(|selector| arg == selector)
            })
            .collect();
        assert_eq!(selectors.len(), 1, "argv: {argv:?}");
        let expected_selector = format!("--{}", target["kind"].as_str().unwrap());
        assert_eq!(selectors[0].as_str(), expected_selector);
        if let Some(name) = target.get("name").and_then(Value::as_str) {
            let position = argv.iter().position(|arg| arg == selectors[0]).unwrap();
            assert_eq!(argv[position + 1], name);
        }
        assert!(argv.iter().any(|arg| arg == "answer"));
        assert!(
            !argv.iter().any(|arg| arg == "--no-run"),
            "one Cargo invocation must execute the selected tests"
        );
        assert_eq!(
            PathBuf::from(f.call_line(index, "cwd")),
            workspace,
            "the fake cargo must run in the isolated clone"
        );
        assert_eq!(f.call_text(index, "code"), format!("{NEW}\n{OTHER_LINE}\n"));
        let diff = f.call_text(index, "diff");
        assert!(diff.contains(&format!("-{OLD}")), "diff: {diff}");
        assert!(diff.contains(&format!("+{NEW}")), "diff: {diff}");
        assert_eq!(f.call_line(index, "head"), head);
        assert_ne!(f.call_branch(index), 0, "the clone must be detached");
        assert_eq!(
            PathBuf::from(f.call_line(index, "git_dir")),
            workspace.join(".git")
        );
        let common = f.call_line(index, "common_dir");
        let common = if Path::new(&common).is_absolute() {
            std::fs::canonicalize(&common).unwrap()
        } else {
            std::fs::canonicalize(workspace.join(&common)).unwrap()
        };
        assert_eq!(common, workspace.join(".git"));
        assert_eq!(
            PathBuf::from(f.call_text(index, "target")),
            actual_target,
            "the child must see the run's own CARGO_TARGET_DIR"
        );
        for key in ["home", "tmp", "xdg"] {
            let value = f.call_text(index, key);
            assert!(!value.is_empty(), "{key} must be set");
            let resolved = std::fs::canonicalize(&value).unwrap();
            assert!(
                resolved.ancestors().any(|a| a == f.source.join("target")),
                "{key}={value} must live under source target/"
            );
        }
        assert_eq!(
            f.call_bytes(index, "export_ignored"),
            b"HEAD bytes, not archive output\n".to_vec(),
            "the clone carries the file, archive export-ignore does not apply"
        );
    }
    assert_eq!(
        distinct_targets.len(),
        1,
        "every call saw the same CARGO_TARGET_DIR"
    );
    assert!(
        !workspace.join(".git/objects/info/alternates").exists(),
        "the clone must not borrow the source's objects"
    );
    let source_objects = f.source.join(".git/objects");
    use std::os::unix::fs::MetadataExt;
    for dir in std::fs::read_dir(&source_objects).unwrap() {
        let dir = dir.unwrap().path();
        if !dir.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap().path();
            if !entry.is_file() {
                continue;
            }
            let relative = entry.strip_prefix(&source_objects).unwrap();
            let clone_object = workspace.join(".git/objects").join(relative);
            if !clone_object.exists() {
                continue;
            }
            let source_meta = std::fs::metadata(&entry).unwrap();
            let clone_meta = std::fs::metadata(&clone_object).unwrap();
            assert_ne!(
                (source_meta.dev(), source_meta.ino()),
                (clone_meta.dev(), clone_meta.ino()),
                "object hardlink aliases source"
            );
        }
    }

    let mutation = &report["mutations"][0];
    assert_eq!(
        (mutation["id"].as_str(), mutation["file"].as_str()),
        (Some("answer"), Some("src/lib.rs"))
    );
    let mutation_diff = mutation["diff"].as_str().unwrap();
    assert!(mutation_diff.contains(&format!("-{OLD}")));
    assert!(mutation_diff.contains(&format!("+{NEW}")));
    assert_eq!(mutation["restored"], true);
    assert_eq!(mutation["restore_diff_exit"], 0);
    assert_eq!(
        std::fs::read(workspace.join("src/lib.rs")).unwrap(),
        std::fs::read(f.source.join("src/lib.rs")).unwrap(),
        "the retained clone ends at the restored bytes"
    );
    let workspace_diff = runner::git(
        &Root::Path(workspace.clone()),
        &f.env,
        &["diff", "--no-ext-diff", "HEAD"],
    )
    .unwrap();
    assert_eq!(workspace_diff.stdout, b"");
    let results = mutation["targets"].as_array().unwrap();
    assert_eq!(results.len(), targets.len());
    let stub = f.bin.join("cargo");
    for (result, call) in results.iter().zip(0..calls) {
        // The runner records the cargo it actually spawned: the committed
        // validate resolves it from PATH, so the fake the fixture installed
        // first is the one that ran, by its full stub path.
        assert_eq!(result["argv"][0], stub.display().to_string());
        assert_eq!(
            result["argv"]
                .as_array()
                .unwrap()
                .iter()
                .skip(1)
                .map(|v| v.as_str().unwrap().to_string())
                .collect::<Vec<_>>(),
            f.call_argv(call),
        );
        assert_eq!(result["status"], "FAILED");
        assert_eq!(
            (
                result["passed"].as_u64(),
                result["failed"].as_u64(),
                result["exit"].as_i64()
            ),
            (Some(1), Some(1), Some(101))
        );
        assert!(
            result["stdout"]
                .as_str()
                .unwrap()
                .contains("test result: FAILED"),
            "stdout: {}",
            result["stdout"]
        );
        assert!(result["stderr"].is_string());
    }
}

#[test]
fn status_is_based_on_real_libtest_counts_and_exit_not_any_failure() {
    /// Fake-cargo mode, expected status, exit code, libtest passed and failed counts.
    type Case = (&'static str, &'static str, i32, Option<u64>, Option<u64>);
    let cases: Vec<Case> = vec![
        ("survived", "survived", 0, Some(2), Some(0)),
        ("compile", "error", 1, None, None),
        ("unknown", "error", 1, None, None),
        ("missing", "not_run", 1, None, None),
        ("zero", "not_run", 1, Some(0), Some(0)),
        ("zero_failed", "not_run", 1, Some(0), Some(1)),
    ];
    for (mode, status, exit_code, passed, failed) in cases {
        let f = fixture();
        f.clear_calls();
        let (code, report) = invoke(&f, mode);
        assert_eq!(code, exit_code, "mode {mode}: report {report}");
        let result = &report["mutations"][0]["targets"][0];
        assert_eq!(result["status"], status, "mode {mode}");
        assert_eq!(
            (result["passed"].as_u64(), result["failed"].as_u64()),
            (passed, failed),
            "mode {mode}"
        );
        assert_eq!(report["mutations"][0]["restored"], true, "mode {mode}");
        assert_eq!(f.calls_len(), 1, "mode {mode}");
        if mode == "zero_failed" {
            assert!(
                result["stdout"]
                    .as_str()
                    .unwrap()
                    .contains("0 passed; 1 failed"),
                "mode {mode}: stdout {}",
                result["stdout"]
            );
        }
        if mode == "compile" {
            assert!(
                result["stderr"].as_str().unwrap().contains("E0308"),
                "mode {mode}: stderr {}",
                result["stderr"]
            );
        }
    }
}

fn two_mutation_spec() -> String {
    spec_text(json!([
        mutation_default(),
        mutation_with(&[
            ("id", json!("other")),
            ("old", json!(OTHER_LINE)),
            ("new", json!("pub fn other() -> u32 { 8 }")),
        ]),
    ]))
}

#[test]
fn a_restoration_failure_stops_before_the_next_mutation_and_never_follows_a_symlink() {
    for mode in ["directory", "symlink", "index"] {
        let f = fixture();
        f.clear_calls();
        let spec = two_mutation_spec();
        let (code, report) = invoke_with(&f, mode, Some(&spec), TargetDir::Default, &[]);
        assert_eq!(code, 1, "mode {mode}: report {report}");
        assert!(
            report["status"] == "blocked" || report["status"] == "error",
            "mode {mode}: report {report}"
        );
        assert_eq!(report["mutations"][0]["restored"], false, "mode {mode}");
        assert_ne!(
            report["mutations"][0]["restore_diff_exit"], 0,
            "mode {mode}"
        );
        assert_eq!(f.calls_len(), 1, "mode {mode}: the next mutation never ran");
        assert!(
            report["errors"]
                .as_array()
                .is_some_and(|errors| !errors.is_empty()),
            "mode {mode}: report {report}"
        );
    }
}

#[test]
fn hidden_index_flags_block_restoration_and_the_next_mutation() {
    for mode in ["assume_unchanged", "skip_worktree"] {
        let f = fixture();
        f.clear_calls();
        let spec = two_mutation_spec();
        let (code, report) = invoke_with(&f, mode, Some(&spec), TargetDir::Default, &[]);
        assert_eq!(code, 1, "mode {mode}: report {report}");
        assert!(
            report["status"] == "blocked" || report["status"] == "error",
            "mode {mode}: report {report}"
        );
        assert_eq!(report["source_unchanged"], true, "mode {mode}");
        assert_eq!(report["mutations"][0]["restored"], false, "mode {mode}");
        assert_ne!(
            report["mutations"][0]["restore_diff_exit"], 0,
            "mode {mode}"
        );
        assert_eq!(f.calls_len(), 1, "mode {mode}");
        assert!(
            report["errors"]
                .as_array()
                .is_some_and(|errors| !errors.is_empty()),
            "mode {mode}: report {report}"
        );
    }
}

#[test]
fn repeated_runs_use_distinct_retained_workspaces_and_targets() {
    let f = fixture();
    let (_, first) = invoke(&f, "killed");
    let (_, second) = invoke(&f, "killed");
    assert_ne!(
        first["workspace"], second["workspace"],
        "each run retains its own clone"
    );
    assert_ne!(
        first["cargo_target_dir"], second["cargo_target_dir"],
        "each run retains its own CARGO_TARGET_DIR"
    );
    assert!(Path::new(first["workspace"].as_str().unwrap()).is_dir());
    assert!(Path::new(second["workspace"].as_str().unwrap()).is_dir());
}

#[test]
fn invalid_spec_and_mutation_inputs_are_rejected_before_cargo() {
    let f = fixture();
    let mut invalid: Vec<String> = vec![
        serde_json::to_string(&json!({
            "schema_version": 2, "mutations": [mutation_default()],
        }))
        .unwrap(),
        serde_json::to_string(&json!({"schema_version": 1, "mutations": []})).unwrap(),
    ];
    let changes: Vec<Value> = [
        json!({"file": "../sentinel"}),
        json!({"file": f.sentinel.display().to_string()}),
        json!({"file": "missing.rs"}),
        json!({"old": "absent"}),
        json!({"new": OLD}),
        json!({"old": ""}),
        json!({"new": ""}),
        json!({"old": format!("{OLD}\nsecond")}),
        json!({"new": format!("{NEW}\nsecond")}),
        json!({"targets": []}),
        json!({"targets": [{"kind": "all"}]}),
        json!({"targets": [{"kind": "lib", "name": "bad"}]}),
        json!({"targets": [{"kind": "test"}]}),
        json!({"targets": [{"kind": "test", "name": "--all"}]}),
        json!({"targets": [{"kind": "bin", "name": "../bad"}]}),
        json!({"targets": [{"kind": "bench", "name": "*"}]}),
        json!({"targets": [{"kind": "example", "name": "a;touch sentinel"}]}),
        json!({"targets": [{"kind": "lib", "filter": "--ignored"}]}),
        json!({"targets": [{"kind": "lib", "filter": ""}]}),
    ]
    .into_iter()
    .collect();
    for change in changes {
        let pairs: Vec<(&str, Value)> = change
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.as_str(), value.clone()))
            .collect();
        invalid.push(spec_text(json!([mutation_with(&pairs)])));
    }
    // Python serialized float("inf") into the spec text as `Infinity`; the
    // committed runner parses strict JSON, so the same file bytes refuse at
    // the parse step — still before cargo, still the same observable class.
    for timeout in ["0", "-1", "\"soon\"", "Infinity"] {
        invalid.push(format!(
            "{{\"schema_version\": 1, \"mutations\": [{}], \"timeout_seconds\": {}}}",
            mutation_default(),
            timeout
        ));
    }
    for spec in &invalid {
        let (code, report) = invoke_spec(&f, spec);
        assert_rejected(&f, code, &report);
    }
}

#[test]
fn comment_lines_and_duplicate_old_lines_cannot_be_mutated() {
    let f = fixture();
    let original = std::fs::read_to_string(f.source.join("src/lib.rs")).unwrap();
    for line in [
        "// comment",
        "    /// docs",
        " //! docs",
        "  # comment",
        OLD,
    ] {
        let content = format!("{original}{line}\n");
        std::fs::write(f.source.join("src/lib.rs"), &content).unwrap();
        fixture_git(&f.source, &["add", "src/lib.rs"]);
        fixture_git(&f.source, &["commit", "-qm", "invalid matching line"]);
        let spec = spec_text(json!([mutation_with(&[("old", json!(line))])]));
        let (code, report) = invoke_spec(&f, &spec);
        assert_rejected(&f, code, &report);
    }
}

#[test]
fn tracked_symlinks_and_symlink_parents_are_rejected() {
    let f = fixture();
    std::os::unix::fs::symlink("src/lib.rs", f.source.join("alias.rs")).unwrap();
    std::os::unix::fs::symlink("src", f.source.join("aliasdir")).unwrap();
    fixture_git(&f.source, &["add", "alias.rs", "aliasdir"]);
    fixture_git(&f.source, &["commit", "-qm", "symlinks"]);
    for file in ["alias.rs", "aliasdir/lib.rs"] {
        let spec = spec_text(json!([mutation_with(&[("file", json!(file))])]));
        let (code, report) = invoke_spec(&f, &spec);
        assert_rejected(&f, code, &report);
    }
}

#[test]
fn a_dirty_source_is_rejected_without_resetting_user_changes() {
    for state in ["unstaged", "staged", "untracked"] {
        let f = fixture();
        if state == "untracked" {
            std::fs::write(f.source.join("user-note"), "retain me").unwrap();
        } else {
            std::fs::write(
                f.source.join("src/lib.rs"),
                format!("{OLD}\n// user's {state} edit\n"),
            )
            .unwrap();
            if state == "staged" {
                fixture_git(&f.source, &["add", "src/lib.rs"]);
            }
        }
        let (code, report) = invoke(&f, "killed");
        assert_rejected(&f, code, &report);
        if state == "untracked" {
            assert_eq!(
                std::fs::read_to_string(f.source.join("user-note")).unwrap(),
                "retain me",
                "the runner must not reset user changes"
            );
        }
        // Commit fixture edits rather than resetting the source under test.
        fixture_git(&f.source, &["add", "."]);
        fixture_git(&f.source, &["commit", "-qm", state]);
    }
}

#[test]
fn the_target_must_be_strictly_inside_the_owned_target_with_real_path_boundaries() {
    let f = fixture();
    let outside = f.base.join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, f.source.join("target/escape")).unwrap();
    let values = [
        f.source.join("target").to_string_lossy().into_owned(),
        outside.to_string_lossy().into_owned(),
        f.source
            .join("target-sibling/cache")
            .to_string_lossy()
            .into_owned(),
        f.source
            .join("target/escape/cache")
            .to_string_lossy()
            .into_owned(),
        String::new(),
    ];
    for target in &values {
        let (code, report) = invoke_with(&f, "killed", None, TargetDir::Set(target), &[]);
        assert_rejected(&f, code, &report);
    }
    let (code, report) = invoke_with(&f, "killed", None, TargetDir::Removed, &[]);
    assert_rejected(&f, code, &report);
}

#[test]
fn a_target_root_symlink_cannot_promote_an_external_directory_to_the_owned_target() {
    let f = fixture();
    let outside = f.base.join("outside");
    std::fs::create_dir(&outside).unwrap();
    // Replace the owned root with a symlink to outside.
    std::fs::remove_dir_all(f.source.join("target")).unwrap();
    std::os::unix::fs::symlink(&outside, f.source.join("target")).unwrap();
    let target = f.source.join("target/cache").to_string_lossy().into_owned();
    let (code, report) = invoke_with(&f, "killed", None, TargetDir::Set(&target), &[]);
    assert_rejected(&f, code, &report);
}

#[test]
fn malformed_json_is_rejected_without_running_cargo() {
    let f = fixture();
    let (code, report) = invoke_spec(&f, "{\"schema_version\":");
    assert_rejected(&f, code, &report);
}

#[test]
fn an_unborn_head_is_rejected_without_creating_a_commit() {
    let f = fixture();
    let unborn = f.base.join("unborn");
    std::fs::create_dir(&unborn).unwrap();
    fixture_git(&unborn, &["init", "-q"]);
    std::fs::write(unborn.join(".gitignore"), "/target/\n").unwrap();
    fixture_git(&unborn, &["add", ".gitignore"]);
    let index_before = std::fs::read(unborn.join(".git/index")).unwrap();
    let head_before = std::fs::read(unborn.join(".git/HEAD")).unwrap();
    let spec_path = f.base.join("unborn-spec.json");
    std::fs::write(&spec_path, &f.default_spec).unwrap();
    {
        let _pipeline = PIPELINE.lock().unwrap_or_else(|p| p.into_inner());
        let mut guard = EnvGuard::enter();
        guard.set("PATH", &f.path_value);
        guard.set("MUTATION_LOG", &f.log.display().to_string());
        guard.set("SENTINEL", &f.sentinel.display().to_string());
        guard.set("FAKE_MODE", "killed");
        guard.set(
            "CARGO_TARGET_DIR",
            &unborn.join("target/cargo").to_string_lossy(),
        );
        std::env::set_current_dir(&unborn).expect("enter the unborn cwd");
        let (report, code) = runner::run_cli(&[
            "--spec".to_string(),
            spec_path.to_string_lossy().into_owned(),
        ]);
        drop(guard);
        assert_ne!(code, 0, "report: {report}");
        assert!(
            report["status"] == "blocked" || report["status"] == "error",
            "report: {report}"
        );
        assert!(
            report["errors"]
                .as_array()
                .is_some_and(|errors| !errors.is_empty()),
            "report: {report}"
        );
        assert_eq!(
            std::fs::read(unborn.join(".git/index")).unwrap(),
            index_before,
            "the runner must not create a commit or move the index"
        );
        assert_eq!(
            std::fs::read(unborn.join(".git/HEAD")).unwrap(),
            head_before
        );
    }
    assert_eq!(f.calls_len(), 0, "invalid input reached cargo");
}

#[test]
fn inherited_git_redirects_cannot_mutate_or_select_another_repository() {
    // The contract: execute strips inherited GIT_* redirects from the
    // environment it hands its children (Python
    // `invoke(environment={GIT_DIR: ...})`). In this in-process crate the
    // inherited environment IS the harness process environment, and mutating
    // it would leak the redirect into the sibling tests' git children, so the
    // injection runs in a re-exec of this harness for just this one test —
    // the Python suite's runner subprocess boundary, kept at this test only.
    if std::env::var_os("MUTATE_TEST_INJECTED_GIT_ENV").is_some() {
        return inherited_git_redirects_body();
    }
    let mut cmd =
        std::process::Command::new(std::env::current_exe().expect("current test executable"));
    cmd.args([
        // --exact matches the full test path, so the filter must be the module
        // path: a bare name matches 0 tests and exits 0, which makes this a
        // hollow pass (observed on this host).
        "mutate_test::inherited_git_redirects_cannot_mutate_or_select_another_repository",
        "--exact",
        "--nocapture",
    ])
    .env("MUTATE_TEST_INJECTED_GIT_ENV", "1");
    let out = cmd.output().expect("re-exec the harness");
    assert!(
        out.status.success(),
        "the isolated-env child harness failed: {}",
        out.status
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("1 passed;"),
        "the child must run exactly this one test, saw: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

fn inherited_git_redirects_body() {
    let f = fixture();
    let decoy = f.base.join("decoy");
    fixture_git(
        &f.source,
        &[
            "clone",
            "--no-hardlinks",
            f.source.to_string_lossy().as_ref(),
            decoy.to_string_lossy().as_ref(),
        ],
    );
    let decoy_before = std::fs::read(decoy.join("src/lib.rs")).unwrap();
    let extra = [
        (
            "GIT_DIR",
            Some(decoy.join(".git").to_string_lossy().into_owned()),
        ),
        ("GIT_WORK_TREE", Some(decoy.to_string_lossy().into_owned())),
        (
            "GIT_INDEX_FILE",
            Some(decoy.join(".git/index").to_string_lossy().into_owned()),
        ),
        (
            "GIT_OBJECT_DIRECTORY",
            Some(decoy.join(".git/objects").to_string_lossy().into_owned()),
        ),
    ];
    let (code, report) = invoke_with(&f, "killed", None, TargetDir::Default, &extra);
    assert_eq!(code, 0, "report: {report}");
    assert_eq!(
        std::fs::read(decoy.join("src/lib.rs")).unwrap(),
        decoy_before,
        "the decoy repository must not be mutated"
    );
    // Python asserted the four redirect keys absent from the child's
    // environment; the runner's own GIT_* config pins legitimately appear.
    let git_env = f.call_git_env(0);
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
    ] {
        let marker = format!("{key}=");
        assert!(
            !git_env.iter().any(|line| line.starts_with(&marker)),
            "inherited {key} redirect must be stripped: {git_env:?}"
        );
    }
    assert_eq!(f.call_text(0, "code"), format!("{NEW}\n{OTHER_LINE}\n"));
}

// ---------------------------------------------------------------------------
// DeveloperDirTest: the fixture helper's developer-folder selection.
// ---------------------------------------------------------------------------

#[test]
fn an_existing_caller_folder_wins() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let outer = base.join("outer");
    std::fs::create_dir(&outer).unwrap();
    let clt = base.join("clt");
    std::fs::create_dir(&clt).unwrap();
    let mut environ = Env::new();
    environ.insert("DEVELOPER_DIR".into(), outer.display().to_string());
    assert_eq!(
        developer_dir(Some(&environ), &clt),
        Some(outer.display().to_string())
    );
}

#[test]
fn a_missing_caller_folder_falls_back_to_the_command_line_tools() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let clt = base.join("clt");
    std::fs::create_dir(&clt).unwrap();
    let clt_text = clt.display().to_string();
    let mut gone = Env::new();
    gone.insert(
        "DEVELOPER_DIR".into(),
        base.join("gone").display().to_string(),
    );
    assert_eq!(developer_dir(Some(&gone), &clt), Some(clt_text.clone()));
    let mut empty = Env::new();
    empty.insert("DEVELOPER_DIR".into(), String::new());
    assert_eq!(developer_dir(Some(&empty), &clt), Some(clt_text.clone()));
    let bare = Env::new();
    assert_eq!(developer_dir(Some(&bare), &clt), Some(clt_text));
}

#[test]
fn no_folder_at_all_answers_none() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let no_clt = base.join("no-clt");
    let bare = Env::new();
    assert_eq!(developer_dir(Some(&bare), &no_clt), None);
    let mut gone = Env::new();
    gone.insert(
        "DEVELOPER_DIR".into(),
        base.join("gone").display().to_string(),
    );
    assert_eq!(developer_dir(Some(&gone), &no_clt), None);
}

#[test]
fn the_fixture_env_carries_the_folder_and_drops_a_stale_one() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let outer = base.join("outer");
    std::fs::create_dir(&outer).unwrap();
    // A stale caller value never reaches the fixture env: it is replaced by
    // whatever the helper answers, or dropped when the helper answers none.
    let mut stale = Env::new();
    stale.insert(
        "DEVELOPER_DIR".into(),
        base.join("gone").display().to_string(),
    );
    let env = caller_env(&base, &stale, "unused", Path::new(COMMAND_LINE_TOOLS));
    assert_ne!(
        env.get("DEVELOPER_DIR").map(String::as_str),
        Some(stale["DEVELOPER_DIR"].as_str()),
        "the stale value never reaches the children"
    );
    match developer_dir(Some(&stale), Path::new(COMMAND_LINE_TOOLS)) {
        Some(want) => assert_eq!(env["DEVELOPER_DIR"], want),
        None => assert!(
            !env.contains_key("DEVELOPER_DIR"),
            "no developer folder, no key"
        ),
    }
    // A caller folder that exists is kept verbatim — on macOS the git shim
    // really uses it, so it must be the selected one, not a stand-in.
    let mut keep = Env::new();
    keep.insert("DEVELOPER_DIR".into(), outer.display().to_string());
    let env = caller_env(&base, &keep, "unused", Path::new(COMMAND_LINE_TOOLS));
    assert_eq!(env["DEVELOPER_DIR"], outer.display().to_string());
}

#[test]
fn without_any_folder_a_stale_caller_value_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let no_clt = base.join("no-clt");
    let mut stale = Env::new();
    stale.insert(
        "DEVELOPER_DIR".into(),
        base.join("gone").display().to_string(),
    );
    let env = caller_env(&base, &stale, "unused", &no_clt);
    assert!(
        !env.contains_key("DEVELOPER_DIR"),
        "the stale value must be dropped, not carried"
    );
}
