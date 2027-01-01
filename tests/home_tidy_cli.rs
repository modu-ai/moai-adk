//! SPEC-20261124-home-tidy-slice2: `tidy-inventory` and `tidy-plan` read the home moai folder and
//! write nothing. Every test runs in a crafted temporary home; the real HOME is never touched.
//!
//! Stand-ins for "never opens a protected entry": a secret-named file and a secret-named folder
//! the test made unreadable (mode 000), a symlink, a dangling symlink and a named pipe. A tool
//! that opened the pipe would block, and the helper below kills a command that runs too long.
#![cfg(unix)]

mod common;
use common::{home::TempHome, pty::Terminal, CleanEnv};

use moai_cli::state_root::RUST_MARKER;
use moai_cli::tidy::apply::{apply_with, Request, Step};
use serde_json::Value;
use std::{
    fs,
    io::Read,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime},
};
use tempfile::TempDir;

const BIN: &str = crate::common::MOAI_BIN;
/// The folder under HOME the operations tidy, named once through the product's constant.
const MOAI: &str = moai_cli::home_root::MOAI_DIR;
const DAY: u64 = 86_400;
const LIMIT: Duration = Duration::from_secs(60);

struct Out {
    ok: bool,
    stdout: String,
    stderr: String,
}

/// Runs `moai ARGS` with a clean environment and an optional PATH; kills it after `LIMIT`.
fn run_with(path: Option<&Path>, args: &[&str]) -> Out {
    // The operations take their home as an argument; HOME is a throwaway folder of its own, so
    // nothing the binary might resolve reaches the real one.
    let own_home = TempDir::new().unwrap();
    let mut cmd = Command::new(BIN);
    cmd.clean_env()
        .env("HOME", own_home.path())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(p) = path {
        cmd.env("PATH", p);
    }
    let mut child = cmd.spawn().unwrap();
    let mut so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let t_out = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = so.read_to_string(&mut s);
        s
    });
    let t_err = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = se.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait().unwrap() {
            break st;
        }
        if start.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("moai {args:?} ran longer than {LIMIT:?}: it opened something that blocks");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Out {
        ok: status.success(),
        stdout: t_out.join().unwrap(),
        stderr: t_err.join().unwrap(),
    }
}

fn run(args: &[&str]) -> Out {
    run_with(None, args)
}

/// The `result` of a success envelope.
fn result(out: &Out) -> Value {
    assert!(out.ok, "failed: {} {}", out.stdout, out.stderr);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["ok"], Value::Bool(true), "{v}");
    v["result"].clone()
}

/// Writes `t` as the modified time of a file or a directory. A write handle cannot open a
/// directory on Unix and a read handle cannot set the time on Windows, so each side takes the
/// handle its platform opens.
fn set_mtime(p: &Path, t: SystemTime) {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS lets Windows open a directory.
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::File::options()
            .write(true)
            .custom_flags(BACKUP_SEMANTICS)
            .open(p)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }
    #[cfg(not(windows))]
    {
        fs::File::open(p).unwrap().set_modified(t).unwrap();
    }
}

fn set_age(p: &Path, days: u64) {
    set_mtime(p, SystemTime::now() - Duration::from_secs(days * DAY));
}

/// Gives `p` and everything under it the age `days` (children first, so a folder keeps it).
fn age_tree(p: &Path, days: u64) {
    let md = fs::symlink_metadata(p).unwrap();
    if md.is_dir() {
        for e in fs::read_dir(p).unwrap() {
            age_tree(&e.unwrap().path(), days);
        }
    }
    if !md.file_type().is_symlink() {
        set_age(p, days);
    }
}

fn put(p: &Path, bytes: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
}

struct Fx {
    _tmp: TempDir,
    home: PathBuf,
    moai: PathBuf,
}

impl Drop for Fx {
    fn drop(&mut self) {
        // Let the temporary folder be removed: the test made these folders unreadable.
        for name in ["locked-dir", "secrets"] {
            let _ = fs::set_permissions(self.moai.join(name), fs::Permissions::from_mode(0o755));
        }
    }
}

/// A crafted home: one entry of each class and the folder kinds that grow.
fn fixture() -> Fx {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let moai = home.join(MOAI);
    fs::create_dir_all(&moai).unwrap();
    // A HOME of this generation: without its marker `credentials.yaml` below is judged the Go
    // generation's, where `tidy-apply` and `tidy-restore` stop (SPEC-20261127-home-write-check).
    fs::write(moai.join(RUST_MARKER), RUST_FIRST_MARKER).unwrap();
    // owned, live: a report changed 5 days ago next to two old ones.
    put(&moai.join("reports/projA/new.md"), 1024);
    put(&moai.join("reports/projA/old1.md"), 2048);
    put(&moai.join("reports/projA/old2.md"), 1024);
    age_tree(&moai.join("reports"), 5);
    // The older file sorts last by name, so only an age sort puts it first.
    set_age(&moai.join("reports/projA/old1.md"), 200);
    set_age(&moai.join("reports/projA/old2.md"), 300);
    // owned, stale: nothing changed for a long time.
    put(&moai.join("handoffs/h1.md"), 512);
    age_tree(&moai.join("handoffs"), 100);
    // kinds whose safety needs git proof.
    put(&moai.join("evidence/ev1/e.txt"), 700);
    age_tree(&moai.join("evidence"), 200);
    put(&moai.join("build/b1/x.o"), 900);
    age_tree(&moai.join("build"), 100);
    put(&moai.join("worktrees/projA/w1/f.rs"), 300);
    age_tree(&moai.join("worktrees"), 100);
    put(&moai.join("receipts/r1/r.json"), 300);
    age_tree(&moai.join("receipts"), 100);
    // retired tool: a folder with files, one with files (run), one empty.
    put(&moai.join("releases/v1/bin"), 800);
    age_tree(&moai.join("releases"), 400);
    put(&moai.join("run/pid"), 10);
    age_tree(&moai.join("run"), 400);
    fs::create_dir_all(moai.join("db")).unwrap();
    set_age(&moai.join("db"), 400);
    fs::create_dir_all(moai.join("rescue")).unwrap();
    set_age(&moai.join("rescue"), 400);
    // unknown writer (parent D-10) and a name in no table.
    put(&moai.join("logs/hook.log"), 5 * 1024);
    age_tree(&moai.join("logs"), 10);
    put(&moai.join("mystery/x"), 40);
    age_tree(&moai.join("mystery"), 50);
    // another product: listed, never changed; its file is unreadable.
    put(&moai.join("claude-profiles/p1/auth.json"), 64);
    age_tree(&moai.join("claude-profiles"), 3);
    fs::set_permissions(
        moai.join("claude-profiles/p1/auth.json"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    // protected: secret-shaped names (unreadable), a link, a dangling link, a named pipe.
    for name in [".env.glm", "credentials.yaml"] {
        put(&moai.join(name), 32);
        fs::set_permissions(moai.join(name), fs::Permissions::from_mode(0o000)).unwrap();
    }
    fs::create_dir_all(moai.join("secrets")).unwrap();
    fs::set_permissions(moai.join("secrets"), fs::Permissions::from_mode(0o000)).unwrap();
    symlink(moai.join("reports"), moai.join("link-to-reports")).unwrap();
    symlink(moai.join("nowhere"), moai.join("dangling-link")).unwrap();
    let mk = Command::new("mkfifo")
        .arg(moai.join("pipe"))
        .status()
        .unwrap();
    assert!(mk.success());
    // unreadable and not secret-shaped: listed as unknown with the reason.
    put(&moai.join("locked-dir/f"), 5);
    fs::set_permissions(moai.join("locked-dir"), fs::Permissions::from_mode(0o000)).unwrap();
    Fx {
        _tmp: tmp,
        home,
        moai,
    }
}

/// A folder the fixture made unreadable stops the removal of its temporary folder without a word,
/// so dropping the fixture has to give every such folder its mode back first.
#[test]
fn the_fixture_leaves_no_temporary_folder_behind() {
    let fx = fixture();
    let secrets = fx.moai.join("secrets");
    // A runner that lists a mode-000 folder (root) removes it too: nothing to observe there.
    if fs::read_dir(&secrets).is_ok() {
        return;
    }
    let root = fx._tmp.path().to_path_buf();
    drop(fx);
    let left = root.exists();
    if left {
        // The failing run must not add to what it reports.
        let _ = fs::set_permissions(
            root.join("home").join(MOAI).join("secrets"),
            fs::Permissions::from_mode(0o755),
        );
        let _ = fs::remove_dir_all(&root);
    }
    assert!(!left, "the fixture left {} behind", root.display());
}

fn inventory(fx: &Fx, extra: &[&str]) -> Value {
    let home = fx.home.to_str().unwrap();
    let mut args = vec!["tidy-inventory", home];
    args.extend_from_slice(extra);
    result(&run(&args))
}

fn plan(fx: &Fx, extra: &[&str]) -> Value {
    let home = fx.home.to_str().unwrap();
    let mut args = vec!["tidy-plan", home];
    args.extend_from_slice(extra);
    result(&run(&args))
}

fn entry<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == name)
        .unwrap_or_else(|| panic!("no entry {name}: {v}"))
}

fn item<'a>(v: &'a Value, path: &str) -> &'a Value {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == path)
        .unwrap_or_else(|| panic!("no item {path}: {v}"))
}

