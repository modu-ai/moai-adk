//! The workflows under `.github/workflows/`: permissions, pinned actions, the `ci` matrix and its
//! caches, the candidate verification, label sync and check-guard, with the check set script,
//! the candidate summary script and the protected path list they rely on. Each rule takes a file
//! name and its text and names the file when it refuses; each test runs it on the checked-in files
//! and on broken copies. Everything is read offline: nothing here shows how GitHub evaluates an
//! expression, what a token may do or how a run ends. Text that later changes to the workflows
//! and scripts edit sits in the tests ending in `_pinned_text`, and in two whole tests without
//! that ending: `every_scope_step_has_the_commit_it_diffs_against` and
//! `candidate_summary_script_judges_the_same_three_targets`.

use crate::github_yaml_read::{
    crlf, file_text, hidden_breaks_are_refused, not_allowed, read, Yaml,
};
use moai_cli::flow::is_candidate_check;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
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
const CI: &str = ".github/workflows/ci.yml";
const LABEL_SYNC: &str = ".github/workflows/moai-label-sync.yml";
const LOCAL_CHECK: &str = "tools/local_check.sh";
const SUMMARY_SCRIPT: &str = "tools/candidate_summary.py";
const PROTECTED: &str = "tools/protected_checks.json";

/// The decided workflow files.
const WORKFLOWS: [&str; 7] = [
    "audit-gate.yml",
    "candidate-target.yml",
    "candidate.yml",
    "check-guard.yml",
    "ci.yml",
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
const CHECK_NAME: &str = "ci / ${{ matrix.target }} / ${{ matrix.leg }}";
const NEXTEST_STEP: &str = "cargo-nextest (pinned, sha256-checked)";
const EXIT_KEPT: &str = "exit \"${PIPESTATUS[0]}\"";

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

fn step_with_id<'a>(file: &str, steps: &'a [Yaml], id: &str) -> Result<&'a Yaml, String> {
    steps
        .iter()
        .find(|step| step.get("id").and_then(Yaml::str) == Some(id))
        .ok_or_else(|| format!("{file}: no step with id `{id}`"))
}

fn run_of<'a>(file: &str, step: &'a Yaml) -> Result<&'a str, String> {
    text_at(file, step, "run")
}

fn uses_of(step: &Yaml) -> &str {
    step.get("uses").and_then(Yaml::str).unwrap_or("")
}

