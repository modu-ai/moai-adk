//! Issue #2054: `baseline-inventory` reads PROJECT even when the caller's environment points
//! git at another repository (`GIT_DIR`, `GIT_WORK_TREE`, injected config).
mod common;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// A repository with one commit whose content is `name`; returns its HEAD.
fn repo(dir: &Path, name: &str) -> String {
    git(dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("file.txt"), name).unwrap();
    git(dir, &["add", "file.txt"]);
    git(dir, &["commit", "-q", "-m", name]);
    git(dir, &["rev-parse", "HEAD"])
}

fn inventory(project: &Path, env: &[(&str, &Path)]) -> (std::process::Output, Value) {
    let mut cmd = Command::new(crate::common::MOAI_BIN);
    cmd.arg("baseline-inventory").arg(project);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    let v = serde_json::from_slice::<Value>(&out.stdout)
        .map(|v| v["result"].clone())
        .unwrap_or(Value::Null);
    (out, v)
}

#[test]
fn baseline_reads_project_despite_injected_git_dir() {
    let project = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let project_head = repo(project.path(), "project");
    let other_head = repo(other.path(), "other");
    assert_ne!(project_head, other_head);

    let other_git = other.path().join(".git");
    let (out, v) = inventory(
        project.path(),
        &[("GIT_DIR", &other_git), ("GIT_WORK_TREE", other.path())],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(v["baseline"]["head_sha"], Value::from(project_head));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(!text.contains(&other_head), "read the injected repository");
}

fn error_kind(out: &std::process::Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v["error"]["kind"].clone()
}

#[test]
fn baseline_git_failures_follow_the_identity_rule() {
    // A git failure other than "not a git repository" is `git_failed` (#2033 rule).
    let bare = tempfile::tempdir().unwrap();
    git(bare.path(), &["init", "-q", "--bare"]);
    let (out, _) = inventory(bare.path(), &[]);
    assert!(!out.status.success());
    assert_eq!(error_kind(&out), Value::from("git_failed"));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        !text.contains(bare.path().to_str().unwrap()),
        "path reached the output"
    );

    // Not a repository keeps its existing kind.
    let plain = tempfile::tempdir().unwrap();
    let (out, _) = inventory(plain.path(), &[]);
    assert!(!out.status.success());
    assert_eq!(error_kind(&out), Value::from("not_found"));
}

