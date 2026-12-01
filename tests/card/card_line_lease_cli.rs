//! `moai card review --keep`, `card give-back` and `card line-lease`
//! (SPEC-20261120-card-shared-line-lease): a card gives back the paths it no longer writes, and a
//! short lease adds one line to a shared file without the card's main reservation ever holding
//! that file.
//!
//! Every command runs against a temporary HOME; the real `~/.moai` is not read or written. The
//! holder is the session id in the environment (`CLAUDE_CODE_SESSION_ID`).
#![cfg(unix)]

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Output, Stdio};
use std::time::{Duration, Instant};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const S_C: &str = "cccccccc-0000-4000-8000-00000000000c";
const SPEC_PATH: &str = ".moai/specs/SPEC-20261120-demo/spec.md";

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
        self.command(session, args).output().expect("run moai")
    }

    fn command(&self, session: Option<&str>, args: &[&str]) -> std::process::Command {
        let mut all = vec!["card"];
        // The project goes before a `--`: what follows it is the command `line-lease` runs.
        let cut = args.iter().position(|a| *a == "--").unwrap_or(args.len());
        all.extend_from_slice(&args[..cut]);
        all.extend_from_slice(&["--project", &self.project]);
        all.extend_from_slice(&args[cut..]);
        let mut cmd = self.home.command(&all);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd
    }

    /// A ready card with one open criterion and `scope`, taken by `session` at generation 1.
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

    fn reservation(&self, card: &str) -> Value {
        result(&self.card(None, &["show", card]))["reservation"].clone()
    }

    fn scope_of(&self, card: &str) -> Vec<String> {
        self.reservation(card)["write_scope"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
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

    /// The `card.scope` events as payloads, oldest first.
    fn scope_events(&self) -> Vec<Value> {
        self.rows("SELECT payload FROM event WHERE kind = 'card.scope' ORDER BY event_id")
            .into_iter()
            .map(|row| serde_json::from_str(row[0].as_str().unwrap()).unwrap())
            .collect()
    }

    fn dump(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        dump_tables(
            l.conn(),
            &[
                "card",
                "card_note",
                "reservation",
                "reservation_scope",
                "event",
            ],
        )
    }

    /// Writes the profile with `shared_files`.
    fn shared(&self, list: &[&str]) {
        fs::write(
            Path::new(&self.project)
                .join(moai_cli::PROJECT_STATE_DIR)
                .join("project.yaml"),
            json!({"schema_version": 2, "project_id": "demo", "shared_files": list}).to_string(),
        )
        .unwrap();
    }

    /// `card line-lease <card> --generation 1 --path <p>… -- <command…>`.
    fn lease_all(&self, session: &str, card: &str, paths: &[&str], command: &[&str]) -> Output {
        let mut args = vec!["line-lease", card, "--generation", "1"];
        for path in paths {
            args.extend_from_slice(&["--path", path]);
        }
        args.push("--");
        args.extend_from_slice(command);
        self.card(Some(session), &args)
    }

    /// `card scope <card> --scope <p>… --by leader --reason …`.
    fn widen(&self, card: &str, scope: &[String]) -> Output {
        let mut args = vec!["scope", card, "--by", "leader", "--reason", "one more file"];
        for entry in scope {
            args.extend_from_slice(&["--scope", entry]);
        }
        self.card(None, &args)
    }

    /// `card line-lease <card> --generation 1 --path <path> [--wait-secs n] -- <command…>`.
    fn lease(
        &self,
        session: &str,
        card: &str,
        path: &str,
        wait: Option<&str>,
        command: &[&str],
    ) -> Output {
        self.lease_command(session, card, path, wait, command)
            .output()
            .expect("run moai")
    }

    fn lease_command(
        &self,
        session: &str,
        card: &str,
        path: &str,
        wait: Option<&str>,
        command: &[&str],
    ) -> std::process::Command {
        let mut args = vec!["line-lease", card, "--generation", "1", "--path", path];
        if let Some(wait) = wait {
            args.extend_from_slice(&["--wait-secs", wait]);
        }
        args.push("--");
        args.extend_from_slice(command);
        self.command(Some(session), &args)
    }
}

/// Fail with only the lines that differ, so a write that should not have happened is named.
fn assert_unchanged(before: &[String], after: &[String], what: &str) {
    let gone: Vec<&String> = before.iter().filter(|l| !after.contains(l)).collect();
    let new: Vec<&String> = after.iter().filter(|l| !before.contains(l)).collect();
    assert!(
        gone.is_empty() && new.is_empty(),
        "{what}: lines removed {gone:?}, lines added {new:?}"
    );
}

/// Like [`assert_unchanged`], but `fence_reject` events (the ledger's record of a rejected fenced
/// call: a stale generation or another session) may be added, at most `max` of them.
fn assert_only_fence_events_added(before: &[String], after: &[String], what: &str, max: usize) {
    let fence = format!("{:?}", "fence_reject".as_bytes());
    let gone: Vec<&String> = before.iter().filter(|l| !after.contains(l)).collect();
    let added: Vec<&String> = after.iter().filter(|l| !before.contains(l)).collect();
    let (events, other): (Vec<&String>, Vec<&String>) = added
        .into_iter()
        .partition(|l| l.starts_with("event:") && l.contains(&fence));
    assert!(
        gone.is_empty() && other.is_empty() && events.len() <= max,
        "{what}: lines removed {gone:?}, other lines added {other:?}, fence events {}",
        events.len()
    );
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

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap_or_else(|| panic!("not an array: {v}"))
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

// ---- review ------------------------------------------------------------------------------------

#[test]
fn review_gives_back_every_path_that_no_keep_names() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs", "tests/a.rs", SPEC_PATH]);
    let done = result(&w.card(
        Some(S_A),
        &["review", &a, "--generation", "1", "--keep", SPEC_PATH],
    ));
    assert_eq!(done["state"], json!("review"), "{done}");
    assert_eq!(
        strings(&done["given_back"]),
        ["src/a.rs", "tests/a.rs"],
        "{done}"
    );
    assert_eq!(strings(&done["kept"]), [SPEC_PATH], "{done}");
    assert_eq!(w.scope_of(&a), [SPEC_PATH]);
    // The event names both lists.
    let events = w.rows("SELECT payload FROM event WHERE kind = 'card.review'");
    let payload: Value = serde_json::from_str(events[0][0].as_str().unwrap()).unwrap();
    assert_eq!(
        strings(&payload["given_back"]),
        ["src/a.rs", "tests/a.rs"],
        "{payload}"
    );
    // Another card takes a given-back path at once.
    let b = w.held(S_B, "next", &["src/a.rs"]);
    assert_eq!(w.scope_of(&b), ["src/a.rs"]);
}

#[test]
fn review_without_keep_gives_back_the_whole_scope() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs", "tests/a.rs"]);
    let done = result(&w.card(Some(S_A), &["review", &a, "--generation", "1"]));
    assert_eq!(
        strings(&done["given_back"]),
        ["src/a.rs", "tests/a.rs"],
        "{done}"
    );
    assert_eq!(strings(&done["kept"]), Vec::<String>::new(), "{done}");
    assert_eq!(w.scope_of(&a), Vec::<String>::new());
    // The reservation is still held and a reopen brings the card's own scope back
    // (SPEC-20261125-review-lease-hold REQ-5); a repair that needs one more file widens it with
    // a reason.
    let reopened = result(&w.card(Some(S_A), &["reopen", &a, "--generation", "1"]));
    assert_eq!(
        strings(&reopened["scope_filled"]),
        ["src/a.rs", "tests/a.rs"],
        "{reopened}"
    );
    assert_eq!(w.scope_of(&a), ["src/a.rs", "tests/a.rs"]);
    let widened = result(&w.card(
        None,
        &[
            "scope",
            &a,
            "--scope",
            "src/a.rs",
            "--scope",
            "tests/a.rs",
            "--scope",
            "src/b.rs",
            "--by",
            "leader",
            "--reason",
            "the audit asked for a repair in another file",
        ],
    ));
    assert_eq!(
        strings(&widened["write_scope"]),
        ["src/a.rs", "src/b.rs", "tests/a.rs"],
        "{widened}"
    );
}