fn joined_runs(steps: &[Yaml]) -> String {
    steps
        .iter()
        .map(|step| step.get("run").and_then(Yaml::str).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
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
fn workflow_set_is_exactly_the_decided_seven() {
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

// ---- ci ----

fn ci_build_numbers(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    for job in ["check", "windows-build"] {
        let env = at(file, &flow, &format!("jobs.{job}.env"))?;
        is_text(
            file,
            env,
            "MOAI_BUILD_NUMBER",
            "${{ github.run_attempt == '1' && github.run_number || '' }}",
        )?;
        need(
            env.get("MOAI_LOCAL_BUILD").is_none(),
            file,
            format!("job `{job}` sets MOAI_LOCAL_BUILD"),
        )?;
    }
    Ok(())
}

#[test]
fn ci_builds_carry_the_run_number_on_the_first_attempt_only() {
    holds(
        CI,
        &repo(CI),
        ci_build_numbers,
        &[
            (
                "github.run_attempt == '1' && github.run_number || ''",
                "github.run_number",
                "`MOAI_BUILD_NUMBER`",
            ),
            (
                "      CARGO_TERM_COLOR: never\n",
                "      MOAI_LOCAL_BUILD: 1\n",
                "sets MOAI_LOCAL_BUILD",
            ),
        ],
    );
}

fn targets_checkout_and_check_name(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.targets.steps")?;
    let checkout = steps
        .iter()
        .rev()
        .find(|step| matches!(step.get("name"), None | Some(Yaml::Null)))
        .or_else(|| steps.first())
        .ok_or_else(|| format!("{file}: the targets job has no step"))?;
    is_text(file, checkout, "with.ref", BASE_SHA)?;
    is_text(file, &flow, "jobs.check.name", CHECK_NAME)
}

#[test]
fn ci_targets_decide_scope_from_the_base_commit() {
    holds(
        CI,
        &repo(CI),
        targets_checkout_and_check_name,
        &[
            (BASE_SHA, "${{ github.sha }}", "`with.ref`"),
            (
                "name: ci / ${{ matrix.target }} / ${{ matrix.leg }}",
                "name: ci / ${{ matrix.target }}",
                "`jobs.check.name`",
            ),
        ],
    );
}

fn decide_script_text(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.targets.steps")?;
    let script = run_of(file, step(file, steps, "Decide check matrix")?.1)?;
    for needle in [
        "gh api \"repos/$REPO/pulls/$PR_NUMBER/files",
        "previous_filename",
        // The truncation guard reads the true total.
        "changedFiles",
        "tools/ci_scope.py",
        "matrix=\"$full\"",
        "github.event_name",
    ] {
        has(file, script, needle)?;
    }
    // The paths come from the files API.
    lacks(file, script, "git diff --name-only")
}

#[test]
fn ci_targets_decide_scope_from_the_base_commit_pinned_text() {
    holds(
        CI,
        &repo(CI),
        decide_script_text,
        &[
            (
                "gh api \"repos/$REPO/pulls/$PR_NUMBER/files",
                "gh api \"repos/$REPO/pulls/$PR_NUMBER/commits",
                "pulls/$PR_NUMBER/files",
            ),
            ("previous_filename", "old_name", "no `previous_filename`"),
            ("changedFiles", "changed_files", "no `changedFiles`"),
            (
                "python3 tools/ci_scope.py < ",
                "python3 scope.py < ",
                "no `tools/ci_scope.py`",
            ),
            (
                "matrix=\"$full\"",
                "matrix=\"$linux\"",
                "no `matrix=\"$full\"`",
            ),
            (
                "github.event_name",
                "github.event",
                "no `github.event_name`",
            ),
            (
                "ok=0\n",
                "ok=0\n            git diff --name-only\n",
                "holds `git diff --name-only`",
            ),
        ],
    );
}

/// The two include lists of the ci matrix as `(pull request without a platform path, full)`.
fn matrices(file: &str, text: &str) -> Result<(Vec<Value>, Vec<Value>), String> {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.targets.steps")?;
    let run = run_of(file, step_with_id(file, steps, "decide")?)?;
    // Only a pull request enters the classifier: a negated or constant condition would let a
    // push be classified by its paths with the same matrix literals.
    need(
        run.contains("elif [ \"${{ github.event_name }}\" = \"pull_request\" ]; then"),
        file,
        "the decide script lost its pull_request guard",
    )?;
    let first = steps
        .first()
        .ok_or_else(|| format!("{file}: the targets job has no step"))?;
    need(
        first
            .get("with")
            .and_then(|w| w.get("ref"))
            .and_then(Yaml::str)
            == Some(BASE_SHA),
        file,
        "the targets job lost its base checkout",
    )?;
    let include = |name: &str| -> Result<Vec<Value>, String> {
        let prefix = format!("{name}='");
        let found: Vec<&str> = run
            .lines()
            .filter_map(|line| line.strip_prefix(&prefix)?.strip_suffix('\''))
            .collect();
        match found[..] {
            [one] => serde_json::from_str(one).map_err(|e| format!("{file}: `{name}` list: {e}")),
            _ => Err(format!("{file}: {} `{name}` lists", found.len())),
        }
    };
    Ok((include("linux")?, include("full")?))
}

fn field<'a>(file: &str, entry: &'a Value, key: &str) -> Result<&'a str, String> {
    entry[key]
        .as_str()
        .ok_or_else(|| format!("{file}: a matrix entry has no `{key}`"))
}

fn legs(file: &str, entries: &[Value]) -> Result<BTreeSet<(String, String)>, String> {
    entries
        .iter()
        .map(|e| {
            Ok((
                field(file, e, "target")?.to_string(),
                field(file, e, "leg")?.to_string(),
            ))
        })
        .collect()
}

fn runners(file: &str, entries: &[Value]) -> Result<BTreeMap<String, String>, String> {
    entries
        .iter()
        .map(|e| {
            Ok((
                field(file, e, "target")?.to_string(),
                field(file, e, "runner")?.to_string(),
            ))
        })
        .collect()
}

fn full_matrix_after_merge(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    is(file, &flow, "on.push.branches", &list(&["v2026.11.0"]))?;
    at(file, &flow, "on.workflow_dispatch")?;
    is_text(
        file,
        &flow,
        "concurrency.cancel-in-progress",
        "${{ github.event_name == 'pull_request' }}",
    )?;
    need(
        text_at(file, &flow, "concurrency.group")?.contains("github.sha"),
        file,
        "`concurrency.group` has no github.sha",
    )?;
    is_text(
        file,
        &flow,
        "jobs.windows-build.if",
        "${{ github.event_name != 'pull_request' || startsWith(github.head_ref, 'release/') }}",
    )?;
    need(
        at(file, &flow, "jobs.check")?.get("if").is_none(),
        file,
        "job `check` has an `if`",
    )
}

#[test]
fn rc_ci_moves_the_full_matrix_after_merge_without_cancelling_it() {
    holds(
        CI,
        &repo(CI),
        full_matrix_after_merge,
        &[
            (
                "  push:\n    branches: [v2026.11.0]",
                "  push:\n    branches: [main]",
                "`on.push.branches`",
            ),
            (
                "  workflow_dispatch:\n",
                "",
                "nothing at `on.workflow_dispatch`",
            ),
            (
                "cancel-in-progress: ${{ github.event_name == 'pull_request' }}",
                "cancel-in-progress: true",
                "`concurrency.cancel-in-progress`",
            ),
            (
                "github.event.pull_request.number || github.sha",
                "github.event.pull_request.number || github.ref",
                "has no github.sha",
            ),
            (
                "if: ${{ github.event_name != 'pull_request' || startsWith(github.head_ref, 'release/') }}",
                "if: ${{ github.event_name != 'pull_request' }}",
                "`jobs.windows-build.if`",
            ),
            (
                "    needs: [targets]\n    runs-on: ${{ matrix.runner }}",
                "    needs: [targets]\n    if: false\n    runs-on: ${{ matrix.runner }}",
                "job `check` has an `if`",
            ),
        ],
    );
}

fn macos_waits_are_replaced(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let concurrency = at(file, &flow, "jobs.check.concurrency")?;
    is(file, concurrency, "cancel-in-progress", &Yaml::Bool(false))?;
    let group: Vec<&str> = text_at(file, concurrency, "group")?
        .split_whitespace()
        .collect();
    need(
        group.join(" ")
            == "${{ github.event_name == 'push' && github.run_attempt == '1' \
                && startsWith(matrix.target, 'macos-') \
                && format('ci-push-{0}-{1}', matrix.target, matrix.leg) \
                || format('ci-run-{0}-{1}-{2}-{3}', github.run_id, github.run_attempt, \
                matrix.target, matrix.leg) }}",
        file,
        "`jobs.check.concurrency.group` is not the per macOS target and leg group",
    )?;
    let (_, after_merge) = matrices(file, text)?;
    let mut shared = Vec::new();
    for entry in &after_merge {
        let target = field(file, entry, "target")?;
        if target.starts_with("macos-") {
            shared.push((target, field(file, entry, "leg")?));
        }
    }
    shared.sort_unstable();
    need(
        shared == [("macos-arm64", "nextest"), ("macos-arm64", "rest")],
        file,
        format!("the shared macOS entries are {shared:?}"),
    )?;
    for job in ["ci", "windows-build"] {
        need(
            at(file, &flow, &format!("jobs.{job}"))?
                .get("concurrency")
                .is_none(),
            file,
            format!("job `{job}` has its own concurrency"),
        )?;
    }
    Ok(())
}

#[test]
fn rc_ci_post_merge_macos_waits_are_replaced_by_a_newer_merge() {
    holds(
        CI,
        &repo(CI),
        macos_waits_are_replaced,
        &[
            (
                "      cancel-in-progress: false\n    strategy:",
                "      cancel-in-progress: true\n    strategy:",
                "`cancel-in-progress`",
            ),
            (
                "&& github.run_attempt == '1'\n",
                "\n",
                "not the per macOS target and leg group",
            ),
            (
                "{\"target\":\"macos-arm64\",\"runner\":\"macos-15\",\"timeout\":45,\"leg\":\"rest\"}",
                "{\"target\":\"macos-arm64\",\"runner\":\"macos-15\",\"timeout\":45,\"leg\":\"other\"}",
                "the shared macOS entries",
            ),
            (
                "    name: windows-build\n",
                "    name: windows-build\n    concurrency: x\n",
                "job `windows-build` has its own concurrency",
            ),
            (
                "  ci:\n    name: ci\n",
                "  ci:\n    name: ci\n    concurrency: x\n",
                "job `ci` has its own concurrency",
            ),
        ],
    );
}

fn scope_steps_have_their_base(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let mut seen = Vec::new();
    for (name, job) in map_at(file, &flow, "jobs")? {
        let steps = job_steps(file, job)?;
        let Some(scope) = steps.iter().position(|step| {
            step.get("name")
                .and_then(Yaml::str)
                .is_some_and(|n| n.starts_with("Scope (docs-only"))
        }) else {
            continue;
        };
        seen.push(name.as_str());
        need(
            run_of(file, &steps[scope])?.contains("HEAD~1"),
            file,
            format!("job `{name}`: the scope step does not diff against HEAD~1"),
        )?;
        let checkout = steps
            .iter()
            .position(|step| uses_of(step).starts_with("actions/checkout@"))
            .filter(|checkout| *checkout < scope)
            .ok_or_else(|| format!("{file}: job `{name}`: no checkout before the scope step"))?;
        let depth = steps[checkout]
            .get("with")
            .and_then(|with| with.get("fetch-depth"));
        need(
            matches!(depth, Some(Yaml::Int(n)) if *n == 0 || *n >= 2),
            file,
            format!("job `{name}`: fetch-depth {depth:?}"),
        )?;
    }
    seen.sort_unstable();
    need(
        seen == ["check", "windows-build"],
        file,
        format!("the jobs with a scope step are {seen:?}"),
    )
}

#[test]
fn every_scope_step_has_the_commit_it_diffs_against() {
    holds(
        CI,
        &repo(CI),
        scope_steps_have_their_base,
        &[
            (
                "|| 'HEAD~1' }}\"\n          # --no-renames",
                "|| 'HEAD' }}\"\n          # --no-renames",
                "does not diff against HEAD~1",
            ),
            ("fetch-depth: 2", "fetch-depth: 1", "fetch-depth Some"),
            (
                "          fetch-depth: 2\n",
                "          clean: true\n",
                "fetch-depth None",
            ),
            (
                "      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n        with:\n          persist-credentials: false\n          # The scope step",
                "      - uses: other/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n        with:\n          persist-credentials: false\n          # The scope step",
                "no checkout before the scope step",
            ),
            (
                "      - name: Scope (docs-only detection)\n        shell: bash\n        run: |\n          CI_SCOPE=full\n          base=\"${{ github.event.pull_request.base.sha || 'HEAD~1' }}\"\n          # --no-renames (#2538 B1): a rename must reach the classifier as\n          # delete(old)+add(new) so renaming or deleting a test-consumed doc still\n          # exposes the denied source path; plain --name-only omits the source.\n          if paths=\"$(git diff --name-only --no-renames \"${base}...${GITHUB_SHA}\" 2>/dev/null)\"; then\n            result=\"$(printf '%s\\n' \"$paths\" | python3 tools/ci_scope.py)\"",
                "      - name: Other\n        shell: bash\n        run: |\n          CI_SCOPE=full\n          if true; then\n            result=x",
                "the jobs with a scope step are",
            ),
        ],
    );
}

fn cache_is_written_after_merge(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check.steps")?;
    let (cache_at, cache) = step(file, steps, "Dependency cache")?;
    need(
        pinned_to_sha(uses_of(cache), "Swatinem/rust-cache"),
        file,
        "the dependency cache is not the pinned Swatinem/rust-cache",
    )?;
    is_text(
        file,
        cache,
        "with.save-if",
        "${{ github.event_name == 'push' }}",
    )?;
    is_text(file, cache, "with.key", "leg-${{ matrix.leg }}")?;
    let (check_at, check) = step(file, steps, "Check set")?;
    need(
        cache_at < check_at,
        file,
        "the dependency cache comes after the check set",
    )?;
    let script = run_of(file, check)?;
    has(file, script, "cargo fetch --locked")?;
    lacks(file, script, "dependencies: no cache")
}

#[test]
fn rc_ci_dependency_cache_is_written_only_by_post_merge_runs() {
    holds(
        CI,
        &repo(CI),
        cache_is_written_after_merge,
        &[
            (
                "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0",
                "Swatinem/rust-cache@v2",
                "not the pinned Swatinem/rust-cache",
            ),
            (
                "save-if: ${{ github.event_name == 'push' }}",
                "save-if: true",
                "`with.save-if`",
            ),
            (
                "key: leg-${{ matrix.leg }}",
                "key: leg",
                "`with.key`",
            ),
            (
                "      - name: Dependency cache\n",
                "      - name: Check set\n        run: cargo fetch --locked\n      - name: Dependency cache\n",
                "2 steps named `Check set`",
            ),
            (
                "cargo fetch --locked",
                "cargo fetch",
                "no `cargo fetch --locked`",
            ),
            (
                "set -u\n          # Docs-only light CI",
                "set -u\n          echo 'dependencies: no cache'\n          # Docs-only light CI",
                "holds `dependencies: no cache`",
            ),
        ],
    );
    // The cache step moved behind the check set.
    let text = repo(CI);
    let moved = broken(
        &broken(
            &text,
            "- name: Dependency cache\n",
            "- name: Early cache\n",
        ),
        "      - name: Smoke harness (install, update)\n",
        "      - name: Dependency cache\n        uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0\n        with:\n          key: leg-${{ matrix.leg }}\n          save-if: ${{ github.event_name == 'push' }}\n      - name: Smoke harness (install, update)\n",
    );
    refused(
        cache_is_written_after_merge(CI, &moved),
        CI,
        "comes after the check set",
    );
}

/// A line that names `target` in a `case` pattern and gives it a 64-hex `sum=`.
fn sum_pinned(script: &str, target: &str) -> bool {
    script.lines().any(|line| {
        [")", "|"].iter().any(|end| {
            let pattern = format!("{target}{end}");
            line.split_once(&pattern).is_some_and(|(_, rest)| {
                rest.split("sum=").skip(1).any(|after| {
                    let digits = after
                        .find(|c: char| !c.is_ascii_hexdigit())
                        .unwrap_or(after.len());
                    is_hex(&after[..digits], 64)
                })
            })
        })
    })
}

fn nextest_is_pinned(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check.steps")?;
    let (install_at, install) = step(file, steps, NEXTEST_STEP)?;
    let script = run_of(file, install)?;
    has(file, script, "version=0.9.151")?;
    has(file, script, "releases/download/cargo-nextest-${version}/")?;
    let (_, after_merge) = matrices(file, text)?;
    for entry in &after_merge {
        let target = field(file, entry, "target")?;
        need(
            sum_pinned(script, target),
            file,
            format!("no sha256 recorded for {target}"),
        )?;
    }
    has(file, script, "if [ \"$actual\" != \"$sum\" ]; then")?;
    let falls_back = script
        .split("||")
        .skip(1)
        .any(|rest| rest.trim_start().starts_with("true"))
        || script.contains("cargo install");
    need(!falls_back, file, "the nextest install has a fallback")?;
    let (check_at, check) = step(file, steps, "Check set")?;
    need(
        install_at < check_at,
        file,
        "nextest is installed after the check set",
    )?;
    has(file, run_of(file, check)?, "bash tools/local_check.sh")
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
        CI,
        &repo(CI),
        nextest_is_pinned,
        &[
            (
                "version=0.9.151",
                "version=latest",
                "no `version=0.9.151`",
            ),
            (
                "releases/download/cargo-nextest-${version}/",
                "releases/latest/",
                "no `releases/download",
            ),
            (
                "sum=d1d7d025d4bfc9fb154cd76aea3949bd78534829a0589abefa6e5dd4edb135dd ;;",
                "sum=d1d7 ;;",
                "no sha256 recorded for macos-arm64",
            ),
            (
                "if [ \"$actual\" != \"$sum\" ]; then",
                "if false; then",
                "no `if [",
            ),
            (
                "cargo nextest --version",
                "cargo nextest --version ||  true",
                "has a fallback",
            ),
            (
                "cargo nextest --version",
                "cargo install cargo-nextest",
                "has a fallback",
            ),
            (
                "bash tools/local_check.sh",
                "bash other.sh",
                "no `bash tools/local_check.sh`",
            ),
            (
                "      - name: cargo-nextest (pinned, sha256-checked)\n",
                "      - name: Check set\n        run: bash tools/local_check.sh\n      - name: cargo-nextest (pinned, sha256-checked)\n",
                "2 steps named `Check set`",
            ),
        ],
    );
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

fn two_legs_per_target(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let check = at(file, &flow, "jobs.check")?;
    is_text(file, check, "name", CHECK_NAME)?;
    is_text(
        file,
        check,
        "strategy.matrix.include",
        "${{ fromJSON(needs.targets.outputs.matrix) }}",
    )?;
    let (on_pr, after_merge) = matrices(file, text)?;
    let want = |targets: &[&str]| -> BTreeSet<(String, String)> {
        targets
            .iter()
            .flat_map(|t| ["nextest", "rest"].map(|leg| (t.to_string(), leg.to_string())))
            .collect()
    };
    need(
        legs(file, &on_pr)? == want(&["linux-x86_64"]),
        file,
        "the pull request matrix is not linux-x86_64 times the two legs",
    )?;
    need(
        legs(file, &after_merge)? == want(&["linux-x86_64", "macos-arm64"]),
        file,
        "the full matrix is not both targets times the two legs",
    )?;
    for entry in &after_merge {
        let mac = field(file, entry, "target")? == "macos-arm64";
        let runner = if mac { "macos-15" } else { "ubuntu-24.04" };
        need(
            entry["runner"] == runner && entry["timeout"] == if mac { 45 } else { 30 },
            file,
            format!("a matrix entry has the wrong runner or timeout: {entry}"),
        )?;
    }
    let steps = seq_at(file, check, "steps")?;
    is_text(
        file,
        step(file, steps, NEXTEST_STEP)?.1,
        "if",
        "${{ env.CI_SCOPE == 'full' && matrix.leg == 'nextest' }}",
    )?;
    let (_, check_set) = step(file, steps, "Check set")?;
    is_text(file, check_set, "env.LOCAL_CHECK_LEG", "${{ matrix.leg }}")?;
    let run = run_of(file, check_set)?;
    lacks(file, run, "matrix.leg")?;
    has(file, run, "bash tools/local_check.sh")?;
    at(file, check, "env.MOAI_BUILD_NUMBER").map(|_| ())
}

#[test]
fn rc_ci_runs_every_target_as_a_nextest_and_a_rest_leg() {
    holds(
        CI,
        &repo(CI),
        two_legs_per_target,
        &[
            (
                "name: ci / ${{ matrix.target }} / ${{ matrix.leg }}",
                "name: ci / ${{ matrix.target }}",
                "`name`",
            ),
            (
                "include: ${{ fromJSON(needs.targets.outputs.matrix) }}",
                "include: []",
                "`strategy.matrix.include`",
            ),
            (
                "linux='[{\"target\":\"linux-x86_64\",\"runner\":\"ubuntu-24.04\",\"timeout\":30,\"leg\":\"nextest\"},",
                "linux='[",
                "the pull request matrix",
            ),
            (
                "{\"target\":\"macos-arm64\",\"runner\":\"macos-15\",\"timeout\":45,\"leg\":\"nextest\"},",
                "",
                "the full matrix is not",
            ),
            (
                "\"runner\":\"macos-15\"",
                "\"runner\":\"macos-14\"",
                "wrong runner or timeout",
            ),
            ("\"timeout\":45", "\"timeout\":40", "wrong runner or timeout"),
            (
                "if: ${{ env.CI_SCOPE == 'full' && matrix.leg == 'nextest' }}",
                "if: ${{ env.CI_SCOPE == 'full' }}",
                "`if`",
            ),
            (
                "LOCAL_CHECK_LEG: ${{ matrix.leg }}",
                "LOCAL_CHECK_LEG: rest",
                "`env.LOCAL_CHECK_LEG`",
            ),
            (
                "summary=\"$GITHUB_STEP_SUMMARY\"\n          failed=0",
                "summary=\"${{ matrix.leg }}\"\n          failed=0",
                "holds `matrix.leg`",
            ),
            (
                "bash tools/local_check.sh",
                "bash other.sh",
                "no `bash tools/local_check.sh`",
            ),
            (
                "      MOAI_BUILD_NUMBER: ${{ github.run_attempt == '1' && github.run_number || '' }}\n    steps:\n      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n        with:\n          persist-credentials: false\n          fetch-depth: 0",
                "      OTHER: 1\n    steps:\n      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n        with:\n          persist-credentials: false\n          fetch-depth: 0",
                "nothing at `env.MOAI_BUILD_NUMBER`",
            ),
        ],
    );
}

fn rest_leg_build_and_summary_rows(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.check.steps")?;
    let (build_at, build) = step(file, steps, "Build moai (unittest input)")?;
    is_text(
        file,
        build,
        "if",
        "${{ env.CI_SCOPE == 'full' && matrix.leg == 'rest' }}",
    )?;
    is_text(file, build, "run", "cargo build --locked --bin moai")?;
    let (check_at, check_set) = step(file, steps, "Check set")?;
    need(
        build_at < check_at,
        file,
        "moai is built after the check set",
    )?;
    // Each leg's job summary keeps its own macOS-only rows.
    let run = run_of(file, check_set)?;
    let first = index_of(file, run, "[ \"${LOCAL_CHECK_LEG:-}\" != rest ]")?;
    let second = index_of(file, run, "[ \"${LOCAL_CHECK_LEG:-}\" != nextest ]")?;
    let rust_rows = index_of(file, run, "for t in e2e_never_writes_outside_temp_home")?;
    let python_rows = index_of(file, run, "for t in e2e_host_claude_verdict_test")?;
    need(
        first < rust_rows && rust_rows < second && second < python_rows,
        file,
        "a leg's summary rows are outside its own guard",
    )
}

#[test]
fn rc_ci_runs_every_target_as_a_nextest_and_a_rest_leg_pinned_text() {
    holds(
        CI,
        &repo(CI),
        rest_leg_build_and_summary_rows,
        &[
            (
                "if: ${{ env.CI_SCOPE == 'full' && matrix.leg == 'rest' }}",
                "if: ${{ env.CI_SCOPE == 'full' }}",
                "`if`",
            ),
            (
                "run: cargo build --locked --bin moai",
                "run: cargo check",
                "`run`",
            ),
            (
                "      - name: Build moai (unittest input)\n",
                "      - name: Check set\n        run: x\n      - name: Build moai (unittest input)\n",
                "2 steps named `Check set`",
            ),
            (
                "\"${LOCAL_CHECK_LEG:-}\" != rest",
                "\"${LOCAL_CHECK_LEG:-}\" != other",
                "!= rest ]`",
            ),
            (
                "\"${LOCAL_CHECK_LEG:-}\" != nextest",
                "\"${LOCAL_CHECK_LEG:-}\" != other",
                "!= nextest ]`",
            ),
            (
                "for t in e2e_never_writes_outside_temp_home",
                "for t in other",
                "no `for t in e2e_never",
            ),
            (
                "for t in e2e_host_claude_verdict_test",
                "for t in other",
                "no `for t in e2e_host",
            ),
            (
                "echo \"### macOS-only cases\"",
                "for t in e2e_host_claude_verdict_test; do :; done",
                "outside its own guard",
            ),
        ],
    );
}

fn integration_branch_check(ci: &str, text: &str, script: &str) -> Checked {
    let script = &file_text(LOCAL_CHECK, script)?;
    let flow = load(ci, text)?;
    is(
        ci,
        &flow,
        "on.pull_request.branches",
        &list(&["v2026.11.0"]),
    )?;
    is_text(ci, &flow, "jobs.ci.name", "ci")?;
    let runs = joined_runs(seq_at(ci, &flow, "jobs.check.steps")?);
    has(ci, &runs, "bash tools/local_check.sh")?;
    let all = format!("{runs}\n{script}");
    for command in [
        "cargo test --offline --locked",
        "cargo clippy --offline --locked --all-targets -- -D warnings",
        "cargo fmt --check",
        "git diff --check",
        "GITHUB_STEP_SUMMARY",
    ] {
        has(ci, &all, command)?;
    }
    Ok(())
}

#[test]
fn rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch() {
    let script = repo(LOCAL_CHECK);
    let ci = repo(CI);
    holds(
        CI,
        &ci,
        |file, text| integration_branch_check(file, text, &script),
        &[
            (
                "  pull_request:\n    branches: [v2026.11.0]",
                "  pull_request:\n    branches: [main]",
                "`on.pull_request.branches`",
            ),
            (
                "  ci:\n    name: ci\n",
                "  ci:\n    name: all\n",
                "`jobs.ci.name`",
            ),
            (
                "bash tools/local_check.sh",
                "bash other.sh",
                "no `bash tools/local_check.sh`",
            ),
        ],
    );
    // The commands are looked for in the workflow's runs and in the check set script.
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
        let text = ci.replace(command, other);
        let without = broken(&script, command, other);
        refused(
            integration_branch_check(CI, &text, &without),
            CI,
            &format!("no `{command}`"),
        );
    }
}

