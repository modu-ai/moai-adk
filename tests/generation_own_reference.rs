//! generation-plan targeting its own workflow location (Issue #2274, as reworked by
//! C-709 on 2026-12-03). New-file discipline: existing fixtures and goldens stay untouched.
//!
//! An ordinary project has no `skills/moai/workflows/`. Generation no longer writes
//! `<state folder>/workflows/<id>/` (the stub generation ended), so naming that as the
//! `workflow_reference` works from an empty project and creates nothing there, and a
//! plan — a direct `agents-plan` included — passes while the reference directory does
//! not exist. The recorded manifest still carries the reference as given.

mod common;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;

/// An empty user project and a temporary HOME; nothing reaches the real home.
struct Fixture {
    _tmp: TempDir,
    project: std::path::PathBuf,
    home: std::path::PathBuf,
}

fn fixture() -> Fixture {
    let tmp = TempDir::new().unwrap();
    let project = tmp.path().join("project");
    let home = tmp.path().join("home");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(&home).unwrap();
    Fixture {
        _tmp: tmp,
        project,
        home,
    }
}

fn cli(f: &Fixture, args: &[&str], input: &Value) -> (bool, Value) {
    let mut child = Command::new(EXE)
        .args(args)
        .env("HOME", &f.home)
        .env_remove("CODEX_HOME")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    match pipe.write_all(input.to_string().as_bytes()) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("stdin write failed: {e}"),
    }
    drop(pipe);
    let out = child.wait_with_output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.success(), v)
}

fn p(f: &Fixture) -> &str {
    f.project.to_str().unwrap()
}

/// `<op>-plan` then `<op>-apply` with the plan's digest; returns the apply result.
fn plan_apply(f: &Fixture, op: &str, input: &Value) -> Value {
    let (ok, plan) = cli(f, &[&format!("{op}-plan"), p(f)], input);
    assert!(ok, "{op}-plan: {plan}");
    let plan = plan["result"].clone();
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let (ok, applied) = cli(
        f,
        &[
            &format!("{op}-apply"),
            p(f),
            "--plan-digest",
            &digest,
            "--permission-reference",
            "fixture-approved",
        ],
        &plan,
    );
    assert!(ok, "{op}-apply: {applied}");
    applied["result"].clone()
}

fn profile() -> Value {
    json!({"schema_version":2,"project_id":"demo","purpose":"Build a small editor","tools":["Rust"],"development_methods":["TDD"],"hosts":["claude","codex"],"interview_revision":"rc1-fixture-1"})
}

fn generation(reference: &str) -> Value {
    json!({
        "protocol_version": 1,
        "language": "en",
        "workflow_reference": reference,
        "local_file": "none",
        "workflow_id": "review-flow",
        "native_roles": [],
        "skill_projections": []
    })
}

fn agents(reference: &str) -> Value {
    json!({"protocol_version":1,"language":"en","workflow_reference":reference,"local_file":"none"})
}

/// The `workflow_reference` the generation recorded in its manifest. Since the CLAUDE.md
/// layout the managed block holds project facts only and names no workflow folder, so the
/// manifest is where the reference is kept.
fn recorded_reference(project: &Path) -> String {
    assert!(project.join("CLAUDE.md").is_file(), "the managed CLAUDE.md");
    let manifest = moai_cli::state_root::path(project, "manifests/generation.json");
    let v: Value = serde_json::from_slice(&fs::read(manifest).unwrap()).unwrap();
    v["workflow_reference"].as_str().unwrap().to_string()
}

/// AC-1: empty project → project → generation → agents, every step exit 0. Generation
/// accepts its own recorded workflow location from an empty project and creates nothing
/// there: no `workflows/` directory exists after the apply, and the agents plan passes
/// without the directory (the existence check ended with the stub, C-709).
#[test]
fn a_generation_into_its_own_workflow_location_creates_no_directory() {
    let f = fixture();
    assert!(!f.project.join("skills").exists());
    plan_apply(&f, "project", &profile());
    let reference = ".moai/workflows/review-flow/";
    assert!(!f.project.join(reference).exists(), "not there before");
    plan_apply(&f, "generation", &generation(reference));
    assert!(
        !f.project.join(reference).exists(),
        "no workflows directory is created"
    );
    assert_eq!(recorded_reference(&f.project), reference);
    // agents-plan on its own passes without the generated directory.
    plan_apply(&f, "agents", &agents(reference));
    assert!(f.project.join("CLAUDE.md").is_file());
    assert!(!f.project.join("AGENTS.md").exists());
    assert!(
        fs::read_dir(&f.home).unwrap().next().is_none(),
        "HOME untouched"
    );
}

/// The parent location `.moai/workflows/` is generation's own location too, with or without
/// the trailing slash: it is accepted and recorded as given, normalized to one slash.
#[test]
fn the_workflows_parent_is_also_generations_own_location() {
    for reference in [".moai/workflows/", ".moai/workflows"] {
        let f = fixture();
        plan_apply(&f, "project", &profile());
        plan_apply(&f, "generation", &generation(reference));
        let parent = format!("{}/workflows/", moai_cli::state_root::dir(&f.project));
        assert_eq!(recorded_reference(&f.project), parent, "{reference}");
        assert!(
            !f.project.join(&parent).exists(),
            "no workflows directory is created: {reference}"
        );
    }
}

/// A plan passes while the `workflow_reference` directory does not exist — a direct
/// `agents-plan` on any spelling, and a `generation-plan` naming another id or another
/// tree. Planning still writes nothing.
#[test]
fn a_plan_passes_without_the_workflow_reference_directory() {
    let f = fixture();
    plan_apply(&f, "project", &profile());
    for reference in [
        ".moai/workflows/review-flow/",
        ".moai/workflows/",
        "skills/moai/workflows/",
    ] {
        let (ok, v) = cli(&f, &["agents-plan", p(&f)], &agents(reference));
        assert!(ok, "{reference}: {v}");
    }
    // A generation reference that is not its own output (another id, another tree)
    // plans the same way.
    for reference in [".moai/workflows/other-flow/", "docs/workflows/"] {
        let (ok, v) = cli(&f, &["generation-plan", p(&f)], &generation(reference));
        assert!(ok, "{reference}: {v}");
    }
    assert!(!f.project.join("CLAUDE.md").exists());
    assert!(!f.project.join(".moai/workflows").exists());
}

/// REQ-3: the refusals that never belonged to the reference directory still hold: the
/// managed-marker refusal, and a reference escaping the project.
#[test]
fn the_other_refusals_hold_without_the_reference_check() {
    let f = fixture();
    // A profile carrying marker syntax, written directly as the 03-C fixtures do.
    let mut marked = profile();
    marked["purpose"] = json!("Build <!-- moai:managed:end --> an editor");
    let state = f.project.join(".moai-cli");
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("project.yaml"),
        serde_json::to_vec_pretty(&marked).unwrap(),
    )
    .unwrap();
    let (ok, v) = cli(
        &f,
        &["generation-plan", p(&f)],
        &generation(".moai-cli/workflows/review-flow/"),
    );
    assert!(!ok, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("managed-marker"),
        "{v}"
    );
    let (ok, v) = cli(&f, &["generation-plan", p(&f)], &generation("../outside/"));
    assert!(!ok, "{v}");
    assert!(!f.project.join("CLAUDE.md").exists());
}
