//! The places under `src/` that resolve a HOME state folder, and what each of them does about
//! the one write check (`home_write::check`), are listed below. The run of the checked-in sources
//! fails with every difference, one line each: those of the earlier rules (enforce, switched on by
//! decision D-13 of SPEC-20261127-home-write-check) and those of the three newer rules of
//! SPEC-20261130-home-scan-shapes (enforce, `NEW_RULES_ENFORCED` is on by its decision D-9). With
//! that switch off the newer lines would be printed and counted without failing the run (observe).
//! The later rules, those of SPEC-20261201-home-scan-misses, have their own switch,
//! `LATER_RULES_ENFORCED`, which is off, and the remaining rules, those of
//! SPEC-20261201-home-scan-remaining-misses, have a third, `REMAINING_RULES_ENFORCED`, which is off
//! too: the lines of both are printed and counted without failing the run. The run of the
//! checked-in sources reads the first two switches in `repository_run` and the third in
//! `full_repository_run`. It prints the three counts of observed lines; nextest shows them with
//! `--success-output immediate`.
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
//! The later rules. A use that only they count is held by a line of their own tables,
//! `LATER_CALL_ROWS` and `LATER_JOIN_ROWS`, which hold the class rules of the rows; no row or call
//! table line holds it, so the judgements above are those of the earlier uses alone. A listed
//! function is one of `RESOLVER_CALLS` or of the later list, `LATER_RESOLVER_CALLS`.
//!
//! - Resolver lines: a function that a line of any of the four tables classes `Resolver` is
//!   listed, else it is a line.
//! - Forwarders: every use of a function of `LATER_RESOLVER_CALLS`, spelled as a resolver call or
//!   as one of the values below. A module that re-exports such a function under its name has an
//!   entry of its own.
//! - Values: a listed function named bare, in the defining file and in a file that imports it,
//!   after `return`, before `as` or as the whole body of a closure, and, in a function that binds
//!   the name, as a value outside every block of a binding of it. Inside such a block, also before
//!   the binding, the name is the local value.
//! - Aliases: a join onto a value whose name holds `home`, which the earlier rules do not count,
//!   with an argument that names a `const` or `static` whose value spells the state folder or is a
//!   path to a name of `FOLDER_NAMES`, itself or through other constants, or a `let` name of the
//!   same function bound to one or to such a path. A name is that of the function, else of the
//!   module, else of an import of the file; a name of `FOLDER_NAMES` counts wherever it is
//!   defined.
//! - Helper writes: a function that a line of any of the four tables classes `Read` is paired
//!   with each function it calls, by a module path, by `Self`, by a name of its own file or by an
//!   imported name, that holds a standard-library write of the Read bodies rule or reaches one
//!   through such calls, to any depth. A pair outside the exception list,
//!   `HELPER_WRITE_EXCEPTIONS`, is a line, and so is an entry of the list that has no reason or
//!   matches no pair.
//!
//! The remaining rules. Their uses are held by their own tables, `REMAINING_CALL_ROWS`,
//! `REMAINING_JOIN_ROWS` and `REMAINING_PASS_ROWS`, which hold the class rules of the rows, and by
//! their own lists. No earlier rule reads any of them.
//!
//! - Globs: a glob import brings in the functions of `RESOLVER_CALLS` and of the later list that
//!   the imported module holds, in a file that does not define the name. Each use of such a function
//!   that a bare import would count is a use of the remaining call table.
//! - Their resolver list: every use of a function of `REMAINING_RESOLVER_CALLS` is a use of that
//!   table too. A function that a remaining table classes `Resolver` and that no resolver call list
//!   holds is a line.
//! - Renamed imports: a `use` that brings in under another name a function of `ROOT_CALLS` or of a
//!   resolver call list, or a module that holds one, is a line; `as _` brings in no name. The calls
//!   under the new name are not counted.
//! - Home-function joins: a state folder, as a constant of `FOLDER_NAMES` or a string, joined where
//!   no other rule counts it, in a function whose name, or a word or string of whose signature or
//!   body, holds `home` in any letter case. A line of the join table holds it, or an entry of
//!   `NON_HOME_JOINS`, which needs a reason.
//! - Folder passes: a call by path or bare name with an argument that names the state folder (a
//!   constant of `FOLDER_NAMES`, a string that spells it, a `format!` that captures or spells it,
//!   or a `let` name of the same function bound to such a `format!`) and another argument whose
//!   last word holds `home`.
//! - Read writes: a standard-library write in the body of a function that only a remaining table
//!   classes `Read` is a line.
//! - Method writes: in the body of a function that any table classes `Read`, a call of a method of
//!   `METHOD_WRITES`, or of `.create` in a function that uses `DirBuilder`, is a line. So is a pair
//!   of such a function with a function it calls, to any depth, that holds or reaches such a write
//!   or a standard-library one, unless the helper write rule has the pair.
//!   `METHOD_WRITE_EXCEPTIONS` holds a pair, or the writes of a body by pairing the function with
//!   itself; an entry with no reason or no match is a line.
//! - Process starts: a function that calls `Command::new`, and that a function any table classes
//!   `Read` is or reaches by the same walk, needs an entry of `PROCESS_STARTS` with the number of
//!   such `Read` functions and a reason. An entry that names no such function is a line.
//!
//! Not seen:
//!
//! - a caller of a function that hands on a path a listed resolver returned and that no table line
//!   classes `Resolver`;
//! - a function reached through a re-export that has no list entry of its own, and a listed
//!   function spelled through a type name other than `Self`;
//! - a function of `REMAINING_RESOLVER_CALLS` brought in by a glob import, a listed function that
//!   a glob import reaches only through a second one, and a function of `ROOT_CALLS` on no resolver
//!   call list brought in by a glob import;
//! - a renamed import of a module above the one that holds a listed function;
//! - a listed function named bare anywhere else: as a value only after `(`, `,`, `=`, `[`, `&`,
//!   `:`, `{`, `;`, `}` or `=>` and before `)`, `,`, `;`, `]` or `}`, besides the three forms of
//!   the later rule;
//! - a function of `ROOT_CALLS` that is not on the resolver call list, called by its bare name;
//! - in a `Read` function and in the functions it calls, a write through a method that is not on
//!   `METHOD_WRITES` (`.write` or `.open`, say, of a `cap_std` `Dir` too), a standard-library write
//!   imported as a bare name, and an `OpenOptions` builder that the function did not make itself
//!   with `let` or in one chain;
//! - in a `Read` function, a write through a helper that is called as a method or passed on as a
//!   value, one brought in under another name or by a glob import, one called through a
//!   re-export, through a type name other than `Self` or as `<…>::name`, or through `Self` when
//!   another file defines it, and a write or a call in the body of a macro defined outside the
//!   function;
//! - a method write added below a pair of `HELPER_WRITE_EXCEPTIONS`, which the helper write rule
//!   keeps;
//! - a process started in another way than by `Command::new` under that name, one in a function
//!   that the walk reaches only through a method call, a function passed on as a value or a type
//!   name (as the `lsof` and `ps` readers are), and what a started process writes;
//! - a join onto a value whose name has no `home` in it, or at the end of a longer chain, in a
//!   function whose name and text never hold `home`, and a join onto such a value of a state folder
//!   alias: a `let` name, a closure argument or a constant not named in `FOLDER_NAMES`;
//! - a state folder passed to a method or a macro; passed as a parameter, as a closure argument, as
//!   a constant not named in `FOLDER_NAMES`, as a `let` name bound to anything but a `format!`, or
//!   on through several calls; spelled by a format string only after other text; and a HOME passed
//!   in an argument whose last word has no `home` in it;
//! - a state folder alias through a constant, not named in `FOLDER_NAMES`, that is brought in
//!   under another name, by a glob import or through a re-export, that is named through a type
//!   other than `Self`, or whose value a macro or a call makes; and one through a `let` bound to
//!   another `let` name, a function parameter, or a name captured inside a format string.
//!
//! Rows and lines are matched by file and function name, so functions of one name in one file
//! share them. A bare call is counted even where a local closure has a listed name, and so is a
//! listed name that a closure parameter takes out of a struct pattern; the later value forms also
//! count one that a function parameter or a `for` pattern takes out of a struct pattern. The
//! helper write rule too takes a bare call for a function of the file where a local value has the
//! name. The remaining rules take any type named `Command` for the one that starts a process, a
//! method write on any receiver, and `.create` on any receiver in a function that uses
//! `DirBuilder`, which functions of one name in one file share. In a folder pass an argument is
//! known by its last word, and a comma between angle brackets splits an argument. A process start
//! entry holds a number, so it stays quiet when one `Read` function stops reaching the start and
//! another begins.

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

/// A function by its file and name, as a table holds it.
type Named = (&'static str, &'static str);

/// A pair the helper write rule lets pass: the `Read` function, the function it calls that writes
/// or reaches a write, and why the pair is no write on a HOME.
type HelperException = (Named, Named, &'static str);

/// An entry of the rules of SPEC-20261201-home-scan-remaining-misses that holds a count: a
/// function, the count and why. A non-HOME join entry counts the home-function joins of the
/// function; a process start entry counts the `Read` functions that reach it.
type CountedEntry = (Named, usize, &'static str);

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
const RESOLVER_CALLS: [(&str, &str); 44] = [
    ("src/participation.rs", "state_file"),
    ("src/agent_install.rs", "state_root"),
    ("src/apply.rs", "receipts_dir"),
    ("src/card/run_record.rs", "dir"),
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
    ("src/key_vault.rs", "live_dir"),
    ("src/key_vault.rs", "live_record_path"),
    ("src/key_vault.rs", "pick_lock_path"),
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
    ("src/update.rs", "auto_update_dir"),
    ("src/update.rs", "installed_pending_file"),
    ("src/update.rs", "last_check_file"),
    ("src/update.rs", "host_receipt_path"),
    ("src/update.rs", "resolve_host_receipt"),
    ("src/update/switch.rs", "link_dir"),
    ("src/user_assets.rs", "guard_path"),
    ("src/user_assets.rs", "journal_path"),
    ("src/user_assets.rs", "lock_path"),
    ("src/user_assets.rs", "manifest_path"),
    ("src/worktree_gc.rs", "evidence_reports_dir"),
    ("src/worktree_gc.rs", "work_roots"),
];

/// The later resolver call list: the functions that a table line classes `Resolver` and
/// `RESOLVER_CALLS` does not hold, and one entry for each module that re-exports such a function
/// under its name (D-1, D-2 of SPEC-20261201-home-scan-misses). Only the later rules count their
/// uses, so the judgements of the earlier and the newer rules do not read this list.
const LATER_RESOLVER_CALLS: [(&str, &str); 27] = [
    ("src/apply.rs", "receipt_path"),
    ("src/claim.rs", "journal_root"),
    ("src/go_mcp.rs", "receipts_parent"),
    ("src/home_layout.rs", "rust_path"),
    ("src/home_layout.rs", "rust_path_in"),
    ("src/home_root.rs", "backup_root"),
    ("src/home_workdir.rs", "go_worktrees_root"),
    ("src/home_workdir.rs", "projects_root"),
    ("src/home_workdir.rs", "reports_dir"),
    ("src/home_workdir.rs", "reports_root"),
    ("src/home_workdir.rs", "root"),
    ("src/home_workdir.rs", "service_dir"),
    ("src/home_workdir.rs", "worktrees_root"),
    ("src/key_vault.rs", "binding_path"),
    ("src/key_vault.rs", "entry_path"),
    ("src/key_vault.rs", "master_path"),
    ("src/key_vault.rs", "scope_dir"),
    ("src/key_vault.rs", "vault_dir"),
    ("src/layout.rs", "default_home_root"),
    ("src/layout.rs", "default_home_root_in"),
    ("src/layout.rs", "switched_dir"),
    ("src/layout.rs", "switched_dir_checked"),
    ("src/layout.rs", "switched_dir_in"),
    ("src/layout.rs", "switched_dir_of_id"),
    ("src/ledger/location.rs", "ledger_path"),
    // `pub use location::ledger_path` of `src/ledger/mod.rs`.
    ("src/ledger/mod.rs", "ledger_path"),
    ("src/recovery.rs", "known_good_path"),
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
const FOLDER_NAMES: [&str; 3] = ["MOAI_DIR", "HOME_STATE_DIR", "EARLIER_HOME_STATE"];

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
/// call result that names a HOME. For the later rules: the uses of a listed function that only
/// they count, the constants and the imports, and the joins onto a home that may name a state
/// folder alias, each with the paths its arguments name. For the helper write rule: where each
/// function is defined, by name, and the calls, each with its path.
#[derive(Default)]
struct Found {
    uses: BTreeMap<Key, usize>,
    gated: BTreeSet<Key>,
    bare: Vec<String>,
    calls: BTreeMap<Key, usize>,
    writes: Vec<(Key, String)>,
    joins: BTreeMap<Key, usize>,
    later_calls: BTreeMap<Key, usize>,
    constants: Vec<Constant>,
    imports: Vec<(Spot, Vec<String>)>,
    alias_joins: Vec<(Spot, Vec<Vec<String>>)>,
    definitions: BTreeMap<String, Vec<Spot>>,
    function_calls: Vec<(Spot, Vec<String>)>,
    remaining: Marks,
}

/// What only the rules of SPEC-20261201-home-scan-remaining-misses read, apart from every
/// collection of the other rules: their resolver call list, which is handed in before the scan,
/// the uses that only they count, the renamed imports as lines, the home-function joins, the
/// folder passes, the method writes with the function that holds each and the functions that
/// start a process.
#[derive(Default)]
struct Marks {
    own: Vec<Named>,
    calls: BTreeMap<Key, usize>,
    renamed: Vec<String>,
    joins: BTreeMap<Key, usize>,
    passes: BTreeMap<Key, usize>,
    method_writes: Vec<(Key, &'static str)>,
    process_starts: BTreeSet<Key>,
}

/// Where a token of product code stands: the function that holds it (for a signature, the
/// function it declares), the inline modules around it, whether it is part of a signature or
/// of a `use`, and whether it is the `{` that opens a function body.
struct At {
    function: String,
    modules: Vec<String>,
    signature: bool,
    in_use: bool,
    opens_body: bool,
}

/// Where a path is written: the file, the whole module and the function.
struct Spot {
    file: String,
    module: Vec<String>,
    function: String,
}

/// A `const` or `static` of product code, with its value when that is a string or a path.
struct Constant {
    spot: Spot,
    name: String,
    value: Option<Value>,
}

enum Value {
    Text(String),
    Path(Vec<String>),
}

fn spot(file: &str, place: &At) -> Spot {
    let outer = module_of(file).into_iter().map(str::to_string);
    Spot {
        file: file.to_string(),
        module: outer.chain(place.modules.iter().cloned()).collect(),
        function: place.function.clone(),
    }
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
/// file `definer`.
fn names_module<'a>(segments: &[&'a str], here: &[&'a str], definer: &'a str) -> bool {
    names_path(segments, here, &module_of(definer))
}

/// Whether the module path `segments`, written inside the module `here`, names the module
/// `target`: from `super` or `self`, from the crate root, or by the end of its path.
fn names_path<'a>(segments: &[&'a str], here: &[&'a str], target: &[&'a str]) -> bool {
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

/// Whether the module path `segments`, written at `here`, names the module that holds `target`.
fn names_from(segments: &[String], here: &Spot, target: &Spot) -> bool {
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let inside: Vec<&str> = here.module.iter().map(String::as_str).collect();
    let target: Vec<&str> = target.module.iter().map(String::as_str).collect();
    names_path(&segments, &inside, &target)
}

/// How one leaf of a `use` tree brings its path in: under its last name, under the name after
/// `as`, or every name below it.
#[derive(Clone, Copy, PartialEq)]
enum Leaf<'a> {
    Name,
    Renamed(&'a str),
    Glob,
}

/// Reads the `use` tree that starts at token `i` below `prefix` into `out`, one path for each
/// name it brings in, and answers the token after the tree. Renamed names and globs are left out.
fn use_paths<'a>(
    list: &'a [(Token, bool)],
    i: usize,
    prefix: &[&'a str],
    out: &mut Vec<Vec<&'a str>>,
) -> usize {
    let mut leaves = Vec::new();
    let next = use_tree(list, i, prefix, &mut leaves);
    let named = leaves.into_iter().filter(|(_, leaf)| *leaf == Leaf::Name);
    out.extend(named.map(|(path, _)| path));
    next
}

/// Reads the same tree into `out`, one path for each of its leaves of any kind.
fn use_tree<'a>(
    list: &'a [(Token, bool)],
    mut i: usize,
    prefix: &[&'a str],
    out: &mut Vec<(Vec<&'a str>, Leaf<'a>)>,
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
            let next = use_tree(list, i, &path, out);
            if next == i && !mark(i, ',') {
                break;
            }
            i = if mark(next, ',') { next + 1 } else { next };
        }
        i + 1
    } else if mark(i, '*') {
        out.push((path, Leaf::Glob));
        i + 1
    } else if matches!(list.get(i), Some((Token::Word(w), _)) if w == "as") {
        if let Some((Token::Word(alias), _)) = list.get(i + 1) {
            out.push((path, Leaf::Renamed(alias)));
        }
        i + 2
    } else {
        out.push((path, Leaf::Name));
        i
    }
}

/// The first token from `from` outside every bracket opened after it that `ends` accepts, or a
/// bracket that closes one opened before `from`; the length of the list when there is none.
fn first_outside(list: &[(Token, bool)], from: usize, ends: impl Fn(&Token) -> bool) -> usize {
    let mut depth = 0i32;
    for (j, (token, _)) in list.iter().enumerate().skip(from) {
        if depth == 0 && ends(token) {
            return j;
        }
        match token {
            Token::Mark('(' | '[' | '{') => depth += 1,
            Token::Mark(')' | ']' | '}') if depth == 0 => return j,
            Token::Mark(')' | ']' | '}') => depth -= 1,
            _ => {}
        }
    }
    list.len()
}

/// The `}` that closes the block opened by the first `{` from `from` that no other bracket holds.
fn block_end(list: &[(Token, bool)], from: usize) -> usize {
    let open = first_outside(list, from, |t| *t == Token::Mark('{'));
    first_outside(list, open + 1, |_| false)
}

/// The first and the last token of the innermost block that holds token `i`.
fn enclosing_block(list: &[(Token, bool)], i: usize) -> (usize, usize) {
    let mut depth = 0i32;
    for j in (0..i).rev() {
        match list[j].0 {
            Token::Mark('}') => depth += 1,
            Token::Mark('{') if depth == 0 => {
                return (j, first_outside(list, j + 1, |_| false));
            }
            Token::Mark('{') => depth -= 1,
            _ => {}
        }
    }
    (0, list.len())
}

/// The names each function binds itself, as (function, name): its parameters and the words of its
/// `let`, `for`, closure and `match` arm patterns. Each comes with the token spans in which a
/// binding of it may hold: the body for a parameter, the whole surrounding block for a `let`, the
/// block it opens for an `if let`, a `while let` and a `for`, and the body for a closure or an
/// arm, each with its pattern.
fn bound_names<'a>(
    list: &'a [(Token, bool)],
    at: &'a [Option<At>],
) -> BTreeMap<(&'a str, &'a str), Vec<(usize, usize)>> {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    let any = |i: usize, marks: &str| matches!(list.get(i), Some((Token::Mark(m), _)) if marks.contains(*m));
    // The end of the expression that starts at `from`; one with a return type is a block.
    let body_end = |from: usize| {
        if mark(from, '{') {
            block_end(list, from)
        } else if mark(from, '-') && mark(from + 1, '>') {
            block_end(list, from + 2)
        } else {
            first_outside(list, from, |t| matches!(t, Token::Mark(',' | ';')))
        }
    };
    let mut out: BTreeMap<(&str, &str), Vec<(usize, usize)>> = BTreeMap::new();
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        let mut bind = |j: usize, span: (usize, usize)| {
            if !word(j).is_empty() {
                let key = (place.function.as_str(), word(j));
                let spans = out.entry(key).or_default();
                // A segment before `::` is part of a path, never a binding: it holds in no block.
                if !(mark(j + 1, ':') && mark(j + 2, ':')) {
                    spans.push(span);
                }
            }
        };
        if place.signature && mark(i + 1, ':') && !mark(i + 2, ':') {
            let body = (i..at.len()).find(|&j| at[j].as_ref().is_some_and(|a| a.opens_body));
            bind(
                i,
                (i, body.map_or(list.len(), |open| block_end(list, open))),
            );
        }
        // A `let` pattern ends at its `=`, a `for` pattern at `in`.
        if matches!(word(i), "let" | "for") {
            let mut depth = 0i32;
            let mut stop = i + 1;
            while stop < list.len() {
                if any(stop, "([") {
                    depth += 1;
                } else if any(stop, ")]") {
                    depth -= 1;
                }
                let end = if word(i) == "let" {
                    depth == 0 && any(stop, "=;")
                } else {
                    word(stop) == "in" || any(stop, "{;")
                };
                if end {
                    break;
                }
                stop += 1;
            }
            let conditional = i >= 1 && (matches!(word(i - 1), "if" | "while") || mark(i - 1, '&'));
            let span = if word(i) == "for" {
                (i, block_end(list, stop))
            } else if conditional {
                // The `=` of a struct pattern's `let` stands after its braces.
                let equals = first_outside(list, i + 1, |t| *t == Token::Mark('='));
                (i, block_end(list, equals))
            } else {
                enclosing_block(list, i)
            };
            for j in i + 1..stop {
                bind(j, span);
            }
        }
        // The parameters of a closure.
        if mark(i, '|') && i >= 1 && (any(i - 1, "(,={;>") || word(i - 1) == "move") {
            let close = first_outside(list, i + 1, |t| *t == Token::Mark('|'));
            let span = (i, body_end(close + 1));
            for j in i + 1..list.len() {
                if any(j, "|{;") {
                    break;
                }
                bind(j, span);
            }
        }
        // The pattern of a `match` arm, read back from its `=>`.
        if mark(i, '=') && mark(i + 1, '>') {
            let end = body_end(i + 2);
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
                bind(j, (j, end));
            }
        }
    }
    out
}

/// Whether token `i` follows the parameters of a closure none of which is the word at `i`: with a
/// terminator after it, the closure's whole body is a name from outside the closure.
fn is_closure_body(list: &[(Token, bool)], i: usize) -> bool {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    let any = |i: usize, marks: &str| matches!(list.get(i), Some((Token::Mark(m), _)) if marks.contains(*m));
    if i < 2 || !mark(i - 1, '|') {
        return false;
    }
    // Read back to the `|` that opens the parameters.
    let mut depth = 0i32;
    for open in (0..i - 1).rev() {
        if depth == 0 && mark(open, '|') {
            let opens = open >= 1
                && (any(open - 1, "(,={;>[&:}|") || matches!(word(open - 1), "move" | "return"));
            return opens && (open + 1..i - 1).all(|j| word(j) != word(i));
        }
        if any(open, ")]}") {
            depth += 1;
        } else if any(open, "([{") {
            depth -= 1;
        }
        if depth < 0 || depth == 0 && mark(open, ';') {
            break;
        }
    }
    false
}

