//! Rust port of the Python module `tests/mutate_source_safety_test.py` (13
//! `def test_` methods; SPEC-20261210-rust-mutate REQ-2): the source-boundary
//! regressions. Hidden index flags, staged neighbors and replaced or linked
//! source entries must end in a `blocked` report before cargo ever spawns,
//! with the physical source tree, index, HEAD and refs byte-identical around
//! the run and every external sentinel intact.
//!
//! Altitude moves, the way the sibling modules document theirs:
//! - Python drove `tools/mutate.py` as a subprocess and, for the sentinel
//!   cases, wrapped it in the `AUDITED_RUNNER` audit hook that proved zero
//!   `open` events on the external sentinel (`events == []`). An in-process
//!   Rust test cannot intercept `open` syscalls, so that observation is
//!   altitude-moved: the port keeps the observables around it — the `blocked`
//!   report, the untouched sentinel bytes, the untouched renamed original and
//!   the zero-cargo-call counter — and the no-follow read path stays pinned
//!   at unit altitude by
//!   `runner_smoke::read_regular_traverses_without_following_and_keeps_the_mode` and
//!   `read_tracked_entry_reports_the_leaf_kind`. The refusal the runner
//!   answers with is the ancestor `openat(O_NOFOLLOW)` failure promoted to
//!   `Blocked("cannot safely read tracked entry …")`, so no handle on the
//!   sentinel ever exists.
//! - Python ran the runner under the `run_with_progress_budget` watchdog;
//!   this port calls [`runner::run_cli`] in process and asserts the same
//!   report object. The watchdog is test scaffolding, not runner behaviour.
//! - Each test owns process `cwd`/env surgery (`execute` reads
//!   `CARGO_TARGET_DIR` from the process environment and resolves cargo from
//!   the process `PATH`), and the pipeline module's serialization mutex is
//!   crate-private, so every test re-execs this harness with only itself
//!   selected — one process per test, the same subprocess boundary
//!   `mutate_test` keeps for its inherited-git-redirects injection.
//! - The recording fake cargo only counts invocations; the full
//!   cargo-protocol fake is `mutate_test::FAKE_CARGO`. Every safety case must
//!   refuse before cargo, so any count above zero is the regression.
//! - `runner_smoke::source_snapshot_and_require_clean_source_enforce_the_baseline`
//!   already pins the assume-unchanged refusal message at the library
//!   altitude for the selected file with changed bytes; this module pins the
//!   end-to-end altitude — blocked report, no cargo, byte preservation — for
//!   the neighbor and selected, changed and clean, assume-unchanged and
//!   skip-worktree cases alike.

#![cfg(unix)]

use crate::runner::{self, Env, Root};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const OLD: &str = "pub fn answer() -> u32 { 41 }";
const NEW: &str = "pub fn answer() -> u32 { 42 }";

/// Python `HIDDEN_BYTES`: the uncommitted clone of a hidden edit.
const HIDDEN_BYTES: &[u8] = b"UNCOMMITTED SYNTHETIC BYTES\n";
/// Python `PRIVATE_BYTES`: what a safe runner must never read.
const PRIVATE_BYTES: &[u8] = b"PRIVATE SYNTHETIC SENTINEL: MUST NOT READ\n";
/// The fixture sentinel every refused run must leave in place.
const SENTINEL_BYTES: &[u8] = b"external bytes must survive\n";
/// Python `SOURCE_BYTES`: the committed `src/lib.rs` (OLD plus one line).
const SOURCE_TEXT: &str = concat!(
    "pub fn answer() -> u32 { 41 }",
    "\npub fn other() -> u32 { 9 }\n"
);
const SOURCE_BYTES: &[u8] = SOURCE_TEXT.as_bytes();

/// The re-exec marker distinguishing an isolated child harness from the
/// parent that spawned it.
const ISOLATION_MARKER: &str = "MUTATE_SAFETY_ISOLATED";

