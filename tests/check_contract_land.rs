//! What the paths that land start of a contract's checks while slice 3 is not in
//! (SPEC-20261231-project-check-contract AC-18): every declared check of every stage with its
//! `command`, whatever pass records exist. The landing paths run the check in process with the
//! full selection; the bare command here takes the same one.
#![cfg_attr(windows, allow(dead_code, unused_imports))]

mod common;
use common::git::{git, git_ok};
use moai_cli::check_affected::{contract_run, Pick};
use moai_cli::check_contract::{RunOpts, Stage};
use moai_cli::state_root::MOAI_DIR;
use serde_json::{json, Value};
use std::fs;
use std::process::{Command, Stdio};
use tempfile::TempDir;

#[test]
fn slice_guard_only_a_card_run_reads_records() {
    let card = RunOpts {
        up_to: Stage::Change,
        read_records: true,
        use_quick: true,
    };
    assert_eq!(contract_run(Pick::Card, false), card);
    assert_eq!(
        contract_run(Pick::Lane, false),
        RunOpts {
            read_records: false,
            ..card
        }
    );
    // The full selection is the bare run, `--full`, the single landing, land-sync and the
    // batch; a caller's narrowed selection is the batch's delta run.
    for run in [
        contract_run(Pick::Full, false),
        contract_run(Pick::Full, true),
        contract_run(Pick::Card, true),
        contract_run(Pick::Lane, true),
    ] {
        assert_eq!(run, RunOpts::EVERY);
    }
}

#[test]
#[cfg(unix)]
fn slice_guard_a_bare_run_starts_every_check_with_its_command_despite_records() {
    let (repo, home, side) = (
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
    );
    fs::create_dir_all(home.path().join(MOAI_DIR).join("projects/demo")).unwrap();
    fs::write(
        side.path().join("limits.json"),
        r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    )
    .unwrap();
    let root = repo.path();
    git_ok(root, &["init", "-q", "-b", "main"]);
    git_ok(root, &["config", "user.email", "t@example.invalid"]);
    git_ok(root, &["config", "user.name", "t"]);
    let log = side.path().join("calls.log");
    let fake = |word: &str| {
        format!(
            "echo \"{word} $(git rev-parse --show-prefix)\" >> '{}'",
            log.display()
        )
    };
    let profile = json!({
        "schema_version": 2,
        "project_id": "demo",
        "purpose": "A workspace",
        "tools": ["Node"],
        "development_methods": ["TDD"],
        "hosts": ["claude"],
        "structure": {
            "layout": "monorepo",
            "packages": [
                {"id": "web", "path": "apps/web", "kind": "app"},
                {"id": "ui", "path": "packages/ui", "kind": "package"}
            ]
        },
        "checks": [
            {"id": "unit", "command": fake("unit"), "each": "package", "quick": fake("quick")},
            {"id": "e2e", "command": fake("e2e"), "stage": "landing"},
            {"id": "pack", "command": fake("pack"), "stage": "release"},
            {"id": "soak", "command": fake("soak"), "stage": "full"}
        ]
    });
    for (rel, text) in [
        (".gitignore", "target/\n".to_string()),
        ("apps/web/index.ts", "a\n".to_string()),
        ("packages/ui/index.ts", "a\n".to_string()),
        (
            &format!("{MOAI_DIR}/project.yaml"),
            serde_json::to_string_pretty(&profile).unwrap(),
        ),
    ] {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    git_ok(root, &["add", "-A"]);
    git_ok(root, &["commit", "-q", "-m", "base"]);
    let head = git(root, &["rev-parse", "HEAD"]).trim().to_string();
    let run = |pick: &[&str]| -> Vec<String> {
        let _ = fs::remove_file(&log);
        let out = Command::new(crate::common::MOAI_BIN)
            .args(["check", "affected", &format!("{head}..{head}")])
            .args(["--keep-going", "--dir"])
            .arg(root)
            .arg("--slot-dir")
            .arg(side.path())
            .args(pick)
            .env("HOME", home.path())
            .env_remove("MOAI_HOME")
            .env_remove("CARGO_TARGET_DIR")
            .env("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let answer: Value = serde_json::from_str(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or(""),
        )
        .unwrap();
        assert_eq!(answer["ok"], true, "{answer}");
        let mut calls: Vec<String> = fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect();
        calls.sort();
        calls
    };
    let every = [
        "e2e ",
        "pack ",
        "soak ",
        "unit apps/web/",
        "unit packages/ui/",
    ];
    // A card run first, so a pass of both unit instances is on record.
    assert_eq!(run(&["--card"]), ["quick apps/web/", "quick packages/ui/"]);
    assert_eq!(run(&[]), every);
    // Every check now has a recorded pass, and the run starts all of them again.
    assert_eq!(run(&[]), every);
    assert_eq!(run(&["--full"]), every);
}
