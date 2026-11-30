//! SPEC-20261130-windows-target-check (AC-1 to AC-8): `check affected` lints the
//! `x86_64-pc-windows-msvc` target when the checked tree declares it and the range changes a Rust
//! path. AC-1 to AC-7 use temporary git repositories, a temporary HOME, temporary slot folders and
//! fake `cargo`, `rustc` and `rustfmt` scripts. AC-8 alone runs the real toolchain on a small
//! crate in a temporary folder, with a temporary HOME and a fresh cargo home.
#![cfg(unix)]
mod common;

use common::git::{git, git_ok};
use moai_cli::state_root::MOAI_DIR;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = common::MOAI_BIN;
const TRIPLE: &str = "x86_64-pc-windows-msvc";
const STEP: &str = "windows_clippy";
const CC: &str = "CC_x86_64_pc_windows_msvc";
const AR: &str = "AR_x86_64_pc_windows_msvc";
const CC_HYPHEN: &str = "CC_x86_64-pc-windows-msvc";
const AR_HYPHEN: &str = "AR_x86_64-pc-windows-msvc";

/// Roomy machine numbers (debug-only seam), so the test machine never decides the outcome.
const ROOMY: &str = "free_gb=1000,swap_pct=0";
const LIMITS: &str = r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#;

/// The command of the new step (REQ-2).
const COMMAND: [&str; 10] = [
    "cargo",
    "clippy",
    "--locked",
    "--offline",
    "--all-targets",
    "--target",
    TRIPLE,
    "--",
    "-D",
    "warnings",
];

/// The summary keys of a run of the shared fixture that plans no new step.
const KEYS_WITHOUT_STEP: [&str; 10] = [
    "base",
    "head",
    "targets",
    "scans",
    "test-threads",
    "diff_check",
    "fmt",
    "clippy",
    "test",
    "result",
];

const DIST: (&str, &str) = (
    "dist-workspace.toml",
    "[dist]\ntargets = [\"x86_64-pc-windows-msvc\"]\n",
);
const ZETA: (&str, &str) = ("tests/zeta_cli.rs", "fn main() {}\n");
const LIB: (&str, &str) = ("src/lib.rs", "// a\n");
const LIB_CHANGED: (&str, &str) = ("src/lib.rs", "// b\n");

/// A profile that declares `windows` in `ci.systems` and no other Windows declaration.
const PROFILE: &str = r#"{"schema_version":2,"project_id":"demo","purpose":"Build a small editor","tools":["Rust"],"development_methods":["TDD"],"hosts":["claude"],"ci":{"kind":"cli","systems":["linux","windows"],"deploy":{"enabled":false},"visibility":"public","strict":"report"}}"#;

/// Fake cargo: one line per call with the target-named compiler variables it saw, and in a second
/// log (`$PROBE_OUT.wrappers`) one line per call with the rustc wrapper variables, each as
/// `set:<value>` when set (`set:` is set and empty) and `:` when unset. The call for the Windows
/// target prints a marker and exits `FAKE_WIN_EXIT`.
const FAKE_CARGO: &str = r#"#!/bin/sh
echo "$* | CC=${CC_x86_64_pc_windows_msvc-unset} AR=${AR_x86_64_pc_windows_msvc-unset}" >> "$PROBE_OUT"
echo "$* | RUSTC_WRAPPER=${RUSTC_WRAPPER+set}:$RUSTC_WRAPPER CARGO_BUILD_RUSTC_WRAPPER=${CARGO_BUILD_RUSTC_WRAPPER+set}:$CARGO_BUILD_RUSTC_WRAPPER" >> "$PROBE_OUT.wrappers"
case " $* " in
  *" --target x86_64-pc-windows-msvc "*)
    echo FAKE-WINDOWS-CLIPPY
    exit "${FAKE_WIN_EXIT:-0}"
    ;;
esac
exit 0
"#;

/// Fake rustc: logs `rustc <args>`, exits `FAKE_RUSTC_EXIT` when set, and answers the target
/// library folder with `FAKE_LIBDIR`.
const FAKE_RUSTC: &str = r#"#!/bin/sh
echo "rustc $*" >> "$PROBE_OUT"
if [ -n "$FAKE_RUSTC_EXIT" ]; then exit "$FAKE_RUSTC_EXIT"; fi
case " $* " in
  *" --print target-libdir "*) echo "$FAKE_LIBDIR" ;;
