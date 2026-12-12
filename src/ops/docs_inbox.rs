//! `docs-inbox` (SPEC-20261128-docs-capture REQ-5, REQ-6): writes the user text of one SPEC into
//! the guide inbox, through a temporary file and a rename, never through a link.

use moai_cli::docs_capture::{self, UserDocs, INBOX_DIR};
use moai_cli::spec_doc::id_form;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Write a SPEC's Docs section to the guide inbox
///
/// Writes `docs/guide/_inbox/<SPEC id>.md`: a header (SPEC id, title, created date, sha-256 of the
/// text) and the text of the SPEC's `## Docs` section without the template guidance. Commit the
/// file with the change it describes. Running it again writes the same bytes. It refuses, and
/// writes nothing, for a SPEC without that text (also one that says `none:`) and when `docs`,
/// `docs/guide`, `docs/guide/_inbox` or the file is a link or not a regular entry.
#[derive(clap::Args)]
pub struct Args {
    /// The SPEC id.
    spec: String,
    /// The project folder.
    #[arg(long, default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "docs.inbox";

const UNWRITTEN: &str = "docs-inbox refused: the inbox file could not be written";

pub fn run(args: Args) -> Result<Value, String> {
    if id_form(&args.spec).is_none() {
        return Err("docs-inbox refused: not a SPEC id".into());
    }
    let (root, spec) = docs_capture::find(&args.project, &args.spec)?;
    let text = match &spec.docs {
        UserDocs::Text(text) => text,
        UserDocs::Missing => {
            return Err(format!(
                "docs-inbox refused: {} has no user text in `## Docs`",
                spec.id
            ))
        }
        UserDocs::NoChange(_) => {
            return Err(format!(
                "docs-inbox refused: {} says `none:` in `## Docs`; nothing goes to the inbox",
                spec.id
            ))
        }
    };
    let bytes =
        docs_capture::inbox_file(&spec, text).map_err(|e| format!("docs-inbox refused: {e}"))?;
    let changed = write(&root, &spec.id, bytes.as_bytes())?;
    let sha: String = Sha256::digest(bytes.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(json!({
        "spec": spec.id,
        "path": docs_capture::inbox_path(&spec.id),
        "file_sha256": sha,
        "changed": changed,
        "writes": changed,
    }))
}

/// Writes `bytes` as the inbox file of `id` below `root`; `false` when it already holds them.
/// Every folder on the way is a real folder (made when absent) and the file is a regular file.
fn write(root: &Path, id: &str, bytes: &[u8]) -> Result<bool, String> {
    let refused = |what: &str| {
        format!("docs-inbox refused: {what} is a link or not the expected kind; nothing is written")
    };
    for rel in ["docs", "docs/guide", INBOX_DIR] {
        let at = root.join(rel);
        match fs::symlink_metadata(&at) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(refused(rel)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&at).map_err(|_| UNWRITTEN)?
            }
            Err(_) => return Err(UNWRITTEN.into()),
        }
    }
    let dir = root.join(INBOX_DIR);
    let target = dir.join(format!("{id}.md"));
    match fs::symlink_metadata(&target) {
        Ok(m) if m.is_file() => {
            if fs::read(&target).is_ok_and(|old| old == bytes) {
                return Ok(false);
            }
        }
        Ok(_) => return Err(refused("the inbox file")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(UNWRITTEN.into()),
    }
    let temp = dir.join(format!(".{id}.{}.tmp", std::process::id()));
    replace(&temp, &target, bytes)?;
    Ok(true)
}

/// Writes `bytes` to `temp`, which must not exist yet, and renames it onto `target`. On a failure
/// only the file this call created is removed.
fn replace(temp: &Path, target: &Path, bytes: &[u8]) -> Result<(), String> {
    // `create_new` never opens an entry that is already there, so only our own file is removed.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temp)
        .map_err(|_| UNWRITTEN)?;
    let done = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(temp, target));
    if done.is_err() {
        let _ = fs::remove_file(temp);
        return Err(UNWRITTEN.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_write_of_the_same_bytes_changes_nothing() {
        let root = tempfile::TempDir::new().unwrap();
        assert!(write(root.path(), "SPEC-20261129-x", b"one\n").unwrap());
        assert!(!write(root.path(), "SPEC-20261129-x", b"one\n").unwrap());
        assert!(write(root.path(), "SPEC-20261129-x", b"two\n").unwrap());
        let at = root.path().join(INBOX_DIR);
        assert_eq!(fs::read(at.join("SPEC-20261129-x.md")).unwrap(), b"two\n");
        assert_eq!(fs::read_dir(at).unwrap().count(), 1);
    }

    #[test]
    fn a_folder_in_the_place_of_the_file_is_refused() {
        let root = tempfile::TempDir::new().unwrap();
        let target = root.path().join(INBOX_DIR).join("SPEC-20261129-x.md");
        fs::create_dir_all(&target).unwrap();
        let err = write(root.path(), "SPEC-20261129-x", b"one\n").unwrap_err();
        assert!(err.starts_with("docs-inbox refused:"), "{err}");
        // Refused before any write, not by the rename failing later.
        assert!(err.contains("not the expected kind"), "{err}");
        assert!(target.is_dir());
    }

    /// The removal path itself: a rename that fails takes only the file this call made.
    #[test]
    fn a_failed_rename_removes_only_the_temporary_file_it_made() {
        let root = tempfile::TempDir::new().unwrap();
        let target = root.path().join("item.md");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("kept"), "kept").unwrap();
        let temp = root.path().join(".item.tmp");
        assert!(replace(&temp, &target, b"new\n").is_err());
        assert!(!temp.exists(), "its own temporary file is removed");
        assert_eq!(fs::read(target.join("kept")).unwrap(), b"kept");
    }

    #[test]
    fn an_entry_already_at_the_temporary_name_is_left_alone() {
        let root = tempfile::TempDir::new().unwrap();
        let target = root.path().join("item.md");
        let temp = root.path().join(".item.tmp");
        fs::write(&temp, "someone else's").unwrap();
        assert!(replace(&temp, &target, b"new\n").is_err());
        assert_eq!(fs::read(&temp).unwrap(), b"someone else's");
        assert!(!target.exists());
    }
}
