//! SPEC-20261126-affected-card-readers: `check affected` also picks the tests that read a changed
//! source module in a way the name and path rules miss: a grouped `use` in a test whose name
//! carries the file's word, and a file word with an underscore held as a string literal. The rules
//! only add targets. Temporary git repositories, and the checked-in test files for one test.
mod common;
use common::git::{git, git_ok};
use moai_cli::check_affected::{choose, read_facts, Pick};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;

/// The area table of the fixture: `prop` is in another area than `card` and `ledger`.
const AREAS: &str = "[areas]\ncard = [\"card\", \"ledger\", \"ledgers\"]\nrepo = [\"prop\"]\nspec = [\"spec\", \"check\"]\nupdate = [\"update\"]\n\n[solo]\nfiles = []\n";

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A repository with an area table, the given test files in its base commit, and one commit on top
/// that changes the source files `changed`.
struct Fixture {
    dir: tempfile::TempDir,
    range: String,
}

impl Fixture {
    fn new(tests: &[(String, String)], changed: &[&str]) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        put(p, "notes.txt", "x\n");
        put(p, "tests/areas.toml", AREAS);
        for (name, text) in tests {
            put(p, &format!("tests/{name}.rs"), text);
        }
        for src in changed {
            put(p, src, "// a\n");
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        for src in changed {
            put(p, src, "// b\n");
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        Fixture {
            dir,
            range: format!("{base}..{head}"),
        }
    }

    /// The `result` of `check affected <range> --list` with `extra` flags.
    fn list(&self, extra: &[&str]) -> Value {
        let out = Command::new(BIN)
            .args(["check", "affected", &self.range, "--list", "--dir"])
            .arg(self.dir.path())
            .args(extra)
            .env_remove("MOAI_HOME")
            .env_remove("CARGO_TARGET_DIR")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let v: Value = serde_json::from_str(&text)
            .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
        assert_eq!(v["ok"], Value::Bool(true), "{v}");
        v["result"].clone()
    }
}

fn targets(answer: &Value) -> Vec<String> {
    answer["rust_targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// The reasons the card answer gives for `path`.
fn reasons(answer: &Value, path: &str) -> Vec<String> {
    answer["card_picks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["path"] == path)
        .flat_map(|p| p["by"].as_array().unwrap())
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn file(name: &str, text: &str) -> (String, String) {
    (name.to_string(), text.to_string())
}

/// A test that holds `word` as a string literal and imports no module.
fn holds(name: &str, word: &str) -> (String, String) {
    file(name, &format!("fn main() {{ let _ = [\"{word}\"]; }}\n"))
}

/// Twelve tests outside the `card` area that name the reservation module in one piece, so more
/// than ten targets reach it, and the two tests of the `card` area.
fn common_module_readers() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = (0..12)
        .map(|n| {
            file(
                &format!("update_leases_{n}"),
                "use moai_cli::ledgers::reservation::lease;\nfn main() { lease(); }\n",
            )
        })
        .collect();
    out.push(file("card_base_cli", "fn main() {}\n"));
    out.push(file("ledger_base", "fn main() {}\n"));
    out
}

#[test]
fn a_changed_module_selects_the_test_that_reads_its_answer_key() {
    // A path of the audit floor: the card run keeps the card set, which holds the reader too
    // (SPEC-20261207-lean-checks-auto-landing REQ-2 defers the wide check to the landing).
    let fx = Fixture::new(
        &[holds("update_end_to_end_cli", "state_root")],
        &["src/state_root.rs"],
    );
    let card = fx.list(&["--card"]);
    assert_eq!(card["selection"], "card", "{card}");
    assert_eq!(card["card_wide"]["reason"], "audit floor", "{card}");
    for answer in [card, fx.list(&[]), fx.list(&["--lane"])] {
        assert!(
            targets(&answer).contains(&"update_end_to_end_cli".to_string()),
            "{answer}"
        );
    }
    // An ordinary path takes the card set: the reader joins it and the path says why.
    let fx = Fixture::new(
        &[
            holds("update_pipeline_key_cli", "check_pipeline"),
            file("spec_base_cli", "fn main() {}\n"),
        ],
        &["src/check_pipeline.rs"],
    );
    let card = fx.list(&["--card"]);
    assert_eq!(card["selection"], "card", "{card}");
    assert!(card["card_wide"].is_null(), "{card}");
    assert!(
        reasons(&card, "src/check_pipeline.rs").contains(&"module:check_pipeline".to_string()),
        "{card}"
    );
    for answer in [card, fx.list(&[]), fx.list(&["--lane"])] {
        assert!(
            targets(&answer).contains(&"update_pipeline_key_cli".to_string()),
            "{answer}"
        );
    }
}

#[test]
fn a_grouped_import_of_a_common_module_is_selected() {
    let mut tests = common_module_readers();
    tests.push(file(
        "prop_reservation",
        "use moai_cli::ledgers::{reservation, workflow};\nfn main() {}\n",
    ));
    tests.push(file(
        "prop_reservation_lines",
        "use moai_cli::ledgers::{\n    // the leases, and their ends\n    reservation,\n    workflow,\n};\nfn main() {}\n",
    ));
    tests.push(file(
        "prop_reservation_nested",
        "use moai_cli::{card, ledgers::{self, reservation}};\nfn main() {}\n",
    ));
    let fx = Fixture::new(&tests, &["src/ledgers/reservation.rs"]);
    let card = fx.list(&["--card"]);
    assert_eq!(card["selection"], "card", "{card}");
    assert!(card["card_wide"].is_null(), "{card}");
    for answer in [card.clone(), fx.list(&[]), fx.list(&["--lane"])] {
        let got = targets(&answer);
        for want in [
            "prop_reservation",
            "prop_reservation_lines",
            "prop_reservation_nested",
        ] {
            assert!(got.contains(&want.to_string()), "{want}: {answer}");
        }
    }
    // Every contiguous reader is outside the card area, so the word names only the new picks.
    assert!(
        reasons(&card, "src/ledgers/reservation.rs")
            .contains(&"module:ledgers_reservation".to_string()),
        "{card}"
    );
}

#[test]
fn a_look_alike_name_or_literal_adds_nothing() {
    // The grouped rule asks for the file's word in the name and for the module path.
    let mut tests = common_module_readers();
    for (name, text) in [
        ("prop_reservation_name_only", "fn main() {}\n"),
        (
            "prop_other",
            "use moai_cli::ledgers::{reservation, workflow};\nfn main() {}\n",
        ),
        (
            "prop_reservation_other_item",
            "use moai_cli::ledgers::{reservations, workflow};\nfn main() {}\n",
        ),
        (
            "prop_reservation_other_parent",
            "use other::subledger::{reservation};\nfn main() {}\n",
        ),
        (
            "prop_literals",
            "fn main() { let _ = [\"reservation\", \"ledgers_reservation\"]; }\n",
        ),
    ] {
        tests.push(file(name, text));
    }
    let fx = Fixture::new(&tests, &["src/ledgers/reservation.rs"]);
    // More than ten targets name the folder `moai_cli::ledgers`, so `--card` adds every one of
    // them (SPEC-20261213-common-word-cap REQ-4); these two look-alikes name that folder.
    let by_folder = ["prop_other", "prop_reservation_other_item"];
    for extra in [&["--card"][..], &[], &["--lane"]] {
        let answer = fx.list(extra);
        let got = targets(&answer);
        let card = extra == ["--card"];
        assert!(
            !got.iter()
                .any(|t| t.starts_with("prop_") && !(card && by_folder.contains(&t.as_str()))),
            "{answer}"
        );
        if card {
            assert!(
                by_folder
                    .iter()
                    .all(|t| got.iter().any(|g| g.as_str() == *t)),
                "{answer}"
            );
        }
    }
    // A literal counts only as the whole word of a file name with an underscore.
    let fx = Fixture::new(
        &[
            holds("update_plural_cli", "state_roots"),
            holds("update_prefixed_cli", "my_state_root"),
        ],
        &["src/state_root.rs"],
    );
    for extra in [&["--card"][..], &[], &["--lane"]] {
        let answer = fx.list(extra);
        assert!(targets(&answer).is_empty(), "{answer}");
    }
    let fx = Fixture::new(
        &[holds("update_one_word_cli", "lonely")],
        &["src/lonely.rs"],
    );
    for extra in [&["--card"][..], &[], &["--lane"]] {
        let answer = fx.list(extra);
        assert!(targets(&answer).is_empty(), "{answer}");
    }
}

#[test]
fn the_two_missed_tests_of_this_repository_are_selected() {
    let facts = read_facts(Path::new(env!("CARGO_MANIFEST_DIR")), "HEAD..HEAD").unwrap();
    // No scan list and no host: only the rules that read the test files pick.
    let pick = |pick: Pick, path: &str| {
        choose(
            pick,
            &[path.to_string()],
            &facts.tests,
            None,
            facts.areas_text.as_deref(),
            "none",
        )
    };
    let full = pick(Pick::Full, "src/state_root.rs");
    assert!(full.selection.rust.contains("update_end_to_end_cli"));
    let card = pick(Pick::Card, "src/ledger/reservation.rs");
    assert_eq!(card.pick, Pick::Card);
    assert!(card.selection.rust.contains("prop_reservation"));
    let full = pick(Pick::Full, "src/ledger/reservation.rs");
    assert!(full.selection.rust.contains("prop_reservation"));
}

// The rules below only add targets: the scan that reads every skill and test file, and the
// targets the SPEC of the range names on its `verify:` lines.

const SPEC_ID: &str = "SPEC-20261202-fixture";

/// The path of a fixture SPEC inside the project.
fn spec_path(id: &str) -> String {
    format!("{}/{id}/spec.md", moai_cli::spec_doc::SPECS_DIR)
}

/// A SPEC text whose acceptance list has one criterion per entry of `lines`.
fn spec_text(lines: &[&str]) -> String {
    let mut text = format!("# {SPEC_ID}\n\n## Acceptance\n\n");
    for (n, line) in lines.iter().enumerate() {
        text.push_str(&format!("- AC-{} (REQ-1): some text. · {line}\n", n + 1));
    }
    text
}

/// A test target of the fixture: `tests/<name>.rs`, read for nothing.
fn target(name: &str) -> (String, String) {
    file(&format!("tests/{name}.rs"), "fn main() {}\n")
}

/// The base of a SPEC fixture: one source file whose only reader is `other_cli`, and three
/// targets that nothing but a SPEC line reaches.
fn spec_base() -> Vec<(String, String)> {
    vec![
        file("src/other.rs", "// a\n"),
        target("other_cli"),
        target("alpha_cli"),
        target("beta_cli"),
        target("gamma_cli"),
    ]
}

/// The change of a SPEC fixture that no rule but the module name reads.
fn other_changed() -> (String, String) {
    file("src/other.rs", "// b\n")
}

/// A repository like [`Fixture::new`]: the files `base` in the base commit, then one commit that
/// adds or replaces the files `change`; `trailer` is the last paragraph of that commit's message.
fn build(base: &[(String, String)], change: &[(String, String)], trailer: Option<&str>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git_ok(p, &["init", "-q", "-b", "main"]);
    git_ok(p, &["config", "user.email", "t@example.invalid"]);
    git_ok(p, &["config", "user.name", "t"]);
    put(p, "notes.txt", "x\n");
    put(p, "tests/areas.toml", AREAS);
    for (rel, text) in base {
        put(p, rel, text);
    }
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "base"]);
    let from = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    for (rel, text) in change {
        put(p, rel, text);
    }
    git_ok(p, &["add", "-A"]);
    match trailer {
        Some(t) => git_ok(p, &["commit", "-q", "-m", "change", "-m", t]),
        None => git_ok(p, &["commit", "-q", "-m", "change"]),
    }
    let to = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    Fixture {
        dir,
        range: format!("{from}..{to}"),
    }
}

/// The SPEC fixture: the change also writes a SPEC whose criteria are `lines`.
fn with_spec(lines: &[&str]) -> Fixture {
    build(
        &spec_base(),
        &[
            other_changed(),
            file(&spec_path(SPEC_ID), &spec_text(lines)),
        ],
        None,
    )
}

/// The same fixture with no SPEC in the change.
fn without_spec() -> Fixture {
    build(&spec_base(), &[other_changed()], None)
}

const ALPHA_BETA: &str =
    "verify: `cargo nextest run --offline --locked --test alpha_cli --test beta_cli`";

#[test]
fn a_card_run_selects_the_targets_the_range_spec_names() {
    let fx = with_spec(&[ALPHA_BETA]);
    let card = fx.list(&["--card"]);
    assert_eq!(card["selection"], "card", "{card}");
    let got = targets(&card);
    for want in ["alpha_cli", "beta_cli"] {
        assert!(got.contains(&want.to_string()), "{want}: {card}");
    }
    // The SPEC names two targets; the third one is named by nothing.
    assert!(!got.contains(&"gamma_cli".to_string()), "{card}");
}

#[test]
fn the_bare_run_selects_the_targets_the_range_spec_names() {
    let fx = with_spec(&[ALPHA_BETA]);
    let full = fx.list(&[]);
    assert_eq!(full["selection"], "full", "{full}");
    let got = targets(&full);
    for want in ["alpha_cli", "beta_cli"] {
        assert!(got.contains(&want.to_string()), "{want}: {full}");
    }
    assert!(!got.contains(&"gamma_cli".to_string()), "{full}");
}

#[test]
fn a_spec_named_only_by_a_trailer_is_read() {
    // The SPEC is in the base commit and the change does not touch it; only the trailer names it.
    let mut base = spec_base();
    base.push(file(&spec_path(SPEC_ID), &spec_text(&[ALPHA_BETA])));
    let trailer = format!("Moai-Spec: {SPEC_ID}");
    let fx = build(&base, &[other_changed()], Some(&trailer));
    for extra in [&["--card"][..], &[]] {
        let answer = fx.list(extra);
        let got = targets(&answer);
        for want in ["alpha_cli", "beta_cli"] {
            assert!(
                got.contains(&want.to_string()),
                "{want} {extra:?}: {answer}"
            );
        }
    }
    // The same range without the trailer reads no SPEC: the trailer is what names it.
    let fx = build(&base, &[other_changed()], None);
    for extra in [&["--card"][..], &[]] {
        let answer = fx.list(extra);
        assert_eq!(targets(&answer), ["other_cli"], "{extra:?}: {answer}");
    }
}

#[test]
fn the_equals_form_and_a_second_command_are_read() {
    let fx = with_spec(&[
        "verify: `cargo nextest run --offline --locked --test=alpha_cli && cargo nextest run --offline --locked --test beta_cli`",
    ]);
    for extra in [&["--card"][..], &[]] {
        let answer = fx.list(extra);
        let got = targets(&answer);
        for want in ["alpha_cli", "beta_cli"] {
            assert!(
                got.contains(&want.to_string()),
                "{want} {extra:?}: {answer}"
            );
        }
        assert!(!got.contains(&"gamma_cli".to_string()), "{answer}");
    }
}

#[test]
fn a_name_that_is_no_target_adds_nothing() {
    let plain = without_spec();
    let fx = with_spec(&[
        "verify: `cargo nextest run --offline --locked --test no_such_target`",
        "manual: look at the screen, the old check was `cargo nextest run --test alpha_cli`",
        "verify: `moai spec check SPEC-20261202-fixture`",
        "verify: `cargo nextest run --offline --locked --lib`",
    ]);
    for extra in [&["--card"][..], &[]] {
        let want = targets(&plain.list(extra));
        assert_eq!(want, ["other_cli"], "{extra:?}");
        assert_eq!(targets(&fx.list(extra)), want, "{extra:?}");
    }
}

#[test]
fn a_lane_run_does_not_take_the_spec_targets() {
    let want = targets(&without_spec().list(&["--lane"]));
    assert_eq!(want, ["other_cli"]);
    let answer = with_spec(&[ALPHA_BETA]).list(&["--lane"]);
    assert_eq!(targets(&answer), want, "{answer}");
}

#[test]
fn a_test_file_or_a_skills_path_selects_the_skill_references_scan() {
    let scan = "skill_references_scan".to_string();
    let mut base = spec_base();
    base.push(target("skill_references_scan"));
    // The scan is reachable by no path of the fixture but the two kinds the rule names.
    for (label, changed) in [
        (
            "a new test file",
            file("tests/zz_new_scan.rs", "fn main() {}\n"),
        ),
        // A path the skill reference scan can resolve, since this file is read by that scan.
        ("a skills path", file("skills/moai/SKILL.md", "text\n")),
        (
            "a helper of the tests",
            file("tests/common/helper.rs", "pub fn h() {}\n"),
        ),
    ] {
        let fx = build(&base, &[changed], None);
        for extra in [&["--card"][..], &[], &["--lane"]] {
            let answer = fx.list(extra);
            assert!(
                targets(&answer).contains(&scan),
                "{label} {extra:?}: {answer}"
            );
        }
    }
    for (label, changed) in [
        ("a document", file("docs/x.md", "text\n")),
        ("a source file", other_changed()),
    ] {
        let fx = build(&base, &[changed], None);
        for extra in [&["--card"][..], &[], &["--lane"]] {
            let answer = fx.list(extra);
            assert!(
                !targets(&answer).contains(&scan),
                "{label} {extra:?}: {answer}"
            );
        }
    }
}

#[test]
fn the_new_rules_only_add_targets() {
    let with = with_spec(&[ALPHA_BETA]);
    // The same change whose SPEC lines name no test target.
    let without = with_spec(&["manual: look at the screen"]);
    for extra in [&["--card"][..], &[], &["--lane"]] {
        let more = targets(&with.list(extra));
        let less = targets(&without.list(extra));
        assert!(
            less.iter().all(|t| more.contains(t)),
            "{extra:?}: {more:?} / {less:?}"
        );
        if extra != ["--lane"] {
            // The SPEC lines are what the added targets come from.
            assert!(
                more.contains(&"alpha_cli".to_string()),
                "{extra:?}: {more:?}"
            );
            assert!(more.len() > less.len(), "{extra:?}: {more:?} / {less:?}");
        }
    }
}

/// The manifest of the Rust fixtures below: one package with a library and no binary, so the
/// plan names `--lib` and no `--bin`.
const MANIFEST: &str = "[package]\nname = \"fx\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// A repository like [`Fixture::new`] whose base commit also holds a manifest and a library file,
/// so the checked tree is a Rust one with readable names.
fn rust_fixture(tests: &[(String, String)], changed: &[&str]) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git_ok(p, &["init", "-q", "-b", "main"]);
    git_ok(p, &["config", "user.email", "t@example.invalid"]);
    git_ok(p, &["config", "user.name", "t"]);
    put(p, "notes.txt", "x\n");
    put(p, "tests/areas.toml", AREAS);
    put(p, "Cargo.toml", MANIFEST);
    put(p, "src/lib.rs", "// lib\n");
    for (name, text) in tests {
        put(p, &format!("tests/{name}.rs"), text);
    }
    for path in changed {
        put(p, path, "// a\n");
    }
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "base"]);
    let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    for path in changed {
        put(p, path, "// b\n");
    }
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "change"]);
    let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    Fixture {
        dir,
        range: format!("{base}..{head}"),
    }
}

