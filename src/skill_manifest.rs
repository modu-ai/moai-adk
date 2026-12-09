//! `moai skill-manifest check|write` (SPEC-20261129-skill-manifest-command): the check and the
//! rewrite of `skills/moai/references/source-manifest.json`.
//!
//! The manifest pairs every file under `skills/moai/` with its sha256 and a hand-written
//! `origin`. Both commands build the text the manifest should have from the files on disk;
//! `check` compares it and `write` replaces the file with it. A manifest left in conflict is
//! joined from both sides first. A choice a person makes is never made here: it is an error and
//! nothing is written.
//!
//! The parsing, the three-way choice and the rendering are those of the merge driver
//! (`crate::manifest_merge`). One rule differs on purpose: here the work tree answers whether a
//! file exists, so an entry only one side holds is kept and then judged by the file.

use crate::manifest_merge::{common, joined_keys, merge_entry, parse, pick, render, sha256_hex};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, String>;

const PACKAGE: &str = "skills/moai";
/// The manifest, relative to the package folder.
const IN_PACKAGE: &str = "references/source-manifest.json";
/// The manifest, relative to the repository root.
const MANIFEST: &str = "skills/moai/references/source-manifest.json";
const MARKERS: [&str; 4] = ["<<<<<<< ", "||||||| ", "=======", ">>>>>>> "];

/// The common version (when known), our side and their side of a conflicted manifest.
type Sides = (Option<String>, String, String);

/// The manifest as it is, as it should be, and how the two differ.
struct Rebuilt {
    current: String,
    wanted: String,
    /// The manifest is unmerged in the index or holds conflict markers.
    conflicted: bool,
    /// Files whose entry holds another sha256 than the file has, sorted.
    changed: Vec<String>,
    /// Entries of files that are gone, sorted.
    dropped: Vec<String>,
}

impl Rebuilt {
    fn answer(&self, action: &str, result: &str, writes: bool) -> Value {
        json!({
            "action": action,
            "result": result,
            "manifest": MANIFEST,
            "conflicted": self.conflicted,
            "changed": self.changed,
            "dropped": self.dropped,
            "writes": writes,
        })
    }
}

/// `check`: `PASS` when the manifest is the text `write` would produce, else `FAIL`.
pub fn check(root: &Path) -> Result<Value> {
    let built = rebuild(root)?;
    let result = if built.wanted == built.current {
        "PASS"
    } else {
        "FAIL"
    };
    Ok(built.answer("check", result, false))
}

/// `write`: replaces the manifest when its text changes.
pub fn write(root: &Path) -> Result<Value> {
    let built = rebuild(root)?;
    let written = built.wanted != built.current;
    if written {
        crate::check_fix::write_safely(root, MANIFEST, built.wanted.as_bytes())?;
    }
    let mut answer = built.answer("write", "PASS", written);
    answer["written"] = Value::Bool(written);
    Ok(answer)
}

fn rebuild(root: &Path) -> Result<Rebuilt> {
    guard(root)?;
    let current = std::fs::read_to_string(root.join(MANIFEST))
        .map_err(|e| format!("{MANIFEST} cannot be read: {e}"))?;
    let stages = index_stages(root)?;
    let conflicted = stages.is_some() || has_markers(&current);
    let mut data = joined(&current, stages)?;

    let package = root.join(PACKAGE);
    let mut present = Vec::new();
    package_files(&package, &package, &mut present)?;
    present.sort();
    let files = data
        .get("files")
        .and_then(Value::as_object)
        .ok_or("the manifest has no `files` object")?;

    let mut unresolved = Vec::new();
    for rel in &present {
        let bytes = std::fs::read(package.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        // In a skill file only the opening and closing markers count: a bare `=======` line is
        // also a Markdown heading underline.
        if String::from_utf8_lossy(&bytes)
            .lines()
            .any(|l| l.starts_with("<<<<<<< ") || l.starts_with(">>>>>>> "))
        {
            unresolved.push(rel.as_str());
        }
    }
    if !unresolved.is_empty() {
        return Err(format!(
            "conflict markers remain in: {}; resolve those files, then run `moai skill-manifest write`",
            unresolved.join(", ")
        ));
    }
    let missing: Vec<&str> = present
        .iter()
        .map(String::as_str)
        .filter(|rel| !files.contains_key(*rel))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "no entry (write its origin first): {}",
            missing.join(", ")
        ));
    }

    let (mut kept, mut changed, mut dropped) = (Map::new(), Vec::new(), Vec::new());
    for (rel, entry) in files {
        if present.binary_search(rel).is_err() {
            dropped.push(rel.clone());
            continue;
        }
        let mut entry = entry
            .as_object()
            .ok_or_else(|| format!("{rel}: an entry is not an object"))?
            .clone();
        let bytes = std::fs::read(package.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        let sha = Value::String(sha256_hex(&bytes));
        if entry.get("sha256") != Some(&sha) {
            changed.push(rel.clone());
        }
        entry.insert("sha256".to_string(), sha);
        kept.insert(rel.clone(), Value::Object(entry));
    }
    changed.sort();
    dropped.sort();
    data.insert("files".to_string(), Value::Object(kept));
    Ok(Rebuilt {
        wanted: render(data)?,
        current,
        conflicted,
        changed,
        dropped,
    })
}

