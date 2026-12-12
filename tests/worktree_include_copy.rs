//! SPEC-20261207-worktree-include-copy: the git-ignored files that the primary's include list
//! selects are copied into a worktree that `moai worktree-new` or `moai worktree-apply` makes.
//! Links, paths outside the primary, secret names and oversized files are named and never
//! copied; an existing path is never overwritten; a list that cannot be used copies nothing and
//! says why. Every run uses a temporary repository and a temporary HOME.
#![cfg(unix)]

mod common;

use common::git::{git, git_ok};
use common::home::TempHome;
use moai_cli::worktree_include::{copy_selected, COPY_MAX_BYTES, COPY_MAX_FILES};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

/// What a lane's primary ignores: the personal file, everything under `.claude/`, a secret file,
/// a build folder and a cache folder.
const IGNORE: &str = "/CLAUDE.local.md\n/.claude/*\n/.env\n/other.txt\n/build/\n/cache/\n";
/// The list the repository tracks (REQ-7).
const LIST: &str = "CLAUDE.local.md\n.claude/settings.local.json\n.claude/agents/\n.claude/skills/\n.claude/rules/\n.claude/hooks/\n.claude/output-styles/\n";
/// A profile whose integration branch is `main`.
const PROFILE: &str = r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"], "work_flow": {"flow": "next-flow", "integration_branch": "main"}}"#;

struct World {
    _dir: tempfile::TempDir,
    root: PathBuf,
    primary: PathBuf,
    target: PathBuf,
}

fn commit(dir: &Path) {
    git_ok(dir, &["add", "-A"]);
    git_ok(
        dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "-m",
            "one",
        ],
    );
}

/// A primary repository on `main` that tracks the include list `list` (when given) and ignores
/// the local files above, and an empty folder standing for the new worktree.
fn world(list: Option<&[u8]>) -> World {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let primary = root.join("primary");
    let state = primary.join(moai_cli::PROJECT_STATE_DIR);
    fs::create_dir_all(&state).unwrap();
    git_ok(&primary, &["init", "-q", "-b", "main"]);
    fs::write(state.join("project.yaml"), PROFILE).unwrap();
    fs::write(primary.join(".gitignore"), IGNORE).unwrap();
    if let Some(list) = list {
        fs::write(primary.join(moai_cli::worktree_include::FILE), list).unwrap();
    }
    fs::write(primary.join("one.txt"), "one\n").unwrap();
    commit(&primary);
    let target = root.join("target-wt");
    fs::create_dir_all(&target).unwrap();
    World {
        _dir: dir,
        root,
        primary,
        target,
    }
}

fn put(root: &Path, rel: &str, content: &[u8], mode: u32) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap_or_else(|| panic!("not a list: {v}"))
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// The named entries as `path: reason` lines.
fn named(out: &Value) -> Vec<String> {
    out["named"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            format!(
                "{}: {}",
                n["path"].as_str().unwrap(),
                n["reason"].as_str().unwrap()
            )
        })
        .collect()
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// REQ-1, REQ-3: the selected ignored files are copied with their permission bits and answered;
/// an ignored file that no line selects is left out.
#[test]
fn copy_the_selected_ignored_files_and_keep_their_permission_bits() {
    let w = world(Some(LIST.as_bytes()));
    put(&w.primary, "CLAUDE.local.md", b"mine\n", 0o644);
    put(&w.primary, ".claude/settings.local.json", b"{}\n", 0o600);
    put(&w.primary, ".claude/agents/a.md", b"agent\n", 0o644);
    put(&w.primary, ".claude/hooks/h.sh", b"#!/bin/sh\n", 0o755);
    put(&w.primary, ".claude/plans/p.md", b"plan\n", 0o644);
    put(&w.primary, "other.txt", b"not selected\n", 0o644);
    let out = copy_selected(&w.primary, &w.target);
    assert_eq!(
        strings(&out["copied"]),
        [
            ".claude/agents/a.md",
            ".claude/hooks/h.sh",
            ".claude/settings.local.json",
            "CLAUDE.local.md"
        ],
        "{out}"
    );
    assert!(out["note"].is_null(), "{out}");
    assert!(
        named(&out).is_empty() && strings(&out["skipped"]).is_empty(),
        "{out}"
    );
    assert_eq!(
        fs::read(w.target.join("CLAUDE.local.md")).unwrap(),
        b"mine\n"
    );
    assert_eq!(mode(&w.target.join(".claude/settings.local.json")), 0o600);
    assert_eq!(mode(&w.target.join(".claude/hooks/h.sh")), 0o755);
    assert!(!w.target.join(".claude/plans/p.md").exists());
    assert!(!w.target.join("other.txt").exists());
    assert_eq!(out["list"], moai_cli::worktree_include::FILE);
}

