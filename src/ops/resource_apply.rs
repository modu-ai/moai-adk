//! `resource-apply` (SPEC-20261128-resource-defaults): saves the chosen heavy-run settings in
//! the machine's slot folder. The plan is the one `resource-plan` shows (`resource_defaults::
//! build_apply_plan`), recomputed here from the same flags; the writes are exactly the ones that
//! plan lists, put in place by `resource_defaults::execute_writes`.

use moai_cli::resource_defaults::{self as rd, Action, Choice};
use serde_json::{json, Value};
use std::path::PathBuf;

/// Save the chosen resource defaults
///
/// Save the values the user chose, after `resource-plan` showed them: the slot count and the
/// disk floor in the machine's `limits.json` (the keys older builds read), the test threads in
/// `resources.json` beside it. A key already in a file keeps the person's value unless
/// `--replace <key>` names it; a request never lowers the disk floor in force. A file that is
/// changed is first copied to `<name>.bak-<stamp>`, and the new bytes are put in place by
/// renaming a checked temporary file. When the slot folder has no `limits.json` and the earlier
/// folder has one, every key of the earlier file is carried into the new file. Nothing is
/// written when the digest differs from the preview's, the permission reference is missing, a
/// target is a link or not a usable file, the variable `CI` is not empty, or the system has no
/// heavy slots.
#[derive(clap::Args)]
pub struct Args {
    /// The project folder whose file system's free disk is read (default: the current folder).
    #[arg(default_value = ".")]
    project: PathBuf,
    /// Choose the recommended values.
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
    /// The `plan_digest` of the `resource-plan` run with the same choice flags.
    #[arg(long)]
    plan_digest: String,
    /// The caller's reference for the user's approval.
    #[arg(long)]
    permission_reference: String,
}

pub const OPERATION: &str = "resource.apply";

/// `20261209104533` from `2026-12-09T10:45:33Z`: a stamp that is safe in a file name.
fn file_stamp(utc: &str) -> String {
    utc.chars().filter(char::is_ascii_digit).collect()
}

pub fn run(args: Args) -> Result<Value, String> {
    if !moai_cli::contract::permission_reference_ok(&args.permission_reference) {
        return Err("permission reference required".into());
    }
    // CI and non-interactive runs save nothing (D-9).
    if std::env::var_os("CI").is_some_and(|v| !v.is_empty()) {
        return Err(
            "write blocked: the variable CI is set and not empty; resource-apply saves nothing in a CI run; nothing was written"
                .into(),
        );
    }
    let gathered = rd::gather(&args.project)?;
    if !gathered.plan.apply_offered {
        let why = gathered
            .plan
            .explanation
            .clone()
            .unwrap_or_else(|| "this system has no heavy slots".to_string());
        return Err(format!("write blocked: {why}; nothing was written"));
    }
    let Some(choice) = Choice::from_flags(
        args.recommended,
        args.slots.as_deref(),
        args.min_free_gb,
        args.test_threads,
        &args.replace,
        &gathered.plan,
    )?
    else {
        return Err(
            "a choice is required: give --recommended or at least one of --slots, --min-free-gb and --test-threads; nothing was written"
                .into(),
        );
    };

    // The same plan `resource-plan` shows for these flags.
    let plan = rd::build_apply_plan(&choice, &gathered.inputs);
    if !plan.refusals.is_empty() {
        return Err(format!(
            "write blocked: {}; nothing was written",
            plan.refusals.join("; ")
        ));
    }
    let digest = rd::plan_digest(&choice, &gathered.inputs, &plan);
    if digest.as_deref() != Some(args.plan_digest.as_str()) {
        return Err(
            "stale or altered plan; re-preview required (the plan for these flags and files has another digest than --plan-digest); nothing was written"
                .into(),
        );
    }

    let stamp = file_stamp(&moai_cli::audit::utc_now());
    let done = rd::execute_writes(&plan.writes, &gathered.inputs, &stamp)?;

    let changes_of = |path: &str, actions: &[Action]| -> Vec<Value> {
        plan.changes
            .iter()
            .filter(|c| c.path == path && actions.contains(&c.action))
            .map(|c| json!({"key": c.key, "old": c.old, "new": c.new, "action": c.action}))
            .collect()
    };
    let written: Vec<Value> = done
        .iter()
        .map(|f| {
            let path = f.path.display().to_string();
            // What the file holds now, read back after the rename.
            let sha256 = std::fs::read(&f.path).map(|b| moai_cli::digest(&b)).ok();
            json!({
                "path": path,
                "created": f.created,
                "keys": changes_of(&path, &[Action::Write, Action::Replace]),
                "backup": f.backup.as_ref().map(|b| b.display().to_string()),
                "sha256": sha256,
            })
        })
        .collect();
    let backups: Vec<String> = done
        .iter()
        .filter_map(|f| f.backup.as_ref())
        .map(|b| b.display().to_string())
        .collect();
    let kept: Vec<Value> = plan
        .changes
        .iter()
        .filter(|c| c.action == Action::KeepExisting)
        .map(|c| {
            json!({
                "key": c.key,
                "path": c.path,
                "in_file": c.old,
                "chosen": c.new,
                "reason": c.reason,
            })
        })
        .collect();
    let unchanged: Vec<&str> = plan
        .changes
        .iter()
        .filter(|c| c.action == Action::Same)
        .map(|c| c.key)
        .collect();
    Ok(json!({
        "applied": true,
        "slot_folder": gathered.dir.display().to_string(),
        "written": written,
        "backups": backups,
        "kept": kept,
        "unchanged": unchanged,
        "carried_over": {
            "from": plan
                .carry_over
                .earlier_path
                .as_ref()
                .filter(|_| plan.carry_over.would_carry)
                .map(|p| p.display().to_string()),
            "keys": plan.carry_over.keys,
        },
        "refusals": plan.refusals,
    }))
}
