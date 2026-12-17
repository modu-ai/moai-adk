//! SPEC-20261121-model-step-reachable AC-3: the model step of `moai update` on a person's
//! terminal, run through a pseudo terminal on a copy of the built binary in a temporary HOME.
//!
//! The installer applies the user layer with a scripted `--confirm`, so the next `moai update`
//! on a person's terminal has nothing to apply. The model questions must still open there when no
//! model setting is saved, and stay closed once one is saved. macOS only, like the other
//! terminal tests (BSD `script` gives the pseudo terminal); the real HOME is never touched.

#![cfg(target_os = "macos")]

mod common;
use common::CleanEnv;

use serde_json::{json, Value};
use std::{
    fs,
    io::{Read as _, Write as _},
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    thread::{self, sleep},
    time::{Duration, Instant},
};
use tempfile::TempDir;

const EXE: &str = common::MOAI_BIN;
const TOOL_QUESTION: &str = "Which coding tools do you want to set up?";
const SAVE_QUESTION: &str = "Save these model settings? [y/N]";
/// The permission question the step asks once while `launcher.role_access` is unset and Claude
/// Code is installed (SPEC-20261211-first-run-choices REQ-5, REQ-8); Enter keeps auto mode.
const ACCESS_QUESTION: &str = "In which permission mode should `moai cc` start?";
/// The glm alias question the step asks after the permission question when the pick includes
/// glm (SPEC-20261217-glm-alias-model REQ-7); Enter keeps what is saved, nothing by default.
const ALIAS_QUESTION: &str = "glm model aliases (opus, sonnet, haiku, fable)";
/// The longest one terminal run may take; a debug binary hashes itself, so this is generous.
const RUN_LIMIT: Duration = Duration::from_secs(90);

struct Fx {
    _tmp: TempDir,
    home: PathBuf,
    exe: PathBuf,
}

fn participation_off(home: &Path) {
    let dir = moai_cli::home_root::path(home).join("config");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("participation.yaml"),
        b"{\"participation\":{\"enabled\":false,\"shown\":[]}}\n",
    )
    .unwrap();
}

/// A temporary HOME whose state folder holds `versions/a/bin/moai-cli` with its package beside
/// it (the release layout), after the installer's scripted `--confirm` has applied everything.
fn installed_like_the_installer() -> Fx {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let folder = moai_cli::home_root::path(&home).join("versions/a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    fs::create_dir_all(folder.join("agents")).unwrap();
    let exe = folder.join("bin/moai-cli");
    common::copy_executable(Path::new(EXE), &exe);
    fs::hard_link(&exe, folder.join("bin/moai")).unwrap();
    let skill = folder.join("skills/moai");
    fs::create_dir_all(skill.join("workflows")).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody\n",
    )
    .unwrap();
    fs::write(skill.join("workflows/update.md"), "# UPDATE\nv1\n").unwrap();
    let fx = Fx {
        _tmp: tmp,
        home,
        exe,
    };
    participation_off(&fx.home);
    let preview = envelope(&piped(&fx, &["update"]));
    let digest = preview["plan_digest"].as_str().unwrap().to_string();
    let applied = envelope(&piped(&fx, &["update", "--confirm", &digest]));
    assert_eq!(applied["mode"], json!("applied"), "{applied}");
    sleep(Duration::from_millis(1100)); // receipts carry second-resolution timestamps
    let again = envelope(&piped(&fx, &["update"]));
    assert_eq!(again["nothing_to_apply"], json!(true), "{again}");
    fx
}

fn base_command(fx: &Fx, program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", &fx.home)
        .env("LC_ALL", "C")
        .env("TERM", "xterm-256color")
        .env("NO_COLOR", "1")
        .current_dir(&fx.home);
    cmd
}

fn piped(fx: &Fx, args: &[&str]) -> std::process::Output {
    let mut child = base_command(fx, fx.exe.to_str().unwrap())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take();
    child.wait_with_output().unwrap()
}

