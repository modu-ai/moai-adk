//! `moai card next` and `moai card list` on a ledger of the size a real project reaches
//! (SPEC-20261126-card-next-speed): about 500 cards, 15,000 events and 9,000 notes.
//!
//! - The two commands do a bounded amount of SQLite work, and neither starts a number of git
//!   processes that grows with the number of cards. The work is counted in SQLite VM instructions
//!   (the library entry points run in this process), which the load of the machine does not move:
//!   nothing here that a gate runs reads a wall clock.
//! - An ignored test, which no gate runs, prints the wall-clock times for a person to read.
//! - The answer is the same with and without the `event_card_kind` index (an earlier ledger file).
//! - The batched head check gives the verdict of the per-head check.
//!
//! The ledger and the repository are temporary and every call is given a temporary HOME; the real
//! moai home state is not read or written.
#![cfg(unix)]

use crate::common;

use common::home::TempHome;
use moai_cli::card::landed::{contained, contained_many, Containment};
use moai_cli::card::{command, work};
use moai_cli::ledger;
use rusqlite::auto_extension::register_auto_extension;
use rusqlite::{ffi, params, Connection};
use serde_json::{json, Value};
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Once;
use std::time::{Duration, Instant};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const SESSION: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const CARDS: i64 = 500;
const EVENTS: i64 = 15_000;
const NOTES: i64 = 9_000;
/// The most SQLite VM instructions `card next` may run on this ledger; 285,494 measured. A read
/// of the 15,000 events once per card is at least one instruction a row, 7.5 million for 500
/// cards, so a cap of about twice the measured value still fails on a scan per card.
const NEXT_VM_STEP_CAP: u64 = 600_000;
/// The same for `card list`; 193,426 measured.
const LIST_VM_STEP_CAP: u64 = 400_000;
/// The most git processes `card next` or `card list` may start on this ledger, the identity
/// resolver's included. The count is the fixed cost of the identity, the tip and the batched head
/// check; one process per card would be hundreds.
const GIT_PROCESS_CAP: usize = 24;

thread_local! {
    /// The SQLite VM instructions this thread has run on connections opened after
    /// [`counting_vm_steps`] installed the counter. Tests side by side each have their own.
    static VM_STEPS: Cell<u64> = const { Cell::new(0) };
}

/// The progress handler: SQLite calls it once per VM instruction; 0 lets the statement go on.
unsafe extern "C" fn count_one_step(_: *mut c_void) -> c_int {
    VM_STEPS.set(VM_STEPS.get() + 1);
    0
}

/// The auto extension SQLite runs for every new connection of this process.
unsafe extern "C" fn install_step_counter(
    db: *mut ffi::sqlite3,
    _: *mut *mut c_char,
    _: *const ffi::sqlite3_api_routines,
) -> c_int {
    // SAFETY: `db` is the connection SQLite is opening, and the handler takes no argument.
    unsafe { ffi::sqlite3_progress_handler(db, 1, Some(count_one_step), std::ptr::null_mut()) };
    ffi::SQLITE_OK
}

/// What `f` answers, and the SQLite VM instructions it ran on this thread. Work SQLite does
/// without instructions (an unfiltered `count(*)`, the pages of a sort) is not counted.
fn counting_vm_steps<T>(f: impl FnOnce() -> T) -> (T, u64) {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        // SAFETY: the extension opens no database and leaves the list of extensions alone.
        unsafe { register_auto_extension(install_step_counter) }.expect("register the counter");
    });
    let before = VM_STEPS.get();
    let out = f();
    (out, VM_STEPS.get() - before)
}

const MFLOW_PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}";

fn git(dir: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    all.extend_from_slice(args);
    common::git::git(dir, &all)
}

/// An absolute `git` on this runner's `PATH`, for the child that has none.
fn git_executable() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git program on PATH")
}

