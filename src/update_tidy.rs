//! The tidy step of `moai update` (SPEC-20261128-home-tidy-update-step): the tidy plan of the
//! home state folder, with the default thresholds, as the preview's `tidy` key, and the tidy
//! apply for the items the user picked with the plan's digest. This module writes and deletes
//! nothing itself: `tidy::apply` does both, with its own safety fences.

use crate::home_write::REFUSED;
use crate::tidy::{self, Options};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// An item changed less than this before the plan time is held: it cannot be picked.
const HELD_SECS: u64 = 24 * 60 * 60;
const HELD: &str = "recent_change";

/// The user's pick: the digest of the plan and the paths of the items picked from it.
#[derive(Clone, Copy)]
pub struct Pick<'a> {
    confirm: &'a str,
    paths: &'a [String],
}

/// `--confirm-tidy` and `--tidy-pick` on their own, before anything is read; `None` without
/// either. `moves_beside` says that `--confirm-cleanup` or `--confirm-home` was also given.
pub fn pick<'a>(
    confirm: Option<&'a str>,
    paths: &'a [String],
    moves_beside: bool,
) -> Result<Option<Pick<'a>>> {
    let Some(confirm) = confirm else {
        if paths.is_empty() {
            return Ok(None);
        }
        return Err(
            "--tidy-pick is applied with --confirm-tidy <digest>, the preview's tidy.digest; nothing applied".into(),
        );
    };
    if paths.is_empty() {
        return Err(
            "--confirm-tidy needs one --tidy-pick <path> for each item to run; nothing applied"
                .into(),
        );
    }
    if moves_beside {
        return Err(
            "--confirm-tidy cannot be combined with --confirm-cleanup or --confirm-home: each moves items of the home state folder and would make the other's preview stale; confirm one at a time, nothing applied".into(),
        );
    }
    Ok(Some(Pick { confirm, paths }))
}

fn options() -> Result<Options> {
    Options::new(
        &[],
        Vec::new(),
        tidy::DEFAULT_ENTRY_LIMIT,
        tidy::DEFAULT_TIME_LIMIT_SECS,
    )
}

/// Whether an item whose newest change is `newest` is held at the plan time `now`.
fn held(now: u64, newest: u64) -> bool {
    now.saturating_sub(newest) < HELD_SECS
}

/// The tidy plan of `opts`, each held item marked. A time the plan does not give holds the
/// item.
fn plan_with(opts: &Options, home: &Path) -> Result<Value> {
    let mut plan = tidy::run_plan(home, opts)?;
    let now = plan["now"].as_u64().unwrap_or(0);
    for item in plan["items"].as_array_mut().into_iter().flatten() {
        if held(now, item["newest"].as_u64().unwrap_or(now)) {
            item["held"] = json!(HELD);
        }
    }
    Ok(plan)
}

/// [`plan_with`] at the update's own default limits.
fn plan(home: &Path) -> Result<Value> {
    plan_with(&options()?, home)
}

/// The preview's `tidy` key: `None` on a HOME that takes no write, when the plan cannot be
/// computed, or when it has nothing to archive or delete. Reads only. Also `None` on a target
/// without the tidy writes (SPEC-20261129-windows-type-check REQ-5).
pub fn preview(home: &Path) -> Option<Value> {
    let opts = options().ok()?;
    preview_on(cfg!(unix), home, &opts)
}