/// Counts the uses of the functions of `RESOLVER_CALLS` in one file: a call, or the function
/// passed on as a value, by a module path, by `Self` or `super`, or by the bare name in the
/// defining file and in a file that imports it. A call the earlier rule counts is left to it. A
/// bare name that stands as a value only a later rule counts goes to the later uses, and so does
/// every such use of a function of `LATER_RESOLVER_CALLS`. What neither counts goes to the rules
/// of SPEC-20261201-home-scan-remaining-misses: a use of a function of their list, and a use a
/// bare import would count of a function that a glob import brings into a file that defines no
/// function of that name. One name is counted once.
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
    let own = found.remaining.own.clone();
    let defined: BTreeSet<&str> = at
        .iter()
        .flatten()
        .filter(|place| place.opens_body)
        .map(|place| place.function.as_str())
        .collect();
    let mut imported: BTreeSet<(&str, &str)> = BTreeSet::new();
    // The functions of the two earlier lists that a glob import brings in.
    let mut globbed: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        if word(i) != "use" {
            continue;
        }
        let mut leaves = Vec::new();
        use_tree(list, i + 1, &[], &mut leaves);
        let inside = here(place);
        let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
        let earlier = || RESOLVER_CALLS.into_iter().chain(LATER_RESOLVER_CALLS);
        for (path, leaf) in leaves {
            if leaf == Leaf::Glob {
                globbed.extend(earlier().filter(|&(definer, name)| {
                    !defined.contains(name) && names_module(&path, &inside, definer)
                }));
            }
            let Some((last, module)) = path.split_last() else {
                continue;
            };
            if leaf != Leaf::Name {
                continue;
            }
            for (definer, name) in earlier().chain(own.iter().copied()) {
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
        let mut either = RESOLVER_CALLS
            .iter()
            .chain(&LATER_RESOLVER_CALLS)
            .chain(&own);
        // A name followed by `::` is a module or a type on the way to another name.
        if place.in_use
            || !either.any(|(_, name)| *name == used)
            || (mark(i + 1, ':') && mark(i + 2, ':'))
        {
            continue;
        }
        let call = mark(i + 1, '(');
        let mut segments: Vec<&str> = Vec::new();
        let mut j = i;
        while j >= 3 && mark(j - 1, ':') && mark(j - 2, ':') && !word(j - 3).is_empty() {
            segments.insert(0, word(j - 3));
            j -= 3;
        }
        // How the functions of one list take this name: as a call or a passed value, which the
        // newer rule counts for `RESOLVER_CALLS`, or only as a value of a later rule.
        let taken = |calls: &[(&str, &str)], imports: &BTreeSet<(&str, &str)>| -> (bool, bool) {
            let mut listed = calls.iter().filter(|(_, name)| *name == used);
            if segments.is_empty() {
                // `.name` is a method or a field (`..name` is not), `>::name` an item of a type.
                let method = i >= 1 && mark(i - 1, '.') && !(i >= 2 && mark(i - 2, '.'));
                let of_a_type = i >= 2 && mark(i - 1, ':') && mark(i - 2, ':');
                // The tokens a value stands between: an argument, an item, the right side of
                // `=`, a struct field, the value of a block or of a `match` arm.
                let arm = i >= 2 && mark(i - 1, '>') && mark(i - 2, '=');
                let ends = any(i + 1, "),;]}");
                let stands = !place.signature && i >= 1 && (any(i - 1, "(,=[&:{;}") || arm) && ends;
                let spans = bound.get(&(place.function.as_str(), used));
                let passed = stands && spans.is_none();
                let named = !method
                    && !of_a_type
                    && listed.any(|key| key.0 == file || imports.contains(key));
                // The values only a later rule counts: after `return`, before `as`, as the whole
                // body of a closure, and in a function that binds the name, outside every block
                // of a binding of it. Inside such a block the name is the local value.
                let cast = word(i + 1) == "as";
                let value = stands && spans.is_some()
                    || !place.signature
                        && (cast
                            || i >= 1 && word(i - 1) == "return" && ends
                            || ends && is_closure_body(list, i));
                let local =
                    spans.is_some_and(|spans| spans.iter().any(|&(from, to)| from <= i && i <= to));
                (named && (call || passed), named && value && !local)
            } else if segments == ["Self"] {
                (listed.any(|(definer, _)| *definer == file), false)
            } else {
                let inside = here(place);
                let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
                let earlier = call
                    && ROOT_CALLS
                        .iter()
                        .any(|(module, name)| *name == used && segments.last() == Some(module));
                let qualified =
                    listed.any(|(definer, _)| names_module(&segments, &inside, definer));
                (!earlier && qualified, false)
            }
        };
        let (counted, value) = taken(&RESOLVER_CALLS, &imported);
        let takes = |calls: &[(&str, &str)], imports: &BTreeSet<(&str, &str)>| {
            let (counted, value) = taken(calls, imports);
            counted || value
        };
        // A function of the later list is a later use however it is taken.
        let forwarded = || takes(&LATER_RESOLVER_CALLS, &imported);
        let remaining = || {
            takes(&own, &imported)
                || takes(&RESOLVER_CALLS, &globbed)
                || takes(&LATER_RESOLVER_CALLS, &globbed)
        };
        let key = || (file.to_string(), place.function.clone());
        if counted {
            *found.calls.entry(key()).or_insert(0) += 1;
        } else if value || forwarded() {
            *found.later_calls.entry(key()).or_insert(0) += 1;
        } else if remaining() {
            *found.remaining.calls.entry(key()).or_insert(0) += 1;
        }
    }
}

/// The value written from token `i` to a `;`: a string, or a path, each with or without `&`.
fn value_at(list: &[(Token, bool)], mut i: usize) -> Option<Value> {
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    if mark(i, '&') {
        i += 1;
    }
    let mut path = Vec::new();
    loop {
        match list.get(i) {
            Some((Token::Text(text), _)) if path.is_empty() && mark(i + 1, ';') => {
                return Some(Value::Text(text.clone()));
            }
            Some((Token::Word(w), _)) => path.push(w.clone()),
            _ => return None,
        }
        if mark(i + 1, ';') {
            return Some(Value::Path(path));
        }
        if !(mark(i + 1, ':') && mark(i + 2, ':')) {
            return None;
        }
        i += 3;
    }
}

/// A name that a `let` holds: from the end of the statement to the end of its block, with the
/// path it is bound to when its value is one.
struct Held<'a> {
    function: &'a str,
    name: &'a str,
    from: usize,
    to: usize,
    path: Option<Vec<String>>,
}

/// Records what the later join rule reads in one file: its constants and statics, its imports, and
/// for each join of `joins`, given as the token of `join` and the `)` that closes it, the paths its
/// arguments name. A bare name that a `let` of the same function holds at that point stands for
/// the path the `let` is bound to, and for nothing when it is bound to something else.
fn alias_sources(
    file: &str,
    list: &[(Token, bool)],
    at: &[Option<At>],
    joins: &[(usize, usize)],
    found: &mut Found,
) {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    let mut lets: Vec<Held> = Vec::new();
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        if word(i) == "use" {
            let mut paths = Vec::new();
            use_paths(list, i + 1, &[], &mut paths);
            for path in paths {
                let path = path.into_iter().map(str::to_string).collect();
                found.imports.push((spot(file, place), path));
            }
        }
        let name = i + 1 + usize::from(word(i + 1) == "mut");
        let typed = mark(name + 1, ':') && !mark(name + 2, ':');
        if matches!(word(i), "const" | "static") && !word(name).is_empty() && typed {
            let equals = first_outside(list, name + 2, |t| matches!(t, Token::Mark('=' | ';')));
            let value = mark(equals, '=').then(|| value_at(list, equals + 1));
            found.constants.push(Constant {
                spot: spot(file, place),
                name: word(name).to_string(),
                value: value.flatten(),
            });
        }
        if word(i) == "let" {
            let stop = first_outside(list, i + 1, |t| matches!(t, Token::Mark('=' | ';')));
            let end = enclosing_block(list, i).1;
            // The binding holds from the end of the statement: its value may name the one before.
            let from = first_outside(list, i + 1, |t| matches!(t, Token::Mark(';' | '{')));
            // Only `let name` and `let name: Type` bind the name to the whole value.
            let single = typed || name + 1 == stop;
            for j in (i + 1..stop).filter(|&j| !word(j).is_empty()) {
                let value = match value_at(list, stop + 1) {
                    Some(Value::Path(path)) if single && j == name => Some(path),
                    _ => None,
                };
                lets.push(Held {
                    function: place.function.as_str(),
                    name: word(j),
                    from,
                    to: end,
                    path: value,
                });
            }
        }
    }
    for &(join, close) in joins {
        let Some(place) = &at[join] else { continue };
        let mut paths = Vec::new();
        for i in join + 2..close {
            // A method or a field, a module on the way to a name, a call, a macro and the name of
            // a struct field are no value.
            let member = mark(i - 1, '.') && !mark(i - 2, '.');
            let called = mark(i + 1, '(') || mark(i + 1, '!') && !mark(i + 2, '=');
            if word(i).is_empty() || member || called || mark(i + 1, ':') {
                continue;
            }
            let mut path = vec![word(i).to_string()];
            let mut j = i;
            while j >= 3 && mark(j - 1, ':') && mark(j - 2, ':') && !word(j - 3).is_empty() {
                path.insert(0, word(j - 3).to_string());
                j -= 3;
            }
            let held = lets.iter().rev().find(|held| {
                path.len() == 1
                    && held.function == place.function
                    && held.name == word(i)
                    && held.from < i
                    && i < held.to
            });
            match held {
                Some(held) => paths.extend(held.path.clone()),
                None => paths.push(path),
            }
        }
        found.alias_joins.push((spot(file, place), paths));
    }
}

/// Whether `path`, written at `from`, names a constant or static whose value spells the state
/// folder or ends at a name of `FOLDER_NAMES`, itself or through another constant. A bare name is
/// one of the function, else of the module, else an import of the file. `seen` holds the
/// constants already followed.
fn names_state_folder(
    found: &Found,
    from: &Spot,
    path: &[String],
    seen: &mut BTreeSet<usize>,
) -> bool {
    let Some((name, segments)) = path.split_last() else {
        return false;
    };
    // A name the earlier rules take for the state folder stands for it wherever it is defined.
    // A join that spells it is theirs, so a path that reaches it here comes through an alias.
    if FOLDER_NAMES.contains(&name.as_str()) {
        return true;
    }
    let matching = |wanted: &dyn Fn(&Spot) -> bool| -> Vec<usize> {
        (0..found.constants.len())
            .filter(|&i| found.constants[i].name == *name && wanted(&found.constants[i].spot))
            .collect()
    };
    // The module level constants that the module path `segments`, written at `here`, names.
    let of_module = |segments: &[String], here: &Spot| {
        matching(&|c| c.function == "<file>" && names_from(segments, here, c))
    };
    let near = |function: &str| {
        matching(&|c| c.file == from.file && c.module == from.module && c.function == function)
    };
    let mut candidates = if segments.is_empty() {
        near(&from.function)
    } else if segments == ["Self"] {
        matching(&|c| c.file == from.file && c.function == "<file>")
    } else {
        of_module(segments, from)
    };
    if segments.is_empty() && candidates.is_empty() {
        candidates = near("<file>");
    }
    if segments.is_empty() && candidates.is_empty() {
        for (here, import) in found.imports.iter().filter(|(s, _)| s.file == from.file) {
            match import.split_last() {
                Some((last, module)) if last == name && !module.is_empty() => {
                    candidates.extend(of_module(module, here));
                }
                _ => {}
            }
        }
    }
    candidates.into_iter().any(|i| {
        seen.insert(i)
            && match &found.constants[i].value {
                Some(Value::Text(text)) => spells_state_folder(text),
                Some(Value::Path(next)) => {
                    names_state_folder(found, &found.constants[i].spot, next, seen)
                }
                None => false,
            }
    })
}

/// How many joins of each function have an argument that names a state folder constant.
fn state_folder_alias_joins(found: &Found) -> BTreeMap<Key, usize> {
    let mut joins = BTreeMap::new();
    for (from, paths) in &found.alias_joins {
        let named =
            |path: &Vec<String>| names_state_folder(found, from, path, &mut BTreeSet::new());
        if paths.iter().any(named) {
            let key = (from.file.clone(), from.function.clone());
            *joins.entry(key).or_insert(0) += 1;
        }
    }
    joins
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

/// The token after the name at `i`, or after its turbofish; the `>` of a `->` closes nothing.
fn after_name(list: &[(Token, bool)], i: usize) -> usize {
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    let mut next = i + 1;
    if mark(next, ':') && mark(next + 1, ':') && mark(next + 2, '<') {
        let mut depth = 0i32;
        next += 2;
        while next < list.len() {
            if mark(next, '<') {
                depth += 1;
            } else if mark(next, '>') && !mark(next - 1, '-') {
                depth -= 1;
            }
            next += 1;
            if depth == 0 {
                break;
            }
        }
    }
    next
}

/// Records what the helper write rule follows in one file: where each function with a body is
/// defined, and each call as the path before its `(`, with or without a turbofish. A method, an
/// item spelled `>::`, a macro and a name of a signature or of a `use` are no call.
fn function_calls(file: &str, list: &[(Token, bool)], at: &[Option<At>], found: &mut Found) {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        if place.opens_body {
            let named = found.definitions.entry(place.function.clone());
            named.or_default().push(spot(file, place));
        }
        if place.signature || place.in_use || word(i).is_empty() {
            continue;
        }
        if !mark(after_name(list, i), '(') {
            continue;
        }
        let mut path = vec![word(i).to_string()];
        let mut j = i;
        while j >= 3 && mark(j - 1, ':') && mark(j - 2, ':') && !word(j - 3).is_empty() {
            path.insert(0, word(j - 3).to_string());
            j -= 3;
        }
        // `.name` is a method (`..name` is not).
        let method = j >= 1 && mark(j - 1, '.') && !(j >= 2 && mark(j - 2, '.'));
        let of_a_type = j >= 3 && mark(j - 1, ':') && mark(j - 2, ':') && mark(j - 3, '>');
        if !method && !of_a_type {
            found.function_calls.push((spot(file, place), path));
        }
    }
}

/// The functions that a call written at `from` as `path` may name: a bare name is one of the file
/// or one that an import of the file brings in, `Self` is the file, and any other path before the
/// name is a module.
fn called(found: &Found, from: &Spot, path: &[String]) -> BTreeSet<Key> {
    let Some((name, segments)) = path.split_last() else {
        return BTreeSet::new();
    };
    let imported = |to: &Spot| {
        found.imports.iter().any(|(here, import)| {
            import.split_last().is_some_and(|(last, module)| {
                last == name && here.file == from.file && names_from(module, here, to)
            })
        })
    };
    let named = |to: &&Spot| {
        if segments.is_empty() {
            to.file == from.file || imported(to)
        } else if segments == ["Self"] {
            to.file == from.file
        } else {
            names_from(segments, from, to)
        }
    };
    found
        .definitions
        .get(name)
        .into_iter()
        .flatten()
        .filter(named)
        .map(|to| (to.file.clone(), name.clone()))
        .collect()
}

/// The calls of product code as (caller, callee), which the walk of the helper write rule
/// follows.
fn call_edges(found: &Found) -> BTreeSet<(Key, Key)> {
    let mut edges: BTreeSet<(Key, Key)> = BTreeSet::new();
    for (from, path) in &found.function_calls {
        let caller = (from.file.clone(), from.function.clone());
        let callees = called(found, from, path).into_iter();
        edges.extend(callees.map(|callee| (caller.clone(), callee)));
    }
    edges
}

/// The pairs of the helper write rule: each function of `reading` with each function it calls that
/// is one of `writers` or reaches one through its own calls. The rule's own writers are the
/// functions that hold a standard-library write.
fn helper_write_pairs<'a>(
    edges: &'a BTreeSet<(Key, Key)>,
    reading: &BTreeSet<Key>,
    writers: impl Iterator<Item = &'a Key>,
) -> BTreeSet<(Key, Key)> {
    // A caller of a function that reaches a write reaches it too. The set only grows, so the
    // passes end, with call cycles as without them.
    let mut writing: BTreeSet<&Key> = writers.collect();
    loop {
        let known = writing.len();
        for (caller, callee) in edges {
            if writing.contains(callee) {
                writing.insert(caller);
            }
        }
        if writing.len() == known {
            break;
        }
    }
    edges
        .iter()
        .filter(|(caller, callee)| reading.contains(caller) && writing.contains(callee))
        .cloned()
        .collect()
}

/// The method names whose call in a `Read` function is a write of the remaining rules (D-1 of
/// SPEC-20261201-home-scan-remaining-misses). Besides them `.create` is one in a function that
/// uses `DirBuilder`.
const METHOD_WRITES: [&str; 14] = [
    "write_all",
    "write_fmt",
    "set_len",
    "set_permissions",
    "persist",
    "persist_noclobber",
    "save",
    "open_with",
    "create_dir",
    "create_dir_all",
    "rename",
    "remove_file",
    "remove_dir",
    "remove_dir_all",
];

/// Words that may stand before a `(` and are no callee.
const NOT_CALLEES: [&str; 14] = [
    "as", "break", "else", "fn", "for", "if", "in", "let", "match", "move", "mut", "ref", "return",
    "while",
];

/// Records what only the rules of SPEC-20261201-home-scan-remaining-misses read in one file,
/// beside the uses `resolver_calls` hands them: the renamed imports, the method writes, the
/// process starts, the home-function joins among `joins` (the token `join` of each state folder
/// join that no other rule counts) and the folder passes.
fn remaining_marks(
    file: &str,
    list: &[(Token, bool)],
    at: &[Option<At>],
    joins: &[usize],
    found: &mut Found,
) {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    // `.name` is a method (`..name` is not).
    let member = |i: usize| i >= 1 && mark(i - 1, '.') && !(i >= 2 && mark(i - 2, '.'));
    // The functions that use `DirBuilder`, in the signature or the body.
    let building: BTreeSet<&str> = (0..list.len())
        .filter(|&i| word(i) == "DirBuilder")
        .filter_map(|i| at[i].as_ref().map(|place| place.function.as_str()))
        .collect();
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        let key = || (file.to_string(), place.function.clone());
        if word(i) == "use" {
            let mut leaves = Vec::new();
            use_tree(list, i + 1, &[], &mut leaves);
            let inside = spot(file, place).module;
            let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
            for (mut path, leaf) in leaves {
                let Leaf::Renamed(alias) = leaf else { continue };
                if path.last() == Some(&"self") {
                    path.pop();
                }
                // `as _` brings in no name.
                if alias != "_" && names_listed(&path, &inside, &found.remaining.own) {
                    let path = path.join("::");
                    let line = format!("renamed import in {file}: {path} as {alias}");
                    found.remaining.renamed.push(line);
                }
            }
        }
        if member(i) && mark(after_name(list, i), '(') {
            let listed = METHOD_WRITES.into_iter().find(|&m| m == word(i));
            let builds = word(i) == "create" && building.contains(place.function.as_str());
            if let Some(method) = listed.or(builds.then_some("create")) {
                found.remaining.method_writes.push((key(), method));
            }
        }
        // `Command::new` called by that path, with any modules before it.
        if word(i) == "Command"
            && mark(i + 1, ':')
            && mark(i + 2, ':')
            && word(i + 3) == "new"
            && mark(after_name(list, i + 3), '(')
        {
            found.remaining.process_starts.insert(key());
        }
    }
    let bodies = function_spans(list, at);
    for &join in joins {
        // The innermost function that holds the join.
        let holder = bodies
            .iter()
            .filter(|&&(from, to)| from <= join && join <= to)
            .max_by_key(|&&(from, _)| from);
        let (Some(&(from, to)), Some(place)) = (holder, &at[join]) else {
            continue;
        };
        let home = |text: &str| text.to_lowercase().contains("home");
        let named = home(&place.function)
            || (from..=to.min(list.len() - 1)).any(|i| {
                at[i].is_some() && matches!(&list[i].0, Token::Word(t) | Token::Text(t) if home(t))
            });
        if named {
            let key = (file.to_string(), place.function.clone());
            *found.remaining.joins.entry(key).or_insert(0) += 1;
        }
    }
    folder_passes(file, list, at, found);
}

/// Whether `path`, written inside the module `inside`, is a function of `ROOT_CALLS` or of a
/// resolver call list, `own` included, or a module that holds one.
fn names_listed(path: &[&str], inside: &[&str], own: &[Named]) -> bool {
    let split = path.split_last();
    let root = ROOT_CALLS.iter().any(|&(module, name)| {
        names_path(path, inside, &[module])
            || split.is_some_and(|(last, before)| {
                *last == name && names_path(before, inside, &[module])
            })
    });
    root || RESOLVER_CALLS
        .iter()
        .chain(&LATER_RESOLVER_CALLS)
        .chain(own)
        .any(|&(definer, name)| {
            names_module(path, inside, definer)
                || split.is_some_and(|(last, before)| {
                    *last == name && names_module(before, inside, definer)
                })
        })
}

/// The first and the last token of each function with a body: from the token after its name to the
/// `}` that closes it.
fn function_spans(list: &[(Token, bool)], at: &[Option<At>]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for (open, place) in at.iter().enumerate() {
        if !place.as_ref().is_some_and(|place| place.opens_body) {
            continue;
        }
        let mut from = open;
        while from > 0 && at[from - 1].as_ref().is_some_and(|before| before.signature) {
            from -= 1;
        }
        spans.push((from, block_end(list, open)));
    }
    spans
}

/// Counts the folder passes of one file: each call by path or bare name with an argument that
/// names the state folder and another whose last name holds `home`.
fn folder_passes(file: &str, list: &[(Token, bool)], at: &[Option<At>], found: &mut Found) {
    let word = |i: usize| match list.get(i) {
        Some((Token::Word(w), _)) => w.as_str(),
        _ => "",
    };
    let mark = |i: usize, c: char| matches!(list.get(i), Some((Token::Mark(m), _)) if *m == c);
    // The first token of a value, past `&` and `mut`.
    let value = |mut i: usize| {
        while mark(i, '&') || word(i) == "mut" {
            i += 1;
        }
        i
    };
    // Whether the tokens from `from` to before `to` are a `format!` that captures or spells the
    // state folder, and nothing else.
    let formats_folder = |from: usize, to: usize| {
        let mut i = from;
        while !word(i).is_empty() && mark(i + 1, ':') && mark(i + 2, ':') {
            i += 3;
        }
        if word(i) != "format" || !mark(i + 1, '!') {
            return false;
        }
        let close = first_outside(list, i + 3, |_| false);
        if close + 1 != to {
            return false;
        }
        let captured = match list.get(i + 3) {
            Some((Token::Text(text), _)) => {
                // A doubled brace is a brace of the text.
                let text = text.replace("{{", "");
                FOLDER_NAMES.iter().any(|name| {
                    text.contains(&format!("{{{name}}}")) || text.contains(&format!("{{{name}:"))
                })
            }
            _ => false,
        };
        captured
            || (i + 3..close).any(|j| match &list[j].0 {
                Token::Text(text) => spells_state_folder(text),
                Token::Word(name) => FOLDER_NAMES.contains(&name.as_str()),
                Token::Mark(_) => false,
            })
    };
    // The names a `let` holds, each from the end of its statement to the end of its block, with
    // whether it is bound to such a `format!`: (function, name, from, to, bound so).
    let mut lets: Vec<(&str, &str, usize, usize, bool)> = Vec::new();
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        if word(i) != "let" {
            continue;
        }
        let stop = first_outside(list, i + 1, |t| matches!(t, Token::Mark('=' | ';')));
        let end = enclosing_block(list, i).1;
        let from = first_outside(list, i + 1, |t| matches!(t, Token::Mark(';' | '{')));
        let name = i + 1 + usize::from(word(i + 1) == "mut");
        // Only `let name` and `let name: Type` bind the name to the whole value.
        let single = name + 1 == stop || mark(name + 1, ':') && !mark(name + 2, ':');
        for j in (i + 1..stop).filter(|&j| !word(j).is_empty()) {
            let bound = single && j == name && formats_folder(value(stop + 1), from);
            lets.push((place.function.as_str(), word(j), from, end, bound));
        }
    }
    for (i, place) in at.iter().enumerate() {
        let Some(place) = place else { continue };
        let open = after_name(list, i);
        if place.signature
            || place.in_use
            || word(i).is_empty()
            || NOT_CALLEES.contains(&word(i))
            || !mark(open, '(')
        {
            continue;
        }
        let mut start = i;
        while start >= 3
            && mark(start - 1, ':')
            && mark(start - 2, ':')
            && !word(start - 3).is_empty()
        {
            start -= 3;
        }
        if start >= 1 && mark(start - 1, '.') && !(start >= 2 && mark(start - 2, '.')) {
            continue;
        }
        // Whether the argument from `from` to before `to` names the state folder.
        let folder = |from: usize, to: usize| {
            let first = value(from);
            if first + 1 == to {
                if let Some((Token::Text(text), _)) = list.get(first) {
                    return spells_state_folder(text);
                }
                let held = lets.iter().rev().find(|held| {
                    held.0 == place.function
                        && held.1 == word(first)
                        && held.2 < first
                        && first < held.3
                });
                if held.is_some_and(|held| held.4) {
                    return true;
                }
            }
            let mut last = first;
            while mark(last + 1, ':') && mark(last + 2, ':') && !word(last + 3).is_empty() {
                last += 3;
            }
            (last + 1 == to && FOLDER_NAMES.contains(&word(last))) || formats_folder(first, to)
        };
        let (mut named, mut home) = (false, false);
        let mut from = open + 1;
        loop {
            let to = first_outside(list, from, |t| *t == Token::Mark(','));
            if from < to {
                if folder(from, to) {
                    named = true;
                } else {
                    let last = (from..to).rev().map(word).find(|w| !w.is_empty());
                    home |= last.is_some_and(|w| w.to_lowercase().contains("home"));
                }
            }
            if !mark(to, ',') {
                break;
            }
            from = to + 1;
        }
        if named && home {
            let key = (file.to_string(), place.function.clone());
            *found.remaining.passes.entry(key).or_insert(0) += 1;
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
    // The joins onto a home that the earlier rules do not count.
    let mut other_joins: Vec<(usize, usize)> = Vec::new();
    // The state folder joins that neither they nor the call result rule count.
    let mut uncounted_joins: Vec<usize> = Vec::new();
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
            opens_body: false,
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
                } else if hit {
                    uncounted_joins.push(i);
                } else if on_name {
                    other_joins.push((i, j));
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
                        if let Some(place) = at[i].as_mut() {
                            place.opens_body = true;
                        }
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
    alias_sources(file, &list, &at, &other_joins, found);
    function_calls(file, &list, &at, found);
    remaining_marks(file, &list, &at, &uncounted_joins, found);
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
            Class::Read | Class::WayOut | Class::Resolver if note.is_empty() => {
                lines.push(format!("{file} fn {function}: no reason given"));
            }
            Class::Unknown => lines.push(format!("{file} fn {function}: not read yet")),
            _ => {}
        }
    }
    lines
}

/// The tables of the later rules: for each function, the uses that only a later rule counts and
/// what it does about the check, under the class rules of the rows. No other row or line holds
/// such a use, and a line here holds nothing else, so the judgements of the earlier and the newer
/// rules do not read these tables. `exceptions` is the exception list of the helper write rule.
#[derive(Clone, Copy, Default)]
struct LaterRows<'a> {
    calls: &'a [Row],
    joins: &'a [Row],
    exceptions: &'a [HelperException],
}

/// The differences with the newer rules observed, whatever the checked-in switch says.
fn differences(files: &[(String, String)], rows: &[Row], call_rows: &[Row], floor: usize) -> Lines {
    differences_under(files, rows, call_rows, floor, false)
}

