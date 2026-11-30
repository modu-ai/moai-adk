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
use std::process::{Command, Output};

const CI: &str = ".github/workflows/ci.yml";
const CANDIDATE: &str = ".github/workflows/candidate.yml";
const CANDIDATE_TARGET: &str = ".github/workflows/candidate-target.yml";
const AUDIT_GATE: &str = ".github/workflows/audit-gate.yml";
const FULL_ONLY: &str = "${{ env.CI_SCOPE == 'full' }}";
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

fn job<'a>(doc: &'a Yaml, name: &str) -> &'a Yaml {
    at(doc, &["jobs", name]).unwrap_or_else(|| panic!("no job `{name}`"))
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

fn step_name(step: &Yaml) -> &str {
    word(step, &["name"]).unwrap_or("")
}

fn step<'a>(job: &'a Yaml, name: &str) -> &'a Yaml {
    steps(job)
        .iter()
        .find(|s| step_name(s) == name)
        .unwrap_or_else(|| panic!("no step `{name}`"))
}

fn script_of(step: &Yaml) -> &str {
    word(step, &["run"]).unwrap_or("")
}

/// Runs a step's script in `dir` as the runner does: `shell: bash` is
/// `bash --noprofile --norc -eo pipefail`, a step without `shell:` is `bash -e`. The environment
/// holds only what is given, `dir/bin` before the system programs, and a HOME inside `dir`.
fn run_step(dir: &Path, step: &Yaml, env: &[(&str, &str)]) -> Output {
    let script = script_of(step);
    assert!(
        !script.is_empty() && !script.contains("${{"),
        "the script cannot run as it is: {script}"
    );
    let flags: &[&str] = match word(step, &["shell"]) {
        Some("bash") => &["--noprofile", "--norc", "-eo", "pipefail"],
        None => &["-e"],
        other => panic!("unknown shell {other:?}"),
    };
    let file = dir.join("step.sh");
    fs::write(&file, script).unwrap();
    let home = dir.join("home");
    fs::create_dir_all(&home).unwrap();
    Command::new("/bin/bash")
        .args(flags)
        .arg(&file)
        .current_dir(dir)
        .clean_env()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", dir.join("bin").display()),
        )
        .env("HOME", home)
        .envs(env.iter().copied())
        .output()
        .expect("run the step script")
}

