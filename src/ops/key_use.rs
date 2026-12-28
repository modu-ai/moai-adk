//! `key-use` (SPEC-20261201-glm-key-modes): binds the current project to a named glm key, or
//! removes that binding. No key entry is changed and no key is read out. A binding may be a
//! bundle of names; each new launch picks at random one of the names with the fewest live
//! sessions on this machine, and a running session never switches its key
//! (SPEC-20261226-glm-key-random-share).

/// Bind this project's GLM key, or a shared bundle of names
///
/// Record in the vault that this project uses the glm key stored under a name with
/// `moai key-set glm --name <name>`, or remove that record with `--clear`. The record stays on
/// this computer and removes or changes no key. The worktrees of a project share it. The name
/// may be a comma-separated list of names (`a,b`) that the launches share: each new launch
/// picks at random one of the names with the fewest live sessions on this machine, and a
/// running session never switches its key. `--clear` also removes a leftover turn record and
/// a stale turn lock of the earlier rotation.
///
/// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project, then
/// the project's entry, then the shared one. A bound name whose key is absent or unreadable
/// stops the launch.
#[derive(clap::Args)]
pub struct Args {
    /// The provider of the key; named keys are for `glm` only.
    provider: String,
    /// The name of the stored key this project is to use, or a comma-separated list of names
    /// the launches share by picking at random one of the fewest-live names (`a,b`); left out
    /// only with `--clear`.
    name: Option<String>,
    /// Remove the binding of this project and, with it, a leftover turn record and a stale
    /// turn lock of the earlier rotation; no key entry is removed.
    #[arg(long, conflicts_with = "name")]
    clear: bool,
}

pub const OPERATION: &str = "key.use";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = moai_cli::key_vault::home()?;
    moai_cli::home_write::check(&home)?;
    moai_cli::key_vault::check_named_provider(&args.provider)?;
    // The parser refuses a name together with `--clear`; one of the two is asked for here.
    // The raw argument may name a bundle: it is split on `,` and the items stay as typed.
    // @cc:careful nothing is trimmed or filtered here: `bind_names` validates every item, and
    // an item with a space in it fails the name rule there, which is the refusal (REQ-1 of
    // SPEC-20261209-glm-key-rotation).
    let names = match args.name.as_deref() {
        Some(name) => Some(name.split(',').collect::<Vec<&str>>()),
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
    match names {
        Some(names) => moai_cli::key_vault::bind_names(&home, &project, &names),
        None => moai_cli::key_vault::unbind(&home, &project),
    }
}
