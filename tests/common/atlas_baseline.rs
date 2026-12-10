//! The C10a frozen-input baseline helper, ported from `tools/atlas_baseline.py`
//! (SPEC-20261210-rust-atlas-tools, card C-921): the frozen-input load validation, the
//! rg-only measurement build, the committed-baseline check over the nine keys and the
//! threshold judge, searching with the rg resolved from PATH the `shutil.which` way.
//!
//! The functions take an explicit `root: &Path` where the deleted tool read its
//! module-level `ROOT`: the tests point it at a copy of `tests/fixtures/atlas/` under a
//! temporary project (the deleted Python test's `project()` context), the consistency
//! test at the real checkout.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The frozen source files by their snapshot path (`src/…`), the bytes the snapshot
/// pinned.
#[allow(dead_code)] // used through the signatures of both helper modules
pub type Files = BTreeMap<String, Vec<u8>>;

/// The `tests/fixtures/atlas/` folder of `root` — where the deleted tool's module-level
/// `FIXTURES` pointed.
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn fixtures_dir(root: &Path) -> PathBuf {
    root.join("tests/fixtures/atlas")
}

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// The lowercase hex SHA-256 of `bytes` — `hashlib.sha256(bytes).hexdigest()`.
#[allow(dead_code)] // shared with the three-arm helper's context hashing
pub fn hex_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push(HEX_DIGITS[usize::from(byte >> 4)] as char);
        out.push(HEX_DIGITS[usize::from(byte & 0x0f)] as char);
    }
    out
}

/// The `PurePosixPath` reading of `name`: the absolute flag and its parts — empty and `.`
/// segments dropped, `..` kept verbatim.
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn posix_parts(name: &str) -> (bool, Vec<&str>) {
    let absolute = name.starts_with('/');
    let parts = name
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    (absolute, parts)
}

/// `str(PurePosixPath(name))` — the parts rejoined with `/`, the leading `/` restored.
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn posix_str(parts: &[&str], absolute: bool) -> String {
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

/// Writes `text` as a JSON string the way Python's `json.dumps` escapes it: the two
/// mandatory escapes plus the named control characters, `\uXXXX` for the remaining
/// controls, and — with `ensure_ascii` — `\uXXXX` (surrogate pairs for astral code
/// points) instead of raw non-ASCII bytes.
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn write_json_string(text: &str, ensure_ascii: bool, out: &mut String) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32));
            }
            character if ensure_ascii && (character as u32) > 0x7f => {
                let code = character as u32;
                if code > 0xffff {
                    let rest = code - 0x10000;
                    out.push_str(&format!("\\u{:04x}", 0xd800 + (rest >> 10)));
                    out.push_str(&format!("\\u{:04x}", 0xdc00 + (rest & 0x3ff)));
                } else {
                    out.push_str(&format!("\\u{:04x}", code));
                }
            }
            character => out.push(character),
        }
    }
    out.push('"');
}

