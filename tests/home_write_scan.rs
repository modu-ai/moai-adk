//! The places under `src/` that resolve a HOME state folder, and what each of them does about
//! the one write check (`home_write::check`), are listed below. The run of the checked-in sources
//! fails with every difference, one line each: those of the earlier rules (enforce, switched on by
//! decision D-13 of SPEC-20261127-home-write-check) and those of the three newer rules of
//! SPEC-20261130-home-scan-shapes (enforce, `NEW_RULES_ENFORCED` is on by its decision D-9). With
//! that switch off the newer lines would be printed and counted without failing the run (observe).
//! The later rules, those of SPEC-20261201-home-scan-misses, have their own switch,
//! `LATER_RULES_ENFORCED`, which is off: their lines are printed and counted without failing the
//! run. None of them has a detector yet, so there are no such lines. The run of the checked-in
//! sources reads both switches in `repository_run`. It prints the two counts of observed lines;
//! nextest shows them with `--success-output immediate`.
//!
//! A row names one function and how many resolving uses it holds. `Entry` and `BestEffort` rows
//! must call the check (or one of the older refusals, or the check of a switched store) in the
//! function body; `Under` rows name the entry row whose call covers them; `Read`, `WayOut` and
//! `Resolver` rows say why they pass without it; an `Unknown` row marks a function nobody has
//! read yet and is itself a difference. `Exception` is only for the functions in
//! `BUNDLE_WRITERS`.
//!
//! The detector reads source text. A resolving use is a module-qualified call of a function in
//! `ROOT_CALLS`, or a join of the state folder, as a constant or a string, onto a value whose
//! name holds `home`. Comments, `#[cfg(test)]` modules that start in the first column and every
//! other string are skipped.
//!
//! The newer rules:
//!
//! - Resolver calls: every use of a function in `RESOLVER_CALLS`, a call or the function passed on
//!   as a value, needs a line in the resolver call table (`CALL_ROWS`), which holds the class
//!   rules of the rows. A use is spelled by a module path, by `Self` or `super`, or by the bare
//!   name in the defining file and in a file that imports it. A call that `ROOT_CALLS` counts is
//!   not counted again.
//! - Read bodies: a function classed `Read` in either table may not name a standard-library
//!   write: a function of `FS_WRITES` after `fs::`, `File::create`, `File::create_new`,
//!   `DirBuilder::`, or an `OpenOptions` builder asked to write.
//! - Call results: a state folder joined onto the result of a call whose callee path or arguments
//!   name a HOME is a resolving use and needs a row, whose count holds it. With the switch off no
//!   row would count it: each join would be a printed line and the earlier lines would be computed
//!   from the earlier uses alone, so a use swapped for a join would still fail.
//!
//! Not seen:
//!
//! - a caller of a function that only hands on a path a listed resolver returned;
//! - a function brought in under another name or by a glob import, a listed function spelled
//!   through a type name other than `Self`, and a listed function passed on by its bare name in a
//!   function that also binds that name (the text does not say which of the two a later use is);
//! - a listed function passed on by its bare name anywhere but after `(`, `,`, `=`, `[`, `&`, `:`,
//!   `{`, `;`, `}` or `=>` and before `)`, `,`, `;`, `]` or `}`: `return lock_path`, `lock_path as
//!   F` and a closure whose whole body is the name, because a word or a `|` beside a name mostly
//!   means a local value or a pattern;
//! - a function of `ROOT_CALLS` that is not on the resolver call list, called by its bare name;
//! - in a `Read` function, a write through a helper function or a `cap_std` `Dir` method, a
//!   standard-library write imported as a bare name, a process it starts, and an `OpenOptions`
//!   builder that it did not make itself with `let` or in one chain;
//! - a join onto a value whose name has no `home` in it, a join of another constant that holds the
//!   state folder name, and a join at the end of a longer chain (`Path::new(home).as_ref()`).
//!
//! Rows and lines are matched by file and function name, so functions of one name in one file
//! share them. A bare call is counted even where a local closure has a listed name, and so is a
//! listed name that a closure parameter takes out of a struct pattern.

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
    /// Writes without the check by a recorded decision; only for `BUNDLE_WRITERS`.
    Exception,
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

/// The resolver call list: the defining file and the name of each function whose callers the
/// resolver call table holds. It is a constant of its own (D-2 of
/// SPEC-20261130-home-scan-shapes): a call is counted whatever either table holds.
const RESOLVER_CALLS: [(&str, &str); 35] = [
    ("src/agent_install.rs", "state_root"),
    ("src/apply.rs", "receipts_dir"),
    ("src/claim.rs", "journal_root_in"),
    ("src/gate_schedule.rs", "schedule_dir"),
    ("src/go_settings_clean.rs", "launcher_path"),
    ("src/home_layout.rs", "root_in"),
    ("src/home_root.rs", "adopt_new"),
    ("src/home_root.rs", "path"),
    ("src/home_routing.rs", "new_receipt_dir"),
    ("src/home_routing.rs", "state_root"),
    ("src/home_state_retire.rs", "earlier"),
    ("src/home_state_retire.rs", "names"),
    ("src/home_style.rs", "new_receipt_dir"),
    ("src/home_style.rs", "state_root"),
    ("src/hygiene.rs", "holding_root"),
    ("src/install.rs", "installations_dir"),
    ("src/key_vault.rs", "state_dir"),
    ("src/ledger/folders.rs", "components"),
    ("src/ledger/location.rs", "project_dir"),
    ("src/lane_env.rs", "build_folder"),
    ("src/project_home.rs", "resolve"),
    ("src/session/machine_names.rs", "folder"),
    ("src/star_ask.rs", "dismissal_file"),
    ("src/star_ask.rs", "file"),
    ("src/tidy/mod.rs", "open_moai"),
    ("src/update_cleanup.rs", "archive_base"),
    ("src/update_models.rs", "settings_path"),
    ("src/update.rs", "host_receipt_path"),
    ("src/update.rs", "resolve_host_receipt"),
    ("src/update/switch.rs", "link_dir"),
    ("src/user_assets.rs", "guard_path"),
    ("src/user_assets.rs", "journal_path"),
    ("src/user_assets.rs", "lock_path"),
    ("src/user_assets.rs", "manifest_path"),
    ("src/worktree_gc.rs", "work_roots"),
];

/// The bundle writers that may be classed `Exception`: `bundle add` and `bundle remove` write
/// through them without the check (D-32 of SPEC-20261127-home-write-check, D-3 of
/// SPEC-20261130-home-scan-shapes).
const BUNDLE_WRITERS: [(&str, &str); 4] = [
    ("src/user_assets.rs", "save_manifest"),
    ("src/user_assets.rs", "acquire_user_lock"),
    ("src/user_assets.rs", "clear_journal"),
    ("src/user_assets.rs", "write_journal"),
];

/// The functions of `std::fs` that write; a `Read` function may not name one.
const FS_WRITES: [&str; 11] = [
    "write",
    "create_dir",
    "create_dir_all",
    "remove_file",
    "remove_dir",
    "remove_dir_all",
    "rename",
    "copy",
    "hard_link",
    "set_permissions",
    "symlink",
];

/// The `OpenOptions` methods that ask for a write.
const OPEN_WRITES: [&str; 5] = ["write", "append", "create", "create_new", "truncate"];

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
/// the bare imports of a resolving function, the calls of the resolver call list by function, the
/// standard-library writes with the function that holds each, and the state folder joins on a
/// call result that names a HOME.
#[derive(Default)]
struct Found {
    uses: BTreeMap<Key, usize>,
    gated: BTreeSet<Key>,
    bare: Vec<String>,
    calls: BTreeMap<Key, usize>,
    writes: Vec<(Key, String)>,
    joins: BTreeMap<Key, usize>,
}

/// Where a token of product code stands: the function that holds it (for a signature, the
/// function it declares), the inline modules around it, and whether it is part of a signature or
/// of a `use`.
struct At {
    function: String,
    modules: Vec<String>,
    signature: bool,
    in_use: bool,
}

/// The module path of a source file: `src/a/b.rs` and `src/a/b/mod.rs` are `a`, `b`.
fn module_of(file: &str) -> Vec<&str> {
    let mut path: Vec<&str> = file
        .trim_start_matches("src/")
        .trim_end_matches(".rs")
        .split('/')
        .collect();
    if matches!(path.last(), Some(&("mod" | "lib" | "main"))) {
        path.pop();
    }
    path
}

