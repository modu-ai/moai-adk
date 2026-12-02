//! `moai improve-apply` and `moai improve-revert` (SPEC-20261121-self-improvement-loop,
//! slice S4): the pick-gated write of a saved plan with its receipt and decision-record
//! line, its revert, the REQ-22 rate limits, the grade-B managed block and the workflow's
//! command scan. Acceptance AC-29 to AC-34 of the SPEC are these tests; every one drives
//! the real binary in a temporary project, so on a tree without the two commands all six
//! fail at their first invocation.
//!
//! Danger-path rule: every run happens in a temporary project under a temporary HOME, so
//! the real HOME, the real `~/.moai` and the real `CLAUDE.local.md` of this checkout are
//! never touched. Env-pin rule: this lane runs under `CLAUDECODE=1`, so every spawned
//! binary goes through `TempHome::command` (`CleanEnv::clean_env` plus the explicit HOME
//! and USERPROFILE pins) and inherits nothing else of this process. No command of the
//! project under test is ever executed: the only child these tests start is the `moai`
//! binary itself, and its `--help` for the command-existence scan.
//!
//! Saved-plan contract (the JSON a session holds after `improve-plan` and feeds back):
//! the stdin of `improve-apply` is a JSON array of one to three saved-plan objects, each
//! of the shape `plan` builds below; `--plan-digest` must equal the first plan's
//! `plan_digest`, and one apply of one to three proposals is one round of REQ-22. A plan
//! digest in this file is the product's own derivation (`improve_plan::plan_digest` over
//! the target, the old and new sha-256, the baseline the plan was read against and the
//! canonical items), mirrored byte-exact by the builder `plan` below; the apply recomputes
//! it through the real function in its gate. The REQ-22 limits read the project state's
//! `improve/apply-log.jsonl`, one JSON line per apply or revert:
//! `{"v":1,"at":"<UTC RFC 3339>","kind":"apply"|"revert","plan_digest":"<64 hex>","targets":["<rel>",…]}`.
//! A line is a replay when its `plan_digest` is already on an earlier line; replays are
//! exempt from the one-round-a-day and seven-day rules and are capped at twenty-four a
//! day. The receipt reuses the project's existing receipt store: `receipts/<id>.json`
//! beside the before bytes under `receipts/<id>.before/<rel>`, found with
//! `moai_cli::state_root::path`, never by spelling the state folder.
#![cfg(unix)]

mod common;

use common::feed_stdin;
use common::home::TempHome;
use moai_cli::forge::policy::format_utc;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SKILL: &str = ".claude/skills/moai-prj-demo/SKILL.md";
const SKILL2: &str = ".claude/skills/moai-prj-demo2/SKILL.md";
const SKILL3: &str = ".claude/skills/moai-prj-demo3/SKILL.md";
const AGENT: &str = ".claude/agents/moai/prj-demo.md";
const LOCAL: &str = "CLAUDE.local.md";
const TEAM: &str = "CLAUDE.md";
const BEGIN: &str = "<!-- moai:managed:begin id=moai-lessons -->";
const END: &str = "<!-- moai:managed:end id=moai-lessons -->";
/// The caller-supplied permission reference of every apply and revert of this file
/// (`contract::permission_reference_ok` holds for it: non-empty, no control characters).
const PERM: &str = "card:C-231";
const RULE: &str = "Run the check first.";
const WHY: &str = "A skipped check was claimed.";
const SOURCE: &str = "failure:cargo";

