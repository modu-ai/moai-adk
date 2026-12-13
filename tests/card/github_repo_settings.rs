//! This repository's GitHub settings: the Issue forms and their chooser config, the label
//! manifest, the pull request template, the previous-generation file list, the audit
//! instructions and the recorded GitHub fixtures. Each rule takes a file name and its text and
//! names the file when it refuses; each test runs it on the checked-in file, and most rules also
//! on a broken input. Some sub-rules have no broken input, among them: a form that is not a
//! mapping, an empty checklist, `outcome` not required, a scope without its non-scope line, an
//! empty contact link `name`, and refusals of a missing or wrongly typed value (a missing block,
//! a label group that is not a list, a name that is not text, a label without a name, a record
//! that is not an object, invalid JSON). Everything is read offline: nothing here shows how
//! GitHub renders a form or what the remote labels are now.

use crate::github_yaml_read::{crlf, file_text, hidden_breaks_are_refused, read, Yaml};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

type Checked = Result<(), String>;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const FORM_DIR: &str = ".github/ISSUE_TEMPLATE";
const CONFIG: &str = ".github/ISSUE_TEMPLATE/config.yml";
const LABELS: &str = ".github/moai/labels.yml";
const LABELS_README: &str = ".github/moai/README.md";
const REMOVED: &str = ".github/moai/removed-go-generation-paths.txt";
const PR_TEMPLATE: &str = ".github/pull_request_template.md";
const AUDIT_AGENT: &str = "agents/audit.md";
const FIXTURES: &str = "tests/fixtures/github";
const REMOTE_LABELS: &str = "tests/fixtures/github/labels.json";

/// The decided forms with the one `type:*` label each sets; the follow-up form sets none, its
/// type follows the original work.
const FORMS: [(&str, Option<&str>); 4] = [
    ("moai-bugfix.yml", Some("type:fix")),
    ("moai-feature.yml", Some("type:feature")),
    ("moai-followup.yml", None),
    ("moai-investigation.yml", Some("type:design")),
];

/// The public bug form (SPEC-20261213-issue-environment-block): read by people outside the team,
/// in English with Korean, so the rules of the team's own forms above do not apply to it.
const PUBLIC_FORM: &str = "bug-report.yml";

/// The record fields the inventory collector kept for an Issue and a pull request.
const ISSUE_FIELDS: [&str; 9] = [
    "number",
    "id",
    "node_id",
    "title",
    "state",
    "state_reason",
    "labels",
    "milestone",
    "type",
];
const PR_FIELDS: [&str; 5] = ["number", "id", "node_id", "state", "merged"];

/// A repository file with `\n` line ends whatever the checkout wrote.
fn repo(rel: &str) -> String {
    let text =
        fs::read_to_string(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    file_text(rel, &text).unwrap_or_else(|e| panic!("{e}"))
}

fn form_path(name: &str) -> String {
    format!("{FORM_DIR}/{name}")
}

fn need(ok: bool, file: &str, rule: impl std::fmt::Display) -> Checked {
    if ok {
        Ok(())
    } else {
        Err(format!("{file}: {rule}"))
    }
}

fn load(file: &str, text: &str) -> Result<Yaml, String> {
    read(text).map_err(|e| format!("{file}: {e}"))
}

fn at<'a>(node: &'a Yaml, path: &str) -> Option<&'a Yaml> {
    path.split('.').try_fold(node, |node, key| node.get(key))
}

fn text_at<'a>(file: &str, node: &'a Yaml, path: &str) -> Result<&'a str, String> {
    at(node, path)
        .and_then(Yaml::str)
        .ok_or_else(|| format!("{file}: no text at `{path}`"))
}

fn seq_at<'a>(file: &str, node: &'a Yaml, path: &str) -> Result<&'a [Yaml], String> {
    at(node, path)
        .and_then(Yaml::seq)
        .ok_or_else(|| format!("{file}: no list at `{path}`"))
}

/// A shape of a credential or a personal path. The needles are put together here so that this
/// file does not carry them.
fn secret_shape(text: &str) -> Option<String> {
    let key = ["s", "k-"].concat();
    let after_key = text
        .match_indices(&key)
        .any(|(i, _)| text[i + key.len()..].starts_with(|c: char| c.is_ascii_alphanumeric()));
    if after_key {
        return Some(key);
    }
    [
        ["gh", "p_"].concat(),
        ["github", "_pat_"].concat(),
        ["-----", "BEGIN"].concat(),
        ["/Us", "ers/"].concat(),
        ["C:", "\\\\"].concat(),
    ]
    .into_iter()
    .find(|needle| text.contains(needle.as_str()))
}

// ---- Issue forms ----

fn body(file: &str, text: &str) -> Result<Vec<Yaml>, String> {
    Ok(seq_at(file, &load(file, text)?, "body")?.to_vec())
}

fn block<'a>(file: &str, blocks: &'a [Yaml], id: &str) -> Result<&'a Yaml, String> {
    blocks
        .iter()
        .rev()
        .find(|b| b.get("id").and_then(Yaml::str) == Some(id))
        .ok_or_else(|| format!("{file}: no block `{id}`"))
}

fn required(file: &str, blocks: &[Yaml], id: &str) -> Checked {
    let found = at(block(file, blocks, id)?, "validations.required");
    need(
        found == Some(&Yaml::Bool(true)),
        file,
        format!("`{id}` is not required"),
    )
}

fn form_schema(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let form = load(file, text)?;
    need(form.map().is_some(), file, "the form is not a mapping")?;
    for key in ["name", "description", "body"] {
        need(form.get(key).is_some(), file, format!("missing `{key}`"))?;
    }
    for key in ["name", "description"] {
        let value = text_at(file, &form, key)?;
        need(!value.trim().is_empty(), file, format!("`{key}` is empty"))?;
    }
    for key in ["assignees", "projects", "type"] {
        need(form.get(key).is_none(), file, format!("sets `{key}`"))?;
    }
    let first = text.lines().next().unwrap_or("");
    need(
        first.contains("moai-template:"),
        file,
        "no moai-template: marker on the first line",
    )?;
    if let Some(shape) = secret_shape(text) {
        need(false, file, format!("secret shape `{shape}`"))?;
    }
    let mut ids = Vec::new();
    for block in seq_at(file, &form, "body")? {
        let kind = text_at(file, block, "type")?;
        need(
            ["markdown", "input", "textarea", "dropdown", "checkboxes"].contains(&kind),
            file,
            format!("block type `{kind}`"),
        )?;
        let attributes = block
            .get("attributes")
            .ok_or_else(|| format!("{file}: a block has no `attributes`"))?;
        if kind == "markdown" {
            need(
                attributes.get("value").is_some(),
                file,
                "a markdown block has no value",
            )?;
            continue;
        }
        let id = text_at(file, block, "id")?;
        let mut chars = id.chars();
        let head = chars.next().is_some_and(|c| c.is_ascii_lowercase());
        let tail = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        need(head && tail, file, format!("block id `{id}`"))?;
        ids.push(id);
        need(
            attributes.get("label").is_some(),
            file,
            format!("`{id}` has no label"),
        )?;
        if kind == "dropdown" {
            let options = seq_at(file, attributes, "options")?;
            let distinct = options
                .iter()
                .enumerate()
                .all(|(i, option)| !options[..i].contains(option));
            need(
                options.len() >= 2 && distinct,
                file,
                format!("dropdown `{id}` needs two or more distinct options"),
            )?;
        }
        if kind == "checkboxes" {
            for option in seq_at(file, attributes, "options")? {
                need(
                    option.get("label").is_some(),
                    file,
                    "a checkbox option has no label",
                )?;
            }
        }
    }
    let unique: BTreeSet<&&str> = ids.iter().collect();
    need(ids.len() == unique.len(), file, "block ids must be unique")?;
    need(
        !ids.is_empty(),
        file,
        "a form needs at least one input block",
    )
}

