//! SPEC-20261124-card-select-batch-land: `card land-batch` joins audited heads onto the tip,
//! runs one wide check on the last join and lands each head in order; a failing check is split in
//! halves until the failing head is found. A throwaway repository, a throwaway HOME and a shell
//! script as the check program: the real checks, HOME and slots are never used.
#![cfg(unix)]

use crate::common;
use common::home::TempHome;
use moai_cli::card::ready_receipt_docs::line_for;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
pub(crate) const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const WORKTREE_KEY: &str = "0123456789ab";
/// The SPEC every fixture card names; the join commits are named for it.
const SPEC: &str = "SPEC-20261124-fixture";
const PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}";

/// A script that logs the range it was given and fails (exit 3) where the checkout holds
/// `notes/poison.md`.
pub(crate) const CHECK: &str ="#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\nif [ -e notes/poison.md ]; then exit 3; fi\nexit 0\n";
/// The words of a card-set run on a summary line.
const CARD_PART: &str = " selection=card card_rule=4";

pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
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
        "{subject}\n\nMoai-Spec: SPEC-20261124-fixture\nMoai-Session: {session}:{WORKTREE_KEY}\nMoai-Verified: none"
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
    // One commit time of its own per call: the same tree, parent and message made twice inside one
    // clock second would be one and the same commit, and a stack made a second time (the next
    // batch of a cadence test) would be heads the tip already holds, landing nothing.
    let date = next_commit_date();
    let out = common::git::command()
        .arg("-C")
        .arg(project)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit-tree",
            &tree,
            "-p",
            parent,
            "-m",
            message,
        ])
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git commit-tree: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A commit time (`<unix seconds> +0000`) that no earlier call of this process handed out: the
/// clock second of the first call, then one second more for every call after it, whatever the
/// real clock or a pinned `GIT_COMMITTER_DATE` says.
fn next_commit_date() -> String {
    static NEXT: OnceLock<AtomicU64> = OnceLock::new();
    let next = NEXT.get_or_init(|| {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        AtomicU64::new(now)
    });
    format!("{} +0000", next.fetch_add(1, Ordering::Relaxed))
}

/// A commit on `parent` whose tree no longer tracks `path` (it stays on disk in the worktree
/// that has the branch checked out); no ref moves.
pub(crate) fn take_off(project: &Path, parent: &str, path: &str, message: &str) -> String {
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
    with_index(&["update-index", "--force-remove", path]);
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

pub(crate) fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

pub(crate) fn result(out: &Output) -> Value {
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

/// A template's text with every `<...>` placeholder filled with the word `filled`.
fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str("filled");
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

pub(crate) struct World {
    pub(crate) home: TempHome,
    pub(crate) project: PathBuf,
    p: String,
    pub(crate) git_bin: PathBuf,
    pub(crate) scripts: tempfile::TempDir,
    c0: String,
    profile: std::cell::RefCell<Vec<u8>>,
    /// Environment every `moai` child of the world gets besides its clean one.
    pub(crate) extra_env: std::cell::RefCell<Vec<(&'static str, std::ffi::OsString)>>,
}

impl World {
    /// A world whose leader session `S_LEAD` is registered, as `/moai leader` registers it.
    pub(crate) fn new() -> Self {
        let w = World::bare(None, PROFILE);
        w.register_leader(S_LEAD, true);
        w
    }

    /// [`World::new`] with another profile: the cadence tests drive `full_set_every` through it.
    pub(crate) fn with_profile(profile: &[u8]) -> Self {
        let w = World::bare(None, profile);
        w.register_leader(S_LEAD, true);
        w
    }

    /// [`World::new`] whose repository names a package in its manifest, so a run's test step
    /// names the targets it runs (`--test <target>`): the delta tests read which targets the
    /// fake cargo ran.
    fn with_package() -> Self {
        let w = World::bare_inner(
            None,
            PROFILE,
            b"[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
            false,
        );
        w.register_leader(S_LEAD, true);
        w
    }

    /// [`World::new`] for a project with no Rust stack: no root `Cargo.toml`, and the profile —
    /// with its declared checks — committed, so a private worktree at the join reads the same
    /// stack the primary checkout does. `full_set_every` goes into the committed profile.
    fn with_declared_checks(full_set_every: Option<u32>) -> Self {
        World::with_declared_check(full_set_every, "test", "echo run >> \"$DECLARED_LOG\"")
    }

    /// [`World::with_declared_checks`] with the one declared check given as `(id, command)`.
    fn with_declared_check(full_set_every: Option<u32>, id: &str, command: &str) -> Self {
        let mut profile = String::from(
            "{\"schema_version\": 2, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
             \"tools\": [\"TypeScript\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \
             \"checks\": [",
        );
        profile.push_str(&json!({"id": id, "command": command}).to_string());
        profile
            .push_str("], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"");
        if let Some(n) = full_set_every {
            profile.push_str(&format!(", \"full_set_every\": {n}"));
        }
        profile.push_str("}}");
        let w = World::bare_inner(None, profile.as_bytes(), b"", true);
        w.register_leader(S_LEAD, true);
        w
    }

    /// A world with no leader registered. `table` is the content of `tools/repo_scans.json` in the
    /// first commit (none: no table), `profile` the project profile.
    fn bare(table: Option<&str>, profile: &[u8]) -> Self {
        World::bare_inner(table, profile, b"[workspace]\n", false)
    }

    /// [`World::bare`] with the manifest given (`empty`: no root `Cargo.toml`) and, when
    /// `track_profile`, the profile committed as part of the first commit.
    fn bare_inner(
        table: Option<&str>,
        profile: &[u8],
        manifest: &[u8],
        track_profile: bool,
    ) -> Self {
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
        // A root `Cargo.toml` makes the fixture a Rust repository, so a wide `check affected` run
        // plans the (fake) cargo steps instead of the profile's declared checks.
        if !manifest.is_empty() {
            fs::write(project.join("Cargo.toml"), manifest).unwrap();
        }
        if track_profile {
            let cfg = project.join(moai_cli::project_state!("project.yaml"));
            fs::create_dir_all(cfg.parent().unwrap()).unwrap();
            fs::write(&cfg, profile).unwrap();
        }
        // The SPEC every fixture card names: a card is landed only when its SPEC is in the tip.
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
        fs::write(&spec_file, filled(&fs::read_to_string(&spec_file).unwrap())).unwrap();
        // The landing reads the linked SPEC's `## Result` lines too (SPEC-20261216-landing-
        // ledger-rules REQ-6): the fixture carries the one line its criterion needs.
        let spec_text = fs::read_to_string(&spec_file).unwrap().replace(
            "## Scope",
            "## Result\n\n- AC-1 (REQ-1, REQ-2): met · evidence: the fixture test\n\n## Scope",
        );
        fs::write(&spec_file, spec_text).unwrap();
        if manifest.is_empty() {
            git(&project, &["add", "a.txt", ".moai/specs"]);
        } else {
            git(&project, &["add", "a.txt", "Cargo.toml", ".moai/specs"]);
        }
        if track_profile {
            git(&project, &["add", ".moai/project.yaml"]);
        }
        if let Some(text) = table {
            fs::create_dir_all(project.join("tools")).unwrap();
            fs::write(project.join("tools/repo_scans.json"), text).unwrap();
            git(&project, &["add", "tools/repo_scans.json"]);
        }
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        let scripts = tempfile::tempdir().unwrap();
        World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            git_bin: git_executable(),
            scripts,
            c0,
            profile: std::cell::RefCell::new(profile.to_vec()),
            extra_env: std::cell::RefCell::new(Vec::new()),
        }
    }

    /// Puts a fake `cargo` first on the PATH of every `moai` child, so that this program's own
    /// `check affected` runs end to end on the join: its git, table and summary steps are real and
    /// only the cargo steps (`fmt`, `clippy`, `nextest`) are replaced by a script that logs its
    /// arguments and exits 0. The machine numbers are the debug-only roomy seam, so the real disk
    /// and memory never decide the outcome. Returns the file that logs the cargo calls.
    pub(crate) fn fake_cargo(&self) -> PathBuf {
        let bin = self.scripts.path().join("fakes");
        fs::create_dir_all(&bin).unwrap();
        let calls = self.scripts.path().join("cargo-calls.log");
        let script = bin.join("cargo");
        fs::write(
            &script,
            "#!/bin/sh\necho \"cargo $*\" >> \"$FAKE_CARGO_CALLS\"\nexit 0\n",
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let git_dir = self.git_bin.parent().unwrap().to_path_buf();
        let path = std::env::join_paths([
            bin,
            git_dir,
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ])
        .unwrap();
        let mut env = self.extra_env.borrow_mut();
        env.push(("PATH", path));
        env.push(("FAKE_CARGO_CALLS", calls.clone().into_os_string()));
        env.push(("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0".into()));
        calls
    }

    /// Rewrites the fake cargo of [`World::fake_cargo`]: it still logs its arguments, then runs
    /// `body` and exits 0 unless the body ended it.
    pub(crate) fn fake_cargo_doing(&self, body: &str) {
        let script = self.scripts.path().join("fakes").join("cargo");
        fs::write(
            &script,
            format!("#!/bin/sh\necho \"cargo $*\" >> \"$FAKE_CARGO_CALLS\"\n{body}\nexit 0\n"),
        )
        .unwrap();
    }

    /// The default slot folder of this world's HOME, with a limits file of `max` slots and no
    /// machine limit.
    pub(crate) fn slots(&self, max: usize) -> PathBuf {
        let dir = self
            .home
            .path()
            .join(".cache")
            .join("moai")
            .join("heavy-slots");
        fs::create_dir_all(&dir).unwrap();
        let limits = json!({
            "max": max, "min_free_gb": 0, "max_swap_pct": 100, "min_mem_free_pct": 0,
        });
        fs::write(
            dir.join(moai_cli::heavy_slot::LIMITS_FILE),
            limits.to_string(),
        )
        .unwrap();
        dir
    }

    /// `card land-batch` of `cards` as the leader session with this program's own wide check.
    pub(crate) fn batch_wide(&self, cards: &[(String, String)]) -> Value {
        let args = wide_args(cards);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        result(&self.card(Some(S_LEAD), &args))
    }

    /// `session-register --name leader` as the host session `session`, in mode `leader` or with no
    /// mode (a plain lane entry).
    fn register_leader(&self, session: &str, mode_leader: bool) -> Output {
        let mut args = vec!["session-register", self.p.as_str(), "--name", "leader"];
        if mode_leader {
            args.extend(["--mode", "leader"]);
        }
        // A leader stands on the integration branch while it registers (SPEC-20270101-leader-
        // contract REQ-2): `HEAD` names `integ` for this call only; no branch or file changes.
        let head = git(Path::new(&self.p), &["symbolic-ref", "HEAD"]);
        git(
            Path::new(&self.p),
            &["symbolic-ref", "HEAD", "refs/heads/integ"],
        );
        let out = self.run(Some(session), &args);
        git(Path::new(&self.p), &["symbolic-ref", "HEAD", head.trim()]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        out
    }

    /// The registry entry of the leader.
    fn leader_entry(&self) -> PathBuf {
        let dir = moai_cli::clone_root::path(&self.project.join(".git")).join("sessions");
        moai_cli::lane_registry::entry_file(&dir, "leader")
            .ok()
            .flatten()
            .unwrap_or_else(|| dir.join("leader.json"))
    }

    pub(crate) fn script(&self, name: &str, text: &str) -> PathBuf {
        let path = self.scripts.path().join(name);
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn log(&self) -> PathBuf {
        self.scripts.path().join("batch.log")
    }

    /// The ranges the check program was given, one per run, in order.
    pub(crate) fn ranges(&self) -> Vec<String> {
        fs::read_to_string(self.log())
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.run_with(session, args, None)
    }

    /// `run`, with the check program that the test seam `MOAI_TEST_LAND_BATCH_CHECK` names.
    fn run_with(&self, session: Option<&str>, args: &[&str], check: Option<&Path>) -> Output {
        self.run_to(session, args, check, None)
    }

    /// [`World::run_with`] with standard error written to `stderr` as the command goes, so that a
    /// script the command starts can read what the command has written so far.
    pub(crate) fn run_to(
        &self,
        session: Option<&str>,
        args: &[&str],
        check: Option<&Path>,
        stderr: Option<&Path>,
    ) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env("MOAI_GIT_BIN", &self.git_bin);
        cmd.env("BATCH_LOG", self.log());
        for (key, value) in self.extra_env.borrow().iter() {
            cmd.env(key, value);
        }
        if let Some(program) = check {
            cmd.env("MOAI_TEST_LAND_BATCH_CHECK", program);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        if let Some(file) = stderr {
            cmd.stderr(Stdio::from(fs::File::create(file).unwrap()));
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    pub(crate) fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_with(session, args, None)
    }

    pub(crate) fn card_with(
        &self,
        session: Option<&str>,
        args: &[&str],
        check: Option<&Path>,
    ) -> Output {
        self.card_to(session, args, check, None)
    }

    /// [`World::card_with`] with standard error written to `stderr` as the command goes.
    pub(crate) fn card_to(
        &self,
        session: Option<&str>,
        args: &[&str],
        check: Option<&Path>,
        stderr: Option<&Path>,
    ) -> Output {
        // The state folder is the new folder now (SPEC-20261205-plain-state-dir); the scene's live
        // profile sits under the new name and the helper seed under it is overwritten.
        let cfg = self.project.join(moai_cli::project_state!("project.yaml"));
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, &*self.profile.borrow()).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run_to(session, &all, check, stderr)
    }

    /// A card with its own scope, taken by the lane and sent to review; returns its name.
    pub(crate) fn review_card(&self, scope: &str) -> String {
        self.review_card_linked(scope, Some(SPEC))
    }

    /// [`World::review_card`] with the SPEC the card names, or none.
    pub(crate) fn review_card_linked(&self, scope: &str, spec: Option<&str>) -> String {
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
            self.link_spec(&name, spec);
        }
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
    pub(crate) fn lane(&self, path: &str, content: &str) -> String {
        put_on(
            &self.project,
            &self.c0,
            path,
            content,
            &signed("the lane change", S_A),
        )
    }

    /// A PASS of `head` by the independent reviewer, written as `card verdict` writes it.
    pub(crate) fn pass(&self, card: &str, head: &str) {
        self.verdict_row(card, &self.verdict(head, "pass", 0));
    }

    /// The payload of a verdict of the independent reviewer on `head` that states `tier`, with a
    /// check receipt of that head (a landing of tier 1 or more asks for one).
    pub(crate) fn verdict(&self, head: &str, verdict: &str, tier: u8) -> Value {
        json!({
            "head": head, "base": self.c0, "verdict": verdict, "tier": tier,
            "evidence": "the fixture's evidence",
            "receipt": {"head": head, "steps": [{"name": "fixture", "exit": 0}]},
            "reviewer": S_AUD,
        })
    }

    /// One `card.verdict` row of `card` with `payload`, readable or not.
    pub(crate) fn verdict_row(&self, card: &str, payload: &Value) {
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

    /// `card land-batch` as the leader session with the check script at `check`.
    fn batch(&self, pairs: &[(&str, &str)], check: &Path) -> Output {
        self.batch_from(Some(S_LEAD), pairs, check)
    }

    /// `card land-batch --by leader` from `session` (none: a call with no session id).
    fn batch_from(&self, session: Option<&str>, pairs: &[(&str, &str)], check: &Path) -> Output {
        let joined: Vec<String> = pairs.iter().map(|(c, h)| format!("{c}={h}")).collect();
        let mut args = vec!["land-batch"];
        args.extend(joined.iter().map(String::as_str));
        args.extend(["--by", "leader"]);
        self.card_with(session, &args, Some(check))
    }

    /// The `card.gate_red` rows of the ledger, oldest first: the card and the payload.
    pub(crate) fn gate_red_rows(&self) -> Vec<(String, Value)> {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT card_id, payload FROM event WHERE kind = 'card.gate_red' ORDER BY event_id",
            )
            .unwrap();
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .unwrap();
        rows.map(|row| {
            let (id, payload) = row.unwrap();
            (format!("C-{id}"), serde_json::from_str(&payload).unwrap())
        })
        .collect()
    }

    pub(crate) fn integ(&self) -> String {
        git(&self.project, &["rev-parse", "refs/heads/integ"])
    }

    /// Moves the integration tip one commit past the base: the new commit adds `path`. The lane
    /// heads stay cut from the base, so each joins onto a tip that holds the file.
    pub(crate) fn tip_adds(&self, path: &str, content: &str) -> String {
        let commit = put_on(
            &self.project,
            &self.c0,
            path,
            content,
            "add a file to the tip",
        );
        git(&self.project, &["update-ref", "refs/heads/integ", &commit]);
        commit
    }

    pub(crate) fn state(&self, card: &str) -> String {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT state FROM card WHERE card_id = ?1",
                [card.trim_start_matches("C-").parse::<i64>().unwrap()],
                |r| r.get(0),
            )
            .unwrap()
    }

    pub(crate) fn is_ancestor(&self, head: &str, of: &str) -> bool {
        common::git::git_raw(&self.project, &["merge-base", "--is-ancestor", head, of]).success
    }

    /// Three cards with their lane heads, each added and passed; `poison` marks the head (by
    /// index) that carries the file the check script fails on.
    pub(crate) fn three(&self, poison: Option<usize>) -> Vec<(String, String)> {
        self.many(3, poison)
    }

    /// `n` cards with their lane heads, each added and passed (see [`Self::three`]).
    pub(crate) fn many(&self, n: usize, poison: Option<usize>) -> Vec<(String, String)> {
        (0..n)
            .map(|n| {
                let card = self.review_card(&format!("apps/{n}/"));
                let (path, content) = if poison == Some(n) {
                    ("notes/poison.md".to_string(), "bad\n")
                } else {
                    (format!("notes/{n}.md"), "ok\n")
                };
                let head = self.lane(&path, content);
                self.pass(&card, &head);
                (card, head)
            })
            .collect()
    }
}

fn pairs(v: &[(String, String)]) -> Vec<(&str, &str)> {
    v.iter().map(|(c, h)| (c.as_str(), h.as_str())).collect()
}

pub(crate) fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| e["card"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn batch_three_passing_heads_run_one_check_and_land_in_order() {
    let w = World::new();
    let cards = w.three(None);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        names(&r["landed"]),
        cards.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["not_run"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    // One run for the three heads, on the range from the tip to the last join.
    assert_eq!(r["checks_run"], 1, "{r}");
    let ranges = w.ranges();
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    assert_eq!(ranges[0], format!("{}..{}", w.c0, w.integ()));
    // Every head and card landed; the first head stands on the tip as it is, the others joined.
    for (card, head) in &cards {
        assert!(w.is_ancestor(head, &w.integ()), "{head}");
        assert_eq!(w.state(card), "done", "{card}");
    }
    assert_eq!(r["landed"][0]["candidate"], json!(cards[0].1), "{r}");
    let join = git(&w.project, &["cat-file", "-p", &w.integ()]);
    assert!(join.contains("Moai-Verified: none"), "{join}");
    assert!(join.contains(&format!("parent {}", cards[2].1)), "{join}");
}

/// `card land-batch` as the leader session, run with `folder` as the working folder.
fn batch_in(w: &World, folder: &Path, pairs: &[(&str, &str)], check: &Path) -> Value {
    let joined: Vec<String> = pairs.iter().map(|(c, h)| format!("{c}={h}")).collect();
    let mut args = vec!["card", "land-batch"];
    args.extend(joined.iter().map(String::as_str));
    args.extend(["--by", "leader", "--project", &w.p]);
    let mut cmd: Command = w.home.command(&args);
    cmd.env("MOAI_GIT_BIN", &w.git_bin)
        .env("BATCH_LOG", w.log())
        .env("MOAI_TEST_LAND_BATCH_CHECK", check)
        .env(SESSION_VAR, S_LEAD)
        .stdin(Stdio::null())
        .current_dir(folder);
    result(&cmd.output().expect("run moai"))
}

/// A batch called from inside a linked worktree lands as asked and warns once, in the batch answer,
/// with the path of that worktree.
#[test]
fn batch_from_inside_a_linked_worktree_lands_and_warns_once() {
    let w = World::new();
    let cards = w.two();
    let check = w.script("check.sh", CHECK);
    let linked = w.scripts.path().join("lander-worktree");
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            linked.to_str().unwrap(),
            &w.c0,
        ],
    );
    let top = git(&linked, &["rev-parse", "--show-toplevel"]);
    let r = batch_in(&w, &linked, &pairs(&cards), &check);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let warnings = r["warnings"]
        .as_array()
        .unwrap_or_else(|| panic!("no warnings: {r}"));
    assert_eq!(warnings.len(), 1, "{r}");
    assert!(warnings[0].as_str().unwrap().contains(&top), "{r}");
    for head in r["landed"].as_array().unwrap() {
        assert!(head.get("warnings").is_none(), "{r}");
    }
}

/// From the primary checkout the batch answer carries no warning.
#[test]
fn batch_from_the_primary_checkout_warns_nothing() {
    let w = World::new();
    let cards = w.two();
    let check = w.script("check.sh", CHECK);
    let r = batch_in(&w, &w.project, &pairs(&cards), &check);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(r.get("warnings").is_none(), "{r}");
}

#[test]
fn batch_a_tip_that_moved_during_the_check_is_not_reused() {
    let w = World::new();
    let cards = w.three(None);
    // Someone else lands `x` on the integration branch while the first check runs.
    let x = w.lane("notes/x.md", "x\n");
    let script = format!(
        "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\nif [ ! -e \"$BATCH_LOG.moved\" ]; then\n  : > \"$BATCH_LOG.moved\"\n  \"$MOAI_GIT_BIN\" -C '{}' update-ref refs/heads/integ {x}\nfi\nexit 0\n",
        w.p
    );
    let check = w.script("moving.sh", &script);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 3, "{r}");
    let ranges = w.ranges();
    // The first result belongs to the old tip and lands nothing; the second starts from `x`.
    assert_eq!(ranges.len(), 2, "{ranges:?}");
    assert!(ranges[0].starts_with(&w.c0), "{ranges:?}");
    assert!(ranges[1].starts_with(&x), "{ranges:?}");
    assert!(w.is_ancestor(&x, &w.integ()));
    for (_, head) in &cards {
        assert!(w.is_ancestor(head, &w.integ()), "{head}");
    }
}

#[test]
fn split_a_failing_head_is_found_by_halving_and_the_others_land() {
    let w = World::new();
    let cards = w.three(Some(1));
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    assert!(
        r["dropped"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("check_failed"),
        "{r}"
    );
    assert_eq!(w.state(&cards[0].0), "done");
    assert_eq!(w.state(&cards[2].0), "done");
    assert_ne!(w.state(&cards[1].0), "done");
    assert!(!w.is_ancestor(&cards[1].1, &w.integ()));
    // The whole set, its first half, the first head alone, then the rest on the new tip: the
    // first head landed, so the later runs start from it and never from the old tip (REQ-9).
    let ranges = w.ranges();
    assert_eq!(ranges.len(), 6, "{ranges:?}");
    assert!(
        ranges[..3].iter().all(|r| r.starts_with(&w.c0)),
        "{ranges:?}"
    );
    assert!(
        ranges[3..].iter().all(|r| r.starts_with(&cards[0].1)),
        "{ranges:?}"
    );
}

// ---- SPEC-20261211-land-batch-triage: a failed join is triaged by its failing tests -------------

/// The nextest lines of one failing test, as a check program prints them: the event line, an
/// output block of its own, and the line that ends the block.
pub(crate) fn failing_test(binary: &str, test: &str, output: &str) -> String {
    format!(
        "echo '  TRY 3 FAIL [   0.1s] {binary} {test}'; echo '  stderr ---'; echo '    {output}'; \
         echo '  Summary [   1.0s] 1 tests run: 0 passed, 1 failed';"
    )
}

/// A check program that logs its range and working folder, then fails with `body` when `cond`
/// (a shell test) holds, else passes.
pub(crate) fn triage_check(cond: &str, body: &str) -> String {
    format!(
        "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\npwd >> \"$BATCH_LOG.cwd\"\nif {cond}; then {body} exit 3; fi\nexit 0\n"
    )
}

impl World {
    /// One reviewed card and passing head per file name, each head adding `notes/<file>.md` and
    /// the same `tests/card/shared.rs`: the file of the failing tests that no one head owns, so
    /// the one-head suspect names no head and the triage runs.
    pub(crate) fn heads_adding(&self, files: &[&str]) -> Vec<(String, String)> {
        self.heads_adding_at("tests/card/shared.rs", files)
    }

    /// [`World::heads_adding`] with the shared test file at `shared`.
    fn heads_adding_at(&self, shared: &str, files: &[&str]) -> Vec<(String, String)> {
        files
            .iter()
            .enumerate()
            .map(|(n, file)| {
                let card = self.review_card(&format!("apps/{n}/"));
                let head = self.lane(&format!("notes/{file}.md"), "ok\n");
                let head = put_on(
                    &self.project,
                    &head,
                    shared,
                    "same\n",
                    &signed("the lane change", S_A),
                );
                self.pass(&card, &head);
                (card, head)
            })
            .collect()
    }

    /// The working folders the check program ran in, one per run, in order.
    fn cwds(&self) -> Vec<String> {
        fs::read_to_string(self.scripts.path().join("batch.log.cwd"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }
}

/// REQ-1, REQ-2: when every failing test of the join check names the machine, the batch stops and
/// drops and lands nothing, and no probe runs.
#[test]
fn triage_machine_failure_only_stops_and_drops_nothing() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "b", "c"]);
    let body = failing_test(
        "moai::audit_prep_cli",
        "a_build",
        "audit-prep refused: free disk under the floor: limit 10 percent, free 9 percent",
    );
    let check = w.script("check.sh", &triage_check("true", &body));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(r["stopped"]["code"], json!("check_environment"), "{r}");
    assert!(names(&r["landed"]).is_empty(), "{r}");
    assert!(names(&r["dropped"]).is_empty(), "{r}");
    assert_eq!(w.ranges().len(), 1, "no probe ran: {:?}", w.ranges());
    assert_eq!(
        r["runs"][0]["triage"]["machine"],
        json!(["moai::audit_prep_cli a_build"]),
        "{r}"
    );
    for (card, head) in &cards {
        assert_ne!(w.state(card), "done", "{card}");
        assert!(!w.is_ancestor(head, &w.integ()), "{head}");
    }
}

/// REQ-3: a machine failure beside a head failure is listed apart and never names a head.
#[test]
fn triage_mixed_failures_name_a_head_from_the_head_failures_only() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "bad", "c"]);
    // The machine failure shows on the whole join only (all three files): the probes of one head
    // are clean of it, as a probe of the failing binaries only would be.
    let body = format!(
        "{} if [ -e notes/a.md ] && [ -e notes/c.md ]; then {} fi;",
        failing_test("moai::card", "shared::the_bad_one", "boom"),
        failing_test(
            "moai::audit_prep_cli",
            "a_build",
            "free disk under the floor"
        ),
    );
    let check = w.script("check.sh", &triage_check("[ -e notes/bad.md ]", &body));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    assert_eq!(
        r["runs"][0]["triage"]["machine"],
        json!(["moai::audit_prep_cli a_build"]),
        "{r}"
    );
    let reason = r["dropped"][0]["reason"].as_str().unwrap();
    assert!(reason.starts_with("check_failed_alone"), "{reason}");
    assert!(reason.contains("the_bad_one"), "{reason}");
    assert!(!reason.contains("a_build"), "{reason}");
}

/// REQ-4, REQ-6, REQ-10, REQ-11, REQ-12: the probe drops the one head that fails alone, the rest
/// land only after the check of their join, and every probe runs in the one worktree.
#[test]
fn triage_probe_drops_the_one_head_that_fails_alone() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "bad", "c", "d"]);
    let check = w.script(
        "check.sh",
        &triage_check(
            "[ -e notes/bad.md ]",
            &failing_test("moai::card", "shared::the_bad_one", "boom"),
        ),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    let reason = r["dropped"][0]["reason"].as_str().unwrap();
    assert!(reason.starts_with("check_failed_alone"), "{reason}");
    assert!(reason.contains("the_bad_one"), "{reason}");
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone(), cards[3].0.clone()],
        "{r}"
    );
    // The join, one probe per head, then the check of the three that are left.
    assert_eq!(w.ranges().len(), 6, "{:?}", w.ranges());
    let runs = r["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2, "{r}");
    assert_eq!(runs[0]["exit"], json!(3), "{r}");
    assert_eq!(runs[1]["exit"], json!(0), "{r}");
    assert_eq!(
        runs[1]["cards"],
        json!([cards[0].0, cards[2].0, cards[3].0]),
        "the survivors were checked as a set before they landed: {r}"
    );
    let probes = runs[0]["triage"]["probes"].as_array().unwrap();
    assert_eq!(probes.len(), 4, "{r}");
    assert_eq!(probes[1]["heads"], json!([cards[1].0]), "{r}");
    assert_eq!(probes[1]["exit"], json!(3), "{r}");
    assert!(runs[0]["triage"]["seconds"].is_u64(), "{r}");
}

