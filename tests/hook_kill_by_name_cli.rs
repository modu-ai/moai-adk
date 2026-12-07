//! SPEC-20261208-hook-kill-by-name: `moai hook bash-boundary` refuses ending processes by name or
//! pattern in a session that works in a linked worktree of a MoAI project (a lane). Every case
//! runs the real binary against a temporary world: a primary checkout on the integration branch
//! with a linked worktree (the lane), a plain folder, and a git repository without a MoAI
//! project that has a linked worktree of its own, all under a temporary HOME. No command of a
//! case is ever executed: the hook only judges the text, and the commands name `zzmark`, a
//! process name that no machine runs.
#![cfg(unix)]
mod common;

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The process name every case uses; the refusal text must never carry it.
const MARK: &str = "zzmark";
/// The reason of a denial stays under this many bytes (REQ-4).
const REASON_LIMIT: usize = 600;
/// The one allowed way the reason names (REQ-4).
const ALLOWED_WAY: &str = "kill \"$(cat <pidfile>)\"";

/// REQ-1: `pkill` and `killall`, bare and behind a program that runs another command.
const BY_NAME: &[&str] = &[
    "pkill -f zzmark",
    "pkill -TERM -f 'zzmark 300'",
    "killall zzmark",
    "sudo pkill zzmark",
    "env A=1 pkill zzmark",
    "A=1 pkill zzmark",
    "timeout 5 killall zzmark",
    "sh -c 'pkill zzmark'",
    "nohup pkill zzmark &",
    "command pkill zzmark",
    "moai heavy-slot-acquire --name a -- pkill zzmark",
    "echo start; pkill zzmark; echo done",
    "'pkill' zzmark",
    "pk\"\"ill zzmark",
];

/// REQ-2: a `kill` whose operand is a substitution of a finding command.
const BY_SEARCH: &[&str] = &[
    "kill $(pgrep -f zzmark)",
    "kill `pidof zzmark`",
    "kill -9 $(ps aux | grep zzmark | awk '{print $2}')",
    "kill $(lsof -t -i :80 | grep zzmark)",
    "kill $(fuser zzmark 2>/dev/null)",
    "kill -TERM \"$(pgrep zzmark)\"",
    "sudo kill $(pgrep zzmark)",
    "echo go; kill $(pidof zzmark)",
    "kill $(echo $(pgrep zzmark))",
];

/// REQ-3: `xargs` that runs `kill`, whatever feeds it (D-2).
const BY_XARGS: &[&str] = &[
    "pgrep -f zzmark | xargs kill",
    "xargs -n1 kill -9 < zzmark.pids",
    "cat zzmark.pids | xargs kill",
    "ps aux | grep zzmark | awk '{print $2}' | xargs -r kill -TERM",
];

/// REQ-5: commands a lane may still run; none of them ends a process by name.
const LANE_PASSES: &[&str] = &[
    "kill 12345",
    "kill -TERM 12345",
    "kill -9 12345 12346",
    "kill \"$pid\"",
    "kill $(cat target/zzmark/pid)",
    "kill \"$(cat target/zzmark/pid)\"",
    "kill %1",
    "pgrep -f zzmark",
    "ps aux",
    "wait",
    "kill -l",
    "echo pkill zzmark",
    "echo kill $(pgrep zzmark)",
    "xargs -n1 echo < zzmark.pids",
    "git log --grep kill",
];

/// The forms every other session may run as before (REQ-6).
const OTHER_SESSIONS: &[&str] = &[
    "pkill zzmark",
    "killall zzmark",
    "kill $(pgrep zzmark)",
    "pgrep -f zzmark | xargs kill",
];

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[derive(Clone, Copy, Debug)]
enum Session {
    /// A linked worktree of the MoAI project: the lane.
    Lane,
    /// The primary checkout of the MoAI project: the leader.
    Primary,
    /// A folder that is no repository and no project.
    Plain,
    /// A linked worktree of a repository that has no `.moai/project.yaml`.
    NoProjectLane,
}

struct World {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    primary: PathBuf,
    lane: PathBuf,
    plain: PathBuf,
    no_project_lane: PathBuf,
}

