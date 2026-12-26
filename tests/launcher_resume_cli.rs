//! C-745: `moai cc|glm` gains `-r/--resume [<id>]` and `-c/--continue`. A resume passes
//! `--resume [<id>]` to the host with the same permission mode, model, effort and key helper
//! as a new launch and keeps the session name; `--continue` passes `--continue`; giving both
//! is refused; `--dry-run` shows the composed command line. A stand-in claude records the
//! argv of a real launch (temporary HOME, synthetic project only).
#![cfg(unix)]
mod common;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn project() -> &'static Path {
    static PROJECT: OnceLock<tempfile::TempDir> = OnceLock::new();
    PROJECT
        .get_or_init(|| {
            let p = tempfile::Builder::new()
                .prefix("launcher-resume-project-")
                .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
                .unwrap();
            let init = common::git::command()
                .args(["init", "-q"])
                .current_dir(p.path())
                .status()
                .unwrap();
            assert!(init.success());
            p
        })
        .path()
}

/// A stand-in claude that appends its argv to a log file and exits 0; the launcher resolves
/// the host binary as `claude`, so the stand-in wins through `PATH`.
fn stand_in(dir: &Path) -> PathBuf {
    let at = dir.join("claude");
    let log = dir.join("argv.log");
    fs::write(
        &at,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >> {}\nexit 0\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
    at
}

fn bin(home: &Path, stand_in_dir: &Path) -> Command {
    let mut cmd = Command::new(crate::common::MOAI_BIN);
    cmd.current_dir(project())
        .env("HOME", home)
        .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
        .env(
            "PATH",
            format!(
                "{}:{}",
                stand_in_dir.display(),
                std::env::var("PATH").unwrap()
            ),
        );
    cmd
}

/// The synthetic glm key of the test environment: `glm` verifies a key before it composes
/// anything, and the launcher never prints or stores the value.
const TEST_TOKEN: &str = "moai-test-token-not-real";

fn dry_run(home: &Path, args: &[&str]) -> Value {
    let out = Command::new(crate::common::MOAI_BIN)
        .current_dir(project())
        .env("HOME", home)
        .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
        .args(args)
        .output()
        .expect("moai runs");
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("no json: {}", String::from_utf8_lossy(&out.stderr)));
    v
}

fn argv_of(v: &Value) -> Vec<String> {
    v["argv"]
        .as_array()
        .expect("argv array")
        .iter()
        .map(|s| s.as_str().unwrap_or("").to_string())
        .collect()
}

/// A lane resumed by id keeps the lane shape — bypass, model, effort — and hands the host
/// `--resume <id>`; the first input `/moai agent` is not sent to a resumed conversation.
#[test]
fn a_lane_resume_with_an_id_passes_resume_and_skips_the_first_input() {
    let home = tempfile::TempDir::new().unwrap();
    let v = dry_run(
        home.path(),
        &[
            "glm",
            "-a",
            "--name",
            "agent-resume",
            "-r",
            "sess-123",
            "--dry-run",
        ],
    );
    let argv = argv_of(&v);
    assert!(argv.contains(&"--resume".to_string()), "{v}");
    let at = argv.iter().position(|a| a == "--resume").unwrap();
    assert_eq!(argv[at + 1], "sess-123", "the id follows --resume: {v}");
    assert!(
        argv.contains(&"--dangerously-skip-permissions".to_string()),
        "{v}"
    );
    assert!(argv.contains(&"--model".to_string()), "{v}");
    assert!(
        !argv.iter().any(|a| a == "/moai agent"),
        "no first input to a resumed conversation: {v}"
    );
    assert_eq!(v["name"], json!("agent-resume"), "{v}");
}

/// A bare `--resume` opens the host's session picker: the flag goes through with no id.
#[test]
fn a_bare_resume_opens_the_host_picker() {
    let home = tempfile::TempDir::new().unwrap();
    let v = dry_run(home.path(), &["cc", "--resume", "--dry-run"]);
    let argv = argv_of(&v);
    let count = argv.iter().filter(|a| *a == "--resume").count();
    assert_eq!(count, 1, "the picker flag has no id argument: {v}");
    assert!(
        !argv.contains(&"--continue".to_string()),
        "resume does not add --continue: {v}"
    );
}

/// A leader resumed by id keeps the leader shape and its session name.
#[test]
fn a_leader_resume_keeps_the_leader_name_and_bypass() {
    let home = tempfile::TempDir::new().unwrap();
    // An explicit `--name` beside `-l` is held the same way (D-3); the test's own name keeps it
    // free of the live leader session this machine runs.
    let v = dry_run(
        home.path(),
        &[
            "cc",
            "-l",
            "--name",
            "leader-test-resume",
            "-r",
            "sess-abc",
            "--dry-run",
        ],
    );
    let argv = argv_of(&v);
    assert!(
        argv.contains(&"--resume".to_string()) && argv.contains(&"sess-abc".to_string()),
        "{v}"
    );
    assert!(
        argv.contains(&"--dangerously-skip-permissions".to_string()),
        "{v}"
    );
    assert_eq!(v["name"], json!("leader-test-resume"), "{v}");
}

/// `--continue` passes `--continue` through.
#[test]
fn a_continue_passes_continue_to_the_host() {
    let home = tempfile::TempDir::new().unwrap();
    let v = dry_run(home.path(), &["cc", "--continue", "--dry-run"]);
    assert!(
        argv_of(&v).contains(&"--continue".to_string()),
        "{}",
        serde_json::to_string_pretty(&v).unwrap()
    );
}

/// `--resume` and `--continue` together are refused before anything starts.
#[test]
fn resume_and_continue_together_are_refused() {
    let home = tempfile::TempDir::new().unwrap();
    let out = Command::new(crate::common::MOAI_BIN)
        .current_dir(project())
        .env("HOME", home.path())
        .args(["cc", "-r", "sess-1", "--continue"])
        .output()
        .expect("moai runs");
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.contains("--resume") && text.contains("--continue"),
        "the refusal names both flags: {text}"
    );
}

/// A real launch through a stand-in claude records `--resume <id>` on the host command line.
#[test]
fn a_real_launch_records_the_resume_flag_in_the_host_argv() {
    let home = tempfile::TempDir::new().unwrap();
    let stand_in_dir = tempfile::TempDir::new().unwrap();
    stand_in(stand_in_dir.path());
    let status = bin(home.path(), stand_in_dir.path())
        .args(["glm", "-a", "--name", "agent-resume", "-r", "sess-live"])
        .status()
        .expect("moai runs");
    assert!(status.success());
    let log = fs::read_to_string(stand_in_dir.path().join("argv.log")).unwrap();
    assert!(log.contains("--resume"), "{log}");
    assert!(log.contains("sess-live"), "{log}");
}

/// A roleless resume is a plain launch of this folder: it lands in the host's own mode (the
/// `cc` default is auto), never in the role bypass — the role flags key the bypass, not the
/// resume mode (a bypass through `-r` alone would be a permission escalation).
#[test]
fn a_roleless_resume_stays_in_the_hosts_own_mode() {
    let home = tempfile::TempDir::new().unwrap();
    let by_id = dry_run(home.path(), &["cc", "-r", "sess-9", "--dry-run"]);
    let argv = argv_of(&by_id);
    assert!(
        argv.contains(&"--permission-mode".to_string()) && argv.contains(&"auto".to_string()),
        "the cc default stays auto: {by_id}"
    );
    assert!(
        !argv.contains(&"--dangerously-skip-permissions".to_string()),
        "no role bypass without a role flag: {by_id}"
    );
    let continued = dry_run(home.path(), &["cc", "--continue", "--dry-run"]);
    let argv = argv_of(&continued);
    assert!(
        argv.contains(&"--permission-mode".to_string())
            && !argv.contains(&"--dangerously-skip-permissions".to_string()),
        "--continue is a plain launch too: {continued}"
    );
}

