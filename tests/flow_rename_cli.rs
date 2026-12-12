//! The flow rename (SPEC-20261122-next-flow), through the binary in temporary folders only:
//! the value `next-flow` and the old value `m-flow` select the same flow (AC-1), and a new
//! choice records `next-flow` while a stored old value is never rewritten by a reader (AC-2).

mod common;
use common::home::TempHome;
#[cfg(unix)]
use common::MOAI_BIN;
use serde_json::{json, Value};
#[cfg(unix)]
use std::process::Command;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Output, Stdio},
};
use tempfile::TempDir;

/// Runs the binary with a temporary HOME of its own, so no test reads or writes the real one.
fn run(args: &[&str], stdin: &[u8]) -> Output {
    let home = TempHome::new();
    let mut child = home
        .command(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    match pipe.write_all(stdin) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("stdin write failed: {e}"),
    }
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn ok(out: &Output) -> Value {
    assert!(out.status.success(), "{}", text(out));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn p(root: &TempDir) -> &str {
    root.path().to_str().unwrap()
}

fn base() -> Value {
    json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
    })
}

fn with(flow: &str) -> Value {
    let mut profile = base();
    profile["work_flow"] = json!({"flow": flow, "integration_branch": "v4"});
    profile
}

fn plan(root: &TempDir, profile: &Value) -> Output {
    run(&["project-plan", p(root)], profile.to_string().as_bytes())
}

/// `work_flow_remote` (and the rename's `flow_notice`) are preview-only attachments of
/// `project-plan`'s answer: the apply input type never carries them, so the round trip
/// removes them the way every preview-only field leaves a plan before it is applied.
fn applyable(plan: &Value) -> Value {
    let mut plan = plan.clone();
    if let Some(object) = plan.as_object_mut() {
        object.remove("work_flow_remote");
        object.remove("flow_notice");
    }
    plan
}

