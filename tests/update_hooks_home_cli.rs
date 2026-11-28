//! SPEC-20261124-identity-home-arg (C-614): the hook set a plan generates reads the hook
//! configuration of the HOME it was given, never the HOME of the process environment. The
//! `moai update` preview reaches this through `update_hooks::plan`, and the nextest HOME guard
//! saw the environment read as a test touching its HOME. Every case runs in a temporary project
//! and temporary HOMEs; nothing real is read or written.

use moai_cli::{hooks, update_hooks};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

const PERMISSION: &str = "test-permission-c614";
const EDIT_DIAGNOSTICS_COMMAND: &str = "hook-dispatch --host claude --event edit-diagnostics";

fn temp() -> tempfile::TempDir {
    tempfile::TempDir::new().unwrap()
}

/// A HOME whose hook configuration turns the edit diagnostics hook on.
fn home_with_edit_diagnostics() -> tempfile::TempDir {
    let home = temp();
    let file = moai_cli::home_root::path(home.path()).join(moai_cli::hook_config::HOOK_CONFIG_FILE);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "[hooks.edit_diagnostics]\nenabled = true\n").unwrap();
    home
}

fn listed(plan: &Value) -> bool {
    plan["hooks"].as_array().unwrap().iter().any(|h| {
        h["command"]
            .as_str()
            .is_some_and(|c| c.ends_with(EDIT_DIAGNOSTICS_COMMAND))
    })
}

/// The plan of a home that enables the diagnostics lists the hook, the plan of a home that does
/// not leaves it out, and the two plans bind different digests: the only thing that differs
/// between the two calls is the HOME argument, the process environment is the same.
#[test]
fn a_plan_reads_the_hook_configuration_of_the_home_it_is_given() {
    let project = temp();
    let (plain, enabled) = (temp(), home_with_edit_diagnostics());
    let without = hooks::plan(project.path(), "claude", Some(plain.path())).unwrap();
    let with = hooks::plan(project.path(), "claude", Some(enabled.path())).unwrap();
    assert!(!listed(&without), "{without}");
    assert!(listed(&with), "{with}");
    assert_ne!(without["plan_digest"], with["plan_digest"]);
}

/// The apply of a plan made for a home regenerates the same set, so its digest is accepted and
/// the written settings carry the hook the home's configuration asked for.
#[test]
fn an_apply_with_the_same_home_accepts_its_plan_and_writes_the_hook() {
    let project = temp();
    let home = home_with_edit_diagnostics();
    let plan = hooks::plan(project.path(), "claude", Some(home.path())).unwrap();
    hooks::apply(
        project.path(),
        "claude",
        Some(home.path()),
        plan["plan_digest"].as_str().unwrap(),
        PERMISSION,
    )
    .unwrap();
    let written = fs::read_to_string(project.path().join(".claude/settings.json")).unwrap();
    assert!(written.contains(EDIT_DIAGNOSTICS_COMMAND), "{written}");
}

fn git_work_tree(dir: &Path, home: &Path) {
    let run = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("HOME", home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    run(&["init", "-q"]);
    run(&["config", "user.email", "t@example.invalid"]);
    run(&["config", "user.name", "t"]);
    run(&["commit", "-q", "--allow-empty", "-m", "init"]);
}

/// The `moai update` hook layer of a project whose hooks were installed with this HOME's
/// configuration is `unchanged` for that HOME: the layer generated the set from the HOME it was
/// given. With the environment read it generated the set without the diagnostics hook and saw a
/// difference (or, under the nextest HOME guard, touched the guard's HOME).
#[test]
fn the_update_hook_layer_generates_the_set_from_its_home() {
    let project = temp();
    let home = home_with_edit_diagnostics();
    git_work_tree(project.path(), home.path());
    let plan = hooks::plan(project.path(), "claude", Some(home.path())).unwrap();
    hooks::apply(
        project.path(),
        "claude",
        Some(home.path()),
        plan["plan_digest"].as_str().unwrap(),
        PERMISSION,
    )
    .unwrap();
    let written = fs::read_to_string(project.path().join(".claude/settings.json")).unwrap();
    assert!(written.contains(EDIT_DIAGNOSTICS_COMMAND), "{written}");
    let layer = update_hooks::plan(home.path(), project.path(), None).unwrap();
    let actions: Vec<&str> = layer.hosts.iter().map(|h| h.action.as_str()).collect();
    assert_eq!(actions, ["unchanged"], "{layer:?}");
}
