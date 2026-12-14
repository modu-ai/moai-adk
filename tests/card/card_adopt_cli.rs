//! `moai card adopt` (SPEC-20261123-lane-continues-card): after a /clear the same lane — the same
//! registered name, the same worktree, a new host session id — takes its own card over at the
//! next generation, without waiting for the lease and without the early-reclaim proofs.
//!
//! Every command runs against a temporary HOME and a temporary git repository with real linked
//! worktrees; the real home folder and the real session registry are never read or written. The
//! session is the id in the environment (`CLAUDE_CODE_SESSION_ID`).
#![cfg(unix)]

use crate::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const NAME: &str = "agent-1";

/// A well-formed host session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

struct World {
    home: TempHome,
    host: tempfile::TempDir,
    project: PathBuf,
    /// The lane's worktree: a linked worktree of `project`, its work pushed.
    wt_a: PathBuf,
    /// Another worktree of the same clone.
    wt_b: PathBuf,
    path_env: std::ffi::OsString,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git_in(&project, &["add", "-A"]);
    git_in(&project, &["commit", "-q", "-m", "first"]);
    let host = tempfile::Builder::new()
        .prefix("moai-test-host-")
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(host.path()).unwrap();
    let bare = base.join("remote.git");
    fs::create_dir_all(&bare).unwrap();
    git_in(&bare, &["init", "-q", "--bare", "-b", "main"]);
    git_in(
        &project,
        &["remote", "add", "origin", bare.to_str().unwrap()],
    );
    git_in(&project, &["push", "-q", "origin", "main"]);
    let mut worktrees = Vec::new();
    for name in ["lane-a", "lane-b"] {
        let path = base.join(name);
        git_in(
            &project,
            &["worktree", "add", "-q", "-b", name, path.to_str().unwrap()],
        );
        worktrees.push(fs::canonicalize(path).unwrap());
    }
    let git_dir = std::env::var_os("PATH")
        .and_then(|p| {
            std::env::split_paths(&p)
                .find(|d| d.join("git").is_file())
                .map(|d| d.into_os_string())
        })
        .unwrap_or_default();
    let mut path_env = git_dir;
    path_env.push(":/usr/bin:/bin");
    World {
        home,
        host,
        project,
        wt_b: worktrees.pop().unwrap(),
        wt_a: worktrees.pop().unwrap(),
        path_env,
    }
}

impl World {
    /// `moai <args>` in `cwd` as the host session `session` (none: no id).
    fn run(&self, cwd: &Path, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.spawn_cmd(cwd, session, args);
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn spawn_cmd(&self, cwd: &Path, session: Option<&str>, args: &[&str]) -> Command {
        let mut cmd = self.home.command(args);
        cmd.env("PATH", &self.path_env).current_dir(cwd);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd
    }

    /// `moai card <args> --project <project>`, run in the project folder.
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_in(&self.project, session, args)
    }

    fn card_in(&self, cwd: &Path, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(cwd, session, &all)
    }

    fn adopt(&self, cwd: &Path, session: &str, card: &str, generation: &str) -> Output {
        self.card_in(
            cwd,
            Some(session),
            &["adopt", card, "--generation", generation],
        )
    }

    /// `moai session-register` for `name` from `cwd`, as `session`.
    fn register(&self, name: &str, session: &str, cwd: &Path, continue_: bool) -> Output {
        let project = self.project.to_str().unwrap();
        let mut args = vec!["session-register", project, "--name", name];
        if continue_ {
            args.push("--continue");
        }
        self.run(cwd, Some(session), &args)
    }

    /// A simulated /clear: the same lane name and worktree, the new host session `to`.
    fn clear(&self, name: &str, to: &str, cwd: &Path) -> Value {
        let out = self.register(name, to, cwd, true);
        let v = result(&out);
        assert_eq!(v["status"], json!("continued"), "{v}");
        v
    }

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    /// The entry file of the lane `name` in either file form (named by the lane or by its host
    /// session); the name-keyed path where no entry holds the name yet.
    fn entry_path(&self, name: &str) -> PathBuf {
        moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .ok()
            .flatten()
            .unwrap_or_else(|| self.sessions_dir().join(format!("{name}.json")))
    }

    fn entry(&self, name: &str) -> Value {
        serde_json::from_slice(&fs::read(self.entry_path(name)).unwrap()).unwrap()
    }

    fn write_entry(&self, name: &str, entry: &Value) {
        fs::create_dir_all(self.sessions_dir()).unwrap();
        fs::write(self.entry_path(name), serde_json::to_vec(entry).unwrap()).unwrap();
    }

    /// A hand-written entry of schema 1 with a live lease.
    fn forged_entry(&self, name: &str, session: &str, worktree: Option<&Path>, previous: &[&str]) {
        let now = self.rows("SELECT unixepoch()")[0][0].as_i64().unwrap();
        let mut e = json!({
            "schema_version": 1, "name": name, "instance": "3".repeat(32),
            "lease_until": now + 3600, "registered_at": now, "session": session,
        });
        if let Some(w) = worktree {
            e["worktree"] = json!(w.to_str().unwrap());
        }
        if !previous.is_empty() {
            e["previous_sessions"] = json!(previous);
        }
        self.write_entry(name, &e);
    }

    /// A ready card with one criterion taken by `holder`, with `worktree` and `branch`.
    fn taken(&self, holder: &str, worktree: &Path, branch: &str, scope: &str) -> String {
        let added = result(&self.card(
            None,
            &["add", "--title", "t", "--scope", scope, "--ac", "one"],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        result(&self.card(
            Some(holder),
            &[
                "take",
                &name,
                "--worktree",
                worktree.to_str().unwrap(),
                "--branch",
                branch,
            ],
        ));
        name
    }

    /// The standard case: `sid(1)` holds a card in `wt_a` under `NAME`, then a /clear brings
    /// `sid(2)` into the same worktree under the same name.
    fn cleared_lane(&self) -> String {
        let card = self.taken(&sid(1), &self.wt_a, "lane-a", "src/lane/");
        result(&self.register(NAME, &sid(1), &self.wt_a, false));
        self.clear(NAME, &sid(2), &self.wt_a);
        card
    }

    fn note(&self, session: &str, card: &str, text: &str) {
        let mut cmd = self.spawn_cmd(
            &self.project,
            Some(session),
            &[
                "card",
                "note",
                card,
                "--kind",
                "comment",
                "--project",
                self.project.to_str().unwrap(),
            ],
        );
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        result(&out);
    }

    fn sql(&self, statement: &str) {
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(statement)?;
            Ok(())
        })
        .unwrap();
    }

