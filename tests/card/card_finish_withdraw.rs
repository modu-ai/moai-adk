//! `card finish --withdraw N=REASON` (SPEC-20261216-finish-withdraw-criteria): the leader
//! withdraws open criteria of a proven-landed card with an approved decision reason and closes
//! it in the same close. The reason names, by number, a `USER-DECISION ` note of the card; only
//! `--by leader` is accepted; only a card that changes the repository whose landing git proves
//! inside the integration tip. Every refusal leaves every ledger table as it was.
//!
//! The calls run through the library entry
//! [`moai_cli::card::finish::finish_with_withdrawals`] against a temporary HOME and a temporary
//! git repository; the CLI wiring of the option is the ops layer's. The setup commands run
//! through the CLI, so no ledger row is written by hand except the verdict event, whose writer
//! the tests' caller is not (the fixture `card_finish_cli` uses).
#![cfg(unix)]

use crate::common;

use common::home::TempHome;
use moai_cli::card::finish::{self, FinishRequest};
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

/// The session that authored the fixture commit (the `Moai-Session` trailer).
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
/// The leader session that closes the card: no author and no reviewer.
const S_L: &str = "cccccccc-0000-4000-8000-00000000000c";
/// The independent reviewer whose PASS closes a landed code card: no author, no holder and no
/// caller of these tests.
const S_V: &str = "dddddddd-0000-4000-8000-00000000000d";
/// The worktree key of the `Moai-Session` trailer the fixture commits carry.
const WORKTREE_KEY: &str = "0123456789ab";
/// The session variable the commands run with.
const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";

/// The profile of an m-flow project whose integration branch is `integ`.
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

