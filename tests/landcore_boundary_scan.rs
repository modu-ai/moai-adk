//! SPEC-20261129-landing-engine-boundary AC-3 (REQ-1, REQ-4, REQ-5): the landing files start no
//! process and hand git no argument list, and `src/landcore` imports no card or ledger code and
//! scrubs the environment of every process it starts. A failure names the file and the line.
//!
//! A text scan: `//` comments and a column-0 `#[cfg(test)] mod <name> {` block are skipped.
//! `tests/git_env_scrub.rs` matches only a literal program name, so it does not see the runners of
//! the boundary, which take the program from a variable.

use std::fs;
use std::path::{Path, PathBuf};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

const BATCH: &str = "src/card/land/batch.rs";
const CHECK: &str = "src/card/land/check.rs";
const LANDED: &str = "src/card/landed.rs";

/// The landing files of the SPEC's scope. Any other `.rs` under `src/card/land/` is scanned too.
const LANDING: [&str; 8] = [
    "src/card/land.rs",
    BATCH,
    CHECK,
    "src/card/land/scans.rs",
    "src/card/land/sync.rs",
    LANDED,
    "src/card/follow.rs",
    "src/card/spec_link.rs",
];

/// The old names that other card code still imports: each line is allowed in its own file only.
const REEXPORTS: [(&str, &str); 2] = [
    (LANDED, "pub(super) use crate::landcore::git;"),
    (CHECK, "pub(crate) use crate::landcore::git_text;"),
];

/// Names a landing file may not use: each reaches a runner that takes an argument list.
const RUNNER_NAMES: [&str; 6] = [
    "landed::git",
    "check::git",
    "git_text",
    "git_with_stdin",
    "landcore::git",
    "landcore::run",
];

