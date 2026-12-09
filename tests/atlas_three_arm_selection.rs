//! Answer selection, ported from `tests/atlas_three_arm_selection_test.py`
//! (SPEC-20261210-rust-atlas-tools, card C-921): one Rust test per deleted Python method,
//! driving the ported helpers in `common::atlas_three_arm` where the deleted test imported
//! `atlas_three_arm`. Graph evidence must change answer selection, independently of the
//! fixed C10a oracle.
//!
//! RED slice: the helper bodies are stubs, so every test below fails on its first helper
//! call; the green slice fills the bodies and turns them green.
mod common;

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;

use common::atlas_three_arm::{self, RunInputs};

/// `{"id": "file:<path>"}` — the deleted module's `node` helper.
fn node(path: &str) -> Value {
    json!({"id": format!("file:{path}")})
}

/// An `imports` edge with or without its evidence refs — the deleted module's `edge`
/// helper.
fn edge(name: &str, source: &str, target: &str, evidence: bool) -> Value {
    let evidence_refs = if evidence {
        json!([format!("file:{source}#L1@sha256:synthetic")])
    } else {
        json!([])
    };
    json!({
        "edge_id": name,
        "source_id": format!("file:{source}"),
        "target_id": format!("file:{target}"),
        "kind": "imports",
        "evidence_refs": evidence_refs,
    })
}

/// The deleted test's `setUp`: four frozen files, a Map seeded at `seed.rs`, and a Graph
/// holding every file with two evidence-carrying edges.
fn files() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("seed.rs".to_string(), b"needle seed".to_vec()),
        ("related.rs".to_string(), b"needle related".to_vec()),
        ("noise.rs".to_string(), b"other context".to_vec()),
        ("isolated.rs".to_string(), b"needle isolated".to_vec()),
    ])
}

fn map_doc() -> Value {
    json!({"nodes": [node("seed.rs")], "edges": []})
}

fn graph_doc() -> Value {
    json!({
        "nodes": [node("seed.rs"), node("related.rs"), node("noise.rs"), node("isolated.rs")],
        "edges": [
            edge("related-edge", "seed.rs", "related.rs", true),
            edge("noise-edge", "seed.rs", "noise.rs", true),
        ],
    })
}

/// Ported from the deleted `test_graph_only_relevant_file_is_an_answer_with_its_edge`.
#[test]
fn a_graph_only_relevant_file_is_an_answer_with_its_edge() {
    let selected =
        atlas_three_arm::select_answers("needle", &map_doc(), Some(&graph_doc()), &files())
            .expect("the selection runs");
    assert_eq!(selected["hits"], json!(["related.rs", "seed.rs"]));
    assert_eq!(selected["support"]["related.rs"], json!(["related-edge"]));
    assert!(
        !selected["eligible"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file.as_str() == Some("isolated.rs")),
        "an unreachable file is not an eligible answer"
    );
}

/// Ported from the deleted `test_removing_edge_or_its_evidence_changes_answers`.
#[test]
fn removing_an_edge_or_its_evidence_changes_the_answers() {
    for kind in ["remove", "no_evidence"] {
        let mut graph = graph_doc();
        let edges = graph["edges"].as_array_mut().unwrap();
        match kind {
            "remove" => {
                edges.remove(0);
            }
            _ => {
                edges[0]["evidence_refs"] = json!([]);
            }
        }
        let selected =
            atlas_three_arm::select_answers("needle", &map_doc(), Some(&graph), &files())
                .expect("the selection runs");
        assert_eq!(
            selected["hits"],
            json!(["seed.rs"]),
            "{kind}: only the seed answers"
        );
    }
}

/// Ported from the deleted `test_query_controls_relevance_without_any_ground_truth_input`.
#[test]
fn the_query_controls_relevance_without_any_ground_truth_input() {
    let selected =
        atlas_three_arm::select_answers("other", &map_doc(), Some(&graph_doc()), &files())
            .expect("the selection runs");
    assert_eq!(selected["hits"], json!(["noise.rs"]));
    assert_eq!(selected["support"]["noise.rs"], json!(["noise-edge"]));
}