/// Whether the module path `segments`, written inside the module `here`, names the module of the
/// file `definer`: from `super` or `self`, from the crate root, or by the end of its path.
fn names_module<'a>(segments: &[&'a str], here: &[&'a str], definer: &'a str) -> bool {
    let target = module_of(definer);
    match segments.first() {
        None => false,
        Some(&("super" | "self")) => {
            let mut base = here.to_vec();
            for segment in segments {
                match *segment {
                    "self" => {}
                    "super" => {
                        base.pop();
                    }
                    other => base.push(other),
                }
            }
            base == target
        }
        Some(&("crate" | "moai_cli")) => segments[1..] == target[..],
        Some(_) => target.ends_with(segments),
    }
}

/// Reads the `use` tree that starts at token `i` below `prefix` into `out`, one path for each
/// name it brings in, and answers the token after the tree. Renamed names and globs are left out.
fn use_paths<'a>(
    list: &'a [(Token, bool)],
    mut i: usize,
    prefix: &[&'a str],
    out: &mut Vec<Vec<&'a str>>,
) -> usize {
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    let mut path = prefix.to_vec();
    while mark(i, ':') {
        i += 1;
    }
    while let Some((Token::Word(w), _)) = list.get(i) {
        if w == "as" {
            return i + 2;
        }
        path.push(w);
        i += 1;
        if !(mark(i, ':') && mark(i + 1, ':')) {
            break;
        }
        i += 2;
    }
    if mark(i, '{') {
        i += 1;
        while i < list.len() && !mark(i, '}') {
            let next = use_paths(list, i, &path, out);
            if next == i && !mark(i, ',') {
                break;
            }
            i = if mark(next, ',') { next + 1 } else { next };
        }
        i + 1
    } else if mark(i, '*') {
        i + 1
    } else if matches!(list.get(i), Some((Token::Word(w), _)) if w == "as") {
        i + 2
    } else {
        out.push(path);
        i
    }
}

/// The names each function binds itself, as (function, name): its parameters and the words of its
/// `let`, `for`, closure and `match` arm patterns.
fn bound_names<'a>(
    list: &'a [(Token, bool)],
    at: &'a [Option<At>],
) -> BTreeSet<(&'a str, &'a str)> {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    let any = |i: usize, marks: &str| matches!(list.get(i), Some((Token::Mark(m), _)) if marks.contains(*m));
    let mut out = BTreeSet::new();
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        let mut bind = |j: usize| {
            if !word(j).is_empty() {
                out.insert((place.function.as_str(), word(j)));
            }
        };
        if place.signature && mark(i + 1, ':') && !mark(i + 2, ':') {
            bind(i);
        }
        // A `let` pattern ends at its `=`, a `for` pattern at `in`.
        if matches!(word(i), "let" | "for") {
            let mut depth = 0i32;
            for j in i + 1..list.len() {
                if any(j, "([") {
                    depth += 1;
                } else if any(j, ")]") {
                    depth -= 1;
                }
                let end = if word(i) == "let" {
                    depth == 0 && any(j, "=;")
                } else {
                    word(j) == "in" || any(j, "{;")
                };
                if end {
                    break;
                }
                bind(j);
            }
        }
        // The parameters of a closure.
        if mark(i, '|') && i >= 1 && (any(i - 1, "(,={;>") || word(i - 1) == "move") {
            for j in i + 1..list.len() {
                if any(j, "|{;") {
                    break;
                }
                bind(j);
            }
        }
        // The pattern of a `match` arm, read back from its `=>`.
        if mark(i, '=') && mark(i + 1, '>') {
            let mut depth = 0i32;
            for j in (0..i).rev() {
                if any(j, ")]}") {
                    // The block of the arm before ends the pattern.
                    if depth == 0 && mark(j, '}') && j + 1 < i {
                        break;
                    }
                    depth += 1;
                } else if any(j, "([{") {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                } else if depth == 0 && mark(j, ',') {
                    break;
                }
                bind(j);
            }
        }
    }
    out
}

/// Counts the uses of the functions of `RESOLVER_CALLS` in one file: a call, or the function
/// passed on as a value, by a module path, by `Self` or `super`, or by the bare name in the
/// defining file and in a file that imports it. A call the earlier rule counts is left to it.
fn resolver_calls(file: &str, list: &[(Token, bool)], at: &[Option<At>], found: &mut Found) {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    let any = |i: usize, marks: &str| matches!(list.get(i), Some((Token::Mark(m), _)) if marks.contains(*m));
    let here = |place: &At| -> Vec<String> {
        let outer = module_of(file).into_iter().map(str::to_string);
        outer.chain(place.modules.iter().cloned()).collect()
    };
    let mut imported: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        if word(i) != "use" {
            continue;
        }
        let mut paths = Vec::new();
        use_paths(list, i + 1, &[], &mut paths);
        let inside = here(place);
        let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
        for path in paths {
            let Some((last, module)) = path.split_last() else {
                continue;
            };
            for (definer, name) in RESOLVER_CALLS {
                if name == *last && names_module(module, &inside, definer) {
                    imported.insert((definer, name));
                }
            }
        }
    }
    let bound = bound_names(list, at);
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        let used = word(i);
        let listed = move || RESOLVER_CALLS.iter().filter(move |(_, name)| *name == used);
        // A name followed by `::` is a module or a type on the way to another name.
        if place.in_use || listed().next().is_none() || (mark(i + 1, ':') && mark(i + 2, ':')) {
            continue;
        }
        let call = mark(i + 1, '(');
        let mut segments: Vec<&str> = Vec::new();
        let mut j = i;
        while j >= 3 && mark(j - 1, ':') && mark(j - 2, ':') && !word(j - 3).is_empty() {
            segments.insert(0, word(j - 3));
            j -= 3;
        }
        let counted = if segments.is_empty() {
            // `.name` is a method or a field (`..name` is not), `>::name` an item of a type.
            let method = i >= 1 && mark(i - 1, '.') && !(i >= 2 && mark(i - 2, '.'));
            let of_a_type = i >= 2 && mark(i - 1, ':') && mark(i - 2, ':');
            // The tokens a value stands between: an argument, an item, the right side of `=`, a
            // struct field, the value of a block or of a `match` arm.
            let arm = i >= 2 && mark(i - 1, '>') && mark(i - 2, '=');
            let passed = !place.signature
                && i >= 1
                && (any(i - 1, "(,=[&:{;}") || arm)
                && any(i + 1, "),;]}")
                && !bound.contains(&(place.function.as_str(), used));
            !method
                && !of_a_type
                && (call || passed)
                && listed().any(|key| key.0 == file || imported.contains(key))
        } else if segments == ["Self"] {
            listed().any(|(definer, _)| *definer == file)
        } else {
            let inside = here(place);
            let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
            let earlier = call
                && ROOT_CALLS
                    .iter()
                    .any(|(module, name)| *name == used && segments.last() == Some(module));
            !earlier && listed().any(|(definer, _)| names_module(&segments, &inside, definer))
        };
        if counted {
            let key = (file.to_string(), place.function.clone());
            *found.calls.entry(key).or_insert(0) += 1;
        }
    }
}

/// Whether the token at `end`, `?` marks aside, closes a call whose callee path or arguments name
/// a HOME: a word that holds `home`, or the string `HOME` in the arguments.
fn closes_a_home_call(list: &[(Token, bool)], mut end: usize) -> bool {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    let home = |i: usize| word(i).to_lowercase().contains("home");
    while end > 0 && mark(end, '?') {
        end -= 1;
    }
    if !mark(end, ')') {
        return false;
    }
    let mut depth = 0i32;
    let mut open = end;
    let mut named = false;
    loop {
        if mark(open, ')') {
            depth += 1;
        } else if mark(open, '(') {
            depth -= 1;
            if depth == 0 {
                break;
            }
        } else {
            named |= home(open) || matches!(&list[open].0, Token::Text(t) if t == "HOME");
        }
        if open == 0 {
            return false;
        }
        open -= 1;
    }
    // A group with no name before it is no call.
    if open == 0 || word(open - 1).is_empty() {
        return false;
    }
    let mut callee = open - 1;
    named |= home(callee);
    while callee >= 3 && mark(callee - 1, ':') && mark(callee - 2, ':') {
        callee -= 3;
        named |= home(callee);
    }
    named
}

