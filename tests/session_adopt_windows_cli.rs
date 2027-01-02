//! SPEC-20261221-adopt-windows-path: `moai card adopt` compares the worktree a reservation
//! records with the running one through one path comparison, so a folder spelled with the
//! Windows verbatim prefix (`\\?\D:\…`), another drive-letter case or `/` separators is the same
//! folder, and a really different or missing folder still refuses with `other_worktree`.
//!
//! Every command runs against a temporary HOME and a temporary git repository with real linked
//! worktrees; the real home folder and the real session registry are never read or written. The
//! `adopt_pair_` tests run on every OS (on Unix they protect the refusals the fix must keep); the
//! `windows_` tests run only on Windows, where `fs::canonicalize` answers the verbatim prefix.
mod common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const NAME: &str = "agent-1";
const LEADER: &str = "leader-demo";

/// A well-formed host session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

struct World {
    home: TempHome,
    #[allow(dead_code)] // keeps the worktrees' folder alive
    host: tempfile::TempDir,
    project: PathBuf,
    /// The lane's worktree: a linked worktree of `project`. Canonical, so on Windows its text
    /// carries the verbatim prefix.
    wt_a: PathBuf,
    /// Another worktree of the same clone.
    wt_b: PathBuf,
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
    let mut worktrees = Vec::new();
    for name in ["lane-a", "lane-b"] {
        let path = base.join(name);
        git_in(
            &project,
            &["worktree", "add", "-q", "-b", name, path.to_str().unwrap()],
        );
        worktrees.push(fs::canonicalize(path).unwrap());
    }
    World {
        home,
        host,
        project,
        wt_b: worktrees.pop().unwrap(),
        wt_a: worktrees.pop().unwrap(),
    }
}

impl World {
    /// `moai <args>` in `cwd` as the host session `session`.
    fn run(&self, cwd: &Path, session: &str, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env("PATH", common::git::path_env())
            .env(SESSION_VAR, session)
            .current_dir(cwd)
            .stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    /// `moai card <args> --project <project>`, run in `cwd` as `session`.
    fn card_in(&self, cwd: &Path, session: &str, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(cwd, session, &all)
    }

    fn adopt(&self, cwd: &Path, session: &str, card: &str) -> Output {
        self.card_in(cwd, session, &["adopt", card, "--generation", "1"])
    }

    /// `moai session-register <project> --name <name> <extra…>` from `cwd` as `session`.
    fn register(&self, cwd: &Path, session: &str, name: &str, extra: &[&str]) -> Output {
        let project = self.project.to_str().unwrap();
        let mut args = vec!["session-register", project, "--name", name];
        args.extend_from_slice(extra);
        self.run(cwd, session, &args)
    }

    /// A ready card with one criterion taken by `holder`, its reservation recording `worktree`
    /// as the given text.
    fn taken(&self, holder: &str, worktree: &str, branch: &str, scope: &str) -> String {
        let added = result(&self.card_in(
            &self.project,
            holder,
            &["add", "--title", "t", "--scope", scope, "--ac", "one"],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card_in(&self.project, holder, &["ready", &name]));
        result(&self.card_in(
            &self.project,
            holder,
            &["take", &name, "--worktree", worktree, "--branch", branch],
        ));
        name
    }

    /// The lane `NAME` of session `sid(1)` in `wt_a` holds a card recording `recorded`; a /clear
    /// then brings `sid(2)` into the same worktree under the same name.
    fn cleared_lane(&self, recorded: &str) -> String {
        let card = self.taken(&sid(1), recorded, "lane-a", "src/lane/");
        result(&self.register(&self.wt_a, &sid(1), NAME, &[]));
        let v = result(&self.register(&self.wt_a, &sid(2), NAME, &["--continue"]));
        assert_eq!(v["status"], json!("continued"), "{v}");
        card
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
        let mut out = Vec::new();
        for table in [
            "card",
            "card_ac",
            "card_note",
            "reservation",
            "reservation_scope",
            "event",
        ] {
            for r in self.rows(&format!("SELECT * FROM {table} ORDER BY 1, 2")) {
                out.push(format!("{table}:{r}"));
            }
        }
        out
    }

    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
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

    fn entry(&self, name: &str) -> Value {
        let path = moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .unwrap()
            .unwrap_or_else(|| panic!("no registry entry for {name}"));
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    /// A refusal of `code` for `out`: kind `conflict`, the code word in the message, and the
    /// ledger exactly as `before`. Returns the message.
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

/// REQ-3: the worktree a reservation records is the running one spelled another way (a `.`
/// segment), so the adoption goes through; and the worktree the entry reports is the running one.
#[test]
fn adopt_pair_the_same_worktree_spelled_with_a_dot_segment_is_adopted() {
    let w = world();
    let spelled = w.wt_a.join(".");
    let card = w.cleared_lane(spelled.to_str().unwrap());
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)));
    assert_eq!(got["reservation"]["generation"], json!(2));
    assert_eq!(
        got["worktree"],
        json!(common::git::plain(w.wt_a.to_str().unwrap()))
    );
}

/// REQ-4: a reservation that records another worktree of the clone is still refused with
/// `other_worktree`, and the ledger is as it was.
#[test]
fn adopt_pair_another_worktree_is_refused() {
    let w = world();
    let card = w.cleared_lane(w.wt_b.to_str().unwrap());
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card);
    let message = w.refused_with("another worktree", out, "other_worktree", &before);
    assert!(message.contains("another worktree"), "{message}");
}

