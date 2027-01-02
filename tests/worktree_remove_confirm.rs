//! SPEC-20261201-worktree-remove-confirm: `worktree-remove-plan` and `worktree-remove-apply`
//! remove landed worktrees directly under the primary checkout's `.claude/worktrees/` after a
//! confirm code (the plan's `plan_digest` and a permission reference). Every case runs the real
//! binary on a temporary repository; the process and open-file table is the one a debug build
//! reads from `MOAI_TEST_PROCESS_TABLE`. These tests are written first (RED): until the two
//! subcommands exist, each case fails at its first plan call with `unrecognized subcommand`.
#![cfg(unix)]
mod common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SESSION: &str = "aaaaaaaa-0000-4000-8000-00000000000a";

/// A 64-hex code that is never the plan's real digest. @cc:careful: the empty-plan applies of
/// the keep tests hand this code to `worktree-remove-apply` on purpose — the answer must be the
/// stale-plan refusal of the digest gate, taken before any "nothing to remove" short-circuit,
/// and nothing may be written.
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

/// A cargo profile folder at `at`: the lock file cargo makes and `deps` entries.
fn profile_folder(at: &Path, deps: usize) {
    write(&at.join(".cargo-lock"), "");
    for n in 0..deps {
        write(&at.join(format!("deps/lib{n}.rlib")), "bytes");
    }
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

    /// A landed worktree in the place with one build folder.
    fn landed_with_build(&self, name: &str) -> PathBuf {
        let wt = self.landed(name);
        profile_folder(&wt.join("target/debug"), 1);
        wt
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

    /// The apply of `plan` with the plan's own code, from `cursor` (card C-856, REQ-2): the
    /// recomputation is bounded to that page and carries the page's check cap.
    fn apply_with_cursor(&self, plan: &Value, table: &str, cursor: Option<&str>) -> Value {
        let at = plan["now_unix"].as_u64().unwrap().to_string();
        let mut args = vec![
            "worktree-remove-apply",
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            at.as_str(),
            "--max-checked",
            "1",
        ];
        if let Some(cursor) = cursor {
            args.push("--cursor");
            args.push(cursor);
        }
        args.push("--plan-digest");
        args.push(plan["plan_digest"].as_str().unwrap());
        args.push("--permission-reference");
        args.push("fixture-approved");
        self.moai(&args, table)
    }

    /// Takes a new card; `extra` names what its reservation records.
    fn take(&self, extra: &[&str]) {
        let project = self.project.to_str().unwrap();
        let moai = |args: &[&str]| {
            let v = self.moai(args, "empty");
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
        let mut args = vec!["card", "take", &name, "--project", project];
        args.extend_from_slice(extra);
        moai(&args);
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

// ---- AC-1: what the preview lists, what the apply takes, what refuses it

// SPEC-20261201-worktree-remove-confirm AC-1
#[test]
fn removes_only_the_merged_clean_unreserved_and_refuses_a_wrong_or_stale_code() {
    let fx = fixture();
    let merged_a = fx.landed_with_build("merged-a");
    // No `target/` at all: a missing build folder must not block the removal.
    let merged_b = fx.landed("merged-b");
    let unmerged = fx.landed_with_build("unmerged");
    write(&unmerged.join("more.txt"), "more\n");
    git(&unmerged, &["add", "more.txt"]);
    git(&unmerged, &["commit", "-q", "-m", "not landed"]);
    let dirty = fx.landed_with_build("dirty");
    write(&dirty.join("a.txt"), "changed\n");
    let reserved = fx.landed_with_build("reserved");
    let locked = fx.landed_with_build("locked");
    // Its file times stay fresh: inside the recent window at the plan's clock.
    let recent = fx.landed_with_build("recent");
    let slot = fx.landed_at("lane-01", &fx.place("lane-01"));
    profile_folder(&slot.join("target/debug"), 1);
    let deeper = fx.landed_at("deeper", &fx.project.join(".claude/worktrees/group/deeper"));
    profile_folder(&deeper.join("target/debug"), 1);
    for wt in [
        &merged_a, &merged_b, &unmerged, &dirty, &reserved, &locked, &slot, &deeper,
    ] {
        age(wt, 30);
    }
    fx.take(&["--worktree", reserved.to_str().unwrap()]);
    git(&fx.project, &["worktree", "lock", locked.to_str().unwrap()]);

    let plan = fx.plan();
    let removes: Vec<&str> = plan["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["action"] == "remove")
        .map(|c| c["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        removes,
        [".claude/worktrees/merged-a", ".claude/worktrees/merged-b"],
        "{plan}"
    );
    for (wt, why) in [
        (&unmerged, "not_merged"),
        (&dirty, "tracked_changes"),
        (&reserved, "live_claim"),
        (&locked, "locked"),
        (&recent, "recent_change"),
    ] {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{why}: {e}");
        assert!(reasons(e).contains(&why.to_string()), "{why}: {e}");
    }
    let slot_e = entry(&plan, &slot);
    assert_eq!(slot_e["action"], json!("skip"), "{slot_e}");
    assert!(
        reasons(slot_e).contains(&"fixed_slot".to_string()),
        "{slot_e}"
    );
    let deeper_e = entry(&plan, &deeper);
    assert_eq!(deeper_e["action"], json!("skip"), "{deeper_e}");
    assert!(
        reasons(deeper_e).contains(&"preserved_location".to_string()),
        "{deeper_e}"
    );
    assert!(!plan["plan_digest"].as_str().unwrap().is_empty(), "{plan}");
    let hint = plan["apply"].as_str().unwrap();
    assert!(hint.contains("worktree-remove-apply"), "{hint}");

    // A wrong code refuses and writes nothing.
    let wrong = fx.apply_digest(&plan, NO_SUCH_DIGEST, "empty");
    assert_eq!(wrong["ok"], json!(false), "{wrong}");
    assert!(
        merged_a.join("target/debug/.cargo-lock").is_file(),
        "{wrong}"
    );
    assert!(merged_b.join("merged-b.txt").is_file(), "{wrong}");
    assert!(fx.registered(&merged_a), "{wrong}");
    assert!(fx.registered(&merged_b), "{wrong}");

    // A stale code refuses: the repository changed after the plan, so the recomputed plan
    // no longer carries the code it is given.
    let _replan = fx.plan();
    git(
        &fx.project,
        &["worktree", "lock", merged_a.to_str().unwrap()],
    );
    let stale = fx.apply(&plan, "empty");
    assert_eq!(stale["ok"], json!(false), "{stale}");
    assert!(
        merged_a.join("target/debug/.cargo-lock").is_file(),
        "{stale}"
    );
    assert!(merged_b.join("merged-b.txt").is_file(), "{stale}");
    git(
        &fx.project,
        &["worktree", "unlock", merged_a.to_str().unwrap()],
    );

    // The right code after the repository is back removes exactly the two.
    let applied = fx.apply(&fx.plan(), "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert_eq!(applied["result"]["prune"]["ran"], json!(true), "{applied}");
    let removed: Vec<String> = applied["result"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["status"] == "removed")
        .map(|r| r["path"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        removed,
        [".claude/worktrees/merged-a", ".claude/worktrees/merged-b"],
        "{applied}"
    );
    assert!(!merged_a.exists(), "merged-a stayed on disk");
    assert!(!merged_b.exists(), "merged-b stayed on disk");
    assert!(!git(&fx.project, &["branch", "--list", "lane/merged-a"]).is_empty());
    assert!(!git(&fx.project, &["branch", "--list", "lane/merged-b"]).is_empty());
    for (wt, marker) in [
        (&unmerged, "unmerged.txt"),
        (&dirty, "dirty.txt"),
        (&reserved, "reserved.txt"),
        (&locked, "locked.txt"),
        (&recent, "recent.txt"),
        (&slot, "lane-01.txt"),
        (&deeper, "deeper.txt"),
    ] {
        assert!(wt.join(marker).is_file(), "{marker} was taken");
        assert!(fx.registered(wt), "{marker} lost its registration");
    }
}

// ---- AC-2: an untracked file and a working process keep their worktrees

// SPEC-20261201-worktree-remove-confirm AC-2
#[test]
fn an_untracked_file_and_a_working_process_keep_their_worktree() {
    let fx = fixture();
    let loose = fx.landed_with_build("loose");
    let busy = fx.landed_with_build("busy");
    age(&loose, 30);
    age(&busy, 30);
    write(&loose.join("note.txt"), "untracked\n");
    let table = fx.table(&format!("cwd {}\n", busy.join("target").display()));
    let plan = fx.plan_with(&table, &[]);
    let e = entry(&plan, &loose);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&"untracked_files".to_string()), "{e}");
    let e = entry(&plan, &busy);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&"process_in_use".to_string()), "{e}");

    // Nothing is removable, so any code is stale against the recomputed plan: the apply
    // refuses and removes nothing.
    let applied = fx.apply_digest(&plan, NO_SUCH_DIGEST, &table);
    assert_eq!(applied["ok"], json!(false), "{applied}");
    assert!(loose.join("note.txt").is_file(), "{applied}");
    assert!(
        loose.join("target/debug/.cargo-lock").is_file(),
        "{applied}"
    );
    assert!(busy.join("target/debug/.cargo-lock").is_file(), "{applied}");
    assert!(fx.registered(&loose), "{applied}");
    assert!(fx.registered(&busy), "{applied}");
}

// ---- AC-3: the permission reference is required

// SPEC-20261201-worktree-remove-confirm AC-3
#[test]
fn refuses_without_a_permission_reference() {
    let fx = fixture();
    let wt = fx.landed_with_build("solo");
    age(&wt, 30);
    let plan = fx.plan();
    assert_eq!(entry(&plan, &wt)["action"], json!("remove"), "{plan}");
    let at = plan["now_unix"].as_u64().unwrap().to_string();
    let out = fx.run_raw(
        &[
            "worktree-remove-apply",
            fx.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
        ],
        "empty",
    );
    assert!(
        !out.status.success(),
        "apply without a permission reference succeeded: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let text = format!(
        "{} / {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("permission reference required"), "{text}");
    assert!(wt.join("solo.txt").is_file(), "{text}");
    assert!(fx.registered(&wt), "{text}");
}

// ---- AC-4: a worktree that comes into use after the plan is not touched

// SPEC-20261201-worktree-remove-confirm AC-4
#[test]
fn a_worktree_in_use_after_the_plan_is_not_touched() {
    let fx = fixture();
    let wt = fx.landed_with_build("used-late");
    age(&wt, 30);
    let plan = fx.plan();
    assert_eq!(entry(&plan, &wt)["action"], json!("remove"), "{plan}");
    // A real process starts working inside after the plan; the apply reads the machine's
    // real process table (`real` injects none) and must refuse before any write.
    let mut child = Command::new("sleep")
        .arg("600")
        .current_dir(&wt)
        .spawn()
        .expect("spawn sleep inside the worktree");
    let applied = fx.apply(&plan, "real");
    assert_eq!(applied["ok"], json!(false), "{applied}");
    assert!(wt.join("used-late.txt").is_file(), "{applied}");
    assert!(wt.join("target/debug/.cargo-lock").is_file(), "{applied}");
    assert!(fx.registered(&wt), "{applied}");
    let _ = child.kill();
    child.wait().unwrap();
}

// ---- AC-1, AC-5: the fixed slot and the deeper path stay listed and preserved

// SPEC-20261201-worktree-remove-confirm AC-1, AC-5
#[test]
fn keeps_fixed_slots_and_deeper_paths_preserved() {
    let fx = fixture();
    let slot = fx.landed_at("lane-01", &fx.place("lane-01"));
    profile_folder(&slot.join("target/debug"), 1);
    let deeper = fx.landed_at("deeper", &fx.project.join(".claude/worktrees/group/deeper"));
    profile_folder(&deeper.join("target/debug"), 1);
    age(&slot, 30);
    age(&deeper, 30);
    let plan = fx.plan();
    let e = entry(&plan, &slot);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&"fixed_slot".to_string()), "{e}");
    let e = entry(&plan, &deeper);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(
        reasons(e).contains(&"preserved_location".to_string()),
        "{e}"
    );

    // Nothing is removable, so any code is stale against the recomputed plan: the apply
    // refuses and nothing on disk changes.
    let applied = fx.apply_digest(&plan, NO_SUCH_DIGEST, "empty");
    assert_eq!(applied["ok"], json!(false), "{applied}");
    assert!(slot.join("lane-01.txt").is_file(), "{applied}");
    assert!(slot.join("target/debug/.cargo-lock").is_file(), "{applied}");
    assert!(deeper.join("deeper.txt").is_file(), "{applied}");
    assert!(fx.registered(&slot), "{applied}");
    assert!(fx.registered(&deeper), "{applied}");
}

/// C-856 (REQ-1, REQ-2): the plan names the page it ends on (`remaining`, `next_cursor`) and
/// `worktree-remove-apply --cursor` re-plans from that cursor — each page is its own plan,
/// its own confirm and its own apply; the trim of the confirmed page goes with it (REQ-3).
#[test]
fn the_apply_takes_the_cursor_and_the_plan_walks_pages() {
    let f = fixture();
    // Three candidates: the pages must never touch a candidate outside the page — a third
    // one distinguishes the cursor from a fresh recomputation that would take it too.
    let a = f.landed_with_build("gc-pages-a");
    let b = f.landed_with_build("gc-pages-b");
    let c = f.landed_with_build("gc-pages-c");
    age(&a, 30);
    age(&b, 30);
    age(&c, 30);
    let table = "empty";
    // Page one: a check cap of one leaves the second candidate as a named page.
    let p1 = f.plan_with(table, &["--max-checked", "1"]);
    assert!(
        p1["remaining"].as_i64().unwrap_or(0) > 0,
        "the page names what is left: {p1}"
    );
    let cursor = p1["next_cursor"].as_str().unwrap_or_default().to_string();
    assert!(!cursor.is_empty(), "the page names its cursor: {p1}");
    // Page two starts at the cursor **before page one is applied** — the strongest shape of
    // REQ-2: the cursor page examines the candidate after the cursor (the only `remove` one)
    // and leaves the page-one candidate as a `budget_spent` skip, never a removal.
    let p2 = f.plan_with(table, &["--cursor", &cursor, "--max-checked", "1"]);
    let page_two = p2["candidates"].as_array().unwrap();
    let removals: Vec<&str> = page_two
        .iter()
        .filter(|c| c["action"] == json!("remove"))
        .map(|c| c["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        removals,
        [".claude/worktrees/gc-pages-b"],
        "the cursor page plans only the candidate after the cursor: {p2}"
    );
    let page_one_entry = page_two
        .iter()
        .find(|c| c["path"].as_str().unwrap().contains("gc-pages-a"))
        .unwrap_or_else(|| panic!("the page-one candidate is still listed: {p2}"));
    assert_eq!(
        page_one_entry["action"],
        json!("skip"),
        "the page-one candidate is skipped, not planned: {page_one_entry}"
    );
    assert!(
        page_one_entry["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r.as_str().unwrap() == "budget_spent"),
        "the skip names the page: {page_one_entry}"
    );
    // The apply of the page takes the cursor too: the recomputation stays on the page —
    // the candidate outside the page (a, c) is never touched.
    let applied2 = f.apply_with_cursor(&p2, table, Some(&cursor));
    assert_eq!(applied2["ok"], json!(true), "{applied2}");
    assert!(
        !b.exists(),
        "the second page removed its candidate: {applied2}"
    );
    assert!(
        a.exists(),
        "the page-one candidate is untouched by the page-two apply: {applied2}"
    );
    assert!(
        c.exists(),
        "the candidate outside the page is untouched: {applied2}"
    );
}

// ---- SPEC-20261211-worktree-remove-disposable-ignored: the disposable table and the digest

/// One file of each rule of the table, with the rule it matches. The earlier and the current
/// state folder names come from the product's constants, never spelled here.
fn listed() -> Vec<(String, &'static str)> {
    let earlier = moai_cli::state_root::EARLIER_PROJECT_DIR;
    let state = moai_cli::PROJECT_STATE_DIR;
    vec![
        (
            format!("{earlier}/state/github/counts.json"),
            "old_state_github",
        ),
        (".claude/settings.local.json".into(), "local_settings_copy"),
        ("CLAUDE.local.md".into(), "local_claude_md_copy"),
        (
            "target/check-affected-reuse/summary.txt".into(),
            "check_affected_folders",
        ),
        (
            "target/hook-bash-boundary-tests/case.txt".into(),
            "hook_test_scratch",
        ),
        ("target/.nextest-git-bin/git".into(), "nextest_git_bin"),
        ("docs-site/.astro/content.d.ts".into(), "astro_cache"),
        (
            format!("{state}/local/check-flaky.jsonl"),
            "check_flaky_log",
        ),
    ]
}

/// The rule names of [`listed`], sorted as the plan prints them.
fn listed_rules() -> Value {
    let mut names: Vec<&str> = listed().into_iter().map(|(_, rule)| rule).collect();
    names.sort_unstable();
    json!(names)
}

/// Ignores what the table names and two unlisted files in every worktree of the fixture: the
/// repository's own exclude file is read by each linked worktree.
fn exclude_extra(fx: &Fx) {
    let at = fx.project.join(".git/info/exclude");
    let mut text = fs::read_to_string(&at).unwrap_or_default();
    text.push_str(&format!(
        "/{}/\n/CLAUDE.local.md\n/docs-site/\n/stray.dat\n",
        moai_cli::state_root::EARLIER_PROJECT_DIR
    ));
    fs::write(at, text).unwrap();
}

fn age_file(path: &Path, days: u64) {
    let at = SystemTime::now() - Duration::from_secs(days * 86_400);
    fs::File::open(path).unwrap().set_modified(at).unwrap();
}

/// Writes `files` (relative paths) into `wt`, each `days` days old.
fn put_files(wt: &Path, files: &[&str], days: u64) {
    for rel in files {
        write(&wt.join(rel), "ignored\n");
        age_file(&wt.join(rel), days);
    }
}

/// One file of each rule into `wt`, then the worktree itself aged: nothing in it is recent.
fn put_listed(wt: &Path) {
    let listed = listed();
    let files: Vec<&str> = listed.iter().map(|(rel, _)| rel.as_str()).collect();
    put_files(wt, &files, 30);
    age(wt, 30);
}

fn removed_paths(applied: &Value) -> Vec<String> {
    applied["result"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["status"] == "removed")
        .map(|r| r["path"].as_str().unwrap().to_string())
        .collect()
}

// SPEC-20261211-worktree-remove-disposable-ignored AC-1, AC-4
#[test]
fn disposable_listed_files_let_a_merged_worktree_be_removed() {
    let fx = fixture();
    exclude_extra(&fx);
    let listed = fx.landed_with_build("listed");
    put_listed(&listed);
    let bare = fx.landed_with_build("bare");
    age(&bare, 30);

    let plan = fx.plan();
    let e = entry(&plan, &listed);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(e["disposable_rules"], listed_rules(), "{e}");
    assert!(reasons(e).is_empty(), "{e}");
    assert_eq!(entry(&plan, &bare)["disposable_rules"], json!([]), "{plan}");

    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/bare", ".claude/worktrees/listed"],
        "{applied}"
    );
    assert!(
        !listed.exists(),
        "the folder with its disposable files stayed"
    );
    assert!(!fx.registered(&listed));
    assert!(!git(&fx.project, &["branch", "--list", "lane/listed"]).is_empty());
}

// SPEC-20261211-worktree-remove-disposable-ignored AC-2
#[test]
fn disposable_an_unlisted_file_a_link_or_a_mark_keeps_the_skip() {
    let fx = fixture();
    exclude_extra(&fx);
    // A `target/check-affected/` folder of no receipt form is a lane's notes folder since
    // SPEC-20261221-gc-plan-merged-clean REQ-9: it moves to the reports folder, no skip.
    let cases = [
        ("stray", vec!["stray.dat"]),
        ("sibling", vec!["docs-site/other/f.txt"]),
    ];
    let mut wts = Vec::new();
    for (name, extra) in &cases {
        let wt = fx.landed_with_build(name);
        put_files(&wt, &["CLAUDE.local.md"], 30);
        put_files(&wt, extra, 30);
        age(&wt, 30);
        wts.push(wt);
    }
    // A nested clone inside a listed folder.
    let marked = fx.landed_with_build("marked");
    put_files(
        &marked,
        &["CLAUDE.local.md", "docs-site/.astro/content.d.ts"],
        30,
    );
    git(&marked.join("docs-site/.astro"), &["init", "-q"]);
    age(&marked, 30);
    wts.push(marked);
    // A link where a listed file would be, and a link inside a listed folder.
    let linked = fx.landed_with_build("linked");
    std::os::unix::fs::symlink("a.txt", linked.join("CLAUDE.local.md")).unwrap();
    age(&linked, 30);
    let inner = fx.landed_with_build("inner");
    put_files(&inner, &["target/check-affected-x/summary.txt"], 30);
    std::os::unix::fs::symlink("../../a.txt", inner.join("target/check-affected-x/link")).unwrap();
    age(&inner, 30);
    // Merged by nothing: one commit `integ` does not hold.
    let unmerged = fx.landed_with_build("unmerged");
    write(&unmerged.join("more.txt"), "more\n");
    git(&unmerged, &["add", "more.txt"]);
    git(&unmerged, &["commit", "-q", "-m", "not landed"]);
    put_files(&unmerged, &["CLAUDE.local.md"], 30);
    age(&unmerged, 30);
    wts.extend([linked, inner]);

    let plan = fx.plan();
    for wt in &wts {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{e}");
        assert!(
            reasons(e).contains(&"ignored_files_outside_build_output".to_string()),
            "{e}"
        );
    }
    let e = entry(&plan, &unmerged);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&"not_merged".to_string()), "{e}");
    assert_eq!(e["disposable_rules"], json!([]), "{e}");
}

// SPEC-20261211-worktree-remove-disposable-ignored AC-3
#[test]
fn disposable_every_other_blocking_reason_stays() {
    let fx = fixture();
    exclude_extra(&fx);
    let tracked = fx.landed_with_build("tracked");
    write(&tracked.join("a.txt"), "changed\n");
    let loose = fx.landed_with_build("loose");
    write(&loose.join("note.txt"), "untracked\n");
    let busy = fx.landed_with_build("busy");
    let reserved = fx.landed_with_build("reserved");
    let recent = fx.landed_with_build("recent");
    for wt in [&tracked, &loose, &busy, &reserved] {
        put_files(wt, &["CLAUDE.local.md"], 30);
        age(wt, 30);
    }
    // The listed file is new: it counts toward the recent window although the rest is old.
    put_files(&recent, &["CLAUDE.local.md"], 0);
    age(&recent, 30);
    fx.take(&["--worktree", reserved.to_str().unwrap()]);
    let table = fx.table(&format!("cwd {}\n", busy.display()));

    let plan = fx.plan_with(&table, &[]);
    for (wt, why) in [
        (&tracked, "tracked_changes"),
        (&loose, "untracked_files"),
        (&busy, "process_in_use"),
        (&reserved, "live_claim"),
        (&recent, "recent_change"),
    ] {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{why}: {e}");
        assert!(reasons(e).contains(&why.to_string()), "{why}: {e}");
    }
}

// SPEC-20261211-worktree-remove-disposable-ignored AC-4
#[test]
fn disposable_a_file_that_appears_after_the_plan_refuses_the_whole_plan() {
    let fx = fixture();
    exclude_extra(&fx);
    let first = fx.landed_with_build("first");
    let second = fx.landed_with_build("second");
    for wt in [&first, &second] {
        put_listed(wt);
    }
    let plan = fx.plan();
    assert_eq!(entry(&plan, &first)["action"], json!("remove"), "{plan}");
    put_files(&first, &["stray.dat"], 30);
    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["ok"], json!(false), "{applied}");
    assert!(first.join("stray.dat").is_file(), "{applied}");
    assert!(second.join("CLAUDE.local.md").is_file(), "{applied}");
    assert!(fx.registered(&first) && fx.registered(&second), "{applied}");
}

// SPEC-20261211-worktree-remove-disposable-ignored AC-5
#[test]
fn disposable_digest_binds_only_the_remove_candidates() {
    let fx = fixture();
    exclude_extra(&fx);
    let one = fx.landed_with_build("one");
    let two = fx.landed_with_build("two");
    for wt in [&one, &two] {
        put_listed(wt);
    }
    let skipped = fx.landed_with_build("skipped");
    write(&skipped.join("note.txt"), "untracked\n");
    age(&skipped, 30);

    let plan1 = fx.plan();
    let digest = plan1["plan_digest"].as_str().unwrap().to_string();
    assert_eq!(entry(&plan1, &skipped)["action"], json!("skip"), "{plan1}");

    // A skip entry changes its reasons and a new skip entry changes the totals: no new code.
    put_files(&skipped, &["stray.dat"], 30);
    let extra = fx.landed_with_build("extra");
    write(&extra.join("note.txt"), "untracked\n");
    age(&extra, 30);
    let plan2 = fx.plan();
    assert_ne!(plan2["totals"], plan1["totals"], "the totals did not move");
    assert_ne!(
        reasons(entry(&plan2, &skipped)),
        reasons(entry(&plan1, &skipped)),
        "the skip entry did not change"
    );
    assert_eq!(plan2["plan_digest"].as_str().unwrap(), digest, "{plan2}");

    // A remove candidate that stops being one changes the code, and the old code refuses.
    git(&fx.project, &["worktree", "lock", one.to_str().unwrap()]);
    let plan3 = fx.plan();
    assert_ne!(plan3["plan_digest"].as_str().unwrap(), digest, "{plan3}");
    let refused = fx.apply_digest(&plan1, &digest, "empty");
    assert_eq!(refused["ok"], json!(false), "{refused}");
    assert!(one.join("CLAUDE.local.md").is_file(), "{refused}");
    assert!(two.join("CLAUDE.local.md").is_file(), "{refused}");
    git(&fx.project, &["worktree", "unlock", one.to_str().unwrap()]);

    // With the repository back, the code of the first preview takes the two remove entries even
    // though the skip entries changed after it.
    let applied = fx.apply_digest(&plan1, &digest, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/one", ".claude/worktrees/two"],
        "{applied}"
    );
    assert!(fx.registered(&skipped) && skipped.join("stray.dat").is_file());
}

// ---- SPEC-20261213-worktree-remove-confirmed-lines: the apply acts on the confirmed lines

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
                c["line_digest"]
                    .as_str()
                    .unwrap_or_else(|| panic!("a remove candidate has no line_digest: {c}"))
                    .to_string(),
            )
        })
        .collect()
}

