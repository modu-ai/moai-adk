//! SDD-8 (SPEC-20261118-spec-close): `moai spec close <SPEC-ID>` closes an approved SPEC whose
//! work is merged: its status line becomes `completed`, a linked card is closed through
//! `card done`, and the commit is printed, never run. Every refusal leaves every byte under the
//! temporary HOME (project, `.git`, ledger) as it was. A temporary repository, a temporary
//! ledger and a stub `gh` only: never the network, the real HOME or the real ledger.

mod common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::Output;

const ID: &str = "SPEC-20261117-login-fix";
const BRANCH: &str = "spec/20261117-login-fix";
const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
#[cfg(unix)] // only the unix-only tests use it
const MERGE: &str = "0123456789abcdef0123456789abcdef01234567";
#[cfg(unix)] // only the unix-only tests use it
const HEAD: &str = "89abcdef0123456789abcdef0123456789abcdef";
const MET: &str = "\n## Result\n\n- AC-1: met — the test passes\n";

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{} / {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn ok(out: &Output) -> Value {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    v["result"].clone()
}

fn refused(out: &Output) -> String {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(1), "{v}");
    v["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// A template's text with every `<…>` placeholder filled with the word `filled`.
fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str("filled");
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/// A HOME with the registered ledger of project `demo`, a git repository there on `main`, and
/// a stub `gh` outside the HOME that answers pull request reads from files.
struct World {
    home: TempHome,
    project: PathBuf,
    _host: tempfile::TempDir,
    dir: PathBuf,
    gh: PathBuf,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        let host = tempfile::Builder::new()
            .prefix("moai-test-host-")
            .tempdir()
            .unwrap();
        let dir = host.path().to_path_buf();
        let script = format!(
            "#!/bin/sh\nurl=''\nfor a in \"$@\"; do case \"$a\" in https://*) url=\"$a\";; esac; done\n\
             case \"$url\" in\n\
               */pulls/*) n=${{url##*/pulls/}}; if [ -f '{dir}/pull-'$n'.json' ]; then printf 'HTTP/2.0 200 OK\\r\\n\\r\\n'; cat '{dir}/pull-'$n'.json'; exit 0; fi;;\n\
             esac\n\
             printf 'HTTP/2.0 404 Not Found\\r\\n\\r\\n{{}}'; exit 1\n",
            dir = dir.display()
        );
        let gh = dir.join("gh-stub");
        common::write_executable(&gh, &script);
        let w = World {
            home,
            project,
            _host: host,
            dir,
            gh,
        };
        w.git(&["init", "-q", "-b", "main"]);
        fs::write(w.project.join("a.txt"), "a\n").unwrap();
        w.git(&["add", "-A"]);
        w.commit("init");
        w
    }

    fn p(&self) -> &str {
        self.project.to_str().unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        common::git::git(&self.project, args)
    }

    fn commit(&self, message: &str) {
        self.git_as(&["commit", "-q", "-m", message]);
    }

    fn git_as(&self, args: &[&str]) {
        let mut all = vec![
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ];
        all.extend_from_slice(args);
        common::git::git_ok(&self.project, &all);
    }

    fn run(&self, args: &[&str], session: Option<&str>) -> Output {
        let mut cmd = self.home.command(args);
        cmd.env("MOAI_FORGE_GH_BIN", &self.gh);
        if let Some(s) = session {
            cmd.env(SESSION_VAR, s);
        }
        cmd.output().expect("run moai")
    }

    /// `moai card <args> --project P` as `S_A`.
    fn card(&self, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.p()]);
        self.run(&all, Some(S_A))
    }

    /// `moai spec close <id> --project P <extra>` as `S_A`.
    fn close(&self, id: &str, extra: &[&str]) -> Output {
        let mut all = vec!["spec", "close", id, "--project", self.p()];
        all.extend_from_slice(extra);
        self.run(&all, Some(S_A))
    }

    fn spec_file(&self, id: &str) -> PathBuf {
        self.project.join(".moai/specs").join(id).join("spec.md")
    }

    /// Writes SPEC `SPEC-20261117-<slug>` with placeholders filled, approved when `approved`,
    /// with `result` appended. Returns its id.
    fn write_spec(&self, slug: &str, approved: bool, result: &str) -> String {
        let r = ok(&self.run(
            &[
                "spec",
                "new",
                slug,
                "--title",
                "Login fix",
                "--minimal",
                "--date",
                "2026-11-17",
                "--project",
                self.p(),
            ],
            None,
        ));
        let id = r["id"].as_str().unwrap().to_string();
        let path = self.spec_file(&id);
        fs::write(&path, filled(&fs::read_to_string(&path).unwrap())).unwrap();
        if approved {
            let shown = ok(&self.run(&["spec", "show", &id, "--project", self.p()], None));
            let digest = shown["spec"]["digest"].as_str().unwrap().to_string();
            let text = fs::read_to_string(&path).unwrap().replace(
                "status: draft\n",
                &format!(
                    "status: approved\napproval:\n  by: user\n  at: 2026-11-17\n  basis: test \
                     selection\n  digest: {digest}\n"
                ),
            );
            fs::write(&path, text).unwrap();
        }
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(result);
        fs::write(&path, text).unwrap();
        ok(&self.run(&["spec", "check", &id, "--project", self.p()], None));
        id
    }

    /// The SPEC written and committed on its branch with its trailer, then merged into `main`.
    fn merged(&self, approved: bool, result: &str) {
        self.merged_on(BRANCH, approved, result);
    }

    /// As [`World::merged`], on the branch named `branch` (either form of the SPEC's branch).
    fn merged_on(&self, branch: &str, approved: bool, result: &str) {
        self.git(&["switch", "-q", "-c", branch]);
        self.write_spec("login-fix", approved, result);
        self.git(&["add", "-A"]);
        self.commit(&format!("docs(spec): login fix\n\nMoai-Spec: {ID}"));
        self.git(&["switch", "-q", "main"]);
        self.git_as(&["merge", "-q", "--no-ff", "-m", "Merge login fix", branch]);
    }

    /// More work on `branch`, not merged into `main`.
    fn unmerged_work_on(&self, branch: &str) {
        self.git(&["switch", "-q", branch]);
        fs::write(self.project.join("b.txt"), "b\n").unwrap();
        self.git(&["add", "-A"]);
        self.commit(&format!("more work\n\nMoai-Spec: {ID}"));
        self.git(&["switch", "-q", "main"]);
    }

    /// What the host says about pull request `number` from now on.
    #[cfg(unix)] // only the unix-only tests use it
    fn host_pr(&self, number: u64, merged: bool) {
        let pull = json!({
            "number": number, "state": if merged { "closed" } else { "open" }, "merged": merged,
            "merged_at": if merged { json!("2026-11-17T00:00:00Z") } else { Value::Null },
            "merge_commit_sha": if merged { json!(MERGE) } else { Value::Null },
            "head": {"sha": HEAD},
        });
        fs::write(
            self.dir.join(format!("pull-{number}.json")),
            pull.to_string(),
        )
        .unwrap();
    }

    /// Card C-1, taken by `S_A` at generation 1, its one criterion met, pull request 7 linked
    /// (merged when `merged`), in `review`, naming SPEC `spec` when given.
    #[cfg(unix)] // only the unix-only tests use it
    fn review_card(&self, spec: Option<&str>, merged: bool) {
        ok(&self.card(&[
            "add", "--title", "t", "--kind", "fix", "--scope", "src/", "--ac", "it works",
        ]));
        ok(&self.card(&["ready", "C-1"]));
        ok(&self.card(&["take", "C-1"]));
        if let Some(id) = spec {
            ok(&self.card(&["spec", "C-1", id]));
        }
        ok(&self.card(&[
            "criterion",
            "C-1",
            "1",
            "--generation",
            "1",
            "--met",
            "--evidence",
            "test passed",
        ]));
        self.host_pr(7, merged);
        ok(&self.card(&["pr", "C-1", "7", "--generation", "1", "--repo", "octo/demo"]));
        ok(&self.card(&["review", "C-1", "--generation", "1"]));
    }

    /// Every path and byte under the temporary HOME: the project, its `.git` and the ledger.
    fn everything(&self) -> Vec<(String, Vec<u8>)> {
        common::cli::tree_state(self.home.path())
    }
}

