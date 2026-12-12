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

// ---------------------------------------------------------------------------------------------
// The settle (SPEC-20261207-v3-reexec-self-install). The v3 updater replaces its own binary with
// this one at the old path (after copying the v3 binary to `<path>.backup.<unix>`) and runs
// `moai --moai-reexeced update`. That binary sits outside a version folder with no package beside
// it, so the settle gives it a version folder under the state folder: the binary, the embedded
// package, the bin link, and a link from the old path to the bin link. Only a flagged `update`
// asks for it; the caller drops the flag first.
// ---------------------------------------------------------------------------------------------

/// What [`settle`] found.
#[derive(Debug)]
pub enum Settle {
    /// The binary is in a version folder, or has a package beside it: nothing to settle.
    NotNeeded,
    /// The binary was settled: run the update as `new_exe`, and show `notes` on stderr.
    Done {
        new_exe: std::path::PathBuf,
        notes: Vec<String>,
    },
}

/// The launcher's file name in a version folder (the settle runs on Unix only).
#[cfg(unix)]
const LAUNCHER: &str = "moai";

/// Settles the running binary (`old_path` is the path it was started from).
pub fn settle(home: &Path, old_path: &Path) -> Result<Settle> {
    let exe = std::env::current_exe().map_err(|_| "current executable unavailable".to_string())?;
    settle_for(home, old_path, &exe)
}

/// [`settle`] for the binary at `exe`.
pub fn settle_for(home: &Path, old_path: &Path, exe: &Path) -> Result<Settle> {
    let (Ok(exe), Ok(canonical_home)) = (fs::canonicalize(exe), fs::canonicalize(home)) else {
        return Ok(Settle::NotNeeded);
    };
    let Some(bin) = exe.parent() else {
        return Ok(Settle::NotNeeded);
    };
    if crate::bin_names::versions_dir_of(&canonical_home, bin).is_some() {
        return Ok(Settle::NotNeeded);
    }
    if bin.parent().is_some_and(|f| f.join("skills/moai").is_dir()) {
        return Ok(Settle::NotNeeded);
    }
    match settle_into(home, old_path, &exe) {
        Ok((new_exe, notes)) => Ok(Settle::Done { new_exe, notes }),
        Err(reason) => Err(format!(
            "{reason}\nNothing outside the settle's own stage folder was written. Install a \
             whole version with `{INSTALL_COMMAND}`."
        )),
    }
}

/// The files this settle made, so a failure can take them away again.
#[cfg(unix)]
#[derive(Default)]
struct Made {
    folder: Option<std::path::PathBuf>,
    stage: Option<std::path::PathBuf>,
    temp: Option<std::path::PathBuf>,
}

#[cfg(unix)]
impl Made {
    fn undo(&self) {
        if let Some(t) = &self.temp {
            let _ = fs::remove_file(t);
        }
        if let Some(s) = &self.stage {
            let _ = fs::remove_dir_all(s);
        }
        if let Some(f) = &self.folder {
            let _ = fs::remove_dir_all(f);
        }
    }
}

#[cfg(unix)]
fn settle_into(
    home: &Path,
    old_path: &Path,
    exe: &Path,
) -> Result<(std::path::PathBuf, Vec<String>)> {
    let mut made = Made::default();
    settle_steps(home, old_path, exe, &mut made).inspect_err(|_| made.undo())
}

#[cfg(not(unix))]
fn settle_into(
    _home: &Path,
    _old_path: &Path,
    _exe: &Path,
) -> Result<(std::path::PathBuf, Vec<String>)> {
    Err("this binary cannot settle itself on this platform".to_string())
}

/// A component that exists must be a real folder: a link or a file is refused, naming it.
#[cfg(unix)]
fn require_folder_or_absent(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => Ok(()),
        Ok(_) => Err(refused(path)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err(unreadable(path)),
    }
}

