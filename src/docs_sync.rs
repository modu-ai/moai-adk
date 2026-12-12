//! `docs-sync` (SPEC-20261201-docs-harness-v4 REQ-5 to REQ-7): every page of the documentation
//! site against its English source, and the section frame and the language links of the four
//! READMEs; it reads only. `docs-stamp` (REQ-8, REQ-9): the one write, which records in a
//! translation the source it was made from. A link is never followed.
//!
//! The English sources are the `.md` and `.mdx` files below [`CONTENT_DIR`] outside the top-level
//! folders of [`LANGS`]; a translation has the same path below one of those folders and records in
//! its front matter, as `source_blob`, the git blob ID of its source with CRLF read as LF. So a
//! translation is judged by what its source holds, never by a time or by the history.

use crate::{contract::PROJECT_PATH_UNAVAILABLE, spec_doc};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, String>;

/// The content folder of the documentation site, relative to the project root.
pub const CONTENT_DIR: &str = "docs-site/src/content/docs";
/// The top-level folders of the content folder that hold translations.
const LANGS: [&str; 3] = ["ko", "ja", "zh"];
/// The READMEs of the project root; the first one gives the section frame.
const READMES: [&str; 4] = ["README.md", "README.ko.md", "README.ja.md", "README.zh.md"];
// @cc:careful these are the limits of the guide walk in `src/docs_capture.rs`, which keeps its own
// private copies: change both together.
/// The largest page or README read.
const MAX_BYTES: u64 = spec_doc::MAX_SPEC_BYTES;
/// The most entries walked below the content folder.
const MAX_ENTRIES: usize = 5_000;
/// The deepest folder entered, counted below the content folder or below a language folder, so a
/// source and its translations reach the same depth.
const MAX_DEPTH: usize = 8;
/// Problems listed in the answer; the counts always cover all of them.
const PROBLEMS_MAX: usize = 200;

const MISSING: &str = "missing";
const STALE: &str = "stale";
const UNSTAMPED: &str = "unstamped";
const ORPHANED: &str = "orphaned";
const SKIPPED: &str = "skipped";
const SOURCE_NOT_READ: &str = "its English source was not read";

fn refused(what: impl std::fmt::Display) -> String {
    format!("docs sync refused: {what}")
}

/// The content folder of `root`. It and every folder above it must be a real folder.
fn content_dir(root: &Path) -> Result<PathBuf> {
    let mut dir = root.to_path_buf();
    let mut rel = Vec::new();
    for part in CONTENT_DIR.split('/') {
        dir.push(part);
        rel.push(part);
        let rel = rel.join("/");
        match fs::symlink_metadata(&dir) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => {
                return Err(refused(format!(
                    "{rel} is a link or not a folder; it is never followed"
                )))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(refused(format!(
                    "{CONTENT_DIR} is absent: there is no {rel}"
                )))
            }
            Err(_) => return Err(refused(format!("{rel} could not be examined"))),
        }
    }
    Ok(dir)
}

/// What lies below the content folder, by the path below it.
#[derive(Default)]
struct Tree {
    /// Every entry named like a page that is not a folder; `true` for a regular file.
    pages: BTreeMap<String, bool>,
    /// Every entry that was not read, and why.
    unread: BTreeMap<String, &'static str>,
}

impl Tree {
    /// Whether `rel`, or a folder above it, is an entry that was not read.
    fn is_unread(&self, rel: &str) -> bool {
        rel.match_indices('/')
            .map(|(at, _)| &rel[..at])
            .chain([rel])
            .any(|path| self.unread.contains_key(path))
    }
}

fn is_page(name: &str) -> bool {
    name.ends_with(".md") || name.ends_with(".mdx")
}

/// The language folder `rel` lies in and the path below it.
fn translation(rel: &str) -> Option<(&str, &str)> {
    rel.split_once('/')
        .filter(|(first, _)| LANGS.contains(first))
}

