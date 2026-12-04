//! `project-update-keep`: settle the `keep-project-files` choice of a held generation step by
//! recording the running build in the generation manifest. The logic is
//! `moai_cli::project_update::keep`.

use std::path::PathBuf;

/// Keep the project files of a held generation step and clear the update mark
///
/// Settle the `keep-project-files` choice a `project-update-plan` preview offers on a held
/// generation step: the running build is recorded in
/// `.moai/manifests/generation.json` (`generator_version`), with the rule every apply records
/// by, so the status line's update mark clears. The project agent and skill files the
/// manifest owns stay as they are, and every other manifest field stays as it was. Nothing
/// but that one file is written. The command refuses, with nothing written, when the update
/// preview can still build a plan (its generation step then offers the real keep choice, a
/// whole `generation-apply`), when the manifest owns nothing unrebuildable, or when the state
/// folder or the manifest is a symbolic link. A manifest that already records this build or a
/// newer one answers `state: unchanged` and writes nothing.
#[derive(clap::Args)]
pub struct Args {
    /// The caller's reference for the user's approval.
    #[arg(long)]
    permission_reference: String,
    /// The project (default: the current folder).
    #[arg(default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "project_update.keep";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    moai_cli::project_update::keep::keep(&args.project, &args.permission_reference)
}