/// REQ-4: a recorded worktree that cannot be resolved is refused with `other_worktree`, never
/// adopted, and nothing is written.
#[test]
fn adopt_pair_a_missing_worktree_is_refused() {
    let w = world();
    let missing = w.host.path().join("never-made");
    let card = w.cleared_lane(missing.to_str().unwrap());
    let before = w.dump();
    let out = w.adopt(&w.wt_a, &sid(2), &card);
    let message = w.refused_with("a missing worktree", out, "other_worktree", &before);
    assert!(message.contains("cannot be resolved"), "{message}");
}

/// REQ-7 and SPEC AC-6: a restarted leader. The ended `leader` entry records the primary
/// checkout; the new session's `--continue` from there keeps the mode `leader` and lists the old
/// session; `card adopt` from the card's worktree then takes the old session's card over.
#[test]
fn adopt_pair_restarted_leader_adopts_the_card_of_the_old_session() {
    let w = world();
    result(&w.register(
        &w.project,
        &sid(1),
        LEADER,
        &["--mode", "leader", "--now", "2020-01-01T00:00:00Z"],
    ));
    // The leader registers before it holds the card (SPEC-20270101-leader-contract REQ-2); its
    // lease has ended, so `card take` does not see a confirmed leader.
    let card = w.taken(&sid(1), w.wt_a.to_str().unwrap(), "lane-a", "src/lane/");

    let continued = result(&w.register(&w.project, &sid(2), LEADER, &["--continue"]));
    assert_eq!(continued["status"], json!("continued"), "{continued}");
    let entry = w.entry(LEADER);
    assert_eq!(entry["mode"], json!("leader"), "the mode stays: {entry}");
    assert_eq!(entry["session"], json!(sid(2)), "{entry}");
    assert_eq!(entry["previous_sessions"], json!([sid(1)]), "{entry}");

    let got = result(&w.adopt(&w.wt_a, &sid(2), &card));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)), "{got}");
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");
    assert_eq!(got["lane"], json!(LEADER), "{got}");
}

