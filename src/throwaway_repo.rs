//! The throwaway staging repository for dangerous-path measurement
//! (SPEC-20261217-check-tool-rules REQ-8..REQ-12).
//!
//! [`make`] creates `<worktree>/target/throwaway/<name>` and runs `git init` there as the
//! first git child, every child with the git identity variables scrubbed, then reads the
//! result back — `.git` must be a folder and `git rev-parse --show-toplevel` must name the
//! same place — before the answer carries the absolute path with that evidence. The worktree
//! root is read from the git top level of the project folder, so a run from a linked worktree
//! stages in that worktree's own build folder and never in the primary checkout or under the
//! user's home. The name is one plain folder name, never a path.
//!
//! The command only makes and reads back. There is no option that forces, deletes or resets
//! anything: the dangerous operations a measurement runs inside the staging repository stay
//! with the measurement, and the guard's questions about them are expected, not bypassed.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, String>;

/// The longest staging name.
pub const MAX_NAME: usize = 64;

/// The folder under the worktree root the staging repositories live in: the build folder the
/// repository rules already reserve for throwaway output, ignored by git.
pub const THROWAWAY_DIR: &str = "target/throwaway";

/// Why `name` is not one plain folder name, or `None` when it is: one to [`MAX_NAME`] characters
/// of lower-case letters, digits and `-`, not starting with `-`. A separator, a `.` or `..` part,
/// a drive or an absolute path all hold a character that is not allowed, so a relative path or a
/// nested place cannot be spelled. The same shape as a worktree name.
pub fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("the name is empty".into());
    }
    if name.starts_with('-') {
        return Some("the name starts with `-`".into());
    }
    if let Some(c) = name
        .chars()
        .find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-'))
    {
        return Some(format!(
            "the name holds {c:?}; only lower-case letters, digits and `-` are allowed, so a path, a `.` or `..` part and a nested place cannot be spelled"
        ));
    }
    if name.len() > MAX_NAME {
        return Some(format!("the name is longer than {MAX_NAME} characters"));
    }
    None
}

/// A refusal before the make: the wording marks it as an input refusal.
fn refused(detail: String) -> String {
    format!("throwaway refused: {detail}; nothing was made")
}

/// One git call in `dir` with the inherited git variables removed: the exit success, stdout and
/// the line of stderr that says why it failed.
fn git(dir: &Path, args: &[&str]) -> (bool, String, String) {
    let mut cmd = Command::new(crate::program::resolve("git"));
    cmd.args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::identity::scrub_git_env(&mut cmd);
    match cmd.output() {
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            let why = err
                .lines()
                .map(str::trim)
                .find(|l| l.starts_with("fatal:") || l.starts_with("error:"))
                .or_else(|| err.lines().map(str::trim).rfind(|l| !l.is_empty()))
                .unwrap_or("")
                .to_string();
            (
                out.status.success(),
                String::from_utf8_lossy(&out.stdout).trim().to_string(),
                why,
            )
        }
        Err(e) => (false, String::new(), format!("git did not start: {e}")),
    }
}

/// The worktree root `project` belongs to: what `git rev-parse --show-toplevel` answers there.
fn worktree_root(project: &Path) -> Result<PathBuf> {
    let (ok, out, why) = git(project, &["rev-parse", "--show-toplevel"]);
    if !ok {
        return Err(refused(format!(
            "{} is not inside a git repository ({})",
            project.display(),
            if why.is_empty() {
                "git answered nothing"
            } else {
                &why
            }
        )));
    }
    Ok(PathBuf::from(out))
}

/// Makes the staging repository `name` under the worktree root of `project` and reads it back.
/// Nothing is made when any check before the make refuses; a taken folder and a failed `git
/// init` refuse with the reason and leave the folder as it was.
pub fn make(project: &Path, name: &str) -> Result<Value> {
    if let Some(problem) = name_problem(name) {
        return Err(refused(format!("the name {name:?}: {problem}")));
    }
    let root = worktree_root(project)?;
    let target = root.join(THROWAWAY_DIR).join(name);
    let path_arg = target.to_string_lossy().to_string();
    if fs::symlink_metadata(&target).is_ok() {
        return Err(refused(format!(
            "the folder {path_arg} already exists; nothing was changed there"
        )));
    }
    fs::create_dir_all(&target)
        .map_err(|e| refused(format!("the folder {path_arg} cannot be created: {e}")))?;
    // The first git child of the make: an ordinary `git init`, nothing else.
    let (initialized, _, why) = git(&target, &["init"]);
    if !initialized {
        return Err(format!(
            "git init failed in {path_arg}: {why}; nothing was initialized and the empty folder is left in place"
        ));
    }
    read_back(&target)?;
    Ok(json!({
        "path": path_arg,
        "name": name,
        "root": root.to_string_lossy(),
        "git_dir": true,
        "toplevel": read_toplevel(&target),
        "first_child": "git init",
    }))
}

/// REQ-10: the repository must hold a `.git` folder and re-read its top level to the same
/// place; a read-back that does not match refuses with what was seen instead.
fn read_back(target: &Path) -> Result<()> {
    let path_arg = target.to_string_lossy().to_string();
    if !target.join(".git").is_dir() {
        return Err(format!(
            "the read-back of {path_arg} holds no .git folder; the staging repository is not verified"
        ));
    }
    let seen = read_toplevel(target);
    let same = std::fs::canonicalize(target)
        .map(|made| std::fs::canonicalize(&seen).is_ok_and(|s| s == made))
        .unwrap_or(false);
    if !same {
        return Err(format!(
            "the read-back of {path_arg} answers top level {seen}, not the staging folder; the staging repository is not verified"
        ));
    }
    Ok(())
}

/// The top level git answers for `target`, as a lossy path string (`""` when git fails).
fn read_toplevel(target: &Path) -> String {
    let (ok, out, _) = git(target, &["rev-parse", "--show-toplevel"]);
    if ok {
        out
    } else {
        String::new()
    }
}
