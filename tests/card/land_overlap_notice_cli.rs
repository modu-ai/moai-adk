//! The overlap notice of waiting heads (SPEC-20261218-land-overlap-notice): the entries of one
//! head against the other waiting heads (`overlap::head_pairs`) and the queue's separation of a
//! head that conflicts with an earlier one (`overlap::split_conflicting`, group sizing on the
//! heads that stay). Every test runs on a temporary git repository; nothing touches a real
//! ledger or home.
//!
//! The repository: `main` holds `tip`, a twelve-line file `notes.txt`; each head is cut from the
//! tip and changes one line of that file.

#![cfg(unix)]

use crate::common;
use moai_cli::card::land::queue;
use moai_cli::card::overlap;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const FILE: &str = "notes.txt";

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

/// A repository whose `main` holds the twelve-line file, and the tip commit.
fn repo() -> (TempDir, String) {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    let lines: Vec<String> = (1..=12).map(|n| format!("line {n}")).collect();
    fs::write(dir.path().join(FILE), lines.join("\n") + "\n").unwrap();
    git(dir.path(), &["add", FILE]);
    git(dir.path(), &["commit", "-q", "-m", "tip"]);
    let tip = git(dir.path(), &["rev-parse", "HEAD"]);
    (dir, tip)
}

/// A head cut from `tip` that rewrites line `n` of the file as `text`.
fn head(dir: &Path, tip: &str, name: &str, n: usize, text: &str) -> String {
    git(dir, &["checkout", "-q", "-b", name, tip]);
    let body = fs::read_to_string(dir.join(FILE)).unwrap();
    let lines: Vec<String> = body
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if i + 1 == n {
                text.to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    fs::write(dir.join(FILE), lines.join("\n") + "\n").unwrap();
    git(dir, &["commit", "-q", "-a", "-m", name]);
    let head = git(dir, &["rev-parse", "HEAD"]);
    git(dir, &["checkout", "-q", "main"]);
    head
}

fn pair(card: &str, head: &str) -> (String, String) {
    (card.to_string(), head.to_string())
}

fn entry<'a>(entries: &'a [serde_json::Value], card: &str) -> &'a serde_json::Value {
    entries
        .iter()
        .find(|e| e["card"] == card)
        .unwrap_or_else(|| panic!("no entry for {card} in {entries:?}"))
}

/// AC-1 (REQ-1): the same line is a `conflict` that names the paths; different lines of one file
/// are `clean` and still name the shared file.
#[test]
fn waiting_overlaps_name_a_conflict_and_a_shared_file() {
    let (dir, tip) = repo();
    let a = head(dir.path(), &tip, "a", 2, "from a");
    let b = head(dir.path(), &tip, "b", 2, "from b");
    let c = head(dir.path(), &tip, "c", 9, "from c");
    let others = vec![pair("C-2", &b), pair("C-3", &c)];
    let entries = overlap::head_pairs(dir.path(), &tip, ("C-1", &a), &others);
    assert_eq!(entries.len(), 2, "{entries:?}");
    let conflict = entry(&entries, "C-2");
    assert_eq!(conflict["merge"], "conflict");
    assert_eq!(conflict["head"], b);
    assert_eq!(conflict["conflict_paths"], serde_json::json!([FILE]));
    assert_eq!(conflict["same"], serde_json::json!([FILE]));
    let shared = entry(&entries, "C-3");
    assert_eq!(shared["merge"], "clean");
    assert_eq!(shared["same"], serde_json::json!([FILE]));
    assert!(shared.get("conflict_paths").is_none(), "{shared}");
}

