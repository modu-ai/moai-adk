//! SPEC-20261123-check-precise-selection: `check affected --list` picks a precise set with
//! `--lane` and the full set without it. Every case builds a temporary git repository and reads
//! the command's answer; the real HOME, the real tools and the machine's heavy slots are not used.
// C-977: the fakes of this file are extensionless sh scripts that Windows cannot start, so the
// tests that need one to run are `cfg(unix)` and their helpers may sit unused on Windows.
#![cfg_attr(windows, allow(dead_code))]
mod common;
use common::git::{git, git_ok};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A repository holding `files`, one commit on top of it that writes `changed`, and the range
/// between them.
struct Repo {
    dir: tempfile::TempDir,
    range: String,
}

fn commit_all(p: &Path, msg: &str) -> String {
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", msg]);
    git(p, &["rev-parse", "HEAD"]).trim().to_string()
}

fn init(p: &Path) {
    git_ok(p, &["init", "-q", "-b", "main"]);
    git_ok(p, &["config", "user.email", "t@example.invalid"]);
    git_ok(p, &["config", "user.name", "t"]);
}

impl Repo {
    fn new(files: &[(&str, &str)], changed: &[(&str, &str)]) -> Repo {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        init(p);
        put(p, "README.md", "x\n");
        for (rel, text) in files {
            put(p, rel, text);
        }
        let base = commit_all(p, "base");
        for (rel, text) in changed {
            put(p, rel, text);
        }
        let head = commit_all(p, "change");
        Repo {
            dir,
            range: format!("{base}..{head}"),
        }
    }

    fn root(&self) -> PathBuf {
        self.dir.path().to_path_buf()
    }
}

/// The `--list` answer for `range` in `root`; a refused command fails the test with its text.
fn list_in(root: &Path, range: &str, extra: &[&str]) -> Value {
    let out = Command::new(BIN)
        .args(["check", "affected", range, "--list", "--dir"])
        .arg(root)
        .args(extra)
        .env_remove("MOAI_HOME")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    let v: Value = serde_json::from_str(text.lines().next().unwrap_or(""))
        .unwrap_or_else(|_| panic!("`check affected {extra:?}` gave no answer: {text} / {err}"));
    assert_eq!(
        v["ok"],
        Value::Bool(true),
        "`check affected {extra:?}` refused: {v}"
    );
    v["result"].clone()
}

fn list(repo: &Repo, extra: &[&str]) -> Value {
    list_in(&repo.root(), &repo.range, extra)
}

fn rust(v: &Value) -> BTreeSet<String> {
    v["rust_targets"]
        .as_array()
        .unwrap_or_else(|| panic!("no rust_targets in {v}"))
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn lane_and_full(repo: &Repo) -> (BTreeSet<String>, BTreeSet<String>) {
    let lane = rust(&list(repo, &["--lane"]));
    let full = rust(&list(repo, &[]));
    assert!(
        lane.is_subset(&full),
        "the full set must hold every lane target: lane {lane:?}, full {full:?}"
    );
    (lane, full)
}

const PLAIN: &str = "fn main() {}\n";

/// Three scans: one scoped to `src/update/`, one scoped to the docs folder with a rule file
/// under `tools/`, one without a scope.
const SCAN_LIST: &str = r#"{"scans": [
  {"id": "update-scan", "rules": ["tests/update_switch_layer.rs"], "scope": [{"prefix": "src/update/", "suffixes": [".rs"]}], "checks": ["cargo test --offline --locked --test update_switch_layer"]},
  {"id": "docs-scan", "rules": ["tools/doc_walk.sh"], "scope": [{"prefix": "docs/", "suffixes": [".md"]}], "checks": ["cargo test --offline --locked --test doc_references"]},
  {"id": "bare-scan", "checks": ["cargo test --offline --locked --test other_plain"]}
]}"#;

fn scan_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("tools/repo_scans.json", SCAN_LIST),
        ("tools/doc_walk.sh", "#\n"),
        ("src/update/switch.rs", "// a\n"),
        ("src/card.rs", "// a\n"),
        ("tests/update_switch_layer.rs", PLAIN),
        ("tests/doc_references.rs", PLAIN),
        ("tests/other_plain.rs", PLAIN),
    ]
}

