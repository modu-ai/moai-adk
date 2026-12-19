//! SPEC-20261219-merged-branch-gc: `worktree-remove-apply` deletes the merged branch of a worktree
//! it removed, with `git branch -d` and the `branch-gc` rules, and reports a `branch` entry per
//! removed worktree. Every case runs the real binary on a temporary repository under a temporary
//! HOME; no real branch, ledger or remote of this clone is read or touched. A few cases put a
//! recording `git` first on PATH: it logs each call and, right before `git worktree prune` (after
//! the removals, before the branch plan), runs a hook script the case wrote, so a state the branch
//! plan must judge fresh (a moved tip, a new reservation, an unreadable ledger) can appear exactly
//! between the two steps.
#![cfg(unix)]
mod common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SESSION: &str = "cccccccc-0000-4000-8000-00000000000c";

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

/// `text` inside single quotes, for the shell.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Sets the modification time of every path the change age reads to 30 days ago, so the worktree
/// sits far outside the recent-change window of a plan run at the real now.
fn age(wt: &Path) {
    let at = SystemTime::now() - Duration::from_secs(30 * 86_400);
    let gitdir = PathBuf::from(git(wt, &["rev-parse", "--absolute-git-dir"]));
    for p in [
        gitdir.join("index"),
        gitdir.join("HEAD"),
        gitdir.join("logs/HEAD"),
        wt.to_path_buf(),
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

struct Fx {
    home: TempHome,
    project: PathBuf,
}

/// A registered project: a git repository on `main` with one commit and the branch `integ`.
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
    git(&project, &["add", ".gitignore", "a.txt"]);
    git(&project, &["commit", "-q", "-m", "init"]);
    // The integration branch is checked out in the primary checkout, as in the real project:
    // `git branch -d` judges a branch against the checked-out HEAD, so a merged branch is only
    // deletable once the checked-out branch holds it too.
    git(&project, &["checkout", "-q", "-b", "integ"]);
    Fx { home, project }
}

/// A `git` that logs every call and runs the hook script right before `git worktree prune`.
struct FakeGit {
    bin: PathBuf,
    log: PathBuf,
    hook: PathBuf,
}

impl FakeGit {
    /// The calls made so far, one line each.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The hook script the next prune runs.
    fn hook(&self, script: &str) {
        fs::write(&self.hook, script).unwrap();
    }

    /// Whether any call ran the git subcommand `branch`.
    fn ran_branch_command(&self) -> bool {
        self.calls()
            .iter()
            .any(|line| line.split(' ').any(|word| word == "branch"))
    }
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

    /// A worktree with one commit of its own that `integ` took by a fast-forward, aged.
    fn landed(&self, name: &str) -> PathBuf {
        let wt = self.fresh(name, &self.place(name));
        write(&wt.join(format!("{name}.txt")), "work\n");
        git(&wt, &["add", &format!("{name}.txt")]);
        git(&wt, &["commit", "-q", "-m", name]);
        let head = git(&wt, &["rev-parse", "HEAD"]);
        git(&self.project, &["update-ref", "refs/heads/integ", &head]);
        age(&wt);
        wt
    }

    /// A worktree of the place on the existing branch `branch`, aged.
    fn on_branch(&self, name: &str, branch: &str) -> PathBuf {
        let at = self.place(name);
        git(
            &self.project,
            &["worktree", "add", "-q", at.to_str().unwrap(), branch],
        );
        age(&at);
        at
    }

    fn tip(&self, branch: &str) -> String {
        git(&self.project, &["rev-parse", "--verify", branch])
    }

    /// The local branch names, sorted.
    fn branches(&self) -> Vec<String> {
        let mut names: Vec<String> = git(
            &self.project,
            &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
        )
        .lines()
        .map(str::to_string)
        .collect();
        names.sort();
        names
    }

    fn registered(&self, wt: &Path) -> bool {
        git(&self.project, &["worktree", "list", "--porcelain"])
            .lines()
            .any(|l| l == format!("worktree {}", wt.display()))
    }

    fn fake_git(&self) -> FakeGit {
        let root = self.home.path().join("fake-git");
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let log = root.join("calls.log");
        let hook = root.join("hook.sh");
        let real = common::git::git_executable();
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> {log}\ncase \" $* \" in\n  *\" worktree prune \"*) if [ -f {hook} ]; then . {hook}; fi ;;\nesac\nexec {real} \"$@\"\n",
            log = quoted(log.to_str().unwrap()),
            hook = quoted(hook.to_str().unwrap()),
            real = quoted(real.to_str().unwrap()),
        );
        common::write_executable(&bin.join("git"), &script);
        FakeGit { bin, log, hook }
    }

    /// Runs the binary from the temporary HOME (outside every worktree), with the folder `bin`
    /// first on PATH when given, and the empty process table.
    fn moai(&self, args: &[&str], bin: Option<&FakeGit>) -> Value {
        let mut path = std::env::var_os("PATH").unwrap_or_default();
        if let Some(fake) = bin {
            let mut dirs = vec![fake.bin.clone()];
            dirs.extend(std::env::split_paths(&path));
            path = std::env::join_paths(dirs).unwrap();
        }
        let out = self
            .home
            .command(args)
            .current_dir(self.home.path())
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .env("PATH", path)
            .env("MOAI_TEST_PROCESS_TABLE", "empty")
            .output()
            .expect("run moai");
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "not JSON: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    }

    /// The read-only plan of the place with the real now as its clock.
    fn plan(&self) -> Value {
        let at = now().to_string();
        let v = self.moai(
            &[
                "worktree-remove-plan",
                self.project.to_str().unwrap(),
                "--integration-ref",
                "integ",
                "--now-unix",
                &at,
            ],
            None,
        );
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    /// The apply of `plan` with the plan's own code: the whole envelope.
    fn apply_with(&self, plan: &Value, bin: Option<&FakeGit>) -> Value {
        let at = plan["now_unix"].as_u64().unwrap().to_string();
        self.moai(
            &[
                "worktree-remove-apply",
                self.project.to_str().unwrap(),
                "--integration-ref",
                "integ",
                "--now-unix",
                &at,
                "--plan-digest",
                plan["plan_digest"].as_str().unwrap(),
                "--permission-reference",
                "fixture-approved",
            ],
            bin,
        )
    }

    fn apply(&self, plan: &Value) -> Value {
        let applied = self.apply_with(plan, None);
        assert_eq!(applied["ok"], json!(true), "{applied}");
        applied
    }

    /// The apply of the given `--line` arguments with `digest` as the confirm code.
    fn apply_lines(&self, lines: &[String], digest: &str, bin: Option<&FakeGit>) -> Value {
        let at = now().to_string();
        let mut args: Vec<&str> = vec![
            "worktree-remove-apply",
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
        ];
        for line in lines {
            args.push("--line");
            args.push(line);
        }
        args.extend([
            "--plan-digest",
            digest,
            "--permission-reference",
            "fixture-approved",
        ]);
        self.moai(&args, bin)
    }

    /// A ready card that is not taken yet; returns its name.
    fn ready_card(&self) -> String {
        let project = self.project.to_str().unwrap();
        let moai = |args: &[&str]| {
            let v = self.moai(args, None);
            assert_eq!(v["ok"], json!(true), "{v}");
            v
        };
        let added = moai(&[
            "card",
            "add",
            "--title",
            "t",
            "--ac",
            "fixture",
            "--scope",
            "src/x.rs",
            "--project",
            project,
        ]);
        let name = added["result"]["name"].as_str().unwrap().to_string();
        moai(&["card", "ready", &name, "--project", project]);
        name
    }
}

/// The result row of `path` in an applied answer.
fn row<'a>(applied: &'a Value, path: &str) -> &'a Value {
    applied["result"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["path"] == json!(path))
        .unwrap_or_else(|| panic!("no result row for {path}: {applied}"))
}

