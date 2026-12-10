//! The C10b three-arm helper, ported from `tools/atlas_three_arm.py`
//! (SPEC-20261210-rust-atlas-tools, card C-921): the three cumulative arms (rg, +Map,
//! +Graph) over the frozen scored tasks, the `literal-evidence-v1` answer selection and
//! the per-arm judge, writing the same artifact files.
//!
//! The deleted Python test mocked `load_inputs`/`baseline`/`build`/`check`/`judge` around
//! `run`; the Rust port takes those values through [`RunInputs`] instead — `run` fills
//! them from the committed fixtures, the pipeline test passes synthetic ones and replaces
//! the judge through `RunInputs::judge`, because no oracle may enter the runner.

use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::atlas_baseline::{canonical_json_bytes, dump_json, hex_sha256, Files};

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

/// Python truthiness of an optional JSON value — the deleted tool's `if not value`
/// checks: null, false, zero, the empty string and the empty containers are false.
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn json_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|value| value != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
    }
}

/// Whether `haystack` contains the byte pattern — Python's `needle in files[p]`.
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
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
    if pattern.is_empty() {
        return Err("answer selection requires a nonempty literal query".to_string());
    }
    let seeds: BTreeSet<&str> = map_doc["nodes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(|node| node["id"].as_str())
        .filter_map(|id| id.strip_prefix("file:"))
        .collect();
    if !seeds.iter().all(|seed| files.contains_key(*seed)) {
        return Err("Map context escaped the frozen source".to_string());
    }
    // support is keyed "file:<path>" like the deleted tool; BTreeMap keeps the walk's
    // sorted-frontier iteration, which fixes which support path claims a node first.
    let mut support: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for seed in &seeds {
        support.insert(format!("file:{seed}"), Vec::new());
    }
    if let Some(graph) = graph_doc {
        let ids: BTreeSet<String> = graph["nodes"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|node| node["id"].as_str().map(String::from))
            .collect();
        let raw_files: BTreeSet<&str> = ids
            .iter()
            .filter_map(|id| id.strip_prefix("file:"))
            .collect();
        if !raw_files.iter().all(|file| files.contains_key(*file)) {
            return Err("Graph context escaped the frozen source".to_string());
        }
        if !support.keys().all(|start| ids.contains(start)) {
            return Err("Graph context omitted a Map start node".to_string());
        }
        let mut incident: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        let mut edges: Vec<&Value> = graph["edges"]
            .as_array()
            .map(|edges| edges.iter().collect())
            .unwrap_or_default();
        edges.sort_by(|a, b| {
            a["edge_id"]
                .as_str()
                .unwrap_or("")
                .cmp(&b["edge_id"].as_str().unwrap_or(""))
        });
        for edge in edges {
            // A returned node alone is not evidence of a connection to the query.
            if !json_truthy(edge.get("evidence_refs")) {
                continue;
            }
            let (source_id, target_id) =
                match (edge["source_id"].as_str(), edge["target_id"].as_str()) {
                    (Some(source), Some(target)) => (source, target),
                    _ => return Err("Graph edge omitted an endpoint".to_string()),
                };
            if !ids.contains(source_id) || !ids.contains(target_id) {
                return Err("Graph edge omitted an endpoint".to_string());
            }
            let edge_id = edge["edge_id"].as_str().unwrap_or("");
            incident
                .entry(source_id.to_string())
                .or_default()
                .push((target_id.to_string(), edge_id.to_string()));
            incident
                .entry(target_id.to_string())
                .or_default()
                .push((source_id.to_string(), edge_id.to_string()));
        }
        let mut frontier: BTreeSet<String> = support.keys().cloned().collect();
        for _ in 0..3 {
            let mut following: BTreeSet<String> = BTreeSet::new();
            for start in &frontier {
                for (end, edge_id) in incident.get(start).into_iter().flatten() {
                    if !support.contains_key(end) {
                        let mut path = support.get(start).cloned().unwrap_or_default();
                        path.push(edge_id.clone());
                        support.insert(end.clone(), path);
                        following.insert(end.clone());
                    }
                }
            }
            frontier = following;
        }
    }
    // BTreeMap keys iterate sorted, so the candidates and the hits below come out sorted
    // like the deleted tool's sorted() calls.
    let candidates: Vec<&str> = support
        .keys()
        .filter_map(|node| node.strip_prefix("file:"))
        .collect();
    let mut hits = Vec::new();
    for candidate in &candidates {
        if let Some(content) = files.get(*candidate) {
            if contains_bytes(content, pattern.as_bytes()) {
                hits.push(*candidate);
            }
        }
    }
    let mut support_map = Map::new();
    for hit in &hits {
        support_map.insert(
            (*hit).to_string(),
            json!(support
                .get(&format!("file:{hit}"))
                .cloned()
                .unwrap_or_default()),
        );
    }
    Ok(json!({
        "policy": "literal-evidence-v1",
        "hits": hits,
        "eligible": candidates,
        "support": Value::Object(support_map),
    }))
}