/// REQ-1: a path that exists in the new worktree is skipped and keeps its content.
#[test]
fn copy_never_overwrites_a_path_that_exists() {
    let w = world(Some(LIST.as_bytes()));
    put(&w.primary, "CLAUDE.local.md", b"mine\n", 0o644);
    put(&w.primary, ".claude/agents/a.md", b"agent\n", 0o644);
    put(&w.target, "CLAUDE.local.md", b"theirs\n", 0o644);
    let out = copy_selected(&w.primary, &w.target);
    assert_eq!(strings(&out["skipped"]), ["CLAUDE.local.md"], "{out}");
    assert_eq!(strings(&out["copied"]), [".claude/agents/a.md"], "{out}");
    assert_eq!(
        fs::read(w.target.join("CLAUDE.local.md")).unwrap(),
        b"theirs\n"
    );
}

/// REQ-1: a file the list selects that git tracks is not copied (the worktree carries it), and a
/// later `!` line un-selects a file the earlier line selected by a glob. A `!` cannot re-include a
/// file under a folder a line selects as a whole, as in git (the second half of the test).
#[test]
fn copy_leaves_out_a_tracked_file_and_a_file_a_later_line_un_selects() {
    let list = "CLAUDE.local.md\none.txt\n.claude/agents/*\n!.claude/agents/skip.md\n";
    let w = world(Some(list.as_bytes()));
    put(&w.primary, ".claude/agents/a.md", b"agent\n", 0o644);
    put(&w.primary, ".claude/agents/skip.md", b"skip\n", 0o644);
    let out = copy_selected(&w.primary, &w.target);
    assert_eq!(strings(&out["copied"]), [".claude/agents/a.md"], "{out}");
    assert!(!w.target.join("one.txt").exists());
    assert!(!w.target.join(".claude/agents/skip.md").exists());

    // The folder is selected as a whole: the later `!` does not take the file out again.
    let list = format!("{LIST}!.claude/agents/skip.md\n");
    let w = world(Some(list.as_bytes()));
    put(&w.primary, ".claude/agents/a.md", b"agent\n", 0o644);
    put(&w.primary, ".claude/agents/skip.md", b"skip\n", 0o644);
    let out = copy_selected(&w.primary, &w.target);
    assert_eq!(
        strings(&out["copied"]),
        [".claude/agents/a.md", ".claude/agents/skip.md"],
        "{out}"
    );
}

/// REQ-1: a wholly ignored folder that a line selects by name is copied, and a folder no line
/// reaches is never read (a file in it is not listed).
#[test]
fn copy_a_selected_ignored_folder_and_never_read_one_no_line_reaches() {
    let list = format!("{LIST}cache/\n");
    let w = world(Some(list.as_bytes()));
    put(&w.primary, "cache/a/b.txt", b"b\n", 0o644);
    put(&w.primary, "build/x.txt", b"x\n", 0o644);
    let out = copy_selected(&w.primary, &w.target);
    assert_eq!(strings(&out["copied"]), ["cache/a/b.txt"], "{out}");
    assert!(!w.target.join("build").exists());
}

/// REQ-4 (guard mutant: a secret-name, a link or a size check removed makes this fail): a secret
/// name, a link, a path outside the primary and an oversized file are named with their reason and
/// nothing of them is copied.
#[test]
fn copy_names_a_secret_name_a_link_and_an_oversized_file_and_copies_nothing_for_them() {
    let list = format!("{LIST}.env\n");
    let w = world(Some(list.as_bytes()));
    put(&w.primary, ".env", b"SECRET=1\n", 0o600);
    put(&w.primary, ".claude/agents/id_rsa", b"key\n", 0o600);
    put(&w.primary, ".claude/agents/ok.md", b"ok\n", 0o644);
    put(
        &w.primary,
        ".claude/agents/big.bin",
        &vec![b'x'; COPY_MAX_BYTES as usize + 1],
        0o644,
    );
    let outside = w.root.join("outside.txt");
    fs::write(&outside, b"outside\n").unwrap();
    symlink(&outside, w.primary.join(".claude/agents/link.md")).unwrap();
    let out = copy_selected(&w.primary, &w.target);
    let said = named(&out);
    for (path, why) in [
        (".env", "secret name"),
        (".claude/agents/id_rsa", "secret name"),
        (".claude/agents/big.bin", "larger than 1 MiB"),
        (".claude/agents/link.md", "link"),
    ] {
        assert!(
            said.iter().any(|l| l.starts_with(path) && l.contains(why)),
            "{path} / {why} not named: {said:?}"
        );
        assert!(!w.target.join(path).exists(), "{path} was copied");
    }
    assert_eq!(strings(&out["copied"]), [".claude/agents/ok.md"], "{out}");
    assert_eq!(fs::read(&outside).unwrap(), b"outside\n");
}

