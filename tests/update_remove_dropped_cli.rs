//! SPEC-20261207-update-output AC-4 and AC-5 (D-4, REQ-4 to REQ-8): a file the earlier run
//! installed and the new package drops is planned as `remove` when its bytes still equal the
//! install record, and a confirmed apply moves it into the HOME backup folder instead of
//! leaving it. An edited file, a file with no record and a HOME that cannot take a backup keep
//! the file where it is. Packages and homes are built at runtime in temporary folders.

#![cfg(unix)]

mod common;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;

fn skill_md(body: &str) -> String {
    format!("---\nname: moai\ndescription: fixture package\n---\n# MoAI\n{body}\n")
}

fn write_pkg(dir: &Path, files: &[(&str, String)]) {
    for (rel, body) in files {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
}

/// A temporary HOME and two staged packages: v1 carries two workflow files (one nested), v2
/// drops both and changes `SKILL.md`.
fn setup() -> (TempDir, PathBuf, PathBuf, PathBuf) {
    let root = TempDir::new().unwrap();
    let rootp = root.path().to_path_buf();
    let home = rootp.join("home");
    fs::create_dir_all(&home).unwrap();
    let stage1 = rootp.join("stage-v1");
    let stage2 = rootp.join("stage-v2");
    write_pkg(
        &stage1,
        &[
            ("SKILL.md", skill_md("body v1")),
            ("workflows/update.md", "# UPDATE\nv1\n".into()),
            ("workflows/old/extra.md", "# EXTRA\nv1\n".into()),
        ],
    );
    write_pkg(&stage2, &[("SKILL.md", skill_md("body v2"))]);
    (root, home, stage1, stage2)
}

fn run_cli(home: &Path, args: &[&str], stdin: Option<&Value>) -> std::process::Output {
    let mut child = Command::new(EXE)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    if let Some(v) = stdin {
        match pipe.write_all(v.to_string().as_bytes()) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
            Err(e) => panic!("stdin write failed: {e}"),
        }
    }
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn ok_result(out: &std::process::Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout).expect("envelope JSON on stdout");
    assert_eq!(
        v["ok"],
        json!(true),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    v["result"].clone()
}

fn plan(home: &Path, stage: &Path) -> Value {
    let out = run_cli(
        home,
        &[
            "update-plan",
            home.to_str().unwrap(),
            stage.to_str().unwrap(),
        ],
        None,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    ok_result(&out)
}

fn apply_out(home: &Path, stage: &Path, plan: &Value) -> std::process::Output {
    run_cli(
        home,
        &[
            "update-apply",
            home.to_str().unwrap(),
            stage.to_str().unwrap(),
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        Some(plan),
    )
}

fn apply(home: &Path, stage: &Path, plan: &Value) -> Value {
    let out = apply_out(home, stage, plan);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    ok_result(&out)
}

fn claude<'a>(v: &'a Value, key: &str) -> &'a Value {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["host"] == json!("claude"))
        .expect("claude host")
}

fn action(plan: &Value, path: &str) -> String {
    claude(plan, "hosts")["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == json!(path))
        .map(|f| f["action"].as_str().unwrap().to_string())
        .unwrap_or_else(|| format!("missing {path}"))
}

fn skill(home: &Path) -> PathBuf {
    home.join(".claude/skills/moai")
}

/// The paths the install record of the claude host owns.
fn owned(home: &Path) -> Vec<String> {
    let installations = moai_cli::home_root::path(home).join("installations");
    let id = fs::read_dir(&installations)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.is_dir())
        .expect("one installation folder");
    let receipt: Value =
        serde_json::from_slice(&fs::read(id.join("hosts/moai/claude.json")).unwrap()).unwrap();
    receipt["owned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["path"].as_str().unwrap().to_string())
        .collect()
}

/// AC-4 (REQ-4, REQ-5, REQ-6): the dropped files we installed show as `remove` in the preview, a
/// file of the person's does not, and the confirmed apply moves them into the backup folder: the
/// copy holds the bytes, the skill folder no longer holds them (nor the folders they emptied), the
/// install record no longer owns them, and the person's file stays.
#[test]
fn a_dropped_file_we_installed_moves_into_the_backup_folder() {
    let (_t, home, stage1, stage2) = setup();
    let first = plan(&home, &stage1);
    apply(&home, &stage1, &first);
    fs::write(skill(&home).join("mine.md"), "mine\n").unwrap();

    let preview = plan(&home, &stage2);
    assert_eq!(action(&preview, "SKILL.md"), "update");
    assert_eq!(action(&preview, "workflows/update.md"), "remove");
    assert_eq!(action(&preview, "workflows/old/extra.md"), "remove");
    assert_eq!(action(&preview, "mine.md"), "preserved");
    assert!(
        skill(&home).join("workflows/update.md").is_file(),
        "a preview moves nothing"
    );

    let result = apply(&home, &stage2, &preview);
    assert_eq!(result["status"], json!("applied"), "{result}");
    let host = claude(&result, "hosts");
    let moved: Vec<&Value> = host["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["action"] == json!("remove"))
        .collect();
    assert_eq!(moved.len(), 2, "{result}");
    assert!(
        moved.iter().all(|f| f["published"] == json!(true)),
        "{result}"
    );

    let backup = PathBuf::from(host["backup_dir"].as_str().expect("a backup folder"));
    assert!(
        backup
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .ends_with("-claude-remove"),
        "{backup:?}"
    );
    assert_eq!(
        fs::read_to_string(backup.join("files/workflows/update.md")).unwrap(),
        "# UPDATE\nv1\n"
    );
    assert_eq!(
        fs::read_to_string(backup.join("files/workflows/old/extra.md")).unwrap(),
        "# EXTRA\nv1\n"
    );
    assert!(
        !skill(&home).join("workflows").exists(),
        "emptied folders go too"
    );
    assert_eq!(
        fs::read_to_string(skill(&home).join("mine.md")).unwrap(),
        "mine\n",
        "the person's file stays"
    );
    assert!(skill(&home).join("SKILL.md").is_file());
    let record = owned(&home);
    assert!(
        record.iter().all(|p| !p.starts_with("workflows/")),
        "the install record drops them: {record:?}"
    );

    // The next run has nothing left to remove.
    let again = plan(&home, &stage2);
    assert_eq!(
        action(&again, "workflows/update.md"),
        "missing workflows/update.md"
    );
}

/// AC-4 (REQ-4): a dropped file the person edited since is never planned as `remove`; it stays,
/// and so does the folder that holds it, while the untouched one moves.
#[test]
fn an_edited_dropped_file_stays() {
    let (_t, home, stage1, stage2) = setup();
    let first = plan(&home, &stage1);
    apply(&home, &stage1, &first);
    fs::write(
        skill(&home).join("workflows/update.md"),
        "# UPDATE\nv1\nMINE\n",
    )
    .unwrap();

    let preview = plan(&home, &stage2);
    assert_eq!(action(&preview, "workflows/update.md"), "remove_blocked");
    assert_eq!(action(&preview, "workflows/old/extra.md"), "remove");
    apply(&home, &stage2, &preview);
    assert_eq!(
        fs::read_to_string(skill(&home).join("workflows/update.md")).unwrap(),
        "# UPDATE\nv1\nMINE\n"
    );
    assert!(!skill(&home).join("workflows/old").exists());
}

/// AC-5 (REQ-8): a HOME whose state folder cannot take a backup leaves every dropped file in
/// place and says so in the plan; nothing is moved and no backup folder is made.
#[test]
fn a_home_that_cannot_take_a_backup_leaves_the_files_in_place() {
    let (_t, home, stage1, stage2) = setup();
    let first = plan(&home, &stage1);
    apply(&home, &stage1, &first);
    // The Go generation's session registry appears after the install: the marker that makes the
    // HOME refuse a backup.
    let state = moai_cli::home_root::path(&home);
    fs::create_dir_all(state.join("state")).unwrap();
    fs::write(state.join("state/active-sessions.json"), "[]").unwrap();

    let preview = plan(&home, &stage2);
    assert_eq!(action(&preview, "workflows/update.md"), "remove_blocked");
    let blocked = claude(&preview, "hosts")["backup_blocked"].to_string();
    assert!(blocked.contains("remove-dropped"), "{blocked}");
    // A HOME that still holds Go-generation files refuses the whole apply; either way nothing is
    // moved, and the plan above already said why the removal would have been blocked.
    let _ = apply_out(&home, &stage2, &preview);
    assert!(skill(&home).join("workflows/update.md").is_file());
    assert!(skill(&home).join("workflows/old/extra.md").is_file());
    assert!(!state.join("backups").exists());
}

/// AC-5 (REQ-8): a file changed after the preview is not moved: the apply refuses the stale plan
/// and writes nothing.
#[test]
fn a_file_changed_after_the_plan_is_not_moved() {
    let (_t, home, stage1, stage2) = setup();
    let first = plan(&home, &stage1);
    apply(&home, &stage1, &first);
    let preview = plan(&home, &stage2);
    assert_eq!(action(&preview, "workflows/update.md"), "remove");

    fs::write(
        skill(&home).join("workflows/update.md"),
        "# UPDATE\nv1\nLATE\n",
    )
    .unwrap();
    let out = apply_out(&home, &stage2, &preview);
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(
        fs::read_to_string(skill(&home).join("workflows/update.md")).unwrap(),
        "# UPDATE\nv1\nLATE\n"
    );
    assert!(skill(&home).join("workflows/old/extra.md").is_file());
}