/// The differences with no line in a table of the later rules.
fn differences_under(
    files: &[(String, String)],
    rows: &[Row],
    call_rows: &[Row],
    floor: usize,
    enforced: bool,
) -> Lines {
    differences_with(
        files,
        rows,
        call_rows,
        LaterRows::default(),
        floor,
        enforced,
    )
}

/// The differences between the source, the rows, the lines of the resolver call table and the
/// tables of the later rules, with the newer rules `enforced` or not. The later lines are the
/// same whatever either switch says.
fn differences_with(
    files: &[(String, String)],
    rows: &[Row],
    call_rows: &[Row],
    later_rows: LaterRows,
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
    // The later rules. Their uses and their tables are apart, so nothing above depends on them.
    // A line of a later table may stand under an entry of any table.
    entries.extend(entry_names(later_rows.calls));
    entries.extend(entry_names(later_rows.joins));
    let alias_joins = state_folder_alias_joins(&found);
    let mut later = Vec::new();
    for (kind, name, uses, table) in [
        (
            "later resolver call",
            "later resolver call table",
            &found.later_calls,
            later_rows.calls,
        ),
        (
            "state folder alias join",
            "later join table",
            &alias_joins,
            later_rows.joins,
        ),
    ] {
        let held = listed_counts(table);
        for key in surplus(uses, &held) {
            later.push(format!("unlisted {kind} in {} fn {}", key.0, key.1));
        }
        for key in surplus(&held, uses) {
            later.push(format!("listed {kind} not found in {} fn {}", key.0, key.1));
        }
        for line in class_lines(table, &entries, &found.gated) {
            later.push(format!("{name}: {line}"));
        }
    }
    // A function that a line of any table classes `Resolver` hands on a path, so its callers
    // are counted only when a resolver call list holds it.
    let off_list: BTreeSet<(&str, &str)> = [rows, call_rows, later_rows.calls, later_rows.joins]
        .into_iter()
        .flatten()
        .filter(|r| r.3 == Class::Resolver)
        .map(|r| (r.0, r.1))
        .filter(|key| !RESOLVER_CALLS.contains(key) && !LATER_RESOLVER_CALLS.contains(key))
        .collect();
    for (file, function) in off_list {
        later.push(format!(
            "Resolver function on no resolver call list: {file} fn {function}"
        ));
    }
    // A function that only a later table classes `Read`.
    let later_reading: BTreeSet<Key> = later_rows
        .calls
        .iter()
        .chain(later_rows.joins)
        .filter(|r| r.3 == Class::Read)
        .map(|r| (r.0.to_string(), r.1.to_string()))
        .filter(|key| !reading.contains(key))
        .collect();
    for (key, call) in &found.writes {
        if later_reading.contains(key) {
            later.push(format!(
                "write in a Read function: {} fn {} calls {call}",
                key.0, key.1
            ));
        }
    }
    // A write that a `Read` function of any table reaches through the functions it calls.
    let all_reading: BTreeSet<Key> = reading.union(&later_reading).cloned().collect();
    let edges = call_edges(&found);
    let writers = found.writes.iter().map(|(key, _)| key);
    let pairs = helper_write_pairs(&edges, &all_reading, writers);
    let key = |named: Named| (named.0.to_string(), named.1.to_string());
    let excepted: BTreeSet<(Key, Key)> = later_rows
        .exceptions
        .iter()
        .map(|&(caller, callee, _)| (key(caller), key(callee)))
        .collect();
    for ((file, function), (to_file, to)) in pairs.difference(&excepted) {
        later.push(format!(
            "helper write in a Read function: {file} fn {function} calls {to_file} fn {to}"
        ));
    }
    for &(caller, callee, reason) in later_rows.exceptions {
        let fault = if !pairs.contains(&(key(caller), key(callee))) {
            "matching no pair"
        } else if reason.is_empty() {
            "with no reason"
        } else {
            continue;
        };
        later.push(format!(
            "helper write exception {fault}: {} fn {} calls {} fn {}",
            caller.0, caller.1, callee.0, callee.1
        ));
    }
    Lines {
        earlier: lines,
        newer,
        later,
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
    later: LaterRows,
    floor: usize,
) -> Judged {
    let lines = differences_with(files, rows, call_rows, later, floor, NEW_RULES_ENFORCED);
    judge_lines(&lines, NEW_RULES_ENFORCED, LATER_RULES_ENFORCED)
}

/// Whether the lines of the rules of SPEC-20261201-home-scan-remaining-misses fail the run. Off
/// until a recorded decision turns it on (its REQ-25, D-5): they are only printed (observe).
const REMAINING_RULES_ENFORCED: bool = false;

/// What the rules of SPEC-20261201-home-scan-remaining-misses are handed: their own resolver call
/// list, tables and lists. No other rule reads them (its D-6).
#[derive(Clone, Copy, Default)]
struct RemainingRows<'a> {
    /// The resolver call list: the functions whose uses only these rules count.
    resolvers: &'a [Named],
    /// The call table: the glob uses and the uses of a function of `resolvers`.
    calls: &'a [Row],
    /// The join table: the home-function joins.
    joins: &'a [Row],
    /// The pass table: the folder passes.
    passes: &'a [Row],
    /// The home-function joins that are on no HOME.
    non_home_joins: &'a [CountedEntry],
    /// The process start list.
    process_starts: &'a [CountedEntry],
    /// The method write exception list.
    method_exceptions: &'a [HelperException],
}

/// The method write lines: each method write in the body of a function of `reading`, and each pair
/// of one with a function it calls that holds or reaches a standard-library write or a method
/// write. A pair of the helper write rule, whose `Read` functions are `older`, is left to it. An
/// entry of `exceptions` that pairs a function with itself holds its body lines, any other entry
/// holds its pair; one that matches nothing found, or has no reason, is a line.
// @cc:careful a pair of the helper write rule is left to it, so an entry of
// `HELPER_WRITE_EXCEPTIONS` also hides a method write added below its pair (a Non-goal of
// SPEC-20261201-home-scan-remaining-misses).
fn method_write_lines(
    found: &Found,
    edges: &BTreeSet<(Key, Key)>,
    older: &BTreeSet<Key>,
    reading: &BTreeSet<Key>,
    exceptions: &[HelperException],
) -> Vec<String> {
    let standard = || found.writes.iter().map(|(key, _)| key);
    let methods = &found.remaining.method_writes;
    let helper = helper_write_pairs(edges, older, standard());
    let writers = standard().chain(methods.iter().map(|(key, _)| key));
    let reached = helper_write_pairs(edges, reading, writers);
    let pairs: BTreeSet<(Key, Key)> = reached.difference(&helper).cloned().collect();
    let key = |named: Named| (named.0.to_string(), named.1.to_string());
    let excepted: BTreeSet<(Key, Key)> = exceptions
        .iter()
        .map(|&(caller, callee, _)| (key(caller), key(callee)))
        .collect();
    // The writes in a body, each as the pair of its function with itself.
    let bodies: Vec<((Key, Key), &str)> = methods
        .iter()
        .filter(|(function, _)| reading.contains(function))
        .map(|(function, method)| ((function.clone(), function.clone()), *method))
        .collect();
    let mut lines = Vec::new();
    for (pair, method) in &bodies {
        if !excepted.contains(pair) {
            let (file, function) = &pair.0;
            lines.push(format!(
                "method write in a Read function: {file} fn {function} calls .{method}"
            ));
        }
    }
    for ((file, function), (to_file, to)) in pairs.difference(&excepted) {
        lines.push(format!(
            "remaining helper write in a Read function: {file} fn {function} calls {to_file} fn {to}"
        ));
    }
    for &(caller, callee, reason) in exceptions {
        let pair = (key(caller), key(callee));
        let matched = pairs.contains(&pair) || bodies.iter().any(|(body, _)| *body == pair);
        let fault = if !matched {
            "matching nothing found"
        } else if reason.is_empty() {
            "with no reason"
        } else {
            continue;
        };
        lines.push(format!(
            "method write exception {fault}: {} fn {} calls {} fn {}",
            caller.0, caller.1, callee.0, callee.1
        ));
    }
    lines
}

/// The process start lines: each function that calls `Command::new` and that functions of
/// `reading` reach through `edges`, itself included, with how many reach it, unless an entry of
/// `entries` names it with that count and a reason. An entry that names no such function is a
/// line.
fn process_start_lines(
    found: &Found,
    edges: &BTreeSet<(Key, Key)>,
    reading: &BTreeSet<Key>,
    entries: &[CountedEntry],
) -> Vec<String> {
    let mut callees: BTreeMap<&Key, Vec<&Key>> = BTreeMap::new();
    for (caller, callee) in edges {
        callees.entry(caller).or_default().push(callee);
    }
    // For each function that starts a process, how many functions of `reading` reach it.
    let mut counts: BTreeMap<&Key, usize> = BTreeMap::new();
    for start in reading {
        let mut reached = BTreeSet::from([start]);
        let mut next = vec![start];
        while let Some(function) = next.pop() {
            for &callee in callees.get(function).into_iter().flatten() {
                if reached.insert(callee) {
                    next.push(callee);
                }
            }
        }
        let starting = |function: &&Key| found.remaining.process_starts.contains(*function);
        for function in reached.into_iter().filter(starting) {
            *counts.entry(function).or_insert(0) += 1;
        }
    }
    let key = |named: Named| (named.0.to_string(), named.1.to_string());
    let mut lines = Vec::new();
    for (&function, &count) in &counts {
        let held = entries.iter().any(|&(named, listed, reason)| {
            key(named) == *function && listed == count && !reason.is_empty()
        });
        if !held {
            lines.push(format!(
                "process start reached from Read functions: {} fn {}, reached by {count}",
                function.0, function.1
            ));
        }
    }
    for &(named, count, _) in entries {
        if !counts.contains_key(&key(named)) {
            lines.push(format!(
                "process start entry matching no function: {} fn {}, reached by {count}",
                named.0, named.1
            ));
        }
    }
    lines
}

/// The difference lines of the rules of SPEC-20261201-home-scan-remaining-misses. They are a
/// collection of their own, apart from `Lines`, so no judgement of an earlier rule holds one.
/// The rows and the later tables say which functions are classed `Read`.
fn remaining_lines(
    files: &[(String, String)],
    rows: &[Row],
    call_rows: &[Row],
    later_rows: LaterRows,
    remaining: RemainingRows,
) -> Vec<String> {
    let mut found = Found::default();
    found.remaining.own = remaining.resolvers.to_vec();
    for (file, source) in files {
        scan(file, source, &mut found);
    }
    let marks = &found.remaining;
    let mut lines = marks.renamed.clone();
    let older = [rows, call_rows, later_rows.calls, later_rows.joins];
    let own = [remaining.calls, remaining.joins, remaining.passes];
    // A line of these tables may stand under an entry of any table.
    let entries: BTreeSet<String> = older.into_iter().chain(own).flat_map(entry_names).collect();
    let non_home: &[CountedEntry] = remaining.non_home_joins;
    for (kind, name, uses, table, beside) in [
        (
            "remaining resolver call",
            "remaining resolver call table",
            &marks.calls,
            remaining.calls,
            &[][..],
        ),
        (
            "home-function join",
            "remaining join table",
            &marks.joins,
            remaining.joins,
            non_home,
        ),
        (
            "state folder pass",
            "remaining pass table",
            &marks.passes,
            remaining.passes,
            &[][..],
        ),
    ] {
        let mut held = listed_counts(table);
        for ((file, function), count, _) in beside {
            *held
                .entry((file.to_string(), function.to_string()))
                .or_insert(0) += count;
        }
        for key in surplus(uses, &held) {
            lines.push(format!("unlisted {kind} in {} fn {}", key.0, key.1));
        }
        for key in surplus(&held, uses) {
            lines.push(format!("listed {kind} not found in {} fn {}", key.0, key.1));
        }
        for line in class_lines(table, &entries, &found.gated) {
            lines.push(format!("{name}: {line}"));
        }
    }
    for ((file, function), _, reason) in non_home {
        if reason.is_empty() {
            lines.push(format!(
                "non-HOME join entry with no reason: {file} fn {function}"
            ));
        }
    }
    // As the later rules do for their tables, with the list of these rules beside the other two.
    let off_list: BTreeSet<Named> = own
        .into_iter()
        .flatten()
        .filter(|r| r.3 == Class::Resolver)
        .map(|r| (r.0, r.1))
        .filter(|key| {
            !RESOLVER_CALLS.contains(key)
                && !LATER_RESOLVER_CALLS.contains(key)
                && !remaining.resolvers.contains(key)
        })
        .collect();
    for (file, function) in off_list {
        lines.push(format!(
            "Resolver function on no resolver call list: {file} fn {function}"
        ));
    }
    let reading = |tables: &[&[Row]]| -> BTreeSet<Key> {
        tables
            .iter()
            .copied()
            .flatten()
            .filter(|r| r.3 == Class::Read)
            .map(|r| (r.0.to_string(), r.1.to_string()))
            .collect()
    };
    let older_reading = reading(&older);
    // The functions that only a table of these rules classes `Read`: the older rules do not
    // report what they write.
    let only_own: BTreeSet<Key> = reading(&own).difference(&older_reading).cloned().collect();
    for ((file, function), call) in found.writes.iter().filter(|w| only_own.contains(&w.0)) {
        lines.push(format!(
            "write in a Read function: {file} fn {function} calls {call}"
        ));
    }
    // The rules of a `Read` function of any table: method writes, in its body or below it, and
    // the process starts it reaches. The pairs of a function that only a table of these rules
    // classes `Read` are among the former, whatever write they reach.
    let all_reading: BTreeSet<Key> = older_reading.union(&only_own).cloned().collect();
    let edges = call_edges(&found);
    lines.extend(method_write_lines(
        &found,
        &edges,
        &older_reading,
        &all_reading,
        remaining.method_exceptions,
    ));
    lines.extend(process_start_lines(
        &found,
        &edges,
        &all_reading,
        remaining.process_starts,
    ));
    lines
}

/// The run of the checked-in sources with the rules of SPEC-20261201-home-scan-remaining-misses:
/// the answer of `repository_run`, with a failure that also holds the remaining lines when their
/// switch is on, and then the remaining lines to print.
fn full_repository_run(
    files: &[(String, String)],
    rows: &[Row],
    call_rows: &[Row],
    later: LaterRows,
    remaining: RemainingRows,
    floor: usize,
) -> (Judged, Vec<String>) {
    let (result, newer, later_observed) = repository_run(files, rows, call_rows, later, floor);
    let lines = remaining_lines(files, rows, call_rows, later, remaining);
    let (remaining_result, observed) = judge_run(&[], &lines, REMAINING_RULES_ENFORCED);
    let failing: Vec<String> = [result, remaining_result]
        .into_iter()
        .filter_map(Result::err)
        .collect();
    ((judge(&failing), newer, later_observed), observed)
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
    let tables = LaterRows {
        calls: LATER_CALL_ROWS,
        joins: LATER_JOIN_ROWS,
        exceptions: HELPER_WRITE_EXCEPTIONS,
    };
    let own = RemainingRows {
        resolvers: REMAINING_RESOLVER_CALLS,
        calls: REMAINING_CALL_ROWS,
        joins: REMAINING_JOIN_ROWS,
        passes: REMAINING_PASS_ROWS,
        non_home_joins: NON_HOME_JOINS,
        process_starts: PROCESS_STARTS,
        method_exceptions: METHOD_WRITE_EXCEPTIONS,
    };
    let ((result, newer, later), remaining) =
        full_repository_run(&files, ROWS, CALL_ROWS, tables, own, FLOOR);
    for line in newer.iter().chain(&later).chain(&remaining) {
        println!("home-write-scan observe: {line}");
    }
    println!("home-write-scan observe: {} new-rule lines", newer.len());
    println!("home-write-scan observe: {} later-rule lines", later.len());
    println!(
        "home-write-scan observe: {} remaining-rule lines",
        remaining.len()
    );
    if let Err(differences) = result {
        panic!("HOME root uses differ from the rows in tests/home_write_scan.rs:\n{differences}");
    }
}

/// SPEC-20261201-install-probe-home AC-7: the install probe starts a program, so its process start
/// is held by an entry whose reason names the temporary HOME and the test that checks it, and the
/// scan of the checked-in sources reports no line for it.
#[test]
fn the_install_probe_process_start_is_held_by_its_entry() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(root, &root.join("src"), &mut files);
    let tables = LaterRows {
        calls: LATER_CALL_ROWS,
        joins: LATER_JOIN_ROWS,
        exceptions: HELPER_WRITE_EXCEPTIONS,
    };
    let own = RemainingRows {
        resolvers: REMAINING_RESOLVER_CALLS,
        calls: REMAINING_CALL_ROWS,
        joins: REMAINING_JOIN_ROWS,
        passes: REMAINING_PASS_ROWS,
        non_home_joins: NON_HOME_JOINS,
        process_starts: PROCESS_STARTS,
        method_exceptions: METHOD_WRITE_EXCEPTIONS,
    };
    let (_, remaining) = full_repository_run(&files, ROWS, CALL_ROWS, tables, own, FLOOR);
    let lines: Vec<&String> = remaining
        .iter()
        .filter(|line| line.contains("src/install.rs fn probe_args_env"))
        .collect();
    assert!(
        lines.is_empty(),
        "the scan still reports the probe: {lines:?}"
    );
    let entry = PROCESS_STARTS.iter().find(|((file, function), _, _)| {
        *file == "src/install.rs" && *function == "probe_args_env"
    });
    let Some((_, _, reason)) = entry else {
        panic!("PROCESS_STARTS has no entry for fn probe_args_env of src/install.rs");
    };
    for word in [
        "temporary HOME",
        "a_found_program_gets_a_home_of_its_own_from_every_probe",
    ] {
        assert!(reason.contains(word), "the reason lacks `{word}`: {reason}");
    }
}

/// SPEC-20261130-bundle-home-check AC-16: judged from the checked-in tables alone.
#[test]
fn bh_bundle_writers_are_entry_rows() {
    const FILE: &str = "src/user_assets.rs";
    // Each bundle writer with the entry functions of that file that reach it.
    let writers: [(&str, &[&str]); 4] = [
        ("save_manifest", &["add", "remove"]),
        ("acquire_user_lock", &["add", "remove"]),
        // `add` and `remove` call it themselves and through `reconcile_journal`.
        ("clear_journal", &["add", "remove"]),
        ("write_journal", &["add"]),
    ];
    let mut differences = Vec::new();

    for entry in ["add", "remove"] {
        let listed = ROWS
            .iter()
            .chain(CALL_ROWS)
            .any(|r| r.0 == FILE && r.1 == entry && r.3 == Class::Entry);
        if !listed {
            differences.push(format!("{FILE} fn {entry}: no row of class Entry"));
        }
    }

    // An `Under` note names one entry row, so a writer that both entries reach may name either.
    for (writer, entries) in writers {
        let allowed: Vec<String> = entries.iter().map(|e| format!("{FILE}::{e}")).collect();
        let lines: Vec<&Row> = CALL_ROWS
            .iter()
            .chain(LATER_CALL_ROWS)
            .filter(|r| r.0 == FILE && r.1 == writer)
            .collect();
        if lines.is_empty() {
            differences.push(format!("{FILE} fn {writer}: no line in a call table"));
        }
        for (_, _, _, class, note) in lines {
            if *class != Class::Under || !allowed.iter().any(|name| name == note) {
                differences.push(format!(
                    "{FILE} fn {writer}: classed {class:?} with note `{note}`, not Under {}",
                    allowed.join(" or ")
                ));
            }
        }
    }

    let exception_words = [
        "exception",
        "d-32",
        "without the check",
        "without the write check",
    ];
    for (_, function, _, _, note) in ROWS.iter().chain(CALL_ROWS).filter(|r| r.0 == FILE) {
        let lower = note.to_lowercase();
        if exception_words.iter().any(|words| lower.contains(words)) {
            differences.push(format!(
                "{FILE} fn {function}: the note speaks of an exception: `{note}`"
            ));
        }
    }

    assert!(
        differences.is_empty(),
        "the bundle rows in tests/home_write_scan.rs differ:\n{}",
        differences.join("\n")
    );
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
    let none = LaterRows::default();
    // Judged: a join that no row holds is a line of a newer rule.
    let (result, newer, later) = repository_run(&files, &[], &[], none, 0);
    let expected = if NEW_RULES_ENFORCED {
        (Err(join.clone()), Vec::new())
    } else {
        (Ok(()), vec![join.clone()])
    };
    assert_eq!((result, newer), expected);
    assert!(later.is_empty(), "{later:?}");

    // Counted: a row holds the join only with the switch on.
    let (result, newer, later) = repository_run(&files, &[read_row("joined", 1)], &[], none, 0);
    let expected = if NEW_RULES_ENFORCED {
        (Ok(()), Vec::new())
    } else {
        let missing = "listed HOME root use not found in src/demo.rs fn joined".to_string();
        (Err(missing), vec![join])
    };
    assert_eq!((result, newer), expected);
    assert!(later.is_empty(), "{later:?}");

    // A use that only a later rule counts fails or is printed as the later switch says.
    let files = planted(
        "src/demo.rs",
        "use crate::user_assets::lock_path;\nfn handed() -> Pick { return lock_path; }\n",
    );
    let handed = "unlisted later resolver call in src/demo.rs fn handed".to_string();
    let (result, newer, later) = repository_run(&files, &[], &[], none, 0);
    let expected = if LATER_RULES_ENFORCED {
        (Err(handed), Vec::new())
    } else {
        (Ok(()), vec![handed])
    };
    assert_eq!((result, later), expected);
    assert!(newer.is_empty(), "{newer:?}");
    // The run holds it with the later tables it is handed.
    let held = LaterRows {
        calls: &[read_row("handed", 1)],
        ..LaterRows::default()
    };
    let judged = repository_run(&files, &[], &[], held, 0);
    assert_eq!(judged, (Ok(()), Vec::new(), Vec::new()));
}

/// The later lines for one unlisted use of `kind` in each of `functions` of `file`, given in name
/// order and once per counted use.
fn unlisted_later(kind: &str, file: &str, functions: &[&str]) -> Vec<String> {
    functions
        .iter()
        .map(|function| format!("unlisted {kind} in {file} fn {function}"))
        .collect()
}