/// Keeps complete raw documents once, keyed by their canonical-JSON sha256 — the deleted
/// `context_document` (sorted keys, compact separators, no ASCII escaping); task rows
/// retain the reference and the distances instead of a copy.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn context_document(documents: &mut Map<String, Value>, document: &Value) -> String {
    let reference = format!("sha256:{}", hex_sha256(&canonical_json_bytes(document)));
    documents
        .entry(reference.clone())
        .or_insert_with(|| document.clone());
    reference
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
// @cc:proves — the rg arm pins its rows against the committed baseline ("lexical arm
// differs from pinned rg baseline"), so the C10a oracle stays one-way.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn run_with_ops(
    inputs: &RunInputs<'_>,
    output: &Path,
    ops: OpRunner<'_>,
) -> Result<Value, String> {
    fs::create_dir_all(output).map_err(|error| error.to_string())?;
    let (built, _built_bytes) = ops("index-build", &json!({}))?;
    if built.get("status").and_then(Value::as_str) != Some("complete") {
        return Err("frozen snapshot index build incomplete".to_string());
    }
    let scored: Vec<&Value> = inputs.data["tasks"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|task| task["kind"].as_str() != Some("freshness"))
        .collect();
    let arm_specs: [(&str, &[&str]); 3] = [
        ("rg", &["search"]),
        ("+Map", &["search", "atlas-map"]),
        ("+Graph", &["search", "atlas-map", "atlas-graph"]),
    ];
    let mut generation: Option<Value> = None;
    let mut documents: Map<String, Value> = Map::new();
    let mut arms: Vec<Value> = Vec::new();
    for (arm, operations) in arm_specs {
        let mut rows: Vec<Value> = Vec::new();
        let mut counts: Map<String, Value> = operations
            .iter()
            .map(|name| ((*name).to_string(), json!(0)))
            .collect();
        let mut state_counts: Map<String, Value> = Map::new();
        let mut empty_seed_skips = 0u64;
        let mut edge_count = 0u64;
        let mut total_bytes = 0usize;
        for task in &scored {
            let task_id = task["id"].as_str().unwrap_or("");
            let pattern = task["pattern"].as_str().unwrap_or("");
            let mut hits: BTreeSet<String> = BTreeSet::new();
            let mut task_bytes = 0usize;
            let mut contexts = Map::new();
            let mut mapped = json!({"nodes": [], "edges": []});
            let mut selection: Option<Value> = None;
            for &name in operations {
                let query = if name == "search" {
                    json!({
                        "query": {"literals": [task["pattern"]]},
                        "limits": {"max_files": 2000, "max_spans_per_file": 1000},
                    })
                } else {
                    // Empty paths means ALL files in atlas-map: never accidentally
                    // turn a zero-hit lexical task into an oracle-free full scan.
                    if hits.is_empty() {
                        empty_seed_skips += 1;
                        continue;
                    }
                    if hits.len() > 64 {
                        return Err("seed cap exceeded; do not silently truncate".to_string());
                    }
                    let sorted_hits: Vec<&String> = hits.iter().collect();
                    if name == "atlas-map" {
                        json!({"query": {"paths": sorted_hits}, "limits": {"max_files": 2000}})
                    } else {
                        let starts: Vec<String> = sorted_hits
                            .iter()
                            .map(|path| format!("file:{path}"))
                            .collect();
                        json!({
                            "query": {"start": starts},
                            "limits": {"max_hops": 3, "max_edges": 5000},
                        })
                    }
                };
                let (value, size) = ops(name, &query)?;
                if let Some(count) = counts.get_mut(name) {
                    *count = json!(count.as_u64().unwrap_or(0) + 1);
                }
                task_bytes += size;
                if value.get("omitted") != Some(&json!([])) {
                    return Err(format!("{arm}/{task_id}/{name}: omitted results"));
                }
                let generation_id = if name == "search" {
                    value
                        .get("coverage")
                        .and_then(|coverage| coverage.get("generation_id"))
                } else {
                    value.get("generation_id")
                };
                let generation_id = match generation_id {
                    Some(id) if json_truthy(Some(id)) => id.clone(),
                    _ => return Err("missing generation identity".to_string()),
                };
                match &generation {
                    None => generation = Some(generation_id.clone()),
                    Some(current) if *current == generation_id => {}
                    Some(_) => return Err("arms observed different generations".to_string()),
                }
                if name == "search" {
                    if value
                        .get("coverage")
                        .and_then(|coverage| coverage.get("file_source"))
                        .and_then(Value::as_str)
                        != Some("index_generation")
                    {
                        return Err("lexical search escaped the generation".to_string());
                    }
                    let results = value
                        .get("results")
                        .and_then(Value::as_array)
                        .ok_or_else(|| "search results missing".to_string())?;
                    for hit in results {
                        let state = hit
                            .get("state")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "search result missing state".to_string())?;
                        let counted = state_counts.entry(state.to_string()).or_insert(json!(0));
                        *counted = json!(counted.as_u64().unwrap_or(0) + 1);
                        if state != "fresh" {
                            return Err("snapshot result is not fresh".to_string());
                        }
                        let path = hit
                            .get("path")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "search result missing path".to_string())?;
                        hits.insert(path.to_string());
                    }
                } else {
                    if value.get("state").and_then(Value::as_str) != Some("fresh") {
                        return Err(format!("{name}: unavailable/stale/partial"));
                    }
                    let document = value
                        .get(if name == "atlas-map" { "map" } else { "graph" })
                        .ok_or_else(|| format!("{name}: missing document"))?;
                    edge_count += document
                        .get("edges")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len) as u64;
                    let mut raw_files: Vec<String> = document
                        .get("nodes")
                        .and_then(Value::as_array)
                        .map_or(&[][..], Vec::as_slice)
                        .iter()
                        .filter_map(|node| node.get("id").and_then(Value::as_str))
                        .filter_map(|id| id.strip_prefix("file:").map(String::from))
                        .collect();
                    raw_files.sort();
                    if !raw_files.iter().all(|file| inputs.files.contains_key(file)) {
                        return Err("raw context escaped the fixed source scope".to_string());
                    }
                    let mut context = Map::new();
                    context.insert(
                        "document".to_string(),
                        json!(context_document(&mut documents, document)),
                    );
                    context.insert("files".to_string(), json!(raw_files));
                    if name == "atlas-map" {
                        mapped = document.clone();
                        selection = Some(select_answers(pattern, &mapped, None, inputs.files)?);
                    } else {
                        context.insert(
                            "distance".to_string(),
                            value.get("distance").cloned().unwrap_or(Value::Null),
                        );
                        selection = Some(select_answers(
                            pattern,
                            &mapped,
                            Some(document),
                            inputs.files,
                        )?);
                    }
                    contexts.insert(name.to_string(), Value::Object(context));
                    hits = selection
                        .as_ref()
                        .and_then(|picked| picked["hits"].as_array())
                        .map(|files_hit| {
                            files_hit
                                .iter()
                                .filter_map(Value::as_str)
                                .map(String::from)
                                .collect()
                        })
                        .unwrap_or_default();
                }
                if !hits.iter().all(|hit| inputs.files.contains_key(hit)) {
                    return Err("hit escaped the fixed source scope".to_string());
                }
            }
            total_bytes += task_bytes;
            rows.push(json!({
                "id": task["id"],
                "hits": Value::Array(hits.iter().map(|hit| json!(hit)).collect()),
                "response_bytes": task_bytes,
                "raw_context": Value::Object(contexts),
                "selection": selection.unwrap_or(Value::Null),
            }));
        }
        let mut report = Map::new();
        report.insert(
            "schema_version".to_string(),
            inputs.committed["schema_version"].clone(),
        );
        for key in [
            "corpus_sha256",
            "source_snapshot_sha256",
            "source_commit",
            "source_tree_sha1",
        ] {
            report.insert(key.to_string(), inputs.identity[key].clone());
        }
        report.insert("tasks".to_string(), Value::Array(rows));
        let report = Value::Object(report);
        if arm == "rg" {
            let expected: Map<String, Value> = inputs.committed["tasks"]
                .as_array()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .filter_map(|row| {
                    row["id"]
                        .as_str()
                        .map(|id| (id.to_string(), row["hits"].clone()))
                })
                .collect();
            let rows = report["tasks"]
                .as_array()
                .map_or(&[][..], Vec::as_slice);
            if rows
                .iter()
                .any(|row| expected.get(row["id"].as_str().unwrap_or("")) != Some(&row["hits"]))
            {
                return Err("lexical arm differs from pinned rg baseline".to_string());
            }
        }
        let judged = (inputs.judge)(&report)?;
        let artifact = json!({"report": report, "judge": judged});
        let name = arm.replace('+', "");
        fs::write(
            output.join(format!("{name}.json")),
            format!("{}\n", dump_json(&artifact, 2, false)),
        )
        .map_err(|error| error.to_string())?;
        let rows = report["tasks"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let tool_calls: u64 = counts.values().filter_map(Value::as_u64).sum();
        let citations: usize = rows
            .iter()
            .filter_map(|row| row["hits"].as_array())
            .map(Vec::len)
            .sum();
        let raw_file_citations: usize = rows
            .iter()
            .map(|row| {
                let raw = &row["raw_context"];
                let files_value = raw
                    .get("atlas-graph")
                    .or_else(|| raw.get("atlas-map"))
                    .map(|context| context["files"].clone())
                    .unwrap_or_else(|| row["hits"].clone());
                files_value.as_array().map_or(0, Vec::len)
            })
            .sum();
        let mut arm_summary = Map::new();
        arm_summary.insert("arm".to_string(), json!(arm));
        arm_summary.insert("tasks".to_string(), json!(rows.len()));
        if let Some(judged) = judged.as_object() {
            for (key, value) in judged {
                arm_summary.insert(key.clone(), value.clone());
            }
        }
        arm_summary.insert("operation_calls".to_string(), Value::Object(counts));
        arm_summary.insert("tool_calls".to_string(), json!(tool_calls));
        arm_summary.insert("empty_seed_skips".to_string(), json!(empty_seed_skips));
        arm_summary.insert("response_bytes".to_string(), json!(total_bytes));
        arm_summary.insert("tokens".to_string(), json!("not_run: bytes are not tokens"));
        arm_summary.insert("citations".to_string(), json!(citations));
        arm_summary.insert("raw_file_citations".to_string(), json!(raw_file_citations));
        arm_summary.insert("snapshot_stale_ratio".to_string(), json!(0.0));
        arm_summary.insert(
            "search_span_states".to_string(),
            Value::Object(state_counts),
        );
        arm_summary.insert("view_edges_returned".to_string(), json!(edge_count));
        arm_summary.insert("freshness_mutations".to_string(), json!("not_run: #2407"));
        arms.push(Value::Object(arm_summary));
    }
    let mut summary = Map::new();
    summary.insert("schema_version".to_string(), json!(1));
    for key in [
        "corpus_sha256",
        "source_snapshot_sha256",
        "source_commit",
        "source_tree_sha1",
    ] {
        summary.insert(key.to_string(), inputs.identity[key].clone());
    }
    summary.insert(
        "generation_id".to_string(),
        generation.clone().unwrap_or(Value::Null),
    );
    summary.insert("index_build_status".to_string(), built["status"].clone());
    summary.insert("arms".to_string(), Value::Array(arms));
    summary.insert("selection_policy".to_string(), json!("literal-evidence-v1"));
    summary.insert("raw_context_file".to_string(), json!("raw-contexts.json"));
    summary.insert(
        "semantic_graph".to_string(),
        json!("not_measured: file coverage is not relation correctness"),
    );
    let contexts = json!({
        "schema_version": 1,
        "generation_id": generation,
        "documents": Value::Object(documents),
    });
    fs::write(
        output.join("raw-contexts.json"),
        format!("{}\n", dump_json(&contexts, 2, false)),
    )
    .map_err(|error| error.to_string())?;
    let summary = Value::Object(summary);
    fs::write(
        output.join("summary.json"),
        format!("{}\n", dump_json(&summary, 2, false)),
    )
    .map_err(|error| error.to_string())?;
    Ok(summary)
}