/// The planned steps of a `--list` answer as `(label, command words)`.
fn planned_steps(answer: &Value) -> Vec<(String, Vec<String>)> {
    answer["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let words = s["command"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect();
            (s["label"].as_str().unwrap().to_string(), words)
        })
        .collect()
}

fn has_word(steps: &[(String, Vec<String>)], label: &str, word: &str) -> bool {
    steps
        .iter()
        .any(|(l, words)| l == label && words.iter().any(|w| w == word))
}

fn has_label(steps: &[(String, Vec<String>)], label: &str) -> bool {
    steps.iter().any(|(l, _)| l == label)
}

/// SPEC-20261206-cheap-checks-first REQ-7, AC-5: `--card` over a range that changes no Rust path
/// plans no `clippy` and no library or binary unit tests, and a selected target still runs.
#[test]
fn card_without_rust_plans_no_clippy_and_no_unit_tests() {
    let tests = [
        file("spec_base_cli", "fn main() {}\n"),
        file(
            "docs_guide_reader",
            "const P: &str = \"docs/guide.md\";\nfn main() {}\n",
        ),
    ];
    let fx = rust_fixture(&tests, &["docs/guide.md"]);
    let card = planned_steps(&fx.list(&["--card"]));
    assert!(!has_label(&card, "clippy"), "{card:?}");
    for word in ["--lib", "--bin"] {
        assert!(!has_word(&card, "test", word), "{word}: {card:?}");
    }
    assert!(has_word(&card, "test", "docs_guide_reader"), "{card:?}");
}

