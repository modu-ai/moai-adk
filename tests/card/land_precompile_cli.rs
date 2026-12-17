//! The compile check before the landing gate pushes (SPEC-20261214-land-gate-precompile REQ-1 to
//! REQ-6): `cargo check --all-targets --locked --offline` runs in the private worktree of the
//! join first, and a join that does not compile is never pushed. The tests run the real binary
//! on a throwaway repository with the stand-in GitHub of `card_land_gate_cli`; the fake `cargo`
//! is the compiler: it fails the join that holds a chosen marker file. The real HOME, the network
//! and the real remote are never used.
#![cfg(unix)]

// check-affected: when-changed src/card/land/batch/precompile.rs
use crate::card_land_batch_cli::{git, names, take_off, World};
use crate::card_land_gate_cli::Gate;
use crate::common;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

/// The fake compiler: `cargo check` fails with a rustc-shaped error for a join that holds
/// `notes/poison.md`; every other call, and every other join, passes.
const BROKEN: &str = "case \" $* \" in *\" check \"*) pwd >> \"$FAKE_CARGO_CALLS.cwd\"; if [ -e notes/poison.md ]; then echo 'error[E0425]: cannot find value `pace` in this scope' >&2; echo ' --> src/lib.rs:3:5' >&2; echo 'error: could not compile `demo` (lib) due to 1 previous error' >&2; exit 101; fi;; esac";

/// The `card.land_check` rows of the ledger, oldest first.
fn land_checks(w: &World) -> Vec<Value> {
    let conn = Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
    let mut stmt = conn
        .prepare("SELECT payload FROM event WHERE kind = 'card.land_check' ORDER BY event_id")
        .unwrap();
    let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
    rows.map(|row| serde_json::from_str(&row.unwrap()).unwrap())
        .collect()
}

fn checks_of(g: &Gate) -> Vec<String> {
    g.cargo_calls()
        .lines()
        .filter(|l| l.starts_with("cargo check"))
        .map(String::from)
        .collect()
}

/// AC-1 (REQ-1, REQ-2, REQ-4, REQ-6): a join that does not compile is dropped before any push;
/// each half of a broken set is compiled before its own push, so only the joins that compile reach
/// the gate. The head that breaks the build alone is dropped with the compiler's first error line
/// and a `compile:` entry of the gate_red record; the others land.
#[test]
fn land_precompile_a_join_that_does_not_compile_is_dropped_before_any_push() {
    let g = Gate::new();
    g.green("default", "");
    g.w.fake_cargo_doing(BROKEN);
    let cards = g.w.many(3, Some(1));
    let r = g.w.batch_wide(&cards);
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    let why = r["dropped"][0]["reason"].as_str().unwrap();
    assert!(why.starts_with("check_failed"), "{why}");
    assert!(
        why.contains("the join of this head alone does not compile"),
        "{why}"
    );
    assert!(
        why.contains("error[E0425]: cannot find value `pace` in this scope"),
        "{why}"
    );
    // The runs: four joins that do not compile never reached the gate, two that compile did.
    let runs = r["runs"].as_array().unwrap();
    let outcome = |run: &Value| {
        run["gate"]["outcome"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    assert_eq!(runs.len(), 6, "{r}");
    assert_eq!(
        runs.iter()
            .filter(|x| outcome(x) == "precompile_red")
            .count(),
        4,
        "{r}"
    );
    assert_eq!(
        runs.iter().filter(|x| outcome(x) == "green").count(),
        2,
        "{r}"
    );
    assert_eq!(outcome(&runs[0]), "precompile_red", "{r}");
    assert_eq!(runs[0]["exit"], json!(1), "{r}");
    assert_eq!(runs[0]["gate"]["file"], json!("src/lib.rs"), "{r}");
    assert!(
        runs[0]["gate"]["error"]
            .as_str()
            .is_some_and(|e| e.starts_with("error[E0425]")),
        "{r}"
    );
    assert_eq!(runs[0]["scans_covered"], json!(false), "{r}");
    // The log of the run holds the compiler's output.
    let log = fs::read_to_string(runs[0]["log"].as_str().unwrap()).unwrap();
    assert!(log.contains("error[E0425]"), "{log}");
    // Nothing that does not compile was pushed: two pushes, neither holds the broken file.
    let pushed = g.pushed_at();
    assert_eq!(pushed.len(), 2, "{:?}", g.received());
    for (branch, commit) in &pushed {
        let there = common::git::git_raw(
            &g.bare,
            &["cat-file", "-e", &format!("{commit}:notes/poison.md")],
        );
        assert!(
            !there.success,
            "{branch} holds the file that breaks the build"
        );
    }
    g.assert_branches_gone();
    // One compile check per join, before its push.
    assert_eq!(checks_of(&g).len(), 6, "{}", g.cargo_calls());
    // REQ-4: the dropped head is kept out of the queue for the compile error.
    let red = g.w.gate_red_rows();
    assert_eq!(red.len(), 1, "{red:?}");
    assert_eq!(red[0].0, cards[1].0, "{red:?}");
    let tests = red[0].1["tests"].as_array().unwrap();
    assert!(
        tests.iter().any(|t| t
            .as_str()
            .is_some_and(|t| t.starts_with("compile: error[E0425]"))),
        "{red:?}"
    );
    // REQ-6: one landing-check row per executed run; the compile runs name the compile error.
    let rows = land_checks(&g.w);
    assert_eq!(rows.len(), 6, "{rows:?}");
    let via = |v: &str| rows.iter().filter(|r| r["via"] == json!(v)).count();
    assert_eq!(via("precompile"), 4, "{rows:?}");
    assert_eq!(via("gate"), 2, "{rows:?}");
    let first = &rows[0];
    assert_eq!(first["result"], json!("red"), "{rows:?}");
    assert_eq!(
        first["signatures"],
        json!(["compile: error[E0425]: cannot find value `pace` in this scope (src/lib.rs)"]),
        "{rows:?}"
    );
    assert_eq!(first["cards"].as_array().unwrap().len(), 3, "{rows:?}");
    assert_eq!(rows[5]["result"], json!("green"), "{rows:?}");
    assert_eq!(g.w.state(&cards[1].0), "review");
    assert_eq!(g.w.state(&cards[0].0), "done");
}

/// AC-1 (REQ-1): a join that compiles is compiled once, in the private worktree of the join and
/// not in the checkout, and then goes to the gate, which answers; no wide check runs locally.
#[test]
fn land_precompile_a_join_that_compiles_goes_to_the_gate() {
    let g = Gate::new();
    g.green("default", "");
    g.w.fake_cargo_doing("pwd >> \"$FAKE_CARGO_CALLS.cwd\"");
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["runs"][0]["gate"]["outcome"], json!("green"), "{r}");
    assert!(r["runs"][0]["precompile"].is_null(), "{r}");
    assert_eq!(
        checks_of(&g),
        vec!["cargo check --all-targets --locked --offline".to_string()],
        "{}",
        g.cargo_calls()
    );
    assert_eq!(g.cargo_calls().lines().count(), 1, "{}", g.cargo_calls());
    assert_eq!(g.pushed().len(), 1);
    g.assert_branches_gone();
    let cwd =
        fs::read_to_string(g.w.scripts.path().join("cargo-calls.log.cwd")).unwrap_or_default();
    let project = fs::canonicalize(&g.w.project).unwrap();
    let workshop = format!(
        "{}/target/land-workshop/moai-land-workshop-",
        project.display()
    );
    assert!(
        cwd.lines().all(|l| l.starts_with(&workshop)) && !cwd.trim().is_empty(),
        "the compile check ran in the private worktree of the join: {cwd:?}"
    );
    let rows = land_checks(&g.w);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["via"], json!("gate"), "{rows:?}");
    assert_eq!(rows[0]["result"], json!("green"), "{rows:?}");
    assert_eq!(rows[0]["signatures"], json!([]), "{rows:?}");
}