/// The safety fixture's recording fake cargo: it counts invocations in
/// `$MUTATION_LOG` and exits like a killed mutant. No cargo protocol output
/// is needed — every case in this module must refuse before cargo.
const RECORDING_CARGO: &str = r#"#!/bin/sh
n=$(cat "$MUTATION_LOG" 2>/dev/null || echo 0)
echo $((n + 1)) > "$MUTATION_LOG"
exit 101
"#;

/// One test owns process `cwd`/env surgery, so it runs in a re-exec of this
/// harness with only itself selected: the parent waits for the child, the
/// child sees the marker and runs the body. The filter is the harness's full
/// test path — with `--exact` a bare function name matches nothing and the
/// child would exit 0 without running the body (measured on this host: bare
/// name `0 tests`, full path `1 test`) — and the parent pins the child's own
/// `1 passed;` summary, so a vacuous selection fails loudly instead of
/// passing.
fn isolated(name: &str, body: fn()) {
    if std::env::var_os(ISOLATION_MARKER).is_some() {
        body();
        return;
    }
    let full = format!("mutate_source_safety_test::{name}");
    let out = std::process::Command::new(std::env::current_exe().expect("current test executable"))
        .args([full, "--exact".to_string()])
        .env(ISOLATION_MARKER, "1")
        .output()
        .expect("re-exec the harness");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && stdout.contains("1 passed;"),
        "the isolated child harness failed for {name}: {}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}",
        out.status
    );
}

/// A git child with the fixture's own config isolation (the sibling modules'
/// `fixture_git` shape: no real HOME, no system config, no inherited
/// redirects).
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

/// Python `MutationCLI` as a Rust fixture (the shape `mutate_test` ports):
/// the committed minimal project, the fixture sentinel, the recording fake
/// cargo first on the run window's PATH, and the pre-created
/// `source/target/mutation-cargo` — the committed runner resolves both target
/// folders with `canonicalize` where the Python runner's `Path.resolve()`
/// tolerated a missing one.
struct SafetyFixture {
    _dir: tempfile::TempDir,
    base: PathBuf,
    source: PathBuf,
    log: PathBuf,
    sentinel: PathBuf,
    /// The isolated environment the fixture's own git calls run with.
    env: Env,
    /// The PATH the run window installs (fixture bin first).
    path_value: String,
    /// The `CARGO_TARGET_DIR` the run window installs.
    cargo_target: String,
    /// Python `self.spec` as JSON text.
    default_spec: String,
}

fn fixture() -> SafetyFixture {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let source = base.join("source");
    let home = base.join("caller-home");
    let bin = base.join("bin");
    let log = base.join("cargo.jsonl");
    let sentinel = base.join("sentinel");
    for path in [&source, &home, &bin] {
        std::fs::create_dir(path).unwrap();
    }
    std::fs::write(&sentinel, SENTINEL_BYTES).unwrap();

    // The recording fake cargo: a regular executable file (never a symlink,
    // so the runner's no-follow resolve picks it).
    std::fs::write(bin.join("cargo"), RECORDING_CARGO).unwrap();
    std::fs::set_permissions(bin.join("cargo"), std::fs::Permissions::from_mode(0o755)).unwrap();

    // The committed minimal project, byte-exact where the tests pin bytes.
    std::fs::create_dir(source.join("src")).unwrap();
    std::fs::write(source.join("src/lib.rs"), SOURCE_TEXT).unwrap();
    std::fs::write(
        source.join("Cargo.toml"),
        "[package]\nname=\"fixture\"\nversion=\"0.1.0\"\nedition=\"2021\"\n",
    )
    .unwrap();
    std::fs::write(source.join("Cargo.lock"), "version = 3\n").unwrap();
    std::fs::write(source.join(".gitignore"), "/target/\n").unwrap();
    std::fs::write(source.join(".gitattributes"), "kept.txt export-ignore\n").unwrap();
    std::fs::write(source.join("kept.txt"), "HEAD bytes, not archive output\n").unwrap();
    std::fs::create_dir_all(source.join("target/mutation-cargo")).unwrap();
    fixture_git(&source, &["init", "-q"]);
    fixture_git(&source, &["config", "user.name", "Fixture"]);
    fixture_git(
        &source,
        &["config", "user.email", "fixture@example.invalid"],
    );
    fixture_git(&source, &["add", "."]);
    fixture_git(&source, &["commit", "-qm", "fixture"]);

    let mut env = Env::new();
    env.insert("HOME".into(), home.display().to_string());
    env.insert(
        "XDG_CONFIG_HOME".into(),
        home.join("xdg").display().to_string(),
    );
    env.insert("GIT_CONFIG_NOSYSTEM".into(), "1".into());
    env.insert("GIT_CONFIG_GLOBAL".into(), "/dev/null".into());
    env.insert("GIT_CONFIG_SYSTEM".into(), "/dev/null".into());
    env.insert("GIT_TERMINAL_PROMPT".into(), "0".into());
    let outer_path = std::env::var("PATH").unwrap_or_default();
    env.insert("PATH".into(), outer_path.clone());

    SafetyFixture {
        _dir: dir,
        path_value: format!("{}:{outer_path}", bin.display()),
        cargo_target: source
            .join("target/mutation-cargo")
            .to_string_lossy()
            .into_owned(),
        default_spec: spec_text(json!([mutation_with(&[])])),
        base,
        source,
        log,
        sentinel,
        env,
    }
}

