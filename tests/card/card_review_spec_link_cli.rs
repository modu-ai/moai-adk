//! `moai card review` and the SPEC link of a tier 2 head (SPEC-20261209-card-review-spec-link,
//! REQ-1 to REQ-5, REQ-8, REQ-9): the review reads the head of the reserved branch and refuses
//! before it writes when that head changes a tier 2 floor path while the card names no approved
//! SPEC. Every test runs on a temporary home and a temporary repository whose integration branch
//! is `integ`; the lane works in a linked worktree on `lane`.

// check-affected: when-changed src/card/work.rs
use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const FIXTURE_SPEC: &str = "SPEC-20261125-fixture";
const OTHER_SPEC: &str = "SPEC-20261201-other";
/// A tier 2 floor path: `.github/` is on the floor (`gate::TIER2_PREFIXES`).
const FLOOR_FILE: &str = ".github/ci.yml";

fn profile() -> Vec<u8> {
    json!({
        "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
        "development_methods": ["sdd"], "hosts": ["claude"],
        "work_flow": {"flow": "m-flow", "integration_branch": "integ"},
    })
    .to_string()
    .into_bytes()
}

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

/// A commit message that names `spec` in its `Moai-Spec` trailer.
fn signed(subject: &str, spec: &str) -> String {
    format!("{subject}\n\nMoai-Spec: {spec}\nMoai-Verified: none")
}

/// The SPEC the card links, approved (`spec check` passes it with no finding).
const APPROVED_SPEC: &str = r#"---
id: SPEC-20261125-fixture
title: "fixture"
status: approved
revision: 1
created: 2026-11-25
approval: {by: user, at: 2026-11-25, basis: "the fixture approval", digest: "sha256:9ef44414c95ef72f835c1b846fbc6bf6ab8a2320af7539f4796471053651e686"}
---

# fixture

## Intent

A fixture SPEC that is approved, so a tier 2 head has a SPEC to land under.

## Docs

none: a test fixture that no reader of the product ever sees.

## Requirements

- REQ-1: When the fixture runs, the fixture shall pass. · failure: none — nothing can fail here.

## Acceptance

- AC-1 (REQ-1): the fixture passes · verify: `true`

## Scope

- write: `.github/`

## Plan

1. The fixture needs no step.

## Interview

- Q1: Is this a fixture? → A: yes.
"#;

