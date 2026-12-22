//! `moai card submit` (card C-503, NeXT-Flow 2 step 1): one command that checks the worktree and
//! the cheap gates, takes or reuses the PASS receipt, writes the READY note from it, sends the
//! card to review and gives its paths back. Every test runs on a temporary home and a temporary
//! repository whose integration branch is `integ`; the lane works in a linked worktree on `lane`.
//! The long check is replaced by a debug-only test program (`MOAI_TEST_SUBMIT_CHECK`).

#![cfg(unix)]

// check-affected: when-changed src/card/work.rs
use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const WORKTREE_KEY: &str = "0123456789ab";

fn profile() -> Vec<u8> {
    json!({
        "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
        "development_methods": ["sdd"], "hosts": ["claude"],
        "work_flow": {"flow": "m-flow", "integration_branch": "integ"},
        "shared_files": ["tools/lock.json"],
    })
    .to_string()
    .into_bytes()
}

/// [`profile`] with the one declared check `command`, in the schema that holds `checks`.
fn declaring_profile(command: &str) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(&profile()).unwrap();
    value["schema_version"] = json!(2);
    value["checks"] = json!([{"id": "typecheck", "command": command}]);
    value.to_string().into_bytes()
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

/// A commit message with the trailer block of the lane session.
fn signed(subject: &str) -> String {
    format!(
        "{subject}\n\nMoai-Spec: SPEC-20261125-fixture\nMoai-Session: {S_A}:{WORKTREE_KEY}\nMoai-Verified: none"
    )
}

/// The SPEC the commits' `Moai-Spec` trailer names, approved, so a tier 2 hand-in has a SPEC to
/// land under (`spec check` passes it with no finding).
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

A fixture SPEC that is approved, so a tier 2 hand-in has a SPEC to land under.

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

fn dump_tables(conn: &Connection, tables: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for table in tables {
        let mut st = conn
            .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
            .unwrap();
        let n = st.column_count();
        let lines: Vec<String> = st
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
        out.extend(lines);
    }
    out
}

/// The rows of `sql`, one line each under `label`, without the columns named in `skip`.
fn dump_rows(conn: &Connection, label: &str, sql: &str, skip: &[&str]) -> Vec<String> {
    let mut st = conn.prepare(sql).unwrap();
    let names: Vec<String> = st.column_names().map(|n| n.to_string()).collect();
    let rows = st
        .query_map([], |r| {
            let mut line = format!("{label}:");
            for (i, name) in names.iter().enumerate() {
                if !skip.contains(&name.as_str()) {
                    line.push_str(&format!("{:?}|", r.get_ref(i)?));
                }
            }
            Ok(line)
        })
        .unwrap();
    let mut out = Vec::new();
    for row in rows {
        out.push(row.unwrap());
    }
    out
}

