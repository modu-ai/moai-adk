//! `moai card ci-check --rehearsal` (SPEC-20261217-release-rehearsal REQ-13, REQ-14, REQ-24,
//! REQ-25): HEAD is pushed to `candidate/release-dry-<head12>`, the run of
//! `release-rehearsal.yml` is waited for, the result of every job is read into
//! `target/rehearsal-<head12>/`, and the branch is deleted when the run ends.
//!
//! A throwaway repository and HOME, a local bare repository standing in for GitHub (a git wrapper
//! maps the github.com address to it) and a stand-in `gh` that answers the run list, the busy-run
//! lists and the jobs from files the test writes. The real HOME, the network and the real remote
//! are never used. Waits that end by their startup window or their timeout run on the debug
//! build's fast clock (`MOAI_TEST_REHEARSAL_CLOCK`), so no test sleeps.
#![cfg(unix)]

// check-affected: when-changed src/card/ci_check/rehearsal.rs
use crate::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
pub(crate) const WORKFLOW: &str = ".github/workflows/release-rehearsal.yml";
const GITHUB: &str = "https://github.com/o/r.git";
pub(crate) const ZEROS: &str = "0000000000000000000000000000000000000000";
pub(crate) const FAST: (&str, &str) = ("MOAI_TEST_REHEARSAL_CLOCK", "1");

/// The jobs a complete green rehearsal run holds (mode `full`, no tip): the names the job list of
/// GitHub shows for the called workflows.
const GREEN: [&str; 14] = [
    "rehearsal / plan",
    "rehearsal / check / linux-x86_64 / test",
    "rehearsal / check / macos-arm64 / test",
    "rehearsal / check / windows-x86_64 / test",
    "rehearsal / build / build / linux-x86_64",
    "rehearsal / build / glibc ceiling / linux-x86_64",
    "rehearsal / build / baseline container / linux-x86_64",
    "rehearsal / build / binary version / linux-x86_64",
    "rehearsal / build / v3 archive / linux-x86_64",
    "rehearsal / build / installer archive / linux-x86_64",
    "rehearsal / build / v3 checksums",
    "rehearsal / build / build set",
    "rehearsal / docs-site",
    "rehearsal",
];

pub(crate) fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

pub(crate) fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = common::git::command()
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {:?}", out.stderr);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub(crate) fn text(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(out)))
}

pub(crate) fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

pub(crate) fn refusal(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"].as_str().unwrap().to_string()
}

/// Where the origin of the fixture points.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Remote {
    /// A github.com address that the git wrapper maps to the local bare repository.
    Github,
    /// The bare repository's own path: a remote that is no GitHub.
    Plain,
}

pub(crate) struct World {
    pub(crate) home: TempHome,
    pub(crate) project: PathBuf,
    /// The stand-in `gh`'s folder: the answers it gives and the log of what it was asked.
    pub(crate) dir: PathBuf,
    pub(crate) bare: PathBuf,
}

