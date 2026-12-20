//! SPEC-20261217-release-rehearsal AC-3 (REQ-9, REQ-12): the aggregate rule of `rehearsal` and of
//! `ci` is the same script over the same job list. The scripts are run by bash with every
//! combination of the plan's mode and the job results, so a rule that drops a job (a mutant) is
//! seen, and the `needs` list, the `env:` block and the script's own job list are read against
//! each other.

#![cfg(unix)]

use crate::common::CleanEnv;
use crate::github_yaml_read::{file_text, read, Yaml};
use std::{collections::BTreeSet, fs, path::Path, process::Command};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const RELEASE: &str = ".github/workflows/release.yml";
const REHEARSAL: &str = ".github/workflows/release-rehearsal.yml";

fn workflow(rel: &str) -> Yaml {
    let text =
        fs::read_to_string(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let text = file_text(rel, &text).unwrap_or_else(|e| panic!("{e}"));
    read(&text).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The aggregate job of a workflow: `needs`, the `env:` names with their expressions and the script.
struct Aggregate {
    needs: BTreeSet<String>,
    env: Vec<(String, String)>,
    script: String,
}

fn aggregate(rel: &str, job: &str) -> Aggregate {
    let file = workflow(rel);
    let j = file
        .get("jobs")
        .and_then(|jobs| jobs.get(job))
        .unwrap_or_else(|| panic!("{rel}: no job `{job}`"));
    let needs = j
        .get("needs")
        .and_then(Yaml::seq)
        .unwrap_or_else(|| panic!("{rel}: `{job}` needs is no list"))
        .iter()
        .map(|n| n.str().expect("a job name").to_string())
        .collect();
    let step = &j.get("steps").and_then(Yaml::seq).expect("steps")[0];
    let env = step
        .get("env")
        .and_then(Yaml::map)
        .expect("env")
        .iter()
        .map(|(k, v)| (k.clone(), v.str().expect("an expression").to_string()))
        .collect();
    let script = step
        .get("run")
        .and_then(Yaml::str)
        .expect("run")
        .to_string();
    Aggregate { needs, env, script }
}

/// Runs the script with the given variables; `true` when it exits 0.
fn passes(script: &str, vars: &[(&str, &str)]) -> bool {
    let out = Command::new("bash")
        .arg("-c")
        .arg(script)
        .clean_env()
        .env("PATH", "/usr/bin:/bin")
        .env("GITHUB_STEP_SUMMARY", "/dev/null")
        .envs(vars.iter().copied())
        .output()
        .expect("bash runs");
    out.status.success()
}

/// The jobs the loop of the script names, from its `"<job>:${VAR}:<want>"` triples.
fn script_jobs(script: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for word in script.split('"') {
        if let Some((name, rest)) = word.split_once(":${") {
            if rest.contains("}:") && !name.contains(' ') && !name.contains('$') {
                found.insert(name.to_string());
            }
        }
    }
    found
}

/// Every job the aggregate waits for is read by the script, set in `env:` from that job's result,
/// and nothing else is: a job dropped from any of the three lists is a finding.
fn lists_agree(rel: &str, job: &str) {
    let a = aggregate(rel, job);
    let named = script_jobs(&a.script);
    assert_eq!(
        named, a.needs,
        "{rel} {job}: the script's jobs and `needs` differ"
    );
    let from_env: BTreeSet<String> = a
        .env
        .iter()
        .filter_map(|(_, expr)| {
            let inner = expr
                .strip_prefix("${{ needs.")?
                .strip_suffix(".result }}")?;
            Some(inner.to_string())
        })
        .collect();
    assert_eq!(
        from_env, a.needs,
        "{rel} {job}: the `env:` results and `needs` differ"
    );
}

#[test]
fn needs_env_and_script_name_the_same_jobs() {
    lists_agree(RELEASE, "ci");
    lists_agree(REHEARSAL, "rehearsal");
}

/// The variables of one run: `(mode, has_tip, results by job)` for the rehearsal.
fn rehearsal_vars<'a>(
    mode: &'a str,
    has_tip: &'a str,
    result: impl Fn(&str) -> &'a str,
) -> Vec<(&'a str, &'a str)> {
    vec![
        ("MODE", mode),
        ("HAS_TIP", has_tip),
        ("PLAN", result("plan")),
        ("CHECK_LINUX", result("check-linux-x86_64")),
        ("CHECK_MACOS", result("check-macos-arm64")),
        ("CHECK_WINDOWS", result("check-windows-x86_64")),
        ("LAND_GATE", result("land-gate-linux")),
        ("BUILD", result("build")),
        ("DOCS_SITE", result("docs-site")),
    ]
}

/// REQ-9: the rule, job by job. A run is accepted only when every job ended as its mode and tip
/// expect; any one job off its expectation fails it, in both modes, with a tip and without.
#[test]
fn the_rehearsal_accepts_only_a_run_that_ended_as_its_mode_expects() {
    let a = aggregate(REHEARSAL, "rehearsal");
    let jobs = [
        "plan",
        "check-linux-x86_64",
        "check-macos-arm64",
        "check-windows-x86_64",
        "land-gate-linux",
        "build",
        "docs-site",
    ];
    for (mode, tip) in [("full", "true"), ("full", "false"), ("docs", "false")] {
        let want = |job: &str| -> &'static str {
            match (mode, job) {
                (_, "plan") | (_, "build") => "success",
                ("full", "land-gate-linux") if tip == "true" => "success",
                ("full", "docs-site") => "skipped",
                ("full", "land-gate-linux") => "skipped",
                ("full", _) => "success",
                ("docs", "docs-site") => "success",
                _ => "skipped",
            }
        };
        assert!(
            passes(&a.script, &rehearsal_vars(mode, tip, want)),
            "{mode}/{tip}: the expected run was refused"
        );
        for off in jobs {
            for bad in ["failure", "cancelled", "skipped", "success"] {
                if bad == want(off) {
                    continue;
                }
                let result = |job: &str| -> &str {
                    if job == off {
                        bad
                    } else {
                        want(job)
                    }
                };
                assert!(
                    !passes(&a.script, &rehearsal_vars(mode, tip, result)),
                    "{mode}/{tip}: `{off}` ended {bad} and the run passed"
                );
            }
        }
    }
    // A mode that is neither `full` nor `docs` fails whatever the results are.
    let all_ok = |_: &str| "success";
    assert!(!passes(&a.script, &rehearsal_vars("", "false", all_ok)));
    assert!(!passes(&a.script, &rehearsal_vars("other", "true", all_ok)));
}

