//! `tools/local_check.sh` driven by stub `cargo`/`rustfmt`/`rustc` tools in
//! temporary git repositories (SPEC-20261208-python-test-port REQ-1). The Python module this
//! port replaces (`tests/local_check_test.py`) is deleted in the same slice. The stubs record
//! the commands they saw, so the tests pin the step list (the script and CI cannot drift
//! apart), the final line's format, the dirty-tree rule and the stop-at-first-failure rule.
//! No real cargo build ever runs here.
//!
//! The default mode checks a candidate (the head merged with the latest tip of the base
//! branch) and prints the long line; `LOCAL_CHECK_MODE=in-place` (CI) keeps the short line.
//! The in-place tests run in a temporary git repository; the candidate tests run against a
//! bare origin and a clone in temporary folders, with a temporary HOME. Runs start in a
//! process group of their own, and the run guard signals only that group (REQ-5).

#![cfg(unix)]

mod common;

use common::CleanEnv as _;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write as _,
    os::unix::{
        fs::{symlink, PermissionsExt as _},
        process::CommandExt as _,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tempfile::TempDir;

/// The base branch candidate mode merges onto.
const BASE_BRANCH: &str = "v2026.11.0";

/// Last resort for a script that never exits; never a performance limit. Every command the
/// script starts is a stub that exits at once or a local git operation.
const RUN_GUARD: Duration = Duration::from_secs(120);

/// rustfmt rewrites this to `fn misformatted() -> u8 {\n    1\n}`.
const MISFORMATTED: &str = "\nfn   misformatted( )->u8{1}\n";

/// The steps of the CI `check` job (.github/workflows/ci.yml, "Check set"), in the order the
/// script must run them, as the `step` lines print them.
const CI_LINUX_STEPS: [(&str, &str); 7] = [
    ("fetch", "cargo fetch --locked"),
    (
        "test",
        // The test filter slot is empty when MOAI_LOCAL_CHECK_TEST_FILTER is unset, which
        // leaves two spaces before the redirect.
        "bash -c RUST_MIN_STACK=8388608 cargo nextest run --offline --locked --no-fail-fast  2>&1 | tee ci-test.log; exit \"${PIPESTATUS[0]}\"",
    ),
    (
        "doctest",
        "bash -c RUST_MIN_STACK=8388608 cargo test --offline --locked --doc 2>&1 | tee ci-doctest.log; exit \"${PIPESTATUS[0]}\"",
    ),
    ("clippy", "cargo clippy --offline --locked --all-targets -- -D warnings"),
    (
        "fmt",
        "bash -c git ls-files -z -- \"*.rs\" \":!src/ops/*\" \":!experiments/*\" | xargs -0 -n 40 rustfmt --check --edition 2021",
    ),
    ("fmt-ops", "bash -c rustfmt --check --edition 2021 src/ops/*.rs"),
    ("diff-check", "git diff --check BASE...HEAD"),
];

/// One stub behind `cargo` and `rustfmt`: records the command and where it ran,
/// refuses the `#3062` shape (a rule the base branch adds that a head cannot know), and
/// exits 1 when the command names the fail label.
const STUB_BODY: &str = r#"#!/bin/sh
echo "{NAME} $*" >> "{CALLS}"
printf '%s\t%s\t%s\t%s\n' "$(pwd -P)" "$(git rev-parse 'HEAD^{tree}' 2>/dev/null)" "$(git rev-parse 'HEAD^1' 2>/dev/null)" "$(git rev-parse 'HEAD^2' 2>/dev/null)" >> "{WHERE}"
if [ -f rule_forbids_forbidden.txt ] && [ -f forbidden.txt ]; then
  echo 'rule: forbidden.txt must not exist' >&2; exit 1
fi
case "{NAME} $*" in *'{FAIL}'*) exit 1;; esac
exit 0
"#;

/// The stub `rustc`: prints the given version, or a fixed one.
const RUSTC_BODY: &str = r#"#!/bin/sh
if [ -n "${STUB_RUSTC_OUT+x}" ]; then
  printf '%s\n' "$STUB_RUSTC_OUT"; exit "${STUB_RUSTC_EXIT:-0}"
fi
echo 'rustc 1.99.0 (stub 2026-01-01)'
"#;

/// A stub `moai` offering `heavy-slot-acquire`: it records its arguments and runs the
/// command after `--`, or exits 75 (the slot's refusal) when STUB_SLOT_REFUSE is set.
const MOAI_BODY: &str = r#"#!/bin/sh
[ "$1 $2" = 'heavy-slot-acquire --help' ] && exit 0
echo "$*" >> "{SLOT_CALLS}"
[ -n "${STUB_SLOT_REFUSE:-}" ] && exit 75
while [ "$#" -gt 0 ] && [ "$1" != -- ]; do shift; done
shift
exec "$@"
"#;

fn executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The committed script under test; every fixture copies it into its own fake repository.
fn script_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/local_check.sh")
}

fn write_stubs(bin: &Path, calls: &Path, where_file: &Path, fail_label: Option<&str>) {
    let fail = fail_label.unwrap_or("@none@");
    for name in ["cargo", "rustfmt"] {
        let body = STUB_BODY
            .replace("{NAME}", name)
            .replace("{CALLS}", &calls.to_string_lossy())
            .replace("{WHERE}", &where_file.to_string_lossy())
            .replace("{FAIL}", fail);
        executable(&bin.join(name), &body);
    }
    executable(&bin.join("rustc"), RUSTC_BODY);
}

