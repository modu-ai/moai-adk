//! SPEC-20261214-release-finish-command: `card release-finish --head <40 hex> --by leader` records
//! the merge of the remote `main` in the integration branch and makes the local `main` name it.
//! Throwaway repositories, a bare `origin` and a throwaway HOME; `integ` is the integration
//! branch and `work` is checked out in the primary checkout, so `main` is free to move.
#![cfg(unix)]

use crate::common;
use common::home::TempHome;
use moai_cli::card::guard;
use moai_cli::ledger;
use moai_cli::spec_doc::{self, Options};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const SPEC: &str = "SPEC-20261117-release-fixture";
const BRANCH: &str = "integ";
const PREFIX: &str = "card release-finish refused: ";
const SCAN_TABLE: &str = "{\"scans\": [{\"id\": \"notes-rule\", \"always\": true, \"tests\": [\"tests/notes.rs::notes_rule\"], \"checks\": [\"cargo test --offline --locked --test notes notes_rule\"], \"rules\": [\"tests/notes.rs\"], \"scope\": [{\"prefix\": \"notes/\", \"suffixes\": [\".md\"]}], \"rejects\": \"a note the rule refuses\"}]}";
const NOTHING: &str = "; nothing was changed";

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

/// A commit on `parents[0]` (with the further parents) that adds `files`; no ref moves.
fn commit_files(repo: &Path, parents: &[&str], files: &[(&str, &str)]) -> String {
    let index = repo.join(".git/put-on-index");
    let index = if repo.join(".git").is_dir() {
        index
    } else {
        repo.join("put-on-index")
    };
    let with_index = |args: &[&str]| -> String {
        let out = common::git::command()
            .arg("-C")
            .arg(repo)
            .args(args)
            .env("GIT_INDEX_FILE", &index)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    with_index(&["read-tree", parents[0]]);
    for (path, content) in files {
        let file = repo.join("put-on-blob.tmp");
        fs::write(&file, content).unwrap();
        let blob = git(repo, &["hash-object", "-w", file.to_str().unwrap()]);
        fs::remove_file(&file).unwrap();
        with_index(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{blob},{path}"),
        ]);
    }
    let tree = with_index(&["write-tree"]);
    fs::remove_file(&index).unwrap();
    commit_tree(repo, &tree, parents)
}

fn commit_tree(repo: &Path, tree: &str, parents: &[&str]) -> String {
    let mut args = vec!["commit-tree", tree];
    for parent in parents {
        args.extend(["-p", parent]);
    }
    args.extend(["-m", "a change"]);
    git(repo, &args)
}

fn tree_of(repo: &Path, commit: &str) -> String {
    git(repo, &["rev-parse", &format!("{commit}^{{tree}}")])
}

fn git_executable() -> PathBuf {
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
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// A refusal of the command: exit 1, `ok` false. Answers the message.
fn refusal(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(1), "{}", said(out));
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {}", said(out)));
    assert_eq!(v["ok"], json!(false), "{v}");
    let message = v["error"]["message"].as_str().unwrap().to_string();
    assert!(message.starts_with(PREFIX), "{message}");
    message
}

fn spec_text() -> String {
    let body =
        "## Intent\n\nLogins fail.\n\n## Requirements\n\n- REQ-1: When a user sends a valid \
                password, the server shall accept the login. · failure: none\n\n## Acceptance\n\n\
                - AC-1 (REQ-1): it logs in · verify: `cargo test --test login`\n\n## Result\n\n\
                - AC-1 (REQ-1): met · evidence: the fixture test\n\n## Scope\n\n\
                - write: `src/login.rs`\n\n## Plan\n\n1. Fix it.\n";
    let front = |status: &str, extra: &str| {
        format!(
            "---\nid: {SPEC}\ntitle: \"Release fixture\"\nstatus: {status}\nrevision: 1\n\
             created: 2026-11-17\n{extra}---\n\n# Release fixture\n\n"
        )
    };
    let draft = spec_doc::parse(
        &format!("{}{body}", front("draft", "")),
        &Options::default(),
    );
    let digest = draft.digest.expect("a draft has a digest");
    let approval = format!(
        "approval:\n  by: user\n  at: 2026-11-17\n  basis: test selection\n  digest: {digest}\n"
    );
    format!("{}{body}", front("approved", &approval))
}

