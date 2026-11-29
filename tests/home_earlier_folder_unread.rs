//! SPEC-20261123-home-state-retire revision 7, submission piece 1 (REQ-18, REQ-24, REQ-25;
//! AC-13, AC-18): no command opens, lists or follows a path under the earlier HOME state folder,
//! and the three mover commands are gone.
//!
//! Every case uses a temporary HOME whose schema marker is made first, so the resolver answers
//! this generation's folder; the bait is then planted in the earlier folder and a read is
//! judged by the bait showing up in an answer. The earlier folder's name is built from
//! `moai_cli::HOME_STATE_DIR`, never spelled here. The real HOME is never read or written.
#![cfg(unix)]

mod common;

use common::home::TempHome;
use serde_json::{json, Value};
use std::fs;
use std::io::Read as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Not a realistic secret shape: a fixed fake value that no provider issues.
const BAIT_KEY: &str = "glm-test-key-0001";

/// The earlier HOME state folder under `home`.
fn earlier(home: &Path) -> PathBuf {
    home.join(moai_cli::HOME_STATE_DIR)
}

/// A HOME whose resolver answers this generation's folder (schema marker made) and whose earlier
/// folder exists.
fn home_with_earlier_folder() -> (TempHome, PathBuf) {
    let h = TempHome::new();
    h.make_rust_generation();
    let folder = earlier(h.path());
    fs::create_dir_all(&folder).unwrap();
    (h, folder)
}

fn plant(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}

fn plant_keys(folder: &Path) {
    plant(
        &folder.join(".env.glm"),
        &format!("GLM_API_KEY={BAIT_KEY}\n"),
    );
    plant(
        &folder.join(".env.openai"),
        "OPENAI_API_KEY=openai-test-key-0002\n",
    );
}

