//! SPEC-20261209-land-join-shared-files: the internal join of a single `card land`. When the
//! integration tip is not on the first-parent line of a submitted head and `git merge-tree
//! --write-tree` judges their join clean, the command builds the join commit itself, runs the
//! wide check of the join in a private worktree and lands it in the same call, covered by the
//! original head's PASS. A conflicting or unjudgeable head keeps today's `stale_base` refusal, a
//! tip that moves under the join refuses without a second join, only the registered leader
//! session joins, and `card land --preflight` answers `would_land` naming the join.
//!
//! Every test runs on a temporary HOME and a throwaway repository whose integration branch is
//! `integ`; the seam check program (`MOAI_TEST_LAND_CHECK`, the shape the batch and the sync
//! tests already use) stands in for the wide check, so no test runs cargo.
#![cfg(unix)]

use crate::common;
use common::home::TempHome;
use moai_cli::card::land::{self, LandRequest};
use moai_cli::contract::{classify, Kind};
use moai_cli::ledger;
use moai_cli::spec_doc;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
pub(crate) const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
pub(crate) const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
/// The worktree key the fixture commits are signed with.
const WORKTREE_KEY: &str = "0123456789ab";
/// A draft SPEC a card names: the join commit is named for it.
const PLAIN_SPEC: &str = "SPEC-20261209-join-plain";
/// The one scan of the fixture table: its scope covers the `notes/` prefix of every fixture head.
const SCAN: &str = "{\"id\": \"notes-rule\", \"always\": true, \"tests\": [\"tests/notes.rs::notes_rule\"], \"checks\": [\"cargo test --offline --locked --test notes notes_rule\"], \"rules\": [\"tests/notes.rs\"], \"scope\": [{\"prefix\": \"notes/\", \"suffixes\": [\".md\"]}], \"rejects\": \"a note the rule refuses\"}";

pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
    common::git::git(dir, args)
}

pub(crate) fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
}

pub(crate) fn said(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {}", said(out)))
}