    fn rows(&self, sql: &str) -> Vec<Value> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l.conn().prepare(sql).unwrap();
        let n = st.column_count();
        st.query_map([], |r| {
            Ok(Value::Array(
                (0..n)
                    .map(|i| match r.get_ref(i).unwrap() {
                        rusqlite::types::ValueRef::Integer(v) => json!(v),
                        rusqlite::types::ValueRef::Text(t) => {
                            json!(String::from_utf8_lossy(t).to_string())
                        }
                        _ => Value::Null,
                    })
                    .collect(),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// Every row of the tables an adoption could touch, as text.
    fn dump(&self) -> Vec<String> {
        self.dump_of(&[
            "card",
            "card_ac",
            "card_note",
            "card_link",
            "reservation",
            "reservation_scope",
            "event",
        ])
    }

    fn dump_of(&self, tables: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for table in tables {
            for r in self.rows(&format!("SELECT * FROM {table} ORDER BY 1, 2")) {
                out.push(format!("{table}:{r}"));
            }
        }
        out
    }

    /// Notes, criteria and links: what an adoption must leave as it was.
    fn kept_tables(&self) -> Vec<String> {
        self.dump_of(&["card_ac", "card_note", "card_link"])
    }

    fn events_of(&self, kind: &str) -> Vec<Value> {
        self.rows(&format!(
            "SELECT actor, card_id, payload FROM event WHERE kind = '{kind}' ORDER BY event_id"
        ))
    }

    /// The registry's files with their bytes.
    fn registry_bytes(&self) -> Vec<(String, Vec<u8>)> {
        let mut v = Vec::new();
        if let Ok(rd) = fs::read_dir(self.sessions_dir()) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() {
                    v.push((
                        e.file_name().to_string_lossy().into_owned(),
                        fs::read(&p).unwrap_or_default(),
                    ));
                }
            }
        }
        v.sort();
        v
    }

    /// A refusal of `code` for `out`: kind `conflict`, the code word in the message, and the
    /// ledger exactly as `before`.
    fn refused_with(&self, label: &str, out: Output, code: &str, before: &[String]) -> String {
        let (kind, message) = refusal(&out);
        assert_eq!(kind, "conflict", "{label}: {message}");
        assert!(message.contains(code), "{label}: {code}: {message}");
        assert_eq!(&self.dump(), before, "{label}: a refusal wrote something");
        message
    }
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

/// Every file below `dir` with its bytes, sorted: the running folder as a digest source.
fn tree_bytes(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, at: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for e in fs::read_dir(at).unwrap().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            if p.is_dir() && !p.is_symlink() {
                walk(root, &p, out);
            } else {
                out.push((rel, fs::read(&p).unwrap_or_default()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn card_number(card: &str) -> i64 {
    card.trim_start_matches("C-").parse().unwrap()
}

impl World {
    /// `session-register --instance` for `name` from `cwd`, as `session`.
    fn renew(&self, name: &str, session: &str, cwd: &Path, instance: &str) -> Value {
        let project = self.project.to_str().unwrap();
        let args = [
            "session-register",
            project,
            "--name",
            name,
            "--instance",
            instance,
        ];
        result(&self.run(cwd, Some(session), &args))
    }

    /// A third linked worktree, which no reservation records.
    fn unrelated_worktree(&self) -> PathBuf {
        let path = fs::canonicalize(self.host.path()).unwrap().join("lane-c");
        git_in(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane-c",
                path.to_str().unwrap(),
            ],
        );
        fs::canonicalize(path).unwrap()
    }
}

/// `--continue` of `NAME` from `cwd` is refused for the worktree and keeps the registry.
fn continue_refused(w: &World, session: &str, cwd: &Path, label: &str) {
    let before = w.registry_bytes();
    let (kind, message) = refusal(&w.register(NAME, session, cwd, true));
    assert_eq!(kind, "invalid_input", "{label}: {message}");
    assert!(
        message.contains("records another worktree"),
        "{label}: {message}"
    );
    assert_eq!(w.registry_bytes(), before, "{label}: the registry");
}

/// SPEC-20261206-lane-restart-takeover AC-2 (REQ-3): a restarted lane whose entry records another
/// folder continues from a worktree its reservation records and adopts that card; for the next
/// card it renews in that card's worktree and adopts it too.
#[test]
fn restart_takeover_continue_and_adopt_from_a_reservation_worktree() {
    let w = world();
    let first = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    let second = w.taken(&sid(1), &w.wt_b, "lane-b", "src/other/");
    result(&w.register(NAME, &sid(1), &w.project, false));

    let continued = w.clear(NAME, &sid(2), &w.wt_a);
    assert_eq!(w.entry(NAME)["worktree"], json!(w.wt_a.to_str().unwrap()));
    let got = result(&w.adopt(&w.wt_a, &sid(2), &first, "1"));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));

    let instance = continued["instance"].as_str().unwrap();
    let renewed = w.renew(NAME, &sid(2), &w.wt_b, instance);
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");
    let entry = w.entry(NAME);
    assert_eq!(
        entry["worktree"],
        json!(w.wt_b.to_str().unwrap()),
        "{entry}"
    );
    assert_eq!(entry["previous_sessions"], json!([sid(1)]), "{entry}");
    let got = result(&w.adopt(&w.wt_b, &sid(2), &second, "1"));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));
}

/// AC-2 (REQ-3): the reservation of a session the entry only lists as previous counts.
#[test]
fn restart_takeover_a_listed_previous_session_counts() {
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    result(&w.register(NAME, &sid(1), &w.project, false));
    w.clear(NAME, &sid(2), &w.project);
    w.clear(NAME, &sid(3), &w.wt_a);
    assert_eq!(w.entry(NAME)["worktree"], json!(w.wt_a.to_str().unwrap()));
    let got = result(&w.adopt(&w.wt_a, &sid(3), &card, "1"));
    assert_eq!(got["reservation"]["holder"], json!(sid(3)));
}

/// AC-2 (REQ-3): an entry that records no worktree continues from a reservation worktree.
#[test]
fn restart_takeover_an_entry_with_no_worktree_continues_from_a_reservation_worktree() {
    let w = world();
    w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    w.forged_entry(NAME, &sid(1), None, &[]);
    w.clear(NAME, &sid(2), &w.wt_a);
    assert_eq!(w.entry(NAME)["worktree"], json!(w.wt_a.to_str().unwrap()));
}

/// AC-2 (REQ-4): an unrelated folder, another lane's reservation worktree and the worktree of a
/// released reservation are refused as before, and a renewal there keeps the entry's worktree.
#[test]
fn restart_takeover_other_folders_are_refused_as_before() {
    let w = world();
    let unrelated = w.unrelated_worktree();
    w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    w.taken(&sid(5), &w.wt_b, "lane-b", "src/other/");
    result(&w.register("agent-2", &sid(5), &w.wt_b, false));
    let first = result(&w.register(NAME, &sid(1), &w.project, false));

    continue_refused(&w, &sid(2), &w.wt_b, "another lane's reservation");
    continue_refused(&w, &sid(2), &unrelated, "an unrelated folder");

    let released = w.taken(&sid(1), &unrelated, "lane-c", "src/third/");
    result(&w.card(Some(&sid(1)), &["release", &released, "--generation", "1"]));
    continue_refused(&w, &sid(2), &unrelated, "a released reservation");

    let instance = first["instance"].as_str().unwrap();
    for (label, cwd) in [("another lane", &w.wt_b), ("unrelated", &unrelated)] {
        let renewed = w.renew(NAME, &sid(1), cwd, instance);
        assert_eq!(renewed["status"], json!("renewed"), "{label}: {renewed}");
        assert_eq!(
            w.entry(NAME)["worktree"],
            json!(w.project.canonicalize().unwrap().to_str().unwrap()),
            "{label}"
        );
    }
}

/// AC-2 (REQ-4): with a ledger that cannot be read the entry's worktree alone decides.
#[test]
fn restart_takeover_an_unreadable_ledger_decides_from_the_entry_alone() {
    let w = world();
    w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    let first = result(&w.register(NAME, &sid(1), &w.project, false));
    fs::write(
        ledger::ledger_path(w.home.path(), "demo").unwrap(),
        "not a database",
    )
    .unwrap();

    continue_refused(&w, &sid(2), &w.wt_a, "an unreadable ledger");
    let instance = first["instance"].as_str().unwrap();
    let renewed = w.renew(NAME, &sid(1), &w.wt_a, instance);
    assert_eq!(renewed["status"], json!("renewed"), "{renewed}");
    assert_eq!(
        w.entry(NAME)["worktree"],
        json!(w.project.canonicalize().unwrap().to_str().unwrap())
    );
    let continued = w.clear(NAME, &sid(2), &w.project);
    assert_eq!(continued["previous"], json!("other_session"), "{continued}");
}

/// AC-3 (REQ-4, REQ-11): after the /clear of the same lane `card adopt` moves the reservation
/// to the new session at generation + 1 with the same scope, worktree and branch and a four hour
/// lease; notes, criteria and links are as before; the old session's `card check` at the old
/// generation refuses as stale.
#[test]
fn ac3_adopt_continues_the_card_at_the_next_generation() {
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    w.note(&sid(1), &card, "a note written before the clear");
    result(&w.register(NAME, &sid(1), &w.wt_a, false));
    w.clear(NAME, &sid(2), &w.wt_a);
    let kept = w.kept_tables();
    let now = w.rows("SELECT unixepoch()")[0][0].as_i64().unwrap();

    let got = result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(got["action"], json!("adopt"));
    let new = &got["reservation"];
    assert_eq!(new["generation"], json!(2));
    assert_eq!(new["holder"], json!(sid(2)));
    assert_eq!(new["status"], json!("held"));
    assert_eq!(new["write_scope"], json!(["src/lane/"]));
    assert_eq!(new["worktree"], json!(w.wt_a.to_str().unwrap()));
    assert_eq!(new["branch"], json!("lane-a"));
    let lease = new["lease_until"].as_i64().unwrap() - now;
    assert!(
        (14_400..=14_410).contains(&lease),
        "four hours, got {lease}"
    );
    assert_eq!(got["previous"]["generation"], json!(1));
    assert_eq!(got["previous"]["status"], json!("reclaimed"));
    assert_eq!(got["events"], json!(1));
    assert_eq!(got["writes"], json!(true));
    assert_eq!(w.kept_tables(), kept, "notes, criteria and links");
    assert_eq!(
        w.rows("SELECT state FROM card"),
        vec![json!(["active"])],
        "the card's state"
    );

    let old = w.card(
        Some(&sid(1)),
        &[
            "check",
            &card,
            "--generation",
            "1",
            "--path",
            "src/lane/x.rs",
        ],
    );
    let (kind, message) = refusal(&old);
    assert_eq!(kind, "conflict", "{message}");
    let new = w.card(
        Some(&sid(2)),
        &[
            "check",
            &card,
            "--generation",
            "2",
            "--path",
            "src/lane/x.rs",
        ],
    );
    result(&new);
}

/// AC-1 (REQ-1): the session an entry names now is never listed in its own `previous_sessions`,
/// also when an older session of the lane comes back after a /clear and a second /clear.
#[test]
fn ac1_a_session_that_comes_back_is_not_its_own_predecessor() {
    let w = world();
    result(&w.register(NAME, &sid(1), &w.wt_a, false));
    w.clear(NAME, &sid(2), &w.wt_a);
    w.clear(NAME, &sid(3), &w.wt_a);
    assert_eq!(
        w.entry(NAME)["previous_sessions"],
        json!([sid(2), sid(1)]),
        "the replaced sessions, newest first"
    );

    w.clear(NAME, &sid(1), &w.wt_a);
    let entry = w.entry(NAME);
    assert_eq!(entry["session"], json!(sid(1)));
    assert_eq!(
        entry["previous_sessions"],
        json!([sid(3), sid(2)]),
        "the returning session is not its own predecessor"
    );
}

/// AC-3: a card in `review` is adopted too and stays in `review`.
#[test]
fn ac3_a_card_in_review_is_adopted_and_stays_in_review() {
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    result(&w.register(NAME, &sid(1), &w.wt_a, false));
    result(&w.card(
        Some(&sid(1)),
        &["review", &card, "--generation", "1", "--keep", "src/lane/"],
    ));
    w.clear(NAME, &sid(2), &w.wt_a);
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
    assert_eq!(got["reservation"]["status"], json!("held"));
    assert_eq!(w.rows("SELECT state FROM card"), vec![json!(["review"])]);
}

/// AC-4 (REQ-5): a session whose entry does not list the holder is refused with `not_same_lane`
/// and the ledger is as it was: another lane's entry, a fresh registration without
/// `--continue`, an entry whose lease has ended, and no entry at all.
#[test]
fn ac4_a_session_whose_entry_does_not_list_the_holder_is_refused() {
    // Another lane's entry.
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    result(&w.register(NAME, &sid(1), &w.wt_a, false));
    result(&w.register("agent-2", &sid(2), &w.wt_a, false));
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("another lane", out, "not_same_lane", &before);

    // A fresh registration of the same name after the holder's entry was freed (no `--continue`).
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    let first = result(&w.register(NAME, &sid(1), &w.wt_a, false));
    let freed = w.run(
        &w.wt_a,
        Some(&sid(1)),
        &[
            "session-register",
            w.project.to_str().unwrap(),
            "--name",
            NAME,
            "--release",
            "--instance",
            first["instance"].as_str().unwrap(),
        ],
    );
    result(&freed);
    result(&w.register(NAME, &sid(2), &w.wt_a, false));
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("a fresh registration", out, "not_same_lane", &before);

    // An entry whose lease has ended.
    let w = world();
    let card = w.cleared_lane();
    let mut entry = w.entry(NAME);
    let now = w.rows("SELECT unixepoch()")[0][0].as_i64().unwrap();
    entry["lease_until"] = json!(now - 60);
    w.write_entry(NAME, &entry);
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("an ended lease", out, "not_same_lane", &before);

    // No entry at all.
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("no entry", out, "not_same_lane", &before);

    // The holder itself has no entry listing itself.
    let w = world();
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    result(&w.register(NAME, &sid(1), &w.wt_a, false));
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(1), &card, "1");
    w.refused_with("the holder", out, "not_same_lane", &before);
}

/// AC-5 (REQ-6): an entry that still names the holder session id, under another lane name and
/// also with an ended lease, refuses with `holder_registered` naming the lane.
#[test]
fn ac5_an_entry_that_still_names_the_holder_is_refused() {
    let w = world();
    let card = w.cleared_lane();
    w.forged_entry("agent-3", &sid(1), Some(&w.wt_a), &[]);
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    let message = w.refused_with("a live entry", out, "holder_registered", &before);
    assert!(message.contains("agent-3"), "{message}");

    let mut entry = w.entry("agent-3");
    let now = w.rows("SELECT unixepoch()")[0][0].as_i64().unwrap();
    entry["lease_until"] = json!(now - 60);
    w.write_entry("agent-3", &entry);
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("an ended entry", out, "holder_registered", &before);

    // Once the entry is gone the adoption goes through.
    fs::remove_file(w.entry_path("agent-3")).unwrap();
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));
}

