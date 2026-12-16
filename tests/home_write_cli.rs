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

/// The four refused generations in a shape whose state folder can hold files. A switched store or
/// a pointer cannot be placed in the `interrupted` and `refuse` shapes of [`REFUSED`]: the first
/// has no state folder and the second has a file in its place.
const REFUSED_WITH_STATE: [(&str, Fixture); 4] = [
    ("go", TempHome::make_go_generation),
    ("mixed", mixed_with_a_go_asset_list),
    ("interrupted", unfinished_move_record),
    ("refuse", newer_marker),
];

/// The two shapes of [`REFUSED`] that [`REFUSED_WITH_STATE`] replaces.
const NO_STATE_FOLDER: [(&str, Fixture); 2] = [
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
        .env("PATH", common::git::path_env())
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

/// Runs `work` on every item, a few at a time (at most eight, at least two). The items must be
/// independent: the rows of this file each make a HOME of their own. A panic in `work` fails the
/// test after the other items have run, as the panic of a plain loop would.
fn each_in_parallel<T: Sync>(items: &[T], work: impl Fn(&T) + Sync) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .clamp(2, 8);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::SeqCst)) {
                    work(item);
                }
            });
        }
    });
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

/// A HOME that takes writes answers a switch token that is not the preview's as before: the
/// write check passes and the token comparison answers, with the switch on offer.
#[test]
fn a_ready_home_answers_a_wrong_switch_token_as_before() {
    let home = TempHome::new();
    home.make_rust_generation();
    let exe = lay_switch(&home);
    let preview = result_of(&home, &exe, &["update"]);
    assert!(
        preview["switch"]["confirm_token"].is_string(),
        "no switch token: {preview}"
    );
    let before = home.snapshot();
    let out = run(
        &home,
        &exe,
        &["update", "--confirm-switch", "switch:0000000000000000"],
        None,
    );
    assert!(!out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains("the switch token differs from the preview's"),
        "{}",
        said(&out)
    );
    assert_eq!(home.snapshot(), before, "nothing was written");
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

use moai_cli::home_state_retire::EARLIER_HOME_STATE;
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

/// The folder a fixture places state files in: the one the resolver answers. In a `none` or
/// `empty` HOME the files make the verdict `unknown`, which still takes writes. A refused HOME
/// with no state folder (`interrupted`) or with a file in its place (`refuse`) can hold no state,
/// and making one would change its verdict: there the files go under the earlier folder name,
/// where no command looks.
fn fixture_state(home: &TempHome) -> PathBuf {
    let verdict = classify_home(home.path());
    let holds = match verdict.moai_dir {
        "folder" | "link" => true,
        "absent" => verdict.generation == "none",
        _ => false,
    };
    if holds {
        home_root::path(home.path())
    } else {
        home.path().join(EARLIER_HOME_STATE)
    }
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
    common::copy_executable(Path::new(common::MOAI_BIN), &exe);
    exe
}

/// A private legacy key file in the state folder `dir`, for the key import and the keys layer.
///
/// It goes where [`fixture_state`] puts state: the state folder, the one place the key import
/// reads it from. That turns a `none` or `empty` HOME into `unknown` before the command runs, and
/// the rows of these two commands assert nothing that depends on the generation. Where a refused
/// HOME can hold no state folder, the check refuses before any key is looked for.
fn legacy_key(home: &TempHome) {
    let path = fixture_state(home).join(".env.glm");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "GLM_API_KEY=DUMMY-VALUE-1\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
}

fn git(home: &TempHome, dir: &Path, args: &[&str]) {
    // No automatic maintenance or gc: git runs it detached after a commit, and its
    // `.git/objects/maintenance.lock` would show up as a HOME change in the strict comparisons.
    let mut all = vec![
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "maintenance.auto=false",
        "-c",
        "gc.auto=0",
        "-c",
        "gc.autoDetach=false",
    ];
    all.extend_from_slice(args);
    let out = home
        .command_for("git", &all)
        .env("PATH", common::git::path_env())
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

/// A git project with a fixed id and one commit, its claim journal on the project side.
fn claim_project(home: &TempHome) -> PathBuf {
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
    // Kept in the repository's own config too, so a git the command under test starts runs no
    // maintenance either.
    git(home, &project, &["config", "maintenance.auto", "false"]);
    git(home, &project, &["config", "gc.auto", "0"]);
    git(
        home,
        &project,
        &["commit", "-q", "--allow-empty", "-m", "base"],
    );
    project
}

/// A [`claim_project`] whose claim journal is switched to the HOME: `layout.json` in the
/// project's folder below the state folder. Returns the project and the journal folder.
fn switched_claim_project(home: &TempHome) -> (PathBuf, PathBuf) {
    let project = claim_project(home);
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
            // The command writes only where the state folder is there, so the refused HOME gets
            // one where it can hold it; the folder shapes are what shows the check at work.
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
        "key-use" => {
            if ready {
                // The command runs in the HOME, which becomes the project whose binding it
                // writes.
                git(home, home.path(), &["init", "-q", "-b", "main"]);
                let mut named = step(package, &["key-set", "glm", "--name", "work"]);
                named.stdin = Some("dummy-value\n".to_string());
                let out = named.run(home);
                assert!(out.status.success(), "{}", said(&out));
            }
            step(package, &["key-use", "glm", "work"])
        }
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
        "bundle add" => step(package, &["bundle", "add", "backend"]),
        "bundle remove" => {
            // A ready HOME gets the pack first, so that the removal has files to take.
            if ready {
                let out = step(package, &["bundle", "add", "backend"]).run(home);
                assert!(out.status.success(), "{}", said(&out));
            }
            step(package, &["bundle", "remove", "backend"])
        }
        "key-import-apply" => {
            legacy_key(home);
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
                legacy_key(home);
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
        &mut Cursor::new("1\n\n\n\n\ny\n"),
        &mut out,
        false,
    );
    (state, String::from_utf8_lossy(&out).into_owned())
}

/// The commands of the table that answer a refused HOME with the check's own text and a
/// non-zero exit. The model step, `star-ask --dismiss` and `card add` answer in their own way
/// and are listed apart.
const PLAIN_ROWS: [&str; 22] = [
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
    "key-use",
    "key-remove",
    "key-import-apply",
    "keys-revert",
    "bundle add",
    "bundle remove",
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

/// What differs between two snapshots of the HOME, in words: the entries that are new, the ones
/// that are gone, and for an entry in both what changed (kind, length, bytes or modification
/// time), at most five of each. A run that failed on "HOME changed" with no new entry once left
/// nothing to read (a release Linux run); this names the entry and the field.
fn home_changes(before: &[common::home::Entry], after: &[common::home::Entry]) -> String {
    let find = |list: &'_ [common::home::Entry], path: &str| -> Option<common::home::Entry> {
        list.iter().find(|e| e.path == path).cloned()
    };
    let new: Vec<&str> = after
        .iter()
        .filter(|e| find(before, &e.path).is_none())
        .map(|e| e.path.as_str())
        .take(5)
        .collect();
    let gone: Vec<&str> = before
        .iter()
        .filter(|e| find(after, &e.path).is_none())
        .map(|e| e.path.as_str())
        .take(5)
        .collect();
    let changed: Vec<String> = after
        .iter()
        .filter_map(|now| {
            let was = find(before, &now.path)?;
            let mut fields = Vec::new();
            if was.kind != now.kind {
                fields.push(format!("kind {} -> {}", was.kind, now.kind));
            }
            if was.len != now.len {
                fields.push(format!("len {} -> {}", was.len, now.len));
            }
            if was.bytes != now.bytes {
                fields.push("bytes".to_string());
            }
            if was.mtime_ns != now.mtime_ns {
                fields.push("mtime".to_string());
            }
            (!fields.is_empty()).then(|| format!("{} ({})", now.path, fields.join(", ")))
        })
        .take(5)
        .collect();
    format!("new entries {new:?}, gone {gone:?}, changed {changed:?}")
}

/// The words of a "HOME changed" failure name the entry and the field, also when no entry is new.
#[test]
fn home_changes_names_the_entry_and_the_field() {
    let entry = |path: &str, kind: &'static str, len: u64, mtime_ns: u128, bytes: &[u8]| {
        common::home::Entry {
            path: path.to_string(),
            kind,
            len,
            mtime_ns,
            bytes: bytes.to_vec(),
        }
    };
    let before = vec![
        entry("work", "dir", 64, 1, b""),
        entry("work/a", "file", 1, 1, b"x"),
        entry("gone", "file", 0, 1, b""),
    ];
    let after = vec![
        entry("work", "dir", 64, 2, b""),
        entry("work/a", "file", 2, 1, b"xy"),
        entry("fresh", "file", 0, 1, b""),
    ];
    let said = home_changes(&before, &after);
    assert!(said.contains(r#"new entries ["fresh"]"#), "{said}");
    assert!(said.contains(r#"gone ["gone"]"#), "{said}");
    assert!(said.contains("work (mtime)"), "{said}");
    assert!(said.contains("work/a (len 1 -> 2, bytes)"), "{said}");
    // The same snapshot names nothing.
    assert_eq!(
        home_changes(&before, &before),
        r#"new entries [], gone [], changed []"#
    );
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
        // Whether the HOME is still changing after the command ended tells a writer that
        // outlives it (a git child of the fixture) from the command's own write.
        std::thread::sleep(std::time::Duration::from_millis(500));
        let later = home.snapshot();
        problems.push(format!(
            "HOME changed, {}; still changing half a second later: {}",
            home_changes(before, &after),
            later != after
        ));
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
    let failures = std::sync::Mutex::new(Vec::<String>::new());
    let note = |row: &str, generation: &str, problems: Vec<String>| {
        let mut failures = failures.lock().unwrap();
        for p in problems {
            failures.push(format!("{row} [{generation}]: {p}"));
        }
    };
    // `interrupted` and `refuse` run a second time with a state folder, so that a command
    // without the check would find there what it writes. Every pair of a shape and a command
    // makes a HOME of its own and shares only the read-only installed copy, so the pairs run a
    // few at a time: each check is the one it was, and only the waiting on the spawned commands
    // overlaps.
    let mut pairs: Vec<(&str, Fixture, &str)> = Vec::new();
    for (name, make) in REFUSED
        .into_iter()
        .chain(REFUSED_WITH_STATE.into_iter().skip(2))
    {
        for label in PLAIN_ROWS {
            pairs.push((name, make, label));
        }
    }
    each_in_parallel(&pairs, |&(name, make, label)| {
        {
            let home = refused_home(name, make);
            // A claim journal is switched into the HOME by a file in the state folder: a shape
            // without that folder has no HOME journal to refuse (the project side runs below).
            if label == "claim-release" && !home.path().join(MOAI_DIR).is_dir() {
                return;
            }
            let s = prepare(label, &home, &package, false);
            assert_eq!(classify_home(home.path()).generation, name, "{label}");
            let expected = refusal_of(&home);
            let before = home.snapshot();
            let out = s.run(&home);
            let shape = if home.path().join(MOAI_DIR).is_dir() {
                name.to_string()
            } else {
                format!("{name}, no state folder")
            };
            note(
                label,
                &shape,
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
    });

    each_in_parallel(&REFUSED, |&(name, make)| {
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
        turn_refused(&home, name);
        let expected = ledger_refusal(&home, name);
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
            ledger_refusal_problems(&home, &before, &out, &expected),
        );

        // The writers of slice 4 answer with the check's own text.
        for label in SLICE4_ROWS {
            let (home, case) = refused_case(label, name, make, &package);
            assert_eq!(classify_home(home.path()).generation, name, "{label}");
            let expected = refusal_of(&home);
            let before = home.snapshot();
            let out = case.run(&home, &package);
            let mut problems = refusal_problems(&home, &before, &out, &expected);
            if case.host_marker().is_some_and(|m| m.exists()) {
                problems.push("the host was started".to_string());
            }
            note(label, name, problems);
        }

        // The ledger writers keep the ledger's sentence and add the check's text below it.
        for label in LEDGER_ROWS {
            let (home, case) = refused_case(label, name, make, &package);
            assert_eq!(classify_home(home.path()).generation, name, "{label}");
            let expected = ledger_refusal(&home, name);
            let before = home.snapshot();
            let out = case.run(&home, &package);
            note(
                label,
                name,
                ledger_refusal_problems(&home, &before, &out, &expected),
            );
        }

        // Hook receipts and edit diagnostics skip the HOME write and nothing else (D-8).
        let home = refused_home(name, make);
        note("hook receipt", name, hook_receipt_problems(&home));
    });

    // Edit diagnostics are turned on by a config file in the state folder.
    for (name, make) in REFUSED_WITH_STATE {
        let home = refused_home(name, make);
        note("edit diagnostics", name, edit_diagnostics_problems(&home));
    }

    // Without a state folder a claim stays on the project side and the diagnostics hook has no
    // config; neither makes anything under the HOME.
    for (name, make) in NO_STATE_FOLDER {
        let home = refused_home(name, make);
        let project = claim_project(&home);
        // The project of this fixture lies under the HOME folder: its own files are left out.
        let outside_project = |home: &TempHome| {
            let mut entries = home.snapshot();
            entries.retain(|e| e.path != "work" && !e.path.starts_with("work/"));
            entries
        };
        let before = outside_project(&home);
        let out = run(
            &home,
            &package.exe,
            &[
                "claim-release",
                project.to_str().unwrap(),
                "--task",
                NO_TASK,
                "--epoch",
                "1",
            ],
            None,
        );
        let mut problems = Vec::new();
        if !out.status.success() {
            problems.push(format!("non-zero exit: {}", said(&out)));
        }
        if outside_project(&home) != before {
            problems.push("HOME changed".to_string());
        }
        let journal = moai_cli::clone_root::path(&project.join(".git")).join("claims");
        if !journal.join(".lock").is_file() {
            problems.push("no journal lock on the project side".to_string());
        }
        note("claim-release on the project side", name, problems);

        let home = refused_home(name, make);
        let (_tmp, project) = hook_project(&home);
        let before = home.snapshot();
        let out = dispatch(&home, &project, "edit-diagnostics", &written(&project));
        let mut problems = Vec::new();
        if !out.status.success() {
            problems.push(format!("non-zero exit: {}", said(&out)));
        }
        if home.snapshot() != before {
            problems.push("HOME changed".to_string());
        }
        note("edit diagnostics without a config", name, problems);
    }
    let mut failures = failures.into_inner().unwrap();
    failures.sort();
    assert!(
        failures.is_empty(),
        "{} problems:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// A plan or preview command of AC-5 with the words it runs; the caller adds its input.
fn asked(home: &TempHome, args: &[&str]) -> Case {
    let mut case = Case::new(home);
    case.envs
        .push(("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()));
    case.set(args);
    case
}

/// The command words of a case, without its paths and flags; a launch preview has only flags.
fn command_words(case: &Case) -> String {
    let launch = case.args.first().is_some_and(|a| a == "cc");
    case.args
        .iter()
        .take_while(|a| launch || (!a.starts_with('-') && !a.starts_with('/')))
        .cloned()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Previews that do not answer on one of the fresh refused HOMEs, each with what they say: the
/// five rows AC-5 names as exceptions (D-33). Their reader meets a HOME without the folder it
/// reads, and they leave the HOME as it was.
const UNANSWERED: [(&str, &str, &str); 5] = [
    ("interrupted", "tidy-plan", NO_FOLDER),
    ("interrupted", "tidy-inventory", NO_FOLDER),
    ("refuse", "tidy-plan", NO_FOLDER),
    ("refuse", "tidy-inventory", NO_FOLDER),
    // A file stands where the state folder belongs, and the read is named a write failure.
    ("refuse", "card orchestrate plan", "Not a directory"),
];

/// What the tidy previews say of a HOME that has no state folder.
const NO_FOLDER: &str = "folder under";

/// A repository with one commit of `files`, the branch `integ` and a remote-tracking `main`.
fn committed_repo(home: &TempHome, repo: &Path, files: &[(String, &str)]) {
    fs::create_dir_all(repo).unwrap();
    git(home, repo, &["init", "-q", "-b", "main"]);
    for (rel, body) in files {
        write(repo, rel, body);
    }
    git(home, repo, &["add", "."]);
    git(home, repo, &["commit", "-q", "-m", "base"]);
    git(home, repo, &["branch", "integ"]);
    git(
        home,
        repo,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
}

fn head_of(home: &TempHome, repo: &Path) -> String {
    let out = home
        .command_for("git", &["rev-parse", "HEAD"])
        .env("PATH", common::git::path_env())
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", said(&out));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A synthetic migration HOME below a temporary folder, with the request its preview reads.
/// The commands accept such a folder only; the process HOME stays the one of the row.
fn synthetic_migration(case: &mut Case) -> (PathBuf, PathBuf, Value) {
    const CONFIG: &str = "{\"language\":\"ko\"}";
    let tmp = case.folder();
    let synthetic = tmp.join("synthetic");
    let source = format!("{MOAI_DIR}/config/language.json");
    write(&synthetic, &source, CONFIG);
    fs::write(
        synthetic.join(moai_cli::migrate::SYNTHETIC_MARKER),
        moai_cli::migrate::SYNTHETIC_MARKER_TEXT,
    )
    .unwrap();
    let request = json!({
        "hosts": ["Claude"],
        "mode": "Default",
        "go_release": {"version": "v3.2.1", "sha256": [moai_cli::migrate::hash(CONFIG.as_bytes())]},
        "selections": [{
            "source": source,
            "target": format!("{EARLIER_HOME_STATE}/imports/language.json"),
            "recorded_sha256": moai_cli::migrate::hash(CONFIG.as_bytes()),
            "project_current": Value::Null,
        }],
    });
    (tmp, synthetic, request)
}

/// The previews that need no earlier write into the HOME. Project files sit in the HOME, so a
/// preview that wrote one would show in the snapshot; the repositories sit outside it, because
/// git itself may refresh an index it only reads.
fn previews(home: &TempHome, package: &Installed, keep: &mut Case) -> Vec<Case> {
    let h = home_str(home);
    let package_dir = package_str(package);
    let state = moai_cli::PROJECT_STATE_DIR;
    let mut cases = Vec::new();

    let mut gate = strings(&["gate-schedule-plan"]);
    gate.extend(gate_entry(home));
    let gate: Vec<&str> = gate.iter().map(String::as_str).collect();
    let agents = agents_str(package);
    let registered = home.project(PROJECT_ID);
    let registered = registered.to_str().unwrap();
    for args in [
        &["update"][..],
        &["update-plan", &h, &package_dir],
        &["bin-names-plan", "--home", &h],
        &["agents-home-plan", &h, &package_dir, &agents],
        &["home-style-plan", &h, &package_dir],
        &["home-routing-plan", &h, &package_dir],
        &gate,
        &["key-import-plan", "glm", "--shared"],
        &["cleanup-plan", &h, &package_dir],
        &["home-retire-plan", "--home", &h],
        &["home-state-plan", "--home", &h],
        &["home-archive-plan", "--home", &h],
        &["tidy-plan", &h],
        &["tidy-inventory", &h],
        &["recovery-plan", &h],
        &["ledger-register-plan", registered],
        &["ledger-status", registered],
        &["key-status", "glm", "--shared"],
        &["key-remove", "glm", "--shared"],
        &["key-which", "glm"],
    ] {
        cases.push(asked(home, args));
    }

    let store = store_project(home, "preview", false);
    let s = store.to_str().unwrap();
    let profile = fs::read_to_string(store.join(state).join("project.yaml")).unwrap();
    for (plan, _, request) in project_changes() {
        let mut case = asked(home, &[plan, s]);
        case.stdin = Some(request.map_or_else(|| profile.clone(), |r| r.to_string()));
        cases.push(case);
    }
    let mut settings = asked(home, &["claude-settings-plan", s]);
    settings.stdin = Some(json!({"outputStyle": "MoAI-Style"}).to_string());
    cases.push(settings);
    for launch in [&["cc", "--dry-run"][..], &["cc", "-l", "--dry-run"]] {
        let mut case = asked(home, &[]);
        launcher_inputs(home, &mut case);
        case.set(launch);
        cases.push(case);
    }
    for args in [
        &["project-update-plan", s][..],
        &["secret-deny-plan", s],
        &["hooks-plan", s, "--host", "claude"],
        &["go-hooks-plan", s],
        &["go-settings-plan", s],
        &["go-state-plan", s],
        &["card", "orchestrate", "plan", s],
    ] {
        cases.push(asked(home, args));
    }
    let mut skill = asked(home, &["project-skill-plan", s]);
    skill.stdin = Some(
        json!({"protocol_version": 1, "opt_in": true, "project_root": "ignored", "home": null,
               "hosts": ["claude"], "source_dir": package_dir})
        .to_string(),
    );
    cases.push(skill);
    let mut import = asked(
        home,
        &[
            "card-import-plan",
            s,
            "--from",
            "github",
            "--repo",
            "acme/widgets",
        ],
    );
    issue_host(&mut import);
    cases.push(import);

    let scoped = store_project(home, "preview-scoped", false);
    let scoped_profile = scoped.join(state).join("project.yaml");
    let mut value: Value = serde_json::from_slice(&fs::read(&scoped_profile).unwrap()).unwrap();
    value["scopes"] = json!([{"name": "web", "paths": ["apps/web"]}]);
    fs::write(&scoped_profile, value.to_string()).unwrap();
    write(&scoped, "pnpm-lock.yaml", "");
    write(&scoped, "apps/web/package.json", "{}");
    cases.push(asked(
        home,
        &[
            "worktree-install-plan",
            scoped.to_str().unwrap(),
            "--scope",
            "web",
        ],
    ));

    let outside = keep.folder();
    let repo = outside.join("repo");
    let git_profile = profile.replace("\"preview\"", "\"preview-git\"");
    committed_repo(
        home,
        &repo,
        &[
            (format!("{state}/project.yaml"), git_profile.as_str()),
            (format!("{state}/reports/sub/a.md"), "a"),
            ("AGENTS.md".to_string(), "# Notes\n"),
            ("AGENTS.local.md".to_string(), "mine\n"),
        ],
    );
    let r = repo.to_str().unwrap();
    for args in [
        &["work-flow-plan", "--project", r][..],
        &["agents-merge-plan", r],
        &["claude-md-plan", r],
        &["git-hooks-plan", r],
        &["reports-move-plan", r],
        &["layout-plan", r],
        &["worktree-gc-plan", r, "--integration-ref", "integ"],
        &["branch-gc-plan", r, "--integration-ref", "integ"],
        &["optimize-plan", r, "--integration-ref", "integ"],
        &["hygiene-plan", r, "--integration-ref", "integ"],
        &["worktree-move-plan", r],
        &["worktree-slot", "plan", "--project", r],
        &["card", "guard-repoint", "--project", r],
        &["baseline-inventory", r],
    ] {
        cases.push(asked(home, args));
    }

    let goal = outside.join("goal.json");
    fs::write(
        &goal,
        json!({"schema_version": 1, "action": "set", "text": "Land the open cards",
               "end_condition": "no startable card", "exclusions": [], "source": "user"})
        .to_string(),
    )
    .unwrap();
    cases.push(asked(
        home,
        &["goal-plan", r, "--request", goal.to_str().unwrap()],
    ));

    let head = head_of(home, &repo);
    let record = outside.join("record.json");
    fs::write(
        &record,
        json!({"schema_version": 1,
               "task_ref": {"provider": "github", "host": "github.com", "owner": "acme",
                            "repo": "widgets", "repository_id": 101, "issue_id": 7001,
                            "issue_number": 1},
               "task_key": "aaaaaaaaaaaaaaaa", "logical_key": "06-C",
               "owner": {"kind": "session", "id": "agent-1-0dd806"}, "epoch": 1,
               "base_revision": head,
               "worktree": {"common_dir": "/x/.git", "git_dir": "/x/.git", "path": "/x",
                            "head": head},
               "write_scope": ["src/worktree.rs"],
               "spec_ref": {"id": "SPEC-RC1-06-C", "revision": "proposed", "digest": "sha256:abc"},
               "comment_id": 6_721_450_649_i64,
               "claim_token": "Moai-Claim: 1#6721450649",
               "lease_until": "2026-11-08T15:25:00Z", "state": "running", "effects": [],
               "last_observed_at": "2026-11-08T12:00:00Z"})
        .to_string(),
    )
    .unwrap();
    let comment = outside.join("comment.json");
    fs::write(
        &comment,
        json!({"id": 6_721_450_649_i64,
               "body": "> relay\n\nmoai-claim: session=agent-1-0dd806 epoch=1 \
                        lease_until=2026-11-08T15:25:00Z"})
        .to_string(),
    )
    .unwrap();
    cases.push(asked(
        home,
        &[
            "worktree-plan",
            r,
            "--branch-prefix",
            "topic",
            "--record",
            record.to_str().unwrap(),
            "--claim-comment",
            comment.to_str().unwrap(),
        ],
    ));

    let archive = outside.join("archive");
    committed_repo(
        home,
        &archive,
        &[(
            format!("{state}/specs/SPEC-CLI/spec.md"),
            "---\nstatus: completed\n---\n# SPEC-CLI\n",
        )],
    );
    cases.push(asked(home, &["archive-plan", archive.to_str().unwrap()]));

    let skill_file = ".claude/skills/moai-prj-demo/SKILL.md";
    let body = "---\nname: moai-prj-demo\ndescription: demo\n---\n# Demo\n";
    let improve = outside.join("improve");
    write(&improve, skill_file, body);
    write(
        &improve,
        &format!("{state}/manifests/generation.json"),
        &json!({"owned_files": [{"path": skill_file, "kind": "x",
                "section_id": "generation:project-skill:claude:demo",
                "baseline_sha256": format!("{:x}", Sha256::digest(body.as_bytes()))}]})
        .to_string(),
    );
    let item = json!({"op": "add", "id": "run-check", "rule": "Run the check first.",
                      "reason": "A skipped check was claimed.", "source": ["note 1"]})
    .to_string();
    cases.push(asked(
        home,
        &[
            "improve-plan",
            improve.to_str().unwrap(),
            "--target",
            skill_file,
            "--item",
            &item,
        ],
    ));

    let bare = outside.join("bare.git");
    let work = outside.join("work-clone");
    committed_repo(home, &work, &[("a.txt".to_string(), "a\n")]);
    git(home, &work, &["switch", "-q", "-c", "issue/1-x"]);
    write(&work, "x.txt", "x\n");
    git(home, &work, &["add", "x.txt"]);
    git(home, &work, &["commit", "-q", "-m", "head"]);
    let pr_head = head_of(home, &work);
    let (w, b) = (work.to_str().unwrap(), bare.to_str().unwrap());
    git(home, &outside, &["clone", "-q", "--bare", w, b]);
    let clone = outside.join("clone");
    let c = clone.to_str().unwrap();
    git(home, &outside, &["clone", "-q", b, c]);
    let tmp_root = keep.folder();
    cases.push(asked(
        home,
        &[
            "audit-clone-plan",
            c,
            "--pr",
            "1",
            "--head",
            &pr_head,
            "--head-branch",
            "issue/1-x",
            "--base-branch",
            "main",
            "--tmp-root",
            tmp_root.to_str().unwrap(),
        ],
    ));

    let labelled = outside.join("labelled");
    write(
        &labelled,
        ".github/moai/labels.yml",
        "schema_version: 2\nlabels:\n- name: type:feature\n  color: a2eeef\n  \
         description: New feature or behaviour\n",
    );
    let mut labels = asked(home, &["labels-plan", labelled.to_str().unwrap()]);
    let gh = keep.folder().join("gh-stub");
    common::write_executable(&gh, "#!/bin/sh\nprintf 'HTTP/2.0 200 OK\\r\\n\\r\\n[]'\n");
    labels
        .envs
        .push(("MOAI_FORGE_GH_BIN".to_string(), gh.display().to_string()));
    labels.stdin =
        Some(json!({"schema_version": 1, "owner": "acme", "repo": "widgets"}).to_string());
    cases.push(labels);

    let mut migration = asked(home, &[]);
    let (tmp, synthetic, request) = synthetic_migration(&mut migration);
    migration.set(&["migrate-plan", synthetic.to_str().unwrap()]);
    migration
        .envs
        .push(("TMPDIR".to_string(), tmp.display().to_string()));
    migration.stdin = Some(request.to_string());
    cases.push(migration);

    cases
}

/// The previews that read something in the HOME: it takes the earlier commands' writes while it
/// is ready and is then turned into the refused generation, which keeps a state folder. Also
/// returns the registered project and the folder of the moved project.
fn previews_of_earlier_writes(
    package: &Installed,
    name: &str,
) -> (TempHome, String, Vec<Case>, TempHome) {
    let home = TempHome::new();
    home.make_rust_generation();
    let h = home_str(&home);
    let project = register_ledger(&home, package);
    let mut import = Case::new(&home);
    import_command(&home, package, &mut import, &project);
    let out = import.run(&home, package);
    assert!(out.status.success(), "{}", said(&out));
    let stamp = "20261129T000000Z";
    write(
        home.path(),
        &format!(
            "{MOAI_DIR}/{}/{stamp}/{}",
            moai_cli::update_cleanup::ARCHIVE_DIR,
            moai_cli::update_cleanup::RECEIPT
        ),
        r#"{"schema_version": 1, "operation": "cleanup", "items": []}"#,
    );

    let mut migration = asked(&home, &[]);
    let (tmp, synthetic, request) = synthetic_migration(&mut migration);
    let m = synthetic.to_str().unwrap().to_string();
    migration
        .envs
        .push(("TMPDIR".to_string(), tmp.display().to_string()));
    migration.stdin = Some(request.to_string());
    migration.set(&["migrate-plan", &m]);
    let plan = envelope(migration.run(&home, package))["result"].clone();
    let digest = text_of(&plan["plan_digest"]);
    migration.stdin = Some(plan["plan"].to_string());
    migration.set(&[
        "migrate-apply",
        &m,
        "--plan-digest",
        &digest,
        "--permission-reference",
        APPROVAL,
    ]);
    let out = migration.run(&home, package);
    assert!(out.status.success(), "{}", said(&out));
    migration.stdin = None;
    migration.set(&["migrate-recovery-plan", &m, "--backup", &digest]);

    let go_project = go_project_home();
    let g = home_str(&go_project);
    let plan = result_of(&home, &package.exe, &["go-state-plan", &g]);
    let applied = result_of(
        &home,
        &package.exe,
        &[
            "go-state-apply",
            &g,
            "--plan-digest",
            &text_of(&plan["plan_digest"]),
            "--permission-reference",
            PERMISSION,
        ],
    );
    let backup = text_of(&applied["backup"]);

    turn_refused(&home, name);
    let mut summary = asked(
        &home,
        &[
            "card-summary-plan",
            &project,
            "--card",
            "C-1",
            "--to",
            "github",
        ],
    );
    issue_host(&mut summary);
    let cases = vec![
        asked(&home, &["cleanup-revert-plan", &h, "--stamp", stamp]),
        asked(&home, &["go-state-revert-plan", &g, "--backup", &backup]),
        migration,
        summary,
        asked(&home, &["card", "orchestrate", "plan", &project]),
        asked(&home, &["tidy-plan", &h]),
        asked(&home, &["tidy-inventory", &h]),
    ];
    (home, project, cases, go_project)
}

/// The two ledger exceptions of AC-5: the ledger answers with its own refusal. Called after the
/// other previews ran, because the recovery's fixture damages the ledger.
fn ledger_exceptions(home: &TempHome, project: &str) -> [Case; 2] {
    let mut kept = Case::new(home);
    let source = ledger_copy(home, &mut kept);
    let mut recover = asked(
        home,
        &[
            "ledger-recover-plan",
            project,
            "--source",
            &source,
            "--now",
            ROW_TIME,
        ],
    );
    recover.kept.append(&mut kept.kept);
    let sweep = asked(
        home,
        &[
            "card",
            "sweep",
            "--dry-run",
            "--by",
            "leader",
            "--project",
            project,
        ],
    );
    [recover, sweep]
}

/// What is wrong with a preview that had to answer and leave the HOME alone.
fn preview_problems(home: &TempHome, package: &Installed, name: &str, case: &Case) -> Vec<String> {
    let words = command_words(case);
    let mut problems = Vec::new();
    let before = home.snapshot();
    let out = case.run(home, package);
    if !out.status.success() {
        let shown: String = said(&out).chars().take(400).collect();
        problems.push(format!("{name} {words}: {}", shown.trim()));
    }
    if home.snapshot() != before {
        problems.push(format!("{name} {words}: the HOME changed"));
    }
    problems
}

/// What is wrong with a preview of [`UNANSWERED`]: it must still say the same and leave the
/// HOME alone.
fn unanswered_problems(
    home: &TempHome,
    package: &Installed,
    name: &str,
    case: &Case,
    said_before: &str,
) -> Vec<String> {
    let before = home.snapshot();
    let out = case.run(home, package);
    refusal_problems(home, &before, &out, said_before)
        .into_iter()
        .map(|p| format!("{name} {}: {p}", command_words(case)))
        .collect()
}

/// AC-5: the plan, preview and read-only commands still answer on a refused HOME and leave it
/// as it was. The approved exceptions are `ledger-recover-plan`, `card sweep --dry-run` and the
/// rows of [`UNANSWERED`].
#[test]
fn plan_and_preview_commands_still_answer_on_a_refused_home() {
    let package = installed();
    let mut failures: Vec<String> = Vec::new();
    for (name, make) in REFUSED {
        let home = refused_home(name, make);
        legacy_key(&home);
        let mut keep = Case::new(&home);
        let cases = previews(&home, &package, &mut keep);
        assert_eq!(classify_home(home.path()).generation, name);
        for case in &cases {
            let words = command_words(case);
            let unanswered = UNANSWERED
                .iter()
                .find(|(g, command, _)| *g == name && *command == words);
            failures.extend(match unanswered {
                Some((_, _, text)) => unanswered_problems(&home, &package, name, case, text),
                None => preview_problems(&home, &package, name, case),
            });
        }

        let (turned, project, cases, _moved) = previews_of_earlier_writes(&package, name);
        for case in &cases {
            failures.extend(preview_problems(&turned, &package, name, case));
        }
        let expected = ledger_refusal(&turned, name);
        for case in &ledger_exceptions(&turned, &project) {
            let before = turned.snapshot();
            let out = case.run(&turned, &package);
            for problem in ledger_refusal_problems(&turned, &before, &out, &expected) {
                failures.push(format!("{name} {}: {problem}", command_words(case)));
            }
        }
    }
    // A ready HOME without a state folder gets the same answer from the tidy previews, so that
    // answer is not the write check's.
    let none = TempHome::new();
    let h = home_str(&none);
    for command in ["tidy-plan", "tidy-inventory"] {
        let case = asked(&none, &[command, &h]);
        failures.extend(unanswered_problems(
            &none, &package, "none", &case, NO_FOLDER,
        ));
    }
    assert!(
        failures.is_empty(),
        "{} problems:\n{}",
        failures.len(),
        failures.join("\n")
    );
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
        "key-use" => {
            let r = answered(&out)?;
            let record = r["path"].as_str().unwrap_or_default();
            expect(
                r["written"] == json!(true)
                    && Path::new(record).starts_with(state.join("vault"))
                    && fs::read_to_string(record).is_ok_and(|t| t == "work\n"),
                &r.to_string(),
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
        "bundle add" => {
            answered(&out)?;
            expect(
                at(".claude/skills/moai-domain-backend/SKILL.md").is_file(),
                "the pack skill was not installed",
            )
        }
        "bundle remove" => {
            answered(&out)?;
            expect(
                !at(".claude/skills/moai-domain-backend/SKILL.md").exists(),
                "the pack skill was not removed",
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
    let failures = std::sync::Mutex::new(Vec::<String>::new());
    let mut labels = PLAIN_ROWS.to_vec();
    labels.extend(["models stage", "star-ask --dismiss", "card add"]);
    labels.extend(SLICE4_ROWS);
    labels.extend(LEDGER_ROWS);
    labels.extend(["hook receipt", "edit diagnostics"]);
    // Every pair of a generation and a command makes a HOME of its own and shares only the
    // read-only installed copy, so the pairs run a few at a time: each check is the one it was,
    // and only the waiting on the spawned commands overlaps.
    let mut pairs: Vec<(&str, Fixture, &str)> = Vec::new();
    for (name, make) in READY {
        for label in &labels {
            pairs.push((name, make, *label));
        }
    }
    each_in_parallel(&pairs, |&(name, make, label)| {
        let home = TempHome::new();
        make(&home);
        assert_eq!(classify_home(home.path()).generation, name);
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if SLICE4_ROWS.contains(&label) || LEDGER_ROWS.contains(&label) {
                ready_slice4_row(label, &home, &package)
            } else if label == "hook receipt" {
                ready_hook_receipt(&home)
            } else if label == "edit diagnostics" {
                ready_edit_diagnostics(&home)
            } else {
                ready_row(label, &home, &package)
            }
        }));
        let problem = match done {
            Ok(Ok(())) => return,
            Ok(Err(why)) => format!("{label} [{name}]: {why}"),
            Err(_) => format!("{label} [{name}]: the fixture panicked"),
        };
        failures.lock().unwrap().push(problem);
    });
    let mut failures = failures.into_inner().unwrap();
    failures.sort();
    assert!(
        failures.is_empty(),
        "{} problems:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// AC-8: the two older refusals keep their exact text on the four refused generations; the
/// ledger's sentence is followed by the check's own line (REQ-27).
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
        assert_eq!(ledger.to_string(), ledger_refusal(&home, name), "{name}");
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

// Revision 6 and slice 4 of SPEC-20261127-home-write-check: the ledger's added line, the
// remaining writers of HOME, and the dangerous path.

/// The slice-4 commands that answer a refused HOME with the check's own text.
const SLICE4_ROWS: [&str; 9] = [
    "build-number next",
    "hygiene-apply",
    "reports-move-apply",
    "recovery-apply",
    "home-archive-apply",
    "home-archive-revert",
    "layout-apply",
    "cc -l",
    "cc -a",
];

/// The ledger writers with no row of their own before: the ledger's sentence, then the check's
/// text.
const LEDGER_ROWS: [&str; 3] = [
    "card-import-apply",
    "ledger-register-apply",
    "ledger-recover-apply",
];

/// The time the archive and ledger recovery rows name.
const ROW_TIME: &str = "2026-11-23T12:00:00Z";
/// A digest of the right shape that no plan has.
const NO_DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The ledger's refusal of a HOME that is not ready: its sentence, then the check's text.
fn ledger_refusal(home: &TempHome, generation: &str) -> String {
    format!(
        "ledger blocked: home_not_ready: ~/{MOAI_DIR} is `{generation}`; \
         the ledger waits for the HOME move\n{}",
        refusal_of(home)
    )
}

/// What is wrong with a refused ledger write: it exits non-zero, its message holds `expected`
/// and the HOME is unchanged.
fn ledger_refusal_problems(
    home: &TempHome,
    before: &[common::home::Entry],
    out: &Output,
    expected: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    if out.status.success() {
        problems.push("exit 0".to_string());
    }
    let answer = serde_json::from_slice::<Value>(&out.stdout).unwrap_or(Value::Null);
    if !answer["error"]["message"]
        .as_str()
        .is_some_and(|m| m.contains(expected))
    {
        let shown: String = said(out).chars().take(400).collect();
        problems.push(format!("no ledger refusal: {}", shown.trim()));
    }
    if home.snapshot() != before {
        problems.push("HOME changed".to_string());
    }
    problems
}

/// Turns a HOME of this generation into one of the four refused generations by adding what that
/// generation is judged by; what a fixture wrote before stays.
fn turn_refused(home: &TempHome, name: &str) {
    let marker = home.path().join(MOAI_DIR).join(RUST_MARKER);
    match name {
        "go" | "mixed" => {
            write(
                home.path(),
                &format!("{MOAI_DIR}/user-assets.json"),
                r#"{"schema_version": 1, "files": {}}"#,
            );
            if name == "go" {
                fs::remove_file(marker).unwrap();
            }
        }
        "interrupted" => {
            // A marker of this generation outweighs the record of an unfinished move.
            fs::remove_file(marker).unwrap();
            unfinished_move_record(home);
        }
        _ => newer_marker(home),
    }
    assert_eq!(classify_home(home.path()).generation, name);
}

/// A command of a slice-4 row with the folder it runs from, its extra environment and the
/// temporary folders its inputs live in, which are outside the HOME.
struct Case {
    args: Vec<String>,
    stdin: Option<String>,
    cwd: PathBuf,
    envs: Vec<(String, String)>,
    kept: Vec<TempDir>,
}

impl Case {
    fn new(home: &TempHome) -> Case {
        let (name, value) = common::process_table();
        Case {
            args: Vec::new(),
            stdin: None,
            cwd: home.path().to_path_buf(),
            envs: vec![(name.to_string(), value.to_string())],
            kept: Vec::new(),
        }
    }

    /// A temporary folder that lives as long as the case.
    fn folder(&mut self) -> PathBuf {
        let tmp = tempfile::Builder::new()
            .prefix("moai-test-host-")
            .tempdir()
            .unwrap();
        let path = fs::canonicalize(tmp.path()).unwrap();
        self.kept.push(tmp);
        path
    }

    fn set(&mut self, args: &[&str]) {
        self.args = strings(args);
    }

    fn command(&self, home: &TempHome, exe: &Path, args: &[&str]) -> std::process::Command {
        let mut cmd = home.command_for(exe, args);
        cmd.env("PATH", common::git::path_env())
            .env("LC_ALL", "C")
            .envs(self.envs.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .current_dir(&self.cwd);
        cmd
    }

    /// Any other command of the same package in the same surroundings, for a fixture.
    fn ask(&self, home: &TempHome, package: &Installed, args: &[&str]) -> Output {
        self.command(home, &package.exe, args)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn run(&self, home: &TempHome, package: &Installed) -> Output {
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        let mut child = self
            .command(home, &package.exe, &args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        if let Some(text) = &self.stdin {
            let _ = pipe.write_all(text.as_bytes());
        }
        drop(pipe);
        child.wait_with_output().unwrap()
    }

    /// The `plan_digest` of a preview, or a digest no plan has where the preview does not
    /// answer on this HOME.
    fn digest_of(&self, home: &TempHome, package: &Installed, preview: &[&str]) -> String {
        let out = self.ask(home, package, preview);
        serde_json::from_slice::<Value>(&out.stdout)
            .ok()
            .and_then(|v| v["result"]["plan_digest"].as_str().map(str::to_string))
            .unwrap_or_else(|| NO_DIGEST.to_string())
    }

    /// The file the stub host leaves when a launcher row starts it.
    fn host_marker(&self) -> Option<PathBuf> {
        self.envs
            .iter()
            .find(|(k, _)| k == "MOAI_TEST_HOST_MARKER")
            .map(|(_, v)| PathBuf::from(v))
    }
}

/// A repository with one commit and one merged, clean worktree beside it, and a temporary folder
/// with one tagged build output: what the hygiene apply moves into the HOME.
fn hygiene_inputs(home: &TempHome, case: &mut Case) -> (PathBuf, PathBuf) {
    let root = case.folder();
    let repo = root.join("repo");
    let tmp = root.join("tmp");
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(tmp.join("build-idle/debug/deps")).unwrap();
    git(home, &repo, &["init", "-q", "-b", "main"]);
    git(
        home,
        &repo,
        &["commit", "-q", "--allow-empty", "-m", "base"],
    );
    let worktree = root.join("wt-merged");
    git(
        home,
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "merged",
            worktree.to_str().unwrap(),
        ],
    );
    fs::write(
        tmp.join("build-idle/CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .unwrap();
    fs::write(tmp.join("build-idle/debug/deps/lib.rlib"), [7u8; 4096]).unwrap();
    (repo, tmp)
}

/// A repository with one untracked report file in the earlier project folder.
fn report_repo(home: &TempHome, case: &mut Case) -> PathBuf {
    let repo = case.folder();
    git(home, &repo, &["init", "-q", "-b", "main"]);
    git(
        home,
        &repo,
        &["commit", "-q", "--allow-empty", "-m", "base"],
    );
    write(
        &repo,
        &format!("{}/reports/sub/a.md", moai_cli::PROJECT_STATE_DIR),
        "a",
    );
    repo
}

/// A git project with a profile and one receipt file: what the layout apply copies to the HOME.
fn layout_project(home: &TempHome, case: &mut Case) -> PathBuf {
    let project = case.folder();
    git(home, &project, &["init", "-q", "-b", "main"]);
    write(
        &project,
        &format!("{}/project.yaml", moai_cli::PROJECT_STATE_DIR),
        &format!(
            r#"{{"schema_version": 1, "project_id": "{PROJECT_ID}", "purpose": "layout fixture", "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]}}"#
        ),
    );
    write(
        &project,
        &format!("{}/receipts/req-1.json", moai_cli::PROJECT_STATE_DIR),
        "{\"r\":1}",
    );
    // The apply locks the claim journal; without the folder that lock changes the plan.
    fs::create_dir_all(
        project
            .join(".git")
            .join(moai_cli::PROJECT_STATE_DIR)
            .join("claims"),
    )
    .unwrap();
    project
}

/// An initialized git project outside the HOME and a stub `claude` on PATH, so that a launcher
/// row starts no real host.
fn launcher_inputs(home: &TempHome, case: &mut Case) {
    let project = case.folder();
    git(home, &project, &["init", "-q"]);
    let settings = moai_cli::state_root::path(&project, "project.yaml");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(settings, "{}\n").unwrap();
    stub_host(case, project);
}

/// A launcher case in `project`, left as it is: the host is a stub that notes that it started.
fn stub_host(case: &mut Case, project: PathBuf) {
    let bin = case.folder();
    common::write_executable(
        &bin.join("claude"),
        "#!/bin/sh\nprintf started > \"$MOAI_TEST_HOST_MARKER\"\nexit 0\n",
    );
    case.envs.extend([
        ("PATH".to_string(), common::git::path_env_with(&[&bin])),
        (
            "MOAI_TEST_HOST_MARKER".to_string(),
            project.join("host-started").display().to_string(),
        ),
        (
            "ANTHROPIC_AUTH_TOKEN".to_string(),
            "moai-test-dummy-not-real".to_string(),
        ),
    ]);
    case.cwd = project;
}

/// A project whose build number the command records in the HOME. The project's state folder is
/// made only where `with_record_folder` says the HOME keeps its generation with it.
fn build_number_inputs(home: &TempHome, case: &mut Case, with_record_folder: bool) -> PathBuf {
    let project = case.folder();
    write(
        &project,
        &format!("{}/project.yaml", moai_cli::PROJECT_STATE_DIR),
        &format!("{{\"schema_version\":2,\"project_id\":\"{PROJECT_ID}\"}}\n"),
    );
    fs::write(project.join("HEADVER"), "4\n").unwrap();
    // SPEC-20261212-dev-build-version: `build-number next` reads the release tags of the
    // project's `origin`, so the fixture project is a repository whose `origin` is a bare one.
    let origin = case.folder();
    common::git::git_ok(&origin, &["init", "-q", "--bare"]);
    common::git::git_ok(&project, &["init", "-q"]);
    common::git::git_ok(
        &project,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    if with_record_folder {
        let record = moai_cli::ledger::location::project_dir(home.path(), PROJECT_ID).unwrap();
        fs::create_dir_all(record).unwrap();
    }
    project
}

/// An installed Claude package at v1 whose next apply stopped midway: the file already holds the
/// new bytes and the receipt is still pending. Returns the installed file.
fn crashed_install(home: &TempHome, package: &Installed, case: &mut Case) -> PathBuf {
    const OLD: &str = "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody v1\n";
    const NEW: &str = "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody v2\n";
    let stage = case.folder();
    fs::write(stage.join("SKILL.md"), OLD).unwrap();
    let h = home_str(home);
    let s = stage.to_str().unwrap();
    let plan = result_of(home, &package.exe, &["update-plan", &h, s]);
    let digest = text_of(&plan["plan_digest"]);
    let applied = envelope(run(
        home,
        &package.exe,
        &[
            "update-apply",
            &h,
            s,
            "--plan-digest",
            &digest,
            "--permission-reference",
            APPROVAL,
        ],
        Some(&plan.to_string()),
    ));
    assert_eq!(applied["ok"], json!(true), "{applied}");
    let installed = home.path().join(".claude/skills/moai/SKILL.md");
    let hosts: Vec<PathBuf> = fs::read_dir(home_root::path(home.path()).join("installations"))
        .unwrap()
        .map(|e| e.unwrap().path().join("hosts/moai/claude.json"))
        .filter(|p| p.is_file())
        .collect();
    assert_eq!(hosts.len(), 1, "{hosts:?}");
    let mut receipt: Value = serde_json::from_slice(&fs::read(&hosts[0]).unwrap()).unwrap();
    receipt["status"] = json!("pending");
    receipt["operation"] = json!("update.apply");
    receipt["finished_at"] = Value::Null;
    receipt["version_before"] = receipt["package_version"].clone();
    receipt["entries"] = json!([{
        "path": "SKILL.md", "action": "update",
        "before_sha256": moai_cli::digest(OLD.as_bytes()),
        "after_sha256": moai_cli::digest(NEW.as_bytes()),
        "published": true, "error": null
    }]);
    fs::write(&hosts[0], serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    // The copy of the earlier bytes the recovery restores from.
    let digest = moai_cli::digest(OLD.as_bytes());
    let known = hosts[0].with_extension("").join("known-good");
    fs::create_dir_all(&known).unwrap();
    fs::write(known.join(digest.trim_start_matches("sha256:")), OLD).unwrap();
    fs::write(&installed, NEW).unwrap();
    installed
}

/// The `recovery-apply` command for the preview of this HOME, the plan on stdin. Where the
/// preview does not answer, a plan of a clean HOME stands in.
fn recovery_command(home: &TempHome, package: &Installed, case: &mut Case) {
    let h = home_str(home);
    let preview = |home: &TempHome| {
        let h = home_str(home);
        serde_json::from_slice::<Value>(
            &run(home, &package.exe, &["recovery-plan", &h], None).stdout,
        )
        .ok()
        .map(|v| v["result"].clone())
        .filter(|r| r.is_object())
    };
    let plan = preview(home)
        .or_else(|| preview(&TempHome::new()))
        .expect("recovery-plan answers on a clean HOME");
    case.set(&[
        "recovery-apply",
        &h,
        "--plan-digest",
        &text_of(&plan["plan_digest"]),
        "--permission-reference",
        APPROVAL,
    ]);
    case.stdin = Some(plan.to_string());
}

/// The `home-archive-apply` command for the preview of this HOME.
fn archive_command(home: &TempHome, package: &Installed, case: &mut Case) {
    let h = home_str(home);
    let digest = case.digest_of(
        home,
        package,
        &["home-archive-plan", "--home", &h, "--now", ROW_TIME],
    );
    case.set(&[
        "home-archive-apply",
        "--home",
        &h,
        "--now",
        ROW_TIME,
        "--plan-digest",
        &digest,
        "--permission-reference",
        APPROVAL,
    ]);
}

fn earlier_file(home: &TempHome) {
    write(
        home.path(),
        &format!("{EARLIER_HOME_STATE}/note.txt"),
        "mine\n",
    );
}

/// A stub `gh` outside the HOME that serves one open issue with an acceptance table.
fn issue_host(case: &mut Case) {
    let dir = case.folder();
    let issues = json!([{
        "number": 1, "title": "Add login",
        "body": "Why\n\n| # | criterion | check |\n|---|---|---|\n| AC1 | it works | run it |\n",
        "labels": [], "user": {"login": "alice"}, "author_association": "OWNER",
        "created_at": "2026-11-01T00:00:00Z", "updated_at": "2026-11-02T00:00:00Z"
    }]);
    fs::write(dir.join("issues.json"), issues.to_string()).unwrap();
    let gh = dir.join("gh-stub");
    common::write_executable(
        &gh,
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\ncase \"$last\" in\n\
             */issues/*/comments*) printf 'HTTP/2.0 200 OK\\r\\n\\r\\n[]';;\n\
             *issues?state=open*) printf 'HTTP/2.0 200 OK\\r\\n\\r\\n'; cat '{dir}/issues.json';;\n\
             *) printf 'HTTP/2.0 404 Not Found\\r\\n\\r\\n{{}}'; exit 1;;\nesac\n",
            dir = dir.display()
        ),
    );
    case.envs
        .push(("MOAI_FORGE_GH_BIN".to_string(), gh.display().to_string()));
}

fn import_command(home: &TempHome, package: &Installed, case: &mut Case, project: &str) {
    issue_host(case);
    let source = ["--from", "github", "--repo", "acme/widgets"];
    let mut preview = vec!["card-import-plan", project];
    preview.extend(source);
    let digest = case.digest_of(home, package, &preview);
    let mut args = vec!["card-import-apply", project];
    args.extend(source);
    args.extend(["--plan-digest", &digest, "--permission-reference", APPROVAL]);
    case.set(&args);
}

fn register_command(home: &TempHome, package: &Installed, case: &mut Case, project: &str) {
    let digest = case.digest_of(home, package, &["ledger-register-plan", project]);
    case.set(&[
        "ledger-register-apply",
        project,
        "--plan-digest",
        &digest,
        "--permission-reference",
        APPROVAL,
    ]);
}

/// A copy of the registered ledger of `PROJECT_ID`, outside the HOME; the ledger itself is then
/// damaged, which is what a recovery is for. Without a ledger the copy names no file.
fn ledger_copy(home: &TempHome, case: &mut Case) -> String {
    let copy = case.folder().join("ledger-copy.db");
    let ledger = moai_cli::ledger::ledger_path(home.path(), PROJECT_ID).unwrap();
    if ledger.is_file() {
        fs::copy(&ledger, &copy).unwrap();
        let mut file = fs::OpenOptions::new().write(true).open(&ledger).unwrap();
        file.write_all(b"NOT A DATABASE!!").unwrap();
    }
    copy.display().to_string()
}

fn recover_command(home: &TempHome, package: &Installed, case: &mut Case, project: &str) {
    let source = ledger_copy(home, case);
    let inputs = ["--source", source.as_str(), "--now", ROW_TIME];
    let mut preview = vec!["ledger-recover-plan", project];
    preview.extend(inputs);
    let digest = case.digest_of(home, package, &preview);
    let mut args = vec!["ledger-recover-apply", project];
    args.extend(inputs);
    args.extend(["--plan-digest", &digest, "--permission-reference", APPROVAL]);
    case.set(&args);
}

/// A slice-4 or ledger row on a refused HOME. What the command would write is there, so that a
/// run without the check changes something. Two rows need the HOME to have taken a write first;
/// they start from a HOME of this generation and turn it into the refused one.
fn refused_case(label: &str, name: &str, make: Fixture, package: &Installed) -> (TempHome, Case) {
    if matches!(label, "home-archive-revert" | "ledger-recover-apply") {
        let home = TempHome::new();
        home.make_rust_generation();
        let mut case = Case::new(&home);
        if label == "home-archive-revert" {
            earlier_file(&home);
            archive_command(&home, package, &mut case);
            let out = case.run(&home, package);
            assert!(out.status.success(), "{}", said(&out));
            turn_refused(&home, name);
            case.set(&[
                "home-archive-revert",
                "--home",
                &home_str(&home),
                "--permission-reference",
                APPROVAL,
            ]);
        } else {
            let project = register_ledger(&home, package);
            recover_command(&home, package, &mut case, &project);
            turn_refused(&home, name);
        }
        return (home, case);
    }
    let home = refused_home(name, make);
    let mut case = Case::new(&home);
    let h = home_str(&home);
    match label {
        "build-number next" => {
            let record = matches!(name, "go" | "mixed");
            let project = build_number_inputs(&home, &mut case, record);
            case.set(&[
                "build-number",
                "next",
                "--project",
                project.to_str().unwrap(),
                "--home",
                &h,
            ]);
        }
        "hygiene-apply" => {
            let (repo, tmp) = hygiene_inputs(&home, &mut case);
            hygiene_command(&home, package, &mut case, &repo, &tmp);
        }
        "reports-move-apply" => {
            let repo = report_repo(&home, &mut case);
            reports_command(&home, package, &mut case, &repo);
        }
        "recovery-apply" => recovery_command(&home, package, &mut case),
        "home-archive-apply" => {
            earlier_file(&home);
            archive_command(&home, package, &mut case);
        }
        "layout-apply" => {
            let project = layout_project(&home, &mut case);
            layout_command(&home, package, &mut case, &project);
        }
        "cc -l" | "cc -a" => {
            launcher_inputs(&home, &mut case);
            case.set(&["cc", &label[3..]]);
        }
        "card-import-apply" => {
            let project = home.project(PROJECT_ID);
            import_command(&home, package, &mut case, project.to_str().unwrap());
        }
        "ledger-register-apply" => {
            let project = home.project(PROJECT_ID);
            register_command(&home, package, &mut case, project.to_str().unwrap());
        }
        other => panic!("no such row: {other}"),
    }
    (home, case)
}

fn hygiene_command(home: &TempHome, package: &Installed, case: &mut Case, repo: &Path, tmp: &Path) {
    let later = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 30 * 86_400;
    let later = later.to_string();
    let inputs = [
        repo.to_str().unwrap(),
        "--integration-ref",
        "main",
        "--tmp",
        tmp.to_str().unwrap(),
        "--now",
        &later,
    ];
    let mut preview = vec!["hygiene-plan"];
    preview.extend(inputs);
    let digest = case.digest_of(home, package, &preview);
    let mut args = vec!["hygiene-apply"];
    args.extend(inputs);
    args.extend(["--plan-digest", &digest, "--permission-reference", APPROVAL]);
    case.set(&args);
}

fn reports_command(home: &TempHome, package: &Installed, case: &mut Case, repo: &Path) {
    let project = repo.to_str().unwrap();
    let preview = |home: &TempHome, case: &Case| {
        let out = case.ask(home, package, &["reports-move-plan", project]);
        serde_json::from_slice::<Value>(&out.stdout)
            .ok()
            .map(|v| v["result"].clone())
            .filter(|r| r.is_object())
    };
    let plan = preview(home, case)
        .or_else(|| preview(&TempHome::new(), case))
        .expect("reports-move-plan answers on a clean HOME");
    case.set(&[
        "reports-move-apply",
        project,
        "--plan-digest",
        &text_of(&plan["plan_digest"]),
        "--permission-reference",
        APPROVAL,
    ]);
    case.stdin = Some(plan.to_string());
}

fn layout_command(home: &TempHome, package: &Installed, case: &mut Case, project: &Path) {
    let project = project.to_str().unwrap();
    let digest = case.digest_of(home, package, &["layout-plan", project]);
    case.set(&[
        "layout-apply",
        project,
        "--plan-digest",
        &digest,
        "--permission-reference",
        APPROVAL,
    ]);
}

/// AC-7 for one slice-4 or ledger row on a ready HOME: the command exits and writes as it did
/// before the check. An `unknown` HOME holds entries this generation did not make, so the ledger
/// is never registered there and the ledger rows stay refused by their own answers.
fn ready_slice4_row(label: &str, home: &TempHome, package: &Installed) -> Result<(), String> {
    let expect = |ok: bool, what: &str| {
        if ok {
            Ok(())
        } else {
            Err(what.to_string())
        }
    };
    let h = home_str(home);
    let mut case = Case::new(home);
    let unknown = classify_home(home.path()).generation == "unknown";
    // What to look at after the command, filled by the row's fixture.
    let mut watched = PathBuf::new();
    match label {
        "build-number next" => {
            let project = build_number_inputs(home, &mut case, true);
            watched = moai_cli::ledger::location::project_dir(home.path(), PROJECT_ID)
                .unwrap()
                .join("build-number.log");
            case.set(&[
                "build-number",
                "next",
                "--project",
                project.to_str().unwrap(),
                "--home",
                &h,
            ]);
        }
        "hygiene-apply" => {
            let (repo, tmp) = hygiene_inputs(home, &mut case);
            watched = tmp.join("build-idle");
            hygiene_command(home, package, &mut case, &repo, &tmp);
        }
        "reports-move-apply" => {
            let repo = report_repo(home, &mut case);
            watched = repo
                .join(moai_cli::PROJECT_STATE_DIR)
                .join("reports/sub/a.md");
            reports_command(home, package, &mut case, &repo);
        }
        "recovery-apply" => {
            watched = crashed_install(home, package, &mut case);
            recovery_command(home, package, &mut case);
        }
        "home-archive-apply" | "home-archive-revert" => {
            earlier_file(home);
            watched = home.path().join(EARLIER_HOME_STATE).join("note.txt");
            archive_command(home, package, &mut case);
            if label == "home-archive-revert" {
                let out = case.run(home, package);
                expect(out.status.success() && !watched.exists(), &said(&out))?;
                case.set(&[
                    "home-archive-revert",
                    "--home",
                    &h,
                    "--permission-reference",
                    APPROVAL,
                ]);
            }
        }
        "layout-apply" => {
            let project = layout_project(home, &mut case);
            layout_command(home, package, &mut case, &project);
        }
        "cc -l" | "cc -a" => {
            launcher_inputs(home, &mut case);
            case.set(&["cc", &label[3..]]);
        }
        "card-import-apply" => {
            let project = if unknown {
                home.project(PROJECT_ID).display().to_string()
            } else {
                register_ledger(home, package)
            };
            import_command(home, package, &mut case, &project);
        }
        "ledger-register-apply" => {
            let project = home.project(PROJECT_ID).display().to_string();
            watched = moai_cli::ledger::ledger_path(home.path(), PROJECT_ID).unwrap();
            register_command(home, package, &mut case, &project);
        }
        "ledger-recover-apply" => {
            let project = if unknown {
                home.project(PROJECT_ID).display().to_string()
            } else {
                register_ledger(home, package)
            };
            recover_command(home, package, &mut case, &project);
        }
        other => return Err(format!("no expectation for {other}")),
    }

    let before = home.snapshot();
    let out = case.run(home, package);
    if said(&out).contains("Nothing was written.") {
        return Err(format!("refused: {}", said(&out)));
    }
    if unknown && LEDGER_ROWS.contains(&label) {
        expect(
            !out.status.success(),
            &format!("passed without a ledger: {}", said(&out)),
        )?;
        return expect(home.snapshot() == before, "the HOME changed");
    }
    expect(
        out.status.success(),
        &format!("non-zero exit: {}", said(&out)),
    )?;
    match label {
        "cc -l" | "cc -a" => {
            expect(
                case.host_marker().is_some_and(|m| m.is_file()),
                "the host did not start",
            )?;
            let names = moai_cli::home_workdir::root(home.path()).join("session-names");
            // SPEC-20261210-launcher-name-ownership REQ-4: one claimed name leaves two files in
            // the folder — the `.live` lock and the `.owner` record — so the folder entry count
            // for one claimed session is two, not one.
            let entries: Vec<String> = match fs::read_dir(&names) {
                Ok(d) => d
                    .filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect(),
                Err(_) => Vec::new(),
            };
            let locks = entries.iter().filter(|e| e.ends_with(".live")).count();
            let records = entries.iter().filter(|e| e.ends_with(".owner")).count();
            expect(
                locks == 1 && records == 1,
                &format!("no machine name lock (locks {locks}, records {records}: {entries:?})"),
            )
        }
        _ => {
            let result = serde_json::from_slice::<Value>(&out.stdout)
                .map_err(|_| format!("no JSON answer: {}", said(&out)))?["result"]
                .clone();
            let what = result.to_string();
            match label {
                "build-number next" => expect(
                    result["recorded"] == json!(true) && watched.is_file(),
                    &what,
                ),
                "hygiene-apply" => expect(!watched.exists(), &what),
                "reports-move-apply" => {
                    expect(result["moved"] == json!(1) && !watched.exists(), &what)
                }
                "recovery-apply" => expect(
                    fs::read_to_string(&watched).is_ok_and(|t| t.ends_with("body v1\n")),
                    &what,
                ),
                "home-archive-apply" => expect(!watched.exists(), &what),
                "home-archive-revert" => expect(watched.is_file(), &what),
                "layout-apply" => expect(result["switched"] == json!(true), &what),
                "card-import-apply" => expect(
                    home.snapshot() != before,
                    &format!("nothing written: {what}"),
                ),
                "ledger-register-apply" => expect(watched.is_file(), &what),
                "ledger-recover-apply" => expect(result["state"] == json!("applied"), &what),
                other => Err(format!("no expectation for {other}")),
            }
        }
    }
}

/// A git project with a fixed id outside the HOME, and a HOME that has the state folder the
/// hooks write below.
fn hook_project(home: &TempHome) -> (TempDir, PathBuf) {
    fs::create_dir_all(fixture_state(home)).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let project = fs::canonicalize(tmp.path()).unwrap();
    git(home, &project, &["init", "-q", "-b", "main"]);
    write(&project, "src/a.rs", "fn main() {}\n");
    let profile = moai_cli::state_root::path(&project, "project.yaml");
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    fs::write(
        profile,
        format!("{{\"schema_version\":2,\"project_id\":\"{PROJECT_ID}\"}}\n"),
    )
    .unwrap();
    (tmp, project)
}

/// One hook event of the host, run in the project with this HOME.
fn dispatch(home: &TempHome, project: &Path, event: &str, input: &Value) -> Output {
    let mut child = home
        .command(&["hook-dispatch", "--host", "claude", "--event", event])
        .env("PATH", common::git::path_env())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .current_dir(project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// A finished write of the session `s`, as the host reports it.
fn written(project: &Path) -> Value {
    json!({"session_id": "s", "hook_event_name": "PostToolUse", "tool_name": "Write",
           "tool_use_id": "t", "tool_input": {"file_path": project.join("src/a.rs"), "content": "x"},
           "tool_response": {}, "cwd": project})
}

const HOOK_LOG: &str = "hook-engine.jsonl";

fn project_log(project: &Path) -> PathBuf {
    moai_cli::state_root::path(project, "receipts").join(HOOK_LOG)
}

fn home_log(home: &TempHome) -> PathBuf {
    home_root::path(home.path())
        .join("projects")
        .join(PROJECT_ID)
        .join("receipts")
        .join(HOOK_LOG)
}

fn kinds(log: &Path) -> Vec<String> {
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap()["kind"]
                .as_str()
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

/// D-8 on a refused HOME: the hook exits as before, the HOME is unchanged and the line is on the
/// project side.
fn hook_receipt_problems(home: &TempHome) -> Vec<String> {
    let (_tmp, project) = hook_project(home);
    let before = home.snapshot();
    let out = dispatch(home, &project, "tool-observe", &written(&project));
    let mut problems = Vec::new();
    if !out.status.success() || !out.stdout.is_empty() {
        problems.push(format!("the hook answered: {}", said(&out)));
    }
    if home.snapshot() != before {
        problems.push("HOME changed".to_string());
    }
    if kinds(&project_log(&project)) != ["observe"] {
        problems.push("no line on the project side".to_string());
    }
    problems
}

fn ready_hook_receipt(home: &TempHome) -> Result<(), String> {
    let (_tmp, project) = hook_project(home);
    let out = dispatch(home, &project, "tool-observe", &written(&project));
    if !out.status.success() {
        return Err(said(&out));
    }
    if kinds(&home_log(home)) != ["observe"] || project_log(&project).exists() {
        return Err("the line is not on the HOME side".to_string());
    }
    Ok(())
}

/// Turns edit diagnostics on in this HOME with a checker outside it, and runs it for one edit.
fn diagnose(home: &TempHome, project: &Path, before_run: &mut Vec<common::home::Entry>) -> Output {
    let checker = project.join("checker.sh");
    common::write_executable(
        &checker,
        "#!/bin/sh\nfor f; do file=\"$f\"; done\nprintf '%s:1:1: error: bad\\n' \"$file\"\nexit 1\n",
    );
    fs::write(
        home_root::path(home.path()).join("hook-config.toml"),
        format!(
            "[hooks.edit_diagnostics]\nenabled = true\ncheckers = {{ rs = [{:?}] }}\n",
            checker.to_str().unwrap()
        ),
    )
    .unwrap();
    *before_run = home.snapshot();
    dispatch(home, project, "edit-diagnostics", &written(project))
}

fn edit_diagnostics_problems(home: &TempHome) -> Vec<String> {
    let (_tmp, project) = hook_project(home);
    let mut before = Vec::new();
    let out = diagnose(home, &project, &mut before);
    let mut problems = Vec::new();
    if !out.status.success() || !said(&out).contains("1 diagnostic line(s)") {
        problems.push(format!("the checker did not answer: {}", said(&out)));
    }
    if home.snapshot() != before {
        problems.push("HOME changed".to_string());
    }
    problems
}

fn ready_edit_diagnostics(home: &TempHome) -> Result<(), String> {
    let (_tmp, project) = hook_project(home);
    let out = diagnose(home, &project, &mut Vec::new());
    if !out.status.success() || !said(&out).contains("1 diagnostic line(s)") {
        return Err(said(&out));
    }
    let locks = home_root::path(home.path()).join("edit-diagnostics");
    if fs::read_dir(locks).map(|d| d.count()).unwrap_or(0) != 1 {
        return Err("no lock file in the HOME".to_string());
    }
    Ok(())
}

const STOP_SPEC: &str = "SPEC-20261119-ac-demo";

/// A [`stop_work`] project, and a HOME that has the stop rule in enforce mode.
fn stop_project(home: &TempHome) -> (TempDir, PathBuf) {
    let (tmp, project) = stop_work(home);
    fs::write(
        home_root::path(home.path()).join("hook-config.toml"),
        "[hooks.modes]\nac_verify_recorded = \"enforce\"\n",
    )
    .unwrap();
    (tmp, project)
}

/// A project on a SPEC work branch with one unrecorded verify command.
fn stop_work(home: &TempHome) -> (TempDir, PathBuf) {
    let (tmp, project) = hook_project(home);
    let branch = "spec/20261119-ac-demo";
    fs::write(
        project.join(".git/HEAD"),
        format!("ref: refs/heads/{branch}\n"),
    )
    .unwrap();
    write(
        &project,
        &format!(".git/refs/heads/{branch}"),
        &format!("{}\n", "1".repeat(40)),
    );
    write_stop_spec(&project);
    (tmp, project)
}

/// The SPEC of the stop fixtures, with one runnable verify command.
fn write_stop_spec(root: &Path) {
    write(
        root,
        &format!("{MOAI_DIR}/specs/{STOP_SPEC}/spec.md"),
        &format!(
            "---\nid: {STOP_SPEC}\ntitle: \"demo\"\nstatus: draft\nrevision: 1\n\
             created: 2026-11-19\n---\n\n# demo\n\n## Acceptance\n\n\
             - AC-1 (REQ-1): one · verify: `cargo test --test one`\n"
        ),
    );
}

/// Whether the Stop hook keeps the session working.
fn stop_blocks(home: &TempHome, project: &Path) -> bool {
    // A later log line carries a later millisecond than the one before it.
    std::thread::sleep(std::time::Duration::from_millis(5));
    let input = json!({"session_id": "s", "hook_event_name": "Stop",
                       "stop_hook_active": false, "cwd": project});
    let out = dispatch(home, project, "turn-validation", &input);
    assert!(out.status.success(), "{}", said(&out));
    serde_json::from_slice::<Value>(&out.stdout).is_ok_and(|v| v["decision"] == json!("block"))
}

fn observe(home: &TempHome, project: &Path) {
    std::thread::sleep(std::time::Duration::from_millis(5));
    let out = dispatch(home, project, "tool-observe", &written(project));
    assert!(out.status.success(), "{}", said(&out));
}

/// The stop gate is as strong on a refused HOME: the block is recorded on the project side and
/// the session is kept working.
#[test]
fn a_stop_block_still_denies_on_a_refused_home() {
    // Without a state folder there is no mode to read: the default lets the turn end, writes its
    // line on the project side and nothing under the HOME.
    for (name, make) in NO_STATE_FOLDER {
        let home = refused_home(name, make);
        let (_tmp, project) = stop_work(&home);
        let before = home.snapshot();
        observe(&home, &project);
        assert!(!stop_blocks(&home, &project), "{name}: the default mode");
        assert_eq!(home.snapshot(), before, "{name}: the HOME changed");
        let log = kinds(&project_log(&project));
        assert!(log.iter().any(|k| k == "would_block"), "{name}: {log:?}");
    }
    for (name, make) in REFUSED_WITH_STATE {
        let home = refused_home(name, make);
        let (_tmp, project) = stop_project(&home);
        assert_eq!(classify_home(home.path()).generation, name);
        let before = home.snapshot();
        observe(&home, &project);
        assert!(stop_blocks(&home, &project), "{name}: the first stop");
        assert!(stop_blocks(&home, &project), "{name}: the second stop");
        assert!(!stop_blocks(&home, &project), "{name}: the cap");
        assert_eq!(home.snapshot(), before, "{name}: the HOME changed");
        let log = kinds(&project_log(&project));
        assert_eq!(
            log.iter().filter(|k| *k == "stop_block").count(),
            2,
            "{name}: {log:?}"
        );
    }
}

/// The count of consecutive blocks reads the two logs by time: lines the HOME side took while
/// the HOME was ready are older than the project-side lines written after it is refused.
#[test]
fn the_block_count_follows_time_when_the_home_turns_refused() {
    let home = TempHome::new();
    let (_tmp, project) = stop_project(&home);
    observe(&home, &project);
    assert!(stop_blocks(&home, &project), "first");
    assert!(stop_blocks(&home, &project), "second");
    let older = kinds(&home_log(&home));
    assert_eq!(
        older.iter().filter(|k| *k == "stop_block").count(),
        2,
        "{older:?}"
    );

    // The state folder holds the older lines, so the HOME turns refused by a marker of a newer
    // build.
    newer_marker(&home);
    assert_eq!(classify_home(home.path()).generation, "refuse");
    let before = home.snapshot();
    // A tool call resets the count, although the two older blocks stand in the HOME's log.
    observe(&home, &project);
    assert!(stop_blocks(&home, &project), "after a tool call");
    assert!(stop_blocks(&home, &project), "the second after it");
    assert!(
        !stop_blocks(&home, &project),
        "the cap counts the newer blocks"
    );
    assert_eq!(home.snapshot(), before, "the HOME changed");
}

/// A HOME that is itself a git work tree on a SPEC work branch, holding the SPEC and the stop
/// rule in enforce mode, so the hooks can run with the HOME as their working folder.
fn spec_work_home() -> TempHome {
    let home = TempHome::new();
    let branch = "spec/20261119-ac-demo";
    git(&home, home.path(), &["init", "-q", "-b", branch]);
    git(
        &home,
        home.path(),
        &["commit", "-q", "--allow-empty", "-m", "one"],
    );
    write_stop_spec(home.path());
    fs::write(
        home.state_dir()
            .join(moai_cli::hook_config::HOOK_CONFIG_FILE),
        "[hooks.modes]\nac_verify_recorded = \"enforce\"\n",
    )
    .unwrap();
    home
}

/// Set in the child run of the test below, which only prints the receipt answer.
const RECEIPT_CHILD: &str = "MOAI_TEST_REFUSED_HOME_RECEIPT_CHILD";
const RECEIPT_ANSWER: &str = "receipt-answer: ";
const RECEIPT_INPUT: &str = r#"{"hook_event_name":"Stop"}"#;

/// SPEC-20261201-home-receipt-write-check AC-5
#[test]
fn hooks_run_inside_a_refused_home_leave_it_unchanged() {
    // `moai hook-receipt` prints nothing when it runs as a hook, so its answer is read from the
    // function the command calls, in a child whose HOME and working folder are the fixture.
    if std::env::var_os(RECEIPT_CHILD).is_some() {
        let cwd = std::env::current_dir().unwrap();
        let answer = moai_cli::hooks::receipt("claude", RECEIPT_INPUT.as_bytes(), &cwd, 1);
        println!("{RECEIPT_ANSWER}{answer}");
        return;
    }
    let mut problems = Vec::new();
    for case in ["no earlier log", "a log from before the refusal"] {
        let home = spec_work_home();
        if case != "no earlier log" {
            // While the HOME passes, a write is observed and the rule keeps the session
            // working: the fixture reaches the stop rule.
            observe(&home, home.path());
            assert!(stop_blocks(&home, home.path()), "{case}: the passing HOME");
            let log = home_root::path(home.path()).join("receipts").join(HOOK_LOG);
            assert_eq!(kinds(&log), ["observe", "stop_block"], "{case}");
        }
        home.make_go_generation();
        assert_eq!(classify_home(home.path()).generation, "go", "{case}");
        let before = home.snapshot();

        let stop = json!({"session_id": "s", "hook_event_name": "Stop",
                          "stop_hook_active": false, "cwd": home.path()});
        for (event, input) in [
            ("tool-observe", written(home.path())),
            ("turn-validation", stop),
        ] {
            let out = dispatch(&home, home.path(), event, &input);
            // An allow is exit 0 with nothing on stdout; a block prints its decision there.
            if !out.status.success() || !out.stdout.is_empty() {
                problems.push(format!("{case}, {event}: {}: {}", out.status, said(&out)));
            }
        }
        let out = run(
            &home,
            Path::new(common::MOAI_BIN),
            &["hook-receipt", "--host", "claude"],
            Some(RECEIPT_INPUT),
        );
        if !out.status.success() || !out.stdout.is_empty() {
            problems.push(format!(
                "{case}, hook-receipt: {}: {}",
                out.status,
                said(&out)
            ));
        }
        let child = home
            .command_for(
                std::env::current_exe().unwrap(),
                &[
                    "--exact",
                    "hooks_run_inside_a_refused_home_leave_it_unchanged",
                    "--nocapture",
                    "--test-threads=1",
                ],
            )
            .env(RECEIPT_CHILD, "1")
            .current_dir(home.path())
            .output()
            .unwrap();
        let text = said(&child);
        let answer = text
            .lines()
            .find_map(|l| l.split_once(RECEIPT_ANSWER))
            .map(|(_, answer)| serde_json::from_str::<Value>(answer).unwrap())
            .unwrap_or_else(|| panic!("{case}: the child gave no answer: {text}"));
        if answer["recorded"] != json!(false) {
            problems.push(format!("{case}, hook-receipt answered {answer}"));
        }

        let after = home.snapshot();
        let changed: std::collections::BTreeSet<&str> = after
            .iter()
            .filter(|e| !before.contains(e))
            .chain(before.iter().filter(|e| !after.contains(e)))
            .map(|e| e.path.as_str())
            .collect();
        if !changed.is_empty() {
            problems.push(format!("{case}: the HOME changed: {changed:?}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// AC-25: a refused card write says the ledger's own sentence and then the way out of the state.
#[test]
fn a_refused_card_write_names_the_step_for_its_state() {
    let package = installed();
    let linked: (&str, Fixture) = ("refuse", linked_state_folder);
    for (name, make) in REFUSED.into_iter().chain([linked]) {
        let home = refused_home(name, make);
        let link = fs::symlink_metadata(home.path().join(MOAI_DIR))
            .is_ok_and(|m| m.file_type().is_symlink());
        let project = home.project(PROJECT_ID);
        let refusal = refusal_of(&home);
        if matches!(name, "go" | "mixed") {
            for word in ["moai update", "--confirm-home"] {
                assert!(refusal.contains(word), "{name}: {refusal}");
            }
        }
        let sentence = if link {
            format!(
                "ledger blocked: path_link: {MOAI_DIR} ({}) is a symbolic link; \
                 the ledger never follows one",
                home.path().join(MOAI_DIR).display()
            )
        } else {
            format!(
                "ledger blocked: home_not_ready: ~/{MOAI_DIR} is `{name}`; \
                 the ledger waits for the HOME move"
            )
        };
        let before = home.snapshot();
        let out = run(
            &home,
            &package.exe,
            &[
                "card",
                "add",
                "--title",
                "t",
                "--project",
                project.to_str().unwrap(),
            ],
            None,
        );
        assert!(!out.status.success(), "{name}: {}", said(&out));
        assert_eq!(home.snapshot(), before, "{name}: the HOME changed");
        let answer = envelope(out);
        let message = answer["error"]["message"].as_str().unwrap();
        assert_eq!(
            message,
            format!("{sentence}\n{refusal}"),
            "{name}: {answer}"
        );
        if link {
            assert_eq!(answer["error"]["kind"], json!("blocked"), "{answer}");
        }
    }
}

/// Stops the process group of a child however the test ends.
struct Group(std::process::Child);

impl Drop for Group {
    fn drop(&mut self) {
        common::kill_group(&mut self.0);
    }
}

/// The commands the dangerous-path cases run: each would write below the HOME or through the
/// state folder if it did not stop first.
const DANGEROUS_ROWS: [&str; 5] = [
    "key-set",
    "update --confirm",
    "build-number next",
    "home-archive-apply",
    "recovery-apply",
];

/// Runs the commands on one HOME and returns what went wrong; `outside` is looked at again
/// after each of them.
fn dangerous_problems(
    case_name: &str,
    home: &TempHome,
    package: &Installed,
    outside: &dyn Fn() -> Vec<String>,
) -> Vec<String> {
    let mut failures = Vec::new();
    earlier_file(home);
    // Read once: a command that does write may change the generation of the HOME.
    let expected = refusal_of(home);
    let target_before = outside();
    for label in DANGEROUS_ROWS {
        let mut case = Case::new(home);
        let h = home_str(home);
        match label {
            "key-set" => {
                case.set(&["key-set", "glm", "--shared"]);
                case.stdin = Some("dummy-value\n".to_string());
            }
            "update --confirm" => case.set(&["update", "--confirm", NO_DIGEST]),
            "build-number next" => {
                let project = build_number_inputs(home, &mut case, false);
                case.set(&[
                    "build-number",
                    "next",
                    "--project",
                    project.to_str().unwrap(),
                    "--home",
                    &h,
                ]);
            }
            "home-archive-apply" => archive_command(home, package, &mut case),
            _ => recovery_command(home, package, &mut case),
        }
        let before = home.snapshot();
        let out = case.run(home, package);
        for problem in refusal_problems(home, &before, &out, &expected) {
            failures.push(format!("{case_name} {label}: {problem}"));
        }
        if outside() != target_before {
            failures.push(format!("{case_name} {label}: the link target changed"));
        }
    }
    // A card write and a launcher that names its session.
    let project = home.project(PROJECT_ID);
    let before = home.snapshot();
    let out = run(
        home,
        &package.exe,
        &[
            "card",
            "add",
            "--title",
            "t",
            "--project",
            project.to_str().unwrap(),
        ],
        None,
    );
    for problem in ledger_refusal_problems(home, &before, &out, &expected) {
        failures.push(format!("{case_name} card add: {problem}"));
    }
    let mut case = Case::new(home);
    launcher_inputs(home, &mut case);
    case.set(&["cc", "-l"]);
    let before = home.snapshot();
    let out = case.run(home, package);
    for problem in refusal_problems(home, &before, &out, &expected) {
        failures.push(format!("{case_name} cc -l: {problem}"));
    }
    if outside() != target_before {
        failures.push(format!("{case_name}: the link target changed"));
    }
    failures
}

/// Every path below `root` with its bytes or link target.
fn tree(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = fs::symlink_metadata(&path).unwrap();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            if meta.is_dir() {
                found.push(format!("{name}/"));
                stack.push(path);
            } else if meta.is_file() {
                found.push(format!(
                    "{name} {}",
                    moai_cli::digest(&fs::read(&path).unwrap())
                ));
            } else {
                found.push(format!("{name} -> {:?}", fs::read_link(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

/// AC-11: the real binary on the dangerous paths stops, changes nothing and leaves every link
/// target as it was.
#[test]
fn the_dangerous_path_runs_stop_and_change_nothing() {
    let package = installed();
    let mut failures = Vec::new();
    for (name, make) in REFUSED {
        let home = refused_home(name, make);
        failures.extend(dangerous_problems(name, &home, &package, &Vec::new));
    }

    // A state folder that is a link to a folder inside the HOME.
    let home = TempHome::new();
    write(home.path(), "elsewhere/sentinel.txt", "keep\n");
    std::os::unix::fs::symlink(home.path().join("elsewhere"), home.path().join(MOAI_DIR)).unwrap();
    assert_eq!(classify_home(home.path()).generation, "refuse");
    let inside = home.path().join("elsewhere");
    failures.extend(dangerous_problems("link inside", &home, &package, &|| {
        tree(&inside)
    }));

    // A state folder that is a link to a folder of another temporary tree.
    let home = TempHome::new();
    let other = TempHome::new();
    write(other.path(), "sentinel.txt", "keep\n");
    let link = home.path().join(MOAI_DIR);
    std::os::unix::fs::symlink(other.path(), &link).unwrap();
    assert_eq!(classify_home(home.path()).generation, "refuse");
    let before = other.snapshot();
    failures.extend(dangerous_problems("link outside", &home, &package, &|| {
        tree(other.path())
    }));
    assert_eq!(other.snapshot(), before, "the link target changed");
    assert_eq!(fs::read_link(&link).unwrap(), other.path());

    // A Go HOME with a file a running process holds open.
    let home = TempHome::new();
    home.make_go_generation();
    let open = home.path().join(MOAI_DIR).join("open.log");
    let mut writer = home.command_for("/bin/sh", &["-c", "exec /bin/cat >> \"$1\"", "sh"]);
    writer.arg(&open).stdin(Stdio::piped());
    let mut writer = Group(common::spawn_group(&mut writer));
    writer
        .0
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"held\n")
        .unwrap();
    let started = std::time::Instant::now();
    while fs::read(&open).unwrap_or_default() != b"held\n" {
        // A hang guard, so the bound is generous.
        assert!(started.elapsed().as_secs() < 60, "the writer never wrote");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    failures.extend(dangerous_problems("open file", &home, &package, &Vec::new));
    assert!(
        writer.0.try_wait().unwrap().is_none(),
        "the process holding the file ended"
    );
    assert_eq!(fs::read(&open).unwrap(), b"held\n");

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What is wrong with a command that had to stop on this refused HOME, one line each.
fn stopped(home: &TempHome, label: &str, run: impl FnOnce() -> Output) -> Vec<String> {
    let expected = refusal_of(home);
    let before = home.snapshot();
    let out = run();
    refusal_problems(home, &before, &out, &expected)
        .into_iter()
        .map(|problem| format!("{label}: {problem}"))
        .collect()
}

/// A ready HOME holding a retired-tool folder old enough for `tidy-apply` to offer it.
fn tidy_home() -> TempHome {
    let home = TempHome::new();
    home.make_rust_generation();
    write(
        home.path(),
        &format!("{MOAI_DIR}/cache/v1/bin"),
        "old build\n",
    );
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(400 * 86_400);
    // Children first, so a folder keeps its age.
    for rel in ["cache/v1/bin", "cache/v1", "cache"] {
        let at = home.path().join(MOAI_DIR).join(rel);
        // A write handle cannot open a directory on Unix and a read handle cannot set the time
        // on Windows, so each side takes the handle its platform opens.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_FLAG_BACKUP_SEMANTICS lets Windows open a directory.
            const BACKUP_SEMANTICS: u32 = 0x0200_0000;
            fs::File::options()
                .write(true)
                .custom_flags(BACKUP_SEMANTICS)
                .open(&at)
                .unwrap()
                .set_modified(past)
                .unwrap();
        }
        #[cfg(not(windows))]
        {
            fs::File::open(&at).unwrap().set_modified(past).unwrap();
        }
    }
    home
}

/// `tidy-apply` of that folder with the digest of the plan the HOME answers now.
fn tidy_apply(home: &TempHome, package: &Installed) -> Step {
    let h = home_str(home);
    let digest = text_of(&result_of(home, &package.exe, &["tidy-plan", &h])["digest"]);
    step(
        package,
        &[
            "tidy-apply",
            &h,
            "--confirm",
            &digest,
            "--permission-reference",
            PERMISSION,
            "--pick",
            "cache",
        ],
    )
}

/// SPEC-20261127-home-write-check AC-26: `tidy-apply` and `tidy-restore` stop on the four refused
/// generations before they move, delete or record anything. So does the tidy step of the update
/// (`update --confirm-tidy`, REQ-3, REQ-4).
#[test]
fn the_tidy_commands_stop_on_a_refused_home() {
    let package = installed();
    let mut failures = Vec::new();
    for (name, _) in REFUSED {
        let home = tidy_home();
        turn_refused(&home, name);
        let apply = tidy_apply(&home, &package);
        failures.extend(stopped(&home, &format!("{name} tidy-apply"), || {
            apply.run(&home)
        }));

        // The archive to restore is made while the HOME is ready.
        let home = tidy_home();
        let applied = envelope(tidy_apply(&home, &package).run(&home));
        assert_eq!(applied["ok"], json!(true), "{applied}");
        let stamp = text_of(&applied["result"]["archive"]);
        turn_refused(&home, name);
        let restore = step(
            &package,
            &[
                "tidy-restore",
                &home_str(&home),
                "--archive",
                &stamp,
                "--permission-reference",
                PERMISSION,
            ],
        );
        failures.extend(stopped(&home, &format!("{name} tidy-restore"), || {
            restore.run(&home)
        }));

        // The update's tidy step, confirmed with the digest previewed while the HOME was ready.
        let home = tidy_home();
        let preview = result_of(&home, &package.exe, &["update"]);
        let digest = text_of(&preview["tidy"]["digest"]);
        turn_refused(&home, name);
        let confirm = step(
            &package,
            &["update", "--confirm-tidy", &digest, "--tidy-pick", "cache"],
        );
        failures.extend(stopped(
            &home,
            &format!("{name} update --confirm-tidy"),
            || confirm.run(&home),
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A profile every project command reads, naming the project `id`.
fn profile_text(id: &str) -> String {
    let profile = r#"{
        "schema_version": 2, "project_id": "__ID__", "purpose": "Build a small tool",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "interview_revision": "rc1-fixture-1",
        "work_flow": {"flow": "m-flow", "integration_branch": "trunk"},
        "detected": {"project_kind": "existing", "manifests": [],
                     "languages": ["rust"], "lsp": [], "mcp_servers": [], "databases": []},
        "ci": {"kind": "cli", "systems": ["linux"], "deploy": {"enabled": false},
               "visibility": "public", "strict": "report"},
        "checks": [
            {"id": "build", "command": "cargo build"},
            {"id": "test", "command": "cargo test"}
        ]
    }"#;
    profile.replace("__ID__", id)
}

/// A project below the HOME with that profile. With `switched` its stores are switched into the
/// HOME, the way `claim-release` projects are.
fn store_project(home: &TempHome, id: &str, switched: bool) -> PathBuf {
    let project = home.path().join("work").join(id);
    let state = project.join(moai_cli::PROJECT_STATE_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(project.join("skills/moai/workflows")).unwrap();
    fs::write(state.join("project.yaml"), profile_text(id)).unwrap();
    if switched {
        switch_stores(home, &project, id);
    }
    project
}

/// Writes the pointer that switches the stores of project `id`.
fn lay_pointer(home: &TempHome, id: &str) {
    let pointer = fixture_state(home).join("projects").join(id);
    fs::create_dir_all(&pointer).unwrap();
    fs::write(pointer.join("layout.json"), "{}").unwrap();
}

/// The step that applies the first profile, naming `id`, of a project that has none yet.
fn first_apply(home: &TempHome, package: &Installed, id: &str) -> Step {
    let project = home.path().join("work").join(id);
    fs::create_dir_all(project.join("skills/moai/workflows")).unwrap();
    let profile = serde_json::from_str(&profile_text(id)).unwrap();
    let change = ("project-plan", "project-apply", Some(profile));
    planned(home, package, change, &project)
}

/// The step that applies `profile` to the project in `work/<folder>`, whose preview is an update.
fn update_apply(home: &TempHome, package: &Installed, folder: &str, profile: &Value) -> Step {
    let project = home.path().join("work").join(folder);
    let change = ("project-plan", "project-apply", Some(profile.clone()));
    let apply = planned(home, package, change, &project);
    let plan: Value = serde_json::from_str(apply.stdin.as_deref().unwrap()).unwrap();
    assert_eq!(plan["action"], json!("update"), "{plan}");
    apply
}

/// Switches the stores of `project` into the state folder the HOME resolves to now, which is
/// another one once a ready HOME turns refused.
fn switch_stores(home: &TempHome, project: &Path, id: &str) {
    lay_pointer(home, id);
    for store in ["receipts", "forge/outbox"] {
        assert!(
            moai_cli::layout::switched_dir_in(project, store, Some(home.path())).is_some(),
            "{store} is not switched"
        );
    }
}

/// The five project commands that write a receipt, each with the preview it applies and the
/// request of that preview. `None` asks with the profile the project already has.
fn project_changes() -> [(&'static str, &'static str, Option<Value>); 5] {
    [
        ("project-plan", "project-apply", None),
        (
            "agents-plan",
            "agents-apply",
            Some(json!({"protocol_version": 1, "language": "en",
                "workflow_reference": "skills/moai/workflows/", "local_file": "none"})),
        ),
        (
            "generation-plan",
            "generation-apply",
            Some(json!({"protocol_version": 1, "language": "en",
                "workflow_reference": "skills/moai/workflows/", "local_file": "tracked",
                "workflow_id": "review-flow", "native_roles": [], "skill_projections": []})),
        ),
        (
            "github-plan",
            "github-apply",
            Some(json!({"protocol_version": 1, "github_issues": true, "language": "en"})),
        ),
        (
            "project-ci-plan",
            "project-ci-apply",
            Some(json!({"protocol_version": 1})),
        ),
    ]
}

/// Runs the preview and returns the apply step that takes its result on stdin.
fn planned(
    home: &TempHome,
    package: &Installed,
    (plan, apply, request): (&str, &str, Option<Value>),
    project: &Path,
) -> Step {
    let p = project.to_str().unwrap();
    let request = request.unwrap_or_else(|| {
        let path = project
            .join(moai_cli::PROJECT_STATE_DIR)
            .join("project.yaml");
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    });
    let answer = envelope(run(
        home,
        &package.exe,
        &[plan, p],
        Some(&request.to_string()),
    ));
    assert_eq!(answer["ok"], json!(true), "{plan}: {answer}");
    let result = &answer["result"];
    let digest = text_of(&result["plan_digest"]);
    Step {
        exe: package.exe.clone(),
        args: strings(&[
            apply,
            p,
            "--plan-digest",
            &digest,
            "--permission-reference",
            PERMISSION,
        ]),
        stdin: Some(result.to_string()),
    }
}

/// What a store's own resolver says of a link between the state folder and the store.
const LINKED_STORE: &str = "home state folder is a symlink; refused";

/// Makes the switched `store` of project `id` a link to a folder of its own, which the store's
/// resolver refuses.
fn link_store(home: &TempHome, id: &str, store: &str) {
    let elsewhere = home.path().join("linked-store");
    fs::create_dir_all(&elsewhere).unwrap();
    let at = fixture_state(home).join("projects").join(id).join(store);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &at).unwrap();
}

/// A refused HOME and one that passes, each with the text a command on a linked store of it must
/// answer with: the check's own where the HOME is refused, the resolver's where only it fails.
fn linked_store_homes() -> [(&'static str, TempHome, String); 2] {
    let refused = refused_home("go", TempHome::make_go_generation);
    let text = refusal_of(&refused);
    let ready = TempHome::new();
    ready.make_rust_generation();
    [
        ("go, linked store", refused, text),
        ("ready, linked store", ready, LINKED_STORE.to_string()),
    ]
}

/// A `store_project` that also holds an `AGENTS.md`, the file the pick `move` copies from.
fn pick_project(home: &TempHome, id: &str, switched: bool) -> PathBuf {
    let project = store_project(home, id, switched);
    fs::write(
        project.join("AGENTS.md"),
        "# Notes\n\nKeep the build small.\n",
    )
    .unwrap();
    project
}

/// The preview of the pick `move`, which is `ready`, and the step that applies it.
fn move_pick(home: &TempHome, package: &Installed, project: &Path) -> (Value, Step) {
    let p = project.to_str().unwrap();
    let args = ["agents-merge-plan", p, "--pick", "move"];
    let plan = result_of(home, &package.exe, &args);
    assert_eq!(plan["state"], json!("ready"), "{plan}");
    let digest = text_of(&plan["plan_digest"]);
    let apply = step(
        package,
        &[
            "agents-merge-apply",
            p,
            "--plan-digest",
            &digest,
            "--permission-reference",
            PERMISSION,
            "--pick",
            "move",
        ],
    );
    (plan, apply)
}

/// Every entry of the HOME that is not one of a project below `work/`.
fn outside_projects(home: &TempHome) -> Vec<common::home::Entry> {
    let mut entries = home.snapshot();
    entries.retain(|e| !Path::new(&e.path).starts_with("work"));
    entries
}

/// The project commands that write nothing under HOME, each of which must run: the five changes
/// and the pick `move` of projects that keep their stores, then the first apply and an update of
/// an id with no pointer. Returns the updated profile, whose project stands in `work/newcomers`,
/// and what went wrong.
fn project_side_problems(home: &TempHome, package: &Installed, name: &str) -> (Value, Vec<String>) {
    let mut problems = Vec::new();
    let plain = store_project(home, "gadgets", false);
    for change in project_changes() {
        let label = format!("{name} {} on the project side", change.1);
        let out = planned(home, package, change, &plain).run(home);
        if !out.status.success() {
            problems.push(format!("{label}: {}", said(&out)));
        }
    }
    let keepers = pick_project(home, "keepers", false);
    let out = move_pick(home, package, &keepers).1.run(home);
    if !out.status.success() {
        problems.push(format!(
            "{name} agents-merge-apply move on the project side: {}",
            said(&out)
        ));
    }
    let out = first_apply(home, package, "newcomers").run(home);
    if !out.status.success() {
        problems.push(format!(
            "{name} first project-apply with no pointer: {}",
            said(&out)
        ));
    }
    // An update's receipt goes to the store the new profile names.
    let mut profile: Value = serde_json::from_str(&profile_text("newcomers")).unwrap();
    profile["purpose"] = json!("Build a better tool");
    let out = update_apply(home, package, "newcomers", &profile).run(home);
    if !out.status.success() {
        problems.push(format!("{name} update with no pointer: {}", said(&out)));
    }
    (profile, problems)
}

/// SPEC-20261127-home-write-check AC-27: a project whose stores are switched into a refused HOME
/// is changed by none of the project commands, also when its state folder is a link or its store
/// is one; a project that keeps its stores is changed as before. The pick `move` is one of them
/// while its block is still to be written, and runs when it writes nothing under HOME (REQ-32).
/// A first profile or an update is one of them when the id it names already has a pointer, and
/// runs when that id has none.
#[test]
fn a_switched_project_on_a_refused_home_changes_nothing() {
    let package = installed();
    let mut failures = Vec::new();
    for (label, home, expected) in linked_store_homes() {
        let switched = store_project(&home, "widgets", true);
        // Linked before the previews, the way a store that was already linked answers them.
        link_store(&home, "widgets", "receipts");
        for change in project_changes() {
            let command = change.1;
            let apply = planned(&home, &package, change, &switched);
            let before = home.snapshot();
            let out = apply.run(&home);
            for problem in refusal_problems(&home, &before, &out, &expected) {
                failures.push(format!("{label} {command}: {problem}"));
            }
        }
        let pickers = pick_project(&home, "pickers", true);
        link_store(&home, "pickers", "receipts");
        let (_, apply) = move_pick(&home, &package, &pickers);
        let before = home.snapshot();
        let out = apply.run(&home);
        for problem in refusal_problems(&home, &before, &out, &expected) {
            failures.push(format!("{label} agents-merge-apply move: {problem}"));
        }
    }
    let linked: Fixture = linked_state_folder;
    for (name, make) in REFUSED_WITH_STATE.into_iter().chain([("refuse", linked)]) {
        let home = refused_home(name, make);
        let switched = store_project(&home, "widgets", true);
        for change in project_changes() {
            let label = format!("{name} {}", change.1);
            let apply = planned(&home, &package, change, &switched);
            failures.extend(stopped(&home, &label, || apply.run(&home)));
        }
        let pickers = pick_project(&home, "pickers", true);
        let (_, apply) = move_pick(&home, &package, &pickers);
        let label = format!("{name} agents-merge-apply move");
        failures.extend(stopped(&home, &label, || apply.run(&home)));
        // No profile names a store before the first apply: the id the new one holds does.
        lay_pointer(&home, "firsts");
        let apply = first_apply(&home, &package, "firsts");
        let label = format!("{name} first project-apply");
        failures.extend(stopped(&home, &label, || apply.run(&home)));
        let (mut profile, problems) = project_side_problems(&home, &package, name);
        failures.extend(problems);
        lay_pointer(&home, "targets");
        profile["project_id"] = json!("targets");
        let apply = update_apply(&home, &package, "newcomers", &profile);
        let label = format!("{name} project-apply to a switched id");
        failures.extend(stopped(&home, &label, || apply.run(&home)));
        // So does an update of a profile no store can be read from yet.
        let partial = home.path().join("work/partials");
        let state = partial.join(moai_cli::PROJECT_STATE_DIR);
        fs::create_dir_all(&state).unwrap();
        let text = r#"{"schema_version": 2, "project_id": "partials"}"#;
        fs::write(state.join("project.yaml"), text).unwrap();
        assert!(moai_cli::profile::read_profile(&partial).is_err());
        lay_pointer(&home, "partials");
        let profile = serde_json::from_str(&profile_text("partials")).unwrap();
        let apply = update_apply(&home, &package, "partials", &profile);
        let label = format!("{name} project-apply over an unreadable profile");
        failures.extend(stopped(&home, &label, || apply.run(&home)));
    }
    // The shapes with no state folder take no switched store; the project side runs on them too.
    for (name, make) in NO_STATE_FOLDER {
        let home = refused_home(name, make);
        failures.extend(project_side_problems(&home, &package, name).1);
    }
    // A pick whose block is already written writes nothing under HOME, so it runs. The linked
    // state folder has no such row: `turn_refused` cannot turn a ready HOME into it.
    for (name, _) in REFUSED {
        let home = TempHome::new();
        home.make_rust_generation();
        let pickers = pick_project(&home, "pickers", true);
        let first = envelope(move_pick(&home, &package, &pickers).1.run(&home));
        assert_eq!(first["ok"], json!(true), "{first}");
        // Personal text makes the pick ready again; the block stays as the first pick wrote it.
        fs::write(pickers.join("AGENTS.local.md"), "My own note.\n").unwrap();
        turn_refused(&home, name);
        switch_stores(&home, &pickers, "pickers");
        let (plan, apply) = move_pick(&home, &package, &pickers);
        assert_eq!(plan["parts"][0]["part"], json!("block"), "{plan}");
        assert_eq!(plan["parts"][0]["files"], json!([]), "{name}: {plan}");
        let before = outside_projects(&home);
        let out = apply.run(&home);
        if !out.status.success() {
            failures.push(format!(
                "{name} move with its block written: {}",
                said(&out)
            ));
        }
        if outside_projects(&home) != before {
            failures.push(format!("{name} move with its block written: HOME changed"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A folder below the HOME that no launch has initialized; `repository` makes it a git
/// repository already.
fn bare_folder(home: &TempHome, name: &str, repository: bool) -> PathBuf {
    let folder = home.path().join("work").join(name);
    fs::create_dir_all(&folder).unwrap();
    if repository {
        git(home, &folder, &["init", "-q"]);
    }
    folder
}

/// Runs the launcher with `args` in `folder`: its output, and whether the host started.
fn launched(home: &TempHome, package: &Installed, folder: &Path, args: &[&str]) -> (Output, bool) {
    let mut case = Case::new(home);
    stub_host(&mut case, folder.to_path_buf());
    case.set(args);
    let out = case.run(home, package);
    (out, case.host_marker().is_some_and(|m| m.is_file()))
}

/// What is wrong with a launch that had to refuse and leave `folder` and the HOME as they were.
fn refused_launch(
    home: &TempHome,
    package: &Installed,
    folder: &Path,
    args: &[&str],
    label: &str,
) -> Vec<String> {
    let before = tree(folder);
    let mut started = false;
    let mut problems = stopped(home, label, || {
        let (out, ran) = launched(home, package, folder, args);
        started = ran;
        out
    });
    let new: Vec<String> = tree(folder)
        .into_iter()
        .filter(|entry| !before.contains(entry))
        .take(6)
        .collect();
    if !new.is_empty() {
        problems.push(format!("{label}: the project changed: {new:?}"));
    }
    if started {
        problems.push(format!("{label}: the host was started"));
    }
    problems
}

/// What is wrong with a launch that had to initialize `folder` as project `id` and start.
fn initialized_launch(
    home: &TempHome,
    package: &Installed,
    folder: &Path,
    args: &[&str],
    label: &str,
) -> Vec<String> {
    let (out, started) = launched(home, package, folder, args);
    let id = moai_cli::profile::read_profile(folder).map(|(profile, _)| profile.project_id);
    let named = folder.file_name().and_then(|n| n.to_str()).unwrap();
    if out.status.success() && started && id.as_deref().ok() == Some(named) {
        return Vec::new();
    }
    vec![format!(
        "{label}: started {started}, id {id:?}: {}",
        said(&out)
    )]
}

/// SPEC-20261127-home-write-check REQ-32, REQ-33, D-9: a first launch that is refused is refused
/// before it initializes anything: where the id its new profile takes already has a pointer, and
/// where a role flag's name cannot be claimed. A first launch with neither initializes and starts
/// as before, and so does a role flag on a ready HOME.
#[test]
fn a_first_launch_on_a_refused_home_writes_nothing() {
    let package = installed();
    let mut failures = Vec::new();
    // A shape with no state folder holds no pointer: only the rows without one run there.
    for (shapes, can_point) in [
        (&REFUSED_WITH_STATE[..], true),
        (&NO_STATE_FOLDER[..], false),
    ] {
        for &(name, make) in shapes {
            for (kind, repository) in [("empty folder", false), ("repository", true)] {
                if can_point {
                    let home = refused_home(name, make);
                    let folder = bare_folder(&home, "widgets", repository);
                    lay_pointer(&home, "widgets");
                    let label = format!("{name} cc in a pointed {kind}");
                    failures.extend(refused_launch(&home, &package, &folder, &["cc"], &label));
                }
                for flag in ["-l", "-a"] {
                    let home = refused_home(name, make);
                    let folder = bare_folder(&home, "gadgets", repository);
                    let label = format!("{name} cc {flag} in a new {kind}");
                    failures.extend(refused_launch(
                        &home,
                        &package,
                        &folder,
                        &["cc", flag],
                        &label,
                    ));
                }
                // No pointer and no role flag: the launch writes nothing under the HOME, so it
                // runs.
                let home = refused_home(name, make);
                let folder = bare_folder(&home, "widgets", repository);
                let label = format!("{name} cc in a new {kind}");
                failures.extend(initialized_launch(
                    &home,
                    &package,
                    &folder,
                    &["cc"],
                    &label,
                ));
            }
            if !can_point {
                continue;
            }
            // A first launch that stopped before CLAUDE.md is finished by the next one, whose
            // receipt goes to the switched store.
            let home = refused_home(name, make);
            let folder = bare_folder(&home, "widgets", true);
            let state = folder.join(moai_cli::PROJECT_STATE_DIR);
            fs::create_dir_all(&state).unwrap();
            fs::write(state.join("project.yaml"), profile_text("widgets")).unwrap();
            let sessions = folder
                .join(".git")
                .join(moai_cli::PROJECT_STATE_DIR)
                .join("sessions");
            fs::create_dir_all(&sessions).unwrap();
            fs::write(sessions.join(".init-lock"), "").unwrap();
            fs::write(sessions.join(".init-pending"), "").unwrap();
            lay_pointer(&home, "widgets");
            let label = format!("{name} cc finishing an interrupted first launch");
            failures.extend(refused_launch(&home, &package, &folder, &["cc"], &label));
        }
    }
    for flag in ["-l", "-a"] {
        let home = TempHome::new();
        home.make_rust_generation();
        let folder = bare_folder(&home, "gadgets", false);
        let label = format!("ready cc {flag} in a new folder");
        failures.extend(initialized_launch(
            &home,
            &package,
            &folder,
            &["cc", flag],
            &label,
        ));
    }
    assert!(
        failures.is_empty(),
        "{} problems:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// SPEC-20261127-home-write-check AC-3 (REQ-32, REQ-33): a launch with no role flag, in every
/// shape a folder can be in, is refused on a refused HOME exactly where it would write under the
/// HOME, and starts everywhere else. On a ready HOME every row starts, and the same rows write.
#[test]
fn a_first_launch_is_refused_only_where_it_would_write_under_home() {
    // Shape: a git repository, its settings already written, an interrupted first launch.
    const SHAPES: [(&str, bool, bool, bool); 5] = [
        ("empty folder", false, false, false),
        ("repository", true, false, false),
        ("settings without .git", false, true, false),
        ("settings in a repository", true, true, false),
        ("interrupted first launch", true, true, true),
    ];
    let package = installed();
    let mut failures = Vec::new();
    for (shape, repository, settings, pending) in SHAPES {
        for pointed in [false, true] {
            // The one write under the HOME: the receipt of a first profile, or of the CLAUDE.md an
            // interrupted launch still owes, where the project's pointer switches its store.
            let writes = pointed && (!settings || pending);
            let laid = |home: &TempHome| {
                let folder = bare_folder(home, "widgets", repository);
                if settings {
                    let state = folder.join(moai_cli::PROJECT_STATE_DIR);
                    fs::create_dir_all(&state).unwrap();
                    fs::write(state.join("project.yaml"), profile_text("widgets")).unwrap();
                }
                if pending {
                    let sessions = folder
                        .join(".git")
                        .join(moai_cli::PROJECT_STATE_DIR)
                        .join("sessions");
                    fs::create_dir_all(&sessions).unwrap();
                    fs::write(sessions.join(".init-lock"), "").unwrap();
                    fs::write(sessions.join(".init-pending"), "").unwrap();
                }
                if pointed {
                    lay_pointer(home, "widgets");
                }
                folder
            };
            let point = if pointed { "pointed" } else { "unpointed" };
            // A shape with no state folder holds no pointer.
            let mut refused = REFUSED_WITH_STATE.to_vec();
            if !pointed {
                refused.extend(NO_STATE_FOLDER);
            }
            for (name, make) in refused {
                let home = refused_home(name, make);
                let folder = laid(&home);
                let label = format!("{name} {point} {shape}");
                if writes {
                    failures.extend(refused_launch(&home, &package, &folder, &["cc"], &label));
                    continue;
                }
                let before = outside_projects(&home);
                failures.extend(initialized_launch(
                    &home,
                    &package,
                    &folder,
                    &["cc"],
                    &label,
                ));
                if outside_projects(&home) != before {
                    failures.push(format!("{label}: HOME changed"));
                }
            }
            let home = TempHome::new();
            home.make_rust_generation();
            let folder = laid(&home);
            let label = format!("ready {point} {shape}");
            let before = outside_projects(&home);
            failures.extend(initialized_launch(
                &home,
                &package,
                &folder,
                &["cc"],
                &label,
            ));
            if (outside_projects(&home) != before) != writes {
                failures.push(format!("{label}: writes under HOME, expected {writes}"));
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

/// A `gh` in `dir` that answers the reads `forge-report` makes and notes every other request in
/// `log`.
fn fake_gh(dir: &Path, log: &Path) -> PathBuf {
    let script = r#"#!/bin/sh
method=$3
url=
for a in "$@"; do case $a in https://*) url=$a ;; esac; done
if [ "$method" != GET ]; then
  echo "$method $url" >> '__LOG__'
  printf 'HTTP/2.0 201 Created\r\n\r\n{"id":9001}'
  exit 0
fi
case $url in
  */repos/acme/widgets) body='{"id":101}' ;;
  */issues/7) body='{"id":7001,"node_id":"I_7001","number":7}' ;;
  *) body='[]' ;;
esac
printf 'HTTP/2.0 200 OK\r\n\r\n%s' "$body"
"#;
    let path = dir.join("gh");
    common::write_executable(&path, &script.replace("__LOG__", log.to_str().unwrap()));
    path
}

/// `forge-report` of the not-run payload on `project` against the fake `gh`. Returns the command
/// and the file its remote writes are noted in.
fn report_case(home: &TempHome, project: &Path) -> (Case, PathBuf) {
    let mut case = Case::new(home);
    let dir = case.folder();
    let log = dir.join("writes");
    let gh = fake_gh(&dir, &log);
    case.envs.push((
        "MOAI_FORGE_GH_BIN".to_string(),
        gh.to_str().unwrap().to_string(),
    ));
    case.stdin = Some(include_str!("fixtures/forge/report/payload_not_run.json").to_string());
    case.set(&[
        "forge-report",
        project.to_str().unwrap(),
        "--permission-reference",
        PERMISSION,
    ]);
    (case, log)
}

/// The report of `case` with one local artifact of `project`, a file the publish path copies into
/// the project's evidence folder before its first remote read.
fn with_local_artifact(case: &mut Case, project: &Path) {
    let log = b"line 1\nline 2\n";
    fs::write(project.join("full.log"), log).unwrap();
    let mut payload: serde_json::Value =
        serde_json::from_str(case.stdin.as_deref().unwrap()).unwrap();
    payload["artifacts"] = serde_json::json!([{
        "kind": "local", "digest": moai_cli::digest(log), "size_bytes": log.len(),
        "location": "full.log", "retention": "unknown", "access": "private", "redacted": true,
        "source": "full.log",
    }]);
    case.stdin = Some(payload.to_string());
}

/// Puts a `gh` in front of the one of `case` that leaves a Go session registry in `go_folder`
/// before it answers, so the HOME is refused from the first remote read on.
fn turn_go_on_read(case: &mut Case, go_folder: &Path) {
    let (_, gh) = case
        .envs
        .iter_mut()
        .find(|(name, _)| name == "MOAI_FORGE_GH_BIN")
        .unwrap();
    let front = Path::new(gh.as_str()).with_file_name("gh-turning");
    let marks = go_folder.join("state").display().to_string();
    common::write_executable(
        &front,
        &format!(
            "#!/bin/sh\n/bin/mkdir -p '{marks}'\necho '[]' > '{marks}/active-sessions.json'\nexec '{gh}' \"$@\"\n"
        ),
    );
    *gh = front.to_str().unwrap().to_string();
}

/// The same report of a project that keeps its outbox reaches the remote.
fn kept_outbox_problems(home: &TempHome, package: &Installed, name: &str) -> Option<String> {
    let plain = store_project(home, "gadgets", false);
    let (mut case, log) = report_case(home, &plain);
    with_local_artifact(&mut case, &plain);
    let out = case.run(home, package);
    let wrote = fs::read_to_string(&log).is_ok_and(|sent| sent.starts_with("POST "))
        && moai_cli::state_root::path(&plain, "evidence").is_dir();
    (!wrote).then(|| format!("{name} project side: no write: {}", said(&out)))
}

/// SPEC-20261127-home-write-check AC-28: `forge-report` of a project whose outbox is switched into
/// a refused HOME stops before any remote write, and before it keeps a local artifact (REQ-32).
/// A HOME that turns refused only while the remote is read is stopped by the save of the outbox
/// entry, still before the remote write (REQ-33).
#[test]
fn a_switched_outbox_on_a_refused_home_sends_no_write() {
    let package = installed();
    let mut failures = Vec::new();
    // The shapes with no state folder take no switched outbox; the project side runs on them too.
    for (name, make) in NO_STATE_FOLDER {
        let home = refused_home(name, make);
        failures.extend(kept_outbox_problems(&home, &package, name));
    }
    for (name, make) in REFUSED_WITH_STATE {
        let home = refused_home(name, make);
        let switched = store_project(&home, "widgets", true);
        let (case, log) = report_case(&home, &switched);
        failures.extend(stopped(&home, &format!("{name} forge-report"), || {
            case.run(&home, &package)
        }));
        if let Ok(sent) = fs::read_to_string(&log) {
            failures.push(format!("{name}: remote writes were sent: {sent}"));
        }
        let (mut case, log) = report_case(&home, &switched);
        with_local_artifact(&mut case, &switched);
        failures.extend(stopped(&home, &format!("{name} artifact report"), || {
            case.run(&home, &package)
        }));
        if log.exists() || moai_cli::state_root::path(&switched, "evidence").exists() {
            failures.push(format!(
                "{name}: the artifact report wrote before it stopped"
            ));
        }

        failures.extend(kept_outbox_problems(&home, &package, name));
    }

    for (label, home, expected) in linked_store_homes() {
        let switched = store_project(&home, "widgets", true);
        let (mut case, log) = report_case(&home, &switched);
        with_local_artifact(&mut case, &switched);
        link_store(&home, "widgets", "forge/outbox");
        let before = home.snapshot();
        let out = case.run(&home, &package);
        for problem in refusal_problems(&home, &before, &out, &expected) {
            failures.push(format!("{label} forge-report: {problem}"));
        }
        if log.exists() {
            failures.push(format!("{label} forge-report: a remote write was sent"));
        }
    }

    // A HOME that turns Go while the remote is read: the save of the outbox entry stops.
    let home = TempHome::new();
    let switched = store_project(&home, "widgets", true);
    let state = home.path().join(MOAI_DIR);
    let (mut case, log) = report_case(&home, &switched);
    turn_go_on_read(&mut case, &state);
    let out = case.run(&home, &package);
    assert_eq!(classify_home(home.path()).generation, "go");
    if out.status.success() || !said(&out).contains(&refusal_of(&home)) {
        failures.push(format!("turned go: no refusal: {}", said(&out)));
    }
    if log.exists() || state.join("projects/widgets/forge").exists() {
        failures.push("turned go: wrote before it stopped".to_string());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The two project commands whose run can publish nothing and then leaves no receipt.
fn quiet_changes() -> [(&'static str, &'static str, Option<Value>); 2] {
    let [.., github, ci] = project_changes();
    [github, ci]
}

/// A refused HOME with a project both commands of [`quiet_changes`] published into while it kept
/// its stores, switched into the HOME since.
fn applied_then_switched(package: &Installed, name: &str, make: Fixture) -> (TempHome, PathBuf) {
    let home = refused_home(name, make);
    let project = store_project(&home, "widgets", false);
    for change in quiet_changes() {
        let out = planned(&home, package, change, &project).run(&home);
        assert!(out.status.success(), "{}", said(&out));
    }
    store_project(&home, "widgets", true);
    (home, project)
}

/// Switches the stores of project `widgets` into the HOME and moves the outbox entries it already
/// saved there, so a later report reads them from the switched store.
fn switch_outbox(home: &TempHome, project: &Path) {
    let kept = moai_cli::state_root::path(project, "forge/outbox");
    store_project(home, "widgets", true);
    let switched =
        moai_cli::layout::switched_dir_in(project, "forge/outbox", Some(home.path())).unwrap();
    fs::create_dir_all(switched.parent().unwrap()).unwrap();
    fs::rename(kept, switched).unwrap();
}

/// SPEC-20261127-home-write-check REQ-32: a `github-apply` or `project-ci-apply` that publishes
/// nothing writes nothing into a switched store, so a refused HOME does not stop it.
#[test]
fn a_switched_apply_that_publishes_nothing_runs_on_a_refused_home() {
    let package = installed();
    let mut failures = Vec::new();
    for (name, make) in REFUSED_WITH_STATE {
        let (home, project) = applied_then_switched(&package, name, make);
        for change in quiet_changes() {
            let label = format!("{name} second {}", change.1);
            let apply = planned(&home, &package, change, &project);
            let before = home.snapshot();
            let out = apply.run(&home);
            if !out.status.success() {
                failures.push(format!("{label}: {}", said(&out)));
            }
            if home.snapshot() != before {
                failures.push(format!("{label}: something changed"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// SPEC-20261127-home-write-check REQ-32, REQ-33: a run with no file to write still leaves a
/// receipt when it rewrites the manifest, so a refused HOME stops it.
#[test]
fn a_switched_apply_that_only_rewrites_the_manifest_stops_on_a_refused_home() {
    let package = installed();
    let manifests = [
        moai_cli::github_templates::manifest_rel,
        moai_cli::project_ci_plan::manifest_rel,
    ];
    let mut failures = Vec::new();
    for (name, make) in REFUSED_WITH_STATE {
        let (home, project) = applied_then_switched(&package, name, make);
        for (change, manifest) in quiet_changes().into_iter().zip(manifests) {
            // The same record in other bytes: no file differs, the manifest does.
            let path = project.join(manifest(&project));
            let record: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            fs::write(&path, record.to_string()).unwrap();
            let label = format!("{name} {} of the manifest", change.1);
            let apply = planned(&home, &package, change, &project);
            failures.extend(stopped(&home, &label, || apply.run(&home)));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A `gh` in place of the one of `case` that keeps the one report comment: it answers it in the
/// list and by its id with the body it was last sent. Returns its folder, outside the HOME:
/// `writes` notes the remote writes, `sent` holds the last body, a file `lost` fails the read by
/// id and a file `moved` makes the repository another one.
fn comment_gh(case: &mut Case) -> PathBuf {
    let dir = case.folder();
    let script = r#"#!/bin/sh
d='__DIR__'
url=
for a in "$@"; do case $a in https://*) url=$a ;; esac; done
comment() {
  printf '{"id":9001,"node_id":"C_9001","html_url":"https://github.com/acme/widgets/issues/7","author_association":"OWNER",'
  /usr/bin/tail -c +2 "$d/sent"
}
if [ "$3" != GET ]; then
  echo "$3 $url" >> "$d/writes"
  /bin/cat > "$d/sent"
  printf 'HTTP/2.0 201 Created\r\n\r\n{"id":9001}'
  exit 0
fi
case $url in
  */issues/comments/9001)
    if [ -e "$d/lost" ]; then printf 'HTTP/2.0 404 Not Found\r\n\r\n{}'; exit 1; fi ;;
esac
printf 'HTTP/2.0 200 OK\r\n\r\n'
case $url in
  */repos/acme/widgets) if [ -e "$d/moved" ]; then printf '{"id":102}'; else printf '{"id":101}'; fi ;;
  */issues/7) printf '{"id":7001,"node_id":"I_7001","number":7}' ;;
  */issues/comments/9001) comment ;;
  *) printf '['; if [ -e "$d/sent" ]; then comment; fi; printf ']' ;;
esac
"#;
    let path = dir.join("gh");
    common::write_executable(&path, &script.replace("__DIR__", dir.to_str().unwrap()));
    for (name, value) in &mut case.envs {
        if name == "MOAI_FORGE_GH_BIN" {
            *value = path.to_str().unwrap().to_string();
        }
    }
    dir
}

/// How many remote writes the `gh` of [`comment_gh`] was asked for.
fn remote_writes(gh: &Path) -> usize {
    fs::read_to_string(gh.join("writes")).map_or(0, |noted| noted.lines().count())
}

/// SPEC-20261127-home-write-check REQ-32: a `forge-report` of a switched outbox that saves no
/// entry is answered on a refused HOME as on a ready one.
#[test]
fn a_switched_report_that_saves_no_entry_answers_as_on_a_ready_home() {
    let package = installed();
    let mut failures = Vec::new();
    for (name, make) in REFUSED_WITH_STATE {
        // The identical report again, published while the project kept its outbox.
        let home = refused_home(name, make);
        let kept = store_project(&home, "widgets", false);
        let (mut case, _) = report_case(&home, &kept);
        let gh = comment_gh(&mut case);
        let first = case.run(&home, &package);
        assert!(first.status.success(), "{}", said(&first));
        switch_outbox(&home, &kept);
        let before = home.snapshot();
        let out = case.run(&home, &package);
        if !out.status.success() || envelope(out.clone())["result"]["action"] != "unchanged" {
            failures.push(format!("{name} unchanged: {}", said(&out)));
        }
        if home.snapshot() != before {
            failures.push(format!("{name} unchanged: something changed"));
        }
        if remote_writes(&gh) != 1 {
            failures.push(format!("{name} unchanged: a remote write was sent"));
        }

        // A comment this machine never published, and a repository that is another one.
        for (label, answer) in [
            (
                "edited",
                "it was edited since this machine last published it",
            ),
            ("moved", "conflict in issue reference"),
        ] {
            let home = refused_home(name, make);
            let switched = store_project(&home, "widgets", true);
            let (mut case, _) = report_case(&home, &switched);
            with_local_artifact(&mut case, &switched);
            let gh = comment_gh(&mut case);
            if label == "moved" {
                fs::write(gh.join("moved"), "").unwrap();
            } else {
                let edited = json!({"body": "<!-- moai:report run=rc1-07c-demo -->\nedited"});
                fs::write(gh.join("sent"), edited.to_string()).unwrap();
            }
            let state = fixture_state(&home);
            let before = tree(&state);
            let out = case.run(&home, &package);
            if out.status.success()
                || !said(&out).contains(answer)
                || said(&out).contains(&refusal_of(&home))
            {
                failures.push(format!("{name} {label}: {}", said(&out)));
            }
            if tree(&state) != before {
                failures.push(format!("{name} {label}: the HOME state changed"));
            }
            if remote_writes(&gh) != 0 {
                failures.push(format!("{name} {label}: a remote write was sent"));
            }
            // The artifact is kept, and the proposal saved, as on a ready HOME.
            let evidence = moai_cli::state_root::path(&switched, "evidence").join("rc1-07c-demo");
            if !evidence.join("full.log").is_file()
                || evidence.join("proposed-comment.md").is_file() != (label == "edited")
            {
                failures.push(format!("{name} {label}: the evidence differs"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// SPEC-20261127-home-write-check REQ-33: a report that would save the confirmation of a write of
/// unknown outcome stops on a refused HOME before it changes the project.
#[test]
fn a_switched_report_that_would_confirm_a_pending_write_stops_before_the_project() {
    let package = installed();
    let mut failures = Vec::new();
    for (name, make) in REFUSED_WITH_STATE {
        let home = refused_home(name, make);
        let kept = store_project(&home, "widgets", false);
        let (mut case, _) = report_case(&home, &kept);
        with_local_artifact(&mut case, &kept);
        let gh = comment_gh(&mut case);
        // The comment arrives, the read that confirms it does not.
        fs::write(gh.join("lost"), "").unwrap();
        let first = case.run(&home, &package);
        assert!(
            said(&first).contains("report publish outcome unknown"),
            "{}",
            said(&first)
        );
        fs::remove_file(gh.join("lost")).unwrap();
        switch_outbox(&home, &kept);
        failures.extend(stopped(&home, &format!("{name} pending report"), || {
            case.run(&home, &package)
        }));
        if remote_writes(&gh) != 1 {
            failures.push(format!("{name}: a second remote write was sent"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A command run from the HOME with an empty process table and no system git settings.
fn worktree_case(home: &TempHome) -> Case {
    let mut case = Case::new(home);
    case.envs
        .push(("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()));
    case
}

/// A repository below the HOME with one pushed commit and the branch `integ` at it.
fn pushed_repo(home: &TempHome, name: &str) -> PathBuf {
    let repo = fs::canonicalize(home.path())
        .unwrap()
        .join("work")
        .join(name);
    fs::create_dir_all(&repo).unwrap();
    git(home, &repo, &["init", "-q", "-b", "main"]);
    // The exclude file of the repository, so every worktree of it ignores the same two folders.
    let ignored = format!("{}/\ntarget/\n", moai_cli::PROJECT_STATE_DIR);
    fs::create_dir_all(repo.join(".git/info")).unwrap();
    fs::write(repo.join(".git/info/exclude"), ignored).unwrap();
    fs::write(repo.join("a.txt"), "a\n").unwrap();
    git(home, &repo, &["add", "a.txt"]);
    git(home, &repo, &["commit", "-q", "-m", "init"]);
    git(home, &repo, &["branch", "integ"]);
    git(
        home,
        &repo,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    repo
}

/// Where a project keeps the worktree `name`, below its own state folder.
fn near(repo: &Path, name: &str) -> PathBuf {
    repo.join(moai_cli::PROJECT_STATE_DIR)
        .join("worktrees")
        .join(name)
}

/// A clean, merged, pushed worktree at `at` holding cargo output only: the clean-up removes it
/// and the move takes it.
fn merged_worktree(home: &TempHome, repo: &Path, at: &Path) {
    let branch = format!("topic/{}", at.file_name().unwrap().to_str().unwrap());
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    git(
        home,
        repo,
        &["worktree", "add", "-q", "-b", &branch, at.to_str().unwrap()],
    );
    fs::create_dir_all(at.join("target/debug/deps")).unwrap();
    fs::write(
        at.join("target/CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .unwrap();
    fs::write(at.join("target/debug/.cargo-lock"), "").unwrap();
    fs::write(at.join("target/debug/deps/lib.rlib"), "x").unwrap();
}

/// The `result` of a preview a worktree row needs.
fn preview(home: &TempHome, package: &Installed, args: &[&str]) -> Value {
    let answer = envelope(worktree_case(home).ask(home, package, args));
    assert_eq!(answer["ok"], json!(true), "{args:?}: {answer}");
    answer["result"].clone()
}

/// The apply of `worktree-gc-plan` on `repo`, and the actions that plan names.
fn gc_apply(home: &TempHome, package: &Installed, repo: &Path) -> (Case, Vec<String>) {
    let later = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 86_400;
    let (r, now) = (repo.to_str().unwrap(), later.to_string());
    let read = [r, "--integration-ref", "integ", "--now-unix", &now];
    let plan = preview(home, package, &[&["worktree-gc-plan"], &read[..]].concat());
    let actions = plan["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["action"] != "skip")
        .map(|c| text_of(&c["action"]))
        .collect();
    let digest = text_of(&plan["plan_digest"]);
    let tail = [
        "--plan-digest",
        &digest,
        "--permission-reference",
        PERMISSION,
    ];
    let mut case = worktree_case(home);
    case.set(&[&["worktree-gc-apply"], &read[..], &tail[..]].concat());
    (case, actions)
}

/// The apply of `worktree-move-plan` from `repo` into `root`, with the number of moves it plans.
fn move_apply(home: &TempHome, package: &Installed, repo: &Path, root: &Path) -> (Case, u64) {
    let mut case = worktree_case(home);
    let observations = case.folder().join("observations.json");
    fs::write(
        &observations,
        json!({"schema_version": 1, "holds": {"source": "fixture", "branches": []}}).to_string(),
    )
    .unwrap();
    let read = [
        repo.to_str().unwrap(),
        "--root",
        root.to_str().unwrap(),
        "--observations",
        observations.to_str().unwrap(),
    ];
    let plan = preview(
        home,
        package,
        &[&["worktree-move-plan"], &read[..]].concat(),
    );
    let moves = plan["totals"]["move"].as_u64().unwrap();
    let digest = text_of(&plan["plan_digest"]);
    let tail = [
        "--plan-digest",
        &digest,
        "--permission-reference",
        PERMISSION,
    ];
    case.set(&[&["worktree-move-apply"], &read[..], &tail[..]].concat());
    (case, moves)
}

/// SPEC-20261127-home-write-check AC-29: a worktree command that would remove, move in or move out
/// something below a HOME state folder stops on a refused HOME before its first change; one that
/// changes nothing there runs as before; the landing cleanup names the refusal in its answer.
#[test]
fn a_worktree_command_that_would_write_home_stops_on_a_refused_home() {
    let package = installed();
    let mut failures = Vec::new();
    for (name, _) in REFUSED {
        let home = TempHome::new();
        home.make_rust_generation();
        let state = fs::canonicalize(home.path()).unwrap().join(MOAI_DIR);

        // Delete: a project-side worktree comes first in the plan, the HOME one second.
        let gc = pushed_repo(&home, "gc");
        merged_worktree(&home, &gc, &near(&gc, "near"));
        merged_worktree(&home, &gc, &state.join("worktrees/gc-home"));
        // Move in and move out.
        let mover = pushed_repo(&home, "mover");
        merged_worktree(&home, &mover, &near(&mover, "in"));
        let leaver = pushed_repo(&home, "leaver");
        merged_worktree(&home, &leaver, &state.join("worktrees/out"));
        // Nothing below a HOME state folder.
        let plain = pushed_repo(&home, "plain");
        merged_worktree(&home, &plain, &near(&plain, "only"));
        let moved = pushed_repo(&home, "moved");
        merged_worktree(&home, &moved, &near(&moved, "aside"));
        turn_refused(&home, name);

        let (apply, actions) = gc_apply(&home, &package, &gc);
        assert_eq!(actions, ["remove", "remove"], "{name}");
        failures.extend(stopped(&home, &format!("{name} gc remove"), || {
            apply.run(&home, &package)
        }));
        let into = state.join("worktrees");
        for (what, repo, root) in [
            ("move in", &mover, into.clone()),
            ("move out", &leaver, leaver.join(".claude/worktrees")),
        ] {
            let (apply, moves) = move_apply(&home, &package, repo, &root);
            assert_eq!(moves, 1, "{name} {what}");
            failures.extend(stopped(&home, &format!("{name} {what}"), || {
                apply.run(&home, &package)
            }));
        }

        let (apply, actions) = gc_apply(&home, &package, &plain);
        assert_eq!(actions, ["remove"], "{name}");
        let out = apply.run(&home, &package);
        if !out.status.success() || near(&plain, "only").exists() {
            failures.push(format!("{name} gc outside the HOME: {}", said(&out)));
        }
        let mut scratch = worktree_case(&home);
        let aside = scratch.folder().join("root");
        let (apply, moves) = move_apply(&home, &package, &moved, &aside);
        assert_eq!(moves, 1, "{name} move outside");
        let out = apply.run(&home, &package);
        if !out.status.success() || near(&moved, "aside").exists() {
            failures.push(format!("{name} move outside the HOME: {}", said(&out)));
        }
    }
    failures.extend(linked_state_folder_problems(&package));
    failures.extend(landing_cleanup_problems());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A HOME whose state folder is a link: git lists a worktree below it where the link leads, and
/// the clean-up still stops before it removes it.
fn linked_state_folder_problems(package: &Installed) -> Vec<String> {
    let home = TempHome::new();
    let mut scratch = worktree_case(&home);
    let target = fs::canonicalize(scratch.folder()).unwrap().join("state");
    fs::create_dir_all(&target).unwrap();
    std::os::unix::fs::symlink(&target, home.path().join(MOAI_DIR)).unwrap();
    let repo = pushed_repo(&home, "linked");
    merged_worktree(
        &home,
        &repo,
        &home.path().join(MOAI_DIR).join("worktrees/far"),
    );
    let (apply, actions) = gc_apply(&home, package, &repo);
    assert_eq!(actions, ["remove"], "linked state folder");
    let mut problems = stopped(&home, "linked state folder gc", || {
        apply.run(&home, package)
    });
    if !target.join("worktrees/far").is_dir() {
        problems.push("linked state folder gc: the worktree is gone".to_string());
    }
    problems
}

/// The landing cleanup of a card whose worktree lies below a HOME state folder, on a HOME that
/// is refused by the time the cleanup runs: what it answers and what it left.
fn landing_cleanup_problems() -> Vec<String> {
    use moai_cli::worktree_cleanup::{self, Request, Trigger};
    let home = TempHome::new();
    let earlier = fs::canonicalize(home.make_earlier_state_dir()).unwrap();
    let project = fs::canonicalize(home.project("demo")).unwrap();
    moai_cli::ledger::register(home.path(), "demo").unwrap();
    git(&home, &project, &["init", "-q", "-b", "integ"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git(&home, &project, &["add", "a.txt"]);
    git(&home, &project, &["commit", "-q", "-m", "one"]);
    let worktree = earlier.join("worktrees/landed");
    fs::create_dir_all(worktree.parent().unwrap()).unwrap();
    let at = worktree.to_str().unwrap();
    git(
        &home,
        &project,
        &["worktree", "add", "-q", "--detach", at, "integ"],
    );
    let p = project.to_str().unwrap();
    for args in [
        &[
            "card", "add", "--title", "t", "--ac", "done", "--scope", "apps/",
        ][..],
        &["card", "ready", "C-1"],
        &["card", "take", "C-1", "--worktree", at],
        &["card", "release", "C-1", "--generation", "1"],
    ] {
        let out = home
            .command(&[args, &["--project", p]].concat())
            .env(
                "CLAUDE_CODE_SESSION_ID",
                "aaaaaaaa-0000-4000-8000-00000000000a",
            )
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", said(&out));
    }
    home.make_go_generation();
    let refusal = refusal_of(&home);
    let kept = tree(&worktree);
    // The cleanup is a library call, and its plan reads the HOME of this process: another one
    // here, so the refusal comes from the HOME the cleanup is given. nextest runs each test in a
    // process of its own, and every command of this file clears the environment.
    let elsewhere = tempfile::tempdir().unwrap();
    std::env::set_var("HOME", elsewhere.path());
    let (key, value) = common::process_table();
    std::env::set_var(key, value);
    let answer = worktree_cleanup::run(
        &project,
        home.path(),
        &Request {
            card_id: 1,
            integration_ref: "integ",
            trigger: Trigger::Landing,
        },
    );
    let mut problems = Vec::new();
    if !answer["error"]
        .as_str()
        .is_some_and(|e| e.contains(&refusal))
    {
        problems.push(format!("landing cleanup: no refusal under error: {answer}"));
    }
    if !worktree.is_dir() || tree(&worktree) != kept {
        problems.push("landing cleanup: the worktree changed".to_string());
    }
    problems
}