// AC-1: a scan whose scope misses the diff, and a scan without a scope, leave the lane set;
// the full set keeps every scan target.
#[test]
fn scan_scope_decides_the_lane_and_the_full_set_keeps_every_scan() {
    let repo = Repo::new(&scan_files(), &[("src/update/switch.rs", "// b\n")]);
    let (lane, full) = lane_and_full(&repo);
    assert!(
        lane.contains("update_switch_layer"),
        "the scan whose scope holds src/update/switch.rs stays: {lane:?}"
    );
    assert!(
        !lane.contains("doc_references"),
        "the docs scan's scope misses the diff: {lane:?}"
    );
    assert!(
        !lane.contains("other_plain"),
        "a scan without a scope leaves the lane: {lane:?}"
    );
    for want in ["update_switch_layer", "doc_references", "other_plain"] {
        assert!(full.contains(want), "the full set keeps {want}: {full:?}");
    }
}

// AC-1: a changed rule file keeps its scan in the lane although its scope misses the diff.
#[test]
fn scan_rule_file_keeps_its_scan_in_the_lane() {
    let repo = Repo::new(&scan_files(), &[("tools/doc_walk.sh", "# b\n")]);
    let (lane, _) = lane_and_full(&repo);
    assert!(
        lane.contains("doc_references"),
        "the docs scan's rule file changed: {lane:?}"
    );
    assert!(
        !lane.contains("update_switch_layer"),
        "the update scan is neither in scope nor in its rules: {lane:?}"
    );
}

/// The three scans above plus one `always` scan of the docs folder that reads its files at run
/// time (SPEC-20261123-land-file-read-scans D-9).
const ALWAYS_SCAN_LIST: &str = r#"{"scans": [
  {"id": "update-scan", "rules": ["tests/update_switch_layer.rs"], "scope": [{"prefix": "src/update/", "suffixes": [".rs"]}], "checks": ["cargo test --offline --locked --test update_switch_layer"]},
  {"id": "bare-scan", "checks": ["cargo test --offline --locked --test other_plain"]},
  {"id": "reads-docs", "always": true, "rules": ["tests/doc_readers.rs"], "scope": [{"prefix": "docs/", "suffixes": [".md"]}], "checks": ["cargo test --offline --locked --test doc_readers"]}
]}"#;

fn always_scan_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("tools/repo_scans.json", ALWAYS_SCAN_LIST),
        ("src/update/switch.rs", "// a\n"),
        ("docs/a.md", "a\n"),
        ("tests/update_switch_layer.rs", PLAIN),
        ("tests/doc_readers.rs", PLAIN),
        ("tests/other_plain.rs", PLAIN),
    ]
}

// SPEC-20261123-land-file-read-scans D-9: an `always` scan joins the full set only when the diff
// is in its scope or is one of its rule files; a scan that is not `always` keeps joining it.
#[test]
fn an_always_scan_joins_the_full_set_only_when_the_diff_touches_it() {
    let miss = Repo::new(&always_scan_files(), &[("src/update/switch.rs", "// b\n")]);
    let (lane, full) = lane_and_full(&miss);
    assert!(
        !full.contains("doc_readers"),
        "the reads scan's scope misses the diff, so its tests stay out: {full:?}"
    );
    assert!(
        full.contains("other_plain") && full.contains("update_switch_layer"),
        "scans that are not `always` keep joining the full set: {full:?}"
    );
    assert!(!lane.contains("doc_readers"), "{lane:?}");

    let scope_hit = Repo::new(&always_scan_files(), &[("docs/a.md", "b\n")]);
    let (lane, full) = lane_and_full(&scope_hit);
    for set in [&lane, &full] {
        assert!(
            set.contains("doc_readers"),
            "a changed file in the scope selects the reads scan's tests: {set:?}"
        );
    }

    let rule_hit = Repo::new(
        &always_scan_files(),
        &[("tests/doc_readers.rs", "fn main() { /* b */ }\n")],
    );
    let (_, full) = lane_and_full(&rule_hit);
    assert!(full.contains("doc_readers"), "{full:?}");
}

fn common_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("tests/common/mod.rs", "pub mod git;\npub mod home;\n"),
        ("tests/common/git.rs", "pub fn g() {}\n"),
        ("tests/common/home.rs", "pub fn h() {}\n"),
        (
            "tests/alpha_cli.rs",
            "mod common;\nuse common::git::g;\nfn main() { g() }\n",
        ),
        (
            "tests/beta_home.rs",
            "mod common;\nfn main() { crate::common::home::h() }\n",
        ),
        ("tests/gamma_plain.rs", PLAIN),
    ]
}

