//! SPEC-20261207-release-ci-v4: the only workflow that tests or builds is `release.yml`, on a push
//! of `release/**`: the plan, the check set on three targets, the release build on the same three,
//! and one aggregate check `ci`. A pull request to `main` runs `audit-gate` and `check-guard` only
//! (SPEC-20261212-release-target-main moved the target from `v4`); no other event starts a
//! workflow. The old branch name stays only in the places the scan lists. Everything is read offline from the checked-in files.

use crate::github_yaml_read::{file_text, read, Yaml};
use std::{collections::BTreeSet, fs, path::Path};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const WORKFLOW_DIR: &str = ".github/workflows";
const RELEASE: &str = ".github/workflows/release.yml";
const CHECK_CALL: &str = "./.github/workflows/candidate-target.yml";
/// The branch name this SPEC retired.
const OLD_BRANCH: &str = "v2026.11.0";

/// The release check and build targets with the runner, the job timeout in minutes and the pinned
/// cargo-nextest asset (stem, sha256) each check passes to `candidate-target.yml`. The values are
/// the ones the candidate verification used before the release run took it over, except the macOS
/// timeout, which SPEC-20261208-release-check-macos-limit raised to 90, and the Windows timeout,
/// which SPEC-20261209-release-install-archives (revision 2) raised to 90. The Linux timeout is
/// also 90 now, raised with the others after release run 48398445067's Linux check job was
/// cancelled at the 30-minute limit mid-set.
const TARGETS: [(&str, &str, i64, &str, &str); 3] = [
    (
        "linux-x86_64",
        "ubuntu-24.04",
        90,
        "x86_64-unknown-linux-gnu",
        "1d4ce302b820c41f4b89c5fb9bce45f0f0c94882c1cf08fc360caf08be6e7df4",
    ),
    (
        "macos-arm64",
        "macos-15",
        90,
        "universal-apple-darwin",
        "d1d7d025d4bfc9fb154cd76aea3949bd78534829a0589abefa6e5dd4edb135dd",
    ),
    (
        "windows-x86_64",
        "windows-2025",
        90,
        "x86_64-pc-windows-msvc",
        "e51bdb4b5883df48f335381b287378edb244318fac65ae0adaf6b9e69298246b",
    ),
];

fn repo(rel: &str) -> String {
    let text =
        fs::read_to_string(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    file_text(rel, &text).unwrap_or_else(|e| panic!("{e}"))
}

fn workflow(rel: &str) -> Yaml {
    read(&repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn at<'a>(node: &'a Yaml, path: &str) -> &'a Yaml {
    path.split('.')
        .try_fold(node, |node, key| node.get(key))
        .unwrap_or_else(|| panic!("nothing at `{path}`"))
}

fn text_at<'a>(node: &'a Yaml, path: &str) -> &'a str {
    at(node, path)
        .str()
        .unwrap_or_else(|| panic!("no text at `{path}`"))
}

fn keys(node: &Yaml) -> BTreeSet<String> {
    node.map()
        .unwrap_or_else(|| panic!("not a mapping: {node:?}"))
        .iter()
        .map(|(k, _)| k.clone())
        .collect()
}

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// The jobs a `needs` key names: a single name or a list.
fn needs(job: &Yaml) -> BTreeSet<String> {
    match at(job, "needs") {
        Yaml::Str(one) => BTreeSet::from([one.clone()]),
        Yaml::Seq(items) => items
            .iter()
            .map(|item| item.str().expect("a job name").to_string())
            .collect(),
        other => panic!("`needs` is {other:?}"),
    }
}

fn check_job_names() -> Vec<String> {
    TARGETS.iter().map(|t| format!("check-{}", t.0)).collect()
}

// ---- the release run (REQ-1, REQ-3, REQ-4, REQ-5) ----

#[test]
fn release_run_holds_the_plan_three_checks_one_build_matrix_and_one_aggregate() {
    let flow = workflow(RELEASE);
    let mut want: BTreeSet<String> = names(&["plan", "build", "v3-checksums", "ci"]);
    want.extend(check_job_names());
    assert_eq!(keys(at(&flow, "jobs")), want, "the jobs of {RELEASE}");
}