/// One `json.dumps` write step: `value` at nesting `depth`, `indent` spaces per step when
/// some, compact separators when none, object keys sorted when `sort_keys` and in
/// insertion order otherwise (serde_json's `preserve_order` map holds the insertion
/// order), strings escaped the `ensure_ascii` way.
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn write_json(
    value: &Value,
    depth: usize,
    indent: Option<usize>,
    sort_keys: bool,
    ensure_ascii: bool,
    out: &mut String,
) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => out.push_str(&number.to_string()),
        Value::String(text) => write_json_string(text, ensure_ascii, out),
        Value::Array(items) if items.is_empty() => out.push_str("[]"),
        Value::Array(items) => match indent {
            None => {
                out.push('[');
                for (step, item) in items.iter().enumerate() {
                    if step > 0 {
                        out.push(',');
                    }
                    write_json(item, depth, indent, sort_keys, ensure_ascii, out);
                }
                out.push(']');
            }
            Some(width) => {
                out.push_str("[\n");
                for (step, item) in items.iter().enumerate() {
                    if step > 0 {
                        out.push_str(",\n");
                    }
                    out.push_str(&" ".repeat((depth + 1) * width));
                    write_json(item, depth + 1, indent, sort_keys, ensure_ascii, out);
                }
                out.push('\n');
                out.push_str(&" ".repeat(depth * width));
                out.push(']');
            }
        },
        Value::Object(map) if map.is_empty() => out.push_str("{}"),
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            if sort_keys {
                keys.sort();
            }
            match indent {
                None => {
                    out.push('{');
                    for (step, key) in keys.iter().enumerate() {
                        if step > 0 {
                            out.push(',');
                        }
                        write_json_string(key, ensure_ascii, out);
                        out.push(':');
                        write_json(&map[*key], depth, indent, sort_keys, ensure_ascii, out);
                    }
                    out.push('}');
                }
                Some(width) => {
                    out.push_str("{\n");
                    for (step, key) in keys.iter().enumerate() {
                        if step > 0 {
                            out.push_str(",\n");
                        }
                        out.push_str(&" ".repeat((depth + 1) * width));
                        write_json_string(key, ensure_ascii, out);
                        out.push_str(": ");
                        write_json(&map[*key], depth + 1, indent, sort_keys, ensure_ascii, out);
                    }
                    out.push('\n');
                    out.push_str(&" ".repeat(depth * width));
                    out.push('}');
                }
            }
        }
    }
}

/// The canonical bytes `context_document` hashes:
/// `json.dumps(document, sort_keys=True, separators=(",", ":"), ensure_ascii=False)` —
/// compact, object keys sorted, raw UTF-8.
#[allow(dead_code)] // shared with the three-arm helper
pub fn canonical_json_bytes(value: &Value) -> Vec<u8> {
    let mut out = String::new();
    write_json(value, 0, None, true, false, &mut out);
    out.into_bytes()
}

/// `json.dumps(value, indent=width, sort_keys=sort_keys)` — the `ensure_ascii=True`
/// default; object keys sorted when asked and in insertion order otherwise.
#[allow(dead_code)] // the REQ-9 write seam and the three-arm artifact writes
pub fn dump_json(value: &Value, width: usize, sort_keys: bool) -> String {
    let mut out = String::new();
    write_json(value, 0, Some(width), sort_keys, true, &mut out);
    out
}

