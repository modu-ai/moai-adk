//! #2724: `moai-cli optimize-plan` on a synthetic repository, a temporary HOME and a temporary
//! build root — a scaled-down copy of the leader's measurement (#2677 comment 6850581277:
//! 185 build folders under /tmp, 152 merged worktrees still holding `target/`). Nothing real
//! is deleted; the only removal in this file is `worktree-gc-apply` inside the fixture.
#![cfg(unix)]
mod common;

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = crate::common::MOAI_BIN;
/// Build folders in the scaled-down measurement.
const OLD_BUILD_FOLDERS: usize = 12;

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
    builds: PathBuf,
}

fn cargo_output(dir: &Path) {
    fs::create_dir_all(dir.join("debug/deps")).unwrap();
    fs::write(
        dir.join("CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .unwrap();
    fs::write(dir.join("debug/.cargo-lock"), "").unwrap();
    fs::write(dir.join("debug/deps/lib.rlib"), vec![7u8; 32_768]).unwrap();
}

fn wt(fx: &Fixture, n: &str) -> PathBuf {
    fx.root.join(".moai-cli/worktrees").join(n)
}

/// Worktrees (branch `issue/<n>-<name>`), integration ref `integ`:
/// - `a` (10) ancestor-merged, clean, cargo output — audit PASS for its head
/// - `s` (11) squash-merged: its one change sits on `integ` as a different commit — PASS
/// - `p` (12) partly on `integ`: one of its two changed files differs — not merged
/// - `n` (13) ancestor-merged, cargo output, no audit verdict
/// - `c` (14) ancestor-merged, cargo output, live claim on #14
/// - `h` (15) ancestor-merged, cargo output, #15 on HOLD
///
/// Build root: `OLD_BUILD_FOLDERS` cargo folders, one folder of notes, one cargo folder with
/// a note beside it. Reports: one file under `.moai-cli/reports`.
fn fixture() -> Fixture {
    let dir = tempfile::TempDir::new().unwrap();
    let base = fs::canonicalize(dir.path()).unwrap();
    let (root, home, builds) = (base.join("repo"), base.join("home"), base.join("builds"));
    for d in [&root, &home, &builds] {
        fs::create_dir_all(d).unwrap();
    }
    git(&root, &["init", "-q", "-b", "main"]);
    fs::write(root.join(".gitignore"), ".moai-cli/\ntarget/\n").unwrap();
    fs::write(root.join("a.txt"), "a\n").unwrap();
    git(&root, &["add", ".gitignore", "a.txt"]);
    git(&root, &["commit", "-q", "-m", "init"]);
    git(&root, &["branch", "integ"]);
    let fx = Fixture {
        _dir: dir,
        root,
        home,
        builds,
    };
    for (n, name) in [
        (10, "a"),
        (11, "s"),
        (12, "p"),
        (13, "n"),
        (14, "c"),
        (15, "h"),
    ] {
        let path = wt(&fx, name);
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &format!("issue/{n}-{name}"),
                path.to_str().unwrap(),
                "integ",
            ],
        );
    }
    for n in ["a", "s", "n", "c", "h"] {
        cargo_output(&wt(&fx, n).join("target"));
    }
    // s: one change, then the same content lands on integ as a squash commit
    fs::write(wt(&fx, "s").join("s.txt"), "squashed\n").unwrap();
    git(&wt(&fx, "s"), &["add", "s.txt"]);
    git(&wt(&fx, "s"), &["commit", "-q", "-m", "s part 1"]);
    fs::write(wt(&fx, "s").join("a.txt"), "a\nfrom s\n").unwrap();
    git(&wt(&fx, "s"), &["commit", "-q", "-am", "s part 2"]);
    // p: two changes, only one lands on integ
    fs::write(wt(&fx, "p").join("p1.txt"), "one\n").unwrap();
    fs::write(wt(&fx, "p").join("p2.txt"), "two\n").unwrap();
    git(&wt(&fx, "p"), &["add", "p1.txt", "p2.txt"]);
    git(&wt(&fx, "p"), &["commit", "-q", "-m", "p"]);
    // the squash commits on integ, written from a scratch worktree of integ
    let scratch = fx.root.join(".moai-cli/scratch");
    git(
        &fx.root,
        &["worktree", "add", "-q", scratch.to_str().unwrap(), "integ"],
    );
    fs::write(scratch.join("s.txt"), "squashed\n").unwrap();
    fs::write(scratch.join("a.txt"), "a\nfrom s\n").unwrap();
    fs::write(scratch.join("p1.txt"), "one\n").unwrap();
    git(&scratch, &["add", "s.txt", "a.txt", "p1.txt"]);
    git(
        &scratch,
        &["commit", "-q", "-m", "squash of s and part of p"],
    );
    git(
        &fx.root,
        &["worktree", "remove", "--force", scratch.to_str().unwrap()],
    );
    // n follows integ to its new tip: still an ancestor, but a head of its own (a verdict
    // for `a`'s head must not cover it)
    git(&wt(&fx, "n"), &["merge", "-q", "--ff-only", "integ"]);

    for i in 0..OLD_BUILD_FOLDERS {
        cargo_output(&fx.builds.join(format!("moai-rc-target-agent-{i}")));
    }
    fs::create_dir_all(fx.builds.join("notes-only")).unwrap();
    fs::write(fx.builds.join("notes-only/n.md"), "note\n").unwrap();
    cargo_output(&fx.builds.join("mixed"));
    fs::write(fx.builds.join("mixed/pr-body.md"), "lane note\n").unwrap();

    fs::create_dir_all(fx.root.join(".moai-cli/reports")).unwrap();
    fs::write(fx.root.join(".moai-cli/reports/r.json"), "{}\n").unwrap();
    fx
}

