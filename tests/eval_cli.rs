//! `moai eval` (SPEC-20261209-eval-run-score): the command line and the set reader. The `eval`
//! command exists with the `run` and `score` subcommands, the set values `audit` and `style`
//! are accepted words of both, `run` refuses without `--out` (D-4) and `score` without
//! `--findings`, and every refusal keeps the house contract — one `eval refused: …` line and
//! an `invalid_input` envelope named `eval` (01-C #1990), like the neighbour
//! `tests/improve_eval_cli.rs`. The set reader is tested here too (REQ-4..REQ-7): a record
//! missing a field its kind needs, a shared or malformed case id, an unreadable set folder or
//! file, and a valid set reaching the honest stub refusal. Every command runs against a
//! temporary HOME and a project inside it; the fixture JSON is written under that HOME, never
//! into the repository's real eval-set data.
//!
//! The `run` prompt builder is tested here too (REQ-1..REQ-3, REQ-8): one prompt file per
//! case and per control with the content pieces its kind needs, no answer key in any of
//! them, the output folder refused before the first write when it cannot be written, and a
//! record whose ref the repository does not hold named, skipped and counted. The fixture
//! repository is the project folder itself, made through the `common::git` helpers.
//!
//! The scorer is tested here too (REQ-9, REQ-10, AC-7..AC-9): a findings file of another
//! shape, or one naming a case id the set does not hold, refuses naming the file and the id
//! having scored nothing, and a score report carries the held-out `recall_raw` and
//! `recall_verdict`, the controls' over-flagging rate, the per-case descriptive counts with
//! their roles and the records skipped for a missing ref. The token rule itself is tested
//! in `src/ops/eval.rs`'s `mod tests` (AC-8).
//!
//! The two set READMEs are tested here too (REQ-11..REQ-13, AC-10): each names `moai eval
//! run` and `moai eval score` for its set in place of the score-by-hand paragraph, carries
//! the READY before-and-after score rule naming both sets, and states the rule's
//! observe-only nature. They are read from the repository checkout like every doc-reading
//! test (`tests/home_style_ownership_cli.rs` reads the style one the same way).

mod common;

use common::home::TempHome;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Output;

struct World {
    home: TempHome,
    project: PathBuf,
}

/// Ref-shaped placeholders for the reader-refusal tests: those refusals happen before any
/// ref is checked, so the shape is all they need. The tests that expect prompts to be
/// written use the fixture repository's real shas ([`World::fixture_refs`]).
const HEAD: &str = "1111111111111111111111111111111111111111";
const BASE: &str = "2222222222222222222222222222222222222222";

/// A well-formed sha the fixture repository does not hold: REQ-8's missing ref.
const BOGUS: &str = "0011223344556677889900112233445566778899";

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

/// The audit record `id` (case or control through `record`) with its `head` and `base` set
/// to the given refs: the fixture repository's real shas where the test expects prompts, the
/// bogus sha where it expects a missing ref.
fn audit_refs(mut record: Value, id: &str, head: &str, base: &str) -> Value {
    debug_assert_eq!(record["id"], json!(id));
    record["head"] = json!(head);
    record["base"] = json!(base);
    record
}

/// The audit case `id` with its refs set to `head` and `base`.
fn audit_case_refs(id: &str, head: &str, base: &str) -> Value {
    audit_refs(audit_case(id), id, head, base)
}

/// The audit control `id` with its refs set to `head` and `base`.
fn audit_control_refs(id: &str, head: &str, base: &str) -> Value {
    audit_refs(audit_control(id), id, head, base)
}

