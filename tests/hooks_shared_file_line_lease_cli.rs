//! SPEC-20261202-shared-file-line-lease-guard (card C-681): a file-tool write that targets a
//! `shared_files` entry of the project profile is refused with the `card line-lease` command for
//! that path unless the session's own reservation holds the path live, and a Bash `git add` or
//! `git commit` that would take the changed shared file follows the same rule, allowed only when
//! the command text wraps a `card line-lease` invocation naming it. Every case runs the real
//! binary (`hook-dispatch --host claude --event tool-preflight`) against a temporary world: a git
//! repository on `NeXT` under this crate's `target/` folder (the system temporary folder is a
//! boundary root of the bypass judgment), a temporary HOME with a registered ledger, and a card
//! taken by the session whose scope is one other file. No judged command is ever executed: the
//! hook only reads the call.
//!
//! SPEC-20261203-shared-file-three-way-join (card C-702) extends the merge-commit cases to the
//! join a landing really makes: a staged-only `git commit` in a checkout mid-merge whose staged
//! shared-file bytes equal git's own automatic three-way result (the bytes
//! `git merge-tree --write-tree HEAD MERGE_HEAD` recomputes) must be allowed without a lease
//! (AC-1, red until the guard grows the allowance), while a hand-edited staged line (AC-2), a
//! conflicting merge and an octopus `MERGE_HEAD` (AC-3) keep the standing lease sentence. The
//! world and the rules are the same: every fixture git command runs inside the test's own
//! temporary repository under this crate's `target/` folder with the fixture's settings, and
//! every spawned binary gets a clean environment with the temporary HOME — the real repository
//! and the real HOME are never touched. No judged command is ever executed: beyond the
//! fixture's own setup the only git that runs is the merges that put the checkout mid-merge,
//! and the judged `git commit` is read by the hook, never run.
#![cfg(unix)]
mod common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The writing session: the holder of the card reservation, and the session id the hook call
/// presents (stdin field and `CLAUDE_CODE_SESSION_ID`, the two readings the guard matches).
const SESSION: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
/// The one shared file of the fixture profile.
const SHARED: &str = "src/profile.rs";
const PROJECT_YAML: &str = "{\"schema_version\":2,\"project_id\":\"demo\",\"work_flow\":\
     {\"flow\":\"m-flow\",\"integration_branch\":\"NeXT\"},\"shared_files\":[\"src/profile.rs\"]}\n";

fn git(dir: &Path, args: &[&str]) {
    let out = fixture_git(dir, args);
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// One fixture git command whose failure the caller handles: a `merge` that stops for a
/// resolution exits non-zero, and the caller then stages the resolution it wants. The settings
/// are the fixture's own ([`git`]).
fn fixture_git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .expect("spawn git")
}

struct World {
    home: TempHome,
    _tmp: tempfile::TempDir,
    project: PathBuf,
    /// The ready card taken by [`SESSION`] at generation 1, scoped to `src/other.rs` only.
    card: String,
}

impl World {
    /// A repository on `NeXT` with the profile (one shared file), the shared file itself, one
    /// other file, a registered ledger and the session's card.
    fn new() -> World {
        let manifest = fs::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap();
        let base = manifest.join("target").join("hook-shared-lease-tests");
        fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("hsl-")
            .tempdir_in(&base)
            .unwrap();
        let primary = fs::canonicalize(tmp.path()).unwrap().join("primary");
        let home = TempHome::new();
        fs::create_dir_all(&primary).unwrap();
        git(&primary, &["init", "-q", "-b", "NeXT"]);
        fs::create_dir_all(moai_cli::state_root::path(&primary, "")).unwrap();
        fs::write(
            moai_cli::state_root::path(&primary, "project.yaml"),
            PROJECT_YAML,
        )
        .unwrap();
        fs::create_dir_all(primary.join("src")).unwrap();
        fs::write(primary.join("src/profile.rs"), "pub struct Profile;\n").unwrap();
        fs::write(primary.join("src/other.rs"), "pub struct Other;\n").unwrap();
        git(&primary, &["add", "-A"]);
        git(&primary, &["commit", "-q", "-m", "fixture"]);
        ledger::register(home.path(), "demo").unwrap();
        let mut w = World {
            home,
            _tmp: tmp,
            project: primary,
            card: String::new(),
        };
        w.card = w.held_card();
        w
    }

