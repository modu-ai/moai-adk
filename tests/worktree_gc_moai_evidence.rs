//! SPEC-20261204-worktree-gc-moai-evidence: a landed worktree whose only leftover is moai's
//! own evidence (a `target/check-affected-<head12>/` receipt folder) is a `remove` candidate
//! whose `evidence_moves` name the reports-folder destination, and `worktree-remove-apply`
//! moves the bytes there before it removes the worktree. One human file keeps today's skip; a
//! process working inside keeps the worktree with `process_in_use`. Every case runs the real
//! binary on a temporary repository; the process and open-file table is the one a debug build
//! reads from `MOAI_TEST_PROCESS_TABLE`. The remove candidate and the apply are written first
//! (RED): today the plan answers `skip` with `ignored_files_outside_build_output` and the
//! apply removes nothing. The tests below the first four pin the remaining SPEC cases against
//! the committed behavior and are green on arrival: the wrong-head receipt (AC-4), the audit
//! class both ways (AC-5), the submit class (REQ-1), the taken destination name (REQ-3, D-3)
//! and the recovery of a removal that fails after the moves ran (REQ-3, D-4).
#![cfg(unix)]
mod common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SESSION: &str = "aaaaaaaa-0000-4000-8000-00000000000a";

/// A 64-hex code that is never the plan's real digest: the keep tests hand it to
/// `worktree-remove-apply` on purpose — the answer must be the stale-plan refusal of the
/// digest gate, taken before any write, and nothing may be written.
const NO_SUCH_DIGEST: &str = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef";

/// The five gate-log names `moai card submit` leaves in `target/submit-<head12>/` — the
/// exactly-shape rule the submit class of the evidence classifier reads.
const SUBMIT_GATES: [&str; 5] = [
    "01-diff_check.log",
    "02-fmt.log",
    "03-ops_rustfmt.log",
    "04-tables.log",
    "05-trailers.log",
];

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

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Sets the modification time of every path the change age reads to `days` days ago, so the
/// worktree sits far outside the recent-change window of a plan run at the real now.
fn age(wt: &Path, days: u64) {
    let at = SystemTime::now() - Duration::from_secs(days * 86_400);
    let gitdir = PathBuf::from(git(wt, &["rev-parse", "--absolute-git-dir"]));
    let target = wt.join("target");
    for p in [
        gitdir.join("index"),
        gitdir.join("HEAD"),
        gitdir.join("logs/HEAD"),
        wt.to_path_buf(),
        target.clone(),
        target.join("debug"),
        target.join("debug/deps"),
        target.join("debug/incremental"),
    ] {
        if let Ok(f) = fs::File::open(&p) {
            f.set_modified(at).unwrap();
        }
    }
}

fn entry<'a>(plan: &'a Value, path: &Path) -> &'a Value {
    let want = path.to_str().unwrap();
    plan["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            let p = c["path"].as_str().unwrap();
            p == want || want.ends_with(&format!("/{p}"))
        })
        .unwrap_or_else(|| panic!("no candidate {want}: {plan}"))
}