fn check_set_runs_the_python_tests(ci: &str, text: &str, script: &str) -> Checked {
    let script = &file_text(LOCAL_CHECK, script)?;
    let flow = load(ci, text)?;
    let runs = joined_runs(seq_at(ci, &flow, "jobs.check.steps")?);
    has(
        ci,
        &format!("{runs}\n{script}"),
        "unittest discover -v -s tests -p '*_test.py'",
    )
}

#[test]
fn rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch_pinned_text() {
    let ci = repo(CI);
    let script = repo(LOCAL_CHECK);
    check_set_runs_the_python_tests(CI, &ci, &script).unwrap();
    let without = broken(&script, "unittest discover", "unittest");
    refused(
        check_set_runs_the_python_tests(CI, &ci, &without),
        CI,
        "no `unittest discover",
    );
}

fn supported_targets_all_count(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let check = at(file, &flow, "jobs.check")?;
    is(file, check, "strategy.fail-fast", &Yaml::Bool(false))?;
    is(file, check, "needs", &list(&["targets"]))?;
    let (on_pr, after_merge) = matrices(file, text)?;
    let want: BTreeMap<String, String> = TARGETS[..2]
        .iter()
        .map(|(t, r)| (t.to_string(), r.to_string()))
        .collect();
    need(
        runners(file, &after_merge)? == want,
        file,
        "the full matrix does not name the supported targets and runners",
    )?;
    let linux: Vec<&Value> = after_merge
        .iter()
        .filter(|e| e["target"] == "linux-x86_64")
        .collect();
    need(
        on_pr.iter().collect::<Vec<_>>() == linux,
        file,
        "the pull request matrix is not the linux entries of the full one",
    )?;
    is_text(file, check, "runs-on", "${{ matrix.runner }}")?;
    let mut caps = BTreeMap::new();
    for entry in &after_merge {
        caps.insert(field(file, entry, "target")?, entry["timeout"].as_i64());
    }
    need(
        caps == BTreeMap::from([("linux-x86_64", Some(30)), ("macos-arm64", Some(45))]),
        file,
        format!("the timeout caps are {caps:?}"),
    )?;
    is_text(file, check, "timeout-minutes", "${{ matrix.timeout }}")?;
    let aggregate = at(file, &flow, "jobs.ci")?;
    is(
        file,
        aggregate,
        "needs",
        &list(&["check", "ci-verdict", "windows-x86_64", "targets"]),
    )?;
    is_text(
        file,
        &flow,
        "jobs.windows-x86_64.uses",
        "./.github/workflows/candidate-target.yml",
    )?;
    is_text(
        file,
        &flow,
        "jobs.windows-x86_64.if",
        "${{ needs.targets.outputs.release == 'true' }}",
    )?;
    is_text(
        file,
        &flow,
        "jobs.targets.outputs.release",
        "${{ steps.decide.outputs.release }}",
    )?;
    // Runs after a failed target, not after a cancellation; skipped only when superseded.
    is_text(
        file,
        aggregate,
        "if",
        "${{ !cancelled() && needs.ci-verdict.outputs.state != 'superseded' }}",
    )?;
    has(
        file,
        &joined_runs(seq_at(file, aggregate, "steps")?),
        "[ \"${{ needs.check.result }}\" = \"success\" ]",
    )
}