/// AC-2 (REQ-2): a head that names no commit is `unjudged` with a reason, and the call answers a
/// list; a head that overlaps nothing is not listed (REQ-8).
#[test]
fn an_unreadable_head_is_unjudged_not_an_error() {
    let (dir, tip) = repo();
    let a = head(dir.path(), &tip, "a", 2, "from a");
    let others = vec![pair("C-2", "not-a-commit-id")];
    let entries = overlap::head_pairs(dir.path(), &tip, ("C-1", &a), &others);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0]["card"], "C-2");
    assert_eq!(entries[0]["merge"], "unjudged");
    assert!(
        entries[0]["reason"].as_str().is_some_and(|r| !r.is_empty()),
        "{entries:?}"
    );
    // An unreadable own head names every other card as unjudged.
    let own_bad = overlap::head_pairs(dir.path(), &tip, ("C-1", "nope"), &[pair("C-2", &a)]);
    assert_eq!(own_bad.len(), 1, "{own_bad:?}");
    assert_eq!(own_bad[0]["merge"], "unjudged");
    // No other head: an empty list.
    assert!(overlap::head_pairs(dir.path(), &tip, ("C-1", &a), &[]).is_empty());
}

/// AC-3 (REQ-3, REQ-4): of three heads where the second conflicts with the first, the second
/// leaves and is named with the first card, the paths and the next step.
#[test]
fn the_queue_leaves_a_conflicting_head_out_and_names_it() {
    let (dir, tip) = repo();
    let a = head(dir.path(), &tip, "a", 2, "from a");
    let b = head(dir.path(), &tip, "b", 2, "from b");
    let c = head(dir.path(), &tip, "c", 9, "from c");
    let queue = vec![pair("C-1", &a), pair("C-2", &b), pair("C-3", &c)];
    let (kept, left_out) = overlap::split_conflicting(dir.path(), &queue);
    assert_eq!(kept, vec![0, 2]);
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    let out = &left_out[0];
    assert_eq!(out["card"], "C-2");
    assert_eq!(out["head"], b);
    assert_eq!(out["land_after"], serde_json::json!(["C-1"]));
    assert_eq!(out["conflict_paths"], serde_json::json!([FILE]));
    let reason = out["reason"].as_str().unwrap();
    assert!(
        reason.starts_with("overlap: conflicts with C-1 on ") && reason.contains(FILE),
        "{reason}"
    );
    let next = out["next"].as_str().unwrap();
    assert!(
        next.contains("C-1")
            && next.contains("moai card land C-2")
            && next.contains("--resolve-tree"),
        "{next}"
    );
}

/// AC-4 (REQ-5, REQ-9): a clean pair that shares a file stays together, and an unjudged pair stays
/// in the groups.
#[test]
fn a_clean_pair_that_shares_a_file_stays_together() {
    let (dir, tip) = repo();
    let a = head(dir.path(), &tip, "a", 2, "from a");
    let c = head(dir.path(), &tip, "c", 9, "from c");
    let (kept, left_out) =
        overlap::split_conflicting(dir.path(), &[pair("C-1", &a), pair("C-3", &c)]);
    assert_eq!(kept, vec![0, 1]);
    assert!(left_out.is_empty(), "{left_out:?}");
    let (kept, left_out) = overlap::split_conflicting(
        dir.path(),
        &[pair("C-1", &a), pair("C-4", "not-a-commit-id")],
    );
    assert_eq!(kept, vec![0, 1]);
    assert!(left_out.is_empty(), "{left_out:?}");
    // The queue's sizing keeps both heads in one group.
    let (_, sizes, _) = queue::sized_groups(dir.path(), &[pair("C-1", &a), pair("C-3", &c)]);
    assert_eq!(sizes, vec![2]);
}

