//! The rule cases of `moai pr-self-audit-check`, one Rust test per case table that the three
//! Python modules `check_pr_self_audit_test`, `check_pr_zero_selected_test` and
//! `check_pr_reaudit_test` held (SPEC-20261208-release-ci-orphan-python-tests, REQ-3). Every
//! test runs the real command through its stdin or `--file` and compares the exit code and a
//! token of the first stdout line, like the Python cases did. The test names keep the Python
//! method names, so the correspondence table of the SPEC Result reads one to one.
mod common;
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

/// One run of the command: `text` goes to stdin, or stdin is closed when there is none.
fn run_in(args: &[&str], text: Option<&str>, cwd: Option<&Path>) -> Out {
    let mut cmd = Command::new(common::MOAI_BIN);
    cmd.arg("pr-self-audit-check")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    if let Some(text) = text {
        // The command may exit before it reads everything (a usage error); that is not a test failure.
        let _ = stdin.write_all(text.as_bytes());
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    Out {
        code: out.status.code().unwrap(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn run(args: &[&str], text: &str) -> Out {
    run_in(args, Some(text), None)
}

fn pass(text: &str, args: &[&str]) -> Out {
    let out = run(args, text);
    assert_eq!(
        out.code, 0,
        "args {args:?}, body {text:?}: {}{}",
        out.stdout, out.stderr
    );
    assert!(
        out.stdout.contains("self-audit: pass"),
        "args {args:?}, body {text:?}: {}",
        out.stdout
    );
    out
}

fn blocked(text: &str, args: &[&str], token: &str) {
    let out = run(args, text);
    assert_eq!(
        out.code, 1,
        "args {args:?}, body {text:?}: {}{}",
        out.stdout, out.stderr
    );
    assert!(
        out.stdout.contains(token),
        "token {token:?} not in {:?} for body {text:?}",
        out.stdout
    );
}

fn usage(text: &str, args: &[&str]) {
    let out = run(args, text);
    assert_eq!(out.code, 2, "args {args:?}: {}{}", out.stdout, out.stderr);
}

fn temp_dir(prefix: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(prefix).tempdir().unwrap()
}

const HEAD40: &str = "72331be4fda1786c32c3189a6faa4a817324a200";

// ---------------------------------------------------------------------------------------------
// check_pr_self_audit_test.py: the section and the `ci:` line
// ---------------------------------------------------------------------------------------------
mod self_audit {
    use super::*;

    const FULL: &str = "Refs #2200\n\n## Self-Audit\n\n- mutation: claim-verify guard mutated (claim filter removed) -> check FAILED, measured\n- clone: check set from a fresh clone, not the /tmp symlink path\n- host: api.github.com exercised via fake gh executable, no network\n- receipt: receipt digest re-read and matched before PASS recorded\n- plan: PLAN comment 6872621175\n- red: check failed first without the plan line\n\n## Notes\n";

    fn with_ci(line: &str) -> String {
        FULL.replace("\n## Notes", &format!("{line}\n\n## Notes"))
    }

    #[test]
    fn test_full_section_passes() {
        pass(FULL, &[]);
    }

    #[test]
    fn test_file_input_passes() {
        let dir = temp_dir("self-audit-file-");
        let path = dir.path().join("body.md");
        std::fs::write(&path, FULL).unwrap();
        let out = run_in(&["--file", path.to_str().unwrap()], None, None);
        assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
        assert!(out.stdout.contains("self-audit: pass"), "{}", out.stdout);
    }

    #[test]
    fn test_missing_section_blocked() {
        blocked("Refs #2200\nNo audit section here.\n", &[], "## self-audit");
    }

    #[test]
    fn test_missing_receipt_line_blocked() {
        blocked(
            &FULL.replace(
                "- receipt: receipt digest re-read and matched before PASS recorded\n",
                "",
            ),
            &[],
            "receipt",
        );
    }

    #[test]
    fn test_unmeasured_mutation_blocked() {
        blocked(
            &FULL.replace("-> check FAILED, measured", "-> check passed"),
            &[],
            "mutation:FAILED",
        );
    }

    #[test]
    fn test_empty_body_blocked() {
        let out = run(&[], "");
        assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    }

    #[test]
    fn test_usage_exit_2() {
        let out = run_in(&["bogus"], None, None);
        assert_eq!(out.code, 2, "{}{}", out.stdout, out.stderr);
    }

    // CiCitationLineTest (#2385)

    #[test]
    fn test_no_ci_line_still_passes() {
        pass(FULL, &[]);
    }

    #[test]
    fn test_full_citation_passes() {
        pass(
            &with_ci(&format!("- ci: rc-ci run=42821157127 head={HEAD40}")),
            &[],
        );
    }

    #[test]
    fn test_both_workflow_spellings_follow_the_same_token_rules() {
        for word in ["ci", "rc-ci"] {
            pass(
                &with_ci(&format!("- ci: {word} run=42821157127 head={HEAD40}")),
                &[],
            );
            blocked(
                &with_ci(&format!(
                    "- ci: {word} run=42821157127 head={}",
                    &HEAD40[..39]
                )),
                &[],
                "ci:head",
            );
            blocked(
                &with_ci(&format!("- ci: {word} run=42821157127 head={HEAD40}-dirty")),
                &[],
                "ci:head",
            );
            blocked(
                &with_ci(&format!("- ci: {word} rerun=42821157127 head={HEAD40}")),
                &[],
                "ci:run",
            );
            blocked(
                &with_ci(&format!("- ci: {word} run= head={HEAD40}")),
                &[],
                "ci:run",
            );
        }
    }

    #[test]
    fn test_head_39_hex_blocked() {
        blocked(
            &with_ci(&format!(
                "- ci: rc-ci run=42821157127 head={}",
                &HEAD40[..39]
            )),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_head_40_hex_passes() {
        pass(
            &with_ci(&format!("- ci: rc-ci run=1 head={}", "a".repeat(40))),
            &[],
        );
    }

    #[test]
    fn test_head_41_hex_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run=42821157127 head={HEAD40}0")),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_uppercase_head_blocked() {
        blocked(
            &with_ci(&format!(
                "- ci: rc-ci run=42821157127 head={}",
                HEAD40.to_uppercase()
            )),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_empty_run_id_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run= head={HEAD40}")),
            &[],
            "ci:run",
        );
    }

    #[test]
    fn test_one_digit_run_id_passes() {
        pass(&with_ci(&format!("- ci: rc-ci run=7 head={HEAD40}")), &[]);
    }

    #[test]
    fn test_unkeyed_run_id_blocked() {
        // A bare number (or the digits inside the SHA) is not a run id.
        blocked(
            &with_ci(&format!("- ci: rc-ci 42821157127 head={HEAD40}")),
            &[],
            "ci:run",
        );
    }

    #[test]
    fn test_prefixed_run_key_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci rerun=42821157127 head={HEAD40}")),
            &[],
            "ci:run",
        );
    }

    #[test]
    fn test_missing_head_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run=42821157127 {HEAD40}")),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_not_run_with_reason_passes() {
        pass(
            &with_ci("- ci: not_run (merge conflict, pull_request run did not start)"),
            &[],
        );
    }

    #[test]
    fn test_not_run_without_reason_blocked() {
        blocked(&with_ci("- ci: not_run"), &[], "ci:run");
    }

    // Audit #2395 F1/N1/N2: suffixes and prefixes that are not whitespace must not pass.
    #[test]
    fn test_head_40_hex_then_dash_suffix_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run=42 head={HEAD40}-dirty")),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_head_40_hex_then_underscore_suffix_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run=42 head={HEAD40}_x")),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_head_40_hex_then_dot_suffix_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run=42 head={HEAD40}.x")),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_head_40_hex_then_non_hex_letter_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run=42 head={HEAD40}g")),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_head_40_hex_at_line_end_passes() {
        pass(
            &with_ci("- ci: rc-ci run=42 head=72331be4fda1786c32c3189a6faa4a817324a200"),
            &[],
        );
    }

    #[test]
    fn test_head_40_hex_then_space_passes() {
        pass(
            &with_ci(
                "- ci: rc-ci run=42 head=72331be4fda1786c32c3189a6faa4a817324a200 conclusion=success",
            ),
            &[],
        );
    }

    #[test]
    fn test_head_with_dot_prefix_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run=42 x.head={HEAD40}")),
            &[],
            "ci:head",
        );
    }

    #[test]
    fn test_run_with_dot_prefix_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci .run=42 head={HEAD40}")),
            &[],
            "ci:run",
        );
    }

    #[test]
    fn test_run_with_suffix_blocked() {
        blocked(
            &with_ci(&format!("- ci: rc-ci run=42.5 head={HEAD40}")),
            &[],
            "ci:run",
        );
    }

    #[test]
    fn test_not_run_with_punctuation_only_blocked() {
        blocked(&with_ci("- ci: not_run:"), &[], "ci:run");
    }

    #[test]
    fn test_not_run_with_one_word_reason_passes() {
        pass(&with_ci("- ci: not_run conflict"), &[]);
    }

    #[test]
    fn test_every_ci_line_is_checked() {
        let good = format!("- ci: rc-ci run=42821157127 head={HEAD40}");
        let bad = "- ci: rc-ci run=42821157128";
        blocked(&with_ci(&format!("{good}\n{bad}")), &[], "ci:head");
    }

    // CheckRunRulesSingleSourceTest.test_pr_form_and_checker_use_the_same_ci_format: the PR
    // form's own `ci:` format passes the command and its placeholder text does not. The
    // other three methods of that class and both of NoAuthorCiLineTest read sentences of
    // `skills/moai/workflows/{run,audit,sync}.md` that the tree no longer has; the template
    // sentences they also read are pinned below.
    const CI_FORMAT: &str = "ci: ci run=<run id> head=<40-hex head SHA>";

    /// Embedded at build time, so the test reads no file of the repository when it runs.
    fn template() -> &'static str {
        include_str!("../.github/pull_request_template.md")
    }

    #[test]
    fn test_pr_form_and_checker_use_the_same_ci_format() {
        assert!(template().contains(CI_FORMAT));
        let filled = CI_FORMAT
            .replace("<run id>", "4242")
            .replace("<40-hex head SHA>", HEAD40);
        pass(&with_ci(&format!("- {filled}")), &[]);
        let out = run(&[], &with_ci(&format!("- {CI_FORMAT}")));
        assert_eq!(out.code, 1, "{}", out.stdout);
    }

    #[test]
    fn test_template_says_the_author_needs_no_ci_line() {
        assert!(template().contains("저자는 `## Self-Audit` 절에 `ci:` 줄을 적지 않아도 된다"));
    }
}

