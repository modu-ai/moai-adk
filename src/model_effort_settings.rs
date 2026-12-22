//! The model and effort a launcher passes to each coding tool (SPEC-20261118-model-effort-settings,
//! card C-47 slice 2): the table of what each tool supports, the defaults, and two pure functions
//! on the `launcher` object of the user launcher settings. The choice is saved as
//! `launcher.models.<tool>.<role>` = `{"model": <id>, "effort": <level>}`.
//!
//! The module reads and writes no file. Refusals name the key path and never quote saved text, so
//! a secret pasted into the file cannot reach a message. Model ids and efforts come from the
//! research file of SPEC-20261118-install-model-per-tool (read 2026-11-18); `ultracode` (Claude
//! Code) is not offered.
//!
//! Codex and OMP are not tools any more (SPEC-20261121-codex-launcher-and-models-removed,
//! SPEC-20261122-remove-omp-launcher). A `launcher.models.codex` or `launcher.models.omp` value
//! that an earlier version saved is ignored on every read and left out of every write: it is
//! never validated, listed or resolved. The skip is the shared retired-host rule
//! (`crate::retired_hosts`).
use crate::retired_hosts::retired;
use serde_json::{json, Map, Value};

/// The tools that take a choice. `glm` is the `moai glm` launcher; its ids carry the `zai/`
/// provider prefix.
pub const TOOLS: [&str; 2] = ["claude", "glm"];
/// The two roles of the default table: the leader row and the agent row. The launcher starts no
/// role session (SPEC-20261124-launcher-retire-role-flags); the rows are the "(default)" of the
/// question screen.
pub const ROLES: [&str; 2] = ["leader", "agent"];

/// One supported model and the efforts it offers.
pub struct ModelRow {
    pub id: &'static str,
    pub efforts: &'static [&'static str],
}

const FIVE_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
const THREE_EFFORTS: &[&str] = &["low", "high", "max"];
/// The 5.4 efforts with `medium` (SPEC-20261201-launcher-role-defaults REQ-4). z.ai accepts
/// `reasoning_effort` `medium` and runs it as `high` ("Auto-converted",
/// https://docs.z.ai/devpack/latest-model.md, read 2026-11-30T22:21Z to 22:23Z).
const GLM_54_EFFORTS: &[&str] = &["low", "medium", "high", "max"];

const CLAUDE: &[ModelRow] = &[
    ModelRow {
        id: "claude-opus-5-5",
        efforts: FIVE_EFFORTS,
    },
    ModelRow {
        id: "claude-sonnet-5-5",
        efforts: FIVE_EFFORTS,
    },
    ModelRow {
        id: "claude-haiku-5-5",
        efforts: FIVE_EFFORTS,
    },
    ModelRow {
        id: "claude-fable-5-2",
        efforts: FIVE_EFFORTS,
    },
    // Opus 5.6 and Sonnet 5.6 offer the five efforts and think always, so no thinking setting
    // goes with them (https://platform.claude.com/docs/en/build-with-claude/effort, read
    // 2026-12-22). Claude Code runs them from 2.1.354 (https://code.claude.com/docs/en/model-config,
    // read 2026-12-22). They are listed last so a numbered answer on the question screen keeps
    // naming the same model; no default moved.
    ModelRow {
        id: "claude-opus-5-6",
        efforts: FIVE_EFFORTS,
    },
    ModelRow {
        id: "claude-sonnet-5-6",
        efforts: FIVE_EFFORTS,
    },
];
// SPEC-20261123-glm-54-followups D-1, D-2, D-4: the 5.4 id carries the `zai/` prefix and the `[1m]`
// marker, so that the id the launcher passes (the prefix removed) is the text of its alias values;
// the 5.3 rows stay, so a choice saved earlier is still read. The 5.4 row offers `medium` too;
// the 5.3 rows keep their three efforts.
const GLM: &[ModelRow] = &[
    ModelRow {
        id: "zai/glm-5.4[1m]",
        efforts: GLM_54_EFFORTS,
    },
    ModelRow {
        id: "zai/glm-5.3",
        efforts: THREE_EFFORTS,
    },
    ModelRow {
        id: "zai/glm-5.3-flash",
        efforts: THREE_EFFORTS,
    },
];

