//! WT-4 (#2380): `moai-cli worktree-gc-plan` on a synthetic repository. Nothing is deleted;
//! the plan's actions are checked against the facts each fixture worktree was built with.
#![cfg(unix)]
mod common;

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = crate::common::MOAI_BIN;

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

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
}

fn cargo_output(wt: &Path) {
    fs::create_dir_all(wt.join("target/debug/deps")).unwrap();
    fs::write(
        wt.join("target/CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .unwrap();
    fs::write(wt.join("target/debug/.cargo-lock"), "").unwrap();
    fs::write(wt.join("target/debug/deps/lib.rlib"), vec![7u8; 65_536]).unwrap();
}

/// Worktrees under `.moai-cli/worktrees/`, integration ref `integ` = the base commit:
/// - `a` merged, clean, cargo output only -> remove
/// - `b` merged, cargo output plus a lane note `target/notes/pr.md` -> trim, note preserved
/// - `c` one commit not in `integ` -> skip not_merged
/// - `d` merged, a tracked file modified -> skip tracked_changes
/// - `e` merged, an untracked file, cargo output -> trim untracked_files
/// - `f` merged, locked -> skip locked
fn fixture() -> Fixture {
    let dir = tempfile::TempDir::new().unwrap();
    let base = fs::canonicalize(dir.path()).unwrap();
    let root = base.join("repo");
    let home = base.join("home");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&home).unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    fs::write(root.join(".gitignore"), ".moai-cli/\ntarget/\n").unwrap();
    fs::write(root.join("a.txt"), "a\n").unwrap();
    git(&root, &["add", ".gitignore", "a.txt"]);
    git(&root, &["commit", "-q", "-m", "init"]);
    git(&root, &["branch", "integ"]);
    for (name, mode) in [
        ("a", "branch"),
        ("b", "branch"),
        ("c", "branch"),
        ("d", "branch"),
        ("e", "detach"),
        ("f", "branch"),
    ] {
        let wt = root.join(".moai-cli/worktrees").join(name);
        let wt_s = wt.to_str().unwrap().to_string();
        let branch = format!("issue/1-{name}");
        if mode == "detach" {
            git(&root, &["worktree", "add", "-q", "--detach", &wt_s, "HEAD"]);
        } else {
            git(&root, &["worktree", "add", "-q", "-b", &branch, &wt_s]);
        }
    }
    let wt = |n: &str| root.join(".moai-cli/worktrees").join(n);
    for n in ["a", "b", "e"] {
        cargo_output(&wt(n));
    }
    fs::create_dir_all(wt("b").join("target/notes")).unwrap();
    fs::write(wt("b").join("target/notes/pr.md"), "lane note\n").unwrap();
    fs::write(wt("c").join("c.txt"), "c\n").unwrap();
    git(&wt("c"), &["add", "c.txt"]);
    git(&wt("c"), &["commit", "-q", "-m", "unmerged"]);
    fs::write(wt("d").join("a.txt"), "changed\n").unwrap();
    fs::write(wt("e").join("loose.txt"), "u\n").unwrap();
    let f_s = wt("f").to_str().unwrap().to_string();
    git(
        &root,
        &["worktree", "lock", "--reason", "moai claim t e1", &f_s],
    );
    Fixture {
        _dir: dir,
        root,
        home,
    }
}

fn plan(fx: &Fixture, now: Option<u64>) -> Value {
    plan_from(fx, &fx.root, now)
}

/// The plan run with `cwd` as the process's working directory.
fn plan_from(fx: &Fixture, cwd: &Path, now: Option<u64>) -> Value {
    plan_with(fx, cwd, now, &[])
}

/// The plan run from `cwd` with extra command-line arguments.
fn plan_with(fx: &Fixture, cwd: &Path, now: Option<u64>, extra: &[&str]) -> Value {
    let mut cmd = Command::new(BIN);
    cmd.args(["worktree-gc-plan"])
        .arg(&fx.root)
        .args(["--integration-ref", "integ"])
        .args(extra)
        .current_dir(cwd)
        .env("HOME", &fx.home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null");
    if let Some(n) = now {
        cmd.args(["--now-unix", &n.to_string()]);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["operation"], "worktree.gc.plan");
    v["result"].clone()
}

/// A day from now: every fixture change is older than the 120-minute window.
fn later() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 86_400
}

fn entry<'a>(r: &'a Value, path: &str) -> &'a Value {
    r["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["path"] == path)
        .unwrap_or_else(|| panic!("no {path}: {r}"))
}

