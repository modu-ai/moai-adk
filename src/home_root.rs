//! Which folder under HOME holds this generation's state: always `~/.moai`
//! (SPEC-20261123-home-state-retire REQ-16). The earlier `~/.moai-cli` ([`crate::home_state_retire::EARLIER_HOME_STATE`])
//! is neither asked about nor written; [`crate::home_state_retire`] is what moves it aside. What a
//! writer does under a Go, mixed, interrupted or refused `~/.moai` is the answer of
//! [`crate::home_write::check`], not of the resolver. A schema-2 marker (#2871 I2 R1,
//! [`crate::state_root::classify_home`]) keeps the layout of [`crate::home_layout`].

use std::path::{Path, PathBuf};

/// This generation's HOME state folder name (#2696 C4).
pub const MOAI_DIR: &str = crate::state_root::MOAI_DIR;

/// `.moai`, for every HOME. Makes no file-system call.
pub fn dir(_home: &Path) -> &'static str {
    MOAI_DIR
}

/// The layout's root under `home` ([`crate::home_layout::rust_path`], user decision D-M1):
/// `home/.moai`, for every HOME. Makes no file-system call.
pub fn path(home: &Path) -> PathBuf {
    crate::home_layout::rust_path(home, "")
}

/// Whether something that is neither a folder nor a link sits where the state root goes. Nothing
/// can be below it, so a plan or read path treats the state below as absent
/// (SPEC-20261127-home-write-check AC-5); a write is still refused by `home_write::check`. A link
/// is not covered: it is never followed and keeps its own refusal.
pub(crate) fn is_not_a_folder(home: &Path) -> bool {
    std::fs::symlink_metadata(path(home)).is_ok_and(|m| !m.is_dir() && !m.file_type().is_symlink())
}

/// The folder every backup of an update is made in: `<HOME>/.moai/backups`
/// (SPEC-20261125-update-conflict-baseline revision 3, REQ-17).
/// The earlier `~/.moai-cli` was retired by the user, so nothing new is written there; a backup it
/// already holds stays where it is, and the recovery ([`crate::recovery`]) neither reads nor
/// offers it (SPEC-20261123-home-state-retire REQ-18). The folder is not created here.
/// `Err` says why this HOME cannot take a backup: its `.moai` is a link or holds another
/// generation's state (verdict `go`, `mixed`, `interrupted` or `refuse`), which is never written
/// into. Reads only.
pub fn backup_root(home: &Path) -> Result<PathBuf, String> {
    let verdict = crate::state_root::classify_home(home);
    if matches!(
        verdict.generation,
        "go" | "mixed" | "interrupted" | "refuse"
    ) {
        return Err(format!(
            "the {MOAI_DIR} folder under HOME cannot take a backup (verdict {}: {})",
            verdict.generation, verdict.reason
        ));
    }
    Ok(path(home).join("backups"))
}

/// #2696 C4b2: a HOME with verdict `none` (no `~/.moai` of any kind, Go's included) is new. The
/// earlier `~/.moai-cli` is not looked at (decision D-8 (a) of SPEC-20261123-home-state-retire),
/// so a HOME that has only it starts on `~/.moai` like an empty one.
pub fn is_new_home(home: &Path) -> bool {
    crate::state_root::classify_home(home).generation == "none"
}

/// Make a new HOME's `~/.moai/` and its marker, so the HOME is classified as this generation's.
/// A v4 install that no command has marked yet ([`crate::home_install::unmarked_v4_install`])
/// gets the marker in the folder it already has (SPEC-20261213-fresh-home-marker REQ-4). Does
/// nothing for any other HOME (a Go `~/.moai` included) and says whether it wrote. The folder is
/// created exclusively and the marker published without overwriting.
pub fn adopt_new(home: &Path, created_by: &str) -> Result<bool, String> {
    let new = is_new_home(home);
    if !new && !crate::home_install::unmarked_v4_install(home) {
        return Ok(false);
    }
    if new {
        std::fs::create_dir(home.join(MOAI_DIR))
            .map_err(|_| format!("~/{MOAI_DIR}: folder create failed"))?;
    }
    crate::apply::publish_exclusive(
        &home.join(MOAI_DIR).join(crate::state_root::RUST_MARKER),
        &crate::state_root::marker_bytes(created_by, &[]),
    )?;
    Ok(true)
}

/// Both HOME state folders under `home`, this generation's and the earlier one, for a judgement
/// that must see both. Writes nothing and makes no file-system call.
pub(crate) fn both_state_dirs(home: &Path) -> [PathBuf; 2] {
    [MOAI_DIR, crate::home_state_retire::EARLIER_HOME_STATE].map(|name| home.join(name))
}

