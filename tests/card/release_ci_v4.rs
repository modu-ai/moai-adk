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
const BUILD_SET: &str = ".github/workflows/release-build.yml";
const BUILD_CALL: &str = "./.github/workflows/release-build.yml";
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
    // SPEC-20261212-release-ci-time adds the `docs-site` job of a docs-only release.
    // SPEC-20261217-release-rehearsal moves the build and the checksum job into `release-build.yml`:
    // `release.yml` calls it once, as the job `build`.
    let mut want: BTreeSet<String> = names(&["plan", "build", "docs-site", "ci"]);
    want.extend(check_job_names());
    assert_eq!(keys(at(&flow, "jobs")), want, "the jobs of {RELEASE}");
    // The build set holds the build, the jobs that read its binary, the checksum job and the
    // aggregate of the set.
    let build_set = workflow(BUILD_SET);
    assert_eq!(
        keys(at(&build_set, "jobs")),
        names(&[
            "build",
            "glibc-ceiling",
            "baseline-container",
            "binary-version",
            "v3-archive",
            "installer-archive",
            "v3-checksums",
            "build-set",
        ]),
        "the jobs of {BUILD_SET}"
    );
}

#[test]
fn release_run_checks_call_the_target_workflow_with_the_planned_commit_and_the_target_inputs() {
    let flow = workflow(RELEASE);
    for (target, runner, timeout, asset, sha256) in TARGETS {
        let job = at(&flow, &format!("jobs.check-{target}"));
        assert_eq!(needs(job), names(&["plan"]), "{target}: needs");
        assert_eq!(
            text_at(job, "if"),
            "${{ needs.plan.outputs.mode == 'full' }}",
            "{target}: the check runs in mode full only"
        );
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
fn release_run_build_is_one_matrix_over_the_three_targets_and_waits_for_the_plan_only() {
    let flow = workflow(RELEASE);
    let call = at(&flow, "jobs.build");
    // SPEC-20261212-release-ci-time REQ-14: the build starts as soon as the plan is done; the
    // aggregate `ci` is what fails when a check failed.
    assert_eq!(
        needs(call),
        names(&["plan"]),
        "build needs the plan and nothing else"
    );
    // The build is the call of the build set (SPEC-20261217-release-rehearsal), the one file a
    // rehearsal calls too; its inputs name the plan's commit, version and clock reading.
    assert_eq!(text_at(call, "uses"), BUILD_CALL);
    for (input, value) in [
        ("sha", "${{ needs.plan.outputs.sha }}"),
        ("version", "${{ needs.plan.outputs.version }}"),
        ("serial", "${{ needs.plan.outputs.serial }}"),
        ("tag", "${{ needs.plan.outputs.tag }}"),
        ("epoch", "${{ needs.plan.outputs.epoch }}"),
        ("kind", "release"),
        ("ref_name", "${{ github.ref_name }}"),
    ] {
        assert_eq!(text_at(call, &format!("with.{input}")), value, "{input}");
    }
    // The matrix of the build job is the one over the three targets.
    let build_set = workflow(BUILD_SET);
    let build = at(&build_set, "jobs.build");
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
    let flow = workflow(BUILD_SET);
    let env = at(&flow, "jobs.build.env");
    assert_eq!(
        text_at(env, "MOAI_RELEASE_VERSION"),
        "${{ inputs.version }}"
    );
    for never in ["MOAI_LOCAL_BUILD", "MOAI_BUILD_NUMBER"] {
        assert!(env.get(never).is_none(), "the build sets {never}");
    }
    let text = repo(BUILD_SET);
    assert!(
        text.contains(
            "linux-x86_64) cargo zigbuild --release --locked --target x86_64-unknown-linux-gnu.2.17 ;;"
        ),
        "the Linux leg builds for the 2.17 glibc baseline (SPEC-20261217-linux-glibc-baseline)"
    );
    assert!(
        text.contains("*) cargo build --release --locked ;;"),
        "the other legs keep the plain `cargo build --release --locked`"
    );
}

#[test]
fn release_run_aggregate_is_named_ci_waits_for_every_job_and_is_never_skipped() {
    let flow = workflow(RELEASE);
    let ci = at(&flow, "jobs.ci");
    assert_eq!(text_at(ci, "name"), "ci");
    assert_eq!(text_at(ci, "if"), "${{ !cancelled() }}");
    // The build set's own aggregate (`build-set`) stands behind the one entry `build`.
    let mut want = vec![
        "plan".to_string(),
        "build".to_string(),
        "docs-site".to_string(),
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
        ("DOCS_SITE", "docs-site"),
    ];

    /// SPEC-20261212-release-ci-time REQ-15: the result each job must have, per mode. In mode
    /// `full` the three checks ran and `docs-site` was skipped; in mode `docs` it is the other
    /// way round. The build set (its checksums included, since SPEC-20261217-release-rehearsal) always
    /// runs, and its one result is the `build` entry.
    const FULL: [&str; 6] = [
        "success", "success", "success", "success", "success", "skipped",
    ];
    const DOCS: [&str; 6] = [
        "success", "skipped", "skipped", "skipped", "success", "success",
    ];
    const MODES: [(&str, [&str; 6]); 2] = [("full", FULL), ("docs", DOCS)];

    fn script() -> String {
        let flow = workflow(RELEASE);
        let steps = at(&flow, "jobs.ci.steps").seq().expect("steps");
        let step = steps
            .iter()
            .find(|s| s.get("id").and_then(Yaml::str) == Some("aggregate"))
            .expect("the aggregate step");
        text_at(step, "run").to_string()
    }

    /// Runs the real aggregate script the way the runner does, with this mode and these results.
    fn run(mode: &str, results: [&str; 6]) -> (bool, String) {
        let dir = TempDir::new().unwrap();
        let summary = dir.path().join("summary.md");
        fs::write(&summary, "").unwrap();
        let mut command = Command::new("bash");
        command
            .args(["-eo", "pipefail", "-c", &script()])
            .current_dir(dir.path())
            .env("GITHUB_STEP_SUMMARY", &summary)
            .env("MODE", mode)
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
    fn aggregate_succeeds_for_exactly_the_two_expected_rows() {
        for (mode, results) in MODES {
            let (ok, stderr) = run(mode, results);
            assert!(ok, "mode {mode}: {stderr}");
        }
    }

    #[test]
    fn aggregate_fails_and_names_each_job_whose_result_is_not_the_one_its_mode_expects() {
        for (mode, expected) in MODES {
            for (at_index, (_, job)) in RESULTS.iter().enumerate() {
                for result in ["success", "failure", "cancelled", "skipped"] {
                    if result == expected[at_index] {
                        continue;
                    }
                    let mut results = expected;
                    results[at_index] = result;
                    let (ok, stderr) = run(mode, results);
                    assert!(!ok, "mode {mode}, {job} {result}: the aggregate passed");
                    let message = if expected[at_index] == "success" {
                        format!("ci: {job} did not succeed ({result})")
                    } else {
                        format!(
                            "ci: {job} was {result}, expected {} in mode {mode}",
                            expected[at_index]
                        )
                    };
                    assert!(
                        stderr.contains(&message),
                        "mode {mode}, {job} {result}: {stderr}"
                    );
                }
            }
        }
    }

    /// A skipped job never stands for a required success, whatever the other results say.
    #[test]
    fn aggregate_never_reads_a_skipped_check_as_a_success_in_mode_full() {
        let (ok, stderr) = run(
            "full",
            [
                "success", "skipped", "success", "success", "success", "skipped",
            ],
        );
        assert!(!ok);
        assert!(
            stderr.contains("ci: check-linux-x86_64 did not succeed (skipped)"),
            "{stderr}"
        );
    }

    #[test]
    fn aggregate_names_every_wrong_job_not_only_the_first() {
        let (ok, stderr) = run(
            "full",
            [
                "failure",
                "success",
                "failure",
                "success",
                "cancelled",
                "success",
            ],
        );
        assert!(!ok);
        for job in ["plan", "check-macos-arm64", "build", "docs-site"] {
            assert!(stderr.contains(&format!("ci: {job} ")), "{job}: {stderr}");
        }
    }

    #[test]
    fn aggregate_fails_for_a_mode_that_is_neither_full_nor_docs() {
        for mode in ["", "fulll", "FULL", "docs "] {
            for results in [FULL, DOCS] {
                let (ok, stderr) = run(mode, results);
                assert!(!ok, "mode '{mode}': the aggregate passed");
                assert!(
                    stderr.contains("neither full nor docs"),
                    "mode '{mode}': {stderr}"
                );
            }
        }
    }

    #[test]
    fn aggregate_reads_its_results_from_the_environment_only() {
        let script = script();
        assert!(
            !script.contains("${{"),
            "an expression inside the script:\n{script}"
        );
        for var in RESULTS
            .iter()
            .map(|(var, _)| var)
            .chain(std::iter::once(&"MODE"))
        {
            assert!(
                script.contains(&format!("${var}")) || script.contains(&format!("${{{var}}}")),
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
            Yaml::Str("!candidate/land-**".to_string()),
            Yaml::Str("!candidate/release-dry-**".to_string())
        ]),
        "{rel} starts on a push of candidate/** and leaves candidate/land-** to the gate and \
         candidate/release-dry-** to the rehearsal"
    );
    assert!(at(&on, "push").get("tags").is_none() && at(&on, "push").get("paths").is_none());
}

/// SPEC-20261217-release-rehearsal REQ-6: the rehearsal starts on a push of
/// `candidate/release-dry-**` and on nothing else.
#[test]
fn triggers_a_rehearsal_push_runs_the_rehearsal_and_nothing_else() {
    let rel = format!("{WORKFLOW_DIR}/release-rehearsal.yml");
    let (events, on) = events(&rel);
    assert_eq!(events, names(&["push"]), "{rel} starts on");
    assert_eq!(
        at(&on, "push.branches"),
        &Yaml::Seq(vec![Yaml::Str("candidate/release-dry-**".to_string())]),
        "{rel} starts on a push of candidate/release-dry-** only"
    );
    assert!(at(&on, "push").get("tags").is_none() && at(&on, "push").get("paths").is_none());
}

/// SPEC-20261217-release-rehearsal REQ-7: no job of the rehearsal is named `ci`, and its one
/// aggregate job is named `rehearsal`, so a second check run named `ci` never stands on one commit.
#[test]
fn a_rehearsal_names_no_job_ci_and_aggregates_in_one_job_named_rehearsal() {
    let flow = workflow(&format!("{WORKFLOW_DIR}/release-rehearsal.yml"));
    let jobs = at(&flow, "jobs");
    assert!(jobs.get("ci").is_none(), "a job id `ci`");
    for (id, job) in jobs.map().expect("jobs") {
        if let Some(name) = job.get("name").and_then(Yaml::str) {
            assert_ne!(name, "ci", "the job `{id}` is named ci");
        }
    }
    assert_eq!(text_at(at(jobs, "rehearsal"), "name"), "rehearsal");
    assert_eq!(text_at(at(jobs, "rehearsal"), "if"), "${{ !cancelled() }}");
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

/// SPEC-20261214-ci-build-cache REQ-1 and SPEC-20261217-ci-speed REQ-1: the cache warm run starts
/// on a push of `main` or `warm/**`, on one daily schedule and by hand: only a run on the default
/// branch saves a cache that the one-use `candidate/**` gates can restore, and the schedule and
/// the dispatch always run on it.
#[test]
fn triggers_cache_warm_starts_on_a_main_or_warm_push_or_by_hand() {
    let rel = format!("{WORKFLOW_DIR}/cache-warm.yml");
    let (events, on) = events(&rel);
    assert_eq!(
        events,
        names(&["push", "schedule", "workflow_dispatch"]),
        "{rel} starts on"
    );
    assert_eq!(
        at(&on, "push.branches"),
        &Yaml::Seq(vec![
            Yaml::Str("main".to_string()),
            Yaml::Str("warm/**".to_string())
        ]),
        "{rel} starts on a push of main or warm/** only"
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
    for called in ["release-build.yml", "land-gate-linux.yml"] {
        assert_eq!(
            events(&format!("{WORKFLOW_DIR}/{called}")).0,
            names(&["workflow_call"]),
            "{called} is only called"
        );
    }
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
            "cache-warm.yml",
            "candidate-os.yml",
            "candidate-target.yml",
            "candidate.yml",
            "check-guard.yml",
            "land-gate-linux.yml",
            "land-gate.yml",
            "moai-label-sync.yml",
            "release-build.yml",
            "release-rehearsal.yml",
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

// ==== SPEC-20261212-release-ci-time ====
//
// The release run splits each target's check into legs that run at the same time (nextest
// buckets, one `rest` leg on Linux), starts the builds beside the checks, reads the buckets'
// counts together in a tally job, and treats a docs-only release as its own mode. These tests
// read the checked-in workflow files offline and run the scripts of the workflow steps with bash
// the way the runner does.

const CHECK_FILE: &str = ".github/workflows/candidate-target.yml";
const LAND_GATE: &str = ".github/workflows/land-gate.yml";

/// The legs each target of the release run gets: the bucket count after `of` and whether the
/// target also runs the `rest` leg (clippy, rustfmt, the diff check; on Linux and, since revision 2
/// of SPEC-20261217-release-rehearsal, on Windows native).
/// macOS has the fewest runners to spare: a plan allows five concurrent macOS jobs (GitHub
/// Actions limits page, read 2026-12-12), so its buckets and the one build job stay within five:
/// SPEC-20261217-ci-speed (user decision 2026-12-17) raised the macOS buckets from three to four,
/// which uses all five slots of a release run and leaves none spare (the earlier budget was four).
const LEGS: [(&str, usize, bool); 3] = [
    ("linux-x86_64", 2, true),
    ("macos-arm64", 4, false),
    ("windows-x86_64", 2, true),
];
const MACOS_CONCURRENT_BUDGET: usize = 5;

/// The `run:` script of the step with this `id` in this job. Only the tests that run a script
/// with bash use it, and those exist on unix only.
#[cfg(unix)]
fn step_script(rel: &str, job: &str, id: &str) -> String {
    let flow = workflow(rel);
    let steps = at(&flow, &format!("jobs.{job}.steps"))
        .seq()
        .expect("steps");
    let step = steps
        .iter()
        .find(|s| s.get("id").and_then(Yaml::str) == Some(id))
        .unwrap_or_else(|| panic!("no step {id} in {job}"));
    text_at(step, "run").to_string()
}

/// A JSON array of plain strings, read by hand: `["a","b"]`.
fn json_names(text: &str) -> Vec<String> {
    let inner = text
        .trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_else(|| panic!("not a JSON array: {text}"));
    inner
        .split(',')
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

// ---- the legs (REQ-1, REQ-3 to REQ-6, REQ-12, REQ-13, REQ-14) ----

#[test]
fn release_ci_time_legs() {
    let flow = workflow(RELEASE);
    let mut macos_buckets = 0;
    for (target, buckets, rest) in LEGS {
        let job = at(&flow, &format!("jobs.check-{target}"));
        let legs = json_names(text_at(job, "with.legs"));
        let mut want: Vec<String> = (1..=buckets).map(|k| format!("p{k}of{buckets}")).collect();
        if rest {
            want.push("rest".to_string());
        }
        assert_eq!(legs, want, "{target}: the legs the check is called with");
        if target.starts_with("macos") {
            macos_buckets = buckets;
        }
    }
    // The buckets plus the one macOS build job must fit the limit of five concurrent macOS jobs.
    assert!(
        macos_buckets < MACOS_CONCURRENT_BUDGET,
        "the macOS buckets and the build job use more than {MACOS_CONCURRENT_BUDGET} macOS runners at once"
    );
    // The build starts after the plan and the checks and the builds run in parallel (REQ-14).
    assert_eq!(text_at(at(&flow, "jobs.build"), "needs"), "plan");
    // SPEC-20261217-ci-speed REQ-5 (D-3): the shipped binary is built cold, so no cache entry can
    // reach it; only the check legs (through `candidate-target.yml`) restore the shared cache.
    assert!(
        !repo(RELEASE).contains("rust-cache"),
        "{RELEASE} restores a Rust cache in a job; the release build jobs must build cold"
    );
}

/// The leg step of the reusable check workflow, run with bash for these leg names.
#[cfg(unix)]
mod leg_step {
    use super::*;
    use std::process::{Command, Stdio};
    use tempfile::TempDir;

    fn run(leg: &str) -> (bool, String, String) {
        let dir = TempDir::new().unwrap();
        let output = dir.path().join("output.txt");
        fs::write(&output, "").unwrap();
        let out = Command::new("bash")
            .args([
                "-eo",
                "pipefail",
                "-c",
                &step_script(CHECK_FILE, "check", "leg"),
            ])
            .current_dir(dir.path())
            .env("LEG", leg)
            .env("GITHUB_OUTPUT", &output)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            out.status.success(),
            fs::read_to_string(&output).unwrap(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    #[test]
    fn release_ci_time_legs_the_leg_step_names_what_each_leg_runs() {
        // `all` is today's one job and runs the smoke harness; the last bucket runs it, the
        // others and `rest` do not.
        let (ok, out, err) = run("all");
        assert!(ok, "{err}");
        assert!(
            out.contains("kind=all") && out.contains("smoke=true"),
            "{out}"
        );
        let (ok, out, err) = run("rest");
        assert!(ok, "{err}");
        assert!(
            out.contains("kind=rest") && out.contains("smoke=false"),
            "{out}"
        );
        for (leg, partition, smoke) in [
            ("p1of3", "slice:1/3", "false"),
            ("p2of3", "slice:2/3", "false"),
            ("p3of3", "slice:3/3", "true"),
            ("p1of1", "slice:1/1", "true"),
            ("p12of999", "slice:12/999", "false"),
        ] {
            let (ok, out, err) = run(leg);
            assert!(ok, "{leg}: {err}");
            assert!(out.contains("kind=p"), "{leg}: {out}");
            assert!(
                out.contains(&format!("partition={partition}")),
                "{leg}: {out}"
            );
            assert!(out.contains(&format!("smoke={smoke}")), "{leg}: {out}");
        }
    }

    #[test]
    fn release_ci_time_legs_the_leg_step_refuses_every_other_name() {
        for leg in [
            "", "p0of3", "p4of3", "p1of0", "p01of3", "p1of1000", "pxof3", "rest ", "all,rest",
            "ALL", "p1of3x", "check",
        ] {
            let (ok, out, err) = run(leg);
            assert!(!ok, "'{leg}' was accepted: {out}");
            assert!(
                err.contains("is not all, rest or p<k>of<N>"),
                "'{leg}': {err}"
            );
        }
    }
}

// ---- the default leg (REQ-11) ----

#[test]
fn release_ci_time_default_leg() {
    let flow = workflow(CHECK_FILE);
    assert_eq!(
        text_at(&flow, "on.workflow_call.inputs.legs.default"),
        "[\"all\"]"
    );
    assert_eq!(
        at(&flow, "on.workflow_call.inputs.legs.required"),
        &Yaml::Bool(false)
    );
    assert_eq!(
        text_at(&flow, "jobs.check.strategy.matrix.leg"),
        "${{ fromJSON(inputs.legs) }}"
    );
    // The caller decides whether one failing leg cancels the others (SPEC-20261213-landing-pipeline-waste
    // REQ-34): the default keeps every leg running, so a release run shows every failing leg.
    assert_eq!(
        at(&flow, "on.workflow_call.inputs.fail_fast.default"),
        &Yaml::Bool(false),
        "one failing leg never cancels the others unless the caller says so"
    );
    assert_eq!(
        at(&flow, "on.workflow_call.inputs.fail_fast.required"),
        &Yaml::Bool(false)
    );
    assert_eq!(
        text_at(&flow, "on.workflow_call.inputs.fail_fast.type"),
        "boolean"
    );
    assert_eq!(
        text_at(&flow, "jobs.check.strategy.fail-fast"),
        "${{ inputs.fail_fast }}"
    );
    assert!(
        !repo(RELEASE).contains("fail_fast"),
        "{RELEASE} turns the fail-fast input on"
    );
    // The outputs the callers always read now come from the tally, under the same names.
    for name in ["sha", "tests_run", "tests_passed", "tests_skipped"] {
        assert_eq!(
            text_at(&flow, &format!("on.workflow_call.outputs.{name}.value")),
            format!("${{{{ jobs.tally.outputs.{name} }}}}"),
            "{name}"
        );
    }
    // SPEC-20261217-ci-speed (revision 2): the land gate runs its Windows target as two buckets
    // and the `rest` leg, the one-job default (1376.8 s of tests in one job) is gone. `rest` is
    // the one place the Windows native clippy -D warnings, fmt and diff-check run, so dropping it
    // would weaken the gate. Every job name keeps `windows`, which is how the landing reads the
    // run (`verdict` in `src/card/land/ci_gate.rs`).
    let gate = workflow(LAND_GATE);
    assert_eq!(
        json_names(text_at(at(&gate, "jobs.windows"), "with.legs")),
        vec!["p1of2".to_string(), "p2of2".to_string(), "rest".to_string()],
        "{LAND_GATE}: the Windows target runs as two buckets and the rest leg"
    );
    assert_eq!(
        text_at(at(&gate, "jobs.windows"), "name"),
        "windows",
        "{LAND_GATE}: the landing matches job names on the substring `windows`"
    );
    // SPEC-20261213-landing-pipeline-waste: the land gate turns fail-fast on for its Windows legs.
    assert_eq!(
        at(&gate, "jobs.windows.with.fail_fast"),
        &Yaml::Bool(true),
        "{LAND_GATE} must turn fail-fast on"
    );
    // The job keeps its name `check` for the default leg.
    assert!(text_at(&flow, "jobs.check.name").contains("matrix.leg == 'all' && 'check'"));
}

// ---- the tally (REQ-5 to REQ-10) ----

#[cfg(unix)]
mod tally {
    use super::*;
    use std::process::{Command, Stdio};
    use tempfile::TempDir;

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
    const TARGET: &str = "linux-x86_64";

    /// One bucket's record: leg, commit, run, passed, skipped.
    struct Record(
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
    );

    fn good(leg: &'static str, run: &'static str, skipped: &'static str) -> Record {
        Record(leg, SHA, run, run, skipped)
    }

    /// Runs the tally script over these named legs and records; returns whether it passed, the
    /// `key=value` lines it wrote to `GITHUB_OUTPUT`, and its standard error.
    fn run(legs: &str, records: &[Record]) -> (bool, String, String) {
        let dir = TempDir::new().unwrap();
        let output = dir.path().join("output.txt");
        fs::write(&output, "").unwrap();
        for Record(leg, sha, run, passed, skipped) in records {
            let folder = dir
                .path()
                .join("records")
                .join(format!("check-record-{TARGET}-{leg}"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("record.txt"),
                format!("leg={leg}\nsha={sha}\nrun={run}\npassed={passed}\nskipped={skipped}\n"),
            )
            .unwrap();
        }
        let out = Command::new("bash")
            .args([
                "-eo",
                "pipefail",
                "-c",
                &step_script(CHECK_FILE, "tally", "tally"),
            ])
            .current_dir(dir.path())
            .env("LEGS", legs)
            .env("TARGET", TARGET)
            .env("PINNED", SHA)
            .env("ALL_SHA", SHA)
            .env("ALL_RUN", "7")
            .env("ALL_PASSED", "7")
            .env("ALL_SKIPPED", "2")
            .env("GITHUB_OUTPUT", &output)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            out.status.success(),
            fs::read_to_string(&output).unwrap(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn refused(legs: &str, records: &[Record], message: &str) {
        let (ok, out, err) = run(legs, records);
        assert!(!ok, "the tally passed: {out}");
        assert!(err.contains(message), "want {message:?} in: {err}");
        assert!(out.is_empty(), "a failed tally wrote outputs: {out}");
    }

    const THREE: &str = "[\"p1of3\",\"p2of3\",\"p3of3\"]";

    fn complete() -> Vec<Record> {
        // Total 311 tests: the buckets run 100, 101 and 100, and 10 are run by no bucket.
        vec![
            good("p1of3", "100", "211"),
            good("p2of3", "101", "210"),
            good("p3of3", "100", "211"),
        ]
    }

    #[test]
    fn release_ci_time_tally_returns_the_sums_of_a_complete_set() {
        let (ok, out, err) = run(THREE, &complete());
        assert!(ok, "{err}");
        for line in [
            &format!("sha={SHA}"),
            "tests_run=301",
            "tests_passed=301",
            "tests_skipped=10",
        ] {
            assert!(out.lines().any(|l| l == line), "{line} not in:\n{out}");
        }
    }

    #[test]
    fn release_ci_time_tally_ignores_the_rest_leg_and_keeps_the_default_leg_outputs() {
        let (ok, out, err) = run("[\"p1of3\",\"p2of3\",\"p3of3\",\"rest\"]", &complete());
        assert!(ok, "{err}");
        assert!(out.lines().any(|l| l == "tests_run=301"), "{out}");
        // The one default leg passes its own, already checked, outputs on.
        let (ok, out, err) = run("[\"all\"]", &[]);
        assert!(ok, "{err}");
        for line in ["tests_run=7", "tests_passed=7", "tests_skipped=2"] {
            assert!(out.lines().any(|l| l == line), "{line} not in:\n{out}");
        }
    }

    #[test]
    fn release_ci_time_tally_names_a_missing_record() {
        let mut records = complete();
        records.remove(1);
        refused(THREE, &records, "bucket p2of3: its record is missing");
    }

    #[test]
    fn release_ci_time_tally_names_a_differing_total() {
        let records = vec![
            good("p1of3", "100", "211"),
            good("p2of3", "101", "999"),
            good("p3of3", "100", "211"),
        ];
        refused(
            THREE,
            &records,
            "bucket p2of3: run plus skipped is 1100, another bucket sees 311",
        );
    }

    /// SPEC-20261212-review-followups REQ-9: every bucket sees the same total (run plus skipped),
    /// so buckets that together ran more than that total ran a test twice.
    #[test]
    fn release_ci_time_tally_names_buckets_that_ran_more_than_the_total_they_see() {
        let records = vec![
            good("p1of3", "150", "100"),
            good("p2of3", "150", "100"),
            good("p3of3", "150", "100"),
        ];
        refused(
            THREE,
            &records,
            "the buckets ran 450 tests, above the total 250 they see",
        );
    }

    #[test]
    fn release_ci_time_tally_names_a_bucket_whose_passed_is_not_its_run() {
        let mut records = complete();
        records[2] = Record("p3of3", SHA, "100", "99", "211");
        refused(THREE, &records, "bucket p3of3: 99 of 100 tests passed");
    }

    #[test]
    fn release_ci_time_tally_names_a_bucket_that_ran_nothing_or_gave_no_number() {
        let mut records = complete();
        records[0] = Record("p1of3", SHA, "0", "0", "311");
        refused(THREE, &records, "bucket p1of3: no tests ran (run=0)");
        let mut records = complete();
        records[1] = Record("p2of3", SHA, "", "", "");
        refused(
            THREE,
            &records,
            "bucket p2of3: run is '', not a whole number",
        );
        let mut records = complete();
        records[1] = Record("p2of3", SHA, "10x", "10x", "5");
        refused(
            THREE,
            &records,
            "bucket p2of3: run is '10x', not a whole number",
        );
    }

    #[test]
    fn release_ci_time_tally_names_a_bucket_that_checked_another_commit() {
        let mut records = complete();
        records[0] = Record(
            "p1of3",
            "fedcba9876543210fedcba9876543210fedcba98",
            "100",
            "100",
            "211",
        );
        refused(
            THREE,
            &records,
            "bucket p1of3: it checked 'fedcba9876543210",
        );
    }

    #[test]
    fn release_ci_time_tally_names_a_record_nobody_planned() {
        let mut records = complete();
        records.push(good("p4of4", "10", "301"));
        refused(
            THREE,
            &records,
            "the record 'check-record-linux-x86_64-p4of4' is not one of the 3 buckets",
        );
    }

    #[test]
    fn release_ci_time_tally_refuses_a_set_of_legs_that_is_not_one_to_n() {
        // Two names for three buckets, a repeated name, buckets of different counts, a
        // bucket above its count, and no bucket at all.
        refused(
            "[\"p1of3\",\"p2of3\"]",
            &complete(),
            "2 buckets named, 3 expected",
        );
        refused(
            "[\"p1of3\",\"p1of3\",\"p3of3\"]",
            &complete(),
            "the leg 'p1of3' is named twice",
        );
        refused(
            "[\"p1of3\",\"p2of2\"]",
            &complete(),
            "the leg 'p2of2' names 2 buckets, another leg names 3",
        );
        refused("[\"p4of3\"]", &complete(), "is above its own bucket count");
        refused("[\"rest\"]", &[], "the caller named no bucket");
        refused("[]", &[], "the caller named no leg");
        refused(
            "[\"check\"]",
            &[],
            "the leg 'check' is not rest or p<k>of<N>",
        );
    }

    #[test]
    fn release_ci_time_tally_reads_its_inputs_from_the_environment_only() {
        let script = step_script(CHECK_FILE, "tally", "tally");
        assert!(!script.contains("${{"), "an expression inside the script");
        for var in [
            "LEGS",
            "TARGET",
            "PINNED",
            "ALL_RUN",
            "ALL_PASSED",
            "ALL_SKIPPED",
        ] {
            assert!(
                script.contains(&format!("${var}")) || script.contains(&format!("${{{var}}}")),
                "{var}"
            );
        }
    }
}

// ---- the plan's mode (REQ-16, REQ-17) ----

#[cfg(unix)]
mod plan_mode {
    use super::*;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use tempfile::TempDir;

    /// A throwaway repository with the git environment of the test process taken out.
    struct World {
        dir: TempDir,
    }

    impl World {
        fn new() -> Self {
            let world = World {
                dir: TempDir::new().unwrap(),
            };
            world.git(&["init", "-q", "-b", "main"]);
            assert!(
                world.path().join(".git").exists(),
                "git init made no repository"
            );
            world
        }

        fn path(&self) -> PathBuf {
            self.dir.path().join("work")
        }

        fn git(&self, args: &[&str]) -> String {
            // The shared fixture runner: background maintenance off, the machine's own git
            // configuration ignored. The identity and the signing switches ride on the call.
            let work = self.path();
            fs::create_dir_all(&work).unwrap();
            let mut full = vec![
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "tag.gpgsign=false",
            ];
            full.extend_from_slice(args);
            crate::common::git::git(&work, &full)
        }

        /// Writes these files, commits them and returns the commit.
        fn commit(&self, files: &[(&str, &str)]) -> String {
            for (name, body) in files {
                let path = self.path().join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, body).unwrap();
            }
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", "change"]);
            self.git(&["rev-parse", "HEAD"])
        }

        fn tag(&self, name: &str, commit: &str) {
            self.git(&["tag", name, commit]);
        }

        /// Runs the mode step for this pushed commit; returns (mode, previous_tag, log).
        fn mode(&self, pushed: &str) -> (String, String, String) {
            run_in(&self.path(), pushed)
        }
    }

    fn run_in(work: &Path, pushed: &str) -> (String, String, String) {
        run_with(work, pushed, &[])
    }

    /// [`run_in`] with more variables on the step's environment.
    fn run_with(work: &Path, pushed: &str, extra: &[(&str, &str)]) -> (String, String, String) {
        let out_dir = TempDir::new().unwrap();
        let output = out_dir.path().join("output.txt");
        fs::write(&output, "").unwrap();
        let out = Command::new("bash")
            .args([
                "-eo",
                "pipefail",
                "-c",
                &step_script(RELEASE, "plan", "mode"),
            ])
            .current_dir(work)
            .env_remove("GIT_DIR")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("PUSHED", pushed)
            .env("GITHUB_OUTPUT", &output)
            .envs(extra.iter().copied())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "the mode step exited non-zero: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let written = fs::read_to_string(&output).unwrap();
        let value = |key: &str| {
            written
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{key}=")))
                .unwrap_or_else(|| panic!("no {key} in {written:?}"))
                .to_string()
        };
        (
            value("mode"),
            value("previous_tag"),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }

    /// A release history: a first commit with source and a README, tagged as a release.
    fn released() -> (World, String) {
        let world = World::new();
        let first = world.commit(&[
            ("src/fixture_a.rs", "pub fn a() {}\n"),
            ("README.txt", "one\n"),
            ("docs/guide.md", "guide\n"),
            ("docs-site/index.md", "site\n"),
        ]);
        world.tag("moai-adk-v4.2650.0", &first);
        (world, first)
    }

    #[test]
    fn release_ci_time_plan_mode_docs_when_only_docs_paths_changed_since_an_ancestor_tag() {
        for files in [
            vec![("docs-site/index.md", "new site\n")],
            vec![("docs/guide.md", "new guide\n")],
            vec![("README.txt", "two\n")],
            vec![
                ("docs-site/new/page.md", "page\n"),
                ("docs/other.md", "other\n"),
                ("README.txt", "three\n"),
            ],
            vec![("README-ko.md", "ko\n")],
        ] {
            let (world, _) = released();
            let pushed = world.commit(&files);
            let (mode, previous, log) = world.mode(&pushed);
            assert_eq!(mode, "docs", "{files:?}: {log}");
            assert_eq!(previous, "moai-adk-v4.2650.0", "{files:?}");
        }
    }

    #[test]
    fn release_ci_time_plan_mode_full_for_a_path_outside_the_docs_list() {
        for files in [
            vec![("src/fixture_a.rs", "pub fn b() {}\n")],
            // A source file beside a docs file is still a source change.
            vec![
                ("src/fixture_a.rs", "pub fn c() {}\n"),
                ("docs/guide.md", "g\n"),
            ],
            vec![("tools/fixture.toml", "[package]\n")],
            vec![(".github/workflows/release.yml", "name: x\n")],
            // A README that is not a root file, and a folder named README, are not root files.
            vec![("sub/README.txt", "x\n")],
            vec![("README/page.md", "x\n")],
            vec![("docsx/guide.md", "x\n")],
        ] {
            let (world, _) = released();
            let pushed = world.commit(&files);
            let (mode, previous, log) = world.mode(&pushed);
            assert_eq!(mode, "full", "{files:?}: {log}");
            assert_eq!(previous, "", "{files:?}");
            assert!(log.contains("mode full: "), "{files:?}: {log}");
        }
    }

    #[test]
    fn release_ci_time_plan_mode_full_when_a_source_file_moves_into_docs() {
        // A rename shows only its new name unless renames are turned off.
        let (world, _) = released();
        world.git(&["mv", "src/fixture_a.rs", "docs/lib.rs"]);
        world.git(&["commit", "-q", "-m", "move"]);
        let pushed = world.git(&["rev-parse", "HEAD"]);
        let (mode, _, log) = world.mode(&pushed);
        assert_eq!(mode, "full", "{log}");
        assert!(log.contains("src/fixture_a.rs"), "{log}");
    }

    #[test]
    fn release_ci_time_plan_mode_full_without_a_usable_previous_tag() {
        // No tag at all.
        let world = World::new();
        world.commit(&[("README.txt", "one\n")]);
        let pushed = world.commit(&[("README.txt", "two\n")]);
        let (mode, _, log) = world.mode(&pushed);
        assert_eq!(mode, "full", "{log}");
        assert!(log.contains("no release tag exists"), "{log}");
        // A tag that is not an ancestor of the pushed commit.
        let (world, first) = released();
        world.git(&["checkout", "-q", "-b", "side"]);
        let side = world.commit(&[("docs/side.md", "side\n")]);
        world.tag("moai-adk-v4.2650.1", &side);
        world.git(&["checkout", "-q", "main"]);
        let _ = first;
        world.git(&["tag", "-d", "moai-adk-v4.2650.0"]);
        let pushed = world.commit(&[("README.txt", "two\n")]);
        let (mode, _, log) = world.mode(&pushed);
        assert_eq!(mode, "full", "{log}");
        assert!(log.contains("no release tag is an ancestor"), "{log}");
        // The pushed commit is the tagged commit itself.
        let (world, first) = released();
        let (mode, _, log) = world.mode(&first);
        assert_eq!(mode, "full", "{log}");
    }

    #[test]
    fn release_ci_time_plan_mode_full_when_nothing_changed_or_a_tag_has_another_shape() {
        // An empty change since the tag.
        let (world, _) = released();
        world.git(&["commit", "-q", "--allow-empty", "-m", "empty"]);
        let pushed = world.git(&["rev-parse", "HEAD"]);
        let (mode, _, log) = world.mode(&pushed);
        assert_eq!(mode, "full", "{log}");
        assert!(log.contains("no path changed"), "{log}");
        // A tag of the family that does not spell moai-adk-v{head}.{yearweek}.{serial}.
        for bad in [
            "moai-adk-v4.2650.00",
            "moai-adk-v4.265.0",
            "moai-adk-vnext",
            "moai-adk-v4.2650.0-rc1",
        ] {
            let (world, first) = released();
            world.tag(bad, &first);
            let pushed = world.commit(&[("README.txt", "two\n")]);
            let (mode, _, log) = world.mode(&pushed);
            assert_eq!(mode, "full", "{bad}: {log}");
            assert!(log.contains("has another shape"), "{bad}: {log}");
        }
    }

    #[test]
    fn release_ci_time_plan_mode_picks_the_highest_version_among_the_ancestor_tags() {
        // 4.2650.10 is above 4.2650.9 by number, not by text.
        let world = World::new();
        let first = world.commit(&[("src/fixture_a.rs", "a\n")]);
        world.tag("moai-adk-v4.2650.9", &first);
        let second = world.commit(&[("src/fixture_a.rs", "b\n")]);
        world.tag("moai-adk-v4.2650.10", &second);
        let pushed = world.commit(&[("docs/a.md", "a\n")]);
        let (mode, previous, log) = world.mode(&pushed);
        assert_eq!(mode, "docs", "{log}");
        assert_eq!(previous, "moai-adk-v4.2650.10");
    }

    /// SPEC-20261212-review-followups REQ-1: when git cannot answer whether the newest release
    /// tag is an ancestor (an exit other than 0 and 1), the step does not go on to an older tag:
    /// the answer is `full` and the log names the failure. A `git` ahead on PATH fails the
    /// ancestor question for one commit and hands every other call to the real git.
    #[test]
    fn release_ci_time_plan_mode_full_when_git_cannot_answer_the_ancestor_question() {
        let (world, _) = released();
        // The older tag sits on a commit whose change since it is docs only, so an older tag
        // that is read after the newest one failed would give `docs`.
        let second = world.commit(&[("docs/guide.md", "second\n")]);
        world.tag("moai-adk-v4.2650.1", &second);
        let pushed = world.commit(&[("docs/guide.md", "third\n")]);
        // Same history, no failure: the newest tag is the previous one.
        let (mode, previous, log) = world.mode(&pushed);
        assert_eq!(mode, "docs", "{log}");
        assert_eq!(previous, "moai-adk-v4.2650.1");
        // The failure: git answers 128 for the newest tag's commit.
        let shim = TempDir::new().unwrap();
        let script = shim.path().join("git");
        fs::write(
            &script,
            "#!/bin/sh\n\
             if [ \"$1\" = merge-base ] && [ \"$3\" = \"$FAIL_COMMIT\" ]; then\n\
             echo 'fatal: shim cannot answer' >&2\n\
             exit 128\n\
             fi\n\
             exec \"$REAL_GIT\" \"$@\"\n",
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let real_git = crate::common::git::git_executable();
        let path = crate::common::git::path_env_with(&[shim.path(), real_git.parent().unwrap()]);
        let (mode, previous, log) = run_with(
            &world.path(),
            &pushed,
            &[
                ("PATH", path.as_str()),
                ("REAL_GIT", real_git.to_str().unwrap()),
                ("FAIL_COMMIT", second.as_str()),
            ],
        );
        assert_eq!(mode, "full", "{log}");
        assert_eq!(previous, "", "{log}");
        assert!(
            log.contains("merge-base") && log.contains("128") && log.contains("moai-adk-v4.2650.1"),
            "the log names the failed question, its exit and the tag: {log}"
        );
    }

    #[test]
    fn release_ci_time_plan_mode_full_in_a_folder_that_is_no_repository() {
        let dir = TempDir::new().unwrap();
        let (mode, previous, log) = run_in(dir.path(), "0123456789abcdef0123456789abcdef01234567");
        assert_eq!(mode, "full", "{log}");
        assert_eq!(previous, "");
    }

    #[test]
    fn release_ci_time_plan_mode_reads_its_input_from_the_environment_only() {
        let script = step_script(RELEASE, "plan", "mode");
        assert!(!script.contains("${{"), "an expression inside the script");
        assert!(script.contains("$PUSHED"));
    }
}

// ---- the docs-site job and the check calls (REQ-15, REQ-19, REQ-20) ----

#[test]
fn release_ci_time_docs_site_runs_in_mode_docs_only_and_the_checks_in_mode_full_only() {
    let flow = workflow(RELEASE);
    assert_eq!(
        text_at(at(&flow, "jobs.docs-site"), "if"),
        "${{ needs.plan.outputs.mode == 'docs' }}"
    );
    for (target, _, _) in LEGS {
        assert_eq!(
            text_at(at(&flow, &format!("jobs.check-{target}")), "if"),
            "${{ needs.plan.outputs.mode == 'full' }}"
        );
    }
    let steps = at(&flow, "jobs.docs-site.steps").seq().expect("steps");
    let runs: Vec<(&str, &str)> = steps
        .iter()
        .filter_map(|s| {
            Some((
                s.get("name").and_then(Yaml::str)?,
                s.get("run").and_then(Yaml::str)?,
            ))
        })
        .collect();
    assert_eq!(runs, [("Install", "npm ci"), ("Build", "npm run build")]);
    for name in ["Install", "Build"] {
        let step = steps
            .iter()
            .find(|s| s.get("name").and_then(Yaml::str) == Some(name))
            .unwrap();
        assert_eq!(text_at(step, "working-directory"), "docs-site", "{name}");
    }
    let node = steps
        .iter()
        .find(|s| {
            s.get("uses")
                .and_then(Yaml::str)
                .is_some_and(|u| u.starts_with("actions/setup-node@"))
        })
        .expect("a setup-node step");
    assert_eq!(at(node, "with.node-version"), &Yaml::Int(24));
}