#[test]
fn release_run_checks_call_the_target_workflow_with_the_planned_commit_and_the_target_inputs() {
    let flow = workflow(RELEASE);
    for (target, runner, timeout, asset, sha256) in TARGETS {
        let job = at(&flow, &format!("jobs.check-{target}"));
        assert_eq!(needs(job), names(&["plan"]), "{target}: needs");
        assert_eq!(text_at(job, "uses"), CHECK_CALL, "{target}: uses");
        assert_eq!(
            text_at(job, "with.sha"),
            "${{ needs.plan.outputs.sha }}",
            "{target}: the commit is the planned one"
        );
        assert_eq!(text_at(job, "with.target"), target, "{target}: target");
        assert_eq!(text_at(job, "with.runner"), runner, "{target}: runner");
        assert_eq!(
            at(job, "with.timeout"),
            &Yaml::Int(timeout),
            "{target}: timeout"
        );
        assert_eq!(
            text_at(job, "with.nextest_asset"),
            asset,
            "{target}: nextest asset"
        );
        assert_eq!(
            text_at(job, "with.nextest_sha256"),
            sha256,
            "{target}: nextest sha256"
        );
        assert!(
            sha256.len() == 64
                && sha256
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
            "{target}: the nextest checksum is 64 lowercase hex digits"
        );
        assert_eq!(
            text_at(job, "permissions.contents"),
            "read",
            "{target}: token"
        );
    }
}

#[test]
fn release_run_build_is_one_matrix_over_the_three_targets_after_the_three_checks() {
    let flow = workflow(RELEASE);
    let build = at(&flow, "jobs.build");
    let mut want = vec!["plan".to_string()];
    want.extend(check_job_names());
    assert_eq!(
        needs(build),
        want.into_iter().collect(),
        "build needs the plan and every check"
    );
    assert_eq!(text_at(build, "runs-on"), "${{ matrix.runner }}");
    let include = at(build, "strategy.matrix.include")
        .seq()
        .expect("a matrix list");
    let found: BTreeSet<(String, String, String)> = include
        .iter()
        .map(|entry| {
            (
                text_at(entry, "target").to_string(),
                text_at(entry, "runner").to_string(),
                text_at(entry, "exe").to_string(),
            )
        })
        .collect();
    let want: BTreeSet<(String, String, String)> = TARGETS
        .iter()
        .map(|t| {
            let exe = if t.0.starts_with("windows") {
                "moai.exe"
            } else {
                "moai"
            };
            (t.0.to_string(), t.1.to_string(), exe.to_string())
        })
        .collect();
    assert_eq!(
        found, want,
        "the build matrix: target, runner and binary name"
    );
    assert_eq!(include.len(), 3, "one entry per target");
}

#[test]
fn release_run_build_takes_its_version_from_the_plan_and_sets_no_local_number() {
    let flow = workflow(RELEASE);
    let env = at(&flow, "jobs.build.env");
    assert_eq!(
        text_at(env, "MOAI_RELEASE_VERSION"),
        "${{ needs.plan.outputs.version }}"
    );
    for never in ["MOAI_LOCAL_BUILD", "MOAI_BUILD_NUMBER"] {
        assert!(env.get(never).is_none(), "the build sets {never}");
    }
    let text = repo(RELEASE);
    assert!(
        text.contains("run: cargo build --release --locked"),
        "the build runs `cargo build --release --locked`"
    );
}

#[test]
fn release_run_aggregate_is_named_ci_waits_for_every_job_and_is_never_skipped() {
    let flow = workflow(RELEASE);
    let ci = at(&flow, "jobs.ci");
    assert_eq!(text_at(ci, "name"), "ci");
    assert_eq!(text_at(ci, "if"), "${{ !cancelled() }}");
    let mut want = vec![
        "plan".to_string(),
        "build".to_string(),
        "v3-checksums".to_string(),
    ];
    want.extend(check_job_names());
    assert_eq!(
        needs(ci),
        want.into_iter().collect(),
        "ci needs every other job"
    );
}

