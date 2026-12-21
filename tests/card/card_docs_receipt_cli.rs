//! SPEC-20261221-docs-only-receipt-reuse: a head that changes only documents stands on the
//! card-set receipt of an earlier head. The tests run the real binary and the readers on
//! throwaway git repositories (no user state): the earlier receipt is a hand-written summary
//! line in the repository's own `target/` folder, as a lane's `check affected` run leaves it.
#![cfg(unix)]

use crate::common::MOAI_BIN;
use moai_cli::card::ready_receipt_docs::{docs_range, line_for, verify_line, MAX_HOPS};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = crate::common::git::command()
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn commit(root: &Path, what: &str) -> String {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", what]);
    git(root, &["rev-parse", "HEAD"])
}

fn folder(root: &Path, head: &str) -> PathBuf {
    root.join("target")
        .join(format!("check-affected-{}", &head[..12]))
}

/// The card-set PASS line a lane's run leaves for `head`, which began at `base`.
fn pass_line(base: &str, head: &str) -> String {
    format!(
        "check-affected base={} head={} targets=1 scans=none selection=card card_rule=2 \
         test-threads=1 diff_check=0 fmt=0 test=0 result=PASS",
        &base[..12],
        &head[..12]
    )
}

fn write_receipt(root: &Path, head: &str, line: &str) {
    let dir = folder(root, head);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("summary.txt"), format!("{line}\n")).unwrap();
}

/// A repository with a base commit, a code commit `earlier` that has a card-set receipt, and the
/// room for docs commits above it.
struct Repo {
    dir: tempfile::TempDir,
    base: String,
    earlier: String,
}