/// What the boundary module may not name.
const OUTER_NAMES: [&str; 4] = ["crate::card", "crate::ledger", "super::card", "rusqlite"];

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `text` twice: with `//` comments blanked, and with string contents blanked as well. Line breaks
/// stay, so line numbers do too.
fn blank(text: &str) -> (String, String) {
    let chars: Vec<char> = text.chars().collect();
    let (mut kept, mut code) = (chars.clone(), chars.clone());
    let at = |i: usize| chars.get(i).copied();
    let hide = |view: &mut Vec<char>, i: usize| {
        if at(i).is_some_and(|c| c != '\n') {
            view[i] = ' ';
        }
    };
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '/' if at(i + 1) == Some('/') => {
                while i < chars.len() && chars[i] != '\n' {
                    hide(&mut kept, i);
                    hide(&mut code, i);
                    i += 1;
                }
            }
            // A character literal may hold a quote; a lifetime has no closing quote.
            '\'' if at(i + 1) == Some('\\') => {
                i += 3;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            '\'' if at(i + 2) == Some('\'') => i += 3,
            'r' if i == 0 || !ident(chars[i - 1]) || chars[i - 1] == 'b' => {
                let hashes = chars[i + 1..].iter().take_while(|c| **c == '#').count();
                if at(i + 1 + hashes) != Some('"') {
                    i += 1;
                    continue;
                }
                i += hashes + 2;
                while i < chars.len()
                    && !(chars[i] == '"' && (1..=hashes).all(|k| at(i + k) == Some('#')))
                {
                    hide(&mut code, i);
                    i += 1;
                }
                i += hashes + 1;
            }
            '"' => {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    let step = if chars[i] == '\\' { 2 } else { 1 };
                    for k in i..i + step {
                        hide(&mut code, k);
                    }
                    i += step;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    (kept.into_iter().collect(), code.into_iter().collect())
}

/// Which lines belong to a `#[cfg(test)] mod <name> {` block, up to its `}` in column 0.
fn test_module_lines(lines: &[&str]) -> Vec<bool> {
    let mut skip = vec![false; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        if let Some(rest) = lines[i].strip_prefix("#[cfg(test)]") {
            let (mut open, mut head) = (i, rest.trim());
            // Other attributes and blanked comment lines may stand before the `mod`.
            while head.is_empty() || head.starts_with("#[") {
                open += 1;
                let Some(line) = lines.get(open) else { break };
                head = line.trim_end();
            }
            if head.starts_with("mod ") && head.ends_with('{') {
                if let Some(close) = (open + 1..lines.len()).find(|&k| lines[k].trim_end() == "}") {
                    skip[i..=close].fill(true);
                    i = close;
                }
            }
        }
        i += 1;
    }
    skip
}

/// The two views of `blank` without test modules and without the re-export lines `rel` may hold.
fn views(rel: &str, text: &str) -> (String, String) {
    let (kept, code) = blank(text);
    let code_lines: Vec<&str> = code.lines().collect();
    let mut skip = test_module_lines(&code_lines);
    for (i, line) in code_lines.iter().enumerate() {
        skip[i] |= REEXPORTS
            .iter()
            .any(|(file, allowed)| *file == rel && line.trim() == *allowed);
    }
    let cut = |view: &str| {
        view.lines()
            .zip(&skip)
            .map(|(line, skip)| if *skip { "" } else { line })
            .collect::<Vec<_>>()
            .join("\n")
    };
    (cut(&kept), cut(&code))
}

/// Byte offsets where `needle` stands in `text` and is not part of a longer name.
fn words(text: &str, needle: &str) -> Vec<usize> {
    let head = needle.chars().next().is_some_and(ident);
    let tail = needle.chars().next_back().is_some_and(ident);
    text.match_indices(needle)
        .map(|(at, _)| at)
        .filter(|&at| {
            let before = text[..at].chars().next_back();
            let after = text[at + needle.len()..].chars().next();
            !(head && before.is_some_and(ident) || tail && after.is_some_and(ident))
        })
        .collect()
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// One path a `use` declaration names, groups expanded.
struct Import {
    line: usize,
    public: bool,
    renamed: bool,
    path: String,
}

fn expand(tree: &str, prefix: &str, out: &mut Vec<(String, bool)>) {
    let tree = tree.trim();
    let Some(open) = tree.find('{') else {
        if !tree.is_empty() {
            let mut parts = tree.split_whitespace();
            let path = format!("{prefix}{}", parts.next().unwrap_or(""));
            let path = path.strip_suffix("::self").unwrap_or(&path).to_string();
            out.push((path, parts.next() == Some("as")));
        }
        return;
    };
    let head = format!("{prefix}{}", tree[..open].trim());
    let inner = &tree[open + 1..tree.rfind('}').unwrap_or(tree.len())];
    let (mut depth, mut start) = (0, 0);
    for (i, c) in inner.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                expand(&inner[start..i], &head, out);
                start = i + 1;
            }
            _ => {}
        }
    }
    expand(&inner[start..], &head, out);
}

fn imports(code: &str) -> Vec<Import> {
    let mut out = Vec::new();
    for at in words(code, "use") {
        let Some(end) = code[at..].find(';') else {
            continue;
        };
        let start = code[..at].rfind('\n').map_or(0, |p| p + 1);
        let public = code[start..at].trim_start().starts_with("pub");
        let mut leaves = Vec::new();
        expand(&code[at + "use".len()..at + end], "", &mut leaves);
        out.extend(leaves.into_iter().map(|(path, renamed)| Import {
            line: line_of(code, at),
            public,
            renamed,
            path,
        }));
    }
    out
}

/// Whether `path` names `std::process::Command`, or everything in `std::process`.
fn names_process_command(path: &str) -> bool {
    let parts: Vec<&str> = path.split("::").collect();
    parts
        .windows(2)
        .any(|w| w[0] == "process" && (w[1] == "Command" || w[1] == "*"))
}

fn report(rel: &str, mut found: Vec<(usize, String)>) -> Vec<String> {
    found.sort();
    found.dedup();
    found
        .into_iter()
        .map(|(line, what)| format!("{rel}:{line}: {what}"))
        .collect()
}

