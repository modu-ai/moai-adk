//! `worktree-remove-apply` (SPEC-20261201-worktree-remove-confirm): removes the previewed
//! worktrees of `.claude/worktrees/` once the confirm code matches the recomputed plan and a
//! permission reference is given, then prunes once when at least one went.

use std::path::PathBuf;

/// Remove the confirmed worktrees
///
/// Act on a `worktree-remove-plan` (SPEC-20261201-worktree-remove-confirm): recomputes the
/// plan with the same inputs, refuses before any write unless its digest equals
/// `--plan-digest`, then removes each listed worktree (`git worktree remove` without
/// `--force`) after re-checking it right before the removal, and runs
/// `git worktree prune` once when at least one entry was removed. After that prune the branch of
/// each removed worktree goes too (SPEC-20261219-merged-branch-gc) — `git branch -d` only, and
/// only when the `branch-gc-plan` rules, read once after the removals, list it as `delete`:
/// merged into the integration ref, checked out nowhere, named by no active card reservation and
/// not a preserved name. Each removed result carries a `branch` entry (`deleted`, `kept`, `absent`
/// or `failed`, with the name, the tip and the reasons); a kept or failed branch never undoes the
/// removal. A detached worktree has no branch (`absent`), and a call that removes nothing runs no
/// branch command. The deleted branch's tip is inside the integration tip, so
/// `git branch <name> <tip>` brings it back. `--permission-reference`
/// is the reference of the user's confirmation of the list; the leader runs this command
/// on the user's own machine only after that confirmation. A listed `node_modules` is read
/// again and deleted, without following links, before the worktree goes.
///
/// C-856 (SPEC-20261210-cleanup-pages REQ-2): `--cursor` takes the plan's `next_cursor` and
/// bounds the recomputation to that page, so the apply examines the page the user confirmed
/// instead of starting over and landing on a different page.
/// SPEC-20261213-worktree-remove-confirmed-lines: `--line <path>:<line_digest>` (repeat) is the
/// list the user confirmed, as the plan's own apply line prints it. With it the command acts on
/// those worktrees only: it recomputes just them, skips a line that changed since the preview or
/// whose worktree is gone, and removes the rest after the re-check right before each removal;
/// `--plan-digest` must be the plan's code of exactly that list. `--cursor` and `--max-checked`
/// are not read then. Without `--line` the whole plan is recomputed and compared as before.
#[derive(clap::Args)]
pub struct Args {
    project: PathBuf,
    #[arg(long)]
    integration_ref: String,
    #[arg(long, default_value_t = moai_cli::worktree_gc::DEFAULT_RECENT_MINUTES)]
    recent_minutes: u64,
    #[arg(long, default_value_t = moai_cli::worktree_gc::DEFAULT_BUDGET_MS)]
    budget_ms: u64,
    /// The plan's `next_cursor` (SPEC-20261210-cleanup-pages REQ-2): recompute from that
    /// candidate onward — the same page the user confirmed.
    #[arg(long)]
    cursor: Option<String>,
    /// C-856 (REQ-2): the check cap the confirmed plan ran with — the recomputation must
    /// carry it, so the digest compares the same page.
    #[arg(long)]
    max_checked: Option<usize>,
    /// One confirmed line `<path>:<line_digest>` of the plan's apply line (repeat for each).
    #[arg(long = "line", value_name = "PATH:DIGEST")]
    lines: Vec<String>,
    /// Test seam: the current time in Unix seconds instead of the clock.
    #[arg(long, hide = true)]
    now_unix: Option<u64>,
    #[arg(long)]
    plan_digest: String,
    /// Given again by the ready-made apply line of the plan; left out, the answer is the
    /// `permission reference required` refusal of the shared validation, before any write.
    #[arg(long)]
    permission_reference: Option<String>,
}

pub const OPERATION: &str = "worktree.remove.apply";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    if !args.lines.is_empty() {
        return moai_cli::worktree_gc::apply_remove_lines(
            &args.project,
            &args.integration_ref,
            std::time::Duration::from_secs(args.recent_minutes.saturating_mul(60)),
            std::time::Duration::from_millis(args.budget_ms),
            args.now_unix,
            &args.lines,
            &args.plan_digest,
            args.permission_reference.as_deref().unwrap_or(""),
        );
    }
    moai_cli::worktree_gc::apply_remove_place(
        &args.project,
        &args.integration_ref,
        std::time::Duration::from_secs(args.recent_minutes.saturating_mul(60)),
        std::time::Duration::from_millis(args.budget_ms),
        args.now_unix,
        args.cursor.as_deref(),
        args.max_checked,
        &args.plan_digest,
        // Absent is refused by the shared validation, in the house wording, before the
        // recomputed plan or any write (SPEC-20261201-worktree-remove-confirm REQ-6, AC-3).
        args.permission_reference.as_deref().unwrap_or(""),
    )
}
