//! The places under `src/` that resolve a HOME state folder, and what each of them does about
//! the one write check (`home_write::check`), are listed below. The run of the checked-in sources
//! fails with every difference, one line each (enforce, switched on by decision D-13 of
//! SPEC-20261127-home-write-check).
//!
//! A row names one function and how many resolving uses it holds. `Entry` and `BestEffort` rows
//! must call the check (or one of the older refusals, or the check of a switched store) in the
//! function body; `Under` rows name the entry row whose call covers them; `Read`, `WayOut` and
//! `Resolver` rows say why they pass without it; an `Unknown` row marks a function nobody has
//! read yet and is itself a difference.
//!
//! The detector reads source text. A resolving use is a module-qualified call of a function in
//! `ROOT_CALLS`, or a join of the state folder, as a constant or a string, onto a value whose
//! name holds `home`. Comments, `#[cfg(test)]` modules that start in the first column and every
//! other string are skipped. A call made inside the module that defines the function, a function
//! brought in under another name and a HOME held in a variable whose name has no `home` in it
//! are not seen.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Fewer resolving uses than this means the scan reads fewer files than it should.
const FLOOR: usize = 60;

/// What a function does about the write check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    /// A write entry: its body calls the check.
    Entry,
    /// Covered by the entry row named in the note (`file::function`).
    Under,
    /// Reads only; the note says what.
    Read,
    /// A clean-up command that must work on a refused HOME; the note says why and where it writes.
    WayOut,
    /// Defines or forwards a root; the note says which.
    Resolver,
    /// A write that must not fail its caller: the body calls the check and skips the write.
    BestEffort,
    /// Not read yet.
    Unknown,
}