/// One git call with the fixture identity and a temporary HOME; fails the test on error.
fn git_in(cwd: &Path, home: &Path, args: &[&str]) -> String {
    let out = common::git::command()
        .args(args)
        .current_dir(cwd)
        .clean_env()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {:?} in {}: {}",
        args,
        cwd.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn lines_of(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn where_rows_at(where_file: &Path) -> Vec<Vec<String>> {
    lines_of(where_file)
        .iter()
        .map(|line| line.split('\t').map(str::to_string).collect())
        .collect()
}

/// The last non-blank line: where the machine-readable result line lives.
fn last_line(text: &str) -> &str {
    text.lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
}

fn is_hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ`, exactly 20 characters.
fn is_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'Z'
        && (0..19)
            .all(|i| i == 4 || i == 7 || i == 10 || i == 13 || i == 16 || b[i].is_ascii_digit())
}

/// The short in-place line: column 0, single spaces, 40 lowercase hex, optional `dirty=1`.
fn short_line_is_valid(line: &str) -> bool {
    let tokens: Vec<&str> = line.split(' ').collect();
    if tokens.len() != 5 && tokens.len() != 6 {
        return false;
    }
    if tokens[0] != "local-check:" {
        return false;
    }
    let Some(head) = tokens[1].strip_prefix("head=") else {
        return false;
    };
    if !is_hex(head, 40) {
        return false;
    }
    let Some(result) = tokens[2].strip_prefix("result=") else {
        return false;
    };
    if result != "pass" && result != "fail" {
        return false;
    }
    let rest: &[&str] = if tokens.len() == 6 {
        if tokens[3] != "dirty=1" {
            return false;
        }
        &tokens[4..]
    } else {
        &tokens[3..]
    };
    if rest[0] != "cmd=tools/local_check.sh" {
        return false;
    }
    let Some(at) = rest[1].strip_prefix("at=") else {
        return false;
    };
    is_timestamp(at)
}

/// The fields of the long candidate-mode line, as src/gate.rs `parse_local_check_evidence`
/// reads them.
struct LongLine {
    head: String,
    result: String,
    base: String,
    tree: String,
    script: String,
    rustc: String,
    run: String,
    #[allow(dead_code)] // kept for the parser's symmetry with the gate's fields
    at: String,
}

fn parse_long_line(line: &str) -> Option<LongLine> {
    let tokens: Vec<&str> = line.split(' ').collect();
    if tokens.len() != 10 {
        return None;
    }
    if tokens[0] != "local-check:" {
        return None;
    }
    let head = tokens[1].strip_prefix("head=")?;
    if !is_hex(head, 40) {
        return None;
    }
    let result = tokens[2].strip_prefix("result=")?;
    if result != "pass" && result != "fail" {
        return None;
    }
    let base = tokens[3].strip_prefix("base=")?;
    if !is_hex(base, 40) && base != "none" {
        return None;
    }
    let tree = tokens[4].strip_prefix("tree=")?;
    if !is_hex(tree, 40) && tree != "none" {
        return None;
    }
    let script = tokens[5].strip_prefix("script=")?;
    if !is_hex(script, 40) {
        return None;
    }
    let rustc = tokens[6].strip_prefix("rustc=")?;
    if !(1..=32).contains(&rustc.len())
        || !rustc
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'+' || b == b'-')
    {
        return None;
    }
    let run = tokens[7].strip_prefix("run=")?;
    if !is_hex(run, 12) {
        return None;
    }
    if tokens[8] != "cmd=tools/local_check.sh" {
        return None;
    }
    let at = tokens[9].strip_prefix("at=")?;
    if !is_timestamp(at) {
        return None;
    }
    Some(LongLine {
        head: head.to_string(),
        result: result.to_string(),
        base: base.to_string(),
        tree: tree.to_string(),
        script: script.to_string(),
        rustc: rustc.to_string(),
        run: run.to_string(),
        at: at.to_string(),
    })
}

/// The parser plus the gate's rules for `none` (P1 parser): a pass never has a `none`
/// base or tree, a `none` base has a `none` tree, and any `none` is a fail.
fn long_fields(line: &str) -> LongLine {
    let fields =
        parse_long_line(line).unwrap_or_else(|| panic!("not a long local-check line: {line:?}"));
    if fields.result == "pass" {
        assert_ne!(fields.base, "none", "{line}");
        assert_ne!(fields.tree, "none", "{line}");
    }
    if fields.base == "none" {
        assert_eq!(fields.tree, "none", "{line}");
    }
    if fields.base == "none" || fields.tree == "none" {
        assert_eq!(fields.result, "fail", "{line}");
    }
    fields
}

/// The `step <label>: <command>` lines of one run, in order.
fn steps_of(stdout: &str) -> Vec<(String, String)> {
    stdout
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("step ")?;
            let (label, command) = rest.split_once(':')?;
            Some((
                label.to_string(),
                command.strip_prefix(' ').unwrap_or(command).to_string(),
            ))
        })
        .collect()
}

fn steps_expected(range: std::ops::Range<usize>) -> Vec<(String, String)> {
    CI_LINUX_STEPS[range]
        .iter()
        .map(|(label, command)| (label.to_string(), command.to_string()))
        .collect()
}

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Spawns `cmd` in a process group of its own, waits under the run guard and returns the
/// captured output. The guard kills only the group the test created (REQ-5).
fn finish_run(mut cmd: Command, root: &Path) -> Run {
    let out_path = root.join("stdout");
    let err_path = root.join("stderr");
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(fs::File::create(&out_path).unwrap())
        .stderr(fs::File::create(&err_path).unwrap())
        .process_group(0)
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN_GUARD {
            // SAFETY: kill(2) hits only the process group this test created for the child.
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            let _ = child.wait();
            panic!("run guard: the script outlived {RUN_GUARD:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    Run {
        code: status.code(),
        stdout: fs::read_to_string(out_path).unwrap(),
        stderr: fs::read_to_string(err_path).unwrap(),
    }
}

/// A temporary git repository holding a copy of the script, with stub tools on PATH.
struct FakeRepo {
    _tmp: TempDir,
    root: PathBuf,
    repo: PathBuf,
    bin: PathBuf,
    calls: PathBuf,
    slot_calls: PathBuf,
}

impl FakeRepo {
    fn new(fail_label: Option<&str>, slot: bool) -> Self {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let repo = root.join("repo");
        fs::create_dir_all(repo.join("tools")).unwrap();
        fs::copy(script_source(), repo.join("tools/local_check.sh")).unwrap();
        fs::write(repo.join("README.md"), "one\n").unwrap();
        // as the repository's own
        fs::write(repo.join(".gitignore"), "*.log\n").unwrap();
        // one tracked .rs file, so the batched fmt step's xargs runs rustfmt with a real
        // path on every flavor (BSD xargs skips an empty input; GNU runs it with none)
        fs::create_dir_all(repo.join("src")).unwrap();
        fs::write(repo.join("src/lib.rs"), "pub fn one() -> u32 {\n    1\n}\n").unwrap();
        for args in [
            &["init", "-q"][..],
            &["add", "-A"][..],
            &["commit", "-q", "-m", "one"][..],
        ] {
            git_in(&repo, &root, args);
        }
        fs::write(repo.join("README.md"), "one\ntwo\n").unwrap();
        for args in [&["add", "-A"][..], &["commit", "-q", "-m", "two"][..]] {
            git_in(&repo, &root, args);
        }
        let calls = root.join("calls");
        let bin = root.join("bin");
        fs::create_dir(&bin).unwrap();
        write_stubs(&bin, &calls, &root.join("where"), fail_label);
        let slot_calls = root.join("slot_calls");
        if slot {
            let body = MOAI_BODY.replace("{SLOT_CALLS}", &slot_calls.to_string_lossy());
            executable(&bin.join("moai"), &body);
        }
        Self {
            _tmp: tmp,
            root,
            repo,
            bin,
            calls,
            slot_calls,
        }
    }

    /// Runs the script with `extra` over the fixture environment; a `None` value removes
    /// the variable (an unset HOME is not an empty one). The in-place mode is the default,
    /// as these tests pin the in-place behaviour (CI's); candidate has its own class.
    fn run(&self, extra: &[(&str, Option<&str>)]) -> Run {
        let mut cmd = Command::new("/bin/bash");
        cmd.arg(self.repo.join("tools/local_check.sh"))
            .current_dir(&self.root)
            .clean_env()
            .env("PATH", format!("{}:/usr/bin:/bin", self.bin.display()))
            .env("LC_ALL", "C")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid");
        if !extra.iter().any(|(key, _)| *key == "HOME") {
            cmd.env("HOME", &self.root);
        }
        if !extra.iter().any(|(key, _)| *key == "LOCAL_CHECK_MODE") {
            cmd.env("LOCAL_CHECK_MODE", "in-place");
        }
        for (key, value) in extra {
            match value {
                Some(value) => {
                    cmd.env(key, value);
                }
                None => {
                    cmd.env_remove(key);
                }
            }
        }
        finish_run(cmd, &self.root)
    }

    fn recorded(&self) -> Vec<String> {
        lines_of(&self.calls)
    }

    fn slot_recorded(&self) -> Vec<String> {
        lines_of(&self.slot_calls)
    }

    fn head(&self) -> String {
        git_in(&self.repo, &self.root, &["rev-parse", "HEAD"])
    }
}

/// A dry run with the old base overrides set, as the step-list pins read it.
fn dry_steps(repo: &FakeRepo, extra: &[(&str, Option<&str>)]) -> Run {
    let mut all: Vec<(&str, Option<&str>)> = vec![
        ("LOCAL_CHECK_DRY_RUN", Some("1")),
        ("LOCAL_CHECK_BASE", Some("BASE")),
        ("LOCAL_CHECK_DIFF_HEAD", Some("HEAD")),
    ];
    all.extend_from_slice(extra);
    let run = repo.run(&all);
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    run
}

#[test]
fn local_check_matches_the_ci_linux_steps() {
    // AC20: the script's steps are the CI linux steps (labels, commands, order).
    let repo = FakeRepo::new(None, false);
    let run = dry_steps(&repo, &[]);
    assert_eq!(steps_of(&run.stdout), steps_expected(0..7));
}

#[test]
fn real_run_executes_the_same_steps_in_order() {
    let repo = FakeRepo::new(None, false);
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert_eq!(
        repo.recorded(),
        [
            "cargo fetch --locked",
            "cargo nextest run --offline --locked --no-fail-fast",
            "cargo test --offline --locked --doc",
            "cargo clippy --offline --locked --all-targets -- -D warnings",
            "rustfmt --check --edition 2021 src/lib.rs",
            // No src/ops/ in the fake repository, so bash passes the pattern through as is.
            "rustfmt --check --edition 2021 src/ops/*.rs",
        ]
    );
}

/// SPEC-20261119-ci-check-set-legs (C-20): LOCAL_CHECK_LEG splits the CI check set into two
/// parallel jobs per target. Unset or empty keeps the full set in today's order; `nextest`
/// runs exactly fetch, test, doctest; `rest` exactly fetch, clippy, fmt, fmt-ops,
/// diff-check; any other value refuses (exit 2) before any step runs, printing no
/// `local-check:` line. The stop-at-first-failure and keep-going rules hold inside a leg
/// exactly as in the full set.
#[test]
fn an_unset_or_empty_leg_runs_todays_full_set_in_order() {
    for leg_extra in [
        Vec::<(&str, Option<&str>)>::new(),
        vec![("LOCAL_CHECK_LEG", Some(""))],
    ] {
        let repo = FakeRepo::new(None, false);
        // The legs are CI's (in-place under GITHUB_ACTIONS); these pins speak from the runner.
        let mut extra = vec![("GITHUB_ACTIONS", Some("true"))];
        extra.extend(leg_extra);
        let run = dry_steps(&repo, &extra);
        assert_eq!(steps_of(&run.stdout), steps_expected(0..7));
    }
}

#[test]
fn the_nextest_leg_runs_exactly_fetch_test_doctest() {
    let repo = FakeRepo::new(None, false);
    let run = dry_steps(
        &repo,
        &[
            ("GITHUB_ACTIONS", Some("true")),
            ("LOCAL_CHECK_LEG", Some("nextest")),
        ],
    );
    assert_eq!(steps_of(&run.stdout), steps_expected(0..3));
}

#[test]
fn the_rest_leg_runs_exactly_the_other_five_steps() {
    let repo = FakeRepo::new(None, false);
    let run = dry_steps(
        &repo,
        &[
            ("GITHUB_ACTIONS", Some("true")),
            ("LOCAL_CHECK_LEG", Some("rest")),
        ],
    );
    let mut expected = steps_expected(0..1);
    expected.extend(steps_expected(3..7));
    assert_eq!(steps_of(&run.stdout), expected);
}

#[test]
fn an_unknown_leg_refuses_with_exit_2_before_any_step() {
    for value in ["both", "NEXTEST", "nextest rest", "0", "nextest,rest"] {
        let repo = FakeRepo::new(None, false);
        let run = repo.run(&[("LOCAL_CHECK_LEG", Some(value))]);
        assert_eq!(run.code, Some(2), "{value}: {}{}", run.stdout, run.stderr);
        assert!(
            run.stderr.contains("LOCAL_CHECK_LEG"),
            "{value}: {}",
            run.stderr
        );
        // Refused before any stage: no step line ran and no result line was printed.
        assert!(!run.stdout.contains("step "), "{value}");
        assert!(!run.stdout.contains("local-check:"), "{value}");
    }
}

/// SPEC-20261212-release-ci-time REQ-21: `MOAI_LOCAL_CHECK_PARTITION=slice:k/N` splits the test
/// step of the nextest leg into buckets. The test step passes it to nextest as `--partition`,
/// and the doctest step runs in bucket 1 only, once per target.
#[test]
fn local_check_partition_reaches_nextest_and_only_bucket_one_runs_the_doctests() {
    for (value, doctest) in [
        ("slice:1/3", true),
        ("slice:2/3", false),
        ("slice:3/3", false),
    ] {
        let repo = FakeRepo::new(None, false);
        let run = dry_steps(
            &repo,
            &[
                ("GITHUB_ACTIONS", Some("true")),
                ("LOCAL_CHECK_LEG", Some("nextest")),
                ("MOAI_LOCAL_CHECK_PARTITION", Some(value)),
            ],
        );
        let steps = steps_of(&run.stdout);
        let labels: Vec<&str> = steps.iter().map(|(label, _)| label.as_str()).collect();
        let want: &[&str] = if doctest {
            &["fetch", "test", "doctest"]
        } else {
            &["fetch", "test"]
        };
        assert_eq!(labels, want, "{value}: {}", run.stdout);
        let test = &steps[1].1;
        assert!(
            test.contains(&format!("--partition {value} 2>&1")),
            "{value}: {test}"
        );
    }
}

/// A run without the value keeps today's test command byte for byte (no `--partition`).
#[test]
fn local_check_partition_unset_leaves_the_test_command_unchanged() {
    let repo = FakeRepo::new(None, false);
    let run = dry_steps(
        &repo,
        &[
            ("GITHUB_ACTIONS", Some("true")),
            ("LOCAL_CHECK_LEG", Some("nextest")),
        ],
    );
    assert_eq!(steps_of(&run.stdout), steps_expected(0..3));
    assert!(!run.stdout.contains("--partition"), "{}", run.stdout);
}

#[test]
fn local_check_partition_refuses_a_bad_value_with_exit_2_before_any_step() {
    for value in [
        "slice:0/3",
        "slice:4/3",
        "slice:1/0",
        "slice:01/3",
        "slice:1/1000",
        "count:1/3",
        "hash:1/3",
        "slice:1/3 ",
        "slice:1",
        "1/3",
        "slice:1/3;ls",
    ] {
        let repo = FakeRepo::new(None, false);
        let run = repo.run(&[
            ("GITHUB_ACTIONS", Some("true")),
            ("LOCAL_CHECK_LEG", Some("nextest")),
            ("MOAI_LOCAL_CHECK_PARTITION", Some(value)),
        ]);
        assert_eq!(run.code, Some(2), "{value}: {}{}", run.stdout, run.stderr);
        assert!(
            run.stderr.contains("MOAI_LOCAL_CHECK_PARTITION"),
            "{value}: {}",
            run.stderr
        );
        assert!(!run.stdout.contains("step "), "{value}");
        assert!(!run.stdout.contains("local-check:"), "{value}");
    }
}

/// A partition is a CI value of the nextest leg: without the leg, with another leg, outside
/// CI, or in candidate mode it refuses, so a local run can never read as a full-set pass.
#[test]
fn local_check_partition_refuses_outside_the_nextest_leg_in_ci() {
    type Env<'a> = Vec<(&'a str, Option<&'a str>)>;
    let cases: [(&str, Env); 4] = [
        ("no leg", vec![("GITHUB_ACTIONS", Some("true"))]),
        (
            "rest leg",
            vec![
                ("GITHUB_ACTIONS", Some("true")),
                ("LOCAL_CHECK_LEG", Some("rest")),
            ],
        ),
        ("outside CI", vec![("LOCAL_CHECK_LEG", Some("nextest"))]),
        (
            "candidate mode",
            vec![
                ("GITHUB_ACTIONS", Some("true")),
                ("LOCAL_CHECK_LEG", Some("nextest")),
                ("LOCAL_CHECK_MODE", Some("candidate")),
            ],
        ),
    ];
    for (name, mut extra) in cases {
        extra.push(("MOAI_LOCAL_CHECK_PARTITION", Some("slice:1/2")));
        let repo = FakeRepo::new(None, false);
        let run = repo.run(&extra);
        assert_eq!(run.code, Some(2), "{name}: {}{}", run.stdout, run.stderr);
        assert!(!run.stdout.contains("step "), "{name}");
        assert!(!run.stdout.contains("local-check:"), "{name}");
    }
}

/// Leader repair N1 (2026-11-19): candidate mode prints the evidence line a gate reads as a
/// full-set pass, so a one-leg run must never get there. Any set leg value refuses before
/// any stage, with no result line — while in-place mode (CI) keeps it.
#[test]
fn a_leg_is_refused_in_candidate_mode() {
    for leg in ["nextest", "rest"] {
        let repo = FakeRepo::new(None, false);
        let run = repo.run(&[
            ("LOCAL_CHECK_MODE", Some("candidate")),
            ("LOCAL_CHECK_LEG", Some(leg)),
        ]);
        assert_eq!(run.code, Some(2), "{leg}: {}{}", run.stdout, run.stderr);
        assert!(run.stderr.contains("LOCAL_CHECK_LEG"), "{leg}");
        assert!(run.stderr.contains("full set"), "{leg}");
        assert!(!run.stdout.contains("step "), "{leg}");
        assert!(!run.stdout.contains("local-check:"), "{leg}");
    }
}

/// Slice 4 (audit record 1): in-place mode prints a pass line too, so a local one-leg run
/// (no GITHUB_ACTIONS) must refuse before any stage — on CI (GITHUB_ACTIONS=true) the legs
/// keep running, which the tests below pin.
#[test]
fn a_leg_is_refused_in_local_in_place_mode() {
    for leg in ["nextest", "rest"] {
        let repo = FakeRepo::new(None, false);
        let run = repo.run(&[("LOCAL_CHECK_LEG", Some(leg))]);
        assert_eq!(run.code, Some(2), "{leg}: {}{}", run.stdout, run.stderr);
        assert!(run.stderr.contains("LOCAL_CHECK_LEG"), "{leg}");
        assert!(run.stderr.contains("full set"), "{leg}");
        assert!(!run.stdout.contains("step "), "{leg}");
        assert!(!run.stdout.contains("local-check:"), "{leg}");
    }
}

#[test]
fn a_leg_ignores_the_other_legs_failure() {
    // The nextest leg's `test` step failing must not touch the rest leg (they are separate
    // CI jobs), and vice versa.
    for (leg, fail_label) in [("rest", "cargo nextest"), ("nextest", "cargo clippy")] {
        let repo = FakeRepo::new(Some(fail_label), false);
        let run = repo.run(&[
            ("LOCAL_CHECK_LEG", Some(leg)),
            ("GITHUB_ACTIONS", Some("true")),
        ]);
        assert_eq!(run.code, Some(0), "{leg}: {}{}", run.stdout, run.stderr);
    }
}

#[test]
fn a_leg_stops_at_its_own_first_failure_and_keep_going_runs_all_of_it() {
    let repo = FakeRepo::new(Some("cargo clippy"), false);
    let run = repo.run(&[
        ("LOCAL_CHECK_LEG", Some("rest")),
        ("GITHUB_ACTIONS", Some("true")),
    ]);
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(
        repo.recorded(),
        [
            "cargo fetch --locked",
            "cargo clippy --offline --locked --all-targets -- -D warnings",
        ]
    );
    let repo2 = FakeRepo::new(Some("cargo clippy"), false);
    let run2 = repo2.run(&[
        ("LOCAL_CHECK_LEG", Some("rest")),
        ("GITHUB_ACTIONS", Some("true")),
        ("LOCAL_CHECK_KEEP_GOING", Some("1")),
    ]);
    assert_eq!(run2.code, Some(1), "{}{}", run2.stdout, run2.stderr);
    // Every rest step ran (diff-check is `git`, so the stub log holds the other four).
    assert_eq!(
        repo2.recorded(),
        [
            "cargo fetch --locked",
            "cargo clippy --offline --locked --all-targets -- -D warnings",
            "rustfmt --check --edition 2021 src/lib.rs",
            "rustfmt --check --edition 2021 src/ops/*.rs",
        ]
    );
}

/// Only the three heavy cargo steps (test, doctest, clippy) wait in a heavy slot, with the
/// default limit and name; the light steps never do. SPEC-20261210-drop-python-check-step
/// removed the python slot and the unittest step with it, so no slot line carries `--dir`.
#[test]
fn only_the_three_cargo_steps_use_the_heavy_slot() {
    let repo = FakeRepo::new(None, true);
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    let slot = repo.slot_recorded();
    assert_eq!(slot.len(), 3, "{slot:?}"); // test, doctest, clippy
    assert!(
        slot.iter()
            .all(|l| l
                .starts_with("heavy-slot-acquire --max 3 --min-free-gb 50 --name local-check -- ")),
        "{slot:?}"
    );
    assert!(
        slot.iter().all(|l| !l.contains(" --dir ")),
        "no python slot folder is left: {slot:?}"
    );
    // The commands still ran inside the slot.
    assert!(
        repo.recorded()
            .iter()
            .any(|l| l.starts_with("cargo clippy ")),
        "{:?}",
        repo.recorded()
    );
}

#[test]
fn the_slot_limit_and_name_can_be_set() {
    let repo = FakeRepo::new(None, true);
    repo.run(&[
        ("MOAI_HEAVY_SLOT_MAX", Some("5")),
        ("MOAI_HEAVY_SLOT_NAME", Some("lane-7")),
    ]);
    let slot = repo.slot_recorded();
    assert_eq!(slot.len(), 3, "{slot:?}");
    assert!(
        slot.iter()
            .all(|l| l.starts_with("heavy-slot-acquire --max 5 --min-free-gb 50 --name lane-7 -- ")),
        "{slot:?}"
    );
}

/// An unset or empty HOME never stops the script: the slot arguments do not read it.
#[test]
fn an_unset_or_empty_home_never_stops_the_script() {
    for (label, extra) in [
        ("unset", vec![("HOME", None)]),
        ("empty", vec![("HOME", Some(""))]),
    ] {
        let repo = FakeRepo::new(None, true);
        let run = repo.run(&extra);
        assert_eq!(run.code, Some(0), "{label}: {}{}", run.stdout, run.stderr);
        assert!(
            !run.stderr.contains("unbound variable"),
            "{label}: {}",
            run.stderr
        );
        assert!(
            short_line_is_valid(last_line(&run.stdout)),
            "{}",
            run.stdout
        );
    }
}

#[test]
fn a_refusal_of_a_heavy_step_fails_the_run_with_its_exit_code() {
    let repo = FakeRepo::new(None, true);
    let run = repo.run(&[
        ("STUB_SLOT_REFUSE", Some("1")),
        ("LOCAL_CHECK_KEEP_GOING", Some("1")),
    ]);
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert!(run.stderr.contains("step test: exit 75"), "{}", run.stderr);
    assert!(
        last_line(&run.stdout).contains(" result=fail "),
        "{}",
        run.stdout
    );
    // The refused heavy steps never ran their commands; the light ones did.
    assert!(
        !repo
            .recorded()
            .iter()
            .any(|l| l.starts_with("cargo nextest")),
        "{:?}",
        repo.recorded()
    );
}

#[test]
fn without_the_slot_command_the_steps_run_directly() {
    let repo = FakeRepo::new(None, false);
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(repo.slot_recorded().is_empty());
    assert!(
        repo.recorded()
            .iter()
            .any(|l| l.starts_with("cargo nextest run --offline --locked --no-fail-fast")),
        "{:?}",
        repo.recorded()
    );
}

#[test]
fn dry_run_prints_the_line_and_never_a_pass() {
    // A dry run checked nothing, so its line says fail and no cargo runs.
    let repo = FakeRepo::new(None, false);
    let run = repo.run(&[("LOCAL_CHECK_DRY_RUN", Some("1"))]);
    let line = last_line(&run.stdout);
    assert!(short_line_is_valid(line), "{line}");
    assert!(
        line.contains(&format!("head={} result=fail cmd=", repo.head())),
        "{line}"
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert_eq!(repo.recorded(), Vec::<String>::new());
}

#[test]
fn clean_pass_prints_one_pass_line_for_head() {
    let repo = FakeRepo::new(None, false);
    let run = repo.run(&[]);
    let line = last_line(&run.stdout);
    assert!(short_line_is_valid(line), "{line}");
    assert!(
        line.contains(&format!(
            "head={} result=pass cmd=tools/local_check.sh at=",
            repo.head()
        )),
        "{line}"
    );
    assert_eq!(
        run.stdout
            .lines()
            .filter(|l| l.starts_with("local-check:"))
            .count(),
        1
    );
}

#[test]
fn dirty_tree_is_a_fail_with_dirty_flag() {
    // (c) a tree with uncommitted changes is not the HEAD being checked.
    for change in ["modified", "untracked"] {
        let repo = FakeRepo::new(None, false);
        if change == "modified" {
            fs::write(repo.repo.join("README.md"), "changed\n").unwrap();
        } else {
            fs::write(repo.repo.join("new.txt"), "x\n").unwrap();
        }
        for extra in [
            Vec::<(&str, Option<&str>)>::new(),
            vec![("LOCAL_CHECK_DRY_RUN", Some("1"))],
        ] {
            let run = repo.run(&extra);
            let line = last_line(&run.stdout);
            assert!(short_line_is_valid(line), "{change}: {line}");
            assert!(
                line.contains(" result=fail dirty=1 cmd="),
                "{change}: {line}"
            );
            assert_ne!(run.code, Some(0), "{change}");
        }
    }
}

#[test]
fn ignored_files_do_not_make_the_tree_dirty() {
    let repo = FakeRepo::new(None, false);
    fs::write(repo.repo.join("ci-test.log"), "x\n").unwrap();
    let run = repo.run(&[]);
    assert!(
        last_line(&run.stdout).contains(" result=pass cmd="),
        "{}",
        run.stdout
    );
}

#[test]
fn first_failure_stops_the_run_and_fails() {
    let repo = FakeRepo::new(Some("clippy"), false);
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert!(
        last_line(&run.stdout).contains(" result=fail cmd="),
        "{}",
        run.stdout
    );
    assert_eq!(
        repo.recorded().last().map(String::as_str),
        Some("cargo clippy --offline --locked --all-targets -- -D warnings")
    );
}

#[test]
fn keep_going_runs_every_step_and_still_fails() {
    // CI sets LOCAL_CHECK_KEEP_GOING=1 to keep its rule: record every step's exit.
    let repo = FakeRepo::new(Some("clippy"), false);
    let summary = repo.root.join("summary.md");
    let run = repo.run(&[
        ("LOCAL_CHECK_KEEP_GOING", Some("1")),
        ("GITHUB_STEP_SUMMARY", Some(summary.to_str().unwrap())),
    ]);
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert!(
        last_line(&run.stdout).contains(" result=fail cmd="),
        "{}",
        run.stdout
    );
    assert_eq!(repo.recorded().len(), 6);
    let rows: Vec<String> = fs::read_to_string(&summary)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    let heads: Vec<String> = rows
        .iter()
        .map(|r| r.split(" | ").next().unwrap().to_string())
        .collect();
    let expected: Vec<String> = CI_LINUX_STEPS
        .iter()
        .map(|(label, _)| format!("| {label}"))
        .collect();
    assert_eq!(heads, expected);
    assert!(rows[3].ends_with(" | 1 |"), "{}", rows[3]);
}

#[test]
fn diff_check_failure_is_a_fail() {
    let repo = FakeRepo::new(None, false);
    fs::write(repo.repo.join("README.md"), "one \n").unwrap();
    for args in [
        &["add", "-A"][..],
        &["commit", "-q", "-m", "trailing space"][..],
    ] {
        git_in(&repo.repo, &repo.root, args);
    }
    let run = repo.run(&[("LOCAL_CHECK_BASE", Some("HEAD~1"))]);
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert!(
        last_line(&run.stdout).contains(" result=fail cmd="),
        "{}",
        run.stdout
    );
}

/// The pinned toolchain's rustfmt binary (rust-toolchain.toml), not the rustup proxy: the
/// fake repository runs with a temporary HOME, where a proxy would find no toolchain.
fn real_rustfmt() -> Option<PathBuf> {
    let out = Command::new("rustup")
        .args(["which", "rustfmt"])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        return None;
    }
    Some(PathBuf::from(path))
}

/// A fake repository whose `rustfmt` is the real one; the repository's own src/ops/*.rs are
/// copied into it when `ops` is set. C-75 S0: `cargo fmt --check` never reaches src/ops/*.rs
/// (build.rs includes them by `#[path]` from a file it writes into OUT_DIR), so the fmt-ops
/// step checks them with the real rustfmt. With `misformat`, one copied file gains a line
/// rustfmt would rewrite, before the ops commit.
fn ops_repo(ops: bool, misformat: bool) -> FakeRepo {
    let rustfmt = real_rustfmt().expect("no rustfmt: install the rust-toolchain.toml toolchain");
    let repo = FakeRepo::new(None, false);
    fs::remove_file(repo.bin.join("rustfmt")).unwrap();
    symlink(&rustfmt, repo.bin.join("rustfmt")).unwrap();
    if ops {
        let target = repo.repo.join("src/ops");
        fs::create_dir_all(&target).unwrap();
        let mut sources: Vec<PathBuf> =
            fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ops"))
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|e| e.to_str() == Some("rs")))
                .collect();
        sources.sort();
        for source in sources {
            fs::copy(&source, target.join(source.file_name().unwrap())).unwrap();
        }
        if misformat {
            let mut file = fs::OpenOptions::new()
                .append(true)
                .open(target.join("package_inspect.rs"))
                .unwrap();
            file.write_all(MISFORMATTED.as_bytes()).unwrap();
        }
        for args in [&["add", "-A"][..], &["commit", "-q", "-m", "ops"][..]] {
            git_in(&repo.repo, &repo.root, args);
        }
    }
    repo
}

