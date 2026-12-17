//! A landing keeps open the criteria a verdict holds open (SPEC-20261126-land-open-criteria):
//! `card verdict --open <n>` records the hold, and `card land` (also inside `card land-batch`)
//! lands such a head as a slice. Every test runs on a temporary home and a temporary repository
//! whose integration branch is `integ`; nothing here touches the real ledger.
#![cfg(unix)]

use crate::common;
use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
/// The lane's author and card holder, two independent reviewers, the lander (the leader).
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_AUD2: &str = "eeeeeeee-0000-4000-8000-00000000000e";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const WORKTREE_KEY: &str = "0123456789ab";
/// The SPEC every fixture card names; the batch's join commits are named for it.
const SPEC: &str = "SPEC-20261124-fixture";
const PROFILE: &str = r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture",
    "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"],
    "work_flow": {"flow": "m-flow", "integration_branch": "integ"}}"#;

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

fn git_executable() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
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

/// Asserts exit 0 and a success envelope, and unwraps the result.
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

/// Asserts exit 1 and a refusal; returns its message.
fn refusal(out: &Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(1),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"].as_str().unwrap().to_string()
}

/// A template's text with every `<...>` placeholder filled with the word `filled`.
fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str("filled");
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

fn number(card: &str) -> i64 {
    card.trim_start_matches("C-").parse().unwrap()
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    scripts: tempfile::TempDir,
    c0: String,
}