/// #2811 AC-3 (D4): a worktree in the new home place sits outside the project, so the
/// baseline names it `<outside-project>` — never its absolute path — and the old-place one
/// keeps its relative path. Temporary HOME only.
#[test]
fn a_home_place_worktree_reads_outside_project() {
    let tmp = tempfile::tempdir().unwrap();
    // Windows `fs::canonicalize` hands back a verbatim `\\?\` path and git refuses the
    // verbatim form as a command argument, so the fixture strips it (a no-op on unix).
    let root = PathBuf::from(common::git::plain(
        &fs::canonicalize(tmp.path()).unwrap().to_string_lossy(),
    ));
    let project = root.join("repo");
    fs::create_dir_all(&project).unwrap();
    repo(&project, "p");
    fs::write(project.join(".gitignore"), ".moai-cli/\n").unwrap();
    let home = root.join("home");
    let new_wt = home.join(".moai/worktrees/repo-1-x");
    let old_wt = project.join(".moai-cli/worktrees/1-y");
    git(
        &project,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "issue/1-x",
            new_wt.to_str().unwrap(),
        ],
    );
    git(
        &project,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "issue/1-y",
            old_wt.to_str().unwrap(),
        ],
    );
    let (out, v) = inventory(&project, &[("HOME", &home)]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let paths: Vec<&str> = v["baseline"]["worktrees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["path"].as_str().unwrap())
        .collect();
    // The relative path is printed with the platform's separator (`.moai-cli\worktrees\1-y` on
    // Windows), so the expectation is joined from components.
    let inside = Path::new(".moai-cli")
        .join("worktrees")
        .join("1-y")
        .display()
        .to_string();
    assert_eq!(paths, [".", inside.as_str(), "<outside-project>"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        !text.contains(home.to_str().unwrap()),
        "absolute home path leaked"
    );
}

/// SPEC-20261124-home-env-readers AC-19 (REQ-15): the HOME entries follow the HOME the command
/// runs with. A set HOME is looked at, an empty one reads relative to the working folder, and
/// without HOME every entry reads `null`.
#[test]
fn baseline_inventory_reports_home_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("repo");
    let home = tmp.path().join("home");
    let cwd = tmp.path().join("cwd");
    fs::create_dir_all(&project).unwrap();
    // One different entry in each folder, so a read of the wrong folder shows.
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::create_dir_all(cwd.join(".agents")).unwrap();
    repo(&project, "p");
    // The `exists` value of every entry, keyed by the name after `~/`.
    let entries = |home_value: Option<&Path>| -> Vec<(String, Value)> {
        let mut cmd = Command::new(crate::common::MOAI_BIN);
        cmd.arg("baseline-inventory")
            .arg(&project)
            .current_dir(&cwd)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE");
        match home_value {
            Some(value) => cmd.env("HOME", value),
            None => cmd.env_remove("HOME"),
        };
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v["result"]["baseline"]["home"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                let name = row["path"].as_str().unwrap().strip_prefix("~/").unwrap();
                (name.to_string(), row["exists"].clone())
            })
            .collect()
    };
    let only = |rows: &[(String, Value)], present: &str| {
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert!(rows.iter().any(|(name, _)| name == present), "{rows:?}");
        for (name, exists) in rows {
            assert_eq!(exists, &Value::from(name == present), "{name}: {rows:?}");
        }
    };
    only(&entries(Some(&home)), ".claude");
    only(&entries(Some(Path::new(""))), ".agents");
    let unset = entries(None);
    assert_eq!(unset.len(), 3, "{unset:?}");
    assert!(
        unset.iter().all(|(_, exists)| exists.is_null()),
        "{unset:?}"
    );
}

/// A baseline commit that only `--go-repo` holds is read from there (#2834 R3 moved the
/// command to `src/ops/` and must still pass the flag on).
#[test]
fn a_commit_only_in_the_go_repo_is_read_from_it() {
    let project = tempfile::tempdir().unwrap();
    let go = tempfile::tempdir().unwrap();
    repo(project.path(), "project");
    let commit = repo(go.path(), "go");
    let run = |extra: &[&std::ffi::OsStr]| {
        let out = Command::new(crate::common::MOAI_BIN)
            .arg("baseline-inventory")
            .arg(project.path())
            .args(["--go-baseline-commit", &commit])
            .args(extra)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v["result"]["claude_diff"].clone()
    };
    assert_eq!(run(&[])["status"], "commit_not_found");
    let with = run(&["--go-repo".as_ref(), go.path().as_os_str()]);
    assert_eq!(with["source"], "go-repo", "{with}");
}

/// SPEC-20261205-plain-state-dir REQ-2: lane worktrees an earlier build nested under the
/// project's earlier state folder stay out of the project's own changes.
#[test]
fn the_earlier_lane_worktrees_stay_excluded() {
    let tmp = tempfile::tempdir().unwrap();
    // Windows `fs::canonicalize` hands back a verbatim `\\?\` path and git refuses the
    // verbatim form as a command argument, so the fixture strips it (a no-op on unix).
    let root = PathBuf::from(common::git::plain(
        &fs::canonicalize(tmp.path()).unwrap().to_string_lossy(),
    ));
    let project = root.join("repo");
    fs::create_dir_all(&project).unwrap();
    repo(&project, "p");
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let (out, v) = inventory(&project, &[("HOME", &home)]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(
        v["inventory"]["excluded_prefixes"],
        serde_json::json!([".claude/worktrees/", ".moai-cli/worktrees/", ".worktrees/"]),
        "{}",
        v["inventory"]
    );
}
