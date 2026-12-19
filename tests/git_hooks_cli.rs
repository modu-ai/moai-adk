//! The git-hook feature of SPEC-20261121-go-path-removal: recognition, the retire-install
//! lifecycle and the hook texts, driven in temporary repositories. The feature module compiles
//! into this test crate by path, so these cases run it without the binary; the CLI verbs and
//! the update layer are driven by `tests/update_git_hooks_cli.rs`.
//! Every `git` call goes through `common::git` (the fixture runner), and every hook script
//! runs with a temporary `PATH` and a temporary `HOME` — never the real ones.

#![cfg(unix)]

#[path = "../src/git_hooks/mod.rs"]
// The crate exercises the feature only; the update submodule's items stay unused here, which
// is dead code in this include and live code in the library.
#[allow(dead_code)]
mod git_hooks;

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use moai_cli::git_hooks::MANAGED;

// The exact Go-generation texts, carried from the hooks the Go build installed (the header
// line and the command line are the recognition proof, so the fixtures carry the real ones).
const GO_PRE_COMMIT: &str = "#!/bin/sh\n\
# MoAI-ADK pre-commit hook — fast subset (gofmt + go vet) + opt-in heavy gate (moai gate)\n\
# Bypass via: SKIP_MOAI_PRECOMMIT=1 git commit\n\
if ! MOAI_PRECOMMIT=1 moai gate; then\n    exit 1\nfi\nexit 0\n";
const GO_PRE_PUSH: &str = "#!/bin/sh\n\
# MoAI-ADK pre-push hook — runs make ci-local; logs invocation outcome\n\
if ! moai hook pre-push; then\n    exit 1\nfi\nexit 0\n";
const USER_COMMIT_MSG: &str = "#!/bin/sh\n# my own commit-msg hook, not MoAI's\necho kept\n";
const HASH_OF_GO: &str = "3c3446a3dbd7d918a7d6465c0765ae66b2dafe3231b9be11cd3181737b6658ac";

/// The sha256 hex of `bytes`, for hash-file fixtures that must actually match.
fn sha_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn make_repo() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let root = dir.path().join("repo");
    fs::create_dir_all(&root).expect("repo folder");
    common::git::git_ok(&root, &["init"]);
    (dir, root)
}

fn hooks_dir(root: &Path) -> PathBuf {
    root.join(".git").join("hooks")
}

fn write_hook(root: &Path, name: &str, text: &str) -> PathBuf {
    let path = hooks_dir(root).join(name);
    fs::write(&path, text).expect("write hook");
    make_executable(&path);
    path
}

fn write_hash_file(root: &Path, name: &str, hash: &str) {
    fs::write(
        hooks_dir(root).join(format!(".moai-{name}.sha256")),
        format!("{hash}  {name}\n"),
    )
    .expect("write hash file");
}

fn make_executable(path: &Path) {
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
}

fn names(value: &serde_json::Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| r["name"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

// --- recognition (B6: recognition needs positive proof) -----------------------

#[test]
fn recognition_a_matching_hash_file_marks_a_go_generation_hook() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    write_hash_file(&root, "pre-commit", &sha_hex(GO_PRE_COMMIT.as_bytes()));
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "go_hooks"), vec!["pre-commit".to_string()]);
    assert_eq!(plan["go_hooks"][0]["evidence"], "hash file");
}

#[test]
fn recognition_the_exact_go_header_with_the_gate_line_marks_go_generation() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "go_hooks"), vec!["pre-commit".to_string()]);
    assert_eq!(plan["go_hooks"][0]["evidence"], "header");
}

#[test]
fn recognition_a_stale_hash_file_keeps_the_edited_hook() {
    let (_dir, root) = make_repo();
    // The user edited the Go hook after it was installed: the hash no longer matches.
    write_hook(
        &root,
        "pre-commit",
        &GO_PRE_COMMIT.replace("exit 0", "echo edited"),
    );
    write_hash_file(&root, "pre-commit", HASH_OF_GO);
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(
        names(&plan, "go_hooks").is_empty(),
        "an edited hook is not retired: {}",
        plan["go_hooks"]
    );
    assert_eq!(names(&plan, "kept"), vec!["pre-commit".to_string()]);
    assert!(
        plan["kept"][0]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("hash")),
        "the reason names the stale hash: {}",
        plan["kept"][0]
    );
}

#[test]
fn recognition_a_product_name_mention_alone_keeps_a_user_hook() {
    let (_dir, root) = make_repo();
    // The name of the product appears in the header, but neither the exact Go header nor the
    // gate command line is there: the hook is the user's.
    write_hook(
        &root,
        "pre-commit",
        "#!/bin/sh\n# runs MoAI checks before every commit\necho moai\n",
    );
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(names(&plan, "go_hooks").is_empty());
    assert_eq!(names(&plan, "kept"), vec!["pre-commit".to_string()]);
}

/// A pre-commit text with the real Go header on line `header_line` (1-based) and the real Go
/// command line after it: the only thing that varies is where the header sits.
fn go_text_with_header_on_line(header_line: usize) -> String {
    let header = GO_PRE_COMMIT.lines().nth(1).expect("the Go header line");
    let mut lines = vec!["#!/bin/sh".to_string()];
    while lines.len() + 1 < header_line {
        lines.push("# padding line".to_string());
    }
    lines.push(header.to_string());
    lines.push("if ! MOAI_PRECOMMIT=1 moai gate; then\n    exit 1\nfi".to_string());
    lines.push("exit 0".to_string());
    format!("{}\n", lines.join("\n"))
}

#[test]
fn recognition_the_header_on_line_10_is_inside_the_window() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", &go_text_with_header_on_line(10));
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "go_hooks"), vec!["pre-commit".to_string()]);
    assert_eq!(plan["go_hooks"][0]["evidence"], "header");
}

#[test]
fn recognition_a_go_header_on_line_11_marks_nothing() {
    let (_dir, root) = make_repo();
    // The header proof reads ten lines: the real header and the real command line, with the
    // header one line too far down, retire nothing (the window widened to the whole file dies
    // here, and so does a window one line short in the test above).
    write_hook(&root, "pre-commit", &go_text_with_header_on_line(11));
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(names(&plan, "go_hooks").is_empty(), "{}", plan["go_hooks"]);
    assert_eq!(names(&plan, "kept"), vec!["pre-commit".to_string()]);
}

#[test]
fn recognition_a_go_header_deep_in_the_body_marks_nothing() {
    let (_dir, root) = make_repo();
    // The header at line 3 is inside the window, but the command line is missing: the header
    // alone proves nothing.
    let header = GO_PRE_COMMIT.lines().nth(1).expect("header");
    write_hook(
        &root,
        "pre-commit",
        &format!("#!/bin/sh\necho start\n{header}\nexit 0\n"),
    );
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(names(&plan, "go_hooks").is_empty(), "{}", plan["go_hooks"]);
    assert_eq!(names(&plan, "kept"), vec!["pre-commit".to_string()]);
}

