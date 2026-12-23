//! SPEC-20261222-auditor-live-lanes: the auditor candidate rule, `card orchestrate plan`,
//! `session-register` and the agent skill tell which lane sessions are still alive.
//!
//! Every command runs against a temporary HOME, a temporary git project and temporary host
//! configuration folders, so a lane's host state is chosen by the folder it registered from:
//! `listed` (a running child process is recorded for its session), `absent` (the folder holds
//! records, none of this session) or `unknown` (no `sessions` folder, an unreadable one, or a
//! record that cannot be compared). The calling session's own folder is an `absent` one, so a
//! reader that fell back to it would show. The host records are read with `ps`, so the file is
//! for unix hosts.
#![cfg(unix)]

mod common;

use common::git::{git, git_in, path_env};
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

const PROFILE: &str = r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"], "work_flow": {"flow": "m-flow", "integration_branch": "integ"}}"#;

/// The head a verdict or a fake hand-back names when no commit of the project is needed.
const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

fn start_of(pid: u32) -> String {
    let out = Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "lstart="])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .expect("run ps");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The host record of one process, the file `<config>/sessions/<pid>.json`.
fn write_record(config: &Path, session: &str, pid: u32, start: &str) {
    let record = json!({"sessionId": session, "pid": pid, "procStart": start});
    fs::write(
        config.join("sessions").join(format!("{pid}.json")),
        record.to_string(),
    )
    .unwrap();
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The `result` of a command that must succeed.
fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(out)));
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// Gives a folder its permissions back when a test ends, so the temporary HOME can be removed.
struct Restore(PathBuf);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

struct World {
    home: TempHome,
    project: PathBuf,
    base: String,
    /// The host folder of the calling session: it lists other sessions only.
    caller: PathBuf,
    events: Cell<i64>,
    children: RefCell<Vec<Child>>,
}

