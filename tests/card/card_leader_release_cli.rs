//! `moai card release --by leader` (SPEC-20261125-card-take-records-worktree, revision 2): the
//! confirmed leader session ends the reservation of another session, so the card goes back to
//! `ready` and any lane can take it again. It is no reclaim: no `card.reclaim` event is written
//! and the lifetime limit of three reclaims is not used.
//!
//! Every command runs the built binary against a temporary HOME and a temporary git repository
//! that holds the session registry; the real home state folder is not read or written. The session
//! registry is built only through `moai session-register`, an empty `<name>.live` file and the
//! registry-lease rewrite of `card_reclaim_early_cli`. The clock cannot be set, so a test that
//! needs a lease to end moves it in the ledger directly.
#![cfg(unix)]

use crate::common;

use common::git::{git, git_in};
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const REASON: &str = "the holder's terminal is gone and the card waits for a new lane";
const NAME: &str = "agent-1";
/// The session of the registered leader entry and the session that audits.
const LEADER: u64 = 100;
const AUDITOR: u64 = 7;

/// A well-formed session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

/// `C-12` as `12`.
fn id_of(card: &str) -> i64 {
    card.trim_start_matches("C-").parse().unwrap()
}

struct World {
    home: TempHome,
    /// The folder the commands run in: no git worktree.
    host: tempfile::TempDir,
    project: PathBuf,
    /// A worktree with its work pushed: clean.
    wt: PathBuf,
    path_env: std::ffi::OsString,
    /// The two commits of the project, for a verdict.
    base: String,
    head: String,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    // The project is a git repository: it holds the session registry and the commits a verdict
    // names.
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git_in(&project, &["add", "a.txt"]);
    git_in(&project, &["commit", "-q", "-m", "init"]);
    let base = git(&project, &["rev-parse", "HEAD"]);
    fs::write(project.join("b.txt"), "b\n").unwrap();
    git_in(&project, &["add", "b.txt"]);
    git_in(&project, &["commit", "-q", "-m", "the card's change"]);
    let head = git(&project, &["rev-parse", "HEAD"]);
    let host = tempfile::Builder::new()
        .prefix("moai-test-host-")
        .tempdir()
        .unwrap();
    let dir = host.path();
    let bare = dir.join("remote.git");
    fs::create_dir_all(&bare).unwrap();
    git_in(&bare, &["init", "-q", "--bare", "-b", "main"]);
    let wt = dir.join("wt");
    fs::create_dir_all(&wt).unwrap();
    git_in(&wt, &["init", "-q", "-b", "main"]);
    fs::write(wt.join("a.txt"), "a\n").unwrap();
    git_in(&wt, &["add", "a.txt"]);
    git_in(&wt, &["commit", "-q", "-m", "first"]);
    git_in(&wt, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git_in(&wt, &["push", "-q", "origin", "main"]);
    // The command runs with a clean environment; the registry lookup spawns `git`, so the
    // directory of this runner's `git` goes back into a minimal PATH.
    let git_dir = std::env::var_os("PATH")
        .and_then(|p| {
            std::env::split_paths(&p)
                .find(|d| d.join("git").is_file())
                .map(|d| d.into_os_string())
        })
        .unwrap_or_default();
    let mut path_env = git_dir;
    path_env.push(":/usr/bin:/bin");
    World {
        home,
        host,
        project,
        wt,
        path_env,
        base,
        head,
    }
}

impl World {
    /// `moai card <args> --project <project>`, as `session` (none: no session id).
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        let project = self.project.to_str().unwrap();
        all.extend_from_slice(&["--project", project]);
        let mut cmd = self.home.command(&all);
        // A folder that is no git worktree: nothing here records a worktree by itself.
        cmd.current_dir(self.host.path());
        cmd.env("PATH", &self.path_env);
        // A runner's own helper process whose working folder `/proc` refuses must not decide a
        // fixture's answer; a debug build skips it with this set (C-873, macOS `lsof` never
        // listed one). The product's rule (unreadable is unproven) is unchanged.
        cmd.env("MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE", "1");
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    /// `moai session-register` for `name` with `extra` options, as the host session `session`.
    fn register_with(&self, name: &str, session: &str, extra: &[&str]) {
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.arg("session-register")
            .arg(&self.project)
            .args(["--name", name])
            .args(extra)
            .env("HOME", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove(SESSION_VAR)
            .env_remove("CODEX_THREAD_ID")
            .env(SESSION_VAR, session);
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    fn register(&self, name: &str, session: &str) {
        self.register_with(name, session, &[]);
    }

    /// The registry entry of the leader window: name `leader`, mode `leader`.
    fn register_leader(&self, session: &str) {
        self.register_with("leader", session, &["--mode", "leader"]);
    }

    /// The state of a session whose launcher really ran and has exited: registered under
    /// `name`, a `.live` file nobody locks, and a registry lease that has ended.
    fn register_gone(&self, name: &str, session: &str) {
        self.register(name, session);
        fs::write(self.sessions_dir().join(format!("{name}.live")), b"").unwrap();
        self.set_registry_lease(name, -60);
    }

    /// Moves the registry lease of `name` to `offset` seconds from now (negative: ended).
    fn set_registry_lease(&self, name: &str, offset: i64) {
        // A session-id registration is filed under its session id: find the entry by its name.
        let file = moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .ok()
            .flatten()
            .unwrap_or_else(|| self.sessions_dir().join(format!("{name}.json")));
        let mut entry: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        let now = self.count("SELECT unixepoch()");
        entry["lease_until"] = json!(now + offset);
        fs::write(&file, serde_json::to_vec(&entry).unwrap()).unwrap();
    }

    /// A ready card taken by `holder` in the worktree `worktree` on the branch `main`.
    fn taken(&self, holder: &str, worktree: &Path, scope: &str) -> String {
        let added = result(&self.card(
            None,
            &["add", "--title", "t", "--scope", scope, "--ac", "fixture"],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        result(&self.take(holder, &name, worktree));
        name
    }

    fn take(&self, session: &str, card: &str, worktree: &Path) -> Output {
        self.card(
            Some(session),
            &[
                "take",
                card,
                "--worktree",
                worktree.to_str().unwrap(),
                "--branch",
                "main",
            ],
        )
    }

    /// `card review` by the holder at `generation`.
    fn review(&self, holder: &str, card: &str, generation: &str) {
        result(&self.card(Some(holder), &["review", card, "--generation", generation]));
    }

    /// A verdict of the auditor session on the card's two commits.
    fn verdict(&self, card: &str, word: &str) -> Output {
        self.card(
            Some(&sid(AUDITOR)),
            &[
                "verdict",
                card,
                "--head",
                &self.head,
                "--base",
                &self.base,
                "--verdict",
                word,
                "--tier",
                "1",
                "--evidence",
                "read the diff and the receipt",
                "--receipt-head",
                &self.head,
                "--receipt-step",
                "test=0",
            ],
        )
    }

    fn reclaim(&self, session: &str, card: &str, generation: &str) -> Output {
        self.card(
            Some(session),
            &[
                "reclaim",
                card,
                "--generation",
                generation,
                "--by",
                "leader",
                "--reason",
                REASON,
            ],
        )
    }

    /// `card release --by leader` as `session` (none: no session id).
    fn leader_release(&self, session: Option<&str>, card: &str, generation: &str) -> Output {
        self.card(
            session,
            &[
                "release",
                card,
                "--generation",
                generation,
                "--by",
                "leader",
                "--reason",
                REASON,
            ],
        )
    }

    /// The leader release by the session of the registered leader entry.
    fn release_as_leader(&self, card: &str, generation: &str) -> Output {
        self.leader_release(Some(&sid(LEADER)), card, generation)
    }

    fn rows(&self, sql: &str) -> Vec<Value> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l.conn().prepare(sql).unwrap();
        let n = st.column_count();
        st.query_map([], |r| {
            Ok(Value::Array(
                (0..n)
                    .map(|i| match r.get_ref(i).unwrap() {
                        rusqlite::types::ValueRef::Integer(v) => json!(v),
                        rusqlite::types::ValueRef::Text(t) => {
                            json!(String::from_utf8_lossy(t).to_string())
                        }
                        _ => Value::Null,
                    })
                    .collect(),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    fn count(&self, sql: &str) -> i64 {
        self.rows(sql)[0][0].as_i64().unwrap()
    }

    /// Every row of the tables a release could touch, as text.
    fn dump(&self) -> Vec<String> {
        let mut out = Vec::new();
        for table in [
            "card",
            "card_ac",
            "card_note",
            "reservation",
            "reservation_scope",
            "event",
        ] {
            for r in self.rows(&format!("SELECT * FROM {table} ORDER BY 1, 2")) {
                out.push(format!("{table}:{r}"));
            }
        }
        out
    }

    /// Runs `statement` against the ledger directly: the only way to end a lease (its length is
    /// at least 60 seconds) or to add a note without a pipe.
    fn sql(&self, statement: &str) {
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(statement)?;
            Ok(())
        })
        .unwrap();
    }

    /// Ends the lease of the card's reservation.
    fn end_lease(&self, card: &str) {
        self.sql(&format!(
            "UPDATE reservation SET lease_until = unixepoch() - 5 \
             WHERE card_id = {} AND status IN ('held', 'held_for_review')",
            id_of(card)
        ));
    }

    /// The payloads of the card's `card.release` events, oldest first.
    fn release_events(&self, card: &str) -> Vec<Value> {
        self.rows(&format!(
            "SELECT payload FROM event WHERE card_id = {} AND kind = 'card.release' \
             ORDER BY event_id",
            id_of(card)
        ))
        .iter()
        .map(|r| serde_json::from_str(r[0].as_str().unwrap()).unwrap())
        .collect()
    }

    /// The refusal `out` is a `conflict` that names `code` and says `conflict in`, and it wrote
    /// nothing. Returns the message.
    fn refused_and_unchanged(&self, out: Output, code: &str, before: &[String]) -> String {
        let (kind, message) = refusal(&out);
        assert_eq!(kind, "conflict", "{message}");
        assert!(message.contains(code), "{code}: {message}");
        assert!(message.contains("conflict in"), "conflict in: {message}");
        assert_eq!(&self.dump(), before, "a refusal wrote something");
        message
    }
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn result(out: &Output) -> Value {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// A refusal: exit 1, `ok` false; the kind and the message.
fn refusal(out: &Output) -> (String, String) {
    assert_eq!(
        out.status.code(),
        Some(1),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    (
        v["error"]["kind"].as_str().unwrap().to_string(),
        v["error"]["message"].as_str().unwrap().to_string(),
    )
}

fn sleeper_in(dir: &Path) -> Child {
    Command::new("sleep")
        .arg("30")
        .current_dir(dir)
        .stdin(Stdio::null())
        .spawn()
        .expect("start sleep")
}

/// AC-7 (REQ-8, REQ-12): the confirmed leader releases an `active` card and a `review` card of
/// other sessions whose leases ended. The reservation is `released`, the card `ready`, one
/// `card.release` event names the old holder, generation, lease end, `--by` and `--reason`, no
/// `card.reclaim` event is written, and notes and criteria stay. A verdict after the release of
/// the review card is still recorded and extends no lease.
#[test]
fn ac7_the_leader_releases_an_active_and_a_review_card_whose_lease_ended() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let active = w.taken(&sid(1), &w.wt, "src/active/");
    let review = w.taken(&sid(2), &w.wt, "src/review/");
    w.review(&sid(2), &review, "1");
    for card in [&active, &review] {
        w.sql(&format!(
            "INSERT INTO card_note (card_id, kind, author, body, created_at) \
             VALUES ({}, 'observation', 'agent-9', 'a note that stays', unixepoch())",
            id_of(card)
        ));
        w.end_lease(card);
    }
    let notes_before = w.rows("SELECT * FROM card_note ORDER BY 1");
    let criteria_before = w.rows("SELECT * FROM card_ac ORDER BY 1");
    assert_eq!(notes_before.len(), 2);
    assert_eq!(criteria_before.len(), 2);
    let reclaims = "SELECT count(*) FROM event WHERE kind = 'card.reclaim'";
    let reclaims_before = w.count(reclaims);
    let reservation_sql = |card: &str| {
        format!(
            "SELECT holder, generation, lease_until, worktree, branch FROM reservation \
             WHERE card_id = {}",
            id_of(card)
        )
    };

    for (card, holder, state_before) in [(&active, sid(1), "active"), (&review, sid(2), "review")] {
        let id = id_of(card);
        let state_sql = format!("SELECT state FROM card WHERE card_id = {id}");
        assert_eq!(w.rows(&state_sql), vec![json!([state_before])]);
        let reservation_before = w.rows(&reservation_sql(card));
        let events_before = w.count("SELECT count(*) FROM event");

        let got = result(&w.release_as_leader(card, "1"));
        assert_eq!(got["action"], json!("release"), "{got}");
        assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
        assert_eq!(
            w.rows(&format!(
                "SELECT status FROM reservation WHERE card_id = {id}"
            )),
            vec![json!(["released"])],
            "{card}"
        );
        assert_eq!(w.rows(&state_sql), vec![json!(["ready"])], "{card}");
        // The holder, generation, lease end, worktree and branch stay as the record.
        assert_eq!(w.rows(&reservation_sql(card)), reservation_before, "{card}");
        assert_eq!(
            w.count("SELECT count(*) FROM event"),
            events_before + 1,
            "exactly one new event for {card}"
        );

        let events = w.release_events(card);
        assert_eq!(events.len(), 1, "{card}: {events:?}");
        let payload = &events[0];
        for key in [
            "from_holder",
            "from_generation",
            "from_lease_until",
            "by",
            "reason",
            "card_state",
        ] {
            assert!(payload.get(key).is_some(), "{card}: no `{key}`: {payload}");
        }
        assert_eq!(payload["from_holder"], json!(holder), "{payload}");
        assert_eq!(payload["from_generation"], json!(1), "{payload}");
        assert_eq!(
            payload["from_lease_until"], reservation_before[0][2],
            "{payload}"
        );
        assert_eq!(payload["by"], json!("leader"), "{payload}");
        assert_eq!(payload["reason"], json!(REASON), "{payload}");
        assert!(
            payload.get("early_proof").is_none(),
            "an ended lease needs no proof: {payload}"
        );
    }

    assert_eq!(
        w.count(reclaims),
        reclaims_before,
        "a release is no reclaim: the counted total moved"
    );
    assert_eq!(w.count("SELECT count(*) FROM reservation"), 2);
    assert_eq!(w.rows("SELECT * FROM card_note ORDER BY 1"), notes_before);
    assert_eq!(w.rows("SELECT * FROM card_ac ORDER BY 1"), criteria_before);

    // The verdict still comes for the card that was in review, and it holds no lease.
    let review_reservation = w.rows(&reservation_sql(&review));
    let verdict = result(&w.verdict(&review, "pass"));
    assert_eq!(verdict["written"], json!(true), "{verdict}");
    assert_eq!(
        w.count(&format!(
            "SELECT count(*) FROM event WHERE card_id = {} AND kind = 'card.verdict'",
            id_of(&review)
        )),
        1
    );
    assert_eq!(
        w.count(&format!(
            "SELECT count(*) FROM reservation WHERE card_id = {} \
             AND status IN ('held', 'held_for_review', 'expired_candidate')",
            id_of(&review)
        )),
        0,
        "the verdict made a lease"
    );
    assert_eq!(w.rows(&reservation_sql(&review)), review_reservation);
}

/// A card taken by session 1 in the clean pushed worktree, with the leader registered.
fn live_card(w: &World) -> String {
    w.register_leader(&sid(LEADER));
    w.taken(&sid(1), &w.wt, "src/live/")
}

/// AC-8 (REQ-9, REQ-11): a reservation whose lease is live is released only when every proof of
/// the early reclaim holds, and the event carries `early_proof`; a missing proof refuses with
/// `lease_live`, names the first missing proof and writes nothing.
#[test]
fn ac8_a_live_lease_is_released_only_with_every_early_proof() {
    // Every proof holds: the launcher exited, the worktree is clean and pushed, nobody is in it.
    let w = world();
    let card = live_card(&w);
    w.register_gone(NAME, &sid(1));
    let lease = w.count("SELECT lease_until - unixepoch() FROM reservation WHERE card_id = 1");
    assert!(lease > 3000, "the lease is live: {lease} s left");
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["action"], json!("release"), "{got}");
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(
        w.rows("SELECT state FROM card WHERE card_id = 1"),
        vec![json!(["ready"])]
    );
    let events = w.release_events(&card);
    assert_eq!(events.len(), 1, "{events:?}");
    let proof = &events[0]["early_proof"];
    assert!(!proof.is_null(), "no early_proof in {}", events[0]);
    assert_eq!(events[0]["from_holder"], json!(sid(1)));
    assert_eq!(
        w.count("SELECT count(*) FROM event WHERE kind = 'card.reclaim'"),
        0
    );

    // The liveness of the holder is unknown: no registry entry names its session.
    let w = world();
    let card = live_card(&w);
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("liveness is unknown"), "{m}");

    // The launcher is still running: the entry names the holder and its lock is held.
    let w = world();
    let card = live_card(&w);
    w.register("agent-3", &sid(1));
    let held = moai_cli::session::lock_named_live(&w.sessions_dir(), "agent-3").unwrap();
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("launcher is still running"), "{m}");
    drop(held);

    // No `.live` file: a session registered with `session-register` alone never had a launcher.
    let w = world();
    let card = live_card(&w);
    w.register(NAME, &sid(1));
    w.set_registry_lease(NAME, -60);
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("no launcher lock file"), "{m}");

    // The launcher left a `.live` file but the registry lease of the session has not ended.
    let w = world();
    let card = live_card(&w);
    w.register(NAME, &sid(1));
    fs::write(w.sessions_dir().join(format!("{NAME}.live")), b"").unwrap();
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("has not ended"), "{m}");

    // The worktree holds an uncommitted change.
    let w = world();
    let card = live_card(&w);
    w.register_gone(NAME, &sid(1));
    fs::write(w.wt.join("new.txt"), "x\n").unwrap();
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("worktree dirty"), "{m}");

    // A process has the worktree as its working folder; once it is gone the release goes through.
    let w = world();
    let card = live_card(&w);
    w.register_gone(NAME, &sid(1));
    let before = w.dump();
    let mut inside = sleeper_in(&w.wt);
    let refused = w.release_as_leader(&card, "1");
    let _ = inside.kill();
    let _ = inside.wait();
    let m = w.refused_and_unchanged(refused, "lease_live", &before);
    assert!(m.contains("running process"), "{m}");
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
}

/// AC-9 (REQ-10): only the session of the live registered leader entry releases for the leader.
/// No entry, an entry of another session, a call with no session id, an entry whose lease ended
/// and an entry that is not in leader mode each refuse with `not_leader` and write nothing, even
/// though the lease of the card has ended.
#[test]
fn ac9_a_release_by_anyone_but_the_registered_leader_is_refused() {
    let ended_card = |w: &World| {
        let card = w.taken(&sid(1), &w.wt, "src/ended/");
        w.end_lease(&card);
        card
    };

    // No leader entry at all.
    let w = world();
    let card = ended_card(&w);
    let before = w.dump();
    w.refused_and_unchanged(w.release_as_leader(&card, "1"), "not_leader", &before);

    // A leader entry of another session.
    let w = world();
    let card = ended_card(&w);
    w.register_leader(&sid(LEADER));
    let before = w.dump();
    w.refused_and_unchanged(
        w.leader_release(Some(&sid(9)), &card, "1"),
        "not_leader",
        &before,
    );

    // A valid entry, and a call with no session id.
    let w = world();
    let card = ended_card(&w);
    w.register_leader(&sid(LEADER));
    let before = w.dump();
    w.refused_and_unchanged(w.leader_release(None, &card, "1"), "not_leader", &before);

    // An entry of the right session whose lease has ended.
    let w = world();
    let card = ended_card(&w);
    w.register_leader(&sid(LEADER));
    w.set_registry_lease("leader", -60);
    let before = w.dump();
    w.refused_and_unchanged(w.release_as_leader(&card, "1"), "not_leader", &before);

    // An entry named `leader` that is not in leader mode.
    let w = world();
    let card = ended_card(&w);
    w.register("leader", &sid(LEADER));
    let before = w.dump();
    w.refused_and_unchanged(w.release_as_leader(&card, "1"), "not_leader", &before);
}

/// SPEC-20261203-release-leader-name AC-3 (REQ-1, REQ-5, REQ-6): the leader entry registered
/// under its launcher name `leader-moai-adk` (mode `leader`, live) releases another lane's
/// reservation whose lease ended, and the card returns to `ready`; a call of another session is
/// still refused with `not_leader`, and that refusal wording pins no entry name (no `--name
/// leader` advice, D-3).
#[test]
fn card_release_succeeds_with_a_named_leader_entry_and_refuses_others() {
    let w = world();
    w.register_with("leader-moai-adk", &sid(LEADER), &["--mode", "leader"]);
    let card = w.taken(&sid(1), &w.wt, "src/named/");
    w.end_lease(&card);

    // The session of the live named entry releases the ended reservation.
    let id = id_of(&card);
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(
        w.rows(&format!(
            "SELECT status FROM reservation WHERE card_id = {id}"
        )),
        vec![json!(["released"])]
    );
    assert_eq!(
        w.rows(&format!("SELECT state FROM card WHERE card_id = {id}")),
        vec![json!(["ready"])]
    );

    // Another session still refuses, and the wording does not ask for the name `leader`.
    let before = w.dump();
    let m = w.refused_and_unchanged(
        w.leader_release(Some(&sid(9)), &card, "1"),
        "not_leader",
        &before,
    );
    assert!(!m.contains("--name leader"), "REQ-5, no name pin: {m}");
}

/// AC-10 (REQ-13): a card in `review` whose newest verdict is `pass` is not released, whether its
/// lease is live (every early proof holds, so only the verdict stops it) or ended. A `fail`
/// verdict does not stop the release.
#[test]
fn ac10_a_review_card_with_a_pass_verdict_is_not_released() {
    let w = world();
    w.register_leader(&sid(LEADER));

    // A live lease whose holder is proven gone.
    let live = w.taken(&sid(1), &w.wt, "src/live/");
    w.review(&sid(1), &live, "1");
    w.register_gone(NAME, &sid(1));
    result(&w.verdict(&live, "pass"));
    let lease = w.count(&format!(
        "SELECT lease_until - unixepoch() FROM reservation WHERE card_id = {}",
        id_of(&live)
    ));
    assert!(lease > 3000, "the lease is live: {lease} s left");
    let before = w.dump();
    w.refused_and_unchanged(w.release_as_leader(&live, "1"), "verdict_pass", &before);

    // An ended lease.
    let ended = w.taken(&sid(2), &w.wt, "src/ended/");
    w.review(&sid(2), &ended, "1");
    result(&w.verdict(&ended, "pass"));
    w.end_lease(&ended);
    let before = w.dump();
    w.refused_and_unchanged(w.release_as_leader(&ended, "1"), "verdict_pass", &before);

    // The other direction: the newest verdict is `fail`, so the ended lease is released.
    let failed = w.taken(&sid(3), &w.wt, "src/failed/");
    w.review(&sid(3), &failed, "1");
    result(&w.verdict(&failed, "fail"));
    w.end_lease(&failed);
    let got = result(&w.release_as_leader(&failed, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(
        w.rows(&format!(
            "SELECT state FROM card WHERE card_id = {}",
            id_of(&failed)
        )),
        vec![json!(["ready"])]
    );
}

/// AC-11 (REQ-14, REQ-16): a card with three counted reclaims refuses a fourth `card reclaim`,
/// and after the leader's release `card take` takes it as it takes any ready card. A holder's own
/// `card release` without `--by` is unchanged: it writes no `card.release` event.
#[test]
fn ac11_a_card_at_the_reclaim_limit_is_released_and_taken() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt, "src/limit/");
    let reclaims = "SELECT count(*) FROM event WHERE kind = 'card.reclaim'";
    for (generation, session) in [("1", 2), ("2", 3), ("3", 4)] {
        w.end_lease(&card);
        let got = result(&w.reclaim(&sid(session), &card, generation));
        assert_eq!(got["reservation"]["status"], json!("held"), "{got}");
    }
    assert_eq!(w.count(reclaims), 3);

    // The fourth reclaim is refused as before.
    w.end_lease(&card);
    let before = w.dump();
    w.refused_and_unchanged(w.reclaim(&sid(5), &card, "4"), "reclaim limit", &before);

    // A holder's own plain release is what it was: no `--by`, no `card.release` event.
    let own = w.taken(&sid(8), &w.wt, "src/own/");
    let got = result(&w.card(Some(&sid(8)), &["release", &own, "--generation", "1"]));
    assert_eq!(got["action"], json!("release"), "{got}");
    assert_eq!(got["state"], json!("ready"), "{got}");
    assert!(w.release_events(&own).is_empty());

    // The leader releases the card at the limit: no reclaim is counted, and a lane takes it.
    let got = result(&w.release_as_leader(&card, "4"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(w.count(reclaims), 3, "the release used a reclaim");
    let taken = result(&w.take(&sid(6), &card, &w.wt));
    assert_eq!(taken["reservation"]["status"], json!("held"), "{taken}");
    assert_eq!(taken["reservation"]["holder"], json!(sid(6)), "{taken}");
    assert_eq!(w.count(reclaims), 3);
}

/// The text of a skill file of this repository.
fn skill_text(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("skills/moai/workflows")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// SPEC-20261214-gone-holder-handover AC-7 (REQ-11): the lane restart paragraph says to adopt in
/// every card worktree also when `--continue` is refused.
#[test]
fn resumed_lane_text_the_agent_workflow_adopts_when_continue_is_refused() {
    let text = skill_text("agent.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let sentence = "A refused `--continue` does not stop this: run \
                    `moai card adopt <card> --generation <g>` in each card's worktree anyway";
    assert!(text.contains(sentence), "{sentence}");
}

/// AC-12 (REQ-15): the leader workflow names the leader release (a line with `card release` and
/// `--by leader`, because `--by leader` alone is in the `card land` step), its three refusal
/// codes, the reclaim limit and the `card take` that follows; the agent workflow names
/// `--by leader` and the limit exit.
#[test]
fn ac12_the_workflow_texts_name_the_leader_release_and_its_refusals() {
    let leader = skill_text("leader.md");
    let work = skill_text("agent.md");
    let mut missing = Vec::new();
    if !leader
        .lines()
        .any(|l| l.contains("card release") && l.contains("--by leader"))
    {
        missing.push("leader.md: a line with `card release` and `--by leader`".to_string());
    }
    for needle in ["not_leader", "lease_live", "verdict_pass", "card take"] {
        if !leader.contains(needle) {
            missing.push(format!("leader.md: `{needle}`"));
        }
    }
    if !(leader.contains("reclaim_limit") || leader.contains("reclaim limit")) {
        missing.push("leader.md: `reclaim_limit` (or `reclaim limit`)".to_string());
    }
    for needle in ["--by leader", "reclaim_limit"] {
        if !work.contains(needle) {
            missing.push(format!("agent.md: `{needle}`"));
        }
    }
    assert!(
        missing.is_empty(),
        "the skill text lacks: {}",
        missing.join("; ")
    );
}

/// The start of process `pid` in the form the host writes to its session record: `ps -o lstart=`
/// in UTC.
fn process_start_utc(pid: u32) -> String {
    let out = Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "lstart="])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .expect("run ps");
    assert!(out.status.success(), "ps -p {pid}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Ends a helper process and waits for it, so its pid no longer runs.
fn reap(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

impl World {
    /// The host's session record folder under the temporary HOME: the default config root.
    fn host_sessions(&self) -> PathBuf {
        self.home.path().join(".claude").join("sessions")
    }

    /// A host session record that names `session` for process `pid` and `start`.
    fn host_record(&self, session: &str, pid: u32, start: &str) {
        let dir = self.host_sessions();
        fs::create_dir_all(&dir).unwrap();
        let record = json!({"sessionId": session, "pid": pid, "procStart": start});
        fs::write(
            dir.join(format!("{pid}.json")),
            serde_json::to_vec(&record).unwrap(),
        )
        .unwrap();
    }

    /// A host record that names `session` for the running `child`, with its real start.
    fn host_record_of(&self, session: &str, child: &Child) -> String {
        let start = process_start_utc(child.id());
        self.host_record(session, child.id(), &start);
        start
    }

    /// Rewrites the `previous_sessions` of the entry of lane `name`.
    fn set_previous_sessions(&self, name: &str, previous: &[String]) {
        let file = moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .ok()
            .flatten()
            .unwrap();
        let mut entry: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        entry["previous_sessions"] = json!(previous);
        fs::write(&file, serde_json::to_vec(&entry).unwrap()).unwrap();
    }

    /// The payloads of the card's events of `kind`, oldest first.
    fn payloads(&self, card: &str, kind: &str) -> Vec<Value> {
        self.rows(&format!(
            "SELECT payload FROM event WHERE card_id = {} AND kind = '{kind}' ORDER BY event_id",
            id_of(card)
        ))
        .iter()
        .map(|r| serde_json::from_str(r[0].as_str().unwrap()).unwrap())
        .collect()
    }

    /// A card taken by `sid(1)` while a host process of that session ran; the process has ended
    /// by the time this returns. The leader is registered; no entry names the holder.
    fn card_of_an_exited_host(&self, scope: &str) -> String {
        self.register_leader(&sid(LEADER));
        let mut host = sleeper_in(self.host.path());
        self.host_record_of(&sid(1), &host);
        let card = self.taken(&sid(1), &self.wt, scope);
        reap(&mut host);
        card
    }
}

/// SPEC-20261206-lane-restart-takeover AC-3 (REQ-5, REQ-6): a take records the pid and the start
/// of the host process whose session record names the caller, and when that process has ended the
/// leader releases the live reservation with no registry entry and no `.live` file of the holder.
#[test]
fn holder_process_that_exited_is_released_without_a_registry_entry() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let mut host = sleeper_in(w.host.path());
    let start = w.host_record_of(&sid(1), &host);
    let card = w.taken(&sid(1), &w.wt, "src/exited/");

    let reserve = w.payloads(&card, "reserve");
    assert_eq!(reserve.len(), 1, "{reserve:?}");
    assert_eq!(
        reserve[0]["host_process"],
        json!({"pid": host.id(), "start": start}),
        "REQ-5: the take records the host process: {}",
        reserve[0]
    );

    reap(&mut host);
    let lease = w.count("SELECT lease_until - unixepoch() FROM reservation WHERE card_id = 1");
    assert!(lease > 3000, "the lease is live: {lease} s left");
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(
        w.rows("SELECT state FROM card WHERE card_id = 1"),
        vec![json!(["ready"])]
    );
    let events = w.release_events(&card);
    assert_eq!(events.len(), 1, "{events:?}");
    let proof = &events[0]["early_proof"];
    assert_eq!(proof["liveness"], json!("host-process-exited"), "{proof}");
    assert_eq!(proof["host_process"]["pid"], json!(host.id()), "{proof}");
    assert_eq!(
        w.count("SELECT count(*) FROM event WHERE kind = 'card.reclaim'"),
        0
    );
}

/// AC-3 (REQ-6, REQ-7): a registry entry that names the holder and whose lease runs, or whose
/// launcher lock is held, keeps today's proofs even when the recorded process has ended.
#[test]
fn holder_process_exited_but_a_registry_entry_of_the_holder_runs_is_refused() {
    // The entry of the holder has a running lease.
    let w = world();
    let card = w.card_of_an_exited_host("src/lease/");
    w.register(NAME, &sid(1));
    w.set_registry_lease(NAME, 3600);
    let before = w.dump();
    w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);

    // The launcher of the holder's entry is running: its lock is held.
    let w = world();
    let card = w.card_of_an_exited_host("src/lock/");
    w.register("agent-3", &sid(1));
    let held = moai_cli::session::lock_named_live(&w.sessions_dir(), "agent-3").unwrap();
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("launcher is still running"), "{m}");
    drop(held);
}

/// AC-3 (REQ-6): a new launcher of the same lane name, whose entry names another session and lists
/// the holder only as a previous session, does not keep the exited holder's reservation.
#[test]
fn holder_process_exited_is_released_beside_a_new_launcher_of_the_same_name() {
    let w = world();
    let card = w.card_of_an_exited_host("src/renamed/");
    w.register(NAME, &sid(9));
    w.set_previous_sessions(NAME, &[sid(1)]);
    w.set_registry_lease(NAME, 3600);
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(got["early_proof"]["liveness"], json!("host-process-exited"));
}

/// AC-3 (REQ-7): a recorded process that still runs is no proof: with no registry entry the
/// release is refused with today's answer.
#[test]
fn holder_process_that_still_runs_is_refused() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let mut host = sleeper_in(w.host.path());
    w.host_record_of(&sid(1), &host);
    let card = w.taken(&sid(1), &w.wt, "src/runs/");
    let before = w.dump();
    let refused = w.release_as_leader(&card, "1");
    reap(&mut host);
    let m = w.refused_and_unchanged(refused, "lease_live", &before);
    assert!(m.contains("liveness is unknown"), "{m}");

    // The same with the host's session record gone: the recorded process alone says it runs.
    let w = world();
    w.register_leader(&sid(LEADER));
    let mut host = sleeper_in(w.host.path());
    w.host_record_of(&sid(1), &host);
    let card = w.taken(&sid(1), &w.wt, "src/runs-alone/");
    fs::remove_file(w.host_sessions().join(format!("{}.json", host.id()))).unwrap();
    let before = w.dump();
    let refused = w.release_as_leader(&card, "1");
    reap(&mut host);
    let m = w.refused_and_unchanged(refused, "lease_live", &before);
    assert!(m.contains("liveness is unknown"), "{m}");
}

/// AC-3 (REQ-6, REQ-7): the recorded process has ended, but a host session record names the same
/// session id for a process that runs (the conversation was resumed in another process): refused.
#[test]
fn holder_process_session_alive_in_a_host_record_is_refused() {
    let w = world();
    let card = w.card_of_an_exited_host("src/resumed/");
    let mut resumed = sleeper_in(w.host.path());
    w.host_record_of(&sid(1), &resumed);
    let before = w.dump();
    let refused = w.release_as_leader(&card, "1");
    reap(&mut resumed);
    w.refused_and_unchanged(refused, "lease_live", &before);
    // Once that process has ended too, the release goes through.
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
}

/// AC-3 (REQ-6): a host record that names the session for a pid that runs now with another start
/// is a reused pid, not the session: the exited holder is released.
#[test]
fn holder_process_reused_pid_does_not_keep_the_reservation() {
    let w = world();
    let card = w.card_of_an_exited_host("src/reused/");
    let mut other = sleeper_in(w.host.path());
    w.host_record(&sid(1), other.id(), "Mon Jan  1 00:00:00 2001");
    let got = result(&w.release_as_leader(&card, "1"));
    reap(&mut other);
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
}

/// AC-3 (REQ-5, REQ-7; D-4): a take with no readable host record, or with a record whose start
/// does not match its process, records nothing, and a reservation with nothing recorded is not
/// released: the answer is today's.
#[test]
fn holder_process_nothing_recorded_is_refused() {
    // No host record at all.
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt, "src/none/");
    let reserve = w.payloads(&card, "reserve");
    assert!(reserve[0]["host_process"].is_null(), "{}", reserve[0]);
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("liveness is unknown"), "{m}");

    // A record whose start is not the start of its process: not comparable, so blank.
    let w = world();
    w.register_leader(&sid(LEADER));
    let mut host = sleeper_in(w.host.path());
    w.host_record(&sid(1), host.id(), "Mon Jan  1 00:00:00 2001");
    let card = w.taken(&sid(1), &w.wt, "src/stale/");
    let reserve = w.payloads(&card, "reserve");
    assert!(reserve[0]["host_process"].is_null(), "{}", reserve[0]);
    reap(&mut host);
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("liveness is unknown"), "{m}");
}

/// AC-3 (REQ-6): the worktree proofs stay: a process whose working folder is the worktree keeps
/// the reservation even when the host process has ended.
#[test]
fn holder_process_exited_with_a_process_in_the_worktree_is_refused() {
    let w = world();
    let card = w.card_of_an_exited_host("src/inside/");
    let before = w.dump();
    let mut inside = sleeper_in(&w.wt);
    let refused = w.release_as_leader(&card, "1");
    reap(&mut inside);
    let m = w.refused_and_unchanged(refused, "lease_live", &before);
    assert!(m.contains("running process"), "{m}");
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
}

/// AC-3 (REQ-5): a renew and a reclaim record the host process of their caller too, and the
/// renew replaces the process the take recorded.
#[test]
fn holder_process_is_recorded_by_renew_and_reclaim() {
    let w = world();
    let mut first = sleeper_in(w.host.path());
    w.host_record_of(&sid(1), &first);
    let card = w.taken(&sid(1), &w.wt, "src/renew/");
    reap(&mut first);

    // The conversation continues in another process.
    fs::remove_file(w.host_sessions().join(format!("{}.json", first.id()))).unwrap();
    let mut second = sleeper_in(w.host.path());
    let start = w.host_record_of(&sid(1), &second);
    result(&w.card(Some(&sid(1)), &["renew", &card, "--generation", "1"]));
    let renews = w.payloads(&card, "renew");
    assert_eq!(renews.len(), 1, "{renews:?}");
    assert_eq!(
        renews[0]["host_process"],
        json!({"pid": second.id(), "start": start}),
        "{}",
        renews[0]
    );

    // Another session reclaims the card after the lease: its process is recorded.
    w.end_lease(&card);
    let mut third = sleeper_in(w.host.path());
    let start = w.host_record_of(&sid(2), &third);
    result(&w.reclaim(&sid(2), &card, "1"));
    let reclaims = w.payloads(&card, "card.reclaim");
    assert_eq!(reclaims.len(), 1, "{reclaims:?}");
    assert_eq!(
        reclaims[0]["host_process"],
        json!({"pid": third.id(), "start": start}),
        "{}",
        reclaims[0]
    );
    reap(&mut second);
    reap(&mut third);
}

/// Every file below `dir` outside `.git`, as (relative path, bytes), sorted.
fn files_below(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path.strip_prefix(root).unwrap().to_path_buf();
                out.push((rel, fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// What a release must leave alone in a worktree: its files, HEAD, status and stash list.
#[derive(Debug, PartialEq, Eq)]
struct TreeState {
    files: Vec<(PathBuf, Vec<u8>)>,
    head: String,
    status: String,
    stashes: String,
}

fn tree_state(dir: &Path) -> TreeState {
    TreeState {
        files: files_below(dir),
        head: git(dir, &["rev-parse", "HEAD"]),
        status: git(dir, &["status", "--porcelain=v1", "--untracked-files=all"]),
        stashes: git(dir, &["stash", "list"]),
    }
}

impl World {
    /// Leaves committed (unpushed) and uncommitted work in the worktree: a new commit, a changed
    /// tracked file and an untracked file.
    fn leave_work_in_wt(&self) {
        fs::write(self.wt.join("c.txt"), "committed\n").unwrap();
        git_in(&self.wt, &["add", "c.txt"]);
        git_in(&self.wt, &["commit", "-q", "-m", "unpushed work"]);
        fs::write(self.wt.join("a.txt"), "a changed\n").unwrap();
        fs::write(self.wt.join("d.txt"), "draft\n").unwrap();
    }

    /// A second git checkout that no reservation records, for a take that names another folder.
    fn other_checkout(&self) -> PathBuf {
        let other = self.host.path().join("other");
        fs::create_dir_all(&other).unwrap();
        git_in(&other, &["init", "-q", "-b", "main"]);
        other
    }

    /// The refusal of a take that pins the worktree: a conflict that names the pinned worktree and
    /// branch, and it wrote nothing.
    fn refused_by_the_pin(&self, out: Output, before: &[String]) -> String {
        let m = self.refused_and_unchanged(out, "handed over", before);
        assert!(
            m.contains(self.wt.to_str().unwrap()),
            "pinned worktree: {m}"
        );
        assert!(m.contains("main"), "pinned branch: {m}");
        m
    }

    /// A card whose exited holder left committed and uncommitted work in the worktree, released
    /// by the leader.
    fn handed_over_card(&self, scope: &str) -> String {
        let card = self.card_of_an_exited_host(scope);
        self.leave_work_in_wt();
        result(&self.release_as_leader(&card, "1"));
        card
    }
}

/// SPEC-20261206-lane-restart-takeover AC-4 (REQ-8): the holder's process has exited and the
/// worktree holds a commit and uncommitted changes, with another branch's stash entry beside them.
/// The leader's release goes through without touching a file: the files, HEAD, status and stash
/// list are the same afterwards, and the event marks the worktree and branch as handed over.
#[test]
fn handover_pin_releases_committed_and_uncommitted_work_in_place() {
    let w = world();
    let card = w.card_of_an_exited_host("src/handover/");
    // A stash entry of another branch stays where it is; one of the reserved branch would refuse.
    git_in(&w.wt, &["checkout", "-q", "-b", "side"]);
    fs::write(w.wt.join("a.txt"), "side draft\n").unwrap();
    git_in(&w.wt, &["stash", "push", "-q", "-m", "side-draft"]);
    git_in(&w.wt, &["checkout", "-q", "main"]);
    w.leave_work_in_wt();
    let before = tree_state(&w.wt);
    assert!(before.stashes.contains("side-draft"), "{}", before.stashes);
    assert!(before.status.contains("d.txt"), "{}", before.status);
    let events = w.count("SELECT count(*) FROM event");

    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(
        tree_state(&w.wt),
        before,
        "the release changed the worktree"
    );
    assert_eq!(w.count("SELECT count(*) FROM event"), events + 1);
    assert_eq!(
        w.rows("SELECT state FROM card WHERE card_id = 1"),
        vec![json!(["ready"])]
    );
    let released = w.release_events(&card);
    assert_eq!(released.len(), 1, "{released:?}");
    assert_eq!(
        released[0]["handed_over"],
        json!({"worktree": w.wt.to_str().unwrap(), "branch": "main"}),
        "{}",
        released[0]
    );
    let handover = &released[0]["early_proof"]["handover"];
    assert_eq!(handover["uncommitted"], json!(2), "{handover}");
    assert_eq!(handover["unpushed"], json!(1), "{handover}");
    assert_eq!(
        w.count("SELECT count(*) FROM event WHERE kind = 'card.reclaim'"),
        0
    );
}

/// SPEC-20261209-card-rescue-wip AC-6 (REQ-11, REQ-12): a holder whose launcher exited (no host
/// process recorded) while its lease runs: the leader's release keeps the commit that is on no
/// remote in the same worktree without touching a file, names it as `kept_commits`, and marks the
/// worktree and branch as handed over; an uncommitted change beside it is refused as before, with
/// the way out named.
#[test]
fn a_launcher_proof_releases_unpushed_commits_in_place_as_kept_commits() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt, "src/kept/");
    w.register_gone(NAME, &sid(1));
    fs::write(w.wt.join("c.txt"), "committed\n").unwrap();
    git_in(&w.wt, &["add", "c.txt"]);
    git_in(&w.wt, &["commit", "-q", "-m", "unpushed work"]);
    let commit = git(&w.wt, &["rev-parse", "HEAD"]);

    // An uncommitted change beside the commit is refused, and the refusal names `card rescue`.
    fs::write(w.wt.join("a.txt"), "a changed\n").unwrap();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("uncommitted"), "{m}");
    assert!(m.contains("card rescue"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);

    // The same worktree with that change committed: released in place, the commit kept.
    git_in(&w.wt, &["commit", "-q", "-a", "-m", "second unpushed work"]);
    let second = git(&w.wt, &["rev-parse", "HEAD"]);
    let tree = tree_state(&w.wt);
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(got["kept_commits"]["count"], json!(2), "{got}");
    assert_eq!(
        got["kept_commits"]["ids"],
        json!([second.trim(), commit.trim()]),
        "{got}"
    );
    assert_eq!(tree_state(&w.wt), tree, "the release changed the worktree");
    let released = w.release_events(&card);
    assert_eq!(released.len(), 1, "{released:?}");
    assert_eq!(
        released[0]["early_proof"]["liveness"],
        json!("launcher-exited")
    );
    assert_eq!(released[0]["early_proof"]["handover"]["unpushed"], json!(2));
    assert_eq!(
        released[0]["early_proof"]["handover"]["uncommitted"],
        json!(0)
    );
    assert_eq!(
        released[0]["handed_over"],
        json!({"worktree": w.wt.to_str().unwrap(), "branch": "main"}),
        "{}",
        released[0]
    );
}

/// AC-4 (REQ-9): with committed and uncommitted work in the worktree, every other missing proof
/// still refuses with `lease_live`, names the proof, and writes nothing to the ledger or the
/// worktree.
#[test]
fn handover_pin_refuses_when_any_other_proof_is_missing() {
    // A process has the worktree as its working folder.
    let w = world();
    let card = w.card_of_an_exited_host("src/h-proc/");
    w.leave_work_in_wt();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let mut inside = sleeper_in(&w.wt);
    let refused = w.release_as_leader(&card, "1");
    reap(&mut inside);
    let m = w.refused_and_unchanged(refused, "lease_live", &before);
    assert!(m.contains("running process"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);

    // A stash entry of the reserved branch would be orphaned.
    let w = world();
    let card = w.card_of_an_exited_host("src/h-stash/");
    w.leave_work_in_wt();
    git_in(&w.wt, &["stash", "push", "-q", "-u", "-m", "own-draft"]);
    fs::write(w.wt.join("e.txt"), "more\n").unwrap();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("stash entr"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);

    // An ignored file somebody kept out of git may be a draft.
    let w = world();
    let card = w.card_of_an_exited_host("src/h-ignored/");
    w.leave_work_in_wt();
    let exclude = w.wt.join(".git").join("info").join("exclude");
    fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    fs::write(&exclude, "notes.tmp\n").unwrap();
    fs::write(w.wt.join("notes.tmp"), "keep\n").unwrap();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("ignored entry"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);

    // The holder's recorded process still runs.
    let w = world();
    w.register_leader(&sid(LEADER));
    let mut host = sleeper_in(w.host.path());
    w.host_record_of(&sid(1), &host);
    let card = w.taken(&sid(1), &w.wt, "src/h-runs/");
    w.leave_work_in_wt();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let refused = w.release_as_leader(&card, "1");
    reap(&mut host);
    let m = w.refused_and_unchanged(refused, "lease_live", &before);
    assert!(m.contains("liveness is unknown"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);

    // Nothing was recorded about the holder's process.
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt, "src/h-none/");
    w.leave_work_in_wt();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("liveness is unknown"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);
}

/// AC-4 (REQ-9): a worktree that is not on the reserved branch, or a reservation that records no
/// branch, is never handed over: `lease_live` and nothing written.
#[test]
fn handover_pin_work_on_another_branch_is_lease_live() {
    // The worktree is on another branch.
    let w = world();
    let card = w.card_of_an_exited_host("src/h-branch/");
    git_in(&w.wt, &["checkout", "-q", "-b", "other"]);
    w.leave_work_in_wt();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("not on the reserved branch"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);

    // HEAD is detached.
    let w = world();
    let card = w.card_of_an_exited_host("src/h-detached/");
    git_in(&w.wt, &["checkout", "-q", "--detach"]);
    w.leave_work_in_wt();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("not on the reserved branch"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);

    // The reservation records no branch.
    let w = world();
    w.register_leader(&sid(LEADER));
    let mut host = sleeper_in(w.host.path());
    w.host_record_of(&sid(1), &host);
    let added = result(&w.card(
        None,
        &[
            "add",
            "--title",
            "t",
            "--scope",
            "src/h-nobranch/",
            "--ac",
            "fixture",
        ],
    ));
    let card = added["name"].as_str().unwrap().to_string();
    result(&w.card(None, &["ready", &card]));
    result(&w.card(
        Some(&sid(1)),
        &["take", &card, "--worktree", w.wt.to_str().unwrap()],
    ));
    reap(&mut host);
    w.leave_work_in_wt();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "lease_live", &before);
    assert!(m.contains("records no branch"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);
}

/// AC-4 (REQ-10): the next take of a handed-over card names the pinned worktree and branch; another
/// folder or another branch is refused with a message that names the pinned ones and writes
/// nothing, and the pinned pair is accepted.
#[test]
fn handover_pin_next_take_must_use_the_pinned_worktree_and_branch() {
    let w = world();
    let card = w.handed_over_card("src/pin/");
    let other = w.other_checkout();
    let before = w.dump();

    // Another worktree, the pinned branch.
    w.refused_by_the_pin(w.take(&sid(2), &card, &other), &before);
    // The pinned worktree, another branch.
    let elsewhere = w.card(
        Some(&sid(2)),
        &[
            "take",
            &card,
            "--worktree",
            w.wt.to_str().unwrap(),
            "--branch",
            "elsewhere",
        ],
    );
    w.refused_by_the_pin(elsewhere, &before);

    // The pinned pair is accepted and keeps the files where they are.
    let tree = tree_state(&w.wt);
    let got = result(&w.take(&sid(2), &card, &w.wt));
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");
    assert_eq!(
        got["reservation"]["worktree"],
        json!(w.wt.to_str().unwrap())
    );
    assert_eq!(got["reservation"]["branch"], json!("main"));
    assert_eq!(tree_state(&w.wt), tree);
}

/// AC-4 (REQ-10): a take that names no worktree and no branch continues in the pinned ones.
#[test]
fn handover_pin_take_without_a_worktree_uses_the_pinned_one() {
    let w = world();
    let card = w.handed_over_card("src/pin-fill/");
    let got = result(&w.card(Some(&sid(2)), &["take", &card]));
    assert_eq!(
        got["reservation"]["worktree"],
        json!(w.wt.to_str().unwrap())
    );
    assert_eq!(got["reservation"]["branch"], json!("main"));
    let warnings = got["warnings"].to_string();
    assert!(!warnings.contains("records no worktree"), "{warnings}");
}

/// AC-4 (REQ-10): once the handed-over folder is gone the normal rules apply.
#[test]
fn handover_pin_ends_when_the_folder_is_gone() {
    let w = world();
    let card = w.handed_over_card("src/pin-gone/");
    let other = w.other_checkout();
    fs::remove_dir_all(&w.wt).unwrap();
    let got = result(&w.take(&sid(2), &card, &other));
    assert_eq!(
        got["reservation"]["worktree"],
        json!(other.to_str().unwrap())
    );
}

/// AC-4 (REQ-8, REQ-10): a release that hands nothing over pins nothing: a clean worktree, and a
/// dirty one whose lease had ended (no early proof was used).
#[test]
fn handover_pin_a_release_that_hands_nothing_over_pins_nothing() {
    let w = world();
    let card = w.card_of_an_exited_host("src/pin-clean/");
    result(&w.release_as_leader(&card, "1"));
    let released = w.release_events(&card);
    assert!(released[0].get("handed_over").is_none(), "{}", released[0]);
    let other = w.other_checkout();
    let got = result(&w.take(&sid(2), &card, &other));
    assert_eq!(
        got["reservation"]["worktree"],
        json!(other.to_str().unwrap())
    );

    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt, "src/pin-ended/");
    w.leave_work_in_wt();
    w.end_lease(&card);
    result(&w.release_as_leader(&card, "1"));
    let released = w.release_events(&card);
    assert!(released[0].get("handed_over").is_none(), "{}", released[0]);
    let other = w.other_checkout();
    result(&w.take(&sid(2), &card, &other));
}

/// AC-4: `card reclaim` is as it was: a worktree with uncommitted changes refuses the takeover,
/// with a live lease and with an ended one, and nothing is written.
#[test]
fn handover_pin_card_reclaim_still_refuses_a_dirty_worktree() {
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.taken(&sid(1), &w.wt, "src/reclaim/");
    w.register_gone(NAME, &sid(1));
    w.leave_work_in_wt();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "worktree dirty", &before);
    assert!(m.contains("uncommitted"), "{m}");

    w.end_lease(&card);
    let before = w.dump();
    let m = w.refused_and_unchanged(w.reclaim(&sid(2), &card, "1"), "worktree dirty", &before);
    assert!(m.contains("uncommitted"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);
}

// ---- a holder with no recorded host process (SPEC-20261214-gone-holder-handover) ---------------

/// A helper process that is ended and waited for when it goes out of scope.
struct Reaped(Child);

impl Drop for Reaped {
    fn drop(&mut self) {
        reap(&mut self.0);
    }
}

impl World {
    /// The leader registered, with the host record its running process writes: what shows that
    /// this config folder is where the host records its sessions.
    fn leader_with_a_host_record(&self) -> Reaped {
        self.register_leader(&sid(LEADER));
        let leader = Reaped(sleeper_in(self.host.path()));
        self.host_record_of(&sid(LEADER), &leader.0);
        leader
    }

    /// A card of `sid(1)`, which has no host record: nothing is recorded about its process.
    fn card_of_an_unrecorded_holder(&self, scope: &str) -> String {
        let card = self.taken(&sid(1), &self.wt, scope);
        let reserve = self.payloads(&card, "reserve");
        assert!(reserve[0]["host_process"].is_null(), "{}", reserve[0]);
        card
    }

    /// The leader's release is refused with `lease_live`, its message names `why`, and neither the
    /// ledger nor the worktree changed.
    fn absent_refused(&self, card: &str, why: &str) -> String {
        let (before, tree) = (self.dump(), tree_state(&self.wt));
        let out = self.release_as_leader(card, "1");
        let m = self.refused_and_unchanged(out, "lease_live", &before);
        assert!(m.contains(why), "{why}: {m}");
        assert_eq!(tree_state(&self.wt), tree, "a refusal changed the worktree");
        m
    }
}

/// SPEC-20261214-gone-holder-handover AC-1 (REQ-1, REQ-2, REQ-3): the leader releases an `active`
/// and a `review` card inside their leases when nothing was recorded about the holder's process
/// and nothing shows the holder. The event names `host-session-absent` and the reason; the files,
/// HEAD, status and stash list of the worktree stay, and a commit on no remote stays there.
#[test]
fn gone_holder_released_active_and_review_cards_inside_the_lease() {
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let active = w.card_of_an_unrecorded_holder("src/gone-active/");
    let review = w.taken(&sid(2), &w.wt, "src/gone-review/");
    w.review(&sid(2), &review, "1");
    // A stash entry of another branch and a commit on no remote stay where they are.
    git_in(&w.wt, &["checkout", "-q", "-b", "side"]);
    fs::write(w.wt.join("a.txt"), "side draft\n").unwrap();
    git_in(&w.wt, &["stash", "push", "-q", "-m", "side-draft"]);
    git_in(&w.wt, &["checkout", "-q", "main"]);
    fs::write(w.wt.join("c.txt"), "committed\n").unwrap();
    git_in(&w.wt, &["add", "c.txt"]);
    git_in(&w.wt, &["commit", "-q", "-m", "unpushed work"]);
    let commit = git(&w.wt, &["rev-parse", "HEAD"]);
    let tree = tree_state(&w.wt);
    assert!(tree.stashes.contains("side-draft"), "{}", tree.stashes);

    for (card, holder) in [(&active, sid(1)), (&review, sid(2))] {
        let id = id_of(card);
        let lease = w.count(&format!(
            "SELECT lease_until - unixepoch() FROM reservation WHERE card_id = {id}"
        ));
        assert!(lease > 3000, "the lease is live: {lease} s left");
        let got = result(&w.release_as_leader(card, "1"));
        assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
        assert_eq!(got["kept_commits"]["ids"], json!([commit.trim()]), "{got}");
        assert_eq!(
            w.rows(&format!("SELECT state FROM card WHERE card_id = {id}")),
            vec![json!(["ready"])]
        );
        let events = w.release_events(card);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0]["from_holder"], json!(holder), "{}", events[0]);
        assert_eq!(events[0]["reason"], json!(REASON), "{}", events[0]);
        let proof = &events[0]["early_proof"];
        assert_eq!(proof["liveness"], json!("host-session-absent"), "{proof}");
        assert_eq!(proof["processes_in_worktree"], json!(0), "{proof}");
        assert_eq!(proof["handover"]["uncommitted"], json!(0), "{proof}");
        assert_eq!(proof["handover"]["unpushed"], json!(1), "{proof}");
        assert_eq!(tree_state(&w.wt), tree, "the release changed the worktree");
    }
    assert_eq!(
        w.count("SELECT count(*) FROM event WHERE kind = 'card.reclaim'"),
        0
    );
}