#[test]
fn review_refuses_a_keep_path_the_card_does_not_hold() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs"]);
    let before = w.dump();
    let (kind, message) = refusal(&w.card(
        Some(S_A),
        &["review", &a, "--generation", "1", "--keep", "src/other.rs"],
    ));
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("src/other.rs"), "{message}");
    assert_unchanged(&before, &w.dump(), "a refused review writes nothing");
    assert_eq!(
        result(&w.card(None, &["show", &a]))["state"],
        json!("active")
    );
}

// ---- give-back ---------------------------------------------------------------------------------

#[test]
fn give_back_removes_the_named_paths_and_writes_one_event() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs", "tests/a.rs", "docs/a.md"]);
    let events_before = w.scope_events().len();
    let done = result(&w.card(
        Some(S_A),
        &[
            "give-back",
            &a,
            "--generation",
            "1",
            "--path",
            "src/a.rs",
            "--path",
            "docs/a.md",
        ],
    ));
    assert_eq!(done["action"], json!("give-back"), "{done}");
    assert_eq!(
        strings(&done["given_back"]),
        ["docs/a.md", "src/a.rs"],
        "{done}"
    );
    assert_eq!(strings(&done["write_scope"]), ["tests/a.rs"], "{done}");
    assert_eq!(w.scope_of(&a), ["tests/a.rs"]);
    let events = w.scope_events();
    assert_eq!(events.len(), events_before + 1, "one event: {events:?}");
    let last = events.last().unwrap();
    assert_eq!(
        strings(&last["given_back"]),
        ["docs/a.md", "src/a.rs"],
        "{last}"
    );
    assert_eq!(last["generation"], json!(1), "{last}");
}

