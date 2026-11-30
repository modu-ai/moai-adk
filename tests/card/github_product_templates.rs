//! The product templates under `templates/github/`, which a generated project receives: their
//! manifest, the Issue forms in each language and the product label list. Each rule takes a file
//! name and its text and names the file when it refuses; each test runs it on the checked-in
//! files and on broken input. Nothing here shows how GitHub renders a form.

use crate::github_yaml_read::{crlf, file_text, hidden_breaks_are_refused, read, Yaml};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};

type Checked = Result<(), String>;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const TEMPLATES: &str = "templates/github";
const MANIFEST: &str = "templates/github/manifest.json";
const PRODUCT_LABELS: &str = "templates/github/labels.yml";
const REPO_LABELS: &str = ".github/moai/labels.yml";
const LANGS: [&str; 2] = ["en", "ko"];
const FORM_NAMES: [&str; 4] = [
    "moai-bugfix.yml",
    "moai-feature.yml",
    "moai-followup.yml",
    "moai-investigation.yml",
];
const ENTRY_FIELDS: [&str; 10] = [
    "template_path",
    "derived_from",
    "target_path",
    "template_sha256",
    "template_version",
    "license",
    "variables",
    "generation_condition",
    "managed_scope",
    "language",
];

fn repo_bytes(rel: &str) -> Vec<u8> {
    fs::read(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// A repository file with `\n` line ends whatever the checkout wrote.
fn repo(rel: &str) -> String {
    let text = String::from_utf8(repo_bytes(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    file_text(rel, &text).unwrap_or_else(|e| panic!("{e}"))
}

/// The names in a folder with whether each is a folder, in name order.
fn dir_names(rel: &str) -> Vec<(String, bool)> {
    let mut names: Vec<(String, bool)> = fs::read_dir(Path::new(ROOT).join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, entry.file_type().unwrap().is_dir())
        })
        .collect();
    names.sort();
    names
}

/// Every file below `dir`; a link counts as a file and is not followed.
fn walk(dir: &str, out: &mut Vec<String>) {
    for (name, is_dir) in dir_names(dir) {
        let path = format!("{dir}/{name}");
        if is_dir {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// `(language, path)` of every `<language>/ISSUE_TEMPLATE/*.yml`; none at all is a failure, so
/// no per-form rule passes on nothing.
fn forms() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (lang, is_dir) in dir_names(TEMPLATES) {
        let dir = format!("{TEMPLATES}/{lang}/ISSUE_TEMPLATE");
        if is_dir && Path::new(ROOT).join(&dir).is_dir() {
            for (name, _) in dir_names(&dir) {
                if name.ends_with(".yml") {
                    out.push((lang.clone(), format!("{dir}/{name}")));
                }
            }
        }
    }
    assert!(!out.is_empty(), "{TEMPLATES}: no Issue form");
    out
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

fn text_of<'a>(file: &str, node: &'a Yaml, key: &str) -> Result<&'a str, String> {
    node.get(key)
        .and_then(Yaml::str)
        .ok_or_else(|| format!("{file}: no text at `{key}`"))
}

fn seq_of<'a>(file: &str, node: &'a Yaml, key: &str) -> Result<&'a [Yaml], String> {
    node.get(key)
        .and_then(Yaml::seq)
        .ok_or_else(|| format!("{file}: no list at `{key}`"))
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
        ["/ho", "me/"].concat(),
        ["C:", "\\\\"].concat(),
        ["PV", "T_"].concat(),
    ]
    .into_iter()
    .find(|needle| text.contains(needle.as_str()))
}

fn no_secret(file: &str, text: &str) -> Checked {
    match secret_shape(text) {
        Some(shape) => need(false, file, format!("secret shape `{shape}`")),
        None => Ok(()),
    }
}

// ---- manifest ----

fn manifest_doc(file: &str, text: &str) -> Result<Value, String> {
    let text = &file_text(file, text)?;
    serde_json::from_str(text).map_err(|e| format!("{file}: {e}"))
}

/// The `files` entries; an empty list is refused so no per-entry rule passes on nothing.
fn entries(file: &str, text: &str) -> Result<Vec<Value>, String> {
    let doc = manifest_doc(file, text)?;
    match doc["files"].as_array() {
        Some(files) if !files.is_empty() => Ok(files.clone()),
        _ => Err(format!("{file}: lists no file")),
    }
}

fn field<'a>(file: &str, entry: &'a Value, key: &str) -> Result<&'a str, String> {
    entry[key]
        .as_str()
        .ok_or_else(|| format!("{file}: no text at `{key}`"))
}

/// The repository file a template derives from; `None` for a template of its own.
fn derived_from<'a>(file: &str, entry: &'a Value) -> Result<Option<&'a str>, String> {
    match entry.get("derived_from") {
        Some(Value::Null) => Ok(None),
        Some(Value::String(path)) if !path.is_empty() => Ok(Some(path)),
        _ => Err(format!("{file}: derived_from is neither null nor a path")),
    }
}

