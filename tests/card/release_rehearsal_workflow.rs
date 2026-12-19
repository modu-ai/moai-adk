//! SPEC-20261217-release-rehearsal AC-2 (REQ-3, REQ-4, REQ-10, REQ-11, REQ-12): `release.yml` and
//! `release-rehearsal.yml` call the same reusable files with the same inputs, the rehearsal holds
//! every job a land-gate run holds, and the verification jobs of the release build need nothing
//! but the build. Everything is read offline from the checked-in files.

use crate::github_yaml_read::{file_text, read, Yaml};
use std::{collections::BTreeSet, fs, path::Path};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const RELEASE: &str = ".github/workflows/release.yml";
const REHEARSAL: &str = ".github/workflows/release-rehearsal.yml";
const BUILD_SET: &str = ".github/workflows/release-build.yml";
const LAND_GATE: &str = ".github/workflows/land-gate.yml";
const LAND_GATE_LINUX: &str = ".github/workflows/land-gate-linux.yml";
const CHECK_CALL: &str = "./.github/workflows/candidate-target.yml";
const BUILD_CALL: &str = "./.github/workflows/release-build.yml";
const GATE_CALL: &str = "./.github/workflows/land-gate-linux.yml";
const CHECK_JOBS: [&str; 3] = [
    "check-linux-x86_64",
    "check-macos-arm64",
    "check-windows-x86_64",
];
/// The jobs of the release build (REQ-10) that read the uploaded binary.
const VERIFY_JOBS: [&str; 5] = [
    "glibc-ceiling",
    "baseline-container",
    "binary-version",
    "v3-archive",
    "installer-archive",
];

fn workflow(rel: &str) -> Yaml {
    let text =
        fs::read_to_string(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let text = file_text(rel, &text).unwrap_or_else(|e| panic!("{e}"));
    read(&text).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn job<'a>(file: &'a Yaml, rel: &str, name: &str) -> &'a Yaml {
    file.get("jobs")
        .and_then(|jobs| jobs.get(name))
        .unwrap_or_else(|| panic!("{rel}: no job `{name}`"))
}

fn with<'a>(job: &'a Yaml, what: &str) -> &'a [(String, Yaml)] {
    job.get("with")
        .and_then(Yaml::map)
        .unwrap_or_else(|| panic!("{what}: no `with` mapping"))
}

fn value<'a>(with: &'a [(String, Yaml)], key: &str) -> Option<&'a Yaml> {
    with.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn needs(job: &Yaml) -> BTreeSet<String> {
    match job.get("needs") {
        Some(Yaml::Str(one)) => BTreeSet::from([one.clone()]),
        Some(Yaml::Seq(items)) => items
            .iter()
            .map(|item| item.str().expect("a job name").to_string())
            .collect(),
        other => panic!("`needs` is {other:?}"),
    }
}

/// The macOS split of `release.yml` before SPEC-20261217-ci-speed (C-1139) and the split the
/// rehearsal already uses: the only pair of `legs` values the two workflows may differ in, until
/// C-1139 lands on the integration branch and `release.yml` follows. Delete this exception then.
const MACOS_LEGS_BEFORE_CI_SPEED: &str = r#"["p1of3","p2of3","p3of3"]"#;
const MACOS_LEGS_CI_SPEED: &str = r#"["p1of4","p2of4","p3of4","p4of4"]"#;
/// The Windows legs of the release and the rehearsal (revision 2 of the SPEC), the legs the land gate runs (C-1139):
/// two nextest buckets and the `rest` leg, which runs the Windows native clippy, rustfmt and diff
/// check that no other job runs on Windows.
const WINDOWS_LEGS: &str = r#"["p1of2","p2of2","rest"]"#;

/// `with` without the `legs` input.
fn without_legs(with: &[(String, Yaml)]) -> Vec<&(String, Yaml)> {
    with.iter().filter(|(k, _)| k != "legs").collect()
}

/// REQ-3: each of the three check legs of the rehearsal is the call, with the inputs, that
/// `release.yml` makes for the same target: the one input that differs is none, but for the macOS
/// `legs` while C-1139 is not yet in `release.yml` (the one allowed pair above).
#[test]
fn the_rehearsal_calls_the_release_check_legs_with_the_same_inputs() {
    let release = workflow(RELEASE);
    let rehearsal = workflow(REHEARSAL);
    for name in CHECK_JOBS {
        let a = job(&release, RELEASE, name);
        let b = job(&rehearsal, REHEARSAL, name);
        assert_eq!(
            a.get("uses").and_then(Yaml::str),
            Some(CHECK_CALL),
            "{name}"
        );
        assert_eq!(
            b.get("uses").and_then(Yaml::str),
            Some(CHECK_CALL),
            "{name}"
        );
        let (wa, wb) = (with(a, name), with(b, name));
        assert_eq!(
            without_legs(wa),
            without_legs(wb),
            "{name}: the inputs of the two workflows differ"
        );
        let (la, lb) = (
            value(wa, "legs").and_then(Yaml::str),
            value(wb, "legs").and_then(Yaml::str),
        );
        let transition = name == "check-macos-arm64"
            && la == Some(MACOS_LEGS_BEFORE_CI_SPEED)
            && lb == Some(MACOS_LEGS_CI_SPEED);
        assert!(
            la.is_some() && (la == lb || transition),
            "{name}: the legs of the two workflows differ: {la:?} and {lb:?}"
        );
    }
}

