//! `moai spec approve` (SPEC-20261210-spec-approve): the leader gate (REQ-3), the digest
//! recomputed from the SPEC as of `--head` (REQ-1), and the one invocation that writes the
//! USER-DECISION note, the decisions-log row and the approval block (REQ-2), then `--apply`,
//! which inserts the block into the working-tree SPEC.
//!
//! Every test runs on a temporary HOME and a throwaway git repository: `git init` first, its
//! `.git` checked before anything else, `GIT_DIR` removed, and the ledger, the registry and the
//! log are all inside the temporary HOME's own tree. The real HOME and the real repository are
//! never read or written.
#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::{lane_registry, ledger};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
/// The registered leader session and another session that holds no leader entry.
const S_LEADER: &str = "11111111-0000-4000-8000-000000000001";
const S_OTHER: &str = "22222222-0000-4000-8000-000000000002";
/// A third session that takes the leader entry over with `session-register --continue`.
const S_TAKEOVER: &str = "33333333-0000-4000-8000-000000000003";
/// The session that holds the card in a project no leader registered in.
const S_HOLDER: &str = "44444444-0000-4000-8000-000000000004";
/// What an approval recorded by a card holder states in the note, the row and the answer.
const HOLDER_MARK: &str = "no registered leader; recorded by the card holder";
const ID: &str = "SPEC-20261210-approve-demo";
/// The leader entry's name: `leader-<project name>` (`session-register --names`).
const LEADER_NAME: &str = "leader-demo";
/// This repository's configured decisions-log path (SPEC Non-goals).
const LOG_REL: &str = "docs/decisions-2026-11-08.md";
/// The decision basis the tests quote, as the leader quotes the user's chat.
const BASIS: &str = "사용자 결정 202-3(SPEC 승인을 명령 하나로)";

const SPEC: &str = "---\n\
id: SPEC-20261210-approve-demo\n\
title: \"Approve demo\"\n\
status: draft\n\
revision: 1\n\
created: 2026-12-10\n\
branch: task/spec-approve-demo\n\
---\n\
\n\
# Approve demo\n\
\n\
## Intent\n\
\n\
명령 하나가 승인 기록을 쓰는 일을 검증하는 픽스처예요.\n\
\n\
## Docs\n\
\n\
none: the command's own help is the user document; no README behaviour changes\n\
\n\
## Requirements\n\
\n\
- REQ-1: `moai spec approve` shall recompute the approval digest from the file as of the given head and proceed only when it equals the given digest · failure: on a mismatch the command refuses, prints both values, and writes nothing\n\
- REQ-2 (REQ-1): IF the digests match, THEN one invocation shall write the card note, the decisions-log row and the approval block · failure: a failure of any one write aborts the rest with their states named\n\
- REQ-3 (REQ-1): IF the caller is not the registered leader or the decision basis is missing, THEN the command shall refuse before recomputing anything · failure: none\n\
\n\
## Acceptance\n\
\n\
- AC-1 (REQ-1): a matching digest writes all three records; a different one prints both values and writes nothing · verify: cargo nextest run --locked --offline --test spec_approve_cli\n\
- AC-2 (REQ-2): the apply form inserts the block and the digest of `spec show` still matches · verify: cargo nextest run --locked --offline --test spec_approve_cli\n\
- AC-3 (REQ-3): a non-leader session and a missing decision basis are refused before any recomputation · verify: cargo nextest run --locked --offline --test spec_approve_cli\n\
\n\
## Scope\n\
\n\
- write: src/spec_doc.rs\n\
- write: src/main.rs\n\
- forbidden: .github/**\n\
\n\
## Plan\n\
\n\
1. 테스트를 먼저 쓰고, 그다음 명령을 만들어요.\n\
\n\
## Interview\n\
\n\
- Q1: 이 SPEC을 승인하나요? → A: 승인(픽스처 승인, 결정 202-3의 예시 행)\n";

const LOG: &str = "# 사용자 결정 기록 (2026-11-08)\n\
\n\
| 시각(KST) | 주제 | 결정 | 적용 Issue | 비고 |\n\
| --- | --- | --- | --- | --- |\n\
| 09:0x(12-09) | 첫 결정 | 픽스처의 첫 행 | #1 | 테스트 |\n";

