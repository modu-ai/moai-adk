//! `key-set` (#2393): stores a provider key, encrypted, in the vault; the value comes from
//! stdin, or with `--prompt` from a hidden prompt on the terminal (card C-54 S1). Moved out
//! of `src/main.rs` (#2834 R3).

use std::io::IsTerminal;

/// Store a provider key
///
/// Store a provider's key, encrypted, in the vault (#2393): for the current project, for
/// every project with `--shared`, or as a named glm key with `--name`. Several named keys
/// can live side by side (`--name glm-1`, `--name glm-2`); a project binds them with
/// `moai key-use glm glm-1,glm-2` and every new launch then picks uniformly at random among
/// the names with the fewest live sessions on this machine. The value is read from stdin
/// (never argv); an interactive terminal is refused unless `--prompt` asks for the value
/// there with echo off. The answer never contains the value.
///
/// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project, then
/// the project's entry, then the shared one.
#[derive(clap::Args)]
pub struct Args {
    provider: String,
    /// The key every project uses (`~/.moai/vault/_shared/`).
    #[arg(long)]
    shared: bool,
    /// Store it as a named glm key, which a project picks with `moai key-use glm <name>`
    /// (a comma list of names shares the launches: each launch picks at random one of the
    /// names with the fewest live sessions). Pick order: the
    /// ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project, then the
    /// project's entry, then the shared one.
    #[arg(long, value_name = "NAME", conflicts_with = "shared")]
    name: Option<String>,
    /// Type the value at a hidden prompt (echo off); only on a terminal (stdin and stderr).
    /// The answer comes one second after Enter: more input within that second refuses the
    /// value.
    #[arg(long)]
    prompt: bool,
}

pub const OPERATION: &str = "key.set";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = moai_cli::key_vault::home()?;
    moai_cli::home_write::check(&home)?;
    if args.prompt {
        return prompt(&args, &home);
    }
    if std::io::stdin().is_terminal() {
        return Err(
            "key-set reads the value from stdin and refuses a terminal (the \
                    value would be echoed); pipe it in instead"
                .into(),
        );
    }
    let scope =
        moai_cli::key_vault::command_scope(&args.provider, args.name.as_deref(), args.shared)?;
    let value = moai_cli::key_vault::read_value(std::io::stdin())?;
    moai_cli::key_vault::set(&home, &scope, &args.provider, &value)
}

/// `--prompt`: the value is typed at the terminal with echo off. Everything that can refuse
/// without the value (the system, the terminal on stdin and on stderr, the provider name, the
/// scope) is checked before anything is asked; stdin that is not a terminal is never read.
fn prompt(args: &Args, home: &std::path::Path) -> Result<serde_json::Value, String> {
    if !cfg!(unix) {
        return Err(moai_cli::key_prompt::UNSUPPORTED.into());
    }
    if !std::io::stdin().is_terminal() {
        return Err(
            "--prompt reads the value from a terminal with echo off, and stdin is not a \
             terminal; nothing was read or stored (run it in your own terminal window, or \
             drop --prompt and pipe the value in)"
                .into(),
        );
    }
    // The question goes to stderr: asked where nobody can see it, a person would type into
    // a silent terminal.
    if !std::io::stderr().is_terminal() {
        return Err(
            "--prompt shows its question on stderr, and stderr is not a terminal; nothing was \
             read or stored (run it in your own terminal window, or drop --prompt and pipe the \
             value in)"
                .into(),
        );
    }
    moai_cli::key_vault::check_provider(&args.provider)?;
    let scope =
        moai_cli::key_vault::command_scope(&args.provider, args.name.as_deref(), args.shared)?;
    let value = moai_cli::key_prompt::read_hidden(&args.provider)?;
    moai_cli::key_vault::set(home, &scope, &args.provider, &value)
}
