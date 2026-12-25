//! SPEC-20261125-check-fast-and-fix: `check fast <base>..<head>` runs the light checks and the
//! ledger tests, every one of them, and answers with every failure at once. Temporary git
//! repositories and a fake `cargo` script only: the real cargo, the real HOME and the machine's
//! heavy slots are never used.
// C-977: the fake `cargo` of this file is an extensionless sh script that Windows cannot start, so
// the tests that need it to run are `cfg(unix)` and their helpers may sit unused on Windows.
#![cfg_attr(windows, allow(dead_code))]
mod common;
use common::git::{git, git_ok};
use moai_cli::check_fast::{self, Entry, Options};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn put(root: &Path, rel: &str, text: &[u8]) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A slot folder whose limits file allows four heavy runs and asks for no free disk.
fn slot_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(
        d.path().join("limits.json"),
        r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    )
    .unwrap();
    d
}

/// A fake cargo: it logs its arguments beside itself, answers the nextest probe, accepts the format
/// check, and, when `fail_ledger` is set, fails a nextest run with one failure line on stderr, the
/// way nextest prints it.
fn fake_cargo(dir: &Path, fail_ledger: bool) -> PathBuf {
    let path = dir.join("fake-cargo");
    let script = "#!/bin/sh\n\
        here=$(dirname \"$0\")\n\
        echo \"$*\" >> \"$here/calls.log\"\n\
        case \"$1 $2\" in\n\
          \"nextest --version\") echo 'cargo-nextest 0.9.0'; exit 0 ;;\n\
          \"nextest run\")\n\
            if [ -e \"$here/fail-ledger\" ]; then\n\
              echo '        FAIL [   0.1s] repo_scans_table some_test' >&2\n\
              exit 1\n\
            fi\n\
            exit 0 ;;\n\
        esac\n\
        exit 0\n";
    fs::write(&path, script).unwrap();
    if fail_ledger {
        fs::write(dir.join("fail-ledger"), "").unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

/// A repository whose base commit holds every file of the ledger list (the files and functions the
/// list names, read from the list itself) and whose second commit changes `changed`.
struct Fixture {
    dir: tempfile::TempDir,
    base: String,
    head: String,
}

impl Fixture {
    fn new(changed: &[(&str, &[u8])]) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        put(p, "Cargo.toml", b"[package]\nname = \"fixture\"\n");
        put(p, "README.md", b"fixture\n");
        put(
            p,
            "tests/areas.toml",
            b"[areas]\ncard = [\"card\"]\nspec = [\"check\", \"repo\"]\n\n[solo]\nfiles = []\n",
        );
        let mut lib = String::new();
        for e in check_fast::LEDGER {
            match e {
                Entry::Target(name) => put(p, &format!("tests/{name}.rs"), b"fn main() {}\n"),
                Entry::Tests(name, fns) => {
                    let text: String = fns.iter().map(|f| format!("fn {f}() {{}}\n")).collect();
                    put(p, &format!("tests/{name}.rs"), text.as_bytes());
                }
                Entry::Lib(path) => {
                    lib.push_str(&format!(
                        "fn {}() {{}}\n",
                        path.rsplit("::").next().unwrap()
                    ));
                }
            }
        }
        put(p, "src/check_affected.rs", lib.as_bytes());
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]);
        for (rel, text) in changed {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]);
        Fixture { dir, base, head }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn range(&self) -> String {
        format!("{}..{}", self.base, self.head)
    }
}

/// The options of a run that uses the fake cargo, the private slot folder and the given log folder.
fn options(tools: &Path, slots: &Path, out: &Path, fail_ledger: bool) -> Options {
    Options {
        slot_dir: Some(slots.to_path_buf()),
        max: Some(4),
        // No caller floor: the slot folder's `limits.json` above asks for none.
        min_free_gb: None,
        out: Some(out.to_path_buf()),
        integration_ref: None,
        cargo: Some(fake_cargo(tools, fail_ledger)),
    }
}

fn labels(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["label"].as_str().unwrap().to_string())
        .collect()
}

