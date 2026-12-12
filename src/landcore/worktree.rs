//! The git operations on worktrees: the list, the private check worktree of a batch, and what the
//! follow step reads and writes in a checked-out tree.

use super::{git, git_text, Raw, Text};
use std::path::Path;

// ---- the worktrees of a repository -------------------------------------------------------------

/// Every worktree and what it has checked out.
pub(crate) fn list(project: &Path) -> Raw {
    git(project, &["worktree", "list", "--porcelain"])
}

/// A detached worktree at `work` that holds `commit`.
pub(crate) fn add_detached(project: &Path, work: &str, commit: &str) -> Text {
    git_text(project, &["worktree", "add", "--detach", work, commit])
}

/// Moves the detached worktree at `work` to `commit` so that a later check of a batch builds on the
/// folder of the earlier one: the tracked files become the ones of `commit`, the untracked files
/// that are not ignored are removed, and the ignored build folder stays. The worktree is the
/// batch's own, so nothing of anyone else's is lost.
pub(crate) fn move_detached(work: &Path, commit: &str) -> Text {
    git_text(work, &["checkout", "--detach", "--force", commit])?;
    git_text(work, &["clean", "-fdq"])
}

/// Removes the worktree at `work`, changes and all.
pub(crate) fn remove(project: &Path, work: &str) -> Text {
    git_text(project, &["worktree", "remove", "--force", work])
}

/// Drops the records of worktrees whose folder is gone.
pub(crate) fn prune(project: &Path) -> Text {
    git_text(project, &["worktree", "prune"])
}

/// The git folder, the common git folder and the top folder of `folder`, absolute, one per line.
pub(crate) fn folders(folder: &Path) -> Text {
    git_text(
        folder,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
            "--show-toplevel",
        ],
    )
}

/// Where `folder` is below the top of its worktree.
pub(crate) fn show_prefix(folder: &Path) -> Raw {
    git(folder, &["rev-parse", "--show-prefix"])
}

// ---- the state of a checked-out tree -----------------------------------------------------------

/// The commit `HEAD` names.
pub(crate) fn head(tree: &Path) -> Raw {
    git(tree, &["rev-parse", "HEAD"])
}

/// The git folder of the tree.
pub(crate) fn git_dir(tree: &Path) -> Raw {
    git(tree, &["rev-parse", "--absolute-git-dir"])
}

/// The `core.sparseCheckout` setting.
pub(crate) fn sparse_checkout(tree: &Path) -> Raw {
    git(tree, &["config", "--get", "core.sparseCheckout"])
}

/// The index entries with their tags, NUL separated.
pub(crate) fn entry_tags(tree: &Path) -> Raw {
    git(tree, &["ls-files", "-v", "-z"])
}

/// The tracked changes in porcelain v1 form.
pub(crate) fn tracked_status(tree: &Path) -> Raw {
    git(
        tree,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=no",
            "--no-renames",
        ],
    )
}

/// The names whose working copy differs from the index.
pub(crate) fn unstaged_names(tree: &Path) -> Raw {
    git(
        tree,
        &["diff", "--name-only", "-z", "--no-ext-diff", "--no-renames"],
    )
}

/// The raw records of what `from..to` changes.
pub(crate) fn raw_changes(tree: &Path, from: &str, to: &str) -> Raw {
    git(
        tree,
        &[
            "diff-tree",
            "-r",
            "--raw",
            "-z",
            "--no-renames",
            "--no-abbrev",
            from,
            to,
        ],
    )
}

/// Every path the commit `commit` tracks.
pub(crate) fn tracked_names(tree: &Path, commit: &str) -> Raw {
    git(tree, &["ls-tree", "-r", "--name-only", "-z", commit])
}

/// The untracked files under `path` that are not ignored, or the ignored ones with `ignored`.
pub(crate) fn untracked_under(tree: &Path, path: &str, ignored: bool) -> Raw {
    let mut args = vec![
        "--literal-pathspecs",
        "ls-files",
        "-z",
        "--exclude-standard",
        "--others",
    ];
    if ignored {
        args.push("--ignored");
    }
    args.extend_from_slice(&["--", path]);
    git(tree, &args)
}

/// The names where the index differs from the tree of `commit`.
pub(crate) fn staged_names(tree: &Path, commit: &str) -> Raw {
    git(
        tree,
        &[
            "diff-index",
            "--cached",
            "--name-only",
            "-z",
            "--no-renames",
            commit,
        ],
    )
}

/// Exit 0 when the index is the tree of `commit`.
pub(crate) fn index_equals(tree: &Path, commit: &str) -> Raw {
    git(tree, &["diff-index", "--cached", "--quiet", commit])
}

// ---- the two-tree merge ------------------------------------------------------------------------

/// The dry run of [`read_tree`].
pub(crate) fn read_tree_dry_run(tree: &Path, from: &str, to: &str) -> Raw {
    git(tree, &["read-tree", "-m", "-u", "-n", from, to])
}

/// Brings the index and the files from `from` to `to`.
pub(crate) fn read_tree(tree: &Path, from: &str, to: &str) -> Raw {
    git(tree, &["read-tree", "-m", "-u", from, to])
}
