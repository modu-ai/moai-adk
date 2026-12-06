//! #2872 stage 1: `cleanup-plan`, `cleanup-apply`, `cleanup-revert-plan` and `cleanup-revert`
//! on temporary HOME folders only. Every call passes the temporary HOME as its argument and as
//! `HOME`; the real HOME is never read or written. The Rust skill is installed with
//! `update-plan`/`update-apply`, so the host receipt that proves projection extras is real.
#![cfg(unix)]

mod common;
use common::CleanEnv;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;
const NOW: &str = "2026-11-14T01:02:03Z";
const STAMP: &str = "20261114T010203Z";
const REF: &str = "fixture-approved-2872";

fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn chmod(p: &Path, mode: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(mode)).unwrap();
}

fn mkfifo(p: &Path) {
    let st = Command::new("/usr/bin/mkfifo").arg(p).status().unwrap();
    assert!(st.success());
}

/// Every entry under `root` with its bytes (regular files that can be read), its link target
/// (links, never followed) or a kind tag; never opens a FIFO.
fn tree(root: &Path, skip: &[&str]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().display().to_string();
            if skip
                .iter()
                .any(|s| rel == *s || rel.starts_with(&format!("{s}/")))
            {
                continue;
            }
            let m = fs::symlink_metadata(&p).unwrap();
            let v = if m.file_type().is_symlink() {
                format!("link:{}", fs::read_link(&p).unwrap().display())
            } else if m.is_dir() {
                stack.push(p);
                "dir".to_string()
            } else if m.is_file() {
                match fs::read(&p) {
                    Ok(b) => format!("file:{}", sha(&b)),
                    Err(_) => format!("unreadable:{}", m.len()),
                }
            } else {
                "special".to_string()
            };
            out.insert(rel, v);
        }
    }
    out
}

fn run(home: &Path, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> (Value, bool) {
    let mut cmd = Command::new(BIN);
    cmd.args(args)
        .env_remove("MOAI_HOME")
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let pipe = child.stdin.take().unwrap();
    if let Some(s) = stdin {
        common::write_stdin(pipe, s.as_bytes());
    } else {
        drop(pipe);
    }
    let out = child.wait_with_output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(
        |_| json!({"ok": false, "stderr": String::from_utf8_lossy(&out.stderr).to_string()}),
    );
    (v, out.status.success())
}

fn ok(home: &Path, args: &[&str], stdin: Option<&str>) -> Value {
    let (v, success) = run(home, args, stdin, &[]);
    assert!(success && v["ok"] == json!(true), "{args:?}: {v}");
    v["result"].clone()
}

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    stage: PathBuf,
}

impl Fixture {
    fn h(&self) -> &str {
        self.home.to_str().unwrap()
    }
    fn s(&self) -> &str {
        self.stage.to_str().unwrap()
    }
    fn plan(&self) -> Value {
        ok(&self.home, &["cleanup-plan", self.h(), self.s()], None)
    }
    /// Runs the home part, which retires the Go items (the asset list among them): the write
    /// check lets the clean-up move files only after it.
    fn retire(&self) {
        let now = "2026-11-13T00:00:00Z";
        let args = ["home-retire-plan", "--home", self.h(), "--now", now];
        let plan = ok(&self.home, &args, None);
        let digest = plan["plan_digest"].as_str().unwrap();
        let args = [
            "home-retire-apply",
            "--home",
            self.h(),
            "--now",
            now,
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ];
        ok(&self.home, &args, None);
        assert!(!self.home.join(".moai/user-assets.json").exists());
    }
    fn apply(&self, token: &str, env: &[(&str, &str)]) -> (Value, bool) {
        run(
            &self.home,
            &[
                "cleanup-apply",
                self.h(),
                self.s(),
                "--confirm-cleanup",
                token,
                "--permission-reference",
                REF,
                "--now",
                NOW,
            ],
            None,
            env,
        )
    }
    fn revert_plan(&self, stamp: &str) -> Value {
        ok(
            &self.home,
            &["cleanup-revert-plan", self.h(), "--stamp", stamp],
            None,
        )
    }
    fn revert(&self, stamp: &str) -> (Value, bool) {
        run(
            &self.home,
            &[
                "cleanup-revert",
                self.h(),
                "--stamp",
                stamp,
                "--permission-reference",
                REF,
            ],
            None,
            &[],
        )
    }
    fn snapshot(&self) -> BTreeMap<String, String> {
        tree(&self.home, &[".moai/cleanup"])
    }
}

fn skill_md(body: &str) -> String {
    format!("---\nname: moai\ndescription: fixture package\n---\n# MoAI\n{body}\n")
}