/// REQ-7, AC-5 (the miss direction): a `.rs` change keeps `clippy` and the unit tests of the card
/// set, and a docs range with no selected target plans no bare test step that would run all.
#[test]
fn card_without_rust_keeps_both_for_a_rust_change_and_plans_no_bare_test_step() {
    let fx = rust_fixture(&[file("spec_base_cli", "fn main() {}\n")], &["src/lone.rs"]);
    let card = planned_steps(&fx.list(&["--card"]));
    assert!(has_label(&card, "clippy"), "{card:?}");
    assert!(has_word(&card, "test", "--lib"), "{card:?}");
    let docs = rust_fixture(
        &[file("spec_base_cli", "fn main() {}\n")],
        &["docs/lonely.md"],
    );
    let card = planned_steps(&docs.list(&["--card"]));
    assert!(!has_label(&card, "clippy"), "{card:?}");
    for (label, words) in &card {
        if label == "test" {
            assert!(
                words.iter().any(|w| w == "--test"),
                "a bare run of all: {card:?}"
            );
        }
    }
}

/// REQ-8, AC-6: the full pick (what the bare command and the landing check ask for) and the lane
/// pick keep `clippy` and the unit tests on the same docs-only range.
#[test]
fn landing_keeps_clippy_and_unit_tests_for_a_docs_only_range() {
    let fx = rust_fixture(
        &[file("spec_base_cli", "fn main() {}\n")],
        &["docs/guide.md"],
    );
    for extra in [&[][..], &["--lane"]] {
        let steps = planned_steps(&fx.list(extra));
        assert!(has_label(&steps, "clippy"), "{extra:?}: {steps:?}");
        assert!(has_word(&steps, "test", "--lib"), "{extra:?}: {steps:?}");
    }
}

