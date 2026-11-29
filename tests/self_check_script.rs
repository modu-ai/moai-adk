//! SPEC-20261129-manifest-python-removal: `tools/self_check.sh`, and the build-folder rule that
//! its scripts and documents keep.
//!
//! Every script case runs a copy of the script of the checked tree inside a temporary git
//! repository. `cargo`, `rustfmt`, `moai`, `python3` and `python` are fakes first on PATH that
//! record their arguments, and HOME is a temporary folder, so no case runs a real build, reads
//! the real HOME or touches the real repository. `git` is real.
//!
//! Names starting `manifest_` and `no_python_` read behaviour this SPEC adds. Every other case
//! holds a protection that was already there, so it reads nothing the SPEC changes: it leaves
//! out the `python` item and the commands of `manifest`, `py-source-manifest` and
//! `py-repo-scans`.
#![cfg(unix)]

mod common;

use common::home::TempHome;
use common::{write_executable, CleanEnv};
use moai_cli::heavy_slot::BUSY;
use moai_cli::profile::LIMIT;
use moai_cli::spec_doc::SPECS_DIR;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};
use tempfile::TempDir;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const SCRIPT: &str = "tools/self_check.sh";
const LOG_DIR: &str = "target/self-check";
const BUILT_CLI: &str = "target/debug/moai-cli";
const SKILL: &str = "skills/moai/SKILL.md";

/// The items of an ordinary run, in order.
const LABELS: [&str; 12] = [
    "bin-moai",
    "bin-moai-cli",
    "clippy",
    "fmt",
    "fmt-ops",
    "git-env-scrub",
    "home-isolation",
    "ac-command-lint",
    "package-inspect",
    "package-size",
    "manifest",
    "diff-check",
];

/// The items of `--pre-ready`, in order.
const PRE_READY_LABELS: [&str; 8] = [
    "diff-check",
    "fmt",
    "fmt-ops",
    "manifest",
    "spec-check",
    "py-source-manifest",
    "py-repo-scans",
    "skill-package",
];

/// The heavy items of an ordinary run that this SPEC does not change.
const HEAVY: [&str; 6] = [
    "bin-moai",
    "bin-moai-cli",
    "clippy",
    "git-env-scrub",
    "home-isolation",
    "ac-command-lint",
];

const BIN_MOAI: &str = "cargo test --offline --locked --bin moai";
const BIN_MOAI_CLI: &str = "cargo test --offline --locked --bin moai-cli";
const CLIPPY: &str = "cargo clippy --offline --locked --all-targets -- -D warnings";
const FMT: &str = "cargo fmt --check";
const FMT_OPS: &str = "rustfmt --check --edition 2021 src/ops/a.rs src/ops/b.rs";
const GIT_ENV_SCRUB: &str = "cargo test --offline --locked --test git_env_scrub";
const HOME_ISOLATION: &str = "cargo test --offline --locked --test home_isolation_scan";
const AC_LINT: &str = "cargo test --offline --locked --test ac_command_lint";
const PACKAGE_INSPECT: &str =
    "cargo run --offline --locked --quiet --bin moai -- package-inspect skills/moai";
const MANIFEST_CHECK: &str =
    "cargo run --offline --locked --quiet --bin moai -- skill-manifest check";
const PY_SOURCE_MANIFEST: &str =
    "cargo test --offline --locked --test skill_manifest_cli --test source_manifest_facts";
const PY_REPO_SCANS: &str = "cargo test --offline --locked --test repo_scans_table";
const SKILL_PACKAGE: &str = "cargo test --offline --locked --test product_cli skill_package";

/// The commands of an ordinary run through the fakes, in order. `package-size` is built in and
/// `diff-check` runs the real git.
const COMMANDS: [&str; 10] = [
    BIN_MOAI,
    BIN_MOAI_CLI,
    CLIPPY,
    FMT,
    FMT_OPS,
    GIT_ENV_SCRUB,
    HOME_ISOLATION,
    AC_LINT,
    PACKAGE_INSPECT,
    MANIFEST_CHECK,
];

/// A line of the record that this SPEC changes.
fn changed_command(line: &str) -> bool {
    [MANIFEST_CHECK, PY_SOURCE_MANIFEST, PY_REPO_SCANS].contains(&line) || python_call(line)
}

fn python_call(line: &str) -> bool {
    line.starts_with("python3 ") || line.starts_with("python ")
}

/// An item whose line this SPEC changes.
fn changed_label(label: &str) -> bool {
    ["python", "manifest", "py-source-manifest", "py-repo-scans"].contains(&label)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_string()).collect()
}

/// The last line, `self-check: head=.. result=.. [dirty=1 ][dry-run=1 ]failed=.. not_run=..
/// logs=..`.
#[derive(Debug)]
struct Last {
    head: String,
    result: String,
    dirty: bool,
    dry_run: bool,
    failed: Vec<String>,
    not_run: Vec<String>,
    logs: String,
}

/// The last line read word by word, in its documented order; `None` for any other shape.
fn parse_last(line: &str) -> Option<Last> {
    let list = |text: &str| -> Vec<String> {
        if text == "none" {
            Vec::new()
        } else {
            text.split(',').map(str::to_string).collect()
        }
    };
    let mut words = line.strip_prefix("self-check: ")?.split(' ').peekable();
    let head = words.next()?.strip_prefix("head=")?.to_string();
    let result = words.next()?.strip_prefix("result=")?.to_string();
    let dirty = words.next_if_eq(&"dirty=1").is_some();
    let dry_run = words.next_if_eq(&"dry-run=1").is_some();
    let failed = list(words.next()?.strip_prefix("failed=")?);
    let not_run = list(words.next()?.strip_prefix("not_run=")?);
    let logs = words.next()?.strip_prefix("logs=")?.to_string();
    words.next().is_none().then_some(Last {
        head,
        result,
        dirty,
        dry_run,
        failed,
        not_run,
        logs,
    })
}

