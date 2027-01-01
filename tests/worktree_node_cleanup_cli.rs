//! SPEC-20261214-worktree-node-cleanup: the trim plan and the removal preview reclaim a
//! `node_modules` that a tracked lockfile can rebuild, in a merged idle worktree directly under
//! the primary checkout's `.claude/worktrees/`, and keep it on any doubt. Every case runs the
//! real binary on a temporary repository with a temporary HOME; the process and open-file table
//! is the one a debug build reads from `MOAI_TEST_PROCESS_TABLE`.
#![cfg(unix)]
mod common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SESSION: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const TRIM: &str = "worktree-gc";
const REMOVE: &str = "worktree-remove";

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

/// Thirty days after now: every change of a fixture is old.
fn later() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 30 * 86_400
}

/// A real-looking install: a package, a scoped package, the package manager's own files, dot
/// folders and a `.bin` link into a package.
fn install(wt: &Path) {
    let nm = wt.join("node_modules");
    write(&nm.join("pkg/package.json"), "{}\n");
    write(&nm.join("pkg/index.js"), "module.exports = 1;\n");
    write(&nm.join("@scope/lib/package.json"), "{}\n");
    write(&nm.join(".package-lock.json"), "{}\n");
    write(&nm.join(".cache/x"), "cache\n");
    fs::create_dir_all(nm.join(".bin")).unwrap();
    symlink("../pkg/index.js", nm.join(".bin/tool")).unwrap();
}

/// A cargo profile folder at `target/debug`.
fn build(wt: &Path) {
    write(&wt.join("target/debug/.cargo-lock"), "");
    write(&wt.join("target/debug/deps/lib0.rlib"), "bytes");
}

struct Fx {
    home: TempHome,
    project: PathBuf,
    lockfile_tracked: bool,
}

/// A registered project with `package.json` files and, when `lockfile_tracked`, a committed
/// `package-lock.json`. Without it the lockfile is ignored and every worktree holds a copy of
/// the primary's bytes, which the file rules call safe: only the index says it is not tracked.
fn fixture_with(lockfile_tracked: bool) -> Fx {
    let home = TempHome::new();
    let project = fs::canonicalize(home.project("demo")).unwrap();
    ledger::register(home.path(), "demo").unwrap();
    git(&project, &["init", "-q", "-b", "main"]);
    let lock_ignore = if lockfile_tracked {
        ""
    } else {
        "package-lock.json\n"
    };
    fs::write(
        project.join(".gitignore"),
        format!(
            "/{}/\ntarget/\n/.claude/\nnode_modules\nnotes.md\n{lock_ignore}",
            moai_cli::PROJECT_STATE_DIR
        ),
    )
    .unwrap();
    write(&project.join("package.json"), "{}\n");
    write(&project.join("apps/web/package.json"), "{}\n");
    write(&project.join("package-lock.json"), "{}\n");
    git(
        &project,
        &["add", ".gitignore", "package.json", "apps/web/package.json"],
    );
    if lockfile_tracked {
        git(&project, &["add", "package-lock.json"]);
    }
    git(&project, &["commit", "-q", "-m", "init"]);
    git(&project, &["branch", "integ"]);
    Fx {
        home,
        project,
        lockfile_tracked,
    }
}

fn fixture() -> Fx {
    fixture_with(true)
}

impl Fx {
    /// A worktree at `at` with one commit of its own that `integ` took by a fast-forward.
    fn landed_at(&self, name: &str, at: &Path) -> PathBuf {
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
        write(&at.join(format!("{name}.txt")), "work\n");
        git(at, &["add", &format!("{name}.txt")]);
        git(at, &["commit", "-q", "-m", name]);
        self.take_into_integ(at);
        if !self.lockfile_tracked {
            write(&at.join("package-lock.json"), "{}\n");
        }
        at.to_path_buf()
    }

    fn take_into_integ(&self, wt: &Path) {
        let head = git(wt, &["rev-parse", "HEAD"]);
        git(&self.project, &["update-ref", "refs/heads/integ", &head]);
    }

    fn landed(&self, name: &str) -> PathBuf {
        self.landed_at(name, &self.project.join(".claude/worktrees").join(name))
    }