fn branch_entry<'a>(applied: &'a Value, path: &str) -> &'a Value {
    let r = row(applied, path);
    assert_eq!(r["status"], json!("removed"), "{applied}");
    &r["branch"]
}

fn reasons_of(entry: &Value) -> Vec<String> {
    entry["reasons"]
        .as_array()
        .unwrap_or_else(|| panic!("no reasons: {entry}"))
        .iter()
        .map(|r| r.as_str().unwrap().to_string())
        .collect()
}

/// `(path, line_digest)` of every `remove` candidate of `plan`, in the plan's order.
fn remove_lines(plan: &Value) -> Vec<(String, String)> {
    plan["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["action"] == "remove")
        .map(|c| {
            (
                c["path"].as_str().unwrap().to_string(),
                c["line_digest"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// The plan's code of exactly the given line digests (the digest of their list).
fn code_of(digests: &[&str]) -> String {
    moai_cli::digest(serde_json::to_string(&digests).unwrap().as_bytes())
}

// ---- AC-1: a merged branch goes with its removed worktree

// SPEC-20261219-merged-branch-gc AC-1
#[test]
fn ac1_the_merged_branch_of_a_removed_worktree_is_deleted_and_reported() {
    let fx = fixture();
    let wt = fx.landed("merged-a");
    let tip = fx.tip("lane/merged-a");
    assert!(fx.branches().contains(&"lane/merged-a".to_string()));

    let applied = fx.apply(&fx.plan());
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.exists() && !fx.registered(&wt), "{applied}");

    let b = branch_entry(&applied, ".claude/worktrees/merged-a");
    assert_eq!(b["name"], json!("lane/merged-a"), "{applied}");
    assert_eq!(b["tip"], json!(tip), "{applied}");
    assert_eq!(b["status"], json!("deleted"), "{applied}");
    // Reading the refs back: the ref is gone, and the tip it held is inside the integration tip,
    // so it comes back with `git branch <name> <tip>`.
    assert!(!fx.branches().contains(&"lane/merged-a".to_string()));
    git(&fx.project, &["merge-base", "--is-ancestor", &tip, "integ"]);
    git(&fx.project, &["branch", "lane/merged-a", &tip]);
    assert_eq!(fx.tip("lane/merged-a"), tip);
}

// ---- AC-2: what the branch plan keeps stays, and the worktree still goes

// SPEC-20261219-merged-branch-gc AC-2 (REQ-4): preserved names
#[test]
fn ac2_a_preserved_branch_name_is_kept_while_its_worktree_is_removed() {
    let fx = fixture();
    git(&fx.project, &["branch", "archive/old", "integ"]);
    git(&fx.project, &["branch", "v4", "integ"]);
    let archive = fx.on_branch("archive-wt", "archive/old");
    let four = fx.on_branch("four-wt", "v4");

    let applied = fx.apply(&fx.plan());
    assert!(!archive.exists() && !four.exists(), "{applied}");
    for (path, name) in [
        (".claude/worktrees/archive-wt", "archive/old"),
        (".claude/worktrees/four-wt", "v4"),
    ] {
        let b = branch_entry(&applied, path);
        assert_eq!(b["name"], json!(name), "{applied}");
        assert_eq!(b["status"], json!("kept"), "{applied}");
        assert_eq!(reasons_of(b), ["preserved"], "{applied}");
        assert!(fx.branches().contains(&name.to_string()), "{applied}");
    }
}

// SPEC-20261219-merged-branch-gc AC-2 (REQ-5): another worktree has the branch checked out
#[test]
fn ac2_a_branch_checked_out_in_another_worktree_is_kept() {
    let fx = fixture();
    let removed = fx.landed("shared");
    // A second worktree on the same branch (`--force`) that stays: it has a tracked change.
    let holder = fx.place("holder");
    git(
        &fx.project,
        &[
            "worktree",
            "add",
            "--force",
            "-q",
            holder.to_str().unwrap(),
            "lane/shared",
        ],
    );
    write(&holder.join("a.txt"), "changed\n");
    age(&holder);

    let applied = fx.apply(&fx.plan());
    assert!(!removed.exists(), "{applied}");
    assert!(holder.is_dir() && fx.registered(&holder), "{applied}");
    let b = branch_entry(&applied, ".claude/worktrees/shared");
    assert_eq!(b["status"], json!("kept"), "{applied}");
    assert_eq!(reasons_of(b), ["checked_out"], "{applied}");
    assert!(fx.branches().contains(&"lane/shared".to_string()));
}

// SPEC-20261219-merged-branch-gc AC-2 (REQ-2): a branch that gained a commit the integration
// ref lacks between the removal and the branch plan is kept, with the plan's reason.
#[test]
fn ac2_a_branch_with_a_commit_the_integration_ref_lacks_is_kept() {
    let fx = fixture();
    let wt = fx.landed("late");
    let open = git(
        &fx.project,
        &[
            "commit-tree",
            "integ^{tree}",
            "-p",
            "integ",
            "-m",
            "not landed",
        ],
    );
    let fake = fx.fake_git();
    fake.hook(&format!(
        "{real} -C {project} branch -f lane/late {open}\n",
        real = quoted(common::git::git_executable().to_str().unwrap()),
        project = quoted(fx.project.to_str().unwrap()),
    ));

    let applied = fx.apply_with(&fx.plan(), Some(&fake));
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!wt.exists(), "{applied}");
    let b = branch_entry(&applied, ".claude/worktrees/late");
    assert_eq!(b["status"], json!("kept"), "{applied}");
    assert_eq!(reasons_of(b), ["not_merged"], "{applied}");
    assert_eq!(b["tip"], json!(open), "{applied}");
    assert_eq!(fx.tip("lane/late"), open);
}

// SPEC-20261219-merged-branch-gc AC-2 (REQ-5): an active card reservation that names the branch
// after the removal keeps it.
#[test]
fn ac2_a_branch_an_active_card_reservation_names_is_kept() {
    let fx = fixture();
    let wt = fx.landed("held");
    let card = fx.ready_card();
    let fake = fx.fake_git();
    fake.hook(&format!(
        "{moai} card take {card} --project {project} --worktree {none} --branch lane/held >> {log}.take 2>&1\n",
        moai = quoted(common::MOAI_BIN),
        card = quoted(&card),
        project = quoted(fx.project.to_str().unwrap()),
        none = quoted(fx.home.path().join("none").to_str().unwrap()),
        log = quoted(fake.log.to_str().unwrap()),
    ));

    let applied = fx.apply_with(&fx.plan(), Some(&fake));
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!wt.exists(), "{applied}");
    let b = branch_entry(&applied, ".claude/worktrees/held");
    assert_eq!(b["status"], json!("kept"), "{applied}");
    assert_eq!(reasons_of(b), ["card_reserved"], "{applied}");
    assert!(fx.branches().contains(&"lane/held".to_string()));
}

// ---- AC-3: a ledger that cannot be read keeps every branch

// SPEC-20261219-merged-branch-gc AC-3
#[test]
fn ac3_an_unreadable_ledger_keeps_every_branch_and_the_removals_stand() {
    let fx = fixture();
    let one = fx.landed("one");
    let two = fx.landed("two");
    let ledger_file = ledger::ledger_path(fx.home.path(), "demo").unwrap();
    assert!(ledger_file.is_file(), "the registered project has a ledger");
    let fake = fx.fake_git();
    fake.hook(&format!(
        "printf 'not a ledger' > {}\n",
        quoted(ledger_file.to_str().unwrap())
    ));

    let applied = fx.apply_with(&fx.plan(), Some(&fake));
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!one.exists() && !two.exists(), "{applied}");
    for (path, name) in [
        (".claude/worktrees/one", "lane/one"),
        (".claude/worktrees/two", "lane/two"),
    ] {
        let b = branch_entry(&applied, path);
        assert_eq!(b["name"], json!(name), "{applied}");
        assert_eq!(b["status"], json!("kept"), "{applied}");
        assert_eq!(
            reasons_of(b),
            ["reservation_check_unavailable"],
            "{applied}"
        );
        assert!(fx.branches().contains(&name.to_string()), "{applied}");
    }
    assert!(!fake.ran_branch_command(), "{:?}", fake.calls());
}

// ---- AC-4: a detached worktree and a call that removes nothing

// SPEC-20261219-merged-branch-gc AC-4 (REQ-7)
#[test]
fn ac4_a_detached_worktree_answers_absent_and_runs_no_branch_command() {
    let fx = fixture();
    let wt = fx.place("loose");
    git(
        &fx.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt.to_str().unwrap(),
            "integ",
        ],
    );
    age(&wt);
    let before = fx.branches();
    let fake = fx.fake_git();

    let applied = fx.apply_with(&fx.plan(), Some(&fake));
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!wt.exists(), "{applied}");
    let b = branch_entry(&applied, ".claude/worktrees/loose");
    assert_eq!(b["status"], json!("absent"), "{applied}");
    assert!(b["name"].is_null(), "{applied}");
    assert!(!fake.ran_branch_command(), "{:?}", fake.calls());
    assert_eq!(fx.branches(), before);
}