/// The `--line` arguments of `lines`.
fn line_args(lines: &[(String, String)]) -> Vec<String> {
    lines.iter().map(|(p, d)| format!("{p}:{d}")).collect()
}

impl Fx {
    /// The apply of the given `--line` arguments with `digest` as the confirm code.
    fn apply_lines(&self, lines: &[String], digest: &str) -> Value {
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
        self.moai(&args, "empty")
    }

    /// A landed worktree with a build folder, aged so that nothing in it is recent.
    fn aged(&self, name: &str) -> PathBuf {
        let wt = self.landed_with_build(name);
        age(&wt, 30);
        wt
    }
}

fn status_of<'a>(applied: &'a Value, path: &str) -> &'a Value {
    applied["result"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["path"] == json!(path))
        .unwrap_or_else(|| panic!("no result row for {path}: {applied}"))
}

// SPEC-20261213-worktree-remove-confirmed-lines AC-1
#[test]
fn confirmed_lines_plan_gives_each_remove_a_line_digest_and_the_apply_line_carries_them() {
    let fx = fixture();
    let one = fx.aged("one");
    let two = fx.aged("two");
    let kept = fx.landed_with_build("kept");
    write(&kept.join("note.txt"), "untracked\n");
    age(&kept, 30);

    let plan = fx.plan();
    assert_eq!(entry(&plan, &kept)["action"], json!("skip"), "{plan}");
    assert!(entry(&plan, &kept)["line_digest"].is_null(), "{plan}");
    let lines = remove_lines(&plan);
    assert_eq!(
        lines.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(),
        [".claude/worktrees/one", ".claude/worktrees/two"],
        "{plan}"
    );
    for (_, digest) in &lines {
        assert_eq!(digest.len(), 16, "{plan}");
        assert!(digest.chars().all(|c| c.is_ascii_hexdigit()), "{plan}");
    }
    assert_ne!(lines[0].1, lines[1].1, "{plan}");
    let apply = plan["apply"].as_str().unwrap();
    for (path, digest) in &lines {
        assert!(
            apply.contains(&format!("--line {path}:{digest}")),
            "{apply}"
        );
    }
    for option in ["--recent-minutes", "--budget-ms", "--max-checked"] {
        assert!(!apply.contains(option), "{option} at its default: {apply}");
    }

    // The options the preview ran with ride along in the apply line.
    let tuned = fx.plan_with(
        "empty",
        &[
            "--recent-minutes",
            "90",
            "--budget-ms",
            "60000",
            "--max-checked",
            "5",
        ],
    );
    let tuned_apply = tuned["apply"].as_str().unwrap();
    for option in [
        "--recent-minutes 90",
        "--budget-ms 60000",
        "--max-checked 5",
    ] {
        assert!(tuned_apply.contains(option), "{tuned_apply}");
    }

    // A skip entry that changes or appears leaves the code as it was; a new remove entry moves it.
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let extra = fx.landed_with_build("extra");
    write(&extra.join("note.txt"), "untracked\n");
    age(&extra, 30);
    let skip_changed = fx.plan();
    assert_eq!(skip_changed["plan_digest"].as_str().unwrap(), digest);
    let _three = fx.aged("three");
    let more = fx.plan();
    assert_ne!(more["plan_digest"].as_str().unwrap(), digest, "{more}");
    assert!(fx.registered(&one) && fx.registered(&two));
}