/// A commit with the tree of `parent`, the paragraphs as its message and `parent` as its only
/// parent; `branch` is moved to it without a checkout, so the working tree never changes.
fn commit_on(project: &Path, branch: &str, parent: &str, paragraphs: &[&str]) -> String {
    let tree = git(project, &["rev-parse", &format!("{parent}^{{tree}}")]);
    let mut args = vec!["commit-tree", tree.as_str(), "-p", parent];
    for paragraph in paragraphs {
        args.push("-m");
        args.push(paragraph);
    }
    let sha = git(project, &args);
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
/// project. The repository has `main` at `head` (the card's commit), `integ` one commit ahead of
/// `head` (`tip`), and `scratch` with one commit outside `integ` (`orphan`).
struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    head: String,
    orphan: String,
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
        // The tip one commit ahead of `head`, so the landing is provably inside the branch; the
        // commit must exist, the test reads no field for it.
        let _tip = commit_on(&project, "integ", &head, &["integration moved on"]);
        let orphan = commit_on(&project, "scratch", &head, &["not integrated"]);
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            head,
            orphan,
        };
        // `--by leader` is accepted only from the session of the registry's live leader entry
        // (SPEC-20261217-session-registry-cleanup REQ-1); every close of these tests is the
        // leader's, so `S_L` registers as the project's leader before the first call.
        let v = result(&w.run(
            Some(S_L),
            &[
                "session-register",
                &w.p,
                "--name",
                "leader-demo",
                "--mode",
                "leader",
            ],
        ));
        assert_eq!(v["status"], json!("registered"), "{v}");
        w
    }

    /// The profile `finish` proves its landing against (some card commands rewrite the file).
    fn write_profile(&self) {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, MFLOW_PROFILE).unwrap();
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null())
            .current_dir(&self.project)
            .output()
            .expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all)
    }

    /// A ready card of `kind` with one write scope and one open criterion per text; returns
    /// its name.
    fn card_named(&self, kind: &str, scope: &str, criteria: &[&str]) -> String {
        let mut args = vec![
            "add",
            "--title",
            "fixture card",
            "--kind",
            kind,
            "--scope",
            scope,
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

    /// An independent PASS of `head` with a green receipt, written by hand: the close's verdict
    /// step reads it, and no command of this fixture writes one (the reviewer is no author,
    /// holder or caller).
    fn pass_of(&self, card: i64, head: &str) {
        self.pass_holding(card, head, &[]);
    }

    /// [`World::pass_of`] whose PASS holds the criteria `open` open (the `open` list of the
    /// verdict payload the close's hold rule reads).
    fn pass_holding(&self, card: i64, head: &str, open: &[i64]) {
        let base = git(&self.project, &["rev-parse", &format!("{head}^")]);
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        let mut payload = json!({
            "head": head, "base": base, "verdict": "pass", "tier": 1,
            "evidence": "the fixture's evidence",
            "receipt": {"head": head, "steps": [{"name": "test", "exit": 0}]},
            "reviewer": S_V,
        });
        if !open.is_empty() {
            payload["open"] = json!(open);
        }
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.verdict', ?4)",
            rusqlite::params![
                format!("test-verdict-{rows}"),
                S_V,
                card,
                payload.to_string()
            ],
        )
        .unwrap();
    }

    /// `S_A` takes the card, sends it to review and records `head` as landed: a review card with
    /// a live reservation and a landing event, the shape the withdraw close serves.
    fn land(&self, card: &str, head: &str) {
        let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
        self.pass_of(id, head);
        self.land_unreviewed(card, head);
    }

    /// [`World::land`] with no verdict written: the landing the close's verdict step must
    /// refuse in `Enforce` mode.
    fn land_unreviewed(&self, card: &str, head: &str) {
        result(&self.card(Some(S_A), &["take", card]));
        result(&self.card(Some(S_A), &["review", card, "--generation", "1"]));
        result(&self.card(
            Some(S_A),
            &["landed", card, "--head", head, "--by", "leader"],
        ));
    }

    /// A note of `kind` with the body `text`, written by `session` through the CLI.
    fn note(&self, card: &str, session: &str, kind: &str, text: &str) -> Output {
        let mut child = self
            .home
            .command(&[
                "card",
                "note",
                card,
                "--kind",
                kind,
                "--by",
                "agent",
                "--project",
                &self.p,
            ])
            .env(SESSION_VAR, session)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run moai");
        common::feed_stdin(&mut child, text.as_bytes());
        child.wait_with_output().unwrap()
    }

    /// A `USER-DECISION ` note on the card, written through the CLI; returns its `note_id`.
    fn user_decision_note(&self, card: &str, tail: &str) -> i64 {
        let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
        let text = format!("USER-DECISION {tail}");
        let mut child = self
            .home
            .command(&[
                "card",
                "note",
                card,
                "--kind",
                "decision",
                "--ref",
                "decision",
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
                "SELECT note_id FROM card_note WHERE card_id = ?1 AND kind = 'decision' \
                 ORDER BY note_id DESC LIMIT 1",
                [id],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// `card finish` through the library, with the parsed `--withdraw` entries: the profile is
    /// written first, the way the CLI writes it before every call.
    fn finish(
        &self,
        card: &str,
        session: Option<&str>,
        by: &str,
        head: Option<&str>,
        met: &[&str],
        withdraw: &[(i64, String)],
    ) -> std::result::Result<Value, String> {
        self.write_profile();
        let met: Vec<String> = met.iter().map(|s| s.to_string()).collect();
        finish::finish_with_withdrawals(
            &self.project,
            self.home.path(),
            card,
            &FinishRequest {
                session,
                head,
                met: &met,
                evidence_report: None,
                evidence_note: None,
                generation: None,
                by,
            },
            withdraw,
        )
    }

    fn count(&self, sql: &str) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn text(&self, sql: &str) -> Option<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn().query_row(sql, [], |r| r.get(0)).ok()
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

/// The card every test works on: a fix card with three open criteria whose head landed inside
/// `integ` and whose review reservation is live, with one `USER-DECISION` note on it. Returns
/// the name, the card id and the note id.
fn landed_card(w: &World) -> (String, i64, i64) {
    let card = w.card_named("fix", "src/", &["first", "second", "third"]);
    let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
    w.land(&card, &w.head);
    let note = w.user_decision_note(&card, "the user dropped criterion 2 (decision log row 372)");
    (card, id, note)
}

/// AC-1 (REQ-2, REQ-3, REQ-4): a reason that names no `USER-DECISION` note of the card, a call
/// on a card with no recorded landing, a call that is not `--by leader` and a call on a research
/// card are all refused.
#[test]
fn refusals() {
    let w = World::new();
    let (card, id, note) = landed_card(&w);

    // The parse itself: an entry without `=` is a shape refusal.
    let err = finish::parse_withdraw(&["2 no equals sign".to_string()]).unwrap_err();
    assert!(err.contains("--withdraw takes N=REASON"), "{err}");

    // REQ-2: the reason names no number at all.
    let err = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &["1=card review note", "3=card review note"],
            &[(2, "the approved decision replaces it".to_string())],
        )
        .unwrap_err();
    assert!(err.contains("names no USER-DECISION note"), "{err}");

    // REQ-2: the reason names a number that is no `USER-DECISION` note of this card.
    let err = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &["1=card review note", "3=card review note"],
            &[(
                2,
                "USER-DECISION note 999999: the approved decision replaces it".to_string(),
            )],
        )
        .unwrap_err();
    assert!(err.contains("names no USER-DECISION note"), "{err}");

    // REQ-4: only the leader word withdraws.
    let err = w
        .finish(
            &card,
            Some(S_L),
            "agent-martha",
            None,
            &["1=card review note", "3=card review note"],
            &[(
                2,
                format!("USER-DECISION note {note}: the approved decision replaces it"),
            )],
        )
        .unwrap_err();
    assert!(err.contains("only the leader withdraws"), "{err}");

    // REQ-3: a card with no recorded landing.
    let other = w.card_named("fix", "src/", &["only"]);
    let err = w
        .finish(
            &other,
            Some(S_L),
            "leader",
            None,
            &[],
            &[(
                1,
                format!("USER-DECISION note {note}: the approved decision replaces it"),
            )],
        )
        .unwrap_err();
    assert!(err.contains("no landing is recorded"), "{err}");

    // REQ-3: a head outside the integration tip.
    let err = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            Some(&w.orphan),
            &["1=card review note", "3=card review note"],
            &[(
                2,
                format!("USER-DECISION note {note}: the approved decision replaces it"),
            )],
        )
        .unwrap_err();
    assert!(
        err.contains("is not contained in the integration branch"),
        "{err}"
    );

    // REQ-1: a research card takes no withdraw.
    let research = w.card_named("research", "study/", &["only"]);
    let err = w
        .finish(
            &research,
            Some(S_L),
            "leader",
            None,
            &[],
            &[(
                1,
                format!("USER-DECISION note {note}: the approved decision replaces it"),
            )],
        )
        .unwrap_err();
    assert!(
        err.contains("--withdraw is for a card that changes the repository"),
        "{err}"
    );

    assert_eq!(
        w.text(&format!("SELECT state FROM card WHERE card_id = {id}")),
        Some("review".to_string()),
        "the refused calls closed nothing"
    );
}

/// AC-2 (REQ-1, REQ-5): with a `USER-DECISION` note on the card and a proven landed head, the
/// named criterion is withdrawn with the reason, the others are met and the card closes.
#[test]
fn withdraws_and_closes() {
    let w = World::new();
    let (card, id, note) = landed_card(&w);
    let reason = format!("USER-DECISION note {note}: the approved decision replaces it");

    let done = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &["1=card review note", "3=card review note"],
            &[(2, reason.clone())],
        )
        .unwrap();
    assert_eq!(done["closed"], json!(true), "{done}");
    assert_eq!(done["state"], json!("done"), "{done}");
    assert_eq!(
        done["withdrawn"],
        json!([{"seq": 2, "reason": reason}]),
        "{done}"
    );

    assert_eq!(
        w.text(&format!(
            "SELECT status FROM card_ac WHERE card_id = {id} AND seq = 2"
        )),
        Some("withdrawn".to_string()),
    );
    assert_eq!(
        w.text(&format!(
            "SELECT withdrawn_reason FROM card_ac WHERE card_id = {id} AND seq = 2"
        )),
        Some(reason),
    );
    for seq in [1, 3] {
        assert_eq!(
            w.text(&format!(
                "SELECT status FROM card_ac WHERE card_id = {id} AND seq = {seq}"
            )),
            Some("met".to_string()),
            "criterion {seq}"
        );
    }
    assert_eq!(
        w.text(&format!("SELECT state FROM card WHERE card_id = {id}")),
        Some("done".to_string()),
    );
    assert_eq!(
        w.count(&format!(
            "SELECT count(*) FROM reservation WHERE card_id = {id} AND status = 'released'"
        )),
        1,
        "the review reservation of the card was released",
    );
}