fn kind<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    v["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["kind"] == name)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

// ---------------------------------------------------------------- inventory_

/// Runs `program ARGS` in a macOS sandbox that kills the process the moment it opens one of
/// `denied` (a folder with everything below it) to read its data. Listing a name and reading
/// its own directory data stay allowed, so the signal tells an open call from a listing.
#[cfg(target_os = "macos")]
fn killed_on_open(denied: &[PathBuf], program: &str, args: &[&str]) -> std::process::Output {
    let mut profile = String::from("(version 1)(allow default)");
    for p in denied {
        profile.push_str(&format!(
            "(deny file-read-data (subpath \"{}\") (with send-signal SIGKILL))",
            p.display()
        ));
    }
    let own_home = TempDir::new().unwrap();
    Command::new("/usr/bin/sandbox-exec")
        .clean_env()
        .env("HOME", own_home.path())
        .arg("-p")
        .arg(profile)
        .arg(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The open calls of both operations, observed: no protected entry, no key of another product
/// and nothing a link points at is ever opened. The stand-ins are readable here, so an open
/// would reach the sandbox rule and not stop at the file mode.
#[cfg(target_os = "macos")]
#[test]
fn inventory_and_plan_open_no_protected_entry() {
    use std::os::unix::process::ExitStatusExt;
    let fx = fixture();
    let outside = fx.home.join("outside");
    put(&outside.join("key.txt"), 16);
    put(&outside.join("dir/key.txt"), 16);
    symlink(outside.join("key.txt"), fx.moai.join("link-outside")).unwrap();
    symlink(outside.join("dir"), fx.moai.join("reports/projA/link-dir")).unwrap();
    for (name, mode) in [
        (".env.glm", 0o644),
        ("credentials.yaml", 0o644),
        ("secrets", 0o755),
        ("claude-profiles/p1/auth.json", 0o644),
    ] {
        fs::set_permissions(fx.moai.join(name), fs::Permissions::from_mode(mode)).unwrap();
    }
    put(&fx.moai.join("secrets/token"), 8);
    put(&fx.moai.join("releases/v1/.env"), 8);
    let denied: Vec<PathBuf> = [
        ".env.glm",
        "credentials.yaml",
        "secrets",
        "claude-profiles/p1/auth.json",
        "pipe",
        "releases/v1/.env",
    ]
    .iter()
    .map(|n| fx.moai.join(n))
    .chain([outside.clone()])
    .collect();
    // The probe itself: each denied path kills a program that does open it.
    for p in &denied {
        let program = if p.is_dir() { "/bin/ls" } else { "/bin/cat" };
        let out = killed_on_open(&denied, program, &[p.to_str().unwrap()]);
        assert_eq!(out.status.signal(), Some(9), "{}: {out:?}", p.display());
    }
    for op in ["tidy-inventory", "tidy-plan"] {
        let out = killed_on_open(&denied, BIN, &[op, fx.home.to_str().unwrap()]);
        assert!(
            out.status.success(),
            "{op} was stopped (signal {:?}): {}",
            out.status.signal(),
            String::from_utf8_lossy(&out.stderr)
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["ok"], Value::Bool(true), "{op}: {v}");
    }
}

#[test]
fn inventory_lists_every_entry_with_class_size_newest_and_reason() {
    let fx = fixture();
    let inv = inventory(&fx, &[]);
    let mut want: Vec<String> = fs::read_dir(&fx.moai)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    want.sort();
    let mut got: Vec<String> = inv["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| text(&e["name"]).to_string())
        .collect();
    got.sort();
    assert_eq!(got, want, "every top-level entry, no more, no fewer");
    for e in inv["entries"].as_array().unwrap() {
        assert!(e["class"].is_string(), "{e}");
        // A size is a number only when it was measured; an unmeasured one is empty, never 0.
        assert_eq!(e["bytes"].is_u64(), e["measured"] == true, "{e}");
        assert_eq!(e["bytes"].is_null(), e["measured"] == false, "{e}");
        assert!(e["newest"].is_u64(), "{e}");
        assert!(!text(&e["reason"]).is_empty(), "{e}");
    }
    for (name, class) in [
        ("reports", "owned_live"),
        ("handoffs", "owned_stale"),
        ("evidence", "owned_stale"),
        ("releases", "retired_tool"),
        ("run", "retired_tool"),
        ("db", "retired_tool"),
        ("claude-profiles", "other_product"),
        ("logs", "unknown"),
        ("mystery", "unknown"),
    ] {
        assert_eq!(entry(&inv, name)["class"], class, "{name}");
    }
    // The report folder holds 1024 + 2048 + 1024 file bytes.
    assert_eq!(entry(&inv, "reports")["bytes"], 4096);
}

#[test]
fn inventory_protected_entries_are_listed_and_never_opened() {
    let fx = fixture();
    // The pipe blocks a tool that opens it; the unreadable files and the folder fail it.
    let inv = inventory(&fx, &[]);
    for (name, ty) in [
        (".env.glm", "file"),
        ("credentials.yaml", "file"),
        ("secrets", "dir"),
        ("link-to-reports", "symlink"),
        ("dangling-link", "symlink"),
        ("pipe", "fifo"),
    ] {
        let e = entry(&inv, name);
        assert_eq!(e["class"], "protected", "{name}: {e}");
        assert_eq!(e["type"], ty, "{name}: {e}");
        assert!(e["newest"].is_u64(), "{name}: {e}");
        assert!(e.get("sha256").is_none() && e.get("files").is_none(), "{e}");
    }
    // A link is not followed: its size is the link's own, not the report folder's 4096 bytes.
    assert_ne!(entry(&inv, "link-to-reports")["bytes"], 4096);
}

#[test]
fn inventory_unreadable_entry_is_unknown_with_the_reason_and_the_run_goes_on() {
    let fx = fixture();
    let inv = inventory(&fx, &[]);
    let e = entry(&inv, "locked-dir");
    assert_eq!(e["class"], "unknown", "{e}");
    assert!(text(&e["reason"]).contains("unreadable"), "{e}");
    // Entries after it are still listed.
    assert_eq!(entry(&inv, "run")["class"], "retired_tool");
}

#[test]
fn inventory_walk_over_the_entry_limit_keeps_its_group_with_over_limit() {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    for i in 0..12 {
        put(&home.join(format!("{MOAI}/reports/p/f{i}.md")), 100);
    }
    let fx = Fx {
        _tmp: tmp,
        moai: home.join(MOAI),
        home,
    };
    let inv = inventory(&fx, &["--entry-limit", "5"]);
    let e = entry(&inv, "reports");
    assert_eq!(e["over_limit"], true, "{e}");
    assert!(text(&e["reason"]).contains("over_limit"), "{e}");
    assert!(e["bytes"].is_null(), "a stopped walk has no size: {e}");
    assert!(
        e["seen_bytes"].as_u64().unwrap() < 1200,
        "size seen so far: {e}"
    );
    let full = inventory(&fx, &[]);
    assert_eq!(entry(&full, "reports")["bytes"], 1200);
    assert_ne!(entry(&full, "reports")["over_limit"], true);
}

#[test]
fn inventory_a_link_below_a_top_level_folder_is_never_followed() {
    // Links below a folder point outside the home: to a big file and to a folder with a file.
    // A walk that followed them would add their 80000 bytes to the folder it found them in.
    let tmp = TempDir::new().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let home = base.join("home");
    let moai = home.join(MOAI);
    let outside = base.join("outside");
    put(&outside.join("big.bin"), 50_000);
    put(&outside.join("dir/inner.bin"), 30_000);
    // `reports` is a folder kind with items; `releases` is a folder of a retired tool.
    put(&moai.join("reports/p/a.md"), 100);
    symlink(outside.join("big.bin"), moai.join("reports/p/link-file")).unwrap();
    symlink(outside.join("dir"), moai.join("reports/p/link-dir")).unwrap();
    put(&moai.join("releases/v1/bin"), 200);
    symlink(outside.join("dir"), moai.join("releases/v1/link-dir")).unwrap();
    symlink(outside.join("big.bin"), moai.join("releases/link-file")).unwrap();
    let fx = Fx {
        _tmp: tmp,
        home,
        moai,
    };
    let inv = inventory(&fx, &[]);
    // `reports` is a candidate kind, walked in full: the links beside the report are never
    // followed, so only the report's own bytes and file are counted.
    let e = entry(&inv, "reports");
    assert_eq!(
        e["bytes"], 100,
        "reports counted what a link points to: {e}"
    );
    assert_eq!(e["files"], 1, "reports counted a file behind a link: {e}");
    // `releases` is a non-candidate entry, visited at its top level only
    // (SPEC-20261204-update-progress-tidy REQ-3): nothing below the top level is read at
    // all, so the link and the folder behind it add neither bytes nor files.
    let e = entry(&inv, "releases");
    assert_eq!(
        e["seen_bytes"], 0,
        "releases counted below its top level: {e}"
    );
    assert!(e["bytes"].is_null(), "an unread folder has no size: {e}");
    assert_eq!(e["files"], 0, "releases counted a file behind a link: {e}");
    // The full measure reads `v1/bin` and still follows neither link.
    let full = inventory(&fx, &["--measure"]);
    let e = entry(&full, "releases");
    assert_eq!(
        (e["bytes"].as_u64(), e["files"].as_u64()),
        (Some(200), Some(1)),
        "{e}"
    );
    // The kind row counts the one report that is a file, not the links beside it.
    assert_eq!(kind(&inv, "reports").unwrap()["count"], 1, "{inv}");
    assert_eq!(kind(&inv, "reports").unwrap()["bytes"], 100, "{inv}");
}

#[test]
fn inventory_a_moai_folder_that_is_a_link_is_refused_by_both_operations() {
    // The state folder under the home is itself a link to a real folder: neither operation
    // follows it.
    let tmp = TempDir::new().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let home = base.join("home");
    let real = base.join("elsewhere");
    put(&real.join("reports/p/a.md"), 100);
    fs::create_dir_all(&home).unwrap();
    symlink(&real, home.join(MOAI)).unwrap();
    let home_arg = home.to_str().unwrap();
    for op in ["tidy-inventory", "tidy-plan"] {
        let out = run(&[op, home_arg]);
        assert!(
            !out.ok,
            "{op} followed the link: {} {}",
            out.stdout, out.stderr
        );
        let all = format!("{}{}", out.stdout, out.stderr);
        assert!(all.contains("link"), "{op} did not say it is a link: {all}");
        assert!(
            !all.contains("a.md") && !all.contains("\"reports\""),
            "{op} listed what is behind the link: {all}"
        );
    }
}

// ------------------------------------------------------------------- kinds_

#[test]
fn kinds_rows_carry_count_size_oldest_newest_and_the_passed_thresholds() {
    let fx = fixture();
    let inv = inventory(&fx, &["--threshold", "reports.max_files=2"]);
    let r = kind(&inv, "reports").expect("reports row");
    assert_eq!(r["count"], 3);
    assert_eq!(r["bytes"], 4096);
    assert!(
        r["oldest"].as_u64().unwrap() < r["newest"].as_u64().unwrap(),
        "{r}"
    );
    assert_eq!(r["passed"], serde_json::json!(["max_files"]), "{r}");
    assert_eq!(r["thresholds"]["max_files"], 2);
    // The other defaults of the parent D-5 table are shown unchanged.
    assert_eq!(r["thresholds"]["max_mib"], 500);
    assert_eq!(r["thresholds"]["archive_after_days"], 90);
    // Defaults pass nothing on this small home.
    let plain = inventory(&fx, &[]);
    for k in [
        "reports",
        "logs",
        "evidence",
        "worktrees",
        "build",
        "receipts",
    ] {
        let row = kind(&plain, k).unwrap_or_else(|| panic!("no row {k}"));
        assert_eq!(row["passed"], serde_json::json!([]), "{k}: {row}");
    }
}

#[test]
fn kinds_a_kind_whose_folder_is_absent_has_no_row() {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    put(&home.join(MOAI).join("reports/p/a.md"), 10);
    let fx = Fx {
        _tmp: tmp,
        moai: home.join(MOAI),
        home,
    };
    let inv = inventory(&fx, &[]);
    assert!(kind(&inv, "reports").is_some());
    for k in ["logs", "evidence", "worktrees", "build", "receipts"] {
        assert!(kind(&inv, k).is_none(), "{k}");
    }
}

// --------------------------------------------------------------- threshold_

#[test]
fn threshold_values_override_the_defaults_for_each_kind_and_may_be_fractions() {
    let fx = fixture();
    // REQ-3: worktrees and build are visited at their top level only, so their measurable
    // items here are their direct files (a worktree folder at depth 1 is not a worktrees
    // item; a build folder's direct file is).
    put(&fx.moai.join("worktrees/direct.rs"), 300);
    put(&fx.moai.join("build/top.o"), 200);
    let inv = inventory(
        &fx,
        &[
            "--threshold",
            "reports.max_mib=0.001",
            "--threshold",
            "reports.max_files=2",
            "--threshold",
            "worktrees.max_count=0",
            "--threshold",
            "build.max_gib=0",
            "--threshold",
            "evidence.max_mib=0",
            "--threshold",
            "receipts.max_mib=0",
            "--threshold",
            "logs.file_mib=0.001",
        ],
    );
    // 4096 bytes is over 0.001 MiB (1048.576 bytes) and 3 files are over max_files 2.
    let reports = kind(&inv, "reports").unwrap()["passed"].clone();
    for f in ["max_mib", "max_files"] {
        assert!(
            reports.as_array().unwrap().iter().any(|p| p == f),
            "reports: {reports}"
        );
    }
    for (k, f) in [
        ("worktrees", "max_count"),
        ("build", "max_gib"),
        ("evidence", "max_mib"),
        ("receipts", "max_mib"),
        ("logs", "file_mib"),
    ] {
        let passed = kind(&inv, k).unwrap()["passed"].clone();
        assert!(
            passed.as_array().unwrap().iter().any(|p| p == f),
            "{k}: {passed}"
        );
    }
}

#[test]
fn threshold_a_bad_argument_refuses_before_any_read_and_names_the_argument() {
    // The home does not exist: an error about the argument shows the arguments are read first.
    for bad in [
        "bogus.max_files=1",
        "reports.bogus=1",
        "reports.max_files=abc",
        "reports.max_files",
        "reports.max_files=-1",
    ] {
        for op in ["tidy-inventory", "tidy-plan"] {
            let out = run(&[op, "/nonexistent-home-for-tidy-test", "--threshold", bad]);
            assert!(!out.ok, "{op} {bad}: {} {}", out.stdout, out.stderr);
            let all = format!("{}{}", out.stdout, out.stderr);
            assert!(all.contains(bad), "{op} {bad} not named: {all}");
            assert!(
                !all.contains("nonexistent-home-for-tidy-test"),
                "{op} {bad} read the home first: {all}"
            );
        }
    }
}

// -------------------------------------------------------------------- plan_

#[test]
fn plan_names_action_rule_and_reason_for_each_candidate() {
    let fx = fixture();
    let p = plan(&fx, &[]);
    let items = p["items"].as_array().unwrap();
    assert!(!items.is_empty());
    for i in items {
        let action = text(&i["action"]);
        assert!(["archive", "delete", "keep"].contains(&action), "{i}");
        assert!(!text(&i["rule"]).is_empty(), "{i}");
        assert!(!text(&i["reason"]).is_empty(), "{i}");
        assert!(i["kind"].is_string(), "{i}");
    }
    let kept = item(&p, "releases");
    assert_eq!(kept["action"], "keep", "{kept}");
    assert!(text(&kept["reason"]).contains("go_run_data_kept"), "{kept}");
    assert_eq!(item(&p, "run")["action"], "archive");
    // Never offered: another product, an unknown entry, an unknown writer, a protected entry.
    for (path, reason) in [
        ("claude-profiles", "other_product"),
        ("mystery", "unknown"),
        ("logs", "unknown"),
    ] {
        let i = item(&p, path);
        assert_eq!(i["action"], "keep", "{path}: {i}");
        assert!(text(&i["reason"]).contains(reason), "{path}: {i}");
    }
    for path in [".env.glm", "secrets", "pipe", "link-to-reports"] {
        assert_eq!(item(&p, path)["action"], "keep", "{path}");
    }
}

#[test]
fn plan_the_only_delete_is_an_empty_folder_of_the_retired_tool_class() {
    let fx = fixture();
    for extra in [
        vec![],
        vec![
            "--threshold",
            "reports.max_files=0",
            "--threshold",
            "build.max_gib=0",
            "--threshold",
            "worktrees.max_count=0",
        ],
    ] {
        let p = plan(&fx, &extra);
        let deletes: Vec<&str> = p["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"] == "delete")
            .map(|i| text(&i["path"]))
            .collect();
        assert_eq!(deletes, vec!["rescue"], "{extra:?}");
    }
    // The same folder with a file in it is archived, not deleted.
    put(&fx.moai.join("rescue/leftover"), 3);
    let p = plan(&fx, &[]);
    assert_eq!(item(&p, "rescue")["action"], "archive");
}

#[test]
fn plan_over_threshold_offers_the_old_reports_oldest_first() {
    let fx = fixture();
    let p = plan(&fx, &["--threshold", "reports.max_files=2"]);
    let archives: Vec<&str> = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "reports" && i["action"] == "archive")
        .map(|i| text(&i["path"]))
        .collect();
    assert_eq!(
        archives,
        vec!["reports/projA/old2.md", "reports/projA/old1.md"],
        "300 days before 200 days"
    );
    let fresh = item(&p, "reports/projA/new.md");
    assert_eq!(fresh["action"], "keep");
    assert!(text(&fresh["reason"]).contains("not_old_enough"), "{fresh}");
    assert_eq!(
        kind(&p, "reports").unwrap()["passed"],
        serde_json::json!(["max_files"])
    );
}

#[test]
fn plan_under_every_threshold_offers_nothing_from_that_kind() {
    let fx = fixture();
    let p = plan(&fx, &[]);
    let from_reports: Vec<&Value> = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "reports")
        .collect();
    assert_eq!(from_reports.len(), 3, "every report is listed");
    for i in from_reports {
        assert_eq!(i["action"], "keep", "{i}");
        assert!(text(&i["reason"]).contains("under_threshold"), "{i}");
    }
}

#[test]
fn plan_worktrees_build_evidence_and_receipts_wait_for_proof() {
    let fx = fixture();
    // REQ-3 (SPEC-20261204-update-progress-tidy): worktrees and build are visited at their
    // top level only, so their item rows are their direct entries — a worktree folder at
    // depth 1 is not a worktrees item under its Depth(2) mode, a build folder's direct file
    // is. Nothing of either kind may be offered, whatever its depth.
    put(&fx.moai.join("worktrees/w0.rs"), 100);
    put(&fx.moai.join("build/top.o"), 200);
    let p = plan(
        &fx,
        &[
            "--threshold",
            "worktrees.max_count=0",
            "--threshold",
            "build.max_gib=0",
            "--threshold",
            "evidence.max_mib=0",
            "--threshold",
            "receipts.max_mib=0",
        ],
    );
    for path in [
        "worktrees/w0.rs",
        "build/top.o",
        "evidence/ev1",
        "receipts/r1",
    ] {
        let i = item(&p, path);
        assert_eq!(i["action"], "keep", "{path}: {i}");
        assert!(text(&i["reason"]).contains("proof_pending"), "{path}: {i}");
    }
    // The direct build folder at depth 1 is an item too, and it waits for proof.
    let b1 = item(&p, "build/b1");
    assert_eq!(b1["action"], "keep", "{b1}");
    assert!(text(&b1["reason"]).contains("proof_pending"), "{b1}");
    // No item row reaches below a top-level entry of these kinds, and every row they do
    // have is a keep.
    for i in p["items"].as_array().unwrap() {
        let path = text(&i["path"]);
        assert!(
            !path.starts_with("worktrees/projA/") && !path.starts_with("build/b1/"),
            "an item below the top level: {i}"
        );
        if text(&i["kind"]) == "worktrees" || text(&i["kind"]) == "build" {
            assert_eq!(i["action"], "keep", "{i}");
        }
    }
    for k in ["worktrees", "build", "evidence", "receipts"] {
        assert!(
            !kind(&p, k).unwrap()["passed"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{k}"
        );
    }
}

#[test]
fn plan_digest_is_stable_for_one_folder_and_changes_with_the_candidates() {
    let fx = fixture();
    let a = plan(&fx, &[]);
    let b = plan(&fx, &[]);
    assert!(text(&a["digest"]).starts_with("sha256:"), "{}", a["digest"]);
    assert_eq!(a["digest"], b["digest"]);
    put(&fx.moai.join("run/another"), 77);
    age_tree(&fx.moai.join("run"), 400);
    let c = plan(&fx, &[]);
    assert_ne!(
        a["digest"], c["digest"],
        "a changed candidate changes the digest"
    );
    let d = plan(&fx, &["--threshold", "reports.max_files=2"]);
    assert_ne!(
        c["digest"], d["digest"],
        "a different offer changes the digest"
    );
}

/// Makes a folder readable again when dropped, so the temporary home can be removed.
struct Unlock(PathBuf);

impl Drop for Unlock {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

/// A home whose only entry is the retired-tool folder `cache` with a readable file.
fn retired_tool_home() -> Fx {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let moai = home.join(MOAI);
    put(&moai.join("cache/v1/bin"), 800);
    age_tree(&moai.join("cache"), 400);
    Fx {
        _tmp: tmp,
        home,
        moai,
    }
}

// SPEC-20261204-update-progress-tidy REQ-3: a non-candidate entry is visited at its top
// level only, so a part it cannot read is one the walk cannot list — the folder itself. The
// safety direction is unchanged: what could not be read in full is kept, never archived.
#[test]
fn plan_a_retired_tool_folder_that_cannot_be_listed_is_kept_not_archived() {
    let fx = retired_tool_home();
    // The whole folder looks old and readable until the walk meets the one part it cannot list.
    let whole = plan(&fx, &[]);
    assert_eq!(
        item(&whole, "cache")["action"],
        "archive",
        "control: {whole}"
    );
    let locked = fx.moai.join("cache");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let _unlock = Unlock(locked);
    let p = plan(&fx, &[]);
    let i = item(&p, "cache");
    assert_eq!(
        i["action"], "keep",
        "archived what it could not read in full: {i}"
    );
    assert_eq!(i["rule"], "keep_unknown", "{i}");
    assert!(text(&i["reason"]).contains("unknown"), "{i}");
    assert!(
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["action"] == "keep"),
        "nothing is offered from a folder read in part: {p}"
    );
}

// SPEC-20261204-update-progress-tidy REQ-3: a non-candidate entry is visited at its top
// level only, so the entry limit it can hit is one of direct entries. The safety direction
// is unchanged: a retired-tool folder the walk only partly counted is kept, never archived.
#[test]
fn plan_a_retired_tool_folder_over_the_entry_limit_is_kept_not_archived() {
    let fx = retired_tool_home();
    for n in 0..12 {
        put(&fx.moai.join(format!("cache/f{n}")), 10);
    }
    age_tree(&fx.moai.join("cache"), 400);
    let whole = plan(&fx, &[]);
    assert_eq!(
        item(&whole, "cache")["action"],
        "archive",
        "control: {whole}"
    );
    // A lowered limit stops the walk partway: the size is only what was seen.
    let p = plan(&fx, &["--entry-limit", "5"]);
    let i = item(&p, "cache");
    assert_eq!(
        i["action"], "keep",
        "archived a folder it only partly counted: {i}"
    );
    assert_eq!(i["rule"], "keep_unknown", "{i}");
    assert!(text(&i["reason"]).contains("unknown"), "{i}");
}

// one memory index of `lines` lines of `width` bytes each (the newline included).
fn memory_file(dir: &Path, name: &str, lines: usize, width: usize) -> PathBuf {
    let p = dir.join(name);
    let line = format!("{}\n", "m".repeat(width - 1));
    fs::write(&p, line.repeat(lines)).unwrap();
    p
}

// ------------------------------------------------------------------ memory_

#[test]
fn memory_index_size_line_reports_lines_bytes_percent_and_the_over_80_flag() {
    let fx = fixture();
    let dir = fx.home.join("mem");
    fs::create_dir_all(&dir).unwrap();
    let m150 = memory_file(&dir, "m150.md", 150, 10);
    let m170 = memory_file(&dir, "m170.md", 170, 10);
    let m30k = memory_file(&dir, "m30k.md", 30, 1024);
    let inv = inventory(
        &fx,
        &[
            "--memory-index",
            m150.to_str().unwrap(),
            "--memory-index",
            m170.to_str().unwrap(),
            "--memory-index",
            m30k.to_str().unwrap(),
        ],
    );
    let rows = inv["memory_index"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    let by = |n: &str| rows.iter().find(|r| text(&r["path"]).ends_with(n)).unwrap();
    let r = by("m150.md");
    assert_eq!(
        (r["lines"].as_u64(), r["bytes"].as_u64()),
        (Some(150), Some(1500))
    );
    assert_eq!(r["percent"].as_f64(), Some(75.0));
    assert_eq!(r["over_80"], false);
    let r = by("m170.md");
    assert_eq!(r["percent"].as_f64(), Some(85.0));
    assert_eq!(r["over_80"], true);
    let r = by("m30k.md");
    assert_eq!(r["bytes"], 30 * 1024);
    assert_eq!(
        r["percent"].as_f64(),
        Some(120.0),
        "30 KiB of the 25 KiB cap"
    );
    assert_eq!(r["over_80"], true);
    // The targets of the leader's note: under 100 lines, 12 KB, 120 bytes a line.
    assert_eq!(r["targets"]["lines"], 100);
    assert_eq!(r["targets"]["bytes"], 12 * 1024);
    assert_eq!(r["targets"]["line_bytes"], 120);
    // The plan carries the same rows.
    let p = plan(&fx, &["--memory-index", m170.to_str().unwrap()]);
    assert_eq!(p["memory_index"][0]["percent"].as_f64(), Some(85.0));
}

#[test]
fn memory_plan_text_for_an_index_over_80_percent_and_none_under_it() {
    let fx = fixture();
    let dir = fx.home.join("mem");
    fs::create_dir_all(&dir).unwrap();
    let under = memory_file(&dir, "under.md", 150, 10);
    let over = memory_file(&dir, "over.md", 170, 10);
    let p = plan(&fx, &["--memory-index", under.to_str().unwrap()]);
    assert!(
        p.get("memory_tidy").is_none() || p["memory_tidy"].is_null(),
        "{p}"
    );
    let p = plan(&fx, &["--memory-index", over.to_str().unwrap()]);
    let t = &p["memory_tidy"];
    assert_eq!(
        t["groups"],
        serde_json::json!(["rules_to_instructions", "retired_items", "merges"])
    );
    assert!(!text(&t["run_in_claude_session"]).is_empty(), "{t}");
    assert_eq!(t["purge_reference"]["command"], "claude purge --all");
    assert_eq!(t["purge_reference"]["never_run"], true);
}

#[test]
fn memory_a_missing_file_is_reported_with_a_reason_and_the_run_goes_on() {
    let fx = fixture();
    let missing = fx.home.join("mem/none.md");
    let inv = inventory(&fx, &["--memory-index", missing.to_str().unwrap()]);
    let r = &inv["memory_index"][0];
    assert_eq!(r["found"], false, "{r}");
    assert!(!text(&r["reason"]).is_empty(), "{r}");
    assert!(inv["entries"].as_array().unwrap().len() > 5);
}

#[test]
fn memory_an_index_over_the_read_limit_is_reported_with_a_reason() {
    let fx = fixture();
    let dir = fx.home.join("mem");
    fs::create_dir_all(&dir).unwrap();
    let big = dir.join("big.md");
    fs::write(&big, vec![b'a'; 3 * 1024 * 1024]).unwrap();
    let inv = inventory(&fx, &["--memory-index", big.to_str().unwrap()]);
    let r = &inv["memory_index"][0];
    assert_eq!(r["found"], true, "{r}");
    assert!(text(&r["reason"]).contains("over_limit"), "{r}");
}

// ------------------------------------------- purpose, size, measure, reports

#[test]
fn inventory_says_what_each_entry_is_for_and_when_it_changed() {
    let fx = fixture();
    let inv = inventory(&fx, &[]);
    let layout = &entry(&inv, "reports")["layout"];
    assert_eq!(layout["in_table"], true, "{layout}");
    assert_eq!(layout["class"], "user_data", "{layout}");
    assert_eq!(layout["rule"], "user_data_keep", "{layout}");
    assert!(!text(&layout["why"]).is_empty(), "{layout}");
    assert_eq!(
        entry(&inv, "mystery")["layout"],
        serde_json::json!({"in_table": false})
    );
    for e in inv["entries"].as_array().unwrap() {
        let newest = e["newest"].as_u64().unwrap();
        assert_eq!(
            text(&e["newest_date"]),
            moai_cli::hygiene::utc_date(newest),
            "{e}"
        );
    }
}

#[test]
fn inventory_a_folder_read_only_at_its_top_level_is_not_measured_instead_of_zero() {
    let fx = fixture();
    let inv = inventory(&fx, &[]);
    // `releases/v1/bin` is below the top level, which the plain run never reads.
    let e = entry(&inv, "releases");
    assert_eq!(e["measured"], false, "{e}");
    assert!(e["bytes"].is_null(), "{e}");
    assert_eq!(e["seen_bytes"], 0, "{e}");
    // A folder with files only is read whole, so its size is a measured one.
    let e = entry(&inv, "handoffs");
    assert_eq!(
        (e["measured"].as_bool(), e["bytes"].as_u64()),
        (Some(true), Some(512))
    );
    // A secret folder is not entered: no size, and nothing seen to report.
    let e = entry(&inv, "secrets");
    assert!(e["bytes"].is_null() && e.get("seen_bytes").is_none(), "{e}");
    // The kind row of a folder not read whole carries no size and no count either.
    let row = kind(&inv, "worktrees").unwrap();
    assert_eq!(row["measured"], false, "{row}");
    assert!(row["bytes"].is_null() && row["count"].is_null(), "{row}");
    assert!(
        row["seen_bytes"].is_u64() && row["seen_count"].is_u64(),
        "{row}"
    );
    let row = kind(&inv, "reports").unwrap();
    assert_eq!(
        (row["measured"].as_bool(), row["bytes"].as_u64()),
        (Some(true), Some(4096))
    );
    assert!(
        inv["next"].to_string().contains("--measure"),
        "{}",
        inv["next"]
    );
}

#[test]
fn inventory_measure_sums_every_subfolder() {
    let fx = fixture();
    let inv = inventory(&fx, &["--measure"]);
    for (name, bytes) in [
        ("releases", 800),
        ("worktrees", 300),
        ("build", 900),
        ("claude-profiles", 64),
        ("evidence", 700),
        ("run", 10),
    ] {
        let e = entry(&inv, name);
        assert_eq!(
            (e["measured"].as_bool(), e["bytes"].as_u64()),
            (Some(true), Some(bytes)),
            "{name}: {e}"
        );
    }
    let row = kind(&inv, "worktrees").unwrap();
    assert_eq!(
        (row["count"].as_u64(), row["bytes"].as_u64()),
        (Some(1), Some(300))
    );
}

#[test]
fn inventory_measure_out_of_time_leaves_folders_unmeasured_not_zero() {
    let fx = fixture();
    let inv = inventory(&fx, &["--measure", "--time-limit-secs", "0"]);
    for name in [
        "reports",
        "evidence",
        "releases",
        "worktrees",
        "build",
        "claude-profiles",
    ] {
        let e = entry(&inv, name);
        assert_eq!(e["measured"], false, "{name}: {e}");
        assert!(e["bytes"].is_null(), "{name}: {e}");
        assert_eq!(e["over_limit"], true, "{name}: {e}");
    }
    assert_eq!(inv["reports_check"]["measured"], false, "{inv}");
    assert!(
        inv["next"].to_string().contains("--time-limit-secs"),
        "{}",
        inv["next"]
    );
}

/// A home whose only entry is `reports`, with `files` of the given sizes below it.
fn reports_home(files: &[(&str, usize)]) -> Fx {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let moai = home.join(MOAI);
    for (name, bytes) in files {
        put(&moai.join("reports").join(name), *bytes);
    }
    Fx {
        _tmp: tmp,
        home,
        moai,
    }
}

#[test]
fn inventory_counts_the_reports_files_that_do_not_belong_with_example_paths() {
    let fx = reports_home(&[
        ("loose.md", 10),
        ("loose.py", 10),
        ("p/notes.md", 10),
        ("p/shot.png", 10),
        ("p/run.sh", 10),
        ("p/tool.rs", 10),
        ("p/deploy.pem", 10),
        ("p/secrets/token", 10),
        ("p/big.jsonl", 2000),
        ("p/small.log", 10),
    ]);
    let inv = inventory(&fx, &["--threshold", "logs.file_mib=0.001"]);
    let check = &inv["reports_check"];
    for (group, want) in [
        (
            "code",
            vec!["reports/loose.py", "reports/p/run.sh", "reports/p/tool.rs"],
        ),
        (
            "key_like",
            vec!["reports/p/deploy.pem", "reports/p/secrets"],
        ),
        ("large_log", vec!["reports/p/big.jsonl"]),
        (
            "outside_project",
            vec!["reports/loose.md", "reports/loose.py"],
        ),
    ] {
        assert_eq!(
            check[group]["count"].as_u64(),
            Some(want.len() as u64),
            "{group}: {check}"
        );
        assert_eq!(
            check[group]["examples"],
            serde_json::json!(want),
            "{group}: {check}"
        );
    }
    // The secret folder was not entered, so neither the folder nor the check is a whole reading.
    assert_eq!(check["measured"], false, "{check}");
    assert!(entry(&inv, "reports")["bytes"].is_null(), "{inv}");
    let next = inv["next"].to_string();
    assert!(next.contains("reports-move-plan"), "{next}");
}

#[test]
fn inventory_reports_check_gives_five_examples_and_is_absent_without_reports() {
    let names: Vec<String> = (1..=7).map(|n| format!("p/s{n}.sh")).collect();
    let files: Vec<(&str, usize)> = names.iter().map(|n| (n.as_str(), 1)).collect();
    let fx = reports_home(&files);
    let inv = inventory(&fx, &[]);
    let check = &inv["reports_check"];
    assert_eq!(check["measured"], true, "{check}");
    assert_eq!(check["code"]["count"], 7, "{check}");
    assert_eq!(
        check["code"]["examples"].as_array().unwrap().len(),
        5,
        "{check}"
    );
    assert_eq!(check["key_like"]["count"], 0, "{check}");
    let none = retired_tool_home();
    let inv = inventory(&none, &[]);
    assert!(inv["reports_check"].is_null(), "{inv}");
}

#[test]
fn inventory_says_the_dates_of_an_unmeasured_folder_are_of_what_was_read() {
    let fx = fixture();
    // A file beside the folder gives the `build` row an item that was read.
    put(&fx.moai.join("build/top.o"), 5);
    let inv = inventory(&fx, &[]);
    let e = entry(&inv, "releases");
    assert_eq!(e["newest_seen_only"], true, "{e}");
    assert!(
        text(&e["reason"]).contains("newest change is of what was read"),
        "{e}"
    );
    let e = entry(&inv, "handoffs");
    assert!(e.get("newest_seen_only").is_none(), "{e}");
    assert!(!text(&e["reason"]).contains("what was read"), "{e}");
    let row = kind(&inv, "build").unwrap();
    assert_eq!(row["measured"], false, "{row}");
    assert!(row["oldest"].is_null() && row["newest"].is_null(), "{row}");
    assert!(
        row["seen_oldest"].is_u64() && row["seen_newest"].is_u64(),
        "{row}"
    );
    let row = kind(&inv, "reports").unwrap();
    assert!(
        row["newest"].is_u64() && row.get("seen_newest").is_none(),
        "{row}"
    );
}

#[test]
fn inventory_asks_for_no_further_walk_where_only_a_secret_folder_is_unread() {
    let fx = reports_home(&[("p/notes.md", 10), ("p/secrets/token", 8)]);
    let plain = inventory(&fx, &[]);
    let next = plain["next"].to_string();
    assert!(next.contains("secret folder"), "{next}");
    assert!(!next.contains("--measure"), "{next}");
    put(&fx.moai.join("build/b1/vault/entry"), 8);
    let inv = inventory(&fx, &["--measure"]);
    assert!(entry(&inv, "build")["bytes"].is_null(), "{inv}");
    let next = inv["next"].to_string();
    assert!(next.contains("secret folder"), "{next}");
    assert!(
        !next.contains("--time-limit-secs") && !next.contains("--entry-limit"),
        "{next}"
    );
}

/// The vault and every secret folder below a walked folder are never entered: listing one would
/// kill the process.
#[cfg(target_os = "macos")]
#[test]
fn inventory_enters_no_secret_folder_and_not_the_vault() {
    use std::os::unix::process::ExitStatusExt;
    let fx = fixture();
    fs::set_permissions(fx.moai.join("secrets"), fs::Permissions::from_mode(0o755)).unwrap();
    for file in [
        "vault/entry",
        "secrets/token",
        "reports/projA/secrets/token",
        "releases/v1/credentials-old/token",
        "build/b1/vault/entry",
    ] {
        put(&fx.moai.join(file), 8);
    }
    let top: Vec<PathBuf> = ["vault", "secrets"]
        .iter()
        .map(|n| fx.moai.join(n))
        .collect();
    let mut every = top.clone();
    every.extend(
        [
            "reports/projA/secrets",
            "releases/v1/credentials-old",
            "build/b1/vault",
        ]
        .iter()
        .map(|n| fx.moai.join(n)),
    );
    for p in &every {
        let out = killed_on_open(&every, "/bin/ls", &[p.to_str().unwrap()]);
        assert_eq!(out.status.signal(), Some(9), "{}: {out:?}", p.display());
    }
    let home = fx.home.to_str().unwrap();
    for (denied, args) in [
        (&every, vec!["tidy-inventory", home]),
        (&every, vec!["tidy-inventory", home, "--measure"]),
        (&top, vec!["tidy-plan", home]),
    ] {
        let out = killed_on_open(denied, BIN, &args);
        assert!(
            out.status.success(),
            "{args:?} was stopped (signal {:?}): {}",
            out.status.signal(),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let inv = inventory(&fx, &["--measure"]);
    let e = entry(&inv, "vault");
    assert_eq!(e["class"], "protected", "{e}");
    assert!(e["bytes"].is_null() && e.get("files").is_none(), "{e}");
    let e = entry(&inv, "releases");
    assert!(e["bytes"].is_null(), "a part was not entered: {e}");
}

/// Sets one fixed time on `p` and everything under it (children first).
fn stamp_tree(p: &Path, t: SystemTime) {
    if p.is_dir() {
        for e in fs::read_dir(p).unwrap() {
            stamp_tree(&e.unwrap().path(), t);
        }
    }
    set_mtime(p, t);
}

/// The candidates and the digest of `tidy-plan` are pinned for one home with fixed times: what
/// the inventory learns to measure or to skip never reaches the plan the delete command uses.
#[test]
fn plan_candidates_and_digest_do_not_follow_the_inventory_measure() {
    const THEN: u64 = 1_577_836_800;
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let moai = home.join(MOAI);
    put(&moai.join("reports/p/a.md"), 100);
    put(&moai.join("reports/p/secrets/token"), 8);
    put(&moai.join("cache/top"), 50);
    put(&moai.join("cache/v1/bin"), 800);
    put(&moai.join("vault/entry"), 8);
    fs::create_dir_all(moai.join("rescue")).unwrap();
    stamp_tree(&moai, SystemTime::UNIX_EPOCH + Duration::from_secs(THEN));
    let fx = Fx {
        _tmp: tmp,
        home,
        moai,
    };
    let p = plan(&fx, &["--threshold", "reports.max_files=0"]);
    let want = [
        ("cache", "archive", "retired_tool_archive", 50),
        ("rescue", "delete", "retired_tool_empty", 0),
        ("reports/p/a.md", "archive", "reports_age", 100),
        ("reports/p/secrets/token", "archive", "reports_age", 8),
    ];
    let got: Vec<(&str, &str, &str, u64)> = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] != "keep")
        .map(|i| {
            (
                text(&i["path"]),
                text(&i["action"]),
                text(&i["rule"]),
                i["bytes"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(got, want);
    let lines: String = want
        .iter()
        .map(|(path, action, rule, bytes)| format!("{path}\t{action}\t{rule}\t{bytes}\t{THEN}\n"))
        .collect();
    assert_eq!(text(&p["digest"]), moai_cli::digest(lines.as_bytes()));
    let refused = run(&["tidy-plan", fx.home.to_str().unwrap(), "--measure"]);
    assert!(!refused.ok, "tidy-plan takes no --measure");
}

// ----------------------------------------------------------------- readonly_

/// Path, kind, length, mode, mtime and link target of every entry under `p`, never opened.
fn snapshot(p: &Path, out: &mut Vec<String>) {
    let md = fs::symlink_metadata(p).unwrap();
    let mtime = md
        .modified()
        .unwrap()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap();
    let link = if md.file_type().is_symlink() {
        fs::read_link(p).unwrap().display().to_string()
    } else {
        String::new()
    };
    out.push(format!(
        "{} {:?} {} {:o} {} {}",
        p.display(),
        md.file_type(),
        md.len(),
        md.permissions().mode(),
        mtime.as_nanos(),
        link
    ));
    if md.is_dir() && md.permissions().mode() & 0o500 == 0o500 {
        let mut kids: Vec<_> = fs::read_dir(p)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        kids.sort();
        for k in kids {
            snapshot(&k, out);
        }
    }
}

fn snap(dir: &Path) -> Vec<String> {
    let mut v = Vec::new();
    snapshot(dir, &mut v);
    v
}

#[test]
fn readonly_both_operations_leave_the_home_the_memory_index_and_the_path_commands_alone() {
    let fx = fixture();
    let mem = fx.home.join("mem");
    fs::create_dir_all(&mem).unwrap();
    let idx = memory_file(&mem, "MEMORY.md", 170, 10);
    // `claude` and `git` stand-ins that record every call.
    let tools = TempDir::new().unwrap();
    let bin = fs::canonicalize(tools.path()).unwrap().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = bin.join("calls.log");
    for name in ["claude", "git"] {
        let script = bin.join(name);
        fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"{name} $*\" >> \"{}\"\nexit 0\n",
                log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = common::git::path_env_with(&[&bin]);
    let before = snap(&fx.home);
    for (op, extra) in [
        ("tidy-inventory", None),
        ("tidy-inventory", Some("--measure")),
        ("tidy-plan", None),
    ] {
        let mut args = vec![
            op,
            fx.home.to_str().unwrap(),
            "--memory-index",
            idx.to_str().unwrap(),
        ];
        args.extend(extra);
        let out = run_with(Some(Path::new(&path)), &args);
        assert!(out.ok, "{op} {extra:?}: {} {}", out.stdout, out.stderr);
    }
    assert_eq!(snap(&fx.home), before, "nothing in the home changed");
    let calls = fs::read_to_string(&log).unwrap_or_default();
    assert!(!calls.contains("claude"), "claude must not run: {calls}");
    for l in calls.lines() {
        let sub = l.split_whitespace().nth(1).unwrap_or("");
        assert!(
            ["status", "rev-parse", "log", "diff", "show", "branch"].contains(&sub)
                || l.starts_with("git worktree list"),
            "a git call that may write: {l}"
        );
    }
}

// -------------------------------------------------------------------- help_

#[test]
fn help_the_operations_say_they_write_nothing() {
    // The operations document fragments check retired with the binary's `operations_doc` module,
    // whose subject went private (SPEC-20261202-internal-docs-private).
    for op in ["tidy-inventory", "tidy-plan"] {
        let out = run(&[op, "--help"]);
        assert!(out.ok, "{op}: {}", out.stderr);
        assert!(
            out.stdout.contains("Writes nothing"),
            "{op}: {}",
            out.stdout
        );
    }
    let out = run(&["tidy-inventory", "--help"]);
    assert!(out.stdout.contains("--measure"), "{}", out.stdout);
}

#[test]
fn help_apply_and_restore_say_what_they_change() {
    for (op, words) in [
        (
            "tidy-apply",
            ["--confirm", "--permission-reference", "--pick", "Removes"],
        ),
        (
            "tidy-restore",
            [
                "--archive",
                "--permission-reference",
                "--pick",
                "overwrites",
            ],
        ),
    ] {
        let out = run(&[op, "--help"]);
        assert!(out.ok, "{op}: {}", out.stderr);
        for w in words {
            assert!(out.stdout.contains(w), "{op} lacks {w}: {}", out.stdout);
        }
    }
}

// ---------------------------------------------- SPEC-20261126-home-tidy-apply

/// The permission reference the tests hand to the operations that write.
const PERMIT: &str = "test:picked";
/// Lowers the report file count so the old reports of the fixture are offered.
const OVER: [&str; 2] = ["--threshold", "reports.max_files=0"];

fn all(out: &Out) -> String {
    format!("{}{}", out.stdout, out.stderr)
}

fn token(fx: &Fx) -> String {
    text(&plan(fx, &OVER)["digest"]).to_string()
}

/// `tidy-apply` over the fixture with the given picks, confirm token and permission reference.
fn apply_args(fx: &Fx, picks: &[&str], confirm: &str, permit: &str) -> Vec<String> {
    let mut args = vec![
        "tidy-apply".to_string(),
        fx.home.display().to_string(),
        "--confirm".to_string(),
        confirm.to_string(),
        "--permission-reference".to_string(),
        permit.to_string(),
    ];
    for p in picks {
        args.push("--pick".to_string());
        args.push((*p).to_string());
    }
    args.extend(OVER.iter().map(|s| s.to_string()));
    args
}

fn restore_args(fx: &Fx, stamp: &str, picks: &[&str], permit: &str) -> Vec<String> {
    let mut args = vec![
        "tidy-restore".to_string(),
        fx.home.display().to_string(),
        "--archive".to_string(),
        stamp.to_string(),
        "--permission-reference".to_string(),
        permit.to_string(),
    ];
    for p in picks {
        args.push("--pick".to_string());
        args.push((*p).to_string());
    }
    args
}

fn call(args: &[String]) -> Out {
    run(&args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Applies the picks with the token of a fresh plan and returns the result.
fn applied(fx: &Fx, picks: &[&str]) -> Value {
    result(&call(&apply_args(fx, picks, &token(fx), PERMIT)))
}

fn read_json(p: &Path) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap()
}

fn mode_of(p: &Path) -> u32 {
    fs::symlink_metadata(p).unwrap().permissions().mode() & 0o7777
}

/// The archive folder of the item `path` in an apply answer.
fn item_dir(answer: &Value, path: &str) -> PathBuf {
    PathBuf::from(text(&answer["archive_root"])).join(text(&item(answer, path)["archive_item"]))
}

/// The fixture with a nested folder, an empty folder and files of distinct modes in `run`.
fn apply_fixture() -> Fx {
    let fx = fixture();
    put(&fx.moai.join("run/deep/tool.sh"), 300);
    fs::create_dir_all(fx.moai.join("run/deep/empty")).unwrap();
    for (p, mode) in [
        ("run/deep/tool.sh", 0o750),
        ("run/pid", 0o600),
        ("run/deep/empty", 0o750),
    ] {
        fs::set_permissions(fx.moai.join(p), fs::Permissions::from_mode(mode)).unwrap();
    }
    age_tree(&fx.moai.join("run"), 400);
    fx
}

/// Every file below `p` as `(path below p, bytes)`, in path order.
fn contents(p: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(root: &Path, p: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        if fs::symlink_metadata(p).unwrap().is_dir() {
            let mut kids: Vec<_> = fs::read_dir(p)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            kids.sort();
            for k in kids {
                walk(root, &k, out);
            }
        } else {
            out.push((
                p.strip_prefix(root).unwrap().to_path_buf(),
                fs::read(p).unwrap(),
            ));
        }
    }
    let mut out = Vec::new();
    walk(p, p, &mut out);
    out
}

// ------------------------------------------------------------------- apply_

#[test]
fn apply_runs_only_the_picked_items_and_leaves_the_rest() {
    let fx = apply_fixture();
    let old1 = snap(&fx.moai.join("reports/projA/old1.md"));
    let rescue = snap(&fx.moai.join("rescue"));
    let r = applied(&fx, &["run", "reports/projA/old2.md"]);
    assert_eq!(r["state"], "committed", "{r}");
    assert_eq!(item(&r, "run")["state"], "archived", "{r}");
    assert_eq!(item(&r, "reports/projA/old2.md")["state"], "archived");
    assert_eq!(r["items"].as_array().unwrap().len(), 2, "{r}");
    assert!(!fx.moai.join("run").exists());
    assert!(!fx.moai.join("reports/projA/old2.md").exists());
    assert_eq!(snap(&fx.moai.join("reports/projA/old1.md")), old1);
    assert_eq!(snap(&fx.moai.join("rescue")), rescue);
    assert!(fx.moai.join("reports/projA/new.md").exists());
}

#[test]
fn apply_refuses_before_any_write_and_names_the_cause() {
    let fx = apply_fixture();
    let good = token(&fx);
    let cases: [(&[&str], &str, &str, &str); 6] = [
        (&[], &good, PERMIT, "no item is picked"),
        (&["run", "nope"], &good, PERMIT, "`nope`"),
        (&["run", "mystery"], &good, PERMIT, "`mystery`"),
        (&["run"], "sha256:00", PERMIT, "digest"),
        (&["run"], &good, "", "permission reference"),
        (&["run"], &good, "placeholder", "permission reference"),
    ];
    let before = snap(&fx.home);
    for (picks, confirm, permit, cause) in cases {
        let out = call(&apply_args(&fx, picks, confirm, permit));
        assert!(!out.ok, "{cause}: {}", all(&out));
        assert!(all(&out).contains(cause), "{cause}: {}", all(&out));
        assert_eq!(snap(&fx.home), before, "{cause}: the home changed");
    }
    // The token of an earlier plan does not run a changed folder.
    put(&fx.moai.join("run/later"), 5);
    let before = snap(&fx.home);
    let out = call(&apply_args(&fx, &["run"], &good, PERMIT));
    assert!(!out.ok && all(&out).contains("digest"), "{}", all(&out));
    assert_eq!(snap(&fx.home), before);
}

#[test]
fn apply_refuses_an_archive_folder_that_is_a_link_or_a_file() {
    for case in ["link_outside", "link_inside", "file"] {
        let fx = apply_fixture();
        let elsewhere = fx.home.join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        match case {
            "link_outside" => symlink(&elsewhere, fx.moai.join("archive")).unwrap(),
            // A directory handle would follow this one: only the operation's own check stops it.
            "link_inside" => symlink("handoffs", fx.moai.join("archive")).unwrap(),
            _ => put(&fx.moai.join("archive"), 3),
        }
        let good = token(&fx);
        let before = snap(&fx.home);
        let out = call(&apply_args(&fx, &["run"], &good, PERMIT));
        assert!(!out.ok, "{case}: {}", all(&out));
        assert!(all(&out).contains("archive"), "{case}: {}", all(&out));
        assert_eq!(snap(&fx.home), before, "{case}");
    }
}

#[test]
fn apply_refuses_a_moai_folder_that_is_a_link() {
    let fx = apply_fixture();
    let good = token(&fx);
    let real = fx.home.join("real");
    fs::rename(&fx.moai, &real).unwrap();
    // A relative link: a handle of the home would follow it.
    symlink("real", &fx.moai).unwrap();
    let before = snap(&fx.home);
    let out = call(&apply_args(&fx, &["run"], &good, PERMIT));
    assert!(!out.ok && all(&out).contains("link"), "{}", all(&out));
    assert_eq!(snap(&fx.home), before);
    // The fixture restores modes below `moai`; give it the real folder back.
    fs::remove_file(&fx.moai).unwrap();
    fs::rename(&real, &fx.moai).unwrap();
}

// ----------------------------------------------------------------- archive_

#[test]
fn archive_writes_a_private_list_of_every_file_before_the_original_goes() {
    let fx = apply_fixture();
    let tool_mtime = fs::metadata(fx.moai.join("run/deep/tool.sh"))
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap();
    let r = applied(&fx, &["run"]);
    let root = PathBuf::from(text(&r["archive_root"]));
    assert_eq!(root.parent().unwrap(), fx.moai.join("archive"));
    assert_eq!(root.file_name().unwrap().to_str(), r["archive"].as_str());
    let dir = item_dir(&r, "run");
    assert_eq!(mode_of(&fx.moai.join("archive")), 0o700);
    assert_eq!(mode_of(&root), 0o700);
    assert_eq!(mode_of(&dir), 0o700);
    for f in ["list.json", "data.tar.gz"] {
        assert_eq!(mode_of(&dir.join(f)), 0o600, "{f}");
    }
    assert_eq!(mode_of(&root.join("receipt.json")), 0o600);
    let list = read_json(&dir.join("list.json"));
    assert_eq!(list["item"], "run", "{list}");
    assert_eq!(list["compression"], "gzip", "{list}");
    let rows = list["entries"].as_array().unwrap();
    let mut paths: Vec<&str> = rows.iter().map(|e| text(&e["path"])).collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "run",
            "run/deep",
            "run/deep/empty",
            "run/deep/tool.sh",
            "run/pid"
        ]
    );
    let tool = rows
        .iter()
        .find(|e| e["path"] == "run/deep/tool.sh")
        .unwrap();
    assert_eq!(tool["type"], "file", "{tool}");
    assert_eq!(tool["bytes"], 300, "{tool}");
    assert_eq!(tool["mode"], 0o750, "{tool}");
    assert_eq!(tool["sha256"], moai_cli::digest(&[b'x'; 300]), "{tool}");
    assert_eq!(tool["mtime_secs"], tool_mtime.as_secs(), "{tool}");
    assert!(!fx.moai.join("run").exists());
    // A gzip stream.
    let data = fs::read(dir.join("data.tar.gz")).unwrap();
    assert_eq!(&data[..2], &[0x1f, 0x8b]);
}

// --------------------------------------------------------------- protected_

#[test]
fn protected_items_with_a_secret_name_a_link_or_a_pipe_are_skipped_whole() {
    let fx = fixture();
    let outside = fx.home.join("outside");
    put(&outside.join("key.txt"), 16);
    put(&fx.moai.join("cache/a"), 5);
    put(&fx.moai.join("cache/deep/.env"), 5);
    fs::set_permissions(
        fx.moai.join("cache/deep/.env"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    put(&fx.moai.join("run/b"), 5);
    symlink(outside.join("key.txt"), fx.moai.join("run/link")).unwrap();
    put(&fx.moai.join("scratch/c"), 5);
    assert!(Command::new("mkfifo")
        .arg(fx.moai.join("scratch/pipe"))
        .status()
        .unwrap()
        .success());
    put(&fx.moai.join("reports/projA/.env"), 5);
    set_age(&fx.moai.join("reports/projA/.env"), 300);
    // A report below a secret-named folder.
    put(&fx.moai.join("reports/secrets/old.md"), 5);
    set_age(&fx.moai.join("reports/secrets/old.md"), 300);
    // A file that cannot be read.
    put(&fx.moai.join("tmp-x/locked"), 5);
    fs::set_permissions(
        fx.moai.join("tmp-x/locked"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let picks = [
        "cache",
        "run",
        "scratch",
        "reports/projA/.env",
        "reports/secrets/old.md",
        "tmp-x",
    ];
    let kept =
        |fx: &Fx| -> Vec<Vec<String>> { picks.iter().map(|p| snap(&fx.moai.join(p))).collect() };
    let before = kept(&fx);
    let away = snap(&outside);
    let r = applied(&fx, &picks);
    assert_eq!(r["state"], "partial", "{r}");
    for (path, reason) in [
        ("cache", "secret_name"),
        ("run", "link"),
        ("scratch", "special_file"),
        ("reports/projA/.env", "secret_name"),
        ("reports/secrets/old.md", "secret_name"),
        ("tmp-x", "unreadable"),
    ] {
        let i = item(&r, path);
        assert_eq!(i["state"], "skipped", "{path}: {i}");
        assert!(text(&i["reason"]).starts_with(reason), "{path}: {i}");
    }
    assert_eq!(kept(&fx), before);
    assert_eq!(snap(&outside), away);
}

/// AC-3 (REQ-5, leader decision 10422): private key and credential file names are secret-shaped
/// too. The inventory protects them, and an item that holds one is skipped whole: nothing of it
/// is archived or removed.
#[test]
fn protected_private_key_names_skip_their_item_whole() {
    let fx = fixture();
    put(&fx.moai.join("deploy.pem"), 5);
    put(&fx.moai.join("cache/certs/deploy.pem"), 5);
    put(&fx.moai.join("run/keys/id_ed25519"), 5);
    put(&fx.moai.join("scratch/.netrc"), 5);
    fs::set_permissions(
        fx.moai.join("scratch/.netrc"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    put(&fx.moai.join("reports/projA/server.key"), 5);
    set_age(&fx.moai.join("reports/projA/server.key"), 300);
    let inv = inventory(&fx, &[]);
    let e = entry(&inv, "deploy.pem");
    assert_eq!(e["class"], "protected", "{e}");
    assert_eq!(e["reason"], "secret_name", "{e}");
    let picks = ["cache", "run", "scratch", "reports/projA/server.key"];
    let kept =
        |fx: &Fx| -> Vec<Vec<String>> { picks.iter().map(|p| snap(&fx.moai.join(p))).collect() };
    let before = kept(&fx);
    let r = applied(&fx, &picks);
    for path in picks {
        let i = item(&r, path);
        assert_eq!(i["state"], "skipped", "{path}: {i}");
        assert!(text(&i["reason"]).starts_with("secret_name"), "{path}: {i}");
        assert!(i["archive_item"].is_null(), "{path}: {i}");
    }
    assert_eq!(kept(&fx), before);
    // Nothing was archived: no list and no data file anywhere below the archive folder.
    let archive = fx.moai.join("archive");
    if archive.exists() {
        for (file, _) in contents(&archive) {
            let name = file.file_name().unwrap().to_str().unwrap();
            assert!(!["list.json", "data.tar.gz"].contains(&name), "{file:?}");
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn protected_private_keys_are_never_opened_by_the_apply() {
    let fx = fixture();
    let keys = [
        "cache/certs/deploy.pem",
        "run/keys/id_ed25519",
        "scratch/.netrc",
    ];
    for key in keys {
        put(&fx.moai.join(key), 5);
    }
    let denied: Vec<PathBuf> = keys.iter().map(|k| fx.moai.join(k)).collect();
    let args = apply_args(&fx, &["cache", "run", "scratch"], &token(&fx), PERMIT);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = killed_on_open(&denied, BIN, &args);
    assert!(
        out.status.success(),
        "signal {:?}: {}",
        std::os::unix::process::ExitStatusExt::signal(&out.status),
        String::from_utf8_lossy(&out.stderr)
    );
    for key in keys {
        assert!(fx.moai.join(key).exists(), "{key}");
    }
}

#[test]
fn protected_an_item_the_plan_keeps_cannot_be_picked() {
    let fx = apply_fixture();
    // `releases` is kept by the plan (go run data), so the apply refuses the pick.
    let p = plan(&fx, &OVER);
    assert_eq!(p["partial"], false, "{p}");
    assert_eq!(item(&p, "releases")["action"], "keep", "{p}");
    let args = apply_args(&fx, &["releases"], text(&p["digest"]), PERMIT);
    let before = snap(&fx.home);
    let out = call(&args);
    assert!(!out.ok && all(&out).contains("`releases`"), "{}", all(&out));
    assert_eq!(snap(&fx.home), before);
}

#[test]
fn an_apply_against_a_plan_the_walk_could_not_finish_is_refused_whole() {
    let fx = apply_fixture();
    // The entry limit stops the walk, so the plan is partial and has no digest to confirm.
    let p = plan(&fx, &[OVER[0], OVER[1], "--entry-limit", "1"]);
    assert_eq!(p["partial"], true, "{p}");
    assert!(p["digest"].is_null(), "{p}");
    let mut args = apply_args(&fx, &["run"], &token(&fx), PERMIT);
    args.extend(["--entry-limit".to_string(), "1".to_string()]);
    let before = snap(&fx.home);
    let out = call(&args);
    assert!(
        !out.ok && all(&out).contains("partial") && all(&out).contains("nothing applied"),
        "{}",
        all(&out)
    );
    assert_eq!(snap(&fx.home), before);
}

#[cfg(target_os = "macos")]
#[test]
fn protected_files_are_never_opened_by_the_apply() {
    let fx = fixture();
    let outside = fx.home.join("outside");
    put(&outside.join("key.txt"), 16);
    put(&fx.moai.join("cache/deep/.env"), 5);
    put(&fx.moai.join("run/b"), 5);
    symlink(outside.join("key.txt"), fx.moai.join("run/link")).unwrap();
    let denied = [fx.moai.join("cache/deep/.env"), outside.clone()];
    let args = apply_args(&fx, &["cache", "run"], &token(&fx), PERMIT);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = killed_on_open(&denied, BIN, &args);
    assert!(
        out.status.success(),
        "signal {:?}: {}",
        std::os::unix::process::ExitStatusExt::signal(&out.status),
        String::from_utf8_lossy(&out.stderr)
    );
}

// ------------------------------------------------------------------- inuse_

#[test]
fn inuse_a_go_session_that_may_be_live_keeps_the_retired_items() {
    let live = format!("[{{\"pid\": {}}}]", std::process::id());
    for (registry, reason) in [(live.as_str(), "in_use"), ("not json", "in_use_unknown")] {
        let fx = apply_fixture();
        fs::create_dir_all(fx.moai.join("state")).unwrap();
        fs::write(fx.moai.join("state/active-sessions.json"), registry).unwrap();
        let run_before = snap(&fx.moai.join("run"));
        let r = applied(&fx, &["run", "rescue", "reports/projA/old2.md"]);
        for path in ["run", "rescue"] {
            let i = item(&r, path);
            assert_eq!(i["state"], "skipped", "{reason}: {i}");
            assert_eq!(i["reason"], reason, "{i}");
        }
        assert_eq!(
            item(&r, "reports/projA/old2.md")["state"],
            "archived",
            "{r}"
        );
        assert_eq!(snap(&fx.moai.join("run")), run_before);
        assert!(fx.moai.join("rescue").is_dir());
    }
}

// -------------------------------------------------------------------- kept_

#[test]
fn kept_go_run_data_is_listed_as_kept_and_cannot_be_picked() {
    let fx = fixture();
    put(&fx.moai.join("backups/b.tar"), 9);
    put(&fx.moai.join("user-assets.json"), 9);
    let p = plan(&fx, &[]);
    for name in ["releases", "db", "backups", "user-assets.json"] {
        let i = item(&p, name);
        assert_eq!(i["action"], "keep", "{name}: {i}");
        assert!(text(&i["reason"]).contains("go_run_data_kept"), "{i}");
        let before = snap(&fx.home);
        let out = call(&apply_args(&fx, &[name], &token(&fx), PERMIT));
        assert!(!out.ok, "{name}: {}", all(&out));
        assert!(all(&out).contains(name), "{}", all(&out));
        assert_eq!(snap(&fx.home), before, "{name}");
    }
}

// ------------------------------------------------------------------ delete_

#[test]
fn delete_removes_the_empty_retired_folder_and_archives_nothing_for_it() {
    let fx = fixture();
    let r = applied(&fx, &["rescue"]);
    assert_eq!(r["state"], "committed", "{r}");
    let i = item(&r, "rescue");
    assert_eq!(i["action"], "delete", "{i}");
    assert_eq!(i["state"], "deleted", "{i}");
    assert!(!fx.moai.join("rescue").exists());
    let names: Vec<_> = fs::read_dir(text(&r["archive_root"]))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["receipt.json"], "{names:?}");
}

// ----------------------------------------------------------------- restore_

#[test]
fn restore_puts_back_the_same_bytes_modes_and_times() {
    let fx = apply_fixture();
    let run = fx.moai.join("run");
    let report = fx.moai.join("reports/projA/old2.md");
    let before = (snap(&run), contents(&run));
    let report_before = (snap(&report), fs::read(&report).unwrap());
    let stamp = text(&applied(&fx, &["run", "reports/projA/old2.md"])["archive"]).to_string();
    let r = result(&call(&restore_args(&fx, &stamp, &[], PERMIT)));
    assert_eq!(r["state"], "restored", "{r}");
    assert_eq!(item(&r, "run")["state"], "restored", "{r}");
    assert_eq!((snap(&run), contents(&run)), before);
    assert_eq!((snap(&report), fs::read(&report).unwrap()), report_before);
    // The archive is kept.
    let archive = fx.moai.join("archive").join(&stamp);
    assert!(archive.join("receipt.json").exists());
}

#[test]
fn restore_runs_only_the_picked_item() {
    let fx = apply_fixture();
    let stamp = text(&applied(&fx, &["run", "reports/projA/old2.md"])["archive"]).to_string();
    let r = result(&call(&restore_args(
        &fx,
        &stamp,
        &["reports/projA/old2.md"],
        PERMIT,
    )));
    assert_eq!(r["items"].as_array().unwrap().len(), 1, "{r}");
    assert!(fx.moai.join("reports/projA/old2.md").exists());
    assert!(!fx.moai.join("run").exists());
}

#[test]
fn restore_names_what_exists_and_fills_only_what_is_missing() {
    let fx = apply_fixture();
    let stamp = text(&applied(&fx, &["run"])["archive"]).to_string();
    // As after a removal that stopped half way: one file is still there, with newer bytes.
    put(&fx.moai.join("run/pid"), 3);
    let r = result(&call(&restore_args(&fx, &stamp, &[], PERMIT)));
    assert_eq!(r["state"], "partial", "{r}");
    let i = item(&r, "run");
    assert_eq!(i["existing"], serde_json::json!(["run", "run/pid"]), "{i}");
    assert_eq!(fs::read(fx.moai.join("run/pid")).unwrap(), b"xxx");
    assert_eq!(
        fs::read(fx.moai.join("run/deep/tool.sh")).unwrap().len(),
        300
    );
}

#[test]
fn restore_writes_nothing_of_an_item_whose_list_or_archive_does_not_check() {
    for damage in [
        "escape",
        "secret",
        "missing_row",
        "flipped_byte",
        "missing_list",
        "linked_data",
    ] {
        let fx = apply_fixture();
        let r = applied(&fx, &["run"]);
        let stamp = text(&r["archive"]).to_string();
        let dir = item_dir(&r, "run");
        let mut list = read_json(&dir.join("list.json"));
        let rows = list["entries"].as_array_mut().unwrap();
        let file = rows.iter().position(|e| e["path"] == "run/pid").unwrap();
        match damage {
            "escape" => rows[file]["path"] = "run/../../escaped".into(),
            "secret" => rows[file]["path"] = "run/.env".into(),
            "missing_row" => {
                rows.remove(file);
            }
            "flipped_byte" => flip(&dir.join("data.tar.gz")),
            _ => {}
        }
        fs::write(dir.join("list.json"), serde_json::to_vec(&list).unwrap()).unwrap();
        match damage {
            "missing_list" => fs::remove_file(dir.join("list.json")).unwrap(),
            "linked_data" => {
                let copy = fx.home.join("data.copy");
                fs::rename(dir.join("data.tar.gz"), &copy).unwrap();
                symlink(&copy, dir.join("data.tar.gz")).unwrap();
            }
            _ => {}
        }
        let before = snap(&fx.home);
        let r = result(&call(&restore_args(&fx, &stamp, &[], PERMIT)));
        assert_eq!(r["state"], "partial", "{damage}: {r}");
        assert_eq!(item(&r, "run")["state"], "failed", "{damage}: {r}");
        assert_eq!(snap(&fx.home), before, "{damage}: something was written");
    }
}

#[test]
fn restore_follows_no_link_that_took_the_place_of_a_parent() {
    for inside in [false, true] {
        let fx = apply_fixture();
        let stamp = text(&applied(&fx, &["reports/projA/old2.md"])["archive"]).to_string();
        let outside = fx.home.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::rename(fx.moai.join("reports/projA"), fx.home.join("moved")).unwrap();
        // A link to a sibling folder: a directory handle would follow it.
        let target = if inside {
            fs::create_dir_all(fx.moai.join("reports/projB")).unwrap();
            PathBuf::from("projB")
        } else {
            outside
        };
        symlink(target, fx.moai.join("reports/projA")).unwrap();
        let before = snap(&fx.home);
        let r = result(&call(&restore_args(&fx, &stamp, &[], PERMIT)));
        assert_eq!(r["state"], "partial", "{inside}: {r}");
        assert_eq!(item(&r, "reports/projA/old2.md")["state"], "failed", "{r}");
        assert_eq!(snap(&fx.home), before, "{inside}: something was written");
    }
}

#[test]
fn restore_refuses_a_bad_pick_stamp_or_permission_before_any_write() {
    let fx = apply_fixture();
    let stamp = text(&applied(&fx, &["run"])["archive"]).to_string();
    let before = snap(&fx.home);
    for (stamp, picks, permit, cause) in [
        (stamp.as_str(), vec!["nope"], PERMIT, "`nope`"),
        ("../reports", vec![], PERMIT, "archive"),
        ("20000101T000000Z", vec![], PERMIT, "archive"),
        (stamp.as_str(), vec![], "null", "permission reference"),
    ] {
        let out = call(&restore_args(&fx, stamp, &picks, permit));
        assert!(!out.ok, "{cause}: {}", all(&out));
        assert!(all(&out).contains(cause), "{cause}: {}", all(&out));
        assert_eq!(snap(&fx.home), before, "{cause}");
    }
    // An archive folder that is a link.
    let archive = fx.moai.join("archive");
    symlink(archive.join(&stamp), archive.join("20000101T000000Z")).unwrap();
    let before = snap(&fx.home);
    let out = call(&restore_args(&fx, "20000101T000000Z", &[], PERMIT));
    assert!(!out.ok && all(&out).contains("archive"), "{}", all(&out));
    assert_eq!(snap(&fx.home), before);
}

// ----------------------------------------------------------------- receipt_

#[test]
fn receipt_names_each_item_and_the_answer_has_the_free_bytes_without_any_command() {
    let fx = apply_fixture();
    let tools = TempDir::new().unwrap();
    let bin = fs::canonicalize(tools.path()).unwrap();
    let log = bin.join("calls.log");
    for name in ["claude", "git", "tar", "gzip", "df", "rm"] {
        let script = bin.join(name);
        fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"{name} $*\" >> \"{}\"\nexit 1\n",
                log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let args = apply_args(&fx, &["run", "rescue"], &token(&fx), PERMIT);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = result(&run_with(Some(&bin), &args));
    assert!(r["free_bytes"]["before"].is_u64(), "{r}");
    assert!(r["free_bytes"]["after"].is_u64(), "{r}");
    let receipt = read_json(&PathBuf::from(text(&r["archive_root"])).join("receipt.json"));
    assert_eq!(receipt["status"], "committed", "{receipt}");
    assert_eq!(receipt["permission_reference"], PERMIT, "{receipt}");
    assert_eq!(item(&receipt, "run")["state"], "archived", "{receipt}");
    assert_eq!(item(&receipt, "rescue")["state"], "deleted", "{receipt}");
    let stamp = text(&r["archive"]).to_string();
    let args = restore_args(&fx, &stamp, &[], PERMIT);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    result(&run_with(Some(&bin), &args));
    assert!(!log.exists(), "{}", fs::read_to_string(&log).unwrap());
}

// ------------------------------------------- a run changed half way (SPEC D-4)

/// Flips one byte in the middle of a file.
fn flip(p: &Path) {
    let mut data = fs::read(p).unwrap();
    let at = data.len() / 2;
    data[at] ^= 0xff;
    fs::write(p, data).unwrap();
}

/// `tidy-apply` through the library over the temporary home, with `at` called at each step.
fn stepped(fx: &Fx, picks: &[&str], at: &mut dyn FnMut(Step<'_>)) -> Value {
    let opts = moai_cli::tidy::Options::new(
        &[OVER[1].to_string()],
        Vec::new(),
        moai_cli::tidy::DEFAULT_ENTRY_LIMIT,
        moai_cli::tidy::DEFAULT_TIME_LIMIT_SECS,
    )
    .unwrap();
    let picks: Vec<String> = picks.iter().map(|p| (*p).to_string()).collect();
    let confirm = token(fx);
    let request = Request {
        picks: &picks,
        confirm: &confirm,
        permission: PERMIT,
    };
    apply_with(&fx.home, &opts, &request, at).unwrap()
}

#[test]
fn archive_a_changed_archive_or_source_removes_nothing_of_the_item() {
    for damage in ["flipped_byte", "changed_source", "removed_source"] {
        let fx = apply_fixture();
        let run = fx.moai.join("run");
        let mut then = None;
        let mut folder = PathBuf::new();
        let r = stepped(&fx, &["run", "reports/projA/old2.md"], &mut |step| {
            if let Step::Written { item: "run", dir } = step {
                folder = dir.to_path_buf();
                match damage {
                    "flipped_byte" => flip(&dir.join("data.tar.gz")),
                    "changed_source" => put(&run.join("pid"), 11),
                    _ => fs::remove_file(run.join("pid")).unwrap(),
                }
                then = Some((snap(&run), contents(&run)));
            }
        });
        assert_eq!(item(&r, "run")["state"], "failed", "{damage}: {r}");
        assert_eq!(r["state"], "partial", "{damage}: {r}");
        assert_eq!(
            Some((snap(&run), contents(&run))),
            then,
            "{damage}: the original changed"
        );
        // Only the unfinished files of this item are gone; the other item is archived.
        assert!(!folder.exists(), "{damage}: {}", folder.display());
        assert_eq!(item(&r, "reports/projA/old2.md")["state"], "archived");
        assert!(item_dir(&r, "reports/projA/old2.md")
            .join("data.tar.gz")
            .exists());
        let receipt = read_json(&folder.parent().unwrap().join("receipt.json"));
        assert_eq!(item(&receipt, "run")["state"], "failed", "{receipt}");
        assert_eq!(receipt["status"], "partial", "{receipt}");
    }
}

#[test]
fn archive_a_file_that_appears_after_the_listing_stays() {
    let fx = apply_fixture();
    let late = fx.moai.join("run/deep/late.txt");
    let r = stepped(&fx, &["run"], &mut |step| {
        if let Step::Written { .. } = step {
            put(&late, 4);
        }
    });
    assert_eq!(r["state"], "partial", "{r}");
    let i = item(&r, "run");
    assert_eq!(i["state"], "archived", "{i}");
    assert_eq!(
        i["left"],
        serde_json::json!(["run", "run/deep", "run/deep/late.txt"]),
        "{i}"
    );
    assert_eq!(fs::read(&late).unwrap(), b"xxxx");
    for gone in ["run/pid", "run/deep/tool.sh", "run/deep/empty"] {
        assert!(!fx.moai.join(gone).exists(), "{gone}");
    }
}

#[test]
fn archive_a_file_changed_just_before_its_removal_stays() {
    let fx = apply_fixture();
    let pid = fx.moai.join("run/pid");
    let r = stepped(&fx, &["run"], &mut |step| {
        if let Step::Removing { .. } = step {
            put(&pid, 11);
        }
    });
    assert_eq!(r["state"], "partial", "{r}");
    let i = item(&r, "run");
    assert_eq!(i["state"], "partly_removed", "{i}");
    assert_eq!(i["left"], serde_json::json!(["run", "run/pid"]), "{i}");
    assert_eq!(fs::read(&pid).unwrap().len(), 11);
    assert!(!fx.moai.join("run/deep").exists());
}

#[test]
fn protected_a_folder_swapped_for_a_link_is_not_followed_at_removal() {
    // A link out of the home, and one to a sibling folder that a directory handle would follow.
    for inside in [false, true] {
        let fx = apply_fixture();
        let target = if inside {
            fx.moai.join("run/copy")
        } else {
            fx.home.join("outside")
        };
        let deep = fx.moai.join("run/deep");
        let moved = fx.home.join("moved");
        let mut away = Vec::new();
        let r = stepped(&fx, &["run"], &mut |step| {
            if let Step::Removing { .. } = step {
                // The same names, bytes, mode and time as the listed ones.
                fs::rename(&deep, &moved).unwrap();
                put(&target.join("tool.sh"), 300);
                fs::set_permissions(target.join("tool.sh"), fs::Permissions::from_mode(0o750))
                    .unwrap();
                let time = fs::metadata(moved.join("tool.sh"))
                    .unwrap()
                    .modified()
                    .unwrap();
                fs::File::options()
                    .write(true)
                    .open(target.join("tool.sh"))
                    .unwrap()
                    .set_modified(time)
                    .unwrap();
                fs::create_dir_all(target.join("empty")).unwrap();
                let to = if inside {
                    PathBuf::from("copy")
                } else {
                    target.clone()
                };
                symlink(to, &deep).unwrap();
                away = snap(&target);
            }
        });
        assert_eq!(item(&r, "run")["state"], "partly_removed", "{inside}: {r}");
        assert_eq!(snap(&target), away, "{inside}");
        assert!(moved.join("tool.sh").exists() && moved.join("empty").exists());
        assert!(fs::symlink_metadata(&deep)
            .unwrap()
            .file_type()
            .is_symlink());
    }
}

#[test]
fn delete_keeps_a_folder_that_got_a_file_just_before_the_removal() {
    let fx = fixture();
    let new = fx.moai.join("rescue/new");
    let r = stepped(&fx, &["rescue"], &mut |step| {
        if let Step::Removing { .. } = step {
            put(&new, 2);
        }
    });
    assert_eq!(r["state"], "partial", "{r}");
    let i = item(&r, "rescue");
    assert_eq!(i["state"], "kept", "{i}");
    assert!(text(&i["reason"]).starts_with("not_empty"), "{i}");
    assert_eq!(fs::read(&new).unwrap(), b"xx");
}

#[test]
fn receipt_is_pending_before_the_first_removal() {
    let fx = apply_fixture();
    let run = fx.moai.join("run");
    let before = snap(&run);
    let mut seen = 0;
    stepped(&fx, &["run", "rescue"], &mut |step| {
        if let Step::Removing { run: folder, .. } = step {
            if seen == 0 {
                let receipt = read_json(&folder.join("receipt.json"));
                assert_eq!(receipt["status"], "pending", "{receipt}");
                assert!(fx.moai.join("rescue").is_dir());
            }
            seen += 1;
        }
    });
    assert_eq!(seen, 2);
    assert_ne!(snap_if_present(&run), before);
}

#[test]
fn inuse_a_session_that_starts_just_before_the_removal_keeps_the_item() {
    // One archive item and one delete item.
    for pick in ["run", "rescue"] {
        let fx = apply_fixture();
        let before = snap(&fx.moai.join(pick));
        let registry = fx.moai.join("state/active-sessions.json");
        let live = format!("[{{\"pid\": {}}}]", std::process::id());
        let mut folder = PathBuf::new();
        let r = stepped(&fx, &[pick], &mut |step| {
            if let Step::Removing { run, .. } = step {
                folder = run.to_path_buf();
                fs::create_dir_all(registry.parent().unwrap()).unwrap();
                fs::write(&registry, &live).unwrap();
            }
        });
        let i = item(&r, pick);
        assert_eq!(i["state"], "skipped", "{r}");
        assert_eq!(i["reason"], "in_use", "{i}");
        assert!(i.get("archive_item").is_none(), "{i}");
        assert_eq!(snap(&fx.moai.join(pick)), before);
        // Nothing of the skipped item stays in the archive.
        let names: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["receipt.json"], "{names:?}");
    }
}

fn snap_if_present(p: &Path) -> Vec<String> {
    if p.exists() {
        snap(p)
    } else {
        Vec::new()
    }
}

#[test]
fn inuse_a_held_session_lock_or_a_linked_state_folder_keeps_the_retired_items() {
    for (case, reason) in [("held", "in_use"), ("linked", "in_use_unknown")] {
        let fx = apply_fixture();
        let mut lock = None;
        if case == "held" {
            put(&fx.moai.join("state/active-sessions.json.lock"), 0);
            let f = fs::File::open(fx.moai.join("state/active-sessions.json.lock")).unwrap();
            f.lock().unwrap();
            lock = Some(f);
        } else {
            let elsewhere = fx.home.join("state");
            fs::create_dir_all(&elsewhere).unwrap();
            symlink(&elsewhere, fx.moai.join("state")).unwrap();
        }
        let r = applied(&fx, &["run"]);
        assert_eq!(item(&r, "run")["reason"], reason, "{case}: {r}");
        assert!(fx.moai.join("run/pid").exists(), "{case}");
        drop(lock);
    }
}

// -------------------------------------- update_ (SPEC-20261128-home-tidy-update-step)
//
// `moai update` shows the tidy plan as a `tidy` key and applies only the items picked with its
// digest. Every run is the real binary, copied into a package folder outside a temporary HOME.
// A test runs what already works before its first assertion about the new step, so a fixture
// mistake does not pass for a missing behaviour.

/// The keys of a preview without any optional part, in order: a copy of `PREVIEW_KEYS` of
/// `tests/update_user_layer_cli.rs`.
const PREVIEW_KEYS: [&str; 15] = [
    "mode",
    "applied",
    "nothing_to_apply",
    "package",
    "agents_dir",
    "plan_digest",
    "plan",
    "agents",
    "routing",
    "style",
    "bin_names",
    "hooks",
    "skipped",
    "notices",
    "confirm_with",
];
/// The PATH the update children run with: `git` and the system tools (card C-918 helper).
fn search() -> String {
    common::git::path_env()
}

/// The sbin flavor: the home part of the update asks `lsof`, which lives in `/usr/sbin`,
/// whether an item is in use.
fn search_with_lsof() -> String {
    common::git::path_env_sbin()
}
const RUST_FIRST_MARKER: &str = r#"{"schema_version":2,"generation":"moai","created_by":"test"}"#;
// The Go-generation hook text, as `tests/update_git_hooks_cli.rs` holds it.
const GO_PRE_COMMIT: &str = "#!/bin/sh\n\
# MoAI-ADK pre-commit hook — fast subset (gofmt + go vet) + opt-in heavy gate (moai gate)\n\
# Bypass via: SKIP_MOAI_PRECOMMIT=1 git commit\n\
if ! MOAI_PRECOMMIT=1 moai gate; then\n    exit 1\nfi\nexit 0\n";

/// A package outside HOME and a temporary HOME.
struct Up {
    tmp: TempDir,
    exe: PathBuf,
    pkg: PathBuf,
    temp: TempHome,
    home: PathBuf,
    moai: PathBuf,
}

/// The package (both names of the binary, no agent sources, a three-file skill) and an empty HOME.
fn bare() -> Up {
    let tmp = TempDir::new().unwrap();
    let folder = fs::canonicalize(tmp.path()).unwrap().join("versions/a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    fs::create_dir_all(folder.join("agents")).unwrap();
    let cli = folder.join("bin/moai-cli");
    common::copy_executable(Path::new(BIN), &cli);
    let exe = folder.join("bin/moai");
    fs::hard_link(&cli, &exe).unwrap();
    let pkg = folder.join("skills/moai");
    for (rel, body) in [
        (
            "SKILL.md",
            "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody v1\n",
        ),
        ("workflows/update.md", "# UPDATE\nv1\n"),
        ("references/routes.json", "{\"routes\":1}\n"),
    ] {
        let p = pkg.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
    let temp = TempHome::new();
    let home = fs::canonicalize(temp.path()).unwrap();
    let moai = home.join(MOAI);
    Up {
        tmp,
        exe,
        pkg,
        temp,
        home,
        moai,
    }
}

/// The two candidates of the fixtures, last changed three days ago (folder times included).
fn candidates(up: &Up) {
    put(&up.moai.join("cache/a"), 64);
    put(&up.moai.join("run/b"), 32);
    age_tree(&up.moai.join("cache"), 3);
    age_tree(&up.moai.join("run"), 3);
}

/// A ready HOME: two candidates and one item the plan keeps.
fn ready() -> Up {
    let up = bare();
    up.temp.make_rust_generation();
    candidates(&up);
    put(&up.moai.join("backups/b.tar"), 9);
    up
}

/// A Go HOME with the same candidates.
fn go_home() -> Up {
    let up = bare();
    up.temp.make_go_generation();
    candidates(&up);
    up
}

/// A rust-first HOME: the marker beside a Go session registry that holds `registry`.
fn rust_first(registry: &str) -> Up {
    let up = bare();
    fs::create_dir_all(up.moai.join("state")).unwrap();
    fs::write(up.moai.join(RUST_MARKER), RUST_FIRST_MARKER).unwrap();
    fs::write(up.moai.join("state/active-sessions.json"), registry).unwrap();
    candidates(&up);
    assert!(
        moai_cli::home_write::check(&up.home).is_ok(),
        "fixture: this HOME takes writes"
    );
    up
}

/// What one command did.
struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Ran {
    fn all(&self) -> String {
        format!("exit {:?}\n{}{}", self.code, self.stdout, self.stderr)
    }

    /// The envelope on stdout; `Null` when there is none (an argument error prints none).
    fn envelope(&self) -> Value {
        serde_json::from_str(&self.stdout).unwrap_or(Value::Null)
    }

    /// The `result` of a run that has to succeed.
    fn answer(&self) -> Value {
        assert_eq!(self.code, Some(0), "failed: {}", self.all());
        let v = self.envelope();
        assert_eq!(v["ok"], Value::Bool(true), "{}", self.all());
        v["result"].clone()
    }
}

/// `<package>/bin/moai ARGS` in `cwd`, on a clean environment whose HOME is the fixture's.
fn moai_in(up: &Up, cwd: &Path, search: &str, args: &[&str]) -> Ran {
    let mut cmd = Command::new(&up.exe);
    cmd.args(args)
        .clean_env()
        .env("PATH", search)
        .env("HOME", &up.home)
        .env("LC_ALL", "C")
        .current_dir(cwd);
    let out = common::pty::output_within(&mut cmd, None);
    Ran {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// `moai update ARGS` in the HOME.
fn update(up: &Up, args: &[&str]) -> Ran {
    let mut all = vec!["update"];
    all.extend_from_slice(args);
    moai_in(up, &up.home, &search(), &all)
}

fn preview(up: &Up) -> Value {
    update(up, &[]).answer()
}

fn layer_digest(preview: &Value) -> String {
    let digest = text(&preview["plan_digest"]).to_string();
    assert!(!digest.is_empty(), "no plan_digest: {preview}");
    digest
}

/// The tidy plan of the fixture's HOME with the default thresholds.
fn default_plan(up: &Up) -> Value {
    result(&run(&["tidy-plan", up.home.to_str().unwrap()]))
}

/// The digest of that plan. `cache` has to be a candidate of it, so a refusal or an apply never
/// rests on a fixture mistake.
fn default_digest(up: &Up) -> String {
    let p = default_plan(up);
    assert_eq!(item(&p, "cache")["action"], "archive", "fixture: {p}");
    text(&p["digest"]).to_string()
}

/// `--confirm-tidy <digest>` and one `--tidy-pick` per path.
fn picks<'a>(digest: &'a str, paths: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["--confirm-tidy", digest];
    for p in paths {
        args.extend(["--tidy-pick", *p]);
    }
    args
}

/// Everything under `p`: the metadata of `snap` and the bytes of `contents`.
fn whole(p: &Path) -> (Vec<String>, Vec<(PathBuf, Vec<u8>)>) {
    (snap(p), contents(p))
}

fn preview_keys(v: &Value) -> Vec<String> {
    v.as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

/// The `tidy` key of a preview, which has to be there.
fn tidy_key(preview: &Value) -> &Value {
    assert!(
        preview["tidy"].is_object(),
        "no tidy key in the preview, keys: {:?}",
        preview_keys(preview)
    );
    &preview["tidy"]
}

/// The `tidy_result` of an answer, which has to be there.
fn tidy_result(answer: &Value) -> &Value {
    assert!(
        answer["tidy_result"].is_object(),
        "no tidy_result: {answer}"
    );
    &answer["tidy_result"]
}

fn revert_order_names_tidy(answer: &Value) -> usize {
    answer["revert_order"]
        .as_array()
        .map_or(0, |a| a.iter().filter(|k| *k == "tidy").count())
}

/// Runs `moai update ARGS`, which has to be refused: exit 1, an error envelope and a HOME as it
/// was. Returns the message.
fn refusal(up: &Up, cwd: &Path, search: &str, args: &[&str]) -> String {
    let before = whole(&up.home);
    let mut all = vec!["update"];
    all.extend_from_slice(args);
    let out = moai_in(up, cwd, search, &all);
    assert_eq!(out.code, Some(1), "{args:?} was not refused: {}", out.all());
    let v = out.envelope();
    assert_eq!(v["ok"], Value::Bool(false), "{args:?}: {}", out.all());
    assert_eq!(whole(&up.home), before, "{args:?}: the HOME changed");
    text(&v["error"]["message"]).to_string()
}

/// The refusal message names each of `causes` and ends with "nothing applied".
fn assert_names(message: &str, causes: &[&str], args: &[&str]) {
    for cause in causes {
        assert!(
            message.contains(cause),
            "{args:?} does not name {cause}: {message}"
        );
    }
    assert!(
        message
            .trim_end_matches(['.', ' ', '\n'])
            .ends_with("nothing applied"),
        "{args:?}: {message}"
    );
}

fn assert_names_a_tidy_flag(message: &str, args: &[&str]) {
    assert!(
        message.contains("--confirm-tidy") || message.contains("--tidy-pick"),
        "{args:?} names no tidy flag: {message}"
    );
}

/// A refused pick or digest, run alone and beside the layer's own `--confirm`.
fn pick_refused(up: &Up, args: &[&str], causes: &[&str]) {
    let layer = layer_digest(&preview(up));
    let mut beside = vec!["--confirm", layer.as_str()];
    beside.extend_from_slice(args);
    for args in [args.to_vec(), beside] {
        let message = refusal(up, &up.home, &search(), &args);
        assert_names_a_tidy_flag(&message, &args);
        assert_names(&message, causes, &args);
    }
}

/// `moai update` on a person's terminal with the screens off (stdout is a pipe).
fn update_at_terminal(up: &Up) -> Terminal {
    Terminal::new(&up.exe)
        .args(["update"])
        .env("PATH", search())
        .env("HOME", &up.home)
        .env("LC_ALL", "C")
        .env("TERM", "xterm-256color")
        .env("NO_COLOR", "1")
        .env("COLUMNS", "80")
        .env("MOAI_LANG", "en")
        .cwd(&up.home)
        .stdout_not_a_terminal()
}

/// Gives `p` and everything under it the age `hours` (children first, so a folder keeps it).
fn age_hours(p: &Path, hours: u64) {
    if fs::symlink_metadata(p).unwrap().is_dir() {
        for e in fs::read_dir(p).unwrap() {
            age_hours(&e.unwrap().path(), hours);
        }
    }
    set_mtime(p, SystemTime::now() - Duration::from_secs(hours * 3_600));
}

/// A repository outside HOME with a Go `pre-commit` hook and its hash file.
fn go_hook_repo(up: &Up) -> PathBuf {
    use sha2::{Digest, Sha256};
    let repo = fs::canonicalize(up.tmp.path()).unwrap().join("repo");
    fs::create_dir_all(&repo).unwrap();
    common::git::git_ok(&repo, &["init"]);
    let hooks = repo.join(".git/hooks");
    fs::create_dir_all(&hooks).unwrap();
    fs::write(hooks.join("pre-commit"), GO_PRE_COMMIT).unwrap();
    fs::set_permissions(hooks.join("pre-commit"), fs::Permissions::from_mode(0o755)).unwrap();
    let sum: String = Sha256::digest(GO_PRE_COMMIT.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    fs::write(
        hooks.join(".moai-pre-commit.sha256"),
        format!("{sum}  pre-commit\n"),
    )
    .unwrap();
    repo
}

/// The preview from inside `repo`, with the git hooks token it offers.
fn hooks_preview(up: &Up, repo: &Path) -> (Value, String) {
    let p = moai_in(up, repo, &search(), &["update"]).answer();
    let token = text(&p["git_hooks"]["confirm_token"]).to_string();
    assert!(token.starts_with("git-hooks:"), "fixture: {p}");
    (p, token)
}

// ---- update_preview_ (AC-1)

#[test]
fn update_preview_shows_the_candidate_the_digest_and_the_command_form_and_writes_nothing() {
    let up = ready();
    let plan = default_plan(&up);
    for (path, action) in [
        ("cache", "archive"),
        ("run", "archive"),
        ("backups", "keep"),
    ] {
        assert_eq!(item(&plan, path)["action"], action, "fixture: {plan}");
    }
    let before = whole(&up.home);
    let p = preview(&up);
    assert_eq!(whole(&up.home), before, "a preview writes nothing");
    let tidy = tidy_key(&p);
    assert_eq!(tidy["digest"], plan["digest"], "{tidy}");
    // SPEC-20261204-update-progress-tidy REQ-5: the archive and delete candidates stay
    // whole, one row each; the kept items of the plan are summarized per folder, one row
    // with the folder's count and bytes.
    let planned = plan["items"].as_array().unwrap();
    let candidates = planned.iter().filter(|i| i["action"] != "keep");
    for want in candidates {
        let got = item(tidy, text(&want["path"]));
        for field in ["path", "action", "rule", "reason", "bytes", "newest"] {
            assert_eq!(got[field], want[field], "{field}: {got}");
        }
    }
    let kept: Vec<&Value> = planned.iter().filter(|i| i["action"] == "keep").collect();
    let summaries: Vec<&Value> = tidy["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "keep")
        .collect();
    assert!(
        !summaries.is_empty(),
        "the kept items of the plan are summarized rows: {tidy}"
    );
    let counted: u64 = summaries
        .iter()
        .map(|s| s["count"].as_u64().unwrap_or(0))
        .sum();
    assert_eq!(
        counted as usize,
        kept.len(),
        "the rows count every kept item of the plan: {tidy}"
    );
    let bytes: u64 = summaries
        .iter()
        .map(|s| s["bytes"].as_u64().unwrap_or(0))
        .sum();
    let planned_bytes: u64 = kept.iter().map(|i| i["bytes"].as_u64().unwrap_or(0)).sum();
    assert_eq!(
        bytes, planned_bytes,
        "the rows add up the kept bytes: {tidy}"
    );
    // A complete scan is no partial one.
    assert_eq!(tidy["partial"], serde_json::json!(false), "{tidy}");
    for path in ["cache", "run"] {
        assert!(item(tidy, path)["held"].is_null(), "{path}: {tidy}");
    }
    let form = text(&tidy["confirm_with"]);
    let confirm = format!("--confirm-tidy {}", text(&plan["digest"]));
    for part in ["moai update", confirm.as_str(), "--tidy-pick"] {
        assert!(form.contains(part), "confirm_with lacks {part}: {form}");
    }
    let others: Vec<String> = preview_keys(&p)
        .into_iter()
        .filter(|k| k != "tidy")
        .collect();
    assert_eq!(others, PREVIEW_KEYS, "{p}");
}

#[test]
fn update_preview_has_no_tidy_key_without_a_candidate_and_keeps_the_pinned_keys() {
    let up = bare();
    up.temp.make_rust_generation();
    put(&up.moai.join("backups/b.tar"), 9);
    let plan = default_plan(&up);
    assert!(
        plan["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["action"] == "keep"),
        "fixture: {plan}"
    );
    let p = preview(&up);
    assert!(p.get("tidy").is_none(), "{p}");
    assert_eq!(preview_keys(&p), PREVIEW_KEYS, "{p}");
    // An empty folder to delete counts as much as one to archive.
    fs::create_dir_all(up.moai.join("rescue")).unwrap();
    age_tree(&up.moai.join("rescue"), 3);
    assert_eq!(item(&default_plan(&up), "rescue")["action"], "delete");
    tidy_key(&preview(&up));
}

#[test]
fn update_preview_has_no_tidy_key_on_a_go_home() {
    let up = go_home();
    // The plan itself offers `cache` here too: only the HOME's generation keeps it out.
    default_digest(&up);
    let p = preview(&up);
    assert!(p.get("tidy").is_none(), "{p}");
    tidy_key(&preview(&ready()));
}

#[test]
fn update_preview_terminal_question_carries_one_tidy_line() {
    let up = ready();
    default_digest(&up);
    let before = whole(&up.home);
    let screen = update_at_terminal(&up).answer("n\n").run();
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    assert!(
        screen.text.contains("[y/N]"),
        "no question: {}",
        screen.text
    );
    assert_eq!(whole(&up.home), before, "a refused question writes nothing");
    let lines = screen
        .text
        .lines()
        .filter(|l| l.contains("--confirm-tidy"))
        .count();
    assert_eq!(lines, 1, "one tidy line: {}", screen.text);
}

// ---- update_refuse_ (AC-2)

#[test]
fn update_refuse_a_digest_without_a_pick() {
    let up = ready();
    let digest = default_digest(&up);
    pick_refused(&up, &["--confirm-tidy", &digest], &["--tidy-pick"]);
}

#[test]
fn update_refuse_an_unknown_pick() {
    let up = ready();
    let digest = default_digest(&up);
    pick_refused(&up, &picks(&digest, &["cache", "nope"]), &["nope"]);
}

#[test]
fn update_refuse_a_kept_pick() {
    let up = ready();
    // Old enough not to be held, so only the keep rule can refuse it.
    age_tree(&up.moai.join("backups"), 3);
    // The kept path comes from the plan: the preview's tidy key summarizes the kept items
    // per folder (SPEC-20261204-update-progress-tidy REQ-5), so it no longer lists the path
    // itself.
    let plan = default_plan(&up);
    let kept = item(&plan, "backups");
    assert_eq!(kept["action"], "keep", "{kept}");
    let digest = default_digest(&up);
    pick_refused(
        &up,
        &picks(&digest, &["cache", "backups"]),
        &["backups", "is kept by the tidy plan"],
    );
}

#[test]
fn update_refuse_a_digest_from_before_a_folder_changed() {
    let up = ready();
    let old = default_digest(&up);
    put(&up.moai.join("run/later"), 5);
    age_tree(&up.moai.join("run"), 3);
    assert_ne!(default_digest(&up), old, "fixture: the plan changed");
    pick_refused(&up, &picks(&old, &["cache"]), &["digest"]);
}

#[test]
fn update_refuse_beside_confirm_cleanup_or_confirm_home() {
    // A real clean-up token: a file the receipt owns has left the package.
    let up = ready();
    let extra = up.pkg.join("workflows/extra.md");
    fs::write(&extra, "# EXTRA\n").unwrap();
    let layer = layer_digest(&preview(&up));
    update(&up, &["--confirm", &layer]).answer();
    fs::remove_file(&extra).unwrap();
    let p = preview(&up);
    let cleanup = text(&p["cleanup"]["confirm_token"]).to_string();
    assert!(cleanup.starts_with("cleanup:"), "fixture: {p}");
    let digest = default_digest(&up);
    let layer = layer_digest(&p);
    for confirm in [vec![], vec!["--confirm", layer.as_str()]] {
        let mut args = confirm;
        args.extend(["--confirm-cleanup", cleanup.as_str()]);
        args.extend(picks(&digest, &["cache"]));
        let message = refusal(&up, &up.home, &search(), &args);
        assert_names(&message, &["--confirm-tidy", "cleanup"], &args);
    }
    // A real home token: a rust-first HOME has Go items to retire.
    let up = rust_first("[]");
    let p = moai_in(&up, &up.home, &search_with_lsof(), &["update"]).answer();
    let home_token = text(&p["home"]["confirm_token"]).to_string();
    assert!(home_token.starts_with("home:"), "fixture: {p}");
    let digest = default_digest(&up);
    let layer = layer_digest(&p);
    for confirm in [vec![], vec!["--confirm", layer.as_str()]] {
        let mut args = confirm;
        args.extend(["--confirm-home", home_token.as_str()]);
        args.extend(picks(&digest, &["cache"]));
        let message = refusal(&up, &up.home, &search_with_lsof(), &args);
        assert_names(&message, &["--confirm-tidy", "home"], &args);
    }
}

#[test]
fn update_refuse_a_pick_without_the_digest() {
    let up = ready();
    default_digest(&up);
    pick_refused(&up, &["--tidy-pick", "cache"], &["--confirm-tidy"]);
}

#[test]
fn update_refuse_before_the_git_hooks_step_writes() {
    let up = ready();
    let repo = go_hook_repo(&up);
    let hooks = repo.join(".git/hooks");
    let (p, token) = hooks_preview(&up, &repo);
    let layer = layer_digest(&p);
    let digest = default_digest(&up);
    let before = whole(&hooks);
    for confirm in [vec![], vec!["--confirm", layer.as_str()]] {
        let mut args = confirm;
        args.extend(["--confirm-git-hooks", token.as_str()]);
        args.extend(picks(&digest, &["nope"]));
        let message = refusal(&up, &repo, &search(), &args);
        assert_names_a_tidy_flag(&message, &args);
        assert_names(&message, &["nope"], &args);
        assert_eq!(whole(&hooks), before, "{args:?}: a hook changed");
    }
}

#[test]
fn update_refuse_a_go_home_with_nothing_written() {
    let up = go_home();
    let digest = default_digest(&up);
    let layer = layer_digest(&preview(&up));
    for confirm in [vec![], vec!["--confirm", layer.as_str()]] {
        let mut args = confirm;
        args.extend(picks(&digest, &["cache"]));
        let message = refusal(&up, &up.home, &search(), &args);
        assert!(
            message.contains("Nothing was written."),
            "{args:?}: {message}"
        );
    }
}

#[test]
fn update_refuse_beside_revert_switch() {
    let up = ready();
    let digest = default_digest(&up);
    let mut args = vec!["--revert-switch", "20261101T000000Z"];
    args.extend(picks(&digest, &["cache"]));
    let message = refusal(&up, &up.home, &search(), &args);
    // The tidy flags join the flags `--revert-switch` already refuses, with its own wording.
    assert!(
        message.contains("--revert-switch cannot be combined")
            && message.contains("nothing changed"),
        "{args:?}: {message}"
    );
}

#[test]
fn update_refuse_confirm_or_a_terminal_yes_alone_archives_nothing() {
    let up = ready();
    let digest = default_digest(&up);
    let kept = |up: &Up| (whole(&up.moai.join("cache")), whole(&up.moai.join("run")));
    let before = kept(&up);
    let layer = layer_digest(&preview(&up));
    let r = update(&up, &["--confirm", &layer]).answer();
    assert_eq!(r["applied"], Value::Bool(true), "{r}");
    assert!(r.get("tidy_result").is_none(), "{r}");
    assert_eq!(kept(&up), before, "--confirm alone moved a candidate");
    assert!(!up.moai.join("archive").exists());
    assert_eq!(
        default_digest(&up),
        digest,
        "the layer's own writes change no candidate"
    );

    let yes = ready();
    let before = kept(&yes);
    let screen = update_at_terminal(&yes).answer("y\n").run();
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    let v: Value = serde_json::from_str(&screen.stdout).unwrap_or(Value::Null);
    assert_eq!(v["result"]["applied"], Value::Bool(true), "{v}");
    assert!(v["result"].get("tidy_result").is_none(), "{v}");
    assert_eq!(kept(&yes), before, "a terminal yes moved a candidate");
    assert!(!yes.moai.join("archive").exists());

    // The candidates were on offer all along.
    tidy_key(&preview(&up));
}

// ---- update_held_ (AC-4)

#[test]
fn update_held_a_recent_item_is_marked_and_its_pick_refused() {
    let up = ready();
    // One hour inside the 24 hours.
    age_hours(&up.moai.join("cache"), 23);
    let digest = default_digest(&up);
    let p = preview(&up);
    let tidy = tidy_key(&p);
    let cache = item(tidy, "cache");
    assert_eq!(cache["held"], "recent_change", "{cache}");
    assert_eq!(
        cache["action"], "archive",
        "it stays listed with its action"
    );
    assert!(item(tidy, "run")["held"].is_null(), "{tidy}");
    pick_refused(
        &up,
        &picks(&digest, &["cache"]),
        &["cache", "recent_change"],
    );
}

#[test]
fn update_held_the_same_item_made_old_can_be_picked() {
    let up = ready();
    age_hours(&up.moai.join("cache"), 23);
    let p = preview(&up);
    assert_eq!(item(tidy_key(&p), "cache")["held"], "recent_change", "{p}");
    // One hour past the 24 hours.
    age_hours(&up.moai.join("cache"), 25);
    let p = preview(&up);
    assert!(item(tidy_key(&p), "cache")["held"].is_null(), "{p}");
    let digest = default_digest(&up);
    let r = update(&up, &picks(&digest, &["cache"])).answer();
    assert_eq!(item(tidy_result(&r), "cache")["state"], "archived", "{r}");
    assert!(!up.moai.join("cache").exists());
}

// ---- update_apply_ (AC-3)

#[test]
fn update_apply_archives_only_the_pick_and_leaves_the_layer_a_preview() {
    let up = ready();
    let digest = default_digest(&up);
    let other = whole(&up.moai.join("run"));
    let r = update(&up, &picks(&digest, &["cache"])).answer();
    assert_eq!(r["mode"], "preview", "{r}");
    assert_eq!(r["applied"], Value::Bool(false), "{r}");
    let done = tidy_result(&r);
    assert_eq!(done["state"], "committed", "{r}");
    assert_eq!(done["items"].as_array().map(Vec::len), Some(1), "{r}");
    assert_eq!(item(done, "cache")["state"], "archived", "{r}");
    assert!(!up.moai.join("cache").exists());
    assert_eq!(whole(&up.moai.join("run")), other, "the unpicked candidate");
    assert!(
        !up.home.join(".claude").exists(),
        "the layer stays a preview"
    );
    assert!(r["revert"]["tidy"].is_string(), "{r}");
}

#[test]
fn update_apply_revert_command_restores_bytes_modes_and_times() {
    let up = ready();
    let cache = up.moai.join("cache");
    put(&cache.join("deep/tool.sh"), 300);
    fs::create_dir_all(cache.join("deep/empty")).unwrap();
    for (p, mode) in [("deep/tool.sh", 0o750), ("a", 0o600), ("deep/empty", 0o750)] {
        fs::set_permissions(cache.join(p), fs::Permissions::from_mode(mode)).unwrap();
    }
    age_tree(&cache, 3);
    let before = whole(&cache);
    let digest = default_digest(&up);
    let r = update(&up, &picks(&digest, &["cache"])).answer();
    let stamp = text(&tidy_result(&r)["archive"]).to_string();
    assert!(!cache.exists());
    let command = text(&r["revert"]["tidy"]);
    let words: Vec<&str> = command.split_whitespace().collect();
    assert_eq!(
        words,
        [
            "moai",
            "tidy-restore",
            "<HOME>",
            "--archive",
            stamp.as_str(),
            "--permission-reference",
            "<reference>"
        ],
        "{command}"
    );
    let home = up.home.to_str().unwrap();
    let args: Vec<&str> = words[1..]
        .iter()
        .map(|w| match *w {
            "<HOME>" => home,
            "<reference>" => PERMIT,
            other => other,
        })
        .collect();
    let back = moai_in(&up, &up.home, &search(), &args).answer();
    assert_eq!(back["state"], "restored", "{back}");
    assert_eq!(whole(&cache), before);
}

#[test]
fn update_apply_with_confirm_writes_the_layer_then_the_pick() {
    let up = ready();
    let layer = layer_digest(&preview(&up));
    let digest = default_digest(&up);
    let other = whole(&up.moai.join("run"));
    let mut args = vec!["--confirm", layer.as_str()];
    args.extend(picks(&digest, &["cache"]));
    let r = update(&up, &args).answer();
    assert_eq!(r["mode"], "applied", "{r}");
    assert_eq!(r["applied"], Value::Bool(true), "{r}");
    let skill = up.home.join(".claude/skills/moai/SKILL.md");
    assert!(skill.is_file(), "the layer was applied: {r}");
    let done = tidy_result(&r);
    assert_eq!(item(done, "cache")["state"], "archived", "{r}");
    assert!(!up.moai.join("cache").exists());
    assert_eq!(whole(&up.moai.join("run")), other);
    assert!(r["revert"]["tidy"].is_string(), "{r}");
    // The layer's skill file is no newer than the receipt of the tidy run.
    let receipt = PathBuf::from(text(&done["archive_root"])).join("receipt.json");
    let changed = |p: &Path| fs::metadata(p).unwrap().modified().unwrap();
    assert!(
        changed(&skill) <= changed(&receipt),
        "the layer comes first"
    );
}

#[test]
fn update_apply_names_no_restore_command_when_nothing_was_archived() {
    let up = ready();
    fs::create_dir_all(up.moai.join("rescue")).unwrap();
    age_tree(&up.moai.join("rescue"), 3);
    assert_eq!(item(&default_plan(&up), "rescue")["action"], "delete");
    let digest = default_digest(&up);
    let r = update(&up, &picks(&digest, &["rescue"])).answer();
    assert_eq!(item(tidy_result(&r), "rescue")["state"], "deleted", "{r}");
    assert!(!up.moai.join("rescue").exists());
    assert!(r["revert"]["tidy"].is_null(), "{r}");
    assert_eq!(revert_order_names_tidy(&r), 0, "{r}");
}

#[test]
fn update_apply_revert_order_lists_tidy() {
    let up = ready();
    let digest = default_digest(&up);
    let r = update(&up, &picks(&digest, &["cache"])).answer();
    assert!(r["revert"]["tidy"].is_string(), "{r}");
    assert_eq!(revert_order_names_tidy(&r), 1, "{r}");
}

#[test]
fn update_apply_reports_a_later_git_hooks_failure_beside_the_tidy_result() {
    let up = ready();
    let repo = go_hook_repo(&up);
    let hooks = repo.join(".git/hooks");
    let (_, token) = hooks_preview(&up, &repo);
    let digest = default_digest(&up);
    // A hooks folder that takes no new entry: the token still matches, the first write fails.
    let _unlock = Unlock(hooks.clone());
    fs::set_permissions(&hooks, fs::Permissions::from_mode(0o500)).unwrap();
    let before = whole(&hooks);
    let alone = moai_in(
        &up,
        &repo,
        &search(),
        &["update", "--confirm-git-hooks", &token],
    );
    assert_eq!(alone.code, Some(1), "fixture: {}", alone.all());
    assert!(
        text(&alone.envelope()["error"]["message"]).contains("nothing written"),
        "fixture: {}",
        alone.all()
    );
    assert_eq!(whole(&hooks), before, "fixture: the failed step wrote");

    let mut args = vec!["update", "--confirm-git-hooks", token.as_str()];
    args.extend(picks(&digest, &["cache"]));
    let r = moai_in(&up, &repo, &search(), &args).answer();
    assert_eq!(item(tidy_result(&r), "cache")["state"], "archived", "{r}");
    assert!(r["revert"]["tidy"].is_string(), "{r}");
    assert_eq!(r["git_hooks_result"]["state"], "error", "{r}");
    assert_eq!(whole(&hooks), before);
}

#[test]
fn update_apply_reports_a_tidy_error_beside_the_applied_layer() {
    let up = ready();
    let digest = default_digest(&up);
    // `archive` as a link out of HOME leaves the plan as it was, so the pick passes the check
    // before the first write; the apply of the pick is what refuses.
    let elsewhere = fs::canonicalize(up.tmp.path()).unwrap().join("elsewhere");
    put(&elsewhere.join("kept"), 7);
    let link = up.moai.join("archive");
    symlink(&elsewhere, &link).unwrap();
    assert_eq!(
        default_digest(&up),
        digest,
        "fixture: the link is out of the digest"
    );
    let layer = layer_digest(&preview(&up));
    let cache = whole(&up.moai.join("cache"));
    let away = whole(&elsewhere);
    let mut args = vec!["--confirm", layer.as_str()];
    args.extend(picks(&digest, &["cache"]));
    let r = update(&up, &args).answer();
    assert_eq!(r["mode"], "applied", "{r}");
    assert_eq!(r["applied"], Value::Bool(true), "{r}");
    assert!(
        up.home.join(".claude/skills/moai/SKILL.md").is_file(),
        "the layer was applied: {r}"
    );
    let done = tidy_result(&r);
    assert_eq!(done["state"], "error", "{r}");
    let said = format!("{}` is a link", Path::new(MOAI).join("archive").display());
    assert!(text(&done["message"]).contains(&said), "{r}");
    assert!(r["revert"]["tidy"].is_null(), "{r}");
    assert_eq!(whole(&up.moai.join("cache")), cache);
    assert_eq!(fs::read_link(&link).unwrap(), elsewhere);
    assert_eq!(whole(&elsewhere), away, "the link's target");
}

// ---- update_protected_ (AC-5)

/// The three protected items: a secret name, a link out of HOME and a pipe.
const PROTECTED: [&str; 3] = ["cache", "run", "scratch"];

/// A ready HOME whose candidates are `PROTECTED`, and the folder the link points into.
fn protected_home() -> (Up, PathBuf) {
    let up = bare();
    up.temp.make_rust_generation();
    let outside = fs::canonicalize(up.tmp.path()).unwrap().join("outside");
    put(&outside.join("key.txt"), 16);
    put(&up.moai.join("cache/deep/.env"), 5);
    fs::set_permissions(
        up.moai.join("cache/deep/.env"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    put(&up.moai.join("run/b"), 5);
    symlink(outside.join("key.txt"), up.moai.join("run/link")).unwrap();
    put(&up.moai.join("scratch/c"), 5);
    assert!(Command::new("mkfifo")
        .arg(up.moai.join("scratch/pipe"))
        .status()
        .unwrap()
        .success());
    // `age_tree` cannot open mode 000, blocks on a pipe and skips links; `touch -h` does none
    // of that. Children first, so a folder keeps its time.
    for rel in [
        "cache/deep/.env",
        "cache/deep",
        "cache",
        "run/b",
        "run/link",
        "run",
        "scratch/c",
        "scratch/pipe",
        "scratch",
    ] {
        let done = Command::new("touch")
            .args(["-h", "-t", "202001010000"])
            .arg(up.moai.join(rel))
            .status()
            .unwrap();
        assert!(done.success(), "fixture: touch {rel}");
    }
    (up, outside)
}

#[test]
fn update_protected_secret_link_and_pipe_items_are_skipped_and_left() {
    let (up, outside) = protected_home();
    let items = PROTECTED;
    let plan = default_plan(&up);
    let yesterday = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        - DAY;
    for name in items {
        let i = item(&plan, name);
        assert_eq!(i["action"], "archive", "fixture: {i}");
        assert!(i["newest"].as_u64().unwrap() < yesterday, "fixture: {i}");
    }
    preview(&up);
    let kept = |up: &Up| items.map(|p| snap(&up.moai.join(p)));
    let before = kept(&up);
    let away = whole(&outside);
    let r = update(&up, &picks(text(&plan["digest"]), &items)).answer();
    let done = tidy_result(&r);
    for (path, reason) in [
        ("cache", "secret_name"),
        ("run", "link"),
        ("scratch", "special_file"),
    ] {
        let i = item(done, path);
        assert_eq!(i["state"], "skipped", "{path}: {i}");
        assert!(text(&i["reason"]).starts_with(reason), "{path}: {i}");
    }
    assert_eq!(kept(&up), before);
    assert_eq!(whole(&outside), away);
    assert!(r["revert"]["tidy"].is_null(), "nothing was archived: {r}");
}

#[test]
fn update_protected_a_live_session_keeps_the_retired_item_in_use() {
    let up = rust_first(&format!("[{{\"pid\": {}}}]", std::process::id()));
    let digest = default_digest(&up);
    preview(&up);
    let before = whole(&up.moai.join("cache"));
    let r = update(&up, &picks(&digest, &["cache"])).answer();
    let i = item(tidy_result(&r), "cache");
    assert_eq!(i["state"], "skipped", "{r}");
    assert_eq!(i["reason"], "in_use", "{r}");
    assert_eq!(whole(&up.moai.join("cache")), before);
    assert!(r["revert"]["tidy"].is_null(), "nothing was archived: {r}");
}

// ---- update_outside_ (AC-6)

#[test]
fn update_outside_the_tidy_flags_add_no_git_or_claude_call() {
    // `git` and `claude` stand-ins that record every call.
    let tools = TempDir::new().unwrap();
    let bin = fs::canonicalize(tools.path()).unwrap();
    let log = bin.join("calls.log");
    for name in ["claude", "git"] {
        common::write_executable(
            &bin.join(name),
            &format!(
                "#!/bin/sh\necho \"{name} $*\" >> \"{}\"\nexit 0\n",
                log.display()
            ),
        );
    }
    let search = common::git::path_env_with(&[&bin]);
    // One run on a HOME of its own; the calls it made, with the fixture's folders named alike.
    let go = |confirm: bool, tidy: bool| -> (Value, Vec<String>) {
        let up = ready();
        let layer = layer_digest(&preview(&up));
        let digest = default_digest(&up);
        let mut args = vec!["update"];
        if confirm {
            args.extend(["--confirm", layer.as_str()]);
        }
        if tidy {
            args.extend(picks(&digest, &["cache"]));
        }
        let _ = fs::remove_file(&log);
        let r = moai_in(&up, &up.home, &search, &args).answer();
        let package = fs::canonicalize(up.tmp.path()).unwrap();
        let mut calls: Vec<String> = fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .map(|l| {
                l.replace(up.home.to_str().unwrap(), "<HOME>")
                    .replace(package.to_str().unwrap(), "<PACKAGE>")
            })
            .collect();
        calls.sort();
        (r, calls)
    };
    for confirm in [false, true] {
        let (_, without) = go(confirm, false);
        assert_eq!(go(confirm, false).1, without, "fixture: the log is stable");
        let (r, with) = go(confirm, true);
        assert_eq!(item(tidy_result(&r), "cache")["state"], "archived", "{r}");
        assert_eq!(with, without, "--confirm {confirm}: the tidy step called");
    }
}

/// A ready HOME with some files of the user outside the state folder.
fn ready_with_user_files() -> Up {
    let up = ready();
    put(&up.home.join("notes.txt"), 12);
    put(&up.home.join("work/repo/file"), 3);
    fs::create_dir_all(up.home.join(".claude")).unwrap();
    fs::write(up.home.join(".claude/settings.json"), "{}\n").unwrap();
    up
}

/// `whole` of HOME without the state folder and what is under it.
fn outside_state(up: &Up) -> (Vec<String>, Vec<(PathBuf, Vec<u8>)>) {
    let state = up.moai.display().to_string();
    let (inside, itself) = (format!("{state}/"), format!("{state} "));
    let (mut meta, mut bytes) = whole(&up.home);
    meta.retain(|l| !l.starts_with(&inside) && !l.starts_with(&itself));
    // `contents` names its files relative to the folder it was given.
    bytes.retain(|(p, _)| !p.starts_with(MOAI));
    (meta, bytes)
}

#[test]
fn update_outside_nothing_beyond_the_home_state_folder_changes() {
    let up = ready_with_user_files();
    let digest = default_digest(&up);
    let before = outside_state(&up);
    let package = snap(up.tmp.path());
    let r = update(&up, &picks(&digest, &["cache"])).answer();
    assert_eq!(item(tidy_result(&r), "cache")["state"], "archived", "{r}");
    assert!(!up.moai.join("cache").exists());
    assert_eq!(outside_state(&up), before);
    assert_eq!(snap(up.tmp.path()), package, "the package folder");
}

/// Every entry of HOME outside the state folder: its path, its kind and its bytes (a link's
/// target). The two folders of this fixture's own run are written alike in the bytes, so two
/// fixtures compare.
fn outside_tree(up: &Up) -> Vec<(PathBuf, &'static str, Vec<u8>)> {
    let package = fs::canonicalize(up.tmp.path()).unwrap();
    let alike = |bytes: Vec<u8>| match String::from_utf8(bytes) {
        Ok(s) => s
            .replace(up.home.to_str().unwrap(), "<HOME>")
            .replace(package.to_str().unwrap(), "<PACKAGE>")
            .into_bytes(),
        Err(e) => e.into_bytes(),
    };
    let mut out = Vec::new();
    let mut left = vec![up.home.clone()];
    while let Some(p) = left.pop() {
        if p == up.moai {
            continue;
        }
        let kind = fs::symlink_metadata(&p).unwrap().file_type();
        let (kind, bytes) = if kind.is_dir() {
            left.extend(fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
            ("folder", Vec::new())
        } else if kind.is_symlink() {
            let target = fs::read_link(&p).unwrap().display().to_string();
            ("link", alike(target.into_bytes()))
        } else {
            ("file", alike(fs::read(&p).unwrap()))
        };
        out.push((p.strip_prefix(&up.home).unwrap().to_path_buf(), kind, bytes));
    }
    out.sort();
    out
}

#[test]
fn update_outside_with_confirm_the_pick_changes_no_other_file_outside_the_state_folder() {
    // One run on a HOME of its own: the layer, with or without the pick.
    let go = |tidy: bool| {
        let up = ready_with_user_files();
        let layer = layer_digest(&preview(&up));
        let digest = default_digest(&up);
        let own = || ["notes.txt", "work/repo/file"].map(|p| snap(&up.home.join(p)));
        let before = own();
        let mut args = vec!["--confirm", layer.as_str()];
        if tidy {
            args.extend(picks(&digest, &["cache"]));
        }
        let r = update(&up, &args).answer();
        assert_eq!(r["applied"], Value::Bool(true), "{r}");
        if tidy {
            assert_eq!(item(tidy_result(&r), "cache")["state"], "archived", "{r}");
            assert!(!up.moai.join("cache").exists());
            assert_eq!(own(), before, "the user's own files");
        } else {
            assert!(r.get("tidy_result").is_none(), "{r}");
            assert!(up.moai.join("cache").exists());
        }
        outside_tree(&up)
    };
    let alone = go(false);
    assert!(
        alone
            .iter()
            .any(|(p, _, _)| p == Path::new(".claude/skills/moai/SKILL.md")),
        "fixture: the layer wrote outside the state folder"
    );
    assert_eq!(go(false), alone, "control: two runs of the layer alone");
    assert_eq!(go(true), alone, "the pick changed something else");
}

// ---- update_help_ (AC-7)

#[test]
fn update_help_names_both_flags_once_with_an_example_the_held_rule_and_tidy_restore() {
    for args in [&["update", "--help"][..], &["help", "update"][..]] {
        let out = run(args);
        assert!(out.ok, "{args:?}: {}", out.stderr);
        // An option's own line is indented less than the lines that describe it.
        let defines = |flag: &str| {
            out.stdout
                .lines()
                .filter(|l| {
                    let t = l.trim_start();
                    l.len() - t.len() <= 6 && t.split_whitespace().next() == Some(flag)
                })
                .count()
        };
        assert_eq!(
            defines("--confirm-cleanup"),
            1,
            "this reading of the help text: {}",
            out.stdout
        );
        for flag in ["--confirm-tidy", "--tidy-pick"] {
            assert_eq!(defines(flag), 1, "{args:?} {flag}: {}", out.stdout);
        }
        let examples = out
            .stdout
            .lines()
            .filter(|l| {
                l.trim_start().starts_with("moai update ")
                    && l.contains("--confirm-tidy")
                    && l.contains("--tidy-pick")
            })
            .count();
        assert_eq!(examples, 1, "{args:?}: {}", out.stdout);
        let flat = out.stdout.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            ["24 hours", "24-hour", "recent_change"]
                .iter()
                .any(|w| flat.contains(w)),
            "{args:?} does not name the held rule: {}",
            out.stdout
        );
        assert!(flat.contains("tidy-restore"), "{args:?}: {}", out.stdout);
    }
}
