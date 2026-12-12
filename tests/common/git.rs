//! The shared git fixture runner (#2352). Every test-side `git` invocation goes
//! through here so fixture repositories behave the same on every machine:
//!
//! - background maintenance is off (`gc.auto=0`, `maintenance.auto=false`) — a
//!   concurrent `git gc` can repack objects out from under a running assertion
//!   (#2082/#2092);
//! - the runner's global/system git config is ignored (`GIT_CONFIG_GLOBAL`/`SYSTEM`
//!   pointed at `/dev/null`), so user settings like `init.defaultBranch` cannot
//!   change a fixture's branch names;
//! - `LC_ALL=C` keeps git messages in English for stderr assertions.
//!
//! Identity is applied per fixture (the fixture layers add `-c user.name=…` args or
//! their own env), not here, because the test suites use two different identities.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Guard + cleanup args shared by every fixture git call.
fn base_args() -> [&'static str; 4] {
    ["-c", "gc.auto=0", "-c", "maintenance.auto=false"]
}

/// Starts a guarded git command without choosing its directory, identity or stdio.
/// Callers keep their existing command chain and output/assertion semantics.
pub fn command() -> Command {
    let mut command = Command::new("git");
    command
        .args(base_args())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("LC_ALL", "C");
    command
}

/// The `git` a test would run: the first `git` + [`std::env::consts::EXE_SUFFIX`] on `PATH` that
/// is an executable regular file. On Windows the suffix is `.exe`, which a bare `"git"` lookup
/// misses; the helper exists so the per-file copies of this lookup stop diverging. Panics when
/// nothing is found.
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn git_executable() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    let exe = format!("git{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&path)
        .map(|dir| dir.join(&exe))
        .find(|p| is_executable_file(p))
        .expect("a git on PATH")
}

/// The `PATH` value a test pins on a child so the programs the child starts resolve the same
/// way on every machine (card C-918): on unix the literal the suite pinned before this
/// helper, byte for byte; on Windows the folder of the machine's `git` first, then the
/// Windows system folders, because a POSIX literal leaves every spawn of the child without a
/// `git` ("git did not start: program not found").
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn path_env() -> String {
    path_env_with(&[])
}

/// The sbin flavor of [`path_env`]: on unix the literal that put the `sbin` folders first,
/// byte for byte; on Windows the same value as [`path_env`].
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn path_env_sbin() -> String {
    path_env_sbin_with(&[])
}

/// [`path_env`] with `prefixes` joined ahead of it, in order and with the platform's own
/// separator, so a stub or tool folder still wins over the system folders on every machine.
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn path_env_with(prefixes: &[&Path]) -> String {
    joined(prefixes, &path_tail())
}

/// [`path_env_sbin`] with `prefixes` joined ahead of it (see [`path_env_with`]).
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn path_env_sbin_with(prefixes: &[&Path]) -> String {
    joined(prefixes, &sbin_path_tail())
}

fn joined(prefixes: &[&Path], tail: &[PathBuf]) -> String {
    let all: Vec<PathBuf> = prefixes
        .iter()
        .map(|p| p.to_path_buf())
        .chain(tail.iter().cloned())
        .collect();
    std::env::join_paths(&all)
        .expect("a PATH component holds no separator")
        .to_string_lossy()
        .into_owned()
}

/// The system folders behind a pinned child's own folders, in the platform's search order.
#[cfg(unix)]
fn path_tail() -> Vec<PathBuf> {
    vec![PathBuf::from("/usr/bin"), PathBuf::from("/bin")]
}

#[cfg(unix)]
fn sbin_path_tail() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/usr/sbin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
        PathBuf::from("/sbin"),
    ]
}

