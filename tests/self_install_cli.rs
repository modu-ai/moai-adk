//! A v4 binary that the v3 updater left outside a version folder settles itself into the state
//! folder (SPEC-20261207-v3-reexec-self-install). The v3 model is a temporary folder holding the
//! old path's `moai` (a copy of this build) and the `moai.backup.<unix>` files the v3 updater
//! writes beside it; the run is `moai --moai-reexeced update`, the line the v3 updater runs after
//! the replace. Every run uses a temporary HOME and a clean environment; nothing of the installed
//! user state is read or written, and no official v3 binary runs.

#![cfg(unix)]

mod common;

use common::home::TempHome;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Output,
};

const INSTALL_COMMAND: &str = "curl -fsSL https://adk.mo.ai.kr/install.sh | sh";
const V3_BYTES: &[u8] = b"v3 moai binary, kept as the backup\n";

/// Puts a folder's mode back when dropped, so a temporary HOME can always be removed.
struct Restore(PathBuf, u32);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

fn lock(dir: &Path) -> Restore {
    let mode = fs::metadata(dir).unwrap().permissions().mode() & 0o777;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).unwrap();
    Restore(dir.to_path_buf(), mode)
}

/// Every file under `dir` as (path relative to `dir`, bytes), sorted.
fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path.strip_prefix(root).unwrap().to_str().unwrap();
                out.push((rel.replace('\\', "/"), fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// The v3 model: `<home>/oldbin/moai` is this build, and two backups sit beside it as the v3
/// updater leaves them (`<path>.backup.<unix>`, a copy of the v3 binary). Returns the old
/// path's folder, the old path and the newest backup.
fn v3_model(home: &TempHome) -> (PathBuf, PathBuf, PathBuf) {
    let dir = home.path().join("oldbin");
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("moai");
    common::copy_executable(Path::new(common::MOAI_BIN), &exe);
    fs::write(dir.join("moai.backup.1796650000"), V3_BYTES).unwrap();
    let newest = dir.join("moai.backup.1796650100");
    fs::write(&newest, V3_BYTES).unwrap();
    (dir, exe, newest)
}

/// `moai <args>` from `exe` in the temporary HOME, with a clean environment.
fn run(home: &TempHome, exe: &Path, args: &[&str]) -> Output {
    home.command_for(exe, args)
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .current_dir(home.path())
        .output()
        .unwrap()
}

/// What the run printed, both streams.
fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// `moai --moai-reexeced <args>`, the line the v3 updater runs after the replace.
fn reexec(home: &TempHome, exe: &Path, args: &[&str]) -> Output {
    let mut all = vec!["--moai-reexeced"];
    all.extend_from_slice(args);
    run(home, exe, &all)
}

/// The version folder of this build under the state folder of `home`.
fn version_folder(home: &TempHome) -> PathBuf {
    moai_cli::home_root::path(home.path())
        .join("versions")
        .join(moai_cli::BUILD_VERSION)
}

fn bin_link(home: &TempHome) -> PathBuf {
    moai_cli::home_root::path(home.path())
        .join("path")
        .join("moai")
}

/// Names of the entries of `dir` that look like a stage or temporary file of a settle.
fn leftovers(dir: &Path) -> Vec<String> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    read.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect()
}

/// AC-1 (REQ-1): the flagged run from an old path makes the version folder with `bin/moai`
/// (this build's bytes), `skills/moai` and `agents` (the package the binary carries), and exits 0.
#[test]
fn a_reexeced_update_outside_the_layout_settles_into_the_state_folder() {
    let home = TempHome::new();
    let (_dir, exe, _backup) = v3_model(&home);
    let out = reexec(&home, &exe, &["update"]);
    assert!(out.status.success(), "{}", text(&out));
    let folder = version_folder(&home);
    assert_eq!(
        fs::read(folder.join("bin/moai")).unwrap(),
        fs::read(common::MOAI_BIN).unwrap(),
        "the version folder holds this build"
    );
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(
        moai_cli::package_digest(&folder.join("skills/moai")).unwrap(),
        moai_cli::package_digest(&source.join("skills/moai")).unwrap(),
        "the unpacked skill package is the source package"
    );
    assert_eq!(
        tree(&folder.join("agents")),
        tree(&source.join("agents")),
        "the unpacked agents are the source agents"
    );
    assert!(
        leftovers(&folder).is_empty(),
        "no stage folder is left in the version folder"
    );
}

/// AC-2 (REQ-2): a linked state folder, a linked `versions` folder and a state folder that
/// cannot be written each make the run write nothing, leave no stage file, print the install
/// command and exit non-zero; the old path and the backups stay as they were.
#[test]
fn a_linked_or_unwritable_state_folder_changes_nothing_and_prints_the_install_command() {
    // A linked state folder.
    let home = TempHome::new();
    let (dir, exe, _backup) = v3_model(&home);
    let elsewhere = home.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, moai_cli::home_root::path(home.path())).unwrap();
    let before = tree(&dir);
    let out = reexec(&home, &exe, &["update"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains(INSTALL_COMMAND), "{}", text(&out));
    assert!(
        fs::read_dir(&elsewhere).unwrap().next().is_none(),
        "nothing was written through the linked state folder"
    );
    assert_eq!(tree(&dir), before, "the old path's folder is unchanged");

    // A linked `versions` folder under a usable state folder.
    let home = TempHome::new();
    let (dir, exe, _backup) = v3_model(&home);
    home.make_rust_generation();
    let state = moai_cli::home_root::path(home.path());
    let elsewhere = home.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, state.join("versions")).unwrap();
    let before = tree(&dir);
    let out = reexec(&home, &exe, &["update"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains(INSTALL_COMMAND), "{}", text(&out));
    assert!(
        fs::read_dir(&elsewhere).unwrap().next().is_none(),
        "nothing was written through the linked versions folder"
    );
    assert_eq!(tree(&dir), before);

    // A state folder that cannot be written.
    let home = TempHome::new();
    let (dir, exe, _backup) = v3_model(&home);
    home.make_rust_generation();
    let state = moai_cli::home_root::path(home.path());
    let _restore = lock(&state);
    let before = tree(&dir);
    let out = reexec(&home, &exe, &["update"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains(INSTALL_COMMAND), "{}", text(&out));
    assert!(!state.join("versions").exists(), "no folder was made");
    assert!(!state.join("path").exists(), "no link folder was made");
    assert!(leftovers(&state).is_empty(), "no stage file was left");
    assert_eq!(tree(&dir), before);
}

/// AC-3 (REQ-3): a version folder of this build that already holds another `bin/moai` is
/// refused: nothing is written, the path is named, the other binary is untouched and no link
/// is made.
#[test]
fn a_version_folder_with_a_different_binary_is_refused() {
    let home = TempHome::new();
    let (_dir, exe, _backup) = v3_model(&home);
    home.make_rust_generation();
    let existing = version_folder(&home).join("bin/moai");
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, b"another build\n").unwrap();
    let out = reexec(&home, &exe, &["update"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains(existing.to_str().unwrap()),
        "the path is named: {}",
        text(&out)
    );
    assert_eq!(fs::read(&existing).unwrap(), b"another build\n");
    assert!(!version_folder(&home).join("skills").exists());
    assert!(fs::symlink_metadata(bin_link(&home)).is_err(), "no link");
}

/// AC-4 (REQ-4): the bin link has the shape `../versions/<version>/bin/moai`, and the next
/// `moai update` from the installed binary exits 0.
#[test]
fn the_bin_link_is_made_and_the_next_update_exits_zero() {
    let home = TempHome::new();
    let (_dir, exe, _backup) = v3_model(&home);
    let out = reexec(&home, &exe, &["update"]);
    assert!(out.status.success(), "{}", text(&out));
    let link = bin_link(&home);
    assert!(fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(
        fs::read_link(&link).unwrap(),
        Path::new(&format!("../versions/{}/bin/moai", moai_cli::BUILD_VERSION))
    );
    let next = run(&home, &link, &["update"]);
    assert!(next.status.success(), "{}", text(&next));
}

/// AC-5 (REQ-5): the old path becomes a link to `<state>/path/moai`, and running it runs the
/// installed binary.
#[test]
fn the_old_path_becomes_a_link_to_the_installed_binary() {
    let home = TempHome::new();
    let (_dir, exe, _backup) = v3_model(&home);
    let out = reexec(&home, &exe, &["update"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        fs::symlink_metadata(&exe).unwrap().file_type().is_symlink(),
        "the old path is a link now"
    );
    assert_eq!(fs::read_link(&exe).unwrap(), bin_link(&home));
    assert_eq!(
        fs::canonicalize(&exe).unwrap(),
        fs::canonicalize(version_folder(&home).join("bin/moai")).unwrap()
    );
    let version = run(&home, &exe, &["--version"]);
    assert!(version.status.success());
    assert!(
        String::from_utf8_lossy(&version.stdout).contains(moai_cli::VERSION_SIGNATURE),
        "{}",
        text(&version)
    );
}

/// AC-6 (REQ-6): an old path that cannot be replaced keeps the v4 binary, the install is
/// complete (folder, package, link) and the output says why and how to link by hand.
#[test]
fn a_failed_old_path_link_keeps_the_v4_binary_and_says_why() {
    let home = TempHome::new();
    let (dir, exe, _backup) = v3_model(&home);
    let _restore = lock(&dir);
    let out = reexec(&home, &exe, &["update"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        fs::symlink_metadata(&exe).unwrap().file_type().is_file(),
        "the old path is still the v4 file"
    );
    assert_eq!(
        fs::read(&exe).unwrap(),
        fs::read(common::MOAI_BIN).unwrap(),
        "and its bytes are the v4 bytes"
    );
    let folder = version_folder(&home);
    assert!(folder.join("bin/moai").is_file());
    assert!(folder.join("skills/moai/SKILL.md").is_file());
    assert!(folder.join("agents").is_dir());
    assert!(fs::symlink_metadata(bin_link(&home))
        .unwrap()
        .file_type()
        .is_symlink());
    let said = text(&out);
    assert!(
        said.contains(exe.to_str().unwrap()) && said.contains("ln -s"),
        "the old path and the command that links it by hand are named: {said}"
    );
}

/// AC-7 (REQ-7): the v3 backups stay byte for byte, and the output names the newest one and the
/// command that puts it back.
#[test]
fn the_v3_backup_stays_and_its_restore_command_is_printed() {
    let home = TempHome::new();
    let (dir, exe, newest) = v3_model(&home);
    let out = reexec(&home, &exe, &["update"]);
    assert!(out.status.success(), "{}", text(&out));
    for name in ["moai.backup.1796650000", "moai.backup.1796650100"] {
        assert_eq!(fs::read(dir.join(name)).unwrap(), V3_BYTES, "{name} stays");
    }
    let said = text(&out);
    let restore = format!(
        "rm {old} && cp {backup} {old}",
        old = exe.display(),
        backup = newest.display()
    );
    assert!(
        said.contains(&restore),
        "the restore command is printed: {said}"
    );
    assert!(
        !said.contains("moai.backup.1796650000"),
        "only the newest backup is named: {said}"
    );
}

/// AC-8 (REQ-8): the run continues as the installed binary with the arguments as given: the
/// answer names the installed version folder, and a run that ends non-zero ends the same way
/// as the installed binary does on its own.
#[test]
fn the_run_continues_as_the_installed_binary() {
    let home = TempHome::new();
    let (_dir, exe, _backup) = v3_model(&home);
    let out = reexec(&home, &exe, &["update"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains(version_folder(&home).to_str().unwrap()),
        "the update read the package beside the installed binary: {}",
        text(&out)
    );
    // The same arguments again, now from the installed binary and from the model: the exit
    // status is the continued run's own.
    let args = ["update", "--confirm-home", "no-such-token"];
    let direct = run(&home, &bin_link(&home), &args);
    let home2 = TempHome::new();
    let (_dir2, exe2, _backup2) = v3_model(&home2);
    let continued = reexec(&home2, &exe2, &args);
    assert_eq!(
        continued.status.code(),
        direct.status.code(),
        "{}",
        text(&continued)
    );
}

/// AC-9 (REQ-9): without the leading flag the run prints the install command and writes
/// nothing: no state folder, no version folder, the old path and the backups as they were.
#[test]
fn without_the_flag_only_the_install_command_is_printed() {
    let home = TempHome::new();
    let (dir, exe, _backup) = v3_model(&home);
    let before = tree(&dir);
    let out = run(&home, &exe, &["update"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains(INSTALL_COMMAND), "{}", text(&out));
    assert!(
        !moai_cli::home_root::path(home.path())
            .join("versions")
            .exists(),
        "no version folder was made"
    );
    assert_eq!(tree(&dir), before, "the old path's folder is unchanged");
    assert!(
        fs::symlink_metadata(&exe).unwrap().file_type().is_file(),
        "the old path is still a file"
    );
}

/// AC-10 (REQ-10): a link switch that fails leaves the previous link as it was, removes the
/// version folder this run made, leaves no stage file, prints the install command and exits
/// non-zero.
#[test]
fn a_failed_link_switch_leaves_the_previous_link_and_removes_only_its_own_folder() {
    let home = TempHome::new();
    let (dir, exe, _backup) = v3_model(&home);
    home.make_rust_generation();
    let state = moai_cli::home_root::path(home.path());
    let other = state.join("versions/4.0.1/bin");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("moai"), b"an earlier build\n").unwrap();
    let path_dir = state.join("path");
    fs::create_dir_all(&path_dir).unwrap();
    std::os::unix::fs::symlink("../versions/4.0.1/bin/moai", path_dir.join("moai")).unwrap();
    let _restore = lock(&path_dir);
    let before = tree(&dir);
    let out = reexec(&home, &exe, &["update"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains(INSTALL_COMMAND), "{}", text(&out));
    assert_eq!(
        fs::read_link(path_dir.join("moai")).unwrap(),
        Path::new("../versions/4.0.1/bin/moai"),
        "the previous link is as it was"
    );
    assert!(
        !version_folder(&home).exists(),
        "the folder this run made is removed"
    );
    assert!(other.join("moai").is_file(), "the earlier version stays");
    assert!(leftovers(&path_dir).is_empty() && leftovers(&state.join("versions")).is_empty());
    assert_eq!(tree(&dir), before, "the old path's folder is unchanged");
}

/// REQ-2 on a HOME of the Go generation: the settle writes nothing there, because the HOME
/// write check refuses a state folder that still holds Go files. The answer carries the check's
/// own clean-up guidance (`moai update --confirm-home <token>`) and the install command, since a
/// binary outside a version folder cannot show that clean-up step itself.
#[test]
fn a_go_generation_home_gets_the_clean_up_guidance_and_nothing_is_written() {
    let home = TempHome::new();
    let (_dir, exe, _backup) = v3_model(&home);
    home.make_go_generation();
    let before = home.snapshot();
    let out = reexec(&home, &exe, &["update"]);
    assert!(!out.status.success(), "{}", text(&out));
    let said = text(&out);
    assert!(
        said.contains("--confirm-home"),
        "the clean-up step is named: {said}"
    );
    assert!(said.contains(INSTALL_COMMAND), "{said}");
    assert_eq!(home.snapshot(), before, "nothing in the HOME changed");
}

/// The same flagged run settles once the Go state is cleared. The clean-up step itself is not run
/// here (it needs a binary in a version folder); the fixture is the HOME it leaves behind: the Go
/// session registry gone and the marker of this generation in place.
#[test]
fn after_the_clean_up_the_same_run_settles() {
    let home = TempHome::new();
    let (_dir, exe, _backup) = v3_model(&home);
    home.make_go_generation();
    let first = reexec(&home, &exe, &["update"]);
    assert!(!first.status.success(), "{}", text(&first));
    let state = moai_cli::home_root::path(home.path());
    fs::remove_file(state.join("state/active-sessions.json")).unwrap();
    fs::remove_dir(state.join("state")).unwrap();
    home.make_rust_generation();
    let second = reexec(&home, &exe, &["update"]);
    assert!(second.status.success(), "{}", text(&second));
    assert!(version_folder(&home).join("bin/moai").is_file());
    assert!(fs::symlink_metadata(bin_link(&home))
        .unwrap()
        .file_type()
        .is_symlink());
}