#[derive(Debug)]
struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Run {
    fn show(&self) -> String {
        format!(
            "exit {:?}\n--- stdout\n{}\n--- stderr\n{}",
            self.code, self.stdout, self.stderr
        )
    }

    fn lines(&self) -> Vec<&str> {
        self.stdout
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect()
    }

    /// `(label, rest)` of every line before the last one. Each of them is an item line.
    fn items(&self) -> Vec<(String, String)> {
        let lines = self.lines();
        let count = lines.len().saturating_sub(1);
        lines[..count]
            .iter()
            .map(|line| {
                let (label, rest) = line
                    .strip_prefix("self-check: ")
                    .and_then(|l| l.split_once(' '))
                    .unwrap_or_else(|| panic!("not an item line `{line}`: {}", self.show()));
                (label.to_string(), rest.to_string())
            })
            .collect()
    }

    fn labels(&self) -> Vec<String> {
        self.items().into_iter().map(|(label, _)| label).collect()
    }

    /// The rest of the one line of `label`.
    fn rest(&self, label: &str) -> String {
        let mut found: Vec<String> = self
            .items()
            .into_iter()
            .filter(|(l, _)| l == label)
            .map(|(_, rest)| rest)
            .collect();
        assert_eq!(found.len(), 1, "one `{label}` line: {}", self.show());
        found.remove(0)
    }

    fn passed(&self, label: &str) {
        let rest = self.rest(label);
        assert!(
            rest.starts_with("exit=0 "),
            "{label}: {rest}\n{}",
            self.show()
        );
    }

    fn last(&self) -> Last {
        let line = self.lines().last().copied().unwrap_or_default();
        parse_last(line).unwrap_or_else(|| panic!("not a last line `{line}`: {}", self.show()))
    }

    /// Exit 0 and a last line that passes with nothing failed or left out.
    fn clean_pass(&self) {
        assert_eq!(self.code, Some(0), "{}", self.show());
        let last = self.last();
        assert_eq!(last.result, "pass", "{}", self.show());
        assert!(
            last.failed.is_empty() && last.not_run.is_empty(),
            "{}",
            self.show()
        );
    }

    fn usage_error(&self) {
        assert_eq!(self.code, Some(2), "{}", self.show());
        assert!(self.stderr.contains("usage"), "{}", self.show());
    }
}

/// A temporary git repository that holds a copy of the script and the files each item needs,
/// with one base commit and one change on top, and the fakes that go first on PATH.
struct Fixture {
    dir: TempDir,
    repo: PathBuf,
    home: TempHome,
    base: String,
}

impl Fixture {
    /// The fake `moai` has no `heavy-slot-acquire`, so the script runs every item directly.
    fn new() -> Fixture {
        Fixture::build(false)
    }

    /// The fake `moai` offers `heavy-slot-acquire`: it records its arguments and runs the
    /// command. It exits as a refusal when `STUB_SLOT_REFUSE` is set, or when its arguments
    /// hold `STUB_SLOT_REFUSE_ONLY`.
    fn with_slot() -> Fixture {
        Fixture::build(true)
    }

    fn build(slot: bool) -> Fixture {
        let dir = tempfile::Builder::new()
            .prefix("moai-test-self-check-")
            .tempdir()
            .unwrap();
        let repo = dir.path().join("repo");
        let mut fixture = Fixture {
            dir,
            repo,
            home: TempHome::new(),
            base: String::new(),
        };
        let script = fs::read(Path::new(ROOT).join(SCRIPT)).expect("the script of this tree");
        fixture.put(SCRIPT, &String::from_utf8(script).unwrap());
        fixture.put("Cargo.toml", "[package]\nname = \"x\"\n");
        for name in ["git_env_scrub", "home_isolation_scan", "ac_command_lint"] {
            fixture.put(&format!("tests/{name}.rs"), "\n");
        }
        for name in ["b", "a"] {
            fixture.put(&format!("src/ops/{name}.rs"), "\n");
        }
        fixture.put(SKILL, "# moai\n");
        fixture.put(".gitignore", "target/\n");
        fixture.fakes(slot);
        fixture.git(&["init", "-q"]);
        fixture.commit("base");
        fixture.base = fixture.head();
        fixture.put("README.md", "change\n");
        fixture.commit("change");
        fixture
    }