/// REQ-5 (guard mutant: the cap removed makes this fail): at most 200 files are copied and the
/// paths left are named.
#[test]
fn copy_stops_at_the_cap_and_names_the_rest() {
    let w = world(Some(LIST.as_bytes()));
    for i in 0..COPY_MAX_FILES + 5 {
        put(
            &w.primary,
            &format!(".claude/skills/many/f{i:03}.md"),
            b"s\n",
            0o644,
        );
    }
    let out = copy_selected(&w.primary, &w.target);
    assert_eq!(strings(&out["copied"]).len(), COPY_MAX_FILES, "{out}");
    let said = named(&out);
    assert_eq!(said.len(), 5, "{said:?}");
    assert!(
        said.iter().all(|l| l.contains("past the cap of 200 files")),
        "{said:?}"
    );
    let on_disk = fs::read_dir(w.target.join(".claude/skills/many"))
        .unwrap()
        .count();
    assert_eq!(on_disk, COPY_MAX_FILES);
}

/// REQ-6: a list that is missing, a link, not UTF-8, over the size limit, empty or all comments
/// copies nothing and the note says why; a list whose lines cancel out copies nothing and has
/// no note.
#[test]
fn copy_with_a_list_that_cannot_be_used_copies_nothing_and_says_why() {
    let none = world(None);
    put(&none.primary, "CLAUDE.local.md", b"mine\n", 0o644);
    let out = copy_selected(&none.primary, &none.target);
    assert!(
        out["note"].as_str().unwrap().contains("does not exist"),
        "{out}"
    );
    assert!(strings(&out["copied"]).is_empty());
    assert!(!none.target.join("CLAUDE.local.md").exists());

    let linked = world(None);
    put(&linked.primary, "CLAUDE.local.md", b"mine\n", 0o644);
    let real = linked.root.join("list.txt");
    fs::write(&real, LIST).unwrap();
    symlink(&real, linked.primary.join(moai_cli::worktree_include::FILE)).unwrap();
    let out = copy_selected(&linked.primary, &linked.target);
    assert!(out["note"].as_str().unwrap().contains("is a link"), "{out}");
    assert!(!linked.target.join("CLAUDE.local.md").exists());

    let bytes = world(Some(&[0xff, 0xfe, b'\n']));
    let out = copy_selected(&bytes.primary, &bytes.target);
    assert!(out["note"].as_str().unwrap().contains("UTF-8"), "{out}");

    let big = vec![b'#'; 1024 * 1024 + 1];
    let large = world(Some(&big));
    let out = copy_selected(&large.primary, &large.target);
    assert!(
        out["note"]
            .as_str()
            .unwrap()
            .contains("not a small regular file"),
        "{out}"
    );

    for list in ["", "# only a comment\n\n"] {
        let empty = world(Some(list.as_bytes()));
        let out = copy_selected(&empty.primary, &empty.target);
        assert!(
            out["note"].as_str().unwrap().contains("selects nothing"),
            "{list:?}: {out}"
        );
    }

    let cancel = world(Some(b"CLAUDE.local.md\n!CLAUDE.local.md\n"));
    put(&cancel.primary, "CLAUDE.local.md", b"mine\n", 0o644);
    let out = copy_selected(&cancel.primary, &cancel.target);
    assert!(
        out["note"].is_null() && strings(&out["copied"]).is_empty(),
        "{out}"
    );
}

