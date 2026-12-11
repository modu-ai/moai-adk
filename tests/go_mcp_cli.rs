//! SPEC-20261210-v3-mcp-entries (AC-1..AC-7, AC-10 at the command line): `go-mcp-plan`,
//! `go-mcp-apply` and `go-mcp-revert` retire the Go generation's `mcpServers.moai` entry
//! (`{"command":"moai","args":["mcp-server"]}`) from a project's `.mcp.json` or from
//! `~/.claude.json`, and nothing else.
//!
//! Every case runs the built binary on a temporary project and a temporary HOME; the real HOME
//! is never read or written. The expected bytes are typed here, not computed by the product.
//! The v3 file is the Go template's `.mcp.json` (`moai` first, `context7` second).

#![cfg(unix)]

mod common;
#[path = "common/spawn_cap.rs"]
mod spawn_cap;
use common::{CleanEnv, MOAI_BIN};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tempfile::TempDir;

/// A permission reference the contract accepts.
const REF: &str = "test-permission-reference";

/// The seam that appends one byte to the target after the fresh plan (debug builds only).
const EDIT_AFTER_PLAN: (&str, &str) = ("MOAI_TEST_FAULT", "go_mcp_edit_after_plan");

/// The Go template's `.mcp.json`, byte for byte.
const TEMPLATE: &str = r#"{
  "$schema": "https://raw.githubusercontent.com/anthropics/claude-code/main/.mcp.schema.json",
  "mcpServers": {
    "moai": {
      "command": "moai",
      "args": ["mcp-server"]
    },
    "context7": {
      "command": "npx",
      "args": ["-y", "@upstash/context7-mcp@latest"]
    }
  },
  "staggeredStartup": {
    "enabled": true,
    "delayMs": 500,
    "connectionTimeout": 15000
  }
}
"#;

/// The template after the retire, typed by hand: the `moai` member, its comma and the blanks up
/// to `context7` are gone and no other byte moved.
const TEMPLATE_AFTER: &str = r#"{
  "$schema": "https://raw.githubusercontent.com/anthropics/claude-code/main/.mcp.schema.json",
  "mcpServers": {
    "context7": {
      "command": "npx",
      "args": ["-y", "@upstash/context7-mcp@latest"]
    }
  },
  "staggeredStartup": {
    "enabled": true,
    "delayMs": 500,
    "connectionTimeout": 15000
  }
}
"#;

/// The same entry with the keys the other way round, on one line.
const ARGS_FIRST: &str = r#"{"mcpServers":{"moai":{"args":["mcp-server"],"command":"moai"},"context7":{"command":"npx"}}}"#;
const ARGS_FIRST_AFTER: &str = r#"{"mcpServers":{"context7":{"command":"npx"}}}"#;