/// AC-1: one failure planted in each of the four kinds of step; the single answer holds all four and
/// the run does not stop at the first. The fake cargo is never asked for clippy.
#[test]
#[cfg(unix)]
fn check_fast_collects_every_failure() {
    let fx = Fixture::new(&[
        ("docs/spacey.md", b"a line with a trailing space \n"),
        ("docs/no_end.md", b"the last line has no newline"),
        ("tests/zzzz_new.rs", b"fn main() {}\n"),
    ]);
    let tools = tempfile::tempdir().unwrap();
    let slots = slot_dir();
    let out = tempfile::tempdir().unwrap();
    let opts = options(tools.path(), slots.path(), out.path(), true);
    let answer = check_fast::run(fx.root(), &fx.range(), &opts).expect("the run answers");
    assert_eq!(answer["action"], "fast");
    assert_eq!(answer["result"], "FAIL", "{answer}");
    assert_eq!(answer["writes"], true);
    assert_eq!(
        labels(&answer, "steps"),
        ["diff_check", "fmt", "test_tables", "endline", "ledger"],
        "every step ran, in plan order"
    );
    assert_eq!(
        labels(&answer, "failures"),
        ["diff_check", "test_tables", "endline", "ledger"],
        "{answer}"
    );
    let failures = answer["failures"].as_array().unwrap();
    let ledger = failures.iter().find(|f| f["label"] == "ledger").unwrap();
    assert_eq!(ledger["exit"], 1);
    assert_eq!(
        ledger["tests"],
        serde_json::json!(["repo_scans_table some_test"])
    );
    let endline = failures.iter().find(|f| f["label"] == "endline").unwrap();
    let log = fs::read_to_string(endline["log"].as_str().unwrap()).unwrap();
    assert!(
        log.contains("docs/no_end.md: no newline at end of file; add one"),
        "{log}"
    );
    assert!(!log.contains("docs/spacey.md"), "{log}");
    let summary = answer["summary"].as_str().unwrap();
    assert!(summary.starts_with("check-fast "), "{summary}");
    assert!(summary.ends_with("result=FAIL"), "{summary}");
    assert!(summary.contains(" fmt=0 ") && summary.contains(" ledger=1 "));
    let calls = fs::read_to_string(tools.path().join("calls.log")).unwrap();
    assert!(!calls.contains("clippy"), "{calls}");
    assert!(calls.contains("nextest run --locked --offline --no-fail-fast"));
    assert!(calls.contains("fmt --all -- --check"));
}

/// A range with nothing wrong passes, so the failures above are the planted ones and not standing
/// ones, and the answer has no failure to list.
#[test]
#[cfg(unix)]
fn check_fast_passes_a_clean_range() {
    let fx = Fixture::new(&[("docs/ok.md", b"fine\n")]);
    let tools = tempfile::tempdir().unwrap();
    let slots = slot_dir();
    let out = tempfile::tempdir().unwrap();
    let opts = options(tools.path(), slots.path(), out.path(), false);
    let answer = check_fast::run(fx.root(), &fx.range(), &opts).expect("the run answers");
    assert_eq!(answer["result"], "PASS", "{answer}");
    assert!(
        answer["failures"].as_array().unwrap().is_empty(),
        "{answer}"
    );
    let summary = answer["summary"].as_str().unwrap();
    assert!(summary.ends_with("result=PASS"), "{summary}");
}

const TRAILER_BRANCH: &str = "spec/x-20261206";

/// The fixture's checkout moved onto a `spec/` branch at its head (no commit is made).
fn on_spec_branch(fx: &Fixture) {
    git_ok(fx.root(), &["switch", "-q", "-c", TRAILER_BRANCH]);
}