/// REQ-2, REQ-4: a link in the new worktree on the way is never written through: the file is named
/// and the folder the link points at stays empty.
#[test]
fn copy_does_not_write_through_a_link_in_the_new_worktree() {
    let w = world(Some(LIST.as_bytes()));
    put(&w.primary, ".claude/agents/a.md", b"agent\n", 0o644);
    let away = w.root.join("away");
    fs::create_dir_all(&away).unwrap();
    symlink(&away, w.target.join(".claude")).unwrap();
    let out = copy_selected(&w.primary, &w.target);
    let said = named(&out);
    assert!(
        said.iter()
            .any(|l| l.starts_with(".claude/agents/a.md") && l.contains("holds a link")),
        "{said:?}"
    );
    assert_eq!(fs::read_dir(&away).unwrap().count(), 0);
}

/// REQ-1, REQ-3 (AC-1): `moai worktree-new` answers `include` and the files are in the new
/// worktree; a tracked file is not touched.
#[test]
fn new_worktree_new_copies_the_selected_files_and_answers_include() {
    let w = world(Some(LIST.as_bytes()));
    put(&w.primary, "CLAUDE.local.md", b"mine\n", 0o644);
    put(&w.primary, ".claude/agents/a.md", b"agent\n", 0o644);
    let home = TempHome::new();
    let out = home
        .command(&["worktree-new", "lane-inc", "--branch", "spec/inc-20261207"])
        .current_dir(&w.primary)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout).to_string();
    let json: Value = serde_json::from_str(&said)
        .unwrap_or_else(|e| panic!("{e}: {said}{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(json["ok"], true, "{json}");
    let result = &json["result"];
    let path = PathBuf::from(result["path"].as_str().unwrap());
    let include = &result["include"];
    assert_eq!(
        strings(&include["copied"]),
        [".claude/agents/a.md", "CLAUDE.local.md"],
        "{include}"
    );
    assert_eq!(fs::read(path.join("CLAUDE.local.md")).unwrap(), b"mine\n");
    assert_eq!(
        fs::read(path.join(".claude/agents/a.md")).unwrap(),
        b"agent\n"
    );
    assert_eq!(
        git(&path, &["status", "--short"]),
        "",
        "the copy shows in status"
    );
}

fn record(base: &str) -> Value {
    json!({
        "schema_version": 1,
        "task_ref": {
            "provider": "github", "host": "github.com", "owner": "acme", "repo": "widgets",
            "repository_id": 101, "issue_id": 7001, "issue_number": 7
        },
        "task_key": "aaaaaaaaaaaaaaaa",
        "logical_key": "06-C",
        "owner": {"kind": "session", "id": "agent-1-0dd806"},
        "epoch": 1,
        "base_revision": base,
        "worktree": {"common_dir": "/x/.git", "git_dir": "/x/.git", "path": "/x", "head": base},
        "write_scope": ["src/worktree.rs"],
        "spec_ref": {"id": "SPEC-RC1-06-C", "revision": "proposed", "digest": "sha256:abc"},
        "comment_id": 6_721_450_649_i64,
        "claim_token": "Moai-Claim: 7#6721450649",
        "lease_until": "2026-11-08T15:25:00Z",
        "state": "running",
        "effects": [],
        "last_observed_at": "2026-11-08T12:00:00Z"
    })
}

fn run_apply(cwd: &Path, args: &[String]) -> Value {
    let out = std::process::Command::new(common::MOAI_BIN)
        .args(args)
        .current_dir(cwd)
        .env("HOME", cwd.parent().unwrap().join("home"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON: {e}\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// REQ-1, REQ-3, REQ-12 (AC-1): `moai worktree-apply` copies the selected files after it creates
/// the claim worktree, answers `include` and keeps `decision: created`.
#[test]
fn apply_worktree_apply_copies_the_selected_files_and_answers_include() {
    let w = world(Some(LIST.as_bytes()));
    put(&w.primary, "CLAUDE.local.md", b"mine\n", 0o644);
    put(&w.primary, ".claude/skills/s/SKILL.md", b"skill\n", 0o644);
    let base = git(&w.primary, &["rev-parse", "HEAD"]);
    let rec = record(&base);
    let comment = json!({
        "id": 6_721_450_649_i64,
        "body": "> relay\n\nmoai-claim: session=agent-1-0dd806 epoch=1 lease_until=2026-11-08T15:25:00Z"
    });
    let r = w.root.join("record.json");
    let c = w.root.join("comment.json");
    fs::write(&r, rec.to_string()).unwrap();
    fs::write(&c, comment.to_string()).unwrap();
    let source: Vec<String> = vec![
        "--record".into(),
        r.to_string_lossy().into(),
        "--claim-comment".into(),
        c.to_string_lossy().into(),
    ];
    fs::create_dir_all(w.root.join("home")).unwrap();
    let project = w.primary.to_string_lossy().to_string();
    let with = |words: &[&str]| -> Vec<String> {
        words
            .iter()
            .map(|s| s.to_string())
            .chain(source.iter().cloned())
            .collect()
    };
    let plan = run_apply(
        &w.primary,
        &with(&["worktree-plan", &project, "--branch-prefix", "lane"]),
    );
    assert_eq!(plan["ok"], true, "{plan}");
    let digest = plan["result"]["plan_digest"].as_str().unwrap().to_string();
    let env = run_apply(
        &w.primary,
        &with(&[
            "worktree-apply",
            &project,
            "--branch-prefix",
            "lane",
            "--plan-digest",
            &digest,
            "--disk-floor-bytes",
            "0",
        ]),
    );
    assert_eq!(env["ok"], true, "{env}");
    let result = &env["result"];
    assert_eq!(result["decision"], "created", "{env}");
    let path = PathBuf::from(result["path"].as_str().unwrap());
    assert_eq!(
        strings(&result["include"]["copied"]),
        [".claude/skills/s/SKILL.md", "CLAUDE.local.md"],
        "{result}"
    );
    assert_eq!(fs::read(path.join("CLAUDE.local.md")).unwrap(), b"mine\n");
    assert_eq!(
        fs::read(path.join(".claude/skills/s/SKILL.md")).unwrap(),
        b"skill\n"
    );
}

/// REQ-7, REQ-8 (AC-2): the repository tracks a root include list with the seven paths, and the
/// ignore list neither ignores it nor keeps the lines that REQ-9 removes; the root line that
/// keeps `.claude/settings.json` tracked stays (SPEC-20261203-project-hooks-default REQ-10).
#[test]
fn gitignore_the_include_list_is_tracked_with_its_seven_paths_and_the_old_lines_are_gone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = fs::read_to_string(root.join(".worktreeinclude")).unwrap();
    let lines: Vec<&str> = list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(lines, LIST.lines().collect::<Vec<_>>(), "{list}");
    let ignore = fs::read_to_string(root.join(".gitignore")).unwrap();
    let ignore_lines: Vec<&str> = ignore.lines().map(str::trim).collect();
    for gone in [
        "/.worktreeinclude",
        "!.claude/settings.json",
        "# Rust build output of the root package (isolated builds use CARGO_TARGET_DIR)",
    ] {
        assert!(
            !ignore_lines.contains(&gone),
            "the ignore list still has: {gone}"
        );
    }
    assert_eq!(
        ignore_lines
            .iter()
            .filter(|l| **l == "!/.claude/settings.json")
            .count(),
        1,
        "the root line that keeps .claude/settings.json tracked is not there exactly once"
    );
    assert_eq!(
        ignore_lines.iter().filter(|l| **l == ".claude/*").count(),
        0,
        "the unanchored repeat of /.claude/* is still there"
    );
    assert!(
        !ignore.contains("outside .claude/"),
        "the outdated worktree comment is still there"
    );
}

/// REQ-8, REQ-9 (AC-2): `git check-ignore` on the repository's own ignore list: the include list
/// and the project settings file are not ignored, the local settings, the agents and the personal
/// file are.
#[test]
fn gitignore_check_ignore_matches_the_local_files_and_not_the_include_list() {
    // The repository's own `.gitignore` in a temporary repository: the clone's
    // `.git/info/exclude` is per machine and must not decide this test.
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    git_ok(&root, &["init", "-q", "-b", "main"]);
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(".gitignore"),
        root.join(".gitignore"),
    )
    .unwrap();
    let ignored = |path: &str| {
        common::git::git_raw(&root, &["check-ignore", "-q", "--no-index", path]).success
    };
    assert!(!ignored(".worktreeinclude"), ".worktreeinclude is ignored");
    assert!(
        !ignored(".claude/settings.json"),
        ".claude/settings.json is ignored"
    );
    for path in [
        ".claude/settings.local.json",
        ".claude/agents/a.md",
        "CLAUDE.local.md",
    ] {
        assert!(ignored(path), "{path} is not ignored");
    }
}
