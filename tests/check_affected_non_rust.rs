//! SPEC-20261125-check-affected-non-rust: in a repository without Rust code `check affected`
//! plans no cargo step, runs the checks the project profile declares and answers `not_run`, never
//! `PASS`, when it declares none. Every case builds a temporary git repository and a temporary
//! slot folder; the real HOME, the real tools and the machine's heavy slots are not used.
// C-977: the declared checks of this file are `sh -c` commands; on the Windows runner they ended 2
// (the cause was not read there), so the tests that need one to pass are `cfg(unix)` and their
// helpers may sit unused on Windows.
#![cfg_attr(windows, allow(dead_code))]
mod common;
use common::git::{git, git_ok};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A profile as the interview writes it, with the declared checks given as `(id, command)`.
fn profile(checks: &[(&str, &str)]) -> String {
    let rows: Vec<Value> = checks
        .iter()
        .map(|(id, command)| serde_json::json!({"id": id, "command": command}))
        .collect();
    serde_json::json!({
        "schema_version": 2, "project_id": "demo", "purpose": "A small web app",
        "tools": ["TypeScript"], "development_methods": ["TDD"], "hosts": ["claude"],
        "checks": rows,
    })
    .to_string()
}

/// A repository holding `base` files, one commit on top of it that writes `changed`, and the
/// range between them.
struct Repo {
    dir: tempfile::TempDir,
    range: String,
}

