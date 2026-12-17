//! SPEC-20261215-config-models (AC-1 to AC-4): the launcher takes the leader values for `-l` and a
//! launch without a role flag and the agent values for `-a`, from `launcher.models.<tool>.leader`
//! and `.agent` of the user launcher settings file; a flat `{model, effort}` entry serves the
//! leader only (D-2 B), and a saved role entry is taken before a flat value (D-3 A). Every case
//! uses `--dry-run` with a synthetic HOME and a temporary git project; no host is started and no
//! real settings file is read.

#![cfg(unix)]

mod common;

use serde_json::Value;
use std::fs;
use std::process::{Command, Output};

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

    fn config_path(&self) -> std::path::PathBuf {
        moai_cli::home_root::path(self.home.path()).join("config/launcher.yaml")
    }

    fn config(&self, text: &str) {
        let path = self.config_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(common::MOAI_BIN)
            .args(args)
            .arg("--dry-run")
            .current_dir(self.project.path())
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("ZAI_API_KEY")
            .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
            .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real")
            .output()
            .unwrap()
    }

    fn dry(&self, args: &[&str]) -> Value {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }

    /// The model and effort the dry run of `args` passes to the host.
    fn launched(&self, args: &[&str]) -> (String, String) {
        let v = self.dry(args);
        let argv: Vec<String> = serde_json::from_value(v["argv"].clone()).unwrap();
        let value = |flag: &str| {
            let at = argv.iter().position(|a| a == flag);
            argv[at.unwrap_or_else(|| panic!("{args:?}: no {flag}: {argv:?}")) + 1].clone()
        };
        (value("--model"), value("--effort"))
    }
}

fn pair(model: &str, effort: &str) -> (String, String) {
    (model.to_string(), effort.to_string())
}

const ROLE_FILE: &str = r#"{"launcher":{"models":{
    "claude":{"model":"claude-haiku-5-5","effort":"low",
        "leader":{"model":"claude-opus-5-5","effort":"xhigh"},
        "agent":{"model":"claude-fable-5-2","effort":"max"}},
    "glm":{
        "leader":{"model":"zai/glm-5.4[1m]","effort":"high"},
        "agent":{"model":"zai/glm-5.3","effort":"low"}}}}}"#;

/// The values a role question offers when nothing is saved: leader first, then agent.
const DEFAULTS: [(&str, &str, &str, &str); 4] = [
    ("claude", "leader", "claude-opus-5-5", "medium"),
    ("claude", "agent", "claude-sonnet-5-5", "high"),
    ("glm", "leader", "zai/glm-5.4[1m]", "medium"),
    ("glm", "agent", "zai/glm-5.3-flash", "max"),
];

const FLAT_FILE: &str = r#"{"other":1,"launcher":{"role_access":"auto","models":{
      "claude":{"model":"claude-fable-5-2","effort":"max"},
   "glm":{"model":"zai/glm-5.3","effort":"low"}}}}"#;

/// Set again, both tools, Enter at all four questions of each, Enter at the glm key, Enter at
/// the glm alias question (keep, nothing saved).
const AGAIN_ALL_ENTER: &str = "2\n1,2\n\n\n\n\n\n\n\n\n\n\n";

impl Fixture {
    fn claude_installed(self) -> Self {
        fs::create_dir(self.home.path().join(".claude")).unwrap();
        self
    }

    /// The model step on `input`, the glm key read as a line.
    fn stage(&self, input: &str) -> (Value, String) {
        let mut out = Vec::new();
        let state = moai_cli::update_models::stage_with(
            self.home.path(),
            &mut std::io::Cursor::new(input.as_bytes()),
            &mut out,
            false,
        );
        (state, String::from_utf8(out).unwrap())
    }

    fn text(&self) -> Option<String> {
        fs::read_to_string(self.config_path()).ok()
    }

    fn models(&self) -> Value {
        let root: Value = serde_json::from_str(&self.text().unwrap()).unwrap();
        root["launcher"]["models"].clone()
    }
}

fn entry(model: &str, effort: &str) -> Value {
    serde_json::json!({"model": model, "effort": effort})
}