#[test]
fn close_completes_a_merged_spec_and_prints_the_commit() {
    let w = World::new();
    w.merged(true, MET);
    let head = w.git(&["rev-parse", "HEAD"]);
    let before = fs::read_to_string(w.spec_file(ID)).unwrap();
    let r = ok(&w.close(ID, &[]));
    assert_eq!(r["action"], "close");
    assert_eq!(r["spec"], ID);
    assert_eq!(
        (r["from"].clone(), r["status"].clone()),
        ("approved".into(), "completed".into())
    );
    assert_eq!(r["base"], "main");
    assert_eq!(r["writes"], true);
    assert!(r["card"].is_null(), "{r}");
    // Only the status line changed, and the file now passes the closure check.
    let after = fs::read_to_string(w.spec_file(ID)).unwrap();
    assert_eq!(
        after,
        before.replacen("status: approved\n", "status: completed\n", 1)
    );
    ok(&w.run(
        &["spec", "check", ID, "--closure", "--project", w.p()],
        None,
    ));
    // Nothing was committed; the commit is a preview naming the file and the trailer.
    assert_eq!(w.git(&["rev-parse", "HEAD"]), head);
    let path = format!(".moai/specs/{ID}/spec.md");
    assert_eq!(w.git(&["status", "--porcelain"]), format!("M {path}"));
    let next: Vec<&str> = r["next"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(next[0], format!("moai trailers --spec {ID}"), "{r}");
    assert!(next[1].starts_with("git commit -m "), "{r}");
    assert!(next[1].contains(&format!("Moai-Spec: {ID}")), "{r}");
    assert!(next[1].ends_with(&format!(" -- {path}")), "{r}");
    // Closed once: a second close is refused and changes nothing.
    let before = w.everything();
    let m = refused(&w.close(ID, &[]));
    assert!(m.contains("completed"), "{m}");
    assert_eq!(w.everything(), before);
}

const NAME_FIRST: &str = "spec/login-fix-20261117";

/// Audit of C-112 (note 3228, N4): `spec close` reads the SPEC's name-first branch like the old
/// one. A merged name-first branch closes the SPEC and is named as the merged branch; one with
/// work that is not merged refuses.
#[test]
fn close_reads_a_name_first_branch() {
    let w = World::new();
    w.merged_on(NAME_FIRST, true, MET);
    let r = ok(&w.close(ID, &[]));
    assert_eq!(r["merged"]["branch"], json!(NAME_FIRST), "{r}");
    assert_eq!(r["status"], "completed");

    let w = World::new();
    w.merged_on(NAME_FIRST, true, MET);
    w.unmerged_work_on(NAME_FIRST);
    let before = w.everything();
    let m = refused(&w.close(ID, &[]));
    assert!(m.contains("not merged") && m.contains(NAME_FIRST), "{m}");
    assert_eq!(w.everything(), before);
}

/// Audit of C-112 (note 3228, N2): a SPEC with a branch in both forms is refused by `spec close`
/// as by `spec take`, even when the name-first branch is merged: the old-form branch may hold
/// work that never merged, and `close` would not look at it.
#[test]
fn close_refuses_a_spec_with_a_branch_in_both_forms() {
    let w = World::new();
    w.merged_on(NAME_FIRST, true, MET);
    w.git(&["branch", BRANCH]);
    w.unmerged_work_on(BRANCH);
    let before = w.everything();
    let m = refused(&w.close(ID, &[]));
    assert!(
        m.contains("both forms") && m.contains(NAME_FIRST) && m.contains(BRANCH),
        "{m}"
    );
    assert_eq!(w.everything(), before);
}

#[test]
fn close_refuses_and_changes_nothing() {
    // Each case: a world, the id, extra arguments and a word the message must hold.
    type Case = (
        &'static str,
        World,
        &'static str,
        Vec<&'static str>,
        &'static str,
    );
    let mut cases: Vec<Case> = Vec::new();
    let w = World::new();
    w.merged(true, MET);
    cases.push((
        "missing",
        w,
        "SPEC-20261117-nothing-here",
        vec![],
        "not found",
    ));
    let w = World::new();
    w.merged(true, MET);
    cases.push((
        "go id",
        w,
        "SPEC-AUTH-001",
        vec![],
        "SPEC-<yyyymmdd>-<slug>",
    ));
    let w = World::new();
    w.merged(false, MET);
    cases.push(("draft", w, ID, vec![], "approval is the user's"));
    let w = World::new();
    w.merged(true, "");
    cases.push(("no result", w, ID, vec![], "closure_result"));
    let w = World::new();
    w.merged(true, "\n## Result\n\n- AC-1: not yet\n");
    cases.push(("open AC", w, ID, vec![], "closure_open"));
    let w = World::new();
    w.merged(true, MET);
    cases.push(("base not a commit", w, ID, vec!["--base", "nope"], "nope"));
    let w = World::new();
    w.merged(true, MET);
    cases.push(("option base", w, ID, vec!["--base=--output=x"], "--base"));
    // Merged once (the trailer is on `main`), then the branch got more work, not merged.
    let w = World::new();
    w.merged(true, MET);
    w.git(&["switch", "-q", BRANCH]);
    fs::write(w.project.join("b.txt"), "b\n").unwrap();
    w.git(&["add", "-A"]);
    w.commit(&format!("more work\n\nMoai-Spec: {ID}"));
    w.git(&["switch", "-q", "main"]);
    cases.push(("unmerged branch", w, ID, vec![], "not merged"));
    // A recorded base shaped like an option names no commit and writes nothing.
    let w = World::new();
    w.merged(true, MET);
    let planted = w.home.path().join("planted.txt");
    w.git(&[
        "config",
        &format!("branch.{BRANCH}.moai-base"),
        &format!("--output={}", planted.display()),
    ]);
    cases.push(("option recorded base", w, ID, vec![], "not a commit"));
    // No branch and no trailer commit on the base.
    let w = World::new();
    w.write_spec("login-fix", true, MET);
    w.git(&["add", "-A"]);
    // The message names the SPEC, but no trailer does; another SPEC's trailer is no evidence.
    w.commit(&format!(
        "docs(spec): add {ID}\n\nMoai-Spec: SPEC-20261117-other-fix"
    ));
    cases.push(("no trailer", w, ID, vec![], "Moai-Spec"));

    for (name, w, id, extra, says) in cases {
        let before = w.everything();
        let m = refused(&w.close(id, &extra));
        assert!(m.starts_with("spec close refused: "), "{name}: {m}");
        assert!(m.contains(says), "{name}: {m}");
        assert_eq!(w.everything(), before, "{name}");
    }
}

// Windows cannot start the stand-in for gh, a /bin/sh script, so this test stays unix-only.
#[cfg(unix)]
#[test]
fn close_with_a_card_marks_it_done() {
    let w = World::new();
    w.merged(true, MET);
    w.review_card(Some(ID), true);
    let r = ok(&w.close(ID, &["--card", "C-1", "--generation", "1"]));
    assert_eq!(r["card"]["action"], "done", "{r}");
    assert_eq!(r["card"]["state"], "done", "{r}");
    assert_eq!(r["status"], "completed");
    ok(&w.run(
        &["spec", "check", ID, "--closure", "--project", w.p()],
        None,
    ));
    let shown = ok(&w.card(&["show", "C-1"]));
    assert_eq!(shown["state"], "done", "{shown}");
    // No card number reaches a shared place: the printed commit names none.
    assert!(!r["next"].to_string().contains("C-1"), "{r}");
}

/// SPEC-20261123-cleanup-outbox-followups REQ-6: `spec close --card` closes the card through
/// `card done`, so the cleanup executor runs after the close: a clean, merged worktree and its
/// merged branch are gone and the answer's `card` carries the `cleanup_outbox` key.
#[test]
fn fu4_close_with_a_card_runs_the_cleanup_outbox() {
    let w = World::new();
    // The profile names `main` as the integration branch the cleanup measures "merged" against.
    let cfg = moai_cli::state_root::path(&w.project, "project.yaml");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(
        &cfg,
        "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
         \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \
         \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"main\"}}",
    )
    .unwrap();
    w.merged(true, MET);

    let wt = fs::canonicalize(&w.dir).unwrap().join("wt-fu4");
    w.git(&[
        "worktree",
        "add",
        "-q",
        "--detach",
        wt.to_str().unwrap(),
        "main",
    ]);
    w.git(&["branch", "lane/fu4", "main"]);
    ok(&w.card(&[
        "add", "--title", "t", "--kind", "fix", "--scope", "src/", "--ac", "it works",
    ]));
    ok(&w.card(&["ready", "C-1"]));
    ok(&w.card(&[
        "take",
        "C-1",
        "--worktree",
        wt.to_str().unwrap(),
        "--branch",
        "lane/fu4",
    ]));
    ok(&w.card(&["spec", "C-1", ID]));
    ok(&w.card(&[
        "criterion",
        "C-1",
        "1",
        "--generation",
        "1",
        "--met",
        "--evidence",
        "test passed",
    ]));
    ok(&w.card(&["review", "C-1", "--generation", "1"]));
    // An m-flow project closes a card on its local landing: the merged tip stands for it.
    let tip = w.git(&["rev-parse", "main"]);
    ok(&w.card(&["landed", "C-1", "--head", &tip, "--by", "leader"]));

    // The cleanup treats a worktree changed less than a day ago as in use: its clock is moved on.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut cmd = w.home.command(&[
        "spec",
        "close",
        ID,
        "--project",
        w.p(),
        "--card",
        "C-1",
        "--generation",
        "1",
    ]);
    cmd.env("MOAI_FORGE_GH_BIN", &w.gh)
        .env(SESSION_VAR, S_A)
        .env(
            moai_cli::worktree_cleanup::NOW_SEAM,
            (now + 3 * 86_400).to_string(),
        )
        .env("PATH", std::env::var("PATH").unwrap_or_default());
    let r = ok(&cmd.output().expect("run moai"));
    assert_eq!(r["card"]["state"], "done", "{r}");
    let outbox = &r["card"]["cleanup_outbox"];
    assert_eq!(outbox["error"], json!(null), "{r}");
    assert_eq!(outbox["requests"][0]["status"], "settled", "{r}");
    assert!(!wt.exists(), "the worktree is still there: {r}");
    assert!(
        w.git(&["for-each-ref", "refs/heads/lane/fu4"]).is_empty(),
        "the branch is still there: {r}"
    );
}