fn apply(root: &TempDir, plan: &Value) -> Output {
    let plan = applyable(plan);
    run(
        &[
            "project-apply",
            p(root),
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        plan.to_string().as_bytes(),
    )
}

/// The project profile the apply wrote, so a stored value is read from disk, not echoed.
fn stored_profile(root: &Path) -> String {
    let yaml = moai_cli::state_root::path(root, "project.yaml");
    let text = fs::read_to_string(&yaml).unwrap_or_default();
    assert!(!text.is_empty(), "the apply wrote no project.yaml");
    text
}

/// AC-1 (SPEC REQ-1, REQ-2): both values select the same flow, the old value is
/// named once on stderr (the plan object stays applyable), and an unknown value
/// is still refused.
#[test]
fn ac1_both_values_select_the_same_flow_and_the_old_is_named_once() {
    let root = TempDir::new().unwrap();
    let new_out = plan(&root, &with("next-flow"));
    let new = ok(&new_out);
    let old_out = plan(&root, &with("m-flow"));
    let old = ok(&old_out);
    assert_eq!(
        new["work_flow_remote"], old["work_flow_remote"],
        "the two values must select the same flow"
    );
    let notice = "m-flow is the old name of the NeXT-Flow flow; both values select the same flow";
    let stderr = String::from_utf8_lossy(&old_out.stderr);
    assert_eq!(
        stderr.lines().filter(|line| line.contains(notice)).count(),
        1,
        "the old value is answered once with the one old-name line"
    );
    assert!(
        !String::from_utf8_lossy(&new_out.stderr).contains("old name"),
        "the new value is not the old name"
    );
    assert!(
        old.get("flow_notice").is_none() && new.get("flow_notice").is_none(),
        "the notice never enters the plan object, which project-apply reads back"
    );
    let refused = plan(&root, &with("gitlab-flow"));
    assert!(!refused.status.success(), "an unknown value is refused");
}

/// AC-2 (SPEC REQ-5): a new choice records `next-flow`, and the migration
/// (SPEC-20261209-next-flow-rename REQ-1) rewrites a stored old value to `next-flow`
/// at apply — while a reader still never rewrites the stored value.
#[test]
fn ac2_a_new_choice_records_next_flow_and_a_stored_old_value_survives() {
    let root = TempDir::new().unwrap();
    let planned = ok(&plan(&root, &with("next-flow")));
    ok(&apply(&root, &planned));
    assert!(
        stored_profile(root.path()).contains("next-flow"),
        "a new choice records next-flow"
    );

    let old_root = TempDir::new().unwrap();
    let old_planned = ok(&plan(&old_root, &with("m-flow")));
    ok(&apply(&old_root, &old_planned));
    let before = stored_profile(old_root.path());
    assert!(
        before.contains("\"flow\": \"next-flow\""),
        "the apply of the m-flow plan migrates the stored value to next-flow (SPEC-20261209-next-flow-rename REQ-1): {before}"
    );
    // A reader (the preview) must not rewrite the stored value.
    ok(&plan(&old_root, &with("m-flow")));
    let after = stored_profile(old_root.path());
    assert_eq!(
        before, after,
        "reading a profile never rewrites its stored flow value"
    );
}

/// SPEC-20261209-next-flow-rename AC-1 (REQ-1): the migration lives in the preview — the
/// plan of the old value answers `next-flow`, and its apply writes the migrated value to
/// disk, keeping the recorded integration branch.
#[test]
fn migration_rewrites_a_stored_old_value() {
    let root = TempDir::new().unwrap();
    let planned = ok(&plan(&root, &with("m-flow")));
    assert_eq!(
        planned["profile"]["work_flow"]["flow"],
        json!("next-flow"),
        "the preview itself migrates the stored old value (REQ-1)"
    );
    assert_eq!(
        planned["profile"]["work_flow"]["integration_branch"],
        json!("v4"),
        "the migration keeps the recorded integration branch"
    );
    ok(&apply(&root, &planned));
    let stored = stored_profile(root.path());
    assert!(
        stored.contains("\"flow\": \"next-flow\""),
        "the apply writes the migrated value: {stored}"
    );
    assert!(
        !stored.contains("\"flow\": \"m-flow\""),
        "the old value does not survive the apply: {stored}"
    );
}

/// `work-flow-plan --project <root>` the way `tests/work_flow_plan_cli.rs` invokes it: the
/// first stdout line is the JSON answer. The binary keeps the caller's PATH (the command
/// shells out to git) and only `HOME` is the run's own temporary folder, so no test reads
/// or writes the real one.
#[cfg(unix)]
fn work_flow_plan(project: &Path, home: &Path) -> Value {
    let out = Command::new(MOAI_BIN)
        .arg("work-flow-plan")
        .arg("--project")
        .arg(project.to_str().unwrap())
        .env("HOME", home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run moai work-flow-plan");
    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_string();
    let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| {
        panic!(
            "work-flow-plan: {e}: stdout {} stderr {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(v["ok"], json!(true), "work-flow-plan: {v}");
    v["result"].clone()
}

/// SPEC-20261209-next-flow-rename AC-1 (REQ-1, REQ-2): `work-flow-plan` — a read-only
/// command — judges the same flow and the same integration branch across the migration.
/// The temporary project is the shape `tests/work_flow_plan_cli.rs` uses: a repository on
/// `main` with a bare `origin`, a HOME of its own, and the profile a project this
/// migration has not reached yet stores — the profile file and the matching reconfigure
/// baseline an old build's apply wrote, both still naming the old value. The judgement
/// compared is the answer without the stored-value echo: `recommendation` (the recorded
/// branch and its reason), `candidates`, `state` and `on_integration_branch` (the one
/// field whose value runs through `is_local_flow`). The `profile` echo is the stored
/// value itself: the old value before the migration round, the migrated value after,
/// with the same recorded branch on both sides.
#[cfg(unix)]
#[test]
fn work_flow_plan_judges_the_same_flow_across_the_migration() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().to_path_buf();
    let home = root.join("home");
    let project = root.join("demo");
    let remote = root.join("remote.git");
    fs::create_dir_all(&home).unwrap();
    let project_str = project.to_str().unwrap();
    let git = |args: &[&str]| {
        let out = common::git::command().args(args).output().expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q", "-b", "main", project_str]);
    git(&[
        "init",
        "-q",
        "--bare",
        "-b",
        "main",
        remote.to_str().unwrap(),
    ]);
    git(&[
        "-C",
        project_str,
        "remote",
        "add",
        "origin",
        remote.to_str().unwrap(),
    ]);
    fs::write(project.join("seed.txt"), "base\n").unwrap();
    git(&["-C", project_str, "add", "-A"]);
    git(&[
        "-C",
        project_str,
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-q",
        "-m",
        "base",
    ]);
    git(&["-C", project_str, "push", "-q", "origin", "main"]);

    // The stored profile of a project this migration has not reached: the profile file and
    // the reconfigure baseline that matches it, both naming m-flow.
    let stored = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "work_flow": {"flow": "m-flow", "integration_branch": "main"},
    });
    let stored_text = stored.to_string();
    fs::create_dir_all(project.join(".moai-cli").join("manifests")).unwrap();
    fs::write(project.join(".moai-cli").join("project.yaml"), &stored_text).unwrap();
    fs::write(
        project
            .join(".moai-cli")
            .join("manifests")
            .join("profile-baseline.json"),
        serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "profile_digest": moai_cli::digest(stored_text.as_bytes()),
            "profile": stored,
        }))
        .unwrap()
            + "\n",
    )
    .unwrap();

    // The judgement before the migration: the recorded branch wins the recommendation and
    // the old value is still a local flow, so the checked-out branch is the integration
    // branch.
    let before = work_flow_plan(&project, &home);
    assert_eq!(
        before["recommendation"]["branch"],
        json!("main"),
        "the recorded integration branch is the recommendation: {before}"
    );
    assert_eq!(
        before["profile"]["flow"],
        json!("m-flow"),
        "the reader echoes the stored old value: {before}"
    );
    assert_eq!(
        before["on_integration_branch"],
        json!(true),
        "the local flow judgement names the checked-out branch: {before}"
    );

    // The migration round (project update's shape): the stored profile re-planned and
    // applied — REQ-1's normalization lives in the preview, the apply writes the file.
    let planned = ok(&run(&["project-plan", project_str], stored_text.as_bytes()));
    ok(&run(
        &[
            "project-apply",
            project_str,
            "--plan-digest",
            planned["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        applyable(&planned).to_string().as_bytes(),
    ));

    let after = work_flow_plan(&project, &home);
    assert_eq!(
        after["profile"]["flow"],
        json!("next-flow"),
        "the apply of the m-flow plan migrates the stored value (REQ-1): {after}"
    );
    assert_eq!(
        before["profile"]["integration_branch"], after["profile"]["integration_branch"],
        "the migration keeps the recorded integration branch"
    );

    // The judgement is the same: the whole answer except the stored-value echo.
    let judgement = |answer: &Value| {
        let mut v = answer.clone();
        v.as_object_mut().unwrap().remove("profile");
        v
    };
    assert_eq!(
        judgement(&before),
        judgement(&after),
        "work-flow-plan judges the same flow and the same integration branch across the migration"
    );
}

/// SPEC-20261209-next-flow-rename AC-1 (REQ-4): the visible help names no old flow name —
/// `moai --help` and a subcommand's help print neither the stored value nor the display name.
#[test]
fn help_never_names_the_old_flow_name() {
    let top = run(&["--help"], b"");
    let sub = run(&["bundle", "--help"], b"");
    for (args, out) in [("--help", &top), ("bundle --help", &sub)] {
        assert!(out.status.success(), "{args}: {}", text(out));
        let shown = text(out);
        assert!(
            !shown.contains("m-flow"),
            "{args} prints the stored old value: {shown}"
        );
        assert!(
            !shown.contains("M-Flow"),
            "{args} prints the old display name: {shown}"
        );
    }
}
