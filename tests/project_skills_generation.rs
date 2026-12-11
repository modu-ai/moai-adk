//! Issue #2706 P2: `generation-plan` builds project skills `prj-<name>` from the profile's
//! interview answers into `.claude/skills/` (Claude Code), records them in
//! `manifests/generation.json` of the project state folder, never overwrites a hand edit and never claims a folder
//! it did not write. A request without project skills plans as before. The retired hosts codex and
//! omp are left out of a request: nothing is written under `.agents` for them
//! (SPEC-20261121-remove-codex-project-layer).

mod common;

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tempfile::TempDir;

/// The project's state folder, named by the resolver the product uses.
fn state(root: &Path) -> PathBuf {
    root.join(moai_cli::state_root::dir(root))
}

fn cli(args: &[&str], input: &Value) -> std::process::Output {
    let mut child = Command::new(crate::common::MOAI_BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, input.to_string().as_bytes());
    child.wait_with_output().unwrap()
}

fn result(out: &std::process::Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn decision(id: &str, value: &str, source: &str) -> Value {
    json!({"id": id, "topic": id, "value": value, "source": source, "scope": "project"})
}

fn write_profile(root: &Path, decisions: Vec<Value>) {
    let profile = json!({"schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude", "codex"],
        "interview_revision": "r1", "decisions": decisions});
    let mut bytes = serde_json::to_vec_pretty(&profile).unwrap();
    bytes.push(b'\n');
    fs::write(state(root).join("project.yaml"), bytes).unwrap();
}

fn answers() -> Vec<Value> {
    vec![
        decision("test_command", "cargo test --locked", "user"),
        decision("review_blocks", "a change without a test", "user"),
        decision("protected", "the billing module", "user"),
        decision("build_command", "HOLD", "default"),
    ]
}

fn project() -> TempDir {
    let root = TempDir::new().unwrap();
    fs::create_dir_all(root.path().join("skills/moai/workflows")).unwrap();
    fs::create_dir_all(state(root.path())).unwrap();
    write_profile(root.path(), answers());
    root
}

fn request(skills: Value) -> Value {
    let mut r = json!({"protocol_version": 1, "language": "en", "workflow_reference": "skills/moai/workflows",
        "local_file": "none", "workflow_id": "review-flow", "native_roles": [], "skill_projections": []});
    if !skills.is_null() {
        r["project_skills"] = skills;
    }
    r
}

fn plan(root: &Path, req: &Value) -> std::process::Output {
    cli(&["generation-plan", root.to_str().unwrap()], req)
}

