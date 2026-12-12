//! SPEC-20261129-skill-manifest-command: `moai skill-manifest check|write`, the check and the
//! rewrite of the skill source manifest.
//!
//! The cases of the removed `tests/source_manifest_test.py` live here. Every case builds a
//! temporary package under `skills/moai/`, runs every git and `moai` child with a clean
//! environment and a temporary HOME, and reads or writes no real HOME. The five name prefixes are
//! the selectors of the SPEC's verify commands: `check_`, `write_`, `joined_`, `person_` and
//! `guard_`.
#![cfg(unix)]

mod common;

use common::home::TempHome;
use common::{CleanEnv, MOAI_BIN};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const PACKAGE: &str = "skills/moai";
const IN_PACKAGE: &str = "references/source-manifest.json";
const MANIFEST: &str = "skills/moai/references/source-manifest.json";
const A: &str = "workflows/a.md";
const B: &str = "workflows/b.md";

fn origin(rel: &str) -> Value {
    json!({"kind": "design-spec", "template_id": rel, "adoption": "new", "reason": "first"})
}

/// `<stem> line 1` to `<stem> line 20`: no two files share a line.
fn lines(stem: &str) -> String {
    (1..=20).map(|i| format!("{stem} line {i}\n")).collect()
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap() + "\n"
}

