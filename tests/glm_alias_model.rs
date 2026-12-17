//! The glm alias table and its pin (SPEC-20261217-glm-alias-model): the default table
//! opus·fable → `glm-5.4[1m]`, sonnet·haiku → `glm-5.3-flash`, the `--alias-model` option that
//! points every alias at the run's model, the saved `launcher.glm_alias_model` key and the
//! `moai update` question that writes it. Launch cases are `--dry-run`s of the real binary in a
//! temporary git project with a temporary HOME; no host starts. The stage cases drive
//! `update_models::stage_with` on a temporary HOME.
//!
//! One source rule (REQ-5): every assertion here reads the pair list the launcher itself
//! builds (`session::glm_env` / `session::glm_alias_pairs`) or the launcher's own output; no
//! test holds a copy of the table.

#![cfg(unix)]

mod common;

use moai_cli::update_models::{settings_path, stage_with};
use serde_json::{json, Value};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TOKEN: &str = "moai-test-dummy-not-real";

struct Fixture {
    project: tempfile::TempDir,
    bin: tempfile::TempDir,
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
        let bin = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        // The skill copies, so a launch prints no missing-skill warning.
        for dir in [".claude/skills/moai", ".agents/skills/moai"] {
            fs::create_dir_all(home.path().join(dir)).unwrap();
            fs::write(home.path().join(dir).join("SKILL.md"), "skill\n").unwrap();
        }
        Fixture { project, bin, home }
    }

    fn config_path(&self) -> PathBuf {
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
            .env("PATH", common::git::path_env_with(&[self.bin.path()]))
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("ZAI_API_KEY")
            .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
            .env("ANTHROPIC_AUTH_TOKEN", TOKEN)
            .output()
            .unwrap()
    }

    /// The launcher with `--dry-run`: its JSON, which must have exited 0.
    fn dry(&self, args: &[&str]) -> Value {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }

    /// The alias values of the inline `--settings` object, keyed by variable name.
    fn settings_aliases(&self, args: &[&str]) -> Value {
        let v = self.dry(args);
        let argv: Vec<String> = serde_json::from_value(v["argv"].clone()).unwrap();
        let at = argv
            .iter()
            .position(|a| a == "--settings")
            .expect("a glm launch carries one --settings");
        let object: Value = serde_json::from_str(&argv[at + 1]).unwrap();
        object["env"].clone()
    }
}

fn notes(v: &Value) -> String {
    v["notes"].to_string()
}

/// The alias mapping sentence of a dry run's notes.
fn alias_note(v: &Value) -> String {
    let all: Vec<String> = serde_json::from_value(v["notes"].clone()).unwrap();
    all.into_iter()
        .find(|n| n.starts_with("model aliases map to z.ai models"))
        .expect("the alias note is on every glm launch")
}

/// AC-1 (REQ-1, REQ-5): the default table reaches both carriers from one source — the pairs the
/// launcher builds and the inline settings object agree, and the note groups them.
#[test]
fn glm_alias_default_table_reaches_both_carriers_from_one_source() {
    let f = Fixture::new();
    let pairs = moai_cli::session::glm_env(None, None);
    let want: Vec<(&str, &str)> = vec![
        ("ANTHROPIC_DEFAULT_OPUS_MODEL", "glm-5.4[1m]"),
        ("ANTHROPIC_DEFAULT_SONNET_MODEL", "glm-5.3-flash"),
        ("ANTHROPIC_DEFAULT_HAIKU_MODEL", "glm-5.3-flash"),
        ("ANTHROPIC_DEFAULT_FABLE_MODEL", "glm-5.4[1m]"),
    ];
    for (key, value) in &want {
        assert_eq!(
            pairs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str()),
            Some(*value),
            "{key}"
        );
    }
    let env = f.settings_aliases(&["glm"]);
    for (key, value) in &want {
        assert_eq!(env[*key], json!(value), "{key}");
    }
    assert_eq!(env["CLAUDE_CODE_AUTO_COMPACT_WINDOW"], json!("1000000"));
    assert_eq!(env["CLAUDE_CODE_MAX_CONTEXT_TOKENS"], json!("1000000"));
    assert_eq!(
        alias_note(&f.dry(&["glm"])),
        "model aliases map to z.ai models for this session: opus and fable to glm-5.4[1m], sonnet and haiku to glm-5.3-flash, with the 1M context window declared"
    );
}