#[test]
fn give_back_refuses_an_unknown_path_and_a_stale_generation_and_writes_nothing() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs"]);
    let before = w.dump();
    let (kind, message) = refusal(&w.card(
        Some(S_A),
        &[
            "give-back",
            &a,
            "--generation",
            "1",
            "--path",
            "src/never.rs",
        ],
    ));
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("src/never.rs"), "{message}");
    let (kind, message) = refusal(&w.card(
        Some(S_A),
        &["give-back", &a, "--generation", "2", "--path", "src/a.rs"],
    ));
    assert_eq!(kind, "conflict", "{message}");
    // Another session is not the holder.
    let (kind, _) = refusal(&w.card(
        Some(S_B),
        &["give-back", &a, "--generation", "1", "--path", "src/a.rs"],
    ));
    assert_eq!(kind, "conflict");
    // An unknown path writes nothing; a stale generation or another session leaves only the
    // `fence_reject` event the ledger records for every rejected fenced call.
    assert_only_fence_events_added(
        &before,
        &w.dump(),
        "refusals change no reservation or card",
        2,
    );
}

// ---- line-lease --------------------------------------------------------------------------------

fn append_command(file: &Path, text: &str) -> Vec<String> {
    vec![
        "sh".into(),
        "-c".into(),
        format!("printf '%s\\n' '{text}' >> '{}'", file.display()),
    ]
}

fn as_refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

#[test]
fn line_lease_adds_runs_and_gives_the_path_back_in_one_call() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs"]);
    let file = Path::new(&w.project).join("lib.rs");
    let cmd = append_command(&file, "pub mod a;");
    let done = result(&w.lease(S_A, &a, "src/lib.rs", None, &as_refs(&cmd)));
    assert_eq!(done["action"], json!("line-lease"), "{done}");
    assert_eq!(done["exit_code"], json!(0), "{done}");
    assert_eq!(strings(&done["added"]), ["src/lib.rs"], "{done}");
    assert_eq!(strings(&done["given_back"]), ["src/lib.rs"], "{done}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "pub mod a;\n");
    // The main reservation never holds the shared file afterwards.
    assert_eq!(w.scope_of(&a), ["src/a.rs"]);
    // The history keeps both steps.
    let events = w.scope_events();
    let widened = &events[events.len() - 2];
    let narrowed = &events[events.len() - 1];
    assert!(
        strings(&widened["to"]).contains(&"src/lib.rs".to_string()),
        "{widened}"
    );
    assert_eq!(
        strings(&narrowed["given_back"]),
        ["src/lib.rs"],
        "{narrowed}"
    );
}