pub(crate) fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", said(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// The kind and the whole message of a refusal.
pub(crate) fn refusal(out: &Output) -> (String, String) {
    assert_eq!(out.status.code(), Some(1), "{}", said(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    (
        v["error"]["kind"].as_str().unwrap().to_string(),
        v["error"]["message"].as_str().unwrap().to_string(),
    )
}

/// The 40-hex commit an in-process refusal names right after `needle`.
fn named_commit(message: &str, needle: &str) -> String {
    let at = message
        .find(needle)
        .unwrap_or_else(|| panic!("the refusal names {needle:?}: {message}"))
        + needle.len();
    message[at..at + 40].to_string()
}

fn spec_text(id: &str) -> String {
    format!(
        "---\nid: {id}\ntitle: \"Join fixture\"\nstatus: draft\nrevision: 1\ncreated: 2026-12-09\n\
         ---\n\n# Join fixture\n\n## Intent\n\nLogins fail.\n\n## Requirements\n\n- REQ-1: When a \
         user sends a valid password, the server shall accept the login. · failure: none\n\n## \
         Acceptance\n\n- AC-1 (REQ-1): it logs in · verify: `cargo test --test login`\n\n## \
         Result\n\n- AC-1 (REQ-1): met · evidence: the fixture test\n\n## \
         Scope\n\n- write: `src/login.rs`\n\n## Plan\n\n1. Fix it.\n"
    )
}

pub(crate) struct World {
    pub(crate) home: TempHome,
    pub(crate) project: PathBuf,
    pub(crate) p: String,
    pub(crate) scripts: tempfile::TempDir,
    /// The first commit; `integ` starts on it.
    pub(crate) c0: String,
}

impl World {
    /// A repository with the draft SPEC and a scan table, and a registered leader session.
    pub(crate) fn new() -> Self {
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
        fs::write(
            project.join("tools/repo_scans.json"),
            format!("{{\"scans\": [{SCAN}]}}"),
        )
        .unwrap();
        let dir = project.join(spec_doc::SPECS_DIR).join(PLAIN_SPEC);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("spec.md"), spec_text(PLAIN_SPEC)).unwrap();
        git(
            &project,
            &["add", "a.txt", "Cargo.toml", "tools", spec_doc::SPECS_DIR],
        );
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        let scripts = tempfile::Builder::new()
            .prefix("moai-test-land-join-")
            .tempdir()
            .unwrap();
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            scripts,
            c0,
        };
        let out = w.run(
            &real_git(),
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

    // ---- the moai child ----------------------------------------------------------------------

    /// One `moai` child in the project folder; `git_bin` is the git program of the whole child.
    pub(crate) fn run(
        &self,
        git_bin: &Path,
        session: Option<&str>,
        args: &[&str],
        extra: &[(&str, OsString)],
    ) -> Output {
        let path = std::env::join_paths([
            real_git().parent().unwrap().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ])
        .unwrap();
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project)
            .env("MOAI_GIT_BIN", git_bin)
            .env("PATH", path);
        for (key, value) in extra {
            cmd.env(key, value);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(std::process::Stdio::null());
        cmd.output().expect("run moai")
    }

    /// `moai card <args> --project <project>` with the profile written last.
    pub(crate) fn card_by(
        &self,
        git_bin: &Path,
        session: Option<&str>,
        args: &[&str],
        extra: &[(&str, OsString)],
    ) -> Output {
        let profile = json!({
            "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
            "development_methods": ["sdd"], "hosts": ["claude"],
            "work_flow": {"flow": "m-flow", "integration_branch": "integ"}
        });
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, profile.to_string()).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(git_bin, session, &all, extra)
    }

    pub(crate) fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_by(&real_git(), session, args, &[])
    }

    /// `card land` with extra variables (the seam check program).
    pub(crate) fn land(
        &self,
        session: Option<&str>,
        card: &str,
        head: &str,
        extra: &[(&str, OsString)],
    ) -> Output {
        self.card_by(
            &real_git(),
            session,
            &["land", card, "--head", head, "--by", "leader"],
            extra,
        )
    }

    /// `card land --preflight` with extra variables.
    pub(crate) fn preview(
        &self,
        session: Option<&str>,
        card: &str,
        head: &str,
        extra: &[(&str, OsString)],
    ) -> Output {
        self.card_by(
            &real_git(),
            session,
            &[
                "land",
                card,
                "--head",
                head,
                "--by",
                "leader",
                "--preflight",
            ],
            extra,
        )
    }

    // ---- the scripts -------------------------------------------------------------------------

    pub(crate) fn script(&self, name: &str, text: &str) -> PathBuf {
        let path = self.scripts.path().join(name);
        common::write_executable(&path, text);
        path
    }

    /// The seam check program that passes, as a path for the in-process calls.
    pub(crate) fn ok_script(&self) -> PathBuf {
        self.script("ok-check.sh", "#!/bin/sh\nexit 0\n")
    }

    /// The seam check program that passes, as the variable the landing reads.
    pub(crate) fn ok_check_env(&self) -> Vec<(&'static str, OsString)> {
        vec![("MOAI_TEST_LAND_CHECK", self.ok_script().into_os_string())]
    }

    /// The seam check program that exits 3, as a path.
    pub(crate) fn red_script(&self) -> PathBuf {
        self.script("red-check.sh", "#!/bin/sh\nexit 3\n")
    }

    /// The seam check program that exits 3.
    pub(crate) fn red_check_env(&self) -> Vec<(&'static str, OsString)> {
        vec![("MOAI_TEST_LAND_CHECK", self.red_script().into_os_string())]
    }

    /// The seam check program that records each run's range in `log` and passes: how many wide
    /// checks a call ran, so a second join in the same call shows itself.
    pub(crate) fn counting_script(&self, log: &Path) -> PathBuf {
        self.script(
            "counting-check.sh",
            &format!("#!/bin/sh\necho \"$1\" >> '{}'\nexit 0\n", log.display()),
        )
    }

    /// [`Self::counting_script`] as the variable the landing reads.
    pub(crate) fn counting_check(&self, log: &Path) -> Vec<(&'static str, OsString)> {
        vec![(
            "MOAI_TEST_LAND_CHECK",
            self.counting_script(log).into_os_string(),
        )]
    }

    /// A git that moves `integ` to `commit` before every real `update-ref`, then runs the real
    /// command: the branch moves under the landing's compare-and-swap, the way `card_land_cli`
    /// ac50 wraps it.
    pub(crate) fn branch_mover(&self, commit: &str) -> PathBuf {
        self.script(
            "branch-mover-git.sh",
            &format!(
                "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = update-ref ]; then\n    '{git}' \
                 -C '{project}' update-ref refs/heads/integ {commit}\n  fi\ndone\nexec '{git}' \
                 \"$@\"\n",
                git = real_git().display(),
                project = self.project.display(),
            ),
        )
    }

    // ---- git and ledger fixtures -------------------------------------------------------------

    /// A commit on `parent` that writes `files`, signed by the lane session; no ref moves.
    pub(crate) fn lane(&self, parent: &str, files: &[(&str, &str)]) -> String {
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
        let message = format!("a change\n\nMoai-Session: {S_A}:{WORKTREE_KEY}");
        git(
            &self.project,
            &["commit-tree", &tree, "-p", parent, "-m", &message],
        )
    }

    pub(crate) fn point(&self, branch: &str, commit: &str) {
        let reference = format!("refs/heads/{branch}");
        git(&self.project, &["update-ref", &reference, commit]);
    }

    /// The commit `integ` points at now.
    pub(crate) fn integ(&self) -> String {
        git(&self.project, &["rev-parse", "refs/heads/integ"])
    }

    pub(crate) fn insert_event(&self, card: &str, actor: &str, kind: &str, payload: Value) {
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
                card.trim_start_matches("C-").parse::<i64>().unwrap(),
                kind,
                payload.to_string()
            ],
        )
        .unwrap();
    }

    pub(crate) fn last_event(&self) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row("SELECT COALESCE(max(event_id), 0) FROM event", [], |r| {
                r.get(0)
            })
            .unwrap()
    }

    /// The state row of the card.
    pub(crate) fn card_state(&self, card: &str) -> String {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT state FROM card WHERE card_id = ?1",
                [card.trim_start_matches("C-").parse::<i64>().unwrap()],
                |r| r.get(0),
            )
            .unwrap()
    }

    pub(crate) fn events(&self, card: &str, kind: &str) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                &format!(
                    "SELECT count(*) FROM event WHERE card_id = {} AND kind = '{kind}'",
                    card.trim_start_matches("C-").parse::<i64>().unwrap()
                ),
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// The payload of the newest event of `kind` of `card`.
    pub(crate) fn payload(&self, card: &str, kind: &str) -> Value {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let text: String = l
            .conn()
            .query_row(
                &format!(
                    "SELECT payload FROM event WHERE card_id = {} AND kind = '{kind}' \
                     ORDER BY event_id DESC LIMIT 1",
                    card.trim_start_matches("C-").parse::<i64>().unwrap()
                ),
                [],
                |r| r.get(0),
            )
            .unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// A ready card with one criterion the lane recorded met, linked to `spec`, sent to review;
    /// its reservation stays held with a live lease.
    pub(crate) fn review_card(&self, scope: &str, spec: Option<&str>) -> String {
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
        if let Some(spec) = spec {
            self.insert_event(
                &name,
                S_LEAD,
                "card.spec",
                json!({"from": null, "to": spec}),
            );
        }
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
                "the lane's receipt",
            ],
        ));
        result(&self.card(Some(S_A), &["review", &name, "--generation", "1"]));
        name
    }

    /// An independent tier 0 PASS of `head`, recorded the way `card verdict` writes one.
    pub(crate) fn pass(&self, card: &str, head: &str) {
        let verdict = json!({
            "head": head, "base": self.c0, "verdict": "pass", "tier": 0,
            "evidence": "the fixture's evidence", "receipt": Value::Null, "reviewer": S_AUD,
        });
        self.insert_event(card, S_AUD, "card.verdict", verdict);
    }

    // ---- the resolution fixtures (SPEC-20261210-land-join-shared-lander) ----------------------

    /// A conflicting stale pair: `integ` and a submitted head that both rewrite
    /// `notes/shared.md` differently from the first commit. Returns `(tip, head)`.
    pub(crate) fn conflict_pair(&self) -> (String, String) {
        let tip = self.lane(&self.c0, &[("notes/shared.md", "the tip's line\n")]);
        self.point("integ", &tip);
        let head = self.lane(&self.c0, &[("notes/shared.md", "the head's line\n")]);
        (tip, head)
    }

    /// One index-scoped git call in the project folder: the plumbing the fixtures build trees
    /// with, without touching the checkout.
    pub(crate) fn index_git(&self, index: &Path, args: &[&str]) -> String {
        let out = common::git::command()
            .current_dir(&self.project)
            .args(args)
            .env("GIT_INDEX_FILE", index)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// The unmerged tree `git merge-tree --write-tree` prints for a conflicting pair (exit 1,
    /// the tree on its first line): what the flag must not be (REQ-8).
    pub(crate) fn unmerged_tree(&self, tip: &str, head: &str) -> String {
        let out = common::git::command()
            .current_dir(&self.project)
            .args(["merge-tree", "--write-tree", "--no-messages", tip, head])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "the fixture pair conflicts");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap()
            .trim()
            .to_string()
    }

    /// A resolved tree for a conflicting pair, by the SPEC's recipe: the unmerged tree read into
    /// a temporary index, the conflicted `path` replaced by a blob of `content`, `write-tree`.
    pub(crate) fn resolved_tree(&self, tip: &str, head: &str, path: &str, content: &str) -> String {
        let unmerged = self.unmerged_tree(tip, head);
        let index = self.scripts.path().join("resolved-index");
        let blob_file = self.scripts.path().join("resolved-blob");
        self.index_git(&index, &["read-tree", &unmerged]);
        fs::write(&blob_file, content).unwrap();
        let blob = git(
            &self.project,
            &["hash-object", "-w", blob_file.to_str().unwrap()],
        );
        let entry = format!("100644,{blob},{path}");
        self.index_git(&index, &["update-index", "--add", "--cacheinfo", &entry]);
        let tree = self.index_git(&index, &["write-tree"]);
        fs::remove_file(&index).unwrap();
        tree
    }

    /// The clean merge tree of a pair that does not conflict: what the flag names for nothing
    /// (REQ-8, the join is clean).
    pub(crate) fn clean_tree(&self, tip: &str, head: &str) -> String {
        let merged = git(&self.project, &["merge-tree", "--write-tree", tip, head]);
        merged.lines().next().unwrap().trim().to_string()
    }

    /// `card land --resolve-tree <tree>` in this process: the CLI flag is wired in a later
    /// step, so the tests carry the same `LandRequest` the command builds plus the flag's value.
    pub(crate) fn resolve(
        &self,
        session: Option<&str>,
        card: &str,
        head: &str,
        tree: Option<&str>,
        check: Option<&Path>,
    ) -> std::result::Result<Value, String> {
        let req = LandRequest {
            session,
            head,
            met: &[],
            generation: None,
            by: "leader",
            keep_open: false,
            audited: None,
            check_cmd: check,
            internal_join: true,
            p0_rehearsal: false,
        };
        land::land_with_resolve_tree(&self.project, self.home.path(), card, &req, tree)
    }

    /// [`Self::resolve`] as `--preflight`: judged only, nothing written.
    pub(crate) fn resolve_preview(
        &self,
        session: Option<&str>,
        card: &str,
        head: &str,
        tree: Option<&str>,
        check: Option<&Path>,
    ) -> std::result::Result<Value, String> {
        let req = LandRequest {
            session,
            head,
            met: &[],
            generation: None,
            by: "leader",
            keep_open: false,
            audited: None,
            check_cmd: check,
            internal_join: true,
            p0_rehearsal: false,
        };
        land::land_preview_with_resolve_tree(&self.project, self.home.path(), card, &req, tree)
    }
}