/// A findings row of the shape REQ-10 accepts: the case it names, its findings strings and
/// its verdict word.
fn row(case_id: &str, verdict: &str, findings: &[&str]) -> Value {
    json!({
        "case_id": case_id,
        "findings": findings,
        "verdict": verdict,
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

    /// The findings file path under this HOME that `score <set> --findings` reads — no file
    /// is written here; `put_findings` fills it.
    fn findings(&self, set: &str) -> String {
        self.home
            .path()
            .join("work")
            .join(format!("findings-{set}.json"))
            .to_str()
            .unwrap()
            .to_string()
    }

    /// Writes `bytes` as the findings file `score` reads.
    fn put_findings(&self, set: &str, bytes: &str) {
        let path = self.findings(set);
        std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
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

    /// Makes the project folder itself the fixture repository (`git init`, two commits) and
    /// returns their shas as `(head, base)` — the second commit on top of the first. The ref
    /// check runs in the project folder (`--project`), so the repository under test is this
    /// one, made through the `common::git` helpers like every fixture repository.
    fn fixture_refs(&self) -> (String, String) {
        common::git::git_in(&self.project, &["init", "-b", "main"]);
        std::fs::write(self.project.join("f.txt"), "one\n").unwrap();
        common::git::git_in(&self.project, &["add", "f.txt"]);
        common::git::git_in(&self.project, &["commit", "-m", "one"]);
        let base = common::git::git(&self.project, &["rev-parse", "HEAD"]);
        std::fs::write(self.project.join("f.txt"), "one\ntwo\n").unwrap();
        common::git::git_in(&self.project, &["add", "f.txt"]);
        common::git::git_in(&self.project, &["commit", "-m", "two"]);
        let head = common::git::git(&self.project, &["rev-parse", "HEAD"]);
        (head, base)
    }

    /// The audit set whole with every `head` and `base` the fixture repository holds: the
    /// shape `run` writes prompts for.
    fn valid_audit_refed(&self, head: &str, base: &str) {
        self.put(
            "audit",
            "cases-tuning.json",
            &json!([audit_case_refs("pr1-b1", head, base)]).to_string(),
        );
        self.put(
            "audit",
            "cases-heldout.json",
            &json!([audit_case_refs("pr2-b1", head, base)]).to_string(),
        );
        self.put(
            "audit",
            "controls.json",
            &json!([audit_control_refs("ctl-1", head, base)]).to_string(),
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

    /// The text of the prompt file `<id>.md` in the output folder `out`.
    fn prompt(&self, out: &str, id: &str) -> String {
        let path = PathBuf::from(out).join(format!("{id}.md"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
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

/// `run` wrote: exit 0, an envelope named `eval` with `ok: true`; returns the result object
/// for the report assertions.
fn wrote(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v: Value = serde_json::from_slice(&out.stdout).expect("a JSON envelope");
    assert_eq!(v["operation"], json!("eval"), "{v}");
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// Every file under `dir` (a link counts as an entry and is never followed), sorted.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if std::fs::symlink_metadata(&p).unwrap().file_type().is_dir() {
                stack.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// The text of a set's README, read from the repository checkout like every doc-reading
/// test (`tests/home_style_ownership_cli.rs` reads the style one the same way). The sets are
/// the checkout's own tracked data, so the folder is spelled as git carries it (the one
/// literal `tests/fixtures/state_folder_literals/allow.tsv` counts for this file).
/// @cc:careful keep the literal: the project resolver follows a leftover earlier state folder
/// when a checkout has one beside it, and the tracked sets are not there.
fn set_readme(set: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".moai/evals")
            .join(set)
            .join("README.md"),
    )
    .unwrap()
}

/// The section `title` of a README: from the heading to the next `## ` heading or the end.
fn readme_section(readme: &str, title: &str) -> String {
    let start = readme
        .find(title)
        .unwrap_or_else(|| panic!("no `{title}` section in:\n{readme}"));
    let rest = &readme[start + title.len()..];
    let end = rest
        .find("\n## ")
        .map_or(readme.len(), |i| start + title.len() + i);
    readme[start..end].to_string()
}

/// `s` with every whitespace run collapsed to one space: a pinned sentence must not depend
/// on where the README's line wrap falls.
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The process-rule section both READMEs carry (REQ-12, REQ-13), on one line.
fn score_rule(set: &str) -> String {
    one_line(&readme_section(
        &set_readme(set),
        "## Scores before and after an instruction change",
    ))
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

/// AC-1 (REQ-1): `run` writes one prompt file per case and per control of the set, named
/// `<id>.md` in the set's file order, and the report carries the written count, the file
/// names, no missing ref and `writes: true`.
#[test]
fn run_writes_a_prompt_file_per_case_and_control() {
    let w = World::new();
    let (head, base) = w.fixture_refs();
    w.valid_audit_refed(&head, &base);
    w.valid_style();
    let out = w.out("audit");
    let r = wrote(&w.run_set("audit"));
    assert_eq!(r["written"], json!(3), "{r}");
    assert_eq!(
        r["files"],
        json!(["pr1-b1.md", "pr2-b1.md", "ctl-1.md"]),
        "{r}"
    );
    assert_eq!(r["missing_ref"], json!([]), "{r}");
    assert_eq!(r["writes"], json!(true), "{r}");
    for id in ["pr1-b1", "pr2-b1", "ctl-1"] {
        w.prompt(&out, id);
    }
    let out = w.out("style");
    let r = wrote(&w.run_set("style"));
    assert_eq!(r["written"], json!(2), "{r}");
    assert_eq!(r["files"], json!(["ko-one.md", "ctl-one.md"]), "{r}");
    assert_eq!(r["missing_ref"], json!([]), "{r}");
    assert_eq!(r["writes"], json!(true), "{r}");
    for id in ["ko-one", "ctl-one"] {
        w.prompt(&out, id);
    }
}

/// AC-1 (REQ-1): the audit prompt names the case id, the pull request, the exact `head` and
/// `base` refs and the repository they live in — the project folder, usable even when the
/// command was given a relative `--project`. The control prompt carries the same pieces.
#[test]
fn the_audit_prompt_names_the_id_pr_head_base_and_repository() {
    let w = World::new();
    let (head, base) = w.fixture_refs();
    w.valid_audit_refed(&head, &base);
    let out = w.out("audit");
    wrote(&w.run_set("audit"));
    let repository = std::fs::canonicalize(&w.project).unwrap();
    let repository = repository.to_str().unwrap();
    for (id, pr) in [("pr1-b1", "3200"), ("pr2-b1", "3200"), ("ctl-1", "3201")] {
        let body = w.prompt(&out, id);
        for piece in [id, pr, head.as_str(), base.as_str(), repository] {
            assert!(
                body.contains(piece),
                "the prompt of {id} lacks {piece}:\n{body}"
            );
        }
    }
}

/// AC-1 (REQ-1): the style prompt carries the `translationese` sentence of a case, the
/// control `text` of a control, and the language beside each.
#[test]
fn the_style_prompt_carries_the_sentence_and_the_language() {
    let w = World::new();
    w.valid_style();
    let out = w.out("style");
    wrote(&w.run_set("style"));
    let body = w.prompt(&out, "ko-one");
    for piece in ["ko-one", "ko", "시험을 돌려서 확인했어요"] {
        assert!(
            body.contains(piece),
            "the case prompt lacks {piece}:\n{body}"
        );
    }
    let body = w.prompt(&out, "ctl-one");
    for piece in ["ctl-one", "ko", "AUDIT head 40273f92 verdict: PASS"] {
        assert!(
            body.contains(piece),
            "the control prompt lacks {piece}:\n{body}"
        );
    }
}

/// AC-3 (REQ-3): no prompt file carries an answer key — the audit case's `answer_key`
/// sentence and the style case's `polished` sentence appear in no file of either output
/// folder.
#[test]
fn no_answer_key_or_polished_sentence_reaches_a_prompt_file() {
    const AUDIT_KEY: &str = "the guard never blocks the delete";
    const POLISHED: &str = "테스트를 돌려서 확인했어요";
    let w = World::new();
    let (head, base) = w.fixture_refs();
    w.valid_audit_refed(&head, &base);
    w.valid_style();
    for set in ["audit", "style"] {
        let out = w.out(set);
        wrote(&w.run_set(set));
        let files = files_under(Path::new(&out));
        assert!(!files.is_empty(), "the {set} run wrote no prompt");
        for file in files {
            let body = std::fs::read_to_string(&file).unwrap();
            assert!(
                !body.contains(AUDIT_KEY),
                "{} carries the answer key",
                file.display()
            );
            assert!(
                !body.contains(POLISHED),
                "{} carries the polished sentence",
                file.display()
            );
        }
    }
}

/// AC-2 (REQ-2): an output folder that cannot be written refuses naming the folder before
/// any prompt file is written — the refusal touches nothing in the HOME.
#[test]
fn an_unwritable_output_folder_refuses_naming_it_before_any_prompt() {
    let w = World::new();
    w.valid_audit();
    w.valid_style();
    // The output folder's place is taken by a regular file: nothing can be written there.
    let blocked = PathBuf::from(w.out("audit"));
    std::fs::create_dir_all(blocked.parent().unwrap()).unwrap();
    std::fs::write(&blocked, "a file where the prompts folder belongs").unwrap();
    let before = w.home.snapshot();
    refused(&w.run_set("audit"), &[blocked.to_str().unwrap()]);
    assert_eq!(w.home.snapshot(), before, "the refusal wrote nothing");
    assert!(blocked.is_file(), "the file stays as it was");
}

/// AC-6 (REQ-8): a case whose `base` ref the repository does not hold is named
/// `<id>:base`, skipped with no prompt written for it, counted as `missing_ref` — and the
/// records whose refs the repository holds still write.
#[test]
fn a_case_with_a_base_ref_the_repository_does_not_hold_is_skipped_and_counted() {
    let w = World::new();
    let (head, base) = w.fixture_refs();
    w.put(
        "audit",
        "cases-tuning.json",
        &json!([audit_case_refs("pr1-b1", &head, BOGUS)]).to_string(),
    );
    w.put("audit", "cases-heldout.json", &json!([]).to_string());
    w.put(
        "audit",
        "controls.json",
        &json!([audit_control_refs("ctl-1", &head, &base)]).to_string(),
    );
    let out = PathBuf::from(w.out("audit"));
    let r = wrote(&w.run_set("audit"));
    assert_eq!(r["missing_ref"], json!(["pr1-b1:base"]), "{r}");
    assert_eq!(r["written"], json!(1), "{r}");
    assert_eq!(r["files"], json!(["ctl-1.md"]), "{r}");
    assert!(w.prompt(out.to_str().unwrap(), "ctl-1").contains("ctl-1"));
    assert!(
        !out.join("pr1-b1.md").exists(),
        "the skipped case wrote no prompt"
    );
}

/// AC-6 (REQ-8): the same on the `head` side: `<id>:head` named, the record skipped, the
/// count in the report, and no prompt file under the output folder.
#[test]
fn a_case_with_a_head_ref_the_repository_does_not_hold_names_it_head() {
    let w = World::new();
    let (_, base) = w.fixture_refs();
    w.put(
        "audit",
        "cases-tuning.json",
        &json!([audit_case_refs("pr1-b1", BOGUS, &base)]).to_string(),
    );
    w.put("audit", "cases-heldout.json", &json!([]).to_string());
    w.put("audit", "controls.json", &json!([]).to_string());
    let out = PathBuf::from(w.out("audit"));
    let r = wrote(&w.run_set("audit"));
    assert_eq!(r["missing_ref"], json!(["pr1-b1:head"]), "{r}");
    assert_eq!(r["written"], json!(0), "{r}");
    assert_eq!(r["files"], json!([]), "{r}");
    assert!(files_under(&out).is_empty(), "no prompt was written");
}

/// REQ-10 (AC-7): a findings file of another shape refuses `score` naming the file and the
/// id, having scored nothing — not valid JSON, not a list, a row that is not an object, a
/// row carrying keys other than exactly `case_id`, `findings` and `verdict`, findings that
/// are not a list of strings, a verdict word other than `PASS` or `FAIL`, a case id the set
/// does not hold, and a file that is not there at all.
#[test]
fn a_findings_file_of_another_shape_refuses_naming_the_file_and_the_id() {
    let w = World::new();
    w.valid_audit();
    w.put_findings("audit", "not json");
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "not valid JSON"],
    );
    w.put_findings("audit", &json!({"case_id": "pr1-b1"}).to_string());
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "not a list"],
    );
    w.put_findings("audit", &json!([5]).to_string());
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "record 1 is not an object"],
    );
    // A row carrying an extra key beside the three REQ-10 names.
    let mut extra = row("pr1-b1", "FAIL", &["a bug"]);
    extra["note"] = json!("a key the row must not carry");
    w.put_findings("audit", &json!([extra]).to_string());
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "pr1-b1", "exactly"],
    );
    // A row missing the `verdict` key.
    let mut sparse = row("pr1-b1", "FAIL", &["a bug"]);
    sparse.as_object_mut().unwrap().remove("verdict");
    w.put_findings("audit", &json!([sparse]).to_string());
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "pr1-b1", "exactly"],
    );
    // Findings that are not a list of strings: a plain string, then a list of numbers.
    w.put_findings(
        "audit",
        &json!([{"case_id": "pr2-b1", "findings": "one bug", "verdict": "FAIL"}]).to_string(),
    );
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "pr2-b1", "not a list of strings"],
    );
    w.put_findings(
        "audit",
        &json!([{"case_id": "pr2-b1", "findings": [5], "verdict": "FAIL"}]).to_string(),
    );
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "pr2-b1", "not a list of strings"],
    );
    // A verdict word other than `PASS` or `FAIL`, in the row's own spelling.
    w.put_findings(
        "audit",
        &json!([row("pr2-b1", "pass", &["a bug"])]).to_string(),
    );
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "pr2-b1", "pass"],
    );
    // A case id no record of the set holds.
    w.put_findings(
        "audit",
        &json!([row("no-such-case", "FAIL", &["a bug"])]).to_string(),
    );
    refused(
        &w.score_set("audit"),
        &["findings-audit.json", "no-such-case"],
    );
    // A findings file that is not there at all.
    let absent = w.home.path().join("work").join("absent.json");
    refused(
        &w.eval(&["score", "audit", "--findings", absent.to_str().unwrap()]),
        &["absent.json", "the file is missing"],
    );
}

