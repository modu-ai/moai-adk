//! SPEC-20261210-v3-e2e (AC-1, AC-2): a v3 (Go edition) user goes to v4 from the start, with the
//! real v4 binary in a temporary HOME and a temporary project. The order is the one a user
//! meets:
//!
//! 1. the v3 world: a fake v3 `moai` first on PATH, the v3 skill and `user-assets.json`, a
//!    `moai mcp-server` entry, a v3 project;
//! 2. the real `install/install.sh` against a `file://` release;
//! 3. the user step: `moai update --json`, one printed confirm at a time with a new preview
//!    between them (every token is read from the preview, none is typed);
//! 4. the project step: `moai project-update-plan` walked to `all_unchanged`, each step run as
//!    printed;
//! 5. the end state: no hook, status line or MCP entry reaches the v3 binary, the v4 `moai` is
//!    first on PATH, the user's data is still there;
//! 6. one revert of the printed undo order, then the `git-hooks-revert` the user step printed:
//!    every file the v3 manifest recorded is byte for byte as v3 deployed it, and so are the v3
//!    `pre-push` hook and its hash file.
//!
//! Four groups of assertions follow the fixes of the migration cards: C-948 (the v3 skill folder
//! is replaced, the advice `moai update` prints is accepted and the installer does not call a
//! blocked host up to date), C-949 (the v3 `moai mcp-server` entry in `~/.claude.json` and in a
//! project `.mcp.json` is retired through the printed command), C-950 (a project without a
//! usable manifest reaches `all_unchanged`) and C-1079 (the user step replaces the v3 `pre-push`
//! hook and prints the command that brings it back). They are collected, so the rest of the
//! sequence still runs and the failure lists every one of them. Every other step fails at once,
//! with its command, exit code and both streams.
//!
//! Nothing of the real HOME, `~/.claude`, `~/.moai`, the network or the host `moai` is read or
//! written (see `tests/common/v3_world.rs`).

#![cfg(unix)]

mod common;
#[path = "common/v3_world.rs"]
mod v3_world;

use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::Path};
use v3_world::{ManifestMode, Ran, V3World, PLACEHOLDER, REF, V3_SKILL_TEXT, V3_VERSION_LINE};

/// More rounds than any shape needs; a loop that reaches it has a cycle.
const MAX_ROUNDS: usize = 20;

/// Assertions on what each migration card fixed. A failed one is collected here with the card it
/// belongs to, so one run shows every broken step; [`Pending::finish`] fails the test with all
/// of them.
#[derive(Default)]
struct Pending(Vec<String>);

impl Pending {
    fn expect(&mut self, card: &str, holds: bool, what: impl FnOnce() -> String) {
        if !holds {
            self.0.push(format!("[{card}] {}", what()));
        }
    }

    fn finish(self) {
        assert!(
            self.0.is_empty(),
            "{} migration assertion(s) failed:\n{}",
            self.0.len(),
            self.0.join("\n")
        );
    }
}

