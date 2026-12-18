//! `card pr --merged-url <url> --merge-commit <sha>` (SPEC-20261218-card-pr-merged-record): a
//! merged pull request is recorded without any host call when the merge commit is a commit of the
//! local repository that the profile's integration branch contains. Every case runs in a
//! temporary HOME and a temporary git repository; the real `~/.moai` is not touched.

use crate::common;

use common::home::TempHome;
use moai_cli::ledger::{self, WriteLedger};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Output;

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const AZURE: &str = "https://dev.azure.com/Org/Proj/_git/Repo/pullrequest/42";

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

fn run(home: &TempHome, args: &[&str]) -> Output {
    home.command(args)
        .env(SESSION_VAR, S_A)
        .output()
        .expect("run moai")
}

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

/// The refusal message; asserts exit 1 and a failure envelope.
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
    v["error"]["message"].as_str().unwrap().to_string()
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    generation: i64,
    /// A commit on `main` made after the card's work: the squash merge.
    squash: String,
    /// A commit on a side branch that `main` does not contain.
    side: String,
}

/// A git project with `main`, the ledger registered, one review card (C-1) held by this
/// session with a met criterion, and a `github-flow` profile whose integration branch is
/// `main`. With `source` the card came from the host project `octo/demo`.
fn world(source: bool) -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    let p = project.to_str().unwrap().to_string();
    ledger::register(home.path(), "demo").unwrap();
    git(&project, &["init", "-q", "-b", "main"]);
    std::fs::write(project.join("a.txt"), "a\n").unwrap();
    git(&project, &["add", "a.txt"]);
    git(&project, &["commit", "-q", "-m", "init"]);
    git(&project, &["checkout", "-q", "-b", "side"]);
    std::fs::write(project.join("b.txt"), "b\n").unwrap();
    git(&project, &["add", "b.txt"]);
    git(&project, &["commit", "-q", "-m", "side work"]);
    let side = git(&project, &["rev-parse", "HEAD"]).trim().to_string();
    git(&project, &["checkout", "-q", "main"]);
    std::fs::write(project.join("c.txt"), "c\n").unwrap();
    git(&project, &["add", "c.txt"]);
    git(
        &project,
        &["commit", "-q", "-m", "squash of the pull request"],
    );
    let squash = git(&project, &["rev-parse", "HEAD"]).trim().to_string();
    result(&run(
        &home,
        &[
            "card",
            "add",
            "--title",
            "work",
            "--scope",
            "apps/demo/",
            "--project",
            &p,
        ],
    ));
    let mut w: WriteLedger = ledger::open_write(home.path(), "demo").unwrap();
    w.with_write_tx(|tx, now| {
        tx.execute(
            "INSERT INTO card_ac (card_id, seq, text, status, evidence_ref, updated_at) \
             VALUES (1, 1, 'works', 'met', 'fixture', ?1)",
            rusqlite::params![now],
        )?;
        if source {
            tx.execute(
                "UPDATE card SET source_host = 'github', source_project = 'octo/demo', \
                 source_number = 7 WHERE card_id = 1",
                [],
            )?;
        }
        Ok(())
    })
    .unwrap();
    drop(w);
    result(&run(&home, &["card", "ready", "C-1", "--project", &p]));
    let mut w: WriteLedger = ledger::open_write(home.path(), "demo").unwrap();
    let r = ledger::reservation::reserve(
        &mut w,
        1,
        S_A,
        &["apps/demo/".to_string()],
        3600,
        None,
        None,
    )
    .unwrap();
    let generation = r.generation;
    ledger::workflow::review(&mut w, 1, S_A, generation).unwrap();
    drop(w);
    // The profile goes last: some card commands rewrite it.
    let cfg = project.join(moai_cli::project_state!("project.yaml"));
    std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    std::fs::write(
        &cfg,
        "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"github-flow\", \"integration_branch\": \"main\"}}",
    )
    .unwrap();
    World {
        home,
        project,
        p,
        generation,
        squash,
        side,
    }
}

impl World {
    fn pr(&self, extra: &[&str]) -> Output {
        let g = self.generation.to_string();
        let mut args = vec!["card", "pr", "C-1", "--generation", &g];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--project", &self.p]);
        run(&self.home, &args)
    }

    fn count(&self, sql: &str) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }
}

#[test]
fn squash_merge_closes_card() {
    let w = world(false);
    // A short id, as a person copies it from the host.
    let short = &w.squash[..9];
    let before = w.count("SELECT count(*) FROM event");
    let out = result(&w.pr(&["--merged-url", AZURE, "--merge-commit", short]));
    assert_eq!(
        out["to"],
        json!("other:dev.azure.com/org/proj/_git/repo/pullrequest#42")
    );
    assert_eq!(out["pr_state"], json!("merged"));
    assert_eq!(out["merge_ref"], json!(w.squash));
    assert_eq!(w.count("SELECT count(*) FROM event"), before + 1);
    // The card's own head is not on `main`; the squash commit is.
    let done = result(&run(
        &w.home,
        &[
            "card",
            "done",
            "C-1",
            "--generation",
            &w.generation.to_string(),
            "--project",
            &w.p,
        ],
    ));
    assert_eq!(done["state"], json!("done"));
    // The same record again is the same link.
    assert_eq!(
        w.count("SELECT count(*) FROM card_link WHERE kind = 'pr'"),
        1
    );
}