/// The local branches and the ledger events.
#[derive(Debug, PartialEq)]
struct Snap {
    refs: String,
    events: (i64, i64),
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    origin: PathBuf,
    real_git: PathBuf,
    scripts: tempfile::TempDir,
    /// The first commit: the `main` of the release before.
    c0: String,
    remote_copy: std::cell::Cell<bool>,
    integration: std::cell::RefCell<String>,
    git_bin: std::cell::RefCell<PathBuf>,
}

impl World {
    fn new() -> Self {
        let w = World::bare();
        w.register_leader(S_LEAD);
        w
    }

    /// A project with `origin` whose `main` is the first commit, and no leader registered.
    fn bare() -> Self {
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
        fs::write(project.join("Cargo.toml"), "[workspace]\n").unwrap();
        fs::create_dir_all(project.join("tools")).unwrap();
        fs::write(project.join("tools/repo_scans.json"), SCAN_TABLE).unwrap();
        let dir = project.join(spec_doc::SPECS_DIR).join(SPEC);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("spec.md"), spec_text()).unwrap();
        git(
            &project,
            &["add", "a.txt", "Cargo.toml", "tools", spec_doc::SPECS_DIR],
        );
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        git(&project, &["checkout", "-q", "-b", "work"]);
        let scripts = tempfile::tempdir().unwrap();
        let origin = scripts.path().join("origin.git");
        git(
            scripts.path(),
            &["init", "-q", "--bare", origin.to_str().unwrap()],
        );
        git(
            &project,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        git(&project, &["push", "-q", "origin", "main", "integ"]);
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            origin,
            real_git: git_executable(),
            scripts,
            c0,
            remote_copy: std::cell::Cell::new(false),
            integration: std::cell::RefCell::new(BRANCH.to_string()),
            git_bin: std::cell::RefCell::new(git_executable()),
        };
        w.install_fake_cargo();
        w
    }

    fn fakes(&self) -> PathBuf {
        self.scripts.path().join("fakes")
    }

    fn cargo_log(&self) -> PathBuf {
        self.scripts.path().join("cargo-calls.log")
    }

    fn install_fake_cargo(&self) {
        fs::create_dir_all(self.fakes()).unwrap();
        self.script(
            "fakes/cargo",
            &format!(
                "#!/bin/sh\necho \"cargo $*\" >> '{}'\nexit 0\n",
                self.cargo_log().display()
            ),
        );
    }

    fn script(&self, name: &str, text: &str) -> PathBuf {
        let path = self.scripts.path().join(name);
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// A `git` for the `moai` children: `body` runs first, then the real git with the arguments.
    fn wrap_git(&self, body: &str) {
        let script = self.script(
            "git-wrap",
            &format!(
                "#!/bin/sh\nREAL='{}'\n{body}\nexec \"$REAL\" \"$@\"\n",
                self.real_git.display()
            ),
        );
        *self.git_bin.borrow_mut() = script;
    }

    fn unwrap_git(&self) {
        *self.git_bin.borrow_mut() = self.real_git.clone();
    }

    fn write_profile(&self) {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        let mut profile = json!({
            "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
            "development_methods": ["sdd"], "hosts": ["claude"],
            "work_flow": {"flow": "m-flow", "integration_branch": *self.integration.borrow()}
        });
        if self.remote_copy.get() {
            profile["remote_copy"] = json!(true);
        }
        fs::write(&cfg, serde_json::to_vec(&profile).unwrap()).unwrap();
    }

    fn register_leader(&self, session: &str) {
        let out = self.run(
            Some(session),
            &[
                "session-register",
                &self.p,
                "--name",
                "leader",
                "--mode",
                "leader",
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    }

    fn path_var(&self) -> OsString {
        std::env::join_paths([
            self.fakes(),
            self.real_git.parent().unwrap().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ])
        .unwrap()
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.current_dir(&self.project)
            .env("MOAI_GIT_BIN", &*self.git_bin.borrow())
            .env("PATH", self.path_var())
            .env("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0")
            .env(
                "MOAI_TEST_LAND_SYNC_CHECK",
                self.scripts.path().join("red-check"),
            );
        match session {
            Some(id) => cmd.env(SESSION_VAR, id),
            None => cmd.env_remove(SESSION_VAR),
        };
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.write_profile();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all)
    }

    fn finish_as(&self, session: Option<&str>, head: &str, by: &str) -> Output {
        self.card(session, &["release-finish", "--head", head, "--by", by])
    }

    fn finish(&self, head: &str) -> Output {
        self.finish_as(Some(S_LEAD), head, "leader")
    }

    fn rev(&self, reference: &str) -> String {
        git(&self.project, &["rev-parse", reference])
    }

    fn integ(&self) -> String {
        self.rev("refs/heads/integ")
    }

    fn local_main(&self) -> Option<String> {
        let out = common::git::git_raw(
            &self.project,
            &["rev-parse", "--verify", "--quiet", "refs/heads/main"],
        );
        out.success.then(|| out.stdout.trim().to_string())
    }

    fn remote_ref(&self, name: &str) -> String {
        git(&self.origin, &["rev-parse", name])
    }

    fn set(&self, branch: &str, commit: &str) {
        git(
            &self.project,
            &["update-ref", &format!("refs/heads/{branch}"), commit],
        );
    }

    fn is_ancestor(&self, a: &str, b: &str) -> bool {
        common::git::git_raw(&self.project, &["merge-base", "--is-ancestor", a, b]).success
    }

    /// The release commits land on the integration branch: answers the release head.
    fn release_head(&self) -> String {
        let head = commit_files(&self.project, &[&self.integ()], &[("notes/r.md", "r\n")]);
        self.set(BRANCH, &head);
        head
    }

    /// `commit` becomes `main` on origin, without moving any local branch.
    fn publish_main(&self, commit: &str) {
        git(
            &self.project,
            &[
                "push",
                "-q",
                "-f",
                "origin",
                &format!("{commit}:refs/heads/main"),
            ],
        );
    }

    /// The release pull request: a two-parent merge of `previous` and `head` with the tree of
    /// `head`, published as `main` of origin.
    fn release_merge(&self, previous: &str, head: &str) -> String {
        let merge = commit_tree(
            &self.project,
            &tree_of(&self.project, head),
            &[previous, head],
        );
        self.publish_main(&merge);
        merge
    }

    /// A release ready to be recorded: (head, main on origin).
    fn released(&self) -> (String, String) {
        let head = self.release_head();
        let main = self.release_merge(&self.c0, &head);
        (head, main)
    }

    fn snap(&self) -> Snap {
        let refs = git(
            &self.project,
            &[
                "for-each-ref",
                "--format=%(refname) %(objectname) %(symref)",
                "refs/heads",
            ],
        );
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let events = l
            .conn()
            .query_row(
                "SELECT count(*), COALESCE(max(event_id), 0) FROM event",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        Snap { refs, events }
    }

    fn intent(&self) -> PathBuf {
        self.project.join(".git").join(guard::INTENT_FILE)
    }

    fn rows(&self, kind: &str) -> Vec<Value> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare("SELECT payload FROM event WHERE kind = ?1 ORDER BY event_id")
            .unwrap();
        let found: Vec<Value> = st
            .query_map([kind], |r| {
                let payload: String = r.get(0)?;
                Ok(serde_json::from_str(&payload).unwrap())
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        found
    }

    /// A refusal that changed nothing and names `needle`.
    fn refused_with(&self, out: &Output, needle: &str, before: &Snap) -> String {
        let message = refusal(out);
        assert!(message.contains(needle), "no {needle:?} in: {message}");
        assert!(message.ends_with(NOTHING), "{message}");
        assert_eq!(&self.snap(), before, "refs or ledger changed");
        assert!(!self.intent().exists(), "an intent file stays");
        message
    }

    fn insert_event(&self, card: Option<&str>, actor: &str, kind: &str, payload: Value) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, ?4, ?5)",
            rusqlite::params![
                format!("test-{kind}-{rows}"),
                actor,
                card.map(|c| c.trim_start_matches("C-").parse::<i64>().unwrap()),
                kind,
                payload.to_string()
            ],
        )
        .unwrap();
    }

    /// Installs the guard hook the way a user does: `git-hooks-plan`, then `git-hooks-apply`.
    fn install_hooks(&self) {
        let bin = moai_cli::home_root::path(self.home.path()).join("bin");
        fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink(common::MOAI_BIN, bin.join("moai")).unwrap();
        self.write_profile();
        let plan = result(&self.run(None, &["git-hooks-plan", &self.p]));
        let token = plan["confirm_token"].as_str().unwrap().to_string();
        let applied = result(&self.run(
            None,
            &["git-hooks-apply", &self.p, "--confirm-git-hooks", &token],
        ));
        assert_eq!(applied["guard"]["record"], "written", "{applied}");
    }

    /// A git call of a person, with the HOME the hook finds `moai` in.
    fn hand(&self, args: &[&str]) -> Output {
        common::git::command()
            .arg("-C")
            .arg(&self.project)
            .args(args)
            .env("HOME", self.home.path())
            .env("PATH", self.path_var())
            .env_remove(SESSION_VAR)
            .stdin(Stdio::null())
            .output()
            .expect("run git")
    }

    /// A card taken by a lane and sent to review, its head passed by an auditor, landed by the
    /// leader on the integration tip; answers the card's landing answer.
    fn land_next(&self) -> Value {
        let added = result(&self.card(
            None,
            &[
                "add",
                "--title",
                "fixture card",
                "--kind",
                "task",
                "--scope",
                "apps/1/",
                "--ac",
                "one",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        self.insert_event(
            Some(&name),
            S_LEAD,
            "card.spec",
            json!({"from": null, "to": SPEC}),
        );
        result(&self.card(None, &["ready", &name]));
        result(&self.card(Some(S_A), &["take", &name]));
        result(&self.card(
            Some(S_A),
            &[
                "criterion",
                &name,
                "1",
                "--generation",
                "1",
                "--met",
                "--evidence",
                "receipt",
            ],
        ));
        result(&self.card(Some(S_A), &["review", &name, "--generation", "1"]));
        let parent = self.integ();
        let tree = tree_of(
            &self.project,
            &commit_files(&self.project, &[&parent], &[("notes/n.md", "n\n")]),
        );
        let head = git(
            &self.project,
            &[
                "commit-tree",
                &tree,
                "-p",
                &parent,
                "-m",
                &format!(
                    "a change\n\nMoai-Spec: {SPEC}\nMoai-Session: {S_A}:0123456789ab\nMoai-Verified: none"
                ),
            ],
        );
        self.insert_event(
            Some(&name),
            S_AUD,
            "card.verdict",
            json!({
                "head": head, "base": parent, "verdict": "pass", "tier": 0,
                "evidence": "the fixture's evidence", "receipt": null, "reviewer": S_AUD,
            }),
        );
        result(&self.card(
            Some(S_LEAD),
            &["land", &name, "--head", &head, "--by", "leader"],
        ))
    }
}

// ---- AC-1 -----------------------------------------------------------------------------------

/// AC-1: only the registered leader session, a full head and an integration branch that is not
/// `main` pass; each other call is refused and changes nothing.
#[test]
fn ac1_only_the_registered_leader_session_with_a_full_head_passes() {
    let w = World::new();
    let (head, _main) = w.released();
    let before = w.snap();
    w.refused_with(&w.finish_as(Some(S_A), &head, "leader"), "leader", &before);
    w.refused_with(&w.finish_as(None, &head, "leader"), "session id", &before);
    w.refused_with(
        &w.finish_as(Some(S_LEAD), &head, "lane"),
        "--by leader",
        &before,
    );
    w.refused_with(&w.finish(&head[..12]), "40-hex", &before);
    *w.integration.borrow_mut() = "main".to_string();
    w.refused_with(&w.finish(&head), "`main`", &before);
}

#[test]
fn ac1_without_a_leader_entry_the_call_is_refused() {
    let w = World::bare();
    let (head, _main) = w.released();
    let before = w.snap();
    w.refused_with(&w.finish(&head), "leader", &before);
}

// ---- AC-2 -----------------------------------------------------------------------------------

/// AC-2: the current `main` of origin is read, not the stale tracking ref.
#[test]
fn ac2_a_stale_tracking_ref_does_not_stand_in_for_the_remote_main() {
    let w = World::new();
    let head = w.release_head();
    // The merge is made in another clone, so this repository has neither the object nor a fresh
    // tracking ref.
    git(
        &w.project,
        &["push", "-q", "origin", &format!("{head}:refs/heads/rel")],
    );
    let other = w.scripts.path().join("other");
    git(
        w.scripts.path(),
        &[
            "clone",
            "-q",
            w.origin.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    let merge = commit_tree(&other, &tree_of(&other, &head), &[&w.c0, &head]);
    git(
        &other,
        &["push", "-q", "origin", &format!("{merge}:refs/heads/main")],
    );
    assert_eq!(w.rev("refs/remotes/origin/main"), w.c0);
    let r = result(&w.finish(&head));
    assert_eq!(r["main"], json!(merge), "{r}");
    assert_eq!(w.local_main(), Some(merge));
}

#[test]
fn ac2_an_origin_that_cannot_be_read_is_refused_with_gits_answer() {
    let w = World::new();
    let (head, _main) = w.released();
    let before = w.snap();
    let gone = w.scripts.path().join("gone.git");
    git(
        &w.project,
        &["remote", "set-url", "origin", gone.to_str().unwrap()],
    );
    w.refused_with(&w.finish(&head), "cannot be read", &before);
}

// ---- AC-3 -----------------------------------------------------------------------------------

#[test]
fn ac3_a_main_that_is_not_the_release_merge_is_refused() {
    let w = World::new();
    let head = w.release_head();
    let tree = tree_of(&w.project, &head);
    // One parent.
    let plain = commit_tree(&w.project, &tree, &[&w.c0]);
    w.publish_main(&plain);
    let before = w.snap();
    let message = w.refused_with(&w.finish(&head), "not a two-parent merge", &before);
    assert!(
        message.contains(&plain) && message.contains(&head),
        "{message}"
    );
    assert!(message.contains(&w.c0), "{message}");
    // Another second parent with the same tree.
    let other = commit_tree(&w.project, &tree, &[&head]);
    w.release_merge(&w.c0, &other);
    let before = w.snap();
    w.refused_with(&w.finish(&head), "not a two-parent merge", &before);
    // Main moved after the release merge.
    let merge = w.release_merge(&w.c0, &head);
    let later = commit_files(&w.project, &[&merge], &[("notes/later.md", "l\n")]);
    w.publish_main(&later);
    let before = w.snap();
    w.refused_with(&w.finish(&head), "not a two-parent merge", &before);
}

// ---- AC-4 -----------------------------------------------------------------------------------

#[test]
fn ac4_a_tree_that_differs_names_the_count_twenty_paths_and_the_diff_command() {
    let w = World::new();
    let head = w.release_head();
    let names: Vec<String> = (0..25).map(|i| format!("extra/{i:02}.md")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "x\n")).collect();
    let fat = commit_files(&w.project, &[&head], &files);
    let merge = commit_tree(&w.project, &tree_of(&w.project, &fat), &[&w.c0, &head]);
    w.publish_main(&merge);
    let before = w.snap();
    let message = w.refused_with(&w.finish(&head), "differ in 25 paths", &before);
    assert_eq!(message.matches("extra/").count(), 20, "{message}");
    assert!(
        message.contains(&format!("git diff {head} {merge}")),
        "{message}"
    );
}

// ---- AC-5 -----------------------------------------------------------------------------------

/// AC-5: with the protection hook installed, the record moves the integration branch once,
/// changes no file, writes the two rows, and the next landing is not refused as drift.
#[test]
fn ac5_the_record_is_taken_by_the_hook_and_the_next_landing_as_the_expected_tip() {
    let w = World::new();
    w.install_hooks();
    let head = commit_files(&w.project, &[&w.integ()], &[("notes/r.md", "r\n")]);
    // The release commit lands: the hook refuses a hand move, so it goes through a landing row.
    let landed = w.land_next();
    assert_eq!(landed["moved"], json!(true), "{landed}");
    let _ = head;
    let head = w.integ();
    let main = w.release_merge(&w.c0, &head);
    let tree = tree_of(&w.project, &head);
    let r = result(&w.finish(&head));
    assert_eq!(r["moved"], json!(true), "{r}");
    let merge = r["merge"].as_str().unwrap().to_string();
    assert_eq!(w.integ(), merge);
    assert!(w.is_ancestor("origin/main", "integ"));
    assert!(w.is_ancestor(&main, &merge));
    assert_eq!(tree_of(&w.project, &merge), tree);
    let line = git(&w.project, &["rev-list", "--parents", "-n", "1", &merge]);
    let parents: Vec<&str> = line.split_whitespace().skip(1).collect();
    assert_eq!(parents, vec![head.as_str(), main.as_str()]);
    let started = w.rows("card.sync_started");
    let synced = w.rows("card.synced");
    assert_eq!((started.len(), synced.len()), (1, 1));
    assert_eq!(started[0]["from"], json!("origin/main"));
    assert_eq!(started[0]["from_tip"], json!(main));
    assert_eq!(started[0]["old_tip"], json!(head));
    assert_eq!(started[0]["merge"], json!(merge));
    assert_eq!(w.local_main(), Some(main));
    assert!(!w.intent().exists());
    // A hand move is still refused.
    let out = w.hand(&["update-ref", "refs/heads/integ", &w.c0]);
    assert!(!out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("moai ref guard"), "{}", said(&out));
    assert_eq!(w.integ(), merge);
    // The next landing takes the record merge as the expected tip.
    let next = w.land_next();
    assert_eq!(next["moved"], json!(true), "{next}");
}

// ---- AC-6 -----------------------------------------------------------------------------------

#[test]
fn ac6_a_release_head_outside_the_integration_tip_is_refused() {
    let w = World::new();
    let tip = w.release_head();
    // An empty commit the integration branch does not hold: same tree, so only the inside check
    // can refuse.
    let head = commit_tree(&w.project, &tree_of(&w.project, &tip), &[&tip]);
    w.release_merge(&w.c0, &head);
    let before = w.snap();
    w.refused_with(
        &w.finish(&head),
        "is not inside the integration tip",
        &before,
    );
}

#[test]
fn ac6_a_main_that_dropped_the_previous_mains_change_is_refused() {
    let w = World::new();
    let previous = commit_files(&w.project, &[&w.c0], &[("notes/kept.md", "k\n")]);
    let head = commit_files(&w.project, &[&w.c0], &[("notes/r.md", "r\n")]);
    // The integration tip holds both the previous main and the release head.
    let both = commit_files(&w.project, &[&head], &[("notes/kept.md", "k\n")]);
    let tip = commit_tree(&w.project, &tree_of(&w.project, &both), &[&head, &previous]);
    w.set(BRANCH, &tip);
    w.release_merge(&previous, &head);
    let before = w.snap();
    let message = w.refused_with(&w.finish(&head), "would change", &before);
    assert!(message.contains("notes/kept.md"), "{message}");
}

// ---- AC-7 -----------------------------------------------------------------------------------

#[test]
fn ac7_a_worktree_that_cannot_follow_is_refused() {
    let w = World::new();
    let (head, _main) = w.released();
    let wt = w.scripts.path().join("wt");
    git(
        &w.project,
        &["worktree", "add", "-q", wt.to_str().unwrap(), BRANCH],
    );
    let dir = git(&wt, &["rev-parse", "--absolute-git-dir"]);
    fs::write(Path::new(&dir).join("MERGE_HEAD"), format!("{}\n", w.c0)).unwrap();
    let before = w.snap();
    w.refused_with(&w.finish(&head), "operation in progress", &before);
}

#[test]
fn ac7_a_tip_that_moved_after_it_was_read_is_refused() {
    let w = World::new();
    let (head, _main) = w.released();
    let other = commit_files(&w.project, &[&head], &[("notes/x.md", "x\n")]);
    w.wrap_git(&format!(
        "case \"$*\" in *commit-tree*) \"$REAL\" -C '{}' update-ref refs/heads/integ {other};; esac",
        w.p
    ));
    let events = w.snap().events;
    let message = refusal(&w.finish(&head));
    assert!(
        message.contains("stale_base") || message.contains(&other),
        "{message}"
    );
    assert_eq!(w.integ(), other);
    assert_eq!(w.snap().events, events);
    assert_eq!(w.local_main(), Some(w.c0.clone()));
}

#[test]
fn ac7_a_drifted_integration_branch_is_refused() {
    let w = World::new();
    let (head, _main) = w.released();
    let row = json!({
        "branch": BRANCH, "merge": w.c0, "from": "hotfix", "from_tip": w.c0, "old_tip": w.c0,
        "spec": SPEC, "by": "leader",
    });
    w.insert_event(None, S_LEAD, "card.sync_started", row.clone());
    w.insert_event(None, S_LEAD, "card.synced", row);
    let before = w.snap();
    let message = refusal(&w.finish(&head));
    assert!(message.ends_with(NOTHING), "{message}");
    assert_eq!(w.snap(), before);
}

#[test]
fn ac7_a_case_variant_of_the_integration_branch_is_refused() {
    let w = World::new();
    let (head, _main) = w.released();
    git(&w.project, &["pack-refs", "--all"]);
    let packed = w.project.join(".git/packed-refs");
    let text = fs::read_to_string(&packed).unwrap();
    let text: String = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect();
    fs::write(&packed, format!("{text}{} refs/heads/INTEG\n", w.c0)).unwrap();
    let before = w.snap();
    w.refused_with(&w.finish(&head), "letter case", &before);
}

// ---- AC-8 -----------------------------------------------------------------------------------

#[test]
fn ac8_a_missing_local_main_is_created_and_a_behind_one_fast_forwarded() {
    let w = World::new();
    git(&w.project, &["update-ref", "-d", "refs/heads/main"]);
    let (head, main) = w.released();
    let r = result(&w.finish(&head));
    assert_eq!(r["local_main"], json!("created"), "{r}");
    assert_eq!(w.local_main(), Some(main));

    let w = World::new();
    let (head, main) = w.released();
    let r = result(&w.finish(&head));
    assert_eq!(r["local_main"], json!("fast_forwarded"), "{r}");
    assert_eq!(w.local_main(), Some(main));
}

#[test]
fn ac8_a_symbolic_main_is_refused() {
    let w = World::new();
    let (head, _main) = w.released();
    git(
        &w.project,
        &["symbolic-ref", "refs/heads/main", "refs/heads/integ"],
    );
    let before = w.snap();
    w.refused_with(&w.finish(&head), "symbolic ref", &before);
}

#[test]
fn ac8_a_diverged_main_is_refused() {
    let w = World::new();
    let (head, _main) = w.released();
    let mine = commit_files(&w.project, &[&w.c0], &[("notes/mine.md", "m\n")]);
    w.set("main", &mine);
    let before = w.snap();
    w.refused_with(&w.finish(&head), "holds a commit", &before);
}

#[test]
fn ac8_a_checked_out_main_is_refused() {
    let w = World::new();
    let (head, _main) = w.released();
    git(&w.project, &["checkout", "-q", "main"]);
    let before = w.snap();
    w.refused_with(&w.finish(&head), "checked out", &before);
}

#[test]
fn ac8_a_case_variant_of_main_is_refused() {
    let w = World::new();
    let (head, _main) = w.released();
    git(&w.project, &["update-ref", "-d", "refs/heads/main"]);
    git(&w.project, &["update-ref", "refs/heads/Main", &w.c0]);
    let before = w.snap();
    w.refused_with(&w.finish(&head), "letter case", &before);
}

/// AC-8: a `main` that changed after the checks is left, the record stands, and the same call
/// finishes once it is put back.
#[test]
fn ac8_a_main_that_changed_after_the_check_is_left() {
    let w = World::new();
    let (head, main) = w.released();
    let mine = commit_files(&w.project, &[&w.c0], &[("notes/mine.md", "m\n")]);
    w.wrap_git(&format!(
        "case \"$*\" in *update-ref*refs/heads/integ*) \"$REAL\" -C '{}' update-ref refs/heads/main {mine};; esac",
        w.p
    ));
    let message = refusal(&w.finish(&head));
    assert!(message.contains("run the same call again"), "{message}");
    assert!(!message.contains("nothing was changed"), "{message}");
    assert_eq!(w.local_main(), Some(mine));
    assert_ne!(w.integ(), head);
    w.unwrap_git();
    w.set("main", &w.c0);
    let r = result(&w.finish(&head));
    assert_eq!(r["moved"], json!(false), "{r}");
    assert_eq!(w.local_main(), Some(main));
}

// ---- AC-9 -----------------------------------------------------------------------------------

/// Kills `moai` at the `update-ref` of `reference`, before it runs or after.
fn kill_at(w: &World, reference: &str, after: bool) {
    let run = if after { "\"$REAL\" \"$@\"; " } else { "" };
    w.wrap_git(&format!(
        "case \"$*\" in *update-ref*refs/heads/{reference}*) {run}kill -9 $PPID; exit 137;; esac"
    ));
}

/// AC-9: a call killed after any write, run again, ends in the same state; one more call changes
/// nothing.
#[test]
fn ac9_an_interrupted_call_run_again_ends_in_the_same_state() {
    for (reference, after) in [
        (BRANCH, false),
        (BRANCH, true),
        ("main", false),
        ("main", true),
    ] {
        let at = format!("{reference} after={after}");
        let w = World::new();
        let (head, main) = w.released();
        kill_at(&w, reference, after);
        let out = w.finish(&head);
        assert_eq!(out.status.signal(), Some(9), "{at}: {}", said(&out));
        w.unwrap_git();
        let r = result(&w.finish(&head));
        let tip = w.integ();
        let line = git(&w.project, &["rev-list", "--parents", "-n", "1", &tip]);
        let parents: Vec<&str> = line.split_whitespace().skip(1).collect();
        assert_eq!(parents, vec![head.as_str(), main.as_str()], "{at}: {r}");
        assert_eq!(w.local_main(), Some(main), "{at}");
        let started = w.rows("card.sync_started");
        let synced = w.rows("card.synced");
        assert_eq!((started.len(), synced.len()), (1, 1), "{at}: {started:?}");
        let before = w.snap();
        let again = result(&w.finish(&head));
        assert_eq!(again["moved"], json!(false), "{at}: {again}");
        assert_eq!(w.snap(), before, "{at}");
    }
}

// ---- AC-10 ----------------------------------------------------------------------------------

#[test]
fn ac10_only_the_integration_branch_is_copied_to_the_remote() {
    let w = World::new();
    w.remote_copy.set(true);
    let (head, main) = w.released();
    let log = w.scripts.path().join("git-calls.log");
    w.wrap_git(&format!("echo \"$*\" >> '{}'", log.display()));
    let r = result(&w.finish(&head));
    assert_eq!(r["remote_copy"]["state"], json!("done"), "{r}");
    assert_eq!(w.remote_ref("refs/heads/integ"), w.integ());
    assert_eq!(w.remote_ref("refs/heads/main"), main);

    // Nothing moves on the second call, and a remote left behind is copied anyway.
    git(&w.origin, &["update-ref", "refs/heads/integ", &head]);
    let again = result(&w.finish(&head));
    assert_eq!(again["moved"], json!(false), "{again}");
    assert_eq!(again["remote_copy"]["pushed"], json!(true), "{again}");
    assert_eq!(w.remote_ref("refs/heads/integ"), w.integ());

    let calls = fs::read_to_string(&log).unwrap();
    let pushes: Vec<&str> = calls.lines().filter(|l| l.contains(" push ")).collect();
    assert!(!pushes.is_empty(), "{calls}");
    for push in pushes {
        assert!(!push.contains("refs/heads/main"), "{push}");
        assert!(
            !push.contains("--force") && !push.contains(" -f "),
            "{push}"
        );
        assert!(!push.contains(" :") && !push.contains("--delete"), "{push}");
    }
}

// ---- AC-11 ----------------------------------------------------------------------------------

#[test]
fn ac11_no_check_program_runs() {
    let w = World::new();
    let ran = w.scripts.path().join("check-ran");
    w.script(
        "red-check",
        &format!("#!/bin/sh\ntouch '{}'\nexit 3\n", ran.display()),
    );
    let (head, _main) = w.released();
    let r = result(&w.finish(&head));
    assert_eq!(r["moved"], json!(true), "{r}");
    assert!(!ran.exists(), "a check program ran");
    assert!(!w.cargo_log().exists(), "cargo ran");
}
