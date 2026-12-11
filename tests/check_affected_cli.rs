//! SPEC-20261120-check-affected: `check affected <base>..<head>` picks the tests a change can
//! break and runs them. Temporary git repositories and fake `cargo`, `python3` and `rustfmt`
//! scripts only: the real tools, the real HOME and the machine's heavy slots are never used.
//! The fake `python3` is there to show that no step calls it.
//!
//! The fakes are extensionless `#!/bin/sh` scripts, which Windows cannot start: a test that needs
//! a fake tool to run and succeed is `#[cfg(unix)]` (as the sibling check-affected files are), and
//! the helpers only those tests use are allowed to sit unused on Windows (C-977).
#![cfg_attr(windows, allow(dead_code))]
mod common;
use common::git::{git, git_ok};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;

const SCANS: &str = r#"{"about":"fixture","scans":[
  {"id":"home","checks":["cargo test --offline --locked --test home_isolation_scan"]},
  {"id":"lib","checks":["cargo test --offline --locked --lib state_dir"]}]}"#;

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

struct Fixture {
    dir: tempfile::TempDir,
    base: String,
    head: String,
}

impl Fixture {
    /// A repository with the tests of the integration-day misses and one commit on top of
    /// the base that changes `changed`.
    fn new(scans: bool, changed: &[(&str, &str)]) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        put(p, "README.md", "x\n");
        put(p, "Cargo.toml", common::FIXTURE_MANIFEST);
        put(p, "src/update_models.rs", "// a\n");
        put(p, "src/ops/alpha.rs", "// a\n");
        put(p, "tests/update_command_cli.rs", "fn main() {}\n");
        put(p, "tests/bundle_body_cli.rs", "mod common;\nfn main() {}\n");
        put(p, "tests/card_cli.rs", "mod common;\nfn main() {}\n");
        put(p, "tests/solo_cli.rs", "fn main() {}\n");
        put(p, "tests/home_isolation_scan.rs", "fn main() {}\n");
        put(p, "tests/help_layout.rs", "fn main() {}\n");
        put(p, "tests/update_tux_tty_test.py", "#\n");
        put(p, "tests/bundle_ops_test.py", "#\n");
        put(p, "tests/common/mod.rs", "// helper\n");
        put(p, "tests/fixtures/help/all.txt", "a\n");
        if scans {
            put(p, "tools/repo_scans.json", SCANS);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        for (rel, text) in changed {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        Fixture { dir, base, head }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn range(&self) -> String {
        format!("{}..{}", self.base, self.head)
    }
}

/// A folder of fake tools. Every fake appends `<tool> <args>` to `calls.log`; one named in
/// `FAKE_FAIL` (a word of the arguments) exits 3. `git` is the real one.
struct Tools {
    dir: tempfile::TempDir,
}

impl Tools {
    fn new(names: &[&str]) -> Tools {
        let dir = tempfile::tempdir().unwrap();
        for n in names {
            let script = format!(
                "#!/bin/sh\necho \"{n} $*\" >> \"$FAKE_CALLS\"\necho \"{n} env CTD=$CARGO_TARGET_DIR MB=$MOAI_BIN RTT=$RUST_TEST_THREADS\" >> \"$FAKE_CALLS\"\ncase \"$FAKE_FAIL\" in\n  '') ;;\n  *) case \" $* \" in *\" $FAKE_FAIL \"*) exit 3 ;; esac ;;\nesac\nexit 0\n"
            );
            let path = dir.path().join(n);
            fs::write(&path, script).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        Tools { dir }
    }

    fn calls(&self) -> PathBuf {
        self.dir.path().join("calls.log")
    }

    fn calls_text(&self) -> String {
        fs::read_to_string(self.calls()).unwrap_or_default()
    }

    /// PATH with the fakes first and only `git` and the system's shell tools after them.
    fn path(&self) -> String {
        let git_dir = common::git::git_executable()
            .parent()
            .expect("the resolved git executable has a parent directory")
            .to_path_buf();
        common::git::path_env_with(&[self.dir.path(), &git_dir])
    }
}

fn slot_dir() -> tempfile::TempDir {
    slot_dir_with(4)
}

/// A slot folder whose limits file allows `max` heavy runs; 0 makes every acquire refuse (125).
fn slot_dir_with(max: u32) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(
        d.path().join("limits.json"),
        format!(r#"{{"max":{max},"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}}"#),
    )
    .unwrap();
    d
}

/// The whole answer: `(ok, result or error)`.
fn affected(fx: &Fixture, extra: &[&str], tools: Option<(&Tools, &str)>) -> (bool, Value) {
    affected_env(fx, extra, tools, &[])
}

/// [`affected`] with `envs` set for the run. The caller's own thread knobs never leak in from
/// the machine running the tests: both are removed first.
fn affected_env(
    fx: &Fixture,
    extra: &[&str],
    tools: Option<(&Tools, &str)>,
    envs: &[(&str, &str)],
) -> (bool, Value) {
    let mut cmd = Command::new(BIN);
    // No caller build folder: the step logs go under the temporary repository's own
    // `target/`, never as `check-affected-<head>` folders into the build folder of this run.
    cmd.args(["check", "affected", &fx.range(), "--dir"])
        .arg(fx.root())
        .args(extra)
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("RUST_TEST_THREADS")
        .env_remove("NEXTEST_TEST_THREADS")
        .envs(envs.iter().copied())
        .stdin(Stdio::null());
    if let Some((t, fail)) = tools {
        cmd.env("PATH", t.path())
            .env("FAKE_CALLS", t.calls())
            .env("FAKE_FAIL", fail);
    }
    let out = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: Value = serde_json::from_str(&text)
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

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn labels(v: &Value) -> Vec<String> {
    v["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["label"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_misses_of_the_integration_day_are_selected() {
    let fx = Fixture::new(true, &[("src/update_models.rs", "// b\n")]);
    let (ok, r) = affected(&fx, &["--list"], None);
    assert!(ok, "{r}");
    let rust = names(&r["rust_targets"]);
    for want in ["update_command_cli", "home_isolation_scan"] {
        assert!(rust.contains(&want.to_string()), "{want} in {rust:?}");
    }
    assert!(!rust.contains(&"bundle_body_cli".to_string()), "{rust:?}");
    // SPEC-20261123-rust-scans-before-ready REQ-3, REQ-4: the fixture holds Python test modules
    // of the same area; none is selected, listed or counted.
    assert!(r.get("python_modules").is_none(), "{r}");
    assert!(!r.to_string().contains("update_tux_tty_test"), "{r}");
    assert!(!r.to_string().contains("py="), "{r}");
    assert_eq!(r["scans"], "listed:1");
}

/// SPEC-20261123-rust-scans-before-ready REQ-3: a range that changes only Python test modules
/// and tools plans the fixed steps and the one test step, and no step runs Python.
#[test]
fn a_range_of_python_files_plans_no_python_step() {
    let fx = Fixture::new(
        true,
        &[
            ("tests/update_tux_tty_test.py", "# b\n"),
            ("tools/other_tool.py", "# b\n"),
        ],
    );
    let (ok, r) = affected(&fx, &["--list"], None);
    assert!(ok, "{r}");
    let l = labels(&r);
    assert_eq!(l, ["diff_check", "fmt", "clippy", "test"], "{l:?}");
    for step in r["steps"].as_array().unwrap() {
        let command = step["command"].to_string();
        assert!(
            !command.contains("python") && !command.contains("unittest"),
            "{command}"
        );
    }
}

#[test]
fn areas_changed_tests_fixtures_and_the_helper_select_their_targets() {
    let fx = Fixture::new(
        false,
        &[
            ("tests/solo_cli.rs", "fn main() { /* b */ }\n"),
            ("tests/fixtures/help/all.txt", "b\n"),
            ("tests/common/mod.rs", "// helper b\n"),
        ],
    );
    let (ok, r) = affected(&fx, &["--list"], None);
    assert!(ok, "{r}");
    let rust = names(&r["rust_targets"]);
    for want in ["solo_cli", "help_layout", "bundle_body_cli", "card_cli"] {
        assert!(rust.contains(&want.to_string()), "{want} in {rust:?}");
    }
    assert!(
        !rust.contains(&"update_command_cli".to_string()),
        "{rust:?}"
    );
}

/// C-1001: a test reads a skill document through `skills/moai` joined with the path inside the
/// package, so the repository path never appears in it. The card set, the lane set and the full set
/// of a range that changes only that document still pick the test, the card set stays the card
/// set (no wide answer), and a test that names another document is not picked.
#[test]
fn a_changed_skill_document_selects_the_test_that_reads_it_by_its_package_path() {
    let reader = "fn package(rel: &str) -> std::path::PathBuf {\n    std::path::Path::new(\"skills/moai\").join(rel)\n}\nconst FLOW: &str = \"references/flows/zz-flow.md\";\nfn main() {}\n";
    let other = "const FLOW: &str = \"references/flows/other.md\";\nfn main() {}\n";
    // The fixture paths are assembled, not written whole: the skill reference scan reads a
    // literal `skills/moai/...` path of this file as a reference that must exist.
    let doc = |name: &str| format!("skills/{}/references/flows/{name}", "moai");
    let mut fx = Fixture::new(
        false,
        &[
            (doc("zz-flow.md").as_str(), "a\n"),
            (doc("other.md").as_str(), "a\n"),
            ("tests/zz_flow_reader.rs", reader),
            ("tests/zz_other_reader.rs", other),
        ],
    );
    fx.base = fx.head.clone();
    let fx = then(fx, |root| put(root, &doc("zz-flow.md"), "b\n"));
    for extra in [&["--list"][..], &["--card", "--list"][..]] {
        let (ok, r) = affected(&fx, extra, None);
        assert!(ok, "{extra:?}: {r}");
        let rust = names(&r["rust_targets"]);
        assert!(
            rust.contains(&"zz_flow_reader".to_string()),
            "{extra:?}: {rust:?}"
        );
        assert!(
            !rust.contains(&"zz_other_reader".to_string()),
            "{extra:?}: {rust:?}"
        );
        assert!(r["card_wide"].is_null(), "{extra:?}: {r}");
    }
    let (ok, r) = affected(&fx, &["--card", "--list"], None);
    assert!(ok, "{r}");
    assert_eq!(r["selection"], "card", "{r}");
}

#[test]
fn the_fixed_steps_and_the_host_targets_are_always_listed() {
    let host = std::env::consts::OS;
    let fx = Fixture::new(
        false,
        &[
            ("README.md", "y\n"),
            ("src/ops/alpha.rs", "// b\n"),
            (
                "tests/solo_cli.rs",
                &format!("#[cfg(target_os = \"{host}\")]\nfn main() {{}}\n"),
            ),
            ("tools/a.sh", "#!/bin/sh\n"),
        ],
    );
    let (ok, r) = affected(&fx, &["--list"], None);
    assert!(ok, "{r}");
    let l = labels(&r);
    for want in [
        "diff_check",
        "fmt",
        "ops_rustfmt",
        "bash_n:tools/a.sh",
        "clippy",
        "test",
    ] {
        assert!(l.contains(&want.to_string()), "{want} in {l:?}");
    }
    // SPEC-20261122-check-affected-one-slot REQ-3: one test step, no per-kind steps.
    for gone in ["test_lib", "test_bins", "test_targets"] {
        assert!(!l.contains(&gone.to_string()), "{gone} in {l:?}");
    }
    let ops = r["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == "ops_rustfmt")
        .unwrap();
    assert_eq!(
        ops["command"],
        serde_json::json!([
            "rustfmt",
            "--edition",
            "2021",
            "--check",
            "src/ops/alpha.rs"
        ])
    );
    assert!(names(&r["rust_targets"]).contains(&"solo_cli".to_string()));
    assert_eq!(r["host_os"], host);
}

#[test]
fn a_head_behind_its_base_tip_counts_only_its_own_changes() {
    // The head's history left the base before the tip changed `src/card.rs`: the changed paths
    // are those since the merge base (three dots), so the tip's own change selects nothing.
    let fx = Fixture::new(false, &[("src/update_models.rs", "// b\n")]);
    git_ok(fx.root(), &["checkout", "-q", "-b", "tip", &fx.base]);
    put(fx.root(), "src/card.rs", "// the tip's own change\n");
    git_ok(fx.root(), &["add", "-A"]);
    git_ok(fx.root(), &["commit", "-q", "-m", "tip"]);
    let tip = git(fx.root(), &["rev-parse", "HEAD"]).trim().to_string();
    git_ok(fx.root(), &["checkout", "-q", "main"]);
    let mut cmd = Command::new(BIN);
    let out = cmd
        .args([
            "check",
            "affected",
            &format!("{tip}..{}", fx.head),
            "--list",
            "--dir",
        ])
        .arg(fx.root())
        .env_remove("MOAI_HOME")
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    let rust = names(&v["result"]["rust_targets"]);
    assert!(rust.contains(&"update_command_cli".to_string()), "{rust:?}");
    assert!(!rust.contains(&"card_cli".to_string()), "{rust:?}");
    assert_eq!(v["result"]["changed"], 1, "{v}");
}

/// Commit `change` on top of the fixture and return the fixture with the new head.
fn then(mut fx: Fixture, change: impl Fn(&Path)) -> Fixture {
    change(fx.root());
    git_ok(fx.root(), &["add", "-A"]);
    git_ok(fx.root(), &["commit", "-q", "-m", "more"]);
    fx.head = git(fx.root(), &["rev-parse", "HEAD"]).trim().to_string();
    fx
}

fn list_rust(fx: &Fixture, dir: &Path) -> Vec<String> {
    let out = Command::new(BIN)
        .args(["check", "affected", &fx.range(), "--list", "--dir"])
        .arg(dir)
        .env_remove("MOAI_HOME")
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    names(&v["result"]["rust_targets"])
}

#[test]
fn a_renamed_file_counts_its_old_path_too() {
    // Git's default rename detection would print only `src/zzz.rs`; the old area's tests must
    // still be selected, whatever the user's `diff.renames` says.
    let fx = then(Fixture::new(false, &[("README.md", "y\n")]), |p| {
        git_ok(p, &["mv", "src/update_models.rs", "src/zzz.rs"]);
    });
    let rust = list_rust(&fx, fx.root());
    assert!(rust.contains(&"update_command_cli".to_string()), "{rust:?}");
}

#[test]
fn a_non_ascii_path_is_read_whatever_the_quote_setting() {
    let fx = Fixture::new(false, &[("README.md", "y\n")]);
    git_ok(fx.root(), &["config", "core.quotepath", "true"]);
    let fx = then(fx, |p| put(p, "src/update_한글.rs", "// a\n"));
    let rust = list_rust(&fx, fx.root());
    assert!(rust.contains(&"update_command_cli".to_string()), "{rust:?}");
}

#[test]
fn a_folder_inside_the_repository_reads_the_repository_root() {
    let fx = Fixture::new(false, &[("src/update_models.rs", "// b\n")]);
    let rust = list_rust(&fx, &fx.root().join("src"));
    assert!(rust.contains(&"update_command_cli".to_string()), "{rust:?}");
}

/// The step logs go below the caller's build folder, never into a `target/` of the repository,
/// and no step calls `python3` (SPEC-20261123-rust-scans-before-ready REQ-3).
#[test]
#[cfg(unix)]
fn the_step_logs_go_to_the_callers_target_folder_and_no_step_calls_python() {
    let fx = Fixture::new(false, &[("src/update_models.rs", "// b\n")]);
    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let slots = slot_dir();
    let theirs = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args(["check", "affected", &fx.range(), "--dir"])
        .arg(fx.root())
        .args(["--slot-dir"])
        .arg(slots.path())
        .env_remove("MOAI_HOME")
        .env("CARGO_TARGET_DIR", theirs.path())
        .env("PATH", tools.path())
        .env("FAKE_CALLS", tools.calls())
        .env("FAKE_FAIL", "")
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    let calls = tools.calls_text();
    assert!(!calls.contains("python3"), "a step called python3: {calls}");
    let want = format!("cargo env CTD={}", theirs.path().display());
    assert!(!calls.contains("CTD= "), "{calls}");
    assert!(calls.contains(&want), "{want} in {calls}");
    let logs = fs::read_dir(theirs.path()).unwrap().flatten().any(|e| {
        e.file_name()
            .to_string_lossy()
            .starts_with("check-affected-")
    });
    assert!(logs, "the step logs are below the caller's target folder");
    assert!(
        !fx.root().join("target").exists(),
        "logs and builds go to the caller's target folder"
    );
}

#[test]
fn a_project_without_a_scan_list_says_scans_none() {
    let fx = Fixture::new(false, &[("src/update_models.rs", "// b\n")]);
    let (ok, r) = affected(&fx, &["--list"], None);
    assert!(ok, "{r}");
    assert_eq!(r["scans"], "none");
    assert!(!names(&r["rust_targets"]).contains(&"home_isolation_scan".to_string()));
}

// SPEC-20261124-ready-receipt-followup AC-4: a `--lane` run says so in its summary line, right
// after `scans=`, and a bare run writes the line as before.
#[test]
#[cfg(unix)]
fn the_summary_line_says_a_lane_run() {
    let fx = Fixture::new(true, &[("src/update_models.rs", "// b\n")]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    for (extra, lane) in [(vec!["--lane"], true), (vec![], false)] {
        let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
        let mut args = vec!["--slot-dir", slot.as_str()];
        args.extend(extra);
        let (ok, r) = affected(&fx, &args, Some((&tools, "")));
        assert!(ok, "{r}");
        let line = r["summary"].as_str().unwrap();
        assert!(line.ends_with(" result=PASS"), "{line}");
        let words: Vec<&str> = line.split(' ').collect();
        let scans = words.iter().position(|w| w.starts_with("scans=")).unwrap();
        assert_eq!(
            words.get(scans + 1) == Some(&"selection=lane"),
            lane,
            "{line}"
        );
        assert_eq!(words.contains(&"selection=lane"), lane, "{line}");
        assert_eq!(r["selection"], if lane { "lane" } else { "full" });
        let out = std::path::Path::new(r["out"].as_str().unwrap());
        let file = std::fs::read_to_string(out.join("summary.txt")).unwrap();
        assert_eq!(file, format!("{line}\n"));
    }
}

#[test]
fn list_reads_only_and_shows_the_selection() {
    let fx = Fixture::new(true, &[("src/update_models.rs", "// b\n")]);
    let before = (
        git(fx.root(), &["status", "--porcelain", "--ignored"]),
        git(fx.root(), &["for-each-ref"]),
    );
    let (ok, r) = affected(&fx, &["--list"], None);
    assert!(ok, "{r}");
    assert_eq!(r["writes"], false);
    let after = (
        git(fx.root(), &["status", "--porcelain", "--ignored"]),
        git(fx.root(), &["for-each-ref"]),
    );
    assert_eq!(before, after);
    assert!(!fx.root().join("target").exists());
}

#[test]
#[cfg(unix)]
fn a_failed_step_with_keep_going_does_not_stop_the_rest_and_the_summary_says_fail() {
    let fx = Fixture::new(true, &[("src/update_models.rs", "// b\n")]);
    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let args = ["--slot-dir", slot.as_str(), "--keep-going"];
    // A heavy step fails (the cheap steps all pass): the rest still run (REQ-4).
    let (ok, r) = affected(&fx, &args, Some((&tools, "clippy")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.starts_with("check-affected base="), "{line}");
    assert!(line.contains(" clippy=3 "), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    assert!(!line.contains("stopped_at"), "{line}");
    // The keys come in the order the steps run, then the result. The binary is built by the
    // test step, so no `build_cli` step exists (SPEC-20261123-rust-scans-before-ready REQ-3).
    let keys: Vec<&str> = line
        .split(' ')
        .skip(1)
        .filter_map(|w| w.split_once('=').map(|(k, _)| k))
        .collect();
    assert_eq!(
        keys,
        [
            "base",
            "head",
            "targets",
            "scans",
            "test-threads",
            "diff_check",
            "fmt",
            "clippy",
            "test",
            "result"
        ],
        "{line}"
    );
    assert_eq!(r["result"], "FAIL");
    // The steps after the failed one still ran: one test call (the fake `cargo nextest
    // --version` succeeds, so nextest runs it).
    let calls = tools.calls_text();
    let later = "cargo nextest run --retries 2 --flaky-result pass -j 4 --locked --offline --no-fail-fast --lib --bin moai-cli --test home_isolation_scan --test update_command_cli";
    assert!(calls.contains(later), "{later} in {calls}");
    // No step runs Python, though the fixture holds a module of the same area.
    assert!(!calls.contains("python3"), "{calls}");

    // Every step passing gives PASS and exit 0 for each key.
    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let (ok, r) = affected(&fx, &args, Some((&tools, "")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.ends_with(" result=PASS"), "{line}");
    // A step key never carries 3 (a commit id can start with a 3, so look at whole words).
    assert!(
        !line
            .split(' ')
            .any(|w| w.split_once('=').is_some_and(|(_, v)| v == "3")),
        "{line}"
    );
    assert_eq!(r["steps"].as_array().unwrap().len(), labels(&r).len());
}

/// The keys of a summary line, in order.
fn keys(line: &str) -> Vec<&str> {
    line.split(' ')
        .skip(1)
        .filter_map(|w| w.split_once('=').map(|(k, _)| k))
        .collect()
}

/// SPEC-20261122-check-light-stop REQ-1 to REQ-3: a cheap step that fails stops the run before
/// clippy and the tests; the other cheap steps still run; the
/// summary names the first failed one right before the result and has no word for a step that
/// did not run.
#[test]
#[cfg(unix)]
fn a_failed_cheap_step_stops_before_the_heavy_steps() {
    let fx = Fixture::new(
        true,
        &[
            ("src/update_models.rs", "// b\n"),
            ("src/ops/alpha.rs", "// b\n"),
        ],
    );
    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let (ok, r) = affected(&fx, &["--slot-dir", slot.as_str()], Some((&tools, "fmt")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" fmt=3 "), "{line}");
    assert!(line.ends_with(" stopped_at=fmt result=FAIL"), "{line}");
    assert_eq!(
        keys(line),
        [
            "base",
            "head",
            "targets",
            "scans",
            "test-threads",
            "diff_check",
            "fmt",
            "ops_rustfmt",
            "stopped_at",
            "result"
        ],
        "{line}"
    );
    assert_eq!(r["result"], "FAIL");
    // The other cheap steps ran; nothing heavy and no Python did.
    let calls = tools.calls_text();
    assert!(calls.contains("rustfmt --edition 2021 --check"), "{calls}");
    for never in ["clippy", "--lib", "--bin moai-cli", "--test ", "python3"] {
        assert!(!calls.contains(never), "{never} ran: {calls}");
    }
    for line in calls.lines().filter(|l| l.starts_with("cargo ")) {
        assert!(
            line.starts_with("cargo fmt ") || line.starts_with("cargo env "),
            "a heavy cargo step ran: {line}"
        );
    }
    let ran: Vec<String> = r["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["label"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ran, ["diff_check", "fmt", "ops_rustfmt"], "{r}");
}

/// REQ-1 with the three kinds of cheap step: a real trailing-space `git diff --check` failure,
/// an operation-file format check whose program cannot start (127) and a real `bash -n` failure.
#[test]
#[cfg(unix)]
fn every_kind_of_cheap_failure_stops_the_run() {
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    // Changed files, the step that must stop the run and the fake tools on the path.
    type Case<'a> = (&'a [(&'a str, &'a str)], &'a str, &'a [&'a str]);
    let cases: [Case; 3] = [
        (
            &[("src/update_models.rs", "// trailing \n")],
            "diff_check",
            &["cargo", "python3", "rustfmt"],
        ),
        (
            &[("src/ops/alpha.rs", "// b\n")],
            "ops_rustfmt",
            // No fake `rustfmt` on the path: the step cannot start.
            &["cargo", "python3"],
        ),
        (
            &[("tools/a.sh", "if true; then\n")],
            "bash_n:tools/a.sh",
            &["cargo", "python3", "rustfmt"],
        ),
    ];
    for (changed, stopped, fakes) in cases {
        let fx = Fixture::new(false, changed);
        let tools = Tools::new(fakes);
        let (ok, r) = affected(&fx, &["--slot-dir", slot.as_str()], Some((&tools, "")));
        assert!(ok, "{stopped}: {r}");
        let line = r["summary"].as_str().unwrap();
        // The summary key of a repeated label stops at its `:`.
        let key = stopped.split(':').next().unwrap();
        assert!(
            line.ends_with(&format!(" stopped_at={key} result=FAIL")),
            "{stopped}: {line}"
        );
        let calls = tools.calls_text();
        for never in ["clippy", "--lib", "--bin moai-cli", "python3"] {
            assert!(!calls.contains(never), "{stopped}: {never} ran: {calls}");
        }
    }
}

#[test]
#[cfg(unix)]
fn a_program_that_cannot_start_is_127_and_a_refused_slot_keeps_its_code() {
    let fx = Fixture::new(false, &[("src/ops/alpha.rs", "// b\n")]);
    // No fake `rustfmt` on the path: the step cannot start.
    let tools = Tools::new(&["cargo"]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let (ok, r) = affected(&fx, &["--slot-dir", slot.as_str()], Some((&tools, "")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" ops_rustfmt=127 "), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");

    // A limits file with `max` 0 makes the heavy slot refuse (125): no cargo step runs.
    let tools = Tools::new(&["cargo", "rustfmt"]);
    let refusing = slot_dir_with(0);
    let refusing = refusing.path().to_string_lossy().to_string();
    let (ok, r) = affected(&fx, &["--slot-dir", refusing.as_str()], Some((&tools, "")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" clippy=125 test=125 "), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    let calls = tools.calls_text();
    assert!(
        !calls.contains("clippy") && !calls.contains("--lib"),
        "{calls}"
    );
}

/// C-977: the failure class the `cfg(unix)` tests above leave out on Windows. A fake tool that is an
/// extensionless sh script cannot be started there, so its step ends 127 (a program that cannot
/// start) and the run stops at the first cheap step, with the fake never having run.
#[cfg(windows)]
#[test]
fn a_fake_tool_that_windows_cannot_start_ends_its_step_127_and_stops_the_run() {
    let fx = Fixture::new(false, &[("src/update_models.rs", "// b\n")]);
    let tools = Tools::new(&["cargo", "rustfmt"]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let (ok, r) = affected(&fx, &["--slot-dir", slot.as_str()], Some((&tools, "")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" fmt=127 "), "{line}");
    assert!(line.ends_with(" stopped_at=fmt result=FAIL"), "{line}");
    assert_eq!(tools.calls_text(), "", "the fake cargo must not have run");
}

#[test]
fn a_checkout_that_is_not_the_head_runs_nothing() {
    let fx = Fixture::new(false, &[("src/update_models.rs", "// b\n")]);
    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let args = ["--slot-dir", slot.as_str()];

    // A modified tracked file.
    put(fx.root(), "README.md", "dirty\n");
    let (ok, e) = affected(&fx, &args, Some((&tools, "")));
    assert!(
        !ok && e["message"]
            .as_str()
            .unwrap()
            .contains("a tracked file is modified"),
        "{e}"
    );
    git_ok(fx.root(), &["checkout", "-q", "--", "README.md"]);

    // A checkout that is not the range's head.
    git_ok(fx.root(), &["checkout", "-q", "--detach", &fx.base]);
    let (ok, e) = affected(&fx, &args, Some((&tools, "")));
    assert!(
        !ok && e["message"]
            .as_str()
            .unwrap()
            .contains("check out the head first"),
        "{e}"
    );

    // A base that cannot be read.
    git_ok(fx.root(), &["checkout", "-q", "main"]);
    let mut cmd = Command::new(BIN);
    let out = cmd
        .args(["check", "affected", "no-such-ref..HEAD", "--dir"])
        .arg(fx.root())
        .env("PATH", tools.path())
        .env("FAKE_CALLS", tools.calls())
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], false, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("cannot be read"),
        "{v}"
    );
    assert_eq!(tools.calls_text(), "", "no step may have run");
}

/// Fake `cargo` and `rustfmt` where formatting has an effect: `rustfmt --check` exits 1 while a
/// file it is given holds `UNFORMATTED`, and a run without `--check` rewrites that file. The fake
/// `cargo` rewrites nothing, as `cargo fmt` does not reach the `src/ops/` files.
fn formatting_tools() -> Tools {
    let tools = Tools::new(&["cargo", "rustfmt"]);
    let script = r#"#!/bin/sh
echo "rustfmt $*" >> "$FAKE_CALLS"
check=0
for a in "$@"; do [ "$a" = --check ] && check=1; done
rc=0
for a in "$@"; do
  case "$a" in
  *.rs)
    if grep -q UNFORMATTED "$a"; then
      if [ "$check" = 1 ]; then echo "Diff in $a"; rc=1; else echo '// formatted' > "$a"; fi
    fi
    ;;
  esac
done
exit $rc
"#;
    fs::write(tools.dir.path().join("rustfmt"), script).unwrap();
    tools
}

/// Runs a printed command in the repository with the fakes first on PATH.
fn shell(fx: &Fixture, tools: &Tools, command: &str) {
    let status = Command::new("sh")
        .args(["-c", command])
        .current_dir(fx.root())
        .env("PATH", tools.path())
        .env("FAKE_CALLS", tools.calls())
        .env("FAKE_FAIL", "")
        .status()
        .unwrap();
    assert!(status.success(), "{command}");
}

fn step_of<'a>(result: &'a Value, label: &str) -> &'a Value {
    result["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label}: {result}"))
}

const OPS_FIX: &str = "cargo fmt --all && rustfmt --edition 2021 src/ops/alpha.rs";

/// The one command `--list` names formats the changed `src/ops` files too, so a lane that ran it
/// once passes `ops_rustfmt` on its first run.
#[test]
#[cfg(unix)]
fn the_listed_format_command_passes_ops_rustfmt_on_the_first_run() {
    let fx = Fixture::new(false, &[("src/ops/alpha.rs", "// UNFORMATTED\n")]);
    let tools = formatting_tools();
    let (ok, r) = affected(&fx, &["--list"], Some((&tools, "")));
    assert!(ok, "{r}");
    assert_eq!(r["format_command"], OPS_FIX, "{r}");

    shell(&fx, &tools, r["format_command"].as_str().unwrap());
    let fx = then(fx, |_| {});
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let (ok, r) = affected(&fx, &["--slot-dir", slot.as_str()], Some((&tools, "")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" ops_rustfmt=0 "), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
}

/// An unformatted `src/ops` file still fails `ops_rustfmt`; the step's log and record name the
/// command that fixes it, and the check itself changes no file.
#[test]
#[cfg(unix)]
fn an_unformatted_ops_file_still_fails_and_the_log_names_the_fix() {
    let fx = Fixture::new(false, &[("src/ops/alpha.rs", "// UNFORMATTED\n")]);
    let tools = formatting_tools();
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let (ok, r) = affected(&fx, &["--slot-dir", slot.as_str()], Some((&tools, "")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" ops_rustfmt=1 "), "{line}");
    assert!(line.ends_with(" result=FAIL"), "{line}");
    let ops = step_of(&r, "ops_rustfmt");
    assert_eq!(ops["fix"], OPS_FIX, "{r}");
    let log = fs::read_to_string(ops["log"].as_str().unwrap()).unwrap();
    assert!(log.contains(&format!("\nfix: {OPS_FIX}\n")), "{log}");
    assert!(log.contains("Diff in src/ops/alpha.rs"), "{log}");
    assert_eq!(
        fs::read_to_string(fx.root().join("src/ops/alpha.rs")).unwrap(),
        "// UNFORMATTED\n",
        "the check rewrites nothing"
    );
    assert!(step_of(&r, "fmt").get("fix").is_none(), "{r}");
}

/// A failed `fmt` step names the command too, and without a changed operation file it is
/// `cargo fmt` alone.
#[test]
fn a_failed_fmt_step_names_the_fix() {
    let fx = Fixture::new(false, &[("src/update_models.rs", "// b\n")]);
    let tools = Tools::new(&["cargo", "rustfmt"]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let (ok, r) = affected(&fx, &["--slot-dir", slot.as_str()], Some((&tools, "fmt")));
    assert!(ok, "{r}");
    assert_eq!(step_of(&r, "fmt")["fix"], "cargo fmt --all", "{r}");
}

/// A changed path the shell would read is quoted, so the printed command runs nothing else.
#[test]
#[cfg(unix)]
fn the_format_command_quotes_a_path_the_shell_would_read() {
    let odd = "src/ops/a'$(touch pwned).rs";
    let fx = Fixture::new(false, &[(odd, "// UNFORMATTED\n")]);
    let tools = formatting_tools();
    let (ok, r) = affected(&fx, &["--list"], Some((&tools, "")));
    assert!(ok, "{r}");
    let command = r["format_command"].as_str().expect("a format command");
    shell(&fx, &tools, command);
    assert!(!fx.root().join("pwned").exists(), "{command}");
    assert_eq!(
        fs::read_to_string(fx.root().join(odd)).unwrap(),
        "// formatted\n",
        "{command}"
    );
}

/// SPEC-20261120-test-parallelism-cap REQ-1: the summary names the cap (4 without a limit), the
/// nextest `test` step gets `-j 4` and no other step does, and libtest gets `RUST_TEST_THREADS=4`
/// on the `test` step alone.
#[test]
#[cfg(unix)]
fn the_summary_names_the_thread_cap_and_only_the_test_step_gets_it() {
    let fx = Fixture::new(true, &[("src/update_models.rs", "// b\n")]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let args = ["--slot-dir", slot.as_str()];

    // nextest: the fake `cargo nextest --version` succeeds.
    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let (ok, r) = affected(&fx, &args, Some((&tools, "")));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" scans=listed:1 test-threads=4 "), "{line}");
    let calls = tools.calls_text();
    for l in calls.lines().filter(|l| l.starts_with("cargo ")) {
        assert_eq!(
            l.contains(" -j "),
            l.starts_with("cargo nextest run "),
            "only the nextest test step is capped: {l}"
        );
    }
    assert!(
        calls.contains("cargo nextest run --retries 2 --flaky-result pass -j 4 --locked"),
        "{calls}"
    );

    // libtest: `--version` fails, so `cargo test` runs and takes the cap from its env.
    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let (ok, r) = affected(&fx, &args, Some((&tools, "--version")));
    assert!(ok, "{r}");
    assert_eq!(r["runner"], "cargo-test", "{r}");
    assert!(r["summary"].as_str().unwrap().contains(" test-threads=4 "));
    let calls = tools.calls_text();
    assert!(!calls.contains(" -j "), "{calls}");
    let mut seen = 0;
    let mut lines = calls.lines();
    while let Some(l) = lines.next() {
        // Each fake call logs its arguments, then the env it saw.
        let Some(env) = lines.next() else { break };
        if l.starts_with("cargo ") {
            let capped = env.ends_with(" RTT=4");
            assert_eq!(capped, l.starts_with("cargo test "), "{l} / {env}");
            seen += usize::from(capped);
        }
    }
    assert_eq!(seen, 1, "{calls}");
}

/// REQ-1: a knob the caller set is kept — no `-j` over nextest's, no env over libtest's — and the
/// summary shows the caller's value.
#[test]
#[cfg(unix)]
fn a_thread_knob_the_caller_set_is_kept() {
    let fx = Fixture::new(true, &[("src/update_models.rs", "// b\n")]);
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    let args = ["--slot-dir", slot.as_str()];

    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let (ok, r) = affected_env(
        &fx,
        &args,
        Some((&tools, "")),
        &[("NEXTEST_TEST_THREADS", "2")],
    );
    assert!(ok, "{r}");
    assert!(
        r["summary"].as_str().unwrap().contains(" test-threads=2 "),
        "{r}"
    );
    let calls = tools.calls_text();
    assert!(
        calls.contains("cargo nextest run --retries 2 --flaky-result pass --locked"),
        "{calls}"
    );
    assert!(!calls.contains(" -j "), "{calls}");

    let tools = Tools::new(&["cargo", "python3", "rustfmt"]);
    let (ok, r) = affected_env(
        &fx,
        &args,
        Some((&tools, "--version")),
        &[("RUST_TEST_THREADS", "8")],
    );
    assert!(ok, "{r}");
    assert!(
        r["summary"].as_str().unwrap().contains(" test-threads=8 "),
        "{r}"
    );
    let calls = tools.calls_text();
    assert!(calls.contains(" RTT=8"), "{calls}");
    assert!(!calls.contains(" RTT=4"), "{calls}");
}
