//! SPEC-20261210-v3-no-manifest (card C-950): the recovery route for a v3 project whose
//! `.moai/` carries Go markers but whose `manifest.json` is missing or unreadable. The
//! preview offers the whole-folder backup and a fresh `.moai/` (AC-1, REQ-1, REQ-3), the
//! update reaches `all_unchanged` after the apply (AC-2, REQ-4), the revert brings the
//! original folder back byte for byte (AC-3, REQ-5), the guidance sentence names the route
//! where the dead end answered (AC-4, REQ-6), and the fail-closed holds keep refusing on the
//! route too (AC-5, REQ-2). Every case builds a temporary project with a temporary HOME; the
//! real checkout is never read.

#![cfg(unix)]

mod common;
use common::CleanEnv;
use moai_cli::launcher_init::STATE_STOP;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;
const REF: &str = "test:c950";
const PLACEHOLDER: &str = "<permission-reference>";
const CONFIRM_PLACEHOLDER: &str = "<warning-confirmation>";

/// The reason of the route's `.moai/` item (AC-1).
const ROUTE_REASON: &str = "no usable manifest: nothing is proven file by file, so the whole \
     .moai/ moves to the Go backup and a fresh .moai/ holds the user-data folders copied from it";

/// The guidance sentence the preview shows where the dead end answered (AC-4).
const ROUTE_GUIDANCE: &str = "no usable Go manifest at .moai/manifest.json: the plan moves the \
     whole .moai/ folder to the Go backup and a fresh .moai/ holds the user-data folders copied \
     from it; the revert brings the original folder back byte for byte";

/// The dead end itself, kept for the cases the route cannot open on.
const DEAD_END: &str =
    "no usable Go manifest at .moai/manifest.json: nothing is proven tool-made, so nothing moves";

struct Fx {
    _tmp: TempDir,
    home: PathBuf,
    root: PathBuf,
}

impl Fx {
    fn new() -> Fx {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, root) = (base.join("home"), base.join("project"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&root).unwrap();
        Fx {
            _tmp: tmp,
            home,
            root,
        }
    }

    fn p(&self) -> &str {
        self.root.to_str().unwrap()
    }

