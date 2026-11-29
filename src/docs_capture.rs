//! Docs captured while developing (SPEC-20261128-docs-capture REQ-5 to REQ-8): what a SPEC says to
//! the user in `## Docs`, the inbox file that carries that text into `docs/guide`, and the guide
//! pages that fold it. The `docs-inbox`, `docs-status` and `docs-collect` commands share this; the
//! landing check compares inbox bytes with [`inbox_file`]. A link is never followed.

use crate::spec_doc::{self as sd, Options, SpecDoc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The user guide, relative to the project root.
pub const GUIDE_DIR: &str = "docs/guide";
/// The items a landing brings in and no guide page has folded yet.
pub const INBOX_DIR: &str = "docs/guide/_inbox";
/// The largest guide page or inbox file read.
const MAX_BYTES: u64 = sd::MAX_SPEC_BYTES;
/// The most entries walked below the guide, and the deepest folder entered.
const MAX_ENTRIES: usize = 5_000;
const MAX_DEPTH: usize = 8;

/// What a SPEC's `## Docs` section says to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UserDocs {
    /// No section, a blank one, or only the template guidance.
    Missing,
    /// One `none: <reason>` line: nothing changes for the user.
    NoChange(String),
    /// The text for the user, without template guidance lines and surrounding blank lines.
    Text(String),
}

/// Reads the `## Docs` section of `doc`. A line equal to the template guidance is never user text.
pub fn user_docs(doc: &SpecDoc) -> UserDocs {
    let guidance = sd::docs_guidance();
    let kept: Vec<&str> = doc
        .docs_lines()
        .unwrap_or_default()
        .iter()
        .map(String::as_str)
        .filter(|l| !guidance.contains(&l.trim()))
        .collect();
    let filled = |l: &&str| !l.trim().is_empty();
    let (Some(first), Some(last)) = (kept.iter().position(filled), kept.iter().rposition(filled))
    else {
        return UserDocs::Missing;
    };
    let body = &kept[first..=last];
    if let [only] = body {
        let line = only.trim();
        if let Some(reason) = line
            .strip_prefix("- ")
            .unwrap_or(line)
            .strip_prefix("none:")
        {
            return UserDocs::NoChange(reason.trim().to_string());
        }
    }
    UserDocs::Text(body.join("\n"))
}

/// One SPEC folder as the docs commands read it.
#[derive(Clone, Debug)]
pub struct Spec {
    /// The folder name.
    pub id: String,
    pub title: String,
    pub status: Option<String>,
    pub created: Option<String>,
    pub docs: UserDocs,
}

/// An entry that was not read, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub path: String,
    pub reason: String,
}

fn skipped(path: impl Into<String>, reason: impl Into<String>) -> Skipped {
    Skipped {
        path: path.into(),
        reason: reason.into(),
    }
}

fn read_one(root: &Path, id: &str) -> Result<Spec, String> {
    let dir = root.join(sd::SPECS_DIR).join(id);
    if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
        return Err("the SPEC folder is a link or not a folder".into());
    }
    let text = sd::read_spec(&dir.join(sd::SPEC_FILE)).map_err(|f| f.message)?;
    Ok(from_doc(id, sd::parse(&text, &Options::default())))
}

/// What the docs commands and the landing check take from a parsed SPEC of folder `id`.
pub fn from_doc(id: &str, doc: SpecDoc) -> Spec {
    Spec {
        id: id.to_string(),
        docs: user_docs(&doc),
        title: doc.title.unwrap_or_default(),
        status: doc.status,
        created: doc.created,
    }
}

/// The project root and the SPEC `id`; `spec not found: <id>` without its folder.
pub fn find(project: &Path, id: &str) -> Result<(PathBuf, Spec), String> {
    let (root, present) = sd::specs_dir(project)?;
    let dir = root.join(sd::SPECS_DIR).join(id);
    if sd::id_form(id).is_none() || !present || fs::symlink_metadata(&dir).is_err() {
        return Err(format!("spec not found: {id}"));
    }
    let spec = read_one(&root, id).map_err(|e| format!("docs refused: {id}: {e}"))?;
    Ok((root, spec))
}