// ---- the one release branch form (user decision 2026-12-07) ----

#[test]
fn release_run_has_no_candidate_form_and_no_prerelease_flag() {
    let text = repo(RELEASE);
    for gone in ["release/rc", "prerelease", "PRERELEASE", "pre-release"] {
        assert!(
            !text.to_lowercase().contains(&gone.to_lowercase()),
            "{RELEASE} still names `{gone}`"
        );
    }
    let flow = workflow(RELEASE);
    assert!(
        at(&flow, "jobs.plan.outputs")
            .map()
            .expect("plan outputs")
            .iter()
            .all(|(key, _)| key != "prerelease"),
        "the plan has a prerelease output"
    );
}

/// Runs the plan step's own branch-name regex over names, with bash as the runner does.
#[cfg(unix)]
mod plan_shape {
    use super::*;
    use std::process::Command;

    /// The `shape=` line of the plan step: the regex the branch name must match.
    fn shape_line() -> String {
        let flow = workflow(RELEASE);
        let steps = at(&flow, "jobs.plan.steps").seq().expect("steps");
        let step = steps
            .iter()
            .find(|s| s.get("id").and_then(Yaml::str) == Some("plan"))
            .expect("the plan step");
        text_at(step, "run")
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("shape="))
            .expect("a shape line in the plan step")
            .to_string()
    }

    fn takes(name: &str) -> bool {
        let script = format!("{}\n[[ \"$1\" =~ $shape ]]", shape_line());
        Command::new("bash")
            .args(["-c", &script, "plan", name])
            .status()
            .unwrap()
            .success()
    }

    #[test]
    fn release_run_plan_takes_the_release_form_and_refuses_the_candidate_form() {
        for name in [
            "release/v4.2649.0",
            "release/v0.2701.12",
            "release/v9999.2653.4294967295",
        ] {
            assert!(takes(name), "the plan refuses {name}");
        }
        for name in [
            "release/rc/v4.2649.0",
            "release/rc/v4.2650.3",
            "rc/v4.2649.0",
            "release/4.2649.0",
            "release/v4.2649",
            "release/v4.264.0",
            "release/v04.2649.0",
            "release/v4.2649.01",
            "release/v10000.2649.0",
            "release/v4.2649.0-rc1",
            "release/v4.2649.0/extra",
            "feature/release/v4.2649.0",
        ] {
            assert!(!takes(name), "the plan takes {name}");
        }
    }
}

// ---- the aggregate script (REQ-2) ----

#[cfg(unix)]
mod aggregate_script {
    use super::*;
    use std::process::{Command, Stdio};
    use tempfile::TempDir;

    /// The env variable each needed job's result arrives in, and the job name the script reports.
    const RESULTS: [(&str, &str); 6] = [
        ("PLAN", "plan"),
        ("CHECK_LINUX", "check-linux-x86_64"),
        ("CHECK_MACOS", "check-macos-arm64"),
        ("CHECK_WINDOWS", "check-windows-x86_64"),
        ("BUILD", "build"),
        ("V3_CHECKSUMS", "v3-checksums"),
    ];

    fn script() -> String {
        let flow = workflow(RELEASE);
        let steps = at(&flow, "jobs.ci.steps").seq().expect("steps");
        let step = steps
            .iter()
            .find(|s| s.get("id").and_then(Yaml::str) == Some("aggregate"))
            .expect("the aggregate step");
        text_at(step, "run").to_string()
    }

