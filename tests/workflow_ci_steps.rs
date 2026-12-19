//! SPEC-20261130-ci-python-removal: the CI workflows run no Python of their own. The `run:`
//! blocks of the real workflows are executed with the shell the runner uses and with fake
//! programs, and `gate-ci-superseded` and `gate-candidate-summary` are run as built, with the
//! cases of the removed Python tests. Nothing here reaches the network, GitHub or the user's HOME.
#![cfg(unix)]

mod common;
#[path = "card/github_yaml_read.rs"]
mod github_yaml_read;

use common::CleanEnv;
use github_yaml_read::{crlf, file_text, not_allowed, read, Yaml};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const RELEASE: &str = ".github/workflows/release.yml";
const RELEASE_BUILD: &str = ".github/workflows/release-build.yml";
const CANDIDATE_TARGET: &str = ".github/workflows/candidate-target.yml";
const AUDIT_GATE: &str = ".github/workflows/audit-gate.yml";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "fedcba9876543210fedcba9876543210fedcba98";

// --- reading the workflows -------------------------------------------------------------------

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo_text(rel: &str) -> String {
    fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The one loader of a workflow here: the text with CRLF read as LF and every hidden line break
/// refused, and the document.
fn load(file: &str, text: &str) -> Result<(String, Yaml), String> {
    let text = file_text(file, text)?;
    let doc = read(&text).map_err(|e| format!("{file}: {e}"))?;
    Ok((text, doc))
}

fn workflow(rel: &str) -> (String, Yaml) {
    load(rel, &repo_text(rel)).unwrap_or_else(|e| panic!("{e}"))
}

fn at<'a>(value: &'a Yaml, path: &[&str]) -> Option<&'a Yaml> {
    path.iter().try_fold(value, |v, key| v.get(key))
}

fn word<'a>(value: &'a Yaml, path: &[&str]) -> Option<&'a str> {
    at(value, path).and_then(Yaml::str)
}

fn jobs(doc: &Yaml) -> &[(String, Yaml)] {
    at(doc, &["jobs"])
        .and_then(Yaml::map)
        .expect("a `jobs` mapping")
}

/// The steps of a job; a job that calls a reusable workflow has none.
fn steps(job: &Yaml) -> &[Yaml] {
    job.get("steps").and_then(Yaml::seq).unwrap_or_default()
}

fn script_of(step: &Yaml) -> &str {
    word(step, &["run"]).unwrap_or("")
}

// --- running the two commands ----------------------------------------------------------------

#[derive(Debug)]
struct Done {
    code: Option<i32>,
    envelope: Value,
    summary: String,
    output: String,
}