fn redaction_required(file: &str, text: &str) -> Checked {
    let blocks = body(file, text)?;
    let found: Vec<&Yaml> = blocks
        .iter()
        .filter(|b| b.get("id").and_then(Yaml::str) == Some("redaction"))
        .collect();
    need(
        found.len() == 1,
        file,
        "needs exactly one `redaction` block",
    )?;
    let options = seq_at(file, found[0], "attributes.options")?;
    // Only a YAML `true` counts; a quoted or other value does not make a box required.
    need(
        options
            .iter()
            .all(|o| o.get("required") == Some(&Yaml::Bool(true))),
        file,
        "a redaction option is not required",
    )
}

fn unchecked_and_on_hold(file: &str, text: &str) -> Checked {
    let blocks = body(file, text)?;
    let checklist = text_at(file, block(file, &blocks, "checklist")?, "attributes.value")?;
    let items: Vec<&str> = checklist.lines().filter(|l| !l.trim().is_empty()).collect();
    need(!items.is_empty(), file, "the checklist is empty")?;
    need(
        items.iter().all(|l| l.starts_with("- [ ] ")),
        file,
        "a checklist item does not start unchecked",
    )?;
    let decisions = text_at(file, block(file, &blocks, "decisions")?, "attributes.value")?;
    let key = "상태: ";
    let states: BTreeSet<String> = decisions
        .match_indices(key)
        .map(|(i, _)| {
            decisions[i + key.len()..]
                .chars()
                .take_while(|c| !c.is_whitespace())
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .collect();
    need(!states.is_empty(), file, "no decision state")?;
    need(
        states.iter().eq(["HOLD"].iter()),
        file,
        format!("a decision does not start on HOLD: {states:?}"),
    )
}

fn form_set(dir: &str, names: &[String]) -> Checked {
    let config = CONFIG.rsplit('/').next().unwrap_or(CONFIG);
    let mut found: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|n| n.ends_with(".yml") && *n != config)
        .collect();
    found.sort_unstable();
    let mut decided: Vec<&str> = FORMS.iter().map(|(name, _)| *name).collect();
    decided.push(PUBLIC_FORM);
    decided.sort_unstable();
    need(
        found == decided,
        dir,
        format!("the form set is {found:?}, decided {decided:?}"),
    )
}

fn type_label(file: &str, text: &str, expected: Option<&str>, known: &BTreeSet<String>) -> Checked {
    let form = load(file, text)?;
    let Some(expected) = expected else {
        return need(form.get("labels").is_none(), file, "sets labels");
    };
    let labels = seq_at(file, &form, "labels")?;
    need(
        labels == [Yaml::Str(expected.to_string())],
        file,
        format!("does not set exactly the one type label `{expected}`"),
    )?;
    // GitHub drops a form label that does not exist, so the manifest must list it.
    need(
        known.contains(expected),
        file,
        format!("`{expected}` is not in the manifest"),
    )?;
    need(
        expected.starts_with("type:"),
        file,
        format!("`{expected}` is not a type label"),
    )
}

/// `- AC-<n>: <text> · 검증: <text> · 결과: not_run`
fn is_acceptance_line(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("- AC-") else {
        return false;
    };
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    rest[digits..]
        .strip_prefix(": ")
        .and_then(|r| r.strip_suffix(" · 결과: not_run"))
        .is_some_and(|r| digits > 0 && r.contains(" · 검증: "))
}

fn agent_ready_fields(file: &str, text: &str) -> Checked {
    let blocks = body(file, text)?;
    let outcome = block(file, &blocks, "outcome")?;
    need(
        text_at(file, outcome, "type")? == "input",
        file,
        "`outcome` is not an input",
    )?;
    required(file, &blocks, "outcome")?;
    // The ids in order of first appearance; a block without an id counts once.
    let mut order: Vec<Option<&str>> = Vec::new();
    for b in &blocks {
        let id = b.get("id").and_then(Yaml::str);
        if !order.contains(&id) {
            order.push(id);
        }
    }
    need(
        order.get(2) == Some(&Some("outcome")),
        file,
        "the one-line outcome does not come right after redaction",
    )?;
    let scope = text_at(file, block(file, &blocks, "scope")?, "attributes.value")?;
    for field in ["비범위:", "탐색 단서:"] {
        need(
            scope.contains(field),
            file,
            format!("scope has no `{field}`"),
        )?;
    }
    required(file, &blocks, "scope")?;
    let acceptance = text_at(
        file,
        block(file, &blocks, "acceptance")?,
        "attributes.value",
    )?;
    required(file, &blocks, "acceptance")?;
    for line in acceptance.lines().filter(|l| !l.trim().is_empty()) {
        need(
            is_acceptance_line(line),
            file,
            format!("acceptance line shape: {line}"),
        )?;
    }
    need(
        text_at(file, block(file, &blocks, "dependencies")?, "type")? == "input",
        file,
        "`dependencies` is not an input",
    )?;
    let checklist = block(file, &blocks, "checklist")?;
    need(
        text_at(file, checklist, "attributes.label")? == "완료 정의",
        file,
        "the checklist label is not the done definition",
    )?;
    need(
        text_at(file, checklist, "attributes.value")?.contains("독립 AUDIT"),
        file,
        "the checklist asks for no independent AUDIT",
    )?;
    need(
        block(file, &blocks, "non-goals").is_err(),
        file,
        "has a `non-goals` block; non-goals are merged into scope",
    )
}

fn asks_boundary_behaviour(file: &str, text: &str) -> Checked {
    let blocks = body(file, text)?;
    let acceptance = text_at(
        file,
        block(file, &blocks, "acceptance")?,
        "attributes.value",
    )?;
    need(
        acceptance.contains("경계·실패 동작:"),
        file,
        "acceptance asks for no boundary behaviour",
    )
}

fn links_original_work(file: &str, text: &str) -> Checked {
    let blocks = body(file, text)?;
    required(file, &blocks, "origin")?;
    required(file, &blocks, "remaining")
}

/// SPEC-20261213-issue-environment-block REQ-14 and REQ-15: what a reporter must give, and an
/// optional environment field that names the command which fills it.
fn public_fields(file: &str, text: &str) -> Checked {
    let blocks = body(file, text)?;
    for id in ["version", "os", "install", "reproduction"] {
        required(file, &blocks, id)?;
    }
    let environment = block(file, &blocks, "environment")?;
    need(
        at(environment, "validations.required") != Some(&Yaml::Bool(true)),
        file,
        "`environment` is required, but a 3.x user has no command for it",
    )?;
    need(
        text_at(file, environment, "attributes.description")?
            .contains("`moai doctor --issue-info`"),
        file,
        "`environment` does not name `moai doctor --issue-info`",
    )
}

fn chooser_config(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let config = load(file, text)?;
    let keys = |node: &Yaml| -> BTreeSet<String> {
        node.map()
            .unwrap_or_default()
            .iter()
            .map(|(k, _)| k.clone())
            .collect()
    };
    let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    need(
        keys(&config) == set(&["blank_issues_enabled", "contact_links"]),
        file,
        "the keys are not blank_issues_enabled and contact_links",
    )?;
    need(
        config.get("blank_issues_enabled") == Some(&Yaml::Bool(false)),
        file,
        "blank Issues are not disabled",
    )?;
    let links = seq_at(file, &config, "contact_links")?;
    need(!links.is_empty(), file, "no contact link")?;
    for link in links {
        need(
            keys(link) == set(&["name", "url", "about"]),
            file,
            "a contact link's keys are not name, url and about",
        )?;
        need(
            text_at(file, link, "url")?.starts_with("https://"),
            file,
            "a contact link is not https",
        )?;
        for key in ["name", "about"] {
            need(
                !text_at(file, link, key)?.trim().is_empty(),
                file,
                format!("a contact link has an empty `{key}`"),
            )?;
        }
    }
    match secret_shape(text) {
        Some(shape) => need(false, file, format!("secret shape `{shape}`")),
        None => Ok(()),
    }
}

// ---- label manifest ----

/// The names under `reused` or `not_used`: groups of plain lists.
fn grouped(file: &str, doc: &Yaml, key: &str) -> Result<Vec<String>, String> {
    let groups = doc
        .get(key)
        .and_then(Yaml::map)
        .ok_or_else(|| format!("{file}: no groups at `{key}`"))?;
    let mut names = Vec::new();
    for (group, list) in groups {
        for name in list
            .seq()
            .ok_or_else(|| format!("{file}: `{key}.{group}` is not a list"))?
        {
            let name = name
                .str()
                .ok_or_else(|| format!("{file}: `{key}.{group}` holds a non-text name"))?;
            names.push(name.to_string());
        }
    }
    Ok(names)
}

/// The `- name:` entries under `added` or `proposed_not_created`, each with its name.
fn entries(file: &str, doc: &Yaml, key: &str) -> Result<Vec<(String, Yaml)>, String> {
    seq_at(file, doc, key)?
        .iter()
        .map(|item| Ok((text_at(file, item, "name")?.to_string(), item.clone())))
        .collect()
}

fn names(entries: &[(String, Yaml)]) -> Vec<String> {
    entries.iter().map(|(name, _)| name.clone()).collect()
}

/// Every label the manifest lists as in use: `reused` and `added`.
fn in_use(file: &str, doc: &Yaml) -> Result<Vec<String>, String> {
    let mut all = grouped(file, doc, "reused")?;
    all.extend(names(&entries(file, doc, "added")?));
    Ok(all)
}

fn labels_consistent(file: &str, text: &str) -> Checked {
    let doc = load(file, text)?;
    need(
        doc.get("schema_version") == Some(&Yaml::Int(1)),
        file,
        "schema_version is not 1",
    )?;
    let added = entries(file, &doc, "added")?;
    let proposed = entries(file, &doc, "proposed_not_created")?;
    let mut everything = grouped(file, &doc, "reused")?;
    everything.extend(names(&added));
    everything.extend(names(&proposed));
    let unique: BTreeSet<&String> = everything.iter().collect();
    need(
        everything.len() == unique.len(),
        file,
        "a label appears in more than one place",
    )?;
    for (name, item) in added.iter().chain(&proposed) {
        let color = text_at(file, item, "color")?;
        need(
            color.len() == 6
                && color
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
            file,
            format!("color of `{name}` is not six lower-case hex digits"),
        )?;
        let description = text_at(file, item, "description")?;
        need(
            !description.trim().is_empty(),
            file,
            format!("`{name}` has an empty description"),
        )?;
        need(
            description.chars().count() <= 100,
            file,
            format!("description of `{name}` is over 100 characters"),
        )?;
    }
    need(
        !everything.iter().any(|n| n.starts_with("status:")),
        file,
        "status is never a label",
    )?;
    let not_used = grouped(file, &doc, "not_used")?;
    let distinct: BTreeSet<&String> = not_used.iter().collect();
    need(
        not_used.len() == distinct.len(),
        file,
        "a not_used label is listed twice",
    )?;
    let both: Vec<&&String> = distinct.intersection(&unique).collect();
    need(
        both.is_empty(),
        file,
        format!("used and not_used at once: {both:?}"),
    )
}

fn taxonomy(file: &str, text: &str) -> Checked {
    let doc = load(file, text)?;
    let rc = in_use(file, &doc)?;
    let prefixes: BTreeSet<&str> = rc
        .iter()
        .filter_map(|n| n.split_once(':').map(|(p, _)| p))
        .collect();
    need(
        prefixes
            .iter()
            .eq(["area", "host", "needs", "priority", "type"].iter()),
        file,
        format!("label axes are {prefixes:?}"),
    )?;
    let mut priorities: Vec<&str> = rc
        .iter()
        .map(String::as_str)
        .filter(|n| n.starts_with("priority:"))
        .collect();
    priorities.sort_unstable();
    need(
        priorities == ["priority:P0", "priority:P1", "priority:P2", "priority:P3"],
        file,
        format!("priorities are {priorities:?}"),
    )?;
    let gates: Vec<&String> = rc.iter().filter(|n| n.starts_with("needs:")).collect();
    need(
        gates == ["needs:decision"],
        file,
        format!("gate markers are {gates:?}"),
    )?;
    need(
        rc.iter().any(|n| n == "type:design"),
        file,
        "no type:design",
    )?;
    let states = [
        "blocked",
        "in-progress",
        "ready",
        "review",
        "done",
        "kind:epic",
    ];
    need(
        !rc.iter().any(|n| states.contains(&n.as_str())),
        file,
        "a state label is in use",
    )?;
    need(
        seq_at(file, &doc, "proposed_not_created")?.is_empty(),
        file,
        "a proposed label is still not created",
    )
}

/// The recorded remote labels by name.
fn remote_labels(file: &str, text: &str) -> Result<BTreeMap<String, Value>, String> {
    let text = &file_text(file, text)?;
    let list: Vec<Value> = serde_json::from_str(text).map_err(|e| format!("{file}: {e}"))?;
    list.into_iter()
        .map(|item| match item["name"].as_str() {
            Some(name) => Ok((name.to_string(), item.clone())),
            None => Err(format!("{file}: a label has no name")),
        })
        .collect()
}

/// Offline against the recorded snapshot: a failure means the remote moved or the manifest
/// drifted, and neither is fixed by editing the snapshot by hand.
fn matches_remote(file: &str, text: &str, remote: &str) -> Checked {
    let doc = load(file, text)?;
    let remote = remote_labels(REMOTE_LABELS, remote)?;
    let missing = |names: Vec<String>| -> Vec<String> {
        names
            .into_iter()
            .filter(|n| !remote.contains_key(n))
            .collect()
    };
    let gone = missing(grouped(file, &doc, "reused")?);
    need(
        gone.is_empty(),
        file,
        format!("reused labels not on the remote: {gone:?}"),
    )?;
    // An `added` label is either not remote yet or equal to it: a sync only creates missing
    // labels and never edits, so a differing remote label would never converge.
    for (name, item) in entries(file, &doc, "added")? {
        if let Some(there) = remote.get(&name) {
            for key in ["color", "description"] {
                need(
                    there[key].as_str() == Some(text_at(file, &item, key)?),
                    file,
                    format!("{key} of `{name}` differs from the remote"),
                )?;
            }
        }
    }
    let created: Vec<String> = names(&entries(file, &doc, "proposed_not_created")?)
        .into_iter()
        .filter(|n| remote.contains_key(n))
        .collect();
    need(
        created.is_empty(),
        file,
        format!("proposed labels already on the remote: {created:?}"),
    )?;
    // Labels of the previous generation are documented as not used, never deleted.
    let gone = missing(grouped(file, &doc, "not_used")?);
    need(
        gone.is_empty(),
        file,
        format!("not_used labels not on the remote: {gone:?}"),
    )
}

fn label_scheme(file: &str, text: &str, remote: &str) -> Checked {
    let doc = load(file, text)?;
    let added: BTreeMap<String, Yaml> = entries(file, &doc, "added")?.into_iter().collect();
    let entry = |name: &str| {
        added
            .get(name)
            .ok_or_else(|| format!("{file}: `{name}` is not in `added`"))
    };
    for name in ["area:launcher", "area:statusline"] {
        need(
            text_at(file, entry(name)?, "color")? == "c2e0c6",
            file,
            format!("color of `{name}` is not the area color"),
        )?;
    }
    need(
        text_at(file, entry("area:update")?, "description")?.contains("Go"),
        file,
        "area:update does not name the Go migration",
    )?;
    let functional = seq_at(file, &doc, "reused.functional")?;
    for name in ["good first issue", "help wanted", "question"] {
        need(
            functional.contains(&Yaml::Str(name.to_string())),
            file,
            format!("`{name}` is not a reused functional label"),
        )?;
    }
    let mut listed: BTreeSet<String> = in_use(file, &doc)?.into_iter().collect();
    listed.extend(grouped(file, &doc, "not_used")?);
    let unlisted: Vec<String> = remote_labels(REMOTE_LABELS, remote)?
        .into_keys()
        .filter(|n| !listed.contains(n))
        .collect();
    need(
        unlisted.is_empty(),
        file,
        format!("remote labels the file does not list: {unlisted:?}"),
    )
}

fn readme_defines_labels(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    for sentence in [
        "`P1` (must ship in this RC)",
        "`P2` (this RC's scope, may move to the next rc)",
        "`area:workflow` | lane flow:",
        "`area:launcher` |",
        "`area:statusline` |",
    ] {
        need(
            text.contains(sentence),
            file,
            format!("missing `{sentence}`"),
        )?;
    }
    for old in ["(current queue)", "Remote labels in neither list"] {
        need(!text.contains(old), file, format!("still says `{old}`"))?;
    }
    Ok(())
}

// ---- pull request template, previous generation, audit instructions ----

fn pr_contract(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    for field in [
        "Refs #",
        "Moai-Claim:",
        "exact",
        "40자 SHA",
        "실행한 검사와 exit",
        "독립 review",
        "not_run",
        "blocked",
        "--body-file",
    ] {
        need(text.contains(field), file, format!("missing `{field}`"))?;
    }
    let closes = text.lines().any(|line| {
        let line = line.trim_start().to_lowercase();
        ["closes #", "fixes #", "resolves #"]
            .iter()
            .any(|word| line.starts_with(word))
    });
    need(!closes, file, "has an auto-close keyword")?;
    match secret_shape(text) {
        Some(shape) => need(false, file, format!("secret shape `{shape}`")),
        None => Ok(()),
    }
}

fn pr_names_rust_checker(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    need(
        !text.contains("tools/check_pr_self_audit.py"),
        file,
        "names the removed Python checker",
    )?;
    for command in [
        "`moai pr-self-audit-check`",
        "`moai pr-self-audit-check --reaudit --file BODY.md`",
    ] {
        need(text.contains(command), file, format!("missing {command}"))?;
    }
    Ok(())
}

fn removed_paths(text: &str) -> Vec<&str> {
    text.lines().filter(|l| !l.trim().is_empty()).collect()
}

fn not_recreated(file: &str, text: &str, exists: &dyn Fn(&str) -> bool) -> Checked {
    let text = &file_text(file, text)?;
    let removed = removed_paths(text);
    need(
        removed.len() == 23,
        file,
        format!("lists {} paths, not 23", removed.len()),
    )?;
    let unique: BTreeSet<&&str> = removed.iter().collect();
    need(unique.len() == 23, file, "lists a path twice")?;
    let back: Vec<&&str> = removed.iter().filter(|p| exists(p)).collect();
    need(
        back.is_empty(),
        file,
        format!("removed files exist again: {back:?}"),
    )
}

fn readme_records_removed(file: &str, text: &str, list: &str) -> Checked {
    let text = &file_text(file, text)?;
    let list = &file_text(REMOVED, list)?;
    let recorded = text
        .split_once("Removed paths:\n\n```text\n")
        .and_then(|(_, rest)| rest.split_once("\n```"))
        .map(|(block, _)| block)
        .ok_or_else(|| format!("{file}: no `Removed paths` block"))?;
    let mut recorded: Vec<&str> = recorded.lines().collect();
    let mut removed = removed_paths(list);
    recorded.sort_unstable();
    removed.sort_unstable();
    need(
        recorded == removed,
        file,
        "its removed paths differ from the list file",
    )
}

fn audit_reads_base(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    for sentence in [
        "git show <base-sha>:REVIEW.md",
        "git show <base-sha>:agents/audit.md",
        "judged by the base text",
    ] {
        need(
            text.contains(sentence),
            file,
            format!("missing `{sentence}`"),
        )?;
    }
    Ok(())
}

// ---- recorded fixtures ----

/// `@name.tld`: after the `@`, a run of domain characters with a dot that has something before
/// it and two lower-case letters after it.
fn mail_shape(text: &str) -> bool {
    text.match_indices('@').any(|(at, _)| {
        let rest = &text[at + 1..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
            .unwrap_or(rest.len());
        let run = &rest[..end];
        run.match_indices('.').any(|(dot, _)| {
            let after = run[dot + 1..].bytes().take(2);
            dot > 0 && after.filter(u8::is_ascii_lowercase).count() == 2
        })
    })
}

fn fixture_shapes(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    for needle in [
        ["gh", "p_"].concat(),
        ["github", "_pat_"].concat(),
        ["-----", "BEGIN"].concat(),
        ["/Us", "ers/"].concat(),
    ] {
        need(
            !text.contains(&needle),
            file,
            format!("secret shape `{needle}`"),
        )?;
    }
    need(!mail_shape(text), file, "email shape")
}

fn fixture_fields(file: &str, text: &str, fields: &[&str]) -> Checked {
    let text = &file_text(file, text)?;
    let items: Vec<Value> = serde_json::from_str(text).map_err(|e| format!("{file}: {e}"))?;
    let wanted: BTreeSet<&str> = fields.iter().copied().collect();
    for item in &items {
        let found: BTreeSet<&str> = item
            .as_object()
            .ok_or_else(|| format!("{file}: a record is not an object"))?
            .keys()
            .map(String::as_str)
            .collect();
        need(
            found == wanted,
            file,
            format!("a record has the fields {found:?}"),
        )?;
    }
    Ok(())
}

// ---- tests ----

/// `text` with the first `from` turned into `to`; the input must hold it.
fn with(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from:?} is not in the input");
    text.replacen(from, to, 1)
}

/// `text` with every `from` turned into `to`; the input must hold it.
fn with_all(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from:?} is not in the input");
    text.replace(from, to)
}

