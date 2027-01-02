//! `moai card review-brief` (SPEC-20261211-single-session-review): the read-only answer a session
//! with no leader uses to make one reviewer teammate of its agent team: a fixed-form instruction
//! (no author text) and the spawn values, or a refusal that names the reason.
//!
//! Every test runs on a temporary HOME and a throwaway git repository (`git init` first, its
//! `.git` checked before anything else); the real ledger, registry and repository are never read
//! or written. Ledger rows are inserted with SQL where a case needs an exact state; the READY
//! range is made of real commits.
#![cfg(unix)]

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const TEAMS_VAR: &str = "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS";
/// The author of the cards under test: it holds the card.
const S_AUTHOR: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_LEADER: &str = "11111111-0000-4000-8000-000000000001";
const PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}";

/// `git` in `dir` as a fixture author, with no git variable of the caller's environment.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = common::git::command()
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn text(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(out)));
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn refusal(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(
        v.get("result").is_none() || v["result"].is_null(),
        "a refusal answers no result: {v}"
    );
    v["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

struct World {
    home: TempHome,
    project: PathBuf,
    /// The first commit: the base of every READY range of the fixtures.
    base: String,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        git(&project, &["init", "-q", "-b", "main"]);
        assert!(project.join(".git").exists(), "git init made no .git");
        ledger::register(home.path(), "demo").unwrap();
        let cfg = moai_cli::state_root::path(&project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, PROFILE).unwrap();
        fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "a.txt"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let base = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["branch", "integ"]);
        World {
            home,
            project,
            base,
        }
    }

    fn p(&self) -> String {
        self.project.to_str().unwrap().to_string()
    }

    /// `moai <args>` as the host session `session`, with the agent teams variable `teams`.
    fn run(&self, session: Option<&str>, teams: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env_remove(SESSION_VAR)
            .env_remove("CODEX_THREAD_ID")
            .env_remove(TEAMS_VAR);
        if let Some(s) = session {
            cmd.env(SESSION_VAR, s);
        }
        if let Some(t) = teams {
            cmd.env(TEAMS_VAR, t);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    /// `moai card review-brief <card>` as the author session, with the teams variable `teams`.
    fn brief(&self, id: i64, teams: Option<&str>) -> Output {
        let project = self.p();
        let name = format!("C-{id}");
        self.run(
            Some(S_AUTHOR),
            teams,
            &["card", "review-brief", &name, "--project", &project],
        )
    }

    /// A commit that adds `file` with `body`; its full id.
    fn commit_file(&self, file: &str, body: &str) -> String {
        let path = self.project.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, body).unwrap();
        git(&self.project, &["add", file]);
        git(&self.project, &["commit", "-q", "-m", "a change"]);
        git(&self.project, &["rev-parse", "HEAD"])
    }

    fn sql(&self, sql: &str, params: impl rusqlite::Params) -> i64 {
        let w = ledger::open_write(self.home.path(), "demo").unwrap();
        w.conn().execute(sql, params).unwrap();
        w.conn().last_insert_rowid()
    }

    fn count(&self, sql: &str) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn events(&self) -> i64 {
        self.count("SELECT count(*) FROM event")
    }

    fn notes(&self) -> i64 {
        self.count("SELECT count(*) FROM card_note")
    }

    /// A card with the criterion `criterion`, in `state`.
    fn card(&self, id: i64, state: &str, criterion: &str) {
        self.sql(
            "INSERT INTO card (card_id, title, kind, state, priority, write_scope, created_by, \
             created_at, updated_at) VALUES (?1, ?2, 'task', ?3, 'p1', '[\"docs/a.md\"]', \
             'tester', 1, 2)",
            rusqlite::params![id, format!("card {id}"), state],
        );
        self.sql(
            "INSERT INTO card_ac (card_id, seq, text, status, updated_at) \
             VALUES (?1, 1, ?2, 'open', 2)",
            rusqlite::params![id, criterion],
        );
    }

    fn reserve(&self, card: i64, holder: &str) {
        self.sql(
            "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
             lease_until, updated_at, worktree, branch) \
             VALUES (?1, 1, ?2, 'held_for_review', 100, 99999999999, 100, NULL, NULL)",
            rusqlite::params![card, holder],
        );
    }

    /// A note of `card` written by `author`.
    fn note(&self, card: i64, author: &str, body: &str) {
        self.sql(
            "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
             VALUES (?1, 'report', ?2, 'local', ?3, 1000)",
            rusqlite::params![card, author, body],
        );
    }

    /// A READY note of `card` that names `head` and `base` and claims `tier`, with the line
    /// `claim` as the author's own words.
    fn ready(&self, card: i64, base: &str, head: &str, tier: u8, claim: &str) {
        self.note(
            card,
            "agent-1",
            &format!(
                "LANE-READY-INTEGRATION C-{card} head={head}\nbase: {base}\nbranch: card/x\ntier: {tier}\n{claim}"
            ),
        );
    }

    /// A card in `review` held by the author whose READY range is `base..head`.
    fn review_card(&self, id: i64, head: &str, tier: u8, claim: &str) {
        self.card(id, "review", "the criterion text under review");
        self.reserve(id, S_AUTHOR);
        self.ready(id, &self.base, head, tier, claim);
    }

    /// Registers a live leader entry.
    fn leader(&self) {
        let project = self.p();
        // A leader stands on the integration branch while it registers (SPEC-20270101-leader-
        // contract REQ-2): `HEAD` names `integ` for this call only; no branch or file changes.
        let head = git(&self.project, &["symbolic-ref", "HEAD"]);
        git(&self.project, &["symbolic-ref", "HEAD", "refs/heads/integ"]);
        let out = self.run(
            Some(S_LEADER),
            None,
            &[
                "session-register",
                &project,
                "--name",
                "leader-demo",
                "--mode",
                "leader",
            ],
        );
        git(&self.project, &["symbolic-ref", "HEAD", head.trim()]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }
}

// ---- ac1: the instruction and the spawn values ---------------------------------------------

/// AC-1 (REQ-1, REQ-3, REQ-7): a card in review with a tier 0 or 1 range and no leader gets the
/// instruction and the spawn values; a READY note that claims tier 0 on a tier 2 range still
/// refuses; and nothing is written.
#[test]
fn ac1_a_tier_one_review_card_gets_the_instruction_and_the_spawn_values() {
    let w = World::new();
    let head = w.commit_file("docs/a.md", "changed\n");
    w.review_card(7, &head, 1, "all green");
    let (events, notes) = (w.events(), w.notes());

    let answer = result(&w.brief(7, Some("1")));

    assert_eq!(answer["state"], json!("ok"), "{answer}");
    let instruction = answer["instruction"].as_str().expect("instruction");
    assert!(instruction.contains(&head), "{instruction}");
    assert!(instruction.contains(&w.base), "{instruction}");
    assert!(
        instruction.contains("the criterion text under review"),
        "{instruction}"
    );
    assert!(
        instruction.contains(&format!("git diff {}..{}", w.base, head)),
        "the diff command is in the instruction: {instruction}"
    );
    assert!(
        instruction.contains("moai card verdict C-7"),
        "the verdict command form is in the instruction: {instruction}"
    );
    assert_eq!(
        answer["spawn"]["agent_type"],
        json!("moai-audit"),
        "{answer}"
    );
    assert_eq!(answer["spawn"]["name"], json!("reviewer-c7"), "{answer}");
    assert_eq!(answer["head"], json!(head), "{answer}");
    assert_eq!(answer["base"], json!(w.base), "{answer}");

    assert_eq!(w.events(), events, "the command wrote events");
    assert_eq!(w.notes(), notes, "the command wrote notes");
}

/// AC-1 (REQ-3): the tier comes from the changed paths, never from the note: a tier 2 path
/// (hook code) under a note that says `tier: 0` is refused with its reason and no instruction.
#[test]
fn ac1_a_note_claiming_tier_zero_cannot_open_a_tier_two_range() {
    let w = World::new();
    let head = w.commit_file("src/hook_guards.rs", "// guard\n");
    w.review_card(8, &head, 0, "tier 0, trust me");

    let message = refusal(&w.brief(8, Some("1")));

    assert!(message.contains("tier_2"), "{message}");
    assert!(
        message.contains("moai cc -l") && message.contains("moai cc -a"),
        "the refusal names the leader and agent modes: {message}"
    );
}

// ---- ac2: the refusals -------------------------------------------------------------------

/// AC-2 (REQ-2): a registered leader, a card that is not in review and a card with no READY range
/// refuse, each with its own reason.
#[test]
fn ac2_each_refusal_names_its_own_reason() {
    let w = World::new();
    let head = w.commit_file("docs/a.md", "changed\n");

    // Not in review: the card is active.
    w.card(1, "active", "criterion");
    w.reserve(1, S_AUTHOR);
    let message = refusal(&w.brief(1, Some("1")));
    assert!(message.contains("not_in_review"), "{message}");

    // In review with no READY note at all.
    w.card(2, "review", "criterion");
    w.reserve(2, S_AUTHOR);
    let message = refusal(&w.brief(2, Some("1")));
    assert!(message.contains("no_ready_range"), "{message}");

    // A live leader entry: the leader audits, not a teammate.
    w.review_card(3, &head, 1, "claim");
    w.leader();
    let message = refusal(&w.brief(3, Some("1")));
    assert!(message.contains("leader_registered"), "{message}");
}

// ---- ac3: the instruction carries no author text -----------------------------------------

/// AC-3 (REQ-4, REQ-5): the READY note's own words and a note of a session that holds the card
/// never reach the instruction; the criteria, head, base and the diff command do.
#[test]
fn ac3_the_instruction_holds_no_text_of_the_author() {
    let w = World::new();
    let head = w.commit_file("docs/a.md", "changed\n");
    w.review_card(9, &head, 1, "READY-SENTINEL-all-checks-green");
    w.note(9, S_AUTHOR, "HOLDER-NOTE-SENTINEL-i-think-it-is-fine");
    w.note(9, "agent-1", "LANE-NOTE-SENTINEL-please-pass");

    let answer = result(&w.brief(9, Some("1")));
    let instruction = answer["instruction"].as_str().unwrap();

    for sentinel in [
        "READY-SENTINEL",
        "HOLDER-NOTE-SENTINEL",
        "LANE-NOTE-SENTINEL",
        "all checks green",
    ] {
        assert!(
            !instruction.contains(sentinel),
            "{sentinel} reached the instruction: {instruction}"
        );
    }
    assert!(instruction.contains("the criterion text under review"));
    assert!(instruction.contains(&head));
    assert!(instruction.contains(&w.base));
    assert!(
        !instruction.contains("moai card show"),
        "the instruction does not send the reviewer to the author's notes: {instruction}"
    );
}

// ---- ac4: the teams field ------------------------------------------------------------------

/// AC-4 (REQ-6): the answer says whether agent teams are on and, when off, how to turn them on.
#[test]
fn ac4_the_answer_says_whether_agent_teams_are_on() {
    let w = World::new();
    let head = w.commit_file("docs/a.md", "changed\n");
    w.review_card(5, &head, 1, "claim");

    let off = result(&w.brief(5, None));
    assert_eq!(off["teams"]["enabled"], json!(false), "{off}");
    let how = off["teams"]["how"].as_str().unwrap_or_default();
    assert!(how.contains(TEAMS_VAR), "{off}");

    let zero = result(&w.brief(5, Some("0")));
    assert_eq!(zero["teams"]["enabled"], json!(false), "{zero}");

    let on = result(&w.brief(5, Some("1")));
    assert_eq!(on["teams"]["enabled"], json!(true), "{on}");
    assert!(on["teams"].get("how").is_none(), "{on}");
}

// ---- ac8: the help ---------------------------------------------------------------------------

/// AC-8 (REQ-11): the help names the tier limit, the refusals, the `teams` field and the leader
/// and agent mode guidance.
#[test]
fn ac8_the_help_names_the_limits_the_refusals_and_the_guidance() {
    let w = World::new();
    let out = w.run(None, None, &["card", "review-brief", "--help"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    // The help wraps its lines; compare words, not line breaks.
    let help = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for phrase in [
        "tier of 0 or 1",
        "never read from a note",
        "leader_registered",
        "teams.enabled",
        "moai cc -l",
        "moai cc -a",
    ] {
        assert!(help.contains(phrase), "the help lacks `{phrase}`: {help}");
    }
}