/// What a landing file does that only the boundary may do.
fn landing_violations(rel: &str, text: &str) -> Vec<String> {
    let (kept, code) = views(rel, text);
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut flag = |line: usize, what: &str| found.push((line, what.to_string()));
    // The batch check program is the one process a landing file starts.
    let mut batch_program = rel == BATCH;
    for at in words(&code, "Command::new") {
        if batch_program && code[at..].starts_with("Command::new(program)") {
            batch_program = false;
        } else {
            flag(line_of(&code, at), "starts a process");
        }
    }
    for at in words(&code, "git") {
        if code[at + "git".len()..].trim_start().starts_with('(') {
            flag(line_of(&code, at), "calls git(");
        }
    }
    for name in RUNNER_NAMES {
        for at in words(&code, name) {
            flag(line_of(&code, at), &format!("names {name}"));
        }
    }
    for import in imports(&code) {
        for name in RUNNER_NAMES {
            if !words(&import.path, name).is_empty() {
                flag(import.line, &format!("names {name}"));
            }
        }
        if !words(&import.path, "landcore::*").is_empty() {
            flag(import.line, "glob-imports landcore");
        }
        let batch_import = rel == BATCH && !import.renamed && import.path.ends_with("::Command");
        if names_process_command(&import.path) && !batch_import {
            flag(import.line, "imports process::Command");
        }
    }
    for at in words(&kept, "MOAI_GIT_BIN") {
        flag(line_of(&kept, at), "reads MOAI_GIT_BIN");
    }
    report(rel, found)
}

/// What a file of the boundary module does wrong, and how many processes it starts.
fn landcore_violations(rel: &str, text: &str) -> (Vec<String>, usize) {
    let (_, code) = views(rel, text);
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut flag = |line: usize, what: &str| found.push((line, what.to_string()));
    for name in OUTER_NAMES {
        for at in words(&code, name) {
            flag(line_of(&code, at), &format!("names {name}"));
        }
    }
    for import in imports(&code) {
        for name in OUTER_NAMES {
            if !words(&import.path, name).is_empty() {
                flag(import.line, &format!("names {name}"));
            }
        }
        if import.renamed && names_process_command(&import.path) {
            flag(import.line, "renames process::Command");
        }
        // Only the two runners that other card code names may leave the module.
        let mut path = import.path.as_str();
        for prefix in ["self::", "super::", "crate::landcore::"] {
            path = path.strip_prefix(prefix).unwrap_or(path);
        }
        let allowed = !import.renamed && ["run::git", "run::git_text"].contains(&path);
        if import.public && path.starts_with("run::") && !allowed {
            flag(import.line, "re-exports more of run than git and git_text");
        }
    }
    let spawns = words(&code, "Command::new");
    for (n, &at) in spawns.iter().enumerate() {
        let end = spawns.get(n + 1).copied().unwrap_or(code.len());
        let window = &code[at..end];
        let run = [".output(", ".status(", ".spawn("]
            .iter()
            .filter_map(|call| window.find(call))
            .min();
        let scrubbed = window
            .find("scrub_git_env(")
            .is_some_and(|scrub| run.is_none_or(|run| scrub < run));
        if !scrubbed {
            flag(line_of(&code, at), "spawns without scrub_git_env");
        }
    }
    (report(rel, found), spawns.len())
}