#[test]
fn rc_ci_runs_the_supported_targets_and_fails_when_any_fails() {
    holds(
        CI,
        &repo(CI),
        supported_targets_all_count,
        &[
            (
                "fail-fast: false",
                "fail-fast: true",
                "`strategy.fail-fast`",
            ),
            (
                "    needs: [targets]\n    runs-on: ${{ matrix.runner }}",
                "    needs: []\n    runs-on: ${{ matrix.runner }}",
                "`needs`",
            ),
            (
                "\"runner\":\"macos-15\"",
                "\"runner\":\"macos-14\"",
                "supported targets and runners",
            ),
            (
                "linux='[{\"target\":\"linux-x86_64\",\"runner\":\"ubuntu-24.04\",\"timeout\":30,",
                "linux='[{\"target\":\"linux-x86_64\",\"runner\":\"ubuntu-24.04\",\"timeout\":31,",
                "not the linux entries",
            ),
            (
                "runs-on: ${{ matrix.runner }}",
                "runs-on: ubuntu-24.04",
                "`runs-on`",
            ),
            ("\"timeout\":45", "\"timeout\":40", "the timeout caps"),
            (
                "timeout-minutes: ${{ matrix.timeout }}",
                "timeout-minutes: 60",
                "`timeout-minutes`",
            ),
            (
                "needs: [check, ci-verdict, windows-x86_64, targets]",
                "needs: [check, ci-verdict, targets]",
                "`needs`",
            ),
            (
                "uses: ./.github/workflows/candidate-target.yml",
                "uses: ./.github/workflows/candidate.yml",
                "`jobs.windows-x86_64.uses`",
            ),
            (
                "if: ${{ needs.targets.outputs.release == 'true' }}",
                "if: false",
                "`jobs.windows-x86_64.if`",
            ),
            (
                "release: ${{ steps.decide.outputs.release }}",
                "release: false",
                "`jobs.targets.outputs.release`",
            ),
            (
                "if: ${{ !cancelled() && needs.ci-verdict.outputs.state != 'superseded' }}",
                "if: ${{ always() }}",
                "`if`",
            ),
            (
                "[ \"${{ needs.check.result }}\" = \"success\" ]",
                "true",
                "no `[ \"${{ needs.check.result }}",
            ),
        ],
    );
}