/// AC-3 (REQ-6): after a refused call the ledger holds every table as it was.
#[test]
fn refusal_writes_nothing() {
    let w = World::new();
    let (card, _id, _note) = landed_card(&w);
    let before = w.dump();

    let err = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &["1=card review note", "3=card review note"],
            &[(2, "no note number in this reason".to_string())],
        )
        .unwrap_err();
    assert!(err.contains("names no USER-DECISION note"), "{err}");
    assert_eq!(w.dump(), before, "a refused call wrote nothing");
}

/// AC-1 (REQ-3, SPEC Risks): a withdraw close passes the same `Enforce` verdict step a `--met`
/// close does. A landed head with no independent PASS is refused, and the refusal writes nothing.
#[test]
fn withdraw_close_reads_the_enforce_verdict_step() {
    let w = World::new();
    let card = w.card_named("fix", "src/", &["first", "second", "third"]);
    let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
    w.land_unreviewed(&card, &w.head);
    let note = w.user_decision_note(&card, "the user dropped criterion 2 (decision log row 372)");
    let before = w.dump();

    let err = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &["1=card review note", "3=card review note"],
            &[(
                2,
                format!("USER-DECISION note {note}: the approved decision replaces it"),
            )],
        )
        .unwrap_err();
    assert!(err.contains("no_verdict"), "{err}");
    assert!(err.contains("nothing was changed"), "{err}");
    assert_eq!(w.dump(), before, "a refused call wrote nothing");
    assert_eq!(
        w.text(&format!("SELECT state FROM card WHERE card_id = {id}")),
        Some("review".to_string()),
    );
}