/// Revision 2 of the SPEC: the Windows check of the release and the rehearsal runs
/// the legs of the land gate (C-1139), `rest` included, so a p0 head that lands on a rehearsal run has had the Windows
/// native clippy `-D warnings`, rustfmt and diff check that the land gate runs.
#[test]
fn the_windows_check_runs_the_rest_leg_in_the_release_and_the_rehearsal() {
    for (rel, name) in [
        (RELEASE, "check-windows-x86_64"),
        (REHEARSAL, "check-windows-x86_64"),
    ] {
        let file = workflow(rel);
        let j = job(&file, rel, name);
        let legs = value(with(j, rel), "legs").and_then(Yaml::str);
        assert_eq!(legs, Some(WINDOWS_LEGS), "{rel} job {name}");
    }
}

/// REQ-3: the build is one reusable file called by both; the rehearsal passes the release's
/// inputs, its own `kind`, and the one more input that prefixes the artifact names.
#[test]
fn the_rehearsal_calls_the_release_build_with_the_same_inputs() {
    let release = workflow(RELEASE);
    let rehearsal = workflow(REHEARSAL);
    let a = job(&release, RELEASE, "build");
    let b = job(&rehearsal, REHEARSAL, "build");
    assert_eq!(a.get("uses").and_then(Yaml::str), Some(BUILD_CALL));
    assert_eq!(b.get("uses").and_then(Yaml::str), Some(BUILD_CALL));
    let (wa, wb) = (with(a, "release build"), with(b, "rehearsal build"));
    for (key, v) in wa {
        if key == "kind" {
            continue;
        }
        assert_eq!(value(wb, key), Some(v), "the input `{key}` differs");
    }
    assert_eq!(value(wa, "kind").and_then(Yaml::str), Some("release"));
    assert_eq!(value(wb, "kind").and_then(Yaml::str), Some("rehearsal"));
    let extra: BTreeSet<&str> = wb
        .iter()
        .map(|(k, _)| k.as_str())
        .filter(|k| value(wa, k).is_none())
        .collect();
    assert_eq!(extra, BTreeSet::from(["artifact_prefix"]));
    assert_eq!(
        value(wb, "artifact_prefix").and_then(Yaml::str),
        Some("rehearsal-")
    );
    assert!(
        value(wa, "artifact_prefix").is_none(),
        "the release adds no prefix"
    );
}

/// REQ-4: the Linux wide check of the rehearsal is the reusable file `land-gate.yml` calls for its
/// Linux job, so the rehearsal holds every job of a land-gate run; the branch input is the one
/// that names the tip, and the rehearsal prefixes its artifact.
#[test]
fn the_rehearsal_holds_every_job_of_a_land_gate_run() {
    let gate = workflow(LAND_GATE);
    let rehearsal = workflow(REHEARSAL);
    let linux = job(&gate, LAND_GATE, "linux");
    assert_eq!(linux.get("uses").and_then(Yaml::str), Some(GATE_CALL));
    let mine = job(&rehearsal, REHEARSAL, "land-gate-linux");
    assert_eq!(mine.get("uses").and_then(Yaml::str), Some(GATE_CALL));
    let w = with(mine, "rehearsal land gate");
    assert_eq!(
        value(w, "branch").and_then(Yaml::str),
        Some("${{ github.ref_name }}")
    );
    assert_eq!(
        value(w, "artifact_prefix").and_then(Yaml::str),
        Some("rehearsal-")
    );
    // The Windows leg of the land gate is the check call the rehearsal makes for Windows.
    let windows = job(&gate, LAND_GATE, "windows");
    assert_eq!(windows.get("uses").and_then(Yaml::str), Some(CHECK_CALL));
    assert!(
        job(&rehearsal, REHEARSAL, "check-windows-x86_64")
            .get("uses")
            .and_then(Yaml::str)
            == Some(CHECK_CALL)
    );
    // The reusable file is called with `workflow_call` and takes the prefix with a default.
    let reusable = workflow(LAND_GATE_LINUX);
    let on = reusable.get("on").expect("on");
    assert!(on.get("workflow_call").is_some(), "{on:?}");
    let prefix = on
        .get("workflow_call")
        .and_then(|c| c.get("inputs"))
        .and_then(|i| i.get("artifact_prefix"))
        .expect("the input artifact_prefix");
    assert_eq!(
        prefix.get("required"),
        Some(&Yaml::Bool(false)),
        "{prefix:?}"
    );
}

/// REQ-10, REQ-11: each verification job of the release build reads the uploaded binary and names
/// the `build` job and no other in `needs`, so one failed verification never skips another; the
/// build set job waits for all of them.
#[test]
fn the_verification_jobs_need_the_build_and_nothing_else() {
    let build = workflow(BUILD_SET);
    for name in VERIFY_JOBS {
        let j = job(&build, BUILD_SET, name);
        assert_eq!(needs(j), BTreeSet::from(["build".to_string()]), "{name}");
        // Nothing but the build's own result gates the job: an `if` may only be about the target.
        if let Some(cond) = j.get("if").and_then(Yaml::str) {
            assert!(!cond.contains("needs."), "{name}: if {cond}");
        }
    }
    let set = job(&build, BUILD_SET, "build-set");
    let waits = needs(set);
    for name in VERIFY_JOBS {
        assert!(waits.contains(name), "build-set does not wait for {name}");
    }
    assert!(waits.contains("build"));
}

/// REQ-12: `release.yml` keeps the one aggregate `ci`, and it waits for the whole build set, whose
/// own aggregate waits for every verification job.
#[test]
fn the_release_aggregate_waits_for_the_whole_build_set() {
    let release = workflow(RELEASE);
    let ci = job(&release, RELEASE, "ci");
    let waits = needs(ci);
    assert!(waits.contains("build"), "{waits:?}");
    for name in CHECK_JOBS {
        assert!(waits.contains(name), "ci does not wait for {name}");
    }
    assert!(
        !waits.contains("land-gate-linux"),
        "the release has no land gate leg"
    );
}
