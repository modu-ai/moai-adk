//! The imports of the two originals in the CLAUDE files, and the part of the pick `move` that
//! takes their lines out (SPEC-20261201-agents-only-move).
//!
//! An import is a word `@<path>` outside fenced code blocks and inline code spans whose path,
//! read from the folder of the file that holds it, is the root `AGENTS.md` or `AGENTS.local.md`.
//! A line goes only when it holds nothing but such imports, optionally after a list marker; every
//! other byte of the file stays. A line that imports an original in any other way (text beside the
//! import, an absolute path) blocks the pick, and so does an original whose own text imports an
//! original, a CLAUDE file that cannot be read and a text an import loads now that would not be
//! whole in its CLAUDE file afterwards.
//!
//! The lines go after the text parts have written, so an interrupted pick loads a text twice and
//! never loses one. The receipt keeps an owner-only copy of each file as it was before its lines
//! went, with the sha256 before and after; the revert writes a copy back only over the bytes the
//! apply left.

use super::originals::IgnoreRecord;
use super::picks::{exists, holds_block, CLAUDE_FILES};
use super::{
    content_of, create_private_dirs, find_block_for, find_guidance, plan_ignore, read_checked,
    remove_block, write_private, Content, Found, IgnoreWrite, Kind, Result, GITIGNORE,
    GUIDANCE_TARGET, LEGACY_TARGET, LOCAL, TARGET,
};
use crate::project_update::claude_md::{resolve, without_code_spans, Fence};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The part of the pick receipt that records the files whose import lines went.
pub(super) const PART: &str = "import-lines";
/// The folder of the receipt that holds the private copy of each of those files.
const COPIES: &str = "imports";
/// The two originals, by their project-relative names.
pub(super) const ORIGINALS: [&str; 2] = [LEGACY_TARGET, LOCAL];
const SHARED_LINE: &str = "the line holds other text beside the import";
const ABSOLUTE_PATH: &str = "the import is written as an absolute path";
const BOM: char = '\u{FEFF}';

/// One line of a file that imports an original.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ImportLine {
    /// Counted from 1.
    pub(super) number: usize,
    /// The line without its line end and without a byte order mark.
    pub(super) text: String,
    /// The originals the line imports, each once.
    pub(super) originals: Vec<&'static str>,
    /// Why the line may not be removed; `None`: it holds nothing but imports.
    pub(super) obstacle: Option<&'static str>,
}

/// The lines of `text`, the text of the project file `rel`, that import one of `names` of the
/// project at `root`. A name that is not in `names` is ordinary text.
pub(super) fn find(text: &str, rel: &str, root: &Path, names: &[&'static str]) -> Vec<ImportLine> {
    let folder = rel.rsplit_once('/').map_or("", |(folder, _)| folder);
    let relative = |word: &str| -> Option<&'static str> {
        let path = resolve(folder, word.strip_prefix('@')?)?;
        names.iter().copied().find(|name| *name == path)
    };
    // Asked only of a file that writes a path from the home folder.
    let home = if text.contains("@~/") {
        crate::layout::environment_home()
    } else {
        None
    };
    let mut fence = Fence::default();
    let mut found = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = match i {
            0 => line.strip_prefix(BOM).unwrap_or(line),
            _ => line,
        };
        if fence.read(line) {
            continue;
        }
        let mut originals = Vec::new();
        let mut by_absolute_path = false;
        for word in without_code_spans(line).split_whitespace() {
            let absolute = word
                .strip_prefix('@')
                .and_then(|path| at_root(root, path, names, home.as_deref()));
            by_absolute_path |= absolute.is_some();
            if let Some(name) = relative(word).or(absolute) {
                if !originals.contains(&name) {
                    originals.push(name);
                }
            }
        }
        if originals.is_empty() {
            continue;
        }
        // Asked of the line as it stands: a code span beside an import is other text too.
        let alone = after_list_marker(line)
            .split_whitespace()
            .all(|word| relative(word).is_some());
        let obstacle = if by_absolute_path {
            Some(ABSOLUTE_PATH)
        } else {
            (!alone).then_some(SHARED_LINE)
        };
        found.push(ImportLine {
            number: i + 1,
            text: line.to_string(),
            originals,
            obstacle,
        });
    }
    found
}

