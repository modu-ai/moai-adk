//! `agents-merge-apply` (#2936 R10): merge a project's `AGENTS.local.md` into `CLAUDE.local.md`
//! after the user confirmed the plan. The logic is `moai_cli::agents_local_merge`.

use std::path::PathBuf;

/// Merge AGENTS.local.md into CLAUDE.local.md
///
/// Merge the text of `AGENTS.local.md` into `CLAUDE.local.md`, the personal file Claude Code
/// reads (#2936 R10), after the user confirmed `agents-merge-plan`: the text is added once at the
/// end of `CLAUDE.local.md` between two marker lines (the file is created when it is missing), the
/// one line `CLAUDE.local.md` goes into `.gitignore` when git does not ignore it yet, and a
/// receipt keeps the earlier files. The source file is not moved or deleted; `agents-merge-revert`
/// undoes a finished apply. A plan that warns Claude Code would stop reading `AGENTS.md` is
/// refused unless `--confirm-warnings` carries the token printed with that plan.
///
/// With `--pick move`, `--pick leave` or `--pick remove-originals` it applies that pick of
/// `agents-merge-plan --pick` instead, as one receipt (`agents-pick-…`): `move` writes the managed
/// block and copies the text of `AGENTS.md` and `AGENTS.local.md` into `CLAUDE.md` and
/// `CLAUDE.local.md`, `leave` writes nothing, `remove-originals` deletes the two originals once
/// their text is whole in the CLAUDE files and keeps their bytes in the receipt. No other pick
/// writes or deletes `AGENTS.md` or `AGENTS.local.md`.
///
/// Where a CLAUDE file (`CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md`) imports an
/// original, `move` copies only a text its CLAUDE file does not hold whole and then removes the
/// lines that hold only such imports. It is refused when an import shares its line or is an
/// absolute path, or when its text cannot be carried. `remove-originals` is refused while a CLAUDE
/// file imports either original.
///
/// While the root `CLAUDE.md` is a Go-generation instruction file, an apply without `--pick` is
/// refused and at most one pick is open: `remove-originals` when it is ready, otherwise `move`
/// while a CLAUDE file imports an original. That `move` writes no managed block, runs no
/// generation and moves no local rules file, and it is refused while `AGENTS.md` holds MoAI's
/// managed section. The preview prints no `apply` for these picks: run this command with the same
/// `--pick`, its `plan_digest` and a permission reference. Run `move` after the update preview's
/// `go-settings` and `go-state` steps have no command left; this command does not check that order.
/// A recorded `claude-md` `leave` goes stale when a source changes, so record it afterwards.
#[derive(clap::Args)]
pub struct Args {
    /// The `plan_digest` of the confirmed `agents-merge-plan`.
    #[arg(long)]
    plan_digest: String,
    /// The caller's reference for the user's approval.
    #[arg(long)]
    permission_reference: String,
    /// The `confirm_token` of a plan that carries a warning, passed only after the user read the
    /// warning and said yes to it.
    #[arg(long)]
    confirm_warnings: Option<String>,
    /// Apply this pick (`move`, `leave` or `remove-originals`) instead of the personal-file merge.
    #[arg(long)]
    pick: Option<String>,
    /// The project (default: the current folder).
    #[arg(default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "agents_merge.apply";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    if let Some(pick) = &args.pick {
        if args.confirm_warnings.is_some() {
            return Err(
                "invalid arguments: --confirm-warnings does not go with --pick; nothing was written"
                    .into(),
            );
        }
        return moai_cli::agents_local_merge::picks::apply(
            &args.project,
            pick,
            &args.plan_digest,
            &args.permission_reference,
        );
    }
    moai_cli::agents_local_merge::apply_confirmed(
        moai_cli::agents_local_merge::Kind::Local,
        &args.project,
        &args.plan_digest,
        &args.permission_reference,
        args.confirm_warnings.as_deref(),
    )
}