// SPEC-20261219-merged-branch-gc AC-4 (REQ-8): a stale code and a skipped line remove nothing, so
// no branch command runs and every branch stays.
#[test]
fn ac4_a_call_that_removes_nothing_deletes_no_branch() {
    let fx = fixture();
    let a = fx.landed("a");
    let plan = fx.plan();
    let before = fx.branches();
    let fake = fx.fake_git();

    // A stale code: the digest gate refuses before any write.
    let stale = fx.moai(
        &[
            "worktree-remove-apply",
            fx.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            plan["now_unix"].to_string().as_str(),
            "--plan-digest",
            "sha256:deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef",
            "--permission-reference",
            "fixture-approved",
        ],
        Some(&fake),
    );
    assert_eq!(stale["ok"], json!(false), "{stale}");

    // A confirmed line whose digest changed since the preview is skipped: nothing is removed.
    let (path, _) = remove_lines(&plan).remove(0);
    let wrong = "0000000000000000";
    let skipped = fx.apply_lines(
        &[format!("{path}:{wrong}")],
        &code_of(&[wrong]),
        Some(&fake),
    );
    assert_eq!(skipped["ok"], json!(true), "{skipped}");
    assert_eq!(
        row(&skipped, &path)["status"],
        json!("skipped"),
        "{skipped}"
    );
    assert_eq!(skipped["result"]["prune"]["ran"], json!(false), "{skipped}");
    assert!(a.is_dir() && fx.registered(&a), "{skipped}");
    assert!(!fake.ran_branch_command(), "{:?}", fake.calls());
    assert_eq!(fx.branches(), before);
}