    /// Runs the real aggregate script the way the runner does, with these results.
    fn run(results: [&str; 6]) -> (bool, String) {
        let dir = TempDir::new().unwrap();
        let summary = dir.path().join("summary.md");
        fs::write(&summary, "").unwrap();
        let mut command = Command::new("bash");
        command
            .args(["-eo", "pipefail", "-c", &script()])
            .current_dir(dir.path())
            .env("GITHUB_STEP_SUMMARY", &summary)
            .stdin(Stdio::null());
        for ((var, _), result) in RESULTS.iter().zip(results) {
            command.env(var, result);
        }
        let out = command.output().unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    #[test]
    fn aggregate_succeeds_when_every_job_succeeded() {
        let (ok, stderr) = run(["success"; 6]);
        assert!(ok, "{stderr}");
    }

    #[test]
    fn aggregate_fails_and_names_each_job_that_did_not_succeed() {
        for (at_index, (_, job)) in RESULTS.iter().enumerate() {
            for result in ["failure", "cancelled", "skipped"] {
                let mut results = ["success"; 6];
                results[at_index] = result;
                let (ok, stderr) = run(results);
                assert!(!ok, "{job} {result}: the aggregate passed");
                assert!(
                    stderr.contains(&format!("ci: {job} did not succeed ({result})")),
                    "{job} {result}: {stderr}"
                );
            }
        }
    }

    #[test]
    fn aggregate_names_every_failed_job_not_only_the_first() {
        let (ok, stderr) = run([
            "failure",
            "success",
            "failure",
            "success",
            "cancelled",
            "success",
        ]);
        assert!(!ok);
        for job in ["plan", "check-macos-arm64", "build"] {
            assert!(
                stderr.contains(&format!("ci: {job} did not succeed")),
                "{stderr}"
            );
        }
    }

    #[test]
    fn aggregate_reads_its_results_from_the_environment_only() {
        let script = script();
        assert!(
            !script.contains("${{"),
            "an expression inside the script:\n{script}"
        );
        for (var, _) in RESULTS {
            assert!(
                script.contains(&format!("${var}")),
                "the script never reads ${var}"
            );
        }
    }
}

// ---- the required check names ----

/// Ruleset 26791615 requires the checks `ci` and `check-guard` (GitHub Actions) beside
/// `moai/audit`. A check run is named by its job's `name`, so a renamed job would leave the
/// required check missing and block every release pull request.
#[test]
fn release_run_required_check_names_are_the_job_names() {
    let release = workflow(RELEASE);
    assert!(
        keys(at(&release, "jobs")).contains("ci"),
        "the `ci` job key"
    );
    assert_eq!(text_at(at(&release, "jobs.ci"), "name"), "ci");
    let guard = workflow(&format!("{WORKFLOW_DIR}/check-guard.yml"));
    assert_eq!(
        keys(at(&guard, "jobs")),
        names(&["check-guard"]),
        "check-guard.yml holds one job"
    );
    assert_eq!(
        text_at(at(&guard, "jobs.check-guard"), "name"),
        "check-guard"
    );
}

// ---- the triggers (REQ-8, REQ-9) ----

/// The events a workflow file starts on, with the file's `on:` node.
fn events(rel: &str) -> (BTreeSet<String>, Yaml) {
    let flow = workflow(rel);
    let on = at(&flow, "on").clone();
    (keys(&on), on)
}

#[test]
fn triggers_only_a_release_push_runs_the_tests_and_the_build() {
    let (events, on) = events(RELEASE);
    assert_eq!(events, names(&["push"]), "{RELEASE} starts on");
    assert_eq!(
        at(&on, "push.branches"),
        &Yaml::Seq(vec![Yaml::Str("release/**".to_string())]),
        "{RELEASE} starts on a push of release/** only"
    );
    assert!(at(&on, "push").get("tags").is_none() && at(&on, "push").get("paths").is_none());
}

/// SPEC-20261210-card-check-actions REQ-1: the lane's card check starts on a push of
/// `candidate/**` and on nothing else.
#[test]
fn triggers_a_candidate_push_runs_the_card_check_and_nothing_else() {
    let rel = format!("{WORKFLOW_DIR}/candidate.yml");
    let (events, on) = events(&rel);
    assert_eq!(events, names(&["push"]), "{rel} starts on");
    assert_eq!(
        at(&on, "push.branches"),
        &Yaml::Seq(vec![
            Yaml::Str("candidate/**".to_string()),
            Yaml::Str("!candidate/land-**".to_string())
        ]),
        "{rel} starts on a push of candidate/** and leaves candidate/land-** to the gate"
    );
    assert!(at(&on, "push").get("tags").is_none() && at(&on, "push").get("paths").is_none());
}

/// SPEC-20261212-land-gate-ci REQ-11: the landing gate starts on a push of `candidate/land-**` and
/// on nothing else.
#[test]
fn triggers_a_land_gate_push_runs_the_gate_and_nothing_else() {
    let rel = format!("{WORKFLOW_DIR}/land-gate.yml");
    let (events, on) = events(&rel);
    assert_eq!(events, names(&["push"]), "{rel} starts on");
    assert_eq!(
        at(&on, "push.branches"),
        &Yaml::Seq(vec![Yaml::Str("candidate/land-**".to_string())]),
        "{rel} starts on a push of candidate/land-** only"
    );
    assert!(at(&on, "push").get("tags").is_none() && at(&on, "push").get("paths").is_none());
}

/// SPEC-20261211-candidate-os-check REQ-1: the OS card check starts on a push of
/// `candidate/os-**` and on nothing else.
#[test]
fn triggers_a_candidate_os_push_runs_the_os_card_check_and_nothing_else() {
    let rel = format!("{WORKFLOW_DIR}/candidate-os.yml");
    let (events, on) = events(&rel);
    assert_eq!(events, names(&["push"]), "{rel} starts on");
    assert_eq!(
        at(&on, "push.branches"),
        &Yaml::Seq(vec![Yaml::Str("candidate/os-**".to_string())]),
        "{rel} starts on a push of candidate/os-** only"
    );
    assert!(at(&on, "push").get("tags").is_none() && at(&on, "push").get("paths").is_none());
}

#[test]
fn triggers_a_pull_request_to_main_runs_the_audit_gate_and_the_check_guard_only() {
    for file in ["audit-gate.yml", "check-guard.yml"] {
        let rel = format!("{WORKFLOW_DIR}/{file}");
        let (events, on) = events(&rel);
        assert_eq!(events, names(&["pull_request"]), "{rel} starts on");
        assert_eq!(
            at(&on, "pull_request.branches"),
            &Yaml::Seq(vec![Yaml::Str("main".to_string())]),
            "{rel} reacts to pull requests to main only"
        );
    }
}

#[test]
fn triggers_the_other_workflows_start_on_no_push_and_no_pull_request() {
    assert_eq!(
        events(&format!("{WORKFLOW_DIR}/candidate-target.yml")).0,
        names(&["workflow_call"]),
        "candidate-target.yml is only called"
    );
    assert_eq!(
        events(&format!("{WORKFLOW_DIR}/moai-label-sync.yml")).0,
        names(&["workflow_dispatch"]),
        "moai-label-sync.yml has no pull_request trigger"
    );
    assert_eq!(
        events(&format!("{WORKFLOW_DIR}/windows-check.yml")).0,
        names(&["workflow_dispatch"]),
        "windows-check.yml is started only by hand"
    );
}

#[test]
fn triggers_every_workflow_file_is_judged_here() {
    let mut found: Vec<String> = fs::read_dir(Path::new(ROOT).join(WORKFLOW_DIR))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "audit-gate.yml",
            "candidate-os.yml",
            "candidate-target.yml",
            "candidate.yml",
            "check-guard.yml",
            "land-gate.yml",
            "moai-label-sync.yml",
            "release.yml",
            "windows-check.yml"
        ],
        "a new workflow needs a trigger rule in this module first"
    );
    assert!(
        !Path::new(ROOT).join(WORKFLOW_DIR).join("ci.yml").exists(),
        "ci.yml came back"
    );
}