#[test]
fn the_step_uses_the_crate_edition() {
    let manifest =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    let edition = manifest
        .lines()
        .find_map(|line| {
            line.strip_prefix("edition = \"")
                .map(|rest| rest.trim_end_matches('"').to_string())
        })
        .expect("an edition = \"...\" line in Cargo.toml");
    let script = fs::read_to_string(script_source()).unwrap();
    assert_eq!(
        script
            .matches(format!("rustfmt --check --edition {edition} src/ops/*.rs").as_str())
            .count(),
        1
    );
    assert_eq!(script.matches("rustfmt --check").count(), 2);
}

#[test]
fn formatted_ops_files_pass() {
    // The repository's src/ops/*.rs as they are: every file must already be formatted.
    let repo = ops_repo(true, false);
    let run = repo.run(&[]);
    let mut drift = BTreeSet::new();
    for line in run.stdout.lines() {
        if let Some(rest) = line.strip_prefix("Diff in ") {
            if let Some(i) = rest.find("/src/ops/") {
                let name = rest[i + "/src/ops/".len()..].split(':').next().unwrap();
                drift.insert(name.to_string());
            }
        }
    }
    assert!(
        drift.is_empty(),
        "src/ops files rustfmt would change: {drift:?}"
    );
    assert!(!run.stderr.contains("step fmt-ops: exit"), "{}", run.stderr);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        last_line(&run.stdout).contains(" result=pass cmd="),
        "{}",
        run.stdout
    );
}

