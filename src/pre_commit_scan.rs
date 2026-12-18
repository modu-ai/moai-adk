//! The staged-additions secret scan behind the managed `pre-commit` hook
//! (SPEC-20261217-hook-security-cleanup REQ-3, REQ-4, D-2).
//!
//! `moai pre-commit-scan` reads `git diff --cached`, takes the lines the staged change adds
//! (the `+` lines of a hunk, never the `+++` file header, read as UTF-8 lossy) and judges each
//! one with the live write guard's secret rule: the access-token shapes of
//! `hook_guards::TOKEN_SHAPES` and the private-key block header, and no other rule. The rule is
//! reached through the guard's public entry (`hook_guards::write_guard` given content and no
//! path), so there is one table and this module holds no copy of it.
//!
//! Observe mode: a file with at least one matching added line gets one stderr line that names
//! the file and the match count. No byte of a matched line is ever printed, stdout stays empty
//! and the exit code is 0 whatever the scan finds or fails to read; turning the scan into a
//! refusal is a separate recorded decision.

use serde_json::json;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

/// What is printed when the staged diff cannot be read (no repository, no git): the scan is
/// observe-only, so this is a note and never a refusal.
const UNREADABLE: &str =
    "moai pre-commit-scan: the staged diff could not be read, nothing was scanned";

/// Whether one added line carries an access-token shape or a private-key header, by the live
/// write guard's rule. Given content and no path, the guard judges the secret rule alone.
fn line_carries_secret(line: &str) -> bool {
    crate::hook_guards::write_guard("Write", &json!({ "content": line }), Path::new(".")).is_some()
}

/// The files of `diff` (the output of `git diff --cached --unified=0`) whose added lines carry a
/// secret shape, each with its match count, in diff order. A file with no match is left out.
///
/// The header of each file ends at its first `@@` line: until then a `+++ ` line names the file,
/// after it every `+` line is content, so an added line that itself starts with `++ ` is still
/// scanned.
pub fn matches_by_file(diff: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut name = String::new();
    let mut in_hunk = false;
    let mut count = 0usize;
    fn flush(name: &str, count: &mut usize, out: &mut Vec<(String, usize)>) {
        if *count > 0 {
            out.push((name.to_string(), *count));
        }
        *count = 0;
    }
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            flush(&name, &mut count, &mut out);
            name.clear();
            in_hunk = false;
        } else if !in_hunk {
            if let Some(rest) = line.strip_prefix("+++ ") {
                name = file_name(rest);
            } else if line.starts_with("@@") {
                in_hunk = true;
            }
        } else if let Some(added) = line.strip_prefix('+') {
            if line_carries_secret(added) {
                count += 1;
            }
        }
    }
    flush(&name, &mut count, &mut out);
    out
}

/// The path a `+++ b/<path>` header names, without the `b/` prefix, the quotes git adds around an
/// unusual name and the tab git appends to a name with a space.
fn file_name(header: &str) -> String {
    let header = header.split('\t').next().unwrap_or(header);
    let header = header
        .strip_prefix('"')
        .and_then(|h| h.strip_suffix('"'))
        .unwrap_or(header);
    header.strip_prefix("b/").unwrap_or(header).to_string()
}

/// The line printed for one file. A name is printed as git gives it, but never when the name
/// itself carries a secret shape, and control characters become `?` so a name cannot drive the
/// terminal.
fn report_line(name: &str, count: usize) -> String {
    let shown = if line_carries_secret(name) {
        "(a file whose name looks like a secret)".to_string()
    } else {
        name.chars()
            .map(|c| if c.is_control() { '?' } else { c })
            .collect()
    };
    let lines = if count == 1 { "line" } else { "lines" };
    format!("moai pre-commit-scan: {shown}: {count} added {lines} look like a secret (not printed)")
}

/// Reads the staged diff of the repository in the current folder.
fn staged_diff() -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.args([
        "-c",
        "core.quotepath=off",
        "diff",
        "--cached",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--unified=0",
    ]);
    // The inherited git location and config variables must not redirect the read.
    crate::identity::scrub_git_env(&mut cmd);
    // Git runs the pre-commit hook with GIT_INDEX_FILE pointing at a temporary index that holds
    // what will be committed (`git commit -a`, `git commit <path>`), and sets the other location
    // variables for the hook too. Put exactly these four back so the scan reads that index;
    // config-injection and trace variables stay removed.
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
    ] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    let out = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Runs the scan over the staged diff of the current repository. Always exits 0.
pub fn run() -> ExitCode {
    match staged_diff() {
        Some(diff) => {
            for (name, count) in matches_by_file(&diff) {
                eprintln!("{}", report_line(&name, count));
            }
        }
        None => eprintln!("{UNREADABLE}"),
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A token-shaped line assembled at run time, never held whole in this file.
    fn token() -> String {
        format!("{}{}{}", "gh", "p_", "aB3x".repeat(9))
    }

    #[test]
    fn pre_commit_scan_parser_counts_added_lines_only() {
        let token = token();
        let diff = format!(
            "diff --git a/x.txt b/x.txt\nindex 1..2 100644\n--- a/x.txt\n+++ b/x.txt\n@@ -1,2 +1,2 @@\n-{token}\n+clean\n {token}\n+{token}\n+++ {token}\n"
        );
        // One real addition, and one added line that starts with `++ ` (shown as `+++ `).
        assert_eq!(matches_by_file(&diff), vec![("x.txt".to_string(), 2)]);
    }

    #[test]
    fn pre_commit_scan_parser_reads_the_name_with_a_space_and_a_quote() {
        let token = token();
        let diff = format!(
            "diff --git a/a b.txt b/a b.txt\n--- a/a b.txt\t\n+++ b/a b.txt\t\n@@ -0,0 +1 @@\n+{token}\ndiff --git a/q b/q\n--- /dev/null\n+++ \"b/q\\\"x\"\n@@ -0,0 +1 @@\n+{token}\n"
        );
        let found = matches_by_file(&diff);
        assert_eq!(found[0], ("a b.txt".to_string(), 1));
        assert_eq!(found[1], ("q\\\"x".to_string(), 1));
    }

    #[test]
    fn pre_commit_scan_report_line_hides_a_secret_name_and_control_characters() {
        let token = token();
        let line = report_line(&format!("{token}.txt"), 1);
        assert!(!line.contains(&token), "{line}");
        let line = report_line("a\u{1b}[31mb.txt", 2);
        assert!(!line.contains('\u{1b}'), "{line:?}");
        assert!(line.contains("2 added lines"), "{line}");
    }

    #[test]
    fn pre_commit_scan_rule_is_the_write_guards_and_only_its_secret_rule() {
        assert!(line_carries_secret(&token()));
        assert!(!line_carries_secret(
            "plain prose and the prefix ghp_ alone"
        ));
        // A path-shaped or code-shaped line is no secret: the guard's other rules need a path.
        assert!(!line_carries_secret("fn main() { println!(\"id_rsa\"); }"));
    }
}
