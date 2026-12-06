//! The `windows_clippy` step of `check affected` (SPEC-20261130-windows-target-check): a project
//! that declares the `x86_64-pc-windows-msvc` target has its Rust changes linted for that target
//! before they land.
//!
//! The step is the type check and clippy of the target only. C code is skipped through two
//! stand-in programs, so C compiling, linking and running are not checked.

use super::{cargo_step, Facts, Step};
use std::ffi::OsString;
use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The label of the step, in the plan, the summary and the log name.
pub(super) const LABEL: &str = "windows_clippy";

const TRIPLE: &str = "x86_64-pc-windows-msvc";

/// The folder of the stand-ins under the build folder.
const FOLDER: &str = "windows-stand-ins";

/// Per C tool: the target-named variable this step sets, its hyphen spelling and the stand-in's
/// file name.
const TOOLS: [(&str, &str, &str); 2] = [
    (
        "CC_x86_64_pc_windows_msvc",
        "CC_x86_64-pc-windows-msvc",
        "cc",
    ),
    (
        "AR_x86_64_pc_windows_msvc",
        "AR_x86_64-pc-windows-msvc",
        "ar",
    ),
];

/// Both stand-ins are this one script: it creates the object `-Fo<path>` names and the library
/// `-out:<path>` names, and does nothing else (REQ-8).
const STAND_IN: &str = r#"#!/bin/sh
for a in "$@"; do
  case "$a" in
    -Fo?*) : > "${a#-Fo}" ;;
    -out:?*) : > "${a#-out:}" ;;
  esac
done
exit 0
"#;

/// Puts the step right after `clippy` when the checked tree declares the target, the range changes
/// a Rust path and the host is not Windows (REQ-1, REQ-3). It only reads.
pub(super) fn plan(planned: &mut Vec<Step>, facts: &Facts) {
    if !wanted(cfg!(windows), declared(&facts.root), &facts.changed) {
        return;
    }
    if let Some(at) = planned.iter().position(|s| s.label == "clippy") {
        let step = cargo_step(
            LABEL,
            &["clippy"],
            &["--all-targets", "--target", TRIPLE, "--", "-D", "warnings"],
        );
        planned.insert(at + 1, step);
    }
}

fn wanted(host_windows: bool, declared: bool, changed: &[String]) -> bool {
    !host_windows && declared && changed.iter().any(|p| rust_path(p))
}

/// Whether a changed path (a deleted one included) can change what the Rust lint says.
pub(super) fn rust_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.ends_with(".rs")
        || matches!(
            name,
            "Cargo.toml" | "Cargo.lock" | "rust-toolchain" | "rust-toolchain.toml"
        )
        || path.starts_with(".cargo/")
}

/// Whether the checked tree declares the target: `[dist] targets` of `dist-workspace.toml` holds
/// the triple, or `ci.systems` of the profile holds `windows`. A source that cannot be read or
/// parsed declares nothing.
fn declared(root: &Path) -> bool {
    let dist = fs::read_to_string(root.join("dist-workspace.toml"))
        .ok()
        .and_then(|text| text.parse::<toml_edit::DocumentMut>().ok())
        .is_some_and(|doc| {
            doc.get("dist")
                .and_then(|d| d.get("targets"))
                .and_then(toml_edit::Item::as_array)
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(TRIPLE)))
        });
    dist || crate::profile::read_profile(root).is_ok_and(|(profile, _)| {
        profile
            .ci
            .is_some_and(|ci| ci.systems.iter().any(|s| s == "windows"))
    })
}