// ---- AC-1, AC-8: one call lands the clean join -------------------------------------------------

/// SPEC-20261209-land-join-shared-files AC-1 (REQ-1, REQ-10): a submitted head goes stale after
/// the tip moves, and one `card land` call lands its clean join: the branch moves to the join
/// commit (first parent the tip, second parent the head, the tree of the merge), the card closes
/// at the join head, the original head's PASS covers the join, and the answer names `join`,
/// `join_of` and `runs`.
#[test]
fn a_stale_head_lands_its_clean_join_in_one_call() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);

    let r = result(&w.land(Some(S_LEAD), &card, &head, &w.ok_check_env()));
    assert_eq!(&r["moved"], &json!(true), "{r}");
    assert_eq!(&r["closed"], &json!(true), "{r}");
    assert_eq!(
        r["audited_head"],
        json!(head),
        "the original head's PASS covers the join: {r}"
    );
    assert_eq!(r["join_of"], json!(head), "{r}");
    let join = r["join"]
        .as_str()
        .expect("the answer names the join commit")
        .to_string();
    assert_ne!(join, tip);
    assert_ne!(join, head);
    assert_eq!(w.integ(), join, "the branch moved to the join commit");
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^1")]),
        tip,
        "the join's first parent is the tip"
    );
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^2")]),
        head,
        "the join's second parent is the head"
    );
    let tree = git(&w.project, &["rev-parse", &format!("{join}^{{tree}}")]);
    let merged = git(&w.project, &["merge-tree", "--write-tree", &tip, &head]);
    assert_eq!(
        tree,
        merged.lines().next().unwrap().trim(),
        "the join's tree is the merge-tree result"
    );
    // The run record of the join's wide check.
    let runs = r["runs"].as_array().expect("the answer names the runs");
    assert_eq!(runs.len(), 1, "{r}");
    assert_eq!(runs[0]["exit"], json!(0), "{r}");
    assert_eq!(runs[0]["range"], json!(format!("{tip}..{join}")), "{r}");
    assert!(runs[0]["log"].as_str().is_some(), "{r}");
    // The card closed at the join head.
    assert_eq!(w.card_state(&card), "done");
    assert_eq!(w.payload(&card, "card.landed")["head"], json!(join), "{r}");
    assert_eq!(w.payload(&card, "card.finish")["head"], json!(join));
}