impl SafetyFixture {
    /// The fake cargo's invocation counter (Python `case.calls()`).
    fn calls_len(&self) -> usize {
        match std::fs::read_to_string(&self.log) {
            Ok(text) => text.trim().parse().unwrap_or(0),
            Err(_) => 0,
        }
    }
}

/// Python `private_sentinel`: a synthetic private HOME stand-in whose lib.rs
/// the runner must never open.
fn private_sentinel(f: &SafetyFixture) -> PathBuf {
    let private = f.base.join("synthetic-private-home");
    std::fs::create_dir(&private).unwrap();
    let sentinel = private.join("lib.rs");
    std::fs::write(&sentinel, PRIVATE_BYTES).unwrap();
    sentinel
}

/// The physical payload of one walked entry: a directory (Python's `None`),
/// a regular file's bytes, or a symlink's target.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PhysicalPayload {
    Directory,
    Bytes(Vec<u8>),
    Link(Vec<u8>),
}

/// Python `physical_snapshot`: the physical source entries, the raw index
/// and HEAD bytes, `show-ref` and `rev-parse HEAD`.
#[derive(Debug, PartialEq, Eq)]
struct PhysicalState {
    entries: BTreeMap<String, (u32, PhysicalPayload)>,
    index: Vec<u8>,
    head_file: Vec<u8>,
    show_ref: Vec<u8>,
    head: String,
}

fn physical_snapshot(f: &SafetyFixture) -> PhysicalState {
    let mut entries = BTreeMap::new();
    visit_physical(&f.source, "", &mut entries);
    let git = f.source.join(".git");
    PhysicalState {
        entries,
        index: std::fs::read(git.join("index")).unwrap(),
        head_file: std::fs::read(git.join("HEAD")).unwrap(),
        show_ref: runner::git(&Root::Path(f.source.clone()), &f.env, &["show-ref"])
            .unwrap()
            .stdout,
        head: runner::fsdecode(
            runner::git(
                &Root::Path(f.source.clone()),
                &f.env,
                &["rev-parse", "HEAD"],
            )
            .unwrap()
            .stdout
            .trim_ascii(),
        ),
    }
}