fn head(fx: &Fixture, n: &str) -> String {
    git(&wt(fx, n), &["rev-parse", "HEAD"]).trim().to_string()
}

fn now_plus_days(days: u64) -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + days * 86_400
}

fn run(fx: &Fixture, args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .current_dir(&fx.root)
        .env("HOME", &fx.home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .envs([crate::common::process_table()])
        .output()
        .unwrap()
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}

/// Full observations: audit PASS for `a` and `s`, a live claim on #14, #15 on HOLD.
fn observations(fx: &Fixture) -> Value {
    json!({
        "schema_version": 1,
        "audits": {"source": "fixture", "items": [
            {"pr": 100, "head": head(fx, "a"), "verdict_comment": 1, "verdict": "PASS"},
            {"pr": 101, "head": head(fx, "s"), "verdict_comment": 2, "verdict": "PASS"},
            {"pr": 103, "head": head(fx, "n"), "verdict_comment": 3, "verdict": "FAIL"},
        ]},
        "claims": {"source": "fixture", "items": [{"issue": 14, "claim_comment": 4}]},
        "holds": {"source": "fixture", "items": [{"issue": 15}]},
    })
}

fn optimize(fx: &Fixture, obs: Option<&Value>, now: u64, extra: &[&str]) -> Value {
    let obs_path = fx.home.join("obs.json");
    let mut args = vec![
        "optimize-plan".to_string(),
        fx.root.to_str().unwrap().into(),
        "--integration-ref".into(),
        "integ".into(),
        "--now-unix".into(),
        now.to_string(),
        "--build-root".into(),
        fx.builds.to_str().unwrap().into(),
    ];
    if let Some(o) = obs {
        fs::write(&obs_path, serde_json::to_vec(o).unwrap()).unwrap();
        args.extend(["--observations".into(), obs_path.to_str().unwrap().into()]);
    }
    args.extend(extra.iter().map(|s| s.to_string()));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let v = envelope(&run(fx, &refs));
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["operation"], "optimize.plan");
    v["result"].clone()
}

fn row<'a>(r: &'a Value, kind: &str, path_end: &str) -> &'a Value {
    r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["kind"] == kind && x["path"].as_str().unwrap().ends_with(path_end))
        .unwrap_or_else(|| panic!("no {kind} {path_end}: {r}"))
}

