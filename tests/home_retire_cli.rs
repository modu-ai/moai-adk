//! #2871 U2: `home-retire-plan` / `home-retire-apply` / `home-retire-revert` on temporary HOME
//! folders only. The real HOME is never read or written: every case passes `--home <tempdir>`,
//! secrets are synthetic names with placeholder or no content.
#![cfg(unix)]

mod common;
#[path = "common/spawn_cap.rs"]
mod spawn_cap;
use common::CleanEnv;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;
const NOW: &str = "2026-11-14T12:00:00Z";
const STAMP: &str = "20261114T120000Z";
const LATER: &str = "2026-11-14T13:00:00Z";
const PERM: &str = "user approved in the fixture";

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

/// A Go-generation `~/.moai` with an entry of every kind the table names.
fn go_home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    write(
        &home,
        ".moai/user-assets.json",
        r#"{"schema_version": 1, "files": {}}"#,
    );
    write(&home, ".moai/state/active-sessions.json", "[]");
    write(&home, ".moai/credentials.yaml", "token: PLACEHOLDER\n");
    write(&home, ".moai/.env.glm", "GLM_API_KEY=PLACEHOLDER\n");
    write(&home, ".moai/.env.legacy", "KEY=PLACEHOLDER\n");
    write(&home, ".moai/cache/a.bin", "x");
    write(&home, ".moai/Logs/go.log", "x\n");
    write(&home, ".moai/run/x.pid", "1\n");
    write(
        &home,
        ".moai/config/sections/statusline.yaml",
        "preset: a\n",
    );
    write(&home, ".moai/specs/SPEC-1/spec.md", "# user spec\n");
    write(&home, ".moai/worktrees/projects/other/wt1/README", "x\n");
    write(&home, ".moai/my notes/n.txt", "spaces in the name\n");
    write(&home, ".moai/reports/r.md", "# report\n");
    (dir, home)
}

fn call(args: &[&str], envs: &[(&str, &str)]) -> Value {
    // REQ-3: one spawn permit per running child, so the binary's child count stays bounded.
    let _permit = spawn_cap::acquire();
    let out = Command::new(BIN)
        .args(args)
        .env_remove("MOAI_HOME")
        .envs([crate::common::process_table()])
        .envs(envs.iter().copied())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}

fn plan_with(home: &Path, now: &str, envs: &[(&str, &str)]) -> Value {
    let v = call(
        &[
            "home-retire-plan",
            "--home",
            home.to_str().unwrap(),
            "--now",
            now,
        ],
        envs,
    );
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn plan(home: &Path) -> Value {
    plan_with(home, NOW, &[])
}

fn apply_with(home: &Path, now: &str, digest: &str, perm: &str, envs: &[(&str, &str)]) -> Value {
    call(
        &[
            "home-retire-apply",
            "--home",
            home.to_str().unwrap(),
            "--now",
            now,
            "--plan-digest",
            digest,
            "--permission-reference",
            perm,
        ],
        envs,
    )
}

fn apply(home: &Path, digest: &str) -> Value {
    apply_with(home, NOW, digest, PERM, &[])
}

fn revert(home: &Path, extra: &[&str]) -> Value {
    let mut args = vec![
        "home-retire-revert",
        "--home",
        home.to_str().unwrap(),
        "--permission-reference",
        PERM,
    ];
    args.extend_from_slice(extra);
    call(&args, &[])
}

fn entry<'a>(plan: &'a Value, name: &str) -> &'a Value {
    plan["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == name)
        .unwrap_or_else(|| panic!("{name} missing: {plan}"))
}

fn act(plan: &Value, name: &str) -> (String, String) {
    let e = entry(plan, name);
    (
        e["action"].as_str().unwrap().to_string(),
        e["reason"].as_str().unwrap().to_string(),
    )
}

