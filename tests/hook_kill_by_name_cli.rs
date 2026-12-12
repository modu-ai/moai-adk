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
    /// A linked worktree of a repository that has no project file.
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
        let tmp = tempfile::Builder::new().prefix("hkn-").tempdir().unwrap();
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

// ---------------------------------------------------------------- revision 3 (AC-9 to AC-16)

/// REQ-1 (revision 3): `pkill` and `killall` behind `xargs`, `parallel` and the command of
/// `find -exec`.
const BY_NAME_RUN_BY: &[&str] = &[
    "pgrep -f zzmark | xargs pkill",
    "xargs -n1 killall < zzmark.names",
    "parallel pkill ::: zzmark zzmark2",
    "parallel -j2 killall ::: zzmark zzmark2",
    "find . -name zzmark -exec pkill zzmark \\;",
    "find /tmp -execdir killall zzmark {} +",
    // An option with a value in front of the command, and a command given as one quoted word.
    "parallel --timeout 5 pkill ::: zzmark",
    "parallel 'pkill {}' ::: zzmark zzmark2",
    "parallel 'sleep 1; killall {}' ::: zzmark",
    "parallel ::: 'pkill zzmark'",
    "xargs --max-chars 100 pkill < zzmark.names",
    // An assignment after a reserved word is no command word of its own.
    "if X=1 pkill zzmark; then :; fi",
    // Short options of a wrapper written as one bundle.
    "sudo -Eu root pkill zzmark",
    "sudo -nu root kill $(pgrep zzmark)",
];

/// REQ-3 (revision 3): `kill` run by `parallel` or `find`, whatever feeds it (D-7).
const KILL_RUN_BY: &[&str] = &[
    "parallel kill ::: 1 2",
    "parallel -j1 kill -9 {} ::: 1 2",
    "find /proc -maxdepth 1 -exec kill {} \\;",
    "find . -name zzmark -execdir kill {} +",
    "find . -ok kill {} \\;",
    "parallel --delay 1 kill ::: 1 2",
    "parallel \"kill {}\" ::: 1 2",
    "xargs --max-chars 100 kill < zzmark.pids",
    "xargs -0P 4 kill < zzmark.pids",
];

/// REQ-9: a name that holds a finder's result and is later given to `kill` (D-8).
const VIA_NAME: &[&str] = &[
    "p=$(pgrep -f zzmark); kill $p",
    "for p in $(pgrep zzmark); do kill \"$p\"; done",
    "pgrep zzmark | while read p; do kill $p; done",
    "read p < <(pgrep zzmark); kill $p",
    "export P=$(pidof zzmark) && kill -9 \"$P\"",
    "a=$(pgrep zzmark); b=$a; kill $b",
    "p=$(pgrep zzmark); p=1; kill $p",
    "sh -c 'p=$(pgrep zzmark); kill $p'",
    "pgrep zzmark | while IFS= read -r p; do kill \"$p\"; done",
    "IFS= read -r p < <(pgrep zzmark); kill $p",
    // The input of a loop stands after its body.
    "while read -r p; do kill \"$p\"; done <<< \"$(pgrep zzmark)\"",
    "pids=$(pgrep zzmark); while read -r p; do kill \"$p\"; done <<< \"$pids\"",
];

/// REQ-6, REQ-9: names that hold no finder's result, or a finder's result that no `kill` uses.
const VIA_NAME_PASSES: &[&str] = &[
    "p=$(cat target/zzmark/pid); kill $p",
    "p=$!; kill \"$p\"",
    "p=$(pgrep zzmark); echo $p",
    "p=$(pgrep zzmark); q=1; kill $q",
    "p=$(pgrep zzmark); kill 12345",
    "kill $p",
    "pgrep zzmark | while read p; do echo $p; done",
    "cat target/zzmark/pids | while IFS= read -r p; do kill \"$p\"; done",
    "parallel echo kill ::: 1",
    "parallel --tag echo kill ::: 1",
    "parallel echo ::: kill",
    "xargs --max-args 1 echo kill < zzmark.names",
    "if X=1 echo zzmark; then :; fi",
    // `if X=1 $zzcmd; then :; fi` is no pass here any more: the assignment is a prefix of the
    // command behind it, and `$zzcmd` alone is unreadable (SPEC-20261209-hook-assign-after-
    // reserved-word, `ac1_an_expansion_behind_an_assignment_is_unreadable`).
    "sudo -Eu root echo pkill",
    "while read -r p; do kill \"$p\"; done <<< \"$(cat target/zzmark/pids)\"",
];