/// The original of `names` that `path` names as an absolute path, written out or from the home
/// folder (`~/`): that file name in the root folder.
fn at_root(
    root: &Path,
    path: &str,
    names: &[&'static str],
    home: Option<&Path>,
) -> Option<&'static str> {
    let path = match path.strip_prefix("~/") {
        Some(rest) => {
            // The `~/` tail is written with `/`, as markdown does. Pushed component by
            // component, it joins with the platform's own separator: inside a verbatim path
            // (`\\?\C:\…`, the form `fs::canonicalize` hands back on Windows) a `/` is an
            // ordinary character and not a separator, so a joined tail would not resolve.
            let mut joined = home?.to_path_buf();
            for component in Path::new(rest).components() {
                joined.push(component.as_os_str());
            }
            joined
        }
        None => PathBuf::from(path),
    };
    if !path.is_absolute() {
        return None;
    }
    // The folders are compared as the file system resolves them; no file is read.
    if fs::canonicalize(path.parent()?).ok()? != fs::canonicalize(root).ok()? {
        return None;
    }
    let file = path.file_name()?;
    names.iter().copied().find(|name| file == *name)
}

/// `line` without a leading list marker (`-`, `*`, `+`, `1.` or `1)` followed by a blank).
fn after_list_marker(line: &str) -> &str {
    let line = line.trim_start();
    let unnumbered = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = if unnumbered.len() < line.len() {
        unnumbered.strip_prefix(['.', ')'])
    } else {
        line.strip_prefix(['-', '*', '+'])
    };
    match rest {
        Some(rest) if rest.starts_with([' ', '\t']) => rest,
        _ => line,
    }
}

/// `text` without the lines of these numbers, each with its line end. Every other byte stays, a
/// byte order mark in front of a removed first line too.
pub(super) fn remove(text: &str, numbers: &[usize]) -> String {
    text.split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| {
            if !numbers.contains(&(i + 1)) {
                line
            } else if i == 0 && line.starts_with(BOM) {
                &line[..BOM.len_utf8()]
            } else {
                ""
            }
        })
        .collect()
}

/// The bytes of a CLAUDE file. `Ok(None)`: there is none. `Err`: a link, a path through one, a
/// folder or a file above the limit; nothing of it is read.
pub(super) fn claude_file(root: &Path, rel: &str) -> Result<Option<Vec<u8>>> {
    crate::apply::target(root, rel).and_then(|path| crate::apply::read_opt(&path))
}

/// A CLAUDE file that reads as text.
struct Held {
    rel: &'static str,
    bytes: Vec<u8>,
    lines: Vec<ImportLine>,
}

/// What the CLAUDE files import, read once.
pub(super) struct Survey {
    /// The originals that are there, links and unreadable ones included. An import of a missing
    /// one is left as it is: removed, its line could not come back through the revert.
    originals: Vec<&'static str>,
    files: Vec<Held>,
    /// The CLAUDE files that are there and are not read, with the reason.
    unread: Vec<(&'static str, String)>,
}

/// One removed line as the preview shows it.
#[derive(Serialize, Deserialize)]
pub(super) struct Line {
    line: usize,
    text: String,
    imports: Vec<String>,
}

/// One CLAUDE file `move` takes lines out of.
#[derive(Serialize, Deserialize)]
pub(super) struct Removal {
    path: String,
    /// The sha256 of the file at the preview.
    sha256: String,
    lines: Vec<Line>,
}

/// What the preview of `move` says about the imports.
pub(super) struct Preview {
    /// Why `move` is blocked, each reason naming its file.
    pub(super) blocked: Vec<String>,
    pub(super) files: Vec<Removal>,
    pub(super) warnings: Vec<String>,
    /// The files the part writes.
    pub(super) writes: Vec<String>,
}

impl Survey {
    pub(super) fn read(root: &Path) -> Survey {
        let originals: Vec<&'static str> = ORIGINALS
            .into_iter()
            .filter(|name| exists(root, name))
            .collect();
        let mut files = Vec::new();
        let mut unread = Vec::new();
        for rel in CLAUDE_FILES {
            match claude_file(root, rel) {
                Ok(None) => {}
                Ok(Some(bytes)) => match std::str::from_utf8(&bytes) {
                    Ok(text) => {
                        let lines = find(text, rel, root, &originals);
                        files.push(Held { rel, bytes, lines });
                    }
                    Err(_) => unread.push((rel, "it is not UTF-8 text".to_string())),
                },
                Err(reason) => unread.push((rel, reason)),
            }
        }
        Survey {
            originals,
            files,
            unread,
        }
    }