/// AC-6 (REQ-7): a reservation recorded for another worktree, a link that resolves to another
/// worktree, and an entry that records no worktree or another one each refuse with
/// `other_worktree`; a link that resolves to the running worktree is adopted.
#[test]
fn ac6_a_worktree_that_is_not_the_running_one_is_refused() {
    // The reservation records another worktree.
    let w = world();
    let card = w.taken(&sid(1), &w.wt_b, "lane-b", "src/lane/");
    result(&w.register(NAME, &sid(1), &w.wt_a, false));
    w.clear(NAME, &sid(2), &w.wt_a);
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("another worktree", out, "other_worktree", &before);

    // The reservation records a symbolic link that resolves to another worktree.
    let w = world();
    let link = w.host.path().join("link-to-b");
    std::os::unix::fs::symlink(&w.wt_b, &link).unwrap();
    let card = w.taken(&sid(1), &link, "lane-a", "src/lane/");
    result(&w.register(NAME, &sid(1), &w.wt_a, false));
    w.clear(NAME, &sid(2), &w.wt_a);
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("a link to another worktree", out, "other_worktree", &before);

    // The reservation records a symbolic link that resolves to the running worktree: the proof
    // compares canonical paths, so the adoption goes through. Without the canonical path of the
    // reserved worktree the link text would differ from the running worktree and be refused.
    let w = world();
    let link = w.host.path().join("link-to-a");
    std::os::unix::fs::symlink(&w.wt_a, &link).unwrap();
    let card = w.taken(&sid(1), &link, "lane-a", "src/lane/");
    result(&w.register(NAME, &sid(1), &w.wt_a, false));
    w.clear(NAME, &sid(2), &w.wt_a);
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));
    assert_eq!(got["reservation"]["generation"], json!(2));
    assert_eq!(got["worktree"], json!(w.wt_a.to_str().unwrap()));
    assert_eq!(w.events_of("card.adopt").len(), 1);

    // The entry records no worktree, and then another worktree.
    let w = world();
    let card = w.cleared_lane();
    let mut entry = w.entry(NAME);
    entry.as_object_mut().unwrap().remove("worktree");
    w.write_entry(NAME, &entry);
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("an entry with no worktree", out, "other_worktree", &before);
    // An entry for another worktree no longer refuses the adoption by its own worktree
    // (`resumed_lane_entry_for_another_worktree_is_adopted`); running in another worktree than
    // the reservation records still does.
    entry["worktree"] = json!(w.wt_b.to_str().unwrap());
    w.write_entry(NAME, &entry);
    let out = w.adopt(&w.wt_b, &sid(2), &card, "1");
    w.refused_with(
        "a call from another worktree",
        out,
        "other_worktree",
        &before,
    );
}

