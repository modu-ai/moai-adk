//! SPEC-20261119-launcher-reads-models (card C-47 slice 8, criteria 5 and 7), as changed by
//! SPEC-20261124-launcher-retire-role-flags (REQ-4, REQ-5): the launchers read the model and
//! effort that `moai update` saved as the flat entry `launcher.models.<tool>` (`model` and
//! `effort`) in the user launcher settings file; since SPEC-20261215-config-models a `leader` or
//! `agent` entry is read first and the flat entry serves the leader only. The `glm` host follows in SPEC-20261119-glm-launcher-settings-receipt: its saved id
//! carries the `zai/` provider prefix of the support table, and the host takes the bare z.ai model
//! name. Every case uses `--dry-run` with a synthetic HOME and a temporary git project; no host
//! is started and no real settings file is read.
//! SPEC-20261122-remove-omp-launcher: OMP is not a launcher host any more.

#![cfg(unix)]

mod common;

use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

/// Every saved choice the support table accepts, one per tool. The `codex` entry is a value an
/// earlier version saved: Codex is no longer a tool, so it is ignored on read and no launch takes
/// anything from it (SPEC-20261121-codex-launcher-and-models-removed).
const SAVED: &str = r#"{"launcher":{"future_key":"SENTINEL-SAVED-TEXT","models":{
    "claude":{"model":"claude-opus-5-5","effort":"high"},
    "codex":{"leader":{"model":"gpt-6.2-sol","effort":"max"},
             "agent":{"model":"gpt-6-luna","effort":"low"}},
    "glm":{"model":"zai/glm-5.3-flash","effort":"max"}}}}"#;

/// The same claude entry with other supported values, for the rewrite test.
const SAVED_OTHER: &str = r#"{"launcher":{"models":{
    "claude":{"model":"claude-sonnet-5-5","effort":"medium"}}}}"#;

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
        // The skill copies of both hosts, so a launch prints no missing-skill warning (that line
        // names the HOME folder, and the outputs compared below come from different HOMEs).
        for dir in [".claude/skills/moai", ".agents/skills/moai"] {
            fs::create_dir_all(home.path().join(dir)).unwrap();
            fs::write(home.path().join(dir).join("SKILL.md"), "skill\n").unwrap();
        }
        Fixture { project, bin, home }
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
        run_in(self.project.path(), self.bin.path(), self.home.path(), args)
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
}

fn run_in(project: &Path, bin: &Path, home: &Path, args: &[&str]) -> Output {
    Command::new(crate::common::MOAI_BIN)
        .args(args)
        .arg("--dry-run")
        .current_dir(project)
        .env("PATH", common::git::path_env_with(&[bin]))
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env_remove("ZAI_API_KEY")
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
        .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real")
        .output()
        .unwrap()
}

fn argv(v: &Value) -> Vec<String> {
    serde_json::from_value(v["argv"].clone()).unwrap()
}

fn notes(v: &Value) -> String {
    v["notes"].to_string()
}

/// True when `flag` is followed directly by `value` in the argv.
fn has_pair(argv: &[String], flag: &str, value: &str) -> bool {
    argv.windows(2).any(|w| w[0] == flag && w[1] == value)
}

/// AC-1: a saved choice reaches the argv in each host's own form, for every host and with or
/// without a name.
#[test]
fn saved_values_reach_the_argv_of_each_host() {
    let f = Fixture::new();
    f.config(SAVED);
    for (args, model, effort) in [
        (&["cc"][..], "claude-opus-5-5", "high"),
        (&["cc", "--name", "lane-1"][..], "claude-opus-5-5", "high"),
        (&["glm"][..], "glm-5.3-flash", "max"),
        (&["glm", "--name", "lane-1"][..], "glm-5.3-flash", "max"),
    ] {
        let a = argv(&f.dry(args));
        assert!(has_pair(&a, "--model", model), "{args:?}: {a:?}");
        assert!(has_pair(&a, "--effort", effort), "{args:?}: {a:?}");
    }
}