fn reasons(e: &Value) -> Vec<String> {
    e["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap().to_string())
        .collect()
}

/// The one line `moai check affected` leaves in a receipt's `summary.txt` (the shape
/// `check_affected::summary_line_full` writes): the base and head words first, the step words
/// in step order and `result=PASS` last, so the receipt word rules read it as a genuine PASS
/// receipt of `head12`; the base names an ancestor commit of the fixture repository.
fn receipt_line(base12: &str, head12: &str) -> String {
    format!(
        "check-affected base={base12} head={head12} targets=285 scans=listed:224 \
         test-threads=5 diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0 test=0 \
         result=PASS\n"
    )
}

struct Fx {
    home: TempHome,
    project: PathBuf,
}

/// A registered project: a git repository on `main` with one commit and the branch `integ`.
/// The primary holds one state-folder report the differing-copy case changes one byte of.
fn fixture() -> Fx {
    let home = TempHome::new();
    let project = fs::canonicalize(home.project("demo")).unwrap();
    ledger::register(home.path(), "demo").unwrap();
    git(&project, &["init", "-q", "-b", "main"]);
    fs::write(
        project.join(".gitignore"),
        format!("/{}/\ntarget/\n/.claude/\n", moai_cli::PROJECT_STATE_DIR),
    )
    .unwrap();
    fs::write(project.join("a.txt"), "a\n").unwrap();
    write(
        &project.join(moai_cli::PROJECT_STATE_DIR).join("shared.md"),
        "shared report\n",
    );
    git(&project, &["add", ".gitignore", "a.txt"]);
    git(&project, &["commit", "-q", "-m", "init"]);
    git(&project, &["branch", "integ"]);
    Fx { home, project }
}

impl Fx {
    fn place(&self, name: &str) -> PathBuf {
        self.project.join(".claude/worktrees").join(name)
    }

    /// `git worktree add -b lane/<name> <at> integ`: no commit made in it yet.
    fn fresh(&self, name: &str, at: &Path) -> PathBuf {
        git(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &format!("lane/{name}"),
                at.to_str().unwrap(),
                "integ",
            ],
        );
        at.to_path_buf()
    }

    /// A worktree with one commit of its own that `integ` took by a fast-forward.
    fn landed_at(&self, name: &str, at: &Path) -> PathBuf {
        let wt = self.fresh(name, at);
        write(&wt.join(format!("{name}.txt")), "work\n");
        git(&wt, &["add", &format!("{name}.txt")]);
        git(&wt, &["commit", "-q", "-m", name]);
        let head = git(&wt, &["rev-parse", "HEAD"]);
        git(&self.project, &["update-ref", "refs/heads/integ", &head]);
        wt
    }

    fn landed(&self, name: &str) -> PathBuf {
        self.landed_at(name, &self.place(name))
    }

    /// A landed worktree whose only leftover is one genuine check-affected receipt folder: a
    /// step log and the one-line summary of its head, where `<head12>` is both the folder's
    /// suffix and the summary's `head=`, the base is the head's parent commit, and the whole
    /// worktree sits far outside the recent-change window. Returns the worktree and `head12`.
    fn landed_with_receipt(&self, name: &str) -> (PathBuf, String) {
        let wt = self.landed(name);
        let head = git(&wt, &["rev-parse", "HEAD"]);
        let head12 = head.get(..12).unwrap_or(head.as_str()).to_string();
        let base = git(&wt, &["rev-parse", "HEAD~1"]);
        let base12 = base.get(..12).unwrap_or(base.as_str()).to_string();
        self.receipt_folder(&wt, &head12, &base12);
        age(&wt, 30);
        (wt, head12)
    }

    /// [`Fx::landed_with_receipt`] with cargo-owned build output (`target/debug/` and its
    /// `.cargo-lock`) beside the receipt: the shape of a real lane worktree, so a recovered
    /// census reads build output rather than an emptied `target/`.
    fn landed_with_build_and_receipt(&self, name: &str) -> (PathBuf, String) {
        let wt = self.landed(name);
        write(&wt.join("target/debug/.cargo-lock"), "");
        let head = git(&wt, &["rev-parse", "HEAD"]);
        let head12 = head.get(..12).unwrap_or(head.as_str()).to_string();
        let base = git(&wt, &["rev-parse", "HEAD~1"]);
        let base12 = base.get(..12).unwrap_or(base.as_str()).to_string();
        self.receipt_folder(&wt, &head12, &base12);
        age(&wt, 30);
        (wt, head12)
    }

    /// Writes `target/check-affected-<head12>/` into `wt`: one step log and the genuine
    /// one-line summary of `head12` whose base names `base12`.
    fn receipt_folder(&self, wt: &Path, head12: &str, base12: &str) {
        let dir = wt.join("target").join(format!("check-affected-{head12}"));
        write(&dir.join("01-ledger.log"), "ledger tests ran\n");
        write(&dir.join("summary.txt"), &receipt_line(base12, head12));
    }

    /// A landed worktree whose only leftover is one `target/audit-<folder>/` folder holding
    /// the given `findings.json` bytes, aged outside the recent-change window.
    fn landed_with_audit(&self, name: &str, folder: &str, findings: &str) -> (PathBuf, PathBuf) {
        let wt = self.landed(name);
        let findings_path = wt.join("target").join(folder).join("findings.json");
        write(&findings_path, findings);
        age(&wt, 30);
        (wt, findings_path)
    }

    /// Writes `target/submit-<suffix>/` into `wt` with exactly the five gate logs as empty
    /// files, the shape `moai card submit` leaves.
    fn submit_folder(&self, wt: &Path, suffix: &str) {
        let dir = wt.join("target").join(format!("submit-{suffix}"));
        for gate in SUBMIT_GATES {
            write(&dir.join(gate), "");
        }
    }

    /// A landed worktree whose only leftover is a `target/submit-<suffix>/` folder of the
    /// given suffix, aged outside the recent-change window.
    fn landed_with_submit(&self, name: &str, suffix: &str) -> PathBuf {
        let wt = self.landed(name);
        self.submit_folder(&wt, suffix);
        age(&wt, 30);
        wt
    }

    /// [`Fx::landed_with_submit`] with the worktree's own landed head as the suffix — the
    /// commit `integ` fast-forwarded to, an ancestor of the integration tip.
    fn landed_with_submit_of_head(&self, name: &str) -> (PathBuf, String) {
        let wt = self.landed(name);
        let head = git(&wt, &["rev-parse", "HEAD"]);
        let suffix = head.get(..12).unwrap_or(head.as_str()).to_string();
        self.submit_folder(&wt, &suffix);
        age(&wt, 30);
        (wt, suffix)
    }

    /// The project's reports folder in the temporary HOME, resolved the way the product
    /// resolves it (`home_workdir::reports_dir`), never spelled by hand here.
    fn reports(&self) -> PathBuf {
        moai_cli::home_workdir::reports_dir(self.home.path(), &self.project).unwrap()
    }

    /// Runs the binary from the temporary HOME (outside every worktree) with `table` as the
    /// process and open-file table, and returns the raw outcome.
    fn run_raw(&self, args: &[&str], table: &str) -> std::process::Output {
        self.home
            .command(args)
            .current_dir(self.home.path())
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("MOAI_TEST_PROCESS_TABLE", table)
            .output()
            .expect("run moai")
    }

    /// [`Fx::run_raw`] with the answer parsed as a JSON envelope.
    fn moai(&self, args: &[&str], table: &str) -> Value {
        let out = self.run_raw(args, table);
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "not JSON: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    }

    /// The read-only plan of the place, with the real now as its clock: the aged fixtures of a
    /// case sit far outside the recent window, the fresh ones inside it.
    fn plan_with(&self, table: &str, extra: &[&str]) -> Value {
        let at = now().to_string();
        let mut args = vec![
            "worktree-remove-plan",
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
        ];
        args.extend_from_slice(extra);
        let v = self.moai(&args, table);
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    fn plan(&self) -> Value {
        self.plan_with("empty", &[])
    }

    /// [`Fx::plan`] at an explicit plan clock through the `--now-unix` seam: the recovery
    /// preview of a worktree whose newest change is the refused apply's own move reads as
    /// outside the recent window only on a moved clock, so the test borrows the seam instead
    /// of sleeping through the window.
    fn plan_at(&self, now_unix: u64) -> Value {
        let at = now_unix.to_string();
        let args = [
            "worktree-remove-plan",
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
        ];
        let v = self.moai(&args, "empty");
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    /// The apply of `plan` with `digest` as the confirm code: the whole envelope.
    fn apply_digest(&self, plan: &Value, digest: &str, table: &str) -> Value {
        let at = plan["now_unix"].as_u64().unwrap().to_string();
        let args = [
            "worktree-remove-apply",
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
            "--plan-digest",
            digest,
            "--permission-reference",
            "fixture-approved",
        ];
        self.moai(&args, table)
    }

    /// The apply of `plan` with the plan's own code.
    fn apply(&self, plan: &Value, table: &str) -> Value {
        let digest = plan["plan_digest"].as_str().unwrap().to_string();
        self.apply_digest(plan, &digest, table)
    }

    /// A process table file with the given lines.
    fn table(&self, lines: &str) -> String {
        let at = self.home.path().join("process-table");
        fs::write(&at, lines).unwrap();
        at.to_str().unwrap().to_string()
    }

    fn registered(&self, wt: &Path) -> bool {
        git(&self.project, &["worktree", "list", "--porcelain"])
            .lines()
            .any(|l| l == format!("worktree {}", wt.display()))
    }
}

// ---- AC-1: a genuine receipt folder alone is a remove candidate with its evidence move

// SPEC-20261204-worktree-gc-moai-evidence AC-1
#[test]
fn an_evidence_only_worktree_is_a_remove_candidate_whose_moves_name_the_reports_destination() {
    let fx = fixture();
    let (wt, head12) = fx.landed_with_receipt("receipt-only");

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    let moves = e["evidence_moves"]
        .as_array()
        .unwrap_or_else(|| panic!("no evidence_moves on the remove candidate: {e}"));
    assert_eq!(moves.len(), 1, "{e}");
    let mv = &moves[0];
    let dest = mv["destination"]
        .as_str()
        .unwrap_or_else(|| panic!("evidence move without a destination: {mv}"));
    assert!(
        Path::new(dest).ends_with(format!(
            "worktree-evidence/receipt-only/target/check-affected-{head12}"
        )),
        "{dest} does not end with the evidence destination layout: {mv}"
    );
    assert!(
        Path::new(dest).starts_with(fx.reports()),
        "{dest} is not under the reports folder {:?}: {mv}",
        fx.reports()
    );
    let source = mv["source"]
        .as_str()
        .unwrap_or_else(|| panic!("evidence move without a source: {mv}"));
    assert!(
        Path::new(source).ends_with(format!("target/check-affected-{head12}")),
        "{source} does not name the receipt folder: {mv}"
    );
}

// ---- AC-1: one human file keeps the skip the plan answers today

// SPEC-20261204-worktree-gc-moai-evidence AC-1
#[test]
fn one_human_file_keeps_the_evidence_worktree_skipped() {
    let fx = fixture();
    let (wt, _head12) = fx.landed_with_receipt("with-human");
    // A differing copy of the primary's same-named file, one byte changed (the hygiene
    // pattern): a human file the cleaner must never call evidence.
    write(
        &wt.join(moai_cli::PROJECT_STATE_DIR).join("shared.md"),
        "shared reporX\n",
    );

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    let rs = reasons(e);
    assert!(
        rs.contains(&"untracked_files".to_string())
            || rs.contains(&"ignored_files_outside_build_output".to_string()),
        "{rs:?} names neither untracked_files nor ignored_files_outside_build_output: {e}"
    );
    assert!(
        wt.join(moai_cli::PROJECT_STATE_DIR)
            .join("shared.md")
            .is_file(),
        "the human file was taken: {e}"
    );
    assert!(fx.registered(&wt), "{e}");
}

// ---- AC-2: the apply moves the evidence bytes and removes the worktree

// SPEC-20261204-worktree-gc-moai-evidence AC-2
#[test]
fn apply_moves_the_evidence_bytes_and_removes_the_worktree() {
    let fx = fixture();
    let (wt, head12) = fx.landed_with_receipt("evidence-move");
    let dir = wt.join("target").join(format!("check-affected-{head12}"));
    let summary = fs::read(dir.join("summary.txt")).unwrap();
    let log = fs::read(dir.join("01-ledger.log")).unwrap();

    let plan = fx.plan();
    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    let dest = fx
        .reports()
        .join("worktree-evidence/evidence-move/target")
        .join(format!("check-affected-{head12}"));
    assert_eq!(
        fs::read(dest.join("summary.txt")).unwrap_or_default(),
        summary,
        "summary.txt did not arrive byte-identical at {:?}: {applied}",
        dest.join("summary.txt")
    );
    assert_eq!(
        fs::read(dest.join("01-ledger.log")).unwrap_or_default(),
        log,
        "01-ledger.log did not arrive byte-identical: {applied}"
    );
    assert!(!wt.exists(), "the worktree stayed on disk: {applied}");
    assert!(!fx.registered(&wt), "{applied}");
}

// ---- AC-3: a process working inside keeps the worktree

// SPEC-20261204-worktree-gc-moai-evidence AC-3
#[test]
fn a_process_working_inside_keeps_the_evidence_worktree() {
    let fx = fixture();
    let (wt, head12) = fx.landed_with_receipt("busy-evidence");
    let summary = wt
        .join("target")
        .join(format!("check-affected-{head12}"))
        .join("summary.txt");
    // A process works inside the worktree: the injected table is the seam the debug build
    // reads instead of the machine's real process table.
    let table = fx.table(&format!("cwd {}\n", wt.display()));
    let plan = fx.plan_with(&table, &[]);
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&"process_in_use".to_string()), "{e}");

    // Nothing is removable, so any code is stale against the recomputed plan: the apply
    // refuses and nothing on disk changes.
    let applied = fx.apply_digest(&plan, NO_SUCH_DIGEST, &table);
    assert_eq!(applied["ok"], json!(false), "{applied}");
    assert!(summary.is_file(), "the receipt was taken: {applied}");
    assert!(fx.registered(&wt), "{applied}");
}

// ---- AC-4: a receipt folder whose summary names another head stays a human kept entry

// SPEC-20261204-worktree-gc-moai-evidence AC-4
#[test]
fn a_summary_naming_another_head_keeps_the_receipt_worktree_skipped() {
    let fx = fixture();
    let wt = fx.landed("wrong-head");
    let head = git(&wt, &["rev-parse", "HEAD"]);
    let head12 = head.get(..12).unwrap_or(head.as_str()).to_string();
    let base = git(&wt, &["rev-parse", "HEAD~1"]);
    let base12 = base.get(..12).unwrap_or(base.as_str()).to_string();
    let dir = wt.join("target").join(format!("check-affected-{head12}"));
    write(&dir.join("01-ledger.log"), "ledger tests ran\n");
    // Every word rule is genuine and the base names a real commit; only the summary's `head=`
    // names another commit than the folder's suffix — that mismatch alone must keep the skip.
    write(
        &dir.join("summary.txt"),
        &receipt_line(&base12, "0123456789ab"),
    );
    age(&wt, 30);

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    let rs = reasons(e);
    assert!(
        rs.contains(&"ignored_files_outside_build_output".to_string()),
        "{rs:?} does not name ignored_files_outside_build_output: {e}"
    );
    assert!(
        e["evidence_moves"].is_null(),
        "a skipped entry carries evidence moves: {e}"
    );
    assert!(
        plan["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["action"] != json!("remove")),
        "the plan still answers a remove candidate: {plan}"
    );
    assert!(
        dir.join("summary.txt").is_file(),
        "the receipt was taken: {e}"
    );
    assert!(fx.registered(&wt), "{e}");
}

// ---- AC-5: a schema-valid findings folder is evidence of the audit kind

// SPEC-20261204-worktree-gc-moai-evidence AC-5 (REQ-1 audit class)
#[test]
fn a_schema_valid_audit_folder_is_evidence_of_the_audit_kind() {
    let fx = fixture();
    let (wt, _findings) = fx.landed_with_audit(
        "audit-ok",
        "audit-q1",
        r#"{"schema_version":1,"findings":[{"id":"F1"}]}"#,
    );

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    let moves = e["evidence_moves"]
        .as_array()
        .unwrap_or_else(|| panic!("no evidence_moves on the remove candidate: {e}"));
    assert_eq!(moves.len(), 1, "{e}");
    assert_eq!(moves[0]["kind"], json!("audit"), "{e}");
    let dest = moves[0]["destination"]
        .as_str()
        .unwrap_or_else(|| panic!("evidence move without a destination: {e}"));
    assert!(
        Path::new(dest).ends_with("worktree-evidence/audit-ok/target/audit-q1"),
        "{dest} does not end with the evidence destination layout: {e}"
    );
    assert!(
        Path::new(dest).starts_with(fx.reports()),
        "{dest} is not under the reports folder {:?}: {e}",
        fx.reports()
    );
    let source = moves[0]["source"]
        .as_str()
        .unwrap_or_else(|| panic!("evidence move without a source: {e}"));
    assert!(
        Path::new(source).ends_with("target/audit-q1"),
        "{source} does not name the findings folder: {e}"
    );
}

// ---- AC-5: findings outside the review-check schema keep the skip

// SPEC-20261204-worktree-gc-moai-evidence AC-5 (REQ-1 audit class)
#[test]
fn audit_findings_outside_the_schema_keep_the_worktree_skipped() {
    let fx = fixture();
    let findings = r#"{"schema_version":2,"findings":[]}"#;
    let (wt, findings_path) = fx.landed_with_audit("audit-bad", "audit-q2", findings);

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    let rs = reasons(e);
    assert!(
        rs.contains(&"ignored_files_outside_build_output".to_string()),
        "{rs:?} does not name ignored_files_outside_build_output: {e}"
    );
    assert!(
        e["evidence_moves"].is_null(),
        "a skipped entry carries evidence moves: {e}"
    );
    assert_eq!(
        fs::read(&findings_path).unwrap(),
        findings.as_bytes(),
        "the findings file was taken: {e}"
    );
    assert!(fx.registered(&wt), "{e}");
}

// ---- REQ-1: the submit class by ancestor and the five gate-log shapes

// SPEC-20261204-worktree-gc-moai-evidence REQ-1 (submit class, AC-1's verify module)
#[test]
fn a_submit_folder_of_the_landed_head_is_evidence_of_the_submit_kind() {
    let fx = fixture();
    let (wt, suffix) = fx.landed_with_submit_of_head("submit-ok");

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    let moves = e["evidence_moves"]
        .as_array()
        .unwrap_or_else(|| panic!("no evidence_moves on the remove candidate: {e}"));
    assert_eq!(moves.len(), 1, "{e}");
    assert_eq!(moves[0]["kind"], json!("submit"), "{e}");
    let dest = moves[0]["destination"]
        .as_str()
        .unwrap_or_else(|| panic!("evidence move without a destination: {e}"));
    assert!(
        Path::new(dest).ends_with(format!(
            "worktree-evidence/submit-ok/target/submit-{suffix}"
        )),
        "{dest} does not end with the evidence destination layout: {e}"
    );
    assert!(
        Path::new(dest).starts_with(fx.reports()),
        "{dest} is not under the reports folder {:?}: {e}",
        fx.reports()
    );
    let source = moves[0]["source"]
        .as_str()
        .unwrap_or_else(|| panic!("evidence move without a source: {e}"));
    assert!(
        Path::new(source).ends_with(format!("target/submit-{suffix}")),
        "{source} does not name the submit folder: {e}"
    );
}

// SPEC-20261204-worktree-gc-moai-evidence REQ-1 (submit class, AC-1's verify module)
#[test]
fn a_submit_folder_off_the_integration_line_keeps_the_worktree_skipped() {
    let fx = fixture();
    // Hash-shaped but naming no commit of the fixture repository, so the ancestor rule fails
    // no matter the folder's shape.
    let wt = fx.landed_with_submit("submit-off", "deadbeef1234");

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    let rs = reasons(e);
    assert!(
        rs.contains(&"ignored_files_outside_build_output".to_string()),
        "{rs:?} does not name ignored_files_outside_build_output: {e}"
    );
    assert!(
        e["evidence_moves"].is_null(),
        "a skipped entry carries evidence moves: {e}"
    );
    assert!(
        wt.join("target")
            .join("submit-deadbeef1234")
            .join("01-diff_check.log")
            .is_file(),
        "the submit folder was taken: {e}"
    );
    assert!(fx.registered(&wt), "{e}");
}

// ---- REQ-3, D-3: a taken destination name refuses the entry and keeps the worktree

// SPEC-20261204-worktree-gc-moai-evidence AC-2 (REQ-3)
#[test]
fn a_taken_destination_name_refuses_the_entry_and_keeps_the_worktree() {
    let fx = fixture();
    let (wt, head12) = fx.landed_with_receipt("dest-refused");
    let dir = wt.join("target").join(format!("check-affected-{head12}"));
    let summary = fs::read(dir.join("summary.txt")).unwrap();
    let dest = fx
        .reports()
        .join("worktree-evidence/dest-refused/target")
        .join(format!("check-affected-{head12}"));
    let planted = dest.join("summary.txt");
    fs::create_dir_all(&dest).unwrap();
    fs::write(&planted, b"planted bytes\n").unwrap();

    let plan = fx.plan();
    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(applied["result"]["status"], json!("partial"), "{applied}");
    let rows = applied["result"]["results"]
        .as_array()
        .unwrap_or_else(|| panic!("no results in the answer: {applied}"));
    assert_eq!(rows.len(), 1, "{applied}");
    assert_eq!(rows[0]["action"], json!("remove"), "{applied}");
    assert_eq!(rows[0]["status"], json!("refused"), "{applied}");
    let detail = rows[0]["detail"]
        .as_str()
        .unwrap_or_else(|| panic!("refusal without a detail: {applied}"));
    assert!(
        detail.contains("destination name exists"),
        "{detail} does not name the taken destination name: {applied}"
    );
    assert!(
        detail.contains(planted.to_str().unwrap()),
        "{detail} does not name the destination {planted:?}: {applied}"
    );

    // The entry refuses before anything is written for it: the planted bytes stand, the
    // receipt stays whole in the worktree, and the worktree is still registered.
    assert_eq!(
        fs::read(&planted).unwrap(),
        b"planted bytes\n".to_vec(),
        "the planted destination was overwritten: {applied}"
    );
    assert_eq!(
        fs::read(dir.join("summary.txt")).unwrap(),
        summary,
        "the receipt was taken despite the refusal: {applied}"
    );
    assert!(
        !dest.join("01-ledger.log").exists(),
        "the entry moved partially: {applied}"
    );
    assert!(fx.registered(&wt), "{applied}");
}

// ---- REQ-3, D-4: a removal that fails after the moves keeps the evidence and recovers

// SPEC-20261204-worktree-gc-moai-evidence REQ-3 (AC-2's verify module)
//
// The seam is git's own removal guard: `git worktree remove` without `--force` refuses a
// worktree whose own admin area (`git rev-parse --absolute-git-dir`) holds a `modules`
// directory — git's submodule guard and its documented false positive (the state a clone
// keeps after it once hosted a submodule) — and it refuses before deleting anything, so the
// worktree stays whole after the moves ran. The plan never reads that admin-area directory,
// so the plan and the recomputed plan agree and every re-check ahead of the moves passes.
// The module's own seams cannot produce this order: the process/open-file table and a fresh
// untracked file each refuse the entry in the re-check, before any move.
// @cc:careful the refusal depends on that git guard reading `modules` in the worktree's own
// admin area; if git changes it, this test fails at the `partial` assertion and the seam
// needs a real populated submodule instead.
#[test]
fn a_refused_removal_after_the_moves_recovers_as_a_plain_remove() {
    let fx = fixture();
    let (wt, head12) = fx.landed_with_build_and_receipt("half-move");
    let gitdir = PathBuf::from(git(&wt, &["rev-parse", "--absolute-git-dir"]));
    fs::create_dir_all(gitdir.join("modules")).unwrap();
    let dir = wt.join("target").join(format!("check-affected-{head12}"));
    let summary = fs::read(dir.join("summary.txt")).unwrap();
    let log = fs::read(dir.join("01-ledger.log")).unwrap();
    let dest = fx
        .reports()
        .join("worktree-evidence/half-move/target")
        .join(format!("check-affected-{head12}"));

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(
        e["evidence_moves"].as_array().map(Vec::len),
        Some(1),
        "the precondition changed: {e}"
    );

    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(applied["result"]["status"], json!("partial"), "{applied}");
    let rows = applied["result"]["results"]
        .as_array()
        .unwrap_or_else(|| panic!("no results in the answer: {applied}"));
    assert_eq!(rows.len(), 1, "{applied}");
    assert_eq!(rows[0]["action"], json!("remove"), "{applied}");
    assert_eq!(
        rows[0]["status"],
        json!("failed"),
        "the removal command's refusal is the answer's failed class: {applied}"
    );
    let detail = rows[0]["detail"]
        .as_str()
        .unwrap_or_else(|| panic!("failure without a detail: {applied}"));
    assert!(
        detail.contains("git worktree remove refused"),
        "{detail} does not name the refused removal: {applied}"
    );

    // The moves ran: the receipt arrived byte-identical at the destination and its source
    // tree is gone, while the worktree itself stayed whole on disk and registered.
    assert_eq!(
        fs::read(dest.join("summary.txt")).unwrap_or_default(),
        summary,
        "summary.txt did not arrive byte-identical at {:?}: {applied}",
        dest.join("summary.txt")
    );
    assert_eq!(
        fs::read(dest.join("01-ledger.log")).unwrap_or_default(),
        log,
        "01-ledger.log did not arrive byte-identical: {applied}"
    );
    assert!(
        !dir.exists(),
        "the receipt stayed in the worktree: {applied}"
    );
    assert!(wt.exists(), "the worktree was removed: {applied}");
    assert!(fx.registered(&wt), "{applied}");

    // The recovery: a preview of the recovered state — the plan clock moved past the
    // recent-change and empty-keep windows the move itself opens, both pre-existing guards —
    // answers a plain remove with no evidence moves left: the kept entries are gone.
    let recovered = fx.plan_at(now() + 9_000);
    let e = entry(&recovered, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert!(
        e["evidence_moves"].is_null(),
        "the recovered state still carries evidence moves: {e}"
    );
    assert!(
        reasons(e).is_empty(),
        "{:?} reasons on a plain remove candidate: {e}",
        reasons(e)
    );
}

// ---- REQ-5, REQ-8, AC-6: the landing cleanup sweep over the preserved place -----------------
//
// In production `card land` drives the landing cleanup; these fixtures drive the same seam the
// cleanup module exposes — `worktree_cleanup::run` with `Trigger::Landing`, the exact entry
// `card land` calls (`tests/worktree_cleanup_triggers.rs` drives the same seam). The plan and
// the apply under the answer are the pair the cleanup itself runs, so the sweep is exercised
// as it ships, not through a re-planned copy. The process HOME points at the fixture's
// temporary home while the cleanup runs (the plan reads worktree locations and card claims
// through the HOME it is started with), one fixture at a time under a lock so tests sharing a
// process never point HOME at another fixture's folder.

static SWEEP_HOME_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

const SWEEP_S1: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const SWEEP_S2: &str = "bbbbbbbb-0000-4000-8000-00000000000b";

/// The landing-cleanup seam over an [`Fx`] fixture.
struct SweepCase {
    fx: Fx,
    _lock: std::sync::MutexGuard<'static, ()>,
    taken: u32,
}

impl SweepCase {
    fn new() -> SweepCase {
        let lock = SWEEP_HOME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let fx = fixture();
        std::env::set_var("HOME", fx.home.path());
        SweepCase {
            fx,
            _lock: lock,
            taken: 0,
        }
    }

    /// A card whose reservation names `wt`, taken by `session`.
    fn card(&mut self, wt: &Path, session: &str) -> String {
        self.taken += 1;
        let scope = format!("sweep-apps/{}/", self.taken);
        let p = self.fx.project.to_str().unwrap();
        let added = self.moai(
            session,
            &[
                "card",
                "add",
                "--title",
                "t",
                "--ac",
                "fixture",
                "--scope",
                &scope,
                "--project",
                p,
            ],
        );
        let name = added["result"]["name"].as_str().unwrap().to_string();
        self.moai(session, &["card", "ready", &name, "--project", p]);
        self.moai(
            session,
            &[
                "card",
                "take",
                &name,
                "--worktree",
                wt.to_str().unwrap(),
                "--project",
                p,
            ],
        );
        name
    }

    /// Ends the reservation, the way a landing's close ends its card's reservations.
    fn release(&self, name: &str) {
        let p = self.fx.project.to_str().unwrap();
        self.moai(
            SWEEP_S1,
            &["card", "release", name, "--generation", "1", "--project", p],
        );
    }

    /// Runs the binary from the fixture home as `session`, with an empty process table.
    fn moai(&self, session: &str, args: &[&str]) -> Value {
        let out = self
            .fx
            .home
            .command(args)
            .current_dir(self.fx.home.path())
            .env("CLAUDE_CODE_SESSION_ID", session)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("MOAI_TEST_PROCESS_TABLE", "empty")
            .output()
            .expect("run moai");
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "not JSON: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(v["ok"], json!(true), "{args:?}: {v}");
        v
    }

    /// The landing cleanup of `card`'s worktrees — the seam `card land` calls.
    fn clean(&self, card: &str) -> Value {
        moai_cli::worktree_cleanup::run(
            &self.fx.project,
            self.fx.home.path(),
            &moai_cli::worktree_cleanup::Request {
                card_id: card.trim_start_matches("C-").parse().unwrap(),
                integration_ref: "integ",
                trigger: moai_cli::worktree_cleanup::Trigger::Landing,
            },
        )
    }
}

/// The completed cases' worktree shape: a landed worktree in the claude place whose `target/`
/// holds the declared build output (`target/debug/`, a real cargo profile folder with files)
/// beside kept evidence (`target/check-affected-<head12>/` and a `target/notes.md` note).
/// Not aged — a case that sits outside the recent window calls [`age`] itself.
fn built_with_kept(fx: &Fx, name: &str) -> (PathBuf, String) {
    let wt = fx.landed(name);
    let head = git(&wt, &["rev-parse", "HEAD"]);
    let head12 = head.get(..12).unwrap_or(head.as_str()).to_string();
    let base = git(&wt, &["rev-parse", "HEAD~1"]);
    let base12 = base.get(..12).unwrap_or(base.as_str()).to_string();
    write(&wt.join("target/debug/.cargo-lock"), "");
    write(&wt.join("target/debug/deps/lib_gc.rlib"), "bytes");
    fx.receipt_folder(&wt, &head12, &base12);
    write(&wt.join("target/notes.md"), "lane notes\n");
    (wt, head12)
}

fn sweep_entry<'a>(sweep: &'a Value, path: &Path) -> &'a Value {
    let want = path.to_str().unwrap();
    sweep["worktrees"]
        .as_array()
        .unwrap_or_else(|| panic!("no sweep worktrees: {sweep}"))
        .iter()
        .find(|w| {
            w["path"]
                .as_str()
                .is_some_and(|p| p == want || want.ends_with(&format!("/{p}")))
        })
        .unwrap_or_else(|| panic!("no sweep entry for {want}: {sweep}"))
}

/// Nothing was freed and every kept entry stands: the shared tail of the four keep cases.
fn sweep_kept(got: &Value, sweep: &Value, e: &Value, wt: &Path, why: &str) {
    assert_eq!(got["error"], Value::Null, "{got}");
    assert!(sweep["error"].is_null(), "{got}");
    assert_eq!(e["action"], json!("skip"), "{sweep}");
    assert!(
        reasons(e).contains(&why.to_string()),
        "{why} not in {:?}: {sweep}",
        reasons(e)
    );
    assert_eq!(e["status"], json!("not_acted"), "{sweep}");
    assert_eq!(e["trim_bytes"], json!(0), "{sweep}");
    assert_eq!(e["trim_files"], json!(0), "{sweep}");
    assert_eq!(sweep["trim_bytes"], json!(0), "{sweep}");
    assert_eq!(sweep["trim_files"], json!(0), "{sweep}");
    assert!(
        wt.join("target/debug").is_dir(),
        "the build folder was taken: {sweep}"
    );
    assert!(
        wt.join("target/notes.md").is_file(),
        "the note was taken: {sweep}"
    );
}

// SPEC-20261204-worktree-gc-moai-evidence AC-6 (REQ-5, REQ-8): the completed case — the sweep
// frees the declared build output, keeps the receipt and the note, and never removes the
// worktree.
#[test]
fn the_sweep_frees_the_declared_build_output_and_keeps_the_evidence_and_notes() {
    let mut sc = SweepCase::new();
    let (wt, head12) = built_with_kept(&sc.fx, "gc-done");
    age(&wt, 30);
    let card = sc.card(&wt, SWEEP_S1);
    sc.release(&card);

    let got = sc.clean(&card);
    assert_eq!(got["error"], Value::Null, "{got}");
    // The own-card pass still answers today's skip for a worktree of the preserved place; the
    // sweep is the pass that acts on it.
    assert_eq!(got["worktrees"][0]["action"], json!("skip"), "{got}");
    let sweep = &got["sweep"];
    assert!(sweep["error"].is_null(), "{got}");
    let e = sweep_entry(sweep, &wt);
    assert_eq!(e["action"], json!("trim"), "{sweep}");
    assert_eq!(e["status"], json!("trimmed"), "{sweep}");
    assert_eq!(e["reasons"], json!([]), "{sweep}");
    assert!(
        e["trim_bytes"]
            .as_u64()
            .unwrap_or_else(|| panic!("no freed bytes: {sweep}"))
            > 0,
        "{sweep}"
    );
    assert!(
        e["trim_files"]
            .as_u64()
            .unwrap_or_else(|| panic!("no freed file count: {sweep}"))
            > 0,
        "{sweep}"
    );
    assert_eq!(sweep["trim_bytes"], e["trim_bytes"], "{sweep}");
    assert_eq!(sweep["trim_files"], e["trim_files"], "{sweep}");

    // Trim, never remove: the build folder went, every kept entry and the worktree itself
    // stayed.
    assert!(!wt.join("target/debug").exists(), "{sweep}");
    assert!(
        wt.join("target/notes.md").is_file(),
        "the note was taken: {sweep}"
    );
    assert!(
        wt.join("target")
            .join(format!("check-affected-{head12}"))
            .join("summary.txt")
            .is_file(),
        "the receipt was taken: {sweep}"
    );
    assert!(
        wt.is_dir() && sc.fx.registered(&wt),
        "the worktree was removed: {sweep}"
    );
}

// SPEC-20261204-worktree-gc-moai-evidence AC-6 (REQ-5, REQ-7): the active case — the newest
// change sits inside the recent window, which the sweep keeps (it marks nothing `settled`).
#[test]
fn the_sweep_keeps_a_worktree_with_a_recent_change() {
    let mut sc = SweepCase::new();
    let (wt, _head12) = built_with_kept(&sc.fx, "gc-active");
    let card = sc.card(&wt, SWEEP_S1);
    sc.release(&card);

    let got = sc.clean(&card);
    let sweep = &got["sweep"];
    let e = sweep_entry(sweep, &wt);
    sweep_kept(&got, sweep, e, &wt, "recent_change");
    assert!(sc.fx.registered(&wt), "{sweep}");
}

// SPEC-20261204-worktree-gc-moai-evidence AC-6 (REQ-5, REQ-7): the dirty case — an uncommitted
// tracked edit keeps the worktree whole.
#[test]
fn the_sweep_keeps_a_worktree_with_a_tracked_change() {
    let mut sc = SweepCase::new();
    let (wt, _head12) = built_with_kept(&sc.fx, "gc-dirty");
    age(&wt, 30);
    fs::write(wt.join("a.txt"), "changed\n").unwrap();
    let card = sc.card(&wt, SWEEP_S1);
    sc.release(&card);

    let got = sc.clean(&card);
    let sweep = &got["sweep"];
    let e = sweep_entry(sweep, &wt);
    sweep_kept(&got, sweep, e, &wt, "tracked_changes");
    assert!(sc.fx.registered(&wt), "{sweep}");
}

// SPEC-20261204-worktree-gc-moai-evidence AC-6 (REQ-5, REQ-7): the in-review case — a live
// card reservation naming the worktree keeps it.
#[test]
fn the_sweep_keeps_a_worktree_with_a_live_claim() {
    let mut sc = SweepCase::new();
    let (wt, _head12) = built_with_kept(&sc.fx, "gc-claim");
    age(&wt, 30);
    let landed = sc.card(&wt, SWEEP_S1);
    sc.release(&landed);
    sc.card(&wt, SWEEP_S2);

    let got = sc.clean(&landed);
    let sweep = &got["sweep"];
    let e = sweep_entry(sweep, &wt);
    sweep_kept(&got, sweep, e, &wt, "live_claim");
    assert!(sc.fx.registered(&wt), "{sweep}");
}

// SPEC-20261204-worktree-gc-moai-evidence AC-6 (REQ-5, REQ-7): the aborted-recovery case — the
// reservation ended but the head is not merged, so the sweep keeps everything.
#[test]
fn the_sweep_keeps_a_worktree_whose_head_is_not_merged() {
    let mut sc = SweepCase::new();
    let wt = sc.fx.fresh("gc-recover", &sc.fx.place("gc-recover"));
    write(&wt.join("gc-recover.txt"), "work\n");
    git(&wt, &["add", "gc-recover.txt"]);
    git(&wt, &["commit", "-q", "-m", "not on integ"]);
    write(&wt.join("target/debug/.cargo-lock"), "");
    write(&wt.join("target/debug/deps/lib_gc.rlib"), "bytes");
    write(&wt.join("target/notes.md"), "lane notes\n");
    age(&wt, 30);
    let card = sc.card(&wt, SWEEP_S1);
    sc.release(&card);

    let got = sc.clean(&card);
    let sweep = &got["sweep"];
    let e = sweep_entry(sweep, &wt);
    sweep_kept(&got, sweep, e, &wt, "not_merged");
    assert!(sc.fx.registered(&wt), "{sweep}");
}

// ---- SPEC-20261221-gc-plan-merged-clean REQ-9: a lane's notes folder moves to the reports folder

// SPEC-20261221-gc-plan-merged-clean AC-7
#[test]
fn lane_notes_of_a_settled_merged_worktree_move_before_the_removal() {
    let fx = fixture();
    let wt = fx.landed("notes");
    write(&wt.join("target/audit/note.md"), "lane note\n");
    write(&wt.join("target/audit/sub/log.txt"), "lane log\n");
    age(&wt, 30);

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(e["evidence_kinds"], json!(["lane_notes"]), "{e}");
    let moves = e["evidence_moves"].as_array().unwrap();
    assert_eq!(moves.len(), 1, "{e}");
    assert_eq!(moves[0]["source"], json!("target/audit"), "{e}");

    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    let dest = fx.reports().join("worktree-evidence/notes/target/audit");
    assert_eq!(
        fs::read_to_string(dest.join("note.md")).unwrap_or_else(|e| panic!("{e}: {applied}")),
        "lane note\n"
    );
    assert_eq!(
        fs::read_to_string(dest.join("sub/log.txt")).unwrap_or_else(|e| panic!("{e}: {applied}")),
        "lane log\n"
    );
    assert!(!wt.exists(), "the worktree stayed: {applied}");
}

// SPEC-20261221-gc-plan-merged-clean AC-7: a link or a nested clone inside the folder, and a head
// the integration line lacks, keep today's skip.
#[test]
fn lane_notes_with_a_link_a_nested_clone_or_an_unmerged_head_stay_skipped() {
    let fx = fixture();
    let linked = fx.landed("linked");
    write(&linked.join("target/audit/note.md"), "note\n");
    std::os::unix::fs::symlink("../../a.txt", linked.join("target/audit/link")).unwrap();
    age(&linked, 30);
    let cloned = fx.landed("cloned");
    write(&cloned.join("target/audit/note.md"), "note\n");
    git(&cloned.join("target/audit"), &["init", "-q"]);
    age(&cloned, 30);
    let unmerged = fx.landed("unmerged");
    write(&unmerged.join("more.txt"), "more\n");
    git(&unmerged, &["add", "more.txt"]);
    git(&unmerged, &["commit", "-q", "-m", "not landed"]);
    write(&unmerged.join("target/audit/note.md"), "note\n");
    age(&unmerged, 30);

    let plan = fx.plan();
    for wt in [&linked, &cloned, &unmerged] {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{e}");
        assert!(wt.join("target/audit/note.md").is_file(), "{e}");
    }
    assert!(
        reasons(entry(&plan, &unmerged)).contains(&"not_merged".to_string()),
        "{plan}"
    );
}

// ---- SPEC-20261222-worktree-remove-merged-records: the records a merged worktree still holds are
// moved to the reports folder, then the worktree is removed

/// `(name, head12, base12)` of a landed worktree: what its receipt folder and summary name.
fn landed_heads(fx: &Fx, name: &str) -> (PathBuf, String, String) {
    let wt = fx.landed(name);
    let head = git(&wt, &["rev-parse", "HEAD"]);
    let base = git(&wt, &["rev-parse", "HEAD~1"]);
    (wt, head[..12].to_string(), base[..12].to_string())
}

/// The destination of the moved entry `rel` of the worktree `name`.
fn moved(fx: &Fx, name: &str, rel: &str) -> PathBuf {
    fx.reports().join("worktree-evidence").join(name).join(rel)
}

fn move_sources(e: &Value) -> Vec<String> {
    e["evidence_moves"]
        .as_array()
        .unwrap_or_else(|| panic!("no evidence_moves: {e}"))
        .iter()
        .map(|m| m["source"].as_str().unwrap().to_string())
        .collect()
}

fn assert_kept(plan: &Value, wt: &Path) {
    let e = entry(plan, wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(
        reasons(e).contains(&"ignored_files_outside_build_output".to_string()),
        "{e}"
    );
    assert!(e["evidence_moves"].is_null(), "{e}");
}

fn link(to: &str, at: &Path) {
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(to, at).unwrap();
}

mod receipt_forms {
    use super::*;

    /// A landed worktree with today's receipt, `summary` replacing its summary tail and `extra`
    /// written into the receipt folder. Returns the worktree and the folder's relative path.
    fn receipt(fx: &Fx, name: &str, tail: &str, extra: &[&str]) -> (PathBuf, String) {
        let (wt, head12, base12) = landed_heads(fx, name);
        fx.receipt_folder(&wt, &head12, &base12);
        let rel = format!("target/check-affected-{head12}");
        if !tail.is_empty() {
            let line = receipt_line(&base12, &head12);
            write(
                &wt.join(&rel).join("summary.txt"),
                &format!("{}{tail}\n", line.trim_end()),
            );
        }
        for file in extra {
            write(&wt.join(&rel).join(file), "record\n");
        }
        (wt, rel)
    }

    // SPEC-20261222-worktree-remove-merged-records AC-1 (REQ-1, REQ-2)
    #[test]
    fn receipt_forms_of_each_new_shape_are_moved_and_the_worktree_removed() {
        let fx = fixture();
        let cases: [(&str, &str, &[&str]); 6] = [
            ("art", "", &["actions-artifacts/run/card-check/summary.txt"]),
            ("osart", "", &["os-artifacts/os-windows-head/05-test.log"]),
            ("merged", "", &["merged-01.log"]),
            ("label", "", &["05-bash_n_tools_local-rc1.sh.log"]),
            ("reused", " reused_of=/t/out", &[]),
            ("waited", " reused_of=/t/out reuse_wait=3", &[]),
        ];
        let made: Vec<(PathBuf, String)> = cases
            .iter()
            .map(|(name, tail, extra)| receipt(&fx, name, tail, extra))
            .collect();
        for (wt, _) in &made {
            age(wt, 30);
        }

        let plan = fx.plan();
        for (wt, rel) in &made {
            let e = entry(&plan, wt);
            assert_eq!(e["action"], json!("remove"), "{e}");
            assert_eq!(e["evidence_kinds"], json!(["check_affected"]), "{e}");
            assert_eq!(move_sources(e), std::slice::from_ref(rel), "{e}");
        }
        let applied = fx.apply(&plan, "empty");
        assert_eq!(applied["ok"], json!(true), "{applied}");
        for ((name, _, extra), (wt, rel)) in cases.iter().zip(&made) {
            let dest = moved(&fx, name, rel);
            assert!(dest.join("summary.txt").is_file(), "{name}: {applied}");
            for file in *extra {
                assert_eq!(
                    fs::read_to_string(dest.join(file))
                        .unwrap_or_else(|e| panic!("{name} {file}: {e}: {applied}")),
                    "record\n"
                );
            }
            assert!(!wt.exists(), "{name} stayed: {applied}");
        }
    }

    // AC-1 (REQ-3)
    #[test]
    fn receipt_forms_with_a_link_a_git_entry_or_an_unnamed_entry_stay() {
        let fx = fixture();
        let (linked, rel) = receipt(&fx, "linked", "", &["actions-artifacts/a.txt"]);
        link(
            "../../../a.txt",
            &linked.join(&rel).join("actions-artifacts/away"),
        );
        let (stand_in, rel) = receipt(&fx, "stand-in", "", &["merged-01.log"]);
        link(
            "../../../a.txt",
            &stand_in.join(&rel).join("windows-stand-ins/cc"),
        );
        let (cloned, _) = receipt(&fx, "cloned", "", &["os-artifacts/side/.git/HEAD"]);
        let (link_log, rel) = receipt(&fx, "link-log", "", &[]);
        link("../../a.txt", &link_log.join(&rel).join("merged-02.log"));
        let (unnamed, _) = receipt(&fx, "unnamed", "", &["merged-01.log", "local-check.log"]);
        let (short, _) = receipt(&fx, "short", "", &["merged-1.log"]);
        let (flat, _) = receipt(&fx, "flat", "", &["actions-artifacts"]);
        let (other_word, _) = receipt(&fx, "other-word", " reused_of=/t/out extra=1", &[]);
        let (two_results, _) = receipt(&fx, "two-results", " result=FAIL reused_of=/t/out", &[]);
        let all = [
            linked,
            stand_in,
            cloned,
            link_log,
            unnamed,
            short,
            flat,
            other_word,
            two_results,
        ];
        for wt in &all {
            age(wt, 30);
        }

        let plan = fx.plan();
        for wt in &all {
            assert_kept(&plan, wt);
        }
    }

    // AC-1 (REQ-4): beside disposable files a new form is moved, never dropped with them.
    #[test]
    fn receipt_forms_beside_disposable_files_are_moved_not_deleted() {
        let fx = fixture();
        let (art, art_rel) = receipt(&fx, "mixed-art", "", &["actions-artifacts/a.txt"]);
        let (reused, reused_rel) = receipt(&fx, "mixed-reused", " reused_of=/t/out", &[]);
        for wt in [&art, &reused] {
            let cache = wt.join("target/flycheck0/stderr");
            write(&cache, "cache\n");
            // The disposable file is dated too: the recent-change guard reads it, `age` does not.
            let month_ago = SystemTime::now() - Duration::from_secs(30 * 86_400);
            fs::File::open(&cache)
                .unwrap()
                .set_modified(month_ago)
                .unwrap();
            age(wt, 30);
        }

        let plan = fx.plan();
        for (wt, rel) in [(&art, &art_rel), (&reused, &reused_rel)] {
            let e = entry(&plan, wt);
            assert_eq!(e["action"], json!("remove"), "{e}");
            assert_eq!(move_sources(e), std::slice::from_ref(rel), "{e}");
            assert_eq!(e["disposable_rules"], json!(["flycheck_cache"]), "{e}");
        }
        let applied = fx.apply(&plan, "empty");
        assert_eq!(applied["ok"], json!(true), "{applied}");
        for (name, wt, rel) in [
            ("mixed-art", &art, &art_rel),
            ("mixed-reused", &reused, &reused_rel),
        ] {
            assert!(
                moved(&fx, name, rel).join("summary.txt").is_file(),
                "{applied}"
            );
            assert!(!wt.exists(), "{applied}");
        }
    }
}

mod loose_files {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    // SPEC-20261222-worktree-remove-merged-records AC-2 (REQ-5, REQ-6)
    #[test]
    fn loose_files_in_target_are_moved_and_the_worktree_removed() {
        let fx = fixture();
        let wt = fx.landed("loose");
        write(&wt.join("target/debug/.cargo-lock"), "");
        let files = ["out.json", "run.log", "audit-note.md"];
        for file in files {
            write(&wt.join("target").join(file), &format!("{file}\n"));
        }
        fs::set_permissions(wt.join("target/run.log"), fs::Permissions::from_mode(0o666)).unwrap();
        age(&wt, 30);

        let plan = fx.plan();
        let e = entry(&plan, &wt);
        assert_eq!(e["action"], json!("remove"), "{e}");
        assert_eq!(
            e["evidence_kinds"],
            json!(["lane_notes", "lane_notes", "lane_notes"]),
            "{e}"
        );
        let applied = fx.apply(&plan, "empty");
        assert_eq!(applied["ok"], json!(true), "{applied}");
        for file in files {
            let dest = moved(&fx, "loose", &format!("target/{file}"));
            assert_eq!(
                fs::read_to_string(&dest).unwrap_or_else(|e| panic!("{file}: {e}: {applied}")),
                format!("{file}\n")
            );
            let mode = fs::metadata(&dest).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "{file}: {mode:o}");
        }
        assert!(!wt.exists(), "{applied}");
        assert!(!fx.registered(&wt), "{applied}");
    }

    // AC-2 (REQ-6)
    #[test]
    fn loose_files_with_a_taken_destination_name_are_refused_and_stay() {
        let fx = fixture();
        let wt = fx.landed("taken");
        write(&wt.join("target/note.md"), "lane note\n");
        age(&wt, 30);
        let planted = moved(&fx, "taken", "target/note.md");
        write(&planted, "planted\n");

        let plan = fx.plan();
        let applied = fx.apply(&plan, "empty");
        assert_eq!(applied["result"]["status"], json!("partial"), "{applied}");
        let detail = applied["result"]["results"][0]["detail"]
            .as_str()
            .unwrap_or_else(|| panic!("{applied}"));
        assert!(detail.contains("destination name exists"), "{applied}");
        assert_eq!(fs::read_to_string(&planted).unwrap(), "planted\n");
        assert_eq!(
            fs::read_to_string(wt.join("target/note.md")).unwrap(),
            "lane note\n"
        );
        assert!(fx.registered(&wt), "{applied}");
    }

    // AC-2 (REQ-7): a link or a special file beside loose files, a linked `target`, and a file
    // git tracks under `target/` keep the worktree.
    #[test]
    fn loose_files_beside_a_link_a_pipe_a_linked_target_or_a_tracked_file_stay() {
        let fx = fixture();
        let linked = fx.landed("linked-file");
        write(&linked.join("target/note.md"), "note\n");
        link("../a.txt", &linked.join("target/away"));
        let piped = fx.landed("piped");
        write(&piped.join("target/note.md"), "note\n");
        assert!(std::process::Command::new("mkfifo")
            .arg(piped.join("target/pipe"))
            .status()
            .unwrap()
            .success());

        let outside = fx.home.path().join("outside");
        write(&outside.join("target"), "not the worktree's\n");
        write(&outside.join("note.md"), "not the worktree's\n");
        let linked_target = fx.landed("linked-target");
        write(&fx.project.join(".git/info/exclude"), "target\n");
        std::os::unix::fs::symlink(&outside, linked_target.join("target")).unwrap();

        let tracked = fx.fresh("tracked", &fx.place("tracked"));
        write(&tracked.join("target/kept.txt"), "tracked\n");
        git(&tracked, &["add", "-f", "target/kept.txt"]);
        git(&tracked, &["commit", "-q", "-m", "tracked"]);
        let head = git(&tracked, &["rev-parse", "HEAD"]);
        git(&fx.project, &["update-ref", "refs/heads/integ", &head]);
        for wt in [&linked, &piped, &linked_target, &tracked] {
            age(wt, 30);
        }

        let plan = fx.plan();
        for wt in [&linked, &piped, &linked_target] {
            let e = entry(&plan, wt);
            assert_eq!(e["action"], json!("skip"), "{e}");
            assert!(e["evidence_moves"].is_null(), "{e}");
        }
        assert_kept(&plan, &tracked);
        assert!(outside.join("target").is_file());
    }

    // AC-2 (REQ-7): a `.git` mark directly in `target/` is no record, as a file or a folder.
    #[test]
    fn loose_files_beside_a_git_mark_stay() {
        let fx = fixture();
        let file = fx.landed("git-file");
        write(&file.join("target/.git"), "gitdir: elsewhere\n");
        let folder = fx.landed("git-folder");
        write(&folder.join("target/.git/HEAD"), "ref\n");
        for wt in [&file, &folder] {
            write(&wt.join("target/note.md"), "note\n");
            age(wt, 30);
        }

        let plan = fx.plan();
        for wt in [&file, &folder] {
            assert_kept(&plan, wt);
        }
    }

    // AC-2 (REQ-7): git reports nothing for a `target` link it tracks, so only the check of
    // `target` itself keeps the file the link leads to.
    #[test]
    fn loose_files_behind_a_tracked_target_link_stay() {
        let fx = fixture();
        let outside = fx.home.path().join("outside");
        write(&outside.join("target"), "not the worktree's\n");
        let wt = fx.fresh("committed-link", &fx.place("committed-link"));
        std::os::unix::fs::symlink(&outside, wt.join("target")).unwrap();
        git(&wt, &["add", "-f", "target"]);
        git(&wt, &["commit", "-q", "-m", "link"]);
        let head = git(&wt, &["rev-parse", "HEAD"]);
        git(&fx.project, &["update-ref", "refs/heads/integ", &head]);
        // `age` follows the link, so the file behind it and the link itself are dated here.
        for at in [outside.join("target"), wt.join("target")] {
            assert!(std::process::Command::new("touch")
                .args(["-h", "-t", "202001010000"])
                .arg(&at)
                .status()
                .unwrap()
                .success());
        }
        age(&wt, 30);

        let plan = fx.plan();
        assert_kept(&plan, &wt);
        assert_eq!(
            fs::read_to_string(outside.join("target")).unwrap(),
            "not the worktree's\n"
        );
    }
}

mod audit_notes {
    use super::*;

    // SPEC-20261222-worktree-remove-merged-records AC-3 (REQ-8)
    #[test]
    fn audit_notes_without_findings_are_moved() {
        let fx = fixture();
        let wt = fx.landed("audit-notes");
        write(&wt.join("target/audit-q/clippy.log"), "log\n");
        write(&wt.join("target/audit-q/repro/a.rs"), "fn main() {}\n");
        age(&wt, 30);

        let plan = fx.plan();
        let e = entry(&plan, &wt);
        assert_eq!(e["action"], json!("remove"), "{e}");
        assert_eq!(e["evidence_kinds"], json!(["lane_notes"]), "{e}");
        let applied = fx.apply(&plan, "empty");
        assert_eq!(applied["ok"], json!(true), "{applied}");
        let dest = moved(&fx, "audit-notes", "target/audit-q");
        assert_eq!(
            fs::read_to_string(dest.join("repro/a.rs"))
                .unwrap_or_else(|e| panic!("{e}: {applied}")),
            "fn main() {}\n"
        );
        assert!(!wt.exists(), "{applied}");
    }

    // AC-3 (REQ-9)
    #[test]
    fn audit_notes_with_another_schema_a_link_or_a_git_entry_stay() {
        let fx = fixture();
        let valid = r#"{"schema_version":1,"findings":[]}"#;
        let (schema, _) =
            fx.landed_with_audit("schema", "audit-a", r#"{"schema_version":2,"findings":[]}"#);
        let linked = fx.landed("note-link");
        write(&linked.join("target/audit-b/note.md"), "note\n");
        link("../../a.txt", &linked.join("target/audit-b/away"));
        let cloned = fx.landed("note-git");
        write(&cloned.join("target/audit-c/repro/.git/HEAD"), "ref\n");
        let linked_findings = fx.landed("findings-link");
        write(&linked_findings.join("target/audit-d/real.json"), valid);
        link(
            "real.json",
            &linked_findings.join("target/audit-d/findings.json"),
        );
        let (with_link, _) = fx.landed_with_audit("findings-beside-link", "audit-e", valid);
        link("../../a.txt", &with_link.join("target/audit-e/away"));
        for wt in [&linked, &cloned, &linked_findings, &with_link] {
            age(wt, 30);
        }

        let plan = fx.plan();
        for wt in [&schema, &linked, &cloned, &linked_findings, &with_link] {
            assert_kept(&plan, wt);
        }
    }
}

mod unmerged_records {
    use super::*;

    // SPEC-20261222-worktree-remove-merged-records AC-4 (D-3 = A): a gate-log folder of a head
    // off the integration line stays, submit and summary-less check folders alike.
    #[test]
    fn unmerged_records_stay_skipped() {
        let fx = fixture();
        let submit = fx.landed_with_submit("off-submit", "deadbeef1234");
        let check = fx.landed("off-check");
        write(
            &check.join("target/check-affected-deadbeef1234/01-fmt.log"),
            "",
        );
        age(&check, 30);

        let plan = fx.plan();
        for wt in [&submit, &check] {
            assert_kept(&plan, wt);
        }
    }
}

// SPEC-20261231-landing-cleanup-same-rules: one rule set for the landing and the removal
// preview. The receipt classifier always moves, never disposes (D-1); a `.run-<n>` folder and a
// `docs/` excerpt are records too (REQ-6); a taken destination name keeps the worktree and both
// files (REQ-5).
mod shared_rules {
    use super::*;

    /// Ignores the leftovers the shared rules take, through the common exclude file.
    fn ignore_leftovers(fx: &Fx, names: &[&str]) {
        let at = fx.project.join(".git/info/exclude");
        let mut rules = fs::read_to_string(&at).unwrap_or_default();
        for name in names {
            if !rules.contains(name) {
                rules.push_str(name);
                rules.push('\n');
            }
        }
        fs::write(&at, rules).unwrap();
    }

    /// Sets one file's modification time `days` back, so the preview's change-age window does
    /// not keep the worktree for a leftover the fixture wrote after [`Fx::landed_with_receipt`].
    fn age_one(path: &Path, days: u64) {
        let at = SystemTime::now() - Duration::from_secs(days * 86_400);
        fs::File::open(path).unwrap().set_modified(at).unwrap();
    }

    #[test]
    fn shared_rules_a_check_result_beside_disposable_files_is_moved_not_deleted() {
        let fx = fixture();
        ignore_leftovers(&fx, &["CLAUDE.local.md"]);
        let (wt, head12) = fx.landed_with_receipt("shared-move");
        write(&wt.join("CLAUDE.local.md"), "mine\n");
        age_one(&wt.join("CLAUDE.local.md"), 30);
        age(&wt, 30);
        let summary = fs::read(
            wt.join("target")
                .join(format!("check-affected-{head12}"))
                .join("summary.txt"),
        )
        .unwrap();

        let plan = fx.plan();
        let e = entry(&plan, &wt);
        assert_eq!(e["action"], json!("remove"), "{e}");
        let moves = e["evidence_moves"].as_array().expect("evidence_moves");
        assert_eq!(moves.len(), 1, "{e}");
        assert_eq!(moves[0]["kind"], json!("check_affected"), "{e}");

        let applied = fx.apply(&plan, "empty");
        assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
        let dest = fx
            .reports()
            .join("worktree-evidence/shared-move/target")
            .join(format!("check-affected-{head12}"));
        assert_eq!(
            fs::read(dest.join("summary.txt")).unwrap_or_default(),
            summary,
            "the receipt did not arrive at the reports folder: {applied}"
        );
        assert!(!wt.exists(), "{applied}");
        assert!(!fx.registered(&wt), "{applied}");
        assert!(
            !fx.reports()
                .join("worktree-evidence/shared-move/CLAUDE.local.md")
                .exists(),
            "a disposable file moved like a record: {applied}"
        );
    }

    #[test]
    fn shared_rules_a_run_folder_and_a_docs_file_are_moved() {
        let fx = fixture();
        ignore_leftovers(&fx, &["docs/decisions-2026-11-08.md"]);
        let (wt, head12) = fx.landed_with_receipt("shared-run-docs");
        write(
            &wt.join(format!(
                "target/check-affected-{head12}.run-1/summary-copy.txt"
            )),
            "copy\n",
        );
        write(
            &wt.join("docs/decisions-2026-11-08.md"),
            "- the lane's line\n",
        );
        age_one(
            &wt.join(format!(
                "target/check-affected-{head12}.run-1/summary-copy.txt"
            )),
            30,
        );
        age_one(&wt.join("docs/decisions-2026-11-08.md"), 30);
        age(&wt, 30);

        let plan = fx.plan();
        let e = entry(&plan, &wt);
        assert_eq!(e["action"], json!("remove"), "{e}");
        let kinds = e["evidence_kinds"].as_array().expect("evidence_kinds");
        assert!(
            kinds.contains(&json!("lane_notes")),
            "the .run-1 record: {e}"
        );
        assert!(kinds.contains(&json!("docs_copy")), "the docs record: {e}");

        let applied = fx.apply(&plan, "empty");
        assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
        let base = fx.reports().join("worktree-evidence/shared-run-docs");
        assert!(
            base.join(format!(
                "target/check-affected-{head12}.run-1/summary-copy.txt"
            ))
            .is_file(),
            "{applied}"
        );
        assert_eq!(
            fs::read_to_string(base.join("docs/decisions-2026-11-08.md")).unwrap_or_default(),
            "- the lane's line\n",
            "{applied}"
        );
        assert!(!wt.exists(), "{applied}");
    }

    #[test]
    fn shared_rules_a_taken_destination_name_keeps_the_worktree_and_both_files() {
        let fx = fixture();
        ignore_leftovers(&fx, &["CLAUDE.local.md"]);
        let (wt, head12) = fx.landed_with_receipt("shared-taken");
        write(&wt.join("CLAUDE.local.md"), "mine\n");
        age_one(&wt.join("CLAUDE.local.md"), 30);
        age(&wt, 30);
        let taken = fx
            .reports()
            .join("worktree-evidence/shared-taken/target")
            .join(format!("check-affected-{head12}/summary.txt"));
        write(&taken, "an earlier record\n");

        let plan = fx.plan();
        assert_eq!(entry(&plan, &wt)["action"], json!("remove"), "{plan}");
        let applied = fx.apply(&plan, "empty");
        let first = &applied["result"]["results"][0];
        println!(
            "the taken destination: {} ({})",
            first["status"], first["detail"]
        );
        assert_eq!(first["status"], json!("refused"), "{applied}");
        assert!(wt.is_dir() && fx.registered(&wt), "{applied}");
        assert!(
            wt.join("target")
                .join(format!("check-affected-{head12}"))
                .join("summary.txt")
                .is_file(),
            "the receipt was taken: {applied}"
        );
        assert!(wt.join("CLAUDE.local.md").is_file(), "{applied}");
        assert_eq!(
            fs::read_to_string(&taken).unwrap(),
            "an earlier record\n",
            "{applied}"
        );
    }
}