/// `moai <args>` in `dir` with only the given environment; the step summary and the step output
/// are files of `dir`, unless `env` names others.
fn moai(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Done {
    let summary = dir.join("summary.md");
    let output = dir.join("output.txt");
    let out = Command::new(common::MOAI_BIN)
        .args(args)
        .current_dir(dir)
        .clean_env()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", dir)
        .env("GITHUB_STEP_SUMMARY", &summary)
        .env("GITHUB_OUTPUT", &output)
        .envs(env.iter().copied())
        .output()
        .expect("run moai");
    Done {
        code: out.status.code(),
        envelope: serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "no envelope on stdout: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        }),
        summary: fs::read_to_string(summary).unwrap_or_default(),
        output: fs::read_to_string(output).unwrap_or_default(),
    }
}

/// The run was refused: exit `code`, the whole message, and nothing in the two step files.
fn assert_refused(done: &Done, operation: &str, code: i32, message: &str) {
    assert_eq!(done.envelope["operation"], operation, "{done:?}");
    assert_eq!(done.envelope["ok"], false, "{done:?}");
    assert_eq!(done.envelope["error"]["message"], message, "{done:?}");
    assert_eq!(done.code, Some(code), "{done:?}");
    assert_eq!(done.output, "", "{done:?}");
}

// --- scope: the workflows run no Python -------------------------------------------------------

/// No script of these workflows runs `python` any more: the setup-python and PyYAML steps are
/// gone (SPEC-20261210-drop-python-check-step REQ-4) and the unittest step is gone from
/// `tools/local_check.sh` (REQ-1). A line naming `python` fails the check unless it is a
/// comment.
#[test]
fn scope_no_workflow_script_runs_python() {
    for file in [RELEASE, CANDIDATE_TARGET, AUDIT_GATE] {
        let (_, doc) = workflow(file);
        for (name, job) in jobs(&doc) {
            for step in steps(job) {
                assert_ne!(word(step, &["shell"]), Some("python"), "{file} {name}");
                for line in script_of(step).split('\n') {
                    let line = line.trim_start();
                    assert!(
                        line.starts_with('#') || !line.contains("python"),
                        "{file} {name}: {line}"
                    );
                }
            }
        }
    }
}

#[test]
fn scope_a_hidden_lone_cr_is_refused_by_this_loader() {
    let (text, _) = workflow(RELEASE);
    let at = text.find("jobs:\n").expect("a jobs key") + "jobs:".len();
    let line = text[..at].matches('\n').count() + 1;
    let broken = format!("{}\r{}", &text[..at], &text[at..].replacen('\n', "x\n", 1));
    assert_eq!(
        load(RELEASE, &broken).map(|_| ()),
        Err(not_allowed(RELEASE, line, '\r'))
    );
    // `read` refuses the same break on its own. The text this loader gives back for a CRLF
    // checkout is what shows that it reads through `file_text`.
    assert_eq!(load(RELEASE, &crlf(&text)).map(|(text, _)| text), Ok(text));
}

// --- candidate: the three-target verdict -----------------------------------------------------

const TARGETS: [&str; 3] = ["linux-x86_64", "macos-arm64", "windows-x86_64"];
const CANDIDATE_OP: &str = "gate.candidate_summary";

type Row = [String; 6];

fn entry(sha: &str, run: &str, passed: &str, skipped: &str) -> Value {
    json!({"result": "success", "outputs": {
        "sha": sha, "tests_run": run, "tests_passed": passed, "tests_skipped": skipped}})
}

fn all_good() -> Value {
    let mut needs = json!({"pin": {"result": "success", "outputs": {"sha": SHA}}});
    for target in TARGETS {
        needs[target] = entry(SHA, "4000", "4000", "12");
    }
    needs
}

fn row(target: &str, cells: [&str; 5]) -> Row {
    let [a, b, c, d, e] = cells.map(str::to_string);
    [target.to_string(), a, b, c, d, e]
}

fn good_rows() -> Vec<Row> {
    TARGETS
        .iter()
        .map(|t| row(t, ["success", SHA, "4000", "4000", "12"]))
        .collect()
}

fn missing(target: &str) -> Row {
    row(target, ["missing", "-", "-", "-", "-"])
}

/// The whole Markdown the verdict writes: no problem is a PASS.
fn report(heading: &str, rows: &[Row], problems: &[String]) -> String {
    let mut text = format!(
        "## candidate {heading}\n\n| target | result | commit | tests run | passed | skipped |\n| --- | --- | --- | --- | --- | --- |\n"
    );
    for row in rows {
        text.push_str(&format!("| {} |\n", row.join(" | ")));
    }
    text.push('\n');
    if problems.is_empty() {
        text.push_str("verdict: PASS - three targets, one commit, tests run on each\n");
    } else {
        text.push_str("verdict: FAIL\n\n");
        for problem in problems {
            text.push_str(&format!("- {problem}\n"));
        }
    }
    text
}

fn candidate(needs: Option<&str>, sha: Option<&str>) -> Done {
    let dir = tempfile::TempDir::new().unwrap();
    let mut env = Vec::new();
    if let Some(needs) = needs {
        env.push(("NEEDS", needs));
    }
    if let Some(sha) = sha {
        env.push(("GITHUB_SHA", sha));
    }
    moai(dir.path(), &["gate-candidate-summary"], &env)
}

fn judged(needs: &Value) -> Done {
    candidate(Some(&needs.to_string()), Some(SHA))
}

fn assert_pass(done: &Done, text: &str) {
    assert_eq!(done.envelope["operation"], CANDIDATE_OP, "{done:?}");
    assert_eq!(
        done.envelope["result"],
        json!({"verdict": "PASS", "summary": text}),
        "{done:?}"
    );
    assert_eq!(done.code, Some(0), "{done:?}");
    assert_eq!(done.summary, text, "{done:?}");
}

/// A FAIL exits 1, says the whole report in the error and still writes it to the summary.
fn assert_fail(done: &Done, text: &str) {
    assert_refused(done, CANDIDATE_OP, 1, text);
    assert_eq!(done.summary, text, "{done:?}");
}

/// The FAIL of good needs in which one target's entry gave `row` and `problems`.
fn assert_one_target_fails(needs: &Value, target: &str, changed: Row, problems: &[String]) {
    let mut rows = good_rows();
    let at = TARGETS.iter().position(|t| *t == target).unwrap();
    rows[at] = changed;
    assert_fail(&judged(needs), &report(SHA, &rows, problems));
}

#[test]
fn candidate_three_targets_on_the_pinned_commit_pass() {
    let text = report(SHA, &good_rows(), &[]);
    assert_eq!(text.matches(SHA).count(), 4);
    // The dropped platforms are no targets: no row, not required.
    assert!(!text.contains("linux-arm64") && !text.contains("macos-x86_64"));
    assert_pass(&judged(&all_good()), &text);
}

#[test]
fn candidate_a_missing_target_fails() {
    for target in TARGETS {
        let mut needs = all_good();
        needs.as_object_mut().unwrap().remove(target);
        assert_one_target_fails(
            &needs,
            target,
            missing(target),
            &[format!("{target}: missing")],
        );
    }
}

#[test]
fn candidate_a_result_other_than_success_fails() {
    for result in ["failure", "cancelled", "skipped", ""] {
        let mut needs = all_good();
        needs["macos-arm64"]["result"] = json!(result);
        assert_one_target_fails(
            &needs,
            "macos-arm64",
            row("macos-arm64", [result, SHA, "4000", "4000", "12"]),
            &[format!("macos-arm64: result '{result}', not success")],
        );
    }
}

#[test]
fn candidate_a_target_on_another_commit_fails() {
    let mut needs = all_good();
    needs["linux-x86_64"]["outputs"]["sha"] = json!(OTHER);
    assert_one_target_fails(
        &needs,
        "linux-x86_64",
        row("linux-x86_64", ["success", OTHER, "4000", "4000", "12"]),
        &[format!(
            "linux-x86_64: checked out {OTHER}, the run is {SHA}"
        )],
    );
}

#[test]
fn candidate_zero_or_unreadable_test_counts_never_pass() {
    let no_tests = |shown: &str| {
        vec![format!(
            "windows-x86_64: no tests ran (tests_run='{shown}') - compiling is not a pass"
        )]
    };
    for bad in ["0", "000", "", "none", "-1", "1e3", " 4000", "4000 "] {
        let mut needs = all_good();
        needs["windows-x86_64"]["outputs"]["tests_run"] = json!(bad);
        assert_one_target_fails(
            &needs,
            "windows-x86_64",
            row("windows-x86_64", ["success", SHA, bad, "4000", "12"]),
            &no_tests(bad),
        );
    }
    // A count is a string of digits: a JSON number, null or no key means no test ran.
    for (bad, shown) in [(json!(4000), "4000"), (Value::Null, "None")] {
        let mut needs = all_good();
        needs["windows-x86_64"]["outputs"]["tests_run"] = bad;
        assert_one_target_fails(
            &needs,
            "windows-x86_64",
            row("windows-x86_64", ["success", SHA, shown, "4000", "12"]),
            &no_tests(shown),
        );
    }
    let mut needs = all_good();
    needs["windows-x86_64"]["outputs"]["tests_run"] = json!("0");
    needs["windows-x86_64"]["outputs"]["tests_passed"] = json!("0");
    assert_one_target_fails(
        &needs,
        "windows-x86_64",
        row("windows-x86_64", ["success", SHA, "0", "0", "12"]),
        &no_tests("0"),
    );
}

#[test]
fn candidate_passed_must_equal_run() {
    for (passed, shown) in [(json!("3999"), "3999"), (json!(4000), "4000")] {
        let mut needs = all_good();
        needs["macos-arm64"]["outputs"]["tests_passed"] = passed;
        assert_one_target_fails(
            &needs,
            "macos-arm64",
            row("macos-arm64", ["success", SHA, "4000", shown, "12"]),
            &[format!("macos-arm64: {shown} of 4000 tests passed")],
        );
    }
}

/// The counts are compared as numbers of any size, as the removed script compared them.
#[test]
fn candidate_counts_are_compared_as_numbers() {
    let long = "123456789012345678901234567890";
    for (run, passed) in [("04000", "4000"), (long, long)] {
        let mut needs = all_good();
        needs["linux-x86_64"] = entry(SHA, run, passed, "12");
        let mut rows = good_rows();
        rows[0] = row("linux-x86_64", ["success", SHA, run, passed, "12"]);
        assert_pass(&judged(&needs), &report(SHA, &rows, &[]));
    }
}

#[test]
fn candidate_skipped_is_reported_and_may_be_zero() {
    let mut needs = all_good();
    needs["linux-x86_64"]["outputs"]["tests_skipped"] = json!("0");
    needs["windows-x86_64"]["outputs"]["tests_skipped"] = json!("31");
    let mut rows = good_rows();
    rows[0][5] = "0".into();
    rows[2][5] = "31".into();
    assert_pass(&judged(&needs), &report(SHA, &rows, &[]));
}

#[test]
fn candidate_the_pin_job_must_agree_with_the_runs_commit() {
    let mut needs = all_good();
    needs["pin"]["outputs"]["sha"] = json!(OTHER);
    assert_fail(
        &judged(&needs),
        &report(
            SHA,
            &good_rows(),
            &[format!("pin: reports {OTHER}, the run is {SHA}")],
        ),
    );
    let did_not = report(SHA, &good_rows(), &["pin: did not succeed".into()]);
    let mut needs = all_good();
    needs.as_object_mut().unwrap().remove("pin");
    assert_fail(&judged(&needs), &did_not);
    let mut needs = all_good();
    needs["pin"]["result"] = json!("failure");
    assert_fail(&judged(&needs), &did_not);
    // The expected commit is the run's own, not the pin job's claim.
    let mut problems = vec![format!("pin: reports {SHA}, the run is {OTHER}")];
    for target in TARGETS {
        problems.push(format!("{target}: checked out {SHA}, the run is {OTHER}"));
    }
    assert_fail(
        &candidate(Some(&all_good().to_string()), Some(OTHER)),
        &report(OTHER, &good_rows(), &problems),
    );
}

/// The FAIL of good needs in a run whose own commit is `bad`.
fn unreadable_commit(bad: &str) -> String {
    let mut problems = vec![
        "the run's commit is not a 40-character lowercase hex SHA".to_string(),
        format!("pin: reports {SHA}, the run is {bad}"),
    ];
    for target in TARGETS {
        problems.push(format!("{target}: checked out {SHA}, the run is {bad}"));
    }
    report("(unreadable)", &good_rows(), &problems)
}

#[test]
fn candidate_a_malformed_run_commit_fails() {
    let upper = SHA.to_uppercase();
    let long = format!("{SHA}0");
    let letters = "g".repeat(40);
    for bad in ["", "abc", &upper, &long, &letters] {
        assert_fail(
            &candidate(Some(&all_good().to_string()), Some(bad)),
            &unreadable_commit(bad),
        );
    }
}

#[test]
fn candidate_unknown_shapes_fail_instead_of_crashing() {
    let mut nothing = vec!["pin: did not succeed".to_string()];
    nothing.extend(TARGETS.iter().map(|t| format!("{t}: missing")));
    let empty = report(
        SHA,
        &TARGETS.iter().map(|t| missing(t)).collect::<Vec<_>>(),
        &nothing,
    );
    let texts: Value = TARGETS
        .iter()
        .map(|t| (t.to_string(), json!("x")))
        .collect::<serde_json::Map<_, _>>()
        .into();
    for needs in [json!({}), json!({"pin": null}), texts, json!([]), json!(3)] {
        assert_fail(&judged(&needs), &empty);
    }
    let bare: Value = TARGETS
        .iter()
        .map(|t| (t.to_string(), json!({})))
        .collect::<serde_json::Map<_, _>>()
        .into();
    let mut problems = vec!["pin: did not succeed".to_string()];
    for t in TARGETS {
        problems.push(format!("{t}: result 'None', not success"));
        problems.push(format!("{t}: checked out None, the run is {SHA}"));
        problems.push(format!(
            "{t}: no tests ran (tests_run='None') - compiling is not a pass"
        ));
    }
    let rows: Vec<Row> = TARGETS.iter().map(|t| row(t, ["None"; 5])).collect();
    assert_fail(&judged(&bare), &report(SHA, &rows, &problems));
}

/// A value of the needs record is cut to 60 characters, and what is not printable ASCII, and
/// `|`, becomes `?`: it cannot end a table cell or a line.
#[test]
fn candidate_an_untrusted_value_cannot_break_the_table() {
    let mut needs = all_good();
    needs["macos-arm64"]["result"] = json!(format!("a|b\nc\u{e9}d\u{7f}{}", "x".repeat(80)));
    let shown = format!("a?b?c?d?{}", "x".repeat(52));
    assert_one_target_fails(
        &needs,
        "macos-arm64",
        row("macos-arm64", [&shown, SHA, "4000", "4000", "12"]),
        &[format!("macos-arm64: result '{shown}', not success")],
    );
}

#[test]
fn candidate_the_exit_follows_the_verdict() {
    assert_eq!(judged(&all_good()).code, Some(0));
    let mut needs = all_good();
    needs["windows-x86_64"]["result"] = json!("failure");
    assert_eq!(judged(&needs).code, Some(1));
}

#[test]
fn candidate_missing_or_unreadable_inputs_fail_closed() {
    let unread = |why: &str| format!("## candidate\n\nverdict: FAIL\n\n- {why}\n");
    assert_fail(&candidate(None, None), &unread("NEEDS is not set"));
    assert_fail(
        &candidate(Some("not json"), Some(SHA)),
        &unread("NEEDS is not JSON"),
    );
    assert_fail(
        &candidate(Some(""), Some(SHA)),
        &unread("NEEDS is not JSON"),
    );
    assert_fail(
        &candidate(Some(&all_good().to_string()), None),
        &unreadable_commit(""),
    );
}

#[test]
fn candidate_a_summary_that_cannot_be_written_is_no_pass() {
    let dir = tempfile::TempDir::new().unwrap();
    let folder = dir.path().join("a-folder");
    fs::create_dir(&folder).unwrap();
    let needs = all_good().to_string();
    let done = moai(
        dir.path(),
        &["gate-candidate-summary"],
        &[
            ("NEEDS", &needs),
            ("GITHUB_SHA", SHA),
            ("GITHUB_STEP_SUMMARY", folder.to_str().unwrap()),
        ],
    );
    assert_refused(
        &done,
        CANDIDATE_OP,
        1,
        "cannot write GITHUB_STEP_SUMMARY (is a directory)",
    );
}

// --- superseded: a cancelled push run --------------------------------------------------------

const SUPERSEDED_OP: &str = "gate.ci_superseded";
const RECORDED: &str = "tests/fixtures/ci_superseded/run-43728008190.json";
const LEGS: [&str; 2] = ["nextest", "rest"];
/// The leg jobs of the recorded run, in its order; the first two are the replaced waits.
const NAMES: [&str; 8] = [
    "ci / macos-x86_64 / nextest",
    "ci / macos-x86_64 / rest",
    "ci / macos-arm64 / nextest",
    "ci / macos-arm64 / rest",
    "ci / linux-arm64 / nextest",
    "ci / linux-arm64 / rest",
    "ci / linux-x86_64 / nextest",
    "ci / linux-x86_64 / rest",
];

struct Run {
    event: String,
    check_result: String,
    jobs: Vec<Value>,
}

/// The recorded run under the leg names of SPEC-20261119-ci-check-set-legs: every `ci / <target>`
/// job becomes one job per leg with its own concurrency-group annotation. A leg of
/// `wrong_group` keeps the target-only group, the shape before the split.
fn legged(wrong_group: &[&str]) -> Run {
    let recorded: Value = serde_json::from_str(&repo_text(RECORDED)).unwrap();
    let mut jobs = Vec::new();
    for job in recorded["jobs"].as_array().unwrap() {
        let name = job["name"].as_str().unwrap();
        let Some(target) = name.strip_prefix("ci / ") else {
            jobs.push(job.clone());
            continue;
        };
        for (i, leg) in LEGS.iter().enumerate() {
            let mut one = job.clone();
            one["name"] = json!(format!("{name} / {leg}"));
            one["id"] = json!(job["id"].as_u64().unwrap() * 10 + i as u64);
            if !wrong_group.contains(leg) {
                for note in one["annotations"].as_array_mut().unwrap() {
                    let text = note.as_str().unwrap().replace(
                        &format!("ci-push-{target} exists"),
                        &format!("ci-push-{target}-{leg} exists"),
                    );
                    *note = json!(text);
                }
            }
            jobs.push(one);
        }
    }
    Run {
        event: recorded["event"].as_str().unwrap().to_string(),
        check_result: recorded["check_result"].as_str().unwrap().to_string(),
        jobs,
    }
}

fn of<'a>(run: &'a mut Run, name: &str) -> &'a mut Value {
    run.jobs
        .iter_mut()
        .find(|j| j["name"] == name)
        .unwrap_or_else(|| panic!("no job {name}"))
}

