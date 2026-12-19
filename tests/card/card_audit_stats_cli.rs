//! Card C-935: `card verdict` records the defects a review found and whether the findings were
//! written first, `card exposed` records the CI or release run that found defects in a passed
//! card, and `card audit-stats` counts them per period. Every test runs on a temporary home and
//! a temporary repository; nothing here touches the real ledger.

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const DAY: i64 = 86_400;
/// 2026-12-07 00:00:00 UTC, a Monday.
const MONDAY: i64 = 1_796_601_600;

/// The profile of an m-flow project whose integration branch is `main`, as `card_verdict_cli`.
const PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"main\"}}";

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

struct World {
    home: TempHome,
    p: String,
    /// The first commit and the second (the card's change).
    base: String,
    head: String,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        fs::write(
            project
                .join(moai_cli::PROJECT_STATE_DIR)
                .join("project.yaml"),
            PROFILE,
        )
        .unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "a.txt"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let base = git(&project, &["rev-parse", "HEAD"]);
        fs::write(project.join("b.txt"), "b\n").unwrap();
        git(&project, &["add", "b.txt"]);
        git(&project, &["commit", "-q", "-m", "the card's change"]);
        let head = git(&project, &["rev-parse", "HEAD"]);
        World {
            p: project.to_str().unwrap().to_string(),
            home,
            base,
            head,
        }
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card_cmd(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all)
    }

    /// A ready card with one open criterion; returns its name.
    fn card(&self) -> String {
        let added = result(&self.card_cmd(
            None,
            &[
                "add",
                "--title",
                "fixture card",
                "--kind",
                "task",
                "--scope",
                "apps/a/",
                "--ac",
                "one",
            ],
        ));
        added["name"].as_str().unwrap().to_string()
    }

    /// `card verdict <card> --head <head> --base <base> --verdict <word> --tier 1 --evidence …`
    /// as the auditor session, with `extra` after them. A PASS also names a passing check
    /// receipt of the head (`--receipt-head`, `--receipt-step test=0`): a tier 1 or 2 PASS
    /// without one is refused by the receipt gate.
    fn verdict(&self, card: &str, word: &str, extra: &[&str]) -> Output {
        let mut all = vec![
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
            "read the diff and ran the changed targets",
        ];
        if word == "pass" {
            all.extend_from_slice(&["--receipt-head", &self.head, "--receipt-step", "test=0"]);
        }
        all.extend_from_slice(extra);
        self.card_cmd(Some(S_AUD), &all)
    }

    fn raw(&self) -> Connection {
        Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap()
    }

    /// The events of `kind` of the card: id, actor and payload.
    fn events(&self, card: &str, kind: &str) -> Vec<(i64, String, Value)> {
        let n: i64 = card.trim_start_matches("C-").parse().unwrap();
        let conn = self.raw();
        let mut st = conn
            .prepare(
                "SELECT event_id, actor, payload FROM event WHERE card_id = ?1 AND kind = ?2 \
                 ORDER BY event_id",
            )
            .unwrap();
        st.query_map(params![n, kind], |r| {
            let payload: String = r.get(2)?;
            Ok((
                r.get(0)?,
                r.get(1)?,
                serde_json::from_str(&payload).unwrap(),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// Every row of the ledger's tables, to compare before and after a call.
    fn dump(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut out = Vec::new();
        for table in ["card", "card_ac", "card_note", "reservation", "event"] {
            let mut st = l
                .conn()
                .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
                .unwrap();
            let n = st.column_count();
            let rows: Vec<String> = st
                .query_map([], |r| {
                    let mut line = format!("{table}:");
                    for i in 0..n {
                        line.push_str(&format!("{:?}|", r.get_ref(i)?));
                    }
                    Ok(line)
                })
                .unwrap()
                .map(Result::unwrap)
                .collect();
            out.extend(rows);
        }
        out
    }

    /// Writes one event of the card at a fixed time, which no command can do.
    fn insert_event(&self, at: i64, actor: &str, card: &str, kind: &str, payload: &Value) {
        let n: i64 = card.trim_start_matches("C-").parse().unwrap();
        self.raw()
            .execute(
                "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                 VALUES ('test:' || lower(hex(randomblob(8))), ?1, ?2, ?3, ?4, ?5)",
                params![at, actor, n, kind, payload.to_string()],
            )
            .unwrap();
    }

    /// One `card.verdict` event as `card verdict` writes it, with a measure when given:
    /// blocking, non-blocking and findings first.
    fn insert_verdict(
        &self,
        at: i64,
        card: &str,
        head: &str,
        reviewer: &str,
        pass: bool,
        measure: Option<(u32, u32, bool)>,
    ) {
        let mut payload = json!({
            "head": head, "base": self.base,
            "verdict": if pass { "pass" } else { "fail" },
            "tier": 1, "evidence": "fixture", "receipt": null, "reviewer": reviewer,
        });
        if let Some((blocking, non_blocking, first)) = measure {
            payload["defects"] = json!({"blocking": blocking, "non_blocking": non_blocking});
            payload["findings_first"] = json!(first);
        }
        self.insert_event(at, reviewer, card, "card.verdict", &payload);
    }

    fn refused(&self, out: &Output, needle: &str, before: &[String]) {
        assert_eq!(
            out.status.code(),
            Some(1),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let v = envelope(out);
        assert_eq!(v["ok"], json!(false), "{v}");
        let message = v["error"]["message"].as_str().unwrap();
        assert!(
            message.contains(needle),
            "the reason lacks {needle:?}: {message}"
        );
        assert_eq!(&self.dump(), before, "the refused call wrote to the ledger");
    }

    /// `card audit-stats` with `extra` options.
    fn stats(&self, extra: &[&str]) -> Value {
        let mut all = vec!["audit-stats"];
        all.extend_from_slice(extra);
        result(&self.card_cmd(None, &all))
    }
}

/// The row of the period that starts on `label`.
fn period<'a>(stats: &'a Value, label: &str) -> &'a Value {
    stats["periods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["start"] == json!(label))
        .unwrap_or_else(|| panic!("no period {label} in {stats}"))
}

/// C-935 AC-1: the verdict event holds the defects found and whether the findings came first; a
/// repeat of the same call writes nothing and another count is another event. A zero is a count.
/// Dropping the `defects` or `findings_first` keys of `NewVerdict::payload` fails the payload
/// assertions.
#[test]
fn ac1_verdict_records_defects_and_findings_first() {
    let w = World::new();
    let card = w.card();
    let args = [
        "--defects-blocking",
        "2",
        "--defects-nonblocking",
        "3",
        "--findings-first",
        "true",
    ];
    let first = result(&w.verdict(&card, "pass", &args));
    assert_eq!(first["written"], json!(true), "{first}");
    assert_eq!(
        first["defects"],
        json!({"blocking": 2, "non_blocking": 3}),
        "{first}"
    );
    assert_eq!(first["findings_first"], json!(true), "{first}");
    let events = w.events(&card, "card.verdict");
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].2["defects"],
        json!({"blocking": 2, "non_blocking": 3})
    );
    assert_eq!(events[0].2["findings_first"], json!(true));

    // The same call again writes nothing and answers the event it wrote.
    let before = w.dump();
    let again = result(&w.verdict(&card, "pass", &args));
    assert_eq!(again["written"], json!(false), "{again}");
    assert_eq!(again["event"], first["event"], "{again}");
    assert_eq!(w.dump(), before, "a repeat wrote");

    // Other counts are another event of the same reviewer; zero blocking is recorded as 0.
    let other = result(&w.verdict(
        &card,
        "pass",
        &[
            "--defects-blocking",
            "0",
            "--defects-nonblocking",
            "1",
            "--findings-first",
            "false",
        ],
    ));
    assert_eq!(other["written"], json!(true), "{other}");
    let events = w.events(&card, "card.verdict");
    assert_eq!(events.len(), 2);
    assert_eq!(
        events[1].2["defects"],
        json!({"blocking": 0, "non_blocking": 1})
    );
    assert_eq!(events[1].2["findings_first"], json!(false));
}

/// C-935 AC-1: a call without the new options writes the payload it always wrote, with none of
/// the new keys, and a repeat of it writes nothing. A payload that always carried the keys
/// would fail the key list.
#[test]
fn ac1_verdict_without_new_flags_is_unchanged_and_repeat_writes_nothing() {
    let w = World::new();
    let card = w.card();
    let first = result(&w.verdict(&card, "pass", &[]));
    assert_eq!(first["written"], json!(true), "{first}");
    assert!(first.get("defects").is_none() && first.get("findings_first").is_none());
    let events = w.events(&card, "card.verdict");
    assert_eq!(events.len(), 1);
    let mut keys: Vec<&String> = events[0].2.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        ["base", "evidence", "head", "host", "receipt", "reviewer", "tier", "verdict"],
        "{}",
        events[0].2
    );
    let before = w.dump();
    let again = result(&w.verdict(&card, "pass", &[]));
    assert_eq!(again["written"], json!(false), "{again}");
    assert_eq!(w.dump(), before, "a repeat wrote");
}

/// C-935 AC-1: the two defect counts come together; one alone is refused and nothing is written.
/// Accepting a lone count as the other being 0 would fail both refusals.
#[test]
fn ac1_defect_counts_must_come_together() {
    let w = World::new();
    let card = w.card();
    let before = w.dump();
    for lone in [["--defects-blocking", "1"], ["--defects-nonblocking", "1"]] {
        let out = w.verdict(&card, "pass", &lone);
        w.refused(&out, "come together", &before);
    }
    // A negative count is no count: the option's own parser refuses it.
    let out = w.verdict(
        &card,
        "pass",
        &["--defects-blocking", "-1", "--defects-nonblocking", "0"],
    );
    assert_ne!(out.status.code(), Some(0));
    assert_eq!(w.dump(), before);
}

/// C-935 AC-2: the periods of `audit-stats` count the verdicts, the defects, the findings first,
/// the criteria left open and the exposed runs of their own days only, with a total. Removing the
/// window test of `slot` fails the empty first week (the verdict outside the window would land in
/// it).
#[test]
fn ac2_audit_stats_counts_per_period() {
    let w = World::new();
    let (c1, c2, c3) = (w.card(), w.card(), w.card());
    let h = &w.head;
    let other = "1111111111111111111111111111111111111111";
    // Week of 2026-12-07: a PASS with defects found first, a FAIL with one blocking defect.
    w.insert_verdict(MONDAY + 3600, &c1, h, "rev-a", true, Some((0, 2, true)));
    w.insert_verdict(
        MONDAY + DAY,
        &c1,
        other,
        "rev-b",
        false,
        Some((1, 0, false)),
    );
    // Week of 2026-12-14: a PASS, then the same review again with other counts (counts once).
    w.insert_verdict(MONDAY + 8 * DAY, &c2, h, "rev-a", true, None);
    w.insert_verdict(MONDAY + 9 * DAY, &c2, h, "rev-a", true, Some((3, 1, true)));
    // Before the window.
    w.insert_verdict(MONDAY - 6 * DAY, &c3, h, "rev-a", true, Some((9, 9, true)));
    // The landings: C-1 with two criteria held open, C-2 with none.
    w.insert_event(
        MONDAY + 2 * DAY,
        "leader",
        &c1,
        "card.landed",
        &json!({"head": h, "held": [2, 3]}),
    );
    w.insert_event(
        MONDAY + 8 * DAY,
        "leader",
        &c2,
        "card.landed",
        &json!({"head": h}),
    );
    // The runs: a CI run of C-1 (twice, counted once by the first), a release run of C-1.
    let run = |kind: &str, id: &str, defects: u32| json!({"kind": kind, "run": id, "head": h, "defects": defects});
    w.insert_event(
        MONDAY + 3 * DAY,
        "u",
        &c1,
        "card.exposed",
        &run("ci", "r1", 2),
    );
    w.insert_event(
        MONDAY + 4 * DAY,
        "u",
        &c1,
        "card.exposed",
        &run("ci", "r1", 5),
    );
    w.insert_event(
        MONDAY + 9 * DAY,
        "u",
        &c1,
        "card.exposed",
        &run("release", "v1", 1),
    );

    // 2026-12-17 01:00 UTC, a Thursday, 14 days back: the weeks of 11-30, 12-07 and 12-14.
    let now = (MONDAY + 10 * DAY + 3600).to_string();
    let s = w.stats(&["--days", "14", "--bucket", "week", "--now", &now]);
    assert_eq!(s["ledger"], json!("present"), "{s}");
    assert_eq!(s["writes"], json!(false), "{s}");
    let starts: Vec<&Value> = s["periods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["start"])
        .collect();
    assert_eq!(
        starts,
        [
            &json!("2026-11-30"),
            &json!("2026-12-07"),
            &json!("2026-12-14")
        ]
    );

    let first = period(&s, "2026-11-30");
    assert_eq!(
        first["verdicts"],
        json!({"pass": 0, "fail": 0, "total": 0}),
        "{first}"
    );
    assert_eq!(first["exposed"]["ci"], json!({"runs": 0, "defects": 0}));

    let mid = period(&s, "2026-12-07");
    assert_eq!(
        mid["verdicts"],
        json!({"pass": 1, "fail": 1, "total": 2}),
        "{mid}"
    );
    assert_eq!(
        mid["defects"],
        json!({"blocking": 1, "non_blocking": 2, "recorded": 2, "unrecorded": 0}),
        "{mid}"
    );
    assert_eq!(
        mid["findings_first"],
        json!({"yes": 1, "no": 1, "unrecorded": 0})
    );
    assert_eq!(
        mid["landed_open_criteria"],
        json!({"held_at_landing": 2, "landings": 1, "open_now": 1, "open_now_cards": 1}),
        "{mid}"
    );
    assert_eq!(
        mid["exposed"]["ci"],
        json!({"runs": 1, "defects": 2}),
        "{mid}"
    );
    assert_eq!(mid["exposed"]["release"], json!({"runs": 0, "defects": 0}));

    let last = period(&s, "2026-12-14");
    assert_eq!(
        last["verdicts"],
        json!({"pass": 1, "fail": 0, "total": 1}),
        "{last}"
    );
    assert_eq!(
        last["defects"],
        json!({"blocking": 3, "non_blocking": 1, "recorded": 1, "unrecorded": 0}),
        "{last}"
    );
    assert_eq!(
        last["findings_first"],
        json!({"yes": 1, "no": 0, "unrecorded": 0})
    );
    assert_eq!(
        last["landed_open_criteria"],
        json!({"held_at_landing": 0, "landings": 1, "open_now": 1, "open_now_cards": 1}),
        "{last}"
    );
    assert_eq!(
        last["exposed"]["release"],
        json!({"runs": 1, "defects": 1}),
        "{last}"
    );

    let total = &s["total"];
    assert_eq!(
        total["verdicts"],
        json!({"pass": 2, "fail": 1, "total": 3}),
        "{total}"
    );
    assert_eq!(total["defects"]["blocking"], json!(4));
    assert_eq!(total["defects"]["non_blocking"], json!(3));
    assert_eq!(total["landed_open_criteria"]["held_at_landing"], json!(2));
    assert_eq!(total["exposed"]["ci"], json!({"runs": 1, "defects": 2}));
    assert_eq!(
        total["exposed"]["release"],
        json!({"runs": 1, "defects": 1})
    );

    // Day periods: 12-14 01:00 to 12-17 01:00 holds four of them; the replaced PASS of 12-15 is
    // not counted and the newest one of 12-16 is.
    let days = w.stats(&["--days", "3", "--bucket", "day", "--now", &now]);
    assert_eq!(days["periods"].as_array().unwrap().len(), 4, "{days}");
    assert_eq!(period(&days, "2026-12-15")["verdicts"]["total"], json!(0));
    assert_eq!(period(&days, "2026-12-16")["verdicts"]["pass"], json!(1));
}

/// C-935 AC-2: the same review repeated with other counts counts once, by the newest event. With
/// no dedupe the pass count would be 2 and the defects 1 + 2.
#[test]
fn ac2_a_verdict_repeated_with_other_counts_counts_once_by_newest() {
    let w = World::new();
    let card = w.card();
    result(&w.verdict(
        &card,
        "pass",
        &["--defects-blocking", "1", "--defects-nonblocking", "0"],
    ));
    result(&w.verdict(
        &card,
        "pass",
        &["--defects-blocking", "0", "--defects-nonblocking", "2"],
    ));
    assert_eq!(w.events(&card, "card.verdict").len(), 2);
    let s = w.stats(&[]);
    assert_eq!(
        s["total"]["verdicts"],
        json!({"pass": 1, "fail": 0, "total": 1}),
        "{s}"
    );
    assert_eq!(
        s["total"]["defects"],
        json!({"blocking": 0, "non_blocking": 2, "recorded": 1, "unrecorded": 0}),
        "{s}"
    );
}

/// C-935 AC-2: `card exposed` needs a passed card, defaults the head to the newest passed head,
/// counts a run once, and `audit-stats` shows it. Removing the earlier-event check of
/// `record_exposure` makes the repeat write and fails the unchanged dump.
#[test]
fn ac2_exposed_ci_and_release_runs_are_counted_and_repeat_is_idempotent() {
    let w = World::new();
    let card = w.card();
    let exposed = |extra: &[&str]| {
        let mut all = vec!["exposed", card.as_str()];
        all.extend_from_slice(extra);
        w.card_cmd(None, &all)
    };

    // No PASS yet: refused, nothing written.
    let before = w.dump();
    let out = exposed(&["--kind", "ci", "--run", "4242"]);
    w.refused(&out, "no PASS verdict", &before);

    result(&w.verdict(&card, "pass", &[]));
    let first = result(&exposed(&[
        "--kind",
        "ci",
        "--run",
        "4242",
        "--defects",
        "2",
    ]));
    assert_eq!(first["written"], json!(true), "{first}");
    assert_eq!(first["head"], json!(w.head), "{first}");
    assert_eq!(first["defects"], json!(2));
    let events = w.events(&card, "card.exposed");
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].2,
        json!({"kind": "ci", "run": "4242", "head": w.head, "defects": 2})
    );

    // The same card, kind and run again writes nothing, whatever the count says.
    let before = w.dump();
    let again = result(&exposed(&[
        "--kind",
        "ci",
        "--run",
        "4242",
        "--defects",
        "9",
    ]));
    assert_eq!(again["written"], json!(false), "{again}");
    assert_eq!(again["event"], first["event"], "{again}");
    assert_eq!(w.dump(), before, "a repeat wrote");

    // A release run of its own, with the default count of 1.
    let release = result(&exposed(&["--kind", "release", "--run", "v4.2650.0"]));
    assert_eq!(release["written"], json!(true), "{release}");
    assert_eq!(release["defects"], json!(1));

    // The refusals write nothing.
    let before = w.dump();
    let out = exposed(&["--kind", "ci", "--run", "5", "--head", "abc"]);
    w.refused(&out, "40 lowercase hex", &before);
    let out = exposed(&["--kind", "ci", "--run", "   "]);
    w.refused(&out, "--run", &before);
    let out = exposed(&["--kind", "nightly", "--run", "5"]);
    assert_ne!(out.status.code(), Some(0));
    assert_eq!(w.dump(), before);

    let s = w.stats(&[]);
    assert_eq!(
        s["total"]["exposed"]["ci"],
        json!({"runs": 1, "defects": 2}),
        "{s}"
    );
    assert_eq!(
        s["total"]["exposed"]["release"],
        json!({"runs": 1, "defects": 1}),
        "{s}"
    );
}

