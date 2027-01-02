//! `check affected` (SPEC-20261120-check-affected): from the paths a range changes, pick the
//! tests the change can break and the steps that check it. [`select`] is pure (changed paths, test
//! file facts, the scan list text and the host name in; a selection out); [`read_facts`] reads git
//! and the files, and [`crate_names`] the names the tree declares.

use crate::project_ci::CheckEntry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

mod merged;
mod needles;
mod site;
mod tmp;
mod windows;

use needles::{Body, Found, Needle};

type Result<T> = std::result::Result<T, String>;

/// The library crate name of this build's own tree, for the callers that read no checkout.
const THIS_CRATE: &str = env!("CARGO_CRATE_NAME");

/// The names a checked tree's `Cargo.toml` declares (SPEC-20261129-retire-moai-cli-name REQ-5):
/// the package, which prefixes the nextest binary ids; the library crate, by whose path tests call
/// it; and the one binary that runs tests, `None` for a package without one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrateNames {
    pub package: String,
    pub lib: String,
    pub bin: Option<String>,
}

/// The names of the tree at `root`, or why they cannot be read. Nothing is guessed.
pub fn crate_names(root: &Path) -> Result<CrateNames> {
    let manifest = std::fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| format!("Cargo.toml cannot be read ({e})"))?;
    let doc: toml_edit::DocumentMut = manifest
        .parse()
        .map_err(|e| format!("Cargo.toml cannot be parsed ({e})"))?;
    let (Some(package), Some(lib)) = (
        doc.get("package")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str()),
        crate::code_refs::lib_name(&manifest),
    ) else {
        return Err("Cargo.toml has no [package] name".to_string());
    };
    // The binaries that run tests: each `[[bin]]` without `test = false`, and the one cargo makes
    // from `src/main.rs` when no entry claims it.
    let (mut tested, mut claimed) = (Vec::new(), false);
    for bin in doc
        .get("bin")
        .and_then(|b| b.as_array_of_tables())
        .into_iter()
        .flatten()
    {
        let text = |key: &str| bin.get(key).and_then(|v| v.as_str());
        claimed |= text("path") == Some("src/main.rs") || text("name") == Some(package);
        if bin.get("test").and_then(|v| v.as_bool()) != Some(false) {
            tested.extend(text("name").map(str::to_string));
        }
    }
    if !claimed && root.join("src/main.rs").is_file() {
        tested.push(package.to_string());
    }
    if tested.len() > 1 {
        return Err(format!(
            "Cargo.toml has more than one binary that runs tests ({})",
            tested.join(", ")
        ));
    }
    Ok(CrateNames {
        package: package.to_string(),
        lib,
        bin: tested.pop(),
    })
}

/// The library name to select by. A tree without readable names runs every target, so which name
/// the selection then reads makes no difference to what runs.
pub(crate) fn lib_of(names: &Result<CrateNames>) -> &str {
    names.as_ref().map_or(THIS_CRATE, |n| n.lib.as_str())
}

/// One Rust test target of `tests/` as the caller read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestFile {
    /// The target name (`tests/<name>.rs`).
    pub name: String,
    /// `mod <x>;` lines of a Rust target: the shared helper folders it declares.
    pub modules: Vec<String>,
    /// The operating systems named in `cfg(target_os = "<os>")`.
    pub os: Vec<String>,
    /// The file's source text: the lane rule for `tests/common/<sub>.rs` and the text-pin rule
    /// read it (SPEC-20261123-check-precise-selection REQ-3, REQ-6).
    pub text: String,
    /// The area crate that holds this module (`tests/<area>/<name>.rs`), `None` for a target of
    /// its own. A moved module keeps its old target name in `name`, so the selection does not
    /// change; only the step that runs it names the crate (SPEC-20261123-test-area-crates).
    pub area: Option<String>,
    /// The files the target loads with `#[path]`: the repository path and the text, `None` when it
    /// cannot be read. Never part of `text` (SPEC-20261126-affected-binary-tests REQ-3, REQ-6).
    pub helpers: Vec<(String, Option<String>)>,
    /// The changed paths whose command name the target holds (REQ-3, REQ-4). [`read_facts`] fills
    /// it for the changed paths of its range.
    pub command_paths: BTreeSet<String>,
}

/// Which set a caller gets: the full set (today's, the bare command) or the precise lane set
/// (`--lane`), a subset of the full set for the same range (SPEC-20261123-check-precise-selection
/// REQ-1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pick {
    #[default]
    Full,
    Lane,
    /// What one card's change reaches (`--card`, SPEC-20261124-card-select-batch-land): see
    /// [`select_card`]. A path whose effect is not clear makes [`choose`] answer the full set.
    Card,
}

impl Pick {
    /// The word of the answer's `selection` field.
    pub fn word(self) -> &'static str {
        match self {
            Pick::Full => "full",
            Pick::Lane => "lane",
            Pick::Card => "card",
        }
    }
}

/// What the scan list gave: no file, a readable one (with how many targets it named), or one
/// that could not be read (every test is then selected).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scans {
    None,
    Listed(usize),
    Unreadable,
}

impl Scans {
    pub fn word(&self) -> String {
        match self {
            Scans::None => "none".to_string(),
            Scans::Listed(n) => format!("listed:{n}"),
            Scans::Unreadable => "unreadable".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub rust: BTreeSet<String>,
    pub scans: Scans,
    /// Old target name to area crate, for the selected names that are modules of an area crate.
    pub areas: std::collections::BTreeMap<String, String>,
    /// The module paths (`card::land`) whose library unit tests the card set runs instead of the
    /// whole library (SPEC-20261125-check-affected-card-areas REQ-5); empty keeps them all.
    pub units: Vec<String>,
    /// The area crates whose every module is selected: the filterset names the crate once.
    pub whole: BTreeSet<String>,
    /// The library tests a scan's check names, run beside `units`; empty whenever `units` is
    /// (SPEC-20261126-affected-binary-tests REQ-9).
    pub lib_tests: BTreeSet<String>,
}

impl Selection {
    /// Add the test targets `names` (read from the `verify:` lines of a SPEC) the checked tree has:
    /// a name that is a target of its own, or a module of an area crate under its old name, joins
    /// as it is; a name that is an area crate joins every module of the crate, and the filterset
    /// names the crate whole. A name that is no target of `tests` adds nothing. Nothing leaves the
    /// selection.
    fn add_targets(&mut self, names: &BTreeSet<String>, tests: &[TestFile]) {
        for name in names {
            if tests.iter().any(|t| t.name == *name) {
                self.rust.insert(name.clone());
            } else if tests
                .iter()
                .any(|t| t.area.as_deref() == Some(name.as_str()))
            {
                let modules = tests
                    .iter()
                    .filter(|t| t.area.as_deref() == Some(name.as_str()));
                self.rust.extend(modules.map(|t| t.name.clone()));
                self.whole.insert(name.clone());
            }
        }
        self.areas = areas_of(tests, &self.rust);
    }
}

/// The first word of an area name: `update_models` → `update`.
fn first_word(area: &str) -> &str {
    area.split('_').next().unwrap_or(area)
}

fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(s, _)| s)
}

/// The area of a changed source path: `src/<x>.rs` → `x`, `src/<dir>/…` → `dir`, and
/// `src/ops/<y>.rs` → `y` (one operation is one area, not all of `ops`).
pub fn area(path: &str) -> Option<String> {
    let rest = path.strip_prefix("src/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    let name = match parts.as_slice() {
        ["ops", file] => stem(file),
        [file] => stem(file),
        [dir, ..] => dir,
        [] => return None,
    };
    Some(name.replace('-', "_"))
}

fn same_first_word(test: &str, word: &str) -> bool {
    test == word || test.strip_prefix(word).is_some_and(|r| r.starts_with('_'))
}

/// One scan of `tools/repo_scans.json`: its cargo targets, its rule files and its scope. A scope
/// that is absent, empty or not a list of `{prefix, suffixes?}` objects is `None`.
struct ScanEntry {
    id: String,
    /// The test files its `tests` entries name (the text before `::` and before ` (`).
    test_files: Vec<String>,
    targets: BTreeSet<String>,
    /// `"always": true`: the landing requires the scan whenever the diff touches it. The full set
    /// adds its targets only then (SPEC-20261123-land-file-read-scans D-9); a scan that is not
    /// `always` joins the full set whatever changed.
    always: bool,
    rules: Vec<String>,
    scope: Option<Vec<(String, Vec<String>)>>,
    /// The texts of a `card_links` row: a changed source file with an added line that holds one
    /// of them takes the row. No scan reads it.
    added: Vec<String>,
    /// The library tests its `--lib` checks name, and whether one of them runs the whole library.
    lib_tests: BTreeSet<String>,
    lib_whole: bool,
}

/// The library tests one check command runs: `None` without `--lib`, else the names it filters
/// by, none when it runs every library test. A command this reader does not fully know is read
/// as running every library test (SPEC-20261126-affected-binary-tests REQ-9).
fn lib_filter(check: &str) -> Option<Vec<String>> {
    let words: Vec<&str> = check.split_whitespace().collect();
    if !words.contains(&"--lib") {
        return None;
    }
    let every = Some(Vec::new());
    if !words.starts_with(&["cargo", "test"]) {
        return every;
    }
    let name = |w: &str| {
        w.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
    };
    let mut names = Vec::new();
    let mut rest = words[2..].iter();
    while let Some(w) = rest.next() {
        match *w {
            "--lib" | "--" | "--offline" | "--locked" | "--no-fail-fast" | "--exact"
            | "--nocapture" => {}
            "--test" | "--bin" => {
                rest.next();
            }
            w if name(w) => names.push(w.to_string()),
            _ => return every,
        }
    }
    Some(names)
}

/// The name of the library test a `tests` entry of a scan lists (`src/<file>.rs::<path>::<name>`,
/// perhaps with a note in parentheses): the last segment. `None` for an entry that names no test
/// and for a test of the binary (`src/main.rs`, `src/ops/`, `src/bin/`).
fn listed_lib_test(entry: &str) -> Option<String> {
    let (file, test) = entry.split_once("::")?;
    let inside = file.strip_prefix("src/")?;
    if inside == "main.rs" || inside.starts_with("ops/") || inside.starts_with("bin/") {
        return None;
    }
    let name = test.split(" (").next()?.rsplit("::").next()?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then(|| name.to_string())
}

impl ScanEntry {
    /// Whether `path` is in the scope: under a `prefix`, and with one of its `suffixes` when it
    /// names any (the rule of `scope_covers` in `tests/repo_scans_table.rs`).
    fn covers(&self, path: &str) -> bool {
        self.scope.iter().flatten().any(|(prefix, suffixes)| {
            path.starts_with(prefix.as_str())
                && (suffixes.is_empty() || suffixes.iter().any(|s| path.ends_with(s.as_str())))
        })
    }

    /// An `always` scan that names `file` as a rule file and holds `path` in its scope.
    fn always_covers(&self, file: &str, path: &str) -> bool {
        self.always && self.rules.iter().any(|r| r == file) && self.covers(path)
    }

    /// REQ-2: a changed path is in the scope (under a `prefix`, and with one of its `suffixes`
    /// when it names any) or is one of the rule files.
    fn touched_by(&self, changed: &[String]) -> bool {
        changed.iter().any(|p| {
            self.rules.iter().any(|r| r == p)
                || self.scope.iter().flatten().any(|(prefix, suffixes)| {
                    p.starts_with(prefix.as_str())
                        && (suffixes.is_empty() || suffixes.iter().any(|s| p.ends_with(s.as_str())))
                })
        })
    }
}

/// The scans of a scan list (`tools/repo_scans.json`). A scan's targets are the `--test <name>` of
/// its `cargo test` checks; a `unittest` check names no target: no Python module is selected
/// (SPEC-20261123-rust-scans-before-ready REQ-3). `None` for text that is not a scan list.
fn scan_entries(text: &str) -> Option<Vec<ScanEntry>> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    entries_of(value.get("scans")?.as_array()?)
}

/// The rows of the `card_links` list of a scan list, read the way scan rows are: a changed path
/// that is a rule file or in the scope of a row adds the row's test targets to the card set
/// (SPEC-20270101-ci-scan-selection REQ-3, REQ-5). The landing, lane and full picks read `scans`
/// alone. A scan list without the key has no row; `None` for a row that cannot be read.
fn card_link_entries(text: &str) -> Option<Vec<ScanEntry>> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    match value.get("card_links") {
        None => Some(Vec::new()),
        Some(rows) => entries_of(rows.as_array()?),
    }
}

/// The rows of one list of a scan list; `None` when a row names no check this reader knows.
fn entries_of(scans: &[serde_json::Value]) -> Option<Vec<ScanEntry>> {
    let strings = |v: Option<&serde_json::Value>| -> Vec<String> {
        v.and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for scan in scans {
        let mut targets = BTreeSet::new();
        let (mut lib_tests, mut lib_whole) = (BTreeSet::new(), false);
        for check in crate::repo_scans::checks_of(scan).ok()? {
            match lib_filter(&check) {
                Some(names) if names.is_empty() => lib_whole = true,
                Some(names) => lib_tests.extend(names),
                None => {}
            }
            let words: Vec<&str> = check.split_whitespace().collect();
            for (i, w) in words.iter().enumerate() {
                if *w == "--test" {
                    if let Some(n) = words.get(i + 1) {
                        targets.insert(n.to_string());
                    }
                }
            }
        }
        // A library test the scan lists joins the narrowed library even when no check names it.
        lib_tests.extend(
            strings(scan.get("tests"))
                .iter()
                .filter_map(|t| listed_lib_test(t)),
        );
        let scope: Vec<(String, Vec<String>)> = scan
            .get("scope")
            .and_then(|s| s.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|e| {
                        let prefix = e.get("prefix")?.as_str()?.to_string();
                        Some((prefix, strings(e.get("suffixes"))))
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.push(ScanEntry {
            id: scan
                .get("id")
                .and_then(|i| i.as_str())
                .unwrap_or("?")
                .to_string(),
            test_files: strings(scan.get("tests"))
                .iter()
                .map(|t| {
                    let head = t.split("::").next().unwrap_or(t);
                    head.split(" (").next().unwrap_or(head).to_string()
                })
                .collect(),
            targets,
            always: scan.get("always").and_then(|a| a.as_bool()) == Some(true),
            rules: strings(scan.get("rules")),
            scope: (!scope.is_empty()).then_some(scope),
            added: strings(scan.get("added")),
            lib_tests,
            lib_whole,
        });
    }
    Some(out)
}

/// The whole line by which a test joins every source change
/// (SPEC-20261126-affected-binary-tests REQ-1).
const EVERY_SOURCE_LINE: &str = "// check-affected: every-source-change";

/// The start of the whole line by which a test file names a path it depends on (REQ-10).
const WHEN_CHANGED: &str = "// check-affected: when-changed ";

/// REQ-1: `path` is a source file and the test's own source carries the marker line.
fn marked_for_source(path: &str, body: &Body) -> bool {
    path.starts_with("src/") && path.ends_with(".rs") && body.marked_every_source()
}

/// REQ-3, REQ-4: the test holds the name of a command that `path` reaches.
fn runs_command_of(path: &str, t: &TestFile) -> bool {
    t.command_paths.contains(path)
}

/// REQ-8: `path` is under `tools/` and the test's own source holds it as text.
fn names_tool(path: &str, needle: &Needle, body: &Body) -> bool {
    path.starts_with("tools/") && body.has(needle)
}

/// Every text one selection call asks the test bodies about: for each changed path the forms the
/// rules below search for, and the wording its hunks carry. A form left out here is still answered
/// (see `needles`), only with a search of its own.
fn needles_of(
    lib: &str,
    changed: &[String],
    hunk_literals: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let member = |out: &mut BTreeSet<String>, key: &str| {
        out.insert(key.to_string());
        if let Some((parent, leaf)) = key.rsplit_once("::") {
            out.insert(format!("{parent}::"));
            out.insert(leaf.to_string());
        }
    };
    for path in changed {
        out.insert(path.clone());
        if let Some(tail) = package_tail(path) {
            out.insert(tail.to_string());
        }
        if let Some(under) = path.strip_prefix("tests/common/") {
            out.insert(format!("common/{under}"));
            member(&mut out, &format!("common::{}", stem(under)));
        }
        if let Some(rest) = path
            .strip_prefix("src/")
            .and_then(|p| p.strip_suffix(".rs"))
        {
            let file = rest.rsplit('/').next().unwrap_or(rest);
            if file.contains('_') {
                out.insert(format!("\"{file}\""));
            }
        }
        if let Some(test) = path
            .strip_prefix("tests/")
            .and_then(|p| p.strip_suffix(".rs"))
        {
            let name = test.rsplit('/').next().unwrap_or(test);
            out.insert(name.to_string());
            out.insert(format!("\"{name}.rs\""));
            out.insert(format!("/{name}.rs\""));
        }
        if let Some((_, Some(key))) = module_of(path, lib) {
            member(&mut out, &key);
        }
        if let Some(folder) = folder_module(path) {
            out.insert(format!("{lib}::{folder}"));
        }
        out.extend(hunk_literals.get(path).into_iter().flatten().cloned());
    }
    out
}

/// The test that reads every skill file and every test file for the references they hold.
const SKILL_REFERENCES_SCAN: &str = "skill_references_scan";

/// The tests that drive what a changed path changes without naming its module: marked tests,
/// tests of its command, of its `tools/` path and of a declaration, and the scan of the skill
/// references when a path under `skills/` or a Rust file of `tests/` changes and the tree has that
/// scan as a test target of its own. Every selection adds them and none loses a test by them
/// (REQ-5).
fn binary_rules(changed: &[String], found: &Found) -> BTreeSet<String> {
    let paths: Vec<(&str, Needle)> = changed
        .iter()
        .map(|p| (p.as_str(), found.needle(p)))
        .collect();
    let tests = found.tests();
    let mut out: BTreeSet<String> = found
        .bodies()
        .filter(|b| {
            paths.iter().any(|(p, needle)| {
                marked_for_source(p, b)
                    || runs_command_of(p, b.file)
                    || names_tool(p, needle, b)
                    || b.declares(p)
            })
        })
        .map(|b| b.file.name.clone())
        .collect();
    let reads_all =
        |p: &String| p.starts_with("skills/") || (p.starts_with("tests/") && p.ends_with(".rs"));
    if changed.iter().any(reads_all)
        && tests
            .iter()
            .any(|t| t.name == SKILL_REFERENCES_SCAN && t.area.is_none())
    {
        out.insert(SKILL_REFERENCES_SCAN.to_string());
    }
    out
}

/// The command names the changed paths reach, as `(changed path, command)`, and the first
/// command file the rules read that cannot be read (REQ-6). A changed `src/ops/<name>.rs` reaches
/// its own command (REQ-3). A changed library file reaches each command file that names its module
/// path and is named after its stem, or after the stem without its trailing `s` and then `_`
/// (REQ-4).
fn command_names(
    root: &Path,
    changed: &[String],
    lib: &str,
) -> (Vec<(String, String)>, Option<String>) {
    let (mut out, mut unread) = (Vec::new(), None);
    let command = |name: &str| name.replace('_', "-");
    for path in changed {
        if let Some(name) = path
            .strip_prefix("src/ops/")
            .and_then(|p| p.strip_suffix(".rs"))
        {
            if name != "mod" && !name.contains('/') {
                out.push((path.clone(), command(name)));
            }
            continue;
        }
        let Some((_, Some(key))) = module_of(path, lib) else {
            continue;
        };
        let own = stem(path.rsplit('/').next().unwrap_or(path)).replace('-', "_");
        let prefix = format!("{}_", own.strip_suffix('s').unwrap_or(&own));
        let entries = match std::fs::read_dir(root.join("src/ops")) {
            Ok(entries) => entries,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    unread.get_or_insert(format!("cannot read src/ops: {e}"));
                }
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    unread.get_or_insert(format!("cannot read src/ops: {e}"));
                    continue;
                }
            };
            let file = entry.file_name().to_string_lossy().into_owned();
            let Some(other) = file.strip_suffix(".rs") else {
                continue;
            };
            if other == "mod" || !(other == own || other.starts_with(&prefix)) {
                continue;
            }
            match std::fs::read_to_string(entry.path()) {
                Ok(text) if names_module(&text, &key) => {
                    out.push((path.clone(), command(other)));
                }
                Ok(_) => {}
                Err(e) => {
                    unread.get_or_insert(format!("cannot read src/ops/{file}: {e}"));
                }
            }
        }
    }
    (out, unread)
}

/// Note on each test the changed paths whose command name it holds as a whole string literal, in
/// its own source or in a `#[path]` helper (REQ-3, REQ-4).
fn note_commands(tests: &mut [TestFile], commands: &[(String, String)]) {
    for (path, command) in commands {
        let literal = format!("\"{command}\"");
        for t in tests.iter_mut() {
            if t.text.contains(&literal)
                || t.helpers
                    .iter()
                    .any(|(_, h)| h.as_deref().is_some_and(|h| h.contains(&literal)))
            {
                t.command_paths.insert(path.clone());
            }
        }
    }
}

/// REQ-6: stop a selection whose command rules cannot read a command file or, when they reach a
/// command, a `#[path]` helper of a test. The error names the file.
fn command_rules_readable(facts: &Facts) -> Result<()> {
    let names = crate_names(&facts.root);
    let (commands, unread) = command_names(&facts.root, &facts.changed, lib_of(&names));
    if let Some(why) = unread {
        return Err(format!("check affected refused: {why}"));
    }
    if commands.is_empty() {
        return Ok(());
    }
    for t in &facts.tests {
        if let Some((file, _)) = t.helpers.iter().find(|(_, text)| text.is_none()) {
            return Err(format!(
                "check affected refused: cannot read {file}, a helper the test {} loads with #[path]",
                t.name
            ));
        }
    }
    Ok(())
}

/// The files a Rust source in `folder` (shown as `shown`) loads with `#[path = "<file>"]`, each
/// with its text, `None` when it cannot be read. Only an attribute in code counts: one written
/// inside a comment or a string loads nothing.
fn loaded_helpers(folder: &Path, shown: &str, text: &str) -> Vec<(String, Option<String>)> {
    literals_at(text)
        .into_iter()
        .filter(|(at, _)| {
            text[..*at]
                .trim_end()
                .strip_suffix('=')
                .and_then(|before| before.trim_end().strip_suffix("#[path"))
                .is_some_and(|before| !before.rsplit('\n').next().unwrap_or(before).contains("//"))
        })
        .map(|(_, file)| {
            let read = std::fs::read_to_string(folder.join(&file)).ok();
            (format!("{shown}/{file}"), read)
        })
        .collect()
}

/// REQ-9: a narrowed library also runs the library tests of every scan whose scope holds a
/// changed path; a check among them that names no test keeps the whole library.
fn scan_library_tests(
    entries: &[ScanEntry],
    changed: &[String],
    units: &mut BTreeSet<String>,
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for entry in entries
        .iter()
        .filter(|e| changed.iter().any(|p| e.covers(p)))
    {
        if entry.lib_whole {
            units.clear();
        }
        names.extend(entry.lib_tests.iter().cloned());
    }
    if units.is_empty() {
        names.clear();
    }
    names
}

/// Whether `path` is a test target file of the tree that no other test builds from, so a change of
/// it needs that test alone (SPEC-20270101-ci-scan-selection REQ-1, REQ-2). A path that is no
/// target of the tree (a helper, a fixture, an area's `main.rs`, a deleted or renamed test) is
/// not, and neither is a file another test declares as a module, names in a string as
/// `"<file>.rs"` or as a path from its own folder (`include_str!`, `#[path]`) or, in the same
/// area crate, reaches by path.
fn stands_alone(path: &str, found: &Found) -> bool {
    let file_of = |t: &TestFile| match &t.area {
        Some(area) => format!("tests/{area}/{}.rs", t.name),
        None => format!("tests/{}.rs", t.name),
    };
    let Some(own) = found.tests().iter().find(|t| file_of(t) == path) else {
        return false;
    };
    let name = own.name.as_str();
    let (literal, tail) = (format!("\"{name}.rs\""), format!("/{name}.rs\""));
    let (literal, tail, word) = (
        found.needle(&literal),
        found.needle(&tail),
        found.needle(name),
    );
    !found.bodies().filter(|b| file_of(b.file) != path).any(|b| {
        let area = b.file.area.as_deref();
        b.file.modules.iter().any(|m| m == name)
            || b.has(&literal)
            || b.text_if(b.has(&tail))
                .is_some_and(|text| spells_file(text, area, path))
            || (own.area.is_some()
                && b.file.area == own.area
                && b.text_if(b.has(&word))
                    .is_some_and(|text| reaches_sibling(text, name)))
    })
}

/// Whether a string of `text`, a source of the test crate `area`, names `path` read from its own
/// folder: `"../x.rs"` or `"<area>/x.rs"`, as `include_str!` and `#[path]` take them. A path from
/// the repository root (`"tests/x.rs"`) is not one; the card pick takes the test that spells it
/// by name.
fn spells_file(text: &str, area: Option<&str>, path: &str) -> bool {
    let folder: Vec<&str> = std::iter::once("tests").chain(area).collect();
    literals_at(text).into_iter().any(|(_, file)| {
        let mut parts = folder.clone();
        for part in file.split('/') {
            match part {
                ".." => {
                    parts.pop();
                }
                "." => {}
                _ => parts.push(part),
            }
        }
        parts.join("/") == path
    })
}

/// Whether the text of a module reaches its sibling `name`: `crate::<name>`, `super::<name>`,
/// either inside a `{…}` group, or `<name>::…` after a glob import.
fn reaches_sibling(text: &str, name: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    uses_crate_item(text, name)
        || names_member(text, "super", name)
        || text
            .match_indices(&format!("{name}::"))
            .any(|(at, _)| !text[..at].chars().next_back().is_some_and(ident))
}

/// Whether `text` names the helper sub-module `common::<sub>`: `common::<sub>…` or `<sub>` as an
/// item of a `common::{…}` group, with whole identifiers only.
fn names_common_sub(text: &str, sub: &str) -> bool {
    names_member(text, "common", sub)
}

/// Whether `text` names `item` under the path segment `parent`: `<parent>::<item>…` or `<item>`
/// as an item of a `<parent>::{…}` group, with whole identifiers only.
fn names_member(text: &str, parent: &str, item_name: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let lead = |s: &str| -> String { s.trim_start().chars().take_while(|c| ident(*c)).collect() };
    let head = format!("{parent}::");
    let mut rest = text;
    while let Some(i) = rest.find(&head) {
        let before_ok = !rest[..i].chars().next_back().is_some_and(ident);
        let after = &rest[i + head.len()..];
        rest = after;
        if !before_ok {
            continue;
        }
        let Some(group) = after.strip_prefix('{') else {
            if lead(after) == item_name {
                return true;
            }
            continue;
        };
        let mut depth = 0usize;
        let mut item = String::new();
        for c in group.chars() {
            match c {
                '{' => {
                    depth += 1;
                    item.push(c);
                }
                '}' if depth == 0 => break,
                '}' => {
                    depth -= 1;
                    item.push(c);
                }
                ',' if depth == 0 => {
                    if lead(&item) == item_name {
                        return true;
                    }
                    item.clear();
                }
                _ => item.push(c),
            }
        }
        if lead(&item) == item_name {
            return true;
        }
    }
    false
}

/// The path of a file inside the moai skill package, as the tests join it onto `skills/moai`
/// (`references/flows/next-flow.md` for `skills/moai/references/flows/next-flow.md`). A file
/// directly under the package folder has no folder in its tail, and a tail that short (`SKILL.md`)
/// would name too many tests, so it gives `None`.
fn package_tail(path: &str) -> Option<&str> {
    path.strip_prefix("skills/moai/")
        .filter(|tail| tail.contains('/'))
}

/// Pick the full set of Rust test targets a change can break (REQ-1 to REQ-6 of the earlier SPEC).
/// A Python test module is never picked: the Python tests that remain run in CI only.
pub fn select(
    changed: &[String],
    tests: &[TestFile],
    scan_list: Option<&str>,
    host_os: &str,
) -> Selection {
    select_pick(Pick::Full, changed, tests, scan_list, host_os)
}

/// Pick the Rust test targets of `pick` (SPEC-20261123-check-precise-selection). The lane set
/// narrows three rules of the full set: a scan joins only when a changed path is in its scope or
/// is one of its rule files (REQ-2); a change to `tests/common/<sub>.rs` selects only the
/// consumers that name `common::<sub>` (REQ-3); an OS-tagged test joins only through the area
/// rule, not for being tagged with the host (REQ-4). The text-pin rule (REQ-6) and the helper
/// path-import rule (REQ-9) add to both. An `always` scan joins even the full set only when a
/// changed path touches it (SPEC-20261123-land-file-read-scans D-9).
pub fn select_pick(
    pick: Pick,
    changed: &[String],
    tests: &[TestFile],
    scan_list: Option<&str>,
    host_os: &str,
) -> Selection {
    let found = Found::new(tests, &needles_of(THIS_CRATE, changed, &BTreeMap::new()));
    select_pick_in(THIS_CRATE, pick, changed, &found, scan_list, host_os)
}

/// [`select_pick`] for a tree whose library crate is `lib`.
fn select_pick_in(
    lib: &str,
    pick: Pick,
    changed: &[String],
    found: &Found,
    scan_list: Option<&str>,
    host_os: &str,
) -> Selection {
    let tests = found.tests();
    // The card set is made by `select_card`; asked here, it is the lane set.
    let pick = if pick == Pick::Card { Pick::Lane } else { pick };
    let mut rust = BTreeSet::new();
    let mut scans = Scans::None;
    let rust_names: BTreeSet<&str> = tests.iter().map(|t| t.name.as_str()).collect();
    for path in changed {
        // The tests whose source names a changed path by name: the skills and docs rule of the
        // precise-selection SPEC (REQ-6) generalized to every tracked path (C-743 note 12753),
        // so a README change reaches the tests that read README.md again and a missed text pin
        // cannot land a red tip. A line that carries the declaration marker is the declaration
        // rule's territory alone (SPEC-20261126 REQ-10): a look-alike line such as a commented
        // out or quoted declaration is not a declaration, so the text match must not pick it
        // either — lines without the marker are the text match's own.
        // A skill document is also named by its path inside the package (`package("references/
        // flows/next-flow.md")` or a const that holds it), because the tests join it onto
        // `skills/moai`: that tail names the document too (C-1001, after two red wide checks
        // that the card set had passed).
        let package_tail = package_tail(path);
        // The lookups first: a line is a part of the text, so a text that holds neither needle
        // has no line that does, and the per-line walk only runs for the few tests that hold one.
        let (whole, tail) = (found.needle(path), package_tail.map(|p| found.needle(p)));
        for b in found.bodies().filter(|b| {
            b.text_if(b.has(&whole) || tail.as_ref().is_some_and(|n| b.has(n)))
                .is_some_and(|text| {
                    text.lines().any(|l| {
                        !l.contains(WHEN_CHANGED)
                            && (l.contains(path.as_str())
                                || package_tail.is_some_and(|p| l.contains(p)))
                    })
                })
        }) {
            rust.insert(b.file.name.clone());
        }
        // The home-write scan re-classifies every HOME root use in src, so a changed src Rust
        // file can add or change a HOME use and must be re-scanned before landing (C-743 note
        // 12788, the red tip of the auto-update landing). The full pick is untouched: the
        // leader's batch check already runs everything.
        if pick != Pick::Full
            && path.starts_with("src/")
            && path.ends_with(".rs")
            && rust_names.contains("home_write_scan")
        {
            rust.insert("home_write_scan".to_string());
        }
        // SPEC-20261126-affected-card-readers REQ-1 to REQ-3: the tests that read a changed
        // module join the full set and the lane set.
        rust.extend(
            source_readers(path, found, lib)
                .into_iter()
                .map(String::from),
        );
        if let Some(a) = area(path) {
            let word = first_word(&a);
            for t in tests {
                if same_first_word(&t.name, word) {
                    rust.insert(t.name.clone());
                }
            }
            continue;
        }
        let Some(rest) = path.strip_prefix("tests/") else {
            continue;
        };
        // REQ-9: a test that imports a helper file by path (`#[path = "common/<file>"]`), or
        // declares a module named like it, uses it without `mod common;`; both selections keep it.
        if let Some(under) = rest.strip_prefix("common/") {
            let literal = format!("common/{under}");
            let direct = (!under.contains('/') && under != "mod.rs" && under.ends_with(".rs"))
                .then(|| stem(under));
            let literal = found.needle(&literal);
            for b in found.bodies().filter(|b| {
                b.has(&literal) || direct.is_some_and(|s| b.file.modules.iter().any(|m| m == s))
            }) {
                rust.insert(b.file.name.clone());
            }
        }
        let parts: Vec<&str> = rest.split('/').collect();
        match parts.as_slice() {
            [file] => {
                let name = stem(file);
                if file.ends_with(".rs") && rust_names.contains(name) {
                    rust.insert(name.to_string());
                }
                if file.ends_with(".rs") {
                    for t in tests.iter().filter(|t| t.modules.iter().any(|m| m == name)) {
                        rust.insert(t.name.clone());
                    }
                }
            }
            ["fixtures", dir, ..] => {
                let dir = dir.replace('-', "_");
                for t in tests {
                    if same_first_word(&t.name, &dir) {
                        rust.insert(t.name.clone());
                    }
                }
            }
            // REQ-3: one sub-module of the helper folder reaches only the tests that name it;
            // `mod.rs` and anything deeper keep every consumer.
            ["common", file]
                if pick == Pick::Lane && *file != "mod.rs" && file.ends_with(".rs") =>
            {
                let sub = stem(file);
                let (head, name) = (found.needle("common::"), found.needle(sub));
                for b in found.bodies().filter(|b| {
                    b.file.modules.iter().any(|m| m == "common")
                        && b.text_if(b.has(&head) && b.has(&name))
                            .is_some_and(|text| names_common_sub(text, sub))
                }) {
                    rust.insert(b.file.name.clone());
                }
            }
            // A module of an area crate (`tests/<area>/<module>.rs`) is the old target `<module>`;
            // the crate's own `main.rs` is every module of that area.
            [dir, file]
                if file.ends_with(".rs")
                    && tests.iter().any(|t| t.area.as_deref() == Some(*dir)) =>
            {
                let name = stem(file);
                for t in tests.iter().filter(|t| {
                    t.area.as_deref() == Some(*dir) && (*file == "main.rs" || t.name == name)
                }) {
                    rust.insert(t.name.clone());
                }
            }
            [dir, ..] => {
                for t in tests.iter().filter(|t| t.modules.iter().any(|m| m == dir)) {
                    rust.insert(t.name.clone());
                }
            }
            [] => {}
        }
    }
    match scan_list {
        None => {}
        Some(text) => match scan_entries(text) {
            Some(entries) => {
                let picked: BTreeSet<String> = entries
                    .into_iter()
                    .filter(|e| (pick == Pick::Full && !e.always) || e.touched_by(changed))
                    .flat_map(|e| e.targets)
                    .collect();
                scans = Scans::Listed(picked.len());
                rust.extend(picked);
            }
            None => {
                scans = Scans::Unreadable;
                rust.extend(rust_names.iter().map(|s| s.to_string()));
            }
        },
    }
    // REQ-4: the lane keeps an OS-tagged test only by the area rule above.
    if pick == Pick::Full {
        for t in tests {
            if t.os.iter().any(|o| o == host_os) {
                rust.insert(t.name.clone());
            }
        }
    }
    rust.extend(binary_rules(changed, found));
    let areas = areas_of(tests, &rust);
    Selection {
        rust,
        scans,
        areas,
        units: Vec::new(),
        whole: BTreeSet::new(),
        lib_tests: BTreeSet::new(),
    }
}

/// Old target name to area crate for the selected names that are modules of an area crate.
fn areas_of(
    tests: &[TestFile],
    rust: &BTreeSet<String>,
) -> std::collections::BTreeMap<String, String> {
    tests
        .iter()
        .filter(|t| rust.contains(&t.name))
        .filter_map(|t| Some((t.name.clone(), t.area.clone()?)))
        .collect()
}

/// How many test targets may reach a changed module before its name word says little: past it the
/// card set takes every reaching target and the area rule's targets beside them, and reports the
/// word in `card_ignored_words` (SPEC-20261124-card-select-batch-land REQ-2,
/// SPEC-20261213-common-word-cap REQ-1 to REQ-3).
const COMMON_WORD_CAP: usize = 10;

/// The folder modules whose readers the card set does not take past [`COMMON_WORD_CAP`]: most of
/// the tree names them, so they narrow nothing (SPEC-20261213-common-word-cap REQ-4, REQ-5).
const COMMON_FOLDERS: [&str; 3] = ["card", "forge", "ledger"];

/// The word a card run writes on its summary line: the version of the card selection rule it
/// picked with. The landing batch re-derives a card receipt's cover with its own rule, so it counts
/// only a receipt that carries this word (SPEC-20261213-common-word-cap REQ-9, REQ-10).
/// `card_rule=4`: a `reads-` scan that only changed test files reach no longer adds its other
/// targets (SPEC-20270101-ci-scan-selection REQ-1); `card_rule=3` added the `card_links` rows and
/// the test-switch scan. A change that alters what the card set picks moves it.
pub(crate) const CARD_RULE_WORD: &str = "card_rule=4";

/// Why `--card` answered the full set: the reason class of the first wide path and every wide path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wide {
    pub reason: &'static str,
    pub paths: Vec<String>,
    /// SPEC-20261207-lean-checks-auto-landing REQ-2: `true` when every wide path is of a class
    /// the landing's wide check covers (dependencies, build settings, common settings, ledger
    /// storage, permission, audit floor), so the card set is kept; `false` when the area table or
    /// the scan table is missing, which only the full set can stand in for.
    pub deferrable: bool,
}

/// What the card set decided (SPEC-20261124-card-select-batch-land).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardPick {
    /// The card set; when `wide` is set, the caller uses the full set instead.
    pub selection: Selection,
    pub wide: Option<Wide>,
    /// The name words of changed modules that more than [`COMMON_WORD_CAP`] targets carry.
    pub ignored_words: Vec<String>,
    /// Per changed source path, why its tests were picked (SPEC-20261125-check-affected-card-areas
    /// REQ-9, REQ-10): `module:<word>`, `area:<name>` or `units:<module path>`.
    pub picks: Vec<(String, Vec<String>)>,
    /// The targets taken for a module that more than [`COMMON_WORD_CAP`] targets reach, by the
    /// file's own module or by its folder module; a fall to the full set keeps them
    /// (SPEC-20261213-common-word-cap REQ-6).
    pub over_cap: BTreeSet<String>,
}

/// The `[areas]` of `tests/areas.toml` as `(area, words)`; `None` when the table is absent,
/// unreadable or lists no area.
fn read_area_table(text: Option<&str>) -> Option<Vec<(String, Vec<String>)>> {
    let (areas, _) = parse_area_table(text?);
    (!areas.is_empty()).then_some(areas)
}

/// The area of `tests/areas.toml` that lists `word`.
fn word_area<'a>(table: &'a [(String, Vec<String>)], word: &str) -> Option<&'a str> {
    table
        .iter()
        .find(|(_, words)| words.iter().any(|w| w == word))
        .map(|(a, _)| a.as_str())
}

/// The table area of a changed source path: the area that lists the first word of its top
/// folder or file name (`src/check_affected.rs` → `check` → `spec`). `src/lib.rs` and `src/main.rs`
/// name no area (SPEC-20261125-check-affected-card-areas REQ-2, REQ-4).
fn path_area<'a>(path: &str, table: &'a [(String, Vec<String>)]) -> Option<&'a str> {
    if matches!(path, "src/lib.rs" | "src/main.rs") {
        return None;
    }
    word_area(table, first_word(&area(path)?))
}

