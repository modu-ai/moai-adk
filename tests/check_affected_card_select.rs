//! SPEC-20261124-card-select-batch-land: `check affected --card` picks the tests a card's own
//! change reaches (its changed or added tests, the tests that name a changed module, the touched
//! scans) and falls back to the full set for a path whose effect is not clear. Temporary git
//! repositories and fake `cargo` and `rustfmt` scripts only.
// C-977: the fakes of this file are extensionless sh scripts that Windows cannot start, so the
// tests that need one to run are `cfg(unix)` and their helpers may sit unused on Windows.
#![cfg_attr(windows, allow(dead_code))]
mod common;
use common::git::{git, git_ok};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;

const SCANS: &str = r#"{"about":"fixture","scans":[
  {"id":"ledger_rows","checks":["cargo test --offline --locked --test scan_ledger_rows"],
   "scope":[{"prefix":"src/ledgers/","suffixes":[".rs"]}],"rules":["src/ledgers/sweep.rs"]},
  {"id":"docs_only","checks":["cargo test --offline --locked --test scan_docs_only"],
   "scope":[{"prefix":"docs/"}],"rules":["docs/note.md"]},
  {"id":"reads_src","always":true,"checks":["cargo test --offline --locked --test scan_reads_src"],
   "scope":[{"prefix":"src/","suffixes":[".rs"]}],"rules":["tests/scan_reads_src.rs"]},
  {"id":"reads_tests","checks":["cargo test --offline --locked --test scan_reads_tests"],
   "scope":[{"prefix":"tests/"},{"prefix":"src/"}],"rules":["tests/scan_reads_tests.rs"]}]}"#;

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A repository whose `tests/` holds twelve `card_other_*` targets (the word `card` is common), the
/// tests that name modules, two scans, and one commit on top of the base that changes `changed`.
struct Fixture {
    dir: tempfile::TempDir,
    base: String,
    head: String,
}

impl Fixture {
    fn new(changed: &[(&str, &str)]) -> Fixture {
        Fixture::with(&[], changed)
    }