/// `(exit code, envelope)` of `moai spec ARGS --project P` as `session`.
fn spec(world: &World, session: &str, args: &[&str]) -> (Option<i32>, Value) {
    let out = world.spec_out(session, args);
    (out.status.code(), envelope(&out))
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} / {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// Asserts the success envelope and unwraps its `result`.
fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// Asserts the refusal envelope (exit 1) and returns the error message.
fn refusal(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn text(out: &Output) -> String {
    format!(
        "{} / {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// `git` in `dir` as a fixture author, with no git variable of the caller's environment.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = common::git::command()
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

struct World {
    home: TempHome,
    project: PathBuf,
    /// The commit the fixture's files are at; the head `spec approve` reads.
    head: String,
    /// The `approval_digest` `spec show` prints for the committed SPEC.
    digest: String,
    /// The card the approval names.
    card: String,
}

impl World {
    fn new() -> Self {
        Self::build(false, true)
    }

    /// This repository's own shape: `docs/` is git-ignored, so the decisions log on disk is
    /// present but untracked at HEAD. Every other step is the same world.
    fn new_untracked_log() -> Self {
        Self::build(true, true)
    }

    /// A project no leader ever registered in: no `session-register` at all.
    fn new_leaderless() -> Self {
        Self::build(false, false)
    }

    /// A leaderless world whose card `S_HOLDER` holds, with the project as its worktree, and
    /// names the SPEC.
    fn new_held() -> Self {
        let w = Self::new_leaderless();
        w.take(&w.p());
        w.link_spec(&w.card);
        w
    }

    fn build(gitignored_docs: bool, leader: bool) -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        // Throwaway world, verified: the git folder exists before anything runs in it.
        git(&project, &["init", "-q", "-b", "main"]);
        assert!(project.join(".git").exists(), "git init made no .git");
        ledger::register(home.path(), "demo").unwrap();
        let spec_path = project
            .join(moai_cli::spec_doc::SPECS_DIR)
            .join(ID)
            .join("spec.md");
        fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        fs::write(&spec_path, SPEC).unwrap();
        fs::create_dir_all(project.join("docs")).unwrap();
        fs::write(project.join(LOG_REL), LOG).unwrap();
        if gitignored_docs {
            // The real repository ignores `/docs/`, so its decisions log is a working-copy
            // file no commit carries.
            fs::write(project.join(".gitignore"), "/docs/\n").unwrap();
        }
        git(&project, &["add", "-A"]);
        git(&project, &["commit", "-q", "-m", "fixture: spec and log"]);
        let head = git(&project, &["rev-parse", "HEAD"]);
        // The committed tree is clean, so the working tree's digest equals the head's; the
        // git-ignored variant's untracked log never shows in status either.
        let status = git(&project, &["status", "--porcelain"]);
        assert!(status.is_empty(), "fixture tree is not clean: {status}");
        // The card the approval names. `card add` answers its name.
        let added = result(&Self::moai(
            &home,
            None,
            &[
                "card",
                "add",
                "--title",
                "approve the spec",
                "--scope",
                "src/",
                "--ac",
                "it works",
                "--project",
                project.to_str().unwrap(),
            ],
        ));
        let card = added["name"].as_str().unwrap().to_string();
        // The registered leader entry: `session-register --mode leader` as the leader session.
        if leader {
            Self::register(&home, &project, S_LEADER, LEADER_NAME, "leader");
        }
        // The digest the leader quotes: `spec show` on the clean tree at `head`.
        let (_, shown) = Self::spec_cli(&home, S_LEADER, &project, &["show", ID]);
        assert_eq!(shown["ok"], json!(true), "{shown}");
        let digest = shown["result"]["spec"]["approval_digest"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(digest.starts_with("sha256:"), "{digest}");
        World {
            home,
            project,
            head,
            digest,
            card,
        }
    }

    fn moai(home: &TempHome, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = home.command(args);
        cmd.env_remove(SESSION_VAR)
            .env_remove("CODEX_THREAD_ID")
            .stdin(Stdio::null());
        if let Some(s) = session {
            cmd.env(SESSION_VAR, s);
        }
        cmd.output().expect("run moai")
    }

    fn spec_cli(home: &TempHome, session: &str, project: &Path, args: &[&str]) -> (Output, Value) {
        let p = project.to_str().unwrap();
        let mut all = vec!["spec"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", p]);
        let out = Self::moai(home, Some(session), &all);
        let v = envelope(&out);
        (out, v)
    }

    fn p(&self) -> String {
        self.project.to_str().unwrap().to_string()
    }

    /// Writes the files and commits exactly those paths; answers the new HEAD.
    fn commit(&self, files: &[(&str, &str)]) -> String {
        for (rel, content) in files {
            let path = self.project.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
            git(&self.project, &["add", "--", rel]);
        }
        git(
            &self.project,
            &["commit", "-q", "-m", "fixture: after head"],
        );
        git(&self.project, &["rev-parse", "HEAD"])
    }

    /// `session-register --name name <extra>`; answers the registration.
    fn session_register(
        home: &TempHome,
        project: &Path,
        session: &str,
        name: &str,
        extra: &[&str],
    ) -> Value {
        let p = project.to_str().unwrap();
        let mut args = vec!["session-register", p, "--name", name];
        args.extend_from_slice(extra);
        result(&Self::moai(home, Some(session), &args))
    }

    fn register(home: &TempHome, project: &Path, session: &str, name: &str, mode: &str) -> Value {
        Self::session_register(home, project, session, name, &["--mode", mode])
    }

    /// Writes one value into the ledger, for a record no command of this world makes.
    fn ledger_exec(&self, sql: &str, params: impl rusqlite::Params) {
        let file = ledger::ledger_path(self.home.path(), "demo").unwrap();
        let conn = rusqlite::Connection::open(file).unwrap();
        conn.execute(sql, params).expect(sql);
    }

    /// The number of the fixture card.
    fn card_number(&self) -> i64 {
        self.card.trim_start_matches("C-").parse().unwrap()
    }

    /// One card note signed `author`, with no event beside it.
    fn add_bare_note(&self, author: &str) {
        self.ledger_exec(
            "INSERT INTO card_note (card_id, kind, author, body, created_at) \
             VALUES (?1, 'comment', ?2, 'x', 1)",
            rusqlite::params![self.card_number(), author],
        );
    }

    /// One hand-written `card note --kind decision` with the given body, as a lane pastes the
    /// official shape back: no event beside it and no decisions-log row behind it.
    fn add_mimic_decision_note(&self, body: &str) {
        self.ledger_exec(
            "INSERT INTO card_note (card_id, kind, author, body, created_at) \
             VALUES (?1, 'decision', ?2, ?3, 1)",
            rusqlite::params![self.card_number(), S_OTHER, body],
        );
    }

    /// One ledger event of `actor`, with no note beside it.
    fn add_bare_event(&self, actor: &str) {
        self.ledger_exec(
            "INSERT INTO event (event_key, at, actor, card_id, kind) \
             VALUES (?1, 1, ?2, ?3, 'card.note')",
            rusqlite::params![format!("fixture:{actor}"), actor, self.card_number()],
        );
    }

    /// `card ready` and `card take` of the fixture card as `S_HOLDER`, naming `worktree`;
    /// answers the generation.
    fn take(&self, worktree: &str) -> i64 {
        let p = self.p();
        result(&Self::moai(
            &self.home,
            Some(S_HOLDER),
            &["card", "ready", &self.card, "--project", &p],
        ));
        let taken = result(&Self::moai(
            &self.home,
            Some(S_HOLDER),
            &[
                "card",
                "take",
                &self.card,
                "--scope",
                "src/",
                "--worktree",
                worktree,
                "--branch",
                "task/spec-approve-demo",
                "--project",
                &p,
            ],
        ));
        taken["reservation"]["generation"].as_i64().expect("taken")
    }

    /// `card spec`: the card names the SPEC.
    fn link_spec(&self, card: &str) {
        let p = self.p();
        result(&Self::moai(
            &self.home,
            Some(S_HOLDER),
            &["card", "spec", card, ID, "--project", &p],
        ));
    }

    /// Sets one value of the card's reservation row, for a state no command makes.
    fn set_reservation(&self, assignment: &str) {
        let file = ledger::ledger_path(self.home.path(), "demo").unwrap();
        let conn = rusqlite::Connection::open(file).unwrap();
        let sql = format!("UPDATE reservation SET {assignment}");
        assert_eq!(conn.execute(&sql, []).unwrap(), 1, "{sql}");
    }

    /// The clone's session registry folder, created when nothing registered yet.
    fn registry(&self) -> PathBuf {
        let dir = lane_registry::registry_dir(&self.project).unwrap();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Ends the lease of the registered entry `name`, as time would.
    fn end_lease(&self, name: &str) {
        let file = lane_registry::entry_file(&self.registry(), name)
            .unwrap()
            .expect("the entry is there");
        let mut entry: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        entry["lease_until"] = json!(1);
        fs::write(&file, entry.to_string()).unwrap();
    }

    /// Holds the launcher lock of `name` until the answer is dropped.
    fn hold_lock(&self, name: &str) -> fs::File {
        let file = fs::File::create(self.registry().join(format!("{name}.live"))).unwrap();
        file.lock().unwrap();
        file
    }

    fn last_note_author(&self) -> String {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT author FROM card_note ORDER BY note_id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// `moai spec approve … --project P` as `session`, with the given digest.
    fn approve(&self, session: &str, digest: &str, extra: &[&str]) -> Output {
        self.approve_in(&self.p(), session, digest, extra)
    }

    /// [`World::approve`] with another `--project`.
    fn approve_in(&self, p: &str, session: &str, digest: &str, extra: &[&str]) -> Output {
        let mut args = vec![
            "spec",
            "approve",
            ID,
            "--card",
            &self.card,
            "--head",
            &self.head,
            "--digest",
            digest,
            "--decision",
            BASIS,
            "--project",
            p,
        ];
        args.extend_from_slice(extra);
        Self::moai(&self.home, Some(session), &args)
    }

    /// [`World::approve`] with an explicit `--head` and `--digest`: the re-approval of a later
    /// revision, where `self.head` and `self.digest` still name the first record.
    fn approve_at(&self, session: &str, head: &str, digest: &str) -> Output {
        let p = self.p();
        Self::moai(
            &self.home,
            Some(session),
            &[
                "spec",
                "approve",
                ID,
                "--card",
                &self.card,
                "--head",
                head,
                "--digest",
                digest,
                "--decision",
                BASIS,
                "--project",
                &p,
            ],
        )
    }

    fn spec_out(&self, session: &str, args: &[&str]) -> Output {
        let p = self.p();
        let mut all = vec!["spec"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &p]);
        Self::moai(&self.home, Some(session), &all)
    }

    fn count(&self, sql: &str) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn notes(&self) -> i64 {
        self.count("SELECT count(*) FROM card_note")
    }

    fn last_note_body(&self) -> String {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT body FROM card_note ORDER BY note_id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// The newest card note's id: the record the apply answer must name.
    fn last_note_id(&self) -> i64 {
        self.count("SELECT note_id FROM card_note ORDER BY note_id DESC LIMIT 1")
    }

    fn log_bytes(&self) -> Vec<u8> {
        fs::read(self.project.join(LOG_REL)).unwrap()
    }

    fn spec_bytes(&self) -> Vec<u8> {
        fs::read(
            self.project
                .join(moai_cli::spec_doc::SPECS_DIR)
                .join(ID)
                .join("spec.md"),
        )
        .unwrap()
    }

    /// A digest value that is well formed and wrong: `sha256:` plus 64 hex digits.
    fn other_digest(&self) -> String {
        let hex = self.digest.trim_start_matches("sha256:");
        let flipped: String = hex
            .chars()
            .map(|c| if c == '0' { '1' } else { '0' })
            .collect();
        assert_ne!(flipped, hex);
        format!("sha256:{flipped}")
    }
}

/// The first line the note must carry: card, SPEC, revision, the digest, and the shape the
/// flow's messages match (`USER-DECISION <card> <SPEC-ID> rev <n> approved — approval_digest …`).
fn user_decision_line(card: &str, rev: u32, digest: &str) -> String {
    format!("USER-DECISION {card} {ID} rev {rev} approved — approval_digest {digest}")
}

/// SPEC-20261210-spec-approve AC-1: on a digest that matches the head's, one invocation writes
/// the USER-DECISION note, one decisions-log row and the approval block text.
#[test]
fn ac1_matching_digest_writes_note_log_and_block() {
    let w = World::new();
    let (notes, log, spec_file) = (w.notes(), w.log_bytes(), w.spec_bytes());
    let out = w.approve(S_LEADER, &w.digest, &[]);
    let r = result(&out);
    assert_eq!(r["action"], json!("approve"), "{r}");
    assert_eq!(r["approval_digest"], json!(w.digest), "{r}");
    // The card note: one row, kind decision, the fixed first line, the basis under it.
    assert_eq!(w.notes(), notes + 1, "one note was written");
    let body = w.last_note_body();
    let line = user_decision_line(&w.card, 1, &w.digest);
    assert!(
        body.starts_with(&format!("{line}\n")),
        "the note's first line is the USER-DECISION line: {body}"
    );
    assert!(body.contains(&format!("- 근거: {BASIS}")), "{body}");
    // The decisions log: exactly one row appended after the fixture's row, and it names the
    // digest, the card and the basis.
    let new_log = w.log_bytes();
    assert!(
        new_log.starts_with(&log) && new_log.len() > log.len(),
        "the log grew at its end"
    );
    let added = String::from_utf8(new_log[log.len()..].to_vec()).unwrap();
    assert_eq!(added.matches('\n').count(), 1, "one row: {added}");
    assert!(added.starts_with("| "), "{added}");
    assert!(added.contains(&w.digest), "{added}");
    assert!(added.contains(&w.card), "{added}");
    assert!(added.contains(BASIS), "{added}");
    // The approval block in the answer: the one frontmatter line the lane's SPEC takes, with
    // the digest and the basis inside. `at` is a clock value, so only its shape is pinned.
    let block = r["approval_block"].as_str().unwrap().to_string();
    assert!(
        block.starts_with("approval: {by: user, at: ") && block.ends_with("}"),
        "{block}"
    );
    assert!(block.contains(&format!("basis: \"{BASIS}\"")), "{block}");
    assert!(
        block.contains(&format!("digest: \"{}\"", w.digest)),
        "{block}"
    );
    // The answer names the apply command the lane runs next.
    assert_eq!(
        r["apply_command"],
        json!(format!("moai spec approve --apply {ID} --card {}", w.card)),
        "{r}"
    );
    // Nothing touched the SPEC file or the note count beyond what the run wrote.
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
}

/// SPEC-20261210-spec-approve AC-1: on a digest that differs from the head's, the command
/// refuses, prints both values, and writes nothing — no note, no log row, no block.
#[test]
fn ac1_a_mismatch_prints_both_digests_and_writes_nothing() {
    let w = World::new();
    let wrong = w.other_digest();
    let (notes, log, spec_file) = (w.notes(), w.log_bytes(), w.spec_bytes());
    let out = w.approve(S_LEADER, &wrong, &[]);
    let message = refusal(&out);
    assert!(
        message.contains(&w.digest),
        "both values printed: {message}"
    );
    assert!(message.contains(&wrong), "both values printed: {message}");
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(w.log_bytes(), log, "no log row was written");
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
}

/// SPEC-20261210-spec-approve AC-3: a session the registered leader entry does not name is
/// refused before anything is recomputed — it learns nothing about the digest state, and a
/// wrong digest changes nothing about that answer.
#[test]
fn ac3_a_non_leader_is_refused_before_any_recompute() {
    let w = World::new();
    let wrong = w.other_digest();
    let (notes, log, spec_file) = (w.notes(), w.log_bytes(), w.spec_bytes());
    for digest in [&w.digest, wrong.as_str()] {
        let out = w.approve(S_OTHER, digest, &[]);
        let message = refusal(&out);
        assert!(
            message.contains(LEADER_NAME),
            "the refusal names the gate: {message}"
        );
        assert!(
            !message.contains("sha256:"),
            "a non-leader learns nothing about digest state: {message}"
        );
    }
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(w.log_bytes(), log, "no log row was written");
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
}

/// SPEC-20261210-spec-approve AC-3: a call without `--decision` is refused (a usage error,
/// exit 2) before anything runs, and nothing is written.
#[test]
fn ac3_a_missing_decision_is_refused() {
    let w = World::new();
    let (notes, log, spec_file) = (w.notes(), w.log_bytes(), w.spec_bytes());
    let p = w.p();
    let out = World::moai(
        &w.home,
        Some(S_LEADER),
        &[
            "spec",
            "approve",
            ID,
            "--card",
            &w.card,
            "--head",
            &w.head,
            "--digest",
            &w.digest,
            "--project",
            &p,
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    let v = envelope(&out);
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(w.log_bytes(), log, "no log row was written");
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
}

/// SPEC-20261210-spec-approve AC-2: `--apply` inserts the approval block into the working-tree
/// SPEC, and `spec show` afterwards recomputes the same approval digest (covered as
/// `decisions`). A second apply changes nothing.
#[test]
fn ac2_apply_inserts_the_block_and_show_keeps_the_digest() {
    let w = World::new();
    let out = w.approve(S_LEADER, &w.digest, &[]);
    let r = result(&out);
    let block = r["approval_block"].as_str().unwrap().to_string();
    let (_, apply) = spec(&w, S_OTHER, &["approve", "--apply", ID, "--card", &w.card]);
    assert_eq!(apply["ok"], json!(true), "{apply}");
    assert_eq!(apply["result"]["action"], json!("apply"), "{apply}");
    assert_eq!(apply["result"]["applied"], json!(true), "{apply}");
    let file = w.spec_bytes();
    let file = String::from_utf8(file).unwrap();
    assert!(
        file.contains(&format!("{block}\n")),
        "the block is in the frontmatter: {file}"
    );
    // `spec show` after the insertion: same approval digest, the record covered as decisions.
    let (_, shown) = World::spec_cli(&w.home, S_OTHER, &w.project, &["show", ID]);
    assert_eq!(shown["result"]["spec"]["approval_digest"], json!(w.digest));
    assert_eq!(
        shown["result"]["spec"]["approval"]["digest"],
        json!(w.digest)
    );
    assert_eq!(
        shown["result"]["spec"]["approval_covers"],
        json!("decisions"),
        "{shown}"
    );
    // Applying again writes nothing: the record is already the block.
    let (_, again) = spec(&w, S_OTHER, &["approve", "--apply", ID, "--card", &w.card]);
    assert_eq!(again["ok"], json!(true), "{again}");
    assert_eq!(again["result"]["applied"], json!(false), "{again}");
    let after = String::from_utf8(w.spec_bytes()).unwrap();
    assert_eq!(after, file, "the second apply changed nothing");
}

/// C-1117 AC-1: with two approval records on the card, `--apply` applies the record whose
/// digest matches the working tree — the first one, once the tree is back at revision 1 —
/// and the answer names that note and its `approval_digest`, not the newest record's.
#[test]
fn ac1_apply_picks_the_record_matching_the_working_tree_and_names_it() {
    let w = World::new();
    let spec1 = w.spec_bytes();
    let out = w.approve(S_LEADER, &w.digest, &[]);
    result(&out);
    let first = w.last_note_id();
    // The re-approval: the SPEC moves to revision 2, and the commit carries the log row the
    // first approval appended, so the tracked log still matches HEAD when the next row lands.
    let log1 = String::from_utf8(w.log_bytes()).unwrap();
    let head2 = w.commit(&[(LOG_REL, log1.as_str()), (&spec_rel(), &spec_rev2())]);
    let (_, shown) = World::spec_cli(&w.home, S_LEADER, &w.project, &["show", ID]);
    let digest2 = shown["result"]["spec"]["approval_digest"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(digest2, w.digest, "fixture: the revision-2 digest differs");
    result(&w.approve_at(S_LEADER, &head2, &digest2));
    let second = w.last_note_id();
    assert_eq!(
        second,
        first + 1,
        "fixture: the re-approval is the newest note"
    );
    // The first apply: the tree is at revision 2 and the newest record matches it.
    let (_, apply) = spec(&w, S_OTHER, &["approve", "--apply", ID, "--card", &w.card]);
    assert_eq!(apply["ok"], json!(true), "{apply}");
    assert_eq!(apply["result"]["applied"], json!(true), "{apply}");
    assert_eq!(apply["result"]["note"], json!(second), "{apply}");
    assert_eq!(
        apply["result"]["approval_digest"],
        json!(digest2),
        "{apply}"
    );
    // The revision-1 bytes go back: the applied block sits outside the digest, so the tree
    // computes the first record's digest again.
    let spec_path = w
        .project
        .join(moai_cli::spec_doc::SPECS_DIR)
        .join(ID)
        .join("spec.md");
    fs::write(&spec_path, &spec1).unwrap();
    let (_, again) = spec(&w, S_OTHER, &["approve", "--apply", ID, "--card", &w.card]);
    assert_eq!(again["ok"], json!(true), "{again}");
    assert_eq!(again["result"]["applied"], json!(true), "{again}");
    assert_eq!(again["result"]["note"], json!(first), "{again}");
    assert_eq!(
        again["result"]["approval_digest"],
        json!(w.digest),
        "{again}"
    );
}

/// SPEC-20261210-spec-approve AC-2: `--apply` refuses when the working tree's recomputed digest
/// no longer matches the recorded one, and writes nothing.
#[test]
fn ac2_apply_refuses_when_the_tree_no_longer_matches() {
    let w = World::new();
    let out = w.approve(S_LEADER, &w.digest, &[]);
    result(&out);
    let before = w.spec_bytes();
    // An uncovered-looking edit still moves the digest: one word more in REQ-1's behavior.
    let changed = String::from_utf8(before.clone()).unwrap().replacen(
        "equals the given digest ·",
        "equals the given digest exactly ·",
        1,
    );
    assert_ne!(changed, String::from_utf8(before.clone()).unwrap());
    let changed_bytes = changed.into_bytes();
    fs::write(
        w.project
            .join(moai_cli::spec_doc::SPECS_DIR)
            .join(ID)
            .join("spec.md"),
        &changed_bytes,
    )
    .unwrap();
    let (_, apply) = spec(&w, S_OTHER, &["approve", "--apply", ID, "--card", &w.card]);
    let message = {
        let out_status = apply["ok"].as_bool();
        assert_eq!(out_status, Some(false), "{apply}");
        apply["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    assert!(message.contains(&w.digest), "both values named: {message}");
    // Untouched by the refused apply: the file is byte-identical to what this test itself
    // wrote just before it, `before` being only the pre-edit baseline of that write.
    assert_eq!(w.spec_bytes(), changed_bytes, "the SPEC file is untouched");
}

/// C-1117 AC-3: when no record matches the working tree, the refusal names the record count
/// and every record's digest beside the tree's own.
#[test]
fn ac3_the_no_matching_record_refusal_names_the_count_and_each_digest() {
    let w = World::new();
    let out = w.approve(S_LEADER, &w.digest, &[]);
    result(&out);
    let log1 = String::from_utf8(w.log_bytes()).unwrap();
    let head2 = w.commit(&[(LOG_REL, log1.as_str()), (&spec_rel(), &spec_rev2())]);
    let (_, shown) = World::spec_cli(&w.home, S_LEADER, &w.project, &["show", ID]);
    let digest2 = shown["result"]["spec"]["approval_digest"]
        .as_str()
        .unwrap()
        .to_string();
    result(&w.approve_at(S_LEADER, &head2, &digest2));
    // One more uncommitted word: the tree computes a third digest no record carries.
    let spec_path = w
        .project
        .join(moai_cli::spec_doc::SPECS_DIR)
        .join(ID)
        .join("spec.md");
    let before_text = String::from_utf8(w.spec_bytes()).unwrap();
    let edited = before_text.replacen(
        "equals the given digest exactly ·",
        "equals the given digest exactly once ·",
        1,
    );
    assert_ne!(edited, before_text, "fixture: the word edit matched");
    fs::write(&spec_path, edited.as_bytes()).unwrap();
    let (_, shown3) = World::spec_cli(&w.home, S_LEADER, &w.project, &["show", ID]);
    let digest3 = shown3["result"]["spec"]["approval_digest"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(digest3, digest2, "fixture: the third digest differs");
    assert_ne!(digest3, w.digest, "fixture: the third digest differs");
    let message = refusal(&w.spec_out(S_OTHER, &["approve", "--apply", ID, "--card", &w.card]));
    assert!(message.contains("2"), "the record count: {message}");
    assert!(message.contains(&w.digest), "the first record: {message}");
    assert!(message.contains(&digest2), "the second record: {message}");
    assert!(
        message.contains(&digest3),
        "the tree's own digest: {message}"
    );
}

/// SPEC-20261210-spec-approve AC-2: `--apply` without `--card` finds the approval note through
/// the card that names the SPEC (`card spec`); with no link it refuses and names the way out.
#[test]
fn apply_finds_the_note_through_the_card_link() {
    let w = World::new();
    let out = w.approve(S_LEADER, &w.digest, &[]);
    let r = result(&out);
    let block = r["approval_block"].as_str().unwrap().to_string();
    // No card names the SPEC yet: the apply refuses and says to pass --card.
    let (_, none) = spec(&w, S_OTHER, &["approve", "--apply", ID]);
    assert_eq!(none["ok"], json!(false), "{none}");
    let message = none["error"]["message"].as_str().unwrap().to_string();
    assert!(message.contains("--card"), "{message}");
    // The card names the SPEC (`card spec <card> <id>`), and the plain apply finds the note
    // through the link: the block lands, and `spec show` keeps the digest.
    let card_spec = World::moai(
        &w.home,
        Some(S_OTHER),
        &["card", "spec", &w.card, ID, "--project", &w.p()],
    );
    assert!(card_spec.status.success(), "{}", text(&card_spec));
    let (_, apply) = spec(&w, S_OTHER, &["approve", "--apply", ID]);
    assert_eq!(apply["ok"], json!(true), "{apply}");
    assert_eq!(apply["result"]["applied"], json!(true), "{apply}");
    let file = String::from_utf8(w.spec_bytes()).unwrap();
    assert!(file.contains(&format!("{block}\n")), "{file}");
    let (_, shown) = World::spec_cli(&w.home, S_OTHER, &w.project, &["show", ID]);
    assert_eq!(shown["result"]["spec"]["approval_digest"], json!(w.digest));
}

/// C-1117 AC-2: a hand-written `card note --kind decision` that copies the official body is no
/// approval record of its own: with no `spec approve` beside it no decisions-log row backs it,
/// and `--apply` refuses, naming the log path, the record count, the digest and the cause.
#[test]
fn ac2_a_hand_written_mimic_note_is_never_an_approval_record() {
    let w = World::new();
    let spec_file = w.spec_bytes();
    let mimic = format!(
        "{}\n- 근거: {BASIS}",
        user_decision_line(&w.card, 1, &w.digest)
    );
    w.add_mimic_decision_note(&mimic);
    let message = refusal(&w.spec_out(S_OTHER, &["approve", "--apply", ID, "--card", &w.card]));
    assert!(message.contains(LOG_REL), "the log path: {message}");
    assert!(message.contains("1"), "the record count: {message}");
    assert!(
        message.contains(&w.digest),
        "the record's digest: {message}"
    );
    assert!(
        message.contains("(no decisions-log row)"),
        "the cause: {message}"
    );
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
}

/// C-1117 AC-2: a mimic note does not shadow the official record: `--apply` still applies the
/// official one, names its note, and carries its digest.
#[test]
fn ac2_a_mimic_does_not_shadow_the_official_record() {
    let w = World::new();
    let out = w.approve(S_LEADER, &w.digest, &[]);
    result(&out);
    let official = w.last_note_id();
    let mimic = format!(
        "{}\n- 근거: {BASIS}",
        user_decision_line(&w.card, 1, &w.digest)
    );
    w.add_mimic_decision_note(&mimic);
    let (_, apply) = spec(&w, S_OTHER, &["approve", "--apply", ID, "--card", &w.card]);
    assert_eq!(apply["ok"], json!(true), "{apply}");
    assert_eq!(apply["result"]["applied"], json!(true), "{apply}");
    assert_eq!(apply["result"]["note"], json!(official), "{apply}");
    assert_eq!(
        apply["result"]["approval_digest"],
        json!(w.digest),
        "{apply}"
    );
}

/// C-1117 AC-2: with the decisions log missing, `--apply` refuses and names the log path —
/// the row a record leans on cannot be read then.
#[test]
fn ac2_apply_refuses_when_the_decisions_log_is_missing() {
    let w = World::new();
    let out = w.approve(S_LEADER, &w.digest, &[]);
    result(&out);
    let log = w.log_bytes();
    let aside = w.project.join(format!("{LOG_REL}.aside"));
    fs::rename(w.project.join(LOG_REL), &aside).unwrap();
    let apply_out = w.spec_out(S_OTHER, &["approve", "--apply", ID, "--card", &w.card]);
    // The log goes back before the assertions, so the fixture reads the same file either way.
    fs::rename(&aside, w.project.join(LOG_REL)).unwrap();
    let message = refusal(&apply_out);
    assert!(message.contains(LOG_REL), "the log path: {message}");
    assert_eq!(w.log_bytes(), log, "the log is back");
}

/// C-1117 AC-2, this repository's own shape: the decisions log is untracked, so a record's
/// backing row lives only in the working copy — `--apply` reads it there. Green first: a
/// guard locking the working-copy read the cross-check stands on.
#[test]
fn ac2_apply_reads_the_log_row_in_the_untracked_log() {
    let w = World::new_untracked_log();
    let out = w.approve(S_LEADER, &w.digest, &[]);
    result(&out);
    let (_, apply) = spec(&w, S_OTHER, &["approve", "--apply", ID, "--card", &w.card]);
    assert_eq!(apply["ok"], json!(true), "{apply}");
    assert_eq!(apply["result"]["applied"], json!(true), "{apply}");
}

/// SPEC-20261210-spec-approve AC-1, this repository's own shape: `docs/` is git-ignored, so
/// the decisions log is on disk but untracked at HEAD. The approval still writes the note,
/// one working-copy log row and the block answer, and carries no git side effect — nothing
/// is staged or tracked by the run.
#[test]
fn ac1_an_untracked_log_still_writes_the_row_to_the_working_copy() {
    let w = World::new_untracked_log();
    // Fixture precondition: the log is on disk and no commit carries it.
    assert!(w.project.join(LOG_REL).exists(), "the log is on disk");
    assert_eq!(git(&w.project, &["ls-files", "--", LOG_REL]), "");
    let (notes, log, spec_file) = (w.notes(), w.log_bytes(), w.spec_bytes());
    let out = w.approve(S_LEADER, &w.digest, &[]);
    let r = result(&out);
    assert_eq!(r["action"], json!("approve"), "{r}");
    // The answer names the path that wrote the row: the plain working-copy append.
    assert_eq!(r["log"]["mode"], json!("applied-untracked"), "{r}");
    assert_eq!(w.notes(), notes + 1, "one note was written");
    let body = w.last_note_body();
    let line = user_decision_line(&w.card, 1, &w.digest);
    assert!(
        body.starts_with(&format!("{line}\n")),
        "the note's first line is the USER-DECISION line: {body}"
    );
    assert!(body.contains(&format!("- 근거: {BASIS}")), "{body}");
    // The row: appended after the fixture's row, one line, naming digest, card and basis —
    // the same row format a tracked log gets.
    let new_log = w.log_bytes();
    assert!(
        new_log.starts_with(&log) && new_log.len() > log.len(),
        "the log grew at its end"
    );
    let added = String::from_utf8(new_log[log.len()..].to_vec()).unwrap();
    assert_eq!(added.matches('\n').count(), 1, "one row: {added}");
    assert!(added.starts_with("| "), "{added}");
    assert!(added.contains(&w.digest), "{added}");
    assert!(added.contains(&w.card), "{added}");
    assert!(added.contains(BASIS), "{added}");
    // The plain file append has no git side effect: the tree stays clean.
    assert_eq!(
        git(&w.project, &["status", "--porcelain"]),
        "",
        "nothing staged or tracked"
    );
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
}

/// SPEC-20261210-spec-approve AC-3, the gate's session scope: an entry names its CURRENT
/// session only, the same scope `card land-batch`'s leader_reason keeps. A session the entry
/// lists in `previous_sessions` — an earlier session of the same lane name — is refused like
/// any other peer, and learns nothing about the digest state.
#[test]
fn ac3_an_earlier_leader_session_is_refused_like_any_peer() {
    let w = World::new();
    // A third session takes the leader entry over (`session-register --continue`, the leader
    // restart path): the entry now names S_TAKEOVER in `session` and keeps S_LEADER first in
    // `previous_sessions`.
    // A leader entry is continued only after its lease has ended
    // (SPEC-20261218-continue-keeps-mode REQ-1), so the lease ends first, as time would.
    w.end_lease(LEADER_NAME);
    let continued = World::moai(
        &w.home,
        Some(S_TAKEOVER),
        &[
            "session-register",
            &w.p(),
            "--continue",
            "--name",
            LEADER_NAME,
            "--mode",
            "leader",
        ],
    );
    assert!(continued.status.success(), "continue: {}", text(&continued));
    let (notes, log, spec_file) = (w.notes(), w.log_bytes(), w.spec_bytes());
    // The caller is the entry's earlier session, with the digest that matches the head.
    let out = w.approve(S_LEADER, &w.digest, &[]);
    let message = refusal(&out);
    assert!(
        message.contains(LEADER_NAME),
        "the refusal names the gate: {message}"
    );
    assert!(
        !message.contains("sha256:"),
        "an earlier session learns nothing about digest state: {message}"
    );
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(w.log_bytes(), log, "no log row was written");
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
}

/// A log row a commit after `--head` adds to the fixture's table.
const LATER_ROW: &str = "| 10:0x(12-09) | 나중 결정 | `--head` 뒤의 행 | #2 | 테스트 |\n";

/// The committed SPEC with one prose word changed; its file differs, the digest of the head's
/// file does not.
fn changed_spec() -> String {
    let changed = SPEC.replacen("# Approve demo", "# Approve demo, edited", 1);
    assert_ne!(changed, SPEC);
    changed
}

/// The committed SPEC at revision 2: the frontmatter bump and one word in REQ-1, the edit a
/// re-approval is recorded for. The word sits in the digest's covered text, so the revision-2
/// digest differs from the revision-1 one; the title line outside it stays as it is.
fn spec_rev2() -> String {
    let bumped = SPEC.replacen("revision: 1", "revision: 2", 1);
    assert_ne!(bumped, SPEC);
    let edited = bumped.replacen(
        "equals the given digest ·",
        "equals the given digest exactly ·",
        1,
    );
    assert_ne!(edited, bumped);
    edited
}

fn spec_rel() -> String {
    format!("{}/{ID}/spec.md", moai_cli::spec_doc::SPECS_DIR)
}

/// The approval succeeds with the old `--head` and appends one row after the log's content.
fn assert_head_still_valid(w: &World, committed_log: &str) {
    let notes = w.notes();
    let r = result(&w.approve(S_LEADER, &w.digest, &[]));
    assert_eq!(r["log"]["mode"], json!("applied"), "{r}");
    assert_eq!(r["head"], json!(w.head), "{r}");
    assert_eq!(w.notes(), notes + 1, "one note was written");
    let log = String::from_utf8(w.log_bytes()).unwrap();
    let added = log
        .strip_prefix(committed_log)
        .expect("the committed log is kept");
    assert_eq!(added.matches('\n').count(), 1, "one row: {added}");
    assert!(added.contains(&w.digest), "{added}");
}

/// The approval keeps refusing a moved `HEAD`: no row, no note.
fn assert_head_moved_refusal(w: &World, log_rel: &str, extra: &[&str]) {
    let (notes, log) = (w.notes(), fs::read(w.project.join(log_rel)).unwrap());
    let message = refusal(&w.approve(S_LEADER, &w.digest, extra));
    assert!(message.contains("HEAD is not the given base"), "{message}");
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(
        fs::read(w.project.join(log_rel)).unwrap(),
        log,
        "no log row was written"
    );
}

/// SPEC-20261214-leaderless-spec-approval AC-3: the commit that first adds the log moves `HEAD`,
/// and the `--head` read before it stays valid.
#[test]
fn a_commit_that_only_adds_the_log_keeps_head_valid() {
    let mut w = World::new();
    git(&w.project, &["rm", "-q", "--", LOG_REL]);
    git(
        &w.project,
        &["commit", "-q", "-m", "fixture: no log at head"],
    );
    w.head = git(&w.project, &["rev-parse", "HEAD"]);
    w.commit(&[(LOG_REL, LOG)]);
    assert_head_still_valid(&w, LOG);
}

/// SPEC-20261214-leaderless-spec-approval AC-3: commits that only append to the log keep `--head`
/// valid.
#[test]
fn commits_that_only_append_to_the_log_keep_head_valid() {
    let w = World::new();
    let once = format!("{LOG}{LATER_ROW}");
    let twice = format!("{once}{LATER_ROW}");
    w.commit(&[(LOG_REL, &once)]);
    w.commit(&[(LOG_REL, &twice)]);
    assert_head_still_valid(&w, &twice);
}

/// SPEC-20261214-leaderless-spec-approval AC-3: one commit that changes the log and the SPEC.
#[test]
fn a_commit_that_changes_the_spec_with_the_log_is_refused() {
    let w = World::new();
    w.commit(&[
        (LOG_REL, &format!("{LOG}{LATER_ROW}")),
        (&spec_rel(), &changed_spec()),
    ]);
    assert_head_moved_refusal(&w, LOG_REL, &[]);
}

/// SPEC-20261214-leaderless-spec-approval AC-3: each commit is judged, not the two ends; a SPEC
/// change that a later commit takes back still refuses.
#[test]
fn a_spec_change_that_was_reverted_is_refused() {
    let w = World::new();
    w.commit(&[(&spec_rel(), &changed_spec())]);
    w.commit(&[(&spec_rel(), SPEC)]);
    w.commit(&[(LOG_REL, &format!("{LOG}{LATER_ROW}"))]);
    assert_head_moved_refusal(&w, LOG_REL, &[]);
}

/// SPEC-20261214-leaderless-spec-approval AC-3: a commit of another file.
#[test]
fn a_commit_of_another_file_is_refused() {
    let w = World::new();
    w.commit(&[("docs/other.md", "other\n")]);
    w.commit(&[(LOG_REL, &format!("{LOG}{LATER_ROW}"))]);
    assert_head_moved_refusal(&w, LOG_REL, &[]);
}

/// SPEC-20261214-leaderless-spec-approval AC-3: a merge commit, here one that changes the SPEC
/// itself; the only other commit in the range changes the log alone.
#[test]
fn a_merge_commit_in_the_range_is_refused() {
    let w = World::new();
    git(&w.project, &["checkout", "-q", "-b", "side"]);
    w.commit(&[(LOG_REL, &format!("{LOG}{LATER_ROW}"))]);
    git(&w.project, &["checkout", "-q", "main"]);
    git(
        &w.project,
        &["merge", "-q", "--no-ff", "--no-commit", "side"],
    );
    w.commit(&[(&spec_rel(), &changed_spec())]);
    let parents = git(&w.project, &["rev-list", "--parents", "-n", "1", "HEAD"]);
    assert_eq!(parents.split(' ').count(), 3, "HEAD is a merge: {parents}");
    assert_head_moved_refusal(&w, LOG_REL, &[]);
}

/// SPEC-20261214-leaderless-spec-approval AC-3: a `--head` on another line of history, whose
/// range to `HEAD` holds a log-only commit and nothing else.
#[test]
fn a_head_that_is_not_an_ancestor_is_refused() {
    let mut w = World::new();
    git(&w.project, &["checkout", "-q", "-b", "side"]);
    let side = w.commit(&[("docs/side.md", "side\n")]);
    git(&w.project, &["checkout", "-q", "main"]);
    w.commit(&[(LOG_REL, &format!("{LOG}{LATER_ROW}"))]);
    w.head = side;
    assert_head_moved_refusal(&w, LOG_REL, &[]);
}

/// SPEC-20261214-leaderless-spec-approval AC-3: `--log` inside the project state folder never
/// moves the base.
#[test]
fn a_log_in_the_project_state_folder_is_refused() {
    let mut w = World::new();
    let rel = format!("{}/decisions.md", moai_cli::PROJECT_STATE_DIR);
    w.head = w.commit(&[(&rel, LOG)]);
    w.commit(&[(&rel, &format!("{LOG}{LATER_ROW}"))]);
    assert_head_moved_refusal(&w, &rel, &["--log", &rel]);
}

/// A project still on the earlier state folder: a log inside it never moves the base either.
#[test]
fn a_log_in_an_earlier_state_folder_is_refused() {
    let mut w = World::new();
    let earlier = moai_cli::state_root::EARLIER_PROJECT_DIR;
    let rel = format!("{earlier}/decisions.md");
    w.head = w.commit(&[(&rel, LOG)]);
    assert_eq!(moai_cli::state_root::dir(&w.project), earlier, "fixture");
    w.commit(&[(&rel, &format!("{LOG}{LATER_ROW}"))]);
    assert_head_moved_refusal(&w, &rel, &["--log", &rel]);
}

/// The table header of a log the command creates (SPEC-20261214-leaderless-spec-approval D-7).
const NEW_LOG_HEADER: &str = "| Time (KST) | Subject | Decision | Card | Note |";

/// SPEC-20261214-leaderless-spec-approval AC-2: a log that is neither tracked nor on disk is
/// created with its folders and its table, and the next approval appends to that table.
#[test]
fn a_missing_log_is_created_and_the_next_approval_appends() {
    let w = World::new();
    let rel = "notes/approvals/decisions.md";
    let r = result(&w.approve(S_LEADER, &w.digest, &["--log", rel]));
    assert_eq!(r["log"]["mode"], json!("created-untracked"), "{r}");
    let created = fs::read_to_string(w.project.join(rel)).unwrap();
    let lines: Vec<&str> = created.lines().collect();
    assert_eq!(lines.len(), 3, "header, separator, one row: {created}");
    assert_eq!(lines[0], NEW_LOG_HEADER);
    assert_eq!(lines[1], "| --- | --- | --- | --- | --- |");
    assert!(lines[2].contains(&w.digest), "{created}");
    assert_eq!(
        lines[2].matches('|').count(),
        lines[0].matches('|').count(),
        "the row has the header's columns: {created}"
    );
    assert!(created.ends_with('\n'), "{created}");

    let again = result(&w.approve(S_LEADER, &w.digest, &["--log", rel]));
    assert_eq!(again["log"]["mode"], json!("applied-untracked"), "{again}");
    let after = fs::read_to_string(w.project.join(rel)).unwrap();
    let added = after.strip_prefix(&created).expect("the first table stays");
    assert_eq!(added.matches('\n').count(), 1, "one row: {added}");
    assert!(added.contains(&w.digest), "{added}");
}

/// SPEC-20261214-leaderless-spec-approval AC-2: a log tracked at `HEAD` and missing from disk is
/// refused, never created anew.
#[test]
fn a_tracked_log_deleted_from_disk_is_refused() {
    let w = World::new();
    fs::remove_file(w.project.join(LOG_REL)).unwrap();
    let notes = w.notes();
    let message = refusal(&w.approve(S_LEADER, &w.digest, &[]));
    assert!(
        message.contains("decision append log unreadable"),
        "{message}"
    );
    assert!(!w.project.join(LOG_REL).exists(), "nothing was created");
    assert_eq!(w.notes(), notes, "no note was written");
}

/// SPEC-20261214-leaderless-spec-approval AC-2: creating a log keeps the path refusals: outside
/// the repository, through a symlink, a path that cannot be read, a folder that cannot be
/// written.
#[test]
fn a_log_that_cannot_be_created_safely_is_refused() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let w = World::new();
    let outside = w.project.parent().unwrap().join("outside");
    fs::create_dir(&outside).unwrap();
    symlink(&outside, w.project.join("link")).unwrap();
    symlink(outside.join("target.md"), w.project.join("dangling.md")).unwrap();
    fs::create_dir(w.project.join("folder.md")).unwrap();
    let sealed = w.project.join("sealed");
    fs::create_dir(&sealed).unwrap();
    fs::set_permissions(&sealed, fs::Permissions::from_mode(0o555)).unwrap();
    let absolute = outside.join("absolute.md");
    let notes = w.notes();
    for (rel, why) in [
        ("../outside/parent.md", "relative path"),
        (absolute.to_str().unwrap(), "relative path"),
        ("link/log.md", "symlink"),
        ("dangling.md", "symlink"),
        ("folder.md", "nor readable in the working copy"),
        ("sealed/new/log.md", "could not be created"),
    ] {
        let message = refusal(&w.approve(S_LEADER, &w.digest, &["--log", rel]));
        assert!(message.contains(why), "{rel}: {message}");
    }
    fs::set_permissions(&sealed, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        fs::read_dir(&outside).unwrap().count(),
        0,
        "nothing outside"
    );
    assert_eq!(fs::read_dir(&sealed).unwrap().count(), 0, "nothing sealed");
    assert_eq!(w.notes(), notes, "no note was written");
}

/// SPEC-20261214-leaderless-spec-approval AC-2: `--help` shows the header of a new log on its own
/// line.
#[test]
fn help_shows_the_table_header_of_a_new_log() {
    let home = TempHome::new();
    let out = World::moai(&home, None, &["spec", "approve", "--help"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(
        help.lines().any(|line| line.trim() == NEW_LOG_HEADER),
        "{help}"
    );
}

/// The holder's approval is refused, with the head's digest and with a wrong one: no digest is
/// printed and nothing is written. Answers the message of the first call.
fn assert_refused(w: &World, session: &str) -> String {
    let (notes, log, spec_file) = (w.notes(), w.log_bytes(), w.spec_bytes());
    let wrong = w.other_digest();
    let mut messages = [&w.digest, &wrong].map(|digest| {
        let message = refusal(&w.approve(session, digest, &[]));
        assert!(!message.contains("sha256:"), "{message}");
        message
    });
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(w.log_bytes(), log, "no log row was written");
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
    std::mem::take(&mut messages[0])
}

/// A refusal of the card holder's own conditions names the way to hold the card.
fn assert_names_the_way(message: &str) {
    assert!(message.contains("`card take`"), "{message}");
    assert!(message.contains("`card spec`"), "{message}");
}

/// The refusal when a leader left a trace and none holds a live lease.
const NO_LIVE_LEADER: &str = "spec approve refused: no registered leader entry holds a live \
                              lease; the user's approval is recorded only through the leader";

/// SPEC-20261214-leaderless-spec-approval AC-1: with no leader ever registered, the card holder
/// records the approval, the three records say so, and `--apply` inserts the block.
#[test]
fn a_card_holder_records_and_applies_when_no_leader_is_registered() {
    let w = World::new_held();
    let (notes, log) = (w.notes(), w.log_bytes());
    let r = result(&w.approve(S_HOLDER, &w.digest, &[]));
    assert_eq!(r["recorded_by"], json!(HOLDER_MARK), "{r}");
    assert_eq!(w.notes(), notes + 1, "one note was written");
    assert_eq!(w.last_note_author(), S_HOLDER);
    let body = w.last_note_body();
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(
        lines,
        [
            user_decision_line(&w.card, 1, &w.digest),
            format!("- 근거: {BASIS}"),
            format!("- {HOLDER_MARK}"),
        ]
    );
    let new_log = w.log_bytes();
    let added = String::from_utf8(new_log[log.len()..].to_vec()).unwrap();
    assert!(
        added.ends_with(&format!("| digest {}; {HOLDER_MARK} |\n", w.digest)),
        "{added}"
    );
    let block = r["approval_block"].as_str().unwrap().to_string();
    let (_, apply) = spec(&w, S_HOLDER, &["approve", "--apply", ID, "--card", &w.card]);
    assert_eq!(apply["result"]["applied"], json!(true), "{apply}");
    let file = String::from_utf8(w.spec_bytes()).unwrap();
    assert!(file.contains(&format!("{block}\n")), "{file}");
}

/// SPEC-20261214-leaderless-spec-approval AC-1: the holder mark belongs to the holder's record
/// only; a leader's record keeps its two-line note, its row and its answer.
#[test]
fn a_leader_record_carries_no_holder_mark() {
    let w = World::new();
    let r = result(&w.approve(S_LEADER, &w.digest, &[]));
    assert_eq!(r.get("recorded_by"), None, "{r}");
    assert_eq!(w.last_note_body().lines().count(), 2);
    let log = String::from_utf8(w.log_bytes()).unwrap();
    assert!(
        log.ends_with(&format!("| digest {} |\n", w.digest)),
        "{log}"
    );
}

/// SPEC-20261214-leaderless-spec-approval AC-1: an agent lane that holds the card records, its
/// launcher lock held; its worktree is a linked worktree of the clone `--project` names.
#[test]
fn a_lane_holder_in_a_linked_worktree_records() {
    let w = World::new_leaderless();
    let linked = w.home.path().join("work").join("demo-lane");
    let linked = linked.to_str().unwrap();
    git(&w.project, &["worktree", "add", "-q", "--detach", linked]);
    World::register(&w.home, &w.project, S_HOLDER, "agent-1", "agent");
    let _lane = w.hold_lock("agent-1");
    w.take(linked);
    w.link_spec(&w.card);
    let r = result(&w.approve(S_HOLDER, &w.digest, &[]));
    assert_eq!(r["recorded_by"], json!(HOLDER_MARK), "{r}");
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a session that does not hold the card, one with
/// no session id, and the holder once it gave the card back.
#[test]
fn a_session_that_does_not_hold_the_card_is_refused() {
    let w = World::new_leaderless();
    let generation = w.take(&w.p());
    w.link_spec(&w.card);
    assert_names_the_way(&assert_refused(&w, S_OTHER));
    assert_names_the_way(&assert_refused(&w, "not a session id"));
    result(&World::moai(
        &w.home,
        Some(S_HOLDER),
        &[
            "card",
            "release",
            &w.card,
            "--generation",
            &generation.to_string(),
            "--project",
            &w.p(),
        ],
    ));
    assert_names_the_way(&assert_refused(&w, S_HOLDER));
}

/// SPEC-20261214-leaderless-spec-approval AC-1: the holder's lease has ended.
#[test]
fn a_holder_whose_lease_ended_is_refused() {
    let w = World::new_held();
    w.set_reservation("lease_until = 1");
    assert_names_the_way(&assert_refused(&w, S_HOLDER));
}

/// SPEC-20261214-leaderless-spec-approval AC-1: the held card does not name the SPEC, though
/// another card does.
#[test]
fn a_held_card_that_does_not_name_the_spec_is_refused() {
    let w = World::new_leaderless();
    w.take(&w.p());
    let added = result(&World::moai(
        &w.home,
        None,
        &[
            "card",
            "add",
            "--title",
            "another card of the spec",
            "--scope",
            "docs/",
            "--ac",
            "it works",
            "--project",
            &w.p(),
        ],
    ));
    w.link_spec(added["name"].as_str().unwrap());
    assert_names_the_way(&assert_refused(&w, S_HOLDER));
}

/// SPEC-20261214-leaderless-spec-approval AC-1: with a registered leader the holder gets the
/// same refusal as any peer.
#[test]
fn a_registered_leader_still_refuses_the_holder() {
    let w = World::new_held();
    World::register(&w.home, &w.project, S_LEADER, LEADER_NAME, "leader");
    assert_eq!(
        assert_refused(&w, S_HOLDER),
        format!(
            "spec approve refused: the approval is recorded only in the registered leader \
             session ({LEADER_NAME}); a peer session's message is never the user's approval"
        )
    );
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a leader that registered once and whose lease
/// ended.
#[test]
fn an_ended_leader_entry_refuses_the_holder() {
    let w = World::new_held();
    World::register(&w.home, &w.project, S_LEADER, LEADER_NAME, "leader");
    w.end_lease(LEADER_NAME);
    // The registration also left the mark under HOME, which refuses on its own. Take it away,
    // so the ended entry is the only sign and only the entry check can refuse.
    fs::remove_file(leader_mark(&w.home)).unwrap();
    assert!(!w.registry().join(format!("{LEADER_NAME}.live")).exists());
    assert_no_leader_record(&w);
    assert_eq!(assert_refused(&w, S_HOLDER), NO_LIVE_LEADER);
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a leader entry is one of mode `leader` or of a
/// leader's name; each alone refuses.
#[test]
fn every_shape_of_leader_entry_refuses_the_holder() {
    let w = World::new_held();
    for (name, mode) in [
        ("coordinator", Some("leader")),
        ("leader", None),
        ("leader-demo", Some("agent")),
        ("demo-leader", None),
    ] {
        let file = w.registry().join(format!("{name}.json"));
        let mut entry = json!({
            "schema_version": 1,
            "name": name,
            "instance": lane_registry::new_instance(),
            "lease_until": 1,
        });
        if let Some(mode) = mode {
            entry["mode"] = json!(mode);
        }
        fs::write(&file, entry.to_string()).unwrap();
        assert_eq!(assert_refused(&w, S_HOLDER), NO_LIVE_LEADER, "{name}");
        fs::remove_file(&file).unwrap();
    }
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a held leader lock refuses with no entry at all,
/// and so does the lock file an exited leader left.
#[test]
fn a_held_leader_lock_refuses_the_holder() {
    let w = World::new_held();
    let lock = w.hold_lock(LEADER_NAME);
    assert_eq!(assert_refused(&w, S_HOLDER), NO_LIVE_LEADER);
    drop(lock);
    assert_eq!(assert_refused(&w, S_HOLDER), NO_LIVE_LEADER);
}

/// SPEC-20261214-leaderless-spec-approval AC-1: an unheld lock file of a leader's name is all a
/// released or exited leader leaves in the registry; it alone refuses.
#[test]
fn a_leader_lock_file_alone_refuses_the_holder() {
    let w = World::new_held();
    for name in ["leader", LEADER_NAME, "demo-leader"] {
        let file = w.registry().join(format!("{name}.live"));
        fs::write(&file, "").unwrap();
        assert_eq!(assert_refused(&w, S_HOLDER), NO_LIVE_LEADER, "{name}");
        fs::remove_file(&file).unwrap();
    }
    assert!(!leader_mark(&w.home).exists(), "the file was the only sign");
    result(&w.approve(S_HOLDER, &w.digest, &[]));
}

/// Where a leader registration leaves its lasting mark: the project's ledger folder under HOME.
fn leader_mark(home: &TempHome) -> PathBuf {
    ledger::location::project_dir(home.path(), "demo")
        .unwrap()
        .join("leader-registered")
}

/// Releases the entry of `LEADER_NAME` that `registered` answered for, as `S_LEADER`.
fn release_leader(w: &World, registered: &Value) {
    let instance = registered["instance"].as_str().expect("an instance");
    let released = World::session_register(
        &w.home,
        &w.project,
        S_LEADER,
        LEADER_NAME,
        &["--release", "--instance", instance],
    );
    assert_eq!(released["status"], json!("released"), "{released}");
}

/// The registry of the clone holds no entry and no lock file of a leader.
fn assert_no_registry_sign(w: &World) {
    let dir = w.registry();
    assert!(
        lane_registry::entry_file(&dir, LEADER_NAME)
            .unwrap()
            .is_none(),
        "no leader entry"
    );
    assert!(!dir.join(format!("{LEADER_NAME}.live")).exists());
}

/// The ledger holds no event and no note signed with a leader's name.
fn assert_no_leader_record(w: &World) {
    for sql in [
        "SELECT count(*) FROM event WHERE actor LIKE '%leader%'",
        "SELECT count(*) FROM card_note WHERE author LIKE '%leader%'",
    ] {
        assert_eq!(w.count(sql), 0, "{sql}");
    }
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a leader that released its entry leaves nothing
/// in the registry; the mark under HOME stays and refuses the holder.
#[test]
fn a_released_leader_still_refuses_the_holder() {
    let w = World::new_held();
    let registered = World::register(&w.home, &w.project, S_LEADER, LEADER_NAME, "leader");
    release_leader(&w, &registered);
    assert_no_registry_sign(&w);
    assert_no_leader_record(&w);
    assert!(leader_mark(&w.home).is_file(), "the release keeps the mark");
    assert_eq!(assert_refused(&w, S_HOLDER), NO_LIVE_LEADER);
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a leader registered in the original only. Its
/// clone has a registry of its own and shares the ledger folder, so the mark refuses the holder
/// there, and `--apply` in the original finds no record.
#[test]
fn a_clone_is_refused_when_a_leader_registered_only_in_the_original() {
    let w = World::new_leaderless();
    World::register(&w.home, &w.project, S_LEADER, LEADER_NAME, "leader");
    let other = w.home.path().join("work").join("demo-clone");
    let other_path = other.to_str().unwrap();
    git(&w.project, &["clone", "-q", &w.p(), other_path]);
    w.take(other_path);
    w.link_spec(&w.card);
    assert_no_leader_record(&w);
    let (notes, log, spec_file) = (
        w.notes(),
        fs::read(other.join(LOG_REL)).unwrap(),
        w.spec_bytes(),
    );
    let message = refusal(&w.approve_in(other_path, S_HOLDER, &w.digest, &[]));
    assert_eq!(message, NO_LIVE_LEADER);
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(fs::read(other.join(LOG_REL)).unwrap(), log, "no log row");
    refusal(&w.spec_out(S_HOLDER, &["approve", "--apply", ID, "--card", &w.card]));
    assert_eq!(w.spec_bytes(), spec_file, "the SPEC file is untouched");
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a registration and every renewal of a leader
/// entry leave the mark; an agent registration leaves none.
#[test]
fn a_leader_registration_leaves_the_mark() {
    let w = World::new_leaderless();
    let lane = World::register(&w.home, &w.project, S_OTHER, "agent-1", "agent");
    assert!(!leader_mark(&w.home).exists(), "an agent leaves no mark");
    assert_eq!(lane.get("warning"), None, "{lane}");

    let first = World::register(&w.home, &w.project, S_LEADER, LEADER_NAME, "leader");
    assert!(leader_mark(&w.home).is_file(), "the first registration");
    assert_eq!(first.get("warning"), None, "{first}");

    let again = World::register(&w.home, &w.project, S_LEADER, LEADER_NAME, "leader");
    assert_eq!(again["status"], json!("renewed"), "{again}");
    assert_eq!(again.get("warning"), None, "an existing mark: {again}");

    // A renewal that names no mode keeps the leader mode, so it marks too.
    fs::remove_file(leader_mark(&w.home)).unwrap();
    let kept = World::session_register(&w.home, &w.project, S_LEADER, LEADER_NAME, &[]);
    assert_eq!(kept["status"], json!("renewed"), "{kept}");
    assert!(leader_mark(&w.home).is_file(), "the renewal");
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a mark that cannot be written never stops the
/// registration; the answer says so.
#[test]
fn a_mark_that_cannot_be_written_does_not_stop_the_registration() {
    use std::os::unix::fs::PermissionsExt;

    let w = World::new_leaderless();
    let folder = leader_mark(&w.home).parent().unwrap().to_path_buf();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    let registered = World::register(&w.home, &w.project, S_LEADER, LEADER_NAME, "leader");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(registered["status"], json!("registered"), "{registered}");
    assert!(registered["warning"].is_string(), "{registered}");
    assert!(!leader_mark(&w.home).exists(), "nothing was written");
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a HOME in a stopped move is not written into;
/// the registration goes on with the warning.
#[test]
fn a_leader_registration_writes_no_mark_into_a_home_in_a_stopped_move() {
    let home = TempHome::new();
    let project = home.project("demo");
    git(&project, &["init", "-q", "-b", "main"]);
    home.make_interrupted_generation();
    let registered = World::register(&home, &project, S_LEADER, LEADER_NAME, "leader");
    assert_eq!(registered["status"], json!("registered"), "{registered}");
    assert!(registered["warning"].is_string(), "{registered}");
    assert!(
        !moai_cli::home_root::path(home.path()).exists(),
        "nothing was created"
    );
}

/// The names the leader rule covers.
const LEADER_SHAPES: [&str; 3] = ["leader", LEADER_NAME, "demo-leader"];

/// SPEC-20261214-leaderless-spec-approval AC-1: a card note signed with a leader's name is the
/// only sign, as a ledger written before the mark holds it.
#[test]
fn a_leader_note_alone_refuses_the_holder() {
    for name in LEADER_SHAPES {
        let w = World::new_held();
        w.add_bare_note(name);
        assert_eq!(assert_refused(&w, S_HOLDER), NO_LIVE_LEADER, "{name}");
    }
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a ledger event of a leader is the only sign.
#[test]
fn a_leader_event_alone_refuses_the_holder() {
    for name in LEADER_SHAPES {
        let w = World::new_held();
        w.add_bare_event(name);
        assert_eq!(assert_refused(&w, S_HOLDER), NO_LIVE_LEADER, "{name}");
    }
}

/// SPEC-20261214-leaderless-spec-approval AC-1: names that only resemble a leader's leave the
/// holder path open.
#[test]
fn names_that_are_not_a_leaders_do_not_refuse() {
    let w = World::new_held();
    for name in ["agent-1", "leaderboard", "demo-leader-2", "Leader"] {
        w.add_bare_note(name);
        w.add_bare_event(name);
    }
    for name in ["agent-1", "leaderboard"] {
        fs::write(w.registry().join(format!("{name}.live")), "").unwrap();
    }
    result(&w.approve(S_HOLDER, &w.digest, &[]));
}

/// SPEC-20261214-leaderless-spec-approval AC-1: ledger records that cannot be read are never
/// "no leader".
#[test]
fn a_ledger_whose_records_cannot_be_read_refuses_the_holder() {
    let w = World::new_held();
    w.ledger_exec("ALTER TABLE card_note RENAME TO card_note_moved", []);
    let log = w.log_bytes();
    let message = refusal(&w.approve(S_HOLDER, &w.digest, &[]));
    assert!(
        message.contains("the leader record cannot be read"),
        "{message}"
    );
    assert!(!message.contains("sha256:"), "{message}");
    assert_eq!(w.log_bytes(), log, "no log row was written");
}

/// SPEC-20261214-leaderless-spec-approval AC-2: no new or untracked log is written under git's
/// or the host's folder, in any letter case; a folder that only resembles one is fine.
#[test]
fn a_log_under_git_or_host_folders_is_refused() {
    let w = World::new();
    let existing = ".claude/existing.md";
    fs::create_dir_all(w.project.join(".claude")).unwrap();
    fs::write(w.project.join(existing), LOG).unwrap();
    let notes = w.notes();
    for rel in [
        ".git/decisions.md",
        ".claude/decisions.md",
        ".Git/decisions.md",
        "sub/.CLAUDE/decisions.md",
        existing,
    ] {
        let message = refusal(&w.approve(S_LEADER, &w.digest, &["--log", rel]));
        assert!(message.contains(".git or .claude"), "{rel}: {message}");
        if rel != existing {
            assert!(!w.project.join(rel).exists(), "{rel} was created");
        }
    }
    assert_eq!(fs::read_to_string(w.project.join(existing)).unwrap(), LOG);
    assert!(!w.project.join("sub").exists(), "no folder was made");
    assert_eq!(w.notes(), notes, "no note was written");
    for rel in [
        ".github/decisions.md",
        "claude/decisions.md",
        "a.git/log.md",
    ] {
        let r = result(&w.approve(S_LEADER, &w.digest, &["--log", rel]));
        assert_eq!(r["log"]["mode"], json!("created-untracked"), "{rel}: {r}");
    }
}

/// SPEC-20261214-leaderless-spec-approval AC-1: an entry that is not one, and a lock that cannot
/// be probed: whether a leader is there cannot be told.
#[test]
fn an_unreadable_registry_item_refuses_the_holder() {
    let w = World::new_held();
    let entry = w.registry().join("agent-1.json");
    fs::write(&entry, "not json").unwrap();
    let message = assert_refused(&w, S_HOLDER);
    assert!(
        message.contains("session registry cannot be read"),
        "{message}"
    );
    fs::remove_file(&entry).unwrap();
    fs::create_dir(w.registry().join("agent-1.live")).unwrap();
    let message = assert_refused(&w, S_HOLDER);
    assert!(
        message.contains("session registry cannot be read"),
        "{message}"
    );
}

/// SPEC-20261214-leaderless-spec-approval AC-1: another clone of the project shares its ledger
/// but not its registry, so a leader of the first clone would not be seen there.
#[test]
fn another_clone_is_refused() {
    let w = World::new_held();
    let other = w.home.path().join("work").join("demo-clone");
    let other_path = other.to_str().unwrap();
    git(&w.project, &["clone", "-q", &w.p(), other_path]);
    let (notes, log) = (w.notes(), fs::read(other.join(LOG_REL)).unwrap());
    let message = refusal(&w.approve_in(other_path, S_HOLDER, &w.digest, &[]));
    assert!(message.contains("clone"), "{message}");
    assert!(!message.contains("sha256:"), "{message}");
    assert_names_the_way(&message);
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(fs::read(other.join(LOG_REL)).unwrap(), log, "no log row");
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a reservation taken outside any git worktree
/// records none, so no clone can be matched to it.
#[test]
fn a_reservation_without_a_worktree_is_refused() {
    let w = World::new_held();
    w.set_reservation("worktree = NULL");
    assert_names_the_way(&assert_refused(&w, S_HOLDER));
}

/// SPEC-20261214-leaderless-spec-approval AC-1: a relative worktree would be read from the folder
/// the command runs in, so it names no clone.
#[test]
fn a_reservation_with_a_relative_worktree_is_refused() {
    let w = World::new_held();
    w.set_reservation("worktree = '.'");
    let (notes, log) = (w.notes(), w.log_bytes());
    // Run from the project, where `.` would read as the project's own clone.
    let out = w
        .home
        .command(&[
            "spec",
            "approve",
            ID,
            "--card",
            &w.card,
            "--head",
            &w.head,
            "--digest",
            &w.digest,
            "--decision",
            BASIS,
        ])
        .env(SESSION_VAR, S_HOLDER)
        .current_dir(&w.project)
        .stdin(Stdio::null())
        .output()
        .expect("run moai");
    let message = refusal(&out);
    assert!(!message.contains("sha256:"), "{message}");
    assert_names_the_way(&message);
    assert_eq!(w.notes(), notes, "no note was written");
    assert_eq!(w.log_bytes(), log, "no log row was written");
}