#[test]
fn recognition_an_unreadable_hook_is_kept_never_deleted() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    write_hash_file(&root, "pre-commit", &sha_hex(GO_PRE_COMMIT.as_bytes()));
    // A managed name holding a hook the process cannot read: mode 000.
    let unreadable = write_hook(&root, "pre-push", USER_COMMIT_MSG);
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).expect("chmod 000");
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(
        names(&plan, "go_hooks"),
        vec!["pre-commit".to_string()],
        "only the readable Go hook retires"
    );
    assert_eq!(names(&plan, "kept"), vec!["pre-push".to_string()]);
    assert!(
        !names(&plan, "install").contains(&"pre-push".to_string()),
        "an unreadable name is not installed over: {}",
        plan["install"]
    );
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    git_hooks::apply(&root, &token, "2026-11-21T22:20:00Z").expect("apply");
    assert!(
        unreadable.exists(),
        "the unreadable user hook still exists after the apply"
    );
}

#[test]
fn recognition_a_symlink_to_a_folder_is_kept() {
    let (_dir, root) = make_repo();
    let target = root.join("hook-target-folder");
    fs::create_dir_all(&target).expect("folder");
    #[allow(unused_must_use)]
    {
        std::os::unix::fs::symlink(&target, hooks_dir(&root).join("pre-push")).expect("link");
    }
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(names(&plan, "go_hooks").is_empty());
    assert_eq!(names(&plan, "kept"), vec!["pre-push".to_string()]);
    assert!(
        !names(&plan, "install").contains(&"pre-push".to_string()),
        "a symlinked name is not installed over"
    );
}

#[test]
fn recognition_a_drifted_rust_hook_is_kept_and_reported() {
    let (_dir, root) = make_repo();
    let installed = write_hook(&root, "pre-commit", git_hooks::PRE_COMMIT_TEXT);
    // The user edited the installed hook after the apply.
    fs::write(&installed, "#!/bin/sh\n# my edit on top\necho mine\n").expect("edit");
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(names(&plan, "go_hooks").is_empty());
    assert_eq!(names(&plan, "kept"), vec!["pre-commit".to_string()]);
}

#[test]
fn recognition_a_current_rust_hook_is_not_retired_and_not_kept() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", git_hooks::PRE_COMMIT_TEXT);
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(names(&plan, "go_hooks").is_empty());
    assert!(names(&plan, "kept").is_empty());
    assert_eq!(plan["writes"], false);
}

// The pre-commit text this feature shipped before the staged-additions scan
// (SPEC-20261217-hook-security-cleanup), byte for byte as `git show 5cb23576a9:install/git-hooks/
// pre-commit` prints it; its sha256 below pins the bytes so the fixture cannot drift.
const OLDER_PRE_COMMIT: &str = "#!/bin/sh\n\
# MoAI pre-commit hook (Rust generation): one fast check with git itself — whitespace errors and\n\
# leftover conflict markers in the staged change. No Go tool, no heavy gate: heavier checks run\n\
# through `moai check affected` before READY. Installed by the MoAI git-hook feature\n\
# (`moai update --confirm-git-hooks <token>`).\n\
exec git diff --cached --check\n";
const HASH_OF_OLDER_PRE_COMMIT: &str =
    "035475525be7074ba79e287b10c7372dd73f93d2246ede40636c2de5febdaca1";

#[test]
fn recognition_the_older_pre_commit_text_is_pinned_and_differs_from_the_shipped_one() {
    assert_eq!(
        sha_hex(OLDER_PRE_COMMIT.as_bytes()),
        HASH_OF_OLDER_PRE_COMMIT
    );
    assert_ne!(OLDER_PRE_COMMIT, git_hooks::PRE_COMMIT_TEXT);
}

#[test]
fn recognition_the_older_pre_commit_text_is_an_older_generation_not_a_user_hook() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", OLDER_PRE_COMMIT);
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "older_hooks"), vec!["pre-commit".to_string()]);
    assert!(
        names(&plan, "go_hooks").is_empty(),
        "it is no Go hook: {plan}"
    );
    assert!(
        names(&plan, "kept").is_empty(),
        "it is not the user's: {plan}"
    );
    assert_eq!(plan["writes"], true);
    assert!(plan["install"]
        .as_array()
        .expect("install")
        .contains(&serde_json::json!("pre-commit")));
}

#[test]
fn recognition_an_edited_older_pre_commit_text_stays_the_users() {
    let (_dir, root) = make_repo();
    write_hook(
        &root,
        "pre-commit",
        &OLDER_PRE_COMMIT.replace("exec git diff --cached --check", "echo mine"),
    );
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(names(&plan, "older_hooks").is_empty());
    assert_eq!(names(&plan, "kept"), vec!["pre-commit".to_string()]);
    assert_eq!(plan["writes"], false);
}

#[test]
fn lifecycle_the_older_pre_commit_text_is_replaced_saved_and_reverted() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", OLDER_PRE_COMMIT);
    let plan = git_hooks::plan(&root).expect("plan");
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt = git_hooks::apply(&root, &token, "2026-12-18T12:00:00Z").expect("apply");
    assert_eq!(receipt["state"], "applied");
    assert_eq!(names(&receipt, "retired"), vec!["pre-commit".to_string()]);
    assert_eq!(
        fs::read_to_string(hooks_dir(&root).join("pre-commit")).expect("installed"),
        git_hooks::PRE_COMMIT_TEXT,
        "the shipped text replaces the older one"
    );
    let stamp = receipt["stamp"].as_str().expect("stamp").to_string();
    let saved = hooks_dir(&root)
        .join(format!("moai-retired-{stamp}"))
        .join("pre-commit");
    assert_eq!(
        fs::read_to_string(saved).expect("saved copy"),
        OLDER_PRE_COMMIT,
        "the retire folder keeps the older bytes"
    );
    // A second run finds the hook current and changes nothing.
    assert_eq!(git_hooks::plan(&root).expect("plan")["writes"], false);
    git_hooks::revert(&root, &stamp).expect("revert");
    assert_eq!(
        fs::read_to_string(hooks_dir(&root).join("pre-commit")).expect("restored"),
        OLDER_PRE_COMMIT
    );
}

#[test]
fn the_managed_set_is_the_two_git_hooks_and_the_guard_without_commit_msg() {
    // The card-number scan of a commit message belongs to the repositories that own the rule;
    // the product ships pre-commit, pre-push and the integration-branch guard
    // (SPEC-20261125-integration-guard-install), which is installed only where the guard can act.
    assert_eq!(
        &MANAGED[..],
        ["pre-commit", "pre-push", "reference-transaction"]
    );
    assert!(
        !Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("install/git-hooks/commit-msg")
            .exists(),
        "the product ships no commit-msg hook"
    );
}