#[test]
fn first_setup_asks_and_saves_both_roles() {
    let f = Fixture::new().claude_installed();
    // Tools, four Enters per tool, the glm key, the glm alias question, the permission mode, yes.
    let (state, screen) = f.stage("1,2\n\n\n\n\n\n\n\n\n\n\n\ny\n");
    assert_eq!(state["state"], "applied", "{state} {screen}");
    for asked in [
        "Claude (leader): which model?",
        "Claude (agent): which model?",
        "GLM (leader): which effort",
        "GLM (agent): which effort",
    ] {
        assert!(screen.contains(asked), "{asked}: {screen}");
    }
    let models = f.models();
    for (tool, role, model, effort) in DEFAULTS {
        assert_eq!(models[tool][role], entry(model, effort), "{tool} {role}");
    }
    assert_eq!(models["claude"].as_object().unwrap().len(), 2, "{models}");
    // A different answer for one role changes that role alone.
    let f = Fixture::new().claude_installed();
    let (state, screen) = f.stage("1\n\n\n\n1\n\ny\n");
    assert_eq!(state["state"], "applied", "{state} {screen}");
    let models = f.models();
    assert_eq!(
        models["claude"]["leader"],
        entry("claude-opus-5-5", "medium")
    );
    assert_eq!(models["claude"]["agent"]["model"], "claude-sonnet-5-5");
    assert_ne!(models["claude"]["agent"]["effort"], "high");
}

#[test]
fn a_cancelled_or_declined_step_writes_nothing() {
    let full: Vec<&str> = AGAIN_ALL_ENTER.split_inclusive('\n').collect();
    let mut inputs: Vec<String> = (0..full.len()).map(|n| full[..n].concat()).collect();
    inputs.push(AGAIN_ALL_ENTER.to_string());
    inputs.push(format!("{AGAIN_ALL_ENTER}n\n"));
    inputs.push("9\n9\n9\n".to_string());
    inputs.push("2\n1\n9\n9\n9\n".to_string());
    for input in inputs {
        let f = Fixture::new().claude_installed();
        f.config(FLAT_FILE);
        let (state, screen) = f.stage(&input);
        assert!(
            matches!(state["state"].as_str(), Some("cancelled" | "declined")),
            "{input:?}: {state} {screen}"
        );
        assert_eq!(f.text().as_deref(), Some(FLAT_FILE), "{input:?}");
    }
    // Nothing saved: an end of input leaves no file.
    for input in ["", "1\n", "1\n\n\n\n", "1\n\n\n\n\n\nn\n"] {
        let f = Fixture::new().claude_installed();
        f.stage(input);
        assert_eq!(f.text(), None, "{input:?}");
    }
}

