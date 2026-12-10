//! UPDATE fixtures (04-B #1999). New-file discipline: existing test files are untouched.
//! Packages and projections are built at RUNTIME inside temporary directories — a
//! committed fixture directory would be dropped by the repo `.gitignore` (which excludes
//! `.claude/` and `.moai/` at every depth) and tests never touch the real user home.

#![cfg(unix)]

mod common;
use common::CleanEnv;
use moai_cli::tree_digest;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;

fn write_pkg(dir: &Path, files: &[(&str, &str)]) {
    for (rel, body) in files {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
}

fn skill_md(body: &str) -> String {
    format!("---\nname: moai\ndescription: fixture package\n---\n# MoAI\n{body}\n")
}

fn stage_v1() -> Vec<(&'static str, String)> {
    vec![
        ("SKILL.md", skill_md("body v1")),
        ("references/routes.json", "{\"routes\":1}\n".into()),
        ("workflows/update.md", "# UPDATE\nv1\n".into()),
    ]
}

fn stage_v2() -> Vec<(&'static str, String)> {
    vec![
        ("SKILL.md", skill_md("body v2")),
        ("references/routes.json", "{\"routes\":1}\n".into()), // unchanged template
        ("workflows/update.md", "# UPDATE\nv2\n".into()),
        ("workflows/new.md", "# NEW\nadded in v2\n".into()),
    ]
}

fn stage_v3() -> Vec<(&'static str, String)> {
    // Drops both workflows files (remove_blocked) and keeps routes.json byte-identical
    // to v1/v2 (preserved), changing only SKILL.md.
    vec![
        ("SKILL.md", skill_md("body v3")),
        ("references/routes.json", "{\"routes\":1}\n".into()),
    ]
}

fn setup() -> (TempDir, PathBuf, PathBuf, PathBuf, PathBuf) {
    let root = TempDir::new().unwrap();
    let rootp = root.path().to_path_buf();
    let home = rootp.join("home");
    fs::create_dir_all(&home).unwrap();
    // Fake Go-generation state in the same home: update must never touch it.
    fs::create_dir_all(home.join(".moai/cache")).unwrap();
    fs::write(home.join(".moai/config.yaml"), "generation: go\n").unwrap();
    fs::write(home.join(".moai/cache/blob"), b"go state bytes").unwrap();
    let stage1 = rootp.join("stage-v1");
    let stage2 = rootp.join("stage-v2");
    let stage3 = rootp.join("stage-v3");
    write_pkg(
        &stage1,
        &stage_v1()
            .iter()
            .map(|(a, b)| (*a, b.as_str()))
            .collect::<Vec<_>>(),
    );
    write_pkg(
        &stage2,
        &stage_v2()
            .iter()
            .map(|(a, b)| (*a, b.as_str()))
            .collect::<Vec<_>>(),
    );
    write_pkg(
        &stage3,
        &stage_v3()
            .iter()
            .map(|(a, b)| (*a, b.as_str()))
            .collect::<Vec<_>>(),
    );
    (root, home, stage1, stage2, stage3)
}

fn run_cli(args: &[&str], stdin: Option<&Value>) -> std::process::Output {
    let mut child = Command::new(EXE)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pipe = child.stdin.take().unwrap();
    match stdin {
        Some(v) => {
            let mut pipe = pipe;
            let data = v.to_string();
            match pipe.write_all(data.as_bytes()) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
                Err(e) => panic!("stdin write failed: {e}"),
            }
        }
        None => drop(pipe),
    }
    child.wait_with_output().unwrap()
}

fn ok_result(out: &std::process::Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout).expect("envelope JSON on stdout");
    assert_eq!(
        v["ok"],
        json!(true),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    v["result"].clone()
}

fn envelope(out: &std::process::Output) -> Value {
    serde_json::from_slice(&out.stdout).expect("envelope JSON on stdout")
}

fn plan_via_cli(home: &Path, stage: &Path) -> (Value, std::process::Output) {
    let out = run_cli(
        &[
            "update-plan",
            home.to_str().unwrap(),
            stage.to_str().unwrap(),
        ],
        None,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result = ok_result(&out);
    (result.clone(), out)
}

fn apply_via_cli(
    home: &Path,
    stage: &Path,
    plan: &Value,
    digest: &str,
    permission: &str,
) -> std::process::Output {
    run_cli(
        &[
            "update-apply",
            home.to_str().unwrap(),
            stage.to_str().unwrap(),
            "--plan-digest",
            digest,
            "--permission-reference",
            permission,
        ],
        Some(plan),
    )
}

fn apply_ok(home: &Path, stage: &Path, plan: &Value, digest: &str) -> Value {
    let out = apply_via_cli(home, stage, plan, digest, "fixture-approved");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    ok_result(&out)
}

fn host<'a>(result: &'a Value, name: &str) -> &'a Value {
    result["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["host"] == json!(name))
        .expect("host entry")
}