/// A lane that holds C-1 with one commit and, when `workflow` is set, the rehearsal workflow
/// file committed. Every list the stand-in `gh` answers starts empty: no busy run, no run of the
/// head, no job.
pub(crate) fn world(workflow: bool, remote: Remote) -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    if workflow {
        let file = project.join(WORKFLOW);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "name: release rehearsal\n").unwrap();
    }
    git_in(&project, &["add", "-A"]);
    git_in(&project, &["commit", "-q", "-m", "first"]);
    let cfg = moai_cli::state_root::path(&project, "project.yaml");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(
        &cfg,
        "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
         \"tools\": [\"rust\"], \"development_methods\": [\"tdd\"], \"hosts\": [\"claude\"], \
         \"work_flow\": {\"flow\": \"next-flow\", \"integration_branch\": \"main\"}}",
    )
    .unwrap();
    let dir = home.path().join("gate");
    fs::create_dir_all(&dir).unwrap();
    let bare = dir.join("remote.git");
    let init = common::git::command()
        .args(["init", "--bare", "-q"])
        .arg(&bare)
        .output()
        .unwrap();
    assert!(init.status.success(), "{init:?}");
    // Every update the bare repository receives is logged; a marker file makes it refuse.
    executable(
        &bare.join("hooks/pre-receive"),
        &format!(
            "#!/bin/sh\nwhile read old new ref; do\n  echo \"$old $new $ref\" >> '{d}/receive.log'\n  if [ \"$new\" != {z} ] && [ -e '{d}/reject-push' ]; then exit 1; fi\ndone\nexit 0\n",
            d = dir.display(),
            z = ZEROS
        ),
    );
    match remote {
        Remote::Github => {
            git_in(&project, &["remote", "add", "origin", GITHUB]);
            let real = common::git::git_executable();
            let wrapper = dir.join("git");
            executable(
                &wrapper,
                &format!(
                    "#!/bin/sh\ncase \"$*\" in\n  *\"remote get-url origin\"*) echo '{GITHUB}'; exit 0;;\nesac\nexec '{real}' -c 'url.{b}.insteadOf={GITHUB}' \"$@\"\n",
                    real = real.display(),
                    b = bare.display()
                ),
            );
        }
        Remote::Plain => {
            git_in(
                &project,
                &["remote", "add", "origin", bare.to_str().unwrap()],
            );
        }
    }
    // The stand-in `gh`: the last argument is the URL; each URL kind answers from its own file,
    // and a missing file answers 404.
    executable(
        &dir.join("gh"),
        &format!(
            "#!/bin/sh\nD='{d}'\necho \"$*\" >> \"$D/gh.log\"\nfor a; do url=$a; done\ncase \"$url\" in\n  *status=queued*) f=\"$D/busy-queued.json\" ;;\n  *status=in_progress*) f=\"$D/busy-in_progress.json\" ;;\n  */jobs*) f=\"$D/jobs.json\" ;;\n  *'/actions/runs?head_sha='*) f=\"$D/runs.json\" ;;\n  *) f='' ;;\nesac\nif [ -n \"$f\" ] && [ -f \"$f\" ]; then\n  printf 'HTTP/2.0 200 OK\\r\\nx-ratelimit-limit: 5000\\r\\nx-ratelimit-remaining: 4999\\r\\n\\r\\n'\n  cat \"$f\"\nelse\n  printf 'HTTP/2.0 404 Not Found\\r\\n\\r\\n{{}}'\n  exit 1\nfi\n",
            d = dir.display()
        ),
    );
    let w = World {
        home,
        project,
        dir,
        bare,
    };
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "rehearsed", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let out = w.card(Some(&sid(1)), &["ready", "C-1"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let out = w.card(
        Some(&sid(1)),
        &[
            "take",
            "C-1",
            "--scope",
            "a.txt",
            "--worktree",
            w.project.to_str().unwrap(),
            "--branch",
            "rehearsal-fixture",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    w.answer("busy-queued", &json!({"workflow_runs": []}));
    w.answer("busy-in_progress", &json!({"workflow_runs": []}));
    w
}

impl World {
    pub(crate) fn run(
        &self,
        session: Option<&str>,
        extra: &[(&str, &str)],
        args: &[&str],
    ) -> Output {
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        for (name, value) in extra {
            cmd.env(name, value);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    pub(crate) fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(session, &[], &all)
    }

    pub(crate) fn lane(&self, name: &str, session: &str, mode: &str) {
        let out = self.run(
            Some(session),
            &[],
            &[
                "session-register",
                self.project.to_str().unwrap(),
                "--name",
                name,
                "--mode",
                mode,
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    /// The file the stand-in `gh` answers `name` from.
    pub(crate) fn answer(&self, name: &str, body: &Value) {
        fs::write(self.dir.join(format!("{name}.json")), body.to_string()).unwrap();
    }

    /// The run of the head that has ended as `conclusion`, and the jobs it holds as
    /// `(name, conclusion)`.
    pub(crate) fn finished(&self, conclusion: &str, jobs: &[(&str, &str)]) {
        self.answer(
            "runs",
            &json!({"workflow_runs": [{
                "id": 7700, "name": "release rehearsal", "path": WORKFLOW,
                "status": "completed", "conclusion": conclusion,
            }]}),
        );
        let list: Vec<Value> = jobs
            .iter()
            .map(
                |(name, result)| json!({"name": name, "status": "completed", "conclusion": result}),
            )
            .collect();
        self.answer("jobs", &json!({"total_count": list.len(), "jobs": list}));
    }

    pub(crate) fn green(&self) {
        let jobs: Vec<(&str, &str)> = GREEN
            .iter()
            .map(|n| {
                (
                    *n,
                    if n.ends_with("docs-site") {
                        "skipped"
                    } else {
                        "success"
                    },
                )
            })
            .collect();
        self.finished("success", &jobs);
    }

    pub(crate) fn rehearse(&self, extra: &[(&str, &str)], args: &[&str]) -> Output {
        let gh = self.dir.join("gh");
        let git = self.dir.join("git");
        let mut env: Vec<(&str, &str)> = vec![("MOAI_FORGE_GH_BIN", gh.to_str().unwrap())];
        if git.exists() {
            env.push(("MOAI_GIT_BIN", git.to_str().unwrap()));
        }
        env.extend_from_slice(extra);
        let mut all = vec![
            "card",
            "ci-check",
            "C-1",
            "--generation",
            "1",
            "--rehearsal",
        ];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(Some(&sid(1)), &env, &all)
    }

    pub(crate) fn head(&self) -> String {
        git_out(&self.project, &["rev-parse", "HEAD"])
    }

    /// The updates the bare repository received, one `<old> <new> <ref>` line each.
    pub(crate) fn received(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("receive.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    pub(crate) fn folder(&self, head: &str) -> PathBuf {
        self.project
            .join(format!("target/rehearsal-{}", &head[..12]))
    }

    pub(crate) fn asked(&self) -> String {
        fs::read_to_string(self.dir.join("gh.log")).unwrap_or_default()
    }

    /// Nothing was pushed, no result file was written and no local check ran.
    pub(crate) fn assert_no_answer(&self, head: &str) {
        assert!(self.received().is_empty(), "{:?}", self.received());
        assert!(!self.folder(head).join("summary.txt").exists());
        assert!(
            !self
                .project
                .join(format!("target/check-affected-{}", &head[..12]))
                .exists(),
            "no local substitute runs"
        );
        assert_eq!(
            git_out(&self.bare, &["branch", "--list", "candidate/*"]),
            ""
        );
    }
}

#[test]
fn a_green_run_is_pass_its_files_are_written_and_the_branch_is_deleted() {
    let w = world(true, Remote::Github);
    w.green();
    let head = w.head();
    let out = w.rehearse(&[], &[]);
    let r = result(&out);
    let branch = format!("candidate/release-dry-{}", &head[..12]);
    assert_eq!(r["branch"], json!(branch), "{r}");
    assert_eq!(r["result"], json!("PASS"), "{r}");
    assert_eq!(r["run_id"], json!(7700), "{r}");
    assert_eq!(
        r["ready_line"],
        json!(format!("rehearsal: 7700 head={head} PASS")),
        "{r}"
    );
    assert_eq!(r["pushed"], json!(true), "{r}");
    assert_eq!(r["branch_deleted"], json!(true), "{r}");
    let summary = fs::read_to_string(w.folder(&head).join("summary.txt")).unwrap();
    assert_eq!(
        summary,
        format!("rehearsal run=7700 head={head} conclusion=success result=PASS problems=none\n")
    );
    let jobs = fs::read_to_string(w.folder(&head).join("jobs.txt")).unwrap();
    assert_eq!(jobs.lines().count(), GREEN.len(), "{jobs}");
    assert!(jobs.contains("success\trehearsal / plan\n"), "{jobs}");
    assert!(jobs.contains("skipped\trehearsal / docs-site\n"), "{jobs}");
    // One push and one delete of the branch, and the branch is gone from the remote.
    let ref_name = format!("refs/heads/{branch}");
    let updates: Vec<String> = w
        .received()
        .into_iter()
        .filter(|l| l.ends_with(&ref_name))
        .collect();
    assert_eq!(updates.len(), 2, "{updates:?}");
    assert!(updates[0].contains(&head), "{updates:?}");
    assert!(updates[1].contains(&format!(" {ZEROS} ")), "{updates:?}");
    assert_eq!(git_out(&w.bare, &["branch", "--list", "candidate/*"]), "");
    // The busy lists were read before the run was waited for.
    let asked = w.asked();
    let first = |needle: &str| {
        asked
            .find(needle)
            .unwrap_or_else(|| panic!("{needle}: {asked}"))
    };
    assert!(first("status=queued") < first("head_sha="), "{asked}");
    assert!(first("status=in_progress") < first("head_sha="), "{asked}");
    // The local receipt flow is untouched.
    assert!(!w
        .project
        .join(format!("target/check-affected-{}", &head[..12]))
        .exists());
}

#[test]
fn a_red_run_is_fail_with_its_failing_job_named_and_the_branch_still_goes() {
    let w = world(true, Remote::Github);
    let jobs: Vec<(&str, &str)> = GREEN
        .iter()
        .map(|n| {
            let result = match *n {
                "rehearsal / docs-site" => "skipped",
                "rehearsal / build / glibc ceiling / linux-x86_64" => "failure",
                "rehearsal" => "failure",
                _ => "success",
            };
            (*n, result)
        })
        .collect();
    w.finished("failure", &jobs);
    let head = w.head();
    let out = w.rehearse(&[], &[]);
    let message = refusal(&out);
    assert!(
        message.starts_with(&format!("rehearsal: 7700 head={head} FAIL")),
        "{message}"
    );
    assert!(message.contains("glibc ceiling"), "{message}");
    let summary = fs::read_to_string(w.folder(&head).join("summary.txt")).unwrap();
    assert!(summary.contains("result=FAIL"), "{summary}");
    assert!(
        summary.contains("rehearsal / build / glibc ceiling"),
        "{summary}"
    );
    assert_eq!(git_out(&w.bare, &["branch", "--list", "candidate/*"]), "");
}

#[test]
fn a_green_conclusion_with_a_missing_job_is_not_a_pass() {
    let w = world(true, Remote::Github);
    let jobs: Vec<(&str, &str)> = GREEN
        .iter()
        .filter(|n| !n.contains("baseline container"))
        .map(|n| {
            (
                *n,
                if n.ends_with("docs-site") {
                    "skipped"
                } else {
                    "success"
                },
            )
        })
        .collect();
    w.finished("success", &jobs);
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.contains("FAIL"), "{message}");
    assert!(message.contains("baseline container"), "{message}");
    let summary = fs::read_to_string(w.folder(&head).join("summary.txt")).unwrap();
    assert!(summary.contains("result=FAIL"), "{summary}");
}

#[test]
fn a_skipped_or_cancelled_job_is_not_a_pass() {
    for result in ["skipped", "cancelled", "timed_out"] {
        let w = world(true, Remote::Github);
        let jobs: Vec<(&str, &str)> = GREEN
            .iter()
            .map(|n| {
                let r = match *n {
                    "rehearsal / docs-site" => "skipped",
                    "rehearsal / check / macos-arm64 / test" => result,
                    _ => "success",
                };
                (*n, r)
            })
            .collect();
        w.finished("success", &jobs);
        let message = refusal(&w.rehearse(&[], &[]));
        assert!(message.contains("FAIL"), "{result}: {message}");
        assert!(
            message.contains(&format!("macos-arm64 / test: {result}")),
            "{result}: {message}"
        );
    }
}

#[test]
fn every_unanswered_case_prints_unknown_pushes_what_it_must_not_and_runs_no_local_check() {
    // The workflow file is not in the tree: nothing is pushed.
    let w = world(false, Remote::Github);
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    assert!(message.contains("release-rehearsal.yml"), "{message}");
    w.assert_no_answer(&head);

    // The origin is no github.com remote: nothing is pushed.
    let w = world(true, Remote::Plain);
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    assert!(message.contains("github.com"), "{message}");
    w.assert_no_answer(&head);

    // The push is refused by the remote: the branch is not on it.
    let w = world(true, Remote::Github);
    fs::write(w.dir.join("reject-push"), "").unwrap();
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    assert!(message.contains("was refused"), "{message}");
    assert!(!w.folder(&head).join("summary.txt").exists());
    assert_eq!(git_out(&w.bare, &["branch", "--list", "candidate/*"]), "");
}

#[test]
fn a_run_that_never_appears_or_never_ends_is_unknown_and_the_branch_is_deleted() {
    // No run of the head appears inside the startup window.
    let w = world(true, Remote::Github);
    w.answer("runs", &json!({"workflow_runs": []}));
    let head = w.head();
    let message = refusal(&w.rehearse(&[FAST], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    assert!(message.contains("no workflow run"), "{message}");
    assert!(!w.folder(&head).join("summary.txt").exists());
    assert_eq!(git_out(&w.bare, &["branch", "--list", "candidate/*"]), "");
    assert_eq!(w.received().len(), 2, "one push and one delete");

    // The run is there but does not end inside the timeout.
    let w = world(true, Remote::Github);
    w.answer(
        "runs",
        &json!({"workflow_runs": [{
            "id": 7700, "name": "release rehearsal", "path": WORKFLOW,
            "status": "in_progress", "conclusion": null,
        }]}),
    );
    let head = w.head();
    let message = refusal(&w.rehearse(&[FAST], &["--timeout", "1"]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    assert!(message.contains("did not end"), "{message}");
    assert!(!w.folder(&head).join("summary.txt").exists());
    assert_eq!(git_out(&w.bare, &["branch", "--list", "candidate/*"]), "");
    assert!(
        !w.project
            .join(format!("target/check-affected-{}", &head[..12]))
            .exists(),
        "no local substitute runs"
    );
}

#[test]
fn a_run_list_that_cannot_be_reached_is_unknown() {
    // The run list answers 404 three times in a row: the run source counts as unreachable.
    let w = world(true, Remote::Github);
    let head = w.head();
    let message = refusal(&w.rehearse(&[FAST], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    assert!(!w.folder(&head).join("summary.txt").exists());
    assert_eq!(git_out(&w.bare, &["branch", "--list", "candidate/*"]), "");
}

#[test]
fn jobs_that_cannot_be_read_are_unknown_never_a_pass() {
    let w = world(true, Remote::Github);
    w.green();
    fs::remove_file(w.dir.join("jobs.json")).unwrap();
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    assert!(message.contains("7700"), "{message}");
    assert!(!w.folder(&head).join("summary.txt").exists());
    assert_eq!(git_out(&w.bare, &["branch", "--list", "candidate/*"]), "");

    // A job list cut short of its own count is not judged either.
    let w = world(true, Remote::Github);
    w.green();
    w.answer(
        "jobs",
        &json!({"total_count": 200, "jobs": [
            {"name": "rehearsal / plan", "status": "completed", "conclusion": "success"}
        ]}),
    );
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
}

#[test]
fn the_rehearsal_runs_whatever_the_card_check_setting_is_and_refuses_the_os_option_with_it() {
    let w = world(true, Remote::Github);
    w.green();
    // `work_flow.card_check` is absent in this profile; the rehearsal is evidence and needs none.
    let r = result(&w.rehearse(&[], &[]));
    assert_eq!(r["result"], json!("PASS"), "{r}");
    // `--os` and `--rehearsal` are two different runs: a usage error before anything is read.
    let out = w.rehearse(&[], &["--os", "win"]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
}

#[test]
fn only_a_lane_that_holds_the_card_may_rehearse() {
    let w = world(true, Remote::Github);
    w.green();
    let head = w.head();
    // A session the registry knows no lane for is refused before anything is pushed.
    let gh = w.dir.join("gh");
    let out = w.run(
        Some(&sid(9)),
        &[("MOAI_FORGE_GH_BIN", gh.to_str().unwrap())],
        &[
            "card",
            "ci-check",
            "C-1",
            "--generation",
            "1",
            "--rehearsal",
            "--project",
            w.project.to_str().unwrap(),
        ],
    );
    let message = refusal(&out);
    assert!(message.contains("lane"), "{message}");
    w.assert_no_answer(&head);
}