fn superseded_verdict(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let verdict = at(file, &flow, "jobs.ci-verdict")?;
    is(file, verdict, "needs", &list(&["check"]))?;
    is_text(
        file,
        verdict,
        "if",
        "${{ !cancelled() && github.event_name == 'push' && needs.check.result == 'cancelled' }}",
    )?;
    is_map(
        file,
        verdict,
        "permissions",
        &[
            ("actions", s("read")),
            ("checks", s("read")),
            ("contents", s("read")),
        ],
    )?;
    is_map(
        file,
        verdict,
        "outputs",
        &[("state", s("${{ steps.verdict.outputs.state }}"))],
    )?;
    let step = step_with_id(file, seq_at(file, verdict, "steps")?, "verdict")?;
    is_text(file, step, "env.CHECK_RESULT", "${{ needs.check.result }}")?;
    is_text(file, step, "env.EVENT", "${{ github.event_name }}")?;
    need(
        verdict.get("concurrency").is_none(),
        file,
        "job `ci-verdict` has its own concurrency",
    )
}

#[test]
fn rc_ci_reads_a_superseded_push_run_as_neutral_only_through_the_verdict() {
    holds(
        CI,
        &repo(CI),
        superseded_verdict,
        &[
            ("    needs: [check]\n", "    needs: [targets]\n", "`needs`"),
            ("&& needs.check.result == 'cancelled' }}", "}}", "`if`"),
            (
                "      actions: read\n",
                "      actions: write\n",
                "`permissions`",
            ),
            (
                "state: ${{ steps.verdict.outputs.state }}",
                "state: superseded",
                "`outputs`",
            ),
            (
                "CHECK_RESULT: ${{ needs.check.result }}",
                "CHECK_RESULT: cancelled",
                "`env.CHECK_RESULT`",
            ),
            (
                "EVENT: ${{ github.event_name }}",
                "EVENT: push",
                "`env.EVENT`",
            ),
            (
                "    name: ci-verdict\n",
                "    name: ci-verdict\n    concurrency: x\n",
                "has its own concurrency",
            ),
        ],
    );
}

fn superseded_script_text(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.ci-verdict.steps")?;
    let run = run_of(file, step_with_id(file, steps, "verdict")?)?;
    has(file, run, "python3 -I tools/ci_superseded.py")?;
    has(file, run, EXIT_KEPT)
}