// ---- the old branch name (REQ-10) ----

/// Where the old branch name may stay, each with its reason. An entry ending in `/` covers a
/// folder. The list only shrinks: an entry that no longer matches fails the test.
const HISTORY: [(&str, &str); 12] = [
    (
        "CLAUDE.md",
        "names the local recovery ref, the earlier remote name and the archive tag on purpose",
    ),
    (
        "src/branch_gc.rs",
        "the local recovery ref stays preserved beside the new integration branch",
    ),
    (
        "tests/branch_gc_cli.rs",
        "pins that the local recovery ref is preserved",
    ),
    (
        "src/headver.rs",
        "an earlier-scheme CalVer release name used as a comparison input",
    ),
    (
        "src/versioning.rs",
        "an earlier-scheme CalVer release name used as a shape input",
    ),
    (
        "tests/card/release_suite.rs",
        "release feed names of the earlier generation that the fixtures model",
    ),
    (
        "tests/card/release_branch_version.rs",
        "an earlier-generation tag name that must not block the release plan",
    ),
    (
        "tests/install_cli.rs",
        "release feed names of the earlier generation that the fixtures model",
    ),
    (
        "tests/repo_claude_md.rs",
        "pins what CLAUDE.md says about the local recovery ref and the archive tag",
    ),
    (
        "tests/fixtures/atlas/source_snapshot.json",
        "a recorded snapshot of source files at an earlier commit",
    ),
    (
        "tests/repo_local_check.rs",
        "the default base branch of the check script, moved with its Rust port in a later change",
    ),
    (
        "tools/local_check.sh",
        "the default base branch of the check script, moved with its Python test in a later change",
    ),
];