/// The text of the READY note of a shown card, or a panic when it has none.
fn ready_note(shown: &Value) -> String {
    shown["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["body"].as_str())
        .find(|b| b.starts_with("LANE-READY-INTEGRATION"))
        .unwrap_or_else(|| panic!("no READY note on the card: {shown}"))
        .to_string()
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    wt: PathBuf,
    /// What every `card` call writes as the primary checkout's profile.
    profile: Vec<u8>,
}

impl World {
    /// A repository on `integ` (target/ ignored) and the lane's linked worktree on `lane`.
    fn new() -> Self {
        World::seeded(profile(), &[])
    }

    /// A Rust-and-declared repository: a root `Cargo.toml`, a source file and a committed profile
    /// whose one declared check is `command`, all on `integ` before the lane's worktree.
    fn declaring(command: &str) -> Self {
        let profile = declaring_profile(command);
        World::seeded(
            profile.clone(),
            &[
                ("Cargo.toml", b"[package]\nname = \"demo\"\n"),
                ("src/lib.rs", b"// a\n"),
                (moai_cli::project_state!("project.yaml"), &profile),
            ],
        )
    }

    /// The repository of [`World::new`] whose first commit also holds `files`.
    fn seeded(profile: Vec<u8>, files: &[(&str, &[u8])]) -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "integ"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        fs::write(project.join(".gitignore"), "target/\n").unwrap();
        git(&project, &["add", "a.txt", ".gitignore"]);
        for (rel, bytes) in files {
            let path = project.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, bytes).unwrap();
            git(&project, &["add", rel]);
        }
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
            profile,
        }
    }

    fn card_env(&self, session: Option<&str>, args: &[&str], env: &[(&str, &Path)]) -> Output {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, &self.profile).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        let mut cmd: Command = self.home.command(&all);
        cmd.env("MOAI_GIT_BIN", git_executable());
        for (k, v) in env {
            cmd.env(k, v);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_env(session, args, &[])
    }

    /// A task card with the given criteria and scope, taken by the lane in its worktree; its
    /// name and the generation of its reservation.
    fn taken(&self, scope: &str, criteria: &[&str]) -> (String, i64) {
        let mut args = vec![
            "add", "--title", "fixture", "--kind", "task", "--scope", scope,
        ];
        for c in criteria {
            args.push("--ac");
            args.push(c);
        }
        let added = result(&self.card(None, &args));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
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

    /// Marks criterion `seq` met as the lane, with `evidence`.
    fn met(&self, card: &str, generation: i64, seq: i64, evidence: &str) {
        let (generation, seq) = (generation.to_string(), seq.to_string());
        result(&self.card(
            Some(S_A),
            &[
                "criterion",
                card,
                &seq,
                "--generation",
                &generation,
                "--met",
                "--evidence",
                evidence,
            ],
        ));
    }

    /// Like [`World::taken`], with every criterion already met.
    fn taken_met(&self, scope: &str, criteria: &[&str]) -> (String, i64) {
        let (name, g) = self.taken(scope, criteria);
        for seq in 1..=criteria.len() as i64 {
            self.met(&name, g, seq, "the fixture test");
        }
        (name, g)
    }

    /// A commit on `lane` that sets `path`.
    fn commit(&self, path: &str, content: &str, message: &str) {
        let full = self.wt.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, content).unwrap();
        git(&self.wt, &["add", path]);
        git(&self.wt, &["commit", "-q", "-m", message]);
    }

    /// Links `card` to the approved fixture SPEC: the primary checkout holds the file for `card
    /// spec`, and the lane commits it, so its worktree reads it as the hand-in does.
    fn approve_spec(&self, card: &str) {
        self.approve_spec_text(card, APPROVED_SPEC);
    }

    /// [`World::approve_spec`] with the SPEC text given: a hand-in that must pass the Result
    /// lines rule (SPEC-20261216-landing-ledger-rules REQ-6) gives the text whose `## Result`
    /// holds a line per criterion.
    fn approve_spec_text(&self, card: &str, text: &str) {
        let id = "SPEC-20261125-fixture";
        let sub = format!("specs/{id}/spec.md");
        let primary = moai_cli::state_root::path(&self.project, &sub);
        fs::create_dir_all(primary.parent().unwrap()).unwrap();
        fs::write(&primary, text).unwrap();
        let in_lane = moai_cli::state_root::path(&self.wt, &sub);
        let relative = in_lane.strip_prefix(&self.wt).unwrap().to_str().unwrap();
        self.commit(relative, text, &signed("the approved SPEC"));
        result(&self.card(None, &["spec", card, id]));
    }

    fn head(&self) -> String {
        git(&self.wt, &["rev-parse", "HEAD"])
    }

    fn base(&self) -> String {
        git(&self.project, &["rev-parse", "integ"])
    }

    fn summary_line(&self, result: &str) -> String {
        format!(
            "check-affected base={} head={} targets=3 scans=listed:0 selection=card test-threads=5 diff_check=0 fmt=0 clippy=0 test=0 result={result}",
            &self.base()[..12],
            &self.head()[..12]
        )
    }

    /// The receipt of the head as a worktree that has run `check affected` leaves it.
    fn plant(&self, result: &str) {
        let dir = self
            .wt
            .join(format!("target/check-affected-{}", &self.head()[..12]));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("summary.txt"), self.summary_line(result) + "\n").unwrap();
    }

    /// A program that stands in for the long check: it records that it ran and writes a receipt
    /// with `result`. Arguments: worktree, base, head, out folder.
    fn seam(&self, result: &str) -> PathBuf {
        let script = self.home.path().join(format!("seam-{result}.sh"));
        let marker = self.marker();
        fs::write(
            &script,
            format!(
                "#!/bin/sh\necho ran >> '{}'\nmkdir -p \"$4\"\nprintf 'check-affected base=%s head=%s targets=1 scans=listed:0 selection=card test-threads=5 diff_check=0 fmt=0 clippy=0 test=0 result={result}\\n' \"$(printf %s \"$2\" | cut -c1-12)\" \"$(printf %s \"$3\" | cut -c1-12)\" > \"$4/summary.txt\"\n",
                marker.display()
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        script
    }

    fn marker(&self) -> PathBuf {
        self.home.path().join("seam-ran")
    }

    /// The FAIL program of [`World::seam`] that also leaves `log` in its out folder as
    /// `06-test.log`, the test log of a run that failed.
    fn seam_failing(&self, log: &Path) -> PathBuf {
        let inner = self.seam("FAIL");
        let script = self.home.path().join("seam-FAIL-log.sh");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\n'{}' \"$@\"\ncp '{}' \"$4/06-test.log\"\n",
                inner.display(),
                log.display()
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        script
    }

    /// The recorded check of the base (the integration tip): its summary names the base as its
    /// head and its test log lists `failing`; the folder, in the primary worktree.
    fn base_recorded(&self, failing: &[&str]) -> PathBuf {
        let base12 = self.base()[..12].to_string();
        let dir = self.project.join(format!("target/check-affected-{base12}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("summary.txt"),
            format!(
                "check-affected base={base12} head={base12} targets=3 scans=listed:0 test-threads=5 diff_check=0 fmt=0 clippy=0 test=1 result=FAIL\n"
            ),
        )
        .unwrap();
        fs::write(dir.join("06-test.log"), nextest_log(failing)).unwrap();
        dir
    }

    fn submit(&self, card: &str, generation: i64, extra: &[&str], seam: Option<&Path>) -> Output {
        let generation = generation.to_string();
        let mut args = vec!["submit", card, "--generation", &generation];
        args.extend_from_slice(extra);
        match seam {
            Some(s) => self.card_env(Some(S_A), &args, &[("MOAI_TEST_SUBMIT_CHECK", s)]),
            None => self.card(Some(S_A), &args),
        }
    }

    /// `card submit` with no check program named, so it runs `check affected --card` itself: a
    /// fake `cargo` first on `PATH` logs its arguments and exits 0, the declared check finds its
    /// log in `DECLARED_LOG` and the slot folder of this HOME sets no machine limit. Returns the
    /// answer, the log of the cargo calls and that of the declared check.
    fn submit_real(&self, card: &str, generation: i64) -> (Output, PathBuf, PathBuf) {
        let tools = self.home.path().join("tools");
        fs::create_dir_all(&tools).unwrap();
        common::write_executable(
            &tools.join("cargo"),
            "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/calls.log\"\nexit 0\n",
        );
        let slots = self.home.path().join(".cache/moai/heavy-slots");
        fs::create_dir_all(&slots).unwrap();
        fs::write(
            slots.join(moai_cli::heavy_slot::LIMITS_FILE),
            r#"{"max":2,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
        )
        .unwrap();
        let git_dir = git_executable().parent().unwrap().to_path_buf();
        let path = common::git::path_env_with(&[&tools, &git_dir]);
        let declared = self.home.path().join("declared.log");
        let generation = generation.to_string();
        let out = self.card_env(
            Some(S_A),
            &["submit", card, "--generation", &generation],
            &[
                ("PATH", Path::new(&path)),
                ("MOAI_TEST_MACHINE", Path::new("free_gb=1000,swap_pct=0")),
                ("DECLARED_LOG", &declared),
            ],
        );
        (out, tools.join("calls.log"), declared)
    }

    /// The words of the summary line that the check of the lane's head wrote.
    fn receipt_words(&self) -> Vec<String> {
        let path = self.wt.join(format!(
            "target/check-affected-{}/summary.txt",
            &self.head()[..12]
        ));
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        text.split_whitespace().map(str::to_string).collect()
    }

    fn dump(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        dump_tables(
            l.conn(),
            &[
                "card",
                "card_ac",
                "card_note",
                "reservation",
                "reservation_scope",
                "event",
            ],
        )
    }

    /// The ledger as [`World::dump`] reads it, without what one lease renewal changes and nothing
    /// else: the reservation's `lease_until` and `updated_at`, and the one `renew` event that
    /// names no `reason` (the extension `card review` gives names one).
    fn dump_minus_renewal(&self) -> Vec<String> {
        self.dump_without_events("0")
    }

    /// [`World::dump_minus_renewal`] without the events that `also` (an SQL condition) matches.
    fn dump_without_events(&self, also: &str) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut out = dump_tables(
            l.conn(),
            &["card", "card_ac", "card_note", "reservation_scope"],
        );
        out.extend(dump_rows(
            l.conn(),
            "reservation",
            "SELECT * FROM reservation ORDER BY 1, 2",
            &["lease_until", "updated_at"],
        ));
        out.extend(dump_rows(
            l.conn(),
            "event",
            &format!(
                "SELECT * FROM event WHERE NOT (kind = 'renew' \
                 AND json_extract(payload, '$.reason') IS NULL) AND NOT ({also}) ORDER BY 1, 2"
            ),
            &[],
        ));
        out
    }

    fn shown(&self, card: &str) -> Value {
        result(&self.card(None, &["show", card]))
    }

    /// How many lease renewals the ledger holds for the card. The extension that `card review`
    /// gives is also a `renew` event, and it names a `reason`; a renewal by itself does not.
    fn renew_events(&self, card: &str) -> i64 {
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT count(*) FROM event WHERE card_id = ?1 AND kind = 'renew' \
                 AND json_extract(payload, '$.reason') IS NULL",
                [id],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// Asserts a refusal that wrote nothing: exit 1, `ok` false, a message that holds every
    /// needle and the ledger as it was. Returns the message.
    fn refuse(&self, out: &Output, needles: &[&str], before: &[String]) -> String {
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
        assert_eq!(&self.dump(), before, "the refused call wrote to the ledger");
        message
    }
}

/// AC-1: with a PASS receipt of the head the command writes the READY note (first line
/// `LANE-READY-INTEGRATION <card> head=<40hex>`), sends the card to review and gives the paths
/// back, and its answer names the card, the head, the tier and the next card.
#[test]
fn a_passing_receipt_writes_the_ready_note_and_sends_the_card_to_review() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    w.plant("PASS");
    let head = w.head();

    let got = result(&w.submit(&card, g, &[], None));
    assert_eq!(got["head"], json!(head), "{got}");
    assert_eq!(got["tier"], json!(0), "{got}");
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["receipt"]["reused"], json!(true), "{got}");
    assert_eq!(got["given_back"], json!(["docs/a/"]), "{got}");
    assert!(
        got.get("next").is_some(),
        "the answer names the next card: {got}"
    );

    let shown = w.shown(&card);
    assert_eq!(shown["state"], json!("review"), "{shown}");
    let notes = shown["notes"].to_string();
    assert!(
        notes.contains(&format!("LANE-READY-INTEGRATION {card} head={head}")),
        "{notes}"
    );
    for line in [
        "criteria:",
        "1 met: the fixture test",
        "outside-scope: none",
        "tier: 0",
        "\\naudit-tier: 0\\n",
        "leftovers: none",
        "result=PASS",
    ] {
        assert!(notes.contains(line), "the note lacks {line}: {notes}");
    }
}

