//! Which failing tests of a lane's FAIL check the base commit's recorded check also lists as
//! failing (SPEC-20261206-dead-session-blockers REQ-7 to REQ-9, decision D-4).
//!
//! A red tip makes every lane's check fail on tests the lane never touched. When `card submit`
//! stops, or `card note` refuses a READY note, because the check ended in `result=FAIL`, the
//! message gets one more part: the failing tests that the check log of the base commit lists as
//! failing too, with that log folder. The record is only read, never produced (D-4): it is the
//! folder `target/check-affected-<base12>/` that a run of the check at the base commit left in
//! any worktree of the repository. Without a readable record the message says so (REQ-8). The
//! gate that refuses a FAIL stays as it is (REQ-9); this module reads and words, and decides
//! nothing.

use super::land::check::git_text;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// A check log is read up to this size; a larger file is not read.
const MAX_LOG_BYTES: u64 = 16 * 1024 * 1024;

/// A summary line is one short line; a larger file is not one.
const MAX_SUMMARY_BYTES: u64 = 4096;

/// At most this many test names go into one message.
const MAX_LISTED: usize = 20;

/// The words a nextest log puts before `[` on the line of a test that did not pass.
const FAILING_WORDS: [&str; 4] = ["FAIL", "TIMEOUT", "SIGABRT", "SIGSEGV"];

fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

/// Whether `text` can be the start of a commit id: 12 to 40 hexadecimal digits.
fn is_commit_prefix(text: &str) -> bool {
    (12..=40).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_hexdigit())
}

/// The tests a nextest log lists as failing: the text after the counter of each `FAIL [ <time> ]
/// (n/m) <binary> <test>` line (and the lines of the other words in [`FAILING_WORDS`]). A `TRY
/// <n> ` prefix is stripped first (SPEC-20261216-landing-ledger-rules REQ-4, mirroring
/// `nextest_failure` in `src/card/land/check.rs`), so a test that fails every attempt is named by
/// its `TRY n FAIL` lines, and a name the same log later reports `TRY n PASS` or `FLAKY` leaves
/// the set again. The recap at the end of a log repeats each line, so each test is listed once.
pub fn failing_tests(log: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut passed = BTreeSet::new();
    for line in log.lines() {
        let trimmed = line.trim_start();
        // A retry line names its status after the attempt number (`TRY`, blanks, digits, blanks);
        // the same word check then applies to what follows. Any other line keeps its text.
        let (retry, status) = match trimmed.strip_prefix("TRY ") {
            Some(rest) => match rest.split_once(' ') {
                Some((attempt, after))
                    if !attempt.is_empty() && attempt.bytes().all(|b| b.is_ascii_digit()) =>
                {
                    (true, after.trim_start())
                }
                _ => (false, trimmed),
            },
            None => (false, trimmed),
        };
        let Some((word, rest)) = status.split_once(" [") else {
            continue;
        };
        let flaky = word.split_whitespace().next() == Some("FLAKY");
        let pass = retry && word == "PASS";
        if !flaky && !pass && !FAILING_WORDS.contains(&word) {
            continue;
        }
        let Some((_, after)) = rest.split_once(']') else {
            continue;
        };
        let mut name = after.trim();
        if name.starts_with('(') {
            let Some((_, tail)) = name.split_once(')') else {
                continue;
            };
            name = tail.trim();
        }
        if name.is_empty() {
            continue;
        }
        if flaky || pass {
            passed.insert(name.to_string());
        } else {
            found.insert(name.to_string());
        }
    }
    for name in passed {
        found.remove(&name);
    }
    found
}

/// The failing tests of every `*.log` file in the check folder `dir`. `Err` says in words why the
/// folder holds no readable log.
fn failing_in_folder(dir: &Path) -> Result<BTreeSet<String>, String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("{} cannot be read ({e})", dir.display()))?;
    let mut logs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "log"))
        .collect();
    logs.sort();
    if logs.is_empty() {
        return Err(format!("{} holds no log file", dir.display()));
    }
    let mut found = BTreeSet::new();
    for path in logs {
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("{} cannot be read ({e})", path.display()))?;
        if !meta.is_file() || meta.len() > MAX_LOG_BYTES {
            return Err(format!("{} is not a log that can be read", path.display()));
        }
        let bytes =
            fs::read(&path).map_err(|e| format!("{} cannot be read ({e})", path.display()))?;
        found.extend(failing_tests(&String::from_utf8_lossy(&bytes)));
    }
    Ok(found)
}

