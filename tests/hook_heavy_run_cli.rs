//! SPEC-20261206-load-control AC-6 (REQ-9, REQ-10, D-2): the `tool-preflight` rule
//! `bare_heavy_run`. Every case runs the real binary on a temporary project with a temporary
//! HOME and a clean environment. No judged command is ever run: the hook only reads the text.
#![cfg(unix)]
mod common;

use common::{feed_stdin, CleanEnv, MOAI_BIN};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const RULE: &str = "bare_heavy_run";
/// What the refusal must show: the slot command, up to the program it wraps.
const SHOWN: [&str; 2] = ["moai heavy-slot-acquire --name", "-- cargo"];
const HEAVY: [&str; 4] = [
    "cargo test",
    "cargo nextest run --locked",
    "cargo clippy --all-targets -- -D warnings",
    "cargo build --offline",
];
/// The size and nesting bounds of the shell reading (`hook_bash_boundary`).
const MAX_BYTES: usize = 256 * 1024;
const MAX_DEPTH: usize = 8;

#[derive(Debug, PartialEq, Eq)]
enum Got {
    Allow,
    Ask(String),
    Deny(String),
}

struct World {
    _tmp: tempfile::TempDir,
    project: PathBuf,
    plain: PathBuf,
    home: PathBuf,
}

impl World {
    /// A MoAI project, a folder that is none and a HOME; `mode` writes the HOME config.
    fn new(mode: Option<&str>) -> World {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let (project, plain, home) = (root.join("project"), root.join("plain"), root.join("home"));
        for dir in [&project, &plain, &home] {
            fs::create_dir_all(dir).unwrap();
        }
        let profile = moai_cli::state_root::path(&project, "project.yaml");
        fs::create_dir_all(profile.parent().unwrap()).unwrap();
        fs::write(profile, "{\"schema_version\":2,\"project_id\":\"demo\"}\n").unwrap();
        if let Some(mode) = mode {
            let state = moai_cli::home_root::path(&home);
            fs::create_dir_all(&state).unwrap();
            fs::write(
                state.join("hook-config.toml"),
                format!("[hooks.modes]\n{RULE} = \"{mode}\"\n"),
            )
            .unwrap();
        }
        World {
            _tmp: tmp,
            project,
            plain,
            home,
        }
    }

    fn hook(&self, cwd: &Path, input: &Value, project_dir: Option<&Path>) -> Got {
        let mut cmd = Command::new(MOAI_BIN);
        cmd.args([
            "hook-dispatch",
            "--host",
            "claude",
            "--event",
            "tool-preflight",
        ])
        .current_dir(cwd)
        .clean_env()
        .env("HOME", &self.home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        if let Some(dir) = project_dir {
            cmd.env("CLAUDE_PROJECT_DIR", dir);
        }
        let mut child = cmd.spawn().unwrap();
        feed_stdin(&mut child, input.to_string().as_bytes());
        let out = child.wait_with_output().unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        if stdout.is_empty() {
            return Got::Allow;
        }
        let answer: Value = serde_json::from_str(&stdout).unwrap();
        let specific = &answer["hookSpecificOutput"];
        let reason = specific["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .to_string();
        match specific["permissionDecision"].as_str() {
            Some("deny") => Got::Deny(reason),
            Some("ask") => Got::Ask(reason),
            other => panic!("unexpected decision {other:?}: {stdout}"),
        }
    }

    fn input(command: &str, cwd: &Path) -> Value {
        json!({"session_id": "s", "hook_event_name": "PreToolUse", "tool_name": "Bash",
               "tool_use_id": "t1", "tool_input": {"command": command}, "cwd": cwd})
    }

    /// One Bash call of a session in the project.
    fn bash(&self, command: &str) -> Got {
        self.hook(&self.project, &Self::input(command, &self.project), None)
    }

    /// The engine log of the project, in the project folder or in its HOME folder.
    fn log(&self) -> String {
        [
            moai_cli::state_root::path(&self.project, "receipts/hook-engine.jsonl"),
            moai_cli::home_root::path(&self.home).join("projects/demo/receipts/hook-engine.jsonl"),
        ]
        .iter()
        .map(|log| fs::read_to_string(log).unwrap_or_default())
        .collect()
    }

    /// The `would_block` lines of this rule.
    fn would_block(&self) -> Vec<Value> {
        self.log()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|line| line["kind"] == "would_block" && line["rule"] == RULE)
            .collect()
    }
}

/// Every folder and file below `root` with the file bytes.
fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut seen = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                seen.insert(path.clone(), Vec::new());
                folders.push(path);
            } else {
                seen.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    seen
}

