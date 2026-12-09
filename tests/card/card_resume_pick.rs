//! SPEC-20261209-lane-name-resume AC-6 (REQ-6): the launcher-side resume qualification answers
//! gone exactly where the early reclaim's launcher proof answers gone for the same holder
//! session and the same moment — the launcher-exit proof (liveness `launcher-exited` plus the
//! `.live` file existing), without the registry-lease check the reclaim adds on top of it
//! (D-1): a holder whose launcher lock file exists unlocked qualifies even while its registry
//! lease still runs, a holder whose lock is held does not, and a session registered with
//! `session-register` alone never qualifies.
//!
//! The fixtures follow `card_reclaim_early_cli.rs`: a temporary HOME, a temporary git
//! repository that holds the session registry, cards taken through the real `moai` binary, the
//! holder being the session id in the environment. The API under test is the resume pick scan
//! of `src/card/resume_pick.rs`: a scan over the held reservations that answers none, one or
//! many, each with the card, its state, the holder name and the holder session id.
#![cfg(unix)]

use crate::common;
use common::git::git_in;
use common::home::TempHome;
use moai_cli::card::resume_pick::{self, Pick};
use moai_cli::lane_registry::Liveness;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const NAME: &str = "agent-1";

/// A well-formed session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

struct World {
    home: TempHome,
    project: PathBuf,
    /// A folder that is no git worktree, for the commands that run outside one.
    outside: PathBuf,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    moai_cli::ledger::register(home.path(), "demo").unwrap();
    // The project is a git repository: it holds the session registry.
    git_in(&project, &["init", "-q", "-b", "main"]);
    let outside = home.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    World {
        home,
        project,
        outside,
    }
}

impl World {
    fn card(&self, session: Option<&str>, args: &[&str], cwd: &Path) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        let mut cmd = self.home.command(&all);
        cmd.current_dir(cwd)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("CODEX_THREAD_ID");
        match session {
            Some(id) => {
                cmd.env(SESSION_VAR, id);
            }
            None => {
                cmd.env_remove(SESSION_VAR);
            }
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    /// A ready card taken by `holder` with no worktree recorded.
    fn taken(&self, holder: &str) -> String {
        let added = self.result(
            None,
            &[
                "add", "--title", "t", "--scope", "tests/", "--ac", "fixture",
            ],
        );
        let name = added["name"].as_str().unwrap().to_string();
        self.result(None, &["ready", &name]);
        self.result(Some(holder), &["take", &name]);
        name
    }

    fn result(&self, session: Option<&str>, args: &[&str]) -> Value {
        let out = self.card(session, args, &self.outside);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["ok"], serde_json::json!(true), "{v}");
        v["result"].clone()
    }

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    /// `moai session-register` for `name`, as the host session `session`.
    fn register(&self, name: &str, session: &str) {
        let out = Command::new(common::MOAI_BIN)
            .arg("session-register")
            .arg(&self.project)
            .args(["--name", name])
            .current_dir(&self.outside)
            .env("HOME", self.home.path())
            .env(SESSION_VAR, session)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("CODEX_THREAD_ID")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// A holder whose launcher has ended: registered under `name`, its `.live` file left in
    /// the sessions folder with nobody holding the lock, and the registry lease still running.
    fn ended_holder(&self, name: &str, session: &str) {
        self.register(name, session);
        fs::write(self.sessions_dir().join(format!("{name}.live")), b"").unwrap();
    }

    /// Holds the launcher lock of `name` for as long as the returned file lives.
    fn hold(&self, name: &str) -> fs::File {
        moai_cli::session::lock_named_live(&self.sessions_dir(), name).unwrap()
    }

    fn now(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    }

    /// The launcher-exit proof's own inputs for `session`, through the registry's public
    /// lookups: the liveness answer and whether the `.live` file exists.
    fn proof_inputs(&self, session: &str) -> (Liveness, bool) {
        let (live, why) = moai_cli::lane_registry::liveness_of_session(&self.project, session);
        let trace = moai_cli::lane_registry::launcher_trace_of_session(&self.project, session)
            .unwrap_or_else(|e| panic!("the holder session is traceable: {e}; {why}"));
        (live, trace.live_file)
    }
}

/// AC-6 (REQ-6, D-1): the one qualifying card is the card whose holder session the
/// launcher-exit proof answers gone for — the lock file exists and nobody holds it — and the
/// registry lease still running does not stop it. The answer carries the card, its state, the
/// holder name and the holder session id.
#[test]
fn the_pick_answers_one_where_the_launcher_exit_proof_answers_gone() {
    let w = world();
    let card = w.taken(&sid(1));
    w.ended_holder(NAME, &sid(1));
    let now = w.now();
    let (live, live_file) = w.proof_inputs(&sid(1));
    assert_eq!(live, Liveness::LauncherExited, "the launcher has exited");
    assert!(live_file, "the launcher lock file exists");
    let trace = moai_cli::lane_registry::launcher_trace_of_session(&w.project, &sid(1)).unwrap();
    assert!(
        trace.lease_until > now,
        "the registry lease still runs: {} > {now}",
        trace.lease_until
    );
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), now)
        .expect("the scan reads the ledger");
    match pick {
        Pick::One(c) => {
            assert_eq!(c.card, card, "the qualifying card is named");
            assert_eq!(c.card_id, 1);
            assert_eq!(c.state, "active");
            assert_eq!(c.holder, sid(1), "the holder session id is named");
            assert_eq!(c.holder_name, NAME, "the holder name is named");
        }
        other => panic!("exactly one qualifying card, got {other:?}"),
    }
}

/// AC-6 (REQ-6): a holder whose launcher lock is held is alive, the launcher-exit proof says
/// so, and the pick does not offer the card.
#[test]
fn a_held_launcher_lock_is_not_gone_and_not_offered() {
    let w = world();
    w.taken(&sid(1));
    w.register(NAME, &sid(1));
    let held = w.hold(NAME);
    let now = w.now();
    let (live, _) = w.proof_inputs(&sid(1));
    assert_eq!(
        live,
        Liveness::Alive,
        "the lock held keeps the holder alive"
    );
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), now)
        .expect("the scan reads the ledger");
    assert!(
        matches!(pick, Pick::None),
        "an alive holder is never offered: {pick:?}"
    );
    drop(held);
}

/// AC-6 (REQ-6): a session registered with `session-register` alone never had a launcher, so
/// the `.live` file is missing, the launcher-exit proof never answers gone, and the pick does
/// not offer the card.
#[test]
fn a_session_register_only_session_never_qualifies() {
    let w = world();
    w.taken(&sid(1));
    w.register(NAME, &sid(1));
    let now = w.now();
    let (live, live_file) = w.proof_inputs(&sid(1));
    assert_eq!(live, Liveness::LauncherExited, "no lock is held");
    assert!(!live_file, "no launcher lock file exists");
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), now)
        .expect("the scan reads the ledger");
    assert!(
        matches!(pick, Pick::None),
        "a session without a launcher lock file never qualifies: {pick:?}"
    );
}

/// AC-6 (REQ-4 side): with no held reservation at all the pick answers none.
#[test]
fn a_ledger_with_no_held_reservation_picks_none() {
    let w = world();
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), w.now())
        .expect("the scan reads the ledger");
    assert!(matches!(pick, Pick::None), "no card, no pick: {pick:?}");
}