/// AC-2: a failing cheap gate (here the whitespace check and the trailer check) is reported with
/// every other failing gate, the long check is not started and the ledger is not written.
#[test]
fn a_failing_fast_gate_lists_every_failure_and_starts_nothing() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit(
        "docs/a/ws.txt",
        "trailing \n",
        "a commit with a bad SPEC trailer\n\nMoai-Spec: not-a-spec-id",
    );
    let seam = w.seam("PASS");
    let before = w.dump();

    let out = w.submit(&card, g, &[], Some(&seam));
    w.refuse(&out, &["diff_check", "trailers"], &before);
    assert!(!w.marker().exists(), "the long check was started");
}

/// AC-3 (first half): a tree that is not clean and a criterion that is still open are refused by
/// name, and nothing is written.
#[test]
fn a_dirty_tree_and_an_open_criterion_are_refused_by_name() {
    let w = World::new();
    let (card, g) = w.taken("docs/a/", &["one", "two"]);
    w.met(&card, g, 1, "the fixture test");
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    w.plant("PASS");
    fs::write(w.wt.join("scratch.txt"), "left over\n").unwrap();
    let before = w.dump();

    let out = w.submit(&card, g, &[], None);
    w.refuse(&out, &["scratch.txt"], &before);
    fs::remove_file(w.wt.join("scratch.txt")).unwrap();

    let out = w.submit(&card, g, &[], None);
    let message = w.refuse(&out, &["criterion 2"], &before);
    assert!(
        message.contains("two"),
        "names the criterion text: {message}"
    );
}

/// SPEC-20261218-target-output-clean AC-2 (REQ-3, REQ-4): in a project whose ignore list has no
/// `target/` line, the tool's own output under `target/` does not dirty the tree, while another
/// untracked file beside it is still refused by name.
#[test]
fn a_target_output_does_not_dirty_the_tree() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    // The fixture ignores `target/`; a project that is not Rust has no such line.
    w.commit(".gitignore", "", &signed("drop the target ignore line"));
    w.plant("PASS");
    fs::create_dir_all(w.wt.join("target/land-batch")).unwrap();
    fs::write(w.wt.join("target/land-batch/x.log"), "log\n").unwrap();
    fs::write(w.wt.join("scratch.txt"), "left over\n").unwrap();
    let before = w.dump();

    let out = w.submit(&card, g, &[], None);
    let message = w.refuse(&out, &["scratch.txt"], &before);
    assert!(!message.contains("target/"), "target/ was named: {message}");
    fs::remove_file(w.wt.join("scratch.txt")).unwrap();

    let got = result(&w.submit(&card, g, &[], None));
    assert_eq!(got["receipt"]["reused"], json!(true), "{got}");
}

