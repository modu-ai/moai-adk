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
//! many, each with the card, its state, the holder name and the holder session id. The last
//! tests pin SPEC-20261213-ended-holder-cards AC-9 (REQ-15, REQ-16, D-4): the scan offers only
//! the kinds `active_abandoned` and `fail`, judged the way `card stats --ended-holders` judges
//! a card, and a kind it cannot judge stays a candidate.
#![cfg(unix)]

use crate::common;
use common::git::{git, git_in};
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

// SPEC-20261213-ended-holder-cards AC-9 (REQ-15, REQ-16, D-4): the scan offers only the kinds
// `active_abandoned` and `fail`. The fixtures below reuse the shapes the ended-holder tests of
// `card_wip_limit` verify: the NeXT-Flow profile, the repository with the `integ` branch, the
// handed-back review card, the verdict, the READY note and the decision note.

/// The NeXT-Flow profile of the ended-holder fixtures (the shape `card_wip_limit::profile`
/// writes): an integration branch named `integ`, which the landing judgment reads.
fn flow_profile() -> Vec<u8> {
    "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
     \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \
     \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}"
        .to_string()
        .into_bytes()
}

/// The commits the ended-holder fixtures name: `base` is the first commit, `tip` ends the
/// `integ` branch when the fixture built one, and `clean` and `other` are heads outside it
/// (the shape `card_wip_limit/ended_holders.rs::repo` verifies).
struct Repo {
    base: String,
    tip: String,
    clean: String,
    other: String,
}

fn head_of(w: &World) -> String {
    git(&w.project, &["rev-parse", "HEAD"])
}

/// Commits `file` with `text` on the checked-out branch and gives the new head.
fn commit_file(w: &World, file: &str, text: &str) -> String {
    fs::write(w.project.join(file), text).unwrap();
    git_in(&w.project, &["add", file]);
    git_in(&w.project, &["commit", "-q", "-m", file]);
    head_of(w)
}

/// A branch from `base` with one commit; the checkout goes back to `main`.
fn branch_from(w: &World, base: &str, branch: &str, file: &str, text: &str) -> String {
    git_in(&w.project, &["checkout", "-q", "-b", branch, base]);
    let head = commit_file(w, file, text);
    git_in(&w.project, &["checkout", "-q", "main"]);
    head
}

/// The fixture repository. `integration` builds the `integ` branch at `tip`; without it the
/// profile names a branch that does not exist, and the tip cannot be read.
fn repo(w: &World, integration: bool) -> Repo {
    let base = head_of(w);
    git_in(&w.project, &["checkout", "-q", "-b", "integ-work", &base]);
    commit_file(w, "landed.txt", "landed\n");
    let tip = commit_file(w, "a.txt", "tip\n");
    git_in(&w.project, &["checkout", "-q", "main"]);
    if integration {
        git_in(&w.project, &["branch", "integ", &tip]);
    }
    let clean = branch_from(w, &base, "h/clean", "c1.txt", "c1\n");
    let other = branch_from(w, &base, "h/other", "c3.txt", "c3\n");
    Repo {
        base,
        tip,
        clean,
        other,
    }
}

/// A world whose project holds a first commit, the NeXT-Flow profile and the fixture
/// repository.
fn repo_world(integration: bool) -> (World, Repo) {
    let w = world();
    fs::write(w.project.join("a.txt"), "a\n").unwrap();
    git_in(&w.project, &["add", "a.txt"]);
    git_in(&w.project, &["commit", "-q", "-m", "first"]);
    let cfg = moai_cli::state_root::path(&w.project, "project.yaml");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(&cfg, flow_profile()).unwrap();
    let r = repo(&w, integration);
    (w, r)
}

impl World {
    /// The hand-back note of `head`, without the receipt gate (the shape
    /// `card_wip_limit::hand_back` verifies): the note `newest_ready_head` reads, so the
    /// shared head rule finds the head.
    fn ready_note(&self, card: &str, head: &str) {
        crate::ready_receipt::add_note_unchecked(
            self.home.path(),
            "demo",
            card,
            &format!("LANE-READY-INTEGRATION {card} head={head}"),
        );
    }

    /// A card taken by `holder`, handed back with `head` and sent to review — the shape
    /// `card_wip_limit::handed_back` verifies.
    fn handed_back(&self, holder: &str, scope: &str, head: &str) -> String {
        let added = self.result(
            None,
            &["add", "--title", "t", "--scope", scope, "--ac", "fixture"],
        );
        let name = added["name"].as_str().unwrap().to_string();
        self.result(None, &["ready", &name]);
        self.result(Some(holder), &["take", &name]);
        self.ready_note(&name, head);
        self.result(Some(holder), &["review", &name, "--generation", "1"]);
        name
    }

