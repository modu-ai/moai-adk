//! #2561: Go-generation project state — the read-only preview. The Go manifest
//! (`.moai/manifest.json`) is untrusted input: only a regular, unlinked file it records as
//! `template_managed` whose bytes still hash to its `deployed_hash` is proven tool-made and
//! offered for moving; everything else stays, with a reason. Every case builds a temporary
//! project; the real checkout is never read.

#![cfg(unix)]

mod common;
use common::CleanEnv;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;

fn sha(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

struct Fx {
    _tmp: TempDir,
    root: PathBuf,
    files: serde_json::Map<String, Value>,
}

impl Fx {
    fn new() -> Fx {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap().join("project");
        fs::create_dir_all(&root).unwrap();
        Fx {
            _tmp: tmp,
            root,
            files: serde_json::Map::new(),
        }
    }

    fn write(&self, rel: &str, body: &str) {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    /// A file the Go deployer wrote and recorded.
    fn deployed(&mut self, rel: &str, body: &str) {
        self.write(rel, body);
        self.record(rel, "template_managed", &sha(body.as_bytes()));
    }

    fn record(&mut self, rel: &str, provenance: &str, deployed: &str) {
        self.files.insert(
            rel.into(),
            json!({"provenance": provenance, "template_hash": deployed,
                   "deployed_hash": deployed, "current_hash": deployed}),
        );
    }

    fn manifest(&self) {
        self.write(
            ".moai/manifest.json",
            &json!({"version": "v3.2.1-rc.6", "deployed_at": "2026-11-01T00:00:00Z",
                    "files": self.files})
            .to_string(),
        );
    }

    fn tree(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![self.root.clone()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                let m = fs::symlink_metadata(&p).unwrap();
                if m.is_dir() {
                    stack.push(p);
                } else if m.file_type().is_symlink() {
                    out.push((
                        p.clone(),
                        fs::read_link(&p)
                            .unwrap()
                            .into_os_string()
                            .into_encoded_bytes(),
                    ));
                } else {
                    out.push((p.clone(), fs::read(&p).unwrap()));
                }
            }
        }
        out.sort();
        out
    }
}

fn run(args: &[&str]) -> Output {
    run_env(args, &[])
}

/// [`run`] with extra environment variables for this one command.
fn run_env(args: &[&str], envs: &[(&str, &str)]) -> Output {
    Command::new(EXE)
        .args(args)
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .envs(envs.iter().copied())
        .output()
        .unwrap()
}

fn plan(fx: &Fx) -> Value {
    let before = fx.tree();
    let out = run(&["go-state-plan", fx.root.to_str().unwrap()]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(fx.tree(), before, "a preview writes nothing");
    v["result"].clone()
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

#[test]
fn only_unchanged_template_files_are_offered_for_moving() {
    let mut fx = Fx::new();
    fx.deployed(".moai/config/sections/a.yaml", "a: 1\n");
    fx.deployed(".claude/workflows/w.md", "# w\n");
    fx.deployed(".claude/rules/b.md", "b: 1\n");
    fx.write(".claude/rules/b.md", "b: 2 # edited\n");
    fx.write("AGENTS.md", "mine\n");
    fx.record("AGENTS.md", "user_created", &sha(b"mine\n"));
    fx.write(".claude/rules/u.md", "u: 1\n");
    fx.record(".claude/rules/u.md", "user_modified", &sha(b"u: 1\n"));
    fx.write(".moai/specs/SPEC-1/spec.md", "# spec\n");
    fx.manifest();
    let p = plan(&fx);
    assert_eq!(p["manifest_version"], json!("v3.2.1-rc.6"));
    // Decision 1: `.moai/` moves as one folder; nothing under it moves on its own.
    assert_eq!(
        action(&p, ".moai"),
        (
            "move",
            "the Go .moai/ folder as a whole (decision 1, #2561 comment 6831345102)"
        )
    );
    assert_eq!(
        action(&p, ".moai/config/sections/a.yaml"),
        ("with_folder", "moves with .moai/ as a whole")
    );
    assert_eq!(action(&p, ".claude/workflows/w.md").0, "move");
    // #2936 O2: a file the user changed moves too, with both hashes in the receipt.
    let edited = "edited since the Go deploy; moves with both hashes recorded for the stage-3 \
                  merge (O2)";
    assert_eq!(action(&p, ".claude/rules/b.md"), ("move", edited));
    assert_eq!(action(&p, ".claude/rules/u.md"), ("move", edited));
    assert_eq!(
        action(&p, "AGENTS.md"),
        ("leave", "a root instruction file; see root_files")
    );
    // Not recorded by the Go manifest: never moved, counted under its folder.
    assert_eq!(p["unrecorded"][".moai/specs"], json!(1));
    assert!(p["plan_digest"].as_str().unwrap().starts_with("sha256:"));
}

#[test]
fn links_and_escaping_keys_are_never_moved() {
    let mut fx = Fx::new();
    fs::create_dir_all(fx.root.join("elsewhere")).unwrap();
    fs::write(fx.root.join("elsewhere/h.sh"), "#!/bin/sh\n").unwrap();
    fs::create_dir_all(fx.root.join(".claude")).unwrap();
    symlink(fx.root.join("elsewhere"), fx.root.join(".claude/hooks")).unwrap();
    fx.record(
        ".claude/hooks/h.sh",
        "template_managed",
        &sha(b"#!/bin/sh\n"),
    );
    fx.write(".claude/rules/real.md", "x\n");
    symlink(
        fx.root.join(".claude/rules/real.md"),
        fx.root.join(".claude/rules/link.md"),
    )
    .unwrap();
    fx.record(".claude/rules/link.md", "template_managed", &sha(b"x\n"));
    fx.record(".moai/../escape.txt", "template_managed", &sha(b""));
    fx.record("/etc/passwd", "template_managed", &sha(b""));
    fx.manifest();
    let p = plan(&fx);
    assert_eq!(
        action(&p, ".claude/hooks/h.sh"),
        ("leave", "a path component is a symlink")
    );
    assert_eq!(
        action(&p, ".claude/rules/link.md"),
        ("leave", "a path component is a symlink")
    );
    assert_eq!(
        action(&p, ".moai/../escape.txt"),
        ("leave", "not a plain relative path")
    );
    assert_eq!(
        action(&p, "/etc/passwd"),
        ("leave", "not a plain relative path")
    );
}

#[test]
fn files_settings_still_reference_stay() {
    let mut fx = Fx::new();
    fx.deployed(".claude/hooks/moai/handle-stop.sh", "#!/bin/sh\n");
    fx.deployed(
        ".claude/output-styles/moai/MoAI-Easy.md",
        "---\nname: MoAI-Easy\n---\n",
    );
    fx.deployed(".claude/workflows/free.md", "# free\n");
    fx.write(
        ".claude/settings.json",
        &json!({"hooks": {"Stop": [{"hooks": [{"type": "command",
            "command": "\"$CLAUDE_PROJECT_DIR/.claude/hooks/moai/handle-stop.sh\""}]}]},
            "outputStyle": "MoAI-Easy"})
        .to_string(),
    );
    fx.manifest();
    let p = plan(&fx);
    assert_eq!(
        action(&p, ".claude/hooks/moai/handle-stop.sh"),
        ("leave", "referenced by .claude/settings.json")
    );
    assert_eq!(
        action(&p, ".claude/output-styles/moai/MoAI-Easy.md"),
        ("leave", "referenced by .claude/settings.json")
    );
    assert_eq!(action(&p, ".claude/workflows/free.md").0, "move");
}

/// #2670: the Go generation's `.worktreeinclude` lists `.env` and `.env.*`, so Claude Code
/// copies them into every new worktree. The preview names each such line and changes nothing;
/// a safe list or no file gives no warning.
#[test]
fn a_worktreeinclude_that_copies_secrets_is_reported_and_left_alone() {
    let has = |p: &Value, needle: &str| {
        p["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains(needle))
    };
    let fx = Fx::new();
    fx.write(".env", "PLACEHOLDER=1\n");
    fx.write(
        ".worktreeinclude",
        "# Environment files\n.claude/settings.local.json\n.env\n.env.*\n",
    );
    let p = plan(&fx);
    assert!(
        has(&p, ".worktreeinclude line 3 `.env` copies secret files"),
        "{p}"
    );
    assert!(
        has(&p, ".worktreeinclude line 4 `.env.*` copies secret files"),
        "{p}"
    );
    assert!(!has(&p, "line 2"), "{p}");
    assert_eq!(
        fs::read_to_string(fx.root.join(".worktreeinclude")).unwrap(),
        "# Environment files\n.claude/settings.local.json\n.env\n.env.*\n",
        "never edited"
    );
    let safe = Fx::new();
    safe.write(".worktreeinclude", ".claude/settings.local.json\n.envrc\n");
    assert!(!has(&plan(&safe), ".worktreeinclude"));
    assert!(!has(&plan(&Fx::new()), ".worktreeinclude"));
}

/// #2561: neither a manifest nor any Go marker — nothing is proven tool-made, so nothing
/// moves and the dead-end answer stays (SPEC-20261210-v3-no-manifest leaves this case where
/// it was; only a state with Go markers opens the route).
#[test]
fn without_a_manifest_or_markers_nothing_moves() {
    let fx = Fx::new();
    fx.write(".moai/config/a.yaml", "a\n");
    let p = plan(&fx);
    assert_eq!(p["items"], json!([]), "{p}");
    assert!(
        p["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("no usable Go manifest")),
        "{p}"
    );
}

/// SPEC-20261210-v3-no-manifest REQ-1: a `manifest.json` that is on disk but not usable is
/// still Go state — `go_markers` counts the file itself — so the whole-folder route fires
/// instead of the dead end.
#[test]
fn an_unusable_manifest_offers_the_whole_folder_route() {
    for body in ["not json", r#"{"version":"v3","files":[]}"#] {
        let fx = Fx::new();
        fx.write(".moai/config/a.yaml", "a\n");
        fx.write(".moai/manifest.json", body);
        let p = plan(&fx);
        assert_eq!(
            action(&p, ".moai"),
            (
                "move",
                "no usable manifest: nothing is proven file by file, so the whole .moai/ moves \
                 to the Go backup and a fresh .moai/ holds the user-data folders copied from it"
            ),
            "{body}: {p}"
        );
        assert!(
            p["warnings"].as_array().unwrap().iter().any(|w| w
                .as_str()
                .unwrap()
                .contains("the plan moves the whole .moai/ folder to the Go backup")),
            "{body}: {p}"
        );
    }
}

#[test]
fn a_linked_moai_folder_or_manifest_is_refused() {
    let mut fx = Fx::new();
    fx.deployed(".moai/config/a.yaml", "a\n");
    fx.manifest();
    let real = fx.root.join("real-moai");
    fs::rename(fx.root.join(".moai"), &real).unwrap();
    symlink(&real, fx.root.join(".moai")).unwrap();
    let out = run(&["go-state-plan", fx.root.to_str().unwrap()]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains("symlink"), "{v}");

    // A linked .moai with no manifest in it is refused too, not read as "no manifest".
    let g = Fx::new();
    let real = g.root.join("real-moai");
    fs::create_dir_all(real.join("config")).unwrap();
    symlink(&real, g.root.join(".moai")).unwrap();
    let out = run(&["go-state-plan", g.root.to_str().unwrap()]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    let _ = Path::new("");
}

// ---- stage 2: apply and revert (#2561 AC-2, AC-3, AC-4) ----

const REF: &str = "test-permission-ref";

fn call(args: &[&str]) -> Value {
    call_env(args, &[])
}

fn call_env(args: &[&str], envs: &[(&str, &str)]) -> Value {
    let out = run_env(args, envs);
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{args:?}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// The project tree without the backup areas: AC-3 compares the project as the user sees
/// it; the backup folder, the set-aside `.moai.rust-<UTC>` (#2696) and the receipt stay
/// after a revert as the record of both acts.
fn project_tree(fx: &Fx) -> Vec<(PathBuf, Vec<u8>)> {
    let backups = fx.root.join(".moai-cli/backups");
    fx.tree()
        .into_iter()
        .filter(|(p, _)| !p.starts_with(&backups))
        .filter(|(p, _)| {
            !p.strip_prefix(&fx.root)
                .unwrap()
                .to_string_lossy()
                .starts_with(".moai.rust-")
        })
        .collect()
}

/// The folder a revert set this generation's `.moai/` aside as (#2696).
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

/// The `.moai/backups/<UTC>/` area of an apply that moved the Go folder (#2696).
fn area(fx: &Fx, backup: &str) -> PathBuf {
    fx.root.join(".moai/backups").join(backup)
}

fn movable_fixture() -> Fx {
    let mut fx = Fx::new();
    fx.deployed(".moai/config/sections/a.yaml", "a: 1\n");
    fx.deployed(".claude/workflows/w.md", "# w\n");
    fx.deployed(".moai/config/sections/b.yaml", "b: 1\n");
    fx.write(".moai/config/sections/b.yaml", "b: 2 # edited\n");
    fx.write(".moai/specs/SPEC-1/spec.md", "# spec\n");
    fx.manifest();
    fx
}

fn apply(fx: &Fx, digest: &str) -> Value {
    apply_env(fx, digest, &[])
}

fn apply_env(fx: &Fx, digest: &str, envs: &[(&str, &str)]) -> Value {
    call_env(
        &[
            "go-state-apply",
            fx.root.to_str().unwrap(),
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ],
        envs,
    )
}

fn moves(plan: &Value) -> usize {
    plan["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "move")
        .count()
}

/// #2725 (leader condition 6854854683): a `.moai/` that also holds the Rust marker is
/// `mixed` — the preview moves nothing, restores nothing and says why; the apply then has
/// nothing to move either.
#[test]
fn a_mixed_moai_folder_moves_nothing_and_says_why() {
    let fx = movable_fixture();
    assert!(moves(&plan(&fx)) > 0, "the fixture alone is movable");
    fx.write(
        ".moai/moai-cli.json",
        r#"{"schema_version":1,"generation":"moai-cli"}"#,
    );
    let p = plan(&fx);
    assert_eq!(moves(&p), 0, "{p}");
    assert_eq!(p["restores"], json!([]), "{p}");
    let warnings = p["warnings"].to_string();
    assert!(warnings.contains("state_root is `mixed`"), "{warnings}");
    assert!(
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["reason"] == "state_root `mixed`: nothing moves (#2725)"),
        "{p}"
    );
    let before = project_tree(&fx);
    apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(project_tree(&fx), before, "nothing moved");
}

/// AUDIT #2776 B1: a stopped migration (`interrupted`) holds the preview the same way — the
/// Go files would otherwise move (2 moves and a SPEC restore on this fixture). #2696: the
/// verdict now comes from a Go backup beside a `.moai` that holds a go-state receipt and no
/// valid marker.
#[test]
fn an_interrupted_migration_moves_nothing_and_says_why() {
    let fx = movable_fixture();
    fx.write(".moai-backup/manifest.json", "{}");
    fx.write(".moai/backups/20261113T000000Z/go-state-receipt.json", "{}");
    let p = plan(&fx);
    assert_eq!(moves(&p), 0, "{p}");
    assert_eq!(p["restores"], json!([]), "{p}");
    assert!(
        p["warnings"]
            .to_string()
            .contains("state_root is `interrupted`"),
        "{p}"
    );
    assert!(
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["reason"] == "state_root `interrupted`: nothing moves (#2725)"),
        "{p}"
    );
    let before = project_tree(&fx);
    apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(project_tree(&fx), before, "nothing moved");
}

#[test]
fn apply_moves_only_the_planned_files_and_needs_the_current_digest() {
    let fx = movable_fixture();
    let before = fx.tree();
    let p = plan(&fx);
    assert_eq!(moves(&p), 2, "{p}");

    // AC-2: without the confirmed digest nothing changes, not even the backup area.
    for wrong in ["", "sha256:0000", "not-a-digest"] {
        let v = apply(&fx, wrong);
        assert_eq!(v["ok"], json!(false), "{wrong}: {v}");
        assert_eq!(v["error"]["kind"], json!("stale_plan"), "{wrong}: {v}");
        assert_eq!(
            fx.tree(),
            before,
            "{wrong}: an unconfirmed apply writes nothing"
        );
    }

    assert_eq!(p["go_backup"], json!(".moai-backup"), "{p}");
    assert_eq!(
        p["left_in_backup"],
        json!(["config", "manifest.json", "specs"]),
        "{p}"
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let r = &v["result"];
    let backup = r["backup"].as_str().unwrap().to_string();
    assert_eq!(r["state"], json!("committed"), "{r}");
    assert_eq!(r["permission_reference"], json!(REF));
    assert_eq!(r["go_backup"], json!(".moai-backup"), "{r}");
    let dir = area(&fx, &backup);
    // The proven `.claude/` file moved into the new `.moai/`'s backup area.
    assert!(!fx.root.join(".claude/workflows/w.md").exists());
    assert_eq!(
        fs::read_to_string(dir.join("go-state/.claude/workflows/w.md")).unwrap(),
        "# w\n"
    );
    // #2696: the whole Go folder is `.moai-backup` now, changed, unrecorded and manifest
    // files included, byte for byte.
    let go = fx.root.join(".moai-backup");
    for (rel, body) in [
        ("config/sections/a.yaml", "a: 1\n"),
        ("config/sections/b.yaml", "b: 2 # edited\n"),
        ("specs/SPEC-1/spec.md", "# spec\n"),
    ] {
        assert_eq!(fs::read_to_string(go.join(rel)).unwrap(), body, "{rel}");
    }
    assert!(go.join("manifest.json").is_file());
    // The new `.moai/` is this generation's: the marker is there and nothing of Go's.
    let marker: Value =
        serde_json::from_slice(&fs::read(fx.root.join(".moai/moai.json")).unwrap()).unwrap();
    assert_eq!(marker["schema_version"], json!(1), "{marker}");
    assert_eq!(marker["generation"], json!("moai"), "{marker}");
    assert_eq!(marker["go_backup"], json!(".moai-backup"), "{marker}");
    // #2871 marker rename: the apply writes the new name only.
    assert!(!fx.root.join(".moai/moai-cli.json").exists());
    assert!(!fx.root.join(".moai/manifest.json").exists());
    assert!(!fx.root.join(".moai/config").exists());
    let receipt: Value =
        serde_json::from_slice(&fs::read(dir.join("go-state-receipt.json")).unwrap()).unwrap();
    assert_eq!(receipt["state"], json!("committed"), "{receipt}");
    assert_eq!(receipt["go_backup"], json!(".moai-backup"), "{receipt}");
    assert_eq!(
        receipt["marker"],
        json!(sha(&fs::read(fx.root.join(".moai/moai.json")).unwrap()))
    );
    let folder = receipt["moves"][0].clone();
    assert_eq!(
        folder["path"],
        json!(".moai"),
        "the folder moves first: {receipt}"
    );
    assert_eq!(folder["kind"], json!("folder"), "{receipt}");
    assert_eq!(folder["moved"], json!(true));
    assert!(folder["sha256"].as_str().unwrap().starts_with("sha256:"));
    assert_eq!(receipt["plan_digest"], p["plan_digest"]);

    // AC-2: the preview after the apply offers nothing more (the folder is `rust` now), and
    // a second apply is a no-op that creates no new backup folder.
    let again = plan(&fx);
    assert_eq!(moves(&again), 0, "{again}");
    assert!(
        again["warnings"]
            .to_string()
            .contains("state_root is `rust`"),
        "{again}"
    );
    let after = fx.tree();
    let v = apply(&fx, again["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["result"]["state"], json!("unchanged"), "{v}");
    assert_eq!(fx.tree(), after);
}

#[test]
fn a_file_changed_after_the_preview_stops_the_apply() {
    let fx = movable_fixture();
    let p = plan(&fx);
    fx.write(".claude/workflows/w.md", "# w, edited after the preview\n");
    let before = fx.tree();
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(v["error"]["kind"], json!("stale_plan"), "{v}");
    assert_eq!(fx.tree(), before);
}

/// A linked earlier root keeps the Go folder in place (its state cannot move into the new
/// `.moai/`), and the stage-2 backup area under it is refused as a link.
#[test]
fn a_linked_backup_area_is_refused() {
    let fx = movable_fixture();
    let elsewhere = fx.root.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, fx.root.join(".moai-cli")).unwrap();
    let p = plan(&fx);
    let before = fx.tree();
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains("symlink"), "{v}");
    assert_eq!(fx.tree(), before);
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
}

/// Step 2 fails right after the rename (debug-build fault seam): the rename is undone at
/// once, no `.moai-backup` and no new `.moai/` are left, and the project is exactly as before.
#[test]
fn a_failure_right_after_the_rename_puts_the_go_folder_back() {
    let fx = movable_fixture();
    let before = fx.tree();
    let p = plan(&fx);
    let out = Command::new(EXE)
        .args([
            "go-state-apply",
            fx.root.to_str().unwrap(),
            "--plan-digest",
            p["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            REF,
        ])
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .env("MOAI_TEST_FAULT", "go_state_after_rename")
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(
        v.to_string().contains("the Go folder was renamed back"),
        "{v}"
    );
    assert_eq!(fx.tree(), before);
    assert!(!fx.root.join(".moai-backup").exists());
    assert!(fx.root.join(".moai/manifest.json").is_file());
}

fn revert_plan(fx: &Fx, backup: &str) -> Value {
    call(&[
        "go-state-revert-plan",
        fx.root.to_str().unwrap(),
        "--backup",
        backup,
    ])
}

fn revert(fx: &Fx, backup: &str, digest: &str) -> Value {
    revert_env(fx, backup, digest, &[])
}

fn revert_env(fx: &Fx, backup: &str, digest: &str, envs: &[(&str, &str)]) -> Value {
    call_env(
        &[
            "go-state-revert",
            fx.root.to_str().unwrap(),
            "--backup",
            backup,
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ],
        envs,
    )
}

#[test]
fn revert_restores_the_project_tree() {
    let fx = movable_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    assert_ne!(project_tree(&fx), before);

    let rp = revert_plan(&fx, &backup);
    assert_eq!(rp["ok"], json!(true), "{rp}");
    let rp = &rp["result"];
    let restore = rp["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "restore")
        .count();
    assert_eq!(restore, 2, "{rp}");

    let wrong = revert(&fx, &backup, "sha256:0000");
    assert_eq!(wrong["ok"], json!(false), "{wrong}");

    let v = revert(&fx, &backup, rp["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    // AC-3: the project tree outside the backup areas is what it was before the apply: the
    // Go folder is `.moai` again and no `.moai-backup` is left.
    assert_eq!(project_tree(&fx), before);
    assert!(!fx.root.join(".moai-backup").exists());
    // This generation's `.moai/` was set aside whole, marker removed, receipt `reverted`.
    let aside = rust_aside(&fx);
    assert!(!aside.join("moai.json").exists());
    assert!(!aside.join("moai-cli.json").exists());
    let (path, receipt) = receipt_of(&fx, &backup);
    assert!(path.starts_with(&aside), "{path:?}");
    assert_eq!(receipt["state"], json!("reverted"), "{receipt}");
    assert_eq!(receipt["marker"], Value::Null, "{receipt}");
    assert!(receipt["rust_aside"]
        .as_str()
        .is_some_and(|a| aside.ends_with(a)));
}

#[test]
fn revert_never_overwrites_a_file_that_came_back() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    fx.write(".claude/workflows/w.md", "# new, written after the apply\n");
    let rp = revert_plan(&fx, &backup);
    let rp = &rp["result"];
    let item = rp["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["path"] == ".claude/workflows/w.md")
        .unwrap()
        .clone();
    assert_eq!(item["action"], json!("conflict"), "{rp}");
    let before = fx.tree();
    let v = revert(&fx, &backup, rp["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(fx.tree(), before, "a refused revert writes nothing");
}

#[test]
fn revert_refuses_a_backup_name_that_is_not_a_stamp() {
    let fx = movable_fixture();
    for bad in ["../x", "20261112T000000Z/..", "", "x"] {
        let v = revert_plan(&fx, bad);
        assert_eq!(v["ok"], json!(false), "{bad}: {v}");
    }
    // A name that climbs out of the backup area must be refused for its shape, even when a
    // well-formed receipt is waiting at the place it points to.
    let escape = "../../evil";
    let receipt = json!({"schema_version": 1, "project": fx.root.to_str().unwrap(),
        "backup": escape, "plan_digest": "sha256:x", "permission_reference": "r",
        "state": "committed", "moves": []});
    fx.write("evil/go-state-receipt.json", &receipt.to_string());
    let v = revert_plan(&fx, escape);
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains("invalid backup name"), "{v}");
}

#[test]
fn a_changed_backup_copy_refuses_the_revert() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    fx.write(
        &format!(".moai/backups/{backup}/go-state/.claude/workflows/w.md"),
        "# tampered\n",
    );
    let rp = revert_plan(&fx, &backup);
    let rp = &rp["result"];
    let item = rp["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["path"] == ".claude/workflows/w.md")
        .unwrap()
        .clone();
    assert_eq!(item["action"], json!("missing"), "{rp}");
    let before = fx.tree();
    let v = revert(&fx, &backup, rp["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(fx.tree(), before);
}

/// A failure midway leaves a `pending` receipt that names what already moved, `state_root`
/// says `interrupted` (so nothing else moves), and the revert brings exactly that back.
#[test]
fn a_failure_midway_leaves_a_pending_receipt_the_revert_can_use() {
    use std::os::unix::fs::PermissionsExt;
    let fx = movable_fixture();
    fx.write(".moai-cli/index/a.json", "{}");
    fx.write(".moai-cli/project.yaml", "schema_version: 2\n");
    let before = project_tree(&fx);
    let p = plan(&fx);
    // Step 4 moves `.moai-cli/index` first; a locked `.moai-cli` cannot lose an entry.
    let locked = fx.root.join(".moai-cli");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains(".moai-cli/index"), "{v}");
    let backups = fx.root.join(".moai/backups");
    // The `.gitignore` that keeps the backup area out of git sits beside the stamp folders.
    let mut stamps: Vec<String> = fs::read_dir(&backups)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n != ".gitignore")
        .collect();
    assert_eq!(stamps.len(), 1);
    let backup = stamps.pop().unwrap();
    let (_, receipt) = receipt_of(&fx, &backup);
    assert_eq!(receipt["state"], json!("pending"), "{receipt}");
    let moved: Vec<(&str, bool)> = receipt["moves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["path"].as_str().unwrap(), m["moved"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        moved,
        vec![
            (".moai", true),
            (".claude/workflows/w.md", true),
            (".moai-cli/index", false),
            (".moai-cli/project.yaml", false),
        ]
    );
    assert!(!fx.root.join(".moai/moai.json").exists(), "no marker");
    assert!(!fx.root.join(".moai/moai-cli.json").exists(), "no marker");
    // Stopped midway: every further preview holds.
    let again = plan(&fx);
    assert_eq!(moves(&again), 0, "{again}");
    assert!(
        again["warnings"]
            .to_string()
            .contains("state_root is `interrupted`"),
        "{again}"
    );

    let rp = revert_plan(&fx, &backup);
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
}

#[test]
fn an_empty_permission_reference_writes_nothing() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let before = fx.tree();
    let v = call(&[
        "go-state-apply",
        fx.root.to_str().unwrap(),
        "--plan-digest",
        p["plan_digest"].as_str().unwrap(),
        "--permission-reference",
        " ",
    ]);
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(fx.tree(), before);

    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let rp = revert_plan(&fx, &backup);
    let before = fx.tree();
    let v = call(&[
        "go-state-revert",
        fx.root.to_str().unwrap(),
        "--backup",
        &backup,
        "--plan-digest",
        rp["result"]["plan_digest"].as_str().unwrap(),
        "--permission-reference",
        "",
    ]);
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(fx.tree(), before);
}

#[test]
fn a_reverted_apply_is_not_reverted_twice() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let rp = revert_plan(&fx, &backup);
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let rp = revert_plan(&fx, &backup);
    assert_eq!(rp["result"]["receipt_state"], json!("reverted"), "{rp}");
    let before = fx.tree();
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains("already reverted"), "{v}");
    assert_eq!(fx.tree(), before);
}

/// The receipt is not its own authority: a receipt edited after the apply (or planted)
/// must not steer a revert outside what an apply can have moved.
#[test]
fn a_receipt_that_points_elsewhere_is_refused() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let dir = area(&fx, &backup);
    let receipt_path = dir.join("go-state-receipt.json");
    let original: Value = serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    assert_eq!(
        original["moves"][1]["path"],
        json!(".claude/workflows/w.md")
    );
    // A copy staged where a forged path would restore from, with the recorded hash.
    let staged = dir.join("go-state/src/evil.rs");
    fs::create_dir_all(staged.parent().unwrap()).unwrap();
    fs::write(&staged, "evil\n").unwrap();
    type Forge = fn(&mut Value);
    let cases: Vec<(&str, Forge)> = vec![
        ("another project", |r: &mut Value| {
            r["project"] = json!("/elsewhere")
        }),
        ("a path that climbs", |r: &mut Value| {
            r["moves"][1]["path"] = json!(".claude/../src/evil.rs")
        }),
        ("a path outside .moai/ and .claude/", |r: &mut Value| {
            r["moves"][1]["path"] = json!("src/evil.rs");
            r["moves"][1]["sha256"] = json!(sha(b"evil\n"));
        }),
        ("a state entry this build never moves", |r: &mut Value| {
            r["moves"][1]["path"] = json!(".moai-cli/worktrees");
            r["moves"][1]["kind"] = json!("state");
        }),
        ("a state entry outside the earlier root", |r: &mut Value| {
            r["moves"][1]["path"] = json!("src/evil.rs");
            r["moves"][1]["kind"] = json!("state");
        }),
        (
            "no Go backup name (the stage-2 layout found under .moai)",
            |r: &mut Value| {
                r.as_object_mut().unwrap().remove("go_backup");
            },
        ),
        ("a Go backup name that is not one", |r: &mut Value| {
            r["go_backup"] = json!(".moai-backups");
        }),
        ("an aside name that is not one", |r: &mut Value| {
            r["rust_aside"] = json!("src");
        }),
        ("a root-file copy elsewhere", |r: &mut Value| {
            r["copied"] = json!([{"path": "src/evil.rs", "sha256": sha(b"evil\n")}]);
        }),
    ];
    for (name, edit) in cases {
        let mut forged = original.clone();
        edit(&mut forged);
        fs::write(&receipt_path, forged.to_string()).unwrap();
        let rp = revert_plan(&fx, &backup);
        assert_eq!(rp["ok"], json!(false), "{name}: {rp}");
        assert!(!fx.root.join("src/evil.rs").exists(), "{name}");
    }
}

/// AUDIT #2584 B1, revised by #2936 O3 (user decision 6877929684): the Go
/// `.claude/settings.json` moves into the backup only with the Go folder (the install step
/// writes new settings); `.claude/settings.local.json` always stays in place byte for byte,
/// with a copy in the backup, so its deny rules keep working. A file either settings file
/// names stays.
#[test]
fn the_go_settings_move_and_the_local_settings_stay() {
    let mut fx = Fx::new();
    let shared = json!({"permissions": {"deny": ["Bash(rm -rf:*)", "Read(./.env)"]},
        "hooks": {"PreToolUse": [{"hooks": [{"type": "command",
            "command": "\"$CLAUDE_PROJECT_DIR/.claude/hooks/moai/handle-pre-tool.sh\""}]}]}})
    .to_string();
    fx.deployed(".claude/settings.json", &shared);
    let local = json!({"statusLine": {"type": "command",
        "command": "\"$CLAUDE_PROJECT_DIR/.claude/hooks/moai/status.sh\""}})
    .to_string();
    fx.deployed(".claude/settings.local.json", &local);
    fx.deployed(".claude/hooks/moai/handle-pre-tool.sh", "#!/bin/sh\n");
    fx.deployed(".claude/hooks/moai/status.sh", "#!/bin/sh\necho s\n");
    fx.deployed(".claude/workflows/free.md", "# free\n");
    fx.manifest();
    let p = plan(&fx);
    assert_eq!(action(&p, ".claude/settings.json").0, "move", "{p}");
    assert_eq!(action(&p, ".claude/settings.local.json").0, "leave", "{p}");
    assert_eq!(
        action(&p, ".claude/hooks/moai/status.sh"),
        ("leave", "referenced by .claude/settings.local.json")
    );
    // #2936 S-CYCLE (leader decision 6886519352): the script only the moving settings run is
    // no longer held by them. Before, it stayed because of settings that moved away.
    assert_eq!(
        action(&p, ".claude/hooks/moai/handle-pre-tool.sh").0,
        "move",
        "{p}"
    );
    assert_eq!(
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["path"] == ".claude/hooks/moai/handle-pre-tool.sh")
            .unwrap()["freed_by"],
        json!(".claude/settings.json"),
        "{p}"
    );
    assert_eq!(action(&p, ".claude/workflows/free.md").0, "move");
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let dir = area(&fx, v["result"]["backup"].as_str().unwrap());
    assert!(!fx.root.join(".claude/settings.json").exists());
    assert!(!fx
        .root
        .join(".claude/hooks/moai/handle-pre-tool.sh")
        .exists());
    assert!(dir
        .join("go-state/.claude/hooks/moai/handle-pre-tool.sh")
        .is_file());
    assert_eq!(
        fs::read_to_string(dir.join("go-state/.claude/settings.json")).unwrap(),
        shared
    );
    assert_eq!(
        fs::read_to_string(fx.root.join(".claude/settings.local.json")).unwrap(),
        local,
        "the local deny rules are still in place after the apply"
    );
    assert_eq!(
        fs::read_to_string(dir.join("root-files/.claude/settings.local.json")).unwrap(),
        local
    );
    assert!(fx.root.join(".claude/hooks/moai/status.sh").is_file());
}

// ---- #2936 S-CYCLE: settings that hold what they would take with them ----

const HELD_BY_SHARED: &str = "referenced by .claude/settings.json";
const FOLDER_HELD: &str =
    "settings reference .moai/; the folder stays until they are cleaned (#2581)";

/// A Go project whose `.claude/settings.json` runs one script, names a script under `.moai/` and
/// carries a deny rule. `record` is the provenance the Go manifest gives the settings (`None`:
/// the file is there but not recorded).
fn cycle_fx(record: Option<&str>) -> Fx {
    let mut fx = Fx::new();
    fx.deployed(".moai/config/sections/a.yaml", "a: 1\n");
    fx.deployed(".moai/status_line.sh", "#!/bin/sh\n");
    fx.deployed(
        ".claude/hooks/moai/handle-stop.sh",
        "#!/bin/sh\necho stop\n",
    );
    fx.deployed(".claude/workflows/free.md", "# free\n");
    let text = json!({
        "hooks": {"Stop": [{"hooks": [{"type": "command",
            "command": "\"$CLAUDE_PROJECT_DIR/.claude/hooks/moai/handle-stop.sh\""}]}]},
        "permissions": {"deny": ["Read(./.env)"]},
        "statusLine": {"type": "command",
            "command": "\"$CLAUDE_PROJECT_DIR/.moai/status_line.sh\""},
    })
    .to_string();
    fx.write(".claude/settings.json", &text);
    if let Some(provenance) = record {
        fx.record(".claude/settings.json", provenance, &sha(text.as_bytes()));
    }
    fx.manifest();
    fx
}

/// AC 1: Go settings the manifest proves are not a reason to keep the Go folder: they move
/// with it, and so does the script only they ran. Apply and revert round-trip the tree.
#[test]
fn a_proven_go_settings_no_longer_holds_the_moai_folder() {
    let fx = cycle_fx(Some("template_managed"));
    let before = project_tree(&fx);
    let p = plan(&fx);
    assert_eq!(action(&p, ".moai").0, "move", "{p}");
    assert_eq!(action(&p, ".claude/settings.json").0, "move", "{p}");
    assert_eq!(
        action(&p, ".claude/hooks/moai/handle-stop.sh").0,
        "move",
        "{p}"
    );
    assert_eq!(p["layout"], json!("folder_moves"), "{p}");
    let sm = &p["settings_move"];
    assert_eq!(sm["layout"], json!("folder_moves"), "{sm}");
    assert_eq!(sm["folder_freed"], json!(true), "{sm}");
    assert_eq!(sm["still_holding"], json!([]), "{sm}");
    assert_eq!(
        sm["freed"],
        json!([".claude/hooks/moai/handle-stop.sh"]),
        "{sm}"
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    assert!(!fx.root.join(".claude/settings.json").exists());
    assert!(area(&fx, &backup)
        .join("go-state/.claude/settings.json")
        .is_file());
    assert!(fx.root.join(".moai-backup/status_line.sh").is_file());
    let rp = revert_plan(&fx, &backup);
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
}

/// AC 3: settings the manifest does not prove keep holding what they name, the folder
/// included, and the preview offers no settings move. Each miss is its own case: not recorded,
/// recorded as the user's own, recorded with a provenance the rule does not know.
#[test]
fn unproven_settings_keep_holding() {
    for (name, record) in [
        ("not recorded", None),
        ("user_created", Some("user_created")),
        ("another provenance", Some("generated_managed")),
    ] {
        let fx = cycle_fx(record);
        let p = plan(&fx);
        assert_eq!(action(&p, ".moai"), ("leave", FOLDER_HELD), "{name}: {p}");
        assert_eq!(
            action(&p, ".claude/hooks/moai/handle-stop.sh"),
            ("leave", HELD_BY_SHARED),
            "{name}: {p}"
        );
        if record.is_some() {
            assert_eq!(
                action(&p, ".claude/settings.json").0,
                "leave",
                "{name}: {p}"
            );
        }
        assert!(p.get("settings_move").is_none(), "{name}: {p}");
        assert!(!p.to_string().contains("freed_by"), "{name}: {p}");
        // The unrelated workflow still moves one by one.
        assert_eq!(action(&p, ".claude/workflows/free.md").0, "move", "{name}");
    }
}

/// AC 7: the cycle cannot come back. In every shape, a file the shared settings hold stays
/// only while those settings stay, and the folder is held only by settings that stay.
#[test]
fn a_file_is_held_by_settings_only_if_those_settings_stay() {
    let local_holds_folder = |fx: &Fx| {
        fx.write(
            ".claude/settings.local.json",
            &json!({"statusLine": {"type": "command", "command": ".moai/local.sh"}}).to_string(),
        )
    };
    let shapes: Vec<(&str, Fx)> = vec![
        ("proven", cycle_fx(Some("template_managed"))),
        ("proven, edited", cycle_fx(Some("user_modified"))),
        ("proven, local settings hold the folder", {
            let fx = cycle_fx(Some("template_managed"));
            local_holds_folder(&fx);
            fx
        }),
        ("user_created", cycle_fx(Some("user_created"))),
        ("not recorded", cycle_fx(None)),
    ];
    for (name, fx) in shapes {
        let p = plan(&fx);
        let settings_move = p["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["path"] == ".claude/settings.json" && i["action"] == "move");
        for i in p["items"].as_array().unwrap() {
            let reason = i["reason"].as_str().unwrap();
            if reason.starts_with(HELD_BY_SHARED) {
                assert!(
                    !settings_move,
                    "{name}: {} is held by settings that move: {p}",
                    i["path"]
                );
            }
        }
        let folder_reason = action(&p, ".moai").1;
        // A hold by the local settings goes on to name the pick that rewrites them.
        if folder_reason.starts_with(FOLDER_HELD) && settings_move {
            // Only the local settings can hold the folder then, and the preview names them.
            assert_eq!(
                p["settings_move"]["still_holding"],
                json!([".claude/settings.local.json"]),
                "{name}: {p}"
            );
        }
    }
}

/// AC 14: the rule fires only for a `.moai/` the state root calls the Go generation's. Any other
/// verdict moves nothing, the settings included, and offers no settings move.
#[test]
fn a_non_go_state_root_moves_no_settings() {
    for verdict in ["mixed", "interrupted"] {
        let fx = cycle_fx(Some("template_managed"));
        assert_eq!(
            action(&plan(&fx), ".claude/settings.json").0,
            "move",
            "the fixture alone moves the settings"
        );
        match verdict {
            "mixed" => fx.write(
                ".moai/moai-cli.json",
                r#"{"schema_version":1,"generation":"moai-cli"}"#,
            ),
            _ => {
                fx.write(".moai-backup/manifest.json", "{}");
                fx.write(".moai/backups/20261113T000000Z/go-state-receipt.json", "{}");
            }
        }
        let p = plan(&fx);
        assert_eq!(moves(&p), 0, "{verdict}: {p}");
        assert_eq!(
            action(&p, ".claude/settings.json").0,
            "leave",
            "{verdict}: {p}"
        );
        assert!(p.get("settings_move").is_none(), "{verdict}: {p}");
        assert!(!p.to_string().contains("freed_by"), "{verdict}: {p}");
    }
}

/// AC 17: the settings are read up to 16 MiB. A file of exactly that size is planned; one byte
/// more is refused, as it was before this rule.
#[test]
fn a_settings_file_at_the_read_limit() {
    const LIMIT: usize = 16 * 1024 * 1024;
    for (extra, planned) in [(0usize, true), (1, false)] {
        let mut fx = Fx::new();
        fx.deployed(".claude/workflows/w.md", "# w\n");
        let mut text = String::from("{}");
        text.push_str(&" ".repeat(LIMIT + extra - text.len()));
        fx.deployed(".claude/settings.json", &text);
        fx.manifest();
        let out = run(&["go-state-plan", fx.root.to_str().unwrap()]);
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["ok"], json!(planned), "+{extra}: {v}");
        if planned {
            assert_eq!(
                action(&v["result"], ".claude/settings.json").0,
                "move",
                "{v}"
            );
        } else {
            assert!(
                v.to_string()
                    .contains(".claude/settings.json is not a bounded regular file"),
                "{v}"
            );
        }
    }
}

// ---- stage 3a: `.moai/` as one folder (decision 1, #2561 comment 6831345102) ----

/// The receipt of `backup`, wherever its layout keeps it: `.moai/backups/` (#2696), the
/// earlier root's `backups/` (the Go folder stayed), or a set-aside `.moai.rust-<UTC>`.
fn receipt_of(fx: &Fx, backup: &str) -> (PathBuf, Value) {
    let mut bases = vec![fx.root.join(".moai"), fx.root.join(".moai-cli")];
    bases.extend(
        fs::read_dir(&fx.root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.to_string_lossy().contains("/.moai.rust-")),
    );
    let path = bases
        .iter()
        .map(|b| b.join("backups").join(backup).join("go-state-receipt.json"))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("no receipt for {backup}"));
    let v = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    (path, v)
}

/// Decision 2 (fail-closed): while a settings file names a path under `.moai/`, the folder
/// and everything in it stay; `.claude/` files still move one by one, and the receipt
/// has no folder entry (so it reads like a stage-2 receipt, without `kind`).
#[test]
fn settings_that_reference_moai_keep_the_whole_folder() {
    for file in [".claude/settings.json", ".claude/settings.local.json"] {
        let mut fx = movable_fixture();
        let text = json!({"statusLine": {"type": "command",
            "command": "\"$CLAUDE_PROJECT_DIR/.moai/status_line.sh\""}})
        .to_string();
        fx.write(file, &text);
        fx.record(file, "user_created", &sha(text.as_bytes()));
        fx.manifest();
        let p = plan(&fx);
        // The local settings have a pick that rewrites them, and the reason names it; the
        // shared settings have none (SPEC-20261126-go-local-settings-reference).
        let pick = if file.ends_with("settings.local.json") {
            "; `--rewrite-local-references` on go-state-plan and go-state-apply backs up \
             .claude/settings.local.json and points it at the Go backup folder"
        } else {
            ""
        };
        let held = format!("{FOLDER_HELD}{pick}");
        assert_eq!(action(&p, ".moai"), ("leave", held.as_str()), "{file}");
        assert_eq!(
            action(&p, ".moai/config/sections/a.yaml"),
            ("leave", "the .moai/ folder stays (see the .moai item)")
        );
        assert_eq!(moves(&p), 1, "{file}: only the .claude file: {p}");
        let v = apply(&fx, p["plan_digest"].as_str().unwrap());
        assert_eq!(v["ok"], json!(true), "{v}");
        assert!(fx.root.join(".moai/config/sections/a.yaml").is_file());
        let (_, r) = receipt_of(&fx, v["result"]["backup"].as_str().unwrap());
        assert!(!r.to_string().contains("\"kind\""), "{r}");
    }
}

/// A receipt of the #2561 stage-3 layout (an earlier build moved `.moai/` itself to
/// `.moai-cli/backups/<UTC>/go-state/.moai`), made by hand: revert still reads it.
const LEGACY: &str = "20261101T000000Z";

fn legacy_stage3(fx: &Fx, moved: bool, sha256: &str) {
    let dest = fx
        .root
        .join(".moai-cli/backups")
        .join(LEGACY)
        .join("go-state");
    fs::create_dir_all(&dest).unwrap();
    fs::rename(fx.root.join(".moai"), dest.join(".moai")).unwrap();
    fx.write(
        &format!(".moai-cli/backups/{LEGACY}/go-state-receipt.json"),
        &json!({"schema_version": 1, "project": fx.root.to_str().unwrap(),
            "backup": LEGACY, "plan_digest": "sha256:legacy", "permission_reference": "r",
            "state": "committed",
            "moves": [{"path": ".moai", "sha256": sha256, "moved": moved, "kind": "folder"}]})
        .to_string(),
    );
}

fn item_action(rp: &Value, path: &str) -> Value {
    rp["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{rp}"))
        .iter()
        .find(|i| i["path"] == path)
        .unwrap_or_else(|| panic!("{path}: {rp}"))["action"]
        .clone()
}

/// Legacy layout: a live hook recreated `.moai/` after the apply; the revert never merges
/// into it.
#[test]
fn a_moai_folder_that_came_back_refuses_the_revert() {
    let fx = movable_fixture();
    legacy_stage3(&fx, true, "");
    fx.write(".moai/logs/hook.log", "written by a live hook\n");
    let rp = revert_plan(&fx, LEGACY);
    assert_eq!(item_action(&rp, ".moai"), json!("conflict"), "{rp}");
    let before = fx.tree();
    let v = revert(&fx, LEGACY, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains(".moai is conflict"), "{v}");
    assert_eq!(fx.tree(), before);
}

/// Legacy layout: the folder's backup is checked against the tree digest the apply recorded,
/// and a folder move the receipt missed (`moved: false`, no digest) is still brought back.
#[test]
fn a_legacy_folder_backup_is_checked_and_restored() {
    let fx = movable_fixture();
    legacy_stage3(&fx, true, &sha(b"not this tree"));
    let rp = revert_plan(&fx, LEGACY);
    assert_eq!(item_action(&rp, ".moai"), json!("missing"), "{rp}");
    let before = fx.tree();
    let v = revert(&fx, LEGACY, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(fx.tree(), before);

    let fx = movable_fixture();
    let before = project_tree(&fx);
    legacy_stage3(&fx, false, "");
    let rp = revert_plan(&fx, LEGACY);
    assert_eq!(item_action(&rp, ".moai"), json!("restore"), "{rp}");
    let v = revert(&fx, LEGACY, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
}

/// #2696: the Go backup is checked against the tree digest the apply recorded.
#[test]
fn a_changed_folder_backup_refuses_the_revert() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    fx.write(".moai-backup/specs/SPEC-1/spec.md", "# tampered\n");
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai"), json!("missing"), "{rp}");
    let before = fx.tree();
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(fx.tree(), before);
}

/// #2871 marker rename (writers flipped): the revert acts on the marker files that are there.
/// The apply writes `moai.json`; a marker that is byte-for-byte the one the apply recorded
/// goes under either name (an apply of an earlier build wrote `moai-cli.json`), alone or beside
/// the other; the aside folder keeps neither.
#[test]
fn the_revert_removes_each_marker_file_that_is_the_applys_own() {
    // The apply's own file where it is; renamed to the earlier name; and under both names.
    for variant in ["new_only", "old_only", "both"] {
        let fx = movable_fixture();
        let before = project_tree(&fx);
        let p = plan(&fx);
        let v = apply(&fx, p["plan_digest"].as_str().unwrap());
        let backup = v["result"]["backup"].as_str().unwrap().to_string();
        let new = fx.root.join(".moai/moai.json");
        let old = fx.root.join(".moai/moai-cli.json");
        assert!(!old.exists(), "the apply writes the new name only");
        match variant {
            "old_only" => fs::rename(&new, &old).unwrap(),
            "both" => {
                fs::copy(&new, &old).unwrap();
            }
            _ => {}
        }
        let rp = revert_plan(&fx, &backup);
        let item = |path: &str| {
            rp["result"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|i| i["path"] == path)
                .map(|i| i["action"].clone())
        };
        assert_eq!(
            item(".moai/moai.json"),
            Some(json!(if variant == "old_only" {
                "skip"
            } else {
                "remove"
            })),
            "{variant}: {rp}"
        );
        assert_eq!(
            item(".moai/moai-cli.json"),
            (variant != "new_only").then(|| json!("remove")),
            "{variant}: {rp}"
        );
        let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
        assert_eq!(v["ok"], json!(true), "{variant}: {v}");
        assert_eq!(project_tree(&fx), before, "{variant}");
        let aside = rust_aside(&fx);
        assert!(!aside.join("moai-cli.json").exists());
        assert!(!aside.join("moai.json").exists());
        let (_, receipt) = receipt_of(&fx, &backup);
        assert_eq!(receipt["state"], json!("reverted"), "{receipt}");
    }
}

/// A marker file that is not the bytes the apply recorded is a `conflict` at either name: the
/// whole revert is refused before the first write, and nothing is removed.
#[test]
fn a_marker_file_the_apply_did_not_write_refuses_the_revert() {
    // Name by name: a `moai-cli.json` of someone else, beside the apply's own marker; and the
    // apply's own marker edited afterwards.
    for (edited, other) in [("moai-cli.json", true), ("moai.json", false)] {
        let fx = movable_fixture();
        let p = plan(&fx);
        let v = apply(&fx, p["plan_digest"].as_str().unwrap());
        let backup = v["result"]["backup"].as_str().unwrap().to_string();
        let own = fs::read(fx.root.join(".moai/moai.json")).unwrap();
        if other {
            fx.write(
                ".moai/moai-cli.json",
                r#"{"schema_version":1,"generation":"moai-cli"}"#,
            );
        } else {
            let mut changed = own.clone();
            changed.extend_from_slice(b" ");
            fs::write(fx.root.join(".moai/moai.json"), changed).unwrap();
        }
        let rp = revert_plan(&fx, &backup);
        assert_eq!(
            item_action(&rp, &format!(".moai/{edited}")),
            json!("conflict"),
            "{rp}"
        );
        let before = fx.tree();
        let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
        assert_eq!(v["ok"], json!(false), "{edited}: {v}");
        assert!(
            v.to_string()
                .contains(&format!(".moai/{edited} is conflict")),
            "{v}"
        );
        assert_eq!(fx.tree(), before, "{edited}: nothing was removed");
    }
}

/// An apply that stopped after publishing the marker and before recording its digest leaves an
/// empty `marker` in the receipt. The `moai.json` this build writes is then the apply's own and
/// goes; a `moai-cli.json` beside it is not known to be the apply's, so it is a `conflict` (and
/// the revert stops before any removal).
#[test]
fn an_unrecorded_marker_digest_removes_only_the_name_this_build_writes() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let (path, mut r) = receipt_of(&fx, &backup);
    r["marker"] = json!("");
    fs::write(&path, r.to_string()).unwrap();
    let alone = revert_plan(&fx, &backup);
    assert_eq!(
        item_action(&alone, ".moai/moai.json"),
        json!("remove"),
        "{alone}"
    );
    fx.write(
        ".moai/moai-cli.json",
        r#"{"schema_version":1,"generation":"moai-cli"}"#,
    );
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai/moai.json"), json!("remove"), "{rp}");
    assert_eq!(
        item_action(&rp, ".moai/moai-cli.json"),
        json!("conflict"),
        "{rp}"
    );
}

/// Codex review of #3047: with both marker files the apply's own, a revert that stops after the
/// first removal must still finish on the next run. The recorded digest is kept until every
/// marker file is gone, so the file left over is still the apply's own (`remove`), not a
/// `conflict` against an emptied record. The stop is made with the macOS user-immutable flag on
/// `moai.json` (removal fails after the old name is already gone), so this runs on macOS only.
#[cfg(target_os = "macos")]
#[test]
fn a_revert_stopped_after_the_first_marker_removal_finishes_on_the_next_run() {
    let chflags = |flag: &str, path: &Path| {
        let ok = Command::new("chflags")
            .arg(flag)
            .arg(path)
            .status()
            .unwrap()
            .success();
        assert!(ok, "chflags {flag} {}", path.display());
    };
    let fx = movable_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    // The apply writes `moai.json` only; the earlier name is made by copying it.
    let old = fx.root.join(".moai/moai-cli.json");
    let new = fx.root.join(".moai/moai.json");
    fs::copy(&new, &old).unwrap();
    chflags("uchg", &new);
    let rp = revert_plan(&fx, &backup);
    assert_eq!(
        item_action(&rp, ".moai/moai-cli.json"),
        json!("remove"),
        "{rp}"
    );
    assert_eq!(item_action(&rp, ".moai/moai.json"), json!("remove"), "{rp}");
    let stopped = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    chflags("nouchg", &new);
    assert_eq!(stopped["ok"], json!(false), "{stopped}");
    assert!(!old.exists(), "the old name was removed before the stop");
    assert!(new.exists());
    let again = revert_plan(&fx, &backup);
    // The earlier name is only an item while its file is there.
    assert!(
        !again["result"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["path"] == ".moai/moai-cli.json"),
        "{again}"
    );
    assert_eq!(
        item_action(&again, ".moai/moai.json"),
        json!("remove"),
        "{again}"
    );
    let v = revert(
        &fx,
        &backup,
        again["result"]["plan_digest"].as_str().unwrap(),
    );
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
}

/// #2696: the folder was renamed but the receipt write after it did not happen (no digest):
/// the disk decides, and the revert brings it back.
#[test]
fn a_folder_move_the_receipt_missed_is_still_restored() {
    let fx = movable_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let (path, mut r) = receipt_of(&fx, &backup);
    r["moves"][0]["sha256"] = json!("");
    r["state"] = json!("pending");
    fs::write(&path, r.to_string()).unwrap();
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai"), json!("restore"), "{rp}");
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
}

/// #2696: a revert that stopped right after setting `.moai/` aside finishes on the next run
/// (the receipt is found in the aside folder), and never merges into a `.moai` that came
/// back meanwhile.
#[test]
fn a_revert_stopped_after_the_set_aside_finishes_on_the_next_run() {
    let fx = movable_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    // What the revert does up to the set-aside: marker removed, files back, aside recorded.
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai/moai.json"), json!("remove"));
    fs::remove_file(fx.root.join(".moai/moai.json")).unwrap();
    fs::rename(
        area(&fx, &backup).join("go-state/.claude/workflows/w.md"),
        fx.root.join(".claude/workflows/w.md"),
    )
    .unwrap();
    let (path, mut r) = receipt_of(&fx, &backup);
    r["moves"][1]["moved"] = json!(false);
    r.as_object_mut().unwrap().remove("marker");
    r["rust_aside"] = json!(".moai.rust-20261113T190000Z");
    fs::write(&path, r.to_string()).unwrap();
    fs::rename(
        fx.root.join(".moai"),
        fx.root.join(".moai.rust-20261113T190000Z"),
    )
    .unwrap();
    // A receipt found in an aside folder must name that folder.
    let (path, original) = receipt_of(&fx, &backup);
    let mut forged = original.clone();
    forged["rust_aside"] = json!(".moai.rust-20261113T190001Z");
    fs::write(&path, forged.to_string()).unwrap();
    assert_eq!(revert_plan(&fx, &backup)["ok"], json!(false));
    fs::write(&path, original.to_string()).unwrap();
    // Interrupted now: the Go backup is beside a missing `.moai`.
    assert!(plan(&fx)["warnings"]
        .to_string()
        .contains("state_root is `interrupted`"));
    // Something at `.moai` again: never merged.
    fx.write(".moai/logs/hook.log", "written by a live hook\n");
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai"), json!("conflict"), "{rp}");
    assert_eq!(item_action(&rp, ".moai/moai.json"), json!("skip"), "{rp}");
    fs::remove_dir_all(fx.root.join(".moai")).unwrap();
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai"), json!("restore"), "{rp}");
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
    let (path, r) = receipt_of(&fx, &backup);
    assert!(path.starts_with(fx.root.join(".moai.rust-20261113T190000Z")));
    assert_eq!(r["state"], json!("reverted"), "{r}");
}

/// A receipt may only name the folder as `.moai` with kind `folder`, and a file entry is
/// never the folder itself.
#[test]
fn a_receipt_with_a_wrong_kind_is_refused() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let (path, original) = receipt_of(&fx, &backup);
    type Forge = fn(&mut Value);
    let cases: Vec<(&str, Forge)> = vec![
        ("folder kind on a file", |r: &mut Value| {
            r["moves"][1]["kind"] = json!("folder")
        }),
        ("file kind on the folder", |r: &mut Value| {
            r["moves"][0]["kind"] = json!("");
        }),
        ("unknown kind", |r: &mut Value| {
            r["moves"][1]["kind"] = json!("tree")
        }),
        ("a Go backup without a folder move", |r: &mut Value| {
            r["moves"].as_array_mut().unwrap().remove(0);
        }),
    ];
    for (name, edit) in cases {
        let mut forged = original.clone();
        edit(&mut forged);
        fs::write(&path, forged.to_string()).unwrap();
        let rp = revert_plan(&fx, &backup);
        assert_eq!(rp["ok"], json!(false), "{name}: {rp}");
    }
}

// ---- stage 3b: restore the Go SPECs into `.moai/specs` (AC-5) ----

fn restore_action<'a>(plan: &'a Value, from: &str) -> &'a str {
    plan["restores"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["from"] == from)
        .unwrap_or_else(|| panic!("{from} not in restores: {plan}"))["action"]
        .as_str()
        .unwrap()
}

/// AC-5: the SPEC is copied to `.moai/specs` from the Go backup and the original stays in
/// the backup; a SPEC that holds a secret-looking value is not copied; the receipt names
/// each copy with its hash.
#[test]
fn specs_are_restored_from_the_backup_and_secrets_are_not() {
    let fx = movable_fixture();
    fx.write(
        ".moai/specs/SPEC-2/spec.md",
        "api_key: sk-live-0123456789abcdef\n",
    );
    let p = plan(&fx);
    assert_eq!(
        restore_action(&p, ".moai-backup/specs/SPEC-1/spec.md"),
        "copy"
    );
    assert_eq!(
        restore_action(&p, ".moai-backup/specs/SPEC-2/spec.md"),
        "excluded_secret"
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    assert_eq!(
        fs::read_to_string(fx.root.join(".moai/specs/SPEC-1/spec.md")).unwrap(),
        "# spec\n"
    );
    assert!(!fx.root.join(".moai/specs/SPEC-2").exists());
    assert!(fx.root.join(".moai-backup/specs/SPEC-1/spec.md").is_file());
    assert!(fx.root.join(".moai-backup/specs/SPEC-2/spec.md").is_file());
    let (_, r) = receipt_of(&fx, &backup);
    assert_eq!(
        r["restored"],
        json!([{"path": ".moai/specs/SPEC-1/spec.md", "sha256": sha(b"# spec\n")}])
    );
}

/// An existing target is never overwritten: a SPEC already in the earlier root's `specs/`
/// (which moves to `.moai/specs` first) makes the preview say `conflict` and the apply
/// write nothing at all.
#[test]
fn an_existing_restore_target_stops_the_apply() {
    let fx = movable_fixture();
    fx.write(".moai-cli/specs/SPEC-1/spec.md", "# mine, already here\n");
    let p = plan(&fx);
    assert_eq!(
        restore_action(&p, ".moai-backup/specs/SPEC-1/spec.md"),
        "conflict"
    );
    let before = fx.tree();
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains("never overwritten"), "{v}");
    assert_eq!(fx.tree(), before);
}

/// The revert removes an unchanged restored copy and keeps (and reports) a changed one; both
/// are in this generation's `.moai/`, which is set aside whole, so the Go SPECs are untouched.
#[test]
fn revert_removes_only_unchanged_restored_copies() {
    let fx = movable_fixture();
    fx.write(".moai/specs/SPEC-3/spec.md", "# three\n");
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    fx.write(
        ".moai/specs/SPEC-3/spec.md",
        "# three, edited after the apply\n",
    );
    let rp = revert_plan(&fx, &backup);
    assert_eq!(
        item_action(&rp, ".moai/specs/SPEC-1/spec.md"),
        json!("remove_restored")
    );
    assert_eq!(
        item_action(&rp, ".moai/specs/SPEC-3/spec.md"),
        json!("keep_changed")
    );
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let aside = rust_aside(&fx);
    assert!(!aside.join("specs/SPEC-1/spec.md").exists());
    assert_eq!(
        fs::read_to_string(aside.join("specs/SPEC-3/spec.md")).unwrap(),
        "# three, edited after the apply\n"
    );
    assert_eq!(
        fs::read_to_string(fx.root.join(".moai/specs/SPEC-3/spec.md")).unwrap(),
        "# three\n"
    );
    assert!(fx.root.join(".moai/specs/SPEC-1/spec.md").is_file());
}

/// A receipt may only name restored copies under `.moai/specs/`.
#[test]
fn a_receipt_restored_path_elsewhere_is_refused() {
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let (path, mut r) = receipt_of(&fx, &backup);
    for elsewhere in ["src/main.rs", ".moai-cli/specs/SPEC-1/spec.md"] {
        r["restored"][0]["path"] = json!(elsewhere);
        fs::write(&path, r.to_string()).unwrap();
        let rp = revert_plan(&fx, &backup);
        assert_eq!(rp["ok"], json!(false), "{elsewhere}: {rp}");
    }
}

/// #2561 F2 (comment 6856196324): moving `.moai/` also moves every git worktree registered
/// under it, and git then loses them. A worktree there keeps the whole folder in place, with
/// the count in the reason; a worktree elsewhere does not.
#[test]
fn a_worktree_registered_under_moai_keeps_the_whole_folder() {
    let id = [
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    let git = |args: &[&str], fx: &Fx| {
        let mut all: Vec<&str> = id.to_vec();
        all.extend_from_slice(args);
        common::git::git(&fx.root, &all)
    };
    // A checkout whose .moai/ holds nothing registered: the folder still moves.
    let fx = movable_fixture();
    git(&["init", "-q", "-b", "main"], &fx);
    fx.write("README.md", "r\n");
    git(&["add", "README.md"], &fx);
    git(&["commit", "-q", "-m", "init"], &fx);
    let outside = fx.root.join("wt-outside");
    git(
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "o",
            outside.to_str().unwrap(),
        ],
        &fx,
    );
    assert_eq!(action(&plan(&fx), ".moai").0, "move");

    // Two worktrees under .moai/: the folder stays, the reason names the count.
    for (branch, rel) in [
        ("a", ".moai/worktrees/a"),
        ("b", ".moai/worktrees/projects/x/b"),
    ] {
        let wt = fx.root.join(rel);
        git(
            &["worktree", "add", "-q", "-b", branch, wt.to_str().unwrap()],
            &fx,
        );
    }
    let p = plan(&fx);
    let (act, why) = action(&p, ".moai");
    assert_eq!(act, "leave", "{p}");
    assert!(
        why.starts_with("2 git worktree(s) are registered under .moai/"),
        "{why}"
    );
    assert_eq!(
        action(&p, ".moai/config/sections/a.yaml"),
        ("leave", "the .moai/ folder stays (see the .moai item)")
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert!(fx.root.join(".moai/worktrees/a/README.md").is_file());
    let list = git(&["worktree", "list", "--porcelain"], &fx);
    assert!(!list.contains("prunable"), "{list}");
}

/// F2: when the project is a git checkout whose worktree list cannot be read, nobody knows
/// whether a worktree lives under `.moai/`, so the folder stays (fail-closed).
#[test]
fn an_unreadable_worktree_list_keeps_the_whole_folder() {
    let fx = movable_fixture();
    fx.write(".git", "gitdir: /nonexistent/moai-fixture-gitdir\n");
    let p = plan(&fx);
    let (act, why) = action(&p, ".moai");
    assert_eq!(act, "leave", "{p}");
    assert!(why.contains("could not be read"), "{why}");
}

/// #2561 F1 (comment 6856196324): a project's worktrees under `.claude/worktrees/` can hold
/// hundreds of thousands of files (a preview once ran 14 minutes). A folder holding a `.git`
/// entry is skipped unread and counted in a warning; a plain folder is still counted.
#[test]
fn nested_checkouts_are_skipped_and_counted() {
    let fx = movable_fixture();
    for wt in [".claude/worktrees/w1", ".moai/worktrees/w2"] {
        fx.write(&format!("{wt}/.git"), "gitdir: /elsewhere\n");
        fx.write(&format!("{wt}/node_modules/x/index.js"), "x\n");
        fx.write(&format!("{wt}/src/a.rs"), "a\n");
    }
    fx.write(".claude/worktrees/plain/notes.md", "n\n");
    let p = plan(&fx);
    assert_eq!(p["unrecorded"][".claude/worktrees"], json!(1), "{p}");
    assert_eq!(p["unrecorded"][".moai/worktrees"], Value::Null, "{p}");
    let warned: Vec<&str> = p["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w.as_str())
        .filter(|w| w.contains("nested checkout"))
        .collect();
    assert_eq!(warned.len(), 1, "{p}");
    assert!(
        warned[0].starts_with("2 nested checkout(s)"),
        "{}",
        warned[0]
    );
    // Without nested checkouts there is no such warning.
    let clean = movable_fixture();
    assert!(!plan(&clean)["warnings"]
        .to_string()
        .contains("nested checkout"));
}

/// F1: the `unrecorded` count stops after a fixed number of entries and says so; at exactly
/// the limit it does not stop. `.moai/` here holds three entries: `config/`, `manifest.json`
/// and `config/a.yaml`.
#[test]
fn the_unrecorded_count_stops_at_its_entry_limit() {
    let mut fx = Fx::new();
    fx.deployed(".moai/config/a.yaml", "a\n");
    fx.manifest();
    let with_limit = |n: &str| -> Value {
        let out = Command::new(EXE)
            .args(["go-state-plan", fx.root.to_str().unwrap()])
            .clean_env()
            .env("PATH", common::git::path_env())
            .env("LC_ALL", "C")
            .env("MOAI_TEST_UNRECORDED_LIMIT", n)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["ok"], json!(true), "{v}");
        v["result"].clone()
    };
    let stopped = |p: &Value| p["warnings"].to_string().contains("stopped after");
    assert!(
        !stopped(&with_limit("3")),
        "three entries fit a limit of three"
    );
    let p = with_limit("2");
    assert!(stopped(&p), "{p}");
    assert!(
        p["warnings"]
            .to_string()
            .contains("stopped after 2 entries"),
        "{p}"
    );
    assert!(!stopped(&plan(&fx)), "the default limit is far above three");
}

/// #2753 audit F1 (6858965696): a worktree that another repository registered under `.moai/`
/// is not in this project's worktree list, yet moving the folder would cut that repository
/// off from it. Any nested checkout under `.moai/` keeps the whole folder in place.
#[test]
fn a_foreign_worktree_under_moai_keeps_the_whole_folder() {
    let id = [
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    let git = |dir: &Path, args: &[&str]| {
        let mut all: Vec<&str> = id.to_vec();
        all.extend_from_slice(args);
        common::git::git(dir, &all)
    };
    let fx = movable_fixture();
    let other = fx.root.parent().unwrap().join("other-repo");
    fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "-q", "-b", "main"]);
    fs::write(other.join("o.txt"), "o\n").unwrap();
    git(&other, &["add", "o.txt"]);
    git(&other, &["commit", "-q", "-m", "init"]);
    let foreign = fx.root.join(".moai/worktrees/foreign");
    git(
        &other,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "f",
            foreign.to_str().unwrap(),
        ],
    );
    let p = plan(&fx);
    let (act, why) = action(&p, ".moai");
    assert_eq!(act, "leave", "{p}");
    assert!(why.starts_with("1 nested checkout(s)"), "{why}");
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert!(foreign.join("o.txt").is_file());
    let list = git(&other, &["worktree", "list", "--porcelain"]);
    assert!(!list.contains("prunable"), "{list}");
}

/// F1 repair: a `.moai/` too large to check within the entry limit stays (fail-closed).
#[test]
fn a_moai_folder_past_the_entry_limit_stays() {
    let fx = movable_fixture();
    let out = Command::new(EXE)
        .args(["go-state-plan", fx.root.to_str().unwrap()])
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .env("MOAI_TEST_UNRECORDED_LIMIT", "2")
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let (act, why) = action(&v["result"], ".moai");
    assert_eq!(act, "leave", "{v}");
    assert!(why.contains("was not fully checked"), "{why}");
    assert_eq!(
        action(&plan(&fx), ".moai").0,
        "move",
        "under the default limit it moves"
    );
}

/// #2753 re-audit F2 (6859648118): `.moai/` itself may be another repository's linked
/// worktree (`.moai/.git` is a gitdir file). Moving it would cut that repository off, so the
/// whole folder stays.
#[test]
fn a_moai_folder_that_is_itself_a_worktree_stays() {
    let id = [
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    let git = |dir: &Path, args: &[&str]| {
        let mut all: Vec<&str> = id.to_vec();
        all.extend_from_slice(args);
        common::git::git(dir, &all)
    };
    let mut fx = Fx::new();
    let other = fx.root.parent().unwrap().join("owner-repo");
    fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "-q", "-b", "main"]);
    fs::write(other.join("o.txt"), "o\n").unwrap();
    git(&other, &["add", "o.txt"]);
    git(&other, &["commit", "-q", "-m", "init"]);
    let moai = fx.root.join(".moai");
    git(
        &other,
        &["worktree", "add", "-q", "-b", "m", moai.to_str().unwrap()],
    );
    fx.deployed(".moai/config/sections/a.yaml", "a: 1\n");
    fx.deployed(".claude/workflows/w.md", "# w\n");
    fx.manifest();
    let p = plan(&fx);
    let (act, why) = action(&p, ".moai");
    assert_eq!(act, "leave", "{p}");
    assert!(why.starts_with("1 nested checkout(s)"), "{why}");
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert!(moai.join("o.txt").is_file());
    let list = git(&other, &["worktree", "list", "--porcelain"]);
    assert!(!list.contains("prunable"), "{list}");
}

// ---- #2696 (#2725 S2c): the Go folder becomes `.moai-backup`, a new `.moai/` is made ----

fn state_move<'a>(plan: &'a Value, from: &str) -> &'a Value {
    plan["state_moves"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["from"] == from)
        .unwrap_or_else(|| panic!("{from} not in state_moves: {plan}"))
}