/// A program that appends one line (the arguments) to `$GIT_COUNT_LOG` and runs the real git, so
/// a test can count how many git processes a command starts and which questions they ask.
fn counting_git(dir: &Path) -> PathBuf {
    let script = dir.join("counting-git");
    fs::write(
        &script,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$GIT_COUNT_LOG\"\nexec \"$GIT_COUNT_REAL\" \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    git_bin: PathBuf,
    counter: PathBuf,
    log: PathBuf,
    /// Commits of the integration branch (inside), of a side branch (outside), and one that
    /// names nothing.
    inside: Vec<String>,
    outside: String,
    missing: String,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        let mut inside = Vec::new();
        for n in 0..3 {
            fs::write(project.join(format!("f{n}.txt")), format!("{n}\n")).unwrap();
            git(&project, &["add", &format!("f{n}.txt")]);
            git(&project, &["commit", "-q", "-m", &format!("commit {n}")]);
            inside.push(git(&project, &["rev-parse", "HEAD"]));
        }
        git(&project, &["branch", "integ"]);
        git(&project, &["checkout", "-q", "-b", "side"]);
        fs::write(project.join("side.txt"), "side\n").unwrap();
        git(&project, &["add", "side.txt"]);
        git(&project, &["commit", "-q", "-m", "not integrated"]);
        let outside = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["checkout", "-q", "main"]);
        let cfg = moai_cli::state_root::path(&project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, MFLOW_PROFILE).unwrap();
        let counter = counting_git(home.path());
        let log = home.path().join("git-count.log");
        World {
            p: project.to_str().unwrap().to_string(),
            git_bin: git_executable(),
            home,
            project,
            counter,
            log,
            inside,
            outside,
            missing: "f".repeat(40),
        }
    }

    fn ledger_path(&self) -> PathBuf {
        ledger::ledger_path(self.home.path(), "demo").unwrap()
    }

    /// 500 cards (a `ready` card with a scope and an open criterion each), 15,000 events
    /// (every card has one `card.landed` head: inside the tip, outside it or no commit), and
    /// 9,000 notes. Cards 1..=CARDS get the ids 1..=CARDS.
    fn seed(&self) {
        let mut conn = Connection::open(self.ledger_path()).unwrap();
        let tx = conn.transaction().unwrap();
        let heads = [
            self.inside[0].as_str(),
            self.inside[1].as_str(),
            self.inside[2].as_str(),
            self.outside.as_str(),
            self.missing.as_str(),
        ];
        for id in 1..=CARDS {
            tx.execute(
                "INSERT INTO card (title, state, write_scope, created_by, created_at, updated_at) \
                 VALUES (?1, 'ready', ?2, 'fixture', 1, 1)",
                params![format!("card {id}"), format!("[\"src/area{id}/**\"]")],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO card_ac (card_id, seq, text, updated_at) VALUES (?1, 1, 'one', 1)",
                params![id],
            )
            .unwrap();
            // One landed head per card; a fifth of the heads are real commits of the tip.
            let head = heads[(id as usize) % heads.len()];
            tx.execute(
                "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                 VALUES (?1, 2, 'fixture', ?2, 'card.landed', ?3)",
                params![
                    format!("landed-{id}"),
                    id,
                    json!({ "head": head }).to_string()
                ],
            )
            .unwrap();
        }
        for n in 0..(EVENTS - CARDS) {
            let card = n % CARDS + 1;
            let kind = if n % 3 == 0 { "card.spec" } else { "card.note" };
            tx.execute(
                "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                 VALUES (?1, 3, 'fixture', ?2, ?3, ?4)",
                params![
                    format!("e-{n}"),
                    card,
                    kind,
                    json!({ "to": format!("SPEC-20261126-fixture-{}", n % 40) }).to_string()
                ],
            )
            .unwrap();
        }
        for n in 0..NOTES {
            tx.execute(
                "INSERT INTO card_note (card_id, kind, author, body, created_at) \
                 VALUES (?1, 'comment', 'fixture', ?2, 4)",
                params![n % CARDS + 1, format!("note {n}")],
            )
            .unwrap();
        }
        tx.commit().unwrap();
    }

    fn drop_event_index(&self) {
        Connection::open(self.ledger_path())
            .unwrap()
            .execute_batch("DROP INDEX IF EXISTS event_card_kind;")
            .unwrap();
    }

    fn has_event_index(&self) -> bool {
        Connection::open(self.ledger_path())
            .unwrap()
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'event_card_kind')",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// One `card <verb>` with the counting program also first on `PATH`, where the identity
    /// resolver finds git; the arguments of every git process, one per line.
    fn counting_every_git(&self, verb: &str) -> String {
        let shim = self.home.path().join("shim");
        fs::create_dir_all(&shim).unwrap();
        fs::copy(&self.counter, shim.join("git")).unwrap();
        let rest = std::env::var_os("PATH").expect("PATH");
        let path = std::env::join_paths(std::iter::once(shim).chain(std::env::split_paths(&rest)))
            .unwrap();
        let _ = fs::remove_file(&self.log);
        let out = self
            .home
            .command(&["card", verb, &self.p])
            .env("PATH", path)
            .env("MOAI_GIT_BIN", &self.counter)
            .env("GIT_COUNT_REAL", &self.git_bin)
            .env("GIT_COUNT_LOG", &self.log)
            .env(SESSION_VAR, SESSION)
            .stdin(Stdio::null())
            .output()
            .expect("run moai");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        // A command that starts no git leaves no log.
        match fs::read_to_string(&self.log) {
            Ok(log) => log,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => panic!("the git count log: {e}"),
        }
    }

    /// One `moai card <args> <project>` run: the answer and how long it took. Git runs directly,
    /// without the counting wrapper (one more process per git command).
    fn run(&self, args: &[&str]) -> (Value, Duration) {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.push(&self.p);
        let mut cmd = self.home.command(&all);
        cmd.env("MOAI_GIT_BIN", &self.git_bin)
            .env(SESSION_VAR, SESSION)
            .stdin(Stdio::null());
        let start = Instant::now();
        let out = cmd.output().expect("run moai");
        let took = start.elapsed();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "stdout is not JSON ({e}): {} {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(out.status.code(), Some(0), "{v}");
        (v["result"].clone(), took)
    }

    /// The best time of three runs, in seconds.
    fn best_of_three(&self, args: &[&str]) -> f64 {
        (0..3)
            .map(|_| self.run(args).1.as_secs_f64())
            .fold(f64::MAX, f64::min)
    }
}

