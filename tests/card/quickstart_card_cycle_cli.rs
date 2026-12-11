//! SPEC-20261210-quickstart-docs AC-3 (REQ-4): the quickstart page's "One card lap" command
//! block runs in a temporary project and each step's real answer is asserted. The commands run
//! exactly as the page writes them, in order, with the temp project as the working directory and
//! a temporary HOME holding the registered ledger — the stand-in for the page's prerequisite
//! "Run /moai project first — it creates the profile and registers the ledger", built the way
//! `tests/card/card_cli.rs`'s `registered()` stands in for it.
//!
//! @cc:proves SPEC-20261210-quickstart-docs AC-3

#![cfg(unix)]

use crate::common::home::TempHome;
use crate::common::CleanEnv;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The session id the page's flow assumes. Every holder command (`take`, `check`, `criterion`,
/// `submit`) answers "this session has no id, and a holder is always the session's own id"
/// without one, so the fixture carries a well-formed `CLAUDE_CODE_SESSION_ID` (hex digits and
/// `-`, 8 to 64 characters) — what a reader's running session has.
const SESSION_ID: &str = "01234567-90ab-cdef-1234-567890abcdef";

/// One card lap's world: a temporary HOME, the project `demo` in it with its registered ledger
/// (the `registered()` bootstrap), the project as a git repository with one commit so the taken
/// branch has a tip, and the worktree the page's take names as a real checkout of that branch —
/// a relative `--worktree` is recorded only as the absolute top of a checkout, so the folder
/// cannot be a bare directory.
fn lap() -> (TempHome, PathBuf, PathBuf) {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    crate::common::git::git_ok(&project, &["init", "-q"]);
    // The profile the CLI writes stays untracked on disk; the bootstrap commit carries an
    // ordinary file so `git worktree add` has a tip.
    std::fs::write(project.join("demo.md"), b"demo\n").unwrap();
    crate::common::git::git_in(&project, &["add", "demo.md"]);
    crate::common::git::git_in(&project, &["commit", "-m", "fixture: the demo project"]);
    crate::common::git::git_in(
        &project,
        &[
            "worktree",
            "add",
            "-b",
            "card/first-change",
            ".claude/worktrees/first-change",
        ],
    );
    let worktree = fs::canonicalize(project.join(".claude/worktrees/first-change")).unwrap();
    (home, project, worktree)
}

/// One `moai` run of the page: the temp project is the working folder (the `project` positional
/// defaults to `.`), the temporary HOME holds the ledger, the session id names the holder. The
/// environment carries nothing else of this machine.
fn run(home: &TempHome, project: &Path, args: &[&str]) -> Output {
    let mut cmd = Command::new(crate::common::MOAI_BIN);
    cmd.args(args)
        .current_dir(project)
        .clean_env()
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .env("PATH", "/usr/bin:/bin")
        .env("CLAUDE_CODE_SESSION_ID", SESSION_ID);
    cmd.output().expect("run moai")
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

/// The `result` of a command that succeeds exactly as the page's reader sees it.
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
    assert_eq!(v["operation"], json!("card"), "{v}");
    v["result"].clone()
}