/// Records the standard-library writes of one file, each with the function that holds it: the
/// write list of SPEC-20261130-home-scan-shapes. An `OpenOptions` builder is one write when a
/// method of `OPEN_WRITES` on it, in its own chain or on the variable that holds it, has an
/// argument other than `false`.
fn standard_writes(file: &str, list: &[(Token, bool)], at: &[Option<At>], found: &mut Found) {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    // The token after the `)` that closes the `(` at `open`.
    let after_group = |open: usize| {
        let mut depth = 0i32;
        let mut j = open;
        while j < list.len() {
            if mark(j, '(') {
                depth += 1;
            } else if mark(j, ')') {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            j += 1;
        }
        j + 1
    };
    // The variables that hold a builder, as (function, name).
    let mut builders: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        let name = word(i);
        if place.in_use || name.is_empty() {
            continue;
        }
        let mut wrote = |call: String| {
            let key = (file.to_string(), place.function.clone());
            found.writes.push((key, call));
        };
        let qualified =
            |module: &str| i >= 3 && word(i - 3) == module && mark(i - 2, ':') && mark(i - 1, ':');
        if FS_WRITES.contains(&name) && qualified("fs") {
            wrote(format!("fs::{name}"));
        } else if matches!(name, "create" | "create_new") && qualified("File") {
            wrote(format!("File::{name}"));
        } else if name == "DirBuilder" && mark(i + 1, ':') && mark(i + 2, ':') {
            wrote(name.to_string());
        }
        let made = (matches!(name, "new" | "default") && qualified("OpenOptions")
            || name == "options" && qualified("File"))
            && mark(i + 1, '(');
        let mut j = if made {
            after_group(i + 1)
        } else if builders.contains(&(place.function.as_str(), name)) {
            i + 1
        } else {
            continue;
        };
        let mut asked = None;
        let mut opened = false;
        while mark(j, '.') && mark(j + 2, '(') {
            let method = word(j + 1);
            let end = after_group(j + 2);
            let refused = end == j + 5 && word(j + 3) == "false";
            if OPEN_WRITES.contains(&method) && !refused {
                asked.get_or_insert(method);
            }
            opened |= method == "open";
            j = end;
            while mark(j, '?') {
                j += 1;
            }
        }
        if let Some(method) = asked {
            wrote(format!("OpenOptions .{method}"));
        }
        // `let name = path::OpenOptions::new()…` without the `open` holds a builder.
        if made && !opened {
            let mut start = i;
            while start >= 3
                && mark(start - 1, ':')
                && mark(start - 2, ':')
                && !word(start - 3).is_empty()
            {
                start -= 3;
            }
            if start >= 2 && mark(start - 1, '=') && !word(start - 2).is_empty() {
                builders.insert((place.function.as_str(), word(start - 2)));
            }
        }
    }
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
    let mut next_module: Option<String> = None;
    let mut modules: Vec<(String, usize)> = Vec::new();
    // Tokens of test modules and of a `fn` name keep no place.
    let mut at: Vec<Option<At>> = list.iter().map(|_| None).collect();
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
        if word(i) == "mod" && mark(i + 2, '{') {
            next_module = Some(word(i + 1).to_string());
        }
        at[i] = Some(At {
            function: pending.as_ref().map_or_else(|| here().1, |p| p.0.clone()),
            modules: modules.iter().map(|(name, _)| name.clone()).collect(),
            signature: pending.is_some(),
            in_use,
        });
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
            // `home`, or onto the result of a call that names a HOME.
            if word(i) == "join" && i >= 2 && mark(i - 1, '.') {
                let on_name = word(i - 2).to_lowercase().contains("home");
                let on_call = closes_a_home_call(&list, i - 2);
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
                if hit && on_name {
                    *found.uses.entry(here()).or_insert(0) += 1;
                } else if hit && on_call {
                    *found.joins.entry(here()).or_insert(0) += 1;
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
                    if let Some(name) = next_module.take() {
                        modules.push((name, braces));
                    }
                }
                ('}', _) => {
                    braces = braces.saturating_sub(1);
                    while open.last().is_some_and(|(_, depth)| *depth > braces) {
                        open.pop();
                    }
                    while modules.last().is_some_and(|(_, depth)| *depth > braces) {
                        modules.pop();
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    resolver_calls(file, &list, &at, found);
    standard_writes(file, &list, &at, found);
}

/// The difference lines of one run: those of the earlier rules, those of the newer ones and
/// those of the later ones (SPEC-20261201-home-scan-misses).
struct Lines {
    earlier: Vec<String>,
    newer: Vec<String>,
    later: Vec<String>,
}

/// One line for every difference the earlier rules find between the rows and the source.
fn compare(files: &[(String, String)], rows: &[Row], floor: usize) -> Vec<String> {
    differences(files, rows, &[], floor).earlier
}

/// How many uses the rows of one table hold, by function.
fn listed_counts(rows: &[Row]) -> BTreeMap<Key, usize> {
    let mut listed: BTreeMap<Key, usize> = BTreeMap::new();
    for (file, function, count, _, _) in rows {
        *listed
            .entry((file.to_string(), function.to_string()))
            .or_insert(0) += count;
    }
    listed
}

/// Each function once for every use `more` counts beyond what `less` counts.
fn surplus<'a>(more: &'a BTreeMap<Key, usize>, less: &BTreeMap<Key, usize>) -> Vec<&'a Key> {
    more.iter()
        .flat_map(|(key, count)| {
            let beyond = count.saturating_sub(less.get(key).copied().unwrap_or(0));
            std::iter::repeat_n(key, beyond)
        })
        .collect()
}

/// The `file::function` names of the entry rows.
fn entry_names(rows: &[Row]) -> BTreeSet<String> {
    rows.iter()
        .filter(|r| r.3 == Class::Entry)
        .map(|r| format!("{}::{}", r.0, r.1))
        .collect()
}

/// One line for every row that breaks the rule of its class; an `Under` row must name one of
/// `entries`.
fn class_lines(rows: &[Row], entries: &BTreeSet<String>, gated: &BTreeSet<Key>) -> Vec<String> {
    let mut lines = Vec::new();
    for (file, function, _, class, note) in rows {
        let key = (file.to_string(), function.to_string());
        match class {
            // An entry row is held to the check whether or not the function resolves a root
            // itself: the root is often resolved further down.
            Class::Entry | Class::BestEffort if !gated.contains(&key) => {
                lines.push(format!("{file} fn {function}: no call of the write check"));
            }
            Class::Under if !entries.contains(*note) => {
                lines.push(format!(
                    "{file} fn {function}: under `{note}`, which is no entry row"
                ));
            }
            Class::Exception if !BUNDLE_WRITERS.contains(&(*file, *function)) => {
                lines.push(format!(
                    "{file} fn {function}: the exception class is only for the bundle writers of src/user_assets.rs"
                ));
            }
            Class::Read | Class::WayOut | Class::Resolver | Class::Exception if note.is_empty() => {
                lines.push(format!("{file} fn {function}: no reason given"));
            }
            Class::Unknown => lines.push(format!("{file} fn {function}: not read yet")),
            _ => {}
        }
    }
    lines
}

/// The differences with the newer rules observed, whatever the checked-in switch says.
fn differences(files: &[(String, String)], rows: &[Row], call_rows: &[Row], floor: usize) -> Lines {
    differences_under(files, rows, call_rows, floor, false)
}

/// The differences between the source, the rows and the lines of the resolver call table, with
/// the newer rules `enforced` or not.
fn differences_under(
    files: &[(String, String)],
    rows: &[Row],
    call_rows: &[Row],
    floor: usize,
    enforced: bool,
) -> Lines {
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
    let listed = listed_counts(rows);
    for key in surplus(&found.uses, &listed) {
        lines.push(format!("unlisted HOME root use in {} fn {}", key.0, key.1));
    }
    // A row counts a join on a call result only when the newer rules are enforced. Otherwise
    // the earlier lines see the uses of the earlier rules alone.
    let mut counted = found.uses.clone();
    if enforced {
        for (key, count) in &found.joins {
            *counted.entry(key.clone()).or_insert(0) += count;
        }
    }
    for key in surplus(&listed, &counted) {
        lines.push(format!(
            "listed HOME root use not found in {} fn {}",
            key.0, key.1
        ));
    }
    for entry in &found.bare {
        lines.push(format!("bare import of a HOME root function in {entry}"));
    }
    let mut entries = entry_names(rows);
    lines.extend(class_lines(rows, &entries, &found.gated));

    let mut newer = Vec::new();
    let table = listed_counts(call_rows);
    for key in surplus(&found.calls, &table) {
        newer.push(format!("unlisted resolver call in {} fn {}", key.0, key.1));
    }
    for key in surplus(&table, &found.calls) {
        newer.push(format!(
            "listed resolver call not found in {} fn {}",
            key.0, key.1
        ));
    }
    // A line of the call table may stand under an entry of either table.
    entries.extend(entry_names(call_rows));
    for line in class_lines(call_rows, &entries, &found.gated) {
        newer.push(format!("resolver call table: {line}"));
    }
    let reading: BTreeSet<Key> = rows
        .iter()
        .chain(call_rows)
        .filter(|r| r.3 == Class::Read)
        .map(|r| (r.0.to_string(), r.1.to_string()))
        .collect();
    for (key, call) in found.writes.iter().filter(|(key, _)| reading.contains(key)) {
        newer.push(format!(
            "write in a Read function: {} fn {} calls {call}",
            key.0, key.1
        ));
    }
    // When enforced, what a row counts beyond the uses of the earlier rules holds joins.
    // Otherwise every join is a line.
    for (key, count) in &found.joins {
        let used = found.uses.get(key).copied().unwrap_or(0);
        let spare = listed.get(key).copied().unwrap_or(0).saturating_sub(used);
        let held = if enforced { spare } else { 0 };
        for _ in held..*count {
            newer.push(format!(
                "unlisted call-result join in {} fn {}",
                key.0, key.1
            ));
        }
    }
    Lines {
        earlier: lines,
        newer,
        // No rule of SPEC-20261201-home-scan-misses has a detector yet.
        later: Vec::new(),
    }
}

/// Fails with every difference line.
fn judge(lines: &[String]) -> Result<(), String> {
    if lines.is_empty() {
        Ok(())
    } else {
        Err(lines.join("\n"))
    }
}

/// Whether the lines of the newer rules fail the run. On by a recorded decision
/// (SPEC-20261130-home-scan-shapes REQ-12, D-9). Off: they are only printed (observe).
const NEW_RULES_ENFORCED: bool = true;

/// The judgement of the earlier lines and the lines under one switch: it fails with every line of
/// the earlier rules, and with every switched line when they are `enforced`. Otherwise it answers
/// the switched lines to print.
fn judge_run(
    earlier: &[String],
    newer: &[String],
    enforced: bool,
) -> (Result<(), String>, Vec<String>) {
    let mut failing = earlier.to_vec();
    let mut observed = Vec::new();
    if enforced {
        failing.extend_from_slice(newer);
    } else {
        observed.extend_from_slice(newer);
    }
    (judge(&failing), observed)
}

/// Whether the lines of the later rules, those of SPEC-20261201-home-scan-misses, fail the run.
/// Off until a recorded decision turns it on (its REQ-11, D-6): they are only printed (observe).
const LATER_RULES_ENFORCED: bool = false;

/// What the judgement of all lines answers: the failure, then the newer and the later lines to
/// print.
type Judged = (Result<(), String>, Vec<String>, Vec<String>);

/// The judgement of all the lines of a run, the newer and the later ones each under their own
/// switch. The failure holds the earlier, newer and later lines that fail, in that order.
fn judge_lines(lines: &Lines, newer_enforced: bool, later_enforced: bool) -> Judged {
    let (result, newer) = judge_run(&lines.earlier, &lines.newer, newer_enforced);
    let (later_result, later) = judge_run(&[], &lines.later, later_enforced);
    let failing: Vec<String> = [result, later_result]
        .into_iter()
        .filter_map(Result::err)
        .collect();
    (judge(&failing), newer, later)
}

/// Counts and judges one run as the run of the checked-in sources does. That run reads the
/// checked-in switches only here, so a test can hand this function planted sources and tables
/// (SPEC-20261201-home-scan-misses REQ-12, D-8).
fn repository_run(
    files: &[(String, String)],
    rows: &[Row],
    call_rows: &[Row],
    floor: usize,
) -> Judged {
    let lines = differences_under(files, rows, call_rows, floor, NEW_RULES_ENFORCED);
    judge_lines(&lines, NEW_RULES_ENFORCED, LATER_RULES_ENFORCED)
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
    let (result, newer, later) = repository_run(&files, ROWS, CALL_ROWS, FLOOR);
    for line in newer.iter().chain(&later) {
        println!("home-write-scan observe: {line}");
    }
    println!("home-write-scan observe: {} new-rule lines", newer.len());
    println!("home-write-scan observe: {} later-rule lines", later.len());
    if let Err(differences) = result {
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

/// SPEC-20261130-home-scan-shapes AC-8
#[test]
fn new_rule_lines_are_observed_while_earlier_lines_fail() {
    let earlier = one_difference();
    assert_eq!(earlier.len(), 1, "{earlier:?}");
    let newer = vec!["a line of a newer rule".to_string()];
    let (result, observed) = judge_run(&earlier, &newer, false);
    assert_eq!(result, Err(earlier[0].clone()));
    assert_eq!(observed, newer);
    let (result, observed) = judge_run(&[], &newer, false);
    assert_eq!(result, Ok(()));
    assert_eq!(observed, newer);
}

/// SPEC-20261201-home-scan-misses AC-7
#[test]
fn later_rule_lines_are_observed_while_earlier_lines_fail() {
    let earlier = one_difference();
    assert_eq!(earlier.len(), 1, "{earlier:?}");
    let newer = vec!["a line of a newer rule".to_string()];
    let later = vec![
        "a line of a later rule".to_string(),
        "another line of a later rule".to_string(),
    ];
    let mut lines = Lines {
        earlier: earlier.clone(),
        newer: newer.clone(),
        later: later.clone(),
    };
    // Off: what failed before still fails, and the later lines are only listed.
    let failing = [earlier.clone(), newer.clone()].concat().join("\n");
    assert_eq!(
        judge_lines(&lines, true, false),
        (Err(failing), Vec::new(), later.clone())
    );
    assert_eq!(
        judge_lines(&lines, false, false),
        (Err(earlier[0].clone()), newer.clone(), later.clone())
    );
    // On: each later line fails the run.
    let failing = [earlier, newer, later.clone()].concat().join("\n");
    assert_eq!(
        judge_lines(&lines, true, true),
        (Err(failing), Vec::new(), Vec::new())
    );
    lines.earlier.clear();
    lines.newer.clear();
    assert_eq!(
        judge_lines(&lines, true, false),
        (Ok(()), Vec::new(), later.clone())
    );
    assert_eq!(
        judge_lines(&lines, true, true),
        (Err(later.join("\n")), Vec::new(), Vec::new())
    );
}

/// SPEC-20261130-home-scan-shapes AC-1
#[test]
fn a_new_call_of_a_listed_resolver_is_reported() {
    let source =
        "fn writer(h: &Path) { std::fs::write(crate::user_assets::lock_path(h), b\"\"); }\n";
    let lines = differences(&planted("src/demo.rs", source), &[], &[], 0);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert_eq!(
        lines.newer,
        ["unlisted resolver call in src/demo.rs fn writer"]
    );
    let failure = judge_run(&lines.earlier, &lines.newer, true).0.unwrap_err();
    assert!(failure.contains("fn writer"), "{failure}");

    let table = [("src/demo.rs", "writer", 1, Class::WayOut, "why")];
    let once = "fn writer(h: &Path) { user_assets::lock_path(h); }\n";
    let lines = differences(&planted("src/demo.rs", once), &[], &table, 0);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    let twice =
        "fn writer(h: &Path) { user_assets::lock_path(h); user_assets::journal_path(h); }\n";
    let lines = differences(&planted("src/demo.rs", twice), &[], &table, 0);
    assert_eq!(
        lines.newer,
        ["unlisted resolver call in src/demo.rs fn writer"]
    );
    let gone = "fn writer(h: &Path) {}\n";
    let lines = differences(&planted("src/demo.rs", gone), &[], &table, 0);
    assert_eq!(
        lines.newer,
        ["listed resolver call not found in src/demo.rs fn writer"]
    );
}

/// The newer lines for one unlisted call in each of `functions` of `file`, given in name order
/// and once per counted call.
fn unlisted_calls(file: &str, functions: &[&str]) -> Vec<String> {
    functions
        .iter()
        .map(|function| format!("unlisted resolver call in {file} fn {function}"))
        .collect()
}

/// SPEC-20261130-home-scan-shapes AC-2
#[test]
fn every_spelling_of_a_resolver_call_is_counted() {
    // Inside the file that defines the functions.
    let defining = r#"
pub fn lock_path(h: &Path) -> PathBuf { h.join("lock") }
fn bare(h: &Path) { lock_path(h); }
fn own(h: &Path) { Self::journal_path(h); }
mod inner {
    fn up(h: &Path) { super::guard_path(h); }
}
fn passed(h: Option<&Path>) { h.map(manifest_path); }
fn handed(h: &Path) { apply_to(h, lock_path); }
fn stored() { let chosen = manifest_path; }
fn rebound(h: &Path) { let lock_path = lock_path(h); read(lock_path); }
fn field() -> Choice { Choice { pick: lock_path } }
fn tail() -> Pick { lock_path }
fn chosen(x: u8) -> Pick { match x { 0 => lock_path, _ => manifest_path } }
"#;
    let lines = differences(&planted("src/user_assets.rs", defining), &[], &[], 0);
    assert_eq!(
        lines.newer,
        unlisted_calls(
            "src/user_assets.rs",
            &[
                "bare", "chosen", "chosen", "field", "handed", "own", "passed", "rebound",
                "stored", "tail", "up"
            ]
        )
    );

    // In a file that imports them, by a module path, and from a child module.
    let importing = r#"
use crate::user_assets::{
    guard_path,
    lock_path,
};
use crate::{tidy, update_models::{self, settings_path}};
fn imported(h: &Path) { lock_path(h); guard_path(h); }
fn nested(h: &Path) { settings_path(h); }
fn passed(h: Option<&Path>) { h.map(settings_path); }
fn qualified(h: Option<&Path>) { h.map(crate::user_assets::manifest_path); }
fn root_value(h: Option<&Path>) { h.map(crate::home_root::path); }
fn whole(h: &Path) { crate::ledger::folders::components(h, "x"); folders::components(h, "x"); }
"#;
    let lines = differences(&planted("src/demo.rs", importing), &[], &[], 0);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert_eq!(
        lines.newer,
        unlisted_calls(
            "src/demo.rs",
            &[
                "imported",
                "imported",
                "nested",
                "passed",
                "qualified",
                "root_value",
                "whole",
                "whole"
            ]
        )
    );
    let child = "fn child(h: &Path) { super::host_receipt_path(h); super::switch::link_dir(h); }\n";
    let lines = differences(&planted("src/update/demo.rs", child), &[], &[], 0);
    assert_eq!(
        lines.newer,
        unlisted_calls("src/update/demo.rs", &["child", "child"])
    );

    // Every entry of the list counts under the module that defines it; the spellings the earlier
    // rule counts are not counted again.
    for (file, name) in RESOLVER_CALLS {
        let module = file
            .trim_start_matches("src/")
            .trim_end_matches(".rs")
            .trim_end_matches("/mod")
            .replace('/', "::");
        let source = format!("fn f(h: &Path) {{ crate::{module}::{name}(h); }}\n");
        let lines = differences(&planted("src/demo.rs", &source), &[], &[], 0);
        let earlier = ROOT_CALLS.contains(&(module.as_str(), name));
        assert_eq!(
            lines.earlier.len(),
            usize::from(earlier),
            "{module}::{name}"
        );
        assert_eq!(lines.newer.len(), usize::from(!earlier), "{module}::{name}");
    }

    // Another module's function of the same name, a method, a module segment, text and tests.
    let elsewhere = r#"
fn other(h: &Path) { other::lock_path(h); crate::move_journal::journal_path(h, "s"); }
fn bare(h: &Path) { lock_path(h); Self::lock_path(h); super::lock_path(h); }
fn method(&self, h: &Path) { h.lock_path(); self.settings_path(h).file(); }
fn segment(h: &Path) { state_root::dir(h); }
fn text() { let a = "user_assets::lock_path(h)"; /* user_assets::lock_path(h) */ }
#[cfg(test)]
mod tests {
    use crate::user_assets::lock_path;
    fn t(h: &Path) { lock_path(h); user_assets::lock_path(h); }
}
"#;
    let lines = differences(&planted("src/demo.rs", elsewhere), &[], &[], 0);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);

    // A value of the same name that the function binds itself is not the function.
    let bound = r#"
fn local(h: &Path) { let lock_path = h.join("x"); read(lock_path); }
fn param(h: &Path, lock_path: &Path) { read(lock_path); }
fn arm(x: Option<&Path>) { match x { Some(lock_path) => read(lock_path), None => {} } }
fn closure(x: Option<&Path>) { x.map(|lock_path| read(lock_path)); }
fn looped(x: &[PathBuf]) { for lock_path in x { read(lock_path); } }
fn tested(x: Option<&Path>) { if let Some(lock_path) = x { read(lock_path); } }
fn field(r: &Record) { read(r.lock_path); }
fn short(h: &Path) -> Record { let lock_path = h.join("x"); Record { lock_path } }
fn labelled(h: &Path) -> Record { let lock_path = h.join("x"); Record { path: lock_path } }
fn block(lock_path: PathBuf) -> PathBuf { lock_path }
fn matched(x: Option<PathBuf>) -> PathBuf { match x { Some(lock_path) => lock_path, None => d() } }
fn unpacked(r: Record) { let Record { lock_path } = r; }
fn destructured(Record { lock_path }: Record) {}
"#;
    let lines = differences(&planted("src/user_assets.rs", bound), &[], &[], 0);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
}

/// SPEC-20261130-home-scan-shapes AC-3
#[test]
fn the_resolver_call_table_holds_the_row_class_rules() {
    let without = "fn write(h: &Path) { user_assets::lock_path(h); }\n";
    let with = "fn write(h: &Path) { home_write::check(h)?; user_assets::lock_path(h); }\n";
    let line = |class, note| [("src/demo.rs", "write", 1, class, note)];
    let newer = |source: &str, rows: &[Row], table: &[Row]| {
        differences(&planted("src/demo.rs", source), rows, table, 0).newer
    };
    for class in [Class::Entry, Class::BestEffort] {
        assert_eq!(
            newer(without, &[], &line(class, "pending")),
            ["resolver call table: src/demo.rs fn write: no call of the write check"],
            "{class:?}"
        );
        let lines = newer(with, &[], &line(class, "pending"));
        assert!(lines.is_empty(), "{class:?}: {lines:?}");
    }

    let under = line(Class::Under, "src/other.rs::run");
    assert_eq!(
        newer(without, &[], &under),
        ["resolver call table: src/demo.rs fn write: under `src/other.rs::run`, which is no entry row"]
    );
    // The entry may be a row of either table.
    let files = vec![
        ("src/demo.rs".to_string(), without.to_string()),
        (
            "src/other.rs".to_string(),
            "fn run(h: &Path) { home_write::check(h)?; }\n".to_string(),
        ),
    ];
    let entry = ("src/other.rs", "run", 0, Class::Entry, "pending");
    let lines = differences(&files, &[entry], &under, 0);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    let lines = differences(&files, &[], &[under[0], entry], 0);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);

    assert_eq!(
        newer(without, &[], &line(Class::Unknown, "")),
        ["resolver call table: src/demo.rs fn write: not read yet"]
    );
    for class in [Class::Read, Class::WayOut, Class::Resolver] {
        assert_eq!(
            newer(without, &[], &line(class, "")),
            ["resolver call table: src/demo.rs fn write: no reason given"],
            "{class:?}"
        );
        let lines = newer(without, &[], &line(class, "why"));
        assert!(lines.is_empty(), "{class:?}: {lines:?}");
    }

    // A call is counted whether or not a table holds the `Resolver` row of the called function.
    let row = (
        "src/user_assets.rs",
        "lock_path",
        0,
        Class::Resolver,
        "path",
    );
    assert_eq!(
        newer(without, &[], &[]),
        unlisted_calls("src/demo.rs", &["write"])
    );
    assert_eq!(
        differences(&planted("src/demo.rs", without), &[row], &[], 0).newer,
        unlisted_calls("src/demo.rs", &["write"])
    );
}

/// SPEC-20261130-home-scan-shapes AC-4
#[test]
fn the_exception_class_is_refused_outside_the_named_functions() {
    let refused = |file: &str, function: &str| {
        format!(
            "{file} fn {function}: the exception class is only for the bundle writers of src/user_assets.rs"
        )
    };
    for function in [
        "save_manifest",
        "acquire_user_lock",
        "clear_journal",
        "write_journal",
    ] {
        let source = format!("fn {function}(h: &Path) {{ lock_path(h); }}\n");
        let files = planted("src/user_assets.rs", &source);
        let named = [("src/user_assets.rs", function, 1, Class::Exception, "D-32")];
        let lines = differences(&files, &[], &named, 0);
        assert!(lines.newer.is_empty(), "{function}: {:?}", lines.newer);
        let silent = [("src/user_assets.rs", function, 1, Class::Exception, "")];
        assert_eq!(
            differences(&files, &[], &silent, 0).newer,
            [format!(
                "resolver call table: src/user_assets.rs fn {function}: no reason given"
            )]
        );
    }
    // Another function of the file, and the same name in another file.
    for (file, function) in [
        ("src/user_assets.rs", "reconcile_journal"),
        ("src/demo.rs", "save_manifest"),
    ] {
        let source = format!("fn {function}(h: &Path) {{ user_assets::lock_path(h); }}\n");
        let files = planted(file, &source);
        let row = [(file, function, 1, Class::Exception, "D-32")];
        let lines = differences(&files, &[], &row, 0);
        assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
        assert_eq!(
            lines.newer,
            [format!("resolver call table: {}", refused(file, function))]
        );
    }
    // A row of the earlier table fails the run like every other earlier line.
    let row = [("src/demo.rs", "save_manifest", 0, Class::Exception, "D-32")];
    let files = planted("src/demo.rs", "fn save_manifest() {}\n");
    assert_eq!(
        compare(&files, &row, 0),
        [refused("src/demo.rs", "save_manifest")]
    );
}

/// The line of one standard-library write in a `Read` function of `src/demo.rs`.
fn write_line(function: &str, call: &str) -> String {
    format!("write in a Read function: src/demo.rs fn {function} calls {call}")
}

/// SPEC-20261130-home-scan-shapes AC-5
#[test]
fn a_direct_write_in_a_read_function_is_reported() {
    let writes = [
        ("std::fs::write(p, b\"\")", "fs::write"),
        ("fs::create_dir(p)", "fs::create_dir"),
        ("fs::create_dir_all(p)", "fs::create_dir_all"),
        ("fs::remove_file(p)", "fs::remove_file"),
        ("fs::remove_dir(p)", "fs::remove_dir"),
        ("fs::remove_dir_all(p)", "fs::remove_dir_all"),
        ("fs::rename(p, p)", "fs::rename"),
        ("fs::copy(p, p)", "fs::copy"),
        ("fs::hard_link(p, p)", "fs::hard_link"),
        ("fs::set_permissions(p, mode)", "fs::set_permissions"),
        ("std::os::unix::fs::symlink(p, p)", "fs::symlink"),
        ("p.map(fs::remove_file)", "fs::remove_file"),
        ("File::create(p)", "File::create"),
        ("std::fs::File::create_new(p)", "File::create_new"),
        (
            "std::fs::DirBuilder::new().recursive(true).create(p)",
            "DirBuilder",
        ),
        (
            "std::fs::OpenOptions::new().write(true).open(p)",
            "OpenOptions .write",
        ),
        (
            "OpenOptions::new().read(true).append(true).open(p)",
            "OpenOptions .append",
        ),
        (
            "OpenOptions::new().create(true).write(true).open(p)",
            "OpenOptions .create",
        ),
        (
            "OpenOptions::default().create_new(true).open(p)",
            "OpenOptions .create_new",
        ),
        (
            "fs::File::options().truncate(true).open(p)",
            "OpenOptions .truncate",
        ),
        (
            "OpenOptions::new().write(wanted).open(p)",
            "OpenOptions .write",
        ),
        // A builder held in a variable.
        (
            "let mut options = fs::OpenOptions::new(); options.read(true); options.write(true).open(p)",
            "OpenOptions .write",
        ),
    ];
    let rows = [read_row("show", 0)];
    for (statement, call) in writes {
        let source = format!("fn show(p: &Path) {{ {statement}; }}\n");
        let files = planted("src/demo.rs", &source);
        // `Read` in either table.
        for (in_rows, in_calls) in [(&rows[..], &[][..]), (&[][..], &rows[..])] {
            let lines = differences(&files, in_rows, in_calls, 0);
            assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
            assert_eq!(lines.newer, [write_line("show", call)], "{statement}");
            let failure = judge_run(&lines.earlier, &lines.newer, true).0.unwrap_err();
            assert_eq!(failure, write_line("show", call));
        }
    }
    // One line for each call.
    let source = "fn show(p: &Path) { fs::write(p, b\"\"); fs::write(p, b\"\"); }\n";
    let files = planted("src/demo.rs", source);
    assert_eq!(
        differences(&files, &rows, &[], 0).newer,
        [
            write_line("show", "fs::write"),
            write_line("show", "fs::write")
        ]
    );
}

/// SPEC-20261130-home-scan-shapes AC-6
#[test]
fn a_write_look_alike_in_a_read_function_is_not_reported() {
    let source = r#"
fn control(p: &Path) { fs::write(p, b""); }
fn project(p: &Path) { state_root::create_dir(p, "x"); }
fn method(p: &Path) { store.write_area(p); }
fn read_only(p: &Path) {
    fs::OpenOptions::new().read(true).write(false).open(p);
    let mut options = OpenOptions::new();
    options.read(true).truncate(false);
    let mut file = options.open(p);
    file.write(buffer);
    let mut log = OpenOptions::new().read(true).open(p);
    log.write(buffer);
}
fn text(p: &Path) {
    let shown = "fs::write File::create DirBuilder::new OpenOptions::new().write(true)";
    /* fs::remove_file(p) */
    // fs::rename(p, p)
}
fn reads(p: &Path) { fs::read(p); fs::read_to_string(p); File::open(p); io::copy(a, b); }
fn imports() { use std::fs::DirBuilder; use std::fs::{rename, write}; }
fn not_read(p: &Path) { fs::write(p, b""); }
fn unlisted(p: &Path) { fs::write(p, b""); }
#[cfg(test)]
mod tests {
    fn control(p: &Path) { fs::write(p, b""); }
}
"#;
    let mut rows: Vec<Row> = [
        "control",
        "project",
        "method",
        "read_only",
        "text",
        "reads",
        "imports",
    ]
    .into_iter()
    .map(|function| read_row(function, 0))
    .collect();
    rows.push(("src/demo.rs", "not_read", 0, Class::WayOut, "why"));
    let lines = differences(&planted("src/demo.rs", source), &rows, &[], 0);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert_eq!(lines.newer, [write_line("control", "fs::write")]);
}

/// SPEC-20261130-home-scan-shapes AC-7
#[test]
fn a_state_folder_join_on_a_home_call_result_is_counted() {
    let state = moai_cli::state_root::MOAI_DIR;
    let source = format!(
        r#"
fn buffer(user_home: &str) {{ PathBuf::from(user_home).join(MOAI_DIR); }}
fn callee(x: &Env) {{ x.home_dir()?.join("{state}/cache"); }}
fn path_new(home: &str) {{ Path::new(home).join("{state}").join("file"); }}
fn variable() {{ PathBuf::from(std::env::var("HOME").unwrap()).join(HOME_STATE_DIR); }}
fn project(root: &str) {{ Path::new(root).join("{state}"); }}
fn other_folder(home: &str) {{ Path::new(home).join("{state}-backup"); Path::new(home).join("x"); }}
fn grouped(base: &Path) {{ (base).join("{state}"); }}
fn text() {{ let shown = "Path::new(home).join(MOAI_DIR)"; }}
#[cfg(test)]
mod tests {{
    fn fixture(home: &str) {{ Path::new(home).join("{state}"); }}
}}
"#
    );
    let files = planted("src/demo.rs", &source);
    let line = |function: &str| format!("unlisted call-result join in src/demo.rs fn {function}");
    let lines = differences(&files, &[], &[], 0);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert_eq!(
        lines.newer,
        [
            line("buffer"),
            line("callee"),
            line("path_new"),
            line("variable")
        ]
    );
    let failure = judge_run(&lines.earlier, &lines.newer, true).0.unwrap_err();
    assert!(failure.contains("fn path_new"), "{failure}");

    // While the newer rules are observed a row counts the earlier uses alone: a use swapped for
    // a join on a call result stays an earlier line that fails the run, and the join is printed.
    let missing =
        |function: &str| format!("listed HOME root use not found in src/demo.rs fn {function}");
    let swapped = "fn swapped(h: &Path) { Path::new(h_home(h)).join(MOAI_DIR); }\n";
    let swapped = planted("src/demo.rs", swapped);
    let lines = differences_under(&swapped, &[read_row("swapped", 1)], &[], 0, false);
    assert_eq!(lines.earlier, [missing("swapped")]);
    assert_eq!(lines.newer, [line("swapped")]);
    let (result, observed) = judge_run(&lines.earlier, &lines.newer, false);
    assert_eq!(result, Err(missing("swapped")));
    assert_eq!(observed, [line("swapped")]);
    // With the row lowered the join is still printed.
    let lines = differences_under(&swapped, &[read_row("swapped", 0)], &[], 0, false);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert_eq!(lines.newer, [line("swapped")]);

    // When enforced, a row holds the join like any other resolving use.
    let lines = differences_under(&swapped, &[read_row("swapped", 1)], &[], 0, true);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    let rows = [
        read_row("buffer", 1),
        read_row("callee", 1),
        read_row("path_new", 1),
        read_row("variable", 1),
    ];
    let lines = differences_under(&files, &rows, &[], 0, true);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);

    // Beside a use of the earlier rule, an enforced row holds the join only with a count for
    // both; an observed row counts the earlier use alone.
    let both = "fn both(home: &Path, h: &str) { home_root::path(home); Path::new(h_home(h)).join(MOAI_DIR); }\n";
    let files = planted("src/demo.rs", both);
    // (row count, enforced, an earlier line, a newer line)
    for (count, enforced, earlier, newer) in [
        (1, false, false, true),
        (2, false, true, true),
        (1, true, false, true),
        (2, true, false, false),
        (3, true, true, false),
    ] {
        let lines = differences_under(&files, &[read_row("both", count)], &[], 0, enforced);
        let expected = |wanted: bool, text: String| Vec::from_iter(wanted.then_some(text));
        assert_eq!(
            lines.earlier,
            expected(earlier, missing("both")),
            "{count} {enforced}"
        );
        assert_eq!(
            lines.newer,
            expected(newer, line("both")),
            "{count} {enforced}"
        );
    }
}

