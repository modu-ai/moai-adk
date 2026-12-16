//! `config` (SPEC-20261215-config-models): the launcher's own settings. `models` shows or sets
//! the leader and agent model of each tool; the logic is `moai_cli::update_models`.

use std::path::PathBuf;

/// Show or set the launcher settings
///
/// `models` prints each tool's leader and agent model, effort and where the value comes from,
/// and writes nothing. With `--tool` and `--leader` or `--agent` (`<model>:<effort>`) it saves
/// those role entries at once, through the receipt `moai update` keeps, and prints the values
/// before and after with the receipt id for `models-revert`. `--ask` asks the questions of
/// `moai update` and needs a terminal. A role not named keeps its value.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
    /// The HOME that holds the settings (default `$HOME`; tests pass a temporary folder).
    #[arg(long, global = true)]
    home: Option<PathBuf>,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Show or set the leader and agent model of each tool.
    Models {
        /// The tool to set: `claude` or `glm`.
        #[arg(long)]
        tool: Option<String>,
        /// The leader value to save, `<model>:<effort>`.
        #[arg(long)]
        leader: Option<String>,
        /// The agent value to save, `<model>:<effort>`.
        #[arg(long)]
        agent: Option<String>,
        /// Ask the questions of `moai update` (needs a terminal).
        #[arg(long)]
        ask: bool,
    },
}

pub const OPERATION: &str = "config.models";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = moai_cli::ledger::command::resolve_home(args.home)?;
    let Action::Models {
        tool,
        leader,
        agent,
        ask,
    } = args.action;
    moai_cli::update_models::config_models(
        &home,
        tool.as_deref(),
        leader.as_deref(),
        agent.as_deref(),
        ask,
    )
}
