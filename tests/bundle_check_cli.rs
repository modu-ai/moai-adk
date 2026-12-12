//! `moai bundle check` (SPEC-20261119-bundle-ready-check, card C-119): every check of every head,
//! all findings in one answer, against a temporary ledger and a temporary repository with a bare
//! `origin`. Every command runs against a temporary HOME; the real `~/.moai` and the real
//! repository are not read or written.
#![cfg(unix)]

mod common;
#[path = "common/ready_receipt.rs"]
mod ready_receipt;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::Value;
use std::cell::Cell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

const TIP: &str = "origin/trunk";
const SPEC: &str = "SPEC-20261119-demo";
const MANIFEST: &str = "skills/moai/references/source-manifest.json";

/// A `spec.md` that passes `spec check`, with `## Result` lines for the given AC numbers.
fn spec_text(id: &str, result_acs: &[u32]) -> String {
    let mut results = String::new();
    for n in result_acs {
        results.push_str(&format!("- AC-{n}: met — ran it.\n"));
    }
    format!(
        "---\nid: {id}\ntitle: \"demo: a SPEC the bundle tests carry\"\nstatus: draft\nrevision: 1\ncreated: 2026-11-19\n---\n\n\
         # demo: a SPEC the bundle tests carry\n\n## Intent\n\nA fixture.\n\n## Non-goals\n\n- Nothing else.\n\n\
         ## Requirements\n\n- REQ-1: When `demo run` is run, `demo run` shall print one line.\n\
         - REQ-2 (REQ-1): IF the input is empty, THEN `demo run` shall print nothing.\n\n\
         ## Acceptance\n\n- AC-1 (REQ-1): it prints one line.\n  manual: run it.\n\
         - AC-2 (REQ-2): it prints nothing for empty input.\n  manual: run it with empty input.\n\n\
         ## Scope\n\n- write: `src/demo.rs`\n\n## Plan\n\nOne step.\n\n## Risks\n\n- None.\n\n\
         ## Decisions\n\n| Id | Decision | Basis | Undo |\n| --- | --- | --- | --- |\n| D-1 | None | fixture | none |\n\n\
         ## Result\n\n{results}"
    )
}

struct World {
    home: TempHome,
    _root: tempfile::TempDir,
    project: String,
    work: PathBuf,
    cards: Cell<u32>,
}

#[allow(dead_code)]
impl World {
    /// A temporary HOME with a ledger, a bare `origin` and a work clone whose tip is
    /// `origin/trunk`. A merge driver that always succeeds is registered for the manifest, as in
    /// the real clone; the tool must not let it decide.
    fn new() -> World {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        let root = tempfile::Builder::new()
            .prefix("moai-test-bundle-")
            .tempdir()
            .unwrap();
        let bare = root.path().join("origin.git");
        let work = root.path().join("work");
        fs::create_dir_all(&work).unwrap();
        let w = World {
            home,
            _root: root,
            project: project.to_str().unwrap().to_string(),
            work,
            cards: Cell::new(0),
        };
        let bare_s = bare.to_str().unwrap().to_string();
        w.git_in(
            w.work.parent().unwrap(),
            &["init", "-q", "--bare", "-b", "trunk", &bare_s],
        );
        w.git(&["init", "-q", "-b", "trunk"]);
        w.git(&["remote", "add", "origin", &bare_s]);
        w.git(&["config", "merge.moai-manifest.driver", "true"]);
        w.put("README.md", "tip\n");
        w.put(
            ".gitattributes",
            &format!("{MANIFEST} merge=moai-manifest\n"),
        );
        w.put(MANIFEST, "{\n  \"line\": \"base\"\n}\n");
        w.git(&["add", "-A"]);
        w.git(&["commit", "-q", "-m", "chore: the tip"]);
        w.git(&["push", "-q", "origin", "trunk"]);
        w.git(&["fetch", "-q", "origin"]);
        w
    }

