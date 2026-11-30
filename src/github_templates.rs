//! GitHub templates for a generated project (Issue #2013, 08-B).
//!
//! The product templates under `templates/github/` are derived from this repository's
//! `.github/` forms by structure, without the repository's own text (#2434 AC-6; the byte
//! parity of 08-B is replaced, checked by `tests/github_templates_test.py`); this module
//! embeds those bytes and plans and applies them into a project with the 01-B 3-way engine
//! (`decide`, `publish_exclusive`/`publish_replace`, `save_before_bytes`, `Receipt`).
//! The forms ship in one variant per form language (#2434 decision 41): the request's
//! `language`, else the profile's `language.issue_pr_records`, else `DEFAULT_FORM_LANGUAGE`.
//!
//! Decisions (leader, under the user's "lift only the HOLD" rule, recorded on #2013):
//! - template bytes are embedded in the binary with `include_str!` (①A, as generation.rs
//!   renders its files from strings in the binary);
//! - Rust handles the installed bytes and the 3-way only; form structure is checked by the Python
//!   static tests (②A: no YAML crate, Cargo.toml keeps its dependencies);
//! - `config.yml` is not a template (③B: the development copy has none).
//!
//! Generation is opted in by the profile key `github_issues` (Issue #2106) or by the
//! request flag of the same name; an explicit request flag wins over the profile, and a
//! folder that merely exists never triggers it (REQ-08B-04).
//! Baselines live in their own manifest `.moai-cli/manifests/github.json` with the
//! `owned_files[].baseline_sha256` shape of `generation.json`: that file's writers are
//! private to agents.rs and generation.rs, so 08-B adds no third writer to it.
//! Files are planned whole (`managed_scope: whole-file`): a user file at a target path
//! without a baseline is a conflict and is never overwritten; other files under
//! `.github/` (user Markdown templates, `config.yml`) are listed as preserved and never
//! touched. GitHub renders forms only from the default branch, so nothing here reports
//! rendering as verified (REQ-08B-10).
use crate::apply::{
    decide, new_request_id, publish_exclusive, publish_replace, read_opt, root_of,
    save_before_bytes, target, Decision, Receipt,
};
use crate::digest;
use crate::spec::{Canonical, SortedKeys};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, String>;

/// The GitHub templates manifest of `root`, under its state folder (#2725 S2b).
pub fn manifest_rel(root: &Path) -> String {
    crate::state_root::rel(root, "manifests/github.json")
}
/// Marker of an unresolved template variable (`placeholder_pattern` in
/// `templates/github/manifest.json`).
pub const PLACEHOLDER: &str = "{{";

/// `(target path, embedded bytes)` of every template with the Korean forms, in manifest
/// order (#2434 decision 41: one variant per form language; `labels.yml` is shared).
pub const TEMPLATES_KO: &[(&str, &str)] = &[
    (
        ".github/ISSUE_TEMPLATE/moai-feature.yml",
        include_str!("../templates/github/ko/ISSUE_TEMPLATE/moai-feature.yml"),
    ),
    (
        ".github/ISSUE_TEMPLATE/moai-bugfix.yml",
        include_str!("../templates/github/ko/ISSUE_TEMPLATE/moai-bugfix.yml"),
    ),
    (
        ".github/ISSUE_TEMPLATE/moai-investigation.yml",
        include_str!("../templates/github/ko/ISSUE_TEMPLATE/moai-investigation.yml"),
    ),
    (
        ".github/ISSUE_TEMPLATE/moai-followup.yml",
        include_str!("../templates/github/ko/ISSUE_TEMPLATE/moai-followup.yml"),
    ),
    (
        ".github/moai/labels.yml",
        include_str!("../templates/github/labels.yml"),
    ),
];

