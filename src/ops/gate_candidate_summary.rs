//! `gate-candidate-summary`: the verdict step of `candidate.yml`'s `candidate` job. The logic is
//! `moai_cli::gate_candidate_summary`.

use moai_cli::gate_candidate_summary::{judge, unreadable};
use moai_cli::gate_ci_superseded::append_step_file;

/// Judge the candidate run from the needs record
///
/// Read the `needs` context as JSON in `NEEDS` and the run's commit in `GITHUB_SHA`. PASS only
/// when the pin job and every target succeeded on that commit and every test that ran passed,
/// with at least one test per target. The Markdown report is appended to
/// `$GITHUB_STEP_SUMMARY`. Exit 0 on PASS; 1 on FAIL, with the report as the error message.
#[derive(clap::Args)]
pub struct Args {}

pub const OPERATION: &str = "gate.candidate_summary";

pub fn run(_args: Args) -> Result<serde_json::Value, String> {
    let summary = match std::env::var_os("NEEDS") {
        None => unreadable("NEEDS is not set"),
        Some(raw) => match raw.to_str().map(serde_json::from_str) {
            Some(Ok(needs)) => judge(&needs, &std::env::var("GITHUB_SHA").unwrap_or_default()),
            _ => unreadable("NEEDS is not JSON"),
        },
    };
    append_step_file("GITHUB_STEP_SUMMARY", &summary.markdown)?;
    if summary.pass {
        Ok(serde_json::json!({"verdict": "PASS", "summary": summary.markdown}))
    } else {
        Err(summary.markdown)
    }
}