/// SPEC-20261201-home-scan-misses AC-3: a listed name that stands as a value after `return`,
/// before `as`, as the whole body of a closure, or outside the block of every binding of that
/// name in its function is one later resolver call. A local value inside its binding block, a
/// struct field and a pattern are none.
#[test]
fn every_value_spelling_of_a_listed_name_is_counted() {
    let kind = "later resolver call";
    // (source of one function in the defining file, its name, how many later uses it holds)
    let counted: [(&str, &str, usize); 24] = [
        // A segment of a path in a pattern or its type binds nothing.
        (
            "fn path_segment() { let chosen: lock_path::Kind = d(); return lock_path; }",
            "path_segment",
            1,
        ),
        (
            "fn closure_nested() { take(|_| |_| lock_path); }",
            "closure_nested",
            1,
        ),
        ("fn returned() -> Pick { return lock_path; }", "returned", 1),
        ("fn returned_last() -> Pick { return lock_path }", "returned_last", 1),
        ("fn returned_arm(x: u8) -> Pick { match x { 0 => return lock_path, _ => d() } }", "returned_arm", 1),
        ("fn returned_cast() -> Pick { return lock_path as Pick; }", "returned_cast", 1),
        ("fn cast() { let chosen = lock_path as Pick; }", "cast", 1),
        ("fn cast_argument() { take(1, manifest_path as Pick); }", "cast_argument", 1),
        ("fn cast_reference() { take(&lock_path as &Pick); }", "cast_reference", 1),
        ("fn closure() -> impl Fn() -> Pick { || lock_path }", "closure", 1),
        ("fn closure_argument(x: Option<u8>) { x.map(|_| lock_path); }", "closure_argument", 1),
        ("fn closure_moved() { let f = move || lock_path; }", "closure_moved", 1),
        ("fn closure_two() { take(|a, (b, c)| lock_path, 1); }", "closure_two", 1),
        ("fn closure_typed() { let f = |a: &[u8]| manifest_path; }", "closure_typed", 1),
        ("fn closure_borrowed() { take(&|_| lock_path); }", "closure_borrowed", 1),
        ("fn after_block(h: &Path) { { let lock_path = h.join(\"x\"); read(lock_path); } take(lock_path); }", "after_block", 1),
        ("fn after_if(x: Option<PathBuf>) { if let Some(lock_path) = x { read(lock_path); } else { take(lock_path); } }", "after_if", 1),
        ("fn after_while(x: &mut It) { while let Some(lock_path) = x.next() { read(lock_path); } take(lock_path); }", "after_while", 1),
        ("fn after_for(x: &[PathBuf]) { for lock_path in x { read(lock_path); } take(lock_path); }", "after_for", 1),
        ("fn after_arm(x: Option<PathBuf>) { match x { Some(lock_path) => read(lock_path), None => take(lock_path), } }", "after_arm", 1),
        ("fn after_arm_block(x: Option<PathBuf>) { match x { Some(lock_path) => { read(lock_path) } None => {} } take(lock_path); }", "after_arm_block", 1),
        ("fn after_closure(x: Option<PathBuf>) { x.map(|lock_path| read(lock_path)); take(lock_path); }", "after_closure", 1),
        ("fn after_closure_block(x: Option<PathBuf>) { x.map(|lock_path| -> u8 { read(lock_path) }); take(lock_path); }", "after_closure_block", 1),
        ("fn twice() { { let lock_path = 1; } take(lock_path); return lock_path; }", "twice", 2),
    ];
    let source: String = counted
        .iter()
        .map(|(text, ..)| format!("{text}\n"))
        .collect();
    let lines = differences(&planted("src/user_assets.rs", &source), &[], &[], 0);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    // The newer rule counts none of them, so its judgement does not move.
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    let mut functions: Vec<&str> = counted
        .iter()
        .flat_map(|(_, function, count)| std::iter::repeat_n(*function, *count))
        .collect();
    functions.sort_unstable();
    assert_eq!(
        lines.later,
        unlisted_later(kind, "src/user_assets.rs", &functions)
    );

    // A file that imports the name counts the same forms.
    let importing = "use crate::user_assets::lock_path;\nfn handed() -> Pick { return lock_path; }\nfn lazy() { take(|| lock_path); }\n";
    let lines = differences(&planted("src/demo.rs", importing), &[], &[], 0);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    assert_eq!(
        lines.later,
        unlisted_later(kind, "src/demo.rs", &["handed", "lazy"])
    );
    // Without the import the name is not the listed function.
    let elsewhere = "fn handed() -> Pick { return lock_path; }\nfn cast() { take(lock_path as Pick); }\nfn lazy() { take(|| lock_path); }\n";
    let lines = differences(&planted("src/demo.rs", elsewhere), &[], &[], 0);
    assert!(lines.later.is_empty(), "{:?}", lines.later);

    // What the newer rule counts is not counted again, and a call is the newer rule's.
    let newer = r#"
fn passed(h: Option<&Path>) { h.map(manifest_path); }
fn called(x: Option<&Path>) { x.map(|h| lock_path(h)); }
fn returned_call(h: &Path) -> PathBuf { return lock_path(h); }
fn qualified() -> Pick { return crate::user_assets::lock_path; }
fn own() { take(Self::lock_path as Pick); }
"#;
    let lines = differences(&planted("src/user_assets.rs", newer), &[], &[], 0);
    assert_eq!(lines.newer.len(), 5, "{:?}", lines.newer);
    assert!(lines.later.is_empty(), "{:?}", lines.later);

    // A local value inside its binding block, a field and a pattern.
    let local = r#"
fn local(h: &Path) -> PathBuf { let lock_path = h.join("x"); read(lock_path); return lock_path; }
fn typed(h: &Path) { let lock_path: PathBuf = h.into(); take(lock_path as Pick); }
fn nested(h: &Path) { let lock_path = h.join("x"); if h.exists() { take(|| lock_path); } }
fn param(lock_path: u8) -> u64 { lock_path as u64 }
fn param_return(lock_path: PathBuf) -> PathBuf { return lock_path; }
fn param_closure(lock_path: PathBuf) { take(|| lock_path); }
fn closure_own(x: Option<PathBuf>) { x.map(|lock_path| lock_path); }
fn closure_second(x: Pairs) { x.map(|(a, lock_path)| lock_path); }
fn closure_borrowed(x: Option<PathBuf>) { take(&|lock_path| lock_path); }
fn closure_body(x: Option<PathBuf>) { x.map(|lock_path| { take(|| lock_path); return lock_path; }); }
fn closure_chain(x: Option<PathBuf>) { x.map(|lock_path| keep(1, 2).then(lock_path)); }
fn if_let(x: Option<PathBuf>) -> PathBuf { if let Some(lock_path) = x { return lock_path; } d() }
fn let_else(x: Option<PathBuf>) -> PathBuf { let Some(lock_path) = x else { return d(); }; return lock_path; }
fn looped(x: &[PathBuf]) -> PathBuf { for lock_path in x { return lock_path; } d() }
fn arm(x: Option<PathBuf>) -> PathBuf { match x { Some(lock_path) => return lock_path, None => d() } }
fn arm_block(x: Option<PathBuf>) -> PathBuf { match x { Some(lock_path) => { read(1, 2); return lock_path; } None => d() } }
fn arm_guard(x: Option<PathBuf>) { match x { Some(lock_path) if ok(lock_path) => take(1, lock_path as Pick), None => {} } }
fn field(r: &Record) -> PathBuf { return r.lock_path; }
fn field_cast(r: &Record) { take(r.lock_path as u8); }
fn field_closure(r: &[Record]) { r.map(|r| r.lock_path); }
fn field_name() -> Record { return Record { lock_path: d() }; }
fn field_of_local(h: &Path) { { let lock_path = h.join("x"); } take(Record { lock_path: d() }); }
fn unpacked(r: Record) -> PathBuf { let Record { lock_path } = r; return lock_path; }
fn pattern_only(r: Record) { { let Record { lock_path } = r; } }
fn arm_pattern(r: Kind) { match r { Kind::A { lock_path } => {} Kind::B | Kind::C => {} } }
fn earlier_in_block(h: &Path) { take(|| lock_path); take(lock_path as Pick); let lock_path = h.join("x"); }
fn generic_before<T: Copy>(lock_path: T) -> T where T: Send { return lock_path; }
fn nested_item(lock_path: PathBuf) -> PathBuf { fn other() {} return lock_path; }
fn method(h: &Path) { take(h.lock_path() as Pick); }
fn of_a_type() { take(<Kind>::lock_path as Pick); }
fn text() { let a = "return lock_path"; /* return lock_path */ }
#[cfg(test)]
mod tests {
    fn fixture() -> Pick { return lock_path; }
}
"#;
    let lines = differences(&planted("src/user_assets.rs", local), &[], &[], 0);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    assert!(lines.later.is_empty(), "{:?}", lines.later);
}

/// SPEC-20261201-home-scan-misses AC-6: a state folder constant or static, a constant that points
/// at one, and a `let` name bound to one, joined onto a value whose name holds `home`, is one
/// later resolving use of the join. A constant of the same name with another value, a join onto a
/// project root and a join the earlier rules count are none.
#[test]
fn a_state_folder_alias_joined_onto_a_home_is_counted() {
    let state = moai_cli::state_root::MOAI_DIR;
    let names = format!(
        r#"
pub const FOLDER: &str = "{state}";
pub static BELOW: &str = "{state}/cache";
pub const AGAIN: &str = FOLDER;
pub const TWICE: &str = crate::names::AGAIN;
pub const MOAI_DIR: &str = "{state}";
pub const LOOP_A: &str = LOOP_B;
pub const LOOP_B: &str = LOOP_A;
"#
    );
    let other = r#"
pub const FOLDER: &str = "agents";
fn same_name(home: &Path) { home.join(FOLDER); }
"#;
    let third = r#"
use crate::other::FOLDER;
fn imported_other(home: &Path) { home.join(FOLDER); let name = FOLDER; home.join(name); }
"#;
    let child = r#"
use super::{FOLDER, LOOP_A};
fn from_parent(home: &Path) { home.join(FOLDER); home.join(LOOP_A); }
"#;
    let demo = format!(
        r#"
use crate::names::{{AGAIN, FOLDER, MOAI_DIR}};
const LOCAL: &str = "{state}";
static KEPT: &str = "{state}/projects";
const POINTS: &str = LOCAL;
const OTHER: &str = "{state}-backup";
fn own(home: &Path) {{ home.join(LOCAL); }}
fn own_static(user_home: &Path) {{ user_home.join(KEPT).join("x"); }}
fn imported(canonical_home: &Path) {{ canonical_home.join(FOLDER); }}
fn repointed(home: &Path) {{ home.join(POINTS); home.join(AGAIN); }}
fn qualified(home: &Path) {{ home.join(crate::names::TWICE); home.join(&names::BELOW); }}
fn aliased(home: &Path) {{ let name = crate::names::FOLDER; home.join(name); home.join(name); }}
fn aliased_local(home: &Path) {{ let name = LOCAL; (home.join(name), name.len()); }}
fn aliased_typed(home: &Path) {{ let mut name: &str = &POINTS; if x {{ home.join(&name); }} }}
fn aliased_named(home: &Path) {{ let moai = MOAI_DIR; home.join(moai); }}
fn aliased_again(home: &Path) {{ let name = other(); let name = LOCAL; home.join(name); }}
fn inside(home: &Path) {{ const HERE: &str = "{state}"; home.join(HERE); }}
fn one_join(home: &Path) {{ home.join(format!("{{}}", pick(LOCAL, POINTS))); }}
impl Kept {{
    const OWN: &str = "{state}";
    fn associated(home: &Path) {{ home.join(Self::OWN); }}
}}
// The earlier rules count these, once.
fn earlier_name(home: &Path) {{ home.join(MOAI_DIR); }}
fn earlier_mixed(home: &Path) {{ home.join(pick(HOME_STATE_DIR, LOCAL)); }}
fn earlier_text(home: &Path) {{ home.join("{state}").join("x"); }}
// None of these.
fn project(root: &Path) {{ root.join(LOCAL); let name = LOCAL; root.join(name); }}
fn longer_chain(home: &str) {{ Path::new(home).join(LOCAL); }}
fn other_value(home: &Path) {{ home.join(OTHER); home.join(other::FOLDER); }}
fn literal_let(home: &Path) {{ let name = "plain"; home.join(name); }}
fn made(home: &Path) {{ let name = LOCAL.to_string(); home.join(name); }}
fn of_another(home: &Path) {{ home.join(name); }}
fn param(home: &Path, name: &str) {{ home.join(name); }}
fn shadowed(home: &Path) {{ let name = LOCAL; let name = other(); home.join(name); }}
fn ended(home: &Path) {{ {{ let name = LOCAL; }} home.join(name); }}
fn before(home: &Path) {{ home.join(name); let name = LOCAL; }}
fn local_hides(home: &Path) {{ let FOLDER = other(); home.join(FOLDER); }}
fn field(home: &Path, x: &X) {{ let name = LOCAL; home.join(x.name); home.join(x.LOCAL); }}
fn const_of_another(home: &Path) {{ home.join(HERE); }}
fn not_an_argument(home: &Path) {{ home.join("x").join(y); read(LOCAL); }}
fn text(home: &Path) {{ let shown = "home.join(LOCAL)"; }}
#[cfg(test)]
mod tests {{
    fn fixture(home: &Path) {{ home.join(LOCAL); }}
}}
"#
    );
    let files = vec![
        ("src/demo.rs".to_string(), demo),
        ("src/names.rs".to_string(), names.clone()),
        ("src/other.rs".to_string(), other.to_string()),
        ("src/third.rs".to_string(), third.to_string()),
    ];
    let lines = differences(&files, &[], &[], 0);
    assert_eq!(
        lines.earlier,
        [
            "unlisted HOME root use in src/demo.rs fn earlier_mixed",
            "unlisted HOME root use in src/demo.rs fn earlier_name",
            "unlisted HOME root use in src/demo.rs fn earlier_text",
        ]
    );
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    let kind = "state folder alias join";
    assert_eq!(
        lines.later,
        unlisted_later(
            kind,
            "src/demo.rs",
            &[
                "aliased",
                "aliased",
                "aliased_again",
                "aliased_local",
                "aliased_named",
                "aliased_typed",
                "associated",
                "imported",
                "inside",
                "one_join",
                "own",
                "own_static",
                "qualified",
                "qualified",
                "repointed",
                "repointed"
            ]
        )
    );

    // A child module imports from its parent.
    let files = vec![
        ("src/names.rs".to_string(), names),
        ("src/names/child.rs".to_string(), child.to_string()),
    ];
    let lines = differences(&files, &[], &[], 0);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert_eq!(
        lines.later,
        unlisted_later(kind, "src/names/child.rs", &["from_parent"])
    );

    // A constant or a `let` name that points at a name the earlier rules take for the state
    // folder is an alias of it, whatever that name's value spells.
    let root = format!("pub const HOME_STATE_DIR: &str = \"{}\";\n", ".moai-cli");
    let pointing = r#"
const OLD: &str = crate::HOME_STATE_DIR;
static OLD_AGAIN: &str = OLD;
const OLD_BORROWED: &str = &HOME_STATE_DIR;
const FAR: &str = crate::elsewhere::MOAI_DIR;
fn old_const(home: &Path) { home.join(OLD); home.join(OLD_BORROWED); }
fn old_chain(home: &Path) { home.join(OLD_AGAIN); }
fn old_let(home: &Path) { let name = crate::HOME_STATE_DIR; home.join(name); }
fn old_let_bare(home: &Path) { let name = HOME_STATE_DIR; home.join(&name); }
fn old_let_of_const(home: &Path) { let name = OLD; home.join(name); }
fn old_inside(home: &Path) { const HERE: &str = HOME_STATE_DIR; home.join(HERE); }
fn old_far(home: &Path) { home.join(FAR); }
// The earlier rules count these, once.
fn old_earlier(home: &Path) { home.join(HOME_STATE_DIR); }
fn old_earlier_mixed(home: &Path) { home.join(pick(HOME_STATE_DIR, OLD)); }
// None of these.
fn old_project(root: &Path) { root.join(OLD); let name = HOME_STATE_DIR; root.join(name); }
fn old_made(home: &Path) { let name = HOME_STATE_DIR.to_string(); home.join(name); }
fn old_longer_name(home: &Path) { let name = HOME_STATE_DIRS; home.join(name); }
fn old_segment(home: &Path) { let name = HOME_STATE_DIR::OTHER; home.join(name); }
"#;
    let files = vec![
        ("src/lib.rs".to_string(), root),
        ("src/pointing.rs".to_string(), pointing.to_string()),
    ];
    let lines = differences(&files, &[], &[], 0);
    assert_eq!(
        lines.earlier,
        [
            "unlisted HOME root use in src/pointing.rs fn old_earlier",
            "unlisted HOME root use in src/pointing.rs fn old_earlier_mixed",
        ]
    );
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    assert_eq!(
        lines.later,
        unlisted_later(
            kind,
            "src/pointing.rs",
            &[
                "old_chain",
                "old_const",
                "old_const",
                "old_far",
                "old_inside",
                "old_let",
                "old_let_bare",
                "old_let_of_const",
            ]
        )
    );
}

/// SPEC-20261201-home-scan-misses REQ-9 and REQ-10: a use that only a later rule counts is held by
/// a line of its own later table and by nothing else, under the class rules of the rows.
#[test]
fn a_later_use_is_held_by_its_later_table_alone() {
    let state = moai_cli::state_root::MOAI_DIR;
    let source = format!(
        "use crate::user_assets::lock_path;\nconst LOCAL: &str = \"{state}\";\n\
         fn handed() -> Pick {{ return lock_path; }}\nfn joined(home: &Path) {{ home.join(LOCAL); }}\n"
    );
    let files = planted("src/demo.rs", &source);
    let call = "unlisted later resolver call in src/demo.rs fn handed".to_string();
    let join = "unlisted state folder alias join in src/demo.rs fn joined".to_string();
    let handed = [read_row("handed", 1)];
    let joined = [read_row("joined", 1)];
    let run = |rows: &[Row], call_rows: &[Row], calls: &[Row], joins: &[Row]| {
        let later = LaterRows {
            calls,
            joins,
            ..LaterRows::default()
        };
        differences_with(&files, rows, call_rows, later, 0, true)
    };

    let lines = run(&[], &[], &handed, &joined);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    assert!(lines.later.is_empty(), "{:?}", lines.later);
    let lines = run(&[], &[], &[], &joined);
    assert_eq!(lines.later, std::slice::from_ref(&call));
    assert!(judge_lines(&lines, true, false).0.is_ok());
    assert_eq!(judge_lines(&lines, true, true).0, Err(call.clone()));
    let lines = run(&[], &[], &handed, &[]);
    assert_eq!(lines.later, std::slice::from_ref(&join));

    // A row or a call table line holds no later use, whatever the newer switch says: it counts
    // what it counted before, so it is a line that fails the run.
    let lines = run(&joined, &handed, &[], &[]);
    assert_eq!(
        lines.earlier,
        ["listed HOME root use not found in src/demo.rs fn joined"]
    );
    assert_eq!(
        lines.newer,
        ["listed resolver call not found in src/demo.rs fn handed"]
    );
    assert_eq!(lines.later, [call.clone(), join.clone()]);
    // And neither later table holds the use of the other.
    assert_eq!(
        run(&[], &[], &joined, &handed).later,
        [
            call,
            "listed later resolver call not found in src/demo.rs fn joined".to_string(),
            join,
            "listed state folder alias join not found in src/demo.rs fn handed".to_string(),
        ]
    );
    // A line counts each use.
    let twice = [read_row("handed", 2)];
    assert_eq!(
        run(&[], &[], &twice, &joined).later,
        ["listed later resolver call not found in src/demo.rs fn handed"]
    );

    // The class rules of the rows.
    let entry = [("src/demo.rs", "handed", 1, Class::Entry, "pending")];
    let unknown = [("src/demo.rs", "joined", 1, Class::Unknown, "")];
    assert_eq!(
        run(&[], &[], &entry, &unknown).later,
        [
            "later resolver call table: src/demo.rs fn handed: no call of the write check",
            "later join table: src/demo.rs fn joined: not read yet",
        ]
    );
    let silent = [("src/demo.rs", "joined", 1, Class::WayOut, "")];
    assert_eq!(
        run(&[], &[], &handed, &silent).later,
        ["later join table: src/demo.rs fn joined: no reason given"]
    );

    // A later line may stand under an entry of any table; a row may not stand under a later one.
    let files = planted(
        "src/demo.rs",
        "use crate::user_assets::lock_path;\nfn gate(h: &Path) { home_write::check(h)?; }\n\
         fn handed() -> Pick { return lock_path; }\nfn plain() {}\n",
    );
    let under = [(
        "src/demo.rs",
        "handed",
        1,
        Class::Under,
        "src/demo.rs::gate",
    )];
    let gate = [("src/demo.rs", "gate", 0, Class::Entry, "pending")];
    let none: &[Row] = &[];
    for (rows, call_rows, joins) in [
        (&gate[..], none, none),
        (none, &gate[..], none),
        (none, none, &gate[..]),
    ] {
        let calls = [under[0]];
        let later = LaterRows {
            calls: &calls,
            joins,
            ..LaterRows::default()
        };
        let lines = differences_with(&files, rows, call_rows, later, 0, true);
        assert!(lines.later.is_empty(), "{:?}", lines.later);
    }
    let plain = [("src/demo.rs", "plain", 0, Class::Under, "src/demo.rs::gate")];
    let later = LaterRows {
        calls: &[under[0], gate[0]],
        ..LaterRows::default()
    };
    let lines = differences_with(&files, &plain, &plain, later, 0, true);
    let refused = "src/demo.rs fn plain: under `src/demo.rs::gate`, which is no entry row";
    assert_eq!(lines.earlier, [refused]);
    assert_eq!(lines.newer, [format!("resolver call table: {refused}")]);

    // A function that only a later table classes `Read` may not write; one that an earlier table
    // classes `Read` too keeps its one newer line.
    let files = planted(
        "src/demo.rs",
        "fn show(p: &Path) { fs::write(p, b\"\"); }\n",
    );
    let show = [read_row("show", 0)];
    for later in [
        LaterRows {
            calls: &show,
            ..LaterRows::default()
        },
        LaterRows {
            joins: &show,
            ..LaterRows::default()
        },
    ] {
        let lines = differences_with(&files, &[], &[], later, 0, true);
        assert!(lines.newer.is_empty(), "{:?}", lines.newer);
        assert_eq!(lines.later, [write_line("show", "fs::write")]);
        let lines = differences_with(&files, &show, &[], later, 0, true);
        assert_eq!(lines.newer, [write_line("show", "fs::write")]);
        assert!(lines.later.is_empty(), "{:?}", lines.later);
    }
}

/// The start of the later line of a function that a table line classes `Resolver` and neither
/// resolver call list holds.
const OFF_LIST: &str = "Resolver function on no resolver call list: ";

/// That line for one function of `file`.
fn off_list_line(file: &str, function: &str) -> String {
    format!("{OFF_LIST}{file} fn {function}")
}

/// SPEC-20261201-home-scan-misses AC-1: every function that a line of any table classes
/// `Resolver` is on the resolver call list or the later one; one that neither holds is one later
/// line.
#[test]
fn a_resolver_row_outside_the_call_list_is_reported() {
    let files = planted("src/demo.rs", "fn forward() {}\n");
    let resolver = |file, function| (file, function, 0, Class::Resolver, "returns a path");
    let forward = [resolver("src/demo.rs", "forward")];
    let line = off_list_line("src/demo.rs", "forward");
    let none: &[Row] = &[];
    // A line of each table alone: (rows, call table, later call table, later join table).
    for (rows, call_rows, calls, joins) in [
        (&forward[..], none, none, none),
        (none, &forward[..], none, none),
        (none, none, &forward[..], none),
        (none, none, none, &forward[..]),
    ] {
        for enforced in [false, true] {
            let later = LaterRows {
                calls,
                joins,
                ..LaterRows::default()
            };
            let lines = differences_with(&files, rows, call_rows, later, 0, enforced);
            assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
            assert!(lines.newer.is_empty(), "{:?}", lines.newer);
            assert_eq!(lines.later, std::slice::from_ref(&line));
            assert!(judge_lines(&lines, true, false).0.is_ok());
            assert_eq!(judge_lines(&lines, true, true).0, Err(line.clone()));
        }
    }

    // One line for each function, however many tables hold it. A name that a list holds for
    // another file is not on the list.
    let both = [
        resolver("src/demo.rs", "lock_path"),
        resolver("src/demo.rs", "forward"),
    ];
    let later = LaterRows {
        calls: &both,
        joins: &both,
        ..LaterRows::default()
    };
    let lines = differences_with(&files, &both, &both, later, 0, true);
    assert_eq!(
        lines.later,
        [line, off_list_line("src/demo.rs", "lock_path")]
    );

    // A function of either list, and a function of another class, are no line.
    let listed = [
        resolver("src/user_assets.rs", "lock_path"),
        resolver("src/apply.rs", "receipt_path"),
        resolver("src/ledger/location.rs", "ledger_path"),
        ("src/demo.rs", "forward", 0, Class::Read, "reads only"),
        ("src/demo.rs", "forward", 0, Class::WayOut, "why"),
    ];
    let lines = differences_with(&files, &listed, &listed, LaterRows::default(), 0, true);
    assert!(lines.later.is_empty(), "{:?}", lines.later);

    // The checked-in tables need no further entry, and no function is on both lists.
    let tables = LaterRows {
        calls: LATER_CALL_ROWS,
        joins: LATER_JOIN_ROWS,
        ..LaterRows::default()
    };
    let lines = differences_with(&[], ROWS, CALL_ROWS, tables, 0, true);
    let off: Vec<&String> = lines
        .later
        .iter()
        .filter(|line| line.starts_with(OFF_LIST))
        .collect();
    assert!(off.is_empty(), "{off:#?}");
    for entry in LATER_RESOLVER_CALLS {
        assert!(!RESOLVER_CALLS.contains(&entry), "{entry:?}");
    }
}

/// SPEC-20261201-home-scan-misses AC-2: a new use of a function of the later resolver call list,
/// by its module or by the module that re-exports it, is one later resolver call.
#[test]
fn a_new_call_of_a_forwarding_function_is_reported() {
    let kind = "later resolver call";
    let later_alone = |file: &str, source: &str, functions: &[&str]| {
        let lines = differences(&planted(file, source), &[], &[], 0);
        assert!(lines.earlier.is_empty(), "{source}: {:?}", lines.earlier);
        assert!(lines.newer.is_empty(), "{source}: {:?}", lines.newer);
        assert_eq!(
            lines.later,
            unlisted_later(kind, file, functions),
            "{source}"
        );
    };
    // Every entry of the later list, under the module that its file is. A call of a `ROOT_CALLS`
    // function by that module stays a line of the earlier rules; what its entry adds is the bare
    // call, here in the defining file.
    for (file, name) in LATER_RESOLVER_CALLS {
        let path = module_of(file);
        let module = path.join("::");
        let source = format!("fn writer(h: &Path) {{ crate::{module}::{name}(h); }}\n");
        if !path
            .last()
            .is_some_and(|last| ROOT_CALLS.contains(&(*last, name)))
        {
            later_alone("src/demo.rs", &source, &["writer"]);
            continue;
        }
        let lines = differences(&planted("src/demo.rs", &source), &[], &[], 0);
        assert_eq!(
            lines.earlier,
            ["unlisted HOME root use in src/demo.rs fn writer"],
            "{source}"
        );
        assert!(lines.newer.is_empty(), "{source}: {:?}", lines.newer);
        assert!(lines.later.is_empty(), "{source}: {:?}", lines.later);
        let bare = format!("fn writer(h: &Path) {{ {name}(h); }}\n");
        later_alone(file, &bare, &["writer"]);
    }

    // An added function through its own module, and through the module that re-exports it.
    let qualified = r#"
use crate::apply::receipt_path;
use crate::ledger;
fn imported(h: &Path) { receipt_path(h, "x"); }
fn own_module(h: &Path) { ledger::location::ledger_path(h, "x"); }
fn child_name(h: &Path) { location::ledger_path(h, "x"); }
fn re_exported(h: &Path) { ledger::ledger_path(h, "x"); }
fn re_exported_whole(h: &Path) { crate::ledger::ledger_path(h, "x"); }
fn passed(h: Option<&Path>) { h.map(crate::recovery::known_good_path); }
fn two(h: &Path) { ledger::ledger_path(h, "x"); crate::key_vault::vault_dir(h); }
"#;
    later_alone(
        "src/demo.rs",
        qualified,
        &[
            "child_name",
            "imported",
            "own_module",
            "passed",
            "re_exported",
            "re_exported_whole",
            "two",
            "two",
        ],
    );

    // Bare under an import of the re-export: a call and every value, each once.
    let imported = r#"
use crate::ledger::ledger_path;
fn bare(h: &Path) { ledger_path(h, "x"); }
fn handed(h: &Path) { apply_to(h, ledger_path); }
fn returned() -> Pick { return ledger_path; }
fn cast() { take(ledger_path as Pick); }
fn lazy() { take(|| ledger_path); }
"#;
    later_alone(
        "src/demo.rs",
        imported,
        &["bare", "cast", "handed", "lazy", "returned"],
    );
    // The re-exporting file names the function through its own entry and through its `use`.
    let exporting =
        "pub use location::ledger_path;\nfn here(h: &Path) { ledger_path(h, \"x\"); }\n";
    later_alone("src/ledger/mod.rs", exporting, &["here"]);
    // The defining file, bare and by `Self`.
    let defining = "fn bare() { journal_root(); }\nfn own() { Self::journal_root(); }\n";
    later_alone("src/claim.rs", defining, &["bare", "own"]);

    // Another module's function of the same name, a bare name without an import, a method, a
    // local value, text and tests.
    let elsewhere = r#"
use crate::key_vault::vault_dir;
fn other(r: &Path) { crate::check_flaky::ledger_path(r); check_flaky::ledger_path(r); }
fn unimported(r: &Path) { ledger_path(r); backup_root(r); }
fn method(h: &Home) { h.vault_dir(); }
fn local(h: &Path) { let vault_dir = h.join("x"); read(vault_dir); }
fn text() { let a = "ledger::ledger_path(h)"; /* ledger::ledger_path(h) */ }
#[cfg(test)]
mod tests {
    fn fixture(h: &Path) { crate::ledger::ledger_path(h, "x"); vault_dir(h); }
}
"#;
    later_alone("src/demo.rs", elsewhere, &[]);

    // A line of the later call table holds the use; a row or a call table line does not.
    let files = planted(
        "src/demo.rs",
        "fn precheck(h: &Path) { crate::ledger::ledger_path(h, \"x\"); }\n",
    );
    let row = [read_row("precheck", 1)];
    let later = LaterRows {
        calls: &row,
        ..LaterRows::default()
    };
    let lines = differences_with(&files, &[], &[], later, 0, true);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    assert!(lines.later.is_empty(), "{:?}", lines.later);
    let lines = differences_with(&files, &row, &row, LaterRows::default(), 0, true);
    assert_eq!(
        lines.earlier,
        ["listed HOME root use not found in src/demo.rs fn precheck"]
    );
    assert_eq!(
        lines.newer,
        ["listed resolver call not found in src/demo.rs fn precheck"]
    );
    assert_eq!(
        lines.later,
        unlisted_later(kind, "src/demo.rs", &["precheck"])
    );
}

