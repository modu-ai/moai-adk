//! `go-mcp-apply` (SPEC-20261210-v3-mcp-entries): retire the v3 `moai mcp-server` entry from a
//! project's `.mcp.json` or from `~/.claude.json` after the user confirmed the plan. The logic is
//! `moai_cli::go_mcp`.

use moai_cli::go_mcp::Target;
use std::path::PathBuf;

/// Retire the v3 moai mcp-server entry
///
/// Remove the Go-generation `mcpServers.moai` entry after the user confirmed `go-mcp-plan`: the
/// original bytes are saved as a backup next to a receipt first, only that member and its comma
/// are cut (every other byte stays as it was), and both files are read back. A stale digest, a
/// rejected permission reference or a file that changed since the plan leaves the file as it
/// was. Close open Claude Code sessions before `--target user`: a running session rewrites
/// `~/.claude.json`. `go-mcp-revert` undoes a finished apply.
#[derive(clap::Args)]
pub struct Args {
    /// Which file: the project's `.mcp.json` or the home folder's `.claude.json`.
    #[arg(long, value_enum)]
    target: Target,
    /// The `plan_digest` of the confirmed `go-mcp-plan`.
    #[arg(long)]
    plan_digest: String,
    /// The caller's reference for the user's approval.
    #[arg(long)]
    permission_reference: String,
    /// The HOME to use for `--target user` (default `$HOME`). Tests pass a temporary folder.
    #[arg(long)]
    home: Option<PathBuf>,
    /// The project (default: the current folder).
    #[arg(default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "go_mcp.apply";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = args.home.or_else(home_from_env);
    moai_cli::go_mcp::apply(
        args.target,
        &args.project,
        home.as_deref(),
        &args.plan_digest,
        &args.permission_reference,
    )
}

/// `$HOME` when it is set and not empty.
fn home_from_env() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}