/// Git first, then the folders a Windows child needs: `System32` (the system tools), the
/// Windows folder itself, `Wbem` and `WindowsPowerShell` (the script hosts a child shells out
/// to). The launcher fix (card C-913) is the precedent for putting git's folder first.
#[cfg(windows)]
fn path_tail() -> Vec<PathBuf> {
    let git_dir = git_executable()
        .parent()
        .expect("the resolved git executable has a parent directory")
        .to_path_buf();
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    vec![
        git_dir,
        root.join("System32"),
        root.clone(),
        root.join("System32").join("Wbem"),
        root.join("System32").join("WindowsPowerShell").join("v1.0"),
    ]
}

#[cfg(windows)]
fn sbin_path_tail() -> Vec<PathBuf> {
    path_tail()
}

/// Whether `path` names a regular file the platform can run; symlinks are followed, like the
/// per-file copies' `Path::is_file` check did.
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
fn is_executable_file(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => executable_mode(&meta),
        _ => false,
    }
}

/// The executable-bit half of [`is_executable_file`]; on Windows the `.exe` suffix already did
/// the work, so any regular file counts.
#[cfg(unix)]
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
fn executable_mode(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
fn executable_mode(_meta: &std::fs::Metadata) -> bool {
    true
}

/// The guarded result of one git call: success flag plus lossy text streams.
pub struct GitOut {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Strips a Windows verbatim path prefix from one command argument: `\\?\UNC\server\share\…`
/// becomes `\\server\share\…` and `\\?\C:\…` becomes `C:\…`. `fs::canonicalize` hands back the
/// verbatim form on Windows and git rejects it as a command argument (`fatal: could not create
/// leading directories of '//?/C:/…'`, `hostname contains invalid characters` for a remote), so
/// the runners below strip it before anything is spawned. The prefixes never occur on unix, so
/// this is a no-op there by construction.
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn plain(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    if let Some(rest) = path.strip_prefix(r"\\?\") {
        return rest.to_string();
    }
    path.to_string()
}

/// Runs git with the fixture guards and returns the raw outcome. No assertion —
/// for call sites that inspect the outcome themselves (tolerant probes, clones
/// whose failure is reported with context).
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn git_raw(dir: &Path, args: &[&str]) -> GitOut {
    let out = command()
        .args(args.iter().map(|arg| plain(arg)))
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .expect("spawn git");
    GitOut {
        success: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

/// Runs git with the fixture guards and returns the trimmed stdout; panics with the
/// stderr when the call fails.
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = git_raw(dir, args);
    assert!(out.success, "git {args:?} failed: {}", out.stderr);
    out.stdout.trim().to_string()
}

/// Runs git with the fixture guards and asserts success; for call sites that do not
/// need the output.
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn git_ok(dir: &Path, args: &[&str]) {
    let out = git_raw(dir, args);
    assert!(out.success, "git {args:?} failed: {}", out.stderr);
}

/// Runs git with the fixture guards and one pinned commit date pair (`GIT_AUTHOR_DATE`
/// / `GIT_COMMITTER_DATE` set to `<date> +0000`); asserts success. Deterministic-hash
/// fixtures (#2187 archive family) use this so their object ids stay stable.
#[allow(dead_code)] // adopted incrementally as test files convert to the helper
pub fn git_pinned(dir: &Path, args: &[&str], date: Option<&str>) {
    let mut cmd = command();
    cmd.args(args.iter().map(|arg| plain(arg)))
        .current_dir(dir)
        .stdin(Stdio::null());
    if let Some(d) = date {
        cmd.env("GIT_AUTHOR_DATE", format!("{d} +0000"))
            .env("GIT_COMMITTER_DATE", format!("{d} +0000"));
    }
    let out = cmd.output().expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Runs git in `dir` with the fixture identity and no signing, autocrlf, excludes file or
/// background maintenance; asserts success. Moved from `tests/product_cli.rs` unchanged
/// (#2834 R1) so the group test files share it.
#[allow(dead_code)] // only the product CLI group files use it
pub fn git_in(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(["-c", "core.excludesFile=/dev/null"])
        .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
        .arg("-C")
        .arg(dir)
        .args(args.iter().map(|arg| plain(arg)))
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {:?}", out.stderr);
}
