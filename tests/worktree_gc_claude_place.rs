//! SPEC-20261129-worktree-build-trim: `worktree-gc-plan` and `worktree-gc-apply` trim the cargo
//! build folders of a landed worktree directly under the primary checkout's `.claude/worktrees/`,
//! and never remove it. Every case runs the real binary on a temporary repository; the process
//! and open-file table is the one a debug build reads from `MOAI_TEST_PROCESS_TABLE`.
#![cfg(unix)]
mod common;

use common::home::{Entry, TempHome};
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SESSION: &str = "aaaaaaaa-0000-4000-8000-00000000000a";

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

/// `target/` as a lane leaves it: the build folder, the files cargo keeps beside it, `tmp`, a
/// note folder and a separate target folder that holds a note beside its own build folder.
fn full_target(wt: &Path) {
    let t = wt.join("target");
    write(&t.join("CACHEDIR.TAG"), "Signature: cargo\n");
    write(&t.join(".rustc_info.json"), "{}");
    profile_folder(&t.join("debug"), 3);
    write(&t.join("tmp/scratch.txt"), "scratch\n");
    write(&t.join("hana/note.md"), "lane note\n");
    write(&t.join("sep/CACHEDIR.TAG"), "Signature: cargo\n");
    write(&t.join("sep/note.md"), "note beside the build folder\n");
    profile_folder(&t.join("sep/debug"), 1);
}