/// `dir/target/debug/moai`, the path a step calls, is the binary this test was built with.
fn built_moai_in(dir: &Path) {
    let target = dir.join("target/debug");
    fs::create_dir_all(&target).unwrap();
    common::write_executable(
        &target.join("moai"),
        &format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", common::MOAI_BIN),
    );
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

// --- scope: every run is a full run ----------------------------------------------------------

/// A job whose heavy steps hang on `env.CI_SCOPE == 'full'` must say so itself: with the variable
/// unset every such step is skipped and the job is green having run nothing.
fn assert_full_scope(name: &str) {
    let (_, doc) = workflow(CI);
    let job = job(&doc, name);
    assert_eq!(
        word(job, &["env", "CI_SCOPE"]),
        Some("full"),
        "{name}: the job does not set CI_SCOPE to full, so every full-scope step is skipped"
    );
    for step in steps(job) {
        let script = script_of(step);
        assert!(
            at(step, &["env", "CI_SCOPE"]).is_none()
                && !script.contains("CI_SCOPE=")
                && !script.contains("GITHUB_ENV"),
            "{name}: a step changes the scope: {step:?}"
        );
    }
    assert!(
        steps(job)
            .iter()
            .any(|s| word(s, &["if"]).is_some_and(|c| c == FULL_ONLY)),
        "{name}: no step hangs on the full scope"
    );
}

#[test]
fn scope_the_check_job_runs_the_full_scope() {
    assert_full_scope("check");
}

#[test]
fn scope_the_windows_build_job_runs_the_full_scope() {
    assert_full_scope("windows-build");
}

#[test]
fn scope_every_job_that_reads_the_full_scope_sets_it() {
    let (_, doc) = workflow(CI);
    let mut reading = Vec::new();
    for (name, job) in jobs(&doc) {
        if steps(job)
            .iter()
            .any(|s| word(s, &["if"]).is_some_and(|c| c.contains("env.CI_SCOPE")))
        {
            reading.push(name.as_str());
            assert_eq!(word(job, &["env", "CI_SCOPE"]), Some("full"), "{name}");
        }
    }
    assert_eq!(reading, ["check", "windows-build"]);
}

#[test]
fn scope_the_targets_job_asks_no_classifier() {
    let (_, doc) = workflow(CI);
    let targets = job(&doc, "targets");
    let decide = step(targets, "Decide check matrix");
    let script = script_of(decide);
    for gone in ["ci_scope", "git diff", "python", "linux="] {
        assert!(!script.contains(gone), "the decide script holds {gone:?}");
    }
    // `gh` as a word of its own: `through` ends in the same two letters.
    assert!(
        !script
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .any(|word| word == "gh"),
        "the decide script calls gh: {script}"
    );
    assert_eq!(
        script.matches("matrix=").count(),
        2,
        "one assignment and one output line: {script}"
    );
    // The token and the pull request read served the classifier only.
    assert_eq!(
        at(targets, &["permissions"]),
        Some(&Yaml::Map(vec![(
            "contents".into(),
            Yaml::Str("read".into())
        )]))
    );
    let env: Vec<&str> = at(decide, &["env"])
        .and_then(Yaml::map)
        .expect("the decide env")
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(env, ["HEAD_REF"]);
}

/// The only Python a script of these workflows may start is the install of the package the
/// remaining unittest step needs (AC-2).
#[test]
fn scope_the_four_workflows_run_python_only_to_install() {
    let mut installs = 0;
    for file in [CI, CANDIDATE, CANDIDATE_TARGET, AUDIT_GATE] {
        let (_, doc) = workflow(file);
        for (name, job) in jobs(&doc) {
            for step in steps(job) {
                assert_ne!(word(step, &["shell"]), Some("python"), "{file} {name}");
                for line in script_of(step).split('\n') {
                    let line = line.trim_start();
                    if line.starts_with('#') || !line.contains("python") {
                        continue;
                    }
                    assert!(
                        line.starts_with("python -m pip install "),
                        "{file} {name}: {line}"
                    );
                    installs += 1;
                }
            }
        }
    }
    assert_eq!(
        installs, 2,
        "ci.yml and candidate-target.yml install PyYAML"
    );
}

#[test]
fn scope_a_hidden_lone_cr_is_refused_by_this_loader() {
    let (text, _) = workflow(CI);
    let at = text.find("jobs:\n").expect("a jobs key") + "jobs:".len();
    let line = text[..at].matches('\n').count() + 1;
    let broken = format!("{}\r{}", &text[..at], &text[at..].replacen('\n', "x\n", 1));
    assert_eq!(
        load(CI, &broken).map(|_| ()),
        Err(not_allowed(CI, line, '\r'))
    );
    // `read` refuses the same break on its own. The text this loader gives back for a CRLF
    // checkout is what shows that it reads through `file_text`.
    assert_eq!(load(CI, &crlf(&text)).map(|(text, _)| text), Ok(text));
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

/// The real Verdict step, run as the runner runs it, with the built command.
#[test]
fn candidate_the_verdict_step_ends_with_the_verdict() {
    let (_, doc) = workflow(CANDIDATE);
    let verdict = step(job(&doc, "candidate"), "Verdict");
    assert_eq!(
        script_of(verdict),
        "./target/debug/moai gate-candidate-summary"
    );
    assert_eq!(
        word(verdict, &["env", "NEEDS"]),
        Some("${{ toJSON(needs) }}")
    );
    let mut broken = all_good();
    broken["linux-x86_64"]["result"] = json!("failure");
    for (needs, code, word) in [
        (all_good().to_string(), 0, "verdict: PASS"),
        (broken.to_string(), 1, "verdict: FAIL"),
        ("not json".to_string(), 1, "- NEEDS is not JSON"),
    ] {
        let dir = tempfile::TempDir::new().unwrap();
        built_moai_in(dir.path());
        let summary = dir.path().join("summary.md");
        let out = run_step(
            dir.path(),
            verdict,
            &[
                ("NEEDS", &needs),
                ("GITHUB_SHA", SHA),
                ("GITHUB_STEP_SUMMARY", summary.to_str().unwrap()),
            ],
        );
        assert_eq!(
            out.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let written = fs::read_to_string(summary).unwrap();
        assert!(written.contains(word), "{written}");
    }
}

/// A job that runs a verdict builds the command from the tree it checked out, with the toolchain,
/// cache and time limit of the audit gate job.
fn assert_builds_the_verdict(file: &str, name: &str, last: &str) {
    let (_, doc) = workflow(file);
    let verdict = job(&doc, name);
    let (_, audit) = workflow(AUDIT_GATE);
    let gate = job(&audit, "audit-gate");
    let all = steps(verdict);
    assert_eq!(
        all.iter().map(step_name).collect::<Vec<_>>(),
        [
            "",
            "Toolchain (rust-toolchain.toml)",
            "Dependency cache (restore only)",
            "Build the verdict command",
            last,
        ],
        "{file} {name}"
    );
    assert!(word(&all[0], &["uses"]).is_some_and(|u| u.starts_with("actions/checkout@")));
    assert!(at(&all[0], &["with", "ref"]).is_none());
    for shared in [
        "Toolchain (rust-toolchain.toml)",
        "Dependency cache (restore only)",
    ] {
        assert_eq!(step(verdict, shared), step(gate, shared), "{file} {name}");
    }
    assert_eq!(
        script_of(step(verdict, "Build the verdict command")),
        "cargo build --locked --bin moai"
    );
    assert_eq!(
        at(verdict, &["timeout-minutes"]),
        at(gate, &["timeout-minutes"])
    );
}

#[test]
fn candidate_the_verdict_job_builds_the_command_from_its_checkout() {
    assert_builds_the_verdict(CANDIDATE, "candidate", "Verdict");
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

/// The real verdict step, run as the runner runs it, with the built command and a fake gh.
#[test]
fn superseded_the_verdict_step_writes_a_state_only_for_a_read_run() {
    let (_, doc) = workflow(CI);
    let verdict_job = job(&doc, "ci-verdict");
    let verdict = step(verdict_job, "Superseded or failed");
    assert_eq!(script_of(verdict), "./target/debug/moai gate-ci-superseded");
    for (key, value) in [
        ("EVENT", "${{ github.event_name }}"),
        ("CHECK_RESULT", "${{ needs.check.result }}"),
        ("GH_TOKEN", "${{ github.token }}"),
    ] {
        assert_eq!(word(verdict, &["env", key]), Some(value));
    }
    assert_eq!(word(verdict, &["id"]), Some("verdict"));
    assert_eq!(
        word(verdict_job, &["outputs", "state"]),
        Some("${{ steps.verdict.outputs.state }}")
    );
    for (gh, code, state) in [
        (FakeGh::recorded(), 0, "state=superseded\n"),
        (FakeGh::new(), 2, ""),
    ] {
        let dir = tempfile::TempDir::new().unwrap();
        built_moai_in(dir.path());
        let output = dir.path().join("output.txt");
        let summary = dir.path().join("summary.md");
        let bin = gh.dir.path().join("gh");
        let out = run_step(
            dir.path(),
            verdict,
            &[
                ("EVENT", "push"),
                ("CHECK_RESULT", "cancelled"),
                ("GITHUB_REPOSITORY", "owner/repo"),
                ("GITHUB_RUN_ID", "111"),
                ("GITHUB_RUN_ATTEMPT", "2"),
                ("GITHUB_OUTPUT", output.to_str().unwrap()),
                ("GITHUB_STEP_SUMMARY", summary.to_str().unwrap()),
                ("MOAI_FORGE_GH_BIN", bin.to_str().unwrap()),
            ],
        );
        assert_eq!(
            out.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(fs::read_to_string(output).unwrap_or_default(), state);
    }
}

#[test]
fn superseded_the_verdict_job_builds_the_command_from_its_checkout() {
    assert_builds_the_verdict(CI, "ci-verdict", "Superseded or failed");
}

// --- smoke: the harness step of the check job ------------------------------------------------

const SMOKE: &str = "Smoke harness (install, update)";

/// What the workflow text lacks of the smoke step, one phrase per part; empty when whole.
fn smoke_problems(text: &str) -> Vec<&'static str> {
    let (_, doc) = load(CI, text).unwrap_or_else(|e| panic!("{e}"));
    let check = job(&doc, "check");
    let all = steps(check);
    let Some(own) = all.iter().position(|s| step_name(s) == SMOKE) else {
        let elsewhere = jobs(&doc)
            .iter()
            .any(|(_, j)| steps(j).iter().any(|s| step_name(s) == SMOKE));
        return vec![if elsewhere {
            "smoke step is not in the check job"
        } else {
            "smoke step missing"
        }];
    };
    let smoke = &all[own];
    let run = script_of(smoke);
    let mut found = Vec::new();
    // "After the check set" is read by order, not by one step's name: a check set step comes
    // before this one, and no later step is named so or names the check set script in any form.
    let named = |s: &Yaml| step_name(s).starts_with("Check set");
    let before = all[..own]
        .iter()
        .any(|s| named(s) || script_of(s).contains("bash tools/local_check.sh"));
    let after = all[own + 1..]
        .iter()
        .any(|s| named(s) || script_of(s).contains("tools/local_check.sh"));
    if !before || after {
        found.push("smoke step is not after the check set");
    }
    if word(smoke, &["if"]) != Some(FULL_ONLY) {
        found.push("smoke step lacks the full-scope condition");
    }
    let build = run.find("cargo build --offline --locked --bin moai\n");
    let harness = run.find("tools/smoke/run.sh");
    if build.is_none() || harness.is_none() || build > harness {
        found.push("smoke step lacks the build of moai before the harness");
    }
    if !run.contains("bin=\"${CARGO_TARGET_DIR:-target}/debug/moai\"\n") {
        found.push("smoke step lacks the debug binary path");
    }
    if !run.contains("tools/smoke/run.sh \"$area\" --bin \"$bin\"") {
        found.push("smoke step lacks --bin");
    }
    if !run.contains("for area in install update; do") {
        found.push("smoke step lacks the areas install and update");
    }
    if !["$GITHUB_STEP_SUMMARY", "tail -n 1", "$code"]
        .iter()
        .all(|part| run.contains(part))
    {
        found.push("smoke step lacks the summary line");
    }
    if !["|| code=$?", "failed=1", "exit \"$failed\""]
        .iter()
        .all(|part| run.contains(part))
    {
        found.push("smoke step lacks the failing exit");
    }
    // A step that may fail without failing the job keeps the exit above from reaching the PR.
    if smoke.get("continue-on-error").is_some() || check.get("continue-on-error").is_some() {
        found.push("smoke step continues on error");
    }
    found
}

/// The real workflow, and the byte range of its smoke step inside it.
fn smoke_text() -> (String, std::ops::Range<usize>) {
    let (text, _) = workflow(CI);
    let start = text
        .find(&format!("      - name: {SMOKE}\n"))
        .expect("the smoke step");
    let last = "          exit \"$failed\"\n";
    let end = start + text[start..].find(last).expect("the step's exit") + last.len();
    (text, start..end)
}

/// The workflow with the one `old` of the smoke step as `new`.
fn broken_smoke(old: &str, new: &str) -> String {
    let (text, at) = smoke_text();
    let step = &text[at.clone()];
    assert_eq!(step.matches(old).count(), 1, "{old:?}");
    format!(
        "{}{}{}",
        &text[..at.start],
        step.replace(old, new),
        &text[at.end..]
    )
}

#[test]
fn smoke_the_check_job_runs_the_harness_for_install_and_update() {
    assert_eq!(smoke_problems(&workflow(CI).0), Vec::<&str>::new());
}

#[test]
fn smoke_a_workflow_without_the_step_says_so_and_nothing_else() {
    let text = broken_smoke(SMOKE, "Another step");
    assert_eq!(smoke_problems(&text), ["smoke step missing"]);
}

#[test]
fn smoke_the_step_in_another_job_is_not_the_check_job_step() {
    let (text, at) = smoke_text();
    // `windows-build` is the last job of the file, so the step appended is one of its steps.
    let moved = format!("{}{}{}", &text[..at.start], &text[at.end..], &text[at]);
    assert_eq!(
        smoke_problems(&moved),
        ["smoke step is not in the check job"]
    );
}

#[test]
fn smoke_the_step_before_the_check_set_is_refused() {
    let (text, at) = smoke_text();
    let rest = format!("{}{}", &text[..at.start], &text[at.end..]);
    let set = "      - name: Check set\n";
    assert_eq!(rest.matches(set).count(), 1);
    let before = rest.replace(set, &format!("{}{set}", &text[at]));
    assert_eq!(
        smoke_problems(&before),
        ["smoke step is not after the check set"]
    );
}

#[test]
fn smoke_the_place_is_read_by_order_not_by_one_name() {
    let (text, at) = smoke_text();
    let renamed = text.replace("      - name: Check set\n", "      - name: Bridge\n");
    assert_ne!(renamed, text);
    assert_eq!(smoke_problems(&renamed), Vec::<&str>::new());
    for call in ["bash tools/local_check.sh", "./tools/local_check.sh"] {
        let late = format!(
            "{}      - name: Late bridge\n        run: |\n          {call}\n{}",
            &text[..at.end],
            &text[at.end..]
        );
        assert_eq!(
            smoke_problems(&late),
            ["smoke step is not after the check set"],
            "{call}"
        );
    }
    let none = renamed.replace("bash tools/local_check.sh || failed=1", "true || failed=1");
    assert_ne!(none, renamed);
    assert_eq!(
        smoke_problems(&none),
        ["smoke step is not after the check set"]
    );
}

#[test]
fn smoke_continue_on_error_is_refused() {
    let text = broken_smoke(
        "        run: |\n",
        "        continue-on-error: true\n        run: |\n",
    );
    assert_eq!(smoke_problems(&text), ["smoke step continues on error"]);
}

#[test]
fn smoke_each_missing_part_is_named() {
    for (old, new, problem) in [
        (
            "        if: ${{ env.CI_SCOPE == 'full' }}\n",
            "",
            "smoke step lacks the full-scope condition",
        ),
        (
            "          cargo build --offline --locked --bin moai\n",
            "",
            "smoke step lacks the build of moai before the harness",
        ),
        (
            "bin=\"${CARGO_TARGET_DIR:-target}/debug/moai\"",
            "bin=\"target/release/moai\"",
            "smoke step lacks the debug binary path",
        ),
        (" --bin \"$bin\"", "", "smoke step lacks --bin"),
        (
            "for area in install update; do",
            "for area in install; do",
            "smoke step lacks the areas install and update",
        ),
        (
            ">> \"$GITHUB_STEP_SUMMARY\"",
            ">> smoke.txt",
            "smoke step lacks the summary line",
        ),
        (" || code=$?", "", "smoke step lacks the failing exit"),
        ("failed=1", "failed=0", "smoke step lacks the failing exit"),
    ] {
        assert_eq!(
            smoke_problems(&broken_smoke(old, new)),
            [problem],
            "{old:?}"
        );
    }
    let (text, at) = smoke_text();
    let no_exit = format!(
        "{}{}",
        &text[..at.end - "          exit \"$failed\"\n".len()],
        &text[at.end..]
    );
    assert_eq!(
        smoke_problems(&no_exit),
        ["smoke step lacks the failing exit"]
    );
}

#[test]
fn smoke_the_build_after_the_harness_is_refused() {
    let build = "          cargo build --offline --locked --bin moai\n";
    let (text, at) = smoke_text();
    let moved = format!("{}{build}", text[at.clone()].replace(build, ""));
    let text = format!("{}{moved}{}", &text[..at.start], &text[at.end..]);
    assert_eq!(
        smoke_problems(&text),
        ["smoke step lacks the build of moai before the harness"]
    );
}

#[test]
fn smoke_the_step_comes_after_the_dependency_cache() {
    let (_, doc) = workflow(CI);
    let names: Vec<&str> = steps(job(&doc, "check")).iter().map(step_name).collect();
    let at = |name: &str| names.iter().position(|n| *n == name);
    let (cache, smoke) = (at("Dependency cache"), at(SMOKE));
    assert!(
        cache.is_some() && smoke.is_some() && cache < smoke,
        "{names:?}"
    );
}

/// Runs the smoke step of `text` with a fake `cargo` and a fake `tools/smoke/run.sh` in a
/// temporary folder; the areas of `failing` fail. Returns the exit, the calls and the summary.
fn run_smoke(text: &str, failing: &str) -> (Option<i32>, Vec<String>, Vec<String>) {
    let (_, doc) = load(CI, text).unwrap_or_else(|e| panic!("{e}"));
    let smoke = step(job(&doc, "check"), SMOKE);
    let dir = tempfile::TempDir::new().unwrap();
    let calls = dir.path().join("calls.txt");
    fs::create_dir_all(dir.path().join("bin")).unwrap();
    fs::create_dir_all(dir.path().join("tools/smoke")).unwrap();
    common::write_executable(
        &dir.path().join("bin/cargo"),
        "#!/bin/sh\necho \"cargo $*\" >> \"$CALLS\"\n",
    );
    common::write_executable(
        &dir.path().join("tools/smoke/run.sh"),
        "#!/bin/bash\necho \"$*\" >> \"$CALLS\"\ncase \" $FAIL_AREAS \" in\n  *\" $1 \"*) echo \"smoke: $1 fail steps=2 (fake)\"; exit 1 ;;\nesac\necho \"smoke: $1 pass steps=4 (fake)\"\n",
    );
    let summary = dir.path().join("summary.md");
    let out = run_step(
        dir.path(),
        smoke,
        &[
            ("CALLS", calls.to_str().unwrap()),
            ("FAIL_AREAS", failing),
            ("GITHUB_STEP_SUMMARY", summary.to_str().unwrap()),
        ],
    );
    let lines = |path: &Path| {
        fs::read_to_string(path)
            .unwrap_or_default()
            .split_terminator('\n')
            .map(str::to_string)
            .collect()
    };
    (out.status.code(), lines(&calls), lines(&summary))
}

/// Both areas run whatever the first one does, the exit is 1 when any area failed, and each has
/// one summary line.
fn assert_smoke_run(failing: &str, code: i32) {
    let (exit, calls, summary) = run_smoke(&workflow(CI).0, failing);
    assert_eq!(exit, Some(code), "{calls:?} {summary:?}");
    assert_eq!(
        calls,
        [
            "cargo build --offline --locked --bin moai",
            "install --bin target/debug/moai",
            "update --bin target/debug/moai",
        ]
    );
    let expected: Vec<String> = ["install", "update"]
        .iter()
        .map(|area| {
            let (code, word, count) = if failing.split(' ').any(|f| f == *area) {
                (1, "fail", 2)
            } else {
                (0, "pass", 4)
            };
            format!("- smoke {area}: exit {code} · `smoke: {area} {word} steps={count} (fake)`")
        })
        .collect();
    assert_eq!(summary, expected);
}

#[test]
fn smoke_both_areas_passing_exits_zero() {
    assert_smoke_run("", 0);
}

#[test]
fn smoke_a_failing_first_area_still_runs_the_second_and_exits_one() {
    assert_smoke_run("install", 1);
}

#[test]
fn smoke_a_failing_second_area_exits_one() {
    assert_smoke_run("update", 1);
}

#[test]
fn smoke_both_areas_failing_exits_one() {
    assert_smoke_run("install update", 1);
}

/// The reading cannot tell `|| failed=1` from `|| { failed=1; break; }`; the run can.
#[test]
fn smoke_a_break_after_a_failure_is_seen_by_the_run() {
    let text = broken_smoke(
        "[ \"$code\" -eq 0 ] || failed=1",
        "[ \"$code\" -eq 0 ] || { failed=1; break; }",
    );
    assert_eq!(smoke_problems(&text), Vec::<&str>::new());
    let (exit, calls, _) = run_smoke(&text, "install");
    assert_eq!(exit, Some(1));
    assert_eq!(
        calls,
        [
            "cargo build --offline --locked --bin moai",
            "install --bin target/debug/moai",
        ]
    );
}

// --- gate: the checker lists -----------------------------------------------------------------

const NEW_SOURCES: [&str; 4] = [
    "src/gate_ci_superseded.rs",
    "src/gate_candidate_summary.rs",
    "src/ops/gate_ci_superseded.rs",
    "src/ops/gate_candidate_summary.rs",
];

/// The lists as they were before this change: nothing may leave them.
const PROTECTED_BEFORE: [&str; 16] = [
    ".github/workflows/**",
    "tools/ci_scope.py",
    "tools/check_guard.py",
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