    /// [`Fixture::new`] with `extra` written over the base files before the base commit.
    fn with(extra: &[(&str, &str)], changed: &[(&str, &str)]) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        put(p, "README.md", "x\n");
        put(p, "src/ledgers/sweep.rs", "// a\n");
        put(p, "src/ledger/schema.rs", "// a\n");
        put(p, "src/ledger/migrate.rs", "// a\n");
        put(p, "src/card/sweep.rs", "// a\n");
        put(p, "src/card/stats.rs", "// a\n");
        put(p, "src/ops/card.rs", "// a\n");
        put(p, "src/hook_guards.rs", "// a\n");
        put(p, "Cargo.toml", "[package]\nname = \"x\"\n");
        put(p, "Cargo.lock", "# lock\n");
        put(p, "docs/note.md", "note\n");
        for n in 0..12 {
            put(p, &format!("tests/card_other_{n}.rs"), "fn main() {}\n");
        }
        put(
            p,
            "tests/ledger_sweep.rs",
            "use moai_cli::ledgers::sweep::run;\nfn main() { run(); }\n",
        );
        put(
            p,
            "tests/pins_card_stats.rs",
            "use moai_cli::card::stats;\nfn main() { stats(); }\n",
        );
        put(p, "tests/scan_ledger_rows.rs", "fn main() {}\n");
        put(p, "tests/scan_docs_only.rs", "fn main() {}\n");
        put(p, "tests/scan_reads_src.rs", "fn main() {}\n");
        put(p, "tests/scan_reads_tests.rs", "fn main() {}\n");
        put(
            p,
            "tests/names_the_note.rs",
            "// reads docs/note.md\nfn main() {}\n",
        );
        put(p, "tools/repo_scans.json", SCANS);
        for (rel, text) in extra {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        for (rel, text) in changed {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        Fixture { dir, base, head }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn range(&self) -> String {
        format!("{}..{}", self.base, self.head)
    }
}

fn affected(fx: &Fixture, extra: &[&str], path: Option<&str>) -> (bool, Value) {
    let mut cmd = Command::new(BIN);
    cmd.args(["check", "affected", &fx.range(), "--dir"])
        .arg(fx.root())
        .args(extra)
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .stdin(Stdio::null());
    if let Some(p) = path {
        cmd.env("PATH", p);
    }
    let out = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: Value = serde_json::from_str(&text)
        .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
    let ok = v["ok"] == Value::Bool(true);
    (
        ok,
        if ok {
            v["result"].clone()
        } else {
            v["error"].clone()
        },
    )
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn card_rust(fx: &Fixture) -> std::collections::BTreeSet<String> {
    let (ok, r) = affected(fx, &["--list", "--card"], None);
    assert!(ok, "{r}");
    assert_eq!(r["selection"], "card", "{r}");
    names(&r["rust_targets"]).into_iter().collect()
}

/// SPEC-20270101-ci-scan-selection REQ-4: an added `src/` line that holds a marker of a
/// `card_links` row, here the test switch prefix, takes the row, whether the name is a quoted
/// literal of any length or only a mention; a change that adds no such line selects what it
/// selected before, and so does a table without the row.
#[test]
fn card_set_takes_the_test_switch_scan_when_an_added_line_names_a_switch() {
    let table = format!(
        "{},\"card_links\":[{{\"id\":\"test-switches\",\"added\":[\"MOAI_TEST_\"],\
         \"test_targets\":[\"test_switch_release_scan\"]}}]}}",
        SCANS.strip_suffix('}').unwrap()
    );
    let base = [
        ("tests/test_switch_release_scan.rs", "fn main() {}\n"),
        ("tools/repo_scans.json", table.as_str()),
    ];
    let without_row = [base[0]];
    let named = [("src/ledgers/sweep.rs", "// MOAI_TEST_ZZ_SEAM\n")];
    let unlinked = card_rust(&Fixture::with(&without_row, &named));
    assert!(
        !unlinked.contains("test_switch_release_scan"),
        "{unlinked:?}"
    );
    let plain = card_rust(&Fixture::with(&base, &[("src/ledgers/sweep.rs", "// b\n")]));
    assert!(!plain.contains("test_switch_release_scan"), "{plain:?}");
    for added in [
        "fn k() { std::env::var(\"MOAI_TEST_ZZ_SEAM\").ok(); }\n",
        // Eleven characters: shorter than the literal the wording rule reads.
        "const K: &str = \"MOAI_TEST_Z\";\n",
        "// reads MOAI_TEST_ZZ_SEAM\n",
    ] {
        let got = card_rust(&Fixture::with(&base, &[("src/ledgers/sweep.rs", added)]));
        let mut want = plain.clone();
        want.insert("test_switch_release_scan".to_string());
        assert_eq!(got, want, "{added}");
    }
}

/// [`SCANS`] with the `card_links` rows the card set reads: a folder row and a file row.
const LINKS: &str = r#""card_links":[
  {"id":"test-source-readers","scope":[{"prefix":"tests/","suffixes":[".rs"]}],
   "test_targets":["walks_tests","absent_reader"]},
  {"id":"session-env","rules":["src/session.rs"],"test_targets":["launcher_env_pin"]}]"#;

fn linked_base() -> Vec<(&'static str, String)> {
    vec![
        (
            "tools/repo_scans.json",
            format!("{},{LINKS}}}", SCANS.strip_suffix('}').unwrap()),
        ),
        ("tests/walks_tests.rs", "fn main() {}\n".to_string()),
        ("tests/launcher_env_pin.rs", "fn main() {}\n".to_string()),
        ("tests/session_other.rs", "fn main() {}\n".to_string()),
        ("src/session.rs", "// a\n".to_string()),
    ]
}

fn borrowed<'a>(files: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
    files.iter().map(|(p, t)| (*p, t.as_str())).collect()
}

/// SPEC-20270101-ci-scan-selection REQ-3, REQ-5, REQ-7: a `card_links` row adds its targets that
/// exist to the card set, by a rule file or by its scope, and the lane and bare sets stay the same.
#[test]
fn card_set_takes_the_card_links_rows_and_the_other_picks_do_not() {
    let base = linked_base();
    let base = borrowed(&base);
    let without = [
        ("tests/walks_tests.rs", "fn main() {}\n"),
        ("tests/launcher_env_pin.rs", "fn main() {}\n"),
        ("tests/session_other.rs", "fn main() {}\n"),
        ("src/session.rs", "// a\n"),
    ];
    for (changed, linked) in [
        (("src/session.rs", "// b\n"), "launcher_env_pin"),
        (
            ("tests/card_other_3.rs", "fn main() { /* b */ }\n"),
            "walks_tests",
        ),
    ] {
        let fx = Fixture::with(&base, &[changed]);
        let plain = Fixture::with(&without, &[changed]);
        let mut want = card_rust(&plain);
        assert!(!want.contains(linked), "{linked} in {want:?}");
        want.insert(linked.to_string());
        assert_eq!(card_rust(&fx), want, "{changed:?}");
        for pick in [&["--list"][..], &["--list", "--lane"][..]] {
            let (ok, a) = affected(&fx, pick, None);
            assert!(ok, "{a}");
            let (ok, b) = affected(&plain, pick, None);
            assert!(ok, "{b}");
            assert_eq!(a["rust_targets"], b["rust_targets"], "{pick:?} {changed:?}");
        }
    }
}

/// [`SCANS`] plus a `reads-` scan of three readers whose rule files also hold every kind of path
/// that must keep the whole scan, and those files.
fn reads_base(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, String)> {
    const READS: &str = r#",{"id":"reads-zz","always":true,
      "test_targets":["zz_reader_a","zz_reader_b","zz_reader_c"],
      "scope":[{"prefix":"data/zz.txt"},{"prefix":"tests/zz_scoped.rs"}],
      "rules":["tests/zz_reader_a.rs","tests/zz_reader_b.rs","tests/zz_reader_c.rs","docs/zz.md",
        "tests/common/zz_help.rs","tests/fixtures/zz/data.rs","tests/zz_area/main.rs",
        "tests/zz_area/zz_mod.rs"]},
      {"id":"zz-other","test_targets":["zz_other_reader"],"rules":["tests/zz_reader_a.rs"]},
      {"id":"reads-scoped","test_targets":["zz_scope_reader"],
      "scope":[{"prefix":"tests/zz_reader_a.rs"}],"rules":[]}]}"#;
    let table = format!("{}{READS}", SCANS.strip_suffix("]}").unwrap());
    let mut files = vec![("tools/repo_scans.json", table)];
    for (path, text) in [
        ("tests/zz_reader_a.rs", "fn main() {}\n"),
        ("tests/zz_reader_b.rs", "fn main() {}\n"),
        ("tests/zz_reader_c.rs", "fn main() {}\n"),
        ("docs/zz.md", "a\n"),
        ("data/zz.txt", "a\n"),
        ("tests/zz_scoped.rs", "fn main() {}\n"),
        ("tests/zz_other_reader.rs", "fn main() {}\n"),
        ("tests/zz_scope_reader.rs", "fn main() {}\n"),
        ("tests/common/zz_help.rs", "// a\n"),
        ("tests/fixtures/zz/data.rs", "// a\n"),
        (
            "tests/zz_area/main.rs",
            "mod zz_mod;\nmod zz_user;\nfn main() {}\n",
        ),
        ("tests/zz_area/zz_mod.rs", "pub fn go() {}\n"),
        ("tests/zz_area/zz_user.rs", "// a\n"),
    ]
    .into_iter()
    .chain(extra.iter().copied())
    {
        files.retain(|(p, _)| *p != path);
        files.push((path, text.to_string()));
    }
    files
}