/// Ported from the deleted `test_map_evidence_is_required_to_start_graph_selection`.
#[test]
fn map_evidence_is_required_to_start_graph_selection() {
    let empty_map = json!({"nodes": [], "edges": []});
    let selected =
        atlas_three_arm::select_answers("needle", &empty_map, Some(&graph_doc()), &files())
            .expect("the selection runs");
    assert_eq!(selected["hits"], json!([]), "no Map evidence, no answers");
}

/// Ported from the deleted `test_raw_context_survives_relevance_selection_unchanged`.
#[test]
fn the_raw_context_survives_relevance_selection_unchanged() {
    let graph = graph_doc();
    let before = graph.clone();
    atlas_three_arm::select_answers("needle", &map_doc(), Some(&graph), &files())
        .expect("the selection runs");
    assert_eq!(graph, before, "the raw context must not be touched");
    assert!(
        graph["nodes"]
            .as_array()
            .unwrap()
            .contains(&node("noise.rs")),
        "the raw context keeps every node"
    );
    assert_eq!(
        graph["edges"].as_array().unwrap().len(),
        2,
        "the raw context keeps every edge"
    );
}

/// Ported from the deleted `test_separate_context_document_preserves_every_node_and_edge`.
#[test]
fn a_separate_context_document_preserves_every_node_and_edge() {
    let mut documents = serde_json::Map::new();
    let graph = graph_doc();
    let reference = atlas_three_arm::context_document(&mut documents, &graph);
    assert_eq!(
        documents.get(&reference).unwrap(),
        &graph,
        "the document is kept complete"
    );
    let copy = graph.clone();
    let again = atlas_three_arm::context_document(&mut documents, &copy);
    assert_eq!(again, reference, "equal documents share one reference");
    assert_eq!(documents.len(), 1, "the same document is kept once");
}

/// Ported from the deleted `test_fourth_hop_is_context_not_an_eligible_answer`.
#[test]
fn a_fourth_hop_is_context_not_an_eligible_answer() {
    let files: BTreeMap<String, Vec<u8>> = BTreeMap::from([
        ("s.rs".to_string(), b"needle".to_vec()),
        ("a.rs".to_string(), b"a".to_vec()),
        ("b.rs".to_string(), b"b".to_vec()),
        ("c.rs".to_string(), b"c".to_vec()),
        ("d.rs".to_string(), b"needle".to_vec()),
    ]);
    let chain = [
        ("s.rs", "a.rs"),
        ("a.rs", "b.rs"),
        ("b.rs", "c.rs"),
        ("c.rs", "d.rs"),
    ];
    let graph = json!({
        "nodes": files.keys().map(|path| node(path)).collect::<Vec<Value>>(),
        "edges": chain
            .iter()
            .enumerate()
            .map(|(step, (source, target))| edge(&step.to_string(), source, target, true))
            .collect::<Vec<Value>>(),
    });
    let map = json!({"nodes": [node("s.rs")], "edges": []});
    let selected = atlas_three_arm::select_answers("needle", &map, Some(&graph), &files)
        .expect("the selection runs");
    assert_eq!(
        selected["hits"],
        json!(["s.rs"]),
        "only the first three hops can answer"
    );
    assert!(
        !selected["eligible"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file.as_str() == Some("d.rs")),
        "the fourth hop is context, not an eligible answer"
    );
}

/// Ported from the deleted `test_unknown_raw_file_is_refused_even_when_it_is_not_relevant`.
#[test]
fn an_unknown_raw_file_is_refused_even_when_it_is_not_relevant() {
    let mut graph = graph_doc();
    graph["nodes"]
        .as_array_mut()
        .unwrap()
        .push(node("outside.rs"));
    let refused = atlas_three_arm::select_answers("needle", &map_doc(), Some(&graph), &files());
    assert!(
        refused.is_err(),
        "an unknown raw file must be refused even when it is not relevant"
    );
}