/// REQ-11, REQ-12: the probes run one after another in the one worktree of the batch, and the
/// answer records them.
#[test]
fn triage_probes_run_one_after_another_in_the_batch_worktree_and_the_answer_records_them() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "bad", "c"]);
    let check = w.script(
        "check.sh",
        &triage_check(
            "[ -e notes/bad.md ]",
            &failing_test("moai::card", "shared::the_bad_one", "boom"),
        ),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    // The join, three probes, then the check of the two that are left: one folder for all five.
    let cwds = w.cwds();
    assert_eq!(cwds.len(), 5, "{cwds:?}");
    assert!(cwds.iter().all(|c| c == &cwds[0]), "{cwds:?}");
    let triage = &r["runs"][0]["triage"];
    assert_eq!(
        triage["failed"],
        json!(["moai::card shared::the_bad_one"]),
        "{r}"
    );
    assert_eq!(triage["machine"], json!([]), "{r}");
    assert_eq!(triage["dropped"], json!([cards[1].0]), "{r}");
    for probe in triage["probes"].as_array().unwrap() {
        assert!(probe["exit"].is_i64() && probe["failed"].is_array(), "{r}");
    }
}

/// REQ-7: a test that no head fails alone fails only together: the later head of the failing
/// pair goes, and the earlier one is named.
#[test]
fn triage_pair_failure_drops_the_later_head_and_names_the_earlier() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "b", "c", "d"]);
    let check = w.script(
        "check.sh",
        &triage_check(
            "[ -e notes/a.md ] && [ -e notes/c.md ]",
            &failing_test("moai::card", "shared::together", "boom"),
        ),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["dropped"]), vec![cards[2].0.clone()], "{r}");
    let reason = r["dropped"][0]["reason"].as_str().unwrap();
    assert!(reason.starts_with("check_failed_together"), "{reason}");
    assert!(reason.contains(&cards[0].0), "the earlier head: {reason}");
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[1].0.clone(), cards[3].0.clone()],
        "{r}"
    );
    // The join, four heads alone, the pairs (a,b) (a,c) (a,d) (b,d), then the check of the rest.
    assert_eq!(w.ranges().len(), 10, "{:?}", w.ranges());
}

/// REQ-5, REQ-9: a failing test of a binary the probe cannot name goes on with the rule of today
/// and says why.
#[test]
fn triage_falls_back_to_halving_when_no_probe_names_a_head() {
    let w = World::new();
    let cards = w.heads_adding_at("tests/a/b/shared.rs", &["a", "bad", "c"]);
    // `moai::a/b` is no test binary of this package, though its test file exists in the join:
    // the probe cannot name its target.
    let check = w.script(
        "check.sh",
        &triage_check(
            "[ -e notes/bad.md ]",
            &failing_test("moai::a/b", "shared::the_test", "boom"),
        ),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    let fallback = r["runs"][0]["triage"]["fallback"].as_str().unwrap();
    assert!(fallback.contains("cannot name"), "{fallback}");
    assert!(
        r["runs"][0]["triage"]["probes"]
            .as_array()
            .is_none_or(|p| p.is_empty()),
        "no probe ran: {r}"
    );
}

/// REQ-8: every single and every pair passes, so no head is named and the halving goes on.
#[test]
fn triage_falls_back_when_every_single_and_pair_passes() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "b", "c", "d"]);
    // Only the four heads together fail: no single and no pair does.
    let check = w.script(
        "check.sh",
        &triage_check(
            "[ -e notes/a.md ] && [ -e notes/b.md ] && [ -e notes/c.md ] && [ -e notes/d.md ]",
            &failing_test("moai::card", "shared::all_four", "boom"),
        ),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    let fallback = r["runs"][0]["triage"]["fallback"].as_str().unwrap();
    assert!(fallback.contains("no probe failed"), "{fallback}");
    assert!(
        names(&r["landed"]).contains(&cards[0].0) && names(&r["landed"]).contains(&cards[1].0),
        "{r}"
    );
}

#[test]
fn split_a_passing_first_half_lands_before_the_rest_is_checked() {
    let w = World::new();
    let cards = w.three(Some(2));
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[1].0.clone()],
        "{r}"
    );
    assert_eq!(names(&r["dropped"]), vec![cards[2].0.clone()], "{r}");
    let ranges = w.ranges();
    // {1,2,3} fails, {1,2} passes and lands, {3} runs on the new tip and fails.
    assert_eq!(ranges.len(), 3, "{ranges:?}");
    assert!(
        ranges[0].starts_with(&w.c0) && ranges[1].starts_with(&w.c0),
        "{ranges:?}"
    );
    assert!(!ranges[2].starts_with(&w.c0), "{ranges:?}");
    assert!(ranges[2].starts_with(&w.integ()), "{ranges:?}");
}

#[test]
fn refuse_a_head_that_conflicts_is_dropped_and_the_others_land() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let c2 = w.review_card("apps/2/");
    let c3 = w.review_card("apps/3/");
    // Both heads add the same new file with different text: an add/add conflict at tier 0.
    let h1 = w.lane("notes/shared.md", "one\n");
    let h2 = w.lane("notes/shared.md", "two\n");
    let h3 = w.lane("notes/3.md", "ok\n");
    for (c, h) in [(&c1, &h1), (&c2, &h2), (&c3, &h3)] {
        w.pass(c, h);
    }
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&c1, &h1), (&c2, &h2), (&c3, &h3)], &check));
    assert_eq!(names(&r["landed"]), vec![c1.clone(), c3.clone()], "{r}");
    assert_eq!(names(&r["dropped"]), vec![c2.clone()], "{r}");
    assert!(
        r["dropped"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("join_failed"),
        "{r}"
    );
    assert_ne!(w.state(&c2), "done");
}

#[test]
fn refuse_a_check_that_cannot_start_lands_nothing() {
    let w = World::new();
    let cards = w.three(None);
    let before = w.integ();
    let r = result(&w.batch(&pairs(&cards), &w.scripts.path().join("missing.sh")));
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["stopped"]["code"], "check_not_started", "{r}");
    assert_eq!(r["not_run"].as_array().unwrap().len(), 3, "{r}");
    assert_eq!(w.integ(), before);
    for (card, _) in &cards {
        assert_ne!(w.state(card), "done");
    }
    // The private worktree of the run is gone again.
    let listed = git(&w.project, &["worktree", "list", "--porcelain"]);
    assert!(!listed.contains("land-batch"), "{listed}");
}

#[test]
fn refuse_a_head_with_no_verdict_is_dropped_before_any_check_runs_and_the_rest_is_checked_once() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let c2 = w.review_card("apps/2/");
    let c3 = w.review_card("apps/3/");
    let h1 = w.lane("notes/1.md", "ok\n");
    let h2 = w.lane("notes/2.md", "ok\n");
    let h3 = w.lane("notes/3.md", "ok\n");
    // The second head has no verdict: the landing closes no card without a PASS.
    w.pass(&c1, &h1);
    w.pass(&c3, &h3);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&c1, &h1), (&c2, &h2), (&c3, &h3)], &check));
    // The refusal is found before the first check (SPEC-20261206-batch-landing-reuse REQ-1): no
    // check runs on a join that holds the refused head, and the heads that can land are joined
    // without it and checked once.
    assert_eq!(names(&r["dropped"]), vec![c2.clone()], "{r}");
    assert!(
        r["dropped"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("land_refused: card land refused: no_pass"),
        "{r}"
    );
    assert_eq!(names(&r["landed"]), vec![c1.clone(), c3.clone()], "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    assert_eq!(w.state(&c1), "done");
    assert_eq!(w.state(&c3), "done");
    assert_ne!(w.state(&c2), "done");
    // The one check ran on a join that holds exactly the heads that then landed, and the branch
    // moved only to joins of that run.
    let ranges = w.ranges();
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    let last = ranges[0].split("..").nth(1).unwrap().to_string();
    assert!(
        w.is_ancestor(&h1, &last) && w.is_ancestor(&h3, &last),
        "{ranges:?}"
    );
    assert!(!w.is_ancestor(&h2, &w.integ()));
    assert_eq!(w.integ(), last);
}

impl World {
    /// A `git` that is the real one except that `commit-tree` of a join commit (`-p <cursor> -p
    /// <head>`) first runs `rewrite`, a shell fragment that may set `FIRST` and `SECOND` (the two
    /// parents) and `TREE`. It makes the join candidates the batch itself never makes.
    fn join_rewriter(&mut self, rewrite: &str) {
        let real = self.git_bin.to_str().unwrap().to_string();
        let text = format!(
            "#!/bin/sh\nREAL='{real}'\nif [ \"$4\" = commit-tree ] && [ \"$6\" = -p ] && [ \"$8\" = -p ]; then\n  TREE=\"$5\"; FIRST=\"$7\"; SECOND=\"$9\"; DIR=\"$3\"\n  {rewrite}\n  exec \"$REAL\" \"$1\" \"$2\" \"$3\" commit-tree \"$TREE\" -p \"$FIRST\" -p \"$SECOND\" \"${{10}}\" \"${{11}}\"\nfi\nexec \"$REAL\" \"$@\"\n"
        );
        self.git_bin = self.script("git-rewrite.sh", &text);
    }

    /// Two cards whose heads sit on the base, each with its PASS; the first head stands on the tip
    /// and lands as it is, the second is joined.
    fn two(&self) -> Vec<(String, String)> {
        (0..2)
            .map(|n| {
                let card = self.review_card(&format!("apps/{n}/"));
                let head = self.lane(&format!("notes/{n}.md"), "ok\n");
                self.pass(&card, &head);
                (card, head)
            })
            .collect()
    }
}

/// The reason a dropped head carries, by card name.
fn reason_of<'a>(r: &'a Value, card: &str) -> &'a str {
    r["dropped"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["card"] == card)
        .unwrap_or_else(|| panic!("{card} is not dropped: {r}"))["reason"]
        .as_str()
        .unwrap()
}

/// D-5 pinned through the command (audit N9): a join whose second parent is not the audited head
/// is refused by the landing, so the verdict of that head covers nothing else.
#[test]
fn refuse_a_join_whose_second_parent_is_not_the_audited_head() {
    let mut w = World::new();
    let cards = w.two();
    // The parents swapped: the audited head becomes the first parent of its own join.
    w.join_rewriter("T=\"$FIRST\"; FIRST=\"$SECOND\"; SECOND=\"$T\"");
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    let (c1, h1) = (&cards[0].0, &cards[0].1);
    let c2 = &cards[1].0;
    assert_eq!(names(&r["landed"]), vec![c1.clone()], "{r}");
    assert!(
        reason_of(&r, c2).contains("is not the second parent of a two-parent candidate"),
        "{r}"
    );
    assert_ne!(w.state(c2), "done");
    assert_eq!(&w.integ(), h1);
}

/// Audit N1: a join candidate lands only from the tip it was made on. A first parent that is
/// beyond the tip, with the same tree, carries a commit nobody landed.
#[test]
fn refuse_a_join_whose_first_parent_is_not_the_tip() {
    let mut w = World::new();
    let cards = w.two();
    w.join_rewriter(
        "FIRST=$(\"$REAL\" -C \"$DIR\" commit-tree \"$(\"$REAL\" -C \"$DIR\" rev-parse \"$FIRST^{tree}\")\" -p \"$FIRST\" -m beyond)",
    );
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    let (c1, h1) = (&cards[0].0, &cards[0].1);
    let c2 = &cards[1].0;
    assert_eq!(names(&r["landed"]), vec![c1.clone()], "{r}");
    assert!(reason_of(&r, c2).contains("not the integration tip"), "{r}");
    assert_ne!(w.state(c2), "done");
    assert_eq!(&w.integ(), h1);
}

/// Audit N5: a join commit is named for the SPEC, carries `Moai-Spec`, and names no card.
#[test]
fn a_join_commit_names_the_spec_and_no_card_number() {
    let w = World::new();
    let cards = w.three(None);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 3, "{r}");
    let log = git(
        &w.project,
        &["log", "--merges", "--format=%B%x1e", "refs/heads/integ"],
    );
    let messages: Vec<&str> = log
        .split('\x1e')
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .collect();
    assert_eq!(messages.len(), 2, "{log}");
    for m in messages {
        assert!(
            m.starts_with(&format!("merge(next-flow): {SPEC} into integ, head ")),
            "{m}"
        );
        assert!(m.contains(&format!("\nMoai-Spec: {SPEC}\n")), "{m}");
        // The SPEC id holds "C-2" inside "SPEC-2026…", so look for a card number outside it.
        let without_spec = m.replace(SPEC, "");
        assert!(
            !without_spec.contains("C-1")
                && !without_spec.contains("C-2")
                && !without_spec.contains("C-3"),
            "{m}"
        );
    }
}

/// The drop reason of a card with no SPEC that a batch does not take.
const FLOOR_JOIN: &str = "a SPEC approval is needed for its join";

/// SPEC-20261129-batch-lands-specless-heads AC-1 (REQ-1, REQ-3): heads of tier 0 and tier 1 whose
/// cards name no SPEC land with a SPEC head after one wide check, and their join commits are named
/// for the head alone.
#[test]
fn specless_tier_zero_and_one_heads_join_a_batch_and_name_their_head() {
    let w = World::new();
    let named = w.review_card("apps/0/");
    let docs = w.review_card_linked("apps/1/", None);
    let code = w.review_card_linked("apps/2/", None);
    let h_named = w.lane("notes/0.md", "ok\n");
    // A note is tier 0; any other file under `apps/` is tier 1.
    let h_docs = w.lane("notes/1.md", "ok\n");
    let h_code = w.lane("apps/2/code.txt", "ok\n");
    w.pass(&named, &h_named);
    w.pass(&docs, &h_docs);
    w.verdict_row(&code, &w.verdict(&h_code, "pass", 1));
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(
        &[(&named, &h_named), (&docs, &h_docs), (&code, &h_code)],
        &check,
    ));
    assert_eq!(
        names(&r["landed"]),
        vec![named.clone(), docs.clone(), code.clone()],
        "{r}"
    );
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    assert_eq!(r["checks_run"], 1, "{r}");
    assert_eq!(w.ranges().len(), 1, "{:?}", w.ranges());
    for (card, head) in [(&named, &h_named), (&docs, &h_docs), (&code, &h_code)] {
        assert_eq!(w.state(card), "done", "{card}");
        assert!(w.is_ancestor(head, &w.integ()), "{head}");
    }
    let key = moai_cli::trailers::worktree_key(&w.project).expect("a worktree key");
    for (i, head) in [(1, &h_docs), (2, &h_code)] {
        let candidate = r["landed"][i]["candidate"].as_str().unwrap();
        assert_ne!(candidate, head.as_str(), "the head is joined: {r}");
        let message = git(&w.project, &["log", "-1", "--format=%B", candidate]);
        assert_eq!(
            message.trim_end(),
            format!(
                "merge(next-flow): head {} into integ\n\n\
                 Moai-Session: {S_LEAD}:{key}\nMoai-Verified: none",
                &head[..12]
            )
        );
    }
}

/// Runs a batch of a SPEC head, the SPEC-less `card` with `head` and another SPEC head, and
/// asserts that only the SPEC-less one is dropped, with a reason that names every part in
/// `reason_parts`, while the other two land.
fn assert_specless_head_is_dropped(w: &World, card: &str, head: &str, reason_parts: &[&str]) {
    let first = w.review_card("apps/first/");
    let last = w.review_card("apps/last/");
    let h_first = w.lane("notes/first.md", "ok\n");
    let h_last = w.lane("notes/last.md", "ok\n");
    w.pass(&first, &h_first);
    w.pass(&last, &h_last);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(
        &[(&first, &h_first), (card, head), (&last, &h_last)],
        &check,
    ));
    assert_eq!(r["dropped"].as_array().map(Vec::len), Some(1), "{r}");
    let dropped = &r["dropped"][0];
    assert_eq!(dropped["card"], json!(card), "{r}");
    assert_eq!(dropped["head"], json!(head), "{r}");
    let reason = dropped["reason"].as_str().unwrap_or_default();
    for part in reason_parts {
        assert!(reason.contains(part), "{part:?} lacks in {reason}");
    }
    assert_eq!(
        names(&r["landed"]),
        vec![first.clone(), last.clone()],
        "{r}"
    );
    assert!(r["stopped"].is_null(), "{r}");
    assert_ne!(w.state(card), "done");
    assert_eq!(w.state(&first), "done");
    assert_eq!(w.state(&last), "done");
}