/// `os.devnull` — where the deleted tool pointed the git config files and the hooksPath.
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn dev_null() -> &'static str {
    if cfg!(windows) {
        "nul"
    } else {
        "/dev/null"
    }
}

/// Runs the three arms against `binary` — the deleted `run`: loads the frozen inputs,
/// verifies the committed baseline, materializes the snapshot into a temporary git
/// project, and drives the arms with a real op runner that spawns
/// `<binary> <op> <project_root>` and feeds it `{"protocol_version": 1, …query}`.
#[allow(dead_code)] // no test target calls it until the harness rewiring lands
pub fn run(binary: &Path, output: &Path) -> Result<Value, String> {
    let checkout = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let (data, files, identity) = super::atlas_baseline::load_inputs(&checkout)?;
    let committed = super::atlas_baseline::baseline(&checkout)?;
    // Verify the frozen baseline before attributing any result to an arm.
    let fresh = super::atlas_baseline::build(&data, &files, &identity)?;
    super::atlas_baseline::check(&fresh, &committed)?;
    fs::create_dir_all(output).map_err(|error| error.to_string())?;
    let temp = tempfile::Builder::new()
        .prefix("moai-c10b-")
        .tempdir()
        .map_err(|error| error.to_string())?;
    let home = temp.path().join("home");
    let root = temp.path().join("project");
    fs::create_dir_all(&home).map_err(|error| error.to_string())?;
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    // The scrubbed child environment of the deleted tool: only the named host variables
    // survive, and the identity, config and prompt switches are pinned.
    let mut env: Vec<(String, String)> = [
        "PATH",
        "TMPDIR",
        "TEMP",
        "TMP",
        "SystemRoot",
        "SystemDrive",
        "COMSPEC",
        "PATHEXT",
    ]
    .iter()
    .filter_map(|key| {
        std::env::var(key)
            .ok()
            .map(|value| ((*key).to_string(), value))
    })
    .collect();
    for (key, value) in [
        ("HOME", home.to_string_lossy().into_owned()),
        ("USERPROFILE", home.to_string_lossy().into_owned()),
        (
            "XDG_CONFIG_HOME",
            home.join("config").to_string_lossy().into_owned(),
        ),
        (
            "XDG_CACHE_HOME",
            home.join("cache").to_string_lossy().into_owned(),
        ),
        (
            "XDG_DATA_HOME",
            home.join("data").to_string_lossy().into_owned(),
        ),
        ("GIT_CONFIG_GLOBAL", dev_null().to_string()),
        ("GIT_CONFIG_SYSTEM", dev_null().to_string()),
        ("GIT_CONFIG_NOSYSTEM", "1".to_string()),
        ("GIT_TERMINAL_PROMPT", "0".to_string()),
    ] {
        env.push((key.to_string(), value));
    }
    let scrub = |command: &mut std::process::Command| {
        command.env_clear();
        for (key, value) in &env {
            command.env(key, value);
        }
        // The fixture-runner guard keeps git messages in English (tests/common/git.rs).
        command.env("LC_ALL", "C");
    };
    for (name, content) in &files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap_or(&root)).map_err(|error| error.to_string())?;
        fs::write(&path, content).map_err(|error| error.to_string())?;
    }
    let git = |arguments: &[&str]| -> Result<(), String> {
        let mut command = crate::common::git::command();
        scrub(&mut command);
        command
            .args([
                "-c",
                &format!("core.hooksPath={}", dev_null()),
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args(arguments)
            .current_dir(&root);
        let outcome = command.output().expect("spawn git");
        if !outcome.status.success() {
            return Err(format!(
                "git {arguments:?} failed: {}",
                String::from_utf8_lossy(&outcome.stderr).trim()
            ));
        }
        Ok(())
    };
    git(&["init", "-q"])?;
    git(&["add", "--", "src"])?;
    git(&["commit", "-q", "-m", "frozen snapshot"])?;
    let mut op_runner = |name: &str, query: &Value| -> Result<(Value, usize), String> {
        let mut payload = Map::new();
        payload.insert("protocol_version".to_string(), json!(1));
        if let Some(query) = query.as_object() {
            for (key, value) in query {
                payload.insert(key.clone(), value.clone());
            }
        }
        let request =
            serde_json::to_vec(&Value::Object(payload)).map_err(|error| error.to_string())?;
        let mut command = std::process::Command::new(binary);
        command.arg(name).arg(&root);
        scrub(&mut command);
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("op {name} failed to start: {error}"))?;
        {
            let mut stdin = child.stdin.take().expect("piped stdin");
            // An early exit may close the pipe first; a broken pipe is tolerated, like
            // the deleted subprocess.run's communicate().
            match stdin.write_all(&request) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
                Err(error) => return Err(format!("op {name} stdin failed: {error}")),
            }
        }
        let outcome = child
            .wait_with_output()
            .map_err(|error| format!("op {name} failed: {error}"))?;
        if !outcome.status.success() {
            return Err(format!(
                "op {name} failed (exit {}): {}",
                outcome.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&outcome.stderr).trim()
            ));
        }
        let value: Value = serde_json::from_slice(&outcome.stdout)
            .map_err(|error| format!("op {name}: {error}"))?;
        let result = value
            .get("result")
            .cloned()
            .unwrap_or_else(|| value.clone());
        Ok((result, outcome.stdout.len()))
    };
    let judge = |report: &Value| -> Result<Value, String> {
        super::atlas_baseline::judge(report, &data, &files, &committed)
    };
    let inputs = RunInputs {
        data: &data,
        files: &files,
        identity: &identity,
        committed: &committed,
        judge: &judge,
    };
    run_with_ops(&inputs, output, &mut op_runner)
}