// SPEC-20261213-worktree-remove-confirmed-lines AC-2
#[test]
fn confirmed_lines_refuse_a_list_that_does_not_hash_to_the_code() {
    let fx = fixture();
    let one = fx.aged("one");
    let two = fx.aged("two");
    let plan = fx.plan();
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let lines = line_args(&remove_lines(&plan));
    assert_eq!(lines.len(), 2, "{plan}");

    let tries: [(&str, Vec<String>); 4] = [
        ("one line left out", vec![lines[0].clone()]),
        (
            "a malformed line",
            vec![lines[0].clone(), "no-colon-here".to_string()],
        ),
        (
            "a repeated line",
            vec![lines[0].clone(), lines[0].clone(), lines[1].clone()],
        ),
        (
            "a line with another code",
            vec![
                lines[0].clone(),
                format!("{}:0000000000000000", ".claude/worktrees/two"),
            ],
        ),
    ];
    for (what, given) in tries {
        let refused = fx.apply_lines(&given, &digest);
        assert_eq!(refused["ok"], json!(false), "{what}: {refused}");
        assert!(
            refused["error"]["message"]
                .as_str()
                .unwrap_or_default()
                .contains("stale or altered plan"),
            "{what}: {refused}"
        );
        assert!(fx.registered(&one) && fx.registered(&two), "{what}");
    }
    assert!(one.join("target").is_dir() && two.join("target").is_dir());
}