/// A SPEC text (`<project state folder>/specs/<id>/spec.md`) keeps the names of its time. The
/// folder is matched by its shape, not spelled, so this file names no state folder.
fn is_spec_text(path: &str) -> bool {
    let mut parts = path.split('/');
    matches!(
        (parts.next(), parts.next()),
        (Some(first), Some("specs")) if first.starts_with('.')
    )
}

fn covered(path: &str) -> bool {
    path == "tests/card/release_ci_v4.rs"
        || is_spec_text(path)
        || HISTORY
            .iter()
            .any(|(entry, _)| path == *entry || (entry.ends_with('/') && path.starts_with(entry)))
}

/// `(path, text)` of every tracked file that reads as UTF-8 text.
fn tracked_text() -> Vec<(String, String)> {
    // A path git quotes (odd bytes) is not plain text this scan reads, so it is skipped.
    crate::common::git::git(Path::new(ROOT), &["ls-files"])
        .lines()
        .filter(|path| !path.is_empty() && !path.starts_with('"'))
        .filter_map(|path| {
            let text = fs::read_to_string(Path::new(ROOT).join(path)).ok()?;
            Some((path.to_string(), text))
        })
        .collect()
}

#[test]
fn v4_scan_the_old_branch_name_stays_only_in_the_listed_places() {
    let mut found = Vec::new();
    for (path, text) in tracked_text() {
        if covered(&path) {
            continue;
        }
        if let Some((line, _)) = text
            .lines()
            .enumerate()
            .find(|(_, l)| l.contains(OLD_BRANCH))
        {
            found.push(format!("{path}:{}", line + 1));
        }
    }
    assert!(
        found.is_empty(),
        "{OLD_BRANCH} outside the history list (name `v4`, or list the place with its reason):\n{}",
        found.join("\n")
    );
}

#[test]
fn v4_scan_every_listed_place_exists_names_the_old_branch_and_says_why() {
    let files = tracked_text();
    assert!(
        files
            .iter()
            .any(|(path, text)| is_spec_text(path) && text.contains(OLD_BRANCH)),
        "no SPEC text names {OLD_BRANCH} any more: drop the SPEC rule of the scan"
    );
    for (entry, reason) in HISTORY {
        assert!(!reason.trim().is_empty(), "{entry}: no reason");
        let hit = files.iter().any(|(path, text)| {
            (path == entry || (entry.ends_with('/') && path.starts_with(entry)))
                && text.contains(OLD_BRANCH)
        });
        assert!(
            hit,
            "{entry} no longer names {OLD_BRANCH}: remove it from the list"
        );
    }
}
