//! SPEC-20261204-check-affected-defaults (slice S1): the default card selection stays narrow for a
//! docs-only and a small code range, a passed check of the same inputs is reused without a rerun,
//! a failed or different-input check is never reused, one concurrent run of the same inputs makes
//! the other wait and reuse, and the bare command's wide set is refused to a session that is not
//! the registered leader while `--card` and `--list` stay open. Temporary git repositories, a
//! temporary HOME and a fake `cargo` that prints nextest-shaped lines only: the real tools and the
//! machine's heavy slots are never used.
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

/// Session ids of the registry fixture: a UUID shape the session id reader accepts.
const AGENT: &str = "a0a0a0a0-0000-4000-8000-000000000001";
const LEADER: &str = "b0b0b0b0-0000-4000-8000-000000000002";

/// A fake `cargo` that records every call, answers `nextest --version`, prints a nextest-shaped
/// PASS line per test of `FAKE_TESTS` (a name in `FAKE_FAIL` fails on every attempt) and sleeps
/// `FAKE_SLEEP` seconds in a `nextest run` call, so a concurrent test can hold the inputs.
const FAKE_CARGO: &str = r#"#!/bin/sh
echo "cargo $*" >> "$FAKE_CALLS"
if [ "$1" != nextest ]; then
  if [ -n "$FAKE_STEP_FAIL" ] && [ "$1" = "$FAKE_STEP_FAIL" ]; then exit 1; fi
  exit 0
fi
if [ "$2" = "--version" ]; then exit 0; fi
if [ -n "$FAKE_SLEEP" ]; then sleep "$FAKE_SLEEP"; fi
filter=""; retries=0
while [ $# -gt 0 ]; do
  case "$1" in
    -E) filter="$2"; shift;;
    --retries) retries="$2"; shift;;
  esac
  shift
done
code=0; n=0
for pair in $FAKE_TESTS; do
  bin="${pair%%:*}"; t="${pair##*:}"
  n=$((n+1))
  if [ -n "$filter" ]; then
    case "$filter" in
      *"test(=$t)"*) ;;
      *binary_id*) continue;;
      *"binary(=$bin)"*|*"kind(lib)"*|*"kind(bin)"*) ;;
      *) continue;;
    esac
  fi
  case " $FAKE_FAIL " in
    *" $t "*) echo "        FAIL [   0.010s] ($n/9) moai-cli::$bin $t"; code=100; continue;;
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

/// A repository with a base commit and one change commit on top of it.
struct Fixture {
    dir: tempfile::TempDir,
    base: String,
}

impl Fixture {
    /// The files `files` in the base commit and one commit that writes `changed`.
    fn new(files: &[(&str, &str)], changed: &[(&str, &str)]) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        put(p, "README.md", "x\n");
        for (rel, text) in files {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        for (rel, text) in changed {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        Fixture { dir, base }
    }

    /// The card fixture: a small module change whose direct test carries its word.
    fn code() -> Fixture {
        Fixture::new(
            &[
                ("Cargo.toml", "[package]\nname = \"x\"\n"),
                ("src/update_models.rs", "// a\n"),
                ("src/other.rs", "// a\n"),
                ("tests/update_models_cli.rs", "fn main() {}\n"),
                ("tests/other_plain.rs", "fn main() {}\n"),
            ],
            &[("src/update_models.rs", "// b\n")],
        )
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn head(&self) -> String {
        git(self.root(), &["rev-parse", "HEAD"]).trim().to_string()
    }

    fn range(&self) -> String {
        format!("{}..{}", self.base, self.head())
    }

    /// One more change commit; the new range is returned.
    fn commit(&self, files: &[(&str, &str)]) -> String {
        for (rel, text) in files {
            put(self.root(), rel, text);
        }
        git_ok(self.root(), &["add", "-A"]);
        git_ok(self.root(), &["commit", "-q", "-m", "change"]);
        self.head()
    }
}

/// The fake tools, the slot folder, the parent of the log folders and a temporary HOME.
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

    /// Where the reuse records of the fixture's tree live.
    fn reuse_dir(&self, fx: &Fixture) -> PathBuf {
        fx.root().join("target").join("check-affected-reuse")
    }

    /// The reuse records written so far, oldest first.
    fn reuse_records(&self, fx: &Fixture) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(self.reuse_dir(fx)) else {
            return out;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("json") {
                out.push(p);
            }
        }
        out.sort();
        out
    }