/// SPEC-20270101-ci-scan-selection REQ-1, REQ-7: when every path that hits a `reads-` scan is one
/// of its test target files, the card set takes the changed tests and not the other readers; the
/// lane and bare sets keep the whole scan.
#[test]
fn card_set_takes_only_the_changed_readers_of_a_reads_scan() {
    let base = reads_base(&[]);
    let base = borrowed(&base);
    let one = Fixture::with(
        &base,
        &[("tests/zz_reader_a.rs", "fn main() { /* b */ }\n")],
    );
    let got = card_rust(&one);
    assert!(got.contains("zz_reader_a"), "{got:?}");
    assert!(!got.contains("zz_reader_b"), "{got:?}");
    assert!(!got.contains("zz_reader_c"), "{got:?}");
    // An entry that is no `reads-` scan keeps its targets, and so does a `reads-` scan that
    // reads the changed test through its scope.
    assert!(got.contains("zz_other_reader"), "{got:?}");
    assert!(got.contains("zz_scope_reader"), "{got:?}");
    for pick in [&["--list"][..], &["--list", "--lane"][..]] {
        let (ok, r) = affected(&one, pick, None);
        assert!(ok, "{r}");
        let all = names(&r["rust_targets"]);
        assert!(all.contains(&"zz_reader_b".to_string()), "{pick:?} {all:?}");
    }
    let two = card_rust(&Fixture::with(
        &base,
        &[
            ("tests/zz_reader_a.rs", "fn main() { /* b */ }\n"),
            ("tests/zz_reader_b.rs", "fn main() { /* b */ }\n"),
        ],
    ));
    assert!(two.contains("zz_reader_a"), "{two:?}");
    assert!(two.contains("zz_reader_b"), "{two:?}");
    assert!(!two.contains("zz_reader_c"), "{two:?}");
    // A scope path outside `tests/` is no hit of the card pick, so it does not keep the scan.
    let beside = card_rust(&Fixture::with(
        &base,
        &[
            ("tests/zz_reader_a.rs", "fn main() { /* b */ }\n"),
            ("data/zz.txt", "b\n"),
        ],
    ));
    assert!(!beside.contains("zz_reader_c"), "{beside:?}");
    let module = card_rust(&Fixture::with(
        &base,
        &[("tests/zz_area/zz_mod.rs", "pub fn go() { }\n")],
    ));
    assert!(module.contains("zz_mod"), "{module:?}");
    assert!(!module.contains("zz_reader_c"), "{module:?}");
}