/// The refusal sentence of the rule, taken from the plainest refused call; it shows the slot
/// command.
fn refusal(world: &World) -> String {
    let got = world.bash("cargo test");
    let Got::Deny(reason) = got else {
        panic!("enforce denies a bare `cargo test`, got {got:?}");
    };
    for shown in SHOWN {
        assert!(reason.contains(shown), "{shown:?} not in {reason:?}");
    }
    reason
}

/// Every line is refused by this rule's sentence under `enforce`.
fn assert_caught(lines: &[&str]) {
    let world = World::new(Some("enforce"));
    let want = Got::Deny(refusal(&world));
    let missed: Vec<String> = lines
        .iter()
        .filter_map(|line| {
            let got = world.bash(line);
            (got != want).then(|| format!("{line:?} -> {got:?}"))
        })
        .collect();
    assert!(missed.is_empty(), "not caught:\n{}", missed.join("\n"));
}

/// Every line goes through under `enforce` and leaves no line under `observe`. The control calls
/// show that both worlds judge a bare run, so a silent answer means something.
fn assert_silent(lines: &[&str]) {
    let enforce = World::new(Some("enforce"));
    let observe = World::new(Some("observe"));
    refusal(&enforce);
    let mut wrong = Vec::new();
    for line in lines {
        let got = enforce.bash(line);
        if got != Got::Allow {
            wrong.push(format!("enforce {line:?} -> {got:?}"));
        }
        let got = observe.bash(line);
        if got != Got::Allow {
            wrong.push(format!("observe {line:?} -> {got:?}"));
        }
        if !observe.would_block().is_empty() {
            wrong.push(format!("recorded by {line:?}"));
            break;
        }
    }
    assert!(wrong.is_empty(), "not silent:\n{}", wrong.join("\n"));
    observe.bash("cargo test");
    assert_eq!(observe.would_block().len(), 1, "the control is recorded");
}

// guard: observe is the default and records exactly one line for a call it lets through
#[test]
fn observe_by_default_lets_the_call_through_and_records_one_would_block_line() {
    for mode in [None, Some("observe"), Some("yes"), Some("Enforce")] {
        // A continued line is read three ways by the engine and still leaves one line.
        for command in ["cargo test", "cargo \\\n test"] {
            let world = World::new(mode);
            assert_eq!(world.bash(command), Got::Allow, "{mode:?} {command:?}");
            let lines = world.would_block();
            assert_eq!(lines.len(), 1, "{mode:?} {command:?}: {}", world.log());
            assert_eq!(lines[0]["host"], "claude", "{}", lines[0]);
            for key in ["session", "call", "unix_ms", "reason"] {
                assert!(!lines[0][key].is_null(), "{key}: {}", lines[0]);
            }
        }
    }
}

// guard: off judges nothing and writes no file
#[test]
fn off_answers_nothing_and_writes_no_file() {
    let world = World::new(Some("off"));
    let root = world.project.parent().unwrap();
    let before = tree(root);
    for command in HEAVY {
        assert_eq!(world.bash(command), Got::Allow, "{command}");
    }
    assert_eq!(tree(root), before);
    // The control: the same call is recorded when the mode is not off.
    let control = World::new(Some("observe"));
    control.bash("cargo test");
    assert_eq!(control.would_block().len(), 1);
}

// guard: enforce is a deny, not a question, for all four subcommands, in every permission mode
#[test]
fn enforce_denies_each_heavy_subcommand_with_one_fixed_sentence() {
    assert_caught(&HEAVY);
    let world = World::new(Some("enforce"));
    let want = Got::Deny(refusal(&world));
    let mut input = World::input("cargo build", &world.project);
    input["permission_mode"] = json!("bypassPermissions");
    assert_eq!(world.hook(&world.project, &input, None), want);
    assert!(world.would_block().is_empty(), "{}", world.log());
    assert!(world.log().contains("\"kind\":\"deny\""), "{}", world.log());
}