/// SPEC-20261206-cheap-checks-first REQ-6, AC-4: `check fast` over a `spec/` range that holds a
/// commit without `Moai-Spec` lists a failing `trailers` step after the end-line check and before
/// the ledger step, names the commit and the SPEC id read from the branch, and still runs the
/// ledger step (every light step runs, then the ledger).
#[test]
#[cfg(unix)]
fn check_fast_trailers_fail_a_spec_range_without_moai_spec() {
    let fx = Fixture::new(&[("docs/ok.md", b"fine\n")]);
    on_spec_branch(&fx);
    let tools = tempfile::tempdir().unwrap();
    let slots = slot_dir();
    let out = tempfile::tempdir().unwrap();
    let opts = options(tools.path(), slots.path(), out.path(), false);
    let answer = check_fast::run(fx.root(), &fx.range(), &opts).expect("the run answers");
    assert_eq!(answer["result"], "FAIL", "{answer}");
    assert_eq!(
        labels(&answer, "steps"),
        ["diff_check", "fmt", "endline", "trailers", "ledger"],
        "{answer}"
    );
    assert_eq!(labels(&answer, "failures"), ["trailers"], "{answer}");
    let failure = &answer["failures"].as_array().unwrap()[0];
    assert_eq!(failure["exit"], 1, "{answer}");
    let log = fs::read_to_string(failure["log"].as_str().unwrap()).unwrap();
    assert!(log.contains(&fx.head), "{log}");
    assert!(log.contains("missing_spec"), "{log}");
    assert!(log.contains("SPEC-20261206-x"), "{log}");
    let calls = fs::read_to_string(tools.path().join("calls.log")).unwrap();
    assert!(
        calls.contains("nextest run --locked --offline --no-fail-fast"),
        "the ledger step ran after the failed trailers step: {calls}"
    );
}

/// REQ-6, AC-4 (the miss direction): a `spec/` range whose commits carry `Moai-Spec` lists no
/// `trailers` step, and a range without the trailer on another branch lists none either; the
/// labels of a clean run stay as before.
#[test]
#[cfg(unix)]
fn check_fast_trailers_are_not_listed_for_a_clean_range() {
    let fx = Fixture::new(&[("docs/ok.md", b"fine\n")]);
    let tools = tempfile::tempdir().unwrap();
    let slots = slot_dir();
    let out = tempfile::tempdir().unwrap();
    let opts = options(tools.path(), slots.path(), out.path(), false);
    let plain = ["diff_check", "fmt", "endline", "ledger"];
    // The fixture's commits have no trailer and sit on `main`: no rule, no step.
    let answer = check_fast::run(fx.root(), &fx.range(), &opts).expect("the run answers");
    assert_eq!(labels(&answer, "steps"), plain, "{answer}");
    assert_eq!(answer["result"], "PASS", "{answer}");
    // On a `spec/` branch a commit with the trailer is clean.
    on_spec_branch(&fx);
    put(fx.root(), "docs/more.md", b"more\n");
    git_ok(fx.root(), &["add", "-A"]);
    git_ok(
        fx.root(),
        &[
            "commit",
            "-q",
            "-m",
            "docs: more\n\nMoai-Spec: SPEC-20261206-x",
        ],
    );
    let head = git(fx.root(), &["rev-parse", "HEAD"]);
    let range = format!("{}..{head}", fx.head);
    let answer = check_fast::run(fx.root(), &range, &opts).expect("the run answers");
    assert_eq!(labels(&answer, "steps"), plain, "{answer}");
    assert_eq!(answer["result"], "PASS", "{answer}");
    assert!(
        answer["failures"].as_array().unwrap().is_empty(),
        "{answer}"
    );
}

/// The run refuses a checkout that is not at the range head and one with a modified tracked file,
/// and starts nothing.
#[test]
fn check_fast_refuses_a_moved_or_dirty_checkout() {
    let fx = Fixture::new(&[("docs/ok.md", b"fine\n")]);
    let tools = tempfile::tempdir().unwrap();
    let opts = Options {
        out: Some(tools.path().join("out")),
        cargo: Some(fake_cargo(tools.path(), false)),
        ..Options::default()
    };
    put(fx.root(), "README.md", b"changed\n");
    let err = check_fast::run(fx.root(), &fx.range(), &opts).unwrap_err();
    assert!(err.contains("a tracked file is modified"), "{err}");
    git_ok(fx.root(), &["checkout", "-q", "--", "README.md"]);
    git_ok(fx.root(), &["checkout", "-q", &fx.base]);
    let err = check_fast::run(fx.root(), &fx.range(), &opts).unwrap_err();
    assert!(err.contains("the checkout is at"), "{err}");
    assert!(
        !tools.path().join("calls.log").exists(),
        "no program was started"
    );
}