fn envelope(out: &std::process::Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "envelope JSON on stdout: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// `moai-cli update` on a pseudo terminal (stdin, stdout and stderr all on it). The answers are
/// typed only after `wait_for` is on screen, as a person would; `None` types nothing and waits for
/// the run to end by itself. A run that never shows `wait_for` fails with its output. A run that
/// is still waiting after `RUN_LIMIT` (a question nobody answers) is killed and fails with what it
/// showed, so a regression is a failing test and never a stuck one.
fn on_a_terminal(fx: &Fx, wait_for: Option<&str>, answers: &str) -> String {
    let steps: Vec<(&str, &str)> = wait_for.map(|q| (q, answers)).into_iter().collect();
    on_a_terminal_in(fx, &fx.home, &steps)
}

/// [`on_a_terminal`] in the folder `cwd`, with several steps: each `(question, answers)` is
/// typed once its question shows on screen after the earlier step's question, so an answer that
/// follows a hidden prompt is typed only after that prompt is up.
fn on_a_terminal_in(fx: &Fx, cwd: &Path, steps: &[(&str, &str)]) -> String {
    on_a_terminal_watching(fx, cwd, steps, &[])
}

/// [`on_a_terminal_in`] that fails as soon as one of the texts in `never` shows on screen: a
/// step that asks what it must not ask fails at once, not at `RUN_LIMIT` with no answer.
fn on_a_terminal_watching(fx: &Fx, cwd: &Path, steps: &[(&str, &str)], never: &[&str]) -> String {
    let mut child = base_command(fx, "/usr/bin/script")
        .current_dir(cwd)
        .args(["-q", "/dev/null"])
        .arg(&fx.exe)
        .arg("update")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n @ 1..) = stdout.read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    // The write end stays open until the run has ended: closing it early is an end of input
    // (Ctrl-D) at the question, which cancels the step.
    let mut stdin = child.stdin.take().unwrap();
    let deadline = Instant::now() + RUN_LIMIT;
    let mut seen = Vec::new();
    let mut next = 0;
    let mut from = 0;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(chunk) => seen.extend_from_slice(&chunk),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "still waiting after {RUN_LIMIT:?}: {}",
                    String::from_utf8_lossy(&seen)
                );
            }
        }
        let screen = String::from_utf8_lossy(&seen);
        if let Some(text) = never.iter().find(|text| screen.contains(**text)) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{text:?} must not show on screen: {screen}");
        }
        if let Some((question, answers)) = steps.get(next) {
            let shown = String::from_utf8_lossy(&seen).into_owned();
            if let Some(at) = shown.get(from..).and_then(|tail| tail.find(question)) {
                stdin.write_all(answers.as_bytes()).unwrap();
                from += at + question.len();
                next += 1;
            }
        }
    }
    drop(stdin);
    child.wait().unwrap();
    if let Some((question, _)) = steps.get(next) {
        panic!(
            "no {question:?} on screen: {}",
            String::from_utf8_lossy(&seen)
        );
    }
    String::from_utf8_lossy(&seen).replace('\r', "")
}

fn saved_settings(fx: &Fx) -> Option<String> {
    fs::read_to_string(moai_cli::update_models::settings_path(&fx.home)).ok()
}

/// REQ-1: after the installer's `--confirm` there is nothing to apply and nothing is saved, and
/// the model questions still open on a terminal. A no at the save question writes nothing.
#[test]
fn nothing_to_apply_and_nothing_saved_opens_the_model_step() {
    let fx = installed_like_the_installer();
    assert_eq!(saved_settings(&fx), None, "the installer saves no models");
    // Claude only, Enter at its four model questions (leader and agent) and at the permission
    // question, a no.
    let text = on_a_terminal(&fx, Some(TOOL_QUESTION), "1\n\n\n\n\n\nn\n");
    assert!(text.contains(SAVE_QUESTION), "{text}");
    assert!(
        !text.contains("\"protocol_version\""),
        "no envelope on a terminal: {text}"
    );
    assert_eq!(saved_settings(&fx), None, "a no at the save writes nothing");
}

/// SPEC-20261215-config-models D-4: once a setting is saved, a run on a terminal asks whether to
/// keep it, and Enter writes nothing and asks no model question.
#[test]
fn a_saved_model_setting_opens_on_the_keep_question() {
    let fx = installed_like_the_installer();
    let text = on_a_terminal(&fx, Some(TOOL_QUESTION), "1\n\n\n\n\n\ny\n");
    assert!(text.contains(SAVE_QUESTION), "{text}");
    let before = saved_settings(&fx).expect("saved");
    let saved: Value = serde_json::from_str(&before).unwrap();
    for role in ["leader", "agent"] {
        assert!(
            saved["launcher"]["models"]["claude"][role]["model"].is_string(),
            "{saved}"
        );
    }
    let again = on_a_terminal(&fx, Some("or set them again?"), "\n");
    assert!(!again.contains(TOOL_QUESTION), "{again}");
    assert!(!again.contains("[y/N]"), "{again}");
    assert_eq!(saved_settings(&fx), Some(before), "Enter writes nothing");
}

