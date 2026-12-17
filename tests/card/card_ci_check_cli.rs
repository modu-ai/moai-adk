//! `moai card ci-check` (SPEC-20261210-card-check-actions): the guard clauses of the lane's
//! Actions card check, the local-setting refusal, the branch-name rule and the local fallback.
//!
//! Every command runs against a temporary HOME and a temporary git repository; the real home
//! folder, the real session registry and the network are never read or written. The Actions
//! wait and the receipt of a real run are pinned by the unit tests of `src/card/ci_check.rs`
//! (an injected transport, an injected clock and a stand-in `gh`); this module pins what the
//! wired command refuses and how its fallback runs the local check.
#![cfg(unix)]

// check-affected: when-changed src/card/ci_check.rs
use crate::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const WORKFLOW_FILE: &str = ".github/workflows/candidate.yml";

/// A well-formed host session id for number `n`.
fn sid(n: u64) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

/// The project profile: the work-flow settings a lane has, with `card_check` only when the
/// caller names one.
fn profile(card_check: Option<&str>) -> Vec<u8> {
    let setting = card_check
        .map(|v| format!(", \"card_check\": \"{v}\""))
        .unwrap_or_default();
    format!(
        "{{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
         \"tools\": [\"rust\"], \"development_methods\": [\"tdd\"], \"hosts\": [\"claude\"], \
         \"work_flow\": {{\"flow\": \"next-flow\", \"integration_branch\": \"main\"{setting}}}}}"
    )
    .into_bytes()
}

struct World {
    home: TempHome,
    project: PathBuf,
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    git_in(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "a\n").unwrap();
    git_in(&project, &["add", "-A"]);
    git_in(&project, &["commit", "-q", "-m", "first"]);
    let w = World { home, project };
    w.set_profile(None);
    w
}