#[test]
fn refusals_write_nothing() {
    let w = world(false);
    let events = w.count("SELECT count(*) FROM event");
    let ok_sha = w.squash.clone();
    let cases: Vec<(Vec<&str>, &str)> = vec![
        // Not a commit of this repository.
        (
            vec!["--merged-url", AZURE, "--merge-commit", "deadbeefdeadbeef"],
            "merge commit",
        ),
        // A commit that the integration branch does not contain.
        (
            vec!["--merged-url", AZURE, "--merge-commit", &w.side],
            "integration branch",
        ),
        // The options come in a pair.
        (vec!["--merged-url", AZURE], "--merge-commit"),
        (vec!["--merge-commit", &ok_sha], "--merged-url"),
        // Not together with a number.
        (
            vec!["7", "--merged-url", AZURE, "--merge-commit", &ok_sha],
            "number",
        ),
        // The URL itself.
        (
            vec![
                "--merged-url",
                "http://dev.azure.com/o/p/_git/r/pullrequest/42",
                "--merge-commit",
                &ok_sha,
            ],
            "https",
        ),
        (
            vec![
                "--merged-url",
                "https://dev.azure.com/o/p/_git/r/pullrequest/x",
                "--merge-commit",
                &ok_sha,
            ],
            "number",
        ),
        (
            vec![
                "--merged-url",
                "https://dev.azure.com/o/p r/pullrequest/42",
                "--merge-commit",
                &ok_sha,
            ],
            "space",
        ),
    ];
    for (args, word) in cases {
        let message = refusal(&w.pr(&args));
        assert!(message.contains(word), "{args:?}: {message}");
        assert_eq!(w.count("SELECT count(*) FROM event"), events, "{args:?}");
        assert_eq!(w.count("SELECT count(*) FROM card_link"), 0, "{args:?}");
    }
    // Another generation is refused before the git check.
    let out = run(
        &w.home,
        &[
            "card",
            "pr",
            "C-1",
            "--generation",
            "99",
            "--merged-url",
            AZURE,
            "--merge-commit",
            &ok_sha,
            "--project",
            &w.p,
        ],
    );
    refusal(&out);
    assert_eq!(w.count("SELECT count(*) FROM card_link"), 0);
}

#[test]
fn a_profile_without_an_integration_branch_refuses() {
    let w = world(false);
    let cfg = w.project.join(moai_cli::project_state!("project.yaml"));
    std::fs::write(
        &cfg,
        "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"]}",
    )
    .unwrap();
    let message = refusal(&w.pr(&["--merged-url", AZURE, "--merge-commit", &w.squash]));
    assert!(message.contains("integration_branch"), "{message}");
    assert_eq!(w.count("SELECT count(*) FROM card_link"), 0);
}

#[test]
fn a_card_from_a_host_project_takes_only_that_project() {
    let w = world(true);
    let message = refusal(&w.pr(&["--merged-url", AZURE, "--merge-commit", &w.squash]));
    assert!(message.contains("github:octo/demo"), "{message}");
    assert_eq!(w.count("SELECT count(*) FROM card_link"), 0);
    let other = refusal(&w.pr(&[
        "--merged-url",
        "https://github.com/octo/else/pull/7",
        "--merge-commit",
        &w.squash,
    ]));
    assert!(other.contains("github:octo/demo"), "{other}");
    let out = result(&w.pr(&[
        "--merged-url",
        "https://github.com/Octo/Demo/pull/7",
        "--merge-commit",
        &w.squash,
    ]));
    assert_eq!(out["to"], json!("github:octo/demo#7"));
}

#[test]
fn merged_url_is_read_by_host() {
    use moai_cli::card::work::parse_merged_url;
    let ok = |url: &str| parse_merged_url(url).unwrap();
    assert_eq!(
        ok("https://github.com/Octo/Demo/pull/12"),
        ("github".to_string(), "octo/demo".to_string(), 12)
    );
    assert_eq!(
        ok("https://github.com/octo/demo/pull/12?x=1#files"),
        ("github".to_string(), "octo/demo".to_string(), 12)
    );
    assert_eq!(
        ok("https://gitlab.com/group/sub/proj/-/merge_requests/5"),
        ("gitlab".to_string(), "group/sub/proj".to_string(), 5)
    );
    assert_eq!(
        ok(AZURE),
        (
            "other".to_string(),
            "dev.azure.com/org/proj/_git/repo/pullrequest".to_string(),
            42
        )
    );
    assert_eq!(
        ok("https://Bitbucket.example.com/projects/P/repos/R/pull-requests/3/"),
        (
            "other".to_string(),
            "bitbucket.example.com/projects/p/repos/r/pull-requests".to_string(),
            3
        )
    );
    for bad in [
        "http://github.com/o/r/pull/1",
        "https://github.com/o/r/pull/0",
        "https://github.com/o/r/pull/x",
        "https://github.com/o/r/pull/",
        "https://github.com/pull/1",
        "https://dev.azure.com/a b/1",
        "ftp://x/1",
        "https:///1",
        "",
    ] {
        assert!(parse_merged_url(bad).is_err(), "{bad}");
    }
}