/// `value` without the fields that change from run to run. The machine capacity reading of the
/// work cap (`capacity`, `fixed_limit`, `cores`, `load1`) is left out too: the CLI child runs with
/// the test switch that turns it off, the in-process call reads the live machine, and the load
/// moves between the two calls.
fn stable(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| {
                    !matches!(
                        k.as_str(),
                        "now"
                            | "lease_until"
                            | "at"
                            | "capacity"
                            | "fixed_limit"
                            | "cores"
                            | "load1"
                    )
                })
                .map(|(k, v)| (k.clone(), stable(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(stable).collect()),
        other => other.clone(),
    }
}

#[test]
fn card_next_and_card_list_answer_a_real_sized_ledger_within_the_cap() {
    let w = World::new();
    w.seed();
    assert!(w.has_event_index(), "a new ledger has the index");
    for verb in ["next", "list"] {
        let started = w.counting_every_git(verb).lines().count();
        // `card next` does ask git: none there would mean the counter saw nothing.
        assert!(started > 0 || verb == "list", "card {verb}: no git counted");
        assert!(
            started <= GIT_PROCESS_CAP,
            "card {verb} started {started} git processes for {CARDS} cards, cap {GIT_PROCESS_CAP}"
        );
    }
    let (next_cli, _) = w.run(&["next"]);
    let (list_cli, _) = w.run(&["list"]);

    // The work of the same two commands, run here through the entry points the CLI calls.
    let next_here = || work::next(&w.project, w.home.path(), Some(SESSION)).unwrap();
    let list_here = || command::list(&w.project, w.home.path(), None).unwrap();
    let (next, next_steps) = counting_vm_steps(next_here);
    let (list, list_steps) = counting_vm_steps(list_here);
    eprintln!("VM instructions: card next {next_steps}, card list {list_steps}");
    assert_eq!(stable(&next), stable(&next_cli), "card next measured");
    assert_eq!(stable(&list), stable(&list_cli), "card list measured");
    // A counter nothing feeds cannot pass: each command reads every card.
    assert!(
        next_steps >= CARDS as u64 && list_steps >= CARDS as u64,
        "the counter missed the queries: card next {next_steps}, card list {list_steps}"
    );
    // A count of work, not of time: a second run gives the same numbers.
    assert_eq!(counting_vm_steps(next_here).1, next_steps, "card next");
    assert_eq!(counting_vm_steps(list_here).1, list_steps, "card list");
    assert!(
        next_steps <= NEXT_VM_STEP_CAP,
        "card next ran {next_steps} VM instructions, cap {NEXT_VM_STEP_CAP}"
    );
    assert!(
        list_steps <= LIST_VM_STEP_CAP,
        "card list ran {list_steps} VM instructions, cap {LIST_VM_STEP_CAP}"
    );
    // The answers carry the cards: the proofs of landing took the inside heads out of `ready`.
    assert!(
        next["landing"]["checked"] == json!(true),
        "{}",
        next["landing"]
    );
    let listed = list["cards"].as_array().map(Vec::len).unwrap_or(0);
    assert!(listed > 0, "card list answered no card: {list}");
}

