//! Interruption between the `agents_apply` manifest write and the generation
//! manifest write (Issue #2114). New-file discipline: existing fixtures and
//! `src/agents.rs` behavior stay untouched.
//!
//! `generation_apply` delegates the agents portion to `agents_apply`, which rewrites
//! `generation.json` with the linkage fields (`workflow_id`, `interview_revision`)
//! reset, and only afterwards restores them in its own manifest write. A failure in
//! between must not leave a manifest that lost what the previous successful
//! generation apply recorded.
//!
//! C-709 (2026-12-03): generation plans no workflow files any more — a first launch
//! creates no `workflows/` directory in the state tree — so the interruption vehicle
//! below is a project agent (native role) file, and a first-launch-shaped request
//! must write the instruction file alone.

#![cfg(unix)]

mod common;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;
const AGENTS_DIR: &str = ".claude/agents/moai";

fn generation_project() -> TempDir {
    let root = TempDir::new().unwrap();
    fs::create_dir_all(root.path().join("skills/moai/workflows")).unwrap();
    let profile = json!({"schema_version":2,"project_id":"demo","purpose":"Build a small editor","tools":["Rust"],"development_methods":["TDD"],"hosts":["claude","codex"],"interview_revision":"rc1-fixture-1"});
    let mut bytes = serde_json::to_vec_pretty(&profile).unwrap();
    bytes.push(b'\n');
    // The project.yaml goes to the state folder the resolver answers, so the file
    // spells no state folder name.
    let project_yaml = moai_cli::state_root::path(root.path(), "project.yaml");
    fs::create_dir_all(project_yaml.parent().unwrap()).unwrap();
    fs::write(project_yaml, &bytes).unwrap();
    root
}

/// A fresh project: no state folder of either generation, so the state root
/// resolves to this generation's folder — the layout a first launch starts
/// (`#2696 C2b`).
fn fresh_project() -> TempDir {
    TempDir::new().unwrap()
}

