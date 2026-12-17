//! Card roles (SPEC-20261122-card-roles): a card shows its authors, its auditor and its lander
//! from ledger rows, and an audit assignment never names an author. Every test runs on a temporary home and a temporary
//! repository; nothing here touches the real ledger.
//!
//! Sessions are made with the host's session variable, one per role: `S_A` took the card first,
//! `S_B` took it after `S_A` gave it back and sent it to review, `S_C` never held it.

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Output;

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const S_C: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_D: &str = "dddddddd-0000-4000-8000-00000000000d";
const S_E: &str = "eeeeeeee-0000-4000-8000-00000000000e";
const PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}";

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

struct World {
    home: TempHome,
    p: String,
    head: String,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        std::fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "a.txt"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let head = git(&project, &["rev-parse", "HEAD"]).trim().to_string();
        git(&project, &["branch", "integ"]);
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            head,
        };
        // `card assign` resolves its `--auditor` value through the clone's session registry
        // (SPEC-20261217-session-registry-cleanup REQ-6): every session these tests assign or
        // refuse registers as a live agent lane, authors included, so the refusals below are
        // the author ones and not the registry's.
        for (name, session) in [
            ("agent-a", S_A),
            ("agent-b", S_B),
            ("agent-c", S_C),
            ("agent-d", S_D),
            ("agent-e", S_E),
        ] {
            let out = w
                .home
                .command(&["session-register", &w.p, "--name", name, "--mode", "agent"])
                .env(SESSION_VAR, session)
                .stdin(std::process::Stdio::null())
                .output()
                .expect("run moai");
            let v: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(v["result"]["status"], json!("registered"), "{v}");
        }
        w
    }

    /// `moai card <args> --project <project>` as `session`, the profile written last.
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let cfg = moai_cli::state_root::path(Path::new(&self.p), "project.yaml");
        std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        std::fs::write(&cfg, PROFILE).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        let mut cmd = self.home.command(&all);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(std::process::Stdio::null());
        cmd.output().expect("run moai")
    }

    /// A card taken by `S_A` (generation 1), given back, taken by `S_B` (generation 2) and sent
    /// to review by `S_B`; returns its name.
    fn review_card(&self) -> String {
        let name = self.ready_card();
        result(&self.card(Some(S_A), &["take", &name]));
        result(&self.card(Some(S_A), &["release", &name, "--generation", "1"]));
        result(&self.card(Some(S_B), &["take", &name]));
        result(&self.card(Some(S_B), &["review", &name, "--generation", "2"]));
        name
    }

    /// A card in `ready`, not taken.
    fn ready_card(&self) -> String {
        let added = result(&self.card(
            None,
            &[
                "add", "--title", "fixture", "--kind", "task", "--scope", "apps/a/", "--ac",
                "fixture",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        name
    }

    /// An active card: taken by `S_A` and not sent to review.
    fn active_card(&self) -> String {
        let name = self.ready_card();
        result(&self.card(Some(S_A), &["take", &name]));
        name
    }

    fn assign(&self, by: &str, card: &str, auditor: &str) -> Output {
        self.card(None, &["assign", card, "--auditor", auditor, "--by", by])
    }

    /// An empty commit on the current branch with a `Moai-Session` trailer; its full id.
    fn commit_by(&self, trailer: &str) -> String {
        let project = Path::new(&self.p);
        let block = format!("Moai-Session: {trailer}");
        git(
            project,
            &[
                "commit",
                "--allow-empty",
                "-q",
                "-m",
                "a change",
                "-m",
                &block,
            ],
        );
        git(project, &["rev-parse", "HEAD"]).trim().to_string()
    }

    /// A READY note of the card that names `head` and `base`, written by SQL as the review leaves it.
    fn ready_note(&self, name: &str, base: &str, head: &str) {
        let n: i64 = name.trim_start_matches("C-").parse().unwrap();
        let w = ledger::open_write(self.home.path(), "demo").unwrap();
        w.conn()
            .execute(
                "INSERT INTO card_note (card_id, kind, author, origin, body, created_at) \
                 VALUES (?1, 'report', 'agent-1', 'local', ?2, 1000)",
                rusqlite::params![
                    n,
                    format!(
                        "LANE-READY-INTEGRATION {name} head={head}\nbase={base}\nchecks passed"
                    )
                ],
            )
            .unwrap();
    }

    /// Runs `f` on a read-only handle to the ledger.
    fn read<T>(&self, f: impl FnOnce(&Connection) -> T) -> T {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        f(l.conn())
    }

    fn count(&self, kind: &str) -> i64 {
        self.read(|c| {
            c.query_row("SELECT count(*) FROM event WHERE kind = ?1", [kind], |r| {
                r.get(0)
            })
            .unwrap()
        })
    }

    fn events(&self) -> i64 {
        self.read(|c| {
            c.query_row("SELECT count(*) FROM event", [], |r| r.get(0))
                .unwrap()
        })
    }

    fn payload_of_last(&self, kind: &str) -> (Value, String) {
        let (payload, actor): (String, String) = self.read(|c| {
            c.query_row(
                "SELECT payload, actor FROM event WHERE kind = ?1 ORDER BY event_id DESC LIMIT 1",
                [kind],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
        });
        (serde_json::from_str(&payload).unwrap(), actor)
    }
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
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// Asserts exit 1 and a failure envelope; returns the message.
fn refusal(out: &Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(1),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

// ---- roles_ -----------------------------------------------------------------------------------

/// AC-1: the roles of a card come from ledger rows: every session that held a generation is an
/// author, the assignment names the auditor and the landing row names the lander; a card with none
/// of these shows each role as absent.
#[test]
fn roles_are_read_from_reservations_the_assignment_and_the_landing() {
    let w = World::new();
    let bare = w.ready_card();
    let shown = result(&w.card(None, &["show", &bare]));
    assert_eq!(shown["roles"]["authors"], json!([]), "{shown}");
    assert_eq!(shown["roles"]["auditor"], Value::Null, "{shown}");
    assert_eq!(shown["roles"]["lander"], Value::Null, "{shown}");

    let name = w.review_card();
    let shown = result(&w.card(None, &["show", &name]));
    assert_eq!(shown["roles"]["authors"], json!([S_A, S_B]), "{shown}");
    assert_eq!(shown["roles"]["auditor"], Value::Null, "{shown}");

    result(&w.assign("leader", &name, S_C));
    result(&w.card(
        Some(S_B),
        &["landed", &name, "--head", &w.head, "--by", "leader"],
    ));
    let shown = result(&w.card(None, &["show", &name]));
    assert_eq!(shown["roles"]["authors"], json!([S_A, S_B]), "{shown}");
    assert_eq!(shown["roles"]["auditor"], json!(S_C), "{shown}");
    assert_eq!(shown["roles"]["lander"]["by"], json!("leader"), "{shown}");
    assert_eq!(shown["roles"]["lander"]["head"], json!(w.head), "{shown}");
}

// ---- assign_ ----------------------------------------------------------------------------------

/// AC-4: an assignment that names the holder of any generation refuses and writes nothing.
#[test]
fn assign_author_identities_are_refused() {
    let w = World::new();
    let name = w.review_card();
    let before = w.events();
    for who in [S_A, S_B] {
        let message = refusal(&w.assign("leader", &name, who));
        assert!(message.contains(who), "{message}");
        assert!(message.contains(&name), "{message}");
        assert_eq!(w.events(), before, "{who}: an event was written");
    }
    assert_eq!(w.count("card.audit_assigned"), 0);
}

/// AC-4 (REQ-4, card C-411): another spelling of an author, in upper case or with a `:<12hex>`
/// worktree suffix, is the same identity (`trailers::same_identity`), so it is refused as well,
/// and the ledger is unchanged. The card stays assignable to a session that never held it.
#[test]
fn assign_author_spellings_are_refused() {
    let w = World::new();
    let name = w.review_card();
    let before = w.events();
    let spellings = [
        S_A.to_uppercase(),
        format!("{S_B}:0123456789ab"),
        format!("{}:0123456789AB", S_A.to_uppercase()),
    ];
    for who in &spellings {
        let message = refusal(&w.assign("leader", &name, who));
        assert!(message.contains(who.as_str()), "{message}");
        assert!(message.contains(&name), "{message}");
        assert_eq!(w.events(), before, "{who}: an event was written");
    }
    assert_eq!(w.count("card.audit_assigned"), 0);
    result(&w.assign("leader", &name, S_C));
    assert_eq!(w.count("card.audit_assigned"), 1);
}

/// AC-7 (REQ-8, card C-411): a value that is not a session identity (a lane name, a word that is
/// too short, a bad worktree suffix) is refused with the value and the needed shape and writes
/// nothing, because no verdict writer can ever match it; a session id with a worktree suffix is
/// accepted.
#[test]
fn assign_identity_shapes_are_checked_with_a_reason() {
    let w = World::new();
    let name = w.review_card();
    let before = w.events();
    let bad = [
        "agent-4".to_string(),
        "lane-3".to_string(),
        "abc".to_string(),
        format!("{S_C}:xyz"),
        format!("{S_C}:0123456789a"),
    ];
    for who in &bad {
        let message = refusal(&w.assign("leader", &name, who));
        assert!(message.contains(who.as_str()), "{message}");
        assert!(message.contains("session"), "{message}");
        assert_eq!(w.events(), before, "{who}: an event was written");
    }
    assert_eq!(w.count("card.audit_assigned"), 0);

    let with_key = format!("{S_C}:0123456789ab");
    result(&w.assign("leader", &name, &with_key));
    assert_eq!(w.count("card.audit_assigned"), 1);
    let (payload, _actor) = w.payload_of_last("card.audit_assigned");
    assert_eq!(payload["auditor"], json!(with_key), "{payload}");
}

/// AC-8 (REQ-9, card C-415): the help of `card assign` names the refusal of another spelling of an
/// author, the refusal of a lane name, and the shape of a session identity.
#[test]
fn assign_help_states_the_refusals_and_the_shape() {
    let w = World::new();
    let out = w
        .home
        .command(&["card", "assign", "--help"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run moai");
    assert_eq!(out.status.code(), Some(0));
    // clap wraps the help at 100 columns; compare the words, not the line breaks.
    let help = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(help.starts_with("Writes the ledger."), "{help}");
    for needle in [
        "ASCII case",
        ":<12hex>",
        "lane name",
        "agent-4",
        "hex digits and dashes, 8 to 64 characters",
    ] {
        assert!(help.contains(needle), "help lacks `{needle}`: {help}");
    }
}

/// AC-9 (REQ-10, card C-415): an empty value, a value with whitespace and a value over 100
/// characters are refused with the shape a session identity has, and nothing is written.
#[test]
fn assign_value_refusals_state_the_needed_shape() {
    let w = World::new();
    let name = w.review_card();
    let before = w.events();
    let long = "a".repeat(101);
    for who in ["", " ", "two words", "tab\tinside", long.as_str()] {
        let message = refusal(&w.assign("leader", &name, who));
        assert!(message.contains("session id"), "{who:?}: {message}");
        assert!(message.contains("12 hex digits"), "{who:?}: {message}");
        assert_eq!(w.events(), before, "{who:?}: an event was written");
    }
    assert_eq!(w.count("card.audit_assigned"), 0);
}

/// AC-5: the leader's assignment of a session that never held the card writes one row with the
/// auditor and the caller; another caller word and a card that is not in review each refuse
/// before any write.
#[test]
fn assign_rows_hold_the_auditor_and_the_caller_and_only_the_leader_writes_them() {
    let w = World::new();
    let name = w.review_card();
    let active = w.active_card();
    let before = w.events();
    refusal(&w.assign("agent-1", &name, S_C));
    assert_eq!(w.events(), before, "a refused caller word wrote an event");
    refusal(&w.assign("leader", &active, S_C));
    assert_eq!(w.events(), before, "a card not in review took a row");
    assert_eq!(w.count("card.audit_assigned"), 0);

    result(&w.assign("leader", &name, S_C));
    assert_eq!(w.count("card.audit_assigned"), 1);
    let (payload, _actor) = w.payload_of_last("card.audit_assigned");
    assert_eq!(payload["auditor"], json!(S_C), "{payload}");
    assert_eq!(payload["by"], json!("leader"), "{payload}");
}

// ---- assign_ and the commit authors of the review range (SPEC-20261209-auditor-auto-assign) ----

/// AC-6 (REQ-6): `card assign` of a session that wrote a commit of the READY range (a trailer with a
/// worktree key, a bare one, another spelling of either) is refused with `commit_author` and writes
/// nothing; of a free non-author it writes one event as before.
#[test]
fn ac6_assign_of_a_commit_author_is_refused_and_a_free_non_author_is_assigned() {
    let w = World::new();
    let name = w.review_card();
    let keyed = w.commit_by(&format!("{S_C}:0123456789ab"));
    let head = w.commit_by(S_D);
    w.ready_note(&name, &w.head, &head);
    let before = w.events();
    for who in [
        S_C.to_string(),
        format!("{S_C}:0123456789ab"),
        S_D.to_string(),
        S_D.to_uppercase(),
        format!("{S_D}:ba9876543210"),
    ] {
        let message = refusal(&w.assign("leader", &name, &who));
        assert!(message.contains("commit_author"), "{who}: {message}");
        assert!(message.contains(&name), "{who}: {message}");
        assert!(message.contains(&who), "{who}: {message}");
        assert_eq!(w.events(), before, "{who}: an event was written");
    }
    assert_eq!(w.count("card.audit_assigned"), 0);
    assert_ne!(keyed, head);

    let written = result(&w.assign("leader", &name, S_E));
    assert_eq!(written["written"], json!(true), "{written}");
    assert!(written.get("warnings").is_none(), "{written}");
    assert_eq!(w.count("card.audit_assigned"), 1);
    let (payload, _actor) = w.payload_of_last("card.audit_assigned");
    assert_eq!(payload["auditor"], json!(S_E), "{payload}");
}

/// AC-6 (REQ-2, REQ-6): a session the card was offered to is refused as an author although it
/// never accepted and no reservation row names it (an offer is an event only).
#[test]
fn ac6_assign_of_a_session_the_card_was_offered_to_is_refused_as_author() {
    let w = World::new();
    let name = w.review_card();
    let head = w.commit_by(S_D);
    w.ready_note(&name, &w.head, &head);
    let id: i64 = name.trim_start_matches("C-").parse().unwrap();
    {
        let l = ledger::open_write(w.home.path(), "demo").unwrap();
        l.conn()
            .execute(
                "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                 VALUES ('test-offer-1', 400, ?1, ?2, 'card.offer', ?3)",
                rusqlite::params![S_D, id, json!({"holder": S_D, "to": S_E}).to_string()],
            )
            .unwrap();
    }
    let before = w.events();
    for who in [
        S_E.to_string(),
        S_E.to_uppercase(),
        format!("{S_E}:ba9876543210"),
    ] {
        let message = refusal(&w.assign("leader", &name, &who));
        assert!(message.contains("offered"), "{who}: {message}");
        assert!(message.contains("author"), "{who}: {message}");
        assert_eq!(w.events(), before, "{who}: an event was written");
    }
    assert_eq!(w.count("card.audit_assigned"), 0);
}

/// AC-6 (REQ-6): a commit that is outside the READY range (before its base) does not make its
/// author a refused auditor.
#[test]
fn ac6_a_commit_before_the_base_does_not_exclude_its_author() {
    let w = World::new();
    let name = w.review_card();
    let early = w.commit_by(S_C);
    let head = w.commit_by(S_D);
    w.ready_note(&name, &early, &head);
    result(&w.assign("leader", &name, S_C));
    assert_eq!(w.count("card.audit_assigned"), 1);
    let before = w.events();
    let message = refusal(&w.assign("leader", &name, S_D));
    assert!(message.contains("commit_author"), "{message}");
    assert_eq!(w.events(), before);
}

/// AC-6 (REQ-6): a READY range whose commit authors cannot be read (a base that is no commit) does
/// not refuse the assignment; the answer carries one warning that the authors were not checked.
#[test]
fn ac6_an_unreadable_range_warns_and_does_not_refuse() {
    let w = World::new();
    let name = w.review_card();
    let head = w.commit_by(S_D);
    w.ready_note(&name, "ffffffffffffffffffffffffffffffffffffffff", &head);
    let written = result(&w.assign("leader", &name, S_D));
    assert_eq!(written["written"], json!(true), "{written}");
    let warnings = written["warnings"].as_array().expect("a warnings list");
    assert_eq!(warnings.len(), 1, "{written}");
    assert!(
        warnings[0].as_str().unwrap().contains("not checked"),
        "{written}"
    );
    assert_eq!(w.count("card.audit_assigned"), 1);
}