/// SPEC-20261129-batch-lands-specless-heads AC-2 (REQ-2): a SPEC-less head that changes a tier 2
/// floor path is dropped, though its verdict states tier 0.
#[test]
fn specless_head_that_changes_a_floor_path_is_dropped() {
    let w = World::new();
    let card = w.review_card_linked("apps/floor/", None);
    let head = w.lane("src/gate_fixture.rs", "ok\n");
    w.pass(&card, &head);
    assert_specless_head_is_dropped(
        &w,
        &card,
        &head,
        &[
            "the head changes tier 2 floor paths",
            "src/gate_fixture.rs",
            FLOOR_JOIN,
        ],
    );
}

/// SPEC-20261129-batch-lands-specless-heads AC-2 (REQ-2, D-3): one verdict record that states
/// tier 2 drops the card, even a FAIL on another head that a later tier 0 PASS follows.
#[test]
fn specless_head_of_a_card_a_verdict_judged_tier_two_is_dropped() {
    let w = World::new();
    let card = w.review_card_linked("apps/judged/", None);
    let older = w.lane("notes/older.md", "ok\n");
    let head = w.lane("notes/judged.md", "ok\n");
    w.verdict_row(&card, &w.verdict(&older, "fail", 2));
    w.pass(&card, &head);
    assert_specless_head_is_dropped(
        &w,
        &card,
        &head,
        &[
            "a verdict of the card states tier 2",
            "a SPEC-approved head",
        ],
    );
}

/// SPEC-20261129-batch-lands-specless-heads AC-2 (REQ-2): a `card.verdict` row that does not read
/// might state tier 2, so the card is dropped.
#[test]
fn specless_head_of_a_card_with_an_unreadable_verdict_row_is_dropped() {
    let w = World::new();
    let card = w.review_card_linked("apps/unread/", None);
    let head = w.lane("notes/unread.md", "ok\n");
    w.verdict_row(&card, &json!({"verdict": "pass"}));
    w.pass(&card, &head);
    assert_specless_head_is_dropped(
        &w,
        &card,
        &head,
        &["a verdict record of the card cannot be read"],
    );
}

/// SPEC-20261129-batch-lands-specless-heads AC-2 (REQ-2): a head whose changed paths cannot be
/// read (here no commit of the repository) is dropped as `no_spec`.
#[test]
fn specless_head_whose_floor_cannot_be_read_is_dropped() {
    let w = World::new();
    let card = w.review_card_linked("apps/gone/", None);
    let head = "0123456789abcdef0123456789abcdef01234567";
    w.pass(&card, head);
    assert_specless_head_is_dropped(
        &w,
        &card,
        head,
        &["the changed paths of the head cannot be read"],
    );
}

/// SPEC-20261129-batch-lands-specless-heads AC-2 (REQ-2): the paths a SPEC-less head changed cannot
/// be read from a tip that already holds it, so it is dropped, whether it changed a tier 2 floor
/// path or not; without the drop the batch closes the card without moving the branch.
#[test]
fn specless_head_the_tip_already_holds_is_dropped() {
    let w = World::new();
    let plain = w.review_card_linked("apps/plain/", None);
    let floor = w.review_card_linked("apps/floor/", None);
    let named = w.review_card("apps/named/");
    let h_plain = w.lane("notes/plain.md", "ok\n");
    let h_floor = put_on(
        &w.project,
        &h_plain,
        "src/gate_fixture.rs",
        "ok\n",
        &signed("the lane change", S_A),
    );
    let h_named = w.lane("notes/named.md", "ok\n");
    git(&w.project, &["update-ref", "refs/heads/integ", &h_floor]);
    w.pass(&plain, &h_plain);
    w.pass(&floor, &h_floor);
    w.pass(&named, &h_named);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(
        &[(&plain, &h_plain), (&floor, &h_floor), (&named, &h_named)],
        &check,
    ));
    assert_eq!(r["dropped"].as_array().map(Vec::len), Some(2), "{r}");
    for row in r["dropped"].as_array().expect("two drops") {
        assert_eq!(
            row["reason"].as_str().unwrap_or_default(),
            "no_spec: the integration tip already holds the head, so there is no change to judge",
            "{row}"
        );
    }
    assert_eq!(&r["dropped"][0]["card"], &json!(&plain), "{r}");
    assert_eq!(&r["dropped"][1]["card"], &json!(&floor), "{r}");
    assert_eq!(names(&r["landed"]), vec![named.clone()], "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    assert_ne!(w.state(&plain), "done");
    assert_ne!(w.state(&floor), "done");
    assert_eq!(w.state(&named), "done");
}

/// SPEC-20261213-land-queue-tip-only AC-3 (REQ-6): a head the tip already holds comes first and the
/// head after it still lands; the held head's older commit is not the parent the next head is
/// judged against (the refusal said "first parent … not the integration tip" for a head that joins
/// the tip itself).
#[test]
fn a_head_the_tip_holds_does_not_become_the_parent_of_the_next_head() {
    let w = World::new();
    let held = w.review_card("apps/held/");
    let moving = w.review_card("apps/moving/");
    let h_held = w.lane("notes/held.md", "ok\n");
    let h_moving = w.lane("notes/moving.md", "ok\n");
    // The tip is a commit past the held head, so the held head's own commit is not the tip.
    let past = put_on(
        &w.project,
        &h_held,
        "notes/after.md",
        "ok\n",
        &signed("past the held head", S_A),
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &past]);
    w.pass(&held, &h_held);
    w.pass(&moving, &h_moving);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&held, &h_held), (&moving, &h_moving)], &check));
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(names(&r["landed"]).contains(&moving), "{r}");
    assert!(w.is_ancestor(&h_moving, &w.integ()), "{r}");
    assert_eq!(w.state(&moving), "done");
}

/// SPEC-20261213-land-queue-tip-only AC-3 (REQ-6): the tip is a commit past the held head and the
/// held head comes last in the order; the check runs on the join of the head that moves the tip,
/// the range starts at the tip and ends at a merge of the tip and the moving head, never at the
/// older commit of the held head.
#[test]
fn a_head_the_tip_holds_never_ends_the_chain_the_check_runs_on() {
    let w = World::new();
    let held = w.review_card("apps/held/");
    let moving = w.review_card("apps/moving/");
    let h_held = w.lane("notes/held.md", "ok\n");
    let h_moving = w.lane("notes/moving.md", "ok\n");
    let past = put_on(
        &w.project,
        &h_held,
        "notes/after.md",
        "ok\n",
        &signed("past the held head", S_A),
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &past]);
    w.pass(&held, &h_held);
    w.pass(&moving, &h_moving);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&moving, &h_moving), (&held, &h_held)], &check));
    assert!(names(&r["landed"]).contains(&moving), "{r}");
    let ranges = w.ranges();
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    let (from, end) = ranges[0].split_once("..").expect("a two-dot range");
    assert_eq!(from, past, "the range starts at the tip: {ranges:?}");
    assert_ne!(
        end, h_held,
        "the range does not end at the held head: {ranges:?}"
    );
    assert_ne!(end, past, "the range does not end at the tip: {ranges:?}");
    // The end is the join of the moving head: its second parent is that head.
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{end}^2")]),
        h_moving,
        "{ranges:?}"
    );
}

/// SPEC-20261213-land-queue-tip-only AC-3 (REQ-7): a batch whose heads the tip already holds runs
/// no check and moves no ref; the call still answers 0.
#[test]
fn a_batch_of_heads_the_tip_holds_runs_no_check_and_moves_no_ref() {
    let w = World::new();
    let first = w.review_card("apps/first/");
    let second = w.review_card("apps/second/");
    let h_first = w.lane("notes/first.md", "ok\n");
    let h_second = put_on(
        &w.project,
        &h_first,
        "notes/second.md",
        "ok\n",
        &signed("the lane change", S_A),
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &h_second]);
    w.pass(&first, &h_first);
    w.pass(&second, &h_second);
    let check = w.script("check.sh", CHECK);
    let before = w.integ();
    let r = result(&w.batch(&[(&first, &h_first), (&second, &h_second)], &check));
    assert!(w.ranges().is_empty(), "{:?}", w.ranges());
    assert_eq!(w.integ(), before, "{r}");
    assert!(r["stopped"].is_null(), "{r}");
}

/// SPEC-20261213-land-queue-tip-only REQ-6: the triage probes of a failing check run on the end of
/// the chain that moves the tip too, so no probe range ends at a head the tip already holds.
#[test]
fn the_triage_probes_never_end_at_a_head_the_tip_holds() {
    let w = World::new();
    let cards = w.heads_adding(&["good", "bad", "held"]);
    let (good, _) = &cards[0];
    let (bad, _) = &cards[1];
    let (_, h_held) = &cards[2];
    let past = put_on(
        &w.project,
        h_held,
        "notes/after.md",
        "ok\n",
        &signed("past the held head", S_A),
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &past]);
    let check = w.script(
        "check.sh",
        &triage_check(
            "[ -e notes/bad.md ]",
            &failing_test("moai::card", "shared::the_bad_one", "boom"),
        ),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert!(names(&r["landed"]).contains(good), "{r}");
    assert_ne!(w.state(bad), "done", "{r}");
    let ranges = w.ranges();
    assert!(
        ranges.len() >= 2,
        "the check failed and the triage probed: {ranges:?}"
    );
    for range in &ranges {
        assert!(
            !range.ends_with(h_held.as_str()),
            "no run ends at the held head: {ranges:?}"
        );
    }
}

/// A commit with the tree of `tree_of` on `parents`; no ref moves.
fn commit_tree_of(w: &World, tree_of: &str, parents: &[&str], subject: &str) -> String {
    let tree = git(&w.project, &["rev-parse", &format!("{tree_of}^{{tree}}")]);
    let message = signed(subject, S_A);
    let mut args = vec!["commit-tree", tree.as_str()];
    for parent in parents {
        args.extend(["-p", parent]);
    }
    args.extend(["-m", message.as_str()]);
    git(&w.project, &args)
}

/// A commit that merges `side` into `ours` the way git does it cleanly; no ref moves.
fn clean_merge(w: &World, ours: &str, side: &str) -> String {
    let tree = git(&w.project, &["merge-tree", "--write-tree", ours, side]);
    let message = signed("the lane merge", S_A);
    git(
        &w.project,
        &[
            "commit-tree",
            tree.lines().next().unwrap(),
            "-p",
            ours,
            "-p",
            side,
            "-m",
            &message,
        ],
    )
}

/// SPEC-20261129-batch-lands-specless-heads AC-2 (REQ-2): a SPEC-less head that holds a floor
/// change of another head of the batch and takes it back changes a floor path, though the range
/// from the tip to it shows none. It is dropped in either order, whether it stands on the head of
/// the other card or on an earlier commit of it, and the other card's file lands.
#[test]
fn specless_head_that_undoes_a_floor_change_of_the_batch_is_dropped() {
    // The cases share nothing (each builds its own world in its own temporary HOME), so they
    // run side by side; every assertion stays inside its own case thread.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (on_the_head, specless_first) in
            [(true, false), (true, true), (false, false), (false, true)]
        {
            let label = format!("on_the_head={on_the_head} specless_first={specless_first}");
            handles.push((
                label.clone(),
                s.spawn(move || {
                    let mut problems = Vec::new();
                    let w = World::new();
                    let a = w.review_card("apps/a/");
                    let b = w.review_card_linked("apps/b/", None);
                    let other = w.review_card("apps/other/");
                    let floor = w.lane("src/gate_fixture.rs", "ok\n");
                    let h_a = put_on(
                        &w.project,
                        &floor,
                        "notes/a.md",
                        "ok\n",
                        &signed("the lane change", S_A),
                    );
                    let stood_on = if on_the_head { &h_a } else { &floor };
                    let undo = commit_tree_of(&w, &w.c0, &[stood_on], "take the floor change back");
                    let h_b = put_on(
                        &w.project,
                        &undo,
                        "notes/b.md",
                        "ok\n",
                        &signed("the lane change", S_A),
                    );
                    let h_other = w.lane("notes/other.md", "ok\n");
                    w.pass(&a, &h_a);
                    w.pass(&b, &h_b);
                    w.pass(&other, &h_other);
                    let check = w.script("check.sh", CHECK);
                    let mut pairs = vec![(a.as_str(), h_a.as_str()), (b.as_str(), h_b.as_str())];
                    if specless_first {
                        pairs.reverse();
                    }
                    pairs.push((other.as_str(), h_other.as_str()));
                    let r = result(&w.batch(&pairs, &check));
                    let reason = r["dropped"][0]["reason"].as_str().unwrap_or_default();
                    let dropped_ok = r["dropped"].as_array().map(Vec::len) == Some(1)
                        && r["dropped"][0]["card"] == json!(&b)
                        && reason.contains("changes tier 2 floor paths")
                        && reason.contains(FLOOR_JOIN);
                    let files = git(&w.project, &["ls-tree", "-r", "--name-only", &w.integ()]);
                    if !dropped_ok {
                        problems.push(format!("{label}: dropped {}", r["dropped"]));
                    }
                    if !files.lines().any(|f| f == "src/gate_fixture.rs") {
                        problems.push(format!("{label}: the floor file is not on the branch"));
                    }
                    if w.state(&b) == "done" {
                        problems.push(format!("{label}: the card with no SPEC was closed"));
                    }
                    if w.state(&a) != "done" || w.state(&other) != "done" {
                        problems.push(format!("{label}: a card with a SPEC did not land: {r}"));
                    }
                    assert!(problems.is_empty(), "{}", problems.join("\n"));
                }),
            ));
        }
        let mut failed = Vec::new();
        for (label, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{label}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing case(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// SPEC-20261129-batch-lands-specless-heads AC-1 (REQ-1): a SPEC-less head whose branch merged an
/// older tip cleanly still joins, though that tip brought a floor path in: the change is the
/// tip's, not the head's.
#[test]
fn specless_head_that_merged_an_older_tip_joins() {
    let w = World::new();
    let card = w.review_card_linked("apps/synced/", None);
    let named = w.review_card("apps/named/");
    let older = w.lane("src/gate_fixture.rs", "ok\n");
    let tip = put_on(
        &w.project,
        &older,
        "notes/tip.md",
        "ok\n",
        &signed("the lane change", S_A),
    );
    let own = w.lane("notes/own.md", "ok\n");
    let head = clean_merge(&w, &own, &older);
    git(&w.project, &["update-ref", "refs/heads/integ", &tip]);
    let h_named = w.lane("notes/named.md", "ok\n");
    w.pass(&card, &head);
    w.pass(&named, &h_named);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&card, &head), (&named, &h_named)], &check));
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(
        names(&r["landed"]),
        vec![card.clone(), named.clone()],
        "{r}"
    );
    assert_eq!(w.state(&card), "done");
}

/// SPEC-20261129-batch-lands-specless-heads AC-1 (REQ-1): a SPEC-less head whose branch resolved
/// a conflict outside the floor while it merged the tip changes no floor path, so it joins.
#[test]
fn specless_head_that_resolved_a_conflicting_merge_joins() {
    let w = World::new();
    let card = w.review_card_linked("apps/resolved/", None);
    let named = w.review_card("apps/named/");
    let tip = w.lane("notes/shared.md", "tip\n");
    let own = w.lane("notes/shared.md", "own\n");
    let both = put_on(&w.project, &tip, "notes/shared.md", "both\n", "the tree");
    let head = commit_tree_of(&w, &both, &[&own, &tip], "merge and resolve");
    git(&w.project, &["update-ref", "refs/heads/integ", &tip]);
    let h_named = w.lane("notes/named.md", "ok\n");
    w.pass(&card, &head);
    w.pass(&named, &h_named);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&card, &head), (&named, &h_named)], &check));
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(
        names(&r["landed"]),
        vec![card.clone(), named.clone()],
        "{r}"
    );
    assert_eq!(w.state(&card), "done");
}

/// SPEC-20261129-batch-lands-specless-heads AC-2 (REQ-2): what a merge changes against the clean
/// merge of its parents is its own change and counts: here one merge adds a floor path and a
/// second takes it back, and the SPEC-less head is dropped.
#[test]
fn specless_head_with_an_edited_merge_is_dropped() {
    let w = World::new();
    let card = w.review_card_linked("apps/merged/", None);
    let x = w.lane("notes/x.md", "ok\n");
    let y = w.lane("notes/y.md", "ok\n");
    let both = put_on(&w.project, &x, "notes/y.md", "ok\n", "the clean tree");
    let with_floor = put_on(
        &w.project,
        &both,
        "src/gate_fixture.rs",
        "ok\n",
        "the edited tree",
    );
    let added = commit_tree_of(&w, &with_floor, &[&x, &y], "merge and add");
    let head = commit_tree_of(&w, &both, &[&added, &y], "merge and take back");
    w.pass(&card, &head);
    assert_specless_head_is_dropped(
        &w,
        &card,
        &head,
        &["changes tier 2 floor paths", FLOOR_JOIN],
    );
}

/// SPEC-20261129-batch-lands-specless-heads REQ-4: a SPEC-less head with no verdict joins, and the
/// preflight refuses it as any other unaudited head; the rest is rechecked and lands.
#[test]
fn specless_head_with_no_verdict_is_refused_at_preflight_and_the_rest_land() {
    let w = World::new();
    let first = w.review_card("apps/first/");
    let card = w.review_card_linked("apps/unaudited/", None);
    let last = w.review_card("apps/last/");
    let h_first = w.lane("notes/first.md", "ok\n");
    let head = w.lane("notes/unaudited.md", "ok\n");
    let h_last = w.lane("notes/last.md", "ok\n");
    w.pass(&first, &h_first);
    w.pass(&last, &h_last);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(
        &[(&first, &h_first), (&card, &head), (&last, &h_last)],
        &check,
    ));
    assert_eq!(names(&r["dropped"]), vec![card.clone()], "{r}");
    assert!(
        r["dropped"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("land_refused: card land refused: no_pass"),
        "{r}"
    );
    assert_eq!(
        names(&r["landed"]),
        vec![first.clone(), last.clone()],
        "{r}"
    );
    assert!(r["stopped"].is_null(), "{r}");
    // The refused head leaves before the first check (SPEC-20261206-batch-landing-reuse REQ-1), so
    // the one check runs on the join of the two that land.
    assert_eq!(r["checks_run"], 1, "{r}");
    assert_ne!(w.state(&card), "done");
    assert!(!w.is_ancestor(&head, &w.integ()));
}

#[test]
fn refuse_a_call_that_is_not_two_to_eight_pairs_by_the_leader() {
    let w = World::new();
    let cards = w.three(None);
    let check = w.script("check.sh", CHECK);
    let before = w.integ();
    let one = w.batch(&pairs(&cards)[..1], &check);
    assert_eq!(
        one.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&one.stdout)
    );
    let repeated = w.batch(&[pairs(&cards)[0], pairs(&cards)[0]], &check);
    assert_eq!(repeated.status.code(), Some(1));
    let args = [
        "land-batch",
        &format!("{}={}", cards[0].0, cards[0].1),
        &format!("{}={}", cards[1].0, cards[1].1),
        "--by",
        "agent-1",
    ];
    let not_leader = w.card_with(Some(S_LEAD), &args, Some(&check));
    assert_eq!(not_leader.status.code(), Some(1));
    assert_eq!(w.integ(), before);
    assert!(w.ranges().is_empty());
}

/// SPEC-20261211-land-batch-eight-heads REQ-1, REQ-2: nine pairs are refused with the "2 to 8"
/// message and nothing runs or moves; eight pairs land, each head by its own landing.
#[test]
fn nine_pairs_are_refused_and_eight_pairs_land() {
    let w = World::new();
    let cards = w.many(9, None);
    let check = w.script("check.sh", CHECK);
    let before = w.integ();
    let nine = w.batch(&pairs(&cards), &check);
    assert_eq!(nine.status.code(), Some(1), "{}", said(&nine));
    assert!(said(&nine).contains("give 2 to 8"), "{}", said(&nine));
    assert_eq!(w.integ(), before);
    assert!(w.ranges().is_empty());
    let r = result(&w.batch(&pairs(&cards)[..8], &check));
    assert_eq!(names(&r["landed"]).len(), 8, "{r}");
    assert_eq!(w.state(&cards[8].0), "review");
}

fn said(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// SPEC revision 3, REQ-21 (audit N4): the call must come from the session of the live `leader`
/// entry of the lane registry; `--by leader` is a word any session can type.
#[test]
fn leader_only_the_registered_leader_session_lands() {
    let w = World::new();
    let cards = w.three(None);
    let check = w.script("check.sh", CHECK);
    let before = w.integ();
    // A lane session and a call with no session id: refused, nothing run, nothing moved.
    let lane = w.batch_from(Some(S_A), &pairs(&cards), &check);
    assert_eq!(lane.status.code(), Some(1), "{}", said(&lane));
    assert!(
        said(&lane).contains("not the session of the registered leader entry"),
        "{}",
        said(&lane)
    );
    let none = w.batch_from(None, &pairs(&cards), &check);
    assert_eq!(none.status.code(), Some(1), "{}", said(&none));
    assert!(said(&none).contains("no session id"), "{}", said(&none));
    assert_eq!(w.integ(), before);
    assert!(w.ranges().is_empty());
    // The registered leader session lands.
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 3, "{r}");
}

/// REQ-21: no entry and an entry that is no leader entry confirm nobody, whatever session calls;
/// a leader entry whose lease has ended is renewed by the batch of its own session
/// (SPEC-20261208-leader-lease-renew-same-session REQ-1).
#[test]
fn leader_no_entry_or_no_leader_mode_confirms_nothing_and_an_ended_lease_is_renewed() {
    // No entry at all.
    let w = World::bare(None, PROFILE);
    let cards = w.three(None);
    let check = w.script("check.sh", CHECK);
    let before = w.integ();
    let out = w.batch(&pairs(&cards), &check);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(
        said(&out).contains("no live leader entry"),
        "{}",
        said(&out)
    );
    assert_eq!(w.integ(), before, "no entry: the branch must not move");
    // The command the refusal names carries the project's own leader name, so typed as written it
    // is neither refused for the missing `--name` nor left with a placeholder.
    assert!(
        said(&out).contains("moai session-register . --name leader-")
            && said(&out).contains(" --mode leader` (`/moai leader`)")
            && !said(&out).contains("<name>"),
        "{}",
        said(&out)
    );
    // An entry of the same name with no leader mode.
    w.register_leader(S_LEAD, false);
    let out = w.batch(&pairs(&cards), &check);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(
        said(&out).contains("no live leader entry"),
        "{}",
        said(&out)
    );
    assert!(w.ranges().is_empty());
    assert_eq!(
        w.integ(),
        before,
        "no leader mode: the branch must not move"
    );

    // A leader entry whose lease ended.
    let w = World::new();
    let cards = w.three(None);
    let check = w.script("check.sh", CHECK);
    let before = w.integ();
    let file = w.leader_entry();
    let mut entry: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    entry["lease_until"] = json!(1);
    fs::write(&file, entry.to_string()).unwrap();
    // SPEC-20261208-leader-lease-renew-same-session REQ-1: the batch renews the ended lease of the
    // entry of its own session and goes on; the other leader gates keep refusing an ended lease.
    let out = w.batch(&pairs(&cards), &check);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert!(
        !said(&out).contains("no live leader entry"),
        "{}",
        said(&out)
    );
    let renewed: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert!(
        renewed["lease_until"].as_i64().is_some_and(|u| u > 1),
        "the entry carries a renewed lease: {renewed}"
    );
    assert_eq!(renewed["name"], entry["name"], "the same entry, renewed");
    assert_ne!(w.integ(), before, "the renewed leader lands the batch");
}