#[test]
fn old_ledger_keeps_rows_after_upgrade() {
    let w = world(false);
    // A GitHub link made the old way (a stub link row), then the ledger is turned back into the
    // earlier schema: its `card_link` check names only github and gitlab.
    let ledger_path = ledger::location::ledger_path(w.home.path(), "demo").unwrap();
    {
        let mut l: WriteLedger = ledger::open_write(w.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, now| {
            tx.execute(
                "INSERT INTO card_link (from_card, kind, target_host, target_project, \
                 target_number, pr_state, merge_ref, created_at, updated_at) \
                 VALUES (1, 'pr', 'github', 'octo/demo', 7, 'open', NULL, ?1, ?1)",
                rusqlite::params![now],
            )?;
            Ok(())
        })
        .unwrap();
    }
    let rows_before: i64 = w.count("SELECT count(*) FROM card_link");
    let cards_before: i64 = w.count("SELECT count(*) FROM card");
    let events_before: i64 = w.count("SELECT count(*) FROM event");
    {
        let conn = rusqlite::Connection::open(&ledger_path).unwrap();
        conn.execute_batch("PRAGMA writable_schema = ON;").unwrap();
        let n = conn
            .execute(
                "UPDATE sqlite_master SET sql = replace(sql, \
                 'IN (''github'',''gitlab'',''other'')', 'IN (''github'',''gitlab'')') \
                 WHERE type = 'table' AND name = 'card_link'",
                [],
            )
            .unwrap();
        assert_eq!(n, 1);
        conn.execute_batch("PRAGMA writable_schema = OFF;").unwrap();
    }
    let schema_sql = |path: &Path| -> String {
        let conn =
            rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        conn.query_row(
            "SELECT sql FROM sqlite_master WHERE name = 'card_link'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert!(!schema_sql(&ledger_path).contains("'other'"));
    let backups = |dir: &Path| -> usize {
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".bak-"))
            .count()
    };
    let folder = ledger_path.parent().unwrap().to_path_buf();
    assert_eq!(backups(&folder), 0);
    // The first writable open upgrades; the record that needs `other` then works.
    let out = result(&w.pr(&["--merged-url", AZURE, "--merge-commit", &w.squash]));
    assert_eq!(
        out["to"],
        json!("other:dev.azure.com/org/proj/_git/repo/pullrequest#42")
    );
    assert!(schema_sql(&ledger_path).contains("'other'"));
    assert_eq!(backups(&folder), 1);
    assert_eq!(w.count("SELECT count(*) FROM card_link"), rows_before + 1);
    assert_eq!(w.count("SELECT count(*) FROM card"), cards_before);
    assert_eq!(w.count("SELECT count(*) FROM event"), events_before + 1);
    // The old row is as it was, with its link id.
    assert_eq!(
        w.count(
            "SELECT count(*) FROM card_link WHERE link_id = 1 AND target_host = 'github' \
             AND target_project = 'octo/demo' AND target_number = 7 AND pr_state = 'open'"
        ),
        1
    );
    // Indexes and triggers of the table are back; rows are still never deleted.
    assert_eq!(
        w.count(
            "SELECT count(*) FROM sqlite_master WHERE tbl_name = 'card_link' \
             AND name IN ('card_link_card', 'card_link_pr', 'card_link_no_delete')"
        ),
        3
    );
    assert_eq!(
        w.count("SELECT count(*) FROM sqlite_master WHERE name = 'card_done_guard'"),
        1
    );
    // A second open finds nothing to do: no second backup.
    result(&run(&w.home, &["card", "show", "C-1", "--project", &w.p]));
    drop(ledger::open_write(w.home.path(), "demo").unwrap());
    assert_eq!(backups(&folder), 1);
    // The close guard still reads the rebuilt table.
    let done = result(&run(
        &w.home,
        &[
            "card",
            "done",
            "C-1",
            "--generation",
            &w.generation.to_string(),
            "--project",
            &w.p,
        ],
    ));
    assert_eq!(done["state"], json!("done"));
}

#[test]
fn help_describes_merged_record() {
    let home = TempHome::new();
    let out = home
        .command(&["card", "pr", "--help"])
        .output()
        .expect("run moai");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    for word in ["--merged-url", "--merge-commit", "integration branch"] {
        assert!(text.contains(word), "{word} missing from: {text}");
    }
}