// ---- AC-5: the preview carries branch_merged and its digests do not move

// SPEC-20261219-merged-branch-gc AC-5
#[test]
fn ac5_the_preview_carries_branch_merged_and_leaves_the_digests_as_they_were() {
    let fx = fixture();
    let merged = fx.landed("merged");
    let open = fx.landed("open");
    write(&open.join("more.txt"), "more\n");
    git(&open, &["add", "more.txt"]);
    git(&open, &["commit", "-q", "-m", "not landed"]);
    age(&open);

    let plan = fx.plan();
    let m = entry(&plan, &merged);
    assert_eq!(m["action"], json!("remove"), "{plan}");
    assert_eq!(m["branch_merged"], json!(true), "{plan}");
    let o = entry(&plan, &open);
    assert_eq!(o["action"], json!("skip"), "{plan}");
    assert_eq!(o["branch_merged"], json!(false), "{plan}");

    // The line digest is the first 16 hex of the digest of the record the base commit bound
    // (path, head and the basis of the verdict); `branch_merged` is not part of it. The plan
    // digest is the digest of the line digests.
    let record = json!({
        "path": m["path"],
        "head": m["head"],
        "basis": {
            "reasons": m["reasons"],
            "evidence_moves": m["evidence_moves"],
            "disposable_rules": m["disposable_rules"],
        },
    });
    let expect_line: String = moai_cli::digest(record.to_string().as_bytes())
        .trim_start_matches("sha256:")
        .chars()
        .take(16)
        .collect();
    assert_eq!(m["line_digest"], json!(expect_line), "{plan}");
    assert_eq!(
        plan["plan_digest"],
        json!(code_of(&[expect_line.as_str()])),
        "{plan}"
    );
}

