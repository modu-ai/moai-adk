//! `eval` (SPEC-20261209-eval-run-score, slice A2): the registration shell of the two tracked
//! evaluation sets. `run` and `score` parse their command line and refuse until the set reader
//! lands in a later slice, so `moai eval` is a real command of the build — help, `--help` and
//! the envelope contract — while nothing is read, nothing is written and no process starts.
//! The command line tests are `tests/eval_cli.rs`.

use serde_json::Value;
use std::path::PathBuf;

/// Run the tracked evaluation sets or score their findings
///
/// `run` writes one prompt file per case and per control of a set under `--out`, and `score`
/// prints the report of a findings file over the same set. Both run offline: no model call and
/// no network. The sets live in the project's `.moai/evals/` folder (`audit`, `style`).
#[derive(clap::Args)]
pub struct Args {
    /// The project folder.
    #[arg(default_value = ".")]
    project: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Write the set's prompt files under the output folder.
    Run {
        /// The evaluation set: `audit` or `style`.
        set: Set,
        /// The folder to write the prompts into (D-4: no default folder).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Score a findings file of the set and print the report.
    Score {
        /// The evaluation set: `audit` or `style`.
        set: Set,
        /// The findings JSON to score: one `{case_id, findings, verdict}` row per case.
        #[arg(long)]
        findings: Option<PathBuf>,
    },
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum Set {
    Audit,
    Style,
}

impl Set {
    fn word(self) -> &'static str {
        match self {
            Set::Audit => "audit",
            Set::Style => "style",
        }
    }
}

pub const OPERATION: &str = "eval";

/// A refusal: `invalid_input`, and nothing is read or written.
fn refused(why: &str) -> String {
    format!("eval refused: {why}")
}

// @cc:later the set reader, the prompt building and the scoring of the SPEC's later slices
// replace the stub refusals below. The two missing-flag refusals keep their wording (the tests
// pin it), and the well-formed refusal keeps naming the slice until the reader answers instead.
pub fn run(args: Args) -> Result<Value, String> {
    match args.action {
        Action::Run { set, out } => {
            if out.is_none() {
                return Err(refused(
                    "run needs --out <dir>; the folder to write the prompts into",
                ));
            }
            Err(refused(&format!(
                "{} set run is not built yet in this slice; the set reader arrives with the next slice",
                set.word()
            )))
        }
        Action::Score { set, findings } => {
            if findings.is_none() {
                return Err(refused(
                    "score needs --findings <file>; the findings JSON to score",
                ));
            }
            Err(refused(&format!(
                "{} set score is not built yet in this slice; the set reader arrives with the next slice",
                set.word()
            )))
        }
    }
}
