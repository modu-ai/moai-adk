//! SPEC-20261208-heavy-slot-disk-floor-default: `check affected`, `check fast` and `audit-prep`
//! pass a disk floor to the heavy slot only when the caller names `--min-free-gb`; without the
//! flag the floor is the `min_free_gb` of `limits.json` in the slot folder, and 50 GB when that
//! file names none. A flag can only raise the floor. Each command runs on a temporary repository
//! with a fake `cargo` and a free disk injected through `MOAI_TEST_MACHINE`, so no real build
//! runs and the machine's own disk is never read.
#![cfg(unix)]
mod common;
use common::git::{git, git_ok};
use common::home::TempHome;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn put(root: &Path, rel: &str, text: &[u8]) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A fake `cargo`, `rustfmt` and `df` in front of the system's `git`: every `cargo` call appends
/// its arguments to `$FAKE_CALLS`, a `nextest --version` probe answers, everything else exits 0,
/// and `df` reports 9 percent of the disk free, so no command of this file reads this machine's
/// disk and a call that adds a slot without a floor of its own is refused on any host. Returns
/// the folder (kept alive by the caller) and the `PATH` value.
fn fake_tools() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let cargo = "#!/bin/sh\n\
        echo \"$*\" >> \"$FAKE_CALLS\"\n\
        if [ \"$1 $2\" = \"nextest --version\" ]; then echo 'cargo-nextest 0.9.0'; fi\n\
        exit 0\n";
    let df = "#!/bin/sh\n\
        echo 'Filesystem 1024-blocks Used Available Capacity Mounted on'\n\
        echo 'fake 1000 910 90 91% /'\n";
    for (name, text) in [
        ("cargo", cargo),
        ("rustfmt", "#!/bin/sh\nexit 0\n"),
        ("df", df),
    ] {
        let path = dir.path().join(name);
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let git_dir = common::git::git_executable()
        .parent()
        .expect("the resolved git executable has a parent directory")
        .to_path_buf();
    let path = common::git::path_env_with(&[dir.path(), &git_dir]);
    (dir, path)
}

/// A slot folder whose `limits.json` names `min_free_gb` (and nothing that would stop a machine
/// with a free disk of 41 GB and no swap use), or no file at all.
fn slots(file_floor: Option<u32>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    if let Some(floor) = file_floor {
        fs::write(
            dir.path().join("limits.json"),
            format!(r#"{{"max":2,"min_free_gb":{floor},"max_swap_pct":100,"min_mem_free_pct":0}}"#),
        )
        .unwrap();
    }
    dir
}

fn machine(free_gb: u32) -> String {
    format!("free_gb={free_gb},swap_pct=0")
}

/// One machine of the matrix: what `limits.json` names, the free disk, the flag the caller adds,
/// whether the heavy step starts, the words of the refusal on stderr and the words of the note
/// line in the slot log.
struct Case {
    file_floor: Option<u32>,
    free_gb: u32,
    flags: &'static [&'static str],
    starts: bool,
    says: &'static str,
    note: &'static str,
}

const CASES: &[Case] = &[
    // The release CI runner: 41 GB free and a file that asks for no floor.
    Case {
        file_floor: Some(0),
        free_gb: 41,
        flags: &[],
        starts: true,
        says: "",
        note: "",
    },
    // A floor of 45 between the free disk and the old fixed 50.
    Case {
        file_floor: Some(45),
        free_gb: 46,
        flags: &[],
        starts: true,
        says: "",
        note: "",
    },
    Case {
        file_floor: Some(45),
        free_gb: 41,
        flags: &[],
        starts: false,
        says: "below 45 GB",
        note: "",
    },
    // No file: the built-in 50 GB, as before.
    Case {
        file_floor: None,
        free_gb: 41,
        flags: &[],
        starts: false,
        says: "below 50 GB",
        note: "",
    },
    Case {
        file_floor: None,
        free_gb: 50,
        flags: &[],
        starts: true,
        says: "",
        note: "",
    },
    // A flag can only raise the floor.
    Case {
        file_floor: Some(0),
        free_gb: 60,
        flags: &["--min-free-gb", "61"],
        starts: false,
        says: "below 61 GB",
        note: "",
    },
    Case {
        file_floor: Some(80),
        free_gb: 79,
        flags: &["--min-free-gb", "0"],
        starts: false,
        says: "below 80 GB",
        note: "--min-free-gb 0 is looser than limits.json (80); using 80",
    },
];

