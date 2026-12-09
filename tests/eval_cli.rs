//! `moai eval` (SPEC-20261209-eval-run-score, slice A): the registration shell. The `eval`
//! command exists with the `run` and `score` subcommands, the set values `audit` and `style`
//! are accepted words of both, `run` refuses without `--out` (D-4) and `score` without
//! `--findings`, and every refusal keeps the house contract — one `eval refused: …` line and
//! an `invalid_input` envelope named `eval` (01-C #1990), like the neighbour
//! `tests/improve_eval_cli.rs`. Every command runs against a temporary HOME; the fixture JSON
//! is written under that HOME, never into the repository's real `.moai/evals/` data.
//!
//! @cc:later the set reader, the prompt building and the scoring arrive in later slices of the
//! SPEC; their tests are added here as those slices land. A line the stub shell answers with
//! its refusal today is tightened by the slice that makes the behaviour real.

mod common;

use common::home::TempHome;
use serde_json::{json, Value};
use std::process::Output;

struct World {
    home: TempHome,
}

impl World {
    fn new() -> Self {
        Self {
            home: TempHome::new(),
        }
    }

    /// `moai eval …` with the arguments `more`.
    fn eval(&self, more: &[&str]) -> Output {
        let mut args = vec!["eval"];
        args.extend_from_slice(more);
        self.home.command(&args).output().unwrap()
    }

    /// A plain JSON fixture under this HOME: the findings list a later slice scores. The rows'
    /// shape is that slice's business; the shell test needs only a real file path.
    fn findings(&self, set: &str) -> String {
        let path = self
            .home
            .path()
            .join("work")
            .join(format!("findings-{set}.json"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[]\n").unwrap();
        path.to_str().unwrap().to_string()
    }

    /// The output folder `run` would write into: inside this HOME, not created yet.
    fn out(&self, set: &str) -> String {
        self.home
            .path()
            .join("work")
            .join(format!("out-{set}"))
            .to_str()
            .unwrap()
            .to_string()
    }
}

fn text(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// A command line clap accepted: the envelope names `eval` with protocol 1, the exit stays 0
/// (a later slice's answer) or 1 (the shell's refusal until that slice), and a refusal keeps
/// the house wording.
fn recognized(out: &Output) {
    assert!(
        matches!(out.status.code(), Some(0) | Some(1)),
        "{}",
        text(out)
    );
    let v: Value = serde_json::from_slice(&out.stdout).expect("a JSON envelope");
    assert_eq!(v["protocol_version"], json!(1), "{v}");
    assert_eq!(v["operation"], json!("eval"), "{v}");
    if v["ok"] == json!(false) {
        assert_eq!(v["error"]["kind"], json!("invalid_input"), "{v}");
        let message = v["error"]["message"].as_str().unwrap();
        assert!(message.starts_with("eval refused: "), "{v}");
    }
}

/// A refusal: exit 1, an `invalid_input` envelope named `eval`, the reason word inside, no
/// result printed, and the same one line on stderr.
fn refused(out: &Output, word: &str) {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v: Value = serde_json::from_slice(&out.stdout).expect("a JSON envelope");
    assert_eq!(v["operation"], json!("eval"), "{v}");
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(v["error"]["kind"], json!("invalid_input"), "{v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("eval refused: "), "{v}");
    assert!(message.contains(word), "the reason lacks {word}: {message}");
    assert!(v.get("result").is_none(), "{v}");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim(),
        message,
        "{}",
        text(out)
    );
}

/// `run` takes the output folder on `--out`: the line is accepted for both sets (D-4).
#[test]
fn run_with_the_out_folder_is_an_accepted_eval_line() {
    let w = World::new();
    for set in ["audit", "style"] {
        let out = w.out(set);
        recognized(&w.eval(&["run", set, "--out", &out]));
    }
}

/// `score` takes the findings file on `--findings`: the line is accepted for both sets.
#[test]
fn score_with_the_findings_file_is_an_accepted_eval_line() {
    let w = World::new();
    for set in ["audit", "style"] {
        let findings = w.findings(set);
        recognized(&w.eval(&["score", set, "--findings", &findings]));
    }
}

/// `run` without `--out` refuses, naming the flag, for both sets (D-4).
#[test]
fn run_without_out_refuses_and_names_the_flag() {
    let w = World::new();
    for set in ["audit", "style"] {
        refused(&w.eval(&["run", set]), "--out");
    }
}

/// `score` without `--findings` refuses, naming the flag, for both sets.
#[test]
fn score_without_findings_refuses_and_names_the_flag() {
    let w = World::new();
    for set in ["audit", "style"] {
        refused(&w.eval(&["score", set]), "--findings");
    }
}