/// AC-2: an explicit `--model` replaces only the model, an explicit `--effort` only the effort.
#[test]
fn explicit_flags_win_per_field() {
    let f = Fixture::new();
    f.config(SAVED);
    // claude: saved claude-opus-5-5 / high.
    let a = argv(&f.dry(&["cc", "--model", "claude-sonnet-5-5"]));
    assert!(has_pair(&a, "--model", "claude-sonnet-5-5"), "{a:?}");
    assert!(has_pair(&a, "--effort", "high"), "{a:?}");
    let a = argv(&f.dry(&["cc", "--effort", "medium"]));
    assert!(has_pair(&a, "--model", "claude-opus-5-5"), "{a:?}");
    assert!(has_pair(&a, "--effort", "medium"), "{a:?}");
    // glm: saved zai/glm-5.3-flash / max; an explicit alias stays as written (the zai/ prefix
    // strip applies to the saved value only, and the alias still reaches the z.ai model through
    // the environment mapping).
    let a = argv(&f.dry(&["glm", "--model", "opus"]));
    assert!(has_pair(&a, "--model", "opus"), "{a:?}");
    assert!(has_pair(&a, "--effort", "max"), "{a:?}");
    // A prefixed explicit model also stays as written: the strip is a translation of the saved
    // table's `zai/` form, not input handling (audit N2 — a pin with a prefix on the flag).
    let a = argv(&f.dry(&["glm", "--model", "zai/glm-5.3"]));
    assert!(has_pair(&a, "--model", "zai/glm-5.3"), "{a:?}");
    assert!(has_pair(&a, "--effort", "max"), "{a:?}");
    // both given: nothing of the file is used and no saved-value note is added.
    let v = f.dry(&["cc", "--model", "claude-sonnet-5-5", "--effort", "medium"]);
    let a = argv(&v);
    assert!(has_pair(&a, "--model", "claude-sonnet-5-5"), "{a:?}");
    assert!(has_pair(&a, "--effort", "medium"), "{a:?}");
    assert!(!notes(&v).contains("launcher.models"), "{}", notes(&v));
}

/// AC-3 (REQ-4): with no saved entry for its host a launch keeps the host defaults, and a file
/// that saves only something else (an old codex value) changes nothing.
#[test]
fn without_a_saved_choice_nothing_changes() {
    let f = Fixture::new();
    let bare = (argv(&f.dry(&["cc"])), argv(&f.dry(&["glm"])));
    assert!(has_pair(&bare.0, "--model", "opus"), "{:?}", bare.0);
    assert!(has_pair(&bare.0, "--effort", "medium"), "{:?}", bare.0);
    assert!(has_pair(&bare.1, "--model", "opus"), "{:?}", bare.1);
    assert!(has_pair(&bare.1, "--effort", "medium"), "{:?}", bare.1);
    f.config(
        r#"{"launcher":{"models":{"codex":{"leader":{"model":"gpt-6.1-sol","effort":"high"}}}}}"#,
    );
    assert_eq!(argv(&f.dry(&["cc"])), bare.0);
    assert_eq!(argv(&f.dry(&["glm"])), bare.1);
}

/// SPEC-20261123-glm-54-model AC-1, as changed by SPEC-20261217-glm-alias-model (user decision
/// 2026-12-17 ①): the glm dry run names the alias mapping it will set — opus and fable to
/// glm-5.4[1m], sonnet and haiku to glm-5.3-flash — and no main alias to glm-5.3 any more; the
/// env list stays names only.
#[test]
fn the_glm_dry_run_maps_the_main_aliases_to_glm_5_4() {
    let f = Fixture::new();
    for name in [&[][..], &["--name", "lane-1"][..]] {
        let args: Vec<&str> = ["glm"].iter().chain(name).copied().collect();
        let v = f.dry(&args);
        let text = notes(&v);
        assert!(
            text.contains("opus and fable to glm-5.4[1m], sonnet and haiku to glm-5.3-flash"),
            "{args:?}: {text}"
        );
        assert!(!text.contains("to glm-5.3,"), "{args:?}: {text}");
        let keys = v["env_keys"].to_string();
        assert!(keys.contains("ANTHROPIC_DEFAULT_FABLE_MODEL"), "{keys}");
        assert!(!keys.contains("glm-5"), "values in the env list: {keys}");
    }
}