/// A check script that leaves the summary line a wide `check affected` of the join would leave:
/// `extra` goes between the counts and the result, `result` ends the line.
fn summary_script(extra: &str, result: &str) -> String {
    format!(
        "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\nH=$(\"$MOAI_GIT_BIN\" rev-parse HEAD | cut -c1-12)\nmkdir -p \"target/check-affected-$H\"\necho \"check-affected base=000000000000 head=$H targets=1{extra} result={result}\" > \"target/check-affected-$H/summary.txt\"\nexit 0\n"
    )
}

/// One scan every head of the fixture needs: each adds a note under `notes/`.
const SCAN_TABLE: &str = "{\"scans\": [{\"id\": \"notes-rule\", \"always\": true, \"tests\": [\"tests/notes.rs::notes_rule\"], \"checks\": [\"cargo test --offline --locked --test notes notes_rule\"], \"rules\": [\"tests/notes.rs\"], \"scope\": [{\"prefix\": \"notes/\", \"suffixes\": [\".md\"]}], \"rejects\": \"a note the rule refuses\"}]}";
const ENFORCE_PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\", \"land_verdict\": \"enforce\"}}";

/// A world in enforce mode whose scan table every head needs, with its leader registered.
fn enforcing() -> World {
    let w = World::bare(Some(SCAN_TABLE), ENFORCE_PROFILE);
    w.register_leader(S_LEAD, true);
    w
}

/// SPEC revision 4, REQ-20 (audit B1 of the follow-up): a batch whose check is another program
/// covers no scan, even when that program writes the line a full wide run would write: a
/// replaced check may write any line. The cover of this program's own wide run, to a landing in
/// enforce mode, is the next test; the unit tests of `batch.rs` pin its parts.
#[test]
fn scans_a_replaced_check_program_covers_no_scan_even_with_a_full_pass_summary() {
    let w = enforcing();
    let cards = w.three(None);
    let before = w.integ();
    let check = w.script("check.sh", &summary_script(" scans=listed:1", "PASS"));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(names(&r["dropped"]).len(), 3, "{r}");
    for (card, _) in &cards {
        assert!(reason_of(&r, card).contains("scans_missing"), "{r}");
    }
    assert_eq!(r["runs"][0]["scans_covered"], json!(false), "{r}");
    assert_eq!(w.integ(), before);
}

/// The words after `card` of a leader's `land-batch` of `cards`.
fn wide_args(cards: &[(String, String)]) -> Vec<String> {
    let mut args = vec!["land-batch".to_string()];
    args.extend(cards.iter().map(|(c, h)| format!("{c}={h}")));
    args.extend(["--by".to_string(), "leader".to_string()]);
    args
}

/// The time record of run `i` of a batch answer: beside its log, with the same stem.
fn record_path(r: &Value, i: usize) -> PathBuf {
    Path::new(r["runs"][i]["log"].as_str().unwrap()).with_extension("times.json")
}

/// The time record of run `i`, which holds exactly the two keys.
fn times_of(r: &Value, i: usize) -> Value {
    let path = record_path(r, i);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("no time record {}: {e}", path.display()));
    let times: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    let mut keys: Vec<&str> = times
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {text}"))
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["slot_wait_sec", "test_step_sec"], "{text}");
    times
}

/// The log of run `i` is the one summary line of a passing wide run and its newline.
fn assert_log_is_the_pass_line(r: &Value, i: usize) {
    let log = Path::new(r["runs"][i]["log"].as_str().unwrap());
    let text = fs::read_to_string(log).unwrap_or_else(|e| panic!("{}: {e}", log.display()));
    let line = text.trim();
    assert!(!line.contains('\n'), "{text:?}");
    assert_eq!(text, format!("{line}\n"));
    assert!(line.starts_with("check-affected base="), "{line}");
    assert!(line.ends_with("result=PASS"), "{line}");
}

/// SPEC-20261129-landing-check-times AC-2: a run that waits in the queue records the wait.
#[test]
fn times_a_queued_run_records_the_wait_for_the_slot() {
    let w = World::new();
    let cards = w.two();
    w.fake_cargo();
    let slots = w.slots(1);
    // The test holds the only slot until the batch is in the queue, and a while longer.
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(slots.join("slot-0"))
        .unwrap();
    held.try_lock().unwrap();
    let waiting = slots.join("waiting");
    let (queued, r) = std::thread::scope(|scope| {
        let holder = scope.spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(60);
            let queued = loop {
                if fs::read_dir(&waiting).is_ok_and(|mut d| d.next().is_some()) {
                    break true;
                }
                if Instant::now() >= deadline {
                    break false;
                }
                std::thread::sleep(Duration::from_millis(20));
            };
            if queued {
                std::thread::sleep(Duration::from_millis(1200));
            }
            drop(held);
            queued
        });
        let r = w.batch_wide(&cards);
        (holder.join().unwrap(), r)
    });
    assert!(queued, "the batch never queued for the slot: {r}");
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let times = times_of(&r, 0);
    assert!(
        times["slot_wait_sec"].as_u64().is_some_and(|s| s >= 1),
        "{times}"
    );
}

/// SPEC-20261129-landing-check-times AC-3: an inherited slot records a null wait.
#[test]
fn times_an_inherited_slot_records_no_slot_wait() {
    let w = World::new();
    let cards = w.two();
    w.fake_cargo();
    // The slot folder the batch resolves by itself, so its check finds the outer slot there.
    let slots = w.slots(2);
    let mut args: Vec<String> = ["heavy-slot-acquire", "--dir", slots.to_str().unwrap()]
        .iter()
        .chain(&[
            "--max",
            "2",
            "--name",
            "outer",
            "--",
            common::MOAI_BIN,
            "card",
        ])
        .map(|a| a.to_string())
        .collect();
    args.extend(wide_args(&cards));
    args.extend(["--project".to_string(), w.p.clone()]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut cmd: Command = w.home.command(&args);
    cmd.env("MOAI_GIT_BIN", &w.git_bin)
        .env("BATCH_LOG", w.log())
        .env(SESSION_VAR, S_LEAD)
        .stdin(Stdio::null());
    for (key, value) in w.extra_env.borrow().iter() {
        cmd.env(key, value);
    }
    let r = result(&cmd.output().expect("run moai"));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let times = times_of(&r, 0);
    assert_eq!(times["slot_wait_sec"], Value::Null, "{times}");
    assert!(times["test_step_sec"].is_u64(), "{times}");
}

/// SPEC-20261129-landing-check-times AC-4: a part the run did not reach is null, and every run of
/// a split batch has its own record. A failing `fmt` asks for the slot before the cheap steps
/// (REQ-7 of SPEC-20261125-check-affected-exit-code: a refused slot must start no cargo but the
/// cheap fmt, so the ask comes first) and records the measured wait — a bare run takes a free
/// slot at once (0) and a run under an outer heavy slot inherits that one, which is null. A
/// failing `clippy` holds the slot through the failed step and stops before the test step.
#[test]
fn times_a_run_that_stops_early_records_null_for_what_it_did_not_reach() {
    for (step, slot_held) in [("fmt", false), ("clippy", true)] {
        let w = World::new();
        let cards = w.two();
        w.fake_cargo();
        w.fake_cargo_doing(&format!("if [ \"$1\" = {step} ]; then exit 1; fi"));
        let r = w.batch_wide(&cards);
        assert!(r["landed"].as_array().unwrap().is_empty(), "{step}: {r}");
        let runs = r["runs"].as_array().unwrap().len();
        assert!(runs > 1, "{step}: the batch did not split: {r}");
        let mut records = BTreeSet::new();
        for i in 0..runs {
            let times = times_of(&r, i);
            if slot_held {
                // The batch takes its one slot before the first run and the later runs inherit
                // it (SPEC-20261206-batch-landing-reuse REQ-3): the first run records the
                // batch's wait, the others none.
                if i == 0 {
                    assert!(times["slot_wait_sec"].is_u64(), "{step} {i}: {times}");
                } else {
                    assert!(times["slot_wait_sec"].is_null(), "{step} {i}: {times}");
                }
            } else {
                // The slot the run asked for is either inherited from an outer heavy slot
                // (null) or taken at once by a bare run (0): both say the fmt step never
                // waited for the slot, which is the part this record is about.
                assert!(
                    times["slot_wait_sec"].is_null() || times["slot_wait_sec"].is_u64(),
                    "{step} {i}: {times}"
                );
            }
            assert_eq!(times["test_step_sec"], Value::Null, "{step} {i}: {times}");
            records.insert(record_path(&r, i));
        }
        assert_eq!(records.len(), runs, "{step}: {records:?}");
    }
}

/// SPEC-20261129-landing-check-times AC-5: a record that cannot be written changes nothing. A
/// folder sits where the record goes, under `target/land-batch/`, made by the first cargo step.
/// The private worktree the step runs in stands in the run's workshop folder
/// (SPEC-20261210-land-join-private-worktree REQ-1), so a folder built from the step's own
/// working folder no longer sits beside the record.
#[test]
fn times_a_record_that_cannot_be_written_changes_nothing() {
    let w = enforcing();
    let cards = w.two();
    w.fake_cargo();
    // @cc:careful the folder is made at the record's own path, never from the step's working
    // folder: the private worktree moved to the workshop, so a `pwd`-built sibling lands
    // in the workshop and blocks nothing.
    w.fake_cargo_doing(&format!(
        "if [ \"$1\" = fmt ]; then\n  H=$(\"$MOAI_GIT_BIN\" rev-parse HEAD | cut -c1-12)\n  \
         mkdir -p \"{}/target/land-batch/$H-1.times.json\"\nfi",
        w.p
    ));
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    assert_eq!(r["checks_run"], 1, "{r}");
    assert_eq!(r["runs"][0]["scans_covered"], json!(true), "{r}");
    for (card, head) in &cards {
        assert_eq!(w.state(card), "done", "{card}");
        assert!(w.is_ancestor(head, &w.integ()), "{head}");
    }
    assert!(record_path(&r, 0).is_dir(), "{r}");
    assert_log_is_the_pass_line(&r, 0);
}

/// SPEC revision 5, REQ-19, REQ-25 (audit R3 of the follow-up): the road of criterion 7 end to end,
/// with no check program: this program's own wide `check affected` runs in process on the last
/// join, its summary line is written by the real writer and recorded by the batch, read back as
/// the cover, and the three heads land in enforce mode with no scan receipt of their own. Only
/// the cargo steps are replaced (a fake `cargo` first on the PATH); the check is still
/// `check.is_none()`, so this is no "other program" of REQ-20.
#[test]
fn scans_the_wide_run_of_this_program_covers_the_scans_and_lands_every_head() {
    let w = enforcing();
    let cards = w.three(None);
    let calls = w.fake_cargo();
    // The test step takes at least a second, for the time record.
    w.fake_cargo_doing("if [ \"$1 $2\" = \"nextest run\" ]; then sleep 1; fi");
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 3, "{r}");
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    assert_eq!(r["checks_run"], 1, "{r}");
    assert_eq!(r["runs"][0]["scans_covered"], json!(true), "{r}");
    for (card, head) in &cards {
        assert_eq!(w.state(card), "done", "{card}");
        assert!(w.is_ancestor(head, &w.integ()), "{head}");
    }
    // The cargo steps ran once each, through the fake: one wide run, not one per head.
    let cargo = fs::read_to_string(&calls).unwrap_or_default();
    let count = |word: &str| cargo.lines().filter(|l| l.starts_with(word)).count();
    assert_eq!(count("cargo clippy"), 1, "{cargo}");
    assert_eq!(count("cargo fmt"), 1, "{cargo}");
    assert!(
        count("cargo nextest run") + count("cargo test") >= 1,
        "{cargo}"
    );
    // The line the run left is the one the real writer makes: a full run of the last join.
    let join = w.integ();
    let log = w
        .project
        .join("target/land-batch")
        .join(format!("{}-1.log", &join[..12]));
    let text = fs::read_to_string(&log).unwrap_or_else(|e| panic!("{}: {e}", log.display()));
    let line = text.trim();
    assert!(line.starts_with("check-affected base="), "{line}");
    assert!(line.contains(&format!("head={}", &join[..12])), "{line}");
    assert!(line.ends_with("result=PASS"), "{line}");
    assert!(!line.contains("selection="), "{line}");
    // SPEC-20261129-landing-check-times AC-1: the log stays that one line, and the two times of
    // the run stand beside it.
    assert_eq!(text, format!("{line}\n"));
    assert_log_is_the_pass_line(&r, 0);
    let times = times_of(&r, 0);
    assert!(times["slot_wait_sec"].is_u64(), "{times}");
    assert!(
        times["test_step_sec"].as_u64().is_some_and(|s| s >= 1),
        "{times}"
    );
}