    fn moai(&self, args: &[&str]) -> Value {
        let out = self
            .home
            .command(args)
            .current_dir(self.home.path())
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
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

    fn plan(&self, command: &str) -> Value {
        let name = format!("{command}-plan");
        let at = later().to_string();
        let v = self.moai(&[
            &name,
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
        ]);
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    }

    /// The apply of `plan` with its own digest: the whole envelope.
    fn apply(&self, command: &str, plan: &Value) -> Value {
        let name = format!("{command}-apply");
        let at = plan["now_unix"].as_u64().unwrap().to_string();
        self.moai(&[
            &name,
            self.project.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &at,
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ])
    }

    fn registered(&self, wt: &Path) -> bool {
        git(&self.project, &["worktree", "list", "--porcelain"])
            .lines()
            .any(|l| l == format!("worktree {}", wt.display()))
    }
}

fn entry<'a>(plan: &'a Value, wt: &Path) -> &'a Value {
    let want = wt.to_str().unwrap();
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

fn has_reason(e: &Value, reason: &str) -> bool {
    e["reasons"].as_array().unwrap().iter().any(|r| r == reason)
}

fn lists_node_modules(e: &Value) -> bool {
    e["trim_paths"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p == "node_modules")
}

/// Neither the trim plan nor the removal preview names the install of any of `worktrees`, and
/// applying both leaves each of them with its `node_modules`.
fn assert_keeps(fx: &Fx, worktrees: &[&PathBuf]) {
    for command in [TRIM, REMOVE] {
        let plan = fx.plan(command);
        for wt in worktrees {
            let e = entry(&plan, wt);
            assert!(!lists_node_modules(e), "{command}: {e}");
            assert!(e["rebuildable_install"].is_null(), "{command}: {e}");
            assert_ne!(e["action"], json!("remove"), "{command}: {e}");
        }
        let applied = fx.apply(command, &plan);
        assert_eq!(applied["ok"], json!(true), "{command}: {applied}");
        for wt in worktrees {
            assert!(
                fs::symlink_metadata(wt.join("node_modules")).is_ok(),
                "{command} took {}: {applied}",
                wt.display()
            );
            assert!(fx.registered(wt), "{command}: {applied}");
        }
    }
}

// SPEC-20261214-worktree-node-cleanup AC-1
#[test]
fn trim_takes_a_node_modules_of_more_than_20000_files_and_keeps_the_worktree() {
    let fx = fixture();
    let wt = fx.landed("big");
    install(&wt);
    for n in 0..20_001 {
        fs::write(wt.join(format!("node_modules/pkg/f{n}.js")), "x").unwrap();
    }
    let preview = fx.plan(REMOVE);
    let e = entry(&preview, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert!(
        e["rebuildable_install"]["bytes"].as_u64().unwrap() > 0,
        "{e}"
    );

    let plan = fx.plan(TRIM);
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("trim"), "{e}");
    assert_eq!(e["trim_paths"], json!(["node_modules"]), "{e}");
    assert!(
        e["rebuildable_install"]["entries"].as_u64().unwrap() > 20_000,
        "{e}"
    );
    assert!(e["trim_bytes"].as_u64().unwrap() > 0, "{e}");
    let applied = fx.apply(TRIM, &plan);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.join("node_modules").exists());
    for kept in ["big.txt", "package.json", "package-lock.json"] {
        assert!(wt.join(kept).is_file(), "{kept} was taken");
    }
    assert!(wt.join("apps/web/package.json").is_file());
    assert!(fx.registered(&wt));
}

// SPEC-20261214-worktree-node-cleanup AC-1
#[test]
fn trim_takes_node_modules_beside_the_build_folders() {
    let fx = fixture();
    let wt = fx.landed("both");
    install(&wt);
    build(&wt);
    let plan = fx.plan(TRIM);
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("trim"), "{e}");
    assert_eq!(
        e["trim_paths"],
        json!(["target/debug", "node_modules"]),
        "{e}"
    );
    let applied = fx.apply(TRIM, &plan);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.join("node_modules").exists());
    assert!(!wt.join("target/debug").exists());
    assert!(fx.registered(&wt));
}

