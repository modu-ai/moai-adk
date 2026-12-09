//! `resource-plan` (SPEC-20261128-resource-defaults): what this machine has and which heavy-run
//! settings it recommends, with what an apply would write for a choice. Reads only; the reading
//! and the logic are `moai_cli::resource_defaults` (`gather`, `Choice::from_flags`).

use moai_cli::resource_defaults::{self as rd, Choice, FileView, SlotsChoice};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Preview the resource defaults of this machine
///
/// Read this machine (logical CPUs, performance and efficiency cores, memory, free disk of the
/// project folder) and recommend the slot count, the test threads, the disk floor and the lane
/// count, each with its basis and a label: `measured` for what the machine told, and
/// `unverified_estimate` for every recommendation. With `--recommended` or the choice flags it
/// also shows what an apply would write (keys, old and new values, target files, whether the
/// earlier folder's `limits.json` would be carried over) and a plan digest. Writes nothing and
/// creates nothing.
#[derive(clap::Args)]
pub struct Args {
    /// The project folder whose file system's free disk is read (default: the current folder).
    #[arg(default_value = ".")]
    project: PathBuf,
    /// Choose the recommended values and show what an apply would write for them.
    #[arg(long, conflicts_with_all = ["slots", "min_free_gb", "test_threads"])]
    recommended: bool,
    /// Choose a slot count: `auto` or a whole number from 1.
    #[arg(long, value_name = "auto|N")]
    slots: Option<String>,
    /// Choose a disk floor in GB (a request that lowers the floor in force is refused).
    #[arg(long = "min-free-gb", value_name = "GB")]
    min_free_gb: Option<u64>,
    /// Choose the test threads (a whole number from 1).
    #[arg(long = "test-threads", value_name = "N")]
    test_threads: Option<u64>,
    /// Let the choice replace a value already in the file for this key (`max`, `min_free_gb`
    /// or `test_threads`); repeat it for more keys.
    #[arg(long, value_name = "KEY")]
    replace: Vec<String>,
}

pub const OPERATION: &str = "resource.plan";

/// The state of one file as the preview shows it.
fn file_json(path: Option<&Path>, view: Option<&FileView>) -> Value {
    let path = path.map(|p| p.display().to_string());
    match view {
        None => json!({"path": path, "state": "not_read"}),
        Some(FileView::Absent) => json!({"path": path, "state": "absent"}),
        Some(FileView::Plain { bytes, .. }) => {
            json!({"path": path, "state": "plain", "sha256": moai_cli::digest(bytes)})
        }
        Some(FileView::Unusable(why)) => {
            json!({"path": path, "state": "unusable", "reason": why})
        }
    }
}

fn choice_json(choice: &Choice, recommended: bool) -> Value {
    json!({
        "recommended": recommended,
        "slots": choice.slots.as_ref().map(|s| match s {
            SlotsChoice::Auto => json!("auto"),
            SlotsChoice::Fixed(n) => json!(n),
        }),
        "min_free_gb": choice.min_free_gb,
        "test_threads": choice.test_threads,
        "replace": choice.replace,
    })
}

pub fn run(args: Args) -> Result<Value, String> {
    let g = rd::gather(&args.project)?;
    let plan = g.plan;
    let choice = Choice::from_flags(
        args.recommended,
        args.slots.as_deref(),
        args.min_free_gb,
        args.test_threads,
        &args.replace,
        &plan,
    )?;

    let mut notes = Vec::new();
    if let Some(why) = &g.problem {
        notes.push(format!(
            "the limits file cannot be used ({why}); the heavy runs refuse it too, and this preview shows the built-in defaults"
        ));
    }
    let mut out = json!({
        "read_only": true,
        "project": args.project.display().to_string(),
        "host": rd::host_rows(&g.host),
        "recommendations": {
            "slots": plan.slots,
            "test_threads": plan.test_threads,
            "disk_floor": plan.disk_floor,
            "lanes": plan.lanes,
        },
        "build_jobs_overridden_by": plan.build_jobs_overridden_by,
        "apply_offered": plan.apply_offered,
        "explanation": plan.explanation,
        "slot_folder": g.dir.display().to_string(),
        "files": {
            "limits": file_json(Some(&g.inputs.limits_path), Some(&g.inputs.limits)),
            "earlier_limits": file_json(
                g.inputs.earlier_path.as_deref(),
                g.earlier_read.then_some(&g.inputs.earlier),
            ),
            "resources": file_json(Some(&g.inputs.resources_path), Some(&g.inputs.resources)),
        },
        "notes": notes,
        "choice": Value::Null,
        "apply": Value::Null,
        "plan_digest": Value::Null,
    });

    // A system without heavy slots has no apply step; the choice is still checked above.
    if let (Some(choice), true) = (&choice, plan.apply_offered) {
        let apply = rd::build_apply_plan(choice, &g.inputs);
        out["choice"] = choice_json(choice, args.recommended);
        out["plan_digest"] = rd::plan_digest(choice, &g.inputs, &apply)
            .map_or(Value::Null, Value::from);
        out["apply"] = json!({
            "would_write": apply.would_write(),
            "keys": apply.changes,
            "writes": apply.writes.iter().map(|w| json!({
                "path": w.path.display().to_string(),
                "replaces_existing": w.replaces_existing,
                "size": w.bytes.len(),
                "sha256": moai_cli::digest(&w.bytes),
            })).collect::<Vec<_>>(),
            "carry_over": {
                "would_carry": apply.carry_over.would_carry,
                "earlier_path": apply.carry_over.earlier_path.as_ref().map(|p| p.display().to_string()),
                "keys": apply.carry_over.keys,
            },
            "refusals": apply.refusals,
        });
    }
    Ok(out)
}