fn git_out(dir: &std::path::Path, args: &[&str]) -> String {
    let out = common::git::command()
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {:?}", out.stderr);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

impl World {
    fn set_profile(&self, card_check: Option<&str>) {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, profile(card_check)).unwrap();
    }

    fn run(&self, session: Option<&str>, extra: &[(&str, &str)], args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project);
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        for (name, value) in extra {
            cmd.env(name, value);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(session, &[], &all)
    }

    /// A session-registry entry of `session`, as `session-register --mode` writes it.
    fn lane(&self, name: &str, session: &str, mode: &str) {
        let out = self.run(
            Some(session),
            &[],
            &[
                "session-register",
                self.project.to_str().unwrap(),
                "--name",
                name,
                "--mode",
                mode,
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    /// `moai card take C-1` as `session`, in this fixture worktree: the card is readied first,
    /// because `take` accepts a `ready` card only.
    fn take(&self, session: &str) {
        let out = self.card(Some(session), &["ready", "C-1"]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let out = self.card(
            Some(session),
            &[
                "take",
                "C-1",
                "--scope",
                "a.txt",
                "--worktree",
                self.project.to_str().unwrap(),
                "--branch",
                "ci-check-fixture",
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    /// `moai card ci-check C-1 --generation <g>` as `session`, with `extra` env and `args` more.
    fn ci_check(
        &self,
        session: Option<&str>,
        generation: &str,
        extra: &[(&str, &str)],
        args: &[&str],
    ) -> Output {
        let mut all = vec!["card", "ci-check", "C-1", "--generation", generation];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        self.run(session, extra, &all)
    }

    fn head(&self) -> String {
        git_out(&self.project, &["rev-parse", "HEAD"])
    }
}

fn text(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(out)))
}

fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["operation"], json!("card"), "{v}");
    v["result"].clone()
}

fn refusal(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(1), "{}", text(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"].as_str().unwrap().to_string()
}

/// A fake local check for the fallback seam: records its arguments and the session variable it
/// saw, then writes the summary line the verdict names.
fn seam_script(dir: &std::path::Path) -> PathBuf {
    let script = dir.join("fake-check.sh");
    fs::write(
        &script,
        "#!/bin/sh\n\
         {\n\
         printf '%s|%s|%s|%s\\n' \"$1\" \"$2\" \"$3\" \"$4\"\n\
         if [ -n \"$CLAUDE_CODE_SESSION_ID\" ]; then echo session-set; else echo session-unset; fi\n\
         } > \"$MOAI_CI_SEAM_LOG\"\n\
         mkdir -p \"$4\"\n\
         printf 'check-affected base=%.12s head=%.12s targets=1 scans=none selection=card test=0 result=%s\\n' \\\n\
         \"$2\" \"$3\" \"$MOAI_CI_SEAM_VERDICT\" > \"$4/summary.txt\"\n\
         exit 0\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    script
}

#[test]
fn a_session_that_is_not_a_lane_is_refused() {
    let w = world();
    // No host variable carries a session id: the refusal names the rule and the variables.
    let out = w.ci_check(None, "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("no host session id"), "{message}");
    assert!(message.contains("lane"), "{message}");
    assert!(message.contains("CLAUDE_CODE_SESSION_ID"), "{message}");

    // A session id the registry holds no live `agent` entry for: the same rule, its own words.
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("no live `agent` entry"), "{message}");
    assert!(message.contains("D-6"), "{message}");

    // A leader entry is refused like no entry: only `agent` is a lane (D-6).
    w.lane("leader-x", &sid(2), "leader");
    let before = w.home.snapshot();
    let out = w.ci_check(Some(&sid(2)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("registered as `leader`"), "{message}");
    assert_eq!(w.home.snapshot(), before, "nothing was written");
}

#[test]
fn a_card_not_held_by_this_session_at_the_generation_is_refused() {
    let w = world();
    // The card exists but nobody holds it: the fence answers, whatever the generation.
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "checked on Actions", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("not held by this session"), "{message}");
    assert!(message.contains("has no reservation"), "{message}");

    // Another generation was never issued.
    w.take(&sid(1));
    let out = w.ci_check(Some(&sid(1)), "2", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("not held by this session"), "{message}");
    assert!(message.contains("never issued"), "{message}");

    // Another lane session holds nothing: the holder is the session's own id.
    w.lane("agent-b", &sid(3), "agent");
    let out = w.ci_check(Some(&sid(3)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(message.contains("not held by this session"), "{message}");

    // A `#number` name is refused before the ledger is read.
    let mut numbered = vec!["card", "ci-check", "#1", "--generation", "1"];
    numbered.extend_from_slice(&["--project", w.project.to_str().unwrap()]);
    let out = w.run(Some(&sid(1)), &[], &numbered);
    let message = refusal(&out);
    assert!(
        message.contains("name the card by its C-number"),
        "{message}"
    );
}

#[test]
fn a_project_whose_card_check_is_not_actions_refuses_the_command() {
    let w = world();
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "checked on Actions", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    w.take(&sid(1));
    // The key is absent: the default is the local check (REQ-7), and the refusal names the
    // local evidence.
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(
        message.contains("runs locally per the project setting"),
        "{message}"
    );
    assert!(message.contains("moai check affected --card"), "{message}");
    assert!(message.contains("REQ-7"), "{message}");

    // The key set to `local` is the same refusal (D-5).
    w.set_profile(Some("local"));
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(
        message.contains("runs locally per the project setting"),
        "{message}"
    );
}

/// The fallback (REQ-5): the workflow file is not in the pushed tree, so the command says so and
/// runs the local check through the seam — its receipt lands in the worktree in the local shape,
/// with no runner word, and a PASS answers while a FAIL is the command's failure.
#[test]
fn without_the_workflow_file_the_command_falls_back_to_the_local_check() {
    let w = world();
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "checked on Actions", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    w.take(&sid(1));
    // The setting is only turned on after the take, so the fixture's profile stays one the
    // ledger commands read too.
    w.set_profile(Some("actions"));
    let seam = seam_script(w.home.path());
    let log = w.home.path().join("seam-log.txt");
    let head = w.head();
    let base = head.clone();

    // PASS: exit 0, the answer names the fallback and the local receipt, the seam ran in the
    // worktree with the range and the receipt folder, and the session id was unset for it.
    let out = w.ci_check(
        Some(&sid(1)),
        "1",
        &[
            ("MOAI_TEST_CI_CHECK", seam.to_str().unwrap()),
            ("MOAI_CI_SEAM_LOG", log.to_str().unwrap()),
            ("MOAI_CI_SEAM_VERDICT", "PASS"),
        ],
        &["--base", &base],
    );
    let r = result(&out);
    assert_eq!(r["action"], json!("ci-check"), "{r}");
    assert_eq!(r["outcome"], json!("fallback"), "{r}");
    assert_eq!(r["runner"], json!("local"), "{r}");
    assert_eq!(r["pushed"], json!(false), "{r}");
    assert!(
        r["fallback_reason"]
            .as_str()
            .unwrap()
            .contains(WORKFLOW_FILE),
        "{r}"
    );
    let receipt = w
        .project
        .join(format!("target/check-affected-{}", &head[..12]))
        .join("summary.txt");
    let line = fs::read_to_string(&receipt).unwrap();
    assert!(line.ends_with("result=PASS\n"), "{line}");
    assert!(
        !line.contains("runner="),
        "the local receipt names no runner: {line}"
    );
    assert_eq!(r["receipt"], json!(receipt.to_string_lossy()), "{r}");
    let seam_seen = fs::read_to_string(&log).unwrap();
    let mut lines = seam_seen.lines();
    assert_eq!(
        lines.next().unwrap(),
        format!("{}|{base}|{head}|{}", w.project.display(), {
            w.project
                .join(format!("target/check-affected-{}", &head[..12]))
                .display()
        }),
        "{seam_seen}"
    );
    assert_eq!(lines.next().unwrap(), "session-unset", "{seam_seen}");

    // FAIL: the receipt keeps the verdict, the command exits non-zero and quotes the line.
    let out = w.ci_check(
        Some(&sid(1)),
        "1",
        &[
            ("MOAI_TEST_CI_CHECK", seam.to_str().unwrap()),
            ("MOAI_CI_SEAM_LOG", log.to_str().unwrap()),
            ("MOAI_CI_SEAM_VERDICT", "FAIL"),
        ],
        &["--base", &base],
    );
    let message = refusal(&out);
    assert!(message.contains("does not say PASS"), "{message}");
    assert!(message.contains("result=FAIL"), "{message}");
    let line = fs::read_to_string(&receipt).unwrap();
    assert!(line.ends_with("result=FAIL\n"), "{line}");
}

/// A lane worktree has no generation marker (git ignores it) but holds the tracked profile of an
/// earlier generation, so the state folder resolves to the earlier folder. The setting is still
/// read from the tracked profile of the current folder: the command is not refused for the
/// earlier profile that carries none. The fixture builds the earlier layout on purpose.
#[test]
fn a_worktree_without_the_marker_reads_card_check_from_the_tracked_moai_profile() {
    let w = world();
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "checked on Actions", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    w.take(&sid(1));
    // The earlier folder holds a profile without the setting; the tracked one has it.
    let earlier = w.project.join(moai_cli::state_root::EARLIER_PROJECT_DIR);
    fs::create_dir_all(&earlier).unwrap();
    fs::write(earlier.join("project.yaml"), profile(None)).unwrap();
    let tracked = w.project.join(moai_cli::state_root::MOAI_DIR);
    fs::create_dir_all(&tracked).unwrap();
    fs::write(tracked.join("project.yaml"), profile(Some("actions"))).unwrap();
    let seam = seam_script(w.home.path());
    let log = w.home.path().join("seam-log.txt");
    let head = w.head();

    let out = w.ci_check(
        Some(&sid(1)),
        "1",
        &[
            ("MOAI_TEST_CI_CHECK", seam.to_str().unwrap()),
            ("MOAI_CI_SEAM_LOG", log.to_str().unwrap()),
            ("MOAI_CI_SEAM_VERDICT", "PASS"),
        ],
        &["--base", &head],
    );
    let r = result(&out);
    assert_eq!(r["action"], json!("ci-check"), "{r}");
    assert_eq!(r["outcome"], json!("fallback"), "{r}");

    // The other way round, the tracked profile says `local`: the earlier folder's silence does
    // not turn the setting on, and the refusal names the local evidence.
    fs::write(tracked.join("project.yaml"), profile(Some("local"))).unwrap();
    let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
    let message = refusal(&out);
    assert!(
        message.contains("runs locally per the project setting"),
        "{message}"
    );
}

/// The branch-name rule (D-1, D-3) the command pushes under: the range is read from the name,
/// and a name the remote already holds is waited for, never pushed again.
#[test]
fn the_branch_name_carries_the_range_and_a_held_name_is_not_pushed_again() {
    let head = "0123456789abcdef0123456789abcdef01234567";
    let base = "fedcba0987654321fedcba0987654321fedcba09";
    let name = moai_cli::card::ci_check::branch_name("C-960", head, base);
    assert_eq!(name, "candidate/C-960-0123456789ab-from-fedcba098765");
    // D-3: the exact name on the remote means "wait for that run".
    let listing = format!("ffffffffffffffffffffffffffffffffffffffff\trefs/heads/{name}\n");
    assert!(moai_cli::card::ci_check::branch_on_remote(&listing, &name));
    assert!(!moai_cli::card::ci_check::branch_on_remote("", &name));
    // The runner word of the Actions receipt (D-2) stands before the result word.
    let line = "check-affected base=fedcba098765 head=0123456789ab targets=1 test=0 result=PASS";
    let got =
        moai_cli::card::ci_check::insert_runner_word(line, moai_cli::card::ci_check::RUNNER_WORD)
            .unwrap();
    assert!(got.ends_with(" runner=actions-linux result=PASS"), "{got}");
}

#[test]
fn the_usage_errors_are_refused_before_anything_is_read() {
    let home = TempHome::new();
    let project = home.project("demo").to_str().unwrap().to_string();
    let run = |extra: &[&str]| {
        let mut args = vec!["card", "ci-check", "C-1", "--generation", "1"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--project", project.as_str()]);
        home.command(&args).output().unwrap()
    };
    // A timeout outside 1..=120 minutes is a usage error (exit 2), before the ledger is read.
    for bad in [
        vec!["--timeout", "0"],
        vec!["--timeout", "121"],
        vec!["--timeout", "x"],
        vec!["--timeout", "30m"],
    ] {
        let out = run(&bad);
        assert_eq!(out.status.code(), Some(2), "{bad:?}: {}", text(&out));
        assert_eq!(envelope(&out)["error"]["kind"], json!("usage"), "{bad:?}");
    }
    // The last value that passes gets past the command line and is refused with exit 1 (no
    // ledger in this bare HOME).
    for edge in [vec!["--timeout", "1"], vec!["--timeout", "120"]] {
        let out = run(&edge);
        assert_eq!(out.status.code(), Some(1), "{edge:?}: {}", text(&out));
        let message = envelope(&out)["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(message.contains("card ci-check refused"), "{message}");
    }
    // `--generation` is required, and the help names what the command is for.
    let out = home
        .command(&["card", "ci-check", "C-1", "--project", &project])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    let help = home
        .command(&["card", "ci-check", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success());
    let head = String::from_utf8_lossy(&help.stdout).into_owned();
    let first = head.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    assert!(first.starts_with("Pushes and waits."), "{first}");
}

// --- `--os`: the card check on Windows and macOS (SPEC-20261211-candidate-os-check) -----------

use moai_cli::card::ci_check_os::{self as os_check, OsKind, Verdict};

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The test log `check affected` writes: one `== group <name>` block per group that ran, each
/// with the failing ids given for it and the summary line nextest prints at its end. A group
/// left out of `groups` did not run, as after a group that failed.
fn group_log(groups: &[(&str, &[&str])]) -> String {
    let mut out = String::new();
    for (name, failing) in groups {
        out.push_str(&format!(
            "== group {name}: cargo nextest run --profile {name}\n"
        ));
        out.push_str("        PASS [   0.010s] ( 1/9) moai-cli::bin/moai ok_one\n");
        for id in *failing {
            out.push_str(&format!("        FAIL [   0.040s] ( 2/9) {id}\n"));
        }
        out.push_str("------------\n");
        if failing.is_empty() {
            out.push_str("     Summary [   1.000s] 1 test run: 1 passed, 0 skipped\n");
        } else {
            out.push_str(&format!(
                "     Summary [   1.000s] {} tests run: 1 passed, {} failed, 0 skipped\n",
                failing.len() + 1,
                failing.len()
            ));
        }
    }
    out
}

const FAILS_A: &str = "moai-cli::test/card worktree_paths";
const FAILS_B: &str = "moai-cli::test/card line_endings";

fn read(log: &str) -> os_check::SideRead {
    os_check::read_groups(log).expect("the log is read")
}

/// One group of a nextest run: a retry line, two failures, a passing test and the recap the
/// runner prints at the end, then the summary line. The retry-passed test prints in the shape
/// real nextest 0.9.152 prints with retries (measured, src/check_flaky.rs `REAL`): every attempt
/// as `TRY n`, the pass as `TRY n PASS`, the recap as a `FLAKY n/m` line, the summary counting
/// the flaky test inside `passed`. A plain `PASS [` line for that test would leave its
/// `TRY n FAIL` counted and break the summary cross-check.
const NEXTEST_LOG: &str = "\
== group fast: cargo nextest run
        PASS [   0.010s] ( 1/6) moai-cli::bin/moai ok_one
        TRY 1 FAIL [   0.020s] ( 2/6) moai-cli::bin/moai flaky_then_ok
        TRY 2 PASS [   0.030s] ( 2/6) moai-cli::bin/moai flaky_then_ok
        FAIL [   0.040s] ( 3/6) moai-cli::test/card worktree_paths
        FAIL [   0.050s] ( 4/6) moai-cli::test/card line_endings
        PASS [   0.060s] ( 5/6) moai-cli::test/card ok_two
------------
     Summary [   1.000s] 5 tests run: 3 passed (1 flaky), 2 failed, 0 skipped
        FLAKY 2/2 [   0.030s] ( 2/6) moai-cli::bin/moai flaky_then_ok
        FAIL [   0.040s] ( 3/6) moai-cli::test/card worktree_paths
        FAIL [   0.050s] ( 4/6) moai-cli::test/card line_endings
";

#[test]
fn ci_check_os_failing_ids_reads_the_final_failures_once_and_ignores_retries() {
    let got = os_check::failing_ids(NEXTEST_LOG).expect("a finished log is read");
    assert_eq!(
        got,
        ids(&[
            "moai-cli::test/card worktree_paths",
            "moai-cli::test/card line_endings"
        ]),
        "a retry line is no final failure and the recap does not count twice"
    );
    // Colour sequences do not hide a status line.
    let tinted = NEXTEST_LOG.replacen(
        "FAIL [   0.040s]",
        "\u{1b}[1;31mFAIL\u{1b}[0m [   0.040s]",
        1,
    );
    assert_eq!(
        os_check::failing_ids(&tinted).map(|v| v.len()),
        Some(2),
        "a coloured status word is read"
    );
    // A clean run is an empty list and not an unread one.
    let clean = "PASS [ 0.1s] ( 1/1) bin t\n Summary [ 0.2s] 1 test run: 1 passed, 0 skipped\n";
    assert_eq!(os_check::failing_ids(clean), Some(Vec::new()));
}

#[test]
fn ci_check_os_failing_ids_refuses_a_log_it_cannot_cross_check() {
    // The run stopped inside its test step: no summary, so no list (never an empty one).
    let unfinished = "FAIL [ 0.1s] ( 1/3) bin one\nPASS [ 0.1s] ( 2/3) bin two\n";
    assert_eq!(os_check::failing_ids(unfinished), None);
    // The summary says three failed but two ids were read.
    let short = NEXTEST_LOG.replace("2 failed", "3 failed");
    assert_eq!(os_check::failing_ids(&short), None);
    // Two groups: the summaries add up, and a timeout the summary counts apart is read too.
    let groups = format!(
        "{NEXTEST_LOG}== group slow: cargo nextest run\n        TIMEOUT [ 60.0s] ( 1/1) moai-cli::test/slow stuck\n     Summary [ 60.0s] 1 test run: 0 passed, 0 failed, 1 timed out, 0 skipped\n"
    );
    assert_eq!(
        os_check::failing_ids(&groups).map(|v| v.len()),
        Some(3),
        "two failures of the first group and one timeout of the second"
    );
}

#[test]
fn ci_check_os_compare_keeps_new_and_known_apart() {
    let head = ids(&["a one", "b two", "c three"]);
    let base = ids(&["b two", "d four"]);
    let (new, known) = os_check::compare(&head, &base);
    assert_eq!(new, ids(&["a one", "c three"]), "fails at the head only");
    assert_eq!(known, ids(&["b two"]), "fails on both sides");
    // A test that fails only at the base is neither new nor known.
    assert!(!new.contains(&"d four".to_string()) && !known.contains(&"d four".to_string()));
    // Nothing fails at the head.
    let (new, known) = os_check::compare(&[], &base);
    assert!(new.is_empty() && known.is_empty());
}

#[test]
fn ci_check_os_judge_passes_known_failures_and_fails_new_ones() {
    let known_only = os_check::judge(
        OsKind::Windows,
        Ok(ids(&["a one"])),
        Ok(ids(&["a one", "b two"])),
    );
    assert_eq!(known_only.verdict, Verdict::Pass, "{known_only:?}");
    assert_eq!(known_only.known, ids(&["a one"]));
    let fresh = os_check::judge(
        OsKind::Macos,
        Ok(ids(&["a one", "z new"])),
        Ok(ids(&["a one"])),
    );
    assert_eq!(fresh.verdict, Verdict::Fail, "{fresh:?}");
    assert_eq!(fresh.new, ids(&["z new"]));
    // A test that does not exist at the base is new: it cannot fail there.
    let added = os_check::judge(OsKind::Macos, Ok(ids(&["added test"])), Ok(Vec::new()));
    assert_eq!(added.new, ids(&["added test"]));
}

#[test]
fn ci_check_os_a_side_not_read_is_unknown_and_never_pass() {
    for (head, base, who) in [
        (Err("no log".to_string()), Ok(Vec::new()), "head side"),
        (Ok(Vec::new()), Err("not finished".to_string()), "base side"),
    ] {
        let r = os_check::judge(OsKind::Windows, head, base);
        assert_eq!(r.verdict, Verdict::Unknown, "{r:?}");
        assert!(r.reason.as_deref().unwrap().contains(who), "{r:?}");
        assert!(r.new.is_empty() && r.known.is_empty(), "{r:?}");
        let text = os_check::result_text(&r);
        assert!(
            text.starts_with("runner=actions-windows new=0 known=0 result=UNKNOWN\n"),
            "{text}"
        );
        assert!(text.contains("# reason: "), "{text}");
    }
}

#[test]
fn ci_check_os_result_text_carries_the_line_and_the_new_ids() {
    let r = os_check::judge(
        OsKind::Macos,
        Ok(ids(&["a one", "b two"])),
        Ok(ids(&["b two"])),
    );
    assert_eq!(
        os_check::result_text(&r),
        "runner=actions-macos new=1 known=1 result=FAIL\na one\n"
    );
    assert_eq!(OsKind::Macos.file_name(), "os-macos.txt");
    assert_eq!(OsKind::Windows.file_name(), "os-windows.txt");
}

#[test]
fn ci_check_os_collect_reads_the_two_artifact_folders_of_each_os() {
    let dir = tempfile::TempDir::new().unwrap();
    let put = |artifact: &str, log: &str| {
        let folder = dir
            .path()
            .join(artifact)
            .join("check-affected-0123456789ab");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("07-test.log"), log).unwrap();
    };
    const WORKTREE: &str = "moai-cli::test/card worktree_paths";
    const ENDINGS: &str = "moai-cli::test/card line_endings";
    put(
        "os-windows-head",
        &group_log(&[("scan", &[]), ("fast", &[WORKTREE, ENDINGS]), ("slow", &[])]),
    );
    put(
        "os-windows-base",
        &group_log(&[("scan", &[]), ("fast", &[WORKTREE]), ("slow", &[])]),
    );
    // macOS: the base side was never uploaded, so the result is unknown and not a pass.
    put(
        "os-macos-head",
        &group_log(&[("scan", &[]), ("fast", &[]), ("slow", &[])]),
    );
    let windows = os_check::collect(dir.path(), OsKind::Windows);
    assert_eq!(windows.verdict, Verdict::Fail, "{windows:?}");
    assert_eq!(windows.new, ids(&["moai-cli::test/card line_endings"]));
    assert_eq!(windows.known, ids(&["moai-cli::test/card worktree_paths"]));
    let macos = os_check::collect(dir.path(), OsKind::Macos);
    assert_eq!(macos.verdict, Verdict::Unknown, "{macos:?}");
    assert!(
        macos.reason.as_deref().unwrap().contains("base side"),
        "{macos:?}"
    );
    // A test log that is a link is never read.
    #[cfg(unix)]
    {
        let linked = dir.path().join("os-macos-base").join("x");
        fs::create_dir_all(&linked).unwrap();
        let real = dir.path().join("elsewhere.log");
        fs::write(&real, "Summary [ 0.2s] 1 test run: 1 passed, 0 skipped\n").unwrap();
        std::os::unix::fs::symlink(&real, linked.join("07-test.log")).unwrap();
        let again = os_check::collect(dir.path(), OsKind::Macos);
        assert_eq!(again.verdict, Verdict::Unknown, "{again:?}");
    }
}

#[test]
fn ci_check_os_read_groups_names_the_groups_that_did_not_run() {
    // `check affected` starts no group after a failed one: scan passed, fast failed, slow never ran.
    let stopped = read(&group_log(&[("scan", &[]), ("fast", &[FAILS_A])]));
    assert!(stopped.finished("scan") && stopped.finished("fast"));
    assert!(!stopped.finished("slow"));
    assert_eq!(stopped.not_finished(), vec!["slow"]);
    assert_eq!(stopped.ids_of(&["fast"]), ids(&[FAILS_A]));
    assert!(stopped.ids_of(&["scan", "slow"]).is_empty());
    // A last group that was cut before its summary has not run to its end.
    let cut = format!(
        "{}== group slow: cargo nextest run\n        FAIL [ 1.0s] ( 1/2) bin partial\n",
        group_log(&[("scan", &[]), ("fast", &[])])
    );
    assert_eq!(read(&cut).not_finished(), vec!["slow"]);
    // A group with no summary that another group follows exited 0 (nothing to run in it).
    let quiet = format!(
        "== group scan: cargo nextest run\nwarning: no tests to run\n{}",
        group_log(&[("fast", &[]), ("slow", &[])])
    );
    assert!(read(&quiet).not_finished().is_empty(), "{quiet}");
    // A log with no group header proves no group: every group counts as not run.
    let bare =
        read("PASS [ 0.1s] ( 1/1) bin t\n Summary [ 0.2s] 1 test run: 1 passed, 0 skipped\n");
    assert_eq!(bare.not_finished(), vec!["scan", "fast", "slow"]);
    // A finished group whose summary counts more failures than its ids is not read.
    let short = group_log(&[("scan", &[]), ("fast", &[FAILS_A])]).replace("1 failed", "2 failed");
    assert!(os_check::read_groups(&short).is_none());
}

#[test]
fn ci_check_os_two_runs_stopped_in_the_same_group_are_unknown_and_never_pass() {
    // Both sides fail the same tests in fast, so neither started slow: nothing says what slow
    // holds, and a pass for it would hide a new failure there.
    let stopped = read(&group_log(&[("scan", &[]), ("fast", &[FAILS_A, FAILS_B])]));
    let r = os_check::judge_groups(OsKind::Windows, Ok(stopped.clone()), Ok(stopped));
    assert_eq!(r.verdict, Verdict::Unknown, "{r:?}");
    let why = r.reason.as_deref().expect("a reason");
    assert!(
        why.contains("head side") && why.contains("base side") && why.contains("slow"),
        "{why}"
    );
    assert!(why.contains("scan+fast"), "{why}");
    assert!(r.new.is_empty() && r.known.is_empty(), "{r:?}");
    assert!(os_check::result_text(&r).contains("result=UNKNOWN"));
}

#[test]
fn ci_check_os_a_group_run_on_both_sides_decides_fail_and_pass() {
    let all = |fast: &[&str], slow: &[&str]| {
        read(&group_log(&[("scan", &[]), ("fast", fast), ("slow", slow)]))
    };
    // Every group ran on both sides: known failures pass, a new one fails.
    let known = os_check::judge_groups(
        OsKind::Windows,
        Ok(all(&[FAILS_A], &[])),
        Ok(all(&[FAILS_A], &[])),
    );
    assert_eq!(known.verdict, Verdict::Pass, "{known:?}");
    assert_eq!(known.known, ids(&[FAILS_A]));
    let fresh = os_check::judge_groups(
        OsKind::Windows,
        Ok(all(&[FAILS_A], &[FAILS_B])),
        Ok(all(&[FAILS_A], &[])),
    );
    assert_eq!(fresh.verdict, Verdict::Fail, "{fresh:?}");
    assert_eq!(fresh.new, ids(&[FAILS_B]));
    // The base stopped in fast: a new failure in fast is a failure however the rest went, one in
    // slow cannot be told from a known one because the base never ran slow.
    let base_stopped = read(&group_log(&[("scan", &[]), ("fast", &[FAILS_A])]));
    let in_fast = os_check::judge_groups(
        OsKind::Macos,
        Ok(all(&[FAILS_A, FAILS_B], &[])),
        Ok(base_stopped.clone()),
    );
    assert_eq!(in_fast.verdict, Verdict::Fail, "{in_fast:?}");
    assert_eq!(in_fast.new, ids(&[FAILS_B]));
    let in_slow = os_check::judge_groups(
        OsKind::Macos,
        Ok(all(&[FAILS_A], &[FAILS_B])),
        Ok(base_stopped),
    );
    assert_eq!(in_slow.verdict, Verdict::Unknown, "{in_slow:?}");
    let why = in_slow.reason.as_deref().expect("a reason");
    assert!(why.contains("base side") && why.contains("slow"), "{why}");
    assert!(!why.contains("head side"), "{why}");
}

#[test]
fn ci_check_os_names_and_the_option_parser() {
    let head = "0123456789abcdef0123456789abcdef01234567";
    let base = "fedcba0987654321fedcba0987654321fedcba09";
    assert_eq!(
        os_check::os_branch_name("C-988", head, base),
        "candidate/os-C-988-0123456789ab-from-fedcba098765"
    );
    assert!(os_check::os_branch_name("C-988", head, base).starts_with(os_check::OS_BRANCH_PREFIX));
    assert_eq!(os_check::os_arg("win").unwrap().0, vec![OsKind::Windows]);
    assert_eq!(os_check::os_arg("mac").unwrap().0, vec![OsKind::Macos]);
    assert_eq!(
        os_check::os_arg("all").unwrap().0,
        vec![OsKind::Windows, OsKind::Macos]
    );
    for bad in ["", "linux", "windows", "WIN", "all,win"] {
        assert!(os_check::os_arg(bad).is_err(), "{bad:?}");
    }
}

/// A lane that holds C-1 with `card_check: actions`, one commit in the project and, when
/// `workflow` is set, the OS workflow file committed.
fn os_world(workflow: bool) -> World {
    let w = world();
    w.lane("agent-a", &sid(1), "agent");
    let out = w.card(
        Some(&sid(1)),
        &["add", "--title", "checked on Windows", "--ac", "fixture"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    w.take(&sid(1));
    w.set_profile(Some("actions"));
    if workflow {
        let file = w.project.join(".github/workflows/candidate-os.yml");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "name: candidate os card check\n").unwrap();
        git_in(&w.project, &["add", ".github/workflows/candidate-os.yml"]);
        git_in(&w.project, &["commit", "-q", "-m", "add the os workflow"]);
    }
    w
}

#[test]
fn an_os_check_without_the_workflow_file_writes_unknown_results_and_pushes_nothing() {
    let w = os_world(false);
    let head = w.head();
    let out = w.ci_check(Some(&sid(1)), "1", &[], &["--os", "all", "--base", &head]);
    let r = result(&out);
    assert_eq!(r["os"], json!(true), "{r}");
    assert_eq!(r["pushed"], json!(false), "{r}");
    let results = r["results"].as_array().unwrap();
    assert_eq!(results.len(), 2, "{r}");
    for (entry, os) in results.iter().zip(["windows", "macos"]) {
        assert_eq!(entry["os"], json!(os), "{r}");
        assert_eq!(entry["result"], json!("UNKNOWN"), "never a pass: {r}");
        assert!(
            entry["reason"]
                .as_str()
                .unwrap()
                .contains("candidate-os.yml"),
            "{r}"
        );
        let file = w
            .project
            .join(format!("target/check-affected-{}/os-{os}.txt", &head[..12]));
        let text = fs::read_to_string(&file).unwrap();
        assert!(
            text.starts_with(&format!(
                "runner=actions-{os} new=0 known=0 result=UNKNOWN\n"
            )),
            "{text}"
        );
    }
    // The local receipt flow is untouched: no summary.txt was written.
    assert!(
        !w.project
            .join(format!("target/check-affected-{}/summary.txt", &head[..12]))
            .exists(),
        "an OS result is no gate receipt"
    );
}

#[test]
fn an_os_check_pushes_its_own_name_and_deletes_it_when_no_run_can_be_read() {
    let w = os_world(true);
    let head = w.head();
    // A local bare repository stands in for the remote; its receive hook records every update.
    let remote = w.home.path().join("remote.git");
    let init = common::git::command()
        .args(["init", "--bare", "-q"])
        .arg(&remote)
        .output()
        .unwrap();
    assert!(init.status.success(), "{init:?}");
    let log = w.home.path().join("receive.log");
    let hook = remote.join("hooks/pre-receive");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, format!("#!/bin/sh\ncat >> '{}'\n", log.display())).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    git_in(
        &w.project,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    let out = w.ci_check(Some(&sid(1)), "1", &[], &["--os", "win", "--base", &head]);
    let r = result(&out);
    let branch = format!("candidate/os-C-1-{}-from-{}", &head[..12], &head[..12]);
    assert_eq!(r["branch"], json!(branch), "{r}");
    assert_eq!(r["pushed"], json!(true), "{r}");
    assert_eq!(r["branch_deleted"], json!(true), "{r}");
    // origin is no GitHub remote, so no run can be read: the result is unknown.
    assert_eq!(r["results"][0]["result"], json!("UNKNOWN"), "{r}");
    let received = fs::read_to_string(&log).unwrap();
    let ref_name = format!("refs/heads/{branch}");
    let lines: Vec<&str> = received
        .lines()
        .filter(|l| l.ends_with(&ref_name))
        .collect();
    assert_eq!(lines.len(), 2, "one push and one delete: {received}");
    assert!(lines[0].contains(&head), "{received}");
    assert!(
        lines[1].contains(&format!(" {} ", "0".repeat(40))),
        "the second update deletes the ref: {received}"
    );
    let remaining = git_out(&remote, &["branch", "--list", "candidate/*"]);
    assert_eq!(remaining, "", "the pushed branch is gone");
    let file = w.project.join(format!(
        "target/check-affected-{}/os-windows.txt",
        &head[..12]
    ));
    assert!(fs::read_to_string(&file)
        .unwrap()
        .starts_with("runner=actions-windows new=0 known=0 result=UNKNOWN\n"));
    assert!(!w
        .project
        .join(format!(
            "target/check-affected-{}/os-macos.txt",
            &head[..12]
        ))
        .exists());
}

/// The OS check is evidence only (decision 242): it runs with `work_flow.card_check` absent or
/// `local`, while the Linux card check without `--os` keeps refusing under the same settings.
#[test]
fn an_os_check_runs_whatever_the_card_check_setting_is() {
    let w = os_world(false);
    let head = w.head();
    for setting in [None, Some("local")] {
        w.set_profile(setting);
        for os in ["win", "mac", "all"] {
            let out = w.ci_check(Some(&sid(1)), "1", &[], &["--os", os, "--base", &head]);
            assert_eq!(
                out.status.code(),
                Some(0),
                "{setting:?} {os}: {}",
                text(&out)
            );
            let r = result(&out);
            assert_eq!(r["os"], json!(true), "{setting:?} {os}: {r}");
            assert_eq!(r["pushed"], json!(false), "{setting:?} {os}: {r}");
        }
        // The same settings still refuse the card check that writes the gate receipt.
        let out = w.ci_check(Some(&sid(1)), "1", &[], &[]);
        let message = refusal(&out);
        assert!(
            message.contains("runs locally per the project setting"),
            "{setting:?}: {message}"
        );
    }
}

#[test]
fn an_os_option_value_outside_win_mac_all_is_a_usage_error() {
    let w = os_world(false);
    for bad in ["linux", "windows", "all,mac"] {
        let out = w.ci_check(Some(&sid(1)), "1", &[], &["--os", bad]);
        assert_eq!(out.status.code(), Some(2), "{bad}: {}", text(&out));
    }
}

// --- C-1016: the OS check on a runner (heavy slot and the base side's range) ---------------

/// A CI runner is told by `GITHUB_ACTIONS=true` alone: another value, another variable or none
/// is no runner, so a lane's own Windows machine is still refused where there is no flock.
#[test]
fn only_github_actions_true_names_a_ci_runner() {
    use moai_cli::heavy_slot::ci_runner_in;
    let with = |value: Option<&'static str>| {
        ci_runner_in(|key| {
            (key == "GITHUB_ACTIONS")
                .then(|| value.map(str::to_string))
                .flatten()
        })
    };
    assert!(with(Some("true")));
    assert!(!with(Some("false")));
    assert!(!with(Some("")));
    assert!(!with(None));
    assert!(!ci_runner_in(
        |key| (key == "CI").then(|| "true".to_string())
    ));
}

/// The base side of `candidate-os.yml`: the base TREE on a commit whose parent is the head. The
/// range `<head>..<it>` changes the paths `<base>..<head>` changes, and the checkout is that
/// commit, clean, so `check affected` accepts it (it refuses a checkout that is not the range's
/// end, which is what ended every base job). The same commands as the workflow's step.
#[test]
fn the_base_side_commit_has_the_base_tree_and_the_paths_of_the_range() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git_in(p, &["init", "-q"]);
    for name in ["kept.txt", "changed.txt", "removed.txt"] {
        fs::write(p.join(name), "one\n").unwrap();
    }
    git_in(p, &["add", "kept.txt", "changed.txt", "removed.txt"]);
    git_in(p, &["commit", "-q", "-m", "base"]);
    let base = git_out(p, &["rev-parse", "HEAD"]).trim().to_string();
    fs::write(p.join("changed.txt"), "two\n").unwrap();
    fs::write(p.join("added.txt"), "two\n").unwrap();
    git_in(p, &["rm", "-q", "removed.txt"]);
    git_in(p, &["add", "changed.txt", "added.txt"]);
    git_in(p, &["commit", "-q", "-m", "head"]);
    let head = git_out(p, &["rev-parse", "HEAD"]).trim().to_string();

    git_in(p, &["checkout", "-q", "--detach", &base]);
    let tree = format!("{base}^{{tree}}");
    let end = git_out(
        p,
        &[
            "commit-tree",
            "-p",
            &head,
            "-m",
            "base tree on the head",
            &tree,
        ],
    )
    .trim()
    .to_string();
    git_in(p, &["reset", "-q", "--soft", &end]);

    assert_eq!(git_out(p, &["rev-parse", "HEAD"]).trim(), end);
    assert_eq!(
        git_out(p, &["status", "--porcelain", "--untracked-files=no"]).trim(),
        "",
        "the checkout is clean at the new end"
    );
    assert_eq!(fs::read_to_string(p.join("changed.txt")).unwrap(), "one\n");
    assert!(p.join("removed.txt").exists() && !p.join("added.txt").exists());
    let paths = |from: &str, to: &str| {
        let mut names: Vec<String> = git_out(p, &["diff", "--name-only", from, to])
            .lines()
            .map(str::to_string)
            .collect();
        names.sort();
        names
    };
    assert_eq!(paths(&base, &head), paths(&head, &end));
    assert_eq!(
        paths(&base, &head),
        ["added.txt", "changed.txt", "removed.txt"]
    );
}

/// `gh run download` runs inside the folder it fills, so the `--dir` it gets must mean the same
/// folder from there. A relative folder is made absolute (and exists), an absolute one is kept
/// as it is.
#[test]
fn the_artifact_download_folder_is_absolute_so_a_relative_one_is_not_taken_twice() {
    let relative = std::path::Path::new("target/c1016-download-dir-test/os-artifacts");
    let got = os_check::download_dir(relative).expect("the folder is made");
    assert!(got.is_absolute(), "{got:?}");
    assert!(got.ends_with(relative), "{got:?}");
    assert!(got.is_dir(), "the folder exists before gh is started in it");
    fs::remove_dir_all("target/c1016-download-dir-test").unwrap();

    let home = tempfile::tempdir().unwrap();
    let absolute = home.path().join("os-artifacts");
    assert_eq!(os_check::download_dir(&absolute).unwrap(), absolute);
    assert!(absolute.is_dir());
}