esac
exit 0
"#;

const FAKE_RUSTFMT: &str = "#!/bin/sh\nexit 0\n";

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A repository with one commit on top of the base.
struct Fixture {
    _dir: tempfile::TempDir,
    /// The canonical top folder, as the product names it.
    root: PathBuf,
    base: String,
    head: String,
}

impl Fixture {
    fn new(base_files: &[(&str, &str)], changed: &[(&str, &str)], deleted: &[&str]) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let p = root.as_path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        for (rel, text) in base_files {
            put(p, rel, text);
        }
        // The summary line says `names=unreadable` for a tree whose crate names cannot be read
        // (SPEC-20261129-retire-moai-cli-name REQ-5), so a fixture that gives no manifest gets one.
        if !base_files.iter().any(|(rel, _)| *rel == "Cargo.toml") {
            put(p, "Cargo.toml", "[package]\nname = \"demo\"\n");
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        for (rel, text) in changed {
            put(p, rel, text);
        }
        for rel in deleted {
            fs::remove_file(p.join(rel)).unwrap();
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        Fixture {
            _dir: dir,
            root,
            base,
            head,
        }
    }

    /// The shared fixture: a declared Windows target and a changed `.rs` file.
    fn declared() -> Fixture {
        Fixture::new(&[DIST, ZETA, LIB], &[LIB_CHANGED], &[])
    }

    fn range(&self) -> String {
        format!("{}..{}", self.base, self.head)
    }

    fn stand_in_folder(&self) -> PathBuf {
        self.root.join("target").join("windows-stand-ins")
    }

    fn stand_in(&self, name: &str) -> String {
        self.stand_in_folder().join(name).display().to_string()
    }
}

fn slot_folder() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("limits.json"), LIMITS).unwrap();
    d
}

/// `moai check affected <range>` on the fixture with a temporary HOME and none of the caller's
/// build, slot or compiler variables.
fn moai_check(fx: &Fixture, slots: &Path, out: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.args(["check", "affected", &fx.range(), "--dir"])
        .arg(&fx.root)
        .arg("--slot-dir")
        .arg(slots)
        .arg("--out")
        .arg(out)
        .env("HOME", home)
        .env("MOAI_TEST_MACHINE", ROOMY)
        .stdin(Stdio::null());
    for name in [
        "MOAI_HOME",
        "XDG_CACHE_HOME",
        "CARGO_TARGET_DIR",
        "MOAI_HEAVY_SLOT_FD",
        "RUST_TEST_THREADS",
        "NEXTEST_TEST_THREADS",
        "CC",
        "AR",
        "TARGET_CC",
        "TARGET_AR",
        CC,
        AR,
        CC_HYPHEN,
        AR_HYPHEN,
    ] {
        cmd.env_remove(name);
    }
    cmd
}

/// One run's surroundings with the fake tools first on PATH.
struct Run {
    tools: tempfile::TempDir,
    slots: tempfile::TempDir,
    out: tempfile::TempDir,
    home: tempfile::TempDir,
    /// An existing folder: the fake rustc's answer that the target is installed.
    libdir: tempfile::TempDir,
}

impl Run {
    fn new() -> Run {
        let tools = tempfile::tempdir().unwrap();
        for (name, script) in [
            ("cargo", FAKE_CARGO),
            ("rustc", FAKE_RUSTC),
            ("rustfmt", FAKE_RUSTFMT),
        ] {
            common::write_executable(&tools.path().join(name), script);
        }
        Run {
            tools,
            slots: slot_folder(),
            out: tempfile::tempdir().unwrap(),
            home: tempfile::tempdir().unwrap(),
            libdir: tempfile::tempdir().unwrap(),
        }
    }

    fn probe(&self) -> PathBuf {
        self.tools.path().join("calls.log")
    }

    fn command(&self, fx: &Fixture) -> Command {
        let git_dir = Command::new("sh")
            .args(["-c", "dirname \"$(command -v git)\""])
            .output()
            .unwrap();
        let path = format!(
            "{}:{}:/usr/bin:/bin",
            self.tools.path().display(),
            String::from_utf8_lossy(&git_dir.stdout).trim()
        );
        let mut cmd = moai_check(fx, self.slots.path(), self.out.path(), self.home.path());
        cmd.env("PATH", path)
            .env("PROBE_OUT", self.probe())
            .env("FAKE_LIBDIR", self.libdir.path())
            .env_remove("FAKE_RUSTC_EXIT")
            .env_remove("FAKE_WIN_EXIT");
        cmd
    }