/// REQ-4: a pipe and a scripted run never open the step, and the preview keeps exactly its keys.
#[test]
fn a_pipe_and_a_scripted_run_never_open_the_step() {
    let fx = installed_like_the_installer();
    let preview = envelope(&piped(&fx, &["update"]));
    assert_eq!(preview["mode"], json!("preview"), "{preview}");
    assert!(preview.get("models").is_none(), "{preview}");
    assert_eq!(saved_settings(&fx), None);
}

const KEY_QUESTION: &str = "while you type): ";
const FAKE_KEY: &str = "FAKE-tty-glm-key-for-the-pty-test";

/// A git work tree inside the temporary HOME: the glm key is kept per project.
fn git_project(fx: &Fx) -> PathBuf {
    let project = fx.home.join("project");
    fs::create_dir_all(&project).unwrap();
    common::git::git_ok(&project, &["init", "-q"]);
    common::git::git_ok(
        &project,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "init",
        ],
    );
    project
}

/// The files under `dir` whose bytes contain `needle`.
fn files_holding(dir: &Path, needle: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                let bytes = fs::read(entry.path()).unwrap();
                if bytes.windows(needle.len()).any(|w| w == needle.as_bytes()) {
                    found.push(entry.path());
                }
            }
        }
    }
    found
}

/// SPEC-20261121-glm-key-at-pick AC-1, AC-2: picking glm on a terminal inside a project asks
/// for the key with the input hidden, the step goes on to the save question with no further
/// line typed after the key, and the key is in the vault of the temporary HOME and in no other
/// file, no screen text and no saved setting. A step that waited for one more line after the
/// hidden read would show up here as the run that never ends (killed at `RUN_LIMIT`).
#[test]
fn a_glm_pick_on_a_terminal_reads_the_key_hidden_and_goes_on_by_itself() {
    let fx = installed_like_the_installer();
    let project = git_project(&fx);
    let text = on_a_terminal_in(
        &fx,
        &project,
        &[
            (TOOL_QUESTION, "2\n\n\n\n\n"),
            (KEY_QUESTION, &format!("{FAKE_KEY}\n")),
            (ACCESS_QUESTION, "\n"),
            (ALIAS_QUESTION, "\n"),
            (SAVE_QUESTION, "y\n"),
        ],
    );
    assert!(text.contains("GLM API key"), "{text}");
    assert!(!text.contains(FAKE_KEY), "the key is not echoed: {text}");
    let saved: Value = serde_json::from_str(&saved_settings(&fx).expect("saved")).unwrap();
    assert!(saved["launcher"]["models"]["glm"]["leader"]["model"].is_string());
    let scope = moai_cli::key_vault::project_scope_in(&project, Some(&fx.home))
        .unwrap()
        .expect("the project is a git work tree");
    assert_eq!(
        moai_cli::key_vault::read_entry(&fx.home, &scope, "glm")
            .unwrap()
            .as_deref(),
        Some(FAKE_KEY),
        "the vault of the temporary HOME holds the key"
    );
    assert_eq!(
        files_holding(&fx.home, FAKE_KEY),
        Vec::<PathBuf>::new(),
        "the plain key is in no file"
    );
}

const KEEP_QUESTION: &str = "type n to enter a new one.";
const SHARED_WORDS: &str = "shared by every project";
const OLD_FAKE_KEY: &str = "FAKE-tty-glm-key-that-was-there-before";

/// A folder inside the temporary HOME that is no git work tree. The premise is checked: a
/// temporary folder inside a repository would silently put the run inside a project.
fn plain_folder(fx: &Fx) -> PathBuf {
    let folder = fx.home.join("plain");
    fs::create_dir_all(&folder).unwrap();
    assert_eq!(
        moai_cli::key_vault::project_scope_in(&folder, Some(&fx.home)).unwrap(),
        None,
        "the folder is no git work tree"
    );
    folder
}