/// REQ-20: a check that leaves no summary, a summary of a part run (`selection=card`) and a
/// failed summary cover no scan, so enforce mode refuses each head for the missing scan receipt.
#[test]
fn scans_a_check_without_a_full_pass_summary_covers_nothing() {
    // The cases share nothing (each builds its own enforce-mode world in its own temporary
    // HOME), so they run side by side; every assertion stays inside its own case thread.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (why, script) in [
            ("no summary", CHECK.to_string()),
            (
                "a card run",
                summary_script(" selection=card scans=listed:1", "PASS"),
            ),
            ("a failed run", summary_script(" scans=listed:1", "FAIL")),
        ] {
            handles.push((
                why,
                s.spawn(move || {
                    let w = enforcing();
                    let cards = w.three(None);
                    let before = w.integ();
                    let check = w.script("check.sh", &script);
                    let r = result(&w.batch(&pairs(&cards), &check));
                    assert!(r["landed"].as_array().unwrap().is_empty(), "{why}: {r}");
                    assert_eq!(names(&r["dropped"]).len(), 3, "{why}: {r}");
                    for (card, _) in &cards {
                        assert!(reason_of(&r, card).contains("scans_missing"), "{why}: {r}");
                    }
                    assert_eq!(w.integ(), before, "{why}");
                }),
            ));
        }
        let mut failed = Vec::new();
        for (why, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{why}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing case(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// REQ-22 (audit N6): the check program has no flag; the command line refuses `--check-cmd`.
#[test]
fn seam_the_check_program_has_no_flag() {
    let w = World::new();
    let help = w.run(None, &["card", "land-batch", "--help"]);
    assert!(
        !said(&help).contains("--check-cmd"),
        "the help still names the flag: {}",
        said(&help)
    );
    let cards = w.three(None);
    let check = w.script("check.sh", CHECK);
    let before = w.integ();
    let joined: Vec<String> = cards.iter().map(|(c, h)| format!("{c}={h}")).collect();
    let mut args = vec!["land-batch"];
    args.extend(joined.iter().map(String::as_str));
    args.extend(["--by", "leader", "--check-cmd", check.to_str().unwrap()]);
    let out = w.card(Some(S_LEAD), &args);
    assert!(!out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("--check-cmd"), "{}", said(&out));
    assert_eq!(w.integ(), before);
    assert!(w.ranges().is_empty());
}

/// REQ-23 (audit N7): a branch that moves after every passing check ends the batch at the cap
/// instead of looping, and lands nothing from those runs.
#[test]
fn tip_a_branch_that_keeps_moving_ends_the_batch_at_the_cap() {
    let w = World::new();
    let cards = w.three(None);
    let before = w.integ();
    let script = format!(
        "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\nG=\"$MOAI_GIT_BIN\"\nP='{}'\nCUR=$(\"$G\" -C \"$P\" rev-parse refs/heads/integ)\nTREE=$(\"$G\" -C \"$P\" rev-parse \"$CUR^{{tree}}\")\nNEW=$(\"$G\" -C \"$P\" -c user.name=fixture -c user.email=fixture@example.invalid commit-tree \"$TREE\" -p \"$CUR\" -m moved)\n\"$G\" -C \"$P\" update-ref refs/heads/integ \"$NEW\"\nexit 0\n",
        w.p
    );
    let check = w.script("moving.sh", &script);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(r["stopped"]["code"], "tip_kept_moving", "{r}");
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["not_run"].as_array().unwrap().len(), 3, "{r}");
    assert_eq!(r["checks_run"], 3, "{r}");
    assert_eq!(w.ranges().len(), 3, "{:?}", w.ranges());
    for (card, head) in &cards {
        assert_ne!(w.state(card), "done");
        assert!(!w.is_ancestor(head, &w.integ()));
    }
    assert_ne!(w.integ(), before);
}

/// SPEC-20261127-guard-repoint-followups AC-3 (REQ-3): the guard record names `integ` and the
/// profile names the existing branch `other`. `card land-batch` lands both audited heads on the
/// recorded branch as it did before, drops none, moves nothing else and carries
/// `guard_record_stale` once, at the top of its answer (not in each landed entry).
#[test]
fn guard_record_stale_batch_lands_both_heads_and_reports_the_record_once() {
    let w = World::new();
    git(&w.project, &["update-ref", "refs/heads/other", &w.c0]);
    let moai_dir = w.project.join(".git/moai");
    fs::create_dir_all(&moai_dir).unwrap();
    fs::write(moai_dir.join("integration-branch"), "refs/heads/integ\n").unwrap();
    *w.profile.borrow_mut() = String::from_utf8_lossy(PROFILE)
        .replace(
            "\"integration_branch\": \"integ\"",
            "\"integration_branch\": \"other\"",
        )
        .into_bytes();
    let cards = w.two();
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    // Everything the batch did before this SPEC.
    assert_eq!(
        names(&r["landed"]),
        cards.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        "{r}"
    );
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["not_run"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    for (card, head) in &cards {
        assert!(w.is_ancestor(head, &w.integ()), "{head}");
        assert_eq!(w.state(card), "done", "{card}");
    }
    assert_eq!(
        git(&w.project, &["rev-parse", "refs/heads/other"]),
        w.c0,
        "the profile's branch is not the one that moves"
    );
    assert_eq!(
        fs::read(moai_dir.join("integration-branch")).unwrap(),
        b"refs/heads/integ\n".to_vec(),
        "a landing never writes the record"
    );
    // The observation: one field, at the top, with the record and the profile's branch.
    let stale = &r["guard_record_stale"];
    assert!(stale.is_object(), "guard_record_stale is missing: {r}");
    assert_eq!(stale["record"], json!("integ"), "{r}");
    assert_eq!(stale["profile_branch"], json!("other"), "{r}");
    assert_eq!(stale["worktree"], json!("primary"), "{r}");
    assert_eq!(stale["would_refuse"], json!(true), "{r}");
    assert_eq!(stale["repoint"], json!("moai card guard-repoint"), "{r}");
    assert!(stale.get("note").is_none(), "{r}");
    assert_eq!(
        r.to_string().matches("\"guard_record_stale\"").count(),
        1,
        "the field appears once in the whole answer: {r}"
    );
}

mod floor_bases {
    //! SPEC-20261130-land-floor-merge-bases: the landing floor when one merge base does not show what
    //! the landing writes.
    //!
    //! The floor path is under `src/gate`, so a head that changes it is tier 2 and a PASS with no
    //! receipt cannot land it. Every commit is dated after the fixture's first commit, so the order
    //! git sorts merge bases by is the order each history states.

    use super::*;

    const FLOOR: &str = "src/gate_fixture.rs";

    /// The committer time, in seconds, the dated commits of a history start at: after `c0`.
    const BASE: u64 = 2_000_000_000;

    /// A commit with the tree of `tree_of` on `parents`, committed `step` seconds after [`BASE`]; no
    /// ref moves.
    fn commit_at(w: &World, tree_of: &str, parents: &[&str], step: u64) -> String {
        let tree = git(&w.project, &["rev-parse", &format!("{tree_of}^{{tree}}")]);
        let message = signed("the lane change", S_A);
        let date = format!("{} +0000", BASE + step);
        let mut cmd = common::git::command();
        cmd.arg("-C")
            .arg(&w.project)
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(["commit-tree", &tree, "-m", &message])
            .env("GIT_COMMITTER_DATE", &date)
            .env("GIT_AUTHOR_DATE", &date);
        for parent in parents {
            cmd.args(["-p", parent]);
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "git commit-tree");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A commit whose tree is the one of `parent` with `path` set to `content`.
    fn with_file(w: &World, parent: &str, path: &str, content: &str) -> String {
        let msg = signed("the lane change", S_A);
        put_on(&w.project, parent, path, content, &msg)
    }

    /// The commit a landing of `head` onto `tip` makes: their clean merge, tip first.
    fn join(w: &World, tip: &str, head: &str) -> String {
        let tree = git(&w.project, &["merge-tree", "--write-tree", tip, head]);
        let message = signed("join the head", S_LEAD);
        git(
            &w.project,
            &["commit-tree", &tree, "-p", tip, "-p", head, "-m", &message],
        )
    }

    fn set_integ(w: &World, tip: &str) {
        git(&w.project, &["update-ref", "refs/heads/integ", tip]);
    }

    /// A tier 0 PASS of `head` that cites no receipt: [`World::pass`] with the receipt taken out.
    fn pass_without_receipt(w: &World, card: &str, head: &str) {
        let mut payload = w.verdict(head, "pass", 0);
        payload["receipt"] = Value::Null;
        w.verdict_row(card, &payload);
    }

    fn file_on_integ(w: &World, path: &str) -> String {
        git(&w.project, &["show", &format!("{}:{path}", w.integ())])
    }

    /// `card land` of the join of `head` onto `tip` by the leader: the exit code and the answer.
    fn land(w: &World, card: &str, tip: &str, head: &str) -> (Option<i32>, String) {
        let candidate = join(w, tip, head);
        let out = w.card(
            Some(S_LEAD),
            &["land", card, "--head", &candidate, "--by", "leader"],
        );
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
        )
    }

    /// The merge bases of `tip` and `head`: there are two, and git names `named` first.
    fn assert_two_bases(w: &World, tip: &str, head: &str, named: &str) {
        let all = git(&w.project, &["merge-base", "--all", tip, head]);
        assert_eq!(all.lines().count(), 2, "two merge bases: {all}");
        assert_eq!(git(&w.project, &["merge-base", tip, head]), named);
    }

    /// A criss-cross history. `a` holds the floor file at `e`; `b1` changes an unrelated file; `b2`
    /// changes the floor file to `o`. The tip is the clean merge of `b2` and `b1` (floor file `o`);
    /// the head merges `b1` and `b2` and keeps `e`, so landing it takes the floor file back to `e`.
    /// With `hidden` git names `b1`, the base whose diff to the head does not show that.
    fn criss_cross(w: &World, hidden: bool) -> (String, String) {
        let a = commit_at(w, &with_file(w, &w.c0, FLOOR, "e\n"), &[&w.c0], 1);
        let other = with_file(w, &a, "notes/other.md", "x\n");
        let restored = with_file(w, &a, FLOOR, "o\n");
        let (at1, at2) = if hidden { (20, 10) } else { (10, 20) };
        let b1 = commit_at(w, &other, &[&a], at1);
        let b2 = commit_at(w, &restored, &[&a], at2);
        let merged = with_file(w, &restored, "notes/other.md", "x\n");
        let tip = commit_at(w, &merged, &[&b2, &b1], 30);
        let head = commit_at(w, &with_file(w, &merged, FLOOR, "e\n"), &[&b1, &b2], 40);
        set_integ(w, &tip);
        assert_two_bases(w, &tip, &head, if hidden { &b1 } else { &b2 });
        (tip, head)
    }

    /// A branch that goes on after an earlier head of it landed. `x` is the lane head, `t1` a tip
    /// commit that changes the floor file; the lane merges `t1` into `x`, the leader lands `x` onto
    /// `t1`, and the lane then adds one note. The head adds no floor change, yet it has two merge
    /// bases with the tip, `t1` and `x`. With `names_t1` git names `t1`.
    fn continuation(w: &World, names_t1: bool) -> (String, String) {
        let (at_t1, at_x) = if names_t1 { (20, 10) } else { (10, 20) };
        let t1 = commit_at(w, &with_file(w, &w.c0, FLOOR, "t\n"), &[&w.c0], at_t1);
        let x = commit_at(w, &with_file(w, &w.c0, "notes/x.md", "x\n"), &[&w.c0], at_x);
        let both = with_file(w, &t1, "notes/x.md", "x\n");
        let merged_tip = commit_at(w, &both, &[&x, &t1], 30);
        let tip = commit_at(w, &both, &[&t1, &x], 40);
        let more = with_file(w, &merged_tip, "notes/z.md", "z\n");
        let head = commit_at(w, &more, &[&merged_tip], 50);
        set_integ(w, &tip);
        assert_two_bases(w, &tip, &head, if names_t1 { &t1 } else { &x });
        (tip, head)
    }

    /// The tip renames a note to the floor path; the head edits the note under its old name. The
    /// merge follows the rename, so landing the head edits the floor file.
    fn renamed_to_floor(w: &World) -> (String, String) {
        const OLD: &str = "notes/plain.md";
        let lines = "1\n2\n3\n4\n5\n6\n";
        let a = commit_at(w, &with_file(w, &w.c0, OLD, lines), &[&w.c0], 1);
        let both = with_file(w, &a, FLOOR, lines);
        let index = w.project.join(".git/rename-fixture-index");
        let indexed = |args: &[&str]| -> String {
            let out = common::git::command()
                .arg("-C")
                .arg(&w.project)
                .args(args)
                .env("GIT_INDEX_FILE", &index)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        indexed(&["read-tree", &both]);
        indexed(&["update-index", "--force-remove", OLD]);
        let tree = indexed(&["write-tree"]);
        let msg = signed("rename the note", S_A);
        let renamed = git(&w.project, &["commit-tree", &tree, "-m", &msg]);
        let tip = commit_at(w, &renamed, &[&a], 10);
        let edited = with_file(w, &a, OLD, "1\n2\n3\n4\n5\nnew\n");
        let head = commit_at(w, &edited, &[&a], 20);
        set_integ(w, &tip);

        // The fixture's own fact: the merge writes the head's edit into the floor path.
        let candidate = join(w, &tip, &head);
        let written = git(&w.project, &["show", &format!("{candidate}:{FLOOR}")]);
        assert!(written.ends_with("new"), "rename followed: {written}");
        (tip, head)
    }

    /// A tier 0 PASS with no receipt does not land a head whose landing changes a floor file,
    /// whichever merge base git names first.
    #[test]
    fn card_land_refuses_a_floor_change_one_merge_base_hides() {
        // The cases share nothing (each builds its own world in its own temporary HOME), so
        // they run side by side; every assertion stays inside its own case thread.
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for hidden in [false, true] {
                handles.push((
                    format!("hidden={hidden}"),
                    s.spawn(move || {
                        let w = World::new();
                        let card = w.review_card("apps/two/");
                        let (tip, head) = criss_cross(&w, hidden);
                        pass_without_receipt(&w, &card, &head);
                        let (code, answer) = land(&w, &card, &tip, &head);
                        assert_ne!(code, Some(0), "hidden={hidden}: {answer}");
                        assert!(answer.contains("tier 2"), "hidden={hidden}: {answer}");
                        assert_eq!(w.integ(), tip, "hidden={hidden}");
                        assert_eq!(file_on_integ(&w, FLOOR), "o", "hidden={hidden}");
                        assert_eq!(w.state(&card), "review", "hidden={hidden}");
                    }),
                ));
            }
            let mut failed = Vec::new();
            for (name, h) in handles {
                if let Err(payload) = h.join() {
                    let detail = payload
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                        .unwrap_or_else(|| "a panic without a string payload".to_string());
                    failed.push(format!("{name}: {detail}"));
                }
            }
            assert!(
                failed.is_empty(),
                "{} failing case(s):\n{}",
                failed.len(),
                failed.join("\n")
            );
        });
    }

    /// `card land-batch` drops that head for the same reason and lands the other one.
    #[test]
    fn land_batch_drops_a_floor_change_one_merge_base_hides() {
        // The cases share nothing (each builds its own world in its own temporary HOME), so
        // they run side by side; every assertion stays inside its own case thread.
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for hidden in [false, true] {
                handles.push((
                    format!("hidden={hidden}"),
                    s.spawn(move || {
                        let w = World::new();
                        let card = w.review_card("apps/two/");
                        let named = w.review_card("apps/named/");
                        let (_tip, head) = criss_cross(&w, hidden);
                        let other = w.lane("notes/named.md", "ok\n");
                        pass_without_receipt(&w, &card, &head);
                        w.pass(&named, &other);
                        let check = w.script("check.sh", CHECK);
                        let r = result(&w.batch(&[(&card, &head), (&named, &other)], &check));
                        let dropped = r["dropped"].to_string();
                        assert!(dropped.contains(&card), "hidden={hidden}: {r}");
                        assert!(dropped.contains("tier 2"), "hidden={hidden}: {r}");
                        assert_eq!(file_on_integ(&w, FLOOR), "o", "hidden={hidden}");
                        assert_eq!(w.state(&card), "review", "hidden={hidden}");
                        assert_eq!(w.state(&named), "done", "hidden={hidden}: {r}");
                    }),
                ));
            }
            let mut failed = Vec::new();
            for (name, h) in handles {
                if let Err(payload) = h.join() {
                    let detail = payload
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                        .unwrap_or_else(|| "a panic without a string payload".to_string());
                    failed.push(format!("{name}: {detail}"));
                }
            }
            assert!(
                failed.is_empty(),
                "{} failing case(s):\n{}",
                failed.len(),
                failed.join("\n")
            );
        });
    }

    /// The same refusal when a rename on the tip carries the head's edit into a floor path.
    #[test]
    fn card_land_refuses_a_floor_change_a_tip_rename_carries() {
        let w = World::new();
        let card = w.review_card("apps/two/");
        let (tip, head) = renamed_to_floor(&w);
        pass_without_receipt(&w, &card, &head);
        let (code, answer) = land(&w, &card, &tip, &head);
        assert_ne!(code, Some(0), "{answer}");
        assert!(answer.contains("tier 2"), "{answer}");
        assert_eq!(w.integ(), tip);
        assert_eq!(w.state(&card), "review");
    }

    /// `card land-batch` drops that head for the same reason and lands the other one.
    /// SPEC-20261130-landing-floor-followups AC-5
    #[test]
    fn land_batch_drops_a_floor_change_a_tip_rename_carries() {
        let w = World::new();
        let card = w.review_card("apps/two/");
        let named = w.review_card("apps/named/");
        let (tip, head) = renamed_to_floor(&w);
        let other = w.lane("notes/named.md", "ok\n");
        pass_without_receipt(&w, &card, &head);
        w.pass(&named, &other);
        let check = w.script("check.sh", CHECK);
        let r = result(&w.batch(&[(&card, &head), (&named, &other)], &check));
        assert_eq!(names(&r["dropped"]), vec![card.clone()], "{r}");
        assert!(
            r["dropped"][0]["reason"].to_string().contains("tier 2"),
            "{r}"
        );
        assert_eq!(names(&r["landed"]), vec![named.clone()], "{r}");
        let on_tip = git(&w.project, &["show", &format!("{tip}:{FLOOR}")]);
        assert_eq!(file_on_integ(&w, FLOOR), on_tip, "{r}");
        assert_eq!(w.state(&card), "review", "{r}");
        assert_eq!(w.state(&named), "done", "{r}");
    }

    /// What a batch writes for a head is read from the commit it is joined onto, so a floor change of
    /// the head before it does not count for the next one.
    #[test]
    fn land_batch_does_not_judge_a_head_by_the_head_before_it() {
        let w = World::new();
        let gate = w.review_card("src/");
        let note = w.review_card("apps/named/");
        let floored = w.lane(FLOOR, "g\n");
        let noted = w.lane("notes/named.md", "ok\n");
        w.pass(&gate, &floored);
        pass_without_receipt(&w, &note, &noted);
        let check = w.script("check.sh", CHECK);
        let r = result(&w.batch(&[(&gate, &floored), (&note, &noted)], &check));
        assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
        assert_eq!(w.state(&gate), "done", "{r}");
        assert_eq!(w.state(&note), "done", "{r}");
    }

    /// A head that goes on after an earlier one landed has two merge bases and adds no floor change.
    /// What the floor answers for it depends on the base git names; both answers are recorded here.
    #[test]
    fn a_continuation_head_is_judged_by_the_merge_base_git_names() {
        // The cases share nothing (each builds its own world in its own temporary HOME), so
        // they run side by side; every assertion stays inside its own case thread.
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for names_t1 in [true, false] {
                handles.push((
                    format!("names_t1={names_t1}"),
                    s.spawn(move || {
                        let w = World::new();
                        let card = w.review_card("apps/two/");
                        let (tip, head) = continuation(&w, names_t1);
                        pass_without_receipt(&w, &card, &head);
                        let (code, answer) = land(&w, &card, &tip, &head);
                        if names_t1 {
                            assert_eq!(code, Some(0), "{answer}");
                            assert_eq!(w.state(&card), "done");
                            assert_eq!(file_on_integ(&w, "notes/z.md"), "z");
                        } else {
                            assert_ne!(code, Some(0), "{answer}");
                            assert!(answer.contains("tier 2"), "{answer}");
                            assert_eq!(w.integ(), tip);
                        }
                        assert_eq!(file_on_integ(&w, FLOOR), "t", "names_t1={names_t1}");
                    }),
                ));
            }
            let mut failed = Vec::new();
            for (name, h) in handles {
                if let Err(payload) = h.join() {
                    let detail = payload
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                        .unwrap_or_else(|| "a panic without a string payload".to_string());
                    failed.push(format!("{name}: {detail}"));
                }
            }
            assert!(
                failed.is_empty(),
                "{} failing case(s):\n{}",
                failed.len(),
                failed.join("\n")
            );
        });
    }
}

/// C-741's defect, through the batch path: every head lands through `card land`, and the head
/// here untracks `a.txt` while the project folder has the integration branch checked out. The
/// follow must leave the file on disk instead of deleting it.
#[test]
fn batch_landing_of_an_untracking_head_keeps_the_files_on_disk() {
    let w = World::new();
    // The integration branch checked out in the project folder, the shape of the real primary.
    git(&w.project, &["checkout", "-q", "integ"]);
    // The batch wants two to four pairs: one head untracks a.txt, the other is an ordinary lane
    // commit that adds a note.
    let untrack = w.review_card("apps/0/");
    let head_off = take_off(&w.project, &w.c0, "a.txt", &signed("the lane change", S_A));
    w.pass(&untrack, &head_off);
    let other = w.review_card("apps/1/");
    let head_on = w.lane("notes/1.md", "ok\n");
    w.pass(&other, &head_on);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(
        &[
            (untrack.as_str(), head_off.as_str()),
            (other.as_str(), head_on.as_str()),
        ],
        &check,
    ));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let on_disk = fs::read(w.project.join("a.txt")).unwrap();
    assert_eq!(on_disk, b"a\n", "the untracked file must stay on disk");
    assert_eq!(w.state(&untrack), "done", "{r}");
    assert_eq!(w.state(&other), "done", "{r}");
}

// ---- SPEC-20261206-batch-landing-reuse, slice 1: a lane's full PASS stands in for the check ------

impl World {
    /// Two cards stacked on the tip: the first head sits on the base, the second on the first, each
    /// with its PASS. Returns `(card, head)` for both.
    fn stack(&self) -> Vec<(String, String)> {
        let c1 = self.review_card("apps/1/");
        let h1 = self.lane("notes/1.md", "ok\n");
        self.pass(&c1, &h1);
        let c2 = self.review_card("apps/2/");
        let h2 = put_on(
            &self.project,
            &h1,
            "notes/2.md",
            "ok\n",
            &signed("the lane change", S_A),
        );
        self.pass(&c2, &h2);
        vec![(c1, h1), (c2, h2)]
    }

    /// Two cards whose heads are docs commits in a row above a code commit: the first head is one
    /// docs commit over the code, the second one more over the first. Each head's lane worktree
    /// holds the code commit's card-set line and the reused lines up to its own, each reused line
    /// with the runner row the command appends for it. `ran`: whether the code commit's line has a
    /// runner row, as a run that happened leaves it. `part`: the words that say which run it was.
    fn docs_over_code(&self, ran: bool, part: &str) -> Vec<(String, String)> {
        let first_card = self.review_card("docs/1/");
        let second_card = self.review_card("docs/2/");
        let code = self.lane("notes/1.md", "ok\n");
        let d1 = put_on(
            &self.project,
            &code,
            "docs/one.md",
            "1\n",
            &signed("the docs change", S_A),
        );
        let d2 = put_on(
            &self.project,
            &d1,
            "docs/two.md",
            "2\n",
            &signed("the docs change", S_A),
        );
        self.pass(&first_card, &d1);
        self.pass(&second_card, &d2);
        let code_line = format!(
            "check-affected base={} head={} targets=1 scans=none{part} \
             test-threads=4 diff_check=0 fmt=0 test=0 result=PASS",
            &self.c0[..12],
            &code[..12]
        );
        let first = line_for(&code_line, &code, &d1);
        let second = line_for(&first, &d1, &d2);
        let beside = |file: &Path, head: &str, line: &str| {
            let target = file.parent().unwrap().parent().unwrap();
            let dir = target.join(format!("check-affected-{}", &head[..12]));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("summary.txt"), format!("{line}\n")).unwrap();
            dir
        };
        let at_first = self.hand_made_receipt(&d1, &first);
        beside(&at_first, &code, &code_line);
        let at_second = self.hand_made_receipt(&d2, &second);
        let code_folder = beside(&at_second, &code, &code_line);
        beside(&at_second, &d1, &first);
        self.runner_row(&first, at_first.parent().unwrap());
        self.runner_row(&second, at_second.parent().unwrap());
        if ran {
            self.runner_row(&code_line, &code_folder);
        }
        self.full_set_record();
        vec![(first_card, d1), (second_card, d2)]
    }

    /// The summary line of a run of `head` on `base`, `extra` between the counts and the steps.
    fn summary(head: &str, base: &str, extra: &str) -> String {
        format!(
            "check-affected base={} head={} targets=2 scans=none{extra} test-threads=4 \
             diff_check=0 fmt=0 ledger=0 clippy=0 test=0 result=PASS",
            &base[..12],
            &head[..12]
        )
    }

    /// A worktree at `head` that holds `line` as its receipt, as a lane's worktree does after its
    /// READY check, and the ledger row the check runner appends beside the file. Returns the
    /// receipt file.
    fn receipt(&self, head: &str, line: &str) -> PathBuf {
        let file = self.hand_made_receipt(head, line);
        self.runner_row(line, file.parent().unwrap());
        file
    }

    /// The `check.run` row of the runner for the summary `line` written in the folder `out`.
    fn runner_row(&self, line: &str, out: &Path) {
        let answer =
            moai_cli::card::land::runner_row::record(&self.project, self.home.path(), out, line);
        assert_eq!(answer["written"], json!(true), "{answer}");
    }

    /// The same worktree and file as [`World::receipt`] with no row in the ledger: a file written
    /// by hand.
    fn hand_made_receipt(&self, head: &str, line: &str) -> PathBuf {
        let at = self.scripts.path().join(format!("lane-{}", &head[..12]));
        git(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                at.to_str().unwrap(),
                head,
            ],
        );
        let dir = at
            .join("target")
            .join(format!("check-affected-{}", &head[..12]));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("summary.txt");
        fs::write(&file, format!("{line}\n")).unwrap();
        file
    }

    /// Seeds the full-set record the batch's own full PASS writes (REQ-4), so the cadence counts
    /// the landings after it and the delta rule decides the next batch. The row's head names no
    /// real commit: the cadence reads only the row's kind and pick.
    fn full_set_record(&self) {
        let line = format!(
            "check-affected base={} head=bbbbbbbbbbbb targets=0 scans=none test-threads=4 \
             diff_check=0 fmt=0 test=0 result=PASS",
            &self.c0[..12]
        );
        let out = self.scripts.path().join("seeded-record");
        fs::create_dir_all(&out).unwrap();
        let answer = moai_cli::card::land::runner_row::record_full(
            &self.project,
            self.home.path(),
            &out,
            &line,
        );
        assert_eq!(answer["written"], json!(true), "{answer}");
    }

    /// How many `check.run` rows name a full-set run (`pick: "full"`).
    fn full_set_rows(&self) -> usize {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT COUNT(*) FROM event WHERE kind = 'check.run' \
                 AND json_extract(payload, '$.pick') = 'full'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap() as usize
    }

    /// The lines the fake cargo logged, one per cargo step it ran.
    fn cargo_calls(&self, log: &Path) -> Vec<String> {
        fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    /// Two stacked cards whose heads add Rust test targets: the first adds `tests/alpha.rs`, the
    /// second adds `tests/beta.rs` — or, with `same`, changes `tests/alpha.rs` again. Each head
    /// carries its PASS. Returns `(card, head)` for both.
    fn test_stack(&self, same: bool) -> Vec<(String, String)> {
        let c1 = self.review_card("apps/1/");
        let h1 = self.lane("tests/alpha.rs", "#[test] fn a() {}\n");
        self.pass(&c1, &h1);
        let c2 = self.review_card("apps/2/");
        let h2 = if same {
            put_on(
                &self.project,
                &h1,
                "tests/alpha.rs",
                "#[test] fn a() {}\n#[test] fn b() {}\n",
                &signed("the lane change", S_A),
            )
        } else {
            put_on(
                &self.project,
                &h1,
                "tests/beta.rs",
                "#[test] fn b() {}\n",
                &signed("the lane change", S_A),
            )
        };
        self.pass(&c2, &h2);
        vec![(c1, h1), (c2, h2)]
    }
}

/// REQ-15, SPEC-20261210-land-delta: two stacked heads, each with the full-run PASS receipt of
/// its lane on the commit before it, land with no check run — also in enforce mode, where the
/// receipts cover the scans. The full-set record is seeded first: with none in the ledger the
/// cadence runs the full set on the first batch (REQ-4), whatever the receipts cover.
#[test]
fn receipt_a_stack_with_full_run_receipts_lands_without_a_check() {
    let w = enforcing();
    let cards = w.stack();
    let c0 = w.c0.clone();
    w.full_set_record();
    let files = [
        w.receipt(&cards[0].1, &World::summary(&cards[0].1, &c0, "")),
        w.receipt(&cards[1].1, &World::summary(&cards[1].1, &cards[0].1, "")),
    ];
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(0), "{r}");
    assert!(w.ranges().is_empty(), "no check ran: {:?}", w.ranges());
    let used = r["receipts_used"].as_array().unwrap();
    assert_eq!(used.len(), 2, "{r}");
    assert!(r["receipts_refused"].as_array().unwrap().is_empty(), "{r}");
    for (i, file) in files.iter().enumerate() {
        assert_eq!(used[i]["card"], json!(cards[i].0), "{r}");
        assert_eq!(used[i]["head"], json!(cards[i].1), "{r}");
        // The temporary folder may be reached through a link (`/var` is `/private/var` on macOS).
        let named = fs::canonicalize(used[i]["receipt"].as_str().unwrap()).unwrap();
        assert_eq!(named, fs::canonicalize(file).unwrap(), "{r}");
    }
    assert_eq!(w.integ(), cards[1].1);
    assert_eq!(w.state(&cards[0].0), "done");
    assert_eq!(w.state(&cards[1].0), "done");
}