/// The world, or `None` with the reason on a machine that cannot build it (`not_run`).
fn world(mode: ManifestMode) -> Option<V3World> {
    match V3World::build(mode) {
        Ok(w) => Some(w),
        Err(why) => {
            eprintln!("not_run: {why}");
            None
        }
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

/// The bytes of the v3 `pre-push` hook and of the hash file v3 keeps beside it.
fn hook_files(w: &V3World) -> [Option<Vec<u8>>; 2] {
    [".git/hooks/pre-push", ".git/hooks/.moai-pre-push.sha256"].map(|rel| w.project_file(rel))
}

/// What the user step left to take back.
struct UserStep {
    /// The hook files as v3 wrote them.
    v3_hooks: [Option<Vec<u8>>; 2],
    /// The `git-hooks-revert` commands the confirms printed.
    hooks_revert: Vec<String>,
}

/// Steps 1 to 3: the v3 start, the installer and the user step.
fn user_side(w: &V3World, pending: &mut Pending) -> UserStep {
    let v3_hooks = hook_files(w);
    assert!(v3_hooks.iter().all(Option::is_some), "the v3 hook files");

    // 1. The v3 start: the fake v3 `moai` answers first.
    let v3 = w.run("v3-version", &["moai", "--version"]).ok();
    assert_eq!(first_line(&v3.stdout), V3_VERSION_LINE, "{}", v3.report());
    assert_eq!(w.first_moai().as_deref(), Some(w.v3_binary().as_path()));

    // 2. The real installer.
    let installed = w.install().ok();
    assert_v4_first_on_path(w);
    let skill = w
        .home_file(".claude/skills/moai/SKILL.md")
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    // C-948: A host that is still blocked is not "up to date".
    pending.expect(
        "C-948",
        !(skill.contains(V3_SKILL_TEXT)
            && installed
                .text()
                .contains("already installed and up to date")),
        || {
            format!(
                "the installer says the skill is already installed and up to date while \
                 ~/.claude/skills/moai/SKILL.md is still the v3 file:\n{}",
                installed.text()
            )
        },
    );

    // C-948 (criterion 4): The conversation language is recorded
    // without a warning although the home still holds the v3 files at that point.
    pending.expect(
        "C-948",
        !installed
            .text()
            .contains("Could not record the conversation language"),
        || {
            format!(
                "the installer could not record the conversation language:\n{}",
                installed.text()
            )
        },
    );

    // 3. The user step.
    let mut hooks_revert = Vec::new();
    update_confirms(w, pending, &mut hooks_revert);
    let skill = w
        .home_file(".claude/skills/moai/SKILL.md")
        .unwrap_or_default();
    let v4_skill = fs::read(v3_world::repo("skills/moai/SKILL.md")).unwrap();
    // C-948: After the printed confirms the skill is the v4 one.
    pending.expect("C-948", skill == v4_skill, || {
        format!(
            "~/.claude/skills/moai/SKILL.md is not the v4 skill after the confirms the preview \
             printed (it holds the v3 text: {})",
            String::from_utf8_lossy(&skill).contains(V3_SKILL_TEXT)
        )
    });
    UserStep {
        v3_hooks,
        hooks_revert,
    }
}

/// The `moai` a user runs now is the installed v4 one, and says so.
fn assert_v4_first_on_path(w: &V3World) {
    let first = w.first_moai().expect("a moai on PATH");
    let installed = w
        .home
        .join(".moai/versions")
        .join(&w.version)
        .join("bin/moai");
    assert_eq!(
        fs::canonicalize(&first).unwrap(),
        fs::canonicalize(&installed).unwrap(),
        "the first moai on PATH is {} and not the installed v4",
        first.display()
    );
    let said = w.run("v4-version", &["moai", "--version"]).ok();
    assert_eq!(
        first_line(&said.stdout),
        w.v4_version_line,
        "{}",
        said.report()
    );
    assert_ne!(first_line(&said.stdout), V3_VERSION_LINE);
}

/// Every `apply_flag` text the preview prints, as the words of one flag and its token.
fn printed_flags(v: &Value, out: &mut Vec<Vec<String>>) {
    match v {
        Value::Object(map) => {
            for (key, value) in map {
                match (key.as_str(), value.as_str()) {
                    ("apply_flag", Some(text)) => {
                        out.push(text.split_whitespace().map(String::from).collect())
                    }
                    _ => printed_flags(value, out),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|i| printed_flags(i, out)),
        _ => {}
    }
}

/// The confirms a preview advises, in the order a user takes them: a host replacement together
/// with the plan digest, the plan digest alone, then every other printed flag.
fn printed_advice(result: &Value) -> Vec<Vec<String>> {
    let digest: Vec<String> = result["confirm_with"]
        .as_str()
        .map(|text| {
            let words: Vec<&str> = text.split_whitespace().collect();
            let at = words.iter().position(|w| *w == "--confirm");
            at.and_then(|i| {
                words
                    .get(i + 1)
                    .map(|d| vec!["--confirm".into(), (*d).into()])
            })
            .unwrap_or_default()
        })
        .unwrap_or_default();
    let mut flags = Vec::new();
    printed_flags(result, &mut flags);
    let (backup, other): (Vec<_>, Vec<_>) = flags
        .into_iter()
        .partition(|f| f.first().is_some_and(|w| w == "--confirm-backup-replace"));
    let mut advice = Vec::new();
    for flag in backup {
        advice.push([digest.clone(), flag].concat());
    }
    if !digest.is_empty() {
        advice.push(digest);
    }
    advice.extend(other);
    advice
}

/// The user step: preview, take the first printed confirm not taken yet, preview again, until
/// the preview advises nothing new. The `git-hooks-revert` commands the confirms print are added
/// to `hooks_revert`.
fn update_confirms(w: &V3World, pending: &mut Pending, hooks_revert: &mut Vec<String>) {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for round in 0..MAX_ROUNDS {
        let preview = w
            .run(
                &format!("update-preview-{round}"),
                &["moai", "update", "--json"],
            )
            .ok()
            .result();
        let Some(next) = printed_advice(&preview)
            .into_iter()
            .find(|a| !taken.contains(&a.join(" ")))
        else {
            follow_go_mcp(w, &preview);
            return;
        };
        taken.insert(next.join(" "));
        let mut argv = vec!["moai", "update", "--json"];
        argv.extend(next.iter().map(String::as_str));
        let ran = w.run(&format!("update-confirm-{round}"), &argv);
        if next.iter().any(|word| word == "--confirm-backup-replace") {
            // C-948: The flag the preview advises is accepted.
            pending.expect("C-948", ran.succeeded(), || {
                format!(
                    "`moai update` does not take the advised flag:\n{}",
                    ran.report()
                )
            });
        } else {
            let ran = ran.ok();
            assert_eq!(ran.json()["ok"], json!(true), "{}", ran.report());
            if let Some(revert) = ran.result()["revert"]["git_hooks"].as_str() {
                hooks_revert.push(revert.to_string());
            }
        }
    }
    panic!("the user step advised new confirms for {MAX_ROUNDS} rounds: {taken:?}");
}

/// The `go_mcp` part of the last `moai update` preview: when it prints a `go-mcp-apply` command
/// for the user-scope `~/.claude.json`, run it as printed (only the permission reference the
/// command asks for is filled in), the way the person follows the advice.
fn follow_go_mcp(w: &V3World, preview: &Value) {
    let Some(printed) = preview["go_mcp"]["command"].as_str() else {
        return;
    };
    let words: Vec<String> = printed
        .split_whitespace()
        .map(|word| {
            if word == "<permission-reference>" {
                REF.to_string()
            } else {
                word.to_string()
            }
        })
        .collect();
    let argv: Vec<&str> = words.iter().map(String::as_str).collect();
    assert_eq!(
        argv.first(),
        Some(&"moai"),
        "the printed command: {printed}"
    );
    w.run("go-mcp-apply-user", &argv).ok();
}

fn steps_of(plan: &Value) -> Vec<&Value> {
    plan["phases"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["steps"].as_array().unwrap())
        .collect()
}

/// The steps that still want something: neither `unchanged`, `skip` nor `optional`.
fn open_steps(plan: &Value) -> String {
    steps_of(plan)
        .into_iter()
        .filter(|s| !matches!(s["state"].as_str(), Some("unchanged" | "skip" | "optional")))
        .map(|s| {
            let mut text = s.to_string();
            text.truncate(400);
            text
        })
        .collect::<Vec<_>>()
        .join("\n  ")
}

/// What the project step did.
struct Walked {
    /// Each applied step with the `result` it printed, in order.
    applied: Vec<(String, Value)>,
    /// The plan that ended the walk.
    last: Value,
    /// Why the walk stopped before `all_unchanged`, when it did.
    stuck: Option<String>,
}

impl Walked {
    fn applied(&self, step: &str) -> Option<&Value> {
        self.applied.iter().find(|(n, _)| n == step).map(|(_, r)| r)
    }
}

/// Runs the command a step prints, exactly as printed: argv and stdin, the one permission
/// placeholder filled. A word a person must answer (`<warning-confirmation>`) is never typed.
fn run_printed(w: &V3World, label: &str, step: &Value) -> Ran {
    let argv: Vec<&str> = step["apply"]["argv"]
        .as_array()
        .unwrap_or_else(|| panic!("the step prints a command: {step}"))
        .iter()
        .map(|word| word.as_str().unwrap())
        .map(|word| if word == PLACEHOLDER { REF } else { word })
        .collect();
    assert_eq!(argv[0], "moai", "{argv:?}");
    assert!(
        argv.iter().all(|word| !word.starts_with('<')),
        "a placeholder is left in {argv:?}"
    );
    let stdin = match &step["apply"]["stdin"] {
        Value::Null => None,
        value => Some(serde_json::to_vec(value).unwrap()),
    };
    w.run_in(label, &w.project, &argv, stdin.as_deref())
}

/// The profile the `/moai project` interview writes: detect the facts, plan, apply.
fn write_profile(w: &V3World) {
    let proj = w.project.to_str().unwrap();
    let detect = w
        .run("project-detect", &["moai", "project-detect", proj])
        .ok()
        .result();
    let profile = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "detected": detect["detected"],
    });
    let plan = w
        .run_stdin(
            "project-plan",
            &["moai", "project-plan", proj],
            &serde_json::to_vec(&profile).unwrap(),
        )
        .ok()
        .result();
    let digest = plan["plan_digest"].as_str().unwrap();
    w.run_stdin(
        "project-apply",
        &[
            "moai",
            "project-apply",
            proj,
            "--plan-digest",
            digest,
            "--permission-reference",
            REF,
        ],
        &serde_json::to_vec(&plan).unwrap(),
    )
    .ok();
}

/// Step 4: the loop of the UPDATE flow. Each round reads the plan, takes the first step that
/// prints a command and runs it as printed; when no step prints one and the profile is still a
/// decision, the profile is written the way the interview does; it ends at `all_unchanged`.
fn walk_project(w: &V3World) -> Walked {
    let proj = w.project.to_str().unwrap();
    let mut applied = Vec::new();
    let mut profiled = false;
    for round in 0..MAX_ROUNDS {
        let plan = w
            .run(
                &format!("project-plan-{round}"),
                &["moai", "project-update-plan", proj],
            )
            .ok()
            .result();
        if plan["all_unchanged"] == json!(true) {
            return Walked {
                applied,
                last: plan,
                stuck: None,
            };
        }
        let printed = steps_of(&plan).into_iter().find(|s| s["apply"].is_object());
        if let Some(step) = printed {
            let name = step["step"].as_str().unwrap().to_string();
            let ran = run_printed(w, &format!("apply-{round}-{name}"), step).ok();
            applied.push((name, ran.result()));
            continue;
        }
        // A leftover the update itself cannot decide (an earlier-generation folder it did not
        // remove) is a question to the user; the user's answer here is the printed remove
        // command.
        let leftover = plan["leftovers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|item| item["action"].is_array());
        if let Some(item) = leftover {
            let pseudo = json!({ "apply": { "argv": item["action"] } });
            let ran = run_printed(w, &format!("leftover-{round}"), &pseudo).ok();
            applied.push(("leftover".to_string(), ran.result()));
            continue;
        }
        let profile_open = steps_of(&plan)
            .into_iter()
            .any(|s| s["step"] == "profile" && s["state"] == "needs_decision");
        if profile_open && !profiled {
            write_profile(w);
            profiled = true;
            continue;
        }
        let why = format!(
            "no step prints a command and all_unchanged is not true; open steps:\n  {}",
            open_steps(&plan)
        );
        return Walked {
            applied,
            last: plan,
            stuck: Some(why),
        };
    }
    panic!("the project step did not end in {MAX_ROUNDS} rounds");
}

/// Every command a settings file runs: each hook handler (command and arguments) and the two
/// status lines.
fn settings_commands(settings: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for entries in settings["hooks"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        for entry in entries.as_array().into_iter().flatten() {
            for handler in entry["hooks"].as_array().into_iter().flatten() {
                let mut words = vec![handler["command"].as_str().unwrap_or_default().to_string()];
                for arg in handler["args"].as_array().into_iter().flatten() {
                    words.push(arg.as_str().unwrap_or_default().to_string());
                }
                out.push(words.join(" "));
            }
        }
    }
    for key in ["statusLine", "subagentStatusLine"] {
        if let Some(command) = settings[key]["command"].as_str() {
            out.push(command.to_string());
        }
    }
    out
}

/// The `mcpServers.moai` entry of an MCP file as one text (`command args…`), when there is one.
fn moai_mcp_entry(file: &Value) -> Option<String> {
    let entry = &file["mcpServers"]["moai"];
    entry.is_object().then(|| {
        let mut words = vec![entry["command"].as_str().unwrap_or_default().to_string()];
        for arg in entry["args"].as_array().into_iter().flatten() {
            words.push(arg.as_str().unwrap_or_default().to_string());
        }
        words.join(" ")
    })
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Step 5 (REQ-2): after the whole sequence nothing reaches the v3 binary, the v4 `moai` is
/// first on PATH and the user's data is where the user left it.
fn assert_end_state(w: &V3World, pending: &mut Pending) {
    assert_v4_first_on_path(w);

    let settings = read_json(&w.project.join(".claude/settings.json"))
        .expect("the project has a readable .claude/settings.json at the end");
    let commands = settings_commands(&settings);
    assert!(
        !commands.is_empty(),
        "the settings run no hook or status line: {settings}"
    );
    let v3_dir = w.v3_bin_dir.to_str().unwrap();
    for command in &commands {
        assert!(
            !command.contains(v3_dir),
            "{command} names the v3 binary folder"
        );
        assert!(
            !command.contains("mcp-server"),
            "{command} calls `moai mcp-server`"
        );
        // The v3 scripts call `moai hook <event>` and `moai statusline` of the Go binary.
        assert!(
            !command.contains("hooks/moai/handle-") && !command.contains("status_line.sh"),
            "{command} still runs a v3 script"
        );
    }
    assert!(
        commands.iter().any(|c| c.contains("moai statusline")),
        "no status line runs `moai statusline`: {commands:?}"
    );

    // The project `.mcp.json` stays with the user's own server, and the v3 entry is gone or no
    // longer `moai mcp-server`.
    let project_mcp = read_json(&w.project.join(".mcp.json"));
    assert!(
        project_mcp
            .as_ref()
            .is_some_and(|v| v["mcpServers"]["context7"].is_object()),
        ".mcp.json is gone or lost the user's server: {project_mcp:?}"
    );
    if let Some(entry) = project_mcp.as_ref().and_then(moai_mcp_entry) {
        assert!(
            !entry.contains("mcp-server"),
            ".mcp.json still runs `{entry}`"
        );
    }

    // C-949: The user-scope entry of `~/.claude.json` is removed or
    // rewritten to a command v4 accepts.
    let user_entry = read_json(&w.home.join(".claude.json"))
        .as_ref()
        .and_then(moai_mcp_entry);
    pending.expect(
        "C-949",
        user_entry
            .as_deref()
            .is_none_or(|e| !e.contains("mcp-server")),
        || {
            format!(
                "~/.claude.json still has mcpServers.moai = `{}`",
                user_entry.clone().unwrap_or_default()
            )
        },
    );

    let moved = w.user_data_not_in_place();
    assert!(moved.is_empty(), "user data is not in place: {moved:?}");
}

/// Step 6 (REQ-3): the printed undo order, once, with the ids the apply results printed, then
/// the hook revert of the user step, which came before it. Every file the v3 manifest recorded
/// and the v3 hook files are byte for byte as v3 wrote them afterwards.
fn revert_once(w: &V3World, walked: &Walked, user: &UserStep, pending: &mut Pending) {
    let order = &walked.last["undo_order"]["steps"];
    let mut digest = String::new();
    let mut ran = Vec::new();
    // The MCP retire has no row in the undo order: its apply result prints its own undo. It runs
    // first, while the state folder that holds its receipt is in place.
    if let Some(printed) = walked
        .applied("go-mcp")
        .and_then(|result| result["next_actions"][0].as_str())
        .and_then(|line| line.strip_prefix("to undo: "))
    {
        let line = printed
            .replace("<ref>", REF)
            .replace("<project>", w.project.to_str().unwrap());
        let words: Vec<&str> = line.split_whitespace().collect();
        w.run("undo-go-mcp", &words).ok();
        ran.push(line);
    }
    for row in order
        .as_array()
        .expect("the final plan prints an undo order")
    {
        let name = row["step"].as_str().unwrap();
        // Only a step that was applied has anything to take back.
        let Some(result) = walked.applied(name) else {
            continue;
        };
        let mut commands: Vec<String> = row["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap().to_string())
            .collect();
        // A hooks step that ran `hooks-apply` printed its own revert in its apply result.
        if let Some(own) = result["revert"].as_str().filter(|_| name == "hooks") {
            commands = vec![own.to_string()];
        }
        let field = |key: &str| result[key].as_str().unwrap_or_default().to_string();
        let fills = [
            ("<receipt of the hooks step>", field("receipt")),
            (
                "<agents_receipt of the project harness step>",
                field("agents_receipt"),
            ),
            ("<receipt of the project harness step>", field("receipt")),
            ("<receipt of the go-residue step>", field("receipt")),
            ("<receipt of the go-settings step>", field("receipt")),
            ("<backup of the go-state step>", field("backup")),
            ("<reference>", REF.to_string()),
            ("<PROJECT>", w.project.to_str().unwrap().to_string()),
        ];
        for command in commands {
            let mut line = command;
            for (placeholder, value) in &fills {
                line = line.replace(placeholder, value);
            }
            line = line.replace("<digest of that plan>", &digest);
            assert!(!line.contains('<'), "a placeholder is left in `{line}`");
            let words: Vec<&str> = line.split_whitespace().collect();
            let out = w.run(&format!("undo-{name}-{}", ran.len()), &words).ok();
            if let Some(d) = out.json()["result"]["plan_digest"].as_str() {
                digest = d.to_string();
            }
            ran.push(line);
        }
    }
    assert!(
        ran.iter().any(|l| l.starts_with("moai go-state-revert ")),
        "the go-state revert did not run: {ran:?}"
    );

    // C-1079: The user step replaced the v3 hook and printed how to bring it back.
    pending.expect(
        "C-1079",
        hook_files(w) != user.v3_hooks && !user.hooks_revert.is_empty(),
        || {
            format!(
                "the user step left nothing to revert in .git/hooks (printed: {:?})",
                user.hooks_revert
            )
        },
    );
    for command in &user.hooks_revert {
        let words: Vec<&str> = command.split_whitespace().collect();
        assert_eq!(words.get(..2), Some(&["moai", "git-hooks-revert"][..]));
        w.run(&format!("undo-git-hooks-{}", ran.len()), &words).ok();
        ran.push(command.clone());
    }
    pending.expect("C-1079", hook_files(w) == user.v3_hooks, || {
        "the v3 pre-push hook or its hash file is not byte for byte as v3 wrote it".to_string()
    });

    let off = w.recorded_files_not_as_deployed();
    assert!(
        off.is_empty(),
        "after the revert, not as v3 deployed it: {off:?}\nran: {ran:#?}"
    );
    assert_eq!(
        w.project_file(".moai/manifest.json"),
        w.manifest_bytes,
        "the manifest is not byte for byte as it was"
    );
    let moved = w.user_data_not_in_place();
    assert!(
        moved.is_empty(),
        "user data is not in place after the revert: {moved:?}"
    );
}

/// AC-1 (REQ-1, REQ-2): a v3 project with a valid manifest goes through the installer, the user
/// step and the project step to `all_unchanged`, and the end state holds.
#[test]
fn v3_to_v4_valid_manifest_reaches_all_unchanged_and_end_state() {
    let Some(w) = world(ManifestMode::Valid) else {
        return;
    };
    let mut pending = Pending::default();
    user_side(&w, &mut pending);
    let walked = walk_project(&w);
    assert!(
        walked.stuck.is_none(),
        "{}",
        walked.stuck.unwrap_or_default()
    );
    assert_end_state(&w, &mut pending);
    pending.finish();
}

/// AC-2 (REQ-3): after the whole sequence one revert of the printed undo order gives the v3
/// project shape back.
#[test]
fn v3_to_v4_revert_restores_the_v3_project_shape() {
    let Some(w) = world(ManifestMode::Valid) else {
        return;
    };
    let mut pending = Pending::default();
    let user = user_side(&w, &mut pending);
    let walked = walk_project(&w);
    assert!(
        walked.stuck.is_none(),
        "{}",
        walked.stuck.unwrap_or_default()
    );
    assert_end_state(&w, &mut pending);
    revert_once(&w, &walked, &user, &mut pending);
    pending.finish();
}

/// The project step of a project whose manifest is not usable: it must end at `all_unchanged`
/// with the user's data kept in place or in a backup.
fn unusable_manifest_ends_unchanged(mode: ManifestMode) {
    let Some(w) = world(mode) else {
        return;
    };
    // The user side is judged by the valid-manifest cases; its red assertions are not this
    // case's business.
    user_side(&w, &mut Pending::default());
    let walked = walk_project(&w);
    let lost = w.user_data_lost();
    assert!(
        lost.is_empty(),
        "user data is nowhere under the project: {lost:?}"
    );
    let mut pending = Pending::default();
    // C-950: The project reaches `all_unchanged` through a backup of
    // the whole `.moai/` folder instead of stopping at a blocked `go-state`.
    pending.expect("C-950", walked.stuck.is_none(), || {
        walked.stuck.clone().unwrap_or_default()
    });
    // C-949: A project `.mcp.json` of exactly the v3 shape is retired
    // even without a manifest, so no `moai mcp-server` entry is left.
    let project_entry = read_json(&w.project.join(".mcp.json"))
        .as_ref()
        .and_then(moai_mcp_entry);
    pending.expect(
        "C-949",
        project_entry
            .as_deref()
            .is_none_or(|e| !e.contains("mcp-server")),
        || {
            format!(
                "the project .mcp.json still has mcpServers.moai = `{}`",
                project_entry.clone().unwrap_or_default()
            )
        },
    );
    pending.finish();
}

/// C-950 shape one: the v3 project has no manifest file.
#[test]
fn v3_to_v4_project_without_manifest_ends_unchanged_and_keeps_user_data() {
    unusable_manifest_ends_unchanged(ManifestMode::Missing);
}

/// C-950 shape two: the manifest file is cut off in the middle of its JSON.
#[test]
fn v3_to_v4_project_with_broken_manifest_ends_unchanged_and_keeps_user_data() {
    unusable_manifest_ends_unchanged(ManifestMode::Broken);
}