// AC-2: a change to one helper sub-module selects only the tests that name it in the lane;
// the full set keeps every consumer.
#[test]
fn common_sub_module_change_selects_only_its_users_in_the_lane() {
    let repo = Repo::new(
        &common_files(),
        &[("tests/common/home.rs", "pub fn h() {}\n// b\n")],
    );
    let (lane, full) = lane_and_full(&repo);
    assert!(lane.contains("beta_home"), "the home user stays: {lane:?}");
    assert!(
        !lane.contains("alpha_cli"),
        "alpha_cli names only common::git: {lane:?}"
    );
    for want in ["alpha_cli", "beta_home"] {
        assert!(full.contains(want), "the full set keeps {want}: {full:?}");
    }
    assert!(
        !full.contains("gamma_plain"),
        "gamma_plain uses no helper: {full:?}"
    );
}

// AC-2: a change to the helper's mod.rs keeps every consumer in the lane.
#[test]
fn common_mod_change_keeps_every_consumer_in_the_lane() {
    let repo = Repo::new(
        &common_files(),
        &[("tests/common/mod.rs", "pub mod git;\npub mod home;\n// b\n")],
    );
    let (lane, _) = lane_and_full(&repo);
    for want in ["alpha_cli", "beta_home"] {
        assert!(lane.contains(want), "mod.rs reaches {want}: {lane:?}");
    }
}

fn path_import_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("tests/common/mod.rs", "pub mod git;\n"),
        ("tests/common/git.rs", "pub fn g() {}\n"),
        ("tests/common/spawn_cap.rs", "pub fn s() {}\n"),
        ("tests/common/deep.rs/x.rs", "pub fn d() {}\n"),
        (
            "tests/alpha_cli.rs",
            "mod common;\nuse common::git::g;\nfn main() { g() }\n",
        ),
        (
            "tests/path_user.rs",
            "#[path = \"common/spawn_cap.rs\"]\nmod spawn_cap;\nfn main() { spawn_cap::s() }\n",
        ),
        (
            "tests/renamed_user.rs",
            "#[path = \"common/spawn_cap.rs\"]\nmod cap;\nfn main() { cap::s() }\n",
        ),
        (
            "tests/stem_user.rs",
            "mod spawn_cap; // helper\nfn main() { spawn_cap::s() }\n",
        ),
        (
            "tests/deep_user.rs",
            "#[path = \"common/deep.rs/x.rs\"]\nmod x;\nfn main() { x::d() }\n",
        ),
        ("tests/gamma_plain.rs", PLAIN),
    ]
}

// AC-9: a helper that a test imports by `#[path = "common/<file>"]` (or a module named like the
// file) reaches that test in both selections; the lane adds no other consumer of `tests/common`.
#[test]
fn common_path_import_keeps_its_users_in_both_selections() {
    let repo = Repo::new(
        &path_import_files(),
        &[("tests/common/spawn_cap.rs", "pub fn s() {}\n// b\n")],
    );
    let (lane, full) = lane_and_full(&repo);
    for (label, set) in [("lane", &lane), ("full", &full)] {
        for want in ["path_user", "renamed_user", "stem_user"] {
            assert!(set.contains(want), "{label} keeps {want}: {set:?}");
        }
        for not in ["gamma_plain", "deep_user"] {
            assert!(!set.contains(not), "{label} leaves {not} out: {set:?}");
        }
    }
    assert!(
        !lane.contains("alpha_cli"),
        "the lane leaves a `mod common` consumer that does not name the file: {lane:?}"
    );
    assert!(
        full.contains("alpha_cli"),
        "the full set keeps every `mod common` consumer: {full:?}"
    );
}

// AC-10: a deeper helper path keeps every `mod common` consumer in the lane, adds the tests that
// import that very file by path, and leaves the other path importers out. The folder is named
// `deep.rs` so that a rule reading any `common/<name>.rs/…` path as a sub-module file would narrow
// the lane and fail here.
#[test]
fn common_deeper_path_keeps_every_consumer_and_its_path_users() {
    let repo = Repo::new(
        &path_import_files(),
        &[("tests/common/deep.rs/x.rs", "pub fn d() {}\n// b\n")],
    );
    let (lane, full) = lane_and_full(&repo);
    for (label, set) in [("lane", &lane), ("full", &full)] {
        for want in ["alpha_cli", "deep_user"] {
            assert!(set.contains(want), "{label} keeps {want}: {set:?}");
        }
        for not in ["path_user", "renamed_user", "stem_user", "gamma_plain"] {
            assert!(!set.contains(not), "{label} leaves {not} out: {set:?}");
        }
    }
}

