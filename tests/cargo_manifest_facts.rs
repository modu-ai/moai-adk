//! What the two manifests state about the repository: the `[package]` metadata of `Cargo.toml`
//! matches LICENSE and the README (Issue #2500, #2435 decision 5-A), and `dist-workspace.toml`
//! ships the skill package and the base agents (SPEC-20261117-dist-include-skill) for exactly the
//! three supported platforms (SPEC-20261118-platform-targets). Checked-in files are read; no
//! process is started, so cargo-dist is not run.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item};

const SUPPORTED: [&str; 3] = [
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
];
const INSTALLERS: [&str; 2] = ["install/install.sh", "install/install.ps1"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn toml(rel: &str) -> DocumentMut {
    read(rel)
        .parse()
        .unwrap_or_else(|e| panic!("{rel} is not TOML: {e}"))
}

fn package_text(key: &str) -> String {
    toml("Cargo.toml")["package"]
        .get(key)
        .and_then(Item::as_str)
        .unwrap_or_else(|| panic!("[package] {key} is a string"))
        .to_string()
}

/// The value of the one `- <label>: <value>` line of the README Facts block.
fn fact(label: &str) -> String {
    let prefix = format!("- {label}: ");
    let readme = read("README.md");
    let found: Vec<&str> = readme
        .lines()
        .filter_map(|line| line.strip_prefix(&prefix))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "README Facts must have exactly one `{label}` line"
    );
    found[0].to_string()
}

fn leading_url(text: &str) -> String {
    let url = text.split_whitespace().next().unwrap_or_default();
    assert!(url.starts_with("https://"), "no leading https URL: {text}");
    url.to_string()
}

#[test]
fn license_is_the_spdx_id_of_the_license_file_and_the_readme() {
    let license = read("LICENSE");
    let head: Vec<&str> = license
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(2)
        .collect();
    assert_eq!(head, ["Apache License", "Version 2.0, January 2004"]);
    assert_eq!(fact("License").split(' ').next(), Some("Apache-2.0"));
    assert_eq!(package_text("license"), "Apache-2.0");
}

#[test]
fn repository_and_homepage_are_the_readme_facts() {
    assert_eq!(package_text("repository"), leading_url(&fact("Repository")));
    assert_eq!(package_text("homepage"), leading_url(&fact("Website")));
}

#[test]
fn description_is_the_readme_opening_sentence_without_markdown() {
    let readme = read("README.md");
    let opening = readme
        .lines()
        .skip(1)
        .find(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("**"))
        .expect("README has an opening sentence");
    assert_eq!(package_text("description"), opening.replace('`', ""));
}

#[test]
fn publish_stays_false() {
    let publish = toml("Cargo.toml")["package"]
        .get("publish")
        .and_then(Item::as_bool);
    assert_eq!(publish, Some(false));
}

/// One string array of the `[dist]` table, in file order.
fn dist_list(key: &str) -> Vec<String> {
    toml("dist-workspace.toml")["dist"]
        .get(key)
        .and_then(Item::as_array)
        .unwrap_or_else(|| panic!("[dist] {key} is an array"))
        .iter()
        .map(|value| value.as_str().expect("a string").to_string())
        .collect()
}

/// `moai update` reads `<version>/skills/moai` and `<version>/agents`, and cargo-dist puts each
/// `include` entry at the archive root under its own name.
#[test]
fn the_archive_root_gets_the_skills_and_agents_folders() {
    let mut include = dist_list("include");
    include.sort();
    assert_eq!(include, ["agents/", "skills/"]);
    for entry in include {
        // cargo-dist supports no globs, and paths are relative to the config file.
        assert!(!entry.contains('*'), "{entry}");
        assert!(
            !entry.starts_with('/') && !entry.starts_with(".."),
            "{entry}"
        );
        let path = root().join(entry.trim_end_matches('/'));
        let kind = std::fs::symlink_metadata(&path).unwrap_or_else(|e| panic!("{entry}: {e}"));
        assert!(kind.is_dir(), "{entry} is a real folder, not a link");
    }
}

#[test]
fn the_agents_folder_holds_agent_sources_only() {
    let names: Vec<String> = std::fs::read_dir(root().join("agents"))
        .expect("agents/ reads")
        .map(|entry| entry.expect("entry"))
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            assert!(entry.path().is_file(), "agents/{name} is a file");
            name
        })
        .collect();
    assert!(!names.is_empty());
    for name in names {
        assert!(name.ends_with(".md"), "agents/{name}");
    }
}

#[test]
fn dist_targets_are_exactly_the_three_supported_platforms() {
    let mut targets = dist_list("targets");
    targets.sort();
    assert_eq!(targets, SUPPORTED);
}

/// The target triples an installer picks: only the lines that assign or return one, so prose
/// that names another platform does not count.
fn installer_triples(rel: &str) -> BTreeSet<String> {
    read(rel)
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter(|line| line.contains("TARGET=") || line.contains("return \""))
        .flat_map(|line| line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')))
        .filter(|word| {
            ["aarch64-", "x86_64-", "i686-", "armv7-"]
                .iter()
                .any(|arch| word.starts_with(arch))
                && word.split('-').count() >= 3
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn the_installers_pick_every_dist_target_and_nothing_else() {
    let built: BTreeSet<String> = dist_list("targets").into_iter().collect();
    let mut picked = BTreeSet::new();
    for rel in INSTALLERS {
        let triples = installer_triples(rel);
        assert!(!triples.is_empty(), "{rel} picks no readable target triple");
        assert!(
            triples.is_subset(&built),
            "{rel} picks a triple dist does not build: {triples:?}"
        );
        picked.extend(triples);
    }
    assert_eq!(picked, built);
}