/// Every folder from the repository root down to the manifest is a real folder and the manifest
/// a regular file, never a link that would send a write outside the repository.
fn guard(root: &Path) -> Result<()> {
    let mut here = root.to_path_buf();
    let mut shown = String::new();
    let mut parts = MANIFEST.split('/').peekable();
    while let Some(part) = parts.next() {
        here.push(part);
        if !shown.is_empty() {
            shown.push('/');
        }
        shown.push_str(part);
        let kind = std::fs::symlink_metadata(&here)
            .map_err(|e| {
                format!(
                    "{shown} cannot be inspected ({e}); run at the repository root or give --dir"
                )
            })?
            .file_type();
        if kind.is_symlink() {
            return Err(format!("{shown} is a link"));
        }
        let last = parts.peek().is_none();
        if (last && !kind.is_file()) || (!last && !kind.is_dir()) {
            let want = if last { "file" } else { "folder" };
            return Err(format!("{shown} is not a regular {want}"));
        }
    }
    Ok(())
}

/// Every file under the package except the manifest, relative to the package. A link, a FIFO or
/// a device is refused before anything opens it.
fn package_files(folder: &Path, package: &Path, out: &mut Vec<String>) -> Result<()> {
    let listing = |e: std::io::Error| format!("{}: {e}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(listing)? {
        let path = entry.map_err(listing)?.path();
        let rel = path
            .strip_prefix(package)
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(|| format!("{} is not a UTF-8 package path", path.display()))?
            .replace('\\', "/");
        let kind = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("{rel}: {e}"))?
            .file_type();
        if kind.is_symlink() {
            return Err(format!("{rel} is a link"));
        }
        if kind.is_dir() {
            package_files(&path, package, out)?;
        } else if !kind.is_file() {
            return Err(format!("{rel} is not a regular file"));
        } else if rel != IN_PACKAGE {
            out.push(rel);
        }
    }
    Ok(())
}

/// The versions the git index holds while a merge has the manifest unresolved; `None` when it
/// is not unmerged or `root` is no git checkout.
// @cc:careful: while the index holds them, the work tree text is not read, so a hand edit counts
// only after `git add`. The help of the command says so.
fn index_stages(root: &Path) -> Result<Option<Sides>> {
    let listed = git(root, &["ls-files", "-u", "-z", "--", MANIFEST]);
    let Some(listed) = listed else {
        return Ok(None);
    };
    let mut blobs: [Option<String>; 3] = [None, None, None];
    for record in listed.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let meta = String::from_utf8_lossy(record);
        let mut words = meta.split('\t').next().unwrap_or_default().split(' ');
        let (Some(_), Some(oid), Some(stage)) = (words.next(), words.next(), words.next()) else {
            return Err(format!(
                "the index entry of {MANIFEST} cannot be read: {meta}"
            ));
        };
        if let Some(slot) = stage
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| blobs.get_mut(n))
        {
            *slot = Some(oid.to_string());
        }
    }
    let [base, Some(ours), Some(theirs)] = blobs else {
        return Ok(None);
    };
    let blob = |oid: &str| {
        git(root, &["cat-file", "blob", oid])
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| format!("the index version {oid} of {MANIFEST} cannot be read"))
    };
    Ok(Some((
        base.as_deref().map(blob).transpose()?,
        blob(&ours)?,
        blob(&theirs)?,
    )))
}