/// SPEC-20270101-ci-scan-selection REQ-2: any other hitting path keeps the whole `reads-` scan: a
/// rule file that is no test, a scope hit, a shared helper or fixture, an area's `main.rs`, and a
/// test file that another test compiles or reads as its own source.
#[test]
fn card_set_keeps_the_whole_reads_scan_for_any_other_hit() {
    let a = ("tests/zz_reader_a.rs", "fn main() { /* b */ }\n");
    let module = ("tests/zz_area/zz_mod.rs", "pub fn go() { }\n");
    type Files = &'static [(&'static str, &'static str)];
    type Changed<'a> = &'a [(&'a str, &'a str)];
    let cases: &[(&str, Files, Changed)] = &[
        ("rule file", &[], &[a, ("docs/zz.md", "b\n")]),
        (
            "scope",
            &[],
            &[a, ("tests/zz_scoped.rs", "fn main() { /* b */ }\n")],
        ),
        ("common", &[], &[a, ("tests/common/zz_help.rs", "// b\n")]),
        (
            "fixtures",
            &[],
            &[a, ("tests/fixtures/zz/data.rs", "// b\n")],
        ),
        (
            "area main",
            &[],
            &[(
                "tests/zz_area/main.rs",
                "mod zz_mod;\nmod zz_user;\nfn main() { }\n",
            )],
        ),
        (
            "path attribute",
            &[(
                "tests/zz_loader.rs",
                "#[path = \"zz_reader_a.rs\"]\nmod a;\nfn main() {}\n",
            )],
            &[a],
        ),
        (
            "mod line",
            &[("tests/zz_loader.rs", "mod zz_reader_a;\nfn main() {}\n")],
            &[a],
        ),
        (
            "include_str",
            &[(
                "tests/zz_loader.rs",
                "const S: &str = include_str!(\"zz_reader_a.rs\");\nfn main() {}\n",
            )],
            &[a],
        ),
        (
            "sibling path",
            &[("tests/zz_area/zz_user.rs", "use crate::zz_mod::go;\n")],
            &[module],
        ),
        (
            "sibling group",
            &[("tests/zz_area/zz_user.rs", "use crate::{zz_mod};\n")],
            &[module],
        ),
        (
            "sibling super",
            &[("tests/zz_area/zz_user.rs", "use super::{zz_mod};\n")],
            &[module],
        ),
        (
            "sibling after a glob",
            &[(
                "tests/zz_area/zz_user.rs",
                "use super::*;\nfn f() { zz_mod::go(); }\n",
            )],
            &[module],
        ),
        (
            "path from another folder",
            &[(
                "tests/zz_area/zz_user.rs",
                "#[path = \"../zz_reader_a.rs\"]\nmod a;\n",
            )],
            &[a],
        ),
    ];
    for (case, extra, changed) in cases {
        let base = reads_base(extra);
        let got = card_rust(&Fixture::with(&borrowed(&base), changed));
        assert!(got.contains("zz_reader_c"), "{case}: {got:?}");
    }
    // A deleted reader is no test of the head: the whole scan runs.
    let base = reads_base(&[]);
    let mut fx = Fixture::with(&borrowed(&base), &[("docs/other.md", "x\n")]);
    fx.base = fx.head.clone();
    git_ok(fx.root(), &["rm", "-q", "tests/zz_reader_a.rs"]);
    git_ok(fx.root(), &["commit", "-q", "-m", "delete"]);
    fx.head = git(fx.root(), &["rev-parse", "HEAD"]).trim().to_string();
    let got = card_rust(&fx);
    assert!(got.contains("zz_reader_c"), "deleted: {got:?}");
}