impl Drop for World {
    fn drop(&mut self) {
        for child in self.children.get_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl World {
    fn new() -> World {
        let home = TempHome::new();
        let project = home.project("demo");
        git(&project, &["init", "-q", "-b", "main"]);
        ledger::register(home.path(), "demo").unwrap();
        fs::write(
            moai_cli::state_root::path(&project, "project.yaml"),
            PROFILE,
        )
        .unwrap();
        fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "a.txt"]);
        git_in(&project, &["commit", "-q", "-m", "base"]);
        let base = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["branch", "integ"]);
        let caller = home.path().join("host").join("caller");
        fs::create_dir_all(caller.join("sessions")).unwrap();
        write_record(&caller, &sid(999), 1, "Mon Jan 1 00:00:00 2024");
        World {
            home,
            project,
            base,
            caller,
            events: Cell::new(0),
            children: RefCell::new(Vec::new()),
        }
    }

    // ---- host folders ------------------------------------------------------------------------

    /// A host configuration folder with an empty `sessions` folder.
    fn folder(&self, tag: &str) -> PathBuf {
        let dir = self.home.path().join("host").join(tag);
        fs::create_dir_all(dir.join("sessions")).unwrap();
        dir
    }

    /// Starts a child process and records it in `config` as the process of `session`.
    fn record(&self, config: &Path, session: &str) -> u32 {
        let child = Command::new("sleep")
            .arg("600")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start a child");
        let pid = child.id();
        self.children.borrow_mut().push(child);
        write_record(config, session, pid, &start_of(pid));
        pid
    }

    /// A folder that lists a running process of `session`.
    fn listed(&self, tag: &str, session: &str) -> PathBuf {
        let dir = self.folder(tag);
        self.record(&dir, session);
        dir
    }

    /// A folder that lists another session only: `absent` for every session of a test.
    fn absent(&self, tag: &str) -> PathBuf {
        let dir = self.folder(tag);
        write_record(&dir, &sid(998), 1, "Mon Jan 1 00:00:00 2024");
        dir
    }

    /// A folder with no `sessions` folder at all: `unknown`.
    fn unknown(&self, tag: &str) -> PathBuf {
        let dir = self.home.path().join("host").join(tag);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    // ---- commands ----------------------------------------------------------------------------

    fn project_str(&self) -> String {
        self.project.to_str().unwrap().to_string()
    }

    fn run(&self, cwd: &Path, config: &Path, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.env("PATH", path_env())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("MOAI_ACCOUNT_HOME", self.home.path())
            .env("CLAUDE_CONFIG_DIR", config)
            .current_dir(cwd);
        if let Some(s) = session {
            cmd.env("CLAUDE_CODE_SESSION_ID", s);
        }
        cmd.output().expect("run moai")
    }

    /// `moai card <args> --project <project>`.
    fn card_cmd(&self, session: Option<&str>, args: &[&str]) -> Value {
        let project = self.project_str();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", project.as_str()]);
        result(&self.run(&self.project, &self.caller, session, &all))
    }

    fn plan(&self) -> Value {
        let project = self.project_str();
        result(&self.run(
            &self.project,
            &self.caller,
            None,
            &["card", "orchestrate", "plan", &project],
        ))
    }

    fn candidates(&self, card: i64) -> Value {
        self.card_cmd(None, &["auditor-candidates", &format!("C-{card}")])
    }

    /// `session-register <project> --name <name> <extra>` from `cwd`.
    fn session_register(
        &self,
        cwd: &Path,
        config: &Path,
        session: Option<&str>,
        name: &str,
        extra: &[&str],
    ) -> Output {
        let project = self.project_str();
        let mut args = vec!["session-register", &project, "--name", name];
        args.extend_from_slice(extra);
        self.run(cwd, config, session, &args)
    }

    /// Registers `name` as the agent lane of `session`, from the project's own folder.
    fn lane(&self, name: &str, session: &str, config: &Path) {
        self.lane_at(&self.project, name, session, config, &[]);
    }

    fn lane_at(&self, cwd: &Path, name: &str, session: &str, config: &Path, extra: &[&str]) {
        let mut args = vec!["--mode", "agent"];
        args.extend_from_slice(extra);
        let out = self.session_register(cwd, config, Some(session), name, &args);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    /// `session-register --continue` for `name` as `session` from `cwd`.
    fn resume(&self, cwd: &Path, name: &str, session: &str, config: &Path) -> Output {
        self.session_register(
            cwd,
            config,
            Some(session),
            name,
            &["--mode", "agent", "--continue"],
        )
    }

    fn show(&self, name: &str) -> Value {
        result(&self.session_register(&self.project, &self.caller, None, name, &["--show"]))
    }

    /// `session-register --release` with the instance `--show` prints.
    fn release(&self, name: &str) -> Output {
        let instance = self.show(name)["instance"].as_str().unwrap().to_string();
        self.session_register(
            &self.project,
            &self.caller,
            None,
            name,
            &["--release", "--instance", &instance],
        )
    }

    fn lane_check(&self, name: &str) -> Value {
        let project = self.project_str();
        result(&self.run(
            &self.project,
            &self.caller,
            None,
            &["session-register", &project, "--lane-check", name],
        ))
    }

    // ---- the registry and git ----------------------------------------------------------------

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    fn entry_file(&self, name: &str) -> PathBuf {
        moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .unwrap()
            .unwrap_or_else(|| panic!("no entry holds `{name}`"))
    }

    fn entry(&self, name: &str) -> Value {
        serde_json::from_slice(&fs::read(self.entry_file(name)).unwrap()).unwrap()
    }

    /// Rewrites one key of the entry of `name`; `None` removes it.
    fn set_key(&self, name: &str, key: &str, value: Option<Value>) {
        let file = self.entry_file(name);
        let mut entry = self.entry(name);
        match value {
            Some(v) => entry[key] = v,
            None => {
                entry.as_object_mut().unwrap().remove(key);
            }
        }
        fs::write(file, entry.to_string()).unwrap();
    }

    /// A linked worktree of the project, canonical.
    fn worktree(&self, name: &str) -> PathBuf {
        let path = self.home.path().join("work").join(name);
        git(
            &self.project,
            &["worktree", "add", "-q", "-b", name, path.to_str().unwrap()],
        );
        fs::canonicalize(path).unwrap()
    }

    /// An empty commit, with a `Moai-Session` trailer when `session` is given; its full id.
    fn commit(&self, session: Option<&str>) -> String {
        let message = match session {
            Some(s) => format!("work\n\nMoai-Session: {s}\n"),
            None => "work\n".to_string(),
        };
        git_in(
            &self.project,
            &["commit", "--allow-empty", "-q", "-m", &message],
        );
        git(&self.project, &["rev-parse", "HEAD"])
    }

    // ---- ledger rows -------------------------------------------------------------------------

    /// Runs one statement and answers the row id of the last insert of its connection.
    fn sql(&self, sql: &str, params: impl rusqlite::Params) -> i64 {
        let w = ledger::open_write(self.home.path(), "demo").unwrap();
        w.conn().execute(sql, params).unwrap();
        w.conn().last_insert_rowid()
    }

    /// A card with one open criterion, of kind `research`, which needs no SPEC.
    fn card(&self, id: i64, state: &str) {
        self.sql(
            "INSERT INTO card (card_id, title, kind, state, priority, write_scope, created_by, \
             created_at, updated_at, closed_at) \
             VALUES (?1, ?2, 'research', ?3, 'p1', '[\"docs/a.md\"]', 'tester', 1, 2, \
             CASE WHEN ?3 = 'done' THEN 3 END)",
            rusqlite::params![id, format!("card {id}"), state],
        );
        self.sql(
            "INSERT INTO card_ac (card_id, seq, text, status, updated_at) \
             VALUES (?1, 1, 'one criterion', 'open', 2)",
            rusqlite::params![id],
        );
    }

    /// Closes a card the way the ledger allows: its criterion met and a landing recorded.
    fn close(&self, card: i64) {
        self.sql(
            "UPDATE card_ac SET status = 'met', evidence_ref = 'read and ran' WHERE card_id = ?1",
            rusqlite::params![card],
        );
        self.event(700, "leader", card, "card.landed", json!({"head": HEAD}));
        self.sql(
            "UPDATE card SET state = 'done', closed_at = 3 WHERE card_id = ?1",
            rusqlite::params![card],
        );
    }

    /// The first reservation of a card, taken at time 100, older than every event a test writes.
    fn reserve(&self, card: i64, holder: &str, status: &str, worktree: Option<&Path>) {
        self.sql(
            "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
             lease_until, updated_at, worktree, branch) \
             VALUES (?1, 1, ?2, ?3, 100, 99999999999, 100, ?4, NULL)",
            rusqlite::params![card, holder, status, worktree.map(|w| w.to_str().unwrap())],
        );
        self.sql(
            "UPDATE card SET generation = 1 WHERE card_id = ?1",
            rusqlite::params![card],
        );
    }

    /// A card in `review` held by a session of no lane, with a READY note for `base..head`.
    fn review_card(&self, id: i64, head: &str) {
        self.card(id, "review");
        self.reserve(id, &sid(900), "held_for_review", None);
        self.ready_note(id, head);
    }

    fn ready_note(&self, card: i64, head: &str) {
        self.sql(
            "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
             VALUES (?1, 'report', 'agent-9', 'local', ?2, 1000)",
            rusqlite::params![
                card,
                format!(
                    "LANE-READY-INTEGRATION C-{card} head={head}\nbase={}\nchecks passed",
                    self.base
                )
            ],
        );
    }

    fn event(&self, at: i64, actor: &str, card: i64, kind: &str, payload: Value) -> i64 {
        let n = self.events.get() + 1;
        self.events.set(n);
        self.sql(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                format!("test-{n}"),
                at,
                actor,
                card,
                kind,
                payload.to_string()
            ],
        )
    }

    /// A `card.audit_assigned` event of the card, at time 500.
    fn assign(&self, card: i64, auditor: &str) {
        self.event(
            500,
            "leader",
            card,
            "card.audit_assigned",
            json!({"auditor": auditor, "by": "leader"}),
        );
    }

    /// A `card.verdict` event by `reviewer`, after every assignment; its event id.
    fn verdict(&self, card: i64, reviewer: &str, pass: bool) -> i64 {
        let at = 600 + self.events.get();
        let word = if pass { "pass" } else { "fail" };
        self.event(
            at,
            reviewer,
            card,
            "card.verdict",
            json!({
                "head": HEAD, "base": self.base, "verdict": word, "tier": 1,
                "evidence": "read and ran", "receipt": null, "reviewer": reviewer,
            }),
        )
    }

    // ---- a card taken and reviewed through the command line ----------------------------------

    /// A card that `holder` took, with one commit of its own and its READY note; its name.
    fn taken_card(&self, holder: &str) -> String {
        let added = self.card_cmd(
            None,
            &[
                "add", "--title", "fixture", "--kind", "task", "--scope", "apps/a/", "--ac",
                "fixture",
            ],
        );
        let name = added["name"].as_str().unwrap().to_string();
        self.card_cmd(None, &["ready", &name]);
        self.card_cmd(Some(holder), &["take", &name]);
        let head = self.commit(Some(holder));
        self.ready_note(name.trim_start_matches("C-").parse().unwrap(), &head);
        name
    }

    /// `card review`, whose answer holds the automatic assignment under `auditor`.
    fn review(&self, holder: &str, name: &str) -> Value {
        self.card_cmd(Some(holder), &["review", name, "--generation", "1"])
    }
}

// ---- reading the answers -----------------------------------------------------------------------

/// The lane names of the candidates, in the order printed.
fn candidate_lanes(answer: &Value) -> Vec<String> {
    answer["candidates"]
        .as_array()
        .unwrap_or_else(|| panic!("no candidates: {answer}"))
        .iter()
        .map(|c| c["lane"].as_str().unwrap().to_string())
        .collect()
}

