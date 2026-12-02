//! `worktree-remove-plan` (SPEC-20261201-worktree-remove-confirm): the read-only preview of
//! the landed worktrees the primary checkout's `.claude/worktrees/` folder can give up, with
//! the confirm code of the list and a ready-made apply command line.

use std::path::PathBuf;

/// Preview the worktrees that may be removed
///
/// Read-only removal preview (SPEC-20261201-worktree-remove-confirm): lists the linked
/// worktrees directly in the primary checkout's `.claude/worktrees/` that are merged into
/// `--integration-ref`, hold no reservation, no change, no lock, no process and no file
/// open, each with its reasons. A fact that cannot be established keeps the worktree out.
/// Deletes nothing; the answer's `plan_digest` is the confirm code, and `apply` carries the
/// ready-made `worktree-remove-apply` command line for after the user confirms the list.
#[derive(clap::Args)]
pub struct Args {
    project: PathBuf,
    /// Local ref of the integration branch, e.g. `origin/v2026.11.0`; a worktree whose
    /// HEAD it contains counts as merged. Nothing is fetched.
    #[arg(long)]
    integration_ref: String,
    /// A change newer than this many minutes keeps a worktree (design: 120).
    #[arg(long, default_value_t = moai_cli::worktree_gc::DEFAULT_RECENT_MINUTES)]
    recent_minutes: u64,
    /// Time budget in milliseconds; past it the remaining worktrees are `skip`.
    #[arg(long, default_value_t = moai_cli::worktree_gc::DEFAULT_BUDGET_MS)]
    budget_ms: u64,
    /// Test seam: the current time in Unix seconds instead of the clock.
    #[arg(long, hide = true)]
    now_unix: Option<u64>,
    /// The worktree cap the `cap` block reports against (default 25).
    #[arg(long, default_value_t = moai_cli::worktree_slot::MAX_WORKTREES)]
    max_worktrees: usize,
}

pub const OPERATION: &str = "worktree.remove.plan";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let mut answer = moai_cli::worktree_gc::plan_remove_place(
        &args.project,
        &args.integration_ref,
        std::time::Duration::from_secs(args.recent_minutes.saturating_mul(60)),
        std::time::Duration::from_millis(args.budget_ms),
        args.now_unix,
        args.max_worktrees,
    )?;
    // guard-repoint stale_answer style: the apply line is ready-made, with a placeholder
    // where the reference of the user's confirmation goes. The digest it names is the plan's
    // own, so the apply refuses unless the repository is still the previewed one.
    answer["apply"] = serde_json::Value::String(format!(
        "moai worktree-remove-apply --integration-ref {} --plan-digest {} \
         --permission-reference <the user's confirmation reference> {}",
        args.integration_ref,
        answer["plan_digest"].as_str().unwrap_or_default(),
        args.project.display(),
    ));
    Ok(answer)
}