// Windows cannot start the stand-in for gh, a /bin/sh script, so this test stays unix-only.
#[cfg(unix)]
#[test]
fn a_card_refusal_changes_nothing() {
    // `card done` refuses: the pull request is not merged.
    let open_pr = World::new();
    open_pr.merged(true, MET);
    open_pr.review_card(Some(ID), false);
    // The card names no SPEC.
    let unlinked = World::new();
    unlinked.merged(true, MET);
    unlinked.review_card(None, true);
    // The card names another SPEC.
    let other = World::new();
    other.merged(true, MET);
    let other_id = other.write_spec("other-fix", false, "");
    other.review_card(Some(&other_id), true);
    for (name, w, says) in [
        ("open pr", &open_pr, "merged pull request"),
        ("unlinked", &unlinked, "names no SPEC"),
        ("other", &other, "SPEC-20261117-other-fix"),
    ] {
        let before = w.everything();
        let m = refused(&w.close(ID, &["--card", "C-1", "--generation", "1"]));
        assert!(m.starts_with("spec close refused: "), "{name}: {m}");
        assert!(m.contains(says), "{name}: {m}");
        assert_eq!(w.everything(), before, "{name}");
    }
    // No session id: no holder, refused before anything.
    let before = open_pr.everything();
    let out = open_pr.run(
        &[
            "spec",
            "close",
            ID,
            "--project",
            open_pr.p(),
            "--card",
            "C-1",
            "--generation",
            "1",
        ],
        None,
    );
    let m = refused(&out);
    assert!(m.contains("session"), "{m}");
    assert_eq!(open_pr.everything(), before);
}