/// The project settings, through the same `project-plan`/`project-apply` code path
/// the launcher runs before generating (`profile::plan`/`apply`).
fn write_profile(root: &TempDir) {
    let profile = json!({"schema_version":2,"project_id":"demo","purpose":"Build a small editor","tools":["Rust"],"development_methods":["TDD"],"hosts":["claude"],"interview_revision":"rc1-fixture-1"});
    let out = cli(&["project-plan", root.path().to_str().unwrap()], &profile);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    let plan = v["result"].clone();
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let out = cli(
        &[
            "project-apply",
            root.path().to_str().unwrap(),
            "--plan-digest",
            &digest,
            "--permission-reference",
            "fixture-approved",
        ],
        &plan,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn role(role_id: &str, purpose: &str) -> Value {
    json!({"role_id": role_id, "host": "claude", "purpose": purpose})
}

fn request(language: &str, roles: &[Value]) -> Value {
    json!({
        "protocol_version": 1,
        "language": language,
        "workflow_reference": "skills/moai/workflows/",
        "local_file": "tracked",
        "workflow_id": "review-flow",
        "native_roles": roles,
        "skill_projections": []
    })
}

fn cli(args: &[&str], input: &Value) -> std::process::Output {
    let mut child = Command::new(EXE)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let data = input.to_string();
    let mut pipe = child.stdin.take().unwrap();
    match pipe.write_all(data.as_bytes()) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("stdin write failed: {e}"),
    }
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn plan(root: &TempDir, language: &str, roles: &[Value]) -> Value {
    let out = cli(
        &["generation-plan", root.path().to_str().unwrap()],
        &request(language, roles),
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn apply(root: &TempDir, plan: &Value) -> std::process::Output {
    cli(
        &[
            "generation-apply",
            root.path().to_str().unwrap(),
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        plan,
    )
}

fn manifest(root: &TempDir) -> Value {
    serde_json::from_slice(
        &fs::read(moai_cli::state_root::path(
            root.path(),
            "manifests/generation.json",
        ))
        .unwrap(),
    )
    .unwrap()
}

fn generation_paths(m: &Value) -> Vec<String> {
    let mut paths: Vec<String> = m["owned_files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            f["section_id"]
                .as_str()
                .is_some_and(|s| s.starts_with("generation:"))
        })
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect();
    paths.sort();
    paths
}

/// #2109's bare `kind` rides the single manifest publish: the hook's value is
/// re-decoded through the typed `OwnedFile`, which must keep it, and an interrupted
/// apply leaves the previous `kind` entries in place. The generation portion here is
/// a project agent file — the workflow files of the first version are no longer
/// generated (C-709), so the agent file is what can fail between the two writes.
#[test]
fn single_publish_keeps_owned_file_kind() {
    let root = generation_project();
    let first = plan(&root, "en", &[role("prj-test-runner", "Runs the tests")]);
    let out = apply(&root, &first);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let kinds = |m: &Value| -> Vec<(String, Value)> {
        let mut v: Vec<(String, Value)> = m["owned_files"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| {
                f["section_id"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("generation:"))
            })
            .map(|f| (f["path"].as_str().unwrap().to_string(), f["kind"].clone()))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    };
    let before = kinds(&manifest(&root));
    assert!(!before.is_empty());
    assert!(
        before.iter().all(|(_, k)| *k == json!("native-role")),
        "every generation entry carries kind after the typed re-decode: {before:?}"
    );

    // en -> ko re-renders the instruction file (agents portion) and the added project
    // agent is a create (generation portion), so both writers run.
    let second = plan(
        &root,
        "ko",
        &[
            role("prj-test-runner", "Runs the tests"),
            role("prj-lint-runner", "Runs the linter"),
        ],
    );
    let dir = root.path().join(AGENTS_DIR);
    let original = fs::metadata(&dir).unwrap().permissions();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let out = apply(&root, &second);
    fs::set_permissions(&dir, original).unwrap();
    assert!(!out.status.success());
    assert_eq!(
        kinds(&manifest(&root)),
        before,
        "kind survives the interruption"
    );
}

/// AC-1/AC-2: a generation file publish fails after `agents_apply` has already
/// rewritten the manifest. The manifest must still carry the generation baselines
/// and the linkage fields the previous successful apply recorded.
#[test]
fn interrupted_generation_apply_keeps_manifest_generation_state() {
    let root = generation_project();
    let first = plan(&root, "en", &[role("prj-test-runner", "Runs the tests")]);
    let out = apply(&root, &first);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let before = manifest(&root);
    assert_eq!(before["workflow_id"], json!("review-flow"));
    assert_eq!(before["interview_revision"], json!("rc1-fixture-1"));
    let before_paths = generation_paths(&before);
    assert!(
        !before_paths.is_empty(),
        "first apply recorded generation files"
    );

    // en -> ko re-renders the instruction file (agents portion) and the added project
    // agent is a create (generation portion), so both writers run.
    let second = plan(
        &root,
        "ko",
        &[
            role("prj-test-runner", "Runs the tests"),
            role("prj-lint-runner", "Runs the linter"),
        ],
    );
    assert!(
        second["files"].as_array().unwrap().iter().any(|f| f["kind"]
            .as_str()
            .is_some_and(|k| k.starts_with("generation:native-role:"))
            && f["action"] == json!("create")),
        "the second plan creates the added agent file: {second}"
    );

    // Inject the interruption: the project agent directory refuses the staged temp file.
    let dir = root.path().join(AGENTS_DIR);
    let original = fs::metadata(&dir).unwrap().permissions();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let out = apply(&root, &second);
    fs::set_permissions(&dir, original).unwrap();

    assert!(
        !out.status.success(),
        "injected failure must fail the apply"
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.contains("partial apply") && text.contains(AGENTS_DIR),
        "the failure is at the generation file publish, after the agents portion: {text}"
    );

    let after = manifest(&root);
    assert_eq!(
        generation_paths(&after),
        before_paths,
        "generation baselines survive the interruption"
    );
    assert_eq!(
        after["workflow_id"],
        json!("review-flow"),
        "workflow_id survives the interruption: {after}"
    );
    assert_eq!(
        after["interview_revision"],
        json!("rc1-fixture-1"),
        "interview_revision survives the interruption: {after}"
    );
}

/// C-709 AC-1/AC-3: a first-launch-shaped generation — the request
/// `launcher_init::agents` builds, with the reference under the state root's
/// `workflows/` and the id `moai` — plans and applies in a fresh project and writes
/// the instruction file alone: no `workflows/` directory appears in the state tree,
/// no `SKILL.md` and no `references/workflow.md` are created, and the agents plan
/// passes without that directory (a direct `agents-plan` included).
#[test]
fn a_first_launch_generation_creates_no_workflows_directory() {
    let root = fresh_project();
    write_profile(&root);
    let state = moai_cli::state_root::dir(root.path());
    assert_eq!(
        state,
        moai_cli::state_root::MOAI_DIR,
        "a fresh project starts on this generation's state folder"
    );
    let reference = format!("{state}/workflows/moai/");
    let request = json!({
        "protocol_version": 1,
        "language": "en",
        "workflow_reference": reference,
        "local_file": "none",
        "workflow_id": "moai",
        "native_roles": [],
        "skill_projections": []
    });
    // The agents plan inside generation passes without a workflows directory, and so
    // does a direct agents-plan with the same reference.
    let agents_request = json!({"protocol_version":1,"language":"en","workflow_reference":reference,"local_file":"none"});
    let out = cli(
        &["agents-plan", root.path().to_str().unwrap()],
        &agents_request,
    );
    assert!(
        out.status.success(),
        "agents-plan without the directory: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = cli(
        &["generation-plan", root.path().to_str().unwrap()],
        &request,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    let plan = v["result"].clone();
    assert!(
        plan["files"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| !f["path"].as_str().is_some_and(|p| p.contains("workflows/"))),
        "no workflows file is planned: {plan}"
    );
    let out = apply(&root, &plan);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        root.path().join("CLAUDE.md").is_file(),
        "the instruction file is written"
    );
    // AC-1/AC-3: no workflows directory in the state tree, no stub files.
    assert!(
        !root.path().join(format!("{state}/workflows")).exists(),
        "no workflows directory is created"
    );
    assert!(!root
        .path()
        .join(format!("{state}/workflows/moai/SKILL.md"))
        .exists());
    assert!(!root
        .path()
        .join(format!("{state}/workflows/moai/references/workflow.md"))
        .exists());
}
