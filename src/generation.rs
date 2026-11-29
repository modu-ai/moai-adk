//! Project-specific file generation: plan read-only, apply with the merged 3-way
//! decision and receipts (Issue #1997, 03-C).
//!
//! The AGENTS.md managed section, the personal file opt-in and the `.gitignore`
//! section are the existing agents machinery: `generation` derives an
//! `AgentsRequest`, calls the public `agents_plan` for its read-only judgment and
//! the `agents_apply` engine for its publication (receipts, baseline recovery, manifest
//! write included) through the crate-internal `agents_apply_amended` hook, so the
//! generation state joins the one manifest publish (#2114). `src/agents.rs` is 01-B
//! #1989's; its public API and behavior are unchanged; the
//! generation-specific files — portable project workflows under
//! `.moai-cli/workflows/<id>/`, native role files `.claude/agents/moai/<role>.md`, and skill
//! projections and project skills `.claude/skills/moai-<id>/SKILL.md` — are planned and published in
//! this module through the public
//! 01-B apply engine (`decide`, `publish_exclusive`/`publish_replace`,
//! `save_before_bytes`, `Receipt`). Baselines of generation files live in the same
//! `generation.json` `owned_files` list, recorded with an additive `kind` field
//! (`workflow`, `native-role`, `skill-projection`; #2109) plus a `section_id` tag of
//! the shape `generation:<kind>:…` kept so manifests written before the kind field
//! stay readable (agents.rs's `OwnedFile` rejects unknown fields, and its own writes
//! leave `kind` unset).
//!
//! The delegation is stale-safe: `generation_apply` first re-plans the whole
//! generation request and refuses any drift, then re-plans the agents portion and
//! hands `agents_apply` its own freshly computed digest — a plan that passed the
//! outer check passes the inner one unchanged.
//!
//! Boundaries: `.claude/settings.json` merges stay out (HOLD-2 A, owner 02-B #1992).
//! Only Claude Code is generated for (SPEC-20261121-remove-codex-project-layer): a request that
//! names the retired hosts `codex` or `omp` has them filtered out before it is validated, so no
//! file is planned under `.codex`, `.agents` or `.omp`, and no recorded entry of those hosts is
//! kept in the manifest. Markdown merging stays at managed-section granularity (HOLD-1 A; the diff3 study
//! shows line-level merging has no general non-conflict guarantee). The subcommand
//! names are `generation-plan`/`generation-apply` (HOLD-3 A). External skill content
//! is never copied: a projection references a `reviewed` source with an attribution
//! line, and a source whose license is not reviewed blocks every file that cites it
//! (REQ-03C-08).

use crate::agents::{
    agents_apply_amended_for, agents_plan_for, AgentsPlan, AgentsRequest, ClaudeShadow, FilePlan,
};
use crate::apply::{
    decide, new_request_id, publish_exclusive, publish_replace, read_opt, root_of,
    save_before_bytes, Decision, Receipt,
};
use crate::retired_hosts::owned_entry_retired;
use crate::{digest, read_profile};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, String>;

/// The generation manifest of `root`, under its state folder (#2725 S2b).
fn manifest_rel(root: &Path) -> String {
    crate::state_root::rel(root, "manifests/generation.json")
}
const MAX_ROLES: usize = 16;
const MAX_PROJECTIONS: usize = 16;
/// Generated text stays short: the managed section must leave room for user content.
const PURPOSE_LIMIT: usize = 500;

/// The folder of a generated skill is its id behind this prefix, so that the skills of the user
/// and the skills of MoAI are told apart by folder name (SPEC-20261126-project-harness-namespace).
const SKILL_FOLDER_PREFIX: &str = "moai-";
/// The longest skill name the platform documents; the folder name is the skill's `name`.
const SKILL_FOLDER_LIMIT: usize = 64;

/// The folder name, and the front matter `name`, of the generated skill `id`.
fn skill_folder_name(id: &str) -> String {
    format!("{SKILL_FOLDER_PREFIX}{id}")
}

/// Where the generated skill `id` is planned.
fn skill_path(id: &str) -> String {
    format!(".claude/skills/{}/SKILL.md", skill_folder_name(id))
}

/// Where an earlier version wrote the skill `id`, before the folder name had the prefix.
fn former_skill_path(id: &str) -> String {
    format!(".claude/skills/{id}/SKILL.md")
}

/// Skill names follow the Agent Skills specification (same rule as 03-B).
fn valid_skill_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
}

