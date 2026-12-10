//! C10a corpus/baseline consistency, ported from `tests/atlas_baseline_test.py`
//! (SPEC-20261210-rust-atlas-tools, card C-921): one Rust test per deleted Python method,
//! driving the ported helper in `common::atlas_baseline` where the deleted test ran
//! `tools/atlas_baseline.py` as a child. The frozen fixtures are read from the checkout
//! and copied into temporary projects, never modified.
//!
//! RED slice: the helper bodies are stubs, so every test below fails on its first helper
//! call; the green slice fills the bodies and turns them green.
mod common;

use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use common::atlas_baseline;

/// The frozen-input helpers resolve rg from this process's PATH, and the wrapper test
/// puts its fake first — under libtest (the leader's whole-suite `cargo test`) the ten
/// tests of this target share one process, so every test holds the lock for its whole
/// body instead of racing the PATH change. Under nextest each test is its own process and
/// the lock is free.
static PROCESS_LOCK: Mutex<()> = Mutex::new(());

fn process_lock() -> MutexGuard<'static, ()> {
    PROCESS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The checkout the helpers read their committed fixtures from.
fn manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The atlas fixture folder of `root`.
fn fixtures(root: &Path) -> PathBuf {
    root.join("tests/fixtures/atlas")
}

/// A throwaway project: the atlas fixtures copied to `tests/fixtures/atlas/` under a
/// temporary root, the way the deleted Python test's `project()` context copied the tool
/// with them. The helper functions take this root where the deleted tool used its
/// module-level `ROOT`.
fn project() -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().unwrap();
    let from = fixtures(&manifest());
    let to = fixtures(dir.path());
    fs::create_dir_all(&to).unwrap();
    for entry in fs::read_dir(&from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
    dir
}

/// The deleted test's check mode through the helpers: load, build, then compare against
/// the committed baseline of `root`.
fn check_root(root: &Path) -> Result<(), String> {
    let (data, files, identity) = atlas_baseline::load_inputs(root)?;
    let fresh = atlas_baseline::build(&data, &files, &identity)?;
    let committed = atlas_baseline::baseline(root)?;
    atlas_baseline::check(&fresh, &committed)
}

/// The deleted test's `--build` mode through the helpers: load, build, rewrite the
/// committed baseline of `root`.
fn build_root(root: &Path) -> Result<(), String> {
    let (data, files, identity) = atlas_baseline::load_inputs(root)?;
    let fresh = atlas_baseline::build(&data, &files, &identity)?;
    atlas_baseline::write_baseline(root, &fresh)
}

/// The `{id, hits}` candidate report the deleted test built from a committed artifact.
fn candidate_of(artifact: &Value) -> Value {
    json!({
        "schema_version": artifact["schema_version"],
        "corpus_sha256": artifact["corpus_sha256"],
        "source_snapshot_sha256": artifact["source_snapshot_sha256"],
        "tasks": artifact["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| json!({"id": row["id"], "hits": row["hits"]}))
            .collect::<Vec<Value>>(),
    })
}

/// The task row named `id` in the candidate report's task list.
fn row_mut<'a>(tasks: &'a mut [Value], id: &str) -> &'a mut Value {
    tasks
        .iter_mut()
        .find(|row| row["id"] == json!(id))
        .unwrap_or_else(|| panic!("candidate has no {id} row"))
}

/// `text` inside single quotes, for the wrapper script's shell.
#[cfg_attr(windows, allow(dead_code))] // the POSIX wrapper spells it; the .bat shim quotes inline
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Ported from the deleted `test_committed_baseline_matches_a_fresh_run`; the REQ-9 write
/// seam lives here: `MOAI_ATLAS_BASELINE_WRITE=1` rewrites the committed baseline instead
/// of checking it (the house golden seam, `tests/card/card_land_boundary_cli.rs:804`).
#[test]
fn the_committed_baseline_matches_a_fresh_build() {
    let _held = process_lock();
    let root = manifest();
    if std::env::var_os("MOAI_ATLAS_BASELINE_WRITE").is_some_and(|v| v == "1") {
        build_root(&root).expect("rewrite the committed baseline");
        return;
    }
    check_root(&root).expect("the committed baseline matches a fresh build");
}