#[cfg(unix)] // only the unix-only tests use it
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";

/// Changes the ledger directly: the fixture of a state no command reaches in a test's time
/// (a lease that ended, a reservation that is released while the card is in review).
#[cfg(unix)] // only the unix-only tests use it
fn ledger_sql(w: &World, sql: &str) {
    let path = ledger::ledger_path(w.home.path(), "demo").unwrap();
    rusqlite::Connection::open(path)
        .unwrap()
        .execute(sql, [])
        .unwrap();
}

/// Audit B1: `card done` records a reservation refusal as a `fence_reject` event. `spec close`
/// checks the reservation read-only first, so these refusals change no byte of the ledger.
// Windows cannot start the stand-in for gh, a /bin/sh script, so this test stays unix-only.
#[cfg(unix)]
#[test]
fn reservation_refusals_change_nothing() {
    let cases: [(&str, Option<&str>, &str, &str); 3] = [
        ("unknown generation", None, "2", "generation 2"),
        ("another session", Some(S_B), "1", "card done would refuse"),
        (
            "released",
            Some("UPDATE reservation SET status = 'released'"),
            "1",
            "card done would refuse",
        ),
    ];
    for (name, extra, generation, says) in cases {
        let w = World::new();
        w.merged(true, MET);
        w.review_card(Some(ID), true);
        let session = match (name, extra) {
            ("another session", Some(s)) => s,
            (_, Some(sql)) => {
                ledger_sql(&w, sql);
                S_A
            }
            _ => S_A,
        };
        let before = w.everything();
        let out = w.run(
            &[
                "spec",
                "close",
                ID,
                "--project",
                w.p(),
                "--card",
                "C-1",
                "--generation",
                generation,
            ],
            Some(session),
        );
        let m = refused(&out);
        assert!(m.starts_with("spec close refused: "), "{name}: {m}");
        assert!(m.contains(says), "{name}: {m}");
        assert_eq!(w.everything(), before, "{name}");
    }
}