/// SPEC-20261130-home-scan-shapes AC-10: asked and judged with the checked-in switch value, as
/// the run of the checked-in sources is, one difference of each newer rule alone refuses the run.
#[test]
fn the_new_rules_fail_the_run_after_the_switch() {
    // Through `black_box` because clippy refuses a plain assertion on a constant.
    assert!(
        std::hint::black_box(NEW_RULES_ENFORCED),
        "the checked-in switch of the newer rules is off"
    );
    // (planted source, its rows, the one line the run fails with)
    let cases: [(&str, &[Row], String); 3] = [
        (
            "fn writer(h: &Path) { std::fs::write(crate::user_assets::lock_path(h), b\"\"); }\n",
            &[],
            "unlisted resolver call in src/demo.rs fn writer".to_string(),
        ),
        (
            "fn show(p: &Path) { std::fs::write(p, b\"\"); }\n",
            &[read_row("show", 0)],
            write_line("show", "fs::write"),
        ),
        (
            "fn joined(home: &str) { Path::new(home).join(MOAI_DIR); }\n",
            &[],
            "unlisted call-result join in src/demo.rs fn joined".to_string(),
        ),
    ];
    for (source, rows, line) in cases {
        let files = planted("src/demo.rs", source);
        let lines = differences_under(&files, rows, &[], 0, NEW_RULES_ENFORCED);
        assert!(lines.earlier.is_empty(), "{source}: {:?}", lines.earlier);
        let (result, _) = judge_run(&lines.earlier, &lines.newer, NEW_RULES_ENFORCED);
        assert_eq!(result, Err(line), "{source}");
    }
}