/// The refusal must name the file and be the one the broken input asks for.
fn refused(result: Checked, file: &str, rule: &str) {
    let error = result.expect_err(rule);
    assert!(error.starts_with(&format!("{file}: ")), "{error}");
    assert!(error.contains(rule), "{rule:?} expected, got: {error}");
}

fn feature() -> (String, String) {
    let path = form_path("moai-feature.yml");
    let text = repo(&path);
    (path, text)
}

#[test]
fn forms_parse_and_follow_the_form_schema() {
    for (name, _) in FORMS {
        let path = form_path(name);
        form_schema(&path, &repo(&path)).unwrap();
    }
    let (path, text) = feature();
    let secret = ["# gh", "p_x\n"].concat();
    for (broken, rule) in [
        (
            with(&text, "\ndescription: ", "\nsummary: "),
            "missing `description`",
        ),
        (
            with(&text, "\nname: ", "\nname: ''\nold: "),
            "`name` is empty",
        ),
        (
            with(&text, "\nname: ", "\nassignees: x\nname: "),
            "sets `assignees`",
        ),
        (
            with(&text, "moai-template:", "template:"),
            "no moai-template: marker",
        ),
        (format!("{text}{secret}"), "secret shape"),
        (
            with(&text, "- type: input\n", "- type: password\n"),
            "block type `password`",
        ),
        (
            with(
                &text,
                "  id: outcome\n  attributes:",
                "  id: outcome\n  extra:",
            ),
            "no `attributes`",
        ),
        (
            with(&text, "\n    value: ", "\n    other: "),
            "markdown block has no value",
        ),
        (
            with(&text, "  id: outcome\n", "  id: Outcome\n"),
            "block id `Outcome`",
        ),
        (
            with(
                &text,
                "  id: outcome\n  attributes:\n    label: ",
                "  id: outcome\n  attributes:\n    title: ",
            ),
            "`outcome` has no label",
        ),
        (
            with(&text, "    - host-neutral\n", ""),
            "two or more distinct options",
        ),
        (
            with(&text, "    - host-neutral\n", "    - claude\n"),
            "two or more distinct options",
        ),
        (
            with(&text, "    - label: ", "    - text: "),
            "checkbox option has no label",
        ),
        (
            with(&text, "  id: goal\n", "  id: outcome\n"),
            "block ids must be unique",
        ),
        (
            "# moai-template:x\nname: n\ndescription: d\nbody:\n- type: markdown\n  attributes:\n    value: v\n"
                .to_string(),
            "at least one input block",
        ),
    ] {
        refused(form_schema(&path, &broken), &path, rule);
    }
}

