//! SPEC-20261125-check-affected-rerun: a repeated `moai check affected` run on a head whose earlier
//! run failed re-runs only the tests that failed, the test step retries a failing test and lists
//! one that passed on a retry as FLAKY, and a ledger in the state folder's `local` folder counts
//! the FLAKY names (`moai check flaky`).
//!
//! The earlier run is read from the check folder it left (`summary.txt` and the test step log);
//! nothing else is trusted. Anything that cannot be read, or that names no failed test, gives the
//! full set and says why (`rerun=full reason=<why>`): the full set is the safe default.

use crate::check_affected::{CrateNames, Facts, Pick, Selection, Step};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How many times nextest re-runs a failing test (REQ-6).
pub const RETRIES: u32 = 2;

/// The file name of the ledger of FLAKY names, one JSON object per line (REQ-9).
const LEDGER_FILE: &str = "check-flaky.jsonl";

/// The ledger of the project at `root`: the `local` folder of this generation's state folder,
/// which git ignores. It does not follow [`crate::state_root::dir`]: a checkout that still reads
/// its earlier state folder would otherwise get an untracked file in a tracked folder
/// (SPEC-20261126-check-affected-trailers-flaky REQ-5, REQ-6).
pub fn ledger_path(root: &Path) -> PathBuf {
    root.join(crate::state_root::MOAI_DIR)
        .join(crate::state_root::LOCAL_DIR)
        .join(LEDGER_FILE)
}

/// The ledger an earlier build wrote in the earlier state folder. It is only read.
fn earlier_ledger_path(root: &Path) -> PathBuf {
    root.join(crate::state_root::EARLIER_PROJECT_DIR)
        .join(LEDGER_FILE)
}

/// A name seen this many times is marked `fix` by `moai check flaky` (REQ-10).
const FIX_AT: usize = 2;

/// One test of a nextest log: the binary id (`moai-cli::product_cli`) and the test name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestName {
    pub binary: String,
    pub name: String,
}

impl TestName {
    /// `binary name`, the form the log, `flaky.txt` and the ledger use.
    pub fn text(&self) -> String {
        format!("{} {}", self.binary, self.name)
    }
}

/// The first words of a nextest line that mean a test did not pass on its last attempt.
const FAILING: [&str; 12] = [
    "FAIL",
    "SIGABRT",
    "SIGSEGV",
    "SIGBUS",
    "SIGILL",
    "SIGFPE",
    "SIGKILL",
    "SIGTERM",
    "SIGTRAP",
    "TIMEOUT",
    "LEAK-FAIL",
    "EXECFAIL",
];

/// The test a nextest result line names: `<WORD> [..] (i/n) <binary id> <test name>`.
fn named(line: &str) -> Option<TestName> {
    let after = &line[line.find(']')? + 1..];
    let rest = after[after.find(')')? + 1..].trim();
    let (binary, name) = rest.split_once(' ')?;
    let (binary, name) = (binary.trim(), name.trim());
    (!binary.is_empty() && !name.is_empty()).then(|| TestName {
        binary: binary.to_string(),
        name: name.to_string(),
    })
}

/// The tests a step log says failed and the tests it says passed on a retry (`FLAKY`). With
/// retries on, nextest prints every attempt as `TRY n <STATUS>` and a test that fails all of them
/// only ever as `TRY n FAIL`; such a line counts as a failure, and a name that later passed on a
/// retry is dropped from the failures below (real output measured in `target/rerun/danger`).
pub fn read_log(text: &str) -> (BTreeSet<TestName>, BTreeSet<TestName>) {
    let (mut failed, mut flaky) = (BTreeSet::new(), BTreeSet::new());
    for line in text.lines() {
        let line = line.trim_start();
        let mut words = line.split(' ');
        let first = words.next().unwrap_or("");
        let word = if first == "TRY" {
            words.nth(1).unwrap_or("")
        } else {
            first
        };
        if let Some(t) = named(line) {
            if FAILING.contains(&word) {
                failed.insert(t);
            } else if word == "FLAKY" {
                flaky.insert(t);
            }
        }
    }
    // A name that failed and then passed on a retry is listed once, as FLAKY.
    failed.retain(|t| !flaky.contains(t));
    (failed, flaky)
}