// ---- AC-6: the --line form deletes only the branch of a confirmed line

// SPEC-20261219-merged-branch-gc AC-6
#[test]
fn ac6_the_line_form_deletes_the_branch_of_a_confirmed_line_only() {
    let fx = fixture();
    let one = fx.landed("one");
    let two = fx.landed("two");
    let plan = fx.plan();
    let lines = remove_lines(&plan);
    assert_eq!(lines.len(), 2, "{plan}");
    let (path, digest) = &lines[0];
    assert_eq!(path, ".claude/worktrees/one", "{plan}");

    let applied = fx.apply_lines(
        &[format!("{path}:{digest}")],
        &code_of(&[digest.as_str()]),
        None,
    );
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        applied["result"]["mode"],
        json!("confirmed_lines"),
        "{applied}"
    );
    assert!(!one.exists(), "{applied}");
    let b = branch_entry(&applied, ".claude/worktrees/one");
    assert_eq!(b["name"], json!("lane/one"), "{applied}");
    assert_eq!(b["status"], json!("deleted"), "{applied}");
    // The worktree no line names stays, and so does its branch.
    assert!(two.is_dir() && fx.registered(&two), "{applied}");
    let branches = fx.branches();
    assert!(!branches.contains(&"lane/one".to_string()), "{branches:?}");
    assert!(branches.contains(&"lane/two".to_string()), "{branches:?}");
}

