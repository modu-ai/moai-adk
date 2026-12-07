//! `flow-measure` (SPEC-20261125-flow-measure): how long the stages of the card flow took. The
//! logic is `moai_cli::flow_measure`.

use std::path::PathBuf;

/// How long the stages of the card flow took
///
/// Reads only: the ledger, git, the batch logs and, in a window, the check summary files; writes
/// nothing and starts no process that stays. With card names (`C-<number>`) it prints per card the
/// seconds from submit to verdict and from pass to done, the failed verdicts, the auditor session,
/// the head and the reservation, and the P50 and P90 of pass to done (nearest rank, raw values
/// too). With `--hours N` it prints the window: the `card.add`, `card.landed` and `card.finish`
/// events counted apart, P50 and P90 and the sample count of each stage, the share of first
/// verdicts that failed, and the `LANE-BLOCKED` notes by kind. A span whose end is not observed is
/// `null`, never zero.
///
/// A window also gives the check results (the `receipts` key): the `target/check-affected-*/summary.txt` files of every
/// worktree git lists for the project, each counted when its modification time lies in the window
/// (both ends included): `read` with `pass`, `fail` and `other` by the last word, `lane_runs` for
/// `selection=lane` lines, and `failed_steps`, the failed runs per step with an exit code other
/// than 0. `unreadable` counts a summary file that is a link, is no regular file, is over 4096
/// bytes, is not one `check-affected` line or cannot be opened; a linked `target` or check folder
/// is skipped. A removed worktree's files are gone, and a check result is not told apart from any other
/// `check affected` run. Without a git repository the `receipts` key is `not_read` with the reason.
///
/// Both modes also split each landing into the parts `join`, `slot_wait`, `check`, `test`,
/// `preflight`, `ledger_write` and `push`, from the ledger, git and the summary logs `card
/// land-batch` left under `target/land-batch/` of the primary checkout. A part with no source gives
/// `not_read` with the reason. `slot_wait` (queue wait plus CPU headroom wait) and `test` (wall
/// time of the test step, the build of the test binaries included) come from the time record
/// `<stem>.times.json` beside the batch log taken as the end of the check; both lie inside `check`
/// and are not part of the sum of `join`, `check`, `preflight` and `ledger_write`. They are not read
/// when that record is missing, cannot be read, holds null for the part or is older than its log.
/// A window summarises each part, with percentiles only for five samples or more.
///
/// The answer is JSON; its `table` lines are the same numbers for a person
/// (`jq -r '.result.table[]'`). A project without a ledger answers `ledger: "absent"` (exit 0) and
/// nothing is created.
#[derive(clap::Args)]
pub struct Args {
    /// The cards to measure, each `C-<number>`.
    cards: Vec<String>,
    /// Count the events of the last N hours (a whole number, 1 or more) and summarise the stages.
    #[arg(long)]
    hours: Option<String>,
    /// The project folder (its profile holds the project id).
    #[arg(long, default_value = ".")]
    project: PathBuf,
    /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
    #[arg(long)]
    home: Option<PathBuf>,
    /// The end of the window in unix seconds (default: the clock of the ledger database).
    #[arg(long)]
    now: Option<i64>,
}

pub const OPERATION: &str = "flow.measure";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let request =
        moai_cli::flow_measure::parse_request(&args.cards, args.hours.as_deref(), args.now)?;
    moai_cli::flow_measure::measure(
        &args.project,
        &moai_cli::ledger::command::resolve_home(args.home)?,
        &request,
    )
}