/// The refusal of a command that answers no: exit 1, its `kind` and its message.
fn refusal(out: &Output) -> (String, String) {
    assert_eq!(
        out.status.code(),
        Some(1),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    (
        v["error"]["kind"].as_str().unwrap().to_string(),
        v["error"]["message"].as_str().unwrap().to_string(),
    )
}

/// The lap's steps from its first card command through the criterion step: every command of the
/// page's "One card lap" block except the hand-in, in the page's order, each answer asserted as
/// the page's flow says.
fn lap_through_criterion(home: &TempHome, project: &Path, worktree: &Path) {
    // `moai card add --title "Add a greeting module" --ac "The module prints a greeting" --scope src/`
    let added = result(&run(
        home,
        project,
        &[
            "card",
            "add",
            "--title",
            "Add a greeting module",
            "--ac",
            "The module prints a greeting",
            "--scope",
            "src/",
        ],
    ));
    assert_eq!(added["action"], json!("add"), "{added}");
    assert_eq!(
        added["name"],
        json!("C-1"),
        "the first card of a fresh ledger: {added}"
    );
    assert_eq!(added["state"], json!("draft"), "{added}");
    assert_eq!(added["criteria"], json!(1), "{added}");
    assert_eq!(added["writes"], json!(true), "{added}");

    // `moai card ready C-1`
    let ready = result(&run(home, project, &["card", "ready", "C-1"]));
    assert_eq!(ready["action"], json!("ready"), "{ready}");
    assert_eq!(ready["name"], json!("C-1"), "{ready}");
    assert_eq!(ready["from"], json!("draft"), "{ready}");
    assert_eq!(ready["state"], json!("ready"), "{ready}");
    assert_eq!(ready["writes"], json!(true), "{ready}");

    // `moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change`
    let take = result(&run(
        home,
        project,
        &[
            "card",
            "take",
            "C-1",
            "--worktree",
            ".claude/worktrees/first-change",
            "--branch",
            "card/first-change",
        ],
    ));
    assert_eq!(take["action"], json!("take"), "{take}");
    assert_eq!(take["state"], json!("active"), "{take}");
    assert_eq!(
        take["scope_source"],
        json!("card"),
        "the card's own scope: {take}"
    );
    assert_eq!(take["reservation"]["generation"], json!(1), "{take}");
    assert_eq!(take["reservation"]["status"], json!("held"), "{take}");
    assert_eq!(take["reservation"]["holder"], json!(SESSION_ID), "{take}");
    assert_eq!(
        take["reservation"]["branch"],
        json!("card/first-change"),
        "{take}"
    );
    assert_eq!(
        take["reservation"]["write_scope"],
        json!(["src/"]),
        "{take}"
    );
    let recorded = take["reservation"]["worktree"].as_str().unwrap();
    assert!(
        Path::new(recorded).is_absolute(),
        "the relative --worktree is recorded absolute: {recorded}"
    );
    assert_eq!(
        fs::canonicalize(recorded).unwrap(),
        worktree,
        "the recorded worktree is the checkout the command named: {recorded}"
    );

    // The greeting file the card's criterion is about, in the worktree the holder works in —
    // the page's "edit the file" step, written before the check reads its path.
    fs::create_dir_all(worktree.join("src")).unwrap();
    fs::write(
        worktree.join("src/greeting.rs"),
        "pub fn greeting() -> &'static str {\n    \"hello\"\n}\n",
    )
    .unwrap();

    // `moai card check C-1 --generation 1 --path src/greeting.rs`
    let check = result(&run(
        home,
        project,
        &[
            "card",
            "check",
            "C-1",
            "--generation",
            "1",
            "--path",
            "src/greeting.rs",
        ],
    ));
    assert_eq!(check["action"], json!("check"), "{check}");
    assert_eq!(check["allowed"], json!(true), "{check}");
    assert_eq!(check["generation"], json!(1), "{check}");
    assert_eq!(check["holder"], json!(SESSION_ID), "{check}");
    assert_eq!(
        check["paths"],
        json!([{"path": "src/greeting.rs", "pattern": "src/"}]),
        "{check}"
    );
    assert_eq!(check["writes"], json!(false), "{check}");

    // The page's "edit the file, commit on the branch": the module is committed on the taken
    // branch, in the taken worktree, so the hand-in's precondition (clean worktree, HEAD at the
    // branch tip) is what a reader's own lap would hold.
    crate::common::git::git_in(worktree, &["add", "src/greeting.rs"]);
    crate::common::git::git_in(worktree, &["commit", "-m", "Add a greeting module"]);

    // `moai card criterion C-1 1 --generation 1 --met --evidence "test run"`
    let criterion = result(&run(
        home,
        project,
        &[
            "card",
            "criterion",
            "C-1",
            "1",
            "--generation",
            "1",
            "--met",
            "--evidence",
            "test run",
        ],
    ));
    assert_eq!(criterion["action"], json!("criterion"), "{criterion}");
    assert_eq!(criterion["name"], json!("C-1"), "{criterion}");
    assert_eq!(criterion["seq"], json!(1), "{criterion}");
    assert_eq!(criterion["status"], json!("met"), "{criterion}");
    assert_eq!(criterion["evidence_ref"], json!("test run"), "{criterion}");
    assert_eq!(criterion["writes"], json!(true), "{criterion}");
}

/// AC-3 (REQ-4): every command of the page's "One card lap" block, in the page's order, answers
/// as the page's flow says, and the hand-in's refusal is the real answer of this world.
#[test]
fn ac3_the_page_s_card_lap_runs_and_answers() {
    let (home, project, worktree) = lap();
    lap_through_criterion(&home, &project, &worktree);

    // `moai card submit C-1 --generation 1`
    //
    // The step's real answer in this world is a refusal, and the test pins it as it is; nothing
    // is fabricated to make the step pass. The fixture's stand-in profile (the `registered()`
    // bootstrap) carries `schema_version` and `project_id` only, while a real `/moai project`
    // run writes the full profile (tools, development methods, hosts, work flow); the submit
    // reads the profile for the integration branch, a profile that fails its own validation is
    // reported as unreadable, and so the submit stops before the fast gates and the check
    // receipt a real project's submit reads. The earlier steps read the profile only
    // tolerantly (the work-in-progress limit, the shared-file list), which is why the lap runs
    // to this step and refuses here.
    //
    // @cc:careful: a fuller fixture profile (as `/moai project` writes it) changes this step's
    // real answer, and the assertion below must change with it.
    // ac2_a_non_local_flow_profile_names_the_way_back below is that fuller world: its hand-in answers the NeXT-Flow refusal, not this one.
    let (kind, message) = refusal(&run(
        &home,
        &project,
        &["card", "submit", "C-1", "--generation", "1"],
    ));
    assert_eq!(kind, json!("invalid_input"), "{message}");
    assert!(
        message.starts_with("card submit refused: "),
        "the refusal names its command: {message}"
    );
    assert!(
        message.contains("the project profile cannot be read"),
        "the real answer of this world: {message}"
    );

    // The refusal wrote nothing: the card stays taken, at the generation it was taken at —
    // the hand-in is the reader's next step, not something this lap lost.
    let show = result(&run(&home, &project, &["card", "show", "C-1"]));
    assert_eq!(show["state"], json!("active"), "{show}");
    assert_eq!(show["reservation"]["generation"], json!(1), "{show}");
    assert_eq!(show["reservation"]["holder"], json!(SESSION_ID), "{show}");
}

/// AC-2: on a profile whose `work_flow` names another flow (the `github-flow` that `/moai
/// project` offers first), the hand-in refuses with the way back — pick NeXT-Flow when `/moai
/// project` asks, or set `work_flow.flow: next-flow` — and the ledger stays unchanged.
#[test]
fn ac2_a_non_local_flow_profile_names_the_way_back() {
    let (home, project, worktree) = lap();
    lap_through_criterion(&home, &project, &worktree);

    // The fixture profile, fuller now the way `/moai project` writes it (precedent:
    // `card_done_mflow_cli.rs`, profile written last): `work_flow` names `github-flow`.
    let cfg = project.join(moai_cli::project_state!("project.yaml"));
    std::fs::write(
        &cfg,
        "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
         \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \
         \"work_flow\": {\"flow\": \"github-flow\"}}",
    )
    .unwrap();

    // `moai card submit C-1 --generation 1`
    let (kind, message) = refusal(&run(
        &home,
        &project,
        &["card", "submit", "C-1", "--generation", "1"],
    ));
    assert_eq!(kind, json!("invalid_input"), "{message}");
    assert!(
        message.starts_with("card submit refused: "),
        "the refusal names its command: {message}"
    );
    assert!(message.contains("`github-flow`"), "{message}");
    assert!(message.contains("not NeXT-Flow"), "{message}");
    assert!(message.contains("`/moai project`"), "{message}");
    assert!(message.contains("next-flow"), "{message}");
    assert!(
        !message.contains("the project profile cannot be read"),
        "{message}"
    );

    // The refusal wrote nothing: the card stays taken, at the generation it was taken at.
    let show = result(&run(&home, &project, &["card", "show", "C-1"]));
    assert_eq!(show["state"], json!("active"), "{show}");
    assert_eq!(show["reservation"]["generation"], json!(1), "{show}");
    assert_eq!(show["reservation"]["holder"], json!(SESSION_ID), "{show}");
}