/// REQ-16: a receipt that is missing, a part run, another base or a run that stands on an earlier
/// result leaves the check to run as before; the heads still land on its PASS.
#[test]
fn receipt_a_receipt_that_does_not_qualify_leaves_the_check_to_run() {
    type Make = fn(&World, &[(String, String)]);
    let cases: [(&str, Make); 5] = [
        ("missing", |_, _| {}),
        ("part run", |w, c| {
            w.receipt(&c[0].1, &World::summary(&c[0].1, &w.c0, ""));
            w.receipt(
                &c[1].1,
                &World::summary(&c[1].1, &c[0].1, " selection=card card_rule=4"),
            );
        }),
        ("another base", |w, c| {
            w.receipt(&c[0].1, &World::summary(&c[0].1, &w.c0, ""));
            w.receipt(&c[1].1, &World::summary(&c[1].1, &w.c0, ""));
        }),
        ("rerun", |w, c| {
            w.receipt(
                &c[0].1,
                &World::summary(&c[0].1, &w.c0, " rerun_of=/x/check-affected-aaaaaaaaaaaa"),
            );
            w.receipt(&c[1].1, &World::summary(&c[1].1, &c[0].1, ""));
        }),
        ("only the first has one", |w, c| {
            w.receipt(&c[0].1, &World::summary(&c[0].1, &w.c0, ""));
        }),
    ];
    // The cases share nothing (each builds its own world in its own temporary HOME), so they
    // run side by side; every assertion stays inside its own case thread.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (name, make) in cases {
            handles.push((
                name,
                s.spawn(move || {
                    let w = World::new();
                    let cards = w.stack();
                    make(&w, &cards);
                    let check = w.script("check.sh", CHECK);
                    let r = result(&w.batch(&pairs(&cards), &check));
                    assert_eq!(names(&r["landed"]).len(), 2, "{name}: {r}");
                    assert_eq!(r["checks_run"], json!(1), "{name}: {r}");
                    assert!(
                        r["receipts_used"].as_array().unwrap().is_empty(),
                        "{name}: {r}"
                    );
                }),
            ));
        }
        let mut failed = Vec::new();
        for (name, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{name}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing case(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// REQ-16: a tip that is not the base of the first receipt leaves the check to run: the heads are
/// joined onto the moved tip, and a join has no receipt.
#[test]
fn receipt_a_moved_tip_leaves_the_check_to_run() {
    let w = World::new();
    let cards = w.stack();
    let c0 = w.c0.clone();
    w.receipt(&cards[0].1, &World::summary(&cards[0].1, &c0, ""));
    w.receipt(&cards[1].1, &World::summary(&cards[1].1, &cards[0].1, ""));
    // The integration branch moves before the batch: a commit of another change on the base.
    let moved = put_on(
        &w.project,
        &c0,
        "other.txt",
        "x\n",
        &signed("another change", S_AUD),
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &moved, &c0]);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert!(r["receipts_used"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
}

/// SPEC-20261206-batch-runner-row REQ-1: a full-run PASS file written by hand, with no row of the
/// check runner in the ledger, leaves the check to run and is named with the reason.
#[test]
fn receipt_a_hand_made_receipt_without_a_runner_row() {
    let w = World::new();
    let cards = w.stack();
    let c0 = w.c0.clone();
    w.hand_made_receipt(&cards[0].1, &World::summary(&cards[0].1, &c0, ""));
    w.hand_made_receipt(&cards[1].1, &World::summary(&cards[1].1, &cards[0].1, ""));
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert!(r["receipts_used"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(
        r["receipts_refused"],
        json!([{"card": cards[0].0, "head": cards[0].1, "why": "no_runner_row"}]),
        "{r}"
    );
}

/// SPEC-20261221-docs-only-receipt-reuse REQ-4: a docs head that stands on a line no run wrote is
/// no receipt, though the reused lines themselves have runner rows: the batch runs its check.
#[test]
fn receipt_a_docs_head_over_a_hand_made_line_runs_the_check() {
    let w = World::new();
    let cards = w.docs_over_code(false, CARD_PART);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(r["receipts_used"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
}

/// The same heads over a line a run wrote: every hop stands and the batch runs no check.
#[test]
fn receipt_a_docs_head_over_a_run_line_is_reused() {
    let w = World::new();
    let cards = w.docs_over_code(true, CARD_PART);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(!r["receipts_used"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["checks_run"], json!(0), "{r}");
}

/// REQ-6: reused lines that carry no `selection=` word are no full run of their head either, run
/// rows or not: the batch runs its check.
#[test]
fn receipt_a_docs_head_without_a_selection_word_runs_the_check() {
    let w = World::new();
    let cards = w.docs_over_code(true, "");
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(r["receipts_used"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
}

/// SPEC-20261206-batch-runner-row REQ-4: the runner's row holds the head and the base its line
/// names and the digest of the line; the same line written again adds no second row.
#[test]
fn receipt_the_runner_row_holds_the_head_the_base_and_the_digest() {
    let w = World::new();
    let cards = w.stack();
    let c0 = w.c0.clone();
    let line = World::summary(&cards[0].1, &c0, "");
    let file = w.receipt(&cards[0].1, &line);
    w.runner_row(&line, file.parent().unwrap());
    let l = ledger::open_read_only(w.home.path(), "demo").unwrap();
    let mut stmt = l
        .conn()
        .prepare("SELECT payload FROM event WHERE kind = 'check.run'")
        .unwrap();
    let rows: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row: Value = serde_json::from_str(&rows[0]).unwrap();
    assert_eq!(row["head"], json!(&cards[0].1[..12]), "{row}");
    assert_eq!(row["base"], json!(&c0[..12]), "{row}");
    assert_eq!(
        row["summary_digest"],
        json!(moai_cli::card::land::runner_row::line_digest(&line)),
        "{row}"
    );
}

/// SPEC-20261206-batch-runner-row REQ-4: the same line written again adds no second row, and a
/// different line of the same head (a later run) adds its own, so that the file of the later run is
/// confirmed beside the file of the earlier one.
#[test]
fn receipt_a_second_run_of_a_head_adds_its_own_row() {
    let w = World::new();
    let cards = w.stack();
    let c0 = w.c0.clone();
    let line = World::summary(&cards[0].1, &c0, "");
    let file = w.receipt(&cards[0].1, &line);
    let out = file.parent().unwrap();
    w.runner_row(&line, out);
    w.runner_row(&line, out);
    let later = line.replace("targets=2", "targets=3");
    w.runner_row(&later, out);
    let l = ledger::open_read_only(w.home.path(), "demo").unwrap();
    let rows: i64 = l
        .conn()
        .query_row(
            "SELECT count(*) FROM event WHERE kind = 'check.run'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(rows, 2, "one row per distinct line of the head");
    let head12 = &cards[0].1[..12];
    for text in [&line, &later] {
        assert_eq!(
            moai_cli::card::land::runner_row::confirms(&w.project, w.home.path(), head12, text),
            Ok(()),
            "{text}"
        );
    }
}

/// SPEC-20261206-batch-runner-row REQ-3: a file changed after its row was written is not reused:
/// the check runs and the answer names the head and `digest_differs`.
#[test]
fn receipt_a_file_that_differs_from_its_row() {
    let w = World::new();
    let cards = w.stack();
    let c0 = w.c0.clone();
    let first = w.receipt(&cards[0].1, &World::summary(&cards[0].1, &c0, ""));
    w.receipt(&cards[1].1, &World::summary(&cards[1].1, &cards[0].1, ""));
    // A count word still reads as a full run, so only the digest tells the file from its row.
    let text = fs::read_to_string(&first).unwrap();
    fs::write(&first, text.replace("targets=2", "targets=3")).unwrap();
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert!(r["receipts_used"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(
        r["receipts_refused"],
        json!([{"card": cards[0].0, "head": cards[0].1, "why": "digest_differs"}]),
        "{r}"
    );
}

/// REQ-14: the receipts stand in for the check only; a head with no verdict is not landed by them.
#[test]
fn receipt_a_head_with_no_verdict_is_not_landed_by_its_receipt() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let h1 = w.lane("notes/1.md", "ok\n");
    let c2 = w.review_card("apps/2/");
    let h2 = put_on(
        &w.project,
        &h1,
        "notes/2.md",
        "ok\n",
        &signed("the lane change", S_A),
    );
    // Only the second head has a verdict.
    w.pass(&c2, &h2);
    w.receipt(&h1, &World::summary(&h1, &w.c0, ""));
    w.receipt(&h2, &World::summary(&h2, &h1, ""));
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&c1, &h1), (&c2, &h2)], &check));
    // The landing's own refusal still drops the head with no verdict, receipt or not; the other
    // head's receipt names the first head as its base, which is no longer the commit before it,
    // so its check runs.
    assert_eq!(names(&r["dropped"]), vec![c1.clone()], "{r}");
    assert!(
        reason_of(&r, &c1).starts_with("land_refused: card land refused: no_pass"),
        "{r}"
    );
    assert_ne!(w.state(&c1), "done", "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert!(r["receipts_used"].as_array().unwrap().is_empty(), "{r}");
}

// ---- SPEC-20261206-batch-landing-reuse -----------------------------------------------------------

impl World {
    /// The repository ignores `target/` as the real one does, so a worktree that moves to the next
    /// join keeps its build folder.
    fn ignore_target(&self) {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(self.project.join(".git/info/exclude"))
            .unwrap();
        writeln!(file, "target/").unwrap();
    }

    /// `count` cards with a PASS whose heads each add `tests/card/t<n>.rs`; the heads listed in
    /// `bad` add a file that holds the word `bad`.
    pub(crate) fn test_heads(&self, count: usize, bad: &[usize]) -> Vec<(String, String)> {
        (0..count)
            .map(|n| {
                let card = self.review_card(&format!("apps/{n}/"));
                let content = if bad.contains(&n) { "bad\n" } else { "ok\n" };
                let head = self.lane(&format!("tests/card/t{n}.rs"), content);
                self.pass(&card, &head);
                (card, head)
            })
            .collect()
    }
}

/// A check script that fails where a `tests/card/*.rs` file holds `bad` and leaves the test log a
/// nextest run leaves: one `FAIL` line naming `test`, in the log folder of the run's join.
/// `test` may use `$M`, the module name of the file that holds `bad`.
fn failing_test_check(test: &str) -> String {
    format!(
        "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\nLAST=\"${{1#*..}}\"\nH=$(printf %s \"$LAST\" | cut -c1-12)\nF=$(grep -l bad tests/card/*.rs 2>/dev/null | head -1)\nif [ -n \"$F\" ]; then\n  M=$(basename \"$F\" .rs)\n  mkdir -p \"target/check-affected-$H\"\n  echo \"        FAIL [   0.1s] moai::card {test}\" > \"target/check-affected-$H/06-test.log\"\n  exit 3\nfi\nexit 0\n"
    )
}

/// The names the answer lists under `key`, with their reasons.
fn reasons(r: &Value, key: &str) -> Vec<(String, String)> {
    r[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["card"].as_str().unwrap().to_string(),
                e["reason"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

/// REQ-1: a head the landing would refuse is dropped before any check, and the check runs once on
/// the join of the others.
#[test]
fn early_a_head_without_a_verdict_leaves_before_the_first_check() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let c2 = w.review_card("apps/2/");
    let h1 = w.lane("notes/1.md", "ok\n");
    let h2 = w.lane("notes/2.md", "ok\n");
    // Only the second head has a verdict.
    w.pass(&c2, &h2);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&c1, &h1), (&c2, &h2)], &check));
    assert_eq!(names(&r["dropped"]), vec![c1.clone()], "{r}");
    assert!(
        reason_of(&r, &c1).starts_with("land_refused: card land refused: no_pass"),
        "{r}"
    );
    assert_eq!(names(&r["landed"]), vec![c2.clone()], "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    let ranges = w.ranges();
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    let last = ranges[0].split("..").nth(1).unwrap().to_string();
    assert!(
        !w.is_ancestor(&h1, &last),
        "no check ran on the refused head"
    );
}

/// REQ-2: a refusal that only the check can tell (the scans a PASS covers) still drops the head
/// after the check, as before; the early judgment assumes the scans and refuses nothing for them.
#[test]
fn early_a_refusal_only_the_check_can_tell_still_drops_the_head_after_the_check() {
    let w = enforcing();
    let cards = w.three(None);
    let check = w.script("check.sh", &summary_script(" scans=listed:1", "PASS"));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(names(&r["dropped"]).len(), 3, "{r}");
    assert!(r["checks_run"].as_u64().unwrap() >= 1, "{r}");
    for (card, _) in &cards {
        assert!(reason_of(&r, card).starts_with("land_refused"), "{r}");
    }
}

/// REQ-5, REQ-7: the second check runs in the folder of the first, with the build marker the first
/// left, on the join under test; no private worktree stays after the batch.
#[test]
fn reuse_the_second_check_runs_in_the_folder_of_the_first_and_nothing_stays() {
    let w = World::new();
    w.ignore_target();
    let cards = w.three(Some(1));
    let work_log = w.scripts.path().join("work.log");
    w.extra_env
        .borrow_mut()
        .push(("BATCH_WORK_LOG", work_log.clone().into_os_string()));
    let check = w.script(
        "check.sh",
        "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\nM=no; [ -e target/marker ] && M=yes\nS=no; [ -e stray.txt ] && S=yes\nHEAD=$(\"$MOAI_GIT_BIN\" rev-parse HEAD)\necho \"$(pwd) $M ${1#*..} $HEAD $S\" >> \"$BATCH_WORK_LOG\"\nmkdir -p target; touch target/marker stray.txt\nif [ -e notes/poison.md ]; then exit 3; fi\nexit 0\n",
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let text = fs::read_to_string(&work_log).unwrap();
    let rows: Vec<Vec<&str>> = text.lines().map(|l| l.split(' ').collect()).collect();
    assert!(rows.len() >= 2, "{text}");
    assert_eq!(rows[0][1], "no", "{text}");
    for row in &rows {
        assert_eq!(row[0], rows[0][0], "one folder for every check: {text}");
        assert_eq!(
            row[2], row[3],
            "the worktree is at the join under test: {text}"
        );
    }
    for row in &rows[1..] {
        assert_eq!(row[1], "yes", "the build folder carried over: {text}");
        // The untracked file the earlier check left is gone: the move cleans what is not ignored.
        assert_eq!(row[4], "no", "an untracked file carried over: {text}");
    }
    assert!(r.get("worktree_left").is_none(), "{r}");
    assert!(
        !Path::new(rows[0][0]).exists(),
        "the private worktree stays: {text}"
    );
    let listed = git(&w.project, &["worktree", "list"]);
    assert_eq!(listed.lines().count(), 1, "{listed}");
}

/// The folder `MOAI_BOUNDARY_TEST_WORLD` names in the one line a check wrote, as a path of the
/// project's own `target/` folder: the boundary suite of the hook refuses to build its fixture
/// world under a temporary root, and the private worktree of a landing check stands in one
/// (SPEC-20261211-land-workshop-boundary-world REQ-1).
fn assert_boundary_world_of_the_project(w: &World, line: &str) {
    let world = PathBuf::from(line.trim());
    assert_eq!(
        world.file_name().and_then(|n| n.to_str()),
        Some("land-boundary-world"),
        "{line}"
    );
    let target = world.parent().unwrap();
    assert_eq!(
        target.file_name().and_then(|n| n.to_str()),
        Some("target"),
        "{line}"
    );
    assert_eq!(
        fs::canonicalize(target.parent().unwrap()).unwrap(),
        fs::canonicalize(&w.project).unwrap(),
        "the world folder is not a folder of the project: {line}"
    );
}

/// SPEC-20261211-land-workshop-boundary-world REQ-1: a check program of a landing gets the
/// variable with a folder of the project's `target/`, one line per run.
#[test]
fn boundary_world_a_check_program_gets_a_folder_of_the_project() {
    let w = World::new();
    w.ignore_target();
    let cards = w.three(None);
    let seen = w.scripts.path().join("world.log");
    w.extra_env
        .borrow_mut()
        .push(("BATCH_WORLD_LOG", seen.clone().into_os_string()));
    let check = w.script(
        "check.sh",
        "#!/bin/sh\necho \"${MOAI_BOUNDARY_TEST_WORLD-unset}\" >> \"$BATCH_WORLD_LOG\"\nexit 0\n",
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 3, "{r}");
    let text = fs::read_to_string(&seen).unwrap();
    assert!(!text.is_empty(), "the check never ran: {r}");
    for line in text.lines() {
        assert_boundary_world_of_the_project(&w, line);
    }
}

/// REQ-1: the wide check this program runs itself (the road that failed on the boundary suite)
/// gives its cargo steps the variable too.
#[test]
fn boundary_world_the_wide_check_of_this_program_gets_it_too() {
    let w = World::new();
    let cards = w.two();
    w.fake_cargo();
    let seen = w.scripts.path().join("world.log");
    w.extra_env
        .borrow_mut()
        .push(("BATCH_WORLD_LOG", seen.clone().into_os_string()));
    w.fake_cargo_doing("echo \"${MOAI_BOUNDARY_TEST_WORLD-unset}\" >> \"$BATCH_WORLD_LOG\"");
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let text = fs::read_to_string(&seen).unwrap();
    assert!(!text.is_empty(), "no cargo step ran: {r}");
    for line in text.lines() {
        assert_boundary_world_of_the_project(&w, line);
    }
}

/// REQ-2: a value the caller already named is the one the check sees.
#[test]
fn boundary_world_a_value_the_caller_named_is_kept() {
    let w = World::new();
    w.ignore_target();
    let cards = w.two();
    let seen = w.scripts.path().join("world.log");
    {
        let mut env = w.extra_env.borrow_mut();
        env.push(("BATCH_WORLD_LOG", seen.clone().into_os_string()));
        env.push(("MOAI_BOUNDARY_TEST_WORLD", "/named/by/the/caller".into()));
    }
    let check = w.script(
        "check.sh",
        "#!/bin/sh\necho \"${MOAI_BOUNDARY_TEST_WORLD-unset}\" >> \"$BATCH_WORLD_LOG\"\nexit 0\n",
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let text = fs::read_to_string(&seen).unwrap();
    assert!(!text.is_empty(), "the check never ran: {r}");
    for line in text.lines() {
        assert_eq!(line, "/named/by/the/caller", "{text}");
    }
}

/// REQ-1 on the road of a single landing: `card land` runs the same checker.
#[test]
fn boundary_world_a_single_landing_check_gets_it_too() {
    let w = World::new();
    w.ignore_target();
    let cards = w.two();
    let seen = w.scripts.path().join("world.log");
    w.extra_env
        .borrow_mut()
        .push(("BATCH_WORLD_LOG", seen.clone().into_os_string()));
    let check = w.script(
        "check.sh",
        "#!/bin/sh\necho \"${MOAI_BOUNDARY_TEST_WORLD-unset}\" >> \"$BATCH_WORLD_LOG\"\nexit 0\n",
    );
    // The first card lands as it is (it stands on the tip); the tip has moved, so the second
    // card is joined onto it and the landing runs one check on the join.
    let (first, first_head) = &cards[0];
    let out = w.card(
        Some(S_LEAD),
        &["land", first, "--head", first_head, "--by", "leader"],
    );
    assert_eq!(result(&out)["state"], json!("done"));
    assert!(
        fs::read_to_string(&seen).unwrap_or_default().is_empty(),
        "the first landing ran a check"
    );
    // `card land` reads its own check program seam, `MOAI_TEST_LAND_CHECK`.
    w.extra_env
        .borrow_mut()
        .push(("MOAI_TEST_LAND_CHECK", check.clone().into_os_string()));
    let (card, head) = &cards[1];
    let out = w.card(
        Some(S_LEAD),
        &["land", card, "--head", head, "--by", "leader"],
    );
    let r = result(&out);
    assert_eq!(r["state"], json!("done"), "{r}");
    let text = fs::read_to_string(&seen).unwrap_or_default();
    assert!(!text.is_empty(), "the landing ran no check: {r}");
    for line in text.lines() {
        assert_boundary_world_of_the_project(&w, line);
    }
}

/// REQ-1 and REQ-2 hold for the world a check program can build under a project that lies under
/// a temporary root: the folder is created by the program that reads it, and the checker makes
/// none.
#[test]
fn boundary_world_the_checker_makes_no_folder_of_its_own() {
    let w = World::new();
    w.ignore_target();
    let cards = w.two();
    let check = w.script("check.sh", "#!/bin/sh\nexit 0\n");
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(
        !w.project
            .join("target")
            .join("land-boundary-world")
            .exists(),
        "the checker made the world folder"
    );
}

/// REQ-1 and REQ-3: with a wide run of this program, the batch takes one slot and the second
/// check inherits it; the first run records the batch's wait, the second none.
#[test]
fn slot_a_second_check_inherits_the_slot_the_batch_took() {
    let w = World::new();
    let cards = w.three(Some(1));
    w.fake_cargo();
    w.fake_cargo_doing("if [ -e notes/poison.md ]; then exit 1; fi");
    w.slots(2);
    let r = w.batch_wide(&cards);
    assert!(r["runs"].as_array().unwrap().len() >= 2, "{r}");
    let first = times_of(&r, 0);
    assert!(first["slot_wait_sec"].as_u64().is_some(), "{first}");
    let second = times_of(&r, 1);
    assert!(second["slot_wait_sec"].is_null(), "{second}");
}

/// REQ-4: a slot that is refused stops the batch with `check_not_started`; nothing lands.
#[test]
fn slot_a_refused_slot_stops_the_batch_and_lands_nothing() {
    let w = World::new();
    let cards = w.two();
    w.fake_cargo();
    let slots = w.slots(2);
    fs::write(
        slots.join(moai_cli::heavy_slot::LIMITS_FILE),
        "{\"bogus\": 1}",
    )
    .unwrap();
    let before = w.integ();
    let r = w.batch_wide(&cards);
    assert_eq!(r["stopped"]["code"], json!("check_not_started"), "{r}");
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(w.integ(), before);
}

/// SPEC-20261208-heavy-slot-disk-floor-default REQ-3: the wide check of a batch takes its disk
/// floor from `limits.json` of the slot folder (50 GB without a file), like `check affected` does
/// without `--min-free-gb`; the batch used to fix 50 and ignore the file.
#[test]
fn the_wide_check_floor_follows_limits_json() {
    // The cases share nothing (each builds its own world in its own temporary HOME), so they
    // run side by side; every assertion stays inside its own case thread.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        // (floor the file names, free disk in GB, whether the check starts)
        for (file_floor, free_gb, starts) in [
            (Some(0), 41, true),
            (Some(45), 46, true),
            (Some(45), 41, false),
            (None, 49, false),
            (None, 50, true),
        ] {
            handles.push((
                format!("file {file_floor:?}, free {free_gb} GB"),
                s.spawn(move || {
                    let w = World::new();
                    let cards = w.two();
                    w.fake_cargo();
                    let slots = w.slots(2);
                    let file = slots.join(moai_cli::heavy_slot::LIMITS_FILE);
                    match file_floor {
            Some(floor) => fs::write(
                &file,
                json!({
                    "max": 2, "min_free_gb": floor, "max_swap_pct": 100, "min_mem_free_pct": 0,
                })
                .to_string(),
            )
            .unwrap(),
            None => fs::remove_file(&file).unwrap(),
        }
                    w.extra_env.borrow_mut().push((
                        "MOAI_TEST_MACHINE",
                        format!("free_gb={free_gb},swap_pct=0").into(),
                    ));
                    let r = w.batch_wide(&cards);
                    let said = format!("file {file_floor:?}, free {free_gb} GB: {r}");
                    let refused = r["stopped"]["code"] == json!("check_not_started");
                    assert_eq!(!refused, starts, "{said}");
                    if starts {
                        assert!(!r["runs"].as_array().unwrap().is_empty(), "{said}");
                    } else {
                        assert!(r["landed"].as_array().unwrap().is_empty(), "{said}");
                    }
                }),
            ));
        }
        let mut failed = Vec::new();
        for (name, h) in handles {
            if let Err(payload) = h.join() {
                let detail = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic without a string payload".to_string());
                failed.push(format!("{name}: {detail}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} failing case(s):\n{}",
            failed.len(),
            failed.join("\n")
        );
    });
}

/// REQ-9: the log folder of a failed check stays under the primary `target/land-batch/` after the
/// batch ended, and the answer names it.
#[test]
fn logs_a_failed_check_keeps_its_log_folder_after_the_batch() {
    let w = World::new();
    w.ignore_target();
    let cards = w.test_heads(2, &[1]);
    let check = w.script("check.sh", &failing_test_check("nowhere::case"));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["landed"]), vec![cards[0].0.clone()], "{r}");
    let failed: Vec<&Value> = r["runs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|run| run["exit"] != json!(0))
        .collect();
    assert!(!failed.is_empty(), "{r}");
    let base = w.project.join("target").join("land-batch");
    for run in failed {
        let kept = PathBuf::from(run["logs"].as_str().unwrap_or_else(|| panic!("{run}")));
        assert!(kept.starts_with(&base), "{}", kept.display());
        let log = fs::read_to_string(kept.join("06-test.log")).unwrap();
        assert!(log.contains("FAIL ["), "{log}");
    }
}

/// REQ-10: a check that leaves no log folder says so in the answer, and the set is halved.
#[test]
fn logs_a_check_that_leaves_no_log_folder_says_so() {
    let w = World::new();
    let cards = w.three(Some(1));
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&pairs(&cards), &check));
    let run = &r["runs"][0];
    assert_eq!(run["exit"], json!(3), "{r}");
    assert!(run["logs"].is_null(), "{r}");
    assert_eq!(run["logs_note"], json!("the run left no log folder"), "{r}");
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
}

/// REQ-10 and REQ-8: a log folder that cannot be moved is told, the set is halved as before, and a
/// worktree that cannot be removed is named in the answer. The private worktree stands in the
/// run's workshop folder, under the project's `target/land-workshop/` when the root holds no
/// `node_modules` (SPEC-20261214-land-check-environment REQ-1), so that is where the stuck one is
/// named.
#[test]
fn logs_a_folder_that_cannot_be_moved_is_told_and_a_stuck_worktree_is_named() {
    let w = World::new();
    w.ignore_target();
    let cards = w.test_heads(2, &[1]);
    // The check makes the build folder of the worktree read-only before it fails, so the log
    // folder in it cannot be moved out and the worktree cannot be removed at the end; the folder
    // where the batch writes its own logs stays writable.
    let check = w.script(
        "check.sh",
        &failing_test_check("$M::case").replace("exit 3", "chmod 555 target\n  exit 3"),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    let base = w.project.join("target").join("land-batch");
    let left = r["worktree_left"].as_str().unwrap_or_else(|| panic!("{r}"));
    // Let the fixture be deleted again, and take the stuck worktree and its workshop folder
    // down here: the batch's own cleanup is gone with the run, and nothing else will remove it.
    fs::set_permissions(
        Path::new(left).join("target"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let _ = fs::remove_dir_all(Path::new(left).parent().unwrap());
    let run = &r["runs"][0];
    assert_eq!(run["exit"], json!(3), "{r}");
    assert!(run["logs"].is_null(), "{r}");
    assert!(
        run["logs_note"]
            .as_str()
            .unwrap()
            .contains("cannot be moved"),
        "{r}"
    );
    // No estimate without the log: the set was halved, as before.
    assert!(r["runs"].as_array().unwrap().len() >= 2, "{r}");
    // @cc:proves the worktree that could not be removed is this run's own private worktree, the
    // workshop folder `<join12>-1` of the run, under the project's `target/land-workshop/` and
    // outside its `target/land-batch/`.
    let range = run["range"].as_str().unwrap_or_else(|| panic!("{run}"));
    let join12 = range.split("..").nth(1).unwrap().get(..12).unwrap();
    let path = Path::new(left);
    assert_eq!(
        path.file_name().unwrap().to_string_lossy(),
        format!("{join12}-1"),
        "{left}"
    );
    let workshop = path.parent().unwrap().to_string_lossy();
    assert!(workshop.contains("moai-land-workshop-"), "{left}");
    assert!(
        path.starts_with(w.project.join("target").join("land-workshop")),
        "{left}"
    );
    assert!(!path.starts_with(&base), "{left}");
}

/// REQ-11, REQ-13: with four heads and one bad head whose test file the failing log names, the
/// batch runs two checks, lands the other three and drops the bad head with the test and the file.
#[test]
fn suspect_one_bad_head_of_four_costs_two_checks_and_is_named() {
    let w = World::new();
    w.ignore_target();
    let cards = w.test_heads(4, &[1]);
    let check = w.script("check.sh", &failing_test_check("$M::case"));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone(), cards[3].0.clone()],
        "{r}"
    );
    assert_eq!(r["checks_run"], json!(2), "{r}");
    let dropped = reasons(&r, "dropped");
    assert_eq!(dropped.len(), 1, "{r}");
    assert_eq!(dropped[0].0, cards[1].0, "{r}");
    assert!(dropped[0].1.starts_with("suspect_check_failed"), "{r}");
    assert!(dropped[0].1.contains("t1::case"), "{r}");
    assert!(dropped[0].1.contains("tests/card/t1.rs"), "{r}");
    assert_ne!(w.state(&cards[1].0), "done");
    assert!(!w.is_ancestor(&cards[1].1, &w.integ()));
}

/// REQ-12: a log whose failing test belongs to no file is no estimate: the set is halved as before.
#[test]
fn suspect_a_log_that_names_no_file_halves_the_set_as_before() {
    let w = World::new();
    w.ignore_target();
    let cards = w.test_heads(3, &[1]);
    let check = w.script("check.sh", &failing_test_check("nowhere::case"));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    assert!(
        reasons(&r, "dropped")[0].1.starts_with("check_failed"),
        "{r}"
    );
    assert_eq!(w.ranges().len(), 6, "the same runs as the halving of today");
}

/// REQ-12: two bad heads: the set without the first suspect fails again, so the suspect goes back
/// and the set is halved; every head ends landed or dropped by what a check showed.
#[test]
fn suspect_a_set_without_the_suspect_that_fails_again_puts_it_back() {
    let w = World::new();
    w.ignore_target();
    let cards = w.test_heads(4, &[1, 3]);
    let check = w.script("check.sh", &failing_test_check("$M::case"));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    let mut dropped = names(&r["dropped"]);
    dropped.sort();
    let mut bad = vec![cards[1].0.clone(), cards[3].0.clone()];
    bad.sort();
    assert_eq!(dropped, bad, "{r}");
    for head in [&cards[1].1, &cards[3].1] {
        assert!(!w.is_ancestor(head, &w.integ()));
    }
}

// ---- SPEC-20261213-landing-pipeline-waste: a dropped head is recorded gate_red -------------------

/// SPEC-20261213-landing-pipeline-waste AC-4 (REQ-1, REQ-8): a head the triage drops is recorded
/// with the card, the full head, the failing test and the reason, no other card is; and a
/// `land-batch` named by hand judges that head again and can land it.
#[test]
fn a_head_the_triage_drops_is_recorded_gate_red() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "bad", "c"]);
    // A machine failure shows on the whole join too: it is no test of any head.
    let body = format!(
        "{} if [ -e notes/a.md ] && [ -e notes/c.md ]; then {} fi;",
        failing_test("moai::card", "shared::the_bad_one", "boom"),
        failing_test(
            "moai::audit_prep_cli",
            "a_build",
            "free disk under the floor"
        ),
    );
    let check = w.script("check.sh", &triage_check("[ -e notes/bad.md ]", &body));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    assert!(r.get("gate_red_unrecorded").is_none(), "{r}");

    let rows = w.gate_red_rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (card, row) = &rows[0];
    assert_eq!(card, &cards[1].0);
    assert_eq!(row["card"], json!(cards[1].0), "{row}");
    assert_eq!(row["head"], json!(cards[1].1), "{row}");
    assert_eq!(
        row["tests"],
        json!(["moai::card shared::the_bad_one"]),
        "{row}"
    );
    assert_eq!(row["reason"], r["dropped"][0]["reason"], "{row}");

    // By hand the same head is judged again: with a check that passes it lands.
    let partner = w.review_card("apps/p/");
    let partner_head = w.lane("notes/p.md", "ok\n");
    w.pass(&partner, &partner_head);
    let passing = w.script("passing.sh", CHECK);
    let again = result(&w.batch(
        &[(&cards[1].0, &cards[1].1), (&partner, &partner_head)],
        &passing,
    ));
    assert_eq!(
        names(&again["landed"]),
        vec![cards[1].0.clone(), partner.clone()],
        "{again}"
    );
    assert_eq!(w.state(&cards[1].0), "done");
}

/// SPEC-20261213-landing-pipeline-waste REQ-1: the other two drops of a failed join check are
/// recorded too, the one-head suspect's and the later head of a failing pair's.
#[test]
fn a_suspect_and_a_pair_drop_are_recorded_gate_red() {
    let w = World::new();
    w.ignore_target();
    let cards = w.test_heads(4, &[1]);
    let check = w.script("check.sh", &failing_test_check("$M::case"));
    let r = result(&w.batch(&pairs(&cards), &check));
    assert!(
        reasons(&r, "dropped")[0]
            .1
            .starts_with("suspect_check_failed"),
        "{r}"
    );
    let rows = w.gate_red_rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, cards[1].0);
    assert_eq!(rows[0].1["head"], json!(cards[1].1), "{rows:?}");
    assert_eq!(
        rows[0].1["tests"],
        json!(["moai::card t1::case"]),
        "{rows:?}"
    );

    let w = World::new();
    let cards = w.heads_adding(&["a", "b", "c", "d"]);
    let check = w.script(
        "check.sh",
        &triage_check(
            "[ -e notes/a.md ] && [ -e notes/c.md ]",
            &failing_test("moai::card", "shared::together", "boom"),
        ),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert!(
        reasons(&r, "dropped")[0]
            .1
            .starts_with("check_failed_together"),
        "{r}"
    );
    let rows = w.gate_red_rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, cards[2].0);
    assert_eq!(
        rows[0].1["tests"],
        json!(["moai::card shared::together"]),
        "{rows:?}"
    );
}

/// SPEC-20261213-landing-pipeline-waste AC-5 (REQ-3): a test that every probed head fails alone
/// is no head's own: it stays out of the records, and a head with nothing else is not recorded.
/// SPEC-20261214-land-gate-precompile REQ-12: it also stays out of the reasons, and a head with
/// nothing else is no longer dropped for it.
#[test]
fn a_test_every_head_fails_alone_records_no_gate_red() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "bad", "c"]);
    let body = format!(
        "{} if [ -e notes/bad.md ]; then {} fi;",
        failing_test("moai::card", "shared::everywhere", "boom"),
        failing_test("moai::card", "shared::only_bad", "boom"),
    );
    let check = w.script("check.sh", &triage_check("true", &body));
    let r = result(&w.batch(&pairs(&cards), &check));
    let dropped = reasons(&r, "dropped");
    assert_eq!(dropped.len(), 1, "{r}");
    assert!(
        dropped
            .iter()
            .all(|(_, why)| why.starts_with("check_failed_alone") && !why.contains("everywhere")),
        "{r}"
    );
    let rows = w.gate_red_rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, cards[1].0);
    assert_eq!(
        rows[0].1["tests"],
        json!(["moai::card shared::only_bad"]),
        "{rows:?}"
    );
}

/// SPEC-20261213-landing-pipeline-waste REQ-4: a ledger that refuses the row changes nothing the
/// batch did; the answer names the head whose record is missing and why.
#[test]
fn a_gate_red_row_the_ledger_refuses_is_named_in_the_batch_answer() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "bad", "c"]);
    let conn = Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER fixture_refuses_gate_red BEFORE INSERT ON event \
         WHEN NEW.kind = 'card.gate_red' \
         BEGIN SELECT RAISE(ABORT, 'refused by the fixture'); END;",
    )
    .unwrap();
    drop(conn);
    let check = w.script(
        "check.sh",
        &triage_check(
            "[ -e notes/bad.md ]",
            &failing_test("moai::card", "shared::the_bad_one", "boom"),
        ),
    );
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    assert_eq!(
        names(&r["gate_red_unrecorded"]),
        vec![cards[1].0.clone()],
        "{r}"
    );
    let why = r["gate_red_unrecorded"][0]["why"].as_str().unwrap();
    assert!(why.contains("refused by the fixture"), "{why}");
    assert_eq!(w.gate_red_rows(), Vec::new());
}

