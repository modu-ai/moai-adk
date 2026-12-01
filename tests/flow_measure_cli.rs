//! `moai flow-measure` (SPEC-20261125-flow-measure): the flow stage times, read from the ledger
//! without writing. Per named card: submit to verdict, pass to done, the failed verdicts, the
//! auditor, the head and the reservation. Per `--hours` window: the events counted apart, the
//! stage percentiles, the share of first verdicts that failed, the `LANE-BLOCKED` kinds and the
//! check receipts of the clone's worktrees by the step that failed.
//!
//! Every command runs against a temporary HOME and a temporary git project; the user's real state
//! folder is not read or written. Ledger rows are inserted with SQL so every time is exactly what
//! a case needs. No `claude` or `orca` process starts, and no Python runs.
#![cfg(unix)]

mod common;

use common::git::git;
use common::home::TempHome;
use moai_cli::check_affected::{summary_line_full, Pick, SummaryParts, Verdict};
use moai_cli::check_flaky::with_words;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const AUDITOR: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const LANE: &str = "22222222-0000-4000-8000-000000000002";
/// The start of every fixture; times below are seconds after it.
const B: i64 = 10_000_000;

struct World {
    home: TempHome,
    project: PathBuf,
    events: Cell<i64>,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    git(&project, &["init", "-q", "-b", "main"]);
    ledger::register(home.path(), "demo").unwrap();
    World {
        home,
        project,
        events: Cell::new(0),
    }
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

/// The 40-hex head of a fixture card.
fn head_of(n: i64, round: i64) -> String {
    format!("{n:020x}{round:020x}")
}

impl World {
    fn project_str(&self) -> String {
        self.project.to_str().unwrap().to_string()
    }

    /// `flow-measure` with `args` and the project of this world.
    fn run(&self, args: &[&str]) -> Output {
        let project = self.project_str();
        let mut all = vec!["flow-measure", "--project", project.as_str()];
        all.extend_from_slice(args);
        let mut cmd = self.home.command(&all);
        cmd.env_remove("CLAUDE_CODE_SESSION_ID");
        cmd.output().expect("run moai")
    }

    fn sql(&self, sql: &str, params: impl rusqlite::Params) {
        let w = ledger::open_write(self.home.path(), "demo").unwrap();
        w.conn().execute(sql, params).unwrap();
    }

    fn card(&self, id: i64, state: &str) {
        self.sql(
            "INSERT INTO card (card_id, title, kind, state, priority, write_scope, created_by, \
             created_at, updated_at, closed_at) \
             VALUES (?1, ?2, 'task', ?3, 'p2', '[\"a.md\"]', 'tester', 1, 2, \
             CASE WHEN ?3 = 'done' THEN 3 END)",
            rusqlite::params![id, format!("card {id}"), state],
        );
    }

    fn reservation(&self, card: i64, generation: i64, status: &str, acquired: i64, updated: i64) {
        self.sql(
            "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
             lease_until, updated_at, worktree, branch) \
             VALUES (?1, ?2, ?3, ?4, ?5, 99999999999, ?6, NULL, NULL)",
            rusqlite::params![card, generation, LANE, status, acquired, updated],
        );
    }

    fn note(&self, card: i64, author: &str, kind: &str, body: &str, at: i64) {
        self.sql(
            "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
             VALUES (?1, ?2, ?3, 'local', ?4, ?5)",
            rusqlite::params![card, kind, author, body, at],
        );
    }

    fn event(&self, card: Option<i64>, kind: &str, actor: &str, at: i64, payload: &Value) {
        let n = self.events.get() + 1;
        self.events.set(n);
        self.sql(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                format!("fm-{n}"),
                at,
                actor,
                card,
                kind,
                payload.to_string()
            ],
        );
    }

    fn verdict(&self, card: i64, pass: bool, head: &str, at: i64) {
        self.event(
            Some(card),
            "card.verdict",
            AUDITOR,
            at,
            &json!({
                "head": head, "base": head_of(0, 0),
                "verdict": if pass { "pass" } else { "fail" },
                "tier": 1, "evidence": "read", "receipt": null, "reviewer": AUDITOR,
            }),
        );
    }

    fn lane_note(&self, card: i64, body: &str, at: i64) {
        self.note(card, "agent-1", "report", body, at);
    }

    fn ready(&self, card: i64, round: i64, at: i64) {
        let head = head_of(card, round);
        self.lane_note(
            card,
            &format!("LANE-READY-INTEGRATION C-{card} head={head}\nbase=x"),
            at,
        );
    }

    fn repaired(&self, card: i64, round: i64, at: i64) {
        let head = head_of(card, round);
        self.lane_note(
            card,
            &format!("REPAIRED C-{card} head={head}\nleftovers: none"),
            at,
        );
    }

    fn finish(&self, card: i64, at: i64) {
        self.event(
            Some(card),
            "card.finish",
            "leader",
            at,
            &json!({"via": "land"}),
        );
    }

    fn landed(&self, card: i64, at: i64) {
        self.event(
            Some(card),
            "card.landed",
            "leader",
            at,
            &json!({"via": "land"}),
        );
    }

    fn added(&self, card: Option<i64>, at: i64) {
        self.event(card, "card.add", "user", at, &json!({}));
    }

    /// A done card whose pass came `p2d` seconds before its finish: ready, pass, finish.
    fn finished_card(&self, id: i64, p2d: i64) {
        self.card(id, "done");
        self.reservation(id, 1, "released", B, B + 100 + 200 + p2d);
        self.ready(id, 1, B + 100);
        self.verdict(id, true, &head_of(id, 1), B + 200);
        self.finish(id, B + 200 + p2d);
    }
}

// ---- AC-1 ----------------------------------------------------------------------------------

#[test]
fn a_project_without_a_ledger_answers_absent_and_a_ledger_is_not_written() {
    let home = TempHome::new();
    let project = home.project("bare");
    git(&project, &["init", "-q", "-b", "main"]);
    let before = home.snapshot();
    let out = home
        .command(&[
            "flow-measure",
            "--project",
            project.to_str().unwrap(),
            "--hours",
            "12",
        ])
        .output()
        .unwrap();
    let r = result(&out);
    assert_eq!(r["ledger"], json!("absent"), "{r}");
    assert_eq!(r["writes"], json!(false));
    assert_eq!(r["window"]["issued"], json!(0), "{r}");
    assert_eq!(
        home.snapshot(),
        before,
        "a project without a ledger must stay as it was"
    );

    // With a ledger and no `--now`: the window ends at the clock of the database, and the files
    // are the same bytes before and after the run.
    let w = world();
    w.card(7, "ready");
    w.added(Some(7), B);
    let before = w.home.snapshot();
    let r = result(&w.run(&["--hours", "12"]));
    let clock = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let now = r["now"].as_i64().expect("now");
    assert!((now - clock).abs() < 30, "now {now} against clock {clock}");
    assert_eq!(r["ledger"], json!("present"));
    assert_eq!(
        r["window"]["issued"],
        json!(0),
        "the fixture event is far outside: {r}"
    );
    assert_eq!(
        w.home.snapshot(),
        before,
        "the ledger files are changed by a read"
    );
}

// ---- AC-2 ----------------------------------------------------------------------------------