/// A function, how many resolving uses it holds, its class and a note.
type Row = (&'static str, &'static str, usize, Class, &'static str);

/// The calls that resolve a HOME state folder: the module that must qualify the call and the
/// function name.
const ROOT_CALLS: [(&str, &str); 14] = [
    ("home_root", "path"),
    ("home_root", "dir"),
    ("home_workdir", "root"),
    ("home_workdir", "projects_root"),
    ("home_workdir", "reports_root"),
    ("home_workdir", "reports_dir"),
    ("home_workdir", "worktrees_root"),
    ("home_workdir", "service_dir"),
    ("home_layout", "rust_path"),
    ("layout", "default_home_root"),
    ("layout", "switched_dir"),
    ("layout", "switched_dir_in"),
    ("layout", "switched_dir_checked"),
    ("project_home", "resolve"),
];

/// Constants that name a state folder; joined onto a value whose name holds `home` they count.
const FOLDER_NAMES: [&str; 2] = ["MOAI_DIR", "HOME_STATE_DIR"];

/// A string that spells the state folder, alone or with a path below it: joined the same way it
/// counts like a constant. A name that only starts the same does not.
fn spells_state_folder(text: &str) -> bool {
    text.strip_prefix(moai_cli::state_root::MOAI_DIR)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Calls that stand for the check besides `home_write::check`: the two older refusals.
const OLDER_GATES: [&str; 3] = ["check_ready", "check_home_ready", "backup_root"];

/// The helpers that only make the check of a store switched into HOME
/// (`home_write::check_store`).
const SWITCHED_GATES: [&str; 2] = ["check_switched_receipts", "check_switched"];

#[derive(Debug, PartialEq)]
enum Token {
    Word(String),
    Text(String),
    Mark(char),
}

/// The tokens of Rust source with comments dropped; the flag says the token starts its line.
fn tokens(source: &str) -> Vec<(Token, bool)> {
    let s: Vec<char> = source.chars().collect();
    let at = |i: usize| s.get(i).copied().unwrap_or('\0');
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let first = i == 0 || s[i - 1] == '\n';
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && at(i + 1) == '/' {
            while i < s.len() && s[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == '*' {
            let mut depth = 0usize;
            while i < s.len() {
                if s[i] == '/' && at(i + 1) == '*' {
                    depth += 1;
                    i += 2;
                } else if s[i] == '*' && at(i + 1) == '/' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if c == '"' {
            let start = i + 1;
            i = start;
            while i < s.len() && s[i] != '"' {
                i += if s[i] == '\\' { 2 } else { 1 };
            }
            let end = i.min(s.len());
            out.push((Token::Text(s[start..end].iter().collect()), first));
            i += 1;
        } else if c == '\'' {
            if at(i + 1) == '\\' {
                // An escaped character literal.
                i += 3;
                while i < s.len() && s[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if at(i + 2) == '\'' {
                i += 3;
            } else {
                // A lifetime or a label.
                i += 1;
            }
        } else if word(c) {
            let start = i;
            while i < s.len() && word(s[i]) {
                i += 1;
            }
            let name: String = s[start..i].iter().collect();
            let hashes = s[i..].iter().take_while(|&&c| c == '#').count();
            if matches!(name.as_str(), "r" | "br" | "cr") && at(i + hashes) == '"' {
                // A raw string ends at a quote followed by as many `#` as opened it.
                let from = i + hashes + 1;
                let mut j = from;
                while j < s.len() && !(s[j] == '"' && (1..=hashes).all(|k| at(j + k) == '#')) {
                    j += 1;
                }
                let end = j.min(s.len());
                out.push((Token::Text(s[from..end].iter().collect()), first));
                i = j + 1 + hashes;
            } else {
                out.push((Token::Word(name), first));
            }
        } else {
            out.push((Token::Mark(c), first));
            i += 1;
        }
    }
    out
}

/// Where the rows are matched with the source: file and enclosing function.
type Key = (String, String);

/// What one source file holds: the resolving uses by function, the functions that call a gate,
/// and the bare imports of a resolving function.
#[derive(Default)]
struct Found {
    uses: BTreeMap<Key, usize>,
    gated: BTreeSet<Key>,
    bare: Vec<String>,
}

fn scan(file: &str, source: &str, found: &mut Found) {
    let list = tokens(source);
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    // `module::` stands right before index `i`.
    let qualified = |i: usize, module: &str| {
        i >= 3 && word(i - 3) == module && mark(i - 2, ':') && mark(i - 1, ':')
    };
    // A `cfg` predicate that holds in test builds only: `test`, or `all(…)` naming it directly.
    let only_in_tests = |from: usize| {
        if word(from) == "test" {
            return mark(from + 1, ')');
        }
        if word(from) != "all" {
            return false;
        }
        let mut depth = 0i32;
        for j in from + 1..list.len() {
            if mark(j, '(') {
                depth += 1;
            } else if mark(j, ')') {
                depth -= 1;
            } else if depth == 1 && word(j) == "test" {
                return true;
            }
            if depth == 0 {
                break;
            }
        }
        false
    };
    let mut braces = 0usize;
    let mut open: Vec<(String, usize)> = Vec::new();
    let mut pending: Option<(String, i32)> = None;
    let mut in_use = false;
    let mut i = 0;
    while i < list.len() {
        let test_only = list[i].1
            && mark(i, '#')
            && mark(i + 1, '[')
            && word(i + 2) == "cfg"
            && mark(i + 3, '(')
            && only_in_tests(i + 4);
        if test_only {
            let mut j = i;
            while mark(j, '#') {
                let mut depth = 0;
                j += 1;
                loop {
                    if mark(j, '[') {
                        depth += 1;
                    } else if mark(j, ']') {
                        depth -= 1;
                    }
                    j += 1;
                    if depth == 0 || j >= list.len() {
                        break;
                    }
                }
            }
            if word(j) == "pub" {
                j += 1;
                if mark(j, '(') {
                    while j < list.len() && !mark(j, ')') {
                        j += 1;
                    }
                    j += 1;
                }
            }
            if word(j) == "mod" && mark(j + 2, '{') {
                let mut depth = 0usize;
                j += 2;
                while j < list.len() {
                    if mark(j, '{') {
                        depth += 1;
                    } else if mark(j, '}') {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    j += 1;
                }
                i = j + 1;
                continue;
            }
        }
        let here = || {
            let function = open
                .last()
                .map_or_else(|| "<file>".to_string(), |(name, _)| name.clone());
            (file.to_string(), function)
        };
        if word(i) == "fn" && !word(i + 1).is_empty() {
            pending = Some((word(i + 1).to_string(), 0));
            i += 2;
            continue;
        }
        if word(i) == "use" {
            in_use = true;
        }
        if mark(i, ';') {
            in_use = false;
        }
        // A bare import of a resolving function: `use …::home_root::{path}`.
        if in_use {
            for (module, name) in ROOT_CALLS {
                if word(i) == module && mark(i + 1, ':') && mark(i + 2, ':') {
                    let group = mark(i + 3, '{');
                    let single = word(i + 3) == name && !mark(i + 4, '(');
                    let in_group = group && {
                        let mut j = i + 4;
                        let mut hit = false;
                        while j < list.len() && !mark(j, '}') {
                            hit |= word(j) == name;
                            j += 1;
                        }
                        hit
                    };
                    if single || in_group {
                        found.bare.push(format!("{file}: {module}::{name}"));
                    }
                }
            }
        }
        if mark(i + 1, '(') && !in_use {
            for (module, name) in ROOT_CALLS {
                if word(i) == name && qualified(i, module) {
                    *found.uses.entry(here()).or_insert(0) += 1;
                }
            }
            if (matches!(word(i), "check" | "check_store") && qualified(i, "home_write"))
                || OLDER_GATES.contains(&word(i))
                || SWITCHED_GATES.contains(&word(i))
            {
                found.gated.insert(here());
            }
            // A state folder, as a constant or a string, joined onto a value whose name holds
            // `home`.
            if word(i) == "join"
                && i >= 2
                && mark(i - 1, '.')
                && word(i - 2).to_lowercase().contains("home")
            {
                let mut depth = 0i32;
                let mut hit = false;
                let mut j = i + 1;
                while j < list.len() {
                    if mark(j, '(') {
                        depth += 1;
                    } else if mark(j, ')') {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        hit |= FOLDER_NAMES.contains(&word(j))
                            || matches!(&list[j].0, Token::Text(t) if spells_state_folder(t));
                    }
                    j += 1;
                }
                if hit {
                    *found.uses.entry(here()).or_insert(0) += 1;
                }
            }
        }
        if let Some((Token::Mark(c), _)) = list.get(i) {
            let in_signature = pending.as_ref().map(|(_, depth)| *depth);
            match (*c, in_signature) {
                ('(' | '[', Some(_)) => pending.as_mut().unwrap().1 += 1,
                (')' | ']', Some(_)) => pending.as_mut().unwrap().1 -= 1,
                (';', Some(0)) => pending = None,
                ('{', _) => {
                    braces += 1;
                    if in_signature == Some(0) {
                        open.push((pending.take().unwrap().0, braces));
                    }
                }
                ('}', _) => {
                    braces = braces.saturating_sub(1);
                    while open.last().is_some_and(|(_, depth)| *depth > braces) {
                        open.pop();
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
}

/// One line for every difference between the rows and the source.
fn compare(files: &[(String, String)], rows: &[Row], floor: usize) -> Vec<String> {
    let mut found = Found::default();
    for (file, source) in files {
        scan(file, source, &mut found);
    }
    let mut lines = Vec::new();
    let total: usize = found.uses.values().sum();
    if total < floor {
        lines.push(format!(
            "the scan found {total} resolving uses, fewer than the floor of {floor}"
        ));
    }
    let mut listed: BTreeMap<Key, usize> = BTreeMap::new();
    for (file, function, count, _, _) in rows {
        *listed
            .entry((file.to_string(), function.to_string()))
            .or_insert(0) += count;
    }
    for (key, count) in &found.uses {
        for _ in listed.get(key).copied().unwrap_or(0)..*count {
            lines.push(format!("unlisted HOME root use in {} fn {}", key.0, key.1));
        }
    }
    for (key, count) in &listed {
        for _ in found.uses.get(key).copied().unwrap_or(0)..*count {
            lines.push(format!(
                "listed HOME root use not found in {} fn {}",
                key.0, key.1
            ));
        }
    }
    for entry in &found.bare {
        lines.push(format!("bare import of a HOME root function in {entry}"));
    }
    let entries: BTreeSet<String> = rows
        .iter()
        .filter(|r| r.3 == Class::Entry)
        .map(|r| format!("{}::{}", r.0, r.1))
        .collect();
    for (file, function, _, class, note) in rows {
        let key = (file.to_string(), function.to_string());
        match class {
            // An entry row is held to the check whether or not the function resolves a root
            // itself: the root is often resolved further down.
            Class::Entry | Class::BestEffort if !found.gated.contains(&key) => {
                lines.push(format!("{file} fn {function}: no call of the write check"));
            }
            Class::Under if !entries.contains(*note) => {
                lines.push(format!(
                    "{file} fn {function}: under `{note}`, which is no entry row"
                ));
            }
            Class::Read | Class::WayOut | Class::Resolver if note.is_empty() => {
                lines.push(format!("{file} fn {function}: no reason given"));
            }
            Class::Unknown => lines.push(format!("{file} fn {function}: not read yet")),
            _ => {}
        }
    }
    lines
}

/// Fails with every difference line.
fn judge(lines: &[String]) -> Result<(), String> {
    if lines.is_empty() {
        Ok(())
    } else {
        Err(lines.join("\n"))
    }
}

fn rust_files(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(root, &path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push((name, fs::read_to_string(&path).unwrap()));
        }
    }
}

#[test]
fn every_home_root_use_in_product_code_is_classified() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(root, &root.join("src"), &mut files);
    let lines = compare(&files, ROWS, FLOOR);
    if let Err(differences) = judge(&lines) {
        panic!("HOME root uses differ from the rows in tests/home_write_scan.rs:\n{differences}");
    }
}

fn planted(file: &str, source: &str) -> Vec<(String, String)> {
    vec![(file.to_string(), source.to_string())]
}

/// A function that reads only, as a row.
fn read_row(function: &'static str, count: usize) -> Row {
    ("src/demo.rs", function, count, Class::Read, "reads only")
}

#[test]
fn an_unlisted_root_use_is_reported_and_enforce_fails() {
    let source = r##"
//! home_root::path(h) in a module comment
/* home_workdir::root(h) /* nested */ home_root::dir(h) */
pub fn listed<'a>(h: &'a Path, x: &'a [u8; 2]) -> Option<PathBuf> {
    let quote = '"';
    let raw = r#"home_root::path(h)"#;
    let text = "home_root::path(h)";
    let other = other_module::path(h);
    Some(crate::home_root::path(h)) // home_root::dir(h)
}
trait T {
    fn declared(&self) -> [u8; 4];
}
#[cfg(test)]
#[allow(dead_code)]
mod tests {
    fn helper(h: &Path) {
        home_root::path(h);
    }
}
#[cfg(all(test, unix))]
mod unix_tests {
    fn helper(h: &Path) {
        home_workdir::projects_root(h);
    }
}
"##;
    let rows = [read_row("listed", 1)];
    let equal = compare(&planted("src/demo.rs", source), &rows, 1);
    assert!(equal.is_empty(), "{equal:?}");

    let more = format!(
        "{source}\nfn added(h: &Path) {{\n    let a = || home_workdir::reports_dir(\n        h, p,\n    );\n}}\n"
    );
    let lines = compare(&planted("src/demo.rs", &more), &rows, 1);
    assert_eq!(lines, ["unlisted HOME root use in src/demo.rs fn added"]);

    // A module that is also built outside tests is product source.
    let built = format!(
        "{source}#[cfg(all(not(test), unix))]\nmod real {{ fn built(h: &Path) {{ home_root::dir(h); }} }}\n"
    );
    let lines = compare(&planted("src/demo.rs", &built), &rows, 1);
    assert_eq!(lines, ["unlisted HOME root use in src/demo.rs fn built"]);

    let gone = compare(&planted("src/demo.rs", "fn listed() {}\n"), &rows, 0);
    assert_eq!(
        gone,
        ["listed HOME root use not found in src/demo.rs fn listed"]
    );

    let join = "fn joined(home: &Path) { let p = home.join(crate::home_root::MOAI_DIR); \
                let q = base.join(MOAI_DIR); let r = home.join(\"x\"); }\n";
    let lines = compare(&planted("src/demo.rs", join), &[], 0);
    assert_eq!(lines, ["unlisted HOME root use in src/demo.rs fn joined"]);

    let bare = "use crate::home_root::{dir, path};\nuse crate::layout::switched_dir;\nuse crate::home_root::MOAI_DIR;\nfn f() {}\n";
    let lines = compare(&planted("src/demo.rs", bare), &[], 0);
    assert_eq!(
        lines,
        [
            "bare import of a HOME root function in src/demo.rs: home_root::path",
            "bare import of a HOME root function in src/demo.rs: home_root::dir",
            "bare import of a HOME root function in src/demo.rs: layout::switched_dir",
        ]
    );

    let few = compare(&planted("src/demo.rs", "fn f() {}\n"), &[], 3);
    assert_eq!(
        few,
        ["the scan found 0 resolving uses, fewer than the floor of 3"]
    );

    let failure = judge(&lines).unwrap_err();
    assert!(failure.contains(&lines[0]), "{failure}");
}

#[test]
fn an_entry_row_without_the_check_is_reported_and_the_other_classes_hold_their_rules() {
    let without = "fn write(h: &Path) { let d = home_root::path(h); }\n";
    let with = "fn write(h: &Path) { home_write::check(h)?; let d = home_root::path(h); }\n";
    let older = "fn write(h: &Path) { let d = home_root::path(h); let b = backup_root(h); }\n";
    let wrong_module = "fn write(h: &Path) { other::check(h)?; let d = home_root::path(h); }\n";
    let row = |class, note| [("src/demo.rs", "write", 1, class, note)];
    for class in [Class::Entry, Class::BestEffort] {
        let rows = row(class, "pending");
        let lines = compare(&planted("src/demo.rs", without), &rows, 1);
        assert_eq!(
            lines,
            ["src/demo.rs fn write: no call of the write check"],
            "{class:?}"
        );
        let lines = compare(&planted("src/demo.rs", wrong_module), &rows, 1);
        assert_eq!(lines.len(), 1, "{class:?}: {lines:?}");
        for good in [with, older] {
            let lines = compare(&planted("src/demo.rs", good), &rows, 1);
            assert!(lines.is_empty(), "{class:?}: {lines:?}");
        }
        // The check of a store switched into HOME, and the two helpers that only make it.
        for call in [
            "home_write::check_store(&d, \"receipts\")",
            "apply::check_switched_receipts(h)",
            "outbox::check_switched(h)",
        ] {
            let good = format!("fn write(h: &Path) {{ let d = home_root::path(h); {call}?; }}\n");
            let lines = compare(&planted("src/demo.rs", &good), &rows, 1);
            assert!(lines.is_empty(), "{class:?} {call}: {lines:?}");
        }
        let other = "fn write(h: &Path) { let d = home_root::path(h); other::check_store(&d)?; }\n";
        let lines = compare(&planted("src/demo.rs", other), &rows, 1);
        assert_eq!(lines.len(), 1, "{class:?}: {lines:?}");
    }

    // An entry row that holds no root use of its own is held to the check all the same.
    let zero = [("src/demo.rs", "write", 0, Class::Entry, "pending")];
    let no_root = "fn write(h: &Path) { helper(h); }\n";
    let lines = compare(&planted("src/demo.rs", no_root), &zero, 0);
    assert_eq!(lines, ["src/demo.rs fn write: no call of the write check"]);
    let gated = "fn write(h: &Path) { home_write::check(h)?; helper(h); }\n";
    assert!(compare(&planted("src/demo.rs", gated), &zero, 0).is_empty());

    let under = [("src/demo.rs", "write", 1, Class::Under, "src/other.rs::run")];
    let lines = compare(&planted("src/demo.rs", without), &under, 1);
    assert_eq!(
        lines,
        ["src/demo.rs fn write: under `src/other.rs::run`, which is no entry row"]
    );
    let both = [
        ("src/demo.rs", "write", 1, Class::Under, "src/other.rs::run"),
        ("src/other.rs", "run", 1, Class::Entry, "pending"),
    ];
    let files = vec![
        ("src/demo.rs".to_string(), without.to_string()),
        (
            "src/other.rs".to_string(),
            "fn run(h: &Path) { home_write::check(h)?; home_workdir::root(h); }\n".to_string(),
        ),
    ];
    let lines = compare(&files, &both, 2);
    assert!(lines.is_empty(), "{lines:?}");

    for class in [Class::Read, Class::WayOut, Class::Resolver] {
        let lines = compare(&planted("src/demo.rs", without), &row(class, ""), 1);
        assert_eq!(
            lines,
            ["src/demo.rs fn write: no reason given"],
            "{class:?}"
        );
        let lines = compare(&planted("src/demo.rs", without), &row(class, "why"), 1);
        assert!(lines.is_empty(), "{class:?}: {lines:?}");
    }

    let lines = compare(
        &planted("src/demo.rs", without),
        &row(Class::Unknown, ""),
        1,
    );
    assert_eq!(lines, ["src/demo.rs fn write: not read yet"]);
}

/// The state folder name spelled in a string and joined onto a value whose name holds `home`
/// is a resolving use, alone or with a path below it. Another folder name that only starts the
/// same, a receiver without `home`, a string outside a join and a test module are not.
#[test]
fn a_state_folder_literal_joined_onto_a_home_is_a_root_use() {
    let state = moai_cli::state_root::MOAI_DIR;
    let source = format!(
        r#"
fn exact(home: &Path) {{ home.join("{state}").join("file"); }}
fn below(canonical_home: &Path) {{ canonical_home.join("{state}/projects"); }}
fn chain(user_home: &Path) {{
    user_home
        .join(
            "{state}",
        );
}}
fn other_name(home: &Path) {{ home.join("{state}-backup"); home.join("x{state}"); }}
fn project(root: &Path) {{ root.join("{state}"); }}
fn text_only(home: &Path) {{ let shown = "{state}"; home.join("x"); }}
#[cfg(test)]
mod tests {{
    fn fixture(home: &Path) {{ home.join("{state}"); }}
}}
"#
    );
    let lines = compare(&planted("src/demo.rs", &source), &[], 0);
    assert_eq!(
        lines,
        [
            "unlisted HOME root use in src/demo.rs fn below",
            "unlisted HOME root use in src/demo.rs fn chain",
            "unlisted HOME root use in src/demo.rs fn exact",
        ]
    );
}

/// A planted difference: one use the empty rows do not hold.
fn one_difference() -> Vec<String> {
    let source = "fn added(h: &Path) { home_root::path(h); }\n";
    compare(&planted("src/demo.rs", source), &[], 0)
}

#[test]
fn enforce_mode_fails_on_a_difference() {
    let mut lines = one_difference();
    assert_eq!(lines.len(), 1, "{lines:?}");
    lines.push("a second line".to_string());
    let failure = judge(&lines).unwrap_err();
    assert_eq!(failure.lines().collect::<Vec<_>>(), lines, "{failure}");
    assert_eq!(judge(&[]), Ok(()));
}

/// The rows of the checked-in sources. A new resolving use gets a row after its function has
/// been read; an `Entry` note names its runtime check in `tests/home_write_cli.rs` as
/// `cli: <command>`, or says why there is none as `no_runtime: <reason>`.
const ROWS: &[Row] = &[
    ("src/agent_install.rs", "apply_with_choices", 0, Class::Entry, "cli: agents-home-apply"),
    ("src/agent_install.rs", "read_state", 1, Class::Read, "reads the agent state record; writes nothing"),
    ("src/agent_install.rs", "revert_in", 0, Class::Entry, "cli: agents-home-revert"),
    ("src/agent_install.rs", "state_root", 1, Class::Resolver, "returns the agents state root"),
    ("src/agents.rs", "agents_apply_amended_for", 0, Class::Entry, "cli: agents-apply"),
    ("src/apply.rs", "check_switched_receipts", 0, Class::Entry, "cli: project-apply"),
    ("src/apply.rs", "receipts_dir", 1, Class::Resolver, "returns the project receipts folder through the layout"),
    ("src/bin_names.rs", "versions_dir_of", 1, Class::Read, "answers whether a bin folder is a version folder of the state folder; reads only"),
    ("src/build_number.rs", "next_at", 0, Class::Entry, "cli: build-number next"),
    ("src/build_number.rs", "place", 1, Class::Read, "names the record place and writes nothing; `next_at` checks before it and `show` only reads"),
    ("src/card/command.rs", "export", 1, Class::Read, "resolves the state folder only to refuse an output file inside it"),
    ("src/card/finish.rs", "report_path", 1, Class::Read, "resolves the report file a finished card names; writes nothing"),
    ("src/claim.rs", "journal_root_in", 1, Class::Resolver, "returns the claim journal folder"),
    ("src/claim.rs", "open", 0, Class::Entry, "cli: claim-release"),
    ("src/edit_diagnostics.rs", "lock_dir", 1, Class::BestEffort, "the edit lock must not fail the host call"),
    ("src/forge/outbox.rs", "check_switched", 0, Class::Entry, "cli: forge-report"),
    ("src/forge/outbox.rs", "outbox_dir", 1, Class::Entry, "cli: forge-report"),
    ("src/forge/report.rs", "publish_with", 0, Class::Entry, "cli: forge-report"),
    ("src/gate_schedule.rs", "apply", 0, Class::Entry, "cli: gate-schedule-apply"),
    ("src/gate_schedule.rs", "plan", 1, Class::Read, "schedule preview; writes nothing"),
    ("src/gate_schedule.rs", "schedule_dir", 1, Class::Resolver, "returns the schedule folder"),
    ("src/github_templates.rs", "github_apply", 0, Class::Entry, "cli: github-apply"),
    ("src/go_settings_clean.rs", "launcher_path", 1, Class::Resolver, "returns the launcher path"),
    ("src/go_settings_clean.rs", "launcher_shown", 2, Class::Read, "writes the launcher path as text; writes nothing"),
    ("src/home_install.rs", "registration_blocked", 1, Class::Read, "answers whether the ledger may register; writes nothing"),
    ("src/home_layout.rs", "root_in", 1, Class::Resolver, "pure layout root of a HOME"),
    ("src/home_retire.rs", "apply_checked", 1, Class::WayOut, "go clean-up apply: renames Go items out of the state folder into a dated folder beside HOME, so it writes outside as well as inside; stops itself on interrupted and refuse"),
    ("src/home_retire.rs", "plan", 1, Class::Read, "go clean-up preview; writes nothing"),
    ("src/home_retire.rs", "revert", 1, Class::WayOut, "go clean-up revert: renames the items back; same stops"),
    ("src/home_root.rs", "adopt_new", 2, Class::Resolver, "defines the HOME resolver; creates the folder only for a new HOME and checks that itself"),
    ("src/home_root.rs", "backup_root", 1, Class::Resolver, "older refusal of the four generations; its text stays"),
    ("src/home_root.rs", "is_new_home", 1, Class::Resolver, "defines the HOME resolver; reads only"),
    ("src/home_root.rs", "path", 3, Class::Resolver, "defines the HOME resolver; reads only"),
    ("src/home_routing.rs", "apply_with", 0, Class::Entry, "cli: home-routing-apply"),
    ("src/home_routing.rs", "new_receipt_dir", 1, Class::Resolver, "makes the receipt folder for the apply entries"),
    ("src/home_routing.rs", "read_state", 1, Class::Read, "reads the earlier block's state record; writes nothing"),
    ("src/home_routing.rs", "revert_in", 1, Class::Entry, "cli: home-routing-revert"),
    ("src/home_routing.rs", "state_root", 1, Class::Resolver, "returns the routing state root"),
    ("src/home_routing/rules.rs", "read_rules_state", 1, Class::Read, "reads the routing state of a config folder; writes nothing"),
    ("src/home_state_retire.rs", "apply", 1, Class::Entry, "cli: home-archive-apply"),
    ("src/home_state_retire.rs", "earlier", 1, Class::Resolver, "names a folder of the earlier state folder"),
    ("src/home_state_retire.rs", "names", 1, Class::Resolver, "returns the state folder names the archive looks at"),
    ("src/home_state_retire.rs", "plan", 1, Class::Read, "archive preview; writes nothing"),
    ("src/home_state_retire.rs", "revert", 2, Class::Entry, "cli: home-archive-revert"),
    ("src/home_state.rs", "apply", 1, Class::WayOut, "moves the Go state folder aside and makes a new one; checks the generation itself (go only)"),
    ("src/home_state.rs", "plan", 1, Class::Read, "home-state preview; writes nothing"),
    ("src/home_state.rs", "plan_selective", 1, Class::Read, "home-state preview; writes nothing"),
    ("src/home_state.rs", "revert", 1, Class::WayOut, "puts the Go folder back; checks the generation itself (rust only)"),
    ("src/home_style.rs", "apply_for", 0, Class::Entry, "cli: home-style-apply"),
    ("src/home_style.rs", "new_receipt_dir", 1, Class::Resolver, "makes the receipt folder for the apply entries"),
    ("src/home_style.rs", "read_state", 1, Class::Read, "reads the style state record; writes nothing"),
    ("src/home_style.rs", "revert_in", 1, Class::Entry, "cli: home-style-revert"),
    ("src/home_style.rs", "state_root", 1, Class::Resolver, "returns the style state root"),
    ("src/home_write.rs", "under_state_folder", 1, Class::Read, "answers whether a path lies in a state folder of HOME; reads only"),
    ("src/hook_config.rs", "load_in", 1, Class::Read, "loads the hook configuration; writes nothing"),
    ("src/hooks.rs", "append_receipt_line_in", 0, Class::BestEffort, "hook receipts must not fail the host call; a refused HOME is skipped"),
    ("src/hooks.rs", "home_area_dir", 2, Class::Read, "names the HOME receipt folder and creates nothing; its writer passes a HOME only when the check passes"),
    ("src/hooks.rs", "project_root", 3, Class::Read, "refuses a project inside a config or state folder of HOME; reads only"),
    ("src/hygiene.rs", "apply", 0, Class::Entry, "cli: hygiene-apply"),
    ("src/hygiene.rs", "holding_root", 1, Class::Resolver, "returns the holding folder; hygiene apply writes there and has the check"),
    ("src/identity.rs", "identity_in_from", 1, Class::Read, "answers whether the project folder has a usable git identity and asks git; writes nothing"),
    ("src/recovery.rs", "prior_candidate", 1, Class::Read, "finds an earlier installation's receipt for the restore plan; reads only"),
    ("src/install.rs", "inspect", 2, Class::Read, "install-inspect; writes nothing"),
    ("src/install.rs", "installations_dir", 1, Class::Resolver, "returns the installations folder"),
    ("src/install.rs", "read_receipts", 1, Class::Read, "reads receipts"),
    ("src/key_vault.rs", "state_dir", 1, Class::Resolver, "returns the vault root; the key commands get their check at the command"),
    ("src/language.rs", "home_conversation", 1, Class::Read, "reads the recorded conversation language; writes nothing"),
    ("src/language.rs", "set_home_mode", 1, Class::Entry, "cli: language-set"),
    ("src/layout.rs", "apply_cli", 0, Class::Entry, "cli: layout-apply"),
    ("src/ledger/folders.rs", "components", 2, Class::Resolver, "names the ledger folder chain for the folder walks"),
    ("src/ledger/folders.rs", "modes", 1, Class::Read, "reads the permission modes of the ledger folders; writes nothing"),
    ("src/ledger/location.rs", "project_dir", 1, Class::Resolver, "returns the ledger folder; the ledger writers check the generation themselves"),
    ("src/ledger/open.rs", "open_write", 0, Class::Entry, "cli: card add"),
    ("src/ledger/open.rs", "register_with_report", 0, Class::Entry, "cli: ledger-register-apply"),
    ("src/ledger/recover.rs", "lock_recovery", 0, Class::Entry, "cli: ledger-recover-apply"),
    ("src/lane_env.rs", "build_folder", 1, Class::Resolver, "names a lane's build folder; nothing calls it"),
    ("src/optimize.rs", "agent_build_rows", 1, Class::Read, "lists the agent build folders for the optimize preview; writes nothing"),
    ("src/optimize.rs", "plan", 1, Class::Read, "optimize preview; writes nothing"),
    ("src/profile.rs", "apply_in", 0, Class::Entry, "cli: project-apply"),
    ("src/project_ci_plan.rs", "ci_apply", 0, Class::Entry, "cli: project-ci-apply"),
    ("src/project_home.rs", "resolve", 1, Class::Resolver, "returns the project folder in HOME"),
    ("src/recovery.rs", "known_backup_dir", 2, Class::Read, "answers whether a recorded backup folder is one of HOME's backup folders; reads only"),
    ("src/recovery.rs", "known_good", 1, Class::Read, "reads a known-good copy for the recovery; writes nothing"),
    ("src/recovery.rs", "recovery_apply", 0, Class::Entry, "cli: recovery-apply"),
    ("src/reports_move.rs", "apply", 0, Class::Entry, "cli: reports-move-apply"),
    ("src/reports_move.rs", "plan", 3, Class::Read, "reports move preview; writes nothing"),
    ("src/session.rs", "user_launcher", 1, Class::Read, "reads the user's launcher configuration; writes nothing"),
    ("src/session/machine_names.rs", "claim", 0, Class::Entry, "cli: cc -l"),
    ("src/session/machine_names.rs", "folder", 1, Class::Resolver, "returns the session names folder"),
    ("src/star_ask.rs", "dismissal_file", 1, Class::Resolver, "returns the marker path"),
    ("src/star_ask.rs", "file", 1, Class::Resolver, "returns a state file path"),
    ("src/star_ask.rs", "store", 1, Class::Entry, "no_runtime: no product caller"),
    ("src/star_ask.rs", "write_state_marker", 2, Class::Entry, "cli: star-ask --dismiss"),
    ("src/statusline/state.rs", "home_state", 1, Class::Read, "names the state folder the status line reads the last model from; reads only"),
    ("src/tidy/apply.rs", "apply_with", 0, Class::Entry, "cli: tidy-apply"),
    ("src/tidy/mod.rs", "open_moai", 1, Class::Resolver, "opens the state folder without following a link and writes nothing; the tidy writers check"),
    ("src/tidy/mod.rs", "scan", 1, Class::Read, "lists the state folder for the tidy preview; reads only"),
    ("src/tidy/restore.rs", "restore", 0, Class::Entry, "cli: tidy-restore"),
    ("src/update_cleanup.rs", "apply", 0, Class::Entry, "cli: cleanup-apply"),
    ("src/update_cleanup.rs", "archive_base", 1, Class::Resolver, "returns the clean-up archive folder; the clean-up commands get the check"),
    ("src/update_cleanup.rs", "go_manifest", 1, Class::Read, "reads the Go asset list; writes nothing"),
    ("src/update_cleanup.rs", "in_use", 1, Class::Read, "asks whether a session holds the state folder; writes nothing"),
    ("src/update_cleanup.rs", "load_receipt", 1, Class::Read, "reads a clean-up receipt; writes nothing"),
    ("src/update_cleanup.rs", "moai_items", 1, Class::Read, "lists the state folder for the clean-up plan; reads only"),
    ("src/update_cleanup.rs", "plan_json", 1, Class::Read, "writes the clean-up plan as JSON; writes no file"),
    ("src/update_cleanup.rs", "revert", 0, Class::Entry, "cli: cleanup-revert"),
    ("src/update_keys.rs", "other_sources", 1, Class::Read, "lists the other key files in the state folder; reads only"),
    // The pick check.
    ("src/update_tidy.rs", "check_on", 0, Class::Entry, "cli: update --confirm-tidy"),
    // Restores the model settings and receipts under HOME.
    ("src/update_models.rs", "revert", 1, Class::Entry, "cli: models-revert"),
    ("src/update_models.rs", "settings_path", 1, Class::Resolver, "returns the settings path"),
    // Also the apply of `update --confirm`: the check comes before the plan is recomputed.
    ("src/update.rs", "apply_update_in", 0, Class::Entry, "cli: update-apply"),
    // The check comes before the layer is verified, so a clean-up token beside the digest stops too.
    ("src/update.rs", "update_command_core", 0, Class::Entry, "cli: update --confirm"),
    ("src/update.rs", "cross_filesystem", 1, Class::Read, "compares the device of the state folder with another folder; reads only"),
    ("src/update.rs", "execution_link_version", 1, Class::Read, "reads the execution link to find the installed version; reads only"),
    ("src/update.rs", "host_receipt_path", 1, Class::Resolver, "returns the host receipt path, creating its folder only when asked by the apply"),
    ("src/update.rs", "known_good_copies", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update.rs", "refuse_backup_roots", 1, Class::Read, "refuses a link on the way to the backup and state folders; reads only"),
    ("src/update.rs", "resolve_host_receipt", 1, Class::Resolver, "finds the host receipt; reads only"),
    ("src/update/extra_skill.rs", "known_good_copies", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update/extra_skill.rs", "receipt_path", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update/extra_skill.rs", "resolve_receipt", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update/run_receipt.rs", "write_record", 1, Class::Under, "src/update.rs::apply_update_in"),
    // Replaces the name-switch script, and puts the saved one back.
    ("src/update/switch.rs", "apply_for", 0, Class::Entry, "cli: update --confirm-switch"),
    ("src/update/switch.rs", "revert", 0, Class::Entry, "cli: update --revert-switch"),
    ("src/update/switch.rs", "link_dir", 1, Class::Resolver, "returns the link folder; reads"),
    ("src/update/switch.rs", "target_of", 1, Class::Read, "computes the link target of the name switch from the state folder; reads only"),
    // Makes the previewed moai hard link.
    ("src/ops/bin_names_apply.rs", "run", 0, Class::Entry, "cli: bin-names-apply"),
    ("src/ops/key_import_apply.rs", "run", 0, Class::Entry, "cli: key-import-apply"),
    ("src/ops/key_remove.rs", "run", 0, Class::Entry, "cli: key-remove"),
    ("src/ops/key_set.rs", "run", 0, Class::Entry, "cli: key-set"),
    ("src/ops/keys_revert.rs", "run", 0, Class::Entry, "cli: keys-revert"),
    // The model step of `moai update`: a refused HOME gets no question and no write.
    ("src/update_models.rs", "stage_with_from", 0, Class::Entry, "cli: models stage"),
    // The exception rows of `bundle add` and `bundle remove` (D-32): they write the record
    // through these paths without the check until C-630 adds it.
    ("src/user_assets.rs", "guard_path", 1, Class::Resolver, "returns the lock guard path; bundle add and remove write there without the check (D-32 exception, C-630)"),
    ("src/user_assets.rs", "journal_path", 1, Class::Resolver, "returns the bundle journal path; bundle add and remove write there without the check (D-32 exception, C-630)"),
    ("src/user_assets.rs", "lock_path", 1, Class::Resolver, "returns the bundle lock path; bundle add and remove write there without the check (D-32 exception, C-630)"),
    ("src/user_assets.rs", "manifest_path", 1, Class::Resolver, "returns the bundle record path; bundle add and remove write there without the check (D-32 exception, C-630)"),
    ("src/worktree_gc.rs", "check_homes_touched", 0, Class::Entry, "cli: worktree-gc-apply"),
    ("src/worktree_gc.rs", "work_roots", 1, Class::Resolver, "returns the folders worktrees are looked for in"),
    ("src/worktree_move.rs", "check_home_touched", 0, Class::Entry, "cli: worktree-move-apply"),
    ("src/worktree_move.rs", "plan", 1, Class::Read, "worktree move preview; writes nothing"),
    ("src/worktree_move.rs", "refuse_linked_move_root", 1, Class::Read, "refuses a linked destination below the state folder; reads only"),
];