// AC-3: a test tagged with the host OS joins the lane only when its first word names a changed
// area; the full set keeps it.
#[test]
fn os_tagged_test_joins_the_lane_by_area_only() {
    let tagged = format!(
        "#[cfg(target_os = \"{}\")]\nfn main() {{}}\n",
        std::env::consts::OS
    );
    let files = vec![
        ("src/update/switch.rs", "// a\n"),
        ("src/statusline.rs", "// a\n"),
        ("tests/statusline_host.rs", tagged.as_str()),
        ("tests/update_host.rs", tagged.as_str()),
    ];
    let repo = Repo::new(&files, &[("src/update/switch.rs", "// b\n")]);
    let (lane, full) = lane_and_full(&repo);
    assert!(
        lane.contains("update_host"),
        "update_host names the changed area: {lane:?}"
    );
    assert!(
        !lane.contains("statusline_host"),
        "statusline is not a changed area: {lane:?}"
    );
    assert!(
        full.contains("statusline_host"),
        "the full set keeps every host-tagged test: {full:?}"
    );
}

// AC-4: the answer names the selection.
#[test]
fn selection_field_names_lane_or_full() {
    let repo = Repo::new(&scan_files(), &[("src/card.rs", "// b\n")]);
    assert_eq!(list(&repo, &["--lane"])["selection"], "lane");
    assert_eq!(list(&repo, &[])["selection"], "full");
}

fn text_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("skills/moai/workflows/x.md", "a\n"),
        ("docs/a.md", "a\n"),
        (
            "tests/workflow_words.rs",
            "fn main() { let _ = \"skills/moai/workflows/x.md\"; }\n",
        ),
        (
            "tests/page_words.rs",
            "fn main() { let _ = \"docs/a.md\"; }\n",
        ),
        ("tests/other_words.rs", PLAIN),
    ]
}

// AC-5: a changed skill or doc file selects the tests whose source names it, in both selections.
#[test]
fn text_change_selects_the_tests_that_name_the_file() {
    let repo = Repo::new(&text_files(), &[("skills/moai/workflows/x.md", "b\n")]);
    let (lane, full) = lane_and_full(&repo);
    for set in [&lane, &full] {
        assert!(
            set.contains("workflow_words"),
            "workflow_words names the changed skill file: {set:?}"
        );
        assert!(
            !set.contains("page_words") && !set.contains("other_words"),
            "only the test naming the file joins: {set:?}"
        );
    }
    let repo = Repo::new(&text_files(), &[("docs/a.md", "b\n")]);
    let (lane, _) = lane_and_full(&repo);
    assert!(
        lane.contains("page_words"),
        "page_words names the changed doc: {lane:?}"
    );
}

/// A branch forked at `fork`, the integration branch moved by one commit, and that move merged
/// into the branch: `(repo root, fork, tip, merge)`.
fn merged_tip_repo() -> (tempfile::TempDir, String, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    init(p);
    put(p, "README.md", "x\n");
    put(p, "src/card.rs", "// a\n");
    let fork = commit_all(p, "fork");
    git_ok(p, &["switch", "-q", "-c", "feature"]);
    put(p, "src/card.rs", "// b\n");
    commit_all(p, "feature");
    git_ok(p, &["switch", "-q", "main"]);
    put(p, "src/tip_one.rs", "// t\n");
    put(p, "src/tip_two.rs", "// t\n");
    let tip = commit_all(p, "tip");
    git_ok(p, &["switch", "-q", "feature"]);
    git_ok(p, &["merge", "-q", "--no-edit", "main"]);
    let merge = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    (dir, fork, tip, merge)
}

// AC-6: a range from the old fork point after the tip was merged in carries a range note; a
// range from the merge base carries none.
#[test]
fn range_from_an_old_fork_point_carries_a_note() {
    let (dir, fork, tip, merge) = merged_tip_repo();
    let wide = list_in(
        dir.path(),
        &format!("{fork}..{merge}"),
        &["--integration-ref", "main"],
    );
    let note = &wide["range_note"];
    assert!(note.is_object(), "a widened range is noted: {wide}");
    assert_eq!(note["merge_base"], Value::String(tip.clone()), "{note}");
    assert_eq!(note["extra_changed"], 2, "the tip's two files: {note}");
    let narrow = list_in(
        dir.path(),
        &format!("{tip}..{merge}"),
        &["--integration-ref", "main"],
    );
    assert!(
        narrow.get("range_note").is_none_or(Value::is_null),
        "a range from the merge base is not noted: {narrow}"
    );
}

