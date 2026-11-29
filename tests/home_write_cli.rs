//! The shared HOME write check against the HOMEs that real commands leave behind, and against the
//! commands its refusal text names. Temporary HOMEs only: nothing of the caller's own HOME is
//! read or written, and no test spells the state folder name (the resolver constants name it).
#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::home_write::{self, Way};
use moai_cli::state_root::{classify_home, MOAI_DIR, NEW_MARKER};
use moai_cli::ui_text::Lang;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const PERMISSION: &str = "test-permission-ref";

fn write(home: &Path, rel: &str, body: &str) {
    let path = home.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

/// The JSON envelope a `moai` command printed; a command that printed none fails the test with
/// what it printed.
fn envelope(out: std::process::Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// A HOME that holds a Go project the earlier generation deployed: a manifest with two recorded
/// files, so the move has something to take.
fn go_project_home() -> TempHome {
    let home = TempHome::new();
    let digest = |body: &str| format!("sha256:{:x}", Sha256::digest(body.as_bytes()));
    let section = "a: 1\n";
    let workflow = "# w\n";
    write(
        home.path(),
        &format!("{MOAI_DIR}/config/sections/a.yaml"),
        section,
    );
    write(home.path(), ".claude/workflows/w.md", workflow);
    let record = |body: &str| {
        let hash = digest(body);
        json!({"provenance": "template_managed", "template_hash": hash,
               "deployed_hash": hash, "current_hash": hash})
    };
    let manifest = json!({
        "version": "v3.2.1-rc.6",
        "deployed_at": "2026-11-01T00:00:00Z",
        "files": {
            format!("{MOAI_DIR}/config/sections/a.yaml"): record(section),
            ".claude/workflows/w.md": record(workflow),
        },
    });
    write(
        home.path(),
        &format!("{MOAI_DIR}/manifest.json"),
        &manifest.to_string(),
    );
    home
}

/// Runs the Go folder move on the HOME the way the earlier generation did, then stops it where a
/// crash can: after the receipt is written and before the marker is. Returns the backup stamp.
fn stop_the_move_after_its_receipt(home: &TempHome) -> String {
    let project = home.path().to_str().unwrap();
    let plan = envelope(home.command(&["go-state-plan", project]).output().unwrap());
    assert_eq!(plan["ok"], json!(true), "{plan}");
    let digest = plan["result"]["plan_digest"].as_str().unwrap();
    let applied = envelope(
        home.command(&[
            "go-state-apply",
            project,
            "--plan-digest",
            digest,
            "--permission-reference",
            PERMISSION,
        ])
        .output()
        .unwrap(),
    );
    assert_eq!(applied["ok"], json!(true), "{applied}");
    let stamp = applied["result"]["backup"].as_str().unwrap().to_string();
    fs::remove_file(home.path().join(MOAI_DIR).join(NEW_MARKER)).unwrap();
    stamp
}

#[test]
fn an_interrupted_home_with_a_backup_and_a_receipt_gets_the_revert_preview() {
    let home = go_project_home();
    let stamp = stop_the_move_after_its_receipt(&home);

    // The HOME is what the review found: a Go backup beside a state folder that holds the
    // receipt of the move that did not finish.
    let verdict = classify_home(home.path());
    assert_eq!(verdict.generation, "interrupted", "{verdict:?}");
    assert_eq!(verdict.moai_dir, "folder", "{verdict:?}");
    assert!(!verdict.interrupted.is_empty(), "{verdict:?}");

    // The state folder already exists, so naming a rename back to it cannot help: the way out is
    // the preview of undoing the move.
    let refused = home_write::check(home.path()).unwrap_err();
    assert_eq!(refused.generation, "interrupted");
    assert_eq!(refused.way, Way::FinishRevert, "{refused:?}");
    for text in [refused.text(Lang::En), refused.text(Lang::Ko)] {
        assert!(text.contains("go-state-revert-plan"), "{text}");
        assert!(text.contains("--backup"), "{text}");
    }

    // The command the text names runs in that very state and answers for the stamp the move
    // left, taking the HOME as its project.
    let before = home.snapshot();
    let preview = envelope(
        home.command(&[
            "go-state-revert-plan",
            home.path().to_str().unwrap(),
            "--backup",
            &stamp,
        ])
        .output()
        .unwrap(),
    );
    assert_eq!(preview["ok"], json!(true), "{preview}");
    assert_eq!(home.snapshot(), before, "a preview writes nothing");
}

#[path = "update_adopt_cli/trees.rs"]
#[allow(dead_code)] // this file copies a tree and uses none of the other helpers
mod trees;

use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::process::{Output, Stdio};
use tempfile::TempDir;

/// A HOME that holds this generation's marker and Go files the clean-up step takes away: the
/// Go asset list is one of the Go markers and the step moves it out of the state folder (the
/// shared mixed fixture holds the session registry instead, the one file the step takes out of
/// the shared `state` folder).
fn mixed_with_a_go_asset_list(home: &TempHome) {
    home.make_rust_generation();
    write(
        home.path(),
        &format!("{MOAI_DIR}/user-assets.json"),
        r#"{"schema_version": 1, "files": {}}"#,
    );
}

/// A fixture that makes one refused generation in a temporary HOME.
type Fixture = fn(&TempHome);

/// The four refused generations, each with the fixture that makes it.
const REFUSED: [(&str, Fixture); 4] = [
    ("go", TempHome::make_go_generation),
    ("mixed", mixed_with_a_go_asset_list),
    ("interrupted", TempHome::make_interrupted_generation),
    ("refuse", TempHome::make_refused_generation),
];

/// A copy of this build's binary with the package and the agent sources beside it, outside every
/// HOME, the way an installed version folder is laid out: `moai update` finds both from the
/// binary's own place.
struct Installed {
    _tmp: TempDir,
    exe: PathBuf,
    package: PathBuf,
}

fn installed() -> Installed {
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap().join("versions/v1");
    fs::create_dir_all(root.join("bin")).unwrap();
    let exe = root.join("bin/moai");
    common::copy_executable(Path::new(common::MOAI_BIN), &exe);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let package = root.join("skills/moai");
    trees::copy_tree(&repo.join("skills/moai"), &package);
    trees::copy_tree(&repo.join("agents"), &root.join("agents"));
    Installed {
        _tmp: tmp,
        exe,
        package,
    }
}

/// `exe` run in the HOME the way every command of this file runs: clean environment, the HOME
/// given, no terminal on stdin.
fn run(home: &TempHome, exe: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = home
        .command_for(exe, args)
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .current_dir(home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    if let Some(text) = stdin {
        let _ = pipe.write_all(text.as_bytes());
    }
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The command stopped with a non-zero exit and the refusal of the write check.
fn assert_refused(out: &Output, what: &str) {
    assert!(!out.status.success(), "{what}: {}", said(out));
    assert!(
        said(out).contains("Nothing was written."),
        "{what}: {}",
        said(out)
    );
}

/// The `update-plan` result for `stage` on a clean HOME of its own, the plan `update-apply` is
/// given on stdin.
fn plan_of(exe: &Path, stage: &Path) -> Value {
    let clean = TempHome::new();
    let out = run(
        &clean,
        exe,
        &[
            "update-plan",
            clean.path().to_str().unwrap(),
            stage.to_str().unwrap(),
        ],
        None,
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

#[test]
fn update_confirm_stops_as_a_whole_on_a_refused_home() {
    let package = installed();
    let digest = "0".repeat(64);
    for (name, make) in REFUSED {
        let home = TempHome::new();
        make(&home);
        let before = home.snapshot();
        let out = run(&home, &package.exe, &["update", "--confirm", &digest], None);
        assert_refused(&out, name);
        assert_eq!(home.snapshot(), before, "{name}: nothing was written");

        // Beside the clean-up token of the preview the call still stops before any write: the
        // clean-up step is run on its own first. Only a Go HOME offers that step.
        let preview = envelope(run(&home, &package.exe, &["update"], None));
        let token = preview["result"]["home"]["confirm_token"].as_str();
        assert_eq!(
            token.is_some(),
            name == "go" || name == "mixed",
            "{name}: {preview}"
        );
        if let Some(token) = token {
            let real = preview["result"]["plan_digest"].as_str().unwrap();
            let out = run(
                &home,
                &package.exe,
                &["update", "--confirm", real, "--confirm-home", token],
                None,
            );
            assert_refused(&out, name);
            assert_eq!(home.snapshot(), before, "{name}: nothing was written");
        }

        let out = run(
            &home,
            &package.exe,
            &["update", "--revert-switch", "20261101T000000Z"],
            None,
        );
        assert_refused(&out, name);
        assert_eq!(home.snapshot(), before, "{name}: nothing was written");
    }
}

#[test]
fn update_apply_stops_on_a_refused_home() {
    let package = installed();
    let plan = plan_of(&package.exe, &package.package);
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    for (name, make) in REFUSED {
        let home = TempHome::new();
        make(&home);
        let before = home.snapshot();
        let out = run(
            &home,
            &package.exe,
            &[
                "update-apply",
                home.path().to_str().unwrap(),
                package.package.to_str().unwrap(),
                "--plan-digest",
                &digest,
                "--permission-reference",
                "fixture-approved",
            ],
            Some(&plan.to_string()),
        );
        assert_refused(&out, name);
        assert_eq!(home.snapshot(), before, "{name}: nothing was written");
    }
}

#[test]
fn the_model_step_stops_on_a_refused_home() {
    for (name, make) in REFUSED {
        let home = TempHome::new();
        make(&home);
        let before = home.snapshot();
        let mut out = Vec::new();
        let state = moai_cli::update_models::stage_with(
            home.path(),
            &mut Cursor::new("\n"),
            &mut out,
            false,
        );
        assert_eq!(state["state"], json!("error"), "{name}: {state}");
        assert!(
            state["message"]
                .as_str()
                .unwrap_or_default()
                .starts_with("Nothing was written."),
            "{name}: {state}"
        );
        assert_eq!(home.snapshot(), before, "{name}: nothing was written");
    }
}

#[test]
fn models_revert_stops_on_a_refused_home() {
    for (name, make) in REFUSED {
        let home = TempHome::new();
        make(&home);
        let before = home.snapshot();
        let out = home
            .command(&[
                "models-revert",
                home.path().to_str().unwrap(),
                "--receipt",
                "models-0",
                "--permission-reference",
                "fixture-approved",
            ])
            .output()
            .unwrap();
        assert_refused(&out, name);
        assert_eq!(home.snapshot(), before, "{name}: nothing was written");
    }
}

#[test]
fn bin_names_apply_stops_on_a_refused_home() {
    for (name, make) in REFUSED {
        let home = TempHome::new();
        make(&home);
        let before = home.snapshot();
        let out = home
            .command(&[
                "bin-names-apply",
                "--home",
                home.path().to_str().unwrap(),
                "--plan-digest",
                &"0".repeat(64),
                "--permission-reference",
                "fixture-approved",
            ])
            .output()
            .unwrap();
        assert_refused(&out, name);
        assert_eq!(home.snapshot(), before, "{name}: nothing was written");
    }
}

#[test]
fn update_plan_and_preview_still_answer_on_a_refused_home() {
    let package = installed();
    for (name, make) in REFUSED {
        let home = TempHome::new();
        make(&home);
        let before = home.snapshot();
        let out = run(
            &home,
            &package.exe,
            &[
                "update-plan",
                home.path().to_str().unwrap(),
                package.package.to_str().unwrap(),
            ],
            None,
        );
        assert!(out.status.success(), "{name}: {}", said(&out));
        assert_eq!(home.snapshot(), before, "{name}: a plan writes nothing");
        let out = run(&home, &package.exe, &["update"], None);
        assert!(out.status.success(), "{name}: {}", said(&out));
        assert_eq!(home.snapshot(), before, "{name}: a preview writes nothing");
    }
}

#[test]
fn a_ready_home_still_takes_update_apply() {
    let package = installed();
    let home = TempHome::new();
    home.make_rust_generation();
    let plan_out = run(
        &home,
        &package.exe,
        &[
            "update-plan",
            home.path().to_str().unwrap(),
            package.package.to_str().unwrap(),
        ],
        None,
    );
    let plan = envelope(plan_out);
    assert_eq!(plan["ok"], json!(true), "{plan}");
    let plan = plan["result"].clone();
    let out = run(
        &home,
        &package.exe,
        &[
            "update-apply",
            home.path().to_str().unwrap(),
            package.package.to_str().unwrap(),
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        Some(&plan.to_string()),
    );
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        !said(&out).contains("Nothing was written."),
        "{}",
        said(&out)
    );
}

/// AC-16: the clean-up commands take the write check before their first write.
#[test]
fn the_clean_up_commands_stop_on_a_refused_home() {
    let package = installed();
    let stage = package.package.to_str().unwrap();
    let token = "0".repeat(64);
    for (name, make) in REFUSED {
        let home = TempHome::new();
        make(&home);
        let refusal = home_write::check(home.path()).unwrap_err().text(Lang::En);
        let h = home.path().to_str().unwrap();
        let calls: [&[&str]; 3] = [
            &[
                "cleanup-apply",
                h,
                stage,
                "--confirm-cleanup",
                &token,
                "--permission-reference",
                PERMISSION,
                "--now",
                "2026-11-29T00:00:00Z",
            ],
            &[
                "cleanup-revert",
                h,
                "--stamp",
                "20261129T000000Z",
                "--permission-reference",
                PERMISSION,
            ],
            &["update", "--confirm-cleanup", &token],
        ];
        for args in calls {
            let before = home.snapshot();
            let out = run(&home, &package.exe, args, None);
            assert!(!out.status.success(), "{name} {args:?}: {}", said(&out));
            let v = envelope(out);
            assert!(
                v["error"]["message"]
                    .as_str()
                    .is_some_and(|m| m.contains(&refusal)),
                "{name} {args:?}: {v}"
            );
            assert_eq!(home.snapshot(), before, "{name} {args:?}");
        }
    }
}

/// AC-15: on a Go or mixed HOME the preview shows the clean-up token, the call that also confirms
/// the layer stops before any write, the token alone applies and a fresh `--confirm` passes.
#[test]
fn a_go_home_update_runs_the_clean_up_first_and_then_confirms() {
    let package = installed();
    let shapes: [(&str, Fixture); 3] = [
        ("go", TempHome::make_go_generation),
        ("mixed with a Go asset list", mixed_with_a_go_asset_list),
        (
            "mixed with the session registry",
            TempHome::make_mixed_generation,
        ),
    ];
    for (name, make) in shapes {
        let home = TempHome::new();
        make(&home);
        let preview = envelope(run(&home, &package.exe, &["update"], None));
        let token = preview["result"]["home"]["confirm_token"]
            .as_str()
            .unwrap_or_else(|| panic!("{name}: no clean-up token: {preview}"));
        let digest = preview["result"]["plan_digest"].as_str().unwrap();
        let before = home.snapshot();
        let out = run(
            &home,
            &package.exe,
            &["update", "--confirm", digest, "--confirm-home", token],
            None,
        );
        assert_refused(&out, name);
        assert_eq!(home.snapshot(), before, "{name}: nothing was written");

        let out = run(
            &home,
            &package.exe,
            &["update", "--confirm-home", token],
            None,
        );
        assert!(out.status.success(), "{name}: {}", said(&out));
        let preview = envelope(run(&home, &package.exe, &["update"], None));
        let digest = preview["result"]["plan_digest"].as_str().unwrap();
        let out = run(&home, &package.exe, &["update", "--confirm", digest], None);
        assert!(out.status.success(), "{name}: {}", said(&out));
        assert!(
            !said(&out).contains("Nothing was written."),
            "{name}: {}",
            said(&out)
        );
    }
}