// guard: neither the refusal nor the log repeats any part of the input
#[test]
fn the_refusal_and_the_log_never_repeat_the_input() {
    let command = "TOKEN_SECRETWORD=hunter2 cargo test --features SECRETWORD -- SECRETWORD_filter";
    let enforce = World::new(Some("enforce"));
    let plain = refusal(&enforce);
    assert_eq!(enforce.bash(command), Got::Deny(plain));
    let observe = World::new(None);
    assert_eq!(observe.bash(command), Got::Allow);
    assert_eq!(observe.would_block().len(), 1);
    for log in [enforce.log(), observe.log()] {
        assert!(
            !log.contains("SECRETWORD") && !log.contains("hunter2"),
            "{log}"
        );
    }
}

// guard: compound commands are followed into every part that runs
#[test]
fn compound_commands_are_caught() {
    assert_caught(&[
        "cd sub && cargo test",
        "cargo fmt --all && cargo clippy",
        "echo start; cargo build",
        "false || cargo nextest run",
        "true\ncargo build",
        "cargo test 2>&1 | tail -20",
        "cargo build &",
        "(cargo test)",
        "{ cargo test; }",
        "if true; then cargo build; fi",
        "for f in a b; do cargo test; done",
        "echo \"$(cargo test)\"",
        "out=`cargo build`",
        "moai heavy-slot-acquire --name a -- cargo test && cargo build",
    ]);
}

// guard: environment prefixes, wrapper programs and cargo's own leading options are passed over
#[test]
fn prefixed_and_wrapped_cargo_is_caught() {
    assert_caught(&[
        "CARGO_INCREMENTAL=0 cargo test",
        "A=1 B=\"$HOME\" cargo build",
        "env CARGO_INCREMENTAL=0 cargo test",
        "env -u RUSTC_WRAPPER cargo build",
        "timeout 600 cargo test",
        "nice -n 5 cargo build",
        "time cargo build",
        "nohup cargo test",
        "command cargo test",
        "~/.cargo/bin/cargo test",
        "'cargo' test",
        "cargo +nightly --locked test",
        "cargo --config net.offline=true build",
        "cargo --color=never -q clippy",
        "cargo test -- --help",
    ]);
}

// SPEC-20261209-kill-guard-remaining AC-5 (REQ-5): a lone `-` after `env` is `-i`, so the cargo it
// runs is read as for `env -i cargo test`; an `env -` that runs no cargo is not a heavy run.
#[test]
fn rest_ac5_a_lone_dash_after_env_does_not_hide_cargo() {
    assert_caught(&[
        "env -i cargo test",
        "env - cargo test",
        "env - A=1 cargo build",
    ]);
    assert_silent(&["env - echo hi", "env - ls"]);
}

// guard: the string a shell is started with is read
#[test]
fn cargo_in_a_shell_string_is_caught() {
    assert_caught(&[
        "sh -c 'cargo test'",
        "bash -lc \"cd sub && cargo clippy\"",
        "zsh -euo pipefail -c 'cargo build'",
        "env A=1 sh -c 'sh -c \"cargo test\"'",
    ]);
}

// guard: a line lease is no slot, so the command it runs is judged
#[test]
fn cargo_after_a_line_lease_is_caught() {
    assert_caught(&[
        "moai card line-lease C-1 --generation 1 --path src/lib.rs -- cargo test",
        "moai card line-lease \"$CARD\" --generation \"$G\" --path a -- env A=1 cargo build",
    ]);
}

// guard: only heavy-slot-acquire puts the command inside a slot
#[test]
fn cargo_after_heavy_slot_acquire_passes() {
    assert_silent(&[
        "moai heavy-slot-acquire --name agent-1 --max 2 -- cargo test",
        "moai heavy-slot-acquire --name \"$LANE\" -- cargo build",
        "CARGO_INCREMENTAL=0 moai heavy-slot-acquire --name a -- cargo nextest run",
        "./target/debug/moai heavy-slot-acquire --name a -- cargo clippy",
        "moai heavy-slot-acquire --name a -- sh -c 'cargo build && cargo test'",
        "moai card line-lease C-1 --generation 1 --path a -- moai heavy-slot-acquire --name a -- cargo test",
        "moai heavy-slot-acquire --name a -- moai card line-lease C-1 --generation 1 --path a -- cargo test",
        "sh -c 'moai heavy-slot-acquire --name a -- cargo test'",
    ]);
}