fn judge_file(event: &str, check_result: &str, jobs: &str) -> Done {
    let dir = tempfile::TempDir::new().unwrap();
    fs::write(dir.path().join("jobs.json"), jobs).unwrap();
    moai(
        dir.path(),
        &["gate-ci-superseded", "--jobs-file", "jobs.json"],
        &[("EVENT", event), ("CHECK_RESULT", check_result)],
    )
}

fn judge(run: &Run) -> Done {
    judge_file(
        &run.event,
        &run.check_result,
        &Value::from(run.jobs.clone()).to_string(),
    )
}

fn passed(name: &str) -> String {
    format!("`{name}`: success")
}

fn replaced(name: &str) -> String {
    format!("`{name}`: replaced while waiting by a newer merge (its result comes from that run)")
}

fn all_reasons() -> Vec<String> {
    NAMES
        .iter()
        .enumerate()
        .map(|(i, n)| if i < 2 { replaced(n) } else { passed(n) })
        .collect()
}

/// The reasons of a run whose job `name` is the first that is neither passed nor replaced.
fn failed_at(name: &str, conclusion: &str) -> Vec<String> {
    let at = NAMES.iter().position(|n| *n == name).unwrap();
    let mut reasons = all_reasons();
    reasons.truncate(at);
    reasons.push(format!("`{name}`: {conclusion}, not a superseded wait"));
    reasons
}