fn manifest_lists_every_file(file: &str, text: &str, on_disk: &[String]) -> Checked {
    let doc = manifest_doc(file, text)?;
    need(
        doc["schema_version"].as_i64() == Some(2),
        file,
        "schema_version is not 2",
    )?;
    let entries = entries(file, text)?;
    let mut listed = BTreeSet::new();
    for entry in &entries {
        let path = field(file, entry, "template_path")?;
        need(listed.insert(path), path, "is listed twice")?;
        need(
            on_disk.iter().any(|d| d == path),
            path,
            "is listed but is not a template file",
        )?;
    }
    for path in on_disk {
        need(
            listed.contains(path.as_str()),
            path,
            "is not listed in the manifest",
        )?;
    }
    let mut targets = BTreeSet::new();
    for entry in &entries {
        let path = field(file, entry, "template_path")?;
        let keys: BTreeSet<&str> = entry
            .as_object()
            .ok_or_else(|| format!("{path}: the entry is not an object"))?
            .keys()
            .map(String::as_str)
            .collect();
        need(
            keys == ENTRY_FIELDS.into_iter().collect(),
            path,
            format!("has the fields {keys:?}"),
        )?;
        let target = field(path, entry, "target_path")?;
        let language = &entry["language"];
        // One target per language: the en and ko variants of a form share its target path.
        need(
            targets.insert((target, language.to_string())),
            path,
            "repeats the target and language of another entry",
        )?;
        if derived_from(path, entry)?.is_some() {
            let known = language.as_str().filter(|l| LANGS.contains(l));
            let lang = known.ok_or_else(|| format!("{path}: language is not en or ko"))?;
            need(
                path.starts_with(&format!("{TEMPLATES}/{lang}/")),
                path,
                "is not under the folder of its language",
            )?;
        } else {
            need(
                language.is_null(),
                path,
                "has a language but derives from nothing",
            )?;
        }
        let hash = field(path, entry, "template_sha256")?;
        need(
            hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
            path,
            "template_sha256 is not 64 lower-case hex digits",
        )?;
        need(
            target.starts_with(".github/") && !target.contains(".."),
            path,
            format!("target_path `{target}`"),
        )?;
    }
    Ok(())
}

/// The recorded hash is of the raw bytes: a changed line ending changes it too.
fn hash_is_the_template(file: &str, bytes: &[u8], recorded: &str) -> Checked {
    let found: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    need(
        found == recorded,
        file,
        format!("sha256 is {found}, the manifest records {recorded}"),
    )
}

/// The type, id, required flag and dropdown option count of each block, and the `labels:`.
type Shape = (Vec<(Yaml, Option<Yaml>, bool, usize)>, Option<Yaml>);

fn shape(file: &str, text: &str) -> Result<Shape, String> {
    let form = load(file, text)?;
    let mut blocks = Vec::new();
    for block in seq_of(file, &form, "body")? {
        let kind = block
            .get("type")
            .ok_or_else(|| format!("{file}: a block has no type"))?;
        let required = match block.get("validations") {
            None => false,
            Some(v) if v.map().is_some() => match v.get("required") {
                None | Some(Yaml::Bool(false)) => false,
                Some(Yaml::Bool(true)) => true,
                Some(_) => return Err(format!("{file}: `required` is not a boolean")),
            },
            Some(_) => return Err(format!("{file}: `validations` is not a mapping")),
        };
        let options = match block.get("attributes") {
            None => 0,
            Some(a) if a.map().is_some() => match a.get("options") {
                None | Some(Yaml::Null) => 0,
                Some(Yaml::Seq(items)) => items.len(),
                Some(_) => return Err(format!("{file}: `options` is not a list")),
            },
            Some(_) => return Err(format!("{file}: `attributes` is not a mapping")),
        };
        blocks.push((kind.clone(), block.get("id").cloned(), required, options));
    }
    Ok((blocks, form.get("labels").cloned()))
}

/// A derived form is not byte-identical to its repository form but keeps its structure.
fn derived_forms_keep_structure(
    file: &str,
    text: &str,
    forms: usize,
    open: &dyn Fn(&str) -> String,
) -> Checked {
    let mut derived = 0;
    for entry in entries(file, text)? {
        let path = field(file, &entry, "template_path")?;
        let Some(origin) = derived_from(path, &entry)? else {
            continue;
        };
        derived += 1;
        need(
            entry["variables"] == json!([]),
            path,
            "a derived form declares variables",
        )?;
        let (blocks, labels) = shape(path, &open(path))?;
        let (their_blocks, their_labels) = shape(origin, &open(origin))?;
        need(
            blocks == their_blocks,
            path,
            format!("its blocks differ from those of {origin}"),
        )?;
        need(
            labels == their_labels,
            path,
            format!("its labels differ from those of {origin}"),
        )?;
    }
    need(
        derived == forms,
        file,
        format!("derives {derived} forms, the template folders hold {forms}"),
    )
}

/// Every listed file, with its template path, passes `rule`.
fn each_listed_file(
    file: &str,
    text: &str,
    open: &dyn Fn(&str) -> String,
    rule: &dyn Fn(&str, &str) -> Checked,
) -> Checked {
    for entry in entries(file, text)? {
        let path = field(file, &entry, "template_path")?;
        rule(path, &file_text(path, &open(path))?)?;
    }
    Ok(())
}

