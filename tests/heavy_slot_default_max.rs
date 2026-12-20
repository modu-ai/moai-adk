//! C-790: one default heavy-slot count. `heavy_slot::DEFAULT_MAX` is the count of a slot folder
//! without a `limits.json`; every command that takes `--max` says that same number in its help
//! (`check affected`, `audit-prep`, `heavy-slot-acquire`), none of them has a default of its own
//! that a flag could never reach, and `heavy-slot-status` of an empty folder reports it as the
//! machine count. Every case uses its own temporary slot folder and HOME.
#![cfg(unix)]
mod common;

use std::process::Command;

const EXE: &str = crate::common::MOAI_BIN;

fn help_of(args: &[&str]) -> String {
    let o = Command::new(EXE).args(args).arg("--help").output().unwrap();
    assert!(o.status.success(), "{o:?}");
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// The text of the `--max <...>` entry of a help screen: its line and the indented lines after it
/// up to the next blank line.
fn max_entry(help: &str) -> String {
    let mut lines = help
        .lines()
        .skip_while(|l| l.split_whitespace().next() != Some("--max"));
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("no --max entry in {help}"));
    let mut text = first.to_string();
    for l in lines.take_while(|l| !l.trim().is_empty()) {
        text.push(' ');
        text.push_str(l.trim());
    }
    text
}

/// The numbers a help entry names, apart from the `--max` flag itself.
fn numbers(text: &str) -> Vec<u64> {
    text.replace("--max", "")
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse().ok())
        .collect()
}

#[test]
fn every_max_help_names_the_one_default() {
    let default = moai_cli::heavy_slot::DEFAULT_MAX as u64;
    for args in [
        &["check", "affected"][..],
        &["audit-prep"][..],
        &["heavy-slot-acquire"][..],
    ] {
        let entry = max_entry(&help_of(args));
        let nums = numbers(&entry);
        assert_eq!(
            nums,
            vec![default],
            "`moai {}` help must name exactly the default {default}: {entry}",
            args.join(" ")
        );
    }
}

#[test]
fn an_empty_slot_folder_reports_the_default_as_the_machine_count() {
    let d = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(EXE)
        .args(["heavy-slot-status", "--dir"])
        .arg(d.path())
        .env("HOME", home.path())
        .env("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0")
        .env_remove("XDG_CACHE_HOME")
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        v["result"]["machine_max"].as_u64(),
        Some(moai_cli::heavy_slot::DEFAULT_MAX as u64),
        "{v}"
    );
}