fn reasons(c: &Value) -> Vec<String> {
    c["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn each_worktree_gets_the_action_its_facts_allow() {
    let fx = fixture();
    let r = plan(&fx, Some(later()));
    assert_eq!(r["writes"], false);
    assert_eq!(r["network"], "disabled");
    assert_eq!(r["integration_tip"], git(&fx.root, &["rev-parse", "integ"]));

    let primary = entry(&r, ".");
    assert_eq!(primary["action"], "skip");
    assert!(
        reasons(primary).contains(&"primary".to_string()),
        "{primary}"
    );

    let a = entry(&r, ".moai-cli/worktrees/a");
    assert_eq!(a["action"], "remove", "{a}");
    assert!(a["trim_bytes"].as_u64().unwrap() >= 65_536, "{a}");

    let b = entry(&r, ".moai-cli/worktrees/b");
    assert_eq!(b["action"], "trim", "{b}");
    assert_eq!(reasons(b), ["ignored_files_outside_build_output"]);
    // The lane note is never a trim path; only cargo-owned entries are.
    assert_eq!(b["preserved_in_target"], serde_json::json!(["notes"]));
    let trim: Vec<&str> = b["trim_paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(trim, ["target/CACHEDIR.TAG", "target/debug"]);

    assert_eq!(reasons(entry(&r, ".moai-cli/worktrees/c")), ["not_merged"]);
    assert_eq!(
        reasons(entry(&r, ".moai-cli/worktrees/d")),
        ["tracked_changes"]
    );
    let e = entry(&r, ".moai-cli/worktrees/e");
    assert_eq!(e["action"], "trim", "{e}");
    assert_eq!(reasons(e), ["untracked_files"]);
    assert_eq!(reasons(entry(&r, ".moai-cli/worktrees/f")), ["locked"]);

    assert_eq!(r["totals"]["remove"], 1);
    assert_eq!(r["totals"]["trim"], 2);
    assert_eq!(r["totals"]["skip"], 4);
}

#[test]
fn a_recent_change_keeps_every_worktree() {
    let fx = fixture();
    // The real clock: the fixtures were just made, inside the 120-minute window.
    let r = plan(&fx, None);
    let a = entry(&r, ".moai-cli/worktrees/a");
    assert_eq!(a["action"], "skip", "{a}");
    assert!(reasons(a).contains(&"recent_change".to_string()), "{a}");
    assert_eq!(r["totals"]["remove"], 0);
    assert_eq!(r["totals"]["trim"], 0);
}

/// Pre-audit FAIL 6777336338 B1 (X1): a worktree under `.claude/worktrees/` is never removed.
/// SPEC-20261129-worktree-build-trim lets its build output be trimmed once it has a commit of
/// its own; this one, merged, clean and holding only cargo output, has none and is `skip`.
#[test]
fn a_worktree_under_claude_worktrees_is_preserved() {
    let fx = fixture();
    let g = fx.root.join(".claude/worktrees/g");
    git(
        &fx.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "issue/1-g",
            g.to_str().unwrap(),
        ],
    );
    cargo_output(&g);
    let r = plan(&fx, Some(later()));
    let e = entry(&r, ".claude/worktrees/g");
    assert_eq!(e["action"], "skip", "{e}");
    assert_eq!(reasons(e), ["no_own_commit"]);
}

/// Pre-audit FAIL 6777336338 B1 (X2): the worktree the plan runs in is never a candidate.
/// The plan's own process also has its working directory there, so `process_in_use` holds
/// too; `current_directory` must be named on its own.
#[test]
fn the_worktree_the_plan_runs_in_is_kept() {
    let fx = fixture();
    let a = fx.root.join(".moai-cli/worktrees/a");
    let r = plan_from(&fx, &a, Some(later()));
    let e = entry(&r, ".moai-cli/worktrees/a");
    assert_eq!(e["action"], "skip", "{e}");
    assert!(reasons(e).contains(&"current_directory".to_string()), "{e}");
    // The primary is not the current directory here even though `a` is nested in it.
    assert!(!reasons(entry(&r, ".")).contains(&"current_directory".to_string()));
}

#[test]
fn a_process_working_in_a_worktree_keeps_it() {
    let fx = fixture();
    let a = fx.root.join(".moai-cli/worktrees/a");
    // #2511: the process must outlive `plan` even on a loaded machine; it is killed below.
    let mut child = Command::new("sleep")
        .arg("600")
        .current_dir(&a)
        .spawn()
        .unwrap();
    let r = plan(&fx, Some(later()));
    let _ = child.kill();
    let _ = child.wait();
    let e = entry(&r, ".moai-cli/worktrees/a");
    assert_eq!(e["action"], "skip", "{e}");
    assert_eq!(reasons(e), ["process_in_use"]);
}

/// Audit FAIL 6811382861 B1 (K1): a process whose working directory is a subfolder of a
/// linked worktree keeps it too, not only one at the worktree's top folder.
#[test]
fn a_process_working_in_a_worktree_subfolder_keeps_it() {
    let fx = fixture();
    let sub = fx.root.join(".moai-cli/worktrees/a/target/debug");
    // #2511: outlives `plan` under load; killed after the plan.
    let mut child = Command::new("sleep")
        .arg("600")
        .current_dir(&sub)
        .spawn()
        .unwrap();
    let r = plan(&fx, Some(later()));
    let _ = child.kill();
    let _ = child.wait();
    let e = entry(&r, ".moai-cli/worktrees/a");
    assert_eq!(e["action"], "skip", "{e}");
    assert_eq!(reasons(e), ["process_in_use"]);
}

/// Audit FAIL 6811382861 B1 (K6): the change age is the newest of the proxy paths. Every
/// fixture path is about a day older than `now`; only `target/debug` is set one minute
/// before it, and that one path keeps the worktree.
#[test]
fn one_recent_proxy_path_keeps_the_worktree() {
    let fx = fixture();
    let now = later();
    let debug = fx.root.join(".moai-cli/worktrees/a/target/debug");
    let one_minute_before = std::time::UNIX_EPOCH + std::time::Duration::from_secs(now - 60);
    fs::File::open(&debug)
        .unwrap()
        .set_modified(one_minute_before)
        .unwrap();
    let r = plan(&fx, Some(now));
    let e = entry(&r, ".moai-cli/worktrees/a");
    assert_eq!(e["action"], "skip", "{e}");
    assert_eq!(reasons(e), ["recent_change"]);
    assert_eq!(e["change_age_secs"], 60, "{e}");
}

/// Audit 6811382861 N4 (K8): with the time budget already spent, no worktree is a candidate;
/// every one is `skip` and names `budget_spent`.
#[test]
fn a_spent_budget_skips_every_worktree() {
    let fx = fixture();
    let r = plan_with(&fx, &fx.root, Some(later()), &["--budget-ms", "0"]);
    assert_eq!(r["totals"]["remove"], 0, "{r}");
    assert_eq!(r["totals"]["trim"], 0, "{r}");
    for c in r["candidates"].as_array().unwrap() {
        assert_eq!(c["action"], "skip", "{c}");
        assert!(reasons(c).contains(&"budget_spent".to_string()), "{c}");
    }
}

/// Every file and folder under `dir` with length and modification time (a folder's length is
/// recorded as 0, so removing an empty folder is seen too).
fn snapshot(dir: &Path) -> Vec<(String, u64, std::time::SystemTime)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(p) = stack.pop() {
        let m = fs::symlink_metadata(&p).unwrap();
        if m.is_dir() {
            out.push((
                format!("{}/", p.to_string_lossy()),
                0,
                m.modified().unwrap(),
            ));
            for e in fs::read_dir(&p).unwrap() {
                stack.push(e.unwrap().path());
            }
        } else {
            out.push((
                p.to_string_lossy().into_owned(),
                m.len(),
                m.modified().unwrap(),
            ));
        }
    }
    out.sort();
    out
}