/// A folder name that is a HOME state root of either name (walks that look for the root).
pub fn is_state_dir_name(name: &std::ffi::OsStr) -> bool {
    name == crate::home_state_retire::EARLIER_HOME_STATE || name == MOAI_DIR
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn home_state_is_always_moai_and_both_names_are_state_folders() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        fs::create_dir(h.join(crate::home_state_retire::EARLIER_HOME_STATE)).unwrap();
        assert_eq!(dir(h), MOAI_DIR);
        assert_eq!(path(h), h.join(".moai"));
        assert_eq!(backup_root(h), Ok(h.join(".moai/backups")));
        assert!(is_state_dir_name(std::ffi::OsStr::new(".moai")));
        assert!(is_state_dir_name(std::ffi::OsStr::new(
            crate::home_state_retire::EARLIER_HOME_STATE
        )));
        assert!(!is_state_dir_name(std::ffi::OsStr::new(".moai-backup")));
    }

    #[test]
    fn both_state_folders_are_answered_and_nothing_is_made() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        assert_eq!(
            both_state_dirs(h),
            [
                h.join(".moai"),
                h.join(crate::home_state_retire::EARLIER_HOME_STATE)
            ]
        );
        assert_eq!(fs::read_dir(h).unwrap().count(), 0, "nothing is made");
    }

    #[test]
    fn only_a_home_with_no_moai_folder_is_adopted() {
        // New HOME: `.moai` and a marker that `dir` then reads.
        let home = tempfile::tempdir().unwrap();
        assert!(is_new_home(home.path()));
        assert_eq!(adopt_new(home.path(), "test"), Ok(true));
        assert_eq!(dir(home.path()), MOAI_DIR);
        // #2871 marker rename: the new name with generation "moai", and no earlier name.
        let written = fs::read_to_string(home.path().join(".moai/moai.json")).unwrap();
        assert!(written.contains(r#""generation": "moai""#), "{written}");
        assert!(!home.path().join(".moai/moai-cli.json").exists());
        assert_eq!(adopt_new(home.path(), "test"), Ok(false), "only once");
        // Only an earlier `~/.moai-cli`: a new HOME, and the earlier folder stays empty.
        let earlier = tempfile::tempdir().unwrap();
        fs::create_dir(
            earlier
                .path()
                .join(crate::home_state_retire::EARLIER_HOME_STATE),
        )
        .unwrap();
        assert!(is_new_home(earlier.path()));
        assert_eq!(adopt_new(earlier.path(), "test"), Ok(true));
        assert!(earlier.path().join(".moai/moai.json").is_file());
        assert_eq!(
            fs::read_dir(
                earlier
                    .path()
                    .join(crate::home_state_retire::EARLIER_HOME_STATE)
            )
            .unwrap()
            .count(),
            0
        );
        // A Go `~/.moai`: not ours, nothing written into it.
        let go = tempfile::tempdir().unwrap();
        fs::create_dir_all(go.path().join(".moai/state")).unwrap();
        fs::write(go.path().join(".moai/state/active-sessions.json"), "{}").unwrap();
        assert!(!is_new_home(go.path()));
        assert_eq!(adopt_new(go.path(), "test"), Ok(false));
        assert!(!go.path().join(".moai/moai-cli.json").exists());
        assert!(!go.path().join(".moai/moai.json").exists());
    }

    /// #2871 I2 R1 (D-M1): a schema-2 marker resolves HOME paths to the layout's root even
    /// beside Go markers. A schema-1 marker beside Go markers resolves there too; it stays `mixed`,
    /// which the write check refuses.
    #[test]
    fn a_schema_2_home_resolves_to_the_layout_root() {
        let v2 = r#"{"schema_version":2,"generation":"moai-cli"}"#;
        let v1 = r#"{"schema_version":1,"generation":"moai-cli"}"#;
        let home = |marker: &str| {
            let t = tempfile::tempdir().unwrap();
            fs::create_dir_all(t.path().join(".moai/state")).unwrap();
            fs::write(t.path().join(".moai/state/active-sessions.json"), "[]").unwrap();
            fs::write(t.path().join(".moai/moai-cli.json"), marker).unwrap();
            t
        };
        let shared = home(v2);
        let h = shared.path();
        assert_eq!(dir(h), MOAI_DIR);
        assert_eq!(path(h), crate::home_layout::rust_path(h, ""));
        assert_eq!(path(h), h.join(".moai"));
        assert!(!is_new_home(h));
        assert_eq!(adopt_new(h, "test"), Ok(false));
        let mixed = home(v1);
        assert_eq!(dir(mixed.path()), MOAI_DIR);
        assert_eq!(path(mixed.path()), mixed.path().join(".moai"));
        assert!(backup_root(mixed.path()).is_err(), "mixed takes no backup");
        assert!(!is_new_home(mixed.path()));
    }

    /// Production code asks [`dir`]/[`path`]; the earlier name is spelled only where both
    /// names are meant, plus unit-test fixtures of the earlier layout.
    #[test]
    fn home_state_paths_are_resolved_per_home() {
        let allowed: &[(&str, usize, &str)] = &[
            (
                "home_state_retire.rs",
                3,
                "the one place that names the earlier folder on purpose: the constant, the archive step's source path and one unit-test fixture",
            ),
            (
                "hooks.rs",
                1,
                "hooks are refused inside either HOME state root",
            ),
        ];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![root.clone()];
        let mut found = std::collections::BTreeMap::new();
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let rel = p
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if rel == "lib.rs" || rel == "home_root.rs" {
                    continue;
                }
                let n = fs::read_to_string(&p)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.trim_start().starts_with("//"))
                    .filter(|l| l.contains("EARLIER_HOME_STATE"))
                    .count();
                if n > 0 {
                    found.insert(rel, n);
                }
            }
        }
        let want: std::collections::BTreeMap<String, usize> = allowed
            .iter()
            .map(|(f, n, _)| (f.to_string(), *n))
            .collect();
        assert_eq!(found, want, "ask crate::home_root::{{dir, path}} instead");
    }
}
