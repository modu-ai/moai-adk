//! Issue #2053: `moai-cli cc|glm` composes a plain host session: no role,
//! no session name and, since #2359 (user decision 2026-11-10, comment 6760976883), no
//! permission flag at all — the host starts in the mode its own settings choose. Every case
//! uses `--dry-run` in a temporary git project; no host is started (AC-4 stays not_run).
mod common;
use serde_json::{json, Value};
use std::process::Command;

/// Runs the launcher with a clean advisor/GLM environment in a fresh git project (so no
/// session folder of this repository is touched); `token` sets a dummy
/// GLM token.
fn dry(args: &[&str], token: Option<&str>) -> (i32, Value, String) {
    let project = tempfile::tempdir().unwrap();
    let init = common::git::command()
        .args(["init", "-q"])
        .current_dir(project.path())
        .status()
        .unwrap();
    assert!(init.success());
    let mut cmd = Command::new(crate::common::MOAI_BIN);
    cmd.args(args)
        .arg("--dry-run")
        .current_dir(project.path())
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        // No home, so no key file (#2359) can stand in for the token.
        .env(
            "HOME",
            std::env::temp_dir().join("moai-cli-test-no-such-home"),
        );
    if let Some(t) = token {
        cmd.env("ANTHROPIC_AUTH_TOKEN", t);
    }
    let out = cmd.output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v = without_settings(serde_json::from_str(&stdout).unwrap_or(Value::Null));
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    (
        out.status.code().unwrap_or(-1),
        v,
        format!("{stdout}{stderr}"),
    )
}
/// A GLM lane's argv carries one inline `--settings` object (SPEC-20261122-glm-profile). These
/// tests judge the rest of the command, so the pair is taken out of the answer's argv.
fn without_settings(mut v: Value) -> Value {
    if let Some(argv) = v["argv"].as_array_mut() {
        if let Some(at) = argv.iter().position(|a| a == "--settings") {
            argv.drain(at..=at + 1);
        }
    }
    v
}
fn argv(v: &Value) -> Vec<String> {
    serde_json::from_value(v["argv"].clone()).unwrap()
}

#[test]
fn roleless_cc_is_a_plain_claude_session() {
    let (code, v, _) = dry(&["cc"], None);
    assert_eq!(code, 0);
    assert_eq!(v["role"], Value::Null, "REQ-5");
    assert_eq!(v["name"], Value::Null);
    let a = argv(&v);
    assert!(!a.iter().any(|x| x == "--name"), "AC-1: no session name");
    assert!(
        !a.iter().any(|x| x == "--dangerously-skip-permissions"),
        "AC-1: no bypass flag without a role (#2359)"
    );
    // User decision 2026-11-08 (HOLD-L1 = A, #2062): the launcher's Claude model/effort
    // defaults; no advisor since the user decision of 2026-11-12 (#2476).
    const { assert!(moai_cli::session::ROLELESS_LAUNCHER_DEFAULTS) };
    assert_eq!(
        a,
        [
            "claude",
            "--model",
            "opus",
            "--effort",
            "medium",
            "--permission-mode",
            "auto"
        ]
    );
    let notes = v["notes"].to_string();
    assert!(!notes.contains("HOLD"), "decided, no HOLD wording: {notes}");
    assert!(notes.contains("user decision 2026-11-08: A"), "{notes}");
    assert!(notes.contains("no role"));
    assert!(notes.contains("--permission-mode auto"), "{notes}");
    // Options still apply; an explicit name is passed through, a role is never guessed.
    let (_, v, _) = dry(
        &["cc", "--name", "mine", "--model", "sonnet", "--no-advisor"],
        None,
    );
    assert_eq!(v["role"], Value::Null);
    assert_eq!(
        argv(&v),
        [
            "claude",
            "--name",
            "mine",
            "--model",
            "sonnet",
            "--effort",
            "medium",
            "--permission-mode",
            "auto"
        ]
    );
    // `--permissions` is accepted and changes nothing: there is no flag to remove.
    let (_, v, _) = dry(&["cc", "--permissions"], None);
    assert_eq!(
        argv(&v),
        ["claude", "--model", "opus", "--effort", "medium"]
    );
    // The retired role flags are refused (tests/launcher_retire_role_flags.rs).
    let (code, _, _) = dry(&["cc", "-l", "-a"], None);
    assert_eq!(code, 1);
}

#[test]
fn roleless_glm_keeps_the_token_check() {
    // Without the token: blocked, naming the variable only.
    let (code, _, text) = dry(&["glm"], None);
    assert_ne!(code, 0);
    assert!(text.contains("ANTHROPIC_AUTH_TOKEN"));
    // With a dummy token: names only, never the value; no name, no permission flag and no
    // advisor on glm.
    let dummy = "moai-dummy-token-value";
    let (code, v, text) = dry(&["glm"], Some(dummy));
    assert_eq!(code, 0);
    assert!(!text.contains(dummy), "token value echoed");
    assert_eq!(v["role"], Value::Null);
    assert_eq!(
        v["env_keys"],
        json!([
            "CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS",
            "ANTHROPIC_BASE_URL",
            "API_TIMEOUT_MS",
            "ANTHROPIC_DEFAULT_OPUS_MODEL",
            "ANTHROPIC_DEFAULT_SONNET_MODEL",
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
            "ANTHROPIC_DEFAULT_FABLE_MODEL",
            "CLAUDE_CODE_AUTO_COMPACT_WINDOW",
            "CLAUDE_CODE_MAX_CONTEXT_TOKENS",
            "ANTHROPIC_AUTH_TOKEN",
            "Z_AI_API_KEY",
            "CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS",
            "CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS",
            "CLAUDE_CODE_RETRY_WATCHDOG",
            "CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS"
        ])
    );
    assert_eq!(
        argv(&v),
        [
            "claude",
            "--model",
            "opus",
            "--effort",
            "medium",
            "--dangerously-skip-permissions"
        ]
    );
}

/// A launch named with `--name` composes the same argv as an unnamed one plus the name
/// (SPEC-20261124-launcher-retire-role-flags REQ-1): no role and no table row of a role.
#[test]
fn a_named_launch_is_the_unnamed_argv_plus_the_name() {
    let (_, v, _) = dry(&["cc", "--name", "lane-1"], None);
    assert_eq!(v["role"], Value::Null);
    assert_eq!(
        argv(&v),
        [
            "claude",
            "--name",
            "lane-1",
            "--model",
            "opus",
            "--effort",
            "medium",
            "--permission-mode",
            "auto"
        ]
    );
    let (_, v, _) = dry(&["glm", "--name", "lane-1"], Some("moai-dummy-token-value"));
    assert_eq!(
        argv(&v),
        [
            "claude",
            "--name",
            "lane-1",
            "--model",
            "opus",
            "--effort",
            "medium",
            "--dangerously-skip-permissions"
        ]
    );
    // The legacy `session` subcommand is unchanged too: it starts no role session of the
    // launcher, so it keeps opus/medium and does not take the default table.
    let (_, v, _) = dry(&["session", "--name", "s1"], None);
    assert_eq!(v["role"], "agent");
    assert_eq!(
        argv(&v),
        ["claude", "--name", "s1", "--model", "opus", "--effort", "medium"]
    );
}
