//! SPEC-20261206-test-split REQ-1 to REQ-5 and REQ-12: the test step of `check affected` runs the
//! scan, fast and slow groups in that order and stops at the first failing group; the profiles of
//! `.config/nextest.toml` are one partition; a `TIMEOUT` line is named in the summary; the group
//! times are summary words. None of these tests starts cargo or nextest.

use moai_cli::card::ready_receipt::full_run_base;
use moai_cli::check_affected::{
    rerun_unrun_word, run_test_groups, test_groups, timeout_words, with_plain_groups, GroupReport,
    Step, SCAN_BINARIES, TEST_GROUPS,
};
use std::fs;
use std::path::Path;

const PROFILES: &str = "[profile.scan]\ndefault-filter = 'all()'\n\n[profile.fast]\ndefault-filter = 'all()'\n\n[profile.slow]\ndefault-filter = 'all()'\n";

fn s(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

/// A tree with the three group profiles and every scan binary as a test file.
fn tree(profiles: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::create_dir_all(p.join(".config")).unwrap();
    fs::write(p.join(".config/nextest.toml"), profiles).unwrap();
    fs::create_dir_all(p.join("tests")).unwrap();
    for b in SCAN_BINARIES {
        fs::write(p.join("tests").join(format!("{b}.rs")), "").unwrap();
    }
    dir
}

/// The arguments of a narrowed nextest test step: threads, retries, then the selection.
fn narrowed_step_args() -> Vec<String> {
    s(&[
        "nextest",
        "run",
        "-j",
        "4",
        "--retries",
        "2",
        "--flaky-result",
        "pass",
        "--locked",
        "--offline",
        "--no-fail-fast",
        "--lib",
        "--bin",
        "moai",
        "--test",
        "card",
        "-E",
        "binary(=card)",
    ])
}

fn step(program: &str) -> Step {
    Step {
        label: "test".to_string(),
        program: program.to_string(),
        args: Vec::new(),
        heavy: true,
        env: Vec::new(),
        report: None,
    }
}

#[test]
fn phases_run_scan_then_fast_then_slow_with_the_selection_on_the_last_two() {
    let dir = tree(PROFILES);
    let groups = test_groups(dir.path(), &narrowed_step_args());
    let names: Vec<&str> = groups.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, TEST_GROUPS);

    let scan = &groups[0].1;
    let at = |args: &[String], word: &str| args.iter().position(|a| a == word);
    // The scan run names its binaries itself: the selection's `--test card`, `--lib` and `-E`
    // never narrow it (D-5), while threads and retries still carry over.
    assert!(at(scan, "-E").is_none(), "{scan:?}");
    assert!(at(scan, "--lib").is_none(), "{scan:?}");
    assert!(
        !scan.windows(2).any(|w| w == ["--test", "card"]),
        "{scan:?}"
    );
    for b in SCAN_BINARIES {
        assert!(
            scan.windows(2).any(|w| w[0] == "--test" && w[1] == *b),
            "scan run lacks {b}: {scan:?}"
        );
    }
    assert!(scan.windows(2).any(|w| w == ["-j", "4"]), "{scan:?}");
    assert!(scan.windows(2).any(|w| w == ["--retries", "2"]), "{scan:?}");
    assert!(scan.windows(2).any(|w| w == ["--profile", "scan"]));
    assert!(scan.contains(&"--no-tests=pass".to_string()));

    for (name, args) in &groups[1..] {
        assert!(
            args.windows(2).any(|w| w == ["--profile", name]),
            "{args:?}"
        );
        assert!(args.windows(2).any(|w| w == ["--test", "card"]), "{args:?}");
        assert!(
            args.windows(2).any(|w| w == ["-E", "binary(=card)"]),
            "{args:?}"
        );
        assert!(args.contains(&"--lib".to_string()), "{args:?}");
        assert!(args.windows(2).any(|w| w == ["-j", "4"]), "{args:?}");
        assert!(args.contains(&"--no-tests=pass".to_string()), "{args:?}");
        assert_eq!(args.iter().filter(|a| *a == "--no-fail-fast").count(), 1);
    }
}