/// REQ-10: a process group or every process (D-9).
const GROUPS: &[&str] = &[
    "kill 0",
    "kill -9 0",
    "kill \" 0\"",
    "kill +0",
    "kill -1",
    "kill -9 -1",
    "kill -TERM -1",
    "kill -s KILL -1",
    "kill -n 9 0",
    "kill -- -123",
    "kill -9 -- -123",
    "kill -- -$pgid",
    "kill -9 -\"$pgid\"",
    // The whole word quoted: the operand is still a minus sign and an expansion.
    "kill -- \"-$pgid\"",
    "kill -TERM -- \"-$PGID\"",
    "kill -9 \"-${pgid}\"",
];

/// REQ-6, REQ-10: a signal word is no operand, and a literal pid or a variable is allowed.
const SIGNAL_PASSES: &[&str] = &[
    "kill -9 12345",
    "kill -0 12345",
    "kill -s TERM 12345",
    "kill -n 9 12345",
    "kill -$sig 12345",
    "kill \"-$sig\" 12345",
    "kill -l",
    "kill -L",
    "kill -l 9",
    "kill -l 0",
    "kill \"$pid\"",
    "kill -9 \"$pid\"",
    "kill %1",
    "kill -9 %1",
];

/// REQ-6: the new forms in every other session.
const OTHER_SESSIONS_NEW: &[&str] = &[
    "kill 0",
    "kill -9 -1",
    "parallel kill ::: 1",
    "pgrep zzmark | xargs pkill",
    "p=$(pgrep zzmark); kill $p",
    "kill $(sudo pgrep zzmark)",
    "kill -- \"-$pgid\"",
    "parallel \"kill {}\" ::: 1",
    "pgrep zzmark | while IFS= read -r p; do kill \"$p\"; done",
    "if X=1 pkill zzmark; then :; fi",
];

/// REQ-2 (decision 95): a finding command behind a wrapper inside the substitution.
const WRAPPED_FINDER: &[&str] = &[
    "kill $(sudo pgrep zzmark)",
    "kill $(env A=1 pidof zzmark)",
    "kill $(timeout 5 pgrep zzmark)",
    "kill `nice ps aux`",
    "kill $(nohup lsof -t -i :80)",
    "kill -9 \"$(doas fuser zzmark)\"",
    "p=$(sudo pgrep zzmark); kill $p",
    // The options of each wrapper, long, bundled and with a value.
    "kill $(sudo --user root pgrep zzmark)",
    "kill $(sudo -Eu root pgrep zzmark)",
    "kill $(timeout --signal KILL 5 pgrep zzmark)",
    "kill $(nice --adjustment 5 pgrep zzmark)",
    "kill $(exec -a zzname pgrep zzmark)",
    "kill $(time -o /dev/null pgrep zzmark)",
    "kill $(env -u HOME pidof zzmark)",
];

/// REQ-6, REQ-2: the same wrappers around a command that finds nothing.
const WRAPPED_NON_FINDER: &[&str] = &[
    "kill $(sudo cat target/zzmark/pid)",
    "kill $(env A=1 cat target/zzmark/pid)",
    "kill $(timeout 5 cat target/zzmark/pid)",
    "kill $(sudo --user root cat target/zzmark/pid)",
    "kill $(timeout --signal KILL 5 cat target/zzmark/pid)",
    // A finding command's name as an operand runs nothing.
    "kill $(env A=1 grep -c pidof target/zzmark/pid)",
];

fn assert_lane_passes(w: &World, commands: &[&str]) {
    for command in commands {
        assert_eq!(
            w.reason(Session::Lane, command),
            None,
            "{command:?} must pass in a lane session"
        );
    }
}

/// AC-9 (REQ-1, REQ-4).
#[test]
fn kill_ac9_pkill_and_killall_are_denied_behind_xargs_parallel_and_find_exec() {
    assert_process_kill(&World::new(), BY_NAME_RUN_BY);
}

/// AC-10 (REQ-3, REQ-4).
#[test]
fn kill_ac10_kill_run_by_parallel_or_find_exec_is_denied_whatever_feeds_it() {
    assert_process_kill(&World::new(), KILL_RUN_BY);
}

/// AC-11 (REQ-9, REQ-4).
#[test]
fn kill_ac11_a_name_that_holds_a_finders_result_is_denied_when_kill_uses_it() {
    assert_process_kill(&World::new(), VIA_NAME);
}