#[cfg(unix)]
fn settle_steps(
    home: &Path,
    old_path: &Path,
    exe: &Path,
    made: &mut Made,
) -> Result<(std::path::PathBuf, Vec<String>)> {
    use std::os::unix::fs::symlink;
    crate::home_write::check(home).map_err(String::from)?;
    let state = crate::home_root::path(home);
    let versions = state.join("versions");
    let path_dir = state.join("path");
    let version = crate::BUILD_VERSION;
    let folder = versions.join(version);
    let installed = folder.join("bin").join(LAUNCHER);
    for component in [&state, &versions, &path_dir] {
        require_folder_or_absent(component)?;
    }
    fs::create_dir_all(&versions)
        .map_err(|e| format!("cannot create {}: {e}", versions.display()))?;
    // The version folder: built in a stage folder, then renamed into place.
    let stage = versions.join(format!(".settle-stage-{}", std::process::id()));
    fs::create_dir(&stage).map_err(|e| format!("cannot create {}: {e}", stage.display()))?;
    made.stage = Some(stage.clone());
    match fs::symlink_metadata(&folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            fs::create_dir_all(stage.join("bin"))
                .map_err(|e| format!("cannot create {}: {e}", stage.join("bin").display()))?;
            fs::copy(exe, stage.join("bin").join(LAUNCHER))
                .map_err(|e| format!("cannot copy the binary into {}: {e}", folder.display()))?;
            write_stage(&stage, &TARGETS)?;
            fs::rename(&stage, &folder)
                .map_err(|e| format!("cannot place {}: {e}", folder.display()))?;
            made.stage = None;
            made.folder = Some(folder.clone());
        }
        Ok(m) if m.is_dir() => {
            let own = fs::read(exe).map_err(|e| format!("cannot read {}: {e}", exe.display()))?;
            if fs::read(&installed).ok().as_deref() != Some(own.as_slice()) {
                return Err(format!(
                    "{} already exists and is not this binary; nothing was written",
                    installed.display()
                ));
            }
            let _ = fs::remove_dir_all(&stage);
            made.stage = None;
            ensure_for(home, &installed)?;
        }
        Ok(_) => return Err(refused(&folder)),
        Err(_) => return Err(unreadable(&folder)),
    }
    crate::update::stage_package(&folder.join("skills/moai"))
        .map_err(|e| format!("the unpacked skill package is refused: {e}"))?;
    // The bin link: one rename of a link written beside it.
    fs::create_dir_all(&path_dir)
        .map_err(|e| format!("cannot create {}: {e}", path_dir.display()))?;
    let link = path_dir.join(LAUNCHER);
    let previous = match fs::symlink_metadata(&link) {
        Ok(m) if m.file_type().is_symlink() => fs::read_link(&link).ok(),
        Ok(_) => return Err(refused(&link)),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(_) => return Err(unreadable(&link)),
    };
    let target = std::path::PathBuf::from(format!("../versions/{version}/bin/{LAUNCHER}"));
    let temp = path_dir.join(format!(".settle-link-{}", std::process::id()));
    made.temp = Some(temp.clone());
    symlink(&target, &temp).map_err(|e| format!("cannot write {}: {e}", temp.display()))?;
    fs::rename(&temp, &link).map_err(|e| format!("cannot switch {}: {e}", link.display()))?;
    made.temp = None;
    if fs::read_link(&link).ok().as_deref() != Some(target.as_path()) {
        match &previous {
            Some(p) => {
                let back = path_dir.join(format!(".settle-back-{}", std::process::id()));
                if symlink(p, &back).is_ok() && fs::rename(&back, &link).is_err() {
                    let _ = fs::remove_file(&back);
                }
            }
            None => {
                let _ = fs::remove_file(&link);
            }
        }
        return Err(format!(
            "the link {} does not name the new version",
            link.display()
        ));
    }
    // From here the install is complete; what follows only tidies the old path and tells.
    let mut notes = vec![format!(
        "settled into {} (bin link {})",
        folder.display(),
        link.display()
    )];
    notes.extend(old_path_notes(old_path, &link));
    Ok((installed, notes))
}

/// Links the old path to the bin link when it is a regular file, and says what happened and where
/// the v3 backup is.
#[cfg(unix)]
fn old_path_notes(old_path: &Path, link: &Path) -> Vec<String> {
    use std::os::unix::fs::symlink;
    let mut notes = Vec::new();
    let is_file = fs::symlink_metadata(old_path).is_ok_and(|m| m.file_type().is_file());
    if is_file {
        let by_hand = format!("ln -sf {} {}", link.display(), old_path.display());
        let done = old_path.parent().map(|dir| {
            let temp = dir.join(format!(".settle-old-{}", std::process::id()));
            let _ = fs::remove_file(&temp);
            let done = symlink(link, &temp).and_then(|()| fs::rename(&temp, old_path));
            if done.is_err() {
                let _ = fs::remove_file(&temp);
            }
            done
        });
        match done {
            Some(Ok(())) => notes.push(format!(
                "{} now links to {}; every moai started from it runs the installed binary",
                old_path.display(),
                link.display()
            )),
            Some(Err(e)) => notes.push(format!(
                "{} stays the v4 binary: it cannot be replaced ({e}); link it by hand with \
                 `{by_hand}`",
                old_path.display()
            )),
            None => notes.push(format!(
                "{} stays the v4 binary; link it by hand with `{by_hand}`",
                old_path.display()
            )),
        }
    }
    if let Some(backup) = newest_backup(old_path) {
        notes.push(format!(
            "the v3 backup is kept at {}; to go back to v3 run `rm {} && cp {} {}`",
            backup.display(),
            old_path.display(),
            backup.display(),
            old_path.display()
        ));
    }
    notes
}

/// The newest `<old path>.backup.<unix>` beside the old path, by the number after `.backup.`.
#[cfg(unix)]
fn newest_backup(old_path: &Path) -> Option<std::path::PathBuf> {
    let dir = old_path.parent()?;
    let prefix = format!("{}.backup.", old_path.file_name()?.to_string_lossy());
    fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let n: u64 = name.strip_prefix(&prefix)?.parse().ok()?;
            Some((n, e.path()))
        })
        .max_by_key(|(n, _)| *n)
        .map(|(_, p)| p)
}