/// SPEC-20261209-land-join-shared-files AC-8 (REQ-1, REQ-11): the join commit message names the
/// SPEC of the card in the batch join form, carries the Moai-Spec / Moai-Session trailers and no
/// card number; a card that names no SPEC is named by its head alone.
#[test]
fn the_join_commit_message_names_the_spec() {
    let w = World::new();
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    // A card that names a SPEC.
    let card = w.review_card("apps/a/", Some(PLAIN_SPEC));
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);
    let r = result(&w.land(Some(S_LEAD), &card, &head, &w.ok_check_env()));
    let join = r["join"].as_str().unwrap().to_string();
    let message = git(&w.project, &["log", "-1", "--format=%B", &join]);
    assert_eq!(
        message.lines().next().unwrap(),
        format!(
            "merge(next-flow): {PLAIN_SPEC} into integ, head {}",
            &head[..12]
        ),
        "{message}"
    );
    assert!(
        message.contains(&format!("Moai-Spec: {PLAIN_SPEC}")),
        "{message}"
    );
    assert!(
        message.contains(&format!("Moai-Session: {S_LEAD}:")),
        "{message}"
    );
    assert!(message.contains("Moai-Verified: none"), "{message}");
    // The SPEC id holds "C-" inside "SPEC-…", so look for a card number outside it, the way
    // the batch's join message test does.
    let without_spec = message.replace(PLAIN_SPEC, "");
    assert!(
        !without_spec.contains("C-1") && !without_spec.contains("C-2"),
        "a card number in the join message: {message}"
    );
    // A card that names no SPEC is named by its head alone.
    let card2 = w.review_card("apps/b/", None);
    let head2 = w.lane(&w.c0, &[("notes/h2.md", "h2\n")]);
    w.pass(&card2, &head2);
    let r2 = result(&w.land(Some(S_LEAD), &card2, &head2, &w.ok_check_env()));
    let join2 = r2["join"].as_str().unwrap().to_string();
    let message2 = git(&w.project, &["log", "-1", "--format=%B", &join2]);
    assert_eq!(
        message2.lines().next().unwrap(),
        format!("merge(next-flow): head {} into integ", &head2[..12]),
        "{message2}"
    );
    assert!(!message2.contains("Moai-Spec:"), "{message2}");
    assert!(
        message2.contains(&format!("Moai-Session: {S_LEAD}:")),
        "{message2}"
    );
    assert!(
        !message2.contains("C-1") && !message2.contains("C-2"),
        "a card number in the join message: {message2}"
    );
}

// ---- AC-2: the wide check refuses before any write ----------------------------------------------

/// SPEC-20261209-land-join-shared-files AC-2 (REQ-2): a seam check program that exits non-zero
/// makes the landing refuse with the check result named, and the branch and the ledger are
/// untouched.
#[test]
fn a_failed_wide_check_refuses_the_join_before_any_write() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);
    let state = w.card_state(&card);
    let since = w.last_event();

    let (_, message) = refusal(&w.land(Some(S_LEAD), &card, &head, &w.red_check_env()));
    assert!(
        message.contains("check_failed"),
        "the check result is named: {message}"
    );
    assert!(
        message.contains("exited 3"),
        "the exit code is named: {message}"
    );
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(
        w.card_state(&card),
        state,
        "the refused call moved the card"
    );
    assert_eq!(w.last_event(), since, "the refused call wrote a ledger row");
}

// ---- AC-4: the tip moved during the wide check --------------------------------------------------