/// AC-7 (REQ-8, REQ-11): a `done` card, a released reservation, a lower and a higher generation
/// each refuse with the answer `card reclaim` gives for the same state; a card that already
/// carries three `card.reclaim` events is adopted.
#[test]
fn ac7_a_card_in_another_state_is_refused_like_reclaim() {
    let reclaim = |w: &World, generation: &str| {
        let out = w.card(
            Some(&sid(2)),
            &[
                "reclaim",
                "C-1",
                "--generation",
                generation,
                "--by",
                "leader",
                "--reason",
                "the same state",
            ],
        );
        refusal(&out)
    };

    // A done card.
    let w = world();
    let card = w.cleared_lane();
    w.sql(&format!(
        "UPDATE card_ac SET status = 'met', evidence_ref = 'test' WHERE card_id = {n}; \
         INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES ('card.landed:{n}:test', unixepoch(), 'test', {n}, 'card.landed', '{{}}'); \
         UPDATE card SET state = 'review' WHERE card_id = {n}; \
         UPDATE card SET state = 'done', closed_at = unixepoch() WHERE card_id = {n};",
        n = card_number(&card)
    ));
    let before = w.dump();
    let (kind, message) = refusal(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("is `done`"), "{message}");
    assert_eq!((kind, message), reclaim(&w, "1"), "done");
    assert_eq!(w.dump(), before);

    // A released reservation.
    let w = world();
    let card = w.cleared_lane();
    result(&w.card(Some(&sid(1)), &["release", &card, "--generation", "1"]));
    let before = w.dump();
    let adopted = refusal(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert!(adopted.1.contains("released"), "{}", adopted.1);
    assert_eq!(adopted, reclaim(&w, "1"), "released");
    assert_eq!(w.dump(), before);

    // A lower and a higher generation: the card is at generation 2 after one adoption.
    let w = world();
    let card = w.cleared_lane();
    result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    let before = w.dump();
    let lower = refusal(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert!(lower.1.contains("is stale"), "{}", lower.1);
    assert_eq!(lower, reclaim(&w, "1"), "lower");
    let higher = refusal(&w.adopt(&w.wt_a, &sid(2), &card, "3"));
    assert!(higher.1.contains("was never issued"), "{}", higher.1);
    assert_eq!(higher, reclaim(&w, "3"), "higher");
    assert_eq!(w.dump(), before);

    // Three reclaims in the card's past do not stop an adoption.
    let w = world();
    let card = w.cleared_lane();
    let n = card_number(&card);
    let mut insert = String::new();
    for i in 0..3 {
        insert.push_str(&format!(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES ('card.reclaim:{n}:old{i}', unixepoch(), 'leader', {n}, 'card.reclaim', '{{}}');"
        ));
    }
    w.sql(&insert);
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(got["reservation"]["generation"], json!(2));
}

/// AC-9 (REQ-10): a refused and a successful call leave the registry files and the running
/// folder as they were, compared by their bytes; the refusal leaves every ledger row.
#[test]
fn ac9_the_proofs_read_and_write_nothing() {
    let w = world();
    let card = w.cleared_lane();
    fs::write(w.wt_a.join("work.txt"), "in progress\n").unwrap();

    // A refused call: the generation does not exist.
    let (registry, tree, ledger_rows) = (w.registry_bytes(), tree_bytes(&w.wt_a), w.dump());
    refusal(&w.adopt(&w.wt_a, &sid(2), &card, "9"));
    assert_eq!(w.registry_bytes(), registry, "refused: registry");
    assert_eq!(tree_bytes(&w.wt_a), tree, "refused: running folder");
    assert_eq!(w.dump(), ledger_rows, "refused: ledger");

    // A refused call at the proofs.
    w.forged_entry("agent-3", &sid(1), Some(&w.wt_a), &[]);
    let (registry, tree, ledger_rows) = (w.registry_bytes(), tree_bytes(&w.wt_a), w.dump());
    refusal(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(w.registry_bytes(), registry, "proof refusal: registry");
    assert_eq!(tree_bytes(&w.wt_a), tree, "proof refusal: running folder");
    assert_eq!(w.dump(), ledger_rows, "proof refusal: ledger");
    fs::remove_file(w.entry_path("agent-3")).unwrap();

    // A successful call writes only ledger rows.
    let (registry, tree) = (w.registry_bytes(), tree_bytes(&w.wt_a));
    result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(w.registry_bytes(), registry, "success: registry");
    assert_eq!(tree_bytes(&w.wt_a), tree, "success: running folder");
}

/// AC-10 (REQ-12): an adoption with an uncommitted file, an unpushed commit, a stash entry, a
/// process inside the worktree and a held `.live` lock all present succeeds.
#[test]
fn ac10_the_worktree_and_the_launcher_lock_are_not_read() {
    let w = world();
    let card = w.cleared_lane();
    // An unpushed commit, a stash entry and an uncommitted file.
    fs::write(w.wt_a.join("a.txt"), "changed\n").unwrap();
    git_in(&w.wt_a, &["stash", "push", "-q", "-m", "adopt-test"]);
    fs::write(w.wt_a.join("b.txt"), "b\n").unwrap();
    git_in(&w.wt_a, &["add", "b.txt"]);
    git_in(&w.wt_a, &["commit", "-q", "-m", "unpushed"]);
    fs::write(w.wt_a.join("c.txt"), "uncommitted\n").unwrap();
    // A process whose working folder is the worktree.
    let mut child: Child = Command::new("sleep")
        .arg("30")
        .current_dir(&w.wt_a)
        .stdin(Stdio::null())
        .spawn()
        .expect("start sleep");
    // A launcher that holds the lane's `.live` lock.
    let live = fs::File::create(w.sessions_dir().join(format!("{NAME}.live"))).unwrap();
    live.lock().unwrap();

    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    let _ = child.kill();
    let _ = child.wait();
    let got = result(&out);
    assert_eq!(got["reservation"]["generation"], json!(2));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));
    drop(live);
}

/// AC-11 (REQ-4): the `card.adopt` event holds the old and the new holder, both generations, the
/// lane name, the worktree and the `previous_sessions` proof; one event per adoption and none
/// for a refusal; two adoptions at once write one event and one of them is refused as stale.
#[test]
fn ac11_the_adopt_event_names_everything() {
    let w = world();
    let card = w.cleared_lane();
    refusal(&w.adopt(&w.wt_a, &sid(2), &card, "7"));
    assert!(w.events_of("card.adopt").is_empty(), "none for a refusal");

    result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    let events = w.events_of("card.adopt");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0][0], json!(NAME), "the actor is the lane name");
    assert_eq!(events[0][1], json!(card_number(&card)));
    let p: Value = serde_json::from_str(events[0][2].as_str().unwrap()).unwrap();
    assert_eq!(p["from_holder"], json!(sid(1)));
    assert_eq!(p["holder"], json!(sid(2)));
    assert_eq!(p["from_generation"], json!(1));
    assert_eq!(p["generation"], json!(2));
    assert_eq!(p["lane"], json!(NAME));
    assert_eq!(p["worktree"], json!(w.wt_a.to_str().unwrap()));
    assert_eq!(p["previous_sessions"], json!([sid(1)]));
    assert!(w.events_of("card.reclaim").is_empty());

    // Two adoptions at once, from the same session and generation: one event, one refusal.
    let w = world();
    let card = w.cleared_lane();
    let args = [
        "card",
        "adopt",
        card.as_str(),
        "--generation",
        "1",
        "--project",
        w.project.to_str().unwrap(),
    ];
    let mut a = w.spawn_cmd(&w.wt_a, Some(&sid(2)), &args);
    let mut b = w.spawn_cmd(&w.wt_a, Some(&sid(2)), &args);
    let (ca, cb) = (
        a.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
        b.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let (oa, ob) = (
        ca.wait_with_output().unwrap(),
        cb.wait_with_output().unwrap(),
    );
    let codes = [oa.status.code(), ob.status.code()];
    assert!(
        codes.contains(&Some(0)) && codes.contains(&Some(1)),
        "exactly one adoption wins: {codes:?}"
    );
    assert_eq!(w.events_of("card.adopt").len(), 1);
    assert_eq!(w.rows("SELECT generation FROM card"), vec![json!([2])]);

    // A third session of the lane continues after the second: the second can no longer adopt, the
    // third can.
    let w = world();
    let card = w.cleared_lane();
    w.clear(NAME, &sid(3), &w.wt_a);
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("a replaced session", out, "not_same_lane", &before);
    result(&w.adopt(&w.wt_a, &sid(3), &card, "1"));
    assert_eq!(w.events_of("card.adopt").len(), 1);
}