#[test]
fn line_lease_lets_two_cards_each_add_a_line_to_the_same_file() {
    let w = world();
    let a = w.held(S_A, "first", &["src/a.rs"]);
    let b = w.held(S_B, "second", &["src/b.rs"]);
    let file = Path::new(&w.project).join("lib.rs");
    let started = Path::new(&w.project).join("a-started");
    // A's command holds the lease for a while.
    let slow = vec![
        "sh".to_string(),
        "-c".to_string(),
        format!(
            "touch '{}'; sleep 2; printf '%s\\n' 'pub mod a;' >> '{}'",
            started.display(),
            file.display()
        ),
    ];
    let first = w
        .lease_command(S_A, &a, "src/lib.rs", None, &as_refs(&slow))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run moai");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !started.exists() {
        assert!(Instant::now() < deadline, "the first lease never started");
        std::thread::sleep(Duration::from_millis(50));
    }
    // While A holds it, B does not wait (SPEC-20261125-card-no-file-locks) and adds its own line.
    let cmd = append_command(&file, "pub mod b;");
    let second = result(&w.lease(S_B, &b, "src/lib.rs", Some("30"), &as_refs(&cmd)));
    assert!(
        second["waited_ms"].as_i64().unwrap() < 1500,
        "B must not wait for A: {second}"
    );
    let first = first.wait_with_output().unwrap();
    result(&first);
    // Both lines are there; with no wait the order is whichever command ran first.
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("pub mod a;\n") && text.contains("pub mod b;\n"),
        "{text:?}"
    );
    assert_eq!(w.scope_of(&a), ["src/a.rs"]);
    assert_eq!(w.scope_of(&b), ["src/b.rs"]);
}

#[test]
fn line_lease_over_a_path_another_card_holds_runs_at_once_and_gives_it_back() {
    let w = world();
    let owner = w.held(S_C, "long reservation", &["src/lib.rs"]);
    let b = w.held(S_B, "needs one line", &["src/b.rs"]);
    let file = Path::new(&w.project).join("lib.rs");
    let cmd = append_command(&file, "pub mod b;");
    let started = Instant::now();
    // A wait given with `--wait-secs` is still accepted and is not used.
    let done = result(&w.lease(S_B, &b, "src/lib.rs", Some("2"), &as_refs(&cmd)));
    assert_eq!(done["exit_code"], json!(0), "{done}");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "it did not wait for the other card"
    );
    assert!(file.exists(), "the command ran");
    assert_eq!(w.scope_of(&b), ["src/b.rs"], "the path was given back");
    assert_eq!(
        w.scope_of(&owner),
        ["src/lib.rs"],
        "the other card is left alone"
    );
}

#[test]
fn line_lease_gives_the_path_back_when_the_command_fails_or_cannot_start() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs"]);
    let out = w.lease(S_A, &a, "src/lib.rs", None, &["sh", "-c", "exit 7"]);
    let retryable = envelope(&out)["error"]["retryable"].clone();
    let (kind, message) = refusal(&out);
    // Never `io` or retryable: a retry would run the command a second time.
    assert_ne!(kind, "io", "{message}");
    assert_eq!(retryable, json!(false), "{message}");
    assert!(
        message.contains("status 7"),
        "the command's status is named: {message}"
    );
    assert_eq!(w.scope_of(&a), ["src/a.rs"], "given back after a failure");
    let (_, message) = refusal(&w.lease(S_A, &a, "src/lib.rs", None, &["/no/such/command-here"]));
    assert!(
        message.contains("could not start"),
        "a start failure is named: {message}"
    );
    assert_eq!(
        w.scope_of(&a),
        ["src/a.rs"],
        "given back after a start failure"
    );
    // The ledger is usable afterwards: the same path can be leased again.
    let file = Path::new(&w.project).join("lib.rs");
    let cmd = append_command(&file, "pub mod a;");
    result(&w.lease(S_A, &a, "src/lib.rs", None, &as_refs(&cmd)));
}

