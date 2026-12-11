//! Rust port of the Python module `tests/mutate_gitlink_test.py` (10
//! `def test_` methods; SPEC-20261210-rust-mutate REQ-2): the gitlink
//! cleanliness contracts. A tracked gitlink whose child repository holds any
//! hidden state — a dirty file under `ignore=all`/`dirty`, a child-only HEAD
//! commit, a removed or staged index entry, untracked bytes, hidden index
//! flags, a nested gitlink — must end in a `blocked` report before cargo ever
//! spawns, with every parent and child byte, raw index, HEAD, ref and config
//! unchanged; a clean initialized child and an empty uninitialized gitlink
//! are allowed; a clone-side poison blocks restoration and the next mutation.
//!
//! Altitude moves, the way the sibling modules document theirs:
//! - Python drove `tools/mutate.py` as a subprocess under
//!   `run_with_progress_budget`; this port calls [`runner::run_cli`] in
//!   process and asserts the report object the CLI would print. The watchdog
//!   is test scaffolding, not runner behaviour.
//! - Python composed the module over `mutate_test.MutationCLI`; this module
//!   builds the same fixture itself (the source-safety module's shape) and
//!   borrows the one cargo-protocol fake, [`FAKE_CARGO`], from the pipeline
//!   module. The clone-poison case rewrites that fake the way Python did: one
//!   line inserted before the mode switch, nothing else changed.
//! - Python's per-state `subTest` loops are plain loops over fresh fixtures
//!   whose assertion messages carry the state.
//! - Each test owns process `cwd`/env surgery, so every test re-execs this
//!   harness with only itself selected (one process per test, the parent pins
//!   the child's own `1 passed;` summary so a vacuous selection fails).
//! - The Windows `.bat` shim of the Python poison case has no counterpart:
//!   the module is unix-only like its siblings and the release run measures
//!   Windows (SPEC AC-4).

#![cfg(unix)]

use crate::mutate_compiler_test::which;
use crate::mutate_test::FAKE_CARGO;
use crate::runner;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const OLD: &str = "pub fn answer() -> u32 { 41 }";
const NEW: &str = "pub fn answer() -> u32 { 42 }";
const OTHER_LINE: &str = "pub fn other() -> u32 { 9 }";
const COMMITTED_BYTES: &[u8] = b"COMMITTED SYNTHETIC SUBMODULE\n";
const HIDDEN_BYTES: &[u8] = b"UNCOMMITTED SYNTHETIC BYTES\n";
const SENTINEL_BYTES: &[u8] = b"external bytes must survive\n";

/// The re-exec marker distinguishing an isolated child harness from the
/// parent that spawned it.
const ISOLATION_MARKER: &str = "MUTATE_GITLINK_ISOLATED";