/// The same targets with the English forms.
pub const TEMPLATES_EN: &[(&str, &str)] = &[
    (
        ".github/ISSUE_TEMPLATE/moai-feature.yml",
        include_str!("../templates/github/en/ISSUE_TEMPLATE/moai-feature.yml"),
    ),
    (
        ".github/ISSUE_TEMPLATE/moai-bugfix.yml",
        include_str!("../templates/github/en/ISSUE_TEMPLATE/moai-bugfix.yml"),
    ),
    (
        ".github/ISSUE_TEMPLATE/moai-investigation.yml",
        include_str!("../templates/github/en/ISSUE_TEMPLATE/moai-investigation.yml"),
    ),
    (
        ".github/ISSUE_TEMPLATE/moai-followup.yml",
        include_str!("../templates/github/en/ISSUE_TEMPLATE/moai-followup.yml"),
    ),
    (
        ".github/moai/labels.yml",
        include_str!("../templates/github/labels.yml"),
    ),
];

/// Form languages with their own variant. Any other accepted code uses the English forms.
pub const FORM_LANGUAGES: &[&str] = &["en", "ko"];
/// The form language when neither the request nor the profile names one: Korean, the bytes
/// generated before #2434 decision 41, so a project that applied them sees no change.
pub const DEFAULT_FORM_LANGUAGE: &str = "ko";