/// The `(lane, reason)` pairs of the excluded list.
fn excluded(answer: &Value) -> Vec<(String, String)> {
    answer["excluded"]
        .as_array()
        .unwrap_or_else(|| panic!("no excluded list: {answer}"))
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
    excluded(answer)
        .into_iter()
        .find(|(l, _)| l == lane)
        .map(|(_, r)| r)
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

fn lane_of(plan: &Value, name: &str) -> Value {
    plan["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == json!(name))
        .unwrap_or_else(|| panic!("no lane {name}: {plan}"))
        .clone()
}

fn actions_of<'a>(plan: &'a Value, kind: &str) -> Vec<&'a Value> {
    plan["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["kind"] == json!(kind))
        .collect()
}

/// `(lane, card, key)` of every `clear` action.
fn clears(plan: &Value) -> Vec<(String, String, String)> {
    actions_of(plan, "clear")
        .iter()
        .map(|a| {
            (
                a["lane"].as_str().unwrap().to_string(),
                a["card"].as_str().unwrap().to_string(),
                a["key"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn clear(lane: &str, card: &str, key: String) -> (String, String, String) {
    (lane.to_string(), card.to_string(), key)
}

// ---- AC-1: an ended session is no candidate ----------------------------------------------------

#[test]
fn absent_lane_is_excluded_as_host_absent() {
    let w = World::new();
    let head = w.commit(None);
    w.review_card(1, &head);
    w.lane("agent-1", &sid(1), &w.absent("one"));
    w.lane("agent-2", &sid(2), &w.listed("two", &sid(2)));
    let answer = w.candidates(1);
    assert_eq!(
        excluded(&answer),
        vec![pair("agent-1", "host_absent")],
        "{answer}"
    );
    assert_eq!(candidate_lanes(&answer), vec!["agent-2"], "{answer}");
}

#[test]
fn a_lane_registered_again_with_a_live_session_is_assigned() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.absent("one"));
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    w.lane("agent-1", &sid(2), &w.listed("two", &sid(2)));
    let name = w.taken_card(&sid(3));
    let answer = w.review(&sid(3), &name);
    assert_eq!(answer["auditor"]["assigned"], json!(sid(2)), "{answer}");
    assert_eq!(answer["auditor"]["lane"], json!("agent-1"), "{answer}");
}

// ---- AC-2: the `/clear` pair: the holder is B, the entry still names the ended session A ---------

#[test]
fn author_lane_with_a_stale_entry_is_never_assigned() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.absent("one"));
    let name = w.taken_card(&sid(2));
    let answer = w.review(&sid(2), &name);
    assert_eq!(
        answer["auditor"],
        json!({
            "assigned": null, "reason": "no_candidate",
            "excluded": [{"lane": "agent-1", "reason": "host_absent"}],
        }),
        "{answer}"
    );
}

#[test]
fn another_live_lane_is_assigned_instead() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.absent("one"));
    w.lane("agent-2", &sid(3), &w.listed("two", &sid(3)));
    let name = w.taken_card(&sid(2));
    let answer = w.review(&sid(2), &name);
    assert_eq!(answer["auditor"]["assigned"], json!(sid(3)), "{answer}");
    assert_eq!(answer["auditor"]["lane"], json!("agent-2"), "{answer}");
}

// ---- AC-3: a past session that wrote the card keeps its lane an author ---------------------------

/// The answer for card 1, whose holder was `holder`, after `agent-1` registered as session 1 with
/// a lease that has ended and then registered again as session 2.
fn after_a_new_registration(holder: &str) -> Value {
    let w = World::new();
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, holder, "held_for_review", None);
    w.ready_note(1, &head);
    w.lane_at(
        &w.project,
        "agent-1",
        &sid(1),
        &w.unknown("one"),
        &["--now", "2026-01-01T00:00:00Z"],
    );
    w.lane("agent-1", &sid(2), &w.listed("two", &sid(2)));
    w.candidates(1)
}

/// The answer for card 1 after `agent-1` registered as session 1 and was continued nine times,
/// which pushes session 1 out of the eight `previous_sessions` the entry keeps.
fn after_the_ninth_continuation(holder: &str) -> Value {
    let w = World::new();
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, holder, "held_for_review", None);
    w.ready_note(1, &head);
    let quiet = w.unknown("quiet");
    w.lane("agent-1", &sid(1), &quiet);
    for n in 2..=9 {
        let out = w.resume(&w.project, "agent-1", &sid(n), &quiet);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }
    let out = w.resume(&w.project, "agent-1", &sid(10), &w.listed("ten", &sid(10)));
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let previous = w.entry("agent-1")["previous_sessions"].clone();
    assert!(
        !previous.as_array().unwrap().contains(&json!(sid(1))),
        "session 1 is still listed: {previous}"
    );
    w.candidates(1)
}

#[test]
fn past_session_beyond_eight_still_excludes_the_lane() {
    let after_new = after_a_new_registration(&sid(1));
    let after_ninth = after_the_ninth_continuation(&sid(1));
    assert_eq!(
        (
            reason_of(&after_new, "agent-1"),
            reason_of(&after_ninth, "agent-1")
        ),
        (Some("author".to_string()), Some("author".to_string())),
        "after a new registration: {after_new}\nafter the ninth continuation: {after_ninth}"
    );
}

#[test]
fn a_lane_whose_past_sessions_never_wrote_the_card_is_a_candidate() {
    for answer in [
        after_a_new_registration(&sid(50)),
        after_the_ninth_continuation(&sid(50)),
    ] {
        assert_eq!(candidate_lanes(&answer), vec!["agent-1"], "{answer}");
        assert_eq!(reason_of(&answer, "agent-1"), None, "{answer}");
    }
}

// ---- AC-4: unknown is never absent, and ranks after listed --------------------------------------

/// A world with card 1 in review, `agent-2` listed, and `agent-1` registered from `config`.
fn ranking_world(config: impl FnOnce(&World) -> PathBuf) -> World {
    let w = World::new();
    let head = w.commit(None);
    w.review_card(1, &head);
    w.lane("agent-1", &sid(1), &config(&w));
    w.lane("agent-2", &sid(2), &w.listed("two", &sid(2)));
    w
}

#[test]
fn unknown_host_state_ranks_after_a_listed_lane() {
    let w = ranking_world(|w| w.unknown("one"));
    // The listed lane already has an open review, the unknown one has none: listed still wins.
    let head = w.commit(None);
    w.review_card(2, &head);
    w.assign(2, &sid(2));
    let answer = w.candidates(1);
    assert_eq!(
        candidate_lanes(&answer),
        vec!["agent-2", "agent-1"],
        "{answer}"
    );
    assert!(excluded(&answer).is_empty(), "{answer}");
}