// --- the formats the v3 releases shipped ---------------------------------------
//
// The texts below are the template hooks of the v3 release tags, read with `git show <tag>:
// internal/template/templates/.git_hooks/<hook>` and kept byte for byte under
// tests/fixtures/go_hooks (SPEC-20261213-go-hook-v3-formats).

const V3_1_2_PRE_COMMIT: &str = include_str!("fixtures/go_hooks/v3.1.2-pre-commit.sh");
const V3_1_2_PRE_PUSH: &str = include_str!("fixtures/go_hooks/v3.1.2-pre-push.sh");
const V3_2_0_PRE_COMMIT: &str = include_str!("fixtures/go_hooks/v3.2.0-pre-commit.sh");
const V3_0_0_RC7_PRE_COMMIT: &str = include_str!("fixtures/go_hooks/v3.0.0-rc7-pre-commit.sh");
const V3_0_0_RC8_PRE_COMMIT: &str = include_str!("fixtures/go_hooks/v3.0.0-rc8-pre-commit.sh");
const V3_0_0_RC1_PRE_PUSH: &str = include_str!("fixtures/go_hooks/v3.0.0-rc1-pre-push.sh");
const V3_0_0_RC5_PRE_PUSH: &str = include_str!("fixtures/go_hooks/v3.0.0-rc5-pre-push.sh");
const V3_2_0_PRE_PUSH: &str = include_str!("fixtures/go_hooks/v3.2.0-pre-push.sh");
const V3_1_HEADER: &str =
    "# MoAI-ADK pre-commit hook — fast subset (gofmt + go vet) + heavy gate (moai gate)";
const V3_1_COMMAND: &str = "if ! moai gate; then";

#[test]
fn recognition_the_v3_1_2_pre_commit_is_a_go_generation_hook() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", V3_1_2_PRE_COMMIT);
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "go_hooks"), vec!["pre-commit".to_string()]);
    assert_eq!(plan["go_hooks"][0]["evidence"], "header");
    assert!(
        names(&plan, "kept").is_empty(),
        "nothing is kept: {}",
        plan["kept"]
    );
    assert_eq!(plan["writes"], true);
}

#[test]
fn recognition_a_v3_1_header_or_command_alone_keeps_a_user_hook() {
    // Header line only: the command line is replaced by something that is not the gate.
    let header_only = V3_1_2_PRE_COMMIT.replace(V3_1_COMMAND, "if ! true; then");
    assert!(header_only.contains(V3_1_HEADER) && !header_only.contains(V3_1_COMMAND));
    // Command line only: the header line is replaced by a user's own comment.
    let command_only = V3_1_2_PRE_COMMIT.replace(V3_1_HEADER, "# my own pre-commit hook");
    assert!(command_only.contains(V3_1_COMMAND) && !command_only.contains(V3_1_HEADER));
    for (label, text) in [("header only", header_only), ("command only", command_only)] {
        let (_dir, root) = make_repo();
        write_hook(&root, "pre-commit", &text);
        let plan = git_hooks::plan(&root).expect("plan");
        assert!(
            names(&plan, "go_hooks").is_empty(),
            "{label} marks nothing: {}",
            plan["go_hooks"]
        );
        assert_eq!(
            names(&plan, "kept"),
            vec!["pre-commit".to_string()],
            "{label}"
        );
    }
}

#[test]
fn recognition_a_v3_1_header_beyond_line_10_marks_nothing() {
    let (_dir, root) = make_repo();
    // The real header moves to line 11: ten comment lines come first, then the real text.
    let filler = "# filler\n".repeat(10);
    let text = format!("#!/bin/sh\n{filler}{V3_1_HEADER}\n{V3_1_COMMAND}\n    exit 1\nfi\n");
    write_hook(&root, "pre-commit", &text);
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(names(&plan, "go_hooks").is_empty(), "{}", plan["go_hooks"]);
    assert_eq!(names(&plan, "kept"), vec!["pre-commit".to_string()]);
}

#[test]
fn recognition_a_kept_hook_that_calls_moai_gate_says_commits_fail() {
    let (_dir, root) = make_repo();
    write_hook(
        &root,
        "pre-commit",
        "#!/bin/sh\n# my gate\nif ! moai gate; then\n    exit 1\nfi\n",
    );
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "kept"), vec!["pre-commit".to_string()]);
    let reason = plan["kept"][0]["reason"].as_str().expect("reason");
    assert!(
        reason.contains("moai gate") && reason.contains("replaced by hand"),
        "the reason names the missing command: {reason}"
    );

    // A comment that only mentions the command, and a hook that never calls it, keep the
    // plain reason.
    for text in [
        "#!/bin/sh\n# moai gate was here once\necho kept\n",
        "#!/bin/sh\necho kept\n",
    ] {
        let (_dir2, root2) = make_repo();
        write_hook(&root2, "pre-commit", text);
        let plan2 = git_hooks::plan(&root2).expect("plan");
        let reason2 = plan2["kept"][0]["reason"].as_str().expect("reason");
        assert!(
            !reason2.contains("moai gate"),
            "no gate call, no gate note: {reason2}"
        );
    }
}

#[test]
fn recognition_every_v3_release_format() {
    // Each fixture is the tag's file byte for byte: the sha256 prefix is the one the SPEC's
    // table lists, so a changed fixture cannot pass for the release text.
    let pinned = [
        (V3_0_0_RC7_PRE_COMMIT, "e9a4e899204c", "pre-commit", false),
        (V3_0_0_RC8_PRE_COMMIT, "1743f6a59603", "pre-commit", false),
        (V3_1_2_PRE_COMMIT, "10060b4dab65", "pre-commit", true),
        (V3_2_0_PRE_COMMIT, "b3e0c82ce73d", "pre-commit", true),
        (V3_0_0_RC1_PRE_PUSH, "97699f8d42c9", "pre-push", false),
        (V3_1_2_PRE_PUSH, "594eacfed979", "pre-push", true),
    ];
    for (text, prefix, hook, recognised) in pinned {
        let digest = sha_hex(text.as_bytes());
        assert!(
            digest.starts_with(prefix),
            "{hook} fixture {prefix} has the digest {digest}"
        );
        let (_dir, root) = make_repo();
        write_hook(&root, hook, text);
        let plan = git_hooks::plan(&root).expect("plan");
        if recognised {
            assert_eq!(names(&plan, "go_hooks"), vec![hook.to_string()], "{prefix}");
            assert!(names(&plan, "kept").is_empty(), "{prefix}");
        } else {
            assert!(names(&plan, "go_hooks").is_empty(), "{prefix}");
            assert_eq!(names(&plan, "kept"), vec![hook.to_string()], "{prefix}");
        }
    }
}

