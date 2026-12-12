//! SPEC-20261209-card-overlap-merge-tree: the files that open cards changed, the merge judgment of
//! each pair, the `landing_overlaps` of a take and a scope, the named conflict of a batch drop and
//! the join judgment of a `stale_base` refusal.
//!
//! Every test runs on a temporary HOME and a throwaway repository whose integration branch is
//! `integ`. The cards are made by the real commands; a card's branch is a commit made on the base
//! commit with no work tree, so no checkout of the fixture holds any of them.
#![cfg(unix)]

use crate::common;
use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const WORKTREE_KEY: &str = "0123456789ab";

/// The base file: every line is its own, so two commits that change different lines merge clean
/// and two that change one line conflict.
const THREE_LINES: &str = "one\ntwo\nthree\n";

fn git(dir: &Path, args: &[&str]) -> String {
    common::git::git(dir, args)
}

fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
}

fn said(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", said(out));
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {}", said(out)));
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// The whole message of a refusal.
fn refusal_message(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(1), "{}", said(out));
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {}", said(out)));
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"].as_str().unwrap().to_string()
}

/// A session id for the holder of the n-th card.
fn session(n: usize) -> String {
    format!("aaaaaaaa-0000-4000-8000-{n:012}")
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    scripts: tempfile::TempDir,
    /// The first commit; `integ` starts on it.
    c0: String,
    /// How many cards `open_card` made.
    made: std::cell::Cell<usize>,
}

