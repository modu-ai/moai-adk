//! `moai card status` and what it reads (SPEC-20261215-lane-status-line): the stages (AC-1),
//! liveness (AC-2), `--watch` (AC-4) and the run records of `card ci-check` (AC-3). The landing
//! gate's record is pinned by the unit tests of `src/card/land/ci_gate.rs`, where the recorded
//! transport is reachable.
//!
//! A throwaway HOME, a throwaway repository, a local bare repository standing in for GitHub (a
//! git wrapper maps the github.com address to it) and a stand-in `gh`. The real HOME, the
//! network and the real remote are never used.
#![cfg(unix)]

// check-affected: when-changed src/card/run_record.rs
// check-affected: when-changed src/card/ci_check.rs
// check-affected: when-changed src/card/status.rs
use super::common;

use common::git::git_in;
use common::home::TempHome;
use moai_cli::card::status::{self, Facts, Line, Shown, Stage};
use moai_cli::ledger;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const SESSION: &str = "00000001-0000-4000-8000-000000000001";
const GITHUB: &str = "https://github.com/o/r.git";

struct World {
    home: TempHome,
    project: PathBuf,
    env: Vec<(&'static str, PathBuf)>,
    base: String,
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn head_of(dir: &Path) -> String {
    let out = common::git::command()
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn real_git() -> String {
    common::git::git_executable().to_string_lossy().into_owned()
}

impl World {
    /// A lane session that holds C-1 in a project whose card check runs on Actions.
    fn new() -> World {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git_in(&project, &["init", "-q", "-b", "main"]);
        let profile = moai_cli::state_root::path(&project, "project.yaml");
        fs::create_dir_all(profile.parent().unwrap()).unwrap();
        fs::write(
            &profile,
            "{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \
             \"tools\": [\"rust\"], \"development_methods\": [\"tdd\"], \"hosts\": [\"claude\"], \
             \"work_flow\": {\"flow\": \"next-flow\", \"integration_branch\": \"main\", \
             \"card_check\": \"actions\"}}",
        )
        .unwrap();
        fs::write(project.join("a.txt"), "a\n").unwrap();
        fs::write(project.join(".gitignore"), "target/\n").unwrap();
        let workflow = project.join(".github/workflows/candidate.yml");
        fs::create_dir_all(workflow.parent().unwrap()).unwrap();
        fs::write(&workflow, "name: candidate card check\n").unwrap();
        git_in(&project, &["add", "-A"]);
        git_in(&project, &["commit", "-q", "-m", "first"]);
        let base = head_of(&project);
        fs::write(project.join("a.txt"), "b\n").unwrap();
        git_in(&project, &["add", "-A"]);
        git_in(&project, &["commit", "-q", "-m", "second"]);

        let scripts = home.path().join("scripts");
        fs::create_dir_all(&scripts).unwrap();
        let bare = scripts.join("remote.git");
        git_in(&scripts, &["init", "--bare", "-q", bare.to_str().unwrap()]);
        git_in(&project, &["remote", "add", "origin", GITHUB]);
        let git = scripts.join("git");
        executable(
            &git,
            &format!(
                "#!/bin/sh\ncase \"$*\" in\n  *\"remote get-url origin\"*) echo '{GITHUB}'; \
                 exit 0;;\nesac\nexec '{real}' -c 'url.{bare}.insteadOf={GITHUB}' \"$@\"\n",
                real = real_git(),
                bare = bare.display()
            ),
        );
        let head12 = head_of(&project)[..12].to_string();
        let gh = scripts.join("gh");
        executable(
            &gh,
            &format!(
                "#!/bin/sh\nif [ \"$1\" = run ]; then\n  while [ $# -gt 0 ]; do [ \"$1\" = --dir ] \
                 && out=\"$2\"; shift; done\n  mkdir -p \"$out/receipt\"\n  echo 'check-affected \
                 head={head12} selection=card result=PASS' > \"$out/receipt/summary.txt\"\n  exit \
                 0\nfi\nprintf 'HTTP/2.0 200 OK\\r\\nx-ratelimit-limit: \
                 5000\\r\\nx-ratelimit-remaining: 4999\\r\\n\\r\\n'\nprintf '%s' \
                 '{{\"workflow_runs\":[{{\"id\":7,\"name\":\"candidate card check\",\"status\":\
                 \"completed\",\"conclusion\":\"success\"}}]}}'\n"
            ),
        );
        let w = World {
            home,
            project,
            env: vec![("MOAI_GIT_BIN", git), ("MOAI_FORGE_GH_BIN", gh)],
            base,
        };
        let registered = w.run(&[
            "session-register",
            w.project.to_str().unwrap(),
            "--name",
            "agent-test",
            "--mode",
            "agent",
        ]);
        assert_eq!(registered.status.code(), Some(0), "{}", text(&registered));
        w.ok_card(&["add", "--title", "t", "--body", "b", "--ac", "c"]);
        w.ok_card(&["ready", "C-1"]);
        w.ok_card(&[
            "take",
            "C-1",
            "--scope",
            "a.txt",
            "--worktree",
            w.project.to_str().unwrap(),
            "--branch",
            "run-record-fixture",
        ]);
        w
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project)
            .env("CLAUDE_CODE_SESSION_ID", SESSION);
        for (name, value) in &self.env {
            cmd.env(name, value);
        }
        cmd.stdin(Stdio::null()).output().expect("run moai")
    }

    fn ok_card(&self, args: &[&str]) {
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", self.project.to_str().unwrap()]);
        let out = self.run(&all);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    fn ci_check(&self) -> Output {
        self.run(&[
            "card",
            "ci-check",
            "C-1",
            "--generation",
            "1",
            "--base",
            &self.base,
            "--project",
            self.project.to_str().unwrap(),
        ])
    }

    fn records(&self) -> PathBuf {
        self.home.state_dir().join("projects/demo/run-records")
    }

    /// The slot folder this HOME's children use: `${XDG_CACHE_HOME:-~/.cache}/moai/heavy-slots`.
    /// The children of [`TempHome::command`] carry no `XDG_CACHE_HOME`, so the HOME branch holds.
    fn slot_dir(&self) -> PathBuf {
        self.home
            .path()
            .join(".cache")
            .join("moai")
            .join("heavy-slots")
    }
}

impl World {
    /// The lines `card status` prints, as their JSON rows.
    fn status(&self) -> Vec<Value> {
        let out = self.run(&[
            "card",
            "status",
            "--project",
            self.project.to_str().unwrap(),
        ]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
        answer["result"]["lines"].as_array().unwrap().clone()
    }

    fn line_of(&self, card: &str) -> Value {
        let lines = self.status();
        lines
            .iter()
            .find(|l| l["card"] == card)
            .unwrap_or_else(|| panic!("no line for {card}: {lines:?}"))
            .clone()
    }

    fn note(&self, card: &str, by: &str, body: &str) {
        let mut cmd = self.home.command(&[
            "card",
            "note",
            card,
            "--kind",
            "report",
            "--by",
            by,
            "--project",
            self.project.to_str().unwrap(),
        ]);
        cmd.current_dir(&self.project)
            .env("CLAUDE_CODE_SESSION_ID", SESSION)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("run moai");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(body.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    }

    /// Every file of the project's home state but the SQLite side files, with its bytes.
    fn state_bytes(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut found = BTreeMap::new();
        let mut folders = vec![self.home.state_dir().join("projects/demo")];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if !path.to_string_lossy().ends_with("-shm")
                    && !path.to_string_lossy().ends_with("-wal")
                {
                    found.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        found
    }
}

fn row(stage: Stage, facts: impl FnOnce(&mut Facts)) {
    let mut given = Facts::default();
    facts(&mut given);
    assert_eq!(status::stage(&given), stage, "{given:?}");
}

#[test]
fn stages_each_of_the_eleven_has_its_evidence() {
    row(Stage::Done, |f| f.done = true);
    row(Stage::Blocked, |f| f.blocked = true);
    row(Stage::Ci, |f| f.ci = true);
    row(Stage::LocalTest, |f| f.local_test = true);
    row(Stage::MergeWait, |f| f.merge_wait = true);
    row(Stage::ReviewWait, |f| f.review_wait = true);
    row(Stage::Running, |f| f.running = true);
    row(Stage::Ended, |f| f.ended = true);
    row(Stage::NotStarted, |f| f.not_started = true);
    row(Stage::Idle, |f| f.idle = true);
    row(Stage::Unknown, |_| {});
}

#[test]
fn stages_follow_the_precedence_and_an_unread_source_is_unknown() {
    row(Stage::Done, |f| {
        f.done = true;
        f.blocked = true;
    });
    row(Stage::Blocked, |f| {
        f.blocked = true;
        f.ci = true;
    });
    row(Stage::Ci, |f| {
        f.ci = true;
        f.local_test = true;
    });
    row(Stage::LocalTest, |f| {
        f.local_test = true;
        f.merge_wait = true;
    });
    row(Stage::MergeWait, |f| {
        f.merge_wait = true;
        f.review_wait = true;
    });
    row(Stage::NotStarted, |f| {
        f.not_started = true;
        f.idle = true;
    });
    row(Stage::Unknown, |f| {
        f.idle = true;
        f.unreadable = vec!["run records".to_string()];
    });
}

#[test]
fn stages_of_a_real_ledger_from_running_to_review_wait() {
    let w = World::new();
    let line = w.line_of("C-1");
    assert_eq!(line["lane"], "agent-test", "{line}");
    assert_eq!(line["stage"], "running", "{line}");
    assert_eq!(line["next_action"], "submit", "{line}");

    w.note("C-1", SESSION, "LANE-BLOCKED kind=decision C-1 which way");
    let line = w.line_of("C-1");
    assert_eq!(line["stage"], "blocked", "{line}");
    assert!(
        line["wait_reason"]
            .as_str()
            .unwrap()
            .starts_with("LANE-BLOCKED"),
        "{line}"
    );
    w.note("C-1", "leader", "go left");

    w.ok_card(&["review", "C-1", "--generation", "1"]);
    let line = w.line_of("C-1");
    assert_eq!(line["stage"], "review_wait", "{line}");
}

#[test]
fn stages_of_an_unread_source_name_it_and_exit_zero() {
    let w = World::new();
    fs::write(w.records(), "in the way\n").unwrap();
    let line = w.line_of("C-1");
    assert_eq!(line["stage"], "unknown", "{line}");
    assert_eq!(line["unreadable"], serde_json::json!(["run records"]));
}

/// The limits file that makes a holder machine-independent (REQ-1): one slot, and the disk,
/// swap, memory-free, CPU-free and load rules off. These are the only keys
/// `heavy_slot::LimitsFile` reads; an unknown key refuses the holder outright.
const OFF_LIMITS: &str = r#"{"max":1,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0,"min_cpu_free_pct":0,"max_load_pct":0}"#;

/// Writes `limits` into the temporary HOME's slot folder, where every child of this HOME's
/// `heavy-slot-acquire` reads its rules (REQ-1).
fn write_limits(w: &World, limits: &str) {
    let dir = w.slot_dir();
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("limits.json"), limits).unwrap();
}

/// Spawns a `heavy-slot-acquire` holder under the conditions this file states (REQ-1, REQ-4):
/// the limits file is written first, and the holder's stdout and stderr stay in pipes (REQ-2)
/// so a failure can say what the holder said. Returns the child and the stop file the
/// `script` polls.
fn spawn_holder(w: &World, limits: &str, script: &str) -> (std::process::Child, PathBuf) {
    write_limits(w, limits);
    let stop = w.project.join("stop-holder");
    let mut cmd = w.home.command(&[
        "heavy-slot-acquire",
        "--name",
        "agent-test",
        "--max",
        "1",
        "--",
        "sh",
        "-c",
        script,
    ]);
    let holder = cmd
        .current_dir(&w.project)
        .env("CLAUDE_CODE_SESSION_ID", SESSION)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run moai");
    (holder, stop)
}

/// The last lines of one pipe, however long it grew (REQ-3).
fn pipe_tail(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(12);
    lines[start..].join("\n")
}

/// The records of the slot folder: one line per entry, small files with their contents, so a
/// failure message carries what the folder held (REQ-3).
fn slot_report(dir: &Path) -> String {
    let entries = match fs::read_dir(dir) {
        Ok(read) => {
            let mut paths: Vec<PathBuf> = read.map(|e| e.unwrap().path()).collect();
            paths.sort();
            paths
        }
        Err(e) => return format!("{}: unreadable: {e}", dir.display()),
    };
    let mut out = Vec::new();
    for path in entries {
        if path.is_dir() {
            out.push(format!("{} (folder)", path.display()));
            continue;
        }
        let bytes = fs::read(&path).unwrap_or_default();
        if bytes.len() > 2000 {
            out.push(format!("{} ({} bytes)", path.display(), bytes.len()));
        } else {
            out.push(format!(
                "{}: {}",
                path.display(),
                String::from_utf8_lossy(&bytes).trim_end()
            ));
        }
    }
    out.join("\n")
}

/// Reads a pipe to its end (the holder is done by now) and returns its last lines.
fn read_pipe_tail(mut pipe: impl std::io::Read) -> String {
    let mut bytes = Vec::new();
    let _ = std::io::Read::read_to_end(&mut pipe, &mut bytes);
    pipe_tail(&bytes)
}

/// Why a holder never made its stage: its running-or-ended state with the exit code, the
/// tails of its stdout and stderr, and the slot folder's records (REQ-3). A holder that is
/// still running is ended first, so the report leaks no process.
fn holder_report(mut holder: std::process::Child, slot_dir: &Path) -> String {
    let state = match holder.try_wait() {
        Ok(None) => {
            let _ = holder.kill();
            "still running when the wait ran out (ended now)".to_string()
        }
        Ok(Some(status)) => match status.code() {
            Some(code) => format!("exited {code}"),
            None => "ended by a signal".to_string(),
        },
        Err(e) => format!("wait failed: {e}"),
    };
    let mut report = format!("holder: {state}\n");
    if holder.wait().is_ok() {
        for (name, pipe) in [
            ("stdout tail", holder.stdout.take().map(read_pipe_tail)),
            ("stderr tail", holder.stderr.take().map(read_pipe_tail)),
        ] {
            if let Some(tail) = pipe {
                report.push_str(&format!("{name}:\n{tail}\n"));
            }
        }
    }
    report.push_str(&format!(
        "slot folder {}:\n{}",
        slot_dir.display(),
        slot_report(slot_dir)
    ));
    report
}

#[test]
fn liveness_a_quiet_live_slot_holder_is_local_test_and_nothing_is_written() {
    let w = World::new();
    let script = format!(
        "while [ ! -f '{}' ]; do sleep 0.1; done",
        w.project.join("stop-holder").display()
    );
    let (mut holder, stop) = spawn_holder(&w, OFF_LIMITS, &script);
    let started = Instant::now();
    let mut line = w.line_of("C-1");
    while line["stage"] != "local_test" && started.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(200));
        line = w.line_of("C-1");
    }
    if line["stage"] != "local_test" {
        panic!(
            "the stage never reached local_test within 60s: {}",
            holder_report(holder, &w.slot_dir())
        );
    }
    let before = w.state_bytes();
    let again = w.line_of("C-1");
    let after = w.state_bytes();
    fs::write(&stop, "").unwrap();
    holder.wait().unwrap();
    assert_eq!(line["stage"], "local_test", "{line}");
    assert_eq!(again["stage"], "local_test", "{again}");
    assert!(before == after, "card status changed the ledger state");
}

#[test]
fn liveness_diagnostics_name_the_holder_when_it_cannot_reach_local_test() {
    let w = World::new();
    // A floor no disk has: the holder must refuse at once, and the failing message must say
    // so from its own records (REQ-3, REQ-5). `heavy-slot-acquire` prints its refusal on
    // stderr and leaves with its busy code.
    let (mut holder, _stop) = spawn_holder(&w, r#"{"max":1,"min_free_gb":999999}"#, "sleep 30");
    let deadline = Instant::now() + Duration::from_secs(20);
    while holder.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    let report = holder_report(holder, &w.slot_dir());
    assert!(
        report.contains("exited 75"),
        "the report does not name the busy exit: {report}"
    );
    assert!(
        report.contains("heavy-slot:") && report.contains("not started"),
        "the report does not carry the holder's refusal line: {report}"
    );
    assert!(
        report.contains("limits.json"),
        "the report does not carry the slot folder's records: {report}"
    );
}

#[test]
fn liveness_ended_needs_the_proof_and_a_missing_part_is_unknown() {
    row(Stage::Ended, |f| f.ended = true);
    row(Stage::Unknown, |f| {
        f.unreadable = vec!["holder liveness".to_string()];
    });
}

fn shown_line(stage: Stage, card: &str, reason: Option<&str>) -> Line {
    Line {
        lane: "agent-test".to_string(),
        card: card.to_string(),
        stage,
        in_stage_secs: Some(1),
        activity_secs: Some(1),
        wait_reason: reason.map(str::to_string),
        link: None,
        unacknowledged: false,
        unreadable: Vec::new(),
    }
}

#[test]
fn watch_prints_a_line_only_when_stage_reason_or_card_changes() {
    let mut shown = Shown::default();
    let running = [shown_line(Stage::Running, "C-1", None)];
    assert_eq!(shown.changed(&running).len(), 1);
    let mut later = running.clone();
    later[0].in_stage_secs = Some(90);
    assert_eq!(shown.changed(&later).len(), 0, "time alone prints nothing");
    let waiting = [shown_line(Stage::Ci, "C-1", Some("remote run ci-check"))];
    assert_eq!(shown.changed(&waiting).len(), 1);
    let blocked = [shown_line(Stage::Blocked, "C-1", Some("LANE-BLOCKED a"))];
    assert_eq!(shown.changed(&blocked).len(), 1);
    let other = [shown_line(Stage::Blocked, "C-1", Some("LANE-BLOCKED b"))];
    assert_eq!(shown.changed(&other).len(), 1);
    let mut unread = other.clone();
    unread[0].unreadable = vec!["ledger".to_string()];
    unread[0].card = "-".to_string();
    assert_eq!(shown.changed(&unread).len(), 0);
    assert_eq!(
        shown.changed(&other).len(),
        0,
        "a failed poll forgets nothing"
    );
    let done = [shown_line(Stage::Done, "C-1", None)];
    assert_eq!(shown.changed(&done).len(), 1);
    let next = [shown_line(Stage::NotStarted, "C-2", Some("not taken"))];
    assert_eq!(shown.changed(&next).len(), 1);
    assert_eq!(shown.changed(&done).len(), 1, "back on a card prints again");
}

#[test]
fn watch_shows_a_dispatch_nobody_acknowledged() {
    let w = World::new();
    w.ok_card(&["add", "--title", "u", "--body", "b", "--ac", "c"]);
    w.ok_card(&["ready", "C-2"]);
    assert!(w.status().iter().all(|l| l["card"] != "C-2"));
    w.note("C-2", "leader", "DISPATCH C-2 ready");
    let line = w.line_of("C-2");
    assert_eq!(line["stage"], "not_started", "{line}");
    assert_eq!(line["dispatch_unacknowledged"], true, "{line}");
}

#[test]
fn watch_command_prints_again_only_after_a_change() {
    let w = World::new();
    let mut cmd = w.home.command(&[
        "card",
        "status",
        "--watch",
        "--every",
        "1",
        "--project",
        w.project.to_str().unwrap(),
    ]);
    let mut child = cmd
        .current_dir(&w.project)
        .env("CLAUDE_CODE_SESSION_ID", SESSION)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("run moai");
    let (send, lines) = mpsc::channel();
    let out = BufReader::new(child.stdout.take().unwrap());
    std::thread::spawn(move || {
        for line in out.lines().map_while(Result::ok) {
            let _ = send.send(line);
        }
    });
    let wait = Duration::from_secs(60);
    let first = lines.recv_timeout(wait).expect("a first line");
    let quiet = lines.recv_timeout(Duration::from_secs(3));
    w.note("C-1", SESSION, "LANE-BLOCKED kind=decision C-1 which way");
    let second = lines.recv_timeout(wait);
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(first.contains("C-1 running"), "{first}");
    assert!(quiet.is_err(), "printed twice: {quiet:?}");
    let second = second.expect("a line after the block");
    assert!(second.contains("C-1 blocked"), "{second}");
}

#[test]
fn run_records_of_ci_check_are_written_and_closed() {
    let w = World::new();
    let out = w.ci_check();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let name = format!("ci-check-{}.json", &head_of(&w.project)[..12]);
    let record: Value = serde_json::from_slice(&fs::read(w.records().join(name)).unwrap()).unwrap();
    assert_eq!(record["cards"], serde_json::json!(["C-1"]));
    assert_eq!(record["run_id"], 7);
    assert_eq!(record["link"], "https://github.com/o/r/actions/runs/7");
    assert_eq!(record["outcome"], "completed");
    assert!(record["pid"].as_u64().is_some_and(|p| p > 0), "{record}");
    assert!(record["started_at"].is_i64(), "{record}");
    assert!(record["last_poll_at"].is_i64(), "{record}");
    assert!(record["closed_at"].is_i64(), "{record}");
}

#[test]
fn run_records_that_cannot_be_written_warn_once_and_leave_the_result() {
    let w = World::new();
    // A file where the record folder belongs: no record can be written.
    fs::write(w.records(), "in the way\n").unwrap();
    let out = w.ci_check();
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert_eq!(
        said.matches("the run record cannot be written").count(),
        1,
        "{said}"
    );
    assert!(
        said.contains("\"outcome\":\"receipt\"") || said.contains("\"outcome\": \"receipt\""),
        "{said}"
    );
}