#[test]
fn recognition_the_v3_0_0_rc4_to_rc7_pre_push_is_a_go_generation_hook() {
    // The text the tags v3.0.0-rc4 to v3.0.0-rc7 shipped (the same bytes in all four).
    assert!(sha_hex(V3_0_0_RC5_PRE_PUSH.as_bytes()).starts_with("7fa11013afed"));
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-push", V3_0_0_RC5_PRE_PUSH);
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "go_hooks"), vec!["pre-push".to_string()]);
    assert_eq!(plan["go_hooks"][0]["evidence"], "header");
    assert!(names(&plan, "kept").is_empty(), "{}", plan["kept"]);
}

#[test]
fn recognition_the_v3_2_0_pre_push_is_a_go_generation_hook() {
    assert!(sha_hex(V3_2_0_PRE_PUSH.as_bytes()).starts_with("cb30c601eebd"));
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-push", V3_2_0_PRE_PUSH);
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "go_hooks"), vec!["pre-push".to_string()]);
    assert_eq!(plan["go_hooks"][0]["evidence"], "header");
    assert!(names(&plan, "kept").is_empty(), "{}", plan["kept"]);
}

#[test]
fn lifecycle_a_v3_1_2_hook_is_replaced_and_the_commit_passes() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", V3_1_2_PRE_COMMIT);
    write_hook(&root, "pre-push", V3_1_2_PRE_PUSH);
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(
        names(&plan, "go_hooks"),
        vec!["pre-commit".to_string(), "pre-push".to_string()]
    );
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt = git_hooks::apply(&root, &token, "2026-12-13T23:30:00Z").expect("apply");
    assert_eq!(receipt["state"], "applied");
    let installed = fs::read_to_string(hooks_dir(&root).join("pre-commit")).expect("installed");
    assert_eq!(installed, git_hooks::PRE_COMMIT_TEXT);
    let stamp = receipt["stamp"].as_str().expect("stamp").to_string();
    let saved = hooks_dir(&root)
        .join(format!("moai-retired-{stamp}"))
        .join("pre-commit");
    assert_eq!(
        fs::read_to_string(saved).expect("saved hook"),
        V3_1_2_PRE_COMMIT,
        "the retire folder keeps the v3.1.2 bytes"
    );
    // The dangerous path itself: a commit in the repository now runs the v4 hook and passes.
    fs::write(root.join("a.txt"), "hello\n").expect("file");
    common::git::git_ok(&root, &["add", "a.txt"]);
    // The v4 pre-commit hook refuses a commit when `moai` is not on PATH (SPEC-20261217-hook-
    // security-cleanup REQ-2), so the commit runs with the built binary's folder in front.
    let out = common::git::command()
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-m",
            "first",
        ])
        .current_dir(&root)
        .env(
            "PATH",
            format!(
                "{}:{}",
                PathBuf::from(common::MOAI_BIN)
                    .parent()
                    .expect("bin folder")
                    .display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .stdin(Stdio::null())
        .output()
        .expect("git commit");
    assert!(
        out.status.success(),
        "git commit failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// --- lifecycle ---------------------------------------------------------------

#[test]
fn lifecycle_retires_go_hooks_and_installs_the_rust_hooks() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    write_hook(&root, "pre-push", GO_PRE_PUSH);
    write_hash_file(&root, "pre-commit", &sha_hex(GO_PRE_COMMIT.as_bytes()));
    write_hash_file(&root, "pre-push", &sha_hex(GO_PRE_PUSH.as_bytes()));
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(plan["writes"], true);
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt = git_hooks::apply(&root, &token, "2026-11-21T22:20:00Z").expect("apply");
    assert_eq!(receipt["state"], "applied");
    assert_eq!(
        names(&receipt, "retired"),
        vec!["pre-commit".to_string(), "pre-push".to_string()]
    );
    for name in ["pre-commit", "pre-push"] {
        let installed = fs::read_to_string(hooks_dir(&root).join(name)).expect("installed");
        let shipped = match name {
            "pre-commit" => git_hooks::PRE_COMMIT_TEXT,
            _ => git_hooks::PRE_PUSH_TEXT,
        };
        assert_eq!(installed, shipped, "{name} carries the shipped bytes");
    }
    assert!(!hooks_dir(&root).join(".moai-pre-commit.sha256").exists());
    assert!(!hooks_dir(&root).join(".moai-pre-push.sha256").exists());
    let stamp = receipt["stamp"].as_str().expect("stamp").to_string();
    let folder = hooks_dir(&root).join(format!("moai-retired-{stamp}"));
    let saved = fs::read_to_string(folder.join("pre-commit")).expect("saved hook");
    assert_eq!(saved, GO_PRE_COMMIT, "the retire folder keeps the bytes");
    assert!(folder.join(".moai-pre-commit.sha256").exists());
}

#[test]
fn lifecycle_keeps_a_user_hook_byte_for_byte() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let user_hook = write_hook(&root, "pre-push", USER_COMMIT_MSG);
    let user_msg = write_hook(&root, "commit-msg", USER_COMMIT_MSG);
    let plan = git_hooks::plan(&root).expect("plan");
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt = git_hooks::apply(&root, &token, "2026-11-21T22:20:00Z").expect("apply");
    assert_eq!(names(&receipt, "kept"), vec!["pre-push".to_string()]);
    assert_eq!(
        fs::read_to_string(&user_hook).expect("read back"),
        USER_COMMIT_MSG,
        "the user's managed-name hook keeps its bytes"
    );
    assert!(
        !names(&receipt, "installed").contains(&"pre-push".to_string()),
        "an occupied name is not installed"
    );
    // A commit message hook is not managed at all: the scan it would carry belongs to the
    // repositories that own the rule, so the feature neither sees nor installs the name.
    assert_eq!(
        fs::read_to_string(&user_msg).expect("read back"),
        USER_COMMIT_MSG
    );
    assert!(
        !names(&receipt, "kept").contains(&"commit-msg".to_string()),
        "an unmanaged name is not reported as kept"
    );
}

#[test]
fn lifecycle_revert_works_when_a_hook_was_kept() {
    // B2: a kept user hook must not stop the revert of the retired hooks.
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    write_hook(&root, "pre-push", USER_COMMIT_MSG);
    let plan = git_hooks::plan(&root).expect("plan");
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt = git_hooks::apply(&root, &token, "2026-11-21T22:20:00Z").expect("apply");
    let stamp = receipt["stamp"].as_str().expect("stamp").to_string();
    let reverted = git_hooks::revert(&root, &stamp);
    assert!(
        reverted.is_ok(),
        "the revert works beside a kept hook: {reverted:?}"
    );
    assert_eq!(
        fs::read_to_string(hooks_dir(&root).join("pre-commit")).expect("restored"),
        GO_PRE_COMMIT
    );
    assert_eq!(
        fs::read_to_string(hooks_dir(&root).join("pre-push")).expect("kept"),
        USER_COMMIT_MSG,
        "the kept hook stays byte for byte"
    );
}

#[test]
fn lifecycle_a_second_run_changes_nothing() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let plan = git_hooks::plan(&root).expect("plan");
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    git_hooks::apply(&root, &token, "2026-11-21T22:20:00Z").expect("first apply");
    let second_plan = git_hooks::plan(&root).expect("second plan");
    assert_eq!(second_plan["writes"], false, "nothing left to do");
    assert!(names(&second_plan, "go_hooks").is_empty());
    assert!(names(&second_plan, "install").is_empty());
    let again = git_hooks::apply(&root, &token, "2026-11-21T22:21:00Z");
    assert!(again.is_err(), "a second apply refuses: {again:?}");
}

