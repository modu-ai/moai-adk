//! `gate-ci-superseded`: the verdict step of `ci.yml`'s `ci-verdict` job. The logic is
//! `moai_cli::gate_ci_superseded`.

use moai_cli::gate_ci_superseded::{append_step_file, decide, read_jobs};
use std::path::PathBuf;

/// Say whether a cancelled ci push run was superseded
///
/// Read `EVENT`, `CHECK_RESULT` and the jobs of the run attempt (`GITHUB_REPOSITORY`,
/// `GITHUB_RUN_ID`, `GITHUB_RUN_ATTEMPT`, through `gh`) and decide `superseded` or `fail`.
/// The Markdown reasons are appended to `$GITHUB_STEP_SUMMARY` and `state=...` to
/// `$GITHUB_OUTPUT`. Exit 0 when a state was written, 2 when the jobs could not be read or a
/// file could not be written.
#[derive(clap::Args)]
pub struct Args {
    /// Read the run's jobs from this JSON file, not GitHub.
    #[arg(long, value_name = "FILE")]
    jobs_file: Option<PathBuf>,
}

pub const OPERATION: &str = "gate.ci_superseded";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let jobs = read_jobs(args.jobs_file.as_deref())?;
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let verdict = decide(&var("EVENT"), &var("CHECK_RESULT"), &jobs);
    let summary = verdict.markdown();
    append_step_file("GITHUB_STEP_SUMMARY", &summary)?;
    // The state is written last: a run that could not report leaves none.
    append_step_file("GITHUB_OUTPUT", &format!("state={}\n", verdict.state))?;
    Ok(serde_json::json!({"state": verdict.state, "summary": summary}))
}