/// SPEC-20261201-home-scan-misses AC-8: handed planted sources and tables, the function that
/// counts and judges the run of the checked-in sources fails or observes as the checked-in switch
/// says, both where it counts and where it judges.
#[test]
fn the_repository_run_judges_with_the_checked_in_switches() {
    let files = planted(
        "src/demo.rs",
        "fn joined(home: &str) { Path::new(home).join(MOAI_DIR); }\n",
    );
    let join = "unlisted call-result join in src/demo.rs fn joined".to_string();
    // Judged: a join that no row holds is a line of a newer rule.
    let (result, newer, later) = repository_run(&files, &[], &[], 0);
    let expected = if NEW_RULES_ENFORCED {
        (Err(join.clone()), Vec::new())
    } else {
        (Ok(()), vec![join.clone()])
    };
    assert_eq!((result, newer), expected);
    assert!(later.is_empty(), "{later:?}");

    // Counted: a row holds the join only with the switch on.
    let (result, newer, later) = repository_run(&files, &[read_row("joined", 1)], &[], 0);
    let expected = if NEW_RULES_ENFORCED {
        (Ok(()), Vec::new())
    } else {
        let missing = "listed HOME root use not found in src/demo.rs fn joined".to_string();
        (Err(missing), vec![join])
    };
    assert_eq!((result, newer), expected);
    assert!(later.is_empty(), "{later:?}");
}