/// The renderer refuses a placeholder left in rendered bytes.
fn no_unresolved(file: &str, text: &str, open: &dyn Fn(&str) -> String) -> Checked {
    let doc = manifest_doc(file, text)?;
    let pattern = field(file, &doc, "placeholder_pattern")?;
    need(!pattern.is_empty(), file, "placeholder_pattern is empty")?;
    each_listed_file(file, text, open, &|path, body| {
        need(
            !body.contains(pattern),
            path,
            format!("holds the placeholder `{pattern}`"),
        )
    })
}

// ---- forms ----

fn four_forms(dir: &str, names: &[String]) -> Checked {
    let mut found: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|n| n.ends_with(".yml"))
        .collect();
    found.sort_unstable();
    need(found == FORM_NAMES, dir, format!("the forms are {found:?}"))
}

fn form_languages(dir: &str, languages: &BTreeSet<&str>) -> Checked {
    need(
        languages.iter().eq(LANGS.iter()),
        dir,
        format!("the form languages are {languages:?}"),
    )
}

fn is_hangul(c: char) -> bool {
    ('\u{ac00}'..='\u{d7a3}').contains(&c)
}

fn written_in(file: &str, text: &str, lang: &str) -> Checked {
    let text = &file_text(file, text)?;
    let form = load(file, text)?;
    if lang == "en" {
        return match text.chars().find(|c| is_hangul(*c)) {
            Some(found) => need(false, file, format!("the en form holds Korean `{found}`")),
            None => Ok(()),
        };
    }
    let name = text_of(file, &form, "name")?;
    let description = text_of(file, &form, "description")?;
    need(
        name.chars().chain(description.chars()).any(is_hangul),
        file,
        "name and description hold no Korean text",
    )
}

fn form_schema(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let form = load(file, text)?;
    for key in ["name", "description", "body"] {
        need(form.get(key).is_some(), file, format!("missing `{key}`"))?;
    }
    let name = text_of(file, &form, "name")?;
    need(
        name.trim().chars().count() > 3,
        file,
        "`name` is not over three characters",
    )?;
    // `labels` is allowed: each form sets its one `type:*` label.
    for key in ["assignees", "projects", "type"] {
        need(form.get(key).is_none(), file, format!("sets `{key}`"))?;
    }
    no_secret(file, text)?;
    let blocks = seq_of(file, &form, "body")?;
    let mut ids = BTreeSet::new();
    for block in blocks {
        let kind = text_of(file, block, "type")?;
        need(
            ["markdown", "input", "textarea", "dropdown", "checkboxes"].contains(&kind),
            file,
            format!("block type `{kind}`"),
        )?;
        if kind == "markdown" {
            continue;
        }
        let id = text_of(file, block, "id")?;
        let head = id.starts_with(|c: char| c.is_ascii_lowercase());
        let rest = id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        need(head && rest, file, format!("block id `{id}`"))?;
        need(ids.insert(id), file, "block ids must be unique")?;
    }
    let redaction: Vec<&Yaml> = blocks
        .iter()
        .filter(|b| b.get("id").and_then(Yaml::str) == Some("redaction"))
        .collect();
    need(
        redaction.len() == 1,
        file,
        "needs exactly one `redaction` block",
    )?;
    let options = redaction[0]
        .get("attributes")
        .and_then(|a| a.get("options"))
        .and_then(Yaml::seq)
        .ok_or_else(|| format!("{file}: `redaction` has no options"))?;
    need(
        options
            .iter()
            .all(|o| o.get("required") == Some(&Yaml::Bool(true))),
        file,
        "a redaction option is not required",
    )
}

// ---- labels and leaks ----

fn label_template(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let doc = load(file, text)?;
    need(
        doc.get("schema_version") == Some(&Yaml::Int(2)),
        file,
        "schema_version is not 2",
    )?;
    no_secret(file, text)
}

/// Text that is true only of this repository: its owner, name, Issue numbers, release line or a
/// home path.
fn repository_leak(text: &str) -> Option<String> {
    let number = text.match_indices('#').any(|(i, _)| {
        let digits = text[i + 1..].bytes().take(3);
        digits.filter(u8::is_ascii_digit).count() == 3
    });
    if number {
        return Some("an Issue number".to_string());
    }
    [
        "modu-ai".to_string(),
        "moai-adk".to_string(),
        "v2026".to_string(),
        ["/Us", "ers/"].concat(),
        ["/ho", "me/"].concat(),
    ]
    .into_iter()
    .find(|needle| text.contains(needle.as_str()))
}

fn carries_nothing_of_this_repository(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    match repository_leak(text) {
        Some(leak) => need(false, file, format!("carries `{leak}`")),
        None => Ok(()),
    }
}

fn label_names<'a>(file: &str, labels: &'a [Yaml]) -> Result<Vec<&'a str>, String> {
    labels
        .iter()
        .map(|label| text_of(file, label, "name"))
        .collect()
}