fn explain(case: &Case, what: &str) -> String {
    format!(
        "file {:?}, free {} GB, flags {:?}: {what}",
        case.file_floor, case.free_gb, case.flags
    )
}

/// The calls the fake `cargo` logged, empty when it never ran.
fn calls(file: &Path) -> String {
    fs::read_to_string(file).unwrap_or_default()
}

// ---- check affected

/// A repository with an area table, one `card_*` target and a changed `src/card/zeta.rs`, so a
/// `--card` run plans a `test` step.
struct Repo {
    dir: tempfile::TempDir,
    base: String,
    head: String,
}

impl Repo {
    fn new() -> Repo {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        put(p, "README.md", b"x\n");
        put(p, "Cargo.toml", common::FIXTURE_MANIFEST.as_bytes());
        put(
            p,
            "tests/areas.toml",
            b"[areas]\ncard = [\"card\"]\n\n[solo]\nfiles = []\n",
        );
        put(p, "tests/card_a_cli.rs", b"fn main() {}\n");
        put(p, "src/lib.rs", b"// a\n");
        put(p, "src/card/zeta.rs", b"// a\n");
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        put(p, "src/card/zeta.rs", b"// b\n");
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        Repo { dir, base, head }
    }

    fn range(&self) -> String {
        format!("{}..{}", self.base, self.head)
    }
}

/// `check affected --card` of the repository under one case. Returns the output, the heavy-slot
/// log of the run and the calls of the fake `cargo`.
fn check_affected(case: &Case) -> (Output, String, String) {
    let repo = Repo::new();
    let (_tools, path) = fake_tools();
    let slot = slots(case.file_floor);
    let work = tempfile::tempdir().unwrap();
    let out_dir = work.path().join("out");
    let log = work.path().join("calls.log");
    let home = TempHome::new();
    let out = home
        .command(&["check", "affected", &repo.range(), "--card", "--dir"])
        .arg(repo.dir.path())
        .arg("--slot-dir")
        .arg(slot.path())
        .arg("--out")
        .arg(&out_dir)
        .args(case.flags)
        .env("PATH", path)
        .env("FAKE_CALLS", &log)
        .env("MOAI_TEST_MACHINE", machine(case.free_gb))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let slot_log = fs::read_to_string(out_dir.join("heavy-slot.log")).unwrap_or_default();
    (out, slot_log, calls(&log))
}