#[test]
fn a_saved_setup_is_kept_on_enter_or_asked_again() {
    // Without the flat claude pair: a save would move it into the role entries (REQ-12), so
    // "unchanged" holds only for role entries alone.
    let saved = ROLE_FILE
        .replace(
            r#"{"launcher":{"models""#,
            r#"{"launcher":{"role_access":"auto","models""#,
        )
        .replace(r#""model":"claude-haiku-5-5","effort":"low","#, "");
    assert!(!saved.contains("claude-haiku"), "{saved}");
    let f = Fixture::new().claude_installed();
    f.config(&saved);
    let (state, screen) = f.stage("\n");
    assert_eq!(state["state"], "nothing_picked", "{state} {screen}");
    for shown in [
        "claude leader: claude-opus-5-5 xhigh",
        "claude agent: claude-fable-5-2 max",
        "glm leader: zai/glm-5.4[1m] high",
        "glm agent: zai/glm-5.3 low",
    ] {
        assert!(screen.contains(shown), "{shown}: {screen}");
    }
    assert!(!screen.contains("which model?"), "{screen}");
    assert!(!screen.contains("[y/N]"), "{screen}");
    assert_eq!(f.text().as_deref(), Some(saved.as_str()));

    let (state, screen) = f.stage(AGAIN_ALL_ENTER);
    assert_eq!(state["state"], "unchanged", "{state} {screen}");
    for offered in [
        "claude-opus-5-5 (default)",
        "xhigh (default)",
        "claude-fable-5-2 (default)",
        "zai/glm-5.3 (default)",
        "low (default)",
    ] {
        assert!(screen.contains(offered), "{offered}: {screen}");
    }
    assert_eq!(f.text().as_deref(), Some(saved.as_str()));
}

#[test]
fn a_save_moves_a_flat_entry_and_reverts_byte_for_byte() {
    let f = Fixture::new().claude_installed();
    f.config(FLAT_FILE);
    let (state, screen) = f.stage(&format!("{AGAIN_ALL_ENTER}y\n"));
    assert_eq!(state["state"], "applied", "{state} {screen}");
    let models = f.models();
    assert_eq!(
        models["claude"],
        serde_json::json!({
            "leader": entry("claude-fable-5-2", "max"),
            "agent": entry("claude-sonnet-5-5", "high"),
        })
    );
    assert_eq!(
        models["glm"],
        serde_json::json!({
            "leader": entry("zai/glm-5.3", "low"),
            "agent": entry("zai/glm-5.3-flash", "max"),
        })
    );
    let id = state["receipt"].as_str().unwrap();
    let done = moai_cli::update_models::revert(f.home.path(), id, "user-request:test").unwrap();
    assert_eq!(done["state"], "reverted", "{done}");
    assert_eq!(f.text().as_deref(), Some(FLAT_FILE));
}

/// REQ-4: a launch without `-a` refuses for the launched tool's entries only; `-a` refuses for
/// any tool's, as it did before role entries were read.
#[test]
fn another_tools_broken_entry_refuses_only_an_agent_launch() {
    let bad = r#"{"model":"SECRET-unknown-model","effort":"low"}"#;
    for glm in [bad.to_string(), format!(r#"{{"agent":{bad}}}"#)] {
        let f = Fixture::new();
        f.config(&format!(r#"{{"launcher":{{"models":{{"glm":{glm}}}}}}}"#));
        for args in [vec!["cc"], vec!["cc", "-l"], vec!["cc", "--name", "lane-1"]] {
            assert_eq!(f.launched(&args), pair("opus", "medium"), "{args:?}");
        }
        for args in [vec!["cc", "-a"], vec!["glm"], vec!["glm", "-l"]] {
            let out = f.run(&args);
            assert_eq!(out.status.code(), Some(1), "{args:?} {glm}");
            let err = String::from_utf8_lossy(&out.stderr).to_string();
            assert!(err.contains("launcher.models.glm"), "{args:?}: {err}");
            assert!(!err.contains("SECRET"), "{args:?}: {err}");
        }
    }
}

#[test]
fn each_role_reads_its_own_saved_entry() {
    let f = Fixture::new();
    f.config(ROLE_FILE);
    for (host, tool, leader, agent) in [
        (
            "cc",
            "claude",
            pair("claude-opus-5-5", "xhigh"),
            pair("claude-fable-5-2", "max"),
        ),
        (
            "glm",
            "glm",
            pair("glm-5.4[1m]", "high"),
            pair("glm-5.3", "low"),
        ),
    ] {
        for (args, want, role) in [
            (vec![host], &leader, "leader"),
            (vec![host, "--name", "lane-1"], &leader, "leader"),
            (vec![host, "-l"], &leader, "leader"),
            (vec![host, "-a"], &agent, "agent"),
        ] {
            assert_eq!(&f.launched(&args), want, "{args:?}");
            let notes = f.dry(&args)["notes"].to_string();
            let key = format!("launcher.models.{tool}.{role}");
            assert!(notes.contains(&key), "{args:?}: {notes}");
        }
        // A given flag is taken first, each over its own half.
        for flag_role in ["-l", "-a"] {
            let saved = if flag_role == "-a" { &agent } else { &leader };
            assert_eq!(
                f.launched(&[host, flag_role, "--model", "opus"]),
                pair("opus", &saved.1),
                "{host} {flag_role}"
            );
            assert_eq!(
                f.launched(&[host, flag_role, "--effort", "max"]),
                pair(&saved.0, "max"),
                "{host} {flag_role}"
            );
        }
    }
}

#[test]
fn a_role_without_a_saved_entry_takes_its_default() {
    let f = Fixture::new();
    let check = |f: &Fixture| {
        for host in ["cc", "glm"] {
            assert_eq!(f.launched(&[host]), pair("opus", "medium"), "{host}");
            assert_eq!(f.launched(&[host, "-l"]), pair("opus", "medium"), "{host}");
        }
        assert_eq!(f.launched(&["cc", "-a"]), pair("claude-sonnet-5-5", "high"));
        assert_eq!(f.launched(&["glm", "-a"]), pair("glm-5.3-flash", "max"));
    };
    check(&f);
    f.config(r#"{"launcher":{"models":{"claude":{},"glm":{}}}}"#);
    check(&f);
    // An entry for one role leaves the other on its default.
    f.config(
        r#"{"launcher":{"models":{"claude":{"agent":{"model":"claude-opus-5-5","effort":"low"}}}}}"#,
    );
    assert_eq!(f.launched(&["cc"]), pair("opus", "medium"));
    assert_eq!(f.launched(&["cc", "-a"]), pair("claude-opus-5-5", "low"));
}

#[test]
fn a_flat_entry_serves_the_roles_d2_names() {
    let f = Fixture::new();
    let text = r#"{"launcher":{"models":{
        "claude":{"model":"claude-fable-5-2","effort":"max"},
        "glm":{"model":"zai/glm-5.3","effort":"low"}}}}"#;
    f.config(text);
    for (host, tool, leader, agent) in [
        (
            "cc",
            "claude",
            pair("claude-fable-5-2", "max"),
            pair("claude-sonnet-5-5", "high"),
        ),
        (
            "glm",
            "glm",
            pair("glm-5.3", "low"),
            pair("glm-5.3-flash", "max"),
        ),
    ] {
        for args in [vec![host], vec![host, "-l"]] {
            assert_eq!(f.launched(&args), leader, "{args:?}");
            let notes = f.dry(&args)["notes"].to_string();
            assert!(
                notes.contains(&format!("launcher.models.{tool} ")),
                "{args:?}: {notes}"
            );
        }
        assert_eq!(f.launched(&[host, "-a"]), agent, "{host} -a");
        let notes = f.dry(&[host, "-a"])["notes"].to_string();
        assert!(
            !notes.contains(&format!("come from launcher.models.{tool}")),
            "{host} -a: {notes}"
        );
    }
    assert_eq!(fs::read_to_string(f.config_path()).unwrap(), text);
}

#[test]
fn a_broken_role_entry_refuses_the_launch_by_key_path() {
    for role in ["leader", "agent"] {
        for entry in [
            r#"{"model":"SECRET-unknown-model","effort":"high"}"#,
            r#"{"model":"claude-opus-5-5","effort":"SECRET-effort"}"#,
            r#"{"model":"claude-opus-5-5"}"#,
        ] {
            let f = Fixture::new();
            f.config(&format!(
                r#"{{"launcher":{{"models":{{"claude":{{"{role}":{entry}}}}}}}}}"#
            ));
            let key = format!("launcher.models.claude.{role}");
            for args in [vec!["cc"], vec!["cc", "-l"], vec!["cc", "-a"]] {
                let out = f.run(&args);
                assert_eq!(out.status.code(), Some(1), "{args:?} {role} {entry}");
                assert!(out.stdout.is_empty(), "{args:?} {role} {entry}");
                let err = String::from_utf8_lossy(&out.stderr).to_string();
                assert!(err.contains(&key), "{args:?} {entry}: {err}");
                assert!(!err.contains("SECRET"), "{args:?} {entry}: {err}");
            }
        }
    }
}

// SPEC-20261215-config-models (AC-8 to AC-10): `moai config models`.

impl Fixture {
    /// `moai config models <args>` with the synthetic HOME and no stdin.
    fn config_models(&self, args: &[&str]) -> (Output, Value) {
        let out = Command::new(common::MOAI_BIN)
            .args(["config", "models"])
            .args(args)
            .current_dir(self.project.path())
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let json = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        (out, json)
    }
}

/// The row of the printed values for a tool and role.
fn row(shown: &Value, tool: &str, role: &str) -> Value {
    shown["result"]["values"]
        .as_array()
        .unwrap_or_else(|| panic!("no values: {shown}"))
        .iter()
        .find(|r| r["tool"] == tool && r["role"] == role)
        .unwrap_or_else(|| panic!("no row {tool} {role}: {shown}"))
        .clone()
}

const ROLES_ONLY: &str = r#"{"other":1,"launcher":{"models":{
  "claude":{"leader":{"model":"claude-opus-5-5","effort":"xhigh"},
            "agent":{"model":"claude-sonnet-5-5","effort":"high"}}}}}"#;

