//! The counts of the first line (SPEC-20261122-statusline-where, revision 2): the `🅱️`
//! `<integration>(🏷️ <tip>)` item carries `↑N ↓N` against its upstream ref and, in the main
//! checkout, the `+N` changed files of the work tree (C-727: the `🌳` item is a linked
//! worktree's alone). A zero is not written, but a measured equal distance shows as `↑0 ↓0`.
//! Both upstream numbers come from local refs: nothing is fetched and no remote is contacted.
//!
//! Every case is a real temporary git repository (a temporary HOME and project, the shared git
//! runner that scrubs the git environment) and the real binary with the real `git`. A remote
//! tracking ref is written by `git update-ref`, so no remote has to exist.
#![cfg(unix)]

mod common;

use common::home::TempHome;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Stdio;

/// The integration branch the project profile names.
const INTEGRATION: &str = "next";
/// The upstream ref a repository without upstream settings is compared with.
const ORIGIN: &str = "refs/remotes/origin/next";
/// The render clock of the cache cases (the hidden `--now-unix` seam).
const T: i64 = 1_700_000_000;

struct Repo {
    home: TempHome,
    project: PathBuf,
}

impl Repo {
    /// A repository on `next` with one commit and a clean work tree: the project state folder is
    /// excluded, so it is not a changed file.
    fn new() -> Repo {
        let home = TempHome::new();
        let project = home.project("demo");
        common::git::git_in(&project, &["init", "-q", "-b", INTEGRATION]);
        std::fs::write(
            moai_cli::state_root::path(&project, "project.yaml"),
            format!(
                "{{\"schema_version\":2,\"project_id\":\"demo\",\"work_flow\":{{\"flow\":\"m-flow\",\"integration_branch\":\"{INTEGRATION}\"}}}}\n"
            ),
        )
        .unwrap();
        let info = project.join(".git/info");
        std::fs::create_dir_all(&info).unwrap();
        std::fs::write(
            info.join("exclude"),
            format!("/{}/\n", moai_cli::PROJECT_STATE_DIR),
        )
        .unwrap();
        let repo = Repo { home, project };
        repo.commit("base");
        repo
    }

    fn git(&self, args: &[&str]) {
        common::git::git_in(&self.project, args);
    }

    fn rev(&self, name: &str) -> String {
        common::git::git(&self.project, &["rev-parse", name])
    }

    fn commit(&self, message: &str) {
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.project.join(name), text).unwrap();
    }

    fn set_ref(&self, name: &str, target: &str) {
        self.git(&["update-ref", name, target]);
    }

    /// Text added to the end of the repository's config file.
    fn append_config(&self, text: &str) {
        std::fs::OpenOptions::new()
            .append(true)
            .open(self.project.join(".git/config"))
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }

    /// `next` two commits ahead of the first commit, on which `ORIGIN` stays.
    fn two_ahead() -> Repo {
        let repo = Repo::new();
        repo.set_ref(ORIGIN, "HEAD");
        repo.commit("landing 1");
        repo.commit("landing 2");
        repo
    }

    /// The first line the render must write in the main checkout: `ab` follows the integration
    /// item and `dirty` rides it (each with its leading space, or empty). C-727: the main
    /// checkout grows no `🌳` item — its branch item is the integration item.
    fn line(&self, ab: &str, dirty: &str) -> String {
        let tip = common::git::git(
            &self.project,
            &["rev-parse", "--short=7", "refs/heads/next"],
        );
        format!("🧠 Opus | 🅱️ {INTEGRATION}(🏷️ {tip}){ab}{dirty}")
    }

    fn cache_file(&self, session: &str) -> PathBuf {
        self.home
            .path()
            .join("tmp")
            .join("moai-statusline")
            .join(format!("{session}.json"))
    }

    /// One plain render in the project folder: the first line. The exit code must be 0 and
    /// nothing may be written to stderr.
    fn render(&self, session: Option<&str>, now: i64) -> String {
        let mut stdin = serde_json::json!({
            "model": {"display_name": "Opus"},
            "workspace": {"current_dir": self.project, "project_dir": self.project},
        });
        if let Some(id) = session {
            stdin["session_id"] = id.into();
        }
        let tmp = self.home.path().join("tmp");
        std::fs::create_dir_all(&tmp).unwrap();
        let mut cmd = self.home.command(&[
            "statusline",
            "--render-budget-ms",
            "3600000",
            "--now-unix",
            &now.to_string(),
        ]);
        cmd.current_dir(&self.project)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("TMPDIR", &tmp)
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{stderr}");
        assert!(stderr.is_empty(), "{stderr}");
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .next()
            .unwrap_or("")
            .to_string()
    }

    fn first_line(&self) -> String {
        self.render(None, T)
    }
}

#[test]
fn ahead_only_shows_the_commits_the_upstream_does_not_have() {
    let repo = Repo::two_ahead();
    repo.git(&["checkout", "-q", "-b", "lane"]);
    assert_eq!(repo.first_line(), repo.line(" ↑2", ""));
}