fn reasons(x: &Value) -> Vec<String> {
    x["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

fn gc_plan(fx: &Fixture, now: u64) -> Value {
    let v = envelope(&run(
        fx,
        &[
            "worktree-gc-plan",
            fx.root.to_str().unwrap(),
            "--integration-ref",
            "integ",
            "--now-unix",
            &now.to_string(),
        ],
    ));
    assert_eq!(v["ok"], true, "{v}");
    v["result"].clone()
}

fn gc_entry<'a>(r: &'a Value, name: &str) -> &'a Value {
    let path = format!(".moai-cli/worktrees/{name}");
    r["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["path"] == path.as_str())
        .unwrap_or_else(|| panic!("no {path}: {r}"))
}

/// AC: the squash-merge test. `s` is merged by squash (its changed paths match at the tip);
/// `p` is not (one of its two paths differs). `worktree-gc-plan`, which apply recomputes,
/// still counts only ancestors as merged.
#[test]
fn a_squash_merge_is_recognised_only_when_every_changed_path_matches() {
    let fx = fixture();
    let now = now_plus_days(8);
    let r = optimize(&fx, Some(&observations(&fx)), now, &[]);
    let s = row(&r, "worktree", "worktrees/s");
    assert_eq!(s["merged_by"], "squash", "{s}");
    assert_eq!(s["action"], "remove", "{s}");
    assert_eq!(s["audit_evidence"]["pr"], 101);
    let p = row(&r, "worktree", "worktrees/p");
    assert_eq!(p["merged_by"], Value::Null);
    assert_eq!(p["action"], "skip");
    assert!(reasons(p).contains(&"not_merged".to_string()), "{p}");
    assert_eq!(row(&r, "worktree", "worktrees/a")["merged_by"], "ancestor");

    let gc = gc_plan(&fx, now);
    assert_eq!(gc_entry(&gc, "s")["action"], "skip");
    assert_eq!(reasons(gc_entry(&gc, "s")), ["not_merged"]);
    assert_eq!(gc_entry(&gc, "s")["merged_by"], Value::Null);
    assert_eq!(gc_entry(&gc, "a")["merged_by"], "ancestor");
}

/// Remove needs an audit PASS for the exact head; a FAIL or no verdict keeps the worktree
/// (only its regenerable cargo output is offered); a live claim or a HOLD keeps it whole.
#[test]
fn a_worktree_is_a_remove_candidate_only_with_audit_evidence() {
    let fx = fixture();
    let r = optimize(&fx, Some(&observations(&fx)), now_plus_days(8), &[]);
    let a = row(&r, "worktree", "worktrees/a");
    assert_eq!(a["action"], "remove", "{a}");
    assert!(a["restore"].as_str().unwrap().contains("git worktree add"));
    let n = row(&r, "worktree", "worktrees/n");
    assert_eq!(n["action"], "trim", "{n}");
    assert_eq!(reasons(n), ["audit_unconfirmed"]);
    let c = row(&r, "worktree", "worktrees/c");
    assert_eq!(
        (c["action"].as_str(), reasons(c)),
        (Some("skip"), vec!["live_claim".to_string()])
    );
    let h = row(&r, "worktree", "worktrees/h");
    assert_eq!(
        (h["action"].as_str(), reasons(h)),
        (Some("skip"), vec!["hold".to_string()])
    );
    assert_eq!(r["totals"]["remove"], 2, "{r}");
}

/// Without an observations file nothing outside the build root is a candidate: every
/// worktree that gc would act on is kept with the unobserved parts named.
#[test]
fn without_observations_no_worktree_is_a_candidate() {
    let fx = fixture();
    let r = optimize(&fx, None, now_plus_days(8), &[]);
    for x in r["rows"].as_array().unwrap() {
        if x["kind"] == "worktree" {
            assert_eq!(x["action"], "skip", "{x}");
        }
    }
    let a = row(&r, "worktree", "worktrees/a");
    assert_eq!(reasons(a), ["claims_unobserved", "holds_unobserved"]);
    assert_eq!(r["observations"]["claims"], Value::Null);
}

/// #2930 item 6: the preview counts the repository's worktrees (the primary one included) and
/// warns, as an added `warnings` line, only when there are more than 200: 200 is quiet, 201
/// warns. The fixture of the other cases has 7 and no warning.
#[test]
fn more_than_200_worktrees_in_a_repository_add_a_warning_line() {
    let fx = fixture();
    let r = optimize(&fx, None, now_plus_days(8), &[]);
    assert_eq!(r["worktrees"], json!({"count": 7, "warn_over": 200}), "{r}");
    assert_eq!(r["warnings"], json!([]), "{r}");

    let dir = tempfile::TempDir::new().unwrap();
    let base = fs::canonicalize(dir.path()).unwrap();
    let (root, home, builds) = (base.join("repo"), base.join("home"), base.join("builds"));
    for d in [&root, &home, &builds] {
        fs::create_dir_all(d).unwrap();
    }
    git(&root, &["init", "-q", "-b", "main"]);
    fs::write(root.join(".gitignore"), ".moai-cli/\n").unwrap();
    fs::write(root.join("a.txt"), "a\n").unwrap();
    git(&root, &["add", ".gitignore", "a.txt"]);
    git(&root, &["commit", "-q", "-m", "init"]);
    git(&root, &["branch", "integ"]);
    let fx = Fixture {
        _dir: dir,
        root,
        home,
        builds,
    };
    let add = |i: usize| {
        let path = wt(&fx, &format!("w{i}"));
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "--no-checkout",
                "-b",
                &format!("issue/{}-w", 1000 + i),
                path.to_str().unwrap(),
                "integ",
            ],
        );
    };
    for i in 0..199 {
        add(i);
    }
    // A 1 ms budget keeps the per-worktree size and status scans short; the count comes from
    // the worktree list, not from them.
    let quick = ["--budget-ms", "1"];
    let r = optimize(&fx, None, now_plus_days(8), &quick);
    assert_eq!(r["worktrees"]["count"], 200, "{}", r["worktrees"]);
    assert_eq!(r["warnings"], json!([]), "200 worktrees must not warn: {r}");
    add(199);
    let r = optimize(&fx, None, now_plus_days(8), &quick);
    assert_eq!(
        r["worktrees"],
        json!({"count": 201, "warn_over": 200}),
        "{r}"
    );
    assert_eq!(
        r["warnings"],
        json!(["this repository has 201 worktrees, more than 200; `worktree-gc-plan` lists the merged ones that could go"]),
        "{r}"
    );
    assert_eq!(r["writes"], false);
}

/// Build folders: only cargo output past retention, nothing else beside it.
#[test]
fn build_folders_count_only_past_retention_and_only_cargo_output() {
    let fx = fixture();
    let obs = observations(&fx);
    let r = optimize(&fx, Some(&obs), now_plus_days(8), &[]);
    let trims = r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["kind"] == "build_folder" && x["action"] == "trim")
        .count();
    assert_eq!(trims, OLD_BUILD_FOLDERS, "{r}");
    assert_eq!(
        reasons(row(&r, "build_folder", "/notes-only")),
        ["not_cargo_output", "other_files_in_folder"]
    );
    assert_eq!(
        reasons(row(&r, "build_folder", "/mixed")),
        ["other_files_in_folder"]
    );
    let one = row(&r, "build_folder", "/moai-rc-target-agent-0");
    assert!(one["bytes"].as_u64().unwrap() >= 32_768, "{one}");
    assert!(one["retention_until_unix"].as_u64().is_some());

    // a day later instead of eight: every build folder is within the 7-day retention
    let young = optimize(&fx, Some(&obs), now_plus_days(1), &[]);
    assert_eq!(
        reasons(row(&young, "build_folder", "/moai-rc-target-agent-0")),
        ["within_retention"]
    );
    let r3 = optimize(
        &fx,
        Some(&obs),
        now_plus_days(1),
        &["--retention-days", "1"],
    );
    assert_eq!(
        row(&r3, "build_folder", "/moai-rc-target-agent-0")["action"],
        "trim"
    );

    let rep = row(&r, "report", "reports");
    assert_eq!(
        (rep["action"].as_str(), reasons(rep)),
        (Some("keep"), vec!["reports_kept".to_string()])
    );
    // AUDIT #2832 B1: a project still on the earlier root has one reports folder, listed once
    // (the state folder and the earlier root are the same `.moai-cli` there).
    let report_paths: Vec<&str> = r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["kind"] == "report")
        .map(|x| x["path"].as_str().unwrap())
        .collect();
    assert_eq!(report_paths, [".moai-cli/reports"], "{r}");
}