/// AC-2 (REQ-2): the pin points all four aliases at `--model`, in both carriers, and the note
/// says every alias.
#[test]
fn glm_alias_pin_maps_every_alias_to_the_model() {
    let f = Fixture::new();
    let env = f.settings_aliases(&["glm", "--alias-model", "--model", "glm-5.3-flash"]);
    for key in [
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        "ANTHROPIC_DEFAULT_FABLE_MODEL",
    ] {
        assert_eq!(env[key], json!("glm-5.3-flash"), "{key}");
    }
    assert_eq!(
        alias_note(&f.dry(&["glm", "--alias-model", "--model", "glm-5.3-flash"])),
        "model aliases map to z.ai models for this session: every alias to glm-5.3-flash, with the 1M context window declared"
    );
}

/// REQ-3 (D-4): an alias value given as the run model resolves through the default table first,
/// so the pin never points an alias at itself.
#[test]
fn glm_alias_pin_resolves_an_alias_model_through_the_table() {
    let f = Fixture::new();
    let env = f.settings_aliases(&["glm", "--alias-model", "--model", "opus"]);
    for key in [
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        "ANTHROPIC_DEFAULT_FABLE_MODEL",
    ] {
        assert_eq!(env[key], json!("glm-5.4[1m]"), "{key}");
    }
}

/// REQ-2 (D-4): with no `--model` the pin takes the saved launcher model (the `zai/` prefix of
/// the support table is stripped).
#[test]
fn glm_alias_pin_takes_the_saved_launcher_model() {
    let f = Fixture::new();
    f.config(r#"{"launcher":{"models":{"glm":{"model":"zai/glm-5.3-flash","effort":"max"}}}}"#);
    let env = f.settings_aliases(&["glm", "--alias-model"]);
    for key in [
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        "ANTHROPIC_DEFAULT_FABLE_MODEL",
    ] {
        assert_eq!(env[key], json!("glm-5.3-flash"), "{key}");
    }
}

/// REQ-4 (D-4): with neither `--model` nor a saved model a lane (`-a`) takes its role default.
#[test]
fn glm_alias_pin_takes_the_role_default_for_a_lane() {
    let f = Fixture::new();
    let env = f.settings_aliases(&["glm", "-a", "--name", "agent-lane", "--alias-model"]);
    for key in [
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        "ANTHROPIC_DEFAULT_FABLE_MODEL",
    ] {
        assert_eq!(env[key], json!("glm-5.3-flash"), "{key}");
    }
}

/// AC-7 (REQ-11): the 1M window declaration does not move with the pin, and a given
/// `--autocompact` window rides as before (`-l`: the window travels with role launches only,
/// SPEC-20261215-launcher-no-default-autocompact).
#[test]
fn glm_alias_window_declaration_is_unchanged_under_pin() {
    let f = Fixture::new();
    for args in [
        &["glm", "-l", "--alias-model"][..],
        &["glm", "-l", "--alias-model", "--autocompact", "400k"][..],
    ] {
        let env = f.settings_aliases(args);
        let want = if args.contains(&"--autocompact") {
            "400000"
        } else {
            "1000000"
        };
        assert_eq!(
            env["CLAUDE_CODE_AUTO_COMPACT_WINDOW"],
            json!(want),
            "{args:?}"
        );
        assert_eq!(env["CLAUDE_CODE_MAX_CONTEXT_TOKENS"], json!("1000000"));
    }
}

/// AC-5 (REQ-10): `moai cc` refuses the flag with a message that names it a glm feature, and a
/// `cc` launch composes no alias environment at all.
#[test]
fn glm_alias_cc_refuses_the_flag_and_keeps_its_environment() {
    let f = Fixture::new();
    let out = f.run(&["cc", "--alias-model"]);
    assert!(!out.status.success(), "cc refuses --alias-model");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("glm feature"), "{text}");
    let v = f.dry(&["cc"]);
    let keys: Vec<String> = serde_json::from_value(v["env_keys"].clone()).unwrap();
    assert!(
        keys.iter().all(|k| !k.starts_with("ANTHROPIC_DEFAULT_")),
        "no alias environment on the claude host: {keys:?}"
    );
}

/// AC-4 (REQ-7): the model stage asks the pin once for a glm pick and saves the answer through
/// the digest-bound apply; the preview names it.
#[test]
fn glm_alias_update_stage_asks_and_saves_the_pin() {
    let h = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(h.path()).unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    // Tool pick "2" is glm; Enter at its leader and agent model and effort; the glm key question
    // is skipped with an empty answer; the alias answer is "y"; the save answer is "y".
    let input = "2\n\n\n\n\n\ny\ny\n";
    let mut out = Vec::new();
    let result = stage_with(&home, &mut Cursor::new(input.to_string()), &mut out, false);
    let text = String::from_utf8(out).unwrap();
    assert_eq!(result["state"], json!("applied"), "{result}\n{text}");
    assert!(
        text.contains("Pin the glm model aliases"),
        "the alias question is asked: {text}"
    );
    assert!(
        text.contains("follow the launch model"),
        "the preview names the pin: {text}"
    );
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(settings_path(&home)).unwrap()).unwrap();
    assert_eq!(saved["launcher"]["glm_alias_model"], json!(true));
    assert_eq!(
        saved["launcher"]["models"]["glm"]["leader"],
        json!({"model": "zai/glm-5.4[1m]", "effort": "medium"})
    );
}