/// A state was written: exit 0, the whole summary and exactly one output line.
fn assert_state(done: &Done, state: &str, reasons: &[String]) {
    let mut text = format!("## ci-verdict: {state}\n\n");
    for reason in reasons {
        text.push_str(&format!("- {reason}\n"));
    }
    assert_eq!(done.envelope["operation"], SUPERSEDED_OP, "{done:?}");
    assert_eq!(
        done.envelope["result"],
        json!({"state": state, "summary": text}),
        "{done:?}"
    );
    assert_eq!(done.code, Some(0), "{done:?}");
    assert_eq!(done.summary, text, "{done:?}");
    assert_eq!(done.output, format!("state={state}\n"), "{done:?}");
}

fn assert_fails(run: &Run, reasons: &[String]) {
    assert_state(&judge(run), "fail", reasons);
}

fn assert_superseded(run: &Run) {
    assert_state(&judge(run), "superseded", &all_reasons());
}

#[test]
fn superseded_one_wait_among_passed_legs_is_superseded() {
    assert_superseded(&legged(&[]));
}

#[test]
fn superseded_a_failed_leg_beside_the_wait_fails() {
    for name in ["ci / linux-x86_64 / rest", "ci / macos-x86_64 / nextest"] {
        let mut run = legged(&[]);
        of(&mut run, name)["conclusion"] = json!("failure");
        assert_fails(&run, &failed_at(name, "'failure'"));
    }
    let mut run = legged(&[]);
    of(&mut run, "ci / linux-x86_64 / rest")["conclusion"] = json!("failure");
    run.check_result = "failure".into();
    assert_fails(&run, &["matrix result 'failure', not 'cancelled'".into()]);
}

#[test]
fn superseded_a_wait_with_the_target_only_group_fails() {
    for leg in LEGS {
        let name = format!("ci / macos-x86_64 / {leg}");
        assert_fails(&legged(&[leg]), &failed_at(&name, "'cancelled'"));
    }
}

#[test]
fn superseded_a_cancel_for_any_other_reason_fails() {
    let name = "ci / macos-x86_64 / nextest";
    let exact =
        "Canceling since a higher priority waiting request for ci-push-macos-x86_64-nextest exists";
    for annotations in [
        json!(["The job running on runner GitHub Actions 1 has exceeded the maximum execution time of 45 minutes."]),
        json!(["The operation was canceled."]),
        json!(["Canceling since a higher priority waiting request for ci-push-macos-x86_64-rest exists"]),
        json!([format!("{exact}!")]),
        json!([]),
        // The message as a bare string is not read as a substring match.
        json!(exact),
        Value::Null,
    ] {
        let mut run = legged(&[]);
        of(&mut run, name)["annotations"] = annotations;
        assert_fails(&run, &failed_at(name, "'cancelled'"));
    }
}

#[test]
fn superseded_a_cancelled_job_that_started_fails() {
    let name = "ci / macos-x86_64 / rest";
    let started = json!([{"name": "Set up job", "conclusion": "success"}]);
    for (key, value) in [
        ("steps", Some(started)),
        ("steps", Some(Value::Null)),
        // A job whose steps are not reported is not known to be unstarted.
        ("steps", None),
        ("runner_name", Some(json!("GitHub Actions 7"))),
    ] {
        let mut run = legged(&[]);
        match value {
            Some(value) => of(&mut run, name)[key] = value,
            None => {
                of(&mut run, name).as_object_mut().unwrap().remove(key);
            }
        }
        assert_fails(&run, &failed_at(name, "'cancelled'"));
    }
    // No runner: the key may be empty, null or absent.
    let mut run = legged(&[]);
    of(&mut run, name)["runner_name"] = Value::Null;
    assert_superseded(&run);
    of(&mut run, name)
        .as_object_mut()
        .unwrap()
        .remove("runner_name");
    assert_superseded(&run);
}

#[test]
fn superseded_only_a_macos_target_can_be_superseded() {
    let name = "ci / linux-x86_64 / nextest";
    let mut run = legged(&[]);
    let job = of(&mut run, name);
    job["conclusion"] = json!("cancelled");
    job["runner_name"] = json!("");
    job["steps"] = json!([]);
    job["annotations"] = json!([
        "Canceling since a higher priority waiting request for ci-push-linux-x86_64-nextest exists"
    ]);
    assert_fails(&run, &failed_at(name, "'cancelled'"));
}

#[test]
fn superseded_only_a_push_run_can_be_superseded() {
    for event in ["pull_request", "workflow_dispatch", "merge_group", ""] {
        let mut run = legged(&[]);
        run.event = event.into();
        assert_fails(
            &run,
            &[format!(
                "event '{event}': only a push run can be superseded"
            )],
        );
    }
}

#[test]
fn superseded_the_matrix_result_must_be_cancelled() {
    for result in ["success", "failure", "skipped", ""] {
        let mut run = legged(&[]);
        run.check_result = result.into();
        assert_fails(
            &run,
            &[format!("matrix result '{result}', not 'cancelled'")],
        );
    }
}

#[test]
fn superseded_no_target_or_no_replaced_wait_fails() {
    let mut run = legged(&[]);
    run.jobs
        .retain(|j| !j["name"].as_str().unwrap().starts_with("ci / "));
    assert_fails(&run, &["no target was superseded".into()]);
    let mut run = legged(&[]);
    for leg in LEGS {
        of(&mut run, &format!("ci / macos-x86_64 / {leg}"))["conclusion"] = json!("success");
    }
    let mut reasons: Vec<String> = NAMES.iter().map(|n| passed(n)).collect();
    reasons.push("no target was superseded".into());
    assert_fails(&run, &reasons);
}

#[test]
fn superseded_unreadable_job_entries_fail_instead_of_crashing() {
    let no_list = "the run's jobs could not be read";
    let no_job = "a job of the run could not be read";
    for (jobs, reason) in [
        ("null", no_list),
        ("\"x\"", no_list),
        ("[null]", no_job),
        ("[{\"name\": 3}]", no_job),
        (
            "[{\"name\": \"ci / macos-arm64 / nextest\"}]",
            "`ci / macos-arm64 / nextest`: None, not a superseded wait",
        ),
    ] {
        assert_state(
            &judge_file("push", "cancelled", jobs),
            "fail",
            &[reason.to_string()],
        );
    }
}

#[test]
fn superseded_a_jobs_file_that_cannot_be_read_writes_no_state() {
    let message = |why: &str| format!("ci-verdict: the run's jobs could not be read ({why})");
    let done = judge_file("push", "cancelled", "not json");
    assert_refused(
        &done,
        SUPERSEDED_OP,
        2,
        &message("the jobs file is not JSON"),
    );
    assert_eq!(done.summary, "");
    let dir = tempfile::TempDir::new().unwrap();
    let done = moai(
        dir.path(),
        &["gate-ci-superseded", "--jobs-file", "absent.json"],
        &[("EVENT", "push"), ("CHECK_RESULT", "cancelled")],
    );
    assert_refused(
        &done,
        SUPERSEDED_OP,
        2,
        &message("the jobs file cannot be read: entity not found"),
    );
}

#[test]
fn superseded_the_state_line_is_appended_to_the_step_output() {
    let dir = tempfile::TempDir::new().unwrap();
    let run = legged(&[]);
    fs::write(
        dir.path().join("jobs.json"),
        Value::from(run.jobs.clone()).to_string(),
    )
    .unwrap();
    fs::write(dir.path().join("output.txt"), "earlier=1\n").unwrap();
    let done = moai(
        dir.path(),
        &["gate-ci-superseded", "--jobs-file", "jobs.json"],
        &[("EVENT", "push"), ("CHECK_RESULT", "cancelled")],
    );
    assert_eq!(done.output, "earlier=1\nstate=superseded\n", "{done:?}");
    assert!(
        done.summary.contains("ci / macos-x86_64 / rest"),
        "{done:?}"
    );
}

