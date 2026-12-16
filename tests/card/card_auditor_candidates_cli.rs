//! The candidate rule for a card's auditor (SPEC-20261209-auditor-auto-assign): which registered
//! lane may audit a card, why another may not, and the assignment `card review` writes by it.
//!
//! Every test runs on a temporary HOME and a throwaway git repository (`git init` first, its
//! `.git` checked before anything else); the real ledger, registry and repository are never read
//! or written. Ledger rows are inserted with SQL where a case needs an exact holder or state, and
//! the commits of a READY range are real commits with `Moai-Session` trailers. The read command's
//! body is called as a library function (`moai_cli::card::auditor_candidates::candidates`), so the
//! rule is tested without the subcommand wiring; one test runs the subcommand itself.
#![cfg(unix)]

use crate::common;

use common::home::TempHome;
use moai_cli::card::auditor_candidates as rule;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
/// The author of the cards under test: it holds the card and is no registered lane.
const S_AUTHOR: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_ONE: &str = "11111111-0000-4000-8000-000000000001";
const S_TWO: &str = "22222222-0000-4000-8000-000000000002";
const S_THREE: &str = "33333333-0000-4000-8000-000000000003";
const S_FOUR: &str = "44444444-0000-4000-8000-000000000004";
const S_PREVIOUS: &str = "99999999-0000-4000-8000-000000000009";
/// A worktree key of a `Moai-Session` trailer value.
const KEY: &str = "0123456789ab";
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
    keys: std::cell::Cell<i64>,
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
            keys: std::cell::Cell::new(0),
        }
    }

    fn p(&self) -> String {
        self.project.to_str().unwrap().to_string()
    }

    /// `moai <args>` as the host session `session` (none: no session id at all).
    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env_remove(SESSION_VAR).env_remove("CODEX_THREAD_ID");
        if let Some(s) = session {
            cmd.env(SESSION_VAR, s);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    /// `moai card <args> --project <project>` as `session`.
    fn card_cmd(&self, session: Option<&str>, args: &[&str]) -> Output {
        let project = self.p();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &project]);
        self.run(session, &all)
    }

    /// An empty commit with a `Moai-Session` trailer (none without one) on the current branch;
    /// its full id.
    fn commit(&self, trailer: Option<&str>) -> String {
        let mut args = vec!["commit", "--allow-empty", "-q", "-m", "a change"];
        let block;
        if let Some(value) = trailer {
            block = format!("Moai-Session: {value}");
            args.extend_from_slice(&["-m", &block]);
        }
        git(&self.project, &args);
        git(&self.project, &["rev-parse", "HEAD"])
    }

    /// Registers the lane `name` for the host session `session`.
    fn lane(&self, name: &str, session: &str) {
        let project = self.p();
        let out = self.run(
            Some(session),
            &[
                "session-register",
                &project,
                "--name",
                name,
                "--mode",
                "agent",
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    fn entry_file(&self, name: &str) -> PathBuf {
        moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .ok()
            .flatten()
            .unwrap_or_else(|| self.sessions_dir().join(format!("{name}.json")))
    }

    /// Rewrites the entry of the lane `name` and stores it as `<name>.json`.
    fn edit_entry(&self, name: &str, edit: impl FnOnce(&mut Value)) {
        let file = self.entry_file(name);
        let mut v: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        edit(&mut v);
        let target = self.sessions_dir().join(format!("{name}.json"));
        if file != target {
            fs::remove_file(&file).unwrap();
        }
        fs::write(&target, serde_json::to_vec(&v).unwrap()).unwrap();
    }

    /// Adds `previous_sessions` to a registered entry, as `session-register --continue` leaves it.
    fn previous(&self, name: &str, previous: &[&str]) {
        self.edit_entry(name, |v| v["previous_sessions"] = json!(previous));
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

    fn assignments(&self, card: i64) -> Vec<(String, Value)> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare(
                "SELECT actor, payload FROM event WHERE card_id = ?1 \
                 AND kind = 'card.audit_assigned' ORDER BY event_id",
            )
            .unwrap();
        st.query_map([card], |r| {
            let payload: String = r.get(1)?;
            Ok((r.get(0)?, serde_json::from_str(&payload).unwrap()))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// A card with one open criterion, in `state`.
    fn card(&self, id: i64, state: &str) {
        self.sql(
            "INSERT INTO card (card_id, title, kind, state, priority, write_scope, created_by, \
             created_at, updated_at) VALUES (?1, ?2, 'research', ?3, 'p1', '[\"docs/a.md\"]', \
             'tester', 1, 2)",
            rusqlite::params![id, format!("card {id}"), state],
        );
        self.sql(
            "INSERT INTO card_ac (card_id, seq, text, status, updated_at) \
             VALUES (?1, 1, 'one criterion', 'open', 2)",
            rusqlite::params![id],
        );
    }

    fn reserve(&self, card: i64, generation: i64, holder: &str, status: &str) {
        self.sql(
            "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
             lease_until, updated_at, worktree, branch) \
             VALUES (?1, ?2, ?3, ?4, 100, 99999999999, 100, NULL, NULL)",
            rusqlite::params![card, generation, holder, status],
        );
    }

    /// A READY note of `card` that names `head` and `base`.
    fn ready(&self, card: i64, base: &str, head: &str) {
        self.sql(
            "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
             VALUES (?1, 'report', 'agent-1', 'local', ?2, 1000)",
            rusqlite::params![
                card,
                format!("LANE-READY-INTEGRATION C-{card} head={head}\nbase={base}\nchecks passed")
            ],
        );
    }

    /// A READY note in the exact shape `card submit` writes: `base: <40hex>` on its own
    /// line, then the branch and tier (src/card/submit.rs).
    fn ready_submit_form(&self, card: i64, base: &str, head: &str) {
        self.sql(
            "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
             VALUES (?1, 'report', 'agent-1', 'local', ?2, 1000)",
            rusqlite::params![
                card,
                format!(
                    "LANE-READY-INTEGRATION C-{card} head={head}\nbase: {base}\nbranch: card/x\ntier: 1\nchecks passed"
                )
            ],
        );
    }

    /// A `card.offer` event of the card: the holder offered it to `to`, who never accepted, so no
    /// reservation row names `to` (an offer moves no reservation row).
    fn offer_event(&self, card: i64, to: &str, kind: &str) {
        let n = self.keys.get() + 1;
        self.keys.set(n);
        self.sql(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, 400, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                format!("test-offer-{n}"),
                S_AUTHOR,
                card,
                kind,
                json!({"holder": S_AUTHOR, "generation": 1, "to": to}).to_string()
            ],
        );
    }

    /// A `card.audit_assigned` event of the card naming `auditor`.
    fn assign_event(&self, card: i64, auditor: &str) {
        let n = self.keys.get() + 1;
        self.keys.set(n);
        self.sql(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, 500, 'leader', ?2, 'card.audit_assigned', ?3)",
            rusqlite::params![
                format!("test-assign-{n}"),
                card,
                json!({"auditor": auditor, "by": "leader"}).to_string()
            ],
        );
    }

    /// The answer of the read command for `card`, called as a library function.
    fn answer(&self, card: i64) -> Value {
        rule::candidates(&self.project, self.home.path(), &format!("C-{card}"))
            .unwrap_or_else(|e| panic!("candidates of C-{card} failed: {e}"))
    }

    /// A card in `review` held by `S_AUTHOR` whose READY range is `base..head`.
    fn review_card(&self, id: i64, base: &str, head: &str) {
        self.card(id, "review");
        self.reserve(id, 1, S_AUTHOR, "held_for_review");
        self.ready(id, base, head);
    }

    /// A ready card made through the CLI; its number.
    fn cli_card(&self) -> i64 {
        let added = result(&self.card_cmd(
            None,
            &[
                "add", "--title", "fixture", "--kind", "task", "--scope", "apps/a/", "--ac",
                "fixture",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card_cmd(None, &["ready", &name]));
        name.trim_start_matches("C-").parse().unwrap()
    }
}

/// The lane names of a list of `{lane, …}` objects, in the order printed.
fn lanes(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap_or_else(|| panic!("the answer has no list of lanes: {list}"))
        .iter()
        .map(|x| x["lane"].as_str().unwrap().to_string())
        .collect()
}

/// The `lane -> reason` pairs of the excluded list, in the order printed.
fn reasons(answer: &Value) -> Vec<(String, String)> {
    answer["excluded"]
        .as_array()
        .unwrap_or_else(|| panic!("the answer has no excluded list: {answer}"))
        .iter()
        .map(|x| {
            (
                x["lane"].as_str().unwrap().to_string(),
                x["reason"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn reason_of(answer: &Value, lane: &str) -> Option<String> {
    reasons(answer)
        .into_iter()
        .find(|(l, _)| l == lane)
        .map(|(_, r)| r)
}

fn pair(lane: &str, reason: &str) -> (String, String) {
    (lane.to_string(), reason.to_string())
}

// ---- ac2: the holder of an earlier generation (today's case) ----------------------------------

/// AC-2 (REQ-2, REQ-10), today's case: a lane's session held the card in generation 1, the card was
/// released and taken by another session as generation 2 and sent to review; the first session's
/// lane is excluded as `author` and the READY of generation 2 never assigns it.
#[test]
fn ac2_the_holder_of_generation_one_never_reviews_generation_two() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    result(&w.card_cmd(Some(S_ONE), &["release", &name, "--generation", "1"]));
    result(&w.card_cmd(Some(S_TWO), &["take", &name]));
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    let head = w.commit(Some(S_TWO));
    w.ready(id, &w.base, &head);
    result(&w.card_cmd(Some(S_TWO), &["review", &name, "--generation", "2"]));

    let answer = w.answer(id);
    assert_eq!(
        reason_of(&answer, "agent-1").as_deref(),
        Some("author"),
        "{answer}"
    );
    assert_eq!(
        reason_of(&answer, "agent-2").as_deref(),
        Some("author"),
        "{answer}"
    );
    assert_eq!(lanes(&answer["candidates"]), vec!["agent-3"], "{answer}");

    let events = w.assignments(id);
    assert_eq!(events.len(), 1, "exactly one assignment: {events:?}");
    assert_eq!(events[0].1["auditor"], json!(S_THREE), "{events:?}");
    assert!(
        events.iter().all(|(_, p)| p["auditor"] != json!(S_ONE)),
        "the holder of generation 1 was assigned: {events:?}"
    );
}

/// AC-2 (REQ-2): a lane whose session has a reservation row of the card in any status that
/// leaves no active row (reclaimed, released) is excluded as `author`; a lane with none is the only candidate.
#[test]
fn ac2_a_lane_with_a_reservation_row_of_the_card_in_any_status_is_excluded_as_author() {
    let w = World::new();
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, 1, S_ONE, "reclaimed");
    w.reserve(1, 2, S_TWO, "released");
    w.reserve(1, 3, S_THREE, "released");
    w.reserve(1, 4, S_AUTHOR, "held_for_review");
    w.ready(1, &w.base, &head);
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    w.lane("agent-4", S_FOUR);
    let answer = w.answer(1);
    assert_eq!(
        reasons(&answer),
        vec![
            pair("agent-1", "author"),
            pair("agent-2", "author"),
            pair("agent-3", "author")
        ],
        "{answer}"
    );
    assert_eq!(lanes(&answer["candidates"]), vec!["agent-4"], "{answer}");
}

/// AC-2 (REQ-2): a lane that was offered the card is an author although it never accepted, so no
/// reservation row names it: an offer is an event only. A cancelled offer excludes it as well, and
/// an offer of another card does not.
#[test]
fn ac2_a_lane_that_was_offered_the_card_is_excluded_as_author_without_a_reservation_row() {
    let w = World::new();
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, 1, S_AUTHOR, "held_for_review");
    w.card(2, "active");
    w.reserve(2, 1, S_AUTHOR, "held");
    w.ready(1, &w.base, &head);
    w.offer_event(1, S_ONE, "card.offer");
    w.offer_event(1, S_TWO, "card.offer");
    w.offer_event(1, S_TWO, "card.offer_cancel");
    w.offer_event(2, S_THREE, "card.offer");
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    w.lane("agent-4", S_FOUR);
    let answer = w.answer(1);
    assert_eq!(
        reasons(&answer),
        vec![pair("agent-1", "author"), pair("agent-2", "author")],
        "{answer}"
    );
    assert_eq!(
        lanes(&answer["candidates"]),
        vec!["agent-3", "agent-4"],
        "{answer}"
    );
}

// ---- ac1: free lanes, order, busy -------------------------------------------------------------

/// AC-1 (REQ-1, REQ-9): of three live agent lanes the one that holds another card is excluded as
/// `busy`; the two free lanes are listed by the fewest review cards already assigned to them
/// without a verdict, then by name, so the lane with an open assignment comes second although its
/// name sorts first.
#[test]
fn ac1_free_lanes_are_listed_by_fewest_open_reviews_then_name_and_a_busy_lane_is_excluded() {
    let w = World::new();
    let head = w.commit(None);
    w.review_card(1, &w.base, &head);
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    // agent-3 holds another card.
    w.card(2, "active");
    w.reserve(2, 1, S_THREE, "held");
    // agent-1 already has an open assignment: a card in review, assigned, no verdict.
    w.card(5, "review");
    w.reserve(5, 1, S_AUTHOR, "held_for_review");
    w.assign_event(5, S_ONE);

    let answer = w.answer(1);
    assert_eq!(
        lanes(&answer["candidates"]),
        vec!["agent-2", "agent-1"],
        "{answer}"
    );
    assert_eq!(answer["candidates"][0]["session"], json!(S_TWO), "{answer}");
    assert_eq!(
        answer["candidates"][0]["open_assigned"],
        json!(0),
        "{answer}"
    );
    assert_eq!(
        answer["candidates"][1]["open_assigned"],
        json!(1),
        "{answer}"
    );
    assert_eq!(reasons(&answer), vec![pair("agent-3", "busy")], "{answer}");
    assert_eq!(answer["assigned"], Value::Null, "{answer}");
}

/// AC-1 (REQ-1, REQ-9): a card whose review already has a verdict no longer counts as an open
/// assignment of its lane, so that lane is first again by name.
#[test]
fn ac1_a_judged_assignment_is_not_open() {
    let w = World::new();
    let head = w.commit(None);
    w.review_card(1, &w.base, &head);
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.card(5, "review");
    w.reserve(5, 1, S_AUTHOR, "held_for_review");
    w.assign_event(5, S_ONE);
    w.sql(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES ('test-verdict-1', 500, ?1, 5, 'card.verdict', ?2)",
        rusqlite::params![
            S_ONE,
            json!({"head": head, "base": w.base, "verdict": "fail", "tier": 1,
                   "evidence": "read", "receipt": null, "reviewer": S_ONE})
            .to_string()
        ],
    );
    let answer = w.answer(1);
    assert_eq!(
        lanes(&answer["candidates"]),
        vec!["agent-1", "agent-2"],
        "{answer}"
    );
    assert_eq!(
        answer["candidates"][0]["open_assigned"],
        json!(0),
        "{answer}"
    );
}

/// AC-1 (REQ-1): a lane whose registry lease ended and a lane whose entry carries no host session
/// id are excluded (`lease_ended`, `no_session_id`); the live lane is the candidate.
#[test]
fn ac1_a_lane_with_an_ended_lease_or_no_session_id_is_excluded() {
    let w = World::new();
    let head = w.commit(None);
    w.review_card(1, &w.base, &head);
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    w.edit_entry("agent-1", |v| v["lease_until"] = json!(1));
    w.edit_entry("agent-2", |v| {
        v.as_object_mut().unwrap().remove("session");
    });
    let answer = w.answer(1);
    assert_eq!(
        reasons(&answer),
        vec![
            pair("agent-1", "lease_ended"),
            pair("agent-2", "no_session_id")
        ],
        "{answer}"
    );
    assert_eq!(lanes(&answer["candidates"]), vec!["agent-3"], "{answer}");
}

// ---- ac3: commit authors of the range ---------------------------------------------------------

/// AC-3 (REQ-3): a commit of `base..head` with `Moai-Session: <session>:<12hex>` and one with a bare
/// `Moai-Session: <session>` exclude their lanes as `commit_author`; the same lanes are eligible for
/// a card whose range holds none of their commits.
#[test]
fn ac3_a_trailer_with_or_without_a_worktree_key_excludes_the_lane_as_commit_author() {
    let w = World::new();
    let keyed = w.commit(Some(&format!("{S_ONE}:{KEY}")));
    let bare = w.commit(Some(S_TWO));
    let unsigned = w.commit(None);
    w.review_card(1, &w.base, &bare);
    w.review_card(2, &bare, &unsigned);
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    assert_ne!(keyed, bare);

    let first = w.answer(1);
    assert_eq!(
        reasons(&first),
        vec![
            pair("agent-1", "commit_author"),
            pair("agent-2", "commit_author")
        ],
        "{first}"
    );
    assert_eq!(lanes(&first["candidates"]), vec!["agent-3"], "{first}");
    assert_eq!(first["range"]["head"], json!(bare), "{first}");
    assert_eq!(first["range"]["base"], json!(w.base), "{first}");

    let second = w.answer(2);
    assert_eq!(
        lanes(&second["candidates"]),
        vec!["agent-1", "agent-2", "agent-3"],
        "{second}"
    );
    assert!(
        second["excluded"].as_array().unwrap().is_empty(),
        "{second}"
    );
}

/// AC-3 (REQ-3): a range git cannot read (a base that is no commit) names no commit author, so no
/// lane is a candidate; the answer carries the reason as `range_error` and each lane is excluded as
/// `range_unreadable`. The same holds for a READY note that names a head and no base.
#[test]
fn ac3_a_range_that_cannot_be_read_excludes_every_lane_as_range_unreadable() {
    let w = World::new();
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, 1, S_AUTHOR, "held_for_review");
    w.ready(1, "ffffffffffffffffffffffffffffffffffffffff", &head);
    w.card(2, "review");
    w.reserve(2, 1, S_AUTHOR, "held_for_review");
    w.sql(
        "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
         VALUES (2, 'report', 'agent-1', 'local', ?1, 1000)",
        rusqlite::params![format!(
            "LANE-READY-INTEGRATION C-2 head={head}\nchecks passed"
        )],
    );
    w.lane("agent-1", S_ONE);
    for card in [1, 2] {
        let answer = w.answer(card);
        assert!(
            answer["candidates"].as_array().unwrap().is_empty(),
            "{answer}"
        );
        assert_eq!(
            reasons(&answer),
            vec![pair("agent-1", "range_unreadable")],
            "{answer}"
        );
        assert!(answer["range_error"].is_string(), "{answer}");
    }
}

// ---- ac4: all sessions of a lane --------------------------------------------------------------

/// AC-4 (REQ-4): a lane whose previous session held the card and whose current session did not is
/// excluded as `author`; a lane with no previous session is judged by its current one.
#[test]
fn ac4_a_previous_session_that_held_the_card_excludes_the_lane_as_author() {
    let w = World::new();
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, 1, S_PREVIOUS, "released");
    w.reserve(1, 2, S_AUTHOR, "held_for_review");
    w.ready(1, &w.base, &head);
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.previous("agent-1", &[S_PREVIOUS]);
    let answer = w.answer(1);
    assert_eq!(
        reasons(&answer),
        vec![pair("agent-1", "author")],
        "{answer}"
    );
    assert_eq!(lanes(&answer["candidates"]), vec!["agent-2"], "{answer}");
}

/// AC-4 (REQ-4): a lane whose previous session wrote a commit of the range is a `commit_author`, and
/// a lane whose previous session holds another card is `busy`.
#[test]
fn ac4_every_session_of_a_lane_counts_for_commit_author_and_busy() {
    let w = World::new();
    let head = w.commit(Some(S_PREVIOUS));
    w.review_card(1, &w.base, &head);
    w.card(2, "active");
    w.reserve(2, 1, S_FOUR, "held");
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    w.previous("agent-1", &[S_PREVIOUS]);
    w.previous("agent-2", &[S_FOUR]);
    let answer = w.answer(1);
    assert_eq!(
        reasons(&answer),
        vec![pair("agent-1", "commit_author"), pair("agent-2", "busy")],
        "{answer}"
    );
    assert_eq!(lanes(&answer["candidates"]), vec!["agent-3"], "{answer}");
}

// ---- ac5: the read command writes nothing -----------------------------------------------------

/// AC-5 (REQ-5): the answer has `writes: false` and the ledger's event count is the same before and
/// after; a card with no READY note answers `no_ready_range` and an empty candidate list; the
/// assigned auditor is shown with the lease state of its lane.
#[test]
fn ac5_the_read_command_writes_nothing_and_a_card_without_a_ready_note_says_so() {
    let w = World::new();
    let head = w.commit(None);
    w.review_card(1, &w.base, &head);
    w.card(2, "review");
    w.reserve(2, 1, S_AUTHOR, "held_for_review");
    w.lane("agent-1", S_ONE);
    w.assign_event(1, S_ONE);
    let (events, notes) = (w.events(), w.count("SELECT count(*) FROM card_note"));

    let with_range = w.answer(1);
    assert_eq!(
        with_range["action"],
        json!("auditor-candidates"),
        "{with_range}"
    );
    assert_eq!(with_range["writes"], json!(false), "{with_range}");
    assert_eq!(with_range["range_note"], Value::Null, "{with_range}");
    assert_eq!(
        with_range["assigned"]["session"],
        json!(S_ONE),
        "{with_range}"
    );
    assert_eq!(
        with_range["assigned"]["lane"],
        json!("agent-1"),
        "{with_range}"
    );
    assert_eq!(
        with_range["assigned"]["lease"],
        json!("live"),
        "{with_range}"
    );

    let without = w.answer(2);
    assert_eq!(without["writes"], json!(false), "{without}");
    assert_eq!(without["range"], Value::Null, "{without}");
    assert_eq!(without["range_note"], json!("no_ready_range"), "{without}");
    assert!(
        without["candidates"].as_array().unwrap().is_empty(),
        "{without}"
    );
    assert_eq!(without["assigned"], Value::Null, "{without}");

    assert_eq!(w.events(), events, "the read command wrote an event");
    assert_eq!(
        w.count("SELECT count(*) FROM card_note"),
        notes,
        "the read command wrote a note"
    );
    assert!(w.assignments(2).is_empty());
}

/// C-942 (REQ-1, REQ-2): a READY note in the form `card submit` writes — `base: <40hex>` on
/// its own line — reads the base, so the lanes beside the author come back as candidates
/// instead of every lane being dropped as `range_unreadable`; the older `base=<40hex>` form
/// keeps answering the same.
#[test]
fn a_submit_form_ready_note_yields_candidates_and_the_equals_form_keeps_working() {
    let w = World::new();
    w.lane("agent-1", S_ONE);

    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, 1, S_AUTHOR, "held_for_review");
    w.ready_submit_form(1, &w.base, &head);
    let v = w.answer(1);
    assert_eq!(
        v["range_note"],
        Value::Null,
        "the submit-form base is read: {v}"
    );
    let names: Vec<&str> = v["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["lane"].as_str())
        .collect();
    assert!(
        names.contains(&"agent-1"),
        "a lane beside the author is a candidate: {v}"
    );

    let head2 = w.commit(None);
    w.card(2, "review");
    w.reserve(2, 1, S_AUTHOR, "held_for_review");
    w.ready(2, &w.base, &head2);
    let older = w.answer(2);
    assert_eq!(
        older["range_note"],
        Value::Null,
        "the older form keeps its base: {older}"
    );
    let older_names: Vec<&str> = older["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["lane"].as_str())
        .collect();
    assert!(
        older_names.contains(&"agent-1"),
        "the older form keeps its candidates: {older}"
    );
}

/// AC-5 (REQ-5): the subcommand `moai card auditor-candidates <card>` prints the same answer as the
/// library function and writes nothing (needs the subcommand wiring of `src/ops/card.rs`).
#[test]
fn ac5_the_subcommand_prints_the_answer_and_writes_nothing() {
    let w = World::new();
    let head = w.commit(None);
    w.review_card(1, &w.base, &head);
    w.lane("agent-1", S_ONE);
    let events = w.events();
    let printed = result(&w.card_cmd(None, &["auditor-candidates", "C-1"]));
    assert_eq!(printed["writes"], json!(false), "{printed}");
    assert_eq!(
        printed,
        w.answer(1),
        "the subcommand and the function agree"
    );
    assert_eq!(w.events(), events);
    // A source number is refused like `card show` roles do.
    let message = refusal(&w.card_cmd(None, &["auditor-candidates", "#12"]));
    assert!(message.contains("C-number"), "{message}");
}

// ---- ac7: the assignment written by card review -----------------------------------------------

/// AC-7 (REQ-7): after `card review` of a card with a READY note, exactly one `card.audit_assigned`
/// event names the first candidate (payload `by: auto`, actor `auto`); `card verdict` by another
/// session is refused as before and the assigned session's verdict is accepted.
#[test]
fn ac7_review_assigns_the_first_candidate_and_only_that_session_writes_the_verdict() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    let head = w.commit(Some(S_ONE));
    w.ready(id, &w.base, &head);
    let answer = result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
    assert_eq!(answer["auditor"]["assigned"], json!(S_TWO), "{answer}");
    assert_eq!(answer["auditor"]["by"], json!("auto"), "{answer}");

    let events = w.assignments(id);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, "auto", "{events:?}");
    assert_eq!(events[0].1["auditor"], json!(S_TWO), "{events:?}");
    assert_eq!(events[0].1["by"], json!("auto"), "{events:?}");
    assert_eq!(events[0].1["lane"], json!("agent-2"), "{events:?}");

    let verdict = |session: &str| {
        w.card_cmd(
            Some(session),
            &[
                "verdict",
                &name,
                "--head",
                &head,
                "--base",
                &w.base,
                "--verdict",
                "pass",
                "--tier",
                "1",
                "--evidence",
                "read the diff and ran the changed targets",
                "--receipt-head",
                &head,
                "--receipt-step",
                "test=0",
            ],
        )
    };
    let refused = refusal(&verdict(S_THREE));
    assert!(refused.contains(S_TWO), "{refused}");
    assert_eq!(
        w.count("SELECT count(*) FROM event WHERE kind = 'card.verdict'"),
        0
    );
    let accepted = result(&verdict(S_TWO));
    assert_eq!(accepted["written"], json!(true), "{accepted}");
}

/// AC-7 (REQ-7): `card review` of a card with no READY note assigns nothing and still succeeds.
#[test]
fn ac7_review_without_a_ready_note_assigns_nothing_and_succeeds() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    w.lane("agent-2", S_TWO);
    let answer = result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
    assert_eq!(answer["state"], json!("review"), "{answer}");
    assert_eq!(answer["auditor"]["assigned"], Value::Null, "{answer}");
    assert_eq!(
        answer["auditor"]["reason"],
        json!("no_ready_range"),
        "{answer}"
    );
    assert!(w.assignments(id).is_empty());
}

/// AC-7 (REQ-7): a card that already has an assignment is not assigned again by `card review`.
#[test]
fn ac7_a_card_that_already_has_an_assignment_is_not_reassigned() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    w.lane("agent-2", S_TWO);
    w.lane("agent-3", S_THREE);
    let head = w.commit(Some(S_ONE));
    w.ready(id, &w.base, &head);
    w.assign_event(id, S_THREE);
    let answer = result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
    assert_eq!(
        answer["auditor"]["reason"],
        json!("already_assigned"),
        "{answer}"
    );
    let events = w.assignments(id);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].1["auditor"], json!(S_THREE), "{events:?}");
}

