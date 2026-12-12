//! Base MoAI agents (#2592, stage 2 S1): one tool-neutral source per role, rendered into each
//! host's agent file. The sources live outside the skill tree (#2721): `agents/<role>.md` in
//! the repository and in the release folder, beside `skills/moai` (`<version folder>/agents/`
//! next to `<version folder>/skills/moai` and `<version folder>/bin/moai-cli`). A skill holds
//! only `SKILL.md`, its workflows and its references (code.claude.com/docs/en/skills,
//! learn.chatgpt.com/docs/build-skills); agents load only from the hosts' agent folders
//! (code.claude.com/docs/en/sub-agents, learn.chatgpt.com/docs/agent-configuration/subagents,
//! read 2026-11-13), so the sources are rendered into those folders and never copied with a
//! skill.
//!
//! A source is Markdown with a small frontmatter — `name`, `description`, `readonly`
//! (`true|false`), `isolation` (`none|worktree`), `shape` (`sequential|fanout`) — and the
//! instructions as the body. The optional `model` (`sonnet|opus|haiku|fable|inherit`) and
//! `effort` (`low|medium|high|xhigh|max`) keys are written together: with a model set and no
//! effort the session effort does not apply on the other model (the sub-agents and
//! model-config pages of code.claude.com, read 2026-12-04). Rendering only uses what the host
//! itself offers (#2592: no
//! substitute implementation); a source field the host cannot express is never dropped
//! silently but listed in `not_supported`. Pure functions: nothing here reads HOME or writes.
//!
//! An optional `reads` key (#2637) lists the internal references the agent reads first, as
//! `<folder>/<name>` entries of the `moai` skill package (`references/<folder>/<name>.md`) or `none`;
//! a missing key means none. No host has a field for it, so every renderer turns the list into
//! one generated instruction line ahead of the body; the source body never repeats it.

use serde::Serialize;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The source folder's name, beside `skills/` in the repository and in the release folder.
pub const SOURCE_DIR: &str = "agents";
/// Hosts the home installer (#2592 S2) writes: Claude Code only. A host is listed here only
/// together with its user folder in `agent_install::host_dir`.
pub const HOSTS: [&str; 1] = ["claude"];
const DESCRIPTION_LIMIT: usize = 1024;
const BODY_LIMIT: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AgentDef {
    pub name: String,
    pub description: String,
    pub readonly: bool,
    /// `none` or `worktree`.
    pub isolation: String,
    /// `sequential` or `fanout`; how a parent starts it, recorded for the workflows (S4).
    pub shape: String,
    /// Internal references read first, `<folder>/<name>` each (#2637); empty for `none`.
    pub reads: Vec<String>,
    /// Optional model the subagent runs on; `None` inherits the calling session's model.
    pub model: Option<String>,
    /// Optional reasoning effort, written together with `model` (see the module doc).
    pub effort: Option<String>,
    pub body: String,
}