#[test]
fn a_card_line_reads_submit_verdict_and_done_by_the_definitions() {
    let w = world();
    w.card(7, "done");
    w.reservation(7, 1, "released", B, B + 2500);
    w.ready(7, 1, B + 100);
    w.verdict(7, false, &head_of(7, 1), B + 700);
    w.verdict(7, false, &head_of(7, 1), B + 800);
    w.repaired(7, 2, B + 1000);
    // A leader note and a decision note that start with a marker are not hand-back notes.
    w.note(
        7,
        "leader",
        "report",
        &format!("REPAIRED C-7 head={}\nquoted", head_of(7, 3)),
        B + 1100,
    );
    w.note(
        7,
        "agent-1",
        "decision",
        &format!("LANE-READY-INTEGRATION C-7 head={}\nquoted", head_of(7, 4)),
        B + 1200,
    );
    w.verdict(7, true, &head_of(7, 2), B + 1600);
    // A hand-back note after the pass is not the submit of that pass.
    w.repaired(7, 5, B + 1800);
    w.finish(7, B + 2500);

    let r = result(&w.run(&["C-7"]));
    let c = &r["cards"][0];
    assert_eq!(c["card"], json!("C-7"), "{r}");
    assert_eq!(c["submit_at"], json!(B + 1000), "{c}");
    assert_eq!(c["verdict_at"], json!(B + 1600), "{c}");
    assert_eq!(c["done_at"], json!(B + 2500), "{c}");
    assert_eq!(c["submit_to_verdict_sec"], json!(600), "{c}");
    assert_eq!(c["pass_to_done_sec"], json!(900), "{c}");
    assert_eq!(c["fail_count"], json!(2), "two fails and one pass: {c}");
    assert_eq!(c["auditor"], json!(AUDITOR), "{c}");
    assert_eq!(c["head"], json!(head_of(7, 2)), "{c}");
    assert_eq!(c["reservation"]["status"], json!("released"), "{c}");
    assert_eq!(c["reservation"]["left_held_at"], json!(B + 2500), "{c}");
    assert_eq!(r["writes"], json!(false));
}

// ---- AC-3 ----------------------------------------------------------------------------------

#[test]
fn a_span_with_a_missing_end_is_null_and_never_zero() {
    let w = world();
    // C-8: handed back, never judged. C-9: passed, never finished, still held. C-10: nothing.
    w.card(8, "ready");
    w.ready(8, 1, B + 100);
    w.card(9, "active");
    w.reservation(9, 1, "held", B, B);
    w.ready(9, 1, B + 100);
    w.verdict(9, true, &head_of(9, 1), B + 400);
    w.card(10, "ready");

    let r = result(&w.run(&["C-8", "C-9", "C-10"]));
    let c8 = &r["cards"][0];
    assert_eq!(c8["submit_to_verdict_sec"], Value::Null, "{c8}");
    assert_eq!(c8["pass_to_done_sec"], Value::Null, "{c8}");
    assert_eq!(c8["verdict_at"], Value::Null, "{c8}");
    assert_eq!(c8["head"], Value::Null, "{c8}");
    assert_eq!(c8["fail_count"], json!(0), "{c8}");
    assert_eq!(c8["reservation"], Value::Null, "{c8}");
    let c9 = &r["cards"][1];
    assert_eq!(c9["submit_to_verdict_sec"], json!(300), "{c9}");
    assert_eq!(c9["pass_to_done_sec"], Value::Null, "{c9}");
    assert_eq!(c9["done_at"], Value::Null, "{c9}");
    assert_eq!(c9["reservation"]["status"], json!("held"), "{c9}");
    assert_eq!(c9["reservation"]["left_held_at"], Value::Null, "{c9}");
    let c10 = &r["cards"][2];
    assert_eq!(c10["submit_at"], Value::Null, "{c10}");
    assert_eq!(c10["submit_to_verdict_sec"], Value::Null, "{c10}");
}

// ---- AC-4 ----------------------------------------------------------------------------------

#[test]
fn the_percentiles_are_nearest_rank_and_carry_the_raw_values() {
    let w = world();
    // Inserted out of order: the summary sorts.
    for (id, p2d) in [(21, 300), (22, 60), (23, 240), (24, 120), (25, 180)] {
        w.finished_card(id, p2d);
    }
    let r = result(&w.run(&["C-21", "C-22", "C-23", "C-24", "C-25"]));
    let s = &r["pass_to_done"];
    assert_eq!(s["n"], json!(5), "{s}");
    assert_eq!(s["p50_sec"], json!(180), "rank ceil(0.5 * 5) = 3: {s}");
    assert_eq!(s["p90_sec"], json!(300), "rank ceil(0.9 * 5) = 5: {s}");
    assert_eq!(s["values_sec"], json!([60, 120, 180, 240, 300]), "{s}");

    // One sample: both percentiles are that value.
    let r = result(&w.run(&["C-24"]));
    let s = &r["pass_to_done"];
    assert_eq!(
        (s["n"].clone(), s["p50_sec"].clone(), s["p90_sec"].clone()),
        (json!(1), json!(120), json!(120)),
        "{s}"
    );

    // No sample: `null`, never zero, and the count is zero.
    w.card(30, "ready");
    let r = result(&w.run(&["C-30"]));
    let s = &r["pass_to_done"];
    assert_eq!(s["n"], json!(0), "{s}");
    assert_eq!(s["p50_sec"], Value::Null, "{s}");
    assert_eq!(s["p90_sec"], Value::Null, "{s}");
    assert_eq!(s["values_sec"], json!([]), "{s}");
}

// ---- AC-5 ----------------------------------------------------------------------------------

#[test]
fn a_window_counts_issued_landed_and_finished_apart() {
    let w = world();
    let now = B + 100_000;
    w.card(1, "done");
    // issued: inside, on the edge (counted), one second outside, in the future.
    w.added(Some(1), now - 10);
    w.added(Some(1), now - 3600);
    w.added(Some(1), now - 3601);
    w.added(Some(1), now + 5);
    // landed: one inside, one outside.
    w.landed(1, now - 100);
    w.landed(1, now - 7200);
    // finished: three inside.
    w.finish(1, now - 300);
    w.finish(1, now - 200);
    w.finish(1, now - 100);
    // Another kind in the window is not counted.
    w.event(Some(1), "card.reclaim", "leader", now - 50, &json!({}));

    let r = result(&w.run(&["--hours", "1", "--now", &now.to_string()]));
    let win = &r["window"];
    assert_eq!(win["hours"], json!(1), "{win}");
    assert_eq!(win["since"], json!(now - 3600), "{win}");
    assert_eq!(win["until"], json!(now), "{win}");
    assert_eq!(win["issued"], json!(2), "{win}");
    assert_eq!(win["landed"], json!(1), "{win}");
    assert_eq!(win["finished"], json!(3), "{win}");
}

// ---- AC-6 ----------------------------------------------------------------------------------

