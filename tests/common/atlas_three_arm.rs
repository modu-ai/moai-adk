//! The C10b three-arm helper, ported from `tools/atlas_three_arm.py`
//! (SPEC-20261210-rust-atlas-tools, card C-921): the three cumulative arms (rg, +Map,
//! +Graph) over the frozen scored tasks, the `literal-evidence-v1` answer selection and
//! the per-arm judge, writing the same artifact files.
//!
//! RED slice: only the signatures are the port — the green slice fills every body, and
//! each one panics here. `let _ = (…)` holds the parameter names until then.
//!
//! The deleted Python test mocked `load_inputs`/`baseline`/`build`/`check`/`judge` around
//! `run`; the Rust port takes those values through [`RunInputs`] instead — `run` fills
//! them from the committed fixtures, the pipeline test passes synthetic ones and replaces
//! the judge through `RunInputs::judge`, because no oracle may enter the runner.

use serde_json::Value;
use std::path::Path;

use super::atlas_baseline::Files;

/// The frozen-input values an arm run needs: the corpus, the validated files, the
/// identity and the committed baseline, plus the per-arm judge — the real
/// `atlas_baseline::judge` through a closure, or a synthetic verdict where the deleted
/// Python test mocked it.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub struct RunInputs<'a> {
    pub data: &'a Value,
    pub files: &'a Files,
    pub identity: &'a Value,
    pub committed: &'a Value,
    pub judge: &'a (dyn Fn(&Value) -> Result<Value, String> + 'a),
}

/// Selects literal-relevant answer files from operation evidence, never an oracle — the
/// deleted `select_answers`: the Map seeds start the support, the graph walk follows
/// evidence-carrying edges three hops, and a candidate answers only when its bytes
/// contain the literal pattern. Refuses an empty pattern, a Map or Graph context that
/// escapes the frozen source, a graph that omits a Map start node, or an edge without
/// both endpoints.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn select_answers(
    pattern: &str,
    map_doc: &Value,
    graph_doc: Option<&Value>,
    files: &Files,
) -> Result<Value, String> {
    let _ = (pattern, map_doc, graph_doc, files);
    unimplemented!("ported in the green slice")
}

/// Keeps complete raw documents once, keyed by their canonical-JSON sha256 — the deleted
/// `context_document` (sorted keys, compact separators, no ASCII escaping); task rows
/// retain the reference and the distances instead of a copy.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn context_document(
    documents: &mut serde_json::Map<String, Value>,
    document: &Value,
) -> String {
    let _ = (documents, document);
    unimplemented!("ported in the green slice")
}

/// Runs the three arms against `binary` — the deleted `run`: loads the frozen inputs,
/// verifies the committed baseline, materializes the snapshot into a temporary git
/// project, and drives the arms with a real op runner that spawns
/// `<binary> <op> <project_root>` and feeds it `{"protocol_version": 1, …query}`.
#[allow(dead_code)] // no test target calls it until the harness rewiring lands
pub fn run(binary: &Path, output: &Path) -> Result<Value, String> {
    let _ = (binary, output);
    unimplemented!("ported in the green slice")
}

/// One operation of an arm run: the op name and its query, answered with the result value
/// and the response byte size — the seam the pipeline test drives with a synthetic
/// adapter where the deleted Python test mocked `subprocess.run`.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub type OpRunner<'a> = &'a mut (dyn FnMut(&str, &Value) -> Result<(Value, usize), String> + 'a);

/// The arm loop over an injected op runner: `ops(name, query)` answers one operation with
/// its result value and the response byte size — the seam the pipeline test drives with a
/// synthetic adapter where the deleted Python test mocked `subprocess.run`. Writes the
/// per-arm `rg.json`/`Map.json`/`Graph.json` reports, `raw-contexts.json` and
/// `summary.json` under `output`.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn run_with_ops(
    inputs: &RunInputs<'_>,
    output: &Path,
    ops: OpRunner<'_>,
) -> Result<Value, String> {
    let _ = (inputs, output, ops);
    unimplemented!("ported in the green slice")
}