/// Every test target of one table area: the targets whose name's first word the area lists.
fn area_set<'a>(
    tests: &'a [TestFile],
    table: &[(String, Vec<String>)],
    name: &str,
) -> BTreeSet<&'a str> {
    tests
        .iter()
        .filter(|t| word_area(table, first_word(&t.name)) == Some(name))
        .map(|t| t.name.as_str())
        .collect()
}

/// The library module path of a changed source path (`src/card/land.rs` → `card::land`,
/// `src/card/mod.rs` → `card`); `None` for the crate roots and the binary's `src/ops/`
/// (SPEC-20261125-check-affected-card-areas REQ-5).
fn unit_prefix(path: &str) -> Option<String> {
    let rest = path.strip_prefix("src/")?.strip_suffix(".rs")?;
    if matches!(rest, "lib" | "main") || rest.starts_with("ops/") {
        return None;
    }
    let rest = rest.strip_suffix("/mod").unwrap_or(rest);
    Some(rest.replace('-', "_").replace('/', "::"))
}

/// The class of a path whose effect on the tests is not clear (REQ-3): the whole dependency graph,
/// the build and the common settings, the permission and hook guards and the ledger's storage
/// layer. Everything else under `src/ledger/` is ordinary code and takes the card set (D-1).
pub(crate) fn wide_class(path: &str) -> Option<&'static str> {
    let file = path.rsplit('/').next().unwrap_or(path);
    if matches!(file, "Cargo.toml" | "Cargo.lock") {
        return Some("dependencies");
    }
    if matches!(file, "build.rs" | "rust-toolchain" | "rust-toolchain.toml")
        || path.starts_with(".cargo/")
    {
        return Some("build settings");
    }
    if path == ".moai/project.yaml" {
        return Some("common settings");
    }
    if matches!(
        path,
        "src/ledger/schema.rs"
            | "src/ledger/migrate.rs"
            | "src/ledger/open.rs"
            | "src/ledger/recover.rs"
    ) || path.starts_with("migrations/")
        || path.contains("/migrations/")
    {
        return Some("ledger storage");
    }
    if (path.starts_with("src/hook_") && path.ends_with(".rs"))
        || matches!(
            path,
            "src/hooks.rs" | "src/scope.rs" | "src/scopes.rs" | "src/claude_settings_merge.rs"
        )
    {
        return Some("permission");
    }
    // The scan table is judged by its text, not by its name: `select_card_with_registry` makes it a
    // wide path unless the change only grows it (SPEC-20261125-registry-add-check-set).
    if path == crate::gate::SCAN_REGISTRY {
        return None;
    }
    // The audit floor (`gate::TIER2_PREFIXES`, the paths a full audit covers) and the git hooks: a
    // change there can break a test that does not name its module. The floor's ordinary source
    // paths (see [`NARROWED_FLOOR`]) take their area instead.
    if (crate::gate::on_floor(path) && !narrowed_floor(path))
        || path.starts_with("install/git-hooks/")
        || path.starts_with("src/git_hooks/")
    {
        return Some("audit floor");
    }
    None
}

/// The audit-floor source files that take the area path of `select_card` like any module, named
/// one by one (SPEC-20261125-check-affected-card-areas REQ-13): the update command, its model and
/// terminal screens and its two helpers, and the home style and routing text. A name is an exact
/// path, never a prefix: `src/update_keys.rs` (secrets), `src/update_hooks.rs` (hooks),
/// `src/home_install*.rs`, `src/ops/home_install_*.rs`, `src/agent_install.rs` (install),
/// `src/update_cleanup.rs`, `src/home_retire*.rs`, `src/ops/home_*_revert.rs` (HOME moves and
/// undo), `src/state_root.rs`, `src/home_root.rs`, `src/go_state.rs` and every file added later stay
/// on the audit floor. One folder is narrowed as a whole, by [`narrowed_floor`] and not by this
/// list: the landing code under `src/card/land/`. The floor entry `src/card/land` also holds
/// `src/card/land.rs`, `src/card/landed.rs` and any other path that starts the same way; those are
/// not narrowed and stay on the audit floor.
const NARROWED_FLOOR: [&str; 7] = [
    "src/update.rs",
    "src/update_models.rs",
    "src/update_tux.rs",
    "src/update/switch.rs",
    "src/home_style.rs",
    "src/home_routing.rs",
    "src/home_routing/rules.rs",
];

fn narrowed_floor(path: &str) -> bool {
    NARROWED_FLOOR.contains(&path) || path.starts_with("src/card/land/")
}

/// The module a changed source path names: its leaf word and the path a test names it by
/// (`<lib>::<leaf>` for a top-level file, `<dir>::<leaf>` below one). `mod.rs`, `lib.rs`,
/// `main.rs` and the binary's `src/ops/` name no module a test can call.
fn module_of(path: &str, lib: &str) -> Option<(String, Option<String>)> {
    let rest = path.strip_prefix("src/")?.strip_suffix(".rs")?;
    let parts: Vec<&str> = rest.split('/').collect();
    let leaf = *parts.last()?;
    if matches!(leaf, "mod" | "lib" | "main") {
        return None;
    }
    let leaf = leaf.replace('-', "_");
    // The word a test name carries: `<dir>_<leaf>` below a folder (`card_sweep` for
    // `src/card/sweep.rs`), the leaf alone for a top-level file.
    let (word, key) = match parts.as_slice() {
        ["ops", _] => (leaf, None),
        [_] => (leaf.clone(), Some(format!("{lib}::{leaf}"))),
        [.., dir, _] => {
            let dir = dir.replace('-', "_");
            (format!("{dir}_{leaf}"), Some(format!("{dir}::{leaf}")))
        }
        [] => return None,
    };
    Some((word, key))
}

/// The module path of the folder a changed source file sits in, `home_routing` for
/// `src/home_routing/rules.rs` and `card::land` for `src/card/land/check.rs`; `None` for a top-level
/// file and for `src/ops/`, which holds binary modules no test can call.
fn folder_module(path: &str) -> Option<String> {
    let rest = path.strip_prefix("src/")?.strip_suffix(".rs")?;
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.len() < 2 || parts[0] == "ops" {
        return None;
    }
    let folder: Vec<String> = parts[..parts.len() - 1]
        .iter()
        .map(|p| p.replace('-', "_"))
        .collect();
    Some(folder.join("::"))
}

/// Whether `text` names `key` as a whole path: no identifier character before it or after it.
fn names_path(text: &str, key: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(i) = text[from..].find(key) {
        let at = from + i;
        let before_ok = !text[..at].chars().next_back().is_some_and(ident);
        let after_ok = !text[at + key.len()..].chars().next().is_some_and(ident);
        if before_ok && after_ok {
            return true;
        }
        from = at + key.len();
    }
    false
}

/// Whether `word` is a whole run of `_` separated words of the target name.
fn name_has_word(name: &str, word: &str) -> bool {
    format!("_{name}_").contains(&format!("_{word}_"))
}

/// Whether `text` names the module path `key` (`ledger::reservation`): in one piece, or its last
/// segment as an item of a brace group directly after the one before it
/// (`ledger::{reservation, workflow}`). `//` comments are cut before a group is read, so a
/// comment inside it does not hide the item that follows.
fn names_module(text: &str, key: &str) -> bool {
    if names_path(text, key) {
        return true;
    }
    key.rsplit_once("::").is_some_and(|(parent, leaf)| {
        let code: Vec<&str> = text
            .lines()
            .map(|l| l.split("//").next().unwrap_or(l))
            .collect();
        names_member(&code.join("\n"), parent, leaf)
    })
}

/// The test targets that read a changed source module in a way the name and area rules can miss
/// (SPEC-20261126-affected-card-readers REQ-1, REQ-2): a target whose name carries the file's own
/// word and whose source names the module path, and a target whose source holds a file word with
/// an underscore (`state_root`) as a whole string literal, such as the key of a command's answer.
/// A selection only adds these; `mod.rs`, `lib.rs`, `main.rs` and a path that is no
/// `src/**/*.rs` file name none.
fn source_readers<'a>(path: &str, found: &Found<'a>, lib: &str) -> Vec<&'a str> {
    let Some(rest) = path
        .strip_prefix("src/")
        .and_then(|p| p.strip_suffix(".rs"))
    else {
        return Vec::new();
    };
    let file = rest.rsplit('/').next().unwrap_or(rest);
    if matches!(file, "mod" | "lib" | "main") {
        return Vec::new();
    }
    let literal = file.contains('_').then(|| format!("\"{file}\""));
    let word = file.replace('-', "_");
    let key = module_of(path, lib).and_then(|(_, key)| key);
    let literal = literal.as_deref().map(|l| found.needle(l));
    // A text names `key` only when it holds it whole, or holds both its head and its last part.
    let head = key
        .as_deref()
        .and_then(|k| k.rsplit_once("::"))
        .map(|(parent, leaf)| (format!("{parent}::"), leaf));
    let head = head
        .as_ref()
        .map(|(parent, leaf)| (found.needle(parent), found.needle(leaf)));
    let key = key.as_deref().map(|k| (k, found.needle(k)));
    found
        .bodies()
        .filter(|b| {
            literal.as_ref().is_some_and(|l| b.has(l))
                || key.as_ref().is_some_and(|(k, whole)| {
                    name_has_word(&b.file.name, &word)
                        && b.text_if(
                            b.has(whole)
                                || head
                                    .as_ref()
                                    .is_some_and(|(parent, leaf)| b.has(parent) && b.has(leaf)),
                        )
                        .is_some_and(|text| names_module(text, k))
                })
        })
        .map(|b| b.file.name.as_str())
        .collect()
}

/// Pick the test targets one card's change reaches (SPEC-20261124-card-select-batch-land REQ-1 to
/// REQ-3, SPEC-20261125-check-affected-card-areas): the tests the range changes or adds, the tests
/// whose source names a changed module or whose name carries its word, the targets of each scan a
/// changed path touches, and the tests that name a changed path by name, whatever it is (every
/// tracked path — C-743 note 12753). A source path
/// that no name word narrows (a `mod.rs`, a path that reaches no test) takes the carrying targets
/// of its table area, or the whole area, never the full set; a module that more than
/// [`COMMON_WORD_CAP`] targets reach takes every one of them and the area's targets beside them
/// (SPEC-20261213-common-word-cap). The library's unit tests narrow to the changed modules. A wide path
/// (see [`wide_class`]), a source path that needs the area table when it is absent, or a scan
/// list that cannot be read sets `wide`. Only the last two make the caller use the full set
/// (`Wide::deferrable` is false); a wide path of a class the landing's wide check covers keeps the
/// card set and is named in the summary line (SPEC-20261207-lean-checks-auto-landing REQ-2).
pub fn select_card(
    changed: &[String],
    tests: &[TestFile],
    hunk_literals: &BTreeMap<String, BTreeSet<String>>,
    scan_list: Option<&str>,
    areas_text: Option<&str>,
    host_os: &str,
) -> CardPick {
    select_card_with_registry(
        THIS_CRATE,
        changed,
        tests,
        hunk_literals,
        scan_list,
        areas_text,
        None,
        host_os,
    )
}

/// The text of the scan registry at the range's merge base and at its head, read only when the
/// range changes it (SPEC-20261125-registry-add-check-set). A side that git cannot read as a
/// regular file is `None`, and absence is never read as growth.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistryTexts {
    pub old: Option<String>,
    pub new: Option<String>,
    /// The cargo targets the head text lists and the base text did not, read the way the scan list
    /// of the selection is read (an area crate's module check folded to its old target).
    pub added_targets: BTreeSet<String>,
}

impl RegistryTexts {
    /// REQ-1, REQ-3, REQ-5: the change only grows the registry, by the one rule the audit floor
    /// reads (`gate::registry_only_grew`); an unreadable side is no growth.
    pub fn only_grew(&self) -> bool {
        matches!(
            (&self.old, &self.new),
            (Some(old), Some(new))
                if crate::gate::registry_only_grew(crate::gate::SCAN_REGISTRY, old, new)
        )
    }
}

/// The cargo targets `new` lists and `old` does not (both texts folded the way the selection
/// reads them); none when either text is not a scan list.
fn added_targets(old: &str, new: &str) -> BTreeSet<String> {
    let targets = |text: &str| -> Option<BTreeSet<String>> {
        Some(
            scan_entries(text)?
                .into_iter()
                .flat_map(|e| e.targets)
                .collect(),
        )
    };
    match (targets(old), targets(new)) {
        (Some(old), Some(new)) => new.difference(&old).cloned().collect(),
        _ => BTreeSet::new(),
    }
}

/// [`select_card`] for a range whose change of the scan registry is read from its texts
/// (SPEC-20261125-registry-add-check-set). A change that only grows the registry keeps the card
/// set and adds the targets it lists (REQ-1, REQ-2); any other change of it, a text that cannot be
/// read and a range with no registry text (`None`) are an audit floor path, so the full set runs
/// (REQ-3). `lib` is the library crate name of the tree the range belongs to.
#[allow(clippy::too_many_arguments)]
pub fn select_card_with_registry(
    lib: &str,
    changed: &[String],
    tests: &[TestFile],
    hunk_literals: &BTreeMap<String, BTreeSet<String>>,
    scan_list: Option<&str>,
    areas_text: Option<&str>,
    registry: Option<&RegistryTexts>,
    host_os: &str,
) -> CardPick {
    let found = Found::new(tests, &needles_of(lib, changed, hunk_literals));
    card_pick(
        lib,
        changed,
        &found,
        hunk_literals,
        scan_list,
        areas_text,
        registry,
        host_os,
    )
}

/// [`select_card_with_registry`] over bodies already searched.
#[allow(clippy::too_many_arguments)]
fn card_pick(
    lib: &str,
    changed: &[String],
    found: &Found,
    hunk_literals: &BTreeMap<String, BTreeSet<String>>,
    scan_list: Option<&str>,
    areas_text: Option<&str>,
    registry: Option<&RegistryTexts>,
    host_os: &str,
) -> CardPick {
    let tests = found.tests();
    let grew = registry.is_some_and(RegistryTexts::only_grew);
    let mut wide_paths: Vec<(&'static str, String)> = changed
        .iter()
        .filter_map(|p| {
            if p == crate::gate::SCAN_REGISTRY {
                return (!grew).then(|| ("audit floor", p.clone()));
            }
            wide_class(p).map(|c| (c, p.clone()))
        })
        .collect();
    // The tests, fixtures and documents the range changes: the lane rules, no OS rule.
    let own: Vec<String> = changed
        .iter()
        .filter(|p| p.starts_with("tests/") || p.starts_with("skills/") || p.starts_with("docs/"))
        .cloned()
        .collect();
    let mut rust = select_pick_in(lib, Pick::Lane, &own, found, None, host_os).rust;
    let table = read_area_table(areas_text);
    let mut ignored = BTreeSet::new();
    let mut over_cap: BTreeSet<String> = BTreeSet::new();
    let mut units = BTreeSet::new();
    let mut picks: Vec<(String, Vec<String>)> = Vec::new();
    // A change of the scan table that only grows it is no wide path: the tests whose source names
    // it and the targets it adds cover it (SPEC-20261125-check-affected-card-areas REQ-14,
    // SPEC-20261125-registry-add-check-set REQ-2). Any other change of it is wide, above.
    for path in changed
        .iter()
        .filter(|p| p.as_str() == crate::gate::SCAN_REGISTRY)
    {
        let named = found.needle(path);
        rust.extend(
            found
                .bodies()
                .filter(|b| b.has(&named))
                .map(|b| b.file.name.clone()),
        );
        if let Some(texts) = registry.filter(|_| grew) {
            rust.extend(texts.added_targets.iter().cloned());
        }
        picks.push((path.clone(), vec![format!("pins:{path}")]));
    }
    for path in changed {
        let is_source = path.starts_with("src/") && path.ends_with(".rs");
        if !is_source {
            continue;
        }
        let mut by: Vec<String> = Vec::new();
        if let Some(prefix) = unit_prefix(path) {
            by.push(format!("units:{prefix}"));
            units.insert(prefix);
        }
        // The targets that carry the module's name word or name its path in their source;
        // `mod.rs`, `lib.rs` and `main.rs` name no module a test can call.
        let module = module_of(path, lib);
        let reached: BTreeSet<&str> = match &module {
            Some((word, key)) => {
                let key = key.as_deref().map(|k| (k, found.needle(k)));
                found
                    .bodies()
                    .filter(|b| {
                        name_has_word(&b.file.name, word)
                            || key.as_ref().is_some_and(|(k, whole)| {
                                b.text_if(b.has(whole))
                                    .is_some_and(|text| names_path(text, k))
                            })
                    })
                    .map(|b| b.file.name.as_str())
                    .collect()
            }
            None => BTreeSet::new(),
        };
        let common = reached.len() > COMMON_WORD_CAP;
        if common {
            // Past the cap every reaching target is still taken; the area rule below only adds
            // to them, so one more reader never takes a target away.
            over_cap.extend(reached.iter().map(|s| s.to_string()));
            rust.extend(reached.iter().map(|s| s.to_string()));
            if let Some((word, _)) = &module {
                ignored.insert(word.clone());
                by.push(format!("module:{word}"));
            }
        }
        if module.is_some() && !reached.is_empty() && !common {
            // A name word that few targets carry picks them (REQ-1 of the earlier SPEC).
            if let Some((word, _)) = &module {
                by.push(format!("module:{word}"));
            }
            rust.extend(reached.iter().map(|s| s.to_string()));
        } else {
            // Nothing narrows the path by its name: the area of the path decides (REQ-1 to REQ-4).
            match table.as_deref() {
                None => wide_paths.push(("area table", path.clone())),
                Some(table) => {
                    if let Some(name) = path_area(path, table) {
                        let set = area_set(tests, table, name);
                        by.push(format!("area:{name}"));
                        // The area rule: the reaching targets inside the area, which are taken
                        // above already, or the whole area when none is inside it.
                        if set.is_disjoint(&reached) {
                            rust.extend(set.iter().map(|s| s.to_string()));
                        }
                    }
                }
            }
        }
        // A submodule is mostly called through its folder's module (`<lib>::home_routing::apply`
        // is a re-export of `home_routing/rules.rs`): the tests that name that folder module as a
        // whole path join the pick, never replacing one
        // (SPEC-20261125-flow-receipt-revert-slot REQ-5); past the cap too, except for the
        // [`COMMON_FOLDERS`] (SPEC-20261213-common-word-cap REQ-4, REQ-5).
        if let Some(folder) = folder_module(path) {
            let key = format!("{lib}::{folder}");
            let whole = found.needle(&key);
            let named: Vec<&str> = found
                .bodies()
                .filter(|b| {
                    b.text_if(b.has(&whole))
                        .is_some_and(|text| names_path(text, &key))
                })
                .map(|b| b.file.name.as_str())
                .collect();
            let over = named.len() > COMMON_WORD_CAP;
            if !(named.is_empty() || (over && COMMON_FOLDERS.contains(&folder.as_str()))) {
                if over {
                    over_cap.extend(named.iter().map(|s| s.to_string()));
                }
                rust.extend(named.iter().map(|s| s.to_string()));
                let reason = format!("module:{folder}");
                if !by.contains(&reason) {
                    by.push(reason);
                }
            }
        }
        // The tests that read the module join whatever the cap or the area decided, never
        // replacing a pick (SPEC-20261126-affected-card-readers REQ-1, REQ-2, REQ-5).
        let readers = source_readers(path, found, lib);
        if !readers.is_empty() {
            rust.extend(readers.iter().map(|s| s.to_string()));
            if let Some((word, _)) = &module {
                let reason = format!("module:{word}");
                if !by.contains(&reason) {
                    by.push(reason);
                }
            }
        }
        // The tests that pin a string literal the changed hunks carry
        // (SPEC-20261217-check-tool-rules REQ-1): the wording of a message or a printed line a
        // test holds as its own text. Added to whatever the name, area or reader rules decided,
        // never replacing a pick; the reason names the changed source file, the way the
        // registry rule's `pins:` line does (REQ-1).
        let pinned: Vec<&str> = hunk_literals
            .get(path)
            .map(|texts| {
                let texts: Vec<Needle> = texts.iter().map(|s| found.needle(s)).collect();
                found
                    .bodies()
                    .filter(|b| texts.iter().any(|s| b.has(s)))
                    .map(|b| b.file.name.as_str())
                    .collect()
            })
            .unwrap_or_default();
        if !pinned.is_empty() {
            rust.extend(pinned.iter().map(|s| s.to_string()));
            by.push(format!("pins:{path}"));
        }
        if !by.is_empty() {
            picks.push((path.clone(), by));
        }
    }
    // A change of a crate root can break any module: the library's unit tests stay whole.
    if changed
        .iter()
        .any(|p| p == "src/lib.rs" || p == "src/main.rs")
    {
        units.clear();
    }
    // A source path that needs an area table the repository lacks is read before the paths are
    // named once: a path of a wide class that is also such a path keeps the class for its reason,
    // and the missing table still decides the set (SPEC-20261212-floor-area-table-need REQ-1).
    let needs_table = wide_paths.iter().any(|(r, _)| *r == "area table");
    // A path is named once, under the first reason it was found for.
    let mut seen = BTreeSet::new();
    wide_paths.retain(|(_, p)| seen.insert(p.clone()));
    let mut wide = wide_paths.first().map(|(reason, _)| Wide {
        reason,
        paths: wide_paths.iter().map(|(_, p)| p.clone()).collect(),
        deferrable: !needs_table,
    });
    // The tests whose source names any changed path by name join the card set too: the same
    // rule the lane and the full set apply to every tracked path (C-743 note 12753), added the
    // way the binary rules are, never replacing a pick. Like there, a line that carries the
    // when-changed declaration marker is the declaration rule's territory alone, so the text
    // match reads only lines without the marker.
    for path in changed {
        let named = found.needle(path);
        rust.extend(
            found
                .bodies()
                .filter(|b| {
                    // The lookup first; the lines only for a test that holds the path.
                    b.text_if(b.has(&named)).is_some_and(|text| {
                        text.lines()
                            .any(|l| l.contains(path.as_str()) && !l.contains(WHEN_CHANGED))
                    })
                })
                .map(|b| b.file.name.clone()),
        );
    }
    // The home-write scan re-classifies every HOME root use in src, so a changed src Rust file
    // can add or change a HOME use and must be re-scanned before landing (C-743 note 12788, the
    // red tip of the auto-update landing). Added the way the name rule above is, never replacing
    // a pick; the full set a wide card upgrades to runs everything already.
    if tests.iter().any(|t| t.name == "home_write_scan")
        && changed
            .iter()
            .any(|p| p.starts_with("src/") && p.ends_with(".rs"))
    {
        rust.insert("home_write_scan".to_string());
    }
    // The tests that drive the built binary join whatever the rules above decided
    // (SPEC-20261126-affected-binary-tests REQ-5).
    rust.extend(binary_rules(changed, found));
    let mut scans = Scans::None;
    let mut lib_tests = BTreeSet::new();
    if let Some(text) = scan_list {
        match scan_entries(text).zip(card_link_entries(text)) {
            Some((entries, links)) => {
                lib_tests = scan_library_tests(&entries, changed, &mut units);
                // A scan's scope is what it reads, often the whole tree; the landing asks for
                // those receipts (SPEC-20261123-land-repo-scans) and the batch's wide check runs
                // them. The card set takes a scan when one of its rule files changed (D-6), and
                // when a changed `tests/` file is in its scope: such a scan reads the test sources
                // themselves, so its own rule files stay unchanged while a new test breaks it.
                // A `reads-` scan that only tests standing alone reach adds nothing: those
                // tests are picked already (REQ-1, REQ-2 of SPEC-20270101-ci-scan-selection).
                // Each path is asked once: the answer asks every test body.
                let alone: BTreeSet<&String> = changed
                    .iter()
                    .filter(|p| {
                        entries
                            .iter()
                            .any(|e| e.id.starts_with("reads-") && e.rules.contains(p))
                            && stands_alone(p, found)
                    })
                    .collect();
                let picked: BTreeSet<String> = entries
                    .into_iter()
                    .filter(|e| {
                        let in_scope = |p: &String| p.starts_with("tests/") && e.covers(p);
                        let mut hits = changed
                            .iter()
                            .filter(|p| e.rules.contains(p) || in_scope(p))
                            .peekable();
                        hits.peek().is_some()
                            && !(e.id.starts_with("reads-")
                                && hits.all(|p| !in_scope(p) && alone.contains(p)))
                    })
                    .flat_map(|e| e.targets)
                    .collect();
                scans = Scans::Listed(picked.len());
                rust.extend(picked);
                // The tests that pin what a changed file does, or what a changed source file's
                // added lines say, linked for the card set only (SPEC-20270101-ci-scan-selection
                // REQ-3 to REQ-5); a row's target that the tree does not hold is left to the
                // table test.
                rust.extend(
                    links
                        .into_iter()
                        .filter(|l| {
                            l.touched_by(changed)
                                || l.added.iter().any(|m| hunk_literals.contains_key(m))
                        })
                        .flat_map(|l| l.targets)
                        .filter(|target| tests.iter().any(|t| &t.name == target)),
                );
            }
            None => {
                scans = Scans::Unreadable;
                match wide.as_mut() {
                    Some(w) => w.deferrable = false,
                    None => {
                        wide = Some(Wide {
                            reason: "scan table",
                            paths: vec!["tools/repo_scans.json".to_string()],
                            deferrable: false,
                        })
                    }
                }
            }
        }
    }
    let areas = areas_of(tests, &rust);
    // An area crate with every module selected is named once by the filterset.
    let whole: BTreeSet<String> = tests
        .iter()
        .filter_map(|t| t.area.clone())
        .filter(|c| {
            tests
                .iter()
                .filter(|t| t.area.as_deref() == Some(c))
                .all(|t| rust.contains(&t.name))
        })
        .collect();
    CardPick {
        selection: Selection {
            rust,
            scans,
            areas,
            units: units.into_iter().collect(),
            whole,
            lib_tests,
        },
        wide,
        ignored_words: ignored.into_iter().collect(),
        picks,
        over_cap,
    }
}

/// What a run uses for `pick`: the effective pick and its selection, and for `--card` the notes the
/// answer carries. A card pick with a wide path is the full set, as the bare command picks it, and
/// the summary line of such a run has no `selection=` word.
pub struct Chosen {
    pub pick: Pick,
    pub selection: Selection,
    /// Only for a `--card` request: the wide reason, if any, and the ignored name words.
    pub card: Option<(Option<Wide>, Vec<String>)>,
    /// Only for a card set: per changed source path, why its tests were picked.
    pub picks: Vec<(String, Vec<String>)>,
}

impl Chosen {
    /// The `card_by=` word of a card set's summary line: the sorted reasons of every path, or
    /// `none` (SPEC-20261125-check-affected-card-areas REQ-9); `None` for any other pick.
    pub fn card_by(&self) -> Option<String> {
        (self.pick == Pick::Card).then(|| {
            let all: BTreeSet<&str> = self
                .picks
                .iter()
                .flat_map(|(_, by)| by.iter().map(String::as_str))
                .collect();
            if all.is_empty() {
                "none".to_string()
            } else {
                all.into_iter().collect::<Vec<_>>().join(",")
            }
        })
    }

    /// The words the summary line writes after `selection=card`: the `card_by=` word and, when
    /// the range holds a path the card set cannot narrow, ` card_deferred=<reason>` naming why
    /// the landing's wide check covers it (SPEC-20261207-lean-checks-auto-landing REQ-2; the
    /// reason's spaces are hyphens so the line stays one word per key).
    pub fn card_words(&self) -> Option<String> {
        let by = self.card_by()?;
        match self.card.as_ref().and_then(|(wide, _)| wide.as_ref()) {
            Some(w) => Some(format!("{by} card_deferred={}", w.reason.replace(' ', "-"))),
            None => Some(by),
        }
    }
}

pub fn choose(
    pick: Pick,
    changed: &[String],
    tests: &[TestFile],
    scan_list: Option<&str>,
    areas_text: Option<&str>,
    host_os: &str,
) -> Chosen {
    // A caller without the range's diff: the wording rule has nothing to add, so the answer is
    // the other rules' alone; the run path is [`choose_facts`], whose facts carry the literals
    // (SPEC-20261217-check-tool-rules REQ-1).
    choose_with_registry(
        THIS_CRATE,
        pick,
        changed,
        tests,
        &BTreeMap::new(),
        scan_list,
        areas_text,
        None,
        host_os,
    )
}

/// [`choose`] for a range whose registry change is read from its texts (see
/// [`select_card_with_registry`]); `list` and a run call it with the facts of one range, so both
/// give the same selection (SPEC-20261125-registry-add-check-set REQ-6).
#[allow(clippy::too_many_arguments)]
pub fn choose_with_registry(
    lib: &str,
    pick: Pick,
    changed: &[String],
    tests: &[TestFile],
    hunk_literals: &BTreeMap<String, BTreeSet<String>>,
    scan_list: Option<&str>,
    areas_text: Option<&str>,
    registry: Option<&RegistryTexts>,
    host_os: &str,
) -> Chosen {
    // The bodies are searched once for the whole call, also when the card pick ends in the full
    // set.
    let none = BTreeMap::new();
    let literals = if pick == Pick::Card {
        hunk_literals
    } else {
        &none
    };
    let found = Found::new(tests, &needles_of(lib, changed, literals));
    if pick != Pick::Card {
        return Chosen {
            pick,
            selection: select_pick_in(lib, pick, changed, &found, scan_list, host_os),
            card: None,
            picks: Vec::new(),
        };
    }
    let card = card_pick(
        lib,
        changed,
        &found,
        hunk_literals,
        scan_list,
        areas_text,
        registry,
        host_os,
    );
    // SPEC-20261207-lean-checks-auto-landing REQ-2: a path the selection cannot narrow (a
    // dependency, build, common-settings, ledger-storage, permission or floor path) keeps the card
    // set and names the deferral; the landing's wide check covers the full set. A missing area or
    // scan table is no path class: the card set would miss tests for lack of a table, so the full
    // set stays the answer there.
    let deferrable = card.wide.as_ref().is_some_and(|w| w.deferrable);
    if card.wide.is_some() && !deferrable {
        let mut selection = select_pick_in(lib, Pick::Full, changed, &found, scan_list, host_os);
        // The full pick reads no module's readers past what its area rule names: the targets the
        // card request took for an over-cap module stay (SPEC-20261213-common-word-cap REQ-6).
        selection.rust.extend(card.over_cap);
        selection.areas = areas_of(tests, &selection.rust);
        return Chosen {
            pick: Pick::Full,
            selection,
            card: Some((card.wide, card.ignored_words)),
            picks: Vec::new(),
        };
    }
    Chosen {
        pick: Pick::Card,
        selection: card.selection,
        card: Some((card.wide, card.ignored_words)),
        picks: card.picks,
    }
}

/// The read and the choice a run of `range` with `pick` makes on the checkout `dir`, before any
/// step runs: [`read_facts`], then [`choose_with_registry`] and the SPEC `verify:` targets. The
/// run and every caller that re-derives a selection call this one function, so a re-derived
/// selection is what the run would have picked (SPEC-20261210-land-delta REQ-1). Reads git and
/// the files only.
pub(crate) fn choose_facts(
    dir: &Path,
    range: &str,
    pick: Pick,
) -> Result<(Facts, Result<CrateNames>, Chosen)> {
    let facts = read_facts(dir, range)?;
    command_rules_readable(&facts)?;
    let names = crate_names(&facts.root);
    let mut chosen = choose_with_registry(
        lib_of(&names),
        pick,
        &facts.changed,
        &facts.tests,
        &facts.hunk_literals,
        facts.scan_list.as_deref(),
        facts.areas_text.as_deref(),
        facts.registry.as_ref(),
        host_os(),
    );
    // The targets the range's SPECs name on their `verify:` lines (the bare and the card pick).
    add_spec_targets(&facts, chosen.pick, &mut chosen.selection);
    Ok((facts, names, chosen))
}

/// [`choose_facts`] with the pick the choice landed on: the selection a run with `pick` would
/// execute (SPEC-20261210-land-delta REQ-1, the batch's re-derived coverage), and the pick the
/// choice made — a card request whose range the choice widens to the full set names it, and a
/// caller that trusts a card receipt only when the choice stays card reads the pick beside the
/// selection.
pub(crate) fn choice_for(dir: &Path, range: &str, pick: Pick) -> Result<(Pick, Selection)> {
    choose_facts(dir, range, pick).map(|(_, _, chosen)| (chosen.pick, chosen.selection))
}

/// The targets of `facts`' tree that `paths` reach, the way the full pick of a range that changed
/// exactly `paths` picks them. The batch marks the join targets that a file two or more moving
/// heads changed as forced (SPEC-20261210-land-delta REQ-2). Reads nothing.
pub(crate) fn targets_of(facts: &Facts, paths: &[String]) -> BTreeSet<String> {
    let names = crate_names(&facts.root);
    let needles = needles_of(lib_of(&names), paths, &BTreeMap::new());
    select_pick_in(
        lib_of(&names),
        Pick::Full,
        paths,
        &Found::new(&facts.tests, &needles),
        facts.scan_list.as_deref(),
        host_os(),
    )
    .rust
}

/// The answer fields a `--card` request adds: `card_wide` (`{reason, paths}` or null),
/// `card_ignored_words`, and for a card set `card_by` and `card_picks` (`[{path, by}]`).
fn card_fields(chosen: &Chosen, answer: &mut serde_json::Value) {
    if let Some((wide, ignored)) = &chosen.card {
        answer["card_wide"] = match wide {
            Some(w) => serde_json::json!({"reason": w.reason, "paths": w.paths}),
            None => serde_json::Value::Null,
        };
        answer["card_ignored_words"] = serde_json::json!(ignored);
        answer["card_by"] = serde_json::json!(chosen.card_by());
        answer["card_picks"] = serde_json::Value::Array(
            chosen
                .picks
                .iter()
                .map(|(path, by)| serde_json::json!({"path": path, "by": by}))
                .collect(),
        );
    }
}

/// The helper folders a Rust test file declares: `mod <x>;` lines, also with attributes before
/// them, a `pub` or `pub(crate)` and a comment after them.
pub fn declared_mods(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let mut t = l.trim();
            while t.starts_with("#[") {
                t = t[t.find(']')? + 1..].trim_start();
            }
            if t.starts_with("pub(") {
                t = t[t.find(')')? + 1..].trim_start();
            }
            let t = t.strip_prefix("pub ").unwrap_or(t);
            let rest = t.strip_prefix("mod ")?;
            let (name, after) = rest.split_once(';')?;
            let after = after.trim();
            let name = name.trim();
            let plain = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
            (plain && (after.is_empty() || after.starts_with("//"))).then(|| name.to_string())
        })
        .collect()
}

/// The operating systems a file names in `target_os = "<os>"`.
pub fn os_names(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("target_os") {
        rest = &rest[i + "target_os".len()..];
        let t = rest.trim_start();
        let Some(t) = t.strip_prefix('=') else {
            continue;
        };
        let Some(t) = t.trim_start().strip_prefix('"') else {
            continue;
        };
        if let Some(end) = t.find('"') {
            let name = &t[..end];
            if !found.iter().any(|f| f == name) {
                found.push(name.to_string());
            }
        }
    }
    found
}

/// The host's operating system in `cfg(target_os)` spelling.
pub fn host_os() -> &'static str {
    std::env::consts::OS
}

/// What runs the tests: `cargo nextest run` when `cargo nextest --version` succeeds, else one
/// `cargo test` (SPEC-20261122-check-affected-one-slot REQ-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    Nextest,
    CargoTest,
}

impl Runner {
    pub fn word(self) -> &'static str {
        match self {
            Runner::Nextest => "nextest",
            Runner::CargoTest => "cargo-test",
        }
    }

    /// The cargo subcommand of the test step.
    fn sub(self) -> &'static [&'static str] {
        match self {
            Runner::Nextest => &["nextest", "run"],
            Runner::CargoTest => &["test"],
        }
    }
}

/// `cargo nextest --version` in `dir`: nextest when it exits 0, `cargo test` otherwise.
pub fn runner_in(dir: &Path) -> Runner {
    let mut cmd = Command::new("cargo");
    unnumbered(&mut cmd);
    sessionless(&mut cmd);
    let ok = cmd
        .args(["nextest", "--version"])
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Runner::Nextest
    } else {
        Runner::CargoTest
    }
}

/// The earlier and the new state folder names, built at run time (`tests/state_folder_literal_scan.rs`
/// counts them the same way).
pub(crate) fn earlier_state_name() -> String {
    format!(".{}-{}", "moai", "cli")
}

pub(crate) fn new_state_name() -> String {
    format!(".{}", "moai")
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// How often `name` stands in `text` as a whole path segment: not right after a word character
/// and not followed by a word character or `-` (the rule of `tests/state_folder_literal_scan.rs`).
fn count_state_name(text: &str, name: &str) -> usize {
    let mut n = 0;
    let mut from = 0;
    while let Some(at) = text[from..].find(name) {
        let start = from + at;
        let end = start + name.len();
        let before_ok = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !is_word_char(c));
        let after_ok = text[end..]
            .chars()
            .next()
            .is_none_or(|c| !is_word_char(c) && c != '-');
        if before_ok && after_ok {
            n += 1;
        }
        from = end;
    }
    n
}

/// The quoted strings of one `key = ["a", "b"]` line's right side.
fn quoted(rest: &str) -> Vec<String> {
    rest.split('"')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, s)| s.to_string())
        .collect()
}

/// `tests/areas.toml` read by lines (one array per line, as the table's own header asks): the
/// `[areas]` arrays in file order and the `[solo]` files.
fn parse_area_table(text: &str) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let mut areas = Vec::new();
    let mut solo = Vec::new();
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && !line.contains('=') {
            section = line.trim_matches(|c| c == '[' || c == ']').trim();
            continue;
        }
        let Some((key, rest)) = line.split_once('=') else {
            continue;
        };
        match section {
            "areas" => areas.push((key.trim().to_string(), quoted(rest))),
            "solo" if key.trim() == "files" => solo = quoted(rest),
            _ => {}
        }
    }
    (areas, solo)
}

/// The rows `path<TAB>earlier<TAB>new` of the state-folder allow list.
fn parse_allow_rows(text: &str) -> Vec<(String, usize, usize)> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let cols: Vec<&str> = l.trim_end().split('\t').collect();
            match cols.as_slice() {
                [path, e, n] => Some((path.to_string(), e.parse().ok()?, n.parse().ok()?)),
                _ => None,
            }
        })
        .collect()
}

/// The lines that tell what a range's added top-level `tests/*.rs` files break in the two tables
/// that `tests/test_area_layout.rs` and `tests/state_folder_literal_scan.rs` read
/// (SPEC-20261124-new-test-file-precheck): the first word of a file name that no area lists, a
/// file of a moved area, a file named like an area crate, and a state folder name that the allow
/// list does not cover. `moved` are the areas that hold a `tests/<area>/main.rs`; a table that is
/// `None` is absent and its rules are skipped. Each line names the file, the table and what to
/// add. The tables are only read.
pub fn table_violations(
    added: &[String],
    tests: &[TestFile],
    areas: Option<&str>,
    allow: Option<&str>,
    moved: &[String],
) -> Vec<String> {
    table_violations_judging(added, added, tests, areas, allow, moved)
}

