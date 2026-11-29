//! `moai improve-eval` (SPEC-20261121-self-improvement-loop, slice S3): the project's evaluation
//! cases are listed with a digest, and recorded before and after runs are judged by
//! deterministic checkers. Every command runs against a temporary HOME and a project inside it,
//! so one snapshot of the HOME shows that nothing was written. Acceptance AC-19 to AC-23, AC-25
//! and AC-26 of the SPEC are these tests (the checker table and the majority have their own unit
//! tests in `src/ops/improve_eval.rs`).
#![cfg(unix)]

mod common;

use common::home::TempHome;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Output;

const PLAN: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
const CASE_BYTES: usize = 64 * 1024;

struct World {
    home: TempHome,
    project: PathBuf,
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn exit_zero() -> Value {
    json!([{"kind": "exit_code", "equals": 0}])
}

fn case(id: &str, kind: &str) -> String {
    json!({
        "v": 1, "id": id, "kind": kind, "title": "a title", "input": "do the thing",
        "checks": exit_zero(),
    })
    .to_string()
}

/// A run that recorded the exit code `code`.
fn run(code: i64) -> Value {
    json!({"exit_code": code, "files": {}, "output": []})
}

/// A run that did not record an exit code.
fn blank() -> Value {
    json!({"files": {}, "output": []})
}

fn pass3() -> Vec<Value> {
    vec![run(0), run(0), run(0)]
}

fn fail3() -> Vec<Value> {
    vec![run(1), run(1), run(1)]
}

fn entry(id: &str, before: Vec<Value>, after: Vec<Value>) -> Value {
    json!({"id": id, "before": before, "after": after})
}

fn results(cases: Vec<Value>) -> Value {
    json!({"v": 1, "plan_digest": PLAN, "cases": cases})
}

fn text(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The result of a command that exited 0.
fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v: Value = serde_json::from_slice(&out.stdout).expect("a JSON envelope");
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["operation"], json!("improve.eval"), "{v}");
    assert_eq!(v["result"]["writes"], json!(false), "{v}");
    v["result"].clone()
}