// SPEC-20261214-worktree-node-cleanup AC-2
#[test]
fn remove_lists_the_bytes_and_apply_removes_the_worktree() {
    let fx = fixture();
    let wt = fx.landed("node");
    install(&wt);
    let plan = fx.plan(REMOVE);
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    assert_eq!(e["reasons"], json!([]), "{e}");
    assert_eq!(
        e["rebuildable_install"]["path"],
        json!("node_modules"),
        "{e}"
    );
    assert!(
        e["rebuildable_install"]["bytes"].as_u64().unwrap() > 0,
        "{e}"
    );
    assert_eq!(e["rebuildable_install"]["partial"], json!(false), "{e}");
    let applied = fx.apply(REMOVE, &plan);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.exists(), "{applied}");
    assert!(!fx.registered(&wt));
    assert!(!git(&fx.project, &["branch", "--list", "lane/node"]).is_empty());
}

// SPEC-20261214-worktree-node-cleanup AC-1 AC-2
#[test]
fn no_tracked_lockfile_keeps_node_modules() {
    let fx = fixture_with(false);
    let wt = fx.landed("untracked-lock");
    install(&wt);
    assert_keeps(&fx, &[&wt]);
}

// SPEC-20261214-worktree-node-cleanup AC-1 AC-2
#[test]
fn other_files_keep_node_modules() {
    let fx = fixture();
    let untracked = fx.landed("loose");
    let ignored = fx.landed("noted");
    let nested = fx.landed("nested");
    for wt in [&untracked, &ignored, &nested] {
        install(wt);
        build(wt);
    }
    write(&untracked.join("stray.txt"), "mine\n");
    write(&ignored.join("notes.md"), "mine\n");
    write(&nested.join("apps/web/node_modules/dep/index.js"), "two\n");
    assert_keeps(&fx, &[&untracked, &ignored, &nested]);
    // The build folders still went: only the install waits.
    for wt in [&untracked, &ignored, &nested] {
        assert!(!wt.join("target/debug").exists(), "{}", wt.display());
    }
}

// SPEC-20261214-worktree-node-cleanup AC-3
#[test]
fn tracked_path_under_node_modules_keeps_it() {
    let fx = fixture();
    let wt = fx.landed("vendored");
    install(&wt);
    write(&wt.join("node_modules/pkg/patched.js"), "mine\n");
    git(&wt, &["add", "-f", "node_modules/pkg/patched.js"]);
    git(&wt, &["commit", "-q", "-m", "vendored"]);
    fx.take_into_integ(&wt);
    assert_keeps(&fx, &[&wt]);
    assert!(wt.join("node_modules/pkg/patched.js").is_file());
}

// SPEC-20261214-worktree-node-cleanup AC-3
#[test]
fn stray_top_level_entry_keeps_node_modules() {
    let fx = fixture();
    let env = fx.landed("env");
    let memo = fx.landed("memo");
    let folder = fx.landed("folder");
    let owned = fx.landed("owned");
    for wt in [&env, &memo, &folder, &owned] {
        install(wt);
    }
    write(&env.join("node_modules/.env"), "SECRET=1\n");
    write(&memo.join("node_modules/memo.md"), "mine\n");
    write(&folder.join("node_modules/data/rows.sqlite"), "rows\n");
    for own in [
        ".modules.yaml",
        ".yarn-integrity",
        ".yarn-state.yml",
        ".pnpm-workspace-state.json",
        ".pnpm-workspace-state-v1.json",
    ] {
        write(&owned.join("node_modules").join(own), "{}\n");
    }
    let plan = fx.plan(TRIM);
    assert!(lists_node_modules(entry(&plan, &owned)), "{plan}");
    let applied = fx.apply(TRIM, &plan);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!owned.join("node_modules").exists());
    assert_keeps(&fx, &[&env, &memo, &folder]);
    assert!(env.join("node_modules/.env").is_file());
    assert!(memo.join("node_modules/memo.md").is_file());
    assert!(folder.join("node_modules/data/rows.sqlite").is_file());
}