/// The words of an earlier run's one-line summary that the plan needs.
struct Earlier {
    folder: PathBuf,
    base: String,
    head: String,
    selection: String,
    test: Option<i32>,
    failed: bool,
    /// The value of its `test_not_run=` word: the test groups that run never started.
    not_run: Option<String>,
}

/// The test groups a `test_not_run=` value names (`slow`, `fast+slow`), in the order it names
/// them, as the group names this tree defines. `None` when the value is empty, has an empty or
/// unknown name, or names one twice (SPEC-20261208-rerun-runs-unrun-groups REQ-2).
fn unrun_groups(value: &str) -> Option<Vec<&'static str>> {
    let mut out: Vec<&'static str> = Vec::new();
    for name in value.split('+') {
        let group = crate::check_affected::TEST_GROUPS
            .iter()
            .copied()
            .find(|g| *g == name)?;
        if out.contains(&group) {
            return None;
        }
        out.push(group);
    }
    Some(out)
}

fn read_earlier(folder: &Path) -> Option<Earlier> {
    let text = std::fs::read_to_string(folder.join("summary.txt")).ok()?;
    let line = text.trim_end();
    if line.contains('\n') {
        return None;
    }
    let words: Vec<&str> = line.split(' ').collect();
    if words.first() != Some(&"check-affected") {
        return None;
    }
    let get = |key: &str| {
        words
            .iter()
            .find_map(|w| w.strip_prefix(key))
            .map(str::to_string)
    };
    Some(Earlier {
        folder: folder.to_path_buf(),
        base: get("base=")?,
        head: get("head=")?,
        selection: get("selection=").unwrap_or_else(|| "full".to_string()),
        test: get("test=").and_then(|v| v.parse().ok()),
        failed: words.last() == Some(&"result=FAIL"),
        not_run: get("test_not_run="),
    })
}

/// The newest finished run among `out` and the `check-affected-*` folders beside it.
fn find_earlier(out: &Path) -> Option<Earlier> {
    let mut folders = vec![out.to_path_buf()];
    if let Some(Ok(entries)) = out.parent().map(std::fs::read_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("check-affected-") && !name.contains(".run-") && e.path() != out {
                folders.push(e.path());
            }
        }
    }
    folders
        .into_iter()
        .filter_map(|f| {
            let at = std::fs::metadata(f.join("summary.txt"))
                .ok()?
                .modified()
                .ok()?;
            Some((at, f))
        })
        .max_by_key(|(at, _)| *at)
        .and_then(|(_, f)| read_earlier(&f))
}

/// The test step log of a check folder: the highest-numbered `NN-test.log`.
fn test_log(folder: &Path) -> Option<PathBuf> {
    let mut logs: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with("-test.log"))
        .collect();
    logs.sort();
    logs.pop()
}

/// What a run does about an earlier run of the same project (REQ-1 to REQ-5, REQ-11).
#[derive(Clone, Debug)]
pub enum Mode {
    /// No earlier failed run to use, or `--full`: today's selection, with the retries.
    Plain,
    /// An earlier run failed but cannot be used: the full set, and the summary says why.
    Full(String),
    /// The same head failed before: only the failed tests run (`of` is the earlier folder).
    /// `unrun` are the test groups the earlier run never started: they run on the plain
    /// selection, not narrowed (SPEC-20261208-rerun-runs-unrun-groups REQ-1).
    Same {
        of: PathBuf,
        failed: Vec<TestName>,
        unrun: Vec<&'static str>,
    },
    /// The head moved since the earlier failed run: the targets of the diff between the two heads
    /// and the earlier failures run; `unrun` as in `Same`.
    Moved {
        of: PathBuf,
        failed: Vec<TestName>,
        selection: Selection,
        unrun: Vec<&'static str>,
    },
}