#[test]
fn a_window_gives_stage_percentiles_first_verdict_fail_share_and_block_kinds() {
    let w = world();
    let now = B + 100_000;
    let t = now - 30_000;

    // C-31: taken, handed back, failed, repaired, passed, landed, finished.
    w.card(31, "done");
    w.reservation(31, 1, "released", t, t + 2700);
    w.ready(31, 1, t + 600);
    w.verdict(31, false, &head_of(31, 1), t + 1200);
    w.repaired(31, 2, t + 1500);
    w.verdict(31, true, &head_of(31, 2), t + 2100);
    w.landed(31, t + 2400);
    w.finish(31, t + 2700);
    // C-32: passed at the first verdict, landed, finished.
    w.card(32, "done");
    w.reservation(32, 1, "released", t, t + 1900);
    w.ready(32, 1, t + 100);
    w.verdict(32, true, &head_of(32, 1), t + 400);
    w.landed(32, t + 1000);
    w.finish(32, t + 1900);
    // C-33: handed back and failed, nothing after.
    w.card(33, "ready");
    w.reservation(33, 1, "released", t, t + 1300);
    w.ready(33, 1, t + 300);
    w.verdict(33, false, &head_of(33, 1), t + 1200);
    // C-34: judged long before the window; none of its spans may count.
    w.card(34, "done");
    w.reservation(34, 1, "released", now - 90_000, now - 80_000);
    w.ready(34, 1, now - 90_000 + 100);
    w.verdict(34, true, &head_of(34, 1), now - 90_000 + 5100);
    w.landed(34, now - 84_000);
    w.finish(34, now - 80_000);

    // LANE-BLOCKED notes: four in the window, one before it, one that is not a block.
    w.lane_note(31, "LANE-BLOCKED kind=decision C-31 which option", t + 10);
    w.lane_note(32, "LANE-BLOCKED kind=permission C-32 write denied", t + 20);
    w.lane_note(33, "LANE-BLOCKED kind=decision C-33 another choice", t + 30);
    w.lane_note(33, "LANE-BLOCKED C-33 no kind word here", t + 40);
    w.lane_note(33, "LANE-BLOCKED kind=decision C-33 long ago", now - 90_000);
    w.lane_note(33, "NOT-A-BLOCK kind=decision", t + 50);

    let r = result(&w.run(&["--hours", "10", "--now", &now.to_string()]));
    let win = &r["window"];
    let stage = |name: &str| {
        let s = &win["stages"][name];
        (s["n"].clone(), s["p50_sec"].clone(), s["p90_sec"].clone())
    };
    // take_to_submit: 600, 100, 300 -> sorted 100, 300, 600.
    assert_eq!(
        stage("take_to_submit"),
        (json!(3), json!(300), json!(600)),
        "{win}"
    );
    // submit_to_verdict: 600 and 600 (C-31), 300 (C-32), 900 (C-33) -> 300, 600, 600, 900.
    assert_eq!(
        stage("submit_to_verdict"),
        (json!(4), json!(600), json!(900)),
        "{win}"
    );
    // pass_to_landed: 300 (C-31), 600 (C-32).
    assert_eq!(
        stage("pass_to_landed"),
        (json!(2), json!(300), json!(600)),
        "{win}"
    );
    // pass_to_done: 600 (C-31), 1500 (C-32).
    assert_eq!(
        stage("pass_to_done"),
        (json!(2), json!(600), json!(1500)),
        "{win}"
    );

    // First verdicts in the window: C-31 fail, C-32 pass, C-33 fail.
    let fv = &win["first_verdict"];
    assert_eq!(fv["n"], json!(3), "{fv}");
    assert_eq!(fv["fail"], json!(2), "{fv}");
    assert!(
        (fv["fail_rate"].as_f64().unwrap() - 0.67).abs() < 1e-9,
        "{fv}"
    );

    let lb = &win["lane_blocked"];
    assert_eq!(lb["total"], json!(4), "{lb}");
    assert_eq!(
        lb["kinds"],
        json!({"decision": 2, "permission": 1, "unspecified": 1}),
        "{lb}"
    );

    // A window with nothing in it: counts zero, summaries and the share are `null`.
    let r = result(&w.run(&["--hours", "1", "--now", &(B + 5).to_string()]));
    let win = &r["window"];
    assert_eq!(win["issued"], json!(0), "{win}");
    assert_eq!(win["stages"]["pass_to_done"]["n"], json!(0), "{win}");
    assert_eq!(
        win["stages"]["pass_to_done"]["p50_sec"],
        Value::Null,
        "{win}"
    );
    assert_eq!(win["first_verdict"]["fail_rate"], Value::Null, "{win}");
    assert_eq!(win["lane_blocked"]["total"], json!(0), "{win}");
}

// ---- AC-7 ----------------------------------------------------------------------------------

#[test]
fn the_table_lines_carry_the_numbers_of_the_json() {
    let w = world();
    let now = B + 100_000;
    w.card(7, "done");
    w.reservation(7, 1, "released", B, B + 2500);
    w.ready(7, 1, B + 1000);
    w.verdict(7, true, &head_of(7, 1), B + 1600);
    w.finish(7, B + 2500);

    let r = result(&w.run(&["C-7"]));
    let lines: Vec<String> = r["table"]
        .as_array()
        .expect("table")
        .iter()
        .map(|l| l.as_str().expect("a line").to_string())
        .collect();
    let card_line = lines
        .iter()
        .find(|l| l.contains("C-7"))
        .unwrap_or_else(|| panic!("no line names C-7: {lines:?}"));
    assert!(card_line.contains("10.0"), "600 s is 10.0 min: {card_line}");
    assert!(card_line.contains("15.0"), "900 s is 15.0 min: {card_line}");
    assert!(card_line.contains("released"), "{card_line}");
    let summary = lines
        .iter()
        .find(|l| l.contains("pass_to_done"))
        .expect("summary line");
    assert!(
        summary.contains("n=1") && summary.contains("P50") && summary.contains("15.0"),
        "{summary}"
    );

    let r = result(&w.run(&["--hours", "100", "--now", &now.to_string()]));
    let joined = r["table"]
        .as_array()
        .expect("table")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "issued",
        "landed",
        "finished",
        "take_to_submit",
        "submit_to_verdict",
        "pass_to_landed",
        "pass_to_done",
        "first_verdict",
        "LANE-BLOCKED",
    ] {
        assert!(
            joined.contains(needle),
            "the window table lacks `{needle}`:\n{joined}"
        );
    }
}

// ---- AC-8 ----------------------------------------------------------------------------------

#[test]
fn a_bad_argument_is_refused_by_name_and_writes_nothing() {
    let w = world();
    w.card(7, "ready");
    let before = w.home.snapshot();
    let cases: [(&[&str], &str); 5] = [
        (&[], "--hours"),
        (&["C-x"], "C-x"),
        (&["C-999"], "C-999"),
        (&["--hours", "0"], "--hours"),
        (&["--hours", "abc"], "--hours"),
    ];
    for (args, names) in cases {
        let out = w.run(args);
        assert_ne!(
            out.status.code(),
            Some(0),
            "{args:?} must be refused: {}",
            text(&out)
        );
        assert!(
            text(&out).contains(names),
            "{args:?} must name `{names}`: {}",
            text(&out)
        );
    }
    assert_eq!(w.home.snapshot(), before, "a refusal wrote something");
}

// ---- landing parts (SPEC-20261129-flow-measure-landing-parts) ------------------------------

/// The start of the git fixtures: a time git reads as an epoch.
const T: i64 = 1_700_000_000;

const FLOW_PROFILE: &str = r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"], "work_flow": {"flow": "next-flow", "integration_branch": "integ"}}"#;

const IDENT: [&str; 4] = [
    "-c",
    "user.name=fixture",
    "-c",
    "user.email=fixture@example.invalid",
];

fn write_profile(project: &std::path::Path) {
    let state = project.join(moai_cli::PROJECT_STATE_DIR);
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("project.yaml"), FLOW_PROFILE).unwrap();
}