/// AC-3 (second half): a path outside the reservation's scope is not refused; the note names it
/// on its `outside-scope:` line.
#[test]
fn a_path_outside_the_scope_is_written_to_the_note_and_not_refused() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    w.commit("other/y.txt", "y\n", &signed("a line in another place"));
    w.plant("PASS");

    let got = result(&w.submit(&card, g, &[], None));
    assert_eq!(got["outside_scope"], json!(["other/y.txt"]), "{got}");
    let notes = w.shown(&card)["notes"].to_string();
    assert!(notes.contains("outside-scope: other/y.txt"), "{notes}");
}

/// AC-4: a PASS receipt of the same head and base is quoted and the check is not started again;
/// without one the check runs once and its summary is quoted.
#[test]
fn a_receipt_of_the_same_head_is_quoted_and_without_one_the_check_runs_once() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let seam = w.seam("PASS");

    // With a receipt: not run again.
    w.plant("PASS");
    let got = result(&w.submit(&card, g, &[], Some(&seam)));
    assert_eq!(got["receipt"]["reused"], json!(true), "{got}");
    assert!(
        !w.marker().exists(),
        "the check ran although a receipt existed"
    );

    // Without a receipt on a second card: run once, summary quoted.
    let w = World::new();
    let (card2, g2) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let seam = w.seam("PASS");
    let got = result(&w.submit(&card2, g2, &[], Some(&seam)));
    assert_eq!(got["receipt"]["reused"], json!(false), "{got}");
    assert_eq!(fs::read_to_string(w.marker()).unwrap().lines().count(), 1);
    let notes = w.shown(&card2)["notes"].to_string();
    assert!(notes.contains("result=PASS"), "{notes}");
    assert_ne!(card, "", "the first card was used");
}

/// A reused check result ends with `reused_of=<folder>` after its `result=PASS`; it is still the
/// receipt of its head, so the submission passes without a new run and quotes the line.
#[test]
fn a_reused_summary_passes_the_ready_without_a_new_run() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let seam = w.seam("PASS");
    let dir =
        w.wt.join(format!("target/check-affected-{}", &w.head()[..12]));
    fs::create_dir_all(&dir).unwrap();
    let line = format!(
        "{} reused_of=/x/check-affected-aaaaaaaaaaaa",
        w.summary_line("PASS")
    );
    fs::write(dir.join("summary.txt"), format!("{line}\n")).unwrap();
    let got = result(&w.submit(&card, g, &[], Some(&seam)));
    assert_eq!(got["receipt"]["reused"], json!(true), "{got}");
    assert!(
        !w.marker().exists(),
        "the check ran although a receipt existed"
    );
    let notes = w.shown(&card)["notes"].to_string();
    assert!(notes.contains("reused_of="), "{notes}");
}

/// A check that does not pass refuses the submission: the summary is named and nothing is
/// written.
#[test]
fn a_failed_check_refuses_and_writes_nothing() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let seam = w.seam("FAIL");
    let before = w.dump_minus_renewal();

    let out = w.submit(&card, g, &[], Some(&seam));
    assert_eq!(out.status.code(), Some(1));
    let v = envelope(&out);
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("result=FAIL"), "{message}");
    // The one write the refused call leaves is the lease renewal before the check
    // (SPEC-20261206-dead-session-blockers REQ-5): the reservation's lease columns and one
    // `renew` event. Every other row of every table, the other reservation columns and every other
    // event are as they were.
    assert_eq!(
        w.dump_minus_renewal(),
        before,
        "the refused call wrote more than the lease renewal"
    );
    assert_eq!(
        w.renew_events(&card),
        1,
        "the lease renewal is the one write"
    );
}

/// The text of a nextest log in which `failing` did not pass: the line of each failing test when
/// it ended, and the recap after the summary, as `check affected` leaves it in `06-test.log`.
fn nextest_log(failing: &[&str]) -> String {
    let mut text = String::from("        PASS [   0.010s] (1/9) demo tests::fine\n");
    for (i, name) in failing.iter().enumerate() {
        text.push_str(&format!(
            "        FAIL [   0.020s] ({}/9) demo {name}\n",
            i + 2
        ));
    }
    text.push_str(&format!(
        "     Summary [   1.0s] 9 tests run: {} failed\n",
        failing.len()
    ));
    for (i, name) in failing.iter().enumerate() {
        text.push_str(&format!(
            "        FAIL [   0.020s] ({}/9) demo {name}\n",
            i + 2
        ));
    }
    text
}

/// SPEC-20261206-dead-session-blockers AC-4 (REQ-7, REQ-9): a FAIL check stops the submission as
/// before and the message lists, apart, the failing tests that the recorded check of the base
/// lists too, with that log folder; a test only this head fails is not listed.
#[test]
fn base_failure_a_failed_submit_lists_the_tests_the_base_log_also_lists() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let base_dir = w.base_recorded(&["shared::one", "only_in_base::two"]);
    let log = w.home.path().join("head-test.log");
    fs::write(&log, nextest_log(&["shared::one", "only_in_head::three"])).unwrap();
    let seam = w.seam_failing(&log);
    let before = w.dump_minus_renewal();

    let out = w.submit(&card, g, &[], Some(&seam));
    assert_eq!(out.status.code(), Some(1));
    let v = envelope(&out);
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("result=FAIL"), "{message}");
    assert!(
        message.contains("1 of the 2 failing test(s) also fail in the recorded check of the base"),
        "{message}"
    );
    assert!(message.contains("demo shared::one"), "{message}");
    for name in ["only_in_head::three", "only_in_base::two"] {
        assert!(!message.contains(name), "{name} is listed: {message}");
    }
    let folder = fs::canonicalize(&base_dir).unwrap();
    assert!(
        message.contains(folder.to_str().unwrap()),
        "the base log folder is missing: {message}"
    );
    assert_eq!(
        w.dump_minus_renewal(),
        before,
        "the refused call wrote more than the lease renewal"
    );
}