/// `card done` needs no live lease (`workflow::done`), so neither does `spec close --card`: a
/// lease that ended is no refusal, and the card and the SPEC both close.
// Windows cannot start the stand-in for gh, a /bin/sh script, so this test stays unix-only.
#[cfg(unix)]
#[test]
fn an_ended_lease_does_not_stop_the_close() {
    let w = World::new();
    w.merged(true, MET);
    w.review_card(Some(ID), true);
    ledger_sql(&w, "UPDATE reservation SET lease_until = 1");
    let r = ok(&w.close(ID, &["--card", "C-1", "--generation", "1"]));
    assert_eq!(r["card"]["state"], "done", "{r}");
    assert_eq!(r["status"], "completed");
}

/// Audit N2: when the SPEC cannot be written after `card done`, the message says the card is
/// done and that the next step is the same close without `--card`.
#[cfg(unix)]
#[test]
fn a_spec_write_failure_after_card_done_names_the_next_step() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new();
    w.merged(true, MET);
    w.review_card(Some(ID), true);
    let folder = w.spec_file(ID).parent().unwrap().to_path_buf();
    let spec_before = fs::read(w.spec_file(ID)).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let out = w.close(ID, &["--card", "C-1", "--generation", "1"]);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    let v = envelope(&out);
    assert_ne!(out.status.code(), Some(0), "{v}");
    let m = v["error"]["message"].as_str().unwrap_or_default();
    assert!(m.starts_with("spec close: the card is done, but "), "{m}");
    assert!(
        m.contains(&format!("`moai spec close {ID}` again without --card")),
        "{m}"
    );
    assert_eq!(fs::read(w.spec_file(ID)).unwrap(), spec_before);
    assert_eq!(ok(&w.card(&["show", "C-1"]))["state"], "done");
    // The step it names completes the SPEC.
    assert_eq!(ok(&w.close(ID, &[]))["status"], "completed");
}

/// Audit N3: a trailer naming a longer id (`<ID>-extra`) is not this SPEC's merge evidence.
#[test]
fn a_trailer_of_a_longer_id_is_not_merge_evidence() {
    let w = World::new();
    w.write_spec("login-fix", true, MET);
    w.git(&["add", "-A"]);
    w.commit(&format!("docs(spec): add {ID}\n\nMoai-Spec: {ID}-extra"));
    let before = w.everything();
    let m = refused(&w.close(ID, &[]));
    assert!(m.contains(&format!("carries `Moai-Spec: {ID}`")), "{m}");
    assert_eq!(w.everything(), before);
}