/// The profile the interview writes for a project whose declared checks are `(id, command)`.
fn checks_profile(checks: &[(&str, &str)]) -> String {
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

/// A non-Rust repository whose profile declares `checks` (no `Cargo.toml`, no tracked `.rs`):
/// its run plans `diff_check` and one `sh -c` step per check. Returns `(root, range, head)`.
fn web_repo(checks: &[(&str, &str)]) -> (tempfile::TempDir, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    init(p);
    put(p, "package.json", "{}\n");
    put(p, "src/index.ts", "export const a = 1;\n");
    put(p, ".moai/project.yaml", &checks_profile(checks));
    let base = commit_all(p, "base");
    put(p, "src/index.ts", "export const a = 2;\n");
    let head = commit_all(p, "change");
    (dir, format!("{base}..{head}"), head)
}

/// A slot folder of the run's own, so the machine's heavy slots are not used.
fn own_slots() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(
        d.path().join("limits.json"),
        r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    )
    .unwrap();
    d
}

/// Waits until the run itself wrote `path`, bounded by `secs`: progress-bound, never a bare
/// sleep with no ceiling. Panics when the ceiling passes first.
fn wait_for_step_log(path: &Path, secs: u64) {
    let started = std::time::Instant::now();
    while !path.exists() {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(secs),
            "the run never wrote its step log {}: the run may be hung",
            path.display()
        );
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

/// Spawns a real run of `check affected` over `range` in `root` with its own slot folder and
/// temporary HOME: the real tools, the real HOME and the machine's heavy slots are not used.
/// `home` must outlive the child.
fn spawn_run(root: &Path, range: &str, slots: &Path, home: &Path) -> std::process::Child {
    Command::new(BIN)
        .args(["check", "affected", range, "--dir"])
        .arg(root)
        .arg("--slot-dir")
        .arg(slots)
        .env("HOME", home)
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

// SPEC-20261203-check-affected-stale-checkout AC-1 (REQ-1, REQ-2): the checkout moves while the
// run is mid-flight; the run stops before the remaining steps at the first step boundary after
// the move, keeps the logs of the steps already run, and ends result=STALE with
// stopped_at=checkout_moved instead of a PASS or FAIL over the moved tree.
#[test]
#[cfg(unix)]
fn a_run_whose_checkout_moves_mid_run_ends_stale() {
    let (dir, range, head) = web_repo(&[("wait", "sleep 3"), ("late", "true")]);
    let root = dir.path();
    // The branch a person checks out mid-run: one commit ahead of the range's head.
    git_ok(root, &["switch", "-q", "-c", "moved"]);
    put(root, "src/index.ts", "export const a = 3;\n");
    commit_all(root, "moved");
    git_ok(root, &["switch", "-q", "main"]);

    let slots = own_slots();
    let home = tempfile::tempdir().unwrap();
    let child = spawn_run(root, &range, slots.path(), home.path());
    // Progress-bound: the first step's log says the run is stepping; the second's says the first
    // boundary passed with the checkout still at the head. The move then lands while the
    // `sleep 3` check runs, so the next boundary sees it.
    let out = root
        .join("target")
        .join(format!("check-affected-{}", &head[..12]));
    wait_for_step_log(&out.join("01-diff_check.log"), 60);
    wait_for_step_log(&out.join("02-check_wait.log"), 60);
    git_ok(root, &["switch", "-q", "moved"]);

    let finished = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&finished.stdout).to_string();
    let v: Value = serde_json::from_str(text.lines().next().unwrap_or("")).unwrap_or_else(|_| {
        panic!(
            "no answer: {text} / {}",
            String::from_utf8_lossy(&finished.stderr)
        )
    });
    assert_eq!(v["ok"], Value::Bool(true), "{v}");
    let r = &v["result"];
    assert_eq!(r["result"], "STALE", "{v}");
    assert_eq!(r["stopped_at"], "checkout_moved", "{v}");
    assert_eq!(r["skipped"], serde_json::json!(["check:late"]), "{v}");
    let line = r["summary"].as_str().unwrap();
    assert!(
        line.ends_with(" stopped_at=checkout_moved result=STALE"),
        "{line}"
    );
    // The steps that already ran keep their logs; the skipped step wrote none.
    assert!(out.join("01-diff_check.log").exists(), "{v}");
    assert!(out.join("02-check_wait.log").exists(), "{v}");
    assert!(
        !out.join("03-check_late.log").exists(),
        "the skipped step wrote no log: {v}"
    );
    assert_eq!(r["steps"].as_array().unwrap().len(), 2, "{v}");
}

// SPEC-20261203-check-affected-stale-checkout AC-2 (REQ-3): a run whose range head is not the
// checkout HEAD is refused with today's message before any step runs and exits non-zero, and
// the output folder of that invocation holds no step log.
#[test]
fn a_start_head_mismatch_refuses_before_any_step_log() {
    let (dir, range, head) = web_repo(&[("lint", "echo lint")]);
    let root = dir.path();
    // The checkout stays on `moved`, one commit ahead of the range's head.
    git_ok(root, &["switch", "-q", "-c", "moved"]);
    put(root, "src/index.ts", "export const a = 3;\n");
    commit_all(root, "moved");

    let slots = own_slots();
    let home = tempfile::tempdir().unwrap();
    let finished = Command::new(BIN)
        .args(["check", "affected", &range, "--dir"])
        .arg(root)
        .arg("--slot-dir")
        .arg(slots.path())
        .env("HOME", home.path())
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        !finished.status.success(),
        "the refused run must exit non-zero: {:?}",
        finished.status.code()
    );
    let text = String::from_utf8_lossy(&finished.stdout).to_string();
    let v: Value = serde_json::from_str(text.lines().next().unwrap_or(""))
        .unwrap_or_else(|_| panic!("no answer: {text}"));
    assert_eq!(v["ok"], Value::Bool(false), "{v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("check affected refused: the checkout is at"),
        "{message}"
    );
    assert!(message.contains("check out the head first"), "{message}");
    // No step ran, so the run's output folder holds no step log (today it is not even created).
    let out = root
        .join("target")
        .join(format!("check-affected-{}", &head[..12]));
    let wrote_step_log = out.exists()
        && fs::read_dir(&out).unwrap().filter_map(|e| e.ok()).any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with('0') && name.ends_with(".log")
        });
    assert!(
        !wrote_step_log,
        "the refused run wrote a step log into {}",
        out.display()
    );
}