fn product_label_list(file: &str, text: &str) -> Checked {
    let doc = load(file, text)?;
    // `reused` and `not_used` describe a remote; a new repository has no labels yet.
    for key in ["reused", "not_used"] {
        need(doc.get(key).is_none(), file, format!("has `{key}`"))?;
    }
    let labels = seq_of(file, &doc, "labels")?;
    let names = label_names(file, labels)?;
    let unique: BTreeSet<&str> = names.iter().copied().collect();
    need(unique.len() == names.len(), file, "a label is listed twice")?;
    for (label, name) in labels.iter().zip(&names) {
        let color = text_of(file, label, "color")?;
        need(
            color.len() == 6
                && color
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
            file,
            format!("color of `{name}` is not six lower-case hex digits"),
        )?;
        need(
            !text_of(file, label, "description")?.trim().is_empty(),
            file,
            format!("`{name}` has an empty description"),
        )?;
    }
    // A project defines its own areas.
    need(
        !names.iter().any(|n| n.starts_with("area:")),
        file,
        "seeds an `area:` label",
    )?;
    let axis = |prefix: &str| -> Vec<&str> {
        unique
            .iter()
            .copied()
            .filter(|n| n.starts_with(prefix))
            .collect()
    };
    let types = axis("type:");
    need(
        types
            == [
                "type:chore",
                "type:ci",
                "type:design",
                "type:docs",
                "type:feature",
                "type:fix",
                "type:refactor",
                "type:test",
            ],
        file,
        format!("the types are {types:?}"),
    )?;
    let priorities = axis("priority:");
    need(
        priorities == ["priority:P0", "priority:P1", "priority:P2", "priority:P3"],
        file,
        format!("the priorities are {priorities:?}"),
    )?;
    need(
        unique.contains("needs:decision"),
        file,
        "has no `needs:decision`",
    )
}

fn product_names(file: &str, text: &str) -> Result<BTreeSet<String>, String> {
    let doc = load(file, text)?;
    let names = label_names(file, seq_of(file, &doc, "labels")?)?;
    Ok(names.into_iter().map(str::to_string).collect())
}

/// The names this repository's manifest has in use: the groups of `reused` and the `added` list.
fn repository_names(file: &str, text: &str) -> Result<BTreeSet<String>, String> {
    let doc = load(file, text)?;
    let groups = doc
        .get("reused")
        .and_then(Yaml::map)
        .ok_or_else(|| format!("{file}: no groups at `reused`"))?;
    let mut names = BTreeSet::new();
    for (group, list) in groups {
        for name in list
            .seq()
            .ok_or_else(|| format!("{file}: `reused.{group}` is not a list"))?
        {
            let name = name
                .str()
                .ok_or_else(|| format!("{file}: `reused.{group}` holds a non-text name"))?;
            names.insert(name.to_string());
        }
    }
    let added = label_names(file, seq_of(file, &doc, "added")?)?;
    names.extend(added.into_iter().map(str::to_string));
    Ok(names)
}

/// GitHub silently drops a form label the repository does not have.
fn form_labels_exist(file: &str, text: &str, product: &BTreeSet<String>) -> Checked {
    let form = load(file, text)?;
    if form.get("labels").is_none() {
        return Ok(());
    }
    for label in seq_of(file, &form, "labels")? {
        need(
            label.str().is_some_and(|l| product.contains(l)),
            file,
            format!("sets {label:?}, which is not a product label"),
        )?;
    }
    Ok(())
}

/// This repository is a MoAI project too, so it carries every product label.
fn product_labels_are_repository_labels(
    file: &str,
    product: &BTreeSet<String>,
    repository: &BTreeSet<String>,
) -> Checked {
    let missing: Vec<&String> = product.difference(repository).collect();
    need(
        missing.is_empty(),
        file,
        format!("labels this repository does not carry: {missing:?}"),
    )
}

// ---- tests ----

/// `text` with the first `from` turned into `to`; the input must hold it.
fn with(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from:?} is not in the input");
    text.replacen(from, to, 1)
}

/// The refusal must name the file and be the one the broken input asks for.
fn refused(result: Checked, file: &str, rule: &str) {
    let error = result.expect_err(rule);
    assert!(error.starts_with(&format!("{file}: ")), "{error}");
    assert!(error.contains(rule), "{rule:?} expected, got: {error}");
}

/// The manifest text after `change`.
fn edited(text: &str, change: impl FnOnce(&mut Value)) -> String {
    let mut doc: Value = serde_json::from_str(text).unwrap();
    change(&mut doc);
    doc.to_string()
}

/// The checked-in files, with `text` in place of `path`.
fn planted(path: &str, text: String) -> impl Fn(&str) -> String + '_ {
    move |wanted| {
        if wanted == path {
            text.clone()
        } else {
            repo(wanted)
        }
    }
}

fn listed_paths() -> Vec<String> {
    entries(MANIFEST, &repo(MANIFEST))
        .unwrap()
        .iter()
        .map(|e| field(MANIFEST, e, "template_path").unwrap().to_string())
        .collect()
}

fn feature() -> (String, String) {
    let path = format!("{TEMPLATES}/en/ISSUE_TEMPLATE/moai-feature.yml");
    let text = repo(&path);
    (path, text)
}