    /// `moai card <args> --project <project>`, as `session`. The project goes before a `--`:
    /// what follows it is the command `line-lease` runs.
    fn card(&self, session: Option<&str>, args: &[&str]) -> Command {
        let mut all = vec!["card"];
        let cut = args.iter().position(|a| *a == "--").unwrap_or(args.len());
        all.extend_from_slice(&args[..cut]);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        all.extend_from_slice(&args[cut..]);
        let mut cmd = self.home.command(&all);
        if let Some(id) = session {
            cmd.env("CLAUDE_CODE_SESSION_ID", id);
        }
        cmd.stdin(Stdio::null());
        cmd
    }

    /// Runs one card command and answers its `result`.
    fn run(&self, session: Option<&str>, args: &[&str]) -> Value {
        let out = self.card(session, args).output().expect("run moai");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{}", stderr);
        let v: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {stderr}"));
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    /// A ready card with one open criterion and the session's own file as its scope, taken by
    /// [`SESSION`] at generation 1 (the `held` helper of `tests/card/card_line_lease_cli.rs`).
    fn held_card(&self) -> String {
        let name = self.run(
            None,
            &[
                "add",
                "--title",
                "shared lease",
                "--ac",
                "one",
                "--scope",
                "src/other.rs",
            ],
        )["name"]
            .as_str()
            .unwrap()
            .to_string();
        self.run(None, &["ready", &name]);
        self.run(
            Some(SESSION),
            &[
                "take",
                &name,
                "--worktree",
                "/work/tree",
                "--branch",
                "card/x",
            ],
        );
        name
    }

    /// One tool-preflight call: `(decision, reason)`, `("allow", "")` for no answer.
    fn answer(&self, tool: &str, tool_input: Value) -> (String, String) {
        let input = json!({
            "session_id": SESSION,
            "cwd": self.project,
            "hook_event_name": "PreToolUse",
            "tool_name": tool,
            "tool_input": tool_input,
        });
        let mut cmd = self.home.command_for(
            common::MOAI_BIN,
            &[
                "hook-dispatch",
                "--host",
                "claude",
                "--event",
                "tool-preflight",
            ],
        );
        cmd.current_dir(&self.project)
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        common::feed_stdin(&mut child, input.to_string().as_bytes());
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{tool}: {stderr}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        if stdout.trim().is_empty() {
            return ("allow".into(), String::new());
        }
        let value: Value = serde_json::from_str(stdout.trim()).expect("one JSON object");
        let inner = &value["hookSpecificOutput"];
        let text = |key: &str| inner[key].as_str().unwrap_or_default().to_owned();
        (text("permissionDecision"), text("permissionDecisionReason"))
    }

    /// The Write tool call for the shared file.
    fn write_shared(&self) -> (String, String) {
        self.answer(
            "Write",
            json!({"file_path": self.project.join(SHARED), "content": "x"}),
        )
    }

    /// The `reservation_scope` rows that name the shared file, read read-only; `0` while the
    /// ledger answers busy, so the caller keeps polling.
    fn lease_rows(&self) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT COUNT(*) FROM reservation_scope WHERE pattern = ?1",
                [SHARED],
                |r| r.get(0),
            )
            .unwrap_or(0)
    }

    /// Starts `card line-lease <card> --generation 1 --path <shared> -- sleep 5` as the holder
    /// session and returns once its scope row is in the ledger (at most ~5 s). The caller reaps
    /// the child.
    fn live_lease(&self) -> Child {
        let mut child = self
            .card(
                Some(SESSION),
                &[
                    "line-lease",
                    &self.card,
                    "--generation",
                    "1",
                    "--path",
                    SHARED,
                    "--",
                    "sleep",
                    "5",
                ],
            )
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start the lease");
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                let mut answer = String::new();
                if let Some(out) = child.stdout.as_mut() {
                    out.read_to_string(&mut answer).unwrap();
                }
                panic!("the lease ended before its row appeared: {status} {answer}");
            }
            if self.lease_rows() > 0 {
                return child;
            }
            assert!(
                Instant::now() < deadline,
                "the lease never wrote its scope row"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Adds `pattern` to the session's held reservation directly (`ledger::open_write` +
    /// `with_write_tx`, the rows a live lease leaves behind).
    fn cover_reservation(&self, pattern: &str) {
        let id: i64 = self.card.trim_start_matches("C-").parse().unwrap();
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, _| {
            tx.execute_batch(&format!(
                "INSERT INTO reservation_scope (reservation_id, pattern) \
                 SELECT reservation_id, '{pattern}' FROM reservation \
                 WHERE card_id = {id} AND status = 'held'"
            ))?;
            Ok(())
        })
        .unwrap();
    }
}