/// SPEC-20261209-land-join-shared-files AC-4 (REQ-4, D-6): the seam check moves the
/// integration branch while the wide check runs, so the final re-entry finds the stale branch
/// stale again; the joined-once guard refuses the second join in the same call, nothing is
/// written, and the rerun the refusal names joins on the new tip.
#[test]
fn a_tip_move_during_the_wide_check_refuses_without_a_second_join() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    // A stale head: only a head the tip does not hold on its first-parent line is joined
    // internally, and only its join runs the wide check the seam program stands in for.
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);
    let new_tip = w.lane(&tip, &[("notes/other.md", "o\n")]);
    let state = w.card_state(&card);
    let since = w.last_event();

    // The seam check records its range, moves `integ` to `new_tip`, and exits 0: the wide
    // check succeeds, but the tip it judged is gone by the time the final re-entry runs.
    let log = w.scripts.path().join("move-check.log");
    let check = w.script(
        "move-check.sh",
        &format!(
            "#!/bin/sh\necho \"$1\" >> '{log}'\n'{git}' -C '{project}' update-ref \
             refs/heads/integ '{new_tip}'\nexit 0\n",
            log = log.display(),
            git = real_git().display(),
            project = w.project.display(),
            new_tip = new_tip,
        ),
    );
    let env = vec![("MOAI_TEST_LAND_CHECK", check.into_os_string())];

    let (_, message) = refusal(&w.land(Some(S_LEAD), &card, &head, &env));
    assert!(
        message.contains("builds no second join"),
        "the joined-once guard is named: {message}"
    );
    assert!(
        message.contains("run the same call again"),
        "the rerun is named: {message}"
    );
    assert_eq!(w.integ(), new_tip, "the seam's move stands");
    assert_eq!(
        w.card_state(&card),
        state,
        "the refused call moved the card"
    );
    assert_eq!(w.last_event(), since, "the refused call wrote a ledger row");

    // The rerun the refusal names joins on the new tip: the seam's move is idempotent.
    let r = result(&w.land(Some(S_LEAD), &card, &head, &env));
    assert_eq!(&r["moved"], &json!(true), "{r}");
    assert_eq!(&r["closed"], &json!(true), "{r}");
    assert_eq!(r["join_of"], json!(head), "{r}");
    assert_eq!(w.integ(), r["join"], "the branch moved to the join commit");
}

// ---- AC-4: the tip moved under the join ---------------------------------------------------------

/// SPEC-20261209-land-join-shared-files AC-4 (REQ-4): a git wrapper that moves the branch at
/// update-ref time makes the landing refuse with `tip_moved` after exactly one wide check — no
/// second join in the same call — the card stays open, and a run of the same call again builds
/// the join on the new tip and lands it.
#[test]
fn a_tip_that_moved_under_the_join_refuses_without_a_second_join() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);
    let other = w.lane(&tip, &[("notes/other.md", "o\n")]);
    let state = w.card_state(&card);
    let checklog = w.scripts.path().join("check.log");
    let env = w.counting_check(&checklog);
    let mover = w.branch_mover(&other);

    let out = w.card_by(
        &mover,
        Some(S_LEAD),
        &["land", &card, "--head", &head, "--by", "leader"],
        &env,
    );
    let (kind, message) = refusal(&out);
    assert_eq!(kind, "conflict", "{message}");
    assert!(message.contains("tip_moved"), "{message}");
    assert_eq!(w.integ(), other, "the wrapper's move stands");
    // Exactly one wide check ran: the refusal built no second join.
    let log = fs::read_to_string(&checklog).unwrap();
    assert_eq!(
        log.lines().count(),
        1,
        "one wide check, no second join: {log}"
    );
    // The card is still open.
    assert_eq!(w.card_state(&card), state);
    assert_eq!(w.events(&card, "card.landed"), 0);
    assert_eq!(w.events(&card, "card.finish"), 0);

    // The moved branch becomes the one the ledger expects, the way the winner of the
    // compare-and-swap leaves it: the fixture lands `other` for a second card (an on-tip
    // landing, no check of its own), so the drift gate accepts the branch there and the rerun
    // below is not refused as drift.
    w.point("integ", &tip);
    let card2 = w.review_card("apps/b/", None);
    w.pass(&card2, &other);
    result(&w.land(Some(S_LEAD), &card2, &other, &[]));

    // A run of the same call again builds the join on the new tip and lands it.
    let r = result(&w.land(Some(S_LEAD), &card, &head, &env));
    assert_eq!(r["moved"], json!(true), "{r}");
    assert_eq!(r["closed"], json!(true), "{r}");
    assert_eq!(r["join_of"], json!(head), "{r}");
    let join = r["join"].as_str().unwrap().to_string();
    assert_eq!(w.integ(), join);
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^1")]),
        other,
        "the join is built on the new tip"
    );
    assert_eq!(git(&w.project, &["rev-parse", &format!("{join}^2")]), head);
    // One wide check per call: the second join's own.
    let log = fs::read_to_string(&checklog).unwrap();
    assert_eq!(log.lines().count(), 2, "one check per call: {log}");
    assert_eq!(w.card_state(&card), "done");
}

// ---- AC-5: only the registered leader joins ----------------------------------------------------

/// SPEC-20261209-land-join-shared-files AC-5 (REQ-5, REQ-6): a joinable head of a session that is
/// not the registered leader ends in the leader refusal before any join is built — no session id
/// at all, and a session that is not the leader entry's. Nothing is written and no check runs in
/// either case.
#[test]
fn an_internal_join_needs_the_registered_leader_session() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);
    let state = w.card_state(&card);
    let since = w.last_event();
    let checklog = w.scripts.path().join("check.log");
    let env = w.counting_check(&checklog);

    // No session id at all.
    let (_, message) = refusal(&w.land(None, &card, &head, &env));
    assert!(
        message.contains("only the registered leader session"),
        "{message}"
    );
    // A session that is not the registered leader entry's.
    let (_, message) = refusal(&w.land(Some(S_A), &card, &head, &env));
    assert!(
        message.contains("not the session of the registered leader entry"),
        "{message}"
    );

    // Nothing was written and no check ran: the refusals come before the join is built.
    assert_eq!(w.integ(), tip);
    assert_eq!(w.card_state(&card), state);
    assert_eq!(w.last_event(), since);
    assert!(
        !checklog.exists(),
        "a wide check ran before the leader gate: {}",
        fs::read_to_string(&checklog).unwrap_or_default()
    );
}