#[test]
fn lifecycle_revert_restores_the_go_hooks() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    write_hook(&root, "pre-push", GO_PRE_PUSH);
    write_hash_file(&root, "pre-commit", &sha_hex(GO_PRE_COMMIT.as_bytes()));
    let plan = git_hooks::plan(&root).expect("plan");
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt = git_hooks::apply(&root, &token, "2026-11-21T22:20:00Z").expect("apply");
    let stamp = receipt["stamp"].as_str().expect("stamp").to_string();
    git_hooks::revert(&root, &stamp).expect("revert");
    let pre_commit = fs::read_to_string(hooks_dir(&root).join("pre-commit")).expect("restored");
    assert_eq!(
        pre_commit, GO_PRE_COMMIT,
        "the Go hook comes back byte for byte"
    );
    let pre_push = fs::read_to_string(hooks_dir(&root).join("pre-push")).expect("restored");
    assert_eq!(pre_push, GO_PRE_PUSH);
    assert!(hooks_dir(&root).join(".moai-pre-commit.sha256").exists());
    assert!(
        !hooks_dir(&root)
            .join("moai-retired-20261121T222000Z")
            .exists(),
        "the retire folder of the apply is gone"
    );
}

#[test]
fn lifecycle_revert_keeps_a_user_edited_installed_hook() {
    // The mutation that lets the revert overwrite a user-edited hook dies here: the revert
    // succeeds around the edit, and the edit survives byte for byte, reported as kept.
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let plan = git_hooks::plan(&root).expect("plan");
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt = git_hooks::apply(&root, &token, "2026-11-21T22:20:00Z").expect("apply");
    let stamp = receipt["stamp"].as_str().expect("stamp").to_string();
    let edited = hooks_dir(&root).join("pre-push");
    fs::write(&edited, "#!/bin/sh\n# the user's own edit\necho mine\n").expect("edit");
    let reverted = git_hooks::revert(&root, &stamp).expect("the revert works around the edit");
    assert_eq!(
        fs::read_to_string(&edited).expect("the edit survives"),
        "#!/bin/sh\n# the user's own edit\necho mine\n"
    );
    let kept: Vec<String> = reverted["kept"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| r["name"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        kept,
        vec!["pre-push".to_string()],
        "the edit is reported kept"
    );
    assert_eq!(
        fs::read_to_string(hooks_dir(&root).join("pre-commit")).expect("restored"),
        GO_PRE_COMMIT,
        "the retired hook still comes back"
    );
}

/// Applies the Go-pre-commit fixture and answers (receipt stamp, retire folder).
fn apply_go_pre_commit(root: &Path) -> (String, PathBuf) {
    let plan = git_hooks::plan(root).expect("plan");
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt = git_hooks::apply(root, &token, "2026-11-21T22:20:00Z").expect("apply");
    let stamp = receipt["stamp"].as_str().expect("stamp").to_string();
    let folder = hooks_dir(root).join(format!("moai-retired-{stamp}"));
    (stamp, folder)
}

fn mode(p: &Path) -> u32 {
    fs::symlink_metadata(p)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn lifecycle_revert_keeps_an_unreadable_entry_at_a_retired_name() {
    // NEW-1: an entry at a retired name that cannot be read is never deleted unread; the
    // revert refuses, moves nothing, and the entry is still there.
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let (stamp, folder) = apply_go_pre_commit(&root);
    let target = hooks_dir(&root).join("pre-commit");
    fs::remove_file(&target).expect("clear the installed hook");
    fs::write(&target, USER_COMMIT_MSG).expect("user hook");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o000)).expect("chmod 000");
    let reverted = git_hooks::revert(&root, &stamp);
    assert!(reverted.is_err(), "an unreadable entry stops the revert");
    assert!(
        reverted.unwrap_err().contains("cannot be read"),
        "the refusal says why"
    );
    assert!(target.exists(), "the unreadable entry is still there");
    assert!(
        folder.join("pre-commit").exists(),
        "the saved Go copy stays in the folder"
    );
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).expect("chmod back");
    assert_eq!(fs::read_to_string(&target).expect("bytes"), USER_COMMIT_MSG);
}

#[test]
fn lifecycle_revert_keeps_a_symlink_at_a_retired_name() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let (stamp, folder) = apply_go_pre_commit(&root);
    let target = hooks_dir(&root).join("pre-commit");
    fs::remove_file(&target).expect("clear the installed hook");
    let linked = root.join("linked-folder");
    fs::create_dir_all(&linked).expect("folder");
    std::os::unix::fs::symlink(&linked, &target).expect("link");
    assert!(git_hooks::revert(&root, &stamp).is_err());
    assert!(
        fs::symlink_metadata(&target)
            .expect("still there")
            .is_symlink(),
        "the link is untouched"
    );
    assert!(folder.join("pre-commit").exists());
}

#[test]
fn lifecycle_revert_keeps_a_readable_user_edit_at_a_retired_name_and_reports_it() {
    // M6 / NEW-3: readable user text at a retired name is never overwritten; the revert
    // reports it as blocked and the saved copy stays in the folder, byte for byte.
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let (stamp, folder) = apply_go_pre_commit(&root);
    let target = hooks_dir(&root).join("pre-commit");
    fs::write(&target, "#!/bin/sh\n# my own hook now\necho mine\n").expect("user edit");
    let reverted = git_hooks::revert(&root, &stamp).expect("the revert reports, it does not fail");
    assert_eq!(names(&reverted, "blocked"), vec!["pre-commit".to_string()]);
    assert_eq!(
        fs::read_to_string(&target).expect("the edit survives"),
        "#!/bin/sh\n# my own hook now\necho mine\n"
    );
    assert_eq!(
        fs::read_to_string(folder.join("pre-commit")).expect("saved copy"),
        GO_PRE_COMMIT,
        "the saved Go copy stays whole in the folder"
    );
}