/// SPEC-20261202-shared-file-line-lease-guard AC-1 (REQ-1): a Write of the shared file is
/// refused, and the reason names the card line-lease command and the path.
#[test]
fn write_refuses_shared_file_without_lease() {
    let w = World::new();
    let (decision, reason) = w.write_shared();
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
}

/// SPEC-20261202-shared-file-line-lease-guard AC-2 (REQ-2): the same Write is allowed while a
/// live lease of the session holds the path.
#[test]
fn write_allows_shared_file_under_held_lease() {
    let w = World::new();
    let child = w.live_lease();
    let (decision, reason) = w.write_shared();
    assert_eq!(decision, "allow", "{reason}");
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// SPEC-20261202-shared-file-line-lease-guard AC-2 (REQ-3): a git add that would take the
/// modified shared file is refused with the same message.
#[test]
fn git_add_refuses_shared_file() {
    let w = World::new();
    fs::write(w.project.join(SHARED), "pub struct Profile2;\n").unwrap();
    let (decision, reason) = w.answer("Bash", json!({"command": format!("git add {SHARED}")}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
}

/// SPEC-20261202-shared-file-line-lease-guard AC-2 (REQ-3): a commit that would take the staged
/// shared file is refused with the same message.
#[test]
fn git_commit_refuses_shared_file_staged() {
    let w = World::new();
    fs::write(w.project.join(SHARED), "pub struct Profile2;\n").unwrap();
    git(&w.project, &["add", SHARED]);
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m test"}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
}

/// SPEC-20261202-shared-file-line-lease-guard AC-2 (REQ-3): the commit wrapped in the card
/// line-lease invocation whose `--path` names the shared file is allowed.
#[test]
fn commit_wrapped_in_line_lease_is_allowed() {
    let w = World::new();
    // The staged shared file the inner commit would take, staged as plain fixture git before
    // the hook judgment: without it the inner `git commit` takes no path, and the judgment
    // never reaches the wrapper's `--path` coverage this case is written for.
    fs::write(w.project.join(SHARED), "pub struct Profile2;\n").unwrap();
    git(&w.project, &["add", SHARED]);
    let command = format!(
        "moai card line-lease {} --generation 1 --path {SHARED} -- git commit -m test",
        w.card
    );
    let (decision, reason) = w.answer("Bash", json!({"command": command}));
    assert_eq!(decision, "allow", "{reason}");
}

/// SPEC-20261202-shared-file-line-lease-guard AC-2 (REQ-1): a file the profile does not share
/// (and no reservation covers) stays allowed.
#[test]
fn edit_non_shared_path_is_allowed() {
    let w = World::new();
    let (decision, reason) = w.answer(
        "Edit",
        json!({
            "file_path": w.project.join("src/unrelated.rs"),
            "old_string": "pub struct Other;",
            "new_string": "pub struct Other2;",
        }),
    );
    assert_eq!(decision, "allow", "{reason}");
}

/// SPEC-20261202-shared-file-line-lease-guard AC-2 (REQ-2): a `reservation_scope` row that
/// covers the shared path (inserted directly, the state a live lease leaves) lets the Write
/// through.
#[test]
fn reservation_scope_covering_path_allows_write() {
    let w = World::new();
    w.cover_reservation(SHARED);
    let (decision, reason) = w.write_shared();
    assert_eq!(decision, "allow", "{reason}");
}

/// A branch off the fixture tip whose only change is one new content of the shared file, and
/// the fixture repository back on `NeXT` mid-merge of it (`--no-commit --no-ff`, so
/// `MERGE_HEAD` stands and the index holds the merged content). Returns nothing; the caller
/// judges its own commit command against the merge state.
fn merged_fixture(w: &World) {
    git(&w.project, &["checkout", "-q", "-b", "lane"]);
    fs::write(w.project.join(SHARED), "pub struct Profile2;\n").unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "lane change"]);
    git(&w.project, &["checkout", "-q", "NeXT"]);
    git(&w.project, &["merge", "--no-commit", "--no-ff", "lane"]);
}

/// SPEC-20261202-shared-file-guard-merge-commit AC-1 (REQ-1): in an in-progress merge whose
/// staged shared file is byte-identical to the source head's committed content, the commit
/// that takes it is allowed without any lease.
#[test]
fn a_merge_commit_bringing_the_source_content_passes() {
    let w = World::new();
    merged_fixture(&w);
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m join"}));
    assert_eq!(decision, "allow", "{reason}");
}

/// SPEC-20261202-shared-file-guard-merge-commit AC-2 (REQ-2): in the same in-progress merge,
/// staged content that differs from the source head's is a hand edit riding the join, and the
/// commit is refused with today's lease sentence.
#[test]
fn a_merge_commit_with_new_content_refuses() {
    let w = World::new();
    merged_fixture(&w);
    fs::write(w.project.join(SHARED), "hand edited\n").unwrap();
    git(&w.project, &["add", SHARED]);
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m join"}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
}

/// SPEC-20261202-shared-file-guard-merge-commit AC-2 (REQ-2): a source head that does not hold
/// the shared path at all refuses the commit that takes it. The merge is the modify/delete
/// conflict of a branch that deleted the file into a local change of it, resolved by staging a
/// fresh content — the staged path is then absent from the source head.
#[test]
fn a_merge_commit_without_the_path_in_the_source_refuses() {
    let w = World::new();
    git(&w.project, &["checkout", "-q", "-b", "gone"]);
    git(&w.project, &["rm", "-q", SHARED]);
    git(&w.project, &["commit", "-q", "-m", "drop the shared file"]);
    git(&w.project, &["checkout", "-q", "NeXT"]);
    fs::write(w.project.join(SHARED), "pub struct ProfileLocal;\n").unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "local change"]);
    let merge = fixture_git(&w.project, &["merge", "--no-commit", "--no-ff", "gone"]);
    assert!(
        !merge.status.success(),
        "the modify/delete merge was expected to stop: {}",
        String::from_utf8_lossy(&merge.stderr)
    );
    assert!(
        w.project.join(".git/MERGE_HEAD").exists(),
        "the conflicted merge left no merge state"
    );
    fs::write(w.project.join(SHARED), "resolved by hand\n").unwrap();
    git(&w.project, &["add", SHARED]);
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m join"}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
}