/// REQ-12: the `ci` aggregate keeps its verdict, the rehearsal's rule is the same script with the
/// one job it adds: with that job set to its expectation, both scripts judge every run of the
/// release's job list alike.
#[test]
fn the_ci_and_rehearsal_rules_judge_alike() {
    let ci = aggregate(RELEASE, "ci");
    let rehearsal = aggregate(REHEARSAL, "rehearsal");
    let results = ["success", "failure", "cancelled", "skipped"];
    for mode in ["full", "docs", ""] {
        for plan in results {
            for check in results {
                for build in results {
                    for docs in results {
                        let ci_vars = vec![
                            ("MODE", mode),
                            ("PLAN", plan),
                            ("CHECK_LINUX", check),
                            ("CHECK_MACOS", check),
                            ("CHECK_WINDOWS", check),
                            ("BUILD", build),
                            ("DOCS_SITE", docs),
                        ];
                        let gate = "skipped";
                        let re_vars = vec![
                            ("MODE", mode),
                            ("HAS_TIP", "false"),
                            ("PLAN", plan),
                            ("CHECK_LINUX", check),
                            ("CHECK_MACOS", check),
                            ("CHECK_WINDOWS", check),
                            ("LAND_GATE", gate),
                            ("BUILD", build),
                            ("DOCS_SITE", docs),
                        ];
                        assert_eq!(
                            passes(&ci.script, &ci_vars),
                            passes(&rehearsal.script, &re_vars),
                            "mode {mode:?} plan {plan} check {check} build {build} docs {docs}"
                        );
                    }
                }
            }
        }
    }
}

/// REQ-7: the rehearsal's aggregate is named `rehearsal`, never `ci`, and no job of the rehearsal
/// carries the name `ci`.
#[test]
fn the_rehearsal_names_no_job_ci() {
    let file = workflow(REHEARSAL);
    let jobs = file.get("jobs").and_then(Yaml::map).expect("jobs");
    assert!(jobs.iter().all(|(k, _)| k != "ci"));
    for (key, j) in jobs {
        assert_ne!(j.get("name").and_then(Yaml::str), Some("ci"), "{key}");
    }
    assert_eq!(
        file.get("jobs")
            .and_then(|j| j.get("rehearsal"))
            .and_then(|j| j.get("name"))
            .and_then(Yaml::str),
        Some("rehearsal")
    );
}