/// AC-2 (REQ-7): a criterion that a reviewer's PASS holds open is not withdrawn: the close is
/// refused with `finish_held` before any write, the hold rule a `--met` close obeys.
#[test]
fn a_verdict_hold_refuses_the_withdraw_close() {
    let w = World::new();
    let card = w.card_named("fix", "src/", &["first", "second", "third"]);
    let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
    w.pass_holding(id, &w.head, &[2]);
    w.land_unreviewed(&card, &w.head);
    let note = w.user_decision_note(&card, "the user dropped criterion 2 (decision log row 372)");
    let before = w.dump();

    let err = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &["1=card review note", "3=card review note"],
            &[(
                2,
                format!("USER-DECISION note {note}: the approved decision replaces it"),
            )],
        )
        .unwrap_err();
    assert!(err.contains("finish_held"), "{err}");
    assert!(err.contains("criterion 2 held by reviewer"), "{err}");
    assert_eq!(w.dump(), before, "a refused call wrote nothing");
    assert_eq!(
        w.text(&format!(
            "SELECT status FROM card_ac WHERE card_id = {id} AND seq = 2"
        )),
        Some("open".to_string()),
    );
}

/// The `--withdraw` reason that names the notes `notes`.
fn reason_naming(notes: &[i64]) -> String {
    let named: Vec<String> = notes
        .iter()
        .map(|n| format!("USER-DECISION note {n}"))
        .collect();
    format!("{}: the user dropped it", named.join(", "))
}

/// AC-3 of SPEC-20261226-landed-card-close (REQ-3, REQ-5): a `withdraw-criteria:` line of a
/// named decision note releases the hold of the criterion it lists, in the closing call, and
/// records it.
#[test]
fn a_marked_decision_note_releases_the_hold_it_withdraws() {
    let w = World::new();
    let card = w.card_named("fix", "src/", &["first", "second", "third"]);
    let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
    w.pass_holding(id, &w.head, &[2]);
    w.land_unreviewed(&card, &w.head);
    let note = w.user_decision_note(&card, "the user dropped it\nwithdraw-criteria: 2");

    let done = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &["1=card review note", "3=card review note"],
            &[(2, reason_naming(&[note]))],
        )
        .unwrap();
    assert_eq!(done["closed"], json!(true), "{done}");
    assert_eq!(
        w.text(&format!(
            "SELECT status FROM card_ac WHERE card_id = {id} AND seq = 2"
        )),
        Some("withdrawn".to_string()),
    );
    assert_eq!(
        w.text(
            "SELECT json_extract(payload, '$.route') || ' ' || json_extract(payload, '$.note') \
             FROM event WHERE kind = 'card.hold_released'"
        ),
        Some(format!("withdrawn {note}")),
    );
}