/// What the run does with the step once it holds the heavy slot.
pub(super) enum Prepared {
    /// Run it with these variables added to its environment.
    Ready(Vec<(&'static str, OsString)>),
    /// A stand-in cannot be written safely: the step fails and no cargo starts.
    Refused,
    /// The target's standard library is not found, for this reason: no cargo starts and there is
    /// no exit status.
    NotRun(String),
}

/// Asks for the target's standard library in the checkout `dir`, then writes the stand-ins under
/// the build folder `build`. A step that must not start has its reason written to `log`.
pub(super) fn prepare(dir: &Path, build: &Path, log: &Path) -> Prepared {
    let say = |why: &str| {
        let _ = fs::write(log, format!("{why}\n"));
    };
    if let Err(why) = library(dir) {
        say(&why);
        return Prepared::NotRun(why);
    }
    match stand_ins(build) {
        Ok(folder) => {
            let mut vars = variables(&folder, |name| std::env::var_os(name).is_some());
            // The cc crate wraps the C compiler with a `RUSTC_WRAPPER` named sccache, which
            // refuses the stand-in. Set and empty, not removed: an empty value also overrides
            // `build.rustc-wrapper` of a cargo config.
            for name in ["RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER"] {
                vars.push((name, OsString::new()));
            }
            Prepared::Ready(vars)
        }
        Err(why) => {
            say(&why);
            Prepared::Refused
        }
    }
}

/// `rustc` answers a path also for a target that is not installed, so the folder decides.
fn library(dir: &Path) -> Result<(), String> {
    let asked = format!("rustc --print target-libdir --target {TRIPLE}");
    let mut cmd = Command::new("rustc");
    cmd.args(["--print", "target-libdir", "--target", TRIPLE])
        .current_dir(dir)
        .stdin(Stdio::null());
    super::unnumbered(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("not run: `{asked}` cannot start ({e})"))?;
    if !out.status.success() {
        return Err(format!("not run: `{asked}` failed ({})", out.status));
    }
    let answer = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if answer.is_empty() || !dir.join(&answer).is_dir() {
        return Err(format!(
            "not run: the standard library of {TRIPLE} is not installed; `{asked}` names no existing folder: {answer}"
        ));
    }
    Ok(())
}

/// Makes `<build folder>/windows-stand-ins/` hold both stand-ins and answers that folder.
///
/// @cc:careful The folder and both names are read as the entries themselves (a link is never
/// followed) and all are judged before one is written, so a link or a wrong kind of file refuses
/// the step with nothing written (REQ-7).
fn stand_ins(build: &Path) -> Result<PathBuf, String> {
    let at = |path: &Path, what: String| format!("stand-in refused: {} {what}", path.display());
    fs::create_dir_all(build).map_err(|e| at(build, format!("cannot be created: {e}")))?;
    let folder = fs::canonicalize(build)
        .map_err(|e| at(build, format!("cannot be resolved: {e}")))?
        .join(FOLDER);
    match fs::create_dir(&folder) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => {
            return Err(at(&folder, format!("cannot be created: {e}")));
        }
        _ => {}
    }
    if !fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
        return Err(at(&folder, "is a link or is not a folder".to_string()));
    }
    let paths = TOOLS.map(|(_, _, name)| folder.join(name));
    for path in &paths {
        match fs::symlink_metadata(path) {
            Ok(m) if !m.is_file() => {
                return Err(at(path, "is a link or is not a regular file".to_string()));
            }
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(at(path, format!("cannot be read: {e}")));
            }
            _ => {}
        }
    }
    for path in &paths {
        write_stand_in(path).map_err(|e| at(path, format!("cannot be written: {e}")))?;
    }
    Ok(folder)
}

/// Leaves an unchanged executable stand-in as it is, so a build sees no new file. Otherwise writes
/// a new file beside it and renames that over the name.
///
/// @cc:careful Never open `path` itself for writing: the rename replaces the directory entry, so
/// the content behind a hard link or a link put there meanwhile stays as it was.
fn write_stand_in(path: &Path) -> std::io::Result<()> {
    let unchanged = fs::symlink_metadata(path)
        .is_ok_and(|m| m.is_file() && m.len() == STAND_IN.len() as u64 && executable(&m))
        && fs::read(path).is_ok_and(|bytes| bytes == STAND_IN.as_bytes());
    if unchanged {
        return Ok(());
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = path.with_file_name(format!(".{name}.{}-{nanos}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let written = file
        .write_all(STAND_IN.as_bytes())
        .and_then(|()| set_executable(&file));
    // Closed before the rename, so no write handle is left when a build starts the program.
    drop(file);
    let done = written.and_then(|()| fs::rename(&temp, path));
    if done.is_err() {
        let _ = fs::remove_file(&temp);
    }
    done
}

fn executable(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o100 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        true
    }
}

fn set_executable(file: &fs::File) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o755))
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        Ok(())
    }
}

/// The compiler and archiver variables the step gets: each stand-in, unless either spelling of its
/// variable is already set (REQ-5).
fn variables(folder: &Path, set: impl Fn(&str) -> bool) -> Vec<(&'static str, OsString)> {
    TOOLS
        .iter()
        .filter(|(own, hyphen, _)| !set(own) && !set(hyphen))
        .map(|(own, _, name)| (*own, folder.join(name).into_os_string()))
        .collect()
}

/// The record of a step that did not run: no exit status, a state and the reason. It is not one of
/// the run's results, so the verdict, `stopped_at` and the rerun stay as they are.
pub(super) fn not_run_record(s: &Step, log: &Path, reason: &str) -> serde_json::Value {
    let mut words = vec![s.program.clone()];
    words.extend(s.args.iter().cloned());
    serde_json::json!({
        "label": s.label,
        "exit": null,
        "state": "not_run",
        "reason": reason,
        "log": log.to_string_lossy(),
        "command": words,
    })
}