fn plan_action(plan: &Value, host_name: &str, path: &str) -> String {
    plan["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["host"] == json!(host_name))
        .unwrap()["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == json!(path))
        .map(|f| f["action"].as_str().unwrap().to_string())
        .unwrap_or_else(|| format!("missing {host_name}/{path}"))
}

/// The Go state of this HOME. Update records its receipts under `installations/` in the same
/// folder, so that one entry is left out; the files the fixture wrote as Go state must still
/// hold the bytes it wrote.
fn go_digest(home: &Path) -> String {
    let moai = home.join(".moai");
    assert_eq!(
        fs::read(moai.join("config.yaml")).unwrap(),
        b"generation: go\n"
    );
    assert_eq!(
        fs::read(moai.join("cache/blob")).unwrap(),
        b"go state bytes"
    );
    tree_digest(&moai, &["installations"]).unwrap()
}

fn projection_digest(home: &Path, host: &str) -> String {
    assert_eq!(
        host, "claude",
        "the update writes the Claude projection only"
    );
    moai_cli::package_digest(&home.join(".claude/skills/moai")).unwrap()
}

fn receipts_dir(home: &Path) -> PathBuf {
    let installations = moai_cli::home_root::path(home).join("installations");
    let mut entries: Vec<PathBuf> = fs::read_dir(&installations)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    assert_eq!(entries.len(), 1, "one installation id directory");
    entries.pop().unwrap().join("hosts/moai")
}

fn receipt_value(home: &Path, host: &str) -> Value {
    let path = receipts_dir(home).join(format!("{host}.json"));
    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap()
}

/// AC-04B-01: `update-plan` computes per-file three-way actions over the Claude projection and
/// writes nothing (tree digest identical); the fake Go state is untouched; a Codex projection
/// that is already there is not planned and not read.
#[test]
fn update_plan_is_read_only_and_covers_the_claude_host() {
    let (_root, home, stage1, _s2, _s3) = setup();
    // Pre-existing projections: claude has one user-modified file and the rest of v1; a Codex
    // copy that matches v1 byte for byte is left out of the plan. No receipts exist yet, so the
    // user-modified file (baseline=None, current≠new) plans as a conflict.
    let claude = home.join(".claude/skills/moai");
    let codex = home.join(".agents/skills/moai");
    let v1: Vec<(&str, String)> = stage_v1();
    write_pkg(&claude, &[("SKILL.md", &skill_md("user edited locally"))]);
    write_pkg(
        &claude,
        &v1.iter()
            .filter(|(a, _)| *a != "SKILL.md")
            .map(|(a, b)| (*a, b.as_str()))
            .collect::<Vec<_>>(),
    );
    write_pkg(
        &codex,
        &v1.iter().map(|(a, b)| (*a, b.as_str())).collect::<Vec<_>>(),
    );

    let before = tree_digest(home.as_path(), &[]).unwrap();
    let (plan, out) = plan_via_cli(&home, &stage1);
    assert_eq!(envelope(&out)["operation"], json!("update.plan"));
    assert_eq!(envelope(&out)["protocol_version"], json!(1));

    assert_eq!(plan["hosts"].as_array().unwrap().len(), 1);
    assert_eq!(plan["scope"], json!(["claude"]));
    assert_eq!(plan["protocol_range"], json!({"min": 1, "max": 1}));
    assert_eq!(plan["source_version"], json!(null));
    assert!(!plan["plan_digest"].as_str().unwrap().is_empty());

    // claude: user-edited SKILL.md with no receipt baseline is a conflict; the
    // byte-identical routes.json is unchanged.
    assert_eq!(plan_action(&plan, "claude", "SKILL.md"), "conflict");
    assert_eq!(
        plan_action(&plan, "claude", "references/routes.json"),
        "unchanged"
    );
    // The Codex copy is not a host of the plan.
    assert!(plan["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .all(|h| h["host"] == json!("claude")));
    // Nothing to write anywhere: no expected hashes, no rollback manifest.
    assert_eq!(plan["expected_file_hashes"], json!([]));
    assert_eq!(plan["rollback_manifest"], json!([]));

    assert_eq!(
        tree_digest(home.as_path(), &[]).unwrap(),
        before,
        "update-plan must be read-only"
    );
}

/// AC-04B-02: applying makes the Claude projection's package digest equal the staged package
/// digest and leaves a committed receipt; no Codex projection is written.
#[test]
fn update_apply_matches_package_digest_for_the_claude_host() {
    let (_root, home, stage1, _s2, _s3) = setup();
    let go_before = go_digest(&home);
    let (plan, _) = plan_via_cli(&home, &stage1);
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let result = apply_ok(&home, &stage1, &plan, &digest);

    assert_eq!(result["status"], json!("applied"));
    assert_eq!(result["package_digest"], plan["package_digest"]);
    assert_eq!(result["host_loaded"], json!(false));
    assert_eq!(result["execution_verified"], json!("not_run"));
    assert_eq!(result["hosts"].as_array().unwrap().len(), 1);
    assert!(
        !home.join(".agents").exists(),
        "no Codex projection is written"
    );
    let h = host(&result, "claude");
    assert_eq!(h["status"], json!("applied"));
    assert_eq!(h["receipt_status"], json!("committed"));
    assert!(h["files"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["published"] == json!(true)));
    assert_eq!(
        projection_digest(&home, "claude"),
        moai_cli::package_digest(&stage1).unwrap(),
        "claude projection digest must match the staged package"
    );
    // Independent copies, not symlinks (REQ-04B-08).
    let skill = home.join(".claude/skills/moai/SKILL.md");
    assert!(fs::symlink_metadata(&skill).unwrap().is_file());
    // reload_required with its documented basis (REQ-04B-06).
    let claude = host(&result, "claude");
    assert_eq!(claude["reload_required"], json!("yes"));
    assert!(claude["reload_basis"]
        .as_str()
        .unwrap()
        .contains("/reload-skills"));

    // Committed receipt under the install id.
    let dir = receipts_dir(&home);
    let receipt: Value =
        serde_json::from_slice(&fs::read(dir.join("claude.json")).unwrap()).unwrap();
    assert_eq!(receipt["status"], json!("committed"));
    assert_eq!(receipt["operation"], json!("update.apply"));
    assert_eq!(receipt["package_digest"], plan["package_digest"]);
    assert!(receipt["owned"].as_array().unwrap().len() >= 3);
    assert_eq!(go_digest(&home), go_before, "Go state untouched");
}

/// AC-04B-03: a user edit is preserved per file — conflict when the template also
/// changed, preserved when it did not; user-added files are never touched; a file the
/// new package drops is remove_blocked, never deleted. Other files apply.
#[test]
fn update_preserves_user_edits_and_reports_conflict_per_file() {
    let (_root, home, stage1, stage2, stage3) = setup();
    // First apply establishes receipts (the baseline).
    let (p1, _) = plan_via_cli(&home, &stage1);
    apply_ok(&home, &stage1, &p1, p1["plan_digest"].as_str().unwrap());

    // User edits one projected file and adds a private file on the claude host.
    let update_md = home.join(".claude/skills/moai/workflows/update.md");
    fs::write(&update_md, "# UPDATE\nv1\nUSER EDIT\n").unwrap();
    fs::write(
        home.join(".claude/skills/moai/references/extra.md"),
        "mine\n",
    )
    .unwrap();

    let (p2, _) = plan_via_cli(&home, &stage2);
    assert_eq!(plan_action(&p2, "claude", "SKILL.md"), "update");
    assert_eq!(
        plan_action(&p2, "claude", "workflows/update.md"),
        "conflict"
    );
    assert_eq!(
        plan_action(&p2, "claude", "references/routes.json"),
        "unchanged"
    );
    assert_eq!(
        plan_action(&p2, "claude", "references/extra.md"),
        "preserved"
    );
    assert_eq!(plan_action(&p2, "claude", "workflows/new.md"), "create");

    let r2 = apply_ok(&home, &stage2, &p2, p2["plan_digest"].as_str().unwrap());
    assert_eq!(r2["status"], json!("applied"));
    let claude_update_md = fs::read_to_string(&update_md).unwrap();
    assert!(claude_update_md.contains("USER EDIT"), "user edit kept");
    assert!(
        !claude_update_md.contains("v2"),
        "conflicted file not overwritten"
    );
    assert_eq!(
        fs::read_to_string(home.join(".claude/skills/moai/SKILL.md")).unwrap(),
        stage_v2()[0].1,
        "non-conflicted file applied"
    );
    assert_eq!(
        fs::read_to_string(home.join(".claude/skills/moai/references/extra.md")).unwrap(),
        "mine\n",
        "user file preserved"
    );

    // Template unchanged + user edited: preserved (routes.json user edit, v3 keeps it).
    fs::write(
        home.join(".claude/skills/moai/references/routes.json"),
        "{\"routes\": mine}\n",
    )
    .unwrap();
    let (p3, _) = plan_via_cli(&home, &stage3);
    assert_eq!(
        plan_action(&p3, "claude", "references/routes.json"),
        "preserved"
    );
    assert_eq!(
        plan_action(&p3, "claude", "workflows/update.md"),
        "remove_blocked"
    );
    // SPEC-20261207-update-output D-4: a file the install record owns and nobody edited moves
    // into the backup folder, so only the edited one stays blocked.
    assert_eq!(plan_action(&p3, "claude", "workflows/new.md"), "remove");
    assert_eq!(plan_action(&p3, "claude", "SKILL.md"), "update");
    let r3 = apply_ok(&home, &stage3, &p3, p3["plan_digest"].as_str().unwrap());
    assert_eq!(r3["status"], json!("applied"));
    assert_eq!(
        fs::read_to_string(home.join(".claude/skills/moai/references/routes.json")).unwrap(),
        "{\"routes\": mine}\n",
        "template-unchanged user edit preserved"
    );
    assert!(
        home.join(".claude/skills/moai/workflows/update.md")
            .exists(),
        "dropped file kept"
    );
    assert!(
        !home.join(".claude/skills/moai/workflows/new.md").exists(),
        "the untouched dropped file moved into the backup folder"
    );
    assert_eq!(
        fs::read_to_string(home.join(".claude/skills/moai/SKILL.md")).unwrap(),
        stage_v3()[0].1,
    );
}

/// AC-04B-04: re-running the same package reports every host unchanged with a
/// byte-identical projection tree.
#[test]
fn update_rerun_is_unchanged_diff_zero() {
    let (_root, home, stage1, _s2, _s3) = setup();
    let (p1, _) = plan_via_cli(&home, &stage1);
    apply_ok(&home, &stage1, &p1, p1["plan_digest"].as_str().unwrap());

    let claude_before = tree_digest(&home.join(".claude"), &[]).unwrap();
    let (p2, _) = plan_via_cli(&home, &stage1);
    assert_eq!(plan_action(&p2, "claude", "SKILL.md"), "unchanged");
    assert_eq!(p2["expected_file_hashes"], json!([]));
    let r2 = apply_ok(&home, &stage1, &p2, p2["plan_digest"].as_str().unwrap());
    assert_eq!(r2["status"], json!("unchanged"));
    let h = host(&r2, "claude");
    assert_eq!(h["status"], json!("unchanged"));
    assert_eq!(h["reload_required"], json!("no"));
    assert_eq!(
        tree_digest(&home.join(".claude"), &[]).unwrap(),
        claude_before
    );
    assert!(!home.join(".agents").exists());
}

/// AC-04B-05: stale digests, tampered plans, replays under another HOME and symlinked
/// projections are refused with zero writes.
#[test]
fn update_apply_rejects_stale_tampered_replayed_and_symlinked() {
    let (_root, home, stage1, stage2, _s3) = setup();
    // Establish a committed state first.
    let (p1, _) = plan_via_cli(&home, &stage1);
    apply_ok(&home, &stage1, &p1, p1["plan_digest"].as_str().unwrap());
    let before = tree_digest(&home.join(".claude"), &[]).unwrap();

    // (a) wrong plan digest.
    let (pv2, _) = plan_via_cli(&home, &stage2);
    let out = apply_via_cli(&home, &stage2, &pv2, "sha256:deadbeef", "fixture-approved");
    assert!(!out.status.success());
    assert_eq!(envelope(&out)["error"]["kind"], json!("stale_plan"));
    assert_eq!(tree_digest(&home.join(".claude"), &[]).unwrap(), before);

    // (b) tampered plan body.
    let mut tampered = pv2.clone();
    tampered["target_version"] = json!("9.9.9");
    let out = apply_via_cli(
        &home,
        &stage2,
        &tampered,
        pv2["plan_digest"].as_str().unwrap(),
        "fixture-approved",
    );
    assert!(!out.status.success());
    assert_eq!(envelope(&out)["error"]["kind"], json!("stale_plan"));
    assert_eq!(tree_digest(&home.join(".claude"), &[]).unwrap(), before);

    // (c) missing permission reference.
    let out = apply_via_cli(
        &home,
        &stage2,
        &pv2,
        pv2["plan_digest"].as_str().unwrap(),
        "placeholder",
    );
    assert!(!out.status.success());
    assert_eq!(
        envelope(&out)["error"]["kind"],
        json!("permission_reference_missing")
    );

    // (d) replay under another HOME.
    let other = TempDir::new().unwrap();
    let other_home = other.path().join("home");
    fs::create_dir_all(&other_home).unwrap();
    let out = apply_via_cli(
        &other_home,
        &stage2,
        &pv2,
        pv2["plan_digest"].as_str().unwrap(),
        "fixture-approved",
    );
    assert!(
        !out.status.success(),
        "a plan bound to one HOME cannot be replayed in another"
    );
    assert!(
        !other_home.join(".claude").exists(),
        "no writes in the replayed HOME"
    );

    // (e) symlinked projection: blocked, never followed.
    let third = TempDir::new().unwrap();
    let home3 = third.path().join("home");
    fs::create_dir_all(home3.join(".claude")).unwrap();
    let outside = third.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, home3.join(".claude/skills")).unwrap();
    fs::write(outside.join("keep.txt"), b"do not touch").unwrap();
    let (p3, _) = plan_via_cli(&home3, &stage1);
    let claude = p3["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["host"] == json!("claude"))
        .unwrap();
    assert_eq!(claude["preflight"], json!("blocked"));
    assert!(claude["blocked_reason"]
        .as_str()
        .unwrap()
        .contains("symlink"));
    let r3 = apply_ok(&home3, &stage1, &p3, p3["plan_digest"].as_str().unwrap());
    assert_eq!(host(&r3, "claude")["status"], json!("blocked"));
    assert_eq!(host(&r3, "claude")["reload_required"], json!("no"));
    assert_eq!(
        fs::read(outside.join("keep.txt")).unwrap(),
        b"do not touch",
        "symlink target untouched"
    );
    assert!(!home3.join(".agents").exists(), "no other host is written");
}

/// AC-04B-06: per-host results carry reload_required, host_loaded=false and
/// execution_verified=not_run; a mid-apply failure on the host leaves the whole run
/// `partial` with the failed receipt pending.
#[test]
fn update_result_reports_a_failed_host_and_its_pending_receipt() {
    let (_root, home, stage1, stage2, _s3) = setup();
    let (p1, _) = plan_via_cli(&home, &stage1);
    apply_ok(&home, &stage1, &p1, p1["plan_digest"].as_str().unwrap());

    // Sabotage the claude projection for a deterministic mid-apply failure: the
    // `workflows` path becomes a plain file, so creating workflows/new.md fails inside
    // step (b) — after the pending receipt was written.
    let claude_dir = home.join(".claude/skills/moai");
    fs::remove_dir_all(claude_dir.join("workflows")).unwrap();
    fs::write(claude_dir.join("workflows"), b"not a directory\n").unwrap();

    let (p2, _) = plan_via_cli(&home, &stage2);
    let r2 = apply_ok(&home, &stage2, &p2, p2["plan_digest"].as_str().unwrap());
    assert_eq!(
        r2["status"],
        json!("partial"),
        "a failed host makes the run partial"
    );
    assert_eq!(r2["host_loaded"], json!(false));
    assert_eq!(r2["execution_verified"], json!("not_run"));

    let claude = host(&r2, "claude");
    assert_eq!(claude["status"], json!("failed"));
    assert_eq!(
        claude["receipt_status"],
        json!("pending"),
        "failed host keeps the pending receipt"
    );
    let errored = claude["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["error"] != json!(null))
        .expect("the failing file carries the error");
    assert_eq!(errored["published"], json!(false));

    let receipt = receipt_value(&home, "claude");
    assert_eq!(receipt["status"], json!("pending"));
    // The pending receipt keeps the PRE-apply ownership manifest, so the partially
    // published state surfaces as a per-file conflict on the next plan, never as a
    // silent overwrite.
    let (p3, _) = plan_via_cli(&home, &stage2);
    let claude_plan = p3["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["host"] == json!("claude"))
        .unwrap();
    // REQ-04C-04 (04-C #2000): the pending host takes no new apply until recovery-plan /
    // recovery-apply resolves it; it is blocked, never silently overwritten.
    assert_eq!(claude_plan["preflight"], json!("blocked"));
    assert_eq!(
        claude_plan["blocked_reason"],
        json!("host receipt is pending; run recovery-plan first")
    );
}

/// AC-04B-07 fixture half: the fake Go-generation `.moai/` tree in the same home is
/// byte-identical across a full plan+apply cycle. (The machine-level wrap around the
/// suite measures the real `~/.moai` and is recorded in the owned report.)
#[test]
fn update_fixture_preserves_fake_go_state() {
    let (_root, home, stage1, _s2, _s3) = setup();
    let before = go_digest(&home);
    let (p1, _) = plan_via_cli(&home, &stage1);
    apply_ok(&home, &stage1, &p1, p1["plan_digest"].as_str().unwrap());
    let (p2, _) = plan_via_cli(&home, &stage1);
    apply_ok(&home, &stage1, &p2, p2["plan_digest"].as_str().unwrap());
    assert_eq!(go_digest(&home), before);
}

/// #2286 (decision row 22): the skill package is named `moai`, the same folder name an
/// earlier-generation (Go-era) MoAI skill uses. A Go-type `skills/moai` the install
/// receipt does not own blocks the host in update-plan (never an automatic replace),
/// and update-apply leaves both Go trees byte-identical (tree digests unchanged).
#[test]
fn go_type_moai_blocks_the_install_and_stays_untouched() {
    let (_root, home, stage1, _s2, _s3) = setup();
    write_pkg(
        &home.join(".claude/skills").join("moai"),
        &[("SKILL.md", "---\nname: moai\n---\nGo body\n")],
    );
    let go_before = tree_digest(&home.join(".claude/skills/moai"), &[]).unwrap();

    let (plan, _) = plan_via_cli(&home, &stage1);
    let h = host(&plan, "claude");
    assert_eq!(h["preflight"], json!("blocked"), "claude: {h}");
    assert!(
        h["blocked_reason"]
            .as_str()
            .unwrap()
            .contains("unmanaged existing package"),
        "{h}"
    );

    let v = apply_ok(&home, &stage1, &plan, plan["plan_digest"].as_str().unwrap());
    assert_eq!(v["status"], json!("blocked"), "{v}");
    let go_after = tree_digest(&home.join(".claude/skills/moai"), &[]).unwrap();
    assert_eq!(
        go_after, go_before,
        "the Go-type moai tree must be byte-identical"
    );
}

/// Moves a fresh install into the rc-era layout (#2286 before the `moai` rename): the
/// projection roots at `skills/moai-cli` and the host receipts, marked pending, at
/// `hosts/moai-cli/`. Returns each moved root and receipt with its digest/bytes.
fn into_rc_era_layout(home: &Path, stage: &Path) -> Vec<(PathBuf, String, PathBuf, Vec<u8>)> {
    let (initial, _) = plan_via_cli(home, stage);
    apply_ok(
        home,
        stage,
        &initial,
        initial["plan_digest"].as_str().unwrap(),
    );
    let current_receipts = receipts_dir(home);
    let legacy_receipts = current_receipts.parent().unwrap().join("moai-cli");
    fs::create_dir_all(&legacy_receipts).unwrap();
    let mut legacy_state = Vec::new();
    let parent = ".claude/skills";
    let old_root = home.join(parent).join("moai-cli");
    fs::rename(home.join(parent).join("moai"), &old_root).unwrap();
    let current = current_receipts.join("claude.json");
    let legacy = legacy_receipts.join("claude.json");
    let mut receipt: Value = serde_json::from_slice(&fs::read(&current).unwrap()).unwrap();
    // Pending legacy work must not be recovered against the new, absent root.
    receipt["status"] = json!("pending");
    fs::write(&legacy, serde_json::to_vec(&receipt).unwrap()).unwrap();
    fs::remove_file(&current).unwrap();
    let old_digest = tree_digest(&old_root, &[]).unwrap();
    let legacy_bytes = fs::read(&legacy).unwrap();
    legacy_state.push((old_root, old_digest, legacy, legacy_bytes));
    legacy_state
}

/// Receipts written for the earlier `skills/moai-cli` root (namespace `hosts/moai-cli/`)
/// never supply a baseline or recovery input for the `skills/moai` root.
#[test]
fn legacy_receipts_cannot_supply_the_new_skill_baseline_or_recovery() {
    let (_root, home, stage1, stage2, _s3) = setup();
    let go_before = go_digest(&home);
    let legacy_state = into_rc_era_layout(&home, &stage1);
    let recovery = ok_result(&run_cli(&["recovery-plan", home.to_str().unwrap()], None));
    assert_eq!(host(&recovery, "claude")["receipt_status"], "none");
    let (plan, _) = plan_via_cli(&home, &stage2);
    assert_eq!(host(&plan, "claude")["blocked_reason"], Value::Null);
    for (path, _) in stage_v2() {
        assert_eq!(plan_action(&plan, "claude", path), "create");
    }
    apply_ok(&home, &stage2, &plan, plan["plan_digest"].as_str().unwrap());
    for (path, bytes) in stage_v2() {
        assert_eq!(
            fs::read(home.join(".claude/skills").join("moai").join(path)).unwrap(),
            bytes.as_bytes()
        );
    }
    assert_eq!(receipt_value(&home, "claude")["status"], "committed");
    for (root, digest, receipt, bytes) in legacy_state {
        assert_eq!(tree_digest(&root, &[]).unwrap(), digest);
        assert_eq!(fs::read(receipt).unwrap(), bytes);
    }
    assert_eq!(go_digest(&home), go_before);
}

/// A legacy `hosts/moai-cli/` receipt that lists `SKILL.md` grants no ownership over a
/// Go-era `skills/moai`: the host is blocked as an unmanaged existing package.
#[test]
fn legacy_receipts_do_not_own_a_go_era_moai_tree() {
    let (_root, home, stage1, stage2, _s3) = setup();
    let legacy_state = into_rc_era_layout(&home, &stage1);
    write_pkg(
        &home.join(".claude/skills").join("moai"),
        &[(
            "SKILL.md",
            "---\nname: moai\ndescription: go\n---\nGo body\n",
        )],
    );
    let (plan, _) = plan_via_cli(&home, &stage2);
    let h = host(&plan, "claude");
    assert_eq!(h["preflight"], json!("blocked"), "claude: {h}");
    assert!(h["blocked_reason"]
        .as_str()
        .unwrap()
        .contains("unmanaged existing package"));
    for (root, digest, receipt, bytes) in legacy_state {
        assert_eq!(tree_digest(&root, &[]).unwrap(), digest);
        assert_eq!(fs::read(receipt).unwrap(), bytes);
    }
}

/// #2696 C4b2: the first install into a HOME with no MoAI state at all makes `~/.moai` and its
/// marker before anything else; receipts live under `~/.moai`, no `~/.moai-cli` appears, and a
/// re-run plans nothing new. (`setup()`'s HOME holds a foreign `~/.moai`, so this case makes
/// an empty one of its own.)
#[test]
fn a_first_install_into_an_empty_home_starts_on_moai() {
    let (root, _home, stage1, _s2, _s3) = setup();
    let home = root.path().join("empty-home");
    fs::create_dir_all(&home).unwrap();
    let (plan, _) = plan_via_cli(&home, &stage1);
    assert!(!home.join(".moai").exists(), "a preview writes nothing");
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let result = apply_ok(&home, &stage1, &plan, &digest);
    assert_eq!(result["status"], json!("applied"), "{result}");
    let marker: Value =
        serde_json::from_slice(&fs::read(home.join(".moai/moai.json")).unwrap()).unwrap();
    assert_eq!(marker["generation"], json!("moai"), "{marker}");
    assert!(
        !home.join(".moai/moai-cli.json").exists(),
        "the earlier name is not written"
    );
    assert!(!home.join(".moai-cli").exists(), "no earlier root");
    let installations: Vec<PathBuf> = fs::read_dir(home.join(".moai/installations"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(installations.len(), 1, "{installations:?}");
    assert!(installations[0].join("hosts/moai/claude.json").is_file());
    let (again, _) = plan_via_cli(&home, &stage1);
    for f in host(&again, "claude")["files"].as_array().unwrap() {
        assert_eq!(f["action"], json!("unchanged"), "claude: {again}");
    }
}

// -------------------------------------------------------------------------------
// SPEC-20261204-update-progress-tidy AC-1 (REQ-1, REQ-2, REQ-6): the progress lines of
// `moai update` on a terminal stderr, the unchanged `--json` stdout, and the missing
// `confirm_with` of a nothing-to-apply preview. The real binary runs in a temporary HOME;
// the real HOME is never touched.

/// The progress stage lines, in the order the run performs them. English: the stderr
/// terminal's language under `LC_ALL=C`.
const STAGES: [&str; 6] = [
    "checking for updates",
    "checking the staged package",
    "planning skills, agents and rules",
    "planning the project hooks",
    "planning the git hooks",
    "scanning the state folder (tidy)",
];

/// A package folder outside HOME: a copy of the binary in a version folder with the real
/// skill package and agent sources beside it (the release layout). The HOME inside is a
/// plain folder of its own.
struct Tux {
    _tmp: TempDir,
    home: PathBuf,
    exe: PathBuf,
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_tree(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}

/// The release layout with a HOME that holds nothing yet: the first `update` has a layer
/// that writes (every skill file is a create), so a terminal run asks.
fn tux_fixture() -> Tux {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    let version = moai_cli::home_root::path(&home).join("versions/a");
    fs::create_dir_all(version.join("bin")).unwrap();
    let cli = version.join("bin/moai-cli");
    common::copy_executable(Path::new(EXE), &cli);
    let exe = version.join("bin/moai");
    fs::hard_link(&cli, &exe).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    copy_tree(&repo.join("skills/moai"), &version.join("skills/moai"));
    copy_tree(&repo.join("agents"), &version.join("agents"));
    Tux {
        _tmp: tmp,
        home,
        exe,
    }
}

/// [`tux_fixture`] after one scripted `--confirm` applied everything: the next `update` has
/// nothing to apply.
fn tux_installed() -> Tux {
    let fx = tux_fixture();
    let preview = tux_envelope(&tux_piped(&fx, &["update", "--json"]));
    let digest = preview["plan_digest"].as_str().unwrap().to_string();
    let applied = tux_envelope(&tux_piped(&fx, &["update", "--confirm", &digest, "--json"]));
    assert_eq!(applied["mode"], json!("applied"), "{applied}");
    std::thread::sleep(std::time::Duration::from_millis(1100)); // receipts carry second-resolution timestamps
    let again = tux_envelope(&tux_piped(&fx, &["update", "--json"]));
    assert_eq!(again["nothing_to_apply"], json!(true), "{again}");
    fx
}

/// `moai update` with every stream on a pipe, a clean environment and the temporary HOME.
fn tux_piped(fx: &Tux, args: &[&str]) -> std::process::Output {
    let child = Command::new(&fx.exe)
        .args(args)
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", &fx.home)
        .env("LC_ALL", "C")
        .current_dir(&fx.home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.wait_with_output().unwrap()
}

fn tux_envelope(out: &std::process::Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "envelope JSON on stdout: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// The common environment of the terminal runs: a person's terminal, English screens, no
/// colour.
fn terminal_env(mut t: common::pty::Terminal, fx: &Tux) -> common::pty::Terminal {
    t = t
        .env("PATH", common::git::path_env())
        .env("HOME", &fx.home)
        .env("LC_ALL", "C")
        .env("TERM", "xterm-256color")
        .env("NO_COLOR", "1")
        .env("COLUMNS", "200")
        .env("MOAI_LANG", "en")
        .cwd(&fx.home);
    t
}

/// AC-1 (REQ-1): a run whose stderr is a terminal prints the first progress line before the
/// preview computation begins — before the question the preview paints — and one line per
/// stage, in the run's order.
#[test]
fn a_tty_update_shows_the_first_progress_line_and_the_stage_lines_in_order() {
    let fx = tux_fixture();
    // The decline and then end of input: the end of input closes any question the model
    // stage opens after the declined one, so the run never waits for a person.
    let typed = format!("n\n{}", common::pty::END_OF_INPUT as char);
    let s = terminal_env(common::pty::Terminal::new(&fx.exe), &fx)
        .args(["update"])
        .answer(typed)
        .run();
    let text = s.text;
    let mut at = Vec::new();
    for stage in STAGES {
        at.push(
            text.find(stage)
                .unwrap_or_else(|| panic!("no `{stage}` line on the screen:\n{text}")),
        );
    }
    assert!(
        at.windows(2).all(|w| w[0] < w[1]),
        "the stage lines are out of the run's order: {at:?}:\n{text}"
    );
    // The first line came before the question, which the preview paints: the note sits in
    // the run before the preview computation.
    let question = text
        .find("[y/N]")
        .unwrap_or_else(|| panic!("the run does not ask:\n{text}"));
    assert!(
        at[0] < question,
        "the first progress line must come before the question:\n{text}"
    );
}

/// AC-1 (REQ-2): a run whose stderr is not a terminal installs no sink and writes no
/// progress line anywhere.
#[test]
fn a_non_tty_update_writes_no_progress_line() {
    let fx = tux_fixture();
    let out = tux_piped(&fx, &["update", "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    for line in STAGES {
        assert!(
            !stderr.contains(line),
            "progress on stderr: {line}: {stderr}"
        );
        assert!(!stdout.contains(line), "progress on stdout: {line}");
    }
}

/// AC-1 (REQ-2): a `--json` run's stdout is byte for byte the same with the progress sink
/// installed (terminal stderr) as without it (a pipe). The sink's lines are only on stderr.
#[test]
fn a_json_run_stdout_is_identical_with_and_without_the_progress_sink() {
    let fx = tux_fixture();
    let quiet = tux_piped(&fx, &["update", "--json"]);
    assert!(
        quiet.status.success(),
        "{}",
        String::from_utf8_lossy(&quiet.stderr)
    );
    let s = terminal_env(common::pty::Terminal::new(&fx.exe), &fx)
        .args(["update", "--json"])
        .stdin_not_a_terminal()
        .stdout_not_a_terminal()
        .run();
    assert_eq!(s.code, Some(0), "{}", s.text);
    assert!(
        s.text.contains(STAGES[0]),
        "the sink did not run on the terminal stderr:\n{}",
        s.text
    );
    assert_eq!(
        s.stdout,
        String::from_utf8_lossy(&quiet.stdout),
        "the --json stdout changed with the sink installed"
    );
}

/// AC-1 (REQ-6): a preview with nothing to apply carries no `confirm_with`; a preview with
/// something to apply still names the confirming command.
#[test]
fn a_nothing_to_apply_preview_carries_no_confirm_with() {
    let fx = tux_installed();
    let p = tux_envelope(&tux_piped(&fx, &["update", "--json"]));
    assert_eq!(p["nothing_to_apply"], json!(true), "{p}");
    assert!(
        p.get("confirm_with").is_none(),
        "confirm_with on a nothing-to-apply preview: {p}"
    );

    let fresh = tux_fixture();
    let p = tux_envelope(&tux_piped(&fresh, &["update", "--json"]));
    assert_eq!(p["nothing_to_apply"], json!(false), "{p}");
    assert!(
        p["confirm_with"]
            .as_str()
            .unwrap_or("")
            .contains("moai update --confirm"),
        "{p}"
    );
}
