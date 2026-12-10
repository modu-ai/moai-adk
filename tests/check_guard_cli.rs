//! Offline tests for the `moai check-guard` port (C-922, SPEC-20261210-rust-check-guard).
//!
//! The guard decides whether a pull request touches a protected check path and whether it
//! declared `audit-tier: 2`. Everything runs in temporary directories with fixture lists;
//! no network, no `gh` — the label step goes through the runner seam, which these tests
//! replace with a recorder. Each test keeps the name of the Python method it ports
//! (tests/check_guard_test.py, deleted by this SPEC); the verdict contract is REQ-1 to
//! REQ-7 of the SPEC.

use moai_cli::check_guard::{self, Options, Verdict};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use tempfile::TempDir;

/// The recorded `gh` calls of one run, shared with the runner closure.
struct Calls(std::cell::RefCell<Vec<Vec<String>>>);

impl Calls {
    fn new() -> Self {
        Calls(std::cell::RefCell::new(Vec::new()))
    }

    fn recorded(&self) -> Vec<Vec<String>> {
        self.0.borrow().clone()
    }
}

struct LabelOpts {
    pr: &'static str,
    repo: &'static str,
    label: &'static str,
}

const LABEL: LabelOpts = LabelOpts {
    pr: "9",
    repo: "example/repo",
    label: "self-modifying check",
};

const LIST_JSON: &str = r#"{
  "schema_version": 1,
  "protected": [
    ".github/workflows/**",
    "tools/ci_scope.py",
    "tools/check_guard.py",
    "tools/protected_checks.json",
    "src/gate*.rs",
    "src/audit_gate.rs",
    "REVIEW.md",
    "agents/audit.md"
  ]
}"#;

struct Case {
    tmp: TempDir,
    list_text: String,
}

impl Case {
    fn new() -> Self {
        Case {
            tmp: TempDir::new().unwrap(),
            list_text: format!("{LIST_JSON}\n"),
        }
    }

