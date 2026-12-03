//! C10b executes all 42 scored tasks through three cumulative paths.
mod common;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn frozen_corpus_three_arm_results_are_scored_and_each_stage_runs() {
    let out = tempfile::TempDir::new().unwrap();
    let run = Command::new("python3")
        .arg("-I")
        // -I ignores every PYTHON* variable, so -B is what keeps the bytecode away
        // (C-706): the imported tools modules sit in this worktree.
        .arg("-B")
        // -I excludes the script directory; runpy adds only our checked-in tools.
        .arg("-c")
        .arg("import runpy,sys; sys.path.insert(0,sys.argv.pop(1)); runpy.run_module('atlas_three_arm',run_name='__main__')")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tools"))
        .arg("--binary")
        .arg(crate::common::MOAI_BIN)
        .arg("--output-dir")
        .arg(out.path())
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let summary: Value =
        serde_json::from_slice(&fs::read(out.path().join("summary.json")).unwrap()).unwrap();
    let arms = summary["arms"].as_array().unwrap();
    assert_eq!(summary["selection_policy"], "literal-evidence-v1");
    assert_eq!(arms.len(), 3);
    for (i, name) in ["rg", "+Map", "+Graph"].iter().enumerate() {
        let arm = &arms[i];
        assert_eq!(arm["arm"], *name);
        assert_eq!(arm["tasks"], 42);
        assert_eq!(arm["passed"], true);
        assert_eq!(arm["operation_calls"]["search"], 42);
        if i >= 1 {
            assert_eq!(arm["operation_calls"]["atlas-map"], 41);
        }
        if i == 2 {
            assert_eq!(arm["operation_calls"]["atlas-graph"], 41);
        }
        assert_eq!(arm["tool_calls"], 42 + 41 * i);
        assert!(arm["response_bytes"].as_u64().unwrap() > 0);
        assert_eq!(arm["snapshot_stale_ratio"], 0.0);
    }
    let contexts: Value =
        serde_json::from_slice(&fs::read(out.path().join("raw-contexts.json")).unwrap()).unwrap();
    assert_eq!(contexts["generation_id"], summary["generation_id"]);
    let graph: Value =
        serde_json::from_slice(&fs::read(out.path().join("Graph.json")).unwrap()).unwrap();
    let mut raw_files = 0;
    let mut raw_edges = 0;
    let mut map_edges = 0;
    let mut code_edges = 0;
    let mut expanded_tasks = 0;
    for task in graph["report"]["tasks"].as_array().unwrap() {
        let raw = &task["raw_context"]["atlas-graph"];
        if raw.is_null() {
            assert!(task["hits"].as_array().unwrap().is_empty());
            continue;
        }
        let doc = &contexts["documents"][raw["document"].as_str().unwrap()];
        let map_ref = task["raw_context"]["atlas-map"]["document"]
            .as_str()
            .unwrap();
        map_edges += contexts["documents"][map_ref]["edges"]
            .as_array()
            .unwrap()
            .len();
        let nodes = doc["nodes"].as_array().unwrap();
        let edges = doc["edges"].as_array().unwrap();
        let file_count = nodes
            .iter()
            .filter(|n| n["id"].as_str().unwrap().starts_with("file:"))
            .count();
        assert_eq!(file_count, raw["files"].as_array().unwrap().len());
        assert_eq!(nodes.len(), raw["distance"].as_object().unwrap().len());
        raw_files += file_count;
        raw_edges += edges.len();
        code_edges += edges
            .iter()
            .filter(|e| matches!(e["kind"].as_str(), Some("imports" | "calls")))
            .count();
        if file_count > task["hits"].as_array().unwrap().len() {
            expanded_tasks += 1;
        }
        assert_eq!(task["selection"]["policy"], "literal-evidence-v1");
        for answer in task["hits"].as_array().unwrap() {
            assert!(task["selection"]["support"]
                .get(answer.as_str().unwrap())
                .is_some());
        }
    }
    assert_eq!(
        raw_files,
        arms[2]["raw_file_citations"].as_u64().unwrap() as usize
    );
    // Raw graph context is retained even when its unrelated files are not answers.
    assert!(raw_files > arms[2]["citations"].as_u64().unwrap() as usize);
    assert_eq!(
        raw_edges + map_edges,
        arms[2]["view_edges_returned"].as_u64().unwrap() as usize
    );
    assert!(raw_edges > 0 && code_edges > 0 && expanded_tasks > 0);
}

#[test]
fn graph_evidence_changes_selection_not_only_invocation_counts() {
    let run = Command::new("python3")
        .arg("-I")
        .arg("-B")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/atlas_three_arm_selection_test.py"))
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

/// C-706 criterion 1: the python grandchildren the suite's test step spawns leave no
/// `__pycache__` in the checked worktree. `-I` (isolated mode) ignores every `PYTHON*`
/// environment variable, so the `PYTHONDONTWRITEBYTECODE=1` the step children carry never
/// reaches them: every `python3` spawn in the suite files carries `-B` (a text pin), and
/// an isolated-mode import of the worktree's own `tools/` modules writes no bytecode.
#[test]
fn the_suite_python_spawns_leave_no_pycache_in_the_worktree() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["tests/atlas_three_arm.rs", "tests/search_atlas.rs"] {
        let text = fs::read_to_string(manifest.join(file)).unwrap();
        let needle = "Command::new(\"python3\")";
        let mut from = 0;
        while let Some(found) = text[from..].find(needle) {
            let at = from + found;
            let window_end = (at + needle.len() + 200).min(text.len());
            assert!(
                text[at..window_end].contains(".arg(\"-B\")"),
                "{file}: a python3 spawn without -B at byte {at} — isolated mode ignores \
                 PYTHONDONTWRITEBYTECODE, so only -B stops the bytecode"
            );
            from = at + needle.len();
        }
    }
    // The same import the suite makes, in the suite's own form: the imported modules sit
    // in this worktree's tools folder, so a cache would land exactly where a check run's
    // leftovers block the worktree cleanup.
    let tools = manifest.join("tools");
    let cache = tools.join("__pycache__");
    let _ = fs::remove_dir_all(&cache);
    let run = Command::new("python3")
        .arg("-I")
        .arg("-B")
        .arg("-c")
        .arg("import sys; sys.path.insert(0, sys.argv.pop(1)); import atlas_baseline")
        .arg(&tools)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        !cache.exists(),
        "the python import wrote {} — a check run would leave it in the worktree",
        cache.display()
    );
}