fn valid_revision(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// REQ-03C-07: no rendered string may carry managed-marker tokens or a frontmatter
/// delimiter line, and role purposes must stay single-line short.
fn render_safe(s: &str) -> Result<()> {
    let lower = s.to_ascii_lowercase();
    if lower.contains("<!--")
        || lower.contains("-->")
        || lower.contains("moai:managed:")
        || s.lines().any(|l| l.trim() == "---")
    {
        return Err("rendered value contains managed-marker or frontmatter syntax; refused".into());
    }
    Ok(())
}

fn bounded_purpose(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= PURPOSE_LIMIT && !s.contains('\n')
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeRole {
    pub role_id: String,
    /// claude. A role of a retired host (codex, omp) is left out of the plan.
    pub host: String,
    pub purpose: String,
    #[serde(default)]
    pub read_only_intent: bool,
    /// The allowed-tools list written into the role file.
    #[serde(default)]
    pub tools: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillProjection {
    /// Installed skill name; also the projected directory name (REQ-03C-09).
    pub id: String,
    /// `source_url` of an entry in `.moai-cli/manifests/sources.json`.
    pub source_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_revision: Option<String>,
    /// claude (default: claude). A retired host (codex, omp) is filtered out; a list that held
    /// only retired hosts reads as claude.
    #[serde(default)]
    pub host_targets: Vec<String>,
}

/// A project skill (#2706 P2): its body comes from the profile's interview answers, not from
/// the request, so `project.yaml` stays the one source.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSkill {
    /// `prj-<name>`; also the skill directory name.
    pub id: String,
    /// claude (default: claude). A retired host (codex, omp) is filtered out; a list that held
    /// only retired hosts reads as claude.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// One line; the skill's `description`.
    pub purpose: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerationRequest {
    pub protocol_version: u32,
    /// en | ko (feeds the delegated agents rendering too).
    pub language: String,
    /// Repo-relative directory that must exist (agents_plan contract).
    pub workflow_reference: String,
    /// none | ignored | tracked (the personal-file opt-in, passed through).
    pub local_file: String,
    /// Portable workflow id; the generated directory name.
    pub workflow_id: String,
    #[serde(default)]
    pub native_roles: Vec<NativeRole>,
    #[serde(default)]
    pub skill_projections: Vec<SkillProjection>,
    /// Absent when empty, so a request without project skills digests as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_skills: Vec<ProjectSkill>,
    /// The choices the user picked for the AGENTS.md conflict (`agents::PICKS`), passed to the
    /// agents plan and apply unchanged. Absent when empty, so a request without picks digests
    /// as before (SPEC-20261119-agents-choices-step REQ-1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<String>,
}

/// The pick that leaves every conflicting file as it is and applies the rest (`agents::PICKS`).
const SKIP_CONFLICTS: &str = "skip-conflicts";

/// The detail of a row the pick `skip-conflicts` turned from a conflict into a skip; the agents
/// engine words its own rows the same way.
const SKIP_PICKED: &str = "skip-conflicts picked: the file is kept as it is";

/// The request asks for project agents and skills alone (the pick `harness-only`).
fn is_harness_only(r: &GenerationRequest) -> bool {
    r.picks.iter().any(|p| p == crate::agents::HARNESS_ONLY)
}

/// The request keeps the owned project agent and skill files it does not name (the pick
/// `keep-harness`, SPEC-20261127-update-old-manifest-way): they get no `remove` and no conflict
/// row, and the apply leaves them and their manifest lines as they are.
fn is_keep_harness(r: &GenerationRequest) -> bool {
    r.picks.iter().any(|p| p == crate::agents::KEEP_HARNESS)
}

fn project_skill_hosts(s: &ProjectSkill) -> Vec<String> {
    if s.hosts.is_empty() {
        vec!["claude".into()]
    } else {
        s.hosts.clone()
    }
}

/// Leaves the retired hosts out of a request (SPEC-20261121-remove-codex-project-layer REQ-8): a
/// native role of a retired host is dropped with one warning that echoes no value of the request,
/// and a host list is filtered the way a profile's is (a list that held only retired hosts reads
/// as claude, an empty one stays empty).
fn retire_request_hosts(active: &[&str], request: &mut GenerationRequest) -> Option<String> {
    let before = request.native_roles.len();
    request
        .native_roles
        .retain(|role| !crate::retired_hosts::retired(&role.host, active));
    for p in &mut request.skill_projections {
        crate::retired_hosts::retire_hosts(&mut p.host_targets, active);
    }
    for ps in &mut request.project_skills {
        crate::retired_hosts::retire_hosts(&mut ps.hosts, active);
    }
    let left_out = before - request.native_roles.len();
    (left_out > 0).then(|| {
        format!("{left_out} native role(s) {RETIRED_ROLES_NOTE} (codex or omp); no file is planned for them")
    })
}

/// The words of the plan warning that says native roles of a retired host were left out.
const RETIRED_ROLES_NOTE: &str = "name a retired host";

/// One planned file. The agents portion carries the `agents.rs` fields it produced;
/// generation files add their `source_refs` and kind tag.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerationFilePlan {
    pub path: String,
    /// create | merge | append | unchanged | conflict
    pub action: String,
    pub tracked_by_default: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rendered_sha256: Option<String>,
    #[serde(default)]
    pub source_refs: Vec<String>,
    /// agents:<section> | generation:workflow:<id> |
    /// generation:native-role:<host>:<role> | generation:skill-projection:<host>:<id>
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerationPlan {
    pub protocol_version: u32,
    pub request: GenerationRequest,
    pub target_binding: String,
    pub files: Vec<GenerationFilePlan>,
    /// Pass-through of the agents host_notes (CLAUDE.md family) plus generation
    /// warnings (read-only-intent, license gate).
    pub host_notes: Vec<String>,
    pub warnings: Vec<String>,
    /// The agents plan's `claude_shadow`: a CLAUDE.md that shadows AGENTS.md and does not
    /// import it. Not part of the plan digest, like the agents plan's own (REQ-5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_shadow: Option<ClaudeShadow>,
    pub plan_digest: String,
}

fn validate(r: &GenerationRequest) -> Result<()> {
    if r.protocol_version != 1
        || !(r.language == "en" || r.language == "ko")
        || !["none", "ignored", "tracked"].contains(&r.local_file.as_str())
        || !valid_skill_name(&r.workflow_id)
        || r.workflow_reference.trim().is_empty()
        || r.workflow_reference.len() > 256
    {
        return Err("invalid generation request; no values were logged".into());
    }
    // A refusal names the field and the limit and never a value of the request.
    for (field, len, limit) in [
        ("native_roles", r.native_roles.len(), MAX_ROLES),
        (
            "skill_projections",
            r.skill_projections.len(),
            MAX_PROJECTIONS,
        ),
        ("project_skills", r.project_skills.len(), MAX_PROJECTIONS),
    ] {
        if len > limit {
            return Err(format!(
                "invalid generation request: {field} has more than {limit} entries; no values were logged"
            ));
        }
    }
    for (i, role) in r.native_roles.iter().enumerate() {
        // A project role is named `prj-<name>` (leader design 6842177115, #2706): it never
        // shadows a user-layer `moai-*` agent, and a name without the prefix is refused. The
        // bare `prj-` fails `valid_skill_name` (no trailing `-`).
        let bad = if !valid_skill_name(&role.role_id) || !role.role_id.starts_with("prj-") {
            Some("role_id")
        } else if role.host != "claude" {
            Some("host")
        } else if !bounded_purpose(&role.purpose) {
            Some("purpose")
        } else if role.tools.len() > 32
            || !role
                .tools
                .iter()
                .all(|t| !t.is_empty() && t.len() <= 128 && !t.contains(char::is_whitespace))
        {
            Some("tools")
        } else {
            None
        };
        if let Some(field) = bad {
            return Err(format!(
                "invalid generation request: native_roles[{i}].{field} is not accepted; no values were logged"
            ));
        }
    }
    for p in &r.skill_projections {
        if valid_skill_name(&p.id) && skill_folder_name(&p.id).len() > SKILL_FOLDER_LIMIT {
            return Err(format!(
                "invalid generation request: skill_projections id is longer than the {SKILL_FOLDER_LIMIT}-character skill folder limit; no values were logged"
            ));
        }
        if !valid_skill_name(&p.id)
            || p.source_url.trim().is_empty()
            || p.source_url.len() > 2048
            || p.resolved_revision
                .as_ref()
                .is_some_and(|rev| !valid_revision(rev))
            || p.host_targets.iter().any(|h| h != "claude")
        {
            return Err("invalid generation request; no values were logged".into());
        }
    }
    let mut seen_ids = std::collections::BTreeSet::new();
    for (i, ps) in r.project_skills.iter().enumerate() {
        if !seen_ids.insert(ps.id.as_str())
            || ps
                .hosts
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != ps.hosts.len()
        {
            return Err("invalid generation request: a project skill id or host repeats".into());
        }
        if valid_skill_name(&ps.id)
            && ps.id.starts_with("prj-")
            && skill_folder_name(&ps.id).len() > SKILL_FOLDER_LIMIT
        {
            return Err(format!(
                "invalid generation request: project_skills[{i}].id is longer than the {SKILL_FOLDER_LIMIT}-character skill folder limit; no values were logged"
            ));
        }
        let bad = if !valid_skill_name(&ps.id) || !ps.id.starts_with("prj-") {
            Some("id")
        } else if !bounded_purpose(&ps.purpose) {
            Some("purpose")
        } else if ps.hosts.iter().any(|h| h != "claude") {
            Some("hosts")
        } else {
            None
        };
        if let Some(field) = bad {
            return Err(format!(
                "invalid generation request: project_skills[{i}].{field} is not accepted; no values were logged"
            ));
        }
        render_safe(&ps.purpose)?;
    }
    for role in &r.native_roles {
        render_safe(&role.purpose)?;
        render_safe(&role.role_id)?;
    }
    render_safe(&r.workflow_id)?;
    Ok(())
}

/// Reads `generation.json` as a Value. agents.rs owns the typed schema; the
/// generation side only rewrites keys the schema already knows.
fn manifest_value(root: &Path) -> Result<Value> {
    let path = root.join(manifest_rel(root));
    match fs::metadata(&path) {
        Ok(m) if !m.is_file() || m.len() > 262_144 => {
            Err("target is not a bounded regular file".into())
        }
        Ok(_) => {
            let bytes = fs::read(&path).map_err(|_| "target read failed".to_string())?;
            serde_json::from_slice(&bytes)
                .map_err(|_| "generation manifest unreadable; inspect before generating".into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Value::Null),
        Err(_) => Err("target metadata unavailable".into()),
    }
}

/// The recorded baseline digest of one generation file, from the manifest's
/// `owned_files` (entries tagged with a `generation:` section id).
fn generation_baseline(manifest: &Value, path: &str) -> Option<String> {
    manifest
        .get("owned_files")
        .and_then(Value::as_array)
        .and_then(|list| {
            list.iter()
                .find(|f| f.get("path").and_then(Value::as_str) == Some(path))
                .and_then(|f| f.get("baseline_sha256"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
}

/// License gate (REQ-03C-08): the source entry in `sources.json` must carry
/// `license.status: reviewed` for anything to reference it. Returns the attribution
/// pair (resolved revision, license note) when reviewed.
fn source_reviewed(root: &Path, source_url: &str) -> Result<Option<(String, String)>> {
    let path = crate::state_root::path(root, "manifests/sources.json");
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("target read failed".into()),
    };
    let manifest: Value = serde_json::from_slice(&bytes)
        .map_err(|_| "sources manifest unreadable; inspect before generating".to_string())?;
    for s in manifest
        .get("sources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if s.get("source_url").and_then(Value::as_str) == Some(source_url) {
            let status = s
                .get("license")
                .and_then(|l| l.get("status"))
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            if status != "reviewed" {
                return Ok(None);
            }
            let revision = s
                .get("resolved_revision")
                .and_then(Value::as_str)
                .unwrap_or("unpinned");
            let license = s
                .get("license")
                .and_then(|l| l.get("spdx"))
                .and_then(Value::as_str)
                .or_else(|| {
                    s.get("license")
                        .and_then(|l| l.get("evidence"))
                        .and_then(Value::as_str)
                })
                .unwrap_or("evidence recorded");
            return Ok(Some((revision.to_string(), license.to_string())));
        }
    }
    Ok(None)
}

/// The hosts a generation writes for. A request or a manifest entry of a retired host is left out.
pub const HOSTS: [&str; 1] = ["claude"];

fn render_workflow_skill(workflow_id: &str, language: &str) -> String {
    if language == "ko" {
        format!("# {id} 워크플로\n\n이 프로젝트 전용 워크플로입니다. 절차와 판단 기준은 `references/workflow.md`에 정리합니다.\n",
            id = workflow_id)
    } else {
        format!("# {id} workflow\n\nA project-specific workflow. Procedures and judgment notes live in `references/workflow.md`.\n",
            id = workflow_id)
    }
}

fn render_workflow_reference(workflow_id: &str, language: &str) -> String {
    if language == "ko" {
        format!("# {id} 절차\n\n1. 대상과 범위를 확인한다.\n2. 검증 가능한 완료 조건을 먼저 정의한다.\n3. 결과와 증거를 기록한다.\n",
            id = workflow_id)
    } else {
        format!("# {id} procedure\n\n1. Confirm the target and scope.\n2. Define a verifiable done condition first.\n3. Record the result and the evidence.\n",
            id = workflow_id)
    }
}

fn render_claude_role(role: &NativeRole) -> String {
    let tools = if role.tools.is_empty() {
        String::new()
    } else {
        format!("tools: {}\n", role.tools.join(", "))
    };
    format!(
        "---\nname: {id}\ndescription: {purpose}\n{tools}---\n\n{purpose}\n",
        id = role.role_id,
        purpose = role.purpose,
        tools = tools,
    )
}

/// A YAML double-quoted scalar: a purpose such as `Run tests: cargo test` keeps the
/// frontmatter valid (pre-audit 6854178087 N2). `render_safe` already refused line breaks.
fn yaml_quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The first component from `root` down to `rel` (the file included) that is a symbolic link,
/// if any. Writing or removing through it would act outside the project (pre-audit
/// 6854178087 B1, 6854760758 B1), so such a path is a conflict, never followed.
fn link_on_path(root: &Path, rel: &str) -> Option<String> {
    let mut at = root.to_path_buf();
    let mut shown = String::new();
    for part in Path::new(rel).components() {
        at.push(part);
        if !shown.is_empty() {
            shown.push('/');
        }
        shown.push_str(&part.as_os_str().to_string_lossy());
        match fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => return Some(shown),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
    None
}

/// The write step's re-check (SPEC-20261124-native-role-link-refusal REQ-6): a file of a kind that
/// is written below `.claude/` is refused when a symbolic link appeared on its path after the plan.
fn refuse_link_after_plan(root: &Path, kind: &str, path: &str) -> Result<()> {
    let guarded = kind.starts_with("generation:project-skill:")
        || kind.starts_with("generation:native-role:")
        || kind.starts_with("generation:skill-projection:");
    if !guarded {
        return Ok(());
    }
    match link_on_path(root, path) {
        Some(l) => Err(format!(
            "conflict in {path}: {l} became a symbolic link after the plan; nothing more applied"
        )),
        None => Ok(()),
    }
}

/// The generated kinds a plan removes when the request no longer names them
/// (SPEC-20261125-generation-empty-request REQ-1).
const UNREQUESTED_KINDS: [&str; 3] = [
    "generation:project-skill:",
    "generation:native-role:",
    "generation:skill-projection:",
];

/// The manifest kinds the request still names: its project skills, project agents and skill
/// projections, one per host.
fn requested_kinds(request: &GenerationRequest) -> Vec<String> {
    let skills = request.project_skills.iter().flat_map(|ps| {
        project_skill_hosts(ps)
            .into_iter()
            .map(move |h| format!("generation:project-skill:{h}:{}", ps.id))
    });
    let roles = request
        .native_roles
        .iter()
        .map(|r| format!("generation:native-role:{}:{}", r.host, r.role_id));
    let projections = request.skill_projections.iter().flat_map(|p| {
        let hosts: Vec<String> = if p.host_targets.is_empty() {
            vec!["claude".into()]
        } else {
            p.host_targets.clone()
        };
        hosts
            .into_iter()
            .map(move |h| format!("generation:skill-projection:{h}:{}", p.id))
    });
    skills.chain(roles).chain(projections).collect()
}

/// Whether `id` is one plain path piece: not empty, not `.` or `..`, no separator and not an
/// absolute path. The id of a manifest `kind` is text a tracked file carries, so it is checked
/// before it builds a path (SPEC-20261125-generation-empty-request REQ-3).
fn one_path_piece(id: &str) -> bool {
    let mut parts = Path::new(id).components();
    matches!(
        (parts.next(), parts.next()),
        (Some(std::path::Component::Normal(_)), None)
    ) && !id.contains(['/', '\\', '\0'])
}

/// Whether `rel` stays below `folder` once `.` and `..` are folded away: a `..` that climbs out
/// of the start, an absolute path and a path that folds to `folder` itself are all outside.
fn stays_below(rel: &str, folder: &str) -> bool {
    let mut folded: Vec<&std::ffi::OsStr> = Vec::new();
    for part in Path::new(rel).components() {
        match part {
            std::path::Component::Normal(c) => folded.push(c),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if folded.pop().is_none() {
                    return false;
                }
            }
            _ => return false,
        }
    }
    let inside: std::path::PathBuf = folded.iter().collect();
    inside.starts_with(folder) && inside != Path::new(folder)
}

/// The folder a manifest `kind` writes below; empty for a kind this tool does not know.
fn kind_folder(kind: &str) -> &'static str {
    if kind.starts_with("generation:native-role:") {
        ".claude/agents"
    } else if kind.starts_with("generation:project-skill:")
        || kind.starts_with("generation:skill-projection:")
    {
        ".claude/skills"
    } else {
        ""
    }
}

/// Whether a recorded `path` is one a manifest `kind` may name: it is one of the paths the kind
/// builds from its id, the id is one plain path piece, and the path stays below the kind's folder.
fn kind_names_path(kind: &str, path: &str) -> bool {
    named_paths(kind).iter().any(|n| n == path) && stays_below(path, kind_folder(kind))
}

/// The paths a manifest `kind` names: a recorded path is trusted only when it is one of these.
/// A Claude Code role also keeps the flat path an earlier version wrote
/// (SPEC-20261121-base-agents-user-folder); a skill and a projection also keep the path an
/// earlier version wrote without the folder prefix (SPEC-20261126-project-harness-namespace).
/// An id that is not one plain path piece names no path.
fn named_paths(kind: &str) -> Vec<String> {
    if let Some(rest) = kind.strip_prefix("generation:project-skill:") {
        return rest
            .split_once(':')
            .filter(|(_, id)| one_path_piece(id))
            .and_then(|(host, id)| {
                project_skill_path(host, id).map(|now| vec![now, former_skill_path(id)])
            })
            .unwrap_or_default();
    }
    if let Some(rest) = kind.strip_prefix("generation:native-role:") {
        return match rest.split_once(':') {
            Some(("claude", id)) if one_path_piece(id) => vec![
                format!(".claude/agents/moai/{id}.md"),
                format!(".claude/agents/{id}.md"),
            ],
            _ => Vec::new(),
        };
    }
    if let Some(rest) = kind.strip_prefix("generation:skill-projection:") {
        return rest
            .split_once(':')
            .filter(|(_, id)| one_path_piece(id))
            .map(|(_, id)| vec![skill_path(id), former_skill_path(id)])
            .unwrap_or_default();
    }
    Vec::new()
}

/// What a manifest `kind` names, for a conflict's detail.
fn kind_noun(kind: &str) -> &'static str {
    if kind.starts_with("generation:native-role:") {
        "role"
    } else if kind.starts_with("generation:skill-projection:") {
        "skill projection"
    } else {
        "skill"
    }
}

/// Where a project skill of `host` lives; `None` for a host this tool does not write.
fn project_skill_path(host: &str, id: &str) -> Option<String> {
    match host {
        "claude" => Some(skill_path(id)),
        _ => None,
    }
}

/// The project skill body (#2706 P2): the profile's interview answers, one line each; an answer
/// recorded with `source: default` (an axis left unanswered) is never written.
/// The profile a project skill is built from, in the folder that is actually read (the delta
/// audit's N2) (#2725 S2b).
fn project_profile_rel(root: &Path) -> String {
    crate::profile::read_rel(root)
}

/// The project skill that is built from the `run_check` answer (SPEC-20261128-run-check-recipe).
pub(crate) const VERIFY_SKILL: &str = "prj-verify";

/// The `run_check` answers that name something to run: `none` ("not yet") and an answer left at
/// its default name nothing.
pub(crate) fn run_checks(profile: &crate::Profile) -> Vec<String> {
    profile
        .decisions
        .iter()
        .filter(|d| d.id == "run_check" && d.source != "default" && d.value != "none")
        .map(|d| d.value.clone())
        .collect()
}

fn render_project_skill(
    skill: &ProjectSkill,
    language: &str,
    profile: &crate::Profile,
    source: &str,
) -> Result<String> {
    let ko = language == "ko";
    let answer = |id: &str| {
        profile
            .decisions
            .iter()
            .filter(|d| d.id == id && d.source != "default")
            .map(|d| d.value.clone())
            .collect::<Vec<_>>()
    };
    let run_checks = run_checks(profile);
    if skill.id == VERIFY_SKILL && run_checks.is_empty() {
        return Err(
            "prj-verify needs a run_check answer that names a command or a way to run the app; \
             the profile holds none"
                .into(),
        );
    }
    let sections: [(&str, &str, &str); 6] = [
        ("test_command", "Run the tests", "시험 실행"),
        ("build_command", "Build", "빌드"),
        ("run_check", "Run the app and check it", "앱을 돌려 확인"),
        (
            "review_blocks",
            "Review always stops",
            "리뷰에서 항상 막는 것",
        ),
        (
            "protected",
            "Never change without asking first",
            "먼저 묻지 않고 바꾸지 않는 것",
        ),
        ("done", "Done means", "끝났다는 기준"),
    ];
    let mut body = if ko {
        format!("# {}\n\n`/moai project` 인터뷰 답으로 만든 프로젝트 스킬이다. 원본은 `{source}`이다.\n", skill.id)
    } else {
        format!("# {}\n\nProject skill built from the `/moai project` interview answers; the source is `{source}`.\n", skill.id)
    };
    for (id, en, kr) in sections {
        let values = if id == "run_check" {
            run_checks.clone()
        } else {
            answer(id)
        };
        for value in values {
            render_safe(&value)?;
            body.push_str(&format!("\n- {}: {value}", if ko { kr } else { en }));
        }
    }
    if !run_checks.is_empty() {
        body.push_str(if ko {
            "\n\n테스트와 빌드 뒤에 돌린다. 명령, 종료 코드와 본 것을 증거로 남기고, 시작할 수 없으면 통과가 아니라 `blocked` 로 남긴다."
        } else {
            "\n\nRun it after the tests and the build. Record the command, its exit code and what you saw as the evidence; when it cannot start, record `blocked`, never a pass."
        });
    }
    body.push('\n');
    Ok(format!(
        "---\nname: {name}\ndescription: {desc}\n---\n\n{body}",
        name = skill_folder_name(&skill.id),
        desc = yaml_quoted(&skill.purpose),
    ))
}

fn render_projection_skill(
    projection: &SkillProjection,
    language: &str,
    source: &(String, String),
) -> Result<String> {
    let attribution = format!(
        "source: {} @ {} (license: {})",
        projection.source_url, source.0, source.1
    );
    render_safe(&attribution)?;
    let body = if language == "ko" {
        format!("# {id} 참조\n\n이 파일은 외부 skill을 복제하지 않고 참조만 기록합니다.\n{attribution}\n",
            id = projection.id)
    } else {
        format!("# {id} reference\n\nThis file references an external skill without copying it.\n{attribution}\n",
            id = projection.id)
    };
    Ok(format!(
        "---\nname: {name}\ndescription: {desc}\n---\n\n{body}",
        name = skill_folder_name(&projection.id),
        desc = if language == "ko" {
            "외부 skill 참조 기록"
        } else {
            "external skill reference record"
        },
    ))
}

fn plan_digest(p: &GenerationPlan) -> String {
    digest(
        &serde_json::to_vec(&(
            p.protocol_version,
            &p.request,
            &p.target_binding,
            &p.files,
            &p.host_notes,
            &p.warnings,
        ))
        .expect("typed plan"),
    )
}

fn file_from_agents(f: &FilePlan) -> GenerationFilePlan {
    GenerationFilePlan {
        path: f.path.clone(),
        action: f.action.clone(),
        tracked_by_default: f.tracked_by_default,
        expected_sha256: f.expected_sha256.clone(),
        baseline_sha256: f.baseline_sha256.clone(),
        rendered_sha256: f.rendered_sha256.clone(),
        source_refs: Vec::new(),
        kind: Some(format!(
            "agents:{}",
            f.section_id.clone().unwrap_or_else(|| "personal".into())
        )),
        detail: f.detail.clone(),
    }
}

fn three_way_action(
    baseline: Option<&str>,
    current_digest: Option<&str>,
    rendered_digest: &str,
) -> &'static str {
    match decide(baseline, current_digest, Some(rendered_digest)) {
        Decision::KeepCurrent => "unchanged",
        Decision::Apply => "merge",
        Decision::Conflict => "conflict",
    }
}

/// The create/merge refinement of an Apply decision: no current bytes means create.
fn is_create(current: Option<&Vec<u8>>) -> bool {
    current.is_none()
}

/// `generation-plan`: the read-only judgment (REQ-03C-01). The agents portion is the
/// public `agents_plan`; nothing is written.
/// Canonical `workflow_reference` form: exactly one trailing slash. The recorded
/// configuration and the existing golden AGENTS.md renders carry the slash, and
/// `agents.rs` (untouched here) embeds the value verbatim — so the two spellings of
/// one meaning are normalized to the slash-terminated form before planning (Issue
/// #2095). A canonical request renders byte-identically to before.
fn normalize_workflow_reference(raw: &str) -> String {
    format!("{}/", raw.trim_end_matches('/'))
}

/// The canonical `workflow_reference` names a directory this request's own apply writes:
/// `.moai-cli/workflows/` or `.moai-cli/workflows/<workflow_id>/` (#2274, REQ-1). Only then
/// may the agents plan skip its "directory exists" check; any other reference keeps it.
fn reference_is_own_output(root: &Path, request: &GenerationRequest) -> bool {
    let base = format!("{}/workflows/", crate::state_root::dir(root));
    request.workflow_reference == base
        || request.workflow_reference == format!("{base}{}/", request.workflow_id)
}

pub fn generation_plan(root: &Path, request: GenerationRequest) -> Result<GenerationPlan> {
    generation_plan_in(&HOSTS, root, request)
}

/// [`generation_plan`] for a place whose active hosts are `active`: a recorded file of a retired
/// host plans no conflict and no removal.
pub fn generation_plan_in(
    active: &[&str],
    root: &Path,
    request: GenerationRequest,
) -> Result<GenerationPlan> {
    let mut request = request;
    request.workflow_reference = normalize_workflow_reference(&request.workflow_reference);
    let retired_note = retire_request_hosts(active, &mut request);
    plan_filtered(active, root, request, retired_note)
}

/// The plan of a request the retired hosts are already left out of. `retired_note` is the one
/// warning that says so; apply passes the one its plan carries, so the plan it re-derives is the
/// plan it was handed.
fn plan_filtered(
    active: &[&str],
    root: &Path,
    request: GenerationRequest,
    retired_note: Option<String>,
) -> Result<GenerationPlan> {
    validate(&request)?;
    let root = root
        .canonicalize()
        .map_err(|_| "project directory unavailable")?;
    let agents_request = AgentsRequest {
        protocol_version: 1,
        language: request.language.clone(),
        workflow_reference: request.workflow_reference.clone(),
        local_file: request.local_file.clone(),
        picks: request.picks.clone(),
    };
    let agents = agents_plan_for(
        &root,
        agents_request.clone(),
        reference_is_own_output(&root, &request),
    )?;
    let manifest = manifest_value(&root)?;
    // The pick `harness-only` (SPEC-20261120-project-harness-research revision 2) asks for the
    // requested project agents and skills alone: the files of the agents engine, the workflow
    // files and the removal of skills the request does not name are all left out of the plan.
    // The engine still gets the pick and plans each of its files as `skip`, so the apply leaves
    // their bytes alone; only its manifest line is kept here.
    let harness_only = is_harness_only(&request);
    let manifest_path = manifest_rel(&root);
    let mut files: Vec<GenerationFilePlan> = agents
        .files
        .iter()
        .filter(|f| !harness_only || f.path == manifest_path)
        .map(file_from_agents)
        .collect();
    let mut warnings: Vec<String> = if harness_only {
        Vec::new()
    } else {
        agents.warnings.clone()
    };
    warnings.extend(retired_note);
    let host_notes: Vec<String> = if harness_only {
        Vec::new()
    } else {
        agents.host_notes.clone()
    };

    // Portable workflow (REQ-03C-01: one workflow per request).
    let workflow_rel = crate::state_root::rel(
        &root,
        &format!("workflows/{}/SKILL.md", request.workflow_id),
    );
    let workflow_ref_rel = crate::state_root::rel(
        &root,
        &format!("workflows/{}/references/workflow.md", request.workflow_id),
    );
    let rendered_skill = render_workflow_skill(&request.workflow_id, &request.language);
    let rendered_ref = render_workflow_reference(&request.workflow_id, &request.language);
    for (rel, rendered) in [
        (&workflow_rel, rendered_skill),
        (&workflow_ref_rel, rendered_ref),
    ]
    .into_iter()
    .filter(|_| !harness_only)
    {
        let current = fs::read(root.join(rel)).ok();
        let baseline = generation_baseline(&manifest, rel);
        let rendered_digest = digest(rendered.as_bytes());
        let action = three_way_action(
            baseline.as_deref(),
            current.as_deref().map(digest).as_deref(),
            &rendered_digest,
        );
        let action = if action == "merge" && is_create(current.as_ref()) {
            "create"
        } else {
            action
        };
        files.push(GenerationFilePlan {
            path: rel.into(),
            action: action.into(),
            tracked_by_default: true,
            expected_sha256: current.as_deref().map(digest),
            baseline_sha256: baseline,
            rendered_sha256: Some(rendered_digest),
            source_refs: Vec::new(),
            kind: Some(format!("generation:workflow:{}", request.workflow_id)),
            detail: None,
        });
    }

    // Native roles (REQ-03C-05/06): nothing under .claude/agents/ is planned when the request
    // lists no roles.
    for role in &request.native_roles {
        let rel = format!(".claude/agents/moai/{}.md", role.role_id);
        let rendered = render_claude_role(role);
        // SPEC-20261124-native-role-link-refusal REQ-1: a link on the path is a conflict and is
        // never read or written through, as for the project skills below.
        let link = link_on_path(&root, &rel);
        let current = if link.is_some() {
            None
        } else {
            fs::read(root.join(&rel)).ok()
        };
        let baseline = generation_baseline(&manifest, &rel);
        let rendered_digest = digest(rendered.as_bytes());
        let action = if link.is_some() {
            "conflict"
        } else {
            let decided = three_way_action(
                baseline.as_deref(),
                current.as_deref().map(digest).as_deref(),
                &rendered_digest,
            );
            if decided == "merge" && is_create(current.as_ref()) {
                "create"
            } else {
                decided
            }
        };
        files.push(GenerationFilePlan {
            path: rel,
            action: action.into(),
            tracked_by_default: false,
            expected_sha256: current.as_deref().map(digest),
            baseline_sha256: baseline,
            rendered_sha256: Some(rendered_digest),
            source_refs: Vec::new(),
            kind: Some(format!(
                "generation:native-role:{}:{}",
                role.host, role.role_id
            )),
            detail: link.map(|l| {
                format!("{l} is a symbolic link; a native role file is never written through it")
            }),
        });
    }

    // Skill projections (REQ-03C-08/09): license gate first, attribution rendered.
    for p in &request.skill_projections {
        let hosts: Vec<String> = if p.host_targets.is_empty() {
            vec!["claude".into()]
        } else {
            p.host_targets.clone()
        };
        let Some(source) = source_reviewed(&root, &p.source_url)? else {
            warnings.push(format!(
                "source {} is not license-reviewed; projection {} is not planned",
                p.source_url, p.id
            ));
            continue;
        };
        let rendered = render_projection_skill(p, &request.language, &source)?;
        let rendered_digest = digest(rendered.as_bytes());
        for host in &hosts {
            let rel = skill_path(&p.id);
            let dest_dir = root
                .join(&rel)
                .parent()
                .expect("projection parent")
                .to_path_buf();
            // SPEC-20261124-native-role-link-refusal REQ-4: a link on the path is a conflict and
            // is never read or written through, as for the project skills below.
            let link = link_on_path(&root, &rel);
            let current = if link.is_some() {
                None
            } else {
                fs::read(root.join(&rel)).ok()
            };
            let baseline = generation_baseline(&manifest, &rel);
            // REQ-03C-09: an existing skill directory without a recorded baseline is
            // a conflict — MoAI never claims a directory it did not project before.
            let unclaimed = baseline.is_none()
                && (current.is_some() || fs::symlink_metadata(&dest_dir).is_ok());
            let action = if link.is_some() || unclaimed {
                "conflict"
            } else {
                let decided = three_way_action(
                    baseline.as_deref(),
                    current.as_deref().map(digest).as_deref(),
                    &rendered_digest,
                );
                if decided == "merge" && is_create(current.as_ref()) {
                    "create"
                } else {
                    decided
                }
            };
            files.push(GenerationFilePlan {
                path: rel,
                action: action.into(),
                tracked_by_default: false,
                expected_sha256: current.as_deref().map(digest),
                baseline_sha256: baseline,
                rendered_sha256: Some(rendered_digest.clone()),
                source_refs: vec![p.source_url.clone()],
                kind: Some(format!("generation:skill-projection:{}:{}", host, p.id)),
                detail: match (&link, unclaimed) {
                    (Some(l), _) => Some(format!(
                        "{l} is a symbolic link; a skill projection is never written through it"
                    )),
                    (None, true) => {
                        Some("existing skill directory without a manifest baseline".to_string())
                    }
                    (None, false) => None,
                },
            });
        }
    }

    // Project skills (#2706 P2): one file per host at the host's own skill folder, body from
    // the profile; an existing folder without a recorded baseline is never claimed.
    if !request.project_skills.is_empty() {
        let (profile, _) = read_profile(&root)?;
        for ps in &request.project_skills {
            let rendered =
                render_project_skill(ps, &request.language, &profile, &project_profile_rel(&root))?;
            let rendered_digest = digest(rendered.as_bytes());
            for host in project_skill_hosts(ps) {
                let rel = project_skill_path(&host, &ps.id).ok_or("unknown skill host")?;
                let dest_dir = root
                    .join(&rel)
                    .parent()
                    .expect("skill parent")
                    .to_path_buf();
                let link = link_on_path(&root, &rel);
                let current = if link.is_some() {
                    None
                } else {
                    fs::read(root.join(&rel)).ok()
                };
                let baseline = generation_baseline(&manifest, &rel);
                let unclaimed = baseline.is_none()
                    && (current.is_some() || fs::symlink_metadata(&dest_dir).is_ok());
                let action = if link.is_some() || unclaimed {
                    "conflict"
                } else {
                    let decided = three_way_action(
                        baseline.as_deref(),
                        current.as_deref().map(digest).as_deref(),
                        &rendered_digest,
                    );
                    if decided == "merge" && is_create(current.as_ref()) {
                        "create"
                    } else {
                        decided
                    }
                };
                files.push(GenerationFilePlan {
                    path: rel,
                    action: action.into(),
                    tracked_by_default: true,
                    expected_sha256: current.as_deref().map(digest),
                    baseline_sha256: baseline,
                    rendered_sha256: Some(rendered_digest.clone()),
                    source_refs: vec![project_profile_rel(&root)],
                    kind: Some(format!("generation:project-skill:{host}:{}", ps.id)),
                    detail: match (&link, unclaimed) {
                        (Some(l), _) => Some(format!(
                            "{l} is a symbolic link; a project skill is never written through it"
                        )),
                        (None, true) => {
                            Some("existing skill directory without a manifest baseline".to_string())
                        }
                        (None, false) => None,
                    },
                });
            }
        }
    }

    // Project skills, project agents (native roles) and skill projections no longer requested
    // (#2706 P2b; SPEC-20261125-generation-empty-request): a file this tool wrote and nobody
    // edited is planned `remove` (apply keeps its bytes in the receipt first); an edited one is a
    // conflict and stays. A recorded file that is already gone only leaves the list.
    let requested: Vec<String> = requested_kinds(&request);
    let owned: Vec<(String, String, String)> = manifest
        .get("owned_files")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|f| {
                    let kind = f.get("section_id")?.as_str()?;
                    if !UNREQUESTED_KINDS.iter().any(|k| kind.starts_with(k)) {
                        return None;
                    }
                    Some((
                        kind.to_string(),
                        f.get("path")?.as_str()?.to_string(),
                        f.get("baseline_sha256")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    // The pick `keep-harness` leaves the owned files the request does not name as they are
    // (SPEC-20261127-update-old-manifest-way REQ-5): a manifest without a recorded request cannot
    // say what it still names.
    let keep_harness = is_keep_harness(&request);
    for (kind, rel, baseline) in owned.into_iter().filter(|_| !harness_only && !keep_harness) {
        // A file of a retired host: no conflict, no removal; the entry only leaves the manifest.
        if owned_entry_retired(&kind, active) {
            continue;
        }
        if requested.contains(&kind) || files.iter().any(|f| f.path == rel) {
            continue;
        }
        // Pre-audit 6854760758 B1: the recorded path is trusted only when it is the path the
        // kind names, and nothing on the way is a symbolic link; otherwise it is a conflict.
        let link = link_on_path(&root, &rel);
        let refused = if !kind_names_path(&kind, &rel) {
            Some(format!(
                "the recorded path is not the path of its {}; nothing removed",
                kind_noun(&kind)
            ))
        } else {
            link.map(|l| format!("{l} is a symbolic link; nothing removed through it"))
        };
        let current = if refused.is_some() {
            None
        } else {
            fs::read(root.join(&rel)).ok()
        };
        let edited = current.as_deref().is_some_and(|c| digest(c) != baseline);
        let detail = refused.or_else(|| {
            edited.then_some("no longer requested, but edited after generation; kept".to_string())
        });
        let project_skill = kind.starts_with("generation:project-skill:");
        files.push(GenerationFilePlan {
            path: rel,
            action: if detail.is_some() {
                "conflict"
            } else {
                "remove"
            }
            .into(),
            tracked_by_default: project_skill,
            expected_sha256: current.as_deref().map(digest),
            baseline_sha256: Some(baseline),
            rendered_sha256: None,
            source_refs: if project_skill {
                vec![project_profile_rel(&root)]
            } else {
                Vec::new()
            },
            kind: Some(kind),
            detail,
        });
    }

    // Claude Code roles an earlier version wrote flat at `.claude/agents/<id>.md`: the nested
    // copy replaces them (SPEC-20261121-base-agents-user-folder). A flat file nobody edited is
    // planned `remove` after the nested copy; an edited one is a conflict that stops the apply,
    // so its nested copy is not written either. Same checks as the project skills above.
    for role in request.native_roles.iter().filter(|r| r.host == "claude") {
        let flat = format!(".claude/agents/{}.md", role.role_id);
        let kind = format!("generation:native-role:claude:{}", role.role_id);
        let baseline = manifest
            .get("owned_files")
            .and_then(Value::as_array)
            .and_then(|list| {
                list.iter().find(|f| {
                    f.get("path").and_then(Value::as_str) == Some(flat.as_str())
                        && f.get("section_id").and_then(Value::as_str) == Some(kind.as_str())
                })
            })
            .and_then(|f| f.get("baseline_sha256")?.as_str().map(str::to_string));
        let Some(baseline) = baseline else {
            continue;
        };
        let refused = link_on_path(&root, &flat)
            .map(|l| format!("{l} is a symbolic link; nothing removed through it"));
        let current = if refused.is_some() {
            None
        } else {
            fs::read(root.join(&flat)).ok()
        };
        // SPEC-20261125-update-same-bytes-no-conflict REQ-1: bytes equal to the rendered nested
        // copy are a move, whatever older render the manifest recorded. Only a file that differs
        // from both the baseline and the new render was edited.
        let renders_same = current
            .as_deref()
            .is_some_and(|c| digest(c) == digest(render_claude_role(role).as_bytes()));
        let edited = !renders_same && current.as_deref().is_some_and(|c| digest(c) != baseline);
        let detail = refused.or_else(|| {
            edited.then_some(
                "earlier flat role file was edited after generation; kept, and its nested copy is not written"
                    .to_string(),
            )
        });
        files.push(GenerationFilePlan {
            path: flat,
            action: if detail.is_some() {
                "conflict"
            } else {
                "remove"
            }
            .into(),
            tracked_by_default: false,
            expected_sha256: current.as_deref().map(digest),
            baseline_sha256: Some(baseline),
            rendered_sha256: None,
            source_refs: Vec::new(),
            kind: Some(kind),
            detail,
        });
    }

    // Skills and skill projections an earlier version wrote at `.claude/skills/<id>/SKILL.md`: the
    // prefixed copy replaces them (SPEC-20261126-project-harness-namespace). Only a file the
    // generation record owns at that path is planned: `remove` after the new copy when its bytes
    // are the recorded ones, `conflict` for it and for the new copy when it was edited. A skill
    // folder the record does not own is never touched and has no row. An entry whose kind the
    // request no longer names is the block above's.
    for kind in requested.iter().filter(|k| {
        k.starts_with("generation:project-skill:claude:")
            || k.starts_with("generation:skill-projection:claude:")
    }) {
        let Some(id) = [
            "generation:project-skill:claude:",
            "generation:skill-projection:claude:",
        ]
        .iter()
        .find_map(|p| kind.strip_prefix(p)) else {
            continue;
        };
        let former = former_skill_path(id);
        if files.iter().any(|f| f.path == former) {
            continue;
        }
        let baseline = manifest
            .get("owned_files")
            .and_then(Value::as_array)
            .and_then(|list| {
                list.iter().find(|f| {
                    f.get("path").and_then(Value::as_str) == Some(former.as_str())
                        && f.get("section_id").and_then(Value::as_str) == Some(kind.as_str())
                })
            })
            .and_then(|f| f.get("baseline_sha256")?.as_str().map(str::to_string));
        let Some(baseline) = baseline else {
            continue;
        };
        let new = skill_path(id);
        let Some(new_row) = files
            .iter()
            .position(|f| f.path == new && f.kind.as_deref() == Some(kind.as_str()))
        else {
            continue;
        };
        let refused = link_on_path(&root, &former)
            .map(|l| format!("{l} is a symbolic link; nothing removed through it"));
        let current = if refused.is_some() {
            None
        } else {
            fs::read(root.join(&former)).ok()
        };
        // Bytes equal to the rendered new copy are a move, whatever older render the manifest
        // recorded; only a file that differs from both was edited.
        let renders_same = current
            .as_deref()
            .is_some_and(|c| files[new_row].rendered_sha256.as_deref() == Some(digest(c).as_str()));
        let edited = !renders_same && current.as_deref().is_some_and(|c| digest(c) != baseline);
        let detail = refused.or_else(|| {
            edited.then_some(
                "earlier skill file was edited after generation; kept, and its prefixed copy is not written"
                    .to_string(),
            )
        });
        if edited && files[new_row].action != "conflict" {
            files[new_row].action = "conflict".into();
            files[new_row].detail = Some(
                "the earlier skill file at the former path was edited; kept, so the new copy is not written"
                    .to_string(),
            );
        }
        let project_skill = kind.starts_with("generation:project-skill:");
        files.push(GenerationFilePlan {
            path: former,
            action: if detail.is_some() {
                "conflict"
            } else {
                "remove"
            }
            .into(),
            tracked_by_default: project_skill,
            expected_sha256: current.as_deref().map(digest),
            baseline_sha256: Some(baseline),
            rendered_sha256: None,
            source_refs: if project_skill {
                vec![project_profile_rel(&root)]
            } else {
                Vec::new()
            },
            kind: Some(kind.clone()),
            detail,
        });
    }

    // SPEC-20261125-update-same-bytes-no-conflict REQ-4 and REQ-5: `skip-conflicts` leaves every
    // conflicting file of this engine as it is (the agents engine does the same for its own
    // rows). A requested role or skill that moves to a new path is two rows of one kind, and
    // neither half happens alone: when one of them is a conflict, the earlier file is not removed
    // (SPEC-20261126-project-harness-namespace REQ-4) and the new copy is not written, so a
    // project neither loses a generated file nor holds two of one.
    if request.picks.iter().any(|p| p == SKIP_CONFLICTS) {
        // Read before the loop turns the conflicts into skips.
        let held: Vec<String> = files
            .iter()
            .filter(|f| f.action == "conflict")
            .filter_map(|f| f.kind.clone())
            .filter(|k| requested.contains(k))
            .collect();
        for f in files.iter_mut() {
            let kind = f.kind.as_deref().unwrap_or("");
            if !kind.starts_with("generation:") {
                continue;
            }
            if f.action == "conflict" {
                let why = f.detail.take().unwrap_or_else(|| "conflict".into());
                f.action = "skip".into();
                f.detail = Some(format!("{SKIP_PICKED} ({why})"));
            } else if f.action != "unchanged" && held.iter().any(|k| k == kind) {
                let why = if f.action == "remove" {
                    "its copy at the new path is not written, so this earlier file is kept"
                } else {
                    "the earlier file is kept, so its copy at the new path is not written"
                };
                f.action = "skip".into();
                f.detail = Some(format!("{SKIP_PICKED} ({why})"));
            }
        }
    }

    let binding = digest(root.to_str().ok_or("non UTF-8 project path")?.as_bytes());
    let mut plan = GenerationPlan {
        protocol_version: 1,
        request,
        target_binding: binding,
        files,
        host_notes,
        warnings,
        claude_shadow: agents.claude_shadow.clone(),
        plan_digest: String::new(),
    };
    // #2936 Q3 B: the manifest line from the agents plan knows nothing of the generation
    // entries this apply records, so it is decided again here: `unchanged` only when every
    // other file is and the amended bytes equal the manifest on disk.
    let manifest_rel = manifest_rel(&root);
    if let Some(line) = plan
        .files
        .iter()
        .position(|f| f.path == manifest_rel && f.action != "create")
    {
        let others_unchanged = plan
            .files
            .iter()
            .all(|f| f.path == manifest_rel || matches!(f.action.as_str(), "unchanged" | "skip"));
        let same = others_unchanged && {
            let mut value = crate::agents::predicted_manifest_value(
                active,
                &root,
                &agents_request,
                &agents.files,
            )?;
            let (profile, profile_bytes) = read_profile(&root)?;
            record_generation(&mut value, &plan, &profile, &profile_bytes, &manifest);
            let disk = read_opt(&root.join(&manifest_rel))?;
            disk.is_some() && crate::agents::amended_manifest_bytes(value) == disk
        };
        plan.files[line].action = if same { "unchanged" } else { "merge" }.into();
    }
    plan.plan_digest = plan_digest(&plan);
    Ok(plan)
}

/// Recovers the rendered text for one generation file from the plan request.
fn rendered_text_for(root: &Path, p: &GenerationPlan, f: &GenerationFilePlan) -> Result<String> {
    let kind = f.kind.as_deref().unwrap_or("");
    if let Some(_id) = kind.strip_prefix("generation:workflow:") {
        if f.path.ends_with("SKILL.md") {
            return Ok(render_workflow_skill(
                &p.request.workflow_id,
                &p.request.language,
            ));
        }
        return Ok(render_workflow_reference(
            &p.request.workflow_id,
            &p.request.language,
        ));
    }
    if let Some(rest) = kind.strip_prefix("generation:native-role:") {
        let Some((host, role_id)) = rest.split_once(':') else {
            return Err("unknown planned path".into());
        };
        let role = p
            .request
            .native_roles
            .iter()
            .find(|r| r.role_id == role_id && r.host == host)
            .ok_or("unknown planned path")?;
        return match host {
            "claude" => Ok(render_claude_role(role)),
            _ => Err("unknown planned path".into()),
        };
    }
    if let Some(rest) = kind.strip_prefix("generation:project-skill:") {
        let Some((host, id)) = rest.split_once(':') else {
            return Err("unknown planned path".into());
        };
        let skill = p
            .request
            .project_skills
            .iter()
            .find(|s| s.id == id && project_skill_hosts(s).iter().any(|h| h == host))
            .ok_or("unknown planned path")?;
        let (profile, _) = read_profile(root)?;
        return render_project_skill(
            skill,
            &p.request.language,
            &profile,
            &project_profile_rel(root),
        );
    }
    if let Some(rest) = kind.strip_prefix("generation:skill-projection:") {
        let Some((host, id)) = rest.split_once(':') else {
            return Err("unknown planned path".into());
        };
        let projection = p
            .request
            .skill_projections
            .iter()
            .find(|sp| sp.id == id)
            .ok_or("unknown planned path")?;
        let hosts: Vec<String> = if projection.host_targets.is_empty() {
            vec!["claude".into()]
        } else {
            projection.host_targets.clone()
        };
        if !hosts.iter().any(|h| h == host) {
            return Err("unknown planned path".into());
        }
        let source =
            source_reviewed(root, &projection.source_url)?.ok_or("unknown planned path")?;
        return render_projection_skill(projection, &p.request.language, &source);
    }
    Err("unknown planned path".into())
}

/// Removes one generated file the plan marked `remove` (#2706 P2b): only while its bytes still
/// equal the plan's, after saving them in the receipt (so `apply-recover` restores it), then the
/// folders it leaves empty, up to the project root. A file already gone is recorded and skipped.
fn remove_owned(
    root: &Path,
    request_id: &str,
    f: &GenerationFilePlan,
    receipt: &mut Receipt,
) -> Result<()> {
    let path_abs = root.join(&f.path);
    let before = read_opt(&path_abs)?;
    if before.as_deref().map(digest) != f.expected_sha256 {
        receipt.status = "partial".into();
        receipt.entry(
            &f.path,
            "remove",
            before.as_deref().map(digest).as_deref(),
            None,
            false,
            Some("target changed since plan".into()),
        );
        let _ = receipt.save(root);
        return Err(format!(
            "partial apply: failed at {}: target changed since plan",
            f.path
        ));
    }
    let Some(bytes) = before else {
        receipt.entry(
            &f.path,
            "remove",
            None,
            None,
            false,
            Some("already gone".into()),
        );
        return Ok(());
    };
    save_before_bytes(root, request_id, &f.path, &bytes)?;
    fs::remove_file(&path_abs).map_err(|_| format!("remove failed: {}", f.path))?;
    if let Some(dir) = path_abs.parent() {
        // The folders this removal emptied go, up to the project root (#2936 R-C).
        crate::apply::prune_empty_dirs(dir, root);
    }
    receipt.entry(&f.path, "remove", Some(&digest(&bytes)), None, true, None);
    Ok(())
}

/// The manifest step of `generation-apply`'s hook: records the generation baselines and the
/// profile linkage on the value `agents_apply` is about to publish. Only keys the agents.rs
/// schema already knows are touched (agents_apply re-decodes the typed schema). The plan uses
/// it too, to tell whether the manifest bytes would move (#2936 Q3 B).
fn record_generation(
    manifest: &mut Value,
    p: &GenerationPlan,
    profile: &crate::Profile,
    profile_bytes: &[u8],
    previous: &Value,
) {
    let Some(map) = manifest.as_object_mut() else {
        return;
    };
    let list = map
        .entry("owned_files")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .expect("owned_files array");
    // Under `keep-harness` the entries stay where they are and a row rewrites its own entry in
    // place, so the kept project entries and the managed ones keep their order and an unchanged
    // plan predicts the manifest bytes already on disk (SPEC-20261127-update-old-manifest-way).
    let in_place = is_keep_harness(&p.request);
    list.retain(|f| {
        if in_place {
            return true;
        }
        let path = f.get("path").and_then(Value::as_str).unwrap_or("");
        // A `skip` row keeps the entry it already has.
        !p.files.iter().any(|pf| {
            pf.action != "skip"
                && pf
                    .kind
                    .as_deref()
                    .is_some_and(|k| k.starts_with("generation:"))
                && pf.path == path
        })
    });
    for f in &p.files {
        let Some(kind) = &f.kind else {
            continue;
        };
        if !kind.starts_with("generation:") || matches!(f.action.as_str(), "conflict" | "skip") {
            continue;
        }
        // A `remove` plan carries no rendered digest, so it never re-enters the list.
        let Some(rendered) = &f.rendered_sha256 else {
            continue;
        };
        let entry = json!({
            "path": f.path,
            // The bare kind (#2109) is the primary discriminator; the
            // generation:… section_id tag stays for readers of manifests
            // written before the kind field existed.
            "kind": kind.strip_prefix("generation:").and_then(|rest| {
                rest.split(':').next()
            }),
            "section_id": kind,
            "baseline_sha256": rendered,
        });
        let at = in_place
            .then(|| {
                list.iter()
                    .position(|e| e.get("path").and_then(Value::as_str) == Some(f.path.as_str()))
            })
            .flatten();
        match at {
            Some(i) => list[i] = entry,
            None => list.push(entry),
        }
    }
    // SPEC-20261125-generation-request-record: the project agents and skills this apply built
    // are recorded as the request's own lists, so a later plan from the stored state can rebuild
    // them. A request with none leaves no key, so such a manifest reads as it did before. A
    // request for the harness alone is recorded the same way when it names agents or skills (it
    // builds them), and says nothing about an earlier record when it names none.
    let r = &p.request;
    let harness_only = is_harness_only(r);
    let names_none =
        r.native_roles.is_empty() && r.skill_projections.is_empty() && r.project_skills.is_empty();
    // A request that keeps the files it does not name says nothing about the record: it does not
    // know what the record would hold for them (SPEC-20261127-update-old-manifest-way REQ-8).
    if !is_keep_harness(r) {
        if names_none {
            if !harness_only {
                map.remove(RECORD_KEY);
            }
        } else {
            map.insert(
                RECORD_KEY.into(),
                json!({
                    "native_roles": r.native_roles,
                    "skill_projections": r.skill_projections,
                    "project_skills": r.project_skills,
                }),
            );
        }
    }
    // A request for the harness alone says nothing about the files the linkage vouches for: the
    // workflow id and the interview revision are carried by the engine, and the profile digest
    // goes back to the one the last full generation recorded.
    if harness_only {
        if let Some(old) = previous.get("profile_sha256") {
            map.insert("profile_sha256".into(), old.clone());
        }
        return;
    }
    map.insert("workflow_id".into(), json!(p.request.workflow_id));
    map.insert(
        "interview_revision".into(),
        json!(profile.interview_revision),
    );
    map.insert("profile_sha256".into(), json!(digest(profile_bytes)));
}

/// The manifest key that holds the recorded project agent and skill request.
pub const RECORD_KEY: &str = "generation_request";

/// The native roles, skill projections and project skills of a recorded request.
pub type RecordedLists = (Vec<NativeRole>, Vec<SkillProjection>, Vec<ProjectSkill>);

/// The three lists a record holds, always all three, in the order `record_generation` writes them.
const RECORD_LISTS: [&str; 3] = ["native_roles", "skill_projections", "project_skills"];

/// The project agents and skills a generation apply recorded: `Ok(None)` when the manifest has
/// no record, and an `Err` that is a question for the user when the record cannot be read, so a
/// plan never rebuilds from a guess. A record is read only when it is exactly what
/// `record_generation` writes: an object of the three lists, each an array, with no other key and
/// at least one entry. A smaller shape (an empty object, a list missing, a key nothing writes, or
/// three empty lists) would read as a smaller request, and the plan would remove the files the
/// missing part made; an empty request is written as no key at all.
pub fn recorded_request_lists(manifest: &Value) -> Result<Option<RecordedLists>> {
    let Some(record) = manifest.get(RECORD_KEY) else {
        return Ok(None);
    };
    let unreadable = || {
        "the recorded project agent and skill request is unreadable; regenerate them through /moai project".to_string()
    };
    let whole = record.as_object().is_some_and(|map| {
        map.len() == RECORD_LISTS.len()
            && RECORD_LISTS
                .iter()
                .all(|key| map.get(*key).is_some_and(Value::is_array))
    });
    if !whole {
        return Err(unreadable());
    }
    let list = |key: &str| record[key].clone();
    let roles: Vec<NativeRole> =
        serde_json::from_value(list(RECORD_LISTS[0])).map_err(|_| unreadable())?;
    let projections: Vec<SkillProjection> =
        serde_json::from_value(list(RECORD_LISTS[1])).map_err(|_| unreadable())?;
    let skills: Vec<ProjectSkill> =
        serde_json::from_value(list(RECORD_LISTS[2])).map_err(|_| unreadable())?;
    if roles.is_empty() && projections.is_empty() && skills.is_empty() {
        return Err(unreadable());
    }
    Ok(Some((roles, projections, skills)))
}

/// `generation-apply` (REQ-03C-03/04/11): re-plans the whole request and refuses any
/// drift, applies the agents portion through the `agents_apply` engine with its own
/// freshly computed digest, publishes the generation files with the 01-B engine from
/// its hook, and records the generation baselines plus `workflow_id`,
/// `interview_revision` and `profile_sha256` in the one `generation.json` publish that
/// comes last (#2114). A mid-sequence failure reports `partial apply` with what landed
/// and leaves the previous manifest in place.
pub fn generation_apply(
    root: &Path,
    p: GenerationPlan,
    confirmed: &str,
    permission: &str,
) -> Result<Value> {
    generation_apply_in(&HOSTS, root, p, confirmed, permission)
}

/// [`generation_apply`] for a place whose active hosts are `active`: the manifest it publishes
/// drops the recorded entries of a retired host and leaves their files alone.
pub fn generation_apply_in(
    active: &[&str],
    root: &Path,
    p: GenerationPlan,
    confirmed: &str,
    permission: &str,
) -> Result<Value> {
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    // Same canonical form at the apply entry: an old plan recorded before #2095 with
    // the raw spelling then fails the digest re-check and must re-preview.
    let mut p = p;
    p.request.workflow_reference = normalize_workflow_reference(&p.request.workflow_reference);
    let retired_note = p
        .warnings
        .iter()
        .find(|w| w.contains(RETIRED_ROLES_NOTE))
        .cloned();
    let current = plan_filtered(active, root, p.request.clone(), retired_note)?;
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

    // 1. The agents portion: AGENTS.md managed section, personal opt-in, .gitignore,
    //    and the single manifest publish agents.rs owns. The freshly re-planned digest is the
    //    inner confirmation; the outer generation check already refused drift.
    let agents_request = AgentsRequest {
        protocol_version: 1,
        language: p.request.language.clone(),
        workflow_reference: p.request.workflow_reference.clone(),
        local_file: p.request.local_file.clone(),
        picks: p.request.picks.clone(),
    };
    let own_output = reference_is_own_output(&root, &p.request);
    let agents_plan: AgentsPlan = agents_plan_for(&root, agents_request.clone(), own_output)?;
    // 2 and 3 run inside the agents hook, after the agents files and before the one
    //    manifest publish (#2114): a failure here leaves the previous manifest intact.
    let request_id = new_request_id("generation.apply", &p.plan_digest);
    let (profile, profile_bytes) = read_profile(&root)?;
    let previous_manifest = manifest_value(&root)?;
    let mut files_created: Vec<String> = Vec::new();
    let mut files_merged: Vec<String> = Vec::new();
    // Lives past the hook: it reads `complete` only after the manifest publish (#2119).
    let mut receipt = Receipt::new(&request_id, "generation.apply", &root);
    let mut hook = |root: &Path, manifest: &mut Value| -> Result<()> {
        // 2. The generation files, through the 01-B engine with a receipt.
        for f in &p.files {
            let Some(kind) = &f.kind else {
                continue;
            };
            if !kind.starts_with("generation:") || f.path == manifest_rel(root) {
                continue;
            }
            // A `skip` row (`skip-conflicts`) writes nothing and keeps its recorded baseline.
            if matches!(f.action.as_str(), "unchanged" | "skip") {
                continue;
            }
            // A link that appeared after the plan stops the apply for every kind that writes a
            // file below `.claude/` (SPEC-20261124-native-role-link-refusal REQ-6).
            refuse_link_after_plan(root, kind, &f.path)?;
            if f.action == "remove" {
                remove_owned(root, &request_id, f, &mut receipt)?;
                continue;
            }
            let rendered_text = rendered_text_for(root, &p, f)?;
            let bytes = rendered_text.into_bytes();
            let path_abs = root.join(&f.path);
            let before = read_opt(&path_abs)?;
            let fail = |receipt: &Receipt, message: String| -> String {
                match receipt.save(root) {
                    Ok(()) => message,
                    Err(se) => format!("{message}; receipt not recorded: {se}"),
                }
            };
            if before.as_deref().map(digest).as_deref() != f.expected_sha256.as_deref() {
                receipt.entry(
                    &f.path,
                    &f.action,
                    before.as_deref().map(digest).as_deref(),
                    None,
                    false,
                    Some("target changed since plan".into()),
                );
                receipt.status = "partial".into();
                return Err(fail(
                    &receipt,
                    format!(
                        "partial apply: applied [{}]; failed at {}: target changed since plan",
                        files_created.join(", "),
                        f.path
                    ),
                ));
            }
            if let Some(b) = before.as_deref() {
                if let Err(e) = save_before_bytes(root, &request_id, &f.path, b) {
                    receipt.entry(
                        &f.path,
                        &f.action,
                        before.as_deref().map(digest).as_deref(),
                        None,
                        false,
                        Some(e.clone()),
                    );
                    receipt.status = "partial".into();
                    return Err(fail(
                        &receipt,
                        format!(
                            "partial apply: applied [{}]; failed at {}: {e}",
                            files_created.join(", "),
                            f.path
                        ),
                    ));
                }
            }
            let publish = if before.is_none() {
                publish_exclusive(&path_abs, &bytes)
            } else {
                publish_replace(&path_abs, before.as_deref(), &bytes)
            };
            if let Err(e) = publish {
                receipt.entry(
                    &f.path,
                    &f.action,
                    before.as_deref().map(digest).as_deref(),
                    None,
                    false,
                    Some(e.clone()),
                );
                receipt.status = "partial".into();
                return Err(fail(
                    &receipt,
                    format!(
                        "partial apply: applied [{}]; failed at {}: {e}",
                        files_created.join(", "),
                        f.path
                    ),
                ));
            }
            receipt.entry(
                &f.path,
                &f.action,
                before.as_deref().map(digest).as_deref(),
                Some(&digest(&bytes)),
                true,
                None,
            );
            if before.is_none() {
                files_created.push(f.path.clone());
            } else {
                files_merged.push(f.path.clone());
            }
        }

        // 3. The manifest: record generation baselines and the profile linkage on the
        //    value agents_apply is about to publish. Only keys the agents.rs schema
        //    already knows are touched (agents_apply re-decodes the typed schema).
        record_generation(manifest, &p, &profile, &profile_bytes, &previous_manifest);
        // The manifest entry itself is recorded in the agents.apply receipt, which keeps
        // the pre-apply manifest bytes for recovery. Saved as `partial` here: the
        // manifest publish is still ahead.
        receipt
            .save(root)
            .map_err(|e| format!("published files but the receipt was not recorded: {e}"))
    };
    let agents_result = agents_apply_amended_for(
        active,
        &root,
        agents_plan.clone(),
        &agents_plan.plan_digest,
        permission,
        own_output,
        &mut hook,
    )?;
    receipt.status = "complete".into();
    receipt
        .save(&root)
        .map_err(|e| format!("published files but the receipt was not recorded: {e}"))?;
    // #2936 G3-2 (F18): a file the agents engine wrote is `created` only when the plan said
    // `create`; an `append` or `merge` changed a file that was already there (`AGENTS.md` of a
    // project that has one). The manifest the engine published is listed too, and the engine's
    // own receipt is named.
    let mut all_created: Vec<String> = Vec::new();
    let mut all_merged: Vec<String> = Vec::new();
    for path in agents_result
        .get("applied")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let action = agents_plan
            .files
            .iter()
            .find(|f| f.path == path)
            .map_or("create", |f| f.action.as_str());
        if action == "create" {
            all_created.push(path.to_string());
        } else {
            all_merged.push(path.to_string());
        }
    }
    all_created.extend(files_created.iter().cloned());
    all_merged.extend(files_merged.iter().cloned());
    Ok(json!({
        "state": "applied",
        "files_created": all_created,
        "files_merged": all_merged,
        "host_loaded": false,
        "execution_verified": false,
        "not_checked": [
            "host_loaded is false: no host session was checked for having loaded these files",
            "execution_verified is false: nothing that was generated was run",
        ],
        "next_actions": [
            "start a new host session in this project so it loads the project instructions and the generated files",
            "run project-update-plan to see which steps remain",
        ],
        "receipt": request_id,
        "agents_receipt": agents_result.get("receipt").cloned().unwrap_or(Value::Null),
    }))
}

#[cfg(all(test, unix))]
mod tests {
    use super::refuse_link_after_plan;
    use std::fs;
    use tempfile::TempDir;

    const KINDS: [(&str, &str); 3] = [
        (
            "generation:native-role:claude:prj-fixer",
            ".claude/agents/moai/prj-fixer.md",
        ),
        (
            "generation:skill-projection:claude:ref-b",
            ".claude/skills/moai-ref-b/SKILL.md",
        ),
        (
            "generation:project-skill:claude:prj-checks",
            ".claude/skills/moai-prj-checks/SKILL.md",
        ),
    ];

    /// SPEC-20261124-native-role-link-refusal AC-6 (REQ-6): the write step's re-check names the
    /// file, the link and the words `symbolic link` for every kind it guards, for a link on a
    /// folder above the file and for the file itself, and it lets a path without a link and a
    /// kind it does not guard through.
    #[test]
    fn a_link_after_the_plan_stops_the_write_step() {
        for (kind, path) in KINDS {
            let root = TempDir::new().unwrap();
            assert_eq!(
                refuse_link_after_plan(root.path(), kind, path),
                Ok(()),
                "{kind}: a path without a link is let through"
            );

            let outside = TempDir::new().unwrap();
            std::os::unix::fs::symlink(outside.path(), root.path().join(".claude")).unwrap();
            let err = refuse_link_after_plan(root.path(), kind, path)
                .expect_err(&format!("{kind}: a linked folder is refused"));
            assert!(
                err.contains(path) && err.contains(".claude") && err.contains("symbolic link"),
                "{kind}: {err}"
            );
            assert_eq!(
                refuse_link_after_plan(root.path(), "generation:workflow:review-flow", path),
                Ok(()),
                "{kind}: a kind the step does not guard is let through"
            );

            let root = TempDir::new().unwrap();
            let file = root.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            let target = outside.path().join("target.md");
            fs::write(&target, "outside\n").unwrap();
            std::os::unix::fs::symlink(&target, &file).unwrap();
            let err = refuse_link_after_plan(root.path(), kind, path)
                .expect_err(&format!("{kind}: a linked file is refused"));
            assert!(
                err.contains(path) && err.contains("symbolic link"),
                "{kind}: {err}"
            );
        }
    }
}

#[cfg(test)]
mod record_tests {
    use super::*;

    fn record() -> Value {
        json!({RECORD_KEY: {
            "native_roles": [{"role_id": "prj-test-runner", "host": "claude", "purpose": "Runs the tests"}],
            "skill_projections": [],
            "project_skills": [{"id": "prj-checks", "purpose": "Checks before done"}],
        }})
    }

    #[test]
    fn a_manifest_without_the_key_has_no_record() {
        assert!(matches!(recorded_request_lists(&json!({})), Ok(None)));
    }

    #[test]
    fn the_recorded_lists_read_back_as_the_request_types() {
        let (roles, projections, skills) = recorded_request_lists(&record()).unwrap().unwrap();
        assert_eq!(roles.len(), 1);
        assert_eq!(roles[0].role_id, "prj-test-runner");
        assert!(projections.is_empty());
        assert_eq!(skills[0].id, "prj-checks");
    }

    #[test]
    fn a_record_that_is_smaller_than_what_the_apply_writes_is_a_question() {
        let whole = record();
        let skills = whole[RECORD_KEY]["project_skills"].clone();
        let roles = whole[RECORD_KEY]["native_roles"].clone();
        let mut extra = whole.clone();
        extra[RECORD_KEY]["native_rolez"] = json!([]);
        for (name, bad) in [
            ("an empty object", json!({RECORD_KEY: {}})),
            (
                "a list missing",
                json!({RECORD_KEY: {"native_roles": roles, "project_skills": skills}}),
            ),
            (
                "only one list",
                json!({RECORD_KEY: {"project_skills": skills}}),
            ),
            ("a key nothing writes", extra),
            (
                "three empty lists",
                json!({RECORD_KEY: {
                    "native_roles": [], "skill_projections": [], "project_skills": []
                }}),
            ),
        ] {
            let err = recorded_request_lists(&bad).unwrap_err();
            assert!(err.contains("/moai project"), "{name}: {err}");
        }
    }

    #[test]
    fn a_record_that_cannot_be_read_is_a_question_not_a_guess() {
        for bad in [
            json!({RECORD_KEY: "x"}),
            json!({RECORD_KEY: {"native_roles": "x"}}),
            json!({RECORD_KEY: {"native_roles": [{"role_id": 1}]}}),
            json!({RECORD_KEY: {"project_skills": [{"id": "prj-a", "purpose": "p", "extra": 1}]}}),
        ] {
            let err = recorded_request_lists(&bad).unwrap_err();
            assert!(err.contains("/moai project"), "{bad}: {err}");
        }
    }
}

/// SPEC-20261125-generation-empty-request REQ-3: the id of a manifest kind and the path of its
/// entry are text a tracked file carries, so they name a file to remove only inside their folder.
#[cfg(test)]
mod owned_path_tests {
    use super::*;

    #[test]
    fn an_id_is_one_plain_path_piece() {
        for good in ["prj-checks", "a.b", "role_1"] {
            assert!(one_path_piece(good), "{good}");
        }
        for bad in ["", ".", "..", "a/b", "../x", "/abs", "a\\b", "x/..", "a\0b"] {
            assert!(!one_path_piece(bad), "{bad:?}");
        }
    }

    #[test]
    fn a_path_stays_below_its_folder_only_without_climbing_out() {
        let folder = ".claude/agents";
        for inside in [
            ".claude/agents/moai/x.md",
            ".claude/agents/./x.md",
            ".claude/agents/moai/../x.md",
        ] {
            assert!(stays_below(inside, folder), "{inside}");
        }
        for outside in [
            ".claude/agents/moai/../../../README.md",
            ".claude/agents/../x.md",
            ".claude/agents",
            "README.md",
            "/etc/x.md",
            "../x.md",
        ] {
            assert!(!stays_below(outside, folder), "{outside}");
        }
    }

    #[test]
    fn a_kind_names_only_the_paths_built_from_its_own_one_piece_id() {
        let role = "generation:native-role:claude:prj-fixer";
        assert!(kind_names_path(role, ".claude/agents/moai/prj-fixer.md"));
        assert!(kind_names_path(role, ".claude/agents/prj-fixer.md"));
        assert!(!kind_names_path(role, ".claude/agents/moai/other.md"));
        let skill = "generation:project-skill:claude:prj-checks";
        // A skill and a projection name both the prefixed path and the one an earlier version
        // wrote, and no other skill's path.
        assert!(kind_names_path(
            skill,
            ".claude/skills/moai-prj-checks/SKILL.md"
        ));
        assert!(kind_names_path(skill, ".claude/skills/prj-checks/SKILL.md"));
        assert!(!kind_names_path(
            skill,
            ".claude/skills/moai-other/SKILL.md"
        ));
        let projection = "generation:skill-projection:claude:ref-b";
        assert!(kind_names_path(
            projection,
            ".claude/skills/moai-ref-b/SKILL.md"
        ));
        assert!(kind_names_path(projection, ".claude/skills/ref-b/SKILL.md"));
        assert!(!kind_names_path(
            projection,
            ".claude/skills/other/SKILL.md"
        ));
        // An id that climbs out names no path, whatever path the entry records.
        for (kind, path) in [
            (
                "generation:native-role:claude:../../../README",
                ".claude/agents/moai/../../../README.md",
            ),
            (
                "generation:project-skill:claude:../..",
                ".claude/skills/../../SKILL.md",
            ),
            (
                "generation:skill-projection:claude:../../..",
                ".claude/skills/../../../SKILL.md",
            ),
            (
                "generation:native-role:claude:sub/dir",
                ".claude/agents/moai/sub/dir.md",
            ),
        ] {
            assert!(named_paths(kind).is_empty(), "{kind}");
            assert!(!kind_names_path(kind, path), "{kind}");
        }
    }
}