/// A READY note of `card` for `head` that states `audit-tier: <tier>`.
fn ready_stating(w: &World, card: i64, head: &str, tier: u8) {
    w.sql(
        "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
         VALUES (?1, 'report', 'agent-1', 'local', ?2, 1000)",
        rusqlite::params![
            card,
            format!(
                "LANE-READY-INTEGRATION C-{card} head={head}\nbase={}\naudit-tier: {tier}\nleftovers: none\n",
                w.base
            )
        ],
    );
}

/// SPEC-20261212-low-tier-auto-landing REQ-5, REQ-6; SPEC-20261216-landing-ledger-rules REQ-3:
/// `card review` of a head that states tier 0 or 1, changes no floor path, and whose passing
/// card-set receipt routes it to land assigns no reviewer and says `below_tier_2`; a head that
/// states tier 2 still gets the first candidate.
#[test]
fn a_head_that_lands_on_its_check_result_gets_no_reviewer_and_a_tier_2_head_still_does() {
    for (stated, assigned) in [(0u8, false), (1, false), (2, true)] {
        let w = World::new();
        let id = w.cli_card();
        let name = format!("C-{id}");
        result(&w.card_cmd(Some(S_ONE), &["take", &name]));
        w.lane("agent-1", S_ONE);
        w.lane("agent-2", S_TWO);
        let head = w.commit(Some(S_ONE));
        ready_stating(&w, id, &head, stated);
        // A head that lands on its check result (SPEC-20261216-landing-ledger-rules REQ-3) holds
        // a passing card-set receipt; a tier 2 head is judged before the route reads it.
        if stated < 2 {
            receipt_worktree(&w, &head);
        }
        let answer = result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
        assert_eq!(answer["state"], json!("review"), "{answer}");
        if assigned {
            assert_eq!(
                answer["auditor"]["assigned"],
                json!(S_TWO),
                "tier {stated}: {answer}"
            );
            assert_eq!(w.assignments(id).len(), 1);
        } else {
            assert_eq!(
                answer["auditor"]["assigned"],
                Value::Null,
                "tier {stated}: {answer}"
            );
            assert_eq!(
                answer["auditor"]["reason"],
                json!("below_tier_2"),
                "{answer}"
            );
            assert!(w.assignments(id).is_empty());
        }
    }
}