/// [`APPROVED_SPEC`] as a draft with no recorded approval.
fn draft_spec() -> String {
    APPROVED_SPEC
        .lines()
        .filter(|l| !l.starts_with("approval:"))
        .map(|l| {
            if l == "status: approved" {
                "status: draft"
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn git_executable() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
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

/// The strings of `answer["warnings"]`; none when the key is absent.
fn warnings(answer: &Value) -> Vec<String> {
    answer["warnings"]
        .as_array()
        .map(|all| {
            all.iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    wt: PathBuf,
}

impl World {
    /// A repository on `integ` (target/ ignored) and the lane's linked worktree on `lane`.
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "integ"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        fs::write(project.join(".gitignore"), "target/\n").unwrap();
        git(&project, &["add", "a.txt", ".gitignore"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let wt = home.path().join("lane-wt");
        git(
            &project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane",
                wt.to_str().unwrap(),
                "integ",
            ],
        );
        World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            wt,
        }
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, profile()).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        let mut cmd: Command = self.home.command(&all);
        cmd.env("MOAI_GIT_BIN", git_executable());
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    /// A card of `kind` with `scope`, made ready; its name.
    fn ready(&self, kind: &str, scope: &str) -> String {
        let added = result(&self.card(
            None,
            &[
                "add", "--title", "fixture", "--kind", kind, "--scope", scope, "--ac", "one",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        name
    }

    /// A task card with `scope`, taken by the lane in its worktree on `lane`; its name and the
    /// generation of its reservation.
    fn taken(&self, kind: &str, scope: &str) -> (String, i64) {
        let name = self.ready(kind, scope);
        let took = result(&self.card(
            Some(S_A),
            &[
                "take",
                &name,
                "--worktree",
                self.wt.to_str().unwrap(),
                "--branch",
                "lane",
            ],
        ));
        (name, took["reservation"]["generation"].as_i64().unwrap())
    }

    /// A commit on `lane` that sets `path`.
    fn commit(&self, path: &str, content: &str, message: &str) {
        let full = self.wt.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, content).unwrap();
        git(&self.wt, &["add", path]);
        git(&self.wt, &["commit", "-q", "-m", message]);
    }

    /// Links `card` to the fixture SPEC as `text` gives it: the primary checkout holds the file
    /// for `card spec`, and the lane commits it, so the head holds it as well.
    fn link_spec(&self, card: &str, text: &str) {
        let sub = format!("specs/{FIXTURE_SPEC}/spec.md");
        let primary = moai_cli::state_root::path(&self.project, &sub);
        fs::create_dir_all(primary.parent().unwrap()).unwrap();
        fs::write(&primary, text).unwrap();
        let in_lane = moai_cli::state_root::path(&self.wt, &sub);
        let relative = in_lane.strip_prefix(&self.wt).unwrap().to_str().unwrap();
        self.commit(relative, text, &signed("the SPEC", FIXTURE_SPEC));
        result(&self.card(None, &["spec", card, FIXTURE_SPEC]));
    }

    fn review(&self, card: &str, generation: i64) -> Output {
        let generation = generation.to_string();
        self.card(Some(S_A), &["review", card, "--generation", &generation])
    }

    /// Every row of the ledger tables a refused review must leave as they were.
    fn dump(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut out = Vec::new();
        for table in [
            "card",
            "card_note",
            "reservation",
            "reservation_scope",
            "event",
        ] {
            let mut st = l
                .conn()
                .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
                .unwrap();
            let n = st.column_count();
            let rows = st
                .query_map([], |r| {
                    let mut line = format!("{table}:");
                    for i in 0..n {
                        line.push_str(&format!("{:?}|", r.get_ref(i)?));
                    }
                    Ok(line)
                })
                .unwrap();
            out.extend(rows.map(Result::unwrap));
        }
        out
    }

    /// How many `card.review` events the ledger holds.
    fn review_events(&self) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT count(*) FROM event WHERE kind = 'card.review'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn state(&self, card: &str) -> String {
        let shown = result(&self.card(None, &["show", card]));
        shown["state"].as_str().unwrap().to_string()
    }

    /// Asserts a refusal that wrote nothing: exit 1, `ok` false, a message that holds every
    /// needle, the ledger as it was, the card still `active` and no `card.review` event. Returns
    /// the message.
    fn refuse(&self, card: &str, out: &Output, needles: &[&str], before: &[String]) -> String {
        assert_eq!(
            out.status.code(),
            Some(1),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let v = envelope(out);
        assert_eq!(v["ok"], json!(false), "{v}");
        let message = v["error"]["message"].as_str().unwrap().to_string();
        for needle in needles {
            assert!(
                message.contains(needle),
                "the reason lacks {needle}: {message}"
            );
        }
        assert_eq!(
            &self.dump(),
            before,
            "the refused review wrote to the ledger"
        );
        assert_eq!(self.state(card), "active");
        assert_eq!(self.review_events(), 0, "a card.review event exists");
        message
    }
}

/// AC-1 (REQ-1, REQ-2, REQ-3): a head that changes a tier 2 floor path on a card with no SPEC
/// link is refused; the answer names the floor path and the fix, and the ledger is untouched.
#[test]
fn review_refuses_floor_head_without_spec_link() {
    let w = World::new();
    let (card, g) = w.taken("task", ".github/");
    w.commit(FLOOR_FILE, "name: ci\n", "the floor change");
    let before = w.dump();

    let out = w.review(&card, g);
    let message = w.refuse(
        &card,
        &out,
        &[
            FLOOR_FILE,
            "moai card spec",
            "tier 2 floor paths",
            "names no SPEC",
            "the card was not sent to review and the ledger is unchanged",
        ],
        &before,
    );
    assert!(message.contains(&card), "{message}");
}

/// AC-2 (REQ-1, D-5): a card that links a SPEC that is not approved is refused as well.
#[test]
fn review_refuses_floor_head_with_unapproved_spec() {
    let w = World::new();
    let (card, g) = w.taken("task", ".github/");
    w.link_spec(&card, &draft_spec());
    w.commit(
        FLOOR_FILE,
        "name: ci\n",
        &signed("the floor change", FIXTURE_SPEC),
    );
    let before = w.dump();

    let out = w.review(&card, g);
    w.refuse(
        &card,
        &out,
        &[
            FLOOR_FILE,
            "not approved",
            "the card was not sent to review",
        ],
        &before,
    );
}

/// AC-2 (REQ-1): a floor head under an approved linked SPEC passes and the answer names the tier.
#[test]
fn review_accepts_floor_head_with_approved_spec() {
    let w = World::new();
    let (card, g) = w.taken("task", ".github/");
    w.link_spec(&card, APPROVED_SPEC);
    w.commit(
        FLOOR_FILE,
        "name: ci\n",
        &signed("the floor change", FIXTURE_SPEC),
    );

    let got = result(&w.review(&card, g));
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["spec_gate"]["checked"], json!(true), "{got}");
    assert_eq!(got["spec_gate"]["tier"], json!(2), "{got}");
    assert_eq!(
        got["spec_gate"]["floor_paths"],
        json!([FLOOR_FILE]),
        "{got}"
    );
    assert_eq!(got["spec_gate"]["problem"], Value::Null, "{got}");
    assert_eq!(warnings(&got), Vec::<String>::new(), "{got}");
    assert_eq!(w.state(&card), "review");
}

/// AC-2 (REQ-1): a head with no tier 2 path passes with no SPEC link at all.
#[test]
fn review_accepts_non_floor_head_without_link() {
    let w = World::new();
    let (card, g) = w.taken("task", "docs/a/");
    w.commit("docs/a/x.txt", "x\n", "the lane change");

    let got = result(&w.review(&card, g));
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["spec_gate"]["checked"], json!(true), "{got}");
    assert_eq!(got["spec_gate"]["tier"], json!(0), "{got}");
    assert_eq!(got["spec_gate"]["problem"], Value::Null, "{got}");
    assert_eq!(warnings(&got), Vec::<String>::new(), "{got}");
}

/// AC-2 (REQ-1): the refusal needs a card that changes the repository; a research card names no
/// SPEC and its review is not judged.
#[test]
fn review_accepts_floor_head_of_a_card_that_changes_nothing() {
    let w = World::new();
    let (card, g) = w.taken("research", ".github/");
    w.commit(FLOOR_FILE, "name: ci\n", "the floor change");

    let got = result(&w.review(&card, g));
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["spec_gate"]["checked"], json!(true), "{got}");
    assert_eq!(got["spec_gate"]["tier"], json!(2), "{got}");
    assert_eq!(got["spec_gate"]["problem"], Value::Null, "{got}");
}

/// AC-3 (REQ-4, D-8): a reservation with no worktree and branch, and one whose worktree folder is
/// gone, review as before: `checked: false` with a reason, no warning, no refusal, even when the
/// branch holds a floor change.
#[test]
fn review_without_worktree_is_not_checked() {
    // No worktree and no branch in the reservation.
    let w = World::new();
    let name = w.ready("task", ".github/");
    let took = result(&w.card(Some(S_A), &["take", &name]));
    let g = took["reservation"]["generation"].as_i64().unwrap();
    let got = result(&w.review(&name, g));
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["spec_gate"]["checked"], json!(false), "{got}");
    assert!(
        got["spec_gate"]["reason"]
            .as_str()
            .is_some_and(|r| !r.is_empty()),
        "{got}"
    );
    assert_eq!(warnings(&got), Vec::<String>::new(), "{got}");

    // A worktree folder that is gone, on a branch that holds a floor change.
    let w = World::new();
    let (card, g) = w.taken("task", ".github/");
    w.commit(FLOOR_FILE, "name: ci\n", "the floor change");
    fs::remove_dir_all(&w.wt).unwrap();
    let got = result(&w.review(&card, g));
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["spec_gate"]["checked"], json!(false), "{got}");
    assert!(
        got["spec_gate"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("worktree")),
        "{got}"
    );
    assert_eq!(warnings(&got), Vec::<String>::new(), "{got}");
}

/// AC-6 (REQ-8, REQ-9): a commit whose `Moai-Spec` trailer names another SPEC than the card's link
/// gives a warning with both ids, and the review still succeeds.
#[test]
fn review_warns_when_head_trailer_names_another_spec() {
    let w = World::new();
    let (card, g) = w.taken("task", "docs/a/");
    w.link_spec(&card, APPROVED_SPEC);
    w.commit(
        "docs/a/x.txt",
        "x\n",
        &signed("the lane change", OTHER_SPEC),
    );

    let got = result(&w.review(&card, g));
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["spec_gate"]["checked"], json!(true), "{got}");
    let listed = warnings(&got);
    assert_eq!(listed.len(), 1, "{got}");
    for id in [FIXTURE_SPEC, OTHER_SPEC] {
        assert!(listed[0].contains(id), "the warning lacks {id}: {listed:?}");
    }
    assert!(
        got["spec_gate"]["mismatch"].as_str().is_some(),
        "the answer carries the mismatch: {got}"
    );
}

/// AC-6 (REQ-8): a card with no link whose commits name a SPEC gets the same warning.
#[test]
fn review_warns_when_head_trailer_names_a_spec_and_the_card_has_none() {
    let w = World::new();
    let (card, g) = w.taken("task", "docs/a/");
    w.commit(
        "docs/a/x.txt",
        "x\n",
        &signed("the lane change", OTHER_SPEC),
    );

    let got = result(&w.review(&card, g));
    assert_eq!(got["state"], json!("review"), "{got}");
    let listed = warnings(&got);
    assert_eq!(listed.len(), 1, "{got}");
    assert!(listed[0].contains(OTHER_SPEC), "{listed:?}");
}
