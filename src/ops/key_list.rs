//! `key-list` (SPEC-20261202-key-cli-usability): the stored named keys of a provider, by name,
//! and the project folders bound to each. It reads and writes nothing else.

/// List the stored named glm keys and their bound projects
///
/// Every named key stored in the vault, by name, with its entry state and the project folders
/// whose binding records name it. The key itself is never shown: no value, no length, no
/// fingerprint. A binding record that cannot be read is reported, not skipped; an absent
/// vault answers an empty list.
#[derive(clap::Args)]
pub struct Args {
    /// The provider of the keys; only `glm` is listed.
    provider: String,
}

pub const OPERATION: &str = "key.list";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    moai_cli::key_vault::check_named_provider(&args.provider)?;
    let home = moai_cli::key_vault::home()?;
    moai_cli::key_vault::list_names(&home, &args.provider)
}