#[test]
fn no_recorded_config_dir_is_unknown_never_absent() {
    let w = ranking_world(|w| w.unknown("one"));
    // The entry records no folder; the caller's own folder lists other sessions only, so a
    // reader that fell back to it would call session 1 absent.
    w.set_key("agent-1", "config_dir", None);
    let answer = w.candidates(1);
    assert_eq!(
        candidate_lanes(&answer),
        vec!["agent-2", "agent-1"],
        "{answer}"
    );
    assert!(excluded(&answer).is_empty(), "{answer}");
}

#[test]
fn unreadable_host_folder_is_unknown() {
    let w = ranking_world(|w| w.absent("one"));
    // The folder lists another session only, so reading it would answer `absent`.
    let sessions =
        PathBuf::from(w.entry("agent-1")["config_dir"].as_str().unwrap()).join("sessions");
    fs::set_permissions(&sessions, fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = Restore(sessions);
    let answer = w.candidates(1);
    assert_eq!(
        candidate_lanes(&answer),
        vec!["agent-2", "agent-1"],
        "{answer}"
    );
    assert!(excluded(&answer).is_empty(), "{answer}");
}

// ---- AC-5: `adopt` and `--continue` never read `lane_sessions` ------------------------------------

#[test]
fn adopt_ignores_the_lane_sessions_list() {
    let w = World::new();
    let quiet = w.unknown("quiet");
    let mine = w.worktree("lane-a");
    let other = w.worktree("lane-b");
    let project = w.project_str();

    // `card adopt`: the entry of session 2 names the holder, session 1, in `lane_sessions` only.
    w.lane_at(&mine, "agent-1", &sid(2), &quiet, &[]);
    w.set_key("agent-1", "lane_sessions", Some(json!([sid(1)])));
    w.card(1, "active");
    w.reserve(1, &sid(1), "held", Some(&mine));
    let adopt = [
        "card",
        "adopt",
        "C-1",
        "--generation",
        "1",
        "--project",
        &project,
    ];
    let refused = w.run(&mine, &quiet, Some(&sid(2)), &adopt);
    assert_eq!(refused.status.code(), Some(1), "{}", text(&refused));
    assert!(
        text(&refused).contains("not_same_lane"),
        "{}",
        text(&refused)
    );
    // The same entry proves it through `previous_sessions`, so only the list differed.
    w.set_key("agent-1", "previous_sessions", Some(json!([sid(1)])));
    let adopted = result(&w.run(&mine, &quiet, Some(&sid(2)), &adopt));
    assert_eq!(adopted["lane"], json!("agent-1"), "{adopted}");

    // `--continue` from the worktree of a card the lane's past session holds: the entry of
    // session 4 records another worktree and names the holder, session 3, in `lane_sessions`.
    w.card(2, "active");
    w.reserve(2, &sid(3), "held", Some(&mine));
    w.lane_at(&other, "agent-2", &sid(4), &quiet, &[]);
    w.set_key("agent-2", "lane_sessions", Some(json!([sid(3)])));
    let refused = w.resume(&mine, "agent-2", &sid(5), &quiet);
    assert_ne!(refused.status.code(), Some(0), "{}", text(&refused));
    assert!(
        text(&refused).contains("records another worktree"),
        "{}",
        text(&refused)
    );
    w.set_key("agent-2", "previous_sessions", Some(json!([sid(3)])));
    let resumed = result(&w.resume(&mine, "agent-2", &sid(5), &quiet));
    assert_eq!(resumed["status"], json!("continued"), "{resumed}");
}

// ---- AC-6: a lane that is gone is not free -------------------------------------------------------

/// A plan over `agent-1` (registered from `config`), a card it finished and a ready card.
fn idle_lane_plan(config: impl FnOnce(&World) -> PathBuf) -> Value {
    let w = World::new();
    w.card(1, "done");
    w.reserve(1, &sid(1), "released", None);
    w.card(2, "ready");
    w.lane("agent-1", &sid(1), &config(&w));
    w.plan()
}

#[test]
fn absent_lane_is_gone_not_free() {
    let plan = idle_lane_plan(|w| w.absent("one"));
    assert_eq!(lane_of(&plan, "agent-1")["state"], json!("gone"), "{plan}");
    assert!(actions_of(&plan, "clear").is_empty(), "{plan}");
    assert!(actions_of(&plan, "dispatch").is_empty(), "{plan}");
}

#[test]
fn listed_idle_lane_stays_free() {
    let plan = idle_lane_plan(|w| w.listed("one", &sid(1)));
    assert_eq!(lane_of(&plan, "agent-1")["state"], json!("free"), "{plan}");
    let dispatch = actions_of(&plan, "dispatch");
    assert_eq!(dispatch.len(), 1, "{plan}");
    assert_eq!(dispatch[0]["lane"], json!("agent-1"), "{plan}");
    assert_eq!(dispatch[0]["card"], json!("C-2"), "{plan}");
}

// ---- AC-7: an assignment of an ended session is reported -----------------------------------------

#[test]
fn assigned_auditor_of_a_replaced_session_raises_auditor_gone() {
    let w = World::new();
    let quiet = w.unknown("quiet");
    w.lane("agent-1", &sid(11), &quiet);
    let out = w.resume(&w.project, "agent-1", &sid(12), &w.listed("one", &sid(12)));
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    w.lane("agent-2", &sid(2), &w.listed("two", &sid(2)));
    w.lane("agent-3", &sid(3), &w.absent("three"));
    let head = w.commit(None);
    w.review_card(1, &head);
    w.assign(1, &sid(11));
    w.review_card(2, &head);
    w.assign(2, &sid(3));
    let plan = w.plan();
    let gone: Vec<&Value> = plan["attention"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["kind"] == json!("auditor_gone"))
        .collect();
    let mut cards: Vec<&str> = gone.iter().map(|a| a["card"].as_str().unwrap()).collect();
    cards.sort_unstable();
    assert_eq!(cards, vec!["C-1", "C-2"], "{plan}");
    for item in gone {
        let card = item["card"].as_str().unwrap();
        let shown = item.to_string();
        let live = ["agent-1", "agent-2", &sid(12), &sid(2)];
        assert!(
            live.iter()
                .any(|l| shown.contains(&format!("moai card assign {card} --auditor {l}"))),
            "no command names a live lane for {card}: {item}"
        );
    }
}

#[test]
fn assigned_auditor_of_a_live_lane_raises_nothing() {
    let w = World::new();
    w.lane("agent-2", &sid(2), &w.listed("two", &sid(2)));
    let head = w.commit(None);
    w.review_card(1, &head);
    w.assign(1, &sid(2));
    let plan = w.plan();
    assert!(
        plan["attention"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["kind"] != json!("auditor_gone")),
        "{plan}"
    );
}

// ---- AC-10: a cardless lane takes its absent entry over ------------------------------------------

#[test]
fn a_cardless_lane_continues_an_absent_entry_and_becomes_a_candidate() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.absent("one"));
    let checked = w.lane_check("agent-1");
    assert_eq!(checked["host_session"], json!("absent"), "{checked}");
    let tree = w.worktree("lane-new");
    let resumed = result(&w.resume(&tree, "agent-1", &sid(2), &w.listed("two", &sid(2))));
    assert_eq!(resumed["status"], json!("continued"), "{resumed}");
    let shown = w.show("agent-1");
    assert_eq!(shown["session"], json!(sid(2)), "{shown}");
    let head = w.commit(None);
    w.review_card(1, &head);
    let answer = w.candidates(1);
    assert_eq!(candidate_lanes(&answer), vec!["agent-1"], "{answer}");
    assert_eq!(
        answer["candidates"][0]["session"],
        json!(sid(2)),
        "{answer}"
    );
}

