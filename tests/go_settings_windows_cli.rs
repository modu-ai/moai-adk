//! SPEC-20261214-windows-launcher-exe REQ-1, REQ-3: `install.ps1` copies the version binary to
//! `path` instead of linking it, and the Go settings cleanup accepts that copy. Windows only; the
//! shell-script cases of `go_settings_cli` are Unix only.
//!
//! The case builds a temporary Go-generation project and a temporary HOME; nothing outside the
//! temporary folder is read or written.

#![cfg(windows)]

mod common;

use common::CleanEnv as _;
use serde_json::{json, Value};
use std::fs;

#[test]
fn an_installed_copy_of_the_version_binary_is_the_launcher() {
    let tmp = tempfile::tempdir().unwrap();
    let (home, root) = (tmp.path().join("home"), tmp.path().join("project"));
    let state = home.join(moai_cli::home_root::MOAI_DIR);
    let file = format!("moai{}", std::env::consts::EXE_SUFFIX);
    for dir in [state.join("versions/4.2650.0/bin"), state.join("path")] {
        fs::create_dir_all(&dir).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_moai"), dir.join(&file)).unwrap();
    }
    // A Go-generation project by its config pair alone, with the Go tool's status line.
    let dir = moai_cli::PROJECT_STATE_DIR;
    let settings = json!({
        "statusLine": {"type": "command",
                       "command": format!("$CLAUDE_PROJECT_DIR/{dir}/status_line.sh")}
    });
    for (rel, body) in [
        (format!("{dir}/config/config.yaml"), "user: {}\n".into()),
        (
            format!("{dir}/config/sections/system.yaml"),
            "moai:\n  version: v3.2.1\n".into(),
        ),
        (".claude/settings.json".to_string(), settings.to_string()),
    ] {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_moai"))
        .args(["go-settings-plan", root.to_str().unwrap()])
        .clean_env()
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));

    assert_eq!(v["result"]["action"], json!("replace"), "{v}");
    // The status line names the copy without the suffix.
    assert_eq!(
        v["result"]["launcher"],
        json!({
            "path": format!("$HOME/{}/path/moai", moai_cli::home_root::MOAI_DIR),
            "state": "rust"
        }),
        "{v}"
    );
}