/// AC-1, AC-3 (REQ-1, REQ-2, REQ-4, REQ-5): `check affected` takes its floor from `limits.json`
/// unless the caller names a larger one.
#[test]
fn check_affected_takes_the_floor_from_limits_json() {
    for case in CASES {
        let (out, slot_log, cargo) = check_affected(case);
        let said = format!(
            "{}\nstdout: {}\nstderr: {}\nslot log: {slot_log}\ncargo: {cargo}",
            explain(case, "check affected"),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let started = cargo.lines().any(|l| l.starts_with("nextest run"));
        assert_eq!(started, case.starts, "{said}");
        assert_floor_words(case, &out, &slot_log, &said);
        if !case.starts {
            let answer: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
            let steps = answer["result"]["steps"].as_array().unwrap();
            assert!(steps.iter().any(|s| s["exit"] == 75), "{said}");
        }
    }
}

/// The refusal words on stderr (the slot prints them there) and the note line in the slot log.
fn assert_floor_words(case: &Case, out: &Output, slot_log: &str, said: &str) {
    let stderr = String::from_utf8_lossy(&out.stderr);
    if case.starts {
        assert!(!stderr.contains("not started"), "{said}");
    } else {
        assert!(stderr.contains(case.says), "{said}");
    }
    if case.note.is_empty() {
        assert!(!slot_log.contains("is looser than"), "{said}");
    } else {
        assert_eq!(slot_log.matches(case.note).count(), 1, "{said}");
    }
}

// ---- check fast

/// A repository whose base commit holds every file of the ledger list and whose second commit
/// changes one document, the same set-up as the `check fast` tests.
fn fast_repo() -> (tempfile::TempDir, String) {
    use moai_cli::check_fast::{self, Entry};
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git_ok(p, &["init", "-q", "-b", "main"]);
    git_ok(p, &["config", "user.email", "t@example.invalid"]);
    git_ok(p, &["config", "user.name", "t"]);
    put(p, "Cargo.toml", b"[package]\nname = \"fixture\"\n");
    put(p, "README.md", b"fixture\n");
    put(
        p,
        "tests/areas.toml",
        b"[areas]\ncard = [\"card\"]\nspec = [\"check\", \"repo\"]\n\n[solo]\nfiles = []\n",
    );
    let mut lib = String::new();
    for e in check_fast::LEDGER {
        match e {
            Entry::Target(name) => put(p, &format!("tests/{name}.rs"), b"fn main() {}\n"),
            Entry::Tests(name, fns) => {
                let text: String = fns.iter().map(|f| format!("fn {f}() {{}}\n")).collect();
                put(p, &format!("tests/{name}.rs"), text.as_bytes());
            }
            Entry::Lib(path) => {
                lib.push_str(&format!(
                    "fn {}() {{}}\n",
                    path.rsplit("::").next().unwrap()
                ));
            }
        }
    }
    put(p, "src/check_affected.rs", lib.as_bytes());
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "base"]);
    let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    put(p, "docs/note.md", b"a note\n");
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "change"]);
    let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    (dir, format!("{base}..{head}"))
}