fn shared_key(fx: &Fx) -> Option<String> {
    moai_cli::key_vault::read_entry(&fx.home, &moai_cli::key_vault::Scope::Shared, "glm").unwrap()
}

fn store_shared_key(fx: &Fx, value: &str) {
    moai_cli::key_vault::set(&fx.home, &moai_cli::key_vault::Scope::Shared, "glm", value).unwrap();
}

fn assert_glm_pick_saved(fx: &Fx) {
    let saved: Value = serde_json::from_str(&saved_settings(fx).expect("saved")).unwrap();
    assert!(
        saved["launcher"]["models"]["glm"]["leader"]["model"].is_string(),
        "{saved}"
    );
}

/// SPEC-20261124-glm-key-scope AC-4 (REQ-4, REQ-5): outside a git work tree picking glm asks for
/// the key and says it is shared by every project; the typed key is read from the Shared folder of
/// the temporary HOME, is in no other file and on no screen, and the pick is saved.
#[test]
fn a_glm_pick_outside_a_project_asks_and_stores_a_shared_key() {
    let fx = installed_like_the_installer();
    let folder = plain_folder(&fx);
    let text = on_a_terminal_in(
        &fx,
        &folder,
        &[
            (TOOL_QUESTION, "2\n\n\n\n\n"),
            (KEY_QUESTION, &format!("{FAKE_KEY}\n")),
            (ACCESS_QUESTION, "\n"),
            (ALIAS_QUESTION, "\n"),
            (SAVE_QUESTION, "y\n"),
        ],
    );
    assert!(text.contains("GLM API key"), "{text}");
    assert!(text.contains(SHARED_WORDS), "{text}");
    assert!(!text.contains(FAKE_KEY), "the key is not echoed: {text}");
    assert_eq!(
        shared_key(&fx).as_deref(),
        Some(FAKE_KEY),
        "the Shared folder of the temporary HOME holds the key"
    );
    assert_eq!(
        files_holding(&fx.home, FAKE_KEY),
        Vec::<PathBuf>::new(),
        "the plain key is in no file"
    );
    assert_glm_pick_saved(&fx);
}

/// SPEC-20261124-glm-key-scope AC-5 (REQ-4, REQ-5): outside a git work tree a Shared glm key that
/// already exists is kept on Enter, and the question says it is shared by every project.
#[test]
fn a_glm_pick_outside_a_project_keeps_the_shared_key_on_enter() {
    let fx = installed_like_the_installer();
    let folder = plain_folder(&fx);
    store_shared_key(&fx, OLD_FAKE_KEY);
    let text = on_a_terminal_in(
        &fx,
        &folder,
        &[
            (TOOL_QUESTION, "2\n\n\n\n\n"),
            (KEEP_QUESTION, "\n"),
            (ACCESS_QUESTION, "\n"),
            (ALIAS_QUESTION, "\n"),
            (SAVE_QUESTION, "y\n"),
        ],
    );
    assert!(text.contains("already in the key vault"), "{text}");
    assert!(text.contains(SHARED_WORDS), "{text}");
    assert!(!text.contains(KEY_QUESTION), "no key prompt: {text}");
    assert!(!text.contains(OLD_FAKE_KEY), "the key is not shown: {text}");
    assert_eq!(shared_key(&fx).as_deref(), Some(OLD_FAKE_KEY));
    assert_glm_pick_saved(&fx);
}

/// SPEC-20261124-glm-key-scope AC-5 (REQ-4): outside a git work tree `n` replaces the Shared glm
/// key with the one typed at the hidden prompt.
#[test]
fn a_glm_pick_outside_a_project_replaces_the_shared_key_on_n() {
    let fx = installed_like_the_installer();
    let folder = plain_folder(&fx);
    store_shared_key(&fx, OLD_FAKE_KEY);
    let text = on_a_terminal_in(
        &fx,
        &folder,
        &[
            (TOOL_QUESTION, "2\n\n\n\n\n"),
            (KEEP_QUESTION, "n\n"),
            (KEY_QUESTION, &format!("{FAKE_KEY}\n")),
            (ACCESS_QUESTION, "\n"),
            (ALIAS_QUESTION, "\n"),
            (SAVE_QUESTION, "y\n"),
        ],
    );
    assert!(text.contains(SHARED_WORDS), "{text}");
    assert!(!text.contains(FAKE_KEY), "the key is not echoed: {text}");
    assert!(!text.contains(OLD_FAKE_KEY), "the key is not shown: {text}");
    assert_eq!(shared_key(&fx).as_deref(), Some(FAKE_KEY));
    assert_eq!(
        files_holding(&fx.home, FAKE_KEY),
        Vec::<PathBuf>::new(),
        "the plain key is in no file"
    );
    assert_glm_pick_saved(&fx);
}

