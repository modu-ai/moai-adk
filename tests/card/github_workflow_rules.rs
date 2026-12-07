//! The workflows under `.github/workflows/`: permissions, pinned actions, the release workflow's
//! platforms, the reusable target check, label sync and check-guard, with the check set script
//! and the protected path list they rely on. Each rule takes a file name and its text and names
//! the file when it refuses; each test runs it on the checked-in files and on broken copies.
//! Everything is read offline: nothing here shows how GitHub evaluates an expression, what a
//! token may do or how a run ends. Text that later changes to the workflows and scripts edit
//! sits in the tests ending in `_pinned_text`.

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
const CHECK_GUARD: &str = ".github/workflows/check-guard.yml";
const LABEL_SYNC: &str = ".github/workflows/moai-label-sync.yml";
const RELEASE: &str = ".github/workflows/release.yml";
const LOCAL_CHECK: &str = "tools/local_check.sh";
const PROTECTED: &str = "tools/protected_checks.json";

/// The decided workflow files.
const WORKFLOWS: [&str; 5] = [
    "audit-gate.yml",
    "candidate-target.yml",
    "check-guard.yml",
    "moai-label-sync.yml",
    "release.yml",
];

/// The only write scopes a workflow may hold, as (file, job, scope).
const ALLOWED_WRITES: [(&str, &str, &str); 3] = [
    ("moai-label-sync.yml", "apply", "issues"),
    ("audit-gate.yml", "audit-gate", "statuses"),
    ("check-guard.yml", "check-guard", "issues"),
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
fn workflow_set_is_exactly_the_decided_five() {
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
    for start in [
        "step heavy test bash -c 'RUST_MIN_STACK=8388608 cargo nextest run --offline --locked --no-fail-fast ",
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

fn check_set_runs_the_python_tests(file: &str, text: &str) -> Checked {
    let script = &file_text(file, text)?;
    has(file, script, "unittest discover -v -s tests -p '*_test.py'")
}

#[test]
fn rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch_pinned_text() {
    let script = repo(LOCAL_CHECK);
    check_set_runs_the_python_tests(LOCAL_CHECK, &script).unwrap();
    let without = broken(&script, "unittest discover", "unittest");
    refused(
        check_set_runs_the_python_tests(LOCAL_CHECK, &without),
        LOCAL_CHECK,
        "no `unittest discover",
    );
}

// ---- audit gate ----

/// `reference_text` is `candidate-target.yml`: every action the gate uses is one it pins too.
fn audit_gate_is_read_only(file: &str, text: &str, reference_text: &str) -> Checked {
    let text = &file_text(file, text)?;
    lacks(file, text, "pull_request_target:")?;
    let flow = load(file, text)?;
    keys_are(file, &flow, "on", &["pull_request"])?;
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

/// The reusable job is reported as `<caller job name> / check`.
fn reusable_job_is_named_check(file: &str, text: &str) -> Checked {
    is_text(file, &load(file, text)?, "jobs.check.name", "check")
}

#[test]
fn candidate_check_names_are_the_ones_the_tip_gate_ignores() {
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        reusable_job_is_named_check,
        &[("    name: check\n", "    name: test\n", "`jobs.check.name`")],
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
            &format!("{text}      - name: After\n        run: true\n"),
        ),
        CANDIDATE_TARGET,
        "is not the last step",
    );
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
    for (job_id, job) in map_at(file, &flow, "jobs")? {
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
    Ok(())
}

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
            "    name: check\n".to_string(),
            "    name: check\n    secrets: all\n".to_string(),
            "passes secrets".to_string(),
        ),
        (
            "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1".to_string(),
            "actions/upload-artifact@3d3c42e5aac5ba805825da76410c181273ba90b1".to_string(),
            "holds `upload-artifact`".to_string(),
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

// ---- check-guard ----

fn check_guard_judges_from_the_base(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    lacks(file, text, "pull_request_target:")?;
    let flow = load(file, text)?;
    is(file, &flow, "on.pull_request.branches", &list(&["v4"]))?;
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
                "branches: [v4]",
                "branches: [main]",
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
        .filter(|run| run.contains("python3 tools/check_guard.py"))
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
                "python3 tools/check_guard.py \\",
                "python3 guard.py \\",
                "the guard runs 0 times",
            ),
            (
                "          gh pr view \"$PR_NUMBER\" --repo \"$REPO\" --json body",
                "          python3 tools/check_guard.py\n          gh pr view \"$PR_NUMBER\" --repo \"$REPO\" --json body",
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
    // The step goes behind the last step of the file, where `Tests ran` must stay last.
    assert!(text.ends_with('\n'));
    let step = "      - uses: someone/action@main\n";
    let seen = format!("{text}#\n{step}");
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
        on(LOCAL_CHECK, check_set_runs_the_python_tests),
        on(LABEL_SYNC, label_sync_is_a_dry_run),
        on(RELEASE, no_dropped_platform),
        on(RELEASE, supported_platforms_named),
        on(CANDIDATE_TARGET, candidate_target_is_only_called),
        on(CANDIDATE_TARGET, values_reach_scripts_through_env),
        on(CANDIDATE_TARGET, reusable_job_is_named_check),
        on(CANDIDATE_TARGET, target_checks_out_the_pinned_commit),
        on(CANDIDATE_TARGET, windows_tools_are_checksummed_first),
        on(CANDIDATE_TARGET, no_release_secret_or_write),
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