/// The test files of `present` (the changed files that still exist) that the cheap `test_tables`
/// step reads, added or not (C-431): a top-level `tests/<name>.rs` and a module of a moved area,
/// `tests/<area>/<name>.rs`. A file the range only edits is judged by the same rules the ledger
/// tests apply to the whole tree, so a gain of a state folder name or of a tree read stops the run
/// before cargo instead of in the ledger step.
pub(crate) fn judged_test_paths(present: &[String], moved: &[String]) -> Vec<String> {
    present
        .iter()
        .filter(|p| {
            let Some(rest) = p.strip_prefix("tests/").and_then(|r| r.strip_suffix(".rs")) else {
                return false;
            };
            match rest.split_once('/') {
                None => true,
                Some((area, name)) => {
                    !name.contains('/') && name != "main" && moved.iter().any(|m| m == area)
                }
            }
        })
        .cloned()
        .collect()
}

/// [`table_violations`] with the files the state-folder allow list counts given apart from the
/// added ones: the area table reads only what the range `added` (a name that is not in it matters
/// for a new file alone), the allow list reads every path of `judged`.
pub fn table_violations_judging(
    added: &[String],
    judged: &[String],
    tests: &[TestFile],
    areas: Option<&str>,
    allow: Option<&str>,
    moved: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    let stems: Vec<&str> = added
        .iter()
        .filter_map(|p| p.strip_prefix("tests/")?.strip_suffix(".rs"))
        .filter(|s| !s.contains('/'))
        .collect();
    if let Some(text) = areas {
        let (table, solo) = parse_area_table(text);
        let area_of = |word: &str| {
            table
                .iter()
                .find(|(_, words)| words.iter().any(|w| w == word))
                .map(|(name, _)| name.as_str())
        };
        for stem in &stems {
            let word = first_word(stem);
            match area_of(word) {
                None => out.push(format!(
                    "tests/{stem}.rs: the first word `{word}` is not in tests/areas.toml; add \"{word}\" to one array of [areas] ({})",
                    table
                        .iter()
                        .map(|(n, _)| n.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
                Some(area) => {
                    if moved.iter().any(|m| m == area) && !solo.iter().any(|s| s == stem) {
                        out.push(format!(
                            "tests/{stem}.rs: the area `{area}` is moved (tests/{area}/main.rs exists); put the file at tests/{area}/{stem}.rs and declare `mod {stem};` in tests/{area}/main.rs"
                        ));
                    }
                }
            }
            if table.iter().any(|(name, _)| name == stem) {
                out.push(format!(
                    "tests/{stem}.rs: the name is that of the area crate `{stem}` in tests/areas.toml; rename the file"
                ));
            }
        }
    }
    if let Some(text) = allow {
        let rows = parse_allow_rows(text);
        let (earlier, new) = (earlier_state_name(), new_state_name());
        // The files whose text the allow list counts: `tests/<name>.rs` and a module of a
        // moved area, `tests/<area>/<name>.rs`, which the list names by that longer path.
        let mut files: Vec<(String, &str, Option<&str>)> = judged
            .iter()
            .filter_map(|p| p.strip_prefix("tests/")?.strip_suffix(".rs"))
            .filter(|s| !s.contains('/'))
            .map(|s| (format!("tests/{s}.rs"), s, None))
            .collect();
        for p in judged {
            let Some((area, name)) = p
                .strip_prefix("tests/")
                .and_then(|r| r.strip_suffix(".rs"))
                .and_then(|r| r.split_once('/'))
            else {
                continue;
            };
            if !name.contains('/') && name != "main" && moved.iter().any(|m| m == area) {
                files.push((p.clone(), name, Some(area)));
            }
        }
        for (path, stem, area) in &files {
            let Some(file) = tests
                .iter()
                .find(|t| t.name == *stem && t.area.as_deref() == *area)
            else {
                continue;
            };
            let have = (
                count_state_name(&file.text, &earlier),
                count_state_name(&file.text, &new),
            );
            if have == (0, 0) {
                continue;
            }
            let row = format!("{path}\t{}\t{}", have.0, have.1);
            match rows.iter().find(|(p, _, _)| p == path) {
                None => out.push(format!(
                    "{path}: spells a state folder name ({earlier} x{}, {new} x{}) and is not in tests/fixtures/state_folder_literals/allow.tsv; use TempHome::state_dir or TempHome::make_earlier_state_dir (tests/common/home.rs), or the resolvers, or for a fixture that builds an earlier layout on purpose add the row `{row}`",
                    have.0, have.1
                )),
                Some((_, ae, an)) => {
                    for (name, count, allowed) in [(&earlier, have.0, *ae), (&new, have.1, *an)] {
                        if count > allowed {
                            out.push(format!(
                                "{path}: spells {name} {count} times, the baseline in tests/fixtures/state_folder_literals/allow.tsv allows {allowed}; use TempHome::state_dir or TempHome::make_earlier_state_dir (tests/common/home.rs) instead of a literal; for a fixture the row would be `{row}`"
                            ));
                        }
                    }
                }
            }
        }
    }
    out
}

/// The lines that tell what a range's added top-level `tests/*.rs` files break in the repository
/// scan list that `tests/repo_scans_table.rs` keeps whole (SPEC-20261124-repo-scans-precheck): a
/// file that walks the tree, one that reads a file outside `tests/` with `include_str!` or
/// `include_bytes!`, one that opens a checked-in file by its path, and a rule file of an `always`
/// scan that no check of the scan runs. `scan_list` is the text of `tools/repo_scans.json`
/// (`None` is an absent list), `tracked` the files git tracks (`None` when they cannot be read).
/// The exemption lists are read from the text of `tests/repo_scans_table.rs` among `tests`. The
/// scan list and the exemption lists are only read.
pub fn scan_violations(
    added: &[String],
    tests: &[TestFile],
    scan_list: Option<&str>,
    tracked: Option<&[String]>,
) -> Vec<String> {
    let Some(scans) = scan_list.and_then(scan_entries) else {
        return Vec::new();
    };
    let stems: Vec<&str> = added
        .iter()
        .filter_map(|p| p.strip_prefix("tests/")?.strip_suffix(".rs"))
        .filter(|s| !s.contains('/'))
        .collect();
    let exempt_text = tests
        .iter()
        .find(|t| t.name == "repo_scans_table")
        .map_or("", |t| t.text.as_str());
    let walk_exempt = exempt_rows(exempt_text, "EXEMPT");
    let include_exempt = exempt_rows(exempt_text, "INCLUDE_STR_EXEMPT");
    let read_exempt = exempt_rows(exempt_text, "FILE_READ_EXEMPT");
    let tracked = tracked.map(Tracked::new);
    let mut out = Vec::new();
    for stem in &stems {
        let Some(test) = tests.iter().find(|t| t.name == *stem) else {
            continue;
        };
        let path = format!("tests/{stem}.rs");
        let (text, names_root) = (test.text.as_str(), test.text.contains("CARGO_MANIFEST_DIR"));
        if names_root
            && RUST_WALK.iter().any(|n| text.contains(n))
            && !scans
                .iter()
                .any(|s| s.rules.contains(&path) || s.test_files.contains(&path))
            && !walk_exempt.iter().any(|(f, _)| *f == path)
        {
            out.push(format!(
                "{path}: names the repository root and walks the tree; add an entry that names it as a rule file to tools/repo_scans.json, or, when it only walks temporary or named files, a row with the reason to EXEMPT in tests/repo_scans_table.rs"
            ));
        }
        for read in include_str_paths(&path, text) {
            if scans.iter().any(|s| s.always_covers(&path, &read))
                || include_exempt.iter().any(|(f, _)| *f == path)
            {
                continue;
            }
            out.push(format!(
                "{path}: reads {read} with include_str! or include_bytes! and no `always` scan names it as a rule file with that path in its scope; add an entry with \"always\": true and a check `--test {stem}` to tools/repo_scans.json, or a row with the reason to INCLUDE_STR_EXEMPT in tests/repo_scans_table.rs"
            ));
        }
        if !names_root {
            continue;
        }
        let Some(tracked) = &tracked else {
            out.push(format!(
                "{path}: names the repository root but `git ls-files` cannot be read, so the checked-in files it may read are not known; run `check affected` again in a git checkout"
            ));
            continue;
        };
        for read in file_read_paths(text, tracked) {
            if scans.iter().any(|s| s.always_covers(&path, &read))
                || read_exempt
                    .iter()
                    .any(|(f, paths)| *f == path && (paths.is_empty() || paths.contains(&read)))
            {
                continue;
            }
            out.push(format!(
                "{path}: opens {read} at run time and no `always` scan names it as a rule file with that path in its scope; add it to a `reads-` scan of tools/repo_scans.json with a check `--test {stem}`, or a row with the reason to FILE_READ_EXEMPT in tests/repo_scans_table.rs when the path is one of the temporary project it builds"
            ));
        }
    }
    for scan in scans.iter().filter(|s| s.always) {
        for rule in &scan.rules {
            let stem = rule
                .strip_prefix("tests/")
                .and_then(|r| r.strip_suffix(".rs"))
                .filter(|s| !s.contains('/'));
            if let Some(stem) = stem.filter(|s| stems.contains(s) && !scan.targets.contains(*s)) {
                out.push(format!(
                    "{}: {rule} is a rule file but no check runs --test {stem}; add `{stem}` to the scan's `test_targets` array in tools/repo_scans.json (one name per line, sorted)",
                    scan.id
                ));
            }
        }
    }
    out
}

/// What marks a Rust test file as walking the tree: it names the repository root and uses one of
/// these (`RUST_WALK` of `tests/repo_scans_table.rs`).
const RUST_WALK: &[&str] = &[
    "read_dir(",
    "ls-files",
    "package_digest(",
    "stage_package(",
    "package_agents(",
    "walk_files(",
    "package_files(",
];

/// The literals that start an interpreter: a file that names one and the repository root runs a
/// checked-in script, so its literal `tools` is the script folder.
const INTERPRETER_LITERALS: &[&str] = &["\"python3\"", "\"bash\"", "\"sh\""];

/// The files git tracks and every folder above them, relative to the root with `/`.
struct Tracked {
    files: BTreeSet<String>,
    dirs: BTreeSet<String>,
}

impl Tracked {
    fn new(paths: &[String]) -> Tracked {
        let (mut files, mut dirs) = (BTreeSet::new(), BTreeSet::new());
        for path in paths {
            for (at, _) in path.match_indices('/') {
                dirs.insert(path[..at].to_string());
            }
            files.insert(path.clone());
        }
        Tracked { files, dirs }
    }

    /// The tracked path a string literal names, if it names one (`repo_path` of
    /// `tests/repo_scans_table.rs`): no space or backslash, a placeholder folder in front and
    /// anything from a placeholder on cut away, outside `tests/`, `target/` and `.git/`. A file
    /// counts at any depth, a folder only with two segments or more.
    fn repo_path(&self, literal: &str) -> Option<String> {
        if literal.chars().any(|c| c.is_whitespace() || c == '\\') {
            return None;
        }
        let mut literal = literal;
        while let Some(rest) = literal
            .strip_prefix('{')
            .and_then(|r| r.split_once("}/"))
            .filter(|(name, _)| !name.contains(['{', '}', '/']))
            .map(|(_, rest)| rest)
        {
            literal = rest;
        }
        let cut = literal
            .find(['{', '<', '*', '$'])
            .map_or(literal, |at| &literal[..at]);
        let path = cut.trim_start_matches("./").trim_matches('/');
        let first = path.split('/').next().unwrap_or("");
        if path.is_empty() || path.contains("..") || ["tests", "target", ".git"].contains(&first) {
            return None;
        }
        let is_file = self.files.contains(path);
        let is_folder = path.contains('/') && self.dirs.contains(path);
        (is_file || is_folder).then(|| path.to_string())
    }
}

/// The string literals of Rust source, escapes as written. Line and block comments, raw strings
/// and the character literals `'"'` and `'\"'` are skipped so their quotes pair nothing.
fn string_literals(text: &str) -> Vec<String> {
    literals_at(text).into_iter().map(|(_, s)| s).collect()
}

/// [`string_literals`] with the byte offset of each literal's opening quote.
fn literals_at(text: &str) -> Vec<(usize, String)> {
    let b = text.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i += 2;
            }
            b'\'' if b.get(i + 1) == Some(&b'"') && b.get(i + 2) == Some(&b'\'') => i += 3,
            b'\'' if b.get(i + 1..i + 4) == Some(b"\\\"'") => i += 4,
            b'r' if i == 0 || !ident(b[i - 1]) => {
                let hashes = b[i + 1..].iter().take_while(|c| **c == b'#').count();
                if b.get(i + 1 + hashes) != Some(&b'"') {
                    i += 1;
                    continue;
                }
                let mut close = vec![b'"'];
                close.extend(std::iter::repeat_n(b'#', hashes));
                let body = i + 2 + hashes;
                match b[body..].windows(close.len()).position(|w| w == &close[..]) {
                    Some(end) => i = body + end + close.len(),
                    None => break,
                }
            }
            b'"' => {
                let start = i + 1;
                i = start;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                if i >= b.len() {
                    break;
                }
                out.push((start - 1, text[start..i].to_string()));
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// The repository paths a test file spells as string literals and so may read: a file that names
/// `CARGO_MANIFEST_DIR`, with the tracked paths of its literals, and the script folder `tools`
/// next to an interpreter literal (`file_read_paths` of `tests/repo_scans_table.rs`).
fn file_read_paths(text: &str, tracked: &Tracked) -> Vec<String> {
    if !text.contains("CARGO_MANIFEST_DIR") {
        return Vec::new();
    }
    let literals = string_literals(text);
    let mut out: Vec<String> = literals
        .iter()
        .filter_map(|literal| tracked.repo_path(literal))
        .collect();
    if INTERPRETER_LITERALS.iter().any(|i| text.contains(i))
        && literals.iter().any(|l| l == "tools")
        && tracked.dirs.contains("tools")
    {
        out.push("tools".to_string());
    }
    out.sort();
    out.dedup();
    out
}

/// The repository paths (relative to the root, with `/`) a Rust file at `file` reads with
/// `include_str!("<literal>")` or `include_bytes!("<literal>")`, for the literals that leave
/// `tests/` (`include_str_paths` of `tests/repo_scans_table.rs`).
fn include_str_paths(file: &str, text: &str) -> Vec<String> {
    const OPENS: [&str; 2] = ["include_str!(\"", "include_bytes!(\""];
    let folder = file.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut out = Vec::new();
    for open in OPENS {
        let mut rest = text;
        while let Some(at) = rest.find(open) {
            rest = &rest[at + open.len()..];
            let Some(end) = rest.find('"') else { break };
            let literal = &rest[..end];
            rest = &rest[end..];
            if !literal.contains("..") {
                continue;
            }
            let mut parts: Vec<&str> = folder.split('/').filter(|s| !s.is_empty()).collect();
            for segment in literal.split('/') {
                match segment {
                    ".." => {
                        parts.pop();
                    }
                    "." | "" => {}
                    other => parts.push(other),
                }
            }
            let path = parts.join("/");
            if !path.starts_with("tests/") {
                out.push(path);
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The rows of the exemption list `const <name>` in the text of `tests/repo_scans_table.rs`: each
/// row is `(first string, strings inside a nested list)`. A list of a row that names no path is
/// empty. Comments and the text of the strings are skipped, so a commented row is no row.
fn exempt_rows(text: &str, name: &str) -> Vec<(String, Vec<String>)> {
    let Some(at) = text.find(&format!("const {name}:")) else {
        return Vec::new();
    };
    let Some(open) = text[at..].find("= &[") else {
        return Vec::new();
    };
    let b = text.as_bytes();
    let mut i = at + open + "= &[".len();
    let (mut rows, mut paren, mut bracket) = (Vec::new(), 0usize, 0usize);
    let mut row: Vec<(String, usize)> = Vec::new();
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i += 2;
            }
            b'"' => {
                let start = i + 1;
                i = start;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                if paren > 0 {
                    row.push((text[start..i.min(b.len())].to_string(), bracket));
                }
                i += 1;
            }
            b'(' => {
                if paren == 0 {
                    row.clear();
                    bracket = 0;
                }
                paren += 1;
                i += 1;
            }
            b')' => {
                paren = paren.saturating_sub(1);
                if paren == 0 {
                    if let Some((file, _)) = row.iter().find(|(_, d)| *d == 0) {
                        let paths = row
                            .iter()
                            .filter(|(_, d)| *d > 0)
                            .map(|(s, _)| s.clone())
                            .collect();
                        rows.push((file.clone(), paths));
                    }
                    row.clear();
                }
                i += 1;
            }
            b'[' => {
                if paren > 0 {
                    bracket += 1;
                }
                i += 1;
            }
            b']' => {
                if paren == 0 {
                    break;
                }
                bracket = bracket.saturating_sub(1);
                i += 1;
            }
            _ => i += 1,
        }
    }
    rows
}

/// One planned step. The `heavy` steps run one after another under one heavy slot hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub label: String,
    pub program: String,
    pub args: Vec<String>,
    pub heavy: bool,
    pub env: Vec<(String, String)>,
    /// An in-process step: the verdict lines, decided when the plan is made. The run writes them
    /// to the step's log and exits 1 when there are any; it starts no program.
    pub report: Option<Vec<String>>,
}

/// How a repository is verified (SPEC-20261125-check-affected-non-rust, and
/// SPEC-20261221-declared-checks-with-rust for cargo beside declared checks).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stack {
    /// The cargo steps and no declared check: a `Cargo.toml` at the top folder, or a `.rs` file at
    /// the head with no declared check.
    Rust,
    /// A `Cargo.toml` at the top folder and these declared checks: both run.
    RustAndDeclared(Vec<CheckEntry>),
    /// No `Cargo.toml` at the top folder, and the profile declares these checks: only they run.
    Declared(Vec<CheckEntry>),
    /// No cargo step and no declared check can be read; the text says why.
    Undeclared(String),
}

impl Stack {
    /// Whether the plan holds the cargo steps.
    pub(crate) fn has_cargo(&self) -> bool {
        matches!(self, Stack::Rust | Stack::RustAndDeclared(_))
    }

    /// Whether the plan holds declared checks. No Rust target names them, so a caller that
    /// narrows a run by targets has to run them anyway.
    pub(crate) fn has_declared(&self) -> bool {
        matches!(self, Stack::RustAndDeclared(_) | Stack::Declared(_))
    }

    /// Whether the cargo steps are all the plan verifies, so a result may stand on the Rust
    /// toolchain and the tree alone (the reuse record and the docs-only receipt).
    fn is_pure_rust(&self) -> bool {
        matches!(self, Stack::Rust)
    }
}

/// What the answer says when nothing could be verified: the result is `not_run`, never `PASS`.
const NOT_RUN_NEXT: &str = "declare the project's check commands as `checks` (a list of {\"id\": \"test\", \"command\": \"<one-line command>\"}) in .moai/project.yaml, commit it, and run `moai check affected` again; the `/moai project` interview saves them. Until then nothing was verified.";

/// The answer's one word for the stack (REQ-9): what was and was not verified is said per
/// adapter.
fn stack_word(stack: &Stack) -> &'static str {
    match stack {
        Stack::Rust => "rust",
        Stack::RustAndDeclared(_) => "rust+declared",
        Stack::Declared(_) => "declared",
        Stack::Undeclared(_) => "undeclared",
    }
}

/// The answer's `not_run` object, `Null` unless the stack has no declared check. The `next`
/// text names the languages the manifests detected (REQ-9) and keeps the pinned shape of the
/// declared-checks guidance; it invents no command per language (decision 12735).
fn not_run_note(stack: &Stack, detected: &[String]) -> serde_json::Value {
    match stack {
        Stack::Undeclared(reason) => {
            let langs = if detected.is_empty() {
                "no language".to_string()
            } else {
                detected.join(", ")
            };
            serde_json::json!({
                "reason": reason,
                "detected": detected,
                "next": format!("the manifests name {langs}; {NOT_RUN_NEXT}"),
            })
        }
        _ => serde_json::Value::Null,
    }
}

/// Whether `head` tracks a path `wanted` accepts. A git that cannot answer reads as `true`, so the
/// Rust steps stay and a skipped one is still named.
fn tracks(root: &Path, head: &str, wanted: impl Fn(&str) -> bool) -> bool {
    git(root, &["ls-tree", "-r", "--name-only", "-z", head])
        .map(|out| out.split('\0').any(wanted))
        .unwrap_or(true)
}

/// Whether the merge base of the range, the one its diff starts at, holds a `Cargo.toml` at the
/// top folder. A git that cannot answer reads as `true`.
fn base_holds_manifest(root: &Path, base: &str, head: &str) -> bool {
    git(root, &["merge-base", base, head])
        .and_then(|mb| {
            git(
                root,
                &["ls-tree", "--name-only", mb.trim(), "--", "Cargo.toml"],
            )
        })
        .map(|out| !out.trim().is_empty())
        .unwrap_or(true)
}

/// The stack of the checkout at `root` for the range `base`..`head`, and the summary word that
/// names what no step verifies (SPEC-20261221-declared-checks-with-rust). The cargo steps are
/// planned for a `Cargo.toml` at the top folder, for one the merge base held and the range deletes,
/// and, when no check is declared, for a tracked `.rs` file (D-1). The profile's declared `checks`
/// run beside them, or alone.
fn read_stack(root: &Path, base: &str, head: &str) -> (Stack, Option<&'static str>) {
    let manifest = root.join("Cargo.toml").is_file();
    let mut unreadable = false;
    let declared = match crate::profile::read_profile(root) {
        Ok((profile, _)) => profile
            .checks
            .filter(|c| !c.is_empty())
            .ok_or_else(|| "the profile declares no `checks`".to_string()),
        Err(e) if e == crate::profile::PROFILE_MISSING => {
            Err("the project has no profile".to_string())
        }
        Err(e) => {
            unreadable = true;
            Err(format!("the profile cannot be read ({e})"))
        }
    };
    // @cc:careful without the merge base's manifest a range could drop its cargo steps by
    // deleting `Cargo.toml` (REQ-8).
    let cargo = manifest
        || base_holds_manifest(root, base, head)
        || (declared.is_err() && tracks(root, head, |p| p.ends_with(".rs")));
    let stack = match (cargo, declared) {
        (true, Ok(checks)) => Stack::RustAndDeclared(checks),
        (true, Err(_)) => Stack::Rust,
        (false, Ok(checks)) => Stack::Declared(checks),
        (false, Err(why)) => Stack::Undeclared(why),
    };
    let note = if manifest && unreadable {
        Some("declared=unreadable")
    } else if matches!(stack, Stack::Declared(_))
        && tracks(root, head, |p| {
            p.ends_with(".rs") || p.ends_with("/Cargo.toml")
        })
    {
        Some("rust=not_run")
    } else {
        None
    };
    (stack, note)
}

/// One heavy `sh -c` step per declared check, labeled `check:<id>`, in the declared order.
fn declared_steps(checks: &[CheckEntry]) -> impl Iterator<Item = Step> + '_ {
    checks
        .iter()
        .map(|c| step(&format!("check:{}", c.id), "sh", &["-c", &c.command], true))
}

/// The steps of a range that has no cargo step: `git diff --check`, `bash -n` of each changed
/// script and the declared checks (REQ-2 of SPEC-20261125-check-affected-non-rust).
fn other_steps(checks: &[CheckEntry], present: &[String], range: &str) -> Vec<Step> {
    let mut out = vec![step(
        "diff_check",
        "git",
        &["diff", "--check", range],
        false,
    )];
    for p in present.iter().filter(|p| p.ends_with(".sh")) {
        out.push(step(
            &format!("bash_n:{p}"),
            "bash",
            &["-n", "--", p],
            false,
        ));
    }
    out.extend(declared_steps(checks));
    out
}

/// The steps of a range for the repository's stack: [`steps_for`] for a repository with cargo,
/// followed by its declared checks when it declares any, and the declared checks alone otherwise.
/// `card` is true for a `--card` request: when the range then changes
/// no Rust path ([`windows::rust_path`]), the plan holds no `clippy` step and no library or binary
/// unit tests (SPEC-20261206-cheap-checks-first REQ-7). A bare, `--lane` or `--full` request, and
/// the landing check, pass `false` and keep every step (REQ-8).
pub fn plan_steps(
    facts: &Facts,
    sel: &Selection,
    range: &str,
    runner: Runner,
    threads: Option<usize>,
    card: bool,
) -> Vec<Step> {
    match &facts.stack {
        Stack::Rust | Stack::RustAndDeclared(_) => {
            let names = crate_names(&facts.root);
            let rust_free = card && !facts.changed.iter().any(|p| windows::rust_path(p));
            let mut planned = steps_for(
                &names,
                sel,
                &facts.present,
                range,
                runner,
                threads,
                !rust_free,
            );
            windows::plan(&mut planned, facts);
            // A range that changes the docs site or an installer script it serves builds the
            // site, so a broken site cannot read as a PASS (SPEC-20261212-site-build-in-card-check).
            site::plan(&mut planned, facts);
            // The ledger tests are the first heavy step, so a hand-kept table that was not
            // updated stops the run before `clippy` and `test` (SPEC-20261125-check-fast-and-fix
            // REQ-5, REQ-7). An end-line violation is a cheap step before it.
            let at = planned.iter().take_while(|s| !s.heavy).count();
            let early = crate::check_fast::endline_step_if_any(facts)
                .into_iter()
                .chain(crate::check_fast::ledger_step(facts, runner));
            planned.splice(at..at, early);
            if let Stack::RustAndDeclared(checks) = &facts.stack {
                planned.extend(declared_steps(checks));
            }
            planned
        }
        Stack::Declared(checks) => other_steps(checks, &facts.present, range),
        Stack::Undeclared(_) => other_steps(&[], &facts.present, range),
    }
}

/// A step of the plan: `<program> <args>`, no environment, run as a program (`report` is `None`).
pub(crate) fn step(label: &str, program: &str, args: &[&str], heavy: bool) -> Step {
    Step {
        label: label.to_string(),
        program: program.to_string(),
        args: args.iter().map(|s| s.to_string()).collect(),
        heavy,
        env: Vec::new(),
        report: None,
    }
}

/// The cheap step `test_tables` (SPEC-20261124-new-test-file-precheck): the added top-level
/// `tests/*.rs` files checked against the area table and the state-folder allow list, and, since
/// C-431, every changed test file ([`judged_test_paths`]) against the allow list and the scan list.
/// `None` when the range adds no top-level file and no changed test file breaks a table, or the
/// repository has none of the tables, so the plan, the log and the summary of every other run stay
/// as they were.
fn table_step(facts: &Facts) -> Option<Step> {
    let added = facts
        .added
        .iter()
        .filter(|p| {
            p.strip_prefix("tests/")
                .and_then(|r| r.strip_suffix(".rs"))
                .is_some_and(|s| !s.contains('/'))
        })
        .count();
    let judged = judged_test_paths(&facts.present, &facts.moved);
    if (added == 0 && judged.is_empty())
        || (facts.areas_text.is_none()
            && facts.allow_text.is_none()
            && facts.scan_list.is_none()
            && facts.unreadable.is_empty())
    {
        return None;
    }
    let mut lines = table_violations_judging(
        &facts.added,
        &judged,
        &facts.tests,
        facts.areas_text.as_deref(),
        facts.allow_text.as_deref(),
        &facts.moved,
    );
    if let Some(list) = facts.scan_list.as_deref() {
        if scan_entries(list).is_none() {
            lines.push(
                "tools/repo_scans.json: the table exists but cannot be read (it is not JSON with a `scans` list whose entries each have a `test_targets` or a `checks` list); fix or restore it, it is not treated as absent"
                    .to_string(),
            );
        }
    }
    lines.extend(scan_violations(
        &judged,
        &facts.tests,
        facts.scan_list.as_deref(),
        facts.tracked.as_deref(),
    ));
    for (table, error) in &facts.unreadable {
        // The scan list's own file says what its entries hold, as the line above does.
        let shape = if table == "tools/repo_scans.json" {
            " (its entries each have a `test_targets` or a `checks` list)"
        } else {
            ""
        };
        lines.push(format!(
            "{table}: the table exists but cannot be read ({error}){shape}; fix or restore it, it is not treated as absent"
        ));
    }
    // A range that adds no top-level test file plans the step only to name a miss, so the plan,
    // the log and the summary of a clean run that edits test files stay as they were.
    if added == 0 && lines.is_empty() {
        return None;
    }
    let what = if added > 0 {
        format!("{added} added test file(s)")
    } else {
        format!("{} changed test file(s)", judged.len())
    };
    let mut s = step(
        "test_tables",
        "(in-process)",
        &["test_tables", &what],
        false,
    );
    s.report = Some(lines);
    Some(s)
}

/// The cheap step `trailers` (SPEC-20261126-check-affected-trailers-flaky): the rules of
/// `moai trailer-check` applied to the range on the checkout's branch. `None` when no finding
/// fails, so the plan, the log and the summary of every other run stay as they were. A range that
/// cannot be read fails the step: an unread range is not a clean one.
pub(crate) fn trailers_step(facts: &Facts) -> Option<Step> {
    range_trailers(facts).0
}

/// [`trailers_step`] with the summary word `from_sync=<branch>:<commits>` of the commits a synced
/// branch's findings were not failed for (SPEC-20261224-synced-commit-trailers REQ-7), several
/// branches joined by commas; no word when none was left out.
fn range_trailers(facts: &Facts) -> (Option<Step>, Option<String>) {
    let range = format!("{}..{}", facts.base, facts.head);
    let mut from_sync = None;
    let lines: Vec<String> = match crate::trailers::check(&facts.root, &range, None, None) {
        Ok(answer) => {
            from_sync = answer["from_sync"].as_object().map(|branches| {
                let counts: Vec<String> = branches
                    .iter()
                    .map(|(branch, commits)| format!("{branch}:{commits}"))
                    .collect();
                format!("from_sync={}", counts.join(","))
            });
            answer["findings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|f| f["fails"] == serde_json::json!(true))
                .map(|f| {
                    let text = |k: &str| f[k].as_str().unwrap_or_default().to_string();
                    format!("{} {}: {}", text("sha"), text("kind"), text("detail"))
                })
                .collect()
        }
        Err(e) => vec![format!("the trailers of {range} cannot be checked: {e}")],
    };
    if lines.is_empty() {
        return (None, from_sync);
    }
    let mut s = step(
        "trailers",
        "(in-process)",
        &["trailers", &format!("{} failing finding(s)", lines.len())],
        false,
    );
    s.report = Some(lines);
    (Some(s), from_sync)
}

/// The in-process steps of a run, each present only when it has something to report, and the
/// `from_sync=` word of [`range_trailers`].
fn in_process_steps(facts: &Facts) -> (Vec<Step>, Option<String>) {
    let (trailers, from_sync) = range_trailers(facts);
    let steps = table_step(facts).into_iter().chain(trailers).collect();
    (steps, from_sync)
}

/// `steps` with the in-process steps placed after the last cheap step and before the first heavy
/// one.
fn plan(in_process: &[Step], mut planned: Vec<Step>) -> Vec<Step> {
    let at = planned.iter().take_while(|s| !s.heavy).count();
    planned.splice(at..at, in_process.iter().cloned());
    planned
}

/// The changed operation files, which `cargo fmt` does not reach: `src/ops/mod.rs` takes them in
/// with `include!`.
fn ops_files(present: &[String]) -> Vec<&String> {
    present
        .iter()
        .filter(|p| p.starts_with("src/ops/") && p.ends_with(".rs"))
        .collect()
}

/// The one command that formats what the `fmt` and `ops_rustfmt` steps check. A person or agent
/// runs it; no step rewrites a file. A path the shell would read is quoted.
fn format_command(present: &[String]) -> String {
    let mut command = "cargo fmt --all".to_string();
    let ops = ops_files(present);
    if !ops.is_empty() {
        command.push_str(" && rustfmt --edition 2021");
        for path in ops {
            let plain = path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_./-".contains(&b));
            command.push(' ');
            if plain {
                command.push_str(path);
            } else {
                command.push_str(&crate::lane_env::quote(Path::new(path)));
            }
        }
    }
    command
}

/// The steps of a selection, in the order the summary names them (REQ-4, REQ-7). `names` are the
/// checked tree's, or why they cannot be read; `present` are the changed paths that exist in the
/// checkout; `runner` runs the one `test` step. `threads` is the test-thread cap of that step and
/// of no other (SPEC-20261120-test-parallelism-cap REQ-1): `-j <n>` right after `run` for
/// nextest, `RUST_TEST_THREADS=<n>` in the step env for libtest; `None` adds nothing (the caller
/// set the knob, or nothing was asked).
fn steps_for(
    names: &Result<CrateNames>,
    sel: &Selection,
    present: &[String],
    range: &str,
    runner: Runner,
    threads: Option<usize>,
    unit_tests: bool,
) -> Vec<Step> {
    let mut out = vec![
        step("diff_check", "git", &["diff", "--check", range], false),
        step("fmt", "cargo", &["fmt", "--all", "--", "--check"], false),
    ];
    let ops = ops_files(present);
    if !ops.is_empty() {
        let mut s = step(
            "ops_rustfmt",
            "rustfmt",
            &["--edition", "2021", "--check"],
            false,
        );
        s.args.extend(ops.into_iter().cloned());
        out.push(s);
    }
    for p in present.iter().filter(|p| p.ends_with(".sh")) {
        out.push(step(
            &format!("bash_n:{p}"),
            "bash",
            &["-n", "--", p],
            false,
        ));
    }
    // `unit_tests` is false only for a `--card` range that changes no Rust path (REQ-7): clippy
    // and the library and binary tests cannot be changed by it, so they are not planned.
    if unit_tests {
        out.push(cargo_step(
            "clippy",
            &["clippy"],
            &["--all-targets", "--", "-D", "warnings"],
        ));
    }
    // The library, binary and selected target tests in one call (SPEC-20261122-check-affected-
    // one-slot REQ-3): one build graph and, with nextest, the binaries run side by side. The
    // binary tests are the one binary that runs tests: `--bins` would also build and run the
    // harness of every other binary, even one whose `[[bin]]` says `test = false` (D-5). A tree
    // whose names cannot be read runs every target, so nothing is picked by a guessed name.
    let mut rest = vec!["--no-fail-fast".to_string()];
    let mut picked = 0;
    if let Ok(names) = names {
        if unit_tests {
            rest.push("--lib".to_string());
            if let Some(bin) = &names.bin {
                rest.push("--bin".to_string());
                rest.push(bin.clone());
            }
        }
        // A selected name that is a module of an area crate runs through that crate, built once
        // (SPEC-20261123-test-area-crates REQ-5). Nextest narrows the crate to the selected
        // modules with one filterset; `cargo test` has no per-binary filter and runs the whole
        // crate.
        let mut built: BTreeSet<&str> = BTreeSet::new();
        for t in &sel.rust {
            let target = sel.areas.get(t).unwrap_or(t);
            if built.insert(target.as_str()) {
                rest.push("--test".to_string());
                rest.push(target.clone());
                picked += 1;
            }
        }
        // Without the unit tests the filterset names no library or binary part, and only a
        // selection of area modules needs it (the `units` narrow the library alone).
        let narrows = !sel.areas.is_empty() || (unit_tests && !sel.units.is_empty());
        if runner == Runner::Nextest && narrows {
            rest.push("-E".to_string());
            rest.push(area_filterset(sel, unit_tests));
        }
        // A readable tree with no unit tests and no selected target has nothing to run: the
        // step is left out, never planned as a bare `nextest run` that would run every target.
        if !unit_tests && picked == 0 {
            return out;
        }
    }
    let refs: Vec<&str> = rest.iter().map(String::as_str).collect();
    let mut test = cargo_step("test", runner.sub(), &refs);
    if let Some(n) = threads {
        match runner {
            Runner::Nextest => {
                // After `nextest run`, before the flags the step was built with.
                test.args.splice(2..2, ["-j".to_string(), n.to_string()]);
            }
            Runner::CargoTest => test
                .env
                .push(("RUST_TEST_THREADS".to_string(), n.to_string())),
        }
    }
    out.push(test);
    out
}

/// The nextest filterset of a selection that holds modules of area crates or narrows the library
/// tests: the library tests (all of them, or only the changed modules' when the selection names
/// `units`), the binary tests, every target of its own, and in each area crate only the selected
/// modules, or the crate itself when every module is selected.
fn area_filterset(sel: &Selection, unit_tests: bool) -> String {
    let mut parts = Vec::new();
    if unit_tests {
        parts = if sel.units.is_empty() {
            vec!["kind(lib)".to_string()]
        } else {
            sel.units
                .iter()
                .map(|u| format!("(kind(lib) & test(/^{u}::/))"))
                .collect()
        };
        parts.push("kind(bin)".to_string());
        if !sel.units.is_empty() {
            let named = sel.lib_tests.iter();
            parts.extend(named.map(|n| format!("(kind(lib) & test(/{n}/))")));
        }
    }
    let mut modules: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for t in &sel.rust {
        match sel.areas.get(t) {
            Some(area) => modules.entry(area).or_default().push(t),
            None => parts.push(format!("binary(={t})")),
        }
    }
    for (area, names) in modules {
        if sel.whole.contains(area) {
            parts.push(format!("binary(={area})"));
            continue;
        }
        let tests: Vec<String> = names.iter().map(|m| format!("test(/^{m}::/)")).collect();
        parts.push(format!("(binary(={area}) & ({}))", tests.join(" | ")));
    }
    parts.join(" | ")
}

/// A cargo step: `cargo <sub> --locked --offline <rest>`.
fn cargo_step(label: &str, sub: &[&str], rest: &[&str]) -> Step {
    let mut args: Vec<String> = sub.iter().map(|s| s.to_string()).collect();
    args.extend(["--locked".to_string(), "--offline".to_string()]);
    args.extend(rest.iter().map(|s| s.to_string()));
    Step {
        label: label.to_string(),
        program: "cargo".to_string(),
        args,
        heavy: true,
        env: Vec::new(),
        report: None,
    }
}

/// What a range gives: the commits, the changed paths and the Rust test files of `tests/`.
pub struct Facts {
    /// The repository's top folder (`--dir` may be a folder inside it).
    pub root: std::path::PathBuf,
    pub base: String,
    pub head: String,
    pub changed: Vec<String>,
    pub present: Vec<String>,
    pub tests: Vec<TestFile>,
    pub scan_list: Option<String>,
    /// The scan registry's text at the merge base and at the head, read only when the range
    /// changes it (SPEC-20261125-registry-add-check-set).
    pub registry: Option<RegistryTexts>,
    /// The paths the range adds (`--diff-filter=A`).
    pub added: Vec<String>,
    /// The string literals of the range's added hunk lines, per changed `src/**/*.rs` path, each
    /// at least [`MIN_PINNED_LITERAL`] characters (SPEC-20261217-check-tool-rules REQ-1): the
    /// wording a test may pin. A key that is a `card_links` marker holds paths instead
    /// (see [`hunk_literals`]).
    pub hunk_literals: BTreeMap<String, BTreeSet<String>>,
    /// `tests/areas.toml` and the state-folder allow list, as the checkout holds them.
    pub areas_text: Option<String>,
    pub allow_text: Option<String>,
    /// A table that exists but cannot be read (no `NotFound`): its path and the read error. Such a
    /// table is not an absent one (SPEC-20261124-new-test-file-precheck REQ-10).
    pub unreadable: Vec<(String, String)>,
    /// The files git tracks, read only when the range adds a top-level test file; `None` when
    /// they were not read or cannot be (SPEC-20261124-repo-scans-precheck D-4).
    pub tracked: Option<Vec<String>>,
    /// The test folders that hold a `main.rs` (the moved areas).
    pub moved: Vec<String>,
    /// How the repository is verified: the cargo steps, the profile's declared checks, or both.
    pub stack: Stack,
    /// The summary word that names what no step verifies (`rust=not_run`, `declared=unreadable`),
    /// if any (SPEC-20261221-declared-checks-with-rust REQ-5, REQ-7).
    pub stack_note: Option<&'static str>,
    /// The languages the project's own manifests name (SPEC-20261204-check-affected-defaults
    /// REQ-9): the adapter of a non-Rust stack names them in the answer and in the not_run
    /// note, and no command is invented per language (decision 12735).
    pub detected: Vec<String>,
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    unnumbered(&mut cmd);
    sessionless(&mut cmd);
    let o = cmd
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !o.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn commit(dir: &Path, rev: &str) -> Result<String> {
    if rev.is_empty() || rev.starts_with('-') {
        return Err(format!("check affected refused: `{rev}` is not a revision"));
    }
    git(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ],
    )
    .map(|s| s.trim().to_string())
    .map_err(|_| format!("check affected refused: the revision `{rev}` cannot be read"))
}

/// Split `<base>..<head>`; a three-dot range or a missing side is refused.
pub fn split_range(range: &str) -> Result<(&str, &str)> {
    match range.split_once("..") {
        Some((b, h)) if !b.is_empty() && !h.is_empty() && !h.starts_with('.') => Ok((b, h)),
        _ => Err(format!(
            "check affected refused: `{range}` is not `<base>..<head>`"
        )),
    }
}

/// The string literal a test must pin for the wording rule to pick it, in characters
/// (SPEC-20261217-check-tool-rules REQ-1): the bar that keeps common short texts — a key, a
/// word — from picking tests they do not pin.
const MIN_PINNED_LITERAL: usize = 12;

/// The string literals the range's added hunk lines carry, per changed `src/**/*.rs` path, each
/// at least [`MIN_PINNED_LITERAL`] characters (SPEC-20261217-check-tool-rules REQ-1): the
/// wording of a message, a key or a printed line that a test may pin. The diff is read once
/// with no context lines; a side git cannot diff (a binary file) and a non-ASCII path (git
/// quotes the name) contribute nothing, so such a path is judged by the other rules alone. An
/// unreadable diff is an empty map, which keeps the selection the path rules' answer (REQ-2).
///
/// Each of `markers` (the `added` texts of the scan list's `card_links` rows) that an added line
/// holds is a key of its own, and under it stand the paths of those lines; no marker is a path.
fn hunk_literals(
    dir: &Path,
    range: &str,
    changed: &[String],
    markers: &BTreeSet<String>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let Ok(diff) = git(dir, &["diff", "-U0", "--no-renames", range]) else {
        return out;
    };
    let sources: BTreeSet<&str> = changed
        .iter()
        .filter(|p| p.starts_with("src/") && p.ends_with(".rs"))
        .map(|p| p.as_str())
        .collect();
    let mut current: Option<&str> = None;
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("+++ b/") {
            current = sources.get(rest).copied();
        } else if line.starts_with("diff --git ") {
            current = None;
        } else if let (Some(rest), Some(path)) = (line.strip_prefix('+'), current) {
            for marker in markers.iter().filter(|m| rest.contains(m.as_str())) {
                out.entry(marker.clone())
                    .or_default()
                    .insert(path.to_string());
            }
            for text in quoted_texts(rest) {
                if text.chars().count() >= MIN_PINNED_LITERAL {
                    out.entry(path.to_string()).or_default().insert(text);
                }
            }
        }
    }
    out
}

/// The texts of the string literals one source line holds, escape sequences kept as written so
/// a test that holds the same escaped form matches. A line's quotes inside a raw string or a
/// comment read as literal bounds; a text they yield is one a test can hold as its own, so the
/// extra candidates only ever add a pick the wording rule can justify.
fn quoted_texts(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inner = String::new();
    let mut in_string = false;
    let mut escaped = false;
    for c in line.chars() {
        if in_string {
            if escaped {
                inner.push(c);
                escaped = false;
            } else {
                match c {
                    '\\' => {
                        inner.push(c);
                        escaped = true;
                    }
                    '"' => {
                        out.push(std::mem::take(&mut inner));
                        in_string = false;
                    }
                    _ => inner.push(c),
                }
            }
        } else if c == '"' {
            in_string = true;
        }
    }
    out
}

/// Read the range and the project's Rust test files. Reads git and the files only.
pub fn read_facts(dir: &Path, range: &str) -> Result<Facts> {
    let (b, h) = split_range(range)?;
    let base = commit(dir, b)?;
    let head = commit(dir, h)?;
    let root = std::path::PathBuf::from(git(dir, &["rev-parse", "--show-toplevel"])?.trim());
    let dir = root.as_path();
    // `-z` keeps a non-ASCII name unquoted, `--no-renames` lists the old path of a move too.
    let changed: Vec<String> = git(
        dir,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            &format!("{base}...{head}"),
        ],
    )?
    .split('\0')
    .filter(|l| !l.is_empty())
    .map(String::from)
    .collect();
    let added: Vec<String> = git(
        dir,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "--diff-filter=A",
            "-z",
            &format!("{base}...{head}"),
        ],
    )?
    .split('\0')
    .filter(|l| !l.is_empty())
    .map(String::from)
    .collect();
    let present: Vec<String> = changed
        .iter()
        .filter(|p| dir.join(p).is_file())
        .cloned()
        .collect();
    let mut tests = Vec::new();
    let mut moved = Vec::new();
    let mut area_modules = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir.join("tests")) {
        for e in entries.flatten() {
            let path = e.path();
            if path.join("main.rs").is_file() {
                if let Some(name) = path.file_name().and_then(|f| f.to_str()) {
                    moved.push(name.to_string());
                    area_modules.extend(read_area_modules(&path, name));
                }
            }
            if !path.is_file() {
                continue;
            }
            let Some(file) = path.file_name().and_then(|f| f.to_str()) else {
                continue;
            };
            let name = stem(file).to_string();
            if file.ends_with(".rs") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                tests.push(TestFile {
                    name,
                    modules: declared_mods(&text),
                    os: os_names(&text),
                    helpers: loaded_helpers(&dir.join("tests"), "tests", &text),
                    text,
                    area: None,
                    command_paths: BTreeSet::new(),
                });
            }
        }
    }
    tests.extend(area_modules);
    tests.sort_by(|a, b| a.name.cmp(&b.name));
    // A file these rules cannot read stops `list` and a run, not every reader of the facts.
    let names = crate_names(dir);
    note_commands(&mut tests, &command_names(dir, &changed, lib_of(&names)).0);
    let mut unreadable = Vec::new();
    // The scan list is `None` when it cannot be read, as it always was for the selection; the
    // table step reads the reason from `unreadable`. A check that names a module of an area crate
    // (`--test card card_cli::`) is read as the old target `card_cli`.
    let scan_list = read_table(dir, "tools/repo_scans.json", &mut unreadable)
        .map(|text| fold_area_checks(&text, &moved));
    let markers: BTreeSet<String> = scan_list
        .as_deref()
        .and_then(card_link_entries)
        .into_iter()
        .flatten()
        .flat_map(|row| row.added)
        .collect();
    let hunk_literals = hunk_literals(dir, &format!("{base}...{head}"), &changed, &markers);
    let registry = changed
        .iter()
        .any(|p| p == crate::gate::SCAN_REGISTRY)
        .then(|| read_registry_texts(dir, &base, &head, &moved));
    // The tracked files are read for any changed test file, as the scan step judges those too.
    let changes_test_file = !judged_test_paths(&present, &moved).is_empty();
    let tracked = if changes_test_file {
        git(dir, &["ls-files", "-z"]).ok().map(|out| {
            out.split('\0')
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect()
        })
    } else {
        None
    };
    let areas_text = read_table(dir, "tests/areas.toml", &mut unreadable);
    let allow_text = read_table(
        dir,
        "tests/fixtures/state_folder_literals/allow.tsv",
        &mut unreadable,
    );
    let (stack, stack_note) = read_stack(dir, &base, &head);
    // The languages the project's manifests name (REQ-9), read in-process with no process
    // start: the answer names them and never turns one into a command (decision 12735).
    let detected = crate::project_detect::manifest_languages(dir);
    Ok(Facts {
        root,
        base,
        head,
        changed,
        present,
        tests,
        scan_list,
        registry,
        added,
        hunk_literals,
        areas_text,
        allow_text,
        unreadable,
        tracked,
        moved,
        stack,
        stack_note,
        detected,
    })
}

