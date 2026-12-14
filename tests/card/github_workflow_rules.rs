//! The workflows under `.github/workflows/`: permissions, pinned actions, the release workflow's
//! platforms, the reusable target check, label sync and check-guard, with the check set script
//! and the protected path list they rely on. Each rule takes a file name and its text and names
//! the file when it refuses; each test runs it on the checked-in files and on broken copies.
//! Everything is read offline: nothing here shows how GitHub evaluates an expression, what a
//! token may do or how a run ends. Text that later changes to the workflows and scripts edit
//! sits in the tests ending in `_pinned_text`. The set also pins the manual windows-check
//! dispatch workflow, which nothing starts on its own.

use crate::github_yaml_read::{
    crlf, file_text, hidden_breaks_are_refused, not_allowed, read, Yaml,
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::TempDir;

type Checked = Result<(), String>;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const WORKFLOW_DIR: &str = ".github/workflows";
const AUDIT_GATE: &str = ".github/workflows/audit-gate.yml";
const CANDIDATE_TARGET: &str = ".github/workflows/candidate-target.yml";
const CANDIDATE: &str = ".github/workflows/candidate.yml";
const CHECK_GUARD: &str = ".github/workflows/check-guard.yml";
const LAND_GATE: &str = ".github/workflows/land-gate.yml";
const LABEL_SYNC: &str = ".github/workflows/moai-label-sync.yml";
const RELEASE: &str = ".github/workflows/release.yml";
const WINDOWS_CHECK: &str = ".github/workflows/windows-check.yml";
const LOCAL_CHECK: &str = "tools/local_check.sh";
const PROTECTED: &str = "tools/protected_checks.json";

/// The decided workflow files.
const WORKFLOWS: [&str; 9] = [
    "audit-gate.yml",
    "candidate-os.yml",
    "candidate-target.yml",
    "candidate.yml",
    "check-guard.yml",
    "land-gate.yml",
    "moai-label-sync.yml",
    "release.yml",
    "windows-check.yml",
];

/// The only write scopes a workflow may hold, as (file, job, scope).
const ALLOWED_WRITES: [(&str, &str, &str); 4] = [
    ("moai-label-sync.yml", "apply", "issues"),
    ("audit-gate.yml", "audit-gate", "statuses"),
    ("check-guard.yml", "check-guard", "issues"),
    // SPEC-20261213-landing-pipeline-waste REQ-10: the job that cancels a red land gate run.
    ("land-gate.yml", "stop-on-red", "actions"),
];

/// The three supported platforms of the candidate verification with their runners.
const TARGETS: [(&str, &str); 3] = [
    ("linux-x86_64", "ubuntu-24.04"),
    ("macos-arm64", "macos-15"),
    ("windows-x86_64", "windows-2025"),
];

const BASE_SHA: &str = "${{ github.event.pull_request.base.sha }}";
const NEXTEST_STEP: &str = "cargo-nextest (pinned, sha256-checked)";

// ---- reading ----

/// A repository file with `\n` line ends whatever the checkout wrote.
fn repo(rel: &str) -> String {
    let text =
        fs::read_to_string(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    file_text(rel, &text).unwrap_or_else(|e| panic!("{e}"))
}

fn workflow_names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(Path::new(ROOT).join(WORKFLOW_DIR))
        .unwrap_or_else(|e| panic!("{WORKFLOW_DIR}: {e}"))
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
        .collect();
    names.sort();
    names
}

/// `(path, text)` of every workflow on disk, after the set itself is judged.
fn all_workflows() -> Vec<(String, String)> {
    let names = workflow_names();
    decided_set(WORKFLOW_DIR, &names).unwrap();
    names
        .iter()
        .map(|name| {
            let path = format!("{WORKFLOW_DIR}/{name}");
            let text = repo(&path);
            (path, text)
        })
        .collect()
}

fn need(ok: bool, file: &str, rule: impl std::fmt::Display) -> Checked {
    if ok {
        Ok(())
    } else {
        Err(format!("{file}: {rule}"))
    }
}

fn has(file: &str, text: &str, needle: &str) -> Checked {
    need(text.contains(needle), file, format!("no `{needle}`"))
}

fn lacks(file: &str, text: &str, needle: &str) -> Checked {
    need(!text.contains(needle), file, format!("holds `{needle}`"))
}

fn index_of(file: &str, text: &str, needle: &str) -> Result<usize, String> {
    text.find(needle)
        .ok_or_else(|| format!("{file}: no `{needle}`"))
}

fn load(file: &str, text: &str) -> Result<Yaml, String> {
    read(text).map_err(|e| format!("{file}: {e}"))
}

fn at<'a>(file: &str, node: &'a Yaml, path: &str) -> Result<&'a Yaml, String> {
    path.split('.')
        .try_fold(node, |node, key| node.get(key))
        .ok_or_else(|| format!("{file}: nothing at `{path}`"))
}

fn text_at<'a>(file: &str, node: &'a Yaml, path: &str) -> Result<&'a str, String> {
    at(file, node, path)?
        .str()
        .ok_or_else(|| format!("{file}: no text at `{path}`"))
}

fn seq_at<'a>(file: &str, node: &'a Yaml, path: &str) -> Result<&'a [Yaml], String> {
    at(file, node, path)?
        .seq()
        .ok_or_else(|| format!("{file}: no list at `{path}`"))
}

fn map_at<'a>(file: &str, node: &'a Yaml, path: &str) -> Result<&'a [(String, Yaml)], String> {
    at(file, node, path)?
        .map()
        .ok_or_else(|| format!("{file}: no mapping at `{path}`"))
}

fn s(text: &str) -> Yaml {
    Yaml::Str(text.to_string())
}

fn list(items: &[&str]) -> Yaml {
    Yaml::Seq(items.iter().map(|item| s(item)).collect())
}

fn is(file: &str, node: &Yaml, path: &str, want: &Yaml) -> Checked {
    let found = at(file, node, path)?;
    need(
        found == want,
        file,
        format!("`{path}` is {found:?}, not {want:?}"),
    )
}

fn is_text(file: &str, node: &Yaml, path: &str, want: &str) -> Checked {
    is(file, node, path, &s(want))
}

/// The mapping at `path` holds exactly these entries, in any order.
fn is_map(file: &str, node: &Yaml, path: &str, want: &[(&str, Yaml)]) -> Checked {
    let found = map_at(file, node, path)?;
    let same = found.len() == want.len()
        && want
            .iter()
            .all(|(key, value)| found.iter().any(|(k, v)| k == key && v == value));
    need(
        same,
        file,
        format!("`{path}` is {found:?}, not exactly {want:?}"),
    )
}

fn keys_are(file: &str, node: &Yaml, path: &str, want: &[&str]) -> Checked {
    let found: BTreeSet<&str> = map_at(file, node, path)?
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    let want: BTreeSet<&str> = want.iter().copied().collect();
    need(
        found == want,
        file,
        format!("`{path}` has the keys {found:?}, not {want:?}"),
    )
}

/// The steps of a job; none when it calls another workflow.
fn job_steps<'a>(file: &str, job: &'a Yaml) -> Result<&'a [Yaml], String> {
    match job.get("steps") {
        None => Ok(&[]),
        Some(steps) => steps
            .seq()
            .ok_or_else(|| format!("{file}: `steps` is not a list")),
    }
}

/// The one step with this name and its place.
fn step<'a>(file: &str, steps: &'a [Yaml], name: &str) -> Result<(usize, &'a Yaml), String> {
    let found: Vec<(usize, &Yaml)> = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| step.get("name").and_then(Yaml::str) == Some(name))
        .collect();
    match found[..] {
        [one] => Ok(one),
        _ => Err(format!("{file}: {} steps named `{name}`", found.len())),
    }
}

fn run_of<'a>(file: &str, step: &'a Yaml) -> Result<&'a str, String> {
    text_at(file, step, "run")
}