#[test]
fn phases_give_no_groups_where_the_step_is_not_that_shape() {
    // A tree whose nextest.toml lacks one of the profiles, a step of `cargo test`, and a step
    // without the selection shape run as one command, as before.
    let missing = tree("[profile.scan]\n[profile.fast]\n");
    assert!(test_groups(missing.path(), &narrowed_step_args()).is_empty());
    let none = tempfile::tempdir().unwrap();
    assert!(test_groups(none.path(), &narrowed_step_args()).is_empty());
    let dir = tree(PROFILES);
    assert!(test_groups(dir.path(), &s(&["test", "--no-fail-fast"])).is_empty());
    assert!(test_groups(dir.path(), &s(&["nextest", "run", "--locked"])).is_empty());
}

#[test]
fn phases_skip_a_scan_binary_the_tree_does_not_have() {
    let dir = tree(PROFILES);
    fs::remove_file(dir.path().join("tests/spec_cli.rs")).unwrap();
    let groups = test_groups(dir.path(), &narrowed_step_args());
    let scan = &groups[0].1;
    assert!(
        !scan.windows(2).any(|w| w == ["--test", "spec_cli"]),
        "{scan:?}"
    );
    assert!(scan.windows(2).any(|w| w == ["--test", "test_area_layout"]));
}

fn scripted(dir: &Path, codes: [i32; 3]) -> Vec<(&'static str, Vec<String>)> {
    let marker = |name: &str| dir.join(format!("ran-{name}"));
    TEST_GROUPS
        .iter()
        .zip(codes)
        .map(|(name, code)| {
            let touch = marker(name);
            (
                *name,
                s(&["-c", &format!("touch '{}'; exit {code}", touch.display())]),
            )
        })
        .collect()
}

#[test]
fn phases_stop_at_the_first_failing_group_and_name_what_did_not_run() {
    let dir = tempfile::tempdir().unwrap();
    let groups = scripted(dir.path(), [0, 7, 0]);
    let log = dir.path().join("07-test.log");
    let (code, report) = run_test_groups(dir.path(), &step("sh"), &groups, &log, &[]);
    assert_eq!(code, 7);
    assert_eq!(report.failed, Some("fast"));
    assert_eq!(report.not_run, ["slow"]);
    assert!(dir.path().join("ran-scan").is_file());
    assert!(dir.path().join("ran-fast").is_file());
    assert!(
        !dir.path().join("ran-slow").exists(),
        "a group after the failed one must not start"
    );
    let words = report.words();
    assert!(
        words.contains(&"stopped_at=test_fast".to_string()),
        "{words:?}"
    );
    assert!(
        words.contains(&"test_not_run=slow".to_string()),
        "{words:?}"
    );
    let text = fs::read_to_string(&log).unwrap();
    assert!(
        text.contains("== group scan:") && text.contains("== group fast:"),
        "{text}"
    );
    assert!(!text.contains("== group slow:"), "{text}");
}

#[test]
fn phases_a_failing_scan_group_starts_neither_fast_nor_slow() {
    let dir = tempfile::tempdir().unwrap();
    let groups = scripted(dir.path(), [3, 0, 0]);
    let log = dir.path().join("07-test.log");
    let (code, report) = run_test_groups(dir.path(), &step("sh"), &groups, &log, &[]);
    assert_eq!(code, 3);
    assert!(!dir.path().join("ran-fast").exists());
    assert!(!dir.path().join("ran-slow").exists());
    let words = report.words();
    assert!(
        words.contains(&"stopped_at=test_scan".to_string()),
        "{words:?}"
    );
    assert!(
        words.contains(&"test_not_run=fast+slow".to_string()),
        "{words:?}"
    );
}