#[test]
fn redaction_checkbox_is_required_in_every_form() {
    for (name, _) in FORMS {
        let path = form_path(name);
        redaction_required(&path, &repo(&path)).unwrap();
    }
    let (path, text) = feature();
    for (broken, rule) in [
        (
            with(&text, "id: redaction", "id: redacted"),
            "exactly one `redaction`",
        ),
        (
            with(&text, "  id: goal\n", "  id: redaction\n"),
            "exactly one `redaction`",
        ),
        (
            with(&text, "      required: true\n", "      required: false\n"),
            "option is not required",
        ),
    ] {
        refused(redaction_required(&path, &broken), &path, rule);
    }
}

#[test]
fn checklist_starts_unchecked_and_decisions_start_on_hold() {
    for (name, _) in FORMS {
        let path = form_path(name);
        unchecked_and_on_hold(&path, &repo(&path)).unwrap();
    }
    let (path, text) = feature();
    for (broken, rule) in [
        (
            with(&text, "value: '- [ ] ", "value: '- [x] "),
            "does not start unchecked",
        ),
        (
            with(&text, "상태: HOLD", "상태: A"),
            "does not start on HOLD",
        ),
        (with(&text, "상태: HOLD", "state HOLD"), "no decision state"),
    ] {
        refused(unchecked_and_on_hold(&path, &broken), &path, rule);
    }
}