#[test]
fn lifecycle_saved_copies_and_the_restore_keep_their_modes() {
    // The saved hook and its hash file keep their own modes (not always 0755), and the
    // revert puts them back with the same modes.
    let (_dir, root) = make_repo();
    let hook = write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o644)).expect("chmod 644");
    write_hash_file(&root, "pre-commit", &sha_hex(GO_PRE_COMMIT.as_bytes()));
    let hash = hooks_dir(&root).join(".moai-pre-commit.sha256");
    fs::set_permissions(&hash, fs::Permissions::from_mode(0o600)).expect("chmod 600");
    let (stamp, folder) = apply_go_pre_commit(&root);
    assert_eq!(mode(&folder.join("pre-commit")), 0o644, "saved hook mode");
    assert_eq!(
        mode(&folder.join(".moai-pre-commit.sha256")),
        0o600,
        "saved hash file mode"
    );
    git_hooks::revert(&root, &stamp).expect("revert");
    assert_eq!(mode(&hook), 0o644, "restored hook mode");
    assert_eq!(mode(&hash), 0o600, "restored hash file mode");
}

#[test]
fn lifecycle_a_stale_hash_file_for_an_absent_hook_is_a_leftover_not_a_kept_hook() {
    // NEW-4: a hash file whose hook is gone is saved with its own mode and restored with it;
    // the absent hook is installed, never listed as an edited hook that was kept.
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let stale = hooks_dir(&root).join(".moai-pre-push.sha256");
    fs::write(&stale, format!("{HASH_OF_GO}  pre-push\n")).expect("stale hash");
    fs::set_permissions(&stale, fs::Permissions::from_mode(0o600)).expect("chmod 600");
    let plan = git_hooks::plan(&root).expect("plan");
    assert!(
        names(&plan, "kept").is_empty(),
        "an absent hook is not a kept hook: {}",
        plan["kept"]
    );
    assert_eq!(names(&plan, "hash_leftovers"), vec!["pre-push".to_string()]);
    let (stamp, folder) = apply_go_pre_commit(&root);
    assert_eq!(mode(&folder.join(".moai-pre-push.sha256")), 0o600);
    assert!(!stale.exists(), "the leftover moved into the record");
    assert!(
        hooks_dir(&root).join("pre-push").exists(),
        "the name is installed"
    );
    git_hooks::revert(&root, &stamp).expect("revert");
    assert_eq!(mode(&stale), 0o600, "the leftover comes back with its mode");
    assert!(!hooks_dir(&root).join("pre-push").exists());
}

#[test]
fn lifecycle_a_name_that_fills_during_the_apply_is_kept_and_the_error_names_the_undo() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let plan = git_hooks::plan(&root).expect("plan");
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let late = hooks_dir(&root).join("pre-push");
    let mut fill = || fs::write(&late, "#!/bin/sh\n# written during the apply\n").expect("late");
    let err = git_hooks::apply_with_pause(&root, &token, "2026-11-21T22:20:00Z", &mut fill)
        .expect_err("the apply refuses");
    assert!(err.contains("appeared after the preview"), "{err}");
    assert!(
        err.contains("moai git-hooks-revert 20261121T222000Z"),
        "the error names the revert: {err}"
    );
    assert_eq!(
        fs::read_to_string(&late).expect("the late file"),
        "#!/bin/sh\n# written during the apply\n",
        "the file that appeared is untouched"
    );
    git_hooks::revert(&root, "20261121T222000Z").expect("the named revert works");
    assert_eq!(
        fs::read_to_string(hooks_dir(&root).join("pre-commit")).expect("restored"),
        GO_PRE_COMMIT
    );
}

#[test]
fn lifecycle_revert_restores_a_stranded_commit_msg_only_to_an_absent_name() {
    // NEW-8: an older retire folder may hold a commit-msg; the revert neither fails on it nor
    // overwrites a commit-msg that is there now.
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    let (stamp, folder) = apply_go_pre_commit(&root);
    fs::write(folder.join("commit-msg"), USER_COMMIT_MSG).expect("stranded copy");
    let reverted = git_hooks::revert(&root, &stamp).expect("the revert works");
    assert!(reverted["blocked"].as_array().is_some_and(|b| b.is_empty()));
    assert_eq!(
        fs::read_to_string(hooks_dir(&root).join("commit-msg")).expect("restored"),
        USER_COMMIT_MSG
    );
    assert!(
        !folder.exists(),
        "the record is gone once everything is back"
    );

    let (_dir2, root2) = make_repo();
    write_hook(&root2, "pre-commit", GO_PRE_COMMIT);
    let (stamp2, folder2) = apply_go_pre_commit(&root2);
    fs::write(folder2.join("commit-msg"), USER_COMMIT_MSG).expect("stranded copy");
    let current = write_hook(&root2, "commit-msg", "#!/bin/sh\n# today's own hook\n");
    let reverted = git_hooks::revert(&root2, &stamp2).expect("the revert works");
    assert_eq!(names(&reverted, "blocked"), vec!["commit-msg".to_string()]);
    assert_eq!(
        fs::read_to_string(&current).expect("kept"),
        "#!/bin/sh\n# today's own hook\n"
    );
    assert!(folder2.join("commit-msg").exists(), "the saved copy stays");
}

#[test]
fn lifecycle_the_preview_names_a_stranded_product_commit_msg() {
    let (_dir, root) = make_repo();
    write_hook(&root, "pre-commit", GO_PRE_COMMIT);
    write_hook(
        &root,
        "commit-msg",
        "#!/bin/sh\n# MoAI commit-msg hook (Rust): refuse card numbers\nexit 0\n",
    );
    let plan = git_hooks::plan(&root).expect("plan");
    assert_eq!(names(&plan, "unmanaged"), vec!["commit-msg".to_string()]);
}

#[test]
fn the_spec_and_shipped_texts_carry_no_stale_claims() {
    // NEW-9: texts that still describe the retired commit-msg install or the replaced-hook flow.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |p: &str| fs::read_to_string(manifest.join(p)).expect(p);
    let commit_msg = read("install/commit-msg");
    assert!(
        !commit_msg.contains("Installed by the MoAI git-hook feature"),
        "install/commit-msg says the feature installs it"
    );
    assert!(
        commit_msg.contains("never installs"),
        "it says it is not installed"
    );
    let spec = read(".moai/specs/SPEC-20261121-go-path-removal/spec.md");
    assert!(
        !spec.contains("commit-msg refuses a card number and passes"),
        "the SPEC still lists commit-msg hook-text cases"
    );
    assert!(
        spec.contains("-e '^src/update_tux\\.rs$'"),
        "the SPEC's path check names the update screen file"
    );
    let module = read("src/git_hooks/mod.rs");
    assert!(
        !module.contains("(and the replaced ones)"),
        "a module comment still describes the replaced-hook flow"
    );
}