// ---------------------------------------------------------------------------------------------
// check_pr_zero_selected_test.py: `0 passed` evidence and filtered `cargo test` calls
// ---------------------------------------------------------------------------------------------
mod zero_selected {
    use super::*;

    fn section(extra: &str) -> String {
        format!(
            "## Self-Audit\n\n- mutation: guard removed -> check FAILED, measured\n- clone: check set from a fresh clone\n- host: gh exercised via a fake executable, no network\n- receipt: digest re-read before PASS\n- plan: PLAN comment 6872621175\n- red: check failed first without the plan line\n{extra}\n## Notes\n"
        )
    }

    fn body(extra: &str, table: &str) -> String {
        format!("Refs #2403\n\n{table}\n{}", section(extra))
    }

    fn pass_extra(extra: &str) {
        pass(&body(extra, ""), &[]);
    }

    fn blocked_extra(extra: &str, tag: &str) {
        blocked(&body(extra, ""), &[], tag);
    }

    fn pass_table(table: &str) {
        pass(&body("", table), &[]);
    }

    fn blocked_table(table: &str, tag: &str) {
        blocked(&body("", table), &[], tag);
    }

    // `0 passed` evidence

    #[test]
    fn test_zero_passed_in_section_is_blocked() {
        blocked_extra(
            "- check: test result: ok. 0 passed; 0 failed; 12 filtered out\n",
            "zero-selected",
        );
    }