/// The resolver call table of the checked-in sources: for each function that uses a function of
/// `RESOLVER_CALLS`, how often and what it does about the check. A use gets a line after its
/// function has been read; a function that no class describes truthfully gets none, so its use
/// stays a line that fails the run.
const CALL_ROWS: &[Row] = &[
    ("src/agent_install.rs", "apply_with_choices", 2, Class::Entry, "cli: agents-home-apply"),
    ("src/agent_install.rs", "new_receipt_dir", 1, Class::Under, "src/agent_install.rs::apply_with_choices"),
    ("src/agent_install.rs", "read_state", 1, Class::Read, "reads the agent state record; writes nothing"),
    ("src/agent_install.rs", "revert_in", 3, Class::Entry, "cli: agents-home-revert"),
    ("src/apply.rs", "before_bytes_path", 1, Class::Read, "finds the kept before bytes of a file and reads their link status; writes nothing"),
    ("src/apply.rs", "check_switched_receipts", 1, Class::Entry, "cli: project-apply"),
    ("src/apply.rs", "receipt_path", 1, Class::Resolver, "returns a receipt file path; writes nothing"),
    // Every apply asks the check of a switched receipt store before it keeps any before bytes.
    ("src/apply.rs", "save_before_bytes", 1, Class::Under, "src/apply.rs::check_switched_receipts"),
    ("src/build_number.rs", "place", 1, Class::Read, "names the record place and writes nothing; `next_at` checks before it and `show` only reads"),
    ("src/claim.rs", "journal_root", 1, Class::Resolver, "returns the claim journal folder of the environment HOME"),
    ("src/gate_schedule.rs", "new_receipt_dir", 1, Class::Under, "src/gate_schedule.rs::apply"),
    ("src/gate_schedule.rs", "plan", 4, Class::Read, "plans the gate schedule and prints its enable and disable commands; writes nothing"),
    ("src/go_settings_clean.rs", "chosen_launcher", 1, Class::Read, "picks the launcher the settings should call; it may start it as `statusline --help` to try it and writes nothing itself"),
    ("src/home_layout.rs", "check_root_in", 1, Class::Read, "reads the metadata of the layout root; writes nothing"),
    ("src/home_layout.rs", "rust_path_in", 1, Class::Resolver, "returns a path below the layout root"),
    ("src/home_root.rs", "backup_root", 1, Class::Resolver, "returns the backup folder, or refuses a HOME that cannot take one; writes nothing"),
    ("src/home_root.rs", "is_not_a_folder", 1, Class::Read, "reads the metadata of the state root; writes nothing"),
    ("src/home_routing.rs", "apply_with", 1, Class::Entry, "cli: home-routing-apply"),
    ("src/home_routing.rs", "new_receipt_dir", 2, Class::Under, "src/home_routing.rs::apply_with"),
    ("src/home_routing.rs", "read_state", 1, Class::Read, "reads the routing state record; writes nothing"),
    ("src/home_routing.rs", "revert_in", 2, Class::Entry, "cli: home-routing-revert"),
    ("src/home_state_retire.rs", "apply", 2, Class::Entry, "cli: home-archive-apply"),
    ("src/home_state_retire.rs", "plan", 2, Class::Read, "lists the earlier state folder for the archive plan; writes nothing"),
    ("src/home_style.rs", "apply_for", 1, Class::Entry, "cli: home-style-apply"),
    ("src/home_style.rs", "new_receipt_dir", 2, Class::Under, "src/home_style.rs::apply_for"),
    ("src/home_style.rs", "read_state", 1, Class::Read, "reads the style state record; writes nothing"),
    ("src/home_style.rs", "revert_in", 3, Class::Entry, "cli: home-style-revert"),
    // Also called by `revert_in`, after its own check.
    ("src/home_style.rs", "write_state", 1, Class::Under, "src/home_style.rs::apply_for"),
    ("src/hook_entry.rs", "append_receipt", 1, Class::BestEffort, "hook receipts must not fail the host call; a refused HOME is skipped"),
    ("src/hooks.rs", "append_receipt_line_in", 1, Class::BestEffort, "hook receipts must not fail the host call; a refused HOME is skipped"),
    ("src/hygiene.rs", "apply", 1, Class::Entry, "cli: hygiene-apply"),
    ("src/hygiene.rs", "plan", 1, Class::Read, "lists what a hygiene apply would move to the holding folder; writes nothing"),
    ("src/install.rs", "record_receipt", 1, Class::Entry, "no_runtime: no product caller"),
    ("src/key_vault.rs", "read_home_receipt", 1, Class::Read, "reads a HOME receipt under the private file rules; writes nothing"),
    ("src/key_vault.rs", "vault_dir", 1, Class::Resolver, "returns the vault folder"),
    // Every caller asks the check first: `key-import-apply`, `keys-revert`, the keys layer of
    // `update_command_core`, and the model stage and its revert in `src/update_models.rs`.
    ("src/key_vault.rs", "write_home_receipt", 1, Class::Under, "src/ops/key_import_apply.rs::run"),
    ("src/layout.rs", "default_home_root_in", 1, Class::Resolver, "returns the home state root of the HOME it is given"),
    ("src/ledger/command.rs", "plan_for", 1, Class::Read, "computes the register plan, opening an existing ledger read-only; writes nothing"),
    ("src/ledger/folders.rs", "components", 1, Class::Resolver, "names the ledger folder chain for the folder walks"),
    ("src/ledger/folders.rs", "create_chain_as", 1, Class::Under, "src/ledger/open.rs::register_with_report"),
    ("src/ledger/folders.rs", "inspect_as", 1, Class::Read, "reads the owner and mode of the ledger folders for the plan; writes nothing"),
    ("src/ledger/folders.rs", "modes", 1, Class::Read, "reads the permission modes of the ledger folders; writes nothing"),
    ("src/ledger/folders.rs", "refuse_links", 1, Class::Read, "reads the link status of the ledger folders; writes nothing"),
    ("src/ledger/folders.rs", "tighten_existing_as", 1, Class::Under, "src/ledger/open.rs::register_with_report"),
    ("src/ledger/folders.rs", "verify_open", 1, Class::Read, "opens the ledger folders for reading to compare their identity; writes nothing"),
    ("src/ledger/location.rs", "ledger_path", 1, Class::Resolver, "returns the ledger file path"),
    ("src/ledger/open.rs", "register_with_report", 1, Class::Entry, "cli: ledger-register-apply"),
    ("src/ledger/recover.rs", "covers", 1, Class::Read, "checks the ledger folders against the held recovery lock; writes nothing"),
    ("src/ledger/recover.rs", "lock_recovery", 1, Class::Entry, "cli: ledger-recover-apply"),
    ("src/ledger/recover.rs", "stale_temp", 1, Class::Read, "lists the temporary files of dead registrations; writes nothing"),
    ("src/recovery.rs", "known_good_path", 1, Class::Resolver, "returns a known-good copy path beside the host receipt"),
    ("src/recovery.rs", "prior_candidate", 1, Class::Read, "finds an earlier installation's receipt for the restore plan; reads only"),
    ("src/recovery.rs", "recovery_apply", 1, Class::Entry, "cli: recovery-apply"),
    ("src/recovery.rs", "recovery_plan", 1, Class::Read, "builds the recovery plan from the receipts; writes nothing"),
    ("src/recovery.rs", "restore_backup_host", 2, Class::Under, "src/recovery.rs::recovery_apply"),
    ("src/recovery.rs", "save_record", 1, Class::Under, "src/recovery.rs::recovery_apply"),
    ("src/session/machine_names.rs", "claim", 1, Class::Entry, "cli: cc -l"),
    ("src/session/machine_names.rs", "probe", 1, Class::Read, "asks for a shared lock on an existing name file and lets it go; makes nothing"),
    ("src/star_ask.rs", "load", 1, Class::Read, "reads the stored report consent; writes nothing"),
    ("src/star_ask.rs", "star_ask_dismissed", 1, Class::Read, "asks whether the dismissal marker is there; writes nothing"),
    ("src/star_ask.rs", "store", 2, Class::Entry, "no_runtime: no product caller"),
    ("src/star_ask.rs", "write_state_marker", 1, Class::Entry, "cli: star-ask --dismiss"),
    ("src/tidy/apply.rs", "apply_with", 1, Class::Entry, "cli: tidy-apply"),
    ("src/tidy/restore.rs", "restore", 1, Class::Entry, "cli: tidy-restore"),
    ("src/update.rs", "apply_update_in", 4, Class::Entry, "cli: update-apply"),
    ("src/update.rs", "models_saved", 1, Class::Read, "asks whether the launcher settings save a model; reads only"),
    ("src/update.rs", "plan_update_in", 1, Class::Read, "plans the update from the receipts and the folders; writes nothing"),
    ("src/update.rs", "record_version_only", 2, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update.rs", "resolve_host_receipt", 3, Class::Read, "reads this installation's and the earlier installations' host receipts; writes nothing"),
    ("src/update.rs", "run_backup_then_replace", 1, Class::Under, "src/update.rs::apply_update_in"),
    // The callers in `src/recovery.rs` run under `recovery_apply`, after its own check.
    ("src/update.rs", "save_host_receipt", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update/extra_skill.rs", "apply", 1, Class::Under, "src/update.rs::update_command_core"),
    ("src/update/switch.rs", "apply_for", 1, Class::Entry, "cli: update --confirm-switch"),
    ("src/update/switch.rs", "plan_for", 1, Class::Read, "previews the name switch; it may start the build's launcher with `--version` and writes nothing itself"),
    ("src/update/switch.rs", "revert", 1, Class::Entry, "cli: update --revert-switch"),
    ("src/update_cleanup.rs", "apply", 1, Class::Entry, "cli: cleanup-apply"),
    ("src/update_cleanup.rs", "projection_items", 1, Class::Read, "lists the skill folder files the package does not hold for the clean-up plan; reads only"),
    ("src/update_models.rs", "report", 1, Class::Read, "reads the saved model settings; writes nothing"),
    ("src/update_models.rs", "revert", 1, Class::Entry, "cli: models-revert"),
    ("src/update_models.rs", "stage_with_from", 1, Class::Entry, "cli: models stage"),
    ("src/update_tux.rs", "models_done", 1, Class::Read, "shows the settings path in the result line; writes nothing"),
    ("src/user_assets.rs", "acquire_user_lock", 2, Class::Exception, "bundle add and remove take their lock here without the write check, by the recorded D-32 exception"),
    ("src/user_assets.rs", "clear_journal", 1, Class::Exception, "bundle add and remove delete their journal here without the write check, by the recorded D-32 exception"),
    ("src/user_assets.rs", "load_journal", 1, Class::Read, "reads the bundle journal; writes nothing"),
    ("src/user_assets.rs", "load_manifest", 1, Class::Read, "reads the bundle record; writes nothing"),
    ("src/user_assets.rs", "save_manifest", 1, Class::Exception, "bundle add and remove save their record here without the write check, by the recorded D-32 exception"),
    ("src/user_assets.rs", "write_journal", 2, Class::Exception, "bundle add writes its journal here without the write check, by the recorded D-32 exception"),
    // Its only write under HOME goes through `Journal::open`, which checks a journal switched
    // into a HOME before it makes anything.
    ("src/worktree.rs", "open_locked_journal_in", 1, Class::Under, "src/claim.rs::open"),
    ("src/worktree_gc.rs", "check_homes_touched", 1, Class::Entry, "cli: worktree-gc-apply"),
    ("src/worktree_gc.rs", "plan_settled", 1, Class::Read, "plans the worktree clean-up from git, processes and ledger claims; writes nothing"),
];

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
    ("src/home_root.rs", "path", 1, Class::Resolver, "defines the HOME resolver; reads only"),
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
    ("src/recovery.rs", "known_backup_dir", 1, Class::Read,"answers whether a recorded backup folder is one of HOME's backup folders; reads only"),
    ("src/recovery.rs", "known_good", 1, Class::Read, "reads a known-good copy for the recovery; writes nothing"),
    ("src/recovery.rs", "recovery_apply", 0, Class::Entry, "cli: recovery-apply"),
    ("src/reports_move.rs", "apply", 0, Class::Entry, "cli: reports-move-apply"),
    ("src/reports_move.rs", "plan", 3, Class::Read, "reports move preview; writes nothing"),
    ("src/session.rs", "user_launcher", 1, Class::Read, "reads the user's launcher configuration; writes nothing"),
    ("src/session/machine_names.rs", "claim", 0, Class::Entry, "cli: cc -l"),
    ("src/session/machine_names.rs", "folder", 1, Class::Resolver, "returns the session names folder"),
    ("src/star_ask.rs", "dismissal_file", 1, Class::Resolver, "returns the marker path"),
    ("src/star_ask.rs", "file", 1, Class::Resolver, "returns a state file path"),
    ("src/star_ask.rs", "store", 0, Class::Entry, "no_runtime: no product caller"),
    ("src/star_ask.rs", "write_state_marker", 1, Class::Entry, "cli: star-ask --dismiss"),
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
