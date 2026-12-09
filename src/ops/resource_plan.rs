//! `resource-plan` (SPEC-20261128-resource-defaults): what this machine has and which heavy-run
//! settings it recommends, with what an apply would write for a choice. Reads only; the logic
//! is `moai_cli::resource_defaults`.

use moai_cli::heavy_slot;
use moai_cli::resource_defaults::{
    self as rd, ApplyInputs, Choice, FileView, Plan, SlotsChoice,
};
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

/// The choice the arguments make: `None` when they choose nothing and name nothing to replace.
fn choice_of(args: &Args, plan: &Plan) -> Result<Option<Choice>, String> {
    let named = args.slots.is_some()
        || args.min_free_gb.is_some()
        || args.test_threads.is_some()
        || !args.replace.is_empty();
    if !args.recommended && !named {
        return Ok(None);
    }
    let mut choice = if args.recommended {
        Choice::recommended(plan)
    } else {
        Choice {
            slots: args.slots.as_deref().map(Choice::parse_slots).transpose()?,
            min_free_gb: args.min_free_gb,
            test_threads: args.test_threads,
            replace: Vec::new(),
        }
    };
    choice.replace = args.replace.clone();
    choice.check()?;
    Ok(Some(choice))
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
    let dir = heavy_slot::default_dir()?;
    let limits_path = dir.join(heavy_slot::LIMITS_FILE);
    let earlier_path = heavy_slot::earlier_dir(&dir).map(|d| d.join(heavy_slot::LIMITS_FILE));
    let resources_path = dir.join(rd::RESOURCES_FILE);

    // The files, read as they are now; the earlier folder's only while the slot folder has none.
    let mut limits = rd::read_json_file(&limits_path);
    let mut earlier = match (&limits, &earlier_path) {
        (FileView::Absent, Some(p)) => rd::read_json_file(p),
        _ => FileView::Absent,
    };
    let earlier_read = matches!(limits, FileView::Absent) && earlier_path.is_some();
    // What the heavy runs would make of the limits file: a file they refuse is unusable here too.
    let (limits_file, problem) = match heavy_slot::read_limits_file(&dir) {
        Ok(f) => (f, None),
        Err(e) => (None, Some(e)),
    };
    if let Some(why) = &problem {
        if earlier_read {
            earlier = FileView::Unusable(why.clone());
        } else {
            limits = FileView::Unusable(why.clone());
        }
    }
    let resources = rd::read_json_file(&resources_path);

    let host = rd::read_host(&args.project);
    let (disk_floor_gb, slot_limit) = rd::limits_state(limits_file.as_ref());
    let plan = rd::plan(&rd::PlanInput {
        host,
        disk_floor_gb,
        slot_limit,
        heavy_slots_supported: rd::heavy_slots_supported(),
        env_set: rd::env_set_here(),
    });
    let choice = choice_of(&args, &plan)?;

    let mut notes = Vec::new();
    if let Some(why) = &problem {
        notes.push(format!(
            "the limits file cannot be used ({why}); the heavy runs refuse it too, and this preview shows the built-in defaults"
        ));
    }
    let mut out = json!({
        "read_only": true,
        "project": args.project.display().to_string(),
        "host": rd::host_rows(&host),
        "recommendations": {
            "slots": plan.slots,
            "test_threads": plan.test_threads,
            "disk_floor": plan.disk_floor,
            "lanes": plan.lanes,
        },
        "build_jobs_overridden_by": plan.build_jobs_overridden_by,
        "apply_offered": plan.apply_offered,
        "explanation": plan.explanation,
        "slot_folder": dir.display().to_string(),
        "files": {
            "limits": file_json(Some(&limits_path), Some(&limits)),
            "earlier_limits": file_json(
                earlier_path.as_deref(),
                earlier_read.then_some(&earlier),
            ),
            "resources": file_json(Some(&resources_path), Some(&resources)),
        },
        "notes": notes,
        "choice": Value::Null,
        "apply": Value::Null,
        "plan_digest": Value::Null,
    });

    // A system without heavy slots has no apply step; the choice is still checked above.
    if let (Some(choice), true) = (&choice, plan.apply_offered) {
        let inputs = ApplyInputs {
            limits_path,
            earlier_path,
            resources_path,
            limits,
            earlier,
            resources,
        };
        let apply = rd::build_apply_plan(choice, &inputs);
        out["choice"] = choice_json(choice, args.recommended);
        out["plan_digest"] = rd::plan_digest(choice, &inputs, &apply)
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
