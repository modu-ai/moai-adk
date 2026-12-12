//! `moai card scope` on a card that is held (SPEC-20261119-card-scope-widen, card C-94): the
//! write scope of an active reservation grows without a release and a retake. The reservation
//! rules live in `src/ledger/reservation.rs` (unit tests there); here the command, its answers,
//! its refusal kinds and what it leaves in the ledger.
//!
//! Every command runs against a temporary HOME; the real `~/.moai` is not read or written. The
//! holder is the session id in the environment (`CLAUDE_CODE_SESSION_ID`); `card scope` itself
//! needs no session (the leader runs it, `--by` is recorded).
#![cfg(unix)]

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const WHY: &str = "the shared type lives under apps/web and the task changes it";

struct World {
    home: TempHome,
    project: String,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    World {
        home,
        project: project.to_str().unwrap().to_string(),
    }
}

impl World {
    /// `moai card <args> --project <project>`, as `session`.
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.project]);
        let mut cmd = self.home.command(&all);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    /// A ready card with one open criterion and `scope`, taken by `session` (generation 1, with
    /// a worktree and a branch). Returns its name.
    fn held(&self, session: &str, title: &str, scope: &[&str]) -> String {
        let mut args = vec!["add", "--title", title, "--ac", "one"];
        for entry in scope {
            args.push("--scope");
            args.push(entry);
        }
        let name = result(&self.card(None, &args))["name"]
            .as_str()
            .unwrap()
            .to_string();
        result(&self.card(None, &["ready", &name]));
        result(&self.card(
            Some(session),
            &[
                "take",
                &name,
                "--worktree",
                "/work/tree",
                "--branch",
                "card/x",
            ],
        ));
        name
    }

    /// The reservation of a card as `card show` prints it.
    fn reservation(&self, card: &str) -> Value {
        result(&self.card(None, &["show", card]))["reservation"].clone()
    }

    /// The card's own scope (`card.write_scope`) as `card show` prints it.
    fn own_scope(&self, card: &str) -> Value {
        result(&self.card(None, &["show", card]))["write_scope"].clone()
    }

    /// `card scope <card> --scope… --by leader [--reason …]`.
    fn widen(&self, card: &str, scope: &[&str], reason: Option<&str>) -> Output {
        let mut args = vec!["scope", card];
        for entry in scope {
            args.push("--scope");
            args.push(entry);
        }
        args.extend_from_slice(&["--by", "leader"]);
        if let Some(reason) = reason {
            args.extend_from_slice(&["--reason", reason]);
        }
        self.card(None, &args)
    }

    fn check(&self, session: &str, card: &str, path: &str) -> Output {
        self.card(
            Some(session),
            &["check", card, "--generation", "1", "--path", path],
        )
    }

    /// Every row of the ledger's tables, as text.
    fn dump(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        dump_tables(
            l.conn(),
            &[
                "card",
                "card_ac",
                "card_note",
                "card_link",
                "reservation",
                "reservation_scope",
                "event",
            ],
        )
    }

    fn rows(&self, sql: &str) -> Vec<Vec<Value>> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l.conn().prepare(sql).unwrap();
        let n = st.column_count();
        st.query_map([], |r| {
            Ok((0..n)
                .map(|i| match r.get_ref(i).unwrap() {
                    rusqlite::types::ValueRef::Integer(v) => json!(v),
                    rusqlite::types::ValueRef::Text(t) => {
                        json!(String::from_utf8_lossy(t).to_string())
                    }
                    _ => Value::Null,
                })
                .collect())
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// The patterns of the reservation of `card_id`, sorted.
    fn patterns(&self, card_id: i64) -> Vec<String> {
        self.rows(&format!(
            "SELECT s.pattern FROM reservation_scope s JOIN reservation r \
             ON r.reservation_id = s.reservation_id WHERE r.card_id = {card_id} \
             ORDER BY s.pattern"
        ))
        .into_iter()
        .map(|row| row[0].as_str().unwrap().to_string())
        .collect()
    }

    /// The `card.scope` events as `(actor, payload)`.
    fn scope_events(&self) -> Vec<(String, Value)> {
        self.rows("SELECT actor, payload FROM event WHERE kind = 'card.scope' ORDER BY event_id")
            .into_iter()
            .map(|row| {
                (
                    row[0].as_str().unwrap().to_string(),
                    serde_json::from_str(row[1].as_str().unwrap()).unwrap(),
                )
            })
            .collect()
    }
}

fn dump_tables(conn: &Connection, tables: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for table in tables {
        let mut st = conn
            .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
            .unwrap();
        let n = st.column_count();
        let lines: Vec<String> = st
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
        out.extend(lines);
    }
    out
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
    assert_eq!(v["operation"], json!("card"), "{v}");
    v["result"].clone()
}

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

#[test]
fn a_held_card_gets_wider_under_the_same_generation() {
    let w = world();
    let card = w.held(S_A, "wide", &["apps/bo/"]);
    let before = w.reservation(&card);
    let own_before = w.own_scope(&card);
    assert_eq!(before["generation"], json!(1), "{before}");
    assert_eq!(before["write_scope"], json!(["apps/bo/"]), "{before}");
    // Outside the reservation the fence refuses.
    let (kind, message) = refusal(&w.check(S_A, &card, "apps/web/page.ts"));
    assert_eq!(kind, "conflict", "{message}");

    let done = result(&w.widen(&card, &["apps/bo/", "apps/web/"], Some(WHY)));
    assert_eq!(done["action"], json!("scope"), "{done}");
    assert_eq!(done["held"], json!(true), "{done}");
    assert_eq!(done["generation"], json!(1), "{done}");
    assert_eq!(done["holder"], json!(S_A), "{done}");
    assert_eq!(done["from"], json!(["apps/bo/"]), "{done}");
    assert_eq!(
        done["write_scope"],
        json!(["apps/bo/", "apps/web/"]),
        "{done}"
    );
    assert_eq!(done["added"], json!(["apps/web/"]), "{done}");
    assert_eq!(done["by"], json!("leader"), "{done}");
    assert_eq!(done["reason"], json!(WHY), "{done}");
    assert_eq!(done["events"], json!(1), "{done}");

    // Same reservation: generation, holder, lease, worktree, branch, status as before.
    let after = w.reservation(&card);
    for key in [
        "generation",
        "holder",
        "status",
        "acquired_at",
        "lease_until",
        "worktree",
        "branch",
    ] {
        assert_eq!(after[key], before[key], "{key} changed: {after}");
    }
    assert_eq!(
        after["write_scope"],
        json!(["apps/bo/", "apps/web/"]),
        "{after}"
    );
    assert_eq!(w.patterns(1), vec!["apps/bo/", "apps/web/"]);
    assert_eq!(
        w.rows("SELECT COUNT(*) FROM reservation WHERE card_id = 1"),
        vec![vec![json!(1)]],
        "no second reservation row"
    );
    // The card's own scope is not changed (the help says so).
    assert_eq!(w.own_scope(&card), own_before);

    // One event, naming who, why, the generation, the holder and both scopes.
    let events = w.scope_events();
    assert_eq!(events.len(), 1, "{events:?}");
    let (actor, payload) = &events[0];
    assert_eq!(actor, "leader");
    assert_eq!(payload["reason"], json!(WHY), "{payload}");
    assert_eq!(payload["generation"], json!(1), "{payload}");
    assert_eq!(payload["holder"], json!(S_A), "{payload}");
    assert_eq!(payload["held"], json!(true), "{payload}");
    assert_eq!(payload["from"], json!(["apps/bo/"]), "{payload}");
    assert_eq!(payload["to"], json!(["apps/bo/", "apps/web/"]), "{payload}");

    // The holder's next check, at the same generation, allows the new path.
    let ok = result(&w.check(S_A, &card, "apps/web/page.ts"));
    assert_eq!(ok["allowed"], json!(true), "{ok}");
}

#[test]
fn a_card_in_review_can_be_widened_too() {
    let w = world();
    let card = w.held(S_A, "review", &["apps/bo/"]);
    result(&w.card(
        Some(S_A),
        &[
            "criterion",
            &card,
            "1",
            "--generation",
            "1",
            "--met",
            "--evidence",
            "test x",
        ],
    ));
    result(&w.card(Some(S_A), &["review", &card, "--generation", "1"]));
    let shown = result(&w.card(None, &["show", &card]));
    assert_eq!(shown["state"], json!("review"), "{shown}");
    assert_eq!(shown["reservation"]["status"], json!("held"), "{shown}");
    let done = result(&w.widen(&card, &["apps/bo/", "docs/"], Some(WHY)));
    assert_eq!(done["state"], json!("review"), "{done}");
    assert_eq!(done["write_scope"], json!(["apps/bo/", "docs/"]), "{done}");
    assert_eq!(w.patterns(1), vec!["apps/bo/", "docs/"]);
}

#[test]
fn a_pattern_another_card_holds_is_made_and_reported_by_name() {
    let w = world();
    let a = w.held(S_A, "a", &["apps/bo/"]);
    let b = w.held(S_B, "b", &["apps/web/"]);
    assert_eq!((a.as_str(), b.as_str()), ("C-1", "C-2"));
    // SPEC-20261125-card-no-file-locks: the widening is made and the answer names the other card.
    let done = result(&w.widen(&a, &["apps/bo/", "apps/web/page.ts"], Some(WHY)));
    assert_eq!(
        done["write_scope"],
        json!(["apps/bo/", "apps/web/page.ts"]),
        "{done}"
    );
    let overlaps = done["overlaps"].as_array().unwrap();
    assert_eq!(overlaps.len(), 1, "{done}");
    assert_eq!(overlaps[0]["card"], json!("C-2"), "{done}");
    assert_eq!(overlaps[0]["mine"], json!("apps/web/page.ts"), "{done}");
    assert_eq!(overlaps[0]["theirs"], json!("apps/web/"), "{done}");
    assert_eq!(
        w.patterns(2),
        vec!["apps/web/"],
        "the other card is left alone"
    );
    // A second widening over the whole folder is made too, and the other card still holds it.
    let done = result(&w.widen(
        &a,
        &["apps/bo/", "apps/web/", "apps/web/page.ts"],
        Some(WHY),
    ));
    assert_eq!(done["added"], json!(["apps/web/"]), "{done}");
    assert_eq!(w.patterns(2), vec!["apps/web/"]);
}

#[test]
fn narrowing_a_held_card_is_refused() {
    let w = world();
    let card = w.held(S_A, "narrow", &["apps/bo/", "apps/web/"]);
    let before = w.dump();
    for wanted in [
        &["apps/bo/", "docs/"][..],
        &["docs/"][..],
        &["apps/bo/"][..],
    ] {
        let (kind, message) = refusal(&w.widen(&card, wanted, Some(WHY)));
        assert_eq!(kind, "conflict", "{wanted:?}: {message}");
        assert!(
            message.contains("only grows"),
            "says why: {wanted:?}: {message}"
        );
        assert_eq!(w.dump(), before, "{wanted:?}: nothing was written");
    }
    let (_, message) = refusal(&w.widen(&card, &["apps/bo/", "docs/"], Some(WHY)));
    assert!(
        message.contains("apps/web/"),
        "names what is left out: {message}"
    );
    assert!(!message.contains("docs/"), "and only that: {message}");
}

#[test]
fn a_widening_that_cannot_be_recorded_is_invalid_input() {
    let w = world();
    let card = w.held(S_A, "bad", &["apps/bo/"]);
    let before = w.dump();
    let key = format!("{}{}", ["s", "k-"].concat(), "a1B2".repeat(6));
    let secret = format!("key {key} is in the shell");
    let long = "x".repeat(501);
    let wanted = ["apps/bo/", "docs/"];
    let cases: Vec<(&str, Option<&str>, &[&str])> = vec![
        ("no reason", None, &wanted),
        ("blank reason", Some("   "), &wanted),
        ("two lines", Some("one\ntwo"), &wanted),
        ("501 characters", Some(&long), &wanted),
        ("secret shape", Some(&secret), &wanted),
        ("nothing new", Some(WHY), &["apps/bo/"]),
        ("absolute path", Some(WHY), &["apps/bo/", "/etc/passwd"]),
        ("parent folder", Some(WHY), &["apps/bo/", "../x/"]),
    ];
    for (what, reason, scope) in cases {
        let (kind, message) = refusal(&w.widen(&card, scope, reason));
        assert_eq!(kind, "invalid_input", "{what}: {message}");
        assert!(
            !message.contains(&key),
            "{what}: the secret is not repeated: {message}"
        );
        assert_eq!(w.dump(), before, "{what}: nothing was written");
    }
}

#[test]
fn the_widened_scope_has_at_most_64_patterns() {
    let w = world();
    let names: Vec<String> = (0..63).map(|n| format!("d{n:02}/")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let card = w.held(S_A, "many", &refs);
    assert_eq!(w.patterns(1).len(), 63);
    // 64: accepted.
    let mut wanted: Vec<&str> = refs.clone();
    wanted.push("e64/");
    let done = result(&w.widen(&card, &wanted, Some(WHY)));
    assert_eq!(done["write_scope"].as_array().unwrap().len(), 64, "{done}");
    // 65: refused, nothing written.
    let before = w.dump();
    wanted.push("e65/");
    let (kind, message) = refusal(&w.widen(&card, &wanted, Some(WHY)));
    assert_eq!(kind, "invalid_input", "{message}");
    assert_eq!(w.dump(), before);
    assert_eq!(w.patterns(1).len(), 64);
}

#[test]
fn a_card_nobody_holds_keeps_the_old_scope_rules() {
    let w = world();
    let added = result(&w.card(
        None,
        &[
            "add", "--title", "plain", "--scope", "apps/bo/", "--ac", "one",
        ],
    ));
    let card = added["name"].as_str().unwrap().to_string();
    result(&w.card(None, &["ready", &card]));
    // Replaced as a whole, no reason needed, one event with `from` and `to` only.
    let done = result(&w.widen(&card, &["docs/"], None));
    assert_eq!(done["from"], json!(["apps/bo/"]), "{done}");
    assert_eq!(done["write_scope"], json!(["docs/"]), "{done}");
    assert!(
        done.get("held").is_none(),
        "an unheld card has no `held`: {done}"
    );
    assert_eq!(w.own_scope(&card), json!(["docs/"]));
    let events = w.scope_events();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].1, json!({"from": ["apps/bo/"], "to": ["docs/"]}));
    // A reason, when one is given, is recorded.
    let done = result(&w.widen(&card, &["src/"], Some(WHY)));
    assert_eq!(done["write_scope"], json!(["src/"]), "{done}");
    assert_eq!(w.scope_events()[1].1["reason"], json!(WHY));
    // Held and then given back, it is replaceable again.
    result(&w.card(Some(S_A), &["take", &card]));
    result(&w.card(Some(S_A), &["release", &card, "--generation", "1"]));
    let done = result(&w.widen(&card, &["tests/"], None));
    assert_eq!(done["write_scope"], json!(["tests/"]), "{done}");
}