#[test]
fn form_set_is_the_decided_four_and_the_public_form() {
    let names: Vec<String> = fs::read_dir(Path::new(ROOT).join(FORM_DIR))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    form_set(FORM_DIR, &names).unwrap();
    let mut extra = names.clone();
    extra.push("blank.yml".to_string());
    refused(form_set(FORM_DIR, &extra), FORM_DIR, "the form set is");
    for missing in ["moai-followup.yml", PUBLIC_FORM] {
        let fewer: Vec<String> = names.iter().filter(|n| *n != missing).cloned().collect();
        refused(form_set(FORM_DIR, &fewer), FORM_DIR, "the form set is");
    }
}

/// SPEC-20261213-issue-environment-block AC-6 (REQ-14, REQ-15, REQ-16).
#[test]
fn public_bug_form_requires_its_fields_and_sets_type_fix() {
    let path = form_path(PUBLIC_FORM);
    let text = repo(&path);
    let manifest = load(LABELS, &repo(LABELS)).unwrap();
    let known: BTreeSet<String> = in_use(LABELS, &manifest).unwrap().into_iter().collect();
    let fix = Some("type:fix");
    form_schema(&path, &text).unwrap();
    redaction_required(&path, &text).unwrap();
    public_fields(&path, &text).unwrap();
    type_label(&path, &text, fix, &known).unwrap();

    for id in ["version", "os", "install", "reproduction"] {
        let start = text.find(&format!("  id: {id}\n")).unwrap();
        let (head, tail) = text.split_at(start);
        let optional = format!(
            "{head}{}",
            with(tail, "    required: true\n", "    required: false\n")
        );
        refused(
            public_fields(&path, &optional),
            &path,
            &format!("`{id}` is not required"),
        );
    }
    refused(
        redaction_required(
            &path,
            &with(&text, "      required: true\n", "      required: false\n"),
        ),
        &path,
        "option is not required",
    );
    for (broken, rule) in [
        (
            with(&text, "  id: reproduction\n", "  id: steps\n"),
            "no block `reproduction`",
        ),
        (
            with_all(&text, "moai doctor --issue-info", "moai doctor"),
            "does not name `moai doctor --issue-info`",
        ),
        (
            with(
                &text,
                "    render: text\n",
                "    render: text\n  validations:\n    required: true\n",
            ),
            "`environment` is required",
        ),
    ] {
        refused(public_fields(&path, &broken), &path, rule);
    }
    let two = with(
        &text,
        "- type:fix\nbody:",
        "- type:fix\n- type:feature\nbody:",
    );
    refused(
        type_label(&path, &two, fix, &known),
        &path,
        "exactly the one type label",
    );
}