/// AC-4: the file is read at every launch, so a rewritten file is used by the next one.
#[test]
fn a_rewritten_file_is_used_by_the_next_launch() {
    let f = Fixture::new();
    f.config(SAVED);
    let first = argv(&f.dry(&["cc"]));
    assert!(has_pair(&first, "--model", "claude-opus-5-5"), "{first:?}");
    assert!(has_pair(&first, "--effort", "high"), "{first:?}");
    f.config(SAVED_OTHER);
    let second = argv(&f.dry(&["cc"]));
    assert!(
        has_pair(&second, "--model", "claude-sonnet-5-5"),
        "{second:?}"
    );
    assert!(has_pair(&second, "--effort", "medium"), "{second:?}");
    // Removing the file puts the launch back to the host defaults without another step.
    fs::remove_file(f.config_path()).unwrap();
    let third = argv(&f.dry(&["cc"]));
    assert!(has_pair(&third, "--model", "opus"), "{third:?}");
    assert!(has_pair(&third, "--effort", "medium"), "{third:?}");
}

/// AC-5: a saved entry outside the support table refuses a launch of its tool and names key
/// paths only; `-a` refuses it for any tool, as it did before role entries were read by the
/// other launches (SPEC-20261215-config-models REQ-4). A role entry is read, so an unsupported
/// one refuses too.
#[test]
fn an_unsupported_saved_entry_refuses_a_launch() {
    // The file and the key path the refusal has to name (audit N5 of the first head).
    let bad_files = [
        // An unknown model for the tool.
        (
            r#"{"launcher":{"models":{"claude":{"model":"SECRET-unknown-model","effort":"high"}}}}"#,
            "launcher.models.claude",
        ),
        // An effort the model does not offer (the glm 5.3 models take low, high and max only).
        (
            r#"{"launcher":{"models":{"glm":{"model":"zai/glm-5.3","effort":"medium"}}}}"#,
            "launcher.models.glm",
        ),
        (
            r#"{"launcher":{"models":{"glm":{"model":"SECRET-other-model","effort":"low"}}}}"#,
            "launcher.models.glm",
        ),
        // Only one of the two fields.
        (
            r#"{"launcher":{"models":{"claude":{"model":"claude-opus-5-5"}}}}"#,
            "launcher.models.claude",
        ),
    ];
    for (bad, key_path) in bad_files {
        let f = Fixture::new();
        f.config(bad);
        refused_by_its_tool_and_by_agent_launches(&f, bad, key_path);
    }
    let bad = r#"{"launcher":{"models":{"claude":{"leader":{"model":"SECRET-unknown-model","effort":"high"}}}}}"#;
    let f = Fixture::new();
    f.config(bad);
    refused_by_its_tool_and_by_agent_launches(&f, bad, "launcher.models.claude.leader");
}

fn refused_by_its_tool_and_by_agent_launches(f: &Fixture, bad: &str, key_path: &str) {
    let claude = key_path.starts_with("launcher.models.claude");
    let own = if claude { "cc" } else { "glm" };
    let other = if claude { "glm" } else { "cc" };
    let mut refused = vec![vec![own], vec!["cc", "-a"], vec!["glm", "-a"]];
    if claude {
        refused.push(vec!["cc", "--name", "lane-1"]);
    }
    for args in refused {
        let out = f.run(&args);
        assert_eq!(out.status.code(), Some(1), "{args:?} {bad}");
        assert!(out.stdout.is_empty(), "{args:?} {bad}");
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(!err.contains("SECRET"), "{args:?} {bad}: {err}");
        assert!(err.contains(key_path), "{args:?} {bad}: {err}");
    }
    f.dry(&[other]);
}