// --- hook texts --------------------------------------------------------------

fn run_hook(
    hook_path: &Path,
    root: &Path,
    env_path: &str,
    args: &[&str],
    stdin: Option<&str>,
) -> (i32, String, String) {
    let mut cmd = Command::new(hook_path);
    cmd.args(args)
        .current_dir(root)
        .env("HOME", root.join("home"))
        .env("PATH", env_path);
    match stdin {
        Some(text) => {
            cmd.stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let mut child = cmd.spawn().expect("spawn hook");
            use std::io::Write;
            // A hook that ends before it has read its stdin makes the write fail with a broken
            // pipe; that is no failure of the run, whose verdict is the exit code and the output.
            // Any other error is.
            if let Err(e) = child
                .stdin
                .as_mut()
                .expect("stdin")
                .write_all(text.as_bytes())
            {
                assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "write stdin: {e}");
            }
            let out = child.wait_with_output().expect("wait");
            (
                out.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stderr).to_string(),
                String::from_utf8_lossy(&out.stdout).to_string(),
            )
        }
        None => {
            cmd.stdin(Stdio::null());
            let out = cmd.output().expect("run hook");
            (
                out.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stderr).to_string(),
                String::from_utf8_lossy(&out.stdout).to_string(),
            )
        }
    }
}

/// A hook that ends before it has read its whole stdin is judged by its exit code and output: the
/// helper's write fails with a broken pipe when the hook is already gone, and only that error is
/// no failure (a release Linux run failed `hook_text_pre_push_passes_a_delete_and_an_absent_moai`
/// on it, while the hook's verdict was right).
#[test]
fn run_hook_judges_a_hook_that_ends_before_reading_its_stdin() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let hook = dir.path().join("hook");
    fs::write(&hook, "#!/bin/sh\necho verdict >&2\nexit 3\n").expect("write hook");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).expect("chmod");
    // More than a pipe holds, so the write is still going when the hook ends.
    let big = "x".repeat(1 << 20);
    let (code, stderr, _) = run_hook(&hook, dir.path(), &common::git::path_env(), &[], Some(&big));
    assert_eq!(code, 3);
    assert_eq!(stderr.trim(), "verdict");
}

#[test]
fn hook_text_pre_push_checks_the_pushed_range() {
    let (_dir, root) = make_repo();
    common::git::git_in(
        &root,
        &["commit", "--allow-empty", "-m", "fix: clean change"],
    );
    let clean = common::git::git(&root, &["rev-parse", "HEAD"]);
    // The card-number shape, built from pieces so the source carries no literal (the scan
    // reads the commit the fixture makes, not this file).
    let shaped = format!("fix: apply {}-{} note", "C", 123);
    common::git::git_in(&root, &["commit", "--allow-empty", "-m", &shaped]);
    let head = common::git::git(&root, &["rev-parse", "HEAD"]);
    let hook = write_hook(&root, "pre-push", git_hooks::PRE_PUSH_TEXT);
    let line = format!("refs/heads/main {head} refs/heads/main {clean}\n");
    let (code, stderr, _stdout) = run_hook(
        &hook,
        &root,
        &format!(
            "{}:{}",
            PathBuf::from(common::MOAI_BIN)
                .parent()
                .expect("bin folder")
                .display(),
            std::env::var("PATH").unwrap_or_default()
        ),
        &[],
        Some(&line),
    );
    assert_eq!(code, 1, "a failing range fails the push; {stderr}");
    let (code, _, _stdout) = run_hook(
        &hook,
        &root,
        &format!(
            "{}:{}",
            PathBuf::from(common::MOAI_BIN)
                .parent()
                .expect("bin folder")
                .display(),
            std::env::var("PATH").unwrap_or_default()
        ),
        &[],
        Some(&format!(
            "refs/heads/main {clean} refs/heads/main {clean}\n"
        )),
    );
    assert_eq!(code, 0, "an empty range passes");
}

#[test]
fn hook_text_pre_push_passes_a_new_branch_without_scanning_history() {
    // A new remote branch has no pushed range: the hook passes with a note instead of
    // scanning the whole history (B5).
    let (_dir, root) = make_repo();
    common::git::git_in(
        &root,
        &[
            "commit",
            "--allow-empty",
            "-m",
            "fix: a subject in letter-number shape",
        ],
    );
    let head = common::git::git(&root, &["rev-parse", "HEAD"]);
    let hook = write_hook(&root, "pre-push", git_hooks::PRE_PUSH_TEXT);
    let zeros = "0".repeat(40);
    let line = format!("refs/heads/new {head} refs/heads/new {zeros}\n");
    let (code, stderr, _stdout) = run_hook(
        &hook,
        &root,
        &format!(
            "{}:{}",
            PathBuf::from(common::MOAI_BIN)
                .parent()
                .expect("bin folder")
                .display(),
            std::env::var("PATH").unwrap_or_default()
        ),
        &[],
        Some(&line),
    );
    assert_eq!(code, 0, "a new branch passes: {stderr}");
    assert!(
        stderr.contains("no remote range"),
        "the pass-through says why: {stderr}"
    );
}

fn moai_path() -> String {
    format!(
        "{}:{}",
        PathBuf::from(common::MOAI_BIN)
            .parent()
            .expect("bin folder")
            .display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

#[test]
fn hook_text_pre_push_names_the_pushed_ref_when_it_passes_without_a_range() {
    // NEW-6: the note names the pushed ref (a tag as well as a branch), not "new branch" or HEAD.
    let (_dir, root) = make_repo();
    common::git::git_in(&root, &["commit", "--allow-empty", "-m", "fix: base"]);
    let head = common::git::git(&root, &["rev-parse", "HEAD"]);
    let hook = write_hook(&root, "pre-push", git_hooks::PRE_PUSH_TEXT);
    let zeros = "0".repeat(40);
    let line = format!("refs/tags/v1 {head} refs/tags/v1 {zeros}\n");
    let (code, stderr, _) = run_hook(&hook, &root, &moai_path(), &[], Some(&line));
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stderr.contains("refs/tags/v1"),
        "the note names the ref: {stderr}"
    );
}

#[test]
fn hook_text_pre_push_passes_a_forced_push_over_a_tip_the_repository_does_not_hold() {
    // NEW-5: no remote objects, no range: noted and passed, never a failed push.
    let (_dir, root) = make_repo();
    common::git::git_in(&root, &["commit", "--allow-empty", "-m", "fix: base"]);
    let head = common::git::git(&root, &["rev-parse", "HEAD"]);
    let hook = write_hook(&root, "pre-push", git_hooks::PRE_PUSH_TEXT);
    let unheld = "1".repeat(40);
    let line = format!("refs/heads/main {head} refs/heads/main {unheld}\n");
    let (code, stderr, _) = run_hook(&hook, &root, &moai_path(), &[], Some(&line));
    assert_eq!(
        code, 0,
        "a tip the repository does not hold passes: {stderr}"
    );
    assert!(
        stderr.contains("not held locally") && stderr.contains("refs/heads/main"),
        "the note says why and names the ref: {stderr}"
    );
}

#[test]
fn hook_text_pre_push_passes_a_sha256_new_branch_with_a_note() {
    let (_dir, root) = make_repo();
    let hook = write_hook(&root, "pre-push", git_hooks::PRE_PUSH_TEXT);
    let zeros = "0".repeat(64);
    let local = "a".repeat(64);
    let line = format!("refs/heads/new {local} refs/heads/new {zeros}\n");
    let (code, stderr, _) = run_hook(&hook, &root, &moai_path(), &[], Some(&line));
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.contains("refs/heads/new"), "{stderr}");
}

