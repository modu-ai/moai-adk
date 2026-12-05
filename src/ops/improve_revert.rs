//! `improve-revert` (SPEC-20261121-self-improvement-loop, slice S4, AC-31): the exact revert
//! of one `improve-apply` round through the shared apply engine. The logic is in this file
//! with its unit tests; the command line tests are `tests/improve_apply_cli.rs`.

use crate::ops::improve_apply;
use moai_cli::{apply, contract};
use serde_json::{json, Value};
use std::path::PathBuf;

/// Revert one applied improve round by its receipt
///
/// Runs the apply engine's recovery for `--receipt`: every target the apply published goes
/// back to its before bytes, a file a person changed since the apply is skipped as
/// `user_changed_since_apply`, a created file is removed. The revert is recorded as one
/// exempt line of `improve/apply-log.jsonl`; the decision ledger is not touched.
#[derive(clap::Args)]
pub struct Args {
    /// The project folder.
    #[arg(default_value = ".")]
    project: PathBuf,
    /// The receipt of the apply to revert (the `receipt` of its answer).
    #[arg(long)]
    receipt: Option<String>,
    /// What permits this write (a card, a decision id).
    #[arg(long)]
    permission_reference: Option<String>,
}

pub const OPERATION: &str = "improve.revert";

/// The REQ-22 line of a revert: the exempt kind, no plan digest (a receipt does not carry
/// one), the targets the receipt covered.
fn revert_line(at: &str, targets: &[String]) -> Value {
    json!({
        "v": 1,
        "at": at,
        "kind": "revert",
        "plan_digest": "",
        "targets": targets,
        "items": 0,
        "added_lines": 0,
    })
}

pub fn run(args: Args) -> Result<Value, String> {
    let receipt = args
        .receipt
        .as_deref()
        .filter(|r| !r.is_empty())
        .ok_or("improve-revert refused: reasons=receipt · the receipt argument is missing")?;
    let permission = args
        .permission_reference
        .as_deref()
        .filter(|p| contract::permission_reference_ok(p))
        .ok_or(
            "improve-revert refused: reasons=permission · the permission reference argument is missing or not usable",
        )?;
    let root = std::fs::canonicalize(&args.project)
        .map_err(|_| contract::PROJECT_PATH_UNAVAILABLE.to_string())?;

    // The engine's recovery: reverse order, changed-since skips, created files removed.
    let mut result = apply::recover(&root, receipt, permission)?;

    // The targets the receipt covered: what went back and what was skipped.
    let mut targets: Vec<String> = Vec::new();
    for name in ["reverted", "skipped"] {
        for entry in result
            .get(name)
            .and_then(Value::as_array)
            .map_or(Vec::new(), |a| a.to_vec())
        {
            let path = if name == "skipped" {
                entry.get("path").and_then(Value::as_str)
            } else {
                entry.as_str()
            };
            if let Some(p) = path {
                if !targets.iter().any(|t| t == p) {
                    targets.push(p.to_string());
                }
            }
        }
    }
    let line = revert_line(&improve_apply::now_utc_string()?, &targets);
    improve_apply::append_apply_log_line(&root, &line.to_string()).map_err(|e| {
        format!("the revert of {receipt} ran but its apply-log line was not recorded: {e}")
    })?;

    // Some but not all targets went back: say so, the way the engine names the state.
    let reverted = result
        .get("reverted")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    let skipped = result
        .get("skipped")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    if reverted > 0 && skipped > 0 {
        result["state"] = json!("reverted (partial)");
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line this command records is the exempt kind of the REQ-22 reader: written
    /// through the shared append and read back as a revert line the limits never count.
    #[test]
    fn improve_revert_the_recorded_line_is_the_exempt_kind() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join("demo");
        std::fs::create_dir_all(&root).unwrap();
        let line = revert_line(
            &improve_apply::now_utc_string().unwrap(),
            &["a.md".to_string()],
        );
        assert_eq!(line["kind"], json!("revert"));
        assert_eq!(line["plan_digest"], json!(""));
        improve_apply::append_apply_log_line(&root, &line.to_string()).unwrap();
        let log = improve_apply::read_apply_log(&root).unwrap();
        assert_eq!(log.len(), 1, "{log:?}");
        assert_eq!(log[0].kind, "revert");
        assert_eq!(log[0].targets, vec!["a.md".to_string()]);
        assert!(log[0].at.is_some(), "the stamp reads back: {log:?}");
    }
}