fn walk(content: &Path) -> Result<Tree> {
    let mut tree = Tree::default();
    let mut pending = vec![(String::new(), 0)];
    let mut seen = 0;
    while let Some((dir, depth)) = pending.pop() {
        let unlisted = |tree: &mut Tree| {
            if dir.is_empty() {
                return Err(refused(format!("{CONTENT_DIR} could not be listed")));
            }
            tree.unread.insert(dir.clone(), "it could not be listed");
            Ok(())
        };
        let Ok(entries) = fs::read_dir(content.join(&dir)) else {
            unlisted(&mut tree)?;
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                unlisted(&mut tree)?;
                break;
            };
            seen += 1;
            if seen > MAX_ENTRIES {
                return Err(refused(format!(
                    "more than {MAX_ENTRIES} entries below {CONTENT_DIR}"
                )));
            }
            let raw = entry.file_name();
            let name = raw.to_string_lossy();
            let rel = if dir.is_empty() {
                name.to_string()
            } else {
                format!("{dir}/{name}")
            };
            if raw.to_str().is_none() {
                tree.unread.insert(rel, "its name is not UTF-8");
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                tree.unread.insert(rel, "it could not be examined");
                continue;
            };
            if meta.is_dir() {
                if dir.is_empty() && LANGS.contains(&&*name) {
                    pending.push((rel, 0));
                } else if depth < MAX_DEPTH {
                    pending.push((rel, depth + 1));
                } else {
                    tree.unread.insert(rel, "the folder is too deep");
                }
                continue;
            }
            if !meta.is_file() {
                tree.unread.insert(
                    rel.clone(),
                    "a link or another kind of entry is not followed",
                );
            }
            if is_page(&name) {
                tree.pages.insert(rel, meta.is_file());
            }
        }
    }
    Ok(tree)
}

/// The bytes of a file of at most [`MAX_BYTES`].
fn read_capped(path: &Path) -> std::result::Result<Vec<u8>, &'static str> {
    let file = fs::File::open(path).map_err(|_| "it could not be opened")?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "it could not be read")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("it is too large");
    }
    Ok(bytes)
}

fn read_text(path: &Path) -> std::result::Result<String, &'static str> {
    String::from_utf8(read_capped(path)?).map_err(|_| "it is not UTF-8")
}

/// `bytes` with every CRLF turned into LF.
fn lf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (at, &b) in bytes.iter().enumerate() {
        if !(b == b'\r' && bytes.get(at + 1) == Some(&b'\n')) {
            out.push(b);
        }
    }
    out
}

/// Whether `value` has the form of a git blob ID of either object format.
fn is_blob_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The git blob ID of `source` with CRLF read as LF, in the object format of the repository that
/// holds `root` (SHA-1 outside one). `--stdin` without a path applies no filter, and nothing is
/// written to the repository.
fn blob_id(root: &Path, source: &[u8]) -> Result<String> {
    let failed = || "docs sync: git hash-object failed".to_string();
    let mut cmd = Command::new(crate::program::resolve("git"));
    cmd.arg("-C")
        .arg(root)
        .args(["--no-optional-locks", "hash-object", "--stdin"]);
    crate::identity::scrub_git_env(&mut cmd);
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "git unavailable".to_string())?;
    // git prints only after it has read everything, so writing first cannot block. The pipe is
    // closed at the end of this statement, and the child is waited for whatever the write did.
    let fed = child
        .stdin
        .take()
        .map(|mut pipe| pipe.write_all(&lf(source)));
    let out = child.wait_with_output().map_err(|_| failed())?;
    let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if matches!(fed, Some(Ok(()))) && out.status.success() && is_blob_id(&id) {
        Ok(id)
    } else {
        Err(failed())
    }
}

/// The `source_blob` of the `---` front matter of `text`, bare or quoted, or why there is none to
/// compare. Only a top-level key counts.
fn recorded(text: &str) -> std::result::Result<&str, &'static str> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Err("it has no front matter");
    }
    let mut found = None;
    for line in lines {
        if line.trim_end() == "---" {
            let value = found
                .map(str::trim)
                .ok_or("its front matter has no source_blob field")?;
            let value = ['"', '\'']
                .iter()
                .find_map(|&q| value.strip_prefix(q)?.strip_suffix(q))
                .unwrap_or(value);
            return if is_blob_id(value) {
                Ok(value)
            } else {
                Err("source_blob is not 40 or 64 hex digits")
            };
        }
        if found.is_none() {
            found = line.strip_prefix("source_blob:");
        }
    }
    Err("its front matter is not closed")
}