/// The resume id names a session, never a flag: a value that starts with `-` is refused.
#[test]
fn a_resume_id_cannot_start_with_a_dash() {
    let home = tempfile::TempDir::new().unwrap();
    let out = Command::new(crate::common::MOAI_BIN)
        .current_dir(project())
        .env("HOME", home.path())
        .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
        .args(["cc", "--resume=--continue"])
        .output()
        .expect("moai runs");
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.contains("cannot start with") || !text.contains("--continue"),
        "the flag-shaped id is refused, not passed through: {text}"
    );
}

/// The saved models of the test HOME: the agent and leader rows of `claude`, each a supported
/// id of the support table.
fn write_saved_rows(home: &Path) {
    let config = home.join(".moai/config");
    fs::create_dir_all(&config).unwrap();
    // `user_launcher` returns the value of the `launcher` key, so the models live under it.
    // The agent row carries values the roleless defaults cannot produce, so this test also
    // proves the saved row was read at all.
    fs::write(
        config.join("launcher.yaml"),
        r#"{"launcher":{"models":{"claude":{"agent":{"model":"claude-haiku-5-5","effort":"xhigh"},"leader":{"model":"claude-opus-5-5","effort":"max"}}}}}"#,
    )
    .unwrap();
}

/// The `--model` and `--effort` values of a dry run.
fn model_and_effort(v: &Value) -> (String, String) {
    let argv = argv_of(v);
    let after = |flag: &str| {
        let at = argv
            .iter()
            .position(|a| a == flag)
            .unwrap_or_else(|| panic!("no {flag}: {v}"));
        argv[at + 1].clone()
    };
    (after("--model"), after("--effort"))
}

/// A resumed `-a -r` takes the model and effort a new `moai cc -a` takes: the saved agent row
/// (the review finding F1: it must not fall back to the roleless defaults).
#[test]
fn a_lane_resume_takes_the_model_and_effort_of_a_new_lane_launch() {
    let home = tempfile::TempDir::new().unwrap();
    write_saved_rows(home.path());
    let base = ["cc", "-a", "--name", "agent-resume", "--dry-run"];
    let new = dry_run(home.path(), &base);
    let resumed = dry_run(home.path(), &[&base[..], &["-r", "sess-123"]].concat());
    let saved = ("claude-haiku-5-5".to_string(), "xhigh".to_string());
    assert_eq!(model_and_effort(&new), saved, "{new}");
    assert_eq!(model_and_effort(&resumed), saved, "{resumed}");
    assert!(
        !resumed["notes"].to_string().contains("no role"),
        "a resumed lane session is not reported as roleless: {resumed}"
    );
}

/// A resumed `-l -r` takes the model and effort a new `moai cc -l` takes: the saved `leader`
/// row (SPEC-20261215-config-models D-1 and D-3, criterion 1: the `-l` and roleless launches
/// read the leader row; this replaces the retire rule that had `-l` keep the flat entry or the
/// host default).
#[test]
fn a_leader_resume_takes_the_model_and_effort_of_a_new_leader_launch() {
    let home = tempfile::TempDir::new().unwrap();
    write_saved_rows(home.path());
    let base = ["cc", "-l", "--name", "leader-test-resume", "--dry-run"];
    let new = dry_run(home.path(), &base);
    let resumed = dry_run(home.path(), &[&base[..], &["-r", "sess-abc"]].concat());
    let saved = ("claude-opus-5-5".to_string(), "max".to_string());
    assert_eq!(model_and_effort(&new), saved, "{new}");
    assert_eq!(model_and_effort(&resumed), saved, "{resumed}");
}

/// A resumed lane whose name the launcher cannot know is refused: a resume never picks a new
/// lane name. The refusal shows the command to run again.
#[test]
fn a_lane_resume_without_a_known_name_is_refused_with_the_command_to_run() {
    let home = tempfile::TempDir::new().unwrap();
    for (resume, again) in [
        (
            &["-r", "sess-123"][..],
            "moai cc -a -r sess-123 --name agent-<name>",
        ),
        (&["-r"][..], "moai cc -a -r --name agent-<name>"),
        (&["--continue"][..], "moai cc -a -c --name agent-<name>"),
    ] {
        let out = Command::new(crate::common::MOAI_BIN)
            .current_dir(project())
            .env("HOME", home.path())
            .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
            .args(["cc", "-a"])
            .args(resume)
            .arg("--dry-run")
            .output()
            .expect("moai runs");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!out.status.success(), "{resume:?}: {said}");
        // The error is printed as JSON too, which escapes nothing in this command line.
        assert!(said.contains(again), "{resume:?}: {said}");
        assert!(!said.contains("\"argv\""), "{resume:?}: {said}");
    }
}

/// A resume value that is a lane name is that lane's name: no `--name` is needed and no other
/// name is picked.
#[test]
fn a_lane_resume_by_a_lane_name_keeps_that_name() {
    let home = tempfile::TempDir::new().unwrap();
    let v = dry_run(
        home.path(),
        &["cc", "-a", "-r", "agent-resume-by-name", "--dry-run"],
    );
    assert_eq!(v["name"], json!("agent-resume-by-name"), "{v}");
    let argv = argv_of(&v);
    let at = argv.iter().position(|a| a == "--name").expect("--name");
    assert_eq!(argv[at + 1], "agent-resume-by-name", "{v}");
}

/// SPEC-20261209-lane-name-resume: `moai cc -a` resumes the one lane that still holds a card
/// whose holder session its launcher has ended (AC-1), skips the pick when the ledger or the
/// registry cannot be read (AC-2), refuses two qualifying cards with the exact command for
/// each (AC-3), keeps today's candidate path when none qualifies (AC-4) and refuses a start in
/// a finished card's recorded worktree (AC-5). Every fixture is a temporary git project with a
/// temporary HOME; a stand-in claude records a real launch.
mod resume_pick {
    use super::*;

    /// The environment variable that names the holder session to the `card` commands.
    const HOLDER: &str = "CLAUDE_CODE_SESSION_ID";
    /// The project id of the fixtures' ledger.
    const PROJECT_ID: &str = "resume-demo";

    /// A well-formed host session id for `n`.
    fn sid(n: u64) -> String {
        format!("{n:08x}-0000-4000-8000-{n:012x}")
    }

    struct Fixture {
        /// The canonical fixture root: canonicalized so the worktree a `card take` records
        /// and git's `--show-toplevel` spell one path.
        base: PathBuf,
        _root: tempfile::TempDir,
        project: PathBuf,
        home_dir: tempfile::TempDir,
        stub_dir: tempfile::TempDir,
        /// The host config dir every launch runs against: its `sessions/` folder is the only
        /// place the host-process proof reads (REQ-3), pinned so a real machine's records
        /// never leak into a judgment.
        host_dir: tempfile::TempDir,
        /// The argv log the stand-in claude appends to.
        args_log: PathBuf,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            // The prefix names no word an assertion searches for (`resume` included): an
            // error line that quotes a fixture path must never match a text assert.
            let root = tempfile::Builder::new()
                .prefix("pick-fx-")
                .tempdir()
                .unwrap();
            let base = fs::canonicalize(root.path()).unwrap();
            let project = base.join(name);
            fs::create_dir_all(&project).unwrap();
            common::git::git_in(&project, &["init", "-q", "-b", "main"]);
            common::git::git_in(&project, &["commit", "-q", "--allow-empty", "-m", "init"]);
            // The launcher reads the project id from the profile and the ledger from the HOME.
            let state = project.join(moai_cli::PROJECT_STATE_DIR);
            fs::create_dir_all(&state).unwrap();
            fs::write(
                state.join("project.yaml"),
                format!("{{\"schema_version\":2,\"project_id\":\"{PROJECT_ID}\"}}\n"),
            )
            .unwrap();
            let home_dir = tempfile::TempDir::new().unwrap();
            let home = home_dir.path().join("home");
            fs::create_dir_all(&home).unwrap();
            moai_cli::ledger::register(&home, PROJECT_ID).unwrap();
            let stub_dir = tempfile::TempDir::new().unwrap();
            stand_in(stub_dir.path());
            let host_dir = tempfile::TempDir::new().unwrap();
            let args_log = stub_dir.path().join("argv.log");
            Fixture {
                base,
                _root: root,
                project,
                home_dir,
                stub_dir,
                host_dir,
                args_log,
            }
        }