/// What git itself reports about the worktrees, refs and the primary's status
/// (`--no-optional-locks`: reading the status must not refresh the index file).
fn git_state(root: &Path) -> Vec<String> {
    [
        &["worktree", "list", "--porcelain"][..],
        &["for-each-ref", "--format=%(refname) %(objectname)"],
        &["--no-optional-locks", "status", "--porcelain", "--ignored"],
    ]
    .iter()
    .map(|args| git(root, args))
    .collect()
}

#[test]
fn the_plan_writes_nothing_and_its_digest_is_stable() {
    let fx = fixture();
    let now = later();
    let before = snapshot(&fx.root);
    let git_before = git_state(&fx.root);
    let one = plan(&fx, Some(now));
    // The fixture must give the plan something it would remove and trim, or a plan that
    // deleted its candidates would leave nothing changed here.
    assert_eq!(one["totals"]["remove"], 1, "{one}");
    assert_eq!(one["totals"]["trim"], 2, "{one}");
    let two = plan(&fx, Some(now));
    assert_eq!(snapshot(&fx.root), before);
    assert_eq!(git_state(&fx.root), git_before);
    assert_eq!(one["writes"], false);
    assert_eq!(one["plan_digest"], two["plan_digest"]);
    assert!(one["plan_digest"].as_str().unwrap().starts_with("sha256:"));
}