/// The frozen corpus with its validated files and identity — the deleted `load_inputs`:
/// reads `corpus.json` and `source_snapshot.json` under `root`'s `tests/fixtures/atlas/`,
/// refuses a schema or frozen-source digest mismatch, a bad frozen path, a content digest
/// mismatch, fewer than 30 tasks, an empty or duplicated task id, an empty source
/// citation, a freshness task without its suite reference, an invalid search task, ground
/// truth outside the frozen source, or a corpus that lacks one of the three task kinds.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn load_inputs(root: &Path) -> Result<(Value, Files, Value), String> {
    let fixtures = fixtures_dir(root);
    let corpus_raw = fs::read(fixtures.join("corpus.json")).map_err(|error| error.to_string())?;
    let data: Value = serde_json::from_slice(&corpus_raw).map_err(|error| error.to_string())?;
    let snapshot_raw =
        fs::read(fixtures.join("source_snapshot.json")).map_err(|error| error.to_string())?;
    let snapshot_hash = hex_sha256(&snapshot_raw);
    if data["schema_version"] != json!(2) || data["source_snapshot_sha256"] != json!(snapshot_hash)
    {
        return Err("corpus schema or frozen source digest differs".to_string());
    }
    let snapshot: Value =
        serde_json::from_slice(&snapshot_raw).map_err(|error| error.to_string())?;
    let files_object = match snapshot["files"].as_object() {
        Some(files) if !files.is_empty() => files,
        _ => return Err("invalid frozen source".to_string()),
    };
    let mut files: Files = BTreeMap::new();
    for (name, entry) in files_object {
        let (absolute, parts) = posix_parts(name);
        if absolute
            || parts.len() < 2
            || parts[0] != "src"
            || parts.iter().any(|part| *part == "..")
            || name.contains('\\')
            || posix_str(&parts, absolute) != *name
        {
            return Err(format!("invalid frozen source path: {name}"));
        }
        let content = entry["content"].as_str().unwrap_or("").as_bytes().to_vec();
        if hex_sha256(&content) != entry["sha256"].as_str().unwrap_or("") {
            return Err(format!("frozen source content digest differs: {name}"));
        }
        files.insert(name.clone(), content);
    }
    let tasks = data["tasks"].as_array().map_or(&[][..], Vec::as_slice);
    if tasks.len() < 30 {
        return Err("the corpus needs at least 30 tasks".to_string());
    }
    let mut ids: BTreeSet<&str> = BTreeSet::new();
    let mut kinds: BTreeSet<&str> = BTreeSet::new();
    for task in tasks {
        let id = task["id"].as_str().unwrap_or("");
        let source = task["source"].as_str().unwrap_or("");
        if id.is_empty() || ids.contains(id) || source.trim().is_empty() {
            return Err("task ids must be unique and source citations nonempty".to_string());
        }
        ids.insert(id);
        let kind = task["kind"].as_str().unwrap_or("");
        kinds.insert(kind);
        if kind == "freshness" {
            if task["suite_ref"].as_str().unwrap_or("").is_empty() {
                return Err("freshness task needs its suite reference".to_string());
            }
            continue;
        }
        if (kind != "retrieval" && kind != "graph")
            || task["roots"] != json!(["src"])
            || task["pattern"].as_str().unwrap_or("").is_empty()
        {
            return Err(format!("invalid search task: {id}"));
        }
        let truth = task["ground_truth"]["files"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let outside = truth.is_empty()
            || truth
                .iter()
                .any(|name| !name.as_str().is_some_and(|name| files.contains_key(name)));
        if outside {
            return Err(format!("{id}: ground truth outside frozen source"));
        }
    }
    if kinds != BTreeSet::from(["retrieval", "graph", "freshness"]) {
        return Err("the corpus needs all three task kinds".to_string());
    }
    let identity = json!({
        "corpus_sha256": hex_sha256(&corpus_raw),
        "source_snapshot_sha256": snapshot_hash,
        "source_commit": snapshot["source_commit"],
        "source_tree_sha1": snapshot["source_tree_sha1"],
    });
    Ok((data, files, identity))
}

/// The committed `baseline.json` under `root`'s `tests/fixtures/atlas/`, parsed.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn baseline(root: &Path) -> Result<Value, String> {
    let raw =
        fs::read(fixtures_dir(root).join("baseline.json")).map_err(|error| error.to_string())?;
    serde_json::from_slice(&raw).map_err(|error| error.to_string())
}

/// Writes the fresh artifact to `root`'s `tests/fixtures/atlas/baseline.json` the way the
/// deleted `--build` rewrote it (sorted keys, one-space indent, a trailing newline) — the
/// REQ-9/D-3 seam: the consistency test calls this only with `MOAI_ATLAS_BASELINE_WRITE=1`
/// or on its own temporary fixture copy.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn write_baseline(root: &Path, fresh: &Value) -> Result<(), String> {
    let mut text = dump_json(fresh, 1, true);
    text.push('\n');
    fs::write(fixtures_dir(root).join("baseline.json"), text.as_bytes())
        .map_err(|error| error.to_string())
}

/// Whether `path` names a regular file the platform can run; symlinks are followed.
#[cfg(unix)]
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn is_executable_file(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => {
            use std::os::unix::fs::PermissionsExt;
            meta.permissions().mode() & 0o111 != 0
        }
        _ => false,
    }
}

/// The Windows half of [`is_executable_file`]: any regular file counts, like
/// `os.access(X_OK)` does there.
#[cfg(windows)]
#[allow(dead_code)] // private helpers warn in test crates that never call their caller
fn is_executable_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file())
        .unwrap_or(false)
}

/// The POSIX half of [`rg_command`]: `shutil.which("rg")` — the first `PATH` entry that
/// holds an executable regular file named `rg` (the C-910 rule that the rg a test puts on
/// PATH must be the one that runs).
#[cfg(unix)]
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn rg_command() -> String {
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join("rg");
            if is_executable_file(&candidate) {
                return candidate.to_string_lossy().into_owned();
            }
        }
    }
    "rg".to_string()
}