#[test]
fn superseded_a_step_file_that_cannot_be_written_is_no_success() {
    let run = legged(&[]);
    for variable in ["GITHUB_OUTPUT", "GITHUB_STEP_SUMMARY"] {
        let dir = tempfile::TempDir::new().unwrap();
        let folder = dir.path().join("a-folder");
        fs::create_dir(&folder).unwrap();
        fs::write(
            dir.path().join("jobs.json"),
            Value::from(run.jobs.clone()).to_string(),
        )
        .unwrap();
        let done = moai(
            dir.path(),
            &["gate-ci-superseded", "--jobs-file", "jobs.json"],
            &[
                ("EVENT", "push"),
                ("CHECK_RESULT", "cancelled"),
                (variable, folder.to_str().unwrap()),
            ],
        );
        assert_refused(
            &done,
            SUPERSEDED_OP,
            2,
            &format!("cannot write {variable} (is a directory)"),
        );
    }
}

// --- superseded: the live read through a fake gh ---------------------------------------------

const JOBS_PATH: &str = "repos/owner/repo/actions/runs/111/attempts/2/jobs?per_page=100";

fn notes_path(id: u64) -> String {
    format!("repos/owner/repo/check-runs/{id}/annotations")
}

/// A `gh` that logs each call and answers from files: the answer of a URL is the file named by
/// the URL with every other character as `_`, and a URL without a file makes it fail.
struct FakeGh {
    dir: tempfile::TempDir,
}