/// AC-11 (REQ-7): an array assignment cannot be split by the lexer, so it stays `unreadable` in
/// every session as before and a name filled that way is denied before REQ-9 reads it.
#[test]
fn kill_ac11_an_array_assignment_stays_unreadable_as_today() {
    let w = World::new();
    for s in [Session::Lane, Session::Primary] {
        let reason = w
            .reason(s, "pids=($(pgrep zzmark)); kill \"${pids[@]}\"")
            .unwrap_or_else(|| panic!("{s:?}: an array assignment must be denied"));
        assert_eq!(class_of(&reason), "unreadable", "{s:?}: {reason}");
    }
}

/// AC-12 (REQ-6, REQ-9).
#[test]
fn kill_ac12_a_name_without_a_finders_result_or_never_used_by_kill_passes() {
    assert_lane_passes(&World::new(), VIA_NAME_PASSES);
}

/// AC-13 (REQ-10, REQ-4).
#[test]
fn kill_ac13_a_process_group_or_every_process_is_denied() {
    assert_process_kill(&World::new(), GROUPS);
}

/// AC-14 (REQ-6, REQ-10): a lane keeps the signal forms and a literal pid.
#[test]
fn kill_ac14_a_lane_keeps_the_signal_forms_and_a_pid_it_names() {
    assert_lane_passes(&World::new(), SIGNAL_PASSES);
}

/// AC-14 (REQ-6): every other session judges none of the new forms.
#[test]
fn kill_ac14_every_other_session_judges_none_of_the_new_forms() {
    let w = World::new();
    for s in [Session::Primary, Session::Plain, Session::NoProjectLane] {
        for command in OTHER_SESSIONS_NEW {
            assert_eq!(w.reason(s, command), None, "{s:?}: {command:?} must pass");
        }
    }
}

/// AC-15 (REQ-5, REQ-7, REQ-8): the new denials write nothing and read nothing as `unreadable`.
#[test]
fn kill_ac15_the_new_denials_write_no_file_and_add_no_unreadable_command() {
    let w = World::new();
    let before = snapshot(&w.root);
    let denied_forms = BY_NAME_RUN_BY
        .iter()
        .chain(KILL_RUN_BY)
        .chain(VIA_NAME)
        .chain(GROUPS)
        .chain(WRAPPED_FINDER);
    let mut denied = 0;
    for command in denied_forms {
        let reason = w
            .reason(Session::Lane, command)
            .unwrap_or_else(|| panic!("{command:?} must be denied before the files are compared"));
        assert_eq!(class_of(&reason), "process-kill", "{command:?}: {reason}");
        denied += 1;
    }
    assert!(denied > 30, "only {denied} denials ran");
    for command in VIA_NAME_PASSES
        .iter()
        .chain(SIGNAL_PASSES)
        .chain(WRAPPED_NON_FINDER)
    {
        if let Some(reason) = w.reason(Session::Lane, command) {
            assert_ne!(
                class_of(&reason),
                "unreadable",
                "{command:?} became unreadable: {reason}"
            );
        }
    }
    for command in ["$cmd zzmark", "\"$(echo pkill)\" zzmark"] {
        let reason = w
            .reason(Session::Lane, command)
            .unwrap_or_else(|| panic!("{command:?} must be denied"));
        assert_eq!(class_of(&reason), "unreadable", "{command:?}: {reason}");
    }
    assert_eq!(
        before,
        snapshot(&w.root),
        "a denial wrote or removed a file"
    );
}

/// AC-16 (REQ-2, REQ-6, REQ-4).
#[test]
fn kill_ac16_a_finding_command_behind_a_wrapper_is_denied_and_a_plain_cat_is_not() {
    let w = World::new();
    assert_process_kill(&w, WRAPPED_FINDER);
    assert_lane_passes(&w, WRAPPED_NON_FINDER);
}

// ---------------------------------------------------------------------------------------------
// SPEC-20261209-kill-guard-remaining: the bypasses and over-refusals the earlier SPEC left.
// ---------------------------------------------------------------------------------------------

/// REQ-1: a `kill` behind a wrapping command inside the command of `find -exec`.
const REST_FIND_WRAPPED: &[&str] = &[
    "find . -exec env kill {} +",
    "find . -execdir setsid kill {} \\;",
    "find . -ok nice -n 5 kill {} \\;",
    "find /proc -maxdepth 1 -exec sudo kill -9 {} +",
    "find . -exec timeout 5 killall zzmark \\;",
    "find . -exec stdbuf -oL kill {} +",
    "find . -exec ionice -c3 kill {} +",
    "find . -exec caffeinate -i kill {} +",
    "find . -exec flock target/zzmark.lock kill {} +",
];