/// A saved `launcher.models.codex` value of any shape is ignored: it neither refuses a launch of
/// another tool nor changes its argv or environment, and no note names a key path.
#[test]
fn a_saved_codex_entry_of_any_shape_is_ignored() {
    let clean = Fixture::new();
    let launches: [&[&str]; 3] = [&["cc"], &["cc", "--name", "lane-1"], &["glm"]];
    let baseline: Vec<Value> = launches.iter().map(|args| clean.dry(args)).collect();
    for codex in [
        r#"{"agent":{"model":"gpt-6.2-sol","effort":"max"}}"#,
        r#"{"agent":{"model":"SECRET-other-tool","effort":"low"}}"#,
        r#""SECRET-not-an-object""#,
        r#"{"SECRET-role":{}}"#,
    ] {
        let f = Fixture::new();
        f.config(&format!(
            r#"{{"launcher":{{"models":{{"codex":{codex}}}}}}}"#
        ));
        for (args, want) in launches.iter().zip(&baseline) {
            let out = f.run(args);
            assert!(
                out.status.success(),
                "{args:?} {codex}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let v: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(argv(&v), argv(want), "{args:?} {codex}");
            assert_eq!(v["env_keys"], want["env_keys"], "{args:?} {codex}");
            assert!(
                !v["notes"].to_string().contains("launcher.models"),
                "{args:?} {codex}: {}",
                v["notes"]
            );
            assert!(!String::from_utf8_lossy(&out.stdout).contains("SECRET"));
        }
    }
}

/// AC-6: a saved value adds a note with its key path and the output holds no other saved text.
#[test]
fn a_saved_value_adds_a_note_with_its_key_path() {
    let f = Fixture::new();
    f.config(SAVED);
    for (word, tool) in [("cc", "claude"), ("glm", "glm")] {
        let key = format!("launcher.models.{tool}");
        let out = f.run(&[word]);
        assert!(out.status.success(), "{word}");
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert!(notes(&v).contains(&key), "{word}: {}", notes(&v));
        assert!(!text.contains("SENTINEL-SAVED-TEXT"), "{word}: {text}");
    }
}

/// SPEC-20261123-glm-54-followups AC-2 (REQ-5, REQ-6, D-1): a saved `zai/glm-5.4[1m]` reaches the
/// argv as the bare `glm-5.4[1m]` (the same text as the launcher's alias values), and a
/// `zai/glm-5.3` saved before 5.4 still reaches it as `glm-5.3`; the saved-value note names the
/// key path. Dry run, synthetic HOME, no host started.
#[test]
fn a_saved_glm_54_reaches_the_argv_and_a_saved_53_still_does() {
    let f = Fixture::new();
    f.config(r#"{"launcher":{"models":{"glm":{"model":"zai/glm-5.4[1m]","effort":"high"}}}}"#);
    let launch = f.dry(&["glm"]);
    let a = argv(&launch);
    assert!(has_pair(&a, "--model", "glm-5.4[1m]"), "{a:?}");
    assert!(has_pair(&a, "--effort", "high"), "{a:?}");
    assert!(
        notes(&launch).contains("launcher.models.glm"),
        "{}",
        notes(&launch)
    );
    // The alias environment of the same launch is the same text, so the saved model is no
    // different from the alias it replaces.
    assert!(
        notes(&launch).contains("opus and fable to glm-5.4[1m]"),
        "{}",
        notes(&launch)
    );
    f.config(r#"{"launcher":{"models":{"glm":{"model":"zai/glm-5.3","effort":"low"}}}}"#);
    let older = argv(&f.dry(&["glm"]));
    assert!(has_pair(&older, "--model", "glm-5.3"), "{older:?}");
    assert!(has_pair(&older, "--effort", "low"), "{older:?}");
}

/// SPEC-20261215-config-models REQ-1 (D-3): `leader` and `agent` entries saved by an earlier
/// version are read again; a launch takes the leader entry and its note names that key path.
#[test]
fn old_role_entries_are_read() {
    let f = Fixture::new();
    f.config(
        r#"{"launcher":{"models":{"glm":{
            "leader":{"model":"zai/glm-5.4[1m]","effort":"high"},
            "agent":{"model":"zai/glm-5.3","effort":"low"}}}}}"#,
    );
    let v = f.dry(&["glm"]);
    let a = argv(&v);
    assert!(has_pair(&a, "--model", "glm-5.4[1m]"), "{a:?}");
    assert!(has_pair(&a, "--effort", "high"), "{a:?}");
    let all: Vec<String> = serde_json::from_value(v["notes"].clone()).unwrap();
    let ours: Vec<&String> = all
        .iter()
        .filter(|n| n.contains("launcher.models.glm"))
        .collect();
    assert_eq!(ours.len(), 1, "{all:?}");
    assert!(
        ours[0].contains("launcher.models.glm.leader"),
        "{}",
        ours[0]
    );
}

