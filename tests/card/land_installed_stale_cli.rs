//! SPEC-20261203-land-installed-stale: `card land` answers `installed_stale` when the head it
//! lands changes a hook or guard file and the execution link under HOME names an older build;
//! a landing without those paths, or with an install as fresh as the running build, carries no
//! field. A throwaway repository and a throwaway HOME with a hand-made execution link: the real
//! installation is never read or written.
#![cfg(unix)]

use crate::common;
use common::home::TempHome;
use moai_cli::ledger;
use moai_cli::BUILD_VERSION;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const WORKTREE_KEY: &str = "0123456789ab";
/// The SPEC every fixture card names; `spec new --minimal` makes it.
const SPEC: &str = "SPEC-20261124-fixture";
const PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}";
/// A HeadVer version older than any real build (`0` head, week `01`): the stale install points here.
const STALE: &str = "0.2601.1";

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

fn signed(subject: &str, session: &str) -> String {
    format!(
        "{subject}\n\nMoai-Spec: {SPEC}\nMoai-Session: {session}:{WORKTREE_KEY}\nMoai-Verified: none"
    )
}

/// A commit on `parent` that adds or changes `path`; no ref moves.
fn put_on(project: &Path, parent: &str, path: &str, content: &str, message: &str) -> String {
    let blob_file = project.join("put-on-blob.tmp");
    fs::write(&blob_file, content).unwrap();
    let blob = git(project, &["hash-object", "-w", "put-on-blob.tmp"]);
    fs::remove_file(&blob_file).unwrap();
    let index = project.join(".git/put-on-index");
    let with_index = |args: &[&str]| -> String {
        let out = common::git::command()
            .arg("-C")
            .arg(project)
            .args(args)
            .env("GIT_INDEX_FILE", &index)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    with_index(&["read-tree", parent]);
    with_index(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("100644,{blob},{path}"),
    ]);
    let tree = with_index(&["write-tree"]);
    fs::remove_file(&index).unwrap();
    git(
        project,
        &["commit-tree", &tree, "-p", parent, "-m", message],
    )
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

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// The `result` of a successful command.
fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", said(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    git_bin: PathBuf,
    c0: String,
}

impl World {
    /// A world whose leader session `S_LEAD` is registered, as `/moai leader` registers it.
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
        let made = home
            .command(&[
                "spec",
                "new",
                "fixture",
                "--title",
                "t",
                "--minimal",
                "--date",
                "2026-11-24",
                "--project",
                project.to_str().unwrap(),
            ])
            .stdin(Stdio::null())
            .output()
            .expect("run moai spec new");
        let spec_file = project.join(".moai/specs").join(SPEC).join("spec.md");
        assert!(
            spec_file.is_file(),
            "{}",
            String::from_utf8_lossy(&made.stdout)
        );
        // The landing reads the linked SPEC's `## Result` lines too (SPEC-20261216-landing-
        // ledger-rules REQ-6): the fixture carries the one line its criterion needs.
        let spec_text = fs::read_to_string(&spec_file).unwrap().replace(
            "## Scope",
            "## Result\n\n- AC-1 (REQ-1, REQ-2): met · evidence: the fixture test\n\n## Scope",
        );
        fs::write(&spec_file, spec_text).unwrap();
        git(&project, &["add", "a.txt", ".moai/specs"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            git_bin: git_executable(),
            c0,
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
        );
        assert_eq!(out.status.code(), Some(0), "{}", said(&out));
        w
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env("MOAI_GIT_BIN", &self.git_bin);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        // The state folder is the new folder now (SPEC-20261205-plain-state-dir); the scene's live
        // profile sits under the new name and the helper seed under it is overwritten.
        let cfg = self.project.join(moai_cli::project_state!("project.yaml"));
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, PROFILE).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all)
    }

    /// A card with its own scope, taken by the lane and sent to review; returns its name.
    fn review_card(&self, scope: &str) -> String {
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
        self.link_spec(&name, SPEC);
        result(&self.card(None, &["ready", &name]));
        result(&self.card(Some(S_A), &["take", &name]));
        // The lane records its criterion as met before the review: a landing never does it
        // (C-833).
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
                "the lane's receipt",
            ],
        ));
        result(&self.card(Some(S_A), &["review", &name, "--generation", "1"]));
        name
    }

    /// The SPEC link of `card`, written as `card spec` writes it (the event, without the SPEC
    /// file the command wants on disk).
    fn link_spec(&self, card: &str, spec: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.spec', ?4)",
            rusqlite::params![
                format!("test-spec-{rows}"),
                S_LEAD,
                card.trim_start_matches("C-").parse::<i64>().unwrap(),
                json!({"from": null, "to": spec}).to_string()
            ],
        )
        .unwrap();
    }

    /// A lane head on the base commit that adds `path`.
    fn lane(&self, path: &str, content: &str) -> String {
        put_on(
            &self.project,
            &self.c0,
            path,
            content,
            &signed("the lane change", S_A),
        )
    }

    /// The independent reviewer's PASS of `head` at `tier`, with the receipt a tier of 1 or more
    /// needs: the landing reads it from the verdict record.
    fn pass(&self, card: &str, head: &str, tier: u8) {
        let payload = json!({
            "head": head, "base": self.c0, "verdict": "pass", "tier": tier,
            "evidence": "the fixture's evidence",
            "receipt": {"head": head, "steps": [{"name": "fixture", "exit": 0}]},
            "reviewer": S_AUD,
        });
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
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

    /// The join of `head` onto `tip`, tip first, as `card land` wants its candidate.
    fn join(&self, tip: &str, head: &str) -> String {
        let tree = git(&self.project, &["merge-tree", "--write-tree", tip, head]);
        let message = signed("join the head", S_LEAD);
        git(
            &self.project,
            &[
                "commit-tree",
                tree.lines().next().unwrap(),
                "-p",
                tip,
                "-p",
                head,
                "-m",
                &message,
            ],
        )
    }

    /// `card land` of the join of `head` onto `tip` by the leader: the exit code, the answer,
    /// the output and the candidate the call was given.
    fn land(&self, card: &str, tip: &str, head: &str) -> (Option<i32>, Value, Output, String) {
        let candidate = self.join(tip, head);
        let out = self.card(
            Some(S_LEAD),
            &["land", card, "--head", &candidate, "--by", "leader"],
        );
        let parsed = if out.stdout.is_empty() {
            Value::Null
        } else {
            envelope(&out)
        };
        (out.status.code(), parsed, out, candidate)
    }

    /// The execution link under this world's HOME pointing at `version`: a regular file in
    /// `<state>/versions/<version>/bin/moai` and a symlink at `<state>/path/moai`, the layout
    /// `execution_link_version` reads. Returns nothing; every candidate after the first is
    /// absent, so this one counts.
    fn install_link(&self, version: &str) {
        let state = self.home.state_dir();
        let bin = state.join("versions").join(version).join("bin");
        fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("moai");
        fs::write(&exe, b"#!/bin/sh\nexit 0\n").unwrap();
        let path_dir = state.join("path");
        fs::create_dir_all(&path_dir).unwrap();
        let target = fs::canonicalize(&exe).unwrap();
        symlink(target, path_dir.join("moai")).unwrap();
    }

    fn integ(&self) -> String {
        git(&self.project, &["rev-parse", "refs/heads/integ"])
    }
}