/// A `card_links` list this reader cannot read is no empty list: the full set runs.
#[test]
fn card_set_falls_back_when_the_card_links_cannot_be_read() {
    let table = format!(
        "{},\"card_links\":[{{\"id\":\"no-targets\",\"rules\":[\"src/session.rs\"]}}]}}",
        SCANS.strip_suffix('}').unwrap()
    );
    let fx = Fixture::with(
        &[("tools/repo_scans.json", table.as_str())],
        &[("src/ledgers/sweep.rs", "// b\n")],
    );
    let (ok, r) = affected(&fx, &["--list", "--card"], None);
    assert!(ok, "{r}");
    assert_eq!(r["selection"], "full", "{r}");
    assert_eq!(r["card_wide"]["reason"], "scan table", "{r}");
}

/// A range of modules that are no hub: ledger and card modules and an added test, shaped like
/// C-464's change without the shared paths it also touched (`C464_HUBS`).
const NON_HUB_RANGE: [(&str, &str); 4] = [
    ("src/ledgers/sweep.rs", "// b\n"),
    ("src/card/sweep.rs", "// b\n"),
    ("src/card/stats.rs", "// b\n"),
    ("tests/card_sweep_cli.rs", "fn main() {}\n"),
];

/// The shared paths C-464 changed besides its modules. Many tests rest on them, so a change here
/// runs the full set and says why (decision note 8636).
const C464_HUBS: [&str; 4] = [
    "src/ledger/mod.rs",
    "src/ledger/reservation.rs",
    "src/ops/card.rs",
    "src/profile.rs",
];