/// SPEC-20261123-glm-54-followups AC-3 (REQ-7): the built-in super-advisor template names, as the
/// model of the GLM carve-out, the launcher's own opus alias value without the `[1m]` marker —
/// read from the launcher's own pair list (`glm_env(None, None)`), so the wording follows the
/// launcher — and no longer says glm-5.3.
#[test]
fn the_super_advisor_template_names_the_launchers_glm_model() {
    let pairs = moai_cli::session::glm_env(None, None);
    let opus = pairs
        .iter()
        .find(|(key, _)| *key == "ANTHROPIC_DEFAULT_OPUS_MODEL")
        .map(|(_, value)| value.trim_end_matches("[1m]"))
        .expect("the launcher maps the opus alias");
    assert_eq!(
        opus, "glm-5.4",
        "the launcher's main model (SPEC glm-54-model)"
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("templates/bundle-packs/.claude/agents/moai/super-advisor.md");
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains(&format!("reasoning model ({opus})")),
        "the carve-out names {opus}"
    );
    assert!(
        !text.contains("glm-5.3"),
        "no stale glm-5.3 in the template"
    );
    // The catalog line of the template carries the hash of the file as it is now (AC-3).
    use sha2::{Digest, Sha256};
    let catalog: Value = serde_json::from_slice(
        &fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/bundle-packs/packs.json"))
            .unwrap(),
    )
    .unwrap();
    let mut listed = Vec::new();
    for pack in catalog["packs"].as_object().unwrap().values() {
        for entry in pack["entries"].as_array().unwrap() {
            if entry["path"] == ".claude/agents/moai/super-advisor.md" {
                listed.push(entry["sha256"].as_str().unwrap().to_string());
            }
        }
    }
    assert!(!listed.is_empty(), "super-advisor is listed in the catalog");
    let actual = format!("{:x}", Sha256::digest(text.as_bytes()));
    for sha in listed {
        assert_eq!(sha, actual, "the catalog hash of super-advisor.md");
    }
}