    /// The whole answer of `moai check affected`, `ok` confirmed or not: `range` with `extra`
    /// flags, the fakes on PATH, as the session `sid` (`None` removes the session id).
    fn go_value(
        &self,
        fx: &Fixture,
        range: &str,
        extra: &[&str],
        fail: &str,
        sleep: &str,
        sid: Option<&str>,
    ) -> Value {
        let tests = "update_models_cli:t_a update_models_cli:t_b other_plain:t_c";
        let git_dir = Command::new("sh")
            .args(["-c", "dirname \"$(command -v git)\""])
            .output()
            .unwrap();
        let path = format!(
            "{}:{}:/usr/bin:/bin",
            self.tools.path().display(),
            String::from_utf8_lossy(&git_dir.stdout).trim()
        );
        let mut cmd = Command::new(BIN);
        cmd.args(["check", "affected", range, "--dir"])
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
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .env("MOAI_TEST_MACHINE", ROOMY)
            .env("MOAI_CHECK_REUSE_WAIT_SECS", "60")
            .env("PATH", path)
            .env("FAKE_CALLS", self.calls())
            .env("FAKE_TESTS", tests)
            .env("FAKE_FAIL", fail)
            .env("FAKE_SLEEP", sleep)
            .stdin(Stdio::null());
        if let Some(sid) = sid {
            cmd.env("CLAUDE_CODE_SESSION_ID", sid);
        }
        let out = cmd.output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let at = text.find('{').unwrap_or(0);
        serde_json::from_str(&text[at..])
            .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)))
    }

    /// A run whose answer must be `ok`; `range` defaults to the fixture's.
    fn go(&self, fx: &Fixture, extra: &[&str], fail: &str) -> Value {
        self.go_range(fx, &fx.range(), extra, fail, "0", None)
    }

    /// [`go`] with the range, the fake cargo's sleep and the session id given.
    fn go_range(
        &self,
        fx: &Fixture,
        range: &str,
        extra: &[&str],
        fail: &str,
        sleep: &str,
        sid: Option<&str>,
    ) -> Value {
        let v = self.go_value(fx, range, extra, fail, sleep, sid);
        assert_eq!(v["ok"], Value::Bool(true), "{v}");
        v["result"].clone()
    }

    /// `moai session-register --name <name> --mode <mode>` as the session `sid` of this fixture's
    /// clone.
    fn register(&self, fx: &Fixture, sid: &str, name: &str, mode: &str) -> Value {
        let out = Command::new(BIN)
            .args(["session-register", "--name", name, "--mode", mode])
            .arg(fx.root())
            .env("HOME", self.home.path())
            .env_remove("MOAI_HOME")
            .env("CLAUDE_CODE_SESSION_ID", sid)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        serde_json::from_str(text.trim())
            .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)))
    }
}

fn summary(v: &Value) -> String {
    v["summary"].as_str().unwrap().to_string()
}

/// The whole answer of `check affected --list` for `range` with `extra` flags: nothing runs.
fn list_of(root: &Path, range: &str, extra: &[&str]) -> Value {
    let out = Command::new(BIN)
        .args(["check", "affected", range, "--list", "--dir"])
        .arg(root)
        .args(extra)
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(text.trim())
        .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], Value::Bool(true), "{v}");
    v["result"].clone()
}