/// AC-1 (REQ-1, REQ-2): a landing whose head changes a hook file answers `installed_stale` with
/// the installed version and the running build when the execution link names an older build.
#[test]
fn a_hook_or_guard_landing_names_the_stale_install() {
    let w = World::new();
    w.install_link(STALE);
    let card = w.review_card("apps/hook/");
    let head = w.lane("src/hooks.rs", "pub fn guard() {}\n");
    w.pass(&card, &head, 2);
    let (code, v, out, candidate) = w.land(&card, &w.c0, &head);
    assert_eq!(code, Some(0), "{}", said(&out));
    assert_eq!(v["ok"], json!(true), "{v}");
    let stale = &v["result"]["installed_stale"];
    assert!(stale.is_object(), "no installed_stale field: {v}");
    assert_eq!(stale["installed"], json!(STALE), "{v}");
    assert_eq!(stale["running"], json!(BUILD_VERSION), "{v}");
    assert_eq!(v["result"]["closed"], json!(true), "{v}");
    assert_eq!(
        v.to_string().matches("\"installed_stale\"").count(),
        1,
        "the field appears once in the whole answer: {v}"
    );
    assert_eq!(w.integ(), candidate, "the branch moved to the candidate");
}

/// AC-2 (REQ-3, REQ-4): a landing without a hook or guard path carries no field whatever the
/// versions are, and a landing with one carries none when the install is as fresh as the
/// running build. Both pass before the change too.
#[test]
fn a_landing_without_the_hook_paths_or_a_fresh_install_carries_no_field() {
    for (label, version, path) in [
        ("no hook path, stale install", STALE, "notes/plain.md"),
        ("hook path, fresh install", BUILD_VERSION, "src/hooks.rs"),
    ] {
        let w = World::new();
        w.install_link(version);
        let card = w.review_card("apps/two/");
        let head = w.lane(path, "ok\n");
        let tier = if path.starts_with("src/") { 2 } else { 0 };
        w.pass(&card, &head, tier);
        let (code, v, out, _candidate) = w.land(&card, &w.c0, &head);
        assert_eq!(code, Some(0), "{label}: {}", said(&out));
        assert!(
            v["result"].get("installed_stale").is_none(),
            "{label}: the answer carries the field: {v}"
        );
        assert_eq!(v["result"]["closed"], json!(true), "{label}: {v}");
    }
}