/// AC-4 (REQ-4, REQ-7): only the marker line of a decision note of this card releases a hold.
/// A criterion number in prose or in a date, a line that lists another number, a malformed line,
/// a plain note and a note of another card all leave the hold, and nothing is written.
#[test]
fn only_a_marker_line_releases_a_hold() {
    let w = World::new();
    let card = w.card_named("fix", "src/", &["first", "second", "third"]);
    let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
    w.pass_holding(id, &w.head, &[2, 3]);
    w.land_unreviewed(&card, &w.head);
    let other = w.card_named("fix", "docs/", &["other"]);
    // Several notes on one card, so none takes the `--ref` of `user_decision_note`.
    let noted = |card: &str, text: &str| -> i64 {
        result(&w.note(card, S_L, "decision", text));
        w.count("SELECT max(note_id) FROM card_note")
    };
    let prose = noted(&card, "USER-DECISION the user dropped criterion 2");
    let dated = noted(&card, "USER-DECISION keep 3, it stays (2026-12-02)");
    let another = noted(&card, "USER-DECISION drop it\nwithdraw-criteria: 1");
    let malformed = noted(
        &card,
        "USER-DECISION drop it\nwithdraw-criteria: 2 and more",
    );
    let foreign = noted(&other, "USER-DECISION drop it\nwithdraw-criteria: 2");
    let plain = noted(&card, "quoted\nwithdraw-criteria: 2");
    let marked = noted(&card, "USER-DECISION drop it\nwithdraw-criteria: 2");
    // A note `card import` brought in never passed the leader's gate of `card note`.
    Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap())
        .unwrap()
        .execute(
            "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
             VALUES (?1, 'decision', 'someone', 'import', ?2, unixepoch())",
            rusqlite::params![id, "USER-DECISION imported\nwithdraw-criteria: 2"],
        )
        .unwrap();
    let imported = w.count("SELECT max(note_id) FROM card_note");

    let refused = |notes: &[i64], withdraw: i64, met: &[&str]| {
        let before = w.dump();
        let err = w
            .finish(
                &card,
                Some(S_L),
                "leader",
                None,
                met,
                &[(withdraw, reason_naming(notes))],
            )
            .unwrap_err();
        assert!(err.contains("finish_held"), "{notes:?}: {err}");
        assert_eq!(w.dump(), before, "{notes:?}: a refused call wrote nothing");
        err
    };
    let both = ["1=card review note", "3=card review note"];
    for notes in [
        vec![prose],
        vec![dated],
        vec![another],
        vec![malformed],
        vec![prose, foreign],
        vec![prose, plain],
        vec![imported],
    ] {
        // Criterion 3 stays held and would refuse the call by itself, so each case names 2.
        let err = refused(&notes, 2, &both);
        assert!(
            err.contains("criterion 2 held by reviewer"),
            "{notes:?}: {err}"
        );
    }
    // The marked note releases the criterion it lists and no other: 3 stays held.
    let err = refused(&[marked], 2, &both);
    assert!(err.contains("criterion 3 held by reviewer"), "{err}");
    assert!(!err.contains("criterion 2 held by reviewer"), "{err}");
}

/// AC-5 (REQ-6): a session that is not the live leader writes no `withdraw-criteria:` line.
#[test]
fn a_marker_line_is_written_by_the_leader_only() {
    let w = World::new();
    let (card, _, _) = landed_card(&w);
    let before = w.dump();
    let out = w.note(
        &card,
        S_A,
        "report",
        "USER-DECISION quoted\n  withdraw-criteria: 2",
    );
    assert_eq!(out.status.code(), Some(1));
    let message = envelope(&out)["error"]["message"].to_string();
    assert!(message.contains("withdraw-criteria"), "{message}");
    assert_eq!(w.dump(), before, "a refused note wrote nothing");
}

/// AC-8 of SPEC-20261226-landed-card-close revision 2 (REQ-3, REQ-4, REQ-8): a marked note the
/// ledger has no leader-check record of, as one written before the revision, releases nothing; a
/// new note the leader writes with `card note` does.
#[test]
fn a_marker_note_without_the_leader_record_releases_nothing() {
    let w = World::new();
    let card = w.card_named("fix", "src/", &["first", "second", "third"]);
    let id = card.trim_start_matches("C-").parse::<i64>().unwrap();
    w.pass_holding(id, &w.head, &[2]);
    w.land_unreviewed(&card, &w.head);
    Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap())
        .unwrap()
        .execute(
            "INSERT INTO card_note (card_id, kind, author, body, ref, created_at) \
             VALUES (?1, 'decision', 'leader', ?2, 'old-marker', unixepoch())",
            rusqlite::params![id, "USER-DECISION drop it\nwithdraw-criteria: 2"],
        )
        .unwrap();
    let old = w.count("SELECT max(note_id) FROM card_note");
    // `card note` wrote such a note with its event, and the event recorded no leader check.
    Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap())
        .unwrap()
        .execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES ('old-marker', unixepoch(), 'leader', ?1, 'card.note', \
                     json_object('note_id', ?2))",
            rusqlite::params![id, old],
        )
        .unwrap();
    let met = ["1=card review note", "3=card review note"];

    let before = w.dump();
    let err = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &met,
            &[(2, reason_naming(&[old]))],
        )
        .unwrap_err();
    assert!(err.contains("finish_held"), "{err}");
    assert!(err.contains("write a new one"), "{err}");
    assert_eq!(w.dump(), before, "a refused call wrote nothing");

    result(&w.note(
        &card,
        S_L,
        "decision",
        "USER-DECISION drop it\nwithdraw-criteria: 2",
    ));
    let new = w.count("SELECT max(note_id) FROM card_note");
    let done = w
        .finish(
            &card,
            Some(S_L),
            "leader",
            None,
            &met,
            &[(2, reason_naming(&[new]))],
        )
        .unwrap();
    assert_eq!(done["closed"], json!(true), "{done}");
}