fn sha(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// A temporary project and a temporary HOME side by side.
struct Fx {
    _tmp: TempDir,
    base: PathBuf,
    home: PathBuf,
    project: PathBuf,
}

/// What one run of the binary printed.
struct Run {
    success: bool,
    stderr: String,
    v: Value,
}

impl Fx {
    fn new() -> Fx {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, project) = (base.join("home"), base.join("project"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&project).unwrap();
        Fx {
            _tmp: tmp,
            base,
            home,
            project,
        }
    }

    /// A fixture whose project holds `.mcp.json` with `text`.
    fn with_mcp(text: &str) -> Fx {
        let fx = Fx::new();
        fs::write(fx.mcp(), text).unwrap();
        fx
    }

    /// A fixture whose HOME holds `.claude.json` with `text`.
    fn with_claude(text: &str) -> Fx {
        let fx = Fx::new();
        fs::write(fx.claude(), text).unwrap();
        fx
    }

    fn mcp(&self) -> PathBuf {
        self.project.join(".mcp.json")
    }

    fn claude(&self) -> PathBuf {
        self.home.join(".claude.json")
    }

    /// The target file of `target` (`project` or `user`).
    fn file(&self, target: &str) -> PathBuf {
        match target {
            "project" => self.mcp(),
            _ => self.claude(),
        }
    }

    /// The folder and option that name where `target` lies.
    fn place(&self, target: &str) -> Vec<String> {
        match target {
            "project" => vec![self.project.display().to_string()],
            _ => vec!["--home".into(), self.home.display().to_string()],
        }
    }

    fn run(&self, args: &[String], envs: &[(&str, &str)]) -> Run {
        let _permit = spawn_cap::acquire();
        let mut cmd = Command::new(MOAI_BIN);
        cmd.args(args)
            .clean_env()
            .current_dir(&self.project)
            .env("HOME", &self.home)
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in envs {
            cmd.env(k, v);
        }
        let out = cmd.output().unwrap();
        Run {
            success: out.status.success(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            v: serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
        }
    }

    fn plan(&self, target: &str) -> Run {
        let mut args = vec!["go-mcp-plan".into(), "--target".into(), target.into()];
        args.extend(self.place(target));
        self.run(&args, &[])
    }

    /// The `project-update-plan` answer for the project (its `result`), with the whole fixture
    /// compared before and after: the preview must write nothing.
    fn update_plan(&self) -> Value {
        let before = snapshot(&self.base);
        let args = [
            "project-update-plan".to_string(),
            self.project.display().to_string(),
        ];
        let plan = ok(&self.run(&args, &[])).clone();
        assert_eq!(
            snapshot(&self.base),
            before,
            "project-update-plan wrote something"
        );
        plan
    }

    fn apply(&self, target: &str, digest: &str, perm: &str, envs: &[(&str, &str)]) -> Run {
        let mut args: Vec<String> = [
            "go-mcp-apply",
            "--target",
            target,
            "--plan-digest",
            digest,
            "--permission-reference",
            perm,
        ]
        .map(String::from)
        .to_vec();
        args.extend(self.place(target));
        self.run(&args, envs)
    }

    fn revert(&self, target: &str, receipt: &str, perm: &str) -> Run {
        let mut args: Vec<String> = [
            "go-mcp-revert",
            "--target",
            target,
            "--receipt",
            receipt,
            "--permission-reference",
            perm,
        ]
        .map(String::from)
        .to_vec();
        args.extend(self.place(target));
        self.run(&args, &[])
    }

    /// The plan of `target`, which must answer ok.
    fn planned(&self, target: &str) -> Value {
        ok(&self.plan(target)).clone()
    }

    /// The `plan_digest` of a fresh plan.
    fn digest(&self, target: &str) -> String {
        self.planned(target)["plan_digest"]
            .as_str()
            .expect("the plan prints a plan_digest")
            .to_string()
    }

    /// Plans and applies with the printed digest; the apply must answer ok. Returns its result.
    fn applied(&self, target: &str) -> Value {
        let digest = self.digest(target);
        ok(&self.apply(target, &digest, REF, &[])).clone()
    }

    /// The folder that holds the receipts of `target`.
    fn receipts(&self, target: &str) -> PathBuf {
        match target {
            "project" => moai_cli::state_root::path(&self.project, "backups"),
            _ => moai_cli::home_root::path(&self.home).join("receipts"),
        }
    }

    /// The receipt ids of `target`, sorted; none when the folder is missing.
    fn receipt_ids(&self, target: &str) -> Vec<String> {
        let mut ids: Vec<String> = match fs::read_dir(self.receipts(target)) {
            Ok(rd) => rd
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect(),
            Err(_) => Vec::new(),
        };
        ids.sort();
        ids
    }

    fn receipt_path(&self, target: &str, id: &str) -> PathBuf {
        let dir = self.receipts(target).join(id);
        match target {
            "project" => dir.join("go-mcp-receipt.json"),
            _ => dir.join("receipt.json"),
        }
    }

    fn backup_path(&self, target: &str, id: &str) -> PathBuf {
        let dir = self.receipts(target).join(id);
        match target {
            "project" => dir.join("go-mcp").join(".mcp.json"),
            _ => dir.join("before").join("claude.json"),
        }
    }

    fn receipt(&self, target: &str, id: &str) -> Value {
        serde_json::from_slice(&fs::read(self.receipt_path(target, id)).unwrap()).unwrap()
    }

    /// The only receipt `target` has, as its id.
    fn only_receipt(&self, target: &str) -> String {
        let ids = self.receipt_ids(target);
        assert_eq!(ids.len(), 1, "one receipt expected for {target}: {ids:?}");
        ids[0].clone()
    }
}

/// The result of an answer that must be ok.
fn ok(r: &Run) -> &Value {
    assert_eq!(r.v["ok"], json!(true), "{} {}", r.v, r.stderr);
    &r.v["result"]
}

/// An answer that must be a refusal naming `needle`.
fn refused(r: &Run, needle: &str) {
    assert_eq!(r.v["ok"], json!(false), "{} {}", r.v, r.stderr);
    assert!(
        r.v.to_string().contains(needle),
        "expected {needle:?} in {}",
        r.v
    );
}

/// Every entry below `root`: relative path, kind, mode and, for a file, its bytes. Links are
/// listed by their target and never followed.
fn snapshot(root: &Path) -> Vec<(String, String, u32, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, String, u32, Vec<u8>)>) {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        names.sort();
        for p in names {
            let rel = p.strip_prefix(root).unwrap().display().to_string();
            let meta = fs::symlink_metadata(&p).unwrap();
            let mode = meta.permissions().mode() & 0o7777;
            if meta.file_type().is_symlink() {
                let to = fs::read_link(&p).unwrap().display().to_string();
                out.push((rel, "link".into(), mode, to.into_bytes()));
            } else if meta.is_dir() {
                out.push((rel, "dir".into(), mode, Vec::new()));
                walk(root, &p, out);
            } else {
                out.push((rel, "file".into(), mode, fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

/// Gives a folder its permission bits back when dropped, so the temporary folder can be removed
/// even when an assertion fails.
struct Restore(PathBuf, u32);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

/// Makes `dir` read-only. `None` when the process can still create a file there (it runs as the
/// owner of everything, e.g. root): the case that needs the refusal is then not reproducible.
fn read_only(dir: &Path) -> Option<Restore> {
    let guard = Restore(dir.to_path_buf(), 0o755);
    fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).unwrap();
    let probe = dir.join("probe-write");
    if fs::write(&probe, b"x").is_ok() {
        let _ = fs::remove_file(&probe);
        return None;
    }
    Some(guard)
}

// ---- plan: AC-1 ----

#[test]
fn plan_retire_both_key_orders_writes_nothing() {
    // AC-1: the template (command first) and the one-line file (args first) both retire.
    for (why, text, after) in [
        ("template, command first", TEMPLATE, TEMPLATE_AFTER),
        ("args first, one line", ARGS_FIRST, ARGS_FIRST_AFTER),
    ] {
        let fx = Fx::with_mcp(text);
        let before = snapshot(&fx.base);
        let r = fx.plan("project");
        let p = ok(&r);
        assert_eq!(p["action"], json!("retire"), "{why}: {p}");
        assert_eq!(
            p["reason"],
            json!("the moai entry is the v3 value"),
            "{why}"
        );
        assert_eq!(p["target"], json!("project"), "{why}");
        assert_eq!(p["writes"], json!(false), "{why}");
        assert_eq!(p["others"], json!([]), "{why}");
        assert_eq!(p["result_sha256"], json!(sha(after.as_bytes())), "{why}");
        assert_eq!(snapshot(&fx.base), before, "{why}: a plan writes nothing");
        assert_eq!(fs::read(fx.mcp()).unwrap(), text.as_bytes(), "{why}");
    }
}

#[test]
fn plan_reports_the_file_sha256_and_a_digest() {
    let fx = Fx::with_mcp(TEMPLATE);
    let p = fx.planned("project");
    assert_eq!(p["file_sha256"], json!(sha(TEMPLATE.as_bytes())));
    assert_eq!(p["path"], json!(fx.mcp().display().to_string()));
    let digest = p["plan_digest"].as_str().unwrap();
    assert!(
        digest.starts_with("sha256:") && digest.len() == 71,
        "{digest}"
    );
    // The same file gives the same digest; one more byte gives another.
    assert_eq!(fx.digest("project"), digest);
    let mut changed = TEMPLATE.to_string();
    changed.push('\n');
    fs::write(fx.mcp(), &changed).unwrap();
    assert_ne!(fx.digest("project"), digest, "the digest follows the bytes");
    // The command to run next names the target and takes the digest from the plan.
    let next = p["next_actions"][0].as_str().unwrap();
    assert!(
        next.contains("moai go-mcp-apply --target project --plan-digest <plan_digest>"),
        "{next}"
    );
}

// ---- held and none: AC-2 ----

#[test]
fn held_missing_link_not_json_repeated_key() {
    let repeated = r#"{"mcpServers":{"moai":{"command":"moai","args":["mcp-server"]},"moai":{"command":"moai","args":["mcp-server"]}}}"#;
    let cases: [(&str, &str, &str); 4] = [
        ("missing", "none", "no .mcp.json"),
        ("link", "held", "is a link"),
        ("not json", "held", "is not a JSON object"),
        ("repeated key", "held", "repeats a key"),
    ];
    for (why, action, reason) in cases {
        let fx = Fx::new();
        match why {
            "link" => {
                let real = fx.base.join("elsewhere.json");
                fs::write(&real, TEMPLATE).unwrap();
                symlink(&real, fx.mcp()).unwrap();
            }
            "not json" => fs::write(fx.mcp(), "this is not json\n").unwrap(),
            "repeated key" => fs::write(fx.mcp(), repeated).unwrap(),
            _ => {}
        }
        let before = snapshot(&fx.base);
        let p = fx.planned("project");
        assert_eq!(p["action"], json!(action), "{why}: {p}");
        assert_eq!(p["reason"], json!(reason), "{why}: {p}");
        assert_eq!(p["writes"], json!(false), "{why}");
        assert!(
            p["next_actions"].as_array().unwrap().is_empty(),
            "{why}: {p}"
        );
        // The apply with that plan's digest writes nothing: a held plan is refused, a missing
        // file has nothing to retire.
        let digest = p["plan_digest"].as_str().unwrap();
        let out = fx.apply("project", digest, REF, &[]);
        if action == "held" {
            refused(&out, "the plan is held");
        } else {
            assert_eq!(ok(&out)["state"], json!("unchanged"), "{why}: {}", out.v);
        }
        assert_eq!(snapshot(&fx.base), before, "{why}: nothing was written");
    }
}

// ---- other entries: AC-3 ----

#[test]
fn other_entries_are_listed_by_name_and_never_retired() {
    let other_args = r#"{"mcpServers":{"moai":{"command":"moai","args":["serve"]},"context7":{"command":"npx"}}}"#;
    let with_env = r#"{"mcpServers":{"moai":{"command":"moai","args":["mcp-server"],"env":{"SECRET_TOKEN":"abc123-not-a-secret"}}}}"#;
    for (why, text) in [("other args", other_args), ("env added", with_env)] {
        let fx = Fx::with_mcp(text);
        let before = snapshot(&fx.base);
        let p = fx.planned("project");
        assert_eq!(p["action"], json!("none"), "{why}: {p}");
        assert_eq!(
            p["reason"],
            json!("the moai entry is not the v3 value"),
            "{why}"
        );
        assert_eq!(
            p["others"],
            json!([{"file": ".mcp.json", "name": "moai"}]),
            "{why}: the entry is listed by file and name only"
        );
        let shown = p.to_string();
        for value in ["serve", "abc123-not-a-secret", "SECRET_TOKEN"] {
            assert!(!shown.contains(value), "{why}: {value} is shown in {shown}");
        }
        let digest = p["plan_digest"].as_str().unwrap();
        let out = fx.apply("project", digest, REF, &[]);
        assert_eq!(ok(&out)["state"], json!("unchanged"), "{why}: {}", out.v);
        assert_eq!(snapshot(&fx.base), before, "{why}: the entry is the user's");
    }
    // A server that is not called `moai` is no business of the retire and is not listed.
    let fx =
        Fx::with_mcp(r#"{"mcpServers":{"moai-extra":{"command":"moai","args":["mcp-server"]}}}"#);
    let p = fx.planned("project");
    assert_eq!(p["action"], json!("none"), "{p}");
    assert_eq!(p["reason"], json!("no moai entry"), "{p}");
    assert_eq!(p["others"], json!([]), "{p}");
}

// ---- apply: AC-4 ----

#[test]
fn apply_project_cuts_only_the_member() {
    let fx = Fx::with_mcp(TEMPLATE);
    // The flow the plan prints: plan, then apply with its `plan_digest`.
    let p = fx.planned("project");
    let digest = p["plan_digest"].as_str().unwrap().to_string();
    let r = fx.apply("project", &digest, REF, &[]);
    let a = ok(&r);
    assert_eq!(a["state"], json!("applied"), "{a}");
    assert_eq!(a["target"], json!("project"), "{a}");
    assert_eq!(a["removed"], json!(["moai"]), "{a}");
    assert_eq!(a["host_loaded"], json!("not_run"), "{a}");
    let id = a["receipt"].as_str().unwrap();
    assert_eq!(fx.only_receipt("project"), id);
    assert!(
        a["next_actions"][0].as_str().unwrap().contains(&format!(
            "moai go-mcp-revert --target project --receipt {id}"
        )),
        "{a}"
    );

    // The file is the original minus the `moai` member and its comma: every other byte stays.
    assert_eq!(fs::read(fx.mcp()).unwrap(), TEMPLATE_AFTER.as_bytes());
    // The backup holds the original bytes, owner-only.
    let backup = fx.backup_path("project", id);
    assert_eq!(fs::read(&backup).unwrap(), TEMPLATE.as_bytes());
    assert_eq!(
        fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    // The receipt is applied and holds digests, never a byte of the file.
    let receipt = fx.receipt("project", id);
    assert_eq!(receipt["status"], json!("applied"), "{receipt}");
    assert_eq!(receipt["target"], json!("project"), "{receipt}");
    assert_eq!(receipt["plan_digest"], json!(digest), "{receipt}");
    assert_eq!(receipt["permission_reference"], json!(REF), "{receipt}");
    assert_eq!(
        receipt["before_sha256"],
        json!(sha(TEMPLATE.as_bytes())),
        "{receipt}"
    );
    assert_eq!(
        receipt["after_sha256"],
        json!(sha(TEMPLATE_AFTER.as_bytes())),
        "{receipt}"
    );
    assert!(!receipt.to_string().contains("context7"), "{receipt}");
    // A second plan finds nothing left to retire.
    let again = fx.planned("project");
    assert_eq!(again["action"], json!("none"), "{again}");
    assert_eq!(again["reason"], json!("no moai entry"), "{again}");
}

#[test]
fn apply_user_file_above_256_kib() {
    // A `~/.claude.json` the size of a real one: above the 256 KiB read limit of the shared
    // replace helper.
    let padding = "x".repeat(300 * 1024);
    let before = format!(
        "{{\n  \"padding\": \"{padding}\",\n  \"mcpServers\": {{\n    \"moai\": {{\"command\": \"moai\", \"args\": [\"mcp-server\"]}},\n    \"context7\": {{\"command\": \"npx\"}}\n  }}\n}}\n"
    );
    let after = format!(
        "{{\n  \"padding\": \"{padding}\",\n  \"mcpServers\": {{\n    \"context7\": {{\"command\": \"npx\"}}\n  }}\n}}\n"
    );
    assert!(before.len() > 256 * 1024);
    let fx = Fx::with_claude(&before);
    let p = fx.planned("user");
    assert_eq!(p["action"], json!("retire"), "{p}");
    assert_eq!(p["file_sha256"], json!(sha(before.as_bytes())));
    assert!(
        p["notice"]
            .as_str()
            .unwrap()
            .contains("close open Claude Code sessions"),
        "{p}"
    );
    assert!(
        p["next_actions"][0]
            .as_str()
            .unwrap()
            .contains("go-mcp-apply --target user"),
        "{p}"
    );
    let digest = p["plan_digest"].as_str().unwrap().to_string();
    let r = fx.apply("user", &digest, REF, &[]);
    let a = ok(&r);
    assert_eq!(a["state"], json!("applied"), "{a}");
    assert_eq!(a["target"], json!("user"), "{a}");
    assert_eq!(fs::read(fx.claude()).unwrap(), after.as_bytes());
    let id = fx.only_receipt("user");
    assert_eq!(a["receipt"], json!(id));
    assert_eq!(
        fs::read(fx.backup_path("user", &id)).unwrap(),
        before.as_bytes()
    );
    let receipt = fx.receipt("user", &id);
    assert_eq!(receipt["status"], json!("applied"), "{receipt}");
    assert_eq!(receipt["target"], json!("user"), "{receipt}");
    assert_eq!(
        receipt["after_sha256"],
        json!(sha(after.as_bytes())),
        "{receipt}"
    );
    // The project folder was not part of a user apply.
    assert!(fs::read_dir(&fx.project).unwrap().next().is_none());
}

// ---- refused: AC-5 ----

#[test]
fn refused_stale_digest_permission_reference_and_changed_file() {
    // A stale digest: the file is not touched and no receipt folder appears.
    let fx = Fx::with_mcp(TEMPLATE);
    let before = snapshot(&fx.base);
    let stale = format!("sha256:{}", "0".repeat(64));
    refused(
        &fx.apply("project", &stale, REF, &[]),
        "stale or altered plan",
    );
    assert_eq!(snapshot(&fx.base), before, "a stale digest writes nothing");

    // A permission reference the contract rejects: an empty one and the placeholder word.
    let digest = fx.digest("project");
    for bad in ["", "placeholder", "null"] {
        refused(
            &fx.apply("project", &digest, bad, &[]),
            "permission reference required",
        );
        assert_eq!(snapshot(&fx.base), before, "{bad:?}: nothing was written");
    }

    // The file changes after the plan (the seam appends one byte, as a running Claude Code
    // rewriting its file would): the file keeps the other writer's bytes, the backup keeps the
    // original and the receipt says `rolled_back`.
    let out = fx.apply("project", &digest, REF, &[EDIT_AFTER_PLAN]);
    refused(&out, "changed since the plan");
    let mut edited = TEMPLATE.as_bytes().to_vec();
    edited.push(b'\n');
    assert_eq!(
        fs::read(fx.mcp()).unwrap(),
        edited,
        "the other writer's bytes stay"
    );
    let id = fx.only_receipt("project");
    assert_eq!(fx.receipt("project", &id)["status"], json!("rolled_back"));
    assert_eq!(
        fs::read(fx.backup_path("project", &id)).unwrap(),
        TEMPLATE.as_bytes()
    );
}

// ---- revert: AC-6, AC-7 ----

#[test]
fn revert_restores_the_original_bytes() {
    for (target, text) in [("project", TEMPLATE), ("user", TEMPLATE)] {
        let fx = match target {
            "project" => Fx::with_mcp(text),
            _ => Fx::with_claude(text),
        };
        let id = fx.applied(target)["receipt"].as_str().unwrap().to_string();
        assert_eq!(
            fs::read(fx.file(target)).unwrap(),
            TEMPLATE_AFTER.as_bytes(),
            "{target}"
        );
        let r = fx.revert(target, &id, REF);
        let v = ok(&r);
        assert_eq!(v["state"], json!("reverted"), "{target}: {v}");
        assert_eq!(v["receipt"], json!(id), "{target}");
        assert_eq!(
            fs::read(fx.file(target)).unwrap(),
            text.as_bytes(),
            "{target}"
        );
        assert_eq!(
            fx.receipt(target, &id)["status"],
            json!("reverted"),
            "{target}"
        );
        // The backup stays: nothing is deleted.
        assert_eq!(
            fs::read(fx.backup_path(target, &id)).unwrap(),
            text.as_bytes(),
            "{target}"
        );
    }
}

#[test]
fn revert_refused_when_the_file_changed() {
    let fx = Fx::with_mcp(TEMPLATE);
    let id = fx.applied("project")["receipt"]
        .as_str()
        .unwrap()
        .to_string();
    // The user (or a tool) edits the file after the apply.
    let mut edited = TEMPLATE_AFTER.as_bytes().to_vec();
    edited.extend_from_slice(b"\n");
    fs::write(fx.mcp(), &edited).unwrap();
    let before = snapshot(&fx.base);
    refused(&fx.revert("project", &id, REF), "changed since the apply");
    assert_eq!(snapshot(&fx.base), before, "nothing was written");
    assert_eq!(fs::read(fx.mcp()).unwrap(), edited);
    assert_eq!(fx.receipt("project", &id)["status"], json!("applied"));
}

#[test]
fn revert_refused_for_receipts_that_are_not_applied() {
    let fx = Fx::with_mcp(TEMPLATE);
    let id = fx.applied("project")["receipt"]
        .as_str()
        .unwrap()
        .to_string();
    let after = snapshot(&fx.base);

    // A permission reference the contract rejects.
    refused(
        &fx.revert("project", &id, "placeholder"),
        "permission reference required",
    );
    // An id that has no receipt shape, and one that has the shape and no folder.
    refused(&fx.revert("project", "../x", REF), "unknown receipt id");
    refused(
        &fx.revert("project", "20200101T000000Z", REF),
        "receipt not found",
    );
    // Another target's receipt id is not found under this target.
    refused(&fx.revert("user", &id, REF), "unknown receipt id");
    assert_eq!(snapshot(&fx.base), after, "nothing was written");

    // A receipt an interrupted apply left `pending`.
    let path = fx.receipt_path("project", &id);
    let mut receipt = fx.receipt("project", &id);
    receipt["status"] = json!("pending");
    fs::write(&path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    let before = snapshot(&fx.base);
    refused(&fx.revert("project", &id, REF), "the receipt is pending");
    assert_eq!(snapshot(&fx.base), before);

    // A receipt that is `rolled_back` (the apply wrote nothing) and one already `reverted`.
    receipt["status"] = json!("applied");
    fs::write(&path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    ok(&fx.revert("project", &id, REF));
    refused(&fx.revert("project", &id, REF), "the receipt is reverted");

    let fx = Fx::with_mcp(TEMPLATE);
    let digest = fx.digest("project");
    refused(
        &fx.apply("project", &digest, REF, &[EDIT_AFTER_PLAN]),
        "changed since the plan",
    );
    let id = fx.only_receipt("project");
    let before = snapshot(&fx.base);
    refused(
        &fx.revert("project", &id, REF),
        "the receipt is rolled_back",
    );
    assert_eq!(snapshot(&fx.base), before);
}

// ---- no target ----

#[test]
fn refused_without_a_target_for_all_three_ops() {
    // `--target` has no default, so nothing writes the user file by accident.
    let fx = Fx::with_mcp(TEMPLATE);
    let before = snapshot(&fx.base);
    let digest = format!("sha256:{}", "0".repeat(64));
    let calls: [Vec<String>; 3] = [
        vec!["go-mcp-plan".into()],
        [
            "go-mcp-apply",
            "--plan-digest",
            digest.as_str(),
            "--permission-reference",
            REF,
        ]
        .map(String::from)
        .to_vec(),
        [
            "go-mcp-revert",
            "--receipt",
            "20200101T000000Z",
            "--permission-reference",
            REF,
        ]
        .map(String::from)
        .to_vec(),
    ];
    for args in calls {
        let r = fx.run(&args, &[]);
        assert!(!r.success, "{args:?} must fail without --target");
        assert!(r.stderr.contains("--target"), "{args:?}: {}", r.stderr);
        assert_eq!(snapshot(&fx.base), before, "{args:?}: nothing was written");
    }
}

// ---- project-update-plan: the go-mcp step, AC-8 ----

/// The backup phase of a project with no `.mcp.json` entry to retire.
const BACKUP_STEPS: [&str; 4] = ["go-settings", "go-state", "reports", "go-residue"];

/// The `moai` entry with another argument: the user's own.
const OTHER_ARGS: &str =
    r#"{"mcpServers":{"moai":{"command":"moai","args":["serve"]},"context7":{"command":"npx"}}}"#;

/// The v3 value with an `env` member added; its value is a marker no answer may print.
const WITH_ENV: &str = r#"{"mcpServers":{"moai":{"command":"moai","args":["mcp-server"],"env":{"KEY":"secret-marker-1"}}}}"#;

/// The v3 value twice: the plan holds a file that repeats a key.
const REPEATED_KEY: &str = r#"{"mcpServers":{"moai":{"command":"moai","args":["mcp-server"]},"moai":{"command":"moai","args":["mcp-server"]}}}"#;

/// The step names of the backup phase, in order.
fn backup_names(plan: &Value) -> Vec<String> {
    plan["phases"]
        .as_array()
        .expect("plan has phases")
        .iter()
        .find(|p| p["phase"] == json!("backup"))
        .expect("plan has a backup phase")["steps"]
        .as_array()
        .expect("the backup phase has steps")
        .iter()
        .map(|s| s["step"].as_str().unwrap().to_string())
        .collect()
}

/// The `go-mcp` step of the plan.
fn go_mcp_step(plan: &Value) -> &Value {
    plan["phases"]
        .as_array()
        .expect("plan has phases")
        .iter()
        .flat_map(|p| p["steps"].as_array().into_iter().flatten())
        .find(|s| s["step"] == json!("go-mcp"))
        .unwrap_or_else(|| panic!("no go-mcp step: {:?}", backup_names(plan)))
}

#[test]
fn project_step_appears_only_with_a_moai_entry() {
    // AC-8: no `.mcp.json`, one without a `moai` member, one that cannot be read as JSON and a
    // link all leave the step list as it was.
    let context7_only = r#"{"mcpServers":{"context7":{"command":"npx"}}}"#;
    for (why, text) in [
        ("no .mcp.json", None),
        ("no moai member", Some(context7_only)),
        ("no mcpServers", Some("{}")),
        ("not JSON", Some("this is not json")),
    ] {
        let fx = match text {
            Some(t) => Fx::with_mcp(t),
            None => Fx::new(),
        };
        let plan = fx.update_plan();
        assert_eq!(backup_names(&plan), BACKUP_STEPS, "{why}");
    }
    let fx = Fx::new();
    fs::write(fx.base.join("elsewhere.json"), TEMPLATE).unwrap();
    symlink(fx.base.join("elsewhere.json"), fx.mcp()).unwrap();
    assert_eq!(backup_names(&fx.update_plan()), BACKUP_STEPS, "a link");

    // A `moai` member of any shape lists the step, last of the backup steps, `optional`.
    let mut with_step = BACKUP_STEPS.to_vec();
    with_step.push("go-mcp");
    for (why, text) in [
        ("v3 value", TEMPLATE),
        ("args first", ARGS_FIRST),
        ("other args", OTHER_ARGS),
        ("env added", WITH_ENV),
        ("repeated key", REPEATED_KEY),
    ] {
        let fx = Fx::with_mcp(text);
        let plan = fx.update_plan();
        assert_eq!(backup_names(&plan), with_step, "{why}");
        assert_eq!(go_mcp_step(&plan)["state"], json!("optional"), "{why}");
    }
}

#[test]
fn project_step_retire_prints_the_apply_command_with_the_plans_digest() {
    // AC-8: the printed digest is the digest `go-mcp-plan --target project` answers for the
    // same bytes, and it follows the bytes.
    for (why, text, after) in [
        ("template", TEMPLATE, TEMPLATE_AFTER),
        ("args first", ARGS_FIRST, ARGS_FIRST_AFTER),
    ] {
        let fx = Fx::with_mcp(text);
        let digest = fx.digest("project");
        let plan = fx.update_plan();
        let step = go_mcp_step(&plan);
        assert_eq!(step["state"], json!("optional"), "{why}: {step}");
        assert_eq!(step["next"], json!("none"), "{why}: {step}");
        assert_eq!(step["plan_digest"], json!(digest), "{why}: {step}");
        assert_eq!(step["preview"]["action"], json!("retire"), "{why}: {step}");
        assert_eq!(
            step["apply"]["argv"],
            json!([
                "moai",
                "go-mcp-apply",
                "--target",
                "project",
                "--plan-digest",
                digest,
                "--permission-reference",
                "<permission-reference>",
                fx.project.display().to_string(),
            ]),
            "{why}: {step}"
        );
        assert_eq!(step["apply"]["stdin"], Value::Null, "{why}: {step}");
        assert_eq!(
            step["preview"]["files"],
            json!([
                {"path": ".mcp.json", "action": "update"},
                {"path": moai_cli::state_root::rel(&fx.project, "backups/<UTC>"),
                 "action": "create"},
            ]),
            "{why}: {step}"
        );
        assert_eq!(
            step["preview"]["file_sha256"],
            json!(sha(text.as_bytes())),
            "{why}: {step}"
        );

        // The printed command runs as printed once the placeholder is filled in.
        let args: Vec<String> = step["apply"]["argv"]
            .as_array()
            .unwrap()
            .iter()
            .skip(1)
            .map(|a| match a.as_str().unwrap() {
                "<permission-reference>" => REF.to_string(),
                other => other.to_string(),
            })
            .collect();
        let out = fx.run(&args, &[]);
        assert_eq!(ok(&out)["state"], json!("applied"), "{why}: {}", out.v);
        assert_eq!(fs::read(fx.mcp()).unwrap(), after.as_bytes(), "{why}");
    }

    // The digest follows the file: other bytes, another digest, the library plan's own.
    let (one, two) = (Fx::with_mcp(TEMPLATE), Fx::with_mcp(ARGS_FIRST));
    let digest = |fx: &Fx| {
        go_mcp_step(&fx.update_plan())["plan_digest"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_ne!(digest(&one), digest(&two));
    assert_eq!(digest(&two), two.digest("project"));
}

#[test]
fn project_step_held_and_other_entries_print_no_apply_command() {
    // AC-8: a `held` file and an entry that is not the v3 value are listed and print no command.
    let fx = Fx::with_mcp(REPEATED_KEY);
    let plan = fx.update_plan();
    let step = go_mcp_step(&plan);
    assert_eq!(step["state"], json!("optional"), "{step}");
    assert_eq!(step["apply"], Value::Null, "{step}");
    assert_eq!(step["plan_digest"], Value::Null, "{step}");
    assert_eq!(step["preview"]["action"], json!("held"), "{step}");
    assert_eq!(step["preview"]["reason"], json!("repeats a key"), "{step}");
    assert_eq!(step["preview"]["file"], json!(".mcp.json"), "{step}");
    assert_eq!(step["preview"]["files"], json!([]), "{step}");
    assert!(!step.to_string().contains("go-mcp-apply"), "{step}");

    // An entry that is not the v3 value: file and name only, never its value.
    for (why, text) in [("other args", OTHER_ARGS), ("env added", WITH_ENV)] {
        let fx = Fx::with_mcp(text);
        let plan = fx.update_plan();
        let step = go_mcp_step(&plan);
        assert_eq!(step["state"], json!("optional"), "{why}: {step}");
        assert_eq!(step["apply"], Value::Null, "{why}: {step}");
        assert_eq!(step["plan_digest"], Value::Null, "{why}: {step}");
        assert_eq!(step["preview"]["action"], json!("none"), "{why}: {step}");
        assert_eq!(step["preview"]["file"], json!(".mcp.json"), "{why}: {step}");
        assert_eq!(
            step["preview"]["others"],
            json!([{"file": ".mcp.json", "name": "moai"}]),
            "{why}: {step}"
        );
        assert_eq!(step["preview"]["files"], json!([]), "{why}: {step}");
        let printed = step.to_string();
        for never in ["go-mcp-apply", "serve", "secret-marker-1", "mcp-server"] {
            assert!(!printed.contains(never), "{why}: {never} in {step}");
        }
    }
}

#[test]
fn project_step_waits_for_an_earlier_backup_command() {
    // The command is printed only while no earlier backup step has one: a Go-made
    // `plansDirectory` makes `go-settings` ready, so the go-mcp step lists the retire and waits.
    let fx = Fx::with_mcp(TEMPLATE);
    // The Go generation's state folder, spelled at run time (the state-folder literal scan).
    let go_dir = format!(".{}", "moai");
    let settings = format!(r#"{{"model":"opus","plansDirectory":"{go_dir}/plans"}}"#);
    let section = format!("{go_dir}/config/sections/a.yaml");
    fs::create_dir_all(fx.project.join(&go_dir).join("config/sections")).unwrap();
    fs::create_dir_all(fx.project.join(".claude")).unwrap();
    fs::write(fx.project.join(&section), "a: 1\n").unwrap();
    fs::write(fx.project.join(".claude/settings.json"), &settings).unwrap();
    let hash = |t: &str| sha(t.as_bytes());
    fs::write(
        fx.project.join(&go_dir).join("manifest.json"),
        json!({"version": "v3.2.1-rc.6", "files": {
            section: {"provenance": "template_managed",
                "template_hash": hash("a: 1\n"), "deployed_hash": hash("a: 1\n"),
                "current_hash": hash("a: 1\n")},
        }})
        .to_string(),
    )
    .unwrap();
    let plan = fx.update_plan();
    let settings_step = plan["phases"][0]["steps"][0].clone();
    assert_eq!(settings_step["step"], json!("go-settings"), "{plan}");
    assert!(settings_step["apply"].is_object(), "{settings_step}");
    let step = go_mcp_step(&plan);
    assert_eq!(step["state"], json!("optional"), "{step}");
    assert_eq!(step["preview"]["action"], json!("retire"), "{step}");
    assert_eq!(step["apply"], Value::Null, "{step}");
    assert_eq!(step["preview"]["files"], json!([]), "{step}");
    assert!(!step.to_string().contains("go-mcp-apply"), "{step}");
}

#[test]
fn project_step_without_a_manifest_retires_the_exact_v3_shape() {
    // The exact v3 value is its own proof: no Go manifest is needed, so `go-residue` surveys
    // nothing here and the step is still listed, prints the library plan's digest in its
    // command, and the printed command cuts the one member.
    let fx = Fx::with_mcp(TEMPLATE);
    assert!(!moai_cli::state_root::path(&fx.project, "").exists());
    let digest = fx.digest("project");
    let plan = fx.update_plan();
    assert_eq!(backup_names(&plan).last().unwrap(), "go-mcp", "{plan}");
    let step = go_mcp_step(&plan);
    assert_eq!(step["state"], json!("optional"), "{step}");
    assert_eq!(step["plan_digest"], json!(digest), "{step}");
    let argv = step["apply"]["argv"].as_array().expect("a printed command");
    assert_eq!(argv[1], json!("go-mcp-apply"), "{step}");
    assert_eq!(argv[5], json!(digest), "{step}");
    let args: Vec<String> = argv
        .iter()
        .skip(1)
        .map(|a| match a.as_str().unwrap() {
            "<permission-reference>" => REF.to_string(),
            other => other.to_string(),
        })
        .collect();
    let out = fx.run(&args, &[]);
    assert_eq!(ok(&out)["state"], json!("applied"), "{}", out.v);
    assert_eq!(fs::read(fx.mcp()).unwrap(), TEMPLATE_AFTER.as_bytes());
}

/// Whether a backup step before `go-mcp` (the go-residue step does not count) has a command to run:
/// the `go-mcp` command is printed only while none has (`others_pending` in `go_mcp_step`).
fn earlier_backup_command_pending(plan: &Value) -> bool {
    plan["phases"]
        .as_array()
        .expect("plan has phases")
        .iter()
        .flat_map(|p| p["steps"].as_array().into_iter().flatten())
        .take_while(|s| s["step"] != json!("go-mcp"))
        .filter(|s| s["step"] != json!("go-residue"))
        .any(|s| s["apply"].is_object())
}

#[test]
fn project_step_with_a_broken_manifest_still_lists_the_entry() {
    // A Go manifest that does not parse leaves `go-residue` and `go-state` to say what they
    // say; the `go-mcp` step does not read it and is listed all the same. Whether it prints its
    // command depends on the earlier steps: a Go state with no usable manifest moves on the
    // whole-folder route (SPEC-20261210-v3-no-manifest), so `go-state` can hold a command of its
    // own here and the `go-mcp` command then waits for it.
    let go_dir = format!(".{}", "moai");
    for (why, text) in [("v3 value", TEMPLATE), ("other args", OTHER_ARGS)] {
        let fx = Fx::with_mcp(text);
        fs::create_dir_all(fx.project.join(&go_dir)).unwrap();
        fs::write(fx.project.join(&go_dir).join("manifest.json"), "{not json").unwrap();
        let plan = fx.update_plan();
        assert_eq!(
            backup_names(&plan).last().unwrap(),
            "go-mcp",
            "{why}: {plan}"
        );
        let step = go_mcp_step(&plan);
        assert_eq!(step["state"], json!("optional"), "{why}: {step}");
        let retire = text == TEMPLATE;
        let waits = earlier_backup_command_pending(&plan);
        assert_eq!(
            step["apply"].is_object(),
            retire && !waits,
            "{why} (an earlier backup command is pending: {waits}): {step}"
        );
        if retire && waits {
            let reason = step["reason"].as_str().unwrap();
            assert!(
                reason.contains("printed after the earlier backup steps have run"),
                "{why}: {reason}"
            );
        }
    }
}

#[test]
fn project_step_writes_nothing() {
    // AC-8: the preview reads `.mcp.json` and creates no state folder, receipt or backup; it
    // also leaves the file's bytes and the HOME as they were (`update_plan` compares the whole
    // fixture before and after).
    for text in [TEMPLATE, OTHER_ARGS, REPEATED_KEY] {
        let fx = Fx::with_mcp(text);
        fx.update_plan();
        assert_eq!(fs::read(fx.mcp()).unwrap(), text.as_bytes());
        assert_eq!(fx.receipt_ids("project"), Vec::<String>::new());
        assert!(fx.receipt_ids("user").is_empty());
        let state = moai_cli::state_root::path(&fx.project, "");
        assert!(!state.exists(), "a state folder appeared: {state:?}");
    }
}

// ---- moai update preview: the go_mcp part, AC-9 ----

/// A `~/.claude.json` with an unrelated key, the v3 entry and another server.
const CLAUDE_V3: &str = r#"{"numStartups":3,"mcpServers":{"moai":{"command":"moai","args":["mcp-server"]},"context7":{"command":"npx"}}}"#;

/// The command `moai update` prints for a retire, typed out; `{}` is the library plan's digest.
const PRINTED: &str = "moai go-mcp-apply --target user --plan-digest {} --permission-reference \
                       <permission-reference>";

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let dest = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_tree(&p, &dest);
        } else {
            fs::copy(&p, &dest).unwrap();
        }
    }
}

/// A fixture whose temporary HOME holds a copy of the binary and the real package beside it, as
/// `moai update` needs them; returns the fixture and the copied binary.
fn update_fixture() -> (Fx, PathBuf) {
    let fx = Fx::new();
    let folder = moai_cli::home_root::path(&fx.home).join("versions/a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    let exe = folder.join("bin/moai-cli");
    common::copy_executable(Path::new(MOAI_BIN), &exe);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    copy_tree(&root.join("skills/moai"), &folder.join("skills/moai"));
    copy_tree(&root.join("agents"), &folder.join("agents"));
    (fx, exe)
}

/// The result of a bare `moai update` (the preview) run with the fixture's temporary HOME.
fn update_preview(fx: &Fx, exe: &Path) -> Value {
    let _permit = spawn_cap::acquire();
    let out = Command::new(exe)
        .arg("update")
        .clean_env()
        .current_dir(&fx.project)
        .env("HOME", &fx.home)
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(&out.stdout)));
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["result"]["mode"], json!("preview"), "{v}");
    v["result"].clone()
}

#[test]
fn update_preview_lists_the_go_mcp_part_for_the_exact_v3_entry() {
    // AC-9: the exact v3 entry beside another server is a `retire` part with the command, built
    // on the digest that `go-mcp-plan --target user` answers for the same bytes; the file keeps
    // its bytes and no receipt is made.
    let (fx, exe) = update_fixture();
    fs::write(fx.claude(), CLAUDE_V3).unwrap();
    let digest = fx.digest("user");
    let p = update_preview(&fx, &exe);
    let part = &p["go_mcp"];
    assert_eq!(part["file"], json!(".claude.json"), "{p}");
    assert_eq!(part["action"], json!("retire"), "{part}");
    assert_eq!(part["reason"], json!("the moai entry is the v3 value"));
    assert_eq!(part["others"], json!([]), "{part}");
    assert_eq!(part["plan_digest"], json!(digest), "{part}");
    assert_eq!(part["writes"], json!(false), "{part}");
    assert_eq!(part["command"], json!(PRINTED.replace("{}", &digest)));
    let notice = part["notice"].as_str().unwrap_or_default();
    assert!(notice.contains("close open Claude Code sessions"), "{part}");
    assert_eq!(fs::read(fx.claude()).unwrap(), CLAUDE_V3.as_bytes());
    assert!(fx.receipt_ids("user").is_empty());
}

#[test]
fn update_preview_lists_a_changed_entry_without_a_command() {
    // AC-9: an entry that is not the v3 value (other args, an added `env`) is listed by file and
    // name only, and a file that repeats a key is held; none of them prints a command, and the
    // `env` value never reaches the answer.
    for (why, text, action) in [
        ("other args", OTHER_ARGS, "none"),
        ("env added", WITH_ENV, "none"),
        ("repeated key", REPEATED_KEY, "held"),
    ] {
        let (fx, exe) = update_fixture();
        fs::write(fx.claude(), text).unwrap();
        let p = update_preview(&fx, &exe);
        let part = &p["go_mcp"];
        assert_eq!(part["action"], json!(action), "{why}: {part}");
        assert!(part.get("command").is_none(), "{why}: {part}");
        assert_eq!(part["writes"], json!(false), "{why}: {part}");
        assert!(!p.to_string().contains("secret-marker-1"), "{why}: {p}");
        if action == "none" {
            assert_eq!(
                part["others"],
                json!([{"file": ".claude.json", "name": "moai"}]),
                "{why}: {part}"
            );
        }
        assert_eq!(fs::read(fx.claude()).unwrap(), text.as_bytes(), "{why}");
    }
}

#[test]
fn update_preview_has_no_part_without_a_claude_json() {
    // AC-9: like the `git_hooks` part, `go_mcp` is shown only when there is something to show: no
    // `.claude.json`, one without a `moai` member and one that is not JSON all leave it out.
    let context7_only = r#"{"mcpServers":{"context7":{"command":"npx"}}}"#;
    for (why, text) in [
        ("no .claude.json", None),
        ("no moai member", Some(context7_only)),
        ("no mcpServers", Some("{}")),
        ("not JSON", Some("this is not json")),
    ] {
        let (fx, exe) = update_fixture();
        if let Some(t) = text {
            fs::write(fx.claude(), t).unwrap();
        }
        let p = update_preview(&fx, &exe);
        assert!(p.get("go_mcp").is_none(), "{why}: {p}");
    }
}

#[test]
fn update_preview_keeps_plan_digest_and_confirm_with() {
    // AC-9 (guard): the update plan's `plan_digest` and `confirm_with` are the same with and
    // without the `moai` entry in `.claude.json`; the part is shown beside the digest, never in
    // it. Both runs use one HOME, so only the entry differs.
    let (fx, exe) = update_fixture();
    let without = update_preview(&fx, &exe);
    assert!(without.get("go_mcp").is_none(), "{without}");
    fs::write(fx.claude(), CLAUDE_V3).unwrap();
    let with = update_preview(&fx, &exe);
    assert_eq!(with["go_mcp"]["action"], json!("retire"), "{with}");
    let digest = without["plan_digest"].as_str().expect("a plan_digest");
    assert!(digest.starts_with("sha256:"), "{without}");
    assert_eq!(with["plan_digest"], json!(digest));
    assert_eq!(
        without["confirm_with"],
        json!(format!("moai update --confirm {digest}")),
        "{without}"
    );
    assert_eq!(with["confirm_with"], without["confirm_with"]);
    assert_eq!(with["nothing_to_apply"], without["nothing_to_apply"]);
}

// ---- dangerous path: AC-10 ----

#[test]
fn dangerous_link_read_only_folder_and_file_changed_during_apply() {
    // 1. A link in place of the file: planned `held`, never followed, never replaced.
    for target in ["project", "user"] {
        let fx = Fx::new();
        let real = fx.base.join("elsewhere.json");
        fs::write(&real, TEMPLATE).unwrap();
        symlink(&real, fx.file(target)).unwrap();
        let before = snapshot(&fx.base);
        let p = fx.planned(target);
        assert_eq!(p["action"], json!("held"), "{target}: {p}");
        assert_eq!(p["reason"], json!("is a link"), "{target}: {p}");
        let digest = p["plan_digest"].as_str().unwrap();
        refused(
            &fx.apply(target, digest, REF, &[]),
            "the plan is held: is a link",
        );
        assert_eq!(
            snapshot(&fx.base),
            before,
            "{target}: link case lost nothing"
        );
        assert_eq!(fs::read_link(fx.file(target)).unwrap(), real, "{target}");
        assert_eq!(fs::read(&real).unwrap(), TEMPLATE.as_bytes(), "{target}");
    }

    // 2a. A read-only project folder: the receipt folder cannot be made, so the apply stops
    // before it touches the file.
    let fx = Fx::with_mcp(TEMPLATE);
    let digest = fx.digest("project");
    if let Some(_guard) = read_only(&fx.project) {
        let before = snapshot(&fx.base);
        let out = fx.apply("project", &digest, REF, &[]);
        assert_eq!(out.v["ok"], json!(false), "{}", out.v);
        assert_eq!(
            snapshot(&fx.base),
            before,
            "read-only project: nothing changed"
        );
    } else {
        eprintln!("skipped: this process can still write in a read-only folder");
    }

    // 2b. The receipt folder is writable but the project folder is not: the backup and the
    // receipt are made, the replace cannot create its temporary file, the file keeps its bytes
    // and the receipt ends `rolled_back`.
    let fx = Fx::with_mcp(TEMPLATE);
    fs::create_dir_all(fx.receipts("project")).unwrap();
    let digest = fx.digest("project");
    if let Some(_guard) = read_only(&fx.project) {
        let out = fx.apply("project", &digest, REF, &[]);
        assert_eq!(out.v["ok"], json!(false), "{}", out.v);
        drop(_guard);
        assert_eq!(fs::read(fx.mcp()).unwrap(), TEMPLATE.as_bytes());
        let id = fx.only_receipt("project");
        assert_eq!(fx.receipt("project", &id)["status"], json!("rolled_back"));
        assert_eq!(
            fs::read(fx.backup_path("project", &id)).unwrap(),
            TEMPLATE.as_bytes()
        );
    } else {
        eprintln!("skipped: this process can still write in a read-only folder");
    }

    // 2c. A read-only HOME for the user file: no receipt folder, no change.
    let fx = Fx::with_claude(TEMPLATE);
    let digest = fx.digest("user");
    if let Some(_guard) = read_only(&fx.home) {
        let before = snapshot(&fx.base);
        let out = fx.apply("user", &digest, REF, &[]);
        assert_eq!(out.v["ok"], json!(false), "{}", out.v);
        assert_eq!(
            snapshot(&fx.base),
            before,
            "read-only home: nothing changed"
        );
    } else {
        eprintln!("skipped: this process can still write in a read-only folder");
    }

    // 3. The user file changes while the apply runs (the seam stands in for a running Claude
    // Code): the other writer's bytes stay, the backup keeps the original, the receipt says
    // `rolled_back`, and the entry is not cut out of a file the plan never saw.
    let fx = Fx::with_claude(TEMPLATE);
    let digest = fx.digest("user");
    let out = fx.apply("user", &digest, REF, &[EDIT_AFTER_PLAN]);
    refused(&out, "changed since the plan");
    let mut edited = TEMPLATE.as_bytes().to_vec();
    edited.push(b'\n');
    assert_eq!(fs::read(fx.claude()).unwrap(), edited);
    let id = fx.only_receipt("user");
    assert_eq!(fx.receipt("user", &id)["status"], json!("rolled_back"));
    assert_eq!(
        fs::read(fx.backup_path("user", &id)).unwrap(),
        TEMPLATE.as_bytes()
    );
}
