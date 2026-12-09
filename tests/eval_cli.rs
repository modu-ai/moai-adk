//! `moai eval` (SPEC-20261209-eval-run-score): the command line and the set reader. The `eval`
//! command exists with the `run` and `score` subcommands, the set values `audit` and `style`
//! are accepted words of both, `run` refuses without `--out` (D-4) and `score` without
//! `--findings`, and every refusal keeps the house contract — one `eval refused: …` line and
//! an `invalid_input` envelope named `eval` (01-C #1990), like the neighbour
//! `tests/improve_eval_cli.rs`. The set reader is tested here too (REQ-4..REQ-7): a record
//! missing a field its kind needs, a shared or malformed case id, an unreadable set folder or
//! file, and a valid set reaching the honest stub refusal. Every command runs against a
//! temporary HOME and a project inside it; the fixture JSON is written under that HOME, never
//! into the repository's real `.moai/evals/` data.
//!
//! @cc:later the prompt builder (run) and the findings reader and scorer (score) arrive in
//! later slices of the SPEC; their tests are added here as those slices land. The stub-wording
//! assertions of the valid-set test are tightened by the slice that makes the behaviour real.

mod common;

use common::home::TempHome;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Output;

struct World {
    home: TempHome,
    project: PathBuf,
}

/// Ref-shaped placeholders: this slice checks no ref (the missing-ref slice does); the fixture
/// rows only carry the fields.
const HEAD: &str = "1111111111111111111111111111111111111111";
const BASE: &str = "2222222222222222222222222222222222222222";

/// An audit case with every field its kind needs (REQ-4), plus the `bug` extra the real rows
/// carry: extra fields stay allowed (REQ-4 says carry, not carry only).
fn audit_case(id: &str) -> Value {
    json!({
        "id": id, "pr": 3200, "bug": "B1", "audit_comment": 6900000000i64,
        "head": HEAD, "base": BASE, "answer_key": "the guard never blocks the delete",
    })
}

/// An audit control: no `answer_key` (REQ-4), with the real row's own extras.
fn audit_control(id: &str) -> Value {
    json!({
        "id": id, "pr": 3201, "audit_comment": 6900000001i64,
        "head": HEAD, "base": BASE, "size_bucket": "small", "matched_case": "pr1-b1",
    })
}

/// A style case (REQ-4).
fn style_case(id: &str) -> Value {
    json!({
        "id": id, "language": "ko",
        "translationese": "시험을 돌려서 확인했어요",
        "polished": "테스트를 돌려서 확인했어요",
        "source": "ledger C-592 note 10530",
    })
}