/// [`preview`] on a target that has the tidy writes (`writes`) or lacks them, at `opts`. A
/// plan whose scan was partial is shown even when every reached item is a keep
/// (SPEC-20261204-update-progress-tidy REQ-4): the key names the partial scan instead of
/// leaving the run silent about what the walk never reached.
fn preview_on(writes: bool, home: &Path, opts: &Options) -> Option<Value> {
    if !writes {
        return None;
    }
    // A preview asks the classifier, not the write check (SPEC-20261127-home-write-check REQ-7).
    if REFUSED.contains(&crate::state_root::classify_home(home).generation) {
        return None;
    }
    let plan = plan_with(opts, home).ok()?;
    let partial = plan["partial"].as_bool().unwrap_or(false);
    let mut items = plan["items"].as_array()?.clone();
    if items.iter().all(|i| i["action"] == "keep") && !partial {
        return None;
    }
    for item in &mut items {
        if let Some(fields) = item.as_object_mut() {
            fields.remove("kind");
        }
    }
    let digest = plan["digest"].as_str()?;
    Some(json!({
        "items": items,
        "digest": digest,
        "confirm_with": format!("moai update --confirm-tidy {digest} --tidy-pick <path>"),
        "partial": partial,
    }))
}

/// The pick against the HOME and the plan as it is now, before the update writes anything. A
/// target without the tidy writes refuses here, reading nothing.
pub fn check(home: &Path, pick: Pick) -> Result<()> {
    check_on(cfg!(unix), home, pick)
}

/// [`check`] on a target that has the tidy writes (`writes`) or lacks them.
fn check_on(writes: bool, home: &Path, pick: Pick) -> Result<()> {
    if !writes {
        return Err(tidy::UNSUPPORTED.into());
    }
    crate::home_write::check(home)?;
    let plan = plan(home).map_err(|e| format!("--confirm-tidy: {e}; nothing applied"))?;
    if plan["digest"] != pick.confirm {
        return Err(
            "--confirm-tidy differs from the digest of the tidy plan now; preview again, nothing applied".into(),
        );
    }
    for path in pick.paths {
        let item = plan["items"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|i| i["path"] == path.as_str());
        let cause = match item {
            None => "names no item of the tidy plan".to_string(),
            Some(i) if i["action"] == "keep" => format!(
                "is kept by the tidy plan ({})",
                i["reason"].as_str().unwrap_or("")
            ),
            Some(i) if i["held"].is_string() => {
                format!("is held ({HELD}): it changed less than 24 hours ago")
            }
            Some(_) => continue,
        };
        return Err(format!("--tidy-pick `{path}` {cause}; nothing applied"));
    }
    Ok(())
}

/// Runs the picked items through `tidy::apply`, which computes the plan again and refuses one
/// that moved since [`check`].
pub fn apply(home: &Path, pick: Pick, permission: &str) -> Result<Value> {
    let request = tidy::apply::Request {
        picks: pick.paths,
        confirm: pick.confirm,
        permission,
    };
    tidy::apply::apply(home, &options()?, &request)
}

/// The command that puts back what a run archived; `None` when the run archived nothing.
pub fn revert(result: &Value) -> Option<String> {
    let archived = result["items"]
        .as_array()?
        .iter()
        .any(|i| i["archive_item"].is_string());
    let stamp = result["archive"].as_str().filter(|_| archived)?;
    Some(format!(
        "moai tidy-restore <HOME> --archive {stamp} --permission-reference <reference>"
    ))
}