// guard: other cargo calls and text that only mentions a heavy run start none
#[test]
fn other_cargo_calls_and_mentions_pass() {
    assert_silent(&[
        "cargo",
        "cargo --version",
        "cargo -V",
        "cargo --list",
        "cargo fmt --all --check",
        "cargo metadata --format-version 1",
        "cargo tree",
        "cargo help test",
        "cargo test --help",
        "cargo nextest --version",
        "echo cargo test",
        "git commit -m 'run cargo test'",
        "grep -rn \"cargo build\" src",
        "ls # cargo test",
        "cat <<'EOF'\ncargo test\nEOF",
        "command -v cargo",
        "cargobuild test",
        "my-cargo test",
    ]);
}

// guard: a line that cannot be read with certainty is neither refused nor recorded
#[test]
fn a_line_that_cannot_be_read_with_certainty_is_neither_denied_nor_recorded() {
    assert_silent(&[
        "cargo test 'unterminated",
        "cargo test; echo \"open",
        "cargo test; ((i++))",
        "cargo test )",
        "$CARGO test",
        "${CARGO:-cargo} test",
        "/opt/*/cargo test",
        "cargo $SUB",
        "cargo \"$(printf test)\"",
        "case x in cargo) cargo test ;; esac",
        "function f { cargo test; }",
        "run () { cargo test; }",
        "coproc cargo test",
        "cargo --unknown-option test",
        "env -S 'cargo test'",
        "nice --odd cargo test",
        "bash $FLAGS -c 'cargo test'",
        "sh -c \"cargo test $FILTER\"",
        "cargo build; sh -c 'echo \"'",
    ]);
}

// guard: the size and nesting bounds hold at their edges
#[test]
fn the_reading_bounds_hold_at_their_edges() {
    let head = "cargo test ";
    let at_size = format!("{head}{}", "x".repeat(MAX_BYTES - head.len()));
    let over_size = format!("{at_size}x");
    let nest = |levels: usize| {
        format!(
            "{}cargo test{}",
            "echo $(".repeat(levels),
            ")".repeat(levels)
        )
    };
    assert_eq!(at_size.len(), MAX_BYTES);
    assert_caught(&[&at_size, &nest(MAX_DEPTH)]);
    assert_silent(&[&over_size, &nest(MAX_DEPTH + 1), ""]);
}

// guard: an existing refusal or confirmation keeps its answer
#[test]
fn an_existing_deny_or_confirmation_keeps_its_answer() {
    let enforce = World::new(Some("enforce"));
    let observe = World::new(Some("observe"));
    let ours = refusal(&enforce);

    let denied = "cargo test && git push --force origin main";
    let want = enforce.bash("git push --force origin main");
    assert!(matches!(want, Got::Deny(_)), "{want:?}");
    assert_ne!(want, Got::Deny(ours));
    assert_eq!(enforce.bash(denied), want);
    assert_eq!(observe.bash(denied), want);
    assert!(
        observe.would_block().is_empty(),
        "a denied call records nothing: {}",
        observe.log()
    );

    let asked = "git reset --hard && cargo test";
    let want = enforce.bash("git reset --hard");
    assert!(matches!(want, Got::Ask(_)), "{want:?}");
    assert_eq!(enforce.bash(asked), want);
    assert_eq!(observe.bash(asked), want);
    assert_eq!(observe.would_block().len(), 1, "{}", observe.log());
}

// guard: the rule does nothing outside a MoAI project or for another tool
#[test]
fn outside_a_moai_project_and_for_another_tool_nothing_happens() {
    let world = World::new(Some("enforce"));
    let want = Got::Deny(refusal(&world));
    let outside = World::input("cargo test", &world.plain);
    assert_eq!(world.hook(&world.plain, &outside, None), Got::Allow);
    // The project is `CLAUDE_PROJECT_DIR`, or else the hook's working folder.
    let inside = World::input("cargo test", &world.project);
    assert_eq!(
        world.hook(&world.project, &inside, Some(&world.plain)),
        Got::Allow
    );
    assert_eq!(
        world.hook(&world.plain, &outside, Some(&world.project)),
        want
    );
    let mut other = World::input("cargo test", &world.project);
    other["tool_name"] = json!("Monitor");
    assert_eq!(world.hook(&world.project, &other, None), Got::Allow);
}
