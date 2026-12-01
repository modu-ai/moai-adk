//! `key-status` (#2393): whether a provider's vault entry exists, is safe and decrypts; never
//! the value. Moved out of `src/main.rs` unchanged (#2834 R3).

/// Check a provider key without showing it
///
/// Whether a provider's entry (current project, `--shared`, or the named glm key of
/// `--name`) exists, is safe and decrypts (#2393). Never the value, its length or a
/// fingerprint.
///
/// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project, then
/// the project's entry, then the shared one.
#[derive(clap::Args)]
pub struct Args {
    provider: String,
    /// The key every project uses (`~/.moai-cli/vault/_shared/`).
    #[arg(long)]
    shared: bool,
    /// The named glm key to check, one a project picks with `moai key-use glm <name>`.
    /// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project,
    /// then the project's entry, then the shared one.
    #[arg(long, value_name = "NAME", conflicts_with = "shared")]
    name: Option<String>,
}

pub const OPERATION: &str = "key.status";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let scope =
        moai_cli::key_vault::command_scope(&args.provider, args.name.as_deref(), args.shared)?;
    moai_cli::key_vault::status(&moai_cli::key_vault::home()?, &scope, &args.provider)
}