/// #2696 C4d: a project on `.moai/` (marker present) lists the reports of both roots — the
/// ones a migration left in `.moai-cli/reports` (#2725 D5) and new ones in `.moai/reports` —
/// each kept, none trimmed.
#[test]
fn a_migrated_project_keeps_the_reports_of_both_roots() {
    let fx = fixture();
    fs::create_dir_all(fx.root.join(".moai/reports")).unwrap();
    fs::write(
        fx.root.join(".moai/moai-cli.json"),
        r#"{"schema_version":1,"generation":"moai-cli"}"#,
    )
    .unwrap();
    fs::write(fx.root.join(".moai/reports/n.json"), "{}\n").unwrap();
    let r = optimize(&fx, None, now_plus_days(8), &[]);
    let paths: Vec<&str> = r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["kind"] == "report")
        .map(|x| x["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, [".moai/reports", ".moai-cli/reports"], "{r}");
    for x in r["rows"].as_array().unwrap() {
        if x["kind"] == "report" {
            assert_eq!(x["action"], "keep", "{x}");
            assert_eq!(x["trim_paths"], json!([]), "{x}");
        }
    }
}

/// C-126: reports are saved under `<HOME>/.moai/reports/<project>` (outside the repository), so
/// the plan lists that folder as a kept row beside the earlier in-repository one, never trimmed.
/// With no such folder (every test above) no row appears.
#[test]
fn the_home_reports_folder_of_the_project_is_listed_and_kept() {
    let fx = fixture();
    let before = optimize(&fx, None, now_plus_days(8), &[]);
    let rows_of = |r: &Value| -> Vec<String> {
        r["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| x["kind"] == "report")
            .map(|x| x["path"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(rows_of(&before), [".moai-cli/reports"], "{before}");

    // The fixture's project folder is `repo`; the new place is `<HOME>/.moai/reports/repo`.
    let home_reports = fx.home.join(".moai/reports/repo");
    fs::create_dir_all(home_reports.join("sub")).unwrap();
    fs::write(home_reports.join("sub/a.md"), "report\n").unwrap();
    let r = optimize(&fx, None, now_plus_days(8), &[]);
    let paths = rows_of(&r);
    assert_eq!(paths.len(), 2, "{r}");
    assert_eq!(paths[0], ".moai-cli/reports", "{r}");
    assert_eq!(paths[1], home_reports.display().to_string(), "{r}");
    let home_row = r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["kind"] == "report" && x["path"] == paths[1].as_str())
        .unwrap();
    assert_eq!(home_row["action"], "keep", "{home_row}");
    assert_eq!(home_row["trim_paths"], json!([]), "{home_row}");
    assert_eq!(home_row["reasons"], json!(["reports_kept"]), "{home_row}");
    // `bytes` counts what the folder holds on disk (blocks), so only "more than nothing" is stable.
    assert!(home_row["bytes"].as_u64().unwrap() > 0, "{home_row}");
}

fn snapshot(dir: &Path) -> Vec<(String, u64, std::time::SystemTime)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(p) = stack.pop() {
        let m = fs::symlink_metadata(&p).unwrap();
        if m.is_dir() {
            out.push((format!("{}/", p.display()), 0, m.modified().unwrap()));
            for e in fs::read_dir(&p).unwrap() {
                stack.push(e.unwrap().path());
            }
        } else {
            out.push((p.display().to_string(), m.len(), m.modified().unwrap()));
        }
    }
    out.sort();
    out
}

/// AC: removal without approval is zero. The preview writes nothing in the repository or the
/// build root, its digest is stable, and it has candidates — so a preview that deleted them
/// would show here. `worktree-gc-apply` with a digest that is not its own plan's (the
/// preview's) refuses before any write; with its own plan's digest it removes only the
/// ancestor-merged clean worktree, never the squash-merged one.
#[test]
fn no_removal_happens_without_the_gc_plan_digest() {
    let fx = fixture();
    let now = now_plus_days(8);
    let obs = observations(&fx);
    let (repo_before, builds_before) = (snapshot(&fx.root), snapshot(&fx.builds));
    let one = optimize(&fx, Some(&obs), now, &[]);
    let two = optimize(&fx, Some(&obs), now, &[]);
    assert!(one["totals"]["remove"].as_u64().unwrap() >= 1, "{one}");
    assert!(one["totals"]["trim"].as_u64().unwrap() >= 1, "{one}");
    assert_eq!(one["preview_digest"], two["preview_digest"]);
    assert_eq!(one["writes"], false);
    assert_eq!(snapshot(&fx.root), repo_before);
    assert_eq!(snapshot(&fx.builds), builds_before);

    let preview = one["preview_digest"].as_str().unwrap();
    let apply = |digest: &str| {
        envelope(&run(
            &fx,
            &[
                "worktree-gc-apply",
                fx.root.to_str().unwrap(),
                "--integration-ref",
                "integ",
                "--now-unix",
                &now.to_string(),
                "--plan-digest",
                digest,
                "--permission-reference",
                "fixture-approved",
            ],
        ))
    };
    let refused = apply(preview);
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(snapshot(&fx.root), repo_before);

    let gc = gc_plan(&fx, now);
    let done = apply(gc["plan_digest"].as_str().unwrap());
    assert_eq!(done["ok"], true, "{done}");
    assert!(
        !wt(&fx, "a").exists(),
        "the ancestor-merged clean worktree stays"
    );
    assert!(
        wt(&fx, "s").join("s.txt").is_file(),
        "the squash-merged worktree was removed"
    );
    assert_eq!(snapshot(&fx.builds), builds_before);
}

#[test]
fn a_relative_or_symlinked_build_root_and_bad_observations_are_refused() {
    let fx = fixture();
    let link = fx.home.join("link");
    std::os::unix::fs::symlink(&fx.builds, &link).unwrap();
    let base = |extra: &[&str]| {
        let mut a = vec![
            "optimize-plan",
            fx.root.to_str().unwrap(),
            "--integration-ref",
            "integ",
        ];
        a.extend_from_slice(extra);
        let out = run(&fx, &a);
        assert!(!out.status.success());
        envelope(&out)
    };
    for extra in [
        vec!["--build-root", "builds"],
        vec!["--build-root", link.to_str().unwrap()],
    ] {
        let v = base(&extra);
        assert_eq!(v["error"]["kind"], "invalid_input", "{v}");
    }
    let bad = fx.home.join("bad.json");
    fs::write(&bad, r#"{"schema_version":1,"extra":true}"#).unwrap();
    let v = base(&["--observations", bad.to_str().unwrap()]);
    assert_eq!(v["error"]["kind"], "invalid_input", "{v}");
    let v = base(&["--retention-days", "0"]);
    assert_eq!(v["error"]["kind"], "invalid_input", "{v}");
}

// ---- #3009 S4d: the hook log rows (read-only; nothing is rotated or deleted) ----

const T0: u64 = 1_800_000_000;

fn project_log(fx: &Fixture) -> PathBuf {
    fx.root
        .join(moai_cli::state_root::EARLIER_PROJECT_DIR)
        .join("receipts")
        .join("hooks.jsonl")
}

fn home_log(fx: &Fixture, id: &str) -> PathBuf {
    moai_cli::home_root::path(&fx.home)
        .join("projects")
        .join(id)
        .join("receipts")
        .join("hooks.jsonl")
}

fn write_log(path: &Path, first_unix: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let line = |t: u64| {
        format!(
            "{{\"schema_version\":1,\"host\":\"claude\",\"unix_ms\":{}}}\n",
            t * 1000
        )
    };
    fs::write(
        path,
        format!("{}{}", line(first_unix), line(first_unix + 60)),
    )
    .unwrap();
}

fn give_project_an_id(fx: &Fixture, id: &str) {
    let state = fx.root.join(moai_cli::state_root::EARLIER_PROJECT_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("project.yaml"),
        format!("{{\"project_id\":\"{id}\"}}"),
    )
    .unwrap();
}

fn hook_logs(v: &Value) -> Vec<Value> {
    v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "hook_log")
        .cloned()
        .collect()
}

fn tree(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap().flatten() {
            out.push(e.path().strip_prefix(dir).unwrap().display().to_string());
            if e.path().is_dir() && !e.path().is_symlink() {
                stack.push(e.path());
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_project_without_a_hook_log_has_no_hook_log_row() {
    let fx = fixture();
    let v = optimize(&fx, None, T0, &[]);
    assert!(hook_logs(&v).is_empty());
}

#[test]
fn the_projects_own_hook_log_is_listed_with_its_size_and_oldest_line_and_is_kept() {
    let fx = fixture();
    write_log(&project_log(&fx), T0);
    let before = tree(&fx.home);
    let v = optimize(&fx, None, T0 + 86_400, &[]);
    let rows = hook_logs(&v);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = &rows[0];
    assert_eq!(row["side"], "project");
    assert_eq!(
        row["path"],
        format!(
            "{}/receipts/hooks.jsonl",
            moai_cli::state_root::EARLIER_PROJECT_DIR
        )
    );
    assert_eq!(row["action"], "keep");
    assert_eq!(row["reasons"], json!(["hook_log_kept"]));
    assert_eq!(row["bytes"], fs::metadata(project_log(&fx)).unwrap().len());
    assert_eq!(row["oldest_line_unix"], T0);
    assert_eq!(row["full"], false);
    assert_eq!(row["design_retention"]["past_days"], false);
    assert_eq!(row["design_retention"]["past_bytes"], false);
    assert_eq!(row["trim_paths"], json!([]));
    assert_eq!(v["writes"], false);
    assert!(project_log(&fx).exists(), "the log is still there");
    assert_eq!(
        tree(&fx.home),
        before,
        "the preview wrote nothing in the HOME"
    );
}

#[test]
fn the_retention_in_days_is_shown_past_seven_days_and_not_at_seven() {
    let fx = fixture();
    write_log(&project_log(&fx), T0);
    for (now, past) in [
        (T0 + 7 * 86_400 - 1, false),
        (T0 + 7 * 86_400, false),
        (T0 + 7 * 86_400 + 1, true),
    ] {
        let v = optimize(&fx, None, now, &[]);
        let row = &hook_logs(&v)[0];
        assert_eq!(row["design_retention"]["past_days"], past, "now {now}");
        let reasons = row["reasons"].as_array().unwrap();
        assert_eq!(
            reasons.contains(&json!("past_design_retention")),
            past,
            "now {now}"
        );
        assert_eq!(row["action"], "keep", "never more than a preview");
    }
}

#[test]
fn the_size_edges_of_a_full_log_and_of_the_design_retention_are_shown() {
    let fx = fixture();
    let path = project_log(&fx);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    const FOUR_MIB: u64 = 4 * 1024 * 1024;
    const SIXTY_FOUR_MIB: u64 = 64 * 1024 * 1024;
    for (len, full, past_bytes) in [
        (FOUR_MIB - 1, false, false),
        (FOUR_MIB, true, false),
        (SIXTY_FOUR_MIB, true, false),
        (SIXTY_FOUR_MIB + 1, true, true),
    ] {
        let f = fs::File::create(&path).unwrap();
        f.set_len(len).unwrap();
        let v = optimize(&fx, None, T0, &[]);
        let row = &hook_logs(&v)[0];
        assert_eq!(row["bytes"], len);
        assert_eq!(row["full"], full, "{len}");
        assert_eq!(row["design_retention"]["past_bytes"], past_bytes, "{len}");
        let reasons = row["reasons"].as_array().unwrap();
        assert_eq!(reasons.contains(&json!("hook_log_full")), full, "{len}");
        assert_eq!(
            reasons.contains(&json!("past_design_retention")),
            past_bytes,
            "{len}"
        );
        assert_eq!(
            row["oldest_line_unix"],
            Value::Null,
            "no readable first line"
        );
    }
}

#[test]
fn a_project_with_an_id_lists_the_home_log_beside_its_own() {
    let fx = fixture();
    give_project_an_id(&fx, "demo");
    write_log(&project_log(&fx), T0);
    write_log(&home_log(&fx, "demo"), T0 + 3600);
    let before = tree(&fx.home);
    let v = optimize(&fx, None, T0 + 7200, &[]);
    let rows = hook_logs(&v);
    let sides: Vec<_> = rows.iter().map(|r| r["side"].as_str().unwrap()).collect();
    assert_eq!(sides, ["project", "home"], "{rows:?}");
    assert_eq!(rows[1]["path"], home_log(&fx, "demo").display().to_string());
    assert_eq!(rows[1]["oldest_line_unix"], T0 + 3600);
    assert_eq!(
        tree(&fx.home),
        before,
        "the preview wrote nothing in the HOME"
    );
}

#[test]
fn a_home_log_is_listed_only_for_a_project_with_an_id_and_a_home_state_root() {
    // No id: the key would be made from the path, nothing is written there, so nothing is listed.
    let fx = fixture();
    write_log(&home_log(&fx, "demo"), T0);
    assert!(hook_logs(&optimize(&fx, None, T0, &[])).is_empty());
    // An id, and the log only in the HOME: one row.
    give_project_an_id(&fx, "demo");
    let rows = hook_logs(&optimize(&fx, None, T0, &[]));
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["side"], "home");
}

#[test]
fn a_link_in_the_place_of_the_log_is_listed_and_not_read_through() {
    let fx = fixture();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("elsewhere.jsonl");
    write_log(&target, T0);
    let path = project_log(&fx);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();
    let before = fs::read(&target).unwrap();
    let v = optimize(&fx, None, T0 + 100 * 86_400, &[]);
    let row = &hook_logs(&v)[0];
    assert_eq!(row["bytes"], 0);
    assert_eq!(row["oldest_line_unix"], Value::Null);
    let reasons = row["reasons"].as_array().unwrap();
    assert!(
        reasons.contains(&json!("hook_log_not_a_regular_file")),
        "{reasons:?}"
    );
    assert!(!reasons.contains(&json!("past_design_retention")));
    assert_eq!(fs::read(&target).unwrap(), before);
}

// ---- C-82: agent build folders under `<HOME>/.moai/build/` (read-only preview) ----

/// The agent build folder `name` under the fixture HOME (made by nothing in this helper).
fn agent_dir(fx: &Fixture, name: &str) -> PathBuf {
    fx.home.join(".moai/build").join(name)
}

/// One agent build folder under the fixture HOME: cargo output and, when `owner` is given, the
/// owner record the removed `tools/build_folder.py env` used to write (`.moai-build.json`).
fn agent_build(fx: &Fixture, name: &str, owner: Option<(&Path, &Path)>) -> PathBuf {
    let dir = agent_dir(fx, name);
    cargo_output(&dir);
    if let Some((common, worktree)) = owner {
        fs::write(
            dir.join(".moai-build.json"),
            serde_json::to_vec(&json!({
                "schema_version": 1,
                "git_common_dir": common.to_str().unwrap(),
                "worktree": worktree.to_str().unwrap(),
            }))
            .unwrap(),
        )
        .unwrap();
    }
    dir
}

/// C-82 (user decision 2026-11-17, "빌드 폴더를 한 곳으로 모으기"): a folder under
/// `<HOME>/.moai/build/` is a `trim` candidate only when its owner record names this
/// repository and a worktree that is gone or whose branch is merged; anything it cannot prove
/// (no record, another repository, a live worktree, other files, a link) is kept with a reason.
#[test]
fn agent_build_folders_in_home_list_only_proven_leftovers() {
    let fx = fixture();
    let common = fs::canonicalize(fx.root.join(".git")).unwrap();
    let gone = fx.root.join(".moai-cli/worktrees/gone");
    agent_build(&fx, "repo-a", Some((&common, &wt(&fx, "a"))));
    agent_build(&fx, "repo-p", Some((&common, &wt(&fx, "p"))));
    agent_build(&fx, "repo-gone", Some((&common, &gone)));
    agent_build(&fx, "repo-nomark", None);
    let other = fx.home.join("other.git");
    fs::create_dir_all(&other).unwrap();
    agent_build(&fx, "other-x", Some((&other, &other.join("w"))));
    let kept = agent_build(&fx, "repo-evidence", Some((&common, &gone)));
    fs::write(kept.join("notes.md"), "evidence\n").unwrap();
    std::os::unix::fs::symlink(&fx.builds, fx.home.join(".moai/build/repo-link")).unwrap();

    let r = optimize(&fx, Some(&observations(&fx)), now_plus_days(1), &[]);
    let a = row(&r, "agent_build_folder", "/repo-a");
    assert_eq!(
        (a["action"].as_str(), a["why"].as_str()),
        (Some("trim"), Some("branch_merged")),
        "{a}"
    );
    assert!(a["bytes"].as_u64().unwrap() >= 32_768, "{a}");
    let g = row(&r, "agent_build_folder", "/repo-gone");
    assert_eq!(
        (g["action"].as_str(), g["why"].as_str()),
        (Some("trim"), Some("worktree_gone")),
        "{g}"
    );
    for (end, why) in [
        ("/repo-p", "worktree_live"),
        ("/repo-nomark", "no_owner_record"),
        ("/other-x", "other_repository"),
        ("/repo-evidence", "other_files_in_folder"),
        ("/repo-link", "symlink"),
    ] {
        let x = row(&r, "agent_build_folder", end);
        assert_eq!(x["action"], "skip", "{x}");
        assert!(reasons(x).contains(&why.to_string()), "{end}: {x}");
    }
    // Nothing was deleted or written by the preview.
    assert!(fx
        .home
        .join(".moai/build/repo-a/debug/deps/lib.rlib")
        .is_file());
    assert_eq!(r["writes"], false);
}

/// C-82 failure path: a `<HOME>/.moai/build` that is a link is not followed; the preview lists
/// no row from it and says so in `warnings`.
#[test]
fn a_linked_agent_build_root_is_not_followed() {
    let fx = fixture();
    fs::create_dir_all(fx.home.join(".moai")).unwrap();
    std::os::unix::fs::symlink(&fx.builds, fx.home.join(".moai/build")).unwrap();
    let r = optimize(&fx, Some(&observations(&fx)), now_plus_days(1), &[]);
    assert!(
        !r["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["kind"] == "agent_build_folder"),
        "{r}"
    );
    let warnings = r["warnings"].to_string();
    assert!(warnings.contains("is a link"), "{warnings}");
}

/// C-82 audit B1: a `<HOME>/.moai` that is itself a link is not followed either; a folder
/// behind it that would be a leftover is never listed as `trim`.
#[test]
fn a_linked_moai_folder_is_not_followed() {
    let fx = fixture();
    let common = fs::canonicalize(fx.root.join(".git")).unwrap();
    let elsewhere = fx.builds.join("moai-elsewhere");
    let gone = fx.root.join(".moai-cli/worktrees/gone");
    let dir = elsewhere.join("build/repo-gone");
    cargo_output(&dir);
    fs::write(
        dir.join(".moai-build.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "git_common_dir": common.to_str().unwrap(),
            "worktree": gone.to_str().unwrap(),
        }))
        .unwrap(),
    )
    .unwrap();
    std::os::unix::fs::symlink(&elsewhere, fx.home.join(".moai")).unwrap();
    let r = optimize(&fx, Some(&observations(&fx)), now_plus_days(1), &[]);
    assert!(
        !r["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["kind"] == "agent_build_folder"),
        "{r}"
    );
    assert!(r["warnings"].to_string().contains("is a link"), "{r}");
}

/// C-82 audit N2: a worktree made just now, with no commit of its own, is an ancestor of the
/// tip but not a merged card: its build folder stays `skip` (`worktree_live`), because the gc
/// plan itself keeps that worktree (`recent_change`).
#[test]
fn a_fresh_worktree_without_commits_keeps_its_build_folder() {
    let fx = fixture();
    let fresh = wt(&fx, "f");
    git(
        &fx.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "issue/16-f",
            fresh.to_str().unwrap(),
            "integ",
        ],
    );
    let common = fs::canonicalize(fx.root.join(".git")).unwrap();
    agent_build(&fx, "repo-f", Some((&common, &fresh)));
    let r = optimize(&fx, Some(&observations(&fx)), now_plus_days(0), &[]);
    let f = row(&r, "agent_build_folder", "/repo-f");
    assert_eq!(f["action"], "skip", "{f}");
    assert!(reasons(f).contains(&"worktree_live".to_string()), "{f}");
}

/// An agent build folder that holds nothing but its owner record: what the retired `lane-env`
/// left behind once the build moved into the worktree's own `target/`.
fn marker_only(fx: &Fixture, name: &str, owner: (&Path, &Path)) -> PathBuf {
    let dir = agent_dir(fx, name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join(".moai-build.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "git_common_dir": owner.0.to_str().unwrap(),
            "worktree": owner.1.to_str().unwrap(),
        }))
        .unwrap(),
    )
    .unwrap();
    dir
}

/// A folder that holds only its owner record is marked `marker_only` and offered as a `trim`
/// row, the record being the one path to trim, once its worktree is gone or its branch merged.
/// A live worktree, another repository's record or any other file keeps it as `skip` with its
/// reason, a cargo folder is no marker-only folder, and the preview writes and deletes nothing.
#[test]
fn a_folder_holding_only_the_owner_record_is_a_marker_only_trim_row() {
    let fx = fixture();
    let common = fs::canonicalize(fx.root.join(".git")).unwrap();
    let gone = wt(&fx, "gone");
    marker_only(&fx, "repo-m-gone", (&common, &gone));
    marker_only(&fx, "repo-m-merged", (&common, &wt(&fx, "a")));
    marker_only(&fx, "repo-m-live", (&common, &wt(&fx, "p")));
    let other = fx.home.join("other.git");
    fs::create_dir_all(&other).unwrap();
    marker_only(&fx, "repo-m-other", (&other, &other.join("w")));
    let extra = marker_only(&fx, "repo-m-extra", (&common, &gone));
    fs::write(extra.join("notes.md"), "evidence\n").unwrap();
    agent_build(&fx, "repo-cargo", Some((&common, &gone)));
    fs::create_dir_all(agent_dir(&fx, "repo-empty")).unwrap();

    let build = agent_dir(&fx, "x").parent().unwrap().to_path_buf();
    let before = snapshot(&build);
    let r = optimize(&fx, Some(&observations(&fx)), now_plus_days(1), &[]);
    for (end, why) in [
        ("/repo-m-gone", "worktree_gone"),
        ("/repo-m-merged", "branch_merged"),
    ] {
        let x = row(&r, "agent_build_folder", end);
        assert_eq!(
            (x["action"].as_str(), x["why"].as_str()),
            (Some("trim"), Some(why)),
            "{x}"
        );
        assert_eq!(x["marker_only"], true, "{x}");
        assert_eq!(x["trim_paths"], json!([".moai-build.json"]), "{x}");
        assert!(reasons(x).is_empty(), "{x}");
    }
    for (end, why) in [
        ("/repo-m-live", "worktree_live"),
        ("/repo-m-other", "other_repository"),
        ("/repo-m-extra", "other_files_in_folder"),
    ] {
        let x = row(&r, "agent_build_folder", end);
        assert_eq!(x["action"], "skip", "{x}");
        assert!(reasons(x).contains(&why.to_string()), "{end}: {x}");
        assert_eq!(x["marker_only"], end != "/repo-m-extra", "{end}: {x}");
        // A marker-only folder is not "no cargo output" for want of anything to trim: its one
        // trim path is the record. A folder with another file keeps both reasons.
        assert_eq!(
            reasons(x).contains(&"not_cargo_output".to_string()),
            end == "/repo-m-extra",
            "{end}: {x}"
        );
    }
    // A folder with cargo output, or with no record at all, is no marker-only folder.
    assert_eq!(
        row(&r, "agent_build_folder", "/repo-cargo")["marker_only"],
        false
    );
    let e = row(&r, "agent_build_folder", "/repo-empty");
    assert_eq!(
        (e["marker_only"].clone(), e["action"].clone()),
        (json!(false), json!("skip")),
        "{e}"
    );
    // The preview wrote nothing and deleted nothing.
    assert_eq!(r["writes"], false);
    assert_eq!(snapshot(&build), before);
}

/// Nothing needs a build folder under HOME any more: every `agent_build_folder` row says so in
/// `restore` and names the worktree's own `target/`, not the folder as a `CARGO_TARGET_DIR`.
#[test]
fn agent_build_folder_rows_say_nothing_needs_the_folder() {
    let fx = fixture();
    let common = fs::canonicalize(fx.root.join(".git")).unwrap();
    let gone = wt(&fx, "gone");
    agent_build(&fx, "repo-gone", Some((&common, &gone)));
    marker_only(&fx, "repo-m-gone", (&common, &gone));
    agent_build(&fx, "repo-nomark", None);
    let r = optimize(&fx, Some(&observations(&fx)), now_plus_days(1), &[]);
    let rows: Vec<&Value> = r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["kind"] == "agent_build_folder")
        .collect();
    assert!(rows.len() >= 3, "{r}");
    for x in rows {
        let restore = x["restore"].as_str().unwrap();
        assert!(restore.contains("nothing needs this folder"), "{x}");
        assert!(restore.contains("own target/"), "{x}");
        assert!(!restore.contains("CARGO_TARGET_DIR"), "{x}");
    }
}