/// AC-12 (REQ-11): the same card adopted four times in turn by four sessions of one lane keeps
/// the reclaim count at zero, and a later `card reclaim` of a dead holder still works up to its
/// own limit of three.
#[test]
fn ac12_adoptions_do_not_use_up_the_reclaim_allowance() {
    let w = world();
    let card = w.cleared_lane();
    result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    for (generation, session) in [(2, 3), (3, 4), (4, 5)] {
        w.clear(NAME, &sid(session), &w.wt_a);
        let got = result(&w.adopt(&w.wt_a, &sid(session), &card, &generation.to_string()));
        assert_eq!(got["reservation"]["generation"], json!(generation + 1));
    }
    assert_eq!(w.events_of("card.adopt").len(), 4);
    assert!(w.events_of("card.reclaim").is_empty(), "the reclaim count");

    // Three reclaims of a dead holder still go through; the fourth is the limit.
    let n = card_number(&card);
    let end_lease = format!(
        "UPDATE reservation SET lease_until = unixepoch() - 5 WHERE card_id = {n} AND status = 'held'"
    );
    let mut generation = 5;
    for session in [10, 11, 12] {
        w.sql(&end_lease);
        let out = w.card(
            Some(&sid(session)),
            &[
                "reclaim",
                &card,
                "--generation",
                &generation.to_string(),
                "--by",
                "leader",
                "--reason",
                "the holder is gone",
            ],
        );
        let got = result(&out);
        generation += 1;
        assert_eq!(got["reservation"]["generation"], json!(generation));
    }
    w.sql(&end_lease);
    let out = w.card(
        Some(&sid(13)),
        &[
            "reclaim",
            &card,
            "--generation",
            &generation.to_string(),
            "--by",
            "leader",
            "--reason",
            "the holder is gone",
        ],
    );
    let (kind, message) = refusal(&out);
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("reclaim limit"), "{message}");
}