#[test]
fn an_unknown_integration_ref_is_refused() {
    let fx = fixture();
    let out = Command::new(BIN)
        .args(["worktree-gc-plan"])
        .arg(&fx.root)
        .args(["--integration-ref", "no-such-ref"])
        .env("HOME", &fx.home)
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], false, "{v}");
    assert!(v.to_string().contains("integration ref not found"), "{v}");
}

/// `--now-unix` is a test seam: it works but stays out of the help, as it did before the
/// two commands left `src/main.rs` for `src/ops/` (#2834 R2c).
#[test]
fn the_clock_seam_is_hidden_from_help() {
    let home = tempfile::tempdir().unwrap();
    for word in ["worktree-gc-plan", "worktree-gc-apply"] {
        let out = Command::new(BIN)
            .args([word, "--help"])
            .env("HOME", home.path())
            .output()
            .unwrap();
        let help = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{word}: {help}");
        assert!(help.contains("--integration-ref"), "{word}: {help}");
        assert!(!help.contains("--now-unix"), "{word}: {help}");
    }
}

/// #3010 P1: the plan names where each worktree came from, which Issue it belongs to, whether
/// `worktree-apply` made it (only a lock reason it wrote proves that) and whether an install
/// folder can be rebuilt. The facts are additive: they never change an action.
#[test]
fn each_row_carries_its_lifecycle_facts() {
    let fx = fixture();
    let wt = |n: &str| fx.root.join(".moai-cli/worktrees").join(n);
    // c: a real node_modules and a tracked lockfile -> rebuildable
    fs::create_dir_all(wt("c").join("node_modules/x")).unwrap();
    fs::write(wt("c").join("node_modules/x/i.js"), "x\n").unwrap();
    fs::write(wt("c").join("package-lock.json"), "{}\n").unwrap();
    git(&wt("c"), &["add", "package-lock.json"]);
    // e: a real node_modules and no lockfile -> an install folder, not rebuildable
    fs::create_dir_all(wt("e").join("node_modules")).unwrap();
    // d: node_modules is a symlink -> never an install folder
    std::os::unix::fs::symlink(wt("a"), wt("d").join("node_modules")).unwrap();
    let r = plan(&fx, Some(later()));
    let life = |n: &str| entry(&r, &format!(".moai-cli/worktrees/{n}"))["lifecycle"].clone();

    let f = life("f");
    assert_eq!(f["origin"], "project", "{f}");
    assert_eq!(f["locked"], true);
    assert_eq!(f["lock_reason"], "moai claim t e1");
    assert_eq!(f["created_by"], "worktree-apply");
    assert_eq!(f["claim_key"], "t");
    assert_eq!(f["claim_epoch"], 1);
    assert_eq!(f["issue"], 1, "from the issue/1-f branch: {f}");
    assert_eq!(f["classes"], serde_json::json!(["locked_by_moai"]));
    assert!(f["admin_age_secs"].is_u64(), "{f}");

    let a = life("a");
    assert_eq!(a["locked"], false);
    assert_eq!(a["created_by"], Value::Null, "{a}");
    assert_eq!(a["claim_key"], Value::Null);
    assert_eq!(a["classes"], serde_json::json!([]));
    assert_eq!(a["install_dir"], false);

    let c = life("c");
    assert_eq!(c["install_dir"], true, "{c}");
    assert_eq!(c["install_lockfile_tracked"], true);
    assert_eq!(c["classes"], serde_json::json!(["regenerable_install"]));
    let e = life("e");
    assert_eq!(e["install_dir"], true, "{e}");
    assert_eq!(e["install_lockfile_tracked"], false);
    assert_eq!(e["classes"], serde_json::json!([]));
    let d = life("d");
    assert_eq!(d["install_dir"], false, "a symlinked node_modules: {d}");
    assert_eq!(d["classes"], serde_json::json!([]));

    // free space before any apply, for a `df` before/after figure
    assert!(r["before_free_bytes"].is_u64(), "{r}");
    // facts only: none of this changes an action
    assert_eq!(entry(&r, ".moai-cli/worktrees/f")["action"], "skip");
    assert_eq!(reasons(entry(&r, ".moai-cli/worktrees/f")), ["locked"]);
}