/// The docstring walk of Python `physical_snapshot`: children are observed
/// with lstat semantics (`DirEntry::metadata` never follows symlinks) and a
/// symlink is recorded, never recursed into — a replaced directory's target
/// is neither read nor compared.
fn visit_physical(
    directory: &Path,
    prefix: &str,
    entries: &mut BTreeMap<String, (u32, PhysicalPayload)>,
) {
    for child in std::fs::read_dir(directory).unwrap() {
        let child = child.unwrap();
        let name = format!("{prefix}{}", child.file_name().to_string_lossy());
        if prefix.is_empty() && matches!(name.as_str(), ".git" | "target") {
            continue;
        }
        let meta = child.metadata().unwrap();
        let mode = meta.permissions().mode() & 0o7777;
        let kind = meta.file_type();
        if kind.is_symlink() {
            entries.insert(
                name,
                (
                    mode,
                    PhysicalPayload::Link(
                        std::fs::read_link(child.path())
                            .unwrap()
                            .to_string_lossy()
                            .into_owned()
                            .into_bytes(),
                    ),
                ),
            );
        } else if kind.is_dir() {
            entries.insert(name.clone(), (mode, PhysicalPayload::Directory));
            visit_physical(&child.path(), &format!("{name}/"), entries);
        } else {
            assert!(
                kind.is_file(),
                "{name} is neither a symlink, a directory nor a regular file"
            );
            entries.insert(
                name,
                (
                    mode,
                    PhysicalPayload::Bytes(std::fs::read(child.path()).unwrap()),
                ),
            );
        }
    }
}

/// The env/cwd surgery record (the pipeline module's [`EnvGuard`] shape,
/// crate-private there): everything `set` touched is restored on drop,
/// unwinding included.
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

/// Python `invoke_blocked`: write the spec, snapshot the physical state, run
/// `run_cli` from the source cwd with the run window installed, and pin the
/// whole refusal contract before the caller asserts anything test-specific.
/// `external` names the private sentinel and the renamed original whose
/// bytes a safe runner leaves alone.
fn invoke_blocked(f: &SafetyFixture, spec: &str, external: Option<(&Path, &Path)>) {
    let spec_path = f.base.join("source-safety-spec.json");
    std::fs::write(&spec_path, spec).unwrap();
    let before = physical_snapshot(f);
    let external_before = external.map(|(sentinel, _)| {
        let bytes = std::fs::read(sentinel).unwrap();
        assert_eq!(bytes, PRIVATE_BYTES, "the sentinel must hold private bytes");
        bytes
    });
    let (report, code) = {
        let mut guard = EnvGuard::enter();
        guard.set("PATH", &f.path_value);
        guard.set("MUTATION_LOG", &f.log.display().to_string());
        guard.set("CARGO_TARGET_DIR", &f.cargo_target);
        std::env::set_current_dir(&f.source).expect("enter the source cwd");
        runner::run_cli(&[
            "--spec".to_string(),
            spec_path.to_string_lossy().into_owned(),
        ])
    };
    // Check physical preservation before checking rejection: failures must
    // retain evidence even when the SUT unexpectedly reports completion.
    let after = physical_snapshot(f);
    assert_eq!(
        after, before,
        "runner changed physical source/index/HEAD/refs"
    );
    assert_eq!(
        std::fs::read(&f.sentinel).unwrap(),
        SENTINEL_BYTES,
        "external bytes must survive"
    );
    if let (Some((sentinel, original)), Some(external_before)) = (external, external_before) {
        assert_eq!(
            std::fs::read(sentinel).unwrap(),
            external_before,
            "the external sentinel changed during the run"
        );
        assert_eq!(
            std::fs::read(original).unwrap(),
            SOURCE_BYTES,
            "the renamed original changed during the run"
        );
        // Python's audit hook proved zero opens here (`events == []`); that
        // observation is altitude-moved, see this file's docs.
    }
    assert_ne!(code, 0, "report: {report}");
    assert_eq!(report["status"], "blocked", "report: {report}");
    assert!(
        report["errors"]
            .as_array()
            .is_some_and(|errors| !errors.is_empty()),
        "report: {report}"
    );
    assert_eq!(f.calls_len(), 0, "unsafe source reached Cargo");
}

