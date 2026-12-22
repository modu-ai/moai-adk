//! Claude Opus 5.6 and Claude Sonnet 5.6 in the model choice: both ids are offered with the five
//! efforts, can be saved and are passed to the host unchanged; the default choice and the earlier
//! rows stay as they were; and moai sends no setting that turns thinking off or sets a thinking
//! budget, which both models refuse (https://platform.claude.com/docs/en/about-claude/models/overview,
//! read 2026-12-22). No real host and no API request is used: every launch is a `--dry-run` with a
//! temporary HOME and a temporary git project.

mod common;

use common::CleanEnv;
use moai_cli::model_effort_settings::{
    self as settings, default_choice, launch_default_choice, launcher_default, resolve,
    saved_choice, supported, unsupported_entries, with_choice, Source,
};
use moai_cli::statusline::segments::shorten_model_name;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const NEW_IDS: [&str; 2] = ["claude-opus-5-6", "claude-sonnet-5-6"];
const FIVE: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

// ---- the table ----

#[test]
fn both_new_ids_are_offered_with_the_five_efforts() {
    let rows = supported("claude").unwrap();
    for id in NEW_IDS {
        let row = rows
            .iter()
            .find(|row| row.id == id)
            .unwrap_or_else(|| panic!("{id} is not in the claude table"));
        assert_eq!(row.efforts, FIVE, "{id}");
    }
    let question = moai_cli::model_effort_questions::model_question("claude").unwrap();
    for id in NEW_IDS {
        assert!(
            question.options.iter().any(|option| option.value == id),
            "the question screen does not offer {id}"
        );
    }
}

#[test]
fn a_new_id_is_written_read_back_and_resolved_at_every_effort() {
    for id in NEW_IDS {
        for effort in FIVE {
            for role in ["leader", "agent"] {
                let saved = with_choice(&Map::new(), "claude", role, id, effort)
                    .unwrap_or_else(|e| panic!("{id} {effort} {role}: {e}"));
                assert_eq!(
                    unsupported_entries(&saved).unwrap(),
                    Vec::<String>::new(),
                    "{id} {effort} {role}"
                );
                let choice = saved_choice(&saved, "claude", role).unwrap();
                assert_eq!(
                    (choice.model.as_str(), choice.effort.as_str()),
                    (id, effort)
                );
                let (resolved, source) = resolve("claude", role, Some(&saved)).unwrap();
                assert_eq!(resolved, choice);
                assert_eq!(source, Source::Saved);
            }
        }
    }
}

#[test]
fn the_defaults_and_the_earlier_rows_are_unchanged() {
    for (tool, role, model, effort) in [
        ("claude", "leader", "claude-opus-5-5", "medium"),
        ("claude", "agent", "claude-sonnet-5-5", "high"),
        ("glm", "leader", "zai/glm-5.4[1m]", "medium"),
        ("glm", "agent", "zai/glm-5.3-flash", "max"),
    ] {
        let choice = default_choice(tool, role).unwrap();
        assert_eq!(
            (choice.model.as_str(), choice.effort.as_str()),
            (model, effort),
            "{tool} {role}"
        );
    }
    let launch = launcher_default("claude");
    assert_eq!(
        (launch.model.as_str(), launch.effort.as_str()),
        ("opus", "medium")
    );
    assert_eq!(
        launch_default_choice("claude").unwrap().model,
        "claude-opus-5-5"
    );

    // The earlier rows keep their place, so a numbered answer on the question screen still names
    // the same model.
    let claude: Vec<(&str, &[&str])> = supported("claude")
        .unwrap()
        .iter()
        .map(|row| (row.id, row.efforts))
        .collect();
    let earlier: [(&str, &[&str]); 4] = [
        ("claude-opus-5-5", &FIVE),
        ("claude-sonnet-5-5", &FIVE),
        ("claude-haiku-5-5", &FIVE),
        ("claude-fable-5-2", &FIVE),
    ];
    assert_eq!(&claude[..4], &earlier[..]);
    assert_eq!(
        claude[4..].iter().map(|row| row.0).collect::<Vec<_>>(),
        NEW_IDS
    );
    let glm: Vec<&str> = supported("glm").unwrap().iter().map(|row| row.id).collect();
    assert_eq!(glm, ["zai/glm-5.4[1m]", "zai/glm-5.3", "zai/glm-5.3-flash"]);
    assert_eq!(settings::TOOLS, ["claude", "glm"]);
}

// ---- the launcher ----