/// REQ-1, REQ-11: what a `find -exec` may run when it ends no process.
const REST_FIND_PASSES: &[&str] = &[
    "find . -exec echo kill {} \\;",
    "find . -exec grep -l kill {} +",
    "find . -exec env FOO=1 ls {} +",
    "find . -name '*.pid' -exec cat {} \\;",
    "find . -exec ionice -c3 ls {} +",
];

/// REQ-2: `kill` behind a wrapping command that `xargs` or `parallel` runs.
const REST_RUN_BY_WRAPPED: &[&str] = &[
    "xargs env kill",
    "xargs ionice -c3 kill",
    "parallel nice kill ::: 1 2",
    "xargs --max-chars 100 env kill < zzmark.pids",
    "xargs -0P 4 env kill < zzmark.pids",
    "parallel sudo -n kill ::: 1 2",
];

/// REQ-3: a finder's result that crosses more than one stage of a pipeline.
const REST_PIPE_DENIED: &[&str] = &[
    "pgrep zzmark | sort | while read p; do kill $p; done",
    "ps aux | grep zzmark | awk '{print $2}' | while read -r p; do kill \"$p\"; done",
    "pgrep zzmark | head -1 | read p; kill $p",
    "pgrep zzmark | sort | mapfile -t a; kill \"${a[@]}\"",
];

/// REQ-3, REQ-11: a pipeline that holds no finder's result a `kill` uses.
const REST_PIPE_PASSES: &[&str] = &[
    "pgrep zzmark | wc -l",
    "pgrep zzmark | while read p; do echo $p; done",
    "pgrep zzmark | wc -l | while read n; do echo $n; done",
    "cat target/zzmark/pids | sort | while read p; do kill \"$p\"; done",
];

/// REQ-4: a constant arithmetic operand of `kill`.
const REST_ARITH_DENIED: &[&str] = &[
    "kill $((0))",
    "kill $((1-1))",
    "kill \"$((0))\"",
    "kill -9 $((0))",
    "kill $((12345))",
    // A number with a base is still a constant (the shell reads `0x0` and `16#0` as 0).
    "kill $((0x0))",
    "kill $((16#0))",
    "kill $(( 0x10 - 16 ))",
];

/// REQ-4, REQ-11: arithmetic that names a variable.
const REST_ARITH_PASSES: &[&str] = &[
    "kill $((pid))",
    "kill $((p+1))",
    "kill -9 $((base + n))",
    "kill -$((sig)) 12345",
    // A token that starts with a letter or `_` names a variable, whatever digits follow.
    "kill $((x0))",
    "kill $((_n + 1))",
];

/// REQ-5: a lone `-` after `env` stands for `-i`.
const REST_ENV_DASH: &[&str] = &[
    "env - pkill zzmark",
    "env - kill 0",
    "kill $(env - pgrep zzmark)",
    "find . -exec env - kill {} +",
    "xargs env - kill < zzmark.pids",
];

/// REQ-6, REQ-7: `kill` run by `xargs` or `parallel`, also behind options the tables know and one
/// no table lists.
const REST_RUNNER_DENIED: &[&str] = &[
    "parallel kill ::: 1",
    "parallel 'kill {}' ::: 1",
    "xargs -n 1 kill < zzmark.pids",
    "xargs -0P 4 kill < zzmark.pids",
    "xargs --max-chars 100 kill < zzmark.pids",
    "parallel --jobs 2 kill ::: 1",
    "parallel --zz-unknown kill ::: 1",
    // An option no table lists may have taken the word after it as its value (REQ-7).
    "parallel --zz-unknown 5 kill ::: 1",
];

/// REQ-6: `kill` as an argument of another command is no command.
const REST_RUNNER_PASSES: &[&str] = &[
    "parallel --pipe grep kill",
    "parallel -m grep kill ::: a b",
    "xargs -i grep kill {}",
    "xargs -I {} grep kill {}",
    "xargs -n 1 grep kill",
    "xargs -J % echo %",
    "find . -name '*.rs' | xargs grep foo",
];

/// AC-1 (REQ-1, REQ-11).
#[test]
fn rest_ac1_a_kill_behind_a_wrapper_inside_find_exec_is_denied() {
    let w = World::new();
    assert_process_kill(&w, REST_FIND_WRAPPED);
    assert_lane_passes(&w, REST_FIND_PASSES);
}

/// AC-2 (REQ-2): the wrapped forms are `process-kill`; a shell string behind `-0P 4` is judged as
/// the same command without the option.
#[test]
fn rest_ac2_a_kill_behind_a_wrapper_run_by_xargs_or_parallel_is_denied() {
    let w = World::new();
    assert_process_kill(&w, REST_RUN_BY_WRAPPED);
    let shell = w
        .reason(
            Session::Lane,
            "xargs -0P 4 sh -c 'pkill zzmark' < zzmark.names",
        )
        .expect("a shell string run by xargs is denied");
    let plain = w
        .reason(Session::Lane, "xargs sh -c 'pkill zzmark' < zzmark.names")
        .expect("a shell string run by xargs is denied");
    assert_eq!(class_of(&shell), class_of(&plain), "{shell} / {plain}");
}

