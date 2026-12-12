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
    // SPEC-20261207-update-tidy-stable REQ-3, REQ-4: a partial plan carries no digest and no
    // confirm command, so the list a stopped walk reached is never offered for approval.
    if partial {
        return Some(json!({
            "items": items,
            "digest": Value::Null,
            "partial": true,
        }));
    }
    let digest = plan["digest"].as_str()?;
    Some(json!({
        "items": items,
        "digest": digest,
        "confirm_with": format!("moai update --confirm-tidy {digest} --tidy-pick <path>"),
        "partial": false,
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
    // The write check stays in this entry function: `tests/home_write_scan.rs` holds the entry
    // row `check_on` to a call of it.
    crate::home_write::check(home)?;
    let opts = options().map_err(|e| format!("--confirm-tidy: {e}; nothing applied"))?;
    check_with(&opts, home, pick)
}

/// [`check_on`] on a target with the tidy writes, at `opts` (the seam a test limits the walk
/// through, as [`preview_on`] has); the write check of the HOME has run in `check_on`.
fn check_with(opts: &Options, home: &Path, pick: Pick) -> Result<()> {
    let plan =
        plan_with(opts, home).map_err(|e| format!("--confirm-tidy: {e}; nothing applied"))?;
    // SPEC-20261207-update-tidy-stable REQ-6: a walk a limit stopped is no plan to confirm.
    if plan["partial"].as_bool() == Some(true) {
        return Err(
            "--confirm-tidy: the tidy walk stopped at its limit, so the plan is partial and cannot be confirmed; preview again when the machine is idle, nothing applied".into(),
        );
    }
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
        // SPEC-20261207-update-tidy-stable REQ-3, REQ-4: a partial plan is never confirmable.
        assert!(shown["digest"].is_null(), "{shown}");
        assert!(shown.get("confirm_with").is_none(), "{shown}");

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

    /// `n` reports of one project, each older than the 90-day archive rule, so a project over the
    /// default 2000-file threshold has every one of them as an archive candidate.
    fn old_reports(home: &Path, project: &str, n: usize) {
        let dir = home
            .join(crate::home_root::MOAI_DIR)
            .join("reports")
            .join(project);
        fs::create_dir_all(&dir).unwrap();
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(120 * 86_400);
        for i in 0..n {
            let file = dir.join(format!("day-{i:04}.md"));
            fs::write(&file, b"r").unwrap();
            fs::File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(then)
                .unwrap();
        }
    }

    fn archive_paths(shown: &Value) -> Vec<String> {
        shown["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"] == "archive")
            .map(|i| i["path"].as_str().unwrap().to_string())
            .collect()
    }

    fn defaults() -> Options {
        Options::new(
            &[],
            Vec::new(),
            tidy::DEFAULT_ENTRY_LIMIT,
            tidy::DEFAULT_TIME_LIMIT_SECS,
        )
        .unwrap()
    }

    /// SPEC-20261207-update-tidy-stable AC-1 (REQ-2, REQ-7): two previews in a row on one HOME
    /// give the same items and digest, the digest is not the empty-input hash, and a pick
    /// confirmed with it applies.
    #[cfg(unix)]
    #[test]
    fn two_previews_of_one_home_give_the_same_digest_and_the_digest_confirms() {
        let home = tempfile::tempdir().unwrap();
        old_reports(home.path(), "proj", 2100);
        let first = preview_on(true, home.path(), &defaults()).expect("a tidy step");
        let second = preview_on(true, home.path(), &defaults()).expect("a tidy step");
        assert_eq!(first, second, "two previews of one HOME differ");
        assert_eq!(first["partial"], json!(false), "{first}");
        assert_eq!(archive_paths(&first).len(), 2100, "{first}");
        let digest = first["digest"].as_str().expect("a digest");
        assert_ne!(
            digest,
            crate::digest(b""),
            "the empty-input hash is no plan digest"
        );

        let picked = archive_paths(&first)[0].clone();
        let paths = [picked.clone()];
        let pick = Pick {
            confirm: digest,
            paths: &paths,
        };
        assert_eq!(check_on(true, home.path(), pick), Ok(()));
        let done = apply(home.path(), pick, "tidy-stable test pick").expect("the pick applies");
        assert_eq!(done["state"], json!("committed"), "{done}");
        let moai = home.path().join(crate::home_root::MOAI_DIR);
        assert!(!moai.join(&picked).exists(), "{picked} was archived");
    }

    /// AC-2 (REQ-1): the time limit stops no candidate kind, so a spent clock gives the
    /// reports the same items and digest as the default limits.
    #[test]
    fn a_time_limit_does_not_cut_a_candidate_kind() {
        let home = tempfile::tempdir().unwrap();
        old_reports(home.path(), "proj", 2100);
        let whole = preview_on(true, home.path(), &defaults()).expect("a tidy step");
        let spent = Options::new(&[], Vec::new(), tidy::DEFAULT_ENTRY_LIMIT, 0).unwrap();
        let cut = preview_on(true, home.path(), &spent).expect("a tidy step");
        assert_eq!(archive_paths(&cut), archive_paths(&whole), "{cut}");
        assert_eq!(cut["digest"], whole["digest"], "{cut}");
        assert_eq!(cut["partial"], json!(false), "{cut}");
    }

    /// AC-3 (REQ-3, REQ-4): a plan the entry limit stopped has no digest and no confirm command,
    /// even when the walk reached no archive item at all (the empty-input hash case).
    #[test]
    fn a_partial_plan_has_no_digest_and_no_confirm_command() {
        let home = tempfile::tempdir().unwrap();
        let moai = home.path().join(crate::home_root::MOAI_DIR);
        fs::create_dir_all(moai.join("build")).unwrap();
        for n in 0..40 {
            fs::write(moai.join(format!("build/f{n:02}")), b"x").unwrap();
        }
        old_reports(home.path(), "proj", 2100);
        for entries in [1, 30, 500] {
            let limited =
                Options::new(&[], Vec::new(), entries, tidy::DEFAULT_TIME_LIMIT_SECS).unwrap();
            let shown = preview_on(true, home.path(), &limited).expect("a partial plan is shown");
            assert_eq!(shown["partial"], json!(true), "{entries}: {shown}");
            assert!(shown["digest"].is_null(), "{entries}: {shown}");
            assert!(shown.get("confirm_with").is_none(), "{entries}: {shown}");
        }
    }

    /// AC-4 (REQ-6): a pick against a partial plan is refused in the update check, whatever
    /// digest it carries, and before anything is moved.
    #[cfg(unix)]
    #[test]
    fn a_pick_against_a_partial_plan_is_refused() {
        let home = tempfile::tempdir().unwrap();
        old_reports(home.path(), "proj", 2100);
        let moai = home.path().join(crate::home_root::MOAI_DIR);
        let limited = Options::new(&[], Vec::new(), 30, tidy::DEFAULT_TIME_LIMIT_SECS).unwrap();
        let plan = plan_with(&limited, home.path()).unwrap();
        assert_eq!(plan["partial"], json!(true), "{plan}");
        let paths = ["reports/proj/day-0000.md".to_string()];
        for confirm in [crate::digest(b""), "sha256:anything".to_string()] {
            let pick = Pick {
                confirm: &confirm,
                paths: &paths,
            };
            let refused = check_with(&limited, home.path(), pick).unwrap_err();
            assert!(refused.contains("partial"), "{refused}");
            assert!(refused.contains("nothing applied"), "{refused}");
        }
        assert!(moai.join("reports/proj/day-0000.md").exists());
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

    // SPEC-20261128-home-tidy-update-step AC-7 (REQ-11): a missing mention fails here. (The
    // operations-document half of this check retired with the private docs:
    // SPEC-20261202-internal-docs-private.)
    #[test]
    fn the_skill_names_the_tidy_flags() {
        let documents = [(
            "skills/moai/workflows/update.md",
            include_str!("../skills/moai/workflows/update.md"),
        )];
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