/// The models a tool supports; `None` for a name this version does not know.
pub fn supported(tool: &str) -> Option<&'static [ModelRow]> {
    match tool {
        "claude" => Some(CLAUDE),
        "glm" => Some(GLM),
        _ => None,
    }
}

/// A model id and an effort level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub model: String,
    pub effort: String,
}

/// Where a resolved choice came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Saved,
    Default,
}

/// The default of a tool and role (decision D-4 of SPEC-20261118-model-effort-settings; the
/// claude-leader effort changed by the user decision of 2026-11-19, from the research note of
/// SPEC-20261120-update-three-tool-models; the glm leader moved to 5.4 by
/// SPEC-20261123-glm-54-followups D-3, the glm agent stays on the flash model; both leader
/// efforts changed to medium by the user decision of 2026-11-30,
/// SPEC-20261201-launcher-role-defaults).
pub fn default_choice(tool: &str, role: &str) -> Option<Choice> {
    let (model, effort) = match (tool, role) {
        ("claude", "leader") => ("claude-opus-5-5", "medium"),
        ("claude", "agent") => ("claude-sonnet-5-5", "high"),
        ("glm", "leader") => ("zai/glm-5.4[1m]", "medium"),
        ("glm", "agent") => ("zai/glm-5.3-flash", "max"),
        _ => return None,
    };
    Some(Choice {
        model: model.to_string(),
        effort: effort.to_string(),
    })
}

/// The model and effort of a launch with no `--model`, no `--effort` and no saved
/// `launcher.models.<host>` entry (SPEC-20261124-launcher-retire-role-flags D-8, REQ-15): the
/// alias `opus` and the effort `medium` on both hosts (the glm effort changed from `high` by
/// SPEC-20261201-launcher-role-defaults REQ-1). The glm environment maps the alias `opus` to
/// `glm-5.4[1m]`, so glm needs no model id of its own here. A leader launch with nothing saved
/// takes this pair; `-a` and the legacy `session --role` path take the role rows of
/// [`default_choice`]. The "(default)" of the question screen comes from
/// [`launch_default_choice`], which reads this function for the effort.
pub fn launcher_default(_host: &str) -> Choice {
    Choice {
        model: "opus".to_string(),
        effort: "medium".to_string(),
    }
}

/// The pair the question screen marks "(default)" and that a plain launch with nothing saved
/// runs (SPEC-20261121-model-defaults-one-table REQ-10 to REQ-12): the table model id that the
/// launch alias `opus` names (the `leader` row of [`default_choice`]) and the effort of
/// [`launcher_default`]. The tool and its launcher host are the same name (`claude`, `glm`).
/// `None` for a tool without a `leader` row.
pub fn launch_default_choice(tool: &str) -> Option<Choice> {
    Some(Choice {
        model: default_choice(tool, "leader")?.model,
        effort: launcher_default(tool).effort,
    })
}

/// Which saved entry a launch took its choice from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedEntry {
    /// `launcher.models.<tool>.<role>`.
    Role,
    /// The flat `launcher.models.<tool>` entry.
    Flat,
}

/// A flat entry of a tool: `model` and `effort` as text, a model of the tool's table, an effort
/// that model offers. Both keys must be there.
fn check_flat(tool: &str, fields: &Map<String, Value>) -> Result<(), String> {
    let (Some(Value::String(model)), Some(Value::String(effort))) =
        (fields.get("model"), fields.get("effort"))
    else {
        return Err(format!(
            "launcher.models.{tool} must hold model and effort as text"
        ));
    };
    if !supported(tool)
        .unwrap_or(&[])
        .iter()
        .any(|row| row.id == model)
    {
        return Err(format!(
            "launcher.models.{tool}.model is not a supported model of {tool}"
        ));
    }
    if !offers(tool, model, effort) {
        return Err(format!(
            "launcher.models.{tool}.effort is not an effort that model offers"
        ));
    }
    Ok(())
}

