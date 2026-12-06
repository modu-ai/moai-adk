//! The `keep-project-files` choice of a held generation step
//! (SPEC-20261127-update-old-manifest-way): when the generation manifest records a build older
//! than this one, `project-update-plan` offers that choice on the held step and prints this
//! module's argv for it, and `project-update-keep` settles the choice: the manifest's
//! `generator_version` is recorded as the running build with the rule every apply records by
//! ([`crate::agents::recorded_build`], never backwards), so the status line's update mark
//! clears while the project agent and skill files the manifest owns stay as they are.
//!
//! The settle writes that one file and nothing else. It refuses, with nothing written, where
//! the preview can still build a plan — the generation step then offers the real keep choice, a
//! whole `generation-apply`, and only the three held branches of `unrecorded_step` (the
//! placeholder profile, a request that cannot be rebuilt, a plan that cannot be built) stay
//! settlable — when the manifest owns nothing unrebuildable, and when the state folder or the
//! manifest is a symbolic link. A manifest whose recorded build is this one or newer is an
//! idempotent `unchanged`.

use super::{unrebuildable_paths, PERMISSION_PLACEHOLDER};
use crate::{apply, state_root};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The subcommand that records the keep choice.
pub const OPERATION_WORD: &str = "project-update-keep";

/// `moai project-update-keep <project> --permission-reference <permission-reference>`.
pub fn keep_argv(shown: &str) -> Vec<String> {
    [
        "moai",
        OPERATION_WORD,
        shown,
        "--permission-reference",
        PERMISSION_PLACEHOLDER,
    ]
    .map(String::from)
    .to_vec()
}

/// The record the settle writes, under the project's state folder.
const MANIFEST: &str = "manifests/generation.json";

/// The largest generation manifest the settle reads: the bound the status line's reader
/// [`crate::agents::project_apply_is_older`] uses, so a manifest that shows the mark can
/// always be settled.
const MANIFEST_READ_LIMIT: u64 = 1024 * 1024;

fn manifest_rel(root: &Path) -> String {
    state_root::rel(root, MANIFEST)
}

/// The first component of `rel` below `root` that is a symbolic link, spelled from the root.
/// Mirrored from `super::declined`, whose helper is private.
fn linked_component(root: &Path, rel: &str) -> Option<String> {
    let mut path = root.to_path_buf();
    let mut shown = String::new();
    for part in rel.split('/') {
        path.push(part);
        if !shown.is_empty() {
            shown.push('/');
        }
        shown.push_str(part);
        if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
            return Some(shown);
        }
    }
    None
}

/// The manifest's bytes (`None` when there is none); a link on the way is refused and named,
/// and the read keeps the status line reader's bounds (a regular file of at most
/// [`MANIFEST_READ_LIMIT`]).
fn read_manifest_bytes(root: &Path) -> Result<Option<Vec<u8>>> {
    let rel = manifest_rel(root);
    if let Some(link) = linked_component(root, &rel) {
        return Err(format!("{link} is a symbolic link; nothing was written"));
    }
    let path = apply::target(root, &rel).map_err(|e| format!("{rel}: {e}"))?;
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(format!("{rel}: target metadata unavailable")),
    };
    if !meta.is_file() {
        return Err(format!(
            "{rel}: target is not a bounded regular file; nothing was written"
        ));
    }
    if meta.len() > MANIFEST_READ_LIMIT {
        return Err(format!(
            "{rel}: manifest larger than {MANIFEST_READ_LIMIT} bytes; nothing was written"
        ));
    }
    std::fs::read(&path)
        .map(Some)
        .map_err(|_| format!("{rel}: target read failed"))
}

/// The manifest bytes as the apply of the amended value publishes them; refused when the
/// value is outside the schema (that apply would refuse it too).
fn write(root: &Path, before: Option<&[u8]>, manifest: &Value) -> Result<String> {
    let rel = manifest_rel(root);
    let bytes = crate::agents::amended_manifest_bytes(manifest.clone()).ok_or_else(|| {
        format!("{rel}: not a manifest the apply would publish; nothing was written")
    })?;
    let path = apply::target(root, &rel).map_err(|e| format!("{rel}: {e}"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|_| format!("{rel}: folder create failed"))?;
    }
    apply::publish_replace(&path, before, &bytes).map_err(|e| format!("{rel}: {e}"))?;
    Ok(rel)
}

fn checked(project: &Path, reference: &str) -> Result<std::path::PathBuf> {
    if !crate::contract::permission_reference_ok(reference) {
        return Err(
            "permission reference refused: it is empty, a placeholder, too long or has a control \
             character; nothing was written"
                .into(),
        );
    }
    std::fs::canonicalize(project).map_err(|_| crate::contract::PROJECT_PATH_UNAVAILABLE.into())
}

/// Whether the preview can still build the generation plan the real keep choice would apply:
/// the profile is interviewed, its request can be rebuilt from the manifest, and that request
/// with the `keep-harness` pick plans. Only the held branches of `unrecorded_step` read false.
fn preview_builds_a_plan(root: &Path, manifest: &Value) -> bool {
    let Ok((profile, _)) = crate::read_profile(root) else {
        return false;
    };
    if profile.is_placeholder() {
        return false;
    }
    let Ok(mut request) = super::generation_request(root, &profile, manifest) else {
        return false;
    };
    request.picks = vec![crate::agents::KEEP_HARNESS.to_string()];
    crate::generation::generation_plan(root, request).is_ok()
}

/// Records that the user kept the project files of the held generation step: the running
/// build goes into the manifest's `generator_version`, so the update mark clears.
pub fn keep(project: &Path, reference: &str) -> Result<Value> {
    let root = checked(project, reference)?;
    let rel = manifest_rel(&root);
    let before = read_manifest_bytes(&root)?;
    let mut manifest: Value = match &before {
        Some(bytes) => serde_json::from_slice(bytes)
            .map_err(|_| format!("{rel}: not a manifest; nothing was written"))?,
        None => Value::Null,
    };
    if !manifest.is_object() {
        return Err(format!("{rel}: not a manifest; nothing was written"));
    }
    if unrebuildable_paths(&manifest).is_empty() {
        return Err(
            "nothing unrebuildable to keep; run project-update-plan; nothing was written".into(),
        );
    }
    let recorded = manifest["generator_version"].as_str().map(String::from);
    let older = recorded
        .as_deref()
        .is_some_and(|r| crate::headver::is_newer(crate::BUILD_VERSION, r));
    if !older {
        if manifest["project_files_kept"] != json!(true) {
            manifest["project_files_kept"] = json!(true);
            let rel = write(&root, before.as_deref(), &manifest)?;
            return Ok(json!({
                "step": "generation", "state": "kept", "record": rel, "writes": [rel],
            }));
        }
        return Ok(
            json!({"step": "generation", "state": "unchanged", "record": rel, "writes": []}),
        );
    }
    if preview_builds_a_plan(&root, &manifest) {
        return Err(
            "the update preview offers the keep choice for the generation step; run it; \
             nothing was written"
                .into(),
        );
    }
    manifest["generator_version"] = json!(crate::agents::recorded_build(recorded));
    manifest["project_files_kept"] = json!(true);
    let rel = write(&root, before.as_deref(), &manifest)?;
    Ok(json!({
        "step": "generation", "state": "kept", "record": rel, "writes": [rel],
        "argv": keep_argv(root.to_str().unwrap_or(".")),
    }))
}