/// SPEC-20261206-dead-session-blockers AC-4 (REQ-8, REQ-9): with no recorded check of the base
/// the message says that no record was found, and the submission is refused as before.
#[test]
fn base_failure_a_failed_submit_without_a_base_log_says_no_record() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let log = w.home.path().join("head-test.log");
    fs::write(&log, nextest_log(&["shared::one"])).unwrap();
    let seam = w.seam_failing(&log);
    let before = w.dump_minus_renewal();

    let out = w.submit(&card, g, &[], Some(&seam));
    assert_eq!(out.status.code(), Some(1));
    let v = envelope(&out);
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("result=FAIL"), "{message}");
    assert!(
        message.contains("no record of the base's failures was found"),
        "{message}"
    );
    assert!(
        !message.contains("also fail in the recorded check"),
        "{message}"
    );
    assert_eq!(w.dump_minus_renewal(), before);
}

/// REQ-5: a check that runs is preceded by one renewal of the lane's own reservation, so a long
/// check cannot end the lease it runs under.
#[test]
fn submit_renews_the_lease_once_before_the_check_runs() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let seam = w.seam("PASS");
    assert_eq!(w.renew_events(&card), 0);

    result(&w.submit(&card, g, &[], Some(&seam)));
    assert_eq!(fs::read_to_string(w.marker()).unwrap().lines().count(), 1);
    assert_eq!(w.renew_events(&card), 1, "one renewal for one check");
}

/// REQ-5: with a PASS receipt of the head no check runs, so nothing is renewed.
#[test]
fn submit_renews_nothing_when_a_receipt_of_the_head_is_quoted() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    w.plant("PASS");
    let seam = w.seam("PASS");

    result(&w.submit(&card, g, &[], Some(&seam)));
    assert!(
        !w.marker().exists(),
        "the check ran although a receipt existed"
    );
    assert_eq!(w.renew_events(&card), 0);
}

/// REQ-6: a renewal the ledger refuses stops the hand-in before the check and writes nothing.
#[test]
fn submit_renews_refusal_names_the_card_and_writes_nothing() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    let before = w.dump();

    let err =
        moai_cli::card::submit::renew_before_check(&w.project, w.home.path(), &card, S_A, g + 1)
            .expect_err("another generation cannot be renewed");
    assert!(err.contains(&card), "{err}");
    assert!(err.contains("lease renewal"), "{err}");
    assert_eq!(w.dump(), before, "the refused renewal wrote to the ledger");
    assert_eq!(w.renew_events(&card), 0);
}