#[test]
fn behind_only_shows_the_commits_only_the_upstream_has() {
    let repo = Repo::new();
    repo.git(&["checkout", "-q", "-b", "lane"]);
    repo.commit("remote work");
    repo.set_ref(ORIGIN, "HEAD");
    assert_eq!(repo.first_line(), repo.line(" ↓1", ""));
}

#[test]
fn ahead_and_behind_show_both_with_ahead_first() {
    let repo = Repo::new();
    repo.git(&["checkout", "-q", "-b", "lane"]);
    repo.commit("remote work");
    repo.set_ref(ORIGIN, "HEAD");
    repo.git(&["checkout", "-q", INTEGRATION]);
    repo.commit("landing 1");
    repo.commit("landing 2");
    repo.git(&["checkout", "-q", "lane"]);
    assert_eq!(repo.first_line(), repo.line(" ↑2 ↓1", ""));
}

/// A file both staged and changed again is one changed file.
#[test]
fn uncommitted_files_only_show_one_count_per_changed_file() {
    let repo = Repo::new();
    repo.write("tracked.txt", "one\n");
    repo.git(&["add", "tracked.txt"]);
    repo.commit("tracked");
    repo.set_ref(ORIGIN, "HEAD");
    repo.git(&["checkout", "-q", "-b", "lane"]);
    repo.write("tracked.txt", "two\n");
    repo.write("staged.txt", "one\n");
    repo.git(&["add", "staged.txt"]);
    repo.write("staged.txt", "two\n");
    repo.write("untracked.txt", "u\n");
    assert_eq!(repo.first_line(), repo.line(" ↑0 ↓0", " +3"));
}

/// A measured equal distance is a real zero the line names: `↑0 ↓0` distinguishes it from an
/// upstream the render could not measure (C-727).
#[test]
fn a_measured_equal_distance_shows_the_explicit_zero() {
    let repo = Repo::new();
    repo.set_ref(ORIGIN, "HEAD");
    repo.git(&["checkout", "-q", "-b", "lane"]);
    assert_eq!(repo.first_line(), repo.line(" ↑0 ↓0", ""));
}

/// No upstream setting and no `origin` ref of the integration branch: no count and no error.
#[test]
fn no_upstream_writes_no_count_and_no_error() {
    let repo = Repo::new();
    repo.git(&["checkout", "-q", "-b", "lane"]);
    repo.git(&["checkout", "-q", INTEGRATION]);
    repo.commit("landing 1");
    repo.git(&["checkout", "-q", "lane"]);
    assert_eq!(repo.first_line(), repo.line("", ""));
}

#[test]
fn the_integration_branch_itself_shows_its_counts_and_the_changed_files() {
    let repo = Repo::two_ahead();
    repo.write("untracked.txt", "u\n");
    assert_eq!(repo.first_line(), repo.line(" ↑2", " +1"));
}

/// The leader's window: a detached `HEAD` has no checked-out item and so no `+N`; the
/// integration counts stay, and the dirty count rides the integration item (C-727: the main
/// checkout's dirty count has no `🌳` item to sit on).
#[test]
fn a_detached_head_keeps_the_integration_counts_and_the_dirty_count_rides_the_item() {
    let repo = Repo::two_ahead();
    repo.git(&["checkout", "-q", "--detach", "HEAD~1"]);
    repo.write("untracked.txt", "u\n");
    let line = repo.first_line();
    assert!(line.ends_with(") ↑2 +1"), "{line}");
    assert!(!line.contains('🌳'), "{line}");
}

/// A configured upstream wins over `origin/<integration>`, in any spelling git reads: another
/// letter case of the section and the keys, quotes, comments and a later value of the same key.
/// A section of another letter case of the branch name is another branch.
#[test]
fn the_configured_upstream_comes_before_origin() {
    let repo = Repo::two_ahead();
    repo.set_ref("refs/remotes/origin/next", "HEAD~1");
    repo.set_ref("refs/remotes/fork/trunk", "HEAD~2");
    repo.set_ref("refs/remotes/other/trunk", "HEAD");
    repo.git(&["checkout", "-q", "-b", "lane"]);
    assert_eq!(repo.first_line(), repo.line(" ↑1", ""), "origin");
    repo.append_config(concat!(
        "[Branch \"next\"]\n",
        "\tremote = other\n",
        "\tRemote = \"fork\"  # a comment\n",
        "\tmerge=refs/heads/trunk ; a comment\n",
        "[branch \"Next\"]\n",
        "\tremote = other\n",
    ));
    assert_eq!(repo.first_line(), repo.line(" ↑2", ""), "fork");
}