// SPEC-20261213-worktree-remove-confirmed-lines AC-3
#[test]
fn confirmed_lines_apply_ignores_changes_outside_the_list() {
    let fx = fixture();
    let one = fx.aged("one");
    let two = fx.aged("two");
    let skipped = fx.landed_with_build("skipped");
    write(&skipped.join("note.txt"), "untracked\n");
    age(&skipped, 30);
    let plan = fx.plan();
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let lines = line_args(&remove_lines(&plan));

    // After the preview: a skip entry changes, a new worktree becomes removable and another
    // new one is a skip. None of them is on the confirmed list.
    put_files(&skipped, &["more.txt"], 30);
    let late = fx.aged("late");
    let fresh = fx.landed_with_build("fresh");
    let applied = fx.apply_lines(&lines, &digest);
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/one", ".claude/worktrees/two"],
        "{applied}"
    );
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!fx.registered(&one) && !fx.registered(&two), "{applied}");
    assert!(
        fx.registered(&late) && fx.registered(&skipped) && fx.registered(&fresh),
        "{applied}"
    );
}

// SPEC-20261213-worktree-remove-confirmed-lines AC-4
#[test]
fn confirmed_lines_skip_a_changed_or_missing_line_and_remove_the_rest() {
    let fx = fixture();
    let a = fx.aged("a");
    let b = fx.aged("b");
    let c = fx.aged("c");
    let plan = fx.plan();
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let lines = line_args(&remove_lines(&plan));
    assert_eq!(lines.len(), 3, "{plan}");

    // After the preview `b` gains a commit of its own and `c` is gone.
    write(&b.join("late.txt"), "late\n");
    git(&b, &["add", "late.txt"]);
    git(&b, &["commit", "-q", "-m", "late"]);
    git(
        &fx.project,
        &["worktree", "remove", "--force", c.to_str().unwrap()],
    );

    let applied = fx.apply_lines(&lines, &digest);
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/a"],
        "{applied}"
    );
    for path in [".claude/worktrees/b", ".claude/worktrees/c"] {
        let row = status_of(&applied, path);
        assert_eq!(row["status"], json!("skipped"), "{applied}");
        assert!(
            row["detail"].as_str().is_some_and(|d| !d.is_empty()),
            "{applied}"
        );
    }
    assert_eq!(applied["result"]["status"], json!("partial"), "{applied}");
    assert!(!fx.registered(&a) && fx.registered(&b), "{applied}");
    assert!(b.join("late.txt").is_file(), "{applied}");
}

// SPEC-20261213-worktree-remove-confirmed-lines AC-6: the dangerous path in a throwaway — the
// ready-made apply line of the plan runs as printed while the repository moves under it.
#[test]
fn confirmed_lines_throwaway_applies_the_ready_made_line_while_the_repository_moves() {
    let fx = fixture();
    let w1 = fx.aged("w1");
    let w2 = fx.aged("w2");
    let w3 = fx.aged("w3");
    let w4 = fx.aged("w4");
    let w5 = fx.aged("w5");
    let skipped = fx.landed_with_build("skipped");
    write(&skipped.join("note.txt"), "untracked\n");
    age(&skipped, 30);
    let plan = fx.plan();
    assert_eq!(remove_lines(&plan).len(), 5, "{plan}");

    // While the confirmation waits: `w2` commits, `w3` is locked, a merged worktree appears and
    // the skip entry changes.
    write(&w2.join("late.txt"), "late\n");
    git(&w2, &["add", "late.txt"]);
    git(&w2, &["commit", "-q", "-m", "late"]);
    git(&fx.project, &["worktree", "lock", w3.to_str().unwrap()]);
    let w6 = fx.aged("w6");
    put_files(&skipped, &["more.txt"], 30);

    let line = plan["apply"]
        .as_str()
        .unwrap()
        .replace("<the user's confirmation reference>", "fixture-approved");
    let mut tokens: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(tokens.remove(0), "moai", "{line}");
    let applied = fx.moai(&tokens, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [
            ".claude/worktrees/w1",
            ".claude/worktrees/w4",
            ".claude/worktrees/w5"
        ],
        "{applied}"
    );
    assert_eq!(applied["result"]["status"], json!("partial"), "{applied}");
    for wt in [&w1, &w4, &w5] {
        assert!(!fx.registered(wt), "{applied}");
    }
    for wt in [&w2, &w3, &w6, &skipped] {
        assert!(fx.registered(wt), "{applied}");
    }
    assert!(w2.join("late.txt").is_file() && skipped.join("more.txt").is_file());
    git(&fx.project, &["worktree", "unlock", w3.to_str().unwrap()]);
}

// SPEC-20261213-worktree-remove-confirmed-lines AC-4: a confirmed line whose worktree is still
// removable but whose basis moved since the preview is skipped, not removed on the old
// confirmation.
#[test]
fn confirmed_lines_skip_a_line_whose_basis_changed_though_still_removable() {
    let fx = fixture();
    exclude_extra(&fx);
    let a = fx.aged("a");
    let b = fx.aged("b");
    let plan = fx.plan();
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let lines = line_args(&remove_lines(&plan));
    assert_eq!(lines.len(), 2, "{plan}");
    let before = entry(&plan, &b)["line_digest"].clone();

    // A listed disposable file appears in `b`: it stays a removal candidate, with another basis.
    put_files(&b, &["docs-site/.astro/content.d.ts"], 30);
    age(&b, 30);
    let moved = fx.plan();
    assert_eq!(entry(&moved, &b)["action"], json!("remove"), "{moved}");
    assert_ne!(entry(&moved, &b)["line_digest"], before, "{moved}");

    let applied = fx.apply_lines(&lines, &digest);
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/a"],
        "{applied}"
    );
    assert_eq!(
        status_of(&applied, ".claude/worktrees/b")["status"],
        json!("skipped"),
        "{applied}"
    );
    assert!(!fx.registered(&a) && fx.registered(&b), "{applied}");
}

// SPEC-20261213-worktree-remove-confirmed-lines AC-2: a list that names one worktree twice is
// refused even when its line digests hash to the confirm code.
#[test]
fn confirmed_lines_refuse_one_worktree_named_twice_with_a_matching_code() {
    let fx = fixture();
    let one = fx.aged("one");
    let plan = fx.plan();
    let (path, real) = remove_lines(&plan).remove(0);
    let other = "0000000000000000".to_string();
    let mut codes = [real.clone(), other.clone()];
    codes.sort();
    let digest = moai_cli::digest(serde_json::to_string(&codes).unwrap().as_bytes());

    let refused = fx.apply_lines(
        &[format!("{path}:{real}"), format!("{path}:{other}")],
        &digest,
    );
    assert_eq!(refused["ok"], json!(false), "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("stale or altered plan"),
        "{refused}"
    );
    assert!(
        fx.registered(&one) && one.join("target").is_dir(),
        "{refused}"
    );
}