    fn run(&self, fx: &Fixture) -> Value {
        answer(self.command(fx).output().unwrap())
    }

    fn list(&self, fx: &Fixture, extra: &[&str]) -> Value {
        let mut cmd = self.command(fx);
        cmd.arg("--list").args(extra);
        answer(cmd.output().unwrap())
    }

    /// The calls of the fake cargo: every line that is not the fake rustc's.
    fn cargo_calls(&self) -> Vec<String> {
        fs::read_to_string(self.probe())
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.starts_with("rustc "))
            .map(String::from)
            .collect()
    }

    fn calls_starting(&self, prefix: &str) -> Vec<String> {
        self.cargo_calls()
            .into_iter()
            .filter(|l| l.starts_with(prefix))
            .collect()
    }

    /// The cargo calls that name a target.
    fn target_calls(&self) -> Vec<String> {
        self.cargo_calls()
            .into_iter()
            .filter(|l| l.contains("--target"))
            .collect()
    }

    /// The host clippy calls: clippy without a target.
    fn host_clippy_calls(&self) -> Vec<String> {
        self.calls_starting("clippy ")
            .into_iter()
            .filter(|l| !l.contains("--target"))
            .collect()
    }

    /// The `RUSTC_WRAPPER` and `CARGO_BUILD_RUSTC_WRAPPER` states of the one fake cargo call whose
    /// line `pick` selects, read from the second log.
    fn wrappers_of(&self, pick: impl Fn(&str) -> bool) -> (String, String) {
        let mut log = self.probe().into_os_string();
        log.push(".wrappers");
        let text = fs::read_to_string(&log).unwrap_or_default();
        let calls: Vec<&str> = text.lines().filter(|l| pick(l)).collect();
        assert_eq!(calls.len(), 1, "not one matching call: {text}");
        let (_, env) = calls[0].rsplit_once(" | RUSTC_WRAPPER=").unwrap();
        let (rustc, build) = env.split_once(" CARGO_BUILD_RUSTC_WRAPPER=").unwrap();
        (rustc.to_string(), build.to_string())
    }
}

/// The `CC` and `AR` values a fake cargo call saw.
fn seen(line: &str) -> (String, String) {
    let (_, env) = line.rsplit_once(" | CC=").unwrap();
    let (cc, ar) = env.split_once(" AR=").unwrap();
    (cc.to_string(), ar.to_string())
}

/// The `result` of an answer on stdout; a run whose result is FAIL is still an `ok` answer.
fn answer(out: Output) -> Value {
    let text = String::from_utf8_lossy(&out.stdout);
    let at = text.find('{').unwrap_or(0);
    let v: Value = serde_json::from_str(&text[at..])
        .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], true, "{v}");
    v["result"].clone()
}

fn summary(v: &Value) -> &str {
    v["summary"]
        .as_str()
        .unwrap_or_else(|| panic!("no summary: {v}"))
}

/// The value of one `key=value` word of a summary line.
fn word<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(' ')
        .filter_map(|w| w.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

fn keys(line: &str) -> Vec<&str> {
    line.split(' ')
        .skip(1)
        .filter_map(|w| w.split_once('=').map(|(k, _)| k))
        .collect()
}

fn labels(v: &Value) -> Vec<&str> {
    v["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("no steps: {v}"))
        .iter()
        .map(|s| s["label"].as_str().unwrap())
        .collect()
}

fn step<'a>(v: &'a Value, label: &str) -> &'a Value {
    v["steps"]
        .as_array()
        .and_then(|steps| steps.iter().find(|s| s["label"] == label))
        .unwrap_or_else(|| panic!("no {label} step: {v}"))
}