/// The saved entry a launch of `tool` in `role` takes (SPEC-20261215-config-models REQ-1,
/// REQ-3): the `launcher.models.<tool>.<role>` entry, else, for the leader only, the flat
/// `launcher.models.<tool>` entry. An unsupported saved entry refuses the launch, naming key
/// paths only (REQ-4, REQ-5): with `launched_only` (`-l` and a launch without a role flag) the
/// entries of `tool`, otherwise (`-a` and `session --role`) those of every tool. Structural
/// damage refuses both.
pub fn launch_choice(
    launcher: &Map<String, Value>,
    tool: &str,
    role: &str,
    launched_only: bool,
) -> Result<Option<(Choice, SavedEntry)>, String> {
    let mut unsupported = unsupported_entries(launcher)?;
    if launched_only {
        let own = format!("launcher.models.{tool}");
        unsupported.retain(|path| {
            path.strip_prefix(&own)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        });
    }
    if !unsupported.is_empty() {
        return Err(format!(
            "saved model settings are not supported ({}): replace them with moai update",
            unsupported.join(", ")
        ));
    }
    if let Some(choice) = saved_choice(launcher, tool, role) {
        return Ok(Some((choice, SavedEntry::Role)));
    }
    Ok(flat_choice(launcher, tool)
        .filter(|_| role == "leader")
        .map(|choice| (choice, SavedEntry::Flat)))
}

fn offers(tool: &str, model: &str, effort: &str) -> bool {
    supported(tool).is_some_and(|rows| {
        rows.iter()
            .any(|row| row.id == model && row.efforts.contains(&effort))
    })
}

/// The `launcher.models` object, `None` when absent.
fn models_of(launcher: &Map<String, Value>) -> Result<Option<&Map<String, Value>>, String> {
    match launcher.get("models") {
        None => Ok(None),
        Some(Value::Object(models)) => Ok(Some(models)),
        Some(_) => Err("launcher.models must be an object".into()),
    }
}

/// The structure of `launcher.models`: known tool names, known role names, and objects at the
/// tool and role level. Names are printed only after they matched a known name.
fn check_structure(active: &[&str], models: &Map<String, Value>) -> Result<(), String> {
    for (tool, per_tool) in models {
        if retired(tool, active) {
            continue;
        }
        if !active.contains(&tool.as_str()) {
            return Err("launcher.models names a tool this version does not know".into());
        }
        let Value::Object(roles) = per_tool else {
            return Err(format!("launcher.models.{tool} must be an object"));
        };
        for (role, entry) in roles {
            // The flat entry's own keys (checked by `check_flat`).
            if role == "model" || role == "effort" {
                continue;
            }
            if !ROLES.contains(&role.as_str()) {
                return Err(format!(
                    "launcher.models.{tool} names a role this version does not know"
                ));
            }
            if !entry.is_object() {
                return Err(format!("launcher.models.{tool}.{role} must be an object"));
            }
        }
    }
    Ok(())
}

/// One saved entry (its tool and role names are known): exactly `model` and `effort` as text, a
/// model of the tool's table, an effort that model offers.
fn check_entry(tool: &str, role: &str, entry: &Value) -> Result<(), String> {
    let Value::Object(fields) = entry else {
        return Err(format!("launcher.models.{tool}.{role} must be an object"));
    };
    if fields.len() != 2 {
        return Err(format!(
            "launcher.models.{tool}.{role} must hold exactly model and effort"
        ));
    }
    let (Some(Value::String(model)), Some(Value::String(effort))) =
        (fields.get("model"), fields.get("effort"))
    else {
        return Err(format!(
            "launcher.models.{tool}.{role} must hold model and effort as text"
        ));
    };
    let rows = supported(tool).unwrap_or(&[]);
    if !rows.iter().any(|row| row.id == model) {
        return Err(format!(
            "launcher.models.{tool}.{role}.model is not a supported model of {tool}"
        ));
    }
    if !offers(tool, model, effort) {
        return Err(format!(
            "launcher.models.{tool}.{role}.effort is not an effort that model offers"
        ));
    }
    Ok(())
}

/// Checks every saved entry, not only the one asked for, so a broken file is never skipped
/// silently.
fn validate(active: &[&str], models: &Map<String, Value>) -> Result<(), String> {
    check_structure(active, models)?;
    for (tool, per_tool) in models {
        if retired(tool, active) {
            continue;
        }
        if let Value::Object(roles) = per_tool {
            if roles.contains_key("model") || roles.contains_key("effort") {
                check_flat(tool, roles)?;
            }
            for (role, entry) in roles {
                if role != "model" && role != "effort" {
                    check_entry(tool, role, entry)?;
                }
            }
        }
    }
    Ok(())
}