/// SPEC-20261212-low-tier-auto-landing REQ-5: a head that states tier 0 but changes a tier 2
/// floor path (`CLAUDE.md`) is a tier 2 head by code and keeps its reviewer.
#[test]
fn a_head_stating_tier_0_that_changes_a_floor_path_keeps_its_reviewer() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    fs::write(w.project.join("CLAUDE.md"), "rules\n").unwrap();
    git(&w.project, &["add", "CLAUDE.md"]);
    git(
        &w.project,
        &[
            "commit",
            "-q",
            "-m",
            "floor",
            "-m",
            &format!("Moai-Session: {S_ONE}"),
        ],
    );
    let head = git(&w.project, &["rev-parse", "HEAD"]);
    ready_stating(&w, id, &head, 0);
    let answer = result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
    assert_eq!(answer["auditor"]["assigned"], json!(S_TWO), "{answer}");
}

/// AC-7 (REQ-7, REQ-8): an empty registry and a registry that cannot be read both assign nothing
/// and leave the review standing.
#[test]
fn ac7_an_empty_or_unreadable_registry_assigns_nothing_and_the_review_stands() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    let head = w.commit(Some(S_ONE));
    w.ready(id, &w.base, &head);
    result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
    assert!(w.assignments(id).is_empty(), "an empty registry assigned");

    let other = w.cli_card();
    let other_name = format!("C-{other}");
    result(&w.card_cmd(Some(S_FOUR), &["take", &other_name]));
    w.ready(other, &w.base, &head);
    // The registry folder is a regular file: the registry cannot be read.
    let sessions = w.sessions_dir();
    fs::create_dir_all(sessions.parent().unwrap()).unwrap();
    fs::write(&sessions, "not a folder").unwrap();
    let answer = result(&w.card_cmd(Some(S_FOUR), &["review", &other_name, "--generation", "1"]));
    assert_eq!(answer["state"], json!("review"), "{answer}");
    assert_eq!(answer["auditor"]["assigned"], Value::Null, "{answer}");
    assert_eq!(
        answer["auditor"]["reason"],
        json!("registry_unread"),
        "{answer}"
    );
    assert!(w.assignments(other).is_empty());
}