/// The later line of one pair: a `Read` function and a function it calls that writes or reaches
/// a write.
fn helper_line(caller: (&str, &str), callee: (&str, &str)) -> String {
    format!(
        "helper write in a Read function: {} fn {} calls {} fn {}",
        caller.0, caller.1, callee.0, callee.1
    )
}

/// SPEC-20261201-home-scan-misses AC-4: a `Read` function that calls a function holding a
/// standard-library write, or one that reaches such a write through its calls, is one later line
/// for each pair. A call is spelled by a module path, by `Self`, by a name of the file or by an
/// imported name. A helper that only reads, a method call, a value, text and tests are none.
#[test]
fn a_write_through_a_helper_in_a_read_function_is_reported() {
    let demo = r#"
use crate::store::keep;
use crate::{deep::{drop_it, only_reads}};
fn one_level(p: &Path) { store::save(p); }
fn whole_path(p: &Path) { crate::store::save(p); }
fn two_levels(p: &Path) { relay(p); }
fn relay(p: &Path) { crate::store::save(p); }
fn imported(p: &Path) { keep(p); }
fn imported_group(p: &Path) { drop_it(p); }
fn own_file(p: &Path) { put(p); }
fn own_twice(p: &Path) { put(p); let kept = put(p)?; }
fn by_self(p: &Path) { Self::put(p); }
fn turbofish(p: &Path) { put::<Vec<u8>>(p); }
fn turbofish_path(p: &Path) { store::save::<fn(u8) -> u8>(p); }
fn in_closure(p: &[Path]) { p.map(|one| put(one)); }
fn in_macro(p: &Path) { println!("{}", put(p)); }
fn in_range(p: &Path) { take(0..put(p)); }
fn into_module(p: &Path) { nested::inside(p); }
mod nested {
    pub fn inside(p: &Path) { super::put(p); }
}
fn put(p: &Path) { fs::write(p, b""); }
fn cycle(p: &Path) { round(p); }
fn round(p: &Path) { turn(p); }
fn turn(p: &Path) { round(p); put(p); }
// None of these.
fn reads(p: &Path) { store::load(p); look(p); only_reads(p); }
fn look(p: &Path) { fs::read(p); }
fn empty_cycle(p: &Path) { ping(p); }
fn ping(p: &Path) { pong(p); }
fn pong(p: &Path) { ping(p); }
fn method(h: &Home, p: &Path) { h.save(p); h.put(p); self.relay(p); h.put::<u8>(p); }
fn passed(p: Option<&Path>) { p.map(put); p.map(store::save); take(keep); }
fn of_a_type(p: &Path) { Store::save(p); <Store>::put(p); Vec::<u8>::put(p); }
fn other_module(p: &Path) { other::save(p); }
fn not_imported(p: &Path) { save(p); }
fn a_macro(p: &Path) { put!(p); }
fn text() { let a = "put(p) store::save(p)"; /* put(p) */ // keep(p)
}
fn not_read(p: &Path) { put(p); }
#[cfg(test)]
mod tests {
    fn reads(p: &Path) { put(p); store::save(p); }
}
"#;
    let store = r#"
pub fn save(p: &Path) { fs::create_dir_all(p); }
pub fn keep(p: &Path) { save(p); }
pub fn load(p: &Path) { fs::read(p); }
"#;
    // The write stands three calls below the `Read` function.
    let deep = r#"
pub fn drop_it(p: &Path) { crate::deep::lower::once(p); }
pub fn only_reads(p: &Path) { fs::read(p); }
"#;
    let lower = r#"
pub fn once(p: &Path) { super::lower::twice(p); }
fn twice(p: &Path) { OpenOptions::new().append(true).open(p); }
"#;
    let other = "pub fn save(p: &Path) { fs::read(p); }\n";
    let files: Vec<(String, String)> = [
        ("src/deep.rs", deep),
        ("src/deep/lower.rs", lower),
        ("src/demo.rs", demo),
        ("src/other.rs", other),
        ("src/store.rs", store),
    ]
    .into_iter()
    .map(|(file, source)| (file.to_string(), source.to_string()))
    .collect();
    // In name order, as the lines come.
    let pairs = [
        ("by_self", "src/demo.rs", "put"),
        ("cycle", "src/demo.rs", "round"),
        ("imported", "src/store.rs", "keep"),
        ("imported_group", "src/deep.rs", "drop_it"),
        ("in_closure", "src/demo.rs", "put"),
        ("in_macro", "src/demo.rs", "put"),
        ("in_range", "src/demo.rs", "put"),
        ("into_module", "src/demo.rs", "inside"),
        ("one_level", "src/store.rs", "save"),
        ("own_file", "src/demo.rs", "put"),
        ("own_twice", "src/demo.rs", "put"),
        ("turbofish", "src/demo.rs", "put"),
        ("turbofish_path", "src/store.rs", "save"),
        ("two_levels", "src/demo.rs", "relay"),
        ("whole_path", "src/store.rs", "save"),
    ];
    let expected: Vec<String> = pairs
        .iter()
        .map(|&(caller, file, callee)| helper_line(("src/demo.rs", caller), (file, callee)))
        .collect();
    let none = [
        "reads",
        "empty_cycle",
        "method",
        "passed",
        "of_a_type",
        "other_module",
        "not_imported",
        "a_macro",
        "text",
    ];
    let rows: Vec<Row> = pairs
        .iter()
        .map(|pair| pair.0)
        .chain(none)
        .map(|function| read_row(function, 0))
        .collect();
    let lines = differences(&files, &rows, &[], 0);
    assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
    assert!(lines.newer.is_empty(), "{:?}", lines.newer);
    assert_eq!(lines.later, expected);
    assert!(judge_lines(&lines, true, false).0.is_ok());
    assert_eq!(judge_lines(&lines, true, true).0, Err(expected.join("\n")));

    // `Read` in any table, and in no other class.
    let files = planted(
        "src/demo.rs",
        "fn show(p: &Path) { put(p); }\nfn put(p: &Path) { fs::write(p, b\"\"); }\n",
    );
    let line = helper_line(("src/demo.rs", "show"), ("src/demo.rs", "put"));
    let read = [read_row("show", 0)];
    let way_out = [("src/demo.rs", "show", 0, Class::WayOut, "why")];
    let empty: &[Row] = &[];
    for (table, wanted) in [(&read, vec![line]), (&way_out, Vec::new())] {
        // A line of each table alone: (rows, call table, later call table, later join table).
        for (rows, call_rows, calls, joins) in [
            (&table[..], empty, empty, empty),
            (empty, &table[..], empty, empty),
            (empty, empty, &table[..], empty),
            (empty, empty, empty, &table[..]),
        ] {
            let later = LaterRows {
                calls,
                joins,
                ..LaterRows::default()
            };
            let lines = differences_with(&files, rows, call_rows, later, 0, true);
            assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
            assert!(lines.newer.is_empty(), "{:?}", lines.newer);
            assert_eq!(lines.later, wanted);
        }
    }
}

/// SPEC-20261201-home-scan-misses AC-5: an exception with a reason keeps the line of its own pair
/// away and of no other. An exception with an empty reason, and one that matches no found pair,
/// is one later line.
#[test]
fn a_helper_write_exception_holds_only_its_named_pair() {
    const SHOW: Named = ("src/demo.rs", "show");
    const LIST: Named = ("src/demo.rs", "list");
    const PUT: Named = ("src/demo.rs", "put");
    const DROP: Named = ("src/demo.rs", "drop_it");
    let files = planted(
        "src/demo.rs",
        "fn show(p: &Path) { put(p); drop_it(p); }\nfn list(p: &Path) { put(p); }\n\
         fn put(p: &Path) { fs::write(p, b\"\"); }\nfn drop_it(p: &Path) { fs::remove_file(p); }\n",
    );
    let rows = [read_row("show", 0), read_row("list", 0)];
    let run = |exceptions: &[HelperException]| {
        let later = LaterRows {
            exceptions,
            ..LaterRows::default()
        };
        let lines = differences_with(&files, &rows, &[], later, 0, true);
        assert!(lines.earlier.is_empty(), "{:?}", lines.earlier);
        assert!(lines.newer.is_empty(), "{:?}", lines.newer);
        lines
    };
    let all = [
        helper_line(LIST, PUT),
        helper_line(SHOW, DROP),
        helper_line(SHOW, PUT),
    ];
    assert_eq!(run(&[]).later, all);

    // The pair with a reason, and neither the other caller nor the other callee.
    assert_eq!(run(&[(SHOW, PUT, "why")]).later, all[..2]);
    let held = [(LIST, PUT, "why"), (SHOW, DROP, "why"), (SHOW, PUT, "why")];
    let lines = run(&held);
    assert!(lines.later.is_empty(), "{:?}", lines.later);
    assert!(judge_lines(&lines, true, true).0.is_ok());

    // An empty reason: the entry is the one line of its pair.
    let named = |fault: &str, caller: Named, callee: Named| {
        format!(
            "helper write exception {fault}: {} fn {} calls {} fn {}",
            caller.0, caller.1, callee.0, callee.1
        )
    };
    let lines = run(&[(SHOW, PUT, ""), held[0], held[1]]);
    let silent = named("with no reason", SHOW, PUT);
    assert_eq!(lines.later, std::slice::from_ref(&silent));
    assert!(judge_lines(&lines, true, false).0.is_ok());
    assert_eq!(judge_lines(&lines, true, true).0, Err(silent));

    // An entry that matches no found pair: another callee, a function that is no `Read` one, and
    // a caller or a callee of another file. With an empty reason it is still one line.
    for (caller, callee, reason) in [
        (LIST, DROP, "why"),
        (PUT, DROP, "why"),
        (("src/other.rs", "show"), PUT, "why"),
        (SHOW, ("src/other.rs", "put"), "why"),
        (LIST, DROP, ""),
    ] {
        let mut entries = held.to_vec();
        entries.push((caller, callee, reason));
        assert_eq!(
            run(&entries).later,
            [named("matching no pair", caller, callee)]
        );
    }
}

/// The lines in name order: SPEC-20261201-home-scan-remaining-misses fixes the text of each line
/// of its rules and not their order.
fn sorted(mut lines: Vec<String>) -> Vec<String> {
    lines.sort();
    lines
}

/// The sorted lines of the rules of that SPEC for planted sources under rows of the earlier table.
fn remaining_for(files: &[(String, String)], rows: &[Row], own: RemainingRows) -> Vec<String> {
    sorted(remaining_lines(files, rows, &[], LaterRows::default(), own))
}

/// Asserts the lines of the earlier, the newer and the later rules for planted sources under rows
/// of the earlier table (its REQ-1).
fn assert_other_rules(
    files: &[(String, String)],
    rows: &[Row],
    earlier: &[String],
    newer: &[String],
    later: &[String],
) {
    let lines = differences(files, rows, &[], 0);
    assert_eq!(lines.earlier, earlier, "earlier");
    assert_eq!(lines.newer, newer, "newer");
    assert_eq!(lines.later, later, "later");
}

/// The sorted lines of the rules of that SPEC with `table` in one row table at a time: the rows,
/// the resolver call table, the two later tables and the three tables of those rules.
fn in_each_table(files: &[(String, String)], table: &[Row]) -> [Vec<String>; 7] {
    std::array::from_fn(|place| {
        let mut tables: [&[Row]; 7] = [&[]; 7];
        tables[place] = table;
        let [rows, call_rows, later_calls, later_joins, calls, joins, passes] = tables;
        let later = LaterRows {
            calls: later_calls,
            joins: later_joins,
            ..LaterRows::default()
        };
        let own = RemainingRows {
            calls,
            joins,
            passes,
            ..RemainingRows::default()
        };
        sorted(remaining_lines(files, rows, call_rows, later, own))
    })
}

/// The line of one method write in the body of a `Read` function of `src/demo.rs`.
fn method_line(function: &str, method: &str) -> String {
    format!("method write in a Read function: src/demo.rs fn {function} calls .{method}")
}

/// The line of one pair of those rules: a `Read` function and a function it calls that writes or
/// reaches a write.
fn remaining_pair(caller: Named, callee: Named) -> String {
    format!(
        "remaining helper write in a Read function: {} fn {} calls {} fn {}",
        caller.0, caller.1, callee.0, callee.1
    )
}

/// The line of a function that starts a process, with the count of `Read` functions that reach it.
fn start_line(file: &str, function: &str, count: usize) -> String {
    format!("process start reached from Read functions: {file} fn {function}, reached by {count}")
}

/// SPEC-20261201-home-scan-remaining-misses AC-1: in a function that any row table classes `Read`,
/// a call of a method of the method write list is one line, and `.create` is one in a body that
/// names `DirBuilder`. A look-alike, a string, a comment, a test module and a function of another
/// class are none.
#[test]
fn a_method_write_in_a_read_function_is_reported() {
    // (function, statement, method)
    let writes = [
        ("m_write_all", "out.write_all(b\"\")", "write_all"),
        ("m_write_fmt", "out.write_fmt(parts)", "write_fmt"),
        ("m_set_len", "out.set_len(0)", "set_len"),
        (
            "m_set_permissions",
            "out.set_permissions(mode)",
            "set_permissions",
        ),
        ("m_persist", "temp.persist(p)", "persist"),
        (
            "m_persist_noclobber",
            "temp.persist_noclobber(p)",
            "persist_noclobber",
        ),
        ("m_save", "kept.save(p)", "save"),
        ("m_open_with", "held.open_with(p, &wanted)", "open_with"),
        ("m_create_dir", "held.create_dir(p)", "create_dir"),
        (
            "m_create_dir_all",
            "held.create_dir_all(p)",
            "create_dir_all",
        ),
        ("m_rename", "held.rename(p, &held, p)", "rename"),
        ("m_remove_file", "held.remove_file(p)", "remove_file"),
        ("m_remove_dir", "held.remove_dir(p)", "remove_dir"),
        (
            "m_remove_dir_all",
            "held.remove_dir_all(p)",
            "remove_dir_all",
        ),
    ];
    let mut source: String = writes
        .iter()
        .map(|(function, statement, _)| format!("fn {function}(p: &Path) {{ {statement}; }}\n"))
        .collect();
    source.push_str(
        r#"
fn m_builder(p: &Path) { let mut builder = std::fs::DirBuilder::new(); builder.create(p); }
fn m_chained(p: &Path) { std::fs::DirBuilder::new().recursive(true).create(p); }
fn m_twice(p: &Path) { out.write_all(b""); out.write_all(b""); }
// None of these.
fn look_alike(p: &Path) { kept.save_all(p); out.write(b""); wanted.open(p); kept.write_area(p); builder.create(p); Self::rename(p); take(0..rename(p)); read(kept.save); }
fn text(p: &Path) { let shown = "out.write_all(b) kept.save(p)"; /* temp.persist(p) */
    // held.rename(p, p)
}
fn not_read(p: &Path) { out.write_all(b""); }
#[cfg(test)]
mod tests {
    fn look_alike(p: &Path) { out.write_all(b""); }
}
"#,
    );
    let files = planted("src/demo.rs", &source);
    let mut rows: Vec<Row> = writes
        .iter()
        .map(|write| write.0)
        .chain(["m_builder", "m_chained", "m_twice", "look_alike", "text"])
        .map(|function| read_row(function, 0))
        .collect();
    rows.push(("src/demo.rs", "not_read", 0, Class::WayOut, "why"));
    // The newer rule keeps its lines for the builders and gains none.
    let builders = [
        write_line("m_builder", "DirBuilder"),
        write_line("m_chained", "DirBuilder"),
    ];
    assert_other_rules(&files, &rows, &[], &builders, &[]);

    let mut expected: Vec<String> = writes
        .iter()
        .map(|(function, _, method)| method_line(function, method))
        .collect();
    expected.extend([
        method_line("m_builder", "create"),
        method_line("m_chained", "create"),
        method_line("m_twice", "write_all"),
        method_line("m_twice", "write_all"),
    ]);
    assert_eq!(
        remaining_for(&files, &rows, RemainingRows::default()),
        sorted(expected)
    );

    // `Read` in any row table, and in no other class.
    let files = planted(
        "src/demo.rs",
        "fn show(p: &Path) { out.write_all(b\"\"); }\n",
    );
    for (place, lines) in in_each_table(&files, &[read_row("show", 0)])
        .into_iter()
        .enumerate()
    {
        assert_eq!(lines, [method_line("show", "write_all")], "table {place}");
    }
    let way_out = [("src/demo.rs", "show", 0, Class::WayOut, "why")];
    for lines in in_each_table(&files, &way_out) {
        assert!(lines.is_empty(), "{lines:?}");
    }
}

/// SPEC-20261201-home-scan-remaining-misses AC-2: a `Read` function that calls a function holding
/// or reaching a method write is one pair line, one or two calls above the write. A pair the helper
/// write rule already has, a helper that only reads, a value and a method call are none.
#[test]
fn a_method_write_reached_through_a_helper_is_paired_with_its_read_function() {
    let demo = r#"
use crate::store::save_to;
fn imported(p: &Path) { save_to(p); }
fn one_level(p: &Path) { store::save_to(p); }
fn two_levels(p: &Path) { relay(p); }
fn relay(p: &Path) { crate::store::save_to(p); }
fn std_pair(p: &Path) { std_put(p); }
fn std_put(p: &Path) { fs::write(p, b""); }
fn both_kinds(p: &Path) { mixed(p); }
fn mixed(p: &Path) { fs::write(p, b""); crate::store::save_to(p); }
fn reads(p: &Path) { load(p); }
fn load(p: &Path) { fs::read(p); }
fn by_value(p: Option<&Path>) { p.map(save_to); }
fn as_method(s: &Kept, p: &Path) { s.save_to(p); }
fn not_read(p: &Path) { store::save_to(p); }
"#;
    let store =
        "pub fn save_to(p: &Path) { let mut out = File::open(p)?; out.write_all(b\"\"); }\n";
    let files = vec![
        ("src/demo.rs".to_string(), demo.to_string()),
        ("src/store.rs".to_string(), store.to_string()),
    ];
    let rows: Vec<Row> = [
        "imported",
        "one_level",
        "two_levels",
        "std_pair",
        "both_kinds",
        "reads",
        "by_value",
        "as_method",
    ]
    .into_iter()
    .map(|function| read_row(function, 0))
    .collect();
    const DEMO: &str = "src/demo.rs";
    // The two pairs of the standard-library writes stay lines of the helper write rule.
    let later = [
        helper_line((DEMO, "both_kinds"), (DEMO, "mixed")),
        helper_line((DEMO, "std_pair"), (DEMO, "std_put")),
    ];
    assert_other_rules(&files, &rows, &[], &[], &later);

    const SAVE: Named = ("src/store.rs", "save_to");
    assert_eq!(
        remaining_for(&files, &rows, RemainingRows::default()),
        sorted(vec![
            remaining_pair((DEMO, "imported"), SAVE),
            remaining_pair((DEMO, "one_level"), SAVE),
            remaining_pair((DEMO, "two_levels"), (DEMO, "relay")),
        ])
    );

    // `Read` in any row table, a table of these rules included (its REQ-22).
    let files = planted(
        DEMO,
        "fn show(p: &Path) { put(p); }\nfn put(p: &Path) { sink.write_all(b\"\"); }\n",
    );
    for (place, lines) in in_each_table(&files, &[read_row("show", 0)])
        .into_iter()
        .enumerate()
    {
        let pair = remaining_pair((DEMO, "show"), (DEMO, "put"));
        assert_eq!(lines, [pair], "table {place}");
    }
}

/// SPEC-20261201-home-scan-remaining-misses AC-3: a method write exception with a reason keeps the
/// line of its own pair away, a body line being the pair of a function with itself. An entry with
/// no reason, and one that matches nothing found, is one line.
#[test]
fn a_method_write_exception_holds_only_its_named_pair() {
    const SHOW: Named = ("src/demo.rs", "show");
    const LIST: Named = ("src/demo.rs", "list");
    const PUT: Named = ("src/demo.rs", "put");
    const STD: Named = ("src/demo.rs", "std_put");
    let files = planted(
        "src/demo.rs",
        "fn show(p: &Path) { sink.write_all(b\"\"); put(p); }\n\
         fn list(p: &Path) { put(p); std_put(p); }\n\
         fn put(p: &Path) { sink.write_all(b\"\"); }\n\
         fn std_put(p: &Path) { fs::write(p, b\"\"); }\n",
    );
    let rows = [read_row("show", 0), read_row("list", 0)];
    assert_other_rules(&files, &rows, &[], &[], &[helper_line(LIST, STD)]);
    let run = |method_exceptions: &[HelperException]| {
        let own = RemainingRows {
            method_exceptions,
            ..RemainingRows::default()
        };
        remaining_for(&files, &rows, own)
    };
    let body = method_line("show", "write_all");
    let list_put = remaining_pair(LIST, PUT);
    let show_put = remaining_pair(SHOW, PUT);
    assert_eq!(
        run(&[]),
        sorted(vec![body.clone(), list_put.clone(), show_put.clone()])
    );

    // An entry holds its own pair alone.
    assert_eq!(
        run(&[(SHOW, SHOW, "why")]),
        sorted(vec![list_put.clone(), show_put])
    );
    assert_eq!(run(&[(SHOW, PUT, "why")]), sorted(vec![body, list_put]));
    let held = [(SHOW, SHOW, "why"), (LIST, PUT, "why"), (SHOW, PUT, "why")];
    let lines = run(&held);
    assert!(lines.is_empty(), "{lines:?}");

    // An empty reason: the entry is the one line of its pair.
    let faulty = |fault: &str, caller: Named, callee: Named| {
        format!(
            "method write exception {fault}: {} fn {} calls {} fn {}",
            caller.0, caller.1, callee.0, callee.1
        )
    };
    for (place, &(caller, callee, _)) in held.iter().enumerate() {
        let mut entries = held;
        entries[place].2 = "";
        assert_eq!(run(&entries), [faulty("with no reason", caller, callee)]);
    }

    // An entry that matches nothing found: no such write or call, a function that is no `Read`
    // one, a pair of the helper write rule, and another file. With no reason it is one line too.
    for (caller, callee, reason) in [
        (LIST, LIST, "why"),
        (SHOW, LIST, "why"),
        (PUT, PUT, "why"),
        (LIST, STD, "why"),
        (("src/other.rs", "show"), PUT, "why"),
        (SHOW, ("src/other.rs", "put"), "why"),
        (LIST, LIST, ""),
    ] {
        let mut entries = held.to_vec();
        entries.push((caller, callee, reason));
        assert_eq!(
            run(&entries),
            [faulty("matching nothing found", caller, callee)]
        );
    }
}

