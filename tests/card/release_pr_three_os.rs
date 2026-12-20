//! SPEC-20261120-release-pr-three-os, as SPEC-20261207-release-ci-v4 leaves it: the release
//! workflow names its branch after the release version (`release/v{head}.{yearweek}.{n}`, the
//! name of SPEC-20261125-headver-weekly-release; the `release/rc/…` form is gone) and the
//! branch name is a pusher's text. The `ci` workflow, its decide step and its Windows jobs are
//! gone: the release workflow runs the three-OS check and build itself. The tests run the
//! release workflow's real plan step in a temporary folder. Unix only: the step is a bash script.

#![cfg(unix)]

use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::TempDir;

/// A commit id of 40 lowercase hex digits, the shape the old release branch name carried.
const HEX: &str = "0123456789abcdef0123456789abcdef01234567";

fn repo_file(rel: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap()
}

/// The body of the `run: |` block of the workflow step with the given `id:`, dedented.
fn step_script(workflow: &str, id: &str) -> String {
    let lines: Vec<&str> = workflow.lines().collect();
    let id_line = format!("id: {id}");
    let at = lines
        .iter()
        .position(|l| l.trim() == id_line)
        .unwrap_or_else(|| panic!("no step `{id_line}`"));
    let run = at
        + lines[at..]
            .iter()
            .position(|l| l.trim() == "run: |")
            .expect("the step has a `run: |` block");
    let indent = lines[run].len() - lines[run].trim_start().len() + 2;
    let mut script = String::new();
    for l in &lines[run + 1..] {
        if l.trim().is_empty() {
            script.push('\n');
        } else if l.len() - l.trim_start().len() >= indent {
            script.push_str(&l[indent..]);
            script.push('\n');
        } else {
            break;
        }
    }
    script
}

/// The lines of the top-level job `job` of a workflow file: from `  <job>:` up to the next
/// top-level key or the end of the file.
fn job_block<'a>(workflow: &'a str, job: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = workflow.lines().collect();
    let head = format!("  {job}:");
    let at = lines
        .iter()
        .position(|l| *l == head)
        .unwrap_or_else(|| panic!("no job `{job}`"));
    let end = lines[at + 1..]
        .iter()
        .position(|l| is_key(l))
        .map(|n| at + 1 + n)
        .unwrap_or(lines.len());
    lines[at..end].to_vec()
}

/// A line that opens a top-level key of the `jobs:` mapping: two spaces, a name and a colon.
fn is_key(line: &str) -> bool {
    match line.strip_prefix("  ") {
        Some(rest) if !rest.starts_with(' ') && !rest.starts_with('#') => rest.ends_with(':'),
        _ => false,
    }
}

struct Ran {
    ok: bool,
    stderr: String,
}

/// Runs a step script the way the runner runs it (`bash -eo pipefail`), with only the given
/// environment beside the one the test process has.
fn run(script: &str, dir: &Path, env: &[(&str, &str)]) -> Ran {
    let out = Command::new("bash")
        .args(["-eo", "pipefail", "-c", script])
        .current_dir(dir)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Ran {
        ok: out.status.success(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// Whether the release workflow's plan step accepts `name` as a release branch: a name it accepts
/// gets past its name checks (shape, serial, pushed commit) and stops at the missing NeXT branch
/// of an empty folder; a refused name stops at the shape check with its own message.
fn release_workflow_plan_accepts(name: &str) -> bool {
    let script = step_script(&repo_file(".github/workflows/release.yml"), "plan");
    let dir = TempDir::new().unwrap();
    let ran = run(
        &script,
        dir.path(),
        &[
            ("REF_NAME", name),
            ("PUSHED", HEX),
            ("RUN_NUMBER", "7"),
            ("RUN_ATTEMPT", "1"),
        ],
    );
    !ran.ok && !ran.stderr.contains("the branch must be release/")
}

/// The names the release workflow's plan step numbers are exactly the one release shape of one
/// list; the real script answers for each name.
#[test]
fn the_release_plan_accepts_exactly_the_release_branch_names() {
    let names = [
        "release/v4.2649.0".to_string(),
        // The release candidate shape is gone: `release/rc/…` names are refused.
        "release/rc/v4.2649.0".to_string(),
        // The earlier shape, a commit id, is no release name any more.
        format!("release/{HEX}"),
        format!("release/rc/{HEX}"),
        "release/v4.2649".to_string(),
        "release/v4.2649.00".to_string(),
        "release/V4.2649.0".to_string(),
        "candidate/v4.2649.0".to_string(),
        "Release/v4.2649.0".to_string(),
        "release/v4.2649.0/x".to_string(),
        "release/".to_string(),
    ];
    let accepted: Vec<&String> = names
        .iter()
        .filter(|name| release_workflow_plan_accepts(name))
        .collect();
    assert_eq!(
        accepted,
        [&names[0]],
        "the list holds one release name and ten others"
    );
}

/// The branch name is the pusher's text: it reaches the scripts of the release workflow through
/// `env` only, never through an expression inside a script or a condition.
#[test]
fn the_head_branch_name_reaches_scripts_through_env_only() {
    let release = repo_file(".github/workflows/release.yml");
    let elsewhere: Vec<&str> = release
        .lines()
        .filter(|l| l.contains("github.ref_name"))
        .map(|l| l.trim())
        .filter(|l| !l.starts_with("REF_NAME: "))
        // the input of the reusable build call: that file reads it through `env` only
        .filter(|l| *l != "ref_name: ${{ github.ref_name }}")
        .collect();
    assert!(elsewhere.is_empty(), "{elsewhere:#?}");
    let plan = job_block(&release, "plan");
    let run_at = plan
        .iter()
        .position(|l| l.trim() == "run: |")
        .expect("the plan job has a script");
    assert!(
        plan[..run_at]
            .iter()
            .any(|l| l.trim() == "REF_NAME: ${{ github.ref_name }}"),
        "{plan:#?}"
    );
}