/// The id of the SPEC whose document `path` is, `<SPECS_DIR>/<id>/spec.md`.
fn spec_id_of(path: &str) -> Option<&str> {
    let id = path
        .strip_prefix(crate::spec_doc::SPECS_DIR)?
        .strip_prefix('/')?
        .strip_suffix("/spec.md")?;
    plain_spec_id(id).then_some(id)
}

/// A SPEC id as a path part: letters, digits, `-` and `_` only, so an id read from a commit message
/// never leaves the SPEC folder.
fn plain_spec_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// The cargo test targets the SPECs of the range name on their `verify:` lines, and how many SPEC
/// texts could not be read. The SPECs of the range are the documents it changes and the ones its
/// non-merge commits name by a `Moai-Spec` trailer; each is read from the tree of the head commit
/// as a regular file (`gate::regular_file_text`), never from the checkout. A bad range, a shallow
/// clone, a missing SPEC or one that cannot be read adds no name and fails nothing.
fn spec_verify_targets(facts: &Facts) -> (BTreeSet<String>, usize) {
    let dir = facts.root.as_path();
    let mut ids: BTreeSet<String> = facts
        .changed
        .iter()
        .filter_map(|p| spec_id_of(p))
        .map(String::from)
        .collect();
    let range = format!("{}..{}", facts.base, facts.head);
    let log = git(
        dir,
        &[
            "log",
            "--no-merges",
            "--format=%(trailers:key=Moai-Spec,valueonly)",
            &range,
        ],
    );
    if let Ok(log) = log {
        ids.extend(
            log.lines()
                .map(str::trim)
                .filter(|l| plain_spec_id(l))
                .map(String::from),
        );
    }
    let run = |args: &[&str]| git(dir, args).ok();
    let (mut names, mut unread) = (BTreeSet::new(), 0);
    for id in &ids {
        let path = format!("{}/{id}/spec.md", crate::spec_doc::SPECS_DIR);
        match crate::gate::regular_file_text(run, &facts.head, &path) {
            // A check of a module of an area crate (`--test card card_cli::x`) is read as the old
            // target `card_cli`, as the scan list is read.
            Some(text) => names.extend(crate::bundle::verify::verify_targets(&fold_area_checks(
                &text,
                &facts.moved,
            ))),
            None => unread += 1,
        }
    }
    (names, unread)
}

/// Add the targets the SPECs of the range name to `sel`: the bare pick and the card pick take them,
/// the lane pick does not. The answer is how many SPEC texts could not be read, `None` when the pick
/// takes no SPEC targets. It only adds: a target the selection holds stays.
pub(crate) fn add_spec_targets(facts: &Facts, pick: Pick, sel: &mut Selection) -> Option<usize> {
    if pick == Pick::Lane {
        return None;
    }
    let (names, unread) = spec_verify_targets(facts);
    sel.add_targets(&names, &facts.tests);
    Some(unread)
}

/// The scan registry's text at the merge base of `base` and `head` and at `head`, as git holds it
/// and only where it is a regular file (`gate::regular_file_text`, the reader the audit floor
/// uses); the merge base is the side `changed` is measured from. A side git cannot read is `None`.
fn read_registry_texts(dir: &Path, base: &str, head: &str, moved: &[String]) -> RegistryTexts {
    let run = |args: &[&str]| git(dir, args).ok();
    let read = |rev: &str| crate::gate::regular_file_text(run, rev, crate::gate::SCAN_REGISTRY);
    let merge_base = run(&["merge-base", base, head]).map(|s| s.trim().to_string());
    let old = merge_base.as_deref().and_then(read);
    let new = read(head);
    let added_targets = match (&old, &new) {
        (Some(old), Some(new)) => {
            added_targets(&fold_area_checks(old, moved), &fold_area_checks(new, moved))
        }
        _ => BTreeSet::new(),
    };
    RegistryTexts {
        old,
        new,
        added_targets,
    }
}

/// The modules of the area crate `area` (`<path>/<module>.rs`, `main.rs` and folders left out) as
/// test files that keep their old target name and name their crate. A module reaches a shared
/// helper (a module its crate's `main.rs` declares that has no file of its own in the folder, as
/// `common` and `ready_receipt` are loaded by `#[path]`) by `use crate::<helper>;` or by a path
/// such as `crate::<helper>::X`; either counts as declaring the helper (the selection of a
/// `tests/common/` change reads `modules`).
fn read_area_modules(path: &Path, area: &str) -> Vec<TestFile> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(path) else {
        return out;
    };
    let files: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
    let stem_of = |f: &std::path::PathBuf| {
        f.file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".rs"))
            .map(String::from)
    };
    let own: BTreeSet<String> = files
        .iter()
        .filter(|f| f.is_file())
        .filter_map(stem_of)
        .collect();
    let helpers: Vec<String> = std::fs::read_to_string(path.join("main.rs"))
        .map(|main| {
            declared_mods(&main)
                .into_iter()
                .filter(|m| !own.contains(m))
                .collect()
        })
        .unwrap_or_default();
    for file in files {
        let Some(name) = file.file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        if !file.is_file() || !name.ends_with(".rs") || name == "main.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut modules = declared_mods(&text);
        for h in &helpers {
            if uses_crate_item(&text, h) && !modules.contains(h) {
                modules.push(h.clone());
            }
        }
        out.push(TestFile {
            name: stem(name).to_string(),
            modules,
            os: os_names(&text),
            helpers: loaded_helpers(path, &format!("tests/{area}"), &text),
            text,
            area: Some(area.to_string()),
            command_paths: BTreeSet::new(),
        });
    }
    out
}

/// Whether `text` names `crate::<item>` as a whole word: `use crate::common;`, `crate::common::X`
/// and `use crate::{common, x}` count; `crate::common_x` does not.
fn uses_crate_item(text: &str, item: &str) -> bool {
    let needle = format!("crate::{item}");
    let mut rest = text;
    while let Some(i) = rest.find(&needle) {
        let after = &rest[i + needle.len()..];
        if !after
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            return true;
        }
        rest = after;
    }
    // A grouped import: `use crate::{a, common};`.
    text.lines().any(|l| {
        l.trim().strip_prefix("use crate::{").is_some_and(|g| {
            g.trim_end_matches(';')
                .trim_end_matches('}')
                .split(',')
                .any(|w| w.trim() == item)
        })
    })
}

/// `text` with every `--test <area> <module>::<rest>` of a moved area read as `--test <module>`:
/// the scan list names the module through its crate, the selection names it by its old target.
/// A word after `--test <name>` that is no module path, and a name that is no moved area, stay.
fn fold_area_checks(text: &str, moved: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("--test ") {
        let (head, tail) = rest.split_at(i + "--test ".len());
        out.push_str(head);
        let word = |s: &str| -> usize {
            s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(s.len())
        };
        let area = &tail[..word(tail)];
        let mut after = &tail[area.len()..];
        let mut modules: Vec<&str> = Vec::new();
        if moved.iter().any(|m| m == area) {
            // Every `<module>::<rest>` word that follows the crate name is one module filter.
            while let Some(mut a) = after.strip_prefix(' ') {
                // Cargo takes one filter before `--`; the others of the command follow it.
                if let Some(past) = a.strip_prefix("-- ") {
                    a = past;
                }
                let module = &a[..word(a)];
                if module.is_empty() || !a[module.len()..].starts_with("::") {
                    break;
                }
                modules.push(module);
                let skip = a
                    .find(|c: char| c.is_whitespace() || "\"',;)".contains(c))
                    .unwrap_or(a.len());
                after = &a[skip..];
            }
        }
        if modules.is_empty() {
            rest = tail;
        } else {
            out.push_str(&modules.join(" --test "));
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// One table's text. A missing file is an absent table (`None`, no note); any other read error
/// (invalid UTF-8, a folder, no permission) is noted in `unreadable` with the table's path, so the
/// table step stops on it instead of reading it as absent.
fn read_table(dir: &Path, rel: &str, unreadable: &mut Vec<(String, String)>) -> Option<String> {
    match std::fs::read_to_string(dir.join(rel)) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            unreadable.push((rel.to_string(), e.to_string()));
            None
        }
    }
}

/// The folder cargo builds into: the caller's `CARGO_TARGET_DIR` (a relative one counts from the
/// repository), else `<root>/target`. The step logs go below the same folder cargo builds into.
fn target_dir(root: &Path) -> std::path::PathBuf {
    match std::env::var_os("CARGO_TARGET_DIR") {
        Some(t) if !t.is_empty() => root.join(t),
        _ => root.join("target"),
    }
}

fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

/// SPEC-20261125-check-affected-exit-code REQ-5, REQ-8: a base that is not an ancestor of the head
/// (the integration branch moved ahead of the lane) is replaced in `facts` by `git merge-base
/// <base> <head>`, and the base that was given is returned. An ancestor base, and a base with no
/// merge base (the later `git diff` refuses that run as before), change nothing and give `None`.
fn fork_point(facts: &mut Facts) -> Option<String> {
    let dir = facts.root.as_path();
    if git(
        dir,
        &["merge-base", "--is-ancestor", &facts.base, &facts.head],
    )
    .is_ok()
    {
        return None;
    }
    let mb = git(dir, &["merge-base", &facts.base, &facts.head])
        .ok()?
        .trim()
        .to_string();
    if mb.is_empty() {
        return None;
    }
    Some(std::mem::replace(&mut facts.base, mb))
}

/// The summary line with ` base_from=<12 hex of the given base>` right before its final
/// ` result=` word; no given base leaves the line as it is (REQ-5, REQ-6).
fn with_base_from(line: String, given: Option<&str>) -> String {
    let Some(given) = given else {
        return line;
    };
    match line.rfind(" result=") {
        Some(at) => format!("{} base_from={}{}", &line[..at], short(given), &line[at..]),
        None => line,
    }
}

/// The step a run stops at: the first failed step's label up to its `:` (REQ-3).
fn first_failed(results: &[(String, i32)]) -> Option<String> {
    results
        .iter()
        .find(|(_, c)| *c != 0)
        .map(|(label, _)| label.split(':').next().unwrap_or(label).to_string())
}

/// REQ-7: when the range's base is a strict ancestor of the merge base of its head and
/// `integration_ref`, the range re-tests the integration branch's own changes. The note names that
/// merge base and how many changed paths the range has beyond the merge base's own range. It warns
/// and refuses nothing (D-4); a ref that cannot be read gives no note.
fn range_note(facts: &Facts, integration_ref: Option<&str>) -> serde_json::Value {
    let note = || -> Result<Option<serde_json::Value>> {
        let Some(integ) = integration_ref else {
            return Ok(None);
        };
        let dir = facts.root.as_path();
        let integ = commit(dir, integ)?;
        let mb = git(dir, &["merge-base", &facts.head, &integ])?
            .trim()
            .to_string();
        if mb == facts.base || git(dir, &["merge-base", "--is-ancestor", &facts.base, &mb]).is_err()
        {
            return Ok(None);
        }
        let own: BTreeSet<String> = git(
            dir,
            &[
                "diff",
                "--name-only",
                "--no-renames",
                "-z",
                &format!("{mb}...{}", facts.head),
            ],
        )?
        .split('\0')
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
        let extra = facts.changed.iter().filter(|p| !own.contains(*p)).count();
        Ok(Some(serde_json::json!({
            "merge_base": mb,
            "integration_ref": integration_ref,
            "extra_changed": extra,
        })))
    };
    note().ok().flatten().unwrap_or(serde_json::Value::Null)
}

/// `check affected <range> --list`: the selection and the steps, nothing run or written.
pub fn list(
    dir: &Path,
    range: &str,
    pick: Pick,
    integration_ref: Option<&str>,
) -> Result<serde_json::Value> {
    let mut facts = read_facts(dir, range)?;
    command_rules_readable(&facts)?;
    fork_point(&mut facts);
    let names = crate_names(&facts.root);
    let mut chosen = choose_with_registry(
        lib_of(&names),
        pick,
        &facts.changed,
        &facts.tests,
        &facts.hunk_literals,
        facts.scan_list.as_deref(),
        facts.areas_text.as_deref(),
        facts.registry.as_ref(),
        host_os(),
    );
    let pick = chosen.pick;
    // The targets the range's SPECs name on their `verify:` lines (the bare and the card pick).
    let spec_unread = add_spec_targets(&facts, pick, &mut chosen.selection);
    let sel = chosen.selection.clone();
    // The runner is probed only for a stack with cargo (REQ-9): a plan without it has no cargo
    // test step, so probing would start cargo for nothing and the runner of such a run is none.
    let runner = if facts.stack.has_cargo() {
        runner_in(&facts.root)
    } else {
        Runner::CargoTest
    };
    // `--list` reads nothing from the slot folder, so it names no cap.
    let planned = plan(
        &in_process_steps(&facts).0,
        plan_steps(
            &facts,
            &sel,
            &format!("{}...{}", facts.base, facts.head),
            runner,
            None,
            chosen.card.is_some(),
        ),
    );
    let rust = facts.stack.has_cargo();
    let mut answer = serde_json::json!({
        "action": "affected",
        "mode": "list",
        "selection": pick.word(),
        "range_note": range_note(&facts, integration_ref),
        "base": facts.base,
        "head": facts.head,
        "changed": facts.changed.len(),
        "host_os": host_os(),
        "stack": stack_word(&facts.stack),
        "detected": facts.detected.clone(),
        "runner": rust.then(|| runner.word()),
        "scans": sel.scans.word(),
        "rust_targets": sel.rust,
        "steps": planned.iter().map(|s| {
            let mut words = vec![s.program.clone()];
            words.extend(s.args.iter().cloned());
            serde_json::json!({"label": s.label, "heavy": s.heavy, "command": words})
        }).collect::<Vec<_>>(),
        "summary_prefix": format!(
            "check-affected base={} head={} targets={} scans={}",
            short(&facts.base), short(&facts.head), sel.rust.len(), sel.scans.word()
        ),
        // How many SPEC texts of the range could not be read; null for a pick that reads none.
        "spec_targets_unread": spec_unread,
        "writes": false,
    });
    if planned.iter().any(|s| s.label == "fmt") {
        answer["format_command"] = serde_json::json!(format_command(&facts.present));
    }
    card_fields(&chosen, &mut answer);
    // The merged-tree stage of a card set run, planned from reads only.
    if chosen.card.is_some() {
        answer["merged"] = merged::plan(&facts.root, &facts.head, integration_ref);
    }
    if let Err(why) = &names {
        if rust {
            answer["names_unreadable"] = serde_json::json!(why);
        }
    }
    if let Stack::Undeclared(_) = &facts.stack {
        answer["not_run"] = not_run_note(&facts.stack, &facts.detected);
    }
    Ok(answer)
}

/// What a run measured, in whole seconds rounded down (SPEC-20261129-landing-check-times). It is
/// no part of the answer, the summary or a step log.
#[derive(Debug, Default, Clone, Copy)]
pub struct Times {
    /// From asking for the heavy slot until holding it; `None` when inherited or never held.
    pub slot_wait_sec: Option<u64>,
    /// Wall time of the `test` step, its build included; `None` when it did not run.
    pub test_step_sec: Option<u64>,
}

/// How a run holds the one heavy slot of its cargo steps.
pub struct RunOptions {
    pub slot_dir: Option<std::path::PathBuf>,
    /// The caller's `--max`; `None` takes the machine's value (`limits.json`).
    pub max: Option<u32>,
    /// The caller's `--min-free-gb`; `None` takes the machine's floor (`limits.json`, else 50).
    pub min_free_gb: Option<u32>,
    /// Where each step's log goes (default: `<dir>/target/check-affected-<head12>`).
    pub out: Option<std::path::PathBuf>,
    /// The full set (the bare command) or the precise lane set (`--lane`).
    pub pick: Pick,
    /// The integration branch the range note compares the base with; none gives no note.
    pub integration_ref: Option<String>,
    /// The full set with no earlier run read (`--full`, and the wide check of `card land-batch`):
    /// SPEC-20261125-check-affected-rerun REQ-11. The test step still retries and records FLAKY.
    pub full: bool,
}

/// What [`refresh_changed`] did: how many files got a new time and which paths it left alone.
#[derive(Debug, Default, PartialEq, Eq)]
struct Refresh {
    touched: usize,
    skipped: Vec<String>,
}

/// SPEC-20261124-check-affected-touch REQ-1, REQ-2: set the modification time of each of `paths`
/// (relative to `root`) to now, so cargo sees a file that was restored with its old time (`cp -p`)
/// as newer than the last build. Only a regular file whose real path lies inside `root` is
/// touched: a link, a folder, a path that runs through a linked folder and a file whose time
/// cannot be set are named in `skipped`. The bytes, the mode and the git state stay as they are.
fn refresh_changed(root: &Path, paths: &[String]) -> Refresh {
    let now = std::time::SystemTime::now();
    let inside = std::fs::canonicalize(root).ok();
    let mut out = Refresh::default();
    for p in paths {
        let full = root.join(p);
        let plain = std::fs::symlink_metadata(&full).is_ok_and(|m| m.is_file());
        let within = match (&inside, std::fs::canonicalize(&full)) {
            (Some(root), Ok(real)) => real.starts_with(root),
            _ => false,
        };
        let done = plain
            && within
            && std::fs::File::open(&full)
                .and_then(|f| f.set_modified(now))
                .is_ok();
        if done {
            out.touched += 1;
        } else {
            out.skipped.push(p.clone());
        }
    }
    out
}

/// The exit status of a finished process: its code, or 128 + the signal.
fn exit_of(status: std::process::ExitStatus) -> i32 {
    if let Some(c) = status.code() {
        return c;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return 128 + sig;
        }
    }
    1
}

/// The variables that number a build (SPEC-20261125-install-build-number): a local build's
/// number and a CI build's number. A check build carries neither.
pub const BUILD_NUMBER_VARS: [&str; 2] = [crate::local_build::ENV, crate::local_build::CI_ENV];

/// Takes both build-number variables out of a child's environment, whoever set them: a build that
/// only checks a change is an unnumbered build, and the number of an install build comes from
/// `moai build-number next`.
fn unnumbered(cmd: &mut Command) {
    for var in BUILD_NUMBER_VARS {
        cmd.env_remove(var);
    }
}

/// Takes the session id variables out of a child's environment (SPEC-20261217-check-tool-rules
/// REQ-3): the same list `session_current` reads. A child of a check run must not inherit the
/// host session's id — the id names the session that started the check, and no check step or
/// probe reads session state, so the child starts clean the way `moai card ci-check` and
/// `moai card submit` already start their own `check affected` children.
fn sessionless(cmd: &mut Command) {
    for var in crate::session_current::SOURCES {
        cmd.env_remove(var);
    }
}

/// SPEC-20261125-install-build-number AC-4: a check build is unnumbered, so no step of a check
/// run carries `MOAI_LOCAL_BUILD` or `MOAI_BUILD_NUMBER`, whether the step or the run's extra
/// environment sets them; every other variable still reaches the step. The test sits here and not
/// in `mod tests` so that the SPEC's filter `check_affected::unnumbered_check_environment`
/// selects it (a filter that selects no test would pass with zero tests run).
#[cfg(test)]
#[test]
fn unnumbered_check_environment() {
    assert_eq!(BUILD_NUMBER_VARS, ["MOAI_LOCAL_BUILD", "MOAI_BUILD_NUMBER"]);
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("env.log");
    let mut s = step(
        "env",
        "sh",
        &[
            "-c",
            "echo \"[${MOAI_LOCAL_BUILD-unset}][${MOAI_BUILD_NUMBER-unset}][${MOAI_TEST_KEEP-unset}]\"",
        ],
        false,
    );
    s.env = vec![
        ("MOAI_LOCAL_BUILD".to_string(), "5".to_string()),
        ("MOAI_BUILD_NUMBER".to_string(), "7".to_string()),
        ("MOAI_TEST_KEEP".to_string(), "1".to_string()),
    ];
    let extra = [("MOAI_LOCAL_BUILD", std::ffi::OsString::from("9"))];
    assert_eq!(run_step(dir.path(), &s, &log, &extra), 0);
    assert_eq!(
        std::fs::read_to_string(&log).unwrap().trim(),
        "[unset][unset][1]"
    );
}

/// SPEC-20261217-check-tool-rules REQ-3, REQ-4: no step of a check run carries the session id
/// variables of `session_current::SOURCES`, whether the step or the run's extra environment sets
/// them; a variable the parent does not hold changes nothing, so a step child answers the same
/// as before. Like `unnumbered_check_environment`, the test sits here and not in `mod tests` so
/// that the SPEC's filter `check_affected::session_id_check_environment` selects it (a filter
/// that selects no test would pass with zero tests run).
#[cfg(test)]
#[test]
fn session_id_check_environment() {
    assert_eq!(
        crate::session_current::SOURCES,
        ["CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID"]
    );
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("env.log");
    let mut s = step(
        "env",
        "sh",
        &[
            "-c",
            "echo \"[${CLAUDE_CODE_SESSION_ID-unset}][${CODEX_THREAD_ID-unset}][${MOAI_TEST_KEEP-unset}]\"",
        ],
        false,
    );
    s.env = vec![
        (
            "CLAUDE_CODE_SESSION_ID".to_string(),
            "from-step".to_string(),
        ),
        ("CODEX_THREAD_ID".to_string(), "from-step".to_string()),
        ("MOAI_TEST_KEEP".to_string(), "1".to_string()),
    ];
    let extra = [(
        "CLAUDE_CODE_SESSION_ID",
        std::ffi::OsString::from("from-run"),
    )];
    assert_eq!(run_step(dir.path(), &s, &log, &extra), 0);
    assert_eq!(
        std::fs::read_to_string(&log).unwrap().trim(),
        "[unset][unset][1]"
    );
}

/// Every step child carries `PYTHONDONTWRITEBYTECODE=1`: a scan check may be a Python command,
/// and a Python that writes bytecode caches under HOME must not leave them in the environment
/// the run gives it (a scan child polluted a HOME that way). Non-Python programs ignore the
/// variable, and a shell wrapping a Python child inherits it.
#[cfg(test)]
#[test]
fn every_step_child_gets_pythondontwritebytecode() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("pyc.log");
    let s = step(
        "scan",
        "sh",
        &["-c", "echo \"[${PYTHONDONTWRITEBYTECODE-unset}]\""],
        false,
    );
    assert_eq!(run_step(dir.path(), &s, &log, &[]), 0);
    assert_eq!(std::fs::read_to_string(&log).unwrap().trim(), "[1]");
}

/// Run one step in `dir` with `extra` added to its environment; its output goes to `log`. A
/// program that cannot start is 127.
fn run_step(dir: &Path, s: &Step, log: &Path, extra: &[(&str, std::ffi::OsString)]) -> i32 {
    let Ok(file) = std::fs::File::create(log) else {
        return 127;
    };
    run_step_into(dir, s, file, extra)
}

/// Whether the `fmt` step runs `rustfmt` over batches of files instead of one `cargo fmt`: only
/// on Windows, where `cargo fmt --all -- --check` hands every module path to one rustfmt and the
/// command line passes the 32,767-character limit (os error 206, C-1012 run 48915481153).
fn fmt_in_batches() -> bool {
    cfg!(windows)
}

/// The most files one rustfmt batch holds.
const FMT_BATCH_FILES: usize = 40;

/// The most characters of path text one rustfmt batch holds, well under the Windows limit once
/// the program, its flags and the separators are added.
const FMT_BATCH_CHARS: usize = 16_000;

/// The tracked Rust files the batched `fmt` step checks: what `cargo fmt --all` reaches, without
/// `src/ops/` (the `ops_rustfmt` step owns those, `build.rs` reaches them through `#[path]`) and
/// `experiments/` (not a crate member). The same set as `tools/local_check.sh`.
fn fmt_files(tracked: &[String]) -> Vec<String> {
    tracked
        .iter()
        .filter(|p| {
            p.ends_with(".rs") && !p.starts_with("src/ops/") && !p.starts_with("experiments/")
        })
        .cloned()
        .collect()
}

/// Splits `files` into rustfmt batches in order: a batch ends when it holds
/// [`FMT_BATCH_FILES`] files or adding the next path (with its separator and quotes) would pass
/// [`FMT_BATCH_CHARS`]. A path longer than the budget gets a batch of its own, and every file is
/// in exactly one batch.
fn fmt_batches(files: &[String]) -> Vec<Vec<String>> {
    let mut batches: Vec<Vec<String>> = Vec::new();
    let mut chars = 0;
    for file in files {
        let cost = file.len() + 3;
        let fits = batches
            .last()
            .is_some_and(|b| b.len() < FMT_BATCH_FILES && chars + cost <= FMT_BATCH_CHARS);
        if fits {
            chars += cost;
            if let Some(batch) = batches.last_mut() {
                batch.push(file.clone());
            }
        } else {
            chars = cost;
            batches.push(vec![file.clone()]);
        }
    }
    batches
}

/// Runs the `fmt` step as `rustfmt --check --edition 2021` over the batches of [`fmt_batches`]
/// (the edition of `Cargo.toml`, as `tools/local_check.sh` runs it). Every batch runs, so the log
/// holds every difference; the exit is the first non-zero one. The step's output goes to `log`.
fn run_fmt_batched(dir: &Path, log: &Path) -> i32 {
    use std::io::Write as _;
    let Ok(mut file) = std::fs::File::create(log) else {
        return 127;
    };
    let tracked = match git(dir, &["ls-files", "-z", "--", "*.rs"]) {
        Ok(out) => out
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>(),
        Err(why) => {
            let _ = writeln!(file, "not run: the tracked files cannot be listed: {why}");
            return 127;
        }
    };
    // A tracked file the checkout deleted has nothing to check.
    let files: Vec<String> = fmt_files(&tracked)
        .into_iter()
        .filter(|p| dir.join(p).is_file())
        .collect();
    let batches = fmt_batches(&files);
    let _ = writeln!(
        file,
        "rustfmt --check --edition 2021 in {} batches over {} files (the Windows command-line limit)",
        batches.len(),
        files.len()
    );
    let mut code = 0;
    for batch in &batches {
        let (Ok(out), Ok(err)) = (file.try_clone(), file.try_clone()) else {
            return 127;
        };
        let mut cmd = Command::new(crate::program::resolve("rustfmt"));
        cmd.args(["--check", "--edition", "2021"])
            .args(batch)
            .current_dir(dir)
            .stdin(std::process::Stdio::null())
            .stdout(out)
            .stderr(err);
        unnumbered(&mut cmd);
        sessionless(&mut cmd);
        let one = match cmd.status() {
            Ok(status) => exit_of(status),
            Err(_) => 127,
        };
        if code == 0 {
            code = one;
        }
    }
    code
}

/// Which bash the `bash_n` step runs.
#[derive(Debug, PartialEq, Eq)]
enum Bash {
    /// The `bash` of the `PATH`, as it was.
    AsIs,
    /// A Git for Windows bash, this path.
    Found(PathBuf),
    /// No bash that runs scripts, for this reason: the step is `not_run`.
    NotRun(String),
}