fn valid_read(entry: &str) -> bool {
    let part = |s: &str| {
        !s.is_empty()
            && s.len() <= 32
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    entry
        .split_once('/')
        .is_some_and(|(folder, name)| part(folder) && part(name))
}

/// The `reads` value: `none`, or `<folder>/<name>` entries separated by commas, no repeats.
fn parse_reads(name: &str, value: &str) -> Result<Vec<String>> {
    if value == "none" {
        return Ok(Vec::new());
    }
    let mut out: Vec<String> = Vec::new();
    for entry in value.split(',').map(str::trim) {
        if !valid_read(entry) {
            return Err(format!(
                "{name}: reads entries are <folder>/<name> in lowercase, or none: {entry:?}"
            ));
        }
        if out.iter().any(|e| e == entry) {
            return Err(format!("{name}: reads entry repeated: {entry}"));
        }
        out.push(entry.to_string());
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Rendered {
    pub host: String,
    /// Path relative to the host's user folder (`~/.claude`).
    pub path: String,
    pub text: String,
    /// Source fields this host cannot express, each with the reason.
    pub not_supported: Vec<String>,
}

fn valid_name(name: &str) -> bool {
    name.strip_prefix("moai-").is_some_and(|role| {
        !role.is_empty()
            && role.len() <= 32
            && role
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// Parses one source file. Every key but `reads` is required; each appears once; nothing else
/// is allowed.
pub fn parse(text: &str) -> Result<AgentDef> {
    let rest = text
        .strip_prefix("---\n")
        .ok_or("agent source must start with a --- frontmatter line")?;
    let end = rest
        .find("\n---\n")
        .ok_or("agent source frontmatter is not closed")?;
    let mut keys: Vec<(String, String)> = Vec::new();
    for line in rest[..end].lines() {
        let (k, v) = line
            .split_once(':')
            .ok_or_else(|| format!("frontmatter line is not `key: value`: {line:?}"))?;
        let k = k.trim().to_string();
        if keys.iter().any(|(seen, _)| *seen == k) {
            return Err(format!("frontmatter key repeated: {k}"));
        }
        keys.push((k, v.trim().to_string()));
    }
    const KNOWN: [&str; 8] = [
        "name",
        "description",
        "readonly",
        "isolation",
        "shape",
        "model",
        "effort",
        "reads",
    ];
    if let Some((k, _)) = keys.iter().find(|(k, _)| !KNOWN.contains(&k.as_str())) {
        return Err(format!("unknown frontmatter key: {k}"));
    }
    let get = |k: &str| {
        keys.iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.clone())
            .ok_or_else(|| format!("frontmatter key missing: {k}"))
    };
    let name = get("name")?;
    if !valid_name(&name) {
        return Err(format!(
            "agent name must be moai-<lowercase role>: {name:?}"
        ));
    }
    let description = get("description")?;
    if description.is_empty()
        || description.chars().count() > DESCRIPTION_LIMIT
        || description.chars().any(char::is_control)
    {
        return Err(format!(
            "{name}: description must be one line of 1..={DESCRIPTION_LIMIT} characters"
        ));
    }
    let readonly = match get("readonly")?.as_str() {
        "true" => true,
        "false" => false,
        other => {
            return Err(format!(
                "{name}: readonly must be true or false, not {other:?}"
            ))
        }
    };
    let isolation = get("isolation")?;
    if !["none", "worktree"].contains(&isolation.as_str()) {
        return Err(format!("{name}: isolation must be none or worktree"));
    }
    let shape = get("shape")?;
    if !["sequential", "fanout"].contains(&shape.as_str()) {
        return Err(format!("{name}: shape must be sequential or fanout"));
    }
    let model = match keys.iter().find(|(k, _)| k == "model") {
        Some((_, v)) => {
            if !["sonnet", "opus", "haiku", "fable", "inherit"].contains(&v.as_str()) {
                return Err(format!(
                    "{name}: model must be sonnet, opus, haiku, fable or inherit, not {v:?}"
                ));
            }
            Some(v.clone())
        }
        None => None,
    };
    let effort = match keys.iter().find(|(k, _)| k == "effort") {
        Some((_, v)) => {
            if !["low", "medium", "high", "xhigh", "max"].contains(&v.as_str()) {
                return Err(format!(
                    "{name}: effort must be low, medium, high, xhigh or max, not {v:?}"
                ));
            }
            Some(v.clone())
        }
        None => None,
    };
    let reads = match keys.iter().find(|(k, _)| k == "reads") {
        Some((_, v)) => parse_reads(&name, v)?,
        None => Vec::new(),
    };
    let body = rest[end + 5..].trim_start_matches('\n').to_string();
    if body.trim().is_empty() || body.len() > BODY_LIMIT {
        return Err(format!(
            "{name}: instructions must be 1..={BODY_LIMIT} bytes"
        ));
    }
    if body.lines().any(|l| l.trim_end() == "---") {
        return Err(format!("{name}: instructions must not hold a --- line"));
    }
    Ok(AgentDef {
        name,
        description,
        readonly,
        isolation,
        shape,
        reads,
        model,
        effort,
        body,
    })
}

/// The generated instruction line for `reads`, or nothing when the list is empty.
fn reads_line(def: &AgentDef) -> String {
    if def.reads.is_empty() {
        return String::new();
    }
    let list: Vec<String> = def
        .reads
        .iter()
        .map(|r| format!("`references/{r}.md`"))
        .collect();
    format!(
        "Read first, from the `moai` skill package: {}. Read no other internal reference.\n\n",
        list.join(", ")
    )
}

/// Every source in the agent folder `dir`, sorted by file name; an absent folder has no
/// agents. `package` is the skill package whose `references/` the `reads` entries name.
pub fn package_agents(dir: &Path, package: &Path) -> Result<Vec<AgentDef>> {
    match std::fs::symlink_metadata(dir) {
        Ok(m) if m.file_type().is_symlink() => {
            return Err("agent source folder is a symlink; refused".into())
        }
        Ok(m) if !m.is_dir() => return Err("agent source folder is not a folder".into()),
        _ => {}
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err("agent source folder unreadable".into()),
    };
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|_| "agent source folder unreadable")?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry
            .file_type()
            .map_err(|_| "agent source unreadable")?
            .is_file()
            || !name.ends_with(".md")
        {
            return Err(format!(
                "{SOURCE_DIR}/{name}: only regular .md files belong here"
            ));
        }
        names.push(name);
    }
    names.sort();
    let mut defs = Vec::new();
    for file in names {
        let text = std::fs::read_to_string(dir.join(&file))
            .map_err(|_| format!("{SOURCE_DIR}/{file}: not readable UTF-8"))?;
        let def = parse(&text).map_err(|e| format!("{SOURCE_DIR}/{file}: {e}"))?;
        let role = file.trim_end_matches(".md");
        if def.name != format!("moai-{role}") {
            return Err(format!("{SOURCE_DIR}/{file}: name must be moai-{role}"));
        }
        // Every `reads` entry names a regular file of this package (#2637).
        for entry in &def.reads {
            let target = package.join("references").join(format!("{entry}.md"));
            if !std::fs::symlink_metadata(&target).is_ok_and(|m| m.is_file()) {
                return Err(format!(
                    "{SOURCE_DIR}/{file}: reads entry {entry} has no file references/{entry}.md"
                ));
            }
        }
        defs.push(def);
    }
    Ok(defs)
}

/// Digest of the agent source folder (#2721): every `.md` file name with its bytes' sha256, in
/// name order; `None` when the folder is absent. Call it after [`package_agents`] accepted the
/// folder, so only regular `.md` files are in it.
pub fn source_digest(dir: &Path) -> Result<Option<String>> {
    if let Err(e) = std::fs::symlink_metadata(dir) {
        if e.kind() == std::io::ErrorKind::NotFound {
            return Ok(None);
        }
        return Err("agent source folder unreadable".into());
    }
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map_err(|_| "agent source folder unreadable")?
        .map(|e| {
            e.map(|e| e.file_name().to_string_lossy().into_owned())
                .map_err(|_| "agent source folder unreadable".to_string())
        })
        .collect::<Result<_>>()?;
    names.sort();
    let mut listing = String::new();
    for name in names {
        let bytes = std::fs::read(dir.join(&name))
            .map_err(|_| format!("{SOURCE_DIR}/{name}: unreadable"))?;
        listing.push_str(&format!("{name}\0{}\n", crate::digest(&bytes)));
    }
    Ok(Some(crate::digest(listing.as_bytes())))
}

fn yaml_scalar(s: &str) -> String {
    // A double-quoted YAML scalar; the description is one line without control characters.
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Claude Code subagent file `agents/<name>.md` (https://code.claude.com/docs/en/sub-agents):
/// `name`, `description`, `disallowedTools` for read-only roles, `isolation: worktree`.
fn render_claude(def: &AgentDef) -> Rendered {
    let mut fm = format!(
        "---\nname: {}\ndescription: {}\n",
        def.name,
        yaml_scalar(&def.description)
    );
    if let Some(model) = &def.model {
        fm.push_str(&format!("model: {model}\n"));
    }
    if let Some(effort) = &def.effort {
        fm.push_str(&format!("effort: {effort}\n"));
    }
    if def.readonly {
        fm.push_str("disallowedTools: Write, Edit, NotebookEdit\n");
    }
    if def.isolation == "worktree" {
        fm.push_str("isolation: worktree\n");
    }
    fm.push_str("---\n\n");
    Rendered {
        host: "claude".into(),
        path: format!("agents/{}.md", def.name),
        text: fm + &reads_line(def) + &def.body,
        not_supported: Vec::new(),
    }
}

/// Built-in tools an OMP agent gets. OMP reads `tools` as an allow-list with no deny form,
/// and a list holding `task` lets the agent start any other agent even with `spawns: false`
/// (`discovery/helpers.ts`), so the list is explicit and never holds `task`: the one-level
/// nesting rule is enforced by the host. Read 2026-11-13 from github.com/can1357/oh-my-pi
/// (`src/tools/builtin-names.ts`, `docs/task-agent-discovery.md`).
const OMP_TOOLS: [&str; 8] = [
    "read",
    "grep",
    "glob",
    "find",
    "bash",
    "web_search",
    "edit",
    "write",
];
/// The tools a read-only OMP agent drops. `bash` stays, as in the Claude Code file, so an
/// audit can still run checks.
const OMP_WRITE_TOOLS: [&str; 2] = ["edit", "write"];

/// OMP agent file `agents/<name>.md` under `~/.omp/agent/` (Markdown with YAML frontmatter;
/// `name`, `description` and an explicit `tools` list). OMP skips `.claude/agents`, so it
/// needs its own file. Worktree isolation is chosen per task call (`isolated: true` with
/// `task.isolation.enabled`), not in the agent file, so it is named in `not_supported`.
fn render_omp(def: &AgentDef) -> Rendered {
    let tools: Vec<&str> = OMP_TOOLS
        .iter()
        .copied()
        .filter(|t| !(def.readonly && OMP_WRITE_TOOLS.contains(t)))
        .collect();
    let mut not_supported = Vec::new();
    if def.isolation == "worktree" {
        not_supported.push(
            "isolation: OMP isolates per task call (isolated: true with task.isolation.enabled), \
             not in the agent file"
                .into(),
        );
    }
    if def.model.is_some() || def.effort.is_some() {
        not_supported.push("model and effort: only the Claude Code definition carries them".into());
    }
    Rendered {
        host: "omp".into(),
        path: format!("agents/{}.md", def.name),
        text: format!(
            "---\nname: {}\ndescription: {}\ntools: {}\n---\n\n{}",
            def.name,
            yaml_scalar(&def.description),
            tools.join(", "),
            reads_line(def) + &def.body
        ),
        not_supported,
    }
}

/// The agent file for one host.
pub fn render(def: &AgentDef, host: &str) -> Result<Rendered> {
    match host {
        "claude" => Ok(render_claude(def)),
        // The OMP file is still rendered for the project layer (`omp_agents`); the home update
        // no longer writes it, so `HOSTS` does not list it.
        "omp" => Ok(render_omp(def)),
        other => Err(format!("agent host not supported yet: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "---\nname: moai-x\ndescription: An agent.\nreadonly: true\nisolation: worktree\nshape: sequential\n---\n\nDo it.\n";

    #[test]
    fn a_source_parses_and_rejects_bad_frontmatter() {
        let def = parse(SAMPLE).unwrap();
        assert_eq!(def.name, "moai-x");
        assert!(def.readonly);
        assert_eq!(def.body, "Do it.\n");
        for (bad, why) in [
            (SAMPLE.replace("name: moai-x", "name: x"), "agent name"),
            (SAMPLE.replace("name: moai-x", "name: moai-X"), "agent name"),
            (
                SAMPLE.replace("readonly: true", "readonly: yes"),
                "readonly",
            ),
            (
                SAMPLE.replace("isolation: worktree", "isolation: vm"),
                "isolation",
            ),
            (SAMPLE.replace("shape: sequential", "shape: swarm"), "shape"),
            (SAMPLE.replace("shape: sequential\n", ""), "missing: shape"),
            (
                SAMPLE.replace("shape: sequential", "shape: sequential\nowner: x"),
                "unknown",
            ),
            (
                SAMPLE.replace("shape: sequential", "shape: sequential\nshape: fanout"),
                "repeated",
            ),
            (SAMPLE.replace("Do it.", "Do it.\n---\nmore"), "--- line"),
            (SAMPLE.replace("Do it.\n", ""), "instructions"),
            (SAMPLE.replacen("---\n", "", 1), "must start"),
        ] {
            let e = parse(&bad).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn reads_is_optional_and_strict_when_present() {
        assert!(parse(SAMPLE).unwrap().reads.is_empty());
        let with = |v: &str| {
            SAMPLE.replace(
                "shape: sequential",
                &format!("shape: sequential\nreads: {v}"),
            )
        };
        assert!(parse(&with("none")).unwrap().reads.is_empty());
        assert_eq!(
            parse(&with("internal/decide, internal/test-design"))
                .unwrap()
                .reads,
            ["internal/decide", "internal/test-design"]
        );
        for (bad, why) in [
            ("", "reads entries"),
            ("decide", "reads entries"),
            ("internal/Decide", "reads entries"),
            ("internal/../x", "reads entries"),
            ("internal/decide, none", "reads entries"),
            ("internal/decide, internal/decide", "repeated"),
        ] {
            let e = parse(&with(bad)).unwrap_err();
            assert!(e.contains(why), "{bad:?}: {e}");
        }
    }

    /// SPEC-20261204-research-model-effort: the optional `model` and `effort` keys parse with
    /// the official values only, render between the description and `disallowedTools` on
    /// Claude Code, and reach the OMP file only as one `not_supported` entry.
    #[test]
    fn model_and_effort_are_optional_strict_and_rendered_on_claude_only() {
        let with = |s: &str| {
            parse(&SAMPLE.replace("shape: sequential", &format!("shape: sequential\n{s}")))
        };
        let def = with("model: haiku\neffort: medium").unwrap();
        assert_eq!(def.model.as_deref(), Some("haiku"));
        assert_eq!(def.effort.as_deref(), Some("medium"));
        let plain = parse(SAMPLE).unwrap();
        assert!(plain.model.is_none() && plain.effort.is_none());
        for (bad, why) in [("model: glm-5.3", "model"), ("effort: ultra", "effort")] {
            let e = with(bad).unwrap_err();
            assert!(e.contains(why), "{bad:?}: {e}");
        }
        let claude = render(&def, "claude").unwrap().text;
        let front: Vec<&str> = claude.lines().skip(1).take_while(|l| *l != "---").collect();
        assert_eq!(
            front,
            [
                "name: moai-x",
                "description: \"An agent.\"",
                "model: haiku",
                "effort: medium",
                "disallowedTools: Write, Edit, NotebookEdit",
                "isolation: worktree",
            ],
            "{claude}"
        );
        let omp = render(&def, "omp").unwrap();
        assert!(
            omp.not_supported
                .iter()
                .any(|n| n.contains("model") && n.contains("effort")),
            "{:?}",
            omp.not_supported
        );
        assert!(!omp.text.contains("model: ") && !omp.text.contains("effort: "));
    }

    #[test]
    fn reads_render_as_one_generated_line_on_every_host() {
        let def = parse(&SAMPLE.replace(
            "shape: sequential",
            "shape: sequential\nreads: internal/review, internal/test-design",
        ))
        .unwrap();
        let line = "Read first, from the `moai` skill package: `references/internal/review.md`, `references/internal/test-design.md`. Read no other internal reference.\n\nDo it.\n";
        assert!(render(&def, "claude").unwrap().text.ends_with(line));
        let omp = render(&def, "omp").unwrap();
        assert!(omp.text.contains("references/internal/review.md"));
        // Without reads the output is unchanged.
        assert!(!render(&parse(SAMPLE).unwrap(), "claude")
            .unwrap()
            .text
            .contains("Read first"));
    }

    #[test]
    fn renderers_use_only_host_fields_and_name_what_they_cannot_express() {
        let def = parse(SAMPLE).unwrap();
        let claude = render(&def, "claude").unwrap();
        assert_eq!(claude.path, "agents/moai-x.md");
        assert_eq!(
            claude.text,
            "---\nname: moai-x\ndescription: \"An agent.\"\ndisallowedTools: Write, Edit, NotebookEdit\nisolation: worktree\n---\n\nDo it.\n"
        );
        assert!(claude.not_supported.is_empty());
        // The Codex rendering is gone; a host the installer does not know is refused.
        assert!(render(&def, "codex").is_err());
        let writer = parse(
            &SAMPLE
                .replace("readonly: true", "readonly: false")
                .replace("isolation: worktree", "isolation: none"),
        )
        .unwrap();
        assert!(!render(&writer, "claude")
            .unwrap()
            .text
            .contains("disallowedTools"));
        assert!(render(&def, "goose").is_err());
    }

    /// #2633: the OMP file names an explicit tool list without `task` (one nesting level,
    /// enforced by the host), drops `edit`/`write` for a read-only role, and names the
    /// per-call worktree isolation it cannot put in the file.
    #[test]
    fn omp_file_has_an_explicit_tool_list_without_task() {
        let def = parse(SAMPLE).unwrap();
        let omp = render(&def, "omp").unwrap();
        assert_eq!(omp.path, "agents/moai-x.md");
        assert_eq!(
            omp.text,
            "---\nname: moai-x\ndescription: \"An agent.\"\ntools: read, grep, glob, find, bash, web_search\n---\n\nDo it.\n"
        );
        assert_eq!(omp.not_supported.len(), 1);
        assert!(omp.not_supported[0].starts_with("isolation:"));
        let writer = parse(
            &SAMPLE
                .replace("readonly: true", "readonly: false")
                .replace("isolation: worktree", "isolation: none"),
        )
        .unwrap();
        let omp = render(&writer, "omp").unwrap();
        assert!(omp
            .text
            .contains("\ntools: read, grep, glob, find, bash, web_search, edit, write\n"));
        assert!(omp.not_supported.is_empty());
        for role in [&def, &writer] {
            let text = render(role, "omp").unwrap().text;
            let tools = text.lines().find(|l| l.starts_with("tools: ")).unwrap();
            assert!(!tools.split(", ").any(|t| t.ends_with("task")), "{tools}");
        }
    }
}
