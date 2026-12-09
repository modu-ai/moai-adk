//! SPEC-20261125-check-affected-rerun (AC-1 to AC-7): a repeated `check affected` run on a head
//! whose earlier run failed re-runs only the tests that failed, a head that moved runs the diff
//! targets and the earlier failures, the test step retries and lists a test that passes on retry
//! as FLAKY, a ledger counts the FLAKY names, `--full` keeps the full set, and the combined
//! `summary.txt` stays one receipt line. Temporary git repositories, a temporary HOME and a fake
//! `cargo` that prints nextest-shaped lines only: the real tools and the machine's heavy slots
//! are never used.
#![cfg(unix)]
mod common;

use common::git::{git, git_ok};
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;
const ROOMY: &str = "free_gb=1000,swap_pct=0";

/// The fake tests, in the order the fake prints them; each belongs to the binary `moai-cli::<target>`.
const TESTS: [(&str, &str); 4] = [
    ("update_command_cli", "t_a"),
    ("update_command_cli", "t_b"),
    ("update_command_cli", "t_c"),
    ("bundle_run_cli", "t_d"),
];

/// A fake `cargo` that answers `nextest --version`, prints a nextest-shaped line per test of
/// `FAKE_TESTS` that the `-E` filter keeps, and records every call. A name in `FAKE_FAIL` fails on
/// every attempt, a name in `FAKE_FLAKY` fails unless `--retries` is at least 1 and then prints
/// `FLAKY`. It exits 100 when a test failed, as nextest does.
const FAKE_CARGO: &str = r#"#!/bin/sh
echo "cargo $*" >> "$FAKE_CALLS"
if [ "$1" != nextest ]; then
  if [ -n "$FAKE_STEP_FAIL" ] && [ "$1" = "$FAKE_STEP_FAIL" ]; then exit 1; fi
  exit 0
fi
if [ "$2" = "--version" ]; then exit 0; fi
filter=""; retries=0; profile=""
while [ $# -gt 0 ]; do
  case "$1" in
    -E) filter="$2"; shift;;
    --retries) retries="$2"; shift;;
    --profile) profile="$2"; shift;;
  esac
  shift
done
code=0; n=0
for pair in $FAKE_TESTS; do
  bin="${pair%%:*}"; t="${pair##*:}"
  # The test groups: the scan profile holds no fake test, a test of FAKE_SLOW belongs to the
  # slow profile and every other one to the fast profile. A call with no profile runs them all.
  case "$profile" in
    scan) continue;;
    fast) case " $FAKE_SLOW " in *" $t "*) continue;; esac;;
    slow) case " $FAKE_SLOW " in *" $t "*) ;; *) continue;; esac;;
  esac
  if [ -n "$filter" ]; then
    case "$filter" in
      *"test(=$t)"*) ;;
      *"binary_id(=moai-cli::$bin)"*)
        # the binary is selected as a whole unless the filter names tests of it
        case "$filter" in *"binary_id(=moai-cli::$bin) & test("*) continue;; esac;;
      *) continue;;
    esac
  fi
  n=$((n+1))
  case " $FAKE_FAIL " in
    *" $t "*) echo "        FAIL [   0.010s] ($n/9) moai-cli::$bin $t"; code=100; continue;;
  esac
  case " $FAKE_FLAKY " in
    *" $t "*)
      if [ "$retries" -ge 1 ]; then
        echo "        FLAKY 2/3 [   0.010s] ($n/9) moai-cli::$bin $t"
      else
        echo "        FAIL [   0.010s] ($n/9) moai-cli::$bin $t"; code=100
      fi
      continue;;
  esac
  echo "        PASS [   0.010s] ($n/9) moai-cli::$bin $t"