/// SPEC-20261214-gone-holder-handover AC-1 (REQ-2): what does not hold the holder does not stop
/// the release: a record of the holder whose pid was reused, an entry that lists the holder only
/// as a previous session and whose lease ended, and a live entry of another session.
#[test]
fn gone_holder_released_beside_records_and_entries_that_do_not_hold_it() {
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-beside/");
    let other = Reaped(sleeper_in(w.host.path()));
    w.host_record(&sid(1), other.0.id(), "Mon Jan  1 00:00:00 2001");
    w.register("agent-2", &sid(9));
    w.set_previous_sessions("agent-2", &[sid(1)]);
    w.set_registry_lease("agent-2", -60);
    w.register(NAME, &sid(8));
    w.set_registry_lease(NAME, 3600);
    let tree = tree_state(&w.wt);
    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(got["reservation"]["status"], json!("released"), "{got}");
    assert_eq!(
        got["early_proof"]["liveness"],
        json!("host-session-absent"),
        "{got}"
    );
    assert_eq!(got["early_proof"]["worktree"], json!("clean"), "{got}");
    assert!(got["early_proof"].get("handover").is_none(), "{got}");
    let released = w.release_events(&card);
    assert!(released[0].get("handed_over").is_none(), "{}", released[0]);
    assert_eq!(tree_state(&w.wt), tree);
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-2, REQ-4): without a host record of the leader's
/// own running process a missing record of the holder shows nothing.
#[test]
fn gone_holder_refused_without_the_leaders_own_record() {
    const WHY: &str = "no host record of this leader session";
    let w = world();
    w.register_leader(&sid(LEADER));
    let card = w.card_of_an_unrecorded_holder("src/gone-noleader/");
    let m = w.absent_refused(&card, WHY);
    assert!(m.contains("liveness is unknown"), "{m}");

    // A record of the leader for a process that has ended is no running record.
    let mut ended = sleeper_in(w.host.path());
    w.host_record_of(&sid(LEADER), &ended);
    reap(&mut ended);
    w.absent_refused(&card, WHY);

    // With the leader's running record the same card is released: that was the missing part.
    let running = Reaped(sleeper_in(w.host.path()));
    w.host_record_of(&sid(LEADER), &running.0);
    result(&w.release_as_leader(&card, "1"));
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-2, REQ-4): a host record that names the holder
/// for a process that runs, or whose start cannot be compared, refuses.
#[test]
fn gone_holder_refused_when_a_host_record_names_the_holder() {
    const WHY: &str = "a host session record names the holder";
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-record/");
    let holder = Reaped(sleeper_in(w.host.path()));
    w.host_record_of(&sid(1), &holder.0);
    w.absent_refused(&card, WHY);

    // The same record without `procStart`: nothing to compare the start with.
    let record = json!({"sessionId": sid(1), "pid": holder.0.id()});
    fs::write(
        w.host_sessions().join(format!("{}.json", holder.0.id())),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();
    w.absent_refused(&card, WHY);
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-2, REQ-4): a registry entry that names the holder
/// as its session, a live entry that lists it as a previous one, and a registry that cannot be
/// read each refuse.
#[test]
fn gone_holder_refused_when_a_registry_entry_names_the_holder() {
    const WHY: &str = "names the holder session";
    // The entry's session is the holder, its lease ended and it never had a launcher.
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-entry/");
    w.register(NAME, &sid(1));
    w.set_registry_lease(NAME, -60);
    w.absent_refused(&card, WHY);

    // A live entry of another session lists the holder as a previous one.
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-previous/");
    w.register(NAME, &sid(9));
    w.set_previous_sessions(NAME, &[sid(1)]);
    w.set_registry_lease(NAME, 3600);
    w.absent_refused(&card, WHY);

    // An entry file that cannot be read as an entry: the leader confirmation, which reads the
    // same registry first, already refuses, and nothing is written.
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-broken/");
    fs::write(w.sessions_dir().join("broken.json"), "{").unwrap();
    let before = w.dump();
    let m = w.refused_and_unchanged(w.release_as_leader(&card, "1"), "not_leader", &before);
    assert!(m.contains("is invalid"), "{m}");
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-3, REQ-4): an uncommitted change, a stash entry of
/// the reserved branch and an ignored draft each refuse; nothing is handed over.
#[test]
fn gone_holder_refused_over_work_in_the_worktree() {
    let gone = |scope: &str| {
        let w = world();
        let leader = w.leader_with_a_host_record();
        let card = w.card_of_an_unrecorded_holder(scope);
        (w, leader, card)
    };

    let (w, _leader, card) = gone("src/gone-dirty/");
    fs::write(w.wt.join("a.txt"), "a changed\n").unwrap();
    w.absent_refused(&card, "uncommitted change");

    let (w, _leader, card) = gone("src/gone-untracked/");
    fs::write(w.wt.join("new.txt"), "x\n").unwrap();
    w.absent_refused(&card, "uncommitted change");

    let (w, _leader, card) = gone("src/gone-stash/");
    fs::write(w.wt.join("a.txt"), "own draft\n").unwrap();
    git_in(&w.wt, &["stash", "push", "-q", "-m", "own-draft"]);
    w.absent_refused(&card, "stash entr");

    // The stash is of the reserved branch and HEAD has moved to another one since.
    let (w, _leader, card) = gone("src/gone-stash-aside/");
    fs::write(w.wt.join("a.txt"), "own draft\n").unwrap();
    git_in(&w.wt, &["stash", "push", "-q", "-m", "own-draft"]);
    git_in(&w.wt, &["checkout", "-q", "-b", "aside"]);
    w.absent_refused(&card, "stash entr");

    let (w, _leader, card) = gone("src/gone-ignored/");
    let exclude = w.wt.join(".git").join("info").join("exclude");
    fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    fs::write(&exclude, "notes.tmp\n").unwrap();
    fs::write(w.wt.join("notes.tmp"), "keep\n").unwrap();
    w.absent_refused(&card, "ignored entry");
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-3, REQ-4): a process whose working folder is the
/// worktree refuses.
#[test]
fn gone_holder_refused_with_a_process_in_the_worktree() {
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-inside/");
    let inside = Reaped(sleeper_in(&w.wt));
    w.absent_refused(&card, "running process");
    drop(inside);
    result(&w.release_as_leader(&card, "1"));
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-3): the process that stands in the worktree is a
/// child of a compound shell command whose own working folder is elsewhere.
#[test]
fn gone_holder_refused_with_a_child_of_a_compound_command_in_the_worktree() {
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-compound/");
    let ready = w.host.path().join("child-ready");
    // A group of its own, so the shell and its child are ended together.
    let mut shell = Command::new("sh")
        .args([
            "-c",
            "(cd \"$1\" && : > \"$2\" && exec sleep 30); true",
            "sh",
        ])
        .arg(&w.wt)
        .arg(&ready)
        .current_dir(w.host.path())
        .stdin(Stdio::null())
        .process_group(0)
        .spawn()
        .expect("start sh");
    let started = std::time::Instant::now();
    while !ready.exists() && started.elapsed() < std::time::Duration::from_secs(20) {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let child_stands_in_it = ready.exists();
    let (before, tree) = (w.dump(), tree_state(&w.wt));
    let refused = w.release_as_leader(&card, "1");
    let group = libc::pid_t::try_from(shell.id()).unwrap();
    // SAFETY: `kill` takes two integers and touches no memory; the group is the one started above.
    unsafe { libc::kill(-group, libc::SIGKILL) };
    let _ = shell.wait();
    assert!(child_stands_in_it, "the child never reached the worktree");
    let m = w.refused_and_unchanged(refused, "lease_live", &before);
    assert!(m.contains("running process"), "{m}");
    assert_eq!(tree_state(&w.wt), tree);
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-3): the reservation records a symlink to the
/// worktree and a process stands in the real folder.
#[test]
fn gone_holder_refused_with_a_process_behind_a_symlinked_worktree_path() {
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let link = w.host.path().join("wt-link");
    std::os::unix::fs::symlink(&w.wt, &link).unwrap();
    let card = w.taken(&sid(1), &link, "src/gone-link/");
    assert_eq!(
        w.rows("SELECT worktree FROM reservation"),
        vec![json!([link.to_str().unwrap()])],
        "the fixture needs the link itself in the reservation"
    );
    let inside = Reaped(sleeper_in(&w.wt));
    w.absent_refused(&card, "running process");
    drop(inside);
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-1): a holder with a recorded process that still
/// runs is never judged absent, even with no host record left that names it.
#[test]
fn gone_holder_refused_while_the_recorded_process_runs() {
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let holder = Reaped(sleeper_in(w.host.path()));
    w.host_record_of(&sid(1), &holder.0);
    let card = w.taken(&sid(1), &w.wt, "src/gone-recorded/");
    fs::remove_file(w.host_sessions().join(format!("{}.json", holder.0.id()))).unwrap();
    let m = w.absent_refused(&card, "liveness is unknown");
    assert!(!m.contains("proven absent"), "{m}");
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-2): a holder that is no host session id (a lane
/// name) is never looked up in the host records, so its absence there shows nothing.
#[test]
fn gone_holder_refused_for_a_holder_id_of_another_shape() {
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-shape/");
    w.sql(&format!(
        "UPDATE reservation SET holder = 'agent-gideon' WHERE card_id = {}",
        id_of(&card)
    ));
    w.absent_refused(&card, "not shaped like a host session id");
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-4): a `*.json` entry of the host session folder
/// that cannot be read and parsed may be the record of a live holder, so it refuses; so does a
/// record of the holder with no usable pid.
#[test]
fn gone_holder_refused_over_a_host_record_that_cannot_be_read() {
    const WHY: &str = "a host session record cannot be";
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-unreadable/");
    let entry = w.host_sessions().join("999999.json");

    fs::write(&entry, "{").unwrap();
    w.absent_refused(&card, WHY);

    // Valid JSON of a given length: one byte past the limit only the size refuses it.
    let sized = |len: usize| format!("{{}}{}", " ".repeat(len - 2));
    fs::write(&entry, sized(64 * 1024 + 1)).unwrap();
    w.absent_refused(&card, WHY);
    fs::remove_file(&entry).unwrap();

    let target = w.host.path().join("record-target");
    fs::write(&target, "{}").unwrap();
    std::os::unix::fs::symlink(&target, &entry).unwrap();
    w.absent_refused(&card, WHY);
    fs::remove_file(&entry).unwrap();

    fs::create_dir_all(&entry).unwrap();
    w.absent_refused(&card, WHY);
    fs::remove_dir(&entry).unwrap();

    let record = json!({"sessionId": sid(1), "pid": "none"});
    fs::write(&entry, serde_json::to_vec(&record).unwrap()).unwrap();
    w.absent_refused(&card, "a host session record names the holder");
    fs::remove_file(&entry).unwrap();

    // A file that is no `*.json` entry is not a record, and one of exactly the limit is read.
    fs::write(w.host_sessions().join("999999.key"), "{").unwrap();
    fs::write(&entry, sized(64 * 1024)).unwrap();
    result(&w.release_as_leader(&card, "1"));
}

/// SPEC-20261214-gone-holder-handover AC-2 (REQ-1, REQ-4): the absent proof runs only when the
/// ledger holds no host process for the holder's reservation. A record that is there and cannot
/// be used, an older one behind a blank newest one, and a query that fails each refuse.
#[test]
fn gone_holder_refused_when_the_ledger_record_cannot_be_used() {
    let insert = |w: &World, card: &str, key: &str, payload: &str| {
        w.sql(&format!(
            "PRAGMA ignore_check_constraints = ON; \
             INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES ('renew:{key}', unixepoch(), 'test', {}, 'renew', '{payload}'); \
             PRAGMA ignore_check_constraints = OFF;",
            id_of(card)
        ));
    };
    let record = |process: &str| {
        format!(
            "{{\"generation\":1,\"holder\":\"{}\",\"host_process\":{process}}}",
            sid(1)
        )
    };
    let gone = |scope: &str| {
        let w = world();
        let leader = w.leader_with_a_host_record();
        let card = w.card_of_an_unrecorded_holder(scope);
        (w, leader, card)
    };

    let (w, _leader, card) = gone("src/gone-unusable/");
    insert(&w, &card, "unusable", &record("{\"pid\":0,\"start\":\"\"}"));
    w.absent_refused(&card, "the ledger holds a host process");

    let (w, _leader, card) = gone("src/gone-older/");
    insert(
        &w,
        &card,
        "older",
        &record("{\"pid\":1,\"start\":\"Mon Jan  1 00:00:00 2001\"}"),
    );
    insert(&w, &card, "blank", &record("null"));
    w.absent_refused(&card, "the ledger holds a host process");

    let (w, _leader, card) = gone("src/gone-query/");
    insert(&w, &card, "broken", "{");
    w.absent_refused(&card, "the recorded host process cannot be read");
}

/// SPEC-20261214-gone-holder-handover AC-3 (REQ-5): `card reclaim` never uses the absent proof,
/// not even for the session that holds every part of it; the leader's release then goes through.
#[test]
fn gone_holder_only_release_uses_the_absent_proof() {
    let w = world();
    let _leader = w.leader_with_a_host_record();
    let card = w.card_of_an_unrecorded_holder("src/gone-reclaim/");
    let before = w.dump();
    let m = w.refused_and_unchanged(
        w.reclaim(&sid(LEADER), &card, "1"),
        "only an ended lease",
        &before,
    );
    assert!(m.contains("liveness is unknown"), "{m}");
    assert!(!m.contains("proven absent"), "{m}");

    let got = result(&w.release_as_leader(&card, "1"));
    assert_eq!(
        got["early_proof"]["liveness"],
        json!("host-session-absent"),
        "{got}"
    );
}
