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
/// A candidate whose top-level `node_modules` a tracked lockfile can rebuild names it as
/// `rebuildable_install` with the estimated bytes; the removal deletes it.
/// Deletes nothing; the answer's `plan_digest` is the confirm code, and `apply` carries the
/// ready-made `worktree-remove-apply` command line for after the user confirms the list.
#[derive(clap::Args)]
pub struct Args {
    project: PathBuf,
    /// Local ref of the integration branch, e.g. `origin/v4`; a worktree whose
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
    /// C-856 (REQ-1): the `next_cursor` of an earlier plan — this plan is the page after
    /// that candidate, so the pages walk the whole folder one confirm at a time.
    #[arg(long)]
    cursor: Option<String>,
    /// C-856 (REQ-1): the most candidates this page examines; past it the rest are `skip`
    /// and the answer names the page (cursor and remaining) for the next round.
    #[arg(long)]
    max_checked: Option<usize>,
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
        args.cursor.as_deref(),
        args.max_checked,
    )?;
    // guard-repoint stale_answer style: the apply line is ready-made, with a placeholder
    // where the reference of the user's confirmation goes. The digest it names is the plan's
    // own, so the apply refuses unless the repository is still the previewed one. The cursor
    // rides along (C-856 REQ-1): the apply bounds its recomputation to this page.
    let cursor_part = args
        .cursor
        .as_deref()
        // One shell word, as the `--line` words below: a cursor is a worktree path, which may
        // hold a space, a quote or `$` (SPEC-20261221-gc-plan-merged-clean REQ-8).
        .map(|c| format!("--cursor {} ", moai_cli::leader_pulse::shell_word(c)))
        .unwrap_or_default();
    // SPEC-20261213-worktree-remove-confirmed-lines REQ-3, REQ-4: one `--line` for each remove
    // candidate (the list the user confirms) and the options the preview ran with when they are
    // not the defaults, so the apply recomputes under the same inputs.
    let mut options = String::new();
    if args.recent_minutes != moai_cli::worktree_gc::DEFAULT_RECENT_MINUTES {
        options.push_str(&format!("--recent-minutes {} ", args.recent_minutes));
    }
    if args.budget_ms != moai_cli::worktree_gc::DEFAULT_BUDGET_MS {
        options.push_str(&format!("--budget-ms {} ", args.budget_ms));
    }
    if let Some(n) = args.max_checked {
        options.push_str(&format!("--max-checked {n} "));
    }
    let lines: String = answer["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["action"] == "remove")
        .filter_map(|c| {
            // One shell word: a path with a space, a quote or `$` must reach the apply whole.
            Some(format!(
                "--line {} ",
                moai_cli::leader_pulse::shell_word(&format!(
                    "{}:{}",
                    c["path"].as_str()?,
                    c["line_digest"].as_str()?
                ))
            ))
        })
        .collect();
    // SPEC-20261222-worktree-remove-apply-recheck REQ-5: the line runs wherever the user is, so
    // it names the primary checkout by its absolute path. The argument would not do: `.` is
    // whatever folder the line runs in, and a linked worktree may be one this apply removes.
    let primary = moai_cli::worktree_gc::primary_checkout(&args.project)?;
    answer["apply"] = serde_json::Value::String(format!(
        "moai worktree-remove-apply --integration-ref {} {}{}{}--plan-digest {} \
         --permission-reference <the user's confirmation reference> {}",
        args.integration_ref,
        options,
        cursor_part,
        lines,
        answer["plan_digest"].as_str().unwrap_or_default(),
        moai_cli::leader_pulse::shell_word(&primary.display().to_string()),
    ));
    Ok(answer)
}
