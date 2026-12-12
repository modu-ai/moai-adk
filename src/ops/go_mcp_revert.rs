//! `go-mcp-revert` (SPEC-20261210-v3-mcp-entries): undo one `go-mcp-apply`. The logic is
//! `moai_cli::go_mcp`.

use moai_cli::go_mcp::Target;
use std::path::PathBuf;

/// Undo a v3 MCP entry retire
///
/// Undo one `go-mcp-apply` while the file still holds the bytes the apply wrote: the file gets
/// its original bytes back from the backup and the receipt becomes `reverted`. A changed file,
/// or a receipt that is pending, rolled back, already reverted or unknown, writes nothing.
#[derive(clap::Args)]
pub struct Args {
    /// Which file: the project's `.mcp.json` or the home folder's `.claude.json`.
    #[arg(long, value_enum)]
    target: Target,
    /// The receipt id the apply printed.
    #[arg(long)]
    receipt: String,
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

pub const OPERATION: &str = "go_mcp.revert";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = args.home.or_else(home_from_env);
    moai_cli::go_mcp::revert(
        args.target,
        &args.project,
        home.as_deref(),
        &args.receipt,
        &args.permission_reference,
    )
}

/// `$HOME` when it is set and not empty.
fn home_from_env() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}