// C-1074 (review note 15031 N1): the ready-made apply line goes to a shell, so a worktree path
// with spaces, quotes or `$` must reach `--line` as one word, unchanged.
#[test]
fn the_apply_line_quotes_a_path_with_spaces_quotes_and_a_dollar_sign() {
    let fx = fixture();
    let odd = fx.place("two words 'q' $HOME");
    let wt = fx.landed_at("odd", &odd);
    profile_folder(&wt.join("target/debug"), 1);
    age(&wt, 30);

    let plan = fx.plan();
    let lines = remove_lines(&plan);
    assert_eq!(lines.len(), 1, "{plan}");
    let want = format!("{}:{}", lines[0].0, lines[0].1);
    assert!(lines[0].0.contains("two words 'q' $HOME"), "{plan}");

    // Let a real shell read the line the way the user's terminal would, and print each word
    // it makes of it, NUL-terminated.
    let line = plan["apply"]
        .as_str()
        .unwrap()
        .replace("<the user's confirmation reference>", "fixture-approved");
    let rest = line
        .strip_prefix("moai ")
        .unwrap_or_else(|| panic!("{line}"));
    let script = format!("set -- {rest}\nfor a in \"$@\"; do printf '%s\\0' \"$a\"; done");
    let out = Command::new("sh")
        .args(["-c", &script])
        .output()
        .expect("run sh");
    assert!(
        out.status.success(),
        "{line}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let words: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|w| !w.is_empty())
        .map(|w| String::from_utf8(w.to_vec()).unwrap())
        .collect();
    let at = words
        .iter()
        .position(|w| w == "--line")
        .unwrap_or_else(|| panic!("{words:?}"));
    assert_eq!(words[at + 1], want, "{line}");
    assert_eq!(
        words.last().unwrap(),
        fx.project.to_str().unwrap(),
        "{line}"
    );

    // The words the shell made run the apply, and it removes that worktree.
    let tokens: Vec<&str> = words.iter().map(String::as_str).collect();
    assert_eq!(tokens[0], "worktree-remove-apply", "{words:?}");
    let applied = fx.moai(&tokens, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!fx.registered(&wt), "{applied}");
}

// ---- SPEC-20261221-gc-plan-merged-clean: the nextest link, the three folders, the apply line

/// A real file outside every worktree, the target of the links of a case.
fn outside_file(fx: &Fx, name: &str) -> PathBuf {
    let at = fx.home.path().join("outside").join(name);
    write(&at, "outside\n");
    at
}

/// Dates a link itself (not its target) well outside the recent-change window.
fn old_link(link: &Path) {
    let done = Command::new("touch")
        .args(["-h", "-t", "202001010000"])
        .arg(link)
        .status()
        .expect("run touch");
    assert!(done.success());
}

// SPEC-20261221-gc-plan-merged-clean AC-2
#[test]
fn disposable_nextest_link_goes_and_its_target_stays() {
    let fx = fixture();
    exclude_extra(&fx);
    let outside = outside_file(&fx, "git");
    let wt = fx.landed_with_build("nextest");
    fs::create_dir_all(wt.join("target/.nextest-git-bin")).unwrap();
    std::os::unix::fs::symlink(&outside, wt.join("target/.nextest-git-bin/git")).unwrap();
    old_link(&wt.join("target/.nextest-git-bin/git"));
    age(&wt, 30);

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(e["disposable_rules"], json!(["nextest_git_bin"]), "{e}");

    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!wt.exists(), "the worktree stayed: {applied}");
    assert_eq!(fs::read_to_string(&outside).unwrap(), "outside\n");
}

// SPEC-20261221-gc-plan-merged-clean AC-2
#[test]
fn disposable_a_link_elsewhere_behind_a_link_or_a_special_file_keeps_the_skip() {
    let fx = fixture();
    exclude_extra(&fx);
    let outside = outside_file(&fx, "git");
    let outside_dir = fx.home.path().join("outside");
    // A link below another listed folder.
    let elsewhere = fx.landed_with_build("elsewhere");
    fs::create_dir_all(elsewhere.join("target/hook-bash-boundary-tests")).unwrap();
    std::os::unix::fs::symlink(
        &outside,
        elsewhere.join("target/hook-bash-boundary-tests/git"),
    )
    .unwrap();
    // The folder of the rule is itself a link.
    let behind = fx.landed_with_build("behind");
    fs::create_dir_all(behind.join("target")).unwrap();
    std::os::unix::fs::symlink(&outside_dir, behind.join("target/.nextest-git-bin")).unwrap();
    // A special file in the folder of the rule.
    let special = fx.landed_with_build("special");
    fs::create_dir_all(special.join("target/.nextest-git-bin")).unwrap();
    let made = Command::new("mkfifo")
        .arg(special.join("target/.nextest-git-bin/pipe"))
        .status()
        .expect("run mkfifo");
    assert!(made.success());
    let wts = [&elsewhere, &behind, &special];
    for wt in wts {
        age(wt, 30);
    }

    let plan = fx.plan();
    for wt in wts {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{e}");
        assert!(
            reasons(e).contains(&"ignored_files_outside_build_output".to_string()),
            "{e}"
        );
    }
}

// SPEC-20261221-gc-plan-merged-clean AC-4
#[test]
fn disposable_stand_ins_flycheck_and_dist_let_a_merged_worktree_be_removed() {
    let fx = fixture();
    exclude_extra(&fx);
    let made = fx.landed_with_build("made");
    put_files(
        &made,
        &[
            "target/windows-stand-ins/bin/cc.exe",
            "target/flycheck0/stderr",
            "docs-site/dist/index.html",
        ],
        30,
    );
    age(&made, 30);
    // A worktree whose only leftover is one folder of the table: deleted, never moved as notes.
    let only = fx.landed_with_build("only");
    put_files(&only, &["target/flycheck0/stderr"], 30);
    age(&only, 30);
    let stray = fx.landed_with_build("stray");
    put_files(
        &stray,
        &[
            "target/flycheck0/stderr",
            "docs-site/dist/index.html",
            "stray.dat",
        ],
        30,
    );
    age(&stray, 30);

    let plan = fx.plan();
    let e = entry(&plan, &made);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(
        e["disposable_rules"],
        json!(["docs_site_dist", "flycheck_cache", "windows_stand_ins"]),
        "{e}"
    );
    let e = entry(&plan, &only);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(e["disposable_rules"], json!(["flycheck_cache"]), "{e}");
    assert!(e["evidence_moves"].is_null(), "{e}");
    let e = entry(&plan, &stray);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(
        reasons(e).contains(&"ignored_files_outside_build_output".to_string()),
        "{e}"
    );
}

// SPEC-20261221-gc-plan-merged-clean AC-6
#[test]
fn the_apply_line_carries_the_page() {
    let fx = fixture();
    // The cursor of the second page is the first worktree's path, which holds a space.
    let spaced = fx.landed_at("gc-a", &fx.place("gc a"));
    profile_folder(&spaced.join("target/debug"), 1);
    let second = fx.landed_with_build("gc-b");
    let third = fx.landed_with_build("gc-c");
    for wt in [&spaced, &second, &third] {
        age(wt, 30);
    }
    let first_page = fx.plan_with("empty", &["--max-checked", "1"]);
    let cursor = first_page["next_cursor"].as_str().unwrap().to_string();
    assert!(cursor.contains("gc a"), "{first_page}");

    let page = fx.plan_with("empty", &["--cursor", &cursor, "--max-checked", "1"]);
    let line = page["apply"].as_str().unwrap();
    assert!(
        line.contains(&format!("--cursor '{cursor}' ")),
        "the cursor is one quoted word: {line}"
    );
    assert!(line.contains("--max-checked 1 "), "{line}");

    // The line, read by a shell and run, removes only the confirmed page.
    let rest = line
        .replace("<the user's confirmation reference>", "fixture-approved")
        .strip_prefix("moai ")
        .unwrap_or_else(|| panic!("{line}"))
        .to_string();
    let script = format!("set -- {rest}\nfor a in \"$@\"; do printf '%s\\0' \"$a\"; done");
    let out = Command::new("sh")
        .args(["-c", &script])
        .output()
        .expect("run sh");
    assert!(out.status.success(), "{line}");
    let words: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|w| !w.is_empty())
        .map(|w| String::from_utf8(w.to_vec()).unwrap())
        .collect();
    let at = words.iter().position(|w| w == "--cursor").unwrap();
    assert_eq!(words[at + 1], cursor, "{words:?}");
    let tokens: Vec<&str> = words.iter().map(String::as_str).collect();
    let applied = fx.moai(&tokens, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!second.exists(), "the page's worktree stayed: {applied}");
    assert!(
        spaced.exists() && third.exists(),
        "outside the page: {applied}"
    );
}

// SPEC-20261221-gc-plan-merged-clean AC-3
#[test]
fn earlier_receipt_forms_let_a_merged_worktree_be_removed_and_extras_keep_it() {
    let fx = fixture();
    let head12 = |wt: &Path| git(wt, &["rev-parse", "HEAD"])[..12].to_string();
    // The earlier forms: a submit folder with `06-check_affected.log` in place of the five gate
    // logs, and a check folder with no summary, holding step logs and an OS result note.
    let earlier = fx.landed_with_build("earlier");
    let h = head12(&earlier);
    put_files(
        &earlier,
        &[
            &format!("target/submit-{h}/01-diff_check.log"),
            &format!("target/submit-{h}/02-fmt.log"),
            &format!("target/submit-{h}/06-check_affected.log"),
            &format!("target/check-affected-{h}/01-fmt.log"),
            &format!("target/check-affected-{h}/02-clippy.log"),
            &format!("target/check-affected-{h}/os-windows.txt"),
        ],
        30,
    );
    age(&earlier, 30);
    // One more file, a link or a subfolder in either folder keeps the worktree.
    let mut kept = Vec::new();
    for (name, extra) in [
        ("extra-submit", "target/submit-HEAD/notes.md"),
        ("extra-check", "target/check-affected-HEAD/notes.md"),
        ("dir-submit", "target/submit-HEAD/more/01-fmt.log"),
        ("dir-check", "target/check-affected-HEAD/more/01-fmt.log"),
    ] {
        let wt = fx.landed_with_build(name);
        let h = head12(&wt);
        put_files(&wt, &[&extra.replace("HEAD", &h)], 30);
        let base = if extra.contains("submit") {
            format!("target/submit-{h}/01-fmt.log")
        } else {
            format!("target/check-affected-{h}/01-fmt.log")
        };
        put_files(&wt, &[&base], 30);
        age(&wt, 30);
        kept.push(wt);
    }
    // A summary-less check folder of a head the integration line lacks is no evidence.
    let off = fx.landed_with_build("off-line");
    put_files(&off, &["target/check-affected-deadbeef1234/01-fmt.log"], 30);
    age(&off, 30);
    kept.push(off);
    for (name, folder) in [("link-submit", "submit"), ("link-check", "check-affected")] {
        let wt = fx.landed_with_build(name);
        let h = head12(&wt);
        put_files(&wt, &[&format!("target/{folder}-{h}/01-fmt.log")], 30);
        std::os::unix::fs::symlink("../../a.txt", wt.join(format!("target/{folder}-{h}/link")))
            .unwrap();
        age(&wt, 30);
        kept.push(wt);
    }

    let plan = fx.plan();
    let e = entry(&plan, &earlier);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(
        e["evidence_kinds"],
        json!(["check_affected", "submit"]),
        "{e}"
    );
    for wt in &kept {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{e}");
        assert!(
            reasons(e).contains(&"ignored_files_outside_build_output".to_string()),
            "{e}"
        );
    }
}