#[test]
fn every_template_file_is_listed_once_with_all_fields() {
    let text = repo(MANIFEST);
    let mut on_disk = Vec::new();
    walk(TEMPLATES, &mut on_disk);
    on_disk.retain(|p| p != MANIFEST);
    manifest_lists_every_file(MANIFEST, &text, &on_disk).unwrap();

    let paths = listed_paths();
    let first = paths[0].as_str();
    let second = paths[1].as_str();
    let check = |broken: &str, file: &str, rule: &str| {
        refused(
            manifest_lists_every_file(MANIFEST, broken, &on_disk),
            file,
            rule,
        );
    };
    check(
        &edited(&text, |d| d["schema_version"] = json!(3)),
        MANIFEST,
        "schema_version is not 2",
    );
    check(
        &edited(&text, |d| d["files"] = json!([])),
        MANIFEST,
        "lists no file",
    );
    check(
        &edited(&text, |d| {
            let again = d["files"][0].clone();
            d["files"].as_array_mut().unwrap().push(again);
        }),
        first,
        "is listed twice",
    );

    let mut more = on_disk.clone();
    let extra = format!("{TEMPLATES}/extra.yml");
    more.push(extra.clone());
    refused(
        manifest_lists_every_file(MANIFEST, &text, &more),
        &extra,
        "is not listed",
    );
    let mut fewer = on_disk.clone();
    fewer.retain(|p| p != first);
    refused(
        manifest_lists_every_file(MANIFEST, &text, &fewer),
        first,
        "is not a template file",
    );

    check(
        &edited(&text, |d| d["files"][0]["extra"] = json!(1)),
        first,
        "has the fields",
    );
    check(
        &edited(&text, |d| {
            d["files"][0].as_object_mut().unwrap().remove("license");
        }),
        first,
        "has the fields",
    );
    check(
        &edited(&text, |d| {
            let target = d["files"][0]["target_path"].clone();
            d["files"][1]["target_path"] = target;
        }),
        second,
        "repeats the target",
    );
    check(
        &edited(&text, |d| d["files"][0]["language"] = json!("fr")),
        first,
        "language is not en or ko",
    );
    check(
        &edited(&text, |d| d["files"][0]["language"] = json!("en")),
        first,
        "not under the folder of its language",
    );
    check(
        &edited(&text, |d| d["files"][0]["derived_from"] = Value::Null),
        first,
        "derives from nothing",
    );
    check(
        &edited(&text, |d| d["files"][0]["derived_from"] = json!("")),
        first,
        "neither null nor a path",
    );
    for hash in ["A".repeat(64), "a".repeat(63), "a".repeat(65)] {
        check(
            &edited(&text, |d| d["files"][0]["template_sha256"] = json!(hash)),
            first,
            "64 lower-case hex",
        );
    }
    for target in ["docs/form.yml", ".github/../form.yml"] {
        check(
            &edited(&text, |d| d["files"][0]["target_path"] = json!(target)),
            first,
            "target_path",
        );
    }
}

#[test]
fn template_sha256_is_the_template_itself() {
    for entry in entries(MANIFEST, &repo(MANIFEST)).unwrap() {
        let path = field(MANIFEST, &entry, "template_path").unwrap();
        let recorded = field(path, &entry, "template_sha256").unwrap();
        let bytes = repo_bytes(path);
        hash_is_the_template(path, &bytes, recorded).unwrap();
        let longer = [&bytes[..], b"\n"].concat();
        refused(
            hash_is_the_template(path, &longer, recorded),
            path,
            "sha256 is",
        );
        let crlf = String::from_utf8(bytes).unwrap().replace('\n', "\r\n");
        refused(
            hash_is_the_template(path, crlf.as_bytes(), recorded),
            path,
            "sha256 is",
        );
    }
}

#[test]
fn derived_forms_keep_the_structure_of_their_repository_form() {
    let text = repo(MANIFEST);
    let count = forms().len();
    derived_forms_keep_structure(MANIFEST, &text, count, &repo).unwrap();

    let (path, form) = feature();
    let origin = ".github/ISSUE_TEMPLATE/moai-feature.yml";
    let check = |file: &str, broken: String, rule: &str| {
        let open = planted(file, broken);
        refused(
            derived_forms_keep_structure(MANIFEST, &text, count, &open),
            &path,
            rule,
        );
    };
    for (from, to) in [
        (
            "- type: input\n  id: outcome",
            "- type: textarea\n  id: outcome",
        ),
        ("  id: goal\n", "  id: aim\n"),
        (
            "  validations:\n    required: true\n",
            "  validations:\n    required: false\n",
        ),
        ("    - host-neutral\n", ""),
    ] {
        check(&path, with(&form, from, to), "its blocks differ");
    }
    // A change of the repository form is seen too, on the first template that derives from it.
    let changed = planted(origin, with(&repo(origin), "    - host-neutral\n", ""));
    refused(
        derived_forms_keep_structure(MANIFEST, &text, count, &changed),
        &format!("{TEMPLATES}/ko/ISSUE_TEMPLATE/moai-feature.yml"),
        "its blocks differ",
    );
    check(
        &path,
        with(&form, "- type:feature\nbody:", "- type:fix\nbody:"),
        "its labels differ",
    );
    check(
        &path,
        with(
            &form,
            "  validations:\n    required: true\n",
            "  validations:\n    required: 'true'\n",
        ),
        "`required` is not a boolean",
    );

    let first = listed_paths()[0].clone();
    let variables = edited(&text, |d| d["files"][0]["variables"] = json!(["name"]));
    refused(
        derived_forms_keep_structure(MANIFEST, &variables, count, &repo),
        &first,
        "declares variables",
    );
    refused(
        derived_forms_keep_structure(MANIFEST, &text, count + 1, &repo),
        MANIFEST,
        "derives",
    );
}

