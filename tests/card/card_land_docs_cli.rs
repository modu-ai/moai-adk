//! `moai card land` and `card land-batch` and the Docs check (SPEC-20261128-docs-capture REQ-9 to
//! REQ-12): a landing that brings code of a SPEC created on or after 2026-11-29 wants a `## Docs`
//! section and the inbox file `docs-inbox` writes. `work_flow.docs_gate` is `observe` (also when
//! absent), which reports `docs_would_refuse`, or `enforce`, which refuses before the first write.
//!
//! Every test runs on a temporary home, a temporary ledger and a temporary repository whose
//! integration branch is `integ`; lane commits are made with `commit-tree`, so the working tree
//! holds only the SPEC files the commands read. Nothing here touches the real ledger.

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use moai_cli::spec_doc::SPECS_DIR;
#[cfg(unix)]
use rusqlite::Connection;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
#[cfg(unix)]
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";

const NEW: &str = "2026-11-29";
const OLD: &str = "2026-11-28";
const ID: &str = "SPEC-20261129-login";
#[cfg(unix)]
const OTHER: &str = "SPEC-20261129-logout";
const TEXT: &str = "A valid password logs in again.\n\nExample: sign in with your usual password.";

const BODY: &str = "## Requirements\n\n- REQ-1: When a user sends a valid password, the server \
     shall accept the login.\n- REQ-2 (REQ-1): IF the password check fails, THEN the server shall \
     refuse the login.\n\n## Acceptance\n\n- AC-1 (REQ-1, REQ-2): A valid password logs in · \
     verify: `cargo test --test login`\n\n## Result\n\n- AC-1 (REQ-1, REQ-2): met · evidence: the \
     fixture test\n\n## Scope\n\n- write: `src/login.rs`\n\n## Plan\n\n1. Fix \
     the comparison.\n";

fn spec_path(id: &str) -> String {
    format!("{SPECS_DIR}/{id}/spec.md")
}

fn inbox_path(id: &str) -> String {
    format!("docs/guide/_inbox/{id}.md")
}

fn spec_text(id: &str, created: &str, docs: Option<&str>) -> String {
    let docs = docs.map_or(String::new(), |d| format!("## Docs\n\n{d}\n\n"));
    format!(
        "---\nid: {id}\ntitle: \"Fix login\"\nstatus: draft\nrevision: 1\ncreated: {created}\n---\n\n\
         # Fix login\n\n## Intent\n\nLogins fail.\n\n{docs}{BODY}"
    )
}

fn profile(docs_gate: Option<&str>) -> Vec<u8> {
    let mut work_flow = json!({"flow": "m-flow", "integration_branch": "integ"});
    if let Some(word) = docs_gate {
        work_flow["docs_gate"] = json!(word);
    }
    json!({
        "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
        "development_methods": ["sdd"], "hosts": ["claude"], "work_flow": work_flow
    })
    .to_string()
    .into_bytes()
}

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

/// One change of a lane commit.
enum Change<'a> {
    File(&'a str, &'a str),
    /// A symbolic link entry whose target is the text.
    Link(&'a str, &'a str),
    Remove(&'a str),
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    profile: RefCell<Vec<u8>>,
    #[cfg(unix)]
    scripts: tempfile::TempDir,
}

impl World {
    /// A repository whose first commit holds `a.txt` and `src/old.rs`; `integ` points at it. The
    /// profile has no `docs_gate` until [`World::gate`] is called, so the card setup never reads it.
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
        fs::create_dir_all(project.join("src")).unwrap();
        fs::write(
            project.join("src/old.rs"),
            "pub fn kept_by_the_fixture() {}\n",
        )
        .unwrap();
        git(&project, &["add", "a.txt", "src/old.rs"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            profile: RefCell::new(profile(None)),
            #[cfg(unix)]
            scripts: tempfile::tempdir().unwrap(),
        }
    }

    fn gate(&self, docs_gate: Option<&str>) {
        *self.profile.borrow_mut() = profile(docs_gate);
    }