const NAMED_FAKE_KEY: &str = "FAKE-tty-glm-key-stored-under-a-name";
const KEY_NAME: &str = "zq-team";
const USE_COMMAND: &str = "moai key-use glm";

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn mode_of(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
}

/// Every entry under the vault of the temporary HOME: its path, its mode and, for a file that
/// can be read, its bytes.
fn vault_listing(fx: &Fx) -> Vec<(PathBuf, u32, Option<Vec<u8>>)> {
    let mut found = Vec::new();
    let mut folders = vec![moai_cli::home_root::path(&fx.home).join("vault")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let mode = mode_of(&path);
            let bytes = fs::read(&path).ok();
            if path.is_dir() {
                folders.push(path.clone());
            }
            found.push((path, mode, bytes));
        }
    }
    found.sort();
    found
}

/// Writes the binding record of `project` by hand: one line in the project's vault folder,
/// file `0600`, folder `0700`. The vault exists already.
fn write_binding(fx: &Fx, project: &Path, text: &str) {
    let scope = moai_cli::key_vault::project_scope_in(project, Some(&fx.home))
        .unwrap()
        .expect("the project is a git work tree");
    let record = moai_cli::key_vault::entry_path(&fx.home, &scope, "glm").with_file_name("glm.use");
    let folder = record.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    set_mode(folder, 0o700);
    fs::write(&record, text).unwrap();
    set_mode(&record, 0o600);
}

/// SPEC-20261201-glm-key-modes AC-8 (REQ-14, REQ-15): while the project uses a named key the
/// step says which and how to change it, and asks for no key; a binding that cannot be used
/// gets the fixing command. No entry is written either way.
#[test]
fn a_named_key_in_use_is_told_and_not_asked() {
    let fx = installed_like_the_installer();
    let project = git_project(&fx);
    let scope = moai_cli::key_vault::project_scope_in(&project, Some(&fx.home))
        .unwrap()
        .expect("the project is a git work tree");
    moai_cli::key_vault::set(&fx.home, &scope, "glm", OLD_FAKE_KEY).unwrap();
    let named = moai_cli::key_vault::Scope::Project(format!("_name-{KEY_NAME}"));
    moai_cli::key_vault::set(&fx.home, &named, "glm", NAMED_FAKE_KEY).unwrap();
    write_binding(&fx, &project, &format!("{KEY_NAME}\n"));

    // The step goes on to the save question with no key question; a no there saves nothing,
    // so the next run opens the step again.
    let run = || {
        let before = vault_listing(&fx);
        let text = on_a_terminal_watching(
            &fx,
            &project,
            &[
                (TOOL_QUESTION, "2\n\n\n\n\n"),
                (ACCESS_QUESTION, "\n"),
                (ALIAS_QUESTION, "\n"),
                (SAVE_QUESTION, "n\n"),
            ],
            &[KEY_QUESTION, KEEP_QUESTION],
        );
        assert_eq!(vault_listing(&fx), before, "no entry is written: {text}");
        assert_eq!(saved_settings(&fx), None, "{text}");
        for key in [OLD_FAKE_KEY, NAMED_FAKE_KEY] {
            assert!(!text.contains(key), "a key is shown: {text}");
        }
        text
    };

    let text = run();
    assert!(
        text.lines()
            .any(|line| line.contains(KEY_NAME) && line.contains(USE_COMMAND)),
        "one line names the key and the command: {text}"
    );

    // A shared key exists too: falling back to it would offer to keep it.
    store_shared_key(&fx, OLD_FAKE_KEY);
    write_binding(&fx, &project, "zq-gone\n");
    let text = run();
    assert!(
        text.contains("moai key-set glm --name zq-gone") || text.contains(USE_COMMAND),
        "the fixing command: {text}"
    );

    write_binding(&fx, &project, "Zq Not A Name\n");
    let text = run();
    assert!(text.contains(USE_COMMAND), "the fixing command: {text}");
    assert!(
        !text.contains("Zq Not A Name"),
        "the record is not quoted: {text}"
    );
}

