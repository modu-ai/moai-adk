//! `build-number` (SPEC-20261125-install-build-number): the install build number is handed out
//! by moai, never picked by hand. The logic is `moai_cli::build_number`.

use std::path::PathBuf;

/// Hand out the next install build number
///
/// A development build is `{head}.{yearweek}.{serial}-dev+{build}`: `{serial}` is the next release
/// number of the week, read from the tags `moai-adk-v{head}.{yearweek}.*` of the remote `origin`
/// (one above the highest, 0 when there is none), and `{build}` counts from 1 for each version.
/// `next` records one new `{build}` for the version and prints it with the serial: always above
/// every number recorded for that version and above every installed version folder of it, and
/// never given twice, also when the build that asked for it fails. Give the build you install
/// both variables of the printed `env` (`MOAI_LOCAL_BUILD` and `MOAI_DEV_SERIAL`); a build that
/// only checks a change takes no number. When the remote tags cannot be read, it prints the
/// reason and records nothing. `show` reads the version, the last number and the one `next`
/// would give, and writes nothing. The record is `build-number.log` in the project's state folder
/// under HOME, which project registration creates; a record whose numbers do not go up within a
/// version is refused and left as it is.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
    /// The project folder (any checkout of the repository).
    #[arg(long, global = true, default_value = ".")]
    project: PathBuf,
    /// The HOME that holds the record (default `$HOME`; tests pass a temporary folder).
    #[arg(long, global = true)]
    home: Option<PathBuf>,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Record and print the next install build number.
    ///
    /// Examples:{n}  moai build-number next
    Next,
    /// Print the last recorded number and the next one; writes nothing.
    ///
    /// Examples:{n}  moai build-number show
    Show,
}

pub const OPERATION: &str = "build.number";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let home = moai_cli::ledger::command::resolve_home(args.home)?;
    match args.action {
        Action::Next => {
            let found = moai_cli::session_current::resolve(|name| std::env::var(name).ok());
            moai_cli::build_number::next(&args.project, &home, found["source_session_id"].as_str())
        }
        Action::Show => moai_cli::build_number::show(&args.project, &home),
    }
}
