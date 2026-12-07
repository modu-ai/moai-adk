//! SPEC-20261207-v3-stop-and-update-aside (REQ-10 to REQ-13): the Go `moai` first on PATH in
//! `moai update`, at library level. The preview names the file, its link, the pids that run it
//! and the name it would be moved to; only the token of that preview applies it: SIGTERM once to
//! each process of the file, up to ten seconds of waiting, then the rename. Temporary folders
//! only; the real PATH, HOME and processes are never read or touched. The fake Go `moai` is a
//! copy of this test binary started with one test (a script would run as its interpreter, and a
//! copied system binary may not run on macOS).
#![cfg(unix)]

use moai_cli::update::go_aside;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tempfile::TempDir;

const NOW: &str = "2026-12-08T01:02:03Z";
const STAMP: &str = "20261208T010203Z";

/// The fake Go `moai` process: without the environment variable this is an empty test.
#[test]
fn fake_v3_sleeper() {
    let Ok(ready) = std::env::var("MOAI_FAKE_V3_READY") else {
        return;
    };
    if std::env::var_os("MOAI_FAKE_V3_IGNORE_TERM").is_some() {
        // SAFETY: setting a signal disposition has no memory effect.
        unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    }
    fs::write(ready, "up").expect("ready file");
    std::thread::sleep(Duration::from_secs(120));
}

/// A started fake process; dropping it ends it so a failed test leaves nothing running.
struct Running(Child);

impl Running {
    fn pid(&self) -> u32 {
        self.0.id()
    }