done
exit $code
"#;

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A repository with a base commit, a first change (module `update_models`, test
/// `update_command_cli`) and, on demand, further commits.
struct Fixture {
    dir: tempfile::TempDir,
    base: String,
}

/// The nextest profiles of the test groups (scan, fast, slow); a tree that has them runs its test
/// step as three runs.
const PROFILES: &str = "[profile.scan]\ndefault-filter = 'all()'\n\n[profile.fast]\ndefault-filter = 'all()'\n\n[profile.slow]\ndefault-filter = 'all()'\n";

/// The fake test that belongs to the slow group.
const SLOW_TESTS: &str = "t_c";

impl Fixture {
    fn new() -> Fixture {
        Fixture::build(false)
    }

    /// A fixture whose tree defines the three group profiles.
    fn grouped() -> Fixture {
        Fixture::build(true)
    }

    fn build(grouped: bool) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        put(p, "README.md", "x\n");
        put(p, "Cargo.toml", "[package]\nname = \"x\"\n");
        put(p, "src/update_models.rs", "// a\n");
        put(p, "src/bundle_pack.rs", "// a\n");
        put(p, "tests/update_command_cli.rs", "fn main() {}\n");
        put(p, "tests/bundle_run_cli.rs", "fn main() {}\n");
        if grouped {
            put(p, ".config/nextest.toml", PROFILES);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        let fx = Fixture { dir, base };
        fx.commit(&[("src/update_models.rs", "// b\n")]);
        fx
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn commit(&self, files: &[(&str, &str)]) -> String {
        for (rel, text) in files {
            put(self.root(), rel, text);
        }
        git_ok(self.root(), &["add", "-A"]);
        git_ok(self.root(), &["commit", "-q", "-m", "change"]);
        self.head()
    }

    fn head(&self) -> String {
        git(self.root(), &["rev-parse", "HEAD"]).trim().to_string()
    }

    fn range(&self) -> String {
        format!("{}..{}", self.base, self.head())
    }
}

/// The fake tool folder, the slot folder, the parent of the log folders and a temporary HOME.
struct Run {
    tools: tempfile::TempDir,
    slots: tempfile::TempDir,
    outs: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Run {
    fn new() -> Run {
        let tools = tempfile::tempdir().unwrap();
        for n in ["cargo", "rustfmt"] {
            let body = if n == "cargo" {
                FAKE_CARGO.to_string()
            } else {
                "#!/bin/sh\nexit 0\n".to_string()
            };
            let path = tools.path().join(n);
            fs::write(&path, body).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let slots = tempfile::tempdir().unwrap();
        fs::write(
            slots.path().join("limits.json"),
            r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
        )
        .unwrap();
        Run {
            tools,
            slots,
            outs: tempfile::tempdir().unwrap(),
            home: tempfile::tempdir().unwrap(),
        }
    }

    fn calls(&self) -> PathBuf {
        self.tools.path().join("calls.log")
    }

    /// The `cargo nextest run` calls so far, oldest first.
    fn nextest_runs(&self) -> Vec<String> {
        fs::read_to_string(self.calls())
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("cargo nextest run"))
            .map(String::from)
            .collect()
    }

    fn out(&self) -> PathBuf {
        self.outs.path().join("check")
    }

    /// `moai check affected <range> --dir … --out …` with the fakes on PATH. `fail`, `flaky`
    /// and `step_fail` steer the fake cargo for this one call.
    fn go(&self, fx: &Fixture, extra: &[&str], fail: &str, flaky: &str, step_fail: &str) -> Value {
        let tests: Vec<String> = TESTS.iter().map(|(b, t)| format!("{b}:{t}")).collect();
        let git_dir = Command::new("sh")
            .args(["-c", "dirname \"$(command -v git)\""])
            .output()
            .unwrap();
        let path = format!(
            "{}:{}:/usr/bin:/bin",
            self.tools.path().display(),
            String::from_utf8_lossy(&git_dir.stdout).trim()
        );
        let out = Command::new(BIN)
            .args(["check", "affected", &fx.range(), "--dir"])
            .arg(fx.root())
            .arg("--slot-dir")
            .arg(self.slots.path())
            .arg("--out")
            .arg(self.out())
            .args(extra)
            .env("HOME", self.home.path())
            .env_remove("MOAI_HOME")
            .env_remove("XDG_CACHE_HOME")
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("MOAI_HEAVY_SLOT_FD")
            .env_remove("RUST_TEST_THREADS")
            .env_remove("NEXTEST_TEST_THREADS")
            .env("MOAI_TEST_MACHINE", ROOMY)
            .env("PATH", path)
            .env("FAKE_CALLS", self.calls())
            .env("FAKE_TESTS", tests.join(" "))
            .env("FAKE_SLOW", SLOW_TESTS)
            .env("FAKE_FAIL", fail)
            .env("FAKE_FLAKY", flaky)
            .env("FAKE_STEP_FAIL", step_fail)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let at = text.find('{').unwrap_or(0);
        let v: Value = serde_json::from_str(&text[at..])
            .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
        assert_eq!(v["ok"], true, "{v}");
        v["result"].clone()
    }

    fn flaky_cmd(&self, fx: &Fixture) -> std::process::Output {
        Command::new(BIN)
            .args(["check", "flaky", "--dir"])
            .arg(fx.root())
            .env("HOME", self.home.path())
            .env_remove("MOAI_HOME")
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

fn summary(v: &Value) -> String {
    v["summary"].as_str().unwrap().to_string()
}

/// AC-1 (REQ-1, REQ-2, REQ-12): a second run on a head whose first run failed one test runs only
/// that test, says which folder it continues, and passes when the test passes.
#[test]
fn ac1_a_second_run_runs_only_the_failed_test_and_combines_the_result() {
    let fx = Fixture::new();
    let r = Run::new();
    let first = r.go(&fx, &[], "t_b", "", "");
    assert_eq!(first["result"], "FAIL", "{first}");
    assert!(
        !summary(&first).contains("rerun_of="),
        "{}",
        summary(&first)
    );
    let second = r.go(&fx, &[], "", "", "");
    let line = summary(&second);
    assert!(line.contains(" rerun_of="), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
    let runs = r.nextest_runs();
    assert_eq!(runs.len(), 2, "{runs:?}");
    let last = &runs[1];
    assert!(last.contains("test(=t_b)"), "{last}");
    assert!(
        !last.contains("test(=t_a)") && !last.contains("test(=t_c)"),
        "{last}"
    );
    // The folder the second run continues is kept and named.
    let earlier = line
        .split(' ')
        .find_map(|w| w.strip_prefix("rerun_of="))
        .unwrap();
    assert!(
        Path::new(earlier).join("summary.txt").is_file(),
        "{earlier}"
    );
    // The one-line receipt (REQ-12).
    let text = fs::read_to_string(r.out().join("summary.txt")).unwrap();
    assert_eq!(text.trim_end(), line, "{text}");
}

/// AC-1 (REQ-2): while the test still fails the combined result stays FAIL and the log names it.
#[test]
fn ac1_a_test_that_still_fails_keeps_the_result_fail() {
    let fx = Fixture::new();
    let r = Run::new();
    r.go(&fx, &[], "t_b", "", "");
    let second = r.go(&fx, &[], "t_b", "", "");
    let line = summary(&second);
    assert!(line.contains(" rerun_of="), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    let log: String = fs::read_dir(r.out())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with("-test.log"))
        .map(|p| fs::read_to_string(p).unwrap())
        .collect();
    assert!(log.contains("FAIL") && log.contains(" t_b"), "{log}");
}

/// AC-2 (REQ-3): a head that moved runs the targets of the diff between the two heads and the
/// earlier failure, not the targets the earlier run already passed.
#[test]
fn ac2_a_moved_head_runs_the_diff_targets_and_the_earlier_failures() {
    let fx = Fixture::new();
    let r = Run::new();
    let first = r.go(&fx, &[], "t_b", "", "");
    assert_eq!(first["result"], "FAIL", "{first}");
    fx.commit(&[("src/bundle_pack.rs", "// b\n")]);
    let second = r.go(&fx, &[], "", "", "");
    let line = summary(&second);
    assert!(line.contains(" rerun_of="), "{line}");
    assert!(!line.contains("rerun=full"), "{line}");
    let last = r.nextest_runs().pop().unwrap();
    assert!(last.contains("--test bundle_run_cli"), "{last}");
    assert!(last.contains("test(=t_b)"), "{last}");
    assert!(!last.contains("test(=t_a)"), "{last}");
}

/// AC-2 (REQ-4): a diff that touches a wide path gives the full set and says why.
#[test]
fn ac2_a_wide_path_in_the_moved_diff_gives_the_full_set() {
    let fx = Fixture::new();
    let r = Run::new();
    r.go(&fx, &[], "t_b", "", "");
    fx.commit(&[("Cargo.toml", "[package]\nname = \"y\"\n")]);
    let second = r.go(&fx, &[], "", "", "");
    let line = summary(&second);
    assert!(line.contains(" rerun=full reason="), "{line}");
    let last = r.nextest_runs().pop().unwrap();
    assert!(!last.contains(" -E "), "{last}");
}

/// AC-3 (REQ-6, REQ-7): the test step retries; a test that passes on retry is FLAKY in the
/// summary line, the step log and `flaky.txt`, and the run passes.
#[test]
fn ac3_a_test_that_passes_on_retry_is_listed_as_flaky() {
    let fx = Fixture::new();
    let r = Run::new();
    let v = r.go(&fx, &[], "", "t_c", "");
    let line = summary(&v);
    assert!(line.contains(" flaky=1"), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
    let call = r.nextest_runs().pop().unwrap();
    assert!(call.contains("--retries 2"), "{call}");
    assert!(call.contains("--flaky-result pass"), "{call}");
    let names = fs::read_to_string(r.out().join("flaky.txt")).unwrap();
    assert!(names.contains("t_c"), "{names}");
    let log: String = fs::read_dir(r.out())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with("-test.log"))
        .map(|p| fs::read_to_string(p).unwrap())
        .collect();
    assert!(log.contains("FLAKY"), "{log}");
}

/// AC-3 (REQ-8): a test that fails every attempt fails the step and lists no FLAKY.
#[test]
fn ac3_a_test_that_fails_every_attempt_fails_the_step() {
    let fx = Fixture::new();
    let r = Run::new();
    let v = r.go(&fx, &[], "t_b", "", "");
    let line = summary(&v);
    assert!(line.contains(" test=100 "), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    assert!(!line.contains(" flaky="), "{line}");
}

/// AC-3 (REQ-6): a clean run keeps the summary keys it has today (no `flaky=`, no `rerun_of=`).
#[test]
fn ac3_a_clean_run_keeps_the_summary_keys() {
    let fx = Fixture::new();
    let r = Run::new();
    let v = r.go(&fx, &[], "", "", "");
    let line = summary(&v);
    assert!(
        !line.contains("flaky=") && !line.contains("rerun"),
        "{line}"
    );
    assert!(line.ends_with(" clippy=0 test=0 result=PASS"), "{line}");
}

/// AC-4 (REQ-5): a test log that names no failed test, a missing test log and an earlier run that
/// stopped before the test step give the full set and say why.
#[test]
fn ac4_an_unusable_earlier_run_gives_the_full_set() {
    for case in ["no_failure_line", "log_missing", "stopped_early"] {
        let fx = Fixture::new();
        let r = Run::new();
        match case {
            "stopped_early" => {
                let first = r.go(&fx, &[], "", "", "fmt");
                assert_eq!(first["result"], "FAIL", "{first}");
            }
            _ => {
                r.go(&fx, &[], "t_b", "", "");
                let logs: Vec<PathBuf> = fs::read_dir(r.out())
                    .unwrap()
                    .map(|e| e.unwrap().path())
                    .filter(|p| p.to_string_lossy().ends_with("-test.log"))
                    .collect();
                assert_eq!(logs.len(), 1, "{case}");
                if case == "log_missing" {
                    fs::remove_file(&logs[0]).unwrap();
                } else {
                    fs::write(&logs[0], "        PASS [   0.010s] (1/1) moai-cli::x t\n").unwrap();
                }
            }
        }
        let second = r.go(&fx, &[], "", "", "");
        let line = summary(&second);
        assert!(line.contains(" rerun=full reason="), "{case}: {line}");
        let last = r.nextest_runs().pop().unwrap();
        assert!(!last.contains(" -E "), "{case}: {last}");
        assert!(!line.contains(" rerun_of="), "{case}: {line}");
    }
}

/// The reuse records of the fixture's tree (SPEC-20261204-check-affected-defaults REQ-3): a
/// flaky run ends PASS, so it writes one, and a second run of the same inputs would cite it
/// and run nothing — no new flaky row. The repeat below must run again, so the records go
/// before the second run, the way the exit-code fixtures clear theirs.
fn clear_reuse(fx: &Fixture) {
    match fs::remove_dir_all(fx.root().join("target").join("check-affected-reuse")) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!("cannot clear the reuse records: {e}"),
    }
}

/// AC-5 (REQ-9, REQ-10): each FLAKY name is appended to the ledger, `moai check flaky` counts it
/// and marks a name seen twice `fix`, and an unwritable ledger does not change the run result.
#[test]
fn ac5_the_flaky_ledger_counts_names_and_marks_a_repeat() {
    let fx = Fixture::new();
    let r = Run::new();
    r.go(&fx, &[], "", "t_c", "");
    let once = r.flaky_cmd(&fx);
    let text = String::from_utf8_lossy(&once.stdout).to_string();
    assert!(once.status.success(), "{text}");
    let v: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    let row = &v["result"]["flaky"][0];
    assert_eq!(row["name"], "moai-cli::update_command_cli t_c", "{v}");
    assert_eq!(row["count"], 1, "{v}");
    assert_ne!(row["status"], "fix", "{v}");
    clear_reuse(&fx);
    r.go(&fx, &[], "", "t_c", "");
    let twice = r.flaky_cmd(&fx);
    let text = String::from_utf8_lossy(&twice.stdout).to_string();
    let v: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(v["result"]["flaky"][0]["count"], 2, "{v}");
    assert_eq!(v["result"]["flaky"][0]["status"], "fix", "{v}");
}

#[test]
fn ac5_an_unwritable_ledger_does_not_change_the_result() {
    let fx = Fixture::new();
    let r = Run::new();
    // A folder where the ledger file belongs (the `local` folder of the project's state folder):
    // the append fails.
    fs::create_dir_all(
        fx.root()
            .join(moai_cli::state_root::MOAI_DIR)
            .join(moai_cli::state_root::LOCAL_DIR)
            .join("check-flaky.jsonl"),
    )
    .unwrap();
    let v = r.go(&fx, &[], "", "t_c", "");
    let line = summary(&v);
    assert!(line.contains(" flaky=1"), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
}

/// Card C-590: the repository's own ignore rules decide what `git status` lists as untracked, and
/// `card submit` refuses a worktree that lists a path. The fixture takes those rules over, so the
/// tests below read the real file (compiled in, so `tools/repo_scans.json` selects this target
/// when the file changes), not a copy that could drift.
fn with_the_repository_ignore_rules(fx: &Fixture) {
    fx.commit(&[(".gitignore", include_str!("../.gitignore"))]);
}

/// The untracked paths of the fixture, one per line (empty when there is none).
fn untracked(fx: &Fixture) -> String {
    git(
        fx.root(),
        &["status", "--porcelain", "--untracked-files=all"],
    )
}

/// Card C-590, criterion 1: a run that sees a FLAKY test writes its record under the current
/// state folder, creates no earlier state folder, and leaves no untracked path behind.
#[test]
fn c590_a_flaky_run_writes_under_the_state_folder_and_leaves_nothing_untracked() {
    let fx = Fixture::new();
    with_the_repository_ignore_rules(&fx);
    let r = Run::new();
    let v = r.go(&fx, &[], "", "t_c", "");
    assert!(summary(&v).contains(" flaky=1"), "{}", summary(&v));
    let record = fx
        .root()
        .join(moai_cli::state_root::MOAI_DIR)
        .join(moai_cli::state_root::LOCAL_DIR)
        .join("check-flaky.jsonl");
    assert!(record.is_file(), "the record is not at {record:?}");
    assert!(
        !fx.root()
            .join(moai_cli::state_root::EARLIER_PROJECT_DIR)
            .exists(),
        "the run created the earlier state folder"
    );
    assert_eq!(untracked(&fx), "", "the run left a path for git status");
}

/// Card C-590, criterion 2: a record that an earlier build wrote in the earlier state folder is
/// not listed by `git status`, so a worktree that still holds it is not refused by `card submit`
/// and nobody has to move or delete a file of that folder.
#[test]
fn c590_an_earlier_build_record_in_the_earlier_state_folder_is_not_untracked() {
    let fx = Fixture::new();
    with_the_repository_ignore_rules(&fx);
    put(
        fx.root(),
        &format!(
            "{}/check-flaky.jsonl",
            moai_cli::state_root::EARLIER_PROJECT_DIR
        ),
        "{\"name\":\"moai-cli::update_command_cli t_c\"}\n",
    );
    assert_eq!(
        untracked(&fx),
        "",
        "the earlier record is listed as untracked"
    );
    // The record is still read: the report counts the name.
    let r = Run::new();
    let out = r.flaky_cmd(&fx);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    assert_eq!(v["result"]["flaky"][0]["count"], 1, "{v}");
}

/// AC-6 (REQ-11): `--full` after a failed run reads no earlier run and runs the full set.
#[test]
fn ac6_full_runs_the_full_set_and_still_records_flaky() {
    let fx = Fixture::new();
    let r = Run::new();
    r.go(&fx, &[], "t_b", "", "");
    let v = r.go(&fx, &["--full"], "", "t_c", "");
    let line = summary(&v);
    assert!(!line.contains(" rerun_of="), "{line}");
    assert!(line.contains(" flaky=1"), "{line}");
    let last = r.nextest_runs().pop().unwrap();
    assert!(!last.contains(" -E "), "{last}");
    assert!(last.contains("--retries 2"), "{last}");
}

/// AC-7 (REQ-12): the combined `summary.txt` is the one receipt line with the keys the receipt
/// reader needs (`base=`, `head=`, `result=`) and names the folder it continues.
#[test]
fn ac7_the_combined_summary_is_one_receipt_line() {
    let fx = Fixture::new();
    let r = Run::new();
    r.go(&fx, &[], "t_b", "", "");
    let v = r.go(&fx, &[], "", "", "");
    let text = fs::read_to_string(r.out().join("summary.txt")).unwrap();
    assert_eq!(text.trim_end().lines().count(), 1, "{text}");
    let line = text.trim_end();
    assert!(line.starts_with("check-affected base="), "{line}");
    assert!(
        line.contains(&format!(" head={} ", &fx.head()[..12])),
        "{line}"
    );
    assert!(line.contains(" rerun_of="), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
    assert_eq!(summary(&v), line);
}

/// The nextest calls of `runs` that belong to one test group (`--profile <group>`).
fn group_calls<'a>(runs: &'a [String], group: &str) -> Vec<&'a String> {
    let word = format!(" --profile {group}");
    runs.iter().filter(|c| c.contains(&word)).collect()
}

/// Every test step log of the run folder, as one text.
fn test_logs(r: &Run) -> String {
    let mut names: Vec<PathBuf> = fs::read_dir(r.out())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with("-test.log"))
        .collect();
    names.sort();
    names
        .iter()
        .map(|p| fs::read_to_string(p).unwrap())
        .collect()
}

/// SPEC-20261208-rerun-runs-unrun-groups AC-1 (REQ-1, REQ-3, REQ-4): the first run stopped in the
/// fast group, so the slow group never ran; the second run on the same head runs the slow group
/// on the plain selection, keeps narrowing the fast group to the failed test, and says so.
#[test]
fn rerun_runs_the_groups_the_earlier_run_never_ran() {
    let fx = Fixture::grouped();
    let r = Run::new();
    let first = r.go(&fx, &[], "t_b", "", "");
    let line = summary(&first);
    assert!(line.contains(" stopped_at=test_fast"), "{line}");
    assert!(line.contains(" test_not_run=slow"), "{line}");
    let before = r.nextest_runs().len();
    let second = r.go(&fx, &[], "", "", "");
    let line = summary(&second);
    assert!(line.contains(" rerun_of="), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
    let word = line.find(" rerun_unrun=slow").expect(&line);
    assert!(word < line.find(" result=").unwrap(), "{line}");
    let runs = r.nextest_runs()[before..].to_vec();
    // The group the earlier run did run stays narrowed to the failed test (REQ-3).
    let fast = group_calls(&runs, "fast");
    assert_eq!(fast.len(), 1, "{runs:?}");
    assert!(fast[0].contains("test(=t_b)"), "{}", fast[0]);
    assert!(!fast[0].contains("test(=t_a)"), "{}", fast[0]);
    // The group it never ran takes the selection of a plain run of the range (REQ-1).
    let slow = group_calls(&runs, "slow");
    assert_eq!(slow.len(), 1, "{runs:?}");
    assert!(!slow[0].contains("test(=t_b)"), "{}", slow[0]);
    assert!(slow[0].contains("--test update_command_cli"), "{}", slow[0]);
    assert!(test_logs(&r).contains(" t_c"), "the slow test never ran");
}

/// AC-6 (REQ-1): the shape of the two past cases. The first run stops in the fast group, the head
/// moves to a change that touches another target, and the second run still plans the slow test of
/// the first target, which neither the diff between the heads nor the earlier failure names.
#[test]
fn a_slow_target_is_planned_after_a_run_that_stopped_in_fast() {
    let fx = Fixture::grouped();
    let r = Run::new();
    r.go(&fx, &[], "t_b", "", "");
    fx.commit(&[("src/bundle_pack.rs", "// b\n")]);
    let before = r.nextest_runs().len();
    let second = r.go(&fx, &[], "", "", "");
    let line = summary(&second);
    assert!(line.contains(" rerun_of="), "{line}");
    assert!(!line.contains("rerun=full"), "{line}");
    assert!(line.contains(" rerun_unrun=slow"), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
    let runs = r.nextest_runs()[before..].to_vec();
    let slow = group_calls(&runs, "slow");
    assert_eq!(slow.len(), 1, "{runs:?}");
    // The plain selection of the whole range: both targets, no narrowing to the failed test.
    assert!(slow[0].contains("--test update_command_cli"), "{}", slow[0]);
    assert!(slow[0].contains("--test bundle_run_cli"), "{}", slow[0]);
    assert!(!slow[0].contains("test(=t_b)"), "{}", slow[0]);
    // The fast group is still narrowed: the diff target and the earlier failure.
    let fast = group_calls(&runs, "fast");
    assert!(fast[0].contains("test(=t_b)"), "{}", fast[0]);
    assert!(!fast[0].contains("test(=t_a)"), "{}", fast[0]);
    assert!(test_logs(&r).contains(" t_c"), "the slow test never ran");
}

/// AC-2 (REQ-2): a `test_not_run` word that does not name the groups this tree defines gives the
/// full set, and the summary says why.
#[test]
fn an_unreadable_unrun_word_gives_the_full_set() {
    for word in ["slow+nope", "", "Slow", "slow++slow"] {
        let fx = Fixture::grouped();
        let r = Run::new();
        r.go(&fx, &[], "t_b", "", "");
        let path = r.out().join("summary.txt");
        let text = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            text.replace("test_not_run=slow", &format!("test_not_run={word}")),
        )
        .unwrap();
        let second = r.go(&fx, &[], "", "", "");
        let line = summary(&second);
        assert!(
            line.contains(" rerun=full reason=unrun_groups_unreadable"),
            "{word:?}: {line}"
        );
        assert!(!line.contains(" rerun_of="), "{word:?}: {line}");
        assert!(!line.contains(" rerun_unrun="), "{word:?}: {line}");
    }
}

/// AC-3, AC-4 (REQ-3, REQ-4): when the last group is the one that failed there is no group the
/// earlier run never ran, so both groups stay narrowed and the summary carries no such word.
#[test]
fn a_rerun_after_a_failed_last_group_names_no_unrun_group() {
    let fx = Fixture::grouped();
    let r = Run::new();
    let first = r.go(&fx, &[], "t_c", "", "");
    let line = summary(&first);
    assert!(line.contains(" stopped_at=test_slow"), "{line}");
    assert!(!line.contains(" test_not_run="), "{line}");
    let before = r.nextest_runs().len();
    let second = r.go(&fx, &[], "", "", "");
    let line = summary(&second);
    assert!(line.contains(" rerun_of="), "{line}");
    assert!(!line.contains(" rerun_unrun="), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
    let runs = r.nextest_runs()[before..].to_vec();
    let slow = group_calls(&runs, "slow");
    assert!(slow[0].contains("test(=t_c)"), "{}", slow[0]);
    assert!(!slow[0].contains("test(=t_a)"), "{}", slow[0]);
}