#[test]
fn card_set_of_non_hub_modules_is_small_and_names_no_ignored_word() {
    let fx = Fixture::new(&NON_HUB_RANGE);
    let (ok, card) = affected(&fx, &["--list", "--card"], None);
    assert!(ok, "{card}");
    assert_eq!(card["selection"], "card", "{card}");
    let rust = names(&card["rust_targets"]);
    assert!(rust.len() <= 20, "{} targets: {rust:?}", rust.len());
    // The added test, the tests that name a changed module, and the scan the range touches.
    for want in [
        "card_sweep_cli",
        "ledger_sweep",
        "pins_card_stats",
        "scan_ledger_rows",
    ] {
        assert!(rust.contains(&want.to_string()), "{want} in {rust:?}");
    }
    // The area rule of the full set would take every `card_*` target; the card set does not.
    for n in 0..12 {
        let t = format!("card_other_{n}");
        assert!(!rust.contains(&t), "{t} in {rust:?}");
    }
    assert!(!rust.contains(&"scan_docs_only".to_string()), "{rust:?}");
    // A source scan is the landing's and the batch's, not the card's; the scan that reads the
    // test sources joins because the range adds a test.
    assert!(
        !rust.contains(&"scan_reads_src".to_string()),
        "scan_reads_src in {rust:?}"
    );
    assert!(
        rust.contains(&"scan_reads_tests".to_string()),
        "scan_reads_tests in {rust:?}"
    );
    // No path of the range names a word that more than 10 targets share.
    assert!(names(&card["card_ignored_words"]).is_empty(), "{card}");
    assert!(card["card_wide"].is_null(), "{card}");
    // The full set of the same range is the larger one (the bare command is not changed).
    let (ok, full) = affected(&fx, &["--list"], None);
    assert!(ok, "{full}");
    assert_eq!(full["selection"], "full");
    assert!(
        names(&full["rust_targets"]).len() > rust.len(),
        "{full} / {card}"
    );
}