/// SPEC-20261206-lane-restart-takeover AC-3 (REQ-5): an adoption records the pid and the start of
/// the host process whose session record names the adopting session; with no readable record the
/// field is blank and the adoption still goes through.
#[test]
fn holder_process_adopt_records_the_host_process_of_the_adopter() {
    let w = world();
    let card = w.cleared_lane();
    let mut host = Command::new("sleep")
        .arg("30")
        .stdin(Stdio::null())
        .spawn()
        .expect("start sleep");
    let start = {
        let out = Command::new("ps")
            .args(["-p", &host.id().to_string(), "-o", "lstart="])
            .env("LC_ALL", "C")
            .env("TZ", "UTC")
            .output()
            .expect("run ps");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let dir = w.home.path().join(".claude").join("sessions");
    fs::create_dir_all(&dir).unwrap();
    let record = json!({"sessionId": sid(2), "pid": host.id(), "procStart": start});
    fs::write(
        dir.join(format!("{}.json", host.id())),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();

    result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    let _ = host.kill();
    let _ = host.wait();
    let events = w.events_of("card.adopt");
    let p: Value = serde_json::from_str(events[0][2].as_str().unwrap()).unwrap();
    assert_eq!(
        p["host_process"],
        json!({"pid": host.id(), "start": start}),
        "{p}"
    );

    // No host record: the field is blank and the next adoption is not refused for it.
    let w = world();
    let card = w.cleared_lane();
    result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    let events = w.events_of("card.adopt");
    let p: Value = serde_json::from_str(events[0][2].as_str().unwrap()).unwrap();
    assert!(p["host_process"].is_null(), "{p}");
    assert!(p.get("host_process").is_some(), "the key is written: {p}");
}

// ---- a resumed lane (SPEC-20261214-gone-holder-handover) ---------------------------------------

/// A helper process that is ended and waited for when it goes out of scope.
struct Reaped(Child);

impl Drop for Reaped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A process that stands for a host: a shell that waits on its input, started with `args` after
/// its script, so `ps -o command=` shows them.
fn host_process(args: &[&str]) -> Reaped {
    Reaped(
        Command::new("sh")
            .args(["-c", "read line", "sh"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start sh"),
    )
}

/// The start of process `pid` in the form the host writes to its session record.
fn process_start_utc(pid: u32) -> String {
    let out = Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "lstart="])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .expect("run ps");
    assert!(out.status.success(), "ps -p {pid}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

impl World {
    /// The host's session record folder under the temporary HOME: the default config root.
    fn host_sessions(&self) -> PathBuf {
        self.home.path().join(".claude").join("sessions")
    }

    /// The host session record of `process`, naming `session`; a second call for the same process
    /// rewrites it, as the host does after a /clear.
    fn host_record(&self, session: &str, process: &Reaped) -> PathBuf {
        fs::create_dir_all(self.host_sessions()).unwrap();
        let pid = process.0.id();
        let path = self.host_sessions().join(format!("{pid}.json"));
        let record = json!({"sessionId": session, "pid": pid, "procStart": process_start_utc(pid)});
        fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
        path
    }

    /// `sid(1)` holds a card in `wt_a`; the lane's entry records another session and another
    /// worktree, so the registry proves nothing for the resumed session `sid(2)`.
    fn resumed_lane(&self) -> String {
        let card = self.taken(&sid(1), &self.wt_a, "lane-a", "src/lane/");
        self.forged_entry(NAME, &sid(3), Some(&self.wt_b), &[]);
        card
    }

    /// The payload of the one `card.adopt` event.
    fn adopt_payload(&self) -> Value {
        let events = self.events_of("card.adopt");
        assert_eq!(events.len(), 1, "{events:?}");
        serde_json::from_str(events[0][2].as_str().unwrap()).unwrap()
    }
}

/// SPEC-20261214-gone-holder-handover AC-4 (REQ-6, REQ-10): a restarted lane whose entry records
/// another worktree than the running one adopts by its `previous_sessions`, and the event says so.
#[test]
fn resumed_lane_entry_for_another_worktree_is_adopted() {
    let w = world();
    let card = w.cleared_lane();
    let mut entry = w.entry(NAME);
    entry["worktree"] = json!(w.wt_b.to_str().unwrap());
    w.write_entry(NAME, &entry);
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));
    assert_eq!(got["worktree"], json!(w.wt_a.to_str().unwrap()));
    assert_eq!(got["lane"], json!(NAME));
    assert_eq!(w.adopt_payload()["proof"], json!("previous-sessions"));
}

/// SPEC-20261214-gone-holder-handover AC-5 (REQ-7, REQ-8, REQ-10): a session whose own host
/// process was started with the holder to resume adopts the card, though no entry is its own and
/// the lane's entry records another id and another worktree.
#[test]
fn resumed_lane_adopts_with_a_resume_argument() {
    let holder = sid(1);
    let joined = format!("--resume={holder}");
    for args in [
        vec!["--resume", holder.as_str()],
        vec![joined.as_str()],
        vec!["-r", holder.as_str()],
    ] {
        let w = world();
        let card = w.resumed_lane();
        let host = host_process(&args);
        w.host_record(&sid(2), &host);
        let got = result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
        assert_eq!(got["reservation"]["holder"], json!(sid(2)), "{args:?}");
        assert_eq!(got["reservation"]["generation"], json!(2), "{args:?}");
        let p = w.adopt_payload();
        assert_eq!(p["proof"], json!("resume-argument"), "{args:?}: {p}");
        assert_eq!(p["lane"], json!(sid(2)), "no entry of its own: {p}");
        assert_eq!(p["previous_sessions"], json!([]), "{p}");
    }
}

/// SPEC-20261214-gone-holder-handover AC-5 (REQ-7, REQ-10): the same host process under a new
/// session id is the same lane: its pid and start are the ones recorded for the holder.
#[test]
fn resumed_lane_adopts_in_the_same_process_after_a_new_id() {
    let w = world();
    let host = host_process(&[]);
    w.host_record(&sid(1), &host);
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    // After the /clear the same process writes the new session id into its record.
    w.host_record(&sid(2), &host);
    w.forged_entry(NAME, &sid(2), Some(&w.wt_b), &[]);
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));
    let p = w.adopt_payload();
    assert_eq!(p["proof"], json!("host-process"), "{p}");
    assert_eq!(p["lane"], json!(NAME), "{p}");
}