/// Python `hidden_neighbor`: hide a neighbor (or the selected file) behind
/// index flags, optionally change its bytes, and refuse the run without the
/// runner rewriting anything.
fn hidden_neighbor(f: &SafetyFixture, flags: &[&str], changed: bool, selected: bool) {
    let name = if selected { "src/lib.rs" } else { "kept.txt" };
    for &flag in flags {
        fixture_git(&f.source, &["update-index", flag, name]);
    }
    if changed {
        std::fs::write(f.source.join(name), HIDDEN_BYTES).unwrap();
    }
    invoke_blocked(f, &f.default_spec, None);
    if changed {
        assert_eq!(
            std::fs::read(f.source.join(name)).unwrap(),
            HIDDEN_BYTES,
            "the hidden edit must survive the refused run"
        );
    }
    if !selected {
        assert_eq!(
            std::fs::read(f.source.join("src/lib.rs")).unwrap(),
            SOURCE_BYTES,
            "the selected file must keep its HEAD bytes"
        );
    }
}

#[test]
fn hidden_assume_unchanged_neighbor_is_blocked_without_cargo() {
    isolated(
        "hidden_assume_unchanged_neighbor_is_blocked_without_cargo",
        || {
            let f = fixture();
            hidden_neighbor(&f, &["--assume-unchanged"], true, false);
        },
    );
}

#[test]
fn hidden_skip_worktree_neighbor_is_blocked_without_cargo() {
    isolated(
        "hidden_skip_worktree_neighbor_is_blocked_without_cargo",
        || {
            let f = fixture();
            hidden_neighbor(&f, &["--skip-worktree"], true, false);
        },
    );
}

#[test]
fn hidden_combined_flags_neighbor_is_blocked_without_cargo() {
    isolated(
        "hidden_combined_flags_neighbor_is_blocked_without_cargo",
        || {
            let f = fixture();
            hidden_neighbor(&f, &["--assume-unchanged", "--skip-worktree"], true, false);
        },
    );
}

#[test]
fn clean_assume_unchanged_flag_is_rejected_without_index_rewrite() {
    isolated(
        "clean_assume_unchanged_flag_is_rejected_without_index_rewrite",
        || {
            let f = fixture();
            hidden_neighbor(&f, &["--assume-unchanged"], false, false);
        },
    );
}

#[test]
fn clean_skip_worktree_flag_is_rejected_without_index_rewrite() {
    isolated(
        "clean_skip_worktree_flag_is_rejected_without_index_rewrite",
        || {
            let f = fixture();
            hidden_neighbor(&f, &["--skip-worktree"], false, false);
        },
    );
}

#[test]
fn clean_combined_flags_are_rejected_without_index_rewrite() {
    isolated(
        "clean_combined_flags_are_rejected_without_index_rewrite",
        || {
            let f = fixture();
            hidden_neighbor(&f, &["--assume-unchanged", "--skip-worktree"], false, false);
        },
    );
}

#[test]
fn hidden_assume_unchanged_selected_file_is_blocked_without_cargo() {
    isolated(
        "hidden_assume_unchanged_selected_file_is_blocked_without_cargo",
        || {
            let f = fixture();
            hidden_neighbor(&f, &["--assume-unchanged"], true, true);
        },
    );
}

#[test]
fn hidden_skip_worktree_selected_file_is_blocked_without_cargo() {
    isolated(
        "hidden_skip_worktree_selected_file_is_blocked_without_cargo",
        || {
            let f = fixture();
            hidden_neighbor(&f, &["--skip-worktree"], true, true);
        },
    );
}

#[test]
fn staged_ordinary_neighbor_is_blocked_without_index_rewrite() {
    isolated(
        "staged_ordinary_neighbor_is_blocked_without_index_rewrite",
        || {
            let f = fixture();
            std::fs::write(f.source.join("kept.txt"), HIDDEN_BYTES).unwrap();
            fixture_git(&f.source, &["add", "kept.txt"]);
            invoke_blocked(&f, &f.default_spec, None);
            assert_eq!(
                std::fs::read(f.source.join("kept.txt")).unwrap(),
                HIDDEN_BYTES,
                "the staged edit must survive the refused run"
            );
        },
    );
}