/// A child process that is killed when the guard drops, so a failed assertion leaves none.
struct Child(std::process::Child);

impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Fx {
    /// [`Fx::moai`] with the machine's real process and open-file table: no test seam.
    fn moai_real(&self, args: &[&str]) -> Value {
        let out = self
            .home
            .command(args)
            .current_dir(self.home.path())
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env_remove("MOAI_TEST_PROCESS_TABLE")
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
}

// SPEC-20261221-gc-plan-merged-clean AC-5, AC-8: the dangerous path for real, in a temporary
// repository and HOME, with the machine's own process table. Five merged worktrees pass the
// disposable and receipt rules; one is removed and the four the guards name are kept.
#[test]
fn the_dangerous_path_runs_for_real_and_keeps_what_the_guards_name() {
    let fx = fixture();
    exclude_extra(&fx);
    let outside = outside_file(&fx, "git");

    let removed = fx.landed_with_build("removed");
    fs::create_dir_all(removed.join("target/.nextest-git-bin")).unwrap();
    std::os::unix::fs::symlink(&outside, removed.join("target/.nextest-git-bin/git")).unwrap();
    old_link(&removed.join("target/.nextest-git-bin/git"));

    let linked = fx.landed_with_build("linked");
    fs::create_dir_all(linked.join("target/hook-bash-boundary-tests")).unwrap();
    std::os::unix::fs::symlink(&outside, linked.join("target/hook-bash-boundary-tests/git"))
        .unwrap();

    let held = fx.landed_with_build("held");
    put_files(&held, &["target/flycheck0/stderr"], 30);
    let reserved = fx.landed_with_build("reserved");
    put_files(&reserved, &["target/flycheck0/stderr"], 30);
    let cwd = fx.landed_with_build("cwd");
    put_files(&cwd, &["target/flycheck0/stderr"], 30);
    for wt in [&removed, &linked, &held, &reserved, &cwd] {
        age(wt, 30);
    }
    // A live child holds a file of `held` open; another has `cwd` as its working directory.
    let _opener = Child(
        Command::new("sh")
            .args(["-c", "exec 3<\"$1\"; exec sleep 120", "sh"])
            .arg(held.join("target/flycheck0/stderr"))
            .spawn()
            .expect("spawn the opener"),
    );
    let _worker = Child(
        Command::new("sleep")
            .arg("120")
            .current_dir(&cwd)
            .spawn()
            .expect("spawn the worker"),
    );
    fx.take(&["--worktree", reserved.to_str().unwrap()]);
    std::thread::sleep(Duration::from_millis(500));

    let at = now().to_string();
    let project = fx.project.to_str().unwrap();
    let planned = fx.moai_real(&[
        "worktree-remove-plan",
        project,
        "--integration-ref",
        "integ",
        "--now-unix",
        &at,
    ]);
    assert_eq!(planned["ok"], json!(true), "{planned}");
    let plan = planned["result"].clone();
    assert_eq!(entry(&plan, &removed)["action"], json!("remove"), "{plan}");
    for (wt, why) in [
        (&linked, "ignored_files_outside_build_output"),
        (&held, "file_open_in_use"),
        (&reserved, "live_claim"),
        (&cwd, "process_in_use"),
    ] {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{why}: {e}");
        assert!(reasons(e).contains(&why.to_string()), "{why}: {e}");
    }

    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let applied = fx.moai_real(&[
        "worktree-remove-apply",
        project,
        "--integration-ref",
        "integ",
        "--now-unix",
        &at,
        "--plan-digest",
        &digest,
        "--permission-reference",
        "fixture-approved",
    ]);
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!removed.exists(), "the clean worktree stayed: {applied}");
    assert_eq!(fs::read_to_string(&outside).unwrap(), "outside\n");
    for wt in [&linked, &held, &reserved, &cwd] {
        assert!(wt.exists(), "{} was removed: {applied}", wt.display());
        assert!(fx.registered(wt), "{} lost its registration", wt.display());
    }
}

// SPEC-20261222-worktree-remove-merged-records AC-6 (REQ-6, REQ-7, REQ-12): the machine's own
// process table. The loose-file worktree goes with its records at the destination; a held-open
// record, a reservation, the current directory and a link each keep theirs.
#[test]
fn the_dangerous_path_of_loose_records_runs_for_real() {
    let fx = fixture();
    let outside = outside_file(&fx, "note.md");
    let records = [
        "target/note.md",
        "target/run.log",
        "target/audit-q/clippy.log",
    ];
    let made = |name: &str| {
        let wt = fx.landed_with_build(name);
        put_files(&wt, &records, 30);
        wt
    };
    let removed = made("loose-removed");
    let held = made("loose-held");
    let reserved = made("loose-reserved");
    let cwd = made("loose-cwd");
    let linked = made("loose-linked");
    std::os::unix::fs::symlink(&outside, linked.join("target/away")).unwrap();
    old_link(&linked.join("target/away"));
    for wt in [&removed, &held, &reserved, &cwd, &linked] {
        age(wt, 30);
    }
    // A live child holds a record of `held` open; another has `cwd` as its working directory.
    let _opener = Child(
        Command::new("sh")
            .args(["-c", "exec 3<\"$1\"; exec sleep 120", "sh"])
            .arg(held.join("target/run.log"))
            .spawn()
            .expect("spawn the opener"),
    );
    let _worker = Child(
        Command::new("sleep")
            .arg("120")
            .current_dir(&cwd)
            .spawn()
            .expect("spawn the worker"),
    );
    fx.take(&["--worktree", reserved.to_str().unwrap()]);
    std::thread::sleep(Duration::from_millis(500));

    let at = now().to_string();
    let project = fx.project.to_str().unwrap();
    let planned = fx.moai_real(&[
        "worktree-remove-plan",
        project,
        "--integration-ref",
        "integ",
        "--now-unix",
        &at,
    ]);
    assert_eq!(planned["ok"], json!(true), "{planned}");
    let plan = planned["result"].clone();
    println!("plan: {plan}");
    assert_eq!(entry(&plan, &removed)["action"], json!("remove"), "{plan}");
    for (wt, why) in [
        (&held, "file_open_in_use"),
        (&reserved, "live_claim"),
        (&cwd, "process_in_use"),
        (&linked, "ignored_files_outside_build_output"),
    ] {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{why}: {e}");
        assert!(reasons(e).contains(&why.to_string()), "{why}: {e}");
    }

    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let applied = fx.moai_real(&[
        "worktree-remove-apply",
        project,
        "--integration-ref",
        "integ",
        "--now-unix",
        &at,
        "--plan-digest",
        &digest,
        "--permission-reference",
        "fixture-approved",
    ]);
    println!("apply: {applied}");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!removed.exists(), "the clean worktree stayed: {applied}");
    for rel in records {
        assert_eq!(
            fs::read_to_string(fx.moved_records("loose-removed").join(rel))
                .unwrap_or_else(|e| panic!("{rel}: {e}: {applied}")),
            "ignored\n"
        );
        for wt in [&held, &reserved, &cwd, &linked] {
            assert!(
                wt.join(rel).is_file(),
                "{} was moved: {applied}",
                wt.display()
            );
        }
    }
    for wt in [&held, &reserved, &cwd, &linked] {
        assert!(fx.registered(wt), "{} lost its registration", wt.display());
    }
    assert_eq!(fs::read_to_string(&outside).unwrap(), "outside\n");
}

// ---- SPEC-20261222-worktree-remove-apply-recheck: the apply classifies as the plan did, and
// `.` names the same project as its full path

/// The words a real shell makes of the ready-made apply line of `plan`, after the leading
/// `moai`, with the user's confirmation filled in.
fn apply_line_words(plan: &Value) -> Vec<String> {
    let line = plan["apply"]
        .as_str()
        .unwrap()
        .replace("<the user's confirmation reference>", "fixture-approved");
    let rest = line
        .strip_prefix("moai ")
        .unwrap_or_else(|| panic!("{line}"));
    let script = format!("set -- {rest}\nfor a in \"$@\"; do printf '%s\\0' \"$a\"; done");
    let out = Command::new("sh")
        .args(["-c", &script])
        .output()
        .expect("run sh");
    assert!(out.status.success(), "{line}");
    out.stdout
        .split(|b| *b == 0)
        .filter(|w| !w.is_empty())
        .map(|w| String::from_utf8(w.to_vec()).unwrap())
        .collect()
}

impl Fx {
    /// Runs the ready-made apply line of `plan` from the temporary HOME, outside the project.
    fn run_apply_line(&self, plan: &Value) -> Value {
        let words = apply_line_words(plan);
        let tokens: Vec<&str> = words.iter().map(String::as_str).collect();
        self.moai(&tokens, "empty")
    }

