//! C-946: the test step of `check affected` runs the tests most likely to fail first (the tests an
//! earlier run of the worktree failed or flaked, and the tests of the files the range changes),
//! stops there when one fails, and runs the rest after; the set of tests stays what it was, only
//! the order changes. None of these tests starts a real check run; one lists tests of a tiny
//! fixture crate with nextest to show that the two batches are the plain group.

#[path = "common/cargo.rs"]
mod scratch_cargo;

use moai_cli::card::ready_receipt::full_run_base;
use moai_cli::check_affected::{
    first_batch_word, first_filter_in, first_parts, test_groups, with_first_groups, GroupReport,
    TestFile, FIRST_GROUPS, SCAN_BINARIES, TEST_GROUPS,
};
// Only the tests that start `sh` use these.
#[cfg(unix)]
use moai_cli::check_affected::{run_test_groups, Step};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn s(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

const PROFILES: &str = "[profile.scan]\ndefault-filter = 'all()'\n\n[profile.fast]\ndefault-filter = 'all()'\n\n[profile.slow]\ndefault-filter = 'all()'\n";

/// A tree with the three group profiles and every scan binary as a test file.
fn tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::create_dir_all(p.join(".config")).unwrap();
    fs::write(p.join(".config/nextest.toml"), PROFILES).unwrap();
    fs::create_dir_all(p.join("tests")).unwrap();
    for b in SCAN_BINARIES {
        fs::write(p.join("tests").join(format!("{b}.rs")), "").unwrap();
    }
    dir
}

/// The arguments of a narrowed nextest test step, as the run builds them.
fn step_args() -> Vec<String> {
    s(&[
        "nextest",
        "run",
        "--locked",
        "--no-fail-fast",
        "-E",
        "kind(lib) | binary_id(=moai::a)",
        "--test",
        "a",
    ])
}

fn filters_of(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == "-E" {
            out.push(args[i + 1].clone());
        }
        i += 1;
    }
    out
}