#[test]
fn times_a_passing_run_names_the_seconds_of_every_group_and_no_stop() {
    let dir = tempfile::tempdir().unwrap();
    let groups = scripted(dir.path(), [0, 0, 0]);
    let log = dir.path().join("07-test.log");
    let (code, report) = run_test_groups(dir.path(), &step("sh"), &groups, &log, &[]);
    assert_eq!(code, 0);
    assert_eq!(report.failed, None);
    let words = report.words();
    assert_eq!(words.len(), 3, "{words:?}");
    for (word, group) in words.iter().zip(TEST_GROUPS) {
        assert!(word.starts_with(&format!("{group}_s=")), "{words:?}");
        let value = &word[group.len() + 3..];
        // A number followed by `s`, never all digits: the receipt reader of a landing batch takes
        // an all-digit word for a step's exit code.
        assert!(
            value
                .strip_suffix('s')
                .is_some_and(|n| n.parse::<u64>().is_ok()),
            "{word}"
        );
    }
    // A report with canned seconds prints them in order, and a stop adds its two words.
    let canned = GroupReport {
        seconds: vec![("scan", 12), ("fast", 340)],
        failed: Some("fast"),
        not_run: vec!["slow"],
    };
    assert_eq!(
        canned.words(),
        [
            "scan_s=12s",
            "fast_s=340s",
            "stopped_at=test_fast",
            "test_not_run=slow"
        ]
    );
}

#[test]
fn times_the_group_words_leave_a_full_pass_summary_a_receipt_of_a_full_run() {
    // `full_run_base` (landing batch receipt reuse) reads every all-digit word that is not a known
    // count as a step's exit code, so the group seconds must not be all digits. The line below is
    // the shape of a real summary (head and base as `moai check affected` writes them).
    let head = "210c54868ace799970de5ed34a54793ec9626cb4";
    let line = |words: &[String]| {
        format!(
            "check-affected base=53ac3baff2e4 head=210c54868ace targets=356 scans=listed:205 \
             test-threads=5 diff_check=0 fmt=0 test_tables=0 ledger=0 clippy=0 windows_clippy=0 \
             test=0 {} result=PASS\n",
            words.join(" ")
        )
    };
    let passing = GroupReport {
        seconds: vec![("scan", 8), ("fast", 1093), ("slow", 180)],
        failed: None,
        not_run: vec![],
    }
    .words();
    assert_eq!(
        full_run_base(&line(&passing), head),
        Ok("53ac3baff2e4".to_string())
    );
    // A run that stopped at a group carries `stopped_at=` and is refused as a stopped run, never as
    // a step that failed to exit 0 because of one of the new words.
    let stopped = GroupReport {
        seconds: vec![("scan", 8), ("fast", 12)],
        failed: Some("fast"),
        not_run: vec!["slow"],
    }
    .words();
    let why = full_run_base(&line(&stopped), head).unwrap_err();
    assert!(why.contains("stopped early"), "{why}");
}

#[test]
fn timeout_one_timeout_line_gives_one_word_and_a_log_without_gives_none() {
    let log = "\
        SLOW [>  1.000s] (───) nxprobe::work slow_hang
 TERMINATING [>  2.000s] (───) nxprobe::work slow_hang
     TIMEOUT [   2.003s] (1/1) nxprobe::work slow_hang
  stdout ───

    (test timed out)

────────────
     Summary [   2.004s] 1 test run: 0 passed, 1 timed out, 4 skipped
     TIMEOUT [   2.003s] (1/1) nxprobe::work slow_hang
";
    assert_eq!(timeout_words(log), ["timeout=slow_hang"]);
    let two = format!(
        "{log}     TIMEOUT [ 181.000s] (2/9) moai::card card_land_open_criteria::a_rerun\n"
    );
    assert_eq!(
        timeout_words(&two),
        [
            "timeout=slow_hang",
            "timeout=card_land_open_criteria::a_rerun"
        ]
    );
    let quiet = "        PASS [   0.079s] (    1/11102) moai agent_defs::tests::a\n        SLOW [> 60.000s] (───────────) moai::x y\n";
    assert!(timeout_words(quiet).is_empty());
    assert!(timeout_words("").is_empty());
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The repository's own profile file, read as TOML.
fn profile_file() -> toml_edit::DocumentMut {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".config/nextest.toml");
    fs::read_to_string(path).unwrap().parse().unwrap()
}