/// A project whose profile names the integration branch `integ`.
fn flow_world() -> World {
    let w = world();
    write_profile(&w.project);
    git(&w.project, &["symbolic-ref", "HEAD", "refs/heads/integ"]);
    w
}

impl World {
    /// A commit with the empty tree, these parents and this committer time.
    fn commit(&self, at: i64, message: &str, parents: &[&str]) -> String {
        let tree = git(&self.project, &["hash-object", "-t", "tree", "/dev/null"]);
        let mut cmd = common::git::command();
        cmd.args(IDENT)
            .args(["commit-tree", tree.as_str(), "-m", message]);
        for parent in parents {
            cmd.args(["-p", parent]);
        }
        cmd.current_dir(&self.project)
            .env("GIT_AUTHOR_DATE", format!("{at} +0000"))
            .env("GIT_COMMITTER_DATE", format!("{at} +0000"));
        let out = cmd.output().expect("spawn git");
        assert!(out.status.success(), "{}", text(&out));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// One ref update with a reflog line of this time and this reason.
    fn update_ref(&self, at: i64, name: &str, sha: &str, reason: &str) {
        let mut args = IDENT.to_vec();
        args.extend_from_slice(&["update-ref", "--create-reflog", "-m", reason, name, sha]);
        common::git::git_pinned(&self.project, &args, Some(&at.to_string()));
    }

    /// The summary log `card land-batch` leaves: named by the last join, written at `end`.
    fn batch_log(&self, base: &str, last: &str, number: u32, end: i64, result: &str) {
        let dir = self.project.join("target/land-batch");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{}-{number}.log", &last[..12]));
        std::fs::write(
            &path,
            format!(
                "check-affected base={} head={} targets=3 test=0 result={result}\n",
                &base[..12],
                &last[..12]
            ),
        )
        .unwrap();
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(end as u64);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(at)
            .unwrap();
    }

    /// Where the time record of that log goes: the same stem (SPEC-20261129-landing-check-times).
    fn time_record_path(&self, last: &str, number: u32) -> PathBuf {
        self.project
            .join("target/land-batch")
            .join(format!("{}-{number}.times.json", &last[..12]))
    }

    /// The time record beside a batch log, written at `at`.
    fn time_record(&self, last: &str, number: u32, at: i64, body: &str) {
        let path = self.time_record_path(last, number);
        std::fs::write(&path, body).unwrap();
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(at as u64);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(at)
            .unwrap();
    }

    fn land_started(&self, card: i64, at: i64, tip: &str, head: &str) {
        self.event(
            Some(card),
            "card.land_started",
            "leader",
            at,
            &json!({"branch": "integ", "tip": tip, "head": head, "by": "leader"}),
        );
    }

    /// `card.landed` as the product writes it: `tip` is the tip after the move.
    fn landed_head(&self, card: i64, at: i64, head: &str) {
        self.event(
            Some(card),
            "card.landed",
            "leader",
            at,
            &json!({"head": head, "tip": head, "via": "finish"}),
        );
    }

    fn window(&self) -> Value {
        let now = (T + 10_000).to_string();
        result(&self.run(&["--hours", "24", "--now", &now]))
    }
}

/// The two heads of the batch fixture, in landing order.
struct Batch {
    tip: String,
    first: String,
    second: String,
}

/// C-1 passed at T+100, C-2 at T+200; both were joined at T+300, the batch check ended at T+900,
/// C-1 landed T+920..T+923 and C-2 T+930..T+931.
fn batch_fixture(w: &World) -> Batch {
    let tip = w.commit(T - 1000, "base", &[]);
    let a = w.commit(T - 500, "lane a", &[&tip]);
    let b = w.commit(T - 400, "lane b", &[&tip]);
    let first = w.commit(T + 300, "join a", &[&tip, &a]);
    let second = w.commit(T + 300, "join b", &[&first, &b]);
    w.update_ref(T + 931, "refs/heads/integ", &second, "landing");
    for (card, head, pass) in [(1, &a, T + 100), (2, &b, T + 200)] {
        w.card(card, "done");
        w.verdict(card, true, head, pass);
    }
    w.batch_log(&tip, &second, 1, T + 900, "PASS");
    w.land_started(1, T + 920, &tip, &first);
    w.landed_head(1, T + 923, &first);
    w.land_started(2, T + 930, &first, &second);
    w.landed_head(2, T + 931, &second);
    Batch { tip, first, second }
}

/// The landing row of `card` in a list of landing rows.
fn row<'a>(landings: &'a Value, card: &str) -> &'a Value {
    landings
        .as_array()
        .expect("landings")
        .iter()
        .find(|l| l["card"] == json!(card))
        .unwrap_or_else(|| panic!("no landing of {card}: {landings}"))
}

fn secs(row: &Value, part: &str) -> Value {
    assert!(row["parts"][part].is_object(), "no part `{part}`: {row}");
    row["parts"][part]["sec"].clone()
}

/// The reason of a part that must not carry a number.
fn not_read(row: &Value, part: &str) -> String {
    assert_eq!(secs(row, part), Value::Null, "`{part}` has a number: {row}");
    row["parts"][part]["not_read"]
        .as_str()
        .unwrap_or_else(|| panic!("`{part}` gives no reason: {row}"))
        .to_string()
}

#[test]
fn landing_parts_of_a_batch_add_up_to_pass_to_landed() {
    let w = flow_world();
    let batch = batch_fixture(&w);

    let r = w.window();
    let landings = &r["window"]["landings"];
    for (card, head, want, total) in [
        ("C-1", &batch.first, [200, 600, 20, 3], 823),
        ("C-2", &batch.second, [100, 600, 30, 1], 731),
    ] {
        let l = row(landings, card);
        assert_eq!(l["head"], json!(head), "{l}");
        assert_eq!(l["pass_to_landed_sec"], json!(total), "{l}");
        let names = ["join", "check", "preflight", "ledger_write"];
        let got: Vec<Value> = names.iter().map(|p| secs(l, p)).collect();
        assert_eq!(got, want.map(|s| json!(s)).to_vec(), "{l}");
        assert_eq!(want.iter().sum::<i64>(), total, "{l}");
        for part in ["slot_wait", "test"] {
            let why = not_read(l, part);
            assert!(
                why.contains("not recorded") && why.contains("check"),
                "{part}: {why}"
            );
        }
    }

    // The named cards carry the same rows, and the table lines name them.
    let r = result(&w.run(&["C-1"]));
    let mine = &r["cards"][0]["landings"];
    assert_eq!(secs(row(mine, "C-1"), "check"), json!(600), "{r}");
    let table = r["table"].to_string();
    assert!(
        table.contains("join 200 s") && table.contains("slot_wait -"),
        "{table}"
    );
}

