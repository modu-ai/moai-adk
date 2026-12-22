//! SPEC-20261221-docs-only-receipt-reuse: a head that changes only documents stands on the
//! card-set receipt of an earlier head. The tests run the real binary and the readers on
//! throwaway git repositories and a throwaway home (no user state): the earlier receipt is a
//! summary line in the repository's own `target/` folder, with the ledger row of the runner when
//! it stands for a run that happened, as a lane's `check affected` run leaves both.
#![cfg(unix)]

use crate::common::MOAI_BIN;
use moai_cli::card::land::runner_row;
use moai_cli::card::ready_receipt_docs::{docs_range, line_for, verify_line_in, MAX_HOPS};
use moai_cli::ledger;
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

/// The profile that gives the fixture a project id, so the home's ledger holds its runner rows.
const PROFILE: &str =
    "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
     \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"]}";

/// [`PROFILE`] that also declares one check beside the fixture's cargo.
const DECLARING: &str =
    "{\"schema_version\": 2, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
     \"tools\": [\"rust\"], \"development_methods\": [\"TDD\"], \"hosts\": [\"claude\"], \
     \"checks\": [{\"id\": \"lint\", \"command\": \"echo lint\"}]}";

/// A repository with a base commit, a code commit `earlier` that has a card-set receipt, and the
/// room for docs commits above it.
struct Repo {
    dir: tempfile::TempDir,
    home: tempfile::TempDir,
    base: String,
    earlier: String,
}

impl Repo {
    fn new() -> Repo {
        Repo::with_profile(PROFILE)
    }