/// SPEC-20261214-gone-holder-handover AC-6 (REQ-8, REQ-9): a command line that resumes another
/// session, or only mentions the holder, proves nothing.
#[test]
fn resumed_lane_refused_for_another_resumed_id() {
    let w = world();
    let card = w.resumed_lane();
    let before = w.dump();
    let holder = sid(1);
    let other = sid(7);
    let joined_other = format!("--resume={other}");
    let longer = format!("--resume={holder}0");
    for args in [
        vec!["--resume", other.as_str()],
        vec![joined_other.as_str()],
        vec!["-r", other.as_str()],
        vec![longer.as_str()],
        vec!["--resume"],
        vec![holder.as_str()],
        vec!["--session", holder.as_str()],
    ] {
        let host = host_process(&args);
        let record = w.host_record(&sid(2), &host);
        let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
        let message = w.refused_with(&format!("{args:?}"), out, "not_same_lane", &before);
        assert!(message.contains("does not resume"), "{args:?}: {message}");
        fs::remove_file(record).unwrap();
    }
}

/// SPEC-20261214-gone-holder-handover AC-6 (REQ-7, REQ-9): another process than the one recorded
/// for the holder, and the recorded pid with another start, prove nothing.
#[test]
fn resumed_lane_refused_for_another_process_than_the_recorded_one() {
    let w = world();
    let holders = host_process(&[]);
    let record = w.host_record(&sid(1), &holders);
    let card = w.taken(&sid(1), &w.wt_a, "lane-a", "src/lane/");
    fs::remove_file(record).unwrap();
    let callers = host_process(&[]);
    w.host_record(&sid(2), &callers);
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("another process", out, "not_same_lane", &before);

    // The newest record of the holder names the caller's pid with another start: a reused pid.
    w.sql(&format!(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES ('renew:reused', unixepoch(), 'test', {}, 'renew', \
         '{{\"generation\":1,\"holder\":\"{}\",\"host_process\":{{\"pid\":{},\
         \"start\":\"Mon Jan  1 00:00:00 2001\"}}}}')",
        card_number(&card),
        sid(1),
        callers.0.id()
    ));
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("a reused pid", out, "not_same_lane", &before);
}

