//! The shared HOME write check against the HOMEs that real commands leave behind, and against the
//! commands its refusal text names. Temporary HOMEs only: nothing of the caller's own HOME is
//! read or written, and no test spells the state folder name (the resolver constants name it).
#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::home_root;
use moai_cli::home_write::{self, HomeWriteRefused, Way};
use moai_cli::state_root::{
    classify_home, GO_BACKUP, GO_STATE_RECEIPT, HOME_MARKER_SCHEMA, MOAI_DIR, NEW_GENERATION,
    NEW_MARKER, RUST_MARKER,
};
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

// Slice 3 of SPEC-20261127-home-write-check: the command table of both slices, run on refused
// and on ready HOMEs, and the ways out of a refused HOME.

use moai_cli::HOME_STATE_DIR;
use std::os::unix::fs::PermissionsExt;

/// The permission reference the apply and revert rows pass.
const APPROVAL: &str = "test-approval";
/// A claim task key no journal holds.
const NO_TASK: &str = "0123456789abcdef";
/// The project id of the claim and ledger fixtures.
const PROJECT_ID: &str = "widgets";
/// The name-switch script the switch step knows, below the checkout's tracked state folder.
const SWITCH_V1: &str = "specs/SPEC-20261119-switch-script-v2/preview/moai.v1";

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

/// One command of the table, ready to run on one HOME.
struct Step {
    exe: PathBuf,
    args: Vec<String>,
    stdin: Option<String>,
}

impl Step {
    fn run(&self, home: &TempHome) -> Output {
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        run(home, &self.exe, &args, self.stdin.as_deref())
    }
}

fn step(package: &Installed, args: &[&str]) -> Step {
    Step {
        exe: package.exe.clone(),
        args: strings(args),
        stdin: None,
    }
}

/// The `result` of a command a fixture needs to succeed.
fn result_of(home: &TempHome, exe: &Path, args: &[&str]) -> Value {
    let v = envelope(run(home, exe, args, None));
    assert_eq!(v["ok"], json!(true), "{args:?}: {v}");
    v["result"].clone()
}

fn text_of(value: &Value) -> String {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not a text: {value}"))
        .to_string()
}

fn home_str(home: &TempHome) -> String {
    home.path().to_str().unwrap().to_string()
}

fn package_str(package: &Installed) -> String {
    package.package.to_str().unwrap().to_string()
}

fn agents_str(package: &Installed) -> String {
    let root = package.package.parent().unwrap().parent().unwrap();
    root.join("agents").to_str().unwrap().to_string()
}

/// The state folder a fixture places files in, as the resolver gives it. Where that is the
/// state folder inside a HOME that has none yet (or an empty one), the earlier folder is made
/// first, so the placed files do not change the generation the HOME is judged.
fn fixture_state(home: &TempHome) -> PathBuf {
    let state = home_root::path(home.path());
    let generation = classify_home(home.path()).generation;
    if state == home.path().join(MOAI_DIR) && matches!(generation, "none" | "empty") {
        fs::create_dir_all(home.path().join(HOME_STATE_DIR)).unwrap();
    }
    home_root::path(home.path())
}

/// An installed build inside the state folder with the earlier name-switch script beside it;
/// returns the binary the switch commands run from.
fn lay_switch(home: &TempHome) -> PathBuf {
    let state = fixture_state(home);
    let folder = state.join("versions/a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    let exe = folder.join("bin/moai");
    common::copy_executable(Path::new(common::MOAI_BIN), &exe);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    trees::copy_tree(&repo.join("skills/moai"), &folder.join("skills/moai"));
    trees::copy_tree(&repo.join("agents"), &folder.join("agents"));
    let script = state.join("path/moai");
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    fs::write(&script, switch_script()).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    exe
}

fn switch_script() -> Vec<u8> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::read(repo.join(MOAI_DIR).join(SWITCH_V1)).unwrap()
}