/// A lock a person wrote by hand is a lock, but proves nothing about who made the worktree.
#[test]
fn a_hand_written_lock_does_not_count_as_made_by_worktree_apply() {
    let fx = fixture();
    let f_s = fx
        .root
        .join(".moai-cli/worktrees/f")
        .to_str()
        .unwrap()
        .to_string();
    git(&fx.root, &["worktree", "unlock", &f_s]);
    git(&fx.root, &["worktree", "lock", "--reason", "keep me", &f_s]);
    let r = plan(&fx, Some(later()));
    let f = &entry(&r, ".moai-cli/worktrees/f")["lifecycle"];
    assert_eq!(f["locked"], true, "{f}");
    assert_eq!(f["lock_reason"], "keep me");
    assert_eq!(f["created_by"], Value::Null);
    assert_eq!(f["classes"], serde_json::json!([]));
}

/// Each lockfile the tool knows makes an install folder rebuildable, and an untracked one
/// does not: the file must be in the index, not merely on disk.
#[test]
fn every_known_lockfile_counts_only_when_tracked() {
    let fx = fixture();
    let c = fx.root.join(".moai-cli/worktrees/c");
    fs::create_dir_all(c.join("node_modules")).unwrap();
    let facts = |fx: &Fixture| {
        entry(&plan(fx, Some(later())), ".moai-cli/worktrees/c")["lifecycle"].clone()
    };
    for name in [
        "package-lock.json",
        "npm-shrinkwrap.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "bun.lock",
        "bun.lockb",
    ] {
        fs::write(c.join(name), "x\n").unwrap();
        let untracked = facts(&fx);
        assert_eq!(
            untracked["install_lockfile_tracked"], false,
            "{name}: {untracked}"
        );
        assert_eq!(untracked["classes"], serde_json::json!([]), "{name}");
        git(&c, &["add", name]);
        let tracked = facts(&fx);
        assert_eq!(
            tracked["install_lockfile_tracked"], true,
            "{name}: {tracked}"
        );
        assert_eq!(
            tracked["classes"],
            serde_json::json!(["regenerable_install"]),
            "{name}"
        );
        git(&c, &["rm", "-q", "-f", name]);
    }
}

// SPEC-20261221-gc-plan-merged-clean AC-1: the trim plan names the command that judges removal
// for the worktrees it lists as `skip` with `no_build_output` alone, and the count moves no digest.
#[test]
fn removal_route_counts_the_skips_without_build_output() {
    let fx = fixture();
    for name in ["m1", "m2"] {
        let wt = fx.root.join(".claude/worktrees").join(name);
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &format!("lane/{name}"),
                wt.to_str().unwrap(),
                "integ",
            ],
        );
        fs::write(wt.join(format!("{name}.txt")), "work\n").unwrap();
        git(&wt, &["add", &format!("{name}.txt")]);
        git(&wt, &["commit", "-q", "-m", name]);
        let head = git(&wt, &["rev-parse", "HEAD"]);
        git(&fx.root, &["update-ref", "refs/heads/integ", &head]);
    }
    let one = plan(&fx, Some(later()));
    for name in ["m1", "m2"] {
        let e = entry(&one, &format!(".claude/worktrees/{name}"));
        assert_eq!(e["action"], "skip", "{e}");
        assert_eq!(reasons(e), ["no_build_output"], "{e}");
    }
    assert_eq!(
        one["removal_route"],
        serde_json::json!({
            "command": "worktree-remove-plan",
            "skipped_no_build_output": 2,
            "note": one["removal_route"]["note"],
        }),
        "{one}"
    );
    assert!(one["removal_route"]["note"].is_string(), "{one}");
    // The block is outside the digest: the digest binds the candidates only, so the same plan
    // read again hashes alike.
    let two = plan(&fx, Some(later()));
    assert_eq!(one["plan_digest"], two["plan_digest"]);
}