#[test]
fn one_misformatted_ops_file_fails_the_step() {
    let repo = ops_repo(true, true);
    let run = repo.run(&[("LOCAL_CHECK_KEEP_GOING", Some("1"))]);
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert!(
        last_line(&run.stdout).contains(" result=fail cmd="),
        "{}",
        run.stdout
    );
    assert!(
        run.stderr.contains("step fmt-ops: exit 1"),
        "{}",
        run.stderr
    );
    assert!(run.stdout.contains("package_inspect.rs"), "{}", run.stdout);
    // The cargo fmt step (a passing stub, like the real one on this file) is not the one
    // that failed.
    assert!(!run.stderr.contains("step fmt: exit"), "{}", run.stderr);
}

#[test]
fn no_ops_files_fails_the_step() {
    // With nothing to check the pattern reaches rustfmt unexpanded; it must not pass.
    let repo = ops_repo(false, false);
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert!(
        run.stderr.contains("step fmt-ops: exit 1"),
        "{}",
        run.stderr
    );
}

/// A bare origin, a clone on branch `feature`, stubs on PATH and a private TMPDIR.
struct CandidateRepo {
    _tmp: TempDir,
    tmp: PathBuf,
    origin: PathBuf,
    repo: PathBuf,
    other: PathBuf,
    tmpdir: PathBuf,
    calls: PathBuf,
    where_file: PathBuf,
    bin: PathBuf,
    other_ready: bool,
}