/// AC-6 (REQ-7, the start path): a saved glm choice reaches the started host with the saved model
/// and effort in its argv and the z.ai environment unchanged by the choice (endpoint, alias
/// mapping, the glm token). A stub `claude` records the arguments and the environment it was
/// started with.
#[test]
fn a_saved_glm_model_reaches_the_started_host() {
    let f = Fixture::new();
    f.config(SAVED);
    let stub = f.bin.path().join("claude");
    fs::write(
        &stub,
        "#!/bin/sh\nprintf '%s' \"${ANTHROPIC_AUTH_TOKEN-<unset>}\" > \"$MOAI_TEST_MARK/token\"\nprintf '%s' \"${ANTHROPIC_DEFAULT_OPUS_MODEL-<unset>}\" > \"$MOAI_TEST_MARK/opus\"\nprintf '%s' \"${ANTHROPIC_BASE_URL-<unset>}\" > \"$MOAI_TEST_MARK/base\"\nprintf '%s\\n' \"$@\" > \"$MOAI_TEST_MARK/args\"\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    let out = Command::new(crate::common::MOAI_BIN)
        .args(["glm"])
        .current_dir(f.project.path())
        .env("PATH", common::git::path_env_with(&[f.bin.path()]))
        .env("HOME", f.home.path())
        .env("USERPROFILE", f.home.path())
        .env("MOAI_TEST_MARK", f.bin.path())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env_remove("ZAI_API_KEY")
        .env("ANTHROPIC_AUTH_TOKEN", "moai-test-token-not-real")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The environment is the z.ai mapping of an unchanged launch: the alias still resolves to
    // glm-5.4[1m] even though the saved choice names the flash model, and the token is carried
    // under its two names.
    let seen_token = fs::read_to_string(f.bin.path().join("token")).unwrap();
    assert_eq!(seen_token, "moai-test-token-not-real");
    let seen_opus = fs::read_to_string(f.bin.path().join("opus")).unwrap();
    assert_eq!(seen_opus, "glm-5.4[1m]");
    let seen_base = fs::read_to_string(f.bin.path().join("base")).unwrap();
    assert_eq!(seen_base, "https://api.z.ai/api/anthropic");
    // The saved choice (zai/glm-5.3-flash / max) reaches the argv as the bare z.ai id.
    let args = fs::read_to_string(f.bin.path().join("args")).unwrap();
    let args: Vec<&str> = args.lines().collect();
    assert!(
        args.windows(2).any(|w| w == ["--model", "glm-5.3-flash"]),
        "{args:?}"
    );
    assert!(
        args.windows(2).any(|w| w == ["--effort", "max"]),
        "{args:?}"
    );
}

/// The alias values of the inline `--settings` object of a dry run, keyed by variable name.
fn settings_aliases(v: &Value) -> Value {
    let argv: Vec<String> = serde_json::from_value(v["argv"].clone()).unwrap();
    let at = argv
        .iter()
        .position(|a| a == "--settings")
        .expect("a glm launch carries one --settings");
    let object: Value = serde_json::from_str(&argv[at + 1]).unwrap();
    object["env"].clone()
}

/// AC-4 (REQ-2, REQ-7): a saved `launcher.glm_alias_model` of true pins every alias without the
/// flag; the run model is the role default (`opus`, resolved through the table → `glm-5.4[1m]`).
#[test]
fn the_alias_key_pins_the_launch_without_the_flag() {
    let f = Fixture::new();
    f.config(r#"{"launcher":{"glm_alias_model":true}}"#);
    let env = settings_aliases(&f.dry(&["glm"]));
    for key in [
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        "ANTHROPIC_DEFAULT_FABLE_MODEL",
    ] {
        assert_eq!(env[key], json!("glm-5.4[1m]"), "{key}");
    }
    let all: Vec<String> = serde_json::from_value(f.dry(&["glm"])["notes"].clone()).unwrap();
    assert!(
        all.iter().any(|n| n.contains("every alias to glm-5.4[1m]")),
        "{all:?}"
    );
}

/// REQ-7: a false key keeps the 2026-12-17 default table (sonnet on the flash model).
#[test]
fn the_alias_key_false_keeps_the_default_table() {
    let f = Fixture::new();
    f.config(r#"{"launcher":{"glm_alias_model":false}}"#);
    let env = settings_aliases(&f.dry(&["glm"]));
    assert_eq!(env["ANTHROPIC_DEFAULT_OPUS_MODEL"], json!("glm-5.4[1m]"));
    assert_eq!(
        env["ANTHROPIC_DEFAULT_SONNET_MODEL"],
        json!("glm-5.3-flash")
    );
    assert_eq!(env["ANTHROPIC_DEFAULT_HAIKU_MODEL"], json!("glm-5.3-flash"));
    assert_eq!(env["ANTHROPIC_DEFAULT_FABLE_MODEL"], json!("glm-5.4[1m]"));
}

/// REQ-9: a value that is neither true nor false refuses the launch naming the key path.
#[test]
fn a_non_boolean_alias_key_refuses_naming_the_key_path() {
    let f = Fixture::new();
    f.config(r#"{"launcher":{"glm_alias_model":"yes"}}"#);
    let out = f.run(&["glm"]);
    assert!(!out.status.success(), "a non-boolean key refuses");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("launcher.glm_alias_model"), "{text}");
    assert!(text.contains("true or false"), "{text}");
}
