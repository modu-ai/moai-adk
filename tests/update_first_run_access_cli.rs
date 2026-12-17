//! SPEC-20261211-first-run-choices (AC-2): the model step of `moai update` asks the permission
//! mode of a plain `moai cc` once, saves it as `launcher.role_access` through the digest-bound
//! apply with a receipt that reverts, and opens again while that key is absent. The tests feed
//! captured input and read captured output in a temporary HOME; the real HOME is never touched.

#![cfg(unix)]

use moai_cli::update::{model_step_opens, models_saved};
use moai_cli::update_models::{revert, settings_path, stage_with};
use serde_json::{json, Value};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const QUESTION: &str = "In which permission mode should `moai cc` start?";
const PERMISSION: &str = "user-pick:update-models";

struct Home {
    _tmp: TempDir,
    path: PathBuf,
}

/// A temporary HOME; `claude` makes Claude Code count as installed.
fn home(claude: bool) -> Home {
    let tmp = TempDir::new().unwrap();
    let path = fs::canonicalize(tmp.path()).unwrap().join("home");
    fs::create_dir_all(&path).unwrap();
    if claude {
        fs::create_dir_all(path.join(".claude")).unwrap();
    }
    Home { _tmp: tmp, path }
}

fn write_settings(home: &Path, body: &str) -> PathBuf {
    let path = settings_path(home);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, body).unwrap();
    path
}

fn run_stage(home: &Path, input: &str) -> (Value, String) {
    let mut out = Vec::new();
    let result = stage_with(home, &mut Cursor::new(input.to_string()), &mut out, false);
    (result, String::from_utf8(out).unwrap())
}

fn role_access(path: &Path) -> Option<Value> {
    let saved: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    saved["launcher"].get("role_access").cloned()
}

/// REQ-5, REQ-6: Enter keeps auto mode and a yes saves it; `2` saves the bypass. The preview names
/// the saved value, and the model pick is saved in the same write.
#[test]
fn a_yes_saves_the_permission_mode_the_person_picked() {
    for (answer, want) in [("\n", "auto"), ("2\n", "full")] {
        let h = home(true);
        // Tool, model and effort of the leader and of the agent, the permission answer, then the
        // save answer.
        let (result, out) = run_stage(&h.path, &format!("\n\n\n\n\n{answer}y\n"));
        assert_eq!(result["state"], json!("applied"), "{result}");
        assert_eq!(result["access"], json!(want), "{result}");
        assert!(out.contains(QUESTION), "{out}");
        assert!(
            out.contains(&format!(
                "permission mode of `moai cc`: nothing saved -> {want}"
            )),
            "{out}"
        );
        let path = settings_path(&h.path);
        assert_eq!(role_access(&path), Some(json!(want)));
        let saved: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        for role in ["leader", "agent"] {
            assert!(saved["launcher"]["models"]["claude"][role]["model"].is_string());
        }
    }
}

/// REQ-6: the receipt of the save puts the settings file back as it was.
#[test]
fn the_receipt_reverts_the_saved_permission_mode() {
    let h = home(true);
    let (result, _) = run_stage(&h.path, "\n\n\n\n\n\ny\n");
    assert_eq!(result["state"], json!("applied"), "{result}");
    let receipt = result["receipt"].as_str().unwrap().to_string();
    let path = settings_path(&h.path);
    assert!(path.exists());
    let undone = revert(&h.path, &receipt, PERMISSION).unwrap();
    assert_eq!(undone["state"], json!("reverted"), "{undone}");
    assert!(!path.exists(), "the file did not exist before the save");
    // A saved file is put back byte for byte.
    let body = r#"{"keep":1,"launcher":{"advisor":"x"}}"#;
    write_settings(&h.path, body);
    let (result, _) = run_stage(&h.path, "\n\n\n\n\n2\ny\n");
    assert_eq!(result["state"], json!("applied"), "{result}");
    assert_eq!(role_access(&path), Some(json!("full")));
    revert(&h.path, result["receipt"].as_str().unwrap(), PERMISSION).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), body);
}

/// REQ-7: a no at the save question writes nothing, and a settings file that cannot be used is an
/// error that leaves the file as it was.
#[test]
fn a_no_and_an_unusable_file_leave_the_settings_as_they_are() {
    let h = home(true);
    let (result, _) = run_stage(&h.path, "\n\n\n\n\n2\nn\n");
    assert_eq!(result["state"], json!("declined"), "{result}");
    assert!(!settings_path(&h.path).exists());

    let h = home(true);
    let body = "SECRET-MARKER: [not json";
    let path = write_settings(&h.path, body);
    let (result, out) = run_stage(&h.path, "\n\n\n\n\n\ny\n");
    assert_eq!(result["state"], json!("error"), "{result}");
    assert!(!result.to_string().contains("SECRET-MARKER"), "{result}");
    assert!(!out.contains("SECRET-MARKER"), "{out}");
    assert_eq!(fs::read_to_string(&path).unwrap(), body);
}

/// REQ-5, REQ-8: once `launcher.role_access` holds a value (also `prompt`, which the question
/// never offers) the question is not asked and the value is never replaced.
#[test]
fn a_saved_value_is_never_asked_again_or_replaced() {
    for saved in ["auto", "full", "prompt"] {
        let h = home(true);
        let body = format!(r#"{{"launcher":{{"role_access":"{saved}"}}}}"#);
        write_settings(&h.path, &body);
        let (result, out) = run_stage(&h.path, "\n\n\n\n\ny\n");
        assert_eq!(result["state"], json!("applied"), "{saved}: {result}");
        assert!(!out.contains(QUESTION), "{saved}: {out}");
        assert_eq!(role_access(&settings_path(&h.path)), Some(json!(saved)));
    }
}

/// REQ-5: without Claude Code installed the question is not asked (the glm host is in the bypass
/// whatever is saved), and nothing about it is written.
#[test]
fn no_claude_no_permission_question() {
    let h = home(false);
    // Tool pick: glm only; its leader and agent model and effort; an empty key line skips the
    // key.
    let (result, out) = run_stage(&h.path, "2\n\n\n\n\n\nn\n");
    assert!(!out.contains(QUESTION), "{out}");
    assert_ne!(result["state"], json!("error"), "{result}");
    assert!(result["access"].is_null(), "{result}");
    assert!(role_access(&settings_path(&h.path)).is_none());
}

/// REQ-8: the model step opens while `launcher.role_access` is absent, also when models are
/// saved, and stays closed once it is there, without Claude Code, and for a scripted run.
#[test]
fn the_step_opens_while_the_key_is_absent() {
    let models = r#""models":{"claude":{"model":"claude-opus-5-5","effort":"medium"}}"#;
    let cases = [
        (true, format!(r#"{{"launcher":{{{models}}}}}"#), false),
        (
            true,
            format!(r#"{{"launcher":{{"role_access":"auto",{models}}}}}"#),
            true,
        ),
        (false, format!(r#"{{"launcher":{{{models}}}}}"#), true),
    ];
    for (claude, body, saved) in cases {
        let h = home(claude);
        write_settings(&h.path, &body);
        assert_eq!(models_saved(&h.path), saved, "{claude} {body}");
        assert_eq!(
            model_step_opens(false, true, false, models_saved(&h.path)),
            !saved,
            "{claude} {body}"
        );
        assert!(!model_step_opens(true, true, false, false), "scripted");
    }
}
