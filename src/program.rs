//! Program resolution for spawns that must find git and other tools on every host
//! (the Windows release run's `git did not start: program not found` class). The
//! spawn sites hand a bare program name here and spawn what comes back; nothing
//! else about the spawn changes.
//!
//! The pure core takes the search directories as an argument so a test can pin it
//! without touching the process environment; the wrapper reads `PATH` once per call.

use std::fs;
use std::path::{Path, PathBuf};

/// True when `name` is a bare program name: no directory separators, no `.`/`..`.
/// Anything else is a path the caller spawns as given.
fn is_bare_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.contains('\\') && name != "." && name != ".."
}

/// Looks `name` up in `search`, trying the name itself and — where the host's loader
/// needs an executable suffix — the name with [`std::env::consts::EXE_SUFFIX`] appended.
/// The first existing regular file wins. `None` when nothing matches, so the caller can
/// fall back to the bare name and let the spawn report its own error message.
pub fn resolve_in(name: &str, search: &[PathBuf]) -> Option<PathBuf> {
    if !is_bare_name(name) {
        return None;
    }
    let exe = std::env::consts::EXE_SUFFIX;
    let mut candidates = vec![name.to_string()];
    if !exe.is_empty() && !name.ends_with(exe) {
        candidates.push(format!("{name}{exe}"));
    }
    for dir in search {
        for candidate in &candidates {
            let path = dir.join(candidate);
            if is_program_file(&path) {
                return Some(path);
            }
        }
    }
    None
}

/// [`resolve_in`] over the `PATH` directories of this process; the bare name comes back
/// unchanged when nothing matches.
pub fn resolve(name: &str) -> String {
    if !is_bare_name(name) {
        return name.to_string();
    }
    let search = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .unwrap_or_default();
    resolve_in(name, &search)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_string())
}

#[cfg(unix)]
fn is_program_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    // Follow symlinks: execvp spawns what a symlink points at, and a first-on-PATH git
    // that is a symlink (the macOS CI runner's homebrew git) must resolve (card C-913).
    // A dangling link fails the read and stays unresolved.
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_program_file(path: &Path) -> bool {
    fs::metadata(path).map(|m| m.is_file()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ: a bare name resolves against the given directories; the first hit wins.
    #[cfg(unix)]
    #[test]
    fn a_bare_name_resolves_in_the_search_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("git");
        std::fs::write(&program, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(
            resolve_in("git", &[dir.path().to_path_buf()]),
            Some(dir.path().join("git"))
        );
    }

    /// REQ: a name that is nowhere in the search returns None, so the caller falls back
    /// to the bare name and the spawn keeps its own error message.
    #[test]
    fn a_name_found_nowhere_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            resolve_in("git-not-here", &[dir.path().to_path_buf()]),
            None
        );
    }

    /// REQ: a path with separators is not a bare name and is never looked up.
    #[test]
    fn a_path_form_is_not_a_bare_name() {
        assert!(!is_bare_name("tools/git"));
        assert!(!is_bare_name(r"C:\bin\git.exe"));
        assert!(!is_bare_name("."));
        assert!(is_bare_name("git"));
    }

    /// REQ (card C-913): a symlink to an executable program resolves. execvp follows
    /// symlinks, and the macOS CI runner's first-on-PATH homebrew git is a symlink —
    /// resolve used to skip it (symlink_metadata calls a symlink not a file), so the
    /// product fell back to another git whose older answers broke two release tests.
    #[cfg(unix)]
    #[test]
    fn a_symlink_to_an_executable_program_resolves() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real-git");
        std::fs::write(&real, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o755)).unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let link = bin.join("git");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(resolve_in("git", &[bin]), Some(link));
    }

    /// REQ (card C-913): a dangling symlink is not a program — nothing to spawn.
    #[cfg(unix)]
    #[test]
    fn a_dangling_symlink_does_not_resolve() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        std::os::unix::fs::symlink(dir.path().join("gone"), bin.join("git")).unwrap();
        assert_eq!(resolve_in("git", &[bin]), None);
    }
}