impl Mode {
    /// The test groups the earlier run never started, which this run runs unnarrowed.
    pub fn unrun(&self) -> &[&'static str] {
        match self {
            Mode::Same { unrun, .. } | Mode::Moved { unrun, .. } => unrun,
            _ => &[],
        }
    }

    /// The folder a narrowed run continues, if it narrows.
    pub fn continues(&self) -> Option<&Path> {
        match self {
            Mode::Same { of, .. } | Mode::Moved { of, .. } => Some(of),
            _ => None,
        }
    }

    /// The summary words this mode adds (REQ-4, REQ-5, REQ-12).
    pub fn words(&self, kept: Option<&Path>) -> Vec<String> {
        match self {
            Mode::Full(why) => vec!["rerun=full".to_string(), format!("reason={why}")],
            Mode::Same { of, .. } | Mode::Moved { of, .. } => {
                let shown = kept.unwrap_or(of);
                vec![format!("rerun_of={}", shown.display())]
            }
            Mode::Plain => Vec::new(),
        }
    }
}

fn plain_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
}

fn plain_binary(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-' | '/'))
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    let out = cmd.args(args).current_dir(dir).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn spaced(why: &str) -> String {
    why.replace(' ', "_")
}

/// The names the package and its binary have had, so a log from before the rename and one from
/// after it name the same tests (SPEC-20261129-retire-moai-cli-name REQ-6).
const EVER: [&str; 2] = ["moai", "moai-cli"];

/// `t` under the names the checked tree declares now: its binary id is `<package>`,
/// `<package>::<target>` or `<package>::bin/<binary>`. An id of another package stays as it is.
fn current_id(t: &TestName, names: &CrateNames) -> TestName {
    let same = |was: &str, now: &str| was == now || (EVER.contains(&was) && EVER.contains(&now));
    let (package, target) = match t.binary.split_once("::") {
        Some((package, target)) => (package, Some(target)),
        None => (t.binary.as_str(), None),
    };
    if !same(package, &names.package) {
        return t.clone();
    }
    let mut binary = names.package.clone();
    if let Some(target) = target {
        binary.push_str("::");
        match (target.strip_prefix("bin/"), &names.bin) {
            (Some(was), Some(now)) if same(was, now) => {
                binary.push_str("bin/");
                binary.push_str(now);
            }
            _ => binary.push_str(target),
        }
    }
    TestName {
        binary,
        name: t.name.clone(),
    }
}

/// Decide what this run does about the earlier run. `pick` is the selection the run uses, `full`
/// is `--full` or a wide check (REQ-11: no earlier run is read), `out` is the check folder of this
/// run.
pub fn plan(dir: &Path, facts: &Facts, pick: Pick, full: bool, out: &Path) -> Mode {
    if full {
        return Mode::Plain;
    }
    let Some(earlier) = find_earlier(out) else {
        return Mode::Plain;
    };
    if !earlier.failed {
        return Mode::Plain;
    }
    let short = |sha: &str| sha.chars().take(12).collect::<String>();
    if earlier.base != short(&facts.base) {
        return Mode::Full("base_changed".to_string());
    }
    if earlier.selection != pick.word() {
        return Mode::Full("selection_changed".to_string());
    }
    if earlier.test.is_none() {
        return Mode::Full("stopped_before_test".to_string());
    }
    // The groups the earlier run never started (REQ-1, REQ-2).
    let unrun = match earlier.not_run.as_deref().map(unrun_groups) {
        None => Vec::new(),
        Some(Some(groups)) => groups,
        Some(None) => return Mode::Full("unrun_groups_unreadable".to_string()),
    };
    let Some(log) = test_log(&earlier.folder) else {
        return Mode::Full("log_missing".to_string());
    };
    let Ok(text) = std::fs::read_to_string(&log) else {
        return Mode::Full("log_unreadable".to_string());
    };
    let (failed, _) = read_log(&text);
    if failed.is_empty() {
        return Mode::Full("no_failed_test".to_string());
    }
    let Ok(names) = crate::check_affected::crate_names(&facts.root) else {
        return Mode::Full("crate_names_unreadable".to_string());
    };
    let failed: Option<BTreeSet<TestName>> = failed
        .iter()
        .map(|t| {
            let plain = plain_name(&t.name) && plain_binary(&t.binary);
            plain.then(|| current_id(t, &names))
        })
        .collect();
    let Some(failed) = failed else {
        return Mode::Full("unreadable_name".to_string());
    };
    let failed: Vec<TestName> = failed.into_iter().collect();
    if earlier.head == short(&facts.head) {
        return Mode::Same {
            of: earlier.folder,
            failed,
            unrun,
        };
    }
    let Some(from) = git(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{}^{{commit}}", earlier.head),
        ],
    ) else {
        return Mode::Full("earlier_head_unknown".to_string());
    };
    let mut ancestry = Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut ancestry);
    let ancestor = ancestry
        .args(["merge-base", "--is-ancestor", &from, &facts.head])
        .current_dir(dir)
        .status()
        .is_ok_and(|s| s.success());
    if !ancestor {
        return Mode::Full("head_not_descendant".to_string());
    }
    let Ok(diff) = crate::check_affected::read_facts(dir, &format!("{from}..{}", facts.head))
    else {
        return Mode::Full("diff_unreadable".to_string());
    };
    if let Some(class) = diff
        .changed
        .iter()
        .find_map(|p| crate::check_affected::wide_class(p))
    {
        return Mode::Full(format!("wide_{}", spaced(class)));
    }
    let mut chosen = crate::check_affected::choose_with_registry(
        &names.lib,
        pick,
        &diff.changed,
        &diff.tests,
        &diff.hunk_literals,
        diff.scan_list.as_deref(),
        diff.areas_text.as_deref(),
        None,
        crate::check_affected::host_os(),
    );
    if chosen.pick != pick {
        return Mode::Full("wide_path".to_string());
    }
    // The targets the SPECs of the diff name on their `verify:` lines stay in the narrowed set, as
    // they join the set of a whole range (the bare and the card pick).
    crate::check_affected::add_spec_targets(&diff, pick, &mut chosen.selection);
    Mode::Moved {
        of: earlier.folder,
        failed,
        selection: chosen.selection,
        unrun,
    }
}