#[test]
fn no_unresolved_placeholder() {
    let text = repo(MANIFEST);
    no_unresolved(MANIFEST, &text, &repo).unwrap();
    let pattern = manifest_doc(MANIFEST, &text).unwrap()["placeholder_pattern"]
        .as_str()
        .unwrap()
        .to_string();
    for path in listed_paths() {
        let open = planted(&path, format!("{}{pattern}name\n", repo(&path)));
        refused(
            no_unresolved(MANIFEST, &text, &open),
            &path,
            "holds the placeholder",
        );
    }
    let empty = edited(&text, |d| d["placeholder_pattern"] = json!(""));
    refused(
        no_unresolved(MANIFEST, &empty, &repo),
        MANIFEST,
        "placeholder_pattern is empty",
    );
}

#[test]
fn four_forms_are_promoted_in_each_language() {
    for lang in LANGS {
        let dir = format!("{TEMPLATES}/{lang}/ISSUE_TEMPLATE");
        let names: Vec<String> = dir_names(&dir).into_iter().map(|(n, _)| n).collect();
        four_forms(&dir, &names).unwrap();
        let mut extra = names.clone();
        extra.push("blank.yml".to_string());
        refused(four_forms(&dir, &extra), &dir, "the forms are");
        refused(four_forms(&dir, &names[1..]), &dir, "the forms are");
    }
    let found = forms();
    let languages: BTreeSet<&str> = found.iter().map(|(lang, _)| lang.as_str()).collect();
    form_languages(TEMPLATES, &languages).unwrap();
    let mut more = languages.clone();
    more.insert("ja");
    refused(
        form_languages(TEMPLATES, &more),
        TEMPLATES,
        "the form languages are",
    );
    refused(
        form_languages(TEMPLATES, &BTreeSet::from(["en"])),
        TEMPLATES,
        "the form languages are",
    );
}

#[test]
fn each_variant_is_written_in_its_language() {
    for (lang, path) in forms() {
        written_in(&path, &repo(&path), &lang).unwrap();
    }
    let (path, text) = feature();
    for korean in ['\u{ac00}', '\u{d7a3}'] {
        let broken = format!("{text}# {korean}\n");
        refused(
            written_in(&path, &broken, "en"),
            &path,
            "the en form holds Korean",
        );
    }
    for other in ['\u{abff}', '\u{d7a4}'] {
        written_in(&path, &format!("{text}# {other}\n"), "en").unwrap();
    }
    refused(written_in(&path, &text, "ko"), &path, "hold no Korean text");
    // A comment in Korean does not make the form Korean.
    refused(
        written_in(&path, &format!("{text}# 한글\n"), "ko"),
        &path,
        "hold no Korean text",
    );
    written_in(&path, "name: Form\ndescription: 설명\n", "ko").unwrap();
}

#[test]
fn forms_follow_the_form_schema() {
    for (_, path) in forms() {
        form_schema(&path, &repo(&path)).unwrap();
    }
    let (path, text) = feature();
    let name = "name: 'MoAI: New feature'\n";
    form_schema(&path, &with(&text, name, "name: ' abcd '\n")).unwrap();
    for (from, to, rule) in [
        ("\ndescription: ", "\nsummary: ", "missing `description`"),
        (name, "name: ' abc '\n", "not over three characters"),
        (name, "name: 'abc'\n", "not over three characters"),
        ("\nbody:\n", "\nassignees: x\nbody:\n", "sets `assignees`"),
        ("\nbody:\n", "\nprojects: x\nbody:\n", "sets `projects`"),
        ("\nbody:\n", "\ntype: x\nbody:\n", "sets `type`"),
        (
            "- type: input\n",
            "- type: password\n",
            "block type `password`",
        ),
        ("  id: outcome\n", "  id: Outcome\n", "block id `Outcome`"),
        ("  id: outcome\n", "  id: 1outcome\n", "block id `1outcome`"),
        ("  id: outcome\n", "  id: out_come\n", "block id `out_come`"),
        (
            "  id: goal\n",
            "  id: outcome\n",
            "block ids must be unique",
        ),
        (
            "  id: redaction\n",
            "  id: redacted\n",
            "exactly one `redaction`",
        ),
        (
            "- type: markdown\n",
            "- type: markdown\n  id: redaction\n",
            "exactly one `redaction`",
        ),
        (
            "      required: true\n",
            "      required: false\n",
            "option is not required",
        ),
        (
            "      required: true\n",
            "      required: 'true'\n",
            "option is not required",
        ),
    ] {
        refused(form_schema(&path, &with(&text, from, to)), &path, rule);
    }
    for secret in [
        ["s", "k-a"].concat(),
        ["gh", "p_x"].concat(),
        ["github", "_pat_x"].concat(),
        ["-----", "BEGIN KEY"].concat(),
        ["/Us", "ers/x"].concat(),
        ["/ho", "me/x"].concat(),
        ["C:", "\\\\x"].concat(),
        ["PV", "T_x"].concat(),
    ] {
        let broken = format!("{text}# {secret}\n");
        refused(form_schema(&path, &broken), &path, "secret shape");
    }
    // The prefix alone, with no key character after it, is no secret.
    let near = ["# s", "k- then\n"].concat();
    form_schema(&path, &format!("{text}{near}")).unwrap();
}