#[test]
fn config_models_shows_values_and_writes_nothing() {
    let f = Fixture::new();
    // No file: the defaults, and no file afterwards.
    let (out, shown) = f.config_models(&[]);
    assert!(out.status.success(), "{shown}");
    for (tool, role, model, effort) in DEFAULTS {
        let r = row(&shown, tool, role);
        assert_eq!(
            (&r["model"], &r["effort"]),
            (&Value::from(model), &Value::from(effort))
        );
        assert_eq!(r["source"], "default", "{r}");
    }
    assert!(f.text().is_none(), "the file was created");
    // Role entries and a flat entry, each with its source; the file stays byte for byte.
    f.config(
        r#"{"launcher":{"models":{
      "claude":{"leader":{"model":"claude-opus-5-5","effort":"xhigh"}},
      "glm":{"model":"zai/glm-5.3","effort":"low"}}}}"#,
    );
    let before = f.text();
    let (out, shown) = f.config_models(&[]);
    assert!(out.status.success(), "{shown}");
    assert_eq!(row(&shown, "claude", "leader")["source"], "saved_role");
    assert_eq!(row(&shown, "claude", "leader")["effort"], "xhigh");
    assert_eq!(row(&shown, "claude", "agent")["source"], "default");
    assert_eq!(row(&shown, "glm", "leader")["source"], "saved_flat");
    assert_eq!(row(&shown, "glm", "leader")["model"], "zai/glm-5.3");
    assert_eq!(row(&shown, "glm", "agent")["source"], "default");
    assert_eq!(f.text(), before);
}