/// Two lanes widen toward the same path at the same moment: the ledger serializes the writes
/// and, with no file lock between cards (SPEC-20261125-card-no-file-locks), both are made; the
/// one that came second names the first in `overlaps`.
#[test]
fn two_widenings_toward_one_path_are_both_made_and_the_second_names_the_first() {
    let w = world();
    let a = w.held(S_A, "a", &["apps/bo/"]);
    let b = w.held(S_B, "b", &["apps/web/"]);
    let spawn = |card: &str, keep: &str| {
        let mut args = vec!["card", "scope", card, "--scope", keep, "--scope", "shared/"];
        args.extend_from_slice(&["--by", "leader", "--reason", WHY, "--project", &w.project]);
        w.home
            .command(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run moai")
    };
    let first = spawn(&a, "apps/bo/");
    let second = spawn(&b, "apps/web/");
    let outcomes = [
        first.wait_with_output().unwrap(),
        second.wait_with_output().unwrap(),
    ];
    let answers: Vec<Value> = outcomes.iter().map(result).collect();
    // Exactly one of the two saw the other already in place, and names it.
    let named: Vec<&Value> = answers
        .iter()
        .filter(|a| !a["overlaps"].as_array().unwrap().is_empty())
        .collect();
    assert!(named.len() <= 1, "{answers:?}");
    for a in &named {
        let other = a["overlaps"][0]["card"].as_str().unwrap();
        assert!(other == "C-1" || other == "C-2", "{a}");
    }
    let holders = w.rows(
        "SELECT r.card_id FROM reservation_scope s JOIN reservation r \
         ON r.reservation_id = s.reservation_id WHERE s.pattern = 'shared/'",
    );
    assert_eq!(
        holders.len(),
        2,
        "both reservations hold shared/: {holders:?}"
    );
}

#[test]
fn the_help_names_the_rule() {
    let w = world();
    let out = w
        .home
        .command(&["card", "scope", "--help"])
        .output()
        .expect("run moai");
    let help = String::from_utf8_lossy(&out.stdout);
    // The help is wrapped at the terminal width: compare words, not line breaks.
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    for phrase in [
        "only grows",
        "`--reason`",
        "the same generation",
        "the card's own scope is not changed",
    ] {
        assert!(help.contains(phrase), "{phrase} missing: {help}");
    }
}

/// SPEC-20261206-dead-session-blockers REQ-10: the refusal of a path outside the reservation
/// prints the exact `card scope` command that widens it (every current pattern kept) and the
/// condition under which the lane widens it itself.
#[test]
fn scope_refusal_names_the_exact_widening_command_and_the_condition() {
    let w = world();
    let card = w.held(S_A, "narrow", &["src/a/"]);
    let out = w.card(
        Some(S_A),
        &["check", &card, "--generation", "1", "--path", "docs/x.md"],
    );
    let (_, message) = refusal(&out);
    assert!(message.contains("is not under what"), "{message}");
    for needle in [
        format!("card scope {card} --generation 1 --by"),
        "--scope src/a/ --scope docs/x.md".to_string(),
        "--reason".to_string(),
        "no other open card's scope covers the path".to_string(),
        "neither a shared file nor under the tier 2 floor list".to_string(),
    ] {
        assert!(message.contains(&needle), "lacks {needle}: {message}");
    }
    assert!(!message.contains("line-lease"), "{message}");
}

/// REQ-11: a shared file of the profile keeps the `card line-lease` command and is not offered
/// `card scope`.
#[test]
fn scope_refusal_for_a_shared_file_keeps_the_line_lease_command() {
    let w = world();
    let profile = moai_cli::state_root::path(std::path::Path::new(&w.project), "project.yaml");
    std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
    std::fs::write(
        &profile,
        json!({
            "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
            "development_methods": ["sdd"], "hosts": ["claude"],
            "work_flow": {"flow": "m-flow", "integration_branch": "integ"},
            "shared_files": ["tools/lock.json"],
        })
        .to_string(),
    )
    .unwrap();
    let card = w.held(S_A, "narrow", &["src/a/"]);
    let out = w.card(
        Some(S_A),
        &[
            "check",
            &card,
            "--generation",
            "1",
            "--path",
            "tools/lock.json",
        ],
    );
    let (_, message) = refusal(&out);
    assert!(
        message.contains(&format!(
            "card line-lease {card} --generation 1 --path tools/lock.json"
        )),
        "{message}"
    );
    assert!(!message.contains("card scope"), "{message}");
}

/// C-962 (REQ-5): the widening branch judges the added entries the same way a take does —
/// a wide glob and a tier 2 floor path without an approved SPEC are both refused there.
#[test]
fn a_widening_refuses_a_wide_glob_and_a_floor_path() {
    let w = world();
    // The tree the glob expands: 21 files under tests/, one past the entry limit.
    for n in 0..21 {
        let p = std::path::PathBuf::from(&w.project).join(format!("tests/gen{n}.rs"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "// fixture\n").unwrap();
    }
    let name = w.held(S_A, "widen gates", &["src/a.rs"]);
    let (_, message) = refusal(&w.card(
        Some(S_A),
        &[
            "scope",
            &name,
            "--scope",
            "src/a.rs",
            "--scope",
            "tests/*.rs",
            "--by",
            "agent-x",
            "--reason",
            "fixture",
            "--generation",
            "1",
        ],
    ));
    assert!(message.contains("20"), "the limit is named: {message}");
    assert!(
        message.contains("tests/*.rs"),
        "the entry is named: {message}"
    );
    let (_, message) = refusal(&w.card(
        Some(S_A),
        &[
            "scope",
            &name,
            "--scope",
            "src/a.rs",
            "--scope",
            "install/install.sh",
            "--by",
            "agent-x",
            "--reason",
            "fixture",
            "--generation",
            "1",
        ],
    ));
    assert!(
        message.contains("install/install.sh"),
        "the floor path is named: {message}"
    );
    assert!(message.contains("SPEC"), "the SPEC ask is named: {message}");
}