#[test]
fn a_listed_entry_is_not_taken_by_continue() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.listed("one", &sid(1)));
    let tree = w.worktree("lane-new");
    let before = fs::read(w.entry_file("agent-1")).unwrap();
    let out = w.resume(&tree, "agent-1", &sid(2), &w.listed("two", &sid(2)));
    assert_ne!(out.status.code(), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("records another worktree"),
        "{}",
        text(&out)
    );
    assert_eq!(fs::read(w.entry_file("agent-1")).unwrap(), before);
}

// ---- AC-11: the agent skill says what a cleared lane and a resting lane do -----------------------

fn agent_md() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai/workflows/agent.md");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The line of `agent.md` that holds `marker`: the skill writes one paragraph to a line.
fn paragraph(marker: &str) -> String {
    agent_md()
        .lines()
        .find(|l| l.contains(marker))
        .unwrap_or_else(|| panic!("agent.md holds no `{marker}`"))
        .to_string()
}

/// The sentences of one paragraph, in lower case.
fn sentences(paragraph: &str) -> Vec<String> {
    paragraph.split(". ").map(str::to_lowercase).collect()
}

#[test]
fn agent_md_tells_a_cardless_lane_to_continue_only_an_absent_entry() {
    let step = paragraph("When `moai session-register --show");
    let from = step.find("When `moai session-register --show").unwrap();
    let rules = sentences(&step[from..]);
    let says = |words: &[&str]| rules.iter().any(|s| words.iter().all(|w| s.contains(w)));
    assert!(
        says(&["absent", "--continue"]),
        "no sentence continues an `absent` entry: {rules:?}"
    );
    assert!(
        says(&["listed", "unknown", "one line", "leave"]),
        "no sentence leaves a `listed` or `unknown` entry and says so in one line: {rules:?}"
    );
    let all = step[from..].to_lowercase();
    assert!(all.contains("--lane-check"), "{all}");
    assert!(all.contains("no card"), "{all}");
    assert!(
        !all.contains("an entry that is already `held` is left alone"),
        "{all}"
    );
}

#[test]
fn agent_md_rearms_the_reviewer_wait_in_every_lane_run_mode() {
    let rules = sentences(&paragraph("8. **wait**"));
    assert!(
        rules.iter().any(|s| {
            s.contains("reviewer")
                && s.contains("again")
                && (s.contains("timeout") || s.contains("times out"))
                && s.contains("single")
        }),
        "no sentence restarts the reviewer wait after its timeout, `single` included: {rules:?}"
    );
}

// ---- AC-12 and AC-13: the clear of a lane that reviews -------------------------------------------

/// A world with one listed lane `agent-1` of session 1.
fn one_listed_lane() -> World {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.listed("one", &sid(1)));
    w
}

#[test]
fn audit_only_lane_gets_one_clear_for_its_done_card() {
    let w = one_listed_lane();
    w.card(1, "done");
    w.reserve(1, &sid(900), "released", None);
    let event = w.verdict(1, &sid(1), true);
    let plan = w.plan();
    assert_eq!(
        clears(&plan),
        vec![clear(
            "agent-1",
            "C-1",
            format!("clear:agent-1:C-1.v{event}")
        )],
        "{plan}"
    );
    assert_eq!(
        lane_of(&plan, "agent-1")["last_audit"],
        json!("C-1"),
        "{plan}"
    );
    let again = w.plan();
    assert_eq!(plan["lanes"], again["lanes"]);
    assert_eq!(plan["actions"], again["actions"]);
}

#[test]
fn a_verdict_on_an_open_card_raises_no_clear() {
    let w = one_listed_lane();
    w.card(1, "review");
    w.reserve(1, &sid(900), "held_for_review", None);
    w.verdict(1, &sid(1), true);
    let plan = w.plan();
    assert!(actions_of(&plan, "clear").is_empty(), "{plan}");
    assert_eq!(lane_of(&plan, "agent-1")["state"], json!("free"), "{plan}");
}

#[test]
fn an_open_assignment_blocks_every_clear() {
    let w = one_listed_lane();
    w.lane("agent-2", &sid(2), &w.listed("two", &sid(2)));
    // `agent-1` finished its own card C-1 and has a review of C-2 to answer.
    w.card(1, "done");
    w.reserve(1, &sid(1), "released", None);
    w.card(2, "review");
    w.reserve(2, &sid(900), "held_for_review", None);
    w.assign(2, &sid(1));
    // `agent-2` only reviews: it judged the done C-3 and has a review of C-4 to answer.
    w.card(3, "done");
    w.reserve(3, &sid(900), "released", None);
    w.verdict(3, &sid(2), true);
    w.card(4, "review");
    w.reserve(4, &sid(900), "held_for_review", None);
    w.assign(4, &sid(2));
    let before = w.plan();

    let second = w.verdict(2, &sid(1), true);
    w.close(2);
    let fourth = w.verdict(4, &sid(2), true);
    w.close(4);
    let after = w.plan();
    assert_eq!(
        (clears(&before), clears(&after)),
        (
            vec![],
            vec![
                clear("agent-1", "C-2", format!("clear:agent-1:C-2.v{second}")),
                clear("agent-2", "C-4", format!("clear:agent-2:C-4.v{fourth}")),
            ]
        ),
        "before: {before}\nafter: {after}"
    );
}

#[test]
fn a_failed_review_still_counts_as_open() {
    let w = one_listed_lane();
    w.card(1, "done");
    w.reserve(1, &sid(1), "released", None);
    w.card(2, "review");
    w.reserve(2, &sid(900), "held_for_review", None);
    w.assign(2, &sid(1));
    w.verdict(2, &sid(1), false);
    let before = w.plan();

    let passed = w.verdict(2, &sid(1), true);
    w.close(2);
    let after = w.plan();
    assert_eq!(
        (clears(&before), clears(&after)),
        (
            vec![],
            vec![clear(
                "agent-1",
                "C-2",
                format!("clear:agent-1:C-2.v{passed}")
            )]
        ),
        "before: {before}\nafter: {after}"
    );
}

// ---- AC-14 and AC-15: the work of a session that is gone raises no clear ---------------------------