/// Fake tools, a repository on a Rust-shaped tree and the files a run writes, shared by the
/// cases that show the order of the cheap steps and the heavy-slot seat.
#[cfg(unix)]
mod cheap_first_support {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A fake `cargo` that records every call; `fmt` exits with `$FAKE_FMT_EXIT`, every other
    /// call succeeds. `rustfmt` succeeds.
    const FAKE_CARGO: &str = "#!/bin/sh\necho \"cargo $*\" >> \"$FAKE_CALLS\"\nif [ \"$1\" = fmt ]; then exit \"${FAKE_FMT_EXIT:-0}\"; fi\nexit 0\n";

    /// A repository whose one range changes `src/update_models.rs`; `branch` is the branch the
    /// range sits on (a `spec/` branch makes a missing `Moai-Spec` trailer a failing finding).
    pub fn repo(branch: &str) -> Repo {
        let repo = Repo::new(
            &[
                ("Cargo.toml", common::FIXTURE_MANIFEST),
                ("src/update_models.rs", "// a\n"),
                ("tests/update_command_cli.rs", "fn main() {}\n"),
            ],
            &[("src/update_models.rs", "// b\n")],
        );
        if branch != "main" {
            git_ok(&repo.root(), &["switch", "-q", "-c", branch]);
        }
        repo
    }

    /// The fake tool folder, a slot folder and a temporary HOME of one invocation.
    pub struct Tools {
        pub dir: tempfile::TempDir,
        pub slots: tempfile::TempDir,
        pub out: tempfile::TempDir,
        pub home: tempfile::TempDir,
    }

    impl Tools {
        /// `max` is the slot count of the limits file; 0 makes every seat request refuse.
        pub fn new(max: u32) -> Tools {
            let dir = tempfile::tempdir().unwrap();
            for (n, body) in [("cargo", FAKE_CARGO), ("rustfmt", "#!/bin/sh\nexit 0\n")] {
                let path = dir.path().join(n);
                fs::write(&path, body).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }
            let slots = tempfile::tempdir().unwrap();
            fs::write(
                slots.path().join("limits.json"),
                format!(
                    r#"{{"max":{max},"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}}"#
                ),
            )
            .unwrap();
            Tools {
                dir,
                slots,
                out: tempfile::tempdir().unwrap(),
                home: tempfile::tempdir().unwrap(),
            }
        }