    fn run(&self, session: Option<&str>, args: &[&str], check: Option<&Path>) -> Output {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, &*self.profile.borrow()).unwrap();
        let mut cmd: Command = self.home.command(args);
        if let Some(program) = check {
            cmd.env("MOAI_TEST_LAND_BATCH_CHECK", program);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all, None)
    }

    /// Writes the SPEC into the working tree, where `card spec` and `docs-inbox` read it.
    fn write_spec(&self, id: &str, text: &str) {
        let path = self.project.join(spec_path(id));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// What `moai docs-inbox <id>` writes for the SPEC in the working tree.
    fn inbox(&self, id: &str) -> String {
        result(&self.run(None, &["docs-inbox", id, "--project", &self.p], None));
        fs::read_to_string(self.project.join(inbox_path(id))).unwrap()
    }

    /// A task card with one open criterion, linked to `spec`, taken by `S_A` and sent to review.
    fn review_card(&self, scope: &str, spec: Option<&str>) -> String {
        let added = result(&self.card(
            None,
            &[
                "add",
                "--title",
                "fixture card",
                "--kind",
                "task",
                "--scope",
                scope,
                "--ac",
                "one",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        if let Some(id) = spec {
            result(&self.card(Some(S_LEAD), &["spec", &name, id]));
        }
        result(&self.card(None, &["ready", &name]));
        result(&self.card(Some(S_A), &["take", &name]));
        result(&self.card(Some(S_A), &["review", &name, "--generation", "1"]));
        name
    }

    /// A lane commit on `parent` with `changes`; no ref moves.
    fn commit_on(&self, parent: &str, changes: &[Change<'_>]) -> String {
        let index = self.project.join(".git/fixture-index");
        let with_index = |args: &[&str]| {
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
        let blob_file = self.project.join("fixture-blob.tmp");
        for change in changes {
            let (mode, path, content) = match change {
                Change::File(path, content) => ("100644", path, content),
                Change::Link(path, target) => ("120000", path, target),
                Change::Remove(path) => {
                    with_index(&["update-index", "--force-remove", path]);
                    continue;
                }
            };
            fs::write(&blob_file, content).unwrap();
            let blob = git(&self.project, &["hash-object", "-w", "fixture-blob.tmp"]);
            fs::remove_file(&blob_file).unwrap();
            with_index(&[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("{mode},{blob},{path}"),
            ]);
        }
        let tree = with_index(&["write-tree"]);
        fs::remove_file(&index).unwrap();
        let message = format!(
            "the lane change\n\nMoai-Spec: {ID}\nMoai-Session: {S_A}:0123456789ab\n\
             Moai-Verified: none"
        );
        git(
            &self.project,
            &["commit-tree", &tree, "-p", parent, "-m", &message],
        )
    }

    fn head(&self, changes: &[Change<'_>]) -> String {
        self.commit_on(&self.integ(), changes)
    }

    fn integ(&self) -> String {
        git(&self.project, &["rev-parse", "refs/heads/integ"])
    }

    /// `card land --keep-open` as the leader: a slice, which needs no verdict in observe mode.
    fn slice(&self, card: &str, head: &str) -> Output {
        self.card(
            Some(S_LEAD),
            &[
                "land",
                card,
                "--head",
                head,
                "--keep-open",
                "--by",
                "leader",
            ],
        )
    }

    fn dump(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut out = Vec::new();
        for table in ["card", "card_ac", "reservation", "event"] {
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

    /// Asserts that a slice landing of `head` is refused with every one of `words`, and that
    /// nothing was written or moved.
    fn refuses(&self, card: &str, head: &str, words: &[&str]) {
        let (before, tip) = (self.dump(), self.integ());
        let out = self.slice(card, head);
        assert_eq!(
            out.status.code(),
            Some(1),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let v = envelope(&out);
        let message = v["error"]["message"].as_str().unwrap();
        for word in words {
            assert!(message.contains(word), "the reason lacks {word}: {message}");
        }
        assert_eq!(self.dump(), before, "the refused call wrote to the ledger");
        assert_eq!(self.integ(), tip, "the refused call moved integ");
    }

    /// Asserts that a slice landing of `head` moves `integ` to it with no would-be refusal.
    fn lands_clean(&self, card: &str, head: &str) {
        let got = result(&self.slice(card, head));
        assert_eq!(self.integ(), head, "{got}");
        assert!(got.get("docs_would_refuse").is_none(), "{got}");
    }

    /// A PASS of `head` over `base`, written as `card verdict` writes it.
    #[cfg(unix)]
    fn pass(&self, card: &str, base: &str, head: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        let payload = json!({
            "head": head, "base": base, "verdict": "pass", "tier": 1,
            "evidence": "the fixture's evidence", "reviewer": S_AUD,
            "receipt": {"head": head, "steps": [
                {"name": "fmt", "exit": 0}, {"name": "test", "exit": 0}
            ]},
        });
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.verdict', ?4)",
            rusqlite::params![
                format!("test-verdict-{rows}"),
                S_AUD,
                card.trim_start_matches("C-").parse::<i64>().unwrap(),
                payload.to_string()
            ],
        )
        .unwrap();
    }
}

/// A world with one card on `ID`, whose SPEC text is `text`; the card's name.
fn world(created: &str, docs: Option<&str>) -> (World, String, String) {
    let w = World::new();
    let text = spec_text(ID, created, docs);
    w.write_spec(ID, &text);
    let card = w.review_card("src/", Some(ID));
    (w, card, text)
}

#[test]
fn enforce_refuses_code_without_a_docs_section_naming_the_spec_and_the_command() {
    let (w, card, text) = world(NEW, None);
    let spec = spec_path(ID);
    w.gate(Some("enforce"));
    let head = w.head(&[
        Change::File("src/login.rs", "fn f() {}\n"),
        Change::File(&spec, &text),
    ]);
    w.refuses(
        &card,
        &head,
        &["docs_missing", ID, &format!("moai docs-inbox {ID}")],
    );
    // The same change with the section and its inbox file lands.
    let text = spec_text(ID, NEW, Some(TEXT));
    w.write_spec(ID, &text);
    let inbox = w.inbox(ID);
    let head = w.head(&[
        Change::File("src/login.rs", "fn f() {}\n"),
        Change::File(&spec, &text),
        Change::File(&inbox_path(ID), &inbox),
    ]);
    w.lands_clean(&card, &head);
}

#[test]
fn enforce_refuses_an_absent_a_stale_and_a_linked_inbox_file() {
    let (w, card, text) = world(NEW, Some(TEXT));
    let spec = spec_path(ID);
    let inbox = w.inbox(ID);
    let at = inbox_path(ID);
    w.gate(Some("enforce"));
    let with = |extra: Option<Change<'_>>| {
        let mut changes = vec![
            Change::File("src/login.rs", "fn f() {}\n"),
            Change::File(&spec, &text),
        ];
        changes.extend(extra);
        w.head(&changes)
    };
    let command = format!("moai docs-inbox {ID}");
    w.refuses(&card, &with(None), &["docs_inbox_absent", &at, &command]);
    let stale = inbox.replace("usual password", "old password");
    assert_ne!(stale, inbox);
    w.refuses(
        &card,
        &with(Some(Change::File(&at, &stale))),
        &["docs_inbox_differs", &at, &command],
    );
    // One trailing byte is a difference too.
    let longer = format!("{inbox}\n");
    w.refuses(
        &card,
        &with(Some(Change::File(&at, &longer))),
        &["docs_inbox_differs"],
    );
    // A link entry holding the very bytes is not the file `docs-inbox` writes.
    w.refuses(
        &card,
        &with(Some(Change::Link(&at, &inbox))),
        &["docs_inbox_differs"],
    );
    w.lands_clean(&card, &with(Some(Change::File(&at, &inbox))));
}

#[test]
fn a_spec_only_slice_is_not_judged_and_code_beside_it_is() {
    let (w, card, text) = world(NEW, None);
    let spec = spec_path(ID);
    w.gate(Some("enforce"));
    let note = format!("{SPECS_DIR}/{ID}/notes.md");
    w.refuses(
        &card,
        &w.head(&[
            Change::File(&spec, &text),
            Change::File("src/login.rs", "fn f() {}\n"),
        ]),
        &["docs_missing"],
    );
    w.lands_clean(
        &card,
        &w.head(&[Change::File(&spec, &text), Change::File(&note, "n\n")]),
    );
}

#[test]
fn code_moved_into_the_spec_folder_is_judged() {
    let (w, card, text) = world(NEW, None);
    w.gate(Some("enforce"));
    let spec = spec_path(ID);
    let moved = format!("{SPECS_DIR}/{ID}/old.rs");
    let head = w.head(&[
        Change::File(&spec, &text),
        Change::Remove("src/old.rs"),
        Change::File(&moved, "pub fn kept_by_the_fixture() {}\n"),
    ]);
    w.refuses(&card, &head, &["docs_missing"]);
}

#[test]
fn a_none_reason_is_exempt_from_twenty_characters_on() {
    // Korean letters: nineteen characters are far more than twenty bytes.
    let short = format!("none: {}", "가".repeat(19));
    let (w, card, text) = world(NEW, Some(&short));
    let spec = spec_path(ID);
    w.gate(Some("enforce"));
    let head = |text: &str| {
        w.head(&[
            Change::File("src/login.rs", "fn f() {}\n"),
            Change::File(&spec, text),
        ])
    };
    w.refuses(&card, &head(&text), &["docs_reason_short", ID]);
    let enough = spec_text(ID, NEW, Some(&format!("none: {}", "가".repeat(20))));
    w.lands_clean(&card, &head(&enough));
}

#[test]
fn a_spec_created_before_the_date_is_not_judged_and_one_on_it_is() {
    let (w, card, new) = world(NEW, None);
    let spec = spec_path(ID);
    w.gate(Some("enforce"));
    let head = |text: &str| {
        w.head(&[
            Change::File("src/login.rs", "fn f() {}\n"),
            Change::File(&spec, text),
        ])
    };
    w.refuses(&card, &head(&new), &["docs_missing"]);
    w.lands_clean(&card, &head(&spec_text(ID, OLD, None)));
}

#[test]
fn a_card_without_a_spec_is_not_judged() {
    let (w, linked, text) = world(NEW, None);
    let unlinked = w.review_card("lib/", None);
    let spec = spec_path(ID);
    w.gate(Some("enforce"));
    let head = w.head(&[
        Change::File("src/login.rs", "fn f() {}\n"),
        Change::File(&spec, &text),
    ]);
    w.refuses(&linked, &head, &["docs_missing"]);
    w.lands_clean(&unlinked, &head);
}

/// AC-8: every refusal of the gate lands under `observe` and with no key, and the answer carries
/// what `enforce` would have said.
#[test]
fn observe_and_no_key_land_with_the_would_be_refusal() {
    // The cases share nothing (each builds its own world in its own temporary HOME), so they
    // run side by side; every assertion stays inside its own case thread.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for gate in [Some("observe"), None] {
            let name = format!("{gate:?}");
            handles.push((
                name,
                s.spawn(move || {
                    let (w, card, text) = world(NEW, None);
                    let spec = spec_path(ID);
                    let at = inbox_path(ID);
                    w.gate(gate);
                    let land = |changes: Vec<Change<'_>>, code: Option<&str>| {
                        let head = w.head(&changes);
                        let got = result(&w.slice(&card, &head));
                        assert_eq!(w.integ(), head, "{gate:?} {got}");
                        match code {
                            Some(code) => {
                                assert_eq!(got["docs_would_refuse"]["code"], json!(code), "{got}");
                                let why = got["docs_would_refuse"]["why"].as_str().unwrap();
                                assert!(why.contains(ID), "{got}");
                            }
                            None => assert!(got.get("docs_would_refuse").is_none(), "{got}"),
                        }
                    };
                    let code = |n: &'static str| Change::File("src/login.rs", n);
                    land(
                        vec![code("// 1\n"), Change::File(&spec, &text)],
                        Some("docs_missing"),
                    );
                    let short = spec_text(ID, NEW, Some("none: short"));
                    land(
                        vec![code("// 2\n"), Change::File(&spec, &short)],
                        Some("docs_reason_short"),
                    );
                    let text = spec_text(ID, NEW, Some(TEXT));
                    w.write_spec(ID, &text);
                    let inbox = w.inbox(ID);
                    land(
                        vec![code("// 3\n"), Change::File(&spec, &text)],
                        Some("docs_inbox_absent"),
                    );
                    let stale = inbox.replace("usual password", "old password");
                    land(
                        vec![code("// 4\n"), Change::File(&at, &stale)],
                        Some("docs_inbox_differs"),
                    );
                    land(vec![code("// 5\n"), Change::File(&at, &inbox)], None);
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

#[test]
fn only_a_landing_that_moves_the_branch_is_judged() {
    let (w, card, text) = world(NEW, None);
    let spec = spec_path(ID);
    w.gate(Some("observe"));
    let head = w.head(&[
        Change::File("src/login.rs", "fn f() {}\n"),
        Change::File(&spec, &text),
    ]);
    let got = result(&w.slice(&card, &head));
    assert_eq!(
        got["docs_would_refuse"]["code"],
        json!("docs_missing"),
        "{got}"
    );
    // Another card moves the branch on, so the first head is behind the tip and not at it.
    let other = w.review_card("lib/", None);
    let later = w.head(&[Change::File("lib/later.rs", "fn later() {}\n")]);
    w.lands_clean(&other, &later);
    // The first head is on the branch: running its landing again moves and judges nothing.
    w.gate(Some("enforce"));
    let again = result(&w.slice(&card, &head));
    assert_eq!(again["moved"], json!(false), "{again}");
    assert!(again.get("docs_would_refuse").is_none(), "{again}");
}

#[test]
fn an_earlier_refusal_keeps_its_place_before_the_docs_check() {
    let (w, card, text) = world(NEW, None);
    let spec = spec_path(ID);
    w.gate(Some("enforce"));
    let head = w.head(&[
        Change::File("src/login.rs", "fn f() {}\n"),
        Change::File(&spec, &text),
    ]);
    // A closing landing with no verdict is refused for that, as before the Docs check.
    let before = w.dump();
    let out = w.card(
        Some(S_LEAD),
        &["land", &card, "--head", &head, "--by", "leader"],
    );
    let message = envelope(&out)["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(message.contains("no_pass"), "{message}");
    assert!(!message.contains("docs_"), "{message}");
    assert_eq!(w.dump(), before);
    // And the slice, which needs no verdict, reaches the Docs check.
    w.refuses(&card, &head, &["docs_missing"]);
}

#[test]
fn an_unknown_docs_gate_word_refuses_the_landing() {
    let (w, card, text) = world(OLD, None);
    let spec = spec_path(ID);
    let head = w.head(&[
        Change::File("src/login.rs", "fn f() {}\n"),
        Change::File(&spec, &text),
    ]);
    w.gate(Some("block"));
    w.refuses(&card, &head, &["profile"]);
    w.gate(Some("enforce"));
    w.lands_clean(&card, &head);
}

/// Two cards, each with its own SPEC and head on the first commit; the second has no inbox file.
/// Unix only, as the batch tests below are: their passing check is a shell script.
#[cfg(unix)]
fn two_cards(w: &World) -> [(String, String); 2] {
    let base = w.integ();
    [(ID, "src/login.rs", true), (OTHER, "lib/logout.rs", false)].map(|(id, path, filed)| {
        let text = spec_text(id, NEW, Some(TEXT));
        w.write_spec(id, &text);
        let inbox = w.inbox(id);
        let scope = path.split('/').next().unwrap();
        let card = w.review_card(&format!("{scope}/"), Some(id));
        let spec = spec_path(id);
        let at = inbox_path(id);
        let mut changes = vec![
            Change::File(path, "fn f() {}\n"),
            Change::File(&spec, &text),
        ];
        if filed {
            changes.push(Change::File(&at, &inbox));
        }
        let head = w.commit_on(&base, &changes);
        w.pass(&card, &base, &head);
        (card, head)
    })
}

/// `card land-batch` of the two cards, with the leader registered and a check that passes.
#[cfg(unix)]
fn batch(w: &World, cards: &[(String, String); 2]) -> Value {
    // A leader stands on the integration branch while it registers (SPEC-20270101-leader-
    // contract REQ-2): `HEAD` names `integ` for this call only; no branch or file changes.
    let head = git(&w.project, &["symbolic-ref", "HEAD"]);
    git(&w.project, &["symbolic-ref", "HEAD", "refs/heads/integ"]);
    result(&w.run(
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
    git(&w.project, &["symbolic-ref", "HEAD", head.trim()]);
    let check = w.scripts.path().join("pass.sh");
    fs::write(&check, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&check, fs::Permissions::from_mode(0o755)).unwrap();
    let pairs: Vec<String> = cards.iter().map(|(c, h)| format!("{c}={h}")).collect();
    let args = [
        "card",
        "land-batch",
        &pairs[0],
        &pairs[1],
        "--by",
        "leader",
        "--project",
        &w.p,
    ];
    result(&w.run(Some(S_LEAD), &args, Some(&check)))
}

#[cfg(unix)]
#[test]
fn land_batch_drops_only_the_head_the_docs_gate_refuses() {
    let w = World::new();
    let cards = two_cards(&w);
    w.gate(Some("enforce"));
    let got = batch(&w, &cards);
    assert_eq!(got["stopped"], Value::Null, "{got}");
    assert_eq!(got["landed"].as_array().unwrap().len(), 1, "{got}");
    assert_eq!(got["landed"][0]["card"], json!(cards[0].0), "{got}");
    assert_eq!(got["dropped"].as_array().unwrap().len(), 1, "{got}");
    assert_eq!(got["dropped"][0]["card"], json!(cards[1].0), "{got}");
    let why = got["dropped"][0]["reason"].as_str().unwrap();
    assert!(why.starts_with("land_refused: "), "{got}");
    assert!(why.contains("docs_inbox_absent: "), "{got}");
}

#[cfg(unix)]
#[test]
fn land_batch_in_observe_marks_the_entry_it_would_refuse() {
    let w = World::new();
    let cards = two_cards(&w);
    w.gate(None);
    let got = batch(&w, &cards);
    assert_eq!(got["landed"].as_array().unwrap().len(), 2, "{got}");
    assert!(got["landed"][0].get("docs_would_refuse").is_none(), "{got}");
    assert_eq!(
        got["landed"][1]["docs_would_refuse"]["code"],
        json!("docs_inbox_absent"),
        "{got}"
    );
}

/// A batch judges each head over what it brings itself: a head that changes only its SPEC folder
/// is not judged with the code of the head before it.
#[cfg(unix)]
#[test]
fn land_batch_judges_each_head_over_its_own_changes() {
    let w = World::new();
    let base = w.integ();
    let cards = [
        (ID, "src/", Some(TEXT), Some("src/login.rs")),
        (OTHER, "lib/", None, None),
    ]
    .map(|(id, scope, docs, code)| {
        let text = spec_text(id, NEW, docs);
        w.write_spec(id, &text);
        let inbox = docs.map(|_| w.inbox(id));
        let card = w.review_card(scope, Some(id));
        let (spec, at) = (spec_path(id), inbox_path(id));
        let mut changes = vec![Change::File(&spec, &text)];
        changes.extend(code.map(|path| Change::File(path, "fn f() {}\n")));
        changes.extend(inbox.as_deref().map(|bytes| Change::File(&at, bytes)));
        let head = w.commit_on(&base, &changes);
        w.pass(&card, &base, &head);
        (card, head)
    });
    w.gate(Some("enforce"));
    let got = batch(&w, &cards);
    assert_eq!(got["landed"].as_array().unwrap().len(), 2, "{got}");
    assert_eq!(got["dropped"].as_array().unwrap().len(), 0, "{got}");
}
