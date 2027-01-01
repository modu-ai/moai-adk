//! The home moai folder tidy (parent SPEC-20261122-home-tidy).
//!
//! `tidy-inventory` and `tidy-plan` (SPEC-20261124-home-tidy-slice2) only read: the inventory
//! lists every top-level entry of `<HOME>/.moai` with a class, size, newest change and reason;
//! the plan names what could be archived or deleted and why. Neither writes anything, opens a
//! regular file (but the one memory index the caller names), follows a link or starts a command.
//!
//! `tidy-apply` and `tidy-restore` (SPEC-20261126-home-tidy-apply) change the folder: the first
//! archives or deletes the picked items of a fresh plan, the second puts archived files back.
//! Both follow no link, start no command and change nothing outside the folder.

#[cfg(unix)]
pub mod apply;
#[cfg(unix)]
pub mod archive;
pub mod inventory;
pub mod memory;
pub mod plan;
#[cfg(unix)]
pub mod restore;
pub mod rules;

use inventory::{Limits, View};
use rules::Thresholds;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// What `tidy-apply`, `tidy-restore` and the update's tidy step answer where they are not
/// supported (every target but Unix): the writing modules are not built there at all.
pub const UNSUPPORTED: &str = "tidy writes are not supported on this system; nothing changed";

/// The apply of a target without the writing modules: it refuses before reading or writing.
#[cfg(not(unix))]
pub mod apply {
    use super::{Options, UNSUPPORTED};
    use serde_json::Value;
    use std::path::Path;

    pub struct Request<'a> {
        pub picks: &'a [String],
        pub confirm: &'a str,
        pub permission: &'a str,
    }

    pub fn apply(_: &Path, _: &Options, request: &Request) -> Result<Value, String> {
        let _ = (request.picks, request.confirm, request.permission);
        Err(UNSUPPORTED.into())
    }
}

/// The restore of a target without the writing modules: it refuses before reading or writing.
#[cfg(not(unix))]
pub mod restore {
    use super::UNSUPPORTED;
    use serde_json::Value;
    use std::path::Path;

    pub fn restore(_: &Path, _: &str, _: &[String], _: &str) -> Result<Value, String> {
        Err(UNSUPPORTED.into())
    }
}

/// Default entries visited below one top-level entry.
pub const DEFAULT_ENTRY_LIMIT: usize = 200_000;
/// Default seconds for one run.
pub const DEFAULT_TIME_LIMIT_SECS: u64 = 30;

/// What the caller asked: thresholds, memory index paths and the walk limits.
#[derive(Clone)]
pub struct Options {
    pub thresholds: Thresholds,
    pub memory: Vec<PathBuf>,
    pub limits: Limits,
    /// `tidy-inventory --measure`: walk every folder to its full depth. The plan, the apply and
    /// the update step do not read it.
    pub measure: bool,
    /// What the walk is for; only [`run_inventory`] asks for another walk than the plan's.
    view: View,
}

impl Options {
    /// Reads the arguments before any file is read; a bad `--threshold` is an error naming it.
    pub fn new(
        threshold_args: &[String],
        memory: Vec<PathBuf>,
        entry_limit: usize,
        time_limit_secs: u64,
    ) -> Result<Self, String> {
        Ok(Options {
            thresholds: Thresholds::parse(threshold_args)?,
            memory,
            limits: Limits {
                entries: entry_limit,
                seconds: time_limit_secs,
            },
            measure: false,
            view: View::Plan,
        })
    }
}

fn scan(home: &Path, opts: &Options) -> Result<inventory::Scan, String> {
    let moai = home.join(crate::home_root::MOAI_DIR);
    // The folder itself is read by its own directory data first: a link is refused, never followed.
    match std::fs::symlink_metadata(&moai) {
        Ok(md) if md.file_type().is_symlink() => {
            return Err(format!(
                "`{}` is a link; the tidy operations never follow a link, so nothing was read",
                moai.display()
            ));
        }
        Ok(md) if md.is_dir() => {}
        _ => return Err(format!("no `.moai` folder under `{}`", home.display())),
    }
    inventory::scan(&moai, opts.limits, &opts.thresholds, opts.view)
}

/// The path and a directory handle of `<home>/.moai` itself; a link there is refused. The
/// operations that write go through this handle, so no link below it is followed.
#[cfg(unix)]
fn open_moai(home: &Path) -> Result<(PathBuf, cap_std::fs::Dir), String> {
    use cap_fs_ext::DirExt;
    let path = home.join(crate::home_root::MOAI_DIR);
    let dir = cap_std::fs::Dir::open_ambient_dir(home, cap_std::ambient_authority())
        .and_then(|home| home.open_dir_nofollow(crate::home_root::MOAI_DIR))
        .map_err(|e| {
            format!(
                "`{}` is a link, not a folder or not readable ({}); nothing was changed",
                path.display(),
                e.kind()
            )
        })?;
    Ok((path, dir))
}