/// The wall-clock times on the same ledger, for a person to read: they move with the load of the
/// machine, so no gate runs this and nothing here asserts on them.
#[test]
#[ignore = "timing, no gate runs it: cargo nextest run --offline --locked --test card --run-ignored ignored-only -E 'test(card_next_and_card_list_wall_clock_on_a_real_sized_ledger)' --no-capture"]
fn card_next_and_card_list_wall_clock_on_a_real_sized_ledger() {
    let w = World::new();
    w.seed();
    let next = w.best_of_three(&["next"]);
    let list = w.best_of_three(&["list"]);
    println!("best of three: card next {next:.3} s, card list {list:.3} s");
}

#[test]
fn card_next_asks_for_the_repository_identity_once() {
    let w = World::new();
    w.seed();
    // A session registry makes `card next` read the lanes, which names the project too.
    fs::create_dir_all(moai_cli::session::agent_seq_dir(&w.project).unwrap()).unwrap();
    let log = w.counting_every_git("next");
    let asked = log
        .lines()
        .filter(|l| l.contains("--is-bare-repository"))
        .count();
    assert_eq!(asked, 1, "git processes of one card next:\n{log}");
}

#[test]
fn the_answers_do_not_depend_on_the_event_index() {
    let w = World::new();
    w.seed();
    let (next_with, _) = w.run(&["next"]);
    let (list_with, _) = w.run(&["list"]);
    w.drop_event_index();
    assert!(!w.has_event_index());
    let (next_without, _) = w.run(&["next"]);
    let (list_without, _) = w.run(&["list"]);
    assert_eq!(stable(&next_with), stable(&next_without), "card next");
    assert_eq!(stable(&list_with), stable(&list_without), "card list");
    assert!(
        !w.has_event_index(),
        "a read-only command never makes the index"
    );
}

#[test]
fn the_batched_head_check_gives_the_verdict_of_the_per_head_check() {
    let w = World::new();
    let tip = git(&w.project, &["rev-parse", "integ"]);
    let heads: Vec<&str> = vec![
        w.inside[0].as_str(),
        w.outside.as_str(),
        w.missing.as_str(),
        w.inside[2].as_str(),
        w.outside.as_str(), // a repeated head
        "not-a-sha",
        w.inside[1].as_str(),
    ];
    let many = contained_many(&w.project, &heads, &tip).unwrap();
    for head in &heads {
        let one = contained(&w.project, head, &tip).unwrap();
        assert_eq!(many[*head], one, "head {head}");
    }
    assert_eq!(many[&w.inside[0]], Containment::Inside);
    assert_eq!(many[&w.outside], Containment::Outside);
    assert_eq!(many[&w.missing], Containment::NotACommit);
    assert_eq!(many["not-a-sha"], Containment::NotACommit);
    assert_eq!(
        many.len(),
        heads
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        "one entry per distinct head"
    );
    // No head, or only heads that name nothing, starts no failing git command.
    assert!(contained_many(&w.project, &[], &tip).unwrap().is_empty());
    let none = contained_many(&w.project, &[w.missing.as_str()], &tip).unwrap();
    assert_eq!(none[&w.missing], Containment::NotACommit);
    // A tip that is no commit is an error, as for the per-head check.
    assert!(contained_many(&w.project, &[w.inside[0].as_str()], &w.missing).is_err());
    assert!(contained(&w.project, &w.inside[0], &w.missing).is_err());
}

/// `card next` builds the leader name and the lane prefix from one project name; the session
/// module's own functions must keep the same two forms (SPEC-20261127-launcher-session-names:
/// `leader-<project name>`, and the lane prefix `agent-`, which carries no project name).
#[test]
fn the_leader_name_and_lane_prefix_keep_their_forms_of_the_project_name() {
    let w = World::new();
    let name = moai_cli::session::project_name(&w.project);
    assert_eq!(
        moai_cli::session::leader_session_name(&w.project),
        format!("leader-{name}")
    );
    assert_eq!(moai_cli::session::agent_prefix(&w.project), "agent-");
}