fn targets(v: &Value) -> Vec<String> {
    v["rust_targets"]
        .as_array()
        .unwrap_or_else(|| panic!("no rust_targets in {v}"))
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// Poll until `done` says the thing happened, at most 30 seconds.
fn wait_for(what: &str, done: impl Fn() -> bool) {
    for _ in 0..600 {
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("never saw {what}");
}

/// REQ-1 (S1): a docs-only range selects only the related checks, and a small code range the
/// changed file's direct tests — both under the card selection an author, a reviewer and a lander
/// use, pinned by `--list` comparisons of the two ranges.
#[test]
fn a_docs_only_range_selects_the_related_checks_and_a_code_range_its_direct_tests() {
    let docs = Fixture::new(
        &[
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/small.rs", "// a\n"),
            ("docs/a.md", "a\n"),
            (
                "tests/doc_words.rs",
                "fn main() { let _ = [\"docs/a.md\"]; }\n",
            ),
            ("tests/small_cli.rs", "fn main() {}\n"),
            ("tests/other_plain.rs", "fn main() {}\n"),
        ],
        &[("docs/a.md", "b\n")],
    );
    let answer = list_of(docs.root(), &docs.range(), &["--card"]);
    assert_eq!(answer["selection"], "card", "{answer}");
    assert_eq!(
        targets(&answer),
        ["doc_words"],
        "a docs-only range selects only the check that reads the doc: {answer}"
    );
    assert!(
        !targets(&answer).contains(&"small_cli".to_string())
            && !targets(&answer).contains(&"other_plain".to_string()),
        "{answer}"
    );

    let code = Fixture::code();
    let answer = list_of(code.root(), &code.range(), &["--card"]);
    assert_eq!(answer["selection"], "card", "{answer}");
    let got = targets(&answer);
    assert!(
        got.contains(&"update_models_cli".to_string()),
        "the changed file's direct test joins: {answer}"
    );
    assert!(
        !got.contains(&"other_plain".to_string()) && !got.contains(&"doc_words".to_string()),
        "nothing else joins a small code range: {answer}"
    );
}

/// Note 12753 (REQ-1): a README-only change selects the test that names README.md — the
/// name-naming rule holds for every tracked path, not only `skills/` and `docs/`, so a README
/// fix reaches the tests that read README.md again.
#[test]
fn a_readme_only_change_selects_the_test_that_names_readme() {
    let fx = Fixture::new(
        &[
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/small.rs", "// a\n"),
            (
                "tests/readme_words.rs",
                "fn main() { let _ = \"README.md\"; }\n",
            ),
            ("tests/small_cli.rs", "fn main() {}\n"),
        ],
        &[("README.md", "y\n")],
    );
    for extra in [&["--card"][..], &["--lane"][..], &[][..]] {
        let answer = list_of(fx.root(), &fx.range(), extra);
        let got = targets(&answer);
        assert!(
            got.contains(&"readme_words".to_string()),
            "{extra:?} selects the README reader: {answer}"
        );
        assert!(
            !got.contains(&"small_cli".to_string()),
            "{extra:?} adds no test that names no changed path: {answer}"
        );
    }
}

/// Note 12788 (REQ-1): a changed src Rust file also selects the home-write scan — the scan
/// re-classifies every HOME root use in src, so a src change can add or change a HOME use and
/// must be re-scanned before landing. The full pick is untouched: the leader's batch check runs
/// everything already.
#[test]
fn a_changed_src_rust_file_selects_the_home_write_scan() {
    let fx = Fixture::new(
        &[
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/update_models.rs", "// a\n"),
            ("src/other.rs", "// a\n"),
            ("tests/home_write_scan.rs", "fn main() {}\n"),
            ("tests/update_models_cli.rs", "fn main() {}\n"),
            ("tests/other_plain.rs", "fn main() {}\n"),
        ],
        &[("src/update_models.rs", "// b\n")],
    );
    for extra in [&["--card"][..], &["--lane"][..]] {
        let answer = list_of(fx.root(), &fx.range(), extra);
        let got = targets(&answer);
        assert!(
            got.contains(&"home_write_scan".to_string()),
            "{extra:?} selects the home-write scan for a changed src Rust file: {answer}"
        );
        assert!(
            got.contains(&"update_models_cli".to_string()),
            "{extra:?} keeps the changed file's direct test: {answer}"
        );
        assert!(
            !got.contains(&"other_plain".to_string()),
            "{extra:?} adds no unrelated test: {answer}"
        );
    }
    // The full pick is untouched by the rule.
    let answer = list_of(fx.root(), &fx.range(), &[]);
    assert!(
        !targets(&answer).contains(&"home_write_scan".to_string()),
        "the full pick adds no scan of its own: {answer}"
    );
}

/// REQ-3 (S1): a passed check of the same inputs is reused — the second run cites the first and
/// runs no cargo; `--full` reads no earlier run.
#[test]
fn a_passed_check_of_the_same_inputs_is_reused_without_a_rerun() {
    let fx = Fixture::code();
    let r = Run::new();
    let first = r.go(&fx, &["--card"], "");
    assert_eq!(first["result"], "PASS", "{first}");
    assert_eq!(r.nextest_runs().len(), 1, "{:?}", r.nextest_runs());
    let records = r.reuse_records(&fx);
    assert_eq!(
        records.len(),
        1,
        "the passed run is recorded: {:?}",
        records
    );
    let record: Value = serde_json::from_str(&fs::read_to_string(&records[0]).unwrap()).unwrap();
    assert_eq!(record["pick"], "card", "{record}");
    assert!(
        summary(&first).ends_with(" result=PASS"),
        "{}",
        summary(&first)
    );

    let second = r.go(&fx, &["--card"], "");
    let line = summary(&second);
    assert!(line.contains(" reused_of="), "the reuse is cited: {line}");
    assert_eq!(second["result"], "PASS", "{second}");
    assert_eq!(
        r.nextest_runs().len(),
        1,
        "the reused run ran no cargo: {:?}",
        r.nextest_runs()
    );
    assert!(
        second["steps"].as_array().unwrap().is_empty(),
        "no step ran again: {second}"
    );
    assert_eq!(second["reused_of"], first["out"], "{second}");
    // The receipt of the reused run cites the reuse and stays the one line for its head.
    let text = fs::read_to_string(r.out().join("summary.txt")).unwrap();
    assert_eq!(text.trim_end(), line, "{text}");

    // `--full` reads no earlier run: the wide check of a batch always runs.
    let full = r.go(&fx, &["--card", "--full"], "");
    assert_eq!(full["result"], "PASS", "{full}");
    assert_eq!(
        r.nextest_runs().len(),
        2,
        "--full must not reuse: {:?}",
        r.nextest_runs()
    );
}

/// C-818: the same tree under a new head (a reworded commit) reuses the passed check, and the
/// reused summary names the head of THIS run, not the earlier one, while `reused_of=` still names
/// the run it comes from. The READY gates judge the summary by the head it names.
#[test]
fn a_reused_summary_names_the_current_head_and_keeps_its_source() {
    let fx = Fixture::code();
    let r = Run::new();
    let first = r.go(&fx, &["--card"], "");
    assert_eq!(first["result"], "PASS", "{first}");
    let old_head = fx.head();
    git_ok(
        fx.root(),
        &["commit", "-q", "--amend", "-m", "change, reworded"],
    );
    let head = fx.head();
    assert_ne!(head, old_head, "the amend made a new head");

    let second = r.go(&fx, &["--card"], "");
    assert_eq!(second["result"], "PASS", "{second}");
    assert_eq!(r.nextest_runs().len(), 1, "{:?}", r.nextest_runs());
    let line = summary(&second);
    assert!(
        line.split(' ')
            .any(|w| w == format!("head={}", &head[..12])),
        "the reused summary names the current head: {line}"
    );
    assert!(
        !line.contains(&old_head[..12]),
        "the earlier head is gone from the summary: {line}"
    );
    assert!(
        line.contains(" reused_of="),
        "the source stays named: {line}"
    );
    assert_eq!(second["reused_of"], first["out"], "{second}");
    let text = fs::read_to_string(r.out().join("summary.txt")).unwrap();
    assert_eq!(text.trim_end(), line, "{text}");
}

/// REQ-3 (S1): a failed check is never reused and never cached; the next run continues it as
/// today's narrowed rerun.
#[test]
fn a_failed_check_is_never_reused_or_cached() {
    let fx = Fixture::code();
    let r = Run::new();
    let first = r.go(&fx, &["--card"], "t_a");
    assert_eq!(first["result"], "FAIL", "{first}");
    assert!(
        r.reuse_records(&fx).is_empty(),
        "a failed run records nothing: {:?}",
        r.reuse_records(&fx)
    );
    let second = r.go(&fx, &["--card"], "");
    let line = summary(&second);
    assert!(
        line.contains(" rerun_of="),
        "the next run continues the failed one: {line}"
    );
    assert!(
        !line.contains("reused_of"),
        "a failed run is not reused: {line}"
    );
    assert_eq!(second["result"], "PASS", "{second}");
    assert_eq!(r.nextest_runs().len(), 2, "{:?}", r.nextest_runs());
}

/// REQ-3 (S1): a different head tree or a different selection is never reused.
#[test]
fn a_different_tree_or_selection_is_never_reused() {
    let fx = Fixture::code();
    let r = Run::new();
    let first = r.go(&fx, &["--card"], "");
    assert_eq!(first["result"], "PASS", "{first}");
    assert_eq!(r.nextest_runs().len(), 1);

    // A new head commit is a new tree: the check runs again.
    let head2 = fx.commit(&[("src/other.rs", "// b\n")]);
    let range2 = format!("{}..{head2}", fx.base);
    let second = r.go_range(&fx, &range2, &["--card"], "", "0", None);
    let line = summary(&second);
    assert!(
        !line.contains("reused_of"),
        "a different tree is not reused: {line}"
    );
    assert_eq!(second["result"], "PASS", "{second}");
    assert_eq!(r.nextest_runs().len(), 2, "{:?}", r.nextest_runs());

    // The same inputs under another selection run again.
    let third = r.go_range(&fx, &range2, &["--lane"], "", "0", None);
    let line = summary(&third);
    assert!(
        !line.contains("reused_of"),
        "a different selection is not reused: {line}"
    );
    assert_eq!(r.nextest_runs().len(), 3, "{:?}", r.nextest_runs());
}

/// REQ-4 (S1): a second run of the same inputs while the first still runs waits for it and reuses
/// its result instead of running its own.
#[test]
fn a_second_run_of_the_same_inputs_waits_and_reuses_the_first() {
    let fx = Fixture::code();
    let r = Run::new();
    let tests = "update_models_cli:t_a update_models_cli:t_b other_plain:t_c";
    let git_dir = Command::new("sh")
        .args(["-c", "dirname \"$(command -v git)\""])
        .output()
        .unwrap();
    let path = format!(
        "{}:{}:/usr/bin:/bin",
        r.tools.path().display(),
        String::from_utf8_lossy(&git_dir.stdout).trim()
    );
    let mut first = Command::new(BIN);
    first
        .args(["check", "affected", &fx.range(), "--dir"])
        .arg(fx.root())
        .arg("--slot-dir")
        .arg(r.slots.path())
        .arg("--out")
        .arg(r.out())
        .arg("--card")
        .env("HOME", r.home.path())
        .env_remove("MOAI_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("MOAI_HEAVY_SLOT_FD")
        .env_remove("RUST_TEST_THREADS")
        .env_remove("NEXTEST_TEST_THREADS")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .env("MOAI_TEST_MACHINE", ROOMY)
        .env("MOAI_CHECK_REUSE_WAIT_SECS", "60")
        .env("PATH", path.clone())
        .env("FAKE_CALLS", r.calls())
        .env("FAKE_TESTS", tests)
        .env("FAKE_FAIL", "")
        .env("FAKE_SLEEP", "4")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = first.spawn().unwrap();
    // The first run holds the inputs from its first step on; wait until its test step is deep in
    // its sleep, then start the second run of the same inputs.
    let calls = r.calls();
    wait_for("the first run's test step", || {
        fs::read_to_string(&calls)
            .unwrap_or_default()
            .contains("nextest run")
    });
    let second = r.go(&fx, &["--card"], "");
    let line = summary(&second);
    assert!(
        line.contains(" reused_of="),
        "the wait ends in a reuse: {line}"
    );
    assert!(
        line.contains(" reuse_wait="),
        "the bounded wait is reported: {line}"
    );
    assert_eq!(second["result"], "PASS", "{second}");
    assert_eq!(
        r.nextest_runs().len(),
        1,
        "the waiting session ran no cargo: {:?}",
        r.nextest_runs()
    );
    let status = child.wait().unwrap();
    assert!(status.success(), "the first run failed: {status}");
}

/// REQ-5 (S1, tool side): a session that is not the registered leader is refused the wide set and
/// pointed at `--card`; `--list` and `--card` stay open to it; a run with no session id is refused
/// too, because no leader is registered for it either.
#[test]
fn a_non_leader_session_is_refused_the_wide_set_and_pointed_at_card() {
    let fx = Fixture::code();
    let r = Run::new();
    let o = r.register(&fx, AGENT, "agent-t", "agent");
    assert_eq!(o["ok"], Value::Bool(true), "{o}");

    let refused = r.go_value(&fx, &fx.range(), &[], "", "0", Some(AGENT));
    assert_eq!(refused["ok"], Value::Bool(false), "{refused}");
    let message = refused["error"]["message"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(
        message.contains("--card"),
        "the refusal names the way: {message}"
    );

    // A run with no session id is not the registered leader either.
    let refused = r.go_value(&fx, &fx.range(), &[], "", "0", None);
    assert_eq!(refused["ok"], Value::Bool(false), "{refused}");

    // The same session's card run and its --list run answer as before.
    let card = r.go(&fx, &["--card"], "");
    assert_eq!(card["result"], "PASS", "{card}");
    let listed = list_of(fx.root(), &fx.range(), &[]);
    assert_eq!(listed["mode"], "list", "{listed}");
    assert_eq!(r.nextest_runs().len(), 1, "{:?}", r.nextest_runs());
}

/// REQ-5 (S1, tool side): the registered leader session runs the wide set as today.
#[test]
fn the_registered_leader_session_runs_the_wide_set() {
    let fx = Fixture::code();
    let r = Run::new();
    let o = r.register(&fx, LEADER, "leader", "leader");
    assert_eq!(o["ok"], Value::Bool(true), "{o}");
    let wide = r.go(&fx, &[], "");
    let line = summary(&wide);
    assert_eq!(wide["result"], "PASS", "{wide}");
    assert!(
        !line.contains("selection="),
        "the leader's bare run keeps the bare line: {line}"
    );
    assert_eq!(r.nextest_runs().len(), 1, "{:?}", r.nextest_runs());
}

/// Criterion 7 (note 13067): a changed `tests/**` file selects the repository scans that read it.
/// The scan reads other tests' sources, so its own rule files do not change; the card set takes it
/// by its scope, and so is a scan over the whole tree, which reads that file too. A source change
/// takes neither: for any other path the card set still asks for a changed rule file.
#[test]
fn a_changed_test_file_selects_the_scans_that_read_it() {
    const SCANS: &str = r#"{"about":"fixture","scans":[
      {"id":"home","checks":["cargo test --offline --locked --test home_isolation_scan"],
       "scope":[{"prefix":"tests/","suffixes":[".rs"]}],"rules":["tests/home_isolation_scan.rs"]},
      {"id":"every","checks":["cargo test --offline --locked --test whole_tree_scan"],
       "scope":[{"prefix":""}],"rules":["tests/whole_tree_scan.rs"]}]}"#;
    let base: &[(&str, &str)] = &[
        ("Cargo.toml", "[package]\nname = \"x\"\n"),
        ("tools/repo_scans.json", SCANS),
        ("src/update_models.rs", "// a\n"),
        ("tests/update_models_cli.rs", "fn main() {}\n"),
        ("tests/card_cli.rs", "fn main() {}\n"),
        ("tests/home_isolation_scan.rs", "fn main() {}\n"),
        ("tests/whole_tree_scan.rs", "fn main() {}\n"),
    ];
    let scan = "home_isolation_scan".to_string();

    let fx = Fixture::new(base, &[("tests/card_cli.rs", "fn main() { /* b */ }\n")]);
    let answer = list_of(fx.root(), &fx.range(), &["--card"]);
    let got = targets(&answer);
    assert!(got.contains(&scan), "the reading scan joins: {answer}");
    assert!(
        got.contains(&"whole_tree_scan".to_string()),
        "a whole-tree scan reads the changed test too: {answer}"
    );

    let fx = Fixture::new(base, &[("src/update_models.rs", "// b\n")]);
    let answer = list_of(fx.root(), &fx.range(), &["--card"]);
    assert!(answer["card_wide"].is_null(), "{answer}");
    let got = targets(&answer);
    assert!(
        !got.contains(&scan) && !got.contains(&"whole_tree_scan".to_string()),
        "a source change reaches neither: {answer}"
    );
}