/// SPEC-20261201-home-scan-remaining-misses AC-4: a function that calls `Command::new`, a `Read`
/// function itself or one it reaches, is one line with the count of `Read` functions that reach it.
#[test]
fn a_process_start_reached_from_a_read_function_is_reported() {
    let demo = r#"
fn direct() { Command::new("du"); }
fn above_direct() { direct(); }
fn via_one() { helper(); }
fn via_two() { relay(); helper(); }
fn relay() { helper(); }
fn helper() { std::process::Command::new("du").arg("x"); }
fn shared_a() { tool(); }
fn shared_b() { tool(); }
fn shared_c() { tool(); }
fn tool() { process::Command::new("df"); }
fn across() { crate::spawner::run(); }
fn spin() { turn(); }
fn turn() { spin(); Command::new("ps"); }
// Three calls below its only `Read` function.
fn far() { middle(); }
fn middle() { inner(); }
fn inner() { leaf(); }
fn leaf() { Command::new("ls"); }
// None of these.
fn look_alike() { OtherCommand::new(); Command::default(); store.new(); builder::new(); Command::new_session(); Commands::new(); }
fn text() { let shown = "Command::new(x)"; /* Command::new(y) */ }
fn not_reached() { Command::new("x"); }
#[cfg(test)]
mod tests {
    fn look_alike() { Command::new("t"); }
}
"#;
    let spawner = "pub fn run() { Command::new(\"git\"); }\n";
    let files = vec![
        ("src/demo.rs".to_string(), demo.to_string()),
        ("src/spawner.rs".to_string(), spawner.to_string()),
    ];
    let rows: Vec<Row> = [
        "direct",
        "above_direct",
        "via_one",
        "via_two",
        "shared_a",
        "shared_b",
        "shared_c",
        "across",
        "spin",
        "far",
        "look_alike",
        "text",
    ]
    .into_iter()
    .map(|function| read_row(function, 0))
    .collect();
    assert_other_rules(&files, &rows, &[], &[], &[]);
    assert_eq!(
        remaining_for(&files, &rows, RemainingRows::default()),
        sorted(vec![
            start_line("src/demo.rs", "direct", 2),
            start_line("src/demo.rs", "helper", 2),
            start_line("src/demo.rs", "leaf", 1),
            start_line("src/demo.rs", "tool", 3),
            start_line("src/demo.rs", "turn", 1),
            start_line("src/spawner.rs", "run", 1),
        ])
    );

    // `Read` in any row table, and in no other class.
    let files = planted("src/demo.rs", "fn show() { Command::new(\"git\"); }\n");
    for (place, lines) in in_each_table(&files, &[read_row("show", 0)])
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            lines,
            [start_line("src/demo.rs", "show", 1)],
            "table {place}"
        );
    }
    let way_out = [("src/demo.rs", "show", 0, Class::WayOut, "why")];
    for lines in in_each_table(&files, &way_out) {
        assert!(lines.is_empty(), "{lines:?}");
    }
}

/// SPEC-20261201-home-scan-remaining-misses AC-5: a process start entry with a reason holds the
/// function it names with the count it names. Another count and an empty reason leave the line of
/// the function; an entry that matches no found function is a line of its own.
#[test]
fn a_process_start_entry_holds_only_its_place_and_count() {
    const RUN: Named = ("src/demo.rs", "run");
    const SHOW: Named = ("src/demo.rs", "show");
    const IDLE: Named = ("src/demo.rs", "idle");
    let source = "fn show() { run(); }\nfn list() { run(); }\n\
                  fn run() { Command::new(\"git\"); }\nfn idle() { Command::new(\"df\"); }\n";
    let files = planted("src/demo.rs", source);
    let rows = [read_row("show", 0), read_row("list", 0)];
    assert_other_rules(&files, &rows, &[], &[], &[]);
    let judged = |process_starts: &[CountedEntry]| {
        let own = RemainingRows {
            process_starts,
            ..RemainingRows::default()
        };
        remaining_for(&files, &rows, own)
    };
    let found = start_line("src/demo.rs", "run", 2);
    assert_eq!(judged(&[]), std::slice::from_ref(&found));
    let lines = judged(&[(RUN, 2, "why")]);
    assert!(lines.is_empty(), "{lines:?}");
    for entry in [
        (RUN, 0, "why"),
        (RUN, 1, "why"),
        (RUN, 3, "why"),
        (RUN, 2, ""),
    ] {
        assert_eq!(judged(&[entry]), std::slice::from_ref(&found), "{entry:?}");
    }

    // A function that starts no process, another file, a function no `Read` one reaches and a
    // function that is not there.
    let unmatched = |named: Named, count: usize| {
        format!(
            "process start entry matching no function: {} fn {}, reached by {count}",
            named.0, named.1
        )
    };
    let other = ("src/other.rs", "run");
    for (named, count, reason) in [
        (SHOW, 2, "why"),
        (other, 2, "why"),
        (IDLE, 1, "why"),
        (IDLE, 0, "why"),
        (("src/demo.rs", "gone"), 1, ""),
    ] {
        assert_eq!(
            judged(&[(RUN, 2, "why"), (named, count, reason)]),
            [unmatched(named, count)]
        );
    }
    assert_eq!(
        judged(&[(other, 2, "why")]),
        sorted(vec![found, unmatched(other, 2)])
    );

    // A further `Read` caller changes the count, so the entry no longer holds the function.
    let files = planted("src/demo.rs", &format!("{source}fn extra() {{ run(); }}\n"));
    let rows = [
        read_row("show", 0),
        read_row("list", 0),
        read_row("extra", 0),
    ];
    let own = RemainingRows {
        process_starts: &[(RUN, 2, "why")],
        ..RemainingRows::default()
    };
    assert_eq!(
        remaining_for(&files, &rows, own),
        [start_line("src/demo.rs", "run", 3)]
    );
}

/// SPEC-20261201-home-scan-remaining-misses AC-6: under a glob import of a module that holds a
/// listed function, of the parent module or another, every use a bare import would count is one use
/// of these rules. A file that defines the name, a local value, a method, text and a test module
/// are none, and neither is a use the newer rule counts under a bare import.
#[test]
fn a_listed_function_brought_in_by_a_glob_is_counted() {
    let demo = r#"
use crate::user_assets::*;
use crate::ledger::*;
use crate::{apply::*, tidy};
fn called(h: &Path) { lock_path(h); }
fn twice(h: &Path) { journal_path(h); guard_path(h); }
fn passed(h: Option<&Path>) { h.map(manifest_path); }
fn returned() -> Pick { return lock_path; }
fn ledger_call(h: &Path) { ledger_path(h, "x"); }
fn receipt(h: &Path) { receipt_path(h, "x"); }
// None of these.
fn local(h: &Path) { let lock_path = h.join("x"); read(lock_path); }
fn method(h: &Home) { h.lock_path(); }
fn text() { let shown = "lock_path(h)"; /* lock_path(h) */ }
#[cfg(test)]
mod tests {
    fn fixture(h: &Path) { lock_path(h); }
}
"#;
    let rules = "use super::*;\nfn plan(h: &Path) { state_root(h); }\n";
    let own_name = "use crate::user_assets::*;\n\
                    fn lock_path(h: &Path) -> PathBuf { h.into() }\n\
                    fn calls(h: &Path) { lock_path(h); }\n";
    let both = "use crate::user_assets::lock_path;\nuse crate::user_assets::*;\n\
                fn both(h: &Path) { lock_path(h); }\n";
    let test_glob = "fn outside(h: &Path) { lock_path(h); }\n#[cfg(test)]\nmod tests {\n    \
                     use crate::user_assets::*;\n    fn inside(h: &Path) { lock_path(h); }\n}\n";
    let unlisted = "use crate::other::*;\nfn unlisted(h: &Path) { lock_path(h); }\n";
    let files: Vec<(String, String)> = [
        ("src/both.rs", both),
        ("src/demo.rs", demo),
        ("src/home_routing/rules.rs", rules),
        ("src/own.rs", own_name),
        ("src/test_glob.rs", test_glob),
        ("src/unlisted.rs", unlisted),
    ]
    .into_iter()
    .map(|(file, source)| (file.to_string(), source.to_string()))
    .collect();
    let imported = unlisted_calls("src/both.rs", &["both"]);
    assert_other_rules(&files, &[], &[], &imported, &[]);

    let kind = "remaining resolver call";
    let mut expected = unlisted_later(
        kind,
        "src/demo.rs",
        &[
            "called",
            "ledger_call",
            "passed",
            "receipt",
            "returned",
            "twice",
            "twice",
        ],
    );
    expected.extend(unlisted_later(kind, "src/home_routing/rules.rs", &["plan"]));
    assert_eq!(
        remaining_for(&files, &[], RemainingRows::default()),
        sorted(expected)
    );

    // The call table of these rules holds the glob uses, each with its count.
    let line = |function, count| read_row(function, count);
    let plan = |count| {
        (
            "src/home_routing/rules.rs",
            "plan",
            count,
            Class::Read,
            "reads only",
        )
    };
    let table = |twice, planned| {
        [
            line("called", 1),
            line("ledger_call", 1),
            line("passed", 1),
            line("receipt", 1),
            line("returned", 1),
            line("twice", twice),
            plan(planned),
        ]
    };
    let held = |calls: &[Row]| {
        let own = RemainingRows {
            calls,
            ..RemainingRows::default()
        };
        remaining_for(&files, &[], own)
    };
    let lines = held(&table(2, 1));
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        held(&table(1, 2)),
        sorted(vec![
            "unlisted remaining resolver call in src/demo.rs fn twice".to_string(),
            "listed remaining resolver call not found in src/home_routing/rules.rs fn plan"
                .to_string(),
        ])
    );
}

/// SPEC-20261201-home-scan-remaining-misses AC-7: a listed function, a module that holds one and
/// the `self` of a group, brought in under another name, are one line each with the file and the
/// declared path. An import under `_`, an unlisted name and a module that holds none are no line.
#[test]
fn a_renamed_import_of_a_listed_function_is_reported() {
    const LIST: &[Named] = &[("src/demo/rules.rs", "state_file")];
    let source = r#"
use crate::user_assets::lock_path as guard;
use crate::apply::receipt_path as place;
use crate::home_root::dir as root_dir;
use crate::user_assets as assets;
use crate::home_root::{self as roots, MOAI_DIR as FOLDER};
use crate::{tidy::{self as cleaner}};
use super::key_vault::vault_dir as vaults;
use crate::demo::rules::state_file as chosen;
pub use crate::ledger::ledger_path as where_it_is;
fn inside() { use crate::layout::switched_dir as moved; }
// None of these.
use std::io::Write as _;
use crate::apply::Extension as _;
use crate::apply as _;
use crate::user_assets::lock_path as _;
use crate::user_assets::{other as renamed_other};
use crate::check_flaky::ledger_path as flaky;
use crate::tidy::apply as tidy_apply;
use crate::session as sessions;
use std::fs::write as put;
use crate::user_assets::journal_path;
fn text() { let shown = "use crate::user_assets::lock_path as x;"; /* use crate::apply as y; */ }
#[cfg(test)]
mod tests {
    use crate::user_assets::lock_path as fixture;
}
"#;
    let files = planted("src/demo.rs", source);
    // The earlier bare import rule still names the two functions of its own calls.
    let bare = [
        "bare import of a HOME root function in src/demo.rs: home_root::dir".to_string(),
        "bare import of a HOME root function in src/demo.rs: layout::switched_dir".to_string(),
    ];
    assert_other_rules(&files, &[], &bare, &[], &[]);

    let renamed =
        |(path, alias): (&str, &str)| format!("renamed import in src/demo.rs: {path} as {alias}");
    let always = [
        ("crate::user_assets::lock_path", "guard"),
        ("crate::apply::receipt_path", "place"),
        ("crate::home_root::dir", "root_dir"),
        ("crate::user_assets", "assets"),
        ("crate::home_root", "roots"),
        ("crate::tidy", "cleaner"),
        ("super::key_vault::vault_dir", "vaults"),
        ("crate::ledger::ledger_path", "where_it_is"),
        ("crate::layout::switched_dir", "moved"),
    ];
    let mut expected: Vec<String> = always.into_iter().map(renamed).collect();
    expected.push(renamed(("crate::demo::rules::state_file", "chosen")));
    let own = RemainingRows {
        resolvers: LIST,
        ..RemainingRows::default()
    };
    assert_eq!(remaining_for(&files, &[], own), sorted(expected));
    // A function of the list of these rules counts only while the list holds it.
    assert_eq!(
        remaining_for(&files, &[], RemainingRows::default()),
        sorted(always.into_iter().map(renamed).collect())
    );
}

/// SPEC-20261201-home-scan-remaining-misses AC-8: a state folder, by name or by string, joined in
/// a function whose signature or body holds a word or a string with `home`, is one home-function
/// join when no other rule counts the join.
#[test]
fn a_state_folder_join_in_a_function_that_names_home_is_counted() {
    let state = moai_cli::state_root::MOAI_DIR;
    let source = format!(
        r#"
const LOCAL: &str = "{state}";
const NOTE: &str = "home";
fn param(home: &Path, root: &Path) {{ root.join(MOAI_DIR); }}
fn body(root: &Path) {{ let kept = home_of(); root.join("{state}"); }}
fn text_home(root: &Path) {{ let value = var("HOME"); root.join("{state}/cache"); }}
fn upper(root: &Path, x: &HomeDirs) {{ root.join("{state}"); }}
fn named_constant(root: &Path) {{ root.join(HOME_STATE_DIR); }}
fn go_home(root: &Path) {{ root.join(MOAI_DIR); }}
fn chain(home: &str) {{ Path::new(home).as_ref().join(MOAI_DIR); }}
fn twice(home: &Path, a: &Path) {{ a.join(MOAI_DIR); a.join("{state}"); }}
fn multi(root: &Path, user_home: &Path) {{
    root
        .join(
            "{state}",
        );
}}
// None of these; the word in this comment is home.
fn plain(root: &Path) {{ root.join(MOAI_DIR); }}
fn comment_only(root: &Path) {{ /* home */ root.join(MOAI_DIR); }}
fn look_alike(home: &Path, root: &Path) {{ root.join("{state}-backup"); root.join("x"); root.push(MOAI_DIR); }}
fn earlier(home: &Path) {{ home.join(MOAI_DIR); }}
fn called(home: &str) {{ Path::new(home).join(MOAI_DIR); }}
fn aliased(home: &Path) {{ home.join(LOCAL); }}
fn text(home: &Path) {{ let shown = "root.join(MOAI_DIR)"; }}
#[cfg(test)]
mod tests {{
    fn plain(home: &Path, root: &Path) {{ root.join(MOAI_DIR); }}
}}
"#
    );
    let files = planted("src/demo.rs", &source);
    // The joins the other rules count stay theirs.
    assert_other_rules(
        &files,
        &[],
        &["unlisted HOME root use in src/demo.rs fn earlier".to_string()],
        &["unlisted call-result join in src/demo.rs fn called".to_string()],
        &unlisted_later("state folder alias join", "src/demo.rs", &["aliased"]),
    );
    assert_eq!(
        remaining_for(&files, &[], RemainingRows::default()),
        unlisted_later(
            "home-function join",
            "src/demo.rs",
            &[
                "body",
                "chain",
                "go_home",
                "multi",
                "named_constant",
                "param",
                "text_home",
                "twice",
                "twice",
                "upper",
            ]
        )
    );
}

/// SPEC-20261201-home-scan-remaining-misses AC-9: a non-HOME join entry holds as many
/// home-function joins of its function as it says, beside the lines of the join table, and needs a
/// reason.
#[test]
fn a_non_home_join_entry_holds_only_its_named_function_and_count() {
    const ONE: Named = ("src/demo.rs", "one");
    const TWO: Named = ("src/demo.rs", "two");
    let state = moai_cli::state_root::MOAI_DIR;
    let source = format!(
        "fn one(home: &Path, root: &Path) {{ root.join(MOAI_DIR); }}\n\
         fn two(home: &Path, root: &Path) {{ root.join(MOAI_DIR); root.join(\"{state}\"); }}\n"
    );
    let files = planted("src/demo.rs", &source);
    assert_other_rules(&files, &[], &[], &[], &[]);
    let judged = |non_home_joins: &[CountedEntry], joins: &[Row]| {
        let own = RemainingRows {
            non_home_joins,
            joins,
            ..RemainingRows::default()
        };
        remaining_for(&files, &[], own)
    };
    let unlisted =
        |functions: &[&str]| unlisted_later("home-function join", "src/demo.rs", functions);
    let missing = |file: &str, function: &str| {
        format!("listed home-function join not found in {file} fn {function}")
    };
    assert_eq!(judged(&[], &[]), unlisted(&["one", "two", "two"]));
    assert_eq!(judged(&[(ONE, 1, "why")], &[]), unlisted(&["two", "two"]));
    assert_eq!(judged(&[(TWO, 2, "why")], &[]), unlisted(&["one"]));
    assert_eq!(judged(&[(TWO, 1, "why")], &[]), unlisted(&["one", "two"]));
    let held = [(ONE, 1, "why"), (TWO, 2, "why")];
    let lines = judged(&held, &[]);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        judged(&[(ONE, 1, "why"), (TWO, 3, "why")], &[]),
        [missing("src/demo.rs", "two")]
    );
    let elsewhere = ("src/other.rs", "one");
    let mut expected = unlisted(&["one"]);
    expected.push(missing("src/other.rs", "one"));
    assert_eq!(
        judged(&[(elsewhere, 1, "why"), (TWO, 2, "why")], &[]),
        sorted(expected)
    );

    // The entries and the lines of the join table hold the sum.
    let table = [read_row("two", 1)];
    let lines = judged(&[(ONE, 1, "why"), (TWO, 1, "why")], &table);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(judged(&held, &table), [missing("src/demo.rs", "two")]);

    assert_eq!(
        judged(&[(ONE, 1, ""), (TWO, 2, "why")], &[]),
        ["non-HOME join entry with no reason: src/demo.rs fn one"]
    );
}

/// SPEC-20261201-home-scan-remaining-misses AC-10: a call by path or bare name that passes a value
/// whose last name holds `home` beside a state folder constant, string or `format!`, direct or
/// bound by `let`, is one folder pass. A project root, a method, a macro and text are none.
#[test]
fn a_state_folder_name_passed_beside_a_home_is_counted() {
    let state = moai_cli::state_root::MOAI_DIR;
    let source = format!(
        r#"
fn constant(home: &Path) {{ keep(home, MOAI_DIR); }}
fn qualified(user_home: &Path) {{ crate::store::keep(&user_home, crate::MOAI_DIR); }}
fn old_constant(home: &Path) {{ keep(HOME_STATE_DIR, home); }}
fn literal(x: &Env) {{ keep(&x.home, "{state}"); }}
fn below(canonical_home: &Path) {{ keep(canonical_home, "{state}/cache"); }}
fn captured(home: &Path) {{ keep(home, &format!("{{MOAI_DIR}}/cache")); }}
fn spelled(home: &Path, n: &str) {{ keep(home, format!("{state}/{{n}}")); }}
fn handed(home: &Path) {{ keep(home, format!("{{}}/cache", MOAI_DIR)); }}
fn bound(home: &Path, n: &str) {{ let target = format!("{state}/{{n}}"); keep(home, &target); }}
fn wrapped(home: &Path) {{
    let target = format!(
        "{{MOAI_DIR}}/cache",
    );
    crate::store::keep(
        home,
        &target,
    );
}}
fn twice(home: &Path) {{ keep(home, MOAI_DIR); keep(home, MOAI_DIR); }}
fn turbofish(home: &Path) {{ keep::<u8>(home, MOAI_DIR); }}
// None of these.
fn project(root: &Path) {{ keep(root, MOAI_DIR); }}
fn member(home: &Env) {{ keep(home.root, MOAI_DIR); }}
fn method(s: &Kept, home: &Path) {{ s.keep(home, MOAI_DIR); }}
fn joined(home: &Path) {{ home.join(MOAI_DIR); }}
fn one_argument(home: &Path) {{ keep(home.join(MOAI_DIR)); }}
fn macros(home: &Path) {{ println!(home, MOAI_DIR); assert_eq!(home, MOAI_DIR); }}
fn look_alike(home: &Path) {{ keep(home, "{state}-backup"); keep(home, "x"); }}
fn plain_let(home: &Path) {{ let kept = MOAI_DIR; keep(home, kept); }}
fn other_format(home: &Path, n: &str) {{ let target = format!("x/{{n}}"); keep(home, target); }}
fn of_another(home: &Path) {{ keep(home, target); }}
fn tuple(home: &Path) {{ let pair = (home, MOAI_DIR); }}
fn keyword(home: &Path) {{ match (home, MOAI_DIR) {{ _ => {{}} }} return (home, MOAI_DIR); }}
fn text(home: &Path) {{ let shown = "keep(home, MOAI_DIR)"; /* keep(home, MOAI_DIR) */ }}
#[cfg(test)]
mod tests {{
    fn constant(home: &Path) {{ keep(home, MOAI_DIR); }}
}}
"#
    );
    let files = planted("src/demo.rs", &source);
    let joins = [
        "unlisted HOME root use in src/demo.rs fn joined".to_string(),
        "unlisted HOME root use in src/demo.rs fn one_argument".to_string(),
    ];
    assert_other_rules(&files, &[], &joins, &[], &[]);

    let kind = "state folder pass";
    let expected = unlisted_later(
        kind,
        "src/demo.rs",
        &[
            "below",
            "bound",
            "captured",
            "constant",
            "handed",
            "literal",
            "old_constant",
            "qualified",
            "spelled",
            "turbofish",
            "twice",
            "twice",
            "wrapped",
        ],
    );
    assert_eq!(
        remaining_for(&files, &[], RemainingRows::default()),
        expected
    );

    // The pass table holds each use.
    let passes = [
        read_row("constant", 1),
        read_row("twice", 1),
        read_row("project", 1),
    ];
    let own = RemainingRows {
        passes: &passes,
        ..RemainingRows::default()
    };
    let mut left: Vec<String> = expected
        .into_iter()
        .filter(|line| !line.ends_with("fn constant") && !line.ends_with("fn twice"))
        .collect();
    left.extend(unlisted_later(kind, "src/demo.rs", &["twice"]));
    left.push("listed state folder pass not found in src/demo.rs fn project".to_string());
    assert_eq!(remaining_for(&files, &[], own), sorted(left));
}

/// SPEC-20261201-home-scan-remaining-misses AC-11: a use of these rules is held by a line of their
/// own tables and by nothing else, under the class rules of the rows; no line of another rule
/// moves; and every write of a function that only these tables class `Read` is a line of theirs.
#[test]
fn a_remaining_rule_use_is_held_by_its_own_table_alone() {
    const CALL: &str = "remaining resolver call";
    const JOIN: &str = "home-function join";
    const PASS: &str = "state folder pass";
    let source = r#"
use crate::user_assets::*;
fn gate(h: &Path) { home_write::check(h)?; }
fn globbed(h: &Path) { lock_path(h); }
fn joined(home: &Path, root: &Path) { root.join(MOAI_DIR); }
fn passed(home: &Path) { keep(home, MOAI_DIR); }
"#;
    let files = planted("src/demo.rs", source);
    let unlisted =
        |kind: &str, function: &str| format!("unlisted {kind} in src/demo.rs fn {function}");
    let missing = |kind: &str, function: &str| {
        format!("listed {kind} not found in src/demo.rs fn {function}")
    };
    let all = sorted(vec![
        unlisted(CALL, "globbed"),
        unlisted(JOIN, "joined"),
        unlisted(PASS, "passed"),
    ]);
    // The lines of the other rules come first. No planted use is one of theirs, and a line of an
    // earlier table holds none of these uses: it is a line of its own rule.
    assert_other_rules(&files, &[], &[], &[], &[]);
    let rows = [
        read_row("globbed", 1),
        read_row("joined", 1),
        read_row("passed", 1),
    ];
    let functions = ["globbed", "joined", "passed"];
    let not_found = |kind: &str| functions.map(|function| missing(kind, function));
    assert_eq!(
        differences(&files, &rows, &[], 0).earlier,
        not_found("HOME root use")
    );
    assert_eq!(
        differences(&files, &[], &rows, 0).newer,
        not_found("resolver call")
    );
    let later = LaterRows {
        calls: &rows,
        ..LaterRows::default()
    };
    assert_eq!(
        differences_with(&files, &[], &[], later, 0, true).later,
        not_found("later resolver call")
    );
    // The sources of the last part: a function that writes, with a helper that writes.
    const SHOW: Named = ("src/demo.rs", "show");
    const PUT: Named = ("src/demo.rs", "put");
    let writes = planted(
        "src/demo.rs",
        "fn show(p: &Path) { fs::write(p, b\"\"); sink.write_all(b\"\"); put(p); }\n\
         fn put(p: &Path) { fs::remove_file(p); }\n",
    );
    let show = [read_row("show", 0)];
    assert_other_rules(&writes, &[], &[], &[], &[]);
    assert_other_rules(
        &writes,
        &show,
        &[],
        &[write_line("show", "fs::write")],
        &[helper_line(SHOW, PUT)],
    );

    assert_eq!(remaining_for(&files, &[], RemainingRows::default()), all);

    let globbed = [read_row("globbed", 1)];
    let joined = [read_row("joined", 1)];
    let passed = [read_row("passed", 1)];
    let own = |calls, joins, passes| RemainingRows {
        calls,
        joins,
        passes,
        ..RemainingRows::default()
    };
    let lines = remaining_for(&files, &[], own(&globbed, &joined, &passed));
    assert!(lines.is_empty(), "{lines:?}");
    // No table of these rules holds the use of another.
    assert_eq!(
        remaining_for(&files, &[], own(&joined, &passed, &globbed)),
        sorted(vec![
            unlisted(CALL, "globbed"),
            unlisted(JOIN, "joined"),
            unlisted(PASS, "passed"),
            missing(CALL, "joined"),
            missing(JOIN, "passed"),
            missing(PASS, "globbed"),
        ])
    );

    // A line of an earlier or a later table holds none of these uses.
    let later = LaterRows {
        calls: &rows,
        joins: &rows,
        ..LaterRows::default()
    };
    assert_eq!(
        sorted(remaining_lines(
            &files,
            &rows,
            &rows,
            later,
            RemainingRows::default()
        )),
        all
    );

    // The class rules of the rows.
    let entry = [("src/demo.rs", "globbed", 1, Class::Entry, "pending")];
    let unknown = [("src/demo.rs", "joined", 1, Class::Unknown, "")];
    let silent = [("src/demo.rs", "passed", 1, Class::WayOut, "")];
    assert_eq!(
        remaining_for(&files, &[], own(&entry, &unknown, &silent)),
        sorted(vec![
            "remaining resolver call table: src/demo.rs fn globbed: no call of the write check"
                .to_string(),
            "remaining join table: src/demo.rs fn joined: not read yet".to_string(),
            "remaining pass table: src/demo.rs fn passed: no reason given".to_string(),
        ])
    );
    // A line may stand under an entry of an earlier table or of a table of these rules.
    let under = [(
        "src/demo.rs",
        "passed",
        1,
        Class::Under,
        "src/demo.rs::gate",
    )];
    let gate = ("src/demo.rs", "gate", 0, Class::Entry, "pending");
    let calls = [globbed[0], gate];
    for lines in [
        remaining_for(&files, &[gate], own(&globbed, &joined, &under)),
        remaining_for(&files, &[], own(&calls, &joined, &under)),
    ] {
        assert!(lines.is_empty(), "{lines:?}");
    }
    assert_eq!(
        remaining_for(&files, &[], own(&globbed, &joined, &under)),
        ["remaining pass table: src/demo.rs fn passed: under `src/demo.rs::gate`, which is no entry row"]
    );

    // A function that only a table of these rules classes `Read`: each write it holds or reaches
    // is a line of these rules.
    let none: &[Row] = &[];
    let method = method_line("show", "write_all");
    let every = sorted(vec![
        write_line("show", "fs::write"),
        method.clone(),
        remaining_pair(SHOW, PUT),
    ]);
    for (calls, joins, passes) in [
        (&show[..], none, none),
        (none, &show[..], none),
        (none, none, &show[..]),
    ] {
        assert_eq!(
            remaining_for(&writes, &[], own(calls, joins, passes)),
            every
        );
        // `Read` in an earlier or a later table too: the older rules report their writes.
        assert_eq!(
            remaining_for(&writes, &show, own(calls, joins, passes)),
            std::slice::from_ref(&method)
        );
        let later = LaterRows {
            calls: &show,
            ..LaterRows::default()
        };
        assert_eq!(
            remaining_lines(&writes, &[], &[], later, own(calls, joins, passes)),
            std::slice::from_ref(&method)
        );
    }
    let way_out = [("src/demo.rs", "show", 0, Class::WayOut, "why")];
    let lines = remaining_for(&writes, &[], own(&way_out, none, none));
    assert!(lines.is_empty(), "{lines:?}");
}