#[test]
fn a_cleared_lane_is_not_listed_again_for_old_work() {
    let w = one_listed_lane();
    w.card(1, "done");
    w.reserve(1, &sid(1), "released", None);
    w.card(2, "done");
    w.reserve(2, &sid(900), "released", None);
    w.verdict(2, &sid(1), true);
    let out = w.resume(&w.project, "agent-1", &sid(2), &w.listed("two", &sid(2)));
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let plan = w.plan();
    let lane = lane_of(&plan, "agent-1");
    assert_eq!(
        (
            clears(&plan),
            lane["last_card"].clone(),
            lane["last_audit"].clone()
        ),
        (vec![], json!("C-1"), json!("C-2")),
        "{plan}"
    );
}

#[test]
fn the_reported_clear_sequence_never_clears_a_working_lane() {
    let w = World::new();
    // One host window: a `/clear` keeps the process and gives it another session id.
    let host = w.folder("host");
    let pid = w.record(&host, &sid(1));
    let new_session = |n: u64| write_record(&host, &sid(n), pid, &start_of(pid));
    w.lane("agent-1", &sid(1), &host);
    w.card(1, "done");
    w.reserve(1, &sid(1), "released", None);

    new_session(2);
    let plan = w.plan();
    assert_eq!(lane_of(&plan, "agent-1")["state"], json!("gone"), "{plan}");
    assert!(clears(&plan).is_empty(), "{plan}");

    let shown = w.show("agent-1");
    assert_eq!(shown["session"], json!(sid(1)), "{shown}");
    let checked = w.lane_check("agent-1");
    assert_eq!(checked["host_session"], json!("absent"), "{checked}");
    let resumed = result(&w.resume(&w.project, "agent-1", &sid(2), &host));
    assert_eq!(resumed["status"], json!("continued"), "{resumed}");
    let plan = w.plan();
    assert_eq!(lane_of(&plan, "agent-1")["state"], json!("free"), "{plan}");
    assert!(clears(&plan).is_empty(), "{plan}");

    new_session(3);
    let resumed = result(&w.resume(&w.project, "agent-1", &sid(3), &host));
    assert_eq!(resumed["status"], json!("continued"), "{resumed}");
    w.card(2, "active");
    w.reserve(2, &sid(3), "held", None);
    let plan = w.plan();
    let lane = lane_of(&plan, "agent-1");
    assert_eq!(lane["state"], json!("busy"), "{plan}");
    assert_eq!(lane["cards"], json!(["C-2"]), "{plan}");
    assert!(clears(&plan).is_empty(), "{plan}");
    let answer = w.candidates(2);
    assert_eq!(
        reason_of(&answer, "agent-1").as_deref(),
        Some("author"),
        "{answer}"
    );
}

// ---- the plan reads every session the lane has had ------------------------------------------------

#[test]
fn a_review_of_a_released_session_is_still_open_and_its_auditor_is_gone() {
    let w = one_listed_lane();
    let head = w.commit(None);
    w.review_card(2, &head);
    w.assign(2, &sid(1));
    w.card(5, "done");
    w.reserve(5, &sid(900), "released", None);
    w.assign(5, &sid(1));
    w.verdict(5, &sid(1), true);
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    w.lane("agent-1", &sid(2), &w.listed("two", &sid(2)));
    w.card(1, "done");
    w.reserve(1, &sid(2), "released", None);
    let plan = w.plan();
    let gone: Vec<&str> = plan["attention"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["kind"] == json!("auditor_gone"))
        .map(|a| a["card"].as_str().unwrap())
        .collect();
    assert_eq!(
        (
            clears(&plan),
            gone,
            lane_of(&plan, "agent-1")["last_audit"].clone()
        ),
        (vec![], vec!["C-2"], json!("C-5")),
        "{plan}"
    );
}

#[test]
fn a_card_held_by_a_past_session_blocks_the_verdict_clear() {
    let w = one_listed_lane();
    w.card(1, "active");
    w.reserve(1, &sid(1), "held", None);
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    w.lane("agent-1", &sid(2), &w.listed("two", &sid(2)));
    w.card(2, "done");
    w.reserve(2, &sid(900), "released", None);
    let event = w.verdict(2, &sid(2), true);
    let held = w.plan();
    w.sql(
        "UPDATE reservation SET status = 'released' WHERE card_id = 1",
        [],
    );
    let freed = w.plan();
    assert_eq!(
        (clears(&held), clears(&freed)),
        (
            vec![],
            vec![clear(
                "agent-1",
                "C-2",
                format!("clear:agent-1:C-2.v{event}")
            )]
        ),
        "held: {held}\nfreed: {freed}"
    );
}

#[test]
fn a_card_done_or_on_hold_keeps_no_review_open() {
    let w = one_listed_lane();
    w.card(1, "done");
    w.reserve(1, &sid(1), "released", None);
    w.card(2, "hold");
    w.reserve(2, &sid(900), "held_for_review", None);
    w.assign(2, &sid(1));
    w.card(3, "done");
    w.reserve(3, &sid(900), "released", None);
    w.assign(3, &sid(1));
    let plan = w.plan();
    assert_eq!(
        clears(&plan),
        vec![clear("agent-1", "C-1", "clear:agent-1:C-1.g1".to_string())],
        "{plan}"
    );
}

#[test]
fn a_review_that_failed_or_was_asked_again_blocks_the_clear_of_other_work() {
    let w = one_listed_lane();
    for card in [3, 4] {
        w.card(card, "done");
        w.reserve(card, &sid(900), "released", None);
    }
    w.card(2, "review");
    w.reserve(2, &sid(900), "held_for_review", None);
    w.assign(2, &sid(1));
    w.verdict(2, &sid(1), false);
    w.verdict(3, &sid(1), true);
    let failed = w.plan();
    w.verdict(2, &sid(1), true);
    w.assign(2, &sid(1));
    w.verdict(4, &sid(1), true);
    let asked_again = w.plan();
    w.verdict(2, &sid(1), true);
    let event = w.verdict(4, &sid(1), true);
    let answered = w.plan();
    assert_eq!(
        (clears(&failed), clears(&asked_again), clears(&answered)),
        (
            vec![],
            vec![],
            vec![clear(
                "agent-1",
                "C-4",
                format!("clear:agent-1:C-4.v{event}")
            )]
        ),
        "failed: {failed}\nasked again: {asked_again}\nanswered: {answered}"
    );
}

// ---- AC-16: an unknown host state withholds the clear --------------------------------------------