/// Every `.rs` file below `dir`, as `/` paths relative to the package root.
fn rs_files(dir: &Path) -> Vec<String> {
    let mut stack: Vec<PathBuf> = vec![dir.to_path_buf()];
    let mut out = Vec::new();
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let rel = path.strip_prefix(ROOT).unwrap().to_string_lossy();
                out.push(rel.replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

fn source(rel: &str) -> String {
    let path = Path::new(ROOT).join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// SPEC-20261129-landing-engine-boundary AC-3 (REQ-1, REQ-5)
#[test]
fn landing_files_start_no_process_and_hand_git_no_argument_list() {
    for rel in LANDING {
        assert!(Path::new(ROOT).join(rel).is_file(), "{rel} is gone");
    }
    let mut files = rs_files(&Path::new(ROOT).join("src/card/land"));
    files.extend(LANDING.map(str::to_string));
    files.sort();
    files.dedup();
    let found: Vec<String> = files
        .iter()
        .flat_map(|rel| landing_violations(rel, &source(rel)))
        .collect();
    assert!(
        found.is_empty(),
        "a landing file runs git outside src/landcore:\n{}",
        found.join("\n")
    );
}

// SPEC-20261129-landing-engine-boundary AC-3 (REQ-4)
#[test]
fn landcore_imports_no_card_or_ledger_code_and_scrubs_every_spawn() {
    // Joined in pieces: the folder itself is not a path of the scan table's `src/landcore/` prefix.
    let files = rs_files(&Path::new(ROOT).join("src").join("landcore"));
    assert!(!files.is_empty(), "src/landcore holds no .rs file");
    let (mut found, mut spawns) = (Vec::new(), 0);
    for rel in &files {
        let (violations, seen) = landcore_violations(rel, &source(rel));
        found.extend(violations);
        spawns += seen;
    }
    assert!(
        spawns >= 1,
        "no process start seen; the scan checks nothing"
    );
    assert!(
        found.is_empty(),
        "src/landcore breaks the boundary:\n{}",
        found.join("\n")
    );
}

/// Asserts that `found` is exactly `want`, given as `(line, what)` in report order.
fn expect(rel: &str, text: &str, found: &[String], want: &[(usize, &str)]) {
    let want: Vec<String> = want
        .iter()
        .map(|(line, what)| format!("{rel}:{line}: {what}"))
        .collect();
    assert_eq!(found, want, "{text}");
}

fn flags_landing(rel: &str, text: &str, want: &[(usize, &str)]) {
    expect(rel, text, &landing_violations(rel, text), want);
}

fn flags_landcore(text: &str, want: &[(usize, &str)]) {
    let rel = "src/landcore/mod.rs";
    expect(rel, text, &landcore_violations(rel, text).0, want);
}

// SPEC-20261129-landing-engine-boundary AC-3: each rule fires on a planted offence.
#[test]
fn the_scan_flags_offending_snippets() {
    let land = "src/card/land.rs";
    flags_landing(
        land,
        "fn f() {\n    std::process::Command::new(\"ls\");\n}\n",
        &[(2, "starts a process")],
    );
    for import in [
        "use std::process::Command;\n",
        "use std::process::{Command, Stdio};\n",
        "use std::{\n    fs,\n    process::{self, Command},\n};\n",
        "use std::process::*;\n",
    ] {
        flags_landing(land, import, &[(1, "imports process::Command")]);
    }
    flags_landing(
        land,
        "fn f(project: &Path) {\n    git(project, &[\"x\"]);\n}\n",
        &[(2, "calls git(")],
    );
    flags_landing(
        land,
        "fn f(project: &Path) {\n    landcore::git(project, &[\"x\"]);\n}\n",
        &[(2, "calls git("), (2, "names landcore::git")],
    );
    flags_landing(
        land,
        "use crate::landcore::{\n    self,\n    git,\n};\n",
        &[(1, "names landcore::git")],
    );
    for (text, what) in [
        ("let run = landed::git;\n", "names landed::git"),
        ("use super::landed::{self, git};\n", "names landed::git"),
        ("let run = check::git;\n", "names check::git"),
        ("use super::check::git_text;\n", "names git_text"),
        ("let a = git_with_stdin;\n", "names git_with_stdin"),
        ("let run = landcore::git;\n", "names landcore::git"),
        ("use crate::landcore::{run};\n", "names landcore::run"),
        ("use crate::landcore::*;\n", "glob-imports landcore"),
        ("let v = var(\"MOAI_GIT_BIN\");\n", "reads MOAI_GIT_BIN"),
    ] {
        flags_landing(land, text, &[(1, what)]);
    }
    // The batch program: one start passes, the second is refused, as is another argument.
    flags_landing(
        BATCH,
        "fn f() {\n    Command::new(program);\n    Command::new(program);\n}\n",
        &[(3, "starts a process")],
    );
    flags_landing(
        BATCH,
        "fn f() {\n    Command::new(other);\n}\n",
        &[(2, "starts a process")],
    );
    flags_landing(
        BATCH,
        "use std::process::Command as Run;\n",
        &[(1, "imports process::Command")],
    );
    // A re-export line is allowed in its own file only.
    flags_landing(
        land,
        "pub(super) use crate::landcore::git;\n",
        &[(1, "names landcore::git")],
    );
    flags_landing(
        LANDED,
        "pub(crate) use crate::landcore::git_text;\n",
        &[(1, "names git_text")],
    );
    // What follows a test module is scanned again.
    flags_landing(
        land,
        "#[cfg(test)]\nmod tests {\n    fn f() {}\n}\nfn g(p: &Path) {\n    git(p, &[]);\n}\n",
        &[(6, "calls git(")],
    );

    for (text, what) in [
        ("use crate::card::land;\n", "names crate::card"),
        (
            "use crate::{\n    card,\n    identity,\n};\n",
            "names crate::card",
        ),
        ("use crate::{ledger::Ledger};\n", "names crate::ledger"),
        (
            "fn f() {\n    super::super::card::x();\n}\n",
            "names super::card",
        ),
        ("use rusqlite::Connection;\n", "names rusqlite"),
        (
            "use std::process::Command as Run;\n",
            "renames process::Command",
        ),
    ] {
        let line = if text.starts_with("fn ") { 2 } else { 1 };
        flags_landcore(text, &[(line, what)]);
    }
    for text in [
        "pub(crate) use run::{git, git_text, git_with_stdin};\n",
        "pub(crate) use run::git as raw;\n",
        "pub use self::run::*;\n",
    ] {
        flags_landcore(text, &[(1, "re-exports more of run than git and git_text")]);
    }
    let unscrubbed = "spawns without scrub_git_env";
    flags_landcore(
        "fn f() {\n    let _ = Command::new(program).output();\n}\n",
        &[(2, unscrubbed)],
    );
    flags_landcore(
        "fn f() {\n    let mut c = Command::new(program);\n    let _ = c.spawn();\n    scrub_git_env(&mut c);\n}\n",
        &[(2, unscrubbed)],
    );
    // The scrub of the next command does not cover the one before it.
    flags_landcore(
        "fn f() {\n    let a = Command::new(program);\n    let mut b = Command::new(program);\n    scrub_git_env(&mut b);\n}\n",
        &[(2, unscrubbed)],
    );
}

// SPEC-20261129-landing-engine-boundary AC-3: what the scan must not report.
#[test]
fn the_scan_accepts_comments_test_modules_and_allowed_lines() {
    let land = "src/card/land.rs";
    for text in [
        "// git(p, &[]) and Command::new(x)\n//! MOAI_GIT_BIN\nfn f() {} // landcore::git\n",
        "#[cfg(test)]\nmod tests {\n    use std::process::Command;\n    fn f() {\n        git(p, &[]);\n        Command::new(\"ls\");\n    }\n}\n",
        "fn f() {\n    linked_git(p);\n    ops::git_dir(tree);\n    landcore::worktree::list(p);\n}\n",
        "use crate::landcore;\nuse crate::landcore::worktree as ops;\n",
        "fn f() -> &'static str {\n    \"git (the program) // git_text\"\n}\n",
    ] {
        flags_landing(land, text, &[]);
    }
    flags_landing(LANDED, "pub(super) use crate::landcore::git;\n", &[]);
    flags_landing(CHECK, "pub(crate) use crate::landcore::git_text;\n", &[]);
    flags_landing(
        BATCH,
        "use std::process::{Command, Stdio};\nfn f() {\n    Ok(again) => Command::new(program)\n}\n",
        &[],
    );

    flags_landcore(
        "// use crate::card;\nuse crate::identity;\npub(crate) use run::{git, git_text};\n",
        &[],
    );
    let scrubbed = "fn f() {\n    let mut c = Command::new(program);\n    scrub_git_env(&mut c);\n    let _ = c.output();\n}\n";
    flags_landcore(scrubbed, &[]);
    let rel = "src/landcore/run.rs";
    assert_eq!(landcore_violations(rel, scrubbed).1, 1);
    // No process start is counted, so the tree scan's "at least one" assertion can fail.
    assert_eq!(landcore_violations(rel, "fn f() {}\n").1, 0);
}