impl CandidateRepo {
    fn new(fail_label: Option<&str>) -> Self {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let origin = root.join("origin.git");
        let repo = root.join("repo");
        let other = root.join("other");
        let tmpdir = root.join("tmpdir");
        fs::create_dir(&tmpdir).unwrap();
        let calls = root.join("calls");
        let where_file = root.join("where");
        let bin = root.join("bin");
        fs::create_dir(&bin).unwrap();
        write_stubs(&bin, &calls, &where_file, fail_label);
        git_in(
            &root,
            &root,
            &[
                "init",
                "-q",
                "--bare",
                "-b",
                BASE_BRANCH,
                origin.to_str().unwrap(),
            ],
        );
        fs::create_dir_all(repo.join("tools")).unwrap();
        fs::copy(script_source(), repo.join("tools/local_check.sh")).unwrap();
        git_in(&repo, &root, &["init", "-q", "-b", BASE_BRANCH]);
        git_in(
            &repo,
            &root,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        fs::create_dir_all(repo.join("src")).unwrap();
        for (name, text) in [
            ("README.md", "one\ntwo\n"),
            (".gitignore", "*.log\n"),
            ("src/lib.rs", "pub fn one() -> u32 {\n    1\n}\n"),
        ] {
            fs::write(repo.join(name), text).unwrap();
        }
        git_in(&repo, &root, &["add", "-A"]);
        git_in(&repo, &root, &["commit", "-q", "-m", "base"]);
        git_in(&repo, &root, &["push", "-q", "origin", BASE_BRANCH]);
        git_in(&repo, &root, &["checkout", "-q", "-b", "feature"]);
        Self {
            _tmp: tmp,
            tmp: root,
            origin,
            repo,
            other,
            tmpdir,
            calls,
            where_file,
            bin,
            other_ready: false,
        }
    }

    fn commit(&self, cwd: &Path, files: &[(&str, &str)], message: &str) -> String {
        for (name, text) in files {
            fs::write(cwd.join(name), text).unwrap();
        }
        git_in(cwd, &self.tmp, &["add", "-A"]);
        git_in(cwd, &self.tmp, &["commit", "-q", "-m", message]);
        git_in(cwd, &self.tmp, &["rev-parse", "HEAD"])
    }

    /// The clone a commit "someone else" is made in, once, fresh from origin's tip.
    fn sync_other(&mut self) {
        if !self.other_ready {
            git_in(
                &self.tmp,
                &self.tmp,
                &[
                    "clone",
                    "-q",
                    self.origin.to_str().unwrap(),
                    self.other.to_str().unwrap(),
                ],
            );
            self.other_ready = true;
        }
        git_in(&self.other, &self.tmp, &["fetch", "-q", "origin"]);
        git_in(
            &self.other,
            &self.tmp,
            &[
                "checkout",
                "-q",
                "-B",
                "work",
                &format!("origin/{BASE_BRANCH}"),
            ],
        );
    }

    /// A new commit on origin's `branch`, made by someone else (not the clone).
    fn advance_origin(&mut self, files: &[(&str, &str)], message: &str, branch: &str) -> String {
        self.sync_other();
        let head = self.commit(&self.other, files, message);
        git_in(
            &self.other,
            &self.tmp,
            &["push", "-q", "origin", &format!("HEAD:refs/heads/{branch}")],
        );
        head
    }

    /// origin's base branch becomes a root commit with no history in common.
    fn replace_origin_history(&mut self, files: &[(&str, &str)]) -> String {
        self.sync_other();
        git_in(
            &self.other,
            &self.tmp,
            &["checkout", "-q", "--orphan", "rewritten"],
        );
        git_in(&self.other, &self.tmp, &["rm", "-rfq", "."]);
        let root = self.commit(&self.other, files, "unrelated root");
        git_in(
            &self.other,
            &self.tmp,
            &[
                "push",
                "-q",
                "--force",
                "origin",
                &format!("HEAD:refs/heads/{BASE_BRANCH}"),
            ],
        );
        root
    }

    fn head(&self) -> String {
        git_in(&self.repo, &self.tmp, &["rev-parse", "HEAD"])
    }

    fn origin_tip(&self) -> String {
        git_in(
            &self.repo,
            &self.tmp,
            &["ls-remote", "origin", &format!("refs/heads/{BASE_BRANCH}")],
        )
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
    }

    fn local_origin_ref(&self) -> String {
        git_in(
            &self.repo,
            &self.tmp,
            &["rev-parse", &format!("refs/remotes/origin/{BASE_BRANCH}")],
        )
    }

    /// Runs the script in candidate mode (the script's default) with `extra` over the
    /// fixture environment.
    fn run(&self, extra: &[(&str, Option<&str>)]) -> Run {
        let mut cmd = Command::new("/bin/bash");
        cmd.arg(self.repo.join("tools/local_check.sh"))
            .current_dir(&self.tmp)
            .clean_env()
            .env("PATH", format!("{}:/usr/bin:/bin", self.bin.display()))
            .env("TMPDIR", &self.tmpdir)
            .env("LC_ALL", "C")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
            .env("HOME", &self.tmp);
        for (key, value) in extra {
            match value {
                Some(value) => {
                    cmd.env(key, value);
                }
                None => {
                    cmd.env_remove(key);
                }
            }
        }
        finish_run(cmd, &self.tmp)
    }

    fn recorded(&self) -> Vec<String> {
        lines_of(&self.calls)
    }

    fn where_rows(&self) -> Vec<Vec<String>> {
        where_rows_at(&self.where_file)
    }

    /// Sorted names still inside the private TMPDIR; a cleaned run leaves it empty.
    fn leftovers(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.tmpdir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    }

    fn worktrees(&self) -> Vec<String> {
        git_in(&self.repo, &self.tmp, &["worktree", "list", "--porcelain"])
            .lines()
            .filter(|line| line.starts_with("worktree "))
            .map(str::to_string)
            .collect()
    }

    /// Everything the user can see of the working folder, except the one ref a run may move.
    fn snapshot(&self) -> Snapshot {
        let mut files = BTreeMap::new();
        collect_files(&self.repo, "", &mut files);
        let moving = format!("refs/remotes/origin/{BASE_BRANCH} ");
        Snapshot {
            status: git_in(
                &self.repo,
                &self.tmp,
                &[
                    "status",
                    "--porcelain=v2",
                    "--branch",
                    "--untracked-files=all",
                    "--ignored",
                ],
            ),
            files,
            index: moai_cli::digest(&fs::read(self.repo.join(".git/index")).unwrap()),
            ls_files: git_in(&self.repo, &self.tmp, &["ls-files", "-s"]),
            head: self.head(),
            branch: git_in(&self.repo, &self.tmp, &["symbolic-ref", "HEAD"]),
            refs: git_in(
                &self.repo,
                &self.tmp,
                &["for-each-ref", "--format=%(refname) %(objectname)"],
            )
            .lines()
            .filter(|line| !line.starts_with(&moving))
            .map(str::to_string)
            .collect(),
            stash: git_in(&self.repo, &self.tmp, &["stash", "list"]),
            worktrees: git_in(&self.repo, &self.tmp, &["worktree", "list", "--porcelain"]),
        }
    }
}

#[derive(Debug, PartialEq)]
struct Snapshot {
    status: String,
    files: BTreeMap<String, String>,
    index: String,
    ls_files: String,
    head: String,
    branch: String,
    refs: Vec<String>,
    stash: String,
    worktrees: String,
}

/// Every file under `root` (skipping `.git` folders at any depth), as a relative path.
fn collect_files(root: &Path, prefix: &str, files: &mut BTreeMap<String, String>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if name == ".git" {
            continue;
        }
        let relative = format!("{prefix}{name}");
        if path.is_dir() {
            collect_files(&path, &format!("{relative}/"), files);
        } else {
            let mode = format!("0o{:o}", fs::metadata(&path).unwrap().permissions().mode());
            let digest = moai_cli::digest(&fs::read(&path).unwrap());
            files.insert(relative, format!("{mode} {digest}"));
        }
    }
}