/// SPEC-20261201-home-scan-remaining-misses AC-12: a function a table of these rules classes
/// `Resolver` is on one of the three resolver call lists, else it is a line; a use of a function on
/// the list of these rules is a use of theirs alone.
#[test]
fn a_resolver_of_a_remaining_table_is_listed_and_counted_apart() {
    const LIST: &[Named] = &[("src/demo/rules.rs", "state_file")];
    let files = planted("src/demo.rs", "fn forward() {}\n");
    let resolver = |file: &'static str, function: &'static str| -> Row {
        (file, function, 0, Class::Resolver, "returns a path")
    };
    let forward = [resolver("src/demo.rs", "forward")];
    let line = off_list_line("src/demo.rs", "forward");
    let own = |resolvers, calls, joins, passes| RemainingRows {
        resolvers,
        calls,
        joins,
        passes,
        ..RemainingRows::default()
    };
    let none: &[Row] = &[];
    // The sources of the later parts: the uses of a function of the list of these rules, and one
    // such use under an earlier table. The lines of the other rules for them come first.
    let rules = "pub fn state_file(h: &Path) -> PathBuf { h.join(\"x\") }\n\
                 fn bare(h: &Path) { state_file(h); }\n\
                 fn own(h: &Path) { Self::state_file(h); }\n";
    let demo = r#"
use crate::demo::rules::state_file;
fn imported(h: &Path) { state_file(h); }
fn qualified(h: &Path) { crate::demo::rules::state_file(h); }
fn short(h: &Path) { rules::state_file(h); }
fn passed(h: Option<&Path>) { h.map(state_file); }
fn returned() -> Pick { return state_file; }
// None of these.
fn local(h: &Path) { let state_file = h.join("x"); read(state_file); }
fn method(h: &Home) { h.state_file(); }
fn other(h: &Path) { other::state_file(h); }
#[cfg(test)]
mod tests {
    fn fixture(h: &Path) { crate::demo::rules::state_file(h); }
}
"#;
    let uses = vec![
        ("src/demo.rs".to_string(), demo.to_string()),
        ("src/demo/rules.rs".to_string(), rules.to_string()),
    ];
    assert_other_rules(&uses, &[], &[], &[], &[]);
    let held = planted(
        "src/demo.rs",
        "fn writer(h: &Path) { crate::demo::rules::state_file(h); }\n",
    );
    let writer = [read_row("writer", 1)];
    let writer_later = LaterRows {
        calls: &writer,
        ..LaterRows::default()
    };
    let lines = differences_with(&held, &[], &writer, writer_later, 0, true);
    assert_eq!(
        lines.newer,
        ["listed resolver call not found in src/demo.rs fn writer"]
    );
    assert_eq!(
        lines.later,
        ["listed later resolver call not found in src/demo.rs fn writer"]
    );

    // A line of each table alone, and one line when all three hold the function.
    for (calls, joins, passes) in [
        (&forward[..], none, none),
        (none, &forward[..], none),
        (none, none, &forward[..]),
        (&forward[..], &forward[..], &forward[..]),
    ] {
        assert_eq!(
            remaining_for(&files, &[], own(&[], calls, joins, passes)),
            std::slice::from_ref(&line)
        );
    }
    // A name that the list holds for another file is not on the list.
    const OTHER_FILE: &[Named] = &[("src/other.rs", "forward")];
    assert_eq!(
        remaining_for(&files, &[], own(OTHER_FILE, &forward, none, none)),
        [line]
    );
    // A function of any of the three lists is no line.
    let listed = [
        resolver("src/demo/rules.rs", "state_file"),
        resolver("src/user_assets.rs", "lock_path"),
        resolver("src/apply.rs", "receipt_path"),
        ("src/demo.rs", "forward", 0, Class::Read, "reads only"),
    ];
    let lines = remaining_for(&files, &[], own(LIST, &listed, &listed, &listed));
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        remaining_for(&files, &[], own(&[], &listed, none, none)),
        [off_list_line("src/demo/rules.rs", "state_file")]
    );

    // The uses of a function of the list of these rules.
    let kind = "remaining resolver call";
    let mut expected = unlisted_later(
        kind,
        "src/demo.rs",
        &["imported", "passed", "qualified", "returned", "short"],
    );
    expected.extend(unlisted_later(kind, "src/demo/rules.rs", &["bare", "own"]));
    assert_eq!(
        remaining_for(&uses, &[], own(LIST, none, none, none)),
        sorted(expected)
    );
    let lines = remaining_for(&uses, &[], RemainingRows::default());
    assert!(lines.is_empty(), "{lines:?}");

    // The call table of these rules holds such a use; a line of an earlier table does not.
    let call = unlisted_later(kind, "src/demo.rs", &["writer"]);
    let lines = remaining_for(&held, &[], own(LIST, &writer, none, none));
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        remaining_lines(
            &held,
            &[],
            &writer,
            writer_later,
            own(LIST, none, none, none)
        ),
        call
    );
    // A use of a function of an earlier list is no use of these rules.
    let files = planted(
        "src/demo.rs",
        "fn writer(h: &Path) { user_assets::lock_path(h); }\n",
    );
    let lines = remaining_for(&files, &[], own(LIST, none, none, none));
    assert!(lines.is_empty(), "{lines:?}");
}

/// SPEC-20261201-home-scan-remaining-misses AC-14: handed planted sources and tables, the function
/// that runs the checked-in sources fails or observes the lines of these rules as the checked-in
/// switch says, holds them with the tables it is handed, and still fails on every earlier line.
#[test]
fn the_repository_run_judges_the_remaining_rules_with_their_switch() {
    const LIST: &[Named] = &[("src/demo/rules.rs", "state_file")];
    let handed = "fn handed(h: &Path) { crate::demo::rules::state_file(h); }\n";
    let line = "unlisted remaining resolver call in src/demo.rs fn handed".to_string();
    let run = |source: &str, calls: &[Row]| {
        let own = RemainingRows {
            resolvers: LIST,
            calls,
            ..RemainingRows::default()
        };
        let files = planted("src/demo.rs", source);
        full_repository_run(&files, &[], &[], LaterRows::default(), own, 0)
    };
    let expected = if REMAINING_RULES_ENFORCED {
        ((Err(line.clone()), Vec::new(), Vec::new()), Vec::new())
    } else {
        ((Ok(()), Vec::new(), Vec::new()), vec![line.clone()])
    };
    assert_eq!(run(handed, &[]), expected);
    // The run holds the use with the table it is handed.
    assert_eq!(
        run(handed, &[read_row("handed", 1)]),
        ((Ok(()), Vec::new(), Vec::new()), Vec::new())
    );
    // A line of an earlier rule still fails the run.
    let source = format!("{handed}fn added(h: &Path) {{ home_root::path(h); }}\n");
    let earlier = "unlisted HOME root use in src/demo.rs fn added".to_string();
    let expected = if REMAINING_RULES_ENFORCED {
        let failing = format!("{earlier}\n{line}");
        ((Err(failing), Vec::new(), Vec::new()), Vec::new())
    } else {
        ((Err(earlier), Vec::new(), Vec::new()), vec![line])
    };
    assert_eq!(run(&source, &[]), expected);
}