/// Whether `dir` holds the summary line of a check of the commit `base12`: the one `head=` word
/// names it. A folder with logs and no such line is a leftover that says nothing about the base.
fn names_head(dir: &Path, base12: &str) -> bool {
    let path = dir.join(super::ready_receipt::SUMMARY_FILE);
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > MAX_SUMMARY_BYTES {
        return false;
    }
    let Ok(text) = fs::read_to_string(&path) else {
        return false;
    };
    let wanted = format!("head={base12}");
    text.split_whitespace().any(|word| word == wanted)
}

/// The check folder of the commit `base` in any worktree of the repository of `project` (the
/// worktree list includes the main one), or `None` when no worktree holds one.
fn base_folder(project: &Path, base: &str) -> Option<PathBuf> {
    let name = format!("check-affected-{}", short(base));
    let mut roots: Vec<PathBuf> = git_text(project, &["worktree", "list", "--porcelain"])
        .map(|text| {
            text.lines()
                .filter_map(|line| line.strip_prefix("worktree "))
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default();
    if roots.is_empty() {
        roots.push(project.to_path_buf());
    }
    roots
        .into_iter()
        .map(|root| root.join("target").join(&name))
        .find(|dir| names_head(dir, short(base)))
}

/// The sentence of REQ-8, with what was looked for.
fn no_record(base: &str, why: &str) -> String {
    format!(
        "no record of the base's failures was found ({why}); a run of the check at the base \
         commit {} leaves target/check-affected-{}/ in a worktree of this repository",
        short(base),
        short(base)
    )
}

/// The part a FAIL message gets (REQ-7, REQ-8): of the failing tests in the log folder `head_dir`
/// of the check, those that the recorded check of the commit `base` lists as failing too, with
/// that log folder, or the words that no record was found. The text may span lines; the lines
/// after the first start with four blanks.
pub fn diagnosis(project: &Path, base: &str, head_dir: &Path) -> String {
    if !is_commit_prefix(base) {
        return no_record(base, "the check names no base commit");
    }
    let Some(base_dir) = base_folder(project, base) else {
        return no_record(base, "no worktree holds a check folder of the base");
    };
    let recorded = match failing_in_folder(&base_dir) {
        Ok(found) => found,
        Err(why) => return no_record(base, &why),
    };
    let failing = match failing_in_folder(head_dir) {
        Ok(found) => found,
        Err(why) => {
            return format!(
                "the failing tests of this check cannot be read, so none is compared with the \
                 base: {why}"
            );
        }
    };
    if failing.is_empty() {
        return format!(
            "no failing test is named in the logs of this check ({}); a step other than the \
             tests failed, so the base's record does not apply",
            head_dir.display()
        );
    }
    let shared: Vec<&String> = failing.iter().filter(|t| recorded.contains(*t)).collect();
    if shared.is_empty() {
        return format!(
            "none of the {} failing test(s) is listed as failing in the recorded check of the \
             base {} (log folder {})",
            failing.len(),
            short(base),
            base_dir.display()
        );
    }
    let mut text = format!(
        "{} of the {} failing test(s) also fail in the recorded check of the base {} (log \
         folder {}), so they do not come from this head:",
        shared.len(),
        failing.len(),
        short(base),
        base_dir.display()
    );
    for name in shared.iter().take(MAX_LISTED) {
        text.push_str("\n    ");
        text.push_str(name);
    }
    if shared.len() > MAX_LISTED {
        text.push_str(&format!("\n    ... and {} more", shared.len() - MAX_LISTED));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    /// The log lines of a failing test, as nextest prints them: the line when it ends, and the
    /// recap at the end of the run.
    #[test]
    fn a_failing_line_gives_the_binary_and_the_test_once() {
        let log = "\
        PASS [   0.010s] (1/4) demo tests::fine
        FAIL [   0.020s] (2/4) demo shared::one
        FAIL [   0.030s] ( 3/4) demo shared::two
     Summary [   0.5s] 4 tests run: 2 passed, 2 failed
        FAIL [   0.020s] (2/4) demo shared::one
";
        assert_eq!(
            failing_tests(log),
            set(&["demo shared::one", "demo shared::two"])
        );
    }

    /// A retry the log later reported as `FLAKY` is no failure of the run, and a line of test
    /// output is no status line. SPEC-20261216-landing-ledger-rules REQ-4 keeps the exclusion: a
    /// `TRY n FAIL` of a test the same log later reports `FLAKY` stays out (a test that failed
    /// every attempt counts, the next test).
    #[test]
    fn try_fail_line_after_a_flaky_or_pass_is_no_failure() {
        let log = "\
 TRY 1 FAIL [   0.020s] (2/4) demo flaky::once
       FLAKY 2/3 [   0.020s] (2/4) demo flaky::once
        PASS [   0.010s] (1/4) demo tests::fine
  stdout: FAILED
    test result: FAILED. 0 passed; 1 failed
";
        assert!(failing_tests(log).is_empty());
    }

    /// SPEC-20261216-landing-ledger-rules REQ-4: a test that fails every attempt only ever
    /// appears as `TRY n FAIL` lines (the shape real nextest 0.9.152 prints with `--retries 2`,
    /// measured in src/check_flaky.rs `REAL`). The reader names it, counts the recap's repeat of
    /// the last TRY lines once, and keeps out a test a later retry passed (`TRY 2 PASS`, then
    /// `FLAKY`). Without the TRY lines a retry-only log reads as no failing test at all.
    #[test]
    fn try_fail_line_names_the_test_that_failed_every_attempt() {
        let log = "\
 TRY 1 FAIL [   0.010s] (───) dz::fails always_fails
 TRY 1 FAIL [   0.010s] (───) dz::flaky flaky_once
 TRY 2 FAIL [   0.009s] (───) dz::fails always_fails
 TRY 2 PASS [   0.009s] (1/2) dz::flaky flaky_once
 TRY 3 FAIL [   0.026s] (2/2) dz::fails always_fails
    Summary [   0.048s] 2 tests run: 1 passed (1 flaky), 1 failed, 0 skipped
  FLAKY 2/3 [   0.009s] (1/2) dz::flaky flaky_once
 TRY 3 FAIL [   0.026s] (2/2) dz::fails always_fails
";
        assert_eq!(failing_tests(log), set(&["dz::fails always_fails"]));
    }

    /// A timeout and a signal are failures too.
    #[test]
    fn a_timeout_and_a_signal_are_failures() {
        let log = "\
     TIMEOUT [  60.000s] (1/3) demo slow::test
     SIGABRT [   0.020s] (2/3) demo crash::test
     SIGSEGV [   0.020s] (3/3) demo crash::other
";
        assert_eq!(
            failing_tests(log),
            set(&["demo slow::test", "demo crash::test", "demo crash::other"])
        );
    }

    /// A failing line with no counter keeps its text, and one with a broken counter is left out.
    #[test]
    fn a_line_without_a_counter_keeps_its_text() {
        assert_eq!(
            failing_tests("FAIL [ 0.1s] demo a::b\n"),
            set(&["demo a::b"])
        );
        assert!(failing_tests("FAIL [ 0.1s] (1/4 demo a::b\n").is_empty());
        assert!(failing_tests("FAIL [ 0.1s]\n").is_empty());
    }

    /// The base must look like a commit id before any folder is named after it.
    #[test]
    fn a_base_that_is_no_commit_id_has_no_record() {
        let text = diagnosis(Path::new("."), "--all", Path::new("."));
        assert!(
            text.contains("no record of the base's failures was found"),
            "{text}"
        );
    }
}
