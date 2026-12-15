//! The compile check before the landing gate pushes (SPEC-20261214-land-gate-precompile REQ-1 to
//! REQ-4): `cargo check --all-targets --locked --offline` runs in the private worktree of the join
//! before the join goes to GitHub, so a join that does not compile is found in seconds on this
//! machine and no remote run is spent on it. The run is a pre-check only: a join that compiles,
//! and every case where the check cannot say, goes on to the gate as before.

use super::{append_log, run_logged, short, without_session, Checker, Result, Run};
use serde_json::json;
use std::io::Read;
use std::path::Path;

/// The arguments of the compile check.
const ARGS: [&str; 4] = ["check", "--all-targets", "--locked", "--offline"];

/// The most of the compiler's output that is read for its first error line.
const MAX_READ: u64 = 8 * 1024 * 1024;

/// What a compile check found: the first error line and the file it points at.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct CompileError {
    pub(super) first: String,
    pub(super) file: Option<String>,
}

/// Whether a line of the compiler's output is an error line: `error[E....]: ...` or `error: ...`
/// but not the two summary lines cargo adds after the errors.
fn is_error_line(line: &str) -> bool {
    let line = line.trim_start();
    (line.starts_with("error[") || line.starts_with("error:"))
        && !line.starts_with("error: could not compile")
        && !line.starts_with("error: aborting due to")
}

/// The path of a `--> path:line:col` location line, without line and column.
fn location(line: &str) -> Option<String> {
    let path = line.trim_start().strip_prefix("-->")?.trim();
    let mut parts = path.rsplitn(3, ':');
    let (col, row, file) = (parts.next()?, parts.next()?, parts.next());
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match file {
        Some(file) if digits(col) && digits(row) && !file.is_empty() => Some(file.to_string()),
        _ => Some(path.to_string()),
    }
}

/// The first compiler error of `text`: the first error line, and the file of the first location
/// line after it and before the next error line. `None` when the text holds no error line.
pub(super) fn parse_compile_errors(text: &str) -> Option<CompileError> {
    let mut lines = text.lines();
    let first = lines.by_ref().find(|l| is_error_line(l))?;
    let mut file = None;
    for line in lines {
        if is_error_line(line) {
            break;
        }
        if let Some(path) = location(line) {
            file = Some(path);
            break;
        }
    }
    Some(CompileError {
        first: first.trim().to_string(),
        file,
    })
}

/// How a compile check ended.
enum Outcome {
    /// The join compiles: the gate goes on.
    Compiles,
    /// The check could not say, and why: the gate goes on.
    NotRun(String),
    /// The join does not compile.
    Broken(CompileError),
}

/// The text of `log`, at most [`MAX_READ`] bytes.
fn read_log(log: &Path) -> String {
    let mut bytes = Vec::new();
    if let Ok(file) = std::fs::File::open(log) {
        let _ = file.take(MAX_READ).read_to_end(&mut bytes);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Runs the compile check in `work`, its output in `log`.
fn compile(work: &Path, log: &Path) -> Outcome {
    if !work.join("Cargo.toml").is_file() {
        return Outcome::NotRun("no Cargo.toml at the root of the join".to_string());
    }
    let _ = std::fs::remove_file(log);
    let started = without_session(|| run_logged(Path::new("cargo"), &ARGS, work, log));
    let status = match started {
        Err(why) => return Outcome::NotRun(why),
        Ok(Err(e)) => return Outcome::NotRun(format!("cargo cannot start: {e}")),
        Ok(Ok(status)) => status,
    };
    if status.success() {
        return Outcome::Compiles;
    }
    match parse_compile_errors(&read_log(log)) {
        Some(error) => Outcome::Broken(error),
        None => Outcome::NotRun("a failed run holds no compiler error line".to_string()),
    }
}

impl Checker<'_> {
    /// The compile check of the join `last`, run once on the real gate path before the push.
    /// `Ok(None)`: the gate goes on, as when the join compiles or the check could not say (a
    /// `precompile: not run: <why>` line goes into the gate log, REQ-3). `Ok(Some(run))`: the
    /// join does not compile; the run is a red one that holds the compiler's output, names no
    /// failing test and pushes nothing (REQ-2). `Err`: the slot or the private worktree could
    /// not be made, which refuses the check as the wide check would.
    pub(super) fn precompile(
        &mut self,
        last: &str,
        number: usize,
        base: &Path,
    ) -> Result<Option<Run>> {
        let stem = format!("{}-{number}", short(last));
        let work = self.prepare(base, last, number, None)?;
        let log = base.join(format!("{stem}-precompile.log"));
        match compile(&work, &log) {
            Outcome::Compiles => Ok(None),
            Outcome::NotRun(why) => {
                append_log(
                    &base.join(format!("{stem}-gate.log")),
                    &format!("precompile: not run: {why}\n"),
                );
                Ok(None)
            }
            Outcome::Broken(error) => Ok(Some(Run {
                exit: 1,
                log,
                scans_covered: false,
                logs: None,
                logs_note: Some("the precompile left no failing-test list".to_string()),
                gate: Some(json!({
                    "outcome": "precompile_red",
                    "error": error.first,
                    "file": error.file,
                })),
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = "   Compiling demo v0.1.0 (/w)\n\
        warning: unused variable: `x`\n --> src/lib.rs:1:1\n\
        error[E0425]: cannot find value `pace` in this scope\n  --> src/lib.rs:3:5\n   |\n3 |     pace\n\
        error: could not compile `demo` (lib) due to 1 previous error\n";

    /// SPEC-20261214-land-gate-precompile REQ-3: the first error line and the file after it.
    #[test]
    fn land_precompile_parse_takes_the_first_error_line_and_its_file() {
        let found = parse_compile_errors(REAL).unwrap();
        assert_eq!(
            found.first,
            "error[E0425]: cannot find value `pace` in this scope"
        );
        assert_eq!(found.file.as_deref(), Some("src/lib.rs"));
    }

    #[test]
    fn land_precompile_parse_skips_the_summary_lines() {
        assert!(parse_compile_errors(
            "error: could not compile `demo` (lib) due to 1 previous error\n\
             error: aborting due to 2 previous errors\n"
        )
        .is_none());
        assert!(parse_compile_errors("").is_none());
        assert!(parse_compile_errors("warning: odd\n --> src/a.rs:1:1\n").is_none());
    }

    #[test]
    fn land_precompile_parse_takes_a_plain_error_line_with_no_file() {
        let found =
            parse_compile_errors("error: linking with `cc` failed: exit status: 1\n").unwrap();
        assert_eq!(
            found.first,
            "error: linking with `cc` failed: exit status: 1"
        );
        assert_eq!(found.file, None);
    }

    /// A location line after the next error line belongs to that error, not to the first.
    #[test]
    fn land_precompile_parse_never_takes_the_file_of_a_later_error() {
        let found = parse_compile_errors(
            "error: cannot start\nerror[E0432]: unresolved import\n --> src/b.rs:2:3\n",
        )
        .unwrap();
        assert_eq!(found.first, "error: cannot start");
        assert_eq!(found.file, None);
    }

    #[test]
    fn land_precompile_parse_takes_a_windows_path_without_line_and_column() {
        let found = parse_compile_errors("error[E0425]: x\n --> C:\\w\\src\\lib.rs:3:5\n").unwrap();
        assert_eq!(found.file.as_deref(), Some("C:\\w\\src\\lib.rs"));
    }
}