fn uses_of(step: &Yaml) -> &str {
    step.get("uses").and_then(Yaml::str).unwrap_or("")
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `<action>@<40 hex>`.
fn pinned_to_sha(uses: &str, action: &str) -> bool {
    uses.strip_prefix(action)
        .and_then(|rest| rest.strip_prefix('@'))
        .is_some_and(|sha| is_hex(sha, 40))
}

// ---- judging broken copies ----

/// `text` with every `from` replaced; a `from` that is not there fails the test, so no case
/// judges an unchanged copy.
fn broken(text: &str, from: &str, to: &str) -> String {
    let out = text.replace(from, to);
    assert_ne!(out, text, "no `{from}` to break");
    out
}

fn refused(result: Checked, file: &str, why: &str) {
    match result {
        Ok(()) => panic!("{file}: passed although `{why}` should refuse it"),
        Err(error) => assert!(
            error.starts_with(&format!("{file}: ")) && error.contains(why),
            "expected {file} refused for `{why}`: {error}"
        ),
    }
}

/// The rule accepts the file and refuses each `(from, to, why)` copy of it.
fn holds(
    file: &str,
    text: &str,
    rule: impl Fn(&str, &str) -> Checked,
    cases: &[(&str, &str, &str)],
) {
    rule(file, text).unwrap();
    for (from, to, why) in cases {
        refused(rule(file, &broken(text, from, to)), file, why);
    }
}

// ---- the workflow set, permissions, actions ----

fn decided_set(dir: &str, names: &[String]) -> Checked {
    need(
        names == WORKFLOWS,
        dir,
        format!("holds {names:?}, not the decided workflows"),
    )
}

#[test]
fn workflow_set_is_exactly_the_decided_workflows() {
    let names = workflow_names();
    decided_set(WORKFLOW_DIR, &names).unwrap();
    let mut extra = names.clone();
    extra.push("zz.yaml".to_string());
    refused(
        decided_set(WORKFLOW_DIR, &extra),
        WORKFLOW_DIR,
        "not the decided",
    );
    refused(
        decided_set(WORKFLOW_DIR, &names[1..]),
        WORKFLOW_DIR,
        "not the decided",
    );
}

fn least_privilege(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    is_map(file, &flow, "permissions", &[("contents", s("read"))])?;
    let name = file.rsplit('/').next().unwrap_or(file);
    for (job_id, job) in map_at(file, &flow, "jobs")? {
        let permissions = job.get("permissions").and_then(Yaml::map).ok_or_else(|| {
            format!("{file}: job `{job_id}` states no permissions mapping of its own")
        })?;
        let writes: BTreeSet<&str> = permissions
            .iter()
            .filter(|(_, v)| v.str() == Some("write"))
            .map(|(k, _)| k.as_str())
            .collect();
        let allowed: BTreeSet<&str> = ALLOWED_WRITES
            .iter()
            .filter(|(f, j, _)| *f == name && j == job_id)
            .map(|(_, _, scope)| *scope)
            .collect();
        need(
            writes == allowed,
            file,
            format!("job `{job_id}` writes {writes:?}, allowed {allowed:?}"),
        )?;
    }
    Ok(())
}

#[test]
fn permissions_are_least_privilege() {
    for (file, text) in all_workflows() {
        least_privilege(&file, &text).unwrap();
    }
    holds(
        AUDIT_GATE,
        &repo(AUDIT_GATE),
        least_privilege,
        &[
            (
                "permissions:\n  contents: read\n\nconcurrency",
                "permissions:\n  contents: write\n\nconcurrency",
                "`permissions`",
            ),
            (
                "      issues: read\n",
                "      issues: write\n",
                "job `audit-gate` writes",
            ),
            (
                "      statuses: write\n",
                "      statuses: read\n",
                "job `audit-gate` writes",
            ),
            (
                "    permissions:\n",
                "    allowances:\n",
                "no permissions mapping",
            ),
        ],
    );
}

fn actions_pinned(file: &str, text: &str) -> Checked {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-');
    let flow = load(file, text)?;
    for (job_id, job) in map_at(file, &flow, "jobs")? {
        for step in job_steps(file, job)? {
            if step.get("uses").is_none() {
                continue;
            }
            let uses = text_at(file, step, "uses")?;
            let pinned = uses.split_once('@').is_some_and(|(action, sha)| {
                action.split_once('/').is_some_and(|(owner, rest)| {
                    !owner.is_empty()
                        && owner.chars().all(word)
                        && !rest.is_empty()
                        && rest.chars().all(|c| word(c) || c == '/')
                }) && is_hex(sha, 40)
            });
            need(
                pinned,
                file,
                format!("job `{job_id}` uses `{uses}`, not a commit SHA"),
            )?;
        }
    }
    Ok(())
}

#[test]
fn every_action_is_pinned_to_a_commit_sha() {
    for (file, text) in all_workflows() {
        actions_pinned(&file, &text).unwrap();
    }
    holds(
        AUDIT_GATE,
        &repo(AUDIT_GATE),
        actions_pinned,
        &[
            (
                "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                "actions/checkout@v7",
                "not a commit SHA",
            ),
            (
                "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0",
                "rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0",
                "not a commit SHA",
            ),
        ],
    );
}

fn check_set_runs_nextest_and_doc_tests(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    // SPEC-20261210-drop-python-check-step REQ-8: the test step reads the optional
    // `MOAI_LOCAL_CHECK_TEST_FILTER` (CI sets it on the non-macOS runners), so the line opens
    // with a double-quoted script and the pins below stop before the filter expansion.
    for start in [
        "step heavy test bash -c \"RUST_MIN_STACK=8388608 cargo nextest run --offline --locked --no-fail-fast ",
        "step heavy doctest bash -c 'RUST_MIN_STACK=8388608 cargo test --offline --locked --doc ",
    ] {
        need(
            text.lines().any(|line| line.trim_start().starts_with(start)),
            file,
            format!("no step line `{start}`"),
        )?;
    }
    lacks(file, text, "cargo test --offline --locked 2>&1")
}

#[test]
fn rc_ci_runs_tests_with_pinned_nextest_and_doc_tests_separately() {
    holds(
        LOCAL_CHECK,
        &repo(LOCAL_CHECK),
        check_set_runs_nextest_and_doc_tests,
        &[
            (
                "step heavy test bash",
                "echo step heavy test bash",
                "no step line `step heavy test",
            ),
            (
                "step heavy doctest bash",
                "# step heavy doctest bash",
                "no step line `step heavy doctest",
            ),
            (
                "step light fetch cargo fetch --locked",
                "step light fetch cargo test --offline --locked 2>&1",
                "holds `cargo test --offline --locked 2>&1`",
            ),
        ],
    );
}

/// The check set script runs the whole check set a release run and a local check rely on.
fn check_set_script_runs_the_commands(file: &str, text: &str) -> Checked {
    let script = &file_text(file, text)?;
    for command in [
        "cargo test --offline --locked",
        "cargo clippy --offline --locked --all-targets -- -D warnings",
        "cargo fmt --check",
        "git diff --check",
        "GITHUB_STEP_SUMMARY",
    ] {
        has(file, script, command)?;
    }
    Ok(())
}

#[test]
fn rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch() {
    let script = repo(LOCAL_CHECK);
    check_set_script_runs_the_commands(LOCAL_CHECK, &script).unwrap();
    for (command, other) in [
        ("cargo test --offline --locked", "cargo test"),
        (
            "cargo clippy --offline --locked --all-targets -- -D warnings",
            "cargo clippy",
        ),
        ("cargo fmt --check", "cargo fmt"),
        ("git diff --check", "git diff"),
        ("GITHUB_STEP_SUMMARY", "STEP_SUMMARY_FILE"),
    ] {
        let without = broken(&script, command, other);
        refused(
            check_set_script_runs_the_commands(LOCAL_CHECK, &without),
            LOCAL_CHECK,
            &format!("no `{command}`"),
        );
    }
}

// SPEC-20261210-drop-python-check-step REQ-1, REQ-6: the unittest step is gone from the check
// set, so the rule that used to require it now refuses it — no step may run the leftover
// tests/*.py or any other `python3` command.
fn check_set_runs_no_python_tests(file: &str, text: &str) -> Checked {
    let script = &file_text(file, text)?;
    lacks(file, script, "unittest discover")
}

#[test]
fn rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch_pinned_text() {
    let script = repo(LOCAL_CHECK);
    check_set_runs_no_python_tests(LOCAL_CHECK, &script).unwrap();
    let with = broken(
        &script,
        "step light diff-check",
        "step python unittest bash -c 'python3 -m unittest discover -v -s tests -p '*_test.py'\nstep light diff-check",
    );
    refused(
        check_set_runs_no_python_tests(LOCAL_CHECK, &with),
        LOCAL_CHECK,
        "holds `unittest discover",
    );
}

// ---- audit gate ----

/// `reference_text` is `candidate-target.yml`: every action the gate uses is one it pins too.
fn audit_gate_is_read_only(file: &str, text: &str, reference_text: &str) -> Checked {
    let text = &file_text(file, text)?;
    lacks(file, text, "pull_request_target:")?;
    let flow = load(file, text)?;
    keys_are(file, &flow, "on", &["pull_request"])?;
    is(file, &flow, "on.pull_request.branches", &list(&["main"]))?;
    is_map(file, &flow, "permissions", &[("contents", s("read"))])?;
    let jobs = map_at(file, &flow, "jobs")?;
    need(jobs.len() == 1, file, "not exactly one job")?;
    let job = &jobs[0].1;
    is_map(
        file,
        job,
        "permissions",
        &[
            ("contents", s("read")),
            ("pull-requests", s("read")),
            ("issues", s("read")),
            ("statuses", s("write")),
        ],
    )?;
    let reference = load(CANDIDATE_TARGET, reference_text)?;
    let mut reference_uses = BTreeSet::new();
    for (_, job) in map_at(CANDIDATE_TARGET, &reference, "jobs")? {
        for step in job_steps(CANDIDATE_TARGET, job)? {
            reference_uses.extend(step.get("uses").and_then(Yaml::str));
        }
    }
    let steps = seq_at(file, job, "steps")?;
    let uses: Vec<&str> = steps
        .iter()
        .filter(|step| step.get("uses").is_some())
        .map(uses_of)
        .collect();
    need(
        !uses.is_empty() && uses.iter().all(|u| reference_uses.contains(u)),
        file,
        format!("uses an action candidate-target.yml does not use: {uses:?}"),
    )?;
    let checkouts: Vec<&Yaml> = steps
        .iter()
        .filter(|step| uses_of(step).starts_with("actions/checkout@"))
        .collect();
    need(checkouts.len() == 1, file, "not exactly one checkout")?;
    is_map(
        file,
        checkouts[0],
        "with",
        &[
            ("ref", s(BASE_SHA)),
            ("persist-credentials", Yaml::Bool(false)),
        ],
    )?;
    let mut gates = Vec::new();
    for step in steps {
        if step.get("run").is_none() {
            continue;
        }
        let run = run_of(file, step)?;
        need(
            !run.contains("${{"),
            file,
            "an expression inside a run script",
        )?;
        if run.contains("audit-gate") {
            gates.push((step, run));
        }
    }
    need(gates.len() == 1, file, "not exactly one gate step")?;
    let (gate, run) = gates[0];
    // The step posts the moai/audit status itself from the gate's answer.
    lacks(file, run, "--require-pass")?;
    for needle in ["statuses/$PR_HEAD", "-f state=", "moai/audit"] {
        has(file, run, needle)?;
    }
    is_text(file, gate, "env.GH_TOKEN", "${{ github.token }}")
}

#[test]
fn audit_gate_reads_verdicts_with_a_read_only_token() {
    let reference = repo(CANDIDATE_TARGET);
    holds(
        AUDIT_GATE,
        &repo(AUDIT_GATE),
        |file, text| audit_gate_is_read_only(file, text, &reference),
        &[
            (
                "  pull_request:\n",
                "  pull_request_target:\n",
                "holds `pull_request_target:`",
            ),
            ("on:\n", "on:\n  push:\n", "`on` has the keys"),
            (
                "branches: [main]",
                "branches: [v4]",
                "`on.pull_request.branches`",
            ),
            (
                "permissions:\n  contents: read\n\nconcurrency",
                "permissions:\n  contents: read\n  issues: read\n\nconcurrency",
                "`permissions`",
            ),
            (
                "jobs:\n",
                "jobs:\n  other:\n    runs-on: x\n",
                "not exactly one job",
            ),
            (
                "      statuses: write\n",
                "      statuses: write\n      checks: read\n",
                "`permissions`",
            ),
            (
                "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0",
                "Swatinem/rust-cache@0000000000000000000000000000000000000000",
                "an action candidate-target.yml does not use",
            ),
            (
                "      - name: Toolchain",
                "      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1\n      - name: Toolchain",
                "not exactly one checkout",
            ),
            (
                "          persist-credentials: false\n",
                "          persist-credentials: true\n",
                "`with`",
            ),
            (
                "run: cargo build --locked --bin moai\n",
                "run: cargo build --locked --bin ${{ github.ref }}\n",
                "an expression inside a run script",
            ),
            (
                "rustc -V\n",
                "rustc -V # audit-gate\n",
                "not exactly one gate step",
            ),
            (
                "--repo \"$REPO\" \\",
                "--repo \"$REPO\" --require-pass \\",
                "holds `--require-pass`",
            ),
            ("statuses/$PR_HEAD", "statuses/$HEAD", "no `statuses/$PR_HEAD`"),
            ("-f state=", "-f status=", "no `-f state=`"),
            ("moai/audit", "moai/gate", "no `moai/audit`"),
            (
                "GH_TOKEN: ${{ github.token }}",
                "GH_TOKEN: ${{ github.other }}",
                "`env.GH_TOKEN`",
            ),
        ],
    );
}

// ---- label sync and platforms ----

fn label_sync_is_a_dry_run(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let flow = load(file, text)?;
    is(
        file,
        &flow,
        "on.workflow_dispatch.inputs.apply.default",
        &Yaml::Bool(false),
    )?;
    need(
        text_at(file, &flow, "jobs.apply.if")?.contains("workflow_dispatch"),
        file,
        "the apply job runs outside workflow_dispatch",
    )?;
    has(file, text, ".github/moai/labels.yml")?;
    // No label edit and no delete.
    for needle in ["gh label delete", "gh label edit", "--force"] {
        lacks(file, text, needle)?;
    }
    Ok(())
}

#[test]
fn label_sync_is_a_dry_run_unless_applied_by_hand() {
    holds(
        LABEL_SYNC,
        &repo(LABEL_SYNC),
        label_sync_is_a_dry_run,
        &[
            (
                "default: false",
                "default: true",
                "`on.workflow_dispatch.inputs.apply.default`",
            ),
            (
                "if: github.event_name == 'workflow_dispatch' && inputs.apply &&",
                "if: inputs.apply &&",
                "outside workflow_dispatch",
            ),
            (
                ".github/moai/labels.yml",
                "labels.yml",
                "no `.github/moai/labels.yml`",
            ),
            (
                "gh label create",
                "gh label delete",
                "holds `gh label delete`",
            ),
            ("gh label create", "gh label edit", "holds `gh label edit`"),
            (
                "gh label create",
                "gh label create --force",
                "holds `--force`",
            ),
        ],
    );
}

fn no_dropped_platform(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    for gone in [
        "macos-15-intel",
        "macos-x86_64",
        "x86_64-apple-darwin",
        "ubuntu-24.04-arm",
        "linux-arm64",
        "aarch64-unknown-linux-gnu",
    ] {
        lacks(file, text, gone)?;
    }
    Ok(())
}

/// `text` is `release.yml`, which names the three supported platforms.
fn supported_platforms_named(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    for kept in ["linux-x86_64", "macos-arm64", "windows-2025"] {
        has(file, text, kept)?;
    }
    Ok(())
}

#[test]
fn no_workflow_names_a_dropped_platform() {
    for (file, text) in all_workflows() {
        no_dropped_platform(&file, &text).unwrap();
    }
    let release = repo(RELEASE);
    for gone in [
        "macos-15-intel",
        "macos-x86_64",
        "x86_64-apple-darwin",
        "ubuntu-24.04-arm",
        "linux-arm64",
        "aarch64-unknown-linux-gnu",
    ] {
        refused(
            no_dropped_platform(RELEASE, &format!("{release}# {gone}\n")),
            RELEASE,
            &format!("holds `{gone}`"),
        );
    }
    holds(
        RELEASE,
        &release,
        supported_platforms_named,
        &[
            ("linux-x86_64", "linux", "no `linux-x86_64`"),
            ("macos-arm64", "macos", "no `macos-arm64`"),
            ("windows-2025", "windows", "no `windows-2025`"),
        ],
    );
}

// ---- the reusable target check ----

fn no_concurrency(file: &str, flow: &Yaml) -> Checked {
    need(flow.get("concurrency").is_none(), file, "has concurrency")?;
    for (job_id, job) in map_at(file, flow, "jobs")? {
        need(
            job.get("concurrency").is_none(),
            file,
            format!("job `{job_id}` has concurrency"),
        )?;
    }
    Ok(())
}

fn candidate_target_is_only_called(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    keys_are(file, &flow, "on", &["workflow_call"])?;
    no_concurrency(file, &flow)
}

#[test]
fn candidate_target_is_started_only_by_a_call() {
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        candidate_target_is_only_called,
        &[
            ("on:\n", "on:\n  push:\n", "`on` has the keys"),
            ("jobs:\n", "concurrency: x\n\njobs:\n", "has concurrency"),
        ],
    );
}

