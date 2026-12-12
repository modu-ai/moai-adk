//! A lane's worktree in one command (SPEC-20261124-lane-worktree-command).
//!
//! [`make`] adds `<primary checkout>/.claude/worktrees/<name>` on a new branch cut from the
//! integration branch (or a named base), then reads `git worktree list --porcelain` again and
//! answers the absolute path only when the list holds that path on the new branch at the base
//! commit and the folder exists. The primary checkout is read from the git common directory, so
//! a run from inside a linked worktree still makes the folder in the primary's place and never
//! below the folder it was run in; the name is one plain folder name, never a path.
//!
//! The linked-worktree count and the free disk share are checked against the worktree-slot
//! caps before anything is made. Over the cap or under the floor the command warns and still
//! makes the worktree, because repositories that already sit over the cap (this one does)
//! must not have their lanes freeze; `enforce` turns the warning into a refusal with the
//! cleanup preview named instead.
//!
//! The command only makes and reads back. There is no option that forces, deletes, prunes or
//! moves a worktree, and a read-back that does not match leaves the folder where it is and says
//! so: removing it is for a person or for `worktree-gc-*`.

use crate::worktree_slot::{
    common_dir, free_percent, linked, primary_of, same, MAX_WORKTREES, MIN_FREE_PERCENT, SLOT_DIR,
};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, String>;

/// The longest worktree name.
pub const MAX_NAME: usize = 64;

/// Why `name` is not one plain folder name, or `None` when it is: one to [`MAX_NAME`] characters
/// of lower-case letters, digits and `-`, not starting with `-`. A separator, a `.` or `..` part,
/// a drive or an absolute path all hold a character that is not allowed, so a relative path or a
/// nested place cannot be spelled.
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

/// A refusal before the add: nothing was made, and the wording marks it as an input refusal.
fn refused(detail: String) -> String {
    format!("worktree refused: {detail}; nothing was made")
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

/// The commit `rev` names in `dir`, or `None`.
fn commit_of(dir: &Path, rev: &str) -> Option<String> {
    let spec = format!("{rev}^{{commit}}");
    let (ok, out, _) = git(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &spec,
        ],
    );
    (ok && crate::gate::is_full_sha(&out)).then_some(out)
}

/// Whether `branch` is a valid branch name that git would not rewrite.
fn branch_name_ok(dir: &Path, branch: &str) -> bool {
    // `refs/...` would make `refs/heads/refs/...`, a branch nobody means.
    if branch.is_empty() || branch.starts_with('-') || branch.starts_with("refs/") {
        return false;
    }
    let (ok, out, _) = git(dir, &["check-ref-format", "--branch", branch]);
    ok && out == branch
}

/// Makes the worktree `name` on the new branch `branch` and reads it back. `base` is the commit
/// the branch starts at; without it the integration branch's tip is used. Nothing is made when
/// any check before the add refuses. With `enforce` the linked-worktree cap and the free-disk
/// floor refuse the make; without it the same breach only warns in the answer, because a
/// repository that already sits over the cap must not have its lanes freeze.
pub fn make(
    project: &Path,
    name: &str,
    branch: &str,
    base: Option<&str>,
    enforce: bool,
) -> Result<Value> {
    if let Some(problem) = name_problem(name) {
        return Err(refused(format!("the name {name:?}: {problem}")));
    }
    let common = common_dir(project)?;
    let primary = primary_of(&common)?;
    let target = primary.join(SLOT_DIR).join(name);
    crate::home_workdir::place_verdict(&primary, &target).map_err(|r| r.detail)?;
    if fs::symlink_metadata(&target).is_ok() {
        return Err(refused(format!(
            "the folder {} already exists",
            target.display()
        )));
    }
    if !branch_name_ok(&primary, branch) {
        return Err(refused(format!("{branch:?} is not a usable branch name")));
    }
    if commit_of(&primary, &format!("refs/heads/{branch}")).is_some() {
        return Err(refused(format!("the branch {branch} already exists")));
    }
    let (sha, from) = match base {
        Some(b) => (
            commit_of(&primary, b).ok_or_else(|| {
                refused(format!("the base {b:?} names no commit of this repository"))
            })?,
            format!("--base {b}"),
        ),
        None => {
            let integration = crate::card::landed::integration_branch(project).map_err(|e| {
                refused(format!(
                    "no integration branch is known ({e}); give --base <ref>"
                ))
            })?;
            let tip = crate::card::landed::tip_of(project, &integration).map_err(refused)?;
            (tip, format!("integration branch {integration}"))
        }
    };
    let linked_list = linked(&primary)?;
    let count = linked_list.len();
    let free = free_percent(&primary)?;
    if let Some(detail) = limits_refusal(count, free, enforce) {
        return Err(refused(detail));
    }
    let warning = limits_warning(count, free);
    crate::home_workdir::ensure_place_ignored(&primary).map_err(refused)?;
    let path_arg = target.to_string_lossy().to_string();
    let (added, _, why) = git(
        &primary,
        &["worktree", "add", "-b", branch, &path_arg, &sha],
    );
    if !added {
        return Err(format!("git worktree add failed: {why}; nothing was made"));
    }
    read_back(&primary, &target, branch, &sha)?;
    // SPEC-20261207-worktree-include-copy: the git-ignored files the primary's include list
    // selects; a list that cannot be used or a copy that fails is named, never a failure here.
    let include = crate::worktree_include::copy_selected(&primary, &target);
    Ok(json!({
        "path": path_arg,
        "name": name,
        "branch": branch,
        "base": sha,
        "head": sha,
        "from": from,
        "primary": primary.to_string_lossy(),
        "warning": warning,
        "include": include,
    }))
}