/// A version folder inside the state folder that holds only the `moai-cli` name.
fn lay_bin_names(home: &TempHome) -> PathBuf {
    let bin = fixture_state(home).join("versions/a/bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("moai-cli");
    common::copy_executable(Path::new(common::MOAI_CLI_BIN), &exe);
    exe
}

/// A private legacy key file in the state folder `dir`, for the key import and the keys layer.
///
/// A ready HOME gets it in `MOAI_DIR`, the one place every build reads it from; that turns a
/// `none` or `empty` HOME into `unknown` before the command runs, and the rows of these two
/// commands assert nothing that depends on the generation. A refused HOME gets it in the
/// earlier folder, which leaves its generation as it is (`MOAI_DIR` may be a file or absent
/// there); the check refuses before any key is read.
fn legacy_key(home: &TempHome, dir: &str) {
    let path = home.path().join(dir).join(".env.glm");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "GLM_API_KEY=DUMMY-VALUE-1\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
}

fn git(home: &TempHome, dir: &Path, args: &[&str]) {
    let mut all = vec![
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.invalid",
    ];
    all.extend_from_slice(args);
    let out = home
        .command_for("git", &all)
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A git project whose claim journal is switched to the HOME: `layout.json` in the project's
/// folder below the state folder. Returns the project and the journal folder.
fn switched_claim_project(home: &TempHome) -> (PathBuf, PathBuf) {
    let project = home.path().join("work").join(PROJECT_ID);
    fs::create_dir_all(project.join(moai_cli::PROJECT_STATE_DIR)).unwrap();
    fs::write(
        project.join(moai_cli::PROJECT_STATE_DIR).join("project.yaml"),
        format!(
            r#"{{"schema_version": 1, "project_id": "{PROJECT_ID}", "purpose": "claim fixture", "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]}}"#
        ),
    )
    .unwrap();
    git(home, &project, &["init", "-q", "-b", "main"]);
    git(
        home,
        &project,
        &["commit", "-q", "--allow-empty", "-m", "base"],
    );
    let pointer = fixture_state(home).join("projects").join(PROJECT_ID);
    fs::create_dir_all(&pointer).unwrap();
    fs::write(pointer.join("layout.json"), "{}").unwrap();
    let journal = moai_cli::layout::switched_dir_in(&project, "claims", Some(home.path()))
        .expect("the journal is switched to the HOME");
    (project, journal)
}

/// Registers the ledger of a new project on a ready HOME.
fn register_ledger(home: &TempHome, package: &Installed) -> String {
    let project = home.project(PROJECT_ID);
    let project = project.to_str().unwrap().to_string();
    let plan = result_of(home, &package.exe, &["ledger-register-plan", &project]);
    let digest = text_of(&plan["plan_digest"]);
    result_of(
        home,
        &package.exe,
        &[
            "ledger-register-apply",
            &project,
            "--plan-digest",
            &digest,
            "--permission-reference",
            APPROVAL,
        ],
    );
    project
}

fn gate_entry(home: &TempHome) -> Vec<String> {
    strings(&[
        &home_str(home),
        "--os",
        "linux",
        "--repo",
        "acme/widgets",
        "--moai-bin",
        "/usr/bin/true",
        "--dir",
        &home_str(home),
        "--path",
        "/usr/bin:/bin",
    ])
}

fn gate_apply_args(home: &TempHome, package: &Installed) -> Vec<String> {
    let mut preview = strings(&["gate-schedule-plan"]);
    preview.extend(gate_entry(home));
    let preview: Vec<&str> = preview.iter().map(String::as_str).collect();
    let digest = text_of(&result_of(home, &package.exe, &preview)["plan_digest"]);
    let mut args = strings(&["gate-schedule-apply"]);
    args.extend(gate_entry(home));
    args.extend(strings(&[
        "--plan-digest",
        &digest,
        "--permission-reference",
        APPROVAL,
    ]));
    args
}

/// The apply command of one of the three host writers, with the digest of a fresh preview.
fn host_apply_args(home: &TempHome, package: &Installed, writer: &str) -> Vec<String> {
    let mut inputs = vec![home_str(home), package_str(package)];
    if writer == "agents-home" {
        inputs.push(agents_str(package));
    }
    let mut preview = vec![format!("{writer}-plan")];
    preview.extend(inputs.clone());
    let preview: Vec<&str> = preview.iter().map(String::as_str).collect();
    let digest = text_of(&result_of(home, &package.exe, &preview)["plan_digest"]);
    let mut args = vec![format!("{writer}-apply")];
    args.extend(inputs);
    args.extend(strings(&[
        "--plan-digest",
        &digest,
        "--permission-reference",
        APPROVAL,
    ]));
    args
}

fn revert_args(home: &TempHome, command: &str, receipt: &str) -> Vec<String> {
    strings(&[
        command,
        &home_str(home),
        "--receipt",
        receipt,
        "--permission-reference",
        APPROVAL,
    ])
}

/// Applies a previewed host write on a ready HOME and returns the revert of that receipt.
fn applied_then_revert(home: &TempHome, package: &Installed, writer: &str) -> Vec<String> {
    let apply = host_apply_args(home, package, writer);
    let apply: Vec<&str> = apply.iter().map(String::as_str).collect();
    let receipt = text_of(&result_of(home, &package.exe, &apply)["receipt"]);
    revert_args(home, &format!("{writer}-revert"), &receipt)
}

/// The command of a row on this HOME. `ready` says whether the HOME takes writes: a revert row
/// then applies first and names that receipt, and a refused HOME gets a receipt id or stamp of
/// the right shape that nothing holds. Every `cli:` name of the scan's entry rows that has a
/// binary command is a label here.
fn prepare(label: &str, home: &TempHome, package: &Installed, ready: bool) -> Step {
    match label {
        "update --confirm" => {
            let preview = result_of(home, &package.exe, &["update"]);
            step(
                package,
                &["update", "--confirm", &text_of(&preview["plan_digest"])],
            )
        }
        "update-apply" => {
            let h = home_str(home);
            let p = package_str(package);
            let plan = result_of(home, &package.exe, &["update-plan", &h, &p]);
            let mut s = step(
                package,
                &[
                    "update-apply",
                    &h,
                    &p,
                    "--plan-digest",
                    &text_of(&plan["plan_digest"]),
                    "--permission-reference",
                    APPROVAL,
                ],
            );
            s.stdin = Some(plan.to_string());
            s
        }
        "update --confirm-switch" => {
            let exe = lay_switch(home);
            let preview = result_of(home, &exe, &["update"]);
            let token = preview["switch"]["confirm_token"].as_str();
            assert!(!ready || token.is_some(), "no switch token: {preview}");
            Step {
                exe,
                args: strings(&[
                    "update",
                    "--confirm-switch",
                    token.unwrap_or("switch:0000000000000000"),
                ]),
                stdin: None,
            }
        }
        "update --revert-switch" => {
            if !ready {
                return step(package, &["update", "--revert-switch", "20261101T000000Z"]);
            }
            let exe = lay_switch(home);
            let preview = result_of(home, &exe, &["update"]);
            let token = text_of(&preview["switch"]["confirm_token"]);
            let applied = result_of(home, &exe, &["update", "--confirm-switch", &token]);
            let stamp = text_of(&applied["switch_result"]["stamp"]);
            Step {
                exe,
                args: strings(&["update", "--revert-switch", &stamp]),
                stdin: None,
            }
        }
        "bin-names-apply" => {
            let exe = lay_bin_names(home);
            let h = home_str(home);
            let plan = result_of(home, &exe, &["bin-names-plan", "--home", &h]);
            Step {
                exe,
                args: strings(&[
                    "bin-names-apply",
                    "--home",
                    &h,
                    "--plan-digest",
                    &text_of(&plan["plan_digest"]),
                    "--permission-reference",
                    APPROVAL,
                    "--now",
                    "2026-11-29T00:00:00Z",
                ]),
                stdin: None,
            }
        }
        "models-revert" => {
            let receipt = if ready {
                let (state, _) = model_stage(home);
                text_of(&state["receipt"])
            } else {
                "models-0".to_string()
            };
            let args = revert_args(home, "models-revert", &receipt);
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            step(package, &args)
        }
        "agents-home-apply" | "home-style-apply" | "home-routing-apply" => {
            let writer = label.trim_end_matches("-apply");
            Step {
                exe: package.exe.clone(),
                args: host_apply_args(home, package, writer),
                stdin: None,
            }
        }
        "agents-home-revert" | "home-style-revert" | "home-routing-revert" => {
            let writer = label.trim_end_matches("-revert");
            let args = if ready {
                applied_then_revert(home, package, writer)
            } else {
                let kind = match writer {
                    "agents-home" => "agents-0",
                    "home-style" => "style-0",
                    _ => "routing-0",
                };
                revert_args(home, label, kind)
            };
            Step {
                exe: package.exe.clone(),
                args,
                stdin: None,
            }
        }
        "language-set" => {
            // The command writes only where the state folder is there, so the refused HOME has
            // one: without it nothing would be written with or without the check.
            if !ready {
                fs::create_dir_all(fixture_state(home)).unwrap();
            }
            step(package, &["language-set", "--home", "en"])
        }
        "star-ask --dismiss" => step(package, &["star-ask", "--dismiss"]),
        "gate-schedule-apply" => Step {
            exe: package.exe.clone(),
            args: gate_apply_args(home, package),
            stdin: None,
        },
        "claim-release" => {
            let (project, _) = switched_claim_project(home);
            step(
                package,
                &[
                    "claim-release",
                    project.to_str().unwrap(),
                    "--task",
                    NO_TASK,
                    "--epoch",
                    "1",
                ],
            )
        }
        "key-set" => key_set_step(package),
        "key-remove" => {
            if ready {
                let out = key_set_step(package).run(home);
                assert!(out.status.success(), "{}", said(&out));
            } else {
                // An entry to remove, so that a run without the check would change the HOME.
                let entry = fixture_state(home).join("vault/_shared/glm.key");
                let folder = entry.parent().unwrap();
                fs::create_dir_all(folder).unwrap();
                fs::write(&entry, "not a real entry\n").unwrap();
                // The vault refuses folders and files that others can read.
                for (path, mode) in [
                    (folder.parent().unwrap(), 0o700),
                    (folder, 0o700),
                    (entry.as_path(), 0o600),
                ] {
                    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
                }
            }
            step(package, &["key-remove", "glm", "--yes", "--shared"])
        }
        "key-import-apply" => {
            legacy_key(home, if ready { MOAI_DIR } else { HOME_STATE_DIR });
            let plan = result_of(home, &package.exe, &["key-import-plan", "glm", "--shared"]);
            step(
                package,
                &[
                    "key-import-apply",
                    "glm",
                    "--shared",
                    "--plan-digest",
                    &text_of(&plan["plan_digest"]),
                    "--permission-reference",
                    APPROVAL,
                ],
            )
        }
        "keys-revert" => {
            let receipt = if ready {
                legacy_key(home, MOAI_DIR);
                let preview = result_of(home, &package.exe, &["update"]);
                let digest = text_of(&preview["plan_digest"]);
                let applied = result_of(home, &package.exe, &["update", "--confirm", &digest]);
                text_of(&applied["keys_result"]["receipt"])
            } else {
                "keys-0".to_string()
            };
            let args = revert_args(home, "keys-revert", &receipt);
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            step(package, &args)
        }
        other => panic!("no such row: {other}"),
    }
}

fn key_set_step(package: &Installed) -> Step {
    let mut s = step(package, &["key-set", "glm", "--shared"]);
    s.stdin = Some("dummy-value\n".to_string());
    s
}

/// The model step of `moai update` run in process: one pick, then yes.
fn model_stage(home: &TempHome) -> (Value, String) {
    let mut out = Vec::new();
    let state = moai_cli::update_models::stage_with(
        home.path(),
        &mut Cursor::new("1\n\n\ny\n"),
        &mut out,
        false,
    );
    (state, String::from_utf8_lossy(&out).into_owned())
}

/// The commands of the table that answer a refused HOME with the check's own text and a
/// non-zero exit. The model step, `star-ask --dismiss` and `card add` answer in their own way
/// and are listed apart.
const PLAIN_ROWS: [&str; 19] = [
    "update --confirm",
    "update-apply",
    "update --confirm-switch",
    "update --revert-switch",
    "bin-names-apply",
    "models-revert",
    "agents-home-apply",
    "agents-home-revert",
    "home-style-apply",
    "home-style-revert",
    "home-routing-apply",
    "home-routing-revert",
    "language-set",
    "gate-schedule-apply",
    "claim-release",
    "key-set",
    "key-remove",
    "key-import-apply",
    "keys-revert",
];

fn refusal_of(home: &TempHome) -> String {
    home_write::check(home.path())
        .expect_err("the fixture is a refused HOME")
        .text(Lang::En)
}

/// A refused HOME made by `make`, proved to be the generation the row names.
fn refused_home(name: &str, make: Fixture) -> TempHome {
    let home = TempHome::new();
    make(&home);
    assert_eq!(classify_home(home.path()).generation, name);
    home
}

/// What is wrong with the answer of a command that had to refuse, one line each.
fn refusal_problems(
    home: &TempHome,
    before: &[common::home::Entry],
    out: &Output,
    expected: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    if out.status.success() {
        problems.push("exit 0".to_string());
    }
    if !said(out).contains(expected) {
        let shown: String = said(out).chars().take(300).collect();
        problems.push(format!("no refusal text: {}", shown.trim()));
    }
    let after = home.snapshot();
    if after != before {
        let had: Vec<&str> = before.iter().map(|e| e.path.as_str()).collect();
        let new: Vec<&str> = after
            .iter()
            .map(|e| e.path.as_str())
            .filter(|p| !had.contains(p))
            .take(3)
            .collect();
        problems.push(format!("HOME changed, new entries {new:?}"));
    }
    problems
}

/// AC-3: every listed write command stops on the four refused generations before its first
/// write. The exceptions follow recorded decisions: the ledger keeps its own refusal (D-16),
/// `star-ask --dismiss` exits 0 with `written: false` (D-10) and `key-remove` without `--yes`
/// still previews.
#[test]
fn a_refused_home_stops_every_listed_write_command_before_its_first_write() {
    let package = installed();
    let mut failures: Vec<String> = Vec::new();
    let mut note = |row: &str, generation: &str, problems: Vec<String>| {
        for p in problems {
            failures.push(format!("{row} [{generation}]: {p}"));
        }
    };
    for (name, make) in REFUSED {
        for label in PLAIN_ROWS {
            let home = refused_home(name, make);
            let s = prepare(label, &home, &package, false);
            assert_eq!(classify_home(home.path()).generation, name, "{label}");
            let expected = refusal_of(&home);
            let before = home.snapshot();
            let out = s.run(&home);
            note(
                label,
                name,
                refusal_problems(&home, &before, &out, &expected),
            );

            if label == "key-remove" {
                let before = home.snapshot();
                let out = run(
                    &home,
                    &package.exe,
                    &["key-remove", "glm", "--shared"],
                    None,
                );
                let mut problems = Vec::new();
                if !out.status.success() {
                    problems.push(format!("the preview failed: {}", said(&out)));
                }
                if home.snapshot() != before {
                    problems.push("the preview changed the HOME".to_string());
                }
                note("key-remove preview", name, problems);
            }
        }

        // The model step, in process.
        let home = refused_home(name, make);
        let expected = refusal_of(&home);
        let before = home.snapshot();
        let (state, _) = model_stage(&home);
        let mut problems = Vec::new();
        if state["state"] != json!("error") || state["message"] != json!(expected) {
            problems.push(format!("answered {state}"));
        }
        if home.snapshot() != before {
            problems.push("HOME changed".to_string());
        }
        note("models stage", name, problems);

        // `star-ask --dismiss` never fails its caller; the reason carries the refusal.
        let home = refused_home(name, make);
        let expected = refusal_of(&home);
        let before = home.snapshot();
        let out = prepare("star-ask --dismiss", &home, &package, false).run(&home);
        let mut problems = Vec::new();
        if !out.status.success() {
            problems.push(format!("non-zero exit: {}", said(&out)));
        }
        let v = envelope(out);
        let dismissed = &v["result"]["dismissed"];
        if dismissed["written"] != json!(false) {
            problems.push(format!("written is not false: {v}"));
        }
        if !dismissed["reason"]
            .as_str()
            .is_some_and(|r| r.contains(&expected))
        {
            problems.push(format!("the reason is not the refusal: {dismissed}"));
        }
        if home.snapshot() != before {
            problems.push("HOME changed".to_string());
        }
        note("star-ask --dismiss", name, problems);

        // `card add`: a refused HOME cannot register a ledger, so it is registered while the
        // HOME takes writes and the files of the refused generation are added after. A command
        // without the check then really writes the ledger.
        let home = TempHome::new();
        home.make_rust_generation();
        let project = register_ledger(&home, &package);
        match name {
            "go" | "mixed" => {
                write(
                    home.path(),
                    &format!("{MOAI_DIR}/user-assets.json"),
                    r#"{"schema_version": 1, "files": {}}"#,
                );
                if name == "go" {
                    fs::remove_file(home.path().join(MOAI_DIR).join(RUST_MARKER)).unwrap();
                }
            }
            "interrupted" => {
                // A marker of this generation outweighs the record of an unfinished move.
                fs::remove_file(home.path().join(MOAI_DIR).join(RUST_MARKER)).unwrap();
                unfinished_move_record(&home);
            }
            _ => newer_marker(&home),
        }
        assert_eq!(classify_home(home.path()).generation, name, "card add");
        let expected = format!(
            "ledger blocked: home_not_ready: ~/{MOAI_DIR} is `{name}`; \
             the ledger waits for the HOME move"
        );
        let before = home.snapshot();
        let out = run(
            &home,
            &package.exe,
            &["card", "add", "--title", "t", "--project", &project],
            None,
        );
        note(
            "card add",
            name,
            refusal_problems(&home, &before, &out, &expected),
        );
    }
    assert!(
        failures.is_empty(),
        "{} problems:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// AC-5: the plan, preview and read-only commands still answer on a refused HOME.
#[test]
fn plan_and_preview_commands_still_answer_on_a_refused_home() {
    let package = installed();
    let p = package_str(&package);
    let agents = agents_str(&package);
    let mut failures: Vec<String> = Vec::new();
    for (name, make) in REFUSED {
        let home = refused_home(name, make);
        let h = home_str(&home);
        let project = home.project(PROJECT_ID).to_str().unwrap().to_string();
        legacy_key(&home, HOME_STATE_DIR);
        assert_eq!(classify_home(home.path()).generation, name);
        let mut gate = strings(&["gate-schedule-plan"]);
        gate.extend(gate_entry(&home));
        let calls: Vec<Vec<String>> = vec![
            strings(&["update"]),
            strings(&["update-plan", &h, &p]),
            strings(&["bin-names-plan", "--home", &h]),
            strings(&["agents-home-plan", &h, &p, &agents]),
            strings(&["home-style-plan", &h, &p]),
            strings(&["home-routing-plan", &h, &p]),
            gate,
            strings(&["key-import-plan", "glm", "--shared"]),
            strings(&["cleanup-plan", &h, &p]),
            strings(&["home-retire-plan", "--home", &h]),
            strings(&["ledger-register-plan", &project]),
            strings(&["ledger-status", &project]),
            strings(&["key-status", "glm", "--shared"]),
            strings(&["key-remove", "glm", "--shared"]),
        ];
        for call in calls {
            let args: Vec<&str> = call.iter().map(String::as_str).collect();
            let before = home.snapshot();
            let out = run(&home, &package.exe, &args, None);
            if !out.status.success() {
                failures.push(format!("{name} {}: {}", args[0], said(&out)));
            }
            if home.snapshot() != before {
                failures.push(format!("{name} {}: the HOME changed", args[0]));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// AC-6: the clean-up step of a Go HOME runs, and the key command passes after it.
#[test]
fn a_go_home_can_use_the_clean_up_step_and_then_write() {
    let package = installed();
    for (user_file, after) in [(false, "empty"), (true, "unknown")] {
        let home = TempHome::new();
        home.make_go_generation();
        if user_file {
            write(home.path(), &format!("{MOAI_DIR}/my notes/n.txt"), "mine\n");
        }
        assert_eq!(classify_home(home.path()).generation, "go");
        let h = home_str(&home);
        let now = "2026-11-29T00:00:00Z";
        let retire = |args: &[&str]| {
            let out = home
                .command_for(&package.exe, args)
                .envs([common::process_table()])
                .current_dir(home.path())
                .stdin(Stdio::null())
                .output()
                .unwrap();
            assert!(out.status.success(), "{after} {args:?}: {}", said(&out));
            assert!(
                !said(&out).contains("Nothing was written."),
                "{after} {args:?}: {}",
                said(&out)
            );
            envelope(out)["result"].clone()
        };
        let plan = retire(&["home-retire-plan", "--home", &h, "--now", now]);
        let digest = text_of(&plan["plan_digest"]);
        retire(&[
            "home-retire-apply",
            "--home",
            &h,
            "--now",
            now,
            "--plan-digest",
            &digest,
            "--permission-reference",
            APPROVAL,
        ]);
        assert_eq!(classify_home(home.path()).generation, after);

        let out = key_set_step(&package).run(&home);
        assert!(out.status.success(), "{after}: {}", said(&out));
        assert!(
            home_root::path(home.path())
                .join("vault/_shared/glm.key")
                .is_file(),
            "{after}"
        );
    }
}

/// The five ready shapes, each with the generation it must be judged.
const READY: [(&str, Fixture); 5] = [
    ("none", |_| {}),
    ("empty", |home| {
        fs::create_dir_all(home.path().join(MOAI_DIR)).unwrap()
    }),
    ("unknown", |home| {
        write(home.path(), &format!("{MOAI_DIR}/notes.txt"), "x")
    }),
    ("rust", TempHome::make_rust_generation),
    ("rust-first", |home| {
        write(
            home.path(),
            &format!("{MOAI_DIR}/{RUST_MARKER}"),
            &json!({"schema_version": HOME_MARKER_SCHEMA, "generation": NEW_GENERATION,
                    "created_by": "test"})
            .to_string(),
        )
    }),
];

/// Runs one table row on a ready HOME and says how its exit or its files differ from what the
/// command did before the check.
fn ready_row(label: &str, home: &TempHome, package: &Installed) -> Result<(), String> {
    let at = |rel: &str| home.path().join(rel);
    let expect = |ok: bool, what: &str| {
        if ok {
            Ok(())
        } else {
            Err(what.to_string())
        }
    };
    let answered = |out: &Output| -> Result<Value, String> {
        if !out.status.success() {
            return Err(format!("non-zero exit: {}", said(out)));
        }
        serde_json::from_slice::<Value>(&out.stdout)
            .map(|v| v["result"].clone())
            .map_err(|_| format!("no JSON answer: {}", said(out)))
    };
    let agent_files = || {
        fs::read_dir(at(".claude/agents/moai"))
            .map(|d| d.count())
            .unwrap_or(0)
    };
    let style = at(".claude/output-styles/MoAI-Style.md");
    let routing = at(".claude/rules/moai.md");

    if label == "models stage" {
        let (state, _) = model_stage(home);
        expect(state["state"] == json!("applied"), &state.to_string())?;
        return expect(
            moai_cli::update_models::settings_path(home.path()).is_file(),
            "no settings file",
        );
    }
    if label == "card add" {
        // An `unknown` HOME holds entries this generation did not make, so the ledger is never
        // registered there and `card add` finds none.
        let blocked = classify_home(home.path()).generation == "unknown";
        let project = if blocked {
            home.project(PROJECT_ID).to_str().unwrap().to_string()
        } else {
            register_ledger(home, package)
        };
        let before = home.snapshot();
        let out = run(
            home,
            &package.exe,
            &["card", "add", "--title", "t", "--project", &project],
            None,
        );
        if blocked {
            expect(!out.status.success(), "card add passed without a ledger")?;
            expect(
                said(&out).contains("ledger-register-plan"),
                &format!("not the missing-ledger answer: {}", said(&out)),
            )?;
            return expect(home.snapshot() == before, "the HOME changed");
        }
        let result = answered(&out)?;
        return expect(result["name"] == json!("C-1"), &result.to_string());
    }

    // Facts read before the command runs.
    let state_before = home_root::path(home.path());
    let marker_expected =
        home_root::is_new_home(home.path()) || home_root::dir(home.path()) == MOAI_DIR;

    let s = prepare(label, home, package, true);
    let before = home.snapshot();
    let out = s.run(home);
    if said(&out).contains("Nothing was written.") {
        return Err(format!("refused: {}", said(&out)));
    }
    let state = home_root::path(home.path());
    match label {
        "update --confirm" => {
            answered(&out)?;
            expect(
                at(".claude/skills/moai/SKILL.md").is_file(),
                "the skill was not installed",
            )
        }
        "update-apply" => {
            answered(&out)?;
            expect(home.snapshot() != before, "nothing was written")
        }
        "update --confirm-switch" => {
            answered(&out)?;
            expect(
                fs::read_link(state.join("path/moai"))
                    .is_ok_and(|t| t == Path::new("../versions/a/bin/moai")),
                "path/moai is not the link",
            )
        }
        "update --revert-switch" => {
            answered(&out)?;
            expect(
                fs::read(state.join("path/moai")).is_ok_and(|b| b == switch_script()),
                "the script did not come back",
            )
        }
        "bin-names-apply" => {
            answered(&out)?;
            expect(
                state.join("versions/a/bin/moai").is_file(),
                "no moai name was made",
            )
        }
        "models-revert" => {
            let r = answered(&out)?;
            expect(r["state"] == json!("reverted"), &r.to_string())
        }
        "agents-home-apply" => {
            let r = answered(&out)?;
            expect(
                r["state"] == json!("applied") && agent_files() > 0,
                &r.to_string(),
            )
        }
        "agents-home-revert" => {
            let r = answered(&out)?;
            expect(
                r["state"] == json!("reverted") && agent_files() == 0,
                &r.to_string(),
            )
        }
        "home-style-apply" => {
            let r = answered(&out)?;
            expect(style.is_file(), &r.to_string())
        }
        "home-style-revert" => {
            let r = answered(&out)?;
            expect(!style.exists(), &r.to_string())
        }
        "home-routing-apply" => {
            let r = answered(&out)?;
            expect(routing.is_file(), &r.to_string())
        }
        "home-routing-revert" => {
            let r = answered(&out)?;
            expect(!routing.exists(), &r.to_string())
        }
        "language-set" => {
            let r = answered(&out)?;
            if state_before.is_dir() {
                let file = state_before.join("config/language.yaml");
                expect(
                    r["written"] == json!(true)
                        && fs::read_to_string(file)
                            .is_ok_and(|t| t == "language:\n  conversation_language: en\n"),
                    &r.to_string(),
                )
            } else {
                expect(
                    r["reason"] == json!("no_home_state") && home.snapshot() == before,
                    &r.to_string(),
                )
            }
        }
        "star-ask --dismiss" => {
            let r = answered(&out)?;
            expect(
                r["dismissed"]["written"] == json!(marker_expected),
                &r.to_string(),
            )?;
            if marker_expected {
                expect(state.join("star-ask-dismissed").is_file(), "no marker file")
            } else {
                expect(home.snapshot() == before, "the HOME changed")
            }
        }
        "gate-schedule-apply" => {
            let r = answered(&out)?;
            expect(
                r["target_path"]
                    .as_str()
                    .is_some_and(|p| Path::new(p).is_file()),
                &r.to_string(),
            )
        }
        "claim-release" => {
            // No claim of that key exists: the answer is `unclaimed`, after the command made
            // the journal folder and its lock.
            let r = answered(&out)?;
            expect(r["outcome"] == json!("unclaimed"), &r.to_string())?;
            let project = home.path().join("work").join(PROJECT_ID);
            let journal = moai_cli::layout::switched_dir_in(&project, "claims", Some(home.path()))
                .ok_or("the journal is not switched")?;
            expect(journal.join(".lock").is_file(), "no journal lock")
        }
        "key-set" | "key-import-apply" => {
            answered(&out)?;
            expect(
                state.join("vault/_shared/glm.key").is_file(),
                "no vault entry",
            )
        }
        "key-remove" => {
            let r = answered(&out)?;
            expect(
                r["removed"] == json!(true) && !state.join("vault/_shared/glm.key").exists(),
                &r.to_string(),
            )
        }
        "keys-revert" => {
            let r = answered(&out)?;
            expect(
                r["reverted"].as_array().is_some_and(|a| !a.is_empty())
                    && !state.join("vault/_shared/glm.key").exists(),
                &r.to_string(),
            )
        }
        other => Err(format!("no expectation for {other}")),
    }
}

/// AC-7: on the five ready generations every command of the two slices exits and writes as it
/// did before the check.
#[test]
fn a_ready_home_is_written_as_before_by_every_listed_command() {
    let package = installed();
    let mut failures: Vec<String> = Vec::new();
    let mut labels = PLAIN_ROWS.to_vec();
    labels.extend(["models stage", "star-ask --dismiss", "card add"]);
    for (name, make) in READY {
        for label in &labels {
            let home = TempHome::new();
            make(&home);
            assert_eq!(classify_home(home.path()).generation, name);
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                ready_row(label, &home, &package)
            }));
            match done {
                Ok(Ok(())) => {}
                Ok(Err(why)) => failures.push(format!("{label} [{name}]: {why}")),
                Err(_) => failures.push(format!("{label} [{name}]: the fixture panicked")),
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} problems:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// AC-8: the two older refusals keep their exact text on the four refused generations.
#[test]
fn the_four_existing_refusals_keep_their_exact_text() {
    for (name, make) in REFUSED {
        let home = refused_home(name, make);
        let verdict = classify_home(home.path());
        let before = home.snapshot();
        assert_eq!(
            home_root::backup_root(home.path()),
            Err(format!(
                "the {MOAI_DIR} folder under HOME cannot take a backup (verdict {name}: {})",
                verdict.reason
            )),
            "{name}"
        );
        let ledger = moai_cli::ledger::register(home.path(), PROJECT_ID).unwrap_err();
        assert_eq!(
            ledger.to_string(),
            format!(
                "ledger blocked: home_not_ready: ~/{MOAI_DIR} is `{name}`; \
                 the ledger waits for the HOME move"
            ),
            "{name}"
        );
        assert_eq!(home.snapshot(), before, "{name}: nothing was written");
    }
}

/// A refused shape of AC-2: its name, how to make it, and the words its English and Korean
/// refusal must hold.
type TextShape = (
    &'static str,
    Fixture,
    &'static [&'static str],
    &'static [&'static str],
);

fn linked_state_folder(home: &TempHome) {
    let target = home.path().join("elsewhere");
    fs::create_dir_all(&target).unwrap();
    std::os::unix::fs::symlink(&target, home.path().join(MOAI_DIR)).unwrap();
}

fn newer_marker(home: &TempHome) {
    write(
        home.path(),
        &format!("{MOAI_DIR}/{NEW_MARKER}"),
        &json!({"schema_version": HOME_MARKER_SCHEMA + 1, "generation": NEW_GENERATION,
                "created_by": "test"})
        .to_string(),
    );
}

fn unreadable_marker(home: &TempHome) {
    write(home.path(), &format!("{MOAI_DIR}/{NEW_MARKER}"), "not json");
}

/// An `interrupted` HOME whose state folder holds the record of a move that did not finish.
fn unfinished_move_record(home: &TempHome) {
    write(
        home.path(),
        &format!("{MOAI_DIR}/backups/20261113T150000Z/{GO_STATE_RECEIPT}"),
        r#"{"state":"applied"}"#,
    );
}

/// AC-2: the refusal starts with "nothing was written", names the way out of its class and uses
/// no internal word.
#[test]
fn the_refusal_text_names_the_way_out_per_class() {
    let shapes: [TextShape; 8] = [
        (
            "go",
            TempHome::make_go_generation,
            &["moai update", "--confirm-home"],
            &["moai update", "--confirm-home"],
        ),
        (
            "mixed",
            mixed_with_a_go_asset_list,
            &["moai update", "--confirm-home"],
            &["moai update", "--confirm-home"],
        ),
        (
            "interrupted by a move",
            TempHome::make_interrupted_generation,
            &[GO_BACKUP, "Rename that folder back"],
            &[GO_BACKUP, "되돌린"],
        ),
        (
            "interrupted with a record",
            unfinished_move_record,
            &["go-state-revert-plan", "--backup"],
            &["go-state-revert-plan", "--backup"],
        ),
        (
            "a link",
            linked_state_folder,
            &["is a link", "Remove the link"],
            &["링크", "지우거나"],
        ),
        (
            "not a folder",
            TempHome::make_refused_generation,
            &["is a file", "Move that file aside"],
            &["파일", "옆으로 옮긴"],
        ),
        (
            "a newer marker",
            newer_marker,
            &["newer moai", "move the folder aside"],
            &["더 새로운 moai", "옆으로 옮긴"],
        ),
        (
            "an unreadable marker",
            unreadable_marker,
            &["cannot be read", "Fix that file or move it aside"],
            &["읽을 수 없어요", "고치거나 옆으로 옮긴"],
        ),
    ];
    let mut refusals: Vec<(&str, HomeWriteRefused, &[&str], &[&str])> = Vec::new();
    for (name, make, english, korean) in shapes {
        let home = TempHome::new();
        make(&home);
        let refused = home_write::check(home.path()).expect_err(name);
        refusals.push((name, refused, english, korean));
    }
    // A layout error cannot come from a real HOME while the layout is the folder itself, so the
    // refusal is built here; only its text is under test.
    let reason = "the layout reason of this test";
    refusals.push((
        "a layout error",
        HomeWriteRefused {
            generation: "refuse",
            way: Way::Layout(reason.to_string()),
        },
        &["the layout reason of this test", "Fix or move that item"],
        &["the layout reason of this test", "고치거나 옮긴"],
    ));
    for (name, refused, english, korean) in refusals {
        let en = refused.text(Lang::En);
        let ko = refused.text(Lang::Ko);
        assert!(en.starts_with("Nothing was written."), "{name}: {en}");
        assert!(ko.starts_with("아무것도 쓰지 않았어요."), "{name}: {ko}");
        for word in english {
            assert!(en.contains(word), "{name}: {word}: {en}");
        }
        for word in korean {
            assert!(ko.contains(word), "{name}: {word}: {ko}");
        }
        for text in [&en, &ko] {
            let lower = text.to_lowercase();
            for internal in ["verdict", "generation_", "classify"] {
                assert!(!lower.contains(internal), "{name}: {internal}: {text}");
            }
        }
    }
}

/// AC-13: from the refusal of an interrupted HOME to a passing write, by the stated steps.
#[test]
fn an_interrupted_home_gets_out_by_the_stated_steps_and_then_writes() {
    let package = installed();
    let home = TempHome::new();
    home.make_interrupted_generation();
    write(
        home.path(),
        &format!("{GO_BACKUP}/user-assets.json"),
        r#"{"schema_version": 1, "files": {}}"#,
    );
    assert_eq!(classify_home(home.path()).generation, "interrupted");
    let expected = refusal_of(&home);
    assert!(expected.contains(GO_BACKUP), "{expected}");
    let before = home.snapshot();
    let out = key_set_step(&package).run(&home);
    assert_eq!(
        refusal_problems(&home, &before, &out, &expected),
        Vec::<String>::new()
    );

    // The step the text names is the person's own.
    fs::rename(home.path().join(GO_BACKUP), home.path().join(MOAI_DIR)).unwrap();
    assert_eq!(classify_home(home.path()).generation, "go");
    let preview = result_of(&home, &package.exe, &["update"]);
    let token = text_of(&preview["home"]["confirm_token"]);
    let out = run(
        &home,
        &package.exe,
        &["update", "--confirm-home", &token],
        None,
    );
    assert!(out.status.success(), "{}", said(&out));
    let out = key_set_step(&package).run(&home);
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        !said(&out).contains("Nothing was written."),
        "{}",
        said(&out)
    );
}

/// One reason of the `refuse` generation: how to make it, the word its text must hold and the
/// step that fixes it, where a person can.
type Reason = (&'static str, Fixture, &'static str, Option<Fixture>);

/// AC-14: each reason names what to fix, and fixing that one thing clears the same command's
/// refusal. A newer marker is checked by its text only; a layout error has no real HOME (see
/// `the_refusal_text_names_the_way_out_per_class`).
#[test]
fn each_refuse_reason_names_what_to_fix_and_the_fix_clears_it() {
    let package = installed();
    let reasons: [Reason; 4] = [
        (
            "a link",
            linked_state_folder,
            "Remove the link",
            Some(|home| {
                fs::remove_file(home.path().join(MOAI_DIR)).unwrap();
                fs::create_dir(home.path().join(MOAI_DIR)).unwrap();
            }),
        ),
        (
            "not a folder",
            TempHome::make_refused_generation,
            "Move that file aside",
            Some(|home| {
                fs::rename(home.path().join(MOAI_DIR), home.path().join("aside")).unwrap();
            }),
        ),
        ("a newer marker", newer_marker, "newer moai", None),
        (
            "an unreadable marker",
            unreadable_marker,
            "marker file",
            Some(|home| {
                fs::rename(
                    home.path().join(MOAI_DIR).join(NEW_MARKER),
                    home.path().join("aside"),
                )
                .unwrap();
            }),
        ),
    ];
    let mut failures: Vec<String> = Vec::new();
    for (name, make, word, fix) in reasons {
        let home = TempHome::new();
        make(&home);
        assert_eq!(classify_home(home.path()).generation, "refuse", "{name}");
        let expected = refusal_of(&home);
        assert!(expected.contains(word), "{name}: {expected}");
        let before = home.snapshot();
        let out = key_set_step(&package).run(&home);
        for problem in refusal_problems(&home, &before, &out, &expected) {
            failures.push(format!("{name}: {problem}"));
        }
        if let Some(fix) = fix {
            fix(&home);
            let out = key_set_step(&package).run(&home);
            if !out.status.success() || said(&out).contains("Nothing was written.") {
                failures.push(format!("{name}: after the fix: {}", said(&out)));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