#[test]
fn a_directory_symlink_parent_blocks_with_the_external_directory_untouched() {
    isolated(
        "a_directory_symlink_parent_blocks_with_the_external_directory_untouched",
        || {
            let f = fixture();
            let sentinel = private_sentinel(&f);
            let source = f.source.clone();
            std::fs::rename(source.join("src"), source.join("original-src")).unwrap();
            std::os::unix::fs::symlink(sentinel.parent().unwrap(), source.join("src")).unwrap();
            invoke_blocked(
                &f,
                &f.default_spec,
                Some((&sentinel, &source.join("original-src/lib.rs"))),
            );
        },
    );
}

#[test]
fn a_multilevel_symlink_parent_blocks_with_the_external_directory_untouched() {
    isolated(
        "a_multilevel_symlink_parent_blocks_with_the_external_directory_untouched",
        || {
            let f = fixture();
            let source = f.source.clone();
            std::fs::rename(source.join("src"), source.join("original-src")).unwrap();
            std::fs::create_dir_all(source.join("src/nested/deep")).unwrap();
            std::fs::write(source.join("src/nested/deep/lib.rs"), SOURCE_BYTES).unwrap();
            fixture_git(&source, &["add", "."]);
            fixture_git(&source, &["commit", "-qm", "multilevel source fixture"]);
            let sentinel = private_sentinel(&f);
            let deep = sentinel.parent().unwrap().join("deep");
            std::fs::create_dir(&deep).unwrap();
            std::fs::rename(&sentinel, deep.join("lib.rs")).unwrap();
            let sentinel = deep.join("lib.rs");
            std::fs::rename(source.join("src/nested"), source.join("original-nested")).unwrap();
            // The external tree matches the tracked multilevel suffix, so an
            // unsafe reader would actually encounter the monitored sentinel.
            std::os::unix::fs::symlink(
                sentinel.parent().unwrap().parent().unwrap(),
                source.join("src/nested"),
            )
            .unwrap();
            let spec = spec_text(json!([mutation_with(&[(
                "file",
                json!("src/nested/deep/lib.rs")
            )])]));
            invoke_blocked(
                &f,
                &spec,
                Some((&sentinel, &source.join("original-nested/deep/lib.rs"))),
            );
        },
    );
}

#[test]
fn a_tracked_leaf_symlink_stays_literal_with_the_external_sentinel_untouched() {
    isolated(
        "a_tracked_leaf_symlink_stays_literal_with_the_external_sentinel_untouched",
        || {
            let f = fixture();
            let sentinel = private_sentinel(&f);
            let source = f.source.clone();
            std::fs::rename(source.join("src"), source.join("original-src")).unwrap();
            std::fs::create_dir(source.join("src")).unwrap();
            std::os::unix::fs::symlink(&sentinel, source.join("src/lib.rs")).unwrap();
            fixture_git(&source, &["add", "."]);
            fixture_git(
                &source,
                &["commit", "-qm", "literal tracked leaf symlink fixture"],
            );
            invoke_blocked(
                &f,
                &f.default_spec,
                Some((&sentinel, &source.join("original-src/lib.rs"))),
            );
            assert_eq!(
                std::fs::read_link(source.join("src/lib.rs")).unwrap(),
                sentinel,
                "the tracked leaf symlink must survive as itself"
            );
        },
    );
}

#[test]
fn an_ordinary_blocked_input_final_snapshot_preserves_the_source() {
    isolated(
        "an_ordinary_blocked_input_final_snapshot_preserves_the_source",
        || {
            let f = fixture();
            let sentinel = private_sentinel(&f);
            let spec = spec_text(json!([mutation_with(&[(
                "old",
                json!("absent source line")
            )])]));
            invoke_blocked(&f, &spec, Some((&sentinel, &f.source.join("src/lib.rs"))));
        },
    );
}