#[test]
fn card_set_holds_a_changed_test_a_named_module_and_a_touched_scan_and_nothing_else() {
    let fx = Fixture::new(&[
        ("tests/card_other_3.rs", "fn main() { /* edited */ }\n"),
        ("docs/note.md", "changed note\n"),
        ("src/card/stats.rs", "// b\n"),
    ]);
    let (ok, r) = affected(&fx, &["--list", "--card"], None);
    assert!(ok, "{r}");
    let rust: std::collections::BTreeSet<String> = names(&r["rust_targets"]).into_iter().collect();
    // The changed test, the module-naming test, the test that names the changed doc, the scan
    // the doc touches, the scan that reads the changed test.
    let want: std::collections::BTreeSet<String> = [
        "card_other_3",
        "pins_card_stats",
        "names_the_note",
        "scan_docs_only",
        "scan_reads_tests",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(rust, want, "{r}");
}

#[test]
fn wide_classes_fall_back_to_the_full_set_and_say_why() {
    for (path, reason) in [
        ("Cargo.lock", "dependencies"),
        ("Cargo.toml", "dependencies"),
        ("src/ledger/schema.rs", "ledger storage"),
        ("src/ledger/migrate.rs", "ledger storage"),
        ("src/hook_guards.rs", "permission"),
        (".moai/project.yaml", "common settings"),
        (".cargo/config.toml", "build settings"),
        // The audit's table of paths that picked no test and fell back to nothing (B1): the audit
        // floor, the git hooks and the landing code stay wide. A word more than 10 targets share,
        // a `mod.rs` and a source file no test can name no longer fall to the full set by
        // themselves; this fixture has no `tests/areas.toml`, so they need an area it cannot
        // give and the full set runs for that reason (SPEC-20261125-check-affected-card-areas
        // REQ-8; the area sets are in `check_affected_card_areas`).
        ("src/gate.rs", "audit floor"),
        ("install/git-hooks/pre-push", "audit floor"),
        ("src/git_hooks/mod.rs", "audit floor"),
        ("tools/local_check.sh", "audit floor"),
        ("REVIEW.md", "audit floor"),
        // The landing code is no wide path any more: with no area table it needs an area it
        // cannot give (the area path is in `check_affected_card_areas`).
        ("src/card/land/check.rs", "area table"),
        ("src/card.rs", "area table"),
        ("src/card/mod.rs", "area table"),
        ("src/lonely.rs", "area table"),
    ] {
        let fx = Fixture::new(&[(path, "# changed\n"), ("src/card/stats.rs", "// b\n")]);
        let (ok, r) = affected(&fx, &["--list", "--card"], None);
        assert!(ok, "{path}: {r}");
        assert_eq!(r["card_wide"]["reason"], reason, "{path}: {r}");
        assert_eq!(
            r["card_wide"]["paths"],
            serde_json::json!([path]),
            "{path}: {r}"
        );
        let (ok, full) = affected(&fx, &["--list"], None);
        assert!(ok, "{full}");
        // A source file no test names needs an area this fixture cannot give, whatever class
        // names it first: the class decides the reason that is shown, the missing table decides
        // the set (SPEC-20261212-floor-area-table-need REQ-1, REQ-2).
        let needs_table = path.starts_with("src/") && path.ends_with(".rs");
        if reason == "area table" || needs_table {
            // A missing table is no path class the landing covers: the full set stays, and it is
            // the one the bare command picks for the same range.
            assert_eq!(r["selection"], "full", "{path}: {r}");
            assert_eq!(r["rust_targets"], full["rust_targets"], "{path}");
        } else {
            // SPEC-20261207-lean-checks-auto-landing REQ-2: the card set stays, smaller than the
            // full set the landing's wide check runs, and the reason is named.
            assert_eq!(r["selection"], "card", "{path}: {r}");
            assert!(
                names(&r["rust_targets"]).len() < names(&full["rust_targets"]).len(),
                "{path}: {r}"
            );
        }
    }
}

#[test]
fn wide_a_common_word_without_an_area_table_runs_the_full_set_and_still_names_the_word() {
    let fx = Fixture::new(&[("src/card.rs", "// b\n")]);
    let (ok, r) = affected(&fx, &["--list", "--card"], None);
    assert!(ok, "{r}");
    assert_eq!(r["selection"], "full", "{r}");
    assert_eq!(r["card_wide"]["reason"], "area table", "{r}");
    assert_eq!(names(&r["card_ignored_words"]), ["card"], "{r}");
}

#[test]
fn wide_the_hub_paths_of_c464_run_the_full_set_and_name_each_path() {
    // The range of C-464 as it was: its modules, its added test and its four hub paths.
    let mut changed: Vec<(&str, &str)> = NON_HUB_RANGE.to_vec();
    changed.extend(C464_HUBS.iter().map(|p| (*p, "// b\n")));
    let fx = Fixture::new(&changed);
    let (ok, r) = affected(&fx, &["--list", "--card"], None);
    assert!(ok, "{r}");
    assert_eq!(r["selection"], "full", "{r}");
    let paths = names(&r["card_wide"]["paths"]);
    for hub in C464_HUBS {
        assert!(paths.contains(&hub.to_string()), "{hub} in {paths:?}: {r}");
    }
    // Every hub path carries a reason, and the modules beside them do not add a path of theirs.
    assert!(r["card_wide"]["reason"].is_string(), "{r}");
    for module in [
        "src/card/sweep.rs",
        "src/card/stats.rs",
        "src/ledgers/sweep.rs",
    ] {
        assert!(!paths.contains(&module.to_string()), "{module}: {r}");
    }
}

#[test]
fn wide_classes_do_not_catch_the_rest_of_the_ledger() {
    let fx = Fixture::new(&[("src/ledgers/sweep.rs", "// b\n")]);
    let (ok, r) = affected(&fx, &["--list", "--card"], None);
    assert!(ok, "{r}");
    assert_eq!(r["selection"], "card", "{r}");
    assert!(r["card_wide"].is_null(), "{r}");
}

/// SPEC-20261212-floor-area-table-need REQ-4: the folder the test above is named for. A changed
/// file under `src/ledger/` that a test names (`ledger_sweep` carries the module word) is on the
/// audit floor, so it keeps the card set and is named; the neighbour `src/ledgers/` above is not.
#[test]
fn wide_classes_catch_the_ledger_folder_and_name_the_audit_floor() {
    let fx = Fixture::new(&[("src/ledger/sweep.rs", "// b\n")]);
    let (ok, r) = affected(&fx, &["--list", "--card"], None);
    assert!(ok, "{r}");
    assert_eq!(r["selection"], "card", "{r}");
    assert_eq!(r["card_wide"]["reason"], "audit floor", "{r}");
    assert_eq!(
        r["card_wide"]["paths"],
        serde_json::json!(["src/ledger/sweep.rs"]),
        "{r}"
    );
}

#[test]
fn card_and_lane_cannot_be_asked_together() {
    let fx = Fixture::new(&[("src/card/stats.rs", "// b\n")]);
    let (ok, r) = affected(&fx, &["--list", "--card", "--lane"], None);
    assert!(!ok, "{r}");
}

/// A folder of fake `cargo` and `rustfmt` that exit 0, in front of the system's `git`.
fn fake_path() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    for n in ["cargo", "rustfmt"] {
        let path = dir.path().join(n);
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let git_dir = common::git::git_executable()
        .parent()
        .expect("the resolved git executable has a parent directory")
        .to_path_buf();
    let path = common::git::path_env_with(&[dir.path(), &git_dir]);
    (dir, path)
}

fn slot_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(
        d.path().join("limits.json"),
        r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    )
    .unwrap();
    d
}