// ---- AC-6: the preview names the join ----------------------------------------------------------

/// SPEC-20261209-land-join-shared-files AC-6 (REQ-7, REQ-8): the preview of a clean stale head
/// answers `would_land` naming the join commit it would land, with no ref moved, no ledger write
/// and no check run; the preview of a conflicting head answers today's `stale_base` refusal with
/// the join judgment.
#[test]
fn the_preview_names_the_join_it_would_land() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head);
    let state = w.card_state(&card);
    let since = w.last_event();
    let checklog = w.scripts.path().join("check.log");
    let env = w.counting_check(&checklog);

    let r = result(&w.preview(Some(S_LEAD), &card, &head, &env));
    assert_eq!(r["would_land"], json!(true), "{r}");
    // The preview names the join commit it would land: a merge commit of the tip and the head.
    let named = r["join"]
        .as_str()
        .or(r["head"].as_str())
        .expect("the preview names the join commit")
        .to_string();
    assert_ne!(named, tip);
    assert_ne!(named, head);
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{named}^1")]),
        tip,
        "the join's first parent is the tip"
    );
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{named}^2")]),
        head,
        "the join's second parent is the head"
    );
    // Nothing was written and no check ran.
    assert_eq!(w.integ(), tip, "the preview moved the branch");
    assert_eq!(w.card_state(&card), state, "the preview wrote the ledger");
    assert_eq!(w.last_event(), since, "the preview wrote a ledger row");
    assert!(
        !checklog.exists(),
        "the preview ran the wide check: {}",
        fs::read_to_string(&checklog).unwrap_or_default()
    );

    // A conflicting head: today's stale_base refusal with the join judgment.
    let card2 = w.review_card("apps/b/", None);
    let clash = w.lane(&w.c0, &[("notes/tip.md", "clash\n")]);
    w.pass(&card2, &clash);
    let (kind, message) = refusal(&w.preview(Some(S_LEAD), &card2, &clash, &env));
    assert_eq!(kind, "conflict");
    assert!(message.contains("stale_base"), "{message}");
    assert!(
        message.contains("(join: conflict in notes/tip.md)"),
        "{message}"
    );
}

// ---- SPEC-20261210-land-join-shared-lander: the resolution join ---------------------------------

/// SPEC-20261210-land-join-shared-lander AC-1 (REQ-1, REQ-2, REQ-4, REQ-12): a conflicting stale
/// head whose call carries `--resolve-tree` has the join built from the named tree (first parent
/// the tip, second the head, the tree the flag names), the seam wide check runs once on the
/// join's own range, and the refusal names the join commit, `card verdict --head <join>` by a
/// session that did not author the resolution, and the landing call — with the message in the
/// batch join form naming the SPEC plus the one resolution line, and the branch and the ledger
/// standing.
#[test]
fn a_resolution_join_is_built_checked_and_refused_until_its_own_verdict() {
    let w = World::new();
    let card = w.review_card("apps/a/", Some(PLAIN_SPEC));
    let (tip, head) = w.conflict_pair();
    let tree = w.resolved_tree(&tip, &head, "notes/shared.md", "resolved by both lanes\n");
    let checklog = w.scripts.path().join("check.log");
    let check = w.counting_script(&checklog);
    let state = w.card_state(&card);
    let since = w.last_event();

    let err = w
        .resolve(Some(S_LEAD), &card, &head, Some(&tree), Some(&check))
        .expect_err("the resolution join is refused until its own verdict");
    // The refusal names the join commit, the own-verdict rule and the landing call.
    let join = named_commit(&err, "card land --head ");
    assert_ne!(join, tip);
    assert_ne!(join, head);
    assert!(err.contains("card verdict --head "), "{err}");
    assert_eq!(
        &named_commit(&err, "card verdict --head "),
        &join,
        "the verdict is asked for the join itself: {err}"
    );
    assert!(err.contains("did not author"), "{err}");
    assert_eq!(classify(&err), Kind::InvalidInput, "{err}");

    // The join commit: first parent the tip, second the head, the tree the flag named.
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^1")]),
        tip,
        "the join's first parent is the tip"
    );
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^2")]),
        head,
        "the join's second parent is the head"
    );
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^{{tree}}")]),
        tree,
        "the join's tree is the flag's value"
    );
    // REQ-12: the message names the SPEC in the batch join form plus the resolution line, and
    // never a card number.
    let message = git(&w.project, &["log", "-1", "--format=%B", &join]);
    assert_eq!(
        message.lines().next().unwrap(),
        format!(
            "merge(next-flow): {PLAIN_SPEC} into integ, head {}",
            &head[..12]
        ),
        "{message}"
    );
    assert!(message.contains("conflict resolution"), "{message}");
    assert!(
        message.contains(&format!("Moai-Spec: {PLAIN_SPEC}")),
        "{message}"
    );
    assert!(
        message.contains(&format!("Moai-Session: {S_LEAD}:")),
        "{message}"
    );
    let without_spec = message.replace(PLAIN_SPEC, "");
    assert!(
        !without_spec.contains("C-1") && !without_spec.contains("C-2"),
        "a card number in the join message: {message}"
    );
    // REQ-2: the wide check ran once, on the join's own range.
    let log = fs::read_to_string(&checklog).unwrap();
    assert_eq!(log.lines().count(), 1, "one wide check: {log}");
    assert_eq!(log.trim(), format!("{tip}..{join}"), "{log}");
    // Nothing else was written: the branch and the ledger stand.
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(
        w.card_state(&card),
        state,
        "the refused call moved the card"
    );
    assert_eq!(w.last_event(), since, "the refused call wrote a ledger row");
    assert_eq!(w.events(&card, "card.landed"), 0);
}