/// The standard output of one git call in `dir`, with the inherited git environment scrubbed;
/// `None` when git cannot run or fails.
fn git(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut command = Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut command);
    let out = command
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

fn is_marker(line: &str) -> bool {
    MARKERS
        .iter()
        .any(|m| line.starts_with(m) && (*m != "=======" || line == *m))
}

fn has_markers(text: &str) -> bool {
    text.lines().any(is_marker)
}

/// The two sides of a text with conflict markers and the common version of a diff3 text, which
/// is `None` when a block has no `|||||||` section.
fn sides(text: &str) -> Result<Sides> {
    #[derive(PartialEq)]
    enum At {
        Both,
        Ours,
        Base,
        Theirs,
    }
    let (mut base, mut ours, mut theirs) = (String::new(), String::new(), String::new());
    let (mut at, mut block_has_base, mut every_block_has_base) = (At::Both, false, true);
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\r', '\n']);
        if bare.starts_with("<<<<<<< ") && at == At::Both {
            at = At::Ours;
            block_has_base = false;
        } else if bare.starts_with("||||||| ") && at == At::Ours {
            at = At::Base;
            block_has_base = true;
        } else if bare == "=======" && matches!(at, At::Ours | At::Base) {
            every_block_has_base &= block_has_base;
            at = At::Theirs;
        } else if bare.starts_with(">>>>>>> ") && at == At::Theirs {
            at = At::Both;
        } else {
            match at {
                At::Both => {
                    base.push_str(line);
                    ours.push_str(line);
                    theirs.push_str(line);
                }
                At::Ours => ours.push_str(line),
                At::Base => base.push_str(line),
                At::Theirs => theirs.push_str(line),
            }
        }
    }
    if at != At::Both {
        return Err("the manifest has an unclosed conflict block".to_string());
    }
    Ok((every_block_has_base.then_some(base), ours, theirs))
}

/// The manifest as one object. A conflicted one is joined from both sides, three-way against the
/// common version when it is known (the index stages, or a diff3 section).
fn joined(text: &str, stages: Option<Sides>) -> Result<Map<String, Value>> {
    let (base, ours, theirs) = match stages {
        Some(stages) => stages,
        None if has_markers(text) => sides(text)?,
        None => return parse(text, "the text"),
    };
    let ours = parse(&ours, "our side")?;
    let theirs = parse(&theirs, "their side")?;
    let base = base.map(|b| parse(&b, "the common version")).transpose()?;

    // The top-level keys in our order, `files` in its place.
    let mut data = Map::new();
    for key in joined_keys(&ours, &theirs) {
        if key == "files" {
            data.insert(key.clone(), Value::Null);
            continue;
        }
        let what = format!("top-level `{key}`");
        let chosen = pick(
            &what,
            common(base.as_ref(), key),
            ours.get(key),
            theirs.get(key),
        )?;
        if let Some(value) = chosen {
            data.insert(key.clone(), value.clone());
        }
    }

    let files_of = |side: &Map<String, Value>| {
        side.get("files")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let (of, tf) = (files_of(&ours), files_of(&theirs));
    let bf = base.as_ref().map(files_of);
    let mut files = Map::new();
    for rel in joined_keys(&of, &tf) {
        let entry = match (of.get(rel), tf.get(rel)) {
            (Some(o), Some(t)) => {
                let b = bf.as_ref().and_then(|b| b.get(rel));
                Value::Object(merge_entry(rel, b, o, t)?)
            }
            // Added or deleted on one side: the file on disk decides later.
            (Some(side), None) | (None, Some(side)) => side.clone(),
            (None, None) => continue,
        };
        files.insert(rel.clone(), entry);
    }
    data.insert("files".to_string(), Value::Object(files));
    Ok(data)
}