/// The refusal detail when enforcement is on and the linked-worktree count or the free disk
/// share breaks the caps; `None` when they hold or enforcement is off. Both details name the
/// cleanup preview command that lists what can be removed.
fn limits_refusal(count: usize, free: u64, enforce: bool) -> Option<String> {
    if !enforce {
        return None;
    }
    if count >= MAX_WORKTREES {
        return Some(format!(
            "the repository holds {count} linked worktrees, over the cap of {MAX_WORKTREES}; \
             see `moai worktree-remove-plan --integration-ref <ref>` for what can be removed"
        ));
    }
    if free < MIN_FREE_PERCENT {
        return Some(format!(
            "the disk holding the worktrees has {free}% free, under the floor of \
             {MIN_FREE_PERCENT}%; see `moai worktree-remove-plan --integration-ref <ref>` for \
             what can be removed"
        ));
    }
    None
}

/// The warning for the same breach when enforcement is off: the worktree is made anyway and
/// the cleanup preview is named, so an over-cap repository keeps its lanes working while the
/// count is visible on every make.
fn limits_warning(count: usize, free: u64) -> Option<String> {
    if count >= MAX_WORKTREES {
        return Some(format!(
            "the repository holds {count} linked worktrees, over the cap of {MAX_WORKTREES}; \
             the worktree was made anyway — see `moai worktree-remove-plan --integration-ref \
             <ref>` for what can be removed"
        ));
    }
    if free < MIN_FREE_PERCENT {
        return Some(format!(
            "the disk holding the worktrees has {free}% free, under the floor of \
             {MIN_FREE_PERCENT}%; the worktree was made anyway — see `moai worktree-remove-plan \
             --integration-ref <ref>` for what can be removed"
        ));
    }
    None
}

/// The second read: `git worktree list --porcelain` must hold `target` on `refs/heads/<branch>`
/// at `sha`, and the folder must exist. A mismatch names the path it leaves in place.
fn read_back(primary: &Path, target: &Path, branch: &str, sha: &str) -> Result<()> {
    let listed = linked(primary)?;
    let entry = listed.iter().find(|e| same(&e.path, target));
    // The parser gives a branch without its `refs/heads/` prefix.
    let holds = entry
        .is_some_and(|e| e.branch.as_deref() == Some(branch) && e.head.as_deref() == Some(sha));
    if holds && target.is_dir() {
        return Ok(());
    }
    Err(format!(
        "the worktree at {} was added but `git worktree list` does not hold it on {branch} at {sha} \
         (or its folder is missing); it was left in place and nothing was deleted",
        target.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::{limits_refusal, limits_warning, name_problem, MAX_NAME};

    #[test]
    fn limits_refuse_over_the_cap_and_under_the_floor_only_when_enforced() {
        // Over the cap: enforced refuses with the count and the cleanup preview named.
        let over = limits_refusal(30, 40, true).unwrap();
        assert!(over.contains("30 linked worktrees"), "{over}");
        assert!(over.contains("worktree-remove-plan"), "{over}");
        // Under the floor: enforced refuses with the free share named.
        let under = limits_refusal(10, 5, true).unwrap();
        assert!(under.contains("5% free"), "{under}");
        assert!(under.contains("worktree-remove-plan"), "{under}");
        // Enforcement off: no refusal in either breach — the warning carries it instead.
        assert_eq!(limits_refusal(30, 5, false), None);
        // Within the caps: no refusal even when enforced.
        assert_eq!(limits_refusal(10, 40, true), None);
    }

    #[test]
    fn limits_warning_names_the_breach_and_the_preview() {
        let over = limits_warning(30, 40).unwrap();
        assert!(over.contains("30 linked worktrees"), "{over}");
        assert!(over.contains("made anyway"), "{over}");
        assert!(over.contains("worktree-remove-plan"), "{over}");
        let under = limits_warning(10, 5).unwrap();
        assert!(under.contains("made anyway"), "{under}");
        assert_eq!(limits_warning(10, 40), None);
    }

    #[test]
    fn plain_names_pass_and_path_shaped_names_do_not() {
        for ok in ["lane-a", "a", "x1-y2", &"a".repeat(MAX_NAME)] {
            assert_eq!(name_problem(ok), None, "{ok}");
        }
        for bad in [
            "",
            "a/b",
            "..",
            ".",
            "A",
            "-a",
            "a b",
            "a.b",
            "/abs",
            &"a".repeat(MAX_NAME + 1),
        ] {
            assert!(name_problem(bad).is_some(), "{bad:?}");
        }
    }
}