/// The templates for a form language from `FORM_LANGUAGES`.
pub fn templates(language: &str) -> &'static [(&'static str, &'static str)] {
    if language == "ko" {
        TEMPLATES_KO
    } else {
        TEMPLATES_EN
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GithubRequest {
    pub protocol_version: u32,
    /// Explicit opt-in for this run. When absent, the profile's `github_issues` decides;
    /// when present, it wins over the profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_issues: Option<bool>,
    /// Issue form language for this run (#2434 decision 41), an accepted language code.
    /// When absent, the profile's `language.issue_pr_records` decides (with that item's
    /// default), then `DEFAULT_FORM_LANGUAGE`; the request wins over the profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

/// Resolves the opt-in: the request flag first, then the profile key. A missing profile
/// or key means not opted in; an unreadable profile is an error, never a guess.
fn opted_in(root: &Path, request: &GithubRequest) -> Result<(bool, String)> {
    if let Some(flag) = request.github_issues {
        return Ok((flag, format!("opt-in from request.github_issues = {flag}")));
    }
    if crate::profile::chosen_profile(root)?.is_none() {
        return Ok((
            false,
            "opt-in: request.github_issues absent and no project profile".into(),
        ));
    }
    let (profile, _) = crate::profile::read_profile(root)?;
    Ok(match profile.github_issues {
        Some(flag) => (flag, format!("opt-in from profile github_issues = {flag}")),
        None => (
            false,
            "opt-in: request.github_issues and profile github_issues both absent".into(),
        ),
    })
}

/// Resolves the form language: the request, then the profile's Issue/PR record language,
/// then `DEFAULT_FORM_LANGUAGE`. Returns the variant to render and a note naming the choice;
/// an accepted code without its own variant renders the English forms. An unreadable profile
/// or a code the language table does not accept is an error, never a guess.
fn form_language(root: &Path, request: &GithubRequest) -> Result<(&'static str, String)> {
    let (code, source) = if let Some(code) = &request.language {
        (code.clone(), "request.language")
    } else {
        let settings = if crate::profile::chosen_profile(root)?.is_some() {
            crate::profile::read_profile(root)?.0.language
        } else {
            None
        };
        match settings {
            Some(settings) => {
                let conversation = crate::language::conversation_language(None, Some(&settings))?;
                let code = crate::language::resolve(&settings, &conversation)
                    .into_iter()
                    .find(|(item, _)| item.id == "issue_pr_records")
                    .map(|(_, code)| code)
                    .ok_or("language item issue_pr_records missing")?;
                (code, "profile language.issue_pr_records")
            }
            None => (
                DEFAULT_FORM_LANGUAGE.to_string(),
                "default, no language set",
            ),
        }
    };
    if !crate::language::is_code(&code) {
        return Err("invalid language setting: unsupported language code for the forms".into());
    }
    let variant = FORM_LANGUAGES
        .iter()
        .find(|l| **l == code)
        .copied()
        .unwrap_or("en");
    let note = if variant == code {
        format!("form language {variant} from {source}")
    } else {
        format!("form language {variant} from {source} = {code}: no {code} forms, English used")
    };
    Ok((variant, note))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct GithubFilePlan {
    pub path: String,
    /// create | merge | unchanged | conflict
    pub action: String,
    pub expected_sha256: Option<String>,
    pub baseline_sha256: Option<String>,
    pub rendered_sha256: String,
    /// True when the file already equals the rendering but no baseline is recorded
    /// (an interrupted apply): the next apply records it instead of reporting a conflict.
    pub adopt_baseline: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GithubPlan {
    pub protocol_version: u32,
    pub request: GithubRequest,
    pub files: Vec<GithubFilePlan>,
    /// Existing `.github/` files this plan does not own; they are left as they are.
    pub preserved: Vec<String>,
    pub notes: Vec<String>,
    pub plan_digest: String,
}

/// Paths of an unresolved placeholder among `templates` (REQ-08B-08).
pub fn unresolved(templates: &[(&str, &str)]) -> Vec<String> {
    templates
        .iter()
        .filter(|(_, text)| text.contains(PLACEHOLDER))
        .map(|(path, _)| path.to_string())
        .collect()
}

fn manifest_baselines(root: &Path) -> Result<Vec<(String, String)>> {
    let Some(bytes) = read_opt(&root.join(manifest_rel(root)))? else {
        return Ok(Vec::new());
    };
    let v: Value = serde_json::from_slice(&bytes)
        .map_err(|_| "github manifest unreadable; inspect before generating".to_string())?;
    Ok(v["owned_files"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|f| {
                    Some((
                        f["path"].as_str()?.to_string(),
                        f["baseline_sha256"].as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default())
}

fn preserved(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.join(".github")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(rel) = path.strip_prefix(root) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if !TEMPLATES_KO.iter().any(|(t, _)| *t == rel) {
                    out.push(rel);
                }
            }
        }
    }
    out.sort();
    out
}

fn plan_digest(p: &GithubPlan) -> String {
    let mut v = serde_json::to_value(p).expect("plan serializes");
    v["plan_digest"] = Value::Null;
    digest(&SortedKeys.bytes(&v))
}

/// `github-plan`: read-only.
pub fn github_plan(root: &Path, request: GithubRequest) -> Result<GithubPlan> {
    if request.protocol_version != 1 {
        return Err("unsupported protocol_version; supported: 1".into());
    }
    let root = root_of(root)?;
    let mut files = Vec::new();
    let mut notes = Vec::new();
    let (enabled, source) = opted_in(&root, &request)?;
    if !enabled {
        notes.push("not generated: not opted in; an existing .github/ never opts in".into());
    } else {
        let baselines = manifest_baselines(&root)?;
        let (language, language_note) = form_language(&root, &request)?;
        notes.push(language_note);
        for (rel, text) in templates(language) {
            let current = read_opt(&target(&root, rel)?)?;
            let current_digest = current.as_deref().map(digest);
            let baseline = baselines
                .iter()
                .find(|(p, _)| p == rel)
                .map(|(_, d)| d.clone());
            let rendered = digest(text.as_bytes());
            let (action, detail) = match decide(
                baseline.as_deref(),
                current_digest.as_deref(),
                Some(&rendered),
            ) {
                Decision::KeepCurrent => ("unchanged", None),
                Decision::Apply if current.is_none() => ("create", None),
                Decision::Apply => ("merge", None),
                Decision::Conflict if baseline.is_none() => (
                    "conflict",
                    Some("an existing file has no recorded baseline; it is kept".to_string()),
                ),
                Decision::Conflict => (
                    "conflict",
                    Some("the file changed since the last apply; it is kept".to_string()),
                ),
            };
            let adopt = action == "unchanged" && baseline.is_none();
            files.push(GithubFilePlan {
                path: rel.to_string(),
                action: action.into(),
                expected_sha256: current_digest,
                baseline_sha256: baseline,
                rendered_sha256: rendered,
                adopt_baseline: adopt,
                detail,
            });
        }
        notes.push(
            "GitHub reads Issue forms only from the default branch; rendering is not_run".into(),
        );
    }
    notes.push(source);
    let mut plan = GithubPlan {
        protocol_version: 1,
        request,
        files,
        preserved: preserved(&root),
        notes,
        plan_digest: String::new(),
    };
    plan.plan_digest = plan_digest(&plan);
    Ok(plan)
}

/// The file actions an apply publishes.
fn publishes(f: &GithubFilePlan) -> bool {
    f.action == "create" || f.action == "merge"
}

/// The manifest an apply records, beside the bytes on disk now.
struct ManifestWrite {
    path: std::path::PathBuf,
    before: Option<Vec<u8>>,
    /// `None`: there is no manifest to record.
    after: Option<Vec<u8>>,
}

impl ManifestWrite {
    fn changes(&self) -> bool {
        self.after.is_some() && self.after != self.before
    }
}

/// Reads only, so that an apply can tell before its first change whether it writes anything.
fn manifest_write(root: &Path, rel: &str, p: &GithubPlan) -> Result<ManifestWrite> {
    let path = target(root, rel)?;
    let before = read_opt(&path)?;
    let owned: Vec<Value> = p
        .files
        .iter()
        .map(|f| json!({"path": f.path, "baseline_sha256": f.rendered_sha256}))
        .collect();
    let mut manifest = json!({"schema_version": 1, "template_set": "github", "owned_files": owned});
    if p.files.is_empty() {
        manifest = match &before {
            Some(b) => serde_json::from_slice(b).map_err(|_| "github manifest unreadable")?,
            None => Value::Null,
        };
    }
    let after = if manifest.is_null() {
        None
    } else {
        let mut out = serde_json::to_vec_pretty(&manifest).map_err(|_| "encode failed")?;
        out.push(b'\n');
        Some(out)
    };
    Ok(ManifestWrite {
        path,
        before,
        after,
    })
}

/// `github-apply`: publish the approved plan, then record baselines. A failure after a
/// file and before the manifest leaves files equal to the rendering, which the next plan
/// adopts as baselines (REQ-08B-07).
pub fn github_apply(
    root: &Path,
    p: GithubPlan,
    confirmed: &str,
    permission: &str,
) -> Result<Value> {
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    let current = github_plan(root, p.request.clone())?;
    if p.protocol_version != 1
        || confirmed != p.plan_digest
        || plan_digest(&p) != p.plan_digest
        || current.plan_digest != p.plan_digest
    {
        return Err("stale or altered plan; re-preview required".into());
    }
    if let Some(f) = p.files.iter().find(|f| f.action == "conflict") {
        return Err(format!(
            "conflict in {}: {}; nothing applied",
            f.path,
            f.detail.as_deref().unwrap_or("review required")
        ));
    }
    let root = root_of(root)?;
    // The same resolution as the plan just re-checked above: a language change since the
    // plan already made it stale.
    let (language, _) = form_language(&root, &p.request)?;
    if let Some(path) = unresolved(templates(language)).first() {
        return Err(format!(
            "conflict in {path}: unresolved template placeholder; nothing applied"
        ));
    }
    // SPEC-20261127-home-write-check REQ-32: only a run that publishes something leaves a
    // receipt, so only that run asks, before its first change. A manifest that cannot be built
    // is answered where it is recorded, after the files.
    let manifest_rel = manifest_rel(&root);
    let manifest = manifest_write(&root, &manifest_rel, &p);
    if p.files.iter().any(publishes) || manifest.as_ref().is_ok_and(ManifestWrite::changes) {
        crate::apply::check_switched_receipts(&root)?;
    }
    let request_id = new_request_id("github.apply", &p.plan_digest);
    let mut receipt = Receipt::new(&request_id, "github.apply", &root);
    let mut written: Vec<String> = Vec::new();
    for f in p.files.iter().filter(|f| publishes(f)) {
        let text = templates(language)
            .iter()
            .find(|(t, _)| *t == f.path)
            .map(|(_, text)| *text)
            .ok_or("rendered output missing")?;
        let path = target(&root, &f.path)?;
        let before = read_opt(&path)?;
        let before_digest = before.as_deref().map(digest);
        let failed = |receipt: &mut Receipt, e: String| -> String {
            receipt.entry(
                &f.path,
                &f.action,
                before_digest.as_deref(),
                None,
                false,
                Some(e.clone()),
            );
            receipt.status = "partial".into();
            let saved = receipt.save(&root);
            let message = format!(
                "partial apply: applied [{}]; failed at {}: {e}",
                written.join(", "),
                f.path
            );
            match saved {
                Ok(()) => message,
                Err(se) => format!("{message}; receipt not recorded: {se}"),
            }
        };
        if before_digest != f.expected_sha256 {
            return Err(failed(&mut receipt, "target changed since plan".into()));
        }
        if let Some(b) = before.as_deref() {
            save_before_bytes(&root, &request_id, &f.path, b)
                .map_err(|e| failed(&mut receipt, e))?;
        }
        let publish = match before.as_deref() {
            None => publish_exclusive(&path, text.as_bytes()),
            Some(b) => publish_replace(&path, Some(b), text.as_bytes()),
        };
        publish.map_err(|e| failed(&mut receipt, e))?;
        receipt.entry(
            &f.path,
            &f.action,
            before_digest.as_deref(),
            Some(&f.rendered_sha256),
            true,
            None,
        );
        receipt.save(&root)?;
        written.push(f.path.clone());
    }
    // Baselines last: every planned file that is now equal to its rendering.
    let manifest = manifest?;
    let before = manifest.before.as_deref();
    let mut adopted = Vec::new();
    if let Some(out) = manifest.after.as_deref() {
        if manifest.changes() {
            if let Some(b) = before {
                save_before_bytes(&root, &request_id, &manifest_rel, b)?;
            }
            match before {
                None => publish_exclusive(&manifest.path, out),
                Some(b) => publish_replace(&manifest.path, Some(b), out),
            }
            .map_err(|e| {
                format!(
                    "partial apply: applied [{}]; failed at {manifest_rel}: {e}",
                    written.join(", ")
                )
            })?;
            receipt.entry(
                &manifest_rel,
                if before.is_none() { "create" } else { "merge" },
                before.map(digest).as_deref(),
                Some(&digest(out)),
                true,
                None,
            );
        }
        adopted = p
            .files
            .iter()
            .filter(|f| f.adopt_baseline)
            .map(|f| f.path.clone())
            .collect();
    }
    // A run that published nothing leaves no receipt behind (second run: diff 0).
    let request_id = if receipt.entries.is_empty() {
        None
    } else {
        receipt.status = "complete".into();
        receipt.save(&root)?;
        Some(request_id)
    };
    Ok(json!({
        "request_id": request_id,
        "written": written,
        "adopted_baselines": adopted,
        "unchanged": p.files.iter().filter(|f| f.action == "unchanged").map(|f| f.path.clone()).collect::<Vec<_>>(),
        "preserved": p.preserved,
        "manifest": manifest_rel,
        "rendering": "not_run: GitHub reads Issue forms only from the default branch",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_scan_finds_unresolved_markers() {
        assert!(unresolved(TEMPLATES_KO).is_empty());
        assert!(unresolved(TEMPLATES_EN).is_empty());
        assert_eq!(
            unresolved(&[("a.yml", "name: {{project}}"), ("b.yml", "ok")]),
            vec!["a.yml".to_string()]
        );
    }
}