/// AC-7 (REQ-7, REQ-10): when every lane is an author or busy, `card review` writes no assignment
/// and says `no_candidate` with the excluded lanes.
#[test]
fn ac7_review_with_no_candidate_writes_nothing_and_names_the_excluded_lanes() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    w.card(900, "active");
    w.reserve(900, 1, S_TWO, "held");
    let head = w.commit(Some(S_ONE));
    w.ready(id, &w.base, &head);
    let answer = result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
    assert_eq!(answer["auditor"]["assigned"], Value::Null, "{answer}");
    assert_eq!(
        answer["auditor"]["reason"],
        json!("no_candidate"),
        "{answer}"
    );
    assert_eq!(
        reasons(&json!({"excluded": answer["auditor"]["excluded"]})),
        vec![pair("agent-1", "author"), pair("agent-2", "busy")],
        "{answer}"
    );
    assert!(w.assignments(id).is_empty());
}

// ---- the receipt route of a tier 0·1 head (SPEC-20261216-landing-ledger-rules REQ-3) ----------

/// A linked worktree at `head` that holds the passing card-set summary of that head, as a lane's
/// worktree does after its READY check (the shape the land-queue tests fake).
fn receipt_worktree(w: &World, head: &str) {
    let base = git(&w.project, &["rev-parse", &format!("{head}^")]);
    let at = fs::canonicalize(w.home.path())
        .unwrap()
        .join(format!("wt-{}", &head[..12]));
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            at.to_str().unwrap(),
            head,
        ],
    );
    let folder = at
        .join("target")
        .join(format!("check-affected-{}", &head[..12]));
    fs::create_dir_all(&folder).unwrap();
    let line = format!(
        "check-affected base={} head={} targets=3 scans=listed:0 selection=card diff_check=0 \
         fmt=0 test=0 result=PASS\n",
        &base[..12],
        &head[..12]
    );
    fs::write(folder.join("summary.txt"), line).unwrap();
}