#[test]
fn line_lease_leaves_a_path_the_card_already_holds_in_its_scope() {
    let w = world();
    let a = w.held(S_A, "holds lib", &["src/lib.rs"]);
    let file = Path::new(&w.project).join("lib.rs");
    let cmd = append_command(&file, "pub mod a;");
    let done = result(&w.lease(S_A, &a, "src/lib.rs", None, &as_refs(&cmd)));
    assert_eq!(strings(&done["added"]), Vec::<String>::new(), "{done}");
    assert_eq!(strings(&done["given_back"]), Vec::<String>::new(), "{done}");
    assert_eq!(w.scope_of(&a), ["src/lib.rs"], "a held path stays held");
}

/// Expire the lease of a held card, the way a long run does.
fn end_lease(w: &World, card: &str) {
    let id: i64 = card.trim_start_matches("C-").parse().unwrap();
    let mut l = ledger::open_write(w.home.path(), "demo").unwrap();
    l.with_write_tx(|tx, _| {
        tx.execute_batch(&format!(
            "UPDATE reservation SET lease_until = unixepoch() - 5 \
             WHERE card_id = {id} AND status = 'held'"
        ))?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn give_back_with_a_mixed_list_removes_nothing() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs", "docs/a.md"]);
    let before = w.dump();
    for paths in [["src/a.rs", "src/never.rs"], ["src/never.rs", "src/a.rs"]] {
        let (kind, message) = refusal(&w.card(
            Some(S_A),
            &[
                "give-back",
                &a,
                "--generation",
                "1",
                "--path",
                paths[0],
                "--path",
                paths[1],
            ],
        ));
        assert_eq!(kind, "conflict", "{message}");
        assert!(message.contains("src/never.rs"), "{message}");
    }
    let (kind, message) = refusal(&w.card(
        Some(S_A),
        &[
            "review",
            &a,
            "--generation",
            "1",
            "--keep",
            "src/a.rs",
            "--keep",
            "src/never.rs",
        ],
    ));
    assert_eq!(kind, "conflict", "{message}");
    assert_unchanged(&before, &w.dump(), "a mixed list changes nothing");
    let mut scope = w.scope_of(&a);
    scope.sort();
    assert_eq!(scope, ["docs/a.md", "src/a.rs"]);
}

#[test]
fn line_lease_wait_secs_has_its_edges() {
    let w = world();
    let owner = w.held(S_C, "long reservation", &["src/lib.rs"]);
    let b = w.held(S_B, "needs one line", &["src/b.rs"]);
    let file = Path::new(&w.project).join("lib.rs");
    let cmd = append_command(&file, "pub mod b;");
    let before = w.dump();
    // 601 is over the limit and refused before anything is written.
    // A free path: without the limit the command would run and succeed at once.
    let (kind, message) = refusal(&w.lease(S_B, &b, "src/free601.rs", Some("601"), &as_refs(&cmd)));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("600"), "names the limit: {message}");
    assert_unchanged(&before, &w.dump(), "an over-limit wait writes nothing");
    // 0 is accepted; another card's reservation of the path is no reason to wait or refuse
    // (SPEC-20261125-card-no-file-locks), so the command runs at once.
    let started = Instant::now();
    let done = result(&w.lease(S_B, &b, "src/lib.rs", Some("0"), &as_refs(&cmd)));
    assert_eq!(done["exit_code"], json!(0), "{done}");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "a wait of 0 runs at once"
    );
    assert!(file.exists(), "the command ran");
    assert_eq!(w.scope_of(&owner), ["src/lib.rs"]);
    // 600 is accepted: a free path needs no wait and the command runs.
    let done = result(&w.lease(S_B, &b, "src/free.rs", Some("600"), &as_refs(&cmd)));
    assert_eq!(done["exit_code"], json!(0), "{done}");
}