/// The text of a step's log, whose file name ends `-<label>.log`.
fn step_log(v: &Value, label: &str) -> String {
    let path = step(v, label)["log"].as_str().unwrap();
    assert!(path.ends_with(&format!("-{label}.log")), "{path}");
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The fixture works: the plan holds the host clippy and the test step.
fn assert_plan_works(case: &str, plan: &Value) {
    let l = labels(plan);
    assert!(
        l.contains(&"clippy") && l.contains(&"test"),
        "{case}: {l:?}"
    );
}

/// `windows_clippy` stands between `clippy` and `test`, heavy, with the exact command.
fn assert_planned(case: &str, plan: &Value) {
    let l = labels(plan);
    let at = l
        .iter()
        .position(|x| *x == "clippy")
        .unwrap_or_else(|| panic!("{case}: {l:?}"));
    assert_eq!(
        l.get(at + 1..at + 3),
        Some(&[STEP, "test"][..]),
        "{case}: windows_clippy is not planned between clippy and test: {l:?}"
    );
    for label in ["clippy", STEP, "test"] {
        assert_eq!(step(plan, label)["heavy"], true, "{case}: {label}");
    }
    assert_eq!(
        step(plan, STEP)["command"],
        serde_json::json!(COMMAND),
        "{case}"
    );
}

/// The binary accepts the profile text, so the profile fixture is a real declaration.
fn assert_profile_is_accepted() {
    let root = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut child = Command::new(BIN)
        .arg("project-plan")
        .arg(root.path())
        .env("HOME", home.path())
        .env_remove("MOAI_HOME")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, PROFILE.as_bytes());
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    answer(out);
}

// SPEC-20261130-windows-target-check AC-1
#[test]
fn windows_step_is_planned_between_clippy_and_test() {
    assert_profile_is_accepted();
    // An area table lets `--card` stay on the card set for a change of `src/lib.rs`.
    let areas = ("tests/areas.toml", "[areas]\nzeta = [\"zeta\"]\n");
    let profile_path = format!("{MOAI_DIR}/project.yaml");
    let declarations: [(&str, (&str, &str)); 2] = [
        ("dist-workspace.toml", DIST),
        ("project profile", (profile_path.as_str(), PROFILE)),
    ];
    let mut plans: Vec<(String, Value)> = Vec::new();
    for (name, declaration) in declarations {
        let fx = Fixture::new(&[declaration, ZETA, LIB, areas], &[LIB_CHANGED], &[]);
        for (extra, selection) in [(&[][..], "full"), (&["--card"][..], "card")] {
            let r = Run::new();
            let plan = r.list(&fx, extra);
            let case = format!("{name} {selection}");
            assert_eq!(plan["selection"], selection, "{case}: {plan}");
            assert_plan_works(&case, &plan);
            assert!(
                fs::symlink_metadata(fx.stand_in_folder()).is_err(),
                "{case}: --list created the stand-in folder"
            );
            assert!(r.target_calls().is_empty(), "{case}: {:?}", r.cargo_calls());
            plans.push((case, plan));
        }
    }
    // The other Rust paths: only `Cargo.lock` changed, and only a `.rs` file deleted.
    let lock_only = Fixture::new(
        &[DIST, ZETA, LIB, ("Cargo.lock", "version = 3\n")],
        &[("Cargo.lock", "version = 4\n")],
        &[],
    );
    let delete_only = Fixture::new(
        &[DIST, ZETA, LIB, ("src/gone.rs", "// a\n")],
        &[],
        &["src/gone.rs"],
    );
    for (case, fx) in [
        ("only Cargo.lock changed", lock_only),
        ("only a .rs file deleted", delete_only),
    ] {
        let plan = Run::new().list(&fx, &[]);
        assert_eq!(plan["changed"], 1, "{case}: {plan}");
        assert_plan_works(case, &plan);
        plans.push((case.to_string(), plan));
    }
    for (case, plan) in &plans {
        assert_planned(case, plan);
    }
}

// SPEC-20261130-windows-target-check AC-2
#[test]
fn windows_step_is_absent_without_a_declaration_or_rust() {
    // The positive control, read first and judged last, so that today's failure still shows the
    // refusing cases below ran on working fixtures.
    let positive = Run::new().list(&Fixture::declared(), &[]);
    assert_plan_works("declared with a Rust change", &positive);

    let undeclared = Fixture::new(&[ZETA, LIB], &[LIB_CHANGED], &[]);
    let other_target = Fixture::new(
        &[
            (
                "dist-workspace.toml",
                "[dist]\ntargets = [\"x86_64-unknown-linux-gnu\"]\n",
            ),
            ZETA,
            LIB,
        ],
        &[LIB_CHANGED],
        &[],
    );
    let no_rust = Fixture::new(
        &[DIST, ZETA, LIB, ("README.md", "a\n")],
        &[("README.md", "b\n")],
        &[],
    );
    for (case, fx) in [
        ("no declaration", undeclared),
        ("another target only", other_target),
        ("only README.md changed", no_rust),
    ] {
        let r = Run::new();
        let plan = r.list(&fx, &[]);
        assert_plan_works(case, &plan);
        assert!(!labels(&plan).contains(&STEP), "{case}: {plan}");
        let v = r.run(&fx);
        let line = summary(&v);
        assert!(line.ends_with(" result=PASS"), "{case}: {line}");
        assert_eq!(keys(line), KEYS_WITHOUT_STEP, "{case}: {line}");
        assert!(!labels(&v).contains(&STEP), "{case}: {v}");
        for record in v["steps"].as_array().unwrap() {
            let mut names: Vec<&str> = record
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            names.sort_unstable();
            assert_eq!(names, ["command", "exit", "label", "log"], "{case}");
        }
        assert!(r.target_calls().is_empty(), "{case}: {:?}", r.cargo_calls());
    }
    assert_planned("declared with a Rust change", &positive);
}