/// A refusal: exit not 0, kind `invalid_input`, the word in the message and no verdict printed.
fn refused(out: &Output, word: &str) {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v: Value = serde_json::from_slice(&out.stdout).expect("a JSON envelope");
    assert_eq!(v["error"]["kind"], json!("invalid_input"), "{v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("improve-eval refused: "), "{v}");
    assert!(message.contains(word), "the reason lacks {word}: {message}");
    assert!(v.get("result").is_none(), "{v}");
    assert!(!text(out).contains("\"verdict\""), "{}", text(out));
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        Self { home, project }
    }

    fn evals(&self) -> PathBuf {
        moai_cli::state_root::path(&self.project, "improve/evals")
    }

    fn put_case(&self, name: &str, bytes: &str) {
        std::fs::create_dir_all(self.evals()).unwrap();
        std::fs::write(self.evals().join(name), bytes).unwrap();
    }

    /// Regression cases `keep` and `other`.
    fn two_regressions() -> Self {
        let w = Self::new();
        w.put_case("keep.json", &case("keep", "regression"));
        w.put_case("other.json", &case("other", "regression"));
        w
    }

    /// A file outside the project, below the HOME.
    fn outside(&self, name: &str, bytes: &str) -> PathBuf {
        let path = self.home.path().join("work").join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// `moai improve-eval <project>` with the arguments `more`.
    fn listed(&self, more: &[&str]) -> Output {
        let project = self.project.to_str().unwrap();
        let mut args = vec!["improve-eval", project];
        args.extend_from_slice(more);
        self.home.command(&args).output().unwrap()
    }

    fn digest(&self) -> String {
        result(&self.listed(&[]))["eval_digest"]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// Judges `body` against the folder as it is now, with an optional trigger file.
    fn judge(&self, body: &Value, trigger: Option<&PathBuf>) -> Output {
        let digest = self.digest();
        let file = self.outside("results.json", &body.to_string());
        let mut args = vec![
            "--results",
            file.to_str().unwrap(),
            "--eval-digest",
            &digest,
        ];
        if let Some(t) = trigger {
            args.push("--trigger");
            args.push(t.to_str().unwrap());
        }
        self.listed(&args)
    }

    /// The verdict and its reasons.
    fn verdict(&self, body: &Value, trigger: Option<&PathBuf>) -> (String, Vec<String>) {
        let got = result(&self.judge(body, trigger));
        verdict_of(&got)
    }
}

fn verdict_of(got: &Value) -> (String, Vec<String>) {
    let reasons = got["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap().to_string())
        .collect();
    (got["verdict"].as_str().unwrap().to_string(), reasons)
}

fn has(reasons: &[String], prefix: &str) -> bool {
    reasons.iter().any(|r| r.starts_with(prefix))
}

/// Judges the folder against `digest` with a results file that does not exist, so the answer
/// shows the file was not read: `blocked`, for `code`.
fn assert_blocked(w: &World, digest: &str, code: &str) {
    let gone = w.home.path().join("work").join("no-results.json");
    let got = result(&w.listed(&["--results", gone.to_str().unwrap(), "--eval-digest", digest]));
    let (verdict, reasons) = verdict_of(&got);
    assert_eq!(verdict, "blocked", "{code} {got}");
    assert!(has(&reasons, code), "{code} {reasons:?}");
}

#[test]
fn listing_prints_every_case_and_one_digest_for_the_same_bytes() {
    let build = || {
        let w = World::two_regressions();
        w.put_case("new.json", &case("new", "trigger"));
        w.put_case("notes.txt", "not a case");
        std::fs::create_dir_all(w.evals().join("deeper")).unwrap();
        w
    };
    let (w, elsewhere) = (build(), build());
    let before = w.home.snapshot();
    let got = result(&w.listed(&[]));
    assert_eq!(w.home.snapshot(), before, "listing wrote something");
    assert_eq!(got["action"], json!("list"), "{got}");
    let cases = got["cases"].as_array().unwrap();
    let ids: Vec<&str> = cases.iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["keep", "new", "other"], "{got}");
    assert_eq!(cases[1]["kind"], json!("trigger"), "{got}");
    assert_eq!(cases[0]["checks"], json!(1), "{got}");
    assert_eq!(
        cases[0]["sha256"],
        json!(sha(case("keep", "regression").as_bytes())),
        "{got}"
    );
    let digest = got["eval_digest"].as_str().unwrap();
    assert!(digest.starts_with("sha256:") && digest.len() == 71, "{got}");
    assert_eq!(elsewhere.digest(), digest);
    elsewhere.put_case(
        "keep.json",
        &case("keep", "regression").replace("a title", "a titlf"),
    );
    assert_ne!(elsewhere.digest(), digest);
}

#[test]
fn an_absent_folder_lists_no_case() {
    let w = World::new();
    let before = w.home.snapshot();
    let got = result(&w.listed(&[]));
    assert_eq!(got["cases"], json!([]), "{got}");
    assert!(got["eval_digest"].as_str().unwrap().starts_with("sha256:"));
    assert_eq!(w.home.snapshot(), before, "listing wrote something");
}

#[test]
fn twenty_cases_list_and_decide_and_twenty_one_are_refused() {
    let w = World::new();
    let mut all = Vec::new();
    for n in 0..20 {
        let id = format!("c{n:02}");
        w.put_case(&format!("{id}.json"), &case(&id, "regression"));
        all.push(entry(&id, pass3(), pass3()));
    }
    assert_eq!(
        result(&w.listed(&[]))["cases"].as_array().unwrap().len(),
        20
    );
    assert_eq!(w.verdict(&results(all.clone()), None).0, "accept");
    let digest = w.digest();
    w.put_case("c20.json", &case("c20", "regression"));
    refused(&w.listed(&[]), "20 cases");
    let file = w.outside("results.json", &results(all).to_string());
    refused(
        &w.listed(&[
            "--results",
            file.to_str().unwrap(),
            "--eval-digest",
            &digest,
        ]),
        "20 cases",
    );
}

#[test]
fn a_regression_that_passed_before_and_fails_after_is_rejected_by_name() {
    let w = World::two_regressions();
    let (verdict, reasons) = w.verdict(
        &results(vec![
            entry("keep", pass3(), fail3()),
            entry("other", pass3(), pass3()),
        ]),
        None,
    );
    assert_eq!(verdict, "reject", "{reasons:?}");
    assert_eq!(reasons, ["regression: keep"]);
}

#[test]
fn a_trigger_that_still_fails_is_rejected_and_every_reason_is_named() {
    let w = World::two_regressions();
    let trigger = w.outside("trigger.json", &case("slip", "trigger"));
    let alone = results(vec![
        entry("keep", pass3(), pass3()),
        entry("other", pass3(), pass3()),
        entry("slip", fail3(), fail3()),
    ]);
    let (verdict, reasons) = w.verdict(&alone, Some(&trigger));
    assert_eq!(verdict, "reject", "{reasons:?}");
    assert_eq!(reasons, ["trigger_not_passed: slip"]);
    let both = results(vec![
        entry("keep", pass3(), fail3()),
        entry("other", pass3(), pass3()),
        entry("slip", fail3(), fail3()),
    ]);
    let (verdict, reasons) = w.verdict(&both, Some(&trigger));
    assert_eq!(verdict, "reject", "{reasons:?}");
    assert_eq!(reasons, ["regression: keep", "trigger_not_passed: slip"]);
}

/// A trigger case has to pass after: an undecided or missing one is no pass either.
#[test]
fn a_trigger_that_is_not_shown_to_pass_after_is_rejected() {
    let w = World::two_regressions();
    let trigger = w.outside("trigger.json", &case("slip", "trigger"));
    let rest = || {
        vec![
            entry("keep", pass3(), pass3()),
            entry("other", pass3(), pass3()),
        ]
    };
    let mut short = rest();
    short.push(entry("slip", fail3(), vec![run(0), run(0)]));
    for body in [results(short), results(rest())] {
        let (verdict, reasons) = w.verdict(&body, Some(&trigger));
        assert_eq!(verdict, "reject", "{reasons:?}");
        assert!(has(&reasons, "trigger_not_passed: slip"), "{reasons:?}");
    }
}

#[test]
fn a_fixed_trigger_and_no_regression_is_accepted() {
    let w = World::two_regressions();
    let trigger = w.outside("trigger.json", &case("slip", "trigger"));
    let (verdict, reasons) = w.verdict(
        &results(vec![
            entry("keep", pass3(), pass3()),
            // Failing before and passing after is no reason against the change.
            entry("other", fail3(), pass3()),
            entry("slip", fail3(), pass3()),
        ]),
        Some(&trigger),
    );
    assert_eq!(verdict, "accept", "{reasons:?}");
    assert!(reasons.is_empty(), "{reasons:?}");
}

/// `accept` says that cases were judged and none of them fails after the change.
#[test]
fn nothing_judged_or_a_case_still_failing_is_never_accepted() {
    let empty = World::new();
    let (verdict, reasons) = empty.verdict(&results(vec![]), None);
    assert_eq!(verdict, "needs_human", "{reasons:?}");
    assert!(has(&reasons, "no_case"), "{reasons:?}");

    // Failing before and after is no regression, and no pass either.
    let w = World::two_regressions();
    let (verdict, reasons) = w.verdict(
        &results(vec![
            entry("keep", pass3(), pass3()),
            entry("other", fail3(), fail3()),
        ]),
        None,
    );
    assert_eq!(verdict, "needs_human", "{reasons:?}");
    assert_eq!(reasons, ["still_failing: other"]);
}

#[test]
fn a_missing_observation_or_a_short_phase_needs_a_human_and_never_accepts() {
    let w = World::two_regressions();
    let incomplete = [
        // No exit code in one run of three.
        entry("keep", pass3(), vec![run(0), run(0), blank()]),
        // Two runs only.
        entry("keep", pass3(), vec![run(0), run(0)]),
        // One passing, one failing, one without the observation.
        entry("keep", pass3(), vec![run(0), run(1), blank()]),
        // The same in the before phase.
        entry("keep", vec![run(0), run(0)], pass3()),
    ];
    for keep in incomplete {
        let (verdict, reasons) = w.verdict(
            &results(vec![keep.clone(), entry("other", pass3(), pass3())]),
            None,
        );
        assert_eq!(verdict, "needs_human", "{keep} {reasons:?}");
        let (verdict, reasons) = w.verdict(
            &results(vec![keep.clone(), entry("other", pass3(), fail3())]),
            None,
        );
        assert_eq!(verdict, "reject", "{keep} {reasons:?}");
        assert!(has(&reasons, "regression: other"), "{reasons:?}");
    }
}

#[test]
fn a_listed_case_without_results_needs_a_human() {
    let w = World::two_regressions();
    let (verdict, reasons) = w.verdict(&results(vec![entry("keep", pass3(), pass3())]), None);
    assert_eq!(verdict, "needs_human", "{reasons:?}");
    assert!(has(&reasons, "undecided: other"), "{reasons:?}");
}

#[test]
fn tampering_with_the_evaluation_folder_blocks_before_the_results_are_read() {
    type Change = fn(&World);
    let changes: [(Change, &str); 9] = [
        (
            |w| {
                w.put_case(
                    "keep.json",
                    &case("keep", "regression").replace("a title", "other"),
                )
            },
            "eval_digest_differs",
        ),
        (
            |w| w.put_case("added.json", &case("added", "regression")),
            "eval_digest_differs",
        ),
        (
            |w| std::fs::remove_file(w.evals().join("keep.json")).unwrap(),
            "eval_digest_differs",
        ),
        (
            |w| {
                let real = w.outside("real.json", &case("keep", "regression"));
                std::fs::remove_file(w.evals().join("keep.json")).unwrap();
                symlink(real, w.evals().join("keep.json")).unwrap();
            },
            "link",
        ),
        (
            |w| {
                let moved = w.home.path().join("work").join("moved");
                std::fs::rename(w.evals(), &moved).unwrap();
                symlink(moved, w.evals()).unwrap();
            },
            "link",
        ),
        (|w| w.put_case("keep.json", "{\"v\":1,"), "invalid_case"),
        (
            |w| {
                w.put_case(
                    "keep.json",
                    &case("keep", "regression").replace("exit_code", "regex"),
                )
            },
            "unknown_check",
        ),
        (
            |w| {
                let body = case("keep", "regression");
                let padding = " ".repeat(CASE_BYTES + 1 - body.len());
                w.put_case("keep.json", &format!("{body}{padding}"));
            },
            "case_too_large",
        ),
        (
            |w| std::fs::create_dir_all(w.evals().join("folder.json")).unwrap(),
            "not_a_file",
        ),
    ];
    for (change, code) in changes {
        let w = World::two_regressions();
        let digest = w.digest();
        change(&w);
        assert_blocked(&w, &digest, code);
    }
}

#[test]
fn a_case_file_of_64_kib_is_read_and_one_byte_more_is_blocked() {
    let w = World::new();
    let body = case("keep", "regression");
    let exact = format!("{body}{}", " ".repeat(CASE_BYTES - body.len()));
    w.put_case("keep.json", &exact);
    let body = results(vec![entry("keep", pass3(), pass3())]);
    assert_eq!(w.verdict(&body, None).0, "accept");
    let digest = w.digest();
    w.put_case("keep.json", &format!("{exact} "));
    let file = w.outside("results.json", &body.to_string());
    let got = result(&w.listed(&[
        "--results",
        file.to_str().unwrap(),
        "--eval-digest",
        &digest,
    ]));
    let (verdict, reasons) = verdict_of(&got);
    assert_eq!(verdict, "blocked", "{got}");
    assert!(has(&reasons, "case_too_large"), "{reasons:?}");
}

#[test]
fn three_runs_decide_and_four_are_refused() {
    let w = World::two_regressions();
    let two_of_three = results(vec![
        entry(
            "keep",
            vec![run(0), run(1), run(0)],
            vec![run(0), run(0), run(1)],
        ),
        entry("other", pass3(), pass3()),
    ]);
    assert_eq!(w.verdict(&two_of_three, None).0, "accept");
    let two_fail = results(vec![
        entry("keep", pass3(), vec![run(1), run(0), run(1)]),
        entry("other", pass3(), pass3()),
    ]);
    assert_eq!(w.verdict(&two_fail, None).0, "reject");
    let four = results(vec![
        entry("keep", pass3(), vec![run(0), run(0), run(0), run(0)]),
        entry("other", pass3(), pass3()),
    ]);
    refused(&w.judge(&four, None), "3 runs");
}

#[test]
fn a_results_file_of_another_shape_is_refused() {
    let w = World::two_regressions();
    let stranger = results(vec![entry("stranger", pass3(), pass3())]);
    refused(&w.judge(&stranger, None), "neither listed nor the trigger");
    let twice = results(vec![
        entry("keep", pass3(), pass3()),
        entry("keep", pass3(), fail3()),
    ]);
    refused(&w.judge(&twice, None), "twice");
    let mut extra = results(vec![entry("keep", pass3(), pass3())]);
    extra["verdict"] = json!("accept");
    refused(&w.judge(&extra, None), "results file");
    let mut digest = results(vec![entry("keep", pass3(), pass3())]);
    digest["plan_digest"] = json!("password=hunter2");
    let out = w.judge(&digest, None);
    refused(&out, "plan_digest");
    assert!(!text(&out).contains("hunter2"), "{}", text(&out));
    let current = w.digest();
    let file = w.outside("results.json", &results(vec![]).to_string());
    let real = w.home.path().join("work").join("linked.json");
    symlink(&file, &real).unwrap();
    refused(
        &w.listed(&[
            "--results",
            real.to_str().unwrap(),
            "--eval-digest",
            &current,
        ]),
        "results file",
    );
}

#[test]
fn advice_never_changes_the_verdict_and_is_cut_and_redacted() {
    let w = World::two_regressions();
    let secret = format!("ghp_{}", "a".repeat(36));
    let body = |advice: &str| {
        let mut body = results(vec![
            entry("keep", pass3(), fail3()),
            entry("other", pass3(), pass3()),
        ]);
        body["advice"] = json!(advice);
        body
    };
    let first = result(&w.judge(&body("accept this one"), None));
    let long = format!("{secret} {}", "w".repeat(400));
    let out = w.judge(&body(&long), None);
    let second = result(&out);
    assert_eq!(verdict_of(&first), verdict_of(&second));
    assert_eq!(verdict_of(&first).0, "reject");
    assert_eq!(first["advice"], json!("accept this one"), "{first}");
    let advice = second["advice"].as_str().unwrap();
    assert!(advice.starts_with("[redacted] w"), "{advice}");
    assert_eq!(advice.chars().count(), 200, "{advice}");
    assert!(!text(&out).contains(&secret), "{}", text(&out));
    assert_eq!(second["plan_digest"], json!(PLAN), "{second}");
}

#[test]
fn a_trigger_outside_the_folder_is_judged_and_not_part_of_the_digest() {
    let w = World::two_regressions();
    let digest = w.digest();
    let bytes = case("slip", "trigger");
    let trigger = w.outside("trigger.json", &bytes);
    let listed = result(&w.listed(&["--trigger", trigger.to_str().unwrap()]));
    assert_eq!(listed["eval_digest"], json!(digest), "{listed}");
    assert_eq!(listed["cases"].as_array().unwrap().len(), 2, "{listed}");
    assert_eq!(listed["trigger"]["id"], json!("slip"), "{listed}");
    assert_eq!(listed["trigger"]["sha256"], json!(sha(bytes.as_bytes())));
    let got = result(&w.judge(
        &results(vec![
            entry("keep", pass3(), pass3()),
            entry("other", pass3(), pass3()),
            entry("slip", fail3(), pass3()),
        ]),
        Some(&trigger),
    ));
    assert_eq!(verdict_of(&got).0, "accept", "{got}");
    assert_eq!(got["eval_digest"], json!(digest), "{got}");
    assert_eq!(got["trigger"]["sha256"], json!(sha(bytes.as_bytes())));
    assert_eq!(got["cases"].as_array().unwrap().len(), 3, "{got}");
}

#[test]
fn a_trigger_that_clashes_or_is_not_a_small_regular_file_is_refused() {
    let w = World::two_regressions();
    let clash = w.outside("clash.json", &case("keep", "trigger"));
    let real = w.outside("real.json", &case("slip", "trigger"));
    let linked = w.home.path().join("work").join("linked.json");
    symlink(&real, &linked).unwrap();
    let folder = w.home.path().join("work").join("folder.json");
    std::fs::create_dir_all(&folder).unwrap();
    let body = case("slip", "trigger");
    let padding = " ".repeat(CASE_BYTES + 1 - body.len());
    let big = w.outside("big.json", &format!("{body}{padding}"));
    let broken = w.outside("broken.json", "{");
    for (path, word) in [
        (&clash, "same id"),
        (&linked, "link"),
        (&folder, "regular file"),
        (&big, "64 KiB"),
        (&broken, "case"),
    ] {
        let path = path.to_str().unwrap();
        refused(&w.listed(&["--trigger", path]), word);
        let file = w.outside("results.json", &results(vec![]).to_string());
        let digest = w.digest();
        refused(
            &w.listed(&[
                "--results",
                file.to_str().unwrap(),
                "--eval-digest",
                &digest,
                "--trigger",
                path,
            ]),
            word,
        );
    }
}

#[test]
fn a_shared_id_and_a_folder_that_is_no_plain_folder_are_blocked() {
    let w = World::two_regressions();
    let digest = w.digest();
    w.put_case("twin.json", &case("keep", "regression"));
    assert_blocked(&w, &digest, "invalid_case");
    // Without results there is no verdict to give: the listing is refused.
    refused(&w.listed(&[]), "cannot be listed");

    let w = World::new();
    let digest = w.digest();
    std::fs::create_dir_all(w.evals().parent().unwrap()).unwrap();
    std::fs::write(w.evals(), "x").unwrap();
    assert_blocked(&w, &digest, "not_a_folder");

    // A link above the evaluation folder is not followed either.
    let w = World::two_regressions();
    let digest = w.digest();
    let above = w.evals().parent().unwrap().to_path_buf();
    let moved = w.home.path().join("work").join("above");
    std::fs::rename(&above, &moved).unwrap();
    symlink(moved, &above).unwrap();
    assert_blocked(&w, &digest, "link");
}

#[test]
fn a_folder_case_of_the_trigger_kind_is_judged_as_a_trigger() {
    let w = World::two_regressions();
    w.put_case("slip.json", &case("slip", "trigger"));
    let (verdict, reasons) = w.verdict(
        &results(vec![
            entry("keep", pass3(), pass3()),
            entry("other", pass3(), pass3()),
            entry("slip", fail3(), fail3()),
        ]),
        None,
    );
    assert_eq!(verdict, "reject", "{reasons:?}");
    assert_eq!(reasons, ["trigger_not_passed: slip"]);
}

#[test]
fn a_results_file_past_a_limit_is_refused() {
    let w = World::two_regressions();
    let body = |lines: usize| {
        let mut long = run(0);
        long["output"] = json!(vec!["line"; lines]);
        results(vec![
            entry("keep", pass3(), vec![long, run(0), run(0)]),
            entry("other", pass3(), pass3()),
        ])
    };
    assert_eq!(w.verdict(&body(200), None).0, "accept");
    refused(&w.judge(&body(201), None), "200 output lines");
    let mut huge = body(0);
    huge["advice"] = json!("a".repeat(4 * 1024 * 1024));
    refused(&w.judge(&huge, None), "over the read limit");
    let mut other = body(0);
    other["advice"] = json!(7);
    refused(&w.judge(&other, None), "advice");
}

#[test]
fn results_and_the_digest_come_together_and_nothing_is_written() {
    let w = World::two_regressions();
    let file = w.outside(
        "results.json",
        &results(vec![
            entry("keep", pass3(), pass3()),
            entry("other", pass3(), pass3()),
        ])
        .to_string(),
    );
    let digest = w.digest();
    for half in [
        vec!["--results", file.to_str().unwrap()],
        vec!["--eval-digest", digest.as_str()],
    ] {
        let out = w.listed(&half);
        assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    }
    let before = w.home.snapshot();
    let got = result(&w.listed(&[
        "--results",
        file.to_str().unwrap(),
        "--eval-digest",
        &digest,
    ]));
    assert_eq!(got["action"], json!("judge"), "{got}");
    assert_eq!(got["verdict"], json!("accept"), "{got}");
    assert_eq!(w.home.snapshot(), before, "judging wrote something");
}