/// The Windows half of [`rg_command`]: `shutil.which("rg")` — the first `PATH` entry that
/// holds a regular file named `rg<ext>` for a `PATHEXT` extension (`.COM;.EXE;.BAT;.CMD`
/// when unset); the bare `"rg"` fallback when nothing matches.
#[cfg(windows)]
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn rg_command() -> String {
    let extensions = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            for extension in extensions.split(';').filter(|ext| !ext.is_empty()) {
                let candidate = directory.join(format!("rg{extension}"));
                if is_executable_file(&candidate) {
                    return candidate.to_string_lossy().into_owned();
                }
            }
        }
    }
    "rg".to_string()
}

/// The first stdout line of `<rg> --no-config --version` — the deleted `rg_version`;
/// refuses a failed run with its stderr.
#[allow(dead_code)] // only the green build calls it
pub fn rg_version() -> Result<String, String> {
    let output = Command::new(rg_command())
        .args(["--no-config", "--version"])
        .output()
        .map_err(|error| format!("rg version check failed: {error}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let first = stdout.lines().next().map(str::trim);
    if !output.status.success() || first.is_none() {
        return Err(format!("rg version check failed: {stderr}"));
    }
    Ok(first.unwrap_or_default().to_string())
}

/// Searches only the materialized immutable input, with deterministic file ids: runs the
/// resolved rg with `-l --fixed-strings --no-config --no-ignore --hidden
/// --path-separator=/ -- <pattern> src` in `source_root`, accepts exit 0 (hits) and 1 (no
/// hits), refuses anything else with `rg search failed (exit <n>): <stderr>` — the C-910
/// rule that a failing PATH wrapper stops the build with its own diagnostic — and returns
/// the sorted deduplicated non-empty stdout lines.
#[allow(dead_code)] // only the green build calls it
pub fn hit_files(pattern: &str, source_root: &Path) -> Result<Vec<String>, String> {
    let output = Command::new(rg_command())
        .args([
            "-l",
            "--fixed-strings",
            "--no-config",
            "--no-ignore",
            "--hidden",
            "--path-separator=/",
            "--",
            pattern,
            "src",
        ])
        .current_dir(source_root)
        .output()
        .map_err(|error| format!("rg search failed: {error}"))?;
    let code = output.status.code().unwrap_or(-1);
    if code != 0 && code != 1 {
        return Err(format!(
            "rg search failed (exit {code}): {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let lines: BTreeSet<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(String::from)
        .collect();
    Ok(lines.into_iter().collect())
}

/// Four-decimal rounding the way the deleted tool wrote its scores: `(x * 10000).round()
/// / 10000`. Python's `round` breaks ties to even and Rust's `round` away from zero, so a
/// true tie would round differently; the committed baseline's pinned values sit far from
/// any tie and the tests pin the numbers.
// @cc:careful — a future threshold change that lands on a .xxxx5 tie must re-check this
// rounding against Python's banker's rounding before pinning it.
#[allow(dead_code)] // only the green build and judge call it
fn round4(value: f64) -> f64 {
    (value * 10000.0).round() / 10000.0
}

/// One scored task row — the deleted `measure`: refuses hits outside the frozen source,
/// computes the sorted hit set and, for a graph task, the relation-file coverage, else the
/// four-decimal precision and recall; an empty hit set scores zero precision.
#[allow(dead_code)] // only the green build and judge call it
pub fn measure(task: &Value, hits: &[String], source: &Files) -> Result<Value, String> {
    let id = task["id"].as_str().unwrap_or("");
    if hits.iter().any(|hit| !source.contains_key(hit)) {
        return Err(format!("{id}: hits must name files in the frozen source"));
    }
    let hit_set: BTreeSet<&str> = hits.iter().map(String::as_str).collect();
    let truth_set: BTreeSet<&str> = task["ground_truth"]["files"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut row = serde_json::Map::new();
    row.insert("id".to_string(), json!(id));
    row.insert("kind".to_string(), task["kind"].clone());
    row.insert(
        "hits".to_string(),
        Value::Array(hit_set.iter().map(|hit| json!(hit)).collect()),
    );
    if task["kind"].as_str() == Some("graph") {
        let covered = truth_set.iter().all(|file| hit_set.contains(*file));
        let coverage = if covered { 1.0 } else { 0.0 };
        row.insert("relation_file_coverage".to_string(), json!(coverage));
    } else {
        let correct = hit_set.intersection(&truth_set).count();
        let precision = if hit_set.is_empty() {
            0.0
        } else {
            round4(correct as f64 / hit_set.len() as f64)
        };
        row.insert("precision".to_string(), json!(precision));
        row.insert(
            "recall".to_string(),
            json!(round4(correct as f64 / truth_set.len() as f64)),
        );
    }
    Ok(Value::Object(row))
}

/// The per-suite macro means over the scored rows (retrieval precision and recall, graph
/// relation-file coverage), each rounded to four decimals. The scored corpus always holds
/// both kinds, so an empty group is unreachable through `load_inputs`.
#[allow(dead_code)] // only the green build and judge call it
pub fn summary(rows: &[Value]) -> Value {
    let retrieval: Vec<&Value> = rows
        .iter()
        .filter(|row| row["kind"].as_str() == Some("retrieval"))
        .collect();
    let graph: Vec<&Value> = rows
        .iter()
        .filter(|row| row["kind"].as_str() == Some("graph"))
        .collect();
    // math.fsum replaced with an exact-order f64 sum: the Python iterates the rows in
    // this same order, and the pinned thresholds are the oracle either way.
    let mean = |group: &[&Value], key: &str| -> f64 {
        let sum: f64 = group.iter().filter_map(|row| row[key].as_f64()).sum();
        round4(sum / group.len() as f64)
    };
    json!({
        "retrieval_precision_mean": mean(&retrieval, "precision"),
        "retrieval_recall_mean": mean(&retrieval, "recall"),
        "graph_relation_file_coverage_mean": mean(&graph, "relation_file_coverage"),
    })
}

/// The fresh baseline artifact — the deleted `build`: materializes the frozen files into a
/// temporary source root, measures every scored task through [`hit_files`], and returns
/// the artifact with the identity, the threshold policy, the means and the diagnostic
/// minima.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn build(data: &Value, files: &Files, identity: &Value) -> Result<Value, String> {
    let tasks: Vec<&Value> = data["tasks"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|task| task["kind"].as_str() != Some("freshness"))
        .collect();
    let temp = tempfile::Builder::new()
        .prefix("moai-c10-source-")
        .tempdir()
        .map_err(|error| error.to_string())?;
    let source_root = temp.path();
    for (name, content) in files {
        let path = source_root.join(name);
        fs::create_dir_all(path.parent().unwrap_or(source_root))
            .map_err(|error| error.to_string())?;
        fs::write(&path, content).map_err(|error| error.to_string())?;
    }
    let mut rows: Vec<Value> = Vec::new();
    for task in &tasks {
        let pattern = task["pattern"].as_str().unwrap_or("");
        let hits = hit_files(pattern, source_root)?;
        rows.push(measure(task, &hits, files)?);
    }
    rows.sort_by(|a, b| {
        a["id"]
            .as_str()
            .unwrap_or("")
            .cmp(b["id"].as_str().unwrap_or(""))
    });
    let retrieval: Vec<&Value> = rows
        .iter()
        .filter(|row| row["kind"].as_str() == Some("retrieval"))
        .collect();
    let minimum = |group: &[&Value], key: &str| -> Result<f64, String> {
        group
            .iter()
            .filter_map(|row| row[key].as_f64())
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .ok_or_else(|| "the scored corpus needs retrieval rows".to_string())
    };
    let mut artifact = serde_json::Map::new();
    artifact.insert("schema_version".to_string(), json!(2));
    artifact.insert("tool".to_string(), json!("rg"));
    artifact.insert("rg_version".to_string(), json!(rg_version()?));
    for key in [
        "corpus_sha256",
        "source_snapshot_sha256",
        "source_commit",
        "source_tree_sha1",
    ] {
        artifact.insert(key.to_string(), identity[key].clone());
    }
    artifact.insert("tasks".to_string(), Value::Array(rows.clone()));
    artifact.insert(
        "threshold_policy".to_string(),
        json!({
            "comparison": ">=",
            "scope": "per-suite macro means; no per-task floors",
            "minima": "diagnostic only",
            "graph": "relation-file coverage proxy, not semantic graph correctness",
        }),
    );
    artifact.insert("thresholds".to_string(), summary(&rows));
    artifact.insert(
        "diagnostics".to_string(),
        json!({
            "retrieval_precision_min": minimum(&retrieval, "precision")?,
            "retrieval_recall_min": minimum(&retrieval, "recall")?,
        }),
    );
    Ok(Value::Object(artifact))
}

/// Compares the fresh build with the committed baseline — the deleted `check` — over the
/// nine checked keys (`schema_version`, the two digests, `source_commit`,
/// `source_tree_sha1`, `tasks`, `threshold_policy`, `thresholds`, `diagnostics`) and
/// refuses with `baseline differs: <key>` on the first mismatch; `rg_version` is
/// provenance, not a floor.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn check(fresh: &Value, committed: &Value) -> Result<(), String> {
    for key in [
        "schema_version",
        "corpus_sha256",
        "source_snapshot_sha256",
        "source_commit",
        "source_tree_sha1",
        "tasks",
        "threshold_policy",
        "thresholds",
        "diagnostics",
    ] {
        if fresh.get(key) != committed.get(key) {
            return Err(format!("baseline differs: {key}"));
        }
    }
    Ok(())
}

/// Scores a complete per-task file-hit report against the same oracle — the deleted
/// `judge`: refuses a report whose identity differs, whose task ids do not cover the
/// scored corpus exactly, or whose hits escape the frozen source, and returns the verdict
/// with `passed`, the macro means, the pinned thresholds and the sorted `failed_metrics`.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn judge(
    report: &Value,
    data: &Value,
    files: &Files,
    committed: &Value,
) -> Result<Value, String> {
    for key in ["schema_version", "corpus_sha256", "source_snapshot_sha256"] {
        if report.get(key) != committed.get(key) {
            return Err(format!("candidate report identity differs: {key}"));
        }
    }
    let tasks: BTreeMap<&str, &Value> = data["tasks"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|task| task["kind"].as_str() != Some("freshness"))
        .filter_map(|task| task["id"].as_str().map(|id| (id, task)))
        .collect();
    let candidates = report["tasks"]
        .as_array()
        .ok_or_else(|| "candidate task ids must cover the scored corpus exactly".to_string())?;
    let mut rows: Vec<Value> = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for candidate in candidates {
        let id = candidate["id"].as_str().unwrap_or("");
        if !tasks.contains_key(id) || seen.contains(id) {
            return Err("candidate task ids must cover the scored corpus exactly".to_string());
        }
        seen.insert(id);
        let hits: Vec<String> = candidate["hits"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .map(|hit| hit.as_str().map(String::from))
            .collect::<Option<Vec<String>>>()
            .ok_or_else(|| format!("{id}: hits must name files in the frozen source"))?;
        rows.push(measure(tasks[id], &hits, files)?);
    }
    if seen.len() != tasks.len() {
        return Err("candidate task ids must cover the scored corpus exactly".to_string());
    }
    let metrics = summary(&rows);
    let mut failures: Vec<String> = Vec::new();
    for (key, floor) in committed["thresholds"].as_object().into_iter().flatten() {
        let passes = matches!(
            (metrics.get(key).and_then(Value::as_f64), floor.as_f64()),
            (Some(value), Some(floor)) if value >= floor
        );
        if !passes {
            failures.push(key.clone());
        }
    }
    failures.sort();
    Ok(json!({
        "schema_version": 2,
        "corpus_sha256": committed["corpus_sha256"],
        "source_snapshot_sha256": committed["source_snapshot_sha256"],
        "passed": failures.is_empty(),
        "metrics": metrics,
        "thresholds": committed["thresholds"],
        "failed_metrics": failures,
    }))
}