impl Repo {
    fn new() -> Repo {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git(p, &["init", "-q", "-b", "main"]);
        put(p, ".gitignore", "target/\n");
        put(
            p,
            "Cargo.toml",
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\n",
        );
        put(p, "src/lib.rs", "pub fn a() {}\n");
        put(p, "README.md", "one\n");
        put(p, "docs/a.md", "a\n");
        put(p, "skills/moai/SKILL.md", "s\n");
        put(p, "docs-site/content/a.md", "d\n");
        let base = commit(p, "base");
        put(p, "src/lib.rs", "pub fn a() { let _ = 1; }\n");
        let earlier = commit(p, "code");
        write_receipt(p, &earlier, &pass_line(&base, &earlier));
        Repo { dir, base, earlier }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// A docs commit above `parent` (checked out first) that writes `files`, and the line of its
    /// receipt as the writer builds it from the earlier head.
    fn docs_commit(&self, files: &[(&str, &str)]) -> String {
        for (path, text) in files {
            put(self.path(), path, text);
        }
        commit(self.path(), "docs")
    }

    /// The writer's line for `head` standing on `earlier`, saved where the readers look.
    fn receipt_for(&self, earlier: &str, head: &str) -> String {
        let earlier_line =
            fs::read_to_string(folder(self.path(), earlier).join("summary.txt")).unwrap();
        let line = line_for(&earlier_line, earlier, head);
        write_receipt(self.path(), head, &line);
        line
    }
}

fn run_check(root: &Path, range: &str) -> Value {
    let home = tempfile::tempdir().unwrap();
    let out = Command::new(MOAI_BIN)
        .args(["check", "affected", "--card", range])
        .current_dir(root)
        .env("HOME", home.path())
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .output()
        .expect("run moai");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "not JSON ({e}): {text}{}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// AC-2 (REQ-2, REQ-7): the command writes, for a README-only head, the earlier line with the
/// head's own id and the docs word, runs no step, and the line passes the readers' recomputation.
#[test]
fn a_docs_only_head_writes_a_receipt_that_names_the_earlier_one() {
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let answer = run_check(r.path(), &format!("{}..{head}", r.earlier));
    let summary = answer["result"]["summary"].as_str().unwrap_or_else(|| {
        panic!("no summary in {answer}");
    });
    assert!(
        summary.contains(&format!(" head={} ", &head[..12])),
        "{summary}"
    );
    assert!(
        summary.contains(&format!(" docs_receipt_of={} ", &r.earlier[..12])),
        "{summary}"
    );
    assert!(summary.contains(" selection=card "), "{summary}");
    assert!(
        summary.contains(&format!(" base={} ", &r.base[..12])),
        "{summary}"
    );
    assert!(summary.ends_with(" result=PASS"), "{summary}");
    assert_eq!(answer["result"]["steps"], serde_json::json!([]), "{answer}");
    let written = fs::read_to_string(folder(r.path(), &head).join("summary.txt")).unwrap();
    assert_eq!(written.trim_end(), summary);
    assert_eq!(
        verify_line(r.path(), &folder(r.path(), &head), &written, &head),
        Ok(())
    );
}

/// AC-3 (REQ-3): a head that is not safe gets no docs word from the command: a `skills/` file
/// beside the README, a rendered `docs-site/` file, and a base that has no receipt.
#[test]
fn a_head_that_is_not_safe_runs_the_card_check() {
    let r = Repo::new();
    // The command only writes the word through `docs_receipt_line`; the same refusals are asked
    // of the range reader it calls first.
    let mixed = r.docs_commit(&[("README.md", "two\n"), ("skills/moai/SKILL.md", "t\n")]);
    assert!(docs_range(r.path(), &r.earlier, &mixed).is_err());
    let site = r.docs_commit(&[("docs-site/content/a.md", "e\n")]);
    assert!(docs_range(r.path(), &mixed, &site).is_err());
    // A base with no receipt file: the writer finds no line to stand on.
    let first = r.docs_commit(&[("README.md", "three\n")]);
    let second = r.docs_commit(&[("README.md", "four\n")]);
    assert!(docs_range(r.path(), &first, &second).is_ok());
    assert!(!folder(r.path(), &first).exists());
    let line = line_for(&pass_line(&first, &second), &first, &second);
    assert!(
        verify_line(r.path(), &folder(r.path(), &second), &line, &second).is_err(),
        "no receipt of the earlier head stands beside it"
    );
}

/// AC-4 (REQ-4, REQ-5): the readers recompute and refuse a forged line.
#[test]
fn the_readers_recompute_and_refuse_a_forged_line() {
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let good = r.receipt_for(&r.earlier, &head);
    let at = folder(r.path(), &head);
    assert_eq!(verify_line(r.path(), &at, &good, &head), Ok(()));

    // An earlier head that is not an ancestor of the head.
    git(r.path(), &["checkout", "-q", "-b", "other", &r.base]);
    put(r.path(), "docs/b.md", "b\n");
    let stray = commit(r.path(), "stray");
    git(r.path(), &["checkout", "-q", "main"]);
    write_receipt(r.path(), &stray, &pass_line(&r.base, &stray));
    let forged = line_for(&pass_line(&r.base, &head), &stray, &head);
    assert!(verify_line(r.path(), &at, &forged, &head).is_err());

    // A hop that changes code.
    let code = r.docs_commit(&[("src/lib.rs", "pub fn b() {}\n")]);
    let after = r.docs_commit(&[("README.md", "five\n")]);
    let line = line_for(&pass_line(&r.base, &code), &code, &after);
    write_receipt(r.path(), &code, &pass_line(&r.base, &code));
    assert!(verify_line(r.path(), &folder(r.path(), &after), &line, &after).is_ok());
    let over_code = line_for(&pass_line(&r.base, &after), &r.earlier, &after);
    assert!(verify_line(r.path(), &folder(r.path(), &after), &over_code, &after).is_err());

    // No receipt file of the earlier head.
    fs::remove_file(folder(r.path(), &r.earlier).join("summary.txt")).unwrap();
    assert!(verify_line(r.path(), &at, &good, &head).is_err());

    // A chain longer than the cap.
    let r = Repo::new();
    let mut prev = r.earlier.clone();
    let mut last_line = String::new();
    for i in 0..=MAX_HOPS {
        let next = r.docs_commit(&[("README.md", &format!("n{i}\n"))]);
        last_line = r.receipt_for(&prev, &next);
        prev = next;
    }
    assert!(verify_line(r.path(), &folder(r.path(), &prev), &last_line, &prev).is_err());
}

/// REQ-6: a line that stands on an earlier run's result is no receipt, docs word or not.
#[test]
fn a_reused_line_stays_no_receipt_beside_the_docs_word() {
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let line = r.receipt_for(&r.earlier, &head);
    let reused = format!("{line} reused_of=/x");
    assert!(verify_line(r.path(), &folder(r.path(), &head), &reused, &head).is_err());
}

/// AC-6 (REQ-8, REQ-9, REQ-14): the tier of a docs head is still read from its paths: a floor
/// path is no document of the list, so a head that carries one is never on this route.
#[test]
fn a_docs_head_is_still_scanned_and_tier_two_still_needs_a_pass() {
    let r = Repo::new();
    let floor = r.docs_commit(&[("README.md", "two\n"), ("CLAUDE.md", "rules\n")]);
    assert!(docs_range(r.path(), &r.earlier, &floor).is_err());
    let plain = r.docs_commit(&[("docs/c.md", "c\n")]);
    assert!(docs_range(r.path(), &floor, &plain).is_ok());
}

/// AC-7 (REQ-1 to REQ-5): each dangerous path refuses in a throwaway repository, by the real
/// command or by the readers it feeds.
#[test]
fn the_dangerous_paths_each_refuse_in_a_throwaway_repo() {
    let r = Repo::new();
    // (a) README only: reused.
    let a = r.docs_commit(&[("README.md", "two\n")]);
    assert!(docs_range(r.path(), &r.earlier, &a).is_ok());
    // (b) a skills file beside it: not reused.
    let b = r.docs_commit(&[("README.md", "three\n"), ("skills/moai/SKILL.md", "u\n")]);
    assert!(docs_range(r.path(), &a, &b).is_err());
    // (c) a docs file turned into a link: not reused.
    std::os::unix::fs::symlink("../src/lib.rs", r.path().join("docs/link.md")).unwrap();
    let c = commit(r.path(), "link");
    assert!(docs_range(r.path(), &b, &c).is_err());
    // A document renamed into code: not reused (both names are read).
    git(r.path(), &["mv", "docs/a.md", "src/moved.rs"]);
    let d = commit(r.path(), "move");
    assert!(docs_range(r.path(), &c, &d).is_err());
    // An empty range changes nothing: not reused.
    assert!(docs_range(r.path(), &d, &d).is_err());
    // (e) the earlier receipt is gone: refused by the reader, though the range itself is fine.
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "six\n")]);
    let line = r.receipt_for(&r.earlier, &head);
    let at = folder(r.path(), &head);
    assert_eq!(verify_line(r.path(), &at, &line, &head), Ok(()));
    fs::remove_file(folder(r.path(), &r.earlier).join("summary.txt")).unwrap();
    assert!(verify_line(r.path(), &at, &line, &head).is_err());
    // (f) the earlier receipt failed, or is the receipt of another head.
    let failed = pass_line(&r.base, &r.earlier).replace("result=PASS", "result=FAIL");
    write_receipt(r.path(), &r.earlier, &failed);
    assert!(verify_line(r.path(), &at, &line, &head).is_err());
    write_receipt(r.path(), &r.earlier, &pass_line(&r.base, &head));
    assert!(verify_line(r.path(), &at, &line, &head).is_err());
}