/// `--flag value` pairs removed from `args`; the values, in order.
fn remove_pairs(args: &mut Vec<String>, flag: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag && i + 1 < args.len() {
            values.push(args.remove(i + 1));
            args.remove(i);
        } else {
            i += 1;
        }
    }
    values
}

fn failed_filter(failed: &[TestName]) -> String {
    failed
        .iter()
        .map(|t| format!("(binary_id(={}) & test(={}))", t.binary, t.name))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Give the nextest `test` step the retries (REQ-6) and, when the mode narrows, the filter that
/// runs only the failed tests (and, for a moved head, the targets of the diff). Any other step,
/// and a `cargo test` step, stays as it is.
pub fn tune(step: &mut Step, mode: &Mode) {
    let nextest =
        step.program == "cargo" && step.args.first().map(String::as_str) == Some("nextest");
    if step.label != "test" || !nextest || step.args.len() < 2 {
        return;
    }
    step.args.splice(
        2..2,
        [
            "--retries".to_string(),
            RETRIES.to_string(),
            "--flaky-result".to_string(),
            "pass".to_string(),
        ],
    );
    let (failed, keep) = match mode {
        Mode::Same { failed, .. } => (failed, false),
        Mode::Moved { failed, .. } => (failed, true),
        _ => return,
    };
    // `plan` gave every failed id the package name of the checked tree.
    let Some(package) = failed
        .first()
        .and_then(|t| t.binary.split("::").next())
        .map(str::to_string)
    else {
        return;
    };
    let prefix = format!("{package}::");
    let mut args = std::mem::take(&mut step.args);
    let old_filter = remove_pairs(&mut args, "-E").pop();
    let mut targets: Vec<String> = Vec::new();
    if keep {
        let mut i = 0;
        while i + 1 < args.len() {
            if args[i] == "--test" {
                targets.push(args[i + 1].clone());
            }
            i += 1;
        }
    } else {
        remove_pairs(&mut args, "--test");
    }
    let present = targets.clone();
    for t in failed {
        if let Some(target) = t.binary.strip_prefix(&prefix) {
            if !target.starts_with("bin/") && !targets.iter().any(|x| x == target) {
                targets.push(target.to_string());
            }
        }
    }
    for t in targets.iter().filter(|t| !present.contains(t)) {
        args.push("--test".to_string());
        args.push(t.clone());
    }
    let wanted = failed_filter(failed);
    let filter = if keep {
        let base = old_filter.unwrap_or_else(|| {
            let mut parts = vec!["kind(lib)".to_string(), "kind(bin)".to_string()];
            parts.extend(present.iter().map(|t| format!("binary_id(={prefix}{t})")));
            parts.join(" | ")
        });
        format!("({base}) | {wanted}")
    } else {
        wanted
    };
    args.push("-E".to_string());
    args.push(filter);
    step.args = args;
}

/// Move the folder a narrowed run continues to `<folder>.run-<n>` (the first free `n`) so the run
/// can write a new one at the same place; the answer names where it went (REQ-12). A folder
/// elsewhere (the run of another head) stays where it is.
pub fn keep_earlier(mode: &Mode, out: &Path) -> Option<PathBuf> {
    let of = mode.continues()?;
    if of != out {
        return Some(of.to_path_buf());
    }
    let name = out.file_name()?.to_string_lossy().into_owned();
    (1..)
        .map(|n| out.with_file_name(format!("{name}.run-{n}")))
        .find(|p| !p.exists())
        .and_then(|to| std::fs::rename(out, &to).ok().map(|()| to))
}

/// The summary line with `extra` words put before its last word, `result=<verdict>`.
pub fn with_words(line: &str, extra: &[String]) -> String {
    if extra.is_empty() {
        return line.to_string();
    }
    match line.rfind(" result=") {
        Some(at) => format!("{} {}{}", &line[..at], extra.join(" "), &line[at..]),
        None => line.to_string(),
    }
}

/// The FLAKY names of the test step log in `out` (empty when the run has no such log).
pub fn flaky_of(out: &Path) -> Vec<TestName> {
    let Some(log) = test_log(out) else {
        return Vec::new();
    };
    let text = std::fs::read_to_string(log).unwrap_or_default();
    read_log(&text).1.into_iter().collect()
}

/// The ledger of the project at `root`, open to append. Only real folders below `root` lead to
/// it and only a regular file takes a row; a link or anything else is refused with its path
/// (SPEC-20261126-tracked-state-move REQ-9, REQ-10).
fn open_ledger(root: &Path) -> Result<std::fs::File, String> {
    let folder = format!(
        "{}/{}",
        crate::state_root::MOAI_DIR,
        crate::state_root::LOCAL_DIR
    );
    crate::go_state::make_dirs(root, &folder)?;
    let rel = format!("{folder}/{LEDGER_FILE}");
    if crate::go_state::linked_component(root, &rel) {
        return Err(format!("{rel}: a path component is a symlink; refused"));
    }
    let ledger = ledger_path(root);
    // A FIFO there would hold the writer until someone reads it.
    if std::fs::symlink_metadata(&ledger).is_ok_and(|m| !m.is_file()) {
        return Err(format!("{rel}: not a regular file; refused"));
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&ledger)
        .map_err(|e| format!("{rel}: {e}"))
}

/// Write `flaky.txt` in `out` and append each name to the ledger of the project at `root`
/// (REQ-7, REQ-9). A failure is returned as text for the caller to put on stderr; it never changes
/// the result of the run.
pub fn record(root: &Path, out: &Path, head: &str, names: &[TestName]) -> Result<(), String> {
    if names.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = names.iter().map(TestName::text).collect();
    let mut problems = Vec::new();
    if let Err(e) = std::fs::write(out.join("flaky.txt"), format!("{}\n", list.join("\n"))) {
        problems.push(format!("cannot write flaky.txt: {e}"));
    }
    let ledger = ledger_path(root);
    let append = || -> Result<(), String> {
        use std::io::Write;
        let mut file = open_ledger(root)?;
        let at = crate::audit::utc_now();
        let mut text = String::new();
        for name in &list {
            let row = serde_json::json!({
                "name": name,
                "time": at,
                "head": head.chars().take(12).collect::<String>(),
                "folder": out.to_string_lossy(),
            });
            text.push_str(&format!("{row}\n"));
        }
        file.write_all(text.as_bytes()).map_err(|e| e.to_string())
    };
    if let Err(e) = append() {
        problems.push(format!("cannot append to {}: {e}", ledger.display()));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

/// Adds the names of one ledger file to `counts`. A file that is not there holds no names; a file
/// that cannot be read, or a line that is no ledger row, refuses the report.
fn count_names(
    ledger: &Path,
    counts: &mut std::collections::BTreeMap<String, usize>,
) -> Result<(), String> {
    let text = match std::fs::read_to_string(ledger) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(format!(
                "check flaky refused: cannot read {}: {e}",
                ledger.display()
            ))
        }
    };
    for (n, line) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let name = serde_json::from_str::<serde_json::Value>(line)
            .ok()
            .and_then(|v| v["name"].as_str().map(str::to_string))
            .ok_or_else(|| {
                format!(
                    "check flaky refused: line {} of {} is not a ledger line",
                    n + 1,
                    ledger.display()
                )
            })?;
        *counts.entry(name).or_default() += 1;
    }
    Ok(())
}