        fn home(&self) -> PathBuf {
            self.home_dir.path().join("home")
        }

        fn stub(&self) -> PathBuf {
            self.stub_dir.path().to_path_buf()
        }

        fn sessions(&self) -> PathBuf {
            moai_cli::session::agent_seq_dir(&self.project).unwrap()
        }

        fn ledger_db(&self) -> PathBuf {
            moai_cli::ledger::location::ledger_path(&self.home(), PROJECT_ID).unwrap()
        }

        /// The host config dir the launches run against.
        fn host(&self) -> PathBuf {
            self.host_dir.path().to_path_buf()
        }

        /// A `moai` launcher run in the fixture project, with the stand-in host first on PATH
        /// and no holder session id of its own.
        fn launch(&self, args: &[&str]) -> Command {
            let mut cmd = Command::new(crate::common::MOAI_BIN);
            cmd.args(args)
                .current_dir(&self.project)
                .env("HOME", self.home())
                .env("CLAUDE_CONFIG_DIR", self.host_dir.path())
                .env("ANTHROPIC_AUTH_TOKEN", TEST_TOKEN)
                .env(
                    "PATH",
                    format!(
                        "{}:{}",
                        self.stub().display(),
                        std::env::var("PATH").unwrap()
                    ),
                )
                .env_remove(HOLDER)
                .env_remove("CODEX_THREAD_ID");
            cmd
        }