/// The key paths (`launcher.models.<tool>.<role>`) of the saved entries the support table does
/// not accept: the launcher refuses such a file until they are replaced. Structural damage (an
/// unknown tool or role name, a level that is not an object, `models` not an object) is refused
/// instead of listed, because it cannot be named without quoting saved text.
pub fn unsupported_entries(launcher: &Map<String, Value>) -> Result<Vec<String>, String> {
    unsupported_entries_in(&TOOLS, launcher)
}

/// [`unsupported_entries`] for a place whose active tools are `active`: a `launcher.models` key of
/// a retired tool (see `crate::retired_hosts`) is skipped, whatever its value.
pub fn unsupported_entries_in(
    active: &[&str],
    launcher: &Map<String, Value>,
) -> Result<Vec<String>, String> {
    let Some(models) = models_of(launcher)? else {
        return Ok(Vec::new());
    };
    check_structure(active, models)?;
    let mut listed = Vec::new();
    for (tool, per_tool) in models {
        if retired(tool, active) {
            continue;
        }
        if let Value::Object(roles) = per_tool {
            if (roles.contains_key("model") || roles.contains_key("effort"))
                && check_flat(tool, roles).is_err()
            {
                listed.push(format!("launcher.models.{tool}"));
            }
            for (role, entry) in roles {
                if role != "model" && role != "effort" && check_entry(tool, role, entry).is_err() {
                    listed.push(format!("launcher.models.{tool}.{role}"));
                }
            }
        }
    }
    Ok(listed)
}

/// The saved choice of a tool and role when it is there and supported, else `None`. It does not
/// look at any other entry (see [`resolve`] and [`unsupported_entries`]).
pub fn saved_choice(launcher: &Map<String, Value>, tool: &str, role: &str) -> Option<Choice> {
    let entry = launcher.get("models")?.get(tool)?.get(role)?;
    check_entry(tool, role, entry).ok()?;
    Some(Choice {
        model: entry.get("model")?.as_str()?.to_string(),
        effort: entry.get("effort")?.as_str()?.to_string(),
    })
}

/// The saved flat choice of a tool (`launcher.models.<tool>` with `model` and `effort`) when it
/// is there and the table supports it, else `None` (SPEC-20261124-launcher-retire-role-flags
/// REQ-5, REQ-6). A saved `leader` or `agent` entry beside it is not looked at.
pub fn flat_choice(launcher: &Map<String, Value>, tool: &str) -> Option<Choice> {
    let fields = launcher.get("models")?.get(tool)?.as_object()?;
    check_flat(tool, fields).ok()?;
    Some(Choice {
        model: fields.get("model")?.as_str()?.to_string(),
        effort: fields.get("effort")?.as_str()?.to_string(),
    })
}

/// The key paths (`launcher.models.<tool>.leader`, `.agent`) of the saved role entries of a tool,
/// whatever their value: the entries a flat write replaces.
pub fn role_entry_paths(launcher: &Map<String, Value>, tool: &str) -> Vec<String> {
    let Some(fields) = launcher
        .get("models")
        .and_then(|models| models.get(tool))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    ROLES
        .iter()
        .filter(|role| fields.contains_key(**role))
        .map(|role| format!("launcher.models.{tool}.{role}"))
        .collect()
}

/// The saved value a launch of `tool` in `role` would take: the role entry, else, for the leader
/// only, the flat entry. Unsupported entries count as not saved.
pub fn role_choice(launcher: &Map<String, Value>, tool: &str, role: &str) -> Option<Choice> {
    saved_choice(launcher, tool, role)
        .or_else(|| flat_choice(launcher, tool).filter(|_| role == "leader"))
}

/// Whether any model of a known tool is saved, as a flat or a role entry, supported or not.
pub fn any_model_saved(launcher: &Map<String, Value>) -> bool {
    TOOLS.iter().any(|tool| {
        launcher
            .get("models")
            .and_then(|models| models.get(tool))
            .and_then(Value::as_object)
            .is_some_and(|entry| !entry.is_empty())
    })
}

/// Whether `launcher.models.<tool>` still holds a flat `model` or `effort`.
pub fn has_flat_entry(launcher: &Map<String, Value>, tool: &str) -> bool {
    launcher
        .get("models")
        .and_then(|models| models.get(tool))
        .and_then(Value::as_object)
        .is_some_and(|entry| entry.contains_key("model") || entry.contains_key("effort"))
}