fn apply(root: &Path, p: &Value) -> std::process::Output {
    cli(
        &[
            "generation-apply",
            root.to_str().unwrap(),
            "--plan-digest",
            p["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        p,
    )
}

fn action(p: &Value, path: &str) -> Option<String> {
    p["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == json!(path))
        .map(|f| f["action"].as_str().unwrap().to_string())
}

const CLAUDE: &str = ".claude/skills/moai-prj-checks/SKILL.md";
/// The path a Codex copy used to have; nothing is planned or written there any more.
const CODEX: &str = ".agents/skills/prj-checks/SKILL.md";

fn checks() -> Value {
    json!([{"id": "prj-checks", "purpose": "How this project is checked"}])
}

#[test]
fn a_project_skill_is_written_for_claude_only_from_the_answers() {
    let root = project();
    let r = root.path();
    let p = result(&plan(r, &request(checks())));
    assert_eq!(action(&p, CLAUDE).as_deref(), Some("create"));
    assert_eq!(action(&p, CODEX), None, "no Codex copy is planned");
    assert!(!r.join(CLAUDE).exists(), "a plan writes nothing");
    result(&apply(r, &p));
    assert!(!r.join(".agents").exists(), "no Codex copy is written");
    let text = fs::read_to_string(r.join(CLAUDE)).unwrap();
    assert!(
        text.starts_with(
            "---\nname: moai-prj-checks\ndescription: \"How this project is checked\"\n---\n"
        ),
        "{text}"
    );
    assert!(text.contains("- Run the tests: cargo test --locked"));
    assert!(text.contains("- Review always stops: a change without a test"));
    assert!(text.contains("- Never change without asking first: the billing module"));
    assert!(
        !text.contains("HOLD"),
        "an unanswered axis is never written"
    );
    let manifest: Value =
        serde_json::from_slice(&fs::read(state(r).join("manifests/generation.json")).unwrap())
            .unwrap();
    let kinds: Vec<&str> = manifest["owned_files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["path"].as_str().unwrap().contains("prj-checks"))
        .map(|f| f["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["project-skill"]);
}

#[test]
fn a_rerun_keeps_hand_edits_and_conflicts_when_both_sides_move() {
    let root = project();
    let r = root.path();
    result(&apply(r, &result(&plan(r, &request(checks())))));
    let again = result(&plan(r, &request(checks())));
    assert_eq!(action(&again, CLAUDE).as_deref(), Some("unchanged"));

    let edited = "---\nname: prj-checks\ndescription: mine\n---\n\nmine\n";
    fs::write(r.join(CLAUDE), edited).unwrap();
    let kept = result(&plan(r, &request(checks())));
    assert_eq!(action(&kept, CLAUDE).as_deref(), Some("unchanged"));
    result(&apply(r, &kept));
    assert_eq!(fs::read_to_string(r.join(CLAUDE)).unwrap(), edited);

    let mut changed = answers();
    changed[0] = decision("test_command", "cargo nextest run", "user");
    write_profile(r, changed);
    let moved = result(&plan(r, &request(checks())));
    assert_eq!(action(&moved, CLAUDE).as_deref(), Some("conflict"));
    assert!(!apply(r, &moved).status.success());
    assert_eq!(fs::read_to_string(r.join(CLAUDE)).unwrap(), edited);
}

#[test]
fn a_folder_it_did_not_write_is_never_claimed() {
    let root = project();
    let r = root.path();
    fs::create_dir_all(r.join(".claude/skills/moai-prj-checks")).unwrap();
    fs::write(r.join(CLAUDE), "someone else's skill\n").unwrap();
    let p = result(&plan(r, &request(checks())));
    assert_eq!(action(&p, CLAUDE).as_deref(), Some("conflict"));
    assert!(!apply(r, &p).status.success());
    assert_eq!(
        fs::read_to_string(r.join(CLAUDE)).unwrap(),
        "someone else's skill\n"
    );
    // A folder holding other files but no SKILL.md is someone else's too (mutation K4).
    let root = project();
    let r = root.path();
    fs::create_dir_all(r.join(".claude/skills/moai-prj-checks")).unwrap();
    fs::write(r.join(".claude/skills/moai-prj-checks/notes.md"), "notes\n").unwrap();
    let p = result(&plan(r, &request(checks())));
    assert_eq!(action(&p, CLAUDE).as_deref(), Some("conflict"));
    assert!(!r.join(CLAUDE).exists());
}

#[test]
fn names_hosts_and_hosts_list_are_checked() {
    let root = project();
    let r = root.path();
    for (skills, ok) in [
        (json!([{"id": "prj-x", "purpose": "p"}]), true),
        (json!([{"id": "checks", "purpose": "p"}]), false),
        (json!([{"id": "moai-checks", "purpose": "p"}]), false),
        (
            json!([{"id": "prj-x", "purpose": "p", "hosts": ["kiro"]}]),
            false,
        ),
        (json!([{"id": "prj-x", "purpose": ""}]), false),
        // Pre-audit 6854178087 N1: one id twice, or one host twice, is refused.
        (
            json!([{"id": "prj-x", "purpose": "p"}, {"id": "prj-x", "purpose": "q"}]),
            false,
        ),
        (
            json!([{"id": "prj-x", "purpose": "p", "hosts": ["claude", "claude"]}]),
            false,
        ),
        // A retired host is filtered out before the repeat check, never refused.
        (
            json!([{"id": "prj-x", "purpose": "p", "hosts": ["codex", "codex"]}]),
            true,
        ),
        (
            json!([{"id": "prj-x", "purpose": "p", "hosts": ["claude", "codex", "omp"]}]),
            true,
        ),
    ] {
        assert_eq!(
            plan(r, &request(skills.clone())).status.success(),
            ok,
            "{skills}"
        );
    }
    // A request that lists only a retired host reads as claude: the Claude copy is planned and
    // nothing is planned under `.agents`.
    let only_codex = result(&plan(
        r,
        &request(json!([{"id": "prj-x", "purpose": "p", "hosts": ["codex"]}])),
    ));
    assert_eq!(
        action(&only_codex, ".claude/skills/moai-prj-x/SKILL.md").as_deref(),
        Some("create")
    );
    assert_eq!(action(&only_codex, ".agents/skills/prj-x/SKILL.md"), None);
    assert_eq!(
        only_codex["request"]["project_skills"][0]["hosts"],
        json!(["claude"])
    );
}

#[test]
fn a_request_without_project_skills_plans_as_before() {
    let root = project();
    let r = root.path();
    let without = result(&plan(r, &request(Value::Null)));
    let empty = result(&plan(r, &request(json!([]))));
    assert_eq!(without["plan_digest"], empty["plan_digest"]);
    assert!(without["request"].get("project_skills").is_none());
}

fn recover(root: &Path, receipt: &str) -> std::process::Output {
    cli(
        &[
            "apply-recover",
            root.to_str().unwrap(),
            "--receipt",
            receipt,
            "--permission-reference",
            "fixture-approved",
        ],
        &json!({}),
    )
}

const EXTRA_CLAUDE: &str = ".claude/skills/moai-prj-extra/SKILL.md";

fn two() -> Value {
    json!([{"id": "prj-checks", "purpose": "How this project is checked"},
           {"id": "prj-extra", "purpose": "Another skill"}])
}

/// #2706 P2b: a project skill no longer requested is removed — only while nobody edited it,
/// with its bytes kept in the receipt so `apply-recover` restores it — and leaves the list.
#[test]
fn a_skill_no_longer_requested_is_removed_and_can_be_recovered() {
    let root = project();
    let r = root.path();
    result(&apply(r, &result(&plan(r, &request(two())))));
    let original = fs::read_to_string(r.join(EXTRA_CLAUDE)).unwrap();

    let p = result(&plan(r, &request(checks())));
    assert_eq!(action(&p, EXTRA_CLAUDE).as_deref(), Some("remove"));
    assert_eq!(action(&p, CLAUDE).as_deref(), Some("unchanged"));
    assert!(r.join(EXTRA_CLAUDE).exists(), "a plan removes nothing");
    let applied = result(&apply(r, &p));
    assert!(!r.join(EXTRA_CLAUDE).exists());
    assert!(
        !r.join(".claude/skills/moai-prj-extra").exists(),
        "the emptied folder goes too"
    );
    assert!(r.join(CLAUDE).exists());
    let manifest: Value =
        serde_json::from_slice(&fs::read(state(r).join("manifests/generation.json")).unwrap())
            .unwrap();
    assert!(
        !manifest.to_string().contains("prj-extra"),
        "the list forgets it"
    );
    // Nothing more to remove on the next plan.
    assert_eq!(
        action(&result(&plan(r, &request(checks()))), EXTRA_CLAUDE),
        None
    );

    let receipt = applied["receipt"].as_str().unwrap().to_string();
    result(&recover(r, &receipt));
    assert_eq!(fs::read_to_string(r.join(EXTRA_CLAUDE)).unwrap(), original);
}

/// An edited skill that is no longer requested is a conflict and is never removed.
#[test]
fn an_edited_skill_no_longer_requested_is_kept() {
    let root = project();
    let r = root.path();
    result(&apply(r, &result(&plan(r, &request(two())))));
    fs::write(r.join(EXTRA_CLAUDE), "my own notes\n").unwrap();
    let p = result(&plan(r, &request(checks())));
    assert_eq!(action(&p, EXTRA_CLAUDE).as_deref(), Some("conflict"));
    assert!(!apply(r, &p).status.success());
    assert_eq!(
        fs::read_to_string(r.join(EXTRA_CLAUDE)).unwrap(),
        "my own notes\n"
    );
    assert!(
        r.join(CLAUDE).exists(),
        "a refused apply removes nothing else"
    );
}

/// Pre-audit 6854178087 B1: a host folder (or any folder on the way) that is a symbolic link
/// to somewhere outside the project is never written through — the plan says conflict, apply
/// refuses, and the outside folder stays empty.
#[cfg(unix)]
#[test]
fn a_linked_host_folder_is_a_conflict_and_nothing_is_written_outside() {
    for (link, path) in [
        (".claude", CLAUDE),
        (".claude/skills", CLAUDE),
        (".claude/skills/moai-prj-checks", CLAUDE),
    ] {
        let root = project();
        let r = root.path();
        let outside = TempDir::new().unwrap();
        let at = r.join(link);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(outside.path(), &at).unwrap();
        let p = result(&plan(r, &request(checks())));
        assert_eq!(action(&p, path).as_deref(), Some("conflict"), "{link}: {p}");
        let f = p["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == json!(path))
            .unwrap();
        assert!(
            f["detail"].as_str().unwrap().contains("symbolic link"),
            "{link}: {f}"
        );
        let out = apply(r, &p);
        assert!(!out.status.success(), "{link}: apply must refuse");
        assert_eq!(
            fs::read_dir(outside.path()).unwrap().count(),
            0,
            "{link}: nothing written outside"
        );
    }
}

/// AUDIT #2778 nit (6862464116): the skill file itself replaced by a link to an outside file is
/// a conflict too — both when the answers change (an update) and when the skill is no longer
/// requested (a remove) — and the outside file keeps its bytes.
#[cfg(unix)]
#[test]
fn a_skill_file_that_became_a_link_is_a_conflict_for_update_and_remove() {
    let root = project();
    let r = root.path();
    result(&apply(r, &result(&plan(r, &request(checks())))));
    let outside = TempDir::new().unwrap();
    let target = outside.path().join("SKILL.md");
    fs::rename(r.join(CLAUDE), &target).unwrap();
    let original = fs::read(&target).unwrap();
    std::os::unix::fs::symlink(&target, r.join(CLAUDE)).unwrap();

    let mut changed = answers();
    changed[0] = decision("test_command", "cargo nextest run", "user");
    write_profile(r, changed);
    let p = result(&plan(r, &request(checks())));
    assert_eq!(action(&p, CLAUDE).as_deref(), Some("conflict"), "{p}");
    assert!(!apply(r, &p).status.success());
    assert_eq!(fs::read(&target).unwrap(), original);

    let p = result(&plan(r, &request(json!([]))));
    assert_eq!(action(&p, CLAUDE).as_deref(), Some("conflict"), "{p}");
    assert!(!apply(r, &p).status.success());
    assert_eq!(fs::read(&target).unwrap(), original);
    assert!(r
        .join(CLAUDE)
        .symlink_metadata()
        .unwrap()
        .file_type()
        .is_symlink());
}

/// Pre-audit 6854178087 N2: a purpose with `: ` keeps the frontmatter one valid value.
#[test]
fn a_purpose_with_a_colon_is_quoted_in_the_frontmatter() {
    let root = project();
    let r = root.path();
    let req = request(
        json!([{"id": "prj-checks", "purpose": "Run tests: \"cargo test\" \\ all", "hosts": ["claude"]}]),
    );
    let p = result(&plan(r, &req));
    result(&apply(r, &p));
    let text = fs::read_to_string(r.join(CLAUDE)).unwrap();
    assert!(
        text.contains("description: \"Run tests: \\\"cargo test\\\" \\\\ all\"\n"),
        "{text}"
    );
}

/// Pre-audit 6854760758 B1: removing goes through nothing that is a symbolic link, and only
/// the path the recorded kind names is ever removed; a file outside stays.
#[cfg(unix)]
#[test]
fn a_remove_never_follows_a_link_or_a_recorded_path_of_another_kind() {
    // `.claude` moved outside and linked back after apply: the outside copy stays.
    let root = project();
    let r = root.path();
    result(&apply(r, &result(&plan(r, &request(two())))));
    let outside = TempDir::new().unwrap();
    let moved = outside.path().join("claude");
    fs::rename(r.join(".claude"), &moved).unwrap();
    std::os::unix::fs::symlink(&moved, r.join(".claude")).unwrap();
    let p = result(&plan(r, &request(checks())));
    assert_eq!(action(&p, EXTRA_CLAUDE).as_deref(), Some("conflict"), "{p}");
    assert!(!apply(r, &p).status.success());
    // Joined per component: a single `skills/<id>/SKILL.md` string reads as a package
    // reference to tests/skill_references_scan.rs.
    assert!(moved
        .join("skills")
        .join("moai-prj-extra")
        .join("SKILL.md")
        .exists());

    // A recorded entry whose path is not its skill's path is never removed.
    let root = project();
    let r = root.path();
    result(&apply(r, &result(&plan(r, &request(two())))));
    fs::write(r.join("notes.md"), "keep me\n").unwrap();
    let mpath = state(r).join("manifests/generation.json");
    let text = fs::read_to_string(&mpath).unwrap();
    // The baseline is spelled exactly as the tool records it (`sha256:<hex>`), so `notes.md`
    // reads as unedited and only the path check can refuse it.
    let digest = {
        use sha2::{Digest, Sha256};
        format!("sha256:{:x}", Sha256::digest(b"keep me\n"))
    };
    let mut m: Value = serde_json::from_str(&text).unwrap();
    for f in m["owned_files"].as_array_mut().unwrap() {
        if f["path"] == json!(EXTRA_CLAUDE) {
            f["path"] = json!("notes.md");
            f["baseline_sha256"] = json!(digest);
        }
    }
    fs::write(&mpath, serde_json::to_vec_pretty(&m).unwrap()).unwrap();
    let p = result(&plan(r, &request(checks())));
    assert_eq!(action(&p, "notes.md").as_deref(), Some("conflict"), "{p}");
    let f = p["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == json!("notes.md"))
        .unwrap();
    assert!(
        f["detail"]
            .as_str()
            .unwrap()
            .contains("not the path of its skill"),
        "{f}"
    );
    assert!(!apply(r, &p).status.success());
    assert_eq!(fs::read_to_string(r.join("notes.md")).unwrap(), "keep me\n");
}

fn verify_skill() -> Value {
    json!([{"id": "prj-verify", "purpose": "How to run this project and see that it works"}])
}

const VERIFY: &str = ".claude/skills/moai-prj-verify/SKILL.md";

/// The closing sentence of a `prj-verify` body that holds a run check.
const EVIDENCE: &str = "Run it after the tests and the build. Record the command, its exit code and what you saw as the evidence; when it cannot start, record `blocked`, never a pass.";

/// Like `cli`, in a HOME of its own: the commands read no decoy of the guarded test HOME.
fn cli_in_home(args: &[&str], input: &Value, home: &Path) -> std::process::Output {
    let mut child = Command::new(crate::common::MOAI_BIN)
        .args(args)
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, input.to_string().as_bytes());
    child.wait_with_output().unwrap()
}

/// The generated `prj-verify` of a profile with these decisions, after a plan and an apply.
fn generated_verify(decisions: Vec<Value>) -> (String, String) {
    let root = project();
    let home = TempDir::new().unwrap();
    let r = root.path();
    write_profile(r, decisions);
    let dir = r.to_str().unwrap();
    let p = result(&cli_in_home(
        &["generation-plan", dir],
        &request(verify_skill()),
        home.path(),
    ));
    assert_eq!(action(&p, VERIFY).as_deref(), Some("create"));
    result(&cli_in_home(
        &[
            "generation-apply",
            dir,
            "--plan-digest",
            p["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        &p,
        home.path(),
    ));
    // The profile the skill names as its source: the state folder the profile was written to.
    let source = state(r)
        .strip_prefix(r)
        .unwrap()
        .join("project.yaml")
        .display()
        .to_string()
        // The skill names the profile with `/` on every platform.
        .replace('\\', "/");
    (fs::read_to_string(r.join(VERIFY)).unwrap(), source)
}

/// SPEC-20261128-run-check-recipe AC-3: the answer to `run_check` becomes the body of the project
/// skill with the closing evidence sentence; a detected command and a typed answer read alike, and
/// a changed `done` is written too.
#[test]
fn run_check_answers_become_the_body_of_the_verify_skill() {
    let head = "---\nname: moai-prj-verify\ndescription: \"How to run this project and see that it works\"\n---\n\n# prj-verify\n\nProject skill built from the `/moai project` interview answers; the source is";
    let (detected, source) = generated_verify(vec![
        decision("test_command", "cargo test --locked", "user"),
        decision("run_check", "npm run e2e", "repo"),
    ]);
    assert_eq!(
        detected,
        format!("{head} `{source}`.\n\n- Run the tests: cargo test --locked\n- Run the app and check it: npm run e2e\n\n{EVIDENCE}\n")
    );
    let (typed, source) = generated_verify(vec![
        decision("test_command", "cargo test --locked", "user"),
        decision(
            "run_check",
            "start it with `make serve`, open the health page and look for status ok",
            "user",
        ),
        decision(
            "done",
            "the tests pass and the run check shows status ok",
            "user",
        ),
    ]);
    assert_eq!(
        typed,
        format!("{head} `{source}`.\n\n- Run the tests: cargo test --locked\n- Run the app and check it: start it with `make serve`, open the health page and look for status ok\n- Done means: the tests pass and the run check shows status ok\n\n{EVIDENCE}\n")
    );
}

/// AC-4: `prj-verify` is only built from an answer; `none`, no answer and an unanswered default
/// all refuse the request and write nothing. Another skill is never refused for it.
#[test]
fn a_verify_skill_needs_a_run_check_answer() {
    for decisions in [
        vec![decision("run_check", "none", "user")],
        vec![],
        vec![decision("run_check", "HOLD", "default")],
    ] {
        let root = project();
        let r = root.path();
        write_profile(r, decisions);
        let out = plan(r, &request(verify_skill()));
        assert!(!out.status.success(), "the plan must refuse");
        let text = String::from_utf8_lossy(&out.stdout).to_string()
            + &String::from_utf8_lossy(&out.stderr);
        assert!(text.contains("run_check"), "names the answer: {text}");
        assert!(!r.join(VERIFY).exists());
        // The same profile still plans another project skill.
        result(&plan(r, &request(checks())));
    }
}