impl World {
    /// A repository whose first commit holds the fixture SPEC, `integ` at that commit and the
    /// leader session registered.
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        git(&project, &["config", "user.name", "fixture"]);
        git(
            &project,
            &["config", "user.email", "fixture@example.invalid"],
        );
        fs::write(project.join("a.txt"), "a\n").unwrap();
        // A root `Cargo.toml` makes the fixture a Rust repository, as the batch fixture does.
        fs::write(project.join("Cargo.toml"), "[workspace]\n").unwrap();
        let made = home
            .command(&[
                "spec",
                "new",
                "fixture",
                "--title",
                "t",
                "--minimal",
                "--date",
                "2026-11-24",
                "--project",
                project.to_str().unwrap(),
            ])
            .stdin(Stdio::null())
            .output()
            .expect("run moai spec new");
        // The command answers where it wrote the SPEC, so the test spells no state folder.
        let spec_rel = result(&made)["path"].as_str().unwrap().to_string();
        let spec_file = project.join(&spec_rel);
        // The landing reads the linked SPEC's `## Result` lines too (SPEC-20261216-landing-
        // ledger-rules REQ-6): the fixture carries the one line its criterion needs.
        let spec_text = filled(&fs::read_to_string(&spec_file).unwrap()).replace(
            "## Scope",
            "## Result\n\n- AC-1 (REQ-1, REQ-2): met · evidence: the fixture test\n\n## Scope",
        );
        fs::write(&spec_file, spec_text).unwrap();
        git(&project, &["add", "a.txt", "Cargo.toml", &spec_rel]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            scripts: tempfile::tempdir().unwrap(),
            c0,
        };
        result_ok(&w.run(
            Some(S_LEAD),
            &[
                "session-register",
                &w.p,
                "--name",
                "leader",
                "--mode",
                "leader",
            ],
            None,
        ));
        w
    }

    fn run(&self, session: Option<&str>, args: &[&str], check: Option<&Path>) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env("MOAI_GIT_BIN", git_executable());
        if let Some(program) = check {
            cmd.env("MOAI_TEST_LAND_BATCH_CHECK", program);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card_with(&self, session: Option<&str>, args: &[&str], check: Option<&Path>) -> Output {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, PROFILE).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all, check)
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_with(session, args, None)
    }

    /// A task card with `criteria` open criteria, taken by `S_A`, still `active`; its name.
    fn active_card(&self, scope: &str, criteria: usize) -> String {
        let mut args = vec![
            "add",
            "--title",
            "fixture card",
            "--kind",
            "task",
            "--scope",
            scope,
        ];
        let words = ["one", "two", "three"];
        for word in &words[..criteria] {
            args.extend(["--ac", word]);
        }
        let name = result(&self.card(None, &args))["name"]
            .as_str()
            .unwrap()
            .to_string();
        self.link_spec(&name);
        result(&self.card(None, &["ready", &name]));
        // A temporary path that is no worktree: left out, the ledger would record the folder the
        // test runs in.
        let tree = self.scripts.path().join(&name);
        let tree = tree.to_str().unwrap();
        result(&self.card(Some(S_A), &["take", &name, "--worktree", tree]));
        name
    }

    fn to_review(&self, card: &str) {
        result(&self.card(Some(S_A), &["review", card, "--generation", "1"]));
    }

    /// A card in `review` with `criteria` open criteria.
    fn review_card(&self, scope: &str, criteria: usize) -> String {
        let card = self.active_card(scope, criteria);
        self.to_review(&card);
        card
    }

    fn met(&self, card: &str, seq: i64, evidence: &str) {
        let seq = seq.to_string();
        result(&self.card(
            Some(S_A),
            &[
                "criterion",
                card,
                &seq,
                "--generation",
                "1",
                "--met",
                "--evidence",
                evidence,
            ],
        ));
    }

    /// The SPEC link of `card`, written as `card spec` writes it.
    fn link_spec(&self, card: &str) {
        self.insert_event(
            card,
            S_LEAD,
            "card.spec",
            &json!({"from": null, "to": SPEC}),
        );
    }

    fn insert_event(&self, card: &str, actor: &str, kind: &str, payload: &Value) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, ?4, ?5)",
            rusqlite::params![
                format!("test-event-{rows}"),
                actor,
                number(card),
                kind,
                payload.to_string()
            ],
        )
        .unwrap();
    }

    /// A lane head on the base commit that adds `path`; no ref moves.
    fn lane(&self, path: &str) -> String {
        self.commit_on(&self.c0, path)
    }

    /// A commit on `parent` that adds `path`, so it contains `parent`; no ref moves.
    fn commit_on(&self, parent: &str, path: &str) -> String {
        let blob_file = self.project.join("lane-blob.tmp");
        fs::write(&blob_file, "lane\n").unwrap();
        let blob = git(&self.project, &["hash-object", "-w", "lane-blob.tmp"]);
        fs::remove_file(&blob_file).unwrap();
        let index = self.project.join(".git/lane-index");
        let with_index = |args: &[&str]| -> String {
            let out = common::git::command()
                .arg("-C")
                .arg(&self.project)
                .args(args)
                .env("GIT_INDEX_FILE", &index)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        with_index(&["read-tree", parent]);
        with_index(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{blob},{path}"),
        ]);
        let tree = with_index(&["write-tree"]);
        fs::remove_file(&index).unwrap();
        let message = format!(
            "the lane change\n\nMoai-Spec: {SPEC}\nMoai-Session: {S_A}:{WORKTREE_KEY}\nMoai-Verified: none"
        );
        git(
            &self.project,
            &["commit-tree", &tree, "-p", parent, "-m", &message],
        )
    }

    /// A lane head and the clean merge of it onto a moved integration tip, which `integ` points
    /// at: landing the merge is a fast move whose second parent is the audited head.
    fn merge_on_a_moved_tip(&self) -> (String, String) {
        let audited = self.lane("notes/a.md");
        let tip = self.lane("notes/t.md");
        git(&self.project, &["update-ref", "refs/heads/integ", &tip]);
        let tree = git(
            &self.project,
            &["merge-tree", "--write-tree", &tip, &audited],
        );
        let merge = git(
            &self.project,
            &[
                "commit-tree",
                &tree,
                "-p",
                &tip,
                "-p",
                &audited,
                "-m",
                "merge",
            ],
        );
        (audited, merge)
    }

    /// `card verdict` of `head` by `reviewer` with the `--open` numbers.
    fn verdict(&self, card: &str, head: &str, reviewer: &str, word: &str, open: &[i64]) -> Output {
        let numbers: Vec<String> = open.iter().map(i64::to_string).collect();
        let mut args = vec![
            "verdict",
            card,
            "--head",
            head,
            "--base",
            &self.c0,
            "--verdict",
            word,
            "--tier",
            "0",
            "--evidence",
            "the fixture's evidence",
        ];
        for n in &numbers {
            args.extend(["--open", n]);
        }
        self.card(Some(reviewer), &args)
    }

    fn pass(&self, card: &str, head: &str, reviewer: &str, open: &[i64]) -> i64 {
        result(&self.verdict(card, head, reviewer, "pass", open))["event"]
            .as_i64()
            .unwrap()
    }

    fn land(&self, card: &str, head: &str, extra: &[&str]) -> Output {
        let mut args = vec!["land", card, "--head", head, "--by", "leader"];
        args.extend_from_slice(extra);
        self.card(Some(S_LEAD), &args)
    }

    fn integ(&self) -> String {
        git(&self.project, &["rev-parse", "refs/heads/integ"])
    }

    /// Moves the integration branch to `head`: the head has landed.
    fn point_integ(&self, head: &str) {
        git(&self.project, &["update-ref", "refs/heads/integ", head]);
    }

    /// `card finish` on the landed `head`, by the leader.
    fn finish(&self, card: &str, head: &str, extra: &[&str]) -> Output {
        let mut args = vec!["finish", card, "--head", head, "--by", "leader"];
        args.extend_from_slice(extra);
        self.card(Some(S_LEAD), &args)
    }

    /// Every row of every ledger table, as text: what a refusal must leave as it was.
    fn snapshot(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut names = l
            .conn()
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap();
        let tables: Vec<String> = names
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let mut rows = Vec::new();
        for table in tables {
            let mut st = l
                .conn()
                .prepare(&format!("SELECT * FROM \"{table}\""))
                .unwrap();
            let columns = st.column_count();
            let mut found = st.query([]).unwrap();
            while let Some(row) = found.next().unwrap() {
                let values: Vec<rusqlite::types::Value> =
                    (0..columns).map(|i| row.get(i).unwrap()).collect();
                rows.push(format!("{table}: {values:?}"));
            }
        }
        rows
    }

    /// Ends the lease of the card: the reclaim a split makes needs an ended one.
    fn end_lease(&self, card: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        conn.execute(
            "UPDATE reservation SET lease_until = unixepoch() - 100 WHERE card_id = ?1",
            [number(card)],
        )
        .unwrap();
    }

    /// A PASS of `head` written straight into the ledger, for a head `card verdict` would refuse
    /// (no commit of the repository); its event number.
    fn stored_pass(&self, card: &str, head: &str, reviewer: &str, open: &[i64]) -> i64 {
        self.insert_event(
            card,
            reviewer,
            "card.verdict",
            &json!({"head": head, "base": self.c0, "verdict": "pass", "tier": 0,
                "evidence": "hand written", "receipt": null, "reviewer": reviewer, "open": open}),
        );
        self.query("SELECT max(event_id) FROM event")
    }

    fn query<T: rusqlite::types::FromSql>(&self, sql: &str) -> T {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn state(&self, card: &str) -> String {
        self.query(&format!(
            "SELECT state FROM card WHERE card_id = {}",
            number(card)
        ))
    }

    /// `(status, evidence_ref)` of every criterion of the card, in order.
    fn criteria(&self, card: &str) -> Vec<(String, Option<String>)> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare("SELECT status, evidence_ref FROM card_ac WHERE card_id = ?1 ORDER BY seq")
            .unwrap();
        st.query_map([number(card)], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    fn statuses(&self, card: &str) -> Vec<String> {
        self.criteria(card).into_iter().map(|(s, _)| s).collect()
    }

    fn events(&self, card: &str, kind: &str) -> i64 {
        self.query(&format!(
            "SELECT count(*) FROM event WHERE card_id = {} AND kind = '{kind}'",
            number(card)
        ))
    }

    /// The payload of the newest event of `kind` on the card.
    fn payload(&self, card: &str, kind: &str) -> Value {
        let text: String = self.query(&format!(
            "SELECT payload FROM event WHERE card_id = {} AND kind = '{kind}' \
             ORDER BY event_id DESC LIMIT 1",
            number(card)
        ));
        serde_json::from_str(&text).unwrap()
    }
}

/// Exit 0 of a command whose answer is not a card envelope.
fn result_ok(out: &Output) {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// AC-1 (REQ-3, REQ-4): a PASS that holds criterion 2 lands the head as a slice: the branch
/// moves, the card stays open, no criterion is marked and the answer names the hold.
#[test]
fn a_held_criterion_keeps_the_card_open_and_marks_nothing() {
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    let event = w.pass(&card, &head, S_AUD, &[2]);

    let got = result(&w.land(&card, &head, &[]));
    assert_eq!(got["moved"], json!(true), "{got}");
    assert_eq!(got["closed"], json!(false), "{got}");
    assert_eq!(got["open_criteria"], json!([1, 2]), "{got}");
    assert_eq!(got["met"], json!([]), "{got}");
    assert_eq!(
        got["held"],
        json!([{"seq": 2, "reviewer": S_AUD, "event": event}]),
        "{got}"
    );
    assert_eq!(w.integ(), head);
    assert_ne!(w.state(&card), "done");
    assert_eq!(w.statuses(&card), ["open", "open"]);
    let landed = w.payload(&card, "card.landed");
    assert_eq!(landed["keep_open"], json!(true), "{landed}");
    assert_eq!(w.events(&card, "card.finish"), 0);
}

/// AC-2 (REQ-5): a held criterion the author marked met is open again after the landing, with the
/// replaced evidence on the landing event; the other criterion stays met and the card stays open.
#[test]
fn a_held_criterion_the_author_marked_met_is_opened_again() {
    for extra in [&[][..], &["--keep-open"][..]] {
        let w = World::new();
        let card = w.active_card("apps/a/", 2);
        w.met(&card, 1, "run one");
        w.met(&card, 2, "run two");
        w.to_review(&card);
        let head = w.lane("notes/a.md");
        w.pass(&card, &head, S_AUD, &[2]);

        let got = result(&w.land(&card, &head, extra));
        assert_eq!(got["closed"], json!(false), "{extra:?}: {got}");
        assert_eq!(got["open_criteria"], json!([2]), "{extra:?}: {got}");
        assert_ne!(w.state(&card), "done", "{extra:?}");
        assert_eq!(
            w.criteria(&card),
            [
                ("met".to_string(), Some("run one".to_string())),
                ("open".to_string(), None)
            ],
            "{extra:?}"
        );
        let landed = w.payload(&card, "card.landed");
        assert_eq!(
            landed["reopened"],
            json!([{"seq": 2, "evidence": "run two"}]),
            "{extra:?}: {landed}"
        );

        // A rerun of the same head while the hold stands closes nothing and fills nothing.
        let again = result(&w.land(&card, &head, &[]));
        assert_eq!(again["closed"], json!(false), "{extra:?}: {again}");
        assert_ne!(w.state(&card), "done", "{extra:?}");
        assert_eq!(w.statuses(&card), ["met", "open"], "{extra:?}");
    }
}

/// AC-3 (REQ-1, REQ-2, REQ-8): the verdict stores only a hold it can keep.
#[test]
fn card_verdict_stores_only_a_hold_it_can_keep() {
    let w = World::new();
    let card = w.active_card("apps/a/", 3);
    result(&w.card(
        Some(S_A),
        &[
            "criterion",
            &card,
            "3",
            "--generation",
            "1",
            "--withdraw",
            "--reason",
            "no longer needed",
        ],
    ));
    w.to_review(&card);
    let head = w.lane("notes/a.md");

    for (word, open, needle) in [
        ("fail", &[1][..], "pass"),
        ("pass", &[4][..], "criterion 4"),
        ("pass", &[3][..], "withdrawn"),
    ] {
        let why = refusal(&w.verdict(&card, &head, S_AUD, word, open));
        assert!(why.contains(needle), "{word} {open:?}: {why}");
        assert_eq!(w.events(&card, "card.verdict"), 0, "{word} {open:?}");
    }

    let first = result(&w.verdict(&card, &head, S_AUD, "pass", &[2, 1, 2]));
    assert_eq!(first["open"], json!([1, 2]), "{first}");
    assert_eq!(w.payload(&card, "card.verdict")["open"], json!([1, 2]));

    let plain = result(&w.verdict(&card, &head, S_AUD2, "pass", &[]));
    assert!(plain.get("open").is_none(), "{plain}");
    let payload = w.payload(&card, "card.verdict");
    assert!(payload.get("open").is_none(), "{payload}");
    let repeat = result(&w.verdict(&card, &head, S_AUD2, "pass", &[]));
    assert_eq!(repeat["written"], json!(false), "{repeat}");
    assert_eq!(repeat["event"], plain["event"], "{repeat}");

    // 0 is no criterion number: the command line refuses it before the ledger is read.
    let zero = w.verdict(&card, &head, S_AUD, "pass", &[0]);
    assert_eq!(zero.status.code(), Some(2));
    assert_eq!(w.events(&card, "card.verdict"), 2);

    // A stored `open` that is no list of positive numbers is no verdict: the head has no PASS.
    // The cases share nothing (each builds its own world in its own temporary HOME), so they
    // run side by side; every assertion stays inside its own case thread.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for stored in [json!("1"), json!(["1"]), json!([1.5]), json!([0])] {
            let named = stored.to_string();
            handles.push((
                named,
                s.spawn(move || {
                    let w = World::new();
                    let card = w.review_card("apps/a/", 1);
                    let head = w.lane("notes/a.md");
                    w.insert_event(
                        &card,
                        S_AUD,
                        "card.verdict",
                        &json!({"head": head, "base": w.c0, "verdict": "pass", "tier": 0,
                            "evidence": "hand written", "receipt": null, "reviewer": S_AUD,
                            "open": stored}),
                    );
                    let why = refusal(&w.land(&card, &head, &[]));
                    assert!(why.contains("no_pass"), "{stored}: {why}");
                    assert_eq!(w.integ(), w.c0, "{stored}");
                }),
            ));
        }
        let mut failed = Vec::new();
        for (name, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{name}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing case(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// REQ-3: a verdict recorded after a held landing, on the landed merge or on the audited head,
/// does not drop the hold on a rerun; a newer PASS of the held head without `--open` releases it.
#[test]
fn a_rerun_after_a_later_verdict_keeps_the_hold() {
    // The cases share nothing (each builds its own world in its own temporary HOME), so they
    // run side by side; every assertion stays inside its own case thread.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (on_merge, word) in [(true, "fail"), (true, "pass"), (false, "fail")] {
            let case = format!("on_merge={on_merge} {word}");
            handles.push((
                case.clone(),
                s.spawn(move || {
                    let w = World::new();
                    let card = w.review_card("apps/a/", 2);
                    let (audited, merge) = w.merge_on_a_moved_tip();
                    let held_event = w.pass(&card, &audited, S_AUD, &[2]);
                    let held = json!([{"seq": 2, "reviewer": S_AUD, "event": held_event}]);

                    let first = result(&w.land(&card, &merge, &[]));
                    assert_eq!(first["held"], held, "{case}: {first}");
                    assert_eq!(first["closed"], json!(false), "{case}: {first}");
                    assert_eq!(w.integ(), merge, "{case}");

                    let later = if on_merge { &merge } else { &audited };
                    let later = result(&w.verdict(&card, later, S_AUD, word, &[]))["event"]
                        .as_i64()
                        .unwrap();

                    let again = result(&w.land(&card, &merge, &[]));
                    assert_eq!(again["closed"], json!(false), "{case}: {again}");
                    assert_eq!(again["held"], held, "{case}: {again}");
                    assert_eq!(again["met"], json!([]), "{case}: {again}");
                    assert_ne!(w.state(&card), "done", "{case}");
                    assert_eq!(w.statuses(&card), ["open", "open"], "{case}");
                    let why = refusal(&w.land(&card, &merge, &["--met", "2=ref"]));
                    assert!(why.contains("criterion 2"), "{case}: {why}");
                    assert_eq!(w.events(&card, "card.finish"), 0, "{case}");

                    // The release lets the card close, on a verdict recorded now and never on the
                    // PASS that held: the newest verdict of the head the check reads, so a FAIL on
                    // the merge refuses until the merge is passed again.
                    let release = w.pass(&card, &audited, S_AUD, &[]);
                    let relied = match (on_merge, word) {
                        (true, "fail") => {
                            let why = refusal(&w.land(&card, &merge, &[]));
                            assert!(why.contains("verdict_fail"), "{case}: {why}");
                            assert_ne!(w.state(&card), "done", "{case}");
                            w.pass(&card, &merge, S_AUD, &[])
                        }
                        (true, _) => later,
                        (false, _) => release,
                    };
                    let released = result(&w.land(
                        &card,
                        &merge,
                        &["--met", "1=ref one", "--met", "2=ref two"],
                    ));
                    assert_eq!(released["closed"], json!(true), "{case}: {released}");
                    assert!(released.get("held").is_none(), "{case}: {released}");
                    assert_eq!(
                        released["verdict"]["event"],
                        json!(relied),
                        "{case}: {released}"
                    );
                    // The evidence is what the call named: the verdict never writes one (C-833).
                    let evidence: Vec<Option<String>> =
                        w.criteria(&card).into_iter().map(|c| c.1).collect();
                    assert_eq!(
                        evidence,
                        [Some("ref one".to_string()), Some("ref two".to_string())],
                        "{case}: {released}"
                    );
                    assert_eq!(w.state(&card), "done", "{case}");
                }),
            ));
        }
        let mut failed = Vec::new();
        for (name, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{name}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing case(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// REQ-5: a held criterion marked met after the landing is open again on a rerun, and the
/// replaced evidence is recorded although the landing event of the head is already there.
#[test]
fn a_rerun_opens_a_held_criterion_marked_met_since() {
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    w.pass(&card, &head, S_AUD, &[2]);
    result(&w.land(&card, &head, &[]));
    w.met(&card, 2, "after the landing");

    let again = result(&w.land(&card, &head, &[]));
    assert_eq!(again["closed"], json!(false), "{again}");
    assert_eq!(again["open_criteria"], json!([1, 2]), "{again}");
    assert_eq!(w.statuses(&card), ["open", "open"]);
    let reopened = w.payload(&card, "card.held_reopened");
    assert_eq!(reopened["head"], json!(head), "{reopened}");
    assert_eq!(
        reopened["reopened"],
        json!([{"seq": 2, "evidence": "after the landing"}]),
        "{reopened}"
    );
    assert_eq!(w.events(&card, "card.landed"), 1);

    // With nothing marked met since, another rerun writes no event.
    result(&w.land(&card, &head, &[]));
    assert_eq!(w.events(&card, "card.held_reopened"), 1);
}

/// REQ-3: the same call again changes a reviewer's hold when a newer PASS of that reviewer
/// changed it in between; a FAIL in between is not undone by repeating an earlier PASS.
#[test]
fn a_hold_set_again_after_a_release_applies() {
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    let first = w.pass(&card, &head, S_AUD, &[2]);
    let release = w.pass(&card, &head, S_AUD, &[]);

    let again = result(&w.verdict(&card, &head, S_AUD, "pass", &[2]));
    assert_eq!(again["written"], json!(true), "{again}");
    let again = again["event"].as_i64().unwrap();
    assert!(again > release && release > first);
    let repeat = result(&w.verdict(&card, &head, S_AUD, "pass", &[2]));
    assert_eq!(repeat["written"], json!(false), "{repeat}");
    assert_eq!(repeat["event"], json!(again), "{repeat}");
    let got = result(&w.land(&card, &head, &[]));
    assert_eq!(got["closed"], json!(false), "{got}");
    assert_eq!(
        got["held"],
        json!([{"seq": 2, "reviewer": S_AUD, "event": again}]),
        "{got}"
    );

    // The release is the same call as the first release, and it is written again.
    let released = result(&w.verdict(&card, &head, S_AUD, "pass", &[]));
    assert_eq!(released["written"], json!(true), "{released}");
    let got = result(&w.land(&card, &head, &["--met", "1=ref one", "--met", "2=ref two"]));
    assert_eq!(got["closed"], json!(true), "{got}");
    assert_eq!(got["verdict"]["event"], released["event"], "{got}");

    // A FAIL stays the newest verdict when an earlier PASS is repeated.
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    w.pass(&card, &head, S_AUD, &[2]);
    result(&w.verdict(&card, &head, S_AUD, "fail", &[]));
    let repeat = result(&w.verdict(&card, &head, S_AUD, "pass", &[2]));
    assert_eq!(repeat["written"], json!(false), "{repeat}");
    let why = refusal(&w.land(&card, &head, &[]));
    assert!(why.contains("verdict_fail"), "{why}");
    assert_eq!(w.integ(), w.c0);
}

/// AC-4 (REQ-6): `--met` on a held criterion refuses before the first write.
#[test]
fn land_refuses_met_for_a_held_criterion() {
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    let event = w.pass(&card, &head, S_AUD, &[2]);

    let why = refusal(&w.land(&card, &head, &["--met", "2=ref"]));
    assert!(why.contains("criterion 2"), "{why}");
    assert!(why.contains(&format!("event {event}")), "{why}");
    assert_eq!(w.integ(), w.c0);
    assert_eq!(w.events(&card, "card.land_started"), 0);
    assert_eq!(w.events(&card, "card.landed"), 0);
    assert_eq!(w.statuses(&card), ["open", "open"]);
}

/// AC-5 (REQ-3): the hold is the union of each reviewer's newest PASS; a newer PASS without
/// `--open` releases that reviewer's hold only.
#[test]
fn the_hold_is_the_union_of_each_reviewers_newest_pass() {
    let w = World::new();
    let card = w.review_card("apps/a/", 3);
    let head = w.lane("notes/a.md");
    let first = w.pass(&card, &head, S_AUD, &[1]);
    let second = w.pass(&card, &head, S_AUD2, &[3]);

    let got = result(&w.land(&card, &head, &["--keep-open"]));
    assert_eq!(
        got["held"],
        json!([
            {"seq": 1, "reviewer": S_AUD, "event": first},
            {"seq": 3, "reviewer": S_AUD2, "event": second},
        ]),
        "{got}"
    );

    // The first reviewer releases its hold; the other's stays.
    w.pass(&card, &head, S_AUD, &[]);
    let got = result(&w.land(&card, &head, &[]));
    assert_eq!(got["closed"], json!(false), "{got}");
    assert_eq!(
        got["held"],
        json!([{"seq": 3, "reviewer": S_AUD2, "event": second}]),
        "{got}"
    );
    assert_ne!(w.state(&card), "done");

    // With both released the same head closes the card, and the answer names no hold.
    let release = w.pass(&card, &head, S_AUD2, &[]);
    let got = result(&w.land(
        &card,
        &head,
        &[
            "--met",
            "1=ref one",
            "--met",
            "2=ref two",
            "--met",
            "3=ref three",
        ],
    ));
    assert_eq!(got["closed"], json!(true), "{got}");
    assert!(got.get("held").is_none(), "{got}");
    // The start row relied on a PASS that held, so the close relies on a release instead.
    assert_eq!(got["verdict"]["event"], json!(release), "{got}");
    assert_eq!(w.state(&card), "done");
}

/// AC-6 (REQ-3, REQ-4, REQ-7): a batch lands a held head as a slice and closes the clean one.
#[test]
fn land_batch_lands_a_held_head_as_a_slice() {
    let w = World::new();
    let held = w.review_card("apps/a/", 1);
    // The clean card's lane records its criterion as met before the review (C-833).
    let clean = w.active_card("apps/b/", 1);
    w.met(&clean, 1, "the lane's receipt");
    w.to_review(&clean);
    let held_head = w.lane("notes/a.md");
    let clean_head = w.lane("notes/b.md");
    let event = w.pass(&held, &held_head, S_AUD, &[1]);
    w.pass(&clean, &clean_head, S_AUD, &[]);
    let check = w.scripts.path().join("check.sh");
    fs::write(&check, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&check, fs::Permissions::from_mode(0o755)).unwrap();

    let held_pair = format!("{held}={held_head}");
    let clean_pair = format!("{clean}={clean_head}");
    // The held head goes second, so it lands as a join candidate and the hold is read on the
    // audited head its verdict names.
    let got = result(&w.card_with(
        Some(S_LEAD),
        &["land-batch", &clean_pair, &held_pair, "--by", "leader"],
        Some(&check),
    ));
    assert!(got["stopped"].is_null(), "{got}");
    assert_eq!(got["landed"][0]["card"], json!(clean), "{got}");
    assert_eq!(got["landed"][0]["closed"], json!(true), "{got}");
    assert_eq!(got["landed"][1]["card"], json!(held), "{got}");
    assert_eq!(got["landed"][1]["closed"], json!(false), "{got}");
    assert_eq!(
        got["landed"][1]["held"],
        json!([{"seq": 1, "reviewer": S_AUD, "event": event}]),
        "{got}"
    );
    assert_eq!(got["landed"][1]["open_criteria"], json!([1]), "{got}");
    assert!(got["landed"][0].get("held").is_none(), "{got}");
    assert_ne!(w.state(&held), "done");
    assert_eq!(w.statuses(&held), ["open"]);
    assert_eq!(w.state(&clean), "done");
}

/// C-833: a batch lands a head whose card still has an open criterion without marking it met: the
/// landing is recorded, the card stays open and the entry lists `open_criteria`; the card whose
/// criterion the lane recorded met closes.
#[test]
fn land_batch_leaves_an_open_criterion_open_and_closes_the_met_card() {
    let w = World::new();
    let open = w.review_card("apps/a/", 2);
    let met = w.active_card("apps/b/", 1);
    w.met(&met, 1, "the lane's receipt");
    w.to_review(&met);
    let open_head = w.lane("notes/a.md");
    let met_head = w.lane("notes/b.md");
    w.pass(&open, &open_head, S_AUD, &[]);
    w.pass(&met, &met_head, S_AUD, &[]);
    let check = w.scripts.path().join("check.sh");
    fs::write(&check, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&check, fs::Permissions::from_mode(0o755)).unwrap();

    let open_pair = format!("{open}={open_head}");
    let met_pair = format!("{met}={met_head}");
    let got = result(&w.card_with(
        Some(S_LEAD),
        &["land-batch", &met_pair, &open_pair, "--by", "leader"],
        Some(&check),
    ));
    assert!(got["stopped"].is_null(), "{got}");
    assert_eq!(got["landed"][0]["card"], json!(met), "{got}");
    assert_eq!(got["landed"][0]["closed"], json!(true), "{got}");
    assert_eq!(got["landed"][1]["card"], json!(open), "{got}");
    assert_eq!(got["landed"][1]["closed"], json!(false), "{got}");
    assert_eq!(got["landed"][1]["open_criteria"], json!([1, 2]), "{got}");
    assert_eq!(w.statuses(&open), ["open", "open"]);
    assert_ne!(w.state(&open), "done");
    assert_eq!(w.events(&open, "card.landed"), 1);
    assert_eq!(w.state(&met), "done");
}

/// A hold opens no way around the PASS a closing landing needs: a head asked to close whose PASS
/// the check does not rely on (tier 1 with no receipt) is refused as before, held or not.
#[test]
fn a_hold_asks_for_the_same_pass_as_a_close() {
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    // The verdict command now refuses a tier 1 PASS with no receipt
    // (SPEC-20261211-verdict-receipt-required), so the event an older build could write is put
    // in the ledger directly: the landing's own refusal is what this test pins.
    {
        let mut l = ledger::open_write(w.home.path(), "demo").unwrap();
        ledger::workflow::record_verdict(
            &mut l,
            card.trim_start_matches("C-").parse().unwrap(),
            &ledger::workflow::NewVerdict {
                head: &head,
                base: &w.c0,
                pass: true,
                tier: 1,
                evidence: "no receipt",
                receipt: None,
                reviewer: S_AUD,
                open: &[2],
            },
        )
        .unwrap();
    }
    let why = refusal(&w.land(&card, &head, &[]));
    assert!(why.contains("receipt_missing"), "{why}");
    assert_eq!(w.integ(), w.c0);
    assert_eq!(w.events(&card, "card.land_started"), 0);
    assert_eq!(w.events(&card, "card.landed"), 0);
}

/// Asserts that `why` is a verdict-hold refusal naming each `(criterion, reviewer, event, head)`.
fn assert_held(why: &str, holds: &[(i64, &str, i64, &str)]) {
    assert!(
        why.starts_with("card conflict in state: finish_held: "),
        "{why}"
    );
    for (seq, reviewer, event, head) in holds {
        let named =
            format!("criterion {seq} held by reviewer {reviewer} (verdict {event}, head {head})");
        assert!(why.contains(&named), "{named}: {why}");
    }
}

/// SPEC-20261213-finish-verdict-holds AC-1 (REQ-1, REQ-2, REQ-3, REQ-4): `finish` closes neither
/// a held criterion named by `--met` nor a held criterion already `met`, names every hold and
/// leaves every ledger table as it was.
#[test]
fn finish_refuses_a_held_criterion_and_writes_nothing() {
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    w.point_integ(&head);
    let second = w.pass(&card, &head, S_AUD, &[2]);
    let first = w.pass(&card, &head, S_AUD2, &[1]);

    let before = w.snapshot();
    let why = refusal(&w.finish(&card, &head, &["--met", "1=ref one", "--met", "2=ref two"]));
    assert_held(
        &why,
        &[(1, S_AUD2, first, &head), (2, S_AUD, second, &head)],
    );
    assert_eq!(w.snapshot(), before);
    assert_ne!(w.state(&card), "done");

    // The criteria the author marked met: no `--met` is left to give, and the hold still stands.
    let w = World::new();
    let card = w.active_card("apps/a/", 2);
    w.met(&card, 1, "run one");
    w.met(&card, 2, "run two");
    w.to_review(&card);
    let head = w.lane("notes/a.md");
    w.point_integ(&head);
    let event = w.pass(&card, &head, S_AUD, &[2]);

    let before = w.snapshot();
    let why = refusal(&w.finish(&card, &head, &[]));
    assert_held(&why, &[(2, S_AUD, event, &head)]);
    assert!(!why.contains("criterion 1 "), "{why}");
    assert_eq!(w.snapshot(), before);
    assert_ne!(w.state(&card), "done");
}

/// SPEC-20261213-finish-verdict-holds AC-2 (REQ-5): the holding reviewer's newer PASS without the
/// number, on the held head or on a head that contains it, lets `finish` close the card.
#[test]
fn finish_closes_after_the_holding_reviewers_newer_pass() {
    for descendant in [false, true] {
        let w = World::new();
        let card = w.review_card("apps/a/", 2);
        let head = w.lane("notes/a.md");
        w.point_integ(&head);
        let event = w.pass(&card, &head, S_AUD, &[2]);
        let met = ["--met", "1=ref one", "--met", "2=ref two"];
        let why = refusal(&w.finish(&card, &head, &met));
        assert_held(&why, &[(2, S_AUD, event, &head)]);

        // The later head contains the held one and is the head the card closes on.
        let closing = if descendant {
            let child = w.commit_on(&head, "notes/b.md");
            w.point_integ(&child);
            child
        } else {
            head.clone()
        };
        w.pass(&card, &closing, S_AUD, &[]);
        let got = result(&w.finish(&card, &closing, &met));
        assert_eq!(got["closed"], json!(true), "{descendant}: {got}");
        assert_eq!(w.state(&card), "done", "{descendant}");
    }
}

/// SPEC-20261213-finish-verdict-holds AC-3 (REQ-4, REQ-6, REQ-7): only the holding reviewer's
/// later PASS of a head that git shows to contain the held head lifts a hold, and only for the
/// numbers it leaves out.
#[test]
fn finish_keeps_a_hold_its_reviewer_did_not_lift() {
    const MET: [&str; 4] = ["--met", "1=ref one", "--met", "2=ref two"];
    /// A review card with two open criteria whose head `notes/a.md` has landed.
    fn landed() -> (World, String, String) {
        let w = World::new();
        let card = w.review_card("apps/a/", 2);
        let head = w.lane("notes/a.md");
        w.point_integ(&head);
        (w, card, head)
    }
    fn kept(w: &World, card: &str, head: &str, holds: &[(i64, &str, i64, &str)]) -> String {
        let before = w.snapshot();
        let why = refusal(&w.finish(card, head, &MET));
        assert_held(&why, holds);
        assert_eq!(w.snapshot(), before, "{why}");
        why
    }

    // Another reviewer's PASS of the same head.
    let (w, card, head) = landed();
    let event = w.pass(&card, &head, S_AUD, &[2]);
    w.pass(&card, &head, S_AUD2, &[]);
    kept(&w, &card, &head, &[(2, S_AUD, event, &head)]);

    // Another reviewer's PASS of a descendant, although the holder's own later PASS of it (which
    // keeps the hold) shows git the descent.
    let (w, card, head) = landed();
    let event = w.pass(&card, &head, S_AUD, &[2]);
    let child = w.commit_on(&head, "notes/b.md");
    w.pass(&card, &child, S_AUD, &[2]);
    w.pass(&card, &child, S_AUD2, &[]);
    kept(&w, &card, &head, &[(2, S_AUD, event, &head)]);

    // The holder's FAIL of a descendant.
    let (w, card, head) = landed();
    let event = w.pass(&card, &head, S_AUD, &[2]);
    let child = w.commit_on(&head, "notes/b.md");
    w.pass(&card, &child, S_AUD, &[2]);
    result(&w.verdict(&card, &child, S_AUD, "fail", &[]));
    kept(&w, &card, &head, &[(2, S_AUD, event, &head)]);

    // The holder's PASS of a descendant recorded before the hold is no later PASS.
    let (w, card, head) = landed();
    let child = w.commit_on(&head, "notes/b.md");
    w.pass(&card, &child, S_AUD, &[]);
    let event = w.pass(&card, &head, S_AUD, &[2]);
    w.pass(&card, &child, S_AUD, &[2]);
    kept(&w, &card, &head, &[(2, S_AUD, event, &head)]);

    // The holder's PASS of another branch.
    let (w, card, head) = landed();
    let event = w.pass(&card, &head, S_AUD, &[2]);
    let sibling = w.lane("notes/s.md");
    w.pass(&card, &sibling, S_AUD, &[]);
    kept(&w, &card, &head, &[(2, S_AUD, event, &head)]);

    // The holder's PASS of a head git does not know.
    let (w, card, head) = landed();
    let event = w.pass(&card, &head, S_AUD, &[2]);
    w.stored_pass(&card, &"1".repeat(40), S_AUD, &[]);
    kept(&w, &card, &head, &[(2, S_AUD, event, &head)]);

    // A hold on a head git does not know: no later head can be shown to contain it.
    let (w, card, head) = landed();
    let gone = "2".repeat(40);
    let event = w.stored_pass(&card, &gone, S_AUD, &[2]);
    w.pass(&card, &head, S_AUD, &[]);
    kept(&w, &card, &head, &[(2, S_AUD, event, &gone)]);

    // A newer PASS that leaves out one number keeps the other, on the same head and on a
    // descendant.
    for descendant in [false, true] {
        let (w, card, head) = landed();
        let first = w.pass(&card, &head, S_AUD, &[1, 2]);
        let later = if descendant {
            w.commit_on(&head, "notes/b.md")
        } else {
            head.clone()
        };
        let second = w.pass(&card, &later, S_AUD, &[1]);
        let holds = if descendant {
            vec![(1, S_AUD, first, head.as_str()), (1, S_AUD, second, &later)]
        } else {
            vec![(1, S_AUD, second, head.as_str())]
        };
        let why = kept(&w, &card, &head, &holds);
        assert!(!why.contains("criterion 2 "), "{descendant}: {why}");
    }
}

/// SPEC-20261213-finish-verdict-holds AC-4 (REQ-9, REQ-10): a card with no standing hold closes as
/// before, and a `finish` that only records a landing is not stopped by a hold.
#[test]
fn finish_without_a_hold_and_a_record_only_finish_are_unchanged() {
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    w.point_integ(&head);
    w.pass(&card, &head, S_AUD, &[]);
    let got = result(&w.finish(&card, &head, &["--met", "1=ref one", "--met", "2=ref two"]));
    assert_eq!(got["closed"], json!(true), "{got}");
    assert_eq!(w.state(&card), "done");

    // Criterion 2 is held and marked met; criterion 1 is open and has no `--met`.
    let w = World::new();
    let card = w.active_card("apps/a/", 2);
    w.met(&card, 2, "run two");
    w.to_review(&card);
    let head = w.lane("notes/a.md");
    w.point_integ(&head);
    w.pass(&card, &head, S_AUD, &[1, 2]);
    let got = result(&w.finish(&card, &head, &[]));
    assert_eq!(got["closed"], json!(false), "{got}");
    assert_eq!(got["open_criteria"], json!([1]), "{got}");
    assert_eq!(w.statuses(&card), ["open", "met"]);
    assert_eq!(w.events(&card, "card.landed"), 1);
    assert_ne!(w.state(&card), "done");
}

/// SPEC-20261213-finish-verdict-holds AC-6 (REQ-11): `card done` refuses a held criterion that was
/// marked met after the landing, writes nothing, and closes once the reviewer passes a descendant.
#[test]
fn done_refuses_a_held_criterion() {
    let w = World::new();
    let card = w.review_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    let event = w.pass(&card, &head, S_AUD, &[2]);
    result(&w.land(&card, &head, &[]));
    w.met(&card, 1, "run one");
    w.met(&card, 2, "run two");
    let done = ["done", &card, "--generation", "1"];

    let before = w.snapshot();
    let why = refusal(&w.card(Some(S_A), &done));
    assert_held(&why, &[(2, S_AUD, event, &head)]);
    assert_eq!(w.snapshot(), before);
    assert_eq!(w.state(&card), "review");

    let child = w.commit_on(&head, "notes/b.md");
    w.pass(&card, &child, S_AUD, &[]);
    result(&w.card(Some(S_A), &done));
    assert_eq!(w.state(&card), "done");
}

/// SPEC-20261213-finish-verdict-holds AC-7 (REQ-12): `card split` refuses a held `met` criterion
/// before its first write; a hold on a criterion that is still open does not stop it (D-5).
#[test]
fn split_refuses_a_held_met_criterion_before_it_writes() {
    /// A review card with criterion 1 met, whose head has landed.
    fn landed() -> (World, String, String) {
        let w = World::new();
        let card = w.active_card("apps/a/", 2);
        w.met(&card, 1, "run one");
        w.to_review(&card);
        let head = w.lane("notes/a.md");
        w.point_integ(&head);
        (w, card, head)
    }
    fn split(w: &World, card: &str, head: &str) -> Output {
        w.card(
            Some(S_LEAD),
            &["split", card, "--head", head, "--by", "leader"],
        )
    }

    let (w, card, head) = landed();
    let event = w.pass(&card, &head, S_AUD, &[1]);
    w.end_lease(&card);
    let before = w.snapshot();
    let why = refusal(&split(&w, &card, &head));
    assert_held(&why, &[(1, S_AUD, event, &head)]);
    assert!(why.contains("nothing was moved"), "{why}");
    assert_eq!(w.snapshot(), before);
    assert_eq!(w.statuses(&card), ["met", "open"]);
    assert_eq!(w.state(&card), "review");

    // The holder's PASS of a descendant lifts the hold, so the split goes through.
    let child = w.commit_on(&head, "notes/b.md");
    w.pass(&card, &child, S_AUD, &[]);
    w.end_lease(&card);
    let got = result(&split(&w, &card, &head));
    assert_eq!(got["closed"], json!(true), "{got}");
    assert_eq!(w.state(&card), "done");

    let (w, card, head) = landed();
    w.pass(&card, &head, S_AUD, &[2]);
    w.end_lease(&card);
    let got = result(&split(&w, &card, &head));
    assert_eq!(got["moved"], json!([2]), "{got}");
    assert_eq!(got["closed"], json!(true), "{got}");
    assert_eq!(w.state(&card), "done");
}

/// REQ-3: a criterion withdrawn after the verdict is held no longer.
#[test]
fn a_withdrawn_criterion_is_held_no_longer() {
    let w = World::new();
    let card = w.active_card("apps/a/", 2);
    let head = w.lane("notes/a.md");
    w.pass(&card, &head, S_AUD, &[2]);
    result(&w.card(
        Some(S_A),
        &[
            "criterion",
            &card,
            "2",
            "--generation",
            "1",
            "--withdraw",
            "--reason",
            "no longer needed",
        ],
    ));
    // The lane records the other criterion as met (a landing never does it, C-833).
    w.met(&card, 1, "the lane's receipt");
    w.to_review(&card);

    let got = result(&w.land(&card, &head, &[]));
    assert_eq!(got["closed"], json!(true), "{got}");
    assert!(got.get("held").is_none(), "{got}");
    assert_eq!(w.statuses(&card), ["met", "withdrawn"]);
}