impl Repo {
    fn new(base: &[(&str, &str)], changed: &[(&str, &str)]) -> Repo {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        put(p, "README.md", "x\n");
        for (rel, text) in base {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base_sha = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        for (rel, text) in changed {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        Repo {
            dir,
            range: format!("{base_sha}..{head}"),
        }
    }

    /// The repository the interview's TypeScript project would be: no `Cargo.toml`, no `.rs`.
    fn web(profile_text: Option<&str>) -> Repo {
        Repo::stack(
            &[
                ("package.json", "{}\n"),
                ("src/index.ts", "export const a = 1;\n"),
            ],
            "src/index.ts",
            profile_text,
        )
    }

    /// A repository of the `base` files whose one change rewrites `source`, with the profile
    /// `profile_text` when it is given.
    fn stack(base: &[(&str, &str)], source: &str, profile_text: Option<&str>) -> Repo {
        let mut files = base.to_vec();
        if let Some(text) = profile_text {
            files.push((".moai/project.yaml", text));
        }
        Repo::new(&files, &[(source, "export const a = 2;\n")])
    }

    /// The same repository with one more commit that deletes `rel`; the range keeps its base.
    fn removing(mut self, rel: &str) -> Repo {
        let p = self.dir.path();
        git_ok(p, &["rm", "-q", rel]);
        git_ok(p, &["commit", "-q", "-m", "remove"]);
        let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        let base = self.range.split("..").next().unwrap();
        self.range = format!("{base}..{head}");
        self
    }

    fn root(&self) -> PathBuf {
        self.dir.path().to_path_buf()
    }
}

fn slot_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(
        d.path().join("limits.json"),
        r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    )
    .unwrap();
    d
}

/// The command's whole answer: `(ok, result or error)`.
fn affected(repo: &Repo, extra: &[&str]) -> (bool, Value) {
    affected_in(repo, extra, &[])
}

/// [`affected`] with more variables in the command's environment.
fn affected_in(repo: &Repo, extra: &[&str], envs: &[(&str, &str)]) -> (bool, Value) {
    let home = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args(["check", "affected", &repo.range, "--dir"])
        .arg(repo.root())
        .args(extra)
        .envs(envs.iter().copied())
        .env("HOME", home.path())
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: Value = serde_json::from_str(text.lines().next().unwrap_or(""))
        .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
    let ok = v["ok"] == Value::Bool(true);
    (
        ok,
        if ok {
            v["result"].clone()
        } else {
            v["error"].clone()
        },
    )
}

fn list(repo: &Repo) -> Value {
    let (ok, r) = affected(repo, &["--list"]);
    assert!(ok, "{r}");
    r
}

/// A run with its own slot folder; the slot folder lives as long as the call.
fn run(repo: &Repo) -> Value {
    let slots = slot_dir();
    let (ok, r) = affected(repo, &["--slot-dir", &slots.path().to_string_lossy()]);
    assert!(ok, "{r}");
    r
}

fn labels(r: &Value) -> Vec<String> {
    r["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("no steps in {r}"))
        .iter()
        .map(|s| s["label"].as_str().unwrap().to_string())
        .collect()
}

fn summary_file(r: &Value) -> String {
    let out = Path::new(r["out"].as_str().unwrap());
    fs::read_to_string(out.join("summary.txt")).unwrap()
}

/// A run with a fake `cargo` first on `PATH` that logs its arguments and exits 0, so a repository
/// with cargo runs without a toolchain: `(the answer, the fake's call log)`.
#[cfg(unix)]
fn run_with_cargo(repo: &Repo) -> (Value, String) {
    let tools = tempfile::tempdir().unwrap();
    common::write_executable(
        &tools.path().join("cargo"),
        "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/calls.log\"\nexit 0\n",
    );
    let git_dir = common::git::git_executable()
        .parent()
        .unwrap()
        .to_path_buf();
    let path = common::git::path_env_with(&[tools.path(), &git_dir]);
    let slots = slot_dir();
    let (ok, r) = affected_in(
        repo,
        &["--slot-dir", &slots.path().to_string_lossy()],
        &[
            ("PATH", &path),
            ("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0"),
        ],
    );
    assert!(ok, "{r}");
    let calls = fs::read_to_string(tools.path().join("calls.log")).unwrap_or_default();
    (r, calls)
}

/// Whether the summary line of the answer holds `word`.
fn says(r: &Value, word: &str) -> bool {
    r["summary"].as_str().unwrap().split(' ').any(|w| w == word)
}

/// A profile as the interview writes it, without `checks`.
fn unchecked_profile() -> String {
    serde_json::json!({
        "schema_version": 2, "project_id": "demo", "purpose": "A small web app",
        "tools": ["TypeScript"], "development_methods": ["TDD"], "hosts": ["claude"],
    })
    .to_string()
}

const DECLARED: &[(&str, &str)] = &[("lint", "echo lint"), ("test", "echo test")];

// SPEC-20261221-declared-checks-with-rust AC-10 (REQ-16): the help states the five-line rule of the
// stack and names the two summary words for what no step verified.
#[test]
fn help_names_the_stack_rule() {
    let home = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args(["check", "affected", "--help"])
        .env("HOME", home.path())
        .env_remove("MOAI_HOME")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success());
    let help = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for needle in [
        "1. A `Cargo.toml` at the top folder and `checks`: the cargo steps, then the declared checks.",
        "2. A `Cargo.toml` at the top folder and no `checks`: the cargo steps only.",
        "3. No `Cargo.toml` at the top folder and `checks`: the declared checks only, also when a `.rs` file is tracked.",
        "4. No `Cargo.toml` at the top folder, no `checks`, and a tracked `.rs` file or a git that cannot answer: the cargo steps only.",
        "5. Anything else: nothing is verified and the result is `not_run`.",
        "`rust=not_run`",
        "`declared=unreadable`",
    ] {
        assert!(
            help.contains(needle),
            "the help does not say `{needle}`: {help}"
        );
    }
}

// AC-1 (REQ-1, REQ-2): no cargo step; one `sh -c` step per declared check, in the declared order.
#[test]
fn a_repository_without_rust_plans_no_cargo_step() {
    let repo = Repo::web(Some(&profile(DECLARED)));
    let r = list(&repo);
    assert_eq!(
        labels(&r),
        ["diff_check", "check:lint", "check:test"],
        "{r}"
    );
    assert_eq!(r["rust_targets"], serde_json::json!([]), "{r}");
    let steps = r["steps"].as_array().unwrap();
    assert_eq!(
        steps[1]["command"],
        serde_json::json!(["sh", "-c", "echo lint"])
    );
    assert_eq!(
        steps[2]["command"],
        serde_json::json!(["sh", "-c", "echo test"])
    );
    assert_eq!(steps[0]["heavy"], Value::Bool(false));
    assert_eq!(steps[1]["heavy"], Value::Bool(true));
    assert_eq!(steps[2]["heavy"], Value::Bool(true));
}

// AC-2 (REQ-2, REQ-6): the checks run in the repository's top folder and give a PASS receipt.
#[test]
#[cfg(unix)]
fn the_declared_checks_run_in_order_and_give_the_receipt() {
    let repo = Repo::web(Some(&profile(&[
        ("where", "pwd -P"),
        ("then", "echo second"),
    ])));
    let r = run(&repo);
    assert_eq!(r["result"], "PASS", "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.ends_with(" check=0 result=PASS"), "{line}");
    assert_eq!(summary_file(&r), format!("{line}\n"));
    assert_eq!(
        labels(&r),
        ["diff_check", "check:where", "check:then"],
        "{r}"
    );
    let log = fs::read_to_string(r["steps"][1]["log"].as_str().unwrap()).unwrap();
    let top = fs::canonicalize(repo.root()).unwrap();
    assert_eq!(log.trim(), top.to_string_lossy(), "the check ran elsewhere");
}

// AC-3 (REQ-4): with `--keep-going` a failing check fails the run and the next check still runs.
#[test]
#[cfg(unix)]
fn a_failed_declared_check_fails_the_run() {
    let repo = Repo::web(Some(&profile(&[
        ("lint", "exit 3"),
        ("test", "echo after"),
    ])));
    let slots = slot_dir();
    let (ok, r) = affected(
        &repo,
        &[
            "--slot-dir",
            &slots.path().to_string_lossy(),
            "--keep-going",
        ],
    );
    assert!(ok, "{r}");
    assert_eq!(r["result"], "FAIL", "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" check=3 "), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    assert_eq!(r["steps"][1]["exit"], 3, "{r}");
    assert_eq!(
        r["steps"][2]["exit"], 0,
        "the later check must still run: {r}"
    );
    assert_eq!(summary_file(&r), format!("{line}\n"));
}

// AC-3 (REQ-4): without `--keep-going` a failing check stops the run: the next check is skipped.
#[test]
#[cfg(unix)]
fn a_failed_declared_check_stops_the_next_check_by_default() {
    let repo = Repo::web(Some(&profile(&[
        ("lint", "exit 3"),
        ("test", "echo after"),
    ])));
    let r = run(&repo);
    assert_eq!(r["result"], "FAIL", "{r}");
    assert_eq!(labels(&r), ["diff_check", "check:lint"], "{r}");
    assert_eq!(r["steps"][1]["exit"], 3, "{r}");
    assert_eq!(r["skipped"], serde_json::json!(["check:test"]), "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.ends_with(" stopped_at=check result=FAIL"), "{line}");
    assert_eq!(summary_file(&r), format!("{line}\n"));
}

// AC-4 (REQ-3, REQ-6): no profile, a profile that cannot be read and a profile without `checks`
// all answer `not_run`, never PASS, name the next step and start no cargo step.
#[test]
fn no_declared_check_answers_not_run_with_the_next_step() {
    let cases: [(&str, Option<String>); 3] = [
        ("no profile", None),
        ("a broken profile", Some("{ not json".to_string())),
        ("a profile without checks", Some(unchecked_profile())),
    ];
    for (what, text) in cases {
        let repo = Repo::web(text.as_deref());
        let r = run(&repo);
        assert_eq!(r["result"], "not_run", "{what}: {r}");
        let line = r["summary"].as_str().unwrap();
        assert!(line.ends_with(" result=not_run"), "{what}: {line}");
        assert!(!line.contains("result=PASS"), "{what}: {line}");
        assert_eq!(summary_file(&r), format!("{line}\n"), "{what}");
        assert_eq!(labels(&r), ["diff_check"], "{what}: {r}");
        let next = r["not_run"]["next"].as_str().unwrap_or_default();
        assert!(
            next.contains("checks") && next.contains(".moai/project.yaml"),
            "{what}: the next step names the key and the file: {next}"
        );
        assert!(
            r["not_run"]["reason"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "{what}: {r}"
        );
        let l = list(&repo);
        assert_eq!(labels(&l), ["diff_check"], "{what}: {l}");
    }
}

// AC-5 (REQ-4): a cheap step that fails is FAIL even when no check is declared.
#[test]
fn a_failed_cheap_step_is_fail_not_not_run() {
    let repo = Repo::new(
        &[("package.json", "{}\n"), ("src/index.ts", "a\n")],
        &[("src/index.ts", "a \n")],
    );
    let r = run(&repo);
    assert_eq!(r["result"], "FAIL", "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.ends_with(" result=FAIL"), "{line}");
    assert!(line.contains(" diff_check=2 "), "{line}");
}

// AC-6 (REQ-5), and SPEC-20261221-declared-checks-with-rust AC-3 (REQ-6): `Cargo.toml` alone and a
// `.rs` file with no declared check keep the Rust steps.
/// One case: what it shows, the base files `(path, text)` and the one file the change writes.
type RustCase<'a> = (&'a str, Vec<(&'a str, &'a str)>, (&'a str, &'a str));

#[test]
fn a_rust_repository_keeps_its_steps() {
    let unchecked = unchecked_profile();
    let cases: [RustCase; 3] = [
        (
            "Cargo.toml only",
            vec![("Cargo.toml", "[package]\nname = \"a\"\n")],
            ("notes.md", "b\n"),
        ),
        (
            "a .rs file only",
            vec![("src/lib.rs", "// a\n")],
            ("src/lib.rs", "// b\n"),
        ),
        (
            "a nested .rs file and a profile without checks",
            vec![
                ("crates/a/src/lib.rs", "// a\n"),
                (".moai/project.yaml", &unchecked),
            ],
            ("crates/a/src/lib.rs", "// b\n"),
        ),
    ];
    for (what, base, change) in cases {
        let repo = Repo::new(&base, &[change]);
        let r = list(&repo);
        assert_eq!(
            labels(&r),
            ["diff_check", "fmt", "clippy", "test"],
            "{what}: {r}"
        );
    }
}

// SPEC-20261204-check-affected-defaults REQ-9 (leader decision of the S2 slice): the answer names
// the stack and the detected languages, and a non-Rust run is never reused: there is no toolchain
// fingerprint to key it on, so the answer says reuse is off and the checks run again.
#[test]
#[cfg(unix)]
fn a_non_rust_run_names_its_stack_and_is_never_reused() {
    let repo = Repo::web(Some(&profile(DECLARED)));
    let listed = list(&repo);
    assert_eq!(listed["stack"], "declared", "{listed}");
    let detected = listed["detected"].as_array().cloned().unwrap_or_default();
    assert!(!detected.is_empty(), "package.json is detected: {listed}");

    for turn in ["first", "second"] {
        let r = run(&repo);
        assert_eq!(r["result"], "PASS", "{turn}: {r}");
        assert_eq!(r["stack"], "declared", "{turn}: {r}");
        assert_eq!(r["detected"], listed["detected"], "{turn}: {r}");
        let why = r["reuse_off"].as_str().unwrap_or_default();
        assert!(
            why.starts_with("reuse off: no toolchain fingerprint for "),
            "{turn}: {r}"
        );
        assert!(
            why.contains(detected[0].as_str().unwrap()),
            "{turn}: names the language: {r}"
        );
        assert!(
            labels(&r).contains(&"check:test".to_string()),
            "{turn}: the declared check ran: {r}"
        );
        assert!(r["rerun_of"].is_null(), "{turn}: nothing is cited: {r}");
    }
}

// SPEC-20261204-check-affected-defaults REQ-9 (decision 12735): each representative adapter is
// named from its own manifest, and the command that runs is the one the user declared, never one
// invented for the language.
#[test]
fn each_adapter_is_named_from_its_manifest_and_runs_only_the_declared_command() {
    let declared = profile(&[("test", "echo test")]);
    for (manifest, text, source, language) in [
        ("package.json", "{}\n", "src/index.js", "javascript"),
        ("tsconfig.json", "{}\n", "src/index.ts", "typescript"),
        ("go.mod", "module demo\n", "main.go", "go"),
        (
            "pyproject.toml",
            "[project]\nname = \"demo\"\n",
            "app.py",
            "python",
        ),
    ] {
        let repo = Repo::stack(
            &[(manifest, text), (source, "a\n")],
            source,
            Some(&declared),
        );
        let r = list(&repo);
        assert_eq!(r["stack"], "declared", "{manifest}: {r}");
        let detected: Vec<String> = r["detected"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str())
                    .map(str::to_lowercase)
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            detected.iter().any(|l| l == language),
            "{manifest} names {language}: {r}"
        );
        assert_eq!(labels(&r), ["diff_check", "check:test"], "{manifest}: {r}");
    }
}

const MANIFEST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"a\"\n");
const CARGO_STEPS: [&str; 4] = ["diff_check", "fmt", "clippy", "test"];
const BOTH: [&str; 6] = [
    "diff_check",
    "fmt",
    "clippy",
    "test",
    "check:lint",
    "check:test",
];

/// A repository with a root `Cargo.toml` and the profile `profile_text`; the one change rewrites
/// `src/a.ts`. The run's own `target/` folder is ignored.
fn with_manifest(profile_text: Option<&str>) -> Repo {
    Repo::stack(
        &[
            MANIFEST,
            (".gitignore", "target/\n"),
            ("src/a.ts", "export const a = 1;\n"),
        ],
        "src/a.ts",
        profile_text,
    )
}

// SPEC-20261221-declared-checks-with-rust AC-2 (REQ-1, REQ-2, REQ-3): with a root `Cargo.toml` and
// declared checks both run, the cargo steps first; a failing declared check fails the run although
// every cargo step passed.
#[test]
#[cfg(unix)]
fn root_manifest_runs_both() {
    let repo = with_manifest(Some(&profile(DECLARED)));
    let l = list(&repo);
    assert_eq!(labels(&l), BOTH, "{l}");
    assert_eq!(l["stack"], "rust+declared", "{l}");
    let (r, calls) = run_with_cargo(&repo);
    assert_eq!(r["result"], "PASS", "{r}");
    assert_eq!(labels(&r), BOTH, "{r}");
    assert!(calls.contains("clippy"), "{calls}");
    assert!(!says(&r, "declared=unreadable"), "{r}");
    assert!(!says(&r, "rust=not_run"), "{r}");

    let repo = with_manifest(Some(&profile(&[("lint", "echo lint"), ("test", "exit 3")])));
    let (r, _) = run_with_cargo(&repo);
    assert_eq!(r["result"], "FAIL", "{r}");
    assert_eq!(labels(&r), BOTH, "{r}");
    for i in 0..5 {
        assert_eq!(r["steps"][i]["exit"], 0, "step {i}: {r}");
    }
    assert_eq!(r["steps"][5]["exit"], 3, "{r}");
}

// SPEC-20261221-declared-checks-with-rust AC-4 (REQ-7, REQ-18): an unreadable profile keeps the
// cargo steps, is named in the summary line and does not fail the run by itself; a missing profile
// is not named.
#[test]
#[cfg(unix)]
fn an_unreadable_profile_keeps_cargo_and_says_so() {
    for (text, named) in [(Some("{ not json"), true), (None, false)] {
        let repo = with_manifest(text);
        let (r, _) = run_with_cargo(&repo);
        assert_eq!(r["result"], "PASS", "{r}");
        assert_eq!(labels(&r), CARGO_STEPS, "{r}");
        assert_eq!(says(&r, "declared=unreadable"), named, "{r}");
    }
}

// SPEC-20261221-declared-checks-with-rust AC-5 (REQ-8), the blocking half: a range that deletes the
// root `Cargo.toml` keeps the cargo steps, with declared checks and without.
#[test]
fn deleted_manifest_keeps_cargo() {
    let repo = with_manifest(Some(&profile(DECLARED))).removing("Cargo.toml");
    let l = list(&repo);
    assert_eq!(labels(&l), BOTH, "{l}");
    let repo = Repo::new(&[MANIFEST], &[("notes.md", "b\n")]).removing("Cargo.toml");
    let l = list(&repo);
    assert_eq!(labels(&l), CARGO_STEPS, "{l}");
}

// The allowing half: with no root `Cargo.toml` on either side and no `.rs`, only the declared
// checks run and the line names no skipped Rust.
#[test]
#[cfg(unix)]
fn never_a_manifest_runs_declared_only() {
    let repo = Repo::web(Some(&profile(DECLARED)));
    let r = run(&repo);
    assert_eq!(r["result"], "PASS", "{r}");
    assert_eq!(
        labels(&r),
        ["diff_check", "check:lint", "check:test"],
        "{r}"
    );
    assert!(!says(&r, "rust=not_run"), "{r}");
}

// SPEC-20261221-declared-checks-with-rust AC-6 (REQ-9): a mixed repository reads no reuse record
// and writes none, so the second run of the same range runs its declared checks again.
#[test]
#[cfg(unix)]
fn a_mixed_run_is_never_reused() {
    let repo = with_manifest(Some(&profile(DECLARED)));
    for turn in ["first", "second"] {
        let (r, _) = run_with_cargo(&repo);
        assert_eq!(r["result"], "PASS", "{turn}: {r}");
        assert_eq!(labels(&r), BOTH, "{turn}: {r}");
        assert!(r["reused_of"].is_null(), "{turn}: {r}");
        assert!(
            !r["summary"].as_str().unwrap().contains("reused_of="),
            "{turn}: {r}"
        );
        assert_eq!(
            r["reuse_off"], "reuse off: declared checks are not keyed by the toolchain fingerprint",
            "{turn}: {r}"
        );
    }
}

// SPEC-20261221-declared-checks-with-rust AC-1 (REQ-4, REQ-5): a repository with no root
// `Cargo.toml` that declares checks plans the declared steps only, whatever Rust it holds below the
// top folder, and its summary line says that no Rust step ran (GitHub #3270).
const NESTED_RS: (&str, &str) = ("native/src/main.rs", "fn main() {}\n");
const NESTED_MANIFEST: (&str, &str) = ("crates/a/Cargo.toml", "[package]\nname = \"a\"\n");

/// A repository with no root `Cargo.toml` that holds `nested` beside `src/a.ts`, with a profile
/// that declares `checks`; the one change rewrites `src/a.ts`.
fn nested_rust(nested: (&str, &str), checks: &[(&str, &str)]) -> Repo {
    Repo::stack(
        &[nested, ("src/a.ts", "export const a = 1;\n")],
        "src/a.ts",
        Some(&profile(checks)),
    )
}

/// The plan holds the declared steps only; the run passes and its summary line says `rust=not_run`.
#[cfg(unix)]
fn assert_runs_declared_only(nested: (&str, &str)) {
    let repo = nested_rust(
        nested,
        &[("lint", "echo lint"), ("typecheck", "echo typecheck")],
    );
    let planned = ["diff_check", "check:lint", "check:typecheck"];
    let l = list(&repo);
    assert_eq!(labels(&l), planned, "{l}");
    let r = run(&repo);
    assert_eq!(r["result"], "PASS", "{r}");
    assert_eq!(labels(&r), planned, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.split(' ').any(|w| w == "rust=not_run"), "{line}");
    assert_eq!(summary_file(&r), format!("{line}\n"));
}

#[test]
#[cfg(unix)]
fn nested_rs_runs_declared() {
    assert_runs_declared_only(NESTED_RS);
}

#[test]
#[cfg(unix)]
fn nested_manifest_runs_declared() {
    assert_runs_declared_only(NESTED_MANIFEST);
}

// The blocking half of the pair: a failing declared check fails the run. The plan is asserted
// first, so a FAIL that came from a cargo step cannot stand in for the declared one.
#[test]
#[cfg(unix)]
fn nested_declared_failure_fails() {
    let repo = nested_rust(NESTED_RS, &[("lint", "echo lint"), ("typecheck", "exit 3")]);
    let planned = ["diff_check", "check:lint", "check:typecheck"];
    let l = list(&repo);
    assert_eq!(labels(&l), planned, "{l}");
    let r = run(&repo);
    assert_eq!(r["result"], "FAIL", "{r}");
    assert_eq!(labels(&r), planned, "{r}");
    assert_eq!(r["steps"][2]["exit"], 3, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.ends_with(" result=FAIL"), "{line}");
}