        fn calls_path(&self) -> PathBuf {
            self.dir.path().join("calls.log")
        }

        /// The calls the fake `cargo` recorded, oldest first.
        pub fn calls(&self) -> Vec<String> {
            fs::read_to_string(self.calls_path())
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect()
        }

        /// What the run left in its output folder under this name.
        pub fn out_file(&self, name: &str) -> PathBuf {
            self.out.path().join(name)
        }

        /// The entries of the slot folder besides the limits file: a slot record or a queue
        /// file shows here.
        pub fn slot_records(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.slots.path())
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n != "limits.json")
                .collect();
            names.sort();
            names
        }

        /// The `result` of `moai check affected <range> --card` with the fakes on PATH and
        /// `fmt_exit` as the exit code of `cargo fmt`.
        pub fn go(&self, repo: &Repo, fmt_exit: &str) -> Value {
            self.go_with(repo, fmt_exit, &[])
        }

        /// [`Tools::go`] with `extra` arguments after the fixed ones.
        pub fn go_with(&self, repo: &Repo, fmt_exit: &str, extra: &[&str]) -> Value {
            let git_dir = common::git::git_executable()
                .parent()
                .expect("the resolved git executable has a parent directory")
                .to_path_buf();
            let path = common::git::path_env_with(&[self.dir.path(), &git_dir]);
            let out = Command::new(BIN)
                .args(["check", "affected", &repo.range, "--card", "--dir"])
                .arg(repo.root())
                .arg("--slot-dir")
                .arg(self.slots.path())
                .arg("--out")
                .arg(self.out.path())
                .args(extra)
                .env("HOME", self.home.path())
                .env_remove("MOAI_HOME")
                .env_remove("XDG_CACHE_HOME")
                .env_remove("CARGO_TARGET_DIR")
                .env_remove("MOAI_HEAVY_SLOT_FD")
                .env_remove("RUST_TEST_THREADS")
                .env_remove("NEXTEST_TEST_THREADS")
                .env_remove("CLAUDE_CODE_SESSION_ID")
                .env("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0")
                .env("PATH", path)
                .env("FAKE_CALLS", self.calls_path())
                .env("FAKE_FMT_EXIT", fmt_exit)
                .stdin(Stdio::null())
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&out.stdout);
            let at = text.find('{').unwrap_or(0);
            let v: Value = serde_json::from_str(&text[at..])
                .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
            assert_eq!(v["ok"], Value::Bool(true), "{v}");
            v["result"].clone()
        }

        /// A run that stopped at the cheap step `step` asked for no seat: no `heavy-slot.log`,
        /// no slot record, no runner probe and no heavy cargo call, and the answer names the
        /// step.
        pub fn assert_stopped_before_any_seat(&self, v: &Value, step: &str) {
            assert_eq!(v["stopped_at"], step, "{v}");
            assert_eq!(v["result"], "FAIL", "{v}");
            let line = v["summary"].as_str().unwrap();
            assert!(line.contains(&format!(" stopped_at={step} ")), "{line}");
            assert!(
                !self.out_file("heavy-slot.log").exists(),
                "a seat was requested: {}",
                fs::read_to_string(self.out_file("heavy-slot.log")).unwrap_or_default()
            );
            assert_eq!(self.slot_records(), Vec::<String>::new());
            assert_eq!(v["runner"], Value::Null, "{v}");
            let calls = self.calls();
            assert!(
                calls.iter().all(|c| c.starts_with("cargo fmt ")),
                "a cargo call besides fmt (a probe or a heavy step) started: {calls:?}"
            );
        }
    }
}

// SPEC-20261206-cheap-checks-first AC-1 (REQ-1, REQ-2): a failing `fmt` ends the run at `fmt`
// before any seat is asked, although the slot folder would give a seat.
#[cfg(unix)]
#[test]
fn cheap_first_a_failing_fmt_asks_for_no_seat() {
    let repo = cheap_first_support::repo("main");
    let t = cheap_first_support::Tools::new(4);
    let v = t.go(&repo, "1");
    t.assert_stopped_before_any_seat(&v, "fmt");
    let skipped = v["skipped"].as_array().unwrap();
    assert!(
        skipped.iter().any(|s| s == "clippy") && skipped.iter().any(|s| s == "test"),
        "{v}"
    );
}