/// REQ-20, REQ-23, REQ-24, REQ-25 (AC-10): `--keep-open 2,3` hands in a card whose criteria 2 and
/// 3 are still open. The card ends in `review`, both stay `open`, and the READY note lists each
/// as `open (kept)` above exactly one `leftovers:` line.
#[test]
fn submit_keep_open_hands_in_with_the_named_criteria_still_open() {
    let w = World::new();
    let (card, g) = w.taken("docs/a/", &["one", "two", "three"]);
    w.met(&card, g, 1, "the fixture test");
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    w.plant("PASS");

    let got = result(&w.submit(&card, g, &["--keep-open", "2,3"], None));
    assert_eq!(got["state"], json!("review"), "{got}");

    let shown = w.shown(&card);
    assert_eq!(shown["state"], json!("review"), "{shown}");
    let status = |seq: i64| -> String {
        shown["criteria"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["seq"] == json!(seq))
            .unwrap()["status"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(status(1), "met");
    assert_eq!(status(2), "open", "a kept criterion stays open");
    assert_eq!(status(3), "open", "a kept criterion stays open");
    let ready = ready_note(&shown);
    for line in [
        "1 met: the fixture test",
        "2 open (kept): two",
        "3 open (kept): three",
        "result=PASS",
    ] {
        assert!(ready.contains(line), "the note lacks {line}: {ready}");
    }
    let leftovers = ready
        .lines()
        .filter(|l| l.starts_with("leftovers:"))
        .count();
    assert_eq!(leftovers, 1, "exactly one leftovers line: {ready}");
}

/// REQ-21 (AC-10): a number that names no criterion, a number whose criterion is not open and an
/// open criterion left out of the list each stop the command before any gate or check, name the
/// criterion and leave the ledger as it was.
#[test]
fn submit_keep_open_refuses_a_wrong_list_before_any_check_and_writes_nothing() {
    let w = World::new();
    let (card, g) = w.taken("docs/a/", &["one", "two", "three"]);
    w.met(&card, g, 1, "the fixture test");
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let seam = w.seam("PASS");
    let before = w.dump();

    // 9 is no criterion of the card (and 3 is left out).
    let out = w.submit(&card, g, &["--keep-open", "2,9"], Some(&seam));
    w.refuse(&out, &["criterion 9", "criterion 3 is open"], &before);
    // 1 is met, not open.
    let out = w.submit(&card, g, &["--keep-open", "1,2,3"], Some(&seam));
    w.refuse(&out, &["criterion 1, which is met"], &before);
    // 3 is open and left out.
    let out = w.submit(&card, g, &["--keep-open", "2"], Some(&seam));
    let message = w.refuse(
        &out,
        &["criterion 3 is open and not named in --keep-open", "three"],
        &before,
    );
    assert!(
        message.contains("ledger unchanged"),
        "the refusal says so: {message}"
    );
    assert!(!w.marker().exists(), "a check was started");
}

/// REQ-22 (AC-10): without `--keep-open` an open criterion is refused by name, as before.
#[test]
fn submit_keep_open_absent_still_refuses_an_open_criterion() {
    let w = World::new();
    let (card, g) = w.taken("docs/a/", &["one", "two"]);
    w.met(&card, g, 1, "the fixture test");
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    w.plant("PASS");
    let before = w.dump();

    let out = w.submit(&card, g, &[], None);
    let message = w.refuse(&out, &["criterion 2 is still open"], &before);
    assert!(
        !message.contains("--keep-open names") && !message.contains("not named in --keep-open"),
        "the old refusal, not the new one: {message}"
    );
}

/// REQ-20 (AC-10): `--keep-open` accepts open criteria and changes no other step: a card with no
/// criterion met is still refused.
#[test]
fn submit_keep_open_does_not_accept_a_card_with_no_criterion_met() {
    let w = World::new();
    let (card, g) = w.taken("docs/a/", &["one", "two"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    w.plant("PASS");
    let before = w.dump();

    let out = w.submit(&card, g, &["--keep-open", "1,2"], None);
    w.refuse(&out, &["no criterion of the card is met"], &before);
}

/// The tier is the floor of the changed paths; a tier 2 head needs the lane's guard-mutant lines
/// (`--mutants FILE`) and the note carries them.
#[test]
fn a_tier_two_head_needs_the_guard_mutant_lines_and_the_note_carries_them() {
    let w = World::new();
    let (card, g) = w.taken_met(".github/", &["one"]);
    // A tier 2 range lands under an approved SPEC; the hand-in asks for one first. The SPEC's
    // `## Result` holds a line per criterion, so the hand-in passes the Result lines rule
    // (SPEC-20261216-landing-ledger-rules REQ-6) and the refusal below is the mutants one.
    w.approve_spec_text(&card, APPROVED_SPEC_WITH_RESULT);
    w.commit(".github/ci.yml", "name: x\n", &signed("a workflow"));
    w.plant("PASS");
    let before = w.dump();

    let out = w.submit(&card, g, &[], None);
    w.refuse(&out, &["--mutants"], &before);

    let file = w.home.path().join("mutants.txt");
    fs::write(
        &file,
        "guard-mutant: test_a | removed the check | exit 100\nguard-mutant: test_b | removed the scan | exit 100\n",
    )
    .unwrap();
    let got = result(&w.submit(&card, g, &["--mutants", file.to_str().unwrap()], None));
    assert_eq!(got["tier"], json!(2), "{got}");
    let notes = w.shown(&card)["notes"].to_string();
    for line in [
        "tier: 2",
        "\\naudit-tier: 2\\n",
        "guard-mutant: test_a | removed the check | exit 100",
        "guard-mutant: test_b | removed the scan | exit 100",
    ] {
        assert!(notes.contains(line), "the note lacks {line}: {notes}");
    }
}

/// SPEC-20261206-land-preflight AC-4 (REQ-7): a range that changes a tier 2 floor path from a card
/// that names no SPEC is refused before the check starts: the reason names the path and the way
/// out, the check program never ran and the ledger is as it was.
#[test]
fn floor_spec_a_tier_two_range_with_no_approved_spec_is_refused_before_the_check() {
    let w = World::new();
    let (card, g) = w.taken_met(".github/", &["one"]);
    w.commit(".github/ci.yml", "name: x\n", &signed("a workflow"));
    let seam = w.seam("PASS");
    let before = w.dump();

    let out = w.submit(&card, g, &[], Some(&seam));
    let why = w.refuse(
        &out,
        &[
            ".github/ci.yml",
            "tier 2 floor",
            "names no SPEC",
            "moai card spec",
        ],
        &before,
    );
    assert!(!why.contains("--mutants"), "the SPEC comes first: {why}");
    assert!(!w.marker().exists(), "the check ran: {why}");
}

/// REQ-7 from the other side: the same range with an approved SPEC is not refused for it.
#[test]
fn floor_spec_an_approved_spec_lets_a_tier_two_range_through() {
    let w = World::new();
    let (card, g) = w.taken_met(".github/", &["one"]);
    // The SPEC's `## Result` holds a line per criterion, so the hand-in passes the Result lines
    // rule too (SPEC-20261216-landing-ledger-rules REQ-6).
    w.approve_spec_text(&card, APPROVED_SPEC_WITH_RESULT);
    w.commit(".github/ci.yml", "name: x\n", &signed("a workflow"));
    w.plant("PASS");
    let file = w.home.path().join("mutants.txt");
    fs::write(
        &file,
        "guard-mutant: test_a | removed the check | exit 100\n",
    )
    .unwrap();
    let got = result(&w.submit(&card, g, &["--mutants", file.to_str().unwrap()], None));
    assert_eq!(got["tier"], json!(2), "{got}");
    assert_eq!(got["state"], json!("review"), "{got}");
}

/// A range below tier 2 needs no SPEC at the hand-in: the landing keeps its own rule for it.
#[test]
fn floor_spec_a_range_below_tier_two_needs_no_spec() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    w.plant("PASS");
    let got = result(&w.submit(&card, g, &[], None));
    assert_eq!(got["tier"], json!(0), "{got}");
    assert_eq!(got["state"], json!("review"), "{got}");
}

/// AC-3, AC-4 (first half): the integration tip moved on while the lane worked, so the tip is not
/// on the head's first-parent line and the merge base is older than the tip. The submit answer
/// warns with the join procedure the refusal names and is not refused.
#[test]
fn a_stale_head_is_warned_with_the_join_procedure_and_not_refused() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    fs::write(w.project.join("integ.txt"), "integ\n").unwrap();
    git(&w.project, &["add", "integ.txt"]);
    git(&w.project, &["commit", "-q", "-m", "the tip moved on"]);
    let seam = w.seam("PASS");

    let got = result(&w.submit(&card, g, &[], Some(&seam)));
    assert_eq!(got["state"], json!("review"), "{got}");
    let text = warnings_text(&got);
    assert!(text.contains("first-parent"), "the stale warning: {text}");
    assert!(text.contains("merge --no-ff"), "the join command: {text}");
    assert!(
        text.contains("older than the integration tip"),
        "the old merge base: {text}"
    );
}

/// AC-1: a head whose base equals the local integration tip draws no stale_base warning. The
/// warnings used to compare the branch name against commit hashes, so every such submit was
/// warned (four lanes re-measured and reported the same misfire).
#[test]
fn a_head_based_on_the_local_tip_is_not_warned_as_stale() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let seam = w.seam("PASS");

    let got = result(&w.submit(&card, g, &[], Some(&seam)));
    assert_eq!(got["state"], json!("review"), "{got}");
    let text = warnings_text(&got);
    assert!(
        !text.contains("first-parent"),
        "no stale_base warning on a tip-equal base: {text}"
    );
    assert!(
        !text.contains("older than the integration tip"),
        "no old-base warning: {text}"
    );
}

/// AC-4 (second half): a commit of the submitted range whose patch-id equals a commit already on
/// the integration branch is warned about, not refused.
#[test]
fn a_patch_id_copy_on_the_integration_branch_is_warned() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    fs::create_dir_all(w.project.join("docs/a")).unwrap();
    fs::write(w.project.join("docs/a/copy.txt"), "same\n").unwrap();
    git(&w.project, &["add", "docs/a/copy.txt"]);
    git(&w.project, &["commit", "-q", "-m", "already landed"]);
    w.commit(
        "docs/a/copy.txt",
        "same\n",
        &signed("the same change again"),
    );
    let seam = w.seam("PASS");

    let got = result(&w.submit(&card, g, &[], Some(&seam)));
    assert_eq!(got["state"], json!("review"), "{got}");
    let text = warnings_text(&got);
    assert!(
        text.contains("already on the integration branch"),
        "the copied commit: {text}"
    );
}