#[test]
fn label_template_is_secret_free() {
    let text = repo(PRODUCT_LABELS);
    label_template(PRODUCT_LABELS, &text).unwrap();
    let secret = ["# gh", "p_x\n"].concat();
    for (broken, rule) in [
        (
            with(&text, "schema_version: 2", "schema_version: 1"),
            "schema_version is not 2",
        ),
        (format!("{text}{secret}"), "secret shape"),
    ] {
        refused(
            label_template(PRODUCT_LABELS, &broken),
            PRODUCT_LABELS,
            rule,
        );
    }
}

#[test]
fn no_template_carries_this_repository() {
    let text = repo(MANIFEST);
    let rule = &carries_nothing_of_this_repository;
    each_listed_file(MANIFEST, &text, &repo, rule).unwrap();
    for path in listed_paths() {
        let open = planted(&path, format!("{}# modu-ai\n", repo(&path)));
        refused(
            each_listed_file(MANIFEST, &text, &open, rule),
            &path,
            "carries `modu-ai`",
        );
    }
    let file = "planted.yml";
    for leak in [
        "moai-adk".to_string(),
        "see #123".to_string(),
        "#2434".to_string(),
        "v2026.11".to_string(),
        ["/Us", "ers/x"].concat(),
        ["/ho", "me/x"].concat(),
    ] {
        refused(
            carries_nothing_of_this_repository(file, &leak),
            file,
            "carries",
        );
    }
    for clean in ["#12, #15", "# 123", "#1a2", "v2025", "moai"] {
        carries_nothing_of_this_repository(file, clean).unwrap();
    }
}