    /// The removal preview of `project`, as given, with `dir` as the current directory.
    fn plan_from(&self, dir: &Path, project: &str, now_unix: u64) -> Value {
        let at = now_unix.to_string();
        let out = self
            .home
            .command(&[
                "worktree-remove-plan",
                project,
                "--integration-ref",
                "integ",
                "--now-unix",
                &at,
            ])
            .current_dir(dir)
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("MOAI_TEST_PROCESS_TABLE", "empty")
            .output()
            .expect("run moai");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "not JSON: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    /// The folder an apply moves the records of the worktree `name` to, resolved the way the
    /// product resolves the project's reports folder.
    fn moved_records(&self, name: &str) -> PathBuf {
        moai_cli::home_workdir::reports_dir(self.home.path(), &self.project)
            .unwrap()
            .join("worktree-evidence")
            .join(name)
    }
}

// SPEC-20261222-worktree-remove-apply-recheck AC-1
#[test]
fn mixed_evidence_and_disposable_files_are_removed_by_the_ready_made_line() {
    let fx = fixture();
    exclude_extra(&fx);
    let outside = outside_file(&fx, "git");
    let wt = fx.landed_with_build("mixed");
    write(&wt.join("target/audit/note.md"), "lane note\n");
    write(&wt.join("target/audit/sub/log.txt"), "lane log\n");
    fs::create_dir_all(wt.join("target/.nextest-git-bin")).unwrap();
    std::os::unix::fs::symlink(&outside, wt.join("target/.nextest-git-bin/git")).unwrap();
    old_link(&wt.join("target/.nextest-git-bin/git"));
    put_files(&wt, &["CLAUDE.local.md"], 30);
    age(&wt, 30);

    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(e["evidence_kinds"], json!(["lane_notes"]), "{e}");
    assert_eq!(
        e["disposable_rules"],
        json!(["local_claude_md_copy", "nextest_git_bin"]),
        "{e}"
    );

    let applied = fx.run_apply_line(&plan);
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/mixed"],
        "the plan says remove, so the apply removes: {applied}"
    );
    let moved = fx.moved_records("mixed").join("target/audit");
    assert_eq!(
        fs::read_to_string(moved.join("note.md")).unwrap_or_else(|e| panic!("{e}: {applied}")),
        "lane note\n"
    );
    assert_eq!(
        fs::read_to_string(moved.join("sub/log.txt")).unwrap_or_else(|e| panic!("{e}: {applied}")),
        "lane log\n"
    );
    assert!(!wt.exists(), "the worktree stayed: {applied}");
    assert!(!fx.registered(&wt), "{applied}");
    assert_eq!(fs::read_to_string(&outside).unwrap(), "outside\n");
}

// SPEC-20261222-worktree-remove-apply-recheck AC-3
#[test]
fn project_dot_plans_as_the_full_path_does_and_its_apply_line_removes() {
    let fx = fixture();
    let wt = fx.landed_with_build("dot");
    write(&wt.join("target/audit/note.md"), "lane note\n");
    age(&wt, 30);

    let at = now();
    let full = fx.plan_from(&fx.project, fx.project.to_str().unwrap(), at);
    let e = entry(&full, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(e["evidence_kinds"], json!(["lane_notes"]), "{e}");

    let dot = fx.plan_from(&fx.project, ".", at);
    assert_eq!(dot["candidates"], full["candidates"]);
    assert_eq!(dot["plan_digest"], full["plan_digest"], "{dot}");
    assert_eq!(dot["apply"], full["apply"]);

    // The line names the project by its absolute path, so it runs from anywhere.
    let applied = fx.run_apply_line(&dot);
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/dot"],
        "{applied}"
    );
    assert_eq!(
        fs::read_to_string(fx.moved_records("dot").join("target/audit/note.md"))
            .unwrap_or_else(|e| panic!("{e}: {applied}")),
        "lane note\n"
    );
    assert!(!wt.exists() && !fx.registered(&wt), "{applied}");
}

// SPEC-20261222-worktree-remove-apply-recheck AC-4
#[test]
fn reports_unresolved_is_named_in_the_answer_and_the_records_keep_the_worktree() {
    let fx = fixture();
    let wt = fx.landed_with_build("records");
    write(&wt.join("target/audit/note.md"), "lane note\n");
    age(&wt, 30);

    // With a HOME the records are movable, so what keeps the worktree below is the HOME alone.
    let resolved = fx.plan();
    assert_eq!(
        entry(&resolved, &wt)["action"],
        json!("remove"),
        "{resolved}"
    );

    let at = now().to_string();
    let out = fx
        .home
        .command(&[
            "worktree-remove-plan",
            fx.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
        ])
        .current_dir(fx.home.path())
        .env_remove("HOME")
        .env_remove("USERPROFILE")
        .env("CLAUDE_CODE_SESSION_ID", SESSION)
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("MOAI_TEST_PROCESS_TABLE", "empty")
        .output()
        .expect("run moai");
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "not JSON: {} / {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(answer["ok"], json!(true), "{answer}");
    let plan = &answer["result"];
    let e = entry(plan, &wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    // Without a HOME the claims cannot be read either, so the reason names that; the records
    // stay kept files that no move takes.
    assert_eq!(e["ignored_kept"], json!(["target/audit"]), "{e}");
    assert!(e["evidence_moves"].is_null(), "{e}");
    assert!(wt.join("target/audit/note.md").is_file(), "{e}");
    let field = plan["evidence_reports"]
        .as_object()
        .unwrap_or_else(|| panic!("no evidence_reports in the answer: {plan}"));
    assert_eq!(field.get("folder"), Some(&Value::Null), "{plan}");
    assert!(
        field
            .get("reason")
            .and_then(Value::as_str)
            .is_some_and(|r| !r.is_empty()),
        "{plan}"
    );

    // The resolved answer names the folder and gives no null.
    let folder = moai_cli::home_workdir::reports_dir(fx.home.path(), &fx.project).unwrap();
    assert_eq!(
        resolved["evidence_reports"],
        json!({"folder": folder.to_str().unwrap()}),
        "{resolved}"
    );
}

impl Fx {
    /// The answer of the plan `command` over `project`, run from the temporary HOME; with
    /// `home_set` off the child has no `HOME` and no `USERPROFILE`.
    fn plan_answer(&self, command: &str, project: &Path, home_set: bool) -> Value {
        let at = now().to_string();
        let mut cmd = self.home.command(&[
            command,
            project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
        ]);
        cmd.current_dir(self.home.path())
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("MOAI_TEST_PROCESS_TABLE", "empty");
        if !home_set {
            cmd.env_remove("HOME").env_remove("USERPROFILE");
        }
        let out = cmd.output().expect("run moai");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "not JSON: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }
}

// SPEC-20261222-worktree-remove-apply-recheck REQ-3: a linked worktree given as the project names
// the reports folder after the primary checkout, in the removal preview and in the trim plan.
#[test]
fn project_dot_or_a_linked_worktree_path_names_one_reports_folder() {
    let fx = fixture();
    let wt = fx.landed_with_build("records");
    write(&wt.join("target/audit/note.md"), "lane note\n");
    age(&wt, 30);
    let via = fx.landed_with_build("via");
    age(&via, 30);
    let folder = moai_cli::home_workdir::reports_dir(fx.home.path(), &fx.project).unwrap();

    let removal = fx.plan_answer("worktree-remove-plan", &via, true);
    assert_eq!(
        entry(&removal, &wt)["evidence_moves"][0]["destination"],
        json!(folder
            .join("worktree-evidence/records/target/audit")
            .to_str()
            .unwrap()),
        "{removal}"
    );
    let trim = fx.plan_answer("worktree-gc-plan", &via, true);
    for plan in [&removal, &trim] {
        assert_eq!(
            plan["evidence_reports"],
            json!({"folder": folder.to_str().unwrap()}),
            "{plan}"
        );
    }
}

// SPEC-20261222-worktree-remove-apply-recheck REQ-4: the trim plan's answer carries the field
// too, in both forms.
#[test]
fn reports_unresolved_or_resolved_is_named_by_the_trim_plan_too() {
    let fx = fixture();
    let folder = moai_cli::home_workdir::reports_dir(fx.home.path(), &fx.project).unwrap();
    let resolved = fx.plan_answer("worktree-gc-plan", &fx.project, true);
    assert_eq!(
        resolved["evidence_reports"],
        json!({"folder": folder.to_str().unwrap()}),
        "{resolved}"
    );

    let unresolved = fx.plan_answer("worktree-gc-plan", &fx.project, false);
    let field = unresolved["evidence_reports"]
        .as_object()
        .unwrap_or_else(|| panic!("no evidence_reports in the answer: {unresolved}"));
    assert_eq!(field.get("folder"), Some(&Value::Null), "{unresolved}");
    assert!(
        field
            .get("reason")
            .and_then(Value::as_str)
            .is_some_and(|r| !r.is_empty()),
        "{unresolved}"
    );
}

// SPEC-20261222-worktree-remove-apply-recheck AC-6: the dangerous path for real, in a temporary
// repository and HOME, with the machine's own process table. Every worktree is mixed (a lane-notes
// folder beside disposable files); one is removed by the ready-made apply line and the three the
// guards name are kept with their notes in place.
#[test]
fn mixed_evidence_dangerous_path_keeps_what_the_guards_name() {
    let fx = fixture();
    exclude_extra(&fx);
    let outside = outside_file(&fx, "git");
    let mixed = |name: &str| {
        let wt = fx.landed_with_build(name);
        write(&wt.join("target/audit/note.md"), &format!("{name} notes\n"));
        put_files(&wt, &["target/flycheck0/stderr"], 30);
        wt
    };

    let removed = mixed("removed");
    fs::create_dir_all(removed.join("target/.nextest-git-bin")).unwrap();
    std::os::unix::fs::symlink(&outside, removed.join("target/.nextest-git-bin/git")).unwrap();
    old_link(&removed.join("target/.nextest-git-bin/git"));
    let held = mixed("held");
    let reserved = mixed("reserved");
    let cwd = mixed("cwd");
    for wt in [&removed, &held, &reserved, &cwd] {
        age(wt, 30);
    }
    // A live child holds the note of `held` open, which a move would take from under it; another
    // has `cwd` as its working directory.
    let _opener = Child(
        Command::new("sh")
            .args(["-c", "exec 3<\"$1\"; exec sleep 120", "sh"])
            .arg(held.join("target/audit/note.md"))
            .spawn()
            .expect("spawn the opener"),
    );
    let _worker = Child(
        Command::new("sleep")
            .arg("120")
            .current_dir(&cwd)
            .spawn()
            .expect("spawn the worker"),
    );
    fx.take(&["--worktree", reserved.to_str().unwrap()]);
    std::thread::sleep(Duration::from_millis(500));

    let at = now().to_string();
    let planned = fx.moai_real(&[
        "worktree-remove-plan",
        fx.project.to_str().unwrap(),
        "--integration-ref",
        "integ",
        "--now-unix",
        &at,
    ]);
    eprintln!("plan: {planned}");
    assert_eq!(planned["ok"], json!(true), "{planned}");
    let plan = planned["result"].clone();
    let e = entry(&plan, &removed);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(e["evidence_kinds"], json!(["lane_notes"]), "{e}");
    assert_eq!(
        e["disposable_rules"],
        json!(["flycheck_cache", "nextest_git_bin"]),
        "{e}"
    );
    // Each guard's reason, and every reason its own holder can cause: a working directory is
    // also an entry of the open-file table.
    for (wt, why, may) in [
        (&held, "file_open_in_use", &["file_open_in_use"][..]),
        (&reserved, "live_claim", &["live_claim"][..]),
        (
            &cwd,
            "process_in_use",
            &["process_in_use", "file_open_in_use"][..],
        ),
    ] {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{why}: {e}");
        assert_eq!(e["evidence_kinds"], json!(["lane_notes"]), "{why}: {e}");
        assert_eq!(
            e["disposable_rules"],
            json!(["flycheck_cache"]),
            "{why}: {e}"
        );
        let said = reasons(e);
        assert!(said.contains(&why.to_string()), "{why}: {e}");
        // Nothing but the guard says to stay.
        assert!(said.iter().all(|r| may.contains(&r.as_str())), "{why}: {e}");
    }

    let words = apply_line_words(&plan);
    let tokens: Vec<&str> = words.iter().map(String::as_str).collect();
    let applied = fx.moai_real(&tokens);
    eprintln!("apply: {applied}");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/removed"],
        "{applied}"
    );
    assert!(!removed.exists() && !fx.registered(&removed), "{applied}");
    assert_eq!(
        fs::read_to_string(fx.moved_records("removed").join("target/audit/note.md"))
            .unwrap_or_else(|e| panic!("{e}: {applied}")),
        "removed notes\n"
    );
    assert_eq!(fs::read_to_string(&outside).unwrap(), "outside\n");
    for (name, wt) in [("held", &held), ("reserved", &reserved), ("cwd", &cwd)] {
        assert!(fx.registered(wt), "{name} lost its registration: {applied}");
        assert_eq!(
            fs::read_to_string(wt.join("target/audit/note.md"))
                .unwrap_or_else(|e| panic!("{name}: {e}: {applied}")),
            format!("{name} notes\n")
        );
        assert!(wt.join("target/flycheck0/stderr").is_file(), "{name}");
        assert!(!fx.moved_records(name).exists(), "{name}: {applied}");
    }
}

// SPEC-20261222-worktree-remove-apply-recheck REQ-5: the ready-made line names the primary
// checkout, so a preview made over a linked worktree never points the apply at a folder that the
// apply itself removes.
#[test]
fn project_dot_or_a_linked_path_apply_line_outlives_the_worktree_it_was_previewed_over() {
    let fx = fixture();
    // `a-via` sorts first, so it is already gone when `records` is acted on.
    let via = fx.landed_with_build("a-via");
    age(&via, 30);
    let wt = fx.landed_with_build("records");
    write(&wt.join("target/audit/note.md"), "lane note\n");
    age(&wt, 30);

    let at = now();
    let full = fx.plan_from(&fx.project, fx.project.to_str().unwrap(), at);
    // `.` inside the linked worktree: the preview keeps the folder it runs in.
    let inside = fx.plan_from(&via, ".", at);
    assert_eq!(reasons(entry(&inside, &via)), ["current_directory"]);
    // The worktree's own path, from outside it: that worktree is itself planned `remove`.
    let linked = fx.plan_from(fx.home.path(), via.to_str().unwrap(), at);
    assert_eq!(entry(&linked, &via)["action"], json!("remove"), "{linked}");
    assert_eq!(linked["candidates"], full["candidates"]);
    assert_eq!(linked["plan_digest"], full["plan_digest"]);

    let applied = fx.run_apply_line(&linked);
    assert_eq!(
        applied["ok"],
        json!(true),
        "{applied}; a-via left: {}, records left: {}",
        via.exists(),
        wt.exists()
    );
    // Every line's digest, taken over the linked worktree, is the one the apply computes.
    assert_eq!(
        removed_paths(&applied),
        [".claude/worktrees/a-via", ".claude/worktrees/records"],
        "{applied}"
    );
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert_eq!(applied["result"]["prune"]["ran"], json!(true), "{applied}");
    assert_eq!(applied["result"]["prune"]["ok"], json!(true), "{applied}");
    assert!(!via.exists() && !fx.registered(&via), "{applied}");
    assert!(!wt.exists() && !fx.registered(&wt), "{applied}");
    assert_eq!(
        fs::read_to_string(fx.moved_records("records").join("target/audit/note.md"))
            .unwrap_or_else(|e| panic!("{e}: {applied}")),
        "lane note\n"
    );
    assert_eq!(linked["apply"], full["apply"]);
    assert_eq!(
        apply_line_words(&inside).last().map(String::as_str),
        fx.project.to_str()
    );
}

// ---- SPEC-20261231-landing-cleanup-same-rules: the shared credential-name guard (REQ-8) --------

/// Adds `names` to the common exclude file, so the credential-named files are ignored entries.
fn exclude_names(fx: &Fx, names: &[&str]) {
    let at = fx.project.join(".git/info/exclude");
    let mut text = fs::read_to_string(&at).unwrap_or_default();
    for name in names {
        if !text.contains(name) {
            text.push_str(name);
            text.push('\n');
        }
    }
    fs::write(at, text).unwrap();
}

/// AC-6 (D-6, B): in the preview a `.env` whose bytes are the primary checkout's own goes with
/// the removal, and the primary's file stays.
#[test]
fn secret_name_an_env_equal_to_the_primary_goes_in_the_preview() {
    let fx = fixture();
    exclude_names(&fx, &[".env"]);
    fs::write(fx.project.join(".env"), "A=1\n").unwrap();
    let wt = fx.landed("secret-equal");
    write(&wt.join(".env"), "A=1\n");
    age(&wt, 30);
    age_file(&wt.join(".env"), 30);
    let plan = fx.plan();
    assert_eq!(entry(&plan, &wt)["action"], json!("remove"), "{plan}");
    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.exists() && !fx.registered(&wt), "{applied}");
    assert_eq!(
        fs::read_to_string(fx.project.join(".env")).unwrap(),
        "A=1\n",
        "the primary's file is gone: {applied}"
    );
}