/// The project root, every readable SPEC in id order, and the entries that were not read.
pub fn specs(project: &Path) -> Result<(PathBuf, Vec<Spec>, Vec<Skipped>), String> {
    let (root, present) = sd::specs_dir(project)?;
    let (mut out, mut left) = (Vec::new(), Vec::new());
    if !present {
        return Ok((root, out, left));
    }
    let unlisted = "docs refused: the SPEC folder could not be listed";
    let mut names = Vec::new();
    for entry in fs::read_dir(root.join(sd::SPECS_DIR)).map_err(|_| unlisted)? {
        let entry = entry.map_err(|_| unlisted)?;
        let kind = entry.file_type().map_err(|_| unlisted)?;
        if kind.is_dir() || kind.is_symlink() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    for name in names {
        match read_one(&root, &name) {
            Ok(spec) => out.push(spec),
            Err(reason) => left.push(skipped(format!("{}/{name}", sd::SPECS_DIR), reason)),
        }
    }
    Ok((root, out, left))
}

/// The inbox path of a SPEC, relative to the project root.
pub fn inbox_path(id: &str) -> String {
    format!("{INBOX_DIR}/{id}.md")
}

/// The bytes of the inbox file of `spec` for its user text: the header and the text, no status, so
/// a later status change never makes an honest file look stale.
pub fn inbox_file(spec: &Spec, text: &str) -> Result<String, String> {
    let created = spec
        .created
        .as_deref()
        .ok_or_else(|| format!("{} has no valid `created` date", spec.id))?;
    let sha: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(format!(
        "---\nspec: {}\ntitle: \"{}\"\ncreated: {created}\nsha256: {sha}\n---\n\n{text}\n",
        spec.id,
        escaped(&spec.title)
    ))
}

/// `title` as the inside of a double-quoted header value. A `\"` or `\\` pair is already escaped
/// (a SPEC title written in double quotes keeps its escapes when read) and stays as it is; any
/// other quote or backslash gets one.
fn escaped(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut chars = title.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                out.push('\\');
                out.push(chars.next_if(|n| matches!(n, '"' | '\\')).unwrap_or('\\'));
            }
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out
}

/// A header value as written by [`inbox_file`], or by hand: the quotes go, and inside double
/// quotes the `\"` and `\\` pairs read as one character.
fn unescaped(raw: &str) -> String {
    let t = raw.trim();
    let Some(inside) = t.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return plain(t).to_string();
    };
    let mut out = String::with_capacity(inside.len());
    let mut chars = inside.chars().peekable();
    while let Some(c) = chars.next() {
        let pair = (c == '\\')
            .then(|| chars.next_if(|n| matches!(n, '"' | '\\')))
            .flatten();
        out.push(pair.unwrap_or(c));
    }
    out
}

/// One file of the inbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InboxItem {
    pub spec: String,
    pub title: String,
    pub path: String,
}

/// What lies below the user guide.
#[derive(Debug, Default)]
pub struct Guide {
    pub inbox: Vec<InboxItem>,
    /// The SPEC ids named in a `sources:` list of a guide page.
    pub folded: BTreeSet<String>,
    pub skipped: Vec<Skipped>,
}

/// The lines of the `---` front matter of `text`.
fn front_matter(text: &str) -> Vec<&str> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in lines {
        if line.trim_end() == "---" {
            return out;
        }
        out.push(line);
    }
    Vec::new()
}

fn plain(value: &str) -> &str {
    let t = value.trim();
    t.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(t)
}

/// The text after `key:` in the front matter, as written.
fn value<'a>(front: &[&'a str], key: &str) -> Option<&'a str> {
    front
        .iter()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
}