fn default_filter(doc: &toml_edit::DocumentMut, profile: &str) -> String {
    squash(
        doc["profile"][profile]["default-filter"]
            .as_str()
            .unwrap_or_else(|| panic!("profile {profile} has no default-filter")),
    )
}

#[test]
fn groups_the_three_profiles_are_one_partition_of_scan_fast_and_slow() {
    let doc = profile_file();
    let scan = default_filter(&doc, "scan");
    let fast = default_filter(&doc, "fast");
    let slow = default_filter(&doc, "slow");
    // The scan group names every binary the run starts for it, and its one `spec_cli` test.
    for b in SCAN_BINARIES {
        assert!(
            scan.contains(&format!("binary(={b})")),
            "scan filter lacks {b}"
        );
    }
    assert!(scan.contains("binary(=spec_cli) & test(=the_repository_specs_pass_check)"));
    // The fast group is everything that is neither scan nor slow.
    assert_eq!(fast, format!("not ( {scan} ) & not ( {slow} )"));
}

#[test]
fn groups_the_slow_filter_holds_every_test_of_the_recorded_list_and_carries_the_limit() {
    let doc = profile_file();
    let slow = default_filter(&doc, "slow");
    let list = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/selection-samples/slow-tests.txt"),
    )
    .unwrap();
    let mut n = 0;
    for line in list.lines().filter(|l| !l.trim().is_empty()) {
        let (binary, test) = line.split_once(' ').expect("binary id, a space, test name");
        assert!(slow.contains(&format!("binary_id(={binary})")), "{line}");
        assert!(slow.contains(&format!("test(={test})")), "{line}");
        n += 1;
    }
    assert!(n >= 55, "the recorded list shrank: {n}");

    // nextest refuses a filter that names a binary the workspace lacks, which would stop every
    // run: each binary of the slow list and of the scan filter is a real test file.
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let has_binary = |name: &str| {
        tests.join(format!("{name}.rs")).is_file() || tests.join(name).join("main.rs").is_file()
    };
    for line in list.lines().filter(|l| !l.trim().is_empty()) {
        let binary = line.split_once(' ').unwrap().0;
        let name = binary.strip_prefix("moai::").unwrap_or(binary);
        assert!(
            has_binary(name),
            "no tests/{name}.rs or tests/{name}/main.rs for {line}"
        );
    }
    for b in SCAN_BINARIES {
        assert!(has_binary(b), "no test file for the scan binary {b}");
    }

    // The override that gives them the limit has the same filter and 60 s x 3.
    let overrides = doc["profile"]["slow"]["overrides"]
        .as_array_of_tables()
        .expect("profile.slow.overrides");
    assert_eq!(overrides.len(), 1);
    let ov = overrides.get(0).unwrap();
    assert_eq!(squash(ov["filter"].as_str().unwrap()), slow);
    let limit = ov["slow-timeout"].as_inline_table().expect("slow-timeout");
    assert_eq!(limit.get("period").and_then(|v| v.as_str()), Some("60s"));
    assert_eq!(
        limit.get("terminate-after").and_then(|v| v.as_integer()),
        Some(3)
    );
}

