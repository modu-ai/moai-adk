//! The C10a frozen-input baseline helper, ported from `tools/atlas_baseline.py`
//! (SPEC-20261210-rust-atlas-tools, card C-921): the frozen-input load validation, the
//! rg-only measurement build, the committed-baseline check over the nine keys and the
//! threshold judge, searching with the rg resolved from PATH the `shutil.which` way.
//!
//! RED slice: only the signatures are the port — the green slice fills every body, and
//! each one panics here. `let _ = (…)` holds the parameter names until then.
//!
//! The functions take an explicit `root: &Path` where the deleted tool read its
//! module-level `ROOT`: the tests point it at a copy of `tests/fixtures/atlas/` under a
//! temporary project (the deleted Python test's `project()` context), the consistency
//! test at the real checkout.

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The frozen source files by their snapshot path (`src/…`), the bytes the snapshot
/// pinned.
#[allow(dead_code)] // used through the signatures of both helper modules
pub type Files = BTreeMap<String, Vec<u8>>;

/// The frozen corpus with its validated files and identity — the deleted `load_inputs`:
/// reads `corpus.json` and `source_snapshot.json` under `root`'s `tests/fixtures/atlas/`,
/// refuses a schema or frozen-source digest mismatch, a bad frozen path, a content digest
/// mismatch, fewer than 30 tasks, an empty or duplicated task id, an empty source
/// citation, a freshness task without its suite reference, an invalid search task, ground
/// truth outside the frozen source, or a corpus that lacks one of the three task kinds.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn load_inputs(root: &Path) -> Result<(Value, Files, Value), String> {
    let _ = root;
    unimplemented!("ported in the green slice")
}

/// The committed `baseline.json` under `root`'s `tests/fixtures/atlas/`, parsed.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn baseline(root: &Path) -> Result<Value, String> {
    let _ = root;
    unimplemented!("ported in the green slice")
}

/// Writes the fresh artifact to `root`'s `tests/fixtures/atlas/baseline.json` the way the
/// deleted `--build` rewrote it (sorted keys, one-space indent, a trailing newline) — the
/// REQ-9/D-3 seam: the consistency test calls this only with `MOAI_ATLAS_BASELINE_WRITE=1`
/// or on its own temporary fixture copy.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn write_baseline(root: &Path, fresh: &Value) -> Result<(), String> {
    let _ = (root, fresh);
    unimplemented!("ported in the green slice")
}

/// The rg a test puts on PATH — an extensionless shebang wrapper on POSIX, an `rg.bat`
/// shim on Windows — must be the one that runs; a bare "rg" on Windows would skip it and
/// hit the real toolchain (card C-910). Resolves `rg` the `shutil.which` way: on POSIX a
/// PATH scan for an executable file; on Windows a PATH scan over the `PATHEXT`
/// extensions (`.COM;.EXE;.BAT;.CMD` by default); the bare `"rg"` fallback when nothing
/// matches.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn rg_command() -> String {
    unimplemented!("ported in the green slice")
}

/// The first stdout line of `<rg> --no-config --version` — the deleted `rg_version`;
/// refuses a failed run with its stderr.
#[allow(dead_code)] // only the green build calls it
pub fn rg_version() -> Result<String, String> {
    unimplemented!("ported in the green slice")
}

/// Searches only the materialized immutable input, with deterministic file ids: runs the
/// resolved rg with `-l --fixed-strings --no-config --no-ignore --hidden
/// --path-separator=/ -- <pattern> src` in `source_root`, accepts exit 0 (hits) and 1 (no
/// hits), refuses anything else with `rg search failed (exit <n>): <stderr>` — the C-910
/// rule that a failing PATH wrapper stops the build with its own diagnostic — and returns
/// the sorted deduplicated non-empty stdout lines.
#[allow(dead_code)] // only the green build calls it
pub fn hit_files(pattern: &str, source_root: &Path) -> Result<Vec<String>, String> {
    let _ = (pattern, source_root);
    unimplemented!("ported in the green slice")
}

/// One scored task row — the deleted `measure`: refuses hits outside the frozen source,
/// computes the sorted hit set and, for a graph task, the relation-file coverage, else the
/// four-decimal precision and recall; an empty hit set scores zero precision.
#[allow(dead_code)] // only the green build and judge call it
pub fn measure(task: &Value, hits: &[String], source: &Files) -> Result<Value, String> {
    let _ = (task, hits, source);
    unimplemented!("ported in the green slice")
}

/// The per-suite macro means over the scored rows (retrieval precision and recall, graph
/// relation-file coverage), each rounded to four decimals. The scored corpus always holds
/// both kinds, so an empty group is unreachable through `load_inputs`.
#[allow(dead_code)] // only the green build and judge call it
pub fn summary(rows: &[Value]) -> Value {
    let _ = rows;
    unimplemented!("ported in the green slice")
}

/// The fresh baseline artifact — the deleted `build`: materializes the frozen files into a
/// temporary source root, measures every scored task through [`hit_files`], and returns
/// the artifact with the identity, the threshold policy, the means and the diagnostic
/// minima.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn build(data: &Value, files: &Files, identity: &Value) -> Result<Value, String> {
    let _ = (data, files, identity);
    unimplemented!("ported in the green slice")
}

/// Compares the fresh build with the committed baseline — the deleted `check` — over the
/// nine checked keys (`schema_version`, the two digests, `source_commit`,
/// `source_tree_sha1`, `tasks`, `threshold_policy`, `thresholds`, `diagnostics`) and
/// refuses with `baseline differs: <key>` on the first mismatch; `rg_version` is
/// provenance, not a floor.
#[allow(dead_code)] // every test crate includes this module; not every one calls it
pub fn check(fresh: &Value, committed: &Value) -> Result<(), String> {
    let _ = (fresh, committed);
    unimplemented!("ported in the green slice")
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
    let _ = (report, data, files, committed);
    unimplemented!("ported in the green slice")
}