#[test]
fn landing_parts_push_reads_only_the_push_that_brought_the_head() {
    let w = flow_world();
    let batch = batch_fixture(&w);
    let remote = "refs/remotes/origin/integ";
    let side = w.commit(T + 10, "elsewhere", &[&batch.tip]);
    w.update_ref(T + 800, remote, &batch.tip, "update by push");
    // A push and a fetch that do not hold the head are not the push of the landing.
    w.update_ref(T + 924, remote, &side, "update by push");
    w.update_ref(T + 925, remote, &batch.tip, "fetch: forced-update");
    w.update_ref(T + 940, remote, &batch.second, "update by push");

    let r = w.window();
    let landings = &r["window"]["landings"];
    assert_eq!(secs(row(landings, "C-1"), "push"), json!(17), "{r}");
    assert_eq!(secs(row(landings, "C-2"), "push"), json!(9), "{r}");

    // The time of the push is unknown, so a later push that also holds the head is not it:
    // a fetch brought the head first, the reflog starts with the push, or there is no ref.
    for case in ["fetched first", "reflog starts here", "no ref"] {
        let w = flow_world();
        let batch = batch_fixture(&w);
        let later = w.commit(T + 940, "later", &[&batch.second]);
        if case == "fetched first" {
            w.update_ref(T + 800, remote, &batch.tip, "update by push");
            w.update_ref(T + 935, remote, &batch.second, "fetch: fast-forward");
        }
        if case != "no ref" {
            w.update_ref(T + 950, remote, &later, "update by push");
        }
        let r = w.window();
        for card in ["C-1", "C-2"] {
            let why = not_read(row(&r["window"]["landings"], card), "push");
            assert!(why.contains("update by push"), "{case}: {why}");
        }
    }
}

#[test]
fn landing_parts_not_read_say_why_and_are_never_zero() {
    let w = flow_world();
    let tip = w.commit(T - 1000, "base", &[]);
    let heads: Vec<String> = (1..=4)
        .map(|n| w.commit(T - 500 + n, &format!("lane {n}"), &[&tip]))
        .collect();
    for (card, head) in (1..=4).zip(&heads) {
        w.card(card, "done");
        w.verdict(card, true, head, T + 100);
    }
    // C-1: joined, but its check left only a FAIL line.
    let join1 = w.commit(T + 300, "join 1", &[&tip, &heads[0]]);
    w.batch_log(&tip, &join1, 1, T + 900, "FAIL");
    w.land_started(1, T + 920, &tip, &join1);
    w.landed_head(1, T + 921, &join1);
    // C-2: the audited head stood on the tip, so no join commit was made.
    w.batch_log(&tip, &heads[1], 1, T + 900, "PASS");
    w.land_started(2, T + 910, &tip, &heads[1]);
    w.landed_head(2, T + 911, &heads[1]);
    // C-3: joined and checked, but the ledger has no `card.land_started`.
    let join3 = w.commit(T + 300, "join 3", &[&tip, &heads[2]]);
    w.batch_log(&tip, &join3, 1, T + 900, "PASS");
    w.landed_head(3, T + 930, &join3);
    // C-4: the log was written after the landing started.
    let join4 = w.commit(T + 300, "join 4", &[&tip, &heads[3]]);
    w.batch_log(&tip, &join4, 1, T + 5000, "PASS");
    w.land_started(4, T + 940, &tip, &join4);
    w.landed_head(4, T + 941, &join4);

    let r = w.window();
    let landings = &r["window"]["landings"];
    let c1 = row(landings, "C-1");
    assert_eq!(secs(c1, "join"), json!(200), "{c1}");
    assert_eq!(secs(c1, "ledger_write"), json!(1), "{c1}");
    for part in ["check", "preflight"] {
        let why = not_read(c1, part);
        assert!(why.contains("no passing batch log"), "{part}: {why}");
    }
    let c2 = row(landings, "C-2");
    assert!(not_read(c2, "join").contains("no join commit"), "{c2}");
    assert!(not_read(c2, "check").contains("no join commit"), "{c2}");
    assert_eq!(secs(c2, "preflight"), json!(10), "{c2}");
    let c3 = row(landings, "C-3");
    assert_eq!(secs(c3, "check"), json!(600), "{c3}");
    for part in ["preflight", "ledger_write"] {
        let why = not_read(c3, part);
        assert!(why.contains("card.land_started"), "{part}: {why}");
    }
    let c4 = row(landings, "C-4");
    for part in ["check", "preflight"] {
        let why = not_read(c4, part);
        assert!(why.contains("out of order"), "{part}: {why}");
    }

    // A folder git does not know: the ledger parts stay, the git parts give the reason.
    let w = {
        let home = TempHome::new();
        let project = home.project("demo");
        write_profile(&project);
        ledger::register(home.path(), "demo").unwrap();
        World {
            home,
            project,
            events: Cell::new(0),
        }
    };
    let head = head_of(7, 1);
    w.card(7, "done");
    w.verdict(7, true, &head, T + 100);
    w.land_started(7, T + 200, &head_of(0, 0), &head);
    w.landed_head(7, T + 203, &head);
    let r = w.window();
    let c7 = row(&r["window"]["landings"], "C-7");
    assert_eq!(secs(c7, "ledger_write"), json!(3), "{c7}");
    assert_eq!(c7["pass_to_landed_sec"], json!(103), "{c7}");
    for part in ["join", "check", "preflight", "push"] {
        assert!(not_read(c7, part).contains("git"), "{part}: {c7}");
    }
}

#[test]
fn landing_parts_summary_gives_percentiles_only_for_five_samples() {
    let w = flow_world();
    let tip = w.commit(T - 1000, "base", &[]);
    for card in 1..=5i64 {
        let lane = w.commit(T - 500 + card, &format!("lane {card}"), &[&tip]);
        w.card(card, "done");
        w.verdict(card, true, &lane, T + 100);
        // The fifth head lands without a join commit: `join` has four samples.
        let head = if card < 5 {
            w.commit(T + 100 + 10 * card, &format!("join {card}"), &[&tip, &lane])
        } else {
            lane.clone()
        };
        w.land_started(card, T + 1000, &tip, &head);
        w.landed_head(card, T + 1000 + card, &head);
    }

    let r = w.window();
    let parts = &r["window"]["parts"];
    let write = &parts["ledger_write"];
    assert_eq!(
        (&write["n"], &write["p50_sec"], &write["p90_sec"]),
        (&json!(5), &json!(3), &json!(5)),
        "{parts}"
    );
    assert!(write.get("too_few").is_none(), "{write}");
    for (name, n) in [("join", 4), ("check", 0), ("slot_wait", 0), ("push", 0)] {
        let s = &parts[name];
        assert_eq!(s["n"], json!(n), "{name}: {parts}");
        assert_eq!(s["p50_sec"], Value::Null, "{name}: {s}");
        assert_eq!(s["p90_sec"], Value::Null, "{name}: {s}");
        assert!(
            s["too_few"].as_str().is_some_and(|t| t.contains('5')),
            "{name}: {s}"
        );
    }
    let table = r["table"].to_string();
    assert!(
        table.contains("ledger_write  n=5  P50 3 s  P90 5 s"),
        "{table}"
    );
    assert!(table.contains("join  n=4  too few"), "{table}");
}