#[test]
fn rc_ci_reads_a_superseded_push_run_as_neutral_only_through_the_verdict_pinned_text() {
    holds(
        CI,
        &repo(CI),
        superseded_script_text,
        &[
            (
                "python3 -I tools/ci_superseded.py",
                "python3 tools/ci_superseded.py",
                "no `python3 -I tools/ci_superseded.py`",
            ),
            (EXIT_KEPT, "exit 0", "no `exit"),
        ],
    );
}

// ---- audit gate ----

fn audit_gate_is_read_only(file: &str, text: &str, ci_text: &str) -> Checked {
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
    let ci = load(CI, ci_text)?;
    let mut ci_uses = BTreeSet::new();
    for (_, job) in map_at(CI, &ci, "jobs")? {
        for step in job_steps(CI, job)? {
            ci_uses.extend(step.get("uses").and_then(Yaml::str));
        }
    }
    let steps = seq_at(file, job, "steps")?;
    let uses: Vec<&str> = steps
        .iter()
        .filter(|step| step.get("uses").is_some())
        .map(uses_of)
        .collect();
    need(
        !uses.is_empty() && uses.iter().all(|u| ci_uses.contains(u)),
        file,
        format!("uses an action ci does not use: {uses:?}"),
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
    let ci = repo(CI);
    holds(
        AUDIT_GATE,
        &repo(AUDIT_GATE),
        |file, text| audit_gate_is_read_only(file, text, &ci),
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
                "an action ci does not use",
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

/// `text` is `ci.yml` followed by `candidate.yml`.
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
    let ci = repo(CI);
    for gone in [
        "macos-15-intel",
        "macos-x86_64",
        "x86_64-apple-darwin",
        "ubuntu-24.04-arm",
        "linux-arm64",
        "aarch64-unknown-linux-gnu",
    ] {
        refused(
            no_dropped_platform(CI, &format!("{ci}# {gone}\n")),
            CI,
            &format!("holds `{gone}`"),
        );
    }
    let both = format!("{ci}{}", repo(CANDIDATE));
    holds(
        CI,
        &both,
        supported_platforms_named,
        &[
            ("linux-x86_64", "linux", "no `linux-x86_64`"),
            ("macos-arm64", "macos", "no `macos-arm64`"),
            ("windows-2025", "windows", "no `windows-2025`"),
        ],
    );
}

// ---- candidate verification ----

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

fn candidate_starts_from_its_branch(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    keys_are(file, &flow, "on", &["push"])?;
    is_map(
        file,
        &flow,
        "on.push",
        &[("branches", list(&["candidate/**"]))],
    )?;
    no_concurrency(file, &flow)?;
    let pin = at(file, &flow, "jobs.pin")?;
    let steps = seq_at(file, pin, "steps")?;
    need(steps.len() == 1, file, "the pin job is not one step")?;
    is_map(
        file,
        &steps[0],
        "env",
        &[
            ("REF_NAME", s("${{ github.ref_name }}")),
            ("PUSHED", s("${{ github.sha }}")),
        ],
    )?;
    let run = run_of(file, &steps[0])?;
    has(file, run, "^candidate/[0-9a-f]{40}$")?;
    has(file, run, "[ \"$named\" != \"$PUSHED\" ]")?;
    is_map(
        file,
        pin,
        "outputs",
        &[("sha", s("${{ steps.pin.outputs.sha }}"))],
    )
}

fn candidate_target_is_only_called(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    keys_are(file, &flow, "on", &["workflow_call"])?;
    no_concurrency(file, &flow)
}

#[test]
fn candidate_verification_starts_only_from_a_push_to_a_candidate_branch() {
    holds(
        CANDIDATE,
        &repo(CANDIDATE),
        candidate_starts_from_its_branch,
        &[
            ("on:\n", "on:\n  workflow_dispatch:\n", "`on` has the keys"),
            (
                "branches: ['candidate/**']",
                "branches: ['candidate/**', 'main']",
                "`on.push`",
            ),
            ("jobs:\n", "concurrency: x\n\njobs:\n", "has concurrency"),
            (
                "    name: candidate / pin\n",
                "    name: candidate / pin\n    concurrency: x\n",
                "job `pin` has concurrency",
            ),
            (
                "      - name: Branch name carries the pushed commit\n",
                "      - run: true\n      - name: Branch name carries the pushed commit\n",
                "not one step",
            ),
            (
                "PUSHED: ${{ github.sha }}",
                "PUSHED: ${{ github.ref }}",
                "`env`",
            ),
            ("^candidate/[0-9a-f]{40}$", "^candidate/", "no `^candidate/"),
            ("[ \"$named\" != \"$PUSHED\" ]", "false", "no `[ \"$named\""),
            (
                "sha: ${{ steps.pin.outputs.sha }}",
                "sha: ${{ github.sha }}",
                "`outputs`",
            ),
        ],
    );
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
    for (file, from) in [
        (CANDIDATE, "named=\"${REF_NAME#candidate/}\""),
        (CANDIDATE_TARGET, "echo \"candidate commit: $head\""),
    ] {
        holds(
            file,
            &repo(file),
            values_reach_scripts_through_env,
            &[(
                from,
                "echo \"${{ github.ref_name }}\"",
                "an expression inside a run script",
            )],
        );
    }
}

fn three_targets_one_verdict(file: &str, text: &str, ci_text: &str) -> Checked {
    let ci_text = &file_text(CI, ci_text)?;
    let flow = load(file, text)?;
    let mut jobs = vec!["pin", "candidate"];
    jobs.extend(TARGETS.map(|(target, _)| target));
    keys_are(file, &flow, "jobs", &jobs)?;
    let (_, after_merge) = matrices(CI, ci_text)?;
    for (key, runner) in TARGETS {
        let job = at(file, &flow, &format!("jobs.{key}"))?;
        is_text(
            file,
            job,
            "uses",
            "./.github/workflows/candidate-target.yml",
        )?;
        is(file, job, "needs", &list(&["pin"]))?;
        is_text(file, job, "name", &format!("candidate / {key}"))?;
        is_text(file, job, "with.sha", "${{ needs.pin.outputs.sha }}")?;
        is_text(file, job, "with.target", key)?;
        is_text(file, job, "with.runner", runner)?;
        let sum = text_at(file, job, "with.nextest_sha256")?;
        need(
            is_hex(sum, 64),
            file,
            format!("job `{key}`: `{sum}` is no sha256"),
        )?;
        // The Unix targets carry the same nextest pins as ci.
        if !key.starts_with("windows") {
            need(
                ci_text.contains(sum),
                file,
                format!("job `{key}`: ci does not carry its nextest pin"),
            )?;
        }
    }
    is_text(
        file,
        &flow,
        "jobs.windows-x86_64.with.nextest_asset",
        "x86_64-pc-windows-msvc",
    )?;
    let unix: BTreeMap<String, String> = TARGETS
        .iter()
        .filter(|(target, _)| !target.starts_with("windows"))
        .map(|(t, r)| (t.to_string(), r.to_string()))
        .collect();
    need(
        runners(CI, &after_merge)? == unix,
        file,
        "the Unix targets and runners differ from ci",
    )?;
    let summary = at(file, &flow, "jobs.candidate")?;
    is_text(file, summary, "name", "candidate")?;
    is_text(file, summary, "if", "${{ !cancelled() }}")?;
    let needs: BTreeSet<Option<&str>> = seq_at(file, summary, "needs")?
        .iter()
        .map(Yaml::str)
        .collect();
    let want: BTreeSet<Option<&str>> = std::iter::once("pin")
        .chain(TARGETS.map(|(target, _)| target))
        .map(Some)
        .collect();
    need(
        needs == want,
        file,
        "the verdict does not need pin and all targets",
    )?;
    let steps = seq_at(file, summary, "steps")?;
    need(steps.len() == 2, file, "the verdict job is not two steps")?;
    let (_, verdict) = step(file, steps, "Verdict")?;
    is_map(
        file,
        verdict,
        "env",
        &[("NEEDS", s("${{ toJSON(needs) }}"))],
    )
}

#[test]
fn candidate_runs_the_three_targets_and_one_verdict_needs_all_of_them() {
    let ci = repo(CI);
    holds(
        CANDIDATE,
        &repo(CANDIDATE),
        |file, text| three_targets_one_verdict(file, text, &ci),
        &[
            (
                "jobs:\n",
                "jobs:\n  extra:\n    name: x\n",
                "`jobs` has the keys",
            ),
            (
                "uses: ./.github/workflows/candidate-target.yml\n    with:\n      sha: ${{ needs.pin.outputs.sha }}\n      target: linux-x86_64",
                "uses: ./other.yml\n    with:\n      sha: ${{ needs.pin.outputs.sha }}\n      target: linux-x86_64",
                "`uses`",
            ),
            (
                "    name: candidate / macos-arm64\n    needs: [pin]",
                "    name: candidate / macos-arm64\n    needs: []",
                "`needs`",
            ),
            (
                "name: candidate / linux-x86_64",
                "name: candidate / linux",
                "`name`",
            ),
            (
                "      sha: ${{ needs.pin.outputs.sha }}\n      target: linux-x86_64",
                "      sha: ${{ github.sha }}\n      target: linux-x86_64",
                "`with.sha`",
            ),
            ("target: macos-arm64\n", "target: macos\n", "`with.target`"),
            ("runner: windows-2025", "runner: windows-2022", "`with.runner`"),
            (
                "nextest_sha256: e51bdb4b5883df48f335381b287378edb244318fac65ae0adaf6b9e69298246b",
                "nextest_sha256: e51bdb",
                "is no sha256",
            ),
            (
                "d1d7d025d4bfc9fb154cd76aea3949bd78534829a0589abefa6e5dd4edb135dd",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "ci does not carry its nextest pin",
            ),
            (
                "nextest_asset: x86_64-pc-windows-msvc",
                "nextest_asset: x86_64-pc-windows-gnu",
                "`jobs.windows-x86_64.with.nextest_asset`",
            ),
            (
                "  candidate:\n    name: candidate\n",
                "  candidate:\n    name: verdict\n",
                "`name`",
            ),
            (
                "if: ${{ !cancelled() }}",
                "if: ${{ success() }}",
                "`if`",
            ),
            (
                "needs: [pin, linux-x86_64, macos-arm64, windows-x86_64]",
                "needs: [pin, linux-x86_64, macos-arm64]",
                "does not need pin and all targets",
            ),
            (
                "      - name: Verdict\n",
                "      - run: true\n      - name: Verdict\n",
                "not two steps",
            ),
            (
                "NEEDS: ${{ toJSON(needs) }}",
                "NEEDS: ${{ toJSON(github) }}",
                "`env`",
            ),
            // The checkout takes the name `Verdict` and the second step, which holds `env`, loses
            // it: the script rule reads the step by its name, so `env` is read there too.
            (
                "      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n        with:\n          persist-credentials: false\n      - name: Verdict\n",
                "      - name: Verdict\n        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n        with:\n          persist-credentials: false\n      - name: Summary\n",
                "nothing at `env`",
            ),
        ],
    );
    // ci moving a Unix target to another runner than the candidate's.
    let other = broken(&ci, "\"runner\":\"macos-15\"", "\"runner\":\"macos-14\"");
    refused(
        three_targets_one_verdict(CANDIDATE, &repo(CANDIDATE), &other),
        CANDIDATE,
        "differ from ci",
    );
}

fn verdict_script_text(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    let steps = seq_at(file, &flow, "jobs.candidate.steps")?;
    let (_, verdict) = step(file, steps, "Verdict")?;
    let run = run_of(file, verdict)?;
    has(file, run, "python3 tools/candidate_summary.py")?;
    has(file, run, EXIT_KEPT)
}

#[test]
fn candidate_runs_the_three_targets_and_one_verdict_needs_all_of_them_pinned_text() {
    holds(
        CANDIDATE,
        &repo(CANDIDATE),
        verdict_script_text,
        &[
            (
                "python3 tools/candidate_summary.py |",
                "python3 other.py |",
                "no `python3 tools/candidate_summary.py`",
            ),
            (EXIT_KEPT, "exit 0", "no `exit"),
        ],
    );
}

/// A check run of any caller job must be one the tip judgments leave out.
fn candidate_job_names_are_ignored(file: &str, text: &str) -> Checked {
    let flow = load(file, text)?;
    for (job_id, _) in map_at(file, &flow, "jobs")? {
        let name = text_at(file, &flow, &format!("jobs.{job_id}.name"))?;
        need(
            is_candidate_check(name),
            file,
            format!("job `{job_id}`: `{name}` would be read as a job of the tip"),
        )?;
    }
    Ok(())
}

/// The reusable job is reported as `<caller job name> / check`.
fn reusable_job_is_named_check(file: &str, text: &str) -> Checked {
    is_text(file, &load(file, text)?, "jobs.check.name", "check")
}

#[test]
fn candidate_check_names_are_the_ones_the_tip_gate_ignores() {
    holds(
        CANDIDATE,
        &repo(CANDIDATE),
        candidate_job_names_are_ignored,
        &[
            (
                "name: candidate / pin",
                "name: candidates / pin",
                "would be read as a job of the tip",
            ),
            (
                "  candidate:\n    name: candidate\n",
                "  candidate:\n    name: candidate-verdict\n",
                "would be read as a job of the tip",
            ),
        ],
    );
    holds(
        CANDIDATE_TARGET,
        &repo(CANDIDATE_TARGET),
        reusable_job_is_named_check,
        &[("    name: check\n", "    name: test\n", "`jobs.check.name`")],
    );
}

/// The one-line `TARGETS = (...)` tuple of the summary script, read as text.
fn summary_judges_the_targets(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.trim_start().starts_with("TARGETS"))
        .collect();
    need(
        lines.len() == 1,
        file,
        format!("{} lines start with `TARGETS`", lines.len()),
    )?;
    let items = lines[0]
        .strip_prefix("TARGETS = (")
        .and_then(|rest| rest.strip_suffix(')'))
        .ok_or_else(|| format!("{file}: `TARGETS` is not a one-line tuple"))?;
    let mut found = BTreeSet::new();
    for item in items.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        let name = item
            .strip_prefix('"')
            .and_then(|i| i.strip_suffix('"'))
            .ok_or_else(|| format!("{file}: `{item}` is not a quoted target"))?;
        found.insert(name);
    }
    need(
        found == TARGETS.iter().map(|(target, _)| *target).collect(),
        file,
        format!("judges {found:?}, not the candidate targets"),
    )
}

