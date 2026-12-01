//! `key-use` (SPEC-20261201-glm-key-modes): binds the current project to a named glm key, or
//! removes that binding. No key entry is changed and no key is read out.

/// Choose the named glm key of this project
///
/// Record in the vault that this project uses the glm key stored under a name with
/// `moai key-set glm --name <name>`, or remove that record with `--clear`. The record stays on
/// this computer and removes or changes no key. The worktrees of a project share it.
///
/// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project, then
/// the project's entry, then the shared one. A bound name whose key is absent or unreadable
/// stops the launch.
#[derive(clap::Args)]
pub struct Args {
    /// The provider of the key; named keys are for `glm` only.
    provider: String,
    /// The name of the stored key this project is to use; left out only with `--clear`.
    name: Option<String>,
    /// Remove the binding of this project; no key entry is removed.
    #[arg(long, conflicts_with = "name")]
    clear: bool,
}

pub const OPERATION: &str = "key.use";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = moai_cli::key_vault::home()?;
    moai_cli::home_write::check(&home)?;
    moai_cli::key_vault::check_named_provider(&args.provider)?;
    // The parser refuses a name together with `--clear`; one of the two is asked for here.
    let named = match args.name.as_deref() {
        Some(name) => Some(moai_cli::key_vault::named_scope(&args.provider, name)?),
        None if args.clear => None,
        None => {
            return Err(
                "name the stored key (`moai key-use glm <name>`), or remove the binding with \
                 `moai key-use glm --clear`; nothing was written"
                    .into(),
            )
        }
    };
    let project = moai_cli::key_vault::project_here()?;
    match named {
        Some(named) => moai_cli::key_vault::bind(&home, &project, &named),
        None => moai_cli::key_vault::unbind(&home, &project),
    }
}