const UNREADABLE_WORDS: &str = "cannot be read";

/// How AC-9 makes the shared entry unreadable.
#[derive(Clone, Copy, Debug)]
enum Unreadable {
    NoPermission,
    Damaged,
}

/// Stores a shared key, makes its entry unreadable and returns the entry's path.
fn unreadable_shared_key(fx: &Fx, how: Unreadable) -> PathBuf {
    let scope = moai_cli::key_vault::Scope::Shared;
    let path = moai_cli::key_vault::entry_path(&fx.home, &scope, "glm");
    if path.exists() {
        fs::remove_file(&path).unwrap();
    }
    store_shared_key(fx, OLD_FAKE_KEY);
    match how {
        Unreadable::NoPermission => set_mode(&path, 0o000),
        Unreadable::Damaged => fs::write(&path, b"MOAIKV1\ndamaged").unwrap(),
    }
    assert!(
        moai_cli::key_vault::read_entry(&fx.home, &scope, "glm").is_err(),
        "the premise: {how:?} cannot be read"
    );
    path
}

/// The entry's mode and its bytes, read with the mode opened for a moment.
fn entry_state(path: &Path) -> (u32, Vec<u8>) {
    let mode = mode_of(path);
    set_mode(path, 0o600);
    let bytes = fs::read(path).unwrap();
    set_mode(path, mode);
    (mode, bytes)
}

/// SPEC-20261201-glm-key-modes AC-9 (REQ-16, REQ-17): outside a git work tree a shared entry
/// that exists and cannot be read is told, and replaced only after `n` or `new`. Any other
/// answer, or the end of input, leaves it as it is.
#[test]
fn an_unreadable_shared_key_is_replaced_only_after_a_yes() {
    use Unreadable::{Damaged, NoPermission};
    let fx = installed_like_the_installer();
    let folder = plain_folder(&fx);

    // Two ends of input: one for this question and one for the save question after it.
    for (how, answer) in [
        (NoPermission, "\n"),
        (NoPermission, "y\n"),
        (NoPermission, "\u{4}\u{4}"),
        (Damaged, "\n"),
        (Damaged, "keep\n"),
    ] {
        let path = unreadable_shared_key(&fx, how);
        let entry = entry_state(&path);
        let listing = vault_listing(&fx);
        let mut steps = vec![(TOOL_QUESTION, "2\n\n\n\n\n"), (KEEP_QUESTION, answer)];
        if !answer.starts_with('\u{4}') {
            steps.push((ACCESS_QUESTION, "\n"));
            steps.push((ALIAS_QUESTION, "\n"));
            steps.push((SAVE_QUESTION, "n\n"));
        }
        let text = on_a_terminal_watching(&fx, &folder, &steps, &[KEY_QUESTION]);
        let what = format!("{how:?}, answer {answer:?}: {text}");
        assert!(text.contains(UNREADABLE_WORDS), "{what}");
        assert!(!text.contains(OLD_FAKE_KEY), "{what}");
        assert_eq!(vault_listing(&fx), listing, "{what}");
        assert_eq!(entry_state(&path), entry, "{what}");
    }

    for (how, answer) in [(Damaged, "n\n"), (NoPermission, "new\n")] {
        unreadable_shared_key(&fx, how);
        let text = on_a_terminal_in(
            &fx,
            &folder,
            &[
                (TOOL_QUESTION, "2\n\n\n\n\n"),
                (KEEP_QUESTION, answer),
                (KEY_QUESTION, &format!("{FAKE_KEY}\n")),
                (ACCESS_QUESTION, "\n"),
                (ALIAS_QUESTION, "\n"),
                (SAVE_QUESTION, "n\n"),
            ],
        );
        let what = format!("{how:?}, answer {answer:?}: {text}");
        assert!(text.contains(UNREADABLE_WORDS), "{what}");
        assert!(!text.contains(FAKE_KEY), "{what}");
        assert!(!text.contains(OLD_FAKE_KEY), "{what}");
        assert_eq!(shared_key(&fx).as_deref(), Some(FAKE_KEY), "{what}");
        assert_eq!(
            files_holding(&fx.home, FAKE_KEY),
            Vec::<PathBuf>::new(),
            "the plain key is in no file"
        );
    }
}
