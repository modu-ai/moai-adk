//! SPEC-20261206-test-split REQ-7 to REQ-9: today's `check affected --card` selection omits no test
//! on the fixed sample ranges and on the recorded past failures. The scan group always runs
//! whole (D-5), so a failing scan test counts as selected. A range that no longer exists in this
//! clone is counted as `unreplayed` in the output and is never reported as replayed.
//! The tests read `tests/fixtures/selection-samples/` and run `check affected --list`, which
//! reads the repository and writes nothing.

mod common;

use moai_cli::check_affected::SCAN_BINARIES;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

const BIN: &str = crate::common::MOAI_BIN;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn rows(file: &str) -> Vec<Vec<String>> {
    let path = root().join("tests/fixtures/selection-samples").join(file);
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect()
}

/// What `check affected --card --list <base>..<head>` selects: the `--test` targets of its test
/// step and the module names of `rust_targets`, plus whether the step runs the library tests.
/// `None` when the range cannot be listed (a commit this clone does not have).
struct Selected {
    targets: BTreeSet<String>,
    lib: bool,
}

/// One `check affected --list` answer of a range, asked for the card set or for the wide set.
fn list(range: &str, card: bool) -> Option<Value> {
    // The listing reads the repository and writes nothing, but a test never runs the binary on the
    // real HOME: it gets a temporary one.
    let home = crate::common::home::TempHome::new();
    let mut args = vec!["check", "affected", "--list"];
    if card {
        args.push("--card");
    }
    args.push(range);
    let out = Command::new(BIN)
        .args(args)
        .current_dir(root())
        .env("HOME", home.path())
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .output()
        .unwrap();
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

fn select(base: &str, head: &str) -> Option<Selected> {
    let range = format!("{base}..{head}");
    let mut answer = list(&range, true)?;
    // SPEC-20261207-lean-checks-auto-landing REQ-2: a range with a path the card set cannot
    // narrow (a floor path, a dependency) keeps the card set and defers that path to the
    // landing's wide check, so the failing test must be in the wide set of the same range.
    if !answer["result"]["card_wide"].is_null() {
        answer = list(&range, false)?;
    }
    let result = &answer["result"];
    let mut targets: BTreeSet<String> = result["rust_targets"]
        .as_array()?
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let mut lib = false;
    for step in result["steps"].as_array()? {
        if step["label"] != "test" {
            continue;
        }
        let words: Vec<&str> = step["command"]
            .as_array()?
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        lib = words.contains(&"--lib");
        for pair in words.windows(2) {
            if pair[0] == "--test" {
                targets.insert(pair[1].to_string());
            }
        }
    }
    Some(Selected { targets, lib })
}

/// A replay that replayed no range proves no omission: it is an error that names how many ranges it
/// could not replay (SPEC-20261206-test-split AC-6). A clone that lacks the commits of every range
/// (a shallow clone, a remote run) fails here instead of passing on an empty loop.
fn replayed_some(kind: &str, replayed: usize, unreplayed: usize) -> Result<(), String> {
    if replayed == 0 {
        return Err(format!(
            "{kind}: no range could be replayed ({unreplayed} unreplayed); a replay of nothing \
             proves no omission"
        ));
    }
    Ok(())
}

/// The expected targets that a selection lacks, each named with its sample. The scan group runs
/// whole whatever the selection, so its binaries are never missing.
fn missing(sample: &str, selected: &BTreeSet<String>, expected: &[String]) -> Vec<String> {
    expected
        .iter()
        .filter(|t| !selected.contains(*t) && !SCAN_BINARIES.contains(&t.as_str()))
        .map(|t| format!("{sample}: the selection lacks {t}"))
        .collect()
}

#[test]
fn samples_the_fixed_ranges_select_every_target_of_their_expectation() {
    let mut replayed = 0;
    let mut unreplayed = 0;
    for row in rows("samples.tsv") {
        let (name, base, head) = (&row[0], &row[1], &row[2]);
        let expected: Vec<String> = row
            .get(3)
            .map(|s| {
                s.split(',')
                    .filter(|t| !t.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        match select(base, head) {
            None => unreplayed += 1,
            Some(s) => {
                replayed += 1;
                let lacking = missing(name, &s.targets, &expected);
                assert!(lacking.is_empty(), "{lacking:#?}");
            }
        }
    }
    eprintln!("samples replayed={replayed} unreplayed={unreplayed}");
    replayed_some("samples", replayed, unreplayed).unwrap();
}

/// SPEC-20261213-common-word-cap AC-2 (REQ-1): a test added to the tree that calls `heavy_slot`
/// takes its readers past the cap; the `ordinary_code` sample still selects every target of its
/// expectation. The added tests exist in memory only.
#[test]
fn samples_an_eleventh_reader_keeps_the_ordinary_code_sample_whole() {
    use moai_cli::check_affected::{choose, read_facts, Pick, TestFile};
    let row = rows("samples.tsv")
        .into_iter()
        .find(|r| r[0] == "ordinary_code")
        .unwrap();
    let (name, base, head) = (&row[0], &row[1], &row[2]);
    let expected: Vec<String> = row[3].split(',').map(str::to_string).collect();
    let facts = read_facts(root(), &format!("{base}..{head}"))
        .expect("the sample's commits are in this clone");
    let mut tests = facts.tests.clone();
    // One reader takes today's tree over the cap; more are added only when the tree holds fewer
    // readers, so the sample never passes for want of them.
    for n in 0..=10 {
        tests.push(TestFile {
            name: format!("added_reader_{n}"),
            text: "use moai_cli::heavy_slot;\n".to_string(),
            ..TestFile::default()
        });
        let chosen = choose(
            Pick::Card,
            &facts.changed,
            &tests,
            facts.scan_list.as_deref(),
            facts.areas_text.as_deref(),
            std::env::consts::OS,
        );
        let (wide, over_cap) = chosen.card.as_ref().expect("a card request");
        if !over_cap.iter().any(|w| w == "heavy_slot") {
            continue;
        }
        assert!(wide.is_none(), "{wide:?}");
        let lacking = missing(name, &chosen.selection.rust, &expected);
        assert!(lacking.is_empty(), "{lacking:#?}");
        return;
    }
    panic!("`heavy_slot` never passed the cap: the sample proves nothing");
}

#[test]
fn samples_a_replay_of_no_range_fails_and_names_how_many_it_could_not_replay() {
    let err = replayed_some("past failures", 0, 24).unwrap_err();
    assert!(
        err.contains("past failures") && err.contains("24 unreplayed"),
        "{err}"
    );
    // One replayed range is enough to judge; the rest stay counted as unreplayed.
    assert_eq!(replayed_some("samples", 1, 3), Ok(()));
}

#[test]
fn samples_a_target_dropped_from_the_selection_is_named_with_its_sample() {
    let selected: BTreeSet<String> = ["card".to_string(), "card_land_sync_cli".to_string()].into();
    let expected = vec![
        "card_land_sync_cli".to_string(),
        "card_leader_release_cli".to_string(),
    ];
    assert_eq!(
        missing("shared_function", &selected, &expected),
        ["shared_function: the selection lacks card_leader_release_cli"]
    );
    // A scan binary is never missing, whatever the selection holds.
    let scan = vec![SCAN_BINARIES[0].to_string()];
    assert!(missing("docs_only", &BTreeSet::new(), &scan).is_empty());
}

#[test]
fn samples_the_committed_expectations_name_every_kind_of_sample() {
    let names: BTreeSet<String> = rows("samples.tsv")
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    for kind in [
        "docs_only",
        "ordinary_code",
        "shared_rule",
        "shared_function",
    ] {
        assert!(names.contains(kind), "samples.tsv lacks the sample {kind}");
    }
    // The shared-function sample is the pair that a narrowed check once missed.
    let row = rows("samples.tsv")
        .into_iter()
        .find(|r| r[0] == "shared_function")
        .unwrap();
    assert!(row[3].contains("card_land_sync_cli") && row[3].contains("card_leader_release_cli"));
}

#[test]
fn past_failures_every_replayable_range_selects_the_failing_test() {
    let mut by_range: BTreeMap<(String, String), Vec<(String, String)>> = BTreeMap::new();
    for row in rows("past-failures.tsv") {
        by_range
            .entry((row[0].clone(), row[1].clone()))
            .or_default()
            .push((row[2].clone(), row[3].clone()));
    }
    // Each range is one `check affected --list` of several seconds; run a few at a time.
    let ranges: Vec<_> = by_range.iter().collect();
    let mut selections: Vec<Option<Selected>> = Vec::new();
    for chunk in ranges.chunks(12) {
        std::thread::scope(|scope| {
            let running: Vec<_> = chunk
                .iter()
                .map(|((base, head), _)| scope.spawn(move || select(base, head)))
                .collect();
            selections.extend(running.into_iter().map(|h| h.join().unwrap()));
        });
    }
    let (mut replayed, mut unreplayed, mut tests) = (0, 0, 0);
    let mut lacking = Vec::new();
    for (((base, head), failures), selection) in ranges.iter().zip(selections) {
        let Some(s) = selection else {
            unreplayed += 1;
            continue;
        };
        replayed += 1;
        for (binary, test) in failures.iter() {
            tests += 1;
            let selected = if binary == "lib" {
                s.lib
            } else {
                s.targets.contains(binary) || SCAN_BINARIES.contains(&binary.as_str())
            };
            if !selected {
                lacking.push(format!("{base}..{head}: {binary} {test}"));
            }
        }
    }
    eprintln!("past failures: ranges replayed={replayed} unreplayed={unreplayed} tests={tests}");
    replayed_some("past failures", replayed, unreplayed).unwrap();
    assert!(
        lacking.is_empty(),
        "the selection omitted failing tests: {lacking:#?}"
    );
}