/// Ported from the deleted
/// `test_live_source_add_modify_delete_cannot_change_frozen_measurements`.
#[test]
fn a_live_source_add_modify_delete_cannot_change_the_frozen_measurements() {
    let _held = process_lock();
    let root = project();
    build_root(root.path()).expect("initial build");
    let baseline_path = fixtures(root.path()).join("baseline.json");
    let original = fs::read(&baseline_path).unwrap();
    let artifact = atlas_baseline::baseline(root.path()).expect("read the built artifact back");
    let missed = artifact["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == json!("T-033"))
        .expect("the baseline holds T-033");
    assert_eq!(
        missed["precision"],
        json!(0.0),
        "T-033 must stay fully missed"
    );
    assert_eq!(missed["recall"], json!(0.0), "T-033 must stay fully missed");

    let live = root.path().join("src/lib.rs");
    fs::create_dir_all(live.parent().unwrap()).unwrap();
    let corpus: Value =
        serde_json::from_slice(&fs::read(fixtures(root.path()).join("corpus.json")).unwrap())
            .unwrap();
    let patterns = corpus["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|task| task["kind"] != json!("freshness"))
        .filter_map(|task| task["pattern"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for (operation, content) in [
        ("add", Some(patterns.as_str())),
        ("modify", Some("unrelated replacement")),
        ("delete", None),
    ] {
        match content {
            Some(text) => fs::write(&live, text).unwrap(),
            None => fs::remove_file(&live).unwrap(),
        }
        for arguments in [None, Some("build")] {
            let outcome = match arguments {
                None => check_root(root.path()),
                Some(_) => build_root(root.path()),
            };
            outcome.unwrap_or_else(|error| panic!("{operation}/{arguments:?}: {error}"));
            assert_eq!(
                fs::read(&baseline_path).unwrap(),
                original,
                "{operation}/{arguments:?}: the frozen baseline bytes changed"
            );
        }
    }
}

/// Ported from the deleted
/// `test_ground_truth_outside_snapshot_is_invalid_even_if_live_file_exists`.
#[test]
fn ground_truth_outside_the_snapshot_is_refused_even_when_the_live_file_exists() {
    let _held = process_lock();
    let root = project();
    let fixtures_dir = fixtures(root.path());
    let baseline_path = fixtures_dir.join("baseline.json");
    let original = fs::read(&baseline_path).unwrap();
    let mut corpus: Value =
        serde_json::from_slice(&fs::read(fixtures_dir.join("corpus.json")).unwrap()).unwrap();
    corpus["tasks"][0]["ground_truth"]["files"] = json!(["src/not_in_snapshot.rs"]);
    let live = root.path().join("src/not_in_snapshot.rs");
    fs::create_dir_all(live.parent().unwrap()).unwrap();
    fs::write(&live, corpus["tasks"][0]["pattern"].as_str().unwrap()).unwrap();
    fs::write(
        fixtures_dir.join("corpus.json"),
        serde_json::to_vec(&corpus).unwrap(),
    )
    .unwrap();
    let outcome = atlas_baseline::load_inputs(root.path());
    assert!(
        outcome.is_err(),
        "ground truth outside the snapshot must be refused even when the live file exists"
    );
    assert_eq!(
        fs::read(&baseline_path).unwrap(),
        original,
        "the baseline was touched"
    );
}

/// Ported from the deleted
/// `test_build_rejects_twenty_nine_but_accepts_exactly_thirty_real_tasks`.
#[test]
fn twenty_nine_tasks_are_refused_but_exactly_thirty_are_accepted() {
    let _held = process_lock();
    let root = project();
    let fixtures_dir = fixtures(root.path());
    let baseline_path = fixtures_dir.join("baseline.json");
    let original = fs::read(&baseline_path).unwrap();
    let mut corpus: Value =
        serde_json::from_slice(&fs::read(fixtures_dir.join("corpus.json")).unwrap()).unwrap();
    let all_tasks = corpus["tasks"].as_array().unwrap().clone();
    let mut tasks: Vec<Value> = ["retrieval", "graph", "freshness"]
        .iter()
        .map(|kind| {
            all_tasks
                .iter()
                .find(|task| task["kind"] == json!(kind))
                .unwrap_or_else(|| panic!("the corpus holds a {kind} task"))
                .clone()
        })
        .collect();
    let selected: BTreeSet<String> = tasks
        .iter()
        .filter_map(|task| task["id"].as_str())
        .map(String::from)
        .collect();
    for task in &all_tasks {
        if tasks.len() == 30 {
            break;
        }
        match task["id"].as_str() {
            Some(id) if !selected.contains(id) => tasks.push(task.clone()),
            _ => {}
        }
    }
    assert_eq!(tasks.len(), 30, "one of each kind plus twenty-seven others");

    corpus["tasks"] = Value::Array(tasks[1..].to_vec());
    fs::write(
        fixtures_dir.join("corpus.json"),
        serde_json::to_vec(&corpus).unwrap(),
    )
    .unwrap();
    let refused = atlas_baseline::load_inputs(root.path());
    assert!(refused.is_err(), "twenty-nine tasks must be refused");
    assert_eq!(
        fs::read(&baseline_path).unwrap(),
        original,
        "the baseline was touched"
    );

    corpus["tasks"] = Value::Array(tasks);
    fs::write(
        fixtures_dir.join("corpus.json"),
        serde_json::to_vec(&corpus).unwrap(),
    )
    .unwrap();
    build_root(root.path()).expect("exactly thirty tasks are accepted");
    check_root(root.path()).expect("the check passes after the acceptance");
}

/// Ported from the deleted
/// `test_changed_floor_or_reported_minimum_is_not_a_consistent_baseline`.
#[test]
fn a_changed_floor_or_reported_minimum_is_not_a_consistent_baseline() {
    let _held = process_lock();
    let root = project();
    let baseline_path = fixtures(root.path()).join("baseline.json");
    let artifact = atlas_baseline::baseline(root.path()).expect("the committed baseline");
    for (group, key, delta) in [
        ("thresholds", "retrieval_precision_mean", -0.0001),
        ("thresholds", "retrieval_precision_mean", 0.0001),
        ("diagnostics", "retrieval_precision_min", 0.0001),
    ] {
        let mut changed = artifact.clone();
        changed[group][key] = json!(changed[group][key].as_f64().unwrap() + delta);
        fs::write(&baseline_path, serde_json::to_vec(&changed).unwrap()).unwrap();
        let before = fs::read(&baseline_path).unwrap();
        let refused = check_root(root.path());
        assert!(
            refused.is_err(),
            "{group}.{key}{delta:+}: a changed value is not a consistent baseline"
        );
        assert_eq!(
            fs::read(&baseline_path).unwrap(),
            before,
            "{group}.{key}{delta:+}: the refused check touched the file"
        );
    }
}

/// Ported from the deleted
/// `test_judge_accepts_equality_and_rejects_each_binding_metric_regression`.
#[test]
fn the_judge_accepts_equality_and_refuses_each_binding_metric_regression() {
    let _held = process_lock();
    let root = project();
    let (data, files, _identity) =
        atlas_baseline::load_inputs(root.path()).expect("the frozen inputs");
    let committed = atlas_baseline::baseline(root.path()).expect("the committed baseline");
    let accepted = atlas_baseline::judge(&candidate_of(&committed), &data, &files, &committed)
        .expect("the honest candidate is judged");
    assert_eq!(
        accepted["passed"],
        json!(true),
        "the honest candidate passes"
    );
    assert_eq!(
        accepted["metrics"], committed["thresholds"],
        "equality scores exactly the pinned floors"
    );
    for metric in [
        "retrieval_precision_mean",
        "retrieval_recall_mean",
        "graph_relation_file_coverage_mean",
    ] {
        let mut candidate = candidate_of(&committed);
        let tasks = candidate["tasks"].as_array_mut().unwrap();
        match metric {
            "retrieval_precision_mean" => {
                row_mut(tasks, "T-001")["hits"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("src/ontology.rs"));
            }
            "retrieval_recall_mean" => {
                row_mut(tasks, "T-001")["hits"]
                    .as_array_mut()
                    .unwrap()
                    .pop();
            }
            _ => {
                let hits = row_mut(tasks, "G-001")["hits"].as_array_mut().unwrap();
                let at = hits
                    .iter()
                    .position(|hit| hit.as_str() == Some("src/archive.rs"))
                    .expect("G-001 hits src/archive.rs");
                hits.remove(at);
            }
        }
        let judged = atlas_baseline::judge(&candidate, &data, &files, &committed)
            .unwrap_or_else(|error| panic!("{metric}: the judge refused to run: {error}"));
        assert_eq!(judged["passed"], json!(false), "{metric}");
        assert_eq!(judged["failed_metrics"], json!([metric]), "{metric}");
        assert!(
            judged["metrics"][metric].as_f64().unwrap()
                < judged["thresholds"][metric].as_f64().unwrap(),
            "{metric}: the regressed metric must sit below its floor"
        );
    }
}

/// Ported from the deleted `test_judge_rejects_omitted_hard_tasks_and_duplicate_rows`.
#[test]
fn the_judge_refuses_omitted_hard_tasks_and_duplicate_rows() {
    let _held = process_lock();
    let root = project();
    let (data, files, _identity) =
        atlas_baseline::load_inputs(root.path()).expect("the frozen inputs");
    let committed = atlas_baseline::baseline(root.path()).expect("the committed baseline");
    let accepted = atlas_baseline::judge(&candidate_of(&committed), &data, &files, &committed)
        .expect("the honest candidate is judged");
    assert_eq!(
        accepted["passed"],
        json!(true),
        "the honest candidate passes"
    );
    for defect in ["omitted-hard-tasks", "duplicate-row"] {
        let mut candidate = candidate_of(&committed);
        match defect {
            "omitted-hard-tasks" => {
                candidate["tasks"].as_array_mut().unwrap().retain(|row| {
                    !["T-007", "T-032", "T-033"].contains(&row["id"].as_str().unwrap())
                });
            }
            _ => {
                let first = candidate["tasks"][0].clone();
                candidate["tasks"].as_array_mut().unwrap().push(first);
            }
        }
        let refused = atlas_baseline::judge(&candidate, &data, &files, &committed);
        assert!(refused.is_err(), "{defect}: the judge must refuse");
    }
}

/// Ported from the deleted
/// `test_mean_floors_allow_compensating_improvement_not_per_task_floors`.
#[test]
fn mean_floors_allow_compensating_improvement_not_per_task_floors() {
    let _held = process_lock();
    let root = project();
    let (data, files, _identity) =
        atlas_baseline::load_inputs(root.path()).expect("the frozen inputs");
    let committed = atlas_baseline::baseline(root.path()).expect("the committed baseline");
    let mut candidate = candidate_of(&committed);
    for row in candidate["tasks"].as_array_mut().unwrap() {
        match row["id"].as_str().unwrap() {
            "T-001" => row["hits"]
                .as_array_mut()
                .unwrap()
                .push(json!("src/ontology.rs")),
            "T-007" => row["hits"] = json!(["src/contract.rs"]),
            _ => {}
        }
    }
    let judged = atlas_baseline::judge(&candidate, &data, &files, &committed)
        .expect("the compensating candidate is judged");
    assert_eq!(
        judged["passed"],
        json!(true),
        "mean floors allow compensating improvement"
    );
    assert!(
        judged["metrics"]["retrieval_precision_mean"]
            .as_f64()
            .unwrap()
            > judged["thresholds"]["retrieval_precision_mean"]
                .as_f64()
                .unwrap(),
        "the compensated precision mean must sit above its floor"
    );
}

/// Ported from the deleted `test_frozen_snapshot_digest_is_checked_before_baseline_write`.
#[test]
fn a_tampered_snapshot_digest_refuses_the_build_before_any_baseline_write() {
    let _held = process_lock();
    let root = project();
    let fixtures_dir = fixtures(root.path());
    let baseline_path = fixtures_dir.join("baseline.json");
    let original = fs::read(&baseline_path).unwrap();
    let snapshot = fixtures_dir.join("source_snapshot.json");
    let mut bytes = fs::read(&snapshot).unwrap();
    bytes.push(b'\n');
    fs::write(&snapshot, &bytes).unwrap();
    let refused = atlas_baseline::load_inputs(root.path());
    assert!(
        refused.is_err(),
        "a tampered snapshot digest must refuse the build"
    );
    assert_eq!(
        fs::read(&baseline_path).unwrap(),
        original,
        "the baseline was written"
    );
}

/// Ported from the deleted
/// `test_partial_search_error_fails_check_and_build_without_writing_baseline`: a PATH rg
/// wrapper that passes `--version` through and fails every search with exit 2 must fail
/// the check and the build with its diagnostic and write no baseline — the C-910 rule
/// that the PATH wrapper is the one that runs. The deleted driver replayed the real rg's
/// output before its diagnostic; the refusal reads only the exit code and the stderr, so
/// the wrapper here prints the diagnostic directly.
#[test]
fn a_search_error_from_the_path_wrapper_fails_check_and_build_without_writing() {
    let _held = process_lock();
    // rg must be present: the deleted test asserted it rather than skipping.
    let real_rg = atlas_baseline::rg_command();
    assert!(
        !real_rg.is_empty(),
        "rg is required; missing rg must not skip this test"
    );
    let root = project();
    build_root(root.path()).expect("initial build with the real rg");
    let baseline_path = fixtures(root.path()).join("baseline.json");
    let original = fs::read(&baseline_path).unwrap();

    let fake_bin = root.path().join("bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let diagnostic = "fixture source could not be read";
    #[cfg(unix)]
    {
        // An extensionless shebang wrapper: the `shutil.which` scan finds it by its mode
        // bits and it must be the rg that runs (card C-910).
        let script = format!(
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  exec {} \"$@\"\nfi\nprintf '%s\\n' {} >&2\nexit 2\n",
            quoted(&real_rg),
            quoted(diagnostic),
        );
        common::write_executable(&fake_bin.join("rg"), &script);
    }
    #[cfg(windows)]
    {
        // Windows CreateProcess never runs an extensionless shebang wrapper; the .bat
        // shim forwards to the same behavior (card C-910).
        let shim = format!(
            "@echo off\r\nif \"%~1\"==\"--version\" (\r\n  \"{}\" %*\r\n  exit /b %errorlevel%\r\n)\r\necho {} 1>&2\r\nexit /b 2\r\n",
            real_rg, diagnostic,
        );
        fs::write(fake_bin.join("rg.bat"), shim).unwrap();
    }

    let separator = if cfg!(windows) { ";" } else { ":" };
    let previous = std::env::var("PATH").unwrap_or_default();
    std::env::set_var(
        "PATH",
        format!("{}{}{}", fake_bin.display(), separator, previous),
    );
    for arguments in [None, Some("build")] {
        let outcome = match arguments {
            None => check_root(root.path()),
            Some(_) => build_root(root.path()),
        };
        let error = outcome.expect_err(&format!("{arguments:?}: the failing wrapper must refuse"));
        assert!(error.contains(diagnostic), "{arguments:?}: {error}");
        assert_eq!(
            fs::read(&baseline_path).unwrap(),
            original,
            "{arguments:?}: the baseline was written despite the search error"
        );
    }
    std::env::set_var("PATH", previous);
}