    #[test]
    fn test_one_passed_in_section_passes() {
        pass_extra("- check: test result: ok. 1 passed; 0 failed\n");
    }

    #[test]
    fn test_ten_and_twenty_passed_are_not_zero() {
        pass_extra("- check: 10 passed and 20 passed\n");
    }

    #[test]
    fn test_zero_passed_marked_not_run_passes() {
        pass_extra("- check: hook_dispatch_cli 0 passed -> not_run\n");
    }

    #[test]
    fn test_zero_passed_in_table_row_is_blocked() {
        blocked_table(
            "| check | result |\n|---|---|\n| hooks_cli | ok. 0 passed |\n",
            "zero-selected",
        );
    }

    #[test]
    fn test_zero_passed_in_plain_prose_outside_section_is_not_checked() {
        pass_table("Earlier a filtered run printed 0 passed; it was rerun per target.\n");
    }

    // filtered cargo test target count

    #[test]
    fn test_filter_with_one_target_passes() {
        pass_extra("- check: `cargo test --offline --locked --test index_cli spec` exit 0\n");
    }

    #[test]
    fn test_filter_with_lib_only_passes() {
        pass_extra("- check: `cargo test --lib hook_engine` exit 0\n");
    }

    #[test]
    fn test_filter_with_two_targets_is_blocked() {
        blocked_extra(
            "- check: `cargo test --lib hook_engine --test hook_dispatch_cli` exit 0\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_filter_with_three_targets_is_blocked() {
        blocked_extra(
            "- check: `cargo test --lib --test a --test b name` exit 0\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_filter_without_target_is_blocked() {
        blocked_extra(
            "- check: `cargo test operations_doc` exit 0\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_filter_with_all_targets_is_blocked() {
        blocked_extra(
            "- check: `cargo test --all-targets name` exit 0\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_one_target_plus_a_many_selector_is_blocked() {
        // `--tests` selects every integration target, so with `--lib` the filter reaches more
        // than one target even though only one single selector is named.
        blocked_extra(
            "- check: `cargo test --lib --tests name` exit 0\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_filter_after_dashdash_counts() {
        blocked_extra(
            "- check: `cargo test --lib --test x -- name --exact` exit 0\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_two_targets_without_filter_passes() {
        pass_extra("- check: `cargo test --offline --locked --lib --test x` exit 0\n");
    }

    #[test]
    fn test_whole_suite_without_filter_passes() {
        pass_extra("- check: `cargo test --offline --locked` exit 0\n");
    }

    #[test]
    fn test_option_values_are_not_filters() {
        pass_extra(
            "- check: `cargo test -p moai-cli --features x --test a -- --skip slow --test-threads 1` exit 0\n",
        );
    }

    #[test]
    fn test_quoted_option_values_are_not_filters() {
        for value in ["\"slow test\"", "'slow test'", "\"slow || test)\""] {
            pass_extra(&format!(
                "- check: `cargo test --lib --test cli_a -- --skip {value}` exit 0\n"
            ));
        }
        pass_extra("- check: `cargo test --features \"fast slow\" --lib --test cli_a` exit 0\n");
    }

    #[test]
    fn test_filter_with_quoted_skip_still_blocks_multiple_targets() {
        blocked_extra(
            "- check: `cargo test --lib --test cli_a needle -- --skip \"slow test\"` exit 0\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_filter_with_target_glob_is_blocked() {
        for selector in [
            "--test 'cli_*'",
            "--test='cli_*'",
            "--bin 'app_?'",
            "--example 'demo_[ab]'",
            "--bench=bench_*",
        ] {
            blocked_extra(
                &format!("- check: `cargo test --offline --locked {selector} needle` exit 0\n"),
                "filter-multi-target",
            );
        }
    }

    #[test]
    fn test_target_glob_without_a_filter_passes() {
        pass_extra("- check: `cargo test --test \"cli_*\" -- --skip \"slow test\"` exit 0\n");
    }

    #[test]
    fn test_equals_form_option_value_is_not_a_filter() {
        pass_extra("- check: `cargo test --target-dir=/t --test a` exit 0\n");
    }

    #[test]
    fn test_bin_with_value_and_filter_passes() {
        pass_extra("- check: `cargo test --bin moai-cli operations_doc` exit 0\n");
    }

    #[test]
    fn test_second_command_on_the_line_is_checked() {
        blocked_extra(
            "- check: `cargo test --test a x` then `cargo test y` exit 0\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_prose_cargo_test_count_is_not_a_command() {
        // Real PR bodies say "cargo test 671 passed" in prose; that is a result, not a filtered command.
        pass_extra("- clone: fresh clone, cargo test 671 passed / 0 failed, python Ran 124 OK\n");
    }

    #[test]
    fn test_unquoted_command_is_not_read() {
        pass_extra("- check: ran cargo test --lib x --test y by hand\n");
    }

    #[test]
    fn test_filtered_multi_target_in_table_row_is_blocked() {
        blocked_table(
            "| cmd | exit |\n|---|---|\n| `cargo test --lib x --test y` | 0 |\n",
            "filter-multi-target",
        );
    }

    #[test]
    fn test_unrelated_cargo_apostrophe_span_does_not_break_command_checks() {
        let note = "- note: `cargo's cache` was reused\n";
        pass_extra(note);
        blocked_extra(
            &format!("{note}- check: `cargo test --lib --test cli_a needle` exit 0\n"),
            "filter-multi-target",
        );
    }

    #[test]
    fn test_shell_redirections_preserve_real_filters_and_quoted_punctuation() {
        let redirections = [
            "> result.log",
            ">>result.log",
            ">\"result log\"",
            ">> 'result log'",
            "2> errors.log",
            "2>\"error log\"",
            "2>&1",
            "< input.txt",
            "<\"input file\"",
            "&> combined.log",
            "&>\"combined log\"",
        ];
        for redirection in redirections {
            pass_extra(&format!("- check: `cargo test {redirection}` exit 0\n"));
            for command in [
                format!("cargo test --lib --test cli_a needle {redirection}"),
                format!("cargo test {redirection} --lib --test cli_a needle"),
            ] {
                blocked_extra(
                    &format!("- check: `{command}` exit 0\n"),
                    "filter-multi-target",
                );
            }
        }
        for value in [
            "\">\"",
            "'2>&1'",
            "\"slow > test\"",
            "\"slow < test &> log\"",
        ] {
            pass_extra(&format!(
                "- check: `cargo test --lib --test cli_a -- --skip {value}` exit 0\n"
            ));
        }
        for value in ["\">\"", "'>>'", "\"2>&1\"", "\"<\"", "\"&>\""] {
            blocked_extra(
                &format!("- check: `cargo test --lib --test cli_a {value}` exit 0\n"),
                "filter-multi-target",
            );
        }
    }

    #[test]
    fn test_cargo_global_options_do_not_hide_test_filters() {
        let prefixes = [
            "+nightly",
            "--offline",
            "--locked",
            "--frozen",
            "-q",
            "-v",
            "-vv",
            "-qv",
            "--color always",
            "--color=always",
            "--config \"build.jobs=2\"",
            "--config=build.jobs=2",
            "-Z unstable-options",
            "-Z=unstable-options",
            "-C workspace",
            "-C=workspace",
            "+nightly --offline --locked -vv --color=never --config \"build.jobs=2\"",
        ];
        for prefix in prefixes {
            blocked_extra(
                &format!("- check: `cargo {prefix} test --lib --test cli_a needle` exit 0\n"),
                "filter-multi-target",
            );
            pass_extra(&format!(
                "- check: `cargo {prefix} test --test cli_a needle` exit 0\n"
            ));
            pass_extra(&format!(
                "- check: `cargo {prefix} test --lib --test cli_a` exit 0\n"
            ));
        }
        for command in [
            "cargo --offline build --lib --bin app needle",
            "cargo --color always check --lib --bin app needle",
            "cargo +nightly --locked fmt -- --check",
        ] {
            pass_extra(&format!("- check: `{command}` exit 0\n"));
        }
    }

    #[test]
    fn test_report_time_is_a_boolean_harness_flag() {
        blocked_extra(
            "- check: `cargo test --lib --test cli_a -- -Z unstable-options --report-time needle` exit 0\n",
            "filter-multi-target",
        );
        pass_extra(
            "- check: `cargo test --lib --test cli_a -- -Z unstable-options --report-time` exit 0\n",
        );
    }

    #[test]
    fn test_optional_leading_pipe_tables_are_evidence_but_plain_prose_is_not() {
        let layouts = [
            ("check | result", "--- | ---", "{check} | {result}"),
            ("check | result", ":--- | ---:", "{check} | {result}"),
            ("check | result |", ":---: | ---: |", "{check} | {result} |"),
            (
                "| check | result |",
                "| :--- | ---: |",
                "| {check} | {result} |",
            ),
            (
                "check | result | notes",
                "--- | --- | ---",
                "{check} | {result}",
            ),
            (
                "check | result",
                "--- | ---",
                "{check} | {result} | measured",
            ),
        ];
        let row = |template: &str, check: &str, result: &str| {
            template
                .replace("{check}", check)
                .replace("{result}", result)
        };
        for (header, delimiter, template) in layouts {
            for (check, result, tag) in [
                ("hooks_cli", "ok. 0 passed", "zero-selected"),
                (
                    "`cargo test --lib --test cli_a needle`",
                    "exit 0",
                    "filter-multi-target",
                ),
            ] {
                let table = [header, delimiter, &row(template, check, result), ""].join("\n");
                blocked_table(&table, tag);
            }
            let table = [
                header,
                delimiter,
                &row(template, "hooks_cli", "0 passed -> not_run"),
                "",
            ]
            .join("\n");
            pass_table(&table);
        }
        for prose in [
            "Earlier a filtered run printed 0 passed; it was rerun per target.\n",
            "The example `cargo test --lib --test cli_a needle` is not execution evidence.\n",
            "Earlier 0 passed | historical result, not a table.\n",
        ] {
            pass_table(prose);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// check_pr_reaudit_test.py: `--reaudit` and the `## 독립 review` section
// ---------------------------------------------------------------------------------------------
mod reaudit {
    use super::*;

    const SCOPE: &str =
        "tools/check_pr_self_audit.py의 F1 필드 검증과 변경한 CLI 경계를 수리하고 확인했다.";
    const FINDINGS_LINE: &str = "- 새 지적 분류: 없음\n";
    const CI_LINE: &str =
        "- ci: rc-ci run=42821157127 head=72331be4fda1786c32c3189a6faa4a817324a200\n";
    const R: &[&str] = &["--reaudit"];

    fn scope_line() -> String {
        format!("- 수리 확인 범위: {SCOPE}\n")
    }

    fn review() -> String {
        format!("## 독립 review\n\n{}{FINDINGS_LINE}\n", scope_line())
    }

    fn full() -> String {
        format!(
            "Refs #2388\n\n## Self-Audit\n\n- mutation: claim-verify guard mutated (claim filter removed) -> check FAILED, measured\n- clone: check set from a fresh clone, not the /tmp symlink path\n- host: api.github.com exercised via fake gh executable, no network\n- receipt: receipt digest re-read and matched before PASS recorded\n- plan: PLAN comment 6872621175\n- red: check failed first without the plan line\n{CI_LINE}\n{}## Notes\n\nRepair verification is recorded above.\n",
            review()
        )
    }

    fn with_scope(value: &str) -> String {
        full().replace(&scope_line(), &format!("- 수리 확인 범위: {value}\n"))
    }

    fn with_findings(value: &str) -> String {
        full().replace(FINDINGS_LINE, &format!("- 새 지적 분류: {value}\n"))
    }

    fn blocked_r(text: &str, token: &str) {
        blocked(text, R, token);
    }

    fn pass_r(text: &str) {
        pass(text, R);
    }

    /// The same text as the `lines` of Python's `"".join(prefix + line + "\n" ...)` loops.
    fn prefixed(prefix: &str, text: &str) -> String {
        text.lines().map(|l| format!("{prefix}{l}\n")).collect()
    }

    #[test]
    fn test_explicit_reaudit_stdin_passes() {
        pass_r(&full());
    }

    #[test]
    fn test_explicit_reaudit_file_passes_in_both_flag_orders() {
        let dir = temp_dir("reaudit-test-");
        let path = dir.path().join("body.md");
        std::fs::write(&path, full()).unwrap();
        let p = path.to_str().unwrap();
        for args in [["--reaudit", "--file", p], ["--file", p, "--reaudit"]] {
            let out = run_in(&args, None, Some(dir.path()));
            assert_eq!(out.code, 0, "{args:?}: {}{}", out.stdout, out.stderr);
            assert!(out.stdout.contains("self-audit: pass"), "{}", out.stdout);
        }
    }

    #[test]
    fn test_initial_audit_without_review_remains_accepted() {
        pass(&full().replace(&review(), ""), &[]);
    }

    #[test]
    fn test_initial_audit_does_not_infer_reaudit_from_placeholders_or_epoch() {
        let initial = full().replace(&review(), "");
        let baseline = pass(&initial, &[]);
        let candidates = [
            full()
                .replace(SCOPE, "<수리 범위>")
                .replace("새 지적 분류: 없음", "새 지적 분류: TODO"),
            initial.replace("Refs #2388", "Refs #2388\nclaim2388#6782371193 epoch3"),
        ];
        for body in candidates {
            let out = pass(&body, &[]);
            assert_eq!(
                (&out.stdout, &out.stderr),
                (&baseline.stdout, &baseline.stderr)
            );
        }
    }

    #[test]
    fn test_markdown_list_and_whitespace_conventions_pass() {
        for marker in ["", "- ", "* ", "\t*\t"] {
            let body = full().replace(
                &scope_line(),
                &format!("{marker}수리 확인 범위:  {SCOPE}  \n"),
            );
            let body = body.replace(FINDINGS_LINE, &format!("{marker}새 지적 분류:  없음  \n"));
            pass_r(&body);
        }
    }

    #[test]
    fn test_valid_new_finding_classifications_pass() {
        for classification in [
            "없음",
            "차단: 수리한 경계에서 계약 위반으로 데이터 손상이 발생한다.",
            "후속 Issue #2388: 계약을 유지하는 진단 메시지 개선을 추적한다.",
            "후속 Issue #1: 설명 보강을 추적한다.",
        ] {
            pass_r(&with_findings(classification));
        }
    }

    #[test]
    fn test_completed_descriptions_with_marker_like_references_pass() {
        let descriptions = [
            "src/todo.rs 경계와 호출자를 수리하고 확인했다.",
            "TODO.md 경계와 호출자를 수리하고 확인했다.",
            "TBD-related.md 경계와 호출자를 수리하고 확인했다.",
            "`ci: not_run` 분류를 보존하는 CLI 경계를 수리하고 확인했다.",
            "0 < n > 10 비교 경계를 수리하고 확인했다.",
        ];
        for description in descriptions {
            pass_r(&with_scope(description));
            for classification in ["차단: ", "후속 Issue #2388: "] {
                pass_r(&with_findings(&format!("{classification}{description}")));
            }
        }
    }

    #[test]
    fn test_marker_named_files_remain_valid_evidence() {
        for path in [
            "TODO.md",
            "TBD-related.md",
            "src/TODO.md",
            "docs/TBD-related.md",
        ] {
            pass_r(&with_scope(path));
            pass_r(&with_findings(&format!("차단: {path}")));
        }
    }

    #[test]
    fn test_punctuation_suffixed_bare_markers_are_blocked() {
        for marker in ["TODO", "TBD", "not_run"] {
            for suffix in [".", "-", "...", ".-"] {
                for value in [format!("{marker}{suffix}"), format!("`{marker}`{suffix}")] {
                    blocked_r(&with_scope(&value), "reaudit:scope");
                    for classification in ["차단: ", "후속 Issue #2388: "] {
                        blocked_r(
                            &with_findings(&format!("{classification}{value}")),
                            "reaudit:findings",
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn test_inline_comment_delimiters_in_code_explanations_pass() {
        for code in [
            "`<!--`",
            "``<!--``",
            "```<!--```",
            "`` `<!--` ``",
            "``` ``<!--`` ```",
            "`-->`",
        ] {
            let description =
                format!("HTML comment opener {code} 인식 경계를 수리하고 회귀 시험을 확인했다.");
            pass_r(&with_scope(&description));
            for classification in ["차단: ", "후속 Issue #2388: "] {
                pass_r(&with_findings(&format!("{classification}{description}")));
            }
        }
    }

    #[test]
    fn test_real_comments_after_inline_code_still_hide_required_fields() {
        for code in ["`<!--`", "`` `<!--` ``", "```<!--```"] {
            for (line, token) in [
                (scope_line(), "reaudit:scope"),
                (FINDINGS_LINE.to_string(), "reaudit:findings"),
            ] {
                let hidden = format!("{code} <!--\n{line}-->\n");
                blocked_r(&full().replace(&line, &hidden), token);
            }
        }
    }

    #[test]
    fn test_unmatched_or_mismatched_code_runs_do_not_hide_real_comments() {
        for prefix in ["`", "``", "``literal` ", "`literal`` ", "\\`literal` "] {
            let hidden = format!("{prefix}<!--\n{FINDINGS_LINE}-->\n");
            blocked_r(&full().replace(FINDINGS_LINE, &hidden), "reaudit:findings");
        }
    }

    #[test]
    fn test_backticks_inside_actual_comments_do_not_expose_fields() {
        let hidden = format!("<!-- `\n{FINDINGS_LINE}` -->\n");
        blocked_r(&full().replace(FINDINGS_LINE, &hidden), "reaudit:findings");
    }

    #[test]
    fn test_hidden_review_sections_cannot_supply_evidence() {
        let examples = [
            format!("<!--\n{}-->\n", review()),
            format!("<!-- {} -->\n", review().replace('\n', "\n<!-- -->")),
            format!("```markdown\n{}```\n", review()),
            format!("~~~~markdown\n{}~~~~\n", review()),
            prefixed("    ", &review()),
            prefixed("\t", &review()),
        ];
        let initial = full().replace(&review(), "");
        let empty_review = "## 독립 review\n\n";
        for example in examples {
            blocked_r(&format!("{initial}{example}"), "## 독립 review");
            blocked_r(
                &format!("{initial}{example}{empty_review}"),
                "reaudit:scope",
            );
        }
    }

    #[test]
    fn test_commented_fields_cannot_complete_visible_review() {
        for (line, token) in [
            (scope_line(), "reaudit:scope"),
            (FINDINGS_LINE.to_string(), "reaudit:findings"),
        ] {
            for hidden in [
                format!("<!-- {} -->\n", line.trim_end()),
                format!("<!--\n{line}-->\n"),
            ] {
                blocked_r(&full().replace(&line, &hidden), token);
            }
        }
    }

    #[test]
    fn test_duplicate_visible_review_headings_are_ambiguous() {
        for duplicate in [review(), "## 독립 review\n\n".to_string()] {
            for body in [
                format!("{}{duplicate}", full()),
                full().replace(&review(), &format!("{duplicate}{}", review())),
            ] {
                blocked_r(&body, "## 독립 review");
            }
        }
    }

    #[test]
    fn test_genuine_review_ignores_examples_and_inline_comments() {
        let examples = [
            format!("<!--\n{}-->\n", review()),
            "<!-- ## 독립 review -->\n".to_string(),
            format!("````markdown\n```\n{}````\n", review()),
            format!("~~~~markdown\n~~~\n{}~~~~~\n", review()),
            "    ## 독립 review\n    - 수리 확인 범위: TODO\n".to_string(),
            "\t## 독립 review\n\t수리 확인 범위: TODO\n".to_string(),
            "<!--\n    -->\n".to_string(),
        ];
        for example in examples {
            let body = full().replace(&scope_line(), &format!("{example}{}", scope_line()));
            pass_r(&body);
        }
        let body = full().replace(
            &scope_line(),
            &format!("{} <!-- TODO -->\n", scope_line().trim_end()),
        );
        pass_r(&body);
    }

    #[test]
    fn test_short_or_wrong_fence_closers_do_not_expose_examples() {
        for (opener, false_closer, closer) in [
            ("````", "```", "````"),
            ("~~~~", "~~~", "~~~~"),
            ("```", "~~~", "```"),
        ] {
            let example = format!("{opener}\n{false_closer}\n{}{closer}\n", review());
            blocked_r(&full().replace(&review(), &example), "## 독립 review");
        }
    }

    #[test]
    fn test_bare_code_wrapped_placeholders_remain_blocked() {
        for value in ["`TODO`", "`TBD`", "`not_run`", "`<path>`"] {
            blocked_r(&with_scope(value), "reaudit:scope");
            for classification in ["차단: ", "후속 Issue #2388: "] {
                blocked_r(
                    &with_findings(&format!("{classification}{value}")),
                    "reaudit:findings",
                );
            }
        }
    }

    #[test]
    fn test_missing_review_section_is_blocked() {
        blocked_r(&full().replace(&review(), ""), "## 독립 review");
    }

    #[test]
    fn test_only_exact_review_heading_counts() {
        for heading in ["### 독립 review", "## 독립 reviewer", "## 독립 검토"] {
            blocked_r(&full().replace("## 독립 review", heading), "## 독립 review");
        }
    }

    #[test]
    fn test_missing_repair_scope_is_blocked() {
        blocked_r(&full().replace(&scope_line(), ""), "reaudit:scope");
    }

    #[test]
    fn test_missing_finding_classification_is_blocked() {
        blocked_r(&full().replace(FINDINGS_LINE, ""), "reaudit:findings");
    }

    #[test]
    fn test_empty_repair_scope_is_blocked() {
        for value in ["", " \t "] {
            blocked_r(&with_scope(value), "reaudit:scope");
        }
    }

    #[test]
    fn test_empty_finding_classification_is_blocked() {
        for value in ["", " \t "] {
            blocked_r(&with_findings(value), "reaudit:findings");
        }
    }

    #[test]
    fn test_placeholder_and_punctuation_scope_is_blocked() {
        for value in [
            "TODO",
            "todo: verify F1",
            "TBD",
            "F1 boundary TBD",
            "not_run",
            "not_run (verification unavailable)",
            "<수리 범위>",
            "F1 <path> boundary repaired",
            "...",
            "---",
            "…",
            "()",
        ] {
            blocked_r(&with_scope(value), "reaudit:scope");
        }
    }

    #[test]
    fn test_placeholder_and_punctuation_classification_is_blocked() {
        for value in [
            "TODO",
            "TBD",
            "not_run",
            "<새 지적 분류>",
            "...",
            "---",
            "…",
        ] {
            blocked_r(&with_findings(value), "reaudit:findings");
        }
    }

    #[test]
    fn test_scope_outside_designated_section_does_not_count() {
        let body = full().replace(&scope_line(), "");
        let candidates = [
            format!("{}\n{body}", scope_line()),
            body.replace(
                "## 독립 review",
                &format!("{}\n## 독립 review", scope_line()),
            ),
            format!("{body}\n{}", scope_line()),
            body.replace(
                "## Notes",
                &format!("### Repair details\n{}\n## Notes", scope_line()),
            ),
        ];
        for candidate in candidates {
            blocked_r(&candidate, "reaudit:scope");
        }
    }

    #[test]
    fn test_classification_outside_designated_section_does_not_count() {
        let body = full().replace(FINDINGS_LINE, "");
        let candidates = [
            format!("{FINDINGS_LINE}\n{body}"),
            body.replace(
                "## 독립 review",
                &format!("{FINDINGS_LINE}\n## 독립 review"),
            ),
            format!("{body}\n{FINDINGS_LINE}"),
            body.replace(
                "## Notes",
                &format!("### Repair details\n{FINDINGS_LINE}\n## Notes"),
            ),
        ];
        for candidate in candidates {
            blocked_r(&candidate, "reaudit:findings");
        }
    }

    #[test]
    fn test_conflicting_fields_outside_section_do_not_invalidate_valid_review() {
        let mut body = format!("- 수리 확인 범위: TODO\n- 새 지적 분류: TBD\n\n{}", full());
        body.push_str("\n- 수리 확인 범위: <path>\n- 새 지적 분류: not_run\n");
        pass_r(&body);
    }

    #[test]
    fn test_review_ends_at_next_heading_of_any_level() {
        for heading in ["# Follow-up", "## Follow-up", "### Follow-up"] {
            let body = full().replace(FINDINGS_LINE, &format!("{heading}\n{FINDINGS_LINE}"));
            blocked_r(&body, "reaudit:findings");
        }
    }

    #[test]
    fn test_duplicate_repair_scope_is_blocked() {
        for duplicate in [
            scope_line(),
            "- 수리 확인 범위: 다른 경계만 수리했다.\n".to_string(),
            "* 수리 확인 범위: TODO\n".to_string(),
        ] {
            let body = full().replace(&scope_line(), &format!("{}{duplicate}", scope_line()));
            blocked_r(&body, "reaudit:scope");
        }
    }

    #[test]
    fn test_duplicate_finding_classification_is_blocked() {
        for duplicate in [
            FINDINGS_LINE,
            "- 새 지적 분류: 차단: 데이터 손상 경로가 남아 있다.\n",
            "* 새 지적 분류: 후속 Issue #2388: 진단 개선을 추적한다.\n",
        ] {
            let body = full().replace(FINDINGS_LINE, &format!("{FINDINGS_LINE}{duplicate}"));
            blocked_r(&body, "reaudit:findings");
        }
    }

    #[test]
    fn test_unknown_finding_classification_is_blocked() {
        for value in [
            "none",
            "보류",
            "통과",
            "새 지적 없음",
            "없음: 후속 확인 필요",
        ] {
            blocked_r(&with_findings(value), "reaudit:findings");
        }
    }

    #[test]
    fn test_blocking_classification_needs_concrete_reason() {
        for value in [
            "차단",
            "차단:",
            "차단: \t",
            "차단: ...",
            "차단: ---",
            "차단: …",
            "차단: ()",
        ] {
            blocked_r(&with_findings(value), "reaudit:findings");
        }
    }

    #[test]
    fn test_blocking_placeholder_reason_is_blocked() {
        for reason in [
            "TODO",
            "TBD",
            "not_run",
            "<reason>",
            "TODO: 데이터 경계 확인",
            "데이터 <boundary> 확인",
        ] {
            blocked_r(
                &with_findings(&format!("차단: {reason}")),
                "reaudit:findings",
            );
        }
    }

    #[test]
    fn test_followup_classification_needs_concrete_reason() {
        for value in [
            "후속 Issue #2388",
            "후속 Issue #2388:",
            "후속 Issue #2388: \t",
            "후속 Issue #2388: ...",
            "후속 Issue #2388: ---",
            "후속 Issue #2388: …",
            "후속 Issue #2388: ()",
        ] {
            blocked_r(&with_findings(value), "reaudit:findings");
        }
    }

    #[test]
    fn test_followup_placeholder_reason_is_blocked() {
        for reason in [
            "TODO",
            "TBD",
            "not_run",
            "<reason>",
            "TODO: 진단 개선",
            "진단 <path> 개선",
        ] {
            blocked_r(
                &with_findings(&format!("후속 Issue #2388: {reason}")),
                "reaudit:findings",
            );
        }
    }

    #[test]
    fn test_followup_issue_requires_positive_ascii_integer() {
        for number in [
            "",
            "0",
            "-1",
            "+1",
            "2388.0",
            "2e3",
            "２３８８",
            "٢٣٨٨",
            "2388suffix",
            "2388-1",
            "2388_1",
            "2388/1",
            "2388 9",
            "2388#",
        ] {
            let value = format!("후속 Issue #{number}: 진단 개선을 추적한다.");
            blocked_r(&with_findings(&value), "reaudit:findings");
        }
    }

    #[test]
    fn test_malformed_followup_syntax_is_blocked() {
        for value in [
            "후속 Issue 2388: 진단 개선을 추적한다.",
            "후속 #2388: 진단 개선을 추적한다.",
            "후속 Issue #2388 진단 개선을 추적한다.",
            "후속 Issue #2388; 진단 개선을 추적한다.",
        ] {
            blocked_r(&with_findings(value), "reaudit:findings");
        }
    }

    #[test]
    fn test_reaudit_still_requires_self_audit_section() {
        blocked_r(&review(), "## self-audit");
    }

    #[test]
    fn test_reaudit_still_requires_each_measured_self_audit_field() {
        for (line, token) in [
            (
                "- mutation: claim-verify guard mutated (claim filter removed) -> check FAILED, measured\n",
                "mutation",
            ),
            (
                "- clone: check set from a fresh clone, not the /tmp symlink path\n",
                "clone",
            ),
            (
                "- host: api.github.com exercised via fake gh executable, no network\n",
                "host",
            ),
            (
                "- receipt: receipt digest re-read and matched before PASS recorded\n",
                "receipt",
            ),
        ] {
            blocked_r(&full().replace(line, ""), token);
        }
    }

    #[test]
    fn test_reaudit_still_requires_failed_mutation_check() {
        blocked_r(
            &full().replace("-> check FAILED, measured", "-> check passed"),
            "mutation:FAILED",
        );
    }

    #[test]
    fn test_reaudit_still_enforces_ci_citation_guards() {
        for (line, token) in [
            ("- ci: rc-ci run=42821157127\n", "ci:head"),
            (
                "- ci: rc-ci head=72331be4fda1786c32c3189a6faa4a817324a200\n",
                "ci:run",
            ),
            (
                "- ci: rc-ci run=42 head=72331be4fda1786c32c3189a6faa4a817324a200-dirty\n",
                "ci:head",
            ),
            ("- ci: not_run\n", "ci:run"),
        ] {
            blocked_r(&full().replace(CI_LINE, line), token);
        }
    }

    #[test]
    fn test_reaudit_keeps_ci_citation_optional() {
        pass_r(&full().replace(CI_LINE, ""));
    }

    #[test]
    fn test_unknown_flags_exit_usage() {
        for args in [
            &["--unknown"][..],
            &["--reaudit", "--unknown"],
            &["--unknown", "--reaudit"],
        ] {
            usage(&full(), args);
        }
    }

    #[test]
    fn test_duplicate_flags_exit_usage() {
        let dir = temp_dir("reaudit-test-");
        let path = dir.path().join("body.md");
        std::fs::write(&path, full()).unwrap();
        let p = path.to_str().unwrap();
        for args in [
            &["--reaudit", "--reaudit"][..],
            &["--reaudit", "--file", p, "--reaudit"],
            &["--file", p, "--file", p],
            &["--reaudit", "--file", p, "--file", p],
        ] {
            let out = run_in(args, Some(&full()), Some(dir.path()));
            assert_eq!(out.code, 2, "{args:?}: {}{}", out.stdout, out.stderr);
        }
    }

    #[test]
    fn test_incomplete_file_arguments_exit_usage() {
        for args in [
            &["--file"][..],
            &["--reaudit", "--file"],
            &["--file", "--reaudit"],
        ] {
            usage(&full(), args);
        }
    }
}