#[test]
fn an_unknown_host_state_withholds_the_clear() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.unknown("one"));
    let odd = w.folder("two");
    let pid = w.record(&odd, &sid(2));
    write_record(&odd, &sid(2), pid, "not-a-start");
    w.lane("agent-2", &sid(2), &odd);
    w.card(1, "done");
    w.reserve(1, &sid(1), "released", None);
    w.card(2, "done");
    w.reserve(2, &sid(2), "released", None);
    let plan = w.plan();
    assert_eq!(
        (
            clears(&plan),
            lane_of(&plan, "agent-1")["clear_withheld"].clone(),
            lane_of(&plan, "agent-2")["clear_withheld"].clone()
        ),
        (vec![], json!("host_unknown"), json!("host_unknown")),
        "{plan}"
    );
}

#[test]
fn a_listed_lane_carries_no_withheld_mark() {
    let w = one_listed_lane();
    w.card(1, "done");
    w.reserve(1, &sid(1), "released", None);
    let plan = w.plan();
    assert_eq!(
        clears(&plan),
        vec![clear("agent-1", "C-1", "clear:agent-1:C-1.g1".to_string())],
        "{plan}"
    );
    assert_eq!(
        lane_of(&plan, "agent-1")["clear_withheld"],
        Value::Null,
        "{plan}"
    );
}

// ---- AC-17 to AC-19: release keeps the lane's past sessions --------------------------------------

/// Where `session-register --release` keeps the past sessions of `agent-1`.
fn record_of_agent_one(w: &World) -> PathBuf {
    w.sessions_dir().join("agent-1.sessions")
}

#[test]
fn a_released_lane_is_still_excluded_from_its_own_card() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.listed("one", &sid(1)));
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, &sid(1), "held_for_review", None);
    w.ready_note(1, &head);
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    let between = record_of_agent_one(&w).exists();
    w.lane("agent-1", &sid(2), &w.listed("two", &sid(2)));
    let after = record_of_agent_one(&w).exists();
    let answer = w.candidates(1);
    assert_eq!(
        (reason_of(&answer, "agent-1"), between, after),
        (Some("author".to_string()), true, false),
        "{answer}"
    );
}

#[test]
fn the_release_answer_and_readers_are_unchanged() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.listed("one", &sid(1)));
    assert_eq!(
        result(&w.release("agent-1")),
        json!({"status": "released", "name": "agent-1"})
    );
    assert_eq!(
        w.show("agent-1"),
        json!({"status": "free", "name": "agent-1"})
    );
    let project = w.project_str();
    let listed = result(&w.run(
        &w.project,
        &w.caller,
        None,
        &["session-register", &project, "--list"],
    ));
    assert_eq!(
        listed,
        json!({
            "action": "session.list", "count": 0, "entries": [], "unreadable": [],
            "writes": false,
        })
    );
    let checked = w.lane_check("agent-1");
    assert_eq!(checked["status"], json!("not_lane"), "{checked}");
    w.lane("agent-1", &sid(2), &w.listed("two", &sid(2)));
    let entry = w.entry("agent-1");
    assert!(
        !entry["previous_sessions"].to_string().contains(&sid(1)),
        "{entry}"
    );
}

#[test]
fn release_keeps_the_entry_when_the_record_cannot_be_written() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.listed("one", &sid(1)));
    fs::create_dir_all(record_of_agent_one(&w)).unwrap();
    let file = w.entry_file("agent-1");
    let before = fs::read_to_string(&file).unwrap();
    let released = w.release("agent-1");
    assert_eq!(
        (released.status.success(), fs::read_to_string(&file).ok()),
        (false, Some(before)),
        "{}",
        text(&released)
    );
}

#[test]
fn a_broken_record_excludes_the_lane_and_is_left_as_it_is() {
    let w = World::new();
    let broken: &[u8] = b"\xff\xfe not a record {";
    fs::create_dir_all(w.sessions_dir()).unwrap();
    fs::write(record_of_agent_one(&w), broken).unwrap();
    w.lane("agent-1", &sid(1), &w.listed("one", &sid(1)));
    let head = w.commit(None);
    w.review_card(1, &head);
    let answer = w.candidates(1);
    assert_eq!(
        reason_of(&answer, "agent-1").as_deref(),
        Some("history_unread"),
        "{answer}"
    );
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    assert_eq!(fs::read(record_of_agent_one(&w)).unwrap(), broken);
}

// ---- the list of past sessions: its cap, its size, its record and its carriers -------------------

/// `count` distinct past sessions.
fn past_sessions(count: u64) -> Vec<String> {
    (0..count).map(|i| sid(100 + i)).collect()
}