/// One test owns process `cwd`/env surgery, so it runs in a re-exec of this
/// harness with only itself selected (see the module docs). The filter is the
/// harness's full test path — with `--exact` a bare function name matches
/// nothing — and the parent pins the child's `1 passed;` summary.
fn isolated(name: &str, body: fn()) {
    if std::env::var_os(ISOLATION_MARKER).is_some() {
        body();
        return;
    }
    let full = format!("mutate_gitlink_test::{name}");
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

/// Python `self.git(case, *args, cwd=…)`: a fixture git call with the fixture's
/// config isolation. `--no-optional-locks` keeps every readback from
/// refreshing either source index as a side effect. Returns stdout.
fn git(dir: &Path, args: &[&str]) -> Vec<u8> {
    let mut cmd = std::process::Command::new(moai_cli::program::resolve("git"));
    cmd.args([
        "--no-optional-locks",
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
    out.stdout
}

fn git_text(dir: &Path, args: &[&str]) -> String {
    String::from_utf8(git(dir, args)).unwrap()
}

fn mutation_with(changes: &[(&str, Value)]) -> Value {
    let mut value = json!({"id": "answer", "file": "src/lib.rs", "old": OLD, "new": NEW,
                           "targets": [{"kind": "lib"}]});
    let object = value.as_object_mut().unwrap();
    for (key, change) in changes {
        object.insert((*key).to_string(), change.clone());
    }
    value
}

fn spec_of(mutations: Vec<Value>) -> Value {
    json!({"schema_version": 1, "mutations": mutations})
}

/// Python `MutationCLI` as a Rust fixture (the source-safety module's shape):
/// the committed minimal project, the sentinel, the pipeline module's fake
/// cargo first on the run window's PATH, and the pre-created
/// `source/target/mutation-cargo`.
struct GitlinkFixture {
    _dir: tempfile::TempDir,
    base: PathBuf,
    source: PathBuf,
    bin: PathBuf,
    log: PathBuf,
    sentinel: PathBuf,
    /// The PATH the run window installs (fixture bin first).
    path_value: String,
    /// The `CARGO_TARGET_DIR` the run window installs.
    cargo_target: String,
    /// Python `case.spec`.
    spec: Value,
}

fn fixture() -> GitlinkFixture {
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

    // The fake cargo: a regular executable file (never a symlink), delegating
    // its one sibling call back to the real tool like the pipeline module's.
    let real_cargo = which("cargo").expect("real cargo is required to build the fake");
    write_cargo(
        &bin,
        &FAKE_CARGO.replace("__REAL_CARGO__", &real_cargo.to_string_lossy()),
    );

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
    git(&source, &["init", "-q"]);
    git(&source, &["config", "user.name", "Fixture"]);
    git(
        &source,
        &["config", "user.email", "fixture@example.invalid"],
    );
    git(&source, &["add", "."]);
    git(&source, &["commit", "-qm", "fixture"]);

    let outer_path = std::env::var("PATH").unwrap_or_default();

    GitlinkFixture {
        _dir: dir,
        path_value: format!("{}:{outer_path}", bin.display()),
        cargo_target: source
            .join("target/mutation-cargo")
            .to_string_lossy()
            .into_owned(),
        spec: spec_of(vec![mutation_with(&[])]),
        base,
        source,
        bin,
        log,
        sentinel,
    }
}

fn write_cargo(bin: &Path, script: &str) {
    std::fs::write(bin.join("cargo"), script).unwrap();
    std::fs::set_permissions(bin.join("cargo"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

impl GitlinkFixture {
    /// The fake cargo's invocation counter (Python `len(case.calls())`).
    fn calls_len(&self) -> usize {
        match std::fs::read_to_string(&self.log) {
            Ok(text) => text.trim().parse().unwrap_or(0),
            Err(_) => 0,
        }
    }

    /// Python `child_repository`: a real child repository with one commit,
    /// returning its HEAD id.
    fn child_repository(&self, path: &Path) -> String {
        std::fs::create_dir(path).unwrap();
        git(path, &["init", "-q"]);
        git(path, &["config", "user.name", "Fixture"]);
        git(path, &["config", "user.email", "fixture@example.invalid"]);
        std::fs::write(path.join("lib.rs"), COMMITTED_BYTES).unwrap();
        git(path, &["add", "lib.rs"]);
        git(path, &["commit", "-qm", "synthetic gitlink child"]);
        git_text(path, &["rev-parse", "HEAD"]).trim().to_string()
    }

    /// Python `attach_gitlink`: track `name` as a gitlink of `parent`.
    fn attach_gitlink(&self, parent: &Path, name: &str, oid: &str, ignore: &str) {
        std::fs::write(
            parent.join(".gitmodules"),
            format!("[submodule \"{name}\"]\n\tpath = {name}\n\turl = file:///synthetic/unused\n"),
        )
        .unwrap();
        git(parent, &["add", ".gitmodules"]);
        git(
            parent,
            &["update-index", "--add", "--cacheinfo", "160000", oid, name],
        );
        git(parent, &["commit", "-qm", "synthetic tracked gitlink"]);
        git(
            parent,
            &["config", &format!("submodule.{name}.ignore"), ignore],
        );
        assert_eq!(
            git_text(parent, &["ls-files", "--stage", "--", name]),
            format!("160000 {oid} 0\t{name}\n")
        );
    }

    fn initialized_child(&self, ignore: &str) -> PathBuf {
        let child = self.source.join("vendor");
        let oid = self.child_repository(&child);
        self.attach_gitlink(&self.source, "vendor", &oid, ignore);
        child
    }

    fn uninitialized_child(&self) -> PathBuf {
        // Obtain a real commit ID without initializing/fetching the gitlink.
        let oid = self.child_repository(&self.base.join("synthetic-child"));
        let child = self.source.join("vendor");
        std::fs::create_dir(&child).unwrap();
        self.attach_gitlink(&self.source, "vendor", &oid, "all");
        assert!(!child.join(".git").exists());
        child
    }
}

/// The physical payload of one walked entry: a directory (Python's `None`),
/// a regular file's bytes, or a symlink's target.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Payload {
    Directory,
    Bytes(Vec<u8>),
    Link(Vec<u8>),
}

type Tree = BTreeMap<String, (u32, Payload)>;

/// Python `literal_tree`: entries observed with lstat semantics; a symlink is
/// recorded, never recursed into. With `source` the `.git` entries and the
/// top-level `target` are skipped (the metadata snapshot covers the former,
/// the latter is cargo output).
fn literal_tree(root: &Path, source: bool) -> Tree {
    let mut entries = Tree::new();
    visit(root, "", source, &mut entries);
    entries
}

fn visit(directory: &Path, prefix: &str, source: bool, entries: &mut Tree) {
    for child in std::fs::read_dir(directory).unwrap() {
        let child = child.unwrap();
        let leaf = child.file_name().to_string_lossy().into_owned();
        if source && (leaf == ".git" || (prefix.is_empty() && leaf == "target")) {
            continue;
        }
        let name = format!("{prefix}{leaf}");
        let meta = child.metadata().unwrap();
        let mode = meta.permissions().mode();
        let kind = meta.file_type();
        if kind.is_symlink() {
            let target = std::fs::read_link(child.path()).unwrap();
            entries.insert(
                name,
                (
                    mode,
                    Payload::Link(target.to_string_lossy().into_owned().into_bytes()),
                ),
            );
        } else if kind.is_dir() {
            entries.insert(name.clone(), (mode, Payload::Directory));
            visit(&child.path(), &format!("{name}/"), source, entries);
        } else {
            assert!(kind.is_file(), "{name} is not a regular file");
            entries.insert(
                name,
                (mode, Payload::Bytes(std::fs::read(child.path()).unwrap())),
            );
        }
    }
}

/// One repository's raw metadata (Python's `snapshot` rows).
#[derive(Debug, PartialEq, Eq)]
struct RepositoryState {
    raw: Vec<(&'static str, Option<Vec<u8>>)>,
    refs: Tree,
    head: Vec<u8>,
    show_ref: Vec<u8>,
    ls_files: Vec<u8>,
    status: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    source_tree: Tree,
    repositories: Vec<(PathBuf, RepositoryState)>,
}

fn snapshot(f: &GitlinkFixture, repositories: &[&Path]) -> Snapshot {
    let mut states = Vec::new();
    for repository in repositories {
        let git_dir = repository.join(".git");
        let raw = ["index", "HEAD", "config", "packed-refs"]
            .iter()
            .map(|name| (*name, std::fs::read(git_dir.join(name)).ok()))
            .collect();
        states.push((
            repository.to_path_buf(),
            RepositoryState {
                raw,
                refs: literal_tree(&git_dir.join("refs"), false),
                head: git(repository, &["rev-parse", "HEAD"]),
                show_ref: git(repository, &["show-ref"]),
                ls_files: git(repository, &["ls-files", "--stage", "-v", "-z"]),
                status: git(
                    repository,
                    &["status", "--porcelain=v1", "--untracked-files=all"],
                ),
            },
        ));
    }
    Snapshot {
        source_tree: literal_tree(&f.source, true),
        repositories: states,
    }
}

/// The env/cwd surgery record: everything `set` touched is restored on drop,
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

/// Python `invoke`: write the spec, snapshot parent and children, run
/// `run_cli` from the source cwd with the run window installed, and pin the
/// byte-preservation contract before the caller asserts anything else.
fn invoke(f: &GitlinkFixture, children: &[&Path], label: &str) -> (i32, Value) {
    let spec_path = f.base.join("gitlink-spec.json");
    std::fs::write(&spec_path, serde_json::to_string(&f.spec).unwrap()).unwrap();
    let mut repositories: Vec<&Path> = vec![f.source.as_path()];
    repositories.extend(children);
    let before = snapshot(f, &repositories);
    let (report, code) = {
        let mut guard = EnvGuard::enter();
        guard.set("PATH", &f.path_value);
        guard.set("MUTATION_LOG", &f.log.display().to_string());
        guard.set("SENTINEL", &f.sentinel.display().to_string());
        guard.set("FAKE_MODE", "killed");
        guard.set("CARGO_TARGET_DIR", &f.cargo_target);
        std::env::set_current_dir(&f.source).expect("enter the source cwd");
        runner::run_cli(&[
            "--spec".to_string(),
            spec_path.to_string_lossy().into_owned(),
        ])
    };
    // Preserve literal evidence even when a dirty source is wrongly accepted.
    assert_eq!(
        snapshot(f, &repositories),
        before,
        "{label}: runner changed parent/child bytes, raw indexes, HEADs, refs or config"
    );
    assert_eq!(
        std::fs::read(&f.sentinel).unwrap(),
        SENTINEL_BYTES,
        "{label}: external bytes must survive"
    );
    assert_eq!(report["schema_version"], 1, "{label}: report: {report}");
    (code, report)
}

fn assert_blocked(f: &GitlinkFixture, children: &[&Path], label: &str) {
    let (code, report) = invoke(f, children, label);
    assert_ne!(code, 0, "{label}: report: {report}");
    assert_eq!(report["status"], "blocked", "{label}: report: {report}");
    assert!(
        report["errors"]
            .as_array()
            .is_some_and(|errors| !errors.is_empty()),
        "{label}: report: {report}"
    );
    assert_eq!(
        f.calls_len(),
        0,
        "{label}: dirty gitlink source reached Cargo"
    );
}

fn assert_allowed(f: &GitlinkFixture, children: &[&Path]) {
    let (code, report) = invoke(f, children, "allowed");
    assert_eq!(code, 0, "report: {report}");
    assert_eq!(report["status"], "completed", "report: {report}");
    assert_eq!(report["errors"], json!([]), "report: {report}");
    assert_eq!(report["source_unchanged"], true, "report: {report}");
    assert_eq!(f.calls_len(), 1);
    assert_eq!(report["mutations"][0]["restored"], true, "report: {report}");
    assert_eq!(
        report["mutations"][0]["targets"][0]["status"], "FAILED",
        "report: {report}"
    );
}

#[test]
fn dirty_child_hidden_by_ignore_all_is_blocked_without_cargo() {
    isolated(
        "dirty_child_hidden_by_ignore_all_is_blocked_without_cargo",
        || {
            let f = fixture();
            let child = f.initialized_child("all");
            std::fs::write(child.join("lib.rs"), HIDDEN_BYTES).unwrap();
            assert_eq!(
                git(
                    &f.source,
                    &["status", "--porcelain=v1", "--untracked-files=all"]
                ),
                b""
            );
            assert!(git_text(
                &f.source,
                &["status", "--porcelain=v1", "--ignore-submodules=none"]
            )
            .contains("vendor"));
            assert!(git_text(&child, &["status", "--porcelain=v1"]).contains("lib.rs"));
            assert_blocked(&f, &[&child], "ignore=all");
        },
    );
}

#[test]
fn visible_dirty_child_is_blocked_without_cargo() {
    isolated("visible_dirty_child_is_blocked_without_cargo", || {
        let f = fixture();
        let child = f.initialized_child("none");
        std::fs::write(child.join("lib.rs"), HIDDEN_BYTES).unwrap();
        assert!(git_text(&f.source, &["status", "--porcelain=v1"]).contains("vendor"));
        assert_blocked(&f, &[&child], "ignore=none");
    });
}

#[test]
fn clean_initialized_child_is_allowed_without_source_changes() {
    isolated(
        "clean_initialized_child_is_allowed_without_source_changes",
        || {
            let f = fixture();
            let child = f.initialized_child("all");
            assert_eq!(git(&child, &["status", "--porcelain=v1"]), b"");
            assert_allowed(&f, &[&child]);
        },
    );
}

#[test]
fn child_head_index_staged_and_untracked_changes_are_blocked() {
    isolated(
        "child_head_index_staged_and_untracked_changes_are_blocked",
        || {
            for state in ["head", "index", "staged", "untracked"] {
                let f = fixture();
                let child = f.initialized_child("all");
                match state {
                    "head" => {
                        std::fs::write(child.join("lib.rs"), HIDDEN_BYTES).unwrap();
                        git(&child, &["add", "lib.rs"]);
                        git(&child, &["commit", "-qm", "child-only commit"]);
                        assert_eq!(git(&child, &["status", "--porcelain=v1"]), b"");
                    }
                    "index" => {
                        // Keep HEAD and physical bytes intact; remove only the
                        // index entry.
                        git(&child, &["update-index", "--force-remove", "lib.rs"]);
                        assert_eq!(
                            std::fs::read(child.join("lib.rs")).unwrap(),
                            COMMITTED_BYTES
                        );
                    }
                    "staged" => {
                        std::fs::write(child.join("lib.rs"), HIDDEN_BYTES).unwrap();
                        git(&child, &["add", "lib.rs"]);
                    }
                    _ => std::fs::write(child.join("user-note"), HIDDEN_BYTES).unwrap(),
                }
                assert_eq!(git(&f.source, &["status", "--porcelain=v1"]), b"");
                assert_blocked(&f, &[&child], state);
            }
        },
    );
}

#[test]
fn dirty_child_hidden_by_ignore_dirty_is_blocked_without_cargo() {
    isolated(
        "dirty_child_hidden_by_ignore_dirty_is_blocked_without_cargo",
        || {
            let f = fixture();
            let child = f.initialized_child("dirty");
            std::fs::write(child.join("lib.rs"), HIDDEN_BYTES).unwrap();
            assert_eq!(git(&f.source, &["status", "--porcelain=v1"]), b"");
            assert_blocked(&f, &[&child], "ignore=dirty");
        },
    );
}

#[test]
fn hidden_child_index_flags_are_blocked_without_rewriting_index() {
    isolated(
        "hidden_child_index_flags_are_blocked_without_rewriting_index",
        || {
            let flags: [&[&str]; 3] = [
                &["--assume-unchanged"],
                &["--skip-worktree"],
                &["--assume-unchanged", "--skip-worktree"],
            ];
            for flag_set in flags {
                for changed in [false, true] {
                    let label = format!("flags={flag_set:?} changed={changed}");
                    let f = fixture();
                    let child = f.initialized_child("none");
                    for flag in flag_set {
                        git(&child, &["update-index", flag, "lib.rs"]);
                    }
                    if changed {
                        std::fs::write(child.join("lib.rs"), HIDDEN_BYTES).unwrap();
                    }
                    assert_eq!(git(&child, &["status", "--porcelain=v1"]), b"", "{label}");
                    assert_eq!(
                        git(
                            &f.source,
                            &["status", "--porcelain=v1", "--ignore-submodules=none"]
                        ),
                        b"",
                        "{label}"
                    );
                    assert_blocked(&f, &[&child], &label);
                }
            }
        },
    );
}

#[test]
fn nested_gitlink_hidden_bytes_are_blocked_without_cargo() {
    isolated(
        "nested_gitlink_hidden_bytes_are_blocked_without_cargo",
        || {
            let f = fixture();
            let child = f.source.join("vendor");
            f.child_repository(&child);
            let nested = child.join("nested");
            let nested_oid = f.child_repository(&nested);
            f.attach_gitlink(&child, "nested", &nested_oid, "all");
            let child_oid = git_text(&child, &["rev-parse", "HEAD"]).trim().to_string();
            f.attach_gitlink(&f.source, "vendor", &child_oid, "all");
            git(&nested, &["update-index", "--assume-unchanged", "lib.rs"]);
            std::fs::write(nested.join("lib.rs"), HIDDEN_BYTES).unwrap();
            assert_eq!(git(&nested, &["status", "--porcelain=v1"]), b"");
            assert_eq!(git(&child, &["status", "--porcelain=v1"]), b"");
            assert_eq!(git(&f.source, &["status", "--porcelain=v1"]), b"");
            assert_blocked(&f, &[&child, &nested], "nested");
        },
    );
}

#[test]
fn empty_uninitialized_gitlink_is_allowed_as_metadata_only() {
    isolated(
        "empty_uninitialized_gitlink_is_allowed_as_metadata_only",
        || {
            let f = fixture();
            let child = f.uninitialized_child();
            assert_allowed(&f, &[]);
            assert_eq!(
                std::fs::read_dir(&child).unwrap().count(),
                0,
                "runner initialized the gitlink"
            );
        },
    );
}

#[test]
fn nonempty_uninitialized_gitlink_is_blocked_without_cargo() {
    isolated(
        "nonempty_uninitialized_gitlink_is_blocked_without_cargo",
        || {
            let f = fixture();
            let child = f.uninitialized_child();
            std::fs::write(child.join("lib.rs"), HIDDEN_BYTES).unwrap();
            assert_eq!(git(&f.source, &["status", "--porcelain=v1"]), b"");
            assert_blocked(&f, &[], "nonempty uninitialized");
            assert!(!child.join(".git").exists());
        },
    );
}

#[test]
fn clone_gitlink_poison_blocks_restoration_and_next_mutation() {
    isolated(
        "clone_gitlink_poison_blocks_restoration_and_next_mutation",
        || {
            let mut f = fixture();
            let child = f.uninitialized_child();
            f.spec["mutations"]
                .as_array_mut()
                .unwrap()
                .push(mutation_with(&[
                    ("id", json!("other")),
                    ("old", json!(OTHER_LINE)),
                    ("new", json!("pub fn other() -> u32 { 8 }")),
                ]));
            // Only this fixture's Cargo collaborator poisons the clone. The
            // shared fake is unchanged except for one inserted line, and it
            // still records real clone state.
            let marker = "mode=${FAKE_MODE-killed}";
            assert_eq!(FAKE_CARGO.matches(marker).count(), 1);
            let poisoned = FAKE_CARGO.replace(
                marker,
                &format!(
                    "printf 'UNCOMMITTED CLONE GITLINK BYTES\\n' > \"$p/vendor/clone-note\"\n{marker}"
                ),
            );
            let real_cargo = which("cargo").expect("real cargo is required to build the fake");
            write_cargo(
                &f.bin,
                &poisoned.replace("__REAL_CARGO__", &real_cargo.to_string_lossy()),
            );
            let (code, report) = invoke(&f, &[], "clone poison");
            assert_ne!(code, 0, "report: {report}");
            assert_eq!(report["status"], "blocked", "report: {report}");
            assert_eq!(report["source_unchanged"], true, "report: {report}");
            assert!(
                report["errors"]
                    .as_array()
                    .is_some_and(|errors| !errors.is_empty()),
                "report: {report}"
            );
            assert_eq!(
                f.calls_len(),
                1,
                "runner continued after clone gitlink poison"
            );
            assert_eq!(
                report["mutations"].as_array().unwrap().len(),
                1,
                "report: {report}"
            );
            let mutation = &report["mutations"][0];
            assert_eq!(mutation["restored"], false, "report: {report}");
            assert_ne!(mutation["restore_diff_exit"], 0, "report: {report}");
            let workspace = PathBuf::from(report["workspace"].as_str().unwrap());
            assert_eq!(
                std::fs::read(workspace.join("vendor/clone-note")).unwrap(),
                b"UNCOMMITTED CLONE GITLINK BYTES\n"
            );
            assert_eq!(
                std::fs::read_dir(&child).unwrap().count(),
                0,
                "clone poison reached source gitlink"
            );
        },
    );
}