/// A HOME with the Rust skill installed from a four-file package, then staged down to two
/// files, plus a Go generation: `~/.moai` with a user-asset manifest, sibling skills, agents,
/// secrets, a large run-data folder, a link and a FIFO.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let v1 = root.join("stage-v1");
    for (rel, body) in [
        ("SKILL.md", skill_md("v1")),
        ("a.md", "a\n".into()),
        ("b.md", "b\n".into()),
        ("c.md", "c\n".into()),
    ] {
        write(&v1, rel, &body);
    }
    let stage = root.join("stage-v2");
    write(&stage, "SKILL.md", &skill_md("v1"));
    write(&stage, "a.md", "a\n");

    // The install comes first: a HOME that holds Go state is refused for writes, so the Go
    // generation is laid after it. The install adopts the state folder for Rust; its marker is
    // then dropped, so the Go generation laid beside the install receipts reads as a Go HOME.
    let (h, s1) = (home.to_str().unwrap(), v1.to_str().unwrap());
    let plan = ok(&home, &["update-plan", h, s1], None);
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    ok(
        &home,
        &[
            "update-apply",
            h,
            s1,
            "--plan-digest",
            &digest,
            "--permission-reference",
            REF,
        ],
        Some(&plan.to_string()),
    );
    assert!(home.join(".claude/skills/moai/b.md").is_file());
    fs::remove_file(moai_cli::home_root::path(&home).join(moai_cli::state_root::RUST_MARKER))
        .unwrap();
    write(&home, ".moai/state/active-sessions.json", "[]");
    // The update no longer writes the shared agents copy, so the Go-era cleanup finds none.
    assert!(!home.join(".agents/skills/moai").exists());

    // Projection: an edit, an unrecorded file, a Go-recorded file and a secret.
    write(&home, ".claude/skills/moai/c.md", "c edited by the user\n");
    write(&home, ".claude/skills/moai/user-note.md", "mine\n");
    write(&home, ".claude/skills/moai/legacy.md", "go legacy\n");
    write(
        &home,
        ".claude/skills/moai/.env",
        "TOKEN=projection-secret\n",
    );
    chmod(&home.join(".claude/skills/moai/.env"), 0o000);

    // Go sibling skills and agents.
    write(&home, ".claude/skills/moai-proven/SKILL.md", "proven\n");
    write(&home, ".claude/skills/moai-proven/refs/x.md", "x\n");
    write(&home, ".claude/skills/moai-extra/SKILL.md", "extra\n");
    write(&home, ".claude/skills/moai-extra/mine.md", "user file\n");
    write(&home, ".agents/skills/moai-mismatch/SKILL.md", "changed\n");
    write(&home, ".claude/skills/other-skill/SKILL.md", "not moai\n");
    write(&home, "elsewhere/SKILL.md", "outside\n");
    std::os::unix::fs::symlink(
        home.join("elsewhere"),
        home.join(".claude/skills/moai-link"),
    )
    .unwrap();
    write(&home, ".claude/agents/moai-a.md", "agent a\n");
    write(&home, ".claude/agents/moai-b.md", "agent b edited\n");
    write(&home, ".claude/agents/mine.md", "my agent\n");
    write(&home, ".codex/agents/moai-c.toml", "agent c\n");

    // Keys are `<slug>/<path>`. The skill slugs are joined at run time: a literal
    // `…-skills/<path>` reads as a repository skill path to tests/skill_references_scan.rs
    // (#2885 re-audit B3).
    let mut files = serde_json::Map::new();
    for (slug, rel, body) in [
        ("claude-skills", "moai/legacy.md", "go legacy\n"),
        ("claude-skills", "moai-proven/SKILL.md", "proven\n"),
        ("claude-skills", "moai-proven/refs/x.md", "x\n"),
        ("claude-skills", "moai-extra/SKILL.md", "extra\n"),
        ("agents-skills", "moai-mismatch/SKILL.md", "original\n"),
        ("claude-agents", "moai-a.md", "agent a\n"),
        ("claude-agents", "moai-b.md", "agent b\n"),
        ("codex-agents", "moai-c.toml", "agent c\n"),
        ("claude-agents@work", "moai-a.md", "agent a\n"),
    ] {
        files.insert(
            format!("{slug}/{rel}"),
            json!({"sha256": sha(body.as_bytes()), "bundle": "core"}),
        );
    }
    write(
        &home,
        ".moai/user-assets.json",
        &json!({"schema_version": 1, "bundles": {}, "files": files, "collisions": []}).to_string(),
    );
    // `~/.moai`: Go generation markers, secrets, run data and leftovers.
    assert!(!home.join(".moai/moai-cli.json").exists());
    for i in 0..300 {
        write(&home, &format!(".moai/state/runs/r{i}/log.txt"), "run\n");
    }
    write(&home, ".moai/credentials.yaml", "token: go-secret\n");
    chmod(&home.join(".moai/credentials.yaml"), 0o000);
    write(&home, ".moai/.env", "KEY=go-secret\n");
    chmod(&home.join(".moai/.env"), 0o000);
    write(&home, ".moai/cache/blob", "cached\n");
    write(&home, ".moai/tmp-123/part", "partial\n");
    fs::create_dir_all(home.join(".moai/logs")).unwrap();
    write(&home, ".moai/run/pid", "1\n");
    write(&home, ".moai/memories/a.md", "remember\n");
    mkfifo(&home.join(".moai/tmp-fifo"));
    std::os::unix::fs::symlink(home.join("elsewhere"), home.join(".moai/tmp-link")).unwrap();
    Fixture {
        _dir: dir,
        home,
        stage,
    }
}

fn actions(plan: &Value) -> BTreeMap<String, (String, String)> {
    plan["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["path"].as_str().unwrap().to_string(),
                (
                    i["action"].as_str().unwrap().to_string(),
                    i["reason"].as_str().unwrap().to_string(),
                ),
            )
        })
        .collect()
}

const ARCHIVED: [&str; 7] = [
    ".claude/agents/moai-a.md",
    ".claude/skills/moai-proven",
    ".claude/skills/moai/b.md",
    ".claude/skills/moai/legacy.md",
    ".moai/cache",
    ".moai/logs",
    ".moai/tmp-123",
];

/// What the clean-up still archives after the home part, which has retired the `~/.moai`
/// leftovers itself.
const ARCHIVED_AFTER: [&str; 4] = [
    ".claude/agents/moai-a.md",
    ".claude/skills/moai-proven",
    ".claude/skills/moai/b.md",
    ".claude/skills/moai/legacy.md",
];