/// The earlier root's product state moves into the new `.moai/`; worktrees, reports, earlier
/// backups and anything unknown stay; the revert brings every moved entry back.
#[test]
fn the_earlier_roots_product_state_moves_into_the_new_moai() {
    let fx = movable_fixture();
    fx.write(".moai-cli/project.yaml", "schema_version: 2\n");
    fx.write(".moai-cli/index/a.json", "{\"a\":1}");
    fx.write(".moai-cli/receipts/r1.json", "{}");
    // `lane_loop` writes this folder through `state_root::path` (#2871, decision 6887464608).
    fx.write(".moai-cli/lane-stop-hook/agent-1.json", "{\"n\":1}");
    fx.write(".moai-cli/worktrees/lane/x", "x");
    fx.write(".moai-cli/reports/r.md", "# r\n");
    fx.write(".moai-cli/backups/20261101T000000Z/x", "x");
    fx.write(".moai-cli/notes.txt", "mine");
    let before = project_tree(&fx);
    let p = plan(&fx);
    for (from, action) in [
        (".moai-cli/project.yaml", "move"),
        (".moai-cli/index", "move"),
        (".moai-cli/lane-stop-hook", "move"),
        (".moai-cli/receipts", "move"),
        (".moai-cli/worktrees", "leave"),
        (".moai-cli/reports", "leave"),
        (".moai-cli/backups", "leave"),
        (".moai-cli/notes.txt", "leave"),
    ] {
        assert_eq!(state_move(&p, from)["action"], json!(action), "{from}: {p}");
    }
    assert_eq!(
        state_move(&p, ".moai-cli/index")["to"],
        json!(".moai/index")
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    for (rel, body) in [
        (".moai/project.yaml", "schema_version: 2\n"),
        (".moai/index/a.json", "{\"a\":1}"),
        (".moai/receipts/r1.json", "{}"),
        (".moai/lane-stop-hook/agent-1.json", "{\"n\":1}"),
        (".moai-cli/worktrees/lane/x", "x"),
        (".moai-cli/reports/r.md", "# r\n"),
        (".moai-cli/backups/20261101T000000Z/x", "x"),
        (".moai-cli/notes.txt", "mine"),
    ] {
        assert_eq!(
            fs::read_to_string(fx.root.join(rel)).unwrap(),
            body,
            "{rel}"
        );
    }
    assert!(!fx.root.join(".moai-cli/project.yaml").exists());
    assert!(!fx.root.join(".moai-cli/index").exists());
    assert!(!fx.root.join(".moai-cli/lane-stop-hook").exists());
    let (_, r) = receipt_of(&fx, &backup);
    let states: Vec<&str> = r["moves"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "state")
        .map(|m| m["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        states,
        vec![
            ".moai-cli/index",
            ".moai-cli/lane-stop-hook",
            ".moai-cli/project.yaml",
            ".moai-cli/receipts"
        ]
    );
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai-cli/index"), json!("restore"));
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
}

/// An entry that came back at the earlier root after the apply is never overwritten: the
/// revert refuses before its first write.
#[test]
fn a_state_entry_that_came_back_refuses_the_revert() {
    let fx = movable_fixture();
    fx.write(".moai-cli/project.yaml", "schema_version: 2\n");
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    fx.write(".moai-cli/project.yaml", "written after the apply\n");
    let rp = revert_plan(&fx, &backup);
    assert_eq!(
        item_action(&rp, ".moai-cli/project.yaml"),
        json!("conflict")
    );
    let before = fx.tree();
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(fx.tree(), before);
}

/// D2: an existing `.moai-backup` is never overwritten; the Go folder gets
/// `.moai-backup-<UTC>`, and after a revert the user's folder is still there and the project
/// is plain `go` again (not `interrupted`).
#[test]
fn a_taken_backup_name_gets_the_apply_stamp() {
    let fx = movable_fixture();
    fx.write(".moai-backup/mine.txt", "the user's own folder\n");
    let before = project_tree(&fx);
    let p = plan(&fx);
    assert_eq!(p["go_backup"], json!(".moai-backup-<UTC>"), "{p}");
    assert_eq!(
        restore_action(&p, ".moai-backup-<UTC>/specs/SPEC-1/spec.md"),
        "copy"
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let named = format!(".moai-backup-{backup}");
    assert_eq!(v["result"]["go_backup"], json!(named), "{v}");
    assert!(fx.root.join(&named).join("manifest.json").is_file());
    assert_eq!(
        fs::read_to_string(fx.root.join(".moai-backup/mine.txt")).unwrap(),
        "the user's own folder\n"
    );
    assert_eq!(
        fs::read_to_string(fx.root.join(".moai/specs/SPEC-1/spec.md")).unwrap(),
        "# spec\n"
    );
    let rp = revert_plan(&fx, &backup);
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
    let again = plan(&fx);
    assert_eq!(again["go_backup"], json!(".moai-backup-<UTC>"), "{again}");
    assert!(moves(&again) > 0, "plain go again: {again}");
}

/// A product-state entry (or the earlier root itself) that is a link is never moved through:
/// the Go folder stays, with the reason; an earlier `backups/` link is left alone untouched.
#[test]
fn a_linked_state_entry_keeps_the_go_folder() {
    for linked in [".moai-cli/specs", ".moai-cli/project.yaml", ".moai-cli"] {
        let fx = movable_fixture();
        let elsewhere = fx.root.parent().unwrap().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::create_dir_all(fx.root.join(".moai-cli")).unwrap();
        if linked == ".moai-cli" {
            fs::remove_dir(fx.root.join(".moai-cli")).unwrap();
        }
        symlink(&elsewhere, fx.root.join(linked)).unwrap();
        let p = plan(&fx);
        let (action, reason) = action(&p, ".moai");
        assert_eq!(action, "leave", "{linked}: {p}");
        assert!(reason.contains("Go folder stays"), "{linked}: {reason}");
        assert_eq!(p["go_backup"], Value::Null, "{linked}");
        assert_eq!(p["state_moves"], json!([]), "{linked}");
    }
    let fx = movable_fixture();
    let elsewhere = fx.root.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::create_dir_all(fx.root.join(".moai-cli")).unwrap();
    symlink(&elsewhere, fx.root.join(".moai-cli/backups")).unwrap();
    let p = plan(&fx);
    assert_eq!(action(&p, ".moai").0, "move", "{p}");
    assert_eq!(
        state_move(&p, ".moai-cli/backups")["action"],
        json!("leave")
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
}

/// #2936 O4 (D-M1): `CLAUDE.md` and `AGENTS.md` move byte for byte into the backup's
/// `root-files/` (the install step writes new ones; the user decides later, default `keep`);
/// a linked one stays and is never followed; a file changed after the preview stops the apply
/// before anything is written.
#[test]
fn root_instruction_files_move_into_root_files() {
    let fx = movable_fixture();
    fx.write("CLAUDE.md", "# project rules\n");
    fs::write(fx.root.parent().unwrap().join("agents.md"), "# shared\n").unwrap();
    symlink(
        fx.root.parent().unwrap().join("agents.md"),
        fx.root.join("AGENTS.md"),
    )
    .unwrap();
    let p = plan(&fx);
    assert_eq!(
        p["root_files"],
        json!([
            {"path": "CLAUDE.md", "sha256": sha(b"# project rules\n"), "action": "move",
             "backup_copy": ".moai/backups/<UTC>/root-files/CLAUDE.md", "user_choice": "keep",
             "reason": "no Go proof; moves to the backup as D-M1 says (O4); the install step \
                        writes a new one",
             "class": "instructions", "go_proof": "none", "git": "unknown"},
            {"path": "AGENTS.md", "sha256": "", "action": "leave",
             "backup_copy": ".moai/backups/<UTC>/root-files/AGENTS.md", "user_choice": "keep",
             "reason": "a link; not moved, never followed", "class": "instructions",
             "go_proof": ""}
        ]),
        "{p}"
    );
    // Changed after the preview: the digest no longer matches, nothing is written.
    fx.write("CLAUDE.md", "# project rules, edited\n");
    let before = fx.tree();
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(v["error"]["kind"], json!("stale_plan"), "{v}");
    assert_eq!(fx.tree(), before);

    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let moved = format!(".moai/backups/{backup}/root-files/CLAUDE.md");
    assert_eq!(
        fs::read_to_string(fx.root.join(&moved)).unwrap(),
        "# project rules, edited\n"
    );
    assert!(!fx.root.join("CLAUDE.md").exists());
    assert!(fs::symlink_metadata(fx.root.join("AGENTS.md")).is_ok());
    assert!(!area(&fx, &backup).join("root-files/AGENTS.md").exists());
    assert_eq!(v["result"]["copied"], Value::Null, "{v}");
    assert!(v["result"]["moves"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["path"] == "CLAUDE.md" && m["kind"] == "root_file" && m["moved"] == true));
}

/// Without a Go folder that moves, the preview carries none of the #2696 fields.
#[test]
fn a_staying_go_folder_plans_no_new_moai() {
    let mut fx = movable_fixture();
    let text = json!({"statusLine": {"command": ".moai/status_line.sh"}}).to_string();
    fx.write(".claude/settings.json", &text);
    fx.record(
        ".claude/settings.json",
        "user_created",
        &sha(text.as_bytes()),
    );
    fx.manifest();
    fx.write("CLAUDE.md", "# rules\n");
    let p = plan(&fx);
    assert_eq!(action(&p, ".moai").0, "leave");
    for key in ["state_moves", "root_files", "left_in_backup", "restores"] {
        assert_eq!(p[key], json!([]), "{key}: {p}");
    }
    assert_eq!(p["go_backup"], Value::Null);
}

// ---- #2696 C4a: the earlier `.moai-cli/` alone moves into a new `.moai/` ----

fn legacy_fixture() -> Fx {
    let fx = Fx::new();
    fx.write(".moai-cli/project.yaml", "schema_version: 2\n");
    fx.write(".moai-cli/index/a.json", "{\"a\":1}");
    fx.write(".moai-cli/worktrees/lane/x", "x");
    fx.write(".moai-cli/reports/r.md", "# r\n");
    fx.write(".claude/agents/mine.md", "# mine\n");
    fx
}

/// Preview → apply → re-run → revert: the state entries move into a new `.moai/` with the
/// marker last; worktrees and reports stay; nothing else in the project changes; the revert
/// brings the project back and sets the new `.moai/` aside (never deleted).
#[test]
fn an_earlier_root_project_moves_into_a_new_moai_and_back() {
    let fx = legacy_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    assert_eq!(
        action(&p, ".moai-cli"),
        (
            "move",
            "the earlier root's product state moves into a new .moai/ (#2696 C4a)"
        )
    );
    assert_eq!(moves(&p), 1, "{p}");
    assert_eq!(p["go_backup"], Value::Null, "{p}");
    assert_eq!(
        state_move(&p, ".moai-cli/project.yaml")["to"],
        json!(".moai/project.yaml")
    );
    assert_eq!(
        state_move(&p, ".moai-cli/worktrees")["action"],
        json!("leave")
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let r = &v["result"];
    assert_eq!(r["state"], json!("committed"), "{r}");
    assert_eq!(r["legacy_move"], json!(true), "{r}");
    assert_eq!(r["go_backup"], Value::Null, "{r}");
    let backup = r["backup"].as_str().unwrap().to_string();
    let marker: Value =
        serde_json::from_slice(&fs::read(fx.root.join(".moai/moai.json")).unwrap()).unwrap();
    assert_eq!(marker["generation"], json!("moai"), "{marker}");
    assert!(!fx.root.join(".moai/moai-cli.json").exists());
    for (rel, body) in [
        (".moai/project.yaml", "schema_version: 2\n"),
        (".moai/index/a.json", "{\"a\":1}"),
        (".moai-cli/worktrees/lane/x", "x"),
        (".moai-cli/reports/r.md", "# r\n"),
        (".claude/agents/mine.md", "# mine\n"),
    ] {
        assert_eq!(
            fs::read_to_string(fx.root.join(rel)).unwrap(),
            body,
            "{rel}"
        );
    }
    assert!(!fx.root.join(".moai-cli/project.yaml").exists());
    assert!(!fx.root.join(".moai-backup").exists());
    // Re-run: the project is `rust` now, nothing more moves.
    let again = plan(&fx);
    assert_eq!(moves(&again), 0, "{again}");
    // Revert.
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai/moai.json"), json!("remove"), "{rp}");
    assert_eq!(
        item_action(&rp, ".moai-cli/index"),
        json!("restore"),
        "{rp}"
    );
    assert_eq!(item_action(&rp, ".moai"), json!("set_aside"), "{rp}");
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
    assert!(!fx.root.join(".moai").exists());
    let aside = rust_aside(&fx);
    let (path, receipt) = receipt_of(&fx, &backup);
    assert!(path.starts_with(&aside), "{path:?}");
    assert_eq!(receipt["state"], json!("reverted"), "{receipt}");
    // Back on the earlier root: the move is offered again.
    assert_eq!(moves(&plan(&fx)), 1);
}

/// A product-state entry that is a link keeps the earlier root where it is, with the reason;
/// a project without any product-state entry is offered nothing.
#[test]
fn an_earlier_root_with_a_linked_entry_or_no_state_stays() {
    let fx = legacy_fixture();
    let elsewhere = fx.root.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, fx.root.join(".moai-cli/specs")).unwrap();
    let p = plan(&fx);
    let (act, reason) = action(&p, ".moai-cli");
    assert_eq!(act, "leave", "{p}");
    assert!(reason.contains("so it stays where it is"), "{reason}");
    assert_eq!(p["state_moves"], json!([]), "{p}");
    let before = fx.tree();
    apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(fx.tree(), before);

    let fx = Fx::new();
    fx.write(".moai-cli/worktrees/lane/x", "x");
    let p = plan(&fx);
    assert_eq!(moves(&p), 0, "{p}");
    assert!(
        !p["items"].to_string().contains("\".moai-cli\""),
        "no item without product state: {p}"
    );
}

/// A failure midway leaves the new `.moai/` with a pending receipt and no marker:
/// `state_root` says `interrupted` (no Go backup is involved), further previews hold, and the
/// revert brings the project back.
#[test]
fn an_earlier_root_move_stopped_midway_is_interrupted_and_reverts() {
    use std::os::unix::fs::PermissionsExt;
    let fx = legacy_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    let locked = fx.root.join(".moai-cli");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(!fx.root.join(".moai/moai.json").exists());
    assert!(!fx.root.join(".moai/moai-cli.json").exists());
    let again = plan(&fx);
    assert_eq!(moves(&again), 0, "{again}");
    assert!(
        again["warnings"]
            .to_string()
            .contains("state_root is `interrupted`"),
        "{again}"
    );
    // The stamp folder, not the `.gitignore` that keeps the backup area out of git.
    let backup: String = fs::read_dir(fx.root.join(".moai/backups"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .find(|n| n != ".gitignore")
        .unwrap();
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai/moai.json"), json!("skip"), "{rp}");
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
}

/// A C4a receipt cannot also claim a Go folder, a folder entry or copies.
#[test]
fn an_earlier_root_receipt_with_go_parts_is_refused() {
    let fx = legacy_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let (path, original) = receipt_of(&fx, &backup);
    type Forge = fn(&mut Value);
    let cases: Vec<(&str, Forge)> = vec![
        ("a Go backup too", |r: &mut Value| {
            r["go_backup"] = json!(".moai-backup")
        }),
        ("a folder entry", |r: &mut Value| {
            r["moves"]
                .as_array_mut()
                .unwrap()
                .push(json!({"path": ".moai", "sha256": "", "moved": true, "kind": "folder"}))
        }),
        (
            "copies",
            |r: &mut Value| r["copied"] = json!([{"path": format!(".moai/backups/{}/root-files/CLAUDE.md", r["backup"].as_str().unwrap()), "sha256": "sha256:00"}]),
        ),
        ("not a C4a receipt (the flag removed)", |r: &mut Value| {
            r.as_object_mut().unwrap().remove("legacy_move");
        }),
    ];
    for (name, edit) in cases {
        let mut forged = original.clone();
        edit(&mut forged);
        fs::write(&path, forged.to_string()).unwrap();
        let rp = revert_plan(&fx, &backup);
        assert_eq!(rp["ok"], json!(false), "{name}: {rp}");
    }
}

/// C4a step 1 fails right after `.moai/` is made (debug-build fault seam): the empty folders it
/// made are removed and the project is exactly as before.
#[test]
fn an_earlier_root_move_failing_after_the_new_folder_leaves_nothing() {
    let fx = legacy_fixture();
    let before = fx.tree();
    let p = plan(&fx);
    let out = Command::new(EXE)
        .args([
            "go-state-apply",
            fx.root.to_str().unwrap(),
            "--plan-digest",
            p["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            REF,
        ])
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .env("MOAI_TEST_FAULT", "go_state_legacy_after_mkdir")
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains("nothing else changed"), "{v}");
    assert_eq!(fx.tree(), before);
    assert!(!fx.root.join(".moai").exists());
}

/// `go-state-apply` with the debug-build fault point `point` set (`MOAI_TEST_FAULT`).
fn apply_with_fault(fx: &Fx, digest: &str, point: &str) -> Value {
    let out = Command::new(EXE)
        .args([
            "go-state-apply",
            fx.root.to_str().unwrap(),
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ])
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .env("MOAI_TEST_FAULT", point)
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// The one stamp folder under `.moai/backups/` (not the `.gitignore` beside it).
fn only_stamp(fx: &Fx) -> String {
    let mut stamps: Vec<String> = fs::read_dir(fx.root.join(".moai/backups"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n != ".gitignore")
        .collect();
    assert_eq!(stamps.len(), 1, "{stamps:?}");
    stamps.pop().unwrap()
}

/// F-I (#2936): the ignore file of the backup area is written right after the pending
/// receipt. A failure there is outside the step-2 undo, so the Go folder stays renamed and
/// the new `.moai/` stays with a `pending` receipt: the error says so and names the revert
/// plan with the real backup stamp, and that revert brings the project back byte for byte.
#[test]
fn a_failed_ignore_file_after_the_rename_names_the_state_and_the_revert() {
    let fx = movable_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply_with_fault(
        &fx,
        p["plan_digest"].as_str().unwrap(),
        "go_state_before_ignore",
    );
    assert_eq!(v["ok"], json!(false), "{v}");
    let stamp = only_stamp(&fx);
    let message = v["error"]["message"].as_str().unwrap();
    // The state is not the "put back" state of the other step-2 failures: say so.
    assert!(!message.contains("nothing else changed"), "{v}");
    assert!(!message.contains("renamed back"), "{v}");
    assert_eq!(v["error"]["kind"], json!("partial"), "{v}");
    // The claim about the files is pinned: none has moved yet (checked on disk below).
    assert!(message.contains("no file has moved yet"), "{v}");
    assert!(message.contains(".moai-backup"), "{v}");
    assert!(
        message.contains("injected test fault at go_state_before_ignore"),
        "{v}"
    );
    assert!(
        message.contains(&format!(
            "`moai go-state-revert-plan <project> --backup {stamp}`"
        )),
        "{v}"
    );
    // What the message says is what is on disk: the Go folder under its backup name, a new
    // `.moai/` with the pending receipt, and no file moved yet.
    assert!(fx.root.join(".moai-backup/manifest.json").is_file());
    assert!(!fx.root.join(".moai/manifest.json").exists());
    assert!(fx.root.join(".claude/workflows/w.md").is_file());
    let (_, receipt) = receipt_of(&fx, &stamp);
    assert_eq!(receipt["state"], json!("pending"), "{receipt}");

    let rp = revert_plan(&fx, &stamp);
    assert_eq!(rp["ok"], json!(true), "{rp}");
    assert_eq!(item_action(&rp, ".moai"), json!("restore"), "{rp}");
    let v = revert(&fx, &stamp, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
    assert!(!fx.root.join(".moai-backup").exists());
}

/// F-I (#2936), the earlier-root layout: the same stop leaves a new `.moai/` with a `pending`
/// receipt and no state entry moved; the error names the revert plan and the revert restores
/// the project.
#[test]
fn a_failed_ignore_file_of_an_earlier_root_move_names_the_state_and_the_revert() {
    let fx = legacy_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply_with_fault(
        &fx,
        p["plan_digest"].as_str().unwrap(),
        "go_state_legacy_before_ignore",
    );
    assert_eq!(v["ok"], json!(false), "{v}");
    let stamp = only_stamp(&fx);
    let message = v["error"]["message"].as_str().unwrap();
    assert!(!message.contains("nothing else changed"), "{v}");
    assert_eq!(v["error"]["kind"], json!("partial"), "{v}");
    assert!(message.contains("no file has moved yet"), "{v}");
    assert!(
        message.contains("injected test fault at go_state_legacy_before_ignore"),
        "{v}"
    );
    assert!(
        message.contains(&format!(
            "`moai go-state-revert-plan <project> --backup {stamp}`"
        )),
        "{v}"
    );
    assert!(
        fx.root.join(".moai-cli/project.yaml").is_file(),
        "no entry moved"
    );
    let (_, receipt) = receipt_of(&fx, &stamp);
    assert_eq!(receipt["state"], json!("pending"), "{receipt}");

    let rp = revert_plan(&fx, &stamp);
    assert_eq!(rp["ok"], json!(true), "{rp}");
    let v = revert(&fx, &stamp, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
    assert!(!fx.root.join(".moai").exists());
}

// A receipt above 256 KiB: one real project's receipt had 1,319 restored entries and 262,362
// bytes, 218 over the limit `apply::read_opt` keeps for every other file. The revert saved its
// receipt after each removal, the save re-read the old receipt with that limit and reported the
// size as a stale plan, after the first restored copy was already gone.

/// The receipt limit `apply::read_opt` keeps for every other file.
const READ_OPT_LIMIT: u64 = 262_144;

/// A project whose apply restores `n` Go SPEC copies: one entry each in the receipt. The long
/// folder names keep `n` small (every step saves the whole receipt again): a thousand entries
/// of about 285 bytes pass the limit.
fn many_specs_fixture(n: usize) -> Fx {
    let fx = movable_fixture();
    let long = "a".repeat(110);
    for i in 0..n {
        fx.write(
            &format!(".moai/specs/SPEC-20261120-large-receipt-{long}-{i:04}/spec.md"),
            &format!("# spec {i}\n"),
        );
    }
    fx
}

/// The debug-build switch that leaves out the syncs of a publish (`src/apply.rs`). Each save of
/// the receipt is a file sync and a directory sync, `F_FULLFSYNC` on macOS, about 9 ms apiece;
/// a thousand saves in the apply and again in the revert were 33 of the test's 34 seconds. Only
/// the test below gives it to a command, and `tests/common` does not carry it: another test that
/// loses its syncs without saying so would hide a broken save.
const UNSYNCED: &[(&str, &str)] = &[("MOAI_TEST_PUBLISH_SYNC", "skip")];

/// AC-1: the revert of a receipt above the limit goes to the end and brings the tree back.
#[test]
fn a_receipt_above_256_kib_reverts_completely() {
    let fx = many_specs_fixture(1000);
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply_env(&fx, p["plan_digest"].as_str().unwrap(), UNSYNCED);
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let (path, receipt) = receipt_of(&fx, &backup);
    let size = fs::metadata(&path).unwrap().len();
    assert!(
        size > READ_OPT_LIMIT,
        "the fixture must make a receipt above the limit, got {size} bytes"
    );
    assert!(receipt["restored"].as_array().unwrap().len() > 1000);

    let rp = revert_plan(&fx, &backup);
    assert_eq!(rp["ok"], json!(true), "{rp}");
    let v = revert_env(
        &fx,
        &backup,
        rp["result"]["plan_digest"].as_str().unwrap(),
        UNSYNCED,
    );
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before, "the Go tree is back");
    let (_, receipt) = receipt_of(&fx, &backup);
    assert_eq!(receipt["state"], json!("reverted"), "{receipt}");
}

/// AC-2: a copy an earlier stopped revert already removed is read as skip, not as a conflict,
/// and the next run goes to the end (the state the failing user was left in).
#[test]
fn a_restored_copy_removed_by_a_stopped_revert_is_not_a_conflict() {
    let fx = movable_fixture();
    fx.write(".moai/specs/SPEC-3/spec.md", "# three\n");
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    fs::remove_file(fx.root.join(".moai/specs/SPEC-1/spec.md")).unwrap();
    let rp = revert_plan(&fx, &backup);
    assert_eq!(rp["ok"], json!(true), "{rp}");
    assert_eq!(
        item_action(&rp, ".moai/specs/SPEC-1/spec.md"),
        json!("skip")
    );
    assert_eq!(
        item_action(&rp, ".moai/specs/SPEC-3/spec.md"),
        json!("remove_restored")
    );
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
}

/// AC-3: a receipt that cannot be saved stops the revert before it removes or moves anything,
/// and the refusal says what failed, not that the plan is stale.
#[test]
fn a_refused_receipt_save_leaves_every_file_and_is_not_a_stale_plan() {
    use std::os::unix::fs::PermissionsExt;
    let fx = movable_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let rp = revert_plan(&fx, &backup);
    let digest = rp["result"]["plan_digest"].as_str().unwrap().to_string();
    let (receipt_path, _) = receipt_of(&fx, &backup);
    let folder = receipt_path.parent().unwrap().to_path_buf();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let probe = folder.join(".probe");
    if fs::File::create(&probe).is_ok() {
        // Run as root the mode changes nothing and there is no failing save to look at.
        fs::remove_file(&probe).unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let before = fx.tree();
    let v = revert(&fx, &backup, &digest);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_ne!(v["error"]["kind"], json!("stale_plan"), "{v}");
    assert!(!v.to_string().contains("stale"), "{v}");
    assert_eq!(
        fx.tree(),
        before,
        "a revert that cannot save its receipt removes and moves nothing"
    );
}

/// AC-7: the help says what a refusal and a stop part-way each leave.
#[test]
fn the_revert_help_says_what_a_stop_part_way_leaves() {
    let out = run(&["go-state-revert", "--help"]);
    let text = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains("refuses the revert before anything is written"),
        "{text}"
    );
    assert!(text.contains("run the revert again to continue"), "{text}");
}

// ---- SPEC-20261121-project-state-move: the earlier root moves beside the team's kept names ----

/// A repository-shaped project: the names the team keeps in git already stand under `.moai/`
/// (no marker), and the earlier root holds its own, different `project.yaml`, manifests,
/// machine state and reports.
fn kept_fixture() -> Fx {
    let fx = Fx::new();
    fx.write(".moai/project.yaml", "new profile\n");
    fx.write(".moai/evals/e1/case.json", "{\"case\":1}\n");
    fx.write(".moai/specs/SPEC-20261121-a/spec.md", "# a\n");
    fx.write(".moai-cli/project.yaml", "old profile\n");
    fx.write(".moai-cli/manifests/generation.json", "{\"g\":1}\n");
    fx.write(".moai-cli/state/github/counts.json", "{}\n");
    fx.write(".moai-cli/reports/r.md", "# r\n");
    fx
}

fn picks_args<'a>(base: &[&'a str], picks: &[&'a str]) -> Vec<&'a str> {
    let mut args = base.to_vec();
    for p in picks {
        args.push("--set-aside");
        args.push(p);
    }
    args
}

/// The raw `go-state-plan` answer with the picks; a preview still writes nothing.
fn plan_picks_raw(fx: &Fx, picks: &[&str]) -> Value {
    let before = fx.tree();
    let root = fx.root.to_str().unwrap();
    let v = call(&picks_args(&["go-state-plan", root], picks));
    assert_eq!(fx.tree(), before, "a preview writes nothing");
    v
}

fn plan_picks(fx: &Fx, picks: &[&str]) -> Value {
    let v = plan_picks_raw(fx, picks);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn apply_picks(fx: &Fx, digest: &str, picks: &[&str]) -> Value {
    let root = fx.root.to_str().unwrap();
    call(&picks_args(
        &[
            "go-state-apply",
            root,
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ],
        picks,
    ))
}

fn read(fx: &Fx, rel: &str) -> String {
    fs::read_to_string(fx.root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// A folder under the project, listed by name.
fn names_in(fx: &Fx, rel: &str) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(fx.root.join(rel))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

/// REQ-2, REQ-3, REQ-4, REQ-6: the plan lists every earlier entry with its action and reason, a
/// name that exists on both sides stays with the collision named, the apply moves the rest beside
/// the kept names and writes the marker last, and nothing the `.moai/` held is touched.
#[test]
fn the_earlier_state_moves_beside_the_kept_names_and_a_collision_stays() {
    let fx = kept_fixture();
    let p = plan_picks(&fx, &[]);
    assert_eq!(p["layout"], json!("legacy_into_new"), "{p}");
    assert_eq!(action(&p, ".moai-cli").0, "move", "{p}");
    for (from, to) in [
        (".moai-cli/manifests", ".moai/manifests"),
        (".moai-cli/state", ".moai/state"),
    ] {
        assert_eq!(state_move(&p, from)["action"], json!("move"), "{p}");
        assert_eq!(state_move(&p, from)["to"], json!(to), "{p}");
    }
    let collision = state_move(&p, ".moai-cli/project.yaml");
    assert_eq!(collision["action"], json!("leave"), "{p}");
    assert!(
        collision["reason"]
            .as_str()
            .unwrap()
            .contains(".moai/project.yaml already exists"),
        "{collision}"
    );
    let reports = state_move(&p, ".moai-cli/reports");
    assert_eq!(reports["action"], json!("leave"), "{p}");
    assert!(
        reports["reason"]
            .as_str()
            .unwrap()
            .contains("reports-move-plan"),
        "the owner of the entry is named: {reports}"
    );

    let v = apply_picks(&fx, p["plan_digest"].as_str().unwrap(), &[]);
    assert_eq!(v["ok"], json!(true), "{v}");
    let r = &v["result"];
    assert_eq!(r["state"], json!("committed"), "{r}");
    assert_eq!(
        r["kept_before"],
        json!(["evals", "project.yaml", "specs"]),
        "the receipt records the names the folder held before: {r}"
    );
    let marker: Value =
        serde_json::from_slice(&fs::read(fx.root.join(".moai/moai.json")).unwrap()).unwrap();
    assert_eq!(marker["generation"], json!("moai"), "{marker}");
    assert_eq!(read(&fx, ".moai/project.yaml"), "new profile\n");
    assert_eq!(read(&fx, ".moai/evals/e1/case.json"), "{\"case\":1}\n");
    assert_eq!(read(&fx, ".moai/manifests/generation.json"), "{\"g\":1}\n");
    assert_eq!(read(&fx, ".moai/state/github/counts.json"), "{}\n");
    assert_eq!(read(&fx, ".moai-cli/project.yaml"), "old profile\n");
    assert_eq!(read(&fx, ".moai-cli/reports/r.md"), "# r\n");
    assert!(!fx.root.join(".moai-cli/manifests").exists());
    // The marker decides: `.moai` answers even while a left entry keeps `.moai-cli/` in place.
    assert_eq!(moai_cli::state_root::dir(&fx.root), ".moai");
    // Re-run: the project is on `.moai` now and nothing more moves.
    let again = plan_picks(&fx, &[]);
    assert_eq!(moves(&again), 0, "{again}");
}

/// REQ-3, REQ-6: the picks are part of the plan digest. A digest made with a pick is stale for an
/// apply without it and the other way round, and a picked collision moves the earlier entry into
/// the backup area and never over the `.moai/` entry.
#[test]
fn the_set_aside_picks_are_in_the_digest_and_a_picked_entry_goes_to_the_backup_area() {
    let fx = kept_fixture();
    let without = plan_picks(&fx, &[]);
    let with = plan_picks(&fx, &["project.yaml"]);
    let (d0, d1) = (
        without["plan_digest"].as_str().unwrap(),
        with["plan_digest"].as_str().unwrap(),
    );
    assert_ne!(d0, d1, "the pick changes the digest");
    let aside = state_move(&with, ".moai-cli/project.yaml");
    assert_eq!(aside["action"], json!("set-aside"), "{with}");
    assert_eq!(
        aside["to"],
        json!(".moai/backups/<UTC>/set-aside/project.yaml"),
        "{aside}"
    );

    let before = fx.tree();
    for (digest, picks) in [(d1, &[][..]), (d0, &["project.yaml"][..])] {
        let v = apply_picks(&fx, digest, picks);
        assert_eq!(v["ok"], json!(false), "{v}");
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap()
                .contains("stale or altered plan"),
            "{v}"
        );
        assert_eq!(fx.tree(), before, "a stale apply writes nothing");
    }

    let v = apply_picks(&fx, d1, &["project.yaml"]);
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    assert_eq!(
        read(
            &fx,
            &format!(".moai/backups/{backup}/set-aside/project.yaml")
        ),
        "old profile\n"
    );
    assert_eq!(read(&fx, ".moai/project.yaml"), "new profile\n");
    assert!(!fx.root.join(".moai-cli/project.yaml").exists());
}

/// A pick that names no colliding entry is a typo, not a request: the plan is refused.
#[test]
fn a_pick_that_names_no_collision_is_refused() {
    let fx = kept_fixture();
    for pick in ["manifests", "nothing-here", "../x", "reports"] {
        let v = plan_picks_raw(&fx, &[pick]);
        assert_eq!(v["ok"], json!(false), "{pick}: {v}");
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap()
                .contains("--set-aside"),
            "{pick}: {v}"
        );
    }
}

/// REQ-7 (decision D-7): the revert of a move beside kept names takes the entries back, removes
/// the marker first and leaves every name the `.moai/` held before the apply. It never sets the
/// whole `.moai/` aside the way the revert of a move into a new folder does.
#[test]
fn the_revert_leaves_the_names_the_moai_folder_held_before_the_apply() {
    let fx = kept_fixture();
    let before: Vec<_> = project_tree(&fx)
        .into_iter()
        .filter(|(p, _)| !p.starts_with(fx.root.join(".moai/backups")))
        .collect();
    let p = plan_picks(&fx, &["project.yaml"]);
    let v = apply_picks(&fx, p["plan_digest"].as_str().unwrap(), &["project.yaml"]);
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai/moai.json"), json!("remove"), "{rp}");
    assert_eq!(
        item_action(&rp, ".moai-cli/manifests"),
        json!("restore"),
        "{rp}"
    );
    assert_eq!(
        item_action(&rp, ".moai-cli/project.yaml"),
        json!("restore"),
        "{rp}"
    );
    let items = rp["result"]["items"].to_string();
    assert!(
        !items.contains("\"set_aside\"") && !items.contains("restored_to_moai_specs"),
        "the folder is not set aside as a whole: {rp}"
    );
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(read(&fx, ".moai/project.yaml"), "new profile\n");
    assert_eq!(read(&fx, ".moai/evals/e1/case.json"), "{\"case\":1}\n");
    assert_eq!(read(&fx, ".moai/specs/SPEC-20261121-a/spec.md"), "# a\n");
    assert!(!fx.root.join(".moai/moai.json").exists());
    assert_eq!(read(&fx, ".moai-cli/project.yaml"), "old profile\n");
    assert_eq!(
        read(&fx, ".moai-cli/manifests/generation.json"),
        "{\"g\":1}\n"
    );
    assert_eq!(read(&fx, ".moai-cli/state/github/counts.json"), "{}\n");
    assert!(
        !names_in(&fx, ".")
            .iter()
            .any(|n| n.starts_with(".moai.rust-")),
        "no set-aside folder: {:?}",
        names_in(&fx, ".")
    );
    assert_eq!(
        names_in(&fx, ".moai"),
        ["backups", "evals", "project.yaml", "specs"]
    );
    let (_, receipt) = receipt_of(&fx, &backup);
    assert_eq!(receipt["state"], json!("reverted"), "{receipt}");
    // Every byte and path is back, apart from the backup area the apply made.
    let after: Vec<_> = project_tree(&fx)
        .into_iter()
        .filter(|(p, _)| !p.starts_with(fx.root.join(".moai/backups")))
        .collect();
    assert_eq!(after, before, "the revert restored every file");
    // A second revert is refused.
    let again = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(again["ok"], json!(false), "{again}");
    // The reverted receipt left in `.moai/backups/` is no stopped migration: the project reads
    // as before the apply and offers the same move again.
    let again = plan_picks(&fx, &["project.yaml"]);
    assert_eq!(moves(&again), 1, "{again}");
    assert_eq!(again["layout"], json!("legacy_into_new"), "{again}");
}

/// B1 of the audit of the project state move: the receipt grows with every SPEC copy, so one
/// above 256 KiB is a real receipt. Once reverted it is a finished undo, not a stopped move: the
/// project reads as before the apply and the revert is not the only way out.
#[test]
fn a_reverted_receipt_above_256_kib_still_reads_as_a_finished_undo() {
    let fx = kept_fixture();
    let p = plan_picks(&fx, &[]);
    let v = apply_picks(&fx, p["plan_digest"].as_str().unwrap(), &[]);
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let rp = revert_plan(&fx, &backup);
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    // The receipt a project with about two thousand SPEC copies has, made by padding the real
    // reverted receipt: the reader sees the same bytes without two thousand copies to make.
    let (path, mut receipt) = receipt_of(&fx, &backup);
    assert_eq!(receipt["state"], json!("reverted"), "{receipt}");
    receipt["pad"] = json!("x".repeat(300 * 1024));
    fs::write(&path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    let size = fs::metadata(&path).unwrap().len();
    assert!(size > 256 * 1024, "the receipt is {size} bytes");
    let again = plan_picks(&fx, &[]);
    assert_eq!(again["layout"], json!("legacy_into_new"), "{again}");
    assert_eq!(moves(&again), 1, "{again}");
}

/// REQ-7: an apply that stopped before the marker leaves a `pending` receipt; the revert of that
/// receipt keeps the kept names too.
#[test]
fn a_stopped_move_beside_kept_names_reverts_without_touching_them() {
    use std::os::unix::fs::PermissionsExt;
    let fx = kept_fixture();
    let p = plan_picks(&fx, &[]);
    let locked = fx.root.join(".moai-cli");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let v = apply_picks(&fx, p["plan_digest"].as_str().unwrap(), &[]);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(!fx.root.join(".moai/moai.json").exists());
    let backup: String = names_in(&fx, ".moai/backups")
        .into_iter()
        .find(|n| n != ".gitignore")
        .expect("the stopped apply left its backup area");
    let (_, receipt) = receipt_of(&fx, &backup);
    assert_eq!(receipt["state"], json!("pending"), "{receipt}");
    let rp = revert_plan(&fx, &backup);
    assert_eq!(item_action(&rp, ".moai/moai.json"), json!("skip"), "{rp}");
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(read(&fx, ".moai/project.yaml"), "new profile\n");
    assert_eq!(read(&fx, ".moai/evals/e1/case.json"), "{\"case\":1}\n");
    assert_eq!(
        read(&fx, ".moai-cli/manifests/generation.json"),
        "{\"g\":1}\n"
    );
    assert!(
        !names_in(&fx, ".")
            .iter()
            .any(|n| n.starts_with(".moai.rust-")),
        "{:?}",
        names_in(&fx, ".")
    );
}

fn git_here(fx: &Fx, args: &[&str]) {
    common::git::git_ok(&fx.root, args);
}

/// REQ-5: a `.gitignore` rule that hides the target of a tracked entry makes the plan move
/// nothing and name the entry and the rule; the tracked count is shown once the rules allow it.
#[test]
fn a_target_that_git_ignores_blocks_the_plan_until_the_rule_allows_it() {
    let fx = kept_fixture();
    fx.write(
        ".gitignore",
        "/.moai/*\n!/.moai/project.yaml\n!/.moai/specs/\n!/.moai/evals/\n",
    );
    git_here(&fx, &["init", "-q", "-b", "main"]);
    git_here(
        &fx,
        &[
            "add",
            "--",
            ".gitignore",
            ".moai-cli/manifests/generation.json",
        ],
    );
    let p = plan_picks(&fx, &[]);
    assert_eq!(moves(&p), 0, "{p}");
    assert_eq!(p["state_moves"], json!([]), "{p}");
    let (act, reason) = action(&p, ".moai-cli");
    assert_eq!(act, "leave", "{p}");
    assert!(
        reason.contains(".moai/manifests") && reason.contains("/.moai/*"),
        "the entry and the rule are named: {reason}"
    );
    // The marker is a target too: with manifests allowed it is still hidden.
    fx.write(
        ".gitignore",
        "/.moai/*\n!/.moai/project.yaml\n!/.moai/specs/\n!/.moai/evals/\n!/.moai/manifests/\n",
    );
    let p = plan_picks(&fx, &[]);
    assert_eq!(moves(&p), 0, "{p}");
    assert!(action(&p, ".moai-cli").1.contains(".moai/moai.json"), "{p}");
    fx.write(
        ".gitignore",
        "/.moai/*\n!/.moai/project.yaml\n!/.moai/specs/\n!/.moai/evals/\n!/.moai/manifests/\n!/.moai/moai.json\n",
    );
    let p = plan_picks(&fx, &[]);
    assert_eq!(moves(&p), 1, "{p}");
    assert_eq!(
        state_move(&p, ".moai-cli/manifests")["tracked"],
        json!(1),
        "{p}"
    );
    // Entries git does not track carry no count and are not judged by the rules.
    assert!(
        state_move(&p, ".moai-cli/state").get("tracked").is_none(),
        "{p}"
    );
}

/// Audit of the project state move, non-blocking 1: an entry picked for the backup area goes
/// where git ignores by design, so the team's `.gitignore` is not asked about a target whose
/// stamp does not exist yet. The tracked count and a note that git sees the files leave remain.
#[test]
fn a_tracked_entry_set_aside_is_not_blocked_by_the_team_gitignore() {
    let fx = kept_fixture();
    fx.write(
        ".gitignore",
        "/.moai/*\n!/.moai/project.yaml\n!/.moai/specs/\n!/.moai/evals/\n!/.moai/manifests/\n!/.moai/moai.json\n",
    );
    git_here(&fx, &["init", "-q", "-b", "main"]);
    git_here(&fx, &["add", "--", ".gitignore", ".moai-cli/project.yaml"]);
    let p = plan_picks(&fx, &["project.yaml"]);
    let aside = state_move(&p, ".moai-cli/project.yaml");
    assert_eq!(aside["action"], json!("set-aside"), "{p}");
    assert_eq!(aside["tracked"], json!(1), "{p}");
    assert_eq!(action(&p, ".moai-cli").0, "move", "{p}");
    let warnings = p["warnings"].to_string();
    assert!(
        warnings.contains("backup area") && warnings.contains(".moai-cli/project.yaml (1 tracked"),
        "{warnings}"
    );
    assert!(!warnings.contains("19700101"), "{warnings}");
    // Not picked, the same tracked entry stays a collision and is left; nothing is judged.
    let p = plan_picks(&fx, &[]);
    assert_eq!(
        state_move(&p, ".moai-cli/project.yaml")["action"],
        json!("leave"),
        "{p}"
    );
    // A tracked entry that moves is still judged by the rules: the block stays.
    git_here(&fx, &["add", "--", ".moai-cli/manifests/generation.json"]);
    fx.write(
        ".gitignore",
        "/.moai/*\n!/.moai/project.yaml\n!/.moai/specs/\n!/.moai/evals/\n",
    );
    let p = plan_picks(&fx, &["project.yaml"]);
    assert_eq!(moves(&p), 0, "{p}");
    assert!(action(&p, ".moai-cli").1.contains(".moai/manifests"), "{p}");
}

/// SPEC REQ-5 (audit non-blocking 2): when the only tracked entry is one picked for the backup
/// area, the marker the team keeps in git is still asked of `.gitignore`; a hidden marker blocks
/// the plan and an allowed one lets it through.
#[test]
fn a_hidden_marker_blocks_the_plan_when_only_a_set_aside_entry_is_tracked() {
    // The folder names come from the library constants: the test builds no earlier layout of
    // its own beyond what `kept_fixture` writes.
    let (earlier, moai) = (
        moai_cli::state_root::EARLIER_PROJECT_DIR,
        moai_cli::state_root::MOAI_DIR,
    );
    let marker = format!("{moai}/{}", moai_cli::state_root::RUST_MARKER);
    let hidden = format!(
        "/{moai}/*\n!/{moai}/project.yaml\n!/{moai}/specs/\n!/{moai}/evals/\n!/{moai}/manifests/\n"
    );
    let fx = kept_fixture();
    fx.write(".gitignore", &hidden);
    git_here(&fx, &["init", "-q", "-b", "main"]);
    git_here(
        &fx,
        &[
            "add",
            "--",
            ".gitignore",
            &format!("{earlier}/project.yaml"),
        ],
    );
    let p = plan_picks(&fx, &["project.yaml"]);
    assert_eq!(moves(&p), 0, "{p}");
    assert_eq!(p["state_moves"], json!([]), "{p}");
    assert!(
        action(&p, earlier).1.contains(&marker),
        "the marker and the rule are named: {p}"
    );
    fx.write(".gitignore", &format!("{hidden}!/{marker}\n"));
    let p = plan_picks(&fx, &["project.yaml"]);
    assert_eq!(action(&p, earlier).0, "move", "{p}");
    assert_eq!(
        state_move(&p, &format!("{earlier}/project.yaml"))["action"],
        json!("set-aside"),
        "{p}"
    );
}

/// Audit of the project state move, non-blocking 4: beside the kept names no new `.moai/` is
/// made, and the plan says so. A project with no `.moai/` keeps the earlier words.
#[test]
fn the_plan_words_name_the_kept_names_and_not_a_new_moai() {
    let fx = kept_fixture();
    let p = plan_picks(&fx, &[]);
    let (act, reason) = action(&p, ".moai-cli");
    assert_eq!(act, "move", "{p}");
    assert!(
        reason.contains("beside the kept names") && !reason.contains("a new .moai/"),
        "{reason}"
    );
    let warnings = p["warnings"].to_string();
    assert!(
        warnings.contains("no new .moai/ is made") && !warnings.contains("a new .moai/ is made"),
        "{warnings}"
    );
}

/// Without a git repository the plan moves and skips the ignore check: the check needs git, the
/// move does not.
#[test]
fn without_git_the_plan_still_moves_beside_kept_names() {
    let fx = kept_fixture();
    let p = plan_picks(&fx, &[]);
    assert_eq!(moves(&p), 1, "{p}");
}

/// A link among the earlier entries is never followed and keeps the whole earlier root.
#[test]
fn a_linked_entry_keeps_the_earlier_root_beside_kept_names() {
    let fx = kept_fixture();
    let elsewhere = fx.root.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::remove_dir_all(fx.root.join(".moai-cli/state")).unwrap();
    symlink(&elsewhere, fx.root.join(".moai-cli/state")).unwrap();
    let p = plan_picks(&fx, &[]);
    assert_eq!(moves(&p), 0, "{p}");
    assert!(action(&p, ".moai-cli").1.contains("link"), "{p}");
}

// ---- SPEC-20261126-go-state-restore-rule: what the apply restores outside the ten folders ----

/// A Go project shaped like a real one: a template the manifest records and that is unchanged
/// (`policies/core/a.md`), a recorded template the user edited, and user files the manifest
/// does not record in folders outside the ten user-data folders.
fn restore_rule_fixture() -> Fx {
    let mut fx = Fx::new();
    fx.deployed(".moai/policies/core/a.md", "# policy a\n");
    fx.deployed(".moai/config/sections/b.yaml", "b: 1\n");
    fx.write(".moai/config/sections/b.yaml", "b: 2 # edited\n");
    fx.write(".moai/design/x.md", "# design x\n");
    fx.write(".moai/decisions/user.md", "# a decision\n");
    fx.write(".moai/specs/SPEC-1/spec.md", "# spec\n");
    fx.manifest();
    fx
}

fn restore_rows(plan: &Value) -> Vec<(String, String)> {
    plan["restores"]
        .as_array()
        .unwrap_or_else(|| panic!("{plan}"))
        .iter()
        .map(|r| {
            (
                r["from"].as_str().unwrap().to_string(),
                r["action"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn has_restore_row(plan: &Value, from: &str) -> bool {
    restore_rows(plan).iter().any(|(f, _)| f == from)
}

/// AC-1 (REQ-1, REQ-2, REQ-5): a file the Go manifest does not record is restored wherever it
/// lies, a file it records stays in the backup (unchanged or edited), and the ten folders keep
/// restoring as before.
#[test]
fn restore_rule_lists_unrecorded_files_and_leaves_the_recorded_templates() {
    let fx = restore_rule_fixture();
    let p = plan(&fx);
    assert_eq!(
        restore_action(&p, ".moai-backup/design/x.md"),
        "copy",
        "{p}"
    );
    assert_eq!(
        restore_action(&p, ".moai-backup/decisions/user.md"),
        "copy",
        "{p}"
    );
    assert_eq!(
        restore_action(&p, ".moai-backup/specs/SPEC-1/spec.md"),
        "copy",
        "{p}"
    );
    assert!(
        !has_restore_row(&p, ".moai-backup/policies/core/a.md"),
        "a byte-proven Go template stays in the backup: {p}"
    );
    assert!(
        !has_restore_row(&p, ".moai-backup/config/sections/b.yaml"),
        "a recorded file the user edited stays in the backup: {p}"
    );
}

/// AC-2 (REQ-3): the three Go markers and the backups folder are never restored, whether or
/// not the manifest records them.
#[test]
fn restore_rule_skips_the_markers_and_the_backups_folder() {
    let fx = restore_rule_fixture();
    fx.write(".moai/config/config.yaml", "go: true\n");
    fx.write(
        ".moai/config/sections/system.yaml",
        "moai:\n  version: v3\n",
    );
    fx.write(".moai/backups/old/note.md", "# an old backup note\n");
    let p = plan(&fx);
    for from in [
        ".moai-backup/manifest.json",
        ".moai-backup/config/config.yaml",
        ".moai-backup/config/sections/system.yaml",
        ".moai-backup/backups/old/note.md",
    ] {
        assert!(!has_restore_row(&p, from), "{from}: {p}");
    }
    assert_eq!(
        restore_action(&p, ".moai-backup/design/x.md"),
        "copy",
        "{p}"
    );
}

/// AC-2 (REQ-3): the Go tool's update lock is its own process lock; the update reports it as a
/// fact and expects it to stay in the Go backup, so no restore row names it. A new apply leaves
/// no `.moai/.update.lock` behind.
#[test]
fn restore_rule_skips_the_go_update_lock() {
    let fx = restore_rule_fixture();
    fx.write(".moai/.update.lock", "{\"pid\":1}\n");
    let p = plan(&fx);
    assert!(
        !has_restore_row(&p, ".moai-backup/.update.lock"),
        "the Go update lock is never restored: {p}"
    );
    assert_eq!(
        restore_action(&p, ".moai-backup/design/x.md"),
        "copy",
        "{p}"
    );
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert!(
        !fx.root.join(".moai/.update.lock").exists(),
        "the lock stays in the Go backup only"
    );
    assert!(fx.root.join(".moai-backup/.update.lock").is_file());
}

/// AC-3 (REQ-4): a row outside the ten folders is judged like one inside them: a secret name
/// is never opened, a link is never followed, credential-looking content in a config-shaped
/// file is refused, and an existing target is a conflict.
#[test]
fn restore_rule_judges_each_file_like_the_ten_folders() {
    let fx = restore_rule_fixture();
    fx.write(".moai/design/.env.local", "TOKEN=not-a-real-token\n");
    fx.write(
        ".moai/design/cfg.yaml",
        "api_key: sk-live-0123456789abcdef\n",
    );
    symlink("x.md", fx.root.join(".moai/design/link.md")).unwrap();
    fx.write(".moai-cli/decisions/user.md", "# mine, already here\n");
    let p = plan(&fx);
    assert_eq!(
        restore_action(&p, ".moai-backup/design/.env.local"),
        "excluded_secret",
        "{p}"
    );
    assert_eq!(
        restore_action(&p, ".moai-backup/design/cfg.yaml"),
        "excluded_secret",
        "{p}"
    );
    assert_eq!(
        restore_action(&p, ".moai-backup/design/link.md"),
        "leave_link",
        "{p}"
    );
    assert_eq!(
        restore_action(&p, ".moai-backup/decisions/user.md"),
        "conflict",
        "{p}"
    );
    let secret = p["restores"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["from"] == ".moai-backup/design/.env.local")
        .unwrap();
    assert_eq!(secret["sha256"], json!(""), "a secret name is never hashed");
}

/// AC-5 (REQ-6, REQ-8, REQ-9): the apply copies the file into the new `.moai/` and records it,
/// the next preview has nothing left to copy, and the revert gives the Go tree back.
#[test]
fn restore_rule_apply_copies_the_file_and_the_revert_gives_the_go_tree_back() {
    let fx = restore_rule_fixture();
    let before = project_tree(&fx);
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    assert_eq!(
        fs::read_to_string(fx.root.join(".moai/design/x.md")).unwrap(),
        "# design x\n"
    );
    assert_eq!(
        fs::read_to_string(fx.root.join(".moai/decisions/user.md")).unwrap(),
        "# a decision\n"
    );
    assert!(
        !fx.root.join(".moai/policies").exists(),
        "a Go template is not restored"
    );
    assert!(fx.root.join(".moai-backup/policies/core/a.md").is_file());
    assert!(fx.root.join(".moai-backup/design/x.md").is_file());
    let (_, receipt) = receipt_of(&fx, &backup);
    let restored = receipt["restored"].as_array().unwrap();
    for (path, body) in [
        (".moai/design/x.md", "# design x\n"),
        (".moai/decisions/user.md", "# a decision\n"),
    ] {
        assert!(
            restored
                .iter()
                .any(|r| r["path"] == path && r["sha256"] == sha(body.as_bytes())),
            "{path} not in the receipt: {receipt}"
        );
    }
    let again = plan(&fx);
    assert_eq!(again["restores"], json!([]), "{again}");

    let rp = revert_plan(&fx, &backup);
    assert_eq!(rp["ok"], json!(true), "{rp}");
    assert_eq!(
        item_action(&rp, ".moai/design/x.md"),
        json!("remove_restored")
    );
    let v = revert(&fx, &backup, rp["result"]["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(project_tree(&fx), before);
    assert!(!fx.root.join(".moai-backup").exists());
    assert!(!rust_aside(&fx).join("design/x.md").exists());
}

/// AC-5 (REQ-7): a receipt that names a restored path under the backups folder or a Go marker
/// is refused, whatever else it holds.
#[test]
fn restore_rule_a_forged_restored_path_is_refused() {
    let fx = restore_rule_fixture();
    let p = plan(&fx);
    let v = apply(&fx, p["plan_digest"].as_str().unwrap());
    let backup = v["result"]["backup"].as_str().unwrap().to_string();
    let (path, original) = receipt_of(&fx, &backup);
    for forged in [
        ".moai/backups/x/y.md",
        ".moai/manifest.json",
        ".moai/config/config.yaml",
        ".moai/config/sections/system.yaml",
    ] {
        let mut receipt = original.clone();
        receipt["restored"]
            .as_array_mut()
            .unwrap()
            .push(json!({"path": forged, "sha256": sha(b"x")}));
        fs::write(&path, receipt.to_string()).unwrap();
        let rp = revert_plan(&fx, &backup);
        assert_eq!(rp["ok"], json!(false), "{forged}: {rp}");
    }
    fs::write(&path, original.to_string()).unwrap();
    let rp = revert_plan(&fx, &backup);
    assert_eq!(rp["ok"], json!(true), "the unforged receipt reads: {rp}");
}

// ---- SPEC-20261214-go-state-tracked-restores: the apply deletes no file git tracks ----

use moai_cli::state_root::{EARLIER_PROJECT_DIR, MOAI_DIR};

/// The Go tool's marker files and update lock (under the state folder): never restored, so they
/// stay in the backup alone.
const TRACKED_RESTORE_MARKERS: [&str; 4] = [
    ".update.lock",
    "config/config.yaml",
    "config/sections/system.yaml",
    "manifest.json",
];

/// `rel` under the state folder, named through the library's constant.
fn under(rel: &str) -> String {
    format!("{MOAI_DIR}/{rel}")
}

/// A temporary HOME beside the project, so neither the binary nor its git reads the user's.
fn tracked_restore_home(fx: &Fx) -> String {
    let home = fx.root.parent().unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    home.to_str().unwrap().to_string()
}

fn tracked_restore_plan(fx: &Fx) -> Value {
    let home = tracked_restore_home(fx);
    let v = call_env(
        &["go-state-plan", fx.root.to_str().unwrap()],
        &[("HOME", &home)],
    );
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn tracked_restore_apply(fx: &Fx, plan: &Value) -> Value {
    let home = tracked_restore_home(fx);
    apply_env(
        fx,
        plan["plan_digest"].as_str().unwrap(),
        &[("HOME", &home)],
    )
}

/// `git init` and one commit of `paths`, added past any ignore rule.
fn tracked_restore_commit(fx: &Fx, paths: &[&str]) {
    git_here(fx, &["init", "-q", "-b", "main"]);
    let mut add = vec!["add", "-f", "--"];
    add.extend_from_slice(paths);
    git_here(fx, &add);
    git_here(
        fx,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-q",
            "-m",
            "init",
        ],
    );
}

/// Every entry under the state folder with its bytes.
fn tracked_restore_go_tree(fx: &Fx) -> Vec<(PathBuf, Vec<u8>)> {
    let moai = fx.root.join(MOAI_DIR);
    fx.tree()
        .into_iter()
        .filter(|(p, _)| p.starts_with(&moai))
        .collect()
}

/// A Go project with one proven `.claude/` file, so an apply has work beside the folder.
fn tracked_restore_held_fixture() -> Fx {
    let mut fx = Fx::new();
    fx.deployed(".claude/workflows/w.md", "# w\n");
    fx.write(&under("specs/SPEC-1/spec.md"), "# spec\n");
    fx.manifest();
    fx
}

/// The folder's item stays, its reason is also a warning, no restore row is planned and an apply
/// changes nothing under the folder while the proven `.claude/` file still moves. Returns the
/// reason.
fn tracked_restore_assert_held(fx: &Fx) -> String {
    let p = tracked_restore_plan(fx);
    let (act, reason) = action(&p, MOAI_DIR);
    assert_eq!(act, "leave", "{p}");
    assert!(
        p["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w == reason),
        "the hold is a warning too: {p}"
    );
    assert_eq!(p["restores"], json!([]), "{p}");
    let before = tracked_restore_go_tree(fx);
    let v = tracked_restore_apply(fx, &p);
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(tracked_restore_go_tree(fx), before, "{v}");
    assert!(!fx.root.join(".claude/workflows/w.md").exists(), "{v}");
    reason.to_string()
}

/// AC-1 (REQ-1, REQ-6): after the apply every committed file but the named Go markers has the
/// same bytes at the same path, whatever the Go manifest records or the file says, and git sees
/// a deletion for the markers alone.
#[test]
fn tracked_restore_apply_keeps_every_committed_file_in_place() {
    let mut fx = Fx::new();
    for rel in [
        "README.md",
        "decisions/d1.md",
        "evolution/log.md",
        "policies/core/a.md",
    ] {
        fx.deployed(&under(rel), "# recorded\n");
    }
    fx.write(
        &under("specs/SPEC-1/spec.md"),
        "---\nid: SPEC-1\n---\nThe token budget and its key.\n",
    );
    fx.write(
        &under("specs/SPEC-2/spec.md"),
        "---\nid: SPEC-2\n---\nSet a=b.\n",
    );
    fx.write(
        &under("specs/SPEC-3/spec.md"),
        "---\nid: SPEC-3\n---\ngrep 'a\\|b'\n",
    );
    fx.write(&under("design/cfg.yaml"), "api_key: not-a-real-key\n");
    fx.write(&under("config/config.yaml"), "go: true\n");
    fx.write(
        &under("config/sections/system.yaml"),
        "moai:\n  version: v3\n",
    );
    fx.write(&under(".update.lock"), "{\"pid\":1}\n");
    fx.manifest();
    let kept = [
        "README.md",
        "decisions/d1.md",
        "evolution/log.md",
        "specs/SPEC-1/spec.md",
        "specs/SPEC-2/spec.md",
        "specs/SPEC-3/spec.md",
        "design/cfg.yaml",
    ]
    .map(under);
    let markers = TRACKED_RESTORE_MARKERS.map(under);
    // `policies/core/a.md` is recorded and not tracked: it stays in the backup as before.
    let committed: Vec<&str> = kept.iter().chain(&markers).map(String::as_str).collect();
    tracked_restore_commit(&fx, &committed);
    let bodies: Vec<Vec<u8>> = kept
        .iter()
        .map(|rel| fs::read(fx.root.join(rel)).unwrap())
        .collect();

    let p = tracked_restore_plan(&fx);
    assert_eq!(action(&p, MOAI_DIR).0, "move", "{p}");
    assert!(
        !has_restore_row(&p, ".moai-backup/policies/core/a.md"),
        "{p}"
    );
    let v = tracked_restore_apply(&fx, &p);
    assert_eq!(v["ok"], json!(true), "{v}");
    for (rel, body) in kept.iter().zip(bodies) {
        assert_eq!(
            fs::read(fx.root.join(rel)).ok(),
            Some(body),
            "{rel} is not as committed"
        );
    }
    let status = common::git::git_raw(&fx.root, &["status", "--porcelain", "--", MOAI_DIR]);
    assert!(status.success, "{}", status.stderr);
    let changed: Vec<&str> = status
        .stdout
        .lines()
        .filter(|l| !l.starts_with("??"))
        .collect();
    let expected = markers.each_ref().map(|m| format!(" D {m}"));
    assert_eq!(changed, expected, "{}", status.stdout);
    // The preview had named each file the apply takes out of the work tree.
    let warnings = p["warnings"].to_string();
    for marker in &markers {
        assert!(warnings.contains(marker.as_str()), "{marker}: {warnings}");
    }
}

/// The other direction of the hold: a tracked file in the receipts folder rides with its
/// rename, one already gone from the work tree has nothing to lose, and one whose target exists
/// is a conflict that stops the whole apply. None of them holds the folder.
#[test]
fn tracked_restore_files_the_apply_cannot_lose_do_not_hold_the_folder() {
    let fx = tracked_restore_held_fixture();
    fx.write(&under("receipts/r.json"), "{}\n");
    fx.write(&under("design/gone.md"), "# gone\n");
    tracked_restore_commit(&fx, &[MOAI_DIR]);
    fs::remove_file(fx.root.join(under("design/gone.md"))).unwrap();
    let p = tracked_restore_plan(&fx);
    assert_eq!(action(&p, MOAI_DIR).0, "move", "{p}");
    let v = tracked_restore_apply(&fx, &p);
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(
        fs::read_to_string(fx.root.join(under("receipts/r.json"))).unwrap(),
        "{}\n"
    );

    let fx = tracked_restore_held_fixture();
    fx.write(&under("decisions/d.md"), "# go\n");
    fx.write(
        &format!("{EARLIER_PROJECT_DIR}/decisions/d.md"),
        "# already here\n",
    );
    tracked_restore_commit(&fx, &[MOAI_DIR]);
    let p = tracked_restore_plan(&fx);
    assert_eq!(action(&p, MOAI_DIR).0, "move", "{p}");
    assert_eq!(
        restore_action(&p, ".moai-backup/decisions/d.md"),
        "conflict",
        "{p}"
    );
    let before = fx.tree();
    let v = tracked_restore_apply(&fx, &p);
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(fx.tree(), before);
}

/// AC-2 (REQ-2): a tracked file that cannot be given a copy row keeps the folder where it is,
/// with its path and the cause in the reason.
#[test]
fn tracked_restore_a_tracked_file_that_cannot_be_copied_keeps_the_folder() {
    type Step = fn(&Fx);
    let nothing: Step = |_| {};
    let cases: [(&str, &str, Step, Step); 7] = [
        (
            "design/.env.local",
            "secret name",
            |fx| fx.write(&under("design/.env.local"), "A=1\n"),
            nothing,
        ),
        (
            "specs/SPEC-1/secrets/note.md",
            "secret name",
            |fx| fx.write(&under("specs/SPEC-1/secrets/note.md"), "# n\n"),
            nothing,
        ),
        (
            "design/link.md",
            "link",
            |fx| {
                fx.write(&under("design/x.md"), "# x\n");
                symlink("x.md", fx.root.join(under("design/link.md"))).unwrap();
            },
            nothing,
        ),
        (
            "reports",
            "link",
            |fx| symlink("../elsewhere", fx.root.join(under("reports"))).unwrap(),
            nothing,
        ),
        (
            "design/big.bin",
            "file limit",
            |fx| fx.write(&under("design/big.bin"), "x"),
            |fx| {
                fs::OpenOptions::new()
                    .write(true)
                    .open(fx.root.join(under("design/big.bin")))
                    .unwrap()
                    .set_len(64 * 1024 * 1024 + 1)
                    .unwrap()
            },
        ),
        (
            "backups/old/note.md",
            "never restored",
            |fx| fx.write(&under("backups/old/note.md"), "# old\n"),
            nothing,
        ),
        // The folder of a committed file became a link after the commit.
        (
            "design/x.md",
            "link",
            |fx| fx.write(&under("design/x.md"), "# x\n"),
            |fx| {
                let outside = fx.root.join("outside");
                fs::rename(fx.root.join(under("design")), &outside).unwrap();
                symlink(&outside, fx.root.join(under("design"))).unwrap();
            },
        ),
    ];
    for (rel, cause, before_commit, after_commit) in cases {
        let path = under(rel);
        let fx = tracked_restore_held_fixture();
        before_commit(&fx);
        tracked_restore_commit(&fx, &[MOAI_DIR]);
        after_commit(&fx);
        let reason = tracked_restore_assert_held(&fx);
        assert!(
            reason.contains("1 file(s)")
                && reason.contains(&format!("{path} ("))
                && reason.contains(cause)
                && reason.contains("git rm --cached"),
            "{path}: {reason}"
        );
    }
}

/// REQ-2: a tracked file under a folder the walk cannot read is named, not dropped in silence.
#[test]
fn tracked_restore_a_tracked_file_in_an_unreadable_folder_keeps_the_folder() {
    use std::os::unix::fs::PermissionsExt;
    let fx = tracked_restore_held_fixture();
    fx.write(&under("design/x.md"), "# x\n");
    tracked_restore_commit(&fx, &[MOAI_DIR]);
    let dir = fx.root.join(under("design"));
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    let p = tracked_restore_plan(&fx);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    let (act, reason) = action(&p, MOAI_DIR);
    assert_eq!(act, "leave", "{p}");
    assert!(
        reason.contains(&format!("{} (", under("design/x.md"))),
        "{reason}"
    );
}

/// REQ-2: the reason gives the number of files and names at most 20 of them.
#[test]
fn tracked_restore_the_reason_names_at_most_twenty_files() {
    for n in [20, 21] {
        let fx = tracked_restore_held_fixture();
        for i in 0..n {
            fx.write(&under(&format!("design/.env.{i:02}")), "A=1\n");
        }
        tracked_restore_commit(&fx, &[MOAI_DIR]);
        let reason = tracked_restore_assert_held(&fx);
        assert!(
            reason.contains(&format!("{n} file(s)")),
            "{n}: the number: {reason}"
        );
        assert_eq!(
            reason.matches(&under("design/.env.")).count(),
            20,
            "{n}: {reason}"
        );
        assert_eq!(
            reason.contains("the first 20 are named"),
            n > 20,
            "{n}: {reason}"
        );
    }
}

/// AC-3 (REQ-3): a `.git` entry here or above with no readable tracked list keeps the folder.
#[test]
fn tracked_restore_an_unreadable_tracked_list_keeps_the_folder() {
    // The index git cannot read.
    let index = tracked_restore_held_fixture();
    tracked_restore_commit(&index, &[MOAI_DIR]);
    fs::write(index.root.join(".git/index"), "not an index").unwrap();
    // A `.git` file above the project that names no repository.
    let above = tracked_restore_held_fixture();
    fs::write(above.root.parent().unwrap().join(".git"), "not a gitfile\n").unwrap();
    for fx in [index, above] {
        let reason = tracked_restore_assert_held(&fx);
        assert!(
            reason.contains("could not be read") && reason.contains("git"),
            "{reason}"
        );
    }
}

/// AC-4 (REQ-4): an untracked SPEC document is refused for what it says, never for its shape;
/// a config file under `specs/` keeps the shape check.
#[test]
fn tracked_restore_an_untracked_spec_document_is_judged_by_content_not_shape() {
    let fx = movable_fixture();
    fx.write(
        &under("specs/SPEC-2/spec.md"),
        "---\nid: SPEC-2\n---\nSet a=b, then grep 'a\\|b'.\n",
    );
    fx.write(
        &under("specs/SPEC-3/spec.md"),
        "---\nid: SPEC-3\n---\napi_key=sk-live-0123456789abcdef\n",
    );
    // The word only shows once the JSON escape is decoded.
    fx.write(
        &under("specs/SPEC-4/spec.md"),
        "{\"api_\\u006bey\": \"sk-live-0123456789abcdef\"}\n",
    );
    fx.write(&under("specs/SPEC-5/conf.yaml"), "a=b\n");
    // The same through a TOML escape.
    fx.write(
        &under("specs/SPEC-6/spec.md"),
        "\"api_\\u006bey\" = \"sk-live-0123456789abcdef\"\n",
    );
    let p = tracked_restore_plan(&fx);
    for (spec, want) in [
        ("SPEC-2/spec.md", "copy"),
        ("SPEC-3/spec.md", "excluded_secret"),
        ("SPEC-4/spec.md", "excluded_secret"),
        ("SPEC-5/conf.yaml", "excluded_unclassifiable"),
        ("SPEC-6/spec.md", "excluded_secret"),
    ] {
        assert_eq!(
            restore_action(&p, &format!(".moai-backup/specs/{spec}")),
            want,
            "{spec}: {p}"
        );
    }
}

/// AC-5 (REQ-5): the warnings give the number of rows that are not copied, for each action,
/// whether the folder moves or is held.
#[test]
fn tracked_restore_warnings_count_the_rows_not_copied() {
    let fx = movable_fixture();
    fx.write(&under("design/.env.local"), "A=1\n");
    fx.write(&under("design/.env.other"), "A=1\n");
    symlink("nowhere", fx.root.join(under("design/link.md"))).unwrap();
    let p = tracked_restore_plan(&fx);
    assert_eq!(action(&p, MOAI_DIR).0, "move", "{p}");
    let warnings = p["warnings"].to_string();
    // Rows that are copied are not counted, so no action stands before the first one.
    assert!(
        warnings.contains("not copied, by action: excluded_secret 2, leave_link 1"),
        "{warnings}"
    );
    tracked_restore_commit(&fx, &[MOAI_DIR]);
    let p = tracked_restore_plan(&fx);
    assert_eq!(action(&p, MOAI_DIR).0, "leave", "{p}");
    let warnings = p["warnings"].to_string();
    assert!(warnings.contains("excluded_secret 2"), "{warnings}");
}

/// REQ-6: a file the index holds under the state folder spelled in another letter case (`.MoAI/`)
/// is tracked all the same: the folder is held and the file stays. The fixture pins
/// `core.ignorecase` off and writes the index entry by plumbing, so the answer does not depend on
/// the file system the test runs on.
#[test]
fn tracked_kept_an_index_path_in_another_letter_case_holds_the_folder() {
    let fx = tracked_restore_held_fixture();
    fx.write(&under("design/.env.00"), "A=1\n");
    git_here(&fx, &["init", "-q", "-b", "main"]);
    git_here(&fx, &["config", "core.ignorecase", "false"]);
    let blob = common::git::git_raw(
        &fx.root,
        &["hash-object", "-w", "--", &under("design/.env.00")],
    );
    assert!(blob.success, "{}", blob.stderr);
    let entry = format!("100644,{},.MoAI/design/.env.00", blob.stdout.trim());
    git_here(&fx, &["update-index", "--add", "--cacheinfo", &entry]);
    let reason = tracked_restore_assert_held(&fx);
    assert!(reason.contains(&under("design/.env.00")), "{reason}");
}

/// REQ-5: the program the repository names as `core.fsmonitor` is not run by the plan or the
/// apply, which read the tracked list.
#[test]
fn tracked_kept_the_go_state_plan_and_apply_run_no_fsmonitor_program() {
    use std::os::unix::fs::PermissionsExt;
    let fx = tracked_restore_held_fixture();
    fx.write(&under("design/.env.00"), "A=1\n");
    tracked_restore_commit(&fx, &[MOAI_DIR]);
    let base = fx.root.parent().unwrap();
    let marker = base.join("fsmonitor-ran");
    let program = base.join("fsmonitor.sh");
    // The program writes the command line of the git that started it, so a failure names the call.
    let script = format!(
        "#!/bin/sh\nps -o command= -p $PPID >> '{}'\n",
        marker.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    git_here(
        &fx,
        &["config", "core.fsmonitor", program.to_str().unwrap()],
    );
    // The control: this git does run the program for a plain `ls-files`.
    git_here(&fx, &["ls-files"]);
    assert!(marker.is_file(), "the fixture's program never runs");
    fs::remove_file(&marker).unwrap();

    let p = tracked_restore_plan(&fx);
    assert_eq!(action(&p, MOAI_DIR).0, "leave", "{p}");
    assert!(
        !marker.exists(),
        "REQ-5: the plan ran the program: {}",
        fs::read_to_string(&marker).unwrap_or_default()
    );
    let v = tracked_restore_apply(&fx, &p);
    assert_eq!(v["ok"], json!(true), "{v}");
    assert!(
        !marker.exists(),
        "REQ-5: the apply ran the program: {}",
        fs::read_to_string(&marker).unwrap_or_default()
    );
}