fn run_in(home: &TempHome, cwd: &Path, args: &[&str]) -> Output {
    home.command(args)
        .current_dir(cwd)
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CEILING_DIRECTORIES", home.path())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// `key-import-plan glm --shared` from a working folder that is not a git work tree.
fn key_import_plan(home: &TempHome) -> Value {
    let work = home.path().join("work");
    fs::create_dir_all(&work).unwrap();
    let out = run_in(home, &work, &["key-import-plan", "glm", "--shared"]);
    envelope_of(&out)
}

fn envelope_of(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// The `path` of every source `key-import-plan` listed.
fn listed_sources(envelope: &Value) -> Vec<String> {
    envelope["result"]["sources"]
        .as_array()
        .unwrap_or_else(|| panic!("no sources in {envelope}"))
        .iter()
        .map(|s| s["path"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// A git project outside HOME for the launcher, which reads its key and takes its session lock
/// there. Made under cargo's test scratch folder and removed when dropped.
fn git_project() -> tempfile::TempDir {
    let p = tempfile::Builder::new()
        .prefix("home-earlier-folder-unread-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    common::git::git_ok(p.path(), &["init", "-q"]);
    p
}

/// `glm --dry-run` with the project as the working folder: stdout and stderr together.
fn glm_dry_run(home: &TempHome, project: &Path) -> (Option<i32>, String) {
    let out = run_in(home, project, &["glm", "--dry-run"]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code(), text)
}

/// Runs `cmd` and fails the test if it is still running after `limit`: a read of a FIFO with no
/// writer blocks for ever, so a command that opens one never finishes.
fn finish_within(cmd: &mut Command, limit: Duration, what: &str) -> Output {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if started.elapsed() > limit {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{what} hung: it opened a FIFO under the earlier folder");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut stdout)
        .unwrap();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_end(&mut stderr)
        .unwrap();
    Output {
        status: child.wait().unwrap(),
        stdout,
        stderr,
    }
}

// ---- 1. the keys layer of `moai update` -------------------------------------------------------

#[test]
fn never_reads_the_earlier_folder_update_keys_plan() {
    let (h, folder) = home_with_earlier_folder();
    plant_keys(&folder);
    let layer = moai_cli::update_keys::plan(h.path()).unwrap();
    let under: Vec<String> = layer
        .rows
        .iter()
        .filter(|r| r.source.starts_with(&folder))
        .map(|r| format!("{} {}", r.source.display(), r.action))
        .collect();
    assert!(
        under.is_empty(),
        "rows carry paths under the earlier folder: {under:?}"
    );
    assert!(
        layer.rows.iter().all(|r| r.action != "import"),
        "an import row: {:?}",
        layer.rows
    );
    assert!(!layer.writes(), "the layer would import a key");
    assert!(
        !layer.to_json().to_string().contains(BAIT_KEY),
        "the key value is shown"
    );
}

// ---- 2. the legacy glm key file ---------------------------------------------------------------

#[test]
fn never_reads_the_earlier_folder_glm_key_file() {
    let (h, folder) = home_with_earlier_folder();
    plant_keys(&folder);

    let plan = key_import_plan(&h);
    assert_eq!(plan["ok"], json!(true), "{plan}");
    let sources = listed_sources(&plan);
    let earlier_text = folder.to_string_lossy().into_owned();
    assert!(
        sources.iter().all(|s| !s.starts_with(&earlier_text)),
        "key-import-plan lists a source under the earlier folder: {sources:?}"
    );
    assert_ne!(plan["result"]["action"], json!("import"), "{plan}");
    assert!(
        !plan.to_string().contains(BAIT_KEY),
        "the key value is shown: {plan}"
    );

    let project = git_project();
    let (code, text) = glm_dry_run(&h, project.path());
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("blocked: key_absent"),
        "the launcher answered something else than key_absent: {text}"
    );
    assert!(
        !text.contains("legacy_key_only") && !text.contains(".env.glm"),
        "the launcher names the earlier key file: {text}"
    );
    assert!(!text.contains(BAIT_KEY), "the key value is shown: {text}");
}

#[test]
fn never_reads_the_earlier_folder_glm_key_file_fifo() {
    let (h, folder) = home_with_earlier_folder();
    let made = Command::new("mkfifo")
        .arg(folder.join(".env.glm"))
        .status()
        .unwrap();
    assert!(made.success(), "mkfifo failed");
    let limit = Duration::from_secs(60);

    let work = h.path().join("work");
    fs::create_dir_all(&work).unwrap();
    let mut plan_cmd = h.command(&["key-import-plan", "glm", "--shared"]);
    plan_cmd
        .current_dir(&work)
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CEILING_DIRECTORIES", h.path());
    let plan = envelope_of(&finish_within(&mut plan_cmd, limit, "key-import-plan"));
    assert_eq!(plan["ok"], json!(true), "{plan}");
    let earlier_text = folder.to_string_lossy().into_owned();
    assert!(
        listed_sources(&plan)
            .iter()
            .all(|s| !s.starts_with(&earlier_text)),
        "{plan}"
    );

    let project = git_project();
    let mut glm_cmd = h.command(&["glm", "--dry-run"]);
    glm_cmd
        .current_dir(project.path())
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    let out = finish_within(&mut glm_cmd, limit, "glm --dry-run");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("blocked: key_absent"), "{text}");
}

// ---- 3. the worktree move plan ----------------------------------------------------------------

fn git(dir: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    all.extend_from_slice(args);
    common::git::git(dir, &all)
}

#[test]
fn never_reads_the_earlier_folder_worktree_move_plan() {
    let dir = tempfile::TempDir::new().unwrap();
    let base = fs::canonicalize(dir.path()).unwrap();
    let repo = base.join("proj");
    let home = base.join("home");
    let root = home.join("common-root");
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(home.join(moai_cli::state_root::MOAI_DIR)).unwrap();
    fs::write(
        home.join(moai_cli::state_root::MOAI_DIR).join("moai.json"),
        moai_cli::state_root::marker_bytes("test", &[]),
    )
    .unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(repo.join("a.txt"), "a\n").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "init"]);

    // `<home>/<earlier folder>/worktrees/<key>/<name>`: the shape the earlier common root had.
    let wt = earlier(&home).join("worktrees").join("proj-key").join("w1");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "issue/1-w1",
            wt.to_str().unwrap(),
        ],
    );
    assert!(wt.is_dir(), "the worktree was not made");

    let out = Command::new(common::MOAI_BIN)
        .args([
            "worktree-move-plan",
            repo.to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
        ])
        .current_dir(&repo)
        .env("HOME", &home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    let v = envelope_of(&out);
    assert_eq!(v["ok"], json!(true), "{v}");
    let canonical = fs::canonicalize(&wt).unwrap().display().to_string();
    let item = v["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|it| it["path"] == json!(canonical))
        .unwrap_or_else(|| panic!("no item for {canonical} in {v}"));
    assert_ne!(
        item["location"],
        json!("old_root"),
        "the plan treats the earlier folder as a known root: {item}"
    );
}

// ---- 4. the install journal aliases (REQ-25) --------------------------------------------------

#[test]
fn never_reads_the_earlier_folder_install_aliases() {
    use moai_cli::move_journal::{self, Journal, JournalState};
    let (h, folder) = home_with_earlier_folder();
    let old_id = "a".repeat(64);
    let new_id = "b".repeat(64);
    let journal = Journal {
        schema_version: move_journal::SCHEMA_VERSION,
        kind: moai_cli::home_install::KIND.to_string(),
        stamp: "20261114T100000Z".to_string(),
        state: JournalState::Committed,
        id_aliases: [(old_id.clone(), new_id.clone())].into_iter().collect(),
        items: Vec::new(),
    };
    let dir = folder.join("home-install");
    fs::create_dir_all(&dir).unwrap();
    let path = move_journal::journal_path(&dir, "20261114T100000Z");
    fs::write(&path, serde_json::to_vec_pretty(&journal).unwrap()).unwrap();
    // The bait is a journal the reader would accept: it is valid and committed.
    let read = move_journal::read_journal(&path).unwrap();
    assert_eq!(read.state, JournalState::Committed);
    assert_eq!(read.id_aliases.get(&old_id), Some(&new_id));

    let aliases = moai_cli::home_install::committed_aliases(h.path());
    assert!(
        aliases.is_empty(),
        "an alias came from the earlier folder: {aliases:?}"
    );
    assert!(
        moai_cli::home_install::earlier_ids_of(h.path(), &new_id).is_empty(),
        "an earlier id came from the earlier folder"
    );
}

// ---- 5. the dangerous path through the real binary (REQ-18) -----------------------------------

/// Every entry under `root` as (relative path, kind, size), sorted. Nothing is opened: reading a
/// FIFO with no writer would block this test itself.
fn listing(root: &Path) -> Vec<(PathBuf, &'static str, u64)> {
    use std::os::unix::fs::FileTypeExt as _;
    let mut out = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = fs::symlink_metadata(&path).unwrap();
            let kind = meta.file_type();
            let kind = if kind.is_dir() {
                dirs.push(path.clone());
                "dir"
            } else if kind.is_fifo() {
                "fifo"
            } else if kind.is_file() {
                "file"
            } else {
                "other"
            };
            out.push((
                path.strip_prefix(root).unwrap().to_path_buf(),
                kind,
                meta.len(),
            ));
        }
    }
    out.sort();
    out
}

#[test]
fn dangerous_path_real_binary_never_opens_the_earlier_folder() {
    let (h, folder) = home_with_earlier_folder();
    // A FIFO with no writer where a removed or an old read would open a file.
    for rel in [
        ".env.glm",
        ".env.openai",
        "home-install/20260101T000000Z.json",
        "vault/shared/glm",
        "vault/_shared/glm.key",
        "vault/.master.key",
        "backups/x",
    ] {
        let path = folder.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let made = Command::new("mkfifo").arg(&path).status().unwrap();
        assert!(made.success(), "mkfifo {rel} failed");
    }
    plant(
        &folder.join(".env.mistral"),
        &format!("MISTRAL_API_KEY={BAIT_KEY}\n"),
    );
    let planted = listing(&folder);

    let project = h.project("demo");
    git(&project, &["init", "-q", "-b", "main"]);
    git(&project, &["add", "."]);
    git(&project, &["commit", "-q", "-m", "init"]);
    let launch = git_project();
    let root = h.path().join("common-root");
    let project_arg = project.to_str().unwrap();
    let root_arg = root.to_str().unwrap();

    let runs: [(&Path, &[&str]); 7] = [
        (&project, &["install-inspect"]),
        (&project, &["key-status", "glm"]),
        (&project, &["key-import-plan", "glm", "--shared"]),
        (launch.path(), &["glm", "--dry-run"]),
        (
            &project,
            &["worktree-move-plan", project_arg, "--root", root_arg],
        ),
        (&project, &["ledger-register-plan", project_arg]),
        (&project, &["help", "--all"]),
    ];
    let needle = format!("{}{}", moai_cli::HOME_STATE_DIR, std::path::MAIN_SEPARATOR);
    for (cwd, args) in runs {
        let mut cmd = h.command(args);
        cmd.current_dir(cwd)
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CEILING_DIRECTORIES", h.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        let what = args.join(" ");
        let out = finish_within(&mut cmd, Duration::from_secs(60), &what);
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        // A usage error would end the command before it reads anything.
        assert_ne!(out.status.code(), Some(2), "{what}: {text}");
        assert!(
            !text.contains(BAIT_KEY),
            "{what} shows the key value: {text}"
        );
        assert!(
            !text.contains(&needle),
            "{what} names a path under the earlier folder: {text}"
        );
    }

    assert_eq!(
        listing(&folder),
        planted,
        "a command created, removed or rewrote an entry of the earlier folder"
    );
}

// ---- 6. the mover commands are gone (AC-18) ---------------------------------------------------

#[test]
fn the_mover_commands_are_gone() {
    const GONE: [&str; 3] = [
        "home-install-plan",
        "home-install-apply",
        "home-install-revert",
    ];
    let h = TempHome::new();
    for g in moai_cli::help::GROUPS {
        for (word, _) in g.commands {
            assert!(!GONE.contains(word), "{word} is still in the help groups");
        }
    }
    for args in [&["--help"][..], &["help", "--all"][..]] {
        let out = h.command(args).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        for line in text.lines() {
            for word in GONE {
                assert!(!line.contains(word), "{args:?} names {word}: {line}");
            }
        }
    }
    for word in GONE {
        let out = h.command(&[word]).output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(2), "{word}: {stderr}");
        assert!(
            stderr.contains("unrecognized subcommand"),
            "{word}: {stderr}"
        );
        let v = envelope_of(&out);
        assert_eq!(v["operation"], json!("cli"), "{word}: {v}");
        assert_eq!(
            v["error"]["message"],
            json!("unknown command; see --help"),
            "{word}: {v}"
        );
    }
    // The neighbour that calls `registration_blocked` still answers in an empty HOME.
    let project = h.project("demo");
    let out = h
        .command(&["ledger-register-plan", project.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope_of(&out);
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["result"]["action"], json!("register"), "{v}");
}
