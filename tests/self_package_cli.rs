//! The binary carries its own skills and agents (SPEC-20261207-upgrade-path-v3): a version
//! folder that holds only `bin/moai` gets `skills/moai` and `agents` from the binary on
//! `moai update`, a link or a stray entry at a target is refused, a binary outside the layout
//! is told the install command, and the flag the v3 updater adds on its re-run is dropped.
//! Every run uses a temporary HOME and a clean environment; nothing of the installed user
//! state is read or written.

#![cfg(unix)]

mod common;

use common::home::TempHome;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};

const INSTALL_COMMAND: &str = "curl -fsSL https://adk.mo.ai.kr/install.sh | sh";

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

/// `<state>/versions/<version>/bin/moai`, a copy of this build, with nothing beside it.
fn bare_version(home: &TempHome, version: &str) -> (PathBuf, PathBuf) {
    home.make_rust_generation();
    let folder = home.state_dir().join("versions").join(version);
    let bin = folder.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("moai");
    common::copy_executable(Path::new(common::MOAI_BIN), &exe);
    (folder, exe)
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

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "envelope JSON on stdout: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// The repository's package source: `skills/moai/**` and `agents/**`, as the release carries it.
fn source_files() -> Vec<(String, Vec<u8>)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for top in ["skills/moai", "agents"] {
        for (rel, bytes) in tree(&root.join(top)) {
            files.push((format!("{top}/{rel}"), bytes));
        }
    }
    files.sort();
    files
}

/// AC-1 (REQ-1): the files the binary carries are the files of the source tree, byte for byte,
/// and no file is missing or extra.
#[test]
fn embedded_package_digest_equals_source_tree() {
    let mut carried: Vec<(String, Vec<u8>)> = moai_cli::package_embed::files()
        .iter()
        .map(|(path, bytes)| (path.to_string(), bytes.to_vec()))
        .collect();
    carried.sort();
    let source = source_files();
    assert!(!source.is_empty(), "the source tree holds the package");
    let names = |files: &[(String, Vec<u8>)]| -> Vec<String> {
        files.iter().map(|(p, _)| p.clone()).collect()
    };
    assert_eq!(names(&carried), names(&source), "the same files");
    assert_eq!(carried, source, "the same bytes");
}

/// AC-2 (REQ-2): a version folder with only `bin/moai` gets the package on `moai update` and
/// the update goes on (a preview, exit 0); the unpacked skill folder has the digest of the
/// source skill folder.
#[test]
fn a_version_folder_without_package_unpacks_it_on_update() {
    let home = TempHome::new();
    let (folder, exe) = bare_version(&home, "4.2650.9");
    assert!(!folder.join("skills").exists() && !folder.join("agents").exists());
    let out = run(&home, &exe, &["update"]);
    let v = envelope(&out);
    assert!(out.status.success(), "{v}");
    assert_eq!(v["ok"], Value::Bool(true), "{v}");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let skills = folder.join("skills/moai");
    assert_eq!(
        moai_cli::package_digest(&skills).unwrap(),
        moai_cli::package_digest(&source.join("skills/moai")).unwrap(),
        "the unpacked skill package is the source package"
    );
    assert_eq!(tree(&folder.join("agents")), tree(&source.join("agents")));
    assert!(
        fs::read_dir(&folder).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with('.')),
        "no stage folder is left behind"
    );
}

/// AC-3 (REQ-3): a link at a target is refused, nothing is written through it, and the path is
/// named in the answer.
#[test]
fn a_linked_unpack_target_is_refused() {
    let home = TempHome::new();
    let (folder, exe) = bare_version(&home, "4.2650.9");
    let elsewhere = home.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, folder.join("agents")).unwrap();
    let out = run(&home, &exe, &["update"]);
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("agents"), "the path is named: {text}");
    assert!(
        fs::read_dir(&elsewhere).unwrap().next().is_none(),
        "nothing was written through the link"
    );
    assert!(!folder.join("skills").exists(), "nothing else was unpacked");
}

/// AC-4 (REQ-4): a binary outside `versions/<version>/bin/` with no package beside it exits
/// non-zero, says where the package is expected, prints the install command and writes nothing.
#[test]
fn a_binary_outside_the_layout_prints_the_install_command() {
    let home = TempHome::new();
    let bin = home.path().join("elsewhere/bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("moai");
    common::copy_executable(Path::new(common::MOAI_BIN), &exe);
    let out = run(&home, &exe, &["update"]);
    assert!(!out.status.success());
    let text = envelope(&out).to_string();
    assert!(text.contains("skills/moai"), "{text}");
    assert!(text.contains(INSTALL_COMMAND), "{text}");
    assert!(
        !home.path().join("elsewhere/skills").exists()
            && !home.path().join("elsewhere/agents").exists(),
        "nothing was unpacked outside the layout"
    );
}

/// The check the auto-update runs on a binary it wrote (REQ-6): `package-ensure` lays out the
/// package in a bare version folder and exits 0 with nothing printed; the same call from a
/// binary outside the layout exits 1 and says why on stderr.
#[test]
fn package_ensure_exits_zero_only_when_the_package_sits_beside_the_binary() {
    let home = TempHome::new();
    let (folder, exe) = bare_version(&home, "4.2650.9");
    let out = run(&home, &exe, &["package-ensure"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
    assert!(folder.join("skills/moai/SKILL.md").is_file());
    assert!(folder.join("agents/impl.md").is_file());
    let bin = home.path().join("elsewhere/bin");
    fs::create_dir_all(&bin).unwrap();
    let outside = bin.join("moai");
    common::copy_executable(Path::new(common::MOAI_BIN), &outside);
    let out = run(&home, &outside, &["package-ensure"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no skill package installed"));
}

/// AC-5 (REQ-5): the v3 updater starts the new binary as `moai --moai-reexeced update …`; the
/// flag is dropped and the rest runs as if it were not there. A flagged `update` outside the
/// layout now settles the binary (SPEC-20261207-v3-reexec-self-install), so the comparison runs
/// on `package-ensure`, which the flag leaves alone.
#[test]
fn moai_reexeced_leading_flag_is_accepted() {
    let home = TempHome::new();
    let bin = home.path().join("elsewhere/bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("moai");
    common::copy_executable(Path::new(common::MOAI_BIN), &exe);
    let plain = run(&home, &exe, &["package-ensure"]);
    let flagged = run(&home, &exe, &["--moai-reexeced", "package-ensure"]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&flagged.stdout),
        String::from_utf8_lossy(&flagged.stderr)
    );
    assert!(!text.contains("unexpected argument"), "{text}");
    assert_eq!(flagged.status.code(), plain.status.code(), "{text}");
    assert_eq!(flagged.stdout, plain.stdout, "the same answer");
    assert_eq!(flagged.stderr, plain.stderr, "the same message");
}
