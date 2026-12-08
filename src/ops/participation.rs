//! `participation` (SPEC-20261208-improvement-participation): shows or changes the recorded
//! answer to the participation question. Writes at most one small file in HOME; the logic is
//! `moai_cli::participation`.

/// Show or change your improvement participation answer
///
/// With `on`, a moai that fails inside at your terminal shows you a masked issue draft and
/// asks before sending it with your own `gh` to the public repository
/// github.com/modu-ai/moai-adk. With `off` it does nothing. Without a word the recorded answer
/// is shown. The answer is kept in `config/participation.yaml` of the HOME state folder; a
/// HOME with no state folder is not written (`reason: no_home_state`), and a linked or broken
/// file is refused.
#[derive(clap::Args)]
pub struct Args {
    /// `on` takes part, `off` does not
    answer: Option<Answer>,
    /// Only write when no answer is recorded yet: the installer's mode
    #[arg(long, requires = "answer")]
    if_absent: bool,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Answer {
    On,
    Off,
}

pub const OPERATION: &str = "participation";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = moai_cli::key_vault::home()
        .map_err(|_| "home directory missing; participation requires HOME".to_string())?;
    match args.answer {
        None => Ok(moai_cli::participation::status(&home)),
        Some(answer) => moai_cli::participation::set(
            &home,
            matches!(answer, Answer::On),
            args.if_absent,
        ),
    }
}