#[test]
fn review_and_line_lease_need_a_live_lease_and_give_back_does_not() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs", "docs/a.md"]);
    end_lease(&w, &a);
    let before = w.dump();
    let file = Path::new(&w.project).join("lib.rs");
    let cmd = append_command(&file, "pub mod a;");
    let (kind, message) = refusal(&w.lease(S_A, &a, "src/lib.rs", None, &as_refs(&cmd)));
    assert_eq!(kind, "conflict", "{message}");
    assert!(!file.exists(), "the command did not run");
    let (kind, message) = refusal(&w.card(Some(S_A), &["review", &a, "--generation", "1"]));
    assert_eq!(kind, "conflict", "{message}");
    // Each refusal leaves the ledger's `fence_reject` event and nothing else.
    assert_only_fence_events_added(&before, &w.dump(), "an expired lease changes nothing", 2);
    let mut scope = w.scope_of(&a);
    scope.sort();
    assert_eq!(scope, ["docs/a.md", "src/a.rs"]);
    // A holder whose lease ran out can still free a file.
    let done = result(&w.card(
        Some(S_A),
        &["give-back", &a, "--generation", "1", "--path", "docs/a.md"],
    ));
    assert_eq!(strings(&done["given_back"]), ["docs/a.md"], "{done}");
    assert_eq!(w.scope_of(&a), ["src/a.rs"]);
}

#[test]
fn line_lease_sends_the_command_output_to_standard_error() {
    let w = world();
    let a = w.held(S_A, "writer", &["src/a.rs"]);
    let out = w.lease(
        S_A,
        &a,
        "src/lib.rs",
        None,
        &["sh", "-c", "echo marker-in-the-output"],
    );
    let done = result(&out);
    assert_eq!(done["action"], json!("line-lease"), "{done}");
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("marker-in-the-output"),
        "standard output stays one JSON envelope"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("marker-in-the-output"),
        "the command's output goes to standard error"
    );
}

// ---- the scope cap (SPEC-20261130-card-scope-cap) ----------------------------------------------

/// `count` distinct file paths under `folder`, in the order the reservation lists them.
fn numbered(folder: &str, count: usize) -> Vec<String> {
    (0..count).map(|i| format!("{folder}/f{i:02}.rs")).collect()
}

/// A command that marks `started` and waits, at most a minute, for `go`.
fn hold_command(started: &Path, go: &Path) -> Vec<String> {
    vec![
        "sh".into(),
        "-c".into(),
        format!(
            "touch '{}'; i=0; while [ ! -f '{}' ] && [ $i -lt 1200 ]; do sleep 0.05; i=$((i+1)); done",
            started.display(),
            go.display()
        ),
    ]
}

/// Starts a lease whose command holds until `go` exists, and returns once the command runs.
fn held_lease(w: &World, session: &str, card: &str, paths: &[&str], go: &Path) -> Child {
    let started = go.with_extension("started");
    let cmd = hold_command(&started, go);
    let mut args = vec!["line-lease", card, "--generation", "1"];
    for path in paths {
        args.extend_from_slice(&["--path", path]);
    }
    args.push("--");
    args.extend(cmd.iter().map(String::as_str));
    let mut child = w
        .command(Some(session), &args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("run moai");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !started.exists() {
        if let Some(status) = child.try_wait().unwrap() {
            let mut answer = String::new();
            if let Some(out) = child.stdout.as_mut() {
                out.read_to_string(&mut answer).unwrap();
            }
            panic!("the lease ended before its command ran: {status} {answer}");
        }
        assert!(Instant::now() < deadline, "the lease never started");
        std::thread::sleep(Duration::from_millis(50));
    }
    child
}

/// AC-1: a card at the cap leases a shared file, commits through the lease and keeps its scope.
#[test]
fn a_full_card_leases_a_shared_file_past_the_scope_cap() {
    let w = world();
    w.shared(&["src/lib.rs", "docs/help/*.txt"]);
    let full = numbered("src", 64);
    let a = w.held(S_A, "full", &as_refs(&full));
    // A file under a shared glob is a shared file as well.
    let done = result(&w.lease(S_A, &a, "docs/help/a.txt", None, &["true"]));
    assert_eq!(strings(&done["added"]), ["docs/help/a.txt"], "{done}");
    assert_eq!(w.scope_of(&a), full);
    // 63 patterns that count leave room for one more next to a shared file.
    let almost = numbered("tests", 63);
    let b = w.held(S_B, "almost full", &as_refs(&almost));
    let done = result(&w.lease_all(S_B, &b, &["src/lib.rs", "src/other.rs"], &["true"]));
    assert_eq!(
        strings(&done["given_back"]),
        ["src/lib.rs", "src/other.rs"],
        "{done}"
    );
    assert_eq!(w.scope_of(&b), almost);
    // The leased command commits the shared file.
    let commit = format!(
        "cd '{}' && git init -q && printf 'pub mod a;\\n' >> lib.rs && git add lib.rs && \
         git -c user.name=t -c user.email=t@example.invalid commit -qm one-line && \
         git log --format=%s > log.txt",
        w.project
    );
    let done = result(&w.lease(S_A, &a, "src/lib.rs", None, &["sh", "-c", &commit]));
    assert_eq!(strings(&done["added"]), ["src/lib.rs"], "{done}");
    assert_eq!(strings(&done["given_back"]), ["src/lib.rs"], "{done}");
    assert_eq!(w.scope_of(&a), full);
    let log = fs::read_to_string(Path::new(&w.project).join("log.txt")).unwrap();
    assert_eq!(log, "one-line\n");
}

/// AC-2: while the shared file is leased past the cap, another card's overlap read names it.
#[test]
fn a_shared_lease_past_the_cap_is_seen_by_the_overlap_read() {
    let w = world();
    // Taken before the profile lists the file, so `card check` reads the overlaps of that path.
    let other = w.held(S_B, "other", &["src/lib.rs"]);
    w.shared(&["src/lib.rs"]);
    let full = numbered("src", 64);
    let a = w.held(S_A, "full", &as_refs(&full));
    let overlaps = || {
        result(&w.card(
            Some(S_B),
            &["check", &other, "--generation", "1", "--path", "src/lib.rs"],
        ))["overlaps"]
            .clone()
    };
    let go = Path::new(&w.project).join("go");
    let child = held_lease(&w, S_A, &a, &["src/lib.rs"], &go);
    let during = overlaps();
    fs::write(&go, "").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        during,
        json!([{"path": "src/lib.rs", "card": a, "pattern": "src/lib.rs", "holder": S_A}])
    );
    result(&out);
    assert_eq!(overlaps(), json!([]));
}