// SPEC-20261214-worktree-node-cleanup AC-3
#[test]
fn git_mark_special_file_and_unreadable_folder_keep_node_modules() {
    let fx = fixture();
    let clone = fx.landed("clone");
    let gitfile = fx.landed("gitfile");
    let fifo = fx.landed("fifo");
    let closed = fx.landed("closed");
    for wt in [&clone, &gitfile, &fifo, &closed] {
        install(wt);
    }
    write(&clone.join("node_modules/pkg/.git/HEAD"), "ref: x\n");
    write(&gitfile.join("node_modules/pkg/sub/.git"), "gitdir: x\n");
    let made = Command::new("mkfifo")
        .arg(fifo.join("node_modules/pkg/pipe"))
        .status()
        .unwrap();
    assert!(made.success());
    let shut = closed.join("node_modules/pkg/shut");
    write(&shut.join("f.js"), "x\n");
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();
    assert_keeps(&fx, &[&clone, &gitfile, &fifo, &closed]);
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(shut.join("f.js").is_file());
}

// SPEC-20261214-worktree-node-cleanup AC-5
#[test]
fn links_inside_node_modules_and_a_workspace_link_leave_their_targets() {
    let fx = fixture();
    let wt = fx.landed("linked");
    let outside = fx.home.path().join("outside");
    write(&outside.join("keep/mine.txt"), "mine\n");
    write(&outside.join("lone.txt"), "mine\n");
    let link_up = |wt: &Path| {
        install(wt);
        let nm = wt.join("node_modules");
        symlink(outside.join("keep"), nm.join("pkg/out-folder")).unwrap();
        symlink(outside.join("lone.txt"), nm.join("pkg/out-file")).unwrap();
        symlink(outside.join("keep"), nm.join("workspace")).unwrap();
    };
    let intact = || {
        assert!(outside.join("keep/mine.txt").is_file());
        assert!(outside.join("lone.txt").is_file());
    };
    link_up(&wt);
    let plan = fx.plan(TRIM);
    assert!(lists_node_modules(entry(&plan, &wt)), "{plan}");
    let applied = fx.apply(TRIM, &plan);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.join("node_modules").exists());
    intact();

    link_up(&wt);
    let plan = fx.plan(REMOVE);
    assert_eq!(entry(&plan, &wt)["action"], json!("remove"), "{plan}");
    let applied = fx.apply(REMOVE, &plan);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.exists(), "{applied}");
    intact();
}

// SPEC-20261214-worktree-node-cleanup AC-5
#[test]
fn linked_node_modules_is_never_touched() {
    let fx = fixture();
    let wt = fx.landed("alias");
    build(&wt);
    let outside = fx.home.path().join("shared-modules");
    write(&outside.join("pkg/package.json"), "{}\n");
    symlink(&outside, wt.join("node_modules")).unwrap();
    assert_keeps(&fx, &[&wt]);
    assert!(outside.join("pkg/package.json").is_file());
}

// SPEC-20261214-worktree-node-cleanup AC-4
#[test]
fn recent_change_inside_node_modules_keeps_the_worktree() {
    let fx = fixture();
    let wt = fx.landed("warm");
    install(&wt);
    let at = UNIX_EPOCH + Duration::from_secs(later() - 60);
    fs::File::open(wt.join("node_modules/pkg/index.js"))
        .unwrap()
        .set_modified(at)
        .unwrap();
    for command in [TRIM, REMOVE] {
        let plan = fx.plan(command);
        let e = entry(&plan, &wt);
        assert_eq!(e["action"], json!("skip"), "{command}: {e}");
        assert!(has_reason(e, "recent_change"), "{command}: {e}");
        let applied = fx.apply(command, &plan);
        assert_eq!(applied["ok"], json!(true), "{command}: {applied}");
        assert!(wt.join("node_modules/pkg/index.js").is_file(), "{command}");
    }
}