/// SPEC-20261202-shared-file-guard-merge-commit AC-2 (REQ-2, REQ-3): with no merge in
/// progress, the plain commit of a staged shared file is refused with today's lease sentence.
#[test]
fn a_commit_outside_a_merge_still_refuses() {
    let w = World::new();
    fs::write(w.project.join(SHARED), "pub struct Profile2;\n").unwrap();
    git(&w.project, &["add", SHARED]);
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m test"}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
}

/// SPEC-20261202-shared-file-guard-merge-commit AC-2 (REQ-3): the `git add` of the shared file
/// is refused with today's lease sentence, unchanged.
#[test]
fn a_shared_file_add_still_refuses() {
    let w = World::new();
    fs::write(w.project.join(SHARED), "pub struct Profile2;\n").unwrap();
    let (decision, reason) = w.answer("Bash", json!({"command": format!("git add {SHARED}")}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
}

/// The merge base of the three-way cases: the shared file committed as five lines on `NeXT`,
/// so the sides of a join can each rewrite one region of it.
fn five_line_base(w: &World) {
    fs::write(
        w.project.join(SHARED),
        "line1\nline2\nline3\nline4\nline5\n",
    )
    .unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "five lines"]);
}

/// A checkout mid-merge of the shared file edited by both sides in different regions: `side`
/// rewrites line 2 off the five-line base, `NeXT` rewrites line 4, and the automatic three-way
/// merge stages both edits — content that matches neither head's version. No resolution is
/// staged by hand: the staged bytes are git's own merge result, the bytes
/// `git merge-tree --write-tree HEAD MERGE_HEAD` reproduces.
fn three_way_fixture(w: &World) {
    five_line_base(w);
    git(&w.project, &["checkout", "-q", "-b", "side"]);
    fs::write(
        w.project.join(SHARED),
        "line1\nline2-SIDE\nline3\nline4\nline5\n",
    )
    .unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "side change"]);
    git(&w.project, &["checkout", "-q", "NeXT"]);
    fs::write(
        w.project.join(SHARED),
        "line1\nline2\nline3\nline4-MAIN\nline5\n",
    )
    .unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "main change"]);
    git(&w.project, &["merge", "--no-commit", "side"]);
}