/// AC-6 (REQ-7): of five heads where one is left out, the groups are sized on four.
#[test]
fn a_left_out_head_does_not_count_in_the_group_sizes() {
    let (dir, tip) = repo();
    let a = head(dir.path(), &tip, "a", 2, "from a");
    let b = head(dir.path(), &tip, "b", 2, "from b");
    let c = head(dir.path(), &tip, "c", 5, "from c");
    let d = head(dir.path(), &tip, "d", 8, "from d");
    let e = head(dir.path(), &tip, "e", 11, "from e");
    let queued = vec![
        pair("C-1", &a),
        pair("C-2", &b),
        pair("C-3", &c),
        pair("C-4", &d),
        pair("C-5", &e),
    ];
    let (kept, sizes, left_out) = queue::sized_groups(dir.path(), &queued);
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0]["card"], "C-2");
    assert_eq!(kept, vec![0, 2, 3, 4]);
    // Four heads in one group, not five.
    assert_eq!(sizes, vec![4]);
}

// ---- the CLI: `card review` answers `waiting_overlaps`, `card land-queue` answers `overlaps` -----

use common::home::TempHome;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const PROFILE: &str = "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}";

fn result(out: &Output) -> Value {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// A temporary home and repository: `main` and `integ` hold the tip, the leader session is
/// registered, and every card is run through the real binary.
struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    tip: String,
    events: std::cell::Cell<u32>,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        moai_cli::ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        let lines: Vec<String> = (1..=12).map(|n| format!("line {n}")).collect();
        fs::write(project.join(FILE), lines.join("\n") + "\n").unwrap();
        git(&project, &["add", FILE]);
        git(&project, &["commit", "-q", "-m", "tip"]);
        let tip = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["branch", "integ", &tip]);
        let cfg = moai_cli::state_root::path(&project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, PROFILE).unwrap();
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            tip,
            events: std::cell::Cell::new(0),
        };
        // A leader stands on the integration branch while it registers (SPEC-20270101-leader-
        // contract REQ-2): `HEAD` names `integ` for this call only; no branch or file changes.
        let head = git(&w.project, &["symbolic-ref", "HEAD"]);
        git(&w.project, &["symbolic-ref", "HEAD", "refs/heads/integ"]);
        let out = w.run(
            Some(S_LEAD),
            &[
                "session-register",
                &w.p,
                "--name",
                "leader",
                "--mode",
                "leader",
            ],
        );
        git(&w.project, &["symbolic-ref", "HEAD", head.trim()]);
        assert_eq!(out.status.code(), Some(0), "{:?}", out);
        w
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.env("LC_ALL", "C").stdin(Stdio::null());
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all)
    }

    /// A card taken by `session` under its own scope; returns its name. The card stays in `doing`.
    fn taken(&self, session: &str, scope: &str) -> String {
        let added = result(&self.card(
            None,
            &[
                "add", "--title", "fixture", "--kind", "task", "--scope", scope, "--ac", "one",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        result(&self.card(Some(session), &["take", &name]));
        name
    }

    fn review(&self, session: &str, card: &str) -> Value {
        result(&self.card(Some(session), &["review", card, "--generation", "1"]))
    }

    /// A PASS verdict event of `head`, written as `card verdict` writes it.
    fn verdict(&self, card: &str, head: &str) {
        let conn =
            Connection::open(moai_cli::ledger::ledger_path(self.home.path(), "demo").unwrap())
                .unwrap();
        let base = git(&self.project, &["rev-parse", &format!("{head}^")]);
        let payload = json!({
            "head": head, "base": base, "verdict": "pass", "tier": 1,
            "evidence": "the fixture's evidence",
            "receipt": {"head": head, "steps": [{"name": "test", "exit": 0}]},
            "reviewer": S_AUD,
        });
        self.events.set(self.events.get() + 1);
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.verdict', ?4)",
            rusqlite::params![
                format!("test-verdict-{}", self.events.get()),
                S_AUD,
                card.trim_start_matches("C-").parse::<i64>().unwrap(),
                payload.to_string()
            ],
        )
        .unwrap();
    }

    fn event_count(&self) -> i64 {
        let conn =
            Connection::open(moai_cli::ledger::ledger_path(self.home.path(), "demo").unwrap())
                .unwrap();
        conn.query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap()
    }
}

/// A head cut from `tip` that adds the new file `file`.
fn head_file(dir: &Path, tip: &str, name: &str, file: &str) -> String {
    git(dir, &["checkout", "-q", "-b", name, tip]);
    fs::write(dir.join(file), "new\n").unwrap();
    git(dir, &["add", file]);
    git(dir, &["commit", "-q", "-m", name]);
    let head = git(dir, &["rev-parse", "HEAD"]);
    git(dir, &["checkout", "-q", "main"]);
    head
}

/// AC-8 (REQ-1, REQ-2): `card review` of a card whose head conflicts with the head of a card that
/// already waits answers `waiting_overlaps` with that card, the merge `conflict` and the path.
#[test]
fn the_review_answer_carries_the_waiting_overlap() {
    let w = World::new();
    let a = head(&w.project, &w.tip, "a", 2, "from a");
    let b = head(&w.project, &w.tip, "b", 2, "from b");
    let card_a = w.taken(S_A, "apps/a/");
    let card_b = w.taken(S_B, "apps/b/");
    w.review(S_A, &card_a);
    w.verdict(&card_a, &a);
    w.verdict(&card_b, &b);
    let answer = w.review(S_B, &card_b);
    let overlaps = answer["waiting_overlaps"]
        .as_array()
        .unwrap_or_else(|| panic!("no waiting_overlaps list in {answer}"));
    assert_eq!(overlaps.len(), 1, "{answer}");
    let entry = &overlaps[0];
    assert_eq!(entry["card"], json!(card_a), "{answer}");
    assert_eq!(entry["head"], json!(a), "{answer}");
    assert_eq!(entry["merge"], "conflict", "{answer}");
    assert_eq!(entry["conflict_paths"], json!([FILE]), "{answer}");
}

/// AC-7 (REQ-8): heads that change different files leave `waiting_overlaps` an empty list.
#[test]
fn a_review_with_no_overlap_answers_an_empty_list() {
    let w = World::new();
    let a = head_file(&w.project, &w.tip, "a", "only-a.txt");
    let b = head_file(&w.project, &w.tip, "b", "only-b.txt");
    let card_a = w.taken(S_A, "apps/a/");
    let card_b = w.taken(S_B, "apps/b/");
    w.review(S_A, &card_a);
    w.verdict(&card_a, &a);
    w.verdict(&card_b, &b);
    let answer = w.review(S_B, &card_b);
    assert_eq!(answer["waiting_overlaps"], json!([]), "{answer}");
}

/// AC-5 (REQ-3, REQ-4, REQ-6): `card land-queue --preflight` names the later of two conflicting
/// heads under `overlaps` and writes nothing: the ledger holds the same events and git the same refs.
#[test]
fn the_preflight_names_overlaps_and_writes_nothing() {
    let w = World::new();
    let a = head(&w.project, &w.tip, "a", 2, "from a");
    let b = head(&w.project, &w.tip, "b", 2, "from b");
    let card_a = w.taken(S_A, "apps/a/");
    let card_b = w.taken(S_B, "apps/b/");
    w.review(S_A, &card_a);
    w.review(S_B, &card_b);
    w.verdict(&card_a, &a);
    w.verdict(&card_b, &b);
    let events = w.event_count();
    let refs = git(&w.project, &["for-each-ref"]);
    let answer = result(&w.card(
        Some(S_LEAD),
        &["land-queue", "--by", "leader", "--preflight"],
    ));
    let overlaps = answer["overlaps"].as_array().unwrap();
    assert_eq!(overlaps.len(), 1, "{answer}");
    assert_eq!(overlaps[0]["card"], json!(card_b), "{answer}");
    assert_eq!(overlaps[0]["land_after"], json!([card_a]), "{answer}");
    assert_eq!(answer["writes"], json!(false), "{answer}");
    assert_eq!(w.event_count(), events, "the preflight wrote an event");
    assert_eq!(git(&w.project, &["for-each-ref"]), refs);
}
