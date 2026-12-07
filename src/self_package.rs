//! A binary that lands without its package lays the package out beside itself
//! (SPEC-20261207-upgrade-path-v3). The v3 updater extracts only `moai` from its archive and the
//! auto-update writes only `bin/moai`, so the version folder holds a binary and no
//! `skills/moai` or `agents`, and the next `moai update` would end with "no skill package
//! installed with this binary". The binary carries the package ([`crate::package_embed`]); when
//! it runs from `<state folder>/versions/<version>/bin/` and a target is missing, it unpacks
//! the missing targets into that version folder. A link or a stray entry at a target is
//! refused and nothing is written. A binary anywhere else is left alone: the caller names the
//! install command.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The command that installs a whole version; named when a binary outside the version layout
/// has no package beside it.
pub const INSTALL_COMMAND: &str = "curl -fsSL https://adk.mo.ai.kr/install.sh | sh";

/// The folders a version folder keeps its package in, relative to the version folder.
const TARGETS: [&str; 2] = ["skills/moai", "agents"];

/// Lays the package out beside the running binary when it sits in a version folder that lacks
/// a target. `Ok` when nothing was missing, when the binary is not in the layout, or when the
/// unpack succeeded and the unpacked skill package passes the package rules.
pub fn ensure(home: &Path) -> Result<()> {
    let exe = std::env::current_exe().map_err(|_| "current executable unavailable".to_string())?;
    ensure_for(home, &exe)
}

/// [`ensure`] for the binary at `exe`.
pub fn ensure_for(home: &Path, exe: &Path) -> Result<()> {
    let (Ok(exe), Ok(canonical_home)) = (fs::canonicalize(exe), fs::canonicalize(home)) else {
        return Ok(());
    };
    let Some(bin) = exe.parent() else {
        return Ok(());
    };
    if crate::bin_names::versions_dir_of(&canonical_home, bin).is_none() {
        return Ok(());
    }
    let Some(folder) = bin.parent() else {
        return Ok(());
    };
    let missing = missing_targets(folder)?;
    if missing.is_empty() {
        return Ok(());
    }
    crate::home_write::check(home)?;
    unpack(folder, &missing)?;
    if missing.contains(&"skills/moai") {
        crate::update::stage_package(&folder.join("skills/moai"))
            .map_err(|e| format!("the unpacked skill package is refused: {e}"))?;
    }
    Ok(())
}

/// The targets of `folder` that do not exist yet. A target or the `skills` folder above it
/// that is a link or not a folder is refused, naming the path.
fn missing_targets(folder: &Path) -> Result<Vec<&'static str>> {
    let skills = folder.join("skills");
    match fs::symlink_metadata(&skills) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => return Err(refused(&skills)),
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err(unreadable(&skills)),
    }
    let mut missing = Vec::new();
    for target in TARGETS {
        let path = folder.join(target);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(refused(&path)),
            Err(e) if e.kind() == ErrorKind::NotFound => missing.push(target),
            Err(_) => return Err(unreadable(&path)),
        }
    }
    Ok(missing)
}

fn refused(path: &Path) -> String {
    format!(
        "{} is a link or not a folder; the package is not unpacked there and nothing was written",
        path.display()
    )
}

fn unreadable(path: &Path) -> String {
    format!("{} cannot be read; nothing was written", path.display())
}

/// Writes the missing targets into a stage folder beside them, then renames each into place;
/// the stage folder is removed whatever happens.
fn unpack(folder: &Path, missing: &[&str]) -> Result<()> {
    let stage = folder.join(format!(".package-stage-{}", std::process::id()));
    fs::create_dir(&stage).map_err(|e| format!("cannot create {}: {e}", stage.display()))?;
    let done = write_stage(&stage, missing).and_then(|()| place(folder, &stage, missing));
    let _ = fs::remove_dir_all(&stage);
    done
}

fn write_stage(stage: &Path, missing: &[&str]) -> Result<()> {
    for target in missing {
        fs::create_dir_all(stage.join(target))
            .map_err(|e| format!("cannot create {}: {e}", stage.join(target).display()))?;
    }
    for (path, bytes) in crate::package_embed::files() {
        if !missing.iter().any(|t| path.starts_with(&format!("{t}/"))) {
            continue;
        }
        let dest = stage.join(path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::write(&dest, bytes).map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
    }
    Ok(())
}

fn place(folder: &Path, stage: &Path, missing: &[&str]) -> Result<()> {
    for target in missing {
        let dest = folder.join(target);
        if let Some(parent) = dest.parent() {
            match fs::create_dir(parent) {
                Ok(()) => {}
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(format!("cannot create {}: {e}", parent.display())),
            }
        }
        if let Err(e) = fs::rename(stage.join(target), &dest) {
            // Another run placed the same target first: that one is complete, keep it.
            let placed = fs::symlink_metadata(&dest).is_ok_and(|m| m.is_dir());
            if !placed {
                return Err(format!("cannot place {}: {e}", dest.display()));
            }
        }
    }
    Ok(())
}