// ---- SPEC-20261210-land-delta --------------------------------------------------------------------

/// AC-1 (REQ-1, REQ-3): two heads with qualified card-set receipts whose card ranges cover the
/// join's targets: the batch runs no check at all — the fake cargo is never called — and lands
/// every head; the answer names what was reused and what ran, and how many landings remain until
/// the next full set.
#[test]
fn ac1_receipts_covering_the_join_run_nothing_and_the_answer_counts_it() {
    let w = World::with_package();
    w.full_set_record();
    let cards = w.test_stack(false);
    // A card receipt at each head: the summary names the range the card set ran.
    w.receipt(
        &cards[0].1,
        &World::summary(&cards[0].1, &w.c0, " selection=card card_rule=4"),
    );
    w.receipt(
        &cards[1].1,
        &World::summary(&cards[1].1, &cards[0].1, " selection=card card_rule=4"),
    );
    let cargo = w.fake_cargo();
    w.slots(2);
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(0), "{r}");
    assert!(w.ranges().is_empty(), "no check ran: {:?}", w.ranges());
    assert!(
        w.cargo_calls(&cargo).is_empty(),
        "no cargo step ran: {:?}",
        w.cargo_calls(&cargo)
    );
    // The join selection names two targets: both reused from the receipts, none run.
    assert_eq!(r["reused"], json!(2), "{r}");
    assert_eq!(r["ran"], json!(0), "{r}");
    assert_eq!(r["landings_until_full"], json!(3), "{r}");
    let used = r["receipts_used"].as_array().unwrap();
    assert_eq!(used.len(), 2, "{r}");
    assert_eq!(used[0]["kind"], json!("card"), "{r}");
    assert_eq!(used[1]["kind"], json!("card"), "{r}");
    assert_eq!(w.state(&cards[0].0), "done", "{r}");
    assert_eq!(w.state(&cards[1].0), "done", "{r}");
}

/// AC-2 (REQ-2): two heads changing the same file: the target that file selects runs again even
/// though both receipts cover it — the join merges their changes, so no receipt's run saw the
/// tree that lands.
#[test]
fn ac2_two_heads_on_one_file_run_its_target_again() {
    let w = World::with_package();
    w.full_set_record();
    let cards = w.test_stack(true);
    w.receipt(
        &cards[0].1,
        &World::summary(&cards[0].1, &w.c0, " selection=card card_rule=4"),
    );
    w.receipt(
        &cards[1].1,
        &World::summary(&cards[1].1, &cards[0].1, " selection=card card_rule=4"),
    );
    let cargo = w.fake_cargo();
    w.slots(2);
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    let calls = w.cargo_calls(&cargo);
    let test_step = calls
        .iter()
        .find(|c| c.contains("nextest run"))
        .unwrap_or_else(|| panic!("the delta run ran its test step: {calls:?}"));
    assert!(test_step.contains("--test alpha"), "{test_step}");
    assert!(!test_step.contains("--test beta"), "{test_step}");
    let run = &r["runs"][0];
    assert_eq!(run["delta"], json!(1), "{r}");
    assert_eq!(run["reused"], json!(0), "{r}");
    assert_eq!(run["ran"], json!(1), "{r}");
    assert_eq!(r["reused"], json!(0), "{r}");
    assert_eq!(r["ran"], json!(1), "{r}");
}

/// AC-7 (REQ-9): a delta run claims no scan coverage: its `runs` entry names `delta` and carries
/// `scans_covered: false`, so the tier 2 scan steps keep coming from the verdict receipts.
#[test]
fn ac7_a_delta_run_claims_no_scan_coverage() {
    let w = World::with_package();
    w.full_set_record();
    let cards = w.test_stack(true);
    w.receipt(
        &cards[0].1,
        &World::summary(&cards[0].1, &w.c0, " selection=card card_rule=4"),
    );
    w.receipt(
        &cards[1].1,
        &World::summary(&cards[1].1, &cards[0].1, " selection=card card_rule=4"),
    );
    w.fake_cargo();
    w.slots(2);
    let r = w.batch_wide(&cards);
    assert_eq!(r["checks_run"], json!(1), "{r}");
    let run = &r["runs"][0];
    assert_eq!(run["scans_covered"], json!(false), "{r}");
    assert!(run["delta"].is_u64(), "the run names its delta: {r}");
    // A full run would have carried the scans; the delta never does.
    assert_ne!(run["delta"], json!(0), "{r}");
}

/// AC-4 (REQ-3): a head without any receipt runs its targets — the covered head's target stays
/// out, the uncovered one runs, and the landing never rests on an unconfirmed receipt.
#[test]
fn ac4_a_head_without_a_receipt_runs_its_targets() {
    let w = World::with_package();
    w.full_set_record();
    let cards = w.test_stack(false);
    // Only the first head has a receipt; the second's targets are uncovered.
    w.receipt(
        &cards[0].1,
        &World::summary(&cards[0].1, &w.c0, " selection=card card_rule=4"),
    );
    let cargo = w.fake_cargo();
    w.slots(2);
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    let calls = w.cargo_calls(&cargo);
    let test_step = calls
        .iter()
        .find(|c| c.contains("nextest run"))
        .unwrap_or_else(|| panic!("the delta run ran its test step: {calls:?}"));
    assert!(test_step.contains("--test beta"), "{test_step}");
    assert!(!test_step.contains("--test alpha"), "{test_step}");
    assert_eq!(r["runs"][0]["delta"], json!(1), "{r}");
    assert_eq!(r["reused"], json!(1), "{r}");
    assert_eq!(r["ran"], json!(1), "{r}");
}

/// AC-3 (REQ-4): the cadence. With no full-set record the first batch runs the full set and
/// records it; the landings after it count; a delta batch moves the count without writing a
/// record; when the count reaches the period the next batch runs the full set again and records
/// it. The period here is 3, driven through `work_flow.full_set_every`.
#[test]
fn ac3_the_cadence_runs_the_full_set_every_nth_landing() {
    let w = World::with_profile(
        b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\", \"full_set_every\": 3}}",
    );
    w.fake_cargo();
    w.slots(2);
    // The first batch: no full-set record, so the full set runs and is recorded.
    let first = w.test_stack(false);
    let r = w.batch_wide(&first);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert!(r["runs"][0]["delta"].is_null(), "a full run: {r}");
    assert_eq!(w.full_set_rows(), 1, "{r}");
    assert_eq!(r["landings_until_full"], json!(1), "{r}");
    // The second batch: two landings are recorded, below the period, so the delta runs — and no
    // second record is written.
    let second = w.test_stack(false);
    let r = w.batch_wide(&second);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert_eq!(r["runs"][0]["delta"], json!(0), "{r}");
    assert_eq!(
        w.full_set_rows(),
        1,
        "a delta batch records no full set: {r}"
    );
    // The third batch: the count reached the period, so the full set runs and is recorded again.
    let third = w.test_stack(false);
    let r = w.batch_wide(&third);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert!(r["runs"][0]["delta"].is_null(), "a full run: {r}");
    assert_eq!(w.full_set_rows(), 2, "{r}");
}

/// AC-6 (REQ-6, REQ-7): a project with no Rust stack follows the same delta rule through the same
/// selection machinery, and `work_flow.full_set_every` drives its cadence: with the period 1
/// every landing runs the full declared checks and records the full set.
#[test]
fn ac6_a_non_rust_project_follows_the_same_rule_and_the_period_drives_it() {
    // The same delta rule, with one difference: qualified card receipts cover every Rust target of
    // the join, and the declared checks, which no target names, still run once on it
    // (SPEC-20261221-declared-checks-with-rust REQ-19).
    let w = World::with_declared_checks(None);
    w.full_set_record();
    w.slots(2);
    let log = w.scripts.path().join("declared-a.log");
    w.extra_env
        .borrow_mut()
        .push(("DECLARED_LOG", log.clone().into_os_string()));
    let cards = [w.review_card("apps/1/"), w.review_card("apps/2/")];
    let h1 = w.lane("app.py", "print(1)\n");
    let h2 = put_on(
        &w.project,
        &h1,
        "app2.py",
        "print(2)\n",
        &signed("the lane change", S_A),
    );
    w.pass(&cards[0], &h1);
    w.pass(&cards[1], &h2);
    w.receipt(
        &h1,
        &World::summary(&h1, &w.c0, " selection=card card_rule=4"),
    );
    w.receipt(
        &h2,
        &World::summary(&h2, &h1, " selection=card card_rule=4"),
    );
    let pairs: Vec<(String, String)> = vec![(cards[0].clone(), h1), (cards[1].clone(), h2)];
    let r = w.batch_wide(&pairs);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    let ran = fs::read_to_string(&log).unwrap_or_default().lines().count();
    assert_eq!(ran, 1, "the declared check ran once on the join: {r}");
    // The period: with full_set_every 1 every landing runs the full declared checks and records
    // the full set — once per batch, however many heads it lands.
    let w = World::with_declared_checks(Some(1));
    w.slots(2);
    let log = w.scripts.path().join("declared-b.log");
    w.extra_env
        .borrow_mut()
        .push(("DECLARED_LOG", log.clone().into_os_string()));
    let first = w.test_stack_of_app_files();
    let r = w.batch_wide(&first);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert!(r["runs"][0]["delta"].is_null(), "a full run: {r}");
    assert_eq!(w.full_set_rows(), 1, "{r}");
    let second = w.test_stack_of_app_files();
    let r = w.batch_wide(&second);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert_eq!(w.full_set_rows(), 2, "{r}");
    // The declared check ran once per full run, in the tree that lands.
    let ran = fs::read_to_string(&log).unwrap_or_default().lines().count();
    assert_eq!(ran, 2, "the declared check ran once per full run");
}

impl World {
    /// [`World::test_stack`] for the non-Rust fixture: two stacked cards whose heads add `.py`
    /// files, each with its PASS.
    fn test_stack_of_app_files(&self) -> Vec<(String, String)> {
        let c1 = self.review_card("apps/1/");
        let h1 = self.lane("app.py", "print(1)\n");
        self.pass(&c1, &h1);
        let c2 = self.review_card("apps/2/");
        let h2 = put_on(
            &self.project,
            &h1,
            "app2.py",
            "print(2)\n",
            &signed("the lane change", S_A),
        );
        self.pass(&c2, &h2);
        vec![(c1, h1), (c2, h2)]
    }
}