#[test]
fn candidate_summary_script_judges_the_same_three_targets() {
    holds(
        SUMMARY_SCRIPT,
        &repo(SUMMARY_SCRIPT),
        summary_judges_the_targets,
        &[
            (", \"windows-x86_64\")", ")", "not the candidate targets"),
            (
                "\"windows-x86_64\")",
                "\"windows-x86_64\", \"linux-arm\")",
                "not the candidate targets",
            ),
            (
                "\"windows-x86_64\")",
                "\"windows-x86_64\") + EXTRA",
                "not a one-line tuple",
            ),
            ("\"linux-x86_64\", ", "LINUX, ", "is not a quoted target"),
            (
                "_SHA = ",
                "TARGETS += (\"x\",)\n_SHA = ",
                "2 lines start with `TARGETS`",
            ),
        ],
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
    for file in [CANDIDATE, CANDIDATE_TARGET] {
        let text = repo(file);
        no_release_secret_or_write(file, &text).unwrap();
        for added in [
            "# ${{ secrets.X }}",
            "# secrets: inherit",
            "# GITHUB_TOKEN",
            "# id-token",
        ] {
            refused(
                no_release_secret_or_write(file, &format!("{text}{added}\n")),
                file,
                "reads a secret or a token",
            );
        }
    }
    let mut cases = vec![
        (
            "permissions:\n  contents: read\n\njobs".to_string(),
            "permissions:\n  contents: write\n\njobs".to_string(),
            "`permissions`".to_string(),
        ),
        (
            "    name: candidate / pin\n".to_string(),
            "    name: candidate / pin\n    secrets: all\n".to_string(),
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
            "echo \"sha=${PUSHED}\"".to_string(),
            format!("{word} x; echo \"sha=${{PUSHED}}\""),
            format!("holds `{}`", word.to_ascii_lowercase()),
        ));
    }
    let text = repo(CANDIDATE);
    for (from, to, why) in &cases {
        refused(
            no_release_secret_or_write(CANDIDATE, &broken(&text, from, to)),
            CANDIDATE,
            why,
        );
    }
}