struct World {
    home: TempHome,
    project: PathBuf,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    World { home, project }
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// A front matter block with a name and a description of `description` characters.
fn front(description: usize) -> String {
    format!(
        "---\nname: demo\ndescription: {}\n---\n",
        "d".repeat(description)
    )
}

/// One item line in the form the operations document fixes.
fn line(id: &str, rule: &str, why: &str, source: &str) -> String {
    format!("- [{id}] {rule} | why: {why} | source: {source} | status: trial | helped: 0 | hurt: 0")
}

/// The manifest of `(rel, section, baseline)` triples whose baselines are owned strings.
fn manifest_of(w: &World, owned: &[(&str, &str, String)]) {
    let entries: Vec<(&str, &str, &str)> = owned
        .iter()
        .map(|(rel, section, baseline)| (*rel, *section, baseline.as_str()))
        .collect();
    w.manifest(&entries);
}

fn text(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Runs `cmd` with `body` on its stdin. A child that exits before reading its stdin
/// (today the subcommands do not exist yet) must not turn the write into a panic, so a
/// broken pipe is tolerated, the way `common::feed_stdin` already does.
fn run_with_stdin(mut cmd: Command, body: &[u8]) -> Output {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run moai");
    feed_stdin(&mut child, body);
    let start = Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("moai did not finish within 30s");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl World {
    fn path(&self, rel: &str) -> PathBuf {
        self.project.join(rel)
    }

    fn put(&self, rel: &str, bytes: &str) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn read(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.path(rel)).unwrap()
    }

    /// The manifest the product writes: one `owned_files` entry per `(path, section_id,
    /// baseline)`.
    fn manifest(&self, entries: &[(&str, &str, &str)]) {
        let files: Vec<Value> = entries
            .iter()
            .map(|(path, section, baseline)| {
                json!({"path": path, "kind": "x", "section_id": section, "baseline_sha256": baseline})
            })
            .collect();
        let path = moai_cli::state_root::path(&self.project, "manifests/generation.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, json!({"owned_files": files}).to_string()).unwrap();
    }

    fn apply_log_path(&self) -> PathBuf {
        moai_cli::state_root::path(&self.project, "improve/apply-log.jsonl")
    }

    fn ledger_path(&self) -> PathBuf {
        moai_cli::state_root::path(&self.project, "improve/ledger.jsonl")
    }

    fn receipts(&self) -> PathBuf {
        moai_cli::state_root::path(&self.project, "receipts")
    }

    /// Pre-writes the apply-log fixture lines. Their `at` values come from this test's own
    /// clock (a fixture value; the binary's clock is never changed).
    fn write_apply_log(&self, lines: &[Value]) {
        let path = self.apply_log_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut body = String::new();
        for l in lines {
            body.push_str(&l.to_string());
            body.push('\n');
        }
        std::fs::write(path, body).unwrap();
    }

    /// The receipt JSON of `receipt`: `receipts/<id>.json` of the existing store.
    fn receipt_json(&self, receipt: &str) -> Value {
        let path = self.receipts().join(format!("{receipt}.json"));
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{e}: {}", path.display()));
        serde_json::from_slice(&bytes).expect("the receipt is JSON")
    }

    /// The before bytes the receipt keeps for `rel`, under `receipts/<id>.before/<rel>`.
    fn before_bytes(&self, receipt: &str, rel: &str) -> Vec<u8> {
        let path = self.receipts().join(format!("{receipt}.before")).join(rel);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{e}: {}", path.display()))
    }

    /// `improve-apply` with only some of its inputs: `None` leaves one out.
    fn apply_partial(
        &self,
        digest: Option<&str>,
        permission: Option<&str>,
        picked: Option<&str>,
        plans: &[Value],
    ) -> Output {
        let project = self.project.to_str().unwrap();
        let mut args = vec!["improve-apply", project];
        if let Some(d) = digest {
            args.push("--plan-digest");
            args.push(d);
        }
        if let Some(p) = permission {
            args.push("--permission-reference");
            args.push(p);
        }
        if let Some(k) = picked {
            args.push("--picked");
            args.push(k);
        }
        let body = Value::Array(plans.to_vec()).to_string();
        run_with_stdin(self.home.command(&args), body.as_bytes())
    }

    /// `improve-apply` with all three inputs and the saved plans on stdin.
    fn apply(&self, digest: &str, plans: &[Value]) -> Output {
        self.apply_partial(Some(digest), Some(PERM), Some("apply"), plans)
    }

    /// `improve-apply` of `plans` with all three inputs, `--plan-digest` taken from the
    /// first plan (the saved-plan contract of this file).
    fn apply_first(&self, plans: &[Value]) -> Output {
        let digest = plans[0]["plan_digest"].as_str().unwrap().to_string();
        self.apply(&digest, plans)
    }

    fn revert(&self, receipt: &str) -> Output {
        let project = self.project.to_str().unwrap();
        self.home
            .command(&[
                "improve-revert",
                project,
                "--receipt",
                receipt,
                "--permission-reference",
                PERM,
            ])
            .output()
            .unwrap()
    }
}

fn result_of(out: &Output, operation: &str) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(out)));
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["operation"], json!(operation), "{v}");
    v["result"].clone()
}