/// The fast group has a time limit per test as well, so one test that hangs ends as a failure and
/// does not hold the whole landing check (C-854 criterion 6; a hung test held one for over an
/// hour on 2026-12-07). The limit is 60 s x 5, wider than the slow group's 60 s x 3 because the
/// slow list is the tests known to run long, and shorter than anything a quiet run needs.
#[test]
fn groups_the_fast_profile_ends_a_hung_test_after_five_minutes() {
    let doc = profile_file();
    let limit = doc["profile"]["fast"]["slow-timeout"]
        .as_inline_table()
        .expect("profile.fast has a slow-timeout");
    assert_eq!(limit.get("period").and_then(|v| v.as_str()), Some("60s"));
    assert_eq!(
        limit.get("terminate-after").and_then(|v| v.as_integer()),
        Some(5)
    );
    // The slow group keeps its own, shorter-period limit.
    let slow_terminate = doc["profile"]["slow"]["overrides"]
        .as_array_of_tables()
        .and_then(|o| o.get(0))
        .and_then(|ov| ov["slow-timeout"].as_inline_table())
        .and_then(|t| t.get("terminate-after"))
        .and_then(|v| v.as_integer());
    assert_eq!(slow_terminate, Some(3));
}

/// SPEC-20261208-rerun-runs-unrun-groups AC-4 (REQ-4): the summary of a run that ran a group the
/// earlier run never ran names it, once, in test-group order; a group that did not start (the
/// run stopped before it) and a rerun with nothing unrun carry no such word.
#[test]
fn the_summary_names_the_unrun_groups_a_rerun_ran() {
    let ran = |groups: &[&'static str], failed: Option<&'static str>| GroupReport {
        seconds: groups.iter().map(|g| (*g, 3)).collect(),
        failed,
        not_run: Vec::new(),
    };
    let all = ran(&["scan", "fast", "slow"], None);
    assert_eq!(
        rerun_unrun_word(&all, &["slow"]),
        Some("rerun_unrun=slow".to_string())
    );
    assert_eq!(
        rerun_unrun_word(&all, &["fast", "slow"]),
        Some("rerun_unrun=fast+slow".to_string())
    );
    assert_eq!(rerun_unrun_word(&all, &[]), None);
    // A group that failed did run.
    let failed = ran(&["scan", "fast", "slow"], Some("slow"));
    assert_eq!(
        rerun_unrun_word(&failed, &["slow"]),
        Some("rerun_unrun=slow".to_string())
    );
    // A group that did not start is no group the run ran.
    let stopped = ran(&["scan", "fast"], Some("fast"));
    assert_eq!(rerun_unrun_word(&stopped, &["slow"]), None);
    assert_eq!(
        rerun_unrun_word(&stopped, &["fast", "slow"]),
        Some("rerun_unrun=fast".to_string())
    );
}

/// REQ-1, REQ-3: a group of the unrun list takes the arguments of the plain selection, every
/// other group keeps its narrowed arguments, and the scan group is the same in both.
#[test]
fn a_group_the_earlier_run_never_ran_takes_the_plain_arguments() {
    let dir = tree(PROFILES);
    let narrowed = test_groups(dir.path(), &narrowed_step_args());
    let mut plain_args = narrowed_step_args();
    let at = plain_args.iter().position(|a| a == "-E").unwrap();
    plain_args[at + 1] = "binary(=card) | binary(=spec_cli)".to_string();
    let plain = test_groups(dir.path(), &plain_args);
    assert_ne!(narrowed[2].1, plain[2].1);

    let mixed = with_plain_groups(narrowed.clone(), &plain, &["slow"]);
    assert_eq!(mixed[0], narrowed[0]);
    assert_eq!(mixed[1], narrowed[1]);
    assert_eq!(mixed[2], plain[2]);

    let both = with_plain_groups(narrowed.clone(), &plain, &["fast", "slow"]);
    assert_eq!(both[1], plain[1]);
    assert_eq!(both[2], plain[2]);

    // Nothing unrun: the narrowed groups as they were. A step that has no groups stays without.
    assert_eq!(with_plain_groups(narrowed.clone(), &plain, &[]), narrowed);
    assert!(with_plain_groups(Vec::new(), &plain, &["slow"]).is_empty());
}