/// Every entry under `root`: relative path, kind, mode and, for a file, its bytes. Links are
/// listed by target, never followed.
fn tree(root: &Path) -> Vec<(String, String, u32, Vec<u8>)> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, String, u32, Vec<u8>)>) {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        for n in names {
            let p = dir.join(&n);
            let r = format!("{rel}/{}", n.to_string_lossy());
            let m = fs::symlink_metadata(&p).unwrap();
            let mode = m.permissions().mode();
            if m.file_type().is_symlink() {
                let t = fs::read_link(&p).unwrap();
                out.push((
                    r,
                    "link".into(),
                    mode,
                    t.to_string_lossy().as_bytes().to_vec(),
                ));
            } else if m.is_dir() {
                out.push((r.clone(), "dir".into(), mode, Vec::new()));
                walk(&p, &r, out);
            } else {
                out.push((r, "file".into(), mode, fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, "", &mut out);
    out
}

struct Kill(Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A program that keeps `dir` in use for as long as the test needs it: `cat` started in `dir`,
/// waiting on a pipe nobody writes to. It lives until the test drops it (`Kill` stops it) or the
/// test process ends (the pipe closes and `cat` reads end of file), so no clock decides how long
/// it lasts — a stand-in that sleeps for a fixed time ended first when a loaded machine ran the
/// test past it (SPEC-20261120-card-screen-work-count). The test's later commands read the real
/// process table (SPEC-20261122-test-process-table-default).
fn in_use(dir: PathBuf) -> Kill {
    crate::common::use_real_process_table();
    Kill(
        Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .current_dir(dir)
            .spawn()
            .unwrap(),
    )
}

fn retired(home: &Path) -> PathBuf {
    home.join(".moai-go-retired")
}

#[test]
fn retire_preview_classifies_every_entry_by_the_table_and_writes_nothing() {
    let (_d, home) = go_home();
    let before = tree(&home);
    let p = plan(&home);
    assert_eq!(p["action"], json!("retire"), "{p}");
    assert_eq!(p["writes"], json!(false));
    assert_eq!(p["state"]["generation"], json!("go"));
    // Go tool assets, settings and plain secrets retire; the name `Logs` matches `logs`
    // whatever its case.
    for name in [
        "user-assets.json",
        "state",
        "cache",
        "Logs",
        "run",
        "config",
        "credentials.yaml",
        ".env.legacy",
    ] {
        assert_eq!(act(&p, name).0, "retire", "{name}: {p}");
    }
    // The destination is inside the dated folder outside `~/.moai`.
    let dest = home.join(format!(".moai-go-retired/{STAMP}/cache"));
    assert_eq!(
        entry(&p, "cache")["destination"],
        json!(dest.to_str().unwrap())
    );
    // User data, unknown owners, the unknown name and the merge-candidate key stay.
    assert_eq!(act(&p, "specs"), ("keep".into(), "user_data".into()));
    assert_eq!(act(&p, "worktrees"), ("keep".into(), "user_data".into()));
    assert_eq!(act(&p, "reports"), ("keep".into(), "user_data".into()));
    assert_eq!(act(&p, "my notes"), ("keep".into(), "not_in_table".into()));
    assert_eq!(
        act(&p, ".env.glm"),
        ("keep".into(), "merge_candidate_kept".into())
    );
    assert_eq!(entry(&p, "config")["merge_candidate"], json!(true));
    assert_eq!(entry(&p, "specs")["destination"], Value::Null);
    assert_eq!(tree(&home), before, "the preview wrote something");
}

#[test]
fn retire_apply_moves_only_the_retire_entries_and_changes_no_byte() {
    let (_d, home) = go_home();
    // A secret nobody can open: the rename must not need to read it.
    let cred = home.join(".moai/credentials.yaml");
    fs::set_permissions(&cred, fs::Permissions::from_mode(0o000)).unwrap();
    let ino = fs::metadata(&cred).unwrap().ino();
    let p = plan(&home);
    let a = apply(&home, p["plan_digest"].as_str().unwrap());
    assert_eq!(a["ok"], json!(true), "{a}");
    let r = &a["result"];
    assert_eq!(r["state"], json!("applied"));
    assert_eq!(r["journal_state"], json!("committed"));
    let folder = retired(&home).join(STAMP);
    let mut kept: Vec<String> = fs::read_dir(home.join(".moai"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    kept.sort();
    assert_eq!(
        kept,
        [".env.glm", "my notes", "reports", "specs", "worktrees"],
        "{r}"
    );
    let mut moved: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    moved.sort();
    assert_eq!(
        moved,
        [
            ".env.legacy",
            "Logs",
            "cache",
            "config",
            "credentials.yaml",
            "run",
            "state",
            "user-assets.json"
        ]
    );
    // Same file, same mode, same bytes: a rename.
    let moved_cred = folder.join("credentials.yaml");
    assert_eq!(fs::metadata(&moved_cred).unwrap().ino(), ino);
    assert_eq!(
        fs::metadata(&moved_cred).unwrap().permissions().mode() & 0o777,
        0o000
    );
    assert_eq!(
        fs::read(folder.join("config/sections/statusline.yaml")).unwrap(),
        b"preset: a\n"
    );
    // The manifest names every moved item and its merge flag; the journal is committed.
    let manifest: Value = serde_json::from_slice(
        &fs::read(retired(&home).join(format!("retire-manifest-{STAMP}.json"))).unwrap(),
    )
    .unwrap();
    let items = manifest["items"].as_array().unwrap();
    assert_eq!(items.len(), 8, "{manifest}");
    let config = items.iter().find(|i| i["name"] == "config").unwrap();
    assert_eq!(config["merge_candidate"], json!(true));
    assert_eq!(config["class"], json!("config-guide"));
    assert!(retired(&home)
        .join(format!("move-journal-{STAMP}.json"))
        .is_file());
    fs::set_permissions(&moved_cred, fs::Permissions::from_mode(0o600)).unwrap();
}

#[test]
fn retire_rerun_after_apply_is_none_and_a_new_go_folder_retires_again() {
    let (_d, home) = go_home();
    let p = plan(&home);
    assert_eq!(
        apply(&home, p["plan_digest"].as_str().unwrap())["ok"],
        json!(true)
    );
    let again = plan_with(&home, LATER, &[]);
    assert_eq!(again["action"], json!("none"), "{again}");
    assert_eq!(again["counts"]["retire"], json!(0));
    // The Go generation recreates its run data (EnsureHomeLayout): it retires once more, into
    // its own dated folder, and the first backup stays.
    write(
        &home,
        ".moai/user-assets.json",
        r#"{"schema_version": 1, "files": {}}"#,
    );
    write(&home, ".moai/cache/b.bin", "y");
    let p2 = plan_with(&home, LATER, &[]);
    assert_eq!(p2["action"], json!("retire"), "{p2}");
    let a2 = apply_with(&home, LATER, p2["plan_digest"].as_str().unwrap(), PERM, &[]);
    assert_eq!(a2["ok"], json!(true), "{a2}");
    assert!(retired(&home).join(STAMP).join("cache/a.bin").is_file());
    assert!(retired(&home)
        .join("20261114T130000Z/cache/b.bin")
        .is_file());
}

#[test]
fn retire_apply_refuses_a_stale_digest_a_missing_reference_and_another_clock() {
    let (_d, home) = go_home();
    let p = plan(&home);
    let digest = p["plan_digest"].as_str().unwrap();
    let before = tree(&home);
    for (why, v) in [
        ("wrong digest", apply(&home, "0000")),
        ("no reference", apply_with(&home, NOW, digest, "", &[])),
        (
            "placeholder reference",
            apply_with(&home, NOW, digest, "placeholder", &[]),
        ),
        // Another `--now` names another dated folder: the preview's digest no longer holds.
        ("another clock", apply_with(&home, LATER, digest, PERM, &[])),
    ] {
        assert_eq!(v["ok"], json!(false), "{why}: {v}");
    }
    assert_eq!(tree(&home), before, "a refused apply wrote something");
    // A top-level entry appeared after the preview: the digest is stale.
    write(&home, ".moai/appeared-later.bin", "z");
    let stale = apply(&home, digest);
    assert_eq!(stale["ok"], json!(false), "{stale}");
    assert!(!retired(&home).exists());
}

#[test]
fn retire_in_use_entries_stay_and_an_unreadable_process_table_moves_nothing() {
    let (_d, home) = go_home();
    let _cwd = in_use(home.join(".moai/Logs"));
    let p = plan(&home);
    assert_eq!(
        act(&p, "Logs"),
        ("skip-in-use".into(), "process_cwd".into())
    );
    assert_eq!(act(&p, "cache").0, "retire");
    assert_eq!(entry(&p, "Logs")["destination"], Value::Null);
    // The apply re-checks: a stop-and-go program that appeared after the preview is skipped
    // by the journal, not moved.
    let a = apply(&home, p["plan_digest"].as_str().unwrap());
    assert_eq!(a["ok"], json!(true), "{a}");
    assert!(home.join(".moai/Logs/go.log").is_file());
    assert!(!retired(&home).join(STAMP).join("Logs").exists());
    // A machine whose process table cannot be read moves nothing (fail-closed).
    let (_d2, home2) = go_home();
    let p2 = plan_with(&home2, NOW, &[("MOAI_TEST_PROCESS_CHECK", "unavailable")]);
    assert_eq!(p2["counts"]["retire"], json!(0), "{p2}");
    assert_eq!(act(&p2, "cache").0, "skip-in-use");
}

#[test]
fn retire_blocks_when_the_machine_or_the_folders_are_not_safe() {
    // MOAI_HOME points elsewhere: the Go state may live there.
    let (_d, home) = go_home();
    let p = plan_with(&home, NOW, &[("MOAI_HOME", "/somewhere/else")]);
    assert_eq!(p["action"], json!("blocked"));
    assert!(
        p["blocks"].to_string().contains("moai_home_elsewhere"),
        "{p}"
    );
    // A live Go session.
    let (_d, home) = go_home();
    let me = std::process::id();
    write(
        &home,
        ".moai/state/active-sessions.json",
        &format!(r#"[{{"pid": {me}}}]"#),
    );
    let p = plan(&home);
    assert_eq!(p["action"], json!("blocked"));
    assert!(p["blocks"].to_string().contains("go_session_live"), "{p}");
    // The retired folder is a link.
    let (_d, home) = go_home();
    fs::create_dir(home.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(home.join("elsewhere"), retired(&home)).unwrap();
    let p = plan(&home);
    assert_eq!(p["action"], json!("blocked"));
    assert!(
        p["blocks"]
            .to_string()
            .contains("retired_root_not_a_folder"),
        "{p}"
    );
    // The dated folder is taken.
    let (_d, home) = go_home();
    fs::create_dir_all(retired(&home).join(STAMP)).unwrap();
    let p = plan(&home);
    assert_eq!(p["action"], json!("blocked"));
    assert!(p["blocks"].to_string().contains("stamp_taken"), "{p}");
    // Other generations have nothing to retire.
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    assert_eq!(plan(&home)["action"], json!("none"));
}

/// Boundary: 500 entries are listed, 501 are not fully listed and block.
#[test]
fn retire_entry_limit_is_500() {
    let (_d, home) = go_home();
    let moai = home.join(".moai");
    let have = fs::read_dir(&moai).unwrap().count();
    for i in 0..(500 - have) {
        fs::write(moai.join(format!("f{i:04}")), "x").unwrap();
    }
    let p = plan(&home);
    assert_eq!(p["total"], json!(500));
    assert_eq!(p["action"], json!("retire"), "{p}");
    fs::write(moai.join("one-more"), "x").unwrap();
    let p = plan(&home);
    assert_eq!(p["total"], json!(501));
    assert_eq!(p["action"], json!("blocked"));
    assert!(p["blocks"].to_string().contains("not_fully_listed"));
}

#[test]
fn retire_revert_restores_the_tree_byte_for_byte_and_a_second_one_changes_nothing() {
    let (_d, home) = go_home();
    let before = tree(&home);
    let p = plan(&home);
    assert_eq!(
        apply(&home, p["plan_digest"].as_str().unwrap())["ok"],
        json!(true)
    );
    assert_ne!(tree(&home), before);
    let r = revert(&home, &[]);
    assert_eq!(r["ok"], json!(true), "{r}");
    assert_eq!(r["result"]["state"], json!("reverted"));
    // Everything but the empty dated folder and the two records is back.
    let after: Vec<_> = tree(&home)
        .into_iter()
        .filter(|(n, ..)| !n.starts_with("/.moai-go-retired"))
        .collect();
    assert_eq!(after, before.to_vec());
    let again = revert(&home, &[]);
    assert_eq!(again["ok"], json!(true), "{again}");
    assert_eq!(again["result"]["changed"], json!(false));
    // A refused reference writes nothing.
    assert_eq!(
        call(
            &[
                "home-retire-revert",
                "--home",
                home.to_str().unwrap(),
                "--permission-reference",
                ""
            ],
            &[]
        )["ok"],
        json!(false)
    );
}

#[test]
fn retire_revert_leaves_an_entry_that_was_replaced_since() {
    let (_d, home) = go_home();
    let p = plan(&home);
    assert_eq!(
        apply(&home, p["plan_digest"].as_str().unwrap())["ok"],
        json!(true)
    );
    // Go made a new `cache` meanwhile: the retired one must not land on top of it.
    write(&home, ".moai/cache/new.bin", "n");
    let r = revert(&home, &["--stamp", STAMP]);
    assert_eq!(r["ok"], json!(true), "{r}");
    assert_eq!(r["result"]["state"], json!("revert_partial"), "{r}");
    assert!(home.join(".moai/cache/new.bin").is_file());
    assert!(!home.join(".moai/cache/a.bin").exists());
    assert!(retired(&home).join(STAMP).join("cache/a.bin").is_file());
    assert!(
        home.join(".moai/run/x.pid").is_file(),
        "the others came back"
    );
}

/// A preview that is blocked has a digest too; the apply must still refuse to move anything.
#[test]
fn retire_apply_refuses_a_blocked_preview_even_with_its_own_digest() {
    let (_d, home) = go_home();
    let me = std::process::id();
    write(
        &home,
        ".moai/state/active-sessions.json",
        &format!(r#"[{{"pid": {me}}}]"#),
    );
    let p = plan(&home);
    assert_eq!(p["action"], json!("blocked"), "{p}");
    let before = tree(&home);
    let a = apply(&home, p["plan_digest"].as_str().unwrap());
    assert_eq!(a["ok"], json!(false), "{a}");
    assert_eq!(tree(&home), before, "a blocked apply wrote something");
    assert!(!retired(&home).exists());
}

/// A folder that holds another checkout stays: renaming it would orphan the registration.
#[test]
fn retire_keeps_a_folder_that_holds_a_nested_checkout() {
    let (_d, home) = go_home();
    fs::create_dir_all(home.join(".moai/cache/proj/.git")).unwrap();
    let p = plan(&home);
    assert_eq!(act(&p, "cache"), ("keep".into(), "nested_checkout".into()));
    assert_eq!(act(&p, "run").0, "retire");
    let a = apply(&home, p["plan_digest"].as_str().unwrap());
    assert_eq!(a["ok"], json!(true), "{a}");
    assert!(home.join(".moai/cache/proj/.git").is_dir());
}

/// Two retires, then a revert without `--stamp`: the newest one comes back, the older stays.
#[test]
fn retire_revert_without_a_stamp_undoes_the_newest_retire_only() {
    let (_d, home) = go_home();
    let p = plan(&home);
    assert_eq!(
        apply(&home, p["plan_digest"].as_str().unwrap())["ok"],
        json!(true)
    );
    write(
        &home,
        ".moai/user-assets.json",
        r#"{"schema_version": 1, "files": {}}"#,
    );
    write(&home, ".moai/cache/b.bin", "y");
    let p2 = plan_with(&home, LATER, &[]);
    let a2 = apply_with(&home, LATER, p2["plan_digest"].as_str().unwrap(), PERM, &[]);
    assert_eq!(a2["ok"], json!(true), "{a2}");
    let r = revert(&home, &[]);
    assert_eq!(r["ok"], json!(true), "{r}");
    assert_eq!(r["result"]["state"], json!("reverted"), "{r}");
    assert!(
        home.join(".moai/cache/b.bin").is_file(),
        "the newest came back"
    );
    assert!(
        retired(&home).join(STAMP).join("cache/a.bin").is_file(),
        "the older stays retired"
    );
    // Naming the older one brings back what it can; `cache` is occupied again, so it stays.
    let r = revert(&home, &["--stamp", STAMP]);
    assert_eq!(r["result"]["state"], json!("revert_partial"), "{r}");
    assert!(home.join(".moai/run/x.pid").is_file());
    assert!(home.join(".moai/cache/b.bin").is_file());
}

/// The dated backup folder is private to the user.
#[test]
fn retire_makes_the_backup_folders_private() {
    let (_d, home) = go_home();
    let p = plan(&home);
    assert_eq!(
        apply(&home, p["plan_digest"].as_str().unwrap())["ok"],
        json!(true)
    );
    for dir in [retired(&home), retired(&home).join(STAMP)] {
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700,
            "{}",
            dir.display()
        );
    }
}

/// A name that is not valid UTF-8 cannot be classified: the whole preview is blocked. (A
/// file system that refuses such a name, like APFS, cannot hold the case; the Linux CI does.)
#[test]
fn retire_blocks_on_a_name_it_cannot_read() {
    use std::os::unix::ffi::OsStrExt;
    let (_d, home) = go_home();
    let bad = std::ffi::OsStr::from_bytes(b"bad-\xff-name");
    if fs::write(home.join(".moai").join(bad), "x").is_err() {
        return;
    }
    let p = plan(&home);
    assert_eq!(p["action"], json!("blocked"), "{p}");
    assert!(p["blocks"].to_string().contains("unreadable_names"), "{p}");
}

/// A HOME with this generation's marker and Go items left over (`rust-first`) retires those
/// Go items too, but keeps the names both generations write.
#[test]
fn retire_acts_on_a_rust_first_home_and_keeps_shared_names() {
    let (_d, home) = go_home();
    write(
        &home,
        ".moai/moai-cli.json",
        r#"{"schema_version":2,"generation":"moai-cli"}"#,
    );
    let p = plan(&home);
    assert_eq!(p["state"]["generation"], json!("rust-first"), "{p}");
    assert_eq!(p["action"], json!("retire"), "{p}");
    assert_eq!(act(&p, "cache").0, "retire");
    assert_eq!(act(&p, "state"), ("keep".into(), "shared_name".into()));
    assert_eq!(act(&p, "config"), ("keep".into(), "shared_name".into()));
    assert_eq!(
        act(&p, "moai-cli.json"),
        ("keep".into(), "this_generation".into())
    );
}

/// A session lock that cannot be judged (here a folder where the file should be) blocks.
#[test]
fn retire_blocks_when_the_session_lock_cannot_be_judged() {
    let (_d, home) = go_home();
    fs::create_dir_all(home.join(".moai/state/active-sessions.json.lock")).unwrap();
    let p = plan(&home);
    assert_eq!(p["action"], json!("blocked"), "{p}");
    assert!(
        p["blocks"].to_string().contains("session_lock_unknown"),
        "{p}"
    );
}

const LATER2: &str = "2026-11-14T14:00:00Z";
const MARKER_HOLDERS: [&str; 3] = ["user-assets.json", "state", "credentials.yaml"];

/// Codex review 4574332849 on #2970: a retire that skipped an entry in use must not take the
/// Go markers with it, or the HOME is no longer `go`, the next preview lists nothing and the
/// skipped entry can never retire. The entries that hold a marker wait; the rest retire.
#[test]
fn retire_keeps_the_go_markers_until_the_entries_in_use_are_free() {
    let (_d, home) = go_home();
    let busy = in_use(home.join(".moai/Logs"));
    let p = plan(&home);
    assert_eq!(act(&p, "Logs").0, "skip-in-use", "{p}");
    for n in MARKER_HOLDERS {
        assert_eq!(
            act(&p, n),
            ("keep".into(), "marker_waits_for_in_use".into()),
            "{n}: {p}"
        );
        assert_eq!(entry(&p, n)["destination"], Value::Null, "{n}");
    }
    assert_eq!(act(&p, "cache").0, "retire", "{p}");
    let a = apply(&home, p["plan_digest"].as_str().unwrap());
    assert_eq!(a["ok"], json!(true), "{a}");
    // Nothing the journal was asked to move was skipped: the usual next step.
    assert_eq!(a["result"]["partial"], json!(false), "{a}");
    assert!(a["result"]["rerun"].as_str().unwrap().contains("`none`"));
    for n in MARKER_HOLDERS {
        assert!(home.join(".moai").join(n).exists(), "{n} moved too early");
    }
    assert!(!home.join(".moai/cache").exists());
    // Still a Go HOME: the next preview lists the entry in use and the markers, and waits.
    let wait = plan_with(&home, LATER, &[]);
    assert_eq!(wait["state"]["generation"], json!("go"), "{wait}");
    assert_eq!(act(&wait, "Logs").0, "skip-in-use", "{wait}");
    assert_eq!(wait["action"], json!("none"), "{wait}");
    // The program stops: the entry that was in use retires with the markers, and the HOME is done.
    drop(busy);
    let free = plan_with(&home, LATER, &[]);
    assert_eq!(free["action"], json!("retire"), "{free}");
    for n in MARKER_HOLDERS.into_iter().chain(["Logs"]) {
        assert_eq!(act(&free, n).0, "retire", "{n}: {free}");
    }
    let done = apply_with(
        &home,
        LATER,
        free["plan_digest"].as_str().unwrap(),
        PERM,
        &[],
    );
    assert_eq!(done["ok"], json!(true), "{done}");
    assert!(!home.join(".moai/Logs").exists());
    for n in MARKER_HOLDERS {
        assert!(!home.join(".moai").join(n).exists(), "{n} stayed");
    }
    let end = plan_with(&home, LATER2, &[]);
    assert_eq!(end["action"], json!("none"), "{end}");
}

/// The wait applies to a mixed HOME too (a valid Rust marker beside the Go ones): without the
/// Go markers it would read as `rust` and the rest could never retire.
#[test]
fn retire_keeps_the_go_markers_on_a_mixed_home_while_an_entry_is_in_use() {
    let (_d, home) = go_home();
    write(
        &home,
        ".moai/moai-cli.json",
        r#"{"schema_version":1,"generation":"moai-cli"}"#,
    );
    let _busy = in_use(home.join(".moai/run"));
    let p = plan(&home);
    assert_eq!(p["state"]["generation"], json!("mixed"), "{p}");
    assert_eq!(act(&p, "run").0, "skip-in-use", "{p}");
    assert_eq!(act(&p, "cache").0, "retire", "{p}");
    // `logs` is written by this generation too (#2871 decision 6887464608): on a mixed HOME it
    // is a shared name like `state` and `config`, kept in place and not judged for use.
    assert_eq!(
        act(&p, "Logs"),
        ("keep".into(), "shared_name".into()),
        "{p}"
    );
    assert_eq!(
        act(&p, "credentials.yaml"),
        ("keep".into(), "marker_waits_for_in_use".into()),
        "{p}"
    );
}

/// With nothing in use the markers retire with everything else, as before.
#[test]
fn retire_moves_the_go_markers_when_nothing_is_in_use() {
    let (_d, home) = go_home();
    let p = plan(&home);
    for n in MARKER_HOLDERS {
        assert_eq!(act(&p, n).0, "retire", "{n}: {p}");
    }
}

/// Codex review 4574332851 on #2970: a revert replays renames into `~/.moai`; if that folder
/// became a link, the retired entries (a credentials file among them) would land wherever the
/// link points while the journal reports success. It is refused before any move.
#[test]
fn retire_revert_refuses_a_home_folder_that_became_a_link() {
    let (_d, home) = go_home();
    let p = plan(&home);
    assert_eq!(
        apply(&home, p["plan_digest"].as_str().unwrap())["ok"],
        json!(true)
    );
    let aside = home.join("aside");
    fs::rename(home.join(".moai"), &aside).unwrap();
    let elsewhere = home.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, home.join(".moai")).unwrap();
    let before = tree(&retired(&home));
    let r = revert(&home, &[]);
    assert_eq!(r["ok"], json!(false), "{r}");
    assert!(r.to_string().contains("nothing was moved"), "{r}");
    assert!(
        fs::read_dir(&elsewhere).unwrap().next().is_none(),
        "the retired entries landed through the link"
    );
    assert_eq!(tree(&retired(&home)), before, "the backup changed");
    // The folder is a real one again: the same revert goes through.
    fs::remove_file(home.join(".moai")).unwrap();
    fs::rename(&aside, home.join(".moai")).unwrap();
    let ok = revert(&home, &[]);
    assert_eq!(ok["ok"], json!(true), "{ok}");
    assert!(home.join(".moai/cache/a.bin").is_file());
}

/// `.moai` replaced by a plain file is refused the same way.
#[test]
fn retire_revert_refuses_a_home_folder_that_is_a_file() {
    let (_d, home) = go_home();
    let p = plan(&home);
    assert_eq!(
        apply(&home, p["plan_digest"].as_str().unwrap())["ok"],
        json!(true)
    );
    fs::remove_dir_all(home.join(".moai")).unwrap();
    fs::write(home.join(".moai"), "not a folder").unwrap();
    let r = revert(&home, &[]);
    assert_eq!(r["ok"], json!(false), "{r}");
    assert!(retired(&home).join(STAMP).join("cache/a.bin").is_file());
}

/// #2996 audit note N1: an entry that became busy after the preview changes the plan digest, so
/// the apply refuses the stale plan and writes nothing. (`partial: true` is therefore reachable only
/// in the short gap between the digest check and the move itself, which no CLI test can hit; the
/// wording of that case is pinned by the unit test on `rerun_text`.)
#[test]
fn retire_apply_refuses_a_stale_plan_when_an_entry_became_busy_after_the_preview() {
    let (_d, home) = go_home();
    let p = plan(&home);
    assert_eq!(act(&p, "Logs").0, "retire", "{p}");
    let _busy = in_use(home.join(".moai/Logs"));
    let a = apply(&home, p["plan_digest"].as_str().unwrap());
    assert_eq!(a["ok"], json!(false), "{a}");
    assert_eq!(a["error"]["kind"], json!("stale_plan"), "{a}");
    assert!(home.join(".moai/Logs/go.log").is_file(), "{a}");
    assert!(home.join(".moai/cache/a.bin").is_file(), "{a}");
    assert!(!retired(&home).exists(), "{a}");
}

/// #2996 audit note N2: a `~/.moai` that is absent is not the link refusal; the replay is left to
/// say what it could not put back, and nothing lands outside the HOME.
#[test]
fn retire_revert_does_not_refuse_an_absent_home_folder_as_a_link() {
    let (_d, home) = go_home();
    let p = plan(&home);
    assert_eq!(
        apply(&home, p["plan_digest"].as_str().unwrap())["ok"],
        json!(true)
    );
    fs::remove_dir_all(home.join(".moai")).unwrap();
    let r = revert(&home, &[]);
    assert!(
        !r.to_string().contains("is a link or not a folder"),
        "an absent folder was refused as a link: {r}"
    );
}

/// #2996 audit note N3: the preview says why the markers wait, and only while something is in use.
#[test]
fn retire_preview_warns_that_the_markers_wait_only_while_an_entry_is_in_use() {
    let (_d, home) = go_home();
    let calm = plan(&home);
    assert!(
        !calm["warnings"]
            .to_string()
            .contains("hold a Go marker wait"),
        "{calm}"
    );
    let _busy = in_use(home.join(".moai/Logs"));
    let busy = plan(&home);
    let warnings = busy["warnings"].as_array().unwrap();
    assert_eq!(
        warnings
            .iter()
            .filter(|w| w.as_str().unwrap().contains("hold a Go marker wait"))
            .count(),
        1,
        "{busy}"
    );
}

// ---- the Go session registry of a mixed HOME (SPEC-20261127-home-write-check revision 3) ----

#[path = "update_adopt_cli/trees.rs"]
#[allow(dead_code)] // this file copies a tree and uses none of the other helpers
mod trees;

const REGISTRY: &str = ".moai/state/active-sessions.json";
const REGISTRY_ENTRY: &str = "state/active-sessions.json";
const LOCK: &str = ".moai/state/active-sessions.json.lock";
const OTHER_STATE: &str = ".moai/state/statusline.json";

/// A `mixed` HOME whose only Go marker is the session registry, with its lock file (held by
/// nobody) and another file in the shared `state` folder.
fn mixed_registry_home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    write(
        &home,
        ".moai/moai-cli.json",
        r#"{"schema_version":1,"generation":"moai-cli"}"#,
    );
    write(&home, REGISTRY, "[]");
    write(&home, LOCK, "");
    write(&home, OTHER_STATE, "mine\n");
    write(&home, ".moai/cache/a.bin", "x");
    (dir, home)
}

fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn lists_for_retire(plan: &Value, name: &str) -> bool {
    plan["entries"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["name"] == name && e["action"] == "retire")
}

/// AC-20: `moai update --confirm-home` moves the registry file alone out of the shared `state`
/// folder, and the HOME then takes `moai update --confirm`.
#[test]
fn the_home_part_retires_the_go_session_registry_of_a_mixed_home() {
    let (_d, home) = mixed_registry_home();
    let build = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(build.path()).unwrap().join("versions/v1");
    fs::create_dir_all(root.join("bin")).unwrap();
    let exe = root.join("bin/moai");
    common::copy_executable(Path::new(BIN), &exe);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    trees::copy_tree(&repo.join("skills/moai"), &root.join("skills/moai"));
    trees::copy_tree(&repo.join("agents"), &root.join("agents"));
    let update = |args: &[&str]| -> Value {
        let _permit = spawn_cap::acquire();
        let out = Command::new(&exe)
            .args(args)
            .clean_env()
            .env("PATH", "/usr/sbin:/usr/bin:/bin:/sbin")
            .env("HOME", &home)
            .env("LC_ALL", "C")
            .current_dir(&home)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
        assert!(
            out.status.success() && v["ok"] == json!(true),
            "{args:?}: {v}"
        );
        v["result"].clone()
    };

    let p = update(&["update"]);
    let token = p["home"]["confirm_token"]
        .as_str()
        .unwrap_or_else(|| panic!("no home token: {p}"));
    update(&["update", "--confirm-home", token]);

    let folder = fs::read_dir(retired(&home))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.is_dir())
        .unwrap();
    assert_eq!(read(&folder.join(REGISTRY_ENTRY)), "[]");
    assert!(!home.join(REGISTRY).exists());
    assert_eq!(read(&home.join(LOCK)), "");
    assert_eq!(read(&home.join(OTHER_STATE)), "mine\n");

    let p = update(&["update"]);
    update(&["update", "--confirm", p["plan_digest"].as_str().unwrap()]);
}

/// AC-21: a live Go session and one that cannot be judged stop the home part as a whole; while
/// another entry is in use the registry waits with the other marker holders.
#[test]
fn a_live_or_unjudged_go_session_keeps_the_registry() {
    let (_d, home) = mixed_registry_home();
    let quiet = plan(&home);
    assert!(lists_for_retire(&quiet, REGISTRY_ENTRY), "{quiet}");
    assert_eq!(act(&quiet, "state"), ("keep".into(), "shared_name".into()));

    for label in ["live pid", "held lock", "registry that is not JSON"] {
        let (_d, home) = mixed_registry_home();
        let mut held = None;
        match label {
            "live pid" => write(
                &home,
                REGISTRY,
                &format!(r#"[{{"pid":{}}}]"#, std::process::id()),
            ),
            "held lock" => {
                let lock = fs::File::open(home.join(LOCK)).unwrap();
                lock.lock().unwrap();
                held = Some(lock);
            }
            _ => write(&home, REGISTRY, "not json"),
        }
        let p = plan(&home);
        assert_eq!(p["action"], json!("blocked"), "{label}: {p}");
        let before = tree(&home);
        let a = apply(&home, p["plan_digest"].as_str().unwrap());
        assert_eq!(a["ok"], json!(false), "{label}: {a}");
        assert_eq!(tree(&home), before, "{label}");
        drop(held);
    }

    let (_d, home) = mixed_registry_home();
    write(&home, ".moai/run/x.pid", "1\n");
    let _busy = in_use(home.join(".moai/run"));
    let p = plan(&home);
    assert_eq!(act(&p, "run").0, "skip-in-use", "{p}");
    assert_eq!(
        act(&p, REGISTRY_ENTRY),
        ("keep".into(), "marker_waits_for_in_use".into()),
        "{p}"
    );
}

/// The user's pick for revision 3 (card note 11307): the session registry alone never holds back
/// `home-install`; only the home part of `moai update` retires it. A registry a program holds
/// open makes the other marker holders wait, and those still hold the install back.
#[test]
fn the_install_waits_for_go_items_but_not_for_the_session_registry() {
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    write(
        &home,
        ".moai/moai-cli.json",
        r#"{"schema_version":1,"generation":"moai-cli"}"#,
    );
    write(&home, REGISTRY, "[]");
    // The earlier state folder, so the install has something to move.
    write(
        &home.join(moai_cli::HOME_STATE_DIR),
        "receipts/r.json",
        "{}\n",
    );
    let install = || {
        let h = home.to_str().unwrap();
        let v = call(&["home-install-plan", "--home", h, "--now", NOW], &[]);
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    };
    let p = install();
    assert_eq!(p["action"], json!("install"), "{p}");

    // Another Go marker is a Go item still to retire.
    write(
        &home,
        ".moai/user-assets.json",
        r#"{"schema_version": 1, "files": {}}"#,
    );
    let p = install();
    assert_eq!(p["blocks"], json!(["go_items_not_retired:1"]), "{p}");

    // It waits while a program holds the registry open, and still holds the install back.
    common::use_real_process_table();
    let _tail = Kill(
        Command::new("tail")
            .arg("-f")
            .arg(home.join(REGISTRY))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let retire = plan(&home);
    assert_eq!(act(&retire, REGISTRY_ENTRY).0, "skip-in-use", "{retire}");
    assert_eq!(
        act(&retire, "user-assets.json"),
        ("keep".into(), "marker_waits_for_in_use".into()),
        "{retire}"
    );
    let p = install();
    assert_eq!(p["blocks"], json!(["go_items_not_retired:1"]), "{p}");
}

/// AC-22: the revert puts the registry back, overwrites nothing and writes through no link; the
/// home part moves nothing through a linked `state` folder or a linked registry.
#[test]
fn the_retire_revert_puts_the_registry_back_and_follows_no_link() {
    use std::os::unix::fs::symlink;
    let applied = || {
        let (d, home) = mixed_registry_home();
        let p = plan(&home);
        let a = apply(&home, p["plan_digest"].as_str().unwrap());
        assert_eq!(a["ok"], json!(true), "{a}");
        assert!(!home.join(REGISTRY).exists(), "{a}");
        assert!(retired(&home).join(STAMP).join(REGISTRY_ENTRY).is_file());
        (d, home)
    };
    let not_put_back = |r: &Value| {
        r["ok"] == json!(true)
            && r["result"]["items"].as_array().unwrap().iter().any(|i| {
                i["name"]
                    .as_str()
                    .is_some_and(|n| n.ends_with("active-sessions.json"))
                    && i["outcome"] != "reverted"
            })
    };

    let (_d, home) = applied();
    let r = revert(&home, &[]);
    assert_eq!(r["ok"], json!(true), "{r}");
    assert_eq!(read(&home.join(REGISTRY)), "[]");

    let (_d, home) = applied();
    write(&home, REGISTRY, "newer");
    let r = revert(&home, &[]);
    assert_eq!(read(&home.join(REGISTRY)), "newer", "{r}");
    assert!(not_put_back(&r), "{r}");

    let (_d, home) = applied();
    let outside = tempfile::tempdir().unwrap();
    fs::rename(home.join(".moai/state"), home.join(".moai/state.away")).unwrap();
    symlink(outside.path(), home.join(".moai/state")).unwrap();
    let r = revert(&home, &[]);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0, "{r}");
    assert!(not_put_back(&r), "{r}");

    // A `state` folder that is a link to a folder outside HOME.
    let (_d, home) = mixed_registry_home();
    let outside = tempfile::tempdir().unwrap();
    write(outside.path(), "active-sessions.json", "[]");
    fs::remove_dir_all(home.join(".moai/state")).unwrap();
    symlink(outside.path(), home.join(".moai/state")).unwrap();
    let p = plan(&home);
    assert!(!lists_for_retire(&p, REGISTRY_ENTRY), "{p}");
    let a = apply(&home, p["plan_digest"].as_str().unwrap());
    assert_eq!(
        read(&outside.path().join("active-sessions.json")),
        "[]",
        "{a}"
    );
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1, "{a}");

    // A registry that is a link to a file outside HOME.
    let (_d, home) = mixed_registry_home();
    let outside = tempfile::tempdir().unwrap();
    write(outside.path(), "sessions.json", "[]");
    fs::remove_file(home.join(REGISTRY)).unwrap();
    symlink(outside.path().join("sessions.json"), home.join(REGISTRY)).unwrap();
    let p = plan(&home);
    assert!(!lists_for_retire(&p, REGISTRY_ENTRY), "{p}");
    let a = apply(&home, p["plan_digest"].as_str().unwrap());
    assert_eq!(read(&outside.path().join("sessions.json")), "[]", "{a}");
    assert!(
        fs::symlink_metadata(home.join(REGISTRY))
            .unwrap()
            .file_type()
            .is_symlink(),
        "{a}"
    );
}