/// A page that is not fresh. Paths are relative to the project root.
#[derive(Serialize)]
struct Problem {
    state: &'static str,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recorded: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

impl Problem {
    /// A problem of the entry `rel` below the content folder.
    fn new(state: &'static str, rel: &str) -> Self {
        Self {
            state,
            path: format!("{CONTENT_DIR}/{rel}"),
            source: None,
            recorded: None,
            current: None,
            reason: None,
        }
    }

    fn of_source(mut self, rel: &str) -> Self {
        self.source = Some(format!("{CONTENT_DIR}/{rel}"));
        self
    }

    fn because(mut self, reason: &'static str) -> Self {
        self.reason = Some(reason);
        self
    }
}

/// The pages of the content folder as judged.
#[derive(Default)]
struct Pages {
    sources: usize,
    /// The expected translations that are there as regular files.
    translations: usize,
    fresh: usize,
    problems: Vec<Problem>,
}

fn pages(root: &Path, content: &Path, tree: &Tree) -> Result<Pages> {
    let mut out = Pages::default();
    for (rel, &reason) in &tree.unread {
        out.problems
            .push(Problem::new(SKIPPED, rel).because(reason));
    }
    for (source, &is_file) in &tree.pages {
        if translation(source).is_some() {
            continue;
        }
        out.sources += 1;
        // `None`: the source was not read, and the entry is listed as skipped.
        let bytes = if is_file {
            match read_capped(&content.join(source)) {
                Ok(bytes) => Some(bytes),
                Err(reason) => {
                    out.problems
                        .push(Problem::new(SKIPPED, source).because(reason));
                    None
                }
            }
        } else {
            None
        };
        // Asked of git once, and only when a translation is there to compare.
        let mut current: Option<String> = None;
        for lang in LANGS {
            let rel = format!("{lang}/{source}");
            if tree.is_unread(&rel) {
                // Listed already; a page below an unread folder is not known to be missing.
                continue;
            }
            let problem = |state| Problem::new(state, &rel).of_source(source);
            if !tree.pages.contains_key(&rel) {
                out.problems.push(problem(MISSING));
                continue;
            }
            out.translations += 1;
            let Some(bytes) = &bytes else {
                out.problems.push(problem(SKIPPED).because(SOURCE_NOT_READ));
                continue;
            };
            let text = match read_text(&content.join(&rel)) {
                Ok(text) => text,
                Err(reason) => {
                    out.problems.push(problem(SKIPPED).because(reason));
                    continue;
                }
            };
            let now = match &current {
                Some(id) => id.clone(),
                None => current.insert(blob_id(root, bytes)?).clone(),
            };
            match recorded(&text) {
                Ok(id) if id.eq_ignore_ascii_case(&now) => out.fresh += 1,
                Ok(id) => {
                    let mut stale = problem(STALE);
                    stale.recorded = Some(id.to_string());
                    stale.current = Some(now);
                    out.problems.push(stale);
                }
                Err(reason) => {
                    let mut unstamped = problem(UNSTAMPED).because(reason);
                    unstamped.current = Some(now);
                    out.problems.push(unstamped);
                }
            }
        }
    }
    // The translations that belong to no source page.
    for (rel, &is_file) in &tree.pages {
        let Some((_, source)) = translation(rel) else {
            continue;
        };
        // A path inside a language folder is never an English source.
        let has_source = translation(source).is_none() && tree.pages.contains_key(source);
        if !is_file || has_source {
            continue;
        }
        out.problems.push(if tree.is_unread(source) {
            Problem::new(SKIPPED, rel)
                .of_source(source)
                .because(SOURCE_NOT_READ)
        } else {
            Problem::new(ORPHANED, rel)
        });
    }
    out.problems.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// `line` without its indentation, when that is at most three spaces: four make it code.
fn unindented(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(' ');
    (line.len() - rest.len() <= 3).then_some(rest)
}

/// The code fence `line` writes: its character, its length and the text after it.
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let line = unindented(line)?;
    let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let rest = line.trim_start_matches(mark);
    let length = line.len() - rest.len();
    (length >= 3).then_some((mark, length, rest))
}

/// The lines of `text` outside fenced code blocks. A block closes with a fence of its own
/// character, at least as long and with nothing after it, or at the end of the text.
fn outside_fences(text: &str) -> Vec<&str> {
    let mut open: Option<(char, usize)> = None;
    let mut out = Vec::new();
    for line in text.lines() {
        match (open, fence(line)) {
            (Some((mark, length)), Some((c, n, rest)))
                if c == mark && n >= length && rest.trim().is_empty() =>
            {
                open = None
            }
            (Some(_), _) => {}
            // Backticks after a run of backticks make it inline code, not a fence.
            (None, Some((c, n, rest))) if !(c == '`' && rest.contains('`')) => open = Some((c, n)),
            (None, _) => out.push(line),
        }
    }
    out
}

/// The levels of the `#` headings among `lines`, in order.
fn heading_levels(lines: &[&str]) -> Vec<usize> {
    lines
        .iter()
        .filter_map(|line| {
            let line = unindented(line)?;
            let rest = line.trim_start_matches('#');
            let level = line.len() - rest.len();
            let ends = rest.is_empty() || rest.starts_with([' ', '\t']);
            ((1..=6).contains(&level) && ends).then_some(level)
        })
        .collect()
}

/// The length of the inline code span at the start of `text`, which begins with `ticks`
/// backticks, when a run of the same length closes it on the same line.
fn code_span(text: &str, ticks: usize) -> Option<usize> {
    let mut at = ticks;
    loop {
        at += text[at..].find(['`', '\n'])?;
        let run = text.len() - at - text[at..].trim_start_matches('`').len();
        if run == 0 {
            return None;
        }
        at += run;
        if run == ticks {
            return Some(at);
        }
    }
}

/// `text` without its HTML comments and inline code spans: only what is left can be a link.
fn without_comments_and_code(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // Once one comment has no end, none of the later ones has: they are not searched again.
    let mut comments_end = true;
    while let Some(at) = rest.find(['`', '<']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(inside) = rest.strip_prefix("<!--").filter(|_| comments_end) {
            if let Some(end) = inside.find("-->") {
                rest = &inside[end + "-->".len()..];
                out.push(' ');
                continue;
            }
            comments_end = false;
        }
        let ticks = rest.len() - rest.trim_start_matches('`').len();
        let span = (ticks > 0).then(|| code_span(rest, ticks)).flatten();
        if let Some(length) = span {
            rest = &rest[length..];
            out.push(' ');
        } else {
            // The whole run of backticks, or the one `<`, stays as text.
            let (kept, after) = rest.split_at(ticks.max(1));
            out.push_str(kept);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Whether `text` links to the file `name` beside it: a Markdown link or an HTML `href`, with or
/// without `./`, a title or a `#fragment`.
fn links_to(text: &str, name: &str) -> bool {
    ["](", "href=\"", "href='"].iter().any(|opening| {
        text.split(opening).skip(1).any(|target| {
            let target = target.strip_prefix("./").unwrap_or(target);
            target
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with([')', '"', '\'', '#', '?', ' ']))
        })
    })
}

/// One thing wrong with a README.
#[derive(Serialize)]
struct ReadmeProblem {
    path: &'static str,
    state: &'static str,
    detail: String,
}

/// A README of the project root. One that is not read counts as missing, with the reason.
fn read_readme(root: &Path, name: &str) -> std::result::Result<String, &'static str> {
    let path = root.join(name);
    match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() => read_text(&path),
        Ok(_) => Err("it is a link or not a regular file; it is not read"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("the file is absent"),
        Err(_) => Err("it could not be examined"),
    }
}

fn frame_difference(want: &[usize], got: &[usize]) -> String {
    match want.iter().zip(got).position(|(a, b)| a != b) {
        Some(at) => format!(
            "heading {} is level {}; in {} it is level {}",
            at + 1,
            got[at],
            READMES[0],
            want[at]
        ),
        None => format!(
            "it has {} headings; {} has {}",
            got.len(),
            READMES[0],
            want.len()
        ),
    }
}

/// How many READMEs were read, and what is wrong with the four.
fn readmes(root: &Path) -> (usize, Vec<ReadmeProblem>) {
    let (mut files, mut problems) = (0, Vec::new());
    // The frame of the first README; none when it was not read.
    let mut frame: Option<Vec<usize>> = None;
    for name in READMES {
        let mut add = |state, detail| {
            problems.push(ReadmeProblem {
                path: name,
                state,
                detail,
            })
        };
        let text = match read_readme(root, name) {
            Ok(text) => text,
            Err(reason) => {
                add(MISSING, reason.to_string());
                continue;
            }
        };
        files += 1;
        let lines = outside_fences(&text);
        let levels = heading_levels(&lines);
        if name == READMES[0] {
            frame = Some(levels);
        } else if let Some(want) = frame.as_ref().filter(|want| **want != levels) {
            add("frame", frame_difference(want, &levels));
        }
        let shown = without_comments_and_code(&lines.join("\n"));
        let unlinked: Vec<&str> = READMES
            .into_iter()
            .filter(|&other| other != name && !links_to(&shown, other))
            .collect();
        if !unlinked.is_empty() {
            add("link", format!("no link to {}", unlinked.join(", ")));
        }
    }
    (files, problems)
}

/// The answer of `docs-sync` for `project`. `result` is `FAIL` when a page is not fresh, an entry
/// was not read or a README has a problem.
pub fn check(project: &Path) -> Result<Value> {
    let root = fs::canonicalize(project).map_err(|_| PROJECT_PATH_UNAVAILABLE.to_string())?;
    let content = content_dir(&root)?;
    let tree = walk(&content)?;
    let pages = pages(&root, &content, &tree)?;
    let (files, readme_problems) = readmes(&root);
    let count = |state| pages.problems.iter().filter(|p| p.state == state).count();
    let passed = pages.problems.is_empty() && readme_problems.is_empty();
    let listed = &pages.problems[..pages.problems.len().min(PROBLEMS_MAX)];
    Ok(json!({
        "result": if passed { "PASS" } else { "FAIL" },
        "pages": {"sources": pages.sources, "translations": pages.translations},
        "counts": {
            "fresh": pages.fresh,
            "stale": count(STALE),
            "missing": count(MISSING),
            "unstamped": count(UNSTAMPED),
            "orphaned": count(ORPHANED),
            "skipped": count(SKIPPED),
        },
        "problems": listed,
        "omitted": pages.problems.len() - listed.len(),
        "readmes": {"files": files, "problems": readme_problems},
        "writes": false,
    }))
}

// The refusals of `stamp` name no path: the kind of an error is read from its words, and a page
// name could hold one of them.
fn stamp_refused(what: impl std::fmt::Display) -> String {
    format!("docs stamp refused: {what}")
}

/// The names of `page`, a path below the project folder.
fn page_names(page: &Path) -> Result<Vec<&str>> {
    let mut names = Vec::new();
    for part in page.components() {
        match part {
            Component::CurDir => {}
            Component::Normal(name) => names.push(
                name.to_str()
                    .ok_or_else(|| stamp_refused("the path is not UTF-8"))?,
            ),
            Component::ParentDir => return Err(stamp_refused("the path must not hold `..`")),
            Component::RootDir | Component::Prefix(_) => {
                return Err(stamp_refused(
                    "the path must be relative to the project folder",
                ))
            }
        }
    }
    Ok(names)
}

/// The regular file `rel` below `root`, reached through real folders only; `what` names it in a
/// refusal. Every name must be spelled as its folder lists it: `docs-sync` compares names exactly,
/// so a file system that ignores case must not find a page or a source that it would not.
fn real_file(root: &Path, rel: &str, what: &str) -> Result<(PathBuf, fs::Metadata)> {
    let absent = || stamp_refused(format!("there is no {what}"));
    let unexamined = |_| stamp_refused(format!("the way to the {what} could not be examined"));
    let mut path = root.to_path_buf();
    let mut names = rel.split('/').peekable();
    while let Some(name) = names.next() {
        let mut listed = false;
        for entry in fs::read_dir(&path).map_err(unexamined)? {
            if entry.map_err(unexamined)?.file_name().to_str() == Some(name) {
                listed = true;
                break;
            }
        }
        if !listed {
            return Err(absent());
        }
        path.push(name);
        let meta = fs::symlink_metadata(&path).map_err(unexamined)?;
        if meta.file_type().is_symlink() {
            return Err(stamp_refused(format!(
                "the {what} is a link or lies behind one; it is never followed"
            )));
        }
        if names.peek().is_some() {
            if !meta.is_dir() {
                return Err(absent());
            }
        } else if meta.is_file() {
            return Ok((path, meta));
        } else {
            return Err(stamp_refused(format!("the {what} is not a regular file")));
        }
    }
    Err(absent())
}

/// `text` with `source_blob: "<id>"` in its front matter: the top-level line replaced, or one
/// added before the closing `---` with the line end of the opening one. `None` when it records
/// `id` already, as [`recorded`] reads it.
fn stamped(text: &str, id: &str) -> std::result::Result<Option<String>, &'static str> {
    let mut lines = text.split_inclusive('\n');
    let open = lines
        .next()
        .filter(|line| line.trim_end() == "---")
        .ok_or("it has no front matter")?;
    let line = format!("source_blob: \"{id}\"");
    let mut at = open.len();
    // The bytes of the field's line without its line end.
    let mut field = None;
    for next in lines {
        let body = next
            .strip_suffix('\n')
            .map_or(next, |body| body.strip_suffix('\r').unwrap_or(body));
        if next.trim_end() == "---" {
            if recorded(text).is_ok_and(|now| now.eq_ignore_ascii_case(id)) {
                return Ok(None);
            }
            return Ok(Some(match field {
                Some((from, to)) => format!("{}{line}{}", &text[..from], &text[to..]),
                None => {
                    let end = if open.ends_with("\r\n") { "\r\n" } else { "\n" };
                    format!("{}{line}{end}{}", &text[..at], &text[at..])
                }
            }));
        }
        if body.starts_with("source_blob:") && field.replace((at, at + body.len())).is_some() {
            return Err("its front matter has more than one source_blob line");
        }
        at += next.len();
    }
    Err("its front matter is not closed")
}

/// Puts `bytes` in place of the file `path` through a temporary file beside it that gets
/// `permissions`; a failure removes that file and leaves `path` as it was.
// @cc:careful the page is read before this and not compared again: an edit saved between the read
// and the rename is lost.
fn replace(path: &Path, bytes: &[u8], permissions: fs::Permissions) -> std::io::Result<()> {
    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().set_permissions(permissions)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// Records in the front matter of the translation `page` the blob ID of its English source as it
/// is now. `page` is relative to `project`; no other byte and no other file is written, and
/// nothing at all when the page records that ID already.
pub fn stamp(project: &Path, page: &Path) -> Result<Value> {
    let root = fs::canonicalize(project).map_err(|_| PROJECT_PATH_UNAVAILABLE.to_string())?;
    let names = page_names(page)?;
    let path = names.join("/");
    let source = path
        .strip_prefix(CONTENT_DIR)
        .and_then(|rest| rest.strip_prefix('/'))
        .filter(|rest| is_page(rest))
        .and_then(translation)
        .map(|(_, source)| source)
        .ok_or_else(|| {
            stamp_refused(format!(
                "not a translation page: it must be a .md or .mdx file below ko, ja or zh in \
                 {CONTENT_DIR}"
            ))
        })?;
    let (file, meta) = real_file(&root, &path, "page")?;
    let text = read_text(&file).map_err(|why| stamp_refused(format!("the page: {why}")))?;
    // A path inside a language folder is never an English source.
    if translation(source).is_some() {
        return Err(stamp_refused("there is no English source"));
    }
    let source = format!("{CONTENT_DIR}/{source}");
    let (source_file, _) = real_file(&root, &source, "English source")?;
    let bytes = read_capped(&source_file)
        .map_err(|why| stamp_refused(format!("the English source: {why}")))?;
    let blob = blob_id(&root, &bytes)?;
    let new = stamped(&text, &blob).map_err(|why| stamp_refused(format!("the page: {why}")))?;
    let changed = new.is_some();
    if let Some(new) = new {
        if new.len() as u64 > MAX_BYTES {
            return Err(stamp_refused("the stamped page would be too large"));
        }
        replace(&file, new.as_bytes(), meta.permissions())
            .map_err(|e| format!("docs stamp: write failed: {}", e.kind()))?;
    }
    Ok(json!({
        "path": path,
        "source": source,
        "blob": blob,
        "changed": changed,
        "writes": changed,
    }))
}