#[test]
fn config_models_sets_one_role_and_keeps_the_other() {
    let f = Fixture::new();
    f.config(ROLES_ONLY);
    let (out, saved) = f.config_models(&["--tool", "claude", "--agent", "claude-fable-5-2:max"]);
    assert!(
        out.status.success(),
        "{saved} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let models = f.models();
    assert_eq!(
        models["claude"]["leader"],
        entry("claude-opus-5-5", "xhigh")
    );
    assert_eq!(models["claude"]["agent"], entry("claude-fable-5-2", "max"));
    let root: Value = serde_json::from_str(&f.text().unwrap()).unwrap();
    assert_eq!(root["other"], 1);
    // The before and after values and the receipt are printed; the receipt reverts the save.
    let change = &saved["result"]["changes"][0];
    assert_eq!(change["role"], "agent");
    assert_eq!(change["from"], entry("claude-sonnet-5-5", "high"));
    assert_eq!(change["to"], entry("claude-fable-5-2", "max"));
    let id = saved["result"]["receipt"].as_str().unwrap();
    let done = moai_cli::update_models::revert(f.home.path(), id, "user-request:test").unwrap();
    assert_eq!(done["state"], "reverted", "{done}");
    assert_eq!(f.text().as_deref(), Some(ROLES_ONLY));
    // A flat entry moves per D-2 B: the leader keeps the old value, the agent is the one set.
    f.config(FLAT_FILE);
    let (out, saved) = f.config_models(&["--tool", "glm", "--agent", "zai/glm-5.3-flash:max"]);
    assert!(out.status.success(), "{saved}");
    assert_eq!(
        f.models()["glm"],
        serde_json::json!({
            "leader": entry("zai/glm-5.3", "low"),
            "agent": entry("zai/glm-5.3-flash", "max"),
        })
    );
    assert_eq!(f.models()["claude"]["model"], "claude-fable-5-2");
}

#[test]
fn config_models_refuses_without_writing() {
    let f = Fixture::new();
    f.config(ROLES_ONLY);
    let before = f.text();
    let cases: [&[&str]; 8] = [
        &["--tool", "codex", "--agent", "claude-fable-5-2:max"],
        &["--tool", "claude", "--agent", "no-such-model:max"],
        &[
            "--tool",
            "claude",
            "--agent",
            "claude-fable-5-2:no-such-effort",
        ],
        &["--tool", "claude", "--agent", "claude-fable-5-2"],
        &["--tool", "claude", "--agent", ":max"],
        &["--agent", "claude-fable-5-2:max"],
        &["--tool", "claude"],
        &["--tool", "claude", "--ask"],
    ];
    for args in cases {
        let (out, shown) = f.config_models(args);
        assert!(!out.status.success(), "{args:?} succeeded: {shown}");
        assert_eq!(f.text(), before, "{args:?} changed the file");
    }
    let (out, _) = f.config_models(&["--ask"]);
    assert!(!out.status.success());
    assert_eq!(f.text(), before);
}