fn names(groups: &[(&'static str, Vec<String>)]) -> Vec<&'static str> {
    groups.iter().map(|(n, _)| *n).collect()
}

// Criterion 1: the first batch runs before the rest and a failure in it stops the step.

/// The first batch sits after `scan` and before the rest of `fast` and `slow`, on the same
/// selection; the rest takes the first batch out and the first batch takes only it.
#[test]
fn the_first_batch_runs_after_scan_and_before_the_rest() {
    let dir = tree();
    let groups = test_groups(dir.path(), &step_args());
    assert_eq!(names(&groups), TEST_GROUPS);
    let first = "binary(=gamma) | (kind(lib) & test(/^alpha::/))";
    let ordered = with_first_groups(groups.clone(), first);
    assert_eq!(
        names(&ordered),
        ["scan", "first_fast", "first_slow", "fast", "slow"]
    );
    assert_eq!(FIRST_GROUPS, ["first_fast", "first_slow"]);
    let by = |n: &str| ordered.iter().find(|(g, _)| *g == n).unwrap().1.clone();
    let plain = |n: &str| groups.iter().find(|(g, _)| *g == n).unwrap().1.clone();
    // The scan group is untouched: it runs whole whatever the selection.
    assert_eq!(by("scan"), plain("scan"));
    for (batch, rest, profile) in [
        ("first_fast", "fast", "fast"),
        ("first_slow", "slow", "slow"),
    ] {
        let sel = "kind(lib) | binary_id(=moai::a)";
        assert_eq!(
            filters_of(&by(batch)),
            [format!("(({sel})) & ({first})")],
            "{batch}"
        );
        assert_eq!(
            filters_of(&by(rest)),
            [format!("(({sel})) & not ({first})")],
            "{rest}"
        );
        for n in [batch, rest] {
            let args = by(n);
            let at = args.iter().position(|a| a == "--profile").unwrap();
            assert_eq!(args[at + 1], profile, "{n}");
            assert!(args.contains(&"--no-fail-fast".to_string()), "{n}");
            assert!(args.contains(&"--test".to_string()), "{n}");
        }
    }
    // A selection that carries no filterset of its own gets exactly the one filter.
    let bare = s(&["nextest", "run", "--no-fail-fast", "--test", "a"]);
    let ordered = with_first_groups(test_groups(dir.path(), &bare), first);
    let fast = ordered.iter().find(|(g, _)| *g == "first_fast").unwrap();
    assert_eq!(filters_of(&fast.1), [format!("({first})")]);
    let rest = ordered.iter().find(|(g, _)| *g == "fast").unwrap();
    assert_eq!(filters_of(&rest.1), [format!("not ({first})")]);
}

/// Groups that are not exactly scan, fast and slow stay as they are (a tree without the profiles,
/// a `cargo test` step, and the narrowed runs have no first batch).
#[test]
fn a_step_without_the_three_groups_gets_no_first_batch() {
    let first = "binary(=gamma)";
    assert!(with_first_groups(Vec::new(), first).is_empty());
    let only: Vec<(&'static str, Vec<String>)> = vec![("fast", s(&["nextest", "run"]))];
    assert_eq!(with_first_groups(only.clone(), first), only);
}

/// A failure in the first batch ends the step: the later groups do not start, and the summary
/// words keep the group names the earlier-run reader knows (`fast`, `slow`).
#[cfg(unix)]
#[test]
fn a_failing_first_batch_stops_the_step_and_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let step = Step {
        label: "test".to_string(),
        program: "sh".to_string(),
        args: Vec::new(),
        heavy: false,
        env: Vec::new(),
        report: None,
    };
    let ok = |n: u32| {
        s(&[
            "-c",
            &format!("echo '     Summary [   0.100s] {n} tests run: {n} passed, 0 skipped'"),
        ])
    };
    let bad = s(&[
        "-c",
        "echo '        FAIL [   0.010s] (1/3) moai::a one'; \
         echo '     Summary [   0.100s] 3 tests run: 2 passed, 1 failed, 0 skipped'; exit 100",
    ]);
    let groups: Vec<(&'static str, Vec<String>)> = vec![
        ("scan", ok(4)),
        ("first_fast", bad),
        ("first_slow", ok(1)),
        ("fast", ok(50)),
        ("slow", ok(5)),
    ];
    let log = dir.path().join("07-test.log");
    let (code, report) = run_test_groups(dir.path(), &step, &groups, &log, &[]);
    assert_eq!(code, 100);
    assert_eq!(report.failed, Some("first_fast"));
    assert_eq!(report.not_run, ["first_slow", "fast", "slow"]);
    let text = fs::read_to_string(&log).unwrap();
    assert!(text.contains("== group first_fast"), "{text}");
    assert!(!text.contains("== group first_slow"), "{text}");
    assert!(!text.contains("== group fast"), "{text}");
    let words = report.words();
    assert!(
        words.contains(&"stopped_at=test_fast".to_string()),
        "{words:?}"
    );
    assert!(
        words.contains(&"test_not_run=fast+slow".to_string()),
        "{words:?}"
    );
    // Criterion 3: the one word of the first batch.
    assert_eq!(
        first_batch_word(&text, &report).as_deref(),
        Some("first=3tests:fail")
    );
}

/// When the first batch passes, the rest runs, and the first batch is told as a count and a pass.
#[cfg(unix)]
#[test]
fn a_passing_first_batch_is_a_count_and_a_pass() {
    let dir = tempfile::tempdir().unwrap();
    let step = Step {
        label: "test".to_string(),
        program: "sh".to_string(),
        args: Vec::new(),
        heavy: false,
        env: Vec::new(),
        report: None,
    };
    let ok = |n: u32| {
        s(&[
            "-c",
            &format!("echo '     Summary [   0.100s] {n} tests run: {n} passed, 0 skipped'"),
        ])
    };
    let groups: Vec<(&'static str, Vec<String>)> = vec![
        ("scan", ok(4)),
        ("first_fast", ok(3)),
        ("first_slow", ok(1)),
        ("fast", ok(50)),
        ("slow", ok(5)),
    ];
    let log = dir.path().join("07-test.log");
    let (code, report) = run_test_groups(dir.path(), &step, &groups, &log, &[]);
    assert_eq!(code, 0);
    assert_eq!(report.failed, None);
    let text = fs::read_to_string(&log).unwrap();
    assert_eq!(
        first_batch_word(&text, &report).as_deref(),
        Some("first=4tests:pass")
    );
    // The words of the groups that ran, in order; a pass has no stop word.
    let words = report.words();
    assert_eq!(
        words
            .iter()
            .map(|w| w.split('=').next().unwrap())
            .collect::<Vec<_>>(),
        ["scan_s", "first_fast_s", "first_slow_s", "fast_s", "slow_s"]
    );
}

/// A run without a first batch has no first word, and its words are what they were.
#[test]
fn a_run_without_a_first_batch_says_nothing_and_keeps_its_words() {
    let report = GroupReport {
        seconds: vec![("scan", 20), ("fast", 120)],
        failed: Some("fast"),
        not_run: vec!["slow"],
    };
    assert_eq!(first_batch_word("anything", &report), None);
    assert_eq!(
        report.words(),
        [
            "scan_s=20s",
            "fast_s=120s",
            "stopped_at=test_fast",
            "test_not_run=slow"
        ]
    );
    let scan = GroupReport {
        seconds: vec![("scan", 3)],
        failed: Some("scan"),
        not_run: vec!["fast", "slow"],
    };
    assert_eq!(
        scan.words(),
        [
            "scan_s=3s",
            "stopped_at=test_scan",
            "test_not_run=fast+slow"
        ]
    );
}

/// A failure in the second first-batch group: the word names `slow`, and `fast` never started.
#[test]
fn a_failure_in_the_second_first_group_names_slow_and_leaves_fast_unstarted() {
    let report = GroupReport {
        seconds: vec![("scan", 3), ("first_fast", 4), ("first_slow", 9)],
        failed: Some("first_slow"),
        not_run: vec!["fast", "slow"],
    };
    let words = report.words();
    assert!(
        words.contains(&"stopped_at=test_slow".to_string()),
        "{words:?}"
    );
    assert!(
        words.contains(&"test_not_run=fast+slow".to_string()),
        "{words:?}"
    );
}

// Criterion 3 and the receipt: the summary words of the first batch break no reader.

/// The first word and the seconds of the first groups carry no all-digit value, so a passed run
/// that has them is still a receipt (`full_run_base` reads every all-digit word as an exit code).
#[test]
fn the_first_batch_words_keep_a_passed_run_a_receipt() {
    const HEAD: &str = "bbbbbbbbbbbb0000000000000000000000000000";
    let line = format!(
        "check-affected base=aaaaaaaaaaaa head={} targets=3 scans=listed:2 test-threads=4 \
         diff_check=0 fmt=0 ledger=0 clippy=0 test=0 scan_s=3s first_fast_s=4s first_slow_s=1s \
         fast_s=9s slow_s=2s first=7tests:pass result=PASS",
        &HEAD[..12]
    );
    assert_eq!(full_run_base(&line, HEAD), Ok("aaaaaaaaaaaa".to_string()));
}

// Criterion 1 and 4: what goes in the first batch, and where it is read from.

fn test_file(name: &str, area: Option<&str>) -> TestFile {
    TestFile {
        name: name.to_string(),
        area: area.map(str::to_string),
        ..TestFile::default()
    }
}

/// The tests a range changes: an own target and a module of an area crate; a changed source
/// file, a helper or any other file adds nothing (the card names test files).
#[test]
fn the_changed_test_files_of_the_range_are_first() {
    let tests = vec![
        test_file("gamma", None),
        test_file("card_land_cli", Some("card")),
    ];
    let changed = s(&[
        "tests/gamma.rs",
        "tests/card/card_land_cli.rs",
        "tests/card/main.rs",
        "src/hook_guards.rs",
        "src/card/land/batch.rs",
        "src/card/mod.rs",
        "src/main.rs",
        "src/lib.rs",
        "tests/common/spawn.rs",
        "README.md",
        "src/odd name.rs",
    ]);
    let parts = first_parts(&[], &changed, &tests);
    let want: BTreeSet<String> = [
        "binary(=gamma)",
        "(binary(=card) & test(/^card_land_cli::/))",
        "binary(=card)",
    ]
    .iter()
    .map(|p| p.to_string())
    .collect();
    assert_eq!(
        parts.iter().cloned().collect::<BTreeSet<_>>(),
        want,
        "{parts:?}"
    );
    assert_eq!(parts.len(), want.len(), "no part twice: {parts:?}");
}

/// The tests an earlier run failed are first, by binary id and exact name; a name that is not
/// plain text (a shell or filterset character) is left out.
#[test]
fn the_failed_tests_of_an_earlier_run_are_first() {
    let failed = vec![
        (
            "moai::hooks_cli".to_string(),
            "force_push_decisions".to_string(),
        ),
        (
            "moai-cli::bin/moai".to_string(),
            "mod::tests::one".to_string(),
        ),
        ("moai::x".to_string(), "bad name)".to_string()),
        ("moai::y)".to_string(), "fine".to_string()),
    ];
    let parts = first_parts(&failed, &[], &[]);
    assert_eq!(
        parts,
        [
            "(binary_id(=moai::hooks_cli) & test(=force_push_decisions))",
            "(binary_id(=moai-cli::bin/moai) & test(=mod::tests::one))",
        ]
    );
}

/// A worktree that has a failed check folder and a flaky ledger: the first batch reads the failed
/// test of the newest failed folder and the ledger names, skips a passed folder, and writes
/// nothing (no new state file, criterion 4).
#[test]
fn the_first_batch_reads_the_check_folders_and_the_flaky_ledger_and_writes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("target");
    let failed = target.join("check-affected-aaaaaaaaaaaa");
    let passed = target.join("check-affected-bbbbbbbbbbbb");
    let aside = target.join("check-affected-cccccccccccc.run-1");
    for f in [&failed, &passed, &aside] {
        fs::create_dir_all(f).unwrap();
    }
    fs::write(
        failed.join("summary.txt"),
        "check-affected base=a head=b test=100 result=FAIL\n",
    )
    .unwrap();
    fs::write(
        failed.join("04-test.log"),
        "        FAIL [   0.020s] (1/9) moai::hooks_cli safe_force_push_bypass_mode\n\
         \x20    Summary [   1.000s] 9 tests run: 8 passed, 1 failed, 0 skipped\n",
    )
    .unwrap();
    fs::write(
        passed.join("summary.txt"),
        "check-affected base=a head=b test=0 result=PASS\n",
    )
    .unwrap();
    fs::write(
        passed.join("04-test.log"),
        "        FAIL [   0.020s] (1/9) moai::never_listed passed_run_failure\n",
    )
    .unwrap();
    fs::write(
        aside.join("summary.txt"),
        "check-affected base=a head=b test=100 result=FAIL\n",
    )
    .unwrap();
    fs::write(
        aside.join("02-test.log"),
        "        FAIL [   0.020s] (1/2) moai::home_cli a_failed_one\n",
    )
    .unwrap();
    // The ledger of the project: one row per flaky name, as the run writes them.
    let ledger = moai_cli::check_flaky::ledger_path(root.path());
    fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    fs::write(
        &ledger,
        "{\"name\":\"moai::card flaky_one\",\"time\":\"2026-12-10T00:00:00Z\",\"head\":\"x\",\"folder\":\"f\"}\n\
         {\"name\":\"moai::card flaky_one\",\"time\":\"2026-12-10T01:00:00Z\",\"head\":\"y\",\"folder\":\"f\"}\n",
    )
    .unwrap();
    let before = tree_listing(root.path());
    let out = target.join("check-affected-dddddddddddd");
    let filter = first_filter_in(&out, root.path(), &s(&["tests/gamma.rs"]), &[]).unwrap();
    assert!(
        filter.contains("(binary_id(=moai::hooks_cli) & test(=safe_force_push_bypass_mode))"),
        "{filter}"
    );
    assert!(
        filter.contains("(binary_id(=moai::home_cli) & test(=a_failed_one))"),
        "{filter}"
    );
    assert!(
        filter.contains("(binary_id(=moai::card) & test(=flaky_one))"),
        "{filter}"
    );
    assert!(filter.contains("binary(=gamma)"), "{filter}");
    assert!(!filter.contains("never_listed"), "{filter}");
    assert_eq!(tree_listing(root.path()), before, "nothing is written");
    // Nothing to put first: no filter at all.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(
        first_filter_in(
            &empty.path().join("target/check-affected-x"),
            empty.path(),
            &[],
            &[]
        ),
        None
    );
}

fn tree_listing(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            let meta = fs::symlink_metadata(&p).unwrap();
            out.push(format!(
                "{} {}",
                p.strip_prefix(root).unwrap().display(),
                meta.len()
            ));
            if meta.is_dir() {
                stack.push(p);
            }
        }
    }
    out.sort();
    out
}