/// A profile as the interview writes it, declaring one check.
const DECLARING: &[u8] = b"{\"schema_version\": 2, \"project_id\": \"demo\", \
    \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"TDD\"], \
    \"hosts\": [\"claude\"], \"checks\": [{\"id\": \"lint\", \"command\": \"echo lint\"}]}\n";

/// SPEC-20261221-declared-checks-with-rust AC-7 (REQ-11, REQ-12): with a root `Cargo.toml` and
/// declared checks, `check fast` plans the cargo steps and no `check:*` step.
#[test]
#[cfg(unix)]
fn a_mixed_repository_plans_cargo_and_no_declared_check() {
    let fx = Fixture::new(&[(moai_cli::project_state!("project.yaml"), DECLARING)]);
    let tools = tempfile::tempdir().unwrap();
    let slots = slot_dir();
    let out = tempfile::tempdir().unwrap();
    let opts = options(tools.path(), slots.path(), out.path(), false);
    let answer = check_fast::run(fx.root(), &fx.range(), &opts).expect("the run answers");
    assert_eq!(
        labels(&answer, "steps"),
        ["diff_check", "fmt", "endline", "ledger"],
        "{answer}"
    );
    assert_eq!(answer["result"], "PASS", "{answer}");
}

/// SPEC-20261221-declared-checks-with-rust AC-7 (REQ-12): a repository that only declares checks
/// keeps its fast plan, with no cargo step and no declared step, and starts no cargo.
#[test]
#[cfg(unix)]
fn a_declared_only_repository_keeps_its_fast_plan() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git_ok(p, &["init", "-q", "-b", "main"]);
    git_ok(p, &["config", "user.email", "t@example.invalid"]);
    git_ok(p, &["config", "user.name", "t"]);
    put(p, "package.json", b"{}\n");
    put(p, moai_cli::project_state!("project.yaml"), DECLARING);
    put(p, "src/a.ts", b"export const a = 1;\n");
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "base"]);
    let base = git(p, &["rev-parse", "HEAD"]);
    put(p, "src/a.ts", b"export const a = 2;\n");
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "change"]);
    let head = git(p, &["rev-parse", "HEAD"]);
    let tools = tempfile::tempdir().unwrap();
    let slots = slot_dir();
    let out = tempfile::tempdir().unwrap();
    let opts = options(tools.path(), slots.path(), out.path(), false);
    let answer = check_fast::run(p, &format!("{base}..{head}"), &opts).expect("the run answers");
    assert_eq!(
        labels(&answer, "steps"),
        ["diff_check", "endline"],
        "{answer}"
    );
    assert_eq!(answer["result"], "PASS", "{answer}");
    assert!(
        !tools.path().join("calls.log").exists(),
        "no cargo was started"
    );
}

/// AC-2: a file without a final newline is named; an empty file, a file with a NUL byte, a file
/// under `templates/bundle-packs/`, a link, a file that is gone and a file that ends in a newline
/// (or a CRLF) are not; a file that cannot be read is named as a failure of the check.
#[test]
fn the_endline_check_flags_a_missing_final_newline() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "a.md", b"no newline");
    put(root, "ok.md", b"fine\n");
    put(root, "crlf.md", b"fine\r\n");
    put(root, "empty.md", b"");
    put(root, "bin.dat", b"ab\0cd");
    put(root, "templates/bundle-packs/p.md", b"no newline");
    #[cfg(unix)]
    std::os::unix::fs::symlink("a.md", root.join("link.md")).unwrap();
    // Where no link can be made, `link.md` is simply a path that is gone, which is skipped too.
    let present: Vec<String> = [
        "a.md",
        "ok.md",
        "crlf.md",
        "empty.md",
        "bin.dat",
        "templates/bundle-packs/p.md",
        "link.md",
        "gone.md",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let lines = check_fast::endline_violations(root, &present);
    assert_eq!(lines, ["a.md: no newline at end of file; add one"]);
    assert!(check_fast::endline_violations(root, &[]).is_empty());

    // A file that cannot be read is a violation that names it (skipped where the process can read
    // it anyway, for example as the superuser).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        put(root, "locked.md", b"x\n");
        fs::set_permissions(root.join("locked.md"), fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(root.join("locked.md")).is_err() {
            let lines = check_fast::endline_violations(root, &["locked.md".to_string()]);
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(
                lines[0].starts_with("locked.md: cannot be read"),
                "{lines:?}"
            );
        }
        fs::set_permissions(root.join("locked.md"), fs::Permissions::from_mode(0o644)).unwrap();
    }
}