/// `moai check flaky`: each ledger name with its count, a name seen twice marked `fix` (REQ-10).
/// The counts of an earlier ledger are added to those of the current one.
pub fn report(dir: &Path) -> Result<serde_json::Value, String> {
    let root = git(dir, &["rev-parse", "--show-toplevel"])
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.to_path_buf());
    let ledger = ledger_path(&root);
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for file in [earlier_ledger_path(&root), ledger.clone()] {
        count_names(&file, &mut counts)?;
    }
    let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let fix = rows.iter().filter(|(_, c)| *c >= FIX_AT).count();
    let flaky: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|(name, count)| {
            let status = if count >= FIX_AT { "fix" } else { "seen" };
            serde_json::json!({"name": name, "count": count, "status": status})
        })
        .collect();
    Ok(serde_json::json!({
        "action": "flaky",
        "ledger": ledger.to_string_lossy(),
        "flaky": flaky,
        "fix": fix,
        "writes": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
        PASS [   0.010s] ( 1/9) moai-cli::a t_a
        TRY 1 FAIL [   0.010s] ( 2/9) moai-cli::a t_b
        FAIL [   0.010s] ( 2/9) moai-cli::a t_b
       FLAKY 2/3 [   0.010s] ( 3/9) moai-cli::b t_c
        TRY 1 FAIL [   0.010s] ( 3/9) moai-cli::b t_c
        SIGABRT [   0.010s] ( 4/9) moai-cli t_lib::deep
        FAIL [   0.010s] ( 2/9) moai-cli::a t_b
";

    #[test]
    fn a_log_gives_the_failed_and_the_flaky_names() {
        let (failed, flaky) = read_log(LOG);
        let text = |s: &BTreeSet<TestName>| s.iter().map(TestName::text).collect::<Vec<_>>();
        assert_eq!(text(&failed), ["moai-cli t_lib::deep", "moai-cli::a t_b"]);
        assert_eq!(text(&flaky), ["moai-cli::b t_c"]);
    }

    /// The shape real nextest 0.9.152 printed with `--retries 2` (measured in the dangerous-path
    /// run): a test that fails every attempt only ever appears as `TRY n FAIL`.
    const REAL: &str = "\
  TRY 1 FAIL [   0.010s] (───) dz::fails always_fails
  TRY 1 FAIL [   0.010s] (───) dz::flaky flaky_once
  TRY 2 FAIL [   0.009s] (───) dz::fails always_fails
  TRY 2 PASS [   0.009s] (1/2) dz::flaky flaky_once
  TRY 3 FAIL [   0.026s] (2/2) dz::fails always_fails
     Summary [   0.048s] 2 tests run: 1 passed (1 flaky), 1 failed, 0 skipped
   FLAKY 2/3 [   0.009s] (1/2) dz::flaky flaky_once
  TRY 3 FAIL [   0.026s] (2/2) dz::fails always_fails
";

    #[test]
    fn a_test_that_fails_every_attempt_is_read_from_its_try_lines() {
        let (failed, flaky) = read_log(REAL);
        let text = |s: &BTreeSet<TestName>| s.iter().map(TestName::text).collect::<Vec<_>>();
        assert_eq!(text(&failed), ["dz::fails always_fails"]);
        assert_eq!(text(&flaky), ["dz::flaky flaky_once"]);
    }

    #[test]
    fn words_go_before_the_result_word() {
        let line = "check-affected base=a head=b test=0 result=PASS";
        assert_eq!(
            with_words(line, &["flaky=1".to_string()]),
            "check-affected base=a head=b test=0 flaky=1 result=PASS"
        );
        assert_eq!(with_words(line, &[]), line);
    }

    /// SPEC-20261208-rerun-runs-unrun-groups REQ-2: only names of the groups this tree defines,
    /// each once and none empty, are readable.
    #[test]
    fn a_test_not_run_value_reads_only_as_group_names() {
        assert_eq!(unrun_groups("slow"), Some(vec!["slow"]));
        assert_eq!(unrun_groups("fast+slow"), Some(vec!["fast", "slow"]));
        assert_eq!(
            unrun_groups("scan+fast+slow"),
            Some(vec!["scan", "fast", "slow"])
        );
        for bad in [
            "",
            "+",
            "slow+",
            "Slow",
            "slow+nope",
            "slow+slow",
            "slow fast",
        ] {
            assert_eq!(unrun_groups(bad), None, "{bad:?}");
        }
    }

    fn test_step(args: &[&str]) -> Step {
        Step {
            label: "test".to_string(),
            program: "cargo".to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
            heavy: true,
            env: Vec::new(),
            report: None,
        }
    }

    #[test]
    fn a_same_head_rerun_keeps_only_the_failed_tests() {
        let mode = Mode::Same {
            of: PathBuf::from("x"),
            failed: vec![TestName {
                binary: "moai-cli::a".to_string(),
                name: "t_b".to_string(),
            }],
            unrun: Vec::new(),
        };
        let mut step = test_step(&[
            "nextest",
            "run",
            "--locked",
            "--no-fail-fast",
            "--lib",
            "--test",
            "z",
            "-E",
            "kind(lib)",
        ]);
        tune(&mut step, &mode);
        let line = step.args.join(" ");
        assert!(line.contains("--retries 2 --flaky-result pass"), "{line}");
        assert!(line.contains("--test a"), "{line}");
        assert!(
            !line.contains("--test z") && !line.contains("kind(lib)"),
            "{line}"
        );
        assert!(
            line.ends_with("-E (binary_id(=moai-cli::a) & test(=t_b))"),
            "{line}"
        );
    }

    /// SPEC-20261129-retire-moai-cli-name AC-6 (REQ-6): a nextest id of either package name is
    /// read, and the rerun filters by the name the checked tree declares now.
    #[test]
    fn nextest_ids_of_both_names() {
        use crate::check_affected::name_fixture;
        let log = |p: &str| {
            format!(
                "        PASS [   0.010s] ( 1/4) {p}::a t_a\n\
                 \x20       FAIL [   0.010s] ( 2/4) {p}::a t_b\n\
                 \x20      FLAKY 2/3 [   0.010s] ( 3/4) {p}::b t_c\n\
                 \x20       FAIL [   0.010s] ( 4/4) {p}::bin/{p} t_d\n"
            )
        };
        // The earlier run ran at `earlier_head`; the rerun checks the range's head.
        let rerun = |earlier: &str, now: &str, moved: bool| {
            let manifest = if now == "moai" {
                name_fixture::NEW
            } else {
                name_fixture::OLD
            };
            let (dir, range) = name_fixture::repo(manifest, &[]);
            let root = dir.path().join("p");
            let facts = crate::check_affected::read_facts(&root, &range).unwrap();
            let (base, head) = (&facts.base[..12], &facts.head[..12]);
            let earlier_head = if moved { base } else { head };
            let out = dir.path().join("check-affected-earlier");
            std::fs::create_dir_all(&out).unwrap();
            std::fs::write(
                out.join("summary.txt"),
                format!("check-affected base={base} head={earlier_head} test=101 result=FAIL\n"),
            )
            .unwrap();
            std::fs::write(out.join("05-test.log"), log(earlier)).unwrap();
            plan(&root, &facts, Pick::Full, false, &out)
        };
        let filter = |mode: &Mode, args: &[&str]| {
            let mut step = test_step(args);
            tune(&mut step, mode);
            step.args.join(" ")
        };
        let text = |failed: &[TestName]| failed.iter().map(TestName::text).collect::<Vec<_>>();

        for earlier in ["moai-cli", "moai"] {
            for now in ["moai-cli", "moai"] {
                let mode = rerun(earlier, now, false);
                let Mode::Same { failed, .. } = &mode else {
                    panic!("{earlier} then {now}: {mode:?}")
                };
                assert_eq!(
                    text(failed),
                    [format!("{now}::a t_b"), format!("{now}::bin/{now} t_d")],
                    "{earlier} then {now}"
                );
                let line = filter(&mode, &["nextest", "run", "--lib", "-E", "kind(lib)"]);
                assert!(line.contains("--test a"), "{line}");
                assert!(
                    line.contains(&format!("(binary_id(={now}::a) & test(=t_b))")),
                    "{line}"
                );
            }
        }
        let mode = rerun("moai-cli", "moai", true);
        let Mode::Moved { .. } = &mode else {
            panic!("{mode:?}")
        };
        let line = filter(&mode, &["nextest", "run", "--lib", "--test", "kept"]);
        assert!(line.contains("binary_id(=moai::kept)"), "{line}");
        assert!(line.contains("--test a"), "{line}");
        assert!(!line.contains("moai-cli"), "{line}");
    }

    #[test]
    fn a_plain_run_only_gets_the_retries_and_cargo_test_nothing() {
        let mut step = test_step(&["nextest", "run", "--locked"]);
        tune(&mut step, &Mode::Plain);
        assert_eq!(
            step.args.join(" "),
            "nextest run --retries 2 --flaky-result pass --locked"
        );
        let mut other = test_step(&["test", "--locked"]);
        tune(&mut other, &Mode::Plain);
        assert_eq!(other.args.join(" "), "test --locked");
    }
}