/// The tidy block of the terminal summary; empty without a `tidy` key.
pub fn summary(tidy: Option<&Value>) -> String {
    let Some(t) = tidy else {
        return String::new();
    };
    let count = |action: &str| {
        t["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["action"] == action)
            .count()
    };
    format!(
        "tidy\n  archive {} · delete {} · keep {} · confirm with: {}\n",
        count("archive"),
        count("delete"),
        count("keep"),
        t["confirm_with"].as_str().unwrap_or("")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn an_item_is_held_until_24_hours_have_passed() {
        assert!(held(HELD_SECS - 1, 0));
        assert!(!held(HELD_SECS, 0));
        // A change dated after the plan time is held too.
        assert!(held(0, 5));
    }

    /// SPEC-20261204-update-progress-tidy AC-2 (REQ-4): a plan whose scan stopped at its
    /// limit shows the tidy step even when every reached item is a keep — the key carries
    /// `partial` instead of staying silent about what the walk never reached — and a
    /// complete all-keep plan stays no key at all. A real run always uses the default
    /// limits, which no fixture reaches, so the partial half goes through the options seam
    /// of [`preview_on`].
    #[test]
    fn a_partial_scan_shows_the_tidy_key_even_when_only_keeps_were_reached() {
        let home = tempfile::tempdir().unwrap();
        let moai = home.path().join(crate::home_root::MOAI_DIR);
        fs::create_dir_all(moai.join("build")).unwrap();
        for n in 0..40 {
            fs::write(moai.join(format!("build/f{n:02}")), b"x").unwrap();
        }
        let limited = Options::new(&[], Vec::new(), 30, tidy::DEFAULT_TIME_LIMIT_SECS).unwrap();
        let shown = preview_on(true, home.path(), &limited).expect("a partial plan is shown");
        assert_eq!(shown["partial"], json!(true), "{shown}");
        assert!(
            shown["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|i| i["action"] == "keep"),
            "only keeps were reached: {shown}"
        );
        assert!(shown["digest"].is_string(), "{shown}");

        let defaults = Options::new(
            &[],
            Vec::new(),
            tidy::DEFAULT_ENTRY_LIMIT,
            tidy::DEFAULT_TIME_LIMIT_SECS,
        )
        .unwrap();
        assert_eq!(
            preview_on(true, home.path(), &defaults),
            None,
            "a complete all-keep plan is no key"
        );
    }

    // SPEC-20261129-windows-type-check AC-4 (REQ-5): the answers of a target without the tidy
    // writes, run here with the flag off. The HOME is built with Unix calls.
    #[cfg(unix)]
    #[test]
    fn a_target_without_tidy_writes_shows_no_step_and_refuses_the_pick() {
        let home = tempfile::tempdir().unwrap();
        let old = home.path().join(crate::home_root::MOAI_DIR).join("rescue");
        std::fs::create_dir_all(&old).unwrap();
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * HELD_SECS);
        std::fs::File::open(&old)
            .unwrap()
            .set_modified(then)
            .unwrap();

        // The same HOME has a step and takes the pick where the writes exist.
        let defaults = Options::new(
            &[],
            Vec::new(),
            tidy::DEFAULT_ENTRY_LIMIT,
            tidy::DEFAULT_TIME_LIMIT_SECS,
        )
        .unwrap();
        let shown = preview_on(true, home.path(), &defaults).expect("a tidy step");
        let paths = [shown["items"][0]["path"].as_str().unwrap().to_string()];
        let pick = Pick {
            confirm: shown["digest"].as_str().unwrap(),
            paths: &paths,
        };
        assert_eq!(check_on(true, home.path(), pick), Ok(()));

        assert_eq!(preview_on(false, home.path(), &defaults), None);
        assert_eq!(
            check_on(false, home.path(), pick),
            Err(tidy::UNSUPPORTED.to_string())
        );
    }

    // SPEC-20261128-home-tidy-update-step AC-7 (REQ-11): a missing mention fails here.
    #[test]
    fn the_operation_document_and_the_skill_name_the_tidy_flags() {
        let documents = [
            (
                "docs/design-review/appendix/operations/tidy_apply.md",
                include_str!("../docs/design-review/appendix/operations/tidy_apply.md"),
            ),
            (
                "skills/moai/workflows/update.md",
                include_str!("../skills/moai/workflows/update.md"),
            ),
        ];
        for (name, text) in documents {
            // Only the paragraphs about the update's tidy step count, so a mention elsewhere in
            // the file does not satisfy this. With no such paragraph the joined text is empty
            // and the first term fails.
            let step = text
                .replace("\r\n", "\n")
                .split("\n\n")
                .filter(|paragraph| paragraph.contains("--confirm-tidy"))
                .collect::<Vec<_>>()
                .join("\n\n");
            for term in ["--confirm-tidy", "--tidy-pick", HELD, "tidy-restore"] {
                assert!(
                    step.contains(term),
                    "{name}: the tidy step paragraph does not mention `{term}`"
                );
            }
        }
    }
}