/// SPEC-20261210-land-join-shared-lander AC-2 (REQ-3): a seam wide check that exits 3 makes the
/// call refuse with `check_failed` and the exit code named, and the branch and the ledger are
/// untouched; the one check that ran was the join's own.
#[test]
fn a_failed_wide_check_refuses_the_resolution_join_before_any_write() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let (tip, head) = w.conflict_pair();
    let tree = w.resolved_tree(&tip, &head, "notes/shared.md", "resolved\n");
    let checklog = w.scripts.path().join("check.log");
    let check = w.script(
        "red-counting-check.sh",
        &format!(
            "#!/bin/sh\necho \"$1\" >> '{log}'\nexit 3\n",
            log = checklog.display()
        ),
    );
    let state = w.card_state(&card);
    let since = w.last_event();

    let err = w
        .resolve(Some(S_LEAD), &card, &head, Some(&tree), Some(&check))
        .expect_err("the failed wide check refuses");
    assert!(err.contains("check_failed"), "{err}");
    assert!(err.contains("exited 3"), "{err}");
    // The check ran once, on the join the refusal names.
    let join = named_commit(&err, "resolution join ");
    let log = fs::read_to_string(&checklog).unwrap();
    assert_eq!(log.trim(), format!("{tip}..{join}"), "{log}");
    // Nothing was written.
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(
        w.card_state(&card),
        state,
        "the refused call moved the card"
    );
    assert_eq!(w.last_event(), since, "the refused call wrote a ledger row");
}

/// SPEC-20261210-land-join-shared-lander AC-3 (REQ-5): once another session has recorded a PASS
/// verdict of the resolution join, the follow-up call `card land --head <join>` lands it the way
/// every on-tip head lands today — the branch moves to the join, the card closes at the join
/// head, and the verdict the landing read is the join's own.
#[test]
fn a_resolution_join_lands_on_its_own_verdict() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let (tip, head) = w.conflict_pair();
    let tree = w.resolved_tree(&tip, &head, "notes/shared.md", "resolved\n");
    let check = w.ok_script();
    // Call one: the join is built, wide checked, and refused until a verdict of its own.
    let err = w
        .resolve(Some(S_LEAD), &card, &head, Some(&tree), Some(&check))
        .expect_err("call one refuses");
    let join = named_commit(&err, "card land --head ");

    // Another session records the join's own PASS.
    w.pass(&card, &join);
    let verdict_event = w.last_event();

    // Call two: today's on-tip landing, no new code.
    let r = result(&w.land(Some(S_LEAD), &card, &join, &[]));
    assert_eq!(&r["moved"], &json!(true), "{r}");
    assert_eq!(&r["closed"], &json!(true), "{r}");
    assert_eq!(r["head"], json!(join), "{r}");
    assert_eq!(w.integ(), join, "the branch moved to the join");
    assert_eq!(w.card_state(&card), "done");
    assert_eq!(w.payload(&card, "card.landed")["head"], json!(join), "{r}");
    // The verdict the landing read is the join's own.
    assert_eq!(r["verdict"]["event"], json!(verdict_event), "{r}");
    assert_eq!(r["verdict"]["reviewer"], json!(S_AUD), "{r}");
}

/// SPEC-20261210-land-join-shared-lander AC-4 (REQ-6, REQ-7): a call of the resolution path from
/// a session that is not the registered leader entry — no session id at all, a lane session, or
/// a lane session with a disqualified tree — ends in the leader refusal before the join is
/// built; nothing is written and no check runs.
#[test]
fn a_resolution_join_needs_the_registered_leader_session() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let (tip, head) = w.conflict_pair();
    let tree = w.resolved_tree(&tip, &head, "notes/shared.md", "resolved\n");
    let checklog = w.scripts.path().join("check.log");
    let check = w.counting_script(&checklog);
    let state = w.card_state(&card);
    let since = w.last_event();

    // No session id at all.
    let err = w
        .resolve(None, &card, &head, Some(&tree), Some(&check))
        .expect_err("a sessionless call refuses");
    assert!(err.contains("only the registered leader session"), "{err}");
    // A session that is not the registered leader entry's.
    let err = w
        .resolve(Some(S_A), &card, &head, Some(&tree), Some(&check))
        .expect_err("a lane's call refuses");
    assert!(
        err.contains("not the session of the registered leader entry"),
        "{err}"
    );
    // The gate precedes the tree validation: a disqualified tree in a lane's call still ends in
    // the leader refusal, so nothing is built either way (REQ-7).
    let err = w
        .resolve(Some(S_A), &card, &head, Some(&head), Some(&check))
        .expect_err("a lane's call with a bad tree refuses");
    assert!(
        err.contains("not the session of the registered leader entry"),
        "{err}"
    );
    assert!(!err.contains("not a tree object"), "{err}");

    // Nothing was written and no check ran.
    assert_eq!(w.integ(), tip, "the refused call moved integ");
    assert_eq!(
        w.card_state(&card),
        state,
        "the refused call moved the card"
    );
    assert_eq!(w.last_event(), since, "the refused call wrote a ledger row");
    assert!(
        !checklog.exists(),
        "a wide check ran before the leader gate: {}",
        fs::read_to_string(&checklog).unwrap_or_default()
    );
}