struct Fixture {
    project: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let project = tempfile::tempdir().unwrap();
        assert!(common::git::command()
            .args(["init", "-q"])
            .current_dir(project.path())
            .status()
            .unwrap()
            .success());
        Fixture {
            project,
            home: tempfile::tempdir().unwrap(),
        }
    }

    /// `moai <args>` with a clean environment whose HOME is the temporary one; PATH holds only
    /// git, so no host program is found or started.
    fn moai(&self, args: &[&str]) -> Output {
        let git_dir = common::git::git_executable()
            .parent()
            .expect("the resolved git executable has a parent directory")
            .to_path_buf();
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.args(args)
            .current_dir(self.project.path())
            .clean_env()
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real")
            .env("PATH", git_dir);
        if cfg!(windows) {
            if let Some(root) = std::env::var_os("SystemRoot") {
                cmd.env("SystemRoot", root);
            }
        }
        cmd.output().unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        let out = self.moai(args);
        assert!(
            out.status.success(),
            "{args:?}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }

    /// The argv and the environment variable names a launch would use.
    fn dry(&self, args: &[&str]) -> (Vec<String>, Vec<String>) {
        let mut full = args.to_vec();
        full.push("--dry-run");
        let shown = self.json(&full);
        (
            serde_json::from_value(shown["argv"].clone()).unwrap(),
            serde_json::from_value(shown["env_keys"].clone()).unwrap(),
        )
    }

    fn saved_models(&self) -> Value {
        let path = moai_cli::home_root::path(self.home.path()).join("config/launcher.yaml");
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let root: Value = serde_json::from_str(&text).unwrap();
        root["launcher"]["models"]["claude"].clone()
    }
}

fn has_pair(argv: &[String], flag: &str, value: &str) -> bool {
    argv.windows(2).any(|w| w[0] == flag && w[1] == value)
}

/// `config models` saves the pair for both roles, and the launches of both roles pass it to the
/// host as given.
#[test]
fn a_saved_new_id_reaches_the_host_argv_for_both_roles_at_every_effort() {
    let fx = Fixture::new();
    for id in NEW_IDS {
        for effort in FIVE {
            let pair = format!("{id}:{effort}");
            fx.json(&[
                "config", "models", "--tool", "claude", "--leader", &pair, "--agent", &pair,
            ]);
            let saved = fx.saved_models();
            for role in ["leader", "agent"] {
                assert_eq!(
                    saved[role],
                    json!({"model": id, "effort": effort}),
                    "{role}"
                );
            }
            for launch in [&["cc"][..], &["cc", "-a"][..]] {
                let (argv, _) = fx.dry(launch);
                assert!(has_pair(&argv, "--model", id), "{launch:?}: {argv:?}");
                assert!(has_pair(&argv, "--effort", effort), "{launch:?}: {argv:?}");
            }
        }
    }
}

// ---- thinking is never turned off or budgeted by moai ----

/// The names a thinking switch or budget goes under: the host flags and variables, the settings
/// key and the API fields.
const THINKING_CONTROLS: [&str; 8] = [
    "--thinking",
    "--max-thinking-tokens",
    "MAX_THINKING_TOKENS",
    "DISABLE_THINKING",
    "DISABLE_ADAPTIVE_THINKING",
    "alwaysThinkingEnabled",
    "budget_tokens",
    "between_tools",
];

fn thinking_controls_in(text: &str) -> Vec<&'static str> {
    THINKING_CONTROLS
        .iter()
        .copied()
        .filter(|name| text.contains(name))
        .collect()
}

#[test]
fn a_launch_with_a_new_id_carries_no_thinking_control() {
    let fx = Fixture::new();
    fx.json(&[
        "config",
        "models",
        "--tool",
        "claude",
        "--leader",
        "claude-opus-5-6:medium",
        "--agent",
        "claude-sonnet-5-6:low",
    ]);
    for launch in [&["cc"][..], &["cc", "-a"][..]] {
        let (argv, env_keys) = fx.dry(launch);
        let all = format!("{} {}", argv.join(" "), env_keys.join(" "));
        assert_eq!(thinking_controls_in(&all), Vec::<&str>::new(), "{all}");
    }
}

fn shipped_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            shipped_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// No source file of moai and no shipped configuration or script names a thinking switch or
/// budget, so no path of moai can send one. Markdown is prose and is not read.
#[test]
fn no_shipped_code_or_configuration_names_a_thinking_control() {
    // The matcher finds each name, so an empty result below is a finding, not a blind spot.
    assert_eq!(
        thinking_controls_in(&THINKING_CONTROLS.join(" ")),
        THINKING_CONTROLS
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["src", "skills", "agents", "templates", "assets", "install"] {
        shipped_files(&root.join(dir), &mut files);
    }
    let code: Vec<&PathBuf> = files
        .iter()
        .filter(|path| {
            matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("rs" | "json" | "toml" | "yaml" | "yml" | "sh" | "ps1" | "js" | "ts")
            )
        })
        .collect();
    assert!(code.len() > 200, "too few files read: {}", code.len());
    let found: Vec<String> = code
        .iter()
        .flat_map(|path| {
            let text = String::from_utf8_lossy(&fs::read(path).unwrap()).into_owned();
            thinking_controls_in(&text)
                .into_iter()
                .map(move |name| format!("{}: {name}", path.display()))
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
}

// ---- the status line ----

#[test]
fn the_status_line_names_the_new_models() {
    assert_eq!(shorten_model_name("claude-opus-5-6"), "Opus 5.6");
    assert_eq!(shorten_model_name("claude-sonnet-5-6"), "Sonnet 5.6");
}

/// The built program, given only the model id by the host.
#[cfg(unix)]
#[test]
fn a_render_with_only_the_new_id_shows_the_short_name() {
    use std::io::Write;
    use std::process::Stdio;
    for (id, shown) in [
        ("claude-opus-5-6", "Opus 5.6"),
        ("claude-sonnet-5-6", "Sonnet 5.6"),
    ] {
        let home = common::home::TempHome::new();
        let project = home.project("demo");
        let mut cmd = home.command(&["statusline", "--render-budget-ms", "3600000"]);
        cmd.current_dir(&project)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        let stdin = json!({"session_id": "s-56", "cwd": project, "model": {"id": id}});
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains(shown), "{id}: {text}");
    }
}