    fn record(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn fakes(&self, slot: bool) {
        let bin = self.dir.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let calls = self.record("calls");
        let envs = self.record("envs");
        for name in ["cargo", "rustfmt", "python3", "python"] {
            let env_line = if name == "cargo" {
                format!(
                    "echo \"target_dir=${{CARGO_TARGET_DIR-unset}} \
                     incremental=${{CARGO_INCREMENTAL-unset}}\" >> '{}'\n",
                    envs.display()
                )
            } else {
                String::new()
            };
            write_executable(
                &bin.join(name),
                &format!(
                    "#!/bin/sh\n\
                     echo \"{name} $*\" >> '{calls}'\n\
                     {env_line}\
                     echo \"stub output of {name} $*\"\n\
                     case \"$*\" in *\"${{STUB_FAIL:-@none@}}\"*) exit 3;; esac\n\
                     exit 0\n",
                    calls = calls.display()
                ),
            );
        }
        let moai = if slot {
            format!(
                "#!/bin/sh\n\
                 [ \"$1 $2\" = 'heavy-slot-acquire --help' ] && exit 0\n\
                 echo \"$*\" >> '{slots}'\n\
                 [ -n \"${{STUB_SLOT_REFUSE:-}}\" ] && exit {BUSY}\n\
                 case \"$*\" in *\"${{STUB_SLOT_REFUSE_ONLY:-@none@}}\"*) exit {BUSY};; esac\n\
                 while [ \"$#\" -gt 0 ] && [ \"$1\" != -- ]; do shift; done\n\
                 shift\n\
                 exec \"$@\"\n",
                slots = self.record("slot_calls").display()
            )
        } else {
            "#!/bin/sh\nexit 1\n".to_string()
        };
        write_executable(&bin.join("moai"), &moai);
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.repo.join(rel)
    }

    fn put(&self, rel: &str, content: &str) {
        let path = self.path(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// A clean environment: the fakes and the system tools on PATH, the temporary HOME.
    fn command(&self, mut command: Command) -> Command {
        command
            .clean_env()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.dir.path().join("bin").display()),
            )
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("LC_ALL", "C")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
            .stdin(Stdio::null());
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let out = self
            .command(common::git::command())
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(&self.repo)
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    fn run(&self, args: &[&str]) -> Run {
        self.run_with(args, &[])
    }

    /// Runs the script from outside the repository, so it has to find its own root. A run that
    /// does not end within a minute fails.
    fn run_with(&self, args: &[&str], envs: &[(&str, &str)]) -> Run {
        let mut command = self.command(Command::new("bash"));
        command
            .arg(self.path(SCRIPT))
            .args(args)
            .env("SELF_CHECK_BASE", &self.base)
            .envs(envs.iter().copied())
            .current_dir(self.dir.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("spawn bash");
        let started = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if started.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("self_check.sh {args:?} did not end");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let out = child.wait_with_output().unwrap();
        Run {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    fn lines_of(&self, record: &str) -> Vec<String> {
        fs::read_to_string(self.record(record))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The commands the fakes saw, in order.
    fn recorded(&self) -> Vec<String> {
        self.lines_of("calls")
    }

    /// The recorded commands that this SPEC does not change.
    fn kept(&self) -> Vec<String> {
        let mut all = self.recorded();
        all.retain(|line| !changed_command(line));
        all
    }

    fn slot_recorded(&self) -> Vec<String> {
        self.lines_of("slot_calls")
    }

    fn forget(&self) {
        for name in ["calls", "envs", "slot_calls"] {
            let _ = fs::remove_file(self.record(name));
        }
    }

    /// Adds what the `--pre-ready` items need: their test files, one changed SPEC and a fake
    /// built `moai-cli` that is newer than every source file. The fake records its arguments and
    /// answers `STUB_SPEC_OUT` with exit `STUB_SPEC_EXIT`.
    fn pre_ready(&self, spec: bool, binary: bool) {
        for name in [
            "product_cli",
            "skill_manifest_cli",
            "source_manifest_facts",
            "repo_scans_table",
        ] {
            self.put(&format!("tests/{name}.rs"), "\n");
        }
        if spec {
            self.spec("SPEC-20261119-demo");
        }
        self.commit("pre-ready files");
        for rel in ["Cargo.toml", "src/ops/a.rs", "src/ops/b.rs"] {
            self.set_age(rel, Age::Older);
        }
        if binary {
            let built = self.path(BUILT_CLI);
            fs::create_dir_all(built.parent().unwrap()).unwrap();
            write_executable(
                &built,
                &format!(
                    "#!/bin/sh\n\
                     echo \"moai-cli $*\" >> '{calls}'\n\
                     if [ -n \"${{STUB_SPEC_ONLY:-}}\" ]; then\n\
                     case \"$*\" in *\"$STUB_SPEC_ONLY\"*) ;; *) exit 0 ;; esac\n\
                     fi\n\
                     printf '%s\\n' \"${{STUB_SPEC_OUT:-}}\"\n\
                     exit \"${{STUB_SPEC_EXIT:-0}}\"\n",
                    calls = self.record("calls").display()
                ),
            );
        }
    }

    fn spec(&self, id: &str) {
        self.put(&format!("{SPECS_DIR}/{id}/spec.md"), "# demo\n");
    }

    /// A fixed modification time on one side of the fake binary's, which was written now.
    fn set_age(&self, rel: &str, age: Age) {
        let seconds = match age {
            Age::Older => 1_000_000_000,
            Age::Newer => 4_000_000_000,
        };
        fs::File::options()
            .write(true)
            .open(self.path(rel))
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap();
    }

    /// Folders under the names of the removed Python files. The script before this change asks
    /// only that such a path exists before it starts `python3` on it, so these make it do so
    /// without any Python file.
    fn python_bait(&self) {
        // The removed tool stood beside the script. Its path is built at run time: it names no
        // file of the checkout.
        let tool = Path::new(SCRIPT).with_file_name("source_manifest.py");
        for rel in [
            tool.to_str().unwrap(),
            "tests/source_manifest_test.py",
            "tests/repo_scans_test.py",
        ] {
            fs::create_dir_all(self.path(rel)).unwrap();
        }
    }

    fn python_calls(&self) -> Vec<String> {
        let mut all = self.recorded();
        all.retain(|line| python_call(line));
        all
    }
}

#[derive(Clone, Copy)]
enum Age {
    Older,
    Newer,
}

fn kept_commands() -> Vec<String> {
    let mut all = strings(&COMMANDS);
    all.retain(|line| !changed_command(line));
    all
}

fn labels_without_python(run: &Run) -> Vec<String> {
    let mut labels = run.labels();
    labels.retain(|l| l != "python");
    labels
}

fn without_changed(names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|n| !changed_label(n))
        .cloned()
        .collect()
}

fn slot_name(line: &str) -> String {
    line.split_once("--name ")
        .and_then(|(_, tail)| tail.split_once(" --"))
        .unwrap_or_else(|| panic!("no slot name in `{line}`"))
        .0
        .to_string()
}

fn refused_line(label: &str) -> String {
    format!("exit={BUSY} slot-refused (not run) log={LOG_DIR}/{label}.log")
}

// SPEC-20261129-manifest-python-removal AC-4: the items, their lines and the last line.

#[test]
fn every_item_runs_in_order_with_one_line_and_the_run_passes() {
    let f = Fixture::new();
    let run = f.run(&[]);
    run.clean_pass();
    assert_eq!(
        labels_without_python(&run),
        strings(&LABELS),
        "{}",
        run.show()
    );
    for label in LABELS.iter().filter(|l| !changed_label(l)) {
        run.passed(label);
    }
    assert_eq!(f.kept(), kept_commands());
    let diff = format!("cmd=git diff --check {}", f.base);
    assert!(run.rest("diff-check").ends_with(&diff), "{}", run.show());
    let last = run.last();
    assert_eq!(last.head, f.head());
    assert!(!last.dirty && !last.dry_run, "{}", run.show());
    assert_eq!(last.logs, LOG_DIR);
    // Each item's output goes to its own log, not to the screen.
    assert!(!run.stdout.contains("stub output"), "{}", run.show());
    let log = fs::read_to_string(f.path(LOG_DIR).join("clippy.log")).unwrap();
    assert!(log.contains("stub output of cargo clippy"), "{log}");
}

#[test]
fn whole_bin_runs_carry_no_test_name_filter() {
    let f = Fixture::new();
    f.run(&[]);
    let mut bins = f.recorded();
    bins.retain(|line| line.starts_with("cargo test ") && line.contains(" --bin "));
    assert_eq!(bins, [BIN_MOAI, BIN_MOAI_CLI]);
}

#[test]
fn a_failing_item_is_reported_and_every_later_item_still_runs() {
    let f = Fixture::new();
    let run = f.run_with(&[], &[("STUB_FAIL", "clippy")]);
    assert_eq!(run.code, Some(1), "{}", run.show());
    assert_eq!(labels_without_python(&run), strings(&LABELS));
    assert!(run.rest("clippy").starts_with("exit=3 "), "{}", run.show());
    for label in LABELS
        .iter()
        .filter(|l| !changed_label(l) && **l != "clippy")
    {
        run.passed(label);
    }
    assert_eq!(f.kept(), kept_commands());
    let last = run.last();
    assert_eq!(last.result, "fail");
    assert_eq!(last.failed, ["clippy"]);
    assert!(last.not_run.is_empty(), "{}", run.show());
}

#[test]
fn two_failures_are_both_named() {
    let f = Fixture::new();
    // Only the two whole `--bin` test runs hold these words.
    let run = f.run_with(&[], &[("STUB_FAIL", "test --offline --locked --bin moai")]);
    assert_eq!(run.code, Some(1), "{}", run.show());
    assert_eq!(run.last().failed, ["bin-moai", "bin-moai-cli"]);
}

#[test]
fn the_package_file_bound_passes_at_the_limit_and_fails_one_byte_over() {
    let f = Fixture::new();
    // Joined at run time: the path names no file of the checked-in skill.
    let big = ["skills/moai/workflows", "big.md"].join("/");
    let limit = usize::try_from(LIMIT).unwrap();
    f.put(&big, &"x".repeat(limit));
    let run = f.run(&[]);
    assert_eq!(run.code, Some(0), "{}", run.show());
    let rest = run.rest("package-size");
    assert!(
        rest.starts_with(&format!("exit=0 limit={LIMIT} largest={LIMIT} ")),
        "{rest}"
    );
    assert!(rest.contains(" over=0 "), "{rest}");

    f.put(&big, &"x".repeat(limit + 1));
    let run = f.run(&[]);
    assert_eq!(run.code, Some(1), "{}", run.show());
    let rest = run.rest("package-size");
    let want = format!("exit=1 limit={LIMIT} largest={} ", LIMIT + 1);
    assert!(rest.starts_with(&want), "{rest}");
    assert!(rest.contains(" over=1 "), "{rest}");
    let log = fs::read_to_string(f.path(LOG_DIR).join("package-size.log")).unwrap();
    assert!(log.contains(&big), "{log}");
    assert_eq!(run.last().failed, ["package-size"]);
}

#[test]
fn an_empty_package_folder_is_a_skip_not_a_pass() {
    let f = Fixture::new();
    fs::remove_dir_all(f.path("skills")).unwrap();
    let run = f.run(&[]);
    assert_eq!(run.code, Some(0), "{}", run.show());
    for label in ["package-inspect", "package-size"] {
        assert_eq!(run.rest(label), format!("skip (no {SKILL})"), "{label}");
    }
    assert!(!f.recorded().contains(&PACKAGE_INSPECT.to_string()));
}

#[test]
fn an_item_whose_input_is_missing_is_skipped_with_the_reason() {
    let f = Fixture::new();
    fs::remove_file(f.path("tests/git_env_scrub.rs")).unwrap();
    let run = f.run(&[]);
    assert_eq!(run.code, Some(0), "{}", run.show());
    assert_eq!(
        run.rest("git-env-scrub"),
        "skip (no tests/git_env_scrub.rs)"
    );
    assert!(!f.recorded().contains(&GIT_ENV_SCRUB.to_string()));
}

#[test]
fn without_cargo_toml_every_cargo_item_is_skipped() {
    let f = Fixture::new();
    fs::remove_file(f.path("Cargo.toml")).unwrap();
    let run = f.run(&[]);
    for label in HEAVY.iter().chain(["fmt", "package-inspect"].iter()) {
        assert_eq!(run.rest(label), "skip (no Cargo.toml)", "{label}");
    }
    let cargo: Vec<String> = f
        .recorded()
        .into_iter()
        .filter(|line| line.starts_with("cargo "))
        .collect();
    assert!(cargo.is_empty(), "{cargo:?}");
}

#[test]
fn dry_run_runs_nothing_and_never_passes() {
    let f = Fixture::new();
    // A log folder left by an earlier run: a command started by mistake could write its log.
    fs::create_dir_all(f.path(LOG_DIR)).unwrap();
    let run = f.run_with(&[], &[("SELF_CHECK_DRY_RUN", "1")]);
    assert_eq!(run.code, Some(1), "{}", run.show());
    assert_eq!(labels_without_python(&run), strings(&LABELS));
    for label in LABELS {
        assert!(run.rest(label).starts_with("dry-run "), "{}", run.show());
    }
    assert!(f.recorded().is_empty(), "{:?}", f.recorded());
    let last = run.last();
    assert_eq!(last.result, "fail");
    assert!(last.dry_run, "{}", run.show());
}

#[test]
fn an_uncommitted_change_is_flagged_on_the_last_line() {
    let f = Fixture::new();
    let clean = f.run(&[]);
    assert!(!clean.last().dirty, "{}", clean.show());
    f.put("new.txt", "x\n");
    let run = f.run(&[]);
    assert!(run.last().dirty, "{}", run.show());
    // The folder was checked; the line says it is not the committed head alone.
    run.clean_pass();
}

#[test]
fn an_unknown_argument_is_a_usage_error() {
    let f = Fixture::new();
    for args in [
        &["--bin"][..],
        &["--no-such-mode"],
        &["--pre-ready=1"],
        &["--pre-ready", "x"],
    ] {
        f.run(args).usage_error();
    }
    assert!(f.recorded().is_empty(), "{:?}", f.recorded());
}

// AC-4: `fmt-ops`. `cargo fmt` does not see src/ops/*.rs, so rustfmt checks them by name.

#[test]
fn every_operation_file_is_checked_in_name_order() {
    let f = Fixture::new();
    let run = f.run(&[]);
    assert!(f.recorded().contains(&FMT_OPS.to_string()));
    run.passed("fmt-ops");
}

#[test]
fn a_badly_formatted_operation_file_fails_the_run() {
    let f = Fixture::new();
    let run = f.run_with(&[], &[("STUB_FAIL", "src/ops/b.rs")]);
    assert!(run.rest("fmt-ops").starts_with("exit=3 "), "{}", run.show());
    assert_eq!(run.last().failed, ["fmt-ops"]);
    assert_eq!(run.code, Some(1));
}

#[test]
fn no_operation_folder_is_a_skip() {
    let f = Fixture::new();
    fs::remove_dir_all(f.path("src")).unwrap();
    let run = f.run(&[]);
    assert_eq!(run.rest("fmt-ops"), "skip (no src/ops/*.rs)");
    assert!(!f.recorded().iter().any(|l| l.starts_with("rustfmt ")));
}

// AC-4: `diff-check`, `git diff --check` from the merge base to the working folder.

#[test]
fn a_committed_trailing_space_fails_the_diff_check() {
    let f = Fixture::new();
    f.put("README.md", "change \n");
    f.commit("space");
    let run = f.run(&[]);
    assert!(
        !run.rest("diff-check").starts_with("exit=0 "),
        "{}",
        run.show()
    );
    assert_eq!(run.last().failed, ["diff-check"]);
}

#[test]
fn an_uncommitted_trailing_space_fails_the_diff_check() {
    let f = Fixture::new();
    f.put("README.md", "change \n");
    let run = f.run(&[]);
    assert!(
        !run.rest("diff-check").starts_with("exit=0 "),
        "{}",
        run.show()
    );
    assert_eq!(run.last().failed, ["diff-check"]);
}

#[test]
fn a_trailing_space_already_in_the_base_does_not_count() {
    let mut f = Fixture::new();
    f.put("README.md", "change \n");
    f.commit("space");
    f.base = f.head();
    f.run(&[]).passed("diff-check");
}

#[test]
fn a_base_that_does_not_resolve_is_not_run_never_a_pass() {
    let f = Fixture::new();
    let run = f.run_with(&[], &[("SELF_CHECK_BASE", "no-such-branch")]);
    assert!(
        run.rest("diff-check")
            .starts_with("not_run (no base: 'no-such-branch'"),
        "{}",
        run.show()
    );
    let last = run.last();
    assert_eq!(last.result, "not_run");
    assert!(last.failed.is_empty(), "{}", run.show());
    assert_eq!(without_changed(&last.not_run), ["diff-check"]);
    assert_eq!(run.code, Some(1));
}

#[test]
fn an_option_shaped_base_is_never_passed_to_git() {
    let f = Fixture::new();
    // `git merge-base --all HEAD` fails by itself; `--octopus HEAD` would answer a commit.
    for base in ["--all", "--octopus"] {
        let run = f.run_with(&[], &[("SELF_CHECK_BASE", base)]);
        assert!(
            run.rest("diff-check")
                .starts_with(&format!("not_run (no base: '{base}'")),
            "{}",
            run.show()
        );
        assert_eq!(without_changed(&run.last().not_run), ["diff-check"]);
    }
}

// AC-4: the heavy slot. Its refusal means not run, never failed and never passed.

#[test]
fn heavy_items_run_in_the_slot_under_a_per_run_name() {
    let f = Fixture::with_slot();
    let run = f.run(&[]);
    run.clean_pass();
    let slot = f.slot_recorded();
    let unchanged: Vec<&String> = slot
        .iter()
        .filter(|line| !line.ends_with(MANIFEST_CHECK))
        .collect();
    assert_eq!(unchanged.len(), HEAVY.len(), "{slot:?}");
    let name = slot_name(&slot[0]);
    assert!(slot.iter().all(|line| slot_name(line) == name), "{slot:?}");
    let pid = name.strip_prefix("self-check-repo-").unwrap_or_default();
    assert!(
        !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()),
        "{name}"
    );
    // Light items never take a slot; the heavy ones still ran their command.
    assert!(
        !slot
            .iter()
            .any(|l| l.ends_with(FMT) || l.ends_with(PACKAGE_INSPECT) || l.contains("rustfmt")),
        "{slot:?}"
    );
    assert_eq!(f.kept(), kept_commands());
    // Two runs, two names: runs never share a queue name.
    f.forget();
    f.run(&[]);
    assert_ne!(slot_name(&f.slot_recorded()[0]), name);
}

#[test]
fn the_slot_name_can_be_set() {
    let f = Fixture::with_slot();
    f.run_with(&[], &[("MOAI_HEAVY_SLOT_NAME", "lane-7")]);
    let slot = f.slot_recorded();
    assert!(!slot.is_empty());
    assert!(
        slot.iter().all(|line| slot_name(line) == "lane-7"),
        "{slot:?}"
    );
}

#[test]
fn a_slot_refusal_is_not_run_and_not_a_failure() {
    let f = Fixture::with_slot();
    let run = f.run_with(&[], &[("STUB_SLOT_REFUSE", "1")]);
    assert_eq!(run.code, Some(1), "{}", run.show());
    for label in HEAVY {
        assert_eq!(run.rest(label), refused_line(label), "{label}");
    }
    run.passed("fmt");
    let last = run.last();
    assert_eq!(last.result, "not_run");
    assert!(last.failed.is_empty(), "{}", run.show());
    assert_eq!(without_changed(&last.not_run), strings(&HEAVY));
    // No heavy command ran; the light ones did.
    assert!(!f.recorded().iter().any(|l| l.starts_with("cargo test ")));
    assert!(f.recorded().contains(&FMT.to_string()));
}

#[test]
fn a_failure_beside_a_refusal_is_still_a_fail() {
    let f = Fixture::with_slot();
    let run = f.run_with(
        &[],
        &[("STUB_SLOT_REFUSE", "1"), ("STUB_FAIL", "fmt --check")],
    );
    let last = run.last();
    assert_eq!(last.result, "fail", "{}", run.show());
    assert_eq!(last.failed, ["fmt"]);
    assert_eq!(run.code, Some(1));
}

#[test]
fn a_command_failure_inside_the_slot_is_a_failure() {
    let f = Fixture::with_slot();
    let run = f.run_with(&[], &[("STUB_FAIL", "clippy")]);
    assert!(run.rest("clippy").starts_with("exit=3 "), "{}", run.show());
    assert_eq!(run.last().failed, ["clippy"]);
}

// AC-4: `--pre-ready`.

fn pre_ready_fixture() -> Fixture {
    let f = Fixture::new();
    f.pre_ready(true, true);
    f
}

fn spec_check_call(id: &str) -> String {
    format!("moai-cli spec check {id} --closure --project .")
}

#[test]
fn pre_ready_runs_only_its_items_in_order_and_passes() {
    let f = pre_ready_fixture();
    let run = f.run(&["--pre-ready"]);
    run.clean_pass();
    assert_eq!(run.labels(), strings(&PRE_READY_LABELS), "{}", run.show());
    for label in PRE_READY_LABELS.iter().filter(|l| !changed_label(l)) {
        run.passed(label);
    }
    assert_eq!(
        f.kept(),
        [
            FMT.to_string(),
            FMT_OPS.to_string(),
            spec_check_call("SPEC-20261119-demo"),
            SKILL_PACKAGE.to_string(),
        ]
    );
}

#[test]
fn pre_ready_without_a_built_binary_spec_check_is_not_run() {
    let f = pre_ready_fixture();
    fs::remove_file(f.path(BUILT_CLI)).unwrap();
    let run = f.run(&["--pre-ready"]);
    assert_eq!(run.code, Some(1), "{}", run.show());
    assert_eq!(
        run.rest("spec-check"),
        format!("not_run (no built moai-cli: {BUILT_CLI})")
    );
    let last = run.last();
    assert_eq!(last.result, "not_run");
    assert!(last.failed.is_empty(), "{}", run.show());
    assert_eq!(without_changed(&last.not_run), ["spec-check"]);
    assert!(!f.recorded().iter().any(|l| l.contains("spec check")));
    // The items that need no binary still ran.
    run.passed("skill-package");
}

#[test]
fn pre_ready_every_source_of_the_stale_rule_makes_the_binary_stale() {
    for name in ["Cargo.toml", "Cargo.lock", "build.rs", "src/ops/a.rs"] {
        let f = pre_ready_fixture();
        if !f.path(name).exists() {
            f.put(name, "x\n");
        }
        f.set_age(name, Age::Newer);
        let run = f.run(&["--pre-ready"]);
        assert_eq!(
            run.rest("spec-check"),
            format!("not_run (stale moai-cli: {BUILT_CLI} is older than {name})"),
            "{name}"
        );
        assert_eq!(without_changed(&run.last().not_run), ["spec-check"]);
        assert_eq!(run.code, Some(1), "{name}");
    }
    // The other side of the rule: a source older than the binary is not stale.
    for name in ["Cargo.lock", "build.rs"] {
        let f = pre_ready_fixture();
        f.put(name, "x\n");
        f.set_age(name, Age::Older);
        f.run(&["--pre-ready"]).passed("spec-check");
    }
}

#[test]
fn pre_ready_the_binary_path_can_be_named() {
    let f = pre_ready_fixture();
    let elsewhere = f.record("elsewhere-moai-cli");
    fs::rename(f.path(BUILT_CLI), &elsewhere).unwrap();
    let run = f.run_with(
        &["--pre-ready"],
        &[("MOAI_CLI_BIN", elsewhere.to_str().unwrap())],
    );
    run.clean_pass();
    run.passed("spec-check");
    assert!(f
        .recorded()
        .contains(&spec_check_call("SPEC-20261119-demo")));
}

fn spec_file() -> String {
    format!("{SPECS_DIR}/SPEC-20261119-demo/spec.md")
}

fn spec_answer(f: &Fixture, exit: &str, out: &str) -> Run {
    f.run_with(
        &["--pre-ready"],
        &[("STUB_SPEC_EXIT", exit), ("STUB_SPEC_OUT", out)],
    )
}

#[test]
fn pre_ready_a_draft_specs_closure_status_alone_passes_spec_check() {
    let f = pre_ready_fixture();
    let out = format!(
        "spec check refused: 1 error(s): {} closure_status",
        spec_file()
    );
    let run = spec_answer(&f, "1", &out);
    run.passed("spec-check");
    assert!(run.last().failed.is_empty(), "{}", run.show());
}

#[test]
fn pre_ready_any_other_code_fails_spec_check_even_beside_closure_status() {
    let f = pre_ready_fixture();
    let spec = spec_file();
    for out in [
        format!("{spec}:31 req_gears; {spec} closure_status"),
        format!("{spec} closure_result"),
        format!("{spec} closure_status; {spec} closure_result"),
    ] {
        let run = spec_answer(&f, "1", &out);
        assert!(
            run.rest("spec-check").starts_with("exit=1 "),
            "{out}\n{}",
            run.show()
        );
        assert_eq!(run.last().failed, ["spec-check"], "{out}");
        assert_eq!(run.code, Some(1), "{out}");
    }
}

#[test]
fn pre_ready_a_refusal_with_no_readable_code_fails_spec_check() {
    let f = pre_ready_fixture();
    let run = spec_answer(&f, "2", "crashed");
    assert_eq!(run.last().failed, ["spec-check"], "{}", run.show());
}

#[test]
fn pre_ready_no_changed_spec_is_a_skip_that_needs_no_binary() {
    let f = Fixture::new();
    f.pre_ready(false, false);
    let run = f.run(&["--pre-ready"]);
    assert_eq!(run.rest("spec-check"), "skip (no changed SPEC)");
    run.clean_pass();
}

#[test]
fn pre_ready_a_base_that_does_not_resolve_is_not_run_for_diff_and_spec_checks() {
    let f = pre_ready_fixture();
    let run = f.run_with(&["--pre-ready"], &[("SELF_CHECK_BASE", "no-such-branch")]);
    for label in ["diff-check", "spec-check"] {
        assert!(
            run.rest(label)
                .starts_with("not_run (no base: 'no-such-branch'"),
            "{label}: {}",
            run.show()
        );
    }
    assert_eq!(run.last().not_run, ["diff-check", "spec-check"]);
}

#[test]
fn pre_ready_a_missing_test_file_is_a_skip_with_the_reason() {
    let f = pre_ready_fixture();
    fs::remove_file(f.path("tests/product_cli.rs")).unwrap();
    let run = f.run(&["--pre-ready"]);
    assert_eq!(run.rest("skill-package"), "skip (no tests/product_cli.rs)");
    assert!(!f.recorded().contains(&SKILL_PACKAGE.to_string()));
}

#[test]
fn pre_ready_a_failing_item_is_named_and_the_later_items_still_run() {
    let f = pre_ready_fixture();
    let run = f.run_with(&["--pre-ready"], &[("STUB_FAIL", "fmt --check")]);
    assert_eq!(run.last().failed, ["fmt"], "{}", run.show());
    run.passed("skill-package");
}

#[test]
fn pre_ready_dry_run_lists_the_items_and_runs_nothing() {
    let f = pre_ready_fixture();
    fs::create_dir_all(f.path(LOG_DIR)).unwrap();
    let run = f.run_with(&["--pre-ready"], &[("SELF_CHECK_DRY_RUN", "1")]);
    assert_eq!(run.code, Some(1), "{}", run.show());
    assert_eq!(run.labels(), strings(&PRE_READY_LABELS));
    for label in PRE_READY_LABELS {
        assert!(run.rest(label).starts_with("dry-run "), "{}", run.show());
    }
    assert!(f.recorded().is_empty(), "{:?}", f.recorded());
    assert!(run.last().dry_run, "{}", run.show());
}

#[test]
fn pre_ready_a_new_uncommitted_spec_is_checked_too() {
    let f = pre_ready_fixture();
    f.spec("SPEC-20261119-fresh");
    let run = f.run(&["--pre-ready"]);
    run.clean_pass();
    assert!(
        run.rest("spec-check")
            .ends_with("(SPEC-20261119-demo SPEC-20261119-fresh)"),
        "{}",
        run.show()
    );
    assert!(f
        .recorded()
        .contains(&spec_check_call("SPEC-20261119-fresh")));
}

#[test]
fn pre_ready_one_failing_spec_among_two_fails_the_item_and_both_are_checked() {
    let f = pre_ready_fixture();
    f.spec("SPEC-20261119-second");
    let out = format!("{} closure_result", spec_file());
    let run = f.run_with(
        &["--pre-ready"],
        &[
            ("STUB_SPEC_ONLY", "SPEC-20261119-second"),
            ("STUB_SPEC_EXIT", "1"),
            ("STUB_SPEC_OUT", &out),
        ],
    );
    assert_eq!(run.last().failed, ["spec-check"], "{}", run.show());
    let calls = f.recorded();
    let checks = calls
        .iter()
        .filter(|l| l.starts_with("moai-cli spec check "))
        .count();
    assert_eq!(checks, 2, "{calls:?}");
}

// AC-4: the numbers the script copies from the product.

fn checked_in(rel: &str) -> String {
    fs::read_to_string(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn the_bound_is_the_profile_limit() {
    let want = format!("limit={LIMIT} ");
    assert!(checked_in(SCRIPT).lines().any(|l| l.starts_with(&want)));
}

#[test]
fn the_refusal_code_is_the_slot_busy_code() {
    let want = format!("slot_refused={BUSY} ");
    assert!(checked_in(SCRIPT).lines().any(|l| l.starts_with(&want)));
}

// AC-4: one build folder per worktree. The check scripts and the documents set no
// CARGO_TARGET_DIR, and the scripts turn incremental output off.

const CHECK_SCRIPTS: [&str; 2] = ["tools/local_check.sh", SCRIPT];
const SETS_TARGET_DIR: &str = "CARGO_TARGET_DIR=";

#[test]
fn the_check_scripts_turn_incremental_output_off() {
    for rel in CHECK_SCRIPTS {
        assert!(
            checked_in(rel)
                .lines()
                .any(|l| l == "export CARGO_INCREMENTAL=0"),
            "{rel}"
        );
    }
}

#[test]
fn the_check_scripts_set_no_cargo_target_dir() {
    for rel in CHECK_SCRIPTS {
        let set: Vec<String> = checked_in(rel)
            .lines()
            .filter(|l| !l.trim_start().starts_with('#') && l.contains(SETS_TARGET_DIR))
            .map(str::to_string)
            .collect();
        assert!(set.is_empty(), "{rel}: {set:?}");
    }
}

#[test]
fn cargo_gets_incremental_off_and_no_target_dir_from_the_script() {
    let f = Fixture::new();
    f.run(&[]);
    let envs = f.lines_of("envs");
    assert!(!envs.is_empty());
    assert!(
        envs.iter().all(|l| l == "target_dir=unset incremental=0"),
        "{envs:?}"
    );
}

#[test]
fn claude_md_says_not_to_set_cargo_target_dir() {
    assert!(checked_in("CLAUDE.md").contains("`<worktree>/target/`; do not set `CARGO_TARGET_DIR`"));
}

#[test]
fn no_rule_in_claude_md_assigns_a_per_session_target_dir() {
    assert!(!checked_in("CLAUDE.md").contains("CARGO_TARGET_DIR=/tmp/"));
}

#[test]
fn the_lane_loop_contract_row_names_the_worktree_target() {
    assert!(checked_in("docs/lane-loop-contract.md").contains(
        "빌드 폴더는 worktree 안 `target/` 하나(`CARGO_TARGET_DIR` 지정 안 함, #2380 WT-2)"
    ));
}

#[test]
fn the_how_to_commands_set_no_target_dir() {
    // Inside `sh` blocks only: prose that records a past measurement may name it.
    for rel in [
        "docs/protocol-v1.md",
        "docs/message-test-isolation.md",
        "docs/e2e-matrix.md",
    ] {
        let text = checked_in(rel);
        let blocks: Vec<&str> = text
            .split("```sh\n")
            .skip(1)
            .filter_map(|tail| tail.split_once("```"))
            .map(|(block, _)| block)
            .collect();
        assert!(!blocks.is_empty(), "{rel}: no sh block");
        for block in blocks {
            let sets = block
                .match_indices("CARGO_TARGET_DIR")
                .any(|(at, name)| block[at + name.len()..].trim_start().starts_with('='));
            assert!(!sets, "{rel}: {block}");
        }
    }
}

// SPEC-20261129-manifest-python-removal AC-2: the `manifest` item runs the check built from the
// checked tree.

#[test]
fn manifest_runs_the_check_of_the_checked_tree_in_its_place() {
    let f = Fixture::new();
    let run = f.run(&[]);
    assert_eq!(
        run.rest("manifest"),
        format!("exit=0 log={LOG_DIR}/manifest.log cmd={MANIFEST_CHECK}"),
        "{}",
        run.show()
    );
    assert_eq!(f.recorded(), strings(&COMMANDS));
    run.clean_pass();
}

#[test]
fn manifest_failure_fails_the_run_and_the_later_items_still_run() {
    let f = Fixture::new();
    let run = f.run_with(&[], &[("STUB_FAIL", "skill-manifest check")]);
    assert!(
        run.rest("manifest").starts_with("exit=3 "),
        "{}",
        run.show()
    );
    run.passed("diff-check");
    let last = run.last();
    assert_eq!(last.result, "fail");
    assert_eq!(last.failed, ["manifest"]);
    assert_eq!(run.code, Some(1));
}

#[test]
fn manifest_failure_fails_the_pre_ready_run() {
    let f = pre_ready_fixture();
    let run = f.run_with(&["--pre-ready"], &[("STUB_FAIL", "skill-manifest check")]);
    assert!(
        run.rest("manifest").starts_with("exit=3 "),
        "{}",
        run.show()
    );
    run.passed("skill-package");
    let last = run.last();
    assert_eq!(last.result, "fail");
    assert_eq!(last.failed, ["manifest"]);
    assert_eq!(run.code, Some(1));
}

#[test]
fn manifest_is_not_skipped_when_the_manifest_file_is_missing() {
    for args in [&[][..], &["--pre-ready"]] {
        let f = pre_ready_fixture();
        assert!(!f
            .path("skills/moai/references/source-manifest.json")
            .exists());
        // The fake stands in for the real command, which fails without a manifest
        // (tests/skill_manifest_cli.rs, `check_without_a_manifest...`).
        let run = f.run_with(args, &[("STUB_FAIL", "skill-manifest check")]);
        assert!(
            run.rest("manifest").starts_with("exit=3 "),
            "{args:?}\n{}",
            run.show()
        );
        assert!(f.recorded().contains(&MANIFEST_CHECK.to_string()));
        assert_eq!(run.last().result, "fail", "{args:?}");
    }
}

#[test]
fn manifest_is_skipped_only_without_a_skill_package_or_a_cargo_project() {
    for (gone, want) in [
        (SKILL, format!("skip (no {SKILL})")),
        ("Cargo.toml", "skip (no Cargo.toml)".to_string()),
    ] {
        for args in [&[][..], &["--pre-ready"]] {
            let f = pre_ready_fixture();
            fs::remove_file(f.path(gone)).unwrap();
            let run = f.run(args);
            assert_eq!(run.rest("manifest"), want, "{args:?}\n{}", run.show());
            assert!(!f.recorded().contains(&MANIFEST_CHECK.to_string()));
        }
    }
}

#[test]
fn manifest_runs_in_a_heavy_slot() {
    let f = Fixture::with_slot();
    f.run(&[]).clean_pass();
    let slot = f.slot_recorded();
    let lines: Vec<&String> = slot
        .iter()
        .filter(|l| l.ends_with(&format!(" -- {MANIFEST_CHECK}")))
        .collect();
    assert_eq!(lines.len(), 1, "{slot:?}");
    // The cargo slot folder, not one of its own.
    assert!(!lines[0].contains(" --dir "), "{slot:?}");
}

#[test]
fn manifest_refused_slot_is_not_run_never_a_pass() {
    for args in [&[][..], &["--pre-ready"]] {
        let f = Fixture::with_slot();
        f.pre_ready(true, true);
        let run = f.run_with(args, &[("STUB_SLOT_REFUSE_ONLY", "skill-manifest check")]);
        assert_eq!(
            run.rest("manifest"),
            refused_line("manifest"),
            "{args:?}\n{}",
            run.show()
        );
        let last = run.last();
        assert_eq!(last.result, "not_run", "{args:?}");
        assert!(last.failed.is_empty(), "{}", run.show());
        assert_eq!(last.not_run, ["manifest"], "{args:?}");
        assert_eq!(run.code, Some(1), "{args:?}");
        assert!(!f.recorded().contains(&MANIFEST_CHECK.to_string()));
    }
}

#[test]
fn manifest_pre_ready_runs_its_items_and_commands_in_order() {
    let f = pre_ready_fixture();
    let run = f.run(&["--pre-ready"]);
    run.clean_pass();
    assert_eq!(run.labels(), strings(&PRE_READY_LABELS));
    for label in PRE_READY_LABELS {
        run.passed(label);
    }
    assert_eq!(
        f.recorded(),
        [
            FMT.to_string(),
            FMT_OPS.to_string(),
            MANIFEST_CHECK.to_string(),
            spec_check_call("SPEC-20261119-demo"),
            PY_SOURCE_MANIFEST.to_string(),
            PY_REPO_SCANS.to_string(),
            SKILL_PACKAGE.to_string(),
        ]
    );
}

#[test]
fn manifest_pre_ready_cargo_items_run_in_the_heavy_slot_and_a_refusal_is_not_run() {
    let f = Fixture::with_slot();
    f.pre_ready(true, true);
    f.run(&["--pre-ready"]).clean_pass();
    let slot = f.slot_recorded();
    // What stands after the slot's own `--`, the first one of the line.
    let commands: Vec<&str> = slot
        .iter()
        .filter_map(|l| l.split_once(" -- ").map(|(_, command)| command))
        .collect();
    assert_eq!(
        commands,
        [
            MANIFEST_CHECK,
            PY_SOURCE_MANIFEST,
            PY_REPO_SCANS,
            SKILL_PACKAGE
        ],
        "{slot:?}"
    );
    assert!(!slot.iter().any(|l| l.contains(" --dir ")), "{slot:?}");

    f.forget();
    let run = f.run_with(&["--pre-ready"], &[("STUB_SLOT_REFUSE", "1")]);
    let heavy = [
        "manifest",
        "py-source-manifest",
        "py-repo-scans",
        "skill-package",
    ];
    for label in heavy {
        assert_eq!(run.rest(label), refused_line(label), "{label}");
    }
    let last = run.last();
    assert_eq!(last.result, "not_run");
    assert!(last.failed.is_empty(), "{}", run.show());
    assert_eq!(last.not_run, heavy);
}

#[test]
fn manifest_pre_ready_a_failing_source_or_scan_test_fails_the_run() {
    for (words, label) in [
        ("--test source_manifest_facts", "py-source-manifest"),
        ("--test repo_scans_table", "py-repo-scans"),
    ] {
        let f = pre_ready_fixture();
        let run = f.run_with(&["--pre-ready"], &[("STUB_FAIL", words)]);
        assert!(
            run.rest(label).starts_with("exit=3 "),
            "{label}\n{}",
            run.show()
        );
        assert_eq!(run.last().failed, [label]);
        assert_eq!(run.code, Some(1), "{label}");
    }
}

#[test]
fn manifest_pre_ready_the_repo_scan_test_needs_no_built_binary() {
    let f = Fixture::new();
    f.pre_ready(true, false);
    let run = f.run(&["--pre-ready"]);
    run.passed("py-repo-scans");
    assert_eq!(run.last().not_run, ["spec-check"], "{}", run.show());
}

#[test]
fn manifest_pre_ready_a_missing_repo_scan_test_file_is_a_skip() {
    let f = pre_ready_fixture();
    fs::remove_file(f.path("tests/repo_scans_table.rs")).unwrap();
    let run = f.run(&["--pre-ready"]);
    assert_eq!(
        run.rest("py-repo-scans"),
        "skip (no tests/repo_scans_table.rs)",
        "{}",
        run.show()
    );
    assert!(!f.recorded().contains(&PY_REPO_SCANS.to_string()));
}

// SPEC-20261129-manifest-python-removal AC-3: no mode of the script runs Python.

#[test]
fn no_python_in_the_default_run() {
    let f = Fixture::with_slot();
    f.python_bait();
    let run = f.run(&[]);
    assert!(f.python_calls().is_empty(), "{:?}", f.python_calls());
    assert!(
        !run.labels().iter().any(|l| l == "python"),
        "{}",
        run.show()
    );
    let slot = f.slot_recorded();
    assert!(
        !slot
            .iter()
            .any(|l| l.contains("python3") || l.contains(" --dir ")),
        "{slot:?}"
    );
    run.clean_pass();
}

#[test]
fn no_python_in_the_pre_ready_run() {
    let f = Fixture::with_slot();
    f.pre_ready(true, true);
    f.python_bait();
    let run = f.run(&["--pre-ready"]);
    assert!(f.python_calls().is_empty(), "{:?}", f.python_calls());
    let slot = f.slot_recorded();
    assert!(
        !slot
            .iter()
            .any(|l| l.contains("python3") || l.contains(" --dir ")),
        "{slot:?}"
    );
    run.clean_pass();
}

#[test]
fn no_python_full_python_is_a_usage_error() {
    let f = Fixture::new();
    for args in [
        &["--full-python"][..],
        &["--pre-ready", "--full-python"],
        &["--full-python", "--pre-ready"],
    ] {
        f.run(args).usage_error();
    }
    assert!(f.recorded().is_empty(), "{:?}", f.recorded());
}

#[test]
fn no_python_item_or_command_is_listed_by_a_dry_run() {
    for args in [&[][..], &["--pre-ready"]] {
        let f = pre_ready_fixture();
        f.python_bait();
        let run = f.run_with(args, &[("SELF_CHECK_DRY_RUN", "1")]);
        assert!(!run.stdout.contains("python3"), "{args:?}\n{}", run.show());
        assert!(
            !run.labels().iter().any(|l| l == "python"),
            "{args:?}\n{}",
            run.show()
        );
    }
}

#[test]
fn no_python_item_waits_for_a_base() {
    let f = Fixture::new();
    let run = f.run_with(&[], &[("SELF_CHECK_BASE", "no-such-branch")]);
    assert_eq!(run.last().not_run, ["diff-check"], "{}", run.show());
}