#[test]
fn each_form_sets_at_most_its_one_decided_type_label() {
    let manifest = load(LABELS, &repo(LABELS)).unwrap();
    let known: BTreeSet<String> = in_use(LABELS, &manifest).unwrap().into_iter().collect();
    for (name, expected) in FORMS {
        let path = form_path(name);
        type_label(&path, &repo(&path), expected, &known).unwrap();
    }
    let (path, text) = feature();
    let two = with(
        &text,
        "- type:feature\nbody:",
        "- type:feature\n- type:fix\nbody:",
    );
    refused(
        type_label(&path, &two, Some("type:feature"), &known),
        &path,
        "exactly the one type label",
    );
    refused(
        type_label(&path, &text, Some("type:feature"), &BTreeSet::new()),
        &path,
        "not in the manifest",
    );
    let area = with(&text, "- type:feature\nbody:", "- area:cli\nbody:");
    refused(
        type_label(&path, &area, Some("area:cli"), &known),
        &path,
        "is not a type label",
    );
    let followup = form_path("moai-followup.yml");
    let labelled = format!("{}labels:\n- type:fix\n", repo(&followup));
    refused(
        type_label(&followup, &labelled, None, &known),
        &followup,
        "sets labels",
    );
}

#[test]
fn forms_carry_the_agent_ready_fields() {
    for (name, _) in FORMS {
        let path = form_path(name);
        agent_ready_fields(&path, &repo(&path)).unwrap();
    }
    let (path, text) = feature();
    for (broken, rule) in [
        (
            with(
                &text,
                "- type: input\n  id: outcome",
                "- type: textarea\n  id: outcome",
            ),
            "`outcome` is not an input",
        ),
        (
            with(
                &text,
                "- type: input\n  id: outcome",
                "- type: input\n  id: extra\n- type: input\n  id: outcome",
            ),
            "right after redaction",
        ),
        (with(&text, "탐색 단서:", "단서:"), "scope has no"),
        (
            with(
                &text,
                "<파일·함수·명령>'\n  validations:\n    required: true",
                "<파일·함수·명령>'\n  validations:\n    required: false",
            ),
            "`scope` is not required",
        ),
        (
            with(&text, "결과: not_run\n", "결과: passed\n"),
            "acceptance line shape",
        ),
        (
            with(
                &text,
                "결과: not_run'\n  validations:\n    required: true",
                "결과: not_run'\n  validations:\n    required: 'true'",
            ),
            "`acceptance` is not required",
        ),
        (
            with(
                &text,
                "- type: input\n  id: dependencies",
                "- type: textarea\n  id: dependencies",
            ),
            "`dependencies` is not an input",
        ),
        (
            with(&text, "label: 완료 정의", "label: 완료"),
            "not the done definition",
        ),
        (with(&text, "독립 AUDIT", "AUDIT"), "no independent AUDIT"),
        (
            with(&text, "  id: evidence\n", "  id: non-goals\n"),
            "`non-goals` block",
        ),
    ] {
        refused(agent_ready_fields(&path, &broken), &path, rule);
    }
    assert!(is_acceptance_line("- AC-12: a · 검증: b · 결과: not_run"));
    for line in [
        "- AC-: a · 검증: b · 결과: not_run",
        "- AC-1 a · 검증: b · 결과: not_run",
        "- AC-1: a · 결과: not_run",
        "- AC-1: a · 검증: b · 결과: not_run.",
        " - AC-1: a · 검증: b · 결과: not_run",
    ] {
        assert!(!is_acceptance_line(line), "{line}");
    }
}

#[test]
fn boundary_behaviour_is_asked_for_code_changes() {
    for name in ["moai-feature.yml", "moai-bugfix.yml", "moai-followup.yml"] {
        let path = form_path(name);
        let text = repo(&path);
        asks_boundary_behaviour(&path, &text).unwrap();
        let broken = with_all(&text, "경계·실패 동작:", "경계:");
        refused(
            asks_boundary_behaviour(&path, &broken),
            &path,
            "no boundary behaviour",
        );
    }
}

#[test]
fn followup_form_links_the_original_work() {
    let path = form_path("moai-followup.yml");
    let text = repo(&path);
    links_original_work(&path, &text).unwrap();
    for (end, rule) in [
        ("head: <40hex>'", "`origin` is not required"),
        (
            "이미 끝난 것은 적지 않습니다.",
            "`remaining` is not required",
        ),
    ] {
        let broken = with(
            &text,
            &format!("{end}\n  validations:\n    required: true"),
            &format!("{end}\n  validations:\n    required: false"),
        );
        refused(links_original_work(&path, &broken), &path, rule);
    }
}

#[test]
fn config_disables_blank_issues_and_links_https_only() {
    let text = repo(CONFIG);
    chooser_config(CONFIG, &text).unwrap();
    let secret = ["# gh", "p_x\n"].concat();
    for (broken, rule) in [
        (format!("{text}extra: 1\n"), "the keys are not"),
        (
            with(
                &text,
                "blank_issues_enabled: false",
                "blank_issues_enabled: true",
            ),
            "not disabled",
        ),
        (
            "blank_issues_enabled: false\ncontact_links: []\n".to_string(),
            "no contact link",
        ),
        (format!("{text}    extra: x\n"), "contact link's keys"),
        (with(&text, "url: https://", "url: http://"), "not https"),
        (
            with(&text, "    about: ", "    about: ''\n#"),
            "an empty `about`",
        ),
        (format!("{text}{secret}"), "secret shape"),
    ] {
        refused(chooser_config(CONFIG, &broken), CONFIG, rule);
    }
}

#[test]
fn label_manifest_is_consistent() {
    let text = repo(LABELS);
    labels_consistent(LABELS, &text).unwrap();
    let old = "description: Must be verified on Claude Code";
    let long = |n: usize| with(&text, old, &format!("description: {}", "x".repeat(n)));
    labels_consistent(LABELS, &long(100)).unwrap();
    for (broken, rule) in [
        (
            with(&text, "schema_version: 1", "schema_version: 2"),
            "schema_version is not 1",
        ),
        (
            with(&text, "    - type:fix\n", "    - type:feature\n"),
            "more than one place",
        ),
        (
            with(&text, "color: d4a5ff", "color: D4A5FF"),
            "six lower-case hex",
        ),
        (
            with(&text, "color: d4a5ff", "color: d4a5f"),
            "six lower-case hex",
        ),
        (with(&text, old, "description: ' '"), "empty description"),
        (long(101), "over 100 characters"),
        (
            with(&text, "    - type:fix\n", "    - status:fix\n"),
            "status is never a label",
        ),
        (
            with(&text, "    - bug\n", "    - bug\n    - bug\n"),
            "listed twice",
        ),
        (
            with(&text, "    - bug\n", "    - type:fix\n"),
            "used and not_used",
        ),
    ] {
        refused(labels_consistent(LABELS, &broken), LABELS, rule);
    }
}