// SPEC-20261130-windows-target-check AC-3
#[test]
fn windows_step_runs_with_stand_ins_and_its_failure_fails_the_run() {
    let fx = Fixture::declared();
    let r = Run::new();
    let v = r.run(&fx);
    let line = summary(&v);
    assert!(line.ends_with(" test=0 result=PASS"), "{line}");
    assert_eq!(word(line, "clippy"), Some("0"), "{line}");
    assert!(
        line.ends_with(" clippy=0 windows_clippy=0 test=0 result=PASS"),
        "no windows_clippy=0 between clippy and test: {line}"
    );
    let windows = r.target_calls();
    assert_eq!(windows.len(), 1, "{:?}", r.cargo_calls());
    assert!(
        windows[0].starts_with(&format!("{} |", COMMAND[1..].join(" "))),
        "{windows:?}"
    );
    assert_eq!(seen(&windows[0]), (fx.stand_in("cc"), fx.stand_in("ar")));
    let unset = ("unset".to_string(), "unset".to_string());
    let host = r.host_clippy_calls();
    assert_eq!(host.len(), 1, "{:?}", r.cargo_calls());
    assert_eq!(seen(&host[0]), unset, "{host:?}");
    let tests = r.calls_starting("nextest run ");
    assert_eq!(tests.len(), 1, "{:?}", r.cargo_calls());
    assert_eq!(seen(&tests[0]), unset, "{tests:?}");
    assert_eq!(step(&v, STEP)["exit"], 0, "{v}");
    assert_eq!(step(&v, STEP)["command"], serde_json::json!(COMMAND), "{v}");
    let log = step_log(&v, STEP);
    assert!(log.contains("FAKE-WINDOWS-CLIPPY"), "{log}");

    // A non-zero exit of the step fails the run and stops it before the tests.
    let fx = Fixture::declared();
    let r = Run::new();
    let mut cmd = r.command(&fx);
    cmd.env("FAKE_WIN_EXIT", "3");
    let v = answer(cmd.output().unwrap());
    let line = summary(&v);
    assert!(line.contains(" clippy=0 windows_clippy=3 "), "{line}");
    assert!(line.contains(" stopped_at=windows_clippy "), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    assert_eq!(word(line, "test"), None, "{line}");
    assert_eq!(v["skipped"], serde_json::json!(["test"]), "{v}");
    assert!(
        r.calls_starting("nextest run ").is_empty(),
        "{:?}",
        r.cargo_calls()
    );
    assert_eq!(step(&v, STEP)["exit"], 3, "{v}");
    let log = step_log(&v, STEP);
    assert!(log.contains("FAKE-WINDOWS-CLIPPY"), "{log}");
}

// SPEC-20261130-windows-target-check AC-4
#[test]
fn windows_step_keeps_a_compiler_the_user_set() {
    let mut runs = Vec::new();
    for (name, value) in [
        (CC, "/opt/user/cc"),
        (CC_HYPHEN, "/opt/user/cc-hyphen"),
        (AR, "/opt/user/ar"),
        (AR_HYPHEN, "/opt/user/ar-hyphen"),
    ] {
        let fx = Fixture::declared();
        let r = Run::new();
        let mut cmd = r.command(&fx);
        cmd.env(name, value);
        let v = answer(cmd.output().unwrap());
        let line = summary(&v).to_string();
        assert!(line.ends_with(" result=PASS"), "{name}: {line}");
        assert_eq!(word(&line, "clippy"), Some("0"), "{name}: {line}");
        assert_eq!(r.host_clippy_calls().len(), 1, "{:?}", r.cargo_calls());
        // What the Windows call must see: the user's value under the underscore spelling,
        // nothing under it when the user used the hyphen spelling, the stand-in for the other.
        let (cc, ar) = (fx.stand_in("cc"), fx.stand_in("ar"));
        let unset = "unset".to_string();
        let want = match name {
            CC => (value.to_string(), ar),
            CC_HYPHEN => (unset, ar),
            AR => (cc, value.to_string()),
            _ => (cc, unset),
        };
        runs.push((name, line, r.target_calls(), want));
    }
    for (name, line, windows, want) in runs {
        assert_eq!(
            windows.len(),
            1,
            "{name} set: no cargo call for the Windows target: {line}"
        );
        assert_eq!(seen(&windows[0]), want, "{name} set: {windows:?}");
    }
}

// SPEC-20261130-windows-target-check REQ-4 repair: no rustc wrapper in the step
#[test]
fn windows_step_runs_without_a_rustc_wrapper() {
    const RUSTC_VALUE: &str = "/opt/user/rustc-wrapper/sccache";
    const BUILD_VALUE: &str = "/opt/user/build-wrapper/sccache";
    const USER_CC: &str = "/opt/user/cc";
    // The control values are read in every case first; the Windows call is judged last, so a
    // failure there shows that the runs passed and the other calls saw what the caller had.
    let mut windows = Vec::new();
    for (case, wrapped, user_cc) in [
        ("the caller sets the wrappers", true, false),
        ("the caller sets neither", false, false),
        ("the caller sets the wrappers and a compiler", true, true),
    ] {
        let fx = Fixture::declared();
        let r = Run::new();
        let mut cmd = r.command(&fx);
        // The process that runs this test may carry wrapper variables of its own.
        if wrapped {
            cmd.env("RUSTC_WRAPPER", RUSTC_VALUE)
                .env("CARGO_BUILD_RUSTC_WRAPPER", BUILD_VALUE);
        } else {
            cmd.env_remove("RUSTC_WRAPPER")
                .env_remove("CARGO_BUILD_RUSTC_WRAPPER");
        }
        if user_cc {
            cmd.env(CC, USER_CC);
        }
        let v = answer(cmd.output().unwrap());
        let line = summary(&v);
        assert!(line.ends_with(" result=PASS"), "{case}: {line}");

        let callers = if wrapped {
            (format!("set:{RUSTC_VALUE}"), format!("set:{BUILD_VALUE}"))
        } else {
            (":".to_string(), ":".to_string())
        };
        let host = r.wrappers_of(|l| l.starts_with("clippy ") && !l.contains("--target"));
        assert_eq!(host, callers, "{case}: host clippy");
        let tests = r.wrappers_of(|l| l.starts_with("nextest run "));
        assert_eq!(tests, callers, "{case}: nextest run");

        let calls = r.target_calls();
        assert_eq!(calls.len(), 1, "{case}: {:?}", r.cargo_calls());
        let cc = if user_cc {
            USER_CC.to_string()
        } else {
            fx.stand_in("cc")
        };
        assert_eq!(seen(&calls[0]), (cc, fx.stand_in("ar")), "{case}");
        windows.push((case, r.wrappers_of(|l| l.contains("--target"))));
    }
    let empty = ("set:".to_string(), "set:".to_string());
    let want: Vec<_> = windows
        .iter()
        .map(|(case, _)| (*case, empty.clone()))
        .collect();
    assert_eq!(
        windows, want,
        "the Windows call must see both wrapper variables set and empty"
    );
}

// SPEC-20261130-windows-target-check AC-5
#[test]
fn windows_step_without_the_target_is_not_run() {
    let mut runs = Vec::new();
    for case in ["the library folder is missing", "rustc exits 1"] {
        let fx = Fixture::declared();
        let r = Run::new();
        let mut cmd = r.command(&fx);
        if case == "rustc exits 1" {
            cmd.env("FAKE_RUSTC_EXIT", "1");
        } else {
            cmd.env("FAKE_LIBDIR", r.libdir.path().join("missing"));
        }
        let v = answer(cmd.output().unwrap());
        let line = summary(&v);
        assert!(line.ends_with(" test=0 result=PASS"), "{case}: {line}");
        assert_eq!(word(line, "clippy"), Some("0"), "{case}: {line}");
        assert_eq!(
            r.calls_starting("nextest run ").len(),
            1,
            "{case}: {:?}",
            r.cargo_calls()
        );
        assert!(r.target_calls().is_empty(), "{case}: {:?}", r.cargo_calls());
        runs.push((case, v, r));
    }
    for (case, v, _run) in &runs {
        let line = summary(v);
        assert!(
            line.ends_with(" clippy=0 windows_clippy=not_run test=0 result=PASS"),
            "{case}: no windows_clippy=not_run between clippy and test: {line}"
        );
        let record = step(v, STEP);
        assert_eq!(record.get("exit"), Some(&Value::Null), "{case}: {record}");
        assert_eq!(record["state"], "not_run", "{case}: {record}");
        let reason = record["reason"].as_str().unwrap_or_default();
        assert!(!reason.trim().is_empty(), "{case}: {record}");
        let log = step_log(v, STEP);
        assert!(log.contains(reason), "{case}: {reason:?} not in {log:?}");
    }
}

/// The type, mode and content (or entries) of a path, the link itself never followed.
fn snapshot(path: &Path) -> String {
    let meta = fs::symlink_metadata(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mode = meta.permissions().mode();
    if meta.is_dir() {
        let mut names: Vec<_> = fs::read_dir(path)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        format!("dir {mode:o} {names:?}")
    } else {
        let kind = if meta.is_file() { "file" } else { "other" };
        format!("{kind} {mode:o} {:?}", fs::read(path).ok())
    }
}

fn victim_file(path: &Path) {
    fs::write(path, "victim\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
}

// SPEC-20261130-windows-target-check AC-6
#[test]
fn windows_stand_in_link_is_not_followed() {
    let mut runs = Vec::new();
    for case in [
        "the stand-in folder is a link",
        "cc is a link",
        "the stand-in folder is a file",
        "cc is a directory",
        "ar is a link",
    ] {
        let fx = Fixture::declared();
        let r = Run::new();
        let outside = tempfile::tempdir().unwrap();
        let folder = fx.stand_in_folder();
        fs::create_dir_all(folder.parent().unwrap()).unwrap();
        // The path that must stay as it was.
        let watched = match case {
            "the stand-in folder is a link" => {
                let victim = outside.path().join("victim");
                fs::create_dir(&victim).unwrap();
                symlink(&victim, &folder).unwrap();
                victim
            }
            "cc is a link" => {
                let victim = outside.path().join("victim");
                victim_file(&victim);
                fs::create_dir(&folder).unwrap();
                symlink(&victim, folder.join("cc")).unwrap();
                victim
            }
            "the stand-in folder is a file" => {
                victim_file(&folder);
                folder.clone()
            }
            "ar is a link" => {
                let victim = outside.path().join("victim");
                victim_file(&victim);
                fs::create_dir(&folder).unwrap();
                symlink(&victim, folder.join("ar")).unwrap();
                victim
            }
            _ => {
                fs::create_dir_all(folder.join("cc")).unwrap();
                folder.join("cc")
            }
        };
        let before = snapshot(&watched);
        let v = r.run(&fx);
        let line = summary(&v);
        assert_eq!(word(line, "clippy"), Some("0"), "{case}: {line}");
        assert_eq!(snapshot(&watched), before, "{case}: {line}");
        assert!(r.target_calls().is_empty(), "{case}: {:?}", r.cargo_calls());
        runs.push((case, v, r, outside));
    }
    for (case, v, _run, _outside) in &runs {
        let line = summary(v);
        let code = word(line, STEP).and_then(|c| c.parse::<i32>().ok());
        assert!(
            code.is_some_and(|c| c != 0),
            "{case}: no non-zero windows_clippy: {line}"
        );
        assert!(line.ends_with(" result=FAIL"), "{case}: {line}");
        let log = step_log(v, STEP);
        assert!(!log.trim().is_empty(), "{case}: the log gives no reason");
    }
}

// SPEC-20261130-windows-target-check AC-7
#[test]
fn windows_stand_ins_create_the_named_files() {
    let fx = Fixture::declared();
    let r = Run::new();
    let v = r.run(&fx);
    let line = summary(&v);
    assert!(line.ends_with(" test=0 result=PASS"), "{line}");
    let stand_ins = [fx.stand_in("cc"), fx.stand_in("ar")];
    for program in &stand_ins {
        assert!(
            Path::new(program).is_file(),
            "the run created no stand-in at {program}: {line}"
        );
    }
    for program in &stand_ins {
        // The arguments, and the one file the call must create.
        for (args, named) in [
            (&["-E", "x.c"][..], None),
            (&["-?"][..], None),
            (&["-nologo", "-Fo", "-c", "x.c"][..], Some("out.obj")),
            (&["-out:", "-nologo", "x.obj"][..], Some("out.lib")),
        ] {
            let work = tempfile::tempdir().unwrap();
            // `-Fo` and `-out:` take the path in the same argument.
            let args: Vec<String> = args
                .iter()
                .map(|a| match (*a, named) {
                    ("-Fo" | "-out:", Some(name)) => {
                        format!("{a}{}", work.path().join(name).display())
                    }
                    _ => a.to_string(),
                })
                .collect();
            let out = Command::new(program)
                .args(&args)
                .current_dir(work.path())
                .env("HOME", r.home.path())
                .env("PATH", "/usr/bin:/bin")
                .stdin(Stdio::null())
                .output()
                .unwrap_or_else(|e| panic!("{program} {args:?}: {e}"));
            assert!(out.status.success(), "{program} {args:?}: {out:?}");
            if named.is_none() {
                assert!(
                    out.stdout.is_empty() && out.stderr.is_empty(),
                    "{program} {args:?}: {out:?}"
                );
            }
            let made: Vec<String> = fs::read_dir(work.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            let want: Vec<String> = named.into_iter().map(String::from).collect();
            assert_eq!(made, want, "{program} {args:?}");
        }
    }
}

/// A command's trimmed stdout, `None` when it does not exit 0.
fn stdout_of(mut cmd: Command) -> Option<String> {
    let out = cmd.stdin(Stdio::null()).output().unwrap();
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

// SPEC-20261130-windows-target-check AC-8
#[test]
fn windows_only_type_error_fails_the_step() {
    // The toolchain of this package, asked from the package root (the test's working folder).
    let mut ask = Command::new("rustc");
    ask.args(["--print", "sysroot"]);
    let sysroot = stdout_of(ask).expect("rustc --print sysroot");
    let bin = Path::new(&sysroot).join("bin");
    // Whether the target is installed is decided here, never from the product's output.
    let mut ask = Command::new(bin.join("rustc"));
    ask.args(["--print", "target-libdir", "--target", TRIPLE]);
    let installed = stdout_of(ask).is_some_and(|dir| Path::new(&dir).is_dir());

    let manifest = "[package]\nname = \"tiny\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
                    [[bin]]\nname = \"moai-cli\"\npath = \"src/main.rs\"\n";
    let lock = "version = 4\n\n[[package]]\nname = \"tiny\"\nversion = \"0.1.0\"\n";
    let lib = "pub fn answer() -> u32 {\n    42\n}\n";
    let broken = "pub fn answer() -> u32 {\n    42\n}\n\n#[cfg(windows)]\n\
                  pub fn only_windows() -> u32 {\n    \"not a number\"\n}\n";
    let fx = Fixture::new(
        &[
            ("Cargo.toml", manifest),
            ("Cargo.lock", lock),
            ("src/lib.rs", lib),
            ("src/main.rs", "fn main() {}\n"),
            DIST,
        ],
        &[("src/lib.rs", broken)],
        &[],
    );
    let slots = slot_folder();
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let cargo_home = tempfile::tempdir().unwrap();
    let mut cmd = moai_check(&fx, slots.path(), out.path(), home.path());
    common::cargo::without_wrapper(&mut cmd);
    cmd.env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("CARGO_HOME", cargo_home.path());
    for name in [
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET",
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTC",
    ] {
        cmd.env_remove(name);
    }
    let v = answer(cmd.output().unwrap());
    let line = summary(&v);
    assert_eq!(word(line, "clippy"), Some("0"), "{line}: {v}");
    if !installed {
        assert_eq!(
            word(line, STEP),
            Some("not_run"),
            "no windows_clippy=not_run: {line}"
        );
        eprintln!("not_run: the {TRIPLE} standard library is not installed");
        return;
    }
    let code = word(line, STEP).and_then(|c| c.parse::<i32>().ok());
    assert!(
        code.is_some_and(|c| c != 0),
        "no non-zero windows_clippy: {line}"
    );
    assert_eq!(word(line, "stopped_at"), Some(STEP), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    let log = step_log(&v, STEP);
    assert!(log.contains("mismatched types"), "{log}");
}