// SPEC-20261214-worktree-node-cleanup AC-4
#[test]
fn change_after_the_plan_is_refused_and_nothing_is_deleted() {
    let fx = fixture();
    let wt = fx.landed("moving");
    install(&wt);
    build(&wt);

    // A file added after the trim plan.
    let plan = fx.plan(TRIM);
    assert!(lists_node_modules(entry(&plan, &wt)), "{plan}");
    write(&wt.join("node_modules/pkg/added.js"), "new\n");
    let applied = fx.apply(TRIM, &plan);
    assert_eq!(applied["ok"], json!(false), "{applied}");
    assert!(wt.join("node_modules/pkg/index.js").is_file(), "{applied}");
    assert!(wt.join("target/debug/.cargo-lock").is_file(), "{applied}");

    // A file rewritten after the removal preview: the same entries, a newer time.
    let plan = fx.plan(REMOVE);
    assert_eq!(entry(&plan, &wt)["action"], json!("remove"), "{plan}");
    write(&wt.join("node_modules/pkg/index.js"), "patched\n");
    let applied = fx.apply(REMOVE, &plan);
    assert_eq!(applied["ok"], json!(false), "{applied}");
    assert!(wt.join("node_modules/pkg/added.js").is_file(), "{applied}");
    assert!(fx.registered(&wt), "{applied}");
}

// SPEC-20261214-worktree-node-cleanup AC-6 (REQ-12)
#[test]
fn other_files_outside_the_place_keep_the_install_folder() {
    let fx = fixture();
    let home = fs::canonicalize(fx.home.path()).unwrap();
    let wt = fx.landed_at("away", &home.join("elsewhere/away"));
    install(&wt);
    build(&wt);
    let plan = fx.plan(TRIM);
    let e = entry(&plan, &wt);
    assert!(!lists_node_modules(e), "{e}");
    assert!(e["rebuildable_install"].is_null(), "{e}");
    let applied = fx.apply(TRIM, &plan);
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert!(wt.join("node_modules/pkg/index.js").is_file());
    assert!(fx.registered(&wt));
}

// ---- SPEC-20261231-landing-cleanup-same-rules: one rule set, also in the removal preview ------

/// Adds `names` to the common exclude file, so the folders are ignored entries.
fn ignore(fx: &Fx, names: &[&str]) {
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

/// A bundle folder of a build output at `folder`.
fn build_output(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("bundle.js"), "out\n").unwrap();
}

/// AC-14 (REQ-7): the preview also takes a workspace `node_modules` whose tracked lock file
/// stands beside it, and the apply removes the worktree with it.
#[test]
fn install_rule_a_workspace_node_modules_goes_in_the_removal_preview() {
    let fx = fixture();
    ignore(&fx, &["node_modules"]);
    let wt = fx.landed("workspace-install");
    write(&wt.join("apps/web/package.json"), "{}\n");
    write(&wt.join("apps/web/package-lock.json"), "{}\n");
    git(
        &wt,
        &["add", "apps/web/package.json", "apps/web/package-lock.json"],
    );
    git(&wt, &["commit", "-q", "-m", "web package"]);
    fx.take_into_integ(&wt);
    install(&wt.join("apps/web"));
    let plan = fx.plan(REMOVE);
    let e = entry(&plan, &wt);
    assert_eq!(e["action"], json!("remove"), "{e}");
    let list = e["workspace_installs"]
        .as_array()
        .expect("workspace_installs");
    assert_eq!(list.len(), 1, "{e}");
    assert_eq!(list[0]["path"], json!("apps/web/node_modules"), "{e}");
    assert!(list[0]["entries"].as_u64().unwrap() > 0, "{e}");
    let applied = fx.apply(REMOVE, &plan);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!wt.exists() && !fx.registered(&wt), "{applied}");
}

/// AC-14 (D-10, B): a `.next` with a tracked `package.json` beside it goes in the preview; one
/// without stays, with the folder whole. The fixture's root `package.json` is tracked.
#[test]
fn install_rule_a_build_output_goes_in_the_removal_preview() {
    let fx = fixture();
    ignore(&fx, &[".next"]);
    let goes = fx.landed("next-goes");
    build_output(&goes.join(".next"));
    let plan = fx.plan(REMOVE);
    let e = entry(&plan, &goes);
    assert_eq!(e["action"], json!("remove"), "{e}");
    let list = e["workspace_installs"]
        .as_array()
        .expect("workspace_installs");
    assert_eq!(list[0]["path"], json!(".next"), "{e}");
    let applied = fx.apply(REMOVE, &plan);
    assert_eq!(applied["result"]["status"], json!("applied"), "{applied}");
    assert!(!goes.exists(), "{applied}");

    let stays = fx.landed("next-stays");
    // A workspace folder without a tracked `package.json` beside it: the fixture's root
    // `package.json` is tracked, so the top-level `.next` would go.
    build_output(&stays.join("apps/lib/.next"));
    let plan = fx.plan(REMOVE);
    let e = entry(&plan, &stays);
    assert_ne!(e["action"], json!("remove"), "{e}");
    assert!(
        e["workspace_installs"].as_array().unwrap().is_empty(),
        "{e}"
    );
    let applied = fx.apply(REMOVE, &plan);
    assert!(
        stays.join("apps/lib/.next/bundle.js").is_file(),
        "{applied}"
    );
    assert!(fx.registered(&stays), "{applied}");
}