#[test]
#[cfg(unix)]
fn receipt_a_card_run_writes_selection_card_and_a_wide_fallback_writes_none() {
    let (_tools, path) = fake_path();
    let slots = slot_dir();
    let slot = slots.path().to_string_lossy().to_string();
    // A narrowed run says so after `scans=`.
    let fx = Fixture::new(&[("src/card/stats.rs", "// b\n")]);
    let (ok, r) = affected(&fx, &["--card", "--slot-dir", slot.as_str()], Some(&path));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.ends_with(" result=PASS"), "{line}");
    let words: Vec<&str> = line.split(' ').collect();
    let scans = words.iter().position(|w| w.starts_with("scans=")).unwrap();
    assert_eq!(words.get(scans + 1), Some(&"selection=card"), "{line}");
    let out = Path::new(r["out"].as_str().unwrap());
    assert_eq!(
        fs::read_to_string(out.join("summary.txt")).unwrap(),
        format!("{line}\n")
    );
    // A path the card set cannot narrow keeps the card set and names the deferral after
    // `card_by=` (SPEC-20261207-lean-checks-auto-landing REQ-2).
    let fx = Fixture::new(&[("Cargo.lock", "# changed\n")]);
    let (ok, r) = affected(&fx, &["--card", "--slot-dir", slot.as_str()], Some(&path));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(line.contains(" selection=card "), "{line}");
    assert!(line.contains(" card_deferred=dependencies "), "{line}");
    assert_eq!(r["selection"], "card", "{r}");
    // A fallback to the full set (a missing area table) is a bare run for the reader of the receipt.
    let fx = Fixture::new(&[("src/lonely.rs", "// changed\n")]);
    let (ok, r) = affected(&fx, &["--card", "--slot-dir", slot.as_str()], Some(&path));
    assert!(ok, "{r}");
    let line = r["summary"].as_str().unwrap();
    assert!(!line.contains("selection="), "{line}");
    assert_eq!(r["selection"], "full", "{r}");
}