/// AC-3 (REQ-3, REQ-11).
#[test]
fn rest_ac3_a_finders_result_crosses_every_stage_of_a_pipeline() {
    let w = World::new();
    assert_process_kill(&w, REST_PIPE_DENIED);
    assert_lane_passes(&w, REST_PIPE_PASSES);
}

/// AC-4 (REQ-4, REQ-11).
#[test]
fn rest_ac4_a_constant_arithmetic_operand_is_denied_and_a_variable_one_passes() {
    let w = World::new();
    assert_process_kill(&w, REST_ARITH_DENIED);
    assert_lane_passes(&w, REST_ARITH_PASSES);
}

/// AC-5 (REQ-5): a lone dash after `env` hides nothing; `env - echo hi` still passes.
#[test]
fn rest_ac5_a_lone_dash_after_env_is_read_as_dash_i() {
    let w = World::new();
    assert_process_kill(&w, REST_ENV_DASH);
    assert_lane_passes(&w, &["env - echo hi", "env - A=1 cat target/zzmark/pid"]);
}

/// AC-6 (REQ-6, REQ-7).
#[test]
fn rest_ac6_xargs_and_parallel_read_their_command_by_their_option_tables() {
    let w = World::new();
    assert_process_kill(&w, REST_RUNNER_DENIED);
    assert_lane_passes(&w, REST_RUNNER_PASSES);
}

/// AC-9 (REQ-11 to REQ-15): the new denials write nothing, keep the fixed reason and add no
/// `unreadable` command.
#[test]
fn rest_ac9_the_new_denials_write_no_file_and_add_no_unreadable_command() {
    let w = World::new();
    let before = snapshot(&w.root);
    let denied_forms = REST_FIND_WRAPPED
        .iter()
        .chain(REST_RUN_BY_WRAPPED)
        .chain(REST_PIPE_DENIED)
        .chain(REST_ARITH_DENIED)
        .chain(REST_ENV_DASH)
        .chain(REST_RUNNER_DENIED);
    let mut denied = 0;
    for command in denied_forms {
        let reason = w
            .reason(Session::Lane, command)
            .unwrap_or_else(|| panic!("{command:?} must be denied before the files are compared"));
        assert_eq!(class_of(&reason), "process-kill", "{command:?}: {reason}");
        assert!(reason.len() < REASON_LIMIT, "{command:?}: {}", reason.len());
        assert!(!reason.contains(MARK), "{command:?}: {reason}");
        denied += 1;
    }
    assert!(denied > 30, "only {denied} denials ran");
    for command in REST_FIND_PASSES
        .iter()
        .chain(REST_PIPE_PASSES)
        .chain(REST_ARITH_PASSES)
        .chain(REST_RUNNER_PASSES)
    {
        if let Some(reason) = w.reason(Session::Lane, command) {
            assert_ne!(
                class_of(&reason),
                "unreadable",
                "{command:?} became unreadable: {reason}"
            );
        }
    }
    for command in ["$cmd zzmark", "\"$(echo pkill)\" zzmark"] {
        let reason = w
            .reason(Session::Lane, command)
            .unwrap_or_else(|| panic!("{command:?} must be denied"));
        assert_eq!(class_of(&reason), "unreadable", "{command:?}: {reason}");
    }
    assert_eq!(
        before,
        snapshot(&w.root),
        "a denial wrote or removed a file"
    );
}

/// AC-9 (REQ-11): no other session judges the new forms. A runner word (`env`, `nice`, `sudo`)
/// behind `xargs` or `parallel` is `unreadable` in every session as before, so those forms are
/// left out here.
#[test]
fn rest_ac9_every_other_session_judges_none_of_the_new_forms() {
    let w = World::new();
    let forms = REST_FIND_WRAPPED
        .iter()
        .chain(REST_PIPE_DENIED)
        .chain(REST_ARITH_DENIED)
        .chain(REST_ENV_DASH)
        .chain(REST_RUNNER_DENIED)
        .filter(|c| !c.starts_with("xargs env"));
    for s in [Session::Primary, Session::Plain, Session::NoProjectLane] {
        for command in forms.clone() {
            assert_eq!(w.reason(s, command), None, "{s:?}: {command:?} must pass");
        }
    }
}