/// SPEC-20261129-landing-check-times AC-7
#[test]
fn landing_parts_time_record_is_read_beside_the_log() {
    // A record written in the same second as its log is not older than it; zero is a number.
    for (slot_wait, test, written) in [(12, 345, T + 900), (0, 0, T + 901)] {
        let w = flow_world();
        let batch = batch_fixture(&w);
        w.time_record(
            &batch.second,
            1,
            written,
            &format!("{{\"slot_wait_sec\":{slot_wait},\"test_step_sec\":{test}}}\n"),
        );

        let r = w.window();
        for card in ["C-1", "C-2"] {
            let l = row(&r["window"]["landings"], card);
            assert_eq!(l["parts"]["slot_wait"], json!({"sec": slot_wait}), "{l}");
            assert_eq!(l["parts"]["test"], json!({"sec": test}), "{l}");
            // The two lie inside `check`: the four parts alone make the whole span.
            let sum: i64 = ["join", "check", "preflight", "ledger_write"]
                .iter()
                .map(|p| secs(l, p).as_i64().expect("a number"))
                .sum();
            assert_eq!(l["pass_to_landed_sec"], json!(sum), "{l}");
        }
        for part in ["slot_wait", "test"] {
            assert_eq!(r["window"]["parts"][part]["n"], json!(2), "{part}: {r}");
        }

        let r = result(&w.run(&["C-1"]));
        let mine = row(&r["cards"][0]["landings"], "C-1");
        assert_eq!(secs(mine, "slot_wait"), json!(slot_wait), "{r}");
        assert_eq!(secs(mine, "test"), json!(test), "{r}");
        let table = r["table"].to_string();
        assert!(
            table.contains(&format!("slot_wait {slot_wait} s"))
                && table.contains(&format!("test {test} s")),
            "{table}"
        );
    }
}

/// What one of the two parts must answer: a number, or the words of its reason.
type Want = std::result::Result<i64, &'static str>;

fn assert_recorded(l: &Value, part: &str, want: Want, case: &str) {
    match want {
        Ok(n) => assert_eq!(l["parts"][part], json!({"sec": n}), "{case} {part}: {l}"),
        Err(words) => {
            let why = not_read(l, part);
            for needle in [words, "not recorded", "`check`"] {
                assert!(
                    why.contains(needle),
                    "{case} {part} lacks `{needle}`: {why}"
                );
            }
        }
    }
}