/// The bash for `bash -n` on a host. On Windows the `bash` of the `PATH` is often
/// `C:\Windows\System32\bash.exe`, the WSL launcher, which fails without an installed
/// distribution; Git for Windows' bash is looked up beside git (`git --exec-path` is
/// `<root>/mingw64/libexec/git-core`) and in the program folders `roots`, and the WSL launcher is
/// never taken. `exists` tells whether a file is there.
fn choose_bash(
    windows: bool,
    exec_path: Option<&str>,
    roots: &[String],
    exists: impl Fn(&Path) -> bool,
) -> Bash {
    if !windows {
        return Bash::AsIs;
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(git_root) = exec_path.and_then(|p| Path::new(p).ancestors().nth(3)) {
        for sub in ["bin/bash.exe", "usr/bin/bash.exe"] {
            candidates.push(git_root.join(sub));
        }
    }
    for root in roots.iter().filter(|r| !r.is_empty()) {
        for sub in ["Git/bin/bash.exe", "Git/usr/bin/bash.exe"] {
            candidates.push(Path::new(root).join(sub));
        }
    }
    let launcher = |p: &Path| {
        p.to_string_lossy()
            .to_ascii_lowercase()
            .replace('\\', "/")
            .contains("/windows/system32/")
    };
    match candidates.into_iter().find(|p| !launcher(p) && exists(p)) {
        Some(found) => Bash::Found(found),
        None => Bash::NotRun(
            "not run: Git for Windows' bash is not found (looked beside `git --exec-path` and in the program folders); `bash` of the PATH may be the WSL launcher, which `bash -n` cannot use".to_string(),
        ),
    }
}

/// [`choose_bash`] with this host's answers: `git --exec-path` of `dir`, the program folders of
/// the environment and the file system.
fn choose_bash_here(dir: &Path) -> Bash {
    if !cfg!(windows) {
        return Bash::AsIs;
    }
    let exec_path = git(dir, &["--exec-path"]).ok();
    let roots: Vec<String> = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .collect();
    choose_bash(
        true,
        exec_path.as_deref().map(str::trim),
        &roots,
        Path::is_file,
    )
}

/// The nextest profiles of the test groups (SPEC-20261206-test-split REQ-1, REQ-3), run in this
/// order. `.config/nextest.toml` defines each profile's filterset and the time limit of `slow`.
pub const TEST_GROUPS: [&str; 3] = ["scan", "fast", "slow"];

/// The test binaries of the scan group (REQ-3): the repository-wide scan and table tests. The
/// profile `scan` of `.config/nextest.toml` names the same binaries (a test pins both lists);
/// the group runs whole whatever the selection (D-5).
pub const SCAN_BINARIES: &[&str] = &[
    "ac_command_lint",
    "cargo_env_developer_dir",
    "orca_optional_3005",
    "repo_scans_table",
    "source_manifest_facts",
    "spec_cli",
    "state_folder_literal_scan",
    "test_area_layout",
    "test_identity_list_2878",
    "windows_unix_gate_scan",
];

/// One group of the test step: its name and the whole `cargo` argument list that runs it.
pub type TestGroup = (&'static str, Vec<String>);

/// Splits a nextest `test` step into the scan, fast and slow runs (SPEC-20261206-test-split
/// REQ-1). The scan run names its binaries itself, so a narrowed selection never narrows it
/// (D-5); the fast and slow runs keep the step's own selection and only add their profile, whose
/// default filter intersects it. A tree without the three profiles in `.config/nextest.toml`, a
/// `cargo test` step, or a step that is not the selection shape gives no groups: the step runs
/// as one command, as before.
pub fn test_groups(dir: &Path, args: &[String]) -> Vec<TestGroup> {
    if args.first().map(String::as_str) != Some("nextest")
        || args.get(1).map(String::as_str) != Some("run")
    {
        return Vec::new();
    }
    let Some(at) = args.iter().position(|a| a == "--no-fail-fast") else {
        return Vec::new();
    };
    let profiles = std::fs::read_to_string(dir.join(".config").join("nextest.toml"))
        .map(|text| {
            TEST_GROUPS
                .iter()
                .all(|g| text.contains(&format!("[profile.{g}]")))
        })
        .unwrap_or(false);
    if !profiles {
        return Vec::new();
    }
    let (prefix, selection) = args.split_at(at);
    let with_profile = |group: &str, rest: &[String]| -> Vec<String> {
        let mut out = prefix.to_vec();
        out.extend(["--no-fail-fast".to_string(), "--no-tests=pass".to_string()]);
        out.extend(["--profile".to_string(), group.to_string()]);
        out.extend(rest.iter().cloned());
        out
    };
    let scan_targets: Vec<String> = SCAN_BINARIES
        .iter()
        .filter(|b| {
            dir.join("tests").join(format!("{b}.rs")).is_file()
                || dir.join("tests").join(b).join("main.rs").is_file()
        })
        .flat_map(|b| ["--test".to_string(), b.to_string()])
        .collect();
    // The selection without its own leading `--no-fail-fast` (the groups add it).
    let tail = &selection[1..];
    vec![
        ("scan", with_profile("scan", &scan_targets)),
        ("fast", with_profile("fast", tail)),
        ("slow", with_profile("slow", tail)),
    ]
}

/// What the groups of one test step did (SPEC-20261206-test-split REQ-2, REQ-12).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GroupReport {
    /// Whole seconds of each group that ran, in order.
    pub seconds: Vec<(&'static str, u64)>,
    /// The group that failed, when one did; the groups after it did not start.
    pub failed: Option<&'static str>,
    /// The groups that did not start.
    pub not_run: Vec<&'static str>,
}

impl GroupReport {
    /// The summary words of the report: `scan_s=<n>s`, `fast_s=<n>s`, `slow_s=<n>s` for the groups
    /// that ran, then, for a failed group, `stopped_at=test_<group>` and
    /// `test_not_run=<groups joined by +>`. The seconds carry an `s` so that no value is all digits:
    /// `ready_receipt::full_run_base` reads every all-digit word that is not a known count as a
    /// step's exit code and refuses a receipt with a non-zero one, which would turn the receipt
    /// reuse of a landing batch off.
    pub fn words(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .seconds
            .iter()
            .map(|(group, secs)| format!("{group}_s={secs}s"))
            .collect();
        if let Some(group) = self.failed {
            // A first-batch group is told as its profile (`first_fast` as `fast`): the readers of
            // an earlier summary know only the names of `TEST_GROUPS`.
            out.push(format!("stopped_at=test_{}", summary_group(group)));
            let not_run: Vec<&str> = TEST_GROUPS
                .iter()
                .copied()
                .filter(|g| self.not_run.iter().any(|n| summary_group(n) == *g))
                .collect();
            if !not_run.is_empty() {
                out.push(format!("test_not_run={}", not_run.join("+")));
            }
        }
        out
    }
}

/// One `timeout=<test name>` word for each test that a nextest `TIMEOUT` line of the log names
/// (SPEC-20261206-test-split REQ-5), once each, in the order of the log. A log without such a
/// line gives none.
pub fn timeout_words(log: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for line in log.lines() {
        let line = line.trim_start();
        let Some(rest) = line.strip_prefix("TIMEOUT [") else {
            continue;
        };
        // `TIMEOUT [   2.003s] (1/1) <binary id> <test name>`: the name is the last word.
        let Some(after) = rest.split_once("] ").map(|(_, r)| r) else {
            continue;
        };
        let words: Vec<&str> = after.split_whitespace().collect();
        let name = match words.as_slice() {
            [] => continue,
            [.., last] => *last,
        };
        if !seen.iter().any(|s| s == name) {
            seen.push(name.to_string());
        }
    }
    seen.into_iter().map(|n| format!("timeout={n}")).collect()
}

/// The groups of `narrowed` with each group of `unrun` replaced by the same group of `plain`: a
/// group an earlier run never started runs on the selection a plain run of the range uses, while
/// every other group keeps its narrowed arguments (SPEC-20261208-rerun-runs-unrun-groups REQ-1,
/// REQ-3). A step without groups stays without.
pub fn with_plain_groups(
    narrowed: Vec<TestGroup>,
    plain: &[TestGroup],
    unrun: &[&str],
) -> Vec<TestGroup> {
    narrowed
        .into_iter()
        .map(
            |(name, args)| match plain.iter().find(|(p, _)| *p == name) {
                Some((_, plain_args)) if unrun.contains(&name) => (name, plain_args.clone()),
                _ => (name, args),
            },
        )
        .collect()
}

/// The two groups of the first batch (C-946): the tests most likely to fail run right after `scan`,
/// one nextest run for each profile (`fast`, `slow`), before the rest of the profile. Their
/// summary words carry the name of the profile they belong to ([`summary_group`]), so the readers
/// of an earlier summary (`test_not_run=`) know only the three names of [`TEST_GROUPS`].
pub const FIRST_GROUPS: [&str; 2] = ["first_fast", "first_slow"];

/// The group name a `stopped_at=` or `test_not_run=` word uses: a first-batch group is told as the
/// profile it belongs to.
fn summary_group(name: &str) -> &str {
    match name {
        "first_fast" => "fast",
        "first_slow" => "slow",
        other => other,
    }
}

/// `args` with the filterset `extra` joined to the filtersets they already carry: `(<old>) &
/// (<extra>)`, or `(<old>) & not (<extra>)` with `negate`. Without a filterset of its own the
/// arguments get exactly `(<extra>)` or `not (<extra>)`. The profile's own default filter
/// intersects the result, as it did the old one. The new `-E` stands where the first old one did,
/// else before a `--`, else last.
fn args_with_filter(args: &[String], extra: &str, negate: bool) -> Vec<String> {
    let (mut rest, mut filters) = (Vec::new(), Vec::new());
    let mut at = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-E" && i + 1 < args.len() {
            at.get_or_insert(rest.len());
            filters.push(args[i + 1].clone());
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    let wanted = if negate {
        format!("not ({extra})")
    } else {
        format!("({extra})")
    };
    let filter = if filters.is_empty() {
        wanted
    } else {
        let old: Vec<String> = filters.iter().map(|f| format!("({f})")).collect();
        format!("({}) & {wanted}", old.join(" | "))
    };
    let at = at.unwrap_or_else(|| rest.iter().position(|a| a == "--").unwrap_or(rest.len()));
    rest.splice(at..at, ["-E".to_string(), filter]);
    rest
}

/// The groups of a plain test step with the first batch put in (C-946): `scan`, then the tests of
/// the filterset `first` of `fast` and of `slow`, then what is left of `fast` and of `slow`. Each
/// profile's two groups are the profile's old group cut in two by `first`, so the tests that run
/// are the ones that ran before and no test runs twice; only the order changes. Groups that are not
/// exactly scan, fast and slow stay as they are.
pub fn with_first_groups(groups: Vec<TestGroup>, first: &str) -> Vec<TestGroup> {
    if groups.iter().map(|(n, _)| *n).ne(TEST_GROUPS) {
        return groups;
    }
    let (mut head, mut rest) = (Vec::new(), Vec::new());
    for (name, args) in groups {
        match name {
            "fast" | "slow" => {
                let batch = if name == "fast" {
                    FIRST_GROUPS[0]
                } else {
                    FIRST_GROUPS[1]
                };
                head.push((batch, args_with_filter(&args, first, false)));
                rest.push((name, args_with_filter(&args, first, true)));
            }
            _ => head.push((name, args)),
        }
    }
    head.extend(rest);
    head
}

/// A name that is safe to put in a filterset as text: letters, digits and `_`, `:`, plus `-` and
/// `/` where a binary id has them.
fn filter_safe(text: &str, binary: bool) -> bool {
    !text.is_empty()
        && text.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | ':')
                || (binary && matches!(c, '-' | '/'))
        })
}

/// The parts of the first batch's filterset, in the order they are read: the tests an earlier run
/// failed (`binary id`, `test name`), then the tests of the test files the range
/// changed (a target of its own, or a module of an area crate). A name or path that is not plain text adds nothing, and no part is repeated.
/// With no part, the run has no first batch.
pub fn first_parts(
    failed: &[(String, String)],
    changed: &[String],
    tests: &[TestFile],
) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut add = |part: String| {
        if !parts.contains(&part) {
            parts.push(part);
        }
    };
    for (binary, name) in failed {
        if filter_safe(binary, true) && filter_safe(name, false) {
            add(format!("(binary_id(={binary}) & test(={name}))"));
        }
    }
    for path in changed {
        let Some(rest) = path
            .strip_prefix("tests/")
            .and_then(|r| r.strip_suffix(".rs"))
        else {
            continue;
        };
        match rest.split_once('/') {
            None if filter_safe(rest, false) => add(format!("binary(={rest})")),
            Some((area, "main")) if filter_safe(area, false) => add(format!("binary(={area})")),
            Some((area, module))
                if filter_safe(area, false)
                    && tests
                        .iter()
                        .any(|t| t.name == module && t.area.as_deref() == Some(area)) =>
            {
                add(format!("(binary(={area}) & test(/^{module}::/))"));
            }
            _ => {}
        }
    }
    parts
}

/// At most this many of the newest check folders are read for the tests they failed.
const FIRST_FOLDERS: usize = 4;

/// The most flaky ledger names that join the first batch.
const FIRST_LEDGER: usize = 20;

/// The tests the newest `check-affected-*` folders of the worktree beside `out` (and `out` itself)
/// whose summary ends in `result=FAIL` say failed, from their test step logs, as (binary id, test
/// name). Folders moved aside by a narrowed rerun (`.run-<n>`) count too: they hold the failure.
fn failed_before(out: &Path) -> Vec<(String, String)> {
    let mut folders = vec![out.to_path_buf()];
    if let Some(Ok(entries)) = out.parent().map(std::fs::read_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("check-affected-") && e.path() != out {
                folders.push(e.path());
            }
        }
    }
    let mut dated: Vec<(std::time::SystemTime, std::path::PathBuf, String)> = folders
        .into_iter()
        .filter_map(|f| {
            let summary = f.join("summary.txt");
            let at = std::fs::metadata(&summary).ok()?.modified().ok()?;
            let text = std::fs::read_to_string(&summary).ok()?;
            Some((at, f, text))
        })
        .collect();
    dated.sort_by(|a, b| b.0.cmp(&a.0));
    let mut names: std::collections::BTreeSet<crate::check_flaky::TestName> = Default::default();
    for (_, folder, text) in dated.into_iter().take(FIRST_FOLDERS) {
        if !text.trim_end().ends_with("result=FAIL") {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        let mut logs: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with("-test.log"))
            .collect();
        logs.sort();
        let Some(log) = logs.pop() else { continue };
        let log_text = std::fs::read_to_string(log).unwrap_or_default();
        names.extend(crate::check_flaky::read_log(&log_text).0);
    }
    names.into_iter().map(|t| (t.binary, t.name)).collect()
}

/// The names of the flaky ledger of the project at `root`, the most often seen first, at most
/// [`FIRST_LEDGER`] of them, as (binary id, test name). A ledger that cannot be read gives none.
fn flaky_names(root: &Path) -> Vec<(String, String)> {
    let Ok(report) = crate::check_flaky::report(root) else {
        return Vec::new();
    };
    report["flaky"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["name"].as_str())
        .filter_map(|name| name.split_once(' '))
        .map(|(binary, test)| (binary.to_string(), test.to_string()))
        .take(FIRST_LEDGER)
        .collect()
}

/// The filterset of the first batch (C-946), read before the run writes anything: the tests the
/// earlier failed check folders of the worktree beside `out` name, the tests of the flaky ledger of
/// the project at `root`, and the tests of the files `changed` and the test files `tests` hold.
/// It reads the check folders and the ledger only and writes nothing. `None` when nothing is
/// first.
pub fn first_filter_in(
    out: &Path,
    root: &Path,
    changed: &[String],
    tests: &[TestFile],
) -> Option<String> {
    let mut failed = failed_before(out);
    for name in flaky_names(root) {
        if !failed.contains(&name) {
            failed.push(name);
        }
    }
    let mut parts = first_parts(&failed, changed, tests);
    // The argument list stays far below the command-line limit of a host.
    parts.truncate(120);
    (!parts.is_empty()).then(|| parts.join(" | "))
}

/// The tests a nextest `Summary` line of the log says it ran (`Summary [ 1.2s] 75 tests run: ..`).
fn tests_run(line: &str) -> Option<u64> {
    let after = line.trim_start().strip_prefix("Summary [")?;
    let (_, after) = after.split_once("] ")?;
    let (count, tail) = after.split_once(' ')?;
    tail.starts_with("test").then(|| count.parse().ok())?
}

/// The one summary word of the first batch: `first=<tests run>tests:<pass|fail>`, from the log of
/// the groups and their report. `None` when no first-batch group ran. The count is read from the
/// `Summary` lines of the first groups' sections; the word never is all digits, which the receipt
/// reader would take for a step's exit code.
pub fn first_batch_word(log: &str, report: &GroupReport) -> Option<String> {
    if !report.seconds.iter().any(|(n, _)| FIRST_GROUPS.contains(n)) {
        return None;
    }
    let (mut tests, mut inside) = (0u64, false);
    for line in log.lines() {
        if let Some(rest) = line.strip_prefix("== group ") {
            inside = FIRST_GROUPS.contains(&rest.split(':').next().unwrap_or(""));
        } else if inside {
            tests += tests_run(line).unwrap_or(0);
        }
    }
    let failed = report.failed.is_some_and(|g| FIRST_GROUPS.contains(&g));
    let result = if failed { "fail" } else { "pass" };
    Some(format!("first={tests}tests:{result}"))
}

/// The summary word `rerun_unrun=<groups joined by +>` for the groups of `unrun` that `report`
/// shows were started (a group that failed was started), in test-group order; `None` when none
/// was (REQ-4).
pub fn rerun_unrun_word(report: &GroupReport, unrun: &[&str]) -> Option<String> {
    let ran: Vec<&str> = TEST_GROUPS
        .iter()
        .copied()
        .filter(|g| unrun.contains(g) && report.seconds.iter().any(|(n, _)| n == g))
        .collect();
    (!ran.is_empty()).then(|| format!("rerun_unrun={}", ran.join("+")))
}

/// Runs the groups of a test step one after the other into one log: the first group that fails
/// ends the step with its exit code and the later groups do not start (REQ-2). Each group's
/// output follows a `== group <name>` line.
pub fn run_test_groups(
    dir: &Path,
    s: &Step,
    groups: &[TestGroup],
    log: &Path,
    extra: &[(&str, std::ffi::OsString)],
) -> (i32, GroupReport) {
    use std::io::Write as _;
    let mut report = GroupReport::default();
    let Ok(file) = std::fs::File::create(log) else {
        return (127, report);
    };
    let mut code = 0;
    for (i, (name, args)) in groups.iter().enumerate() {
        let Ok(mut head) = file.try_clone() else {
            return (127, report);
        };
        let _ = writeln!(head, "== group {name}: {} {}", s.program, args.join(" "));
        let Ok(out) = file.try_clone() else {
            return (127, report);
        };
        let group_step = Step {
            args: args.clone(),
            ..s.clone()
        };
        let started = std::time::Instant::now();
        code = run_step_into(dir, &group_step, out, extra);
        report.seconds.push((name, started.elapsed().as_secs()));
        if code != 0 {
            report.failed = Some(name);
            report.not_run = groups[i + 1..].iter().map(|(n, _)| *n).collect();
            break;
        }
    }
    (code, report)
}

fn run_step_into(
    dir: &Path,
    s: &Step,
    file: std::fs::File,
    extra: &[(&str, std::ffi::OsString)],
) -> i32 {
    let Ok(err) = file.try_clone() else {
        return 127;
    };
    let mut cmd = Command::new(&s.program);
    if s.program == "git" {
        crate::identity::scrub_git_env(&mut cmd);
    }
    cmd.args(&s.args)
        .current_dir(dir)
        .envs(s.env.iter().map(|(k, v)| (k, v)))
        .envs(extra.iter().map(|(k, v)| (k, v)))
        // A scan check may be a Python command, and a Python that writes bytecode caches
        // must not leave them under HOME; every other program ignores the variable.
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(std::process::Stdio::null())
        .stdout(file)
        .stderr(err);
    unnumbered(&mut cmd);
    sessionless(&mut cmd);
    match cmd.status() {
        Ok(status) => exit_of(status),
        Err(_) => 127,
    }
}

/// The jobs value to add to the heavy steps' environment: `None` when the caller set
/// `CARGO_BUILD_JOBS` (theirs passes through unchanged). The number comes from
/// `heavy_slot::parallelism`.
fn build_jobs(slots: usize) -> Option<std::ffi::OsString> {
    if std::env::var_os("CARGO_BUILD_JOBS").is_some() {
        return None;
    }
    Some(
        crate::heavy_slot::parallelism_here(slots)
            .build_jobs
            .to_string()
            .into(),
    )
}

/// The value the caller already set for the test step's thread knob, if any: nextest's
/// `NEXTEST_TEST_THREADS` or libtest's `RUST_TEST_THREADS`, `get` being the environment lookup.
/// A set knob is kept as it is and no cap is injected over it (REQ-1).
fn caller_threads(
    runner: Runner,
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<String> {
    let key = match runner {
        Runner::Nextest => "NEXTEST_TEST_THREADS",
        Runner::CargoTest => "RUST_TEST_THREADS",
    };
    get(key)
        .map(|v| v.to_string_lossy().into_owned())
        .filter(|v| !v.is_empty())
}

/// The test-thread cap of the `test` step and the line to print about `resources.json`: the
/// saved value when the file holds one, else `default` (the file is absent, or cannot be used,
/// and then the line says so). A thread knob the caller set still wins over the cap later, per
/// runner, through [`caller_threads`].
fn test_threads_for(
    saved: crate::resource_defaults::SavedThreads,
    default: usize,
) -> (usize, Option<String>) {
    use crate::resource_defaults::SavedThreads;
    match saved {
        SavedThreads::Saved(n) => (n, None),
        SavedThreads::Absent => (default, None),
        SavedThreads::Unusable(why) => {
            (default, Some(crate::resource_defaults::not_used_line(&why)))
        }
    }
}

/// The slot folder of a run: the caller's `--slot-dir`, else the machine's.
fn slot_folder(opts: &RunOptions) -> Result<std::path::PathBuf> {
    opts.slot_dir
        .clone()
        .map(Ok)
        .unwrap_or_else(crate::heavy_slot::default_dir)
}

/// Takes the one heavy slot of a run, with its effective slot count. The waiting lines and any
/// refusal reason go to `<out>/heavy-slot.log` — stdout is the JSON answer. `Err` is the slot's
/// exit code: 125 refused, 75 machine too busy, 2 no usable slot folder or `--max 0`.
fn hold_slot(
    opts: &RunOptions,
    out: &Path,
    repo: &Path,
    targets: usize,
) -> std::result::Result<(crate::heavy_slot::Held, usize), i32> {
    use std::io::Write;
    let mut log: Box<dyn Write> = match std::fs::File::create(out.join("heavy-slot.log")) {
        Ok(f) => Box::new(f),
        Err(_) => Box::new(std::io::sink()),
    };
    let folder = match slot_folder(opts) {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(log, "heavy-slot: {e}");
            return Err(i32::from(crate::heavy_slot::USAGE));
        }
    };
    let (max, limits, notes) = match crate::heavy_slot::resolve(
        &folder,
        opts.max.map(|m| m as usize),
        opts.min_free_gb.map(u64::from),
        None,
        None,
    ) {
        Ok(r) => r,
        Err(e) => {
            let _ = writeln!(
                log,
                "heavy-slot: refused {e}; nothing was written and no cargo step ran"
            );
            return Err(i32::from(crate::heavy_slot::REFUSED));
        }
    };
    for n in notes {
        let _ = writeln!(log, "{n}");
    }
    if max < 1 {
        let _ = writeln!(log, "heavy-slot: --max 0 leaves no slot; no cargo step ran");
        return Err(i32::from(crate::heavy_slot::USAGE));
    }
    let name = "check-affected";
    // The slot record names this run's own command line, as `heavy-slot-acquire` names COMMAND.
    let command: Vec<String> = std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    // A `--full` run of the confirmed leader session queues at the front; the log says which place
    // the run took and why (SPEC-20261126-leader-slot-front REQ-1, REQ-4, REQ-7). A run that
    // inherits a slot does not queue, so it says nothing.
    let front = if opts.full && std::env::var_os(crate::heavy_slot::SLOT_FD_ENV).is_none() {
        let verdict = front_place(repo);
        let _ = match verdict {
            Ok(()) => writeln!(
                log,
                "heavy-slot: queue front place (registered leader session)"
            ),
            Err(why) => writeln!(log, "heavy-slot: queue arrival order ({why})"),
        };
        verdict.is_ok()
    } else {
        false
    };
    // SPEC-20261219-queue-size-order REQ-1: the planned test-target count (the `targets=` word of
    // the summary line) tells the queue how big this run is; it serves this one request.
    crate::heavy_slot::announce_targets(targets);
    let held =
        crate::heavy_slot::hold_ordered(&folder, max, name, &command, limits, &mut log, front)
            .map_err(i32::from)?;
    let _ = writeln!(log, "{}", held.taken_line(name));
    // SPEC-20261128-resource-defaults REQ-16: the settings line follows the taken line in the
    // log (stdout is the JSON answer). The test step reads the folder's own `resources.json`
    // (`saved_test_threads`, no short folder), so `short` is false here.
    let cwd = std::env::current_dir().unwrap_or_else(|_| folder.to_path_buf());
    let _ = writeln!(
        log,
        "{}",
        crate::heavy_slot::settings_line(
            &folder,
            false,
            max,
            &limits,
            crate::heavy_slot::project_main(&cwd).as_deref(),
        )
    );
    Ok((held, max))
}

/// Whether the session that makes this call is the one the live registry entry `leader` of mode
/// leader names, as `card land-batch` confirms it (SPEC-20261126-leader-slot-front D-2): the
/// session id comes from the host's environment variable and `repo` is any checkout of the
/// repository, a linked worktree included. `Err` carries the reason for arrival order in fixed
/// words; a refusal text of the registry check is never copied (REQ-4). Nothing is refused or
/// written: a call that cannot be confirmed queues like every other.
fn front_place(repo: &Path) -> std::result::Result<(), &'static str> {
    let session = crate::session_current::resolve(|key| std::env::var(key).ok());
    let Some(me) = session["source_session_id"].as_str() else {
        return Err("no session id");
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    crate::card::land::batch::confirm_leader(repo, Some(me), now)
        .map_err(|_| "not confirmed as the registered leader session")
}

/// An in-process step: its verdict lines go to the log and any line makes the exit code 1.
fn run_report(lines: &[String], log: &Path) -> i32 {
    let text = if lines.is_empty() {
        "no violation\n".to_string()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    let _ = std::fs::write(log, text);
    i32::from(!lines.is_empty())
}

/// `key=exit` words in step order: one key per label up to its `:`, the first non-zero exit
/// of a repeated label (REQ-11).
fn summary_words(results: &[(String, i32)]) -> Vec<(String, i32)> {
    let mut words: Vec<(String, i32)> = Vec::new();
    for (label, code) in results {
        let key = label.split(':').next().unwrap_or(label).to_string();
        match words.iter_mut().find(|(k, _)| *k == key) {
            Some((_, c)) => {
                if *c == 0 {
                    *c = *code;
                }
            }
            None => words.push((key, *code)),
        }
    }
    words
}

/// `check affected <range>`: refuse unless the checkout is the range's head and clean, then run
/// every cheap step, then the heavy steps in order, and give one summary line (REQ-8 to REQ-11 of
/// the earlier SPEC). Without `keep_going`, no step starts after a failed one (the cheap steps all
/// run first): the run stops before the next step, the unstarted steps are listed in the answer's
/// `skipped`, and the summary says `stopped_at=<step>` for the first failed one
/// (SPEC-20261125-check-affected-exit-code REQ-3). With `keep_going` every planned step runs
/// (REQ-4). The heavy steps run under one heavy slot, taken before the first and let go after the
/// last; a slot that is not obtained gives its exit code to every heavy step and none starts, and
/// no stop lies between them (SPEC-20261122-check-affected-one-slot REQ-1, REQ-2; REQ-7). A base
/// that is not an ancestor of the head is replaced by the fork point ([`fork_point`]). A checkout
/// that moves mid-run stops the remaining steps at the next step boundary: the run ends with
/// `result=STALE` and `stopped_at=checkout_moved`, and the logs of the steps already run stay
/// (SPEC-20261203-check-affected-stale-checkout REQ-1, REQ-2).
pub fn run_with(
    dir: &Path,
    range: &str,
    opts: &RunOptions,
    keep_going: bool,
) -> Result<serde_json::Value> {
    // SPEC-20261204-check-affected-defaults REQ-5: the wide set is the registered leader's one
    // batch check. In a clone whose registry shows lanes and no live leader, the bare command
    // is refused with the way out named; `--card`, `--lane` and `--list` stay open, and the
    // batch's wide check runs through [`run_timed`], not here.
    if opts.pick == Pick::Full && wide_set_refused(dir) {
        return Err(
            "check affected refused: the wide set is the registered leader session's one batch check; run this change with `--card`, or preview a set with `--list`"
                .to_string(),
        );
    }
    run_measured(dir, range, opts, keep_going, &mut Times::default(), None)
}

/// REQ-5: whether the wide set is refused here. The session registry of the clone is where a
/// lane world is visible, and it answers by lease the way `session-register --lane-check`
/// does: a live entry of mode `leader` lets the wide set through (the coordination window's
/// lease runs), a live entry of a lane without a live leader is the multi-session world whose
/// wide set belongs to the leader alone, and no live entry at all — a solo checkout, or the
/// command's own fixtures — keeps the wide set as it was. A registry that cannot be read is
/// no proof of a lane world and refuses nothing.
///
/// @cc:careful the allow side never asks the caller to prove it is the leader window: a live
/// leader entry is read as "the leader is here", so a lane can run the wide set while the
/// leader's lease still runs. Narrowing that means matching the caller's own host session id
/// (`session-current`) against the entry, which the S1 fixtures do not pin.
fn wide_set_refused(dir: &Path) -> bool {
    let Ok(entries) = crate::lane_registry::session_entries(dir) else {
        return false;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let any_live = entries.iter().any(|e| e.lease_until > now);
    let leader_live = entries
        .iter()
        .any(|e| e.mode.as_deref() == Some("leader") && e.lease_until > now);
    any_live && !leader_live
}

/// [`run_with`] without `--keep-going`, with what the run measured.
pub fn run_timed(dir: &Path, range: &str, opts: &RunOptions) -> Result<(serde_json::Value, Times)> {
    run_timed_delta(dir, range, opts, None)
}

/// [`run_timed`] with a caller's pre-computed selection: the run executes exactly those targets
/// instead of the pick's own (SPEC-20261210-land-delta REQ-1, the landing batch's delta). The
/// summary line names `delta=<targets>` so no reader takes the narrowed run for a full one; the
/// options' other meanings (`--full` reads and writes no reuse record) stand as they are.
pub fn run_timed_delta(
    dir: &Path,
    range: &str,
    opts: &RunOptions,
    delta: Option<&Selection>,
) -> Result<(serde_json::Value, Times)> {
    let mut times = Times::default();
    let answer = run_measured(dir, range, opts, false, &mut times, delta)?;
    Ok((answer, times))
}

/// What a run does about the reuse records (SPEC-20261204-check-affected-defaults REQ-3, REQ-4).
enum Reuse {
    /// `--full`: no record is read and none is written; the wide batch check always runs and
    /// its evidence stays its own.
    Off,
    /// This run holds the inputs' lock, or gave it up after the bounded wait. On a PASS its
    /// record is written and the lock is let go; a FAIL or a cancellation records nothing.
    Run(ReuseRun),
    /// Passed records of the same inputs were found, but which of them this run may cite is
    /// not decided yet: a record stands for one runner's result (REQ-3 counts the runner
    /// among the inputs), and this run learns its own runner from the probe, which starts no
    /// cargo on a stopped run. The records are read once every cheap step passed, and the
    /// probe follows at once, before any seat is asked: a matching record answers with no
    /// seat. A run with no heavy step reads them before its steps and holds the lock, so a
    /// second run of the same inputs still waits instead of racing.
    Candidate {
        run: ReuseRun,
        candidates: Vec<serde_json::Value>,
        waited: u64,
    },
}

/// What [`Reuse::Run`] and [`Reuse::Candidate`] carry: the lock file of the inputs (`None`
/// when the bounded wait expired or the lock could not be taken), and the inputs themselves,
/// so the record written at the end names what it stands for. `runner` is this run's runner
/// word once the probe named it, empty before: the record file name carries it, so a record
/// of nextest and a record of `cargo test` are different inputs that never reuse each other.
struct ReuseRun {
    lock: Option<std::fs::File>,
    key: String,
    tree: String,
    fingerprint: String,
    runner: String,
}

/// The folder of the reuse records, beside the build outputs of the tree a record describes.
fn reuse_folder(target: &Path) -> std::path::PathBuf {
    target.join("check-affected-reuse")
}

/// The toolchain fingerprint of a run (REQ-3): the compiler version `rustc -vV` reports (the
/// same toolchain identity `cargo -vV` wraps, spelled through rustc so no cargo starts on the
/// paths that must start none — the exit-code contract of the exit-code tests), and the
/// build-number variables as the caller holds them (a check step strips them, so a differently
/// numbered caller can never reuse another's result). The test runner (nextest or cargo test)
/// is how the same toolchain runs the same tests, not an input of them: it is probed only
/// under the held slot just before the first heavy step, so the fingerprint asks it nothing
/// and starts no cargo here. A piece that cannot be read is named, never guessed.
fn toolchain_fingerprint(dir: &Path) -> String {
    let mut probe = Command::new("rustc");
    unnumbered(&mut probe);
    sessionless(&mut probe);
    let version = probe
        .args(["-vV"])
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "unavailable".to_string());
    let numbered = |key: &str| std::env::var(key).unwrap_or_else(|_| "unset".to_string());
    format!(
        "rustc_version={version} {}={} {}={}",
        crate::local_build::ENV,
        numbered(crate::local_build::ENV),
        crate::local_build::CI_ENV,
        numbered(crate::local_build::CI_ENV),
    )
}

/// The inputs a reuse record stands for (REQ-3): the base, the head tree, the selection and
/// the toolchain fingerprint, hashed to one name. Two runs of the same name checked the same
/// tree with the same selection and the same tools. The runner is deliberately not hashed:
/// asking for it would start the probe on the paths that must start no cargo, so the record
/// file name carries it instead and the probe under the held slot compares it (see
/// [`Reuse::Candidate`]). The tree SHA and the fingerprint come back beside the name, so the
/// record written at the end can cite them.
fn reuse_inputs(
    dir: &Path,
    base: &str,
    head: &str,
    sel: &Selection,
    pick: Pick,
) -> Result<(String, String, String)> {
    let tree = git(dir, &["rev-parse", &format!("{head}^{{tree}}")])?
        .trim()
        .to_string();
    let fingerprint = toolchain_fingerprint(dir);
    let joined = |set: &BTreeSet<String>| set.iter().cloned().collect::<Vec<_>>().join(" ");
    let text = format!(
        "check-affected-reuse v1\nbase {base}\ntree {tree}\npick {}\ntargets {}\nscans {}\nunits {}\nwhole {}\nlib_tests {}\nareas {}\ntoolchain {fingerprint}\n",
        pick.word(),
        joined(&sel.rust),
        sel.scans.word(),
        sel.units.join(" "),
        joined(&sel.whole),
        joined(&sel.lib_tests),
        sel.areas
            .iter()
            .map(|(k, v)| format!("{k}:{v}"))
            .collect::<Vec<_>>()
            .join(" "),
    );
    use sha2::{Digest, Sha256};
    let mut d = Sha256::new();
    d.update(text.as_bytes());
    let hex = d
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    Ok((hex[..32].to_string(), tree, fingerprint))
}

/// How long a run of inputs waits for another run of the same inputs to finish (REQ-4); the
/// bound is real, and a run that waited past it proceeds as today, with no reuse read.
const REUSE_WAIT_ENV: &str = "MOAI_CHECK_REUSE_WAIT_SECS";
const REUSE_WAIT_DEFAULT: u64 = 600;
const REUSE_WAIT_POLL_MS: u64 = 200;

/// Decide what this run does about the reuse records: passed records of the same inputs are
/// collected ([`Reuse::Candidate`]); otherwise this run takes the inputs' lock — a second run
/// of the same inputs waits (bounded, [`REUSE_WAIT_ENV`]) and then reuses — and, if every step
/// passes, writes its own record before letting the lock go, so exactly one check of the same
/// inputs runs. Which candidate record this run may cite is decided later, under the held
/// slot ([`Reuse::Candidate`]). A run that cannot read or write what it needs proceeds as
/// today, with no reuse; it never fails because of the records.
fn reuse_prepare(
    dir: &Path,
    target: &Path,
    base: &str,
    head: &str,
    sel: &Selection,
    pick: Pick,
) -> Reuse {
    let plain = ReuseRun {
        lock: None,
        key: String::new(),
        tree: String::new(),
        fingerprint: String::new(),
        runner: String::new(),
    };
    let Ok((key, tree, fingerprint)) = reuse_inputs(dir, base, head, sel, pick) else {
        return Reuse::Run(plain);
    };
    let folder = reuse_folder(target);
    if std::fs::create_dir_all(&folder).is_err() {
        return Reuse::Run(ReuseRun {
            lock: None,
            key,
            tree,
            fingerprint,
            runner: String::new(),
        });
    }
    let lock_path = folder.join(format!("{key}.lock"));
    let started = std::time::Instant::now();
    let mut waited_from: Option<std::time::Instant> = None;
    let lock = loop {
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path);
        let Ok(file) = opened else {
            return Reuse::Run(ReuseRun {
                lock: None,
                key,
                tree,
                fingerprint,
                runner: String::new(),
            });
        };
        match file.try_lock() {
            Ok(()) => break Some(file),
            Err(std::fs::TryLockError::WouldBlock) => {
                if waited_from.is_none() {
                    waited_from = Some(std::time::Instant::now());
                }
            }
            Err(std::fs::TryLockError::Error(_)) => {
                return Reuse::Run(ReuseRun {
                    lock: None,
                    key,
                    tree,
                    fingerprint,
                    runner: String::new(),
                });
            }
        }
        let bound = std::env::var(REUSE_WAIT_ENV)
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(REUSE_WAIT_DEFAULT);
        if started.elapsed() >= std::time::Duration::from_secs(bound) {
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(REUSE_WAIT_POLL_MS));
    };
    match lock {
        Some(file) => {
            let candidates = reuse_candidates(&folder, &key);
            if candidates.is_empty() {
                Reuse::Run(ReuseRun {
                    lock: Some(file),
                    key,
                    tree,
                    fingerprint,
                    runner: String::new(),
                })
            } else {
                let waited = waited_from.map_or(0, |at| at.elapsed().as_secs());
                Reuse::Candidate {
                    run: ReuseRun {
                        lock: Some(file),
                        key,
                        tree,
                        fingerprint,
                        runner: String::new(),
                    },
                    candidates,
                    waited,
                }
            }
        }
        None => Reuse::Run(ReuseRun {
            lock: None,
            key,
            tree,
            fingerprint,
            runner: String::new(),
        }),
    }
}

/// The passed records written for the same inputs, under every runner that wrote one. The
/// record file name is `<key>-<runner>.json` (`<key>.json` for a run with no heavy step, so
/// no runner either); the runner of a record is read from its own `runner` field, never from
/// the file name.
fn reuse_candidates(folder: &Path, key: &str) -> Vec<serde_json::Value> {
    let Ok(dir) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in dir.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let wanted = format!("{key}-");
        let plain = format!("{key}.json");
        if name != plain && (!name.starts_with(&wanted) || !name.ends_with(".json")) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(entry.path()) {
            if let Ok(record) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                found.push(record);
            }
        }
    }
    found
}