// SPEC-20261206-cheap-checks-first AC-1 (REQ-1, REQ-2): on a `spec/` branch a commit without
// `Moai-Spec` fails the in-process `trailers` step, and the run ends there before any seat.
#[cfg(unix)]
#[test]
fn cheap_first_a_failing_trailers_step_asks_for_no_seat() {
    let repo = cheap_first_support::repo("spec/demo-20261206");
    let t = cheap_first_support::Tools::new(4);
    let v = t.go(&repo, "0");
    t.assert_stopped_before_any_seat(&v, "trailers");
}

// SPEC-20261206-cheap-checks-first AC-2 (REQ-3): a passed record of the same inputs answers the
// next run with no seat request. The second run's slot folder refuses every seat, so a request
// would show as a 125 on the heavy steps; the only cargo calls are `fmt` and the one runner probe.
#[cfg(unix)]
#[test]
fn cheap_first_reuse_answers_from_a_passed_record_with_no_seat() {
    let repo = cheap_first_support::repo("main");
    let first = cheap_first_support::Tools::new(4);
    let v = first.go(&repo, "0");
    assert_eq!(v["result"], "PASS", "{v}");

    let second = cheap_first_support::Tools::new(0);
    let v = second.go(&repo, "0");
    assert_eq!(v["result"], "PASS", "{v}");
    assert!(v["reused_of"].is_string(), "the record is cited: {v}");
    assert!(
        !second.out_file("heavy-slot.log").exists(),
        "a seat was requested"
    );
    assert_eq!(second.slot_records(), Vec::<String>::new());
    let calls = second.calls();
    assert_eq!(
        calls
            .iter()
            .filter(|c| c.starts_with("cargo nextest --version"))
            .count(),
        1,
        "the runner is probed once to match the record: {calls:?}"
    );
    assert!(
        calls
            .iter()
            .all(|c| c.starts_with("cargo fmt ") || c.starts_with("cargo nextest --version")),
        "a heavy step started: {calls:?}"
    );
}

// SPEC-20261206-cheap-checks-first AC-2 (REQ-3): with no record and a refused seat the run starts
// no cargo besides `cargo fmt`, the runner probe included: it is asked only when a record exists.
#[cfg(unix)]
#[test]
fn cheap_first_reuse_cold_run_with_a_refused_seat_starts_only_fmt() {
    let repo = cheap_first_support::repo("main");
    let t = cheap_first_support::Tools::new(0);
    let v = t.go(&repo, "0");
    let line = v["summary"].as_str().unwrap();
    // A failed head skips the merged-tree stage (SPEC-20261218-card-check-merged-registry).
    assert!(
        line.ends_with(" clippy=125 test=125 merged=not_run:head_fail result=FAIL"),
        "{line}"
    );
    assert!(
        t.out_file("heavy-slot.log").exists(),
        "the heavy steps asked for a seat"
    );
    let calls = t.calls();
    assert!(!calls.is_empty(), "the cheap fmt step ran");
    assert!(
        calls.iter().all(|c| c.starts_with("cargo fmt ")),
        "a cargo call besides fmt started: {calls:?}"
    );
}

// SPEC-20261206-cheap-checks-first AC-2 (REQ-3): a record answers only when every cheap step
// passed; with a passed record and a failing `fmt` the run still ends at `fmt` and cites nothing.
#[cfg(unix)]
#[test]
fn cheap_first_reuse_is_not_cited_when_a_cheap_step_fails() {
    let repo = cheap_first_support::repo("main");
    let first = cheap_first_support::Tools::new(4);
    let v = first.go(&repo, "0");
    assert_eq!(v["result"], "PASS", "{v}");

    let second = cheap_first_support::Tools::new(4);
    let v = second.go(&repo, "1");
    assert!(v["reused_of"].is_null(), "{v}");
    second.assert_stopped_before_any_seat(&v, "fmt");

    // With `--keep-going` the run goes on past the failed cheap step, so only the passed-cheap
    // condition keeps a record from answering for it: the run fails at `fmt` and cites nothing.
    let third = cheap_first_support::Tools::new(4);
    let v = third.go_with(&repo, "1", &["--keep-going"]);
    assert!(v["reused_of"].is_null(), "{v}");
    assert_eq!(v["result"], "FAIL", "{v}");
    assert_eq!(v["stopped_at"], serde_json::Value::Null, "{v}");
}