/// AC-1, AC-3 (REQ-1, REQ-2, REQ-4, REQ-5): `check fast` takes its floor the same way.
#[test]
fn check_fast_takes_the_floor_from_limits_json() {
    for case in CASES {
        let (repo, range) = fast_repo();
        let (_tools, path) = fake_tools();
        let slot = slots(case.file_floor);
        let work = tempfile::tempdir().unwrap();
        let out_dir = work.path().join("out");
        let log = work.path().join("calls.log");
        let home = TempHome::new();
        let out = home
            .command(&["check", "fast", &range, "--dir"])
            .arg(repo.path())
            .arg("--slot-dir")
            .arg(slot.path())
            .arg("--out")
            .arg(&out_dir)
            .args(case.flags)
            .env("PATH", path)
            .env("FAKE_CALLS", &log)
            .env("MOAI_TEST_MACHINE", machine(case.free_gb))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let slot_log = fs::read_to_string(out_dir.join("heavy-slot.log")).unwrap_or_default();
        let cargo = calls(&log);
        let said = format!(
            "{}\nstdout: {}\nstderr: {}\nslot log: {slot_log}\ncargo: {cargo}",
            explain(case, "check fast"),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let started = cargo.lines().any(|l| l.starts_with("nextest run"));
        assert_eq!(started, case.starts, "{said}");
        assert_floor_words(case, &out, &slot_log, &said);
    }
}

// ---- audit-prep

/// A repository with one commit; `audit-prep` switches an audit slot to it and builds under a
/// heavy slot with the `cargo` the `CARGO` variable names.
fn audit_repo() -> (tempfile::TempDir, PathBuf, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap().join("repo");
    fs::create_dir_all(&root).unwrap();
    put(&root, "Cargo.toml", b"[package]\nname = \"x\"\n");
    put(&root, "src/lib.rs", b"// a\n");
    put(&root, ".gitignore", b"/target/\n/.claude/\n");
    git_ok(&root, &["init", "-q", "-b", "main"]);
    git_ok(&root, &["config", "user.email", "t@example.invalid"]);
    git_ok(&root, &["config", "user.name", "t"]);
    git_ok(&root, &["add", "-A"]);
    git_ok(&root, &["commit", "-q", "-m", "one"]);
    let head = git(&root, &["rev-parse", "HEAD"]).trim().to_string();
    (dir, root, head)
}

/// AC-1, AC-3 (REQ-1, REQ-2, REQ-4, REQ-5): `audit-prep` takes its floor the same way.
#[test]
fn audit_prep_takes_the_floor_from_limits_json() {
    for case in CASES {
        let (_dir, root, head) = audit_repo();
        let (tools, path) = fake_tools();
        let slot = slots(case.file_floor);
        let work = tempfile::tempdir().unwrap();
        let log = work.path().join("calls.log");
        let home = TempHome::new();
        let out = home
            .command(&["audit-prep", "C-1", "--head", &head, "--project"])
            .arg(&root)
            .arg("--slot-dir")
            .arg(slot.path())
            // The slot's free-disk share is not what this test is about: a floor of 0 keeps
            // it off the disk of the host.
            .args(["--min-free-percent", "0"])
            .args(case.flags)
            .current_dir(&root)
            .env("PATH", path)
            .env("CARGO", tools.path().join("cargo"))
            .env("FAKE_CALLS", &log)
            .env("MOAI_TEST_MACHINE", machine(case.free_gb))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let heavy_log = fs::read_to_string(
            root.join(".claude/worktrees/audit-1/target/audit-prep-C-1.heavy-slot.log"),
        )
        .unwrap_or_default();
        let cargo = calls(&log);
        let said = format!(
            "{}\nstdout: {}\nstderr: {}\nheavy log: {heavy_log}\ncargo: {cargo}",
            explain(case, "audit-prep"),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let started = cargo.lines().any(|l| l.starts_with("test --no-run"));
        assert_eq!(started, case.starts, "{said}");
        assert_floor_words(case, &out, &heavy_log, &said);
        if !case.starts {
            assert!(
                String::from_utf8_lossy(&out.stdout)
                    .contains("no heavy slot was obtained (exit 75"),
                "{said}"
            );
        }
    }
}

/// The fake `df` of this file reports 9 percent free: `audit-prep` with the default slot floor
/// of 10 percent refuses before any build, so the tests above stay off the host disk only
/// because they pass a floor of their own.
#[test]
fn audit_prep_on_a_disk_under_the_default_slot_floor_refuses_before_any_build() {
    let (_dir, root, head) = audit_repo();
    let (tools, path) = fake_tools();
    let slot = slots(Some(0));
    let work = tempfile::tempdir().unwrap();
    let log = work.path().join("calls.log");
    let home = TempHome::new();
    let out = home
        .command(&["audit-prep", "C-1", "--head", &head, "--project"])
        .arg(&root)
        .arg("--slot-dir")
        .arg(slot.path())
        .current_dir(&root)
        .env("PATH", path)
        .env("CARGO", tools.path().join("cargo"))
        .env("FAKE_CALLS", &log)
        .env("MOAI_TEST_MACHINE", machine(1000))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let said = format!(
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!out.status.success(), "{said}");
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .contains("free disk under the floor: limit 10 percent, free 9 percent"),
        "{said}"
    );
    assert_eq!(calls(&log), "", "{said}");
    assert!(!root.join(".claude/worktrees/audit-1").exists(), "{said}");
}

// ---- the help

/// The words of the `--min-free-gb` option in one `--help` text, joined by single spaces.
fn floor_help(args: &[&str]) -> String {
    let out = Command::new(common::MOAI_BIN)
        .args(args)
        .arg("--help")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let start = text
        .find("--min-free-gb")
        .unwrap_or_else(|| panic!("{args:?}: no --min-free-gb in\n{text}"));
    let rest = &text[start..];
    // The option ends at the next option line, which starts with spaces and two dashes.
    let end = rest[1..].find("\n      --").map_or(rest.len(), |i| i + 1);
    rest[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

/// AC-4 (REQ-6): the help of the flag says where the floor comes from and that the flag can only
/// raise it, on all three commands.
#[test]
fn the_help_of_the_floor_flag_says_where_it_comes_from() {
    for args in [
        &["check", "affected"][..],
        &["check", "fast"],
        &["audit-prep"],
    ] {
        let help = floor_help(args);
        assert!(help.contains("limits.json"), "{args:?}: {help}");
        assert!(help.contains("can only raise"), "{args:?}: {help}");
        assert!(!help.contains("default: 50"), "{args:?}: {help}");
    }
}