/// SPEC-20261129-landing-check-times AC-8
#[test]
fn landing_parts_time_record_that_cannot_be_used_is_not_read() {
    const GOOD: &str = r#"{"slot_wait_sec":5,"test_step_sec":7}"#;
    const UNREAD: Want = Err("cannot be read");
    // The most bytes a record may have; the writer's is under a hundred.
    const CAP: usize = 4096;
    let padded = |len: usize| format!("{GOOD}{}", " ".repeat(len - GOOD.len()));

    // One record beside the only log (written at T+900): (case, record, its time, wanted).
    let cases: Vec<(&str, Option<String>, i64, Want, Want)> = vec![
        (
            "no record",
            None,
            0,
            Err("no time record"),
            Err("no time record"),
        ),
        ("empty", Some(String::new()), T + 900, UNREAD, UNREAD),
        ("not JSON", Some("12 s".into()), T + 900, UNREAD, UNREAD),
        (
            "not an object",
            Some("[5,7]".into()),
            T + 900,
            UNREAD,
            UNREAD,
        ),
        (
            "negative",
            Some(r#"{"slot_wait_sec":-1,"test_step_sec":7}"#.into()),
            T + 900,
            UNREAD,
            Ok(7),
        ),
        (
            "not an integer",
            Some(r#"{"slot_wait_sec":5,"test_step_sec":1.5}"#.into()),
            T + 900,
            Ok(5),
            UNREAD,
        ),
        (
            "text and no key",
            Some(r#"{"slot_wait_sec":"5"}"#.into()),
            T + 900,
            UNREAD,
            UNREAD,
        ),
        (
            "null slot wait",
            Some(r#"{"slot_wait_sec":null,"test_step_sec":7}"#.into()),
            T + 900,
            Err("not measure"),
            Ok(7),
        ),
        (
            "null test",
            Some(r#"{"slot_wait_sec":5,"test_step_sec":null}"#.into()),
            T + 900,
            Ok(5),
            Err("not measure"),
        ),
        (
            "older than the log",
            Some(GOOD.into()),
            T + 899,
            Err("older than"),
            Err("older than"),
        ),
        ("at the size cap", Some(padded(CAP)), T + 900, Ok(5), Ok(7)),
        (
            "over the size cap",
            Some(padded(CAP + 1)),
            T + 900,
            UNREAD,
            UNREAD,
        ),
    ];
    for (case, body, written, slot_wait, test) in cases {
        let w = flow_world();
        let batch = batch_fixture(&w);
        if let Some(body) = body {
            w.time_record(&batch.second, 1, written, &body);
        }
        let r = w.window();
        let l = row(&r["window"]["landings"], "C-1");
        assert_eq!(secs(l, "check"), json!(600), "{case}: {l}");
        assert_recorded(l, "slot_wait", slot_wait, case);
        assert_recorded(l, "test", test, case);
    }

    // A link is not followed and a FIFO is not opened.
    for case in ["a link", "a FIFO"] {
        let w = flow_world();
        let batch = batch_fixture(&w);
        let path = w.time_record_path(&batch.second, 1);
        if case == "a link" {
            let elsewhere = w.project.join("target/elsewhere.json");
            std::fs::write(&elsewhere, GOOD).unwrap();
            std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
        } else {
            let made = std::process::Command::new("mkfifo")
                .arg(&path)
                .status()
                .unwrap();
            assert!(made.success(), "mkfifo");
        }
        let r = w.window();
        let l = row(&r["window"]["landings"], "C-1");
        assert_recorded(l, "slot_wait", UNREAD, case);
        assert_recorded(l, "test", UNREAD, case);
    }

    // Two passing logs cover the head: the newest one before the landing decides, and the record
    // of another log is not borrowed. Log 2 is written at T+910, log 3 after the landings.
    for chosen_has_a_record in [false, true] {
        let w = flow_world();
        let batch = batch_fixture(&w);
        w.batch_log(&batch.tip, &batch.second, 2, T + 910, "PASS");
        w.batch_log(&batch.tip, &batch.second, 3, T + 5000, "PASS");
        w.time_record(&batch.second, 1, T + 900, GOOD);
        w.time_record(
            &batch.second,
            3,
            T + 5000,
            r#"{"slot_wait_sec":90,"test_step_sec":91}"#,
        );
        let (slot_wait, test): (Want, Want) = if chosen_has_a_record {
            w.time_record(
                &batch.second,
                2,
                T + 910,
                r#"{"slot_wait_sec":30,"test_step_sec":31}"#,
            );
            (Ok(30), Ok(31))
        } else {
            (Err("no time record"), Err("no time record"))
        };
        let r = w.window();
        let l = row(&r["window"]["landings"], "C-1");
        assert_eq!(secs(l, "check"), json!(610), "{l}");
        assert_recorded(l, "slot_wait", slot_wait, "two logs");
        assert_recorded(l, "test", test, "two logs");
    }

    // No passing log to read a record beside: the reason still says why, and neither the record
    // of a FAIL log nor a record with no log is used.
    let w = flow_world();
    let batch = batch_fixture(&w);
    w.batch_log(&batch.tip, &batch.second, 1, T + 900, "FAIL");
    w.time_record(&batch.second, 1, T + 900, GOOD);
    w.time_record(&batch.second, 2, T + 900, GOOD);
    let r = w.window();
    let l = row(&r["window"]["landings"], "C-1");
    assert_recorded(l, "slot_wait", Err("no passing batch log"), "no log");
    assert_recorded(l, "test", Err("no passing batch log"), "no log");
}

#[test]
fn landing_parts_from_a_linked_worktree_read_the_primary_logs_and_write_nothing() {
    let w = flow_world();
    let batch = batch_fixture(&w);
    let remote = "refs/remotes/origin/integ";
    w.update_ref(T + 800, remote, &batch.tip, "update by push");
    w.update_ref(T + 940, remote, &batch.second, "update by push");
    let linked = w.home.path().join("work/linked");
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            linked.to_str().unwrap(),
            &batch.second,
        ],
    );
    write_profile(&linked);

    let before = w.home.snapshot();
    let out = w
        .home
        .command(&[
            "flow-measure",
            "--project",
            linked.to_str().unwrap(),
            "--hours",
            "24",
            "--now",
            &(T + 10_000).to_string(),
        ])
        .output()
        .unwrap();
    let r = result(&out);
    let c1 = row(&r["window"]["landings"], "C-1");
    assert_eq!(secs(c1, "check"), json!(600), "{c1}");
    assert_eq!(secs(c1, "push"), json!(17), "{c1}");
    assert_eq!(r["writes"], json!(false));
    assert_eq!(w.home.snapshot(), before, "the measure changed a file");
}

// ---- check receipts by the step that failed ------------------------------------------------

/// A summary line as `moai check affected` writes it for these step results. The base and the
/// head are all digits on purpose.
fn summary(
    pick: Pick,
    verdict: Verdict,
    steps: &[(&str, i32)],
    stopped_at: Option<&str>,
) -> String {
    let results: Vec<(String, i32)> = steps.iter().map(|(l, c)| (l.to_string(), *c)).collect();
    summary_line_full(
        &SummaryParts {
            base: "123456789012",
            head: "210987654321",
            targets: 3,
            scans: "none",
            pick,
            threads: "4",
            results: &results,
            stopped_at,
            pass: verdict == Verdict::Pass,
        },
        verdict,
        None,
    )
}

/// A bare run that failed in `step`, as its file holds it.
fn failed_in(step: &str) -> String {
    format!(
        "{}\n",
        summary(Pick::Full, Verdict::Fail, &[(step, 101)], None)
    )
}

fn unix(secs: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs as u64)
}

fn set_written(path: &Path, at: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

/// `<root>/target/<folder>/summary.txt` holding `body`, written at `at`.
fn receipt(root: &Path, folder: &str, body: &str, at: SystemTime) -> PathBuf {
    let dir = root.join("target").join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("summary.txt");
    std::fs::write(&path, body).unwrap();
    set_written(&path, at);
    path
}

fn mkfifo(path: &Path) {
    let made = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .unwrap();
    assert!(made.success(), "mkfifo");
}

fn mode(path: &Path, bits: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
}

fn table_lines(r: &Value) -> Vec<String> {
    r["table"]
        .as_array()
        .expect("table")
        .iter()
        .map(|l| l.as_str().expect("a line").to_string())
        .collect()
}

impl World {
    /// A detached linked worktree of the project under the HOME.
    fn linked(&self, name: &str, head: &str) -> PathBuf {
        let path = self.home.path().join("work").join(name);
        git(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                path.to_str().unwrap(),
                head,
            ],
        );
        path
    }
}

#[test]
fn receipts_are_counted_by_the_failed_step_over_every_worktree() {
    let w = world();
    let head = w.commit(T - 1000, "base", &[]);
    let linked = w.linked("linked", &head);
    // git still lists a worktree whose folder is gone; it contributes nothing.
    let gone = w.linked("gone", &head);
    std::fs::rename(&gone, w.home.path().join("work/moved-away")).unwrap();
    write_profile(&linked);
    w.card(1, "ready");

    let at = unix(T + 100);
    let put = |root: &Path, folder: &str, line: String| {
        receipt(root, folder, &format!("{line}\n"), at);
    };
    let main = &w.project;
    put(
        main,
        "check-affected-aaa",
        summary(
            Pick::Full,
            Verdict::Pass,
            &[("fmt", 0), ("clippy", 0), ("test", 0)],
            None,
        ),
    );
    put(
        main,
        "check-affected-bbb",
        summary(
            Pick::Card,
            Verdict::Fail,
            &[("fmt", 0), ("clippy", 101)],
            Some("clippy"),
        ),
    );
    // A kept earlier run, with two failed steps: it counts once under each.
    put(
        main,
        "check-affected-bbb.run-1",
        summary(
            Pick::Full,
            Verdict::Fail,
            &[("fmt", 1), ("clippy", 101), ("test", 0)],
            None,
        ),
    );
    put(
        main,
        "check-affected-lane",
        summary(Pick::Lane, Verdict::Fail, &[("clippy", 101)], None),
    );
    // Not a receipt folder, no summary file, and a file with the name of a folder.
    put(
        main,
        "land-batch",
        summary(Pick::Full, Verdict::Fail, &[("trailers", 1)], None),
    );
    std::fs::create_dir_all(main.join("target/check-affected-empty")).unwrap();
    std::fs::write(main.join("target/check-affected-file"), "x").unwrap();

    // The words beside the steps, all digits where they can be, are no step.
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    put(
        &linked,
        "check-affected-ccc",
        with_words(
            &summary(
                Pick::Full,
                Verdict::Fail,
                &[("clippy", 0), ("windows_clippy", 101)],
                Some("windows_clippy"),
            ),
            &words(&["base_from=000000000001", "flaky=1", "slot_wait=3"]),
        ),
    );
    put(
        &linked,
        "check-affected-ddd",
        summary(Pick::Full, Verdict::NotRun, &[("diff_check", 0)], None),
    );
    put(
        &linked,
        "check-affected-eee",
        summary(Pick::Full, Verdict::Fail, &[("test", 100)], None),
    );
    put(
        &linked,
        "check-affected-fff",
        with_words(
            &summary(Pick::Full, Verdict::Pass, &[("test", 0)], None),
            &words(&["flaky=2", "slot_wait=7"]),
        ),
    );

    let now = (T + 10_000).to_string();
    let want = json!({
        "worktrees": 3,
        "read": 7,
        "pass": 2,
        "fail": 4,
        "other": 1,
        "lane_runs": 1,
        "unreadable": 0,
        "failed_steps": {"clippy": 2, "fmt": 1, "test": 1, "windows_clippy": 1},
    });
    let before = w.home.snapshot();
    let r = result(&w.run(&["--hours", "24", "--now", &now]));
    assert_eq!(r["window"]["receipts"], want, "{r}");
    assert_eq!(r["writes"], json!(false));
    // Asked from a linked worktree, the primary checkout is one of the sources too.
    let out = w
        .home
        .command(&[
            "flow-measure",
            "--project",
            linked.to_str().unwrap(),
            "--hours",
            "24",
            "--now",
            &now,
        ])
        .output()
        .unwrap();
    assert_eq!(result(&out)["window"]["receipts"], want);
    assert_eq!(w.home.snapshot(), before, "the measure changed a file");

    // The two receipt lines come after the lines the window had.
    let lines = table_lines(&r);
    let (earlier, mine) = lines.split_at(lines.len() - 2);
    assert_eq!(
        mine,
        [
            "receipts  read 7 · PASS 2 · FAIL 4 · other 1 · lane runs 1 · unreadable 0 (summary \
             files of the worktrees that exist now)",
            "receipt failed steps  clippy 2, fmt 1, test 1, windows_clippy 1",
        ],
        "{lines:?}"
    );
    assert!(
        earlier[0].starts_with("window 24 h")
            && earlier.iter().any(|l| l.starts_with("part push"))
            && !earlier.iter().any(|l| l.starts_with("receipt")),
        "{lines:?}"
    );

    // Only the window mode reads receipts.
    let r = result(&w.run(&["C-1"]));
    assert_eq!(r["window"], Value::Null, "{r}");
    assert!(
        !table_lines(&r).iter().any(|l| l.starts_with("receipt")),
        "{r}"
    );
}

#[test]
fn receipts_are_inside_the_window_from_since_to_now_both_included() {
    let w = world();
    let now = T + 10_000;
    let since = now - 3600;
    let milli = Duration::from_millis(1);
    // Each file fails in its own step, so the answer names which ones were counted. The time is
    // read in whole seconds.
    for (step, at) in [
        ("clippy", unix(since)),
        ("fmt", unix(now)),
        ("diff_check", unix(now) + milli * 999),
        ("test", unix(since - 1)),
        ("ledger", unix(since) - milli),
        ("trailers", unix(now + 1)),
    ] {
        receipt(
            &w.project,
            &format!("check-affected-{step}"),
            &failed_in(step),
            at,
        );
    }
    // A lane run and an unreadable file outside the window are not counted either.
    let lane = summary(Pick::Lane, Verdict::Pass, &[], None);
    receipt(
        &w.project,
        "check-affected-lane",
        &format!("{lane}\n"),
        unix(since - 1),
    );
    receipt(
        &w.project,
        "check-affected-two",
        "check-affected result=PASS\nsecond\n",
        unix(now + 1),
    );

    let r = result(&w.run(&["--hours", "1", "--now", &now.to_string()]));
    assert_eq!(
        r["window"]["receipts"],
        json!({
            "worktrees": 1,
            "read": 3,
            "pass": 0,
            "fail": 3,
            "other": 0,
            "lane_runs": 0,
            "unreadable": 0,
            "failed_steps": {"clippy": 1, "diff_check": 1, "fmt": 1},
        }),
        "{r}"
    );

    // A window with no receipt in it: counts of zero and no step.
    let r = result(&w.run(&["--hours", "1", "--now", &(T - 100_000).to_string()]));
    assert_eq!(r["window"]["receipts"]["read"], json!(0), "{r}");
    assert_eq!(r["window"]["receipts"]["failed_steps"], json!({}), "{r}");
    let lines = table_lines(&r);
    assert_eq!(
        lines.last().map(String::as_str),
        Some("receipt failed steps  none"),
        "{lines:?}"
    );
}

#[test]
fn receipts_that_are_not_plain_bounded_one_line_files_are_not_read() {
    // The most bytes a summary file may have.
    const CAP: usize = 4096;
    let w = world();
    let head = w.commit(T - 1000, "base", &[]);
    let main = &w.project;
    let linked = w.linked("linked-target", &head);
    // A worktree with no `target/` contributes nothing.
    w.linked("no-target", &head);
    let old = unix(T);

    // Real folders elsewhere, each holding a receipt that fails in `test`: none may show up.
    let elsewhere = w.home.path().join("work/elsewhere");
    let outside = receipt(
        &elsewhere,
        "check-affected-outside",
        &failed_in("test"),
        old,
    );
    std::fs::create_dir_all(main.join("target/check-affected-link")).unwrap();
    // Refused as a followed link: the summary file is a link, the receipt folder is a link, and
    // the `target` of a worktree is a link.
    let link = main.join("target/check-affected-link/summary.txt");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    std::os::unix::fs::symlink(
        outside.parent().unwrap(),
        main.join("target/check-affected-linked-folder"),
    )
    .unwrap();
    std::os::unix::fs::symlink(elsewhere.join("target"), linked.join("target")).unwrap();
    std::fs::create_dir_all(main.join("target/check-affected-fifo")).unwrap();
    mkfifo(&main.join("target/check-affected-fifo/summary.txt"));
    std::fs::create_dir_all(main.join("target/check-affected-dir/summary.txt")).unwrap();

    // A link's time cannot be set with std, so every other file takes the link's own time and the
    // window is put around it: nothing here depends on what the clock says.
    let written = std::fs::symlink_metadata(&link)
        .unwrap()
        .modified()
        .unwrap();
    let anchor = written.duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;

    let pass = format!("{}\n", summary(Pick::Full, Verdict::Pass, &[], None));
    receipt(main, "check-affected-good", &pass, written);
    let line = failed_in("clippy");
    let padded = |len: usize| {
        let line = line.trim_end();
        format!("{line}{}\n", " ".repeat(len - line.len() - 1))
    };
    assert_eq!(padded(CAP).len(), CAP);
    receipt(main, "check-affected-cap", &padded(CAP), written);
    for (folder, body) in [
        ("over", padded(CAP + 1)),
        ("two", format!("{}{}", failed_in("test"), failed_in("test"))),
        ("blank-second", format!("{}\n", failed_in("test"))),
        ("empty-file", String::new()),
        ("first-word", format!("note {}", failed_in("test"))),
    ] {
        receipt(main, &format!("check-affected-{folder}"), &body, written);
    }
    let locked = receipt(main, "check-affected-locked", &failed_in("test"), written);
    let closed = receipt(main, "check-affected-closed", &failed_in("test"), written);
    let closed = closed.parent().unwrap().to_path_buf();
    mode(&locked, 0o000);
    mode(&closed, 0o000);

    let around = w.run(&["--hours", "1", "--now", &(anchor + 60).to_string()]);
    // Far from the link's time, although the file the link names was written then.
    let at_the_target = w.run(&["--hours", "1", "--now", &(T + 60).to_string()]);
    mode(&locked, 0o644);
    mode(&closed, 0o755);

    // Counted `unreadable`: the linked, FIFO and folder `summary.txt`, the oversized, two-line,
    // blank-second-line, empty, wrong-first-word and unpermitted files, and the one in a folder
    // without permission. Skipped, in no count: the linked receipt folder and the linked `target`.
    let r = result(&around);
    assert_eq!(
        r["window"]["receipts"],
        json!({
            "worktrees": 3,
            "read": 2,
            "pass": 1,
            "fail": 1,
            "other": 0,
            "lane_runs": 0,
            "unreadable": 10,
            "failed_steps": {"clippy": 1},
        }),
        "{r}"
    );
    // The folder without permission hides the time of its file, so every window counts it; the
    // link is placed by its own time, not by that of the file it names.
    let r = result(&at_the_target);
    assert_eq!(r["window"]["receipts"]["read"], json!(0), "{r}");
    assert_eq!(r["window"]["receipts"]["unreadable"], json!(1), "{r}");
}

#[test]
fn receipts_say_not_read_when_git_cannot_list_the_worktrees() {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    let w = World {
        home,
        project,
        events: Cell::new(0),
    };
    w.card(1, "ready");
    w.added(Some(1), T);
    receipt(
        &w.project,
        "check-affected-aaa",
        &failed_in("clippy"),
        unix(T),
    );

    // Exit 0 is checked by `result`.
    let r = w.window();
    let receipts = r["window"]["receipts"].as_object().expect("receipts");
    assert_eq!(
        receipts.keys().collect::<Vec<_>>(),
        ["not_read"],
        "no made-up count: {r}"
    );
    let why = receipts["not_read"].as_str().expect("a reason");
    assert!(why.contains("git"), "{why}");
    assert_eq!(r["window"]["issued"], json!(1), "{r}");
    let lines = table_lines(&r);
    assert_eq!(
        lines.last(),
        Some(&format!("receipts not read: {why}")),
        "{lines:?}"
    );
    assert_eq!(
        lines.iter().filter(|l| l.starts_with("receipt")).count(),
        1,
        "{lines:?}"
    );
}