fn values_reach_scripts_through_env(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    for (job_id, job) in map_at(file, &flow, "jobs")? {
        for step in job_steps(file, job)? {
            if step.get("run").is_some() {
                need(
                    !run_of(file, step)?.contains("${{"),
                    file,
                    format!("job `{job_id}`: an expression inside a run script"),
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn candidate_values_reach_scripts_through_env_only() {
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        values_reach_scripts_through_env,
        &[(
            "echo \"candidate commit: $head\"",
            "echo \"${{ github.ref_name }}\"",
            "an expression inside a run script",
        )],
    );
}

/// The name of the reusable job: `check` for the one default leg, so a caller still reports
/// `<caller job name> / check`, and `check <leg>` for a bucket or the rest leg
/// (SPEC-20261212-release-ci-time).
const CHECK_JOB_NAME: &str =
    "${{ matrix.leg == 'all' && 'check' || format('check {0}', matrix.leg) }}";

fn reusable_job_is_named_check(file: &str, text: &str) -> Checked {
    is_text(file, &load(file, text)?, "jobs.check.name", CHECK_JOB_NAME)
}

#[test]
fn candidate_check_names_are_the_ones_the_tip_gate_ignores() {
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        reusable_job_is_named_check,
        &[
            (
                "    name: ${{ matrix.leg == 'all' && 'check' || format('check {0}', matrix.leg) }}\n",
                "    name: test\n",
                "`jobs.check.name`",
            ),
            (
                "&& 'check' ||",
                "&& 'test' ||",
                "`jobs.check.name`",
            ),
        ],
    );
}

/// The verdict command judges exactly the targets the workflow runs.
#[test]
fn candidate_summary_command_judges_the_same_three_targets() {
    assert_eq!(
        moai_cli::gate_candidate_summary::TARGETS,
        TARGETS.map(|(target, _)| target)
    );
}

fn target_checks_out_the_pinned_commit(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let flow = load(file, text)?;
    let job = at(file, &flow, "jobs.check")?;
    let steps = seq_at(file, job, "steps")?;
    let checkout = steps
        .first()
        .ok_or_else(|| format!("{file}: job `check` has no step"))?;
    need(
        pinned_to_sha(uses_of(checkout), "actions/checkout"),
        file,
        "the first step is not the pinned checkout",
    )?;
    is_map(
        file,
        checkout,
        "with",
        &[
            ("ref", s("${{ inputs.sha }}")),
            ("persist-credentials", Yaml::Bool(false)),
            ("fetch-depth", Yaml::Int(0)),
        ],
    )?;
    let named = |name: &str| step(file, steps, name).map(|(_, step)| step);
    let pinned = named("Checked out the pinned commit")?;
    is_map(file, pinned, "env", &[("PINNED", s("${{ inputs.sha }}"))])?;
    has(file, run_of(file, pinned)?, "[ \"$head\" != \"$PINNED\" ]")?;
    is(
        file,
        named("Dependency cache")?,
        "with.save-if",
        &Yaml::Bool(false),
    )?;
    let check_set = run_of(file, named("Check set")?)?;
    has(file, check_set, "LOCAL_CHECK_MODE=in-place")?;
    has(file, check_set, "bash tools/local_check.sh")?;
    // No skip list: a test that cannot run on a target fails by name.
    let filtered = text.lines().any(|line| {
        line.split_once("nextest run")
            .is_some_and(|(_, rest)| rest.contains(" -E "))
    });
    need(
        !filtered && !text.contains("--skip") && !text.contains("--filter-expr"),
        file,
        "skips or filters tests",
    )?;
    for name in ["Record result", "Tests ran"] {
        is_text(file, named(name)?, "if", "${{ always() }}")?;
    }
    need(
        steps
            .last()
            .and_then(|step| step.get("name"))
            .and_then(Yaml::str)
            == Some("Tests ran"),
        file,
        "`Tests ran` is not the last step",
    )?;
    has(
        file,
        run_of(file, named("Tests ran")?)?,
        "compiling is not a pass",
    )?;
    let names = ["sha", "tests_run", "tests_passed", "tests_skipped"];
    keys_are(file, job, "outputs", &names)?;
    keys_are(file, &flow, "on.workflow_call.outputs", &names)
}

#[test]
fn candidate_target_checks_out_the_pinned_commit_and_counts_the_tests() {
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        target_checks_out_the_pinned_commit,
        &[
            (
                "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                "actions/checkout@v7",
                "not the pinned checkout",
            ),
            ("fetch-depth: 0", "fetch-depth: 1", "`with`"),
            (
                "PINNED: ${{ inputs.sha }}",
                "PINNED: ${{ github.sha }}",
                "`env`",
            ),
            ("[ \"$head\" != \"$PINNED\" ]", "false", "no `[ \"$head\""),
            ("save-if: false", "save-if: true", "`with.save-if`"),
            (
                "LOCAL_CHECK_MODE=in-place",
                "LOCAL_CHECK_MODE=candidate",
                "no `LOCAL_CHECK_MODE=in-place`",
            ),
            (
                "bash tools/local_check.sh",
                "bash other.sh",
                "no `bash tools/local_check.sh`",
            ),
            (
                "cargo nextest --version",
                "cargo test -- --skip slow",
                "skips or filters",
            ),
            (
                "cargo nextest --version",
                "cargo nextest list --filter-expr x",
                "skips or filters",
            ),
            (
                "cargo nextest --version",
                "cargo nextest run --locked -E 'all()'",
                "skips or filters",
            ),
            (
                "        id: record\n        if: ${{ always() }}",
                "        id: record\n        if: ${{ success() }}",
                "`if`",
            ),
            (
                "      - name: Tests ran\n        if: ${{ always() }}",
                "      - name: Tests ran\n        if: ${{ success() }}",
                "`if`",
            ),
            (
                "      # Compiling is not a pass",
                "      - name: Tests ran\n        run: x\n      # Compiling is not a pass",
                "2 steps named `Tests ran`",
            ),
            (
                "compiling is not a pass",
                "nothing ran",
                "no `compiling is not a pass`",
            ),
            (
                "      tests_skipped: ${{ steps.record.outputs.tests_skipped }}\n",
                "",
                "`outputs` has the keys",
            ),
            (
                "      sha:\n        description: The commit this target",
                "      commit:\n        description: The commit this target",
                "`on.workflow_call.outputs` has the keys",
            ),
        ],
    );
    let text = repo(CANDIDATE_TARGET);
    refused(
        target_checks_out_the_pinned_commit(
            CANDIDATE_TARGET,
            &with_step_after_the_check_steps(&text, "      - name: After\n        run: true\n"),
        ),
        CANDIDATE_TARGET,
        "is not the last step",
    );
}

/// `text` with `added` put behind the last step of the `check` job and before the `tally` job
/// that follows it (SPEC-20261212-release-ci-time): where `Tests ran` must stay last.
fn with_step_after_the_check_steps(text: &str, added: &str) -> String {
    let marker = "\n  # The counts of every bucket of this target";
    assert_eq!(
        text.matches(marker).count(),
        1,
        "the tally job's comment is not in the text once"
    );
    text.replacen(marker, &format!("{added}{marker}"), 1)
}

// ---- the smoke step and the nextest version check (SPEC-20261207-release-smoke-nextest-pin) ----

/// The `Smoke` step sits between `Check set` and `Record result`, runs both areas on a debug
/// binary, fails the job when an area fails, cannot be skipped or ignored, and the nextest step
/// compares the installed version with the pinned one.
fn target_runs_the_smoke_step_and_pins_nextest(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check.steps")?;
    let (smoke_at, smoke) = step(file, steps, "Smoke")?;
    let (check_at, _) = step(file, steps, "Check set")?;
    let (record_at, _) = step(file, steps, "Record result")?;
    need(
        check_at < smoke_at && smoke_at < record_at,
        file,
        "the `Smoke` step is not between `Check set` and `Record result`",
    )?;
    is_text(file, smoke, "shell", "bash")?;
    need(
        smoke.get("if").is_none() && smoke.get("continue-on-error").is_none(),
        file,
        "the `Smoke` step is conditional",
    )?;
    let run = run_of(file, smoke)?;
    has(file, run, "cargo build --locked --bin moai")?;
    has(file, run, "for area in install update; do")?;
    has(file, run, "bash tools/smoke/run.sh \"$area\"")?;
    has(file, run, "GITHUB_STEP_SUMMARY")?;
    has(file, run, "exit \"$failed\"")?;
    let nextest = run_of(file, step(file, steps, NEXTEST_STEP)?.1)?;
    has(file, nextest, "cargo nextest --version")?;
    has(file, nextest, "cargo-nextest ${version}")?;
    has(file, nextest, "is expected, but the installed version is")
}

/// `text` with the `Smoke` step moved behind `Record result`, so the rule sees it out of place.
fn smoke_moved_after_record(text: &str) -> String {
    let start = text.find("      - name: Smoke\n").expect("the Smoke step");
    let end = text
        .find("      # What the commit and the tests really were")
        .expect("the comment before Record result");
    let block = &text[start..end];
    let rest = format!("{}{}", &text[..start], &text[end..]);
    let tail = rest
        .find("      # Compiling is not a pass")
        .expect("the comment before Tests ran");
    format!("{}{}{}", &rest[..tail], block, &rest[tail..])
}

#[test]
fn candidate_target_runs_the_smoke_step_after_the_check_set() {
    let text = repo(CANDIDATE_TARGET);
    holds(
        CANDIDATE_TARGET,
        &text,
        target_runs_the_smoke_step_and_pins_nextest,
        &[
            (
                "      - name: Smoke\n",
                "      - name: Smoked\n",
                "0 steps named `Smoke`",
            ),
            (
                "cargo build --locked --bin moai",
                "cargo build --locked",
                "no `cargo build --locked --bin moai`",
            ),
            (
                "for area in install update; do",
                "for area in install; do",
                "no `for area in install update; do`",
            ),
            (
                "bash tools/smoke/run.sh \"$area\"",
                "true",
                "no `bash tools/smoke/run.sh",
            ),
            (
                "GITHUB_STEP_SUMMARY",
                "GITHUB_OUTPUT",
                "no `GITHUB_STEP_SUMMARY`",
            ),
            ("exit \"$failed\"", "exit 0", "no `exit \"$failed\"`"),
            (
                "      - name: Smoke\n        shell: bash\n",
                "      - name: Smoke\n        shell: sh\n",
                "`shell` is",
            ),
        ],
    );
    refused(
        target_runs_the_smoke_step_and_pins_nextest(
            CANDIDATE_TARGET,
            &smoke_moved_after_record(&text),
        ),
        CANDIDATE_TARGET,
        "not between `Check set` and `Record result`",
    );
}

#[test]
fn candidate_target_smoke_cannot_be_skipped_or_ignored() {
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        target_runs_the_smoke_step_and_pins_nextest,
        &[
            (
                "      - name: Smoke\n",
                "      - name: Smoke\n        if: ${{ always() }}\n",
                "the `Smoke` step is conditional",
            ),
            (
                "      - name: Smoke\n",
                "      - name: Smoke\n        continue-on-error: true\n",
                "the `Smoke` step is conditional",
            ),
        ],
    );
}

#[test]
fn candidate_target_refuses_a_nextest_that_is_not_the_pinned_version() {
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        target_runs_the_smoke_step_and_pins_nextest,
        &[
            (
                "cargo-nextest ${version}",
                "cargo-nextest",
                "no `cargo-nextest ${version}`",
            ),
            (
                "is expected, but the installed version is",
                "is wrong",
                "no `is expected, but the installed version is`",
            ),
        ],
    );
}

/// Runs the step bodies as the runner does, with fake programs first on PATH.
#[cfg(unix)]
mod step_bodies {
    use super::*;
    use crate::common::CleanEnv;
    use std::os::unix::fs::PermissionsExt;

    /// The `run` text of the step with this name in the target workflow.
    fn body(name: &str) -> String {
        let text = file_text(CANDIDATE_TARGET, &repo(CANDIDATE_TARGET)).unwrap();
        let flow = load(CANDIDATE_TARGET, &text).unwrap();
        let steps = seq_at(CANDIDATE_TARGET, &flow, "jobs.check.steps").unwrap();
        run_of(
            CANDIDATE_TARGET,
            step(CANDIDATE_TARGET, steps, name).unwrap().1,
        )
        .unwrap()
        .to_string()
    }

