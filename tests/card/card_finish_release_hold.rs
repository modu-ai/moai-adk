//! `card finish --release-hold N=NOTE` (SPEC-20261218-verdict-hold-release): the leader releases
//! a standing reviewer verdict hold on criterion N and closes the card in the same call. The note
//! is a `USER-DECISION` note of the card that names N by number; the evidence is either a `met`
//! criterion with its `evidence_ref`, or reviewers proven ended plus another reviewer's PASS that
//! leaves N out of `open` on a head equal to or containing the held one. Every refusal leaves
//! every ledger table as it was.
//!
//! The calls run through the CLI against a temporary HOME and a temporary git repository; the
//! verdict events are written by hand (the writer of a verdict is none of the callers here).
#![cfg(unix)]

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

/// The session that authored the fixture commit and takes the card.
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
/// The leader session that closes the card.
const S_L: &str = "cccccccc-0000-4000-8000-00000000000c";
/// The reviewer that holds a criterion.
const S_V: &str = "dddddddd-0000-4000-8000-00000000000d";
/// Another reviewer, whose PASS holds nothing.
const S_V2: &str = "eeeeeeee-0000-4000-8000-00000000000e";
/// A third reviewer, for the second card of a test.
const S_V3: &str = "ffffffff-0000-4000-8000-00000000000f";
const WORKTREE_KEY: &str = "0123456789ab";
const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";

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

fn git_executable() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
}

