//! #2481 (user decisions 6810797000 and 6810818827, 2026-11-12): the first `cc|glm`
//! launch in a folder that is not a git repository initializes it without asking — `git init`,
//! then the MoAI project settings (`.moai/project.yaml` with its marker, #2696 C2b) and `CLAUDE.md` through the
//! existing `project-apply` and `generation-apply` code — and says so on one stderr line. Files
//! that already exist are never touched. HOME itself and the file-system root are never
//! initialized (guidance, exit 1). Without git on PATH the launcher prints the install guidance
//! for this OS (exit 1). `--dry-run` creates nothing and reports what it would initialize.
//! Every launch runs in a temporary folder with a temporary HOME and a stub `claude`
//! executable on PATH; no real host starts.
#![cfg(unix)]
mod common;
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant},
};

const INIT_LINE: &str = "moai: initialized";

struct Fixture {
    bin: tempfile::TempDir,
    home: tempfile::TempDir,
}

fn fixture() -> Fixture {
    let bin = tempfile::tempdir().unwrap();
    let path = bin.path().join("claude");
    fs::write(&path, STUB).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    Fixture {
        bin,
        home: tempfile::tempdir().unwrap(),
    }
}

/// A host stub that exits at once, or, when `MOAI_TEST_HOLD_UNTIL` is set, writes its pid to
/// `MOAI_TEST_READY` and stays alive until the `MOAI_TEST_HOLD_UNTIL` file exists (#2971: a
/// launcher keeps its named session live while its host runs). It also ends when the process that
/// started it has ended and after 300 seconds, so a test that dies or times out leaves no stub
/// behind that keeps a descriptor (the heavy slot lock) open for hours.
const STUB: &str = "#!/bin/sh
printf started > \"$MOAI_TEST_HOST_MARKER\"
if [ -n \"$MOAI_TEST_HOLD_UNTIL\" ]; then
  echo $$ > \"$MOAI_TEST_READY.tmp\" && mv \"$MOAI_TEST_READY.tmp\" \"$MOAI_TEST_READY\"
  end=$(( $(date +%s) + 300 ))
  while [ ! -e \"$MOAI_TEST_HOLD_UNTIL\" ]; do
    kill -0 \"$PPID\" 2>/dev/null || exit 0
    [ \"$(date +%s)\" -lt \"$end\" ] || exit 0
    sleep 0.05
  done
fi
exit 0
";

/// A launch whose stub host stays alive until released. The drop releases the stub and kills the
/// launcher, so no test path leaves a process behind.
struct Held {
    child: Option<Child>,
    release: PathBuf,
    ready: PathBuf,
}

impl Held {
    fn spawn(f: &Fixture, dir: &Path, path_var: &str, args: &[&str], tag: &str) -> Held {
        let release = f.home.path().join(format!("release-{tag}"));
        let ready = f.home.path().join(format!("ready-{tag}"));
        let child = command(f, dir, path_var, args)
            .env("MOAI_TEST_HOLD_UNTIL", &release)
            .env("MOAI_TEST_READY", &ready)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Held {
            child: Some(child),
            release,
            ready,
        }
    }

    fn wait_ready(&self) {
        let start = Instant::now();
        while !self.ready.exists() {
            // #2511: a hang guard, so the bound is generous on a loaded machine.
            assert!(
                start.elapsed() < Duration::from_secs(120),
                "the stub host never started"
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn finish(mut self) -> Output {
        fs::write(&self.release, "").unwrap();
        self.child.take().unwrap().wait_with_output().unwrap()
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let _ = fs::write(&self.release, "");
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn marker(f: &Fixture) -> PathBuf {
    f.home.path().join("host-started")
}

fn command(f: &Fixture, dir: &Path, path_var: &str, args: &[&str]) -> Command {
    let mut c = Command::new(crate::common::MOAI_BIN);
    c.args(args)
        .current_dir(dir)
        .env("PATH", path_var)
        .env("HOME", f.home.path())
        .env("USERPROFILE", f.home.path())
        .env("MOAI_TEST_HOST_MARKER", marker(f))
        .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
        .stdin(Stdio::null());
    c
}

fn with_git(f: &Fixture) -> String {
    format!("{}:/usr/bin:/bin", f.bin.path().display())
}

fn run_in(f: &Fixture, dir: &Path, args: &[&str]) -> Output {
    command(f, dir, &with_git(f), args).output().unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn json(out: &Output) -> Value {
    assert!(out.status.success(), "{}", text(out));
    serde_json::from_slice(&out.stdout).unwrap()
}

fn init_lines(out: &Output) -> usize {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| l.starts_with(INIT_LINE))
        .count()
}

fn git_init(dir: &Path) {
    let ok = common::git::command()
        .args(["init", "-q"])
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok);
}

/// A refused launch: exit 1, nothing on stdout, no host started, nothing created in `dir`.
fn refused_without_writes(f: &Fixture, out: &Output, dir: &Path, before: &[String]) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    assert!(out.stdout.is_empty(), "{}", text(out));
    assert!(!marker(f).exists(), "host must not start: {stderr}");
    assert_eq!(entries(dir), before, "nothing may be created: {stderr}");
    stderr
}

fn entries(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn profile(dir: &Path) -> Value {
    serde_json::from_slice(&fs::read(dir.join(".moai/project.yaml")).unwrap()).unwrap()
}

#[test]
fn the_first_launch_outside_git_initializes_the_folder_on_every_host() {
    for (host, profile_host) in [("cc", "claude"), ("glm", "claude")] {
        let f = fixture();
        let plain = tempfile::tempdir().unwrap();
        let dir = plain.path().join("My Project");
        fs::create_dir(&dir).unwrap();
        let out = run_in(&f, &dir, &[host, "--name", "lane-1"]);
        let v = json(&out);
        assert_eq!(v["name"], "lane-1", "{host}");
        assert_eq!(init_lines(&out), 1, "{host}: {}", text(&out));
        assert!(dir.join(".git").is_dir(), "{host}");
        assert!(
            dir.join(".git/.moai/sessions/lane-1.live").is_file(),
            "{host}"
        );
        let p = profile(&dir);
        assert_eq!(p["schema_version"], 2, "{host}");
        assert_eq!(p["project_id"], "my-project", "{host}");
        assert_eq!(p["hosts"], serde_json::json!([profile_host]), "{host}");
        let agents = fs::read_to_string(dir.join("CLAUDE.md")).unwrap();
        assert!(
            agents.contains("<!-- moai:managed:begin id=moai-workflow -->"),
            "{host}: {agents}"
        );
        assert_eq!(fs::read(marker(&f)).unwrap(), b"started", "{host}");

        // The second launch does not initialize again and keeps every file byte for byte.
        let yaml = fs::read(dir.join(".moai/project.yaml")).unwrap();
        let agents = fs::read(dir.join("CLAUDE.md")).unwrap();
        assert!(!dir.join("AGENTS.md").exists(), "{host}");
        let out = run_in(&f, &dir, &[host, "--name", "lane-1"]);
        // The first session has ended, so its name is free again.
        assert_eq!(json(&out)["name"], "lane-1", "{host}");
        assert_eq!(init_lines(&out), 0, "{host}: {}", text(&out));
        assert_eq!(fs::read(dir.join(".moai/project.yaml")).unwrap(), yaml);
        assert_eq!(fs::read(dir.join("CLAUDE.md")).unwrap(), agents);
    }
}

/// C-754 (G4): the first launch marks the placeholder purpose with a `source: default`
/// decision, so the project interview (`internal/interview`, `workflows/project.md`) can tell
/// the launcher's placeholder from an answer and asks the purpose question. The tip before the
/// fix marked tools, development methods and hosts but not the purpose, so the placeholder
/// sentence read as an answer and the first `/moai project` skipped its purpose question
/// (`project.md` asks the purpose only when the profile has none).
#[test]
fn the_first_launch_marks_the_purpose_for_the_interview() {
    for host in ["cc", "glm"] {
        let f = fixture();
        let plain = tempfile::tempdir().unwrap();
        let out = run_in(&f, plain.path(), &[host, "--name", "lane-9"]);
        json(&out);
        let p = profile(plain.path());
        let marker = p["decisions"]
            .as_array()
            .unwrap()
            .into_iter()
            .find(|d| d["topic"] == "purpose")
            .unwrap_or_else(|| panic!("no purpose decision on the first-launch profile: {p}"));
        assert_eq!(marker["id"], "auto-init-purpose", "{host}: {marker}");
        assert_eq!(marker["source"], "default", "{host}: {marker}");
        assert_eq!(
            marker["value"], "Created by moai on first launch; refine it in the project interview",
            "{host}: {marker}"
        );
        assert_eq!(marker["scope"], "project", "{host}: {marker}");
    }
}

#[test]
fn named_and_unnamed_launches_initialize_too() {
    for args in [&["cc", "--name", "lane-2"][..], &["cc"][..]] {
        let f = fixture();
        let plain = tempfile::tempdir().unwrap();
        let out = run_in(&f, plain.path(), args);
        json(&out);
        assert_eq!(init_lines(&out), 1, "{args:?}: {}", text(&out));
        assert!(plain.path().join(".git").is_dir(), "{args:?}");
        assert!(
            plain.path().join(".moai/project.yaml").is_file(),
            "{args:?}"
        );
    }
}

#[test]
fn a_repository_without_settings_gets_the_settings_only_and_keeps_its_agents_md() {
    let f = fixture();
    let p = tempfile::tempdir().unwrap();
    git_init(p.path());
    fs::write(p.path().join("AGENTS.md"), "mine\n").unwrap();
    let out = run_in(&f, p.path(), &["cc", "--name", "lane-1"]);
    assert_eq!(json(&out)["name"], "lane-1");
    assert_eq!(init_lines(&out), 1, "{}", text(&out));
    assert!(p.path().join(".moai/project.yaml").is_file());
    assert_eq!(fs::read(p.path().join("AGENTS.md")).unwrap(), b"mine\n");
    // The user's AGENTS.md needs a pick (move, import or leave) before moai writes a CLAUDE.md.
    assert!(!p.path().join("CLAUDE.md").exists());
}

/// A first launch leaves the instruction file a project already holds as it is and says so: a
/// user `CLAUDE.md` gets no managed block, and a project that only holds `AGENTS.md` gets no
/// `CLAUDE.md` (the pick of `moai update` writes one).
#[test]
fn a_first_launch_leaves_an_existing_instruction_file_byte_identical_and_says_so() {
    let cases = [
        ("CLAUDE.md", "# My rules\n\nAlways run the linter.\n", None),
        (
            "AGENTS.md",
            "# Team rules\n\nRun tests first.\n",
            Some("CLAUDE.md"),
        ),
    ];
    for (name, body, absent) in cases {
        let f = fixture();
        let p = tempfile::tempdir().unwrap();
        git_init(p.path());
        fs::write(p.path().join(name), body).unwrap();
        let out = run_in(&f, p.path(), &["cc", "--name", "lane-1"]);
        assert_eq!(json(&out)["name"], "lane-1", "{name}");
        assert_eq!(init_lines(&out), 1, "{name}: {}", text(&out));
        let said = format!("{name} present, unchanged");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(&said),
            "{name}: {}",
            text(&out)
        );
        assert_eq!(
            fs::read(p.path().join(name)).unwrap(),
            body.as_bytes(),
            "{name} changed"
        );
        if let Some(other) = absent {
            assert!(
                !p.path().join(other).exists(),
                "{name}: {other} was written"
            );
        }
        // The settings are the only thing the first launch wrote.
        assert!(p.path().join(".moai/project.yaml").is_file(), "{name}");
        assert!(!p.path().join(".moai/workflows").exists(), "{name}");
    }
}

#[test]
fn a_project_that_has_settings_is_left_exactly_as_it_was() {
    let f = fixture();
    let p = tempfile::tempdir().unwrap();
    git_init(p.path());
    fs::create_dir(p.path().join(".moai-cli")).unwrap();
    fs::write(p.path().join(".moai-cli/project.yaml"), "kept\n").unwrap();
    let out = run_in(&f, p.path(), &["cc", "--name", "lane-1"]);
    assert_eq!(json(&out)["name"], "lane-1");
    assert_eq!(init_lines(&out), 0, "{}", text(&out));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("moai-cli:"));
    assert_eq!(
        fs::read(p.path().join(".moai-cli/project.yaml")).unwrap(),
        b"kept\n"
    );
    assert!(!p.path().join("AGENTS.md").exists());
}

#[test]
fn home_itself_is_never_initialized_also_through_a_symlinked_home() {
    for args in [
        &["cc", "--name", "lane-1"][..],
        &["cc"][..],
        &["glm", "--name", "lane-2"][..],
    ] {
        let f = fixture();
        let home = f.home.path().to_path_buf();
        let before = entries(&home);
        let out = run_in(&f, &home, args);
        let err = refused_without_writes(&f, &out, &home, &before);
        assert!(err.contains("HOME"), "{args:?}: {err}");
    }
    // HOME given as a symlink to the folder the launch runs in.
    let f = fixture();
    let links = tempfile::tempdir().unwrap();
    let link = links.path().join("home-link");
    std::os::unix::fs::symlink(f.home.path(), &link).unwrap();
    let before = entries(f.home.path());
    let out = command(
        &f,
        f.home.path(),
        &with_git(&f),
        &["cc", "--name", "lane-1"],
    )
    .env("HOME", &link)
    .output()
    .unwrap();
    let err = refused_without_writes(&f, &out, f.home.path(), &before);
    assert!(err.contains("HOME"), "{err}");
}

/// #2501 (audit note 6812547778, item 2): the root guard through the real CLI. The launch runs
/// in the real `/` under `--dry-run`, which writes nothing even if the guard were gone (the
/// guard runs before the dry-run branch, so without it the launch would only report "would
/// initialize /"). The test also checks that `/` and the temporary HOME are unchanged.
#[test]
fn the_file_system_root_is_never_initialized_through_the_cli() {
    let root = Path::new("/");
    let not_a_repository = !common::git::command()
        .args(["-C", "/", "rev-parse", "--is-inside-work-tree"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(
        not_a_repository,
        "precondition: / must not be a git work tree"
    );
    for args in [
        &["cc", "--name", "lane-1", "--dry-run"][..],
        &["glm", "--name", "lane-2", "--dry-run"][..],
    ] {
        let f = fixture();
        let home_before = entries(f.home.path());
        let before = entries(root);
        let out = run_in(&f, root, args);
        let err = refused_without_writes(&f, &out, root, &before);
        assert!(err.contains("the file-system root"), "{args:?}: {err}");
        assert!(!err.contains("would initialize"), "{args:?}: {err}");
        assert_eq!(
            entries(f.home.path()),
            home_before,
            "{args:?}: HOME changed"
        );
    }
}

#[test]
fn without_git_on_path_the_launcher_prints_install_guidance_for_this_os() {
    for args in [
        &["cc", "--name", "lane-1"][..],
        &["cc"][..],
        &["glm", "--name", "lane-2"][..],
    ] {
        let f = fixture();
        let plain = tempfile::tempdir().unwrap();
        let only_stubs = f.bin.path().display().to_string();
        let out = command(&f, plain.path(), &only_stubs, args)
            .output()
            .unwrap();
        let err = refused_without_writes(&f, &out, plain.path(), &[]);
        let page = if cfg!(target_os = "macos") {
            "https://git-scm.com/install/mac"
        } else {
            "https://git-scm.com/install/linux"
        };
        assert!(err.contains("git is not installed"), "{args:?}: {err}");
        assert!(err.contains(page), "{args:?}: {err}");
    }
}

#[test]
fn dry_run_creates_nothing_and_reports_what_it_would_initialize() {
    let f = fixture();
    let plain = tempfile::tempdir().unwrap();
    let out = run_in(&f, plain.path(), &["cc", "--name", "lane-1", "--dry-run"]);
    let v = json(&out);
    assert_eq!(v["name"], "lane-1");
    let notes = v["notes"].to_string();
    for item in ["git init", ".moai/project.yaml", "CLAUDE.md"] {
        assert!(notes.contains(item), "{item}: {notes}");
    }
    assert_eq!(init_lines(&out), 0, "{}", text(&out));
    assert!(
        entries(plain.path()).is_empty(),
        "{:?}",
        entries(plain.path())
    );
    assert!(!marker(&f).exists());
    // A repository whose settings exist reports nothing to initialize.
    let p = tempfile::tempdir().unwrap();
    git_init(p.path());
    fs::create_dir(p.path().join(".moai-cli")).unwrap();
    fs::write(p.path().join(".moai-cli/project.yaml"), "kept\n").unwrap();
    let v = json(&run_in(
        &f,
        p.path(),
        &["cc", "--name", "lane-1", "--dry-run"],
    ));
    assert!(!v["notes"].to_string().contains("would initialize"), "{v}");
}

#[test]
fn concurrent_first_launches_initialize_once_and_keep_their_names() {
    let f = fixture();
    let plain = tempfile::tempdir().unwrap();
    // The stubs stay alive, so every name stays live and the four launches run side by side.
    let held: Vec<Held> = (0..4)
        .map(|i| {
            Held::spawn(
                &f,
                plain.path(),
                &with_git(&f),
                &["cc", "--name", &format!("lane-{i}")],
                &format!("c{i}"),
            )
        })
        .collect();
    for h in &held {
        h.wait_ready();
    }
    let mut names: Vec<String> = held
        .into_iter()
        .map(|h| json(&h.finish())["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, ["lane-0", "lane-1", "lane-2", "lane-3"]);
    assert!(plain.path().join(".moai/project.yaml").is_file());
    assert!(plain.path().join("CLAUDE.md").is_file());
}

/// Kills one process on drop, so a failed case leaves no stub host behind.
struct KillStub(i32);

impl Drop for KillStub {
    fn drop(&mut self) {
        // SAFETY: kill(2) on a pid this test started; ESRCH when it already ended.
        unsafe { libc::kill(self.0, libc::SIGKILL) };
    }
}

fn pid_alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    unsafe { libc::kill(pid, 0) == 0 }
}

/// SPEC-20261125-heavy-slot-release-on-exit AC-5: a stub host whose launcher died (a test that
/// panics or times out) ends by itself instead of looping for hours with the descriptors it
/// inherited; the release file is never written.
#[test]
fn stub_host_ends_when_its_launcher_is_killed() {
    let f = fixture();
    let plain = tempfile::tempdir().unwrap();
    let mut held = Held::spawn(
        &f,
        plain.path(),
        &with_git(&f),
        &["cc", "--name", "lane-9"],
        "killed",
    );
    held.wait_ready();
    let stub: i32 = fs::read_to_string(&held.ready)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let _guard = KillStub(stub);
    let launcher = held.child.as_ref().unwrap().id();
    // The stub is a child of the launcher, so killing the launcher leaves it behind.
    let parent = Command::new("ps")
        .args(["-o", "ppid=", "-p", &stub.to_string()])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&parent.stdout).trim(),
        launcher.to_string(),
        "the stub is not a child of the launcher"
    );
    // The launcher is reaped, so it is gone for the stub's liveness check (a zombie parent
    // would still answer `kill -0`), as a launcher that died in a real run is.
    held.child.as_mut().unwrap().kill().unwrap();
    held.child.as_mut().unwrap().wait().unwrap();
    let start = Instant::now();
    while pid_alive(stub) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the stub host outlived its launcher"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!held.release.exists(), "the release file was written");
}

#[test]
fn a_home_that_already_is_a_repository_starts_the_host_but_gets_no_settings() {
    // Design 6810918398 §2: a dotfiles-repository HOME is launched as before; no settings and
    // no CLAUDE.md are written into HOME, and a note says why.
    let f = fixture();
    git_init(f.home.path());
    let out = run_in(&f, f.home.path(), &["cc", "--name", "lane-1"]);
    assert_eq!(json(&out)["name"], "lane-1");
    assert_eq!(init_lines(&out), 0, "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("MoAI project settings are not created"),
        "{}",
        text(&out)
    );
    assert!(!f.home.path().join(".moai-cli/project.yaml").exists());
    assert!(!f.home.path().join(".moai").exists());
    assert!(!f.home.path().join("AGENTS.md").exists());
    assert!(!f.home.path().join("CLAUDE.md").exists());
}

#[test]
fn dry_run_in_a_repository_without_settings_writes_nothing() {
    let f = fixture();
    let p = tempfile::tempdir().unwrap();
    git_init(p.path());
    let before = entries(p.path());
    let git_before = entries(&p.path().join(".git"));
    let v = json(&run_in(
        &f,
        p.path(),
        &["cc", "--name", "lane-1", "--dry-run"],
    ));
    let notes = v["notes"].to_string();
    assert!(notes.contains("would initialize"), "{notes}");
    assert!(notes.contains(".moai/project.yaml"), "{notes}");
    assert_eq!(entries(p.path()), before);
    assert_eq!(entries(&p.path().join(".git")), git_before);
}

#[test]
fn a_folder_named_like_a_bare_repository_keeps_the_key_vault_name() {
    // `key_vault::project_scope` drops a trailing `.git` from the primary folder name; the
    // first-launch profile must give the same name, or the vault folder would move.
    let f = fixture();
    let plain = tempfile::tempdir().unwrap();
    let dir = plain.path().join("example.git");
    fs::create_dir(&dir).unwrap();
    json(&run_in(&f, &dir, &["cc", "--name", "lane-1"]));
    assert_eq!(profile(&dir)["project_id"], "example");
}

#[test]
fn a_launch_waits_for_a_first_launch_that_is_still_initializing() {
    let f = fixture();
    let plain = tempfile::tempdir().unwrap();
    let first = command(&f, plain.path(), &with_git(&f), &["cc", "--name", "lane-1"])
        .env(moai_cli::launcher_init::INIT_TEST_HOLD_VAR, "3000")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let yaml = plain.path().join(".moai/project.yaml");
    let start = std::time::Instant::now();
    while !yaml.exists() {
        assert!(
            start.elapsed().as_secs() < 120,
            "first launch never wrote settings"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // The settings exist but CLAUDE.md is still being generated: the second launch waits.
    let second = run_in(&f, plain.path(), &["cc", "--name", "lane-2"]);
    json(&second);
    assert!(
        plain.path().join("CLAUDE.md").is_file(),
        "second launch started before the first finished initializing"
    );
    let first = first.wait_with_output().unwrap();
    assert_eq!(json(&first)["name"], "lane-1");
}

/// #2504: a first launch that stops between the settings and CLAUDE.md leaves its marker in the
/// clone's common dir; the next launch finishes the CLAUDE.md step and removes the marker. A dry
/// run in between only reports what it would finish.
#[test]
fn an_interrupted_first_launch_is_finished_by_the_next_launch() {
    if !cfg!(debug_assertions) {
        // The failure seam is debug-only (SPEC-20261124-test-seams-release); a release build
        // never stops after the settings, which the test below pins.
        return;
    }
    let f = fixture();
    let plain = tempfile::tempdir().unwrap();
    let dir = plain.path();
    let marker_file = dir.join(".git/.moai/sessions/.init-pending");
    let out = command(&f, dir, &with_git(&f), &["cc", "--name", "lane-1"])
        .env(moai_cli::launcher_init::INIT_TEST_FAIL_VAR, "1")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(!marker(&f).exists(), "the host must not start");
    assert!(dir.join(".moai/project.yaml").is_file());
    assert!(!dir.join("CLAUDE.md").exists());
    assert!(
        marker_file.is_file(),
        "the interrupted launch leaves its marker"
    );

    let v = json(&run_in(&f, dir, &["cc", "--name", "lane-1", "--dry-run"]));
    assert!(
        v["notes"]
            .to_string()
            .contains("would finish the interrupted initialization"),
        "{v}"
    );
    assert!(!dir.join("CLAUDE.md").exists());

    let out = run_in(&f, dir, &["cc", "--name", "lane-1"]);
    assert_eq!(json(&out)["name"], "lane-1");
    assert_eq!(init_lines(&out), 1, "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("interrupted initialization finished"),
        "{}",
        text(&out)
    );
    let agents = fs::read(dir.join("CLAUDE.md")).unwrap();
    assert!(
        String::from_utf8_lossy(&agents).contains("<!-- moai:managed:begin id=moai-workflow -->")
    );
    assert!(!marker_file.exists(), "the marker is removed once finished");

    let out = run_in(&f, dir, &["cc", "--name", "lane-1"]);
    assert_eq!(json(&out)["name"], "lane-1");
    assert_eq!(init_lines(&out), 0, "{}", text(&out));
    assert_eq!(fs::read(dir.join("CLAUDE.md")).unwrap(), agents);
}

/// SPEC-20261124-test-seams-release REQ-1 and REQ-2: `MOAI_TEST_INIT_FAIL_AFTER_PROFILE` stops a
/// first launch after the settings in a debug build and is not read by a release build, which
/// finishes the launch as if the variable were unset. The test runs the binary of its own
/// profile, so `cargo test --release` shows the release side.
#[test]
fn the_init_fail_seam_is_honoured_only_by_a_debug_build() {
    let f = fixture();
    let plain = tempfile::tempdir().unwrap();
    let dir = plain.path();
    let out = command(&f, dir, &with_git(&f), &["cc", "--name", "lane-1"])
        .env(moai_cli::launcher_init::INIT_TEST_FAIL_VAR, "1")
        .output()
        .unwrap();
    if cfg!(debug_assertions) {
        assert_eq!(out.status.code(), Some(1), "{}", text(&out));
        assert!(!marker(&f).exists(), "the host must not start");
        assert!(!dir.join("CLAUDE.md").exists());
    } else {
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        assert_eq!(json(&out)["name"], "lane-1");
        assert!(marker(&f).exists(), "the host starts");
        assert!(dir.join("CLAUDE.md").is_file());
    }
}

/// #2504: only an interrupted first launch is finished. After a complete one the marker is gone,
/// so a CLAUDE.md the user deleted is not brought back (the agents engine's rule as well).
#[test]
fn a_claude_md_deleted_after_a_finished_first_launch_stays_deleted() {
    let f = fixture();
    let plain = tempfile::tempdir().unwrap();
    let dir = plain.path();
    json(&run_in(&f, dir, &["cc", "--name", "lane-1"]));
    assert!(!dir.join(".git/.moai/sessions/.init-pending").exists());
    fs::remove_file(dir.join("CLAUDE.md")).unwrap();
    let out = run_in(&f, dir, &["cc", "--name", "lane-1"]);
    assert_eq!(json(&out)["name"], "lane-1");
    assert_eq!(init_lines(&out), 0, "{}", text(&out));
    assert!(!dir.join("CLAUDE.md").exists());
}

/// #2489: two first launches race on `git init` (CI run 43146819966: "git init failed" while
/// the other launch was still creating the repository). A `git` shim ahead of the real git makes
/// the race certain: the first `init` takes 2 s, an `init` that starts meanwhile fails at once,
/// as git's own `.git/config` lock does. The second launch must wait for the first instead.
#[test]
fn a_launch_that_meets_a_running_git_init_waits_instead_of_failing() {
    let f = fixture();
    let real = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap()
    .trim()
    .to_string();
    assert!(real.starts_with('/'), "real git: {real}");
    let shims = tempfile::tempdir().unwrap();
    let shim = shims.path().join("git");
    let calls = shims.path().join("init-calls");
    fs::write(
        &shim,
        format!(
            "#!/bin/sh\nfor a; do last=$a; done\ncase \" $* \" in *\" init \"*)\n  echo init >> '{calls}'\n  if mkdir \"$last/.init-race\" 2>/dev/null; then sleep 2; else exit 1; fi;;\nesac\nexec '{real}' \"$@\"\n",
            calls = calls.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).unwrap();
    let path_var = format!("{}:{}", shims.path().display(), with_git(&f));
    let plain = tempfile::tempdir().unwrap();
    let first = Held::spawn(
        &f,
        plain.path(),
        &path_var,
        &["cc", "--name", "lane-1"],
        "first",
    );
    let start = std::time::Instant::now();
    while !plain.path().join(".init-race").exists() {
        assert!(
            start.elapsed().as_secs() < 120,
            "first git init never started"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let second = Held::spawn(
        &f,
        plain.path(),
        &path_var,
        &["cc", "--name", "lane-2"],
        "second",
    );
    // Both stubs stay alive, so both names are live.
    first.wait_ready();
    second.wait_ready();
    let second = second.finish();
    let first = first.finish();
    let mut names = vec![
        json(&first)["name"].as_str().unwrap().to_string(),
        json(&second)["name"].as_str().unwrap().to_string(),
    ];
    names.sort();
    assert_eq!(names, ["lane-1", "lane-2"]);
    // The launch that waited found the repository and ran no `git init` of its own.
    assert_eq!(fs::read_to_string(&calls).unwrap(), "init\n");
}

/// PR #2494 audit B1: the `git init` lock sits in the OS temporary folder under a predictable
/// name. A symlink planted there is never followed — its target is not created — and the launch
/// still succeeds without the lock.
#[test]
fn a_symlink_planted_at_the_git_init_lock_is_not_followed() {
    let f = fixture();
    let tmp = tempfile::tempdir().unwrap();
    let plain = tempfile::tempdir().unwrap();
    let canonical = plain.path().canonicalize().unwrap();
    let id = moai_cli::digest(canonical.as_os_str().as_encoded_bytes());
    let lock = tmp.path().join(format!(
        "moai-git-init-{}.lock",
        &id.strip_prefix("sha256:").unwrap()[..16]
    ));
    let target = tmp.path().join("planted-target");
    std::os::unix::fs::symlink(&target, &lock).unwrap();
    let out = command(&f, plain.path(), &with_git(&f), &["cc", "--name", "lane-1"])
        .env("TMPDIR", tmp.path())
        .output()
        .unwrap();
    assert_eq!(json(&out)["name"], "lane-1");
    assert!(plain.path().join(".git").is_dir());
    assert!(!target.exists(), "the symlink target must not be created");
    assert!(fs::symlink_metadata(&lock)
        .unwrap()
        .file_type()
        .is_symlink());
}

/// PR #2494 re-audit B1': `init_lock` must actually apply the owner rule. Without a second
/// account: the test itself holds the lock file (owned by this account) while HOME is `/usr`,
/// whose owner is root, so the lock is not "ours" and the launch must not wait on it — it falls
/// back to the unlocked init and finishes while the lock is still held.
#[test]
fn a_git_init_lock_not_owned_by_the_home_owner_is_never_waited_on() {
    let f = fixture();
    let tmp = tempfile::tempdir().unwrap();
    let plain = tempfile::tempdir().unwrap();
    let canonical = plain.path().canonicalize().unwrap();
    let id = moai_cli::digest(canonical.as_os_str().as_encoded_bytes());
    let lock = tmp.path().join(format!(
        "moai-git-init-{}.lock",
        &id.strip_prefix("sha256:").unwrap()[..16]
    ));
    let held = fs::File::create(&lock).unwrap();
    held.lock().unwrap();
    {
        use std::os::unix::fs::MetadataExt;
        assert_ne!(
            fs::metadata("/usr").unwrap().uid(),
            fs::metadata(&lock).unwrap().uid(),
            "the test needs a HOME owned by another account"
        );
    }
    let mut child = command(&f, plain.path(), &with_git(&f), &["cc", "--name", "lane-1"])
        .env("TMPDIR", tmp.path())
        .env("HOME", "/usr")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed().as_secs() > 90 {
            let _ = child.kill();
            panic!("the launch waited on a lock that is not the HOME owner's");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(json(&out)["name"], "lane-1");
    assert!(plain.path().join(".git").is_dir());
    drop(held);
}

/// The lock is named `moai-git-init-<16 hex>.lock`, and a lock file an earlier build left under
/// its old name is neither read, locked, changed nor deleted: the new launcher keeps its own
/// file next to it.
#[test]
fn the_git_init_lock_is_named_moai_and_an_earlier_one_is_left_alone() {
    use std::os::unix::fs::MetadataExt;
    let f = fixture();
    let tmp = tempfile::tempdir().unwrap();
    let plain = tempfile::tempdir().unwrap();
    let canonical = plain.path().canonicalize().unwrap();
    let id = moai_cli::digest(canonical.as_os_str().as_encoded_bytes());
    let hex = &id.strip_prefix("sha256:").unwrap()[..16];
    let earlier = tmp.path().join(format!("moai-cli-git-init-{hex}.lock"));
    let current = tmp.path().join(format!("moai-git-init-{hex}.lock"));
    fs::write(&earlier, b"left by an earlier build\n").unwrap();
    let before = fs::metadata(&earlier).unwrap();
    let out = command(&f, plain.path(), &with_git(&f), &["cc", "--name", "lane-1"])
        .env("TMPDIR", tmp.path())
        .output()
        .unwrap();
    assert_eq!(json(&out)["name"], "lane-1", "{}", text(&out));
    assert!(plain.path().join(".git").is_dir());
    assert!(
        fs::symlink_metadata(&current).is_ok_and(|m| m.file_type().is_file()),
        "no lock file named moai-git-init-<hex>.lock: {:?}",
        entries(tmp.path())
    );
    let after = fs::metadata(&earlier).expect("the earlier lock file was deleted");
    assert_eq!(fs::read(&earlier).unwrap(), b"left by an earlier build\n");
    assert_eq!(
        (before.len(), before.mtime(), before.mtime_nsec()),
        (after.len(), after.mtime(), after.mtime_nsec()),
        "the earlier lock file was written"
    );
}

/// SPEC-20261203-project-hooks-default AC-1 (REQ-1, REQ-2): the first launch in any of the four
/// forms writes the MoAI hook set and the statusLine into the project `.claude/settings.json`
/// without asking and names the file in one line; the second launch rewrites nothing.
#[test]
fn a_first_launch_writes_the_moai_hooks_and_statusline_without_asking() {
    for args in [
        vec!["cc", "--name", "lane-1"],
        vec!["cc", "-l"],
        vec!["cc", "-a"],
        vec!["glm", "--name", "lane-1"],
    ] {
        let f = fixture();
        let plain = tempfile::tempdir().unwrap();
        let out = run_in(&f, plain.path(), &args);
        json(&out);
        let settings_path = plain.path().join(".claude/settings.json");
        let settings: Value = serde_json::from_slice(&fs::read(&settings_path).unwrap())
            .unwrap_or_else(|e| panic!("{args:?}: {e}: {}", text(&out)));
        // The hook bundle: the four handler entries of the MoAI set, bare binary, timeout 10.
        let commands: Vec<String> = ["SessionStart", "PreToolUse", "PostToolUse"]
            .iter()
            .flat_map(|event| {
                settings["hooks"][*event].as_array().unwrap_or_else(|| {
                    panic!("{args:?}: hooks shape for {event}: {}", settings["hooks"])
                })
            })
            .flat_map(|group| group["hooks"].as_array().unwrap())
            .map(|h| h["command"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            commands,
            [
                "moai hook-dispatch --host claude --event session-check",
                "moai claim-verify . --hook",
                "moai hook-dispatch --host claude --event tool-preflight",
                "moai hook-receipt --host claude",
            ],
            "{args:?}: {settings}"
        );
        assert_eq!(
            settings["statusLine"],
            serde_json::json!({"type": "command", "command": "moai statusline"}),
            "{args:?}: {settings}"
        );
        assert!(
            text(&out).contains(".claude/settings.json"),
            "{args:?}: the notice names the file: {}",
            text(&out)
        );
        // The second launch rewrites nothing.
        let bytes = fs::read(&settings_path).unwrap();
        let out = run_in(&f, plain.path(), &args);
        json(&out);
        assert_eq!(init_lines(&out), 0, "{args:?}: {}", text(&out));
        assert_eq!(fs::read(&settings_path).unwrap(), bytes, "{args:?}");
    }
}

/// AC-1 (REQ-3, REQ-4, REQ-5): a statusLine or a hooks key the user set stays exactly as it is,
/// the notice names the untouched hooks, and the statusLine install stands on its own when the
/// user hooks own the file.
#[test]
fn a_first_launch_leaves_the_users_settings_keys_untouched_and_names_them() {
    // Both keys the user set: nothing of either changes, the notice says so.
    let f = fixture();
    let p = tempfile::tempdir().unwrap();
    git_init(p.path());
    let user = serde_json::json!({
        "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [
            {"type": "command", "command": "echo mine", "timeout": 5}]}]},
        "statusLine": {"type": "command", "command": "/bin/echo mine"}
    });
    fs::create_dir_all(p.path().join(".claude")).unwrap();
    fs::write(
        p.path().join(".claude/settings.json"),
        serde_json::to_vec(&user).unwrap(),
    )
    .unwrap();
    let out = run_in(&f, p.path(), &["cc", "--name", "lane-1"]);
    json(&out);
    let settings: Value =
        serde_json::from_slice(&fs::read(p.path().join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(
        settings["hooks"], user["hooks"],
        "the user hooks changed: {settings}"
    );
    assert_eq!(
        settings["statusLine"], user["statusLine"],
        "the user statusLine changed: {settings}"
    );
    assert!(
        text(&out).contains("hooks"),
        "the notice names the untouched hooks: {}",
        text(&out)
    );

    // Only a user statusLine: the hooks install stands on its own, the line stays theirs.
    let f = fixture();
    let p = tempfile::tempdir().unwrap();
    git_init(p.path());
    let user = serde_json::json!({"statusLine": {"type": "command", "command": "/bin/echo mine"}});
    fs::create_dir_all(p.path().join(".claude")).unwrap();
    fs::write(
        p.path().join(".claude/settings.json"),
        serde_json::to_vec(&user).unwrap(),
    )
    .unwrap();
    let out = run_in(&f, p.path(), &["cc", "--name", "lane-2"]);
    json(&out);
    let settings: Value =
        serde_json::from_slice(&fs::read(p.path().join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(
        settings["statusLine"], user["statusLine"],
        "the user statusLine changed: {settings}"
    );
    let commands: Vec<String> = ["SessionStart", "PreToolUse", "PostToolUse"]
        .iter()
        .flat_map(|event| settings["hooks"][*event].as_array().unwrap())
        .flat_map(|group| group["hooks"].as_array().unwrap())
        .map(|h| h["command"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        commands,
        [
            "moai hook-dispatch --host claude --event session-check",
            "moai claim-verify . --hook",
            "moai hook-dispatch --host claude --event tool-preflight",
            "moai hook-receipt --host claude",
        ],
        "{settings}"
    );
}

/// AC-3 (REQ-8, REQ-9, REQ-10): the generated .gitignore keeps .claude/settings.json tracked and
/// .claude/settings.local.json ignored, and this repository's own .gitignore follows the same
/// rule.
#[test]
fn the_generated_gitignore_tracks_settings_and_ignores_local() {
    let f = fixture();
    let p = tempfile::tempdir().unwrap();
    let out = run_in(&f, p.path(), &["cc", "--name", "lane-1"]);
    json(&out);
    fs::create_dir_all(p.path().join(".claude")).unwrap();
    fs::write(p.path().join(".claude/settings.local.json"), "{}").unwrap();
    let ignored =
        |rel: &str| crate::common::git::git_raw(p.path(), &["check-ignore", "-q", rel]).success;
    assert!(
        ignored(".claude/settings.local.json"),
        "settings.local.json must be ignored"
    );
    assert!(
        !ignored(".claude/settings.json"),
        "settings.json must be tracked, not ignored"
    );
    // This repository's own .gitignore follows the same rule (a text pin; the repo's own
    // rules write the root-anchored `/` form, the generated one the bare form).
    let repo =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(".gitignore")).unwrap();
    assert!(
        repo.lines().any(|l| matches!(
            l.trim(),
            "!.claude/settings.json" | "!/.claude/settings.json"
        )),
        "the repo .gitignore un-ignores .claude/settings.json: {repo}"
    );
}