    fn write(&self, rel: &str, body: &str) {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.root.join(rel)).unwrap()
    }

    fn run(&self, args: &[&str], stdin: &[u8]) -> Value {
        let mut child = Command::new(EXE)
            .args(args)
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        match pipe.write_all(stdin) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
            Err(e) => panic!("stdin write failed: {e}"),
        }
        drop(pipe);
        let out = child.wait_with_output().unwrap();
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "{args:?}: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    }

    fn call(&self, args: &[&str], stdin: &[u8]) -> Value {
        let v = self.run(args, stdin);
        assert_eq!(v["ok"], json!(true), "{args:?}: {v}");
        v["result"].clone()
    }

    /// Every file and link under the project and HOME; never followed, never written.
    fn tree(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![self.root.clone(), self.home.clone()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                let m = fs::symlink_metadata(&p).unwrap();
                if m.file_type().is_symlink() {
                    out.push((
                        p.clone(),
                        fs::read_link(&p)
                            .unwrap()
                            .into_os_string()
                            .into_encoded_bytes(),
                    ));
                } else if m.is_dir() {
                    stack.push(p);
                } else {
                    out.push((p.clone(), fs::read(&p).unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    /// `go-state-plan`, with the whole tree compared before and after.
    fn go_plan(&self) -> Value {
        let before = self.tree();
        let v = self.call(&["go-state-plan", self.p()], b"");
        assert_eq!(before, self.tree(), "a preview writes nothing");
        v
    }

    /// `project-update-plan`, with the whole tree compared before and after.
    fn update_plan(&self) -> Value {
        let before = self.tree();
        let plan = self.call(&["project-update-plan", self.p()], b"");
        assert_eq!(before, self.tree(), "project-update-plan wrote something");
        plan
    }

    /// The detected facts through `project-plan`: the digest and the bytes `project-apply`
    /// reads.
    fn profile_plan(&self, extra: Value) -> (String, Vec<u8>) {
        let detect = self.call(&["project-detect", self.p()], b"");
        let mut profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
            "tools": ["Rust"], "development_methods": ["TDD"],
            "hosts": ["claude", "codex", "omp"],
            "detected": detect["detected"],
        });
        for (k, v) in extra.as_object().unwrap() {
            profile[k] = v.clone();
        }
        let plan = self.call(
            &["project-plan", self.p()],
            &serde_json::to_vec(&profile).unwrap(),
        );
        let digest = plan["plan_digest"].as_str().unwrap().to_string();
        (digest, serde_json::to_vec(&plan).unwrap())
    }

    /// The `project-apply` words for the plan with this digest.
    fn profile_apply<'a>(&'a self, digest: &'a str) -> [&'a str; 6] {
        [
            "project-apply",
            self.p(),
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ]
    }

    /// A profile written the way PROJECT writes it.
    fn with_profile(&self, github_issues: bool) {
        let extra = if github_issues {
            json!({"github_issues": true})
        } else {
            json!({})
        };
        let (digest, plan) = self.profile_plan(extra);
        self.call(&self.profile_apply(&digest), &plan);
    }

    /// Runs one printed step command: `moai` is this binary and the placeholder is a
    /// permission reference; the printed stdin goes on stdin as it is.
    fn apply_step(&self, step: &Value) -> Value {
        let argv: Vec<String> = step["apply"]["argv"]
            .as_array()
            .unwrap_or_else(|| panic!("a ready step prints its command: {step}"))
            .iter()
            .map(|w| w.as_str().unwrap().to_string())
            .collect();
        assert_eq!(argv[0], "moai", "{argv:?}");
        let wants_token = step["preview"]["needs_confirmation"] == json!(true);
        let expected: Vec<&str> = if wants_token {
            vec![CONFIRM_PLACEHOLDER, PLACEHOLDER]
        } else {
            vec![PLACEHOLDER]
        };
        assert_eq!(
            argv.iter()
                .filter(|w| w.contains('<'))
                .map(String::as_str)
                .collect::<Vec<_>>(),
            expected,
            "placeholders of the printed command: {argv:?}"
        );
        let token = step["preview"]["confirm_token"]
            .as_str()
            .unwrap_or_default();
        let args: Vec<&str> = argv[1..]
            .iter()
            .map(|w| match w.as_str() {
                PLACEHOLDER => REF,
                CONFIRM_PLACEHOLDER => token,
                other => other,
            })
            .collect();
        let stdin = match &step["apply"]["stdin"] {
            Value::Null => Vec::new(),
            v => serde_json::to_vec(v).unwrap(),
        };
        self.run(&args, &stdin)
    }

    /// Applies every `ready` step the preview prints, as the UPDATE flow does.
    fn apply_ready(&self) {
        for s in steps(&self.update_plan())
            .into_iter()
            .filter(|s| s["state"] == "ready")
        {
            assert_eq!(self.apply_step(s)["ok"], json!(true), "{s}");
        }
    }
}

/// The card criterion 1 fixture: a v3 project by the Go markers alone — `config/config.yaml`,
/// `config/sections/system.yaml` with a `moai:` version block, and the user-data folders —
/// with no `manifest.json`.
fn route_fixture() -> Fx {
    let fx = Fx::new();
    fx.write(".moai/config/config.yaml", "user: {}\n");
    fx.write(
        ".moai/config/sections/system.yaml",
        "moai:\n  version: v3.2.1\n",
    );
    fx.write(".moai/specs/a.md", "# spec\n");
    fx.write(".moai/memory/b.md", "memory\n");
    fx
}

fn sha(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// A digest of one folder's bytes: every file and link under it, by relative path, sorted.
/// AC-3 compares the `.moai/` taken before the apply with the one the revert brought back.
fn folder_digest(root: &Path) -> String {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            let m = fs::symlink_metadata(&p).unwrap();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            if m.file_type().is_symlink() {
                out.push((
                    rel,
                    fs::read_link(&p)
                        .unwrap()
                        .into_os_string()
                        .into_encoded_bytes(),
                ));
            } else if m.is_dir() {
                stack.push(p);
            } else {
                out.push((rel, fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    let mut hasher = Sha256::new();
    for (rel, bytes) in &out {
        hasher.update(rel.as_bytes());
        hasher.update([0]);
        hasher.update(bytes);
    }
    format!("sha256:{:x}", hasher.finalize())
}

fn action<'a>(plan: &'a Value, rel: &str) -> (&'a str, &'a str) {
    let item = plan["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["path"] == rel)
        .unwrap_or_else(|| panic!("{rel} not in plan: {plan}"));
    (
        item["action"].as_str().unwrap(),
        item["reason"].as_str().unwrap(),
    )
}

fn has_warning(plan: &Value, needle: &str) -> bool {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w.as_str().unwrap().contains(needle))
}

fn go_apply(fx: &Fx, digest: &str) -> Value {
    fx.call(
        &[
            "go-state-apply",
            fx.p(),
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ],
        b"",
    )
}

fn revert_plan_of(fx: &Fx, backup: &str) -> Value {
    fx.call(&["go-state-revert-plan", fx.p(), "--backup", backup], b"")
}

fn go_revert(fx: &Fx, backup: &str, digest: &str) -> Value {
    fx.call(
        &[
            "go-state-revert",
            fx.p(),
            "--backup",
            backup,
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ],
        b"",
    )
}

/// The go-state receipt of one backup, wherever the revert left it (inside the fresh `.moai/`
/// before the revert, inside the aside folder after it).
fn receipt_of(fx: &Fx, backup: &str) -> (PathBuf, Value) {
    let mut stack = vec![fx.root.clone()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            let m = fs::symlink_metadata(&p).unwrap();
            if m.is_dir() {
                stack.push(p);
            } else if p.file_name().unwrap().to_str() == Some("go-state-receipt.json")
                && p.parent()
                    .and_then(|d| d.file_name())
                    .and_then(|n| n.to_str())
                    == Some(backup)
            {
                return (
                    p.clone(),
                    serde_json::from_slice(&fs::read(&p).unwrap()).unwrap(),
                );
            }
        }
    }
    panic!("no go-state receipt for {backup}");
}

/// The folder a revert set this generation's `.moai/` aside as.
fn rust_aside(fx: &Fx) -> PathBuf {
    let mut found: Vec<PathBuf> = fs::read_dir(&fx.root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".moai.rust-")
        })
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found.pop().unwrap()
}

fn phase<'a>(plan: &'a Value, name: &str) -> &'a Value {
    plan["phases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["phase"] == name)
        .unwrap_or_else(|| panic!("no phase {name}: {plan}"))
}