impl FakeGh {
    fn new() -> Self {
        let dir = tempfile::TempDir::new().unwrap();
        fs::create_dir(dir.path().join("answers")).unwrap();
        common::write_executable(
            &dir.path().join("gh"),
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"{log}\"\nfor url; do :; done\nfile=\"{answers}/$(printf '%s' \"$url\" | tr -c 'A-Za-z0-9' '_')\"\nif [ ! -f \"$file\" ]; then echo 'fake gh: no answer' >&2; exit 1; fi\ncat \"$file\"\n",
                log = dir.path().join("calls.txt").display(),
                answers = dir.path().join("answers").display(),
            ),
        );
        FakeGh { dir }
    }

    fn file(&self, path: &str) -> PathBuf {
        let name: String = format!("https://api.github.com/{path}")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        self.dir.path().join("answers").join(name)
    }

    /// What gh prints for `path`, as it is.
    fn prints(&self, path: &str, text: &str) {
        fs::write(self.file(path), text).unwrap();
    }

    fn answers(&self, path: &str, body: &Value) {
        self.prints(path, &format!("HTTP/2.0 200 OK\n\n{body}"));
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.path().join("calls.txt"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The recorded run as GitHub answers it: the jobs without annotations, and each job's
    /// annotations on its own path.
    fn recorded() -> Self {
        let gh = FakeGh::new();
        let mut jobs = legged(&[]).jobs;
        for job in &mut jobs {
            let notes = job.as_object_mut().unwrap().remove("annotations").unwrap();
            let notes: Vec<Value> = notes
                .as_array()
                .unwrap()
                .iter()
                .map(|m| json!({"message": m, "annotation_level": "failure"}))
                .collect();
            if !notes.is_empty() {
                gh.answers(&notes_path(job["id"].as_u64().unwrap()), &json!(notes));
            }
        }
        gh.answers(JOBS_PATH, &json!({"total_count": jobs.len(), "jobs": jobs}));
        gh
    }

    fn judge(&self) -> Done {
        let dir = tempfile::TempDir::new().unwrap();
        let bin = self.dir.path().join("gh");
        moai(
            dir.path(),
            &["gate-ci-superseded"],
            &[
                ("EVENT", "push"),
                ("CHECK_RESULT", "cancelled"),
                ("GITHUB_REPOSITORY", "owner/repo"),
                ("GITHUB_RUN_ID", "111"),
                ("GITHUB_RUN_ATTEMPT", "2"),
                ("MOAI_FORGE_GH_BIN", bin.to_str().unwrap()),
            ],
        )
    }
}

fn read_call(path: &str) -> String {
    format!("api -X GET -i https://api.github.com/{path}")
}

#[test]
fn superseded_the_read_is_scoped_to_the_attempt_and_reads_cancelled_targets_only() {
    let gh = FakeGh::recorded();
    assert_state(&gh.judge(), "superseded", &all_reasons());
    assert_eq!(
        gh.calls(),
        [
            read_call(JOBS_PATH),
            read_call(&notes_path(1328540680920)),
            read_call(&notes_path(1328540680921)),
        ]
    );
}

#[test]
fn superseded_a_failed_read_writes_no_state() {
    let refused = |gh: &FakeGh, why: &str| {
        let done = gh.judge();
        assert_refused(
            &done,
            SUPERSEDED_OP,
            2,
            &format!("ci-verdict: the run's jobs could not be read ({why})"),
        );
        assert_eq!(done.summary, "", "{done:?}");
    };
    let no_response = |exit: i32, stderr: &str| {
        format!("gh api returned no HTTP response (exit Some({exit})): {stderr}")
    };
    // gh fails: on the second annotation read, and on the first read of all.
    let gh = FakeGh::recorded();
    fs::remove_file(gh.file(&notes_path(1328540680921))).unwrap();
    refused(&gh, &no_response(1, "fake gh: no answer"));
    refused(&FakeGh::new(), &no_response(1, "fake gh: no answer"));
    // What gh prints is no HTTP response, no JSON, an error status or another shape.
    let gh = FakeGh::new();
    gh.prints(JOBS_PATH, "not http");
    refused(&gh, &no_response(0, ""));
    gh.prints(
        JOBS_PATH,
        "HTTP/2.0 404 Not Found\n\n{\"message\":\"Not Found\"}",
    );
    refused(&gh, &format!("GET {JOBS_PATH} answered HTTP 404"));
    gh.prints(JOBS_PATH, "HTTP/2.0 200 OK\n\n<html>");
    refused(&gh, &format!("GET {JOBS_PATH} answered no JSON body"));
    for body in [json!({"total_count": 0}), json!({"jobs": {}})] {
        gh.answers(JOBS_PATH, &body);
        refused(
            &gh,
            &format!("the answer of {JOBS_PATH} has no `jobs` list"),
        );
    }
    for job in [json!(null), json!({"name": 3}), json!({"name": null})] {
        gh.answers(JOBS_PATH, &json!({"jobs": [job]}));
        refused(
            &gh,
            "a job of the live answer is not an object or its name is not a string",
        );
    }
    gh.answers(
        JOBS_PATH,
        &json!({"jobs": [{"name": "ci / macos-arm64 / rest", "conclusion": "cancelled", "id": "7"}]}),
    );
    refused(&gh, "a cancelled job has no numeric id");
    let gh = FakeGh::recorded();
    let notes = notes_path(1328540680920);
    gh.answers(&notes, &json!({}));
    refused(&gh, &format!("the answer of {notes} is not a list"));
    gh.answers(&notes, &json!([1]));
    refused(&gh, &format!("an annotation of {notes} is not an object"));
    // The run is not named.
    let dir = tempfile::TempDir::new().unwrap();
    let done = moai(
        dir.path(),
        &["gate-ci-superseded"],
        &[("EVENT", "push"), ("CHECK_RESULT", "cancelled")],
    );
    assert_refused(
        &done,
        SUPERSEDED_OP,
        2,
        "ci-verdict: the run's jobs could not be read (GITHUB_REPOSITORY is not set)",
    );
}

/// A live job without a name is read as the removed script read it: a state `fail`.
#[test]
fn superseded_a_live_job_without_a_name_fails() {
    let gh = FakeGh::new();
    gh.answers(JOBS_PATH, &json!({"jobs": [{"conclusion": "success"}]}));
    assert_state(
        &gh.judge(),
        "fail",
        &["a job of the run could not be read".into()],
    );
}

// --- gate: the checker lists -----------------------------------------------------------------

const NEW_SOURCES: [&str; 4] = [
    "src/gate_ci_superseded.rs",
    "src/gate_candidate_summary.rs",
    "src/ops/gate_ci_superseded.rs",
    "src/ops/gate_candidate_summary.rs",
];

/// The lists as they were before the swap: the protected list's tools/check_guard.py entry
/// was replaced by src/check_guard.rs (SPEC-20261210-rust-check-guard D-2), and nothing may
/// leave the list silently.
const PROTECTED_BEFORE: [&str; 16] = [
    ".github/workflows/**",
    "tools/ci_scope.py",
    "src/check_guard.rs",
    "tools/protected_checks.json",
    "src/gate*.rs",
    "src/test_weakening.rs",
    "src/audit_gate.rs",
    "src/review_names.rs",
    "REVIEW.md",
    "agents/audit.md",
    "skills/moai/workflows/audit.md",
    "tools/repo_scans.json",
    "tools/self_check.sh",
    "tools/review_checklist.json",
    "AGENTS.md",
    "CLAUDE.md",
];

const TRIGGER_BEFORE: [&str; 7] = [
    "tools/ci_scope.py",
    "tools/check_guard.py",
    "src/self_audit.rs",
    "src/gate_collect.rs",
    "src/gate.rs",
    "src/audit_gate.rs",
    "src/ops/flake_classify.rs",
];

fn repo_json(rel: &str) -> Value {
    serde_json::from_str(&repo_text(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn protected() -> Vec<String> {
    repo_json("tools/protected_checks.json")["protected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().unwrap().to_string())
        .collect()
}

fn trigger() -> Vec<String> {
    repo_json("tools/review_checklist.json")["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "checker-changes")
        .expect("the checker-changes item")["trigger"]["paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["prefix"].as_str().unwrap().to_string())
        .collect()
}

/// `check-guard`'s rule: `/**` is a folder prefix, `*` a whole-path glob, else the exact path.
fn matches(entry: &str, path: &str) -> bool {
    if let Some(folder) = entry.strip_suffix("**") {
        return path.starts_with(folder);
    }
    match entry.split_once('*') {
        Some((head, tail)) => {
            path.len() >= head.len() + tail.len() && path.starts_with(head) && path.ends_with(tail)
        }
        None => entry == path,
    }
}

#[test]
fn gate_the_new_sources_are_in_the_protected_list() {
    let list = protected();
    for file in NEW_SOURCES {
        assert!(root().join(file).is_file(), "{file} does not exist");
        assert!(
            list.iter().any(|e| matches(e, file)),
            "tools/protected_checks.json does not cover {file}"
        );
    }
}

#[test]
fn gate_the_new_sources_are_judged_tier_2() {
    for file in NEW_SOURCES {
        assert_eq!(
            moai_cli::gate::tier_of(Some(0), &[file.to_string()]),
            2,
            "{file}"
        );
    }
}

#[test]
fn gate_the_new_sources_trigger_checker_changes() {
    let prefixes = trigger();
    for file in NEW_SOURCES {
        assert!(
            prefixes.iter().any(|p| file.starts_with(p.as_str())),
            "the checker-changes item does not meet {file}"
        );
    }
}

#[test]
fn gate_the_checker_lists_keep_their_entries() {
    let list = protected();
    for entry in PROTECTED_BEFORE {
        assert!(
            list.iter().any(|e| e == entry),
            "protected list lost {entry}"
        );
    }
    let prefixes = trigger();
    for prefix in TRIGGER_BEFORE {
        assert!(
            prefixes.iter().any(|p| p == prefix),
            "trigger lost {prefix}"
        );
    }
    assert!(moai_cli::gate::TIER2_PREFIXES.contains(&"tools/ci_scope.py"));
}

// --- release check limits and the runner environment step -------------------------------------
// SPEC-20261208-release-check-macos-limit: the macOS check gets 90 minutes (the Windows check
// follows it by SPEC-20261209-release-install-archives, revision 2), and every target prints the
// same four environment values right after the checkout of the pinned commit.

/// The `timeout` the release workflow gives each target check, and the build job's limit: all
/// three target checks get 90 minutes (macOS by SPEC-20261208-release-check-macos-limit, Windows
/// by SPEC-20261209-release-install-archives revision 2, and Linux raised to match by card C-917
/// after release run 48398445067's Linux check job hit the 30-minute limit mid-set).
#[test]
fn release_gives_the_macos_and_windows_checks_ninety_minutes() {
    let (_, doc) = workflow(RELEASE);
    let job = |name: &str| {
        jobs(&doc)
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, job)| job)
            .unwrap_or_else(|| panic!("release.yml has no job {name}"))
    };
    for (name, minutes) in [
        ("check-linux-x86_64", 90),
        ("check-macos-arm64", 90),
        ("check-windows-x86_64", 90),
    ] {
        assert_eq!(
            at(job(name), &["with", "timeout"]),
            Some(&Yaml::Int(minutes)),
            "{name}"
        );
    }
    // The build moved into the reusable `release-build.yml` (SPEC-20261217-release-rehearsal),
    // which `release.yml` calls from its `build` job.
    let (_, build_doc) = workflow(RELEASE_BUILD);
    let build = jobs(&build_doc)
        .iter()
        .find(|(n, _)| n == "build")
        .map(|(_, job)| job)
        .expect("release-build.yml has a build job");
    assert_eq!(
        at(build, &["timeout-minutes"]),
        Some(&Yaml::Int(45)),
        "the build job keeps its limit"
    );
    assert_eq!(
        at(job("build"), &["uses"]),
        Some(&Yaml::Str(
            "./.github/workflows/release-build.yml".to_string()
        )),
        "release.yml calls the build file"
    );
}

/// The `Runner environment` step of the reusable check workflow and what its script prints.
fn environment_script() -> String {
    let (_, doc) = workflow(CANDIDATE_TARGET);
    let (_, job) = jobs(&doc)
        .iter()
        .find(|(n, _)| n == "check")
        .expect("candidate-target.yml has a check job");
    let names: Vec<&str> = steps(job)
        .iter()
        .map(|s| word(s, &["name"]).unwrap_or(""))
        .collect();
    let pinned = names
        .iter()
        .position(|n| *n == "Checked out the pinned commit")
        .expect("the pinned checkout step");
    assert_eq!(
        names.get(pinned + 1),
        Some(&"Runner environment"),
        "the environment step follows the pinned checkout: {names:?}"
    );
    let script = script_of(&steps(job)[pinned + 1]).to_string();
    assert!(
        !script.contains("${{"),
        "no expression inside a run script: {script}"
    );
    script
}

/// Run the script under bash as the runner would, for one `RUNNER_OS`, with a PATH that holds
/// no program at all, so every read falls back to `unavailable`.
fn run_environment(script: &str, os: &str, path: &Path) -> (Option<i32>, String) {
    let out = Command::new("/bin/bash")
        .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script])
        .current_dir(path)
        .clean_env()
        .env("PATH", path)
        .env("RUNNER_OS", os)
        .env("NUMBER_OF_PROCESSORS", "8")
        .output()
        .expect("run bash");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn the_runner_environment_step_prints_four_values_and_never_fails() {
    let script = environment_script();
    let dir = tempfile::TempDir::new().unwrap();
    for os in ["Linux", "macOS", "Windows", "Other"] {
        let (code, stdout) = run_environment(&script, os, dir.path());
        assert_eq!(code, Some(0), "{os}: {stdout}");
        assert!(stdout.contains("git path: unavailable"), "{os}: {stdout}");
        assert!(
            stdout.contains("git version: unavailable"),
            "{os}: {stdout}"
        );
        assert!(
            stdout.contains("disk free of the workspace:\nunavailable"),
            "{os}: {stdout}"
        );
        let cores = if os == "Windows" { "8" } else { "unavailable" };
        assert!(
            stdout.contains(&format!("logical cores: {cores}\n")),
            "{os}: {stdout}"
        );
    }
}

// --- candidate.yml: the card check of a lane's pushed head (SPEC-20261210-card-check-actions) --

const CANDIDATE: &str = ".github/workflows/candidate.yml";

fn candidate_job() -> Yaml {
    let (_, doc) = workflow(CANDIDATE);
    let all = jobs(&doc);
    assert_eq!(all.len(), 1, "candidate.yml has one job");
    all[0].1.clone()
}

#[test]
fn candidate_runs_on_candidate_pushes_only_and_carries_the_contract_name() {
    let (text, doc) = workflow(CANDIDATE);
    assert_eq!(
        word(&doc, &["name"]),
        Some(moai_cli::card::ci_check::WORKFLOW_NAME),
        "the run name is the contract with `card ci-check`"
    );
    let on = doc.get("on").expect("an `on` key");
    assert_eq!(on.map().map(<[_]>::len), Some(1), "one trigger: {on:?}");
    let branches: Vec<&str> = at(on, &["push", "branches"])
        .and_then(Yaml::seq)
        .expect("push branches")
        .iter()
        .filter_map(Yaml::str)
        .collect();
    assert_eq!(
        branches,
        [
            "candidate/**",
            "!candidate/land-**",
            "!candidate/release-dry-**"
        ]
    );
    assert!(
        doc.get("concurrency").is_none() && candidate_job().get("concurrency").is_none(),
        "a newer push never cancels an older run"
    );
    assert!(!text.contains("pull_request"), "no pull request trigger");
    assert_eq!(word(&doc, &["permissions", "contents"]), Some("read"));
    let job = candidate_job();
    assert_eq!(word(&job, &["runs-on"]), Some("ubuntu-24.04"));
}

#[test]
fn candidate_keeps_the_file_rules_of_the_other_workflows() {
    let job = candidate_job();
    for step in steps(&job) {
        let script = script_of(step);
        assert!(
            !script.contains("${{"),
            "no expression inside a run script: {script}"
        );
        if let Some(uses) = word(step, &["uses"]) {
            let (_, pin) = uses.split_once('@').expect("a pinned action");
            assert!(
                pin.len() == 40 && pin.chars().all(|c| c.is_ascii_hexdigit()),
                "pinned to a full commit: {uses}"
            );
        }
    }
}

#[test]
fn candidate_runs_the_card_check_and_keeps_the_receipt_whatever_it_answered() {
    let job = candidate_job();
    let all = steps(&job);
    let check = all
        .iter()
        .find(|s| word(s, &["name"]) == Some("Card check"))
        .expect("a Card check step");
    assert!(
        script_of(check).contains("check affected --card \"${BASE}..${HEAD_SHA}\""),
        "{}",
        script_of(check)
    );
    let upload = all
        .iter()
        .find(|s| word(s, &["name"]) == Some("Card check receipt"))
        .expect("a receipt step");
    assert_eq!(word(upload, &["with", "name"]), Some("card-check"));
    assert_eq!(
        word(upload, &["if"]),
        Some("${{ always() }}"),
        "the receipt is kept after a FAIL too"
    );
    assert_eq!(
        word(upload, &["with", "path"]),
        Some("target/check-affected-*/")
    );
}

/// The range script, run as the runner would with a real throwaway repository: the branch name
/// names the head and the range start, and the script answers their full ids.
#[test]
fn candidate_reads_the_range_from_the_branch_name() {
    check_range_step(&candidate_job(), "candidate/");
}

/// The range step of a candidate workflow's job, run with branch names that start with `prefix`.
fn check_range_step(job: &Yaml, prefix: &str) {
    let script = steps(job)
        .iter()
        .find(|s| word(s, &["name"]) == Some("Range from the branch name"))
        .map(|s| script_of(s).to_string())
        .expect("the range step");
    let dir = tempfile::TempDir::new().unwrap();
    let git = |args: &[&str]| -> String {
        let out = common::git::command()
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args(args)
            .current_dir(dir.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .expect("run git");
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "one"]);
    let base = git(&["rev-parse", "HEAD"]);
    git(&["commit", "-q", "--allow-empty", "-m", "two"]);
    let head = git(&["rev-parse", "HEAD"]);
    let run = |branch: &str, pushed: &str| -> (Option<i32>, String) {
        let out_file = dir.path().join("github-output");
        let _ = fs::remove_file(&out_file);
        let out = Command::new("/bin/bash")
            .args(["--noprofile", "--norc", "-c", &script])
            .current_dir(dir.path())
            .clean_env()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("BRANCH", branch)
            .env("PUSHED", pushed)
            .env("GITHUB_OUTPUT", &out_file)
            .output()
            .expect("run bash");
        (
            out.status.code(),
            fs::read_to_string(&out_file).unwrap_or_default(),
        )
    };
    let name = format!("{prefix}C-9-{}-from-{}", &head[..12], &base[..12]);
    let (code, answer) = run(&name, &head);
    assert_eq!(code, Some(0), "{answer}");
    assert!(answer.contains(&format!("base={base}\n")), "{answer}");
    assert!(answer.contains(&format!("head={head}\n")), "{answer}");
    // A name that names another head, no range start, or a start that is no ancestor is refused.
    let other = format!("{prefix}C-9-{}-from-{}", &base[..12], &base[..12]);
    assert_ne!(run(&other, &head).0, Some(0), "another head");
    assert_ne!(
        run(&format!("{prefix}C-9-nofrom"), &head).0,
        Some(0),
        "no range start"
    );
    assert_ne!(
        run(&name, &base).0,
        Some(0),
        "the push is not the named head"
    );
    // A range start that is no ancestor of the pushed head: a side commit cut from the base.
    git(&["checkout", "-q", "-b", "side", &base]);
    git(&["commit", "-q", "--allow-empty", "-m", "side"]);
    let side = git(&["rev-parse", "HEAD"]);
    let sideways = format!("{prefix}C-9-{}-from-{}", &side[..12], &head[..12]);
    assert_ne!(
        run(&sideways, &side).0,
        Some(0),
        "the start is not an ancestor"
    );
}

// --- candidate-os.yml: the card check on Windows and macOS (SPEC-20261211-candidate-os-check) --

const CANDIDATE_OS: &str = ".github/workflows/candidate-os.yml";

fn candidate_os_job() -> Yaml {
    let (_, doc) = workflow(CANDIDATE_OS);
    let all = jobs(&doc);
    assert_eq!(all.len(), 1, "candidate-os.yml has one job");
    all[0].1.clone()
}

/// The strings of a sequence at `path`.
fn strings<'a>(value: &'a Yaml, path: &[&str]) -> Vec<&'a str> {
    at(value, path)
        .and_then(Yaml::seq)
        .unwrap_or_else(|| panic!("a sequence at {path:?}"))
        .iter()
        .filter_map(Yaml::str)
        .collect()
}

/// REQ-1, REQ-10: the one trigger is a push of `candidate/os-**`, the run name is the contract
/// with `card ci-check --os`, there is no `concurrency`, and the token is read-only.
#[test]
fn candidate_os_runs_on_candidate_os_pushes_only_and_carries_the_contract_name() {
    let (text, doc) = workflow(CANDIDATE_OS);
    assert_eq!(
        word(&doc, &["name"]),
        Some(moai_cli::card::ci_check_os::OS_WORKFLOW_NAME),
        "the run name is the contract with `card ci-check --os`"
    );
    assert_ne!(
        moai_cli::card::ci_check_os::OS_WORKFLOW_NAME,
        moai_cli::card::ci_check::WORKFLOW_NAME,
        "the two workflows never take each other's run"
    );
    let on = doc.get("on").expect("an `on` key");
    assert_eq!(on.map().map(<[_]>::len), Some(1), "one trigger: {on:?}");
    assert_eq!(strings(on, &["push", "branches"]), ["candidate/os-**"]);
    assert!(
        doc.get("concurrency").is_none() && candidate_os_job().get("concurrency").is_none(),
        "a newer push never cancels an older run"
    );
    assert!(!text.contains("pull_request"), "no pull request trigger");
    assert_eq!(word(&doc, &["permissions", "contents"]), Some("read"));
    assert_eq!(
        word(&candidate_os_job(), &["permissions", "contents"]),
        Some("read")
    );
    assert_eq!(
        moai_cli::card::ci_check_os::OS_WORKFLOW_FILE,
        CANDIDATE_OS,
        "the file the command looks for in the pushed tree"
    );
}

/// REQ-10: no expression inside a `run:` script and every `uses` pinned to a full commit.
#[test]
fn candidate_os_keeps_the_file_rules_of_the_other_workflows() {
    let job = candidate_os_job();
    for step in steps(&job) {
        let script = script_of(step);
        assert!(
            !script.contains("${{"),
            "no expression inside a run script: {script}"
        );
        if let Some(uses) = word(step, &["uses"]) {
            let (_, pin) = uses.split_once('@').expect("a pinned action");
            assert!(
                pin.len() == 40 && pin.chars().all(|c| c.is_ascii_hexdigit()),
                "pinned to a full commit: {uses}"
            );
        }
    }
}

/// REQ-1, REQ-3: both runners, both sides; the artifact names are the ones the command reads.
#[test]
fn candidate_os_runs_both_sides_on_both_runners_and_names_the_artifacts_the_command_reads() {
    let job = candidate_os_job();
    let matrix = at(&job, &["strategy", "matrix"]).expect("a matrix");
    assert_eq!(strings(matrix, &["side"]), ["head", "base"]);
    let os: Vec<&str> = strings(matrix, &["os"]);
    use moai_cli::card::ci_check_os::OsKind;
    assert_eq!(os, [OsKind::Windows.word(), OsKind::Macos.word()]);
    let runners: Vec<(&str, &str)> = at(matrix, &["include"])
        .and_then(Yaml::seq)
        .expect("include entries")
        .iter()
        .map(|e| (word(e, &["os"]).unwrap(), word(e, &["runner"]).unwrap()))
        .collect();
    assert_eq!(
        runners,
        [("windows", "windows-2025"), ("macos", "macos-15")],
        "the runner labels of the release"
    );
    assert_eq!(word(&job, &["runs-on"]), Some("${{ matrix.runner }}"));
    // The upload name is `os-<os>-<side>`, the artifact name `OsKind::artifact` reads.
    let all = steps(&job);
    let upload = all
        .iter()
        .find(|s| word(s, &["name"]) == Some("Card check logs"))
        .expect("the log upload step");
    assert_eq!(
        word(upload, &["with", "name"]),
        Some("os-${{ matrix.os }}-${{ matrix.side }}")
    );
    assert_eq!(OsKind::Windows.artifact("head"), "os-windows-head");
    assert_eq!(OsKind::Macos.artifact("base"), "os-macos-base");
    assert_eq!(
        word(upload, &["if"]),
        Some("${{ always() }}"),
        "the logs are kept after a FAIL too"
    );
    assert_eq!(
        word(upload, &["with", "path"]),
        Some("target/check-affected-*/")
    );
}

/// REQ-3: the base side moves to the base tree before the check and runs the same program.
#[test]
fn candidate_os_runs_the_same_card_check_on_the_base_tree() {
    let job = candidate_os_job();
    let all = steps(&job);
    let position = |name: &str| {
        all.iter()
            .position(|s| word(s, &["name"]) == Some(name))
            .unwrap_or_else(|| panic!("a step named {name}"))
    };
    let (build, to_base, check) = (
        position("Build moai"),
        position("Move to the base tree"),
        position("Card check"),
    );
    assert!(
        build < to_base && to_base < check,
        "the program is built from the head tree before the base tree is checked out"
    );
    assert_eq!(
        word(&all[to_base], &["if"]),
        Some("${{ matrix.side == 'base' }}")
    );
    assert!(
        script_of(&all[to_base]).contains("git checkout --detach \"$BASE\""),
        "{}",
        script_of(&all[to_base])
    );
    assert!(
        script_of(&all[check]).contains("\"$BIN\" check affected --card \"${BASE}..${HEAD_SHA}\""),
        "{}",
        script_of(&all[check])
    );
    assert!(
        script_of(&all[build]).contains("moai-bin"),
        "the built program is copied out of target/ so the base build never replaces it"
    );
}

/// AC-2: the range step reads the range from the branch name and refuses a name whose head or
/// range start does not match.
#[test]
fn candidate_os_reads_the_range_from_the_branch_name() {
    check_range_step(&candidate_os_job(), "candidate/os-");
}

// --- the site build of the card check needs Node ---------------------------------------------

/// The Node major `docs-site/package.json` requires, and the one the three workflows install.
const SITE_NODE: &str = "24";

/// REQ-6 of SPEC-20261212-site-build-in-card-check: a job that runs `check affected` installs a
/// pinned Node of the major the site needs before that step, so the `site` step of the check
/// never fails for a missing Node on the runner. Answers the problem, or `Ok`.
fn node_before_check(file: &str, text: &str) -> Result<(), String> {
    let (_, doc) = load(file, text)?;
    let mut seen = 0;
    for (name, job) in jobs(&doc) {
        let all = steps(job);
        let Some(check) = all
            .iter()
            .position(|s| script_of(s).contains("check affected"))
        else {
            continue;
        };
        seen += 1;
        // The reader gives `node-version: 24` as an integer and `"24"` as a string: both are Node 24.
        let major = |s: &Yaml| match at(s, &["with", "node-version"]) {
            Some(Yaml::Int(n)) => Some(n.to_string()),
            Some(other) => other.str().map(str::to_string),
            None => None,
        };
        let ok = all[..check].iter().any(|s| {
            word(s, &["uses"]).is_some_and(|u| u.starts_with("actions/setup-node@"))
                && major(s).as_deref() == Some(SITE_NODE)
        });
        if !ok {
            return Err(format!(
                "{file}: job `{name}` runs `check affected` with no pinned setup-node of Node {SITE_NODE} before it"
            ));
        }
    }
    if seen == 0 {
        return Err(format!("{file}: no job runs `check affected`"));
    }
    Ok(())
}

/// AC-4: the card check on Linux, the card check on macOS and Windows and the land gate each
/// install Node before they run `check affected`.
#[test]
fn card_check_workflows_install_node() {
    for file in [
        ".github/workflows/candidate.yml",
        ".github/workflows/candidate-os.yml",
        ".github/workflows/land-gate-linux.yml",
    ] {
        node_before_check(file, &repo_text(file)).unwrap_or_else(|e| panic!("{e}"));
    }
}

/// AC-4 (mutants): a workflow without the step, with another major, or with the step after the
/// check is refused.
#[test]
fn card_check_workflows_without_the_node_step_are_refused() {
    let file = ".github/workflows/candidate.yml";
    let text = repo_text(file);
    let step = "      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0\n        with:\n          node-version: 24\n";
    assert!(
        text.contains(step),
        "the real step is as the mutants expect"
    );
    assert_eq!(node_before_check(file, &text), Ok(()), "the real file");
    let refused = |mutant: &str, case: &str| {
        let why = node_before_check(file, mutant).expect_err(case);
        assert!(
            why.contains("no pinned setup-node of Node 24 before it"),
            "{case}: refused for another reason: {why}"
        );
    };
    refused(&text.replace(step, ""), "no step");
    refused(
        &text.replace("node-version: 24", "node-version: 22"),
        "another major",
    );
    // The same step placed after the check step (the last step of the job) is too late.
    let marker = "      - name: Card check receipt\n";
    assert!(text.contains(marker), "the receipt step follows the check");
    let moved = text
        .replace(step, "")
        .replace(marker, &format!("{step}{marker}"));
    refused(&moved, "step after the check");
}