/// AC-5: a shared-file path the card wrote through a recorded line-lease is not listed in
/// outside_scope again (the lease events are the record of a legal write; the re-submission of a
/// reopened card kept listing it).
#[test]
fn a_line_lease_path_is_not_listed_in_outside_scope_again() {
    let w = World::new();
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    fs::create_dir_all(w.wt.join("tools")).unwrap();
    w.commit("tools/lock.json", "{}\n", &signed("the shared line"));
    let generation = g.to_string();
    // `--project` must come before `--`: everything after `--` is the leased command.
    result(&w.card(
        Some(S_A),
        &[
            "line-lease",
            &card,
            "--generation",
            &generation,
            "--path",
            "tools/lock.json",
            "--project",
            &w.p,
            "--",
            "true",
        ],
    ));
    let seam = w.seam("PASS");

    let got = result(&w.submit(&card, g, &[], Some(&seam)));
    assert_eq!(got["state"], json!("review"), "{got}");
    let outside: Vec<String> = got["outside_scope"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        !outside.contains(&"tools/lock.json".to_string()),
        "the leased path is still outside: {outside:?}"
    );
}

// ---- SPEC-20261221-declared-checks-with-rust AC-9 (REQ-15) --------------------------------------

/// With no check program named, the READY check result of a Rust-and-declared repository comes
/// from the run `card submit` starts itself, whose plan holds the cargo steps and then the declared
/// check. The fixture has no area or scan table, so this Rust change takes the full set; the
/// refusing half below holds the narrowed `selection=card` line.
#[test]
fn submit_mixed() {
    let w = World::declaring("echo run >> \"$DECLARED_LOG\"");
    let (card, g) = w.taken_met("src/", &["one"]);
    w.commit("src/lib.rs", "// b\n", &signed("the lane change"));

    let (out, cargo, declared) = w.submit_real(&card, g);
    let got = result(&out);
    assert_eq!(got["state"], json!("review"), "{got}");
    assert_eq!(got["receipt"]["reused"], json!(false), "{got}");
    assert_eq!(fs::read_to_string(&declared).unwrap(), "run\n", "{got}");
    let calls = fs::read_to_string(&cargo).unwrap();
    assert!(calls.contains("clippy"), "{calls}");

    let words = w.receipt_words();
    for word in ["clippy=0", "test=0", "check=0", "result=PASS"] {
        assert!(words.iter().any(|w| w == word), "no {word}: {words:?}");
    }
    let ready = ready_note(&w.shown(&card));
    assert!(ready.contains(&words.join(" ")), "{words:?}: {ready}");
}

/// The refusing half: a documentation change narrows the `--card` run to a set with no `clippy`
/// and no `test` step, the declared check still runs, and its failure stops the hand-in. The ledger
/// gets the lease renewal and the run's own `check.run` record, nothing else.
#[test]
fn submit_mixed_failing_check_refuses() {
    let w = World::declaring("echo run >> \"$DECLARED_LOG\"; exit 3");
    let (card, g) = w.taken_met("docs/a/", &["one"]);
    w.commit("docs/a/x.txt", "x\n", &signed("the lane change"));
    let before = w.dump_minus_renewal();

    let (out, _, declared) = w.submit_real(&card, g);
    assert_eq!(out.status.code(), Some(1));
    let v = envelope(&out);
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("result=FAIL"), "{message}");
    assert_eq!(fs::read_to_string(&declared).unwrap(), "run\n", "{message}");

    let words = w.receipt_words();
    for word in ["selection=card", "fmt=0", "check=3", "result=FAIL"] {
        assert!(words.iter().any(|w| w == word), "no {word}: {words:?}");
    }
    assert_eq!(w.dump_without_events("kind = 'check.run'"), before);
    assert_eq!(w.dump_minus_renewal().len(), before.len() + 1);
    assert_eq!(w.renew_events(&card), 1);
}