// Criterion 2: the two batches are the plain group.

/// The tests nextest lists for one group's arguments (`cargo nextest list` with the group's
/// profile and filtersets), as `binary-id test-name` lines.
fn listed(dir: &Path, args: &[String]) -> BTreeSet<String> {
    let mut cmd = scratch_cargo::cargo_at(scratch_cargo::cargo_path());
    cmd.current_dir(dir).args([
        "nextest",
        "list",
        "--offline",
        "--message-format",
        "oneline",
    ]);
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == "--profile" || args[i] == "-E" {
            cmd.arg(&args[i]).arg(&args[i + 1]);
            i += 2;
        } else {
            i += 1;
        }
    }
    // The fixture is its own crate: it builds into its own folder, not the outer run's.
    cmd.env_remove("CARGO_TARGET_DIR");
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "cargo nextest list failed: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| l.contains(' '))
        .map(str::to_string)
        .collect()
}

/// A fixture crate with unit tests in two modules and one integration target: for each of fast
/// and slow, the first batch and the rest hold no test twice and together are the plain group.
#[test]
fn the_first_batch_and_the_rest_are_the_plain_group() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::create_dir_all(p.join("src")).unwrap();
    fs::create_dir_all(p.join("tests")).unwrap();
    fs::create_dir_all(p.join(".config")).unwrap();
    fs::write(
        p.join("Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[lib]\npath = \"src/lib.rs\"\n",
    )
    .unwrap();
    fs::write(
        p.join("src/lib.rs"),
        "#[cfg(test)]\nmod alpha {\n    #[test]\n    fn one() {}\n    #[test]\n    fn two() {}\n}\n#[cfg(test)]\nmod beta {\n    #[test]\n    fn three() {}\n    #[test]\n    fn four() {}\n}\n",
    )
    .unwrap();
    fs::write(p.join("tests/gamma.rs"), "#[test]\nfn five() {}\n").unwrap();
    fs::write(p.join(".config/nextest.toml"), PROFILES).unwrap();
    let args = s(&["nextest", "run", "--no-fail-fast", "-E", "all()"]);
    let groups = test_groups(p, &args);
    assert_eq!(names(&groups), TEST_GROUPS);
    let first = "binary(=gamma) | (kind(lib) & test(/^alpha::/)) | (kind(lib) & test(=beta::four))";
    let ordered = with_first_groups(groups.clone(), first);
    let by = |n: &str| ordered.iter().find(|(g, _)| *g == n).unwrap().1.clone();
    let plain = |n: &str| groups.iter().find(|(g, _)| *g == n).unwrap().1.clone();
    for (batch, rest, group) in [
        ("first_fast", "fast", "fast"),
        ("first_slow", "slow", "slow"),
    ] {
        let whole = listed(p, &plain(group));
        let (head, tail) = (listed(p, &by(batch)), listed(p, &by(rest)));
        assert_eq!(whole.len(), 5, "{whole:?}");
        assert!(head.is_disjoint(&tail), "{head:?} {tail:?}");
        let union: BTreeSet<String> = head.union(&tail).cloned().collect();
        assert_eq!(union, whole, "{batch} + {rest}");
        let one_of = |n: &str| head.iter().any(|l| l.ends_with(n));
        assert!(
            one_of("alpha::one") && one_of("alpha::two") && one_of("beta::four") && one_of("five")
        );
        assert_eq!(head.len(), 4, "{head:?}");
        assert_eq!(tail.len(), 1, "{tail:?}");
    }
}