/// Roomy machine numbers (debug-only seam), so the test machine's real disk and memory never
/// decide the outcome of a run of the real binary.
#[cfg(unix)]
const ROOMY: &str = "free_gb=1000,swap_pct=0";

/// A folder with a fake `cargo` that appends `cargo <args>` to `calls.log` with the shell's own
/// redirection. It answers the nextest probe; a `nextest run` without `--bin moai-cli` is the
/// ledger run and, when `FAKE_FAIL_LEDGER` is set, fails with one failure line on stderr; every
/// other call exits 0.
#[cfg(unix)]
fn process_tools() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    common::write_executable(
        &dir.path().join("cargo"),
        "#!/bin/sh\n\
         echo \"cargo $*\" >> \"$FAKE_CALLS\"\n\
         case \"$1 $2\" in\n\
           \"nextest --version\") exit 0 ;;\n\
           \"nextest run\")\n\
             case \"$*\" in\n\
               *--bin\\ moai-cli*) exit 0 ;;\n\
             esac\n\
             if [ -n \"$FAKE_FAIL_LEDGER\" ]; then\n\
               echo '        FAIL [   0.1s] repo_scans_table some_test' >&2\n\
               exit 1\n\
             fi\n\
             exit 0 ;;\n\
         esac\n\
         exit 0\n",
    );
    dir
}

/// What one run of the real `moai` binary printed: its exit code and the `result` of the envelope.
#[cfg(unix)]
struct Ran {
    code: i32,
    answer: Value,
    stdout: String,
    stderr: String,
}