/// AC-6: a `.env` with other bytes, one the primary lacks and a linked one each keep the
/// worktree with the reason `secret_name` and the path alone; nothing moves.
#[test]
fn secret_name_a_env_that_is_not_the_primary_same_bytes_copy_keeps() {
    let fx = fixture();
    exclude_names(&fx, &[".env"]);
    fs::write(fx.project.join(".env"), "A=1\n").unwrap();
    let differs = fx.landed("secret-differs");
    write(&differs.join(".env"), "A=9\n");
    let absent = fx.landed("secret-absent");
    write(&absent.join(".env"), "B=2\n");
    let outside = fx.home.path().join("secret-outside");
    write(&outside.join(".env"), "C=3\n");
    let linked = fx.landed("secret-linked");
    std::os::unix::fs::symlink(&outside, linked.join(".env")).unwrap();
    for wt in [&differs, &absent, &linked] {
        age(wt, 30);
    }
    let plan = fx.plan();
    for (wt, shown) in [(&differs, ".env"), (&absent, ".env"), (&linked, ".env")] {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("skip"), "{e}");
        assert!(reasons(e).contains(&"secret_name".to_string()), "{e}");
        let kept = e["ignored_kept"].as_array().expect("ignored_kept");
        assert_eq!(kept, &vec![json!(shown)], "the path alone: {e}");
    }
    let applied = fx.apply(&plan, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    for wt in [&differs, &absent, &linked] {
        assert!(fx.registered(wt), "{applied}");
        assert!(wt.join(".env").symlink_metadata().is_ok(), "{applied}");
    }
    assert!(
        !moai_cli::home_workdir::reports_dir(fx.home.path(), &fx.project)
            .unwrap()
            .join("worktree-evidence")
            .exists(),
        "something reached the reports folder: {applied}"
    );
}

/// AC-6: a `.env` in a notes folder and a `.pem` in a folder the disposable table names keep
/// the worktree with `secret_name` and the path alone.
#[test]
fn secret_name_a_env_in_a_notes_folder_or_a_pem_in_a_disposable_folder_keeps() {
    let fx = fixture();
    exclude_names(&fx, &[".env", "docs/decisions-2026-11-08.md"]);
    let notes = fx.landed("secret-notes");
    write(&notes.join("target/notes-lane/note.md"), "lane note\n");
    write(&notes.join("target/notes-lane/.env"), "D=4\n");
    let pem = fx.landed("secret-pem");
    write(&pem.join("target/check-affected-x/server.pem"), "key\n");
    for wt in [&notes, &pem] {
        age(wt, 30);
    }
    let plan = fx.plan();
    let e = entry(&plan, &notes);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&"secret_name".to_string()), "{e}");
    let kept = e["ignored_kept"].as_array().expect("ignored_kept");
    assert_eq!(kept, &vec![json!("target/notes-lane/.env")], "{e}");
    let e = entry(&plan, &pem);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&"secret_name".to_string()), "{e}");
    let kept = e["ignored_kept"].as_array().expect("ignored_kept");
    assert_eq!(
        kept,
        &vec![json!("target/check-affected-x/server.pem")],
        "{e}"
    );
    let applied = fx.apply(&plan, "empty");
    assert!(
        notes.join("target/notes-lane/note.md").is_file(),
        "{applied}"
    );
    assert!(
        pem.join("target/check-affected-x/server.pem").is_file(),
        "{applied}"
    );
}