/// Ported from the deleted RunnerPipelineTest
/// `test_graph_result_reaches_answers_through_the_real_runner_call_site`. The adapter
/// deliberately returns a restricted seed set; no oracle is supplied to the runner — the
/// judge is replaced through `RunInputs::judge`, not the query or selection functions.
#[test]
fn a_graph_result_reaches_answers_through_the_real_runner_call_site() {
    let files: BTreeMap<String, Vec<u8>> = BTreeMap::from([
        ("src/seed.rs".to_string(), b"needle seed".to_vec()),
        ("src/related.rs".to_string(), b"needle neighbor".to_vec()),
        ("src/noise.rs".to_string(), b"unrelated context".to_vec()),
    ]);
    let data = json!({"tasks": [{"id": "query", "kind": "retrieval", "pattern": "needle"}]});
    let committed = json!({
        "schema_version": 2,
        "tasks": [{"id": "query", "hits": ["src/seed.rs"]}],
    });
    let graph = json!({
        "nodes": [node("src/seed.rs"), node("src/related.rs"), node("src/noise.rs")],
        "edges": [
            edge("neighbor", "src/seed.rs", "src/related.rs", true),
            edge("noise", "src/seed.rs", "src/noise.rs", true),
        ],
    });
    let output_dir = tempfile::TempDir::new().unwrap();
    let output = output_dir.path().join("results");

    // The adapter replaces the binary where the deleted Python test mocked subprocess.run.
    let mut ops = |name: &str, query: &Value| -> Result<(Value, usize), String> {
        let value = match name {
            "index-build" => json!({"status": "complete"}),
            "search" => json!({
                "coverage": {"generation_id": "g", "file_source": "index_generation"},
                "results": [{"path": "src/seed.rs", "state": "fresh"}],
                "omitted": [],
            }),
            "atlas-map" => json!({
                "generation_id": "g", "state": "fresh", "omitted": [],
                "map": {"nodes": [node("src/seed.rs")], "edges": []},
            }),
            "atlas-graph" => {
                assert_eq!(
                    query["query"]["start"],
                    json!(["file:src/seed.rs"]),
                    "the seam must pass the start list through"
                );
                json!({
                    "generation_id": "g", "state": "fresh", "omitted": [],
                    "graph": graph,
                    "distance": {
                        "file:src/seed.rs": 0,
                        "file:src/related.rs": 1,
                        "file:src/noise.rs": 1,
                    },
                })
            }
            other => return Err(format!("unexpected op {other}")),
        };
        let size = serde_json::to_vec(&value).unwrap().len();
        Ok((value, size))
    };
    let identity = json!({});
    let judge = |_report: &Value| -> Result<Value, String> { Ok(json!({"passed": true})) };
    let inputs = RunInputs {
        data: &data,
        files: &files,
        identity: &identity,
        committed: &committed,
        judge: &judge,
    };
    let result = atlas_three_arm::run_with_ops(&inputs, &output, &mut ops)
        .expect("the pipeline runs through the op seam");

    let report: Value =
        serde_json::from_slice(&fs::read(output.join("Graph.json")).unwrap()).unwrap();
    let task = &report["report"]["tasks"][0];
    assert_eq!(task["hits"], json!(["src/related.rs", "src/seed.rs"]));
    assert_eq!(
        task["selection"]["support"]["src/related.rs"],
        json!(["neighbor"])
    );
    assert_eq!(
        result["arms"][2]["operation_calls"]["atlas-graph"],
        json!(1),
        "the graph arm runs the graph operation once"
    );
    let contexts: Value =
        serde_json::from_slice(&fs::read(output.join("raw-contexts.json")).unwrap()).unwrap();
    let raw = &contexts["documents"][task["raw_context"]["atlas-graph"]["document"]
        .as_str()
        .unwrap()];
    assert_eq!(raw, &graph, "the raw graph document is kept complete");
    assert!(
        raw["nodes"]
            .as_array()
            .unwrap()
            .contains(&node("src/noise.rs")),
        "the raw context keeps its unrelated node"
    );
}