/// What `full_target` writes that no trim may take.
const KEPT: [&str; 5] = [
    "target/CACHEDIR.TAG",
    "target/.rustc_info.json",
    "target/tmp/scratch.txt",
    "target/hana/note.md",
    "target/sep/note.md",
];

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Thirty days after now: every change of a fixture is old.
fn later() -> String {
    (now() + 30 * 86_400).to_string()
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
    /// process and open-file table.
    fn moai(&self, args: &[&str], table: &str, cwd: &Path) -> Value {
        let out = self
            .home
            .command(args)
            .current_dir(cwd)
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("MOAI_TEST_PROCESS_TABLE", table)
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

    fn plan_with(&self, table: &str, extra: &[&str]) -> Value {
        let at = later();
        let mut args = vec![
            "worktree-gc-plan",
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
        ];
        args.extend_from_slice(extra);
        let v = self.moai(&args, table, self.home.path());
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    fn plan(&self) -> Value {
        self.plan_with("empty", &[])
    }

    /// The apply of `plan`: the whole envelope.
    fn apply_with(&self, plan: &Value, table: &str) -> Value {
        self.apply_extra(plan, table, &[])
    }

    /// [`Fx::apply_with`] with `extra` arguments, as the plan was made with.
    fn apply_extra(&self, plan: &Value, table: &str, extra: &[&str]) -> Value {
        let at = plan["now_unix"].as_u64().unwrap().to_string();
        let mut args = vec![
            "worktree-gc-apply",
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ];
        args.extend_from_slice(extra);
        self.moai(&args, table, self.home.path())
    }

    /// A landed worktree outside every `.claude/worktrees/` folder, with one build folder.
    fn outside_with_build(&self, name: &str) -> PathBuf {
        let home = fs::canonicalize(self.home.path()).unwrap();
        let wt = self.landed_at(name, &home.join("elsewhere").join(name));
        profile_folder(&wt.join("target/debug"), 1);
        wt
    }

    /// Takes a new card; `extra` names what its reservation records.
    fn take(&self, extra: &[&str]) {
        let project = self.project.to_str().unwrap();
        let moai = |args: &[&str]| {
            let v = self.moai(args, "empty", self.home.path());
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

/// `wt` is planned `skip` naming `reason`, and applying that plan takes none of its build.
/// Unless `reason` is the preserved place itself, the place must not be why it is skipped.
fn assert_skip(fx: &Fx, wt: &Path, table: &str, reason: &str) {
    let plan = fx.plan_with(table, &[]);
    let e = entry(&plan, wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&reason.to_string()), "{reason}: {e}");
    assert_eq!(
        reasons(e).contains(&"preserved_location".to_string()),
        reason == "preserved_location",
        "{reason}: {e}"
    );
    fx.apply_with(&plan, table);
    assert!(wt.join("target/debug/.cargo-lock").is_file(), "{reason}");
    assert!(fx.registered(wt), "{reason}");
}

// ---- REQ-1, REQ-2: what a trim takes and what it leaves

#[test]
fn trim_takes_only_the_build_folders_of_a_landed_worktree() {
    let fx = fixture();
    let wt = fx.landed("lane-a-work");
    full_target(&wt);
    write(&wt.join("loose.txt"), "untracked\n");
    let plan = fx.plan();
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("trim"), "{e}");
    assert_eq!(reasons(e), Vec::<String>::new(), "{e}");
    assert_eq!(
        e["trim_paths"],
        json!(["target/debug", "target/sep/debug"]),
        "{e}"
    );
    // REQ-8: the sizes are measured after the decisions.
    assert!(e["trim_bytes"].as_u64().unwrap() > 0, "{e}");
    assert!(plan["totals"]["trim_bytes"].as_u64().unwrap() > 0, "{plan}");
    let applied = fx.apply_with(&plan, "empty");
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(!wt.join("target/debug").exists());
    assert!(!wt.join("target/sep/debug").exists());
    for kept in KEPT {
        assert!(wt.join(kept).is_file(), "{kept} was taken");
    }
    assert!(wt.join("loose.txt").is_file());
    assert!(fx.registered(&wt));
    assert!(!git(&fx.project, &["branch", "--list", "lane/lane-a-work"]).is_empty());
}

#[test]
fn trim_never_becomes_a_removal_and_a_merge_commit_counts_as_work() {
    let fx = fixture();
    // Nothing but its build folder: elsewhere this is a `remove`.
    let bare = fx.landed_with_build("bare");
    // A worktree whose own commit is a merge it made, as a lander's merge worktree is.
    let merger = fx.fresh("merger", &fx.place("merger"));
    git(&merger, &["merge", "-q", "--no-ff", "-m", "join", "main"]);
    if git(&merger, &["rev-parse", "HEAD"]) == git(&fx.project, &["rev-parse", "integ"]) {
        // `main` is already in `integ`: give the merge a side branch of its own.
        git(&fx.project, &["checkout", "-q", "-b", "side", "main"]);
        write(&fx.project.join("side.txt"), "side\n");
        git(&fx.project, &["add", "side.txt"]);
        git(&fx.project, &["commit", "-q", "-m", "side"]);
        git(&fx.project, &["checkout", "-q", "main"]);
        git(&merger, &["merge", "-q", "--no-ff", "-m", "join", "side"]);
    }
    let head = git(&merger, &["rev-parse", "HEAD"]);
    git(&fx.project, &["update-ref", "refs/heads/integ", &head]);
    profile_folder(&merger.join("target/debug"), 1);
    let plan = fx.plan();
    for wt in [&bare, &merger] {
        let e = entry(&plan, wt);
        assert_eq!(e["action"], json!("trim"), "{e}");
        assert_eq!(e["trim_paths"], json!(["target/debug"]), "{e}");
    }
    assert_eq!(plan["totals"]["remove"], json!(0), "{plan}");
}

/// The dangerous path itself: the real binary deletes in a throwaway with links in `target/`
/// and the machine's real process and open-file tables (`real` injects none).
#[test]
fn trim_follows_no_link_to_a_build_folder() {
    let fx = fixture();
    let wt = fx.landed_with_build("linked");
    let outside = fx.home.path().join("outside");
    profile_folder(&outside.join("debug"), 1);
    std::os::unix::fs::symlink(&outside, wt.join("target/away")).unwrap();
    fs::create_dir_all(wt.join("target/own")).unwrap();
    std::os::unix::fs::symlink(outside.join("debug"), wt.join("target/own/debug")).unwrap();
    write(&wt.join("target/hana/note.md"), "lane note\n");
    let plan = fx.plan_with("real", &[]);
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("trim"), "{e}");
    assert_eq!(e["trim_paths"], json!(["target/debug"]), "{e}");
    let applied = fx.apply_with(&plan, "real");
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.join("target/debug").exists());
    assert!(outside.join("debug/.cargo-lock").is_file());
    assert!(outside.join("debug/deps/lib0.rlib").is_file());
    assert!(wt.join("target/away").exists());
    assert!(wt.join("target/own/debug").exists());
    assert!(wt.join("target/hana/note.md").is_file());
    assert!(fx.registered(&wt));
    assert!(!git(&fx.project, &["branch", "--list", "lane/linked"]).is_empty());
}

// ---- REQ-3, REQ-4, REQ-10: what keeps a worktree

#[test]
fn skip_a_reservation_that_names_the_path() {
    let fx = fixture();
    let wt = fx.landed_with_build("claimed");
    fx.take(&["--worktree", wt.to_str().unwrap()]);
    assert_skip(&fx, &wt, "empty", "live_claim");
}

#[test]
fn skip_a_reservation_that_names_only_the_branch() {
    let fx = fixture();
    let wt = fx.landed_with_build("by-branch");
    fx.take(&["--branch", "lane/by-branch"]);
    assert_skip(&fx, &wt, "empty", "live_claim");
}

#[test]
fn skip_a_reservation_recorded_as_a_relative_path() {
    let fx = fixture();
    let wt = fx.landed_with_build("relative");
    fx.take(&["--worktree", wt.to_str().unwrap()]);
    ledger::open_write(fx.home.path(), "demo")
        .unwrap()
        .with_write_tx(|tx, _| {
            tx.execute(
                "UPDATE reservation SET worktree = '.claude/worktrees/relative'",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    // The plan runs from the temporary HOME, not from the project.
    assert_skip(&fx, &wt, "empty", "live_claim");
}

#[test]
fn skip_a_process_working_inside() {
    let fx = fixture();
    let wt = fx.landed_with_build("busy");
    let table = fx.table(&format!("cwd {}\n", wt.join("target").display()));
    assert_skip(&fx, &wt, &table, "process_in_use");
}

#[test]
fn skip_a_file_held_open_inside() {
    let fx = fixture();
    let wt = fx.landed_with_build("held");
    let table = fx.table(&format!(
        "open {}\n",
        wt.join("target/debug/deps/lib0.rlib").display()
    ));
    assert_skip(&fx, &wt, &table, "file_open_in_use");
}

#[test]
fn skip_a_tracked_change_and_an_unmerged_head() {
    let fx = fixture();
    let dirty = fx.landed_with_build("dirty");
    write(&dirty.join("a.txt"), "changed\n");
    assert_skip(&fx, &dirty, "empty", "tracked_changes");
    let ahead = fx.landed_with_build("ahead");
    write(&ahead.join("more.txt"), "more\n");
    git(&ahead, &["add", "more.txt"]);
    git(&ahead, &["commit", "-q", "-m", "not landed"]);
    assert_skip(&fx, &ahead, "empty", "not_merged");
}

#[test]
fn skip_when_the_process_table_cannot_be_read() {
    let fx = fixture();
    let wt = fx.landed_with_build("blind");
    let missing = fx.home.path().join("no-such-table");
    let table = missing.to_str().unwrap().to_string();
    assert_skip(&fx, &wt, &table, "process_check_unavailable");
}

#[test]
fn skip_when_the_claims_cannot_be_read() {
    let fx = fixture();
    let wt = fx.landed_with_build("unknown");
    let ledger_file = ledger::ledger_path(fx.home.path(), "demo").unwrap();
    for suffix in ["", "-wal", "-shm"] {
        let mut name = ledger_file.clone().into_os_string();
        name.push(suffix);
        let _ = fs::remove_file(PathBuf::from(name));
    }
    fs::write(&ledger_file, "not a database").unwrap();
    assert_skip(&fx, &wt, "empty", "claim_check_unavailable");
}

// ---- REQ-11, REQ-4: a commit of its own

#[test]
fn own_commit_is_asked_of_a_new_worktree() {
    let fx = fixture();
    let wt = fx.fresh("new", &fx.place("new"));
    profile_folder(&wt.join("target/debug"), 1);
    assert_skip(&fx, &wt, "empty", "no_own_commit");
}

#[test]
fn own_commit_is_asked_again_after_a_switch_to_a_new_branch() {
    let fx = fixture();
    let wt = fx.landed_with_build("reused");
    fx.landed("other");
    git(&wt, &["checkout", "-q", "-b", "lane/next", "integ"]);
    assert_skip(&fx, &wt, "empty", "no_own_commit");
}

#[test]
fn own_commit_is_missing_in_a_checkout_of_a_landed_head() {
    let fx = fixture();
    fx.landed("author");
    let at = fx.place("reader");
    git(
        &fx.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            at.to_str().unwrap(),
            "integ",
        ],
    );
    profile_folder(&at.join("target/debug"), 1);
    assert_skip(&fx, &at, "empty", "no_own_commit");
}

#[test]
fn own_commit_is_unknown_without_the_head_log() {
    let fx = fixture();
    let wt = fx.landed_with_build("no-log");
    let gitdir = PathBuf::from(git(&wt, &["rev-parse", "--absolute-git-dir"]));
    fs::remove_file(gitdir.join("logs/HEAD")).unwrap();
    assert_skip(&fx, &wt, "empty", "own_commit_unknown");
}

// ---- REQ-5: what stays preserved

#[test]
fn keep_every_other_claude_worktrees_path_preserved() {
    let fx = fixture();
    let deeper = fx.landed_at("deeper", &fx.project.join(".claude/worktrees/group/deeper"));
    let slot = fx.landed_at("slot", &fx.place("lane-01"));
    let away = fx.landed_at(
        "away",
        &fs::canonicalize(fx.home.path())
            .unwrap()
            .join("elsewhere/.claude/worktrees/away"),
    );
    for wt in [&deeper, &slot, &away] {
        profile_folder(&wt.join("target/debug"), 1);
        assert_skip(&fx, wt, "empty", "preserved_location");
    }
    let plan = fx.plan();
    assert!(reasons(entry(&plan, &slot)).contains(&"fixed_slot".to_string()));
}

// ---- REQ-12: what appears after the plan

#[test]
fn apply_takes_nothing_when_a_claim_a_process_or_a_file_appears_after_the_plan() {
    for case in ["path", "branch", "process", "open", "build"] {
        let fx = fixture();
        let wt = fx.landed_with_build("late");
        let plan = fx.plan();
        assert_eq!(entry(&plan, &wt)["action"], json!("trim"), "{case}");
        let mut table = "empty".to_string();
        match case {
            "path" => fx.take(&["--worktree", wt.to_str().unwrap()]),
            "branch" => fx.take(&["--branch", "lane/late"]),
            "process" => table = fx.table(&format!("cwd {}\n", wt.display())),
            "open" => {
                table = fx.table(&format!(
                    "open {}\n",
                    wt.join("target/debug/.cargo-lock").display()
                ))
            }
            _ => profile_folder(&wt.join("target/release"), 1),
        }
        let applied = fx.apply_with(&plan, &table);
        assert_eq!(applied["ok"], json!(false), "{case}: {applied}");
        assert!(wt.join("target/debug/.cargo-lock").is_file(), "{case}");
    }
}

// ---- REQ-7, REQ-8, REQ-9: the order under a cut budget

/// Sets the modification time of every path the change age reads to `days` days ago.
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

/// The worktrees a plan examined: those with a build folder that are not `budget_spent`.
fn examined(plan: &Value) -> Vec<String> {
    let mut names: Vec<String> = plan["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["path"] != ".")
        .filter(|c| {
            let r = reasons(c);
            !r.contains(&"budget_spent".to_string()) && !r.contains(&"no_build_output".to_string())
        })
        .map(|c| {
            c["path"]
                .as_str()
                .unwrap()
                .rsplit('/')
                .next()
                .unwrap()
                .to_string()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn budget_goes_to_the_oldest_build_folders_first_and_then_the_larger() {
    let fx = fixture();
    // Listed first, with no build folder at all.
    let empty = fx.landed("a-empty");
    // Names sort against the wanted order, so the listing order alone would fail.
    for (name, days, deps) in [
        ("b-new", 1, 9),
        ("m-small", 5, 1),
        ("n-big", 5, 4),
        ("z-old", 10, 1),
    ] {
        let wt = fx.landed(name);
        profile_folder(&wt.join("target/debug"), deps);
        age(&wt, days);
    }
    let one = fx.plan_with("empty", &["--max-checked", "1"]);
    assert_eq!(examined(&one), ["z-old"], "{one}");
    let e = entry(&one, &empty);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert!(reasons(e).contains(&"no_build_output".to_string()), "{e}");
    assert!(!reasons(e).contains(&"budget_spent".to_string()), "{e}");
    let first = fx.plan_with("empty", &["--max-checked", "2"]);
    assert_eq!(examined(&first), ["n-big", "z-old"], "{first}");
    assert_eq!(first["remaining"], json!(2), "{first}");
    let cursor = first["next_cursor"].as_str().unwrap().to_string();
    assert!(cursor.ends_with("n-big"), "{first}");
    let second = fx.plan_with("empty", &["--max-checked", "2", "--cursor", &cursor]);
    assert_eq!(examined(&second), ["b-new", "m-small"], "{second}");
}

// ---- SPEC-20261201-cargo-gc-prune REQ-1, REQ-2, REQ-3: `--claude-place-only`

const PLACE_ONLY: &str = "--claude-place-only";

/// The `path` of every candidate, in the plan's order.
fn paths(plan: &Value) -> Vec<&str> {
    plan["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["path"].as_str().unwrap())
        .collect()
}

// SPEC-20261201-cargo-gc-prune AC-1
#[test]
fn only_the_place_is_planned_and_applied_with_the_option() {
    let fx = fixture();
    let inside = fx.landed_with_build("inside");
    let outside = fx.outside_with_build("outside");
    // Without the option: the primary and both worktrees, as before.
    let plain = fx.plan();
    let all = [".", ".claude/worktrees/inside", outside.to_str().unwrap()];
    assert_eq!(paths(&plain), all, "{plain}");
    assert_eq!(entry(&plain, &inside)["action"], json!("trim"), "{plain}");
    assert_eq!(
        entry(&plain, &outside)["action"],
        json!("remove"),
        "{plain}"
    );
    let only = fx.plan_with("empty", &[PLACE_ONLY]);
    assert_eq!(paths(&only), [".claude/worktrees/inside"], "{only}");
    assert_eq!(entry(&only, &inside)["action"], json!("trim"), "{only}");
    let applied = fx.apply_extra(&only, "empty", &[PLACE_ONLY]);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!inside.join("target/debug").exists());
    assert!(outside.join("outside.txt").is_file());
    assert!(outside.join("target/debug/.cargo-lock").is_file());
    assert!(outside.join("target/debug/deps/lib0.rlib").is_file());
    assert!(fx.registered(&outside));
}

// SPEC-20261201-cargo-gc-prune AC-1
#[test]
fn only_a_direct_child_of_the_place_is_a_candidate_with_the_option() {
    let fx = fixture();
    let outer = fx.landed_with_build("outer");
    let deeper = fx.landed_at("deeper", &outer.join(".claude/worktrees/deeper"));
    profile_folder(&deeper.join("target/debug"), 1);
    let plain = fx.plan();
    entry(&plain, &deeper);
    let only = fx.plan_with("empty", &[PLACE_ONLY]);
    assert_eq!(paths(&only), [".claude/worktrees/outer"], "{only}");
}

// SPEC-20261201-cargo-gc-prune AC-1
#[test]
fn only_the_place_even_when_a_worktree_outside_it_is_named() {
    let fx = fixture();
    let outside = fx.outside_with_build("named");
    let named = ["--worktree", outside.to_str().unwrap()];
    let plain = fx.plan_with("empty", &named);
    assert_eq!(
        entry(&plain, &outside)["action"],
        json!("remove"),
        "{plain}"
    );
    let extra = [PLACE_ONLY, named[0], named[1]];
    let only = fx.plan_with("empty", &extra);
    assert_eq!(paths(&only), Vec::<&str>::new(), "{only}");
    let applied = fx.apply_extra(&only, "empty", &extra);
    assert_eq!(applied["result"]["status"], json!("unchanged"), "{applied}");
    assert!(outside.join("named.txt").is_file());
    assert!(outside.join("target/debug/.cargo-lock").is_file());
    assert!(fx.registered(&outside));
}

// ---- SPEC-20261201-cargo-gc-prune REQ-4, REQ-5: the next build after a trim

/// A library with no dependency that is a workspace of its own.
const PROBE_MANIFEST: &str =
    "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n";

/// The toolchain's own binary folder, so no `rustup` proxy reads a home during the build.
fn toolchain_bin() -> PathBuf {
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .unwrap();
    assert!(out.status.success());
    PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("bin")
}

/// Runs the cargo of `bin` in `wt`, which must succeed. Its HOME and CARGO_HOME are below
/// `state`; the build folder and the compiler flags of the outer run do not reach it.
fn cargo_ok(bin: &Path, state: &Path, wt: &Path, args: &[&str]) {
    let out = common::cargo::cargo_at(bin.join("cargo"))
        .args(args)
        .current_dir(wt)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("HOME", state.join("home"))
        .env("CARGO_HOME", state.join("cargo-home"))
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "cargo {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// SPEC-20261201-cargo-gc-prune AC-2
#[test]
fn rebuild_after_a_trim_the_next_cargo_build_succeeds() {
    let fx = fixture();
    let wt = fx.fresh("crate", &fx.place("crate"));
    write(&wt.join("Cargo.toml"), PROBE_MANIFEST);
    write(
        &wt.join("src/lib.rs"),
        "pub fn answer() -> u32 {\n    1\n}\n",
    );
    let bin = toolchain_bin();
    // Cargo's own state lives outside the repository.
    let state = tempfile::tempdir().unwrap();
    let cargo = |args: &[&str]| cargo_ok(&bin, state.path(), &wt, args);
    cargo(&["generate-lockfile", "--offline"]);
    git(&wt, &["add", "Cargo.toml", "Cargo.lock", "src/lib.rs"]);
    git(&wt, &["commit", "-q", "-m", "crate"]);
    let head = git(&wt, &["rev-parse", "HEAD"]);
    git(&fx.project, &["update-ref", "refs/heads/integ", &head]);

    let output = wt.join("target/debug/libprobe.rlib");
    cargo(&["build", "--offline", "--locked"]);
    assert!(output.is_file(), "the first build made no output");
    let note = wt.join("target/hana/note.md");
    write(&note, "lane note\n");
    // A sibling in the place whose head `integ` did not take.
    let ahead = fx.fresh("ahead", &fx.place("ahead"));
    write(&ahead.join("more.txt"), "more\n");
    git(&ahead, &["add", "more.txt"]);
    git(&ahead, &["commit", "-q", "-m", "not landed"]);
    profile_folder(&ahead.join("target/debug"), 1);

    let plan = fx.plan_with("empty", &[PLACE_ONLY]);
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("trim"), "{e}");
    assert_eq!(e["trim_paths"], json!(["target/debug"]), "{e}");
    let sibling = entry(&plan, &ahead);
    assert_eq!(sibling["action"], json!("skip"), "{sibling}");
    assert_eq!(reasons(sibling), ["not_merged"], "{sibling}");
    let applied = fx.apply_extra(&plan, "empty", &[PLACE_ONLY]);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");

    assert!(!wt.join("target/debug").exists());
    assert!(wt.join("target").is_dir());
    assert_eq!(fs::read_to_string(&note).unwrap(), "lane note\n");
    assert!(ahead.join("target/debug/.cargo-lock").is_file());
    assert!(ahead.join("target/debug/deps/lib0.rlib").is_file());
    assert!(fx.registered(&wt));

    cargo(&["build", "--offline", "--locked"]);
    assert!(output.is_file(), "the next build made no output");
    assert_eq!(fs::read_to_string(&note).unwrap(), "lane note\n");
}

// ---- SPEC-20261201-cargo-gc-prune REQ-6: a `target` that is a link

// SPEC-20261201-cargo-gc-prune AC-3
#[test]
fn linked_target_is_never_trimmed_in_the_place() {
    let fx = fixture();
    let wt = fx.landed("linked-target");
    let outside = fx.home.path().join("outside");
    profile_folder(&outside.join("debug"), 2);
    std::os::unix::fs::symlink(&outside, wt.join("target")).unwrap();
    // Every entry of the outside folder: path, kind, size, time and bytes.
    let outside_entries = || -> Vec<Entry> {
        let mut entries = fx.home.snapshot();
        entries.retain(|e| Path::new(&e.path).starts_with("outside"));
        entries
    };
    let before = outside_entries();
    assert!(
        before.iter().any(|e| e.path == "outside/debug/.cargo-lock"),
        "{before:?}"
    );
    // The link leads to a profile folder: a plan that followed it would find a build folder.
    assert!(wt.join("target/debug/.cargo-lock").is_file());

    let plan = fx.plan_with("empty", &[PLACE_ONLY]);
    assert_eq!(paths(&plan), [".claude/worktrees/linked-target"], "{plan}");
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("skip"), "{e}");
    assert_eq!(reasons(e), ["no_build_output"], "{e}");
    assert_eq!(e["trim_paths"], json!([]), "{e}");
    let applied = fx.apply_extra(&plan, "empty", &[PLACE_ONLY]);
    assert_eq!(applied["result"]["status"], json!("unchanged"), "{applied}");

    assert_eq!(outside_entries(), before);
    assert_eq!(fs::read_link(wt.join("target")).unwrap(), outside);
    assert!(fx.registered(&wt));
}
