//! `moai card verdict` (SPEC-20261123-landing-reads-verdict): a session records the verdict of
//! an audit as one structured event of the card, which `card land` reads. Every test runs on a
//! temporary home and a temporary repository; nothing here touches the real ledger.

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";

/// The profile of an m-flow project whose integration branch is `main`, modeled on the fixture
/// profile of `card_land_checked_out_cli`. `World::new` writes it over the default profile
/// `TempHome::project` laid down, so every `moai` child sees it: the verdict cleanup measures
/// "merged" against `work_flow.integration_branch`, which the default profile does not carry.
const PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"main\"}}";

fn git(dir: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    all.extend_from_slice(args);
    common::git::git(dir, &all)
}

/// Whether the cleanup answer's `shown` names the folder `path`. The answer spells a folder the way
/// git lists it (`C:/…` on Windows) while `fs::canonicalize` answers `\\?\C:\…`; both sides are
/// read without the verbatim prefix and with `/` (on unix the two spellings are the same).
fn same_place(shown: &Value, path: &Path) -> bool {
    let plain = |s: &str| common::git::plain(s).replace('\\', "/");
    shown
        .as_str()
        .is_some_and(|s| plain(s) == plain(&path.to_string_lossy()))
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn result(out: &Output) -> Value {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

struct World {
    home: TempHome,
    #[allow(dead_code)]
    project: PathBuf,
    p: String,
    /// The first commit, the second (the card's change) and a commit that is no ancestor of it.
    base: String,
    head: String,
    side: String,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        // The full m-flow profile replaces the default one, in the same file the setup wrote.
        fs::write(
            project
                .join(moai_cli::PROJECT_STATE_DIR)
                .join("project.yaml"),
            PROFILE,
        )
        .unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "a.txt"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let base = git(&project, &["rev-parse", "HEAD"]);
        fs::write(project.join("b.txt"), "b\n").unwrap();
        git(&project, &["add", "b.txt"]);
        git(&project, &["commit", "-q", "-m", "the card's change"]);
        let head = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["switch", "-q", "-c", "side", &base]);
        fs::write(project.join("c.txt"), "c\n").unwrap();
        git(&project, &["add", "c.txt"]);
        git(
            &project,
            &["commit", "-q", "-m", "a commit beside the change"],
        );
        let side = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["switch", "-q", "main"]);
        World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            base,
            head,
            side,
        }
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card_cmd(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all)
    }

    /// A ready card with one open criterion; returns its name.
    fn card(&self) -> String {
        let added = result(&self.card_cmd(
            None,
            &[
                "add",
                "--title",
                "fixture card",
                "--kind",
                "task",
                "--scope",
                "apps/a/",
                "--ac",
                "one",
            ],
        ));
        added["name"].as_str().unwrap().to_string()
    }

    /// `card verdict <card> --head <head> --base <base> …` as `session`.
    fn verdict(&self, session: Option<&str>, card: &str, extra: &[&str]) -> Output {
        let mut all = vec!["verdict", card];
        all.extend_from_slice(extra);
        self.card_cmd(session, &all)
    }

    fn dump(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut out = Vec::new();
        for table in ["card", "card_ac", "card_note", "reservation", "event"] {
            let mut st = l
                .conn()
                .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
                .unwrap();
            let n = st.column_count();
            let rows: Vec<String> = st
                .query_map([], |r| {
                    let mut line = format!("{table}:");
                    for i in 0..n {
                        line.push_str(&format!("{:?}|", r.get_ref(i)?));
                    }
                    Ok(line)
                })
                .unwrap()
                .map(Result::unwrap)
                .collect();
            out.extend(rows);
        }
        out
    }

    fn raw(&self) -> Connection {
        Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap()
    }

    /// The `card.verdict` events of the card: id, actor and payload.
    fn events(&self, card: &str) -> Vec<(i64, String, Value)> {
        let n: i64 = card.trim_start_matches("C-").parse().unwrap();
        let conn = self.raw();
        let mut st = conn
            .prepare(
                "SELECT event_id, actor, payload FROM event WHERE card_id = ?1 \
                 AND kind = 'card.verdict' ORDER BY event_id",
            )
            .unwrap();
        st.query_map([n], |r| {
            let payload: String = r.get(2)?;
            Ok((
                r.get(0)?,
                r.get(1)?,
                serde_json::from_str(&payload).unwrap(),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// Asserts a refusal that wrote nothing: exit 1, `ok` false, a reason with `needle`.
    fn refused(&self, out: &Output, needle: &str, before: &[String]) {
        assert_eq!(
            out.status.code(),
            Some(1),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let v = envelope(out);
        assert_eq!(v["ok"], json!(false), "{v}");
        let message = v["error"]["message"].as_str().unwrap();
        assert!(
            message.contains(needle),
            "the reason lacks {needle:?}: {message}"
        );
        assert_eq!(&self.dump(), before, "the refused call wrote to the ledger");
    }
}

/// AC-1 (REQ-1, REQ-4, REQ-5): the record holds the values and the reviewer read from the host
/// session id; the same call again writes nothing and answers the first event; an option that
/// names a reviewer does not exist.
#[test]
fn ac1_a_recorded_verdict_names_its_values_and_a_repeat_writes_nothing() {
    let w = World::new();
    let card = w.card();
    let args = [
        "--head",
        &w.head,
        "--base",
        &w.base,
        "--verdict",
        "pass",
        "--tier",
        "1",
        "--evidence",
        "read the diff and ran the changed targets",
        "--receipt-head",
        &w.head,
        "--receipt-step",
        "test=0",
    ];
    let first = result(&w.verdict(Some(S_AUD), &card, &args));
    assert_eq!(first["action"], json!("verdict"), "{first}");
    assert_eq!(first["written"], json!(true), "{first}");
    let events = w.events(&card);
    assert_eq!(events.len(), 1);
    let (id, actor, payload) = &events[0];
    assert_eq!(first["event"], json!(id), "{first}");
    assert_eq!(actor, S_AUD);
    assert_eq!(payload["head"], json!(w.head));
    assert_eq!(payload["base"], json!(w.base));
    assert_eq!(payload["verdict"], json!("pass"));
    assert_eq!(payload["tier"], json!(1));
    assert_eq!(
        payload["evidence"],
        json!("read the diff and ran the changed targets")
    );
    assert_eq!(payload["reviewer"], json!(S_AUD));
    assert_eq!(
        payload["receipt"],
        json!({"head": w.head, "steps": [{"name": "test", "exit": 0}]})
    );

    // The same call again: nothing written, the first event answered.
    let before = w.dump();
    let again = result(&w.verdict(Some(S_AUD), &card, &args));
    assert_eq!(again["written"], json!(false), "{again}");
    assert_eq!(again["event"], json!(id), "{again}");
    assert_eq!(w.dump(), before, "a repeat wrote");

    // Another reviewer is another event; a typed reviewer is no option at all.
    let mut typed = args.to_vec();
    typed.extend_from_slice(&["--reviewer", "someone-else"]);
    let out = w.verdict(Some(S_AUD), &card, &typed);
    assert_ne!(out.status.code(), Some(0));
    assert_eq!(w.dump(), before, "a refused option wrote");
}

/// AC-2 (REQ-2): each malformed input refuses and the ledger is as it was.
#[test]
fn ac2_a_malformed_verdict_is_refused_and_writes_nothing() {
    let w = World::new();
    let card = w.card();
    let before = w.dump();
    let good = |head: &str, base: &str, evidence: &str| -> Vec<String> {
        [
            "--head",
            head,
            "--base",
            base,
            "--verdict",
            "pass",
            "--tier",
            "0",
            "--evidence",
            evidence,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    };
    let run = |session: Option<&str>, args: Vec<String>| -> Output {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        w.verdict(session, &card, &refs)
    };
    let unknown = "fedcba9876543210fedcba9876543210fedcba98";
    for (args, needle) in [
        (good(&w.head[..12], &w.base, "read it"), "40 lowercase hex"),
        (
            good(&w.head.to_uppercase(), &w.base, "read it"),
            "40 lowercase hex",
        ),
        (good(unknown, &w.base, "read it"), "not a commit"),
        (good(&w.head, unknown, "read it"), "not a commit"),
        (good(&w.head, &w.side, "read it"), "not an ancestor"),
        (good(&w.head, &w.base, "   "), "evidence"),
        (
            good(
                &w.head,
                &w.base,
                "the key is sk-ant-api03-AbCdEf0123456789xyz",
            ),
            "secret",
        ),
    ] {
        let out = run(Some(S_AUD), args);
        w.refused(&out, needle, &before);
    }
    // No host session id: the reviewer cannot be read.
    let out = run(None, good(&w.head, &w.base, "read it"));
    w.refused(&out, "session", &before);
    // A tier above 2 and a verdict word that is neither pass nor fail are command line errors.
    for bad in [["--tier", "3"], ["--verdict", "maybe"]] {
        let mut args = good(&w.head, &w.base, "read it");
        let key = bad[0].to_string();
        let at = args.iter().position(|a| *a == key).unwrap();
        args[at + 1] = bad[1].to_string();
        let out = run(Some(S_AUD), args);
        assert_ne!(out.status.code(), Some(0));
        assert_eq!(w.dump(), before);
    }
}

/// AC-3 (REQ-3): a receipt is stored with the head it names and each step with its exit code; a
/// step with no exit code is refused.
#[test]
fn ac3_a_receipt_is_stored_with_its_head_and_each_step_exit() {
    let w = World::new();
    let card = w.card();
    let out = w.verdict(
        Some(S_AUD),
        &card,
        &[
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "the lane's receipt of the same head",
            "--receipt-head",
            &w.head,
            "--receipt-step",
            "fmt=0",
            "--receipt-step",
            "test=0",
        ],
    );
    result(&out);
    let events = w.events(&card);
    assert_eq!(
        events[0].2["receipt"],
        json!({"head": w.head, "steps": [{"name": "fmt", "exit": 0}, {"name": "test", "exit": 0}]})
    );

    let before = w.dump();
    let out = w.verdict(
        Some(S_AUD),
        &card,
        &[
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "a step with no exit code",
            "--receipt-head",
            &w.head,
            "--receipt-step",
            "test",
        ],
    );
    w.refused(&out, "NAME=EXIT", &before);
    // A step without a receipt head is no receipt either.
    let out = w.verdict(
        Some(S_AUD),
        &card,
        &[
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "a step with no receipt head",
            "--receipt-step",
            "test=0",
        ],
    );
    assert_ne!(out.status.code(), Some(0));
    assert_eq!(w.dump(), before);
}

/// SPEC-20261211-verdict-receipt-required AC-1 (REQ-1, REQ-2): a PASS at tier 1 or 2 is
/// recorded only with a receipt that names its own head, holds a step and has every exit 0; any
/// other form is refused with nothing written, and the error shows the receipt form.
#[test]
fn a_tier_one_or_two_pass_needs_a_passing_receipt_of_its_head() {
    let w = World::new();
    let card = w.card();
    fn pass_args<'a>(
        w: &'a World,
        tier: &'a str,
        evidence: &'a str,
        tail: &[&'a str],
    ) -> Vec<&'a str> {
        let mut a = vec![
            "--head",
            w.head.as_str(),
            "--base",
            w.base.as_str(),
            "--verdict",
            "pass",
            "--tier",
            tier,
            "--evidence",
            evidence,
        ];
        a.extend_from_slice(tail);
        a
    }
    for tier in ["1", "2"] {
        let before = w.dump();
        // No receipt at all.
        let out = w.verdict(Some(S_AUD), &card, &pass_args(&w, tier, "no receipt", &[]));
        w.refused(&out, "--receipt-step NAME=EXIT", &before);
        // A receipt head and no step.
        let tail = ["--receipt-head", w.head.as_str()];
        let out = w.verdict(Some(S_AUD), &card, &pass_args(&w, tier, "no step", &tail));
        w.refused(&out, "--receipt-step NAME=EXIT", &before);
        // A receipt of another head.
        let tail = [
            "--receipt-head",
            w.base.as_str(),
            "--receipt-step",
            "test=0",
        ];
        let out = w.verdict(
            Some(S_AUD),
            &card,
            &pass_args(&w, tier, "another head", &tail),
        );
        w.refused(&out, "--receipt-head", &before);
        // A step that did not exit 0.
        let tail = [
            "--receipt-head",
            w.head.as_str(),
            "--receipt-step",
            "fmt=0",
            "--receipt-step",
            "test=1",
        ];
        let out = w.verdict(
            Some(S_AUD),
            &card,
            &pass_args(&w, tier, "a failed step", &tail),
        );
        w.refused(&out, "test=1", &before);
    }
    // The same PASS with a passing receipt of its head is recorded.
    let out = w.verdict(
        Some(S_AUD),
        &card,
        &[
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "2",
            "--evidence",
            "a passing receipt of the head",
            "--receipt-head",
            &w.head,
            "--receipt-step",
            "test=0",
        ],
    );
    assert_eq!(result(&out)["written"], json!(true));
}

/// SPEC-20261211-verdict-receipt-required AC-2 (REQ-3): a tier 0 PASS and a FAIL at any tier
/// are recorded without a receipt, as before.
#[test]
fn a_tier_zero_pass_and_any_fail_are_recorded_without_a_receipt() {
    let w = World::new();
    for (verdict, tier) in [("pass", "0"), ("fail", "0"), ("fail", "1"), ("fail", "2")] {
        let card = w.card();
        let out = w.verdict(
            Some(S_AUD),
            &card,
            &[
                "--head",
                &w.head,
                "--base",
                &w.base,
                "--verdict",
                verdict,
                "--tier",
                tier,
                "--evidence",
                "recorded without a receipt",
            ],
        );
        assert_eq!(
            result(&out)["written"],
            json!(true),
            "{verdict} at tier {tier}"
        );
    }
}

const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const S_OTHER: &str = "dddddddd-0000-4000-8000-00000000000d";

impl World {
    /// A card taken by `S_A` (generation 1), given back, taken by `S_B` (generation 2) and sent
    /// to review by `S_B`; returns its name.
    fn reviewed_card(&self) -> String {
        let added = result(&self.card_cmd(
            None,
            &[
                "add", "--title", "fixture", "--kind", "task", "--scope", "apps/a/", "--ac",
                "fixture",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card_cmd(None, &["ready", &name]));
        result(&self.card_cmd(Some(S_A), &["take", &name]));
        result(&self.card_cmd(Some(S_A), &["release", &name, "--generation", "1"]));
        result(&self.card_cmd(Some(S_B), &["take", &name]));
        result(&self.card_cmd(Some(S_B), &["review", &name, "--generation", "2"]));
        name
    }

    /// A pass verdict of the fixture head as `session`.
    fn pass(&self, session: &str, card: &str) -> Output {
        self.verdict(
            Some(session),
            card,
            &[
                "--head",
                &self.head,
                "--base",
                &self.base,
                "--verdict",
                "pass",
                "--tier",
                "0",
                "--evidence",
                "read the diff",
            ],
        )
    }
}

/// SPEC-20261224-synced-commit-trailers AC-5 (REQ-7): the summary line `check affected` writes
/// for a merge whose synced commit lacks its trailer is a passing receipt of a tier 2 PASS.
#[cfg(unix)]
#[test]
fn synced_summary_line_of_a_merge_is_a_passing_receipt_for_tier_two() {
    let w = World::new();
    let rel = format!("{}/project.yaml", moai_cli::PROJECT_STATE_DIR);
    let profile = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "fixture",
        "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"],
        "work_flow": {"flow": "m-flow", "integration_branch": "main",
                      "sync_sources": ["develop"]},
        "checks": [{"id": "fixture", "command": "true"}],
    });
    fs::write(w.project.join(&rel), profile.to_string()).unwrap();
    git(&w.project, &["add", &rel]);
    git(
        &w.project,
        &[
            "commit",
            "-q",
            "-m",
            "chore: profile\n\nMoai-Verified: tests",
        ],
    );
    let commit = |file: &str, message: &str| {
        fs::write(w.project.join(file), format!("{file}\n")).unwrap();
        git(&w.project, &["add", file]);
        git(&w.project, &["commit", "-q", "-m", message]);
    };
    git(&w.project, &["switch", "-q", "-c", "develop"]);
    commit("d1.txt", "feat: a\n\nMoai-Verified: tests");
    commit("d2.txt", "fix: b");
    git(&w.project, &["switch", "-q", "main"]);
    commit("m1.txt", "feat: c\n\nMoai-Verified: tests");
    git(
        &w.project,
        &["merge", "-q", "--no-ff", "-m", "merge develop", "develop"],
    );
    let head = git(&w.project, &["rev-parse", "HEAD"]);
    let base = git(&w.project, &["rev-parse", "HEAD^1"]);

    let slots = w.home.path().join("slots");
    fs::create_dir_all(&slots).unwrap();
    fs::write(
        slots.join("limits.json"),
        r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    )
    .unwrap();
    let range = format!("{base}..{head}");
    let out = w
        .home
        .command(&["check", "affected", &range, "--dir", &w.p])
        .arg("--slot-dir")
        .arg(&slots)
        .arg("--out")
        .arg(w.home.path().join("check"))
        .env("PATH", World::path_env())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0")
        .stdin(Stdio::null())
        .output()
        .expect("run moai check affected");
    let text = String::from_utf8_lossy(&out.stdout);
    let at = text.find('{').unwrap_or(0);
    let answer: Value = serde_json::from_str(&text[at..])
        .unwrap_or_else(|e| panic!("{e}: {text} {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(answer["ok"], json!(true), "{answer}");
    let line = answer["result"]["summary"].as_str().unwrap();
    assert!(line.ends_with(" result=PASS"), "{line}");
    assert!(
        line.split(' ').any(|word| word == "from_sync=develop:1"),
        "{line}"
    );

    // The words a summary line writes with a number that is no exit code; the crate's own list
    // is private.
    let not_steps = [
        "base",
        "head",
        "base_from",
        "targets",
        "test-threads",
        "flaky",
        "slot_wait",
        "reuse_wait",
        "card_rule",
        "docs_receipt_of",
    ];
    let steps: Vec<&str> = line
        .split(' ')
        .filter(|word| {
            word.split_once('=').is_some_and(|(key, value)| {
                !not_steps.contains(&key)
                    && !value.is_empty()
                    && value.bytes().all(|b| b.is_ascii_digit())
            })
        })
        .collect();
    assert!(steps.contains(&"check=0"), "{line}");

    let card = w.card();
    let mut args = vec![
        "--head",
        head.as_str(),
        "--base",
        base.as_str(),
        "--verdict",
        "pass",
        "--tier",
        "2",
        "--evidence",
        "the check line of the merge",
        "--receipt-head",
        head.as_str(),
    ];
    for step in &steps {
        args.push("--receipt-step");
        args.push(step);
    }
    let got = result(&w.verdict(Some(S_AUD), &card, &args));
    assert_eq!(got["written"], json!(true), "{got}");
    assert_eq!(w.events(&card).len(), 1);
}

/// SPEC-20261122-card-roles AC-2 (REQ-2): the session that holds the card and a session that held
/// an earlier generation are both refused a verdict, the card and the reason are named, and
/// nothing is written.
#[test]
fn verdict_author_sessions_are_refused_with_the_reason() {
    let w = World::new();
    let name = w.reviewed_card();
    for (who, label) in [(S_B, "the current holder"), (S_A, "an earlier holder")] {
        let before = w.dump();
        let out = w.pass(who, &name);
        w.refused(&out, &name, &before);
        w.refused(&out, "held", &before);
        assert!(w.events(&name).is_empty(), "{label}: a row was written");
    }
    // A session that never held the card still records its verdict.
    result(&w.pass(S_AUD, &name));
    assert_eq!(w.events(&name).len(), 1);
}

/// SPEC-20261122-card-roles AC-6 (REQ-6): after an assignment, a verdict from another session
/// that never held the card is refused and names the assigned auditor; the assigned auditor's
/// verdict is accepted.
#[test]
fn verdict_assigned_auditor_is_the_only_one_accepted() {
    let w = World::new();
    let name = w.reviewed_card();
    // `card assign` resolves its `--auditor` through the registry
    // (SPEC-20261217-session-registry-cleanup REQ-6): the auditor registers first.
    w.register(AUDITOR_NAME, S_AUD);
    result(&w.card_cmd(
        None,
        &["assign", &name, "--auditor", S_AUD, "--by", "leader"],
    ));
    let before = w.dump();
    let out = w.pass(S_OTHER, &name);
    w.refused(&out, S_AUD, &before);
    assert!(w.events(&name).is_empty());
    result(&w.pass(S_AUD, &name));
    assert_eq!(w.events(&name).len(), 1);
}

// ---- SPEC-20261205-verdict-worktree-cleanup: recording a verdict cleans the audit worktree -----

impl World {
    /// A detached audit worktree of the project at `sha`, created in `<home>/<name>` — outside
    /// the project's `.claude/worktrees/`, the placement a cleanup may remove (a worktree under
    /// that preserved folder is kept). Returns its canonical path.
    fn wt(&self, name: &str, sha: &str) -> PathBuf {
        let at = fs::canonicalize(self.home.path()).unwrap().join(name);
        git(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                at.to_str().unwrap(),
                sha,
            ],
        );
        fs::canonicalize(&at).unwrap()
    }

    /// The registration file of the card's audit worktree, one file per card in the project
    /// state folder's audit folder, holding the worktree path; the verdict reads it, cleans, and
    /// deletes it. The state folder segment is spelled literally here on purpose: that spelling
    /// is what this test file's `allow.tsv` row pays for.
    fn audit_file(&self, card: &str) -> PathBuf {
        self.project
            .join(".moai/audit-worktrees")
            .join(format!("{card}.json"))
    }

    /// Registers `wt` as the card's audit worktree, the record `card verdict --worktree` and the
    /// kit's own creation leave behind: the file holds the path and nothing else.
    ///
    /// @cc:careful: this fixture fixes the registration file's shape (`{"path": ...}` under the
    /// audit folder, one file per card); the implementation that reads it must read this shape.
    fn register_audit_worktree(&self, card: &str, wt: &Path) {
        let file = self.audit_file(card);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        // Build the JSON with serde so the backslashes of a Windows path are escaped.
        let record = json!({ "path": wt.display().to_string() });
        fs::write(&file, format!("{record}\n")).unwrap();
    }
}

/// SPEC-20261205-verdict-worktree-cleanup AC-1 (REQ-1): a verdict recorded with `--worktree` for
/// a registered, merged, clean audit worktree removes it: the answer carries the cleanup with
/// the trigger and the removal, git no longer names the worktree, and the registration file the
/// verdict read is gone.
#[test]
fn verdict_removes_a_registered_clean_merged_audit_worktree() {
    let w = World::new();
    let card = w.card();
    let wt = w.wt("audit-clean", &w.head);
    w.register_audit_worktree(&card, &wt);
    let got = result(&w.verdict(
        Some(S_AUD),
        &card,
        &[
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "read the diff and ran the changed targets",
            "--receipt-head",
            &w.head,
            "--receipt-step",
            "test=0",
            "--worktree",
            wt.to_str().unwrap(),
        ],
    ));
    assert_eq!(got["written"], json!(true), "{got}");
    let cleanup = &got["cleanup"];
    assert_eq!(cleanup["trigger"], json!("verdict"), "{got}");
    assert_eq!(cleanup["applied"], json!(true), "{got}");
    assert_eq!(cleanup["error"], Value::Null, "{got}");
    assert_eq!(cleanup["worktrees"][0]["status"], json!("removed"), "{got}");
    assert!(!wt.exists(), "the worktree folder stayed: {got}");
    let listed = git(&w.project, &["worktree", "list", "--porcelain"]);
    assert!(
        !listed.contains(wt.to_str().unwrap()),
        "git still names the worktree: {listed}"
    );
    assert!(
        !w.audit_file(&card).exists(),
        "the registration file stayed"
    );
}

/// SPEC-20261205-verdict-worktree-cleanup AC-1 (REQ-2): a registered audit worktree that holds a
/// user file, and one detached at a commit the integration branch does not hold, are both kept
/// and named with the reason; each verdict still records and consumes its registration file.
#[test]
fn a_user_file_or_an_unmerged_audit_worktree_is_kept_with_the_reason() {
    let w = World::new();

    // Card A: merged and clean except one file of the user's own.
    let a = w.card();
    let wt_a = w.wt("audit-user-file", &w.head);
    fs::write(wt_a.join("user.txt"), "mine\n").unwrap();
    w.register_audit_worktree(&a, &wt_a);
    let got = result(&w.verdict(
        Some(S_AUD),
        &a,
        &[
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "read the diff",
            "--receipt-head",
            &w.head,
            "--receipt-step",
            "test=0",
        ],
    ));
    assert_eq!(got["written"], json!(true), "{got}");
    assert_eq!(got["cleanup"]["applied"], json!(false), "{got}");
    let entry = got["cleanup"]["worktrees"]
        .as_array()
        .unwrap_or_else(|| panic!("no worktree list: {got}"))
        .iter()
        .find(|e| same_place(&e["path"], &wt_a))
        .unwrap_or_else(|| panic!("no entry for {}: {got}", wt_a.display()));
    assert_eq!(entry["action"], json!("skip"), "{got}");
    assert!(
        entry["reasons"].to_string().contains("untracked_files"),
        "{entry}"
    );
    assert!(wt_a.exists(), "the worktree with the user file was removed");
    assert!(!w.audit_file(&a).exists(), "the registration file stayed");

    // Card B: registered, but detached at a commit main does not hold.
    let b = w.card();
    let wt_b = w.wt("audit-unmerged", &w.side);
    w.register_audit_worktree(&b, &wt_b);
    let got = result(&w.verdict(
        Some(S_AUD),
        &b,
        &[
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "read the diff",
            "--receipt-head",
            &w.head,
            "--receipt-step",
            "test=0",
        ],
    ));
    let entry = got["cleanup"]["worktrees"]
        .as_array()
        .unwrap_or_else(|| panic!("no worktree list: {got}"))
        .iter()
        .find(|e| same_place(&e["path"], &wt_b))
        .unwrap_or_else(|| panic!("no entry for {}: {got}", wt_b.display()));
    assert_eq!(entry["action"], json!("skip"), "{got}");
    assert!(
        entry["reasons"].to_string().contains("not_merged"),
        "{entry}"
    );
    assert!(wt_b.exists(), "the unmerged worktree was removed");
    assert!(!w.audit_file(&b).exists(), "the registration file stayed");
}

/// SPEC-20261205-verdict-worktree-cleanup AC-1 (REQ-6): an audit worktree no registration
/// covers and no `--worktree` names is kept naturally with no entry in any list of the
/// answer: the cleanup runs blind and the worktree simply stays.
#[test]
fn an_unregistered_audit_worktree_is_kept_naturally_with_no_list_entry() {
    let w = World::new();
    let card = w.card();
    let wt = w.wt("audit-unregistered", &w.head);
    let got = result(&w.verdict(
        Some(S_AUD),
        &card,
        &[
            "--head",
            &w.head,
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "read the diff",
            "--receipt-head",
            &w.head,
            "--receipt-step",
            "test=0",
        ],
    ));
    assert_eq!(got["written"], json!(true), "{got}");
    let cleanup = got
        .get("cleanup")
        .unwrap_or_else(|| panic!("the answer carries no cleanup: {got}"));
    assert_eq!(cleanup["trigger"], json!("verdict"), "{got}");
    assert!(
        cleanup["worktrees"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .all(|e| e["path"] != json!(wt.to_str().unwrap())),
        "the unregistered worktree is listed: {got}"
    );
    assert!(
        cleanup["not_a_worktree"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .is_empty(),
        "the cleanup names a worktree nothing registered: {got}"
    );
    assert!(wt.exists(), "the unregistered worktree was removed: {got}");
    assert!(
        !w.audit_file(&card).exists(),
        "a registration file appeared"
    );
}

/// SPEC-20261205-verdict-worktree-cleanup AC-3 (REQ-4): a refused verdict starts no cleanup: no
/// registration file is written for the named worktree, the worktree and the user file inside
/// it stay as they were, and no verdict event is recorded.
#[test]
fn a_refused_verdict_starts_no_cleanup() {
    let w = World::new();
    let card = w.card();
    let wt = w.wt("audit-refused", &w.head);
    fs::write(wt.join("user.txt"), "mine\n").unwrap();
    let before = w.dump();
    let out = w.verdict(
        Some(S_AUD),
        &card,
        &[
            "--head",
            &w.head[..12],
            "--base",
            &w.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "read the diff",
            "--worktree",
            wt.to_str().unwrap(),
        ],
    );
    w.refused(&out, "40 lowercase hex", &before);
    assert!(
        !w.audit_file(&card).exists(),
        "the refused call registered the worktree"
    );
    assert!(wt.exists(), "the refused call removed the worktree");
    assert!(wt.join("user.txt").exists(), "the user file was lost");
    assert!(w.events(&card).is_empty(), "a verdict event was written");
}

// ---- SPEC-20261206-dead-session-blockers: a refused verdict names the assigned session's state --

/// The name the assigned auditor's launcher registers under in these tests.
const AUDITOR_NAME: &str = "agent-aud";

impl World {
    /// The folder of the session registry of the fixture project.
    fn sessions_dir(&self) -> PathBuf {
        moai_cli::clone_root::path(&self.project.join(".git")).join("sessions")
    }

    /// `moai session-register` for `name` as the host session `session`. The registry lookup
    /// spawns `git`, so the runner's `git` directory goes back into a minimal PATH.
    fn register(&self, name: &str, session: &str) {
        let out = self
            .home
            .command(&["session-register", &self.p, "--name", name])
            .env("PATH", Self::path_env())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env(SESSION_VAR, session)
            .stdin(Stdio::null())
            .output()
            .expect("run moai session-register");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    /// The folder of the machine's `git` first, then the platform's system folders (the shared
    /// helper joins them with the platform's separator; a `git` file test and a `:` suffix found
    /// no git on Windows, where the file is `git.exe`).
    fn path_env() -> std::ffi::OsString {
        let git = common::git::git_executable();
        common::git::path_env_with(&[git.parent().expect("git has a folder")]).into()
    }

    /// Ends the registry lease of the entry named `name`, as a launcher that left behind.
    fn end_registry_lease(&self, name: &str) {
        let file = moai_cli::lane_registry::entry_file(&self.sessions_dir(), name)
            .unwrap()
            .expect("the entry exists");
        let mut entry: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        entry["lease_until"] = json!(0);
        fs::write(&file, serde_json::to_vec(&entry).unwrap()).unwrap();
    }

    /// A reviewed card whose auditor was assigned as `<S_AUD>:<key>` (a session id with a worktree
    /// key, as a lane's identity is written), and the refusal `S_OTHER` gets for a PASS verdict.
    /// The ledger dump before and after the refusal is the same.
    fn refusal_for_other(&self, card: &str, before: &[String]) -> String {
        let mut cmd = self.home.command(&[
            "card",
            "verdict",
            card,
            "--head",
            &self.head,
            "--base",
            &self.base,
            "--verdict",
            "pass",
            "--tier",
            "0",
            "--evidence",
            "read the diff",
            "--project",
            &self.p,
        ]);
        let out = cmd
            .env("PATH", Self::path_env())
            .env(SESSION_VAR, S_OTHER)
            .stdin(Stdio::null())
            .output()
            .expect("run moai");
        self.refused(&out, "the auditor assigned to", before);
        envelope(&out)["error"]["message"]
            .as_str()
            .unwrap()
            .to_string()
    }

    fn assign_with_key(&self, card: &str) {
        let auditor = format!("{S_AUD}:0123456789ab");
        result(&self.card_cmd(
            None,
            &["assign", card, "--auditor", &auditor, "--by", "leader"],
        ));
    }
}

/// SPEC-20261206-dead-session-blockers AC-2 (REQ-3): the refusal for a session that is not the
/// assigned auditor says the assigned session's launcher has exited when its `.live` file is not
/// locked and its registry lease ended, prints the exact `card assign` line for this session, and
/// writes nothing.
#[test]
fn dead_auditor_launcher_exited_is_named_with_the_assign_line() {
    let w = World::new();
    let name = w.reviewed_card();
    // The assignment happens while the auditor's lease still runs
    // (SPEC-20261217-session-registry-cleanup REQ-8 refuses an assign of an ended lease); the
    // launcher then leaves, and the verdict is the call that names the dead state.
    w.register(AUDITOR_NAME, S_AUD);
    w.assign_with_key(&name);
    fs::write(w.sessions_dir().join(format!("{AUDITOR_NAME}.live")), b"").unwrap();
    w.end_registry_lease(AUDITOR_NAME);
    let before = w.dump();
    let message = w.refusal_for_other(&name, &before);
    assert!(message.contains("launcher exited"), "{message}");
    assert!(!message.contains("still running"), "{message}");
    assert!(!message.contains("unknown"), "{message}");
    let line = format!("moai card assign {name} --auditor {S_OTHER} --by leader");
    assert!(
        message.contains(&line),
        "the line {line:?} is missing: {message}"
    );
    assert!(w.events(&name).is_empty());
}

/// SPEC-20261206-dead-session-blockers AC-2 (REQ-3): a held `.live` lock reads as `still running`,
/// and the `card assign` line is printed all the same.
#[test]
fn dead_auditor_still_running_is_named_with_the_assign_line() {
    let w = World::new();
    let name = w.reviewed_card();
    w.register(AUDITOR_NAME, S_AUD);
    let _held = moai_cli::session::lock_named_live(&w.sessions_dir(), AUDITOR_NAME).unwrap();
    w.assign_with_key(&name);
    let before = w.dump();
    let message = w.refusal_for_other(&name, &before);
    assert!(message.contains("still running"), "{message}");
    assert!(!message.contains("launcher exited"), "{message}");
    assert!(!message.contains("unknown"), "{message}");
    let line = format!("moai card assign {name} --auditor {S_OTHER} --by leader");
    assert!(
        message.contains(&line),
        "the line {line:?} is missing: {message}"
    );
    assert!(w.events(&name).is_empty());
}

/// SPEC-20261206-dead-session-blockers AC-2 (REQ-4): an assigned session no registry entry names
/// has no readable liveness: the refusal says `unknown` with the reason the registry reader gives,
/// prints the `card assign` line, and writes nothing.
#[test]
fn dead_auditor_unreadable_liveness_says_unknown_with_the_assign_line() {
    let w = World::new();
    let name = w.reviewed_card();
    // The assignment happens while a registry entry names the auditor
    // (SPEC-20261217-session-registry-cleanup REQ-7 refuses an assign nothing resolves); the
    // entry is gone when the verdict runs, so no liveness can be read.
    w.register(AUDITOR_NAME, S_AUD);
    w.assign_with_key(&name);
    let file = moai_cli::lane_registry::entry_file(&w.sessions_dir(), AUDITOR_NAME)
        .unwrap()
        .expect("the entry exists");
    fs::remove_file(&file).unwrap();
    let before = w.dump();
    let message = w.refusal_for_other(&name, &before);
    let (state, detail) = moai_cli::lane_registry::liveness_of_session(&w.project, S_AUD);
    assert!(matches!(state, moai_cli::lane_registry::Liveness::Unknown));
    let reason = detail["reason"].as_str().unwrap();
    assert!(
        message.contains(&format!("unknown: {reason}")),
        "the reason {reason:?} is missing: {message}"
    );
    assert!(!message.contains("launcher exited"), "{message}");
    assert!(!message.contains("still running"), "{message}");
    let line = format!("moai card assign {name} --auditor {S_OTHER} --by leader");
    assert!(
        message.contains(&line),
        "the line {line:?} is missing: {message}"
    );
    assert!(w.events(&name).is_empty());
}