/// The string list the object holds under `lane_sessions`; empty when it has none.
fn lane_sessions_of(object: &Value) -> Vec<String> {
    object["lane_sessions"]
        .as_array()
        .map(|a| a.iter().map(|s| s.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

/// The bytes of a well-formed record of `agent-1` that holds `ids`.
fn record_text(ids: &[String]) -> String {
    json!({"schema_version": 1, "name": "agent-1", "lane_sessions": ids}).to_string()
}

#[test]
fn lane_sessions_hold_the_newest_32_and_are_carried() {
    let w = World::new();
    let quiet = w.unknown("quiet");
    w.lane("agent-1", &sid(1), &quiet);
    // 31 ids and the replaced session are the most the list holds.
    w.set_key("agent-1", "lane_sessions", Some(json!(past_sessions(31))));
    let out = w.resume(&w.project, "agent-1", &sid(2), &quiet);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let full = lane_sessions_of(&w.entry("agent-1"));
    let mut want = vec![sid(1)];
    want.extend(past_sessions(31));
    assert_eq!(full, want, "32 ids are all kept");

    let instance = w.show("agent-1")["instance"].as_str().unwrap().to_string();
    w.lane_at(
        &w.project,
        "agent-1",
        &sid(2),
        &quiet,
        &["--instance", &instance],
    );
    assert_eq!(lane_sessions_of(&w.entry("agent-1")), full, "a renewal");

    // The 33rd id drops the oldest one.
    let out = w.resume(&w.project, "agent-1", &sid(3), &quiet);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    want.insert(0, sid(2));
    want.truncate(32);
    assert_eq!(lane_sessions_of(&w.entry("agent-1")), want, "the 33rd id");

    // A registration by another session after the lease ended keeps the list.
    w.set_key("agent-1", "lease_until", Some(json!(1)));
    w.lane("agent-1", &sid(4), &quiet);
    want.insert(0, sid(3));
    want.truncate(32);
    assert_eq!(
        lane_sessions_of(&w.entry("agent-1")),
        want,
        "a registration"
    );

    // The record of a release holds the released session first, and the next registration takes
    // the list back into its entry.
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    want.insert(0, sid(4));
    want.truncate(32);
    let record: Value =
        serde_json::from_slice(&fs::read(record_of_agent_one(&w)).unwrap()).unwrap();
    assert_eq!(lane_sessions_of(&record), want, "the record");
    w.lane("agent-1", &sid(5), &quiet);
    assert_eq!(lane_sessions_of(&w.entry("agent-1")), want, "after release");
    assert!(!record_of_agent_one(&w).exists());
}

#[test]
fn an_entry_over_the_size_limit_drops_the_oldest_past_sessions() {
    let w = World::new();
    let quiet = w.unknown("quiet");
    w.lane("agent-1", &sid(1), &quiet);
    // Long ids until no more fit, then the newest one padded so the entry is exactly at the limit.
    let mut entry = w.entry("agent-1");
    let size = |entry: &mut Value, ids: &[String]| {
        entry["lane_sessions"] = json!(ids);
        format!("{entry}\n").len()
    };
    let mut ids: Vec<String> = Vec::new();
    loop {
        let mut more = ids.clone();
        more.push(format!("{:0150}", ids.len()));
        if size(&mut entry, &more) > 4_096 {
            break;
        }
        ids = more;
    }
    let room = 4_096 - size(&mut entry, &ids);
    ids[0].push_str(&"x".repeat(room));
    assert!(ids.len() < 31, "the size, not the cap, must bite: {ids:?}");
    w.set_key("agent-1", "lane_sessions", Some(json!(ids)));

    let out = w.resume(&w.project, "agent-1", &sid(2), &quiet);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let file = fs::metadata(w.entry_file("agent-1")).unwrap().len();
    assert!(file <= 4_096, "{file} bytes");
    let entry = w.entry("agent-1");
    let kept = lane_sessions_of(&entry);
    let mut want = vec![sid(1)];
    want.extend(ids.iter().take(kept.len().saturating_sub(1)).cloned());
    assert_eq!(kept, want, "the newest ids stay");
    assert!(!kept.contains(ids.last().unwrap()), "the oldest one goes");
    assert!(kept.len() + 2 >= ids.len(), "only what must go: {kept:?}");
    assert!(entry["worktree"].is_string(), "{entry}");
}

#[test]
fn a_linked_record_is_never_followed() {
    let w = World::new();
    let target = w.home.path().join("elsewhere.sessions");
    let record = record_text(&[sid(7)]);
    fs::write(&target, &record).unwrap();
    fs::create_dir_all(w.sessions_dir()).unwrap();
    std::os::unix::fs::symlink(&target, record_of_agent_one(&w)).unwrap();
    w.lane("agent-1", &sid(1), &w.listed("one", &sid(1)));
    assert!(
        lane_sessions_of(&w.entry("agent-1")).is_empty(),
        "the linked ids were read"
    );
    let head = w.commit(None);
    w.review_card(1, &head);
    let answer = w.candidates(1);
    assert_eq!(
        reason_of(&answer, "agent-1").as_deref(),
        Some("history_unread"),
        "{answer}"
    );
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    assert_eq!(fs::read_link(record_of_agent_one(&w)).unwrap(), target);
    assert_eq!(fs::read_to_string(&target).unwrap(), record);
}

#[test]
fn a_record_beside_the_entry_counts_for_the_author_check() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.listed("one", &sid(1)));
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, &sid(50), "held_for_review", None);
    w.ready_note(1, &head);
    fs::write(record_of_agent_one(&w), record_text(&[sid(50)])).unwrap();
    let answer = w.candidates(1);
    assert_eq!(
        reason_of(&answer, "agent-1").as_deref(),
        Some("author"),
        "{answer}"
    );
}

#[test]
fn a_listed_entry_with_an_ended_lease_is_not_taken_by_continue() {
    let w = World::new();
    let ended = ["--now", "2026-01-01T00:00:00Z"];
    let tree = w.worktree("lane-new");
    w.lane_at(
        &w.project,
        "agent-1",
        &sid(1),
        &w.listed("one", &sid(1)),
        &ended,
    );
    let before = fs::read(w.entry_file("agent-1")).unwrap();
    let out = w.resume(&tree, "agent-1", &sid(2), &w.listed("two", &sid(2)));
    assert_ne!(out.status.code(), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("records another worktree"),
        "{}",
        text(&out)
    );
    assert_eq!(fs::read(w.entry_file("agent-1")).unwrap(), before);

    // An ended entry whose host cannot say is still taken over from another worktree.
    w.lane_at(&w.project, "agent-2", &sid(3), &w.unknown("three"), &ended);
    let resumed = result(&w.resume(&tree, "agent-2", &sid(4), &w.listed("four", &sid(4))));
    assert_eq!(resumed["status"], json!("continued"), "{resumed}");
}

#[test]
fn a_relative_config_dir_is_unknown() {
    let w = ranking_world(|w| w.unknown("one"));
    // Read from the caller's folder, `rel` would list another session only and answer `absent`.
    fs::create_dir_all(w.project.join("rel").join("sessions")).unwrap();
    write_record(
        &w.project.join("rel"),
        &sid(998),
        1,
        "Mon Jan 1 00:00:00 2024",
    );
    w.set_key("agent-1", "config_dir", Some(json!("rel")));
    let answer = w.candidates(1);
    assert_eq!(
        candidate_lanes(&answer),
        vec!["agent-2", "agent-1"],
        "{answer}"
    );
    assert!(excluded(&answer).is_empty(), "{answer}");
}

#[test]
fn a_lane_renewed_without_a_mode_keeps_its_past_sessions_on_release() {
    let w = World::new();
    let quiet = w.unknown("quiet");
    w.lane("agent-1", &sid(1), &quiet);
    let head = w.commit(None);
    w.card(1, "review");
    w.reserve(1, &sid(1), "held_for_review", None);
    w.ready_note(1, &head);
    // A renewal with the instance and no `--mode` stores no mode.
    let instance = w.show("agent-1")["instance"].as_str().unwrap().to_string();
    let out = w.session_register(
        &w.project,
        &quiet,
        Some(&sid(1)),
        "agent-1",
        &["--instance", &instance],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert_eq!(w.entry("agent-1")["mode"], Value::Null, "a mode was stored");
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    w.lane("agent-1", &sid(2), &w.listed("two", &sid(2)));
    let answer = w.candidates(1);
    assert_eq!(
        reason_of(&answer, "agent-1").as_deref(),
        Some("author"),
        "{answer}"
    );
}

#[test]
fn a_leader_renewal_keeps_the_list_and_a_leader_release_writes_no_record() {
    let w = World::new();
    w.lane("agent-1", &sid(1), &w.unknown("one"));
    w.set_key("agent-1", "mode", Some(json!("leader")));
    w.set_key("agent-1", "lease_until", Some(json!(1)));
    w.set_key("agent-1", "lane_sessions", Some(json!([sid(7)])));
    // A second far ahead, so the renewed lease is live for the release below.
    let renewed =
        moai_cli::lane_registry::renew_leader_lease_without_git(&w.project, &sid(1), 4_000_000_000);
    assert_eq!(renewed, Ok(Some("agent-1".to_string())));
    assert_eq!(lane_sessions_of(&w.entry("agent-1")), vec![sid(7)]);
    let released = w.release("agent-1");
    assert_eq!(released.status.code(), Some(0), "{}", text(&released));
    assert!(!record_of_agent_one(&w).exists());
}