/// AC-14: a lock file whose change `assume-unchanged` hides is no lock file of the rule (its
/// index tag is `h`, not `H`), so the preview keeps the worktree and the folder whole.
#[test]
fn install_rule_a_lock_hidden_by_assume_unchanged_keeps_the_preview() {
    let fx = fixture();
    ignore(&fx, &["node_modules"]);
    let wt = fx.landed("assume-lock");
    install(&wt);
    fs::write(wt.join("package-lock.json"), "{\"changed\": true}\n").unwrap();
    git(
        &wt,
        &["update-index", "--assume-unchanged", "package-lock.json"],
    );
    let plan = fx.plan(REMOVE);
    let e = entry(&plan, &wt);
    assert_ne!(e["action"], json!("remove"), "{e}");
    assert!(e["rebuildable_install"].is_null(), "{e}");
    let applied = fx.apply(REMOVE, &plan);
    assert_eq!(
        fs::read_to_string(wt.join("package-lock.json")).unwrap(),
        "{\"changed\": true}\n",
        "the folder was taken: {applied}"
    );
    assert!(fx.registered(&wt), "{applied}");
}

/// AC-14: a workspace folder that changes after the plan refuses the apply, and nothing inside
/// it is deleted. The same holds for a build output: the plan's accepted `.next` that grows a
/// bundle file after the plan keeps the worktree and the folder whole.
#[test]
fn install_rule_a_changed_workspace_folder_refuses_the_apply() {
    let fx = fixture();
    ignore(&fx, &["node_modules", ".next"]);
    let wt = fx.landed("moving-workspace");
    write(&wt.join("apps/web/package.json"), "{}\n");
    write(&wt.join("apps/web/package-lock.json"), "{}\n");
    git(
        &wt,
        &["add", "apps/web/package.json", "apps/web/package-lock.json"],
    );
    git(&wt, &["commit", "-q", "-m", "web package"]);
    fx.take_into_integ(&wt);
    install(&wt.join("apps/web"));
    let plan = fx.plan(REMOVE);
    assert_eq!(entry(&plan, &wt)["action"], json!("remove"), "{plan}");
    write(&wt.join("apps/web/node_modules/pkg/added.js"), "new\n");
    let applied = fx.apply(REMOVE, &plan);
    let first = &applied["result"]["results"][0];
    println!(
        "the changed workspace folder: {} ({})",
        first["status"], first["detail"]
    );
    assert_ne!(first["status"], json!("removed"), "{applied}");
    assert!(fx.registered(&wt), "{applied}");
    assert!(
        wt.join("apps/web/node_modules/pkg/added.js").is_file(),
        "{applied}"
    );

    // A changed build output: the plan accepted `.next`; a file written after the plan makes
    // the preview stale, and nothing inside it is deleted.
    let moving = fx.landed("moving-next");
    build_output(&moving.join(".next"));
    let plan = fx.plan(REMOVE);
    assert_eq!(entry(&plan, &moving)["action"], json!("remove"), "{plan}");
    write(&moving.join(".next/extra.js"), "new\n");
    let applied = fx.apply(REMOVE, &plan);
    assert_eq!(
        applied["ok"],
        json!(false),
        "the stale plan must refuse: {applied}"
    );
    assert!(fx.registered(&moving), "{applied}");
    assert!(moving.join(".next/bundle.js").is_file(), "{applied}");
    assert!(moving.join(".next/extra.js").is_file(), "{applied}");
}
