//! SPEC-20261201-hook-config-refusal-path: the refusal sentences of the four opt-in
//! tool-preflight rules name the config file the loader reads. Temporary folders only: the guards
//! read hand-made `.git` folders, no process is started and the real HOME is never read.

use moai_cli::home_root;
use moai_cli::hook_config::{self, IdentityRule, Loaded, OutsideRule, PrimaryRule};
use moai_cli::hook_guards::{
    commit_identity_guard, outside_project_guard, primary_checkout_guard, TEST_IDENTITY_EMAILS,
};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A config that turns all three rules on.
const ALL_ON: &str = "[hooks.outside_project_writes]\nenabled = true\n\
    [hooks.primary_checkout]\nenabled = true\n\
    [hooks.commit_identity]\nenabled = true\n";

/// A usable config that leaves all three rules off.
const ALL_OFF: &str = "[hooks.outside_project_writes]\nenabled = false\n\
    [hooks.primary_checkout]\nenabled = false\n\
    [hooks.commit_identity]\nenabled = false\n";

/// The four refusal sentences, each with the name of its rule and each taken from the public guard
/// that returns it.
fn refusals() -> [(&'static str, String); 4] {
    let dir = TempDir::new().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();

    let project = root.join("project");
    fs::create_dir_all(project.join(".git")).unwrap();
    let outside = outside_project_guard(
        "Write",
        &json!({"file_path": root.join("sibling").join("x.txt"), "content": "x"}),
        &project,
        &OutsideRule { allow: Vec::new() },
    )
    .expect("a write outside the project is refused");

    let shared = root.join("shared");
    fs::create_dir_all(shared.join(".git").join("worktrees").join("lane-1")).unwrap();
    let switch = primary_checkout_guard(
        "git switch main",
        &shared,
        &PrimaryRule {
            repos: vec![shared.clone()],
            allow_commands: Vec::new(),
            deny_commits_on: Vec::new(),
        },
    )
    .expect("a switch in a shared primary checkout is refused");

    let protected = root.join("protected");
    fs::create_dir_all(protected.join(".git")).unwrap();
    fs::write(
        protected.join(".git").join("HEAD"),
        "ref: refs/heads/main\n",
    )
    .unwrap();
    let commit = primary_checkout_guard(
        "git commit -m x",
        &protected,
        &PrimaryRule {
            repos: vec![protected.clone()],
            allow_commands: Vec::new(),
            deny_commits_on: vec!["main".to_string()],
        },
    )
    .expect("a commit on a protected branch is refused");
    assert_ne!(switch, commit, "two different rules answered");

    // The command names its own identity, so the guard asks git (and reads a HOME) for nothing.
    let identity = commit_identity_guard(
        &format!("git -c user.email={} commit -m x", TEST_IDENTITY_EMAILS[0]),
        &root,
        &IdentityRule::default(),
    )
    .expect("a commit under a test identity is refused");

    [
        ("outside-project write", outside.to_string()),
        ("shared primary checkout", switch.to_string()),
        ("protected-branch commit", commit.to_string()),
        ("commit identity", identity),
    ]
}

/// Every part of `sentence` that starts at `~/` and ends before whitespace, `,`, `;` or `)`.
fn home_paths(sentence: &str) -> Vec<&str> {
    sentence
        .match_indices("~/")
        .map(|(at, _)| {
            let rest = &sentence[at..];
            let end = rest
                .find(|c: char| c.is_whitespace() || ",;)".contains(c))
                .unwrap_or(rest.len());
            &rest[..end]
        })
        .collect()
}

/// The file `named` (a `~/` path of a sentence) stands for under `home`.
fn expand(home: &Path, named: &str) -> PathBuf {
    home.join(
        named
            .strip_prefix("~/")
            .expect("a path under the home folder"),
    )
}

fn write_config(file: &Path, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn assert_all_rules_on(loaded: &Loaded, context: &str) {
    assert_eq!(loaded.problem, None, "{context}");
    let config = &loaded.config;
    assert!(
        config.outside.is_some() && config.primary.is_some() && config.identity.is_some(),
        "{context}: the loader does not read the file the refusal names: {loaded:?}"
    );
}

/// SPEC-20261201-hook-config-refusal-path AC-1
#[test]
fn each_refusal_names_the_file_the_loader_reads() {
    for (rule, sentence) in refusals() {
        let paths = home_paths(&sentence);
        assert!(
            !paths.is_empty(),
            "{rule}: no config file named: {sentence}"
        );
        let home = TempDir::new().unwrap();
        let file = expand(home.path(), paths[0]);
        write_config(&file, ALL_ON);
        assert_all_rules_on(
            &hook_config::load_in(home.path()),
            &format!("{rule}: {sentence}"),
        );
        assert_eq!(
            file,
            home_root::path(home.path()).join(hook_config::HOOK_CONFIG_FILE),
            "{rule}: {sentence}"
        );
        assert_eq!(
            paths.len(),
            2,
            "{rule}: the new file and then the older one are named: {sentence}"
        );
    }
}

/// SPEC-20261201-hook-config-refusal-path AC-2
#[test]
fn each_refusal_names_the_older_file_read_when_it_is_alone() {
    for (rule, sentence) in refusals() {
        let paths = home_paths(&sentence);
        assert_eq!(
            paths.len(),
            2,
            "{rule}: the new file and then the older one are named: {sentence}"
        );
        let home = TempDir::new().unwrap();
        let older = expand(home.path(), paths[1]);
        let newer = home_root::path(home.path()).join(hook_config::HOOK_CONFIG_FILE);
        assert_ne!(older, newer, "{rule}: {sentence}");
        write_config(&older, ALL_ON);
        assert_all_rules_on(
            &hook_config::load_in(home.path()),
            &format!("{rule}: {sentence}"),
        );
        write_config(&newer, ALL_OFF);
        assert_eq!(
            hook_config::load_in(home.path()),
            Loaded::default(),
            "{rule}: the new file wins over the older one"
        );
    }
}

/// SPEC-20261201-hook-config-refusal-path AC-3
#[test]
fn no_refusal_names_the_earlier_home_folder() {
    for (rule, sentence) in refusals() {
        assert!(
            !sentence.contains(moai_cli::HOME_STATE_DIR),
            "{rule}: {sentence}"
        );
    }
}