    fn put(&self, path: &str, text: &str) {
        let f = self.work.join(path);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, text).unwrap();
    }

    fn git_raw(&self, dir: &Path, args: &[&str]) -> std::process::Output {
        let mut all = vec![
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "protocol.file.allow=always",
        ];
        all.extend_from_slice(args);
        self.home
            .command_for("git", &all)
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .expect("run git")
    }

    fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.git_raw(dir, args);
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.work, args)
    }

    fn tip_sha(&self) -> String {
        self.git(&["rev-parse", TIP])
    }

    /// A branch of one commit on `from`, with these files and this `Moai-Spec` trailer (none when
    /// `None`); pushed to `origin` when `push`. Returns the commit.
    fn head_raw(
        &self,
        branch: &str,
        from: &str,
        files: &[(&str, &str)],
        trailer: Option<&str>,
        push: bool,
    ) -> String {
        self.git(&["checkout", "-q", "-B", branch, from]);
        for (p, c) in files {
            self.put(p, c);
        }
        self.git(&["add", "-A"]);
        let msg = match trailer {
            Some(t) => format!("feat: {branch}\n\nMoai-Spec: {t}"),
            None => format!("feat: {branch}"),
        };
        self.git(&["commit", "-q", "-m", &msg]);
        let sha = self.git(&["rev-parse", "HEAD"]);
        if push {
            self.git(&[
                "push",
                "-q",
                "origin",
                &format!("{branch}:refs/heads/{branch}"),
            ]);
            self.git(&["fetch", "-q", "origin"]);
        }
        sha
    }

    /// The same with a valid SPEC file for `spec_id` whose `## Result` covers `result_acs`.
    fn head(
        &self,
        branch: &str,
        from: &str,
        files: &[(&str, &str)],
        spec_id: &str,
        result_acs: &[u32],
        push: bool,
    ) -> String {
        let text = spec_text(spec_id, result_acs);
        self.head_text(branch, from, files, spec_id, &text, push)
    }

    /// [`World::head`] with the text of the SPEC file given as it is.
    fn head_text(
        &self,
        branch: &str,
        from: &str,
        files: &[(&str, &str)],
        spec_id: &str,
        text: &str,
        push: bool,
    ) -> String {
        let path = format!(".moai/specs/{spec_id}/spec.md");
        let mut all: Vec<(&str, &str)> = files.to_vec();
        all.push((&path, text));
        self.head_raw(branch, from, &all, Some(spec_id), push)
    }

    /// `moai card <args>` with an optional stdin; the answer's `result`.
    fn card(&self, args: &[&str], stdin: Option<&str>) -> Value {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.project]);
        let mut cmd = self.home.command(&all);
        cmd.stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("run moai");
        if let Some(t) = stdin {
            child.stdin.take().unwrap().write_all(t.as_bytes()).unwrap();
        }
        let out = child.wait_with_output().unwrap();
        let line = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| {
            panic!(
                "card {args:?}: {e}: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(v["ok"], true, "card {args:?}: {v}");
        v["result"].clone()
    }

    fn new_card(&self) -> String {
        let n = self.cards.get() + 1;
        self.cards.set(n);
        let scope = format!("area{n}/");
        self.card(
            &["add", "--title", "work", "--scope", &scope, "--ac", "done"],
            None,
        )["name"]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// Adds a note and returns its number.
    fn note(&self, card: &str, text: &str) -> i64 {
        // Not through `card note`: its READY receipt gate (SPEC-20261124-ready-receipt-gate)
        // is not what this file judges, and the project folder is not the repository.
        ready_receipt::add_note_unchecked(self.home.path(), "demo", card, text)
    }

    fn ready_note(&self, card: &str, head: &str) -> i64 {
        self.note(
            card,
            &format!("LANE-READY-INTEGRATION {card} head={head} spec={SPEC}"),
        )
    }

    fn pass_note(&self, card: &str, head: &str) -> i64 {
        let tip = self.tip_sha();
        self.note(card, &format!("AUDIT {card} ({SPEC}, no PR — M-Flow) head {head} base {tip} — verdict: PASS\nbody"))
    }

    /// `moai bundle <args> --project … --dir … --tip origin/trunk`: the first stdout line as JSON
    /// and the exit status.
    fn bundle(&self, args: &[&str]) -> (Value, i32) {
        self.bundle_with(args, Some(TIP))
    }

    /// The profile an m-flow project records: the integration branch the default tip follows.
    /// `home.project` writes a file `read_profile` refuses, so a scene that needs the profile
    /// calls this.
    fn write_profile(&self, integration_branch: &str) {
        let profile = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Fixture",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
            "decisions": [{"id": "d1", "topic": "tools", "value": "Rust",
                "source": "user", "scope": "project"}],
            "work_flow": {"flow": "m-flow", "integration_branch": integration_branch},
        });
        let path = moai_cli::state_root::path(Path::new(&self.project), "project.yaml");
        fs::write(path, profile.to_string()).unwrap();
    }

    /// `bundle` with the tip the scene wants: `None` leaves `--tip` out, so the tool resolves the
    /// default tip from the profile itself.
    fn bundle_with(&self, args: &[&str], tip: Option<&str>) -> (Value, i32) {
        let mut all = vec!["bundle"];
        all.extend_from_slice(args);
        all.extend_from_slice(&[
            "--project",
            &self.project,
            "--dir",
            self.work.to_str().unwrap(),
        ]);
        if let Some(t) = tip {
            all.extend_from_slice(&["--tip", t]);
        }
        let out = self
            .home
            .command(&all)
            .stdin(Stdio::null())
            .output()
            .expect("run moai");
        let line = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| {
            panic!(
                "bundle {args:?}: {e}: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        });
        (v, out.status.code().unwrap_or(-1))
    }

    /// Every ref, the work tree status and the HEAD of the work clone, and the bare `origin`'s refs.
    fn repo_state(&self) -> String {
        let bare = self.work.parent().unwrap().join("origin.git");
        format!(
            "{}\n--\n{}\n--\n{}\n--\n{}",
            self.git(&["for-each-ref"]),
            self.git(&["status", "--porcelain"]),
            self.git(&["rev-parse", "HEAD"]),
            self.git_in(&bare, &["for-each-ref"]),
        )
    }
}

#[allow(dead_code)]
fn findings(v: &Value) -> Vec<(String, String)> {
    v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["card"].as_str().unwrap().to_string(),
                f["code"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn a_clean_head_has_no_finding() {
    let w = World::new();
    let h = w.head(
        "spec/clean",
        TIP,
        &[("notes/clean.md", "c\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let c = w.new_card();
    w.ready_note(&c, &h);
    for arg in [c.clone(), format!("{c}={h}")] {
        let (v, code) = w.bundle(&["check", &arg]);
        assert_eq!(code, 0, "{v}");
        let r = &v["result"];
        assert_eq!(r["ok"], true, "{v}");
        assert_eq!(r["findings"], serde_json::json!([]));
        assert_eq!(r["heads"][0]["audit_floor"], 0);
        assert_eq!(r["heads"][0]["head"], h.as_str());
        assert_eq!(r["heads"][0]["specs"], serde_json::json!([SPEC]));
        assert_eq!(r["writes"], false);
    }
}

#[test]
fn findings_of_all_heads_come_together_with_stable_codes() {
    let w = World::new();
    // C-1: only here, a trailer that is not a SPEC id.
    let a = w.head_raw(
        "spec/a",
        TIP,
        &[("notes/a.md", "a\n")],
        Some("bogus"),
        false,
    );
    // C-2: the tip itself.
    let b = w.tip_sha();
    // C-3: pushed, a SPEC whose Result lacks AC-2, a change under src/ without a verdict.
    let c = w.head(
        "spec/c",
        TIP,
        &[("src/c.rs", "fn c() {}\n")],
        SPEC,
        &[1],
        true,
    );
    let (c1, c2, c3) = (w.new_card(), w.new_card(), w.new_card());
    w.ready_note(&c1, &a);
    w.ready_note(&c2, &b);
    w.ready_note(&c3, &c);

    let (v, _) = w.bundle(&["check", &c1, &c2, &c3]);
    assert_eq!(v["result"]["ok"], false, "{v}");
    let mut got = findings(&v);
    got.sort();
    let mut want: Vec<(String, String)> = [
        (&c1, "not_on_origin"),
        (&c1, "trailers"),
        (&c1, "spec"),
        (&c2, "already_merged"),
        (&c3, "audit_missing"),
        (&c3, "result_missing"),
    ]
    .iter()
    .map(|(card, code)| (card.to_string(), code.to_string()))
    .collect();
    want.sort();
    assert_eq!(got, want, "{v}");
    let missing = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["code"] == "result_missing")
        .unwrap();
    assert_eq!(missing["detail"]["acs"], serde_json::json!(["AC-2"]));
    assert_eq!(missing["head"], c.as_str());
    assert_eq!(v["result"]["unreadable_verdict"], serde_json::json!([]));
}

/// C-609: a SPEC criterion with neither a `verify:` command nor a `manual:` check is what
/// `card land` refuses (`no verify: command or manual: check for AC-14`, C-592); `bundle check`
/// says it before READY as `ac_unverified`, with the SPEC and the criterion ids. A head whose
/// criteria all carry a check has no such finding.
#[test]
fn a_criterion_with_no_verify_or_manual_is_reported_before_the_landing_refuses_it() {
    let w = World::new();
    // AC-1 keeps only `unknown:`: `spec check` passes it with a warning, the landing does not.
    let text = spec_text(SPEC, &[1, 2]).replace(
        "  manual: run it.\n",
        "  unknown: no way to check it yet.\n",
    );
    assert!(text.contains("unknown: no way to check it yet."));
    let open = w.head_text("spec/u", TIP, &[("notes/u.md", "u\n")], SPEC, &text, true);
    // Another SPEC id, so that the two heads do not conflict on one file.
    let clean = w.head(
        "spec/k",
        TIP,
        &[("notes/k.md", "k\n")],
        "SPEC-20261119-other",
        &[1, 2],
        true,
    );
    let (c1, c2) = (w.new_card(), w.new_card());
    w.ready_note(&c1, &open);
    w.ready_note(&c2, &clean);

    let (v, _) = w.bundle(&["check", &c1, &c2]);
    assert_eq!(
        findings(&v),
        vec![(c1.clone(), "ac_unverified".to_string())],
        "{v}"
    );
    let found = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["code"] == "ac_unverified")
        .unwrap();
    assert_eq!(found["detail"]["spec"], SPEC, "{v}");
    assert_eq!(found["detail"]["acs"], serde_json::json!(["AC-1"]), "{v}");
    assert_eq!(found["head"], open.as_str(), "{v}");
}

#[test]
fn the_audit_floor_decides_which_heads_need_a_pass() {
    let w = World::new();
    // C-1: only docs change: floor 0, no verdict needed.
    let x = w.head("spec/x", TIP, &[("notes/x.md", "x\n")], SPEC, &[1, 2], true);
    // C-2: src changes (on top of an earlier commit y0) and a PASS names exactly the head.
    let y0 = w.head(
        "spec/y0",
        TIP,
        &[("src/y0.rs", "fn y0() {}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let y = w.head(
        "spec/y",
        &y0,
        &[("src/y.rs", "fn y() {}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    // C-3: on top of C-2's head; its PASS names the parent, its own verdict is FAIL.
    let z = w.head(
        "spec/z",
        &y,
        &[("src/z.rs", "fn z() {}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let (c1, c2, c3) = (w.new_card(), w.new_card(), w.new_card());
    w.ready_note(&c1, &x);
    w.ready_note(&c2, &y);
    let pass = w.pass_note(&c2, &y);
    w.ready_note(&c3, &z);
    // Two ancestors of z have a PASS on this card: the nearer one (y, one commit behind) is shown,
    // not the farther one (y0, two behind).
    w.pass_note(&c3, &y0);
    w.pass_note(&c3, &y);
    let tip = w.tip_sha();
    w.note(
        &c3,
        &format!("AUDIT {c3} (x) head {z} base {tip} — verdict: FAIL"),
    );
    let unreadable = w.note(&c3, "AUDIT free text without the head fields");

    let (v, _) = w.bundle(&["check", &c1, &c2, &c3]);
    let r = &v["result"];
    assert_eq!(
        findings(&v),
        vec![(c3.clone(), "audit_missing".to_string())],
        "{v}"
    );
    let heads = r["heads"].as_array().unwrap();
    assert_eq!(
        (
            heads[0]["audit_floor"].clone(),
            heads[1]["audit_floor"].clone()
        ),
        (0.into(), 1.into())
    );
    assert_eq!(heads[1]["pass_note"], pass);
    assert_eq!(heads[2]["pass_note"], Value::Null);
    let f = &r["findings"][0];
    assert_eq!(f["detail"]["floor"], 1);
    assert_eq!(f["detail"]["ancestor_pass"]["head"], y.as_str());
    assert_eq!(f["detail"]["ancestor_pass"]["commits_behind"], 1);
    // The note that does not read is listed and does not fail the check by itself.
    assert_eq!(
        r["unreadable_verdict"],
        serde_json::json!([{"card": c3, "note_id": unreadable}])
    );
    assert!(r["audit_note"].as_str().unwrap().contains("cannot tell"));
}

/// A head that changes the landing code (the folder `src/card/land/` or one of the two files
/// beside it) has audit floor 2; a head that changes another card command stays at 1.
#[test]
fn a_landing_file_change_has_the_tier_2_floor() {
    let w = World::new();
    let cards: Vec<String> = [
        ("spec/land-check", "src/card/land/check.rs"),
        ("spec/land-file", "src/card/land.rs"),
        ("spec/landed-file", "src/card/landed.rs"),
        ("spec/card-stats", "src/card/stats.rs"),
    ]
    .into_iter()
    .map(|(branch, path)| {
        let h = w.head(branch, TIP, &[(path, "fn f() {}\n")], SPEC, &[1, 2], true);
        let c = w.new_card();
        w.ready_note(&c, &h);
        c
    })
    .collect();
    let (v, _) = w.bundle(&["check", &cards[0], &cards[1], &cards[2], &cards[3]]);
    let floors: Vec<u64> = v["result"]["heads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["audit_floor"].as_u64().unwrap())
        .collect();
    assert_eq!(floors, [2, 2, 2, 1], "{v}");
}

#[test]
fn a_conflict_is_found_without_the_merge_driver() {
    let w = World::new();
    let p = w.head(
        "spec/p",
        TIP,
        &[(MANIFEST, "{\n  \"line\": \"p\"\n}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let q = w.head(
        "spec/q",
        TIP,
        &[(MANIFEST, "{\n  \"line\": \"q\"\n}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    // The premise: the driver registered in this clone (`true`, always succeeds) hides it.
    let hidden = w.git_raw(&w.work, &["merge-tree", "--write-tree", &p, &q]);
    assert_eq!(
        hidden.status.code(),
        Some(0),
        "the registered driver must hide the conflict"
    );
    let (c1, c2) = (w.new_card(), w.new_card());
    w.ready_note(&c1, &p);
    w.ready_note(&c2, &q);

    let (v, _) = w.bundle(&["check", &c1, &c2]);
    let conflicts: Vec<&Value> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["code"] == "conflict")
        .collect();
    assert_eq!(conflicts.len(), 1, "{v}");
    assert_eq!(conflicts[0]["card"], c2.as_str());
    assert_eq!(conflicts[0]["detail"]["with"], c1.as_str());
    assert_eq!(
        conflicts[0]["detail"]["files"],
        serde_json::json!([MANIFEST])
    );
}

#[test]
fn a_head_that_is_not_here_is_reported_and_the_rest_are_judged() {
    let w = World::new();
    let gone = "e".repeat(40);
    let ok = w.head(
        "spec/ok",
        TIP,
        &[("notes/ok.md", "ok\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let (c1, c2) = (w.new_card(), w.new_card());
    w.ready_note(&c1, &gone);
    w.ready_note(&c2, &ok);
    let (v, _) = w.bundle(&["check", &c1, &c2]);
    assert_eq!(v["result"]["ok"], false);
    assert_eq!(
        findings(&v),
        vec![(c1.clone(), "head_missing".to_string())],
        "{v}"
    );
    assert_eq!(v["result"]["findings"][0]["detail"], "fetch first");
    assert_eq!(v["result"]["heads"][1]["findings"], 0);
    // A card without a readable line is named, not guessed.
    let c3 = w.new_card();
    let (v, _) = w.bundle(&["check", &c3]);
    assert_eq!(findings(&v), vec![(c3, "no_ready_line".to_string())]);
}

#[test]
fn a_head_with_no_merge_base_is_one_finding_and_not_an_abort() {
    let w = World::new();
    // A commit of an unrelated history, pushed so that `origin` has it.
    w.git(&["checkout", "-q", "--orphan", "unrelated"]);
    w.git(&["rm", "-rfq", "."]);
    w.put("other.txt", "other\n");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "feat: unrelated"]);
    let orphan = w.git(&["rev-parse", "HEAD"]);
    w.git(&["push", "-q", "origin", "unrelated:refs/heads/unrelated"]);
    w.git(&["fetch", "-q", "origin"]);
    let ok = w.head(
        "spec/ok",
        TIP,
        &[("notes/ok.md", "ok\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let (c1, c2) = (w.new_card(), w.new_card());
    w.ready_note(&c1, &orphan);
    w.ready_note(&c2, &ok);
    let (v, code) = w.bundle(&["check", &c1, &c2]);
    assert_eq!(code, 0, "an unrelated head must not abort the run: {v}");
    assert_eq!(v["result"]["ok"], false, "{v}");
    // Only the unrelated head has a finding: the other head is judged and clean, and the
    // unrelated head is not an earlier head for its conflict check.
    assert_eq!(
        findings(&v),
        vec![(c1.clone(), "no_merge_base".to_string())],
        "{v}"
    );
    assert_eq!(v["result"]["heads"][1]["findings"], 0, "{v}");
}

#[test]
fn the_commands_change_no_ledger_row_and_no_ref() {
    let w = World::new();
    let h = w.head(
        "spec/h",
        TIP,
        &[("src/h.rs", "fn h() {}\n")],
        SPEC,
        &[1],
        true,
    );
    let c = w.new_card();
    w.ready_note(&c, &h);
    let missing_record = w.home.path().join("no-such-record.json");
    let ledger_before = w.home.snapshot();
    let repo_before = w.repo_state();
    let _ = w.bundle(&["ready"]);
    let (v, _) = w.bundle(&["check", &c]);
    assert_eq!(
        v["result"]["ok"], false,
        "the head has findings, so this run is not trivial"
    );
    let (refused, _) = w.bundle(&[
        "body",
        &c,
        "--branch",
        &h,
        "--run",
        missing_record.to_str().unwrap(),
    ]);
    assert_eq!(refused["ok"], false);
    assert_eq!(
        w.home.snapshot(),
        ledger_before,
        "the ledger and the HOME are as before"
    );
    assert_eq!(
        w.repo_state(),
        repo_before,
        "refs, status and HEAD are as before"
    );
}

#[allow(dead_code)]
impl World {
    /// The tip moves on: a new commit on `trunk` that adds `path`, pushed and fetched.
    fn advance_tip(&self, path: &str) {
        self.git(&["checkout", "-q", "trunk"]);
        self.put(path, "fn moved() {}\n");
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "chore: the tip moves on"]);
        self.git(&["push", "-q", "origin", "trunk"]);
        self.git(&["fetch", "-q", "origin"]);
    }
}

#[test]
fn a_head_behind_the_tip_does_not_count_the_tips_own_changes() {
    let w = World::new();
    // A head that only changes docs, cut from the old tip.
    let h = w.head(
        "spec/behind",
        TIP,
        &[("notes/behind.md", "b\n")],
        SPEC,
        &[1, 2],
        true,
    );
    // The tip then gains a change under src/. Two dots would count it against the head.
    w.advance_tip("src/moved.rs");
    let c = w.new_card();
    w.ready_note(&c, &h);
    let (v, _) = w.bundle(&["check", &c]);
    assert_eq!(v["result"]["heads"][0]["audit_floor"], 0, "{v}");
    assert_eq!(v["result"]["ok"], true, "{v}");
    assert_eq!(v["result"]["findings"], serde_json::json!([]));
}

/// A verdict line as the lanes write it, with the text `prefix` (the SPEC and, perhaps, a tier)
/// between the card and ` head `.
fn verdict(card: &str, prefix: &str, head: &str, base: &str, word: &str) -> String {
    format!("AUDIT {card} ({prefix}) head {head} base {base} — verdict: {word}\nbody")
}

#[test]
fn a_pass_that_states_a_lower_tier_than_the_floor_is_a_finding() {
    let w = World::new();
    let tip = w.tip_sha();
    // Floor 2: a change under `.claude/` (one of the gate's tier 2 prefixes).
    let two = w.head(
        "spec/two",
        TIP,
        &[(".claude/x.md", "x\n")],
        SPEC,
        &[1, 2],
        true,
    );
    // Floor 1: a change under `src/`.
    let one = w.head(
        "spec/one",
        TIP,
        &[("src/o.rs", "fn o() {}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let (c2, c1a, c1b, c1c) = (w.new_card(), w.new_card(), w.new_card(), w.new_card());
    w.ready_note(&c2, &two);
    w.ready_note(&c1a, &one);
    w.ready_note(&c1b, &one);
    w.ready_note(&c1c, &one);
    let low = w.note(
        &c2,
        &verdict(&c2, &format!("{SPEC}, tier 1"), &two, &tip, "PASS"),
    );
    w.note(
        &c1a,
        &verdict(&c1a, &format!("{SPEC}, tier 1"), &one, &tip, "PASS"),
    );
    let zero = w.note(
        &c1b,
        &verdict(&c1b, &format!("{SPEC}, tier 0"), &one, &tip, "PASS"),
    );
    w.note(
        &c1c,
        &verdict(&c1c, &format!("{SPEC}, tier 2"), &one, &tip, "PASS"),
    );

    let (v, _) = w.bundle(&["check", &c2, &c1a, &c1b, &c1c]);
    let r = &v["result"];
    assert_eq!(
        findings(&v),
        vec![
            (c2.clone(), "audit_tier_low".to_string()),
            (c1b.clone(), "audit_tier_low".to_string())
        ],
        "{v}"
    );
    let fs_ = r["findings"].as_array().unwrap();
    assert_eq!(fs_[0]["detail"]["floor"], 2);
    assert_eq!(fs_[0]["detail"]["pass_tier"], 1);
    assert_eq!(fs_[0]["detail"]["note_id"], low);
    assert_eq!(fs_[1]["detail"]["floor"], 1);
    assert_eq!(fs_[1]["detail"]["pass_tier"], 0);
    assert_eq!(fs_[1]["detail"]["note_id"], zero);
    let tiers: Vec<Value> = r["heads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["pass_tier"].clone())
        .collect();
    assert_eq!(
        tiers,
        vec![
            serde_json::json!(1),
            serde_json::json!(1),
            serde_json::json!(0),
            serde_json::json!(2)
        ],
        "pass_tier is shown for every head"
    );
}

#[test]
fn a_pass_with_no_stated_tier_still_counts() {
    let w = World::new();
    let tip = w.tip_sha();
    let two = w.head(
        "spec/two",
        TIP,
        &[(".claude/x.md", "x\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let (plain, mixed, high) = (w.new_card(), w.new_card(), w.new_card());
    for c in [&plain, &mixed, &high] {
        w.ready_note(c, &two);
    }
    // A PASS with no tier satisfies the floor, as every verdict of the ledger does today.
    w.pass_note(&plain, &two);
    // A tier 1 PASS next to a PASS with no tier: the one without ends the question.
    w.note(
        &mixed,
        &verdict(&mixed, &format!("{SPEC}, tier 1"), &two, &tip, "PASS"),
    );
    w.pass_note(&mixed, &two);
    // A tier 1 PASS next to a tier 2 PASS: the highest counts, not the newest.
    w.note(
        &high,
        &verdict(&high, &format!("{SPEC}, tier 2"), &two, &tip, "PASS"),
    );
    w.note(
        &high,
        &verdict(&high, &format!("{SPEC}, tier 1"), &two, &tip, "PASS"),
    );
    // Two different tiers in one line and a digit above 2 are not read.
    let (clash, big) = (w.new_card(), w.new_card());
    w.ready_note(&clash, &two);
    w.ready_note(&big, &two);
    w.note(
        &clash,
        &verdict(
            &clash,
            &format!("{SPEC}, tier 1, tier 2"),
            &two,
            &tip,
            "PASS",
        ),
    );
    w.note(
        &big,
        &verdict(&big, &format!("{SPEC}, tier 3"), &two, &tip, "PASS"),
    );

    let (v, _) = w.bundle(&["check", &plain, &mixed, &high, &clash, &big]);
    assert_eq!(findings(&v), Vec::<(String, String)>::new(), "{v}");
    let tiers: Vec<Value> = v["result"]["heads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["pass_tier"].clone())
        .collect();
    assert_eq!(
        tiers,
        vec![Value::Null, 1.into(), 2.into(), Value::Null, Value::Null],
        "{v}"
    );
}

#[test]
fn the_gate_reads_a_verdict_line_with_a_tier_like_one_without() {
    let h = "0123456789abcdef0123456789abcdef01234567";
    let b = "89abcdef0123456789abcdef0123456789abcdef";
    let plain = format!("AUDIT C-1 (SPEC-20261119-demo) head {h} base {b} — verdict: PASS");
    let tiered =
        format!("AUDIT C-1 (SPEC-20261119-demo, tier 1) head {h} base {b} — verdict: PASS");
    let want = Some((h.to_string(), b.to_string(), "PASS".to_string()));
    assert_eq!(moai_cli::gate::parse_verdict(&plain), want);
    assert_eq!(moai_cli::gate::parse_verdict(&tiered), want);
}

// ---------------------------------------------------------------------------------------------
// SPEC-20261123-ready-mutant-line: the `guard-mutant:` lines of a READY note are read, and a
// missing, unreadable or surviving one is a warning that changes neither `ok`, `findings` nor the
// exit status.

impl World {
    /// A READY note for `head` with `body` on the lines after the marker line.
    fn ready_note_with(&self, card: &str, head: &str, body: &str) -> i64 {
        self.note(
            card,
            &format!("LANE-READY-INTEGRATION {card} head={head} spec={SPEC}\n{body}"),
        )
    }

    fn clean_head(&self, branch: &str) -> String {
        self.head(branch, TIP, &[("notes/m.md", "m\n")], SPEC, &[1, 2], true)
    }
}

/// `(card, code)` of every warning of a `check` answer.
fn warnings(v: &Value) -> Vec<(String, String)> {
    v["result"]["warnings"]
        .as_array()
        .unwrap_or_else(|| panic!("no `warnings` array: {v}"))
        .iter()
        .map(|f| {
            (
                f["card"].as_str().unwrap().to_string(),
                f["code"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn mutant_line_a_note_without_the_line_warns_and_changes_nothing_else() {
    let w = World::new();
    let h = w.clean_head("spec/m1");
    let c = w.new_card();
    w.ready_note_with(&c, &h, "base: origin/trunk\nchecks: all green");
    let (v, code) = w.bundle(&["check", &c]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        warnings(&v),
        vec![(c.clone(), "mutant_line_missing".to_string())],
        "{v}"
    );
    let r = &v["result"];
    assert_eq!(r["ok"], true, "{v}");
    assert_eq!(r["findings"], serde_json::json!([]), "{v}");
    assert_eq!(r["heads"][0]["warnings"], 1, "{v}");
}

#[test]
fn mutant_line_good_lines_give_no_warning() {
    let w = World::new();
    let (a, b) = (w.clean_head("spec/m2a"), w.clean_head("spec/m2b"));
    let (ca, cb) = (w.new_card(), w.new_card());
    w.ready_note_with(
        &ca,
        &a,
        "guard-mutant: cap_is_parsed | removed the cap parse | exit 101",
    );
    w.ready_note_with(
        &cb,
        &b,
        "guard-mutant: none | the change adds no guard test",
    );
    let (v, code) = w.bundle(&["check", &ca, &cb]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(warnings(&v), Vec::<(String, String)>::new(), "{v}");
    assert_eq!(v["result"]["heads"][0]["warnings"], 0, "{v}");
}

#[test]
fn mutant_line_unreadable_and_survived_lines_each_warn() {
    let w = World::new();
    let (a, b) = (w.clean_head("spec/m3a"), w.clean_head("spec/m3b"));
    let (ca, cb) = (w.new_card(), w.new_card());
    w.ready_note_with(&ca, &a, "base: x\nguard-mutant: only two | fields");
    w.ready_note_with(
        &cb,
        &b,
        "guard-mutant: cap_is_parsed | removed the cap parse | exit 0",
    );
    let (v, code) = w.bundle(&["check", &ca, &cb]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        warnings(&v),
        vec![
            (ca.clone(), "mutant_line_unreadable".to_string()),
            (cb.clone(), "mutant_survived".to_string()),
        ],
        "{v}"
    );
    let list = v["result"]["warnings"].as_array().unwrap();
    assert_eq!(list[0]["detail"], serde_json::json!({"line": 3}), "{v}");
    assert_eq!(list[1]["detail"]["test"], "cap_is_parsed", "{v}");
    assert_eq!(list[1]["head"], b.as_str(), "{v}");
    assert_eq!(v["result"]["ok"], true, "{v}");
}

#[test]
fn mutant_line_is_read_from_the_newest_note_that_names_the_head() {
    let w = World::new();
    let h = w.clean_head("spec/m4");
    let c = w.new_card();
    w.ready_note_with(&c, &h, "guard-mutant: a | removed x | exit 1");
    w.ready_note_with(&c, &h, "checks: all green");
    let (v, _) = w.bundle(&["check", &c]);
    assert_eq!(
        warnings(&v),
        vec![(c.clone(), "mutant_line_missing".to_string())],
        "{v}"
    );

    // A newer note for another head does not hide the line of the note that names this head.
    let c2 = w.new_card();
    let other = w.clean_head("spec/m4b");
    w.ready_note_with(&c2, &h, "guard-mutant: a | removed x | exit 1");
    w.ready_note_with(&c2, &other, "checks: all green");
    let arg = format!("{c2}={h}");
    let (v, _) = w.bundle(&["check", &arg]);
    assert_eq!(warnings(&v), Vec::<(String, String)>::new(), "{v}");
}

#[test]
fn mutant_line_a_head_no_note_names_is_missing() {
    let w = World::new();
    let (h, other) = (w.clean_head("spec/m5"), w.clean_head("spec/m5b"));
    let c = w.new_card();
    w.ready_note_with(&c, &other, "guard-mutant: a | removed x | exit 1");
    let arg = format!("{c}={h}");
    let (v, _) = w.bundle(&["check", &arg]);
    assert_eq!(
        warnings(&v),
        vec![(c.clone(), "mutant_line_missing".to_string())],
        "{v}"
    );
    let detail = v["result"]["warnings"][0]["detail"].to_string();
    assert!(detail.contains("no READY note names"), "{detail}");
}

// ---------------------------------------------------------------------------------------------
// SPEC-20261124-bundle-local-tip: the default tip is the local integration branch

/// One head with a source change on top of the tip, its READY note and the card that holds it.
fn ready_source_head(w: &World, branch: &str) -> (String, String) {
    let h = w.head(
        branch,
        TIP,
        &[("src/local_tip.rs", "fn f() {}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let c = w.new_card();
    w.ready_note(&c, &h);
    (c, h)
}

/// AC-1: with the profile naming `NeXT`, a local `NeXT` and no `origin/NeXT`, the default tip is
/// the local branch and the check answers the tier floor instead of the fetch-first refusal.
#[test]
fn a_local_only_integration_branch_answers_the_tier_floor() {
    let w = World::new();
    w.git(&["branch", "NeXT", TIP]);
    w.write_profile("NeXT");
    let (c, h) = ready_source_head(&w, "spec/local-tip");
    let arg = format!("{c}={h}");
    let (v, _) = w.bundle_with(&["check", &arg], None);
    assert_eq!(v["ok"], true, "no refusal for a local-only branch: {v}");
    assert_eq!(v["result"]["tip"]["name"], "refs/heads/NeXT", "{v}");
    assert_eq!(v["result"]["heads"][0]["audit_floor"], 1, "{v}");
}

/// AC-1: when both exist the local branch wins, because `origin` is behind it.
#[test]
fn the_local_branch_wins_over_a_stale_origin_branch() {
    let w = World::new();
    w.git(&["push", "-q", "origin", &format!("{TIP}:refs/heads/NeXT")]);
    w.git(&["fetch", "-q", "origin"]);
    let (c, h) = ready_source_head(&w, "spec/ahead");
    // The local NeXT has one commit that origin/NeXT lacks.
    w.git(&["checkout", "-q", "-B", "NeXT", TIP]);
    w.put("notes/ahead.md", "a\n");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "chore: local tip moves"]);
    w.write_profile("NeXT");
    let arg = format!("{c}={h}");
    let (v, _) = w.bundle_with(&["check", &arg], None);
    assert_eq!(v["result"]["tip"]["name"], "refs/heads/NeXT", "{v}");
    assert_eq!(
        v["result"]["tip"]["sha"],
        w.git(&["rev-parse", "refs/heads/NeXT"]).as_str(),
        "{v}"
    );
}

/// AC-1: an explicit `--tip` still judges the given value, even when the profile names a branch.
#[test]
fn an_explicit_tip_wins_over_the_profile_branch() {
    let w = World::new();
    w.git(&["branch", "NeXT", TIP]);
    w.write_profile("NeXT");
    let (c, h) = ready_source_head(&w, "spec/explicit");
    let arg = format!("{c}={h}");
    let (v, _) = w.bundle_with(&["check", &arg], Some(TIP));
    assert_eq!(v["result"]["tip"]["name"], TIP, "{v}");
}

/// AC-2: without the local branch the default falls back to `origin/<branch>`; with neither the
/// refusal names the tip it looked for; a given `--tip` that is no commit is refused by value.
#[test]
fn the_default_tip_falls_back_to_origin_and_refuses_naming_the_tip() {
    let w = World::new();
    w.write_profile("NeXT");
    let (c, h) = ready_source_head(&w, "spec/fallback");
    let arg = format!("{c}={h}");

    let (v, code) = w.bundle_with(&["check", &arg], None);
    assert_eq!(code, 1, "neither branch exists: {v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("origin/NeXT"), "names the tip: {v}");

    w.git(&["push", "-q", "origin", &format!("{TIP}:refs/heads/NeXT")]);
    w.git(&["fetch", "-q", "origin"]);
    let (v, _) = w.bundle_with(&["check", &arg], None);
    assert_eq!(v["result"]["tip"]["name"], "origin/NeXT", "{v}");

    let (v, code) = w.bundle_with(&["check", &arg], Some("no-such-branch"));
    assert_eq!(code, 1, "{v}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("no-such-branch"), "names the value: {v}");
}

/// AC-3: the `--tip` help of every bundle action names the local branch first.
#[test]
fn every_bundle_action_help_names_the_local_branch_tip() {
    let w = World::new();
    for action in ["ready", "check", "body", "build", "verify"] {
        let out = w
            .home
            .command(&["bundle", action, "--help"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            text.contains("refs/heads/<branch>") && text.contains("origin/<branch>"),
            "bundle {action} --help names the local branch and the fallback: {text}"
        );
        assert!(
            text.find("refs/heads/<branch>") < text.find("origin/<branch>"),
            "bundle {action} --help names the local branch first: {text}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// SPEC-20261125-bundle-reads-repaired-note: the newest hand-back note is read, a REPAIRED one
// included, and the answer names the note it read

impl World {
    /// A note of the kind `card note` accepts as a hand-back after a failed audit: the gate takes
    /// `REPAIRED <card> head=<head>` as the first line.
    fn repaired_note(&self, card: &str, head: &str, body: &str) -> i64 {
        self.note(card, &format!("REPAIRED {card} head={head}\n{body}"))
    }

    /// A note with the kind and the author the test names (the leader's notes are `decision`
    /// notes by `leader`).
    fn note_by(&self, card: &str, kind: &str, author: &str, text: &str) -> i64 {
        let id: i64 = card.strip_prefix("C-").unwrap().parse().unwrap();
        let mut w = ledger::open_write(self.home.path(), "demo").unwrap();
        ledger::workflow::add_note(&mut w, id, kind, author, None, text, None)
            .unwrap()
            .note_id
    }
}

/// The `heads` entry of a `check` answer.
fn head_entry(v: &Value) -> &Value {
    &v["result"]["heads"][0]
}

/// REQ-1, REQ-2: after a READY note a REPAIRED note with another head is the note that is read,
/// the answer names it, and the first card's answer names its READY note.
#[test]
fn a_repaired_note_after_a_ready_note_is_the_note_that_is_read() {
    let w = World::new();
    let (old, new) = (w.clean_head("spec/r1a"), w.clean_head("spec/r1b"));
    let c = w.new_card();
    w.ready_note_with(&c, &old, "guard-mutant: a | removed x | exit 1");
    let repaired = w.repaired_note(&c, &new, "guard-mutant: b | removed y | exit 100");
    let (v, code) = w.bundle(&["check", &c]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(head_entry(&v)["head"], new.as_str(), "{v}");
    assert_eq!(
        head_entry(&v)["read_note"],
        serde_json::json!({"note_id": repaired, "marker": "REPAIRED"}),
        "{v}"
    );
    assert_eq!(warnings(&v), Vec::<(String, String)>::new(), "{v}");

    // A card with its READY note only: the answer names that note.
    let only = w.new_card();
    let head = w.clean_head("spec/r1c");
    let ready = w.ready_note_with(&only, &head, "guard-mutant: a | removed x | exit 1");
    let (v, _) = w.bundle(&["check", &only]);
    assert_eq!(
        head_entry(&v)["read_note"],
        serde_json::json!({"note_id": ready, "marker": "LANE-READY-INTEGRATION"}),
        "{v}"
    );

    // `bundle ready` lists the repaired head and its marker, not the old head.
    let (v, _) = w.bundle(&["ready"]);
    let listed = v["result"]["heads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["card"] == c.as_str())
        .unwrap_or_else(|| panic!("{c} is not listed: {v}"));
    assert_eq!(listed["head"], new.as_str(), "{v}");
    assert_eq!(listed["note_id"], repaired, "{v}");
    assert_eq!(listed["marker"], "REPAIRED", "{v}");
}

/// REQ-3: a REPAIRED note with no `guard-mutant:` line is warned about even when the READY note
/// before it has good lines; naming the old head reads the old note's lines.
#[test]
fn a_repaired_note_without_mutant_lines_is_not_filled_from_the_old_note() {
    let w = World::new();
    let (old, new) = (w.clean_head("spec/r2a"), w.clean_head("spec/r2b"));
    let c = w.new_card();
    w.ready_note_with(&c, &old, "guard-mutant: a | removed x | exit 1");
    w.repaired_note(&c, &new, "checks: all green");
    let (v, code) = w.bundle(&["check", &c]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        warnings(&v),
        vec![(c.clone(), "mutant_line_missing".to_string())],
        "{v}"
    );
    assert_eq!(v["result"]["warnings"][0]["head"], new.as_str(), "{v}");

    let arg = format!("{c}={old}");
    let (v, _) = w.bundle(&["check", &arg]);
    assert_eq!(warnings(&v), Vec::<(String, String)>::new(), "{v}");
}

/// REQ-4: a note by the leader, or a decision note, is no hand-back note whatever its first line
/// says: the lane's READY note stays the one that is read.
#[test]
fn a_note_written_by_the_leader_is_not_a_hand_back_note() {
    let w = World::new();
    let (old, other) = (w.clean_head("spec/r3a"), w.clean_head("spec/r3b"));
    let c = w.new_card();
    let ready = w.ready_note_with(&c, &old, "guard-mutant: a | removed x | exit 1");
    // The leader quotes a marker line (kind decision, author leader).
    w.note_by(
        &c,
        "decision",
        "leader",
        &format!("REPAIRED {c} head={other}\nthe leader quotes the lane"),
    );
    // A report by the leader, and a decision note by a lane, both with a marker first line.
    w.note_by(
        &c,
        "report",
        "leader",
        &format!("LANE-READY-INTEGRATION {c} head={other}\nby the leader"),
    );
    w.note_by(
        &c,
        "decision",
        "lane",
        &format!("REPAIRED {c} head={other}\na decision note"),
    );
    let (v, code) = w.bundle(&["check", &c]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(head_entry(&v)["head"], old.as_str(), "{v}");
    assert_eq!(
        head_entry(&v)["read_note"],
        serde_json::json!({"note_id": ready, "marker": "LANE-READY-INTEGRATION"}),
        "{v}"
    );
}

/// REQ-1: a newest hand-back note that does not read (a card name that is not this card's, a head
/// that is not 40 lowercase hex digits) is not replaced by an older note: the answer says the note
/// does not read.
#[test]
fn a_newest_hand_back_note_that_does_not_read_is_not_replaced_by_an_older_one() {
    let w = World::new();
    let old = w.clean_head("spec/r4a");
    for first in [
        "REPAIRED C-999 head=0123456789abcdef0123456789abcdef01234567".to_string(),
        format!("REPAIRED {{card}} head={}", &old[..39]),
    ] {
        let c = w.new_card();
        w.ready_note_with(&c, &old, "guard-mutant: a | removed x | exit 1");
        let bad = w.note(&c, &first.replace("{card}", &c));
        let (v, code) = w.bundle(&["check", &c]);
        assert_ne!(code, 2, "{v}");
        assert_eq!(
            findings(&v),
            vec![(c.clone(), "no_ready_line".to_string())],
            "{first}: {v}"
        );
        let detail = v["result"]["findings"][0]["detail"].to_string();
        assert!(detail.contains(&bad.to_string()), "{detail}");
        assert!(head_entry(&v)["head"].is_null(), "{v}");
    }
}

// ---- SPEC-20261127-review-term-rename (slice 1b): the review name is read like the audit name ----

/// The same verdict line under the review name.
fn review_verdict(card: &str, prefix: &str, head: &str, base: &str, word: &str) -> String {
    format!("REVIEW {card} ({prefix}) head {head} base {base} — verdict: {word}\nbody")
}

#[test]
fn a_review_named_pass_counts_like_an_audit_named_pass() {
    let w = World::new();
    let tip = w.tip_sha();
    let a = w.head(
        "spec/ra",
        TIP,
        &[("src/ra.rs", "fn ra() {}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let b = w.head(
        "spec/rb",
        TIP,
        &[("src/rb.rs", "fn rb() {}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let (ca, cb) = (w.new_card(), w.new_card());
    w.ready_note(&ca, &a);
    w.ready_note(&cb, &b);
    let audit = w.note(&ca, &verdict(&ca, SPEC, &a, &tip, "PASS"));
    let review = w.note(&cb, &review_verdict(&cb, SPEC, &b, &tip, "PASS"));

    let (v, _) = w.bundle(&["check", &ca, &cb]);
    assert_eq!(findings(&v), vec![], "{v}");
    let heads = v["result"]["heads"].as_array().unwrap();
    assert_eq!(heads[0]["pass_note"], audit, "{v}");
    assert_eq!(heads[1]["pass_note"], review, "{v}");
}

#[test]
fn a_review_named_pass_states_its_tier_like_an_audit_named_pass() {
    let w = World::new();
    let tip = w.tip_sha();
    // Floor 2: a change under `.claude/`; a PASS that states tier 1 is below it.
    let two = w.head(
        "spec/rtwo",
        TIP,
        &[(".claude/r.md", "x\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let c2 = w.new_card();
    w.ready_note(&c2, &two);
    let low = w.note(
        &c2,
        &review_verdict(&c2, &format!("{SPEC}, tier 1"), &two, &tip, "PASS"),
    );

    let (v, _) = w.bundle(&["check", &c2]);
    assert_eq!(
        findings(&v),
        vec![(c2.clone(), "audit_tier_low".to_string())],
        "{v}"
    );
    let f = &v["result"]["findings"][0];
    assert_eq!(f["detail"]["floor"], 2, "{v}");
    assert_eq!(f["detail"]["pass_tier"], 1, "{v}");
    assert_eq!(f["detail"]["note_id"], low, "{v}");
}

#[test]
fn a_review_line_that_does_not_read_is_listed_and_a_line_of_another_name_is_not_a_pass() {
    let w = World::new();
    let tip = w.tip_sha();
    let h = w.head(
        "spec/rc",
        TIP,
        &[("src/rc.rs", "fn rc() {}\n")],
        SPEC,
        &[1, 2],
        true,
    );
    let c = w.new_card();
    w.ready_note(&c, &h);
    // A first word that is neither name is no verdict, even with every field right.
    w.note(
        &c,
        &format!("INSPECT {c} ({SPEC}) head {h} base {tip} — verdict: PASS\nbody"),
    );
    let unreadable = w.note(&c, "REVIEW free text without the head fields");

    let (v, _) = w.bundle(&["check", &c]);
    assert_eq!(
        findings(&v),
        vec![(c.clone(), "audit_missing".to_string())],
        "{v}"
    );
    assert_eq!(
        v["result"]["unreadable_verdict"],
        serde_json::json!([{"card": c, "note_id": unreadable}]),
        "{v}"
    );
}