/// The inventory of `<home>/.moai`.
pub fn run_inventory(home: &Path, opts: &Options) -> Result<Value, String> {
    let mut asked = opts.clone();
    asked.view = View::Inventory {
        measure: opts.measure,
    };
    let scan = scan(home, &asked)?;
    let reports_check = scan
        .entries
        .iter()
        .find_map(|e| e.findings.as_ref().map(|f| f.json(e.measured)));
    Ok(json!({
        "home": home.display().to_string(),
        "moai": scan.moai.display().to_string(),
        "now": scan.now,
        "entries": scan.entries.iter().map(inventory::entry_json).collect::<Vec<_>>(),
        "kinds": scan.kinds.iter().map(|r| inventory::inventory_kind_json(r, &scan, &opts.thresholds)).collect::<Vec<_>>(),
        "reports_check": reports_check,
        "next": next_steps(&scan, opts.measure),
        "memory_index": memory::rows(&opts.memory),
        "writes": false,
    }))
}

/// What the reader of the inventory can do next; the inventory itself moves and removes nothing.
fn next_steps(scan: &inventory::Scan, measure: bool) -> Vec<&'static str> {
    let mut next = vec![
        "`moai tidy-plan <HOME>` names what may be archived or deleted; this check moves and removes nothing",
    ];
    // A secret folder has no size by design, so it asks for no further step. Nor does a folder
    // that is unmeasured only because such a folder lies below it.
    let unmeasured = || {
        scan.entries
            .iter()
            .filter(|e| !e.measured && e.class != "protected")
    };
    if unmeasured().any(|e| !e.skipped || e.over_limit || e.unreadable) {
        next.push(if measure {
            "a folder is still unmeasured: its reason says why; `--time-limit-secs` and `--entry-limit` raise the limits"
        } else {
            "`moai tidy-inventory <HOME> --measure` walks every folder to its full depth"
        });
    }
    if unmeasured().any(|e| e.skipped) {
        next.push("a folder with a secret folder below stays unmeasured: that folder is never entered, so no limit or option changes this");
    }
    if scan
        .entries
        .iter()
        .any(|e| e.findings.as_ref().is_some_and(|f| !f.is_empty()))
    {
        next.push("move what does not belong under `reports` by hand: code to the project's `.moai/tools/`, run logs to `<worktree>/target/<name>/`, keys to the vault (`moai key-set <provider> --prompt`)");
        next.push(
            "`moai reports-move-plan <PROJECT>` lists earlier reports still inside a project",
        );
    }
    next
}

/// The tidy plan of `<home>/.moai`.
pub fn run_plan(home: &Path, opts: &Options) -> Result<Value, String> {
    let scan = scan(home, opts)?;
    let (items, digest) = plan::build(&scan, &opts.thresholds);
    let memory_rows = memory::rows(&opts.memory);
    let tidy_text = memory::tidy_text(&memory_rows);
    let mut out = json!({
        "home": home.display().to_string(),
        "moai": scan.moai.display().to_string(),
        "now": scan.now,
        "items": items,
        "kinds": scan.kinds.iter().map(|r| inventory::kind_json(r, &opts.thresholds)).collect::<Vec<_>>(),
        "digest": digest,
        "memory_index": memory_rows,
        "writes": false,
    });
    // SPEC-20261204-update-progress-tidy REQ-4: a plan whose scan stopped at its limit is
    // marked partial beside the items, never passed off as a complete result.
    out["partial"] = json!(scan.partial);
    // SPEC-20261207-update-tidy-stable REQ-3: the digest of the items a stopped walk reached
    // (or of nothing, the empty-input hash) would be offered as the user's approval, so a
    // partial plan carries none.
    if scan.partial {
        out["digest"] = Value::Null;
    }
    if let Some(text) = tidy_text {
        out["memory_tidy"] = text;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{run_plan, Options, DEFAULT_ENTRY_LIMIT, DEFAULT_TIME_LIMIT_SECS};
    use std::fs;

    /// The plan, which the apply and the update step use, never walks further because the
    /// inventory was asked to measure: a folder below a retired tool's stays unread.
    #[test]
    fn the_plan_never_measures() {
        let home = tempfile::tempdir().unwrap();
        let moai = home.path().join(crate::home_root::MOAI_DIR);
        fs::create_dir_all(moai.join("cache/v1")).unwrap();
        fs::write(moai.join("cache/v1/bin"), vec![b'x'; 800]).unwrap();
        let mut opts = Options::new(
            &[],
            Vec::new(),
            DEFAULT_ENTRY_LIMIT,
            DEFAULT_TIME_LIMIT_SECS,
        )
        .unwrap();
        // The update step builds its options this way.
        assert!(!opts.measure);
        let plain = run_plan(home.path(), &opts).unwrap();
        opts.measure = true;
        let asked = run_plan(home.path(), &opts).unwrap();
        assert_eq!(plain["items"], asked["items"]);
        assert_eq!(plain["digest"], asked["digest"]);
        assert_eq!(asked["items"][0]["path"], "cache", "{asked}");
        assert_eq!(asked["items"][0]["bytes"], 0, "{asked}");
    }
}