/// Writes `record` at `<folder>/<key>-<runner>.json` (`<key>.json` when `runner` is empty: a
/// run with no heavy step has no runner), a temp name first and one rename, so the run that
/// takes the lock next reads a whole record or none. Called with the inputs' lock held.
fn write_reuse_record(folder: &Path, key: &str, runner: &str, record: &serde_json::Value) {
    if key.is_empty() {
        return;
    }
    let name = if runner.is_empty() {
        format!("{key}.json")
    } else {
        format!("{key}-{runner}.json")
    };
    let path = folder.join(name);
    let mut tmp = path.clone().into_os_string();
    tmp.push(format!(".tmp-{}", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    let written =
        std::fs::write(&tmp, format!("{record}\n")).and_then(|()| std::fs::rename(&tmp, &path));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        eprintln!(
            "check affected: the reuse record at {} was not written: {e}",
            path.display()
        );
    }
}

fn run_measured(
    dir: &Path,
    range: &str,
    opts: &RunOptions,
    keep_going: bool,
    times: &mut Times,
    delta: Option<&Selection>,
) -> Result<serde_json::Value> {
    let (mut facts, names, chosen) = choose_facts(dir, range, opts.pick)?;
    let base_given = fork_point(&mut facts);
    let dir = facts.root.as_path();
    let at = git(dir, &["rev-parse", "HEAD"])?.trim().to_string();
    if at != facts.head {
        return Err(format!(
            "check affected refused: the checkout is at {} but the range ends at {}; check out the head first",
            short(&at),
            short(&facts.head)
        ));
    }
    let dirty = git(dir, &["status", "--porcelain", "--untracked-files=no"])?;
    if !dirty.trim().is_empty() {
        return Err(
            "check affected refused: a tracked file is modified; commit or restore it first"
                .to_string(),
        );
    }
    // The tree is clean here, so only the file times change: a restored file is newer than the
    // last build (SPEC-20261124-check-affected-touch).
    let refresh = refresh_changed(dir, &facts.present);
    // The test threads do not depend on the slot count; the one function gives the default cap,
    // and the value saved in `resources.json` of the slot folder replaces it. A file that cannot
    // be used leaves the default and is named once on stderr (stdout is the JSON answer).
    let saved = match slot_folder(opts) {
        Ok(folder) => crate::resource_defaults::saved_test_threads(&folder),
        Err(_) => crate::resource_defaults::SavedThreads::Absent,
    };
    let (threads, not_used) =
        test_threads_for(saved, crate::heavy_slot::parallelism_here(1).test_threads);
    if let Some(line) = not_used {
        eprintln!("{line}");
    }
    let pick = chosen.pick;
    // A caller's pre-computed selection (the landing batch's delta, SPEC-20261210-land-delta
    // REQ-1) replaces the pick's own: the run executes exactly those targets. The pick stays as
    // it is, so the line keeps its shape and the `delta=` word marks the narrowing (below).
    let sel = delta.map_or_else(|| chosen.selection.clone(), |d| d.clone());
    let target = target_dir(&std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));
    let range3 = format!("{}...{}", facts.base, facts.head);
    let out = opts
        .out
        .clone()
        .unwrap_or_else(|| target.join(format!("check-affected-{}", short(&facts.head))));
    // SPEC-20261221-docs-only-receipt-reuse REQ-2, REQ-3, REQ-12: a card check of a range that
    // changes only documents of the list, whose selection holds no test, scan or lint target,
    // stands on the card-set receipt of the range's base: it runs no step and writes the earlier
    // line with this head's id and the `docs_receipt_of=` word. Any doubt runs the card check.
    // A stack with a summary note (`declared=unreadable`) runs it too: the earlier line would
    // drop the word (SPEC-20261221-declared-checks-with-rust REQ-7).
    if chosen.card.is_some()
        && delta.is_none()
        && !opts.full
        && facts.stack.is_pure_rust()
        && facts.stack_note.is_none()
    {
        let s = &chosen.selection;
        let nothing_to_run = s.rust.is_empty()
            && s.units.is_empty()
            && s.lib_tests.is_empty()
            && s.whole.is_empty()
            // A project with a scan table answers `listed:0` when no scan reads the range.
            && matches!(s.scans, Scans::None | Scans::Listed(0));
        if nothing_to_run {
            if let Some(line) = docs_receipt_line(dir, &facts, &target) {
                let _ = std::fs::create_dir_all(&out);
                let mut answer = serde_json::json!({
                    "action": "affected",
                    "mode": "run",
                    "selection": chosen.pick.word(),
                    "range_note": range_note(&facts, opts.integration_ref.as_deref()),
                    "base_given": base_given,
                    "summary": line,
                    "result": Verdict::Pass.word(),
                    "stopped_at": serde_json::Value::Null,
                    "skipped": [],
                    "runner": serde_json::Value::Null,
                    "refresh": {"touched": refresh.touched, "skipped": refresh.skipped},
                    "steps": [],
                    "test_tmpdir": tmp::not_run(),
                    "out": out.to_string_lossy(),
                    "writes": true,
                });
                card_fields(&chosen, &mut answer);
                answer["flaky"] = serde_json::json!([]);
                answer["rerun_of"] = serde_json::Value::Null;
                answer["reused_of"] = serde_json::Value::Null;
                answer["docs_receipt_of"] =
                    serde_json::json!(crate::card::ready_receipt_docs::word_value(&line));
                return Ok(answer);
            }
        }
    }
    // SPEC-20261125-check-affected-rerun: what an earlier failed run of this project lets this run
    // skip. A moved head selects the targets of the diff between the two heads instead. A caller's
    // pre-computed selection is not replaced: the run executes exactly those targets.
    let rerun = crate::check_flaky::plan(dir, &facts, pick, opts.full, &out);
    // The selection of a plain run of this range: a test group the earlier run never started runs
    // on it, not on the narrowed one (SPEC-20261208-rerun-runs-unrun-groups D-1).
    let plain_sel = sel.clone();
    let sel = match (&rerun, delta) {
        (_, Some(d)) => d.clone(),
        (crate::check_flaky::Mode::Moved { selection, .. }, None) => selection.clone(),
        (_, None) => sel,
    };
    let tuned = |mut steps: Vec<Step>| {
        steps
            .iter_mut()
            .for_each(|s| crate::check_flaky::tune(s, &rerun));
        steps
    };
    // The cap goes onto the test step unless the caller set the runner's own knob; what the
    // summary shows is the caller's value then.
    let env = |k: &str| std::env::var_os(k);
    let cap_for = |r: Runner| caller_threads(r, env).is_none().then_some(threads);
    let mut shown = threads.to_string();
    // Planned with nextest until the slot is held: the runner is asked only then, so a refused
    // slot starts no cargo at all. The labels do not depend on the runner.
    let (in_process, from_sync) = in_process_steps(&facts);
    let rust = facts.stack.has_cargo();
    // A `--card` request (a wide card pick included); the landing and the bare check pass none.
    let card_run = chosen.card.is_some();
    // SPEC-20261218-card-check-merged-registry: only a `--card` request (a wide card pick, which
    // runs the full set, included; not a landing's narrowed run) carries the `merged=` word.
    let merged_stage = card_run && delta.is_none();
    let mut planned = tuned(plan(
        &in_process,
        plan_steps(
            &facts,
            &sel,
            &range3,
            Runner::Nextest,
            cap_for(Runner::Nextest),
            card_run,
        ),
    ));
    // The test step's arguments on the plain selection, only for a run that has a test group to
    // run unnarrowed; planned again with the runner, like `planned`.
    let plain_test = |r: Runner| -> Option<Vec<String>> {
        if rerun.unrun().is_empty() {
            return None;
        }
        plan(
            &in_process,
            plan_steps(&facts, &plain_sel, &range3, r, cap_for(r), card_run),
        )
        .into_iter()
        .find(|s| s.label == "test")
        .map(|mut s| {
            crate::check_flaky::tune(&mut s, &crate::check_flaky::Mode::Plain);
            s.args
        })
    };
    let mut plain_test_args = plain_test(Runner::Nextest);
    // C-946: the tests most likely to fail run first, read from the earlier check folders and the
    // flaky ledger before this run writes anything. A narrowed rerun already runs only the tests
    // that failed (and the diff's targets), so it has no first batch.
    let first_filter = if rerun.continues().is_none() {
        first_filter_in(&out, &facts.root, &facts.changed, &facts.tests)
    } else {
        None
    };
    // The earlier folder a narrowed run continues is kept (moved aside when it sits at `out`).
    let kept = crate::check_flaky::keep_earlier(&rerun, &out);
    std::fs::create_dir_all(&out).map_err(|e| {
        format!(
            "check affected refused: cannot create {}: {e}",
            out.display()
        )
    })?;
    let mut results: Vec<(String, i32)> = Vec::new();
    let mut records = Vec::new();
    let mut stopped_at: Option<String> = None;
    let mut skipped: Vec<String> = Vec::new();
    let mut held: Option<(crate::heavy_slot::Held, usize)> = None;
    let mut refused: Option<i32> = None;
    let mut runner: Option<Runner> = None;
    // SPEC-20261206-cheap-checks-first REQ-1: the slot is not asked here. Every cheap step runs
    // first, and the seat is requested at the first heavy step (in the loop below), so a cheap
    // step that fails ends the run with no seat request, no slot record and no runner probe. A
    // plan with no heavy step asks for no slot at all.
    let has_heavy = planned.iter().any(|s| s.heavy);
    // SPEC-20261204-check-affected-defaults REQ-3, REQ-4: a passed check of the same inputs is
    // reused without a rerun, and a second run of the same inputs waits for the first instead
    // of racing it. `--full` reads no record and writes none (REQ-11 of the rerun SPEC), and a
    // refused slot reads and writes none: the run verifies nothing, so a record of it would
    // stand for nothing. A stack that is not pure Rust reads and writes no record either (the
    // leader decision of the S2 slice; D-6 of SPEC-20261221-declared-checks-with-rust): the
    // toolchain fingerprint is a rustc read, so two runs of different language runtimes or
    // declared checks would share one key and a PASS could be reused wrongly.
    let pure_rust = facts.stack.is_pure_rust();
    // A narrowed run reads and writes no record either: its evidence is the batch's own, and a
    // record keyed with the pick's word would stand for a set the run did not run
    // (SPEC-20261210-land-delta REQ-9).
    let reuse_off = opts.full || delta.is_some();
    let mut reuse_off_reason = (!pure_rust && !reuse_off).then(|| {
        if matches!(facts.stack, Stack::RustAndDeclared(_)) {
            return "reuse off: declared checks are not keyed by the toolchain fingerprint"
                .to_string();
        }
        format!(
            "reuse off: no toolchain fingerprint for {}",
            if facts.detected.is_empty() {
                "a stack with no rust toolchain".to_string()
            } else {
                facts.detected.join(", ")
            }
        )
    });
    // A plan with a heavy step reads the records after its cheap steps passed (in the loop
    // below), so a failing cheap step never waits on another run's lock; a plan with none reads
    // them here, as before.
    let mut reuse = if reuse_off || has_heavy || !pure_rust {
        Reuse::Off
    } else {
        reuse_prepare(dir, &target, &facts.base, &facts.head, &sel, pick)
    };
    // The answer of a reused record. The candidate records are cited only after this run knows
    // its own runner (below, at the probe): a record stands for one runner's result (REQ-3),
    // and a record of another runner is a different input. A record with no runner at all is
    // the run of a project with no heavy step, and only such a run may cite it.
    let reuse_answer = |record: &serde_json::Value, waited: u64| {
        // The record belongs to the same tree, maybe under another head (a reworded commit): the
        // summary names the head of THIS run, so a READY gate that judges the summary by the head
        // finds its own, and `reused_of=` names the run it comes from (C-818).
        let own_head = format!("head={}", short(&facts.head));
        let recorded = record["summary"]
            .as_str()
            .unwrap_or_default()
            .split(' ')
            // A card run's reused line carries the word of this run, never a recorded one.
            .filter(|word| !(merged_stage && word.starts_with("merged=")))
            // Every reused line says what this run left out of the trailer failures.
            .filter(|word| !word.starts_with("from_sync="))
            .map(|word| {
                if word.starts_with("head=") {
                    own_head.as_str()
                } else {
                    word
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let recorded = crate::check_flaky::with_words(&recorded, from_sync.as_slice());
        let mut line = format!(
            "{recorded} reused_of={}",
            record["out"].as_str().unwrap_or_default()
        );
        if waited > 0 {
            line.push_str(&format!(" reuse_wait={waited}"));
        }
        let reused_stage = merged::Stage::not_run("reused");
        if merged_stage {
            line = reused_stage.outcome.with_word(&line);
        }
        // The receipt the caller writes from the answer needs the folder even when the reused
        // run names another `--out` of its own. The slot taken above is let go with the guard.
        let _ = std::fs::create_dir_all(&out);
        let mut answer = serde_json::json!({
            "action": "affected",
            "mode": "run",
            "selection": pick.word(),
            "range_note": range_note(&facts, opts.integration_ref.as_deref()),
            "base_given": base_given,
            "summary": line,
            "result": Verdict::Pass.word(),
            "stopped_at": serde_json::Value::Null,
            "skipped": [],
            "runner": serde_json::Value::Null,
            "refresh": {"touched": refresh.touched, "skipped": refresh.skipped},
            "steps": [],
            "test_tmpdir": tmp::not_run(),
            "out": out.to_string_lossy(),
            "writes": true,
        });
        card_fields(&chosen, &mut answer);
        answer["flaky"] = serde_json::json!([]);
        answer["rerun_of"] = serde_json::Value::Null;
        answer["reused_of"] = record["out"].clone();
        if merged_stage {
            answer["merged"] = reused_stage.json();
        }
        answer
    };
    if let Reuse::Candidate {
        run,
        candidates,
        waited,
    } = &reuse
    {
        if run.runner.is_empty() {
            if let Some(record) = candidates.iter().find(|r| r["runner"].as_str().is_none()) {
                return Ok(reuse_answer(record, *waited));
            }
        }
    }
    // The runner is probed only just before the first heavy step runs, in the loop below: the
    // probe is itself a cargo start, so a refused slot starts no cargo at all (REQ-7), and a
    // cheap step that failed first leaves nothing heavy behind it, the probe included (the
    // exit-code contract of a stopped run). Until then the plan above kept nextest's shape;
    // the labels, the step count and the cheap/heavy split do not depend on the runner, so
    // the loop index stays valid across the replan.
    let mut probed = false;
    let mut probed_runner: Option<Runner> = None;
    // The cheap steps are the ones planned before the first heavy step. They all run; after that
    // no step starts once one has failed, unless `keep_going` (SPEC-20261125-check-affected-exit-code).
    let cheap = planned.iter().take_while(|s| !s.heavy).count();
    // What became of the private `TMPDIR` of the test step (SPEC-20261124-home-guard-flake REQ-13).
    let mut test_tmpdir = tmp::not_run();
    let mut windows_not_run = false;
    // A `bash -n` step that found no bash it can use (Windows without Git for Windows' bash).
    let mut bash_not_run = false;
    // The summary words of the test groups (scan_s=, fast_s=, slow_s=, stopped_at=test_<group>).
    let mut group_words: Vec<String> = Vec::new();
    for i in 0..planned.len() {
        // A refused slot gives its code to every heavy step, so no stop lies between them (REQ-7).
        if !keep_going && i >= cheap && refused.is_none() {
            if let Some(label) = first_failed(&results) {
                stopped_at = Some(label);
                skipped = planned[i..].iter().map(|s| s.label.clone()).collect();
                break;
            }
        }
        // SPEC-20261206-cheap-checks-first REQ-1, REQ-3: the first heavy step is reached only
        // when every cheap step passed (or `--keep-going`), so this is where the records are
        // read and the seat is asked. A passed record of the same inputs answers before any
        // seat is requested; only a run that has such a record probes the runner here (the
        // probe is a cargo start), and a run with none asks the seat first and probes under it.
        if i == cheap {
            if !reuse_off && pure_rust {
                reuse = reuse_prepare(dir, &target, &facts.base, &facts.head, &sel, pick);
            }
            if pure_rust
                && matches!(reuse, Reuse::Candidate { .. })
                && first_failed(&results).is_none()
            {
                let r = runner_in(dir);
                probed_runner = Some(r);
                if let Reuse::Candidate {
                    candidates, waited, ..
                } = &reuse
                {
                    let hit = candidates
                        .iter()
                        .find(|rec| rec["runner"].as_str() == Some(r.word()));
                    if let Some(record) = hit {
                        return Ok(reuse_answer(record, *waited));
                    }
                }
            }
            let asked = std::time::Instant::now();
            match hold_slot(opts, &out, dir, sel.rust.len()) {
                Ok(h) => {
                    if !h.0.inherited() {
                        times.slot_wait_sec = Some(asked.elapsed().as_secs());
                    }
                    held = Some(h);
                }
                Err(code) => {
                    // A refused slot reads and writes no record: the run verifies nothing.
                    refused = Some(code);
                    reuse = Reuse::Off;
                    reuse_off_reason = None;
                }
            }
        }
        // The runner probe and the replan happen only under a held slot, just before the first
        // heavy step runs: a refused slot never reaches here (`held` is empty), and a stopped
        // run breaks above before it (see the `probed` note above). A run that probed the
        // runner to match a record above reuses that probe.
        // A stack without cargo probes nothing (REQ-9): its heavy steps are the declared checks,
        // which cargo cannot plan, so the runner of such a run stays unnamed and no cargo
        // starts for the probe.
        if planned[i].heavy && !probed && held.is_some() && rust {
            probed = true;
            let r = probed_runner.take().unwrap_or_else(|| runner_in(dir));
            planned = tuned(plan(
                &in_process,
                plan_steps(&facts, &sel, &range3, r, cap_for(r), card_run),
            ));
            plain_test_args = plain_test(r);
            if let Some(theirs) = caller_threads(r, env) {
                shown = theirs;
            }
            runner = rust.then_some(r);
            // The candidate records of the same inputs are cited only by a record of this
            // runner: another runner is a different input (REQ-3), so the run keeps the lock
            // and writes its own record under its runner at the end. A run with no candidates
            // carries its runner word on from here.
            let word = runner
                .as_ref()
                .map(|x| x.word().to_string())
                .unwrap_or_default();
            match reuse {
                Reuse::Candidate {
                    run,
                    candidates,
                    waited,
                } => {
                    let hit = candidates
                        .iter()
                        .find(|rec| rec["runner"].as_str() == Some(word.as_str()));
                    // A record answers only when every cheap step passed (REQ-3): with
                    // `--keep-going` a failed one reaches here, and its FAIL stands.
                    if let Some(record) = hit.filter(|_| first_failed(&results).is_none()) {
                        return Ok(reuse_answer(record, waited));
                    }
                    reuse = Reuse::Run(ReuseRun {
                        lock: run.lock,
                        key: run.key,
                        tree: run.tree,
                        fingerprint: run.fingerprint,
                        runner: word,
                    });
                }
                Reuse::Run(ref mut run) => {
                    run.runner = word;
                }
                Reuse::Off => {}
            }
        }
        // Every step after the first heavy one is heavy, so the slot is let go once the loop
        // ends (D-2: after the last cargo step).
        let s = &planned[i];
        let log = out.join(format!(
            "{:02}-{}.log",
            i + 1,
            s.label.replace([':', '/'], "_")
        ));
        // With the slot held, the Windows lint asks for its target and writes its stand-ins
        // before it starts; a refused slot keeps the arm below and asks nothing.
        let mut stand_ins = Vec::new();
        let mut stand_ins_refused = false;
        if s.label == windows::LABEL && held.is_some() {
            match windows::prepare(dir, &target, &log) {
                windows::Prepared::Ready(vars) => stand_ins = vars,
                windows::Prepared::Refused => stand_ins_refused = true,
                windows::Prepared::NotRun(reason) => {
                    records.push(windows::not_run_record(s, &log, &reason));
                    windows_not_run = true;
                    continue;
                }
            }
        }
        // `bash -n` runs Git for Windows' bash on Windows; a host without it reports the step
        // `not_run` with the reason, never a launcher failure that reads as a script error.
        let bash_step;
        let s = if s.program == "bash" {
            match choose_bash_here(dir) {
                Bash::AsIs => s,
                Bash::Found(path) => {
                    let mut own = s.clone();
                    own.program = path.to_string_lossy().into_owned();
                    bash_step = own;
                    &bash_step
                }
                Bash::NotRun(reason) => {
                    let _ = std::fs::write(&log, format!("{reason}\n"));
                    records.push(windows::not_run_record(s, &log, &reason));
                    bash_not_run = true;
                    continue;
                }
            }
        } else {
            s
        };
        let code = match (&s.report, s.heavy, &held, refused) {
            (Some(lines), _, _, _) => run_report(lines, &log),
            (None, true, Some(_), _) if stand_ins_refused => 1,
            (None, true, Some((h, slots)), _) => {
                let mut extra = vec![(crate::heavy_slot::SLOT_FD_ENV, h.env_value())];
                // REQ-7 (SPEC-20261205-heavy-slot-guards): the check and test builds a slot
                // runs get the build cache automatically — except the Windows lint step, which
                // runs against the stand-in compilers (D-6), and a caller that set the wrapper
                // itself stays as it is.
                if s.label != windows::LABEL
                    && std::env::var_os("RUSTC_WRAPPER").is_none_or(|v| v.is_empty())
                {
                    if let Some(found) = crate::heavy_slot::sccache_on_path() {
                        extra.push(("RUSTC_WRAPPER", found));
                    }
                }
                extra.extend(stand_ins);
                if let Some(jobs) = build_jobs(*slots) {
                    extra.push(("CARGO_BUILD_JOBS", jobs));
                }
                // Only the test step gets the private folder; every other step keeps the
                // caller's `TMPDIR` (REQ-13, REQ-21).
                let mut private = None;
                if s.label == "test" {
                    match tmp::prepare(dir, &tmp::candidates(env("TMPDIR"))) {
                        Ok(p) => {
                            extra.push(("TMPDIR", p.path.clone().into_os_string()));
                            private = Some(p);
                        }
                        Err(why) => test_tmpdir = tmp::inherited(&why),
                    }
                }
                let started = std::time::Instant::now();
                // SPEC-20261206-test-split REQ-1: a nextest test step of a tree with the three
                // group profiles runs scan, fast, slow in that order; any other step is one run.
                let mut groups = if s.label == "test" {
                    test_groups(dir, &s.args)
                } else {
                    Vec::new()
                };
                // A group the earlier run never started runs on the plain selection
                // (SPEC-20261208-rerun-runs-unrun-groups REQ-1).
                if let Some(plain) = plain_test_args.as_deref().filter(|_| s.label == "test") {
                    groups = with_plain_groups(groups, &test_groups(dir, plain), rerun.unrun());
                }
                // C-946: the first batch runs after `scan`; the rest of fast and slow follows.
                if let Some(first) = first_filter.as_deref().filter(|_| s.label == "test") {
                    groups = with_first_groups(groups, first);
                }
                let code = if groups.is_empty() {
                    run_step(dir, s, &log, &extra)
                } else {
                    let (code, report) = run_test_groups(dir, s, &groups, &log, &extra);
                    group_words = report.words();
                    let text = std::fs::read_to_string(&log).unwrap_or_default();
                    group_words.extend(timeout_words(&text));
                    group_words.extend(rerun_unrun_word(&report, rerun.unrun()));
                    group_words.extend(first_batch_word(&text, &report));
                    code
                };
                if s.label == "test" {
                    times.test_step_sec = Some(started.elapsed().as_secs());
                }
                if let Some(p) = private {
                    test_tmpdir = tmp::finish(p, code);
                }
                code
            }
            (None, true, None, Some(code)) => {
                let _ = std::fs::write(
                    &log,
                    format!("not run: the heavy slot was not obtained (exit {code}); see heavy-slot.log\n"),
                );
                code
            }
            _ if s.label == "fmt" && fmt_in_batches() => run_fmt_batched(dir, &log),
            _ => run_step(dir, s, &log, &[]),
        };
        let mut words = vec![s.program.clone()];
        words.extend(s.args.iter().cloned());
        results.push((s.label.clone(), code));
        let mut record = serde_json::json!({
            "label": s.label, "exit": code, "log": log.to_string_lossy(), "command": words,
        });
        // A failed format step names the command that fixes it, in its log and its record.
        if code != 0 && matches!(s.label.as_str(), "fmt" | "ops_rustfmt") {
            use std::io::Write as _;
            let fix = format_command(&facts.present);
            if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(&log) {
                let _ = writeln!(file, "\nfix: {fix}");
            }
            record["fix"] = serde_json::json!(fix);
        }
        records.push(record);
        // The checkout must still be the tree this run started on: the first boundary where
        // `rev-parse HEAD` differs stops the remaining steps, keeps the logs already written,
        // and names the move instead of stamping a verdict over a moved tree
        // (SPEC-20261203-check-affected-stale-checkout REQ-1, D-1).
        // @cc:careful removing this re-read lets a run whose checkout moved mid-run end PASS or
        // FAIL over evidence nobody may cite (user decision 2026-12-03); the guard test is
        // `a_run_whose_checkout_moves_mid_run_ends_stale`.
        let now = git(dir, &["rev-parse", "HEAD"])?.trim().to_string();
        if now != at {
            stopped_at = Some("checkout_moved".to_string());
            skipped = planned[i + 1..].iter().map(|s| s.label.clone()).collect();
            break;
        }
    }
    // Nothing verified a repository without Rust code that declares no check: that is `not_run`,
    // unless a step failed (REQ-3, REQ-4).
    let failed = results.iter().any(|(_, c)| *c != 0);
    // A moved checkout voids the evidence, whatever the step exits: STALE is neither PASS nor
    // FAIL (SPEC-20261203-check-affected-stale-checkout REQ-2).
    let verdict = if stopped_at.as_deref() == Some("checkout_moved") {
        Verdict::Stale
    } else {
        match (&facts.stack, failed) {
            (_, true) => Verdict::Fail,
            (Stack::Undeclared(_), false) => Verdict::NotRun,
            _ => Verdict::Pass,
        }
    };
    // SPEC-20261218-card-check-merged-registry: a card run whose own steps passed also runs the
    // registered tests the head and the integration tip need on their merge, inside the slot
    // this run holds. The outcome is one summary word; the verdict above stays the head's.
    let stage = merged_stage.then(|| match verdict {
        Verdict::Pass => merged::run(
            dir,
            &facts.head,
            opts.integration_ref.as_deref(),
            &out,
            opts,
            &mut held,
            refused.is_some(),
        ),
        Verdict::Fail => merged::Stage::not_run("head_fail"),
        Verdict::Stale => merged::Stage::not_run("head_stale"),
        Verdict::NotRun => merged::Stage::not_run("head_not_run"),
    });
    // SPEC-20261126-heavy-slot-cpu-free REQ-7: how long the slot waited for CPU headroom, read
    // before the slot is let go; `None` when it did not wait.
    let slot_wait = held.as_ref().and_then(|(h, _)| h.cpu_waited_secs());
    // The guard off unix holds nothing and has no `Drop`.
    #[cfg(unix)]
    drop(held);
    let line = with_base_from(
        summary_line_full(
            &SummaryParts {
                base: &facts.base,
                head: &facts.head,
                targets: sel.rust.len(),
                scans: &sel.scans.word(),
                pick,
                threads: &shown,
                results: &results,
                stopped_at: stopped_at.as_deref(),
                pass: verdict == Verdict::Pass,
            },
            verdict,
            chosen.card_words().as_deref(),
        ),
        base_given.as_deref(),
    );
    let line = if windows_not_run {
        windows::with_not_run(line)
    } else {
        line
    };
    // SPEC-20261125-check-affected-rerun REQ-7, REQ-9, REQ-12: the FLAKY names of this run's test
    // step go to `flaky.txt` and the ledger, and the summary names what the run continued.
    let flaky = if results.iter().any(|(label, _)| label == "test") {
        crate::check_flaky::flaky_of(&out)
    } else {
        Vec::new()
    };
    if let Err(why) = crate::check_flaky::record(&facts.root, &out, &facts.head, &flaky) {
        eprintln!("check affected: FLAKY not fully recorded: {why}");
    }
    let mut extra = rerun.words(kept.as_deref());
    // Cargo or declared checks that no step ran are named, so a PASS never reads as if they had.
    extra.extend(facts.stack_note.map(String::from));
    // A `bash -n` that could not run is named in the line, so a PASS never reads as if it had.
    if bash_not_run {
        extra.push("bash_n=not_run".to_string());
    }
    // SPEC-20261224-synced-commit-trailers REQ-7: trailer findings left out are named too.
    extra.extend(from_sync.iter().cloned());
    extra.extend(group_words.iter().cloned());
    // SPEC-20261210-land-delta REQ-9: a narrowed run names what it is on its own line — the
    // count of the targets it ran — so no reader of the line takes it for the full set. The
    // word is no step and no receipt: `receipt_covers` and `passed_run_base` refuse it.
    if delta.is_some() {
        extra.push(format!("delta={}", sel.rust.len()));
    }
    if !flaky.is_empty() {
        extra.push(format!("flaky={}", flaky.len()));
    }
    if let Some(secs) = slot_wait {
        extra.push(format!("slot_wait={secs}"));
    }
    // A tree without readable names ran every target; the answer says why.
    let names_why = names.as_ref().err().filter(|_| rust);
    if names_why.is_some() {
        extra.push("names=unreadable".to_string());
    }
    let line = crate::check_flaky::with_words(&line, &extra);
    // A run with no heavy step never probed a runner: the runner-less records it may cite were
    // checked before the loop, so any candidate left here stays unused, and this run keeps its
    // lock to write its own record, with no runner in the name.
    if let Reuse::Candidate { run, .. } = reuse {
        reuse = Reuse::Run(run);
    }
    // SPEC-20261204-check-affected-defaults REQ-3: only a passed run is recorded for reuse —
    // a failed, cancelled or `not_run` run records nothing, so nothing that did not pass is
    // ever reused. The record is written while the inputs' lock is still held.
    if let Reuse::Run(run) = &reuse {
        if verdict == Verdict::Pass && run.lock.is_some() && !run.key.is_empty() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let record = serde_json::json!({
                "key": run.key,
                "pick": pick.word(),
                "base": facts.base,
                "head": facts.head,
                "tree": run.tree,
                "targets": sel.rust,
                "scans": sel.scans.word(),
                "toolchain": run.fingerprint,
                "runner": if run.runner.is_empty() {
                    serde_json::Value::Null
                } else {
                    serde_json::Value::String(run.runner.clone())
                },
                "summary": line,
                "out": out.to_string_lossy(),
                "result": "PASS",
                "recorded_at": now,
            });
            write_reuse_record(&reuse_folder(&target), &run.key, &run.runner, &record);
        }
    }
    // The word goes on after the reuse record is written: a record never stores `merged=`, so a
    // reused run does not stand on a merge result that belongs to another tip.
    let line = match &stage {
        Some(stage) => stage.outcome.with_word(&line),
        None => line,
    };
    if let Some(quote) = stage.as_ref().and_then(|s| s.line.as_deref()) {
        eprintln!("{quote}");
    }
    let mut answer = serde_json::json!({
        "action": "affected",
        "mode": "run",
        "selection": pick.word(),
        "range_note": range_note(&facts, opts.integration_ref.as_deref()),
        "base_given": base_given,
        "summary": line,
        "result": verdict.word(),
        "stopped_at": stopped_at,
        "skipped": skipped,
        "runner": runner.map(Runner::word),
        "stack": stack_word(&facts.stack),
        "detected": facts.detected.clone(),
        "reuse_off": reuse_off_reason,
        "refresh": {"touched": refresh.touched, "skipped": refresh.skipped},
        "steps": records,
        "test_tmpdir": test_tmpdir,
        "out": out.to_string_lossy(),
        "writes": true,
    });
    card_fields(&chosen, &mut answer);
    if let Some(stage) = &stage {
        answer["merged"] = stage.json();
    }
    if let Some(why) = names_why {
        answer["names_unreadable"] = serde_json::json!(why);
    }
    answer["flaky"] = serde_json::json!(flaky
        .iter()
        .map(crate::check_flaky::TestName::text)
        .collect::<Vec<_>>());
    answer["rerun_of"] = serde_json::json!(kept.as_ref().map(|p| p.to_string_lossy().into_owned()));
    if verdict == Verdict::NotRun {
        answer["not_run"] = not_run_note(&facts.stack, &facts.detected);
    }
    Ok(answer)
}

/// What the summary line of a finished run is made of.
pub struct SummaryParts<'a> {
    pub base: &'a str,
    pub head: &'a str,
    pub targets: usize,
    pub scans: &'a str,
    pub pick: Pick,
    pub threads: &'a str,
    pub results: &'a [(String, i32)],
    pub stopped_at: Option<&'a str>,
    pub pass: bool,
}

/// The words of a summary line that are never a step, also when their value is all digits. The
/// two readers of a line (the READY gate in `card::ready_receipt` and the receipt count of
/// `flow_measure`) read every other `<word>=<integer>` as a step's exit code. A word the run writes
/// with a number goes here when it is added to the line.
pub(crate) const NOT_STEP_WORDS: [&str; 10] = [
    "base",
    "head",
    "base_from",
    "targets",
    "test-threads",
    "flaky",
    "slot_wait",
    "reuse_wait",
    "card_rule",
    "docs_receipt_of",
];

/// The receipt line of a docs-only range (SPEC-20261221-docs-only-receipt-reuse REQ-2): the card-set
/// PASS line of the range's base, read from the `check-affected-<base12>` folder beside this run's,
/// with this head's id and the `docs_receipt_of=` word. `None` when the base is no earlier head
/// with such a receipt, the range changes anything but a document of the list, or the line would
/// not pass the readers' own recomputation: the caller then runs the card check as before.
fn docs_receipt_line(dir: &Path, facts: &Facts, target: &Path) -> Option<String> {
    let earlier = git(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{}^{{commit}}", facts.base),
        ],
    )
    .ok()?
    .trim()
    .to_string();
    crate::card::ready_receipt_docs::docs_range(dir, &earlier, &facts.head).ok()?;
    let file = target
        .join(format!("check-affected-{}", short(&earlier)))
        .join("summary.txt");
    let meta = std::fs::symlink_metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    let text = String::from_utf8(std::fs::read(&file).ok()?).ok()?;
    let line = crate::card::ready_receipt_docs::line_for(&text, &earlier, &facts.head);
    // The same two checks every reader makes, so no line is written that a reader would refuse.
    crate::card::ready_receipt::passed_run_base(&line, &facts.head, true).ok()?;
    let own = target.join(format!("check-affected-{}", short(&facts.head)));
    crate::card::ready_receipt_docs::verify_line(dir, &own, &line, &facts.head).ok()?;
    Some(line)
}

/// The one summary line of a finished run: the receipt that `card note` and `card land-batch`
/// read. A `--lane` or `--card` run says so right after `scans=`; the bare line has no such word
/// (SPEC-20261124-ready-receipt-followup REQ-6, REQ-9).
pub fn summary_line(p: &SummaryParts<'_>) -> String {
    summary_line_by(p, None)
}

/// [`summary_line`] with the `card_by=` word of a card set right after `selection=card`
/// (SPEC-20261125-check-affected-card-areas REQ-9); `None` writes no `card_by=` word. A card line
/// names the selection rule after it ([`CARD_RULE_WORD`]).
pub fn summary_line_by(p: &SummaryParts<'_>, card_by: Option<&str>) -> String {
    summary_line_full(
        p,
        if p.pass { Verdict::Pass } else { Verdict::Fail },
        card_by,
    )
}

/// How a run ended: every step passed, one failed, nothing could be verified because the
/// project declares no check (SPEC-20261125-check-affected-non-rust), or the checkout moved
/// mid-run and the evidence is void (SPEC-20261203-check-affected-stale-checkout).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    NotRun,
    /// The checkout HEAD differs from the run's starting HEAD at a step boundary: the remaining
    /// steps were skipped and no verdict is issued over the moved tree.
    Stale,
}

impl Verdict {
    /// The word of the answer's `result` field.
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
            Verdict::NotRun => "not_run",
            Verdict::Stale => "STALE",
        }
    }
}

/// [`summary_line`] with the verdict given: the last word is `result=<word>`.
pub fn summary_line_for(p: &SummaryParts<'_>, verdict: Verdict) -> String {
    summary_line_full(p, verdict, None)
}

/// The summary line with both the verdict and the `card_by=` word given: the one place that
/// writes it, so a `not_run` card run keeps its `card_by=` word and a narrowed run keeps its
/// verdict word.
pub fn summary_line_full(p: &SummaryParts<'_>, verdict: Verdict, card_by: Option<&str>) -> String {
    let selection_word = match (p.pick, card_by) {
        (Pick::Lane, _) => " selection=lane".to_string(),
        (Pick::Card, Some(by)) => format!(" selection=card card_by={by} {CARD_RULE_WORD}"),
        (Pick::Card, None) => format!(" selection=card {CARD_RULE_WORD}"),
        (Pick::Full, _) => String::new(),
    };
    let mut line = format!(
        "check-affected base={} head={} targets={} scans={}{selection_word} test-threads={}",
        short(p.base),
        short(p.head),
        p.targets,
        p.scans,
        p.threads
    );
    for (k, c) in summary_words(p.results) {
        line.push_str(&format!(" {k}={c}"));
    }
    if let Some(label) = p.stopped_at {
        line.push_str(&format!(" stopped_at={label}"));
    }
    line.push_str(&format!(" result={}", verdict.word()));
    line
}

/// Throwaway repositories for the tests that read a tree's crate names
/// (SPEC-20261129-retire-moai-cli-name REQ-5, REQ-6).
#[cfg(test)]
pub(crate) mod name_fixture {
    use std::path::Path;
    use std::process::Command;

    /// The manifest before the rename: two binaries, the second without tests of its own.
    pub(crate) const OLD: &str = "[package]\nname = \"moai-cli\"\nversion = \"0.1.0\"\n\n\
        [[bin]]\nname = \"moai-cli\"\npath = \"src/main.rs\"\n\n\
        [[bin]]\nname = \"moai\"\npath = \"src/bin/moai.rs\"\ntest = false\n";
    /// A manifest after the rename, with the library name left to follow the package.
    pub(crate) const NEW: &str = "[package]\nname = \"moai\"\nversion = \"0.1.0\"\n\n\
        [[bin]]\nname = \"moai\"\npath = \"src/main.rs\"\n";

    fn git(root: &Path, home: &Path, args: &[&str]) -> String {
        let mut cmd = Command::new(crate::program::resolve("git"));
        crate::identity::scrub_git_env(&mut cmd);
        let out = cmd
            .env("HOME", home)
            .env_remove("XDG_CONFIG_HOME")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(root)
            .output()
            .expect("run git");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "git {args:?}: {err}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn put(root: &Path, path: &str, text: &str) {
        let at = root.join(path);
        std::fs::create_dir_all(at.parent().expect("a parent folder")).expect("make the folder");
        std::fs::write(at, text).expect("write the file");
    }