/// A style control (REQ-4).
fn style_control(id: &str) -> Value {
    json!({
        "id": id, "language": "ko",
        "text": "AUDIT head 40273f92 verdict: PASS",
        "why": "a protocol line stays as written",
    })
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        Self { home, project }
    }

    /// `moai eval <project> …` with the arguments `more`.
    fn eval(&self, more: &[&str]) -> Output {
        let project = self.project.to_str().unwrap();
        let mut args = vec!["eval", project];
        args.extend_from_slice(more);
        self.home.command(&args).output().unwrap()
    }

    /// `run <set> --out <folder>`: the line this slice's `run` answers.
    fn run_set(&self, set: &str) -> Output {
        self.eval(&["run", set, "--out", &self.out(set)])
    }

    /// `score <set> --findings <file>`: the line this slice's `score` answers.
    fn score_set(&self, set: &str) -> Output {
        self.eval(&["score", set, "--findings", &self.findings(set)])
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

    /// Writes `bytes` as the set file `name` of `set` in the project's state folder, found
    /// through the product's own resolver so the test never spells the state folder.
    fn put(&self, set: &str, name: &str, bytes: &str) {
        let dir = moai_cli::state_root::path(&self.project, &format!("evals/{set}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(name), bytes).unwrap();
    }

    /// The audit set whole: tuning, held-out and controls, no id shared.
    fn valid_audit(&self) {
        self.put(
            "audit",
            "cases-tuning.json",
            &json!([audit_case("pr1-b1")]).to_string(),
        );
        self.put(
            "audit",
            "cases-heldout.json",
            &json!([audit_case("pr2-b1")]).to_string(),
        );
        self.put(
            "audit",
            "controls.json",
            &json!([audit_control("ctl-1")]).to_string(),
        );
    }

    /// The style set whole: cases and controls, no id shared.
    fn valid_style(&self) {
        self.put(
            "style",
            "cases.json",
            &json!([style_case("ko-one")]).to_string(),
        );
        self.put(
            "style",
            "controls.json",
            &json!([style_control("ctl-one")]).to_string(),
        );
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
/// (a later slice's answer) or 1 (the refusal until a slice answers), and a refusal keeps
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

/// A refusal: exit 1, an `invalid_input` envelope named `eval`, every word of `words` in the
/// reason, no result printed, and the same one line on stderr.
fn refused(out: &Output, words: &[&str]) {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v: Value = serde_json::from_slice(&out.stdout).expect("a JSON envelope");
    assert_eq!(v["operation"], json!("eval"), "{v}");
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(v["error"]["kind"], json!("invalid_input"), "{v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("eval refused: "), "{v}");
    for word in words {
        assert!(message.contains(word), "the reason lacks {word}: {message}");
    }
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
        refused(&w.eval(&["run", set]), &["--out"]);
    }
}

/// `score` without `--findings` refuses, naming the flag, for both sets.
#[test]
fn score_without_findings_refuses_and_names_the_flag() {
    let w = World::new();
    for set in ["audit", "style"] {
        refused(&w.eval(&["score", set]), &["--findings"]);
    }
}

/// REQ-5 (REQ-4): a record missing a field its kind needs refuses `run` and `score`, naming
/// the file, the record and the field (AC-4). One audit case and one style control, one kind
/// of each set.
#[test]
fn a_record_missing_a_field_refuses_naming_the_file_and_the_record() {
    // An audit case carrying every field its kind needs but `pr`.
    let w = World::new();
    w.valid_audit();
    let case = json!({
        "id": "pr1-b1", "audit_comment": 6900000000i64,
        "head": HEAD, "base": BASE, "answer_key": "the guard never blocks the delete",
    });
    w.put("audit", "cases-tuning.json", &json!([case]).to_string());
    refused(&w.run_set("audit"), &["cases-tuning.json", "pr1-b1", "pr"]);
    refused(
        &w.score_set("audit"),
        &["cases-tuning.json", "pr1-b1", "pr"],
    );

    // A style control carrying every field its kind needs but `why`.
    let w = World::new();
    w.valid_style();
    let control = json!({
        "id": "ctl-one", "language": "ko",
        "text": "AUDIT head 40273f92 verdict: PASS",
    });
    w.put("style", "controls.json", &json!([control]).to_string());
    refused(&w.run_set("style"), &["controls.json", "ctl-one", "why"]);
    refused(&w.score_set("style"), &["controls.json", "ctl-one", "why"]);
}

/// REQ-7 (REQ-6): a case id the two audit case files share refuses `run` and `score`, naming
/// both files and the shared id, before any prompt or score (AC-5).
#[test]
fn a_case_id_shared_across_the_two_case_files_refuses_naming_both_files() {
    let w = World::new();
    w.put(
        "audit",
        "cases-tuning.json",
        &json!([audit_case("pr1-b1"), audit_case("pr2-b1")]).to_string(),
    );
    w.put(
        "audit",
        "cases-heldout.json",
        &json!([audit_case("pr1-b1")]).to_string(),
    );
    w.put(
        "audit",
        "controls.json",
        &json!([audit_control("ctl-1")]).to_string(),
    );
    refused(
        &w.run_set("audit"),
        &["cases-tuning.json", "cases-heldout.json", "pr1-b1"],
    );
    refused(
        &w.score_set("audit"),
        &["cases-tuning.json", "cases-heldout.json", "pr1-b1"],
    );
}

/// REQ-7 (REQ-6): a repeated id inside one file refuses, naming the file and the id (AC-5).
#[test]
fn a_repeated_id_within_one_file_refuses_naming_the_file_and_the_id() {
    let w = World::new();
    w.put(
        "style",
        "cases.json",
        &json!([style_case("ko-one"), style_case("ko-one")]).to_string(),
    );
    w.put(
        "style",
        "controls.json",
        &json!([style_control("ctl-one")]).to_string(),
    );
    refused(&w.run_set("style"), &["cases.json", "ko-one"]);
}

/// REQ-6: an id names a prompt file, so each of these refuses naming the file and the id —
/// `/`, `\`, `:`, a lone `.` or `..`, and the empty id. The passing side is the valid-set
/// test, whose ids carry none of them.
#[test]
fn a_malformed_case_id_refuses_naming_the_file_and_the_id() {
    for id in ["..", ".", "a/b", "a\\b", "a:b", ""] {
        let w = World::new();
        w.valid_audit();
        let mut case = audit_case("pr1-b1");
        case["id"] = json!(id);
        w.put("audit", "cases-tuning.json", &json!([case]).to_string());
        if id.is_empty() {
            refused(&w.run_set("audit"), &["cases-tuning.json", "malformed"]);
        } else {
            refused(&w.run_set("audit"), &["cases-tuning.json", "malformed", id]);
        }
    }
}

/// The set folder a project does not hold refuses `run` and `score`, naming the folder.
#[test]
fn a_missing_set_folder_refuses_naming_the_folder() {
    let w = World::new();
    for set in ["audit", "style"] {
        refused(&w.run_set(set), &[&format!("evals/{set}")]);
        refused(&w.score_set(set), &[&format!("evals/{set}")]);
    }
}

/// A valid set of both shapes passes the reader and reaches the honest stub refusal: the
/// check that every other refusal here is the reader's answer and not the shell's.
#[test]
fn a_valid_set_reaches_the_stub_refusal() {
    let w = World::new();
    w.valid_audit();
    w.valid_style();
    refused(&w.run_set("audit"), &["not built yet", "prompt builder"]);
    refused(&w.run_set("style"), &["not built yet", "prompt builder"]);
    refused(&w.score_set("audit"), &["not built yet"]);
    refused(&w.score_set("style"), &["not built yet"]);
}

/// A set file that cannot be read for its shape refuses naming the file: not JSON, not a
/// list of records, a record that is not an object.
#[test]
fn a_set_file_of_another_shape_refuses_naming_it() {
    let w = World::new();
    w.valid_audit();
    w.put("audit", "cases-tuning.json", "not json");
    refused(
        &w.run_set("audit"),
        &["cases-tuning.json", "not valid JSON"],
    );
    w.put(
        "audit",
        "cases-tuning.json",
        &json!({"id": "pr1-b1"}).to_string(),
    );
    refused(&w.run_set("audit"), &["cases-tuning.json", "not a list"]);
    w.put(
        "audit",
        "cases-tuning.json",
        &json!([audit_case("pr1-b1"), 5]).to_string(),
    );
    refused(
        &w.run_set("audit"),
        &["cases-tuning.json", "record 2 is not an object"],
    );
}

/// A link in the set's place is refused for being a link, never followed — the set file and
/// the set folder both (the reader reads with the neighbour's no-follow open and walk).
#[cfg(unix)]
#[test]
fn a_link_in_the_set_is_refused_not_followed() {
    use std::os::unix::fs::symlink;
    let w = World::new();
    w.valid_audit();
    let dir = moai_cli::state_root::path(&w.project, "evals/audit");
    // The set file itself is a link to a good file outside the state folder.
    let outside = w.project.join("elsewhere").join("cases-tuning.json");
    std::fs::create_dir_all(outside.parent().unwrap()).unwrap();
    std::fs::write(&outside, &json!([audit_case("pr9-b1")]).to_string()).unwrap();
    std::fs::remove_file(dir.join("cases-tuning.json")).unwrap();
    symlink(&outside, dir.join("cases-tuning.json")).unwrap();
    refused(&w.run_set("audit"), &["cases-tuning.json", "a link"]);
    // The set folder itself is a link; the walk refuses at the folder, before any file.
    std::fs::remove_dir_all(&dir).unwrap();
    let outside_dir = w.project.join("elsewhere").join("audit");
    std::fs::create_dir_all(&outside_dir).unwrap();
    symlink(&outside_dir, &dir).unwrap();
    refused(&w.run_set("audit"), &["evals/audit", "a link"]);
}
