//! #2696 C4c: which folder under the git common dir holds the clone-shared state (claims,
//! goal, sessions, run receipts) — the clone twin of [`crate::state_root::dir`]. The fixed
//! name is [`crate::CLONE_STATE_DIR`] (`moai`, D-3), and two earlier folders can still own
//! the place: `<common>/.moai` once [`crate::state_root::classify`] says `rust` there (a
//! valid marker `<common>/.moai/moai.json`, or the earlier marker name
//! `<common>/.moai/moai-cli.json`), and the real data folder `<common>/.moai-cli`
//! ([`crate::state_root::EARLIER_PROJECT_DIR`], D-C4-1) while it exists. An earlier build
//! also wrote a new clone's state to `<common>/.moai` with no marker, so a non-empty one is
//! still read. A common folder with none of these resolves to the fixed name `moai`. Read
//! both, one writes.
//!
//! The fixed name is where the guard record already lives
//! ([`crate::card::guard::RECORD_FILE`] spells `moai/integration-branch`), so a fresh clone
//! and a guarded clone resolve alike and the record's folder flips nothing. The earlier
//! argument must be the old data name, never the fixed name: a reversed argument made the
//! register write `.git/.moai` on a fresh clone and a later `card land` — which creates the
//! guard record's folder — read `.git/moai` instead (C-753).
//!
//! Nothing moves this state and nothing writes that marker yet (decision D-C4-1 default,
//! #2696 6867006943): running lanes keep their claims and sessions in `.moai-cli` until the
//! user picks the time for an explicit move. Reads only.

use std::path::{Path, PathBuf};

/// `.moai` when `common/.moai` is this generation's (verdict `rust`), `.moai-cli` while the
/// earlier data folder exists, `.moai` when it holds unmarked state, else the fixed name `moai`.
pub fn dir(common: &Path) -> &'static str {
    match crate::state_root::classify(common).generation {
        // A common dir this generation owns (a valid marker) keeps `.moai`.
        "rust" | "rust-first" => crate::state_root::MOAI_DIR,
        // The real data of an existing clone stays readable where it is (D-C4-1). A link
        // counts and is never followed, exactly as `resolves_to_moai` reads the earlier
        // folder.
        _ if std::fs::symlink_metadata(common.join(crate::state_root::EARLIER_PROJECT_DIR))
            .is_ok() =>
        {
            crate::state_root::EARLIER_PROJECT_DIR
        }
        // Unmarked state an earlier build wrote there: its sessions and claims stay found.
        "unknown" => crate::state_root::MOAI_DIR,
        // A common folder with neither holds the fixed name (D-3). The guard record lives
        // here, so its folder flips nothing.
        _ => crate::CLONE_STATE_DIR,
    }
}

/// `common/<dir(common)>`.
pub fn path(common: &Path) -> PathBuf {
    common.join(dir(common))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_fixed_name_is_the_default_and_the_earlier_folders_own_the_place() {
        let common = tempfile::tempdir().unwrap();
        let c = common.path();
        assert_eq!(
            dir(c),
            crate::CLONE_STATE_DIR,
            "nothing there: the fixed name (D-3)"
        );
        // The guard record's fixed-name folder (the file `card land` writes) flips nothing:
        // a clone that registered before its first landing keeps reading the same folder
        // afterwards (C-753). The record spells the fixed name — pin the coupling, so a
        // rename of one cannot silently leave the other behind.
        assert!(
            crate::card::guard::RECORD_FILE
                .strip_prefix(crate::CLONE_STATE_DIR)
                .is_some_and(|rest| rest.starts_with('/')),
            "the guard record lives under the fixed name: {}",
            crate::card::guard::RECORD_FILE
        );
        fs::create_dir_all(c.join(crate::CLONE_STATE_DIR)).unwrap();
        fs::write(c.join(crate::card::guard::RECORD_FILE), "refs/heads/NeXT\n").unwrap();
        assert_eq!(
            dir(c),
            crate::CLONE_STATE_DIR,
            "the guard record's folder is not an earlier one"
        );
        // The real data of an existing clone (D-C4-1) owns the place while it exists, even
        // beside the guard record.
        fs::create_dir_all(
            c.join(crate::state_root::EARLIER_PROJECT_DIR)
                .join("sessions"),
        )
        .unwrap();
        assert_eq!(dir(c), crate::state_root::EARLIER_PROJECT_DIR);
        assert_eq!(path(c), c.join(crate::state_root::EARLIER_PROJECT_DIR));
        // An empty `.moai` is nobody's.
        fs::create_dir(c.join(".moai")).unwrap();
        assert_eq!(
            dir(c),
            crate::state_root::EARLIER_PROJECT_DIR,
            "still the earlier data"
        );
        // A marker this generation owns moves the place to `.moai`.
        fs::write(
            c.join(".moai/moai-cli.json"),
            r#"{"schema_version":1,"generation":"moai-cli"}"#,
        )
        .unwrap();
        assert_eq!(dir(c), ".moai");
        assert_eq!(path(c), c.join(".moai"));
    }

    /// Production code asks [`dir`]/[`path`]; the earlier name lives only in src/lib.rs.
    #[test]
    fn clone_state_paths_are_resolved_per_clone() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![root.clone()];
        let mut found = Vec::new();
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
                if rel == "lib.rs" || rel == "clone_root.rs" {
                    continue;
                }
                if fs::read_to_string(&p)
                    .unwrap()
                    .lines()
                    .any(|l| !l.trim_start().starts_with("//") && l.contains("CLONE_STATE_DIR"))
                {
                    found.push(rel);
                }
            }
        }
        assert!(
            found.is_empty(),
            "ask crate::clone_root::{{dir, path}}: {found:?}"
        );
    }
}