/// SPEC-20261203-shared-file-three-way-join AC-1 (REQ-1): in an in-progress merge whose staged
/// shared file holds git's own automatic three-way result — both sides edited different
/// regions, so the staged bytes match neither source head and only the merge-tree
/// recomputation produces them — the join commit is allowed without any lease.
#[test]
fn a_three_way_merged_shared_file_join_is_allowed_without_a_lease() {
    let w = World::new();
    three_way_fixture(&w);
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m join"}));
    assert_eq!(decision, "allow", "{reason}");
}

/// One comparable snapshot entry: the path, the kind, and — for a file only — its length and
/// full bytes.
type ComparableEntry = (String, &'static str, Option<(u64, Vec<u8>)>);

/// The HOME snapshot reduced to what the refusal must prove, with the hook engine's own
/// receipt folder cut out: `hook-dispatch` appends one `receipts/hook-engine.jsonl` deny line
/// under `<HOME state root>/projects/<project id>/receipts/` on every refused run
/// (`hook_engine::record_deny` through `hooks::append_receipt_line_in`), best effort and never
/// part of the answer, and creating that folder changes the folders above it. Files keep
/// their length and bytes in the comparison — the ledger the refusal read must come back byte
/// for byte as it was; folders are compared by presence, since a folder's length and
/// modification time move whenever a child is added or removed.
fn snapshot_outside_engine_receipts(home: &TempHome) -> Vec<ComparableEntry> {
    let receipts = moai_cli::home_root::path(home.path())
        .strip_prefix(home.path())
        .expect("the HOME state root sits under the HOME")
        .join("projects")
        .join("demo")
        .join("receipts");
    let receipts = receipts.to_string_lossy().into_owned();
    let prefix = format!("{receipts}/");
    home.snapshot()
        .into_iter()
        .filter(|e| e.path != receipts && !e.path.starts_with(&prefix))
        .map(|e| {
            let content = (e.kind == "file").then_some((e.len, e.bytes));
            (e.path, e.kind, content)
        })
        .collect()
}

/// SPEC-20261203-shared-file-three-way-join AC-2 (REQ-2): the same join staging with one hand
/// edited line restaged on top — staged bytes that differ from the merge-tree result — is
/// refused with the standing lease sentence, and the refusal changes nothing under the HOME
/// outside the engine receipt line the dispatch itself appends.
#[test]
fn a_hand_edited_line_in_the_join_still_refuses() {
    let w = World::new();
    three_way_fixture(&w);
    fs::write(
        w.project.join(SHARED),
        "line1\nline2-SIDE\nline3\nline4-MAIN-HAND\nline5\n",
    )
    .unwrap();
    git(&w.project, &["add", SHARED]);
    let before = snapshot_outside_engine_receipts(&w.home);
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m join"}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
    assert_eq!(
        snapshot_outside_engine_receipts(&w.home),
        before,
        "the denial wrote under the HOME outside the engine receipt line"
    );
}

/// SPEC-20261203-shared-file-three-way-join AC-3 (REQ-2, REQ-4): the joins the allowance must
/// never prove keep the standing lease sentence — a merge that conflicts because both sides
/// edited the same line (the path sits unmerged on stages 1..3, with no stage-0 entry), and an
/// octopus shape whose `MERGE_HEAD` holds a second source head line (written straight into the
/// git folder's file, the way `merge_head_names` reads it).
#[test]
fn a_conflicting_or_octopus_join_still_refuses() {
    // (a) Both sides edit the SAME line: the merge stops with the path unmerged.
    let w = World::new();
    five_line_base(&w);
    git(&w.project, &["checkout", "-q", "-b", "clash"]);
    fs::write(
        w.project.join(SHARED),
        "line1\nline2-SIDE\nline3\nline4\nline5\n",
    )
    .unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "clash change"]);
    git(&w.project, &["checkout", "-q", "NeXT"]);
    fs::write(
        w.project.join(SHARED),
        "line1\nline2-MAIN\nline3\nline4\nline5\n",
    )
    .unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "main change"]);
    let merge = fixture_git(&w.project, &["merge", "--no-commit", "clash"]);
    assert!(
        !merge.status.success(),
        "the same-line merge was expected to conflict: {}",
        String::from_utf8_lossy(&merge.stderr)
    );
    assert!(
        w.project.join(".git/MERGE_HEAD").exists(),
        "the conflicted merge left no merge state"
    );
    let stages = fixture_git(&w.project, &["ls-files", "--stage", SHARED]);
    assert!(
        stages.status.success(),
        "{}",
        String::from_utf8_lossy(&stages.stderr)
    );
    let listed = String::from_utf8_lossy(&stages.stdout);
    assert_eq!(
        listed.lines().count(),
        3,
        "the path is unmerged on stages 1..3, not staged on stage 0: {listed}"
    );
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m join"}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");

    // (b) Octopus: the same three-way staging with a second source head line appended into the
    // git folder's `MERGE_HEAD`. The second head is a real third side, committed before the
    // merge so that no checkout runs mid-merge.
    let w = World::new();
    five_line_base(&w);
    git(&w.project, &["checkout", "-q", "-b", "side"]);
    fs::write(
        w.project.join(SHARED),
        "line1\nline2-SIDE\nline3\nline4\nline5\n",
    )
    .unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "side change"]);
    git(&w.project, &["checkout", "-q", "NeXT"]);
    fs::write(
        w.project.join(SHARED),
        "line1\nline2\nline3\nline4-MAIN\nline5\n",
    )
    .unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "main change"]);
    git(&w.project, &["checkout", "-q", "-b", "third"]);
    fs::write(
        w.project.join(SHARED),
        "line1\nline2\nline3\nline4-MAIN\nline5-THIRD\n",
    )
    .unwrap();
    git(&w.project, &["commit", "-q", "-a", "-m", "third change"]);
    git(&w.project, &["checkout", "-q", "NeXT"]);
    git(&w.project, &["merge", "--no-commit", "side"]);
    let head = fixture_git(&w.project, &["rev-parse", "third"]);
    assert!(
        head.status.success(),
        "{}",
        String::from_utf8_lossy(&head.stderr)
    );
    let sha = String::from_utf8_lossy(&head.stdout).trim().to_string();
    assert_eq!(sha.len(), 40, "{sha}");
    let merge_head = w.project.join(".git/MERGE_HEAD");
    let first = fs::read_to_string(&merge_head).unwrap();
    fs::write(&merge_head, format!("{}\n{sha}\n", first.trim_end())).unwrap();
    let (decision, reason) = w.answer("Bash", json!({"command": "git commit -m join"}));
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains("card line-lease"), "{reason}");
    assert!(reason.contains(SHARED), "{reason}");
}