// ---- check-guard ----

fn check_guard_judges_from_the_base(file: &str, text: &str) -> Checked {
    let text = &file_text(file, text)?;
    lacks(file, text, "pull_request_target:")?;
    let flow = load(file, text)?;
    is(
        file,
        &flow,
        "on.pull_request.branches",
        &list(&["v2026.11.0"]),
    )?;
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
                "branches: [v2026.11.0]",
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
    let ci = repo(CI);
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
        audit_gate_is_read_only(AUDIT_GATE, &seen, &ci),
        AUDIT_GATE,
        "`permissions`",
    );

    let hidden = broken(&text, at, &format!("{at}#\r{grant}"));
    // The two lines of `at` come first, then the line that holds the CR.
    let line = text[..text.find(at).unwrap()].lines().count() + 3;
    let why = not_allowed(AUDIT_GATE, line, '\r');
    refused(least_privilege(AUDIT_GATE, &hidden), AUDIT_GATE, &why);
    refused(
        audit_gate_is_read_only(AUDIT_GATE, &hidden, &ci),
        AUDIT_GATE,
        &why,
    );
}

#[test]
fn a_step_hidden_behind_a_lone_cr_is_refused() {
    let text = repo(CANDIDATE);
    let ci = repo(CI);
    let at = "      - name: Verdict\n";
    let step = "      - uses: someone/action@main\n";
    let seen = broken(&text, at, &format!("#\n{step}{at}"));
    refused(
        actions_pinned(CANDIDATE, &seen),
        CANDIDATE,
        "not a commit SHA",
    );
    refused(
        three_targets_one_verdict(CANDIDATE, &seen, &ci),
        CANDIDATE,
        "not two steps",
    );

    let hidden = broken(&text, at, &format!("#\r{step}{at}"));
    let line = text[..text.find(at).unwrap()].lines().count() + 1;
    let why = not_allowed(CANDIDATE, line, '\r');
    refused(actions_pinned(CANDIDATE, &hidden), CANDIDATE, &why);
    refused(
        three_targets_one_verdict(CANDIDATE, &hidden, &ci),
        CANDIDATE,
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
        on(CI, ci_build_numbers),
        on(CI, targets_checkout_and_check_name),
        on(CI, decide_script_text),
        on(CI, full_matrix_after_merge),
        on(CI, macos_waits_are_replaced),
        on(CI, scope_steps_have_their_base),
        on(CI, cache_is_written_after_merge),
        on(CI, nextest_is_pinned),
        on(LOCAL_CHECK, check_set_runs_nextest_and_doc_tests),
        on(CI, two_legs_per_target),
        on(CI, rest_leg_build_and_summary_rows),
        on(CI, supported_targets_all_count),
        on(CI, superseded_verdict),
        on(CI, superseded_script_text),
        on(LABEL_SYNC, label_sync_is_a_dry_run),
        on(CI, no_dropped_platform),
        on(CANDIDATE, candidate_starts_from_its_branch),
        on(CANDIDATE_TARGET, candidate_target_is_only_called),
        on(CANDIDATE, values_reach_scripts_through_env),
        on(CANDIDATE, verdict_script_text),
        on(CANDIDATE, candidate_job_names_are_ignored),
        on(CANDIDATE_TARGET, reusable_job_is_named_check),
        on(SUMMARY_SCRIPT, summary_judges_the_targets),
        on(CANDIDATE_TARGET, target_checks_out_the_pinned_commit),
        on(CANDIDATE_TARGET, windows_tools_are_checksummed_first),
        on(CANDIDATE, no_release_secret_or_write),
        on(CHECK_GUARD, check_guard_judges_from_the_base),
        on(CHECK_GUARD, check_guard_runs_its_script_once),
        on(CHECK_GUARD, gh_json_fields_are_known),
        on(PROTECTED, list_protects_the_workflows),
        on(CHECK_GUARD, check_guard_reads_the_api),
    ];
    // The rules with another shape, and the second text of a rule that takes two.
    let more: [TextRule; 10] = [
        (CI, Box::new(|text| matrices(CI, text).map(|_| ()))),
        (
            CI,
            Box::new(|text| integration_branch_check(CI, text, &repo(LOCAL_CHECK))),
        ),
        (
            LOCAL_CHECK,
            Box::new(|script| integration_branch_check(CI, &repo(CI), script)),
        ),
        (
            CI,
            Box::new(|text| check_set_runs_the_python_tests(CI, text, &repo(LOCAL_CHECK))),
        ),
        (
            LOCAL_CHECK,
            Box::new(|script| check_set_runs_the_python_tests(CI, &repo(CI), script)),
        ),
        (
            AUDIT_GATE,
            Box::new(|text| audit_gate_is_read_only(AUDIT_GATE, text, &repo(CI))),
        ),
        (
            CI,
            Box::new(|ci| audit_gate_is_read_only(AUDIT_GATE, &repo(AUDIT_GATE), ci)),
        ),
        (
            CANDIDATE,
            Box::new(|text| three_targets_one_verdict(CANDIDATE, text, &repo(CI))),
        ),
        (
            CI,
            Box::new(|ci| three_targets_one_verdict(CANDIDATE, &repo(CANDIDATE), ci)),
        ),
        (
            CHECK_GUARD,
            Box::new(|text| files_step_jq_yields_names("jq", CHECK_GUARD, text)),
        ),
    ];
    rules.extend(more);
    // The platform rule reads `ci.yml` with `candidate.yml` behind it.
    rules.push((
        CI,
        Box::new(|text| supported_platforms_named(CI, &format!("{text}{}", repo(CANDIDATE)))),
    ));
    rules
}

#[test]
fn every_workflow_rule_refuses_a_hidden_line_break() {
    for (file, rule) in text_rules() {
        let place = match file {
            LOCAL_CHECK => ("#!/usr/bin/env bash\n", "#", "step heavy test x\n"),
            SUMMARY_SCRIPT => ("#!/usr/bin/env python3\n", "#", "TARGETS = ()\n"),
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