/// C-935 AC-2: a project with no ledger prints zeros and creates nothing.
#[test]
fn ac2_audit_stats_on_absent_ledger_prints_zeros_and_creates_nothing() {
    let home = TempHome::new();
    let project = home.project("demo");
    let p = project.to_str().unwrap();
    let before = home.snapshot();
    let mut cmd: Command = home.command(&["card", "audit-stats", "--project", p]);
    cmd.stdin(Stdio::null());
    let s = result(&cmd.output().unwrap());
    assert_eq!(s["ledger"], json!("absent"), "{s}");
    assert_eq!(s["writes"], json!(false));
    assert_eq!(s["periods"], json!([]));
    assert_eq!(
        s["total"]["verdicts"],
        json!({"pass": 0, "fail": 0, "total": 0})
    );
    assert_eq!(
        s["total"]["exposed"],
        json!({"ci": {"runs": 0, "defects": 0}, "release": {"runs": 0, "defects": 0}})
    );
    assert_eq!(home.snapshot(), before, "a read created something");
}

/// C-935 AC-3: the help of the new and the changed commands names their options, and the hidden
/// `--now` is not among them.
#[test]
fn ac3_help_of_new_and_changed_commands_names_the_flags() {
    let home = TempHome::new();
    let help = |action: &str| -> String {
        let out = home.command(&["card", action, "--help"]).output().unwrap();
        assert!(out.status.success(), "card {action} --help");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let first_line = |text: &str| -> String {
        text.lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .to_string()
    };
    let stats = help("audit-stats");
    assert!(
        first_line(&stats).starts_with("Reads the ledger only."),
        "{stats}"
    );
    for name in ["--days", "--bucket"] {
        assert!(
            stats.contains(name),
            "audit-stats help lacks {name}: {stats}"
        );
    }
    assert!(
        !stats.contains("--now"),
        "the hidden --now is shown: {stats}"
    );

    let exposed = help("exposed");
    assert!(
        first_line(&exposed).starts_with("Writes the ledger."),
        "{exposed}"
    );
    for name in ["--kind", "--run", "--defects", "--head"] {
        assert!(
            exposed.contains(name),
            "exposed help lacks {name}: {exposed}"
        );
    }

    let verdict = help("verdict");
    for name in [
        "--defects-blocking",
        "--defects-nonblocking",
        "--findings-first",
    ] {
        assert!(
            verdict.contains(name),
            "verdict help lacks {name}: {verdict}"
        );
    }
}