/// SPEC-20261214-gone-holder-handover AC-6 (REQ-7, REQ-9): without a host record of the calling
/// session's own running process there is no command line to read.
#[test]
fn resumed_lane_refused_without_the_callers_host_record() {
    let w = world();
    let card = w.resumed_lane();
    let before = w.dump();
    let holder = sid(1);
    let host = host_process(&["--resume", &holder]);
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("no record", out, "not_same_lane", &before);

    // The record of another session does not stand for the caller.
    w.host_record(&sid(8), &host);
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("another session's record", out, "not_same_lane", &before);

    // A record whose start is not the running process's start is a reused pid.
    let path = w.host_record(&sid(2), &host);
    let record =
        json!({"sessionId": sid(2), "pid": host.0.id(), "procStart": "Mon Jan  1 00:00:00 2001"});
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("a reused pid", out, "not_same_lane", &before);

    w.host_record(&sid(2), &host);
    result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
}

/// SPEC-20261214-gone-holder-handover AC-6 (REQ-8, REQ-9): a host record that names the holder for
/// a running process, or a record that cannot be read, shows the holder is not proven gone.
#[test]
fn resumed_lane_refused_while_a_host_record_names_the_holder() {
    let w = world();
    let card = w.resumed_lane();
    let holder = sid(1);
    let host = host_process(&["--resume", &holder]);
    w.host_record(&sid(2), &host);
    let before = w.dump();

    let holders = host_process(&[]);
    let record = w.host_record(&sid(1), &holders);
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("a running holder", out, "holder_registered", &before);
    fs::remove_file(record).unwrap();

    let broken = w.host_sessions().join("999999.json");
    fs::write(&broken, "{").unwrap();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    w.refused_with("an unreadable record", out, "holder_registered", &before);
    fs::remove_file(broken).unwrap();

    result(&w.adopt(&w.wt_a, &sid(2), &card, "1"));
}

/// SPEC-20261214-gone-holder-handover AC-6 (REQ-8, REQ-9): an entry that names the holder as its
/// session refuses on the process proof too.
#[test]
fn resumed_lane_refused_when_an_entry_names_the_holder() {
    let w = world();
    let card = w.resumed_lane();
    let holder = sid(1);
    let host = host_process(&["--resume", &holder]);
    w.host_record(&sid(2), &host);
    w.forged_entry("agent-3", &sid(1), Some(&w.wt_a), &[]);
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    let message = w.refused_with("an entry", out, "holder_registered", &before);
    assert!(message.contains("agent-3"), "{message}");
}

/// SPEC-20261214-gone-holder-handover AC-6 (REQ-8, REQ-9): the process proof adopts only from the
/// worktree the reservation records.
#[test]
fn resumed_lane_refused_from_another_worktree() {
    let w = world();
    let card = w.resumed_lane();
    let holder = sid(1);
    let host = host_process(&["--resume", &holder]);
    w.host_record(&sid(2), &host);
    let before = w.dump();
    let out = w.adopt(&w.wt_b, &sid(2), &card, "1");
    w.refused_with("another worktree", out, "other_worktree", &before);
}

/// SPEC-20261214-gone-holder-handover AC-6 (REQ-9): a command-line lookup that does not end is
/// ended at its time limit and refuses. The `ps` on the PATH of this call hangs for that lookup
/// and passes every other one to the real `ps`.
#[test]
fn resumed_lane_refused_when_ps_does_not_answer() {
    use std::os::unix::fs::PermissionsExt as _;
    let mut w = world();
    let card = w.resumed_lane();
    let holder = sid(1);
    let host = host_process(&["--resume", &holder]);
    w.host_record(&sid(2), &host);
    let stand_in = w.host.path().join("stand-in");
    fs::create_dir_all(&stand_in).unwrap();
    let ps = stand_in.join("ps");
    fs::write(
        &ps,
        "#!/bin/sh\ncase \"$*\" in *command=*) exec sleep 60 ;; esac\nexec /bin/ps \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&ps, fs::Permissions::from_mode(0o755)).unwrap();
    let mut path_env = stand_in.into_os_string();
    path_env.push(":");
    path_env.push(&w.path_env);
    w.path_env = path_env;
    let before = w.dump();
    let started = std::time::Instant::now();
    let out = w.adopt(&w.wt_a, &sid(2), &card, "1");
    let message = w.refused_with("a hung ps", out, "not_same_lane", &before);
    assert!(message.contains("did not end within"), "{message}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(45),
        "the lookup was not ended at its limit: {:?}",
        started.elapsed()
    );
}

/// The words of `text` with every run of blanks and line breaks as one space.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The long help of `moai card <command>`.
fn card_help(command: &str) -> String {
    let home = TempHome::new();
    let out = home
        .command(&["card", command, "--help"])
        .stdin(Stdio::null())
        .output()
        .expect("run moai");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    flat(&String::from_utf8_lossy(&out.stdout))
}

/// SPEC-20261214-gone-holder-handover AC-7 (REQ-11): the lane restart paragraph says to adopt in
/// every card worktree also when `--continue` is refused.
#[test]
fn resumed_lane_text_the_agent_workflow_adopts_when_continue_is_refused() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai/workflows/agent.md");
    let text = flat(&fs::read_to_string(path).unwrap());
    let sentence = "A refused `--continue` does not stop this: run \
                    `moai card adopt <card> --generation <g>` in each card's worktree anyway";
    assert!(text.contains(sentence), "{sentence}");
}

/// SPEC-20261214-gone-holder-handover AC-7 (REQ-12): the help of `card release` names the absent
/// holder proof.
#[test]
fn resumed_lane_text_the_release_help_names_the_absent_holder() {
    let help = card_help("release");
    let words = "for a holder with no recorded host process, no host record or registry entry \
                 shows the holder";
    assert!(help.contains(words), "{help}");
}

/// SPEC-20261214-gone-holder-handover AC-7 (REQ-12): the help of `card adopt` names the two new
/// proofs and the event field.
#[test]
fn resumed_lane_text_the_adopt_help_names_the_process_proofs() {
    let help = card_help("adopt");
    for words in [
        "this session's host process is the one recorded for the holder",
        "`--resume <holder>`",
        "the `proof`",
    ] {
        assert!(help.contains(words), "{words}: {help}");
    }
}