/// The `sources:` list of a page's front matter, written as `[a, b]` or as `- a` lines.
pub fn sources(text: &str) -> Vec<String> {
    let front = front_matter(text);
    let Some(at) = front.iter().position(|l| l.starts_with("sources:")) else {
        return Vec::new();
    };
    let rest = front[at]["sources:".len()..].trim();
    let items: Vec<&str> = if rest.is_empty() {
        front[at + 1..]
            .iter()
            .map_while(|l| l.trim_start().strip_prefix("- "))
            .collect()
    } else {
        rest.trim_start_matches('[')
            .trim_end_matches(']')
            .split(',')
            .collect()
    };
    items
        .into_iter()
        .map(|i| plain(i).to_string())
        .filter(|i| !i.is_empty())
        .collect()
}

fn read_capped(path: &Path) -> Result<String, &'static str> {
    let file = fs::File::open(path).map_err(|_| "it could not be opened")?;
    let mut text = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|_| "it could not be read as UTF-8")?;
    if text.len() as u64 > MAX_BYTES {
        return Err("it is too large");
    }
    Ok(text)
}

/// `true` when `rel` below `root` is a folder, `false` when it is absent; a link or another kind
/// of entry is refused.
fn folder(root: &Path, rel: &str) -> Result<bool, String> {
    match fs::symlink_metadata(root.join(rel)) {
        Ok(m) if m.is_dir() => Ok(true),
        Ok(_) => Err(format!(
            "docs refused: {rel} is a link or not a folder; it is never followed"
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(format!("docs refused: {rel} could not be examined")),
    }
}

/// Reads the guide of the project root: its inbox items and the sources its pages name. An absent
/// guide is empty; a link or an unreadable entry inside it is skipped and named.
pub fn guide(root: &Path) -> Result<Guide, String> {
    let mut out = Guide::default();
    if !folder(root, "docs")? || !folder(root, GUIDE_DIR)? {
        return Ok(out);
    }
    folder(root, INBOX_DIR)?;
    let below_inbox = format!("{INBOX_DIR}/");
    let mut pending = vec![(GUIDE_DIR.to_string(), 0)];
    let mut seen = 0;
    while let Some((dir, depth)) = pending.pop() {
        let Ok(entries) = fs::read_dir(root.join(&dir)) else {
            out.skipped.push(skipped(dir, "it could not be listed"));
            continue;
        };
        let mut names: Vec<String> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        for name in names {
            seen += 1;
            if seen > MAX_ENTRIES {
                return Err(format!(
                    "docs refused: more than {MAX_ENTRIES} entries below {GUIDE_DIR}"
                ));
            }
            let rel = format!("{dir}/{name}");
            let Ok(meta) = fs::symlink_metadata(root.join(&rel)) else {
                out.skipped.push(skipped(rel, "it could not be examined"));
                continue;
            };
            if meta.is_dir() {
                if depth < MAX_DEPTH {
                    pending.push((rel, depth + 1));
                } else {
                    out.skipped.push(skipped(rel, "the folder is too deep"));
                }
            } else if !meta.is_file() {
                out.skipped.push(skipped(
                    rel,
                    "a link or another kind of entry is not followed",
                ));
            } else if name.ends_with(".md") {
                match read_capped(&root.join(&rel)) {
                    Err(reason) => out.skipped.push(skipped(rel, reason)),
                    Ok(_) if dir.starts_with(&below_inbox) => {}
                    Ok(text) if dir == INBOX_DIR => {
                        let front = front_matter(&text);
                        let stem = name.trim_end_matches(".md");
                        out.inbox.push(InboxItem {
                            spec: value(&front, "spec").map_or(stem, plain).to_string(),
                            title: value(&front, "title").map_or_else(String::new, unescaped),
                            path: rel,
                        });
                    }
                    Ok(text) => out.folded.extend(sources(&text)),
                }
            }
        }
    }
    out.inbox.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs(section: &str) -> UserDocs {
        let text = format!(
            "---\nid: SPEC-20261129-x\ntitle: \"t\"\nstatus: draft\nrevision: 1\n\
             created: 2026-11-29\n---\n\n## Docs\n\n{section}\n\n## Plan\n\n1. x\n"
        );
        user_docs(&sd::parse(&text, &Options::default()))
    }

    #[test]
    fn the_section_is_text_none_or_missing() {
        assert_eq!(docs(""), UserDocs::Missing);
        assert!(!sd::docs_guidance().is_empty(), "the templates carry it");
        for line in sd::docs_guidance() {
            assert_eq!(docs(line), UserDocs::Missing, "{line}");
            assert_eq!(
                docs(&format!("{line}\n\nReal.")),
                UserDocs::Text("Real.".into())
            );
        }
        assert_eq!(
            docs("none: tests only"),
            UserDocs::NoChange("tests only".into())
        );
        assert_eq!(docs("- none: x"), UserDocs::NoChange("x".into()));
        assert_eq!(
            docs("none: x\nand more"),
            UserDocs::Text("none: x\nand more".into())
        );
    }

    #[test]
    fn sources_reads_flow_and_block_lists_in_the_front_matter_only() {
        assert_eq!(sources("---\nsources: [a, \"b\"]\n---\n"), ["a", "b"]);
        assert_eq!(
            sources("---\nsources:\n  - a\n  - 'b'\ntitle: t\n---\n"),
            ["a", "b"]
        );
        assert!(sources("# t\n\nsources: [a]\n").is_empty());
        assert!(sources("---\nsources: [a]\n").is_empty(), "no closing line");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_guide_folder_is_refused() {
        let root = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        fs::create_dir_all(root.path().join("docs")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join(GUIDE_DIR)).unwrap();
        let err = guide(root.path()).unwrap_err();
        assert!(err.starts_with("docs refused:"), "{err}");
    }

    /// A project folder whose guide folder exists.
    fn guide_root() -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::TempDir::new().unwrap();
        let dir = root.path().join(GUIDE_DIR);
        fs::create_dir_all(&dir).unwrap();
        (root, dir)
    }

    #[test]
    fn the_walk_takes_the_most_entries_and_refuses_one_more() {
        let (root, dir) = guide_root();
        for n in 0..MAX_ENTRIES {
            fs::write(dir.join(format!("f{n}")), "").unwrap();
        }
        assert!(guide(root.path()).unwrap().skipped.is_empty());
        fs::write(dir.join("one-more"), "").unwrap();
        let err = guide(root.path()).unwrap_err();
        assert!(err.contains(&format!("more than {MAX_ENTRIES}")), "{err}");
    }

    #[test]
    fn the_walk_enters_the_deepest_folder_and_not_the_one_below() {
        let (root, mut dir) = guide_root();
        for n in 0..MAX_DEPTH {
            dir.push(format!("d{n}"));
        }
        fs::create_dir_all(dir.join("below")).unwrap();
        fs::write(dir.join("page.md"), "---\nsources: [inside]\n---\n").unwrap();
        fs::write(dir.join("below/page.md"), "---\nsources: [under]\n---\n").unwrap();
        let found = guide(root.path()).unwrap();
        assert_eq!(found.folded.into_iter().collect::<Vec<_>>(), ["inside"]);
        assert_eq!(found.skipped.len(), 1, "{:?}", found.skipped);
        assert!(found.skipped[0].path.ends_with("/below"));
        assert_eq!(found.skipped[0].reason, "the folder is too deep");
    }

    #[test]
    fn a_file_of_the_largest_size_is_read_and_one_byte_more_is_not() {
        let (root, dir) = guide_root();
        let page = |source: &str, size: u64| {
            let mut text = format!("---\nsources: [{source}]\n---\n");
            text.push_str(&"x".repeat(size as usize - text.len()));
            text
        };
        fs::write(dir.join("full.md"), page("full", MAX_BYTES)).unwrap();
        fs::write(dir.join("over.md"), page("over", MAX_BYTES + 1)).unwrap();
        let found = guide(root.path()).unwrap();
        assert_eq!(found.folded.into_iter().collect::<Vec<_>>(), ["full"]);
        assert_eq!(
            found.skipped,
            [skipped(format!("{GUIDE_DIR}/over.md"), "it is too large")]
        );
    }
}