/// The refusal: the error kind, the message and the sorted reason words after `reasons=`
/// (`improve-apply refused: reasons=…`, the shape every apply refusal carries).
fn refusal(out: &Output) -> (String, String, Vec<String>) {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(out)));
    assert_eq!(v["ok"], json!(false), "{v}");
    let message = v["error"]["message"].as_str().unwrap().to_string();
    assert!(
        message.starts_with("improve-apply refused: reasons="),
        "{message}"
    );
    let reasons = message["improve-apply refused: reasons=".len()..]
        .split([' ', '·'])
        .next()
        .unwrap()
        .split(',')
        .map(String::from)
        .collect();
    (
        v["error"]["kind"].as_str().unwrap().to_string(),
        message,
        reasons,
    )
}

/// The deterministic merge of add items into a target: each item line goes last inside
/// the `moai-lessons` block; a file without the block gains it after its bytes, the shape
/// `improve-plan`'s own merge produces. Every byte outside the block is preserved.
fn merge_into(old: &str, lines: &[String]) -> String {
    match (old.find(BEGIN), old.find(END)) {
        (Some(b), Some(e)) if b < e => {
            let mut merged = old[..e].to_string();
            for l in lines {
                merged.push_str(l);
                merged.push('\n');
            }
            merged.push_str(&old[e..]);
            merged
        }
        _ => {
            let mut merged = old.to_string();
            merged.push('\n');
            merged.push_str(BEGIN);
            merged.push('\n');
            for l in lines {
                merged.push_str(l);
                merged.push('\n');
            }
            merged.push_str(END);
            merged.push('\n');
            merged
        }
    }
}

/// The plan digest the product computes (`improve_plan::plan_digest`): sha-256 over
/// `improve-plan@1\n`, the target, the old and new sha-256, the baseline the plan was read
/// against and one canonical item object each (`id`, `op`, `reason`, `rule`, `source`).
/// The function itself lives in the binary crate, which an integration test cannot import,
/// so this builder carries its byte-exact mirror; the apply recomputes the digest through
/// the real function in its gate, so any drift between the two turns every apply of this
/// file into a `stale_plan` refusal instead of a pass.
fn plan_digest(
    rel: &str,
    old_sha: &str,
    new_sha: &str,
    baseline: &str,
    items: &[(&str, &str, &str, &str)],
) -> String {
    let mut h = Sha256::new();
    h.update(b"improve-plan@1\n");
    for part in [rel, old_sha, new_sha, baseline] {
        h.update(part.as_bytes());
        h.update(b"\n");
    }
    for &(id, rule, why, source) in items {
        let canonical = BTreeMap::from([
            ("id", json!(id)),
            ("op", json!("add")),
            ("reason", json!(why)),
            ("rule", json!(rule)),
            ("source", json!([source])),
        ]);
        h.update(
            serde_json::to_string(&canonical)
                .unwrap_or_default()
                .as_bytes(),
        );
        h.update(b"\n");
    }
    format!("sha256:{:x}", h.finalize())
}

/// One saved plan of add `items` for `rel`, the shape improve-apply reads on stdin: the
/// merge computed honestly (the merged bytes' sha-256), the line counts, and the digest
/// the apply's gate recomputes.
///
/// @cc:careful this mirror of `improve_plan::plan_digest` and the field set here are the
/// contract the apply re-checks through the real function: changing either side alone
/// turns these tests red.
fn plan(
    rel: &str,
    grade: &str,
    kind: &str,
    old: &str,
    items: &[(&str, &str, &str, &str)],
) -> Value {
    let lines: Vec<String> = items
        .iter()
        .map(|(id, rule, why, source)| line(id, rule, why, source))
        .collect();
    let merged = merge_into(old, &lines);
    let old_sha = sha(old.as_bytes());
    let new_sha = sha(merged.as_bytes());
    // The digest is the real derivation, not a stamped constant: grade A binds the
    // manifest's baseline_sha256 (pinned to the target bytes by `own`), grade B the plan's
    // own old_sha256 (the apply's documented grade-B derivation) — in this file both are
    // the bytes the plan read.
    let digest = plan_digest(rel, &old_sha, &new_sha, &old_sha, items);
    let mut v = json!({
        "action": "plan",
        "grade": grade,
        "target": rel,
        "kind": kind,
        "generation": "merge",
        "old_sha256": old_sha,
        "new_sha256": new_sha,
        "old_lines": old.lines().count(),
        "new_lines": merged.lines().count(),
        "budget_lines": 200,
        "items": items
            .iter()
            .map(|(id, rule, why, source)| {
                json!({"op": "add", "id": id, "line": line(id, rule, why, source)})
            })
            .collect::<Vec<_>>(),
        "writes": false,
    });
    v["plan_digest"] = json!(digest);
    v
}