/// #3066 P2: the default mode checks the head merged with the latest base tip.
#[test]
fn head_passing_alone_fails_when_merged() {
    // AC1 (the #3062 shape): origin gained a rule the head cannot know. In place the head
    // passes (the hole); the candidate run fails, and runs outside the working folder.
    let mut repo = CandidateRepo::new(None);
    repo.commit(
        &repo.repo,
        &[("forbidden.txt", "x\n")],
        "head adds forbidden.txt",
    );
    repo.advance_origin(
        &[("rule_forbids_forbidden.txt", "r\n")],
        "base adds the rule",
        BASE_BRANCH,
    );
    let run = repo.run(&[]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(fields.result, "fail");
    assert_eq!(fields.head, repo.head());
    assert_eq!(fields.base, repo.origin_tip());
    assert_ne!(fields.tree, "none");
    assert!(
        run.stderr.contains("rule: forbidden.txt must not exist"),
        "{}",
        run.stderr
    );
    let rows = repo.where_rows();
    assert_eq!(rows.len(), 1); // the first step failed and the run stopped
    let cwd = PathBuf::from(&rows[0][0]);
    assert!(!cwd.starts_with(&repo.repo), "{}", cwd.display());
    assert_eq!(
        cwd.parent().and_then(|parent| parent.parent()),
        Some(repo.tmpdir.as_path()),
        "{}",
        cwd.display()
    );
    assert!(
        cwd.parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("local-check-cand."),
        "{}",
        cwd.display()
    );
    assert_eq!(rows[0][1], fields.tree);
    assert!(!cwd.exists(), "{}", cwd.display());
    let in_place = repo.run(&[("LOCAL_CHECK_MODE", Some("in-place"))]);
    assert_eq!(in_place.code, Some(0), "{}", in_place.stderr);
    assert!(
        short_line_is_valid(last_line(&in_place.stdout)),
        "{}",
        in_place.stdout
    );
    assert!(last_line(&in_place.stdout).contains(" result=pass cmd="));
}

#[test]
fn a_head_that_merges_cleanly_passes_with_one_long_line() {
    let repo = CandidateRepo::new(None);
    repo.commit(&repo.repo, &[("feature.txt", "f\n")], "head");
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(fields.result, "pass");
    assert_eq!(
        run.stdout
            .lines()
            .filter(|line| line.starts_with("local-check:"))
            .count(),
        1
    );
    assert_eq!(repo.recorded().len(), 6);
    assert_eq!(repo.leftovers(), Vec::<String>::new());
}

#[test]
fn base_moving_between_runs_changes_the_base_in_the_line() {
    // AC2 (line): the base is the tip at the time of the run, and each run has its own
    // candidate folder that is gone afterwards.
    let mut repo = CandidateRepo::new(None);
    repo.commit(&repo.repo, &[("feature.txt", "f\n")], "head");
    let first = repo.run(&[]);
    assert_eq!(first.code, Some(0), "{}{}", first.stdout, first.stderr);
    let one = long_fields(last_line(&first.stdout));
    assert_eq!(one.base, repo.origin_tip());
    let new_tip = repo.advance_origin(&[("base_only.txt", "b\n")], "origin moves", BASE_BRANCH);
    let second = repo.run(&[]);
    assert_eq!(second.code, Some(0), "{}{}", second.stdout, second.stderr);
    let two = long_fields(last_line(&second.stdout));
    assert_eq!(two.base, new_tip);
    assert_ne!(one.base, two.base);
    assert_ne!(one.tree, two.tree);
    assert_ne!(one.run, two.run);
    assert_eq!(one.head, two.head);
    let rows = repo.where_rows();
    let cwds: BTreeSet<&String> = rows.iter().map(|row| &row[0]).collect();
    assert_eq!(cwds.len(), 2);
    for cwd in &cwds {
        assert!(!Path::new(cwd).exists(), "{}", cwd);
    }
}

#[test]
fn conflict_with_the_new_base_tip_is_a_fail_with_base_and_no_tree() {
    // AC2 (conflict): base known, tree=none, exit 1, nothing ran, no folder left.
    let mut repo = CandidateRepo::new(None);
    repo.commit(
        &repo.repo,
        &[("README.md", "one\ntwo-feature\n")],
        "head edits line 2",
    );
    repo.advance_origin(
        &[("README.md", "one\ntwo-origin\n")],
        "origin edits line 2",
        BASE_BRANCH,
    );
    let run = repo.run(&[]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(
        (fields.result.as_str(), fields.tree.as_str()),
        ("fail", "none")
    );
    assert_eq!(fields.base, repo.origin_tip());
    assert!(
        run.stderr
            .contains(&format!("conflicts with origin/{BASE_BRANCH}")),
        "{}",
        run.stderr
    );
    assert_eq!(repo.recorded(), Vec::<String>::new());
    assert_eq!(repo.leftovers(), Vec::<String>::new());
    assert_eq!(repo.worktrees().len(), 1);
}

#[test]
fn unrelated_history_is_a_fail_with_base_and_no_tree() {
    let mut repo = CandidateRepo::new(None);
    repo.commit(&repo.repo, &[("feature.txt", "f\n")], "head");
    let root = repo.replace_origin_history(&[("only.txt", "o\n")]);
    let run = repo.run(&[]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(
        (
            fields.result.as_str(),
            fields.base.as_str(),
            fields.tree.as_str()
        ),
        ("fail", root.as_str(), "none")
    );
    assert_eq!(repo.recorded(), Vec::<String>::new());
    assert_eq!(repo.leftovers(), Vec::<String>::new());
}

#[test]
fn line_names_the_base_and_tree_actually_tested() {
    // AC3: base is the fetched tip, tree is the tree of an independent merge-tree, and
    // the stubs saw that tree, base and head in the folder they ran in.
    let mut repo = CandidateRepo::new(None);
    let head = repo.commit(&repo.repo, &[("feature.txt", "f\n")], "head");
    repo.advance_origin(&[("base_only.txt", "b\n")], "origin moves", BASE_BRANCH);
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(fields.head, head);
    assert_eq!(fields.base, repo.origin_tip());
    assert_eq!(fields.base, repo.local_origin_ref());
    let independent = git_in(
        &repo.repo,
        &repo.tmp,
        &["merge-tree", "--write-tree", &fields.base, &head],
    )
    .lines()
    .next()
    .unwrap()
    .to_string();
    assert_eq!(fields.tree, independent);
    let rows = repo.where_rows();
    assert_eq!(rows.len(), 6);
    for row in &rows {
        assert_eq!(
            (row[1].as_str(), row[2].as_str(), row[3].as_str()),
            (fields.tree.as_str(), fields.base.as_str(), head.as_str())
        );
    }
    assert_eq!(
        fields.script,
        git_in(
            &repo.repo,
            &repo.tmp,
            &["hash-object", "tools/local_check.sh"]
        )
    );
    assert_eq!(fields.rustc, "1.99.0");
}

#[test]
fn run_leaves_working_folder_index_and_branches_unchanged() {
    // AC5: folder, index, HEAD, branches, stash, worktree list and ignored files are
    // identical after a pass, a conflict, a failing step and a failed fetch. Only
    // refs/remotes/origin/<base> may move, and then to origin's tip.
    for scenario in ["pass", "conflict", "step-failure", "fetch-failure"] {
        let mut repo = CandidateRepo::new(if scenario == "step-failure" {
            Some("clippy")
        } else {
            None
        });
        let edit = if scenario == "conflict" {
            "two-feature\n"
        } else {
            "two\nthree\n"
        };
        let head_readme = format!("one\n{edit}");
        repo.commit(&repo.repo, &[("README.md", head_readme.as_str())], "head");
        let origin_readme = if scenario == "conflict" {
            "one\ntwo-origin\n"
        } else {
            "one\ntwo\n"
        };
        repo.advance_origin(
            &[("README.md", origin_readme), ("base_only.txt", "b\n")],
            "origin moves",
            BASE_BRANCH,
        );
        fs::write(repo.repo.join("kept.log"), "ignored\n").unwrap();
        fs::write(repo.repo.join("stashed.txt"), "s\n").unwrap();
        git_in(
            &repo.repo,
            &repo.tmp,
            &["stash", "push", "-q", "-u", "-m", "keep me"],
        );
        git_in(&repo.repo, &repo.tmp, &["branch", "other", "feature"]);
        if scenario == "fetch-failure" {
            let gone = repo.tmp.join("gone.git");
            git_in(
                &repo.repo,
                &repo.tmp,
                &["remote", "set-url", "origin", gone.to_str().unwrap()],
            );
        }
        let before = repo.snapshot();
        let stale = repo.local_origin_ref();
        let run = repo.run(&[]);
        let after = repo.snapshot();
        assert_eq!(after, before, "{scenario}");
        assert_eq!(
            run.code,
            Some(if scenario == "pass" { 0 } else { 1 }),
            "{scenario}: {}{}",
            run.stdout,
            run.stderr
        );
        long_fields(last_line(&run.stdout));
        assert_eq!(repo.leftovers(), Vec::<String>::new(), "{scenario}");
        if scenario == "fetch-failure" {
            assert_eq!(repo.local_origin_ref(), stale, "{scenario}");
        } else {
            assert_eq!(repo.local_origin_ref(), repo.origin_tip(), "{scenario}");
            assert_ne!(stale, repo.origin_tip(), "{scenario}");
        }
    }
}

#[test]
fn a_dirty_working_folder_fails_without_running_anything() {
    let repo = CandidateRepo::new(None);
    fs::write(repo.repo.join("new.txt"), "x\n").unwrap();
    let run = repo.run(&[]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(
        (
            fields.result.as_str(),
            fields.base.as_str(),
            fields.tree.as_str()
        ),
        ("fail", "none", "none")
    );
    // the gate rejects such a line
    assert!(
        !last_line(&run.stdout).contains("dirty=1"),
        "{}",
        run.stdout
    );
    assert_eq!(repo.recorded(), Vec::<String>::new());
    assert_eq!(repo.leftovers(), Vec::<String>::new());
}

#[test]
fn a_failed_fetch_never_falls_back_to_the_stale_local_ref() {
    // No pass line with an old base: result=fail base=none tree=none, nothing ran.
    let repo = CandidateRepo::new(None);
    let gone = repo.tmp.join("gone.git");
    git_in(
        &repo.repo,
        &repo.tmp,
        &["remote", "set-url", "origin", gone.to_str().unwrap()],
    );
    let stale = repo.local_origin_ref();
    assert!(is_hex(&stale, 40), "the stale ref exists: {stale}");
    let run = repo.run(&[]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(
        (
            fields.result.as_str(),
            fields.base.as_str(),
            fields.tree.as_str()
        ),
        ("fail", "none", "none")
    );
    assert!(
        run.stderr
            .contains(&format!("fetching origin/{BASE_BRANCH} failed")),
        "{}",
        run.stderr
    );
    assert_eq!(repo.recorded(), Vec::<String>::new());
    assert_eq!(repo.leftovers(), Vec::<String>::new());
}

#[test]
fn base_branch_name_boundaries() {
    let mut repo = CandidateRepo::new(None);
    repo.commit(&repo.repo, &[("feature.txt", "f\n")], "head");
    for name in [
        "-x",
        "--upload-pack=x",
        "a..b",
        "a b",
        "a;b",
        "a$b",
        "a`b",
        "a*b",
        "a:b",
    ] {
        let run = repo.run(&[("LOCAL_CHECK_BASE_BRANCH", Some(name))]);
        let fields = long_fields(last_line(&run.stdout));
        assert_eq!(run.code, Some(1), "{name}: {}{}", run.stdout, run.stderr);
        assert_eq!(
            (fields.result.as_str(), fields.base.as_str()),
            ("fail", "none"),
            "{name}"
        );
        assert!(
            run.stderr.contains("is not a branch name"),
            "{name}: {}",
            run.stderr
        );
        assert_eq!(repo.recorded(), Vec::<String>::new(), "{name}");
    }
    for name in ["release/2026.11_x-1", "A.b_c-d/e"] {
        let run = repo.run(&[("LOCAL_CHECK_BASE_BRANCH", Some(name))]);
        long_fields(last_line(&run.stdout));
        assert_eq!(run.code, Some(1), "{name}: {}{}", run.stdout, run.stderr);
        assert!(
            !run.stderr.contains("is not a branch name"),
            "{name}: {}",
            run.stderr
        );
        assert!(run.stderr.contains("failed"), "{name}: {}", run.stderr);
    }
    let tip = repo.advance_origin(&[("rel.txt", "r\n")], "release branch", "release/2026.11");
    let run = repo.run(&[("LOCAL_CHECK_BASE_BRANCH", Some("release/2026.11"))]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert_eq!(long_fields(last_line(&run.stdout)).base, tip);
}

#[test]
fn unknown_mode_exits_2_without_a_line() {
    let repo = CandidateRepo::new(None);
    for mode in ["in_place", "In-Place", "candidate ", "x"] {
        let run = repo.run(&[("LOCAL_CHECK_MODE", Some(mode))]);
        assert_eq!(run.code, Some(2), "{mode}: {}{}", run.stdout, run.stderr);
        assert!(!run.stdout.contains("local-check:"), "{mode}");
        assert!(
            run.stderr
                .contains("LOCAL_CHECK_MODE must be candidate or in-place"),
            "{mode}: {}",
            run.stderr
        );
    }
    assert_eq!(repo.recorded(), Vec::<String>::new());
}

#[test]
fn candidate_mode_ignores_the_old_base_overrides() {
    // An old base given by LOCAL_CHECK_BASE must not be able to make a pass line.
    let repo = CandidateRepo::new(None);
    repo.commit(&repo.repo, &[("feature.txt", "f\n")], "head");
    let run = repo.run(&[
        ("LOCAL_CHECK_BASE", Some("HEAD~1")),
        ("LOCAL_CHECK_DIFF_HEAD", Some("HEAD~1")),
    ]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        run.stderr
            .contains("ignores LOCAL_CHECK_BASE and LOCAL_CHECK_DIFF_HEAD"),
        "{}",
        run.stderr
    );
    assert_eq!(long_fields(last_line(&run.stdout)).base, repo.origin_tip());
}

#[test]
fn the_old_base_overrides_cannot_hide_a_whitespace_error_in_the_diff_check() {
    // An override that made the range empty (base = head) would turn the diff-check
    // green; the candidate mode still checks the pinned base...head.
    let repo = CandidateRepo::new(None);
    let head = repo.commit(
        &repo.repo,
        &[("README.md", "one \ntwo\n")],
        "trailing space",
    );
    let run = repo.run(&[
        ("LOCAL_CHECK_BASE", Some(head.as_str())),
        ("LOCAL_CHECK_DIFF_HEAD", Some(repo.origin_tip().as_str())),
    ]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(fields.result, "fail");
    assert!(
        run.stderr.contains("step diff-check: exit"),
        "{}",
        run.stderr
    );
}

#[test]
fn rustc_token_boundaries() {
    // 32 characters pass, 33 and other shapes (or no version) are a fail.
    let repo = CandidateRepo::new(None);
    let token32 = "a".repeat(32);
    let long32 = format!("rustc {token32} (x 2026-01-01)");
    let cases: Vec<(String, Option<String>)> = vec![
        (long32, Some(token32.clone())),
        (
            "rustc 1.2.3-nightly+x_y (z)".to_string(),
            Some("1.2.3-nightly+x_y".to_string()),
        ),
        (format!("rustc {} (x)", "a".repeat(33)), None),
        ("rustc 1/2 (x)".to_string(), None),
        ("rustc".to_string(), None),
        ("".to_string(), None),
    ];
    for (out, token) in &cases {
        let run = repo.run(&[("STUB_RUSTC_OUT", Some(out.as_str()))]);
        let fields = long_fields(last_line(&run.stdout));
        if let Some(token) = token {
            assert_eq!(run.code, Some(0), "{out}: {}{}", run.stdout, run.stderr);
            assert_eq!(&fields.rustc, token, "{out}");
        } else {
            assert_eq!(run.code, Some(1), "{out}: {}{}", run.stdout, run.stderr);
            assert_eq!(
                (fields.result.as_str(), fields.rustc.as_str()),
                ("fail", "unknown"),
                "{out}"
            );
            // the candidate was built
            assert_ne!(fields.tree, "none", "{out}");
        }
        assert_eq!(repo.leftovers(), Vec::<String>::new(), "{out}");
    }
    let no_rustc = repo.run(&[
        ("STUB_RUSTC_OUT", Some("rustc 1.0.0")),
        ("STUB_RUSTC_EXIT", Some("1")),
    ]);
    assert_eq!(
        no_rustc.code,
        Some(1),
        "{}{}",
        no_rustc.stdout,
        no_rustc.stderr
    );
    assert!(
        last_line(&no_rustc.stdout).contains(" result=fail "),
        "{}",
        no_rustc.stdout
    );
    assert!(
        last_line(&no_rustc.stdout).contains(" rustc=unknown "),
        "{}",
        no_rustc.stdout
    );
}

#[test]
fn a_tmpdir_with_a_space_works() {
    let repo = CandidateRepo::new(None);
    let spaced = repo.tmp.join("with space");
    fs::create_dir(&spaced).unwrap();
    let run = repo.run(&[("TMPDIR", Some(spaced.to_str().unwrap()))]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    long_fields(last_line(&run.stdout));
    for row in repo.where_rows() {
        assert!(
            row[0].starts_with(&format!("{}/local-check-cand.", spaced.display())),
            "{}",
            row[0]
        );
    }
    assert_eq!(fs::read_dir(&spaced).unwrap().count(), 0);
}

#[test]
fn an_earlier_candidate_folder_is_reported_and_not_deleted() {
    let repo = CandidateRepo::new(None);
    let old = repo.tmpdir.join("local-check-cand.OLD");
    fs::create_dir(&old).unwrap();
    fs::write(old.join("keep.txt"), "k\n").unwrap();
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        run.stderr.contains(&format!(
            "an earlier candidate folder exists: '{}'",
            old.display()
        )),
        "{}",
        run.stderr
    );
    assert_eq!(repo.leftovers(), ["local-check-cand.OLD"]);
    assert_eq!(fs::read_to_string(old.join("keep.txt")).unwrap(), "k\n");
}

#[test]
fn dry_run_checks_nothing_fetches_nothing_and_says_fail() {
    let mut repo = CandidateRepo::new(None);
    repo.advance_origin(&[("base_only.txt", "b\n")], "origin moves", BASE_BRANCH);
    let stale = repo.local_origin_ref();
    let run = repo.run(&[("LOCAL_CHECK_DRY_RUN", Some("1"))]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(
        (
            fields.result.as_str(),
            fields.base.as_str(),
            fields.tree.as_str()
        ),
        ("fail", "none", "none")
    );
    let steps = steps_of(&run.stdout);
    let labels: Vec<&str> = steps.iter().map(|(label, _)| label.as_str()).collect();
    let expected: Vec<&str> = CI_LINUX_STEPS.iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, expected);
    assert_eq!(steps.last().unwrap().1, "git diff --check <base>...<head>");
    assert_eq!(repo.recorded(), Vec::<String>::new());
    assert_eq!(repo.local_origin_ref(), stale);
}

#[test]
fn candidate_mode_runs_the_same_steps_as_ci() {
    // AC6: the same step list and order in the candidate; diff-check reads base...head.
    let repo = CandidateRepo::new(None);
    let head = repo.commit(&repo.repo, &[("feature.txt", "f\n")], "head");
    let run = repo.run(&[]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    let steps = steps_of(&run.stdout);
    let base = repo.origin_tip();
    let expected: Vec<(String, String)> = CI_LINUX_STEPS
        .iter()
        .map(|(label, command)| {
            (
                label.to_string(),
                command.replace("BASE...HEAD", &format!("{base}...{head}")),
            )
        })
        .collect();
    assert_eq!(steps, expected);
    let heads: Vec<String> = repo
        .recorded()
        .iter()
        .map(|call| {
            let mut words = call.split(' ');
            format!("{} {}", words.next().unwrap(), words.next().unwrap())
        })
        .collect();
    assert_eq!(
        heads,
        [
            "cargo fetch",
            "cargo nextest",
            "cargo test",
            "cargo clippy",
            "rustfmt --check",
            "rustfmt --check",
        ]
    );
}

#[test]
fn step_failure_keeps_real_evidence_and_cleans_up() {
    let repo = CandidateRepo::new(Some("clippy"));
    let summary = repo.tmp.join("summary.md");
    let run = repo.run(&[
        ("LOCAL_CHECK_KEEP_GOING", Some("1")),
        ("GITHUB_STEP_SUMMARY", Some(summary.to_str().unwrap())),
    ]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(fields.result, "fail");
    assert_eq!(fields.base, repo.origin_tip());
    assert_ne!(fields.tree, "none");
    assert_eq!(repo.recorded().len(), 6);
    assert_eq!(fs::read_to_string(&summary).unwrap().lines().count(), 7);
    assert_eq!(repo.leftovers(), Vec::<String>::new());
    assert_eq!(repo.worktrees().len(), 1);
}

#[test]
fn diff_check_in_the_candidate_catches_a_whitespace_error_in_the_head() {
    let repo = CandidateRepo::new(None);
    repo.commit(
        &repo.repo,
        &[("README.md", "one \ntwo\n")],
        "trailing space",
    );
    let run = repo.run(&[]);
    let fields = long_fields(last_line(&run.stdout));
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    assert_eq!(fields.result, "fail");
    assert!(
        run.stderr.contains("step diff-check: exit"),
        "{}",
        run.stderr
    );
}

#[test]
fn the_line_regex_pins_the_field_widths() {
    // The shape the gate reads: 39/41 hex, uppercase, non-hex, 33 rustc, 11/13 run and a
    // dirty field are all outside it.
    let repo = CandidateRepo::new(None);
    let run = repo.run(&[]);
    let line = last_line(&run.stdout);
    let fields = long_fields(line);
    assert_eq!(fields.base.len(), 40);
    let mutants = [
        line.replacen(fields.base.as_str(), &fields.base[..39], 1),
        line.replacen(fields.base.as_str(), &format!("{}0", fields.base), 1),
        line.replacen(fields.tree.as_str(), &fields.tree[..39], 1),
        line.replacen(fields.tree.as_str(), &format!("{}0", fields.tree), 1),
        line.replacen(fields.tree.as_str(), fields.tree.to_uppercase().as_str(), 1),
        line.replacen(fields.base.as_str(), &format!("g{}", &fields.base[1..]), 1),
        line.replacen("rustc=1.99.0", &format!("rustc={}", "a".repeat(33)), 1),
        line.replacen(fields.run.as_str(), &fields.run[..11], 1),
        line.replacen(fields.run.as_str(), &format!("{}0", fields.run), 1),
        line.replacen(" base=", " dirty=1 base=", 1),
        format!("{line} "),
        format!(" {line}"),
    ];
    for mutant in mutants {
        assert!(parse_long_line(&mutant).is_none(), "{mutant}");
    }
}
