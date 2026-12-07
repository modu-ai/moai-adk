//! SPEC-20261202-receipt-save-path-guard: `apply-recover` refuses a recorded path that leads
//! into a receipt store or into earlier-generation state however the path is spelled. The
//! receipts are written by hand into temporary projects, and the command runs with a temporary
//! HOME.

mod common;

use common::home::TempHome;
use moai_cli::state_root::{EARLIER_PROJECT_DIR, LEGACY_MARKER, MOAI_DIR};
use serde_json::{json, Value};
use std::{fs, path::Path};
use tempfile::TempDir;

/// The bytes of every file a receipt names, before the recovery runs.
const CURRENT: &[u8] = b"current\n";
/// The bytes a recovery would put back.
const EARLIER: &[u8] = b"earlier\n";
/// An ordinary file listed first in every refused receipt: a refusal leaves it alone too.
const BYSTANDER: &str = "notes.txt";
/// A profile the store lookup can read (a switched layout is found through the profile's id).
const FULL_PROFILE: &[u8] = br#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture",
    "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"]}
"#;

/// Makes one temporary project.
type Project = fn() -> TempDir;
/// A case: the project, its state folder, the file the spelling leads to, the spelling.
type SpellingCase = (Project, &'static str, String, String);
/// A case: the project, its state folder, the paths a receipt names.
type PathsCase = (Project, &'static str, Vec<String>);

fn write(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// A project whose state lives in the earlier folder: the new folder name is the earlier
/// generation's state there.
fn earlier_project() -> TempDir {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        &format!("{EARLIER_PROJECT_DIR}/project.yaml"),
        b"{\"schema_version\":2,\"project_id\":\"demo\"}\n",
    );
    root
}

/// A project whose state lives in the new folder.
fn current_project() -> TempDir {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        &format!("{MOAI_DIR}/{LEGACY_MARKER}"),
        br#"{"schema_version":1,"generation":"moai-cli"}"#,
    );
    root
}

/// A project that holds a profile in both folders: its own `project.yaml` in the new folder is
/// recoverable.
fn mixed_project() -> TempDir {
    let root = earlier_project();
    write(
        root.path(),
        &format!("{MOAI_DIR}/project.yaml"),
        b"{\"schema_version\":2,\"project_id\":\"demo\"}\n",
    );
    root
}

/// Writes the receipt `id` into the store of `state`. Each path of `replaced` was replaced by the
/// request: its current content is [`CURRENT`] and the stored backup is [`EARLIER`]. A path whose
/// parent the disk does not have stays unwritten.
fn receipt(root: &Path, state: &str, id: &str, replaced: &[&str]) {
    receipt_in(&root.join(state).join("receipts"), id, replaced);
}

/// [`receipt`] into the store folder `store`.
fn receipt_in(store: &Path, id: &str, replaced: &[&str]) {
    let backups = store.join(format!("{id}.before"));
    fs::create_dir_all(&backups).unwrap();
    let entries: Vec<Value> = replaced
        .iter()
        .map(|path| {
            let backup = backups.join(path);
            fs::create_dir_all(backup.parent().unwrap()).unwrap();
            fs::write(backup, EARLIER).unwrap();
            json!({"path": path, "decision": "merge",
                "before_sha256": moai_cli::digest(EARLIER),
                "after_sha256": moai_cli::digest(CURRENT),
                "published": true, "error": null})
        })
        .collect();
    let receipt = json!({"schema_version": 1, "request_id": id, "operation": "agents.apply",
        "clone_id": null, "workspace_id": null, "entries": entries, "status": "complete"});
    fs::write(
        store.join(format!("{id}.json")),
        serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
}

fn recover(root: &Path, id: &str) -> (bool, Value) {
    let home = TempHome::new();
    let out = home
        .command(&[
            "apply-recover",
            root.to_str().unwrap(),
            "--receipt",
            id,
            "--permission-reference",
            "fixture-approved",
        ])
        .output()
        .unwrap();
    (
        out.status.success(),
        serde_json::from_slice(&out.stdout).unwrap(),
    )
}

/// The recovery of a receipt that names `spelled` is refused, and neither the file it leads to
/// (`file`) nor the ordinary file listed before it changes.
fn assert_refused(root: &Path, state: &str, spelled: &str, file: &str) {
    write(root, file, CURRENT);
    write(root, BYSTANDER, CURRENT);
    receipt(root, state, "manual-1", &[BYSTANDER, spelled]);
    let (ok, v) = recover(root, "manual-1");
    assert!(!ok, "{spelled}: {v}");
    let message = v["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("receipt names a "), "{spelled}: {v}");
    assert_eq!(fs::read(root.join(file)).unwrap(), CURRENT, "{spelled}");
    assert_eq!(
        fs::read(root.join(BYSTANDER)).unwrap(),
        CURRENT,
        "{spelled}"
    );
}

/// The recovery of a receipt that names `spelled` is refused although the project does not have
/// the blocked folder `absent` yet, so only the names can tell where the path leads. The ordinary
/// file listed before it stays and the folder is not made.
fn assert_refused_before_the_folder_exists(root: &Path, state: &str, spelled: &str, absent: &str) {
    write(root, BYSTANDER, CURRENT);
    receipt(root, state, "manual-1", &[BYSTANDER, spelled]);
    assert!(!root.join(absent).exists(), "{absent}");
    let (ok, v) = recover(root, "manual-1");
    assert!(!ok, "{spelled}: {v}");
    let message = v["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("receipt names a "), "{spelled}: {v}");
    assert_eq!(
        fs::read(root.join(BYSTANDER)).unwrap(),
        CURRENT,
        "{spelled}"
    );
    assert!(!root.join(absent).exists(), "{absent}");
}

#[test]
fn a_path_with_dot_or_empty_parts_into_a_blocked_folder_is_refused() {
    let (old, new) = (EARLIER_PROJECT_DIR, MOAI_DIR);
    let cases: [SpellingCase; 6] = [
        (
            earlier_project,
            old,
            format!("{old}/receipts/kept.json"),
            format!("./{old}/receipts/kept.json"),
        ),
        (
            earlier_project,
            old,
            format!("{old}/receipts/kept.json"),
            format!("{old}//receipts/kept.json"),
        ),
        (
            earlier_project,
            old,
            format!("{new}/state/kept.json"),
            format!("./{new}/state/kept.json"),
        ),
        (
            current_project,
            new,
            format!("{new}/receipts/kept.json"),
            format!("{new}/./receipts/kept.json"),
        ),
        (
            current_project,
            new,
            format!("{new}/receipts/kept.json"),
            format!("././{new}//receipts/kept.json"),
        ),
        (
            current_project,
            new,
            format!("{old}/receipts/kept.json"),
            format!("{old}/.//receipts/kept.json"),
        ),
    ];
    for (project, state, file, spelled) in cases {
        let root = project();
        assert_refused(root.path(), state, &spelled, &file);
    }
    let root = earlier_project();
    let spelled = format!(".//{new}/./state/gone.json");
    assert_refused_before_the_folder_exists(root.path(), old, &spelled, new);
}

#[test]
fn a_path_in_another_letter_case_into_a_blocked_folder_is_refused() {
    let (old, new) = (EARLIER_PROJECT_DIR, MOAI_DIR);
    let (old_up, new_up) = (old.to_uppercase(), new.to_uppercase());
    let cases: [SpellingCase; 6] = [
        (
            earlier_project,
            old,
            format!("{old}/receipts/kept.json"),
            format!("{old_up}/receipts/kept.json"),
        ),
        (
            earlier_project,
            old,
            format!("{old}/receipts/kept.json"),
            format!("{old}/Receipts/kept.json"),
        ),
        (
            earlier_project,
            old,
            format!("{new}/state/kept.json"),
            format!("{new_up}/state/kept.json"),
        ),
        (
            current_project,
            new,
            format!("{new}/receipts/kept.json"),
            format!("{new_up}/RECEIPTS/kept.json"),
        ),
        (
            current_project,
            new,
            format!("{old}/receipts/kept.json"),
            format!("./{old_up}//receipts/kept.json"),
        ),
        // The one allowed file of a mixed layout is allowed by its exact name only.
        (
            mixed_project,
            old,
            format!("{new}/project.yaml"),
            format!("{new_up}/project.yaml"),
        ),
    ];
    for (project, state, file, spelled) in cases {
        let root = project();
        assert_refused(root.path(), state, &spelled, &file);
    }
    // A blocked folder the project does not have yet is refused in any letter case too.
    let root = earlier_project();
    let spelled = format!("{new_up}/state/gone.json");
    assert_refused_before_the_folder_exists(root.path(), old, &spelled, new);
    let root = current_project();
    let spelled = format!("{old_up}/receipts/gone.json");
    assert_refused_before_the_folder_exists(root.path(), new, &spelled, old);
}

#[test]
fn a_spelling_the_disk_folds_onto_a_blocked_folder_is_refused() {
    // U+017F, the long s: a disk that folds names by the full Unicode rules reads it as `s`.
    let folded = "receipt\u{17f}";
    for (project, state) in [
        (earlier_project as fn() -> TempDir, EARLIER_PROJECT_DIR),
        (current_project, MOAI_DIR),
    ] {
        let root = project();
        let file = format!("{state}/receipts/kept.json");
        write(root.path(), &file, CURRENT);
        let spelled = format!("{state}/{folded}/kept.json");
        // On a disk that keeps the two names apart the spelling leads nowhere near the store.
        if fs::read(root.path().join(&spelled)).is_err() {
            eprintln!("not_run: this disk does not fold {spelled} onto {file}");
            continue;
        }
        assert_refused(root.path(), state, &spelled, &file);
    }
}

/// Writes the receipt `id` of a request that created each path of `created`: a recovery removes
/// the file again while its bytes are still [`CURRENT`].
fn created_receipt(root: &Path, state: &str, id: &str, created: &[&str]) {
    let entries: Vec<Value> = created
        .iter()
        .map(|path| {
            json!({"path": path, "decision": "create", "before_sha256": null,
                "after_sha256": moai_cli::digest(CURRENT), "published": true, "error": null})
        })
        .collect();
    let receipt = json!({"schema_version": 1, "request_id": id, "operation": "agents.apply",
        "clone_id": null, "workspace_id": null, "entries": entries, "status": "complete"});
    let store = root.join(state).join("receipts");
    fs::create_dir_all(&store).unwrap();
    fs::write(
        store.join(format!("{id}.json")),
        serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
}

#[test]
fn a_created_file_named_through_another_spelling_is_not_removed() {
    // The recovery of a created file deletes it: through another spelling that would delete a
    // saved receipt.
    let old = EARLIER_PROJECT_DIR;
    let saved = format!("{old}/receipts/kept.json");
    let root = earlier_project();
    write(root.path(), &saved, CURRENT);
    write(root.path(), BYSTANDER, CURRENT);
    // The same request created an ordinary file too: a receipt that is refused removes neither.
    created_receipt(
        root.path(),
        old,
        "manual-3",
        &[BYSTANDER, &format!("./{old}//receipts/kept.json")],
    );
    let (ok, v) = recover(root.path(), "manual-3");
    assert!(!ok, "{v}");
    let message = v["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("receipt names a "), "{v}");
    assert_eq!(fs::read(root.path().join(&saved)).unwrap(), CURRENT);
    assert_eq!(fs::read(root.path().join(BYSTANDER)).unwrap(), CURRENT);
    // Control: without the spelling the same receipt removes the ordinary file it created.
    let root = earlier_project();
    write(root.path(), BYSTANDER, CURRENT);
    created_receipt(root.path(), old, "manual-4", &[BYSTANDER]);
    let (ok, v) = recover(root.path(), "manual-4");
    assert!(ok, "{v}");
    assert_eq!(v["result"]["reverted"], json!([BYSTANDER]));
    assert!(!root.path().join(BYSTANDER).exists());
}

/// The recovery of `id` with `home` as the HOME of the command.
fn recover_with_home(root: &Path, home: &Path, id: &str) -> (bool, Value) {
    let out = TempHome::new()
        .command(&[
            "apply-recover",
            root.to_str().unwrap(),
            "--receipt",
            id,
            "--permission-reference",
            "fixture-approved",
        ])
        .env("HOME", home)
        .env("USERPROFILE", home)
        .output()
        .unwrap();
    (
        out.status.success(),
        serde_json::from_slice(&out.stdout).unwrap(),
    )
}

/// SPEC-20261202-receipt-save-path-guard revision 2 (REQ-6, AC-6): a project whose receipts are
/// switched into HOME, with HOME inside the project, so a published path can lead into the store
/// in HOME. The store is `h/<state>/projects/demo/receipts` of the project, and the HOME of the
/// command is `h`.
#[test]
fn a_path_into_the_switched_receipt_store_is_refused() {
    let state = MOAI_DIR;
    let saved = format!("h/{state}/projects/demo/receipts/kept.json");
    let spellings = [
        saved.clone(),
        saved.to_uppercase(),
        format!("./h//{state}/projects//demo/./receipts/kept.json"),
    ];
    for spelled in &spellings {
        let root = current_project();
        write(root.path(), &format!("{state}/project.yaml"), FULL_PROFILE);
        let home = root.path().join("h");
        write(
            &home,
            &format!("{state}/projects/demo/layout.json"),
            b"{\"switched\":true}\n",
        );
        write(root.path(), &saved, CURRENT);
        write(root.path(), BYSTANDER, CURRENT);
        let store = home.join(format!("{state}/projects/demo/receipts"));
        receipt_in(&store, "manual-1", &[BYSTANDER, spelled]);
        let (ok, v) = recover_with_home(root.path(), &home, "manual-1");
        assert!(!ok, "{spelled}: {v}");
        let message = v["error"]["message"].as_str().unwrap_or_default();
        assert!(
            message.contains("receipt names a receipt store path"),
            "{spelled}: {v}"
        );
        assert_eq!(fs::read(root.path().join(&saved)).unwrap(), CURRENT);
        assert_eq!(fs::read(root.path().join(BYSTANDER)).unwrap(), CURRENT);
    }
    // Control: the same project with its store on the project side has no switched store, so the
    // same path is no store path (it is a HOME file, which the recovery asks about instead).
    let root = current_project();
    write(root.path(), &format!("{state}/project.yaml"), FULL_PROFILE);
    let home = root.path().join("h");
    fs::create_dir_all(&home).unwrap();
    write(root.path(), &saved, CURRENT);
    receipt(root.path(), state, "manual-1", &[&saved]);
    let (ok, v) = recover_with_home(root.path(), &home, "manual-1");
    let message = v["error"]["message"].as_str().unwrap_or_default();
    assert!(!ok, "{v}");
    assert!(!message.contains("receipt names a "), "{v}");
    assert_eq!(fs::read(root.path().join(&saved)).unwrap(), CURRENT);
}

/// REQ-6 by name: HOME is a link inside the project, so the disk comparison stops at the link
/// part and only the names can tell that the path leads into the switched store. The receipt is
/// still refused with the store message, not left to the link refusal after it.
#[cfg(unix)]
#[test]
fn a_path_into_the_switched_receipt_store_through_a_linked_home_is_refused_by_name() {
    let state = MOAI_DIR;
    let root = current_project();
    let top = fs::canonicalize(root.path()).unwrap();
    write(&top, &format!("{state}/project.yaml"), FULL_PROFILE);
    let real = top.join("real-h");
    write(
        &real,
        &format!("{state}/projects/demo/layout.json"),
        b"{\"switched\":true}\n",
    );
    std::os::unix::fs::symlink(&real, top.join("h")).unwrap();
    let saved = format!("h/{state}/projects/demo/receipts/kept.json");
    write(&top, &saved, CURRENT);
    write(&top, BYSTANDER, CURRENT);
    receipt_in(
        &real.join(format!("{state}/projects/demo/receipts")),
        "manual-1",
        &[BYSTANDER, &saved],
    );
    let (ok, v) = recover_with_home(&top, &top.join("h"), "manual-1");
    assert!(!ok, "{v}");
    let message = v["error"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("receipt names a receipt store path"),
        "{v}"
    );
    assert_eq!(fs::read(top.join(&saved)).unwrap(), CURRENT);
    assert_eq!(fs::read(top.join(BYSTANDER)).unwrap(), CURRENT);
}

#[test]
fn every_other_path_is_still_reverted() {
    let (old, new) = (EARLIER_PROJECT_DIR, MOAI_DIR);
    let cases: [PathsCase; 3] = [
        (
            earlier_project,
            old,
            vec![
                BYSTANDER.to_string(),
                "./src/kept.txt".to_string(),
                format!("{old}/manifests/generation.json"),
                // A folder whose name only starts like a blocked one is another folder.
                format!("{old}/receipts-notes/kept.txt"),
                format!("{new}-notes/kept.txt"),
            ],
        ),
        (
            current_project,
            new,
            vec![
                format!("{new}/manifests/generation.json"),
                "docs//kept.txt".to_string(),
            ],
        ),
        (mixed_project, old, vec![format!("./{new}/project.yaml")]),
    ];
    for (project, state, paths) in cases {
        let root = project();
        let named: Vec<&str> = paths.iter().map(String::as_str).collect();
        for path in &named {
            write(root.path(), path, CURRENT);
        }
        receipt(root.path(), state, "manual-2", &named);
        let (ok, v) = recover(root.path(), "manual-2");
        assert!(ok, "{paths:?}: {v}");
        assert_eq!(v["result"]["reverted"], json!(paths), "{v}");
        for path in &named {
            assert_eq!(fs::read(root.path().join(path)).unwrap(), EARLIER, "{path}");
        }
    }
}