    /// `card verdict` of `head` by the session `reviewer`, which never held the card; each
    /// call carries its own evidence, so none is a repeat (the shape
    /// `card_wip_limit::verdict` verifies).
    fn verdict(&self, reviewer: u64, card: &str, base: &str, head: &str, word: &str) {
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let evidence = format!(
            "read the diff, call {}",
            CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let got = self.result(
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
        assert_eq!(got["written"], serde_json::json!(true), "{got}");
    }

    /// One unanswered decision request on `card` (the shape `card_wip_limit::note_by`
    /// verifies: the note `card inbox` lists as waiting).
    fn decision_note(&self, card: &str) {
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let mut l = moai_cli::ledger::open_write(self.home.path(), "demo").unwrap();
        moai_cli::ledger::workflow::add_note(
            &mut l,
            id,
            "comment",
            "agent-1",
            None,
            "LANE-BLOCKED kind=decision which one?",
            None,
        )
        .unwrap();
    }
}

/// AC-9 (REQ-15): a review card whose hand-back head the integration tip already holds is
/// `landed_open` — landed by git, with no `card.landed` event — and the scan does not offer
/// it: the launch plans a fresh name.
#[test]
fn a_landed_review_card_without_a_landed_event_is_not_offered() {
    let (w, r) = repo_world(true);
    let card = w.handed_back(&sid(1), "src/landed/", &r.tip);
    w.ended_holder(NAME, &sid(1));
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), w.now())
        .expect("the scan reads the ledger");
    assert!(
        matches!(pick, Pick::None),
        "{card} is landed by the tip, not a resume: {pick:?}"
    );
}

/// AC-9 (REQ-15): a review card whose hand-back head carries the reviewer's newest PASS and
/// is not in the tip is `pass_unlanded` — the leader lands it, the lane does not resume it.
#[test]
fn a_pass_head_review_card_is_not_offered() {
    let (w, r) = repo_world(true);
    let card = w.handed_back(&sid(1), "src/passed/", &r.clean);
    w.verdict(7, &card, &r.base, &r.clean, "pass");
    w.ended_holder(NAME, &sid(1));
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), w.now())
        .expect("the scan reads the ledger");
    assert!(
        matches!(pick, Pick::None),
        "{card} waits for the landing, not a resume: {pick:?}"
    );
}

/// AC-9 (REQ-15): a review card whose READY note names the head and that carries no verdict
/// is `awaiting_audit` — the audit is the leader's work, not a lane's resume.
#[test]
fn an_awaiting_audit_review_card_is_not_offered() {
    let (w, r) = repo_world(true);
    let card = w.handed_back(&sid(1), "src/audit/", &r.clean);
    w.ended_holder(NAME, &sid(1));
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), w.now())
        .expect("the scan reads the ledger");
    assert!(
        matches!(pick, Pick::None),
        "{card} waits for the audit, not a resume: {pick:?}"
    );
}

/// AC-9 (REQ-15, the classification's first kind): an unanswered decision request is
/// `needs_decision`, and no kind after it is read; the scan does not offer the card.
#[test]
fn a_card_with_an_unanswered_decision_note_is_not_offered() {
    let (w, _r) = repo_world(true);
    let card = w.taken(&sid(1));
    w.decision_note(&card);
    w.ended_holder(NAME, &sid(1));
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), w.now())
        .expect("the scan reads the ledger");
    assert!(
        matches!(pick, Pick::None),
        "{card} waits for the decision, not a resume: {pick:?}"
    );
}

/// AC-9 (REQ-15, D-4): a review card whose head carries the reviewer's newest FAIL is `fail`
/// and stays offered — the repair is a lane's work.
#[test]
fn a_fail_head_review_card_is_offered() {
    let (w, r) = repo_world(true);
    let card = w.handed_back(&sid(1), "src/failed/", &r.other);
    w.verdict(7, &card, &r.base, &r.other, "fail");
    w.ended_holder(NAME, &sid(1));
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), w.now())
        .expect("the scan reads the ledger");
    match pick {
        Pick::One(c) => {
            assert_eq!(c.card, card, "the failed card is offered");
            assert_eq!(c.state, "review", "the failed card is in review");
        }
        other => panic!("the failed card is a resume: {other:?}"),
    }
}

/// AC-9 (REQ-16): with no integration branch the tip cannot be read, the kind stays UNKNOWN,
/// and the review card stays a candidate — an unreadable tip is never read as "landed".
#[test]
fn an_unreadable_tip_keeps_the_review_candidate() {
    let (w, r) = repo_world(false);
    let card = w.handed_back(&sid(1), "src/unread/", &r.tip);
    w.ended_holder(NAME, &sid(1));
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), w.now())
        .expect("the scan reads the ledger");
    match pick {
        Pick::One(c) => assert_eq!(c.card, card, "the candidate stays offered"),
        other => panic!("an unreadable tip keeps the candidate: {other:?}"),
    }
}

/// AC-9 (D-4, the SPEC Result note): an `active` card keeps `active_abandoned` whatever its
/// verdicts say — `fail` is a review kind — and stays offered without a git read.
#[test]
fn an_active_card_with_a_fail_verdict_is_still_offered() {
    let (w, r) = repo_world(true);
    let card = w.taken(&sid(1));
    w.verdict(7, &card, &r.base, &r.clean, "fail");
    w.ended_holder(NAME, &sid(1));
    let pick = resume_pick::scan_at(&w.project, Some(w.home.path()), w.now())
        .expect("the scan reads the ledger");
    match pick {
        Pick::One(c) => {
            assert_eq!(c.card, card, "the active card is offered");
            assert_eq!(c.state, "active", "the offered card stays active");
        }
        other => panic!("the active card is a resume: {other:?}"),
    }
}