        /// `--dry-run` in `cwd`: the composed plan as JSON, the launcher's stderr beside it.
        fn dry_at(&self, cwd: &Path, args: &[&str]) -> (i32, Value, String) {
            let out = self.launch(args).current_dir(cwd).output().unwrap();
            let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
                panic!(
                    "no json: {} {}",
                    String::from_utf8_lossy(&out.stderr),
                    String::from_utf8_lossy(&out.stdout)
                )
            });
            (
                out.status.code().unwrap_or(-1),
                v,
                String::from_utf8_lossy(&out.stderr).into_owned(),
            )
        }

        fn dry(&self, args: &[&str]) -> (i32, Value, String) {
            self.dry_at(&self.project, args)
        }

        /// Git worktrees of the fixture project, one per name.
        fn worktrees(&self, names: &[&str]) -> Vec<PathBuf> {
            names
                .iter()
                .map(|n| {
                    let wt = self.base.join(n);
                    common::git::git_in(
                        &self.project,
                        &["worktree", "add", "-q", wt.to_str().unwrap()],
                    );
                    wt
                })
                .collect()
        }
    }

    fn text(out: &std::process::Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }

    /// `moai card <args>` against the fixture's ledger, run in `cwd`, as `session` when given.
    fn card(f: &Fixture, cwd: &Path, session: Option<&str>, args: &[&str]) -> std::process::Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", f.project.to_str().unwrap()]);
        let mut cmd = Command::new(crate::common::MOAI_BIN);
        cmd.args(&all)
            .current_dir(cwd)
            .env("HOME", f.home())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env(common::NO_WIP_CAPACITY.0, common::NO_WIP_CAPACITY.1)
            .env_remove("CODEX_THREAD_ID");
        match session {
            Some(s) => {
                cmd.env(HOLDER, s);
            }
            None => {
                cmd.env_remove(HOLDER);
            }
        }
        cmd.output().expect("moai runs")
    }

    fn card_result(f: &Fixture, cwd: &Path, session: Option<&str>, args: &[&str]) -> Value {
        let out = card(f, cwd, session, args);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    /// Adds, readies and takes one card as holder `sid(n)`, run outside any git worktree so
    /// no worktree is recorded; the card's name (`C-1`, `C-2`, ...) comes back.
    fn taken_card(f: &Fixture, n: u64) -> String {
        taken_card_in(f, n, &f.base)
    }

    /// The same, run in `cwd`: a `card take` there records `cwd` as the reservation's
    /// worktree (SPEC-20261125-card-take-records-worktree).
    fn taken_card_in(f: &Fixture, n: u64, cwd: &Path) -> String {
        let added = card_result(
            f,
            &f.base,
            None,
            &[
                "add", "--title", "t", "--scope", "tests/", "--ac", "fixture",
            ],
        );
        let name = added["name"].as_str().unwrap().to_string();
        card_result(f, &f.base, None, &["ready", &name]);
        card_result(f, cwd, Some(&sid(n)), &["take", &name]);
        name
    }

    /// `moai session-register --name <name>` as host session `session`.
    fn register_session(f: &Fixture, name: &str, session: &str) {
        let out = Command::new(crate::common::MOAI_BIN)
            .arg("session-register")
            .arg(&f.project)
            .args(["--name", name])
            .current_dir(&f.base)
            .env("HOME", f.home())
            .env(HOLDER, session)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env_remove("CODEX_THREAD_ID")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    /// A holder whose launcher has ended: registered under `name`, its `.live` file left in
    /// the sessions folder with nobody holding the lock, and the registry lease still
    /// running — the resume does not wait for the lease (D-1).
    fn ended_holder(f: &Fixture, name: &str, session: &str) {
        register_session(f, name, session);
        fs::write(f.sessions().join(format!("{name}.live")), b"").unwrap();
    }

    /// The NeXT-Flow profile of the ended-holder fixture, written over the bare one
    /// `Fixture::new` made: an integration branch named `integ`, which the landing judgment
    /// of the scan reads (the shape `card_wip_limit::profile` verifies). The state folder is
    /// resolved, never spelled.
    fn write_flow_profile(f: &Fixture) {
        let cfg = moai_cli::state_root::path(&f.project, "project.yaml");
        fs::write(
            &cfg,
            format!(
                "{{\"schema_version\": 1, \"project_id\": \"{PROJECT_ID}\", \"purpose\": \
                 \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \
                 \"hosts\": [\"claude\"], \"work_flow\": {{\"flow\": \"m-flow\", \
                 \"integration_branch\": \"integ\"}}}}"
            ),
        )
        .unwrap();
    }

    /// The commits the ended-holder fixture names: `base` is the first commit, `tip` ends the
    /// `integ` branch, and `clean` and `other` are heads outside it (the shape
    /// `card_wip_limit/ended_holders.rs::repo` verifies).
    struct Heads {
        base: String,
        tip: String,
        clean: String,
        other: String,
    }

    /// Builds the fixture repository in the fixture project.
    fn repo(f: &Fixture) -> Heads {
        let head = || common::git::git(&f.project, &["rev-parse", "HEAD"]);
        let commit = |file: &str, text: &str| {
            fs::write(f.project.join(file), text).unwrap();
            common::git::git_in(&f.project, &["add", file]);
            common::git::git_in(&f.project, &["commit", "-q", "-m", file]);
            head()
        };
        let branch = |from: &str, name: &str, file: &str| {
            common::git::git_in(&f.project, &["checkout", "-q", "-b", name, from]);
            let at = commit(file, &format!("{file}\n"));
            common::git::git_in(&f.project, &["checkout", "-q", "main"]);
            at
        };
        let base = head();
        common::git::git_in(&f.project, &["checkout", "-q", "-b", "integ-work", &base]);
        commit("landed.txt", "landed\n");
        let tip = commit("a.txt", "tip\n");
        common::git::git_in(&f.project, &["checkout", "-q", "main"]);
        common::git::git_in(&f.project, &["branch", "integ", &tip]);
        let clean = branch(&base, "h/clean", "c1.txt");
        let other = branch(&base, "h/other", "c3.txt");
        Heads {
            base,
            tip,
            clean,
            other,
        }
    }

    /// A card taken by holder `n`, handed back with `head` and sent to review, run outside
    /// any worktree so none is recorded (the shape `card_wip_limit::handed_back` verifies).
    fn handed_back_card(f: &Fixture, n: u64, head: &str) -> String {
        let card = taken_card(f, n);
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let mut l = moai_cli::ledger::open_write(&f.home(), PROJECT_ID).unwrap();
        moai_cli::ledger::workflow::add_note(
            &mut l,
            id,
            "report",
            "lane",
            None,
            &format!("LANE-READY-INTEGRATION {card} head={head}"),
            None,
        )
        .unwrap();
        card_result(
            f,
            &f.base,
            Some(&sid(n)),
            &["review", &card, "--generation", "1"],
        );
        card
    }

    /// `card verdict` of `head` by reviewer session `reviewer`, which never held the card;
    /// each call carries its own evidence, so none is a repeat (the shape
    /// `card_wip_limit::verdict` verifies).
    fn verdict(f: &Fixture, reviewer: u64, card: &str, base: &str, head: &str, word: &str) {
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let evidence = format!(
            "read the diff, call {}",
            CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let got = card_result(
            f,
            &f.base,
            Some(&sid(reviewer)),
            &[
                "verdict",
                card,
                "--head",
                head,
                "--base",
                base,
                "--verdict",
                word,
                "--tier",
                "1",
                "--evidence",
                &evidence,
                "--receipt-head",
                head,
                "--receipt-step",
                "test=0",
            ],
        );
        assert_eq!(got["written"], json!(true), "{got}");
    }

    /// One host session record naming `session` with the given pid: the shape
    /// `<config dir>/sessions/<pid>.json` the host-process proof reads. No `procStart`,
    /// which the proof itself reads as "cannot be compared" — the safe side.
    fn host_record(f: &Fixture, session: &str, pid: u32) {
        let dir = f.host().join("sessions");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(format!("{pid}.json")),
            format!("{{\"sessionId\":\"{session}\",\"pid\":{pid}}}"),
        )
        .unwrap();
    }

    /// Holds every launcher name's lock except the names in `skip` and `keep`, so today's
    /// fresh pick has exactly the names in `keep` left to take; the files stay locked while
    /// the returned handles live.
    fn hold_names_except(f: &Fixture, skip: &[&str], keep: &[&str]) -> Vec<fs::File> {
        moai_cli::session::AGENT_NAMES
            .iter()
            .map(|n| format!("agent-{n}"))
            .filter(|name| !skip.contains(&name.as_str()) && !keep.contains(&name.as_str()))
            .map(|name| moai_cli::session::lock_named_live(&f.sessions(), &name).unwrap())
            .collect()
    }

    /// The one stderr line that names the resumed card, its state and the holder name.
    fn assert_resume_line(stderr: &str, card: &str, state: &str, holder: &str) {
        let lines: Vec<&str> = stderr.lines().filter(|l| l.contains(holder)).collect();
        assert_eq!(
            lines.len(),
            1,
            "one stderr line names the resume: {stderr:?}"
        );
        let line = lines[0];
        assert!(line.contains(card), "the line names the card: {line}");
        assert!(line.contains(state), "the line names the state: {line}");
    }

    /// AC-1 (REQ-1): exactly one qualifying card — a `held` reservation whose holder session's
    /// launcher has ended (lock file present, unlocked) under a valid holder name — is resumed
    /// with the holder's name and session id in the `-a` shape, one stderr line naming the
    /// card, its state and the holder name.
    #[test]
    fn one_qualifying_card_is_resumed_with_its_name_and_session() {
        let f = Fixture::new("resumeproj");
        let card = taken_card(&f, 1);
        assert_eq!(card, "C-1");
        ended_holder(&f, "agent-priscilla", &sid(1));
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(v["name"], json!("agent-priscilla"), "{stderr}");
        let argv = argv_of(&v);
        let at = argv
            .iter()
            .position(|a| a == "--resume")
            .unwrap_or_else(|| panic!("no --resume: {stderr}"));
        assert_eq!(
            argv[at + 1],
            sid(1),
            "the holder session id is resumed: {stderr}"
        );
        assert!(
            argv.contains(&"--dangerously-skip-permissions".to_string()),
            "the `-a` role shape is kept: {stderr}"
        );
        assert!(
            !argv.iter().any(|a| a == "/moai agent"),
            "a resumed conversation takes no first input: {stderr}"
        );
        assert_resume_line(&stderr, "C-1", "active", "agent-priscilla");
    }

    /// AC-1 (REQ-1): a real launch with the stand-in host resumes the same conversation.
    #[test]
    fn a_real_launch_resumes_the_qualifying_card() {
        let f = Fixture::new("realresumeproj");
        let card = taken_card(&f, 1);
        assert_eq!(card, "C-1");
        ended_holder(&f, "agent-priscilla", &sid(1));
        let out = f.launch(&["cc", "-a"]).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let log = fs::read_to_string(&f.args_log).unwrap();
        let argv: Vec<String> = log.lines().map(str::to_string).collect();
        let at = argv
            .iter()
            .position(|a| a == "--resume")
            .unwrap_or_else(|| panic!("no --resume: {log}"));
        assert_eq!(
            argv[at + 1],
            sid(1),
            "the holder session id is resumed: {log}"
        );
        assert!(
            argv.windows(2)
                .any(|w| w[0] == "--name" && w[1] == "agent-priscilla"),
            "the holder name is the session name: {log}"
        );
        assert!(
            argv.contains(&"--dangerously-skip-permissions".to_string()),
            "the `-a` role shape is kept: {log}"
        );
        assert!(
            !argv.iter().any(|a| a == "/moai agent"),
            "a resumed conversation takes no first input: {log}"
        );
        assert_resume_line(
            &String::from_utf8_lossy(&out.stderr),
            "C-1",
            "active",
            "agent-priscilla",
        );
    }

    /// The one stderr line that names the skipped resume pick and what could not be read:
    /// the pick named (`resume`) beside the unreadable thing (`ledger` or the registry).
    fn assert_skip_line(stderr: &str, unreadable: &str) {
        let line = stderr
            .lines()
            .find(|l| {
                let low = l.to_lowercase();
                low.contains("resume") && low.contains(unreadable)
            })
            .unwrap_or_else(|| {
                panic!(
                    "a stderr line names the skipped resume pick and the {unreadable}: {stderr:?}"
                )
            });
        assert!(
            line.to_lowercase().contains(unreadable),
            "the line names what could not be read: {line}"
        );
    }

    /// AC-2 (REQ-2): a ledger that cannot be read skips the resume pick, names what could not
    /// be read on one stderr line, and plans the name the way today does.
    #[test]
    fn an_unreadable_ledger_skips_the_pick_and_names_it() {
        let f = Fixture::new("ledgerproj");
        taken_card(&f, 1);
        ended_holder(&f, "agent-priscilla", &sid(1));
        let _locked = hold_names_except(&f, &["agent-priscilla"], &["agent-noah"]);
        fs::write(f.ledger_db(), b"not a ledger").unwrap();
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-noah"),
            "today's candidate path: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
        assert_skip_line(&stderr, "ledger");
    }

    /// AC-2 (REQ-2): a registry that cannot be read skips the resume pick the same way.
    #[test]
    fn an_unreadable_registry_skips_the_pick_and_names_it() {
        let f = Fixture::new("registryproj");
        taken_card(&f, 1);
        ended_holder(&f, "agent-priscilla", &sid(1));
        let _locked = hold_names_except(&f, &["agent-priscilla"], &["agent-noah"]);
        // One entry that cannot be read breaks the registry scan (a name outside the
        // launcher's own candidate list, so the fresh pick stays reachable).
        fs::write(f.sessions().join("zz-unreadable.json"), "{not json").unwrap();
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-noah"),
            "today's candidate path: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
        assert_skip_line(&stderr, "registr");
    }

    /// AC-1/AC-4 (REQ-1, REQ-4): two qualifying cards do not refuse the launch — a fresh
    /// name is planned and started, the first stderr line names the count of ended holders
    /// and the exact command that resumes one of them, and the per-card listing starts with
    /// the first cards.
    #[test]
    fn two_ended_holders_start_a_fresh_name_with_a_counted_notice() {
        let f = Fixture::new("twoproj");
        let first = taken_card(&f, 1);
        ended_holder(&f, "agent-priscilla", &sid(1));
        let second = taken_card(&f, 2);
        ended_holder(&f, "agent-noah", &sid(2));
        assert_eq!(&first, "C-1");
        assert_eq!(&second, "C-2");
        let _locked = hold_names_except(&f, &["agent-priscilla", "agent-noah"], &["agent-lydia"]);
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-lydia"),
            "a fresh name is planned: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
        let first_line = stderr.lines().next().unwrap_or_default();
        assert!(
            first_line.contains("2") && first_line.contains("ended holders"),
            "the count of ended holders is named: {first_line}"
        );
        let command = format!("moai cc -a -r {}", sid(1));
        assert!(
            first_line.contains(&command),
            "the first line names the exact resume command: {first_line}"
        );
        let line = line_naming(&stderr, "C-1");
        assert!(
            line.contains("agent-priscilla"),
            "the listing names the holder: {line}"
        );
        let line = line_naming(&stderr, "C-2");
        assert!(
            line.contains("agent-noah"),
            "the listing names the holder: {line}"
        );
    }

    /// A taken card sent to review and recorded as landed: the `card.landed` event the
    /// landing writes (C-953), while the reservation row stays `held` with its paths given
    /// back — the landed-card-holds-a-reservation shape today's ledger leaves behind.
    fn landed_review_card(f: &Fixture, n: u64) -> String {
        let card = taken_card(f, n);
        card_result(
            f,
            &f.base,
            Some(&sid(n)),
            &["review", &card, "--generation", "1"],
        );
        let head = common::git::git(&f.project, &["rev-parse", "HEAD"]);
        card_result(
            f,
            &f.base,
            None,
            &["landed", &card, "--head", &head, "--by", "user"],
        );
        card
    }

    /// C-953 (REQ-1): a review card whose head landed — the `card.landed` event — is not a
    /// resume candidate: the ended holder's held reservation stays, but the launch plans a
    /// fresh name and no ended-holders notice appears (REQ-2).
    #[test]
    fn a_landed_review_card_is_not_a_resume_candidate() {
        let f = Fixture::new("landedproj");
        let card = landed_review_card(&f, 1);
        assert_eq!(card, "C-1");
        ended_holder(&f, "agent-priscilla", &sid(1));
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
        assert!(
            !stderr.contains("ended holders"),
            "no ended-holders notice for a landed card: {stderr}"
        );
    }

    /// C-953 (REQ-2): with a landed card and two unlanded ones all held by ended holders, the
    /// notice counts and lists only the two unlanded ones.
    #[test]
    fn the_notice_counts_only_the_unlanded_candidates() {
        let f = Fixture::new("landedcount");
        let landed = landed_review_card(&f, 1);
        assert_eq!(landed, "C-1");
        ended_holder(&f, "agent-priscilla", &sid(1));
        let open = taken_card(&f, 2);
        assert_eq!(open, "C-2");
        ended_holder(&f, "agent-noah", &sid(2));
        let open2 = taken_card(&f, 3);
        assert_eq!(open2, "C-3");
        ended_holder(&f, "agent-tess", &sid(3));
        let _locked = hold_names_except(
            &f,
            &["agent-priscilla", "agent-noah", "agent-tess"],
            &["agent-lydia"],
        );
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-lydia"),
            "a fresh name is planned: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
        let first_line = stderr.lines().next().unwrap_or_default();
        assert!(
            first_line.contains("2") && first_line.contains("ended holders"),
            "the count names only the unlanded holders: {first_line}"
        );
        let line = line_naming(&stderr, "C-2");
        assert!(
            line.contains("agent-noah"),
            "the listing names the unlanded holder: {line}"
        );
        let line = line_naming(&stderr, "C-3");
        assert!(
            line.contains("agent-tess"),
            "the listing names the other unlanded holder: {line}"
        );
        assert!(
            !stderr.contains("C-1"),
            "the landed card is not counted or listed: {stderr}"
        );
    }

    /// SPEC-20261213-ended-holder-cards AC-9 (REQ-15, REQ-16, D-4): the ended-holders notice
    /// counts only the cards a lane can resume — `active_abandoned` and `fail`. A review card
    /// whose READY head the integration tip holds (`landed_open`), one with the reviewer's
    /// newest PASS (`pass_unlanded`) and one that waits for the audit (`awaiting_audit`) are
    /// the leader's kinds: never counted, never listed, never named.
    #[test]
    fn the_notice_counts_only_cards_a_lane_can_resume() {
        let f = Fixture::new("kindproj");
        write_flow_profile(&f);
        let r = repo(&f);
        // C-1: a review card whose hand-back head is inside the tip, no verdict — landed_open.
        let landed = handed_back_card(&f, 1, &r.tip);
        assert_eq!(&landed, "C-1");
        ended_holder(&f, "agent-priscilla", &sid(1));
        // C-2: a PASS head out of the tip — pass_unlanded.
        let passed = handed_back_card(&f, 2, &r.clean);
        assert_eq!(&passed, "C-2");
        verdict(&f, 7, &passed, &r.base, &r.clean, "pass");
        ended_holder(&f, "agent-noah", &sid(2));
        // C-3: a READY note and no verdict — awaiting_audit.
        let audit = handed_back_card(&f, 3, &r.other);
        assert_eq!(&audit, "C-3");
        ended_holder(&f, "agent-tess", &sid(3));
        // C-4: a card in work — active_abandoned.
        let active = taken_card(&f, 4);
        assert_eq!(&active, "C-4");
        ended_holder(&f, "agent-esther", &sid(4));
        // C-5: a review card whose head carries the reviewer's newest FAIL — fail.
        let failed = handed_back_card(&f, 5, &r.other);
        assert_eq!(&failed, "C-5");
        verdict(&f, 7, &failed, &r.base, &r.other, "fail");
        ended_holder(&f, "agent-ruth", &sid(5));
        let _locked = hold_names_except(
            &f,
            &[
                "agent-priscilla",
                "agent-noah",
                "agent-tess",
                "agent-esther",
                "agent-ruth",
            ],
            &["agent-lydia"],
        );
        let (code, v, stderr) = f.dry(&["cc", "-a", "--dry-run"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-lydia"),
            "a fresh name is planned: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
        let first_line = stderr.lines().next().unwrap_or_default();
        assert!(
            first_line.contains("2") && first_line.contains("ended holders"),
            "only the resumable holders are counted: {first_line}"
        );
        let line = line_naming(&stderr, "C-4");
        assert!(
            line.contains("agent-esther"),
            "the active holder is listed: {line}"
        );
        let line = line_naming(&stderr, "C-5");
        assert!(
            line.contains("agent-ruth"),
            "the failed card's holder is listed: {line}"
        );
        for card in ["C-1", "C-2", "C-3"] {
            assert!(
                !stderr.contains(card),
                "{card} is the leader's kind, never counted or named: {stderr}"
            );
        }
    }

    /// AC-4 (REQ-4): the per-card listing keeps to the first few cards — five ended holders
    /// name the count of all five, list the first three and stop there.
    #[test]
    fn many_ended_holders_bound_the_listing_to_the_first_few() {
        let f = Fixture::new("manypproj");
        let holders = [
            ("agent-priscilla", 1u64),
            ("agent-noah", 2u64),
            ("agent-lydia", 3u64),
            ("agent-esther", 4u64),
            ("agent-ruth", 5u64),
        ];
        for (name, n) in &holders {
            taken_card(&f, *n);
            ended_holder(&f, name, &sid(*n));
        }
        let _locked = hold_names_except(
            &f,
            &[
                "agent-priscilla",
                "agent-noah",
                "agent-lydia",
                "agent-esther",
                "agent-ruth",
            ],
            &["agent-sarah"],
        );
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-sarah"),
            "a fresh name is planned: {stderr}"
        );
        let first_line = stderr.lines().next().unwrap_or_default();
        assert!(
            first_line.contains("5") && first_line.contains("ended holders"),
            "the count names all five: {first_line}"
        );
        for card in ["C-1", "C-2", "C-3"] {
            assert!(
                stderr.lines().any(|l| l.contains(card)),
                "the listing keeps the first three: {card}: {stderr}"
            );
        }
        for card in ["C-4", "C-5"] {
            assert!(
                !stderr.lines().any(|l| l.contains(card)),
                "the listing is bounded: {card} is not listed: {stderr}"
            );
        }
    }

    /// AC-4 (REQ-4): a card whose holder session is alive — its launcher lock is held — is
    /// never offered, and the launch plans a name the way today does.
    #[test]
    fn an_alive_holder_is_never_offered_and_todays_path_runs() {
        let f = Fixture::new("aliveproj");
        taken_card(&f, 1);
        register_session(&f, "agent-priscilla", &sid(1));
        let holder_lock =
            moai_cli::session::lock_named_live(&f.sessions(), "agent-priscilla").unwrap();
        let _locked = hold_names_except(&f, &["agent-priscilla"], &["agent-noah"]);
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-noah"),
            "today's candidate path: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
        drop(holder_lock);
    }

    /// AC-4 (REQ-1, REQ-4): a session registered without a launcher lock file never had a
    /// launcher, so it is never proven gone and never offered.
    #[test]
    fn a_session_registered_without_a_launcher_is_never_offered() {
        let f = Fixture::new("nolockproj");
        taken_card(&f, 1);
        register_session(&f, "agent-priscilla", &sid(1));
        let _locked = hold_names_except(&f, &["agent-priscilla"], &["agent-noah"]);
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-noah"),
            "today's candidate path: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
    }

    /// AC-2 (REQ-2): `-a -r <session id>` with no `--name` resumes under the lane name the
    /// session registry records for that session id.
    #[test]
    fn a_resume_by_session_id_takes_the_registry_name() {
        let f = Fixture::new("byidproj");
        taken_card(&f, 1);
        ended_holder(&f, "agent-priscilla", &sid(1));
        let _locked = hold_names_except(&f, &["agent-priscilla"], &["agent-noah"]);
        let (code, v, stderr) = f.dry(&["cc", "-a", "-r", &sid(1)]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-priscilla"),
            "the registry's lane name is the resume name: {stderr}"
        );
        let argv = argv_of(&v);
        let at = argv
            .iter()
            .position(|a| a == "--resume")
            .unwrap_or_else(|| panic!("no --resume: {stderr}"));
        assert_eq!(argv[at + 1], sid(1), "the session id is resumed: {stderr}");
    }

    /// AC-2 (REQ-5): a session id no registry entry names is refused with the reason named,
    /// and starts nothing.
    #[test]
    fn a_resume_by_an_unregistered_id_is_refused_with_the_reason() {
        let f = Fixture::new("noidproj");
        let out = f
            .launch(&["cc", "-a", "-r", "sess-unknown", "--dry-run"])
            .output()
            .unwrap();
        assert_ne!(out.status.code(), Some(0), "{}", text(&out));
        let said = text(&out);
        assert!(
            said.contains("no registry entry names session sess-unknown"),
            "the reason is named: {said}"
        );
        assert!(
            !f.args_log.exists(),
            "nothing is started: {}",
            fs::read_to_string(&f.args_log).unwrap_or_default()
        );
    }

    /// AC-3 (REQ-3): a holder whose host session record runs is never proven ended — it does
    /// not reach the resume pick, so the launch plans a fresh name and resumes nothing.
    #[test]
    fn a_running_host_process_keeps_the_holder_from_the_pick() {
        let f = Fixture::new("hostproj");
        taken_card(&f, 1);
        ended_holder(&f, "agent-priscilla", &sid(1));
        host_record(&f, &sid(1), std::process::id());
        let _locked = hold_names_except(&f, &["agent-priscilla"], &["agent-noah"]);
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-noah"),
            "a running host is no ended holder: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
    }

    /// AC-3 (REQ-3): a records folder that cannot be read is no proof either — the safe side
    /// keeps the holder out of the pick.
    #[test]
    fn an_unreadable_host_records_folder_is_never_a_proof() {
        let f = Fixture::new("hostreadproj");
        taken_card(&f, 1);
        ended_holder(&f, "agent-priscilla", &sid(1));
        fs::write(f.host().join("sessions"), b"not a folder").unwrap();
        let _locked = hold_names_except(&f, &["agent-priscilla"], &["agent-noah"]);
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"],
            json!("agent-noah"),
            "an unreadable records folder proves nothing: {stderr}"
        );
        assert!(
            !argv_of(&v).contains(&"--resume".to_string()),
            "nothing is resumed: {stderr}"
        );
    }

    /// AC-6 (REQ-6): the notice names the launcher actually run — a glm launch says
    /// `moai glm` and never `moai cc`.
    #[test]
    fn the_notice_names_the_launcher_that_runs() {
        let f = Fixture::new("glmlaunch");
        taken_card(&f, 1);
        ended_holder(&f, "agent-priscilla", &sid(1));
        let second = taken_card(&f, 2);
        assert_eq!(&second, "C-2");
        ended_holder(&f, "agent-noah", &sid(2));
        let _locked = hold_names_except(&f, &["agent-priscilla", "agent-noah"], &["agent-lydia"]);
        let (code, v, stderr) = f.dry(&["glm", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert!(
            stderr.contains(&format!("moai glm -a -r {}", sid(1))),
            "the command names glm: {stderr}"
        );
        assert!(
            !stderr.contains("moai cc"),
            "no cc guidance on a glm launch: {stderr}"
        );
        assert_eq!(v["name"], json!("agent-lydia"), "{stderr}");
    }

    /// Ends the live lease of `card`'s reservation, the way a lapsed lease ends.
    fn end_lease(f: &Fixture, card: &str) {
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let mut l = moai_cli::ledger::open_write(&f.home(), PROJECT_ID).unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(&format!(
                "UPDATE reservation SET lease_until = unixepoch() - 60 \
                 WHERE status = 'held' AND card_id = {id};"
            ))?;
            Ok(())
        })
        .unwrap();
    }

    /// Leaves `card` in `state` directly: no command moves a taken card to `done` without its
    /// landing gates, and the launcher must judge the recorded worktree whatever put the card
    /// there (the fixture pattern of `tests/card/card_add_similar_cli.rs`).
    fn set_card_state(f: &Fixture, card: &str, state: &str) {
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let mut l = moai_cli::ledger::open_write(&f.home(), PROJECT_ID).unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(&format!(
                "UPDATE card_ac SET status = 'met', evidence_ref = 'test' WHERE card_id = {id}; \
                 INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                 VALUES ('card.landed:{id}:test', unixepoch(), 'test', {id}, 'card.landed', '{{}}'); \
                 UPDATE card SET state = 'ready' WHERE card_id = {id}; \
                 UPDATE card SET state = 'active' WHERE card_id = {id}; \
                 UPDATE card SET state = 'review' WHERE card_id = {id}; \
                 UPDATE card SET state = '{state}', closed_at = unixepoch() WHERE card_id = {id};"
            ))?;
            Ok(())
        })
        .unwrap();
    }

    /// The one line of a refusal that names `card`.
    fn line_naming<'a>(said: &'a str, card: &str) -> &'a str {
        said.lines()
            .find(|l| l.contains(card))
            .unwrap_or_else(|| panic!("the refusal names {card}: {said}"))
    }

    /// AC-5 (REQ-5): a `-a` start in the worktree a done card recorded is refused with the
    /// card and its state named and starts nothing; another worktree of the same project
    /// starts as always.
    #[test]
    fn a_start_in_a_done_cards_worktree_is_refused_and_another_folder_starts() {
        let f = Fixture::new("doneproj");
        let wts = f.worktrees(&["wt-done", "wt-free"]);
        let card = taken_card_in(&f, 1, &wts[0]);
        set_card_state(&f, &card, "done");
        let out = f
            .launch(&["cc", "-a"])
            .current_dir(&wts[0])
            .output()
            .unwrap();
        assert_ne!(out.status.code(), Some(0), "{}", text(&out));
        let said = text(&out);
        let line = line_naming(&said, &card);
        assert!(line.contains("done"), "the state is named: {line}");
        assert!(
            !f.args_log.exists(),
            "nothing is started: {}",
            fs::read_to_string(&f.args_log).unwrap_or_default()
        );
        let (code, v, stderr) = f.dry_at(&wts[1], &["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert!(
            v["name"].as_str().unwrap_or("").starts_with("agent-"),
            "another folder is unaffected: {stderr}"
        );
    }

    /// AC-5 (REQ-5): the worktree a withdrawn card recorded refuses a `-a` start too.
    #[test]
    fn a_start_in_a_withdrawn_cards_worktree_is_refused() {
        let f = Fixture::new("withdrawproj");
        let wts = f.worktrees(&["wt-w"]);
        let card_name = taken_card_in(&f, 1, &wts[0]);
        end_lease(&f, &card_name);
        let out = card(
            &f,
            &f.base,
            None,
            &[
                "withdraw", &card_name, "--reason", "dropped", "--by", "leader",
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let out = f
            .launch(&["cc", "-a"])
            .current_dir(&wts[0])
            .output()
            .unwrap();
        assert_ne!(out.status.code(), Some(0), "{}", text(&out));
        let said = text(&out);
        let line = line_naming(&said, &card_name);
        assert!(line.contains("withdrawn"), "the state is named: {line}");
    }

    /// AC-5 (REQ-5): the worktree a folded card recorded refuses a `-a` start too.
    #[test]
    fn a_start_in_a_folded_cards_worktree_is_refused() {
        let f = Fixture::new("foldproj");
        let wts = f.worktrees(&["wt-f"]);
        let target = taken_card_in(&f, 1, &wts[0]);
        let folded = taken_card_in(&f, 2, &wts[0]);
        end_lease(&f, &folded);
        let out = card(
            &f,
            &f.base,
            None,
            &[
                "fold", &folded, "--into", &target, "--reason", "dup", "--by", "leader",
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let out = f
            .launch(&["cc", "-a"])
            .current_dir(&wts[0])
            .output()
            .unwrap();
        assert_ne!(out.status.code(), Some(0), "{}", text(&out));
        let said = text(&out);
        let line = line_naming(&said, &folded);
        assert!(line.contains("folded"), "the state is named: {line}");
    }

    /// AC-1 (REQ-1): the primary checkout of a repository is never refused as a done card's
    /// worktree — lanes that start in the default checkout keep starting (the mo.ai.kr
    /// incident: a done card there had recorded the default checkout itself).
    #[test]
    fn a_start_in_the_primary_checkout_is_not_refused() {
        let f = Fixture::new("primaryproj");
        let card = taken_card_in(&f, 1, &f.project);
        set_card_state(&f, &card, "done");
        let (code, v, stderr) = f.dry(&["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert!(
            v["name"].as_str().unwrap_or("").starts_with("agent-"),
            "a name is planned in the primary checkout: {stderr}"
        );
    }

    /// SPEC-20261212-lane-resume-new-name: an ended lane whose old name another project owns,
    /// or another launcher holds, resumes under a new name with the same session id.
    mod new_name_resume {
        use super::*;

        /// The old name every test of this module resumes.
        const OLD: &str = "agent-priscilla";
        /// The project the ownership record names in the fixtures.
        const OTHER: &str = "elsewhere-project";

        /// Writes the permanent ownership record of `name` as another project's, the way a
        /// first claim there left it (`project=` line and a time, no path).
        fn owned_by_another_project(f: &Fixture, name: &str) {
            let dir = moai_cli::session::machine_names::folder(&f.home());
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join(format!("{name}.owner")),
                format!("project={OTHER}\ntime=1\n"),
            )
            .unwrap();
        }

        /// One ended lane under `OLD` that holds card `C-1` as session `sid(1)`.
        fn ended_lane(name: &str) -> Fixture {
            let f = Fixture::new(name);
            assert_eq!(taken_card(&f, 1), "C-1");
            ended_holder(&f, OLD, &sid(1));
            f
        }

        /// The value after `flag` in an argv.
        fn after(argv: &[String], flag: &str) -> String {
            let at = argv
                .iter()
                .position(|a| a == flag)
                .unwrap_or_else(|| panic!("no {flag} in {argv:?}"));
            argv[at + 1].clone()
        }

        /// The stand-in host's recorded argv of one real launch.
        fn host_argv(f: &Fixture) -> Vec<String> {
            fs::read_to_string(&f.args_log)
                .unwrap()
                .lines()
                .map(str::to_string)
                .collect()
        }

        /// The one stderr line that names the move to a new name.
        fn moved_line(stderr: &str, new: &str) -> String {
            let lines: Vec<&str> = stderr
                .lines()
                .filter(|l| l.contains(OLD) && l.contains(new))
                .collect();
            assert_eq!(lines.len(), 1, "one line names the new name: {stderr:?}");
            lines[0].to_string()
        }

        /// The registry name of the resumed conversation, read from the clone's registry.
        fn registry_name(f: &Fixture) -> Option<String> {
            moai_cli::lane_registry::name_of_session(&f.project, &sid(1)).unwrap()
        }

        /// The files of the machine-wide names folder, sorted.
        fn names_folder(f: &Fixture) -> Vec<String> {
            let dir = moai_cli::session::machine_names::folder(&f.home());
            let mut names: Vec<String> = fs::read_dir(&dir)
                .map(|it| {
                    it.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            names
        }

        /// The new name a real launch picked, with the launch's own checks: exit 0, the
        /// resume id is the holder session, the name is not the old one.
        fn assert_resumed_under_new_name(f: &Fixture, out: &std::process::Output) -> String {
            assert_eq!(out.status.code(), Some(0), "{}", text(out));
            let argv = host_argv(f);
            assert_eq!(
                after(&argv, "--resume"),
                sid(1),
                "the same session id is resumed: {argv:?}"
            );
            let new = after(&argv, "--name");
            assert!(new.starts_with("agent-"), "a lane name: {new}");
            assert_ne!(new, OLD, "a new name, not the old one");
            assert!(
                argv.contains(&"--dangerously-skip-permissions".to_string()),
                "the `-a` role shape is kept: {argv:?}"
            );
            assert!(
                !argv.iter().any(|a| a == "/moai agent"),
                "a resumed conversation takes no first input: {argv:?}"
            );
            new
        }

        /// The reservation of `C-1` is still held by `sid(1)` and a write check by that
        /// session still passes (the card check does not look at the lane name).
        fn assert_reservation_stays(f: &Fixture) {
            let shown = card_result(f, &f.base, None, &["show", "C-1"]);
            assert_eq!(
                shown["reservation"]["holder"],
                json!(sid(1)),
                "the reservation holder is unchanged: {shown}"
            );
            let checked = card_result(
                f,
                &f.base,
                Some(&sid(1)),
                &["check", "C-1", "--generation", "1", "--path", "tests/x.rs"],
            );
            assert_eq!(checked["allowed"], json!(true), "{checked}");
        }

        /// AC-1, AC-4 (REQ-1, REQ-3, REQ-4): the automatic pick finds an ended lane whose old
        /// name another project owns; the launch resumes the same session under a new name,
        /// renames only the registry entry, keeps the reservation and prints one line.
        #[test]
        fn a_name_owned_by_another_project_is_resumed_under_a_new_name() {
            let f = ended_lane("ownedproj");
            owned_by_another_project(&f, OLD);
            let out = f.launch(&["cc", "-a"]).output().unwrap();
            let new = assert_resumed_under_new_name(&f, &out);
            let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
            let line = moved_line(&stderr, &new);
            assert!(line.contains(OTHER), "the owning project is named: {line}");
            assert!(
                line.contains("reservation"),
                "the line says the card reservation stays: {line}"
            );
            assert_eq!(
                registry_name(&f).as_deref(),
                Some(new.as_str()),
                "the registry entry carries the new name"
            );
            assert_reservation_stays(&f);
        }

        /// AC-2 (REQ-1): an old name another launcher holds right now resumes the same way.
        #[test]
        fn a_name_held_by_another_launcher_is_resumed_under_a_new_name() {
            let f = ended_lane("heldproj");
            let here = moai_cli::session::project_name(&f.project);
            let held = moai_cli::session::machine_names::claim(&f.home(), OLD, &here).unwrap();
            let out = f.launch(&["cc", "-a"]).output().unwrap();
            drop(held);
            let new = assert_resumed_under_new_name(&f, &out);
            let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
            let line = moved_line(&stderr, &new);
            assert!(line.contains("reservation"), "{line}");
            assert_eq!(registry_name(&f).as_deref(), Some(new.as_str()));
            assert_reservation_stays(&f);
        }

        /// AC-1 (REQ-1): `-r <session id>` without a name takes the registered name, so it
        /// moves to a new name the same way.
        #[test]
        fn a_resume_by_id_moves_to_a_new_name_too() {
            let f = ended_lane("byidproj");
            owned_by_another_project(&f, OLD);
            let id = sid(1);
            let out = f.launch(&["cc", "-a", "-r", &id]).output().unwrap();
            let new = assert_resumed_under_new_name(&f, &out);
            let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
            let line = moved_line(&stderr, &new);
            assert!(line.contains(OTHER), "{line}");
            assert_eq!(registry_name(&f).as_deref(), Some(new.as_str()));
            assert_reservation_stays(&f);
        }

        /// AC-5 (REQ-6): a dry run prints the same plan and line and renames nothing, makes no
        /// lock and no file.
        #[test]
        fn a_dry_run_plans_the_new_name_and_changes_nothing() {
            let f = ended_lane("dryproj");
            owned_by_another_project(&f, OLD);
            let before = names_folder(&f);
            let (code, v, stderr) = f.dry(&["cc", "-a", "--dry-run"]);
            assert_eq!(code, 0, "{stderr}");
            let argv = argv_of(&v);
            assert_eq!(after(&argv, "--resume"), sid(1), "{stderr}");
            let new = v["name"].as_str().unwrap().to_string();
            assert!(new.starts_with("agent-") && new != OLD, "{new}");
            let line = moved_line(&stderr, &new);
            assert!(line.contains(OTHER), "{line}");
            assert_eq!(
                registry_name(&f).as_deref(),
                Some(OLD),
                "a dry run renames nothing"
            );
            assert_eq!(
                names_folder(&f),
                before,
                "a dry run makes no lock and no file"
            );
        }

        /// AC-5 (REQ-2): with no free listed name the resume moves to a numbered name of the
        /// second round.
        #[test]
        fn no_free_listed_name_resumes_under_a_numbered_name() {
            let f = ended_lane("numberedproj");
            owned_by_another_project(&f, OLD);
            for n in moai_cli::session::AGENT_NAMES {
                owned_by_another_project(&f, &format!("agent-{n}"));
            }
            let out = f.launch(&["cc", "-a"]).output().unwrap();
            let new = assert_resumed_under_new_name(&f, &out);
            let listed = new
                .strip_prefix("agent-")
                .and_then(|rest| rest.strip_suffix("-2"));
            assert!(
                listed.is_some_and(|n| moai_cli::session::AGENT_NAMES.contains(&n)),
                "a numbered name: {new}"
            );
            assert_eq!(registry_name(&f).as_deref(), Some(new.as_str()));
            assert_reservation_stays(&f);
        }

        /// AC-5 (REQ-2): with no free name, listed or numbered, the launch is refused with the
        /// used-up message and starts nothing; the registry keeps the old name.
        #[test]
        fn no_free_name_refuses_and_starts_nothing() {
            let f = ended_lane("fullproj");
            owned_by_another_project(&f, OLD);
            for n in moai_cli::session::AGENT_NAMES {
                owned_by_another_project(&f, &format!("agent-{n}"));
                for k in 2..=moai_cli::session::LAST_SUFFIX {
                    owned_by_another_project(&f, &format!("agent-{n}-{k}"));
                }
            }
            let out = f.launch(&["cc", "-a"]).output().unwrap();
            assert_ne!(out.status.code(), Some(0), "{}", text(&out));
            assert!(
                text(&out).contains("is free for this project"),
                "the used-up message: {}",
                text(&out)
            );
            assert!(text(&out).contains("--name"), "{}", text(&out));
            assert!(!f.args_log.exists(), "nothing was started");
            assert_eq!(registry_name(&f).as_deref(), Some(OLD));
        }

        /// AC-3 (REQ-5): a name the caller gave keeps today's refusal, and nothing is renamed.
        #[test]
        fn an_explicit_name_keeps_todays_refusal() {
            let f = ended_lane("explicitproj");
            owned_by_another_project(&f, OLD);
            let id = sid(1);
            let out = f
                .launch(&["cc", "-a", "-r", &id, "--name", OLD])
                .output()
                .unwrap();
            assert_ne!(out.status.code(), Some(0), "{}", text(&out));
            let said = text(&out);
            assert!(
                said.contains(&format!(
                    "{OLD} is already held by a session of project {OTHER}"
                )),
                "today's refusal text: {said}"
            );
            assert!(!f.args_log.exists(), "nothing was started");
            assert_eq!(registry_name(&f).as_deref(), Some(OLD));
        }
    }
}
