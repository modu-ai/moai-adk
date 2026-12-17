//! The git boundary of the landing commands (SPEC-20261129-landing-engine-boundary): one named
//! function per git operation, each holding its argument list. A caller passes values and reads
//! the exit status and words its own errors. `Output` is the raw result; a `String` result is
//! stdout, or `git <verb> failed: <stderr>`. The operations on a checked-out tree are in
//! [`worktree`]. This module imports no card code and no ledger code.

mod run;
pub(crate) mod worktree;

pub(crate) use run::{git, git_text};

use run::{git_no_prompt, git_with_stdin};

use std::path::Path;
use std::process::Output;

type Raw = Result<Output, String>;
type Text = Result<String, String>;

// ---- revisions and history ---------------------------------------------------------------------

/// `rev-parse --verify --quiet <rev>`.
pub(crate) fn verify(project: &Path, rev: &str) -> Raw {
    git(project, &["rev-parse", "--verify", "--quiet", rev])
}

/// The tree of `commit`.
pub(crate) fn tree_of(project: &Path, commit: &str) -> Text {
    git_text(project, &["rev-parse", &format!("{commit}^{{tree}}")])
}

/// `commit` and its parents on one line.
pub(crate) fn parents_line(project: &Path, commit: &str) -> Text {
    git_text(project, &["rev-list", "--parents", "-n", "1", commit])
}

/// The merge base of `a` and `b`, raw.
pub(crate) fn merge_base(project: &Path, a: &str, b: &str) -> Raw {
    git(project, &["merge-base", a, b])
}

/// The merge base of `a` and `b`, as text.
pub(crate) fn merge_base_text(project: &Path, a: &str, b: &str) -> Text {
    git_text(project, &["merge-base", a, b])
}

/// Exit 0 when `a` is an ancestor of `b`, 1 when it is not.
pub(crate) fn is_ancestor(project: &Path, a: &str, b: &str) -> Raw {
    git(project, &["merge-base", "--is-ancestor", a, b])
}

/// The commits that reach one of `known` and not `tip`.
pub(crate) fn rev_list_not(project: &Path, known: &[&str], tip: &str) -> Raw {
    let mut args: Vec<&str> = vec!["rev-list"];
    args.extend(known.iter().copied());
    args.extend(["--not", tip]);
    git(project, &args)
}

/// The commits of `range` on the first-parent line.
pub(crate) fn first_parent_list(project: &Path, range: &str) -> Raw {
    git(project, &["rev-list", "--first-parent", range])
}

/// The number of commits of `range`.
pub(crate) fn commit_count(project: &Path, range: &str) -> Raw {
    git(project, &["rev-list", "--count", range])
}

/// Hash and subject of at most `limit` commits of `tip` that are not in `base`.
pub(crate) fn log_subjects(project: &Path, tip: &str, base: &str, limit: usize) -> Raw {
    let max = format!("--max-count={limit}");
    git(
        project,
        &[
            "log",
            &max,
            "--format=%H %s",
            "--end-of-options",
            tip,
            &format!("^{base}"),
            "--",
        ],
    )
}

/// A `git log --patch` text of a range, as `patch-id --stable` wants it on its standard input.
pub(crate) fn log_patch_text(project: &Path, range: &str, limit: usize) -> Raw {
    let max = format!("--max-count={limit}");
    git(
        project,
        &[
            "log",
            "--patch",
            "--no-color",
            "--first-parent",
            &max,
            "--end-of-options",
            range,
        ],
    )
}

/// The patch ids of a `git log --patch` text: `patch-id --stable` reads the text on its standard
/// input and answers one `<patch-id> <commit-id>` line per commit (SPEC-20261204-stale-base-join-guidance
/// REQ-4).
pub(crate) fn patch_ids_of(project: &Path, log_text: &str) -> Raw {
    git_with_stdin(project, &["patch-id", "--stable"], log_text)
}

/// Hash and `Moai-Spec` trailers of at most `limit` commits reachable from `tip`.
pub(crate) fn log_spec_trailers(project: &Path, tip: &str, limit: usize) -> Raw {
    let limit = format!("--max-count={limit}");
    git(
        project,
        &[
            "log",
            &limit,
            "--format=%H%x1f%(trailers:key=Moai-Spec,valueonly,separator=%x1e)",
            "--end-of-options",
            tip,
            "--",
        ],
    )
}

/// Hash and `Moai-Spec` trailers of each commit of `range` that is not a merge, in the format of
/// [`log_spec_trailers`]. Git's own trailer parsing reads the values.
pub(crate) fn log_range_spec_trailers(project: &Path, range: &str) -> Raw {
    git(
        project,
        &[
            "log",
            "--no-merges",
            "--format=%H%x1f%(trailers:key=Moai-Spec,valueonly,separator=%x1e)",
            "--end-of-options",
            range,
            "--",
        ],
    )
}

/// Hash, parents and message of each commit of `range`.
pub(crate) fn log_messages(project: &Path, range: &str) -> Text {
    git_text(project, &["log", "--format=%H%x1f%P%x1f%B%x1e", range])
}

// ---- changes between commits -------------------------------------------------------------------

/// The names `range` changes.
pub(crate) fn diff_names(project: &Path, range: &str) -> Raw {
    git(project, &["diff", "--name-only", range])
}