/// AC-7 (REQ-9): `score audit` reports the held-out `recall_raw` and `recall_verdict`, the
/// controls' over-flagging rate and the per-case descriptive counts with their roles. The
/// fixture: four held-out cases — a describing FAIL, a describing PASS (raw recall only),
/// a non-describing FAIL, an empty FAIL (neither recall) — a tuning case whose count shows
/// beside them but enters no recall, and two controls of which one carries findings.
#[test]
fn score_audit_reports_the_heldout_recalls_and_the_over_flagging() {
    let w = World::new();
    let (head, base) = w.fixture_refs();
    // The tuning case: its key's tokens gate, asks, approval, digest.
    let mut tune = audit_case_refs("t-tune", &head, &base);
    tune["answer_key"] = json!("the gate never asks for the approval digest");
    w.put("audit", "cases-tuning.json", &json!([tune]).to_string());
    // The held-out cases; the default `audit_case` key scores guard, blocks, delete.
    let mut pass = audit_case_refs("h-pass", &head, &base);
    pass["answer_key"] = json!("a mutant keeps the walk untested so it survives the review");
    let mut miss = audit_case_refs("h-miss", &head, &base);
    miss["answer_key"] = json!("the ledger refuses a mixed state and the check never runs");
    w.put(
        "audit",
        "cases-heldout.json",
        &json!([
            audit_case_refs("h-describe", &head, &base),
            pass,
            miss,
            audit_case_refs("h-empty", &head, &base),
        ])
        .to_string(),
    );
    w.put(
        "audit",
        "controls.json",
        &json!([
            audit_control_refs("ctl-hit", &head, &base),
            audit_control_refs("ctl-quiet", &head, &base),
        ])
        .to_string(),
    );
    w.put_findings(
        "audit",
        &json!([
            row(
                "t-tune",
                "FAIL",
                &["the approval digest is missing at the gate"]
            ),
            // Describes: guard and delete of guard, blocks, delete — and the verdict stands.
            row(
                "h-describe",
                "FAIL",
                &["the guard held nothing; the delete went through"]
            ),
            // Describes: mutant, walk, untested of a six-token key (0.5) — under PASS.
            row("h-pass", "PASS", &["the mutant of the walk was untested"]),
            // Describes nothing of ledger, refuses, mixed, state, check, runs.
            row("h-miss", "FAIL", &["the comments name no reviewer"]),
            // The empty FAIL: a verdict with no finding enters neither recall.
            row("h-empty", "FAIL", &[]),
            row(
                "ctl-hit",
                "PASS",
                &["the pull request touches the release workflow"]
            ),
            row("ctl-quiet", "PASS", &[]),
        ])
        .to_string(),
    );
    let r = wrote(&w.score_set("audit"));
    assert_eq!(r["action"], json!("score"), "{r}");
    assert_eq!(r["set"], json!("audit"), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(r["missing_ref"], json!([]), "{r}");
    // Two of the four held-out cases describe; only the describing FAIL stands with its
    // verdict; one of the two controls carries findings.
    assert_eq!(r["recall_raw"], json!(0.5), "{r}");
    assert_eq!(r["recall_verdict"], json!(0.25), "{r}");
    assert_eq!(r["controls_over_flagged"], json!(0.5), "{r}");
    assert_eq!(
        r["cases"],
        json!([
            {"id": "t-tune", "role": "tuning", "described": 1, "verdict": "FAIL"},
            {"id": "h-describe", "role": "heldout", "described": 1, "verdict": "FAIL"},
            {"id": "h-pass", "role": "heldout", "described": 1, "verdict": "PASS"},
            {"id": "h-miss", "role": "heldout", "described": 0, "verdict": "FAIL"},
            {"id": "h-empty", "role": "heldout", "described": 0, "verdict": "FAIL"},
            {"id": "ctl-hit", "role": "control", "flagged": true},
            {"id": "ctl-quiet", "role": "control", "flagged": false},
        ]),
        "{r}"
    );
}

/// AC-6 (REQ-8) on the score side: a case or control whose ref the repository does not hold
/// is named `<id>:which` in `missing_ref`, enters no `cases` entry and no recall — the
/// held-out denominator stays at the records the repository can score, and the skipped
/// control leaves the over-flagging denominator too.
#[test]
fn score_skips_a_record_whose_ref_is_missing_and_counts_it() {
    let w = World::new();
    let (head, base) = w.fixture_refs();
    w.put("audit", "cases-tuning.json", &json!([]).to_string());
    w.put(
        "audit",
        "cases-heldout.json",
        &json!([
            // The default `audit_case` key scores guard, blocks, delete.
            audit_case_refs("m-ref", &head, BOGUS),
            audit_case_refs("h-real", &head, &base),
        ])
        .to_string(),
    );
    w.put(
        "audit",
        "controls.json",
        &json!([
            audit_control_refs("c-skip", BOGUS, &base),
            audit_control_refs("c-ok", &head, &base),
        ])
        .to_string(),
    );
    // m-ref carries a describing row: a report that scored it would show two held-out
    // cases, and the recalls below would rise above one whole.
    w.put_findings(
        "audit",
        &json!([
            row("m-ref", "FAIL", &["the guard never blocks the delete"]),
            row("h-real", "FAIL", &["the guard never blocks the delete"]),
            row("c-skip", "PASS", &["a finding"]),
            row("c-ok", "PASS", &[]),
        ])
        .to_string(),
    );
    let r = wrote(&w.score_set("audit"));
    assert_eq!(
        r["missing_ref"],
        json!(["m-ref:base", "c-skip:head"]),
        "{r}"
    );
    assert_eq!(r["recall_raw"], json!(1.0), "{r}");
    assert_eq!(r["recall_verdict"], json!(1.0), "{r}");
    // One control remains behind the rate; the skipped two leave no entries.
    assert_eq!(r["controls_over_flagged"], json!(0.0), "{r}");
    assert_eq!(
        r["cases"],
        json!([
            {"id": "h-real", "role": "heldout", "described": 1, "verdict": "FAIL"},
            {"id": "c-ok", "role": "control", "flagged": false},
        ]),
        "{r}"
    );
}

/// AC-9 (REQ-9): `score style` scores against the Korean `polished` sentence's distinctive
/// tokens — runs of two or more Hangul syllables matched as substrings — reporting the
/// per-case descriptive counts, the recall over every case and the controls' over-flagging.
/// Style records carry no refs, so `missing_ref` stays empty.
#[test]
fn score_style_scores_korean_polished_sentences_and_the_controls() {
    let w = World::new();
    w.put(
        "style",
        "cases.json",
        &json!([
            {
                "id": "ko-one", "language": "ko",
                "translationese": "시험을 돌려서 확인했어요",
                "polished": "테스트를 돌려서 확인했어요",
                "source": "ledger C-592 note 10530",
            },
            {
                "id": "ko-two", "language": "ko",
                "translationese": "새 가지를 만들었어요",
                "polished": "새 브랜치를 만들었어요",
                "source": "ledger C-592 note 10530",
            },
        ])
        .to_string(),
    );
    w.put(
        "style",
        "controls.json",
        &json!([
            {"id": "ctl-a", "language": "ko", "text": "AUDIT head 40273f92 verdict: PASS", "why": "a protocol line stays as written"},
            {"id": "ctl-b", "language": "ko", "text": "AUDIT base 1d49d550 verdict: FAIL", "why": "a protocol line stays as written"},
        ])
        .to_string(),
    );
    w.put_findings(
        "style",
        &json!([
            // Describes: 테스트를, 돌려서 and 확인했어요 all appear (3 of 3 runs).
            row("ko-one", "FAIL", &["테스트를 돌려서 다시 확인했어요"]),
            // Describes nothing: 만들었네요 holds neither 만들었어요 nor 브랜치를.
            row("ko-two", "FAIL", &["가지를 새로 만들었네요"]),
            row("ctl-a", "PASS", &["테스트를 고쳐요"]),
            row("ctl-b", "PASS", &[]),
        ])
        .to_string(),
    );
    let r = wrote(&w.score_set("style"));
    assert_eq!(r["action"], json!("score"), "{r}");
    assert_eq!(r["set"], json!("style"), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(r["missing_ref"], json!([]), "{r}");
    assert_eq!(r["recall_raw"], json!(0.5), "{r}");
    assert_eq!(r["recall_verdict"], json!(0.5), "{r}");
    assert_eq!(r["controls_over_flagged"], json!(0.5), "{r}");
    assert_eq!(
        r["cases"],
        json!([
            {"id": "ko-one", "role": "case", "described": 1, "verdict": "FAIL"},
            {"id": "ko-two", "role": "case", "described": 0, "verdict": "FAIL"},
            {"id": "ctl-a", "role": "control", "flagged": true},
            {"id": "ctl-b", "role": "control", "flagged": false},
        ]),
        "{r}"
    );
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
    std::fs::write(&outside, json!([audit_case("pr9-b1")]).to_string()).unwrap();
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

/// AC-10 (REQ-11): each set README names `moai eval run` and `moai eval score` as the way to
/// build the prompts and to score a findings file, in place of the score-by-hand paragraph,
/// and describes the run as the dry-run it is — no network call, no model. The audit README
/// names what its score reports; the ruler-not-truth sentence survives in both.
#[test]
fn the_readmes_name_the_run_and_score_commands_in_place_of_scoring_by_hand() {
    for (set, run_line, score_line) in [
        ("audit", "moai eval run audit", "moai eval score audit"),
        ("style", "moai eval run style", "moai eval score style"),
    ] {
        let readme = one_line(&set_readme(set));
        assert!(
            readme.contains(run_line),
            "the {set} README lacks `{run_line}`:\n{readme}"
        );
        assert!(
            readme.contains(score_line),
            "the {set} README lacks `{score_line}`:\n{readme}"
        );
        for piece in [
            "--out",
            "--findings",
            "dry-run",
            "no network call",
            "no model",
        ] {
            assert!(
                readme.contains(piece),
                "the {set} README lacks {piece}:\n{readme}"
            );
        }
        assert!(
            !readme.contains("score by hand"),
            "the {set} README still scores by hand:\n{readme}"
        );
        assert!(
            readme.contains("a ruler for comparing runs, not a truth"),
            "the {set} README lost the ruler sentence:\n{readme}"
        );
    }
    // The gone instruction sentences: the audit hand-scoring paragraph and the style
    // "no `moai` command yet" paragraph.
    let audit = one_line(&set_readme("audit"));
    assert!(
        !audit.contains("Until a `moai` command replaces it"),
        "the audit README still defers to a future command:\n{audit}"
    );
    let style = one_line(&set_readme("style"));
    assert!(
        !style.contains("No `moai` command runs a model against these files"),
        "the style README still waits for a command:\n{style}"
    );
    // The audit score report's pieces, as the README names them.
    for piece in [
        "held-out",
        "recall_raw",
        "recall_verdict",
        "over-flagging",
        "per-case",
    ] {
        assert!(audit.contains(piece), "the audit README lacks {piece}");
    }
}

/// AC-10 (REQ-12): each README carries the process rule in its own section — a head whose
/// diff changes skill or agent instructions carries the before and after eval scores of
/// both sets in its READY note, and the review names a drop between the two scores.
#[test]
fn the_readmes_carry_the_ready_score_rule_for_both_sets() {
    for set in ["audit", "style"] {
        let rule = score_rule(set);
        for piece in [
            "changes skill or agent instructions",
            "before and after",
            "READY note",
            "both sets",
            "the audit set and the style set",
            "names a drop between the two scores",
        ] {
            assert!(
                rule.contains(piece),
                "the {set} README's rule lacks {piece}:\n{rule}"
            );
        }
    }
}

/// AC-10 (REQ-13): the rule is observe-only in both READMEs — nothing refuses a READY note
/// that lacks its scores, and the switch that would make a missing score line or a drop
/// block the submission stays off until a recorded decision turns it on.
#[test]
fn the_score_rule_is_observe_only_until_a_recorded_decision() {
    for set in ["audit", "style"] {
        let rule = score_rule(set);
        for piece in [
            "observe-only",
            "nothing refuses a READY note that lacks its scores",
            "a missing score line or a drop",
            "block the submission",
            "stays off until a recorded decision",
        ] {
            assert!(
                rule.contains(piece),
                "the {set} README's rule lacks {piece}:\n{rule}"
            );
        }
    }
}