/// The summary line with ` windows_clippy=not_run` right after its `clippy=<code>` word.
pub(super) fn with_not_run(line: String) -> String {
    let Some(at) = line.find(" clippy=") else {
        return line;
    };
    let word = at + 1;
    let end = line[word..].find(' ').map_or(line.len(), |n| word + n);
    format!("{} {LABEL}=not_run{}", &line[..end], &line[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_windows_host_or_a_missing_condition_plans_nothing() {
        let rust = paths(&["README.md", "src/lib.rs"]);
        assert!(wanted(false, true, &rust));
        assert!(!wanted(true, true, &rust), "a Windows host");
        assert!(!wanted(false, false, &rust), "no declaration");
        assert!(!wanted(false, true, &paths(&["README.md"])), "no Rust path");
        assert!(!wanted(false, true, &[]), "an empty range");
    }

    #[test]
    fn a_rust_path_is_named_by_its_file_or_the_top_cargo_folder() {
        for yes in [
            "a.rs",
            "x/y/Cargo.toml",
            "Cargo.lock",
            "x/rust-toolchain",
            "rust-toolchain.toml",
            ".cargo/config.toml",
        ] {
            assert!(rust_path(yes), "{yes}");
        }
        for no in [
            "README.md",
            "a.rs.txt",
            "Cargo.toml.orig",
            "x/.cargo/config.toml",
            ".cargo",
        ] {
            assert!(!rust_path(no), "{no}");
        }
    }

    #[test]
    fn an_unreadable_or_malformed_source_declares_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let dist = root.join("dist-workspace.toml");
        assert!(!declared(root), "no source");
        for text in [
            "[dist\n",
            "[dist]\ntargets = \"x86_64-pc-windows-msvc\"\n",
            "[dist]\ntargets = []\n",
        ] {
            fs::write(&dist, text).unwrap();
            assert!(!declared(root), "{text:?}");
        }
        let state = root.join(crate::state_root::MOAI_DIR);
        fs::create_dir(&state).unwrap();
        fs::write(state.join("project.yaml"), "ci: {systems: [windows]}\n").unwrap();
        assert!(!declared(root), "a profile that cannot be parsed");
        fs::write(&dist, "[dist]\ntargets = [\"x86_64-pc-windows-msvc\"]\n").unwrap();
        assert!(declared(root));
    }

    #[test]
    fn a_hard_linked_stand_in_is_replaced_and_never_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("victim");
        fs::write(&victim, "victim\n").unwrap();
        let folder = dir.path().join(FOLDER);
        fs::create_dir(&folder).unwrap();
        fs::hard_link(&victim, folder.join("cc")).unwrap();
        stand_ins(dir.path()).unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "victim\n");
        assert_eq!(fs::read_to_string(folder.join("cc")).unwrap(), STAND_IN);
    }

    #[test]
    fn only_a_changed_stand_in_is_written_again() {
        let dir = tempfile::tempdir().unwrap();
        // The build folder and its parents do not exist yet.
        let build = dir.path().join("a").join("target");
        let folder = stand_ins(&build).unwrap();
        let cc = folder.join("cc");
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        let file = fs::File::options().write(true).open(&cc).unwrap();
        file.set_modified(old).unwrap();
        drop(file);
        stand_ins(&build).unwrap();
        assert_eq!(fs::metadata(&cc).unwrap().modified().unwrap(), old);
        // One byte more than the script is a change.
        fs::write(&cc, format!("{STAND_IN}\n")).unwrap();
        stand_ins(&build).unwrap();
        assert_eq!(fs::read_to_string(&cc).unwrap(), STAND_IN);
        let mut names: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["ar", "cc"], "no temporary file is left");
    }

    #[cfg(unix)]
    #[test]
    fn a_stand_in_that_lost_its_execute_bit_is_written_again() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let ar = stand_ins(dir.path()).unwrap().join("ar");
        fs::set_permissions(&ar, fs::Permissions::from_mode(0o644)).unwrap();
        stand_ins(dir.path()).unwrap();
        assert!(executable(&fs::metadata(&ar).unwrap()));
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_or_a_folder_without_permission_refuses() {
        use std::os::unix::fs::{FileTypeExt, PermissionsExt};
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(FOLDER);
        fs::create_dir(&folder).unwrap();
        let cc = folder.join("cc");
        assert!(Command::new("mkfifo").arg(&cc).status().unwrap().success());
        let why = stand_ins(dir.path()).unwrap_err();
        assert!(why.contains("is not a regular file"), "{why}");
        assert!(fs::symlink_metadata(&cc).unwrap().file_type().is_fifo());
        assert!(fs::symlink_metadata(folder.join("ar")).is_err());

        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(FOLDER);
        fs::create_dir(&folder).unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
        // The superuser writes into such a folder, so there is nothing to refuse for it.
        if fs::write(folder.join("probe"), "").is_err() {
            let why = stand_ins(dir.path()).unwrap_err();
            assert!(why.contains("cannot be written"), "{why}");
        }
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    }
}