/// The names `base..head` changes, NUL separated, without rename detection.
pub(crate) fn changed_names(project: &Path, base: &str, head: &str) -> Text {
    git_text(
        project,
        &["diff", "--name-only", "--no-renames", "-z", base, head],
    )
}

/// The unified diff from `base` to `head` with no context lines and no rename detection, the text
/// the weakened-test scan reads.
pub(crate) fn diff_text(project: &Path, base: &str, head: &str) -> Text {
    git_text(
        project,
        &[
            "diff",
            "--no-ext-diff",
            "--no-color",
            "--no-renames",
            "--unified=0",
            base,
            head,
        ],
    )
}

/// [`changed_names`] with every path from the top of the repository.
pub(crate) fn changed_names_from_top(project: &Path, base: &str, head: &str) -> Raw {
    git(
        project,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "--no-relative",
            "-z",
            base,
            head,
        ],
    )
}

/// The names that differ between the trees `a` and `b`.
pub(crate) fn tree_diff_names(project: &Path, a: &str, b: &str) -> Text {
    git_text(
        project,
        &["diff-tree", "-r", "--name-only", "--no-renames", "-z", a, b],
    )
}

// ---- objects -----------------------------------------------------------------------------------

/// The text of `path` (relative to the project folder) as `commit` holds it.
pub(crate) fn show_file(project: &Path, commit: &str, path: &str) -> Raw {
    git(project, &["show", &format!("{commit}:./{path}")])
}

/// The entry `commit` holds at `path` (relative to the project folder).
pub(crate) fn tree_entry(project: &Path, commit: &str, path: &str) -> Raw {
    let at = format!("./{path}");
    git(project, &["ls-tree", "-z", commit, "--", &at])
}

/// The bytes of the blob `object`.
pub(crate) fn blob(project: &Path, object: &str) -> Raw {
    git(project, &["cat-file", "blob", object])
}

/// What each name on a line of `input` is.
pub(crate) fn batch_check(project: &Path, input: &str) -> Raw {
    run::git_with_stdin(project, &["cat-file", "--batch-check"], input)
}

/// The text of `path` at `rev` when it is a regular file (`gate::regular_file_text`).
pub(crate) fn regular_file_text(project: &Path, rev: &str, path: &str) -> Option<String> {
    crate::gate::regular_file_text(|args| git_text(project, args).ok(), rev, path)
}

// ---- merges and references ---------------------------------------------------------------------

/// The merge tree of `first` and `second`, raw: exit 1 is a conflict.
pub(crate) fn merge_tree(project: &Path, first: &str, second: &str) -> Raw {
    git(
        project,
        &["merge-tree", "--write-tree", "--no-messages", first, second],
    )
}

/// The merge tree of `first` and `second` with the names of the conflicting files only, raw: exit
/// 1 is a conflict, and the lines after the tree id up to the empty line are the file names
/// (`card overlap`, SPEC-20261209-card-overlap-merge-tree REQ-4).
pub(crate) fn merge_tree_names(project: &Path, first: &str, second: &str) -> Raw {
    git(
        project,
        &[
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            first,
            second,
        ],
    )
}

/// The merge tree of `first` and `second`, as text.
pub(crate) fn merge_tree_text(project: &Path, first: &str, second: &str) -> Text {
    git_text(
        project,
        &["merge-tree", "--write-tree", "--no-messages", first, second],
    )
}

/// A merge commit of `tree` with the parents `first` and `second`.
pub(crate) fn commit_tree(
    project: &Path,
    tree: &str,
    first: &str,
    second: &str,
    message: &str,
) -> Text {
    git_text(
        project,
        &[
            "commit-tree",
            tree,
            "-p",
            first,
            "-p",
            second,
            "-m",
            message,
        ],
    )
}

/// Moves `full_ref` from `old` to `new` by git's compare-and-swap.
pub(crate) fn update_ref(
    project: &Path,
    message: &str,
    full_ref: &str,
    new: &str,
    old: &str,
) -> Raw {
    git(project, &["update-ref", "-m", message, full_ref, new, old])
}

/// [`update_ref`] that never writes through a symbolic ref: `full_ref` itself is what moves.
pub(crate) fn update_ref_no_deref(
    project: &Path,
    message: &str,
    full_ref: &str,
    new: &str,
    old: &str,
) -> Raw {
    git(
        project,
        &[
            "update-ref",
            "--no-deref",
            "-m",
            message,
            full_ref,
            new,
            old,
        ],
    )
}

/// Exit 0 when `name` is a symbolic ref (its target is the output), 1 when it is not.
pub(crate) fn symbolic_target(project: &Path, name: &str) -> Raw {
    git(project, &["symbolic-ref", "-q", name])
}

// ---- the remote --------------------------------------------------------------------------------

/// Where `refs/heads/<branch>` of `remote` stands: `ls-remote`, with no credential prompt.
pub(crate) fn ls_remote_branch(project: &Path, remote: &str, full_ref: &str) -> Raw {
    git_no_prompt(project, &["ls-remote", "--", remote, full_ref])
}

/// Fetches the objects of `full_ref` from `remote`, with no tags and no credential prompt.
pub(crate) fn fetch_branch(project: &Path, remote: &str, full_ref: &str) -> Raw {
    git_no_prompt(
        project,
        &["fetch", "--quiet", "--no-tags", "--", remote, full_ref],
    )
}