/// REQ-7 and D-2: a `leader` entry whose lease has not ended is not taken over: `--continue` is
/// refused, the registry and the ledger stay as they were, and the new session cannot adopt.
#[test]
fn adopt_pair_restarted_leader_live_entry_is_refused_at_continue() {
    let w = world();
    result(&w.register(&w.project, &sid(1), LEADER, &["--mode", "leader"]));
    // A leader takes no card (SPEC-20270101-leader-contract REQ-6): another session takes it and
    // the fixture rewrites the holder to the leader's session.
    let card = w.taken(&sid(9), w.wt_a.to_str().unwrap(), "lane-a", "src/lane/");
    let mut l = ledger::open_write(w.home.path(), "demo").unwrap();
    l.with_write_tx(|tx, _| {
        let rewrite = format!(
            "UPDATE reservation SET holder = '{}' WHERE status = 'held'",
            sid(1)
        );
        tx.execute_batch(&rewrite)?;
        Ok(())
    })
    .unwrap();
    drop(l);
    let registry = w.registry_bytes();
    let ledger_before = w.dump();

    let out = w.register(&w.project, &sid(2), LEADER, &["--continue"]);
    let (kind, message) = refusal(&out);
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("live leader entry"), "{message}");
    assert_eq!(w.registry_bytes(), registry, "the refusal writes nothing");
    assert_eq!(w.dump(), ledger_before, "the ledger is as it was");

    let out = w.adopt(&w.wt_a, &sid(2), &card);
    w.refused_with(
        "a new session of a live leader",
        out,
        "not_same_lane",
        &ledger_before,
    );
}

/// REQ-5, REQ-6: `session-register --continue` from another worktree of the clone is accepted
/// when a held card of the lane records that worktree (the control), and is refused with the
/// entry's "records another worktree" answer when the recorded path cannot be resolved: an
/// unresolvable path is never read as the running folder.
#[test]
fn adopt_pair_session_register_does_not_accept_an_unresolvable_card_worktree() {
    // Control: the held card records `wt_b`, so a continuation from `wt_b` is accepted.
    let w = world();
    w.taken(&sid(1), w.wt_b.to_str().unwrap(), "lane-b", "src/lane/");
    result(&w.register(&w.wt_a, &sid(1), NAME, &[]));
    let got = result(&w.register(&w.wt_b, &sid(2), NAME, &["--continue"]));
    assert_eq!(got["status"], json!("continued"), "{got}");

    // The held card records a path that does not exist: the same continuation is refused and
    // the registry is as it was.
    let w = world();
    let missing = w.host.path().join("never-made");
    w.taken(&sid(1), missing.to_str().unwrap(), "lane-b", "src/lane/");
    result(&w.register(&w.wt_a, &sid(1), NAME, &[]));
    let registry = w.registry_bytes();
    let (kind, message) = refusal(&w.register(&w.wt_b, &sid(2), NAME, &["--continue"]));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("records another worktree"), "{message}");
    assert_eq!(w.registry_bytes(), registry, "the refusal writes nothing");
}

/// REQ-1, REQ-3: on Windows `fs::canonicalize` answers the verbatim prefix (`\\?\D:\…`) while the
/// running worktree is the plain `D:\…`. The reservation records the canonical text, and the
/// adoption must still go through; before the fix it was refused with `other_worktree`.
#[cfg(windows)]
#[test]
fn windows_adopt_a_reservation_recording_the_verbatim_prefix_is_adopted() {
    let w = world();
    let recorded = w.wt_a.to_str().unwrap();
    assert!(
        recorded.starts_with(r"\\?\"),
        "the canonical path of a Windows worktree carries the verbatim prefix: {recorded}"
    );
    let card = w.cleared_lane(recorded);
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)), "{got}");
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");
}

/// REQ-2, REQ-3: the recorded worktree spelled with `/` separators and a lower-case drive letter
/// is the same folder.
#[cfg(windows)]
#[test]
fn windows_adopt_a_forward_slash_and_lower_case_drive_spelling_is_adopted() {
    let w = world();
    let plain = common::git::plain(w.wt_a.to_str().unwrap());
    let mut spelled = plain.replace('\\', "/");
    spelled[..1].make_ascii_lowercase();
    let card = w.cleared_lane(&spelled);
    let got = result(&w.adopt(&w.wt_a, &sid(2), &card));
    assert_eq!(got["reservation"]["holder"], json!(sid(2)), "{got}");
    assert_eq!(got["reservation"]["generation"], json!(2), "{got}");
}