/// AC-3: a path that counts is still refused at the cap, with the way to make room, and nothing
/// is written or run.
#[test]
fn a_full_card_is_refused_a_lease_that_counts_and_told_how_to_make_room() {
    let w = world();
    w.shared(&["src/lib.rs", "docs/help/*.txt"]);
    let full = numbered("src", 64);
    let a = w.held(S_A, "full", &as_refs(&full));
    let ran = Path::new(&w.project).join("ran");
    let touch = format!("touch '{}'", ran.display());
    let before = w.dump();
    for paths in [
        // A file the profile does not share.
        &["src/other.rs"][..],
        // A shared file next to one that counts.
        &["src/lib.rs", "src/other.rs"][..],
        // A pattern is no shared file, even one the profile lists as written.
        &["docs/help/*.txt"][..],
        // Nor is a folder above a shared file.
        &["docs"][..],
    ] {
        let (kind, message) = refusal(&w.lease_all(S_A, &a, paths, &["sh", "-c", &touch]));
        assert_eq!(kind, "invalid_input", "{paths:?}: {message}");
        for phrase in ["65", "at most 64", "card give-back", "covering glob"] {
            assert!(
                message.contains(phrase),
                "{paths:?} lacks `{phrase}`: {message}"
            );
        }
    }
    assert!(!ran.exists(), "the command ran");
    assert_unchanged(&before, &w.dump(), "a refused lease writes nothing");
}