/// A grade-A target holding a `moai-lessons` block with one trial item `old`, put at
/// `rel`; its bytes come back so the caller can pin the manifest baseline to them.
fn put_target(w: &World, rel: &str) -> String {
    let body = format!(
        "{}\n# demo\n\n{BEGIN}\n{}\n{END}\n\nBody below the block.\n",
        front(5),
        line("old", "Old rule.", "Old why.", "failure:old")
    );
    w.put(rel, &body);
    body
}

fn section_of(rel: &str) -> &'static str {
    if rel.starts_with(".claude/agents/") {
        "generation:native-role:claude:prj-demo"
    } else {
        "generation:project-skill:claude:demo"
    }
}

/// Lists `rel` with `body` in the manifest, with the section its path shape carries and
/// its own bytes as the baseline.
fn own(w: &World, rel: &str, body: &str) {
    w.manifest(&[(rel, section_of(rel), &sha(body.as_bytes()))]);
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// One apply-log fixture line (`kind` is `apply` or `revert`).
fn log_line(at: i64, kind: &str, digest: &str, targets: &[&str]) -> Value {
    json!({
        "v": 1,
        "at": format_utc(at),
        "kind": kind,
        "plan_digest": digest,
        "targets": targets,
    })
}

/// SPEC-20261121-self-improvement-loop AC-29
#[test]
fn apply_needs_digest_permission_and_pick_and_writes_the_ledger_line() {
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    w.put(TEAM, "Team rules the loop never edits.\n");
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    let digest = p["plan_digest"].as_str().unwrap().to_string();

    // (a) With any one of the three inputs missing the apply refuses and writes nothing.
    for missing in ["--plan-digest", "--permission-reference", "--picked"] {
        let before = w.home.snapshot();
        let out = match missing {
            "--plan-digest" => {
                w.apply_partial(None, Some(PERM), Some("apply"), std::slice::from_ref(&p))
            }
            "--permission-reference" => {
                w.apply_partial(Some(&digest), None, Some("apply"), std::slice::from_ref(&p))
            }
            _ => w.apply_partial(Some(&digest), Some(PERM), None, std::slice::from_ref(&p)),
        };
        refusal(&out);
        assert_eq!(
            w.home.snapshot(),
            before,
            "{missing}: a refusal writes nothing"
        );
    }

    // (b) With all three and the saved plan on stdin it applies, receipts and records.
    let out = w.apply(&digest, &[p]);
    let r = result_of(&out, "improve.apply");
    let receipt = r["receipt"]
        .as_str()
        .unwrap_or_else(|| panic!("no receipt id in the answer: {r}"))
        .to_string();
    let merged = merge_into(&skill, &[line("i1", RULE, WHY, SOURCE)]);
    assert_eq!(
        w.read(SKILL),
        merged.as_bytes(),
        "the block gained the item"
    );
    let receipt_v = w.receipt_json(&receipt);
    assert_eq!(
        receipt_v["operation"],
        json!("improve.apply"),
        "{receipt_v}"
    );
    assert_eq!(
        w.before_bytes(&receipt, SKILL),
        skill.as_bytes(),
        "the receipt keeps the before bytes"
    );
    let ledger = std::fs::read_to_string(w.ledger_path()).unwrap();
    let lines: Vec<&str> = ledger.lines().collect();
    assert_eq!(lines.len(), 1, "one decision record: {ledger}");
    let record: Value = serde_json::from_str(lines[0]).unwrap();
    for field in [
        "what",
        "options",
        "default",
        "reversible",
        "category",
        "deadline",
        "decider",
    ] {
        assert!(
            record.get(field).is_some(),
            "{field} missing from the decision record: {record}"
        );
    }

    // (c) The team CLAUDE.md is untouched.
    assert_eq!(
        w.read(TEAM),
        "Team rules the loop never edits.\n".as_bytes()
    );
}

/// SPEC-20261121-self-improvement-loop AC-30
#[test]
fn a_stale_digest_or_drifted_target_refuses_and_writes_nothing() {
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    let digest = p["plan_digest"].as_str().unwrap().to_string();

    // A --plan-digest that is not the plan's own digest is stale.
    let before = w.home.snapshot();
    let (_, message, reasons) = refusal(&w.apply(&sha(b"another plan"), std::slice::from_ref(&p)));
    assert!(reasons.contains(&"stale_plan".to_string()), "{message}");
    assert_eq!(w.home.snapshot(), before, "a stale digest writes nothing");

    // A target edited after the plan drifted from its old_sha256: stale too, grade A.
    let drifted = format!("{skill}A line a person added.\n");
    w.put(SKILL, &drifted);
    let before = w.home.snapshot();
    let (_, message, reasons) = refusal(&w.apply(&digest, &[p]));
    assert!(reasons.contains(&"stale_plan".to_string()), "{message}");
    assert_eq!(w.home.snapshot(), before, "a drifted target writes nothing");
}

/// SPEC-20261121-self-improvement-loop AC-31
#[test]
fn revert_restores_receipt_bytes_and_skips_a_human_edited_file() {
    let w = world();
    let skill = put_target(&w, SKILL);
    let agent = put_target(&w, AGENT);
    w.manifest(&[
        (SKILL, section_of(SKILL), &sha(skill.as_bytes())),
        (AGENT, section_of(AGENT), &sha(agent.as_bytes())),
    ]);
    let p1 = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    let p2 = plan(
        AGENT,
        "A",
        "native-role",
        &agent,
        &[("j1", "Keep notes short.", "Long notes rot.", "correction:n")],
    );
    // One apply of two proposals: one receipt covers both targets.
    let out = w.apply_first(&[p1, p2]);
    let r = result_of(&out, "improve.apply");
    let receipt = r["receipt"].as_str().unwrap().to_string();

    // A person edits target one after the apply.
    let skill_after = String::from_utf8(w.read(SKILL)).unwrap();
    let human = format!("{skill_after}A line a person added.\n");
    w.put(SKILL, &human);

    let r = result_of(&w.revert(&receipt), "improve.revert");
    assert_eq!(r["state"], json!("reverted (partial)"), "{r}");
    let skipped = r["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1, "{r}");
    assert_eq!(skipped[0]["path"], json!(SKILL), "{r}");
    assert_eq!(
        skipped[0]["reason"],
        json!("user_changed_since_apply"),
        "{r}"
    );
    assert_eq!(r["reverted"], json!([AGENT]), "{r}");
    assert_eq!(
        w.read(AGENT),
        agent.as_bytes(),
        "target two is exactly its before bytes again"
    );
    assert_eq!(w.read(SKILL), human.as_bytes(), "the human edit survives");
    // No receipt inconsistency remains: every before-copy the receipt still holds
    // matches the digest its entry records.
    let receipt_v = w.receipt_json(&receipt);
    for e in receipt_v["entries"].as_array().unwrap() {
        let rel = e["path"].as_str().unwrap();
        if let Ok(bytes) = std::fs::read(w.receipts().join(format!("{receipt}.before")).join(rel)) {
            assert_eq!(
                e["before_sha256"].as_str().unwrap(),
                format!("sha256:{}", sha(&bytes)),
                "{rel}: the kept before bytes match their digest"
            );
        }
    }
}

/// SPEC-20261121-self-improvement-loop AC-32
#[test]
fn rate_limits_hold_at_n_and_refuse_at_n_plus_one() {
    let other = "docs/other.md";

    // One round a day: the first non-replay apply of a UTC day passes, the second
    // refuses. (The fixture line's plan digest differs, so the new apply is no replay.)
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    let digest = p["plan_digest"].as_str().unwrap().to_string();
    result_of(&w.apply(&digest, &[p]), "improve.apply");
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    w.write_apply_log(&[log_line(now(), "apply", &sha(b"earlier today"), &[other])]);
    let before = w.home.snapshot();
    refusal(&w.apply_first(&[p]));
    assert_eq!(w.home.snapshot(), before, "a second round writes nothing");

    // Three proposals a round: one apply of three plans passes, four refuse.
    let w = world();
    let mut plans = Vec::new();
    let mut entries = Vec::new();
    for rel in [SKILL, AGENT, SKILL2] {
        let body = put_target(&w, rel);
        entries.push((rel, section_of(rel), sha(body.as_bytes())));
        let kind = if rel == AGENT {
            "native-role"
        } else {
            "project-skill"
        };
        plans.push(plan(rel, "A", kind, &body, &[("i1", RULE, WHY, SOURCE)]));
    }
    manifest_of(&w, &entries);
    result_of(&w.apply_first(&plans), "improve.apply");
    let w = world();
    let mut plans = Vec::new();
    let mut entries = Vec::new();
    for rel in [SKILL, AGENT, SKILL2, SKILL3] {
        let body = put_target(&w, rel);
        entries.push((rel, section_of(rel), sha(body.as_bytes())));
        let kind = if rel == AGENT {
            "native-role"
        } else {
            "project-skill"
        };
        plans.push(plan(rel, "A", kind, &body, &[("i1", RULE, WHY, SOURCE)]));
    }
    manifest_of(&w, &entries);
    let before = w.home.snapshot();
    let (_, message, reasons) = refusal(&w.apply_first(&plans));
    assert!(reasons.contains(&"proposals".to_string()), "{message}");
    assert_eq!(
        w.home.snapshot(),
        before,
        "a fourth proposal writes nothing"
    );

    // Three items a proposal: three pass, four refuse.
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let ids: Vec<String> = (0..3).map(|i| format!("i{i}")).collect();
    let three: Vec<_> = ids
        .iter()
        .map(|id| (id.as_str(), RULE, WHY, SOURCE))
        .collect();
    let p = plan(SKILL, "A", "project-skill", &skill, &three);
    result_of(&w.apply_first(&[p]), "improve.apply");
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let ids: Vec<String> = (0..4).map(|i| format!("i{i}")).collect();
    let four: Vec<_> = ids
        .iter()
        .map(|id| (id.as_str(), RULE, WHY, SOURCE))
        .collect();
    let p = plan(SKILL, "A", "project-skill", &skill, &four);
    let before = w.home.snapshot();
    let (_, message, reasons) = refusal(&w.apply_first(&[p]));
    assert!(reasons.contains(&"items".to_string()), "{message}");
    assert_eq!(w.home.snapshot(), before, "a fourth item writes nothing");

    // Twenty added lines a proposal. One-line items cap an accepted proposal at the
    // items gate's three lines, so every accepted apply is under this cap (the N side);
    // the twenty-first line is refused by the gate's own reason word.
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let ids: Vec<String> = (0..21).map(|i| format!("i{i}")).collect();
    let many: Vec<_> = ids
        .iter()
        .map(|id| (id.as_str(), RULE, WHY, SOURCE))
        .collect();
    let p = plan(SKILL, "A", "project-skill", &skill, &many);
    let before = w.home.snapshot();
    let (_, message, reasons) = refusal(&w.apply_first(&[p]));
    assert!(reasons.contains(&"added_lines".to_string()), "{message}");
    assert_eq!(w.home.snapshot(), before, "a 21st line writes nothing");

    // No second change of one file within seven days; a revert line exempts.
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    w.write_apply_log(&[log_line(
        now() - 8 * 24 * 3600,
        "apply",
        &sha(b"eight days ago"),
        &[SKILL],
    )]);
    result_of(&w.apply_first(&[p]), "improve.apply");
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    w.write_apply_log(&[log_line(
        now() - 6 * 24 * 3600,
        "apply",
        &sha(b"six days ago"),
        &[SKILL],
    )]);
    let before = w.home.snapshot();
    refusal(&w.apply_first(&[p]));
    assert_eq!(w.home.snapshot(), before, "a second change writes nothing");
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    w.write_apply_log(&[log_line(
        now() - 6 * 24 * 3600,
        "revert",
        &sha(b"reverted since"),
        &[SKILL],
    )]);
    result_of(&w.apply_first(&[p]), "improve.apply");

    // Twenty-four replays a day pass; the twenty-fifth refuses. A replay carries the
    // plan digest of an earlier line, so none of them is a second round.
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    let digest = p["plan_digest"].as_str().unwrap().to_string();
    let lines: Vec<Value> = (0..24)
        .map(|_| log_line(now(), "apply", &digest, &[other]))
        .collect();
    w.write_apply_log(&lines);
    result_of(&w.apply(&digest, &[p]), "improve.apply");
    let w = world();
    let skill = put_target(&w, SKILL);
    own(&w, SKILL, &skill);
    let p = plan(
        SKILL,
        "A",
        "project-skill",
        &skill,
        &[("i1", RULE, WHY, SOURCE)],
    );
    let digest = p["plan_digest"].as_str().unwrap().to_string();
    let lines: Vec<Value> = (0..25)
        .map(|_| log_line(now(), "apply", &digest, &[other]))
        .collect();
    w.write_apply_log(&lines);
    let before = w.home.snapshot();
    refusal(&w.apply(&digest, &[p]));
    assert_eq!(w.home.snapshot(), before, "a 25th replay writes nothing");
}

/// SPEC-20261121-self-improvement-loop AC-33
#[test]
fn the_managed_block_is_the_only_changed_region_and_a_human_edit_conflicts() {
    let w = world();
    // Grade B has no manifest entry: the moai-lessons block of CLAUDE.local.md is an
    // apply-side target (the grade-B plan producer is a later slice).
    let local = format!(
        "# My notes.\n\nUser text above.\n\n{BEGIN}\n{}\n{END}\n\nUser text below.\n",
        line("old", "Old rule.", "Old why.", "failure:old")
    );
    w.put(LOCAL, &local);
    let pick = "Run the check first.";
    let p = plan(LOCAL, "B", "local-md", &local, &[("i1", pick, WHY, SOURCE)]);
    result_of(&w.apply_first(&[p]), "improve.apply");
    let merged = merge_into(&local, &[line("i1", pick, WHY, SOURCE)]);
    assert_eq!(
        w.read(LOCAL),
        merged.as_bytes(),
        "the merge of this file keeps every byte outside the block"
    );

    // A human edit outside the block conflicts: refused, nothing written.
    let p2 = plan(
        LOCAL,
        "B",
        "local-md",
        &merged,
        &[("i2", "Keep notes short.", "Long notes rot.", "correction:n")],
    );
    let edited = merged.replace("User text below.", "User text below, edited by hand.");
    w.put(LOCAL, &edited);
    let before = w.home.snapshot();
    let (_, message, reasons) = refusal(&w.apply_first(&[p2]));
    assert!(reasons.contains(&"conflict".to_string()), "{message}");
    assert_eq!(w.home.snapshot(), before, "a conflict writes nothing");
}

/// SPEC-20261121-self-improvement-loop AC-34 (the workflow scan; the routes and the
/// file-op rows of the line are the other verify commands)
#[test]
fn the_workflow_names_commands_that_exist() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai/workflows/improve.md");
    assert!(
        path.is_file(),
        "the improve workflow is missing: {}",
        path.display()
    );
    let text = std::fs::read_to_string(&path).unwrap();
    // Every `moai <word>` backtick token must name a command this binary has. The word is
    // the first token after `moai `; a bare `moai` names no command and is not a token.
    let mut words = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("`moai ") {
        let after = &rest[start + "`moai ".len()..];
        let Some(close) = after.find('`') else {
            break;
        };
        if let Some(word) = after[..close].split_whitespace().next() {
            words.push(word.to_string());
        }
        rest = &after[close + 1..];
    }
    assert!(!words.is_empty(), "the workflow names no moai command");
    words.sort();
    words.dedup();
    let home = TempHome::new();
    for word in words {
        let word = word.as_str();
        let out = home.command(&[word, "--help"]).output().unwrap();
        assert!(
            out.status.success(),
            "`moai {word}` names no command of this binary: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
