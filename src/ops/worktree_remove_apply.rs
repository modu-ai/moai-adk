//! `worktree-remove-apply` (SPEC-20261201-worktree-remove-confirm): removes the previewed
//! worktrees of `.claude/worktrees/` once the confirm code matches the recomputed plan and a
//! permission reference is given, then prunes once when at least one went.

use std::path::PathBuf;

/// Remove the confirmed worktrees
///
/// Act on a `worktree-remove-plan` (SPEC-20261201-worktree-remove-confirm): recomputes the
/// plan with the same inputs, refuses before any write unless its digest equals
/// `--plan-digest`, then removes each listed worktree (`git worktree remove` without
/// `--force`; the branch stays) after re-checking it right before the removal, and runs
/// `git worktree prune` once when at least one entry was removed. `--permission-reference`
/// is the reference of the user's confirmation of the list; the leader runs this command
/// on the user's own machine only after that confirmation.
#[derive(clap::Args)]
pub struct Args {
    project: PathBuf,
    #[arg(long)]
    integration_ref: String,
    #[arg(long, default_value_t = moai_cli::worktree_gc::DEFAULT_RECENT_MINUTES)]
    recent_minutes: u64,
    #[arg(long, default_value_t = moai_cli::worktree_gc::DEFAULT_BUDGET_MS)]
    budget_ms: u64,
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
    moai_cli::worktree_gc::apply_remove_place(
        &args.project,
        &args.integration_ref,
        std::time::Duration::from_secs(args.recent_minutes.saturating_mul(60)),
        std::time::Duration::from_millis(args.budget_ms),
        args.now_unix,
        &args.plan_digest,
        // Absent is refused by the shared validation, in the house wording, before the
        // recomputed plan or any write (SPEC-20261201-worktree-remove-confirm REQ-6, AC-3).
        args.permission_reference.as_deref().unwrap_or(""),
    )
}