/// AC-1 (REQ-3): a join with no `Cargo.toml` at its root is not compiled: the gate log says so and
/// the push goes on.
#[test]
fn land_precompile_a_join_without_a_manifest_is_not_run_and_the_push_goes_on() {
    let g = Gate::new();
    g.green("default", "");
    let cards = g.w.many(2, None);
    let tip = g.w.integ();
    let off = take_off(&g.w.project, &tip, "Cargo.toml", "drop the manifest");
    git(&g.w.project, &["update-ref", "refs/heads/integ", &off]);
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["runs"][0]["gate"]["outcome"], json!("green"), "{r}");
    let log = fs::read_to_string(r["runs"][0]["gate"]["log"].as_str().unwrap()).unwrap();
    assert!(
        log.contains("precompile: not run: no Cargo.toml at the root of the join"),
        "{log}"
    );
    assert!(checks_of(&g).is_empty(), "{}", g.cargo_calls());
    assert_eq!(g.pushed().len(), 1);
    g.assert_branches_gone();
}

/// AC-1 (REQ-3): a `cargo` that cannot start is not run: the gate log says so and the push goes on.
#[test]
fn land_precompile_a_cargo_that_cannot_start_is_not_run_and_the_push_goes_on() {
    let g = Gate::new();
    g.green("default", "");
    let empty = g.w.scripts.path().join("no-cargo");
    fs::create_dir_all(&empty).unwrap();
    let path =
        std::env::join_paths([empty, PathBuf::from("/usr/bin"), PathBuf::from("/bin")]).unwrap();
    g.w.extra_env.borrow_mut().push(("PATH", path));
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["runs"][0]["gate"]["outcome"], json!("green"), "{r}");
    let log = fs::read_to_string(r["runs"][0]["gate"]["log"].as_str().unwrap()).unwrap();
    assert!(log.contains("precompile: not run:"), "{log}");
    assert!(log.contains("cargo"), "{log}");
    assert_eq!(g.pushed().len(), 1);
    g.assert_branches_gone();
}

/// AC-1 (REQ-3): a failed run whose output holds no compiler error line (the summary lines
/// `could not compile` and `aborting due to` are none) is not run either: no head is dropped for a
/// reason nobody can read.
#[test]
fn land_precompile_a_failed_run_without_an_error_line_is_not_run() {
    let g = Gate::new();
    g.green("default", "");
    g.w.fake_cargo_doing(
        "case \" $* \" in *\" check \"*) echo 'warning: odd' >&2; echo 'error: could not compile `demo` (lib) due to 1 previous error' >&2; echo 'error: aborting due to 1 previous error' >&2; exit 101;; esac",
    );
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["runs"][0]["gate"]["outcome"], json!("green"), "{r}");
    let log = fs::read_to_string(r["runs"][0]["gate"]["log"].as_str().unwrap()).unwrap();
    assert!(
        log.contains("precompile: not run: a failed run holds no compiler error line"),
        "{log}"
    );
    assert_eq!(g.pushed().len(), 1);
    g.assert_branches_gone();
}