#[test]
fn the_plan_archives_only_proven_items_and_writes_nothing() {
    let f = fixture();
    let before = tree(&f.home, &[]);
    let plan = f.plan();
    assert_eq!(tree(&f.home, &[]), before, "the plan wrote something");
    assert_eq!(plan["writes"], json!(false));
    assert_eq!(plan["generation"], json!("go"));
    assert_eq!(plan["go_manifest"], json!("valid"));
    let a = actions(&plan);
    let archived: Vec<&str> = a
        .iter()
        .filter(|(_, (act, _))| act == "archive")
        .map(|(p, _)| p.as_str())
        .collect();
    assert_eq!(archived, ARCHIVED.to_vec(), "{plan:#}");
    // The Codex and shared agents folders are not the cleanup's: no item, not even a keep.
    assert!(
        !a.keys()
            .any(|k| k.starts_with(".codex") || k.starts_with(".agents")),
        "{plan:#}"
    );
    let want_keep = [
        (".claude/skills/moai/c.md", "user_edited"),
        (".claude/skills/moai/user-note.md", "unrecorded"),
        (".claude/skills/moai/.env", "secret"),
        (".claude/skills/moai-extra", "unproven_files"),
        (".claude/skills/moai-link", "symlink"),
        (".claude/agents/moai-b.md", "user_edited"),
        (".moai/credentials.yaml", "secret"),
        (".moai/.env", "secret"),
        (".moai/state", "go_runtime"),
        (".moai/user-assets.json", "not_leftover"),
        (".moai/run", "not_leftover"),
        (".moai/memories", "not_in_table"),
        (".moai/tmp-fifo", "special_file"),
        (".moai/tmp-link", "symlink"),
    ];
    for (path, reason) in want_keep {
        assert_eq!(
            a.get(path),
            Some(&("keep".to_string(), reason.to_string())),
            "{path}: {plan:#}"
        );
    }
    for absent in [
        ".claude/agents/mine.md",
        ".claude/skills/other-skill",
        ".claude/skills/moai/a.md",
        ".claude/skills/moai/SKILL.md",
    ] {
        assert!(!a.contains_key(absent), "{absent} is listed");
    }
    // Secrets are never hashed.
    for i in plan["items"].as_array().unwrap() {
        if i["reason"] == "secret" {
            assert!(
                i.get("sha256").is_none() && i.get("tree_digest").is_none(),
                "{i}"
            );
        }
    }
    let item = |p: &str| {
        plan["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["path"] == p)
            .unwrap()
            .clone()
    };
    assert_eq!(
        item(".claude/skills/moai/b.md")["sha256"],
        json!(sha(b"b\n"))
    );
    assert!(item(".claude/skills/moai-proven")["tree_digest"].is_string());
    assert_eq!(plan["counts"]["archive"], json!(ARCHIVED.len()));
    let token = plan["confirm_token"].as_str().unwrap();
    assert!(
        token.starts_with("cleanup:") && token.len() == 24,
        "{token}"
    );
    // The same HOME plans the same token.
    assert_eq!(f.plan()["confirm_token"], plan["confirm_token"]);
}

#[test]
fn apply_needs_the_fresh_token_and_a_permission_reference() {
    let f = fixture();
    f.retire();
    let before = tree(&f.home, &[]);
    let token = f.plan()["confirm_token"].as_str().unwrap().to_string();
    let (v, success) = f.apply("cleanup:0000000000000000", &[]);
    assert!(!success && v["ok"] == json!(false), "{v}");
    assert_eq!(tree(&f.home, &[]), before);
    // Without the flag the command line is refused.
    let (_, success) = run(
        &f.home,
        &["cleanup-apply", f.h(), f.s(), "--permission-reference", REF],
        None,
        &[],
    );
    assert!(!success);
    // A placeholder permission reference refuses.
    let (v, success) = run(
        &f.home,
        &[
            "cleanup-apply",
            f.h(),
            f.s(),
            "--confirm-cleanup",
            &token,
            "--permission-reference",
            "placeholder",
        ],
        None,
        &[],
    );
    assert!(!success && v["ok"] == json!(false), "{v}");
    // A change after the plan changes the token: the old one refuses.
    write(
        &f.home,
        ".claude/skills/moai-proven/SKILL.md",
        "edited later\n",
    );
    let before = tree(&f.home, &[]);
    let (v, success) = f.apply(&token, &[]);
    assert!(!success, "{v}");
    assert!(v["error"].to_string().contains("confirm"), "{v}");
    assert_eq!(tree(&f.home, &[]), before);
    assert!(!f.home.join(".moai/cleanup").exists());
}

#[test]
fn apply_refuses_across_file_systems_before_moving() {
    let f = fixture();
    f.retire();
    let before = tree(&f.home, &[]);
    let token = f.plan()["confirm_token"].as_str().unwrap().to_string();
    let (v, success) = f.apply(&token, &[("MOAI_TEST_CLEANUP_DEVICE", "other")]);
    assert!(!success, "{v}");
    assert!(
        v["error"].to_string().contains("another file system"),
        "{v}"
    );
    assert_eq!(tree(&f.home, &[]), before);
}

#[test]
fn apply_moves_the_archive_items_and_revert_restores_them_byte_for_byte() {
    let f = fixture();
    f.retire();
    let before = f.snapshot();
    let plan = f.plan();
    let token = plan["confirm_token"].as_str().unwrap();
    let (v, success) = f.apply(token, &[]);
    assert!(success, "{v}");
    let r = &v["result"];
    assert_eq!(r["state"], json!("committed"));
    assert_eq!(r["stamp"], json!(STAMP));
    assert_eq!(r["moved"], json!(ARCHIVED_AFTER.len()));
    let archive = f.home.join(".moai/cleanup").join(STAMP);
    let manifest = fs::read_to_string(archive.join("manifest.tsv")).unwrap();
    let mut want: Vec<String> = ARCHIVED_AFTER
        .iter()
        .map(|p| {
            format!(
                "{}\t{}",
                f.home.join(p).display(),
                archive.join(p).display()
            )
        })
        .collect();
    want.sort();
    let mut got: Vec<String> = manifest.lines().map(str::to_string).collect();
    got.sort();
    assert_eq!(got, want);
    let receipt: Value =
        serde_json::from_slice(&fs::read(archive.join("receipt.json")).unwrap()).unwrap();
    assert_eq!(receipt["status"], json!("committed"));
    assert!(receipt["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|i| i["moved"] == json!(true)));
    for p in ARCHIVED_AFTER {
        assert!(!f.home.join(p).exists(), "{p} still in place");
        assert!(
            fs::symlink_metadata(archive.join(p)).is_ok(),
            "{p} not archived"
        );
    }
    // Everything else is where it was.
    let after = f.snapshot();
    let moved = |k: &String| {
        ARCHIVED_AFTER
            .iter()
            .any(|p| k == p || k.starts_with(&format!("{p}/")))
    };
    let kept: BTreeMap<_, _> = before.iter().filter(|(k, _)| !moved(k)).collect();
    let after_kept: BTreeMap<_, _> = after.iter().collect();
    for (k, v) in &kept {
        assert_eq!(after_kept.get(k), Some(v), "{k} changed");
    }
    // A fresh plan archives nothing.
    let again = f.plan();
    assert_eq!(again["counts"]["archive"], json!(0), "{again:#}");
    assert_eq!(again["confirm_token"], Value::Null);

    let rp = f.revert_plan(STAMP);
    assert_eq!(rp["writes"], json!(false));
    assert_eq!(rp["counts"]["restore"], json!(ARCHIVED_AFTER.len()));
    assert_eq!(rp["action"], json!("restore"));
    let (v, success) = f.revert(STAMP);
    assert!(success, "{v}");
    assert_eq!(v["result"]["restored"], json!(ARCHIVED_AFTER.len()));
    assert_eq!(f.snapshot(), before, "the revert is not byte-identical");
    let receipt: Value =
        serde_json::from_slice(&fs::read(archive.join("receipt.json")).unwrap()).unwrap();
    assert_eq!(receipt["status"], json!("reverted"));
    // A rerun moves nothing and succeeds.
    let (v, success) = f.revert(STAMP);
    assert!(success, "{v}");
    assert_eq!(v["result"]["restored"], json!(0));
    assert_eq!(v["result"]["counts"]["done"], json!(ARCHIVED_AFTER.len()));
    assert_eq!(f.snapshot(), before);
}

#[test]
fn revert_refuses_as_a_whole_on_a_conflict_or_a_missing_item() {
    let f = fixture();
    f.retire();
    let token = f.plan()["confirm_token"].as_str().unwrap().to_string();
    assert!(f.apply(&token, &[]).1);
    let archive = f.home.join(".moai/cleanup").join(STAMP);

    // Something new at an original path.
    write(&f.home, ".claude/agents/moai-a.md", "a new agent\n");
    let rp = f.revert_plan(STAMP);
    assert_eq!(rp["action"], json!("blocked"));
    assert_eq!(rp["counts"]["conflict"], json!(1));
    let before = tree(&f.home, &[]);
    let (v, success) = f.revert(STAMP);
    assert!(!success && v["ok"] == json!(false), "{v}");
    assert_eq!(
        tree(&f.home, &[]),
        before,
        "a refused revert moved something"
    );
    fs::remove_file(f.home.join(".claude/agents/moai-a.md")).unwrap();

    // An archived copy changed.
    write(
        &archive,
        ".claude/skills/moai-proven/refs/x.md",
        "tampered\n",
    );
    let rp = f.revert_plan(STAMP);
    assert_eq!(rp["counts"]["missing"], json!(1), "{rp:#}");
    let before = tree(&f.home, &[]);
    let (_, success) = f.revert(STAMP);
    assert!(!success);
    assert_eq!(tree(&f.home, &[]), before);

    // A bad stamp and a linked receipt are refused.
    let (_, success) = run(
        &f.home,
        &["cleanup-revert-plan", f.h(), "--stamp", "../x"],
        None,
        &[],
    );
    assert!(!success);
    let receipt = archive.join("receipt.json");
    let real = archive.join("receipt.real");
    fs::rename(&receipt, &real).unwrap();
    std::os::unix::fs::symlink(&real, &receipt).unwrap();
    let (_, success) = run(
        &f.home,
        &["cleanup-revert-plan", f.h(), "--stamp", STAMP],
        None,
        &[],
    );
    assert!(!success);
}

#[test]
fn revert_refuses_when_a_parent_became_a_link_outside_home() {
    let f = fixture();
    f.retire();
    let token = f.plan()["confirm_token"].as_str().unwrap().to_string();
    assert!(f.apply(&token, &[]).1);
    // After the apply, `.claude/agents` is swapped for a link to a folder outside HOME.
    let outside = f.home.parent().unwrap().join("outside");
    fs::create_dir_all(&outside).unwrap();
    let agents = f.home.join(".claude/agents");
    fs::rename(&agents, f.home.join(".claude/agents.real")).unwrap();
    std::os::unix::fs::symlink(&outside, &agents).unwrap();

    let rp = f.revert_plan(STAMP);
    assert_eq!(rp["action"], json!("blocked"), "{rp:#}");
    let linked: Vec<&Value> = rp["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["path"].as_str().unwrap().starts_with(".claude/agents/"))
        .collect();
    assert!(!linked.is_empty(), "{rp:#}");
    assert!(
        linked.iter().all(|i| i["status"] == json!("conflict")),
        "{rp:#}"
    );
    let (_, success) = f.revert(STAMP);
    assert!(!success);
    assert_eq!(
        fs::read_dir(&outside).unwrap().count(),
        0,
        "a refused revert wrote outside HOME"
    );
}

#[test]
fn a_second_apply_in_the_same_second_takes_the_next_folder() {
    let f = fixture();
    f.retire();
    let token = f.plan()["confirm_token"].as_str().unwrap().to_string();
    assert!(f.apply(&token, &[]).1);
    // The file the receipt owns is back, so there is one item to archive again.
    write(&f.home, ".claude/skills/moai/b.md", "b\n");
    let plan = f.plan();
    assert_eq!(plan["counts"]["archive"], json!(1), "{plan:#}");
    let (v, success) = f.apply(plan["confirm_token"].as_str().unwrap(), &[]);
    assert!(success, "{v}");
    let second = format!("{STAMP}.2");
    assert_eq!(v["result"]["stamp"], json!(second));
    assert!(f
        .home
        .join(".moai/cleanup")
        .join(&second)
        .join(".claude/skills/moai/b.md")
        .is_file());
}

#[test]
fn a_live_go_session_keeps_every_go_item() {
    let f = fixture();
    write(
        &f.home,
        ".moai/state/active-sessions.json",
        &json!([{"pid": std::process::id()}]).to_string(),
    );
    let a = actions(&f.plan());
    for p in [
        ".claude/skills/moai-proven",
        ".claude/agents/moai-a.md",
        ".moai/cache",
        ".claude/skills/moai/legacy.md",
    ] {
        assert_eq!(a[p], ("keep".into(), "in_use".into()), "{p}");
    }
    // What the Rust host receipt proves is not Go state.
    assert_eq!(a[".claude/skills/moai/b.md"].0, "archive");
}

/// #2885 audit B1: a Go session state that cannot be read counts as in use (fail-closed), for
/// the registry and for the lock each; a readable empty registry frees the Go items again.
#[test]
fn an_unreadable_go_session_state_keeps_every_go_item() {
    let go_items = [
        ".claude/skills/moai-proven",
        ".claude/agents/moai-a.md",
        ".moai/cache",
    ];
    // The registry is not a list of rows.
    let f = fixture();
    write(&f.home, ".moai/state/active-sessions.json", "not json\n");
    let plan = f.plan();
    let a = actions(&plan);
    for p in go_items {
        assert_eq!(
            a[p],
            ("keep".into(), "in_use_unknown".into()),
            "{p}: {plan:#}"
        );
    }
    // The same registry, readable and empty: nothing is in use.
    write(&f.home, ".moai/state/active-sessions.json", "[]\n");
    let a = actions(&f.plan());
    for p in go_items {
        assert_eq!(a[p].0, "archive", "{p}");
    }
    // The lock is not a plain file, so whether it is held cannot be told.
    let f = fixture();
    fs::create_dir_all(f.home.join(".moai/state/active-sessions.json.lock")).unwrap();
    let a = actions(&f.plan());
    for p in go_items {
        assert_eq!(a[p], ("keep".into(), "in_use_unknown".into()), "{p}");
    }
}

/// #2885 audit N1: an apply that stopped before an item (`moved: false`, no archived copy)
/// leaves that item `not_moved`; the items it did move still revert.
#[test]
fn revert_skips_an_item_the_stopped_apply_never_moved() {
    let f = fixture();
    f.retire();
    let token = f.plan()["confirm_token"].as_str().unwrap().to_string();
    assert!(f.apply(&token, &[]).1);
    let archive = f.home.join(".moai/cleanup").join(STAMP);
    let receipt_path = archive.join("receipt.json");
    let mut receipt: Value = serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    receipt["status"] = json!("pending");
    let rel = ".claude/agents/moai-a.md";
    for i in receipt["items"].as_array_mut().unwrap() {
        if i["path"] == json!(rel) {
            i["moved"] = json!(false);
            i["changed"] = json!(true);
        }
    }
    fs::write(&receipt_path, receipt.to_string()).unwrap();
    // As if the apply had stopped there: the file never left, and it changed meanwhile.
    fs::remove_file(archive.join(rel)).unwrap();
    write(&f.home, rel, "changed during the apply\n");

    let rp = f.revert_plan(STAMP);
    assert_eq!(rp["action"], json!("restore"), "{rp:#}");
    assert_eq!(rp["counts"]["not_moved"], json!(1), "{rp:#}");
    assert_eq!(rp["counts"]["conflict"], json!(0), "{rp:#}");
    let (v, success) = f.revert(STAMP);
    assert!(success, "{v}");
    assert_eq!(
        fs::read_to_string(f.home.join(rel)).unwrap(),
        "changed during the apply\n"
    );
    assert!(
        f.home.join(".claude/skills/moai-proven").exists(),
        "a moved item was not restored"
    );
}

/// #2885 audit B2: an empty `moai-*` sibling has no file the Go manifest proves, so it stays.
#[test]
fn an_empty_sibling_skill_folder_is_not_proven() {
    let f = fixture();
    fs::create_dir_all(f.home.join(".claude/skills/moai-empty")).unwrap();
    fs::create_dir_all(f.home.join(".agents/skills/moai-empty")).unwrap();
    let a = actions(&f.plan());
    assert_eq!(
        a[".claude/skills/moai-empty"],
        ("keep".into(), "unrecorded".into())
    );
    // The shared agents skills folder is not the cleanup's: its empty folder is not listed.
    assert!(!a.contains_key(".agents/skills/moai-empty"), "{a:?}");
}

#[test]
fn an_unreadable_go_manifest_proves_nothing() {
    let f = fixture();
    write(&f.home, ".moai/user-assets.json", "{not json");
    let plan = f.plan();
    assert_eq!(plan["go_manifest"], json!("unreadable"));
    let a = actions(&plan);
    assert_eq!(
        a[".claude/skills/moai-proven"],
        ("keep".into(), "go_manifest_unreadable".into())
    );
    assert_eq!(
        a[".claude/skills/moai/legacy.md"],
        ("keep".into(), "go_manifest_unreadable".into())
    );
    assert!(!a.contains_key(".claude/agents/moai-a.md"));
    assert_eq!(a[".claude/skills/moai/b.md"].0, "archive");
}

#[test]
fn a_linked_agents_skills_folder_is_not_looked_at() {
    let f = fixture();
    // The update no longer writes `.agents/skills/moai`; an earlier install left this one.
    write(
        &f.home,
        ".agents/skills/moai/SKILL.md",
        "from an earlier update\n",
    );
    let skills = f.home.join(".agents/skills");
    fs::rename(&skills, f.home.join("agents-skills-real")).unwrap();
    std::os::unix::fs::symlink(f.home.join("agents-skills-real"), &skills).unwrap();
    let a = actions(&f.plan());
    assert!(!a.keys().any(|k| k.starts_with(".agents")), "{a:?}");
}

/// The home update says once that Codex and shared agents files are no longer managed; the
/// cleanup agrees by never moving them (user decision 2026-11-22): a proven Go agent file in
/// `~/.codex/agents` has the same bytes after the apply and sits in no archive folder.
#[test]
fn the_codex_agents_folder_stays_byte_identical_after_the_cleanup() {
    let f = fixture();
    f.retire();
    let before = fs::read(f.home.join(".codex/agents/moai-c.toml")).unwrap();
    let plan = f.plan();
    let token = plan["confirm_token"].as_str().unwrap();
    let (v, success) = f.apply(token, &[]);
    assert!(success, "{v}");
    assert_eq!(
        fs::read(f.home.join(".codex/agents/moai-c.toml")).ok(),
        Some(before),
        "the cleanup moved the Codex agent file"
    );
    let archive = f.home.join(".moai/cleanup").join(STAMP);
    assert!(!archive.join(".codex").exists(), "the archive holds .codex");
}

/// Same for a Go skill folder the manifest proves in `~/.agents/skills`.
#[test]
fn the_shared_agents_skills_folder_stays_byte_identical_after_the_cleanup() {
    let f = fixture();
    write(&f.home, ".agents/skills/moai-proven/SKILL.md", "proven\n");
    // The fixture's manifest is rebuilt with the new proven folder before the plan.
    let manifest_path = f.home.join(".moai/user-assets.json");
    let mut m: Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    let key = format!("{}/moai-proven/SKILL.md", ["agents", "skills"].join("-"));
    m["files"][key] = json!({"sha256": sha(b"proven\n"), "bundle": "core"});
    fs::write(&manifest_path, serde_json::to_vec(&m).unwrap()).unwrap();
    f.retire();
    let before = fs::read(f.home.join(".agents/skills/moai-proven/SKILL.md")).unwrap();
    let plan = f.plan();
    assert_eq!(plan["go_manifest"], json!("valid"));
    let token = plan["confirm_token"].as_str().unwrap();
    let (v, success) = f.apply(token, &[]);
    assert!(success, "{v}");
    assert_eq!(
        fs::read(f.home.join(".agents/skills/moai-proven/SKILL.md")).ok(),
        Some(before),
        "the cleanup moved the shared agents skill folder"
    );
    let archive = f.home.join(".moai/cleanup").join(STAMP);
    assert!(
        !archive.join(".agents").exists(),
        "the archive holds .agents"
    );
}

// ---- the clean-up after the home part (SPEC-20261127-home-write-check revision 3) ----

#[path = "update_adopt_cli/trees.rs"]
#[allow(dead_code)] // this file copies a tree and uses none of the other helpers
mod trees;

// The slugs stay apart from their paths: a literal `…-skills/<path>` reads as a repository skill
// path to tests/skill_references_scan.rs.
const SKILL_SLUG: &str = "claude-skills";
const AGENT_SLUG: &str = "claude-agents";
const PROVEN_SKILL: &str = ".claude/skills/moai-proven";

/// A temporary HOME beside this build laid out as an installed version folder, so `moai update`
/// finds its package and agents from the binary's place and the earlier state folder is absent.
struct Update {
    _dir: tempfile::TempDir,
    home: PathBuf,
    exe: PathBuf,
    stage: PathBuf,
}

fn update_home() -> Update {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    let build = root.join("versions/v1");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(build.join("bin")).unwrap();
    let exe = build.join("bin/moai");
    common::copy_executable(Path::new(BIN), &exe);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let stage = build.join("skills/moai");
    trees::copy_tree(&repo.join("skills/moai"), &stage);
    trees::copy_tree(&repo.join("agents"), &build.join("agents"));
    Update {
        _dir: dir,
        home,
        exe,
        stage,
    }
}

impl Update {
    fn h(&self) -> &str {
        self.home.to_str().unwrap()
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        Command::new(&self.exe)
            .args(args)
            .clean_env()
            .env("PATH", "/usr/sbin:/usr/bin:/bin:/sbin")
            .env("HOME", &self.home)
            .env("LC_ALL", "C")
            .current_dir(&self.home)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) -> Value {
        let out = self.run(args);
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!("{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        });
        assert!(
            out.status.success() && v["ok"] == json!(true),
            "{args:?}: {v}"
        );
        v["result"].clone()
    }

    /// Applies one part of the preview alone with the token that preview shows for it.
    fn confirm(&self, flag: &str, key: &str) -> Value {
        let p = self.ok(&["update"]);
        let token = p[key]["confirm_token"]
            .as_str()
            .unwrap_or_else(|| panic!("no {key} token: {p}"));
        self.ok(&["update", flag, token])
    }

    fn plan(&self) -> BTreeMap<String, (String, String)> {
        actions(&self.ok(&["cleanup-plan", self.h(), self.stage.to_str().unwrap()]))
    }

    fn revert(&self, stamp: &str) -> Value {
        self.ok(&[
            "cleanup-revert",
            self.h(),
            "--stamp",
            stamp,
            "--permission-reference",
            REF,
        ])
    }
}

/// Writes each `(slug, path, body)` where the Go install put it and records it in the Go asset
/// list.
fn lay_go_assets(home: &Path, assets: &[(&str, &str, &str)]) {
    let mut files = serde_json::Map::new();
    for (slug, rel, body) in assets {
        let root = if *slug == SKILL_SLUG {
            ".claude/skills"
        } else {
            ".claude/agents"
        };
        write(home, &format!("{root}/{rel}"), body);
        files.insert(
            format!("{slug}/{rel}"),
            json!({"sha256": sha(body.as_bytes()), "bundle": "core"}),
        );
    }
    write(
        home,
        ".moai/user-assets.json",
        &json!({"schema_version": 1, "bundles": {}, "files": files, "collisions": []}).to_string(),
    );
}

fn is_archived(plan: &BTreeMap<String, (String, String)>, path: &str) -> bool {
    plan.get(path).is_some_and(|(act, _)| act == "archive")
}

fn text(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// AC-17: the home part retires the Go asset list; the clean-up then proves the Go skill and
/// agent with the retired copy, the layer applies, and the revert puts both back byte for byte.
#[test]
fn after_the_home_part_the_clean_up_reads_the_retired_go_list() {
    let u = update_home();
    lay_go_assets(
        &u.home,
        &[
            (SKILL_SLUG, "moai-proven/SKILL.md", "proven\n"),
            (AGENT_SLUG, "moai-a.md", "agent a\n"),
        ],
    );
    write(&u.home, ".moai/cache/a.bin", "x");

    u.confirm("--confirm-home", "home");
    assert!(!u.home.join(".moai/user-assets.json").exists());

    let applied = u.confirm("--confirm-cleanup", "cleanup");
    assert!(!u.home.join(PROVEN_SKILL).exists(), "{applied}");
    assert!(
        !u.home.join(".claude/agents/moai-a.md").exists(),
        "{applied}"
    );
    let stamp = applied["cleanup_result"]["stamp"]
        .as_str()
        .unwrap()
        .to_string();

    let p = u.ok(&["update"]);
    u.ok(&["update", "--confirm", p["plan_digest"].as_str().unwrap()]);

    u.revert(&stamp);
    assert_eq!(
        text(&u.home.join(PROVEN_SKILL).join("SKILL.md")),
        "proven\n"
    );
    assert_eq!(text(&u.home.join(".claude/agents/moai-a.md")), "agent a\n");
}

/// A Go HOME whose home part has run, so the only Go asset list is the retired one. Returns the
/// dated folder that holds it.
fn retired_list() -> (Update, PathBuf) {
    let u = update_home();
    lay_go_assets(&u.home, &[(SKILL_SLUG, "moai-proven/SKILL.md", "proven\n")]);
    u.confirm("--confirm-home", "home");
    let folder = fs::read_dir(u.home.join(".moai-go-retired"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.is_dir())
        .unwrap();
    assert!(folder.join("user-assets.json").is_file(), "{folder:?}");
    (u, folder)
}

/// A way to spoil the retired list or its record; it returns the files outside the retire folder
/// that a link now points at.
type Spoil = fn(&Update, &Path) -> Vec<PathBuf>;

fn move_out_and_link(u: &Update, from: &Path, read: &str) -> Vec<PathBuf> {
    let outside = u.home.parent().unwrap().join("outside");
    fs::rename(from, &outside).unwrap();
    std::os::unix::fs::symlink(&outside, from).unwrap();
    vec![if read.is_empty() {
        outside
    } else {
        outside.join(read)
    }]
}

fn reverted(u: &Update, folder: &Path) -> Vec<PathBuf> {
    let list = text(&folder.join("user-assets.json"));
    u.ok(&[
        "home-retire-revert",
        "--home",
        u.h(),
        "--permission-reference",
        REF,
    ]);
    // The list is back in the state folder; leave only a copy where the reverted retire had it.
    fs::remove_file(u.home.join(".moai/user-assets.json")).unwrap();
    write(folder, "user-assets.json", &list);
    Vec::new()
}

fn other_home(u: &Update, folder: &Path) -> Vec<PathBuf> {
    let stamp = folder.file_name().unwrap().to_str().unwrap();
    let record = u
        .home
        .join(".moai-go-retired")
        .join(format!("retire-manifest-{stamp}.json"));
    let mut v: Value = serde_json::from_str(&text(&record)).unwrap();
    v["home"] = json!("/nonexistent/other-home");
    fs::write(&record, v.to_string()).unwrap();
    Vec::new()
}

fn linked_root(u: &Update, _: &Path) -> Vec<PathBuf> {
    let root = u.home.join(".moai-go-retired");
    move_out_and_link(u, &root, "")
}

fn linked_folder(u: &Update, folder: &Path) -> Vec<PathBuf> {
    move_out_and_link(u, folder, "user-assets.json")
}

fn linked_list(u: &Update, folder: &Path) -> Vec<PathBuf> {
    move_out_and_link(u, &folder.join("user-assets.json"), "")
}

fn oversized(_: &Update, folder: &Path) -> Vec<PathBuf> {
    let list = folder.join("user-assets.json");
    let mut v: Value = serde_json::from_str(&text(&list)).unwrap();
    v["padding"] = json!("x".repeat(17 * 1024 * 1024));
    fs::write(&list, v.to_string()).unwrap();
    Vec::new()
}

fn not_json(_: &Update, folder: &Path) -> Vec<PathBuf> {
    fs::write(folder.join("user-assets.json"), "not json").unwrap();
    Vec::new()
}

fn no_permission(_: &Update, folder: &Path) -> Vec<PathBuf> {
    chmod(&folder.join("user-assets.json"), 0o000);
    Vec::new()
}

/// AC-18: a retired list is evidence only as a plain file of this HOME's retire that is still in
/// place.
#[test]
fn a_retired_list_that_cannot_be_trusted_proves_nothing() {
    let (u, _) = retired_list();
    assert!(
        is_archived(&u.plan(), PROVEN_SKILL),
        "the trusted retired list proves the skill"
    );
    let cases: [(&str, Spoil); 8] = [
        ("reverted retire", reverted),
        ("another HOME's record", other_home),
        ("linked retire root", linked_root),
        ("linked dated folder", linked_folder),
        ("linked list", linked_list),
        ("oversized list", oversized),
        ("list that is not JSON", not_json),
        ("unreadable list", no_permission),
    ];
    for (label, spoil) in cases {
        let (u, folder) = retired_list();
        let outside = spoil(&u, &folder);
        let before: Vec<_> = outside
            .iter()
            .map(|p| p.is_file().then(|| fs::read(p).unwrap()))
            .collect();
        let plan = u.plan();
        assert!(!is_archived(&plan, PROVEN_SKILL), "{label}: {plan:?}");
        let after: Vec<_> = outside
            .iter()
            .map(|p| p.is_file().then(|| fs::read(p).unwrap()))
            .collect();
        assert_eq!(after, before, "{label}: the link target changed");
        assert_eq!(
            text(&u.home.join(PROVEN_SKILL).join("SKILL.md")),
            "proven\n",
            "{label}"
        );
    }
}

/// SPEC-20261207-html-report-in-moai AC-6 (REQ-9): an old `moai-html-report` folder from an
/// earlier release gets no special case: the clean-up judges it by the rules of every other
/// `moai-` sibling folder, so it is planned like the proven one beside it.
#[test]
fn the_clean_up_treats_an_old_report_skill_folder_like_any_other_sibling() {
    let u = update_home();
    lay_go_assets(
        &u.home,
        &[
            (SKILL_SLUG, "moai-html-report/SKILL.md", "report\n"),
            (SKILL_SLUG, "moai-proven/SKILL.md", "proven\n"),
        ],
    );
    let plan = u.plan();
    let old = ".claude/skills/moai-html-report";
    assert_eq!(
        plan.get(old),
        plan.get(PROVEN_SKILL),
        "the old report folder is planned unlike its sibling: {plan:?}"
    );
    assert!(is_archived(&plan, old), "{plan:?}");
}

/// AC-19: what the running build installs stays, whichever list records the same bytes.
#[test]
fn the_clean_up_keeps_what_this_build_installs() {
    let u = update_home();
    lay_go_assets(
        &u.home,
        &[
            (AGENT_SLUG, "moai-plan.md", "plan\n"),
            (SKILL_SLUG, "moai-proven/SKILL.md", "proven\n"),
            (AGENT_SLUG, "moai-zz.md", "zz\n"),
        ],
    );
    let check = |label: &str| {
        let plan = u.plan();
        for gone in [PROVEN_SKILL, ".claude/agents/moai-zz.md"] {
            assert!(is_archived(&plan, gone), "{label} {gone}: {plan:?}");
        }
        for kept in [".claude/agents/moai-plan.md"] {
            assert!(!is_archived(&plan, kept), "{label} {kept}: {plan:?}");
        }
    };
    check("list in the state folder");
    u.confirm("--confirm-home", "home");
    check("retired list");
}

/// AC-24: on a Go HOME that keeps a user entry through the home part, the clean-up archive goes
/// under the state folder of this generation and the earlier folder is not made. An archive that
/// stands only in the earlier folder is refused and left as it is, and a linked archive folder
/// stops the apply.
#[test]
fn the_clean_up_archive_stays_under_the_moai_folder() {
    let ready = || {
        let u = update_home();
        lay_go_assets(&u.home, &[(SKILL_SLUG, "moai-proven/SKILL.md", "proven\n")]);
        write(&u.home, ".moai/claude-profiles/p/x", "x");
        write(&u.home, ".moai/notes.txt", "mine\n");
        u.confirm("--confirm-home", "home");
        u
    };
    let u = ready();
    let applied = u.confirm("--confirm-cleanup", "cleanup");
    let stamp = applied["cleanup_result"]["stamp"]
        .as_str()
        .unwrap()
        .to_string();
    let here = u.home.join(".moai/cleanup").join(&stamp);
    assert!(here.is_dir(), "{applied}");
    assert!(!u.home.join(".moai-cli").exists(), "{applied}");

    let earlier = u.home.join(".moai-cli/cleanup");
    fs::create_dir_all(&earlier).unwrap();
    fs::rename(&here, earlier.join(&stamp)).unwrap();
    let before = tree(&earlier.join(&stamp), &[]);
    let out = u.run(&[
        "cleanup-revert",
        u.h(),
        "--stamp",
        &stamp,
        "--permission-reference",
        REF,
    ]);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("no readable cleanup receipt"), "{said}");
    assert!(!u.home.join(PROVEN_SKILL).exists(), "{said}");
    assert_eq!(
        tree(&earlier.join(&stamp), &[]),
        before,
        "the earlier archive changed"
    );

    let u = ready();
    let outside = u.home.parent().unwrap().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, u.home.join(".moai/cleanup")).unwrap();
    let p = u.ok(&["update"]);
    let out = u.run(&[
        "update",
        "--confirm-cleanup",
        p["cleanup"]["confirm_token"].as_str().unwrap(),
    ]);
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(
        text(&u.home.join(PROVEN_SKILL).join("SKILL.md")),
        "proven\n"
    );
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

/// SPEC-20261130-bundle-home-check AC-15 (REQ-10): what `bundle add` records is no Go asset list,
/// so the clean-up keeps the installed pack skill.
#[test]
fn bh_cleanup_plan_does_not_archive_bundle_installs() {
    let home = common::home::TempHome::new();
    let stage = tempfile::tempdir().unwrap();
    write(stage.path(), "SKILL.md", &skill_md("v1"));
    let answer = |args: &[&str]| {
        let out = home
            .command(args)
            .current_dir(home.path())
            .output()
            .unwrap();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{args:?}: {said}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()["result"].clone()
    };
    answer(&["bundle", "add", "backend"]);
    let skill = ".claude/skills/moai-domain-backend";
    assert!(home.path().join(skill).join("SKILL.md").is_file());

    let plan = answer(&[
        "cleanup-plan",
        home.path().to_str().unwrap(),
        stage.path().to_str().unwrap(),
    ]);
    assert_eq!(plan["go_manifest"], json!("absent"), "{plan}");
    assert_eq!(
        actions(&plan).get(skill),
        Some(&("keep".to_string(), "unrecorded".to_string())),
        "{plan}"
    );
}