    /// The fixture with `profile` as its project profile.
    fn with_profile(profile: &str) -> Repo {
        let dir = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let p = dir.path();
        ledger::register(home.path(), "demo").unwrap();
        git(p, &["init", "-q", "-b", "main"]);
        put(p, moai_cli::project_state!("project.yaml"), profile);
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
        let r = Repo {
            dir,
            home,
            base,
            earlier,
        };
        r.ran(&r.earlier, &pass_line(&r.base, &r.earlier));
        r
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// The receipt of a run of `head`: the summary file and the runner's ledger row.
    fn ran(&self, head: &str, line: &str) {
        write_receipt(self.path(), head, line);
        let answer = runner_row::record(
            self.path(),
            self.home.path(),
            &folder(self.path(), head),
            line,
        );
        assert_eq!(answer["written"], Value::Bool(true), "{answer}");
    }

    /// The readers' recomputation of `line` against this fixture's ledger.
    fn verify(&self, folder: &Path, line: &str, head: &str) -> Result<(), String> {
        verify_line_in(self.path(), self.home.path(), folder, line, head)
    }

    /// A docs commit above `parent` (checked out first) that writes `files`, and the line of its
    /// receipt as the writer builds it from the earlier head.
    fn docs_commit(&self, files: &[(&str, &str)]) -> String {
        for (path, text) in files {
            put(self.path(), path, text);
        }
        commit(self.path(), "docs")
    }

    /// The writer's line for `head` standing on `earlier`, saved where the readers look, with the
    /// row the command appends for it.
    fn receipt_for(&self, earlier: &str, head: &str) -> String {
        let earlier_line =
            fs::read_to_string(folder(self.path(), earlier).join("summary.txt")).unwrap();
        let line = line_for(&earlier_line, earlier, head);
        self.ran(head, &line);
        line
    }
}

fn run_check(r: &Repo, range: &str) -> Value {
    let out = Command::new(MOAI_BIN)
        .args(["check", "affected", "--card", range])
        .current_dir(r.path())
        .env("HOME", r.home.path())
        .env_remove("MOAI_HOME")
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
    let answer = run_check(&r, &format!("{}..{head}", r.earlier));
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
    assert_eq!(r.verify(&folder(r.path(), &head), &written, &head), Ok(()));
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
        r.verify(&folder(r.path(), &second), &line, &second)
            .is_err(),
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
    assert_eq!(r.verify(&at, &good, &head), Ok(()));

    // An earlier head that is not an ancestor of the head.
    git(r.path(), &["checkout", "-q", "-b", "other", &r.base]);
    put(r.path(), "docs/b.md", "b\n");
    let stray = commit(r.path(), "stray");
    git(r.path(), &["checkout", "-q", "main"]);
    r.ran(&stray, &pass_line(&r.base, &stray));
    let forged = line_for(&pass_line(&r.base, &head), &stray, &head);
    assert!(r.verify(&at, &forged, &head).is_err());

    // A sibling that differs from the head in documents only is still no ancestor of it.
    git(r.path(), &["checkout", "-q", "-b", "sibling", &r.earlier]);
    put(r.path(), "docs/sibling.md", "s\n");
    let sibling = commit(r.path(), "sibling");
    git(r.path(), &["checkout", "-q", "main"]);
    assert!(docs_range(r.path(), &sibling, &head).is_err());
    r.ran(&sibling, &pass_line(&r.base, &sibling));
    let beside = line_for(&pass_line(&r.base, &head), &sibling, &head);
    assert!(r.verify(&at, &beside, &head).is_err());

    // A hop that changes code.
    let code = r.docs_commit(&[("src/lib.rs", "pub fn b() {}\n")]);
    let after = r.docs_commit(&[("README.md", "five\n")]);
    let line = line_for(&pass_line(&r.base, &code), &code, &after);
    r.ran(&code, &pass_line(&r.base, &code));
    assert!(r.verify(&folder(r.path(), &after), &line, &after).is_ok());
    let over_code = line_for(&pass_line(&r.base, &after), &r.earlier, &after);
    assert!(r
        .verify(&folder(r.path(), &after), &over_code, &after)
        .is_err());

    // No receipt file of the earlier head.
    fs::remove_file(folder(r.path(), &r.earlier).join("summary.txt")).unwrap();
    assert!(r.verify(&at, &good, &head).is_err());

    // A chain longer than the cap.
    let r = Repo::new();
    let mut prev = r.earlier.clone();
    let mut last_line = String::new();
    for i in 0..=MAX_HOPS {
        let next = r.docs_commit(&[("README.md", &format!("n{i}\n"))]);
        last_line = r.receipt_for(&prev, &next);
        prev = next;
    }
    assert!(r
        .verify(&folder(r.path(), &prev), &last_line, &prev)
        .is_err());
}

/// REQ-6: a line that stands on an earlier run's result is no receipt, docs word or not.
#[test]
fn a_reused_line_stays_no_receipt_beside_the_docs_word() {
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let line = r.receipt_for(&r.earlier, &head);
    let reused = format!("{line} reused_of=/x");
    assert!(r.verify(&folder(r.path(), &head), &reused, &head).is_err());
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
    assert_eq!(r.verify(&at, &line, &head), Ok(()));
    fs::remove_file(folder(r.path(), &r.earlier).join("summary.txt")).unwrap();
    assert!(r.verify(&at, &line, &head).is_err());
    // (f) the earlier receipt failed, or is the receipt of another head.
    let failed = pass_line(&r.base, &r.earlier).replace("result=PASS", "result=FAIL");
    r.ran(&r.earlier, &failed);
    assert!(r.verify(&at, &line, &head).is_err());
    write_receipt(r.path(), &r.earlier, &pass_line(&r.base, &head));
    assert!(r.verify(&at, &line, &head).is_err());
}

/// The writer stands only on a receipt a run wrote (C-1160 repair): a hand-written line, or a
/// line that is no card-set result, is never reused, at the first docs commit or a later one.
#[test]
fn the_real_command_reuses_only_a_card_set_receipt_a_run_wrote() {
    // A card-set line by hand, with no runner row: the card check runs.
    let r = Repo::new();
    let base = r.base.clone();
    let hand = r.docs_commit(&[("src/lib.rs", "pub fn c() {}\n")]);
    write_receipt(r.path(), &hand, &pass_line(&base, &hand));
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let line = run_in(&r, &format!("{hand}..{head}"));
    assert!(!opens(&line), "{line}");

    // A run's line that is no card-set result (no `selection=card`): the card check runs.
    let r = Repo::new();
    let full = pass_line(&r.base, &r.earlier).replace(" selection=card card_rule=2", "");
    r.ran(&r.earlier, &full);
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(!opens(&line), "{line}");

    // The receipt of a run: reused, and again above the reused line.
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(opens(&line), "{line}");
    let again = r.docs_commit(&[("docs/a.md", "b\n")]);
    let line = run_in(&r, &format!("{head}..{again}"));
    assert!(opens(&line), "{line}");
}

/// REQ-2: a project with a scan table answers `listed:0` for a document no scan reads. The
/// selection holds no test target, so the reuse opens there too.
#[test]
fn a_scan_table_that_picks_nothing_keeps_the_reuse_open() {
    let r = Repo::new();
    put(r.path(), "tests/notes.rs", "#[test]\nfn notes_rule() {}\n");
    put(
        r.path(),
        "tools/repo_scans.json",
        "{\"scans\": [{\"id\": \"notes-rule\", \"tests\": [\"tests/notes.rs::notes_rule\"], \
         \"checks\": [\"cargo test --offline --locked --test notes notes_rule\"], \
         \"rules\": [\"tests/notes.rs\"], \"scope\": [{\"prefix\": \"notes/\"}], \
         \"rejects\": \"a note the rule refuses\"}]}\n",
    );
    let earlier = commit(r.path(), "a scan table");
    r.ran(&earlier, &pass_line(&r.base, &earlier));
    let head = r.docs_commit(&[("docs/a.md", "b\n")]);
    let line = run_in(&r, &format!("{earlier}..{head}"));
    assert!(opens(&line), "{line}");
}

// ---- the real command in a throwaway repository (SPEC AC-7, criterion 2 of the card) ---------------

/// A folder of fake `cargo` and `rustfmt` that exit 0, in front of the system's `git`, and a slot
/// folder: a card check that does run steps runs them against the fakes.
fn fakes() -> (tempfile::TempDir, String, tempfile::TempDir) {
    use std::os::unix::fs::PermissionsExt;
    let tools = tempfile::tempdir().unwrap();
    for n in ["cargo", "rustfmt"] {
        let path = tools.path().join(n);
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let git_dir = crate::common::git::git_executable()
        .parent()
        .expect("git has a parent directory")
        .to_path_buf();
    let path = crate::common::git::path_env_with(&[tools.path(), &git_dir]);
    let slots = tempfile::tempdir().unwrap();
    fs::write(
        slots.path().join("limits.json"),
        r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    )
    .unwrap();
    (tools, path, slots)
}

/// `moai check affected --card <range>` in the fixture with the fakes, its home holding the
/// ledger; the summary line it wrote.
fn run_in(r: &Repo, range: &str) -> String {
    let (_tools, path, slots) = fakes();
    let out = Command::new(MOAI_BIN)
        .args(["check", "affected", "--card", range, "--slot-dir"])
        .arg(slots.path())
        .current_dir(r.path())
        .env("PATH", path)
        .env("HOME", r.home.path())
        .env_remove("MOAI_HOME")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run moai");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let v: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "not JSON ({e}): {text}{}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(v["ok"], Value::Bool(true), "{v}");
    v["result"]["summary"]
        .as_str()
        .expect("a summary line")
        .to_string()
}

fn opens(line: &str) -> bool {
    line.split(' ').any(|w| w.starts_with("docs_receipt_of="))
}

/// SPEC-20261221-declared-checks-with-rust AC-6 (REQ-10): a repository with cargo and declared
/// checks takes no docs-only shortcut. A README-only head runs its card check, the declared check
/// included.
#[test]
fn a_mixed_repository_runs_its_declared_checks_on_a_docs_head() {
    let r = Repo::with_profile(DECLARING);
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(!opens(&line), "{line}");
    assert!(line.split(' ').any(|w| w == "check=0"), "{line}");
    assert!(line.ends_with(" result=PASS"), "{line}");
}

/// [`PROFILE`] in a schema this binary does not know: the profile cannot be read, and the project
/// id is still there for the ledger.
const UNKNOWN_SCHEMA: &str =
    "{\"schema_version\": 9, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
     \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"]}";

/// SPEC-20261221-declared-checks-with-rust REQ-7: a cargo repository whose profile cannot be read
/// takes no docs-only shortcut, so its line says `declared=unreadable` and never copies an earlier
/// line that does not.
#[test]
fn a_docs_head_with_an_unreadable_profile_says_so() {
    let r = Repo::with_profile(UNKNOWN_SCHEMA);
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(!opens(&line), "{line}");
    assert!(
        line.split(' ').any(|w| w == "declared=unreadable"),
        "{line}"
    );
    assert!(line.ends_with(" result=PASS"), "{line}");
}

/// AC-7 (a)-(f) by the real command: the reuse opens for a README-only head and for nothing
/// else. Each case is a fresh repository with its own earlier receipt.
#[test]
fn the_real_command_opens_the_reuse_for_a_readme_only_head_and_for_nothing_else() {
    // (a) README only: the line names the earlier head and the readers accept it.
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(opens(&line), "{line}");
    println!("(a) {line}");
    // A second docs head on top of it: the chain of two hops still opens.
    let again = r.docs_commit(&[("docs/a.md", "b\n")]);
    let line = run_in(&r, &format!("{head}..{again}"));
    assert!(opens(&line), "{line}");
    println!("(a, second hop) {line}");

    // (b) a `skills/` file in the same head.
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n"), ("skills/moai/SKILL.md", "t\n")]);
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(!opens(&line), "{line}");
    println!("(b) {line}");

    // (c) a docs file turned into a link.
    let r = Repo::new();
    std::os::unix::fs::symlink("../src/lib.rs", r.path().join("docs/link.md")).unwrap();
    let head = commit(r.path(), "link");
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(!opens(&line), "{line}");
    println!("(c) {line}");

    // (d) a document a test reads: the test target joins the selection, so the card check runs.
    let r = Repo::new();
    put(
        r.path(),
        "tests/reads_docs.rs",
        "#[test]\nfn reads() { let _ = include_str!(\"../docs/a.md\"); }\n",
    );
    let earlier = commit(r.path(), "a test that reads docs/a.md");
    r.ran(&earlier, &pass_line(&r.base, &earlier));
    let head = r.docs_commit(&[("docs/a.md", "changed\n")]);
    let line = run_in(&r, &format!("{earlier}..{head}"));
    assert!(!opens(&line), "{line}");
    println!("(d) {line}");

    // (e) the earlier receipt is gone: the command finds no line to stand on.
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    fs::remove_file(folder(r.path(), &r.earlier).join("summary.txt")).unwrap();
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(!opens(&line), "{line}");
    println!("(e, receipt deleted) {line}");
    // ... or it names another head: the line is no receipt of the earlier head.
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    write_receipt(r.path(), &r.earlier, &pass_line(&r.base, &head));
    let line = run_in(&r, &format!("{}..{head}", r.earlier));
    assert!(!opens(&line), "{line}");
    println!("(e, receipt of another head) {line}");

    // (f) a hand-written line: the readers refuse it.
    let r = Repo::new();
    let head = r.docs_commit(&[("README.md", "two\n")]);
    let hand = line_for(&pass_line(&r.base, &head), &head, &head);
    write_receipt(r.path(), &head, &hand);
    assert!(r.verify(&folder(r.path(), &head), &hand, &head).is_err());
    println!("(f) refused: {hand}");
}
