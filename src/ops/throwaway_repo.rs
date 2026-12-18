//! `throwaway-repo` (SPEC-20261217-check-tool-rules): a throwaway staging repository for
//! dangerous-path measurement. The logic is `moai_cli::throwaway_repo`.

use std::path::PathBuf;

/// Make a throwaway staging repository
///
/// Under the current worktree's build folder: creates `<worktree>/target/throwaway/<name>` and runs `git init` there as the first git
/// child, every child with the git identity variables scrubbed, then reads the result back —
/// `.git` must be a folder and `git rev-parse --show-toplevel` must name the same place —
/// before answering the absolute path with that evidence. The worktree root is read from the
/// git top level of `--project`, so a run from a linked worktree stages in that worktree's own
/// build folder. The name is one plain folder name (lower-case letters, digits and `-`, at
/// most 64 characters), never a path: a relative path, a nested place or a taken folder is
/// refused and nothing is made. It only makes and reads back; it has no option that forces,
/// deletes or resets anything.
#[derive(clap::Args)]
pub struct Args {
    /// The folder name under `target/throwaway`, for example `danger-1`.
    name: String,
    /// The project folder (any checkout of the repository).
    #[arg(long, default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "throwaway.repo";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    moai_cli::throwaway_repo::make(&args.project, &args.name)
}