#[test]
fn product_labels_are_one_list_without_remote_state_or_area_seeds() {
    let text = repo(PRODUCT_LABELS);
    product_label_list(PRODUCT_LABELS, &text).unwrap();
    let old = "description: New feature or behaviour";
    for (broken, rule) in [
        (format!("{text}reused: {{}}\n"), "has `reused`"),
        (format!("{text}not_used: {{}}\n"), "has `not_used`"),
        (
            with(&text, "name: host:claude", "name: needs:decision"),
            "listed twice",
        ),
        (
            with(&text, "color: a2eeef", "color: A2EEEF"),
            "six lower-case hex",
        ),
        (
            with(&text, "color: a2eeef", "color: a2eee"),
            "six lower-case hex",
        ),
        (
            with(&text, "color: a2eeef", "color: a2eeeff"),
            "six lower-case hex",
        ),
        (with(&text, old, "description: ' '"), "empty description"),
        (
            with(&text, "name: host:claude", "name: area:cli"),
            "seeds an `area:`",
        ),
        (
            with(&text, "name: type:design", "name: kind:design"),
            "the types are",
        ),
        (
            with(&text, "name: host:claude", "name: type:other"),
            "the types are",
        ),
        (
            with(&text, "name: priority:P3", "name: priority:P4"),
            "the priorities are",
        ),
        (
            with(&text, "name: needs:decision", "name: needs:review"),
            "no `needs:decision`",
        ),
    ] {
        refused(
            product_label_list(PRODUCT_LABELS, &broken),
            PRODUCT_LABELS,
            rule,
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

/// Every rule that takes file text, once for each text it takes, the files a rule opens by the
/// manifest included. `hash_is_the_template` takes the raw bytes; `four_forms`, `form_languages`
/// and `product_labels_are_repository_labels` take names.
fn text_rules() -> Vec<TextRule> {
    let (en, _) = feature();
    let ko = format!("{TEMPLATES}/ko/ISSUE_TEMPLATE/moai-feature.yml");
    // The first manifest entry, a derived form, and the repository form behind one.
    let first = listed_paths()[0].clone();
    let origin = ".github/ISSUE_TEMPLATE/moai-feature.yml".to_string();
    let json = ("{\n", "", "");
    let form = ("\n", "#", "assignees: x\n");
    let labels = ("\n", "#", "reused: {}\n");
    let count = forms().len();
    let mut disk = Vec::new();
    walk(TEMPLATES, &mut disk);
    disk.retain(|p| p != MANIFEST);
    let product = product_names(PRODUCT_LABELS, &repo(PRODUCT_LABELS)).unwrap();

    let mut rules: Vec<TextRule> = vec![
        (
            MANIFEST.into(),
            json,
            Box::new(move |text| manifest_lists_every_file(MANIFEST, text, &disk)),
        ),
        (
            MANIFEST.into(),
            json,
            Box::new(move |text| derived_forms_keep_structure(MANIFEST, text, count, &repo)),
        ),
        (
            MANIFEST.into(),
            json,
            Box::new(|text| no_unresolved(MANIFEST, text, &repo)),
        ),
        (
            MANIFEST.into(),
            json,
            Box::new(|text| {
                each_listed_file(MANIFEST, text, &repo, &carries_nothing_of_this_repository)
            }),
        ),
    ];
    // The files a rule opens by the manifest.
    for path in [first.clone(), origin] {
        let opened = path.clone();
        rules.push((
            path,
            form,
            Box::new(move |text| {
                let open = planted(&opened, text.to_string());
                derived_forms_keep_structure(MANIFEST, &repo(MANIFEST), count, &open)
            }),
        ));
    }
    let opened = first.clone();
    rules.push((
        first.clone(),
        form,
        Box::new(move |text| {
            let open = planted(&opened, text.to_string());
            no_unresolved(MANIFEST, &repo(MANIFEST), &open)
        }),
    ));
    let opened = first.clone();
    rules.push((
        first,
        form,
        Box::new(move |text| {
            let open = planted(&opened, text.to_string());
            let rule = &carries_nothing_of_this_repository;
            each_listed_file(MANIFEST, &repo(MANIFEST), &open, rule)
        }),
    ));
    let name = en.clone();
    rules.push((
        en.clone(),
        form,
        Box::new(move |text| written_in(&name, text, "en")),
    ));
    let name = ko.clone();
    rules.push((
        ko,
        form,
        Box::new(move |text| written_in(&name, text, "ko")),
    ));
    let name = en.clone();
    rules.push((
        en.clone(),
        form,
        Box::new(move |text| form_schema(&name, text)),
    ));
    let name = en.clone();
    rules.push((
        en.clone(),
        ("\n", "#", " modu-ai\n"),
        Box::new(move |text| carries_nothing_of_this_repository(&name, text)),
    ));
    let name = en.clone();
    rules.push((
        en,
        ("labels:\n- type:feature\n", "#", "- type:none\n"),
        Box::new(move |text| form_labels_exist(&name, text, &product)),
    ));
    let more: [TextRule; 4] = [
        (
            PRODUCT_LABELS.into(),
            labels,
            Box::new(|text| label_template(PRODUCT_LABELS, text)),
        ),
        (
            PRODUCT_LABELS.into(),
            labels,
            Box::new(|text| product_label_list(PRODUCT_LABELS, text)),
        ),
        (
            PRODUCT_LABELS.into(),
            labels,
            Box::new(|text| product_names(PRODUCT_LABELS, text).map(|_| ())),
        ),
        (
            REPO_LABELS.into(),
            labels,
            Box::new(|text| repository_names(REPO_LABELS, text).map(|_| ())),
        ),
    ];
    rules.extend(more);
    rules
}

#[test]
fn every_template_rule_refuses_a_hidden_line_break() {
    for (file, place, rule) in text_rules() {
        hidden_breaks_are_refused(&file, &repo(&file), place, rule);
    }
}

#[test]
fn every_template_rule_accepts_a_crlf_copy() {
    for (file, _, rule) in text_rules() {
        rule(&crlf(&repo(&file))).unwrap_or_else(|e| panic!("CRLF {file}: {e}"));
    }
    // A checkout with CRLF ends everywhere; the hash alone is of the bytes.
    let open = |path: &str| crlf(&repo(path));
    let manifest = open(MANIFEST);
    derived_forms_keep_structure(MANIFEST, &manifest, forms().len(), &open).unwrap();
    no_unresolved(MANIFEST, &manifest, &open).unwrap();
    each_listed_file(
        MANIFEST,
        &manifest,
        &open,
        &carries_nothing_of_this_repository,
    )
    .unwrap();
    for (lang, path) in forms() {
        written_in(&path, &open(&path), &lang).unwrap();
        form_schema(&path, &open(&path)).unwrap();
    }
}

#[test]
fn form_labels_exist_and_product_labels_are_this_repository_labels() {
    let labels = repo(PRODUCT_LABELS);
    let product = product_names(PRODUCT_LABELS, &labels).unwrap();
    for (_, path) in forms() {
        form_labels_exist(&path, &repo(&path), &product).unwrap();
    }
    let repository = repository_names(REPO_LABELS, &repo(REPO_LABELS)).unwrap();
    product_labels_are_repository_labels(PRODUCT_LABELS, &product, &repository).unwrap();

    let (path, text) = feature();
    for (from, to, rule) in [
        (
            "- type:feature\nbody:",
            "- type:none\nbody:",
            "not a product label",
        ),
        (
            "labels:\n- type:feature\n",
            "labels:\n",
            "no list at `labels`",
        ),
    ] {
        let broken = with(&text, from, to);
        refused(form_labels_exist(&path, &broken, &product), &path, rule);
    }
    let more = format!("{labels}- name: host:other\n");
    let more = product_names(PRODUCT_LABELS, &more).unwrap();
    refused(
        product_labels_are_repository_labels(PRODUCT_LABELS, &more, &repository),
        PRODUCT_LABELS,
        "host:other",
    );
}