// ---- AC-7: the dangerous path, once, in a throwaway repository

// SPEC-20261219-merged-branch-gc AC-7: worktrees under `.claude/worktrees/` with a merged
// branch, an unmerged branch and the preserved names, removed through the real command.
#[test]
fn ac7_throwaway_run_deletes_the_merged_branch_and_keeps_the_rest() {
    let fx = fixture();
    let merged = fx.landed("merged");
    let open = fx.landed("open");
    write(&open.join("more.txt"), "more\n");
    git(&open, &["add", "more.txt"]);
    git(&open, &["commit", "-q", "-m", "not landed"]);
    age(&open);
    git(&fx.project, &["branch", "archive/old", "integ"]);
    git(&fx.project, &["branch", "v4", "integ"]);
    let archive = fx.on_branch("archive-wt", "archive/old");
    let four = fx.on_branch("four-wt", "v4");
    let before = fx.branches();

    let plan = fx.plan();
    let applied = fx.apply(&plan);
    eprintln!(
        "AC-7 answer: {}",
        serde_json::to_string_pretty(&applied["result"]["results"]).unwrap()
    );

    assert!(
        !merged.exists() && !archive.exists() && !four.exists(),
        "{applied}"
    );
    assert!(open.is_dir() && fx.registered(&open), "{applied}");
    assert_eq!(
        branch_entry(&applied, ".claude/worktrees/merged")["status"],
        json!("deleted"),
        "{applied}"
    );
    for path in [".claude/worktrees/archive-wt", ".claude/worktrees/four-wt"] {
        let b = branch_entry(&applied, path);
        assert_eq!(b["status"], json!("kept"), "{applied}");
        assert_eq!(reasons_of(b), ["preserved"], "{applied}");
    }
    // The open worktree is no removal candidate, so it has no result row at all.
    let listed = applied["result"]["results"].as_array().unwrap();
    assert!(
        listed
            .iter()
            .all(|r| r["path"] != json!(".claude/worktrees/open")),
        "{applied}"
    );
    let mut expect = before.clone();
    expect.retain(|b| b != "lane/merged");
    assert_eq!(fx.branches(), expect, "{applied}");
}