/// A commit with the tree of `parent` and `parent` as its only parent; `branch` is moved to it.
fn commit_on(project: &Path, branch: &str, parent: &str, message: &str) -> String {
    let tree = git(project, &["rev-parse", &format!("{parent}^{{tree}}")]);
    let sha = git(
        project,
        &["commit-tree", tree.as_str(), "-p", parent, "-m", message],
    );
    git(
        project,
        &["update-ref", &format!("refs/heads/{branch}"), &sha],
    );
    sha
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

/// The world: a temporary HOME with a registered ledger and a temporary git repository as the
/// project. `base` is the first commit, `head` the card's commit, `integ` is at `tip`, one commit
/// ahead of `head`.
struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    base: String,
    head: String,
    tip: String,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "a.txt"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let base = git(&project, &["rev-parse", "HEAD"]);
        fs::write(project.join("b.txt"), "b\n").unwrap();
        git(&project, &["add", "b.txt"]);
        git(
            &project,
            &[
                "commit",
                "-q",
                "-m",
                &format!("the card's change\n\nMoai-Session: {S_A}:{WORKTREE_KEY}"),
            ],
        );
        let head = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["branch", "integ"]);
        let tip = commit_on(&project, "integ", &head, "integration moved on");
        let world = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            base,
            head,
            tip,
        };
        world.register_leader();
        world
    }

    /// Registers `S_L` as the project's live leader entry: `card finish --by leader` is accepted
    /// only from the session of the registry's live leader entry
    /// (SPEC-20261217-session-registry-cleanup REQ-1), and every close of these tests is the
    /// leader's.
    fn register_leader(&self) {
        let out = self
            .home
            .command(&[
                "session-register",
                &self.p,
                "--name",
                "leader-demo",
                "--mode",
                "leader",
            ])
            .env("MOAI_GIT_BIN", git_executable())
            .env(SESSION_VAR, S_L)
            .stdin(Stdio::null())
            .output()
            .expect("run moai");
        result(&out);
    }

    fn write_profile(&self) {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, MFLOW_PROFILE).unwrap();
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.write_profile();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        let mut cmd = self.home.command(&all);
        cmd.env("MOAI_GIT_BIN", git_executable());
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null())
            .current_dir(&self.project)
            .output()
            .expect("run moai")
    }

    /// A ready `fix` card with one open criterion per text; returns its name.
    fn card_named(&self, criteria: &[&str]) -> String {
        let mut args = vec![
            "add",
            "--title",
            "fixture card",
            "--kind",
            "fix",
            "--scope",
            "src/",
        ];
        for text in criteria {
            args.push("--ac");
            args.push(text);
        }
        let added = result(&self.card(None, &args));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        name
    }

    /// A verdict event of `reviewer`, written by hand; returns its event id.
    fn verdict(
        &self,
        card: &str,
        head: &str,
        base: &str,
        reviewer: &str,
        pass: bool,
        open: &[i64],
    ) -> i64 {
        let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        let mut payload = json!({
            "head": head, "base": base, "verdict": if pass { "pass" } else { "fail" },
            "tier": 1, "evidence": "the fixture's evidence",
            "receipt": {"head": head, "steps": [{"name": "test", "exit": 0}]},
            "reviewer": reviewer,
        });
        if !open.is_empty() {
            payload["open"] = json!(open);
        }
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.verdict', ?4)",
            rusqlite::params![
                format!("test-verdict-{rows}"),
                reviewer,
                id,
                payload.to_string()
            ],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    /// `S_A` takes the card, marks each `(number, evidence)` met, sends it to review and records
    /// `head` as landed: a review card with a live reservation and a landing event.
    fn land(&self, card: &str, head: &str, met: &[(i64, &str)]) {
        result(&self.card(Some(S_A), &["take", card]));
        for (seq, evidence) in met {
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
        result(&self.card(Some(S_A), &["review", card, "--generation", "1"]));
        result(&self.card(
            Some(S_A),
            &["landed", card, "--head", head, "--by", "leader"],
        ));
    }

    /// A note of the card written through the CLI; returns its `note_id`.
    fn note(&self, card: &str, reference: &str, text: &str) -> i64 {
        let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
        self.write_profile();
        let mut child = self
            .home
            .command(&[
                "card",
                "note",
                card,
                "--kind",
                "decision",
                "--ref",
                reference,
                "--by",
                "leader",
                "--project",
                &self.p,
            ])
            .env(SESSION_VAR, S_L)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run moai");
        common::feed_stdin(&mut child, text.as_bytes());
        result(&child.wait_with_output().unwrap());
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT note_id FROM card_note WHERE card_id = ?1 AND ref = ?2",
                rusqlite::params![id, reference],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// The registry state of a session whose launcher ran and has exited: registered under
    /// `name`, a `.live` file nobody locks, and a registry lease long past.
    fn register_gone(&self, name: &str, session: &str) {
        let out = self
            .home
            .command(&["session-register", &self.p, "--name", name])
            .env("MOAI_GIT_BIN", git_executable())
            .env(SESSION_VAR, session)
            .stdin(Stdio::null())
            .output()
            .expect("run moai");
        result(&out);
        let dir = moai_cli::clone_root::path(&self.project.join(".git")).join("sessions");
        fs::write(dir.join(format!("{name}.live")), b"").unwrap();
        let file = moai_cli::lane_registry::entry_file(&dir, name)
            .ok()
            .flatten()
            .unwrap_or_else(|| dir.join(format!("{name}.json")));
        let mut entry: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        entry["lease_until"] = json!(1);
        fs::write(&file, serde_json::to_vec(&entry).unwrap()).unwrap();
    }

    /// `card finish` of `card` by `by`, as the leader session, with `extra` options.
    fn finish_by(&self, card: &str, by: &str, extra: &[&str]) -> Output {
        let mut args = vec!["finish", card, "--by", by];
        args.extend_from_slice(extra);
        self.card(Some(S_L), &args)
    }

    fn state_of(&self, card: &str) -> String {
        let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row("SELECT state FROM card WHERE card_id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap()
    }

    /// The `card.hold_released` payloads of the card and the number of `card.finish` events.
    fn released(&self, card: &str) -> (Vec<Value>, i64) {
        let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare(
                "SELECT payload FROM event WHERE card_id = ?1 AND kind = 'card.hold_released' \
                 ORDER BY event_id",
            )
            .unwrap();
        let rows: Vec<Value> = st
            .query_map([id], |r| r.get::<_, String>(0))
            .unwrap()
            .map(|t| serde_json::from_str(&t.unwrap()).unwrap())
            .collect();
        let finishes: i64 = l
            .conn()
            .query_row(
                "SELECT count(*) FROM event WHERE card_id = ?1 AND kind = 'card.finish'",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        (rows, finishes)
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
}

/// SPEC-20261218-verdict-hold-release AC-1 (REQ-1, REQ-7, REQ-12): criterion 2 is `met` by the
/// lane and held by a reviewer that is still alive; the leader's `--release-hold` with a decision
/// note releases it, the card closes and one `card.hold_released` event sits beside the finish.
#[test]
fn releases_a_met_criterion_hold_and_closes() {
    let w = World::new();
    let card = w.card_named(&["first", "second"]);
    w.verdict(&card, &w.head, &w.base, S_V, true, &[2]);
    w.land(&card, &w.head, &[(2, "the lane's evidence")]);
    let note = w.note(
        &card,
        "decision-met",
        "USER-DECISION the hold on criterion 2 is released",
    );

    // Without the option the hold refuses, and the refusal names the leader's way out.
    let before = w.dump();
    let why = refusal(&w.finish_by(
        &card,
        "leader",
        &["--head", &w.head, "--met", "1=first is proven"],
    ));
    assert!(why.contains("criterion 2 held by reviewer"), "{why}");
    assert!(why.contains("--release-hold"), "{why}");
    assert_eq!(w.dump(), before, "a refusal changes nothing");

    let note_arg = format!("2={note}");
    let done = result(&w.finish_by(
        &card,
        "leader",
        &[
            "--head",
            &w.head,
            "--met",
            "1=first is proven",
            "--release-hold",
            &note_arg,
        ],
    ));
    assert_eq!(done["closed"], json!(true), "{done}");
    assert_eq!(w.state_of(&card), "done");
    let (released, finishes) = w.released(&card);
    assert_eq!(finishes, 1);
    assert_eq!(released.len(), 1, "{released:?}");
    assert_eq!(released[0]["seq"], json!(2));
    assert_eq!(released[0]["reviewer"], json!(S_V));
    assert_eq!(released[0]["head"], json!(w.head));
    assert_eq!(released[0]["route"], json!("met"));
    assert_eq!(released[0]["note"], json!(note));
    assert_eq!(released[0]["by"], json!("leader"));
    assert!(released[0]["verdict"].as_i64().is_some(), "{released:?}");
}

/// AC-2 (REQ-1, REQ-5): the holding reviewer is gone, another reviewer's PASS of a head that
/// contains the held one leaves criterion 2 out of `open`; the criterion is still open and the
/// call gives its `--met`.
#[test]
fn releases_an_ended_reviewers_hold_with_another_pass() {
    let w = World::new();
    let card = w.card_named(&["first", "second"]);
    let held = w.verdict(&card, &w.head, &w.base, S_V, true, &[2]);
    w.verdict(&card, &w.tip, &w.head, S_V2, true, &[]);
    w.land(&card, &w.head, &[]);
    w.register_gone("reviewer-one", S_V);
    let note = w.note(
        &card,
        "decision-ended",
        "USER-DECISION the hold on criterion 2 is released",
    );
    let note_arg = format!("2={note}");
    let done = result(&w.finish_by(
        &card,
        "leader",
        &[
            "--head",
            &w.head,
            "--met",
            "1=first is proven",
            "--met",
            "2=second is proven",
            "--release-hold",
            &note_arg,
        ],
    ));
    assert_eq!(done["closed"], json!(true), "{done}");
    assert_eq!(w.state_of(&card), "done");
    let (released, finishes) = w.released(&card);
    assert_eq!(finishes, 1);
    assert_eq!(released.len(), 1, "{released:?}");
    assert_eq!(released[0]["route"], json!("ended"));
    assert_eq!(released[0]["reviewer"], json!(S_V));
    assert_eq!(released[0]["verdict"], json!(held));
    assert_eq!(released[0]["head"], json!(w.head));
}

/// AC-3 (REQ-5): a card with no commit of its own (every verdict has head = base) closes on its
/// evidence note once the gone reviewer's hold is released with the independent PASS of the same
/// head.
#[test]
fn closes_a_no_commit_verification_card() {
    let w = World::new();
    let card = w.card_named(&["checked"]);
    w.verdict(&card, &w.tip, &w.tip, S_V, true, &[1]);
    w.verdict(&card, &w.tip, &w.tip, S_V2, true, &[]);
    w.register_gone("reviewer-one", S_V);
    let evidence = w.note(&card, "evidence-1", "the audit of the tip found no change");
    let note = w.note(
        &card,
        "decision-nocommit",
        "USER-DECISION the hold on criterion 1 is released",
    );
    let evidence_arg = evidence.to_string();
    let note_arg = format!("1={note}");

    let before = w.dump();
    let why = refusal(&w.finish_by(
        &card,
        "leader",
        &["--evidence-note", &evidence_arg, "--met", "1=audit note"],
    ));
    assert!(why.contains("--release-hold"), "{why}");
    assert_eq!(w.dump(), before);

    let done = result(&w.finish_by(
        &card,
        "leader",
        &[
            "--evidence-note",
            &evidence_arg,
            "--met",
            "1=audit note",
            "--release-hold",
            &note_arg,
        ],
    ));
    assert_eq!(done["closed"], json!(true), "{done}");
    assert_eq!(w.state_of(&card), "done");
    let (released, finishes) = w.released(&card);
    assert_eq!(finishes, 1);
    assert_eq!(released.len(), 1, "{released:?}");
    assert_eq!(released[0]["route"], json!("ended"));
    assert_eq!(released[0]["head"], json!(w.tip));
}

/// AC-4 (REQ-2, REQ-3, REQ-4, REQ-8): a caller that is not the leader, a missing note, a note
/// that names no such number, a note that is no `USER-DECISION`, a criterion with no hold, a
/// hold whose reviewer is alive and a hold whose reviewer is gone with no other PASS are all
/// refused, and the ledger is as it was after each.
#[test]
fn refuses_without_leader_note_hold_or_evidence() {
    let w = World::new();
    let card = w.card_named(&["first", "second"]);
    w.verdict(&card, &w.head, &w.base, S_V, true, &[2]);
    w.land(&card, &w.head, &[]);
    let n2 = w.note(
        &card,
        "decision-two",
        "USER-DECISION the hold on criterion 2 is released",
    );
    let n1 = w.note(
        &card,
        "decision-one",
        "USER-DECISION only criterion 1 is decided",
    );
    let plain = w.note(&card, "plain-two", "NOTE criterion 2 is fine");
    // `met_two` gives the same call's `--met 2=REF`, which is a Met proof (C-1156); without it a
    // criterion that is open closes nothing.
    let call_with = |w: &World, by: &str, release: &str, met_two: bool| -> String {
        let before = w.dump();
        let mut args = vec!["--head", &w.head, "--met", "1=first is proven"];
        if met_two {
            args.extend_from_slice(&["--met", "2=second is proven"]);
        }
        args.extend_from_slice(&["--release-hold", release]);
        let why = refusal(&w.finish_by(&card, by, &args));
        assert_eq!(w.dump(), before, "a refusal changes nothing: {why}");
        assert_eq!(w.state_of(&card), "review");
        why
    };
    let call = |w: &World, by: &str, release: &str| -> String { call_with(w, by, release, true) };

    // REQ-2: only the leader word.
    let why = call(&w, "agent-martha", &format!("2={n2}"));
    assert!(why.contains("only the leader"), "{why}");
    // REQ-3: no such note, a note of another number, a note that is no decision of the user.
    let why = call(&w, "leader", "2=999999");
    assert!(why.contains("USER-DECISION"), "{why}");
    let why = call(&w, "leader", &format!("2={n1}"));
    assert!(why.contains("USER-DECISION"), "{why}");
    let why = call(&w, "leader", &format!("2={plain}"));
    assert!(why.contains("USER-DECISION"), "{why}");
    // REQ-4: criterion 1 has no hold.
    let why = call(&w, "leader", &format!("1={n1}"));
    assert!(why.contains("no standing verdict hold"), "{why}");
    // REQ-8 (C-1156): criterion 2 has no evidence in the call, so the call closes nothing; the
    // reviewer is alive and another PASS does not release a hold whose reviewer is alive.
    let why = call_with(&w, "leader", &format!("2={n2}"), false);
    assert!(why.contains("closes the card"), "{why}");
    w.verdict(&card, &w.tip, &w.head, S_V2, true, &[]);
    let why = call_with(&w, "leader", &format!("2={n2}"), false);
    assert!(why.contains("closes the card"), "{why}");

    // A reviewer that is gone, with no other PASS on the card.
    let second = w.card_named(&["first", "second"]);
    w.verdict(&second, &w.head, &w.base, S_V3, true, &[2]);
    w.land(&second, &w.head, &[]);
    w.register_gone("reviewer-three", S_V3);
    let n2b = w.note(
        &second,
        "decision-two-b",
        "USER-DECISION the hold on criterion 2 is released",
    );
    let before = w.dump();
    let why = refusal(&w.finish_by(
        &second,
        "leader",
        &[
            "--head",
            &w.head,
            "--met",
            "1=first is proven",
            "--release-hold",
            &format!("2={n2b}"),
        ],
    ));
    assert!(why.contains("closes the card"), "{why}");
    assert_eq!(w.dump(), before);
    assert_eq!(w.state_of(&second), "review");
    assert!(w.released(&second).0.is_empty());
}

/// AC-5 (REQ-6): the other reviewer's PASS is on a head git does not show to contain the held
/// one (an ancestor, then a commit the repository does not have): refused, ledger unchanged.
#[test]
fn refuses_when_git_cannot_show_containment() {
    let w = World::new();
    let card = w.card_named(&["first", "second"]);
    w.verdict(&card, &w.head, &w.base, S_V, true, &[2]);
    w.land(&card, &w.head, &[]);
    w.register_gone("reviewer-one", S_V);
    let note = w.note(
        &card,
        "decision-git",
        "USER-DECISION the hold on criterion 2 is released",
    );
    let note_arg = format!("2={note}");
    // The call gives no `--met 2` (C-1156: a `--met` of the same call is a Met proof of its own),
    // so only the ended-reviewer proof could release the hold; the call closes nothing.
    let attempt = |w: &World| -> String {
        let before = w.dump();
        let why = refusal(&w.finish_by(
            &card,
            "leader",
            &[
                "--head",
                &w.head,
                "--met",
                "1=first is proven",
                "--release-hold",
                &note_arg,
            ],
        ));
        assert_eq!(w.dump(), before, "a refusal changes nothing: {why}");
        assert_eq!(w.state_of(&card), "review");
        why
    };

    // The base commit is an ancestor of the held head, not a descendant.
    w.verdict(&card, &w.base, &w.base, S_V2, true, &[]);
    let why = attempt(&w);
    assert!(why.contains("closes the card"), "{why}");
    // A head that is no commit of this repository.
    let missing = "f".repeat(40);
    w.verdict(&card, &missing, &w.base, S_V3, true, &[]);
    let why = attempt(&w);
    assert!(why.contains("closes the card"), "{why}");
    assert!(w.released(&card).0.is_empty());
}

/// AC-6 (REQ-9, REQ-10): a call that closes nothing (criterion 2 has no `--met`, so only the
/// landing would be recorded) and a call that also gives `--withdraw` are refused before any
/// write.
#[test]
fn refuses_a_call_that_closes_nothing_and_a_withdraw_mix() {
    let w = World::new();
    let card = w.card_named(&["first", "second"]);
    w.verdict(&card, &w.head, &w.base, S_V, true, &[2]);
    w.land(&card, &w.head, &[(2, "the lane's evidence")]);
    let note = w.note(
        &card,
        "decision-six",
        "USER-DECISION the hold on criterion 2 and the drop of criterion 1",
    );
    let note_arg = format!("2={note}");
    let withdraw_arg = format!("1=USER-DECISION note {note} drops it");

    // Criterion 1 is open and no `--met` or `--withdraw` names it: the call closes nothing.
    let before = w.dump();
    let why = refusal(&w.finish_by(
        &card,
        "leader",
        &["--head", &w.head, "--release-hold", &note_arg],
    ));
    assert!(why.contains("closes the card"), "{why}");
    assert_eq!(w.dump(), before);

    // The two options in one call.
    let why = refusal(&w.finish_by(
        &card,
        "leader",
        &[
            "--head",
            &w.head,
            "--withdraw",
            &withdraw_arg,
            "--release-hold",
            &note_arg,
        ],
    ));
    assert!(why.contains("--withdraw"), "{why}");
    assert!(why.contains("--release-hold"), "{why}");
    assert_eq!(w.dump(), before);
    assert_eq!(w.state_of(&card), "review");
    assert!(w.released(&card).0.is_empty());
}

/// C-1156 (REQ-7, REQ-8): a review card whose reservation is gone (the lane released it) cannot
/// take `card criterion`, so the same call's `--met N=REF` is the Met proof: one call with a
/// USER-DECISION note closes it, and a held criterion with no evidence in the call is refused.
#[test]
fn closes_a_review_card_without_a_reservation_on_the_same_calls_met() {
    let w = World::new();
    let card = w.card_named(&["first", "second"]);
    w.verdict(&card, &w.head, &w.base, S_V, true, &[2]);
    w.land(&card, &w.head, &[]);
    // `card release` refuses a review card, so the reservation is ended the way the ledger of the
    // 2026-12-20 cases shows it: `released`, with the card still in `review`.
    {
        let conn = Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
        let n = conn
            .execute("UPDATE reservation SET status = 'released'", [])
            .unwrap();
        assert_eq!(n, 1);
    }
    assert_eq!(w.state_of(&card), "review");
    let note = w.note(
        &card,
        "decision-no-reservation",
        "USER-DECISION the hold on criterion 2 is released",
    );
    let note_arg = format!("2={note}");

    // No `--met` for the held criterion: refused, and the ledger is as it was.
    let before = w.dump();
    let why = refusal(&w.finish_by(
        &card,
        "leader",
        &[
            "--head",
            &w.head,
            "--met",
            "1=first is proven",
            "--release-hold",
            &note_arg,
        ],
    ));
    assert!(why.contains("closes the card"), "{why}");
    assert_eq!(w.dump(), before);

    // A note that is no USER-DECISION: refused with its `--met`, ledger unchanged.
    let plain = w.note(&card, "plain-no-reservation", "NOTE criterion 2 is fine");
    let before = w.dump();
    let why = refusal(&w.finish_by(
        &card,
        "leader",
        &[
            "--head",
            &w.head,
            "--met",
            "1=first is proven",
            "--met",
            "2=second is proven",
            "--release-hold",
            &format!("2={plain}"),
        ],
    ));
    assert!(why.contains("USER-DECISION"), "{why}");
    assert_eq!(w.dump(), before);
    assert_eq!(w.state_of(&card), "review");

    // One call with the evidence and the decision note closes the card.
    let done = result(&w.finish_by(
        &card,
        "leader",
        &[
            "--head",
            &w.head,
            "--met",
            "1=first is proven",
            "--met",
            "2=second is proven",
            "--release-hold",
            &note_arg,
        ],
    ));
    assert_eq!(done["closed"], json!(true), "{done}");
    assert_eq!(w.state_of(&card), "done");
    let (released, finishes) = w.released(&card);
    assert_eq!(finishes, 1);
    assert_eq!(released.len(), 1, "{released:?}");
    assert_eq!(released[0]["route"], json!("met"));
    assert_eq!(released[0]["note"], json!(note));
}