/// A copy of the launcher object with the flat entry of a tool turned into role entries
/// (SPEC-20261215-config-models D-2, REQ-12): a role without its own entry gets what a launch of
/// it uses now, the flat value for the leader and the agent default for the agent; the flat keys
/// are removed. A tool without a flat entry is returned as it is.
pub fn split_flat_entry(
    launcher: &Map<String, Value>,
    tool: &str,
) -> Result<Map<String, Value>, String> {
    if !has_flat_entry(launcher, tool) {
        return Ok(launcher.clone());
    }
    let mut out = launcher.clone();
    for role in ROLES {
        let missing = launcher
            .get("models")
            .and_then(|models| models.get(tool))
            .is_some_and(|entry| entry.get(role).is_none());
        let uses = role_choice(launcher, tool, role).or_else(|| default_choice(tool, role));
        if let (true, Some(choice)) = (missing, uses) {
            out = with_choice(&out, tool, role, &choice.model, &choice.effort)?;
        }
    }
    let entry = out
        .get_mut("models")
        .and_then(|models| models.get_mut(tool))
        .and_then(Value::as_object_mut);
    if let Some(entry) = entry {
        entry.remove("model");
        entry.remove("effort");
    }
    Ok(out)
}

/// The model and effort of a tool and role: the saved choice when the launcher object holds one
/// the table supports, else the default. A saved entry that is not supported, anywhere under
/// `launcher.models`, is refused.
pub fn resolve(
    tool: &str,
    role: &str,
    launcher: Option<&Map<String, Value>>,
) -> Result<(Choice, Source), String> {
    resolve_in(&TOOLS, tool, role, launcher)
}

/// [`resolve`] for a place whose active tools are `active`.
pub fn resolve_in(
    active: &[&str],
    tool: &str,
    role: &str,
    launcher: Option<&Map<String, Value>>,
) -> Result<(Choice, Source), String> {
    let default = default_choice(tool, role)
        .ok_or_else(|| "model settings: unknown tool or role".to_string())?;
    let Some(models) = launcher.map(models_of).transpose()?.flatten() else {
        return Ok((default, Source::Default));
    };
    validate(active, models)?;
    let saved = models
        .get(tool)
        .and_then(|per_tool| per_tool.get(role))
        .and_then(|entry| {
            Some(Choice {
                model: entry.get("model")?.as_str()?.to_string(),
                effort: entry.get("effort")?.as_str()?.to_string(),
            })
        });
    Ok(match saved {
        Some(choice) => (choice, Source::Saved),
        None => (default, Source::Default),
    })
}

/// A copy of the launcher object with the choice of a tool and role set; every other key, entry
/// and sibling is kept and the input is not changed. Refused when the tool, role, model or
/// effort is not supported or when `launcher.models` is not an object.
pub fn with_choice(
    launcher: &Map<String, Value>,
    tool: &str,
    role: &str,
    model: &str,
    effort: &str,
) -> Result<Map<String, Value>, String> {
    with_choice_in(&TOOLS, launcher, tool, role, model, effort)
}

/// [`with_choice`] for a place whose active tools are `active`: the written `launcher.models`
/// leaves the keys of retired tools out, and a retired tool is refused like an unknown one.
pub fn with_choice_in(
    active: &[&str],
    launcher: &Map<String, Value>,
    tool: &str,
    role: &str,
    model: &str,
    effort: &str,
) -> Result<Map<String, Value>, String> {
    if retired(tool, active) || default_choice(tool, role).is_none() {
        return Err("model settings: unknown tool or role".into());
    }
    if !offers(tool, model, effort) {
        return Err(format!(
            "model settings: that model and effort are not supported for {tool}"
        ));
    }
    let mut models = models_of(launcher)?.cloned().unwrap_or_default();
    models.retain(|saved_tool, _| !retired(saved_tool, active));
    let per_tool = models
        .entry(tool.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(roles) = per_tool else {
        return Err(format!("launcher.models.{tool} must be an object"));
    };
    roles.insert(role.to_string(), json!({"model": model, "effort": effort}));
    let mut out = launcher.clone();
    out.insert("models".to_string(), Value::Object(models));
    Ok(out)
}