/// Runs `moai check <args…> --dir <root>` with the fake tools first on PATH, a temporary HOME, the
/// given slot folder and the machine seam; `fail_ledger` makes the fake ledger run fail.
#[cfg(unix)]
fn moai_check(root: &Path, tools: &Path, slots: &Path, args: &[&str], fail_ledger: bool) -> Ran {
    use std::process::{Command, Stdio};
    let git_dir = common::git::git_executable()
        .parent()
        .expect("the resolved git executable has a parent directory")
        .to_path_buf();
    let path = common::git::path_env_with(&[tools, &git_dir]);
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(common::MOAI_BIN);
    cmd.arg("check").args(args).arg("--dir").arg(root);
    if args.first() != Some(&"fix") {
        cmd.arg("--slot-dir").arg(slots);
    }
    let out = cmd
        .env("HOME", home.path())
        .env_remove("MOAI_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("MOAI_HEAVY_SLOT_FD")
        .env_remove("CARGO_BUILD_JOBS")
        .env_remove("RUST_TEST_THREADS")
        .env_remove("NEXTEST_TEST_THREADS")
        .env("MOAI_TEST_MACHINE", ROOMY)
        .env("PATH", path)
        .env("FAKE_CALLS", tools.join("calls.log"))
        .env("FAKE_FAIL_LEDGER", if fail_ledger { "1" } else { "" })
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let envelope: Value = stdout
        .find('{')
        .and_then(|at| serde_json::from_str(&stdout[at..]).ok())
        .unwrap_or(Value::Null);
    Ran {
        code: out.status.code().expect("the process was not killed"),
        answer: envelope["result"].clone(),
        stdout,
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

/// AC-3 (REQ-5, REQ-7, REQ-8): the real `check affected --card` binary plans the ledger step before
/// `clippy`; the ledger run fails, so `clippy` and `test` never start, the answer lists them as
/// skipped and stops at `ledger`, the summary says so and the process exits 1. The fake cargo's
/// call log shows no `clippy` call and no test call with `--bin moai-cli` (the `test` step's).
#[cfg(unix)]
#[test]
fn a_failed_ledger_step_stops_clippy_and_test() {
    // A Rust path changes, so the card plan still holds `clippy` and `test` (a range without one
    // plans neither, SPEC-20261206-cheap-checks-first REQ-7).
    let fx = Fixture::new(&[
        ("docs/ok.md", b"fine\n"),
        ("src/lib.rs", b"pub fn a() {}\n"),
    ]);
    let tools = process_tools();
    let slots = slot_dir();
    let ran = moai_check(
        fx.root(),
        tools.path(),
        slots.path(),
        &["affected", "--card", &fx.range()],
        true,
    );
    let (a, shown) = (&ran.answer, format!("{} / {}", ran.stdout, ran.stderr));
    assert_eq!(ran.code, 1, "{shown}");
    assert_eq!(a["result"], "FAIL", "{shown}");
    assert_eq!(a["stopped_at"], "ledger", "{shown}");
    assert_eq!(
        a["skipped"],
        serde_json::json!(["clippy", "test"]),
        "{shown}"
    );
    let steps = labels(a, "steps");
    let at = |l: &str| steps.iter().position(|s| s == l);
    assert_eq!(
        steps.last().map(String::as_str),
        Some("ledger"),
        "{steps:?}"
    );
    assert!(at("fmt").unwrap() < at("ledger").unwrap(), "{steps:?}");
    let line = a["summary"].as_str().unwrap();
    assert!(line.contains(" ledger=1 "), "{line}");
    assert!(line.contains(" stopped_at=ledger"), "{line}");
    assert!(!line.contains(" clippy="), "{line}");
    assert!(!line.contains(" test="), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    let calls = fs::read_to_string(tools.path().join("calls.log")).unwrap();
    assert!(calls.contains("nextest run"), "the ledger ran: {calls}");
    assert!(!calls.contains("clippy"), "{calls}");
    assert!(!calls.contains("--bin moai-cli"), "{calls}");
    assert_eq!(calls.matches("nextest run").count(), 1, "{calls}");
}

/// `check fast` and `check fix` are commands: a clean range passes the first with exit 0, and the
/// second finds nothing to write on it.
#[cfg(unix)]
#[test]
fn check_fast_and_fix_run_as_commands() {
    let fx = Fixture::new(&[("docs/ok.md", b"fine\n")]);
    let tools = process_tools();
    let slots = slot_dir();
    let out = tempfile::tempdir().unwrap();
    let ran = moai_check(
        fx.root(),
        tools.path(),
        slots.path(),
        &["fast", &fx.range(), "--out", out.path().to_str().unwrap()],
        false,
    );
    let shown = format!("{} / {}", ran.stdout, ran.stderr);
    assert_eq!(ran.code, 0, "{shown}");
    assert_eq!(ran.answer["action"], "fast", "{shown}");
    assert_eq!(ran.answer["result"], "PASS", "{shown}");
    let ran = moai_check(
        fx.root(),
        tools.path(),
        slots.path(),
        &["fix", &fx.range()],
        false,
    );
    let shown = format!("{} / {}", ran.stdout, ran.stderr);
    assert_eq!(ran.code, 0, "{shown}");
    assert_eq!(ran.answer["action"], "fix", "{shown}");
    assert_eq!(ran.answer["nothing_to_do"], true, "{shown}");
    // `--area` is `<word>=<area>`, split at the first `=`: a pair is accepted (and unused on a range
    // that adds no test file), a value without `=` is a usage error and nothing runs.
    for pair in ["zz=spec", "zz=a=b"] {
        let ran = moai_check(
            fx.root(),
            tools.path(),
            slots.path(),
            &["fix", &fx.range(), "--area", pair],
            false,
        );
        assert_eq!(ran.code, 0, "{pair}: {} / {}", ran.stdout, ran.stderr);
    }
    let ran = moai_check(
        fx.root(),
        tools.path(),
        slots.path(),
        &["fix", &fx.range(), "--area", "noequals"],
        false,
    );
    assert_eq!(ran.code, 2, "{} / {}", ran.stdout, ran.stderr);
    assert!(ran.stdout.contains("\"kind\":\"usage\""), "{}", ran.stdout);
}