#[test]
fn hook_text_pre_push_passes_a_delete_and_an_absent_moai() {
    let (_dir, root) = make_repo();
    let hook = write_hook(&root, "pre-push", git_hooks::PRE_PUSH_TEXT);
    let zeros = "0".repeat(40);
    let some = "1".repeat(40);
    let (code, _, _stdout) = run_hook(
        &hook,
        &root,
        &format!(
            "{}:{}",
            PathBuf::from(common::MOAI_BIN)
                .parent()
                .expect("bin folder")
                .display(),
            std::env::var("PATH").unwrap_or_default()
        ),
        &[],
        Some(&format!("refs/heads/main {zeros} refs/heads/main {some}\n")),
    );
    assert_eq!(code, 0, "a delete pushes no commits");
    let (code, stderr, _stdout) = run_hook(
        &hook,
        &root,
        &common::git::path_env(),
        &[],
        Some(&format!("refs/heads/main {some} refs/heads/main {zeros}\n")),
    );
    assert_eq!(code, 0, "without moai the push passes");
    assert!(
        stderr.contains("moai not on PATH"),
        "the pass-through says why: {stderr}"
    );
}

// --- SPEC-20261204-git-hooks-common-folder: the folder git actually reads ---------------------

/// AC-1: in a linked worktree the plan names the hooks folder git actually reads — the common
/// `.git/hooks` — nothing lands in the worktree's own `.git/worktrees/<name>/hooks`, the
/// installed guard really fires from the common folder, and the revert removes the file again.
#[test]
fn lifecycle_a_linked_worktree_plans_the_common_hooks_folder_and_the_hook_fires() {
    let (_dir, root) = make_repo();
    // A linked worktree needs one commit; `NeXT` is the branch the guard record names.
    // The shared runner has no author identity of its own; a runner without a global one and
    // without a dotted host name cannot commit otherwise.
    common::git::git_ok(
        &root,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "init",
        ],
    );
    common::git::git_ok(&root, &["branch", "NeXT"]);
    let linked = root.parent().expect("repo parent").join("linked-wt");
    common::git::git_ok(
        &root,
        &["worktree", "add", "-b", "side", linked.to_str().unwrap()],
    );
    common::git::git_ok(&linked, &["checkout", "NeXT"]);

    let plan = git_hooks::plan_with_guard(&linked, true).expect("plan");
    let folder = plan["hooks_folder"]
        .as_str()
        .expect("hooks folder")
        .to_string();
    assert_eq!(
        fs::canonicalize(&folder).expect("canonical folder"),
        fs::canonicalize(hooks_dir(&root)).expect("canonical common"),
        "the plan names the common hooks folder the linked worktree reads: {plan}"
    );
    let token = plan["confirm_token"].as_str().expect("token").to_string();
    let receipt =
        git_hooks::apply_with_guard(&linked, &token, "2026-12-04T00:00:00Z", true).expect("apply");
    assert_eq!(
        names(&receipt, "installed"),
        vec!["reference-transaction".to_string()]
    );
    let common_hook = hooks_dir(&root).join(git_hooks::GUARD_HOOK);
    assert!(
        common_hook.exists(),
        "the guard is installed in the common hooks folder git reads"
    );
    let wrong = root
        .join(".git")
        .join("worktrees")
        .join("side")
        .join("hooks")
        .join(git_hooks::GUARD_HOOK);
    assert!(
        !wrong.exists(),
        "nothing installs into a hooks folder git never reads: {}",
        wrong.display()
    );

    // The guard fires through git in the linked worktree: the protection record names NeXT and
    // a stub moai refuses, so the commit git wants to make must fail.
    let common = root.join(".git");
    fs::create_dir_all(common.join("moai")).expect("moai folder");
    fs::write(
        common.join("moai").join("integration-branch"),
        "refs/heads/NeXT\n",
    )
    .expect("protection record");
    let stub_dir = root.parent().expect("repo parent").join("stub-bin");
    fs::create_dir_all(&stub_dir).expect("stub bin");
    let stub = stub_dir.join("moai");
    fs::write(
        &stub,
        "#!/bin/sh\ncat >/dev/null\necho stub-guard-refused >&2\nexit 1\n",
    )
    .expect("stub moai");
    make_executable(&stub);
    // The stub bin dir goes IN FRONT of the existing PATH: git itself must stay reachable.
    let stub_path = format!(
        "{}:{}",
        stub_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = common::git::command()
        .env("PATH", stub_path)
        .current_dir(&linked)
        .args(["commit", "--allow-empty", "-m", "try the guard"])
        .stdin(Stdio::null())
        .output()
        .expect("run git commit");
    assert!(
        !out.status.success(),
        "the guard hook fired from the common folder and refused the commit: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // The revert removes the installed file again (the delete path of the lifecycle, run here
    // in this throwaway repository).
    let stamp = receipt["stamp"].as_str().expect("stamp").to_string();
    git_hooks::revert(&linked, &stamp).expect("revert");
    assert!(
        !common_hook.exists(),
        "the revert removes the guard from the common hooks folder"
    );
}

/// AC-2: a `core.hooksPath` that names another folder installs nothing and carries the reason
/// `/moai project` step 9 prints.
#[test]
fn plan_a_core_hookspath_outside_dot_git_installs_nothing_with_the_step_nine_reason() {
    let (_dir, root) = make_repo();
    common::git::git_ok(&root, &["config", "core.hooksPath", ".githooks"]);
    let plan = git_hooks::plan_with_guard(&root, true).expect("plan");
    assert_eq!(
        names(&plan, "install"),
        Vec::<String>::new(),
        "nothing installs while git reads hooks from another folder: {plan}"
    );
    let text = serde_json::to_string(&plan).expect("serialize");
    assert!(
        text.contains("git runs hooks from"),
        "the reason names the folder git reads hooks from, as project step 9 prints it: {text}"
    );
}
