//! The session-check sentence for a project whose apply record is older than the running build
//! (SPEC-20261201-harness-behind-notice). The record is `generator_version` of the generation
//! manifest, which the apply writes. Every case runs the real binary in a temporary git
//! repository with a temporary HOME.
#![cfg(unix)]

mod common;

use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

const BIN: &str = crate::common::MOAI_BIN;
const BUILD: &str = moai_cli::BUILD_VERSION;
const SENTENCE: &str = "This project's MoAI files were applied by an older moai than the one \
                        installed now; tell the user to run `/moai update`.";
/// The value an apply of an earlier build recorded: the package version.
const EARLIER_SCHEME: &str = "2026.11.0-rc.1";
const OLDER_BUILD: &str = "1.2601.0";
const NEWER_BUILD: &str = "9999.2653.1";

/// The binary with the temporary HOME, `input` on its stdin.
fn run(args: &[&str], cwd: &Path, input: &str) -> Output {
    let mut child = Command::new(BIN)
        .args(args)
        .current_dir(cwd)
        .env("HOME", cwd.join("home"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pipe = child.stdin.take().unwrap();
    common::write_stdin(pipe, input.as_bytes());
    child.wait_with_output().unwrap()
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn git(cwd: &Path, args: &[&str]) {
    let out = common::git::command()
        .args(args)
        .current_dir(cwd)
        .env("HOME", cwd.join("home"))
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", said(&out));
}

/// A git repository with a profile that `generation-apply` accepts and no harness yet.
fn project() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::TempDir::new().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir_all(root.join("home")).unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["config", "user.name", "fixture"]);
    git(&root, &["config", "user.email", "fixture@example.invalid"]);
    git(&root, &["config", "commit.gpgsign", "false"]);
    fs::write(root.join(".gitignore"), "home/\n").unwrap();
    git(&root, &["add", ".gitignore"]);
    git(&root, &["commit", "-q", "-m", "init"]);
    fs::create_dir_all(root.join("skills/moai/workflows")).unwrap();
    fs::create_dir_all(root.join(moai_cli::PROJECT_STATE_DIR)).unwrap();
    let profile = json!({"schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "interview_revision": "rc1-fixture-1"});
    fs::write(
        moai_cli::state_root::path(&root, "project.yaml"),
        serde_json::to_vec_pretty(&profile).unwrap(),
    )
    .unwrap();
    (dir, root)
}

/// The generation manifest, relative to the project, as a plan names it.
fn manifest_rel(root: &Path) -> String {
    moai_cli::state_root::rel(root, "manifests/generation.json")
}

fn plan(root: &Path, language: &str) -> Value {
    let request = json!({"protocol_version": 1, "language": language,
        "workflow_reference": "skills/moai/workflows/", "local_file": "tracked",
        "workflow_id": "review-flow", "native_roles": [], "skill_projections": []});
    let out = run(
        &["generation-plan", root.to_str().unwrap()],
        root,
        &request.to_string(),
    );
    assert!(out.status.success(), "{}", said(&out));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v["result"].clone()
}

fn apply(root: &Path, plan: &Value) {
    let out = run(
        &[
            "generation-apply",
            root.to_str().unwrap(),
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        root,
        &plan.to_string(),
    );
    assert!(out.status.success(), "{}", said(&out));
}

/// A project with an applied harness.
fn applied_project() -> (tempfile::TempDir, PathBuf) {
    let (dir, root) = project();
    apply(&root, &plan(&root, "en"));
    (dir, root)
}

fn manifest_action(root: &Path, plan: &Value) -> String {
    let manifest = json!(manifest_rel(root));
    plan["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == manifest)
        .unwrap_or_else(|| panic!("no manifest row: {plan}"))["action"]
        .as_str()
        .unwrap()
        .to_string()
}

fn recorded(root: &Path) -> String {
    let path = root.join(manifest_rel(root));
    let m: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    m["generator_version"].as_str().unwrap().to_string()
}

/// Replaces the recorded value and keeps every other byte of the manifest.
fn record(root: &Path, value: &str) {
    let path = root.join(manifest_rel(root));
    let text = fs::read_to_string(&path).unwrap();
    let line = |v: &str| format!("\"generator_version\": \"{v}\"");
    let from = line(&recorded(root));
    assert_eq!(text.matches(&from).count(), 1, "{text}");
    fs::write(&path, text.replace(&from, &line(value))).unwrap();
}

fn session_context(root: &Path, source: &str) -> String {
    let input = json!({"hook_event_name": "SessionStart", "session_id": "s", "model": "m",
                       "source": source});
    let out = run(
        &[
            "hook-dispatch",
            "--host",
            "claude",
            "--event",
            "session-check",
        ],
        root,
        &input.to_string(),
    );
    assert!(out.status.success(), "{}", said(&out));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_else(|| panic!("no context: {v}"))
        .to_string()
}

fn lines_for(root: &Path, source: &str) -> usize {
    let text = session_context(root, source);
    assert!(text.starts_with("MoAI session-check"), "{text}");
    text.matches(SENTENCE).count()
}

/// Every entry below `root`: a file with its bytes, a link with its target, a folder.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, (char, Vec<u8>)> {
    let mut all = BTreeMap::new();
    let mut open = vec![root.to_path_buf()];
    while let Some(dir) = open.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let kind = fs::symlink_metadata(&path).unwrap().file_type();
            let value = if kind.is_symlink() {
                let to = fs::read_link(&path).unwrap();
                ('l', to.into_os_string().into_encoded_bytes())
            } else if kind.is_dir() {
                open.push(path.clone());
                ('d', Vec::new())
            } else {
                ('f', fs::read(&path).unwrap())
            };
            all.insert(path, value);
        }
    }
    all
}

#[test]
fn an_older_apply_record_adds_one_update_line() {
    let (_d, root) = applied_project();
    for older in [EARLIER_SCHEME, OLDER_BUILD] {
        record(&root, older);
        for source in ["startup", "resume", "compact"] {
            assert_eq!(lines_for(&root, source), 1, "{older} {source}");
        }
    }
}

#[test]
fn a_current_missing_or_unreadable_record_adds_no_line() {
    let (_d, root) = project();
    assert_eq!(lines_for(&root, "startup"), 0, "no harness");

    apply(&root, &plan(&root, "en"));
    record(&root, BUILD);
    assert_eq!(lines_for(&root, "startup"), 0, "the running build");
    record(&root, NEWER_BUILD);
    assert_eq!(lines_for(&root, "startup"), 0, "a newer build");
    // A record `headver::compare` cannot order reads as behind (REQ-9), so it adds the line.
    for value in ["not-a-version", ""] {
        record(&root, value);
        assert_eq!(lines_for(&root, "startup"), 1, "recorded `{value}`");
    }

    // Each case below holds an older record that must not be read.
    record(&root, OLDER_BUILD);
    let path = root.join(manifest_rel(&root));
    let older = fs::read_to_string(&path).unwrap();

    fs::write(&path, "{ not json").unwrap();
    assert_eq!(lines_for(&root, "startup"), 0, "not JSON");

    fs::write(&path, format!("{older}{}", " ".repeat(1024 * 1024))).unwrap();
    assert_eq!(lines_for(&root, "startup"), 0, "over 1 MiB");

    let elsewhere = root.join("home/generation.json");
    fs::write(&elsewhere, &older).unwrap();
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
    assert_eq!(lines_for(&root, "startup"), 0, "a linked manifest");

    fs::remove_file(&path).unwrap();
    let folder = path.parent().unwrap();
    let moved = root.join("home/manifests");
    fs::rename(folder, &moved).unwrap();
    fs::write(moved.join("generation.json"), &older).unwrap();
    std::os::unix::fs::symlink(&moved, folder).unwrap();
    assert_eq!(lines_for(&root, "startup"), 0, "a linked manifest folder");
}

#[test]
fn an_apply_records_the_running_build_and_never_goes_back() {
    let (_d, root) = applied_project();
    assert_eq!(recorded(&root), BUILD);
    assert_eq!(manifest_action(&root, &plan(&root, "en")), "unchanged");

    record(&root, EARLIER_SCHEME);
    let again = plan(&root, "en");
    assert_eq!(manifest_action(&root, &again), "merge", "{again}");
    apply(&root, &again);
    assert_eq!(recorded(&root), BUILD);
    assert_eq!(lines_for(&root, "startup"), 0);

    record(&root, NEWER_BUILD);
    let same = plan(&root, "en");
    assert_eq!(manifest_action(&root, &same), "unchanged", "{same}");
    apply(&root, &same);
    assert_eq!(recorded(&root), NEWER_BUILD);
    // An apply that writes files keeps the newer record too.
    apply(&root, &plan(&root, "ko"));
    assert_eq!(recorded(&root), NEWER_BUILD);
}

/// SPEC-20261208-package-version-v4: the line names the running build, as the first line of
/// `--version` does, never the package version.
#[test]
fn the_session_check_line_names_the_build_version() {
    let (_d, root) = project();
    let head = format!("MoAI session-check (moai {BUILD}): ");
    for source in ["startup", "resume", "compact"] {
        let text = session_context(&root, source);
        assert!(text.starts_with(&head), "{source}: {text}");
        assert!(
            !text.contains(env!("CARGO_PKG_VERSION")),
            "{source}: {text}"
        );
    }
}

#[test]
fn the_session_check_writes_nothing() {
    let (_d, root) = applied_project();
    record(&root, OLDER_BUILD);
    let before = snapshot(&root);
    session_context(&root, "startup");
    session_context(&root, "compact");
    let after = snapshot(&root);
    let changed: Vec<&PathBuf> = before
        .keys()
        .chain(after.keys())
        .filter(|p| before.get(*p) != after.get(*p))
        .collect();
    assert!(changed.is_empty(), "{changed:?}");
}