    fn with_list_text(list_text: &str) -> Self {
        Case {
            tmp: TempDir::new().unwrap(),
            list_text: list_text.to_string(),
        }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.tmp.path().join(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn opts(&self, files: &str, body: &str, label: Option<&LabelOpts>) -> Options {
        Options {
            list: self.write("list.json", &self.list_text),
            files: self.write("files.txt", files),
            body: self.write("body.md", body),
            summary: Some(self.tmp.path().join("summary.md")),
            pr: label.map(|l| l.pr.to_string()),
            repo: label.map(|l| l.repo.to_string()),
            label: label.map(|l| l.label.to_string()),
        }
    }

    /// One run with a recording runner: returns (exit, parsed verdict, summary text),
    /// the Python `run_guard` helper's triple.
    fn run_guard(
        &self,
        files: &str,
        body: &str,
        label: Option<&LabelOpts>,
        calls: Option<&Calls>,
        gh_answer: Option<(i32, &str)>,
    ) -> (i32, Option<Verdict>, String) {
        let opts = self.opts(files, body, label);
        let answer = gh_answer.map(|(code, text)| (code, text.to_string()));
        let runner = |args: &[String]| -> (i32, String) {
            if let Some(calls) = calls {
                calls.0.borrow_mut().push(args.to_vec());
            }
            answer.clone().unwrap_or((0, String::new()))
        };
        let outcome = check_guard::run(&opts, &runner);
        if let Some((path, text)) = &outcome.summary {
            fs::write(path, text).unwrap();
        }
        let summary = fs::read_to_string(self.tmp.path().join("summary.md")).unwrap_or_default();
        let verdict = outcome
            .stdout
            .as_deref()
            .map(|s| serde_json::from_str::<Verdict>(s).expect("the verdict line is JSON"));
        (outcome.exit, verdict, summary)
    }
}

fn label_calls_recorded(calls: &Calls) -> Vec<Vec<String>> {
    calls.recorded()
}

// ---- AC-1: protected paths + a declared tier 2 passes ---------------------------------------

/// ports check_guard_test.py::test_protected_paths_with_declared_tier_2_pass_and_label_is_attempted
#[test]
fn protected_paths_with_declared_tier_2_pass_and_label_is_attempted() {
    let case = Case::new();
    let calls = Calls::new();
    let (code, verdict, summary) = case.run_guard(
        "tools/ci_scope.py\nREVIEW.md\n",
        "audit-tier: 2 gate and review instructions\n\nbody\n",
        Some(&LABEL),
        Some(&calls),
        None,
    );
    assert_eq!(code, 0);
    let verdict = verdict.unwrap();
    assert!(verdict.protected);
    assert_eq!(verdict.declared_tier, Some(2));
    assert_eq!(verdict.verdict, "pass");
    assert!(verdict
        .protected_paths
        .contains(&"tools/ci_scope.py".to_string()));
    assert!(verdict.protected_paths.contains(&"REVIEW.md".to_string()));
    assert_eq!(verdict.label, "attempted");
    let calls = label_calls_recorded(&calls);
    assert_eq!(calls.len(), 2, "label create then PR add: {calls:?}");
    assert!(summary.contains("self-modifying check"), "{summary}");
    assert!(summary.contains("tools/ci_scope.py"), "{summary}");
}

/// ports check_guard_test.py::test_protected_list_edit_with_tier_2_still_passes
#[test]
fn protected_list_edit_with_tier_2_still_passes() {
    let case = Case::new();
    let (code, verdict, _) = case.run_guard(
        "tools/protected_checks.json\nsrc/gate_collect.rs\n",
        "audit-tier: 2\n",
        None,
        None,
        None,
    );
    assert_eq!(code, 0);
    assert!(verdict.unwrap().protected);
}

// ---- AC-2: protected paths without an exact tier 2 declaration fail -------------------------

/// ports check_guard_test.py::test_protected_paths_without_declaration_fail_with_declare_reason
#[test]
fn protected_paths_without_declaration_fail_with_declare_reason() {
    let case = Case::new();
    let (code, verdict, summary) = case.run_guard(
        "REVIEW.md\n",
        "a body that never declares\n",
        Some(&LABEL),
        None,
        None,
    );
    assert_eq!(code, 1);
    let verdict = verdict.unwrap();
    assert_eq!(verdict.declared_tier, None);
    assert_eq!(verdict.verdict, "fail");
    assert!(summary.contains("declare audit-tier: 2"), "{summary}");
}

/// ports check_guard_test.py::test_protected_paths_with_declared_zero_and_one_fail
#[test]
fn protected_paths_with_declared_zero_and_one_fail() {
    for tier in ["0", "1"] {
        let case = Case::new();
        let (code, verdict, summary) = case.run_guard(
            "agents/audit.md\n",
            &format!("audit-tier: {tier}\n"),
            None,
            None,
            None,
        );
        assert_eq!(code, 1, "tier {tier}");
        let verdict = verdict.unwrap();
        assert_eq!(
            verdict.declared_tier,
            Some(tier.parse::<u8>().unwrap()),
            "{tier}"
        );
        assert!(
            summary.contains("declare audit-tier: 2"),
            "tier {tier}: {summary}"
        );
    }
}

/// ports check_guard_test.py::test_malformed_declaration_counts_as_absent
#[test]
fn malformed_declaration_counts_as_absent() {
    for body in ["audit-tier: 3\n", "audit-tier:0\n", "see audit-tier: 0\n"] {
        let case = Case::new();
        let (code, verdict, _) = case.run_guard("REVIEW.md\n", body, None, None, None);
        assert_eq!(code, 1, "{body}");
        assert_eq!(verdict.unwrap().declared_tier, None, "{body}");
    }
}

/// ports check_guard_test.py::test_declaration_is_read_from_the_first_ten_lines_only
#[test]
fn declaration_is_read_from_the_first_ten_lines_only() {
    let case = Case::new();
    let late = format!("{}\naudit-tier: 2\n", "\n".repeat(10));
    let (code, _, _) = case.run_guard("REVIEW.md\n", &late, None, None, None);
    assert_eq!(code, 1);
}

// ---- AC-3: glob, prefix and exact entry shapes ----------------------------------------------

/// ports check_guard_test.py::test_glob_entry_matches_gate_modules
#[test]
fn glob_entry_matches_gate_modules() {
    for path in ["src/gate.rs", "src/gate_collect.rs"] {
        let case = Case::new();
        let (code, verdict, _) =
            case.run_guard(&format!("{path}\n"), "audit-tier: 2\n", None, None, None);
        assert_eq!(code, 0, "{path}");
        assert!(
            verdict.unwrap().protected_paths.contains(&path.to_string()),
            "{path}"
        );
    }
    let case = Case::new();
    let (code, verdict, _) =
        case.run_guard("src/audit_gate.rs\n", "audit-tier: 2\n", None, None, None);
    assert_eq!(code, 0);
    assert!(verdict
        .unwrap()
        .protected_paths
        .contains(&"src/audit_gate.rs".to_string()));
}

/// ports check_guard_test.py::test_workflow_prefix_locks_only_its_folder
#[test]
fn workflow_prefix_locks_only_its_folder() {
    let case = Case::new();
    let (code, verdict, _) = case.run_guard(
        ".github/workflows/ci.yml\n",
        "audit-tier: 2\n",
        None,
        None,
        None,
    );
    assert_eq!(code, 0);
    assert!(verdict.unwrap().protected);
    let case = Case::new();
    let (code, verdict, _) = case.run_guard(
        ".github/moai/labels.yml\n",
        "audit-tier: 0\n",
        None,
        None,
        None,
    );
    assert_eq!(code, 0);
    assert!(!verdict.unwrap().protected);
}

/// ports check_guard_test.py::test_exact_entries_do_not_match_subpaths
#[test]
fn exact_entries_do_not_match_subpaths() {
    let case = Case::new();
    let (code, verdict, _) =
        case.run_guard("notes/REVIEW.md\n", "audit-tier: 0\n", None, None, None);
    assert_eq!(code, 0);
    assert!(!verdict.unwrap().protected);
}

// ---- editing the protected list or REVIEW.md is itself flagged ------------------------------

/// ports check_guard_test.py::test_pr_editing_the_list_itself_is_flagged
#[test]
fn pr_editing_the_list_itself_is_flagged() {
    let case = Case::new();
    let (code, verdict, _) = case.run_guard(
        "tools/protected_checks.json\n",
        "audit-tier: 0\n",
        None,
        None,
        None,
    );
    assert_eq!(code, 1);
    assert!(verdict.unwrap().protected);
}

/// ports check_guard_test.py::test_pr_weakening_review_md_still_hits_the_base_list
#[test]
fn pr_weakening_review_md_still_hits_the_base_list() {
    let case = Case::new();
    let (code, verdict, _) = case.run_guard("REVIEW.md\n", "audit-tier: 0\n", None, None, None);
    assert_eq!(code, 1);
    assert!(verdict.unwrap().protected);
}

/// ports check_guard_test.py::test_pr_list_copy_never_reaches_the_guard
#[test]
fn pr_list_copy_never_reaches_the_guard() {
    let case = Case::with_list_text(LIST_JSON);
    let weaker = r#"{"schema_version": 1, "protected": ["docs/**"]}"#;
    case.write("weaker.json", weaker);
    let (code, _, _) = case.run_guard("REVIEW.md\n", "audit-tier: 0\n", None, None, None);
    assert_eq!(code, 1, "the guard never reads the PR's list copy");
}

// ---- rename old and new names and deletions are caught ---------------------------------------

/// ports check_guard_test.py::test_rename_into_a_protected_path_is_flagged_by_the_new_name
#[test]
fn rename_into_a_protected_path_is_flagged_by_the_new_name() {
    let case = Case::new();
    let (code, _, _) = case.run_guard("src/gate.rs\n", "audit-tier: 0\n", None, None, None);
    assert_eq!(code, 1);
}

/// ports check_guard_test.py::test_rename_out_of_a_protected_path_is_flagged_by_the_old_name
#[test]
fn rename_out_of_a_protected_path_is_flagged_by_the_old_name() {
    let case = Case::new();
    let (code, _, _) = case.run_guard("src/audit_gate.rs\n", "audit-tier: 0\n", None, None, None);
    assert_eq!(code, 1);
}

/// ports check_guard_test.py::test_deleting_a_protected_path_is_flagged
#[test]
fn deleting_a_protected_path_is_flagged() {
    let case = Case::new();
    let (code, verdict, _) =
        case.run_guard("tools/ci_scope.py\n", "audit-tier: 2\n", None, None, None);
    assert_eq!(code, 0);
    assert!(verdict.unwrap().protected);
}

// ---- no protected path means a pass -----------------------------------------------------------

/// ports check_guard_test.py::test_docs_only_changes_pass_at_any_tier
#[test]
fn docs_only_changes_pass_at_any_tier() {
    for body in ["audit-tier: 0\n", "no declaration at all\n"] {
        let case = Case::new();
        let (code, verdict, summary) = case.run_guard("notes/guide.md\n", body, None, None, None);
        assert_eq!(code, 0, "{body}");
        assert!(!verdict.unwrap().protected, "{body}");
        assert!(summary.contains("no protected path"), "{body}: {summary}");
    }
}

// ---- fail safe and the label seam --------------------------------------------------------------

/// ports check_guard_test.py::test_broken_list_json_fails_safe
#[test]
fn broken_list_json_fails_safe() {
    let case = Case::with_list_text("{ not json");
    let (code, verdict, summary) =
        case.run_guard("notes/guide.md\n", "audit-tier: 0\n", None, None, None);
    assert_eq!(code, 1);
    assert!(verdict.is_none());
    assert!(summary.contains("protected list"), "{summary}");
}

/// ports check_guard_test.py::test_missing_list_file_fails_safe
#[test]
fn missing_list_file_fails_safe() {
    let case = Case::new();
    let opts = Options {
        list: case.tmp.path().join("absent.json"),
        files: case.write("files.txt", "notes/guide.md\n"),
        body: case.write("body.md", "audit-tier: 0\n"),
        summary: Some(case.tmp.path().join("summary.md")),
        pr: None,
        repo: None,
        label: None,
    };
    let outcome = check_guard::run(&opts, &|_| (0, String::new()));
    assert_eq!(outcome.exit, 1);
    assert!(outcome.stdout.is_none(), "nothing on stdout");
}

/// ports check_guard_test.py::test_empty_or_unreadable_file_list_fails_safe
#[test]
fn empty_or_unreadable_file_list_fails_safe() {
    for files in ["", "\n\n"] {
        let case = Case::new();
        let (code, verdict, summary) = case.run_guard(files, "audit-tier: 2\n", None, None, None);
        assert_eq!(code, 1, "{files:?}");
        assert!(verdict.is_none(), "{files:?}");
        assert!(summary.contains("file list"), "{files:?}: {summary}");
    }
}

/// ports check_guard_test.py::test_control_characters_in_a_path_fail_safe
#[test]
fn control_characters_in_a_path_fail_safe() {
    let case = Case::new();
    let (code, _, summary) =
        case.run_guard("notes/a\u{7}b.md\n", "audit-tier: 2\n", None, None, None);
    assert_eq!(code, 1);
    assert!(summary.contains("readable text"), "{summary}");
}

/// ports check_guard_test.py::test_unreadable_body_fails_safe
#[test]
fn unreadable_body_fails_safe() {
    let case = Case::new();
    let opts = Options {
        list: case.write("list.json", &case.list_text),
        files: case.write("files.txt", "notes/guide.md\n"),
        body: case.tmp.path().join("absent-body.md"),
        summary: Some(case.tmp.path().join("summary.md")),
        pr: None,
        repo: None,
        label: None,
    };
    let outcome = check_guard::run(&opts, &|_| (0, String::new()));
    assert_eq!(outcome.exit, 1);
    assert!(outcome.stdout.is_none());
}

/// ports check_guard_test.py::test_label_failure_cannot_flip_the_verdict
#[test]
fn label_failure_cannot_flip_the_verdict() {
    let case = Case::new();
    let (code, verdict, summary) = case.run_guard(
        "REVIEW.md\n",
        "audit-tier: 2\n",
        Some(&LABEL),
        None,
        Some((1, "gh: permission denied")),
    );
    assert_eq!(code, 0);
    let verdict = verdict.unwrap();
    assert_eq!(verdict.verdict, "pass");
    assert_eq!(verdict.label, "failed");
    assert!(summary.contains("permission denied"), "{summary}");
}

/// ports check_guard_test.py::test_label_flags_absent_means_no_label_call
#[test]
fn label_flags_absent_means_no_label_call() {
    let case = Case::new();
    let calls = Calls::new();
    let (code, verdict, _) =
        case.run_guard("REVIEW.md\n", "audit-tier: 2\n", None, Some(&calls), None);
    assert_eq!(code, 0);
    assert_eq!(verdict.unwrap().label, "skipped");
    assert!(label_calls_recorded(&calls).is_empty(), "no gh call");
}

/// ports check_guard_test.py::test_usage_exit_2_when_a_required_option_is_missing:
/// the real binary, because the usage line rides stdout (the Python checker mirrored
/// argparse's stderr there) and the exit code is the command's own.
#[test]
fn usage_exit_2_when_a_required_option_is_missing() {
    let home = TempDir::new().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_moai"))
        .args(["check-guard", "--files", "docs/a.md"])
        .env("HOME", home.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .to_lowercase()
            .contains("usage"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