fn step<'a>(plan: &'a Value, name: &str) -> &'a Value {
    plan["phases"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["steps"].as_array().into_iter().flatten())
        .find(|s| s["step"] == name)
        .unwrap_or_else(|| panic!("no step {name}: {plan}"))
}

fn steps(plan: &Value) -> Vec<&Value> {
    plan["phases"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["steps"].as_array().into_iter().flatten())
        .collect()
}

/// SPEC-20261210-v3-no-manifest AC-1 (REQ-1, REQ-3): the preview offers the route, and the
/// apply preserves the original `.moai/` whole under the Go backup name, makes a fresh
/// `.moai/` and copies the user-data folders into it by the proven apply's rules, with the
/// same receipt fields.
#[test]
fn ac1_route_preview_and_apply() {
    let fx = route_fixture();
    // A root instruction file without any proof: on this route nothing is proven tool-made,
    // so it stays where it is (plan_root_files, SPEC-20261210-v3-no-manifest).
    fx.write("AGENTS.md", "mine\n");
    let before = folder_digest(&fx.root.join(".moai"));
    let p = fx.go_plan();
    assert_eq!(p["manifest_version"], Value::Null, "{p}");
    assert_eq!(p["go_backup"], json!(".moai-backup"), "{p}");
    assert_eq!(p["layout"], json!("folder_moves"), "{p}");
    assert_eq!(
        p["left_in_backup"],
        json!(["config", "memory", "specs"]),
        "{p}"
    );
    assert_eq!(action(&p, ".moai"), ("move", ROUTE_REASON));
    // Nothing is proven file by file: the plan holds the folder item alone.
    let items = p["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{p}");
    let roots: Vec<&Value> = p["root_files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["path"] == json!("AGENTS.md"))
        .collect();
    assert_eq!(roots.len(), 1, "{p}");
    assert_eq!(roots[0]["action"], json!("leave"), "{p}");
    assert_eq!(
        roots[0]["reason"],
        json!("no usable manifest: nothing is proven tool-made, so it stays"),
        "{p}"
    );
    let copies: Vec<&Value> = p["restores"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["action"] == "copy")
        .collect();
    assert_eq!(copies.len(), 2, "{p}");
    assert!(
        copies
            .iter()
            .any(|r| r["from"] == ".moai-backup/specs/a.md" && r["to"] == ".moai/specs/a.md"),
        "{p}"
    );
    assert!(
        copies
            .iter()
            .any(|r| r["from"] == ".moai-backup/memory/b.md" && r["to"] == ".moai/memory/b.md"),
        "{p}"
    );
    assert!(has_warning(&p, ROUTE_GUIDANCE), "{p}");
    assert!(!has_warning(&p, DEAD_END), "{p}");

    // The same route when the manifest exists but is not usable: not JSON.
    let bad = route_fixture();
    bad.write(".moai/manifest.json", "not json");
    let bp = bad.go_plan();
    assert_eq!(action(&bp, ".moai"), ("move", ROUTE_REASON), "{bp}");
    assert!(has_warning(&bp, ROUTE_GUIDANCE), "{bp}");

    // The apply: one rename, a fresh `.moai/`, the copies, the receipt. `go_apply` returns
    // the receipt itself.
    let r = go_apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(r["state"], json!("committed"), "{r}");
    assert_eq!(r["go_backup"], json!(".moai-backup"), "{r}");
    let stamp = r["backup"].as_str().unwrap().to_string();
    // The original folder is preserved whole under the Go backup name, byte for byte.
    assert_eq!(
        folder_digest(&fx.root.join(".moai-backup")),
        before,
        "{stamp}"
    );
    for (rel, body) in [
        (".moai-backup/config/config.yaml", "user: {}\n"),
        (
            ".moai-backup/config/sections/system.yaml",
            "moai:\n  version: v3.2.1\n",
        ),
        (".moai-backup/specs/a.md", "# spec\n"),
        (".moai-backup/memory/b.md", "memory\n"),
    ] {
        assert_eq!(fx.read(rel), body, "{rel}");
    }
    // A fresh `.moai/` holds the copies of the user-data folders and nothing of Go's.
    assert_eq!(fx.read(".moai/specs/a.md"), "# spec\n");
    assert_eq!(fx.read(".moai/memory/b.md"), "memory\n");
    assert!(!fx.root.join(".moai/config").exists(), "{stamp}");
    assert!(!fx.root.join(".moai/manifest.json").exists());
    let marker: Value =
        serde_json::from_slice(&fs::read(fx.root.join(".moai/moai.json")).unwrap()).unwrap();
    assert_eq!(marker["generation"], json!("moai"), "{marker}");
    assert_eq!(marker["go_backup"], json!(".moai-backup"), "{marker}");
    // The root instruction file without proof stayed where it was.
    assert_eq!(fx.read("AGENTS.md"), "mine\n");
    // The receipt holds the same fields the proven apply writes.
    let receipt: Value = serde_json::from_slice(
        &fs::read(
            fx.root
                .join(".moai/backups")
                .join(&stamp)
                .join("go-state-receipt.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(receipt["state"], json!("committed"), "{receipt}");
    assert_eq!(receipt["go_backup"], json!(".moai-backup"), "{receipt}");
    let folder = &receipt["moves"][0];
    assert_eq!(folder["path"], json!(".moai"), "{receipt}");
    assert_eq!(folder["kind"], json!("folder"), "{receipt}");
    assert_eq!(folder["moved"], json!(true), "{receipt}");
    assert!(
        folder["sha256"].as_str().unwrap().starts_with("sha256:"),
        "{receipt}"
    );
    let restored = receipt["restored"].as_array().unwrap();
    assert_eq!(restored.len(), 2, "{receipt}");
    assert!(
        restored
            .iter()
            .any(|x| x["path"] == ".moai/specs/a.md" && x["sha256"] == json!(sha(b"# spec\n"))),
        "{receipt}"
    );
    assert!(
        restored
            .iter()
            .any(|x| x["path"] == ".moai/memory/b.md" && x["sha256"] == json!(sha(b"memory\n"))),
        "{receipt}"
    );
}

/// SPEC-20261210-v3-no-manifest AC-2 (REQ-4): before the apply the update offers the route
/// (REQ-6); after it the update reaches `all_unchanged`.
#[test]
fn ac2_update_reaches_all_unchanged() {
    let fx = route_fixture();
    let plan = fx.update_plan();
    let go = step(&plan, "go-state");
    assert_eq!(go["state"], json!("needs_decision"), "{go}");
    let argv = go["apply"]["argv"]
        .as_array()
        .unwrap_or_else(|| panic!("the route step prints its command: {go}"));
    assert_eq!(argv[1], json!("go-state-apply"), "{go}");
    assert!(has_warning(&go["preview"], ROUTE_GUIDANCE), "{go}");
    // The apply through the step's own digest, as the UPDATE flow runs it.
    let digest = go["plan_digest"].as_str().unwrap().to_string();
    assert_eq!(go_apply(&fx, &digest)["state"], json!("committed"));
    // Then the install: the profile, then every printed ready command until none is left.
    fx.with_profile(false);
    for _ in 0..4 {
        if !steps(&fx.update_plan())
            .iter()
            .any(|s| s["state"] == "ready")
        {
            break;
        }
        fx.apply_ready();
    }
    let again = fx.update_plan();
    for s in steps(&again) {
        assert!(
            s["state"] == "unchanged" || s["state"] == "skip",
            "{}: {s}",
            s["step"]
        );
    }
    assert_eq!(
        phase(&again, "backup")["state"],
        json!("unchanged"),
        "{again}"
    );
    assert_eq!(again["all_unchanged"], json!(true), "{again}");
}

/// SPEC-20261210-v3-no-manifest AC-3 (REQ-5): the revert plan and its apply bring the
/// original `.moai/` back byte for byte.
#[test]
fn ac3_revert_restores_byte_for_byte() {
    let fx = route_fixture();
    let before = folder_digest(&fx.root.join(".moai"));
    let p = fx.go_plan();
    let v = go_apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["backup"].as_str().unwrap().to_string();
    assert_eq!(
        folder_digest(&fx.root.join(".moai-backup")),
        before,
        "the apply renamed the folder whole"
    );
    let rp = revert_plan_of(&fx, &backup);
    let restore = rp["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "restore")
        .count();
    assert_eq!(restore, 1, "{rp}");
    let v = go_revert(&fx, &backup, rp["plan_digest"].as_str().unwrap());
    assert_eq!(
        v["receipt_state"],
        json!("committed"),
        "the revert plan read the apply's receipt: {v}"
    );
    assert_eq!(
        folder_digest(&fx.root.join(".moai")),
        before,
        "the revert brought the original folder back"
    );
    assert!(!fx.root.join(".moai-backup").exists());
    assert_eq!(fx.read(".moai/config/config.yaml"), "user: {}\n");
    assert_eq!(
        fx.read(".moai/config/sections/system.yaml"),
        "moai:\n  version: v3.2.1\n"
    );
    assert_eq!(fx.read(".moai/specs/a.md"), "# spec\n");
    assert_eq!(fx.read(".moai/memory/b.md"), "memory\n");
    assert!(!fx.root.join(".moai/manifest.json").exists());
    // This generation's `.moai/` was set aside whole, its marker gone, receipt `reverted`.
    let aside = rust_aside(&fx);
    assert!(!aside.join("moai.json").exists());
    let (path, receipt) = receipt_of(&fx, &backup);
    assert!(path.starts_with(&aside), "{path:?}");
    assert_eq!(receipt["state"], json!("reverted"), "{receipt}");
    assert_eq!(receipt["marker"], Value::Null, "{receipt}");
}

/// SPEC-20261210-v3-no-manifest AC-4 (REQ-6): the guidance sentence names the route in the
/// preview, in the update plan and in the launcher's refusal, where the dead end answered.
#[test]
fn ac4_the_guidance_sentence_names_the_route() {
    let fx = route_fixture();
    // The preview: the sentence, not the dead end (pinned in full by ac1).
    let p = fx.go_plan();
    assert!(has_warning(&p, ROUTE_GUIDANCE), "{p}");
    assert!(!has_warning(&p, DEAD_END), "{p}");
    // The update plan offers the route with the same sentence in its preview.
    let plan = fx.update_plan();
    let go = step(&plan, "go-state");
    assert_eq!(go["state"], json!("needs_decision"), "{go}");
    assert!(has_warning(&go["preview"], ROUTE_GUIDANCE), "{go}");
    // The launcher's stop, carried by project-apply: the one line names the preview and the
    // whole-folder route.
    let (digest, plan) = fx.profile_plan(json!({}));
    let v = fx.run(&fx.profile_apply(&digest), &plan);
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(v["error"]["kind"], json!("invalid_input"), "{v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.starts_with(STATE_STOP), "{message}");
    assert!(message.contains("moai go-state-plan"), "{message}");
    assert!(message.contains("whole-folder recovery route"), "{message}");
}

/// SPEC-20261210-v3-no-manifest AC-5 (REQ-2): the fail-closed holds keep refusing on the
/// route — a settings file that names `.moai/` keeps the folder where it is.
#[test]
fn req2_a_settings_reference_keeps_the_folder() {
    let fx = route_fixture();
    fx.write(
        ".claude/settings.json",
        r#"{"statusLine":{"type":"command","command":".moai/status.sh"}}"#,
    );
    let before = fx.tree();
    let p = fx.go_plan();
    let (act, why) = action(&p, ".moai");
    assert_eq!(act, "leave", "{p}");
    assert!(why.starts_with("settings reference .moai/"), "{why}");
    // Nothing can move, so the preview keeps the dead end it always answered.
    assert!(has_warning(&p, DEAD_END), "{p}");
    assert!(!has_warning(&p, ROUTE_GUIDANCE), "{p}");
    // The apply of the held plan writes nothing.
    let v = go_apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["state"], json!("unchanged"), "{v}");
    assert_eq!(fx.tree(), before, "a held route writes nothing");
}

/// SPEC-20261210-v3-no-manifest AC-5 (REQ-2): a git worktree registered under `.moai/`
/// refuses the route the same way, fail-closed.
#[test]
fn req2_a_worktree_under_moai_keeps_the_folder() {
    let id = [
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    let fx = route_fixture();
    let git = |args: &[&str]| {
        let mut all: Vec<&str> = id.to_vec();
        all.extend_from_slice(args);
        common::git::git(&fx.root, &all)
    };
    git(&["init", "-q", "-b", "main"]);
    fx.write("README.md", "r\n");
    git(&["add", "README.md"]);
    git(&["commit", "-q", "-m", "init"]);
    let wt = fx.root.join(".moai/worktrees/a");
    git(&["worktree", "add", "-q", "-b", "a", wt.to_str().unwrap()]);
    let before = fx.tree();
    let p = fx.go_plan();
    let (act, why) = action(&p, ".moai");
    assert_eq!(act, "leave", "{p}");
    assert!(
        why.starts_with("1 git worktree(s) are registered under .moai/"),
        "{why}"
    );
    assert!(has_warning(&p, DEAD_END), "{p}");
    let v = go_apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["state"], json!("unchanged"), "{v}");
    assert_eq!(fx.tree(), before, "a held route writes nothing");
    let list = git(&["worktree", "list", "--porcelain"]);
    assert!(!list.contains("prunable"), "{list}");
}