impl World {
    fn new() -> World {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("hook-kill-by-name-tests");
        fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("hkn-")
            .tempdir_in(&base)
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let primary = root.join("primary");
        let plain = root.join("plain");
        let bare = root.join("no-project");
        for dir in [&home, &primary, &plain, &bare] {
            fs::create_dir_all(dir).unwrap();
        }
        git(&primary, &["init", "-q", "-b", "NeXT"]);
        fs::create_dir_all(moai_cli::state_root::path(&primary, "")).unwrap();
        fs::write(
            moai_cli::state_root::path(&primary, "project.yaml"),
            "{\"schema_version\":2,\"project_id\":\"demo\",\"work_flow\":{\"flow\":\"m-flow\",\"integration_branch\":\"NeXT\"}}\n",
        )
        .unwrap();
        fs::write(primary.join("a.txt"), "a\n").unwrap();
        git(&primary, &["add", "-A"]);
        git(&primary, &["commit", "-q", "-m", "fixture"]);
        let lane = root.join("wt-lane");
        git(
            &primary,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane/own",
                lane.to_str().unwrap(),
            ],
        );
        git(&bare, &["init", "-q", "-b", "NeXT"]);
        fs::write(bare.join("a.txt"), "a\n").unwrap();
        git(&bare, &["add", "-A"]);
        git(&bare, &["commit", "-q", "-m", "fixture"]);
        let no_project_lane = root.join("wt-no-project");
        git(
            &bare,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane/own",
                no_project_lane.to_str().unwrap(),
            ],
        );
        World {
            _tmp: tmp,
            root,
            home,
            primary,
            lane,
            plain,
            no_project_lane,
        }
    }

    fn folder(&self, s: Session) -> &Path {
        match s {
            Session::Lane => &self.lane,
            Session::Primary => &self.primary,
            Session::Plain => &self.plain,
            Session::NoProjectLane => &self.no_project_lane,
        }
    }

    /// The deny reason of the hook for one Bash command of a session, or `None` for no decision.
    /// Any other output, an exit code but 0 or a line on stderr fails the case.
    fn reason(&self, s: Session, command: &str) -> Option<String> {
        let cwd = self.folder(s);
        let input = json!({
            "session_id": "fixture",
            "cwd": cwd,
            "permission_mode": "default",
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "tool_input": { "command": command },
        });
        let mut child = Command::new(common::MOAI_BIN)
            .args(["hook", "bash-boundary"])
            .current_dir(cwd)
            .env("HOME", &self.home)
            .env_remove("CLAUDE_PROJECT_DIR")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        common::feed_stdin(&mut child, input.to_string().as_bytes());
        let out = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let what = format!("{s:?}: {command:?}");
        assert_eq!(out.status.code(), Some(0), "exit code for {what}: {stderr}");
        assert!(stderr.is_empty(), "stderr for {what}: {stderr}");
        if stdout.trim().is_empty() {
            return None;
        }
        let value: Value = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|e| panic!("stdout for {what} is not JSON ({e}): {stdout}"));
        let inner = &value["hookSpecificOutput"];
        assert_eq!(inner["hookEventName"], "PreToolUse", "{what}");
        assert_eq!(inner["permissionDecision"], "deny", "{what}");
        let reason = inner["permissionDecisionReason"]
            .as_str()
            .unwrap_or_else(|| panic!("a reason for {what}: {stdout}"));
        Some(reason.to_owned())
    }
}

/// The class word of a reason: `moai-boundary/<class>: …`.
fn class_of(reason: &str) -> &str {
    reason
        .strip_prefix("moai-boundary/")
        .and_then(|rest| rest.split(':').next())
        .unwrap_or_else(|| panic!("a boundary reason: {reason}"))
}

/// Every file under `dir` with its size, links not followed.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, u64> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, u64>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let meta = fs::symlink_metadata(entry.path()).unwrap();
            if meta.is_dir() {
                walk(&entry.path(), out);
            } else {
                out.insert(entry.path(), meta.len());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, &mut out);
    out
}