    fn write_script(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Runs `script` in `work` under `bash --noprofile --norc -eo pipefail`, the `shell: bash`
    /// of the runner, with `work/fakes` ahead of the system programs. Answers the exit code
    /// and the standard error.
    fn run(work: &Path, script: &str, env: &[(&str, &str)]) -> (i32, String) {
        let path = format!("{}/fakes:/usr/bin:/bin", work.display());
        let mut command = Command::new("bash");
        command
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script])
            .current_dir(work)
            .clean_env()
            .env("PATH", path)
            .env("HOME", work)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in env {
            command.env(key, value);
        }
        let out = command.output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn lines(path: &Path) -> Vec<String> {
        fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// One run of the `Smoke` body where the fake harness fails for `failing` (or for none).
    fn smoke(failing: &str) -> (i32, Vec<String>, Vec<String>) {
        let work = TempDir::new().unwrap();
        let calls = work.path().join("calls.log");
        let summary = work.path().join("summary.md");
        write_script(
            &work.path().join("fakes/cargo"),
            "#!/bin/sh\necho \"cargo $*\" >> \"$CALLS\"\n",
        );
        write_script(
            &work.path().join("tools/smoke/run.sh"),
            "#!/bin/sh\necho \"$1\" >> \"$CALLS\"\n\
             if [ \"$1\" = \"$FAILING\" ]; then echo \"smoke: $1 fail steps=1\"; exit 1; fi\n\
             echo \"smoke: $1 pass steps=1\"\n",
        );
        let (code, _) = run(
            work.path(),
            &body("Smoke"),
            &[
                ("CALLS", calls.to_str().unwrap()),
                ("FAILING", failing),
                ("GITHUB_STEP_SUMMARY", summary.to_str().unwrap()),
                // The leg step names the one leg of a target that runs the harness
                // (SPEC-20261212-release-ci-time); this run is that leg.
                ("SMOKE", "true"),
            ],
        );
        (code, lines(&calls), lines(&summary))
    }

    /// Any other leg of the target runs nothing of the harness and ends 0.
    #[test]
    fn the_smoke_step_does_nothing_in_a_leg_that_does_not_own_it() {
        let work = TempDir::new().unwrap();
        let calls = work.path().join("calls.log");
        write_script(
            &work.path().join("fakes/cargo"),
            "#!/bin/sh\necho \"cargo $*\" >> \"$CALLS\"\n",
        );
        for value in ["false", ""] {
            let (code, _) = run(
                work.path(),
                &body("Smoke"),
                &[("CALLS", calls.to_str().unwrap()), ("SMOKE", value)],
            );
            assert_eq!(code, 0, "SMOKE={value:?}");
            assert!(
                lines(&calls).is_empty(),
                "SMOKE={value:?}: {:?}",
                lines(&calls)
            );
        }
    }

    #[test]
    fn the_smoke_step_runs_both_areas_and_fails_when_one_fails() {
        let (code, calls, summary) = smoke("none");
        assert_eq!(code, 0, "{calls:?}");
        assert_eq!(
            calls,
            ["cargo build --locked --bin moai", "install", "update"]
        );
        assert_eq!(summary.len(), 2, "{summary:?}");
        assert!(
            summary[0].contains("smoke install: exit 0")
                && summary[1].contains("smoke update: exit 0"),
            "{summary:?}"
        );
        for failing in ["install", "update"] {
            let (code, calls, summary) = smoke(failing);
            assert_eq!(code, 1, "{failing} failed but the step passed");
            assert_eq!(
                calls,
                ["cargo build --locked --bin moai", "install", "update"],
                "{failing} failed and the other area did not run"
            );
            assert!(
                summary
                    .iter()
                    .any(|line| line.contains(&format!("smoke {failing}: exit 1"))),
                "{summary:?}"
            );
        }
    }

    /// One run of the nextest step body with a fake download and a fake `cargo` that answers
    /// `reported` as its version.
    fn nextest(reported: &str) -> (i32, String) {
        let work = TempDir::new().unwrap();
        write_script(
            &work.path().join("fakes/curl"),
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do if [ \"$1\" = -o ]; then : > \"$2\"; fi; shift; done\n",
        );
        write_script(
            &work.path().join("fakes/sha256sum"),
            "#!/bin/sh\necho \"$SUM  $1\"\n",
        );
        write_script(&work.path().join("fakes/tar"), "#!/bin/sh\nexit 0\n");
        write_script(
            &work.path().join("fakes/cargo"),
            "#!/bin/sh\nprintf '%s\\n' \"$REPORTED\"\n",
        );
        run(
            work.path(),
            &body(NEXTEST_STEP),
            &[
                ("RUNNER_OS", "Linux"),
                ("RUNNER_TEMP", work.path().to_str().unwrap()),
                ("ASSET", "x86_64-unknown-linux-gnu"),
                ("SUM", "abc"),
                ("REPORTED", reported),
            ],
        )
    }

    #[test]
    fn the_nextest_step_fails_for_any_version_but_the_pinned_one() {
        let (code, err) = nextest("cargo-nextest 0.9.151 (0123456 2026-01-01)");
        assert_eq!(code, 0, "{err}");
        let (code, err) = nextest("cargo-nextest 0.9.151");
        assert_eq!(code, 0, "{err}");
        for other in [
            "cargo-nextest 0.9.150 (0123456 2026-01-01)",
            "cargo-nextest 0.9.1510 (0123456 2026-01-01)",
            "cargo-nextest 1.9.151",
            "",
        ] {
            let (code, err) = nextest(other);
            assert_eq!(code, 1, "{other:?} passed: {err}");
            assert!(
                err.contains("0.9.151") && err.contains("is expected"),
                "{other:?}: the message names no versions: {err}"
            );
        }
    }
}

fn windows_tools_are_checksummed_first(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check.steps")?;
    let ripgrep = run_of(file, step(file, steps, "Install and verify ripgrep")?.1)?;
    has(
        file,
        ripgrep,
        "d0f534024c42afd6cb4d38907c25cd2b249b79bbe6cc1dbee8e3e37c2b6e25a1",
    )?;
    need(
        index_of(file, ripgrep, "\"$actual\" != \"$sum\"")?
            < index_of(file, ripgrep, "tar.exe -xf")?,
        file,
        "ripgrep is unpacked before its checksum is compared",
    )?;
    let nextest = run_of(file, step(file, steps, NEXTEST_STEP)?.1)?;
    need(
        index_of(file, nextest, "\"$actual\" != \"$SUM\"")? < index_of(file, nextest, "tar xzf")?,
        file,
        "nextest is unpacked before its checksum is compared",
    )
}

#[test]
fn candidate_windows_tools_are_checksummed_before_they_are_unpacked() {
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        windows_tools_are_checksummed_first,
        &[
            (
                "d0f534024c42afd6cb4d38907c25cd2b249b79bbe6cc1dbee8e3e37c2b6e25a1",
                "0000",
                "no `d0f534",
            ),
            (
                "actual=\"$(sha256sum \"${work}/archive.zip\"",
                "/c/Windows/System32/tar.exe -xf early\n                actual=\"$(sha256sum \"${work}/archive.zip\"",
                "ripgrep is unpacked before",
            ),
            (
                "\"$actual\" != \"$sum\"",
                "1 = 0",
                "no `\"$actual\" != \"$sum\"`",
            ),
            (
                "version=0.9.151\n",
                "version=0.9.151\n          tar xzf early\n",
                "nextest is unpacked before",
            ),
            (
                "\"$actual\" != \"$SUM\"",
                "1 = 0",
                "no `\"$actual\" != \"$SUM\"`",
            ),
        ],
    );
}

fn no_release_secret_or_write(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let after = |key: &str, next: &str| {
        text.split(key)
            .skip(1)
            .any(|rest| rest.trim_start().starts_with(next))
    };
    need(
        !after("${{", "secrets.")
            && !after("secrets:", "inherit")
            && !text.contains("GITHUB_TOKEN")
            && !text.contains("id-token"),
        file,
        "reads a secret or a token",
    )?;
    let flow = load(file, text)?;
    is_map(file, &flow, "permissions", &[("contents", s("read"))])?;
    // The artifact steps the reusable check workflow holds: (job, the step).
    let mut artifact_steps: Vec<(&str, &Yaml)> = Vec::new();
    for (job_id, job) in map_at(file, &flow, "jobs")? {
        need(
            job.get("secrets").is_none(),
            file,
            format!("job `{job_id}` passes secrets"),
        )?;
        for step in job_steps(file, job)? {
            // The reusable check workflow keeps the counts of a test bucket as a one-day artifact
            // and reads them back in its tally job (SPEC-20261212-release-ci-time): those two
            // pinned uses are the only uploads and downloads it may hold, and what each does is
            // pinned below (SPEC-20261212-review-followups).
            let uses = uses_of(step);
            let uses = if file == CANDIDATE_TARGET && CHECK_ARTIFACT_USES.contains(&uses) {
                artifact_steps.push((job_id.as_str(), step));
                ""
            } else {
                uses
            };
            let words = format!(
                "{}{}",
                step.get("run").and_then(Yaml::str).unwrap_or(""),
                uses
            )
            .to_ascii_lowercase();
            for forbidden in [
                "gh release",
                "git tag",
                "git push",
                "upload-artifact",
                "download-artifact",
                "attest",
                "cargo publish",
                "npm publish",
                "docker push",
                "gh api",
                "gh pr",
                "gh issue",
            ] {
                need(
                    !words.contains(forbidden),
                    file,
                    format!("job `{job_id}`: a step holds `{forbidden}`"),
                )?;
            }
        }
    }
    if file == CANDIDATE_TARGET {
        let (uploads, downloads): (Vec<_>, Vec<_>) = artifact_steps
            .iter()
            .partition(|(_, step)| uses_of(step).starts_with("actions/upload-artifact@"));
        need(
            uploads.len() == 1 && downloads.len() == 1,
            file,
            format!(
                "{} uploads and {} downloads, not one of each",
                uploads.len(),
                downloads.len()
            ),
        )?;
        let (upload_job, upload) = uploads[0];
        let (download_job, download) = downloads[0];
        need(
            upload_job == "check" && download_job == "tally",
            file,
            format!("the upload is in job `{upload_job}` and the download in `{download_job}`, not `check` and `tally`"),
        )?;
        is_text(file, upload, "with.path", "bucket-record/")?;
        is(file, upload, "with.retention-days", &Yaml::Int(1))?;
        is_text(file, upload, "with.if-no-files-found", "error")?;
        is_text(file, download, "with.path", "records")?;
    }
    Ok(())
}

/// The two artifact actions the reusable check workflow may use, pinned to the commits their tags
/// name (upload-artifact v7.0.2, download-artifact v8.0.2, read with `gh api` on 2026-12-07).
const CHECK_ARTIFACT_USES: [&str; 2] = [
    "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9",
    "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333",
];

#[test]
fn candidate_path_has_no_release_publish_secret_or_write_scope() {
    let text = repo(CANDIDATE_TARGET);
    no_release_secret_or_write(CANDIDATE_TARGET, &text).unwrap();
    for added in [
        "# ${{ secrets.X }}",
        "# secrets: inherit",
        "# GITHUB_TOKEN",
        "# id-token",
    ] {
        refused(
            no_release_secret_or_write(CANDIDATE_TARGET, &format!("{text}{added}\n")),
            CANDIDATE_TARGET,
            "reads a secret or a token",
        );
    }
    let mut cases = vec![
        (
            "permissions:\n  contents: read\n\njobs".to_string(),
            "permissions:\n  contents: write\n\njobs".to_string(),
            "`permissions`".to_string(),
        ),
        (
            format!("    name: {CHECK_JOB_NAME}\n"),
            format!("    name: {CHECK_JOB_NAME}\n    secrets: all\n"),
            "passes secrets".to_string(),
        ),
        (
            "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1".to_string(),
            "actions/upload-artifact@3d3c42e5aac5ba805825da76410c181273ba90b1".to_string(),
            "holds `upload-artifact`".to_string(),
        ),
        // What the two allowed artifact steps do is pinned (SPEC-20261212-review-followups).
        (
            "path: bucket-record/".to_string(),
            "path: elsewhere/".to_string(),
            "`with.path` is Str(\"elsewhere/\")".to_string(),
        ),
        (
            "retention-days: 1".to_string(),
            "retention-days: 30".to_string(),
            "`with.retention-days` is Int(30)".to_string(),
        ),
        (
            "if-no-files-found: error".to_string(),
            "if-no-files-found: ignore".to_string(),
            "`with.if-no-files-found` is Str(\"ignore\")".to_string(),
        ),
        (
            "path: records".to_string(),
            "path: /tmp/records".to_string(),
            "`with.path` is Str(\"/tmp/records\")".to_string(),
        ),
        // A second upload in place of the download: two uploads and no download.
        (
            "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333".to_string(),
            "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9".to_string(),
            "2 uploads and 0 downloads".to_string(),
        ),
    ];
    for word in [
        "gh release",
        "GIT TAG",
        "git push",
        "download-artifact",
        "attest",
        "cargo publish",
        "npm publish",
        "docker push",
        "gh api",
        "gh pr",
        "gh issue",
    ] {
        cases.push((
            "echo \"candidate commit: $head\"".to_string(),
            format!("{word} x; echo \"candidate commit: $head\""),
            format!("holds `{}`", word.to_ascii_lowercase()),
        ));
    }
    let text = repo(CANDIDATE_TARGET);
    for (from, to, why) in &cases {
        refused(
            no_release_secret_or_write(CANDIDATE_TARGET, &broken(&text, from, to)),
            CANDIDATE_TARGET,
            why,
        );
    }
}

// ---- the manual windows check ----

/// The dispatch starts only by hand, with the read-only scope, and publishes nothing: the same
/// ban the release path holds, so the manual run leaves nothing behind.
fn windows_check_is_started_only_by_hand(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    keys_are(file, &flow, "on", &["workflow_dispatch"])?;
    no_release_secret_or_write(file, text)
}

/// The dispatch inputs are exactly the branch-or-commit to check out and the nextest filter.
fn windows_check_inputs_are_ref_and_filter(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    keys_are(
        file,
        &flow,
        "on.workflow_dispatch.inputs",
        &["filter", "ref"],
    )?;
    is(
        file,
        &flow,
        "on.workflow_dispatch.inputs.ref.required",
        &Yaml::Bool(true),
    )?;
    is_text(
        file,
        &flow,
        "on.workflow_dispatch.inputs.ref.type",
        "string",
    )?;
    is_text(
        file,
        &flow,
        "on.workflow_dispatch.inputs.filter.default",
        "",
    )?;
    is_text(
        file,
        &flow,
        "on.workflow_dispatch.inputs.filter.type",
        "string",
    )
}

/// One job: the pinned windows runner, its 90-minute limit, read-only permissions, bash and no
/// auto-cancel, so a newer dispatch never cancels an older run.
fn windows_check_job_shape(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    keys_are(file, &flow, "jobs", &["check"])?;
    is_text(file, &flow, "jobs.check.runs-on", "windows-2025")?;
    is(file, &flow, "jobs.check.timeout-minutes", &Yaml::Int(90))?;
    let job = at(file, &flow, "jobs.check")?;
    need(
        job.get("permissions").and_then(Yaml::map).is_some(),
        file,
        "job `check` states no permissions mapping of its own",
    )?;
    is_map(
        file,
        &flow,
        "jobs.check.permissions",
        &[("contents", s("read"))],
    )?;
    is_text(file, &flow, "jobs.check.defaults.run.shell", "bash")?;
    no_concurrency(file, &flow)
}

/// The job checks the dispatch's ref out first and refuses to build anything but that commit:
/// the input is resolved with `git rev-parse --verify` so a branch and a 40-hex compare equally.
fn windows_check_checks_out_the_input(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check.steps")?;
    let checkout = steps
        .first()
        .ok_or_else(|| format!("{file}: job `check` has no step"))?;
    need(
        pinned_to_sha(uses_of(checkout), "actions/checkout"),
        file,
        "the first step is not the pinned checkout",
    )?;
    is_map(
        file,
        checkout,
        "with",
        &[
            ("ref", s("${{ inputs.ref }}")),
            ("persist-credentials", Yaml::Bool(false)),
            ("fetch-depth", Yaml::Int(0)),
        ],
    )?;
    let pinned = step(file, steps, "Checked out the pinned commit")?.1;
    is_map(file, pinned, "env", &[("PINNED", s("${{ inputs.ref }}"))])?;
    let run = run_of(file, pinned)?;
    has(
        file,
        run,
        "git rev-parse --verify --quiet \"$PINNED^{commit}\"",
    )?;
    has(file, run, "[ \"$head\" != \"$pinned\" ]")?;
    has(file, run, "exit 1")
}

/// Every tool is the reviewed literal, its archive compared before it is unpacked, the toolchain
/// retried three times, and the dependency cache keeps saving on (D-3).
fn windows_check_installs_the_pinned_tools(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check.steps")?;
    let ripgrep = run_of(file, step(file, steps, "Install and verify ripgrep")?.1)?;
    has(
        file,
        ripgrep,
        "d0f534024c42afd6cb4d38907c25cd2b249b79bbe6cc1dbee8e3e37c2b6e25a1",
    )?;
    need(
        index_of(file, ripgrep, "\"$actual\" != \"$sum\"")?
            < index_of(file, ripgrep, "tar.exe -xf")?,
        file,
        "ripgrep is unpacked before its checksum is compared",
    )?;
    let toolchain = run_of(
        file,
        step(file, steps, "Toolchain (rust-toolchain.toml)")?.1,
    )?;
    has(file, toolchain, "for attempt in 1 2 3")?;
    has(file, toolchain, "rustup toolchain uninstall")?;
    is_text(
        file,
        step(file, steps, "Dependency cache")?.1,
        "uses",
        "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0",
    )?;
    // Repeated dispatches of the same branch read the cache again, so saving stays on: nothing
    // turns it off with `save-if` (D-3).
    need(!text.contains("save-if"), file, "holds `save-if` (D-3)")?;
    let nextest_step = step(file, steps, NEXTEST_STEP)?.1;
    is_text(file, nextest_step, "env.ASSET", "x86_64-pc-windows-msvc")?;
    is_text(
        file,
        nextest_step,
        "env.SUM",
        "e51bdb4b5883df48f335381b287378edb244318fac65ae0adaf6b9e69298246b",
    )?;
    let nextest = run_of(file, nextest_step)?;
    for needle in ["version=0.9.151", "cargo-nextest.exe"] {
        has(file, nextest, needle)?;
    }
    need(
        index_of(file, nextest, "\"$actual\" != \"$SUM\"")? < index_of(file, nextest, "tar xzf")?,
        file,
        "nextest is unpacked before its checksum is compared",
    )?;
    has(file, nextest, "cargo-nextest ${version}")?;
    has(file, nextest, "is expected, but the installed version is")
}

/// The job builds with the lockfile first, then runs nextest with the pinned prefix on both the
/// filtered and the unfiltered arm, failing on the step's own exit code.
fn windows_check_builds_then_runs_the_filtered_tests(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check.steps")?;
    let build = run_of(file, step(file, steps, "Build")?.1)?;
    has(file, build, "cargo build --locked")?;
    let check = run_of(file, step(file, steps, "Check set")?.1)?;
    let prefix = "RUST_MIN_STACK=8388608 cargo nextest run --offline --locked --no-fail-fast";
    let runs = check.matches(prefix).count();
    need(
        runs == 2,
        file,
        format!("{runs} runs of the pinned prefix, not 2"),
    )?;
    has(file, check, "[ -n \"$NEXTEST_FILTER\" ]")?;
    has(file, check, "-E \"$NEXTEST_FILTER\"")?;
    has(file, check, "exit \"${PIPESTATUS[0]}\"")?;
    // The record step reads what `tee` writes here; the log file name itself stays unpinned (D-6).
    has(file, check, "| tee ")
}

/// Whatever the check step did, the counts are recorded and the last step refuses a run where
/// compiling happened but not every test passed.
fn windows_check_counts_and_refuses_an_empty_run(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let job = at(file, &flow, "jobs.check")?;
    let steps = seq_at(file, job, "steps")?;
    for name in ["Record result", "Tests ran"] {
        is_text(file, step(file, steps, name)?.1, "if", "${{ always() }}")?;
    }
    need(
        steps
            .last()
            .and_then(|step| step.get("name"))
            .and_then(Yaml::str)
            == Some("Tests ran"),
        file,
        "`Tests ran` is not the last step",
    )?;
    let ran = run_of(file, step(file, steps, "Tests ran")?.1)?;
    has(file, ran, "case \"$RUN_N\"")?;
    has(file, ran, "compiling is not a pass")?;
    let record = run_of(file, step(file, steps, "Record result")?.1)?;
    // The counts come from the nextest `Summary [` line, parsed like candidate-target's record
    // step; the log file name itself stays unpinned (D-6).
    has(file, record, "Summary \\[")?;
    for output in ["sha=", "tests_run=", "tests_passed=", "tests_skipped="] {
        has(file, record, output)?;
    }
    Ok(())
}

/// `text` with the toolchain step moved in front of the checkout, so the checkout is not first.
fn toolchain_moved_before_the_checkout(text: &str) -> String {
    let start = text
        .find("      - name: Toolchain (rust-toolchain.toml)\n")
        .expect("the Toolchain step");
    let end = text
        .find("      # Saving stays on")
        .expect("the comment after the Toolchain step");
    let block = &text[start..end];
    let rest = format!("{}{}", &text[..start], &text[end..]);
    let at = rest
        .find("      - uses: actions/checkout@")
        .expect("the checkout step");
    format!("{}{}{}", &rest[..at], block, &rest[at..])
}

// SPEC-20261209-windows-dispatch-check AC-1 (REQ-1, REQ-20).
#[test]
fn windows_check_is_started_only_by_hand_and_publishes_nothing() {
    let text = repo(WINDOWS_CHECK);
    holds(
        WINDOWS_CHECK,
        &text,
        windows_check_is_started_only_by_hand,
        &[
            ("on:\n", "on:\n  push:\n", "`on` has the keys"),
            ("on:\n", "on:\n  pull_request:\n", "`on` has the keys"),
            ("on:\n", "on:\n  workflow_call:\n", "`on` has the keys"),
            (
                "permissions:\n  contents: read\n\njobs",
                "permissions:\n  contents: write\n\njobs",
                "`permissions`",
            ),
        ],
    );
    for (added, why) in [
        ("      - run: gh api x\n", "holds `gh api`"),
        ("# GITHUB_TOKEN\n", "reads a secret or a token"),
    ] {
        refused(
            windows_check_is_started_only_by_hand(WINDOWS_CHECK, &format!("{text}{added}")),
            WINDOWS_CHECK,
            why,
        );
    }
}

// SPEC-20261209-windows-dispatch-check AC-2 (REQ-2).
#[test]
fn windows_check_inputs_are_ref_and_filter_only() {
    holds(
        WINDOWS_CHECK,
        &repo(WINDOWS_CHECK),
        windows_check_inputs_are_ref_and_filter,
        &[
            (
                "required: true",
                "required: false",
                "`on.workflow_dispatch.inputs.ref.required`",
            ),
            (
                "default: \"\"",
                "default: all tests",
                "`on.workflow_dispatch.inputs.filter.default`",
            ),
        ],
    );
}

// SPEC-20261209-windows-dispatch-check AC-3 (REQ-3, REQ-4, REQ-5).
#[test]
fn windows_check_job_shape_is_one_bash_job_on_windows_2025() {
    holds(
        WINDOWS_CHECK,
        &repo(WINDOWS_CHECK),
        windows_check_job_shape,
        &[
            ("windows-2025", "windows-latest", "`jobs.check.runs-on`"),
            (
                "timeout-minutes: 90",
                "timeout-minutes: 30",
                "`jobs.check.timeout-minutes`",
            ),
            (
                "jobs:\n",
                "jobs:\n  other:\n    runs-on: x\n",
                "`jobs` has the keys",
            ),
            (
                "    permissions:\n",
                "    allowances:\n",
                "no permissions mapping",
            ),
            ("jobs:\n", "concurrency: x\n\njobs:\n", "has concurrency"),
            (
                "shell: bash",
                "shell: sh",
                "`jobs.check.defaults.run.shell`",
            ),
        ],
    );
}

// SPEC-20261209-windows-dispatch-check AC-4 (REQ-6, REQ-7).
#[test]
fn windows_check_checks_out_the_input_and_fails_on_a_mismatch() {
    let text = repo(WINDOWS_CHECK);
    holds(
        WINDOWS_CHECK,
        &text,
        windows_check_checks_out_the_input,
        &[
            (
                "persist-credentials: false",
                "persist-credentials: true",
                "`with`",
            ),
            ("fetch-depth: 0", "fetch-depth: 1", "`with`"),
            (
                "PINNED: ${{ inputs.ref }}",
                "PINNED: ${{ github.sha }}",
                "`env`",
            ),
            (
                "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                "actions/checkout@v7",
                "the first step is not the pinned checkout",
            ),
            (
                "git rev-parse --verify --quiet \"$PINNED^{commit}\"",
                "pinned=\"$PINNED\"",
                "no `git rev-parse --verify",
            ),
            ("[ \"$head\" != \"$pinned\" ]", "false", "no `[ \"$head\""),
        ],
    );
    refused(
        windows_check_checks_out_the_input(
            WINDOWS_CHECK,
            &toolchain_moved_before_the_checkout(&text),
        ),
        WINDOWS_CHECK,
        "the first step is not the pinned checkout",
    );
}

// SPEC-20261209-windows-dispatch-check AC-5 (REQ-8, REQ-9, REQ-10, REQ-11, REQ-12).
#[test]
fn windows_check_installs_the_pinned_tools_and_keeps_saving_on() {
    holds(
        WINDOWS_CHECK,
        &repo(WINDOWS_CHECK),
        windows_check_installs_the_pinned_tools,
        &[
            (
                "d0f534024c42afd6cb4d38907c25cd2b249b79bbe6cc1dbee8e3e37c2b6e25a1",
                "0000",
                "no `d0f534",
            ),
            (
                "actual=\"$(sha256sum \"${work}/archive.zip\"",
                "/c/Windows/System32/tar.exe -xf early\n            actual=\"$(sha256sum \"${work}/archive.zip\"",
                "ripgrep is unpacked before",
            ),
            (
                "\"$actual\" != \"$sum\"",
                "1 = 0",
                "no `\"$actual\" != \"$sum\"`",
            ),
            (
                "version=0.9.151",
                "version=0.9.150",
                "no `version=0.9.151`",
            ),
            (
                "e51bdb4b5883df48f335381b287378edb244318fac65ae0adaf6b9e69298246b",
                "e51bdb4b00005548f335381b287378edb244318fac65ae0adaf6b9e69298246b",
                "`env.SUM`",
            ),
            (
                "version=0.9.151\n",
                "version=0.9.151\n          tar xzf early\n",
                "nextest is unpacked before",
            ),
            (
                "x86_64-pc-windows-msvc",
                "x86_64-pc-windows-gnu",
                "`env.ASSET`",
            ),
            (
                "is expected, but the installed version is",
                "is wrong",
                "no `is expected",
            ),
            (
                "        uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3\n",
                "        uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3\n        with:\n          save-if: false\n",
                "holds `save-if`",
            ),
            (
                "for attempt in 1 2 3",
                "for attempt in 1 2",
                "no `for attempt in 1 2 3`",
            ),
        ],
    );
}

// SPEC-20261209-windows-dispatch-check AC-6 (REQ-13, REQ-14).
#[test]
fn windows_check_builds_then_runs_the_filtered_tests_in_both_arms() {
    holds(
        WINDOWS_CHECK,
        &repo(WINDOWS_CHECK),
        windows_check_builds_then_runs_the_filtered_tests,
        &[
            (
                "cargo build --locked",
                "echo skip build",
                "no `cargo build --locked`",
            ),
            (
                "RUST_MIN_STACK=8388608 cargo nextest run --offline --locked --no-fail-fast -E",
                "cargo nextest run --offline --locked --no-fail-fast -E",
                "runs of the pinned prefix",
            ),
            (
                "[ -n \"$NEXTEST_FILTER\" ]",
                "true",
                "no `[ -n \"$NEXTEST_FILTER\" ]`",
            ),
            (
                "-E \"$NEXTEST_FILTER\"",
                "-E 'x'",
                "no `-E \"$NEXTEST_FILTER\"`",
            ),
            (
                "exit \"${PIPESTATUS[0]}\"",
                "exit 0",
                "no `exit \"${PIPESTATUS[0]}\"`",
            ),
        ],
    );
}

// SPEC-20261209-windows-dispatch-check AC-7 (REQ-15, REQ-16, REQ-17).
#[test]
fn windows_check_counts_and_refuses_an_empty_run_even_when_the_check_fails() {
    let text = repo(WINDOWS_CHECK);
    holds(
        WINDOWS_CHECK,
        &text,
        windows_check_counts_and_refuses_an_empty_run,
        &[
            (
                "        id: record\n        if: ${{ always() }}",
                "        id: record\n        if: ${{ success() }}",
                "`if`",
            ),
            (
                "      - name: Tests ran\n        if: ${{ always() }}",
                "      - name: Tests ran\n        if: ${{ success() }}",
                "`if`",
            ),
            (
                "compiling is not a pass",
                "nothing ran",
                "no `compiling is not a pass`",
            ),
        ],
    );
    refused(
        windows_check_counts_and_refuses_an_empty_run(
            WINDOWS_CHECK,
            &format!("{text}      - name: After\n        run: true\n"),
        ),
        WINDOWS_CHECK,
        "is not the last step",
    );
}

// ---- check-guard ----

fn check_guard_judges_from_the_base(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    lacks(file, text, "pull_request_target:")?;
    let flow = load(file, text)?;
    is(file, &flow, "on.pull_request.branches", &list(&["main"]))?;
    let pinned = text.split("uses: actions/checkout@").skip(1).any(|rest| {
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        is_hex(&rest[..end], 40)
    });
    need(pinned, file, "the checkout action is not pinned to a SHA")?;
    let job = at(file, &flow, "jobs.check-guard")?;
    let checkouts: Vec<&Yaml> = seq_at(file, job, "steps")?
        .iter()
        .filter(|step| uses_of(step).starts_with("actions/checkout@"))
        .collect();
    need(checkouts.len() == 1, file, "not exactly one checkout")?;
    is_text(file, checkouts[0], "with.ref", BASE_SHA)?;
    is(
        file,
        checkouts[0],
        "with.persist-credentials",
        &Yaml::Bool(false),
    )?;
    has(file, text, "GH_TOKEN: ${{ github.token }}")?;
    lacks(file, text, "${{ secrets.")?;
    is_map(
        file,
        job,
        "permissions",
        &[
            ("contents", s("read")),
            ("issues", s("write")),
            ("pull-requests", s("read")),
        ],
    )
}

#[test]
fn check_guard_workflow_judges_from_the_base_checkout() {
    holds(
        CHECK_GUARD,
        &repo(CHECK_GUARD),
        check_guard_judges_from_the_base,
        &[
            (
                "  pull_request:\n",
                "  pull_request_target:\n",
                "holds `pull_request_target:`",
            ),
            (
                "branches: [main]",
                "branches: [v4]",
                "`on.pull_request.branches`",
            ),
            (
                "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                "actions/checkout@v7",
                "not pinned to a SHA",
            ),
            (
                "      - name: Pull request body\n",
                "      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1\n      - name: Pull request body\n",
                "not exactly one checkout",
            ),
            (BASE_SHA, "${{ github.sha }}", "`with.ref`"),
            (
                "persist-credentials: false",
                "persist-credentials: true",
                "`with.persist-credentials`",
            ),
            (
                "GH_TOKEN: ${{ github.token }}",
                "GH_TOKEN: x",
                "no `GH_TOKEN:",
            ),
            (
                "# check-guard (C-97",
                "# ${{ secrets.X }} (C-97",
                "holds `${{ secrets.`",
            ),
            (
                "      issues: write\n",
                "      issues: write\n      checks: write\n",
                "`permissions`",
            ),
        ],
    );
}

fn check_guard_runs_its_script_once(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check-guard.steps")?;
    let runs: Vec<&str> = steps
        .iter()
        .filter_map(|step| step.get("run").and_then(Yaml::str))
        .filter(|run| run.contains("./target/debug/moai check-guard"))
        .collect();
    need(
        runs.len() == 1,
        file,
        format!("the guard runs {} times", runs.len()),
    )?;
    has(file, runs[0], "--list tools/protected_checks.json")
}

#[test]
fn check_guard_workflow_judges_from_the_base_checkout_pinned_text() {
    holds(
        CHECK_GUARD,
        &repo(CHECK_GUARD),
        check_guard_runs_its_script_once,
        &[
            (
                "./target/debug/moai check-guard",
                "python3 guard.py",
                "the guard runs 0 times",
            ),
            (
                "          gh pr view \"$PR_NUMBER\" --repo \"$REPO\" --json body",
                "          ./target/debug/moai check-guard\n          gh pr view \"$PR_NUMBER\" --repo \"$REPO\" --json body",
                "the guard runs 2 times",
            ),
            (
                "--list tools/protected_checks.json",
                "--list other.json",
                "no `--list tools/protected_checks.json`",
            ),
        ],
    );
}

/// The first release that carries `moai check-guard` is judged by a base that does not have it
/// yet (SPEC-20261210-rust-check-guard, user decision 251): the base's own binary judges when it
/// has the command, else the checker file the base still holds, else the job fails. Both judges
/// are in the base checkout, so a PR head's code is never the judge, and a command that exists
/// and refuses is a verdict, never a reason to try the file.
fn check_guard_has_a_base_bootstrap(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check-guard.steps")?;
    let run = steps
        .iter()
        .filter_map(|step| step.get("run").and_then(Yaml::str))
        .find(|run| run.contains("./target/debug/moai check-guard"))
        .ok_or_else(|| format!("{file}: no step runs the guard"))?;
    let command = "if ./target/debug/moai check-guard --help >/dev/null 2>&1; then";
    let file_branch = "elif [ -f tools/check_guard.py ]; then";
    let python = "python3 tools/check_guard.py \"${args[@]}\"";
    let neither = "refusing to judge\" >&2\n            exit 1\n          fi";
    let positions = [
        index_of(file, text, command)?,
        index_of(file, text, "./target/debug/moai check-guard \"${args[@]}\"")?,
        index_of(file, text, file_branch)?,
        index_of(file, text, python)?,
        index_of(file, text, neither)?,
    ];
    need(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        file,
        "the branches are out of order",
    )?;
    need(
        run.matches("python3 ").count() == 1,
        file,
        "not exactly one python3 call",
    )?;
    lacks(file, run, " || ")?;
    lacks(file, text, "pull_request.head")?;
    lacks(file, text, "github.head_ref")
}

#[test]
fn check_guard_workflow_bootstraps_from_the_base_files_only() {
    holds(
        CHECK_GUARD,
        &repo(CHECK_GUARD),
        check_guard_has_a_base_bootstrap,
        &[
            (
                "if ./target/debug/moai check-guard --help >/dev/null 2>&1; then",
                "if [ -f tools/check_guard.py ]; then",
                "no `if ./target/debug/moai check-guard --help",
            ),
            (
                "elif [ -f tools/check_guard.py ]; then",
                "elif true; then",
                "no `elif [ -f tools/check_guard.py ]; then`",
            ),
            (
                "python3 tools/check_guard.py \"${args[@]}\"",
                "python3 \"$RUNNER_TEMP/check_guard.py\" \"${args[@]}\"",
                "no `python3 tools/check_guard.py",
            ),
            (
                "refusing to judge\" >&2\n            exit 1",
                "refusing to judge\" >&2\n            exit 0",
                "no `refusing to judge",
            ),
            (
                "./target/debug/moai check-guard \"${args[@]}\"\n",
                "./target/debug/moai check-guard \"${args[@]}\" || true\n",
                "holds ` || `",
            ),
            (
                "            python3 tools/check_guard.py \"${args[@]}\"\n",
                "            python3 tools/check_guard.py \"${args[@]}\"\n            python3 tools/check_guard.py \"${args[@]}\"\n",
                "not exactly one python3 call",
            ),
            (
                "ref: ${{ github.event.pull_request.base.sha }}",
                "ref: ${{ github.event.pull_request.head.sha }}",
                "holds `pull_request.head`",
            ),
        ],
    );
}

/// gh refuses an unknown `--json` field name before anything is judged, and each `--jq` that
/// follows must read that field back.
fn gh_json_fields_are_known(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut pairs = 0;
    for (at, flag) in text.match_indices("--json") {
        let pair = text[at + flag.len()..].strip_prefix(' ').and_then(|rest| {
            let end = rest
                .find(|c: char| !(word(c) || c == ','))
                .unwrap_or(rest.len());
            let (name, rest) = rest.split_at(end);
            let jq = rest.trim_start();
            if name.is_empty() || jq.len() == rest.len() {
                return None;
            }
            let jq = jq.strip_prefix("--jq ")?;
            let target = jq.strip_prefix('\'').unwrap_or(jq).strip_prefix('.')?;
            let end = target
                .find(|c: char| !(word(c) || c == '.'))
                .unwrap_or(target.len());
            (end > 0).then(|| (name, target[..end].trim_start_matches('.')))
        });
        let (name, target) =
            pair.ok_or_else(|| format!("{file}: a `--json` without its `--jq` read back"))?;
        need(
            ["body", "changedFiles"].contains(&name),
            file,
            format!("`--json {name}` is not a gh field name"),
        )?;
        need(
            target == name,
            file,
            format!("`--jq .{target}` does not read back `{name}`"),
        )?;
        pairs += 1;
    }
    need(pairs > 0, file, "no --json/--jq pair")
}

#[test]
fn check_guard_files_step_json_fields_are_valid_gh_names() {
    holds(
        CHECK_GUARD,
        &repo(CHECK_GUARD),
        gh_json_fields_are_known,
        &[
            (
                "--json changedFiles --jq .changedFiles",
                "--json changed_files --jq .changed_files",
                "is not a gh field name",
            ),
            (
                "--json changedFiles --jq .changedFiles",
                "--json changedFiles --jq .changed_files",
                "does not read back",
            ),
            (
                "--json changedFiles --jq .changedFiles",
                "--json changedFiles",
                "without its `--jq`",
            ),
            ("--json", "--format", "no --json/--jq pair"),
        ],
    );
}

/// Runs the files step's `--jq` expression with `program` on a files API page that holds a
/// rename. A program that cannot be started is a refusal, never a skip.
fn files_step_jq_yields_names(program: &str, file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let expression = text
        .split_once("--jq '")
        .and_then(|(_, rest)| rest.split_once('\''))
        .map(|(expression, _)| expression)
        .filter(|expression| !expression.is_empty())
        .ok_or_else(|| format!("{file}: no single-quoted --jq expression"))?;
    let page = serde_json::json!([
        {"filename": "notes/guide.md"},
        {"filename": "notes/renamed.md", "previous_filename": "notes/old.md"},
        {"filename": ".github/workflows/check-guard.yml"},
    ]);
    let home = TempDir::new().map_err(|e| format!("{file}: no temporary HOME: {e}"))?;
    let mut child = Command::new(program)
        .args(["-r", expression])
        .env("HOME", home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{file}: `{program}` cannot be started: {e}"))?;
    // A program that stops before it reads the page is judged by its exit below.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(page.to_string().as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("{file}: `{program}` did not finish: {e}"))?;
    need(
        out.status.success(),
        file,
        format!(
            "the --jq expression failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ),
    )?;
    let printed = String::from_utf8_lossy(&out.stdout);
    for name in [
        "notes/guide.md",
        "notes/renamed.md",
        "notes/old.md",
        ".github/workflows/check-guard.yml",
    ] {
        need(
            printed.lines().any(|line| line == name),
            file,
            format!("the --jq expression does not yield {name}"),
        )?;
    }
    Ok(())
}

/// The guard reads the protected list; a change to a workflow must stay on it.
fn list_protects_the_workflows(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("{file}: {e}"))?;
    need(
        doc["protected"]
            .as_array()
            .is_some_and(|items| items.iter().any(|i| i == ".github/workflows/**")),
        file,
        "the workflows are not protected",
    )
}

#[test]
fn check_guard_files_step_jq_yields_old_and_new_names() {
    holds(
        CHECK_GUARD,
        &repo(CHECK_GUARD),
        |file, text| files_step_jq_yields_names("jq", file, text),
        &[
            (
                "(.filename, (.previous_filename // empty))",
                "(.filename)",
                "does not yield notes/old.md",
            ),
            (
                "(.filename, (.previous_filename // empty))",
                "(.previous_filename // empty)",
                "does not yield notes/guide.md",
            ),
            (
                "(.filename, (.previous_filename // empty))",
                "(.filename",
                "the --jq expression failed",
            ),
            ("--jq '", "--jq ", "no single-quoted --jq"),
        ],
    );
}

#[test]
fn check_guard_list_protects_the_workflows() {
    holds(
        PROTECTED,
        &repo(PROTECTED),
        list_protects_the_workflows,
        &[(
            "\".github/workflows/**\",",
            "",
            "the workflows are not protected",
        )],
    );
}

#[test]
fn check_guard_fails_when_jq_cannot_be_started() {
    refused(
        files_step_jq_yields_names("moai-no-such-jq", CHECK_GUARD, &repo(CHECK_GUARD)),
        CHECK_GUARD,
        "`moai-no-such-jq` cannot be started",
    );
}

fn check_guard_reads_the_api(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    // `previous_filename`: the old name of a rename is judged too. `changedFiles`: a truncated
    // files list fails safe.
    for needle in [
        "--paginate",
        "previous_filename",
        "gh pr view",
        "changedFiles",
    ] {
        has(file, text, needle)?;
    }
    Ok(())
}

#[test]
fn check_guard_reads_files_and_body_from_the_api() {
    holds(
        CHECK_GUARD,
        &repo(CHECK_GUARD),
        check_guard_reads_the_api,
        &[
            ("--paginate", "--slurp", "no `--paginate`"),
            ("previous_filename", "old_name", "no `previous_filename`"),
            ("gh pr view", "gh pr diff", "no `gh pr view`"),
            ("changedFiles", "files", "no `changedFiles`"),
        ],
    );
}

// ---- line breaks another reader sees ----

/// `str::lines` does not break at a lone CR, so a line that starts with `#` and holds one was
/// skipped as a comment, with all that another reader finds after the CR.
#[test]
fn a_permission_hidden_behind_a_lone_cr_is_refused() {
    let text = repo(AUDIT_GATE);
    let reference = repo(CANDIDATE_TARGET);
    let at = "permissions:\n  contents: read\n";
    let grant = "  packages: write\n";
    // With a line break everyone reads, the same grant is refused.
    let seen = broken(&text, at, &format!("{at}#\n{grant}"));
    refused(
        least_privilege(AUDIT_GATE, &seen),
        AUDIT_GATE,
        "`permissions`",
    );
    refused(
        audit_gate_is_read_only(AUDIT_GATE, &seen, &reference),
        AUDIT_GATE,
        "`permissions`",
    );

    let hidden = broken(&text, at, &format!("{at}#\r{grant}"));
    // The two lines of `at` come first, then the line that holds the CR.
    let line = text[..text.find(at).unwrap()].lines().count() + 3;
    let why = not_allowed(AUDIT_GATE, line, '\r');
    refused(least_privilege(AUDIT_GATE, &hidden), AUDIT_GATE, &why);
    refused(
        audit_gate_is_read_only(AUDIT_GATE, &hidden, &reference),
        AUDIT_GATE,
        &why,
    );
}

#[test]
fn a_step_hidden_behind_a_lone_cr_is_refused() {
    let text = repo(CANDIDATE_TARGET);
    // The step goes behind the last step of the check job, where `Tests ran` must stay last.
    assert!(text.ends_with('\n'));
    let step = "      - uses: someone/action@main\n";
    let seen = with_step_after_the_check_steps(&text, &format!("#\n{step}"));
    refused(
        actions_pinned(CANDIDATE_TARGET, &seen),
        CANDIDATE_TARGET,
        "not a commit SHA",
    );
    refused(
        target_checks_out_the_pinned_commit(CANDIDATE_TARGET, &seen),
        CANDIDATE_TARGET,
        "is not the last step",
    );

    let hidden = format!("{text}#\r{step}");
    let line = text.lines().count() + 1;
    let why = not_allowed(CANDIDATE_TARGET, line, '\r');
    refused(
        actions_pinned(CANDIDATE_TARGET, &hidden),
        CANDIDATE_TARGET,
        &why,
    );
    refused(
        target_checks_out_the_pinned_commit(CANDIDATE_TARGET, &hidden),
        CANDIDATE_TARGET,
        &why,
    );
}

/// `str::trim` takes a no-break space, YAML keeps it: `false` with one behind it is a non-empty
/// string, not the boolean.
#[test]
fn a_no_break_space_after_persist_credentials_false_is_refused() {
    let text = repo(CHECK_GUARD);
    check_guard_judges_from_the_base(CHECK_GUARD, &text).unwrap();
    for (file, text) in all_workflows() {
        load(&file, &text).unwrap_or_else(|e| panic!("{e}"));
    }
    let at = "persist-credentials: false";
    let line = text[..text.find(at).unwrap()].matches('\n').count() + 1;
    refused(
        check_guard_judges_from_the_base(CHECK_GUARD, &broken(&text, at, &format!("{at}\u{a0}"))),
        CHECK_GUARD,
        &format!("line {line}: U+00A0"),
    );
}

/// A rule on one text, and the file that text is.
type TextRule = (&'static str, Box<dyn Fn(&str) -> Checked>);

fn on(file: &'static str, rule: fn(&str, &str) -> Checked) -> TextRule {
    (file, Box::new(move |text| rule(file, text)))
}

/// Every rule that takes file text, once for each text it takes; `decided_set` takes names and
/// `no_concurrency` a read value.
fn text_rules() -> Vec<TextRule> {
    let mut rules = vec![
        on(AUDIT_GATE, least_privilege),
        on(AUDIT_GATE, actions_pinned),
        on(LOCAL_CHECK, check_set_runs_nextest_and_doc_tests),
        on(LOCAL_CHECK, check_set_script_runs_the_commands),
        on(LOCAL_CHECK, check_set_runs_no_python_tests),
        on(LABEL_SYNC, label_sync_is_a_dry_run),
        on(RELEASE, no_dropped_platform),
        on(RELEASE, supported_platforms_named),
        on(CANDIDATE_TARGET, candidate_target_is_only_called),
        on(LAND_GATE, values_reach_scripts_through_env),
        on(LAND_GATE, actions_pinned),
        on(LAND_GATE, land_gate_is_a_read_only_check_of_the_pushed_join),
        on(
            LAND_GATE,
            land_gate_windows_runs_buckets_and_a_rest_leg_rule,
        ),
        on(LAND_GATE, land_gate_job_names_mark_checks_only_rule),
        on(
            LAND_GATE,
            land_gate_stops_the_other_leg_when_linux_fails_rule,
        ),
        on(CANDIDATE, candidate_leaves_the_land_branches_alone),
        on(CANDIDATE_TARGET, values_reach_scripts_through_env),
        on(CANDIDATE_TARGET, reusable_job_is_named_check),
        on(CANDIDATE_TARGET, target_checks_out_the_pinned_commit),
        on(
            CANDIDATE_TARGET,
            target_runs_the_smoke_step_and_pins_nextest,
        ),
        on(CANDIDATE_TARGET, windows_tools_are_checksummed_first),
        on(CANDIDATE_TARGET, no_release_secret_or_write),
        on(WINDOWS_CHECK, windows_check_is_started_only_by_hand),
        on(WINDOWS_CHECK, windows_check_inputs_are_ref_and_filter),
        on(WINDOWS_CHECK, windows_check_job_shape),
        on(WINDOWS_CHECK, windows_check_checks_out_the_input),
        on(WINDOWS_CHECK, windows_check_installs_the_pinned_tools),
        on(
            WINDOWS_CHECK,
            windows_check_builds_then_runs_the_filtered_tests,
        ),
        on(WINDOWS_CHECK, windows_check_counts_and_refuses_an_empty_run),
        on(WINDOWS_CHECK, values_reach_scripts_through_env),
        on(CHECK_GUARD, check_guard_judges_from_the_base),
        on(CHECK_GUARD, check_guard_runs_its_script_once),
        on(CHECK_GUARD, gh_json_fields_are_known),
        on(PROTECTED, list_protects_the_workflows),
        on(CHECK_GUARD, check_guard_reads_the_api),
    ];
    // The rules with another shape, and the second text of a rule that takes two.
    let more: [TextRule; 3] = [
        (
            AUDIT_GATE,
            Box::new(|text| audit_gate_is_read_only(AUDIT_GATE, text, &repo(CANDIDATE_TARGET))),
        ),
        (
            CANDIDATE_TARGET,
            Box::new(|reference| audit_gate_is_read_only(AUDIT_GATE, &repo(AUDIT_GATE), reference)),
        ),
        (
            CHECK_GUARD,
            Box::new(|text| files_step_jq_yields_names("jq", CHECK_GUARD, text)),
        ),
    ];
    rules.extend(more);
    rules
}

#[test]
fn every_workflow_rule_refuses_a_hidden_line_break() {
    for (file, rule) in text_rules() {
        let place = match file {
            LOCAL_CHECK => ("#!/usr/bin/env bash\n", "#", "step heavy test x\n"),
            PROTECTED => ("{\n", "", ""),
            // A grant behind a comment mark, under the `permissions` every workflow has.
            _ => (
                "permissions:\n  contents: read\n",
                "#",
                "  packages: write\n",
            ),
        };
        hidden_breaks_are_refused(file, &repo(file), place, rule);
    }
}

#[test]
fn every_workflow_rule_accepts_a_crlf_copy() {
    for (file, rule) in text_rules() {
        rule(&crlf(&repo(file))).unwrap_or_else(|e| panic!("CRLF {file}: {e}"));
    }
    for (file, text) in all_workflows() {
        let text = crlf(&text);
        least_privilege(&file, &text).unwrap();
        actions_pinned(&file, &text).unwrap();
        no_dropped_platform(&file, &text).unwrap();
    }
}

// ---- the landing gate workflow (SPEC-20261212-land-gate-ci) ----

/// REQ-11, REQ-12, REQ-17: `land-gate.yml` starts on a push of `candidate/land-**` only, holds the
/// read scope at the top and on every job, reads no secret, publishes nothing, has no
/// `concurrency` and checks on Linux and Windows and no other platform. It uploads the receipt of
/// its run, so `upload-artifact` is the one word of the candidate rules it may hold.
fn land_gate_is_a_read_only_check_of_the_pushed_join(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let after = |key: &str, next: &str| {
        text.split(key)
            .skip(1)
            .any(|rest| rest.trim_start().starts_with(next))
    };
    need(
        !after("${{", "secrets.")
            && !after("secrets:", "inherit")
            && !text.contains("GITHUB_TOKEN")
            && !text.contains("id-token"),
        file,
        "reads a secret or a token",
    )?;
    let flow = load(file, text)?;
    keys_are(file, &flow, "on", &["push"])?;
    is(
        file,
        &flow,
        "on.push.branches",
        &list(&["candidate/land-**"]),
    )?;
    is_map(file, &flow, "permissions", &[("contents", s("read"))])?;
    no_concurrency(file, &flow)?;
    let jobs = map_at(file, &flow, "jobs")?;
    let ids: BTreeSet<&str> = jobs.iter().map(|(id, _)| id.as_str()).collect();
    need(
        ids == BTreeSet::from(["linux", "stop-on-red", "windows"]),
        file,
        format!("the jobs are {ids:?}, not linux, stop-on-red and windows"),
    )?;
    is_text(file, &flow, "jobs.linux.runs-on", "ubuntu-24.04")?;
    is_text(
        file,
        &flow,
        "jobs.windows.uses",
        "./.github/workflows/candidate-target.yml",
    )?;
    is_text(file, &flow, "jobs.windows.with.runner", "windows-2025")?;
    for (job_id, job) in jobs {
        // REQ-10: the cancelling job holds `actions: write` and nothing else; every other job
        // reads the contents only.
        if job_id == "stop-on-red" {
            is_map(file, job, "permissions", &[("actions", s("write"))])?;
        } else {
            is_map(file, job, "permissions", &[("contents", s("read"))])?;
        }
        need(
            job.get("secrets").is_none(),
            file,
            format!("job `{job_id}` passes secrets"),
        )?;
        for step in job_steps(file, job)? {
            let words = format!(
                "{}{}",
                step.get("run").and_then(Yaml::str).unwrap_or(""),
                uses_of(step)
            )
            .to_ascii_lowercase();
            for forbidden in [
                "gh release",
                "git tag",
                "git push",
                "download-artifact",
                "attest",
                "cargo publish",
                "npm publish",
                "docker push",
                "gh api",
                "gh pr",
                "gh issue",
            ] {
                need(
                    !words.contains(forbidden),
                    file,
                    format!("job `{job_id}`: a step holds `{forbidden}`"),
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn land_gate_is_started_by_a_land_branch_push_and_reads_only() {
    holds(
        LAND_GATE,
        &repo(LAND_GATE),
        land_gate_is_a_read_only_check_of_the_pushed_join,
        &[
            (
                "      - \"candidate/land-**\"\n",
                "      - \"candidate/**\"\n",
                "`on.push.branches`",
            ),
            (
                "permissions:\n  contents: read\n\njobs",
                "permissions:\n  contents: write\n\njobs",
                "`permissions`",
            ),
            (
                "    runs-on: ubuntu-24.04\n",
                "    runs-on: macos-15\n",
                "`jobs.linux.runs-on`",
            ),
            (
                "      runner: windows-2025\n",
                "      runner: macos-15\n",
                "`jobs.windows.with.runner`",
            ),
            (
                "jobs:\n  linux:\n",
                "concurrency: x\n\njobs:\n  linux:\n",
                "has concurrency",
            ),
            (
                "    name: linux\n",
                "    name: linux\n    secrets: inherit\n",
                "reads a secret or a token",
            ),
            (
                "        run: cargo build --locked --bin moai\n",
                "        run: cargo build --locked --bin moai && git push x\n",
                "holds `git push`",
            ),
        ],
    );
}

/// SPEC-20261213-landing-pipeline-waste REQ-9, REQ-10, REQ-11, REQ-61: the land gate has one job
/// that cancels the run when the Linux check fails. It needs `linux` only (so a Windows failure
/// never cancels the Linux job), runs only on a failed Linux result, holds `actions: write` and
/// nothing else, has no `uses` step (it checks nothing out and runs no repository code) and
/// reaches the shell through `env:` only. No other job needs it or writes `actions`.
fn land_gate_stops_the_other_leg_when_linux_fails_rule(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    is_text(file, &flow, "jobs.stop-on-red.name", "stop on red")?;
    is(file, &flow, "jobs.stop-on-red.needs", &list(&["linux"]))?;
    is_text(
        file,
        &flow,
        "jobs.stop-on-red.if",
        "${{ always() && needs.linux.result == 'failure' }}",
    )?;
    is_text(file, &flow, "jobs.stop-on-red.runs-on", "ubuntu-24.04")?;
    is_map(
        file,
        &flow,
        "jobs.stop-on-red.permissions",
        &[("actions", s("write"))],
    )?;
    let job = at(file, &flow, "jobs.stop-on-red")?;
    let steps = job_steps(file, job)?;
    need(
        steps.len() == 1,
        file,
        format!("`jobs.stop-on-red` has {} steps, not one", steps.len()),
    )?;
    need(
        steps.iter().all(|step| step.get("uses").is_none()),
        file,
        "`jobs.stop-on-red` has a `uses` step",
    )?;
    is_text(file, &steps[0], "run", "gh run cancel \"$RUN_ID\"")
        .map_err(|e| format!("{e} (the `jobs.stop-on-red` script)"))?;
    is_map(
        file,
        &steps[0],
        "env",
        &[
            ("GH_TOKEN", s("${{ github.token }}")),
            ("GH_REPO", s("${{ github.repository }}")),
            ("RUN_ID", s("${{ github.run_id }}")),
        ],
    )?;
    for (job_id, other) in map_at(file, &flow, "jobs")? {
        if job_id == "stop-on-red" {
            continue;
        }
        let needs_it = other.get("needs").is_some_and(|n| {
            n.str() == Some("stop-on-red")
                || n.seq()
                    .is_some_and(|items| items.iter().any(|i| i.str() == Some("stop-on-red")))
        });
        need(
            !needs_it,
            file,
            format!("job `{job_id}` needs `stop-on-red`"),
        )?;
    }
    Ok(())
}

#[test]
fn land_gate_stops_the_other_leg_when_linux_fails() {
    holds(
        LAND_GATE,
        &repo(LAND_GATE),
        land_gate_stops_the_other_leg_when_linux_fails_rule,
        &[
            (
                "    needs: [linux]\n",
                "    needs: [linux, windows]\n",
                "`jobs.stop-on-red.needs`",
            ),
            (
                "needs.linux.result == 'failure'",
                "needs.windows.result == 'failure'",
                "`jobs.stop-on-red.if`",
            ),
            (
                "      actions: write\n",
                "      actions: write\n      contents: write\n",
                "`jobs.stop-on-red.permissions`",
            ),
            (
                "      actions: write\n",
                "      contents: read\n",
                "`jobs.stop-on-red.permissions`",
            ),
            (
                "      - name: Cancel the run\n",
                "      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1\n      - name: Cancel the run\n",
                "has 2 steps",
            ),
            (
                "        run: gh run cancel \"$RUN_ID\"\n",
                "        run: gh run cancel \"$RUN_ID\" && git push x\n",
                "the `jobs.stop-on-red` script",
            ),
            (
                "    name: stop on red\n",
                "    name: windows stop\n",
                "`jobs.stop-on-red.name`",
            ),
            (
                "    name: windows\n    permissions:",
                "    name: windows\n    needs: [stop-on-red]\n    permissions:",
                "job `windows` needs `stop-on-red`",
            ),
        ],
    );
}

/// SPEC-20261213-landing-pipeline-waste REQ-57, REQ-58, REQ-59: the Windows check of the gate runs
/// at least four nextest buckets `p<k>of<N>` (k from 1 to N, each once) and the `rest` leg, and
/// one red leg cancels the others.
fn land_gate_windows_runs_buckets_and_a_rest_leg_rule(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let legs = text_at(file, &flow, "jobs.windows.with.legs")?;
    let names: Vec<String> = serde_json::from_str(legs)
        .map_err(|e| format!("{file}: `jobs.windows.with.legs` is no JSON array of names: {e}"))?;
    let mut buckets = Vec::new();
    let mut rests = 0;
    for name in &names {
        if name == "rest" {
            rests += 1;
            continue;
        }
        let parsed = name
            .strip_prefix('p')
            .and_then(|rest| rest.split_once("of"))
            .and_then(|(k, n)| Some((k.parse::<u32>().ok()?, n.parse::<u32>().ok()?)));
        match parsed {
            Some(pair) => buckets.push(pair),
            None => {
                return Err(format!(
                    "{file}: the leg `{name}` is no `p<k>of<N>` or `rest`"
                ))
            }
        }
    }
    let total = buckets.first().map_or(0, |(_, n)| *n);
    need(
        total >= 4 && buckets.iter().all(|(_, n)| *n == total),
        file,
        format!("the Windows legs are {names:?}, not at least four buckets of one total"),
    )?;
    let ks: BTreeSet<u32> = buckets.iter().map(|(k, _)| *k).collect();
    need(
        buckets.len() == total as usize && ks == (1..=total).collect::<BTreeSet<u32>>(),
        file,
        format!("the Windows buckets {names:?} are not k from 1 to {total}, each once"),
    )?;
    need(
        rests == 1,
        file,
        format!("the Windows legs {names:?} hold {rests} `rest` legs, not one"),
    )?;
    is(
        file,
        &flow,
        "jobs.windows.with.fail_fast",
        &Yaml::Bool(true),
    )
}

#[test]
fn land_gate_windows_runs_buckets_and_a_rest_leg() {
    holds(
        LAND_GATE,
        &repo(LAND_GATE),
        land_gate_windows_runs_buckets_and_a_rest_leg_rule,
        &[
            (
                "\"p1of4\",\"p2of4\",\"p3of4\",\"p4of4\",\"rest\"",
                "\"p1of3\",\"p2of3\",\"p3of3\",\"rest\"",
                "not at least four buckets",
            ),
            ("\"p3of4\",", "\"p1of4\",", "not k from 1 to 4, each once"),
            (",\"rest\"]", "]", "hold 0 `rest` legs"),
            (
                "      fail_fast: true\n",
                "      fail_fast: false\n",
                "`jobs.windows.with.fail_fast`",
            ),
            (
                "      fail_fast: true\n",
                "",
                "nothing at `jobs.windows.with.fail_fast`",
            ),
            (
                "      legs: '",
                "      legs_off: '",
                "nothing at `jobs.windows.with.legs`",
            ),
        ],
    );
}

/// REQ-60: a job of the land gate that runs a check carries `linux` or `windows` in its name, and
/// no other job does, so the landing reads the targets from the job names of a run.
fn land_gate_job_names_mark_checks_only_rule(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    for (job_id, job) in map_at(file, &flow, "jobs")? {
        let name = job
            .get("name")
            .and_then(Yaml::str)
            .unwrap_or(job_id)
            .to_lowercase();
        let marked = name.contains("linux") || name.contains("windows");
        let calls_check = job
            .get("uses")
            .and_then(Yaml::str)
            .is_some_and(|u| u.ends_with("candidate-target.yml"));
        let runs_check = calls_check
            || job_steps_or_none(job).iter().any(|step| {
                step.get("run")
                    .and_then(Yaml::str)
                    .is_some_and(|run| run.contains("check affected"))
            });
        need(
            marked == runs_check,
            file,
            format!(
                "job `{job_id}` is named `{name}`, and it {}",
                if runs_check {
                    "runs a check"
                } else {
                    "runs no check"
                }
            ),
        )?;
    }
    Ok(())
}

fn job_steps_or_none(job: &Yaml) -> &[Yaml] {
    job.get("steps").and_then(Yaml::seq).unwrap_or(&[])
}

#[test]
fn land_gate_job_names_mark_checks_only() {
    holds(
        LAND_GATE,
        &repo(LAND_GATE),
        land_gate_job_names_mark_checks_only_rule,
        &[
            (
                "  linux:\n    name: linux\n",
                "  linux:\n    name: wide\n",
                "runs a check",
            ),
            (
                "  windows:\n    name: windows\n",
                "  windows:\n    name: check\n",
                "runs a check",
            ),
        ],
    );
}

/// REQ-62: the failing-tests step keeps the `TRY <n> PASS` lines next to the `FAIL` lines, and no
/// plain `PASS` line.
#[cfg(unix)]
#[test]
fn land_gate_keeps_flaky_pass_lines() {
    let flow = load(LAND_GATE, &repo(LAND_GATE)).unwrap();
    let step = seq_at(LAND_GATE, &flow, "jobs.linux.steps")
        .unwrap()
        .iter()
        .find(|step| step.get("name").and_then(Yaml::str) == Some("Failing tests"))
        .expect("the Failing tests step");
    let script = run_of(LAND_GATE, step).unwrap().to_string();
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("target/check-affected-abc");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("ci-test.log"),
        "        FAIL [   0.100s] moai::a one\n  TRY 2 PASS [   0.200s] moai::b flaky\n        PASS [   0.100s] moai::c fine\n  TRY 1 FAIL [   0.100s] moai::b flaky\n",
    )
    .unwrap();
    let out = Command::new("bash")
        .args(["-eo", "pipefail", "-c", &script])
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let kept = fs::read_to_string(dir.path().join("failed-tests.txt")).unwrap();
    let lines: Vec<&str> = kept.lines().map(str::trim).collect();
    assert_eq!(
        lines,
        [
            "FAIL [   0.100s] moai::a one",
            "TRY 2 PASS [   0.200s] moai::b flaky",
            "TRY 1 FAIL [   0.100s] moai::b flaky"
        ],
        "{kept}"
    );
}

/// REQ-13: `candidate.yml` leaves the `candidate/land-` prefix to the gate.
fn candidate_leaves_the_land_branches_alone(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    is(
        file,
        &flow,
        "on.push.branches",
        &list(&["candidate/**", "!candidate/land-**"]),
    )
}

#[test]
fn candidate_check_does_not_start_for_a_land_gate_branch() {
    holds(
        CANDIDATE,
        &repo(CANDIDATE),
        candidate_leaves_the_land_branches_alone,
        &[("      - \"!candidate/land-**\"\n", "", "`on.push.branches`")],
    );
}