/// SPEC-20261210-land-join-shared-lander AC-5 (REQ-8): a flag that does not qualify — on a clean
/// join, naming a commit instead of a tree object, or naming the unmerged merge-tree result —
/// refuses with the reason named before anything is built; the branch and the ledger stand and
/// no check runs.
#[test]
fn a_disqualified_resolution_refuses_before_anything_is_built() {
    let w = World::new();
    let checklog = w.scripts.path().join("check.log");
    let check = w.counting_script(&checklog);

    // A clean join: there is nothing to resolve.
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    let clean = w.clean_tree(&tip, &head);
    let state = w.card_state(&card);
    let since = w.last_event();
    let err = w
        .resolve(Some(S_LEAD), &card, &head, Some(&clean), Some(&check))
        .expect_err("a clean join refuses the flag");
    assert!(err.contains("is clean"), "{err}");
    assert!(err.contains("nothing to resolve"), "{err}");
    assert_eq!(w.integ(), tip, "the clean join landed anyway");
    assert_eq!(w.card_state(&card), state, "the call closed the card");
    assert_eq!(w.last_event(), since, "the call wrote a ledger row");

    // A conflicting pair: the flag names the head commit, which is no tree object.
    let card2 = w.review_card("apps/b/", None);
    let (tip2, head2) = w.conflict_pair();
    let state2 = w.card_state(&card2);
    let since2 = w.last_event();
    let err = w
        .resolve(Some(S_LEAD), &card2, &head2, Some(&head2), Some(&check))
        .expect_err("a commit is no tree");
    assert!(err.contains("is not a tree object"), "{err}");
    assert_eq!(w.integ(), tip2, "the refused call moved integ");
    assert_eq!(w.card_state(&card2), state2, "the call moved the card");
    assert_eq!(w.last_event(), since2, "the call wrote a ledger row");

    // The flag names the unmerged merge-tree result: the markers were not resolved.
    let unmerged = w.unmerged_tree(&tip2, &head2);
    let err = w
        .resolve(Some(S_LEAD), &card2, &head2, Some(&unmerged), Some(&check))
        .expect_err("the unmerged tree refuses");
    assert!(err.contains("conflict markers"), "{err}");
    assert_eq!(w.integ(), tip2, "the refused call moved integ");
    assert_eq!(w.card_state(&card2), state2, "the call moved the card");
    assert_eq!(w.last_event(), since2, "the call wrote a ledger row");
    assert!(
        !checklog.exists(),
        "a wide check ran on a disqualified tree: {}",
        fs::read_to_string(&checklog).unwrap_or_default()
    );
}

/// SPEC-20261210-land-join-shared-lander AC-6 (REQ-9, REQ-10): the preview of a conflicting
/// stale head whose call carries a qualifying tree answers the refusal the landing gives, with
/// the join named, no check run and nothing written; a flag REQ-8 refuses answers the same
/// refusal the landing gives, byte for byte.
#[test]
fn the_preview_names_the_resolution_join_and_runs_no_check() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let (tip, head) = w.conflict_pair();
    let tree = w.resolved_tree(&tip, &head, "notes/shared.md", "resolved\n");
    let checklog = w.scripts.path().join("check.log");
    let check = w.counting_script(&checklog);
    let state = w.card_state(&card);
    let since = w.last_event();

    // REQ-9: the preview names the resolution join and the rule, and runs no check.
    let err = w
        .resolve_preview(Some(S_LEAD), &card, &head, Some(&tree), Some(&check))
        .expect_err("the preview refuses like the landing");
    let join = named_commit(&err, "card land --head ");
    assert_ne!(join, tip);
    assert_ne!(join, head);
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^1")]),
        tip,
        "the join's first parent is the tip"
    );
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^2")]),
        head,
        "the join's second parent is the head"
    );
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^{{tree}}")]),
        tree,
        "the join's tree is the flag's value"
    );
    assert!(err.contains("card verdict --head "), "{err}");
    assert_eq!(w.integ(), tip, "the preview moved the branch");
    assert_eq!(w.card_state(&card), state, "the preview wrote the ledger");
    assert_eq!(w.last_event(), since, "the preview wrote a ledger row");
    assert!(
        !checklog.exists(),
        "the preview ran the wide check: {}",
        fs::read_to_string(&checklog).unwrap_or_default()
    );

    // REQ-10: a disqualified flag answers the same refusal the landing gives, and builds nothing.
    let unmerged = w.unmerged_tree(&tip, &head);
    let preview = w
        .resolve_preview(Some(S_LEAD), &card, &head, Some(&unmerged), Some(&check))
        .expect_err("the preview refuses the unmerged tree");
    let landing = w
        .resolve(Some(S_LEAD), &card, &head, Some(&unmerged), Some(&check))
        .expect_err("the landing refuses the unmerged tree");
    assert_eq!(
        preview, landing,
        "the same refusal the landing gives, byte for byte"
    );
    assert!(preview.contains("conflict markers"), "{preview}");
    assert_eq!(w.integ(), tip, "the calls moved the branch");
    assert_eq!(w.card_state(&card), state, "the calls wrote the ledger");
    assert_eq!(w.last_event(), since, "the calls wrote a ledger row");
    assert!(
        !checklog.exists(),
        "a wide check ran on a preview or a disqualified tree: {}",
        fs::read_to_string(&checklog).unwrap_or_default()
    );
}