/// AC-4: `card scope` names the way to make room, and the paths a killed lease left behind are
/// freed by `card give-back`, after which the card widens again.
#[test]
fn a_left_over_lease_row_is_freed_and_the_scope_refusal_names_the_way() {
    let w = world();
    let almost = numbered("src", 63);
    let a = w.held(S_A, "almost full", &as_refs(&almost));
    let mut wanted = almost.clone();
    wanted.extend(["tests/one.rs".to_string(), "tests/two.rs".to_string()]);
    let (_, message) = refusal(&w.widen(&a, &wanted));
    for phrase in ["65 entries, at most 64", "card give-back", "covering glob"] {
        assert!(message.contains(phrase), "lacks `{phrase}`: {message}");
    }
    assert_eq!(w.scope_of(&a), almost);
    // A lease that is killed while its command runs leaves its rows in the reservation.
    w.shared(&["docs/one.md", "docs/two.md"]);
    let go = Path::new(&w.project).join("go");
    let mut child = held_lease(&w, S_A, &a, &["docs/one.md", "docs/two.md"], &go);
    child.kill().unwrap();
    child.wait().unwrap();
    fs::write(&go, "").unwrap();
    let left = w.scope_of(&a);
    assert_eq!(left.len(), 65, "{left:?}");
    let mut wider = left.clone();
    wider.push("tests/one.rs".to_string());
    let (_, message) = refusal(&w.widen(&a, &wider));
    assert!(message.contains("card give-back"), "{message}");
    result(&w.card(
        Some(S_A),
        &[
            "give-back",
            &a,
            "--generation",
            "1",
            "--path",
            "docs/one.md",
            "--path",
            "docs/two.md",
        ],
    ));
    assert_eq!(w.scope_of(&a), almost);
    let mut room = almost.clone();
    room.push("tests/one.rs".to_string());
    result(&w.widen(&a, &room));
    assert_eq!(w.scope_of(&a), room);
}

// ---- help --------------------------------------------------------------------------------------

fn help(w: &World, sub: &str) -> String {
    let out = w.card(None, &[sub, "--help"]);
    // Clap wraps the help text; a phrase may break at a line end.
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn help_names_the_rules_of_the_three_commands() {
    let w = world();
    let review = help(&w, "review");
    for phrase in ["--keep", "given back", "free for any card", "card scope"] {
        assert!(
            review.contains(phrase),
            "review help lacks `{phrase}`: {review}"
        );
    }
    let give = help(&w, "give-back");
    for phrase in ["--path", "given back", "free for any card"] {
        assert!(
            give.contains(phrase),
            "give-back help lacks `{phrase}`: {give}"
        );
    }
    let lease = help(&w, "line-lease");
    for phrase in [
        "--wait-secs",
        "gives the paths back",
        "standard error",
        "status",
        "is killed",
        "card scope",
        "cap of 64",
        "shared file",
        "card give-back",
    ] {
        assert!(
            lease.contains(phrase),
            "line-lease help lacks `{phrase}`: {lease}"
        );
    }
    let doc = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("docs/design-review/appendix/operations/card.md"),
    )
    .unwrap();
    for phrase in ["line-lease", "give-back", "--keep"] {
        assert!(
            doc.contains(phrase),
            "the card operations document lacks `{phrase}`"
        );
    }
    let row = doc
        .lines()
        .find(|l| l.starts_with("| `card line-lease "))
        .expect("the line-lease row");
    assert!(
        row.contains("상한 64 는 공유 파일이 아닌 패턴만 센다"),
        "the line-lease row does not state what the cap counts: {row}"
    );
    // A lease no longer waits for another card (SPEC-20261125-card-no-file-locks).
    assert!(!row.contains("다시 시도해"), "{row}");
}

/// AC-6 (SPEC-20261124-shared-files-profile REQ-7): with the profile listing `src/lib.rs`, two
/// cards that do not hold it each lease it one after the other, and neither scope ever lists it.
#[test]
fn shared_files_two_cards_lease_one_after_the_other() {
    let w = world();
    fs::write(
        Path::new(&w.project)
            .join(moai_cli::PROJECT_STATE_DIR)
            .join("project.yaml"),
        "{\"schema_version\":2,\"project_id\":\"demo\",\"shared_files\":[\"src/lib.rs\"]}\n",
    )
    .unwrap();
    let a = w.held(S_A, "first", &["src/a.rs"]);
    let b = w.held(S_B, "second", &["src/b.rs"]);
    let file = Path::new(&w.project).join("lib.rs");
    for (session, card, text) in [(S_A, &a, "pub mod a;"), (S_B, &b, "pub mod b;")] {
        let cmd = append_command(&file, text);
        let done = result(&w.lease(session, card, "src/lib.rs", None, &as_refs(&cmd)));
        assert_eq!(done["exit_code"], json!(0), "{done}");
        assert!(!w.scope_of(card).contains(&"src/lib.rs".to_string()));
    }
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "pub mod a;\npub mod b;\n"
    );
}