/// The resolver call table of the checked-in sources: for each function that uses a function of
/// `RESOLVER_CALLS`, how often and what it does about the check. A use gets a line after its
/// function has been read; a function that no class describes truthfully gets none, so its use
/// stays a line that fails the run.
const CALL_ROWS: &[Row] = &[
    ("src/agent_install.rs", "apply_with_replace", 2, Class::Entry, "cli: agents-home-apply"),
    ("src/agent_install.rs", "new_receipt_dir", 1, Class::Under, "src/agent_install.rs::apply_with_replace"),
    ("src/agent_install.rs", "read_state", 1, Class::Read, "reads the agent state record; writes nothing"),
    ("src/agent_install.rs", "revert_in", 3, Class::Entry, "cli: agents-home-revert"),
    ("src/apply.rs", "before_bytes_path", 1, Class::Read, "finds the kept before bytes of a file and reads their link status; writes nothing"),
    ("src/apply.rs", "check_switched_receipts", 1, Class::Entry, "cli: project-apply"),
    ("src/apply.rs", "receipt", 1, Class::Read, "names the receipt file a command is about to write, for its list of HOME files; writes nothing"),
    ("src/apply.rs", "receipt_path", 1, Class::Resolver, "returns a receipt file path; writes nothing"),
    // Every apply asks the check of a switched receipt store before it keeps any before bytes.
    ("src/apply.rs", "save_before_bytes", 1, Class::Under, "src/apply.rs::check_switched_receipts"),
    ("src/auto_update.rs", "should_check", 1, Class::Read, "reads the last auto-update check marker to answer whether the daily window passed; writes nothing"),
    ("src/auto_update.rs", "write_last_check", 1, Class::Under, "src/auto_update.rs::check"),
    ("src/auto_update.rs", "write_pending", 1, Class::Under, "src/auto_update.rs::check"),
    ("src/build_number.rs", "place", 1, Class::Read, "names the record place and writes nothing; `next_at` checks before it and `show` only reads"),
    ("src/card/run_record.rs", "dir", 1, Class::Resolver, "returns the folder of the run records; the writer and the reader both warn or name it and go on, and no result depends on it"),
    ("src/card/run_record.rs", "read_all", 1, Class::Read, "reads the record folder; writes nothing"),
    ("src/card/run_record.rs", "write", 1, Class::BestEffort, "the run record never fails its command: the body calls the write check and a refusal only warns and stops the writing"),
    ("src/check_contract.rs", "of", 1, Class::Read, "names the record folder and writes nothing; `write` runs the write check before it writes"),
    ("src/claim.rs", "journal_root", 1, Class::Resolver, "returns the claim journal folder of the environment HOME"),
    ("src/participation.rs", "read_with_bytes", 1, Class::Read, "reads the participation record; writes nothing"),
    ("src/participation.rs", "record_shown", 1, Class::BestEffort, "remembers a shown failure; checks HOME and its caller ignores a refusal"),
    ("src/participation.rs", "report", 1, Class::Read, "names the record path in the answer"),
    ("src/participation.rs", "set", 1, Class::Under, "src/participation.rs::set"),
    ("src/gate_schedule.rs", "new_receipt_dir", 1, Class::Under, "src/gate_schedule.rs::apply"),
    ("src/gate_schedule.rs", "plan", 4, Class::Read, "plans the gate schedule and prints its enable and disable commands; writes nothing"),
    ("src/go_settings_clean.rs", "chosen_launcher", 1, Class::Read, "picks the launcher the settings should call; it may start it as `statusline --help` to try it and writes nothing itself"),
    ("src/home_layout.rs", "check_root_in", 1, Class::Read, "reads the metadata of the layout root; writes nothing"),
    ("src/home_layout.rs", "rust_path_in", 1, Class::Resolver, "returns a path below the layout root"),
    ("src/home_root.rs", "backup_root", 1, Class::Resolver, "returns the backup folder, or refuses a HOME that cannot take one; writes nothing"),
    ("src/home_root.rs", "is_not_a_folder", 1, Class::Read, "reads the metadata of the state root; writes nothing"),
    ("src/home_routing.rs", "apply_with_replace", 1, Class::Entry, "cli: home-routing-apply"),
    ("src/home_routing.rs", "new_receipt_dir", 2, Class::Under, "src/home_routing.rs::apply_with_replace"),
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
    ("src/key_vault.rs", "check_state_folder", 1, Class::Read, "reads the metadata of the state folder for the named reads and writes; writes nothing"),
    // The live records and the pick (SPEC-20261226-glm-key-random-share): the launcher's
    // glm read (src/session.rs glm_token) enters the pick, and a single-name binding or a
    // `--key` override enters the record directly; both entries run the write check in their
    // own bodies, and the pick's critical section covers the sweep and the lock take under it.
    ("src/key_vault.rs", "count_live", 1, Class::Read, "counts a key's live records by their locks; writes nothing"),
    ("src/key_vault.rs", "live_record_path", 1, Class::Resolver, "returns the live record path of a key"),
    ("src/key_vault.rs", "pick_live", 2, Class::Entry, "cli: glm launch"),
    ("src/key_vault.rs", "read_home_receipt", 1, Class::Read, "reads a HOME receipt under the private file rules; writes nothing"),
    ("src/key_vault.rs", "record_live_with", 2, Class::Entry, "cli: glm launch"),
    ("src/key_vault.rs", "sweep_live", 1, Class::Under, "src/key_vault.rs::pick_live"),
    ("src/key_vault.rs", "take_pick_lock", 1, Class::Under, "src/key_vault.rs::pick_live"),
    ("src/key_vault.rs", "vault_dir", 1, Class::Resolver, "returns the vault folder"),
    // Every caller asks the check first: `key-import-apply`, `keys-revert`, the keys layer of
    // `update_command_core`, and the model stage and its revert in `src/update_models.rs`.
    ("src/key_vault.rs", "write_home_receipt", 1, Class::Under, "src/ops/key_import_apply.rs::run"),
    ("src/lane_registry.rs", "mark_leader_registered", 1, Class::BestEffort, "the leader mark must not fail a registration; a HOME that the check refuses is skipped"),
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
    ("src/spec.rs", "leader_record", 1, Class::Read, "reads the leader mark and the names ledger records are signed with; writes nothing"),
    ("src/star_ask.rs", "load", 1, Class::Read, "reads the stored report consent; writes nothing"),
    ("src/star_ask.rs", "star_ask_dismissed", 1, Class::Read, "asks whether the dismissal marker is there; writes nothing"),
    ("src/star_ask.rs", "store", 2, Class::Entry, "no_runtime: no product caller"),
    ("src/star_ask.rs", "write_state_marker", 1, Class::Entry, "cli: star-ask --dismiss"),
    ("src/tidy/apply.rs", "apply_with", 1, Class::Entry, "cli: tidy-apply"),
    ("src/tidy/restore.rs", "restore", 1, Class::Entry, "cli: tidy-restore"),
    ("src/update.rs", "apply_update_in", 4, Class::Entry, "cli: update-apply"),
    ("src/update.rs", "clear_installed_pending", 1, Class::WayOut, "clean-up after /moai update applied the layers: removes the installed-not-applied marker file below the state folder"),
    ("src/update.rs", "installed_pending_file", 1, Class::Resolver, "returns the installed-not-applied marker file through the auto-update folder; writes nothing"),
    ("src/update.rs", "last_check_file", 1, Class::Resolver, "returns the last auto-update check marker file through the auto-update folder; writes nothing"),
    ("src/update.rs", "read_installed_pending", 1, Class::Read, "reads the installed-not-applied marker; writes nothing"),
    ("src/update.rs", "models_saved", 1, Class::Read, "asks whether the launcher settings save a model; reads only"),
    ("src/update.rs", "plan_update_in", 1, Class::Read, "plans the update from the receipts and the folders; writes nothing"),
    ("src/update.rs", "record_version_only", 2, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update.rs", "resolve_host_receipt", 3, Class::Read, "reads this installation's and the earlier installations' host receipts; writes nothing"),
    ("src/update.rs", "run_backup_then_replace", 1, Class::Under, "src/update.rs::apply_update_in"),
    // The callers in `src/recovery.rs` run under `recovery_apply`, after its own check.
    ("src/update.rs", "save_host_receipt", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update/switch.rs", "apply_for", 1, Class::Entry, "cli: update --confirm-switch"),
    ("src/update/switch.rs", "plan_for", 1, Class::Read, "previews the name switch; it may start the build's launcher with `--version` and writes nothing itself"),
    ("src/update/switch.rs", "revert", 1, Class::Entry, "cli: update --revert-switch"),
    ("src/update_cleanup.rs", "apply", 1, Class::Entry, "cli: cleanup-apply"),
    ("src/update_cleanup.rs", "projection_items", 1, Class::Read, "lists the skill folder files the package does not hold for the clean-up plan; reads only"),
    ("src/update_models.rs", "config_models", 1, Class::Entry, "cli: config models"),
    ("src/update_models.rs", "models_shown", 1, Class::Read, "reads the saved model settings; writes nothing"),
    ("src/update_models.rs", "report", 1, Class::Read, "reads the saved model settings; writes nothing"),
    ("src/update_models.rs", "revert", 1, Class::Entry, "cli: models-revert"),
    ("src/update_models.rs", "stage_with_from", 1, Class::Entry, "cli: models stage"),
    ("src/update_tux.rs", "models_done", 1, Class::Read, "shows the settings path in the result line; writes nothing"),
    // `add` and `remove` each call the check first, then publish the marker of a new HOME. A
    // writer that both reach is listed under `add`; `write_journal` is reached from `add` alone.
    ("src/user_assets.rs", "acquire_user_lock", 2, Class::Under, "src/user_assets.rs::add"),
    ("src/user_assets.rs", "add", 1, Class::Entry, "cli: bundle add"),
    ("src/user_assets.rs", "clear_journal", 1, Class::Under, "src/user_assets.rs::add"),
    ("src/user_assets.rs", "load_journal", 1, Class::Read, "reads the bundle journal; writes nothing"),
    ("src/user_assets.rs", "load_manifest", 1, Class::Read, "reads the bundle record; writes nothing"),
    ("src/user_assets.rs", "remove", 1, Class::Entry, "cli: bundle remove"),
    ("src/user_assets.rs", "save_manifest", 1, Class::Under, "src/user_assets.rs::add"),
    ("src/user_assets.rs", "write_journal", 2, Class::Under, "src/user_assets.rs::add"),
    // Its only write under HOME goes through `Journal::open`, which checks a journal switched
    // into a HOME before it makes anything.
    ("src/worktree.rs", "open_locked_journal_in", 1, Class::Under, "src/claim.rs::open"),
    ("src/worktree_gc.rs", "apply_planned", 1, Class::Entry, "cli: worktree-remove-apply (the whole plan and the confirmed lines), worktree-gc-apply and the landing cleanup"),
    ("src/worktree_gc.rs", "check_homes_touched", 1, Class::Entry, "cli: worktree-gc-apply"),
    ("src/worktree_gc.rs", "plan_settled", 2, Class::Read, "plans the worktree clean-up from git, processes and ledger claims; writes nothing"),
];

/// The later resolver call table of the checked-in sources: the uses of a listed function that
/// only a later rule counts.
#[rustfmt::skip]
const LATER_CALL_ROWS: &[Row] = &[
    // The way out: SPEC-20261127-home-write-check leaves `apply-recover` unchecked, because it
    // only reads a receipt that may be switched into HOME. `agents-merge-revert` calls it too.
    ("src/apply.rs", "recover_writes", 1, Class::Read, "lists the files the recovery of a receipt would write, for the HOME list of a pick revert; it only reads the receipt"),
    ("src/apply.rs", "recover_in", 1, Class::WayOut, "the undo of an apply works on a refused HOME; it only reads the receipt and the before bytes, which may be switched into HOME, and writes only the files below the given project that the receipt names as published"),
    // It asks the check of the store itself. A first launch and `profile::apply_in`, which
    // `project-apply` reaches, call it.
    ("src/apply.rs", "check_switched_receipts_of_id", 1, Class::Entry, "cli: project-apply"),
    // Every caller asks before its first change: `agents_apply_amended_asking` (so `agents-apply`
    // and `generation-apply`), `profile::apply_in_asking`, `ci_apply` and the apply of
    // `src/github_templates.rs`.
    ("src/apply.rs", "save", 1, Class::Under, "src/apply.rs::check_switched_receipts"),
    // The auto-update child SPEC-20261204-auto-install-update added: the check child runs
    // quietly from the scheduler, `install` swaps the verified bytes into the versions folder.
    ("src/auto_update.rs", "install", 1, Class::Under, "src/auto_update.rs::check"),
    ("src/auto_update.rs", "installed_build", 1, Class::Read, "reads the bin link the launcher names; writes nothing"),
    ("src/auto_update.rs", "off_by_setting", 1, Class::Read, "reads the auto-update setting; a key that is not a boolean counts as off; writes nothing"),
    ("src/branch_gc.rs", "reserved", 1, Class::Read, "reads the active reservations of the ledger opened read-only; writes nothing"),
    ("src/card/precheck.rs", "precheck", 1, Class::Read, "reads the ledger opened read-only and the git state; writes nothing"),
    ("src/claim.rs", "acquire_cli", 1, Class::Under, "src/claim.rs::open"),
    ("src/claim.rs", "journal_root_in", 1, Class::Resolver, "returns the claim journal folder of the HOME it is given, or the project side one"),
    ("src/claim.rs", "release_cli", 1, Class::Under, "src/claim.rs::open"),
    ("src/claim.rs", "show_cli", 1, Class::Read, "reads one claim of the journal opened for reading; writes nothing"),
    ("src/handoff.rs", "open_journal", 1, Class::Under, "src/claim.rs::open"),
    ("src/home_layout.rs", "rust_path", 1, Class::Resolver, "returns the path of a HOME item in this generation's layout"),
    ("src/home_routing/rules.rs", "plan_folder", 1, Class::Read, "plans the routing of one rules folder, naming the backup folder; writes nothing"),
    ("src/home_routing/rules.rs", "remove_legacy_flow", 1, Class::Under, "src/home_routing.rs::apply_with_replace"),
    ("src/home_workdir.rs", "go_worktrees_root", 1, Class::Resolver, "returns the Go generation's worktrees folder below the state folder"),
    ("src/home_workdir.rs", "location_of", 2, Class::Read, "compares a path with the worktree folders of the HOME and the project; writes nothing"),
    ("src/home_workdir.rs", "projects_root", 1, Class::Resolver, "returns the projects folder of the state folder"),
    ("src/home_workdir.rs", "reports_dir", 1, Class::Resolver, "returns the reports folder of a project; creates nothing"),
    ("src/home_workdir.rs", "reports_root", 1, Class::Resolver, "returns the reports folder of the state folder"),
    ("src/home_workdir.rs", "service_dir", 1, Class::Resolver, "returns the folder of a service below the state folder"),
    ("src/home_workdir.rs", "worktrees_root", 1, Class::Resolver, "returns the earlier worktrees folder of the state folder"),
    // Its only product caller is `key-use`.
    ("src/key_vault.rs", "bind", 2, Class::Under, "src/ops/key_use.rs::run"),
    ("src/key_vault.rs", "binding", 2, Class::Read, "reads the binding record of a project under the private file rules; writes nothing"),
    ("src/key_vault.rs", "binding_path", 1, Class::Resolver, "returns the binding record path of a project folder"),
    ("src/key_vault.rs", "bound_projects", 2, Class::Read, "lists the vault folders for the records that name a key; writes nothing"),
    ("src/key_vault.rs", "check_named_folders", 1, Class::Read, "checks the state, vault and entry folders for a named read or write; writes nothing"),
    // Only `write_entry` calls it, so its callers' check covers it: `key-set`,
    // `key-import-apply`, the keys layer of `update_command_core` and the model stage of
    // `src/update_models.rs`.
    ("src/key_vault.rs", "ensure_master", 2, Class::Under, "src/ops/key_set.rs::run"),
    ("src/key_vault.rs", "entry_digest", 3, Class::Read, "reads a vault entry under the private file rules and digests it; writes nothing"),
    ("src/key_vault.rs", "entry_path", 1, Class::Resolver, "returns the file path of a vault entry"),
    ("src/key_vault.rs", "has_entries", 1, Class::Read, "lists the vault folders for a stored entry; writes nothing"),
    ("src/key_vault.rs", "import_plan_inner", 1, Class::Read, "reads the legacy key files and the vault entry for the import plan; writes nothing"),
    ("src/key_vault.rs", "load_master", 1, Class::Read, "reads the machine key under the private file rules; writes nothing"),
    ("src/key_vault.rs", "master_path", 1, Class::Resolver, "returns the machine key path"),
    ("src/key_vault.rs", "read_entry", 4, Class::Read, "reads and decrypts a vault entry; writes nothing"),
    // The preview of `key-remove` passes no confirmation and returns before the removal.
    ("src/key_vault.rs", "remove", 3, Class::Under, "src/ops/key_remove.rs::run"),
    // Its only product caller is `update_keys::revert`, whose only one is `keys-revert`.
    ("src/key_vault.rs", "remove_if_digest", 1, Class::Under, "src/ops/keys_revert.rs::run"),
    ("src/key_vault.rs", "scope_dir", 1, Class::Resolver, "returns the vault folder of a scope"),
    ("src/key_vault.rs", "status", 1, Class::Read, "reports whether a vault entry is there and decrypts; writes nothing"),
    // Its only product caller is `key-use`.
    ("src/key_vault.rs", "unbind", 2, Class::Under, "src/ops/key_use.rs::run"),
    // Reached through `set` and `set_new`, and every caller asks the check first: `key-set`,
    // `key-import-apply`, the keys layer of `update_command_core` and the model stage of
    // `src/update_models.rs`.
    ("src/key_vault.rs", "write_entry", 4, Class::Under, "src/ops/key_set.rs::run"),
    // It asks the check of the HOME before `apply_at`, which has no other product caller.
    ("src/layout.rs", "apply_cli", 1, Class::Entry, "cli: layout-apply"),
    ("src/layout.rs", "default_home_root", 1, Class::Resolver, "returns the home state root of the environment HOME"),
    ("src/layout.rs", "plan_cli", 1, Class::Read, "measures the stores for the layout plan; writes nothing"),
    ("src/layout.rs", "switched_dir", 1, Class::Resolver, "returns the switched store folder of the environment HOME"),
    ("src/layout.rs", "switched_dir_checked", 2, Class::Resolver, "returns a switched store folder after reading it for links; writes nothing"),
    ("src/layout.rs", "switched_dir_in", 1, Class::Resolver, "returns the switched store folder of the HOME it is given"),
    ("src/layout.rs", "switched_dir_of_id", 1, Class::Resolver, "returns the switched store folder a project id names"),
    ("src/ledger/command.rs", "plan_for", 1, Class::Read, "computes the register plan, opening an existing ledger read-only; writes nothing"),
    // It writes only through `register_with_report`.
    ("src/ledger/command.rs", "register_apply", 1, Class::Under, "src/ledger/open.rs::register_with_report"),
    ("src/ledger/command.rs", "status", 1, Class::Read, "reads the ledger folders and the ledger opened read-only; writes nothing"),
    ("src/ledger/open.rs", "open_read_only_within", 1, Class::Read, "opens an existing ledger read-only with its own busy timeout"),
    ("src/ledger/open.rs", "open_write", 1, Class::Entry, "cli: card add"),
    ("src/ledger/open.rs", "register_with_report", 1, Class::Entry, "cli: ledger-register-apply"),
    // The first pass reads only; `lock_recovery` comes before the first write.
    ("src/ledger/recover.rs", "apply_with_suffix_hooked", 1, Class::Under, "src/ledger/recover.rs::lock_recovery"),
    // Takes the `RecoveryLock` that only `lock_recovery` builds.
    ("src/ledger/recover.rs", "install_recovered", 1, Class::Under, "src/ledger/recover.rs::lock_recovery"),
    ("src/ledger/recover.rs", "prepare", 1, Class::Read, "reads the source and the target state and builds the rows in memory; writes nothing"),
    ("src/ledger/recover.rs", "queries", 1, Class::Read, "reads the active reservations of the source for the plan; writes nothing"),
    // Takes the `RecoveryLock` that only `lock_recovery` builds.
    ("src/ledger/recover.rs", "set_aside_damaged", 1, Class::Under, "src/ledger/recover.rs::lock_recovery"),
    ("src/ledger_recover.rs", "gather", 1, Class::Read, "reads the claim journal, the reservations and the worktrees for the recovery plan; writes nothing"),
    // The model step looks whether the shared entry is there before it asks about replacing it.
    ("src/model_effort_questions.rs", "glm_key_step_in", 1, Class::Under, "src/update_models.rs::stage_with_from"),
    ("src/recovery.rs", "known_good", 1, Class::Read, "reads a known-good copy for the recovery; writes nothing"),
    ("src/update.rs", "adopt_backup", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update.rs", "plan_update_in", 1, Class::Read, "plans the update from the receipts and the folders; writes nothing"),
    ("src/update.rs", "run_backup_then_replace", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update_keys.rs", "plan", 1, Class::Read, "plans the keys layer from the legacy files and the vault entry; writes nothing"),
    ("src/update_keys.rs", "revert", 1, Class::Under, "src/ops/keys_revert.rs::run"),
    ("src/worktree.rs", "active_records", 1, Class::Read, "reads the events of the claim journal opened for reading; writes nothing"),
    ("src/worktree.rs", "load_record", 1, Class::Read, "reads one claim or a record file; writes nothing"),
    ("src/worktree_gc.rs", "read_claims", 1, Class::Read, "reads the active worktrees and branches of the ledger opened read-only; writes nothing"),
    ("src/worktree_gc.rs", "work_roots", 1, Class::Resolver, "returns the folders worktrees are looked for in"),
    ("src/worktree_move.rs", "plan", 1, Class::Read, "worktree move preview; writes nothing"),
];

/// The later join table of the checked-in sources: the joins that only a later rule counts, those
/// of a state folder alias.
#[rustfmt::skip]
const LATER_JOIN_ROWS: &[Row] = &[
    ("src/home_layout.rs", "check_root_in", 1, Class::Read, "reads the metadata of the layout root; writes nothing"),
    ("src/home_workdir.rs", "root", 1, Class::Resolver, "returns the state folder of the HOME it is given"),
];

/// The helper write exception list of the checked-in sources: the pairs of a `Read` function and
/// a function it calls that writes, each read and found to write on no HOME.
#[rustfmt::skip]
const HELPER_WRITE_EXCEPTIONS: &[HelperException] = &[
    (("src/card/command.rs", "export"), ("src/card/export_dir.rs", "write"), "writes only into the --out folder the user names; `resolve_out` refuses a folder inside the HOME state folder before the write"),
    (("src/recovery.rs", "known_good"), ("src/recovery.rs", "known_good_path"), "`known_good_path` reaches a write only through `host_receipt_path`, which it calls with `create` false"),
    (("src/recovery.rs", "prior_candidate"), ("src/update.rs", "host_receipt_path"), "passes `create` false, so no folder is made"),
    (("src/recovery.rs", "recovery_plan"), ("src/recovery.rs", "classify_file"), "`classify_file` reaches a write only through `known_good` and its `known_good_path`, whose `host_receipt_path` call passes `create` false"),
    (("src/recovery.rs", "recovery_plan"), ("src/recovery.rs", "prior_restore"), "`prior_restore` reaches a write only through `prior_candidate`, whose `host_receipt_path` call passes `create` false"),
    (("src/recovery.rs", "recovery_plan"), ("src/update.rs", "host_receipt_path"), "passes `create` false, so no folder is made"),
    (("src/update.rs", "plan_update_in"), ("src/update.rs", "resolve_host_receipt"), "`resolve_host_receipt` reaches a write only through `host_receipt_path`, and every one of its calls passes `create` false"),
    (("src/update.rs", "resolve_host_receipt"), ("src/update.rs", "host_receipt_path"), "every call passes `create` false, so no folder is made"),
    (("src/update_cleanup.rs", "projection_items"), ("src/update.rs", "resolve_host_receipt"), "`resolve_host_receipt` reaches a write only through `host_receipt_path`, and every one of its calls passes `create` false"),
];

// The resolver call list, the tables and the lists of the rules of
// SPEC-20261201-home-scan-remaining-misses for the checked-in sources. A line gets its row or
// entry after its function has been read.

/// The resolver call list of these rules: the functions that a table of these rules classes
/// `Resolver` and neither earlier list holds.
const REMAINING_RESOLVER_CALLS: &[Named] = &[("src/home_routing/rules.rs", "state_file")];

/// The call table of these rules: the uses that come through a glob import, and the uses of a
/// function of `REMAINING_RESOLVER_CALLS`.
#[rustfmt::skip]
const REMAINING_CALL_ROWS: &[Row] = &[
    ("src/home_routing/rules.rs", "read_rules_state", 2, Class::Read, "reads the link status of the routing state folder and the state file of a config folder; writes nothing"),
    ("src/home_routing/rules.rs", "recorded_legacy_flow_digests", 1, Class::Read, "lists the routing receipts and reads the flow rule digests they record; writes nothing"),
    // Only `apply_folder` calls it, and only `apply_with` calls that, after its own check.
    ("src/home_routing/rules.rs", "remove_old_block", 1, Class::Under, "src/home_routing.rs::apply_with_replace"),
    // Only `revert_in` calls it, after its own check.
    ("src/home_routing/rules.rs", "revert_entry", 1, Class::Under, "src/home_routing.rs::revert_in"),
    ("src/home_routing/rules.rs", "state_file", 1, Class::Resolver, "returns the state file path of a config folder; writes nothing"),
    // `write_rules_file` calls it under `apply_with`; `revert_entry` calls it too, under the
    // check of `revert_in`.
    ("src/home_routing/rules.rs", "update_rules_state", 1, Class::Under, "src/home_routing.rs::apply_with_replace"),
];

/// The join table of these rules: the home-function joins that may be on a HOME.
#[rustfmt::skip]
const REMAINING_JOIN_ROWS: &[Row] = &[
    ("src/heavy_slot.rs", "of", 1, Class::Read, "names the retired build root below the HOME, to compare a cargo target folder with it; reads paths and asks git where the working folder is; writes nothing itself"),
    ("src/install.rs", "inspect", 1, Class::Read, "reads whether the working folder, which may be the HOME, holds a state folder; writes nothing itself"),
    ("src/install.rs", "moai_candidates", 1, Class::Read, "looks for a candidate binary below the folder `CLAUDE_PROJECT_DIR` names, which may be the HOME, and does not start a file that only this place finds; writes nothing itself, and the candidates it starts are the process start of `probe_args_env`"),
    ("src/state_root.rs", "classify_inner", 1, Class::Read, "classifies the state folder of the project root or the HOME it is given; reads only"),
];

/// The pass table of these rules: the folder passes.
#[rustfmt::skip]
const REMAINING_PASS_ROWS: &[Row] = &[
    ("src/home_retire.rs", "plan", 1, Class::Read, "hands the HOME and a folder below the state folder to `nested_checkouts_under`, which reads folder entries and link status; writes nothing"),
    ("src/home_state.rs", "plan", 1, Class::Read, "hands the HOME and the state folder name to `nested_checkouts_under`, which reads folder entries and link status; writes nothing"),
    ("src/home_state.rs", "plan_selective", 1, Class::Read, "hands the HOME and a folder below the state folder to `nested_checkouts_under`, which reads folder entries and link status; writes nothing"),
    ("src/update_cleanup.rs", "moai_items", 1, Class::Read, "hands the HOME and the state folder name to `real_dirs`, which reads the link status of each part; writes nothing"),
];

/// The home-function joins that are on no HOME.
#[rustfmt::skip]
const NON_HOME_JOINS: &[CountedEntry] = &[
    (("src/hook_latency.rs", "measure_in"), 2, "both joins are below the `project` folder made under the `root` argument; the one product caller, `measure`, passes a new temporary folder"),
];

/// The process start list of these rules: a function that starts a process, how many functions
/// classed `Read` reach it, and why the process it starts needs no write check. Each reason covers
/// the arguments those functions reach it with, as read in the sources; what the started program
/// itself writes, or a program that the git configuration of the user starts, is not verified.
/// `probe_args_env` of `src/install.rs` starts whatever file is at a launcher or candidate path, so
/// its reason cannot say that the program writes nothing; it says that the program is given a
/// temporary HOME of its own, which a test checks (SPEC-20261201-install-probe-home).
#[rustfmt::skip]
const PROCESS_STARTS: &[CountedEntry] = &[
    (("src/card/precheck.rs", "git"), 1, "starts git with optional locks off; its one caller asks only `rev-parse` of the upstream and `log` of one ref given after `--end-of-options`; both are queries of the project; what git does under the user's configuration is not verified"),
    (("src/identity.rs", "rev_parse"), 7, "starts git `rev-parse` with optional locks off and two fixed query argument lists, in the folder asked about, with the HOME given as its HOME when that differs from the process HOME; no argument names a file to write; what git does under that configuration is not verified"),
    (("src/install.rs", "probe_args_env"), 4, "starts the program a caller found, with a cleared environment, a new empty temporary HOME of its own as its HOME and working folder (never the caller's home), removed after the program ends or is stopped; the test a_found_program_gets_a_home_of_its_own_from_every_probe checks it for each caller; what the program writes outside that HOME, by an absolute path or a home found another way, is not verified"),
    (("src/lane_env.rs", "git"), 1, "starts git in the working folder; the reading function reaches it only for `rev-parse --show-toplevel` and `worktree list`, both queries; what git does under the user's configuration is not verified"),
    (("src/lane_reset.rs", "git"), 1, "starts git with optional locks off; the reading function reaches it only for `stash list` of the primary checkout, a query; what git does under the user's configuration is not verified"),
    (("src/reports_move.rs", "git"), 1, "starts git with optional locks off, no terminal prompt and no input; the preview asks only `worktree list`, `ls-files` and `rev-parse --show-toplevel`, all queries; what git does under the user's configuration is not verified"),
    (("src/worktree.rs", "git"), 1, "starts git in the project folder; the reading function reaches it only for `worktree list`, a query; what git does under the user's configuration is not verified"),
    (("src/worktree_gc.rs", "git_out"), 4, "starts git with optional locks off; the reading functions reach it only for `rev-parse`, `worktree list`, `status`, `ls-files`, `merge-base` and `diff --name-only` without external diff or text conversion, all queries (the `worktree prune` of `hygiene::apply` is not reached from them and follows its own check); what git, or a monitor or filter its configuration names, does is not verified"),
    (("src/worktree_gc.rs", "merged"), 3, "starts git with optional locks off for `merge-base --is-ancestor` of two commits in the primary checkout, a query; what git does under the user's configuration is not verified"),
    (("src/worktree_gc.rs", "squash_merged"), 3, "starts git with optional locks off for `diff --quiet` of two commits on literal paths, without external diff or text conversion, a query; what git does under the user's configuration is not verified"),
    (("src/worktree_move.rs", "git"), 1, "starts git with optional locks off; the preview asks only `rev-parse`, `worktree list`, `ls-files`, `status` without untracked files and `rev-list --count`, all queries; what git, or a monitor or filter its configuration names, does is not verified"),
    (("src/worktree_report.rs", "disk_bytes"), 3, "starts `df -Pk` on one path with a fixed locale and reads what it prints; no argument names a file to write; what `df` itself does is not verified"),
];

/// The method write exceptions of these rules; no line of the checked-in sources needs one.
const METHOD_WRITE_EXCEPTIONS: &[HelperException] = &[];

/// The rows of the checked-in sources. A new resolving use gets a row after its function has
/// been read; an `Entry` note names its runtime check in `tests/home_write_cli.rs` as
/// `cli: <command>`, or says why there is none as `no_runtime: <reason>`.
const ROWS: &[Row] = &[
    ("src/agent_install.rs", "apply_with_replace", 0, Class::Entry, "cli: agents-home-apply"),
    ("src/agent_install.rs", "read_state", 1, Class::Read, "reads the agent state record; writes nothing"),
    ("src/agent_install.rs", "revert_in", 0, Class::Entry, "cli: agents-home-revert"),
    ("src/agent_install.rs", "state_root", 1, Class::Resolver, "returns the agents state root"),
    ("src/agents.rs", "agents_apply_amended_asking", 0, Class::Entry, "cli: agents-apply"),
    ("src/apply.rs", "check_switched_receipts", 0, Class::Entry, "cli: project-apply"),
    ("src/apply.rs", "guard_recoverable_path", 1, Class::Read, "names the receipt store a switched layout keeps in HOME, to refuse a recovery path into it; writes nothing"),
    ("src/apply.rs", "receipts_dir", 1, Class::Resolver, "returns the project receipts folder through the layout"),
    // The background auto-update install (SPEC-20261204-auto-install-update): the hidden
    // auto-update-check command is the entry; `check` gates it with the off setting, the off
    // environment variable and the local-build refusal before `install` writes anything.
    ("src/auto_update.rs", "check", 0, Class::Entry, "cli: auto-update-check"),
    ("src/auto_update.rs", "install", 1, Class::Under, "src/auto_update.rs::check"),
    ("src/auto_update.rs", "installed_build", 1, Class::Read, "reads the bin link and its target to name the installed version and channel; writes nothing"),
    ("src/auto_update.rs", "off_by_setting", 1, Class::Read, "reads the auto-update off setting file and answers whether updates are switched off; writes nothing"),
    ("src/bin_names.rs", "versions_dir_of", 1, Class::Read, "answers whether a bin folder is a version folder of the state folder; reads only"),
    ("src/build_number.rs", "next_at", 0, Class::Entry, "cli: build-number next"),
    ("src/build_number.rs", "place", 1, Class::Read, "names the record place and writes nothing; `next_at` checks before it and `show` only reads"),
    ("src/card/command.rs", "export", 1, Class::Read, "resolves the state folder only to refuse an output file inside it"),
    ("src/card/finish.rs", "report_path", 1, Class::Read, "resolves the report file a finished card names; writes nothing"),
    ("src/check_contract.rs", "of", 1, Class::Read, "names the record folder and writes nothing; `write` runs the write check before it writes"),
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
    ("src/go_mcp.rs", "receipts_parent", 1, Class::Resolver, "returns the folder that holds a retire's receipts under the HOME state folder; writes nothing"),
    ("src/go_settings_clean.rs", "launcher_path", 1, Class::Resolver, "returns the launcher path"),
    ("src/go_settings_clean.rs", "launcher_shown", 2, Class::Read, "writes the launcher path as text; writes nothing"),
    ("src/home_install.rs", "foreign_names", 1, Class::Read, "lists the state folder names this version does not write; writes nothing"),
    ("src/home_install.rs", "registration_blocked", 1, Class::Read, "answers whether the ledger may register; writes nothing"),
    ("src/home_install.rs", "unmarked_v4_install", 1, Class::Read, "answers whether the HOME is a v4 install with no marker; writes nothing"),
    ("src/home_layout.rs", "root_in", 1, Class::Resolver, "pure layout root of a HOME"),
    ("src/home_retire.rs", "apply_checked", 1, Class::WayOut, "go clean-up apply: renames Go items out of the state folder into a dated folder beside HOME, so it writes outside as well as inside; stops itself on interrupted and refuse"),
    ("src/home_retire.rs", "plan", 1, Class::Read, "go clean-up preview; writes nothing"),
    ("src/home_retire.rs", "revert", 1, Class::WayOut, "go clean-up revert: renames the items back; same stops"),
    ("src/home_root.rs", "adopt_new", 2, Class::Resolver, "defines the HOME resolver; creates the folder only for a new HOME and checks that itself"),
    ("src/home_root.rs", "path", 1, Class::Resolver, "defines the HOME resolver; reads only"),
    ("src/home_routing.rs", "apply_with_replace", 0, Class::Entry, "cli: home-routing-apply"),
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
    ("src/key_vault.rs", "live_dir", 1, Class::Resolver, "returns the machine-wide folder of the live records"),
    ("src/key_vault.rs", "pick_lock_path", 1, Class::Resolver, "returns the machine-wide pick lock path"),
    ("src/key_vault.rs", "state_dir", 1, Class::Resolver, "returns the vault root; the key commands get their check at the command"),
    ("src/language.rs", "home_conversation", 1, Class::Read, "reads the recorded conversation language; writes nothing"),
    ("src/language.rs", "set_home_mode", 1, Class::Entry, "cli: language-set"),
    ("src/participation.rs", "consent_wanted", 1, Class::Read, "whether the question is wanted: no answer recorded and a state folder exists; ask_consent asks through it and writes through src/participation.rs::set"),
    ("src/participation.rs", "set", 1, Class::Entry, "cli: participation"),
    ("src/participation.rs", "state_file", 1, Class::Resolver, "returns the participation record; set and record_shown call the check before writing"),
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
    ("src/profile.rs", "apply_in_asking", 0, Class::Entry, "cli: project-apply"),
    ("src/project_ci_plan.rs", "ci_apply", 0, Class::Entry, "cli: project-ci-apply"),
    ("src/project_home.rs", "resolve", 1, Class::Resolver, "returns the project folder in HOME"),
    ("src/recovery.rs", "known_backup_dir", 1, Class::Read,"answers whether a recorded backup folder is one of HOME's backup folders; reads only"),
    ("src/recovery.rs", "known_good", 1, Class::Read, "reads a known-good copy for the recovery; writes nothing"),
    ("src/recovery.rs", "recovery_apply", 0, Class::Entry, "cli: recovery-apply"),
    ("src/reports_move.rs", "apply", 0, Class::Entry, "cli: reports-move-apply"),
    ("src/reports_move.rs", "plan", 3, Class::Read, "reports move preview; writes nothing"),
    ("src/self_package.rs", "settle_steps", 1, Class::Entry, "cli: update, run as `moai --moai-reexeced update` from a binary outside a version folder; its first call is the HOME write check"),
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
    ("src/update.rs", "auto_update_dir", 1, Class::Resolver, "returns the auto-update marker folder below the state folder"),
    // The check comes before the layer is verified, so a clean-up token beside the digest stops too.
    ("src/update.rs", "update_command_core", 0, Class::Entry, "cli: update --confirm"),
    ("src/update.rs", "cross_filesystem", 1, Class::Read, "compares the device of the state folder with another folder; reads only"),
    ("src/update.rs", "execution_link_version", 1, Class::Read, "reads the execution link to find the installed version; reads only"),
    ("src/update.rs", "host_receipt_path", 1, Class::Resolver, "returns the host receipt path, creating its folder only when asked by the apply"),
    ("src/update.rs", "known_good_copies", 1, Class::Under, "src/update.rs::apply_update_in"),
    ("src/update.rs", "refuse_backup_roots", 1, Class::Read, "refuses a link on the way to the backup and state folders; reads only"),
    ("src/update.rs", "resolve_host_receipt", 1, Class::Resolver, "finds the host receipt; reads only"),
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
    ("src/ops/key_use.rs", "run", 0, Class::Entry, "cli: key-use"),
    ("src/ops/keys_revert.rs", "run", 0, Class::Entry, "cli: keys-revert"),
    ("src/ops/ledger_export.rs", "read_ledgers", 1, Class::Read, "walks the project folders under the HOME state root through the resolver and opens each project's ledger read-only; writes nothing"),
    // The model step of `moai update`: a refused HOME gets no question and no write.
    ("src/update_models.rs", "stage_with_from", 0, Class::Entry, "cli: models stage"),
    // `bundle add` and `bundle remove`: the check comes before their first write under HOME.
    ("src/user_assets.rs", "add", 0, Class::Entry, "cli: bundle add"),
    ("src/user_assets.rs", "guard_path", 1, Class::Resolver, "returns the lock guard path"),
    ("src/user_assets.rs", "journal_path", 1, Class::Resolver, "returns the bundle journal path"),
    ("src/user_assets.rs", "lock_path", 1, Class::Resolver, "returns the bundle lock path"),
    ("src/user_assets.rs", "manifest_path", 1, Class::Resolver, "returns the bundle record path"),
    ("src/user_assets.rs", "remove", 0, Class::Entry, "cli: bundle remove"),
    ("src/worktree_gc.rs", "check_homes_touched", 0, Class::Entry, "cli: worktree-gc-apply"),
    ("src/worktree_gc.rs", "evidence_reports_dir", 1, Class::Resolver, "resolves the reports folder the evidence moves land in; reads only"),
    ("src/worktree_gc.rs", "work_roots", 1, Class::Resolver, "returns the folders worktrees are looked for in"),
    ("src/worktree_move.rs", "check_home_touched", 0, Class::Entry, "cli: worktree-move-apply"),
    ("src/worktree_move.rs", "plan", 1, Class::Read, "worktree move preview; writes nothing"),
    ("src/worktree_move.rs", "refuse_linked_move_root", 1, Class::Read, "refuses a linked destination below the state folder; reads only"),
];
