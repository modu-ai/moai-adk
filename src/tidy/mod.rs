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

use inventory::Limits;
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
pub struct Options {
    pub thresholds: Thresholds,
    pub memory: Vec<PathBuf>,
    pub limits: Limits,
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
    inventory::scan(&moai, opts.limits, &opts.thresholds)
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
    let scan = scan(home, opts)?;
    Ok(json!({
        "home": home.display().to_string(),
        "moai": scan.moai.display().to_string(),
        "now": scan.now,
        "entries": scan.entries.iter().map(inventory::entry_json).collect::<Vec<_>>(),
        "kinds": scan.kinds.iter().map(|r| inventory::kind_json(r, &opts.thresholds)).collect::<Vec<_>>(),
        "memory_index": memory::rows(&opts.memory),
        "writes": false,
    }))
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
