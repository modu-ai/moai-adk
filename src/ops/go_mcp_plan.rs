//! `go-mcp-plan` (SPEC-20261210-v3-mcp-entries): what retiring the v3 `moai mcp-server` entry
//! from a project's `.mcp.json` or from `~/.claude.json` would do. Reads only; the logic is
//! `moai_cli::go_mcp`.

use moai_cli::go_mcp::Target;
use std::path::PathBuf;

/// Preview retiring the v3 moai mcp-server entry
///
/// Preview removing the Go-generation `mcpServers.moai` entry (`{"command":"moai","args":
/// ["mcp-server"]}`, either key order, no other key) from the project's `.mcp.json` or from
/// `~/.claude.json`. The answer is `retire` (with the file's sha256 and the `plan_digest` the
/// apply needs), `none` (no file, no entry, or an entry that is yours: only its name is shown) or
/// `held` (the file is a link, is not JSON, repeats a key, or the cut cannot be proven to keep
/// every other byte). Writes nothing.
#[derive(clap::Args)]
pub struct Args {
    /// Which file: the project's `.mcp.json` or the home folder's `.claude.json`.
    #[arg(long, value_enum)]
    target: Target,
    /// The HOME to read for `--target user` (default `$HOME`). Tests pass a temporary folder.
    #[arg(long)]
    home: Option<PathBuf>,
    /// The project (default: the current folder).
    #[arg(default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "go_mcp.plan";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = args.home.or_else(home_from_env);
    moai_cli::go_mcp::plan(args.target, &args.project, home.as_deref())
}

/// `$HOME` when it is set and not empty.
fn home_from_env() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}