fn show(out: &Output) -> String {
    format!(
        "exit {:?}\n--- stdout\n{}\n--- stderr\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Every regular file under `path` (or `path` itself) with its bytes.
fn bytes_under(path: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    if path.is_file() {
        out.push((path.to_path_buf(), fs::read(path).unwrap()));
    } else {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_symlink() {
                continue;
            }
            out.extend(bytes_under(&entry.path()));
        }
    }
    out.sort();
    out
}

/// A temporary folder holding a small package whose manifest `write` produced.
struct Package {
    dir: TempDir,
    root: PathBuf,
    home: TempHome,
}

impl Package {
    /// The files and the entries, no repository and no hashes yet.
    fn bare() -> Package {
        let dir = tempfile::Builder::new()
            .prefix("moai-test-skill-manifest-")
            .tempdir()
            .unwrap();
        let root = dir.path().join("repo");
        fs::create_dir_all(&root).unwrap();
        let package = Package {
            dir,
            root,
            home: TempHome::new(),
        };
        let mut files = serde_json::Map::new();
        for (rel, content) in [
            ("SKILL.md", "# moai\n".to_string()),
            (A, lines("a")),
            (B, lines("b")),
        ] {
            package.put(rel, &content);
            files.insert(
                rel.to_string(),
                json!({"sha256": "0", "origin": origin(rel)}),
            );
        }
        package.save(&json!({
            "schema_version": 1,
            "covers": "every package file except this manifest",
            "files": files,
        }));
        package
    }

    fn new() -> Package {
        let package = Package::bare();
        package.ok("write");
        package
    }

    /// `new` in a repository with one commit on `main`.
    fn repository() -> Package {
        let package = Package::new();
        package.git(&["init", "-q", "-b", "main"]);
        package.commit("base");
        package
    }

    fn file(&self, rel: &str) -> PathBuf {
        self.root.join(PACKAGE).join(rel)
    }

    fn put(&self, rel: &str, content: &str) {
        let path = self.file(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.file(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
    }

    fn text(&self) -> String {
        self.read(IN_PACKAGE)
    }

    fn manifest(&self) -> Value {
        serde_json::from_str(&self.text()).unwrap()
    }

    fn save(&self, manifest: &Value) {
        self.put(IN_PACKAGE, &pretty(manifest));
    }

    fn keys(&self) -> Vec<String> {
        self.manifest()["files"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    }

    /// A new package file with its entry appended, as a person writes it.
    fn add(&self, rel: &str) {
        self.put(rel, &format!("{rel}\n"));
        let mut manifest = self.manifest();
        manifest["files"][rel] = json!({"sha256": "", "origin": origin(rel)});
        self.save(&manifest);
    }

    fn set_reason(&self, rel: &str, reason: &str) {
        let mut manifest = self.manifest();
        manifest["files"][rel]["origin"]["reason"] = json!(reason);
        self.save(&manifest);
    }

    fn edit_line(&self, rel: &str, n: usize, new: &str) {
        let old = self.read(rel);
        let mut all: Vec<String> = old.split_inclusive('\n').map(str::to_string).collect();
        all[n - 1] = format!("{new}\n");
        self.put(rel, &all.concat());
    }

    fn command(&self, program: Command) -> Command {
        let mut command = program;
        command
            .clean_env()
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .current_dir(&self.root);
        command
    }

    fn git_raw(&self, args: &[&str]) -> Output {
        self.command(common::git::command())
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(["-c", "merge.conflictStyle=merge"])
            .args(args)
            .output()
            .expect("spawn git")
    }

    fn git(&self, args: &[&str]) -> String {
        let out = self.git_raw(args);
        assert!(out.status.success(), "git {args:?}: {}", show(&out));
        String::from_utf8(out.stdout).unwrap()
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    /// Commits `theirs` on a side branch and `ours` on `main` (each with its manifest
    /// rewritten), then merges the side branch into `main` and returns the merge result.
    fn merge(&self, ours: impl Fn(&Package), theirs: impl Fn(&Package)) -> Output {
        self.git(&["checkout", "-q", "-b", "side"]);
        theirs(self);
        self.ok("write");
        self.commit("theirs");
        self.git(&["checkout", "-q", "main"]);
        ours(self);
        self.ok("write");
        self.commit("ours");
        self.git_raw(&["merge", "-q", "--no-edit", "side"])
    }

    /// Runs `moai skill-manifest <action>`; a run that does not end within a minute fails.
    fn run(&self, action: &str) -> Output {
        let mut child = self
            .command(Command::new(MOAI_BIN))
            .args(["skill-manifest", action, "--dir"])
            .arg(&self.root)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn moai");
        let started = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if started.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("skill-manifest {action} did not end");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        child.wait_with_output().unwrap()
    }

    fn result(out: &Output) -> Value {
        let value: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("no JSON answer ({e}): {}", show(out)));
        value["result"].clone()
    }

    /// A run that answers PASS and exits 0.
    fn ok(&self, action: &str) -> Value {
        let out = self.run(action);
        assert_eq!(out.status.code(), Some(0), "{action}: {}", show(&out));
        let result = Self::result(&out);
        assert_eq!(result["result"], "PASS", "{action}: {}", show(&out));
        result
    }

    /// A `check` that answers FAIL and exits 1.
    fn stale(&self) -> Value {
        let out = self.run("check");
        assert_eq!(out.status.code(), Some(1), "check: {}", show(&out));
        let result = Self::result(&out);
        assert_eq!(result["result"], "FAIL", "check: {}", show(&out));
        result
    }

    /// A run that a person has to settle: exit 1, an error answer, the manifest unchanged.
    fn refused(&self, action: &str, says: &[&str]) {
        let before = fs::read(self.root.join(MANIFEST)).ok();
        let out = self.run(action);
        assert_eq!(out.status.code(), Some(1), "{action}: {}", show(&out));
        let value: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("no JSON answer ({e}): {}", show(&out)));
        assert_eq!(value["ok"], false, "{action}: {}", show(&out));
        let message = value["error"]["message"].as_str().unwrap_or_default();
        for word in says {
            assert!(message.contains(word), "{action} says `{word}`: {message}");
        }
        assert_eq!(fs::read(self.root.join(MANIFEST)).ok(), before, "{action}");
    }
}

#[test]
fn check_names_a_stale_entry_and_a_gone_file_and_writes_nothing() {
    let p = Package::new();
    let clean = p.ok("check");
    assert_eq!(clean["changed"], json!([]));
    assert_eq!(clean["dropped"], json!([]));
    assert_eq!(clean["conflicted"], false);
    p.put(A, &(lines("a") + "more\n"));
    fs::remove_file(p.file(B)).unwrap();
    let before = p.text();
    let stale = p.stale();
    assert_eq!(stale["changed"], json!([A]));
    assert_eq!(stale["dropped"], json!([B]));
    assert_eq!(p.text(), before, "check writes nothing");
}

// SPEC-20261129-manifest-python-removal AC-9: `tools/self_check.sh` runs `check` on a package
// whose manifest may be gone, and that must not pass.
#[test]
fn check_without_a_manifest_fails_and_writes_nothing() {
    let p = Package::new();
    fs::remove_file(p.file(IN_PACKAGE)).unwrap();
    let files = bytes_under(&p.root);
    let home = p.home.snapshot();
    // `refused` asserts exit 1, an error answer and a manifest that is still not there.
    p.refused("check", &[MANIFEST]);
    assert_eq!(bytes_under(&p.root), files);
    assert_eq!(p.home.snapshot(), home);
}

#[test]
fn check_wants_the_sorted_key_order() {
    let p = Package::new();
    p.add("references/m.md");
    p.ok("write");
    // The same entries in another order are not what `write` produces.
    let mut manifest = p.manifest();
    let files = manifest["files"].as_object().unwrap().clone();
    let reversed: serde_json::Map<String, Value> = files.into_iter().rev().collect();
    manifest["files"] = Value::Object(reversed);
    p.save(&manifest);
    let stale = p.stale();
    assert_eq!(stale["changed"], json!([]));
    p.ok("write");
    p.ok("check");
}

#[test]
fn write_recomputes_sorts_drops_and_writes_only_a_change() {
    let p = Package::new();
    p.put(A, &(lines("a") + "more\n"));
    p.add("references/m.md");
    assert_eq!(
        p.keys().last().unwrap(),
        "references/m.md",
        "appended by hand"
    );
    fs::remove_file(p.file(B)).unwrap();
    let before = p.text();
    let report = p.ok("write");
    assert_eq!(report["written"], true);
    assert_eq!(report["changed"], json!(["references/m.md", A]));
    assert_eq!(report["dropped"], json!([B]));
    assert_ne!(p.text(), before);
    assert_eq!(p.keys(), ["SKILL.md", "references/m.md", A]);
    // The hash is the one of the bytes on disk.
    let want: String = Sha256::digest(p.read(A).as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(p.manifest()["files"][A]["sha256"], want);
    let once = p.text();
    assert_eq!(p.ok("write")["written"], false);
    assert_eq!(p.text(), once);
    p.ok("check");
}

#[test]
fn write_keeps_the_manifest_mode_and_leaves_no_other_file() {
    let p = Package::new();
    let path = p.file(IN_PACKAGE);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    p.put(A, &(lines("a") + "more\n"));
    assert_eq!(p.ok("write")["written"], true);
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
    let names: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["source-manifest.json"]);
}

#[test]
fn write_keeps_the_other_keys_in_place_and_non_ascii_text() {
    let p = Package::new();
    p.set_reason(A, "첫 판");
    let mut manifest = p.manifest();
    manifest["zz_note"] = json!("kept");
    p.save(&manifest);
    p.put(A, &(lines("a") + "more\n"));
    p.ok("write");
    let top: Vec<String> = p.manifest().as_object().unwrap().keys().cloned().collect();
    assert_eq!(top, ["schema_version", "covers", "files", "zz_note"]);
    assert!(p.text().contains("첫 판"), "{}", p.text());
    assert!(p.text().ends_with("}\n") && !p.text().ends_with("\n\n"));
}

#[test]
fn write_does_not_read_a_heading_underline_as_a_conflict() {
    let p = Package::new();
    p.put(A, "Title\n=======\n");
    p.ok("write");
    p.ok("check");
}

#[test]
fn joined_a_conflict_only_in_the_hash_is_resolved_by_one_write() {
    let p = Package::repository();
    let merge = p.merge(
        |p| p.edit_line(A, 1, "ours"),
        |p| p.edit_line(A, 20, "theirs"),
    );
    assert!(!merge.status.success(), "the hash line conflicts");
    assert!(p.text().contains("<<<<<<< "));
    assert!(!p.read(A).contains("<<<<<<< "));
    p.stale();
    let report = p.ok("write");
    assert_eq!(report["conflicted"], true);
    assert!(!p.text().contains("<<<<<<< "));
    p.ok("check");
    assert_eq!(p.manifest()["files"][A]["origin"], origin(A));
}

#[test]
fn joined_different_skill_files_on_each_side_check_clean_after_write() {
    let p = Package::repository();
    let merge = p.merge(
        |p| p.edit_line(A, 1, "ours"),
        |p| p.edit_line(B, 20, "theirs"),
    );
    if !merge.status.success() {
        p.ok("write");
    }
    p.ok("check");
}

#[test]
fn joined_an_unmerged_manifest_is_read_from_the_index_stages() {
    let p = Package::repository();
    p.merge(
        |p| p.edit_line(A, 1, "ours"),
        |p| {
            p.edit_line(A, 20, "theirs");
            p.add("references/t.md");
        },
    );
    // The work tree holds our side alone, with no marker: only the stages know their entry.
    let ours = p.git(&["show", &format!(":2:{MANIFEST}")]);
    p.put(IN_PACKAGE, &ours);
    assert!(!ours.contains("references/t.md"));
    let report = p.ok("write");
    assert_eq!(report["conflicted"], true);
    assert!(p.keys().contains(&"references/t.md".to_string()));
    p.git(&["add", MANIFEST]);
    assert_eq!(
        p.ok("check")["conflicted"],
        false,
        "a resolved manifest has no stages"
    );
}

#[test]
fn joined_an_origin_changed_on_one_side_is_kept() {
    let p = Package::repository();
    let merge = p.merge(
        |p| {
            p.edit_line(A, 1, "ours");
            p.set_reason(A, "first, then ours");
        },
        |p| p.edit_line(A, 20, "theirs"),
    );
    assert!(!merge.status.success());
    p.ok("write");
    assert_eq!(
        p.manifest()["files"][A]["origin"]["reason"],
        "first, then ours"
    );
    p.ok("check");
}

#[test]
fn joined_entries_added_on_both_sides_are_both_kept() {
    let p = Package::repository();
    p.merge(|p| p.add("references/x.md"), |p| p.add("references/y.md"));
    p.ok("write");
    assert_eq!(
        p.keys(),
        ["SKILL.md", "references/x.md", "references/y.md", A, B]
    );
    p.ok("check");
}

/// A diff3-style manifest over the whole object, with or without the common section.
fn marked(ours: &str, base: Option<&str>, theirs: &str) -> String {
    let mut text = format!("<<<<<<< ours\n{ours}");
    if let Some(base) = base {
        text.push_str("||||||| base\n");
        text.push_str(base);
    }
    text.push_str("=======\n");
    text.push_str(theirs);
    text.push_str(">>>>>>> theirs\n");
    text
}

#[test]
fn joined_diff3_markers_without_a_repository_are_chosen_three_way() {
    let p = Package::new();
    let base = p.manifest();
    let mut ours = base.clone();
    ours["files"][A]["origin"]["reason"] = json!("ours");
    let mut theirs = base.clone();
    theirs["files"][A]["sha256"] = json!("2");
    let (base, ours, theirs) = (pretty(&base), pretty(&ours), pretty(&theirs));
    p.put(IN_PACKAGE, &marked(&ours, Some(&base), &theirs));
    assert_eq!(p.ok("write")["conflicted"], true);
    assert_eq!(p.manifest()["files"][A]["origin"]["reason"], "ours");
    p.ok("check");
    // Without the common section only equal sides pass.
    p.put(IN_PACKAGE, &marked(&ours, None, &theirs));
    p.refused("write", &["differs between the sides", A, "reason"]);
}

#[test]
fn person_an_origin_changed_on_both_sides_is_not_chosen() {
    let p = Package::repository();
    p.merge(
        |p| {
            p.edit_line(A, 1, "ours");
            p.set_reason(A, "first, ours");
        },
        |p| {
            p.edit_line(A, 20, "theirs");
            p.set_reason(A, "first, theirs");
        },
    );
    p.refused("write", &[A, "reason"]);
}

#[test]
fn person_a_skill_file_still_in_conflict_stops_the_write() {
    let p = Package::repository();
    p.merge(
        |p| p.edit_line(A, 10, "ours"),
        |p| p.edit_line(A, 10, "theirs"),
    );
    p.refused("write", &["conflict markers remain in", A]);
}

#[test]
fn person_a_file_without_an_entry_is_named() {
    let p = Package::new();
    p.put("references/new.md", "new\n");
    for action in ["check", "write"] {
        p.refused(action, &["no entry", "origin", "references/new.md"]);
    }
}

#[test]
fn person_a_key_written_twice_is_named() {
    let p = Package::new();
    let text = p.text();
    let from = text.find("    \"workflows/a.md\"").unwrap();
    let to = text.find("    \"workflows/b.md\"").unwrap();
    let twice = format!("{}{}{}", &text[..to], &text[from..to], &text[to..]);
    p.put(IN_PACKAGE, &twice);
    for action in ["check", "write"] {
        p.refused(action, &["`workflows/a.md`", "twice"]);
    }
}

#[test]
fn person_an_unclosed_conflict_block_is_named() {
    let p = Package::new();
    let text = p.text();
    p.put(IN_PACKAGE, &format!("<<<<<<< ours\n{text}"));
    p.refused("write", &["unclosed conflict block"]);
}

#[test]
fn guard_a_link_in_the_package_is_refused() {
    let p = Package::new();
    symlink("a.md", p.file("workflows/link.md")).unwrap();
    for action in ["check", "write"] {
        p.refused(action, &["workflows/link.md is a link"]);
    }
}

#[test]
fn guard_a_fifo_is_refused_without_reading_it() {
    let p = Package::new();
    let pipe = p.file("workflows/pipe");
    let name = CString::new(pipe.as_os_str().as_bytes()).unwrap();
    // SAFETY: `name` is a NUL-terminated path inside this test's temporary folder.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    // Reading a FIFO would block for ever; `run` fails a command that does not end.
    for action in ["check", "write"] {
        p.refused(action, &["workflows/pipe is not a regular file"]);
    }
}

#[test]
fn guard_a_linked_path_to_the_manifest_changes_nothing_outside() {
    for linked in ["skills", "skills/moai", "skills/moai/references", MANIFEST] {
        let p = Package::new();
        let outside = p.dir.path().join("outside");
        let real = p.root.join(linked);
        fs::rename(&real, &outside).unwrap();
        symlink(&outside, &real).unwrap();
        // A stale entry, so a command that followed the link would write.
        fs::write(p.root.join(PACKAGE).join(A), "changed\n").unwrap();
        let before = bytes_under(&outside);
        for action in ["check", "write"] {
            p.refused(action, &[&format!("{linked} is a link")]);
        }
        assert_eq!(bytes_under(&outside), before, "{linked}");
    }
}