/// SPEC-20261216-landing-ledger-rules REQ-3: a tier 0 head whose newest READY note names no
/// card-set receipt is held for a review, so `card review` auto-assigns the first candidate (one
/// `card.audit_assigned` event, `by: auto`) instead of going quiet as `below_tier_2`.
#[test]
fn review_receipt_held_a_tier_0_head_without_a_receipt_gets_a_reviewer() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    let head = w.commit(Some(S_ONE));
    ready_stating(&w, id, &head, 0);
    let answer = result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
    assert_eq!(answer["state"], json!("review"), "{answer}");
    assert_eq!(
        answer["auditor"]["assigned"],
        json!(S_TWO),
        "tier 0 without a receipt is held for a review: {answer}"
    );
    assert_eq!(answer["auditor"]["by"], json!("auto"), "{answer}");
    let events = w.assignments(id);
    assert_eq!(events.len(), 1, "exactly one assignment: {events:?}");
    assert_eq!(events[0].0, "auto", "{events:?}");
    assert_eq!(events[0].1["auditor"], json!(S_TWO), "{events:?}");
    assert_eq!(events[0].1["by"], json!("auto"), "{events:?}");
}

/// SPEC-20261216-landing-ledger-rules REQ-3: a tier 0 head whose passing card-set receipt stands
/// in a worktree of its own (and whose weakened-test scan reads clean) still lands on its check
/// result: no reviewer and no assignment, as today.
#[test]
fn review_receipt_clean_a_tier_0_head_with_a_passing_receipt_gets_no_reviewer() {
    let w = World::new();
    let id = w.cli_card();
    let name = format!("C-{id}");
    result(&w.card_cmd(Some(S_ONE), &["take", &name]));
    w.lane("agent-1", S_ONE);
    w.lane("agent-2", S_TWO);
    let head = w.commit(Some(S_ONE));
    ready_stating(&w, id, &head, 0);
    receipt_worktree(&w, &head);
    let answer = result(&w.card_cmd(Some(S_ONE), &["review", &name, "--generation", "1"]));
    assert_eq!(answer["state"], json!("review"), "{answer}");
    assert_eq!(
        answer["auditor"]["assigned"],
        Value::Null,
        "a clean receipt lands the head on its check result: {answer}"
    );
    assert!(
        w.assignments(id).is_empty(),
        "{:?}",
        w.assignments(id)
    );
}
