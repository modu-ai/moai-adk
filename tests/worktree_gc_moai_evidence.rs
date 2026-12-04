//! SPEC-20261204-worktree-gc-moai-evidence: a landed worktree whose only leftover is moai's
//! own evidence (a `target/check-affected-<head12>/` receipt folder) is a `remove` candidate
//! whose `evidence_moves` name the reports-folder destination, and `worktree-remove-apply`
//! moves the bytes there before it removes the worktree. One human file keeps today's skip; a
//! process working inside keeps the worktree with `process_in_use`. Every case runs the real
//! binary on a temporary repository; the process and open-file table is the one a debug build
//! reads from `MOAI_TEST_PROCESS_TABLE`. The remove candidate and the apply are written first
//! (RED): today the plan answers `skip` with `ignored_files_outside_build_output` and the
//! apply removes nothing.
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
        let dir = wt.join("target").join(format!("check-affected-{head12}"));
        write(&dir.join("01-ledger.log"), "ledger tests ran\n");
        write(&dir.join("summary.txt"), &receipt_line(&base12, &head12));
        age(&wt, 30);
        (wt, head12)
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