#[test]
fn rc_axes_follow_the_decided_taxonomy() {
    let text = repo(LABELS);
    taxonomy(LABELS, &text).unwrap();
    let added = |name: &str| format!("added:\n  - name: {name}\n    color: ffffff\n");
    for (broken, rule) in [
        (
            with(&text, "    - area:ci\n", "    - kind:ci\n"),
            "label axes are",
        ),
        (
            with(&text, "    - priority:P3\n", "    - priority:P4\n"),
            "priorities are",
        ),
        (
            with(&text, "added:\n", &added("needs:review")),
            "gate markers are",
        ),
        (
            with(&text, "name: type:design", "name: type:designs"),
            "no type:design",
        ),
        (
            with(&text, "    - security\n", "    - ready\n"),
            "a state label",
        ),
        (
            with(
                &text,
                "proposed_not_created: []",
                "proposed_not_created:\n  - name: area:x",
            ),
            "still not created",
        ),
    ] {
        refused(taxonomy(LABELS, &broken), LABELS, rule);
    }
}

#[test]
fn label_manifest_matches_the_recorded_remote() {
    let text = repo(LABELS);
    let remote = repo(REMOTE_LABELS);
    matches_remote(LABELS, &text, &remote).unwrap();
    for (broken, rule) in [
        (
            with(&text, "    - type:fix\n", "    - type:no-such\n"),
            "reused labels not on the remote",
        ),
        (
            with(&text, "color: d4a5ff", "color: ffffff"),
            "color of `host:claude` differs",
        ),
        (
            with(&text, "Must be verified on Claude Code", "Other"),
            "description of `host:claude` differs",
        ),
        (
            with(
                &text,
                "proposed_not_created: []",
                "proposed_not_created:\n  - name: bug",
            ),
            "already on the remote",
        ),
        (
            with(&text, "    - bug\n", "    - no-such\n"),
            "not_used labels not on the remote",
        ),
    ] {
        refused(matches_remote(LABELS, &broken, &remote), LABELS, rule);
    }
}

#[test]
fn label_scheme_decisions_hold() {
    let text = repo(LABELS);
    let remote = repo(REMOTE_LABELS);
    label_scheme(LABELS, &text, &remote).unwrap();
    for (broken, rule) in [
        (
            with(
                &text,
                "area:launcher\n    color: c2e0c6",
                "area:launcher\n    color: ffffff",
            ),
            "color of `area:launcher`",
        ),
        (
            with(&text, "name: area:statusline", "name: area:status"),
            "`area:statusline` is not in `added`",
        ),
        (
            with(&text, "Go generation", "old generation"),
            "the Go migration",
        ),
        (
            with(&text, "    - help wanted\n", ""),
            "`help wanted` is not a reused",
        ),
        (
            with(&text, "    - bug\n", ""),
            "remote labels the file does not list",
        ),
    ] {
        refused(label_scheme(LABELS, &broken, &remote), LABELS, rule);
    }

    let readme = repo(LABELS_README);
    readme_defines_labels(LABELS_README, &readme).unwrap();
    for (broken, rule) in [
        (
            with_all(&readme, "`area:workflow` | lane flow:", "`area:workflow` |"),
            "missing `",
        ),
        (format!("{readme}(current queue)\n"), "still says"),
        (
            format!("{readme}Remote labels in neither list\n"),
            "still says",
        ),
    ] {
        refused(
            readme_defines_labels(LABELS_README, &broken),
            LABELS_README,
            rule,
        );
    }
}

#[test]
fn template_carries_the_rc1_pr_contract() {
    let text = repo(PR_TEMPLATE);
    pr_contract(PR_TEMPLATE, &text).unwrap();
    pr_contract(PR_TEMPLATE, &format!("{text}this closes #1\n")).unwrap();
    let secret = ["gh", "p_x\n"].concat();
    for (broken, rule) in [
        (
            with_all(&text, "Moai-Claim:", "Claim:"),
            "missing `Moai-Claim:`",
        ),
        (
            with_all(&text, "--body-file", "--body"),
            "missing `--body-file`",
        ),
        (format!("{text}Closes #1\n"), "auto-close"),
        (format!("{text}  fixes #2\n"), "auto-close"),
        (format!("{text}RESOLVES #3\n"), "auto-close"),
        (format!("{text}{secret}"), "secret shape"),
    ] {
        refused(pr_contract(PR_TEMPLATE, &broken), PR_TEMPLATE, rule);
    }
}

#[test]
fn template_names_the_rust_checker() {
    let text = repo(PR_TEMPLATE);
    pr_names_rust_checker(PR_TEMPLATE, &text).unwrap();
    for (broken, rule) in [
        (
            format!("{text}tools/check_pr_self_audit.py\n"),
            "removed Python checker",
        ),
        (
            with_all(&text, "`moai pr-self-audit-check`", "the checker"),
            "missing `moai pr-self-audit-check`",
        ),
        (
            with_all(&text, "--reaudit --file BODY.md`", "--file BODY.md`"),
            "--reaudit --file BODY.md",
        ),
    ] {
        refused(
            pr_names_rust_checker(PR_TEMPLATE, &broken),
            PR_TEMPLATE,
            rule,
        );
    }
}

#[test]
fn previous_generation_files_are_not_recreated() {
    let text = repo(REMOVED);
    let on_disk = |p: &str| Path::new(ROOT).join(p).exists();
    not_recreated(REMOVED, &text, &on_disk).unwrap();
    let paths = removed_paths(&text);
    let (first, second) = (paths[0], paths[1]);
    refused(
        not_recreated(REMOVED, &with(&text, first, ""), &on_disk),
        REMOVED,
        "lists 22 paths",
    );
    refused(
        not_recreated(REMOVED, &with(&text, first, second), &on_disk),
        REMOVED,
        "a path twice",
    );
    refused(
        not_recreated(REMOVED, &text, &|p| p == second),
        REMOVED,
        "exist again",
    );
}

#[test]
fn readme_records_the_same_removed_paths() {
    let readme = repo(LABELS_README);
    let list = repo(REMOVED);
    readme_records_removed(LABELS_README, &readme, &list).unwrap();
    let first = removed_paths(&list)[0];
    for (broken, rule) in [
        (
            with(&readme, &format!("{first}\n"), ""),
            "differ from the list file",
        ),
        (
            with(&readme, "Removed paths:", "Paths:"),
            "no `Removed paths` block",
        ),
    ] {
        refused(
            readme_records_removed(LABELS_README, &broken, &list),
            LABELS_README,
            rule,
        );
    }
}

#[test]
fn audit_instructions_read_the_review_rules_from_the_base_ref() {
    let text = repo(AUDIT_AGENT);
    audit_reads_base(AUDIT_AGENT, &text).unwrap();
    for sentence in [
        "git show <base-sha>:REVIEW.md",
        "git show <base-sha>:agents/audit.md",
        "judged by the base text",
    ] {
        let broken = with_all(&text, sentence, "read it");
        refused(
            audit_reads_base(AUDIT_AGENT, &broken),
            AUDIT_AGENT,
            sentence,
        );
    }
}

// ---- line breaks another reader sees ----