// ---- SPEC-20261221-declared-checks-with-rust AC-11 ----------------------------------------------

/// The declared check of the join tests: it logs its run, then fails where the tree holds both
/// `a.ts` and `b.ts`.
const FAILS_TOGETHER: &str = "echo run >> \"$DECLARED_LOG\"; test ! -e a.ts || test ! -e b.ts";

impl World {
    /// Two stacked cards, the first head adding `a.ts` on the base and the second adding `second`
    /// on the first, each with its PASS and a card-set receipt over the commit before it.
    fn declared_pair(&self, second: &str) -> Vec<(String, String)> {
        // Stacked so that both receipts qualify and the batch may skip its check: a second head
        // cut from the base is joined by the batch, a join has no receipt and the check runs
        // anyway. The second PASS is what a binary that ignored the declared checks writes.
        let c1 = self.review_card("apps/1/");
        let h1 = self.lane("a.ts", "export const x = 1;\n");
        self.pass(&c1, &h1);
        self.receipt(&h1, &World::summary(&h1, &self.c0, CARD_PART));
        let c2 = self.review_card("apps/2/");
        let h2 = put_on(
            &self.project,
            &h1,
            second,
            "export const x = 1;\n",
            &signed("the lane change", S_A),
        );
        self.pass(&c2, &h2);
        self.receipt(&h2, &World::summary(&h2, &h1, CARD_PART));
        vec![(c1, h1), (c2, h2)]
    }
}

/// AC-11 (REQ-19, REQ-20), the blocking half: two heads with a PASS receipt each, whose join breaks
/// the declared check. The check runs on the join, the second head is dropped and its log folder
/// stays.
#[test]
fn declared_checks_run_on_the_join_and_refuse_a_pair_that_breaks_together() {
    let w = World::with_declared_check(None, "typecheck", FAILS_TOGETHER);
    w.ignore_target();
    w.full_set_record();
    w.slots(2);
    let log = w.scripts.path().join("declared.log");
    w.extra_env
        .borrow_mut()
        .push(("DECLARED_LOG", log.clone().into_os_string()));
    let cards = w.declared_pair("b.ts");
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]), vec![cards[0].0.clone()], "{r}");
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    assert!(
        reason_of(&r, &cards[1].0).starts_with("check_failed:"),
        "{r}"
    );
    assert_eq!(w.state(&cards[0].0), "done", "{r}");
    assert_eq!(w.state(&cards[1].0), "review", "{r}");
    assert!(!w.is_ancestor(&cards[1].1, &w.integ()), "{r}");
    assert!(
        !fs::read_to_string(&log).unwrap_or_default().is_empty(),
        "the declared check ran: {r}"
    );
    let base = w.project.join("target").join("land-batch");
    let failed: Vec<&Value> = r["runs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|run| run["exit"] != json!(0))
        .collect();
    assert!(!failed.is_empty(), "{r}");
    for run in failed {
        let kept = PathBuf::from(run["logs"].as_str().unwrap_or_else(|| panic!("{run}")));
        assert!(kept.starts_with(&base), "{}", kept.display());
        let summary = fs::read_to_string(kept.join("summary.txt")).unwrap();
        assert!(summary.contains("result=FAIL"), "{summary}");
    }
}

/// AC-11 (REQ-19), the passing half: two heads that pass together run the declared check of their
/// join once and both land.
#[test]
fn declared_checks_run_on_the_join_and_land_a_pair_that_passes() {
    let w = World::with_declared_check(None, "typecheck", FAILS_TOGETHER);
    w.ignore_target();
    w.full_set_record();
    w.slots(2);
    let log = w.scripts.path().join("declared.log");
    w.extra_env
        .borrow_mut()
        .push(("DECLARED_LOG", log.clone().into_os_string()));
    let cards = w.declared_pair("c.ts");
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    let ran = fs::read_to_string(&log).unwrap_or_default().lines().count();
    assert_eq!(ran, 1, "the declared check ran once on the join: {r}");
    assert_eq!(w.state(&cards[0].0), "done", "{r}");
    assert_eq!(w.state(&cards[1].0), "done", "{r}");
}

// ---- SPEC-20261221-declared-checks-with-rust AC-8 -----------------------------------------------

/// The declared check of the landing tests: it logs its run, then fails where the tree holds
/// `bad.ts`.
const FAILS_ON_BAD: &str = "echo run >> \"$DECLARED_LOG\"; test ! -e bad.ts";

/// The two repositories that declare checks: Rust-and-declared (a root `Cargo.toml`) and
/// declared-only.
const DECLARING: [(&str, &[u8]); 2] = [("mixed", b"[workspace]\n"), ("declared-only", b"")];

/// How often the declared check ran.
fn runs_of(log: &Path) -> usize {
    fs::read_to_string(log).unwrap_or_default().lines().count()
}

impl World {
    /// A repository with `manifest` as its root `Cargo.toml` (empty: none) whose committed profile
    /// declares the check `command` and checks a landing with the local gate, its leader
    /// registered. With a scan table `scans` the verdict check is in enforce mode.
    fn declaring(manifest: &[u8], command: &str, scans: Option<&str>) -> Self {
        let mut profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "fixture",
            "tools": ["TypeScript"], "development_methods": ["sdd"], "hosts": ["claude"],
            "checks": [{"id": "typecheck", "command": command}],
            "work_flow": {"flow": "m-flow", "integration_branch": "integ", "land_gate": "local"},
        });
        if scans.is_some() {
            profile["work_flow"]["land_verdict"] = json!("enforce");
        }
        let w = World::bare_inner(scans, profile.to_string().as_bytes(), manifest, true);
        w.register_leader(S_LEAD, true);
        w
    }

    /// The fake cargo, two slots, `target/` ignored and the log of the declared check. Returns the
    /// log of the cargo calls and that of the check.
    fn declaring_ready(&self) -> (PathBuf, PathBuf) {
        self.ignore_target();
        self.slots(2);
        let cargo = self.fake_cargo();
        let log = self.scripts.path().join("declared.log");
        self.extra_env
            .borrow_mut()
            .push(("DECLARED_LOG", log.clone().into_os_string()));
        (cargo, log)
    }

    /// Switches on the check of a single landing, which the tests skip by default.
    fn check_single_landings(&self) {
        self.extra_env
            .borrow_mut()
            .push((common::LAND_GATE_SWITCH, "run".into()));
    }

    /// A card whose head adds `path` on the base, with its PASS.
    fn passed_card(&self, scope: &str, path: &str) -> (String, String) {
        let card = self.review_card(scope);
        let head = self.lane(path, "export const x = 1;\n");
        self.pass(&card, &head);
        (card, head)
    }

    /// `card land` of one card by the leader.
    fn land_one(&self, card: &(String, String)) -> Output {
        self.card(
            Some(S_LEAD),
            &["land", &card.0, "--head", &card.1, "--by", "leader"],
        )
    }
}

/// AC-8 (REQ-13), the allowing half of a single and a join landing: a head on the tip and a head
/// behind it are each checked by the declared check, the second on its join.
#[test]
fn land_mixed_single() {
    for (stack, manifest) in DECLARING {
        let w = World::declaring(manifest, FAILS_ON_BAD, None);
        let (cargo, log) = w.declaring_ready();
        w.check_single_landings();
        let first = w.passed_card("apps/1/", "a.ts");
        let second = w.passed_card("apps/2/", "b.ts");
        let r = result(&w.land_one(&first));
        assert_eq!(r["state"], json!("done"), "{stack}: {r}");
        assert_eq!(runs_of(&log), 1, "{stack}: {r}");
        // The tip moved, so the second head is joined and the check runs on the join.
        let r = result(&w.land_one(&second));
        assert_eq!(r["state"], json!("done"), "{stack}: {r}");
        assert!(r["join"].is_string(), "{stack}: {r}");
        assert_eq!(runs_of(&log), 2, "{stack}: {r}");
        let calls = w.cargo_calls(&cargo);
        assert_eq!(
            calls.is_empty(),
            manifest.is_empty(),
            "{stack}: cargo runs beside the declared check exactly where a manifest is: {calls:?}"
        );
    }
}

/// AC-8 (REQ-13, REQ-19), the allowing half of a batch: the declared check runs once on the join,
/// for stacked heads whose receipts cover it and for two heads the batch joins itself.
#[test]
fn land_mixed_batch() {
    for (stack, manifest) in DECLARING {
        let w = World::declaring(manifest, FAILS_ON_BAD, None);
        let (_, log) = w.declaring_ready();
        w.full_set_record();
        let cards = w.declared_pair("c.ts");
        let r = w.batch_wide(&cards);
        assert_eq!(names(&r["landed"]).len(), 2, "{stack}: {r}");
        assert_eq!(r["checks_run"], json!(1), "{stack}: {r}");
        assert_eq!(runs_of(&log), 1, "{stack}: {r}");

        let w = World::declaring(manifest, FAILS_ON_BAD, None);
        let (_, log) = w.declaring_ready();
        let cards = vec![
            w.passed_card("apps/1/", "a.ts"),
            w.passed_card("apps/2/", "b.ts"),
        ];
        let r = w.batch_wide(&cards);
        assert_eq!(names(&r["landed"]).len(), 2, "{stack}: {r}");
        assert_eq!(r["checks_run"], json!(1), "{stack}: {r}");
        assert_eq!(runs_of(&log), 1, "{stack}: {r}");
    }
}

/// AC-8 (REQ-14), the blocking half: a failing declared check refuses a head on the tip, a head
/// that is joined and a head of a batch whose receipts cover the join, and nothing of it lands.
#[test]
fn land_mixed_failing_check_refuses() {
    for (stack, manifest) in DECLARING {
        let w = World::declaring(manifest, FAILS_ON_BAD, None);
        let (_, log) = w.declaring_ready();
        w.check_single_landings();
        let bad = w.passed_card("apps/1/", "bad.ts");
        let good = w.passed_card("apps/2/", "a.ts");
        let refused = |on: &str, ran: usize| {
            let tip = w.integ();
            let out = w.land_one(&bad);
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            assert!(!out.status.success(), "{stack}: {text}");
            assert!(text.contains("check_failed:"), "{stack}: {text}");
            assert!(text.contains(on), "{stack}: {text}");
            assert_eq!(runs_of(&log), ran, "{stack}: {text}");
            assert_eq!(w.integ(), tip, "{stack}: {text}");
            assert_eq!(w.state(&bad.0), "review", "{stack}: {text}");
        };
        refused("on the head", 1);
        let r = result(&w.land_one(&good));
        assert_eq!(r["state"], json!("done"), "{stack}: {r}");
        refused("on the join", 3);

        let w = World::declaring(manifest, FAILS_ON_BAD, None);
        w.declaring_ready();
        w.full_set_record();
        let cards = w.declared_pair("bad.ts");
        let r = w.batch_wide(&cards);
        assert_eq!(
            names(&r["landed"]),
            vec![cards[0].0.clone()],
            "{stack}: {r}"
        );
        assert_eq!(
            names(&r["dropped"]),
            vec![cards[1].0.clone()],
            "{stack}: {r}"
        );
        assert!(
            reason_of(&r, &cards[1].0).starts_with("check_failed:"),
            "{stack}: {r}"
        );
        assert_eq!(w.state(&cards[1].0), "review", "{stack}: {r}");
        assert!(!w.is_ancestor(&cards[1].1, &w.integ()), "{stack}: {r}");
    }
}

/// The run the declared checks force where a skip would have been keeps the scan coverage the skip
/// reported: the bare full-run receipts stand in for the scans, so in enforce mode the heads land.
#[test]
fn the_forced_declared_round_keeps_the_scan_coverage_of_a_skip() {
    let w = World::declaring(b"", FAILS_ON_BAD, Some(SCAN_TABLE));
    let (_, log) = w.declaring_ready();
    w.full_set_record();
    let cards = w.stack();
    w.receipt(&cards[0].1, &World::summary(&cards[0].1, &w.c0, ""));
    w.receipt(&cards[1].1, &World::summary(&cards[1].1, &cards[0].1, ""));
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert_eq!(runs_of(&log), 1, "{r}");
}

/// AC-8 (REQ-3, auditor note 14357): a head without any receipt forces its own targets even
/// when a qualified head's selection also covers them: the two heads change different files
/// that select the same test target — the target's own file for the covered head, a src
/// module whose area the target's name carries for the uncovered one — so the covered set
/// alone would empty the delta, and the delta runs the shared target anyway.
#[test]
fn ac8_an_unqualified_head_forces_its_own_targets() {
    let w = World::with_package();
    w.full_set_record();
    let c1 = w.review_card("apps/1/");
    let h1 = w.lane("tests/alpha.rs", "#[test] fn a() {}\n");
    w.pass(&c1, &h1);
    let c2 = w.review_card("apps/2/");
    let h2 = put_on(
        &w.project,
        &h1,
        "src/alpha.rs",
        "pub fn alpha() {}\n",
        &signed("the lane change", S_A),
    );
    w.pass(&c2, &h2);
    let cards = vec![(c1, h1), (c2, h2)];
    // Only the first head has a receipt, and its card set covers the one target the
    // second head's own change selects too.
    w.receipt(
        &cards[0].1,
        &World::summary(&cards[0].1, &w.c0, " selection=card card_rule=4"),
    );
    let cargo = w.fake_cargo();
    w.slots(2);
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    let calls = w.cargo_calls(&cargo);
    let test_step = calls
        .iter()
        .find(|c| c.contains("nextest run"))
        .unwrap_or_else(|| panic!("the delta run ran its test step: {calls:?}"));
    assert!(test_step.contains("--test alpha"), "{test_step}");
    assert_eq!(r["runs"][0]["delta"], json!(1), "{r}");
    assert_eq!(r["runs"][0]["ran"], json!(1), "{r}");
    assert_eq!(r["runs"][0]["reused"], json!(0), "{r}");
    assert_eq!(r["ran"], json!(1), "{r}");
}

/// C-974: one head without a receipt, and two heads changing the same file: the same-file
/// rule must EXTEND the forced set, not replace it — the unqualified head's target stays
/// forced and runs beside the shared file's, though the qualified receipts' selections
/// cover both. With the assignment the rule wiped the REQ-3 extend, and the unqualified
/// head landed on another head's evidence alone.
#[test]
fn the_shared_file_rule_extends_the_unqualified_heads_forced_targets() {
    let w = World::with_package();
    w.full_set_record();
    // h1: tests/beta.rs, no receipt — REQ-3 extends its target into the forced set.
    let c1 = w.review_card("apps/1/");
    let h1 = w.lane("tests/beta.rs", "#[test] fn b() {}\n");
    w.pass(&c1, &h1);
    // h2 and h3 both change tests/alpha.rs: the same-file rule fires, and both carry
    // qualified card receipts whose selections cover alpha and beta.
    let c2 = w.review_card("apps/2/");
    let h2 = put_on(
        &w.project,
        &h1,
        "tests/alpha.rs",
        "#[test] fn a() {}\n",
        &signed("the lane change", S_A),
    );
    w.pass(&c2, &h2);
    w.receipt(
        &h2,
        &World::summary(&h2, &w.c0, " selection=card card_rule=4"),
    );
    let c3 = w.review_card("apps/3/");
    let h3 = put_on(
        &w.project,
        &h2,
        "tests/alpha.rs",
        "#[test] fn a() {}\n#[test] fn c() {}\n",
        &signed("the lane change", S_A),
    );
    w.pass(&c3, &h3);
    w.receipt(
        &h3,
        &World::summary(&h3, &h2, " selection=card card_rule=4"),
    );
    let cargo = w.fake_cargo();
    w.slots(2);
    let cards = vec![(c1, h1), (c2, h2), (c3, h3)];
    let r = w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 3, "{r}");
    let calls = w.cargo_calls(&cargo);
    let test_step = calls
        .iter()
        .find(|c| c.contains("nextest run"))
        .unwrap_or_else(|| panic!("the delta run ran its test step: {calls:?}"));
    // The unqualified head's target runs beside the shared file's: the extend kept it.
    assert!(test_step.contains("--test beta"), "{test_step}");
    assert!(test_step.contains("--test alpha"), "{test_step}");
}

// ---- SPEC-20261214-land-gate-precompile REQ-11, REQ-12: a failure of every head is no head's ----

/// AC-3 (REQ-11): every head fails the same test alone, so the cause is the tip or the join, not a
/// head: nobody is dropped, nothing lands, and the answer stops with `check_failed_everywhere` and
/// the test.
#[test]
fn land_shared_failure_every_head_failing_the_same_test_drops_nobody() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "b", "c"]);
    let check = w.script(
        "check.sh",
        &triage_check(
            "true",
            &failing_test("moai::card", "shared::broken_everywhere", "boom"),
        ),
    );
    let tip = w.integ();
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        r["stopped"]["code"],
        json!("check_failed_everywhere"),
        "{r}"
    );
    let tests = r["stopped"]["tests"].to_string();
    assert!(tests.contains("shared::broken_everywhere"), "{r}");
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(w.integ(), tip, "nothing moved the tip");
    for (card, _) in &cards {
        assert_eq!(w.state(card), "review", "{card}");
    }
    // No head is held back for a failure that is not its own.
    assert_eq!(w.gate_red_rows(), Vec::new());
    // The join, then one probe per head.
    assert_eq!(w.ranges().len(), 4, "{:?}", w.ranges());
    assert_eq!(
        r["runs"][0]["triage"]["probes"].as_array().unwrap().len(),
        3,
        "{r}"
    );
}

/// AC-3 (REQ-12): a test that every head fails alone is no head's; a test that one head alone also
/// fails still drops that head, and the heads that are left land after a check of their join.
#[test]
fn land_shared_failure_only_the_test_of_one_head_drops_that_head() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "bad", "c"]);
    let everywhere = failing_test("moai::card", "shared::broken_everywhere", "boom");
    let the_bad_one = failing_test("moai::card", "shared::the_bad_one", "boom");
    let script = format!(
        "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\npwd >> \"$BATCH_LOG.cwd\"\nfail=0\n\
         n=$(ls notes/*.md | wc -l)\n\
         if [ \"$n\" -lt 2 ] || [ -e notes/bad.md ]; then {everywhere} fail=1; fi\n\
         if [ -e notes/bad.md ]; then {the_bad_one} fail=1; fi\n\
         [ \"$fail\" = 0 ] || exit 3\nexit 0\n"
    );
    let check = w.script("check.sh", &script);
    let r = result(&w.batch(&pairs(&cards), &check));
    assert!(r["stopped"].is_null(), "{r}");
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    let reason = r["dropped"][0]["reason"].as_str().unwrap();
    assert!(reason.contains("the_bad_one"), "{reason}");
    assert!(
        !reason.contains("broken_everywhere"),
        "the shared test is no reason of the head: {reason}"
    );
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    assert_eq!(w.state(&cards[1].0), "review");
}

/// SPEC-20261216-landing-ledger-rules REQ-2 (AC-2): every head fails the same test alone, but the
/// join fails one test more than that shared set. The shared set does not exhaust the join's
/// failures, so the residue is what fails only together: no head owns the stop, and the batch
/// stops with `check_environment`, names the shared test, drops nobody and lands nothing. The
/// case where the shared set does exhaust the join's failures keeps `check_failed_everywhere`
/// (the test above).
#[test]
fn land_same_solo_residue_stops_as_check_environment() {
    let w = World::new();
    let cards = w.heads_adding(&["a", "b", "c"]);
    let everywhere = failing_test("moai::card", "shared::broken_everywhere", "boom");
    let residue = failing_test("moai::card", "shared::join_only_residue", "boom");
    // Every join of one head holds one notes file: `everywhere` fails on it. The join of two or
    // three heads holds more, and there — and only there — `residue` fails too.
    let script = format!(
        "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\npwd >> \"$BATCH_LOG.cwd\"\nfail=0\n\
         n=$(ls notes/*.md | wc -l)\n\
         if [ \"$n\" -ge 1 ]; then {everywhere} fail=1; fi\n\
         if [ \"$n\" -ge 2 ]; then {residue} fail=1; fi\n\
         [ \"$fail\" = 0 ] || exit 3\nexit 0\n"
    );
    let check = w.script("check.sh", &script);
    let tip = w.integ();
    let r = result(&w.batch(&pairs(&cards), &check));
    assert_eq!(
        r["stopped"]["code"],
        json!("check_environment"),
        "the batch stops on the residue nobody owns: {r}"
    );
    let stopped = r["stopped"].to_string();
    assert!(
        stopped.contains("shared::broken_everywhere"),
        "the stop names the shared test: {stopped}"
    );
    assert!(names(&r["dropped"]).is_empty(), "{r}");
    assert!(names(&r["landed"]).is_empty(), "{r}");
    // No head is held back for a failure that is not its own.
    assert_eq!(w.gate_red_rows(), Vec::new());
    assert_eq!(w.integ(), tip, "nothing moved the tip");
    for (card, _) in &cards {
        assert_eq!(w.state(card), "review", "{card}");
    }
    // The join, then one probe per head: nothing runs past the stop.
    assert_eq!(w.ranges().len(), 4, "{:?}", w.ranges());
}

/// SPEC-20261207-lean-checks-auto-landing AC-2 (REQ-3): the batch runs the wide check once, on the
/// last join, before any head lands, and a batch that holds a head with a wide path (a hub file
/// every target reads) is no exception: still one run, on a join that holds every head.
#[test]
fn the_wide_check_runs_once_on_the_last_join_for_a_wide_head() {
    let w = World::new();
    let c1 = w.review_card("apps/1/");
    let c2 = w.review_card("apps/2/");
    let c3 = w.review_card("apps/3/");
    let h1 = w.lane("notes/1.md", "ok\n");
    let h2 = w.lane("Cargo.toml", "[package]\nname = \"wide\"\n");
    let h3 = w.lane("notes/3.md", "ok\n");
    w.pass(&c1, &h1);
    w.pass(&c2, &h2);
    w.pass(&c3, &h3);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&c1, &h1), (&c2, &h2), (&c3, &h3)], &check));
    assert_eq!(
        names(&r["landed"]),
        vec![c1.clone(), c2.clone(), c3.clone()],
        "{r}"
    );
    assert!(r["stopped"].is_null(), "{r}");
    let ranges = w.ranges();
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    let last = ranges[0].split("..").nth(1).unwrap().to_string();
    for head in [&h1, &h2, &h3] {
        assert!(w.is_ancestor(head, &last), "{head} not in {last}");
    }
    assert_eq!(w.integ(), last, "the branch moved only to the checked join");
}