impl World {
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
        for name in ["a.txt", "b.txt", "shared.rs", "conflict.txt"] {
            fs::write(project.join(name), THREE_LINES).unwrap();
        }
        git(
            &project,
            &["add", "a.txt", "b.txt", "shared.rs", "conflict.txt"],
        );
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        let scripts = tempfile::Builder::new()
            .prefix("moai-test-overlap-")
            .tempdir()
            .unwrap();
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            scripts,
            c0,
            made: std::cell::Cell::new(0),
        };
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
            &[],
        );
        assert_eq!(out.status.code(), Some(0), "{}", said(&out));
        w
    }

    /// One `moai` child in the project folder.
    fn run(&self, session: Option<&str>, args: &[&str], extra: &[(&str, &Path)]) -> Output {
        let path = std::env::join_paths([
            real_git().parent().unwrap().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ])
        .unwrap();
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project)
            .env("PATH", path)
            .env("LC_ALL", "C")
            .stdin(Stdio::null());
        for (key, value) in extra {
            cmd.env(key, value);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.output().expect("run moai")
    }

    /// `moai card <args> --project <project>` with the profile written last: the integration
    /// branch is `integ` and `shared.rs` is a shared file.
    fn card_with(&self, session: Option<&str>, args: &[&str], extra: &[(&str, &Path)]) -> Output {
        let profile = json!({
            "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
            "development_methods": ["sdd"], "hosts": ["claude"],
            "shared_files": ["shared.rs"],
            "work_flow": {"flow": "m-flow", "integration_branch": "integ"}
        });
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, profile.to_string()).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.push("--project");
        all.push(&self.p);
        self.run(session, &all, extra)
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_with(session, args, &[])
    }

    /// A commit on `parent` that writes each file, made without a work tree or the real index.
    fn commit_on(&self, parent: &str, files: &[(&str, &str)]) -> String {
        let blob_file = self.scripts.path().join("blob");
        let index = self.scripts.path().join("index");
        let with_index = |args: &[&str]| -> String {
            let out = common::git::command()
                .current_dir(&self.project)
                .args(args)
                .env("GIT_INDEX_FILE", &index)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        with_index(&["read-tree", parent]);
        for (path, content) in files {
            fs::write(&blob_file, content).unwrap();
            let blob = git(
                &self.project,
                &["hash-object", "-w", blob_file.to_str().unwrap()],
            );
            let entry = format!("100644,{blob},{path}");
            with_index(&["update-index", "--add", "--cacheinfo", &entry]);
        }
        let tree = with_index(&["write-tree"]);
        fs::remove_file(&index).unwrap();
        let message = format!("a change\n\nMoai-Session: {}:{WORKTREE_KEY}", session(1));
        git(
            &self.project,
            &["commit-tree", &tree, "-p", parent, "-m", &message],
        )
    }

    fn point(&self, branch: &str, commit: &str) {
        let reference = format!("refs/heads/{branch}");
        git(&self.project, &["update-ref", &reference, commit]);
    }

    /// A card taken for `branch`, which holds one commit on the base that writes `files`. With
    /// `review` the card goes on to `review`, which gives its write scope back. Answers the card
    /// and the head of its branch.
    fn open_card(
        &self,
        scope: &str,
        branch: &str,
        files: &[(&str, &str)],
        review: bool,
    ) -> (String, String) {
        let n = self.made.get() + 1;
        self.made.set(n);
        let who = session(n);
        let added = result(&self.card(
            None,
            &[
                "add", "--title", "fixture", "--kind", "task", "--scope", scope, "--ac", "one",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        let worktree = format!("/w/{n}");
        result(&self.card(
            Some(&who),
            &["take", &name, "--worktree", &worktree, "--branch", branch],
        ));
        let head = self.commit_on(&self.c0, files);
        self.point(branch, &head);
        if review {
            result(&self.card(
                Some(&who),
                &[
                    "criterion",
                    &name,
                    "1",
                    "--generation",
                    "1",
                    "--met",
                    "--evidence",
                    "the lane's receipt",
                ],
            ));
            result(&self.card(Some(&who), &["review", &name, "--generation", "1"]));
        }
        (name, head)
    }

    fn overlap(&self, extra: &[&str]) -> Value {
        let mut args = vec!["overlap"];
        args.extend_from_slice(extra);
        result(&self.card(None, &args))
    }

    /// An independent PASS of `head` recorded by the fixture.
    fn pass(&self, card: &str, head: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        // The fixture's heads are tier 1: the PASS cites a receipt of the head.
        let verdict = json!({
            "head": head, "base": self.c0, "verdict": "pass", "tier": 1,
            "evidence": "the fixture's evidence",
            "receipt": {"head": head, "steps": [{"name": "diff_check", "exit": 0}]},
            "reviewer": S_AUD,
        });
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.verdict', ?4)",
            rusqlite::params![
                format!("test-verdict-{rows}"),
                S_AUD,
                card.trim_start_matches("C-").parse::<i64>().unwrap(),
                verdict.to_string()
            ],
        )
        .unwrap();
    }

    /// A git that refuses `merge-tree` the way an old git does (usage error, status 129) and runs
    /// the real one for every other word.
    fn old_git(&self) -> PathBuf {
        let path = self.scripts.path().join("old-git.sh");
        common::write_executable(
            &path,
            &format!(
                "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = merge-tree ]; then\n    echo 'usage: git merge-tree <base-tree> <branch1> <branch2>' >&2\n    exit 129\n  fi\ndone\nexec '{}' \"$@\"\n",
                real_git().display()
            ),
        );
        path
    }
}

/// The pair of `a` and `b` in an answer, in either order.
fn pair_of<'a>(answer: &'a Value, a: &str, b: &str) -> &'a Value {
    answer["pairs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| {
            (p["a"] == json!(a) && p["b"] == json!(b)) || (p["a"] == json!(b) && p["b"] == json!(a))
        })
        .unwrap_or_else(|| panic!("no pair of {a} and {b} in {answer}"))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap_or_else(|| panic!("not an array: {v}"))
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// AC-1 (REQ-1, REQ-3): a card in review has given its write scope back, so the overlaps of a take
/// never name it; the files its branch changed still show the pair.
#[test]
fn a_card_in_review_still_overlaps_by_its_changed_files() {
    let w = World::new();
    let (review, _) = w.open_card(
        "a.txt",
        "card/in-review",
        &[("a.txt", "one\nreview\nthree\n")],
        true,
    );
    let (active, _) = w.open_card(
        "a.txt",
        "card/active",
        &[("a.txt", "one\ntwo\nactive\n")],
        false,
    );
    let shown = result(&w.card(None, &["show", &review]));
    assert_eq!(
        shown["reservation"]["write_scope"],
        json!([]),
        "the review gave the scope back: {shown}"
    );

    let answer = w.overlap(&[]);
    assert_eq!(answer["writes"], json!(false), "{answer}");
    let pair = pair_of(&answer, &review, &active);
    assert_eq!(strings(&pair["same"]), vec!["a.txt"], "{pair}");
    let listed: Vec<&str> = answer["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["card"].as_str().unwrap())
        .collect();
    assert!(
        listed.contains(&review.as_str()) && listed.contains(&active.as_str()),
        "{answer}"
    );
    assert_eq!(
        answer["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["card"] == json!(review))
            .unwrap()["state"],
        json!("review")
    );
}

/// AC-2 (REQ-3): a file that `shared_files` names is marked in the pair.
#[test]
fn a_shared_file_is_marked_in_the_pair() {
    let w = World::new();
    let (a, _) = w.open_card(
        "a.txt",
        "card/one",
        &[
            ("a.txt", "one\nfirst\nthree\n"),
            ("shared.rs", "first\ntwo\nthree\n"),
        ],
        true,
    );
    let (b, _) = w.open_card(
        "a.txt",
        "card/two",
        &[
            ("a.txt", "one\ntwo\nsecond\n"),
            ("shared.rs", "one\ntwo\nsecond\n"),
        ],
        false,
    );
    let answer = w.overlap(&[]);
    let pair = pair_of(&answer, &a, &b);
    assert_eq!(strings(&pair["same"]), vec!["a.txt", "shared.rs"], "{pair}");
    assert_eq!(strings(&pair["shared"]), vec!["shared.rs"], "{pair}");
}

/// AC-3 (REQ-4): two branches that change one line differently conflict and the answer names the
/// path; two that change different lines of one file merge clean.
#[test]
fn the_pair_is_judged_by_merge_tree() {
    let w = World::new();
    let (c1, _) = w.open_card(
        "conflict.txt",
        "card/c1",
        &[("conflict.txt", "one\nleft\nthree\n")],
        true,
    );
    let (c2, _) = w.open_card(
        "conflict.txt",
        "card/c2",
        &[("conflict.txt", "one\nright\nthree\n")],
        false,
    );
    let (k1, _) = w.open_card(
        "b.txt",
        "card/k1",
        &[("b.txt", "first\ntwo\nthree\n")],
        false,
    );
    let (k2, _) = w.open_card("b.txt", "card/k2", &[("b.txt", "one\ntwo\nlast\n")], false);
    let answer = w.overlap(&[]);
    let conflict = pair_of(&answer, &c1, &c2);
    assert_eq!(conflict["merge"], json!("conflict"), "{conflict}");
    assert_eq!(
        strings(&conflict["conflict_paths"]),
        vec!["conflict.txt"],
        "{conflict}"
    );
    let clean = pair_of(&answer, &k1, &k2);
    assert_eq!(clean["merge"], json!("clean"), "{clean}");
    assert_eq!(strings(&clean["same"]), vec!["b.txt"], "{clean}");
}

/// AC-4 (REQ-2, REQ-5): a card whose branch is missing is `unjudged` and the others are judged;
/// a git that refuses `merge-tree` leaves each pair `unjudged` with the reason and the same files.
#[test]
fn an_unreadable_branch_or_old_git_is_unjudged() {
    let w = World::new();
    let (a, _) = w.open_card(
        "conflict.txt",
        "card/a",
        &[("conflict.txt", "one\nleft\nthree\n")],
        true,
    );
    let (b, _) = w.open_card(
        "conflict.txt",
        "card/b",
        &[("conflict.txt", "one\nright\nthree\n")],
        false,
    );
    // The third card never made its branch.
    let added = result(&w.card(
        None,
        &[
            "add", "--title", "fixture", "--kind", "task", "--scope", "b.txt", "--ac", "one",
        ],
    ));
    let gone = added["name"].as_str().unwrap().to_string();
    result(&w.card(None, &["ready", &gone]));
    result(&w.card(
        Some(&session(9)),
        &[
            "take",
            &gone,
            "--worktree",
            "/w/9",
            "--branch",
            "card/never-made",
        ],
    ));

    let answer = w.overlap(&[]);
    let missing = answer["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["card"] == json!(gone))
        .unwrap_or_else(|| panic!("{answer}"));
    assert!(
        missing["unjudged"].as_str().is_some_and(|r| !r.is_empty()),
        "{missing}"
    );
    assert_eq!(
        pair_of(&answer, &a, &b)["merge"],
        json!("conflict"),
        "the others are still judged: {answer}"
    );

    let old = w.old_git();
    let out = w.card_with(None, &["overlap"], &[("MOAI_GIT_BIN", old.as_path())]);
    let answer = result(&out);
    let pair = pair_of(&answer, &a, &b);
    assert_eq!(pair["merge"], json!("unjudged"), "{pair}");
    assert!(
        pair["reason"].as_str().is_some_and(|r| r.contains("129")),
        "{pair}"
    );
    assert_eq!(strings(&pair["same"]), vec!["conflict.txt"], "{pair}");
}

/// AC-5 (REQ-6): a card in review comes before an active card, the earlier review first whatever
/// the card numbers, and each later card names the earlier ones with `land_after`.
#[test]
fn the_order_puts_review_before_active() {
    let w = World::new();
    // The lowest number stays active; the second reviews after the third.
    let (active, _) = w.open_card("a.txt", "card/o1", &[("a.txt", "x\ntwo\nthree\n")], false);
    let (late, _) = w.open_card("a.txt", "card/o2", &[("a.txt", "one\ny\nthree\n")], false);
    let (early, _) = w.open_card("a.txt", "card/o3", &[("a.txt", "one\ntwo\nz\n")], false);
    let review = |name: &str, n: usize| {
        let who = session(n);
        result(&w.card(
            Some(&who),
            &[
                "criterion",
                name,
                "1",
                "--generation",
                "1",
                "--met",
                "--evidence",
                "the lane's receipt",
            ],
        ));
        result(&w.card(Some(&who), &["review", name, "--generation", "1"]));
    };
    review(&early, 3);
    let first_review_at = std::time::SystemTime::now();
    // The ledger clock counts seconds: the second review must land in a strictly later second
    // than the first, so wait the real gap out instead of a fixed sleep.
    common::wait_second_after(first_review_at);
    review(&late, 2);

    let answer = w.overlap(&[]);
    let order: Vec<(String, Vec<String>)> = answer["order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["card"].as_str().unwrap().to_string(),
                strings(&o["land_after"]),
            )
        })
        .collect();
    assert_eq!(
        order,
        vec![
            (early.clone(), vec![]),
            (late.clone(), vec![early.clone()]),
            (active, vec![early, late]),
        ],
        "{answer}"
    );
}

/// AC-6 (REQ-7): `--paths` names the open cards that changed the given files, by the pattern rule
/// of a card scope.
#[test]
fn paths_name_the_open_cards_that_changed_them() {
    let w = World::new();
    let (a, _) = w.open_card(
        "a.txt",
        "card/pa",
        &[("a.txt", "one\nfirst\nthree\n")],
        true,
    );
    let (_b, _) = w.open_card(
        "b.txt",
        "card/pb",
        &[("b.txt", "one\nfirst\nthree\n")],
        false,
    );
    let answer = w.overlap(&["--paths", "a.txt"]);
    let matches = answer["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1, "{answer}");
    assert_eq!(matches[0]["card"], json!(a), "{answer}");
    assert_eq!(strings(&matches[0]["files"]), vec!["a.txt"], "{answer}");
    // A directory pattern covers the files below it.
    let nested = w.open_card("tools/", "card/pn", &[("tools/x.txt", "x\n")], false);
    let answer = w.overlap(&["--paths", "tools/**"]);
    let names: Vec<&str> = answer["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["card"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec![nested.0.as_str()], "{answer}");
}

/// The state a read-only command must leave as it found it: the refs, the index, the status and
/// the number of rows the ledger holds.
fn snapshot(w: &World) -> (String, String, String, i64) {
    let conn = Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
    let rows: i64 = conn
        .query_row(
            "SELECT (SELECT count(*) FROM event) + (SELECT count(*) FROM card) + \
             (SELECT count(*) FROM reservation) + (SELECT count(*) FROM card_note)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let index = w.project.join(".git/index");
    let index_bytes = fs::read(&index)
        .map(|b| format!("{}:{}", b.len(), b.iter().map(|x| *x as u64).sum::<u64>()))
        .unwrap_or_default();
    (
        git(&w.project, &["for-each-ref"]),
        index_bytes,
        git(&w.project, &["status", "--porcelain"]),
        rows,
    )
}

/// AC-7 (REQ-8): the command changes no ref, no ledger row, no index and no work tree.
#[test]
fn the_command_changes_no_ref_ledger_index_or_work_tree() {
    let w = World::new();
    w.open_card(
        "conflict.txt",
        "card/n1",
        &[("conflict.txt", "one\nleft\nthree\n")],
        true,
    );
    w.open_card(
        "conflict.txt",
        "card/n2",
        &[("conflict.txt", "one\nright\nthree\n")],
        false,
    );
    let before = snapshot(&w);
    let answer = w.overlap(&[]);
    assert_eq!(answer["pairs"].as_array().unwrap().len(), 1, "{answer}");
    let _ = w.overlap(&["--paths", "conflict.txt"]);
    assert_eq!(snapshot(&w), before);
}

/// AC-8 (REQ-9): a take and a widening answer the cards in review that changed the files their
/// scope covers, and refuse nothing for it.
#[test]
fn take_names_the_cards_in_review_that_changed_the_scope() {
    let w = World::new();
    let (review, _) = w.open_card(
        "a.txt",
        "card/lr",
        &[("a.txt", "one\nfirst\nthree\n")],
        true,
    );
    let added = result(&w.card(
        None,
        &[
            "add", "--title", "next", "--kind", "task", "--scope", "a.txt", "--ac", "one",
        ],
    ));
    let next = added["name"].as_str().unwrap().to_string();
    result(&w.card(None, &["ready", &next]));
    let taken = result(&w.card(
        Some(&session(5)),
        &["take", &next, "--worktree", "/w/5", "--branch", "card/next"],
    ));
    assert_eq!(
        taken["overlaps"],
        json!([]),
        "the review gave its scope back: {taken}"
    );
    assert_eq!(
        taken["landing_overlaps"],
        json!([{"card": review, "files": ["a.txt"]}]),
        "{taken}"
    );
    // A widening reads the same list for the paths it adds.
    let widened = result(&w.card(
        Some(&session(5)),
        &[
            "scope",
            &next,
            "--generation",
            "1",
            "--by",
            "lane",
            "--reason",
            "the fixture widens",
            "--scope",
            "a.txt",
            "--scope",
            "a.txt/**",
        ],
    ));
    assert_eq!(
        widened["landing_overlaps"],
        json!([{"card": review, "files": ["a.txt"]}]),
        "{widened}"
    );
}

/// The two heads of two cards in review that change `conflict.txt` differently, each with a PASS.
fn two_conflicting_heads(w: &World) -> ((String, String), (String, String)) {
    let first = w.open_card(
        "conflict.txt",
        "card/b1",
        &[("conflict.txt", "one\nleft\nthree\n")],
        true,
    );
    let second = w.open_card(
        "conflict.txt",
        "card/b2",
        &[("conflict.txt", "one\nright\nthree\n")],
        true,
    );
    w.pass(&first.0, &first.1);
    w.pass(&second.0, &second.1);
    (first, second)
}

/// AC-9 (REQ-10): the head that conflicts with an earlier head of the batch is dropped with the
/// files and the card it conflicts with.
#[test]
fn a_conflicting_head_is_dropped_naming_the_paths_and_the_card() {
    let w = World::new();
    let ((c1, h1), (c2, h2)) = two_conflicting_heads(&w);
    let out = w.card(
        Some(S_LEAD),
        &[
            "land-batch",
            &format!("{c1}={h1}"),
            &format!("{c2}={h2}"),
            "--by",
            "leader",
            "--preflight",
        ],
    );
    let answer = result(&out);
    let dropped = answer["dropped"].as_array().unwrap();
    assert_eq!(dropped.len(), 1, "{answer}");
    assert_eq!(dropped[0]["card"], json!(c2), "{answer}");
    assert_eq!(
        dropped[0]["reason"],
        json!(format!(
            "join_failed: conflict: {c2} and {c1} both change conflict.txt"
        )),
        "{answer}"
    );
    assert_eq!(
        answer["would_land"].as_array().unwrap().len(),
        1,
        "{answer}"
    );
}

/// AC-3 (REQ-3) of SPEC-20261209-land-join-shared-files, on the join judgment of
/// SPEC-20261209-card-overlap-merge-tree (REQ-11, REQ-12): a conflicting or unjudgeable head
/// keeps today's `stale_base` refusal with its judgment, named before any work tree exists, and
/// a clean stale head is no refusal any more — the command lands the join it builds in one call.
#[test]
fn stale_base_names_the_join_before_a_worktree_exists() {
    let w = World::new();
    let (card, head) = w.open_card(
        "conflict.txt",
        "card/s1",
        &[("conflict.txt", "one\nleft\nthree\n")],
        true,
    );
    let land = |extra: &[(&str, &Path)]| -> String {
        refusal_message(&w.card_with(
            None,
            &["land", &card, "--head", &head, "--by", "leader"],
            extra,
        ))
    };
    // The tip moved on the same line: the refusal keeps today's judgment.
    let clash = w.commit_on(&w.c0, &[("conflict.txt", "one\nright\nthree\n")]);
    w.point("integ", &clash);
    let message = land(&[]);
    assert!(message.contains("stale_base:"), "{message}");
    assert!(
        message.contains("(join: conflict in conflict.txt)"),
        "{message}"
    );
    // A git that refuses merge-tree.
    let old = w.old_git();
    let message = land(&[("MOAI_GIT_BIN", old.as_path())]);
    assert!(message.contains("(join: unjudged"), "{message}");
    assert!(message.contains("129"), "{message}");
    // The tip moved on a file the head did not change: the command lands its clean join, covered
    // by the PASS of the head, through the seam check program as the registered leader (the
    // internal join refuses any other session before it builds).
    let moved = w.commit_on(&w.c0, &[("b.txt", "first\ntwo\nthree\n")]);
    w.point("integ", &moved);
    w.pass(&card, &head);
    let check = w.scripts.path().join("land-join-check.sh");
    common::write_executable(&check, "#!/bin/sh\nexit 0\n");
    let answer = result(&w.card_with(
        Some(S_LEAD),
        &["land", &card, "--head", &head, "--by", "leader"],
        &[("MOAI_TEST_LAND_CHECK", check.as_path())],
    ));
    assert_eq!(answer["moved"], json!(true), "{answer}");
    assert_eq!(answer["closed"], json!(true), "{answer}");
    let join = answer["join"]
        .as_str()
        .expect("the answer names the join commit");
    assert_eq!(git(&w.project, &["rev-parse", "refs/heads/integ"]), join);
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^1")]),
        moved,
        "the join's first parent is the tip"
    );
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^2")]),
        head,
        "the join's second parent is the head"
    );
}