/// SPEC-20261217-check-tool-rules REQ-1, REQ-2: a changed source hunk's string literal that a
/// test's own text pins joins the card set with a `pins:` reason naming the changed file; a
/// change that adds no literal selects exactly what the other rules select, so the rule only
/// ever adds.
#[test]
fn a_changed_wording_picks_the_test_that_pins_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git_ok(p, &["init", "-q", "-b", "main"]);
    git_ok(p, &["config", "user.email", "t@example.invalid"]);
    git_ok(p, &["config", "user.name", "t"]);
    put(p, "notes.txt", "x\n");
    put(p, "tests/areas.toml", AREAS);
    put(p, "Cargo.toml", MANIFEST);
    put(p, "src/lib.rs", "// lib\n");
    put(
        p,
        "tests/wording_pin.rs",
        "const SENTENCE: &str = \"the credential looks unusual here\";\n",
    );
    put(p, "src/claude.rs", "const OLD: &str = \"one short key\";\n");
    put(
        p,
        "tests/other.rs",
        "const OTHER: &str = \"unrelated wording entirely\";\n",
    );
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "base"]);
    let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    // The head changes the sentence the wording test pins.
    put(
        p,
        "src/claude.rs",
        "const SENTENCE: &str = \"the credential looks unusual here\";\n",
    );
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "wording"]);
    let wording_head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    let out = Command::new(BIN)
        .args([
            "check",
            "affected",
            &format!("{base}..{wording_head}"),
            "--list",
            "--card",
            "--dir",
        ])
        .arg(p)
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: Value = serde_json::from_str(&text)
        .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], Value::Bool(true), "{v}");
    let rust_targets: Vec<String> = v["result"]["rust_targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    assert!(
        rust_targets.contains(&"wording_pin".to_string()),
        "the test that pins the new wording must join: {v}"
    );
    assert!(
        !rust_targets.contains(&"other".to_string()),
        "a test that pins nothing must stay out: {v}"
    );
    let reasons: Vec<String> = v["result"]["card_picks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["path"] == "src/claude.rs")
        .flat_map(|p| {
            p["by"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        reasons.iter().any(|r| r == "pins:src/claude.rs"),
        "the reason must name the changed file: {reasons:?}"
    );
    // REQ-2: the next change adds no string literal, so the wording test joins through no
    // pins: reason and the unrelated test stays out.
    put(p, "src/claude.rs", "// a comment only change\n");
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "comment"]);
    let comment_head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    let out = Command::new(BIN)
        .args([
            "check",
            "affected",
            &format!("{wording_head}..{comment_head}"),
            "--list",
            "--card",
            "--dir",
        ])
        .arg(p)
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: Value = serde_json::from_str(&text)
        .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], Value::Bool(true), "{v}");
    let rust_targets: Vec<String> = v["result"]["rust_targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    assert!(
        !rust_targets.contains(&"wording_pin".to_string()),
        "no literal, no wording pick: {v}"
    );
    assert!(
        v["result"]["card_picks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| !p["by"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r.as_str().unwrap().starts_with("pins:"))),
        "no pick carries a pins: reason: {v}"
    );
}