/// The submit answer's warnings as one text block.
fn warnings_text(got: &Value) -> String {
    got["warnings"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// C-802: criterion evidence recorded before the word list existed — a banned coinage in the
/// stored text — must not make submit refuse. The READY note copies the stored evidence and the
/// note screen checks the whole body, so submit rewrites the copied text with the word list's
/// replacement and says so in one line, while the stored evidence stays as it was.
#[test]
fn submit_rewrites_a_stored_coinage_evidence_into_the_ready_note() {
    let w = World::new();
    let (card, g) = w.taken("src/", &["first"]);
    w.met(&card, g, 1, "the fixture test");
    // The stored state of a card recorded before the word list existed: `card criterion`
    // refuses the coinage now, so the fixture plants it straight into the ledger. The name
    // `C-<n>` carries the card id itself.
    let card_id: i64 = card.trim_start_matches("C-").parse().unwrap();
    let l = ledger::open_write(w.home.path(), "demo").unwrap();
    l.conn()
        .execute(
            "UPDATE card_ac SET evidence_ref = ?1 WHERE card_id = ?2 AND seq = 1",
            rusqlite::params!["the fixture 영수증 says PASS", card_id],
        )
        .unwrap();
    w.plant("PASS");

    let got = result(&w.submit(&card, g, &[], None));
    assert_eq!(got["state"], json!("review"), "{got}");
    let shown = w.shown(&card);
    let ready = shown["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| {
            n["body"]
                .as_str()
                .unwrap_or("")
                .starts_with("LANE-READY-INTEGRATION")
        })
        .expect("the READY note")["body"]
        .as_str()
        .unwrap()
        .to_string();
    // The copied evidence is rewritten with the word to write instead, never the coinage.
    assert!(ready.contains("체크 결과"), "{ready}");
    assert!(!ready.contains("영수증"), "{ready}");
    // The note says that stored text was rewritten, and how many strings it touched.
    assert!(ready.contains("stored-terms: 1"), "{ready}");
    // The stored evidence itself stays as it was: only the copied text is rewritten.
    assert_eq!(
        shown["criteria"][0]["evidence_ref"],
        json!("the fixture 영수증 says PASS"),
        "{shown}"
    );
}

/// C-802 criterion 2: the screen does not loosen — a criterion evidence typed now with a banned
/// coinage is still refused and nothing is written.
#[test]
fn a_coinage_typed_now_is_still_refused() {
    let w = World::new();
    let (card, g) = w.taken("src/", &["first"]);
    let before = w.dump();
    let out = w.card(
        Some(S_A),
        &[
            "criterion",
            &card,
            "1",
            "--generation",
            &g.to_string(),
            "--met",
            "--evidence",
            "영수증으로 확인",
        ],
    );
    w.refuse(&out, &["체크 결과"], &before);
}

// ---- the Result lines of the linked SPEC (SPEC-20261216-landing-ledger-rules REQ-6) -----------

/// The approved fixture SPEC with a `## Result` that holds one line per acceptance criterion, the
/// shape `moai bundle check` reads (`spec_doc` item lines): the hand-in gate passes it.
const APPROVED_SPEC_WITH_RESULT: &str = r#"---
id: SPEC-20261125-fixture
title: "fixture"
status: approved
revision: 1
created: 2026-11-25
approval: {by: user, at: 2026-11-25, basis: "the fixture approval", digest: "sha256:9ef44414c95ef72f835c1b846fbc6bf6ab8a2320af7539f4796471053651e686"}
---

# fixture

## Intent

A fixture SPEC that is approved, so a tier 2 hand-in has a SPEC to land under.

## Docs

none: a test fixture that no reader of the product ever sees.

## Requirements

- REQ-1: When the fixture runs, the fixture shall pass. · failure: none — nothing can fail here.

## Acceptance

- AC-1 (REQ-1): the fixture passes · verify: `true`

## Result

- AC-1 (REQ-1): met · evidence: the fixture test

## Scope

- write: `.github/`

## Plan

1. The fixture needs no step.

## Interview

- Q1: Is this a fixture? → A: yes.
"#;

/// SPEC-20261216-landing-ledger-rules REQ-6: a tier 2 hand-in whose approved SPEC has no
/// `## Result` line for a criterion is refused before any check starts — the reason names the
/// SPEC id and the missing AC id, the check program never ran and the ledger is as it was. The
/// fixture SPEC carries no `## Result` at all, so its one criterion is the missing one.
#[test]
fn result_line_missing_refuses_submit() {
    let w = World::new();
    let (card, g) = w.taken_met(".github/", &["one"]);
    w.approve_spec(&card);
    w.commit(".github/ci.yml", "name: x\n", &signed("a workflow"));
    let seam = w.seam("PASS");
    let file = w.home.path().join("mutants.txt");
    fs::write(
        &file,
        "guard-mutant: test_a | removed the check | exit 100\n",
    )
    .unwrap();
    let before = w.dump();
    let out = w.submit(
        &card,
        g,
        &["--mutants", file.to_str().unwrap()],
        Some(&seam),
    );
    let why = w.refuse(&out, &["SPEC-20261125-fixture"], &before);
    assert!(why.contains("AC-1"), "{why}");
    assert!(!w.marker().exists(), "the check ran: {why}");
}

/// SPEC-20261216-landing-ledger-rules REQ-6: an approved SPEC whose `## Result` holds one line
/// per acceptance criterion passes the hand-in gate — the submit runs to its review state as
/// before, so the new check never refuses a complete SPEC.
#[test]
fn result_line_present_passes_submit() {
    let w = World::new();
    let (card, g) = w.taken_met(".github/", &["one"]);
    let id = "SPEC-20261125-fixture";
    let sub = format!("specs/{id}/spec.md");
    let primary = moai_cli::state_root::path(&w.project, &sub);
    fs::create_dir_all(primary.parent().unwrap()).unwrap();
    fs::write(&primary, APPROVED_SPEC_WITH_RESULT).unwrap();
    let in_lane = moai_cli::state_root::path(&w.wt, &sub);
    let relative = in_lane.strip_prefix(&w.wt).unwrap().to_str().unwrap();
    w.commit(
        relative,
        APPROVED_SPEC_WITH_RESULT,
        &signed("the approved SPEC"),
    );
    result(&w.card(None, &["spec", &card, id]));
    w.commit(".github/ci.yml", "name: x\n", &signed("a workflow"));
    w.plant("PASS");
    let file = w.home.path().join("mutants.txt");
    fs::write(
        &file,
        "guard-mutant: test_a | removed the check | exit 100\n",
    )
    .unwrap();
    let got = result(&w.submit(&card, g, &["--mutants", file.to_str().unwrap()], None));
    assert_eq!(got["tier"], json!(2), "{got}");
    assert_eq!(got["state"], json!("review"), "{got}");
}