    /// `true` when a CLAUDE file imports an original that is there.
    pub(super) fn importing(&self) -> bool {
        self.files.iter().any(|f| !f.lines.is_empty())
    }

    /// The lines `move` removes and everything about the imports that blocks it. `merged` holds
    /// the bytes a CLAUDE file gets from a text part, for each file such a part writes. Writes
    /// nothing.
    pub(super) fn preview(&self, root: &Path, merged: &[(&'static str, Vec<u8>)]) -> Preview {
        let mut blocked: Vec<String> = self
            .unread
            .iter()
            .map(|(rel, reason)| {
                format!("{rel}: {reason}; it is not read, so move cannot tell what it imports")
            })
            .collect();
        let mut imported: Vec<&'static str> = Vec::new();
        let mut files = Vec::new();
        for held in self.files.iter().filter(|f| !f.lines.is_empty()) {
            for line in &held.lines {
                imported.extend(line.originals.iter().copied());
                if let Some(obstacle) = line.obstacle {
                    blocked.push(format!(
                        "{} line {}: {obstacle}; move removes only a line that holds nothing but \
                         relative imports, so change that line and preview again",
                        held.rel, line.number
                    ));
                }
            }
            files.push(Removal {
                path: held.rel.to_string(),
                sha256: crate::digest(&held.bytes),
                lines: held
                    .lines
                    .iter()
                    .map(|l| Line {
                        line: l.number,
                        text: l.text.clone(),
                        imports: l.originals.iter().map(|o| o.to_string()).collect(),
                    })
                    .collect(),
            });
        }
        let imports = |name: &str| imported.contains(&name);
        for name in ORIGINALS.into_iter().filter(|name| imports(name)) {
            if let Err(reason) = read_checked(root, name) {
                blocked.push(format!(
                    "{reason}; it is not copied, so its import line stays"
                ));
            }
        }
        // What each CLAUDE file would hold after the text parts and the removal.
        let mut after: Vec<(&str, Vec<u8>)> = Vec::new();
        for rel in CLAUDE_FILES {
            let held = self.files.iter().find(|f| f.rel == rel);
            let written = merged.iter().find(|(target, _)| *target == rel);
            let Some(bytes) = written.map(|w| &w.1).or(held.map(|h| &h.bytes)) else {
                continue;
            };
            let expected = files
                .iter()
                .find(|f| f.path == rel)
                .map_or(&[][..], |f| &f.lines);
            // A file with a line that may not go is named above already.
            if held.is_some_and(|h| h.lines.iter().any(|l| l.obstacle.is_some())) {
                after.push((rel, bytes.clone()));
                continue;
            }
            match take(root, rel, bytes, &self.originals, expected) {
                Ok(taken) => after.push((rel, taken)),
                Err(reason) => {
                    blocked.push(reason);
                    after.push((rel, bytes.clone()));
                }
            }
        }
        blocked.extend(not_whole(root, &imported, &after));
        let mut warnings = Vec::new();
        if imports(LEGACY_TARGET) {
            warnings.extend(section_warning(root, LEGACY_TARGET));
        }
        let facts = plan_ignore(root, false);
        warnings.extend(facts.warnings);
        let mut writes: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
        writes.extend(facts.write.map(|_| GITIGNORE.to_string()));
        Preview {
            blocked,
            files,
            warnings,
            writes,
        }
    }
}

/// Every line of an original that imports an original: copied, it would import that file from a
/// CLAUDE file.
pub(super) fn nested(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for rel in ORIGINALS {
        let Ok(Some(bytes)) = read_checked(root, rel) else {
            continue;
        };
        for line in find(&String::from_utf8_lossy(&bytes), rel, root, &ORIGINALS) {
            found.push(format!(
                "{rel} line {} imports {}; the copy would carry that import into a CLAUDE file, \
                 so take it out of {rel} and preview again",
                line.number,
                line.originals.join(" and ")
            ));
        }
    }
    found
}

/// `bytes`, the CLAUDE file `rel`, without its import lines, which must be the `expected` ones and
/// each removable.
fn take(
    root: &Path,
    rel: &str,
    bytes: &[u8],
    names: &[&'static str],
    expected: &[Line],
) -> Result<Vec<u8>> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{rel} is not UTF-8 text"))?;
    let found = find(text, rel, root, names);
    let same = found.len() == expected.len()
        && found
            .iter()
            .zip(expected)
            .all(|(now, shown)| now.obstacle.is_none() && now.text == shown.text);
    if !same {
        return Err(format!(
            "{rel} would not hold exactly the import lines the preview shows once the text is \
             copied; no line is removed"
        ));
    }
    let numbers: Vec<usize> = found.iter().map(|l| l.number).collect();
    Ok(remove(text, &numbers).into_bytes())
}

/// Each text an import of the `imported` originals loads now and `after`, the CLAUDE files as the
/// pick leaves them, does not hold whole in the file it belongs to. MoAI's old managed section is
/// no such text: the preview warns about it.
fn not_whole(root: &Path, imported: &[&str], after: &[(&str, Vec<u8>)]) -> Vec<String> {
    let mut missing = Vec::new();
    let mut need = |target: &str, original: &str, text: &[u8]| {
        let held = after.iter().any(|(rel, bytes)| {
            *rel == target && holds_block(&String::from_utf8_lossy(bytes), text)
        });
        if !held {
            missing.push(format!(
                "{target} would not hold, whole, the text that an import of {original} loads now, \
                 so the import line stays"
            ));
        }
    };
    if imported.contains(&LEGACY_TARGET) {
        if let Ok(Found::Source(source)) = find_guidance(root) {
            need(GUIDANCE_TARGET, LEGACY_TARGET, &source.text);
        }
        // Personal text an earlier generation merged into `AGENTS.md` loads with it and belongs
        // in the personal file.
        if let Ok(Some(bytes)) = read_checked(root, LEGACY_TARGET) {
            let text = String::from_utf8_lossy(&bytes);
            if let Ok(Some(block)) = find_block_for(Kind::Local, &text) {
                if !block.body.trim().is_empty() {
                    need(TARGET, LEGACY_TARGET, block.body.as_bytes());
                }
            }
        }
    }
    if imported.contains(&LOCAL) {
        if let Ok(Some(bytes)) = read_checked(root, LOCAL) {
            // A blank file and the text MoAI generated hold nothing to carry.
            if matches!(content_of(&bytes), Content::Personal) {
                need(TARGET, LOCAL, &bytes);
            }
        }
    }
    missing
}

/// What the user is told about MoAI's old managed section of an original whose import goes.
fn section_warning(root: &Path, original: &str) -> Option<String> {
    let bytes = read_checked(root, original).ok()??;
    let (begin, end) = crate::agents::markers(crate::agents::AGENTS_SECTION, "html");
    let removed = remove_block(&String::from_utf8_lossy(&bytes), &begin, &end)?;
    Some(format!(
        "{original} holds MoAI's old managed section ({} lines): once the line that imports \
         {original} is gone, that text stops loading and it is not copied, also text you wrote \
         inside the section",
        removed.lines
    ))
}

/// What the receipt keeps of one file whose lines went.
#[derive(Serialize, Deserialize)]
pub(super) struct FileRecord {
    path: String,
    /// The sha256 of the file just before its lines went; the receipt copy has these bytes.
    before: String,
    /// The sha256 the removal left.
    after: String,
    /// The originals the removed lines import.
    imports: Vec<String>,
}

/// The writes of the part, ready to run.
pub(super) struct Staged {
    /// Each file with its bytes before and after, in the order they are written.
    files: Vec<(String, Vec<u8>, Vec<u8>)>,
    ignore: Option<IgnoreWrite>,
}

/// The first half of the apply, from the files as the text parts left them: compares every CLAUDE
/// file with the `planned` removals, checks that each imported text is whole, writes a private
/// copy of each file that loses a line into the receipt folder `dir` and returns what the receipt
/// records. No project file changes.
pub(super) fn stage(
    root: &Path,
    dir: &Path,
    planned: &[Removal],
) -> Result<(Vec<FileRecord>, Option<IgnoreRecord>, Staged)> {
    let now = Survey::read(root);
    if let Some((rel, reason)) = now.unread.first() {
        return Err(format!("{rel}: {reason}"));
    }
    if let Some(gone) = planned
        .iter()
        .find(|p| !now.files.iter().any(|f| f.rel == p.path))
    {
        return Err(format!("{} changed after the preview", gone.path));
    }
    let mut after: Vec<(&str, Vec<u8>)> = Vec::new();
    for held in &now.files {
        let expected = planned
            .iter()
            .find(|p| p.path == held.rel)
            .map_or(&[][..], |p| &p.lines);
        let taken = take(root, held.rel, &held.bytes, &now.originals, expected)?;
        after.push((held.rel, taken));
    }
    let imported: Vec<&str> = planned
        .iter()
        .flat_map(|p| &p.lines)
        .flat_map(|l| &l.imports)
        .map(String::as_str)
        .collect();
    let missing = not_whole(root, &imported, &after);
    if !missing.is_empty() {
        return Err(missing.join("; "));
    }
    let copies = create_private_dirs(dir, &[COPIES])?;
    let mut records = Vec::new();
    let mut files = Vec::new();
    for removal in planned {
        let rel = removal.path.as_str();
        let (Some(held), Some((_, new))) = (
            now.files.iter().find(|f| f.rel == rel),
            after.iter().find(|(path, _)| *path == rel),
        ) else {
            return Err(format!("{rel} changed after the preview"));
        };
        if let Some((folder, _)) = rel.rsplit_once('/') {
            create_private_dirs(&copies, &[folder])?;
        }
        write_private(&copies.join(rel), &held.bytes)?;
        let mut imports: Vec<String> = Vec::new();
        for name in removal.lines.iter().flat_map(|l| &l.imports) {
            if !imports.contains(name) {
                imports.push(name.clone());
            }
        }
        records.push(FileRecord {
            path: rel.to_string(),
            before: crate::digest(&held.bytes),
            after: crate::digest(new),
            imports,
        });
        files.push((rel.to_string(), held.bytes.clone(), new.clone()));
    }
    let ignore = plan_ignore(root, false).write;
    let record = ignore
        .as_ref()
        .map(|write| IgnoreRecord::keep(dir, write))
        .transpose()?;
    Ok((records, record, Staged { files, ignore }))
}

/// The second half of the apply, after the receipt names the files: the `.gitignore` line first,
/// then each file. Returns the files written.
pub(super) fn commit(root: &Path, staged: &Staged) -> Result<Vec<String>> {
    let mut writes = Vec::new();
    if let Some(g) = &staged.ignore {
        let path = crate::apply::target(root, GITIGNORE)?;
        crate::apply::publish_replace(&path, g.before.as_deref(), &g.new_bytes)
            .map_err(|e| format!("{GITIGNORE} was not written ({e})"))?;
        writes.push(GITIGNORE.to_string());
    }
    for (rel, before, after) in &staged.files {
        crate::apply::target(root, rel)
            .and_then(|path| crate::apply::publish_replace(&path, Some(before), after))
            .map_err(|e| format!("{rel} was not written ({e})"))?;
        writes.push(rel.clone());
    }
    Ok(writes)
}

/// For each file the revert would write back, the originals its lines import that are not there.
pub(super) fn missing(root: &Path, files: &[FileRecord]) -> Vec<(String, &'static str)> {
    let mut missing = Vec::new();
    for f in files {
        let restored = claude_file(root, &f.path)
            .ok()
            .flatten()
            .is_some_and(|now| crate::digest(&now) == f.after);
        if !restored {
            continue;
        }
        for name in ORIGINALS {
            if f.imports.iter().any(|i| i == name)
                && !fs::symlink_metadata(root.join(name)).is_ok_and(|m| m.is_file())
            {
                missing.push((f.path.clone(), name));
            }
        }
    }
    missing
}

/// Writes one file back from the receipt copy. `Ok(true)`: it was written. `Ok(false)`: it holds
/// the earlier bytes already. `Err`: it changed since (it stays as it is), or the receipt cannot
/// give the bytes back.
fn restore_one(root: &Path, dir: &Path, f: &FileRecord) -> Result<bool> {
    if !CLAUDE_FILES.contains(&f.path.as_str()) {
        return Err("the receipt names a file this command never writes".into());
    }
    let path = crate::apply::target(root, &f.path)?;
    let Some(now) = crate::apply::read_opt(&path)? else {
        return Err("the file is gone; nothing was written for it".into());
    };
    let digest = crate::digest(&now);
    if digest == f.before {
        return Ok(false);
    }
    if digest != f.after {
        return Err("the file changed since the apply; it was left as it is".into());
    }
    let copies = dir.join(COPIES);
    let copy = copies.join(&f.path);
    crate::claude::refuse_symlink_dir(&copies)?;
    if let Some(folder) = copy.parent() {
        crate::claude::refuse_symlink_dir(folder)?;
    }
    let earlier =
        crate::claude::read_existing(&copy)?.ok_or("the receipt has no copy of this file")?;
    if crate::digest(&earlier) != f.before {
        return Err(
            "the receipt's copy of this file was altered; nothing was written for it".into(),
        );
    }
    crate::apply::publish_replace(&path, Some(&now), &earlier)?;
    Ok(true)
}

/// Undoes the part: each file goes back in the reverse order of the writes, then the `.gitignore`
/// line goes. Returns the files written and what was kept, each naming its file.
pub(super) fn revert(
    root: &Path,
    dir: &Path,
    receipt_id: &str,
    files: &[FileRecord],
    ignore: Option<&IgnoreRecord>,
) -> (Vec<String>, Vec<Value>) {
    let mut writes = Vec::new();
    let mut kept = Vec::new();
    let mut keep = |path: &str, reason: String| {
        kept.push(json!({
            "part": PART, "path": path, "receipt": receipt_id, "reason": reason,
        }));
    };
    for f in files.iter().rev() {
        match restore_one(root, dir, f) {
            Ok(true) => writes.push(f.path.clone()),
            Ok(false) => {}
            Err(reason) => keep(&f.path, reason),
        }
    }
    if let Some(Err(reason)) = ignore.map(|g| g.revert(root, dir)) {
        keep(GITIGNORE, reason);
    }
    (writes, kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        (tmp, root)
    }

    /// The line number, originals and obstacle of each import line of `text`.
    fn lines(rel: &str, text: &str) -> Vec<(usize, Vec<&'static str>, Option<&'static str>)> {
        let (_tmp, root) = project();
        find(text, rel, &root, &ORIGINALS)
            .into_iter()
            .map(|l| (l.number, l.originals, l.obstacle))
            .collect()
    }

    #[test]
    fn an_import_is_a_word_that_resolves_to_a_root_original_from_its_folder() {
        for (rel, text, name) in [
            ("CLAUDE.md", "@AGENTS.md", LEGACY_TARGET),
            ("CLAUDE.md", "@./AGENTS.local.md", LOCAL),
            ("CLAUDE.local.md", "@AGENTS.md", LEGACY_TARGET),
            (".claude/CLAUDE.md", "@../AGENTS.md", LEGACY_TARGET),
            (".claude/CLAUDE.md", "@../AGENTS.local.md", LOCAL),
            ("CLAUDE.md", "\u{FEFF}@AGENTS.md", LEGACY_TARGET),
            ("CLAUDE.md", "@AGENTS.md\r", LEGACY_TARGET),
        ] {
            assert_eq!(
                lines(rel, &format!("{text}\n")),
                [(1, vec![name], None)],
                "{rel}: {text:?}"
            );
        }
        for (rel, text) in [
            // Read from its own folder, this is `.claude/AGENTS.md`.
            (".claude/CLAUDE.md", "@AGENTS.md"),
            ("CLAUDE.md", "@../AGENTS.md"),
            ("CLAUDE.md", "@docs/AGENTS.md"),
            ("CLAUDE.md", "@AGENTS.md.bak"),
            ("CLAUDE.md", "mail@AGENTS.md"),
            ("CLAUDE.md", "AGENTS.md"),
            ("CLAUDE.md", "`@AGENTS.md`"),
            ("CLAUDE.md", "say `see @AGENTS.md now`"),
            ("CLAUDE.md", "``@AGENTS.local.md``"),
            ("CLAUDE.md", "```\n@AGENTS.md\n```"),
            ("CLAUDE.md", "~~~text\n@AGENTS.md\n~~~"),
            ("CLAUDE.md", "@/elsewhere/AGENTS.md"),
        ] {
            assert_eq!(lines(rel, &format!("{text}\n")), [], "{rel}: {text:?}");
        }
        // A fence that closes ends the code, and the lines keep their numbers.
        assert_eq!(
            lines("CLAUDE.md", "```\ncode\n```\n@AGENTS.md\n"),
            [(4, vec![LEGACY_TARGET], None)]
        );
    }

    #[test]
    fn a_line_is_removable_only_when_it_holds_nothing_but_imports() {
        for text in [
            "@AGENTS.md",
            "   @AGENTS.md  ",
            "- @AGENTS.md",
            "* @AGENTS.md",
            "+ @AGENTS.md",
            "  12. @AGENTS.md",
            "2) @AGENTS.md",
            "@AGENTS.md @AGENTS.local.md",
        ] {
            let found = lines("CLAUDE.md", text);
            assert_eq!(found.len(), 1, "{text:?}");
            assert_eq!(found[0].2, None, "{text:?}");
        }
        for text in [
            "Read @AGENTS.md first",
            "@AGENTS.md is mine",
            "- Rules: @AGENTS.md",
            "> @AGENTS.md",
            "# @AGENTS.md",
            "- - @AGENTS.md",
            "1 @AGENTS.md",
            "@AGENTS.md @docs/other.md",
            "@AGENTS.md `x`",
            "<!-- @AGENTS.md -->",
        ] {
            let found = lines("CLAUDE.md", text);
            assert_eq!(found.len(), 1, "{text:?}");
            assert_eq!(found[0].2, Some(SHARED_LINE), "{text:?}");
        }
        // An original that is not asked for is other text.
        let (_tmp, root) = project();
        let found = find(
            "@AGENTS.md @AGENTS.local.md\n",
            "CLAUDE.md",
            &root,
            &[LEGACY_TARGET],
        );
        assert_eq!(found[0].originals, [LEGACY_TARGET]);
        assert_eq!(found[0].obstacle, Some(SHARED_LINE));
    }

    #[test]
    fn an_absolute_path_to_a_root_original_is_an_import_that_stays() {
        let (_tmp, root) = project();
        // The import names the root as the file system spells it, joined with the platform's
        // own separator: a `/` glued onto the verbatim path a Windows `fs::canonicalize` hands
        // back is an ordinary character there and not a separator, so that spelling is no
        // absolute path a real import line would carry.
        let at = |path: String| find(&path, "CLAUDE.md", &root, &ORIGINALS);
        let found = at(format!("@{}\n", root.join("AGENTS.md").display()));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].originals, [LEGACY_TARGET]);
        assert_eq!(found[0].obstacle, Some(ABSOLUTE_PATH));
        // The same file name below the root is another file.
        fs::create_dir(root.join("docs")).unwrap();
        assert_eq!(
            at(format!(
                "@{}\n",
                root.join("docs").join("AGENTS.md").display()
            )),
            []
        );
        assert_eq!(at(format!("@{}\n", root.join("OTHER.md").display())), []);
        // `~/` is read from the home folder, which is given here and never set.
        let home = root.parent();
        let folder = root.file_name().unwrap().to_str().unwrap();
        let from_home = |path: &str, home| at_root(&root, path, &ORIGINALS, home);
        assert_eq!(
            from_home(&format!("~/{folder}/AGENTS.local.md"), home),
            Some(LOCAL)
        );
        assert_eq!(from_home("~/AGENTS.md", Some(&root)), Some(LEGACY_TARGET));
        assert_eq!(from_home("~/AGENTS.md", home), None);
        assert_eq!(from_home("~/AGENTS.md", None), None);
    }

    #[test]
    fn remove_takes_only_the_named_lines_and_keeps_every_other_byte() {
        assert_eq!(
            remove("a\r\n@AGENTS.md\r\nb\r\n", &[2]),
            "a\r\nb\r\n",
            "line ends"
        );
        assert_eq!(remove("a\n@AGENTS.md", &[2]), "a\n", "no final line end");
        assert_eq!(remove("a\n\n@x\nb", &[3]), "a\n\nb", "blank lines stay");
        assert_eq!(
            remove("\u{FEFF}@AGENTS.md\nb\n", &[1]),
            "\u{FEFF}b\n",
            "the byte order mark stays"
        );
        assert_eq!(remove("x\ny\nz\n", &[1, 3]), "y\n");
        assert_eq!(remove("x\ny\n", &[]), "x\ny\n");
    }
}