    fn ended_by(&mut self, secs: u64) -> Option<i32> {
        for _ in 0..secs * 10 {
            if let Some(status) = self.0.try_wait().expect("try_wait") {
                return Some(status.signal().unwrap_or(0));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        None
    }

    fn still_running(&mut self) -> bool {
        self.0.try_wait().expect("try_wait").is_none()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct World {
    _t: TempDir,
    root: PathBuf,
}

impl World {
    fn new() -> World {
        let t = TempDir::new().unwrap();
        let root = fs::canonicalize(t.path()).unwrap();
        World { _t: t, root }
    }

    /// `<root>/<folder>/moai`: a copy of this test binary, and the process started from it.
    fn go_running(&self, folder: &str, ignore_term: bool) -> (PathBuf, Running) {
        let dir = self.root.join(folder);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("moai");
        fs::copy(std::env::current_exe().unwrap(), &file).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        let ready = self.root.join(format!("{folder}-ready"));
        let mut cmd = Command::new(&file);
        cmd.args([
            "--exact",
            "fake_v3_sleeper",
            "--nocapture",
            "--test-threads=1",
        ]);
        cmd.env("MOAI_FAKE_V3_READY", &ready);
        if ignore_term {
            cmd.env("MOAI_FAKE_V3_IGNORE_TERM", "1");
        }
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
        let child = Running(cmd.spawn().expect("start the fake Go moai"));
        for _ in 0..100 {
            if ready.exists() {
                return (file, child);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("the fake Go moai never reported ready");
    }

    /// A script that answers `--version` as the given line.
    fn script(&self, folder: &str, line: &str) -> PathBuf {
        let dir = self.root.join(folder);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("moai");
        fs::write(&file, format!("#!/bin/sh\necho '{line}'\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    fn backup(file: &Path) -> PathBuf {
        file.with_file_name(format!("moai.v3-backup-{STAMP}"))
    }
}

fn pids_of(preview: &serde_json::Value) -> Vec<u64> {
    preview["pids"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default()
}

/// AC-9 (REQ-10): the preview names the file, the pids and the new name, and writes nothing.
#[test]
fn the_preview_names_the_go_moai_its_pids_and_the_new_name() {
    let w = World::new();
    let (file, mut v3) = w.go_running("go", false);
    let before = fs::read(&file).unwrap();
    let layer = go_aside::plan_at(&file);
    let preview = layer.to_json().expect("a preview");
    assert_eq!(preview["file"], file.display().to_string());
    assert_eq!(preview["saved_as"], "moai.v3-backup-<UTC>");
    assert!(pids_of(preview).contains(&(v3.pid() as u64)), "{preview}");
    let token = layer.token().expect("a token");
    let summary = preview["summary"].as_str().unwrap();
    assert!(summary.contains(&format!("pid {}", v3.pid())), "{summary}");
    assert!(
        summary.contains(&format!("--confirm-go-aside {token}")),
        "{summary}"
    );
    assert_eq!(preview["writes"], false);
    assert!(v3.still_running());
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(!World::backup(&file).exists());
}

/// AC-10 (REQ-11): the confirmed run ends the process with SIGTERM and moves the file aside.
#[test]
fn the_confirmed_run_stops_and_moves_the_go_moai() {
    let w = World::new();
    let (file, mut v3) = w.go_running("go", false);
    let before = fs::read(&file).unwrap();
    let token = go_aside::plan_at(&file).token().unwrap().to_string();
    let path_env = file.parent().unwrap().display().to_string();
    let r = go_aside::apply_at(&file, &path_env, &token, NOW).expect("applied");
    assert_eq!(r["state"], "applied", "{r}");
    assert_eq!(v3.ended_by(5), Some(15), "{r}");
    assert!(!file.exists());
    assert_eq!(fs::read(World::backup(&file)).unwrap(), before);
    assert_eq!(
        r["undo"],
        format!(
            "mv -- '{}' '{}'",
            World::backup(&file).display(),
            file.display()
        )
    );
    assert_eq!(r["signalled"], serde_json::json!([v3.pid()]));
}

/// AC-11 (REQ-12, REQ-13): a token that is not the preview's applies nothing, and a call with no
/// token applies nothing either.
#[test]
fn a_wrong_token_or_a_plain_yes_applies_nothing() {
    let w = World::new();
    let (file, mut v3) = w.go_running("go", false);
    let before = fs::read(&file).unwrap();
    let layer = go_aside::plan_at(&file);
    let path_env = file.parent().unwrap().display().to_string();
    let err = go_aside::apply_at(&file, &path_env, "go-aside:0000000000000000", NOW)
        .expect_err("a wrong token is refused");
    assert!(err.contains("token differs"), "{err}");
    assert_eq!(go_aside::check_token(&layer, None).unwrap(), None);
    assert!(go_aside::check_token(&layer, Some("go-aside:0000000000000000")).is_err());
    assert!(v3.still_running());
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(!World::backup(&file).exists());
    // The only place that applies the part is the confirming entry: a yes at the terminal
    // question of the plan never reaches it.
    let update = fs::read_to_string("src/update.rs").unwrap();
    assert_eq!(update.matches("go_aside::apply").count(), 1, "one caller");
}

/// REQ-4: only the process of that file gets the signal: another `moai` and an unrelated
/// process go on.
#[test]
fn only_the_process_of_that_file_is_signalled() {
    let w = World::new();
    let (other, mut other_v3) = w.go_running("other", false);
    let mut bystander = Running(
        Command::new("/bin/sleep")
            .arg("120")
            .spawn()
            .expect("sleep starts"),
    );
    let (file, mut v3) = w.go_running("go", false);
    let token = go_aside::plan_at(&file).token().unwrap().to_string();
    let path_env = file.parent().unwrap().display().to_string();
    go_aside::apply_at(&file, &path_env, &token, NOW).expect("applied");
    assert_eq!(v3.ended_by(5), Some(15));
    assert!(other_v3.still_running());
    assert!(bystander.still_running());
    assert!(other.exists());
}

/// REQ-3, REQ-6: a process that ignores SIGTERM stays, is named, is never killed, and the file
/// is still moved.
#[test]
fn a_process_that_ignores_term_is_left_and_named() {
    let w = World::new();
    let (file, mut v3) = w.go_running("go", true);
    let token = go_aside::plan_at(&file).token().unwrap().to_string();
    let path_env = file.parent().unwrap().display().to_string();
    let started = std::time::Instant::now();
    let r = go_aside::apply_at(&file, &path_env, &token, NOW).expect("applied");
    assert!(started.elapsed().as_secs() >= 10, "it did not wait");
    assert!(v3.still_running(), "{r}");
    assert_eq!(r["still_running"], serde_json::json!([v3.pid()]), "{r}");
    assert_eq!(r["state"], "applied");
    assert!(World::backup(&file).exists());
}

/// REQ-10: the Go generation is told by `--version`, not by the name; a Rust `moai` first on
/// PATH has no part.
#[test]
fn a_go_moai_is_told_by_its_version_line() {
    let w = World::new();
    let go = w.script("go", "moai 3.1.5 (go)");
    let rust = w.script("rust", &format!("moai {} (rust)", moai_cli::BUILD_VERSION));
    let env_go = go.parent().unwrap().display().to_string();
    let env_rust = rust.parent().unwrap().display().to_string();
    let project = w.root.join("project");
    fs::create_dir_all(&project).unwrap();
    let layer = go_aside::plan_for(&env_go, &project);
    assert!(layer.to_json().is_some(), "a Go moai has a part");
    assert!(go_aside::plan_for(&env_rust, &project).to_json().is_none());
    // A link is named as a link and the file it leads to is shown.
    let real = w.script("real", "moai 3.1.5 (go)");
    let linked = w.root.join("linked");
    fs::create_dir_all(&linked).unwrap();
    symlink(&real, linked.join("moai")).unwrap();
    let preview = go_aside::plan_for(&linked.display().to_string(), &project);
    let p = preview.to_json().expect("a part for the link");
    assert_eq!(p["link"], true);
    assert_eq!(p["real_file"], real.display().to_string());
}

/// AC-12 (REQ-6): no kill signal is sent anywhere: the new module and the installers carry no
/// SIGKILL call, `kill -9`, `-KILL` or forced stop.
#[test]
fn no_kill_signal_is_sent_anywhere() {
    for file in [
        "src/update/go_aside.rs",
        "install/install.sh",
        "install/install.ps1",
    ] {
        let text = fs::read_to_string(file).unwrap();
        for bad in [
            "libc::SIGKILL",
            "kill -9",
            "kill -KILL",
            "kill -s KILL",
            "kill -s 9",
            "Stop-Process -Force",
            "-Force -Id",
        ] {
            assert!(!text.contains(bad), "{file} contains {bad}");
        }
    }
    let rs = fs::read_to_string("src/update/go_aside.rs").unwrap();
    assert_eq!(rs.matches("libc::kill(").count(), 1, "one signal call");
    assert!(rs.contains("libc::SIGTERM"));
    let sh = fs::read_to_string("install/install.sh").unwrap();
    assert!(sh.contains("kill -TERM"));
}