/// REQ-1, REQ-2, REQ-3: the cases the lane is refused, with the reason of REQ-4.
fn assert_process_kill(w: &World, commands: &[&str]) {
    for command in commands {
        let reason = w
            .reason(Session::Lane, command)
            .unwrap_or_else(|| panic!("{command:?} must be denied in a lane session"));
        assert_eq!(class_of(&reason), "process-kill", "{command:?}: {reason}");
        assert!(
            reason.starts_with("moai-boundary/process-kill: "),
            "{command:?}: {reason}"
        );
        assert!(
            reason.len() < REASON_LIMIT,
            "{command:?}: {} bytes",
            reason.len()
        );
        assert!(
            reason.contains(ALLOWED_WAY),
            "{command:?}: the reason lacks the allowed way: {reason}"
        );
        assert!(
            !reason.contains(MARK),
            "{command:?}: the reason carries a byte of the command: {reason}"
        );
    }
}

/// AC-1 (REQ-1, REQ-4).
#[test]
fn kill_ac1_pkill_and_killall_are_denied_in_a_lane_session_however_they_are_wrapped() {
    assert_process_kill(&World::new(), BY_NAME);
}

/// AC-2 (REQ-2, REQ-4).
#[test]
fn kill_ac2_a_kill_filled_by_a_finding_command_is_denied_in_a_lane_session() {
    assert_process_kill(&World::new(), BY_SEARCH);
}

/// AC-3 (REQ-3, REQ-4).
#[test]
fn kill_ac3_xargs_kill_is_denied_in_a_lane_session_whatever_feeds_it() {
    assert_process_kill(&World::new(), BY_XARGS);
}

/// AC-4 (REQ-6): a lane may still end a pid it recorded and run the finding commands.
#[test]
fn kill_ac4_a_lane_keeps_the_commands_that_end_no_process_by_name() {
    let w = World::new();
    for command in LANE_PASSES {
        assert_eq!(
            w.reason(Session::Lane, command),
            None,
            "{command:?} must pass in a lane session"
        );
    }
}

/// AC-4 (REQ-6): every other session judges nothing new.
#[test]
fn kill_ac4_the_primary_checkout_a_plain_folder_and_a_folder_without_a_project_judge_nothing() {
    let w = World::new();
    for s in [Session::Primary, Session::Plain, Session::NoProjectLane] {
        for command in OTHER_SESSIONS {
            assert_eq!(w.reason(s, command), None, "{s:?}: {command:?} must pass");
        }
    }
}

/// AC-5 (REQ-5): a denial leaves every file of the world as it was.
#[test]
fn kill_ac5_a_denial_writes_no_file_anywhere() {
    let w = World::new();
    let before = snapshot(&w.root);
    let mut denied = 0;
    for command in BY_NAME.iter().chain(BY_SEARCH).chain(BY_XARGS) {
        assert!(
            w.reason(Session::Lane, command).is_some(),
            "{command:?} must be denied before the files are compared"
        );
        denied += 1;
    }
    assert!(denied > 20, "only {denied} denials ran");
    assert_eq!(
        before,
        snapshot(&w.root),
        "a denial wrote or removed a file"
    );
}

/// AC-6 (REQ-7, REQ-8): a command word an expansion decides is still `unreadable`, and no
/// command the new class judges or leaves alone becomes `unreadable`.
#[test]
fn kill_ac6_an_expanded_command_word_stays_unreadable_and_nothing_else_becomes_so() {
    let w = World::new();
    for command in ["$cmd zzmark", "\"$(echo pkill)\" zzmark"] {
        let reason = w
            .reason(Session::Lane, command)
            .unwrap_or_else(|| panic!("{command:?} must be denied"));
        assert_eq!(class_of(&reason), "unreadable", "{command:?}: {reason}");
    }
    for command in BY_NAME
        .iter()
        .chain(BY_SEARCH)
        .chain(BY_XARGS)
        .chain(LANE_PASSES)
    {
        if let Some(reason) = w.reason(Session::Lane, command) {
            assert_ne!(
                class_of(&reason),
                "unreadable",
                "{command:?} became unreadable: {reason}"
            );
        }
    }
}