/// REQ-7: a pick without glm asks nothing, and an answer "n" saves the pin as off.
#[test]
fn glm_alias_update_stage_asks_nothing_without_a_glm_pick_and_n_saves_off() {
    let h = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(h.path()).unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    // An empty tool pick: no glm question at all.
    let mut out = Vec::new();
    let result = stage_with(&home, &mut Cursor::new("\n".to_string()), &mut out, false);
    let text = String::from_utf8(out).unwrap();
    assert_eq!(result["state"], json!("nothing_picked"), "{result}\n{text}");
    assert!(!text.contains("Pin the glm model aliases"), "{text}");
    assert!(!settings_path(&home).exists());

    // A glm pick answered "n" saves the pin as off (the answer is saved, not the absence).
    let input = "2\n\n\n\n\n\nn\ny\n";
    let mut out = Vec::new();
    let result = stage_with(&home, &mut Cursor::new(input.to_string()), &mut out, false);
    let text = String::from_utf8(out).unwrap();
    assert_eq!(result["state"], json!("applied"), "{result}\n{text}");
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(settings_path(&home)).unwrap()).unwrap();
    assert_eq!(saved["launcher"]["glm_alias_model"], json!(false));
}

/// REQ-12: the help text and the four setup/sessions pages name the option, the saved key and
/// the 2026-12-17 default table.
#[test]
fn glm_alias_help_and_docs_name_the_option_the_key_and_the_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let bin = root.join("target/debug/moai");
    let out = Command::new(&bin)
        .args(["glm", "--help"])
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
        .output()
        .unwrap();
    let help = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(help.contains("--alias-model"), "{help}");
    assert!(help.contains("launcher.glm_alias_model"), "{help}");

    // The four paths are spelled out (no dynamic join): the test-table gate reads the
    // literals, and the reads-docs scan scope names exactly these files.
    for page in [
        "docs-site/src/content/docs/setup/sessions.md",
        "docs-site/src/content/docs/ko/setup/sessions.md",
        "docs-site/src/content/docs/ja/setup/sessions.md",
        "docs-site/src/content/docs/zh/setup/sessions.md",
    ] {
        let path = root.join(page);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("--alias-model"), "{}", path.display());
        assert!(
            text.contains("launcher.glm_alias_model"),
            "{}",
            path.display()
        );
        assert!(
            text.contains("glm-5.4[1m]") && text.contains("glm-5.3-flash"),
            "{}",
            path.display()
        );
    }
}

/// REQ-5: the pair source is one function — a pin changes every alias, `None` gives the
/// 2026-12-17 table, and the resolution of an alias value goes through that table.
#[test]
fn glm_alias_unit_pairs_note_and_resolution_read_one_source() {
    let pinned = moai_cli::session::glm_alias_pairs(Some("glm-5.3-flash"));
    for (key, value) in &pinned {
        assert_eq!(value, "glm-5.3-flash", "{key}");
    }
    assert_eq!(pinned.len(), 4);
    let default = moai_cli::session::glm_alias_pairs(None);
    let sonnet = default
        .iter()
        .find(|(k, _)| *k == "ANTHROPIC_DEFAULT_SONNET_MODEL")
        .map(|(_, v)| v.as_str());
    assert_eq!(sonnet, Some("glm-5.3-flash"), "the 2026-12-17 sonnet row");
    assert_eq!(moai_cli::session::glm_alias_resolved("opus"), "glm-5.4[1m]");
    assert_eq!(
        moai_cli::session::glm_alias_resolved("zai/glm-5.3-flash"),
        "glm-5.3-flash"
    );
    assert_eq!(moai_cli::session::glm_alias_resolved("glm-5.3"), "glm-5.3");
    let pairs = moai_cli::session::glm_env(Some(400_000), Some("glm-5.3-flash"));
    assert_eq!(pairs.len(), 8);
    assert!(pairs
        .iter()
        .any(|(k, v)| *k == "CLAUDE_CODE_AUTO_COMPACT_WINDOW" && v == "400000"));
    let note = moai_cli::session::glm_alias_note(&moai_cli::session::glm_env(None, None));
    assert!(note.contains("opus and fable to glm-5.4[1m]"), "{note}");
    assert!(note.contains("sonnet and haiku to glm-5.3-flash"), "{note}");
}