/// This repository's config holds many branch sections; the file is far over the size of a ref.
#[test]
fn a_large_config_file_is_still_read() {
    let repo = Repo::two_ahead();
    repo.set_ref("refs/remotes/origin/next", "HEAD~1");
    repo.set_ref("refs/remotes/fork/next", "HEAD~2");
    for i in 0..600 {
        repo.append_config(&format!(
            "[branch \"spec/lane-{i}\"]\n\tremote = origin\n\tmerge = refs/heads/spec/lane-{i}\n"
        ));
    }
    repo.append_config("[branch \"next\"]\n\tremote = fork\n\tmerge = refs/heads/next\n");
    assert!(
        std::fs::metadata(repo.project.join(".git/config"))
            .unwrap()
            .len()
            > 32 * 1024
    );
    assert_eq!(repo.first_line(), repo.line(" ↑2", ""));
}

/// A remote of `.` names a local branch.
#[test]
fn a_local_branch_can_be_the_upstream() {
    let repo = Repo::two_ahead();
    repo.set_ref("refs/heads/release", "HEAD~2");
    repo.set_ref("refs/remotes/origin/next", "HEAD");
    repo.append_config("[branch \"next\"]\n\tremote = .\n\tmerge = refs/heads/release\n");
    assert_eq!(repo.first_line(), repo.line(" ↑2", ""));
}

/// A configured upstream whose ref does not exist falls back to `origin/<integration>`.
#[test]
fn a_configured_upstream_without_a_ref_falls_back_to_origin() {
    let repo = Repo::two_ahead();
    repo.set_ref("refs/remotes/origin/next", "HEAD~1");
    repo.append_config("[branch \"next\"]\n\tremote = gone\n\tmerge = refs/heads/next\n");
    assert_eq!(repo.first_line(), repo.line(" ↑1", ""));
}

/// A configured name that would leave the ref folders is not followed: the file it points at
/// (`.git/evil`, two commits back) is never read, and `origin/<integration>` answers instead.
#[test]
fn a_configured_upstream_never_leaves_the_ref_folders() {
    for section in [
        "\tremote = origin\n\tmerge = refs/heads/../../../evil\n",
        "\tremote = ../..\n\tmerge = refs/heads/evil\n",
        "\tremote = .\n\tmerge = refs/heads/../../evil\n",
    ] {
        let repo = Repo::two_ahead();
        let back = repo.rev("HEAD~2");
        repo.set_ref("refs/remotes/origin/next", "HEAD~1");
        std::fs::write(repo.project.join(".git/evil"), format!("{back}\n")).unwrap();
        repo.append_config(&format!("[branch \"next\"]\n{section}"));
        assert_eq!(repo.first_line(), repo.line(" ↑1", ""), "{section:?}");
    }
}

/// The remote tracking ref only in `packed-refs` is the same upstream.
#[test]
fn a_packed_upstream_ref_is_read() {
    let repo = Repo::two_ahead();
    repo.git(&["pack-refs", "--all", "--prune"]);
    assert!(!repo.project.join(".git").join(ORIGIN).exists());
    assert_eq!(repo.first_line(), repo.line(" ↑2", ""));
}

/// The numbers come from the local refs alone: the remote names a place that does not exist, and
/// nothing is fetched.
#[test]
fn the_upstream_counts_need_no_remote() {
    let repo = Repo::two_ahead();
    repo.git(&["config", "remote.origin.url", "/nonexistent/nowhere.git"]);
    repo.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.git(&["config", "branch.next.remote", "origin"]);
    repo.git(&["config", "branch.next.merge", "refs/heads/next"]);
    let before = repo.rev(ORIGIN);
    assert_eq!(repo.first_line(), repo.line(" ↑2", ""));
    assert!(!repo.project.join(".git/FETCH_HEAD").exists(), "no fetch");
    assert_eq!(repo.rev(ORIGIN), before);
}

/// A fetch moves the upstream ref and nothing else; the next render sees it, within the age of
/// the session cache.
#[test]
fn a_moved_upstream_ref_is_another_cache_key() {
    let repo = Repo::two_ahead();
    assert_eq!(repo.render(Some("s-moved"), T), repo.line(" ↑2", ""));
    repo.set_ref(ORIGIN, "HEAD");
    assert_eq!(repo.render(Some("s-moved"), T + 1), repo.line(" ↑0 ↓0", ""));
}

/// A cache record written before the upstream was part of the key is not trusted: its numbers
/// meant something else.
#[test]
fn a_cache_record_without_the_upstream_is_not_used() {
    let repo = Repo::two_ahead();
    let want = repo.line(" ↑2", "");
    assert_eq!(repo.render(Some("s-old"), T), want);
    let file = repo.cache_file("s-old");
    let mut record: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert!(
        record.as_object_mut().unwrap().remove("upstream").is_some(),
        "the upstream commit is part of the record: {record}"
    );
    record["counts"]["ahead"] = 99.into();
    std::fs::write(&file, record.to_string()).unwrap();
    assert_eq!(repo.render(Some("s-old"), T + 1), want);
}
