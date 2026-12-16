//! #2699: `cargo test` points the macOS git shim at the Command Line Tools, so a git call made
//! under a fresh temporary HOME no longer starts `xcodebuild -license check` each time
//! (measured in the Issue: tests/worktree_cli.rs 27 → 0 xcodebuild processes, 7.1 s → 3.3 s).
mod common;
// The env-printing test below is unix-only; its child and clean-env helper with it.
#[cfg(unix)]
use common::CleanEnv;
#[cfg(unix)]
use std::process::Command;
use std::{fs, path::Path};

const CLT: &str = "/Library/Developer/CommandLineTools";

/// AUDIT #2704 B1: a child started with a cleared environment still gets the developer folder,
/// so moai-cli's git calls in `env_clear` tests skip the license check too.
// The env-printing child is `/usr/bin/env`, a unix program; what `clean_env` passes a
// Windows child is pinned when a Windows run can measure it (C-897 READY note).
#[cfg(unix)]
#[test]
fn a_cleared_child_environment_keeps_the_developer_dir() {
    let out = Command::new("/usr/bin/env")
        .clean_env()
        .env("PATH", common::git::path_env())
        .output()
        .expect("/usr/bin/env");
    let child = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = child.lines().collect();
    assert!(lines.contains(&"PATH=/usr/bin:/bin"), "{child}");
    // `clean_env` also sets the process table switch (SPEC-20261122-test-process-table-default),
    // the landing gate switch (SPEC-20261213-land-single-gate) and the work-in-progress
    // capacity switch (SPEC-20261215-capacity-wip-limit).
    let switch = format!(
        "{}={}",
        common::NO_PROCESS_TABLE.0,
        common::NO_PROCESS_TABLE.1
    );
    assert!(lines.contains(&switch.as_str()), "{child}");
    let gate = format!("{}={}", common::NO_LAND_GATE.0, common::NO_LAND_GATE.1);
    assert!(lines.contains(&gate.as_str()), "{child}");
    let capacity = format!(
        "{}={}",
        common::NO_WIP_CAPACITY.0,
        common::NO_WIP_CAPACITY.1
    );
    assert!(lines.contains(&capacity.as_str()), "{child}");
    match std::env::var("DEVELOPER_DIR") {
        Ok(dir) if Path::new(&dir).is_dir() => {
            assert!(
                lines.contains(&format!("DEVELOPER_DIR={dir}").as_str()),
                "{child}"
            );
            assert_eq!(lines.len(), 5, "nothing else survives the clear: {child}");
        }
        _ => assert!(!child.contains("DEVELOPER_DIR="), "{child}"),
    }
}

/// The `.rs` files under `dir` that contain `needle`, as paths relative to `dir`: the files
/// directly in it and the modules of an area crate (`<area>/<name>.rs`, SPEC-20261123-test-area-
/// crates). `common/` holds the helper itself and `fixtures/` holds data, so neither is read.
/// `mutate_runner/` is the port of the mutation runner, whose children get exactly the
/// environment map the caller passes (the ported tests assert it, DEVELOPER_DIR included), so it
/// builds that environment itself and is not read either.
fn files_clearing_the_environment(dir: &Path, needle: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let rel = path
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if path.is_dir() {
                if rel != "common" && rel != "fixtures" && rel != "mutate_runner" {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs")
                && fs::read_to_string(&path).unwrap().contains(needle)
            {
                found.push(rel);
            }
        }
    }
    found.sort();
    found
}

/// A file inside an area folder is read too; the helper folder, the data folder and the mutation
/// runner crate are not.
#[test]
fn the_environment_scan_reads_area_folders_and_skips_helper_and_data() {
    let needle = format!(".env_{}()", "clear");
    let dir = tempfile::TempDir::new().unwrap();
    for rel in [
        "top.rs",
        "repo/git_a.rs",
        "common/mod.rs",
        "fixtures/x/y.rs",
        "mutate_runner/runner.rs",
    ] {
        let path = dir.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("fn f() {{ c{needle}; }}\n")).unwrap();
    }
    // The scanner reports paths in the platform's shape; compare with `/` everywhere.
    assert_eq!(
        files_clearing_the_environment(dir.path(), &needle)
            .iter()
            .map(|p| p.replace('\\', "/"))
            .collect::<Vec<_>>(),
        ["repo/git_a.rs", "top.rs"]
    );
}

/// AUDIT #2704 B1: no test clears a child's environment directly; `.clean_env()` is the one
/// place that does and passes the developer folder on.
#[test]
fn tests_clear_child_environments_only_through_clean_env() {
    let needle = format!(".env_{}()", "clear");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let found = files_clearing_the_environment(&dir, &needle);
    let helper = fs::read_to_string(dir.join("common/mod.rs")).unwrap();
    assert_eq!(
        helper.matches(&needle).count(),
        1,
        "tests/common/mod.rs clears once"
    );
    assert!(
        found.is_empty(),
        "use .clean_env() from tests/common instead: {found:?}"
    );
}

/// The repository's cargo config sets the variable for every test process, without `force`.
#[test]
fn cargo_config_points_the_git_shim_at_the_command_line_tools() {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(".cargo/config.toml"))
        .expect(".cargo/config.toml");
    let env_table = text.split("[env]").nth(1).expect("an [env] table");
    let line = env_table
        .lines()
        .find(|l| l.trim_start().starts_with("DEVELOPER_DIR"))
        .expect("DEVELOPER_DIR in [env]");
    assert_eq!(line.trim(), format!("DEVELOPER_DIR = \"{CLT}\""));
}

/// On macOS the value reaches the test process itself (cargo `[env]`), unless the caller set
/// its own DEVELOPER_DIR before running cargo.
#[cfg(target_os = "macos")]
#[test]
fn the_test_process_carries_the_developer_dir() {
    let got = std::env::var("DEVELOPER_DIR").expect("DEVELOPER_DIR reaches the test process");
    assert!(!got.is_empty());
    if got == CLT {
        assert!(
            Path::new(CLT).join("usr/bin/git").exists(),
            "{CLT} has no usr/bin/git: set DEVELOPER_DIR to an installed developer folder"
        );
    }
}