    /// A repository at `<dir>/p` with `manifest` and `files`, and the range of its second commit,
    /// which changes `src/widget.rs`.
    pub(crate) fn repo(manifest: &str, files: &[(&str, &str)]) -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (root, home) = (dir.path().join("p"), dir.path().join("home"));
        std::fs::create_dir_all(&home).expect("make the home");
        std::fs::create_dir_all(&root).expect("make the repository folder");
        git(&root, &home, &["init", "-q"]);
        put(&root, "Cargo.toml", manifest);
        put(&root, "src/lib.rs", "pub mod widget;\n");
        put(&root, "src/main.rs", "fn main() {}\n");
        put(&root, "src/widget.rs", "\n");
        for (path, text) in files {
            put(&root, path, text);
        }
        git(&root, &home, &["add", "-A"]);
        git(&root, &home, &["commit", "-q", "-m", "base"]);
        let base = git(&root, &home, &["rev-parse", "HEAD"]);
        put(&root, "src/widget.rs", "pub fn w() {}\n");
        git(&root, &home, &["commit", "-q", "-a", "-m", "head"]);
        let head = git(&root, &home, &["rev-parse", "HEAD"]);
        (dir, format!("{base}..{head}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`steps_for`] with this repository's names before the rename, so the step expectations
    /// below read as written.
    fn steps(
        sel: &Selection,
        present: &[String],
        range: &str,
        runner: Runner,
        threads: Option<usize>,
    ) -> Vec<Step> {
        let names = Ok(CrateNames {
            package: "moai-cli".to_string(),
            lib: "moai_cli".to_string(),
            bin: Some("moai-cli".to_string()),
        });
        steps_for(&names, sel, present, range, runner, threads, true)
    }

    /// REQ-7 at the step level: without the unit tests a selection of one target plans no
    /// `clippy`, no `--lib` and no `--bin`, and a selection of none plans no test step at all.
    #[test]
    fn steps_without_unit_tests_keep_only_the_selected_targets() {
        let names = Ok(CrateNames {
            package: "moai-cli".to_string(),
            lib: "moai_cli".to_string(),
            bin: Some("moai-cli".to_string()),
        });
        let mut sel = Selection {
            rust: BTreeSet::new(),
            scans: Scans::None,
            areas: Default::default(),
            units: Vec::new(),
            whole: BTreeSet::new(),
            lib_tests: BTreeSet::new(),
        };
        let none = steps_for(&names, &sel, &[], "a...b", Runner::Nextest, None, false);
        let labels: Vec<&str> = none.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["diff_check", "fmt"], "{none:?}");
        sel.rust.insert("one".to_string());
        let one = steps_for(&names, &sel, &[], "a...b", Runner::Nextest, None, false);
        let labels: Vec<&str> = one.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["diff_check", "fmt", "test"], "{one:?}");
        let test = one.iter().find(|s| s.label == "test").unwrap();
        assert!(test.args.iter().any(|a| a == "--test"), "{test:?}");
        assert!(
            !test.args.iter().any(|a| a == "--lib" || a == "--bin"),
            "{test:?}"
        );
        let full = steps_for(&names, &sel, &[], "a...b", Runner::Nextest, None, true);
        let labels: Vec<&str> = full.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["diff_check", "fmt", "clippy", "test"], "{full:?}");
    }

    #[test]
    fn base_from_goes_right_before_the_result_word() {
        let line = "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb clippy=3 stopped_at=clippy result=FAIL";
        let given = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            with_base_from(line.to_string(), Some(given)),
            "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb clippy=3 stopped_at=clippy base_from=0123456789ab result=FAIL"
        );
        assert_eq!(with_base_from(line.to_string(), None), line);
        // A line with no result word is left alone rather than guessed at.
        assert_eq!(with_base_from("x".to_string(), Some(given)), "x");
    }

    #[test]
    fn the_stop_names_the_first_failed_step_by_its_key() {
        let r = |v: &[(&str, i32)]| -> Vec<(String, i32)> {
            v.iter().map(|(l, c)| (l.to_string(), *c)).collect()
        };
        assert_eq!(first_failed(&r(&[])), None);
        assert_eq!(first_failed(&r(&[("fmt", 0), ("clippy", 0)])), None);
        assert_eq!(
            first_failed(&r(&[("bash_n:a.sh", 0), ("bash_n:b.sh", 2), ("fmt", 1)])),
            Some("bash_n".to_string())
        );
        assert_eq!(
            first_failed(&r(&[("fmt", 0), ("clippy", 3)])),
            Some("clippy".to_string())
        );
    }

    #[test]
    fn a_repeated_label_keeps_its_first_failure() {
        let r = vec![
            ("bash_n:a.sh".to_string(), 0),
            ("bash_n:b.sh".to_string(), 2),
            ("bash_n:c.sh".to_string(), 3),
            ("fmt".to_string(), 0),
        ];
        assert_eq!(
            summary_words(&r),
            [("bash_n".to_string(), 2), ("fmt".to_string(), 0)]
        );
    }

    /// SPEC-20261125-check-affected-non-rust AC-7: the last word of the summary line is the
    /// verdict; `summary_line` keeps writing `PASS` and `FAIL` as before.
    #[test]
    fn summary_line_not_run_pass_and_fail() {
        let results = vec![("diff_check".to_string(), 0)];
        let parts = |pass: bool| SummaryParts {
            base: "aaaaaaaaaaaaaaaa",
            head: "bbbbbbbbbbbbbbbb",
            targets: 0,
            scans: "none",
            pick: Pick::Full,
            threads: "4",
            results: &results,
            stopped_at: None,
            pass,
        };
        let head = "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb targets=0 scans=none test-threads=4 diff_check=0";
        assert_eq!(
            summary_line_for(&parts(false), Verdict::NotRun),
            format!("{head} result=not_run")
        );
        assert_eq!(summary_line(&parts(true)), format!("{head} result=PASS"));
        assert_eq!(summary_line(&parts(false)), format!("{head} result=FAIL"));
        assert_eq!(
            summary_line_for(&parts(true), Verdict::Pass),
            summary_line(&parts(true))
        );
    }

    /// SPEC-20261203-check-affected-stale-checkout AC-3: STALE is its own result word, neither
    /// PASS nor FAIL. A stale summary line ends `stopped_at=checkout_moved result=STALE`, and
    /// `with_base_from` still puts `base_from=` right before the final ` result=` word, so the
    /// receipt readers keep parsing the line.
    #[test]
    fn summary_line_checks_stale_as_its_own_result_word() {
        let results = vec![("diff_check".to_string(), 0), ("check".to_string(), 0)];
        let parts = SummaryParts {
            base: "aaaaaaaaaaaaaaaa",
            head: "bbbbbbbbbbbbbbbb",
            targets: 0,
            scans: "none",
            pick: Pick::Full,
            threads: "4",
            results: &results,
            stopped_at: Some("checkout_moved"),
            pass: false,
        };
        let line = summary_line_for(&parts, Verdict::Stale);
        assert_eq!(
            line,
            "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb targets=0 scans=none test-threads=4 diff_check=0 check=0 stopped_at=checkout_moved result=STALE"
        );
        assert_ne!(Verdict::Stale.word(), Verdict::Pass.word());
        assert_ne!(Verdict::Stale.word(), Verdict::Fail.word());
        let given = "0123456789abcdef0123456789abcdef01234567";
        assert!(
            with_base_from(line, Some(given)).ends_with(" base_from=0123456789ab result=STALE"),
            "base_from= must stay right before the result word"
        );
    }

    /// The merge of the non-Rust verdict and the card reasons: a card run writes both words, the
    /// `card_by=` word right after `selection=card` and the verdict last, whatever the verdict.
    #[test]
    fn a_card_line_keeps_its_reasons_for_every_verdict() {
        let results = vec![("diff_check".to_string(), 0)];
        let parts = SummaryParts {
            base: "aaaaaaaaaaaaaaaa",
            head: "bbbbbbbbbbbbbbbb",
            targets: 0,
            scans: "none",
            pick: Pick::Card,
            threads: "4",
            results: &results,
            stopped_at: None,
            pass: false,
        };
        let head = "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb targets=0 scans=none selection=card";
        for (verdict, word) in [
            (Verdict::Pass, "PASS"),
            (Verdict::Fail, "FAIL"),
            (Verdict::NotRun, "not_run"),
            (Verdict::Stale, "STALE"),
        ] {
            assert_eq!(
                summary_line_full(&parts, verdict, Some("area:card")),
                format!(
                    "{head} card_by=area:card card_rule=4 test-threads=4 diff_check=0 result={word}"
                )
            );
            assert_eq!(
                summary_line_full(&parts, verdict, None),
                format!("{head} card_rule=4 test-threads=4 diff_check=0 result={word}")
            );
            assert_eq!(
                summary_line_full(&parts, verdict, None),
                summary_line_for(&parts, verdict)
            );
        }
        assert_eq!(
            summary_line_by(&parts, Some("none")),
            format!("{head} card_by=none card_rule=4 test-threads=4 diff_check=0 result=FAIL")
        );
    }

    /// SPEC-20261213-common-word-cap AC-9 (REQ-9): a card run's line names the selection rule, no
    /// other run's does, and the receipt readers take the word for no step's exit code.
    #[test]
    fn a_card_summary_line_carries_the_rule_word() {
        let head = "b".repeat(40);
        let results = vec![("diff_check".to_string(), 0)];
        let line = |pick, by| {
            let parts = SummaryParts {
                base: "aaaaaaaaaaaaaaaa",
                head: &head,
                targets: 1,
                scans: "none",
                pick,
                threads: "4",
                results: &results,
                stopped_at: None,
                pass: true,
            };
            summary_line_full(&parts, Verdict::Pass, by)
        };
        for by in [Some("area:card"), None] {
            let card = line(Pick::Card, by);
            assert!(card.split(' ').any(|w| w == "card_rule=4"), "{card}");
            let base = crate::card::ready_receipt::passed_run_base(&card, &head, true);
            assert!(base.is_ok(), "{card}: {base:?}");
        }
        for pick in [Pick::Full, Pick::Lane] {
            let other = line(pick, None);
            assert!(!other.contains("card_rule="), "{other}");
        }
    }

    /// SPEC-20261125-check-affected-non-rust REQ-2: a declared check is one heavy `sh -c` step
    /// after the cheap ones, in the declared order; no declared check adds none.
    #[test]
    fn declared_checks_follow_the_cheap_steps_in_their_order() {
        let check = |id: &str, command: &str| CheckEntry {
            id: id.to_string(),
            command: command.to_string(),
        };
        let planned = other_steps(
            &[check("lint", "npm run lint"), check("test", "npm test")],
            &["bin/run.sh".to_string(), "src/a.ts".to_string()],
            "a...b",
        );
        let labels: Vec<&str> = planned.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "diff_check",
                "bash_n:bin/run.sh",
                "check:lint",
                "check:test"
            ]
        );
        assert_eq!(planned[2].program, "sh");
        assert_eq!(planned[2].args, ["-c", "npm run lint"]);
        assert!(planned[2].heavy && planned[3].heavy && !planned[0].heavy && !planned[1].heavy);
        assert_eq!(other_steps(&[], &[], "a...b").len(), 1);
    }

    const AREAS: &str = "# t\n[areas]\ncard = [\"card\"]\nspec = [\"spec\", \"check\"]\nlane = [\"lane\"]\n\n[solo]\nfiles = [\"check_solo\"]\n";

    fn file(name: &str, text: &str) -> TestFile {
        TestFile {
            name: name.to_string(),
            text: text.to_string(),
            ..Default::default()
        }
    }

    fn added(stems: &[&str]) -> Vec<String> {
        stems.iter().map(|s| format!("tests/{s}.rs")).collect()
    }

    #[test]
    fn table_violations_name_each_kind_of_miss() {
        let moved = vec!["lane".to_string()];
        let got = table_violations(
            &added(&["zzfresh_cli", "lane_x", "spec", "check_solo", "card_ok"]),
            &[],
            Some(AREAS),
            None,
            &moved,
        );
        assert_eq!(got.len(), 3, "{got:?}");
        assert!(got[0].starts_with("tests/zzfresh_cli.rs") && got[0].contains("\"zzfresh\""));
        assert!(got[0].contains("tests/areas.toml") && got[0].contains("card, spec, lane"));
        assert!(got[1].contains("moved") && got[1].contains("tests/lane/lane_x.rs"));
        assert!(got[2].contains("area crate `spec`"));
    }

    #[test]
    fn table_violations_pass_a_registered_file_and_skip_an_absent_table() {
        let text = format!("let p = \"{}/x\";", earlier_state_name());
        let tests = [file("zzfresh_cli", &text)];
        let names = added(&["zzfresh_cli"]);
        assert!(table_violations(&names, &tests, None, None, &[]).is_empty());
        assert!(table_violations(&added(&["card_ok"]), &[], Some(AREAS), None, &[]).is_empty());
        // Files in a folder, and paths that are no test file, are not top-level tests.
        let other = vec![
            "tests/lane/zz.rs".to_string(),
            "tests/zz.py".to_string(),
            "src/zz.rs".to_string(),
        ];
        assert!(table_violations(&other, &[], Some(AREAS), Some(""), &[]).is_empty());
    }

    #[test]
    fn table_violations_count_each_state_folder_name_against_its_row() {
        let both = format!(
            "\"{}/a\" \"{}/b\" \"{}/c\"",
            earlier_state_name(),
            new_state_name(),
            new_state_name()
        );
        let tests = [file("check_a", &both)];
        let names = added(&["check_a"]);
        let none = table_violations(&names, &tests, None, Some("# only a comment\n"), &[]);
        assert_eq!(none.len(), 1, "{none:?}");
        assert!(none[0].contains("`tests/check_a.rs\t1\t2`"), "{none:?}");
        let exact = "tests/check_a.rs\t1\t2\n";
        assert!(table_violations(&names, &tests, None, Some(exact), &[]).is_empty());
        let roomy = "tests/check_a.rs\t5\t5\n";
        assert!(table_violations(&names, &tests, None, Some(roomy), &[]).is_empty());
        let low = "tests/check_a.rs\t1\t1\n";
        let got = table_violations(&names, &tests, None, Some(low), &[]);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].contains(" 2 times") && got[0].contains("allows 1"),
            "{got:?}"
        );
        // The earlier name never counts as the new one, and program names count nothing.
        let text = format!("{}-v1 moai-cli x{}", earlier_state_name(), new_state_name());
        assert_eq!(count_state_name(&text, &new_state_name()), 0);
        assert_eq!(count_state_name(&text, &earlier_state_name()), 0);
    }

    /// SPEC-20261125-state-folder-test-helpers REQ-4: the rejection of a new test file that spells
    /// a state folder name names the two `TempHome` helpers.
    #[test]
    fn a_new_test_file_with_a_state_folder_literal_is_told_the_helpers() {
        let text = format!("let p = \"{}/x\";", earlier_state_name());
        let tests = [file("check_helpers", &text)];
        let names = added(&["check_helpers"]);
        let got = table_violations(&names, &tests, None, Some("# none\n"), &[]);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].contains("TempHome::state_dir")
                && got[0].contains("TempHome::make_earlier_state_dir"),
            "{got:?}"
        );
        assert!(got[0].contains("`tests/check_helpers.rs\t1\t0`"), "{got:?}");
    }

    /// Audit N1 of SPEC-20261123-test-area-crates: a module added to a moved area is a test file
    /// the state-folder allow list counts by its longer path, so the step reads it too.
    #[test]
    fn table_violations_read_a_module_added_to_a_moved_area_by_its_longer_path() {
        let text = format!("\"{}/a\" \"{}/b\"", earlier_state_name(), new_state_name());
        let mut module = file("lane_x", &text);
        module.area = Some("lane".to_string());
        let tests = [module];
        let added = vec!["tests/lane/lane_x.rs".to_string()];
        let moved = vec!["lane".to_string()];
        let none = table_violations(&added, &tests, None, Some("# none\n"), &moved);
        assert_eq!(none.len(), 1, "{none:?}");
        assert!(none[0].contains("`tests/lane/lane_x.rs\t1\t1`"), "{none:?}");
        let row = "tests/lane/lane_x.rs\t1\t1\n";
        assert!(table_violations(&added, &tests, None, Some(row), &moved).is_empty());
        // An area that is not moved, and the crate's own main.rs, are no module.
        let other = vec![
            "tests/lane/lane_x.rs".to_string(),
            "tests/lane/main.rs".to_string(),
        ];
        assert!(table_violations(&other, &tests, None, Some("# none\n"), &[]).is_empty());
        assert!(table_violations(&other[1..], &tests, None, Some("# none\n"), &moved).is_empty());
    }

    const MANIFEST: &str = env!("CARGO_MANIFEST_DIR");

    /// Audit B1 on the real files: every module of `tests/card/` that names `crate::common` in
    /// any form is read as a user of it, and a change of `tests/common/mod.rs` selects exactly
    /// those modules. The six that name it by a path alone (`close_check_cli`, `startable_shared`,
    /// `release_suite`, `ledger_forge_only_cli`, `close_step_2903`, `decision_file_cli`) are the
    /// ones the first version of the read missed.
    #[test]
    fn a_change_of_the_common_helper_selects_every_real_card_module_that_names_it() {
        let dir = Path::new(MANIFEST).join("tests/card");
        let tests = read_area_modules(&dir, "card");
        assert!(tests.len() > 100, "{} modules read", tests.len());
        let naming: BTreeSet<&str> = tests
            .iter()
            .filter(|t| t.text.contains("crate::common::") || t.text.contains("use crate::common;"))
            .map(|t| t.name.as_str())
            .collect();
        for six in [
            "close_check_cli",
            "startable_shared",
            "release_suite",
            "ledger_forge_only_cli",
            "close_step_2903",
            "decision_file_cli",
        ] {
            assert!(naming.contains(six), "{six} no longer names the helper");
        }
        let sel = select(&paths(&["tests/common/mod.rs"]), &tests, None, "linux");
        let picked: BTreeSet<&str> = sel.rust.iter().map(String::as_str).collect();
        let missed: Vec<&&str> = naming.difference(&picked).collect();
        assert!(missed.is_empty(), "not selected: {missed:?}");
    }

    /// SPEC-20261124-new-test-file-precheck REQ-8: the repository's own test files, all taken as
    /// added, pass the step: it cannot be stricter than the two repository tests, which pass on
    /// the same tree. A unit test, not a `tests/` file: a test file that walks the tree needs a
    /// row in `tools/repo_scans.json`.
    #[test]
    fn the_repository_tests_pass_the_table_step_as_added_files() {
        let root = Path::new(MANIFEST);
        let mut added = Vec::new();
        let mut tests = Vec::new();
        for entry in std::fs::read_dir(root.join("tests")).unwrap().flatten() {
            let path = entry.path();
            if !path.is_file() || path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            added.push(format!("tests/{name}.rs"));
            tests.push(TestFile {
                text: std::fs::read_to_string(&path).unwrap(),
                name,
                ..Default::default()
            });
        }
        assert!(added.len() > 100, "the scan found {} files", added.len());
        let areas = std::fs::read_to_string(root.join("tests/areas.toml")).unwrap();
        let allow =
            std::fs::read_to_string(root.join("tests/fixtures/state_folder_literals/allow.tsv"))
                .unwrap();
        let moved: Vec<String> = std::fs::read_dir(root.join("tests"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().join("main.rs").is_file())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        let found = table_violations(&added, &tests, Some(&areas), Some(&allow), &moved);
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    /// The facts of a range that changes `changed` and adds `added`, with an allow list that holds
    /// no row: what the step reads of a range, nothing else.
    fn facts_for(changed: &[&str], added: &[&str], tests: Vec<TestFile>, moved: &[&str]) -> Facts {
        Facts {
            root: std::path::PathBuf::from("."),
            base: "a".repeat(40),
            head: "b".repeat(40),
            changed: paths(changed),
            present: paths(changed),
            tests,
            scan_list: None,
            registry: None,
            added: paths(added),
            hunk_literals: BTreeMap::new(),
            areas_text: None,
            allow_text: Some("# none\n".to_string()),
            unreadable: Vec::new(),
            tracked: None,
            moved: paths(moved),
            stack: Stack::Rust,
            stack_note: None,
            detected: Vec::new(),
        }
    }

    /// C-431 (a), the shape of C-607 and C-460 on 2026-11-27: an existing test file that gains a
    /// state folder name is named by the cheap step, before cargo, as a new file would be.
    #[test]
    fn a_changed_test_file_that_gains_a_state_folder_name_is_named_before_cargo() {
        let text = format!("let p = \"{}/x\";", earlier_state_name());
        let facts = facts_for(&["tests/zz_old.rs"], &[], vec![file("zz_old", &text)], &[]);
        let step =
            table_step(&facts).expect("a changed test file that breaks a table plans a step");
        let lines = step.report.expect("an in-process report");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with("tests/zz_old.rs") && lines[0].contains("TempHome::state_dir"),
            "{lines:?}"
        );
    }

    /// C-431 (a), the shape of C-608: a module added alone to a moved area is no top-level file,
    /// yet the allow list counts it by its longer path, so the step must run for it.
    #[test]
    fn a_module_added_alone_to_a_moved_area_plans_the_step() {
        let text = format!("let p = \"{}/x\";", new_state_name());
        let mut module = file("zz_new", &text);
        module.area = Some("lane".to_string());
        let path = "tests/lane/zz_new.rs";
        let facts = facts_for(&[path], &[path], vec![module], &["lane"]);
        let step = table_step(&facts).expect("a module added alone plans the step");
        let lines = step.report.expect("an in-process report");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with(path), "{lines:?}");
    }

    /// C-431 (a), the shape of C-460 and C-607: an existing test file that starts to read a
    /// checked-in file is named by the scan list judge, with the line to add.
    #[test]
    fn a_changed_test_file_that_reads_a_checked_in_file_is_named_by_the_scan() {
        let tests = vec![
            file("zz_read", &rooted("fn t() { let _ = \"docs/a.md\"; }")),
            file("repo_scans_table", EXEMPT_TEXT),
        ];
        let mut facts = facts_for(&["tests/zz_read.rs"], &[], tests, &[]);
        facts.scan_list = Some(SCAN_LIST.to_string());
        facts.tracked = Some(tracked());
        let step = table_step(&facts).expect("a changed reader plans the step");
        let lines = step.report.expect("an in-process report");
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("tests/zz_read.rs") && l.contains("docs/a.md")),
            "{lines:?}"
        );
    }

    /// C-431 (a): a changed test file that breaks nothing plans no step, so the plan, the log and
    /// the summary of every such run stay as they were; an added one still plans it, with the
    /// words it had.
    #[test]
    fn a_clean_changed_test_file_plans_no_step_and_an_added_one_keeps_its_words() {
        let tests = vec![file("zz_clean", "fn t() {}")];
        let changed = facts_for(&["tests/zz_clean.rs"], &[], tests.clone(), &[]);
        assert!(table_step(&changed).is_none());
        let added = facts_for(&["tests/zz_clean.rs"], &["tests/zz_clean.rs"], tests, &[]);
        let step = table_step(&added).expect("an added test file plans the step");
        assert_eq!(step.args[1], "1 added test file(s)");
        assert_eq!(step.report, Some(Vec::new()));
    }

    /// C-431 (a), the shape of C-460's first run (its version of `tests/update_linked_config_files.rs`
    /// gained a `copy_tree` helper with `read_dir(` and the first `CARGO_MANIFEST_DIR` of the file):
    /// an existing test file that begins to walk the tree is named, with the line to add.
    #[test]
    fn a_changed_test_file_that_begins_to_walk_the_tree_is_named_by_the_scan() {
        let body = "fn copy_tree() { let _ = std::fs::read_dir(\".\"); }";
        let tests = vec![
            file("zz_walk", &rooted(body)),
            file("repo_scans_table", EXEMPT_TEXT),
        ];
        let mut facts = facts_for(&["tests/zz_walk.rs"], &[], tests, &[]);
        facts.scan_list = Some(SCAN_LIST.to_string());
        facts.tracked = Some(tracked());
        let lines = table_step(&facts)
            .expect("a changed walker plans the step")
            .report
            .expect("an in-process report");
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("tests/zz_walk.rs") && l.contains("walks the tree")),
            "{lines:?}"
        );
    }

    /// C-431 (a), no false positive: every `tests/**/*.rs` file of this checkout taken as changed,
    /// modules of the moved areas included, plans no miss, so a lane that edits any of them passes
    /// the cheap step. The two older repository tests read only the top-level files.
    #[test]
    fn the_repository_test_files_all_taken_as_changed_plan_no_miss() {
        let root = Path::new(MANIFEST);
        let mut facts = read_facts(root, "HEAD..HEAD").expect("read the facts of this checkout");
        let listed = git(root, &["ls-files", "-z"]).expect("git ls-files");
        let tracked: Vec<String> = listed
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect();
        facts.present = tracked
            .iter()
            .filter(|p| p.starts_with("tests/") && p.ends_with(".rs"))
            .cloned()
            .collect();
        facts.tracked = Some(tracked);
        let judged = judged_test_paths(&facts.present, &facts.moved);
        assert!(judged.len() > 100, "the scan found {} files", judged.len());
        assert!(
            judged.iter().any(|p| p.matches('/').count() == 2),
            "no module of a moved area was judged"
        );
        let lines = table_step(&facts)
            .and_then(|s| s.report)
            .unwrap_or_default();
        assert!(lines.is_empty(), "{}", lines.join("\n"));
    }

    /// C-431 (a): the files the step judges are the changed top-level test files and the modules of
    /// a moved area, and nothing else: not the area's `main.rs`, not a deeper folder, not another
    /// folder, not a file that is no Rust source.
    #[test]
    fn judged_test_paths_take_top_level_files_and_modules_of_moved_areas_only() {
        let present = paths(&[
            "tests/a.rs",
            "tests/lane/x.rs",
            "tests/lane/main.rs",
            "tests/lane/deep/z.rs",
            "tests/other/y.rs",
            "tests/data.json",
            "src/a.rs",
        ]);
        let got = judged_test_paths(&present, &paths(&["lane"]));
        assert_eq!(got, paths(&["tests/a.rs", "tests/lane/x.rs"]));
        assert!(judged_test_paths(&[], &paths(&["lane"])).is_empty());
    }

    // REQ-9's guidance test retired with SPEC-20261202-internal-docs-private: it pinned the
    // registration guidance as written in `docs/design-review/appendix/operations/check.md`
    // and `docs/lane-rules.md`, which leave the public tree; a public-repo test may not open
    // them (REQ-5, REQ-6).
    const SCAN_LIST: &str = r#"{"scans":[
      {"id":"walk-listed","tests":["tests/zz_listed_walk.rs::t"],
       "checks":["cargo test --offline --locked --test zz_listed_walk"],
       "rules":["tests/zz_listed_walk.rs"],"scope":[{"prefix":"docs/"}]},
      {"id":"reads-docs","always":true,"tests":["tests/zz_ok_reader.rs::t"],
       "checks":["cargo test --offline --locked --test zz_ok_reader"],
       "rules":["tests/zz_ok_reader.rs"],"scope":[{"prefix":"docs/","suffixes":[".md"]}]},
      {"id":"reads-nocheck","always":true,"tests":["tests/zz_nocheck.rs::t"],
       "checks":["cargo test --offline --locked --test other"],
       "rules":["tests/zz_nocheck.rs"],"scope":[{"prefix":"docs/"}]}
    ]}"#;

    /// The three exemption lists as `tests/repo_scans_table.rs` spells them, with a comment line
    /// that looks like a row and a reason that holds escaped quotes.
    const EXEMPT_TEXT: &str = "\
// (\"tests/zz_comment.rs\", \"not a row\")
const EXEMPT: &[(&str, &str)] = &[
    // (\"tests/zz_comment.rs\", \"not a row either\"),
    (\"tests/zz_walk_exempt.rs\", \"walks a \\\"temporary\\\" folder\"),
];
const INCLUDE_STR_EXEMPT: &[(&str, &str)] = &[
    (\"tests/zz_inc_exempt.rs\", \"reads a fixture\"),
];
const FILE_READ_EXEMPT: &[(&str, &[&str], &str)] = &[
    (
        \"tests/zz_read_exempt.rs\",
        &[\"docs/a.md\", \"src/lib.rs\"],
        \"writes them into the temporary project\",
    ),
    (\"tests/zz_read_whole.rs\", &[], \"names paths of the project it builds\"),
];
";

    fn tracked() -> Vec<String> {
        paths(&["docs/a.md", "docs/a.txt", "src/lib.rs"])
    }

    /// A test file that names the repository root and carries `body`.
    fn rooted(body: &str) -> String {
        format!("const M: &str = env!(\"CARGO_MANIFEST_DIR\");\n{body}\n")
    }

    fn violations(
        files: &[(&str, String)],
        list: Option<&str>,
        tracked: Option<&[String]>,
    ) -> Vec<String> {
        let mut tests: Vec<TestFile> = files.iter().map(|(n, t)| file(n, t)).collect();
        tests.push(file("repo_scans_table", EXEMPT_TEXT));
        let names: Vec<&str> = files.iter().map(|(n, _)| *n).collect();
        scan_violations(&added(&names), &tests, list, tracked)
    }

    fn line_for<'a>(got: &'a [String], name: &str) -> &'a str {
        got.iter()
            .find(|l| l.starts_with(&format!("tests/{name}.rs")))
            .unwrap_or_else(|| panic!("no line for {name}: {got:?}"))
    }

    #[test]
    fn scan_violations_name_each_kind_of_miss() {
        let files = [
            (
                "zz_walk",
                rooted("fn t() { let _ = std::fs::read_dir(\".\"); }"),
            ),
            (
                "zz_inc",
                "const A: &str = include_str!(\"../src/zz_new_table.rs\");".to_string(),
            ),
            (
                "zz_incb",
                "const A: &[u8] = include_bytes!(\"../docs/a.md\");".to_string(),
            ),
            ("zz_read", rooted("fn t() { let _ = \"docs/a.md\"; }")),
            // The scan names this file, but its scope covers only `.md` files.
            ("zz_ok_reader", rooted("fn t() { let _ = \"docs/a.txt\"; }")),
            (
                "zz_listed_walk",
                rooted("fn t() { let _ = \"docs/a.md\"; }"),
            ),
            ("zz_plain", "fn t() {}".to_string()),
        ];
        let got = violations(&files, Some(SCAN_LIST), Some(&tracked()));
        let walk = line_for(&got, "zz_walk");
        assert!(
            walk.contains("tools/repo_scans.json") && walk.contains("EXEMPT"),
            "{walk}"
        );
        let inc = line_for(&got, "zz_inc");
        assert!(
            inc.contains("src/zz_new_table.rs") && inc.contains("INCLUDE_STR_EXEMPT"),
            "{inc}"
        );
        let incb = line_for(&got, "zz_incb");
        assert!(
            incb.contains("docs/a.md") && incb.contains("include_bytes!"),
            "{incb}"
        );
        let read = line_for(&got, "zz_read");
        assert!(
            read.contains("docs/a.md") && read.contains("FILE_READ_EXEMPT"),
            "{read}"
        );
        let suffix = line_for(&got, "zz_ok_reader");
        assert!(suffix.contains("docs/a.txt"), "{suffix}");
        // A scan without `always` claims no coverage, whatever it names and holds in its scope.
        let plain_scan = line_for(&got, "zz_listed_walk");
        assert!(plain_scan.contains("docs/a.md"), "{plain_scan}");
        // One line per miss and none for the plain file.
        assert_eq!(got.len(), 6, "{got:?}");
    }

    #[test]
    fn scan_violations_pass_a_registered_or_exempt_file_and_skip_what_is_absent() {
        let files = [
            ("zz_listed_walk", rooted("fn t() { let _ = std::fs::read_dir(\".\"); }")),
            ("zz_ok_reader", rooted("fn t() { let _ = \"docs/a.md\"; }")),
            ("zz_walk_exempt", rooted("fn t() { let _ = std::fs::read_dir(\".\"); }")),
            (
                "zz_inc_exempt",
                "const A: &str = include_str!(\"../src/zz_new_table.rs\");".to_string(),
            ),
            ("zz_read_exempt", rooted("fn t() { let _ = \"docs/a.md\"; let _ = \"src/lib.rs\"; }")),
            ("zz_read_whole", rooted("fn t() { let _ = \"docs/a.md\"; let _ = \"src/lib.rs\"; }")),
            // `tests/` is no file outside `tests/`, and a literal that is no tracked path is no read.
            (
                "zz_inside",
                rooted("const A: &str = include_str!(\"fixtures/x.txt\"); fn t() { let _ = \"docs/none.md\"; }"),
            ),
        ];
        let got = violations(&files, Some(SCAN_LIST), Some(&tracked()));
        assert!(got.is_empty(), "{got:?}");
        // An absent scan list is skipped as a whole (the repository has no such table).
        let bare = [(
            "zz_walk",
            rooted("fn t() { let _ = std::fs::read_dir(\".\"); }"),
        )];
        assert!(violations(&bare, None, Some(&tracked())).is_empty());
        // Folders, other suffixes and paths outside `tests/` are no top-level test files.
        let other = paths(&["tests/lane/zz.rs", "tests/zz.py", "src/zz.rs"]);
        let tests = [file(
            "zz",
            &rooted("fn t() { let _ = std::fs::read_dir(\".\"); }"),
        )];
        assert!(scan_violations(&other, &tests, Some(SCAN_LIST), Some(&tracked())).is_empty());
    }

    #[test]
    fn scan_violations_read_the_three_exemption_lists() {
        // Each list keeps out only its own rule: a walking file is not kept out by the reader
        // lists, a reader of a path the row does not name is not kept out, and a comment is no row.
        let files = [
            (
                "zz_comment",
                rooted("fn t() { let _ = std::fs::read_dir(\".\"); }"),
            ),
            (
                "zz_inc_exempt_wrong",
                "const A: &str = include_str!(\"../docs/a.md\");".to_string(),
            ),
            (
                "zz_read_exempt_more",
                rooted("fn t() { let _ = \"docs/a.md\"; }"),
            ),
            // Listed in `EXEMPT` only: reading is not walking.
            (
                "zz_walk_exempt",
                rooted("fn t() { let _ = \"docs/a.md\"; }"),
            ),
            // Listed in `FILE_READ_EXEMPT` only: walking is not reading.
            (
                "zz_read_exempt",
                rooted("fn t() { let _ = std::fs::read_dir(\".\"); }"),
            ),
        ];
        let got = violations(&files, Some(SCAN_LIST), Some(&tracked()));
        assert_eq!(got.len(), 5, "{got:?}");
        assert!(line_for(&got, "zz_comment").contains("EXEMPT"));
        // A row of `FILE_READ_EXEMPT` names its paths: `tests/zz_read_exempt.rs` is kept out for
        // `docs/a.md` and `src/lib.rs` only.
        let more = [(
            "zz_read_exempt",
            rooted("fn t() { let _ = \"docs/a.md\"; let _ = \"docs/a.txt\"; }"),
        )];
        let got = violations(&more, Some(SCAN_LIST), Some(&tracked()));
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("docs/a.txt"), "{got:?}");
        // No exemption text at all: every walking file is a violation.
        let tests = [file(
            "zz_walk_exempt",
            &rooted("fn t() { let _ = std::fs::read_dir(\".\"); }"),
        )];
        let got = scan_violations(
            &added(&["zz_walk_exempt"]),
            &tests,
            Some(SCAN_LIST),
            Some(&tracked()),
        );
        assert_eq!(got.len(), 1, "{got:?}");
    }

    #[test]
    fn scan_violations_name_a_rule_file_without_its_test_check() {
        let files = [
            ("zz_nocheck", rooted("fn t() { let _ = \"docs/a.md\"; }")),
            ("zz_ok_reader", "fn t() {}".to_string()),
        ];
        let got = violations(&files, Some(SCAN_LIST), Some(&tracked()));
        // The line starts with the scan, as the line of `tests/repo_scans_table.rs` does.
        let line = got
            .iter()
            .find(|l| l.starts_with("reads-nocheck: tests/zz_nocheck.rs"))
            .unwrap_or_else(|| panic!("no line for the scan: {got:?}"));
        assert!(line.contains("--test zz_nocheck"), "{line}");
        // The scan that names `zz_ok_reader` runs it: no line. `zz_nocheck` is a reader the scan
        // names, so it has no coverage line either, only the missing check.
        assert_eq!(got.len(), 1, "{got:?}");
    }

    #[test]
    fn scan_violations_say_when_the_tracked_files_are_unknown() {
        let files = [("zz_read", rooted("fn t() { let _ = \"docs/a.md\"; }"))];
        let got = violations(&files, Some(SCAN_LIST), None);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].contains("tests/zz_read.rs") && got[0].contains("git ls-files"),
            "{got:?}"
        );
        // Nothing that spells the root needs the tracked files.
        let plain = [("zz_plain", "fn t() {}".to_string())];
        assert!(violations(&plain, Some(SCAN_LIST), None).is_empty());
    }

    /// SPEC REQ-8: the repository's own test files, all taken as added, pass the scan step: it
    /// cannot be stricter than `tests/repo_scans_table.rs`, which passes on the same tree.
    #[test]
    fn the_repository_tests_pass_the_scan_step_as_added_files() {
        let root = Path::new(MANIFEST);
        let mut added = Vec::new();
        let mut tests = Vec::new();
        for entry in std::fs::read_dir(root.join("tests")).unwrap().flatten() {
            let path = entry.path();
            if !path.is_file() || path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            added.push(format!("tests/{name}.rs"));
            tests.push(TestFile {
                text: std::fs::read_to_string(&path).unwrap(),
                name,
                ..Default::default()
            });
        }
        assert!(added.len() > 100, "the scan found {} files", added.len());
        let list = std::fs::read_to_string(root.join("tools/repo_scans.json")).unwrap();
        // A list that no longer parses makes `scan_violations` answer nothing, which would pass
        // this test empty (audit N1 of C-431).
        assert!(
            scan_entries(&list).is_some(),
            "tools/repo_scans.json does not parse as a scan list"
        );
        let listed = git(root, &["ls-files", "-z"]).expect("git ls-files");
        let tracked: Vec<String> = listed
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect();
        let found = scan_violations(&added, &tests, Some(&list), Some(&tracked));
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    fn rust(name: &str, modules: &[&str], os: &[&str]) -> TestFile {
        TestFile {
            name: name.to_string(),
            modules: modules.iter().map(|s| s.to_string()).collect(),
            os: os.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    fn paths(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    const SCANS: &str = r#"{"about":"x","scans":[
        {"id":"a","checks":["cargo test --offline --locked --test home_isolation_scan",
                            "python3 -m unittest tests.repo_scans_test"]},
        {"id":"b","checks":["cargo test --offline --locked --lib state_dir"]}]}"#;

    #[test]
    fn an_area_is_the_file_the_folder_or_the_operation() {
        assert_eq!(
            area("src/update_models.rs").as_deref(),
            Some("update_models")
        );
        assert_eq!(area("src/card/inbox.rs").as_deref(), Some("card"));
        assert_eq!(
            area("src/ops/reports_move_plan.rs").as_deref(),
            Some("reports_move_plan")
        );
        assert_eq!(area("src/ops/check-tree.rs").as_deref(), Some("check_tree"));
        assert_eq!(area("tests/a.rs"), None);
        assert_eq!(area("Cargo.toml"), None);
    }

    #[test]
    fn the_first_word_matches_whole_words_only() {
        assert!(same_first_word("update", "update"));
        assert!(same_first_word("update_cli", "update"));
        assert!(!same_first_word("updates", "update"));
        assert!(!same_first_word("go", "gogo"));
    }

    #[test]
    fn the_misses_of_the_integration_day_are_selected() {
        let tests = [
            rust("update_command_cli", &[], &[]),
            rust("update_tux_golden", &[], &[]),
            rust("bundle_body_cli", &[], &[]),
            rust("home_isolation_scan", &[], &[]),
        ];
        let sel = select(
            &paths(&["src/update_models.rs"]),
            &tests,
            Some(SCANS),
            "macos",
        );
        assert!(sel.rust.contains("update_command_cli"));
        assert!(sel.rust.contains("update_tux_golden"));
        assert!(sel.rust.contains("home_isolation_scan"));
        assert!(!sel.rust.contains("bundle_body_cli"));
        // The `unittest` check of the scan list names no target: only the one `--test` counts.
        assert_eq!(sel.scans, Scans::Listed(1));
    }

    /// SPEC-20261123-rust-scans-before-ready REQ-3: a Python test module is neither a test file
    /// of the project nor a target, whatever changed: a changed module, a changed fixture and a
    /// source file whose area has a module of the same name select nothing of it.
    #[test]
    fn no_python_module_is_selected_or_read_as_a_test() {
        let tests = [rust("update_cli", &[], &[])];
        let by = |p: &[&str]| select(&paths(p), &tests, Some(SCANS), "linux");
        let changed = by(&[
            "tests/update_tux_tty_test.py",
            "tests/repo_scans_test.py",
            "tools/source_manifest.py",
        ]);
        assert_eq!(
            changed.rust,
            ["home_isolation_scan".to_string()].into(),
            "only the scan list's own cargo target is selected: {changed:?}"
        );
        // A `unittest` word of the scan list is not a target either.
        let named: BTreeSet<String> = scan_entries(SCANS)
            .unwrap()
            .into_iter()
            .flat_map(|e| e.targets)
            .collect();
        assert_eq!(named, ["home_isolation_scan".to_string()].into());
    }

    #[test]
    fn a_changed_test_a_fixture_and_a_helper_select_their_targets() {
        let tests = [
            rust("help_layout", &[], &[]),
            rust("card_cli", &["common"], &[]),
            rust("bundle_cli", &["common"], &[]),
            rust("solo_cli", &[], &[]),
        ];
        let by = |p: &[&str]| select(&paths(p), &tests, None, "linux");
        assert_eq!(
            by(&["tests/solo_cli.rs"]).rust,
            ["solo_cli".to_string()].into()
        );
        assert_eq!(
            by(&["tests/fixtures/help/all.txt"]).rust,
            ["help_layout".to_string()].into()
        );
        let helper = by(&["tests/common/mod.rs"]).rust;
        assert!(helper.contains("card_cli") && helper.contains("bundle_cli"));
        assert!(!helper.contains("solo_cli"));
        assert!(by(&["README.md"]).rust.is_empty());
    }

    #[test]
    fn the_host_os_targets_are_selected_whatever_changed() {
        let tests = [
            rust("mac_only", &[], &["macos"]),
            rust("lin_only", &[], &["linux"]),
        ];
        let sel = select(&paths(&["README.md"]), &tests, None, "macos");
        assert_eq!(sel.rust, ["mac_only".to_string()].into());
    }

    #[test]
    fn a_list_that_cannot_be_read_selects_every_test() {
        let tests = [rust("a_cli", &[], &[]), rust("b_cli", &[], &[])];
        let sel = select(&paths(&["README.md"]), &tests, Some("{not json"), "linux");
        assert_eq!(sel.scans, Scans::Unreadable);
        assert!(sel.rust.contains("a_cli") && sel.rust.contains("b_cli"));
        let none = select(&paths(&["README.md"]), &tests, None, "linux");
        assert_eq!(none.scans, Scans::None);
        assert!(none.rust.is_empty());
    }

    #[test]
    fn modules_and_operating_systems_are_read_from_the_text() {
        assert_eq!(
            declared_mods("mod common;\n  pub mod fx;\n// mod no;\nfn f() {}"),
            ["common", "fx"]
        );
        assert_eq!(
            os_names("#[cfg(target_os = \"macos\")]\n#[cfg(all(unix, target_os=\"linux\"))]\n#[cfg(target_os = \"macos\")]"),
            ["macos", "linux"]
        );
        assert!(os_names("let target_os = 1;").is_empty());
        // A comment after the line, an attribute before it and a restricted `pub` still declare it.
        assert_eq!(
            declared_mods(
                "mod a; // shared\n#[macro_use] mod b;\npub(crate) mod c;\n#[path = \"x.rs\"]\nmod d;\nmod e { }\nlet mod_x = 1;"
            ),
            ["a", "b", "c", "d"]
        );
    }

    /// SPEC-20261122-check-affected-one-slot REQ-3: the library, binary and selected target tests
    /// are one `test` step, run by nextest or by one `cargo test`.
    #[test]
    fn the_steps_always_hold_lib_bins_and_the_fixed_checks() {
        let sel = select(&paths(&["README.md"]), &[], None, "linux");
        let planned = steps(&sel, &[], "a...b", Runner::Nextest, None);
        let labels: Vec<&str> = planned.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["diff_check", "fmt", "clippy", "test"]);
        assert!(planned
            .iter()
            .filter(|s| s.program == "cargo" && s.label != "fmt")
            .all(|s| s.heavy));
        let test = |runner: Runner, sel: &Selection| -> Vec<String> {
            steps(sel, &[], "a...b", runner, None)
                .into_iter()
                .find(|s| s.label == "test")
                .unwrap()
                .args
        };
        assert_eq!(
            test(Runner::Nextest, &sel),
            [
                "nextest",
                "run",
                "--locked",
                "--offline",
                "--no-fail-fast",
                "--lib",
                "--bin",
                "moai-cli"
            ]
        );
        let targets = select(
            &paths(&["src/update_models.rs"]),
            &[rust("update_cli", &[], &[]), rust("update_x", &[], &[])],
            None,
            "linux",
        );
        assert_eq!(
            test(Runner::CargoTest, &targets),
            [
                "test",
                "--locked",
                "--offline",
                "--no-fail-fast",
                "--lib",
                "--bin",
                "moai-cli",
                "--test",
                "update_cli",
                "--test",
                "update_x"
            ]
        );
        let planned = steps(&targets, &[], "a...b", Runner::CargoTest, None);
        let labels: Vec<&str> = planned.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["diff_check", "fmt", "clippy", "test"]);
        // D-5: no step selects every binary's harness.
        for runner in [Runner::Nextest, Runner::CargoTest] {
            for sel in [&sel, &targets] {
                assert!(!test(runner, sel).iter().any(|a| a == "--bins"));
            }
        }
    }

    /// SPEC-20261120-test-parallelism-cap REQ-1: the cap goes onto the `test` step only —
    /// `-j <n>` right after `run` for nextest, `RUST_TEST_THREADS` for libtest — and nowhere else.
    #[test]
    fn the_thread_cap_goes_onto_the_test_step_alone() {
        let sel = select(&paths(&["README.md"]), &[], None, "linux");
        let planned = steps(&sel, &[], "a...b", Runner::Nextest, Some(3));
        for s in &planned {
            let capped = s.args.iter().any(|a| a == "-j");
            assert_eq!(capped, s.label == "test", "{}: {:?}", s.label, s.args);
            assert!(s.env.is_empty(), "{}: {:?}", s.label, s.env);
        }
        let test = planned.iter().find(|s| s.label == "test").unwrap();
        assert_eq!(
            test.args[..5],
            ["nextest", "run", "-j", "3", "--locked"],
            "{:?}",
            test.args
        );

        let planned = steps(&sel, &[], "a...b", Runner::CargoTest, Some(3));
        for s in &planned {
            let capped = s
                .env
                .contains(&("RUST_TEST_THREADS".to_string(), "3".to_string()));
            assert_eq!(capped, s.label == "test", "{}: {:?}", s.label, s.env);
            assert!(
                !s.args.iter().any(|a| a == "-j"),
                "{}: {:?}",
                s.label,
                s.args
            );
        }
        // `None` (the caller's own knob, or no cap asked) adds nothing, to either runner.
        for runner in [Runner::Nextest, Runner::CargoTest] {
            for s in steps(&sel, &[], "a...b", runner, None) {
                assert!(s.env.is_empty() && !s.args.iter().any(|a| a == "-j"));
            }
        }
    }

    /// SPEC-20261123-check-precise-selection REQ-3: a sub-module is named whole, by a path or as
    /// an item of a group, never by a longer name or another path's tail.
    #[test]
    fn a_common_sub_module_is_named_by_whole_identifiers_only() {
        assert!(names_common_sub("use common::git::g;", "git"));
        assert!(names_common_sub("crate::common::home::h()", "home"));
        assert!(names_common_sub(
            "use common::{cli, git::{a, b}, home};",
            "home"
        ));
        assert!(names_common_sub("use common::{cli,\n    git::g};", "git"));
        assert!(!names_common_sub("use common::home_x::h;", "home"));
        assert!(!names_common_sub("use common::{git::{home, b}};", "home"));
        assert!(!names_common_sub("use mycommon::home::h;", "home"));
        assert!(!names_common_sub("let common = home::h();", "home"));
    }

    fn pinned(name: &str, text: &str, modules: &[&str], os: &[&str]) -> TestFile {
        TestFile {
            text: text.to_string(),
            ..rust(name, modules, os)
        }
    }

    /// REQ-2/REQ-4/REQ-6 beside the command's own fixtures: the lane set of a library call is a
    /// subset of the full set, and the text pin joins both.
    #[test]
    fn the_lane_set_is_inside_the_full_set_and_the_text_pin_joins_both() {
        let tests = [
            pinned("page_cli", "\"docs/a.md\"", &[], &[]),
            pinned("mac_only", "", &[], &[host_os()]),
            pinned("scan_a", "", &[], &[]),
        ];
        let list = r#"{"scans":[{"checks":["cargo test --test scan_a"]}]}"#;
        let changed = paths(&["docs/a.md"]);
        let full = select_pick(Pick::Full, &changed, &tests, Some(list), host_os());
        let lane = select_pick(Pick::Lane, &changed, &tests, Some(list), host_os());
        assert!(lane.rust.is_subset(&full.rust), "{lane:?} {full:?}");
        assert_eq!(lane.rust, ["page_cli".to_string()].into());
        assert_eq!(
            full.rust,
            ["mac_only", "page_cli", "scan_a"].map(String::from).into()
        );
        assert_eq!(select(&changed, &tests, Some(list), host_os()), full);
    }

    /// C-1001: tests read a skill document through `skills/moai` joined with the path inside the
    /// package, so the full repository path never appears in them. The tail names the document:
    /// the lane set, the full set and the card set all pick the tests that hold it, and a tail
    /// that only looks like it (another document, a line the declaration rule owns) picks none.
    #[test]
    fn a_skill_document_is_named_by_its_path_inside_the_package() {
        let tests = [
            pinned(
                "handshake",
                "fn package(rel: &str) -> String { read(Path::new(\"skills/moai\").join(rel)) }\nconst FLOW: &str = \"references/flows/next-flow.md\";",
                &[],
                &[],
            ),
            pinned("other_doc", "const D: &str = \"references/flows/other.md\";", &[], &[]),
            pinned(
                "declared",
                "// check-affected: when-changed references/flows/next-flow.md",
                &[],
                &[],
            ),
            pinned("entry", "const E: &str = \"SKILL.md\";", &[], &[]),
        ];
        let changed = paths(&["skills/moai/references/flows/next-flow.md"]);
        for pick in [Pick::Lane, Pick::Full] {
            let sel = select_pick(pick, &changed, &tests, None, "linux");
            assert!(sel.rust.contains("handshake"), "{pick:?}: {sel:?}");
            assert!(!sel.rust.contains("other_doc"), "{pick:?}: {sel:?}");
            assert!(!sel.rust.contains("entry"), "{pick:?}: {sel:?}");
            assert!(!sel.rust.contains("declared"), "{pick:?}: {sel:?}");
        }
        let card = select_card(&changed, &tests, &BTreeMap::new(), None, None, "linux");
        assert!(card.selection.rust.contains("handshake"), "{card:?}");
        assert!(!card.selection.rust.contains("other_doc"), "{card:?}");
        assert!(
            card.wide.is_none(),
            "a document change stays narrow: {card:?}"
        );
        // A file directly under the package folder has no folder in its tail: the whole
        // repository path is the only name that counts.
        assert_eq!(package_tail("skills/moai/SKILL.md"), None);
        assert_eq!(
            package_tail("skills/moai/workflows/agent.md"),
            Some("workflows/agent.md")
        );
        assert_eq!(package_tail("docs/a.md"), None);
        let entry = select_pick(
            Pick::Lane,
            &paths(&["skills/moai/SKILL.md"]),
            &tests,
            None,
            "linux",
        );
        assert!(!entry.rust.contains("entry"), "{entry:?}");
    }

    /// SPEC-20261217-check-tool-rules REQ-1, REQ-2: a changed hunk's string literal that a
    /// test's own text pins joins the card set with a `pins:` reason naming the changed file;
    /// without the literals the answer is exactly the other rules' answer, so the rule only
    /// ever adds.
    #[test]
    fn a_hunk_literal_a_test_pins_joins_the_card_set() {
        let tests = [
            pinned(
                "wording_pin",
                "const S: &str = \"the credential looks unusual here\";",
                &[],
                &[],
            ),
            pinned(
                "other",
                "const O: &str = \"unrelated wording entirely\";",
                &[],
                &[],
            ),
        ];
        let changed = paths(&["src/claude.rs"]);
        let mut lits: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        lits.insert(
            "src/claude.rs".to_string(),
            ["the credential looks unusual here".to_string()].into(),
        );
        let card = select_card(&changed, &tests, &lits, None, None, "linux");
        assert!(card.selection.rust.contains("wording_pin"), "{card:?}");
        assert!(!card.selection.rust.contains("other"), "{card:?}");
        let by = card
            .picks
            .iter()
            .find(|(p, _)| p == "src/claude.rs")
            .map(|(_, by)| by.clone())
            .unwrap_or_default();
        assert!(
            by.iter().any(|r| r == "pins:src/claude.rs"),
            "the reason must name the changed file: {by:?}"
        );
        let plain = select_card(&changed, &tests, &BTreeMap::new(), None, None, "linux");
        assert!(!plain.selection.rust.contains("wording_pin"), "{plain:?}");
        assert!(
            plain
                .picks
                .iter()
                .all(|(_, by)| { !by.iter().any(|r| r.starts_with("pins:")) }),
            "no pick carries a pins: reason without the literals: {plain:?}"
        );
    }

    /// C-456: the managed-block text of `src/agents.rs` is pinned by two tests whose names do not
    /// start with `agents`, so the area rule alone misses them (the red tip of 2026-11-24). The
    /// repository's own scan list picks them for that file, in the lane set and in the full set,
    /// and the lane set stays narrow for a change that cannot move the text.
    #[test]
    fn a_change_to_the_managed_block_source_selects_the_two_tests_that_pin_its_text() {
        let list = std::fs::read_to_string(Path::new(MANIFEST).join("tools/repo_scans.json"))
            .expect("the repository's scan list");
        let tests = [
            rust("agents_home_cli", &[], &[]),
            rust("language_setting", &[], &[]),
            rust("language_three_questions", &[], &[]),
            rust("card_cli", &[], &[]),
        ];
        for pick in [Pick::Lane, Pick::Full] {
            let sel = select_pick(
                pick,
                &paths(&["src/agents.rs"]),
                &tests,
                Some(&list),
                "linux",
            );
            for name in ["language_setting", "language_three_questions"] {
                assert!(sel.rust.contains(name), "{pick:?} missed {name}: {sel:?}");
            }
            assert!(sel.rust.contains("agents_home_cli"), "{pick:?}: {sel:?}");
        }
        let other = select_pick(
            Pick::Lane,
            &paths(&["src/card.rs"]),
            &tests,
            Some(&list),
            "linux",
        );
        assert!(!other.rust.contains("language_setting"), "{other:?}");
    }

    /// REQ-1: the cap is 4 until the slots' `limits.json` can carry a value of its own.
    #[test]
    fn the_default_cap_is_four() {
        assert_eq!(crate::heavy_slot::DEFAULT_TEST_THREADS, 4);
        assert_eq!(crate::heavy_slot::parallelism(16, 3).test_threads, 4);
    }

    /// The cap of the test step is the saved value when `resources.json` holds one; a file that
    /// cannot be used leaves the default and brings the one line that says so.
    #[test]
    fn res_ac8_the_cap_is_the_saved_value_or_the_default_with_a_line_for_a_bad_file() {
        use crate::resource_defaults::SavedThreads::{Absent, Saved, Unusable};
        let default = crate::heavy_slot::DEFAULT_TEST_THREADS;
        assert_eq!(test_threads_for(Saved(2), default), (2, None));
        assert_eq!(test_threads_for(Saved(9), default), (9, None));
        assert_eq!(test_threads_for(Saved(default), default), (default, None));
        assert_eq!(test_threads_for(Absent, default), (default, None));
        let (n, line) = test_threads_for(Unusable("x: not a JSON object".into()), default);
        assert_eq!(n, default);
        let line = line.expect("a file that cannot be used is said");
        assert!(line.contains("not used") && line.contains("not a JSON object"));
        assert!(!line.contains(" exited "), "{line}");
    }

    /// REQ-1: the caller's own knob is kept — nextest's for nextest, libtest's for `cargo test`,
    /// and an empty value counts as not set.
    #[test]
    fn a_caller_set_knob_is_seen_for_its_own_runner_only() {
        let env = |k: &str, v: &str| {
            let (k, v) = (k.to_string(), std::ffi::OsString::from(v));
            move |q: &str| (q == k).then(|| v.clone())
        };
        assert_eq!(
            caller_threads(Runner::CargoTest, env("RUST_TEST_THREADS", "8")),
            Some("8".to_string())
        );
        assert_eq!(
            caller_threads(Runner::Nextest, env("NEXTEST_TEST_THREADS", "num-cpus")),
            Some("num-cpus".to_string())
        );
        assert_eq!(
            caller_threads(Runner::Nextest, env("RUST_TEST_THREADS", "8")),
            None
        );
        assert_eq!(
            caller_threads(Runner::CargoTest, env("NEXTEST_TEST_THREADS", "8")),
            None
        );
        assert_eq!(
            caller_threads(Runner::CargoTest, env("RUST_TEST_THREADS", "")),
            None
        );
        assert_eq!(caller_threads(Runner::CargoTest, |_| None), None);
    }

    /// REQ-6: the logical CPUs shared out over the slots, never under 2.
    #[test]
    fn the_default_jobs_share_the_cpus_over_the_slots_and_never_go_under_two() {
        for (cpus, slots, jobs) in [
            (16, 3, 5),
            (16, 4, 4),
            (6, 3, 2),
            (5, 3, 2),
            (9, 3, 3),
            (8, 3, 2),
            (1, 1, 2),
            (2, 1, 2),
            (3, 1, 3),
            (16, 0, 16),
        ] {
            assert_eq!(
                crate::heavy_slot::parallelism(cpus, slots).build_jobs,
                jobs,
                "{cpus} / {slots}"
            );
        }
    }

    #[test]
    fn changed_operation_files_and_scripts_get_their_own_checks() {
        let sel = select(
            &paths(&["src/ops/x.rs", "tools/a.sh"]),
            &[rust("x_cli", &[], &[])],
            None,
            "linux",
        );
        let present = paths(&["src/ops/x.rs", "tools/a.sh"]);
        let planned = steps(&sel, &present, "a...b", Runner::Nextest, None);
        let ops = planned.iter().find(|s| s.label == "ops_rustfmt").unwrap();
        assert_eq!(ops.args, ["--edition", "2021", "--check", "src/ops/x.rs"]);
        assert!(planned.iter().any(|s| s.label == "bash_n:tools/a.sh"));
    }

    /// SPEC-20261123-rust-scans-before-ready REQ-3: no step runs Python and none builds the
    /// binary apart from the one cargo test call, whatever the selection holds.
    #[test]
    fn no_step_runs_python_or_builds_the_binary_by_itself() {
        let tests = [rust("update_command_cli", &[], &[])];
        for changed in [
            paths(&["src/update_models.rs"]),
            paths(&["src/ops/x.rs"]),
            paths(&["tests/update_tux_tty_test.py", "tools/other_tool.py"]),
        ] {
            let sel = select(&changed, &tests, Some(SCANS), "linux");
            let planned = steps(&sel, &changed, "a...b", Runner::Nextest, None);
            for s in &planned {
                assert!(
                    !s.program.contains("python") && !s.args.iter().any(|a| a.contains("unittest")),
                    "{s:?} runs Python"
                );
                assert!(s.label != "python" && s.label != "build_cli", "{s:?}");
            }
        }
    }

    /// A module of the area crate `card`, the way `read_area_modules` reads one.
    fn module(name: &str, text: &str) -> TestFile {
        TestFile {
            name: name.to_string(),
            modules: vec!["common".to_string()],
            text: text.to_string(),
            area: Some("card".to_string()),
            ..Default::default()
        }
    }

    /// SPEC-20261123-test-area-crates REQ-5: the old names of a moved area run through the one
    /// crate, and nextest narrows it to the selected modules while the other targets stay whole.
    #[test]
    fn area_modules_run_through_their_crate_with_a_module_filter() {
        let tests = [
            module("card_cli", ""),
            module("ledger_open", ""),
            module("ledger_schema", ""),
            rust("update_command_cli", &[], &[]),
        ];
        let changed = paths(&["src/ledger/open.rs"]);
        let sel = select(&changed, &tests, None, "linux");
        let want: BTreeSet<String> = ["ledger_open", "ledger_schema"].map(String::from).into();
        assert_eq!(sel.rust, want, "the selection stays by old name");
        let planned = steps(&sel, &changed, "a...b", Runner::Nextest, None);
        let test = planned.iter().find(|s| s.label == "test").unwrap();
        let targets: Vec<&str> = test
            .args
            .windows(2)
            .filter(|w| w[0] == "--test")
            .map(|w| w[1].as_str())
            .collect();
        assert_eq!(targets, ["card"], "{:?}", test.args);
        let at = test.args.iter().position(|a| a == "-E").unwrap();
        assert_eq!(
            test.args[at + 1],
            "kind(lib) | kind(bin) | (binary(=card) & (test(/^ledger_open::/) | test(/^ledger_schema::/)))"
        );
    }

    #[test]
    fn a_target_of_its_own_stays_whole_beside_an_area_crate() {
        let tests = [module("card_cli", ""), rust("card_solo", &[], &[])];
        let changed = paths(&["src/card/x.rs"]);
        let sel = select(&changed, &tests, None, "linux");
        let planned = steps(&sel, &changed, "a...b", Runner::Nextest, None);
        let test = planned.iter().find(|s| s.label == "test").unwrap();
        let at = test.args.iter().position(|a| a == "-E").unwrap();
        assert_eq!(
            test.args[at + 1],
            "kind(lib) | kind(bin) | binary(=card_solo) | (binary(=card) & (test(/^card_cli::/)))"
        );
        let runs: Vec<&str> = test
            .args
            .windows(2)
            .filter(|w| w[0] == "--test")
            .map(|w| w[1].as_str())
            .collect();
        assert_eq!(runs, ["card", "card_solo"], "{:?}", test.args);
    }

    #[test]
    fn libtest_has_no_per_binary_filter_and_runs_the_whole_crate() {
        let tests = [module("card_cli", "")];
        let changed = paths(&["src/card/x.rs"]);
        let sel = select(&changed, &tests, None, "linux");
        let planned = steps(&sel, &changed, "a...b", Runner::CargoTest, None);
        let test = planned.iter().find(|s| s.label == "test").unwrap();
        assert!(test.args.windows(2).any(|w| w == ["--test", "card"]));
        assert!(!test.args.iter().any(|a| a == "-E"), "{:?}", test.args);
    }

    #[test]
    fn a_selection_without_an_area_module_adds_no_filterset() {
        let tests = [rust("update_command_cli", &[], &[])];
        let changed = paths(&["src/update_models.rs"]);
        let sel = select(&changed, &tests, None, "linux");
        assert!(sel.areas.is_empty());
        let planned = steps(&sel, &changed, "a...b", Runner::Nextest, None);
        let test = planned.iter().find(|s| s.label == "test").unwrap();
        assert!(!test.args.iter().any(|a| a == "-E"), "{:?}", test.args);
    }

    #[test]
    fn a_changed_module_file_and_a_changed_crate_root_select_by_old_name() {
        let tests = [module("card_cli", ""), module("ledger_open", "")];
        let one = select(&paths(&["tests/card/card_cli.rs"]), &tests, None, "linux");
        assert_eq!(one.rust, ["card_cli"].map(String::from).into());
        assert_eq!(one.areas["card_cli"], "card");
        let all = select(&paths(&["tests/card/main.rs"]), &tests, None, "linux");
        assert_eq!(all.rust.len(), 2);
        let none = select(&paths(&["tests/card/notes.txt"]), &tests, None, "linux");
        assert!(none.rust.is_empty(), "{:?}", none.rust);
    }

    /// SPEC-20261207-lean-checks-auto-landing AC-1 (REQ-1, REQ-2): a range with a path the
    /// selection cannot narrow keeps the card set, names the reason in the answer and in the
    /// summary words, and does not choose the full set (the landing's wide check covers it).
    #[test]
    fn a_wide_path_defers_to_the_landing_and_keeps_the_card_set() {
        let tests = [module("card_cli", "fn a() {}"), rust("solo_cli", &[], &[])];
        // A source path needs an area table to be narrowed, so it defers only when the repository
        // has one (SPEC-20261212-floor-area-table-need REQ-3); the other paths defer either way.
        for table in [None, Some(AREAS)] {
            for (wide, reason, word) in [
                ("Cargo.toml", "dependencies", "dependencies"),
                (".cargo/config.toml", "build settings", "build-settings"),
                (".moai/project.yaml", "common settings", "common-settings"),
                ("src/ledger/schema.rs", "ledger storage", "ledger-storage"),
                ("src/hook_guards.rs", "permission", "permission"),
                ("tools/local_check.sh", "audit floor", "audit-floor"),
            ] {
                if table.is_none() && wide.starts_with("src/") {
                    continue;
                }
                let changed = paths(&[wide, "tests/card/card_cli.rs"]);
                let chosen = choose(Pick::Card, &changed, &tests, None, table, "linux");
                assert_eq!(chosen.pick, Pick::Card, "{wide}");
                assert!(chosen.selection.rust.contains("card_cli"), "{wide}");
                assert!(!chosen.selection.rust.contains("solo_cli"), "{wide}");
                let deferred = chosen.card.as_ref().and_then(|(w, _)| w.as_ref());
                assert_eq!(deferred.map(|w| w.reason), Some(reason), "{wide}");
                assert!(deferred.is_some_and(|w| w.paths == [wide]), "{wide}");
                let words = chosen.card_words().unwrap();
                assert!(
                    words.ends_with(&format!(" card_deferred={word}")),
                    "{wide}: {words}"
                );
            }
        }
    }

    /// SPEC-20261212-floor-area-table-need REQ-1, REQ-2: a source path of a wide class that no test
    /// names needs an area table; with none, the card set would miss the tests the table names, so
    /// the range runs the full set. The reason shown is still the class, found first for the path,
    /// and the answer is not deferrable.
    #[test]
    fn a_wide_source_path_that_needs_a_missing_table_runs_the_full_set_and_keeps_its_reason() {
        let tests = [module("card_cli", "fn a() {}"), rust("solo_cli", &[], &[])];
        for (wide, reason) in [
            ("src/ledger/schema.rs", "ledger storage"),
            ("src/hook_guards.rs", "permission"),
            ("src/gate.rs", "audit floor"),
            ("src/git_hooks/mod.rs", "audit floor"),
        ] {
            let changed = paths(&[wide, "tests/card/card_cli.rs"]);
            let chosen = choose(Pick::Card, &changed, &tests, None, None, "linux");
            assert_eq!(chosen.pick, Pick::Full, "{wide}");
            assert!(chosen.card_words().is_none(), "{wide}");
            let pick = select_card(&changed, &tests, &BTreeMap::new(), None, None, "linux");
            let wide_pick = pick.wide.as_ref().expect(wide);
            assert_eq!(wide_pick.reason, reason, "{wide}");
            assert_eq!(wide_pick.paths, [wide], "{wide}");
            assert!(!wide_pick.deferrable, "{wide}");
        }
    }

    /// SPEC-20261207-lean-checks-auto-landing REQ-2: a range without a wide path says nothing
    /// about a deferral, and a range whose source path needs an area table that is not there
    /// still runs the full set, also next to a path that would defer (the card set would miss the
    /// tests the missing table names).
    #[test]
    fn only_a_missing_table_keeps_the_card_pick_the_full_set() {
        let tests = [module("card_cli", "fn a() {}"), rust("solo_cli", &[], &[])];
        let plain = paths(&["tests/card/card_cli.rs"]);
        let chosen = choose(Pick::Card, &plain, &tests, None, None, "linux");
        assert_eq!(chosen.pick, Pick::Card);
        assert!(!chosen.card_words().unwrap().contains("card_deferred"));
        for changed in [
            paths(&["src/lonely.rs"]),
            paths(&["Cargo.toml", "src/lonely.rs"]),
        ] {
            let chosen = choose(Pick::Card, &changed, &tests, None, None, "linux");
            assert_eq!(chosen.pick, Pick::Full, "{changed:?}");
            assert!(chosen.card_words().is_none(), "{changed:?}");
        }
    }

    /// Audit B2: the card pick of a changed test module (`tests/card/<module>.rs`) names the
    /// area crate like the full and lane picks do, so the step builds `--test card`, not a
    /// target `card_cli` that no longer exists.
    #[test]
    fn the_card_pick_of_an_area_module_names_its_crate() {
        let tests = [module("card_cli", "fn a() {}"), rust("solo_cli", &[], &[])];
        let changed = paths(&["tests/card/card_cli.rs"]);
        let pick = select_card(&changed, &tests, &BTreeMap::new(), None, None, "linux");
        assert!(pick.wide.is_none(), "{:?}", pick.wide);
        assert!(pick.selection.rust.contains("card_cli"));
        assert_eq!(pick.selection.areas["card_cli"], "card");
        let planned = steps(&pick.selection, &changed, "a..b", Runner::Nextest, None);
        let test = planned.iter().find(|s| s.label == "test").unwrap();
        assert!(
            test.args.windows(2).any(|w| w == ["--test", "card"]),
            "{:?}",
            test.args
        );
        assert!(
            !test.args.iter().any(|a| a == "card_cli"),
            "{:?}",
            test.args
        );
    }

    /// The `main.rs` of an area crate: two helpers loaded by `#[path]` and one module of its own.
    const AREA_MAIN: &str = "#[path = \"../common/mod.rs\"]\nmod common;\n#[path = \"../common/ready_receipt.rs\"]\nmod ready_receipt;\n\nmod card_cli;\n";

    /// Audit B1 of SPEC-20261123-test-area-crates: six moved modules reach the helper by a path
    /// (`crate::common::MOAI_BIN`) and carry no `use crate::common;` line. The selection of a
    /// `tests/common/` change reads the files as the checkout holds them, so each way of naming
    /// the helper is read here from real files, and the selection is made from what was read.
    #[test]
    fn a_helper_named_by_a_path_alone_is_read_from_the_file_and_selected() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("card");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.rs"), AREA_MAIN).unwrap();
        for (name, text) in [
            ("by_use", "use crate::common;\nfn a() {}\n"),
            ("by_path", "fn b() { let _ = crate::common::MOAI_BIN; }\n"),
            ("by_group", "use crate::{common, ready_receipt};\n"),
            (
                "by_other_helper",
                "fn c() { crate::ready_receipt::run(); }\n",
            ),
            // A longer name and a sibling module are no helper use.
            ("by_longer_name", "fn d() { crate::common_x::y(); }\n"),
            ("by_sibling", "fn e() { crate::card_cli::f(); }\n"),
            ("by_nothing", "fn g() {}\n"),
        ] {
            std::fs::write(dir.join(format!("{name}.rs")), text).unwrap();
        }
        let tests = read_area_modules(&dir, "card");
        let used = |name: &str, helper: &str| {
            tests
                .iter()
                .find(|t| t.name == name)
                .unwrap_or_else(|| panic!("{name} not read"))
                .modules
                .iter()
                .any(|m| m == helper)
        };
        assert!(used("by_use", "common"));
        assert!(used("by_path", "common"), "a path use is a helper use");
        assert!(used("by_group", "common") && used("by_group", "ready_receipt"));
        assert!(used("by_other_helper", "ready_receipt"));
        assert!(!used("by_other_helper", "common"));
        for none in ["by_longer_name", "by_sibling", "by_nothing"] {
            assert!(
                !used(none, "common") && !used(none, "ready_receipt"),
                "{none}"
            );
        }
        // The change of the helper reaches exactly the readers of it, in both selections.
        for pick in [Pick::Full, Pick::Lane] {
            let sel = select_pick(
                pick,
                &paths(&["tests/common/mod.rs"]),
                &tests,
                None,
                "linux",
            );
            for name in ["by_use", "by_path", "by_group"] {
                assert!(sel.rust.contains(name), "{pick:?} {name}: {:?}", sel.rust);
            }
            for name in ["by_longer_name", "by_sibling", "by_nothing"] {
                assert!(!sel.rust.contains(name), "{pick:?} {name}: {:?}", sel.rust);
            }
        }
    }

    #[test]
    fn a_helper_change_still_reaches_the_modules_that_use_it() {
        let tests = [module("card_cli", "use crate::common::git;")];
        let sel = select(&paths(&["tests/common/mod.rs"]), &tests, None, "linux");
        assert!(sel.rust.contains("card_cli"), "{:?}", sel.rust);
    }

    /// SPEC-20261125-check-affected-card-areas REQ-13: the audit floor is narrowed by exact file
    /// names and by the one folder `src/card/land/`. The named files and the files of that folder
    /// take their area; the secret, hook, install, HOME move and state folder files that sit next
    /// to them in `src/` stay on the floor, and so does every other file that is not named.
    #[test]
    fn the_named_floor_files_are_narrowed_and_their_siblings_stay_wide() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for named in NARROWED_FLOOR {
            assert!(root.join(named).is_file(), "{named} is named but missing");
            assert_eq!(wide_class(named), None, "{named} must take its area");
        }
        for narrowed in [
            "src/card/land/batch.rs",
            "src/card/land/check.rs",
            "src/card/land/new_file_added_later.rs",
        ] {
            assert_eq!(wide_class(narrowed), None, "{narrowed} must take its area");
        }
        for wide in [
            "src/card/land.rs",
            "src/card/landed.rs",
            "src/card/landing_new.rs",
            "src/update_keys.rs",
            "src/update_hooks.rs",
            "src/update_cleanup.rs",
            "src/update_home.rs",
            "src/home_install.rs",
            "src/home_install_apply.rs",
            "src/home_retire.rs",
            "src/home_state_retire.rs",
            "src/home_root.rs",
            "src/home_workdir.rs",
            "src/home_layout.rs",
            "src/home_state.rs",
            "src/agent_install.rs",
            "src/go_state.rs",
            "src/state_root.rs",
            "src/ops/home_install_plan.rs",
            "src/ops/home_install_apply.rs",
            "src/ops/home_install_revert.rs",
            "src/ops/home_retire_revert.rs",
            "src/ops/home_style_revert.rs",
            "src/ops/home_routing_revert.rs",
            "src/ops/agents_home_revert.rs",
            "src/update/new_file_added_later.rs",
            "src/home_routing/new_file_added_later.rs",
        ] {
            assert_eq!(
                wide_class(wide),
                Some("audit floor"),
                "{wide} must stay wide"
            );
        }
    }

    /// An old name in the scan list and a module filter through the crate are the same target.
    #[test]
    fn a_scan_check_through_an_area_crate_folds_to_the_old_name() {
        let moved = vec!["card".to_string()];
        let text = r#"{"checks":["cargo test --offline --locked --test card card_land_scans_cli::a","cargo test --test product_cli skill_package::","cargo test --test card_solo","cargo test --test lane lane_x::"]}"#;
        let got = fold_area_checks(text, &moved);
        assert_eq!(
            got,
            r#"{"checks":["cargo test --offline --locked --test card_land_scans_cli","cargo test --test product_cli skill_package::","cargo test --test card_solo","cargo test --test lane lane_x::"]}"#
        );
        assert_eq!(fold_area_checks(text, &[]), text);
        // Several module filters of one crate are several old targets.
        let many =
            r#"["cargo test --offline --locked --test card a_cli:: b_cli::x c_cli:: --test d"]"#;
        assert_eq!(
            fold_area_checks(many, &moved),
            r#"["cargo test --offline --locked --test a_cli --test b_cli --test c_cli --test d"]"#
        );
        // The checked-in form: one filter before `--`, the others after it.
        let dashed =
            r#"["cargo test --offline --locked --test card a_cli:: -- b_cli::x c_cli:: --test d"]"#;
        assert_eq!(
            fold_area_checks(dashed, &moved),
            r#"["cargo test --offline --locked --test a_cli --test b_cli --test c_cli --test d"]"#
        );
    }

    #[test]
    fn area_modules_are_read_with_their_helpers_and_old_names() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("card");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.rs"), AREA_MAIN).unwrap();
        std::fs::write(
            dir.join("card_cli.rs"),
            "use crate::common;\nuse crate::ready_receipt;\n#[cfg(target_os = \"linux\")]\nfn x() {}\n",
        )
        .unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let got = read_area_modules(&dir, "card");
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].name, "card_cli");
        assert_eq!(got[0].area.as_deref(), Some("card"));
        assert_eq!(got[0].modules, ["common", "ready_receipt"]);
        assert_eq!(got[0].os, ["linux"]);
    }

    /// SPEC-20261129-retire-moai-cli-name AC-5 (REQ-5): the binary and library names of the plan
    /// come from the checked tree's `Cargo.toml`, before and after the rename, and a tree whose
    /// names cannot be read says why and runs every target.
    #[test]
    fn binary_name_follows_the_checked_tree() {
        let callers = [
            (
                "tests/calls_widget.rs",
                "fn t() { moai_cli::widget::w(); }\n",
            ),
            ("tests/other_widget.rs", "fn t() { moai::widget::w(); }\n"),
        ];
        let list_of = |manifest: &str| {
            let (dir, range) = super::name_fixture::repo(manifest, &callers);
            let answer = list(&dir.path().join("p"), &range, Pick::Full, None).unwrap();
            let steps = answer["steps"].as_array().unwrap();
            let test = steps.iter().find(|s| s["label"] == "test").unwrap();
            let command: Vec<String> = test["command"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect();
            (answer, command)
        };
        let bins = |command: &[String]| -> Vec<String> {
            command
                .windows(2)
                .filter(|w| w[0] == "--bin")
                .map(|w| w[1].clone())
                .collect()
        };

        let (old, command) = list_of(super::name_fixture::OLD);
        assert_eq!(bins(&command), ["moai-cli"], "{command:?}");
        assert_eq!(old["rust_targets"], serde_json::json!(["calls_widget"]));
        assert!(old["names_unreadable"].is_null(), "{old}");

        let (new, command) = list_of(super::name_fixture::NEW);
        assert_eq!(bins(&command), ["moai"], "{command:?}");
        assert_eq!(new["rust_targets"], serde_json::json!(["other_widget"]));
        assert!(new["names_unreadable"].is_null(), "{new}");

        let (broken, command) = list_of("[workspace]\nmembers = []\n");
        let why = broken["names_unreadable"].as_str().unwrap_or_default();
        assert!(why.contains("[package]"), "{broken}");
        assert!(
            !command
                .iter()
                .any(|w| matches!(w.as_str(), "--bin" | "--lib" | "--test")),
            "every target runs: {command:?}"
        );
    }

    fn texts(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn fmt_files_keep_the_crate_rust_files_only() {
        let kept = fmt_files(&texts(&[
            "src/lib.rs",
            "tests/a.rs",
            "build.rs",
            "src/ops/mod.rs",
            "experiments/spike/src/main.rs",
            "README.md",
            "tools/run.sh",
        ]));
        assert_eq!(kept, ["src/lib.rs", "tests/a.rs", "build.rs"]);
    }

    #[test]
    fn fmt_batches_hold_every_file_once_in_order_and_stay_short() {
        assert!(fmt_batches(&[]).is_empty());
        let many: Vec<String> = (0..3000)
            .map(|n| format!("tests/some/deep/folder/of/modules/module_number_{n:05}_test.rs"))
            .collect();
        let batches = fmt_batches(&many);
        assert_eq!(batches.concat(), many, "every file once, in order");
        for batch in &batches {
            let line: usize = batch.iter().map(|p| p.len() + 3).sum();
            assert!(batch.len() <= FMT_BATCH_FILES, "{} files", batch.len());
            assert!(line <= FMT_BATCH_CHARS, "{line} characters of paths");
            // The Windows limit is 32,767 characters for the whole command line.
            assert!(line + "rustfmt --check --edition 2021 ".len() < 32_767);
        }
        assert!(batches.len() > 1, "the whole set does not fit one command");
    }

    #[test]
    fn fmt_batches_split_on_characters_before_the_file_count() {
        let long: Vec<String> = (0..10)
            .map(|n| format!("{n}{}", "x".repeat(4_000)))
            .collect();
        let batches = fmt_batches(&long);
        assert_eq!(batches.concat(), long);
        assert!(batches.iter().all(|b| b.len() <= 3), "{batches:?}");
        // One path past the budget still gets a batch of its own.
        let huge = vec!["y".repeat(FMT_BATCH_CHARS + 10)];
        assert_eq!(fmt_batches(&huge), vec![huge.clone()]);
    }

    #[test]
    fn a_batched_fmt_step_fails_on_an_unformatted_file_and_names_the_batches() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let run = |args: &[&str]| {
            let mut cmd = Command::new("git");
            crate::identity::scrub_git_env(&mut cmd);
            let status = cmd
                .args(args)
                .current_dir(root)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?}");
        };
        run(&["init", "-q"]);
        std::fs::write(root.join("a.rs"), "fn a() {}\n").unwrap();
        std::fs::write(root.join("b.rs"), "fn b( ) {  }\n").unwrap();
        std::fs::create_dir_all(root.join("src/ops")).unwrap();
        // Outside the step's set: unformatted, yet never checked here.
        std::fs::write(root.join("src/ops/x.rs"), "fn x( ) {  }\n").unwrap();
        run(&["add", "-A"]);
        let log = root.join("fmt.log");
        assert_ne!(run_fmt_batched(root, &log), 0, "b.rs is not formatted");
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("batches over 2 files"), "{text}");
        assert!(text.contains("b.rs"), "{text}");
        std::fs::write(root.join("b.rs"), "fn b() {}\n").unwrap();
        assert_eq!(run_fmt_batched(root, &log), 0);
    }

    #[test]
    fn bash_is_the_path_bash_off_windows() {
        assert_eq!(choose_bash(false, None, &[], |_| true), Bash::AsIs);
    }

    #[test]
    fn windows_takes_git_bash_beside_git_before_the_program_folders() {
        let exec = "C:/Program Files/Git/mingw64/libexec/git-core";
        let roots = texts(&["C:/Program Files", "D:/Apps"]);
        let beside = Path::new("C:/Program Files/Git").join("bin/bash.exe");
        assert_eq!(
            choose_bash(true, Some(exec), &roots, |p| p == beside),
            Bash::Found(beside.clone())
        );
        let folder = Path::new("D:/Apps").join("Git/usr/bin/bash.exe");
        assert_eq!(
            choose_bash(true, None, &roots, |p| p == folder),
            Bash::Found(folder)
        );
    }

    #[test]
    fn windows_never_takes_the_wsl_launcher_and_says_why_when_nothing_is_found() {
        // `git --exec-path` inside System32 would make `<root>/bin/bash.exe` the launcher.
        let exec = "C:/Windows/System32/mingw64/libexec/git-core";
        match choose_bash(true, Some(exec), &[], |_| true) {
            Bash::NotRun(reason) => assert!(reason.contains("WSL"), "{reason}"),
            other => panic!("the launcher was taken: {other:?}"),
        }
        match choose_bash(true, None, &texts(&["C:/Program Files"]), |_| false) {
            Bash::NotRun(reason) => assert!(reason.starts_with("not run:"), "{reason}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_range_needs_both_sides_and_two_dots() {
        assert_eq!(split_range("a..b").unwrap(), ("a", "b"));
        assert!(split_range("a...b").is_err());
        assert!(split_range("a..").is_err());
        assert!(split_range("..b").is_err());
        assert!(split_range("a").is_err());
    }
}