/// A rule on one text: the file that text is, where a break hides content in it
/// (`(after, before, hidden)`) and the rule.
type TextRule = (
    String,
    (&'static str, &'static str, &'static str),
    Box<dyn Fn(&str) -> Checked>,
);

fn on(
    file: &str,
    place: (&'static str, &'static str, &'static str),
    rule: fn(&str, &str) -> Checked,
) -> TextRule {
    let name = file.to_string();
    (name.clone(), place, Box::new(move |text| rule(&name, text)))
}

/// Every rule that takes file text, once for each text it takes; `form_set` takes names.
fn text_rules() -> Vec<TextRule> {
    let feature = form_path("moai-feature.yml");
    let followup = form_path("moai-followup.yml");
    let mut rules = vec![
        on(&feature, ("\n", "#", "assignees: x\n"), form_schema),
        on(
            &feature,
            ("  id: redaction\n", "#", "  required: false\n"),
            redaction_required,
        ),
        // The break would join an unchecked item and a checked one into one line.
        on(
            &feature,
            ("value: '- [ ] ", "a", "- [x] b "),
            unchecked_and_on_hold,
        ),
        on(
            &feature,
            ("  id: outcome\n", "#", "  id: non-goals\n"),
            agent_ready_fields,
        ),
        on(
            &feature,
            ("  id: acceptance\n", "#", "  extra: x\n"),
            asks_boundary_behaviour,
        ),
        on(
            &followup,
            ("  id: origin\n", "#", "  extra: x\n"),
            links_original_work,
        ),
        on(
            CONFIG,
            (
                "blank_issues_enabled: false\n",
                "#",
                "blank_issues_enabled: true\n",
            ),
            chooser_config,
        ),
        on(
            LABELS,
            ("    - bug\n", "#", "    - status:x\n"),
            labels_consistent,
        ),
        on(
            LABELS,
            ("    - priority:P3\n", "#", "    - priority:P4\n"),
            taxonomy,
        ),
        on(
            LABELS_README,
            ("\n", "", "(current queue)"),
            readme_defines_labels,
        ),
        // The break would put the keyword at the start of a line.
        on(PR_TEMPLATE, ("\n", "see", "Closes #1"), pr_contract),
        on(
            PR_TEMPLATE,
            ("\n", "#", "tools/check_pr_self_audit.py"),
            pr_names_rust_checker,
        ),
        on(AUDIT_AGENT, ("\n", "#", "x"), audit_reads_base),
        on(REMOTE_LABELS, ("[\n", "", ""), fixture_shapes),
        on(
            &form_path(PUBLIC_FORM),
            ("  id: environment\n", "#", "  extra: x\n"),
            public_fields,
        ),
    ];

    let label_place = ("    - bug\n", "#", "    - no-such\n");
    let json_place = ("[\n", "", "");
    let more: [TextRule; 9] = [
        (
            feature.clone(),
            ("labels:\n- type:feature\n", "#", "- type:fix\n"),
            Box::new(move |text| {
                let known = BTreeSet::from(["type:feature".to_string()]);
                type_label(&feature, text, Some("type:feature"), &known)
            }),
        ),
        (
            LABELS.to_string(),
            label_place,
            Box::new(|text| matches_remote(LABELS, text, &repo(REMOTE_LABELS))),
        ),
        (
            REMOTE_LABELS.to_string(),
            json_place,
            Box::new(|remote| matches_remote(LABELS, &repo(LABELS), remote)),
        ),
        (
            LABELS.to_string(),
            label_place,
            Box::new(|text| label_scheme(LABELS, text, &repo(REMOTE_LABELS))),
        ),
        (
            REMOTE_LABELS.to_string(),
            json_place,
            Box::new(|remote| label_scheme(LABELS, &repo(LABELS), remote)),
        ),
        // The break would hide a second path inside the line of the first.
        (
            REMOVED.to_string(),
            ("\n", "x", ".github/other"),
            Box::new(|text| not_recreated(REMOVED, text, &|_| false)),
        ),
        (
            LABELS_README.to_string(),
            ("Removed paths:\n\n```text\n", "", "x"),
            Box::new(|text| readme_records_removed(LABELS_README, text, &repo(REMOVED))),
        ),
        (
            REMOVED.to_string(),
            ("\n", "", "x"),
            Box::new(|list| readme_records_removed(LABELS_README, &repo(LABELS_README), list)),
        ),
        (
            format!("{FIXTURES}/prs.json"),
            json_place,
            Box::new(|text| fixture_fields(&format!("{FIXTURES}/prs.json"), text, &PR_FIELDS)),
        ),
    ];
    rules.extend(more);
    rules
}

#[test]
fn every_settings_rule_refuses_a_hidden_line_break() {
    for (file, place, rule) in text_rules() {
        hidden_breaks_are_refused(&file, &repo(&file), place, rule);
    }
}

#[test]
fn every_settings_rule_accepts_a_crlf_copy() {
    for (file, _, rule) in text_rules() {
        rule(&crlf(&repo(&file))).unwrap_or_else(|e| panic!("CRLF {file}: {e}"));
    }
    for (name, expected) in FORMS {
        let path = form_path(name);
        let text = crlf(&repo(&path));
        form_schema(&path, &text).unwrap();
        redaction_required(&path, &text).unwrap();
        unchecked_and_on_hold(&path, &text).unwrap();
        agent_ready_fields(&path, &text).unwrap();
        let known = expected.iter().map(|label| label.to_string()).collect();
        type_label(&path, &text, expected, &known).unwrap();
    }
}

#[test]
fn fixtures_carry_no_secret_or_personal_shapes() {
    let mut paths: Vec<_> = fs::read_dir(Path::new(ROOT).join(FIXTURES))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "{FIXTURES} is empty");
    for name in &paths {
        let path = format!("{FIXTURES}/{name}");
        fixture_shapes(&path, &repo(&path)).unwrap();
    }
    for (name, fields) in [
        ("issues-open.json", &ISSUE_FIELDS[..]),
        ("issues-closed.json", &ISSUE_FIELDS[..]),
        ("prs.json", &PR_FIELDS[..]),
    ] {
        let path = format!("{FIXTURES}/{name}");
        fixture_fields(&path, &repo(&path), fields).unwrap();
    }

    let file = "planted.json";
    for planted in [
        ["gh", "p_x"].concat(),
        ["github", "_pat_x"].concat(),
        ["-----", "BEGIN KEY"].concat(),
        ["/Us", "ers/x"].concat(),
    ] {
        refused(fixture_shapes(file, &planted), file, "secret shape");
    }
    for planted in ["a@example.invalid", "@..com", "x@a-b.co.k"] {
        refused(fixture_shapes(file, planted), file, "email shape");
    }
    for clean in ["x@y.c", "@.com", "a@b", "@type and v1.com", "a@b.C0"] {
        fixture_shapes(file, clean).unwrap();
    }
    let record = r#"[{"number":1,"id":2,"node_id":"n","state":"open","merged":false}]"#;
    fixture_fields(file, record, &PR_FIELDS).unwrap();
    for broken in [
        with(
            record,
            "\"merged\":false",
            "\"merged\":false,\"body\":\"b\"",
        ),
        with(record, ",\"merged\":false", ""),
    ] {
        refused(
            fixture_fields(file, &broken, &PR_FIELDS),
            file,
            "has the fields",
        );
    }
}
