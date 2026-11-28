//! The start-time settings object of a GLM lane (SPEC-20261122-glm-profile REQ-1, REQ-3).
//!
//! Claude Code takes one inline `--settings` JSON object with a higher rank than the user's
//! settings files, and the lane that gets it is the only one that changes: the shared config
//! root and the user's own session stay first-party Claude. The `env` block is the launcher's
//! GLM pair list as given, so the window declaration and every other pair have no second copy;
//! `apiKeyHelper` names the `key-helper` command by absolute path, so the key reaches the lane
//! through the vault and never as a value in this object. Claude Code runs that command with
//! `cmd` on Windows, where the lane keeps the token variable as well (`token_variable`).

use serde_json::{json, Map, Value};
use std::path::Path;

/// The provider whose key the helper prints for a GLM lane.
pub const PROVIDER: &str = "glm";

/// The shell Claude Code runs `apiKeyHelper` with: `cmd` on Windows, `/bin/sh` elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    Posix,
    Cmd,
}

impl Shell {
    /// The shell on the machine this binary runs on.
    pub fn host() -> Self {
        if cfg!(windows) {
            Shell::Cmd
        } else {
            Shell::Posix
        }
    }
}

/// Whether a GLM lane gets `ANTHROPIC_AUTH_TOKEN`: always for a token the caller exported. A
/// vault key is left to the helper alone (REQ-2) only under `/bin/sh`; under `cmd` no run has
/// confirmed the helper, so the credential path that works stays (SPEC Q3 (a)).
pub fn token_variable(key_from_env: bool, shell: Shell) -> bool {
    key_from_env || shell == Shell::Cmd
}

/// The object for `--settings`: `env` from `pairs` and, where `shell` can run it,
/// `apiKeyHelper` for `exe`. It holds no credential value: the pairs are the launcher's fixed
/// table and the helper is a command line.
pub fn object(pairs: &[(&str, &str)], exe: &Path, shell: Shell) -> Value {
    let env: Map<String, Value> = pairs
        .iter()
        .map(|(name, value)| (name.to_string(), Value::String(value.to_string())))
        .collect();
    let mut object = json!({ "env": env });
    if let Some(command) = helper_command(exe, PROVIDER, shell) {
        object["apiKeyHelper"] = Value::String(command);
    }
    object
}

/// The one `--settings` argument: the object as compact JSON.
pub fn argument(pairs: &[(&str, &str)], exe: &Path, shell: Shell) -> String {
    object(pairs, exe, shell).to_string()
}

/// `<exe> key-helper <provider>` as `shell` runs it: the absolute path of the running binary,
/// quoted for that shell. `None` when `shell` has no safe way to quote the path.
pub fn helper_command(exe: &Path, provider: &str, shell: Shell) -> Option<String> {
    let path = exe.to_string_lossy();
    let word = match shell {
        Shell::Posix => shell_word(&path),
        Shell::Cmd => cmd_word(&path)?,
    };
    Some(format!("{word} key-helper {provider}"))
}

/// `cmd` quotes with double quotes only. `%` expands inside them, `!` does with delayed
/// expansion on, and a double quote ends them: such a path gets no helper.
fn cmd_word(text: &str) -> Option<String> {
    (!text.contains(['%', '!', '"'])).then(|| format!("\"{text}\""))
}

fn shell_word(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./:@%+=,-".contains(c));
    if plain {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAIRS: [(&str, &str); 2] = [
        ("A_NAME", "a value"),
        ("CLAUDE_CODE_MAX_CONTEXT_TOKENS", "1000000"),
    ];

    #[test]
    fn the_object_holds_the_pair_list_and_the_helper_only() {
        let value = object(&PAIRS, Path::new("/opt/moai/bin/moai-cli"), Shell::Posix);
        let map = value.as_object().unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(value["env"]["A_NAME"], "a value");
        assert_eq!(value["env"]["CLAUDE_CODE_MAX_CONTEXT_TOKENS"], "1000000");
        assert_eq!(value["env"].as_object().unwrap().len(), PAIRS.len());
        assert_eq!(
            value["apiKeyHelper"],
            "/opt/moai/bin/moai-cli key-helper glm"
        );
    }

    #[test]
    fn the_argument_is_one_compact_json_object() {
        let text = argument(&PAIRS, Path::new("/x/moai"), Shell::Posix);
        assert!(!text.contains('\n'));
        let back: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back, object(&PAIRS, Path::new("/x/moai"), Shell::Posix));
    }

    fn command_for(path: &str, shell: Shell) -> Option<String> {
        helper_command(Path::new(path), "glm", shell)
    }

    #[test]
    fn a_path_a_shell_would_split_is_quoted() {
        assert_eq!(
            command_for("/Users/a b/moai", Shell::Posix).unwrap(),
            "'/Users/a b/moai' key-helper glm"
        );
        assert_eq!(
            command_for("/tmp/it's/moai", Shell::Posix).unwrap(),
            r"'/tmp/it'\''s/moai' key-helper glm"
        );
        assert_eq!(
            command_for("/tmp/safe-1.0/moai", Shell::Posix).unwrap(),
            "/tmp/safe-1.0/moai key-helper glm"
        );
    }

    #[test]
    fn on_cmd_the_helper_path_is_double_quoted() {
        assert_eq!(
            command_for(r"C:\Users\a b\moai.exe", Shell::Cmd).unwrap(),
            r#""C:\Users\a b\moai.exe" key-helper glm"#
        );
        assert_eq!(
            command_for(r"C:\moai\moai.exe", Shell::Cmd).unwrap(),
            r#""C:\moai\moai.exe" key-helper glm"#
        );
    }

    #[test]
    fn on_cmd_a_path_it_cannot_quote_gets_no_helper() {
        for path in [
            r"C:\%TEMP%\moai.exe",
            r"C:\a!b\moai.exe",
            "C:\\a\"b\\moai.exe",
        ] {
            assert_eq!(command_for(path, Shell::Cmd), None, "{path}");
            let value = object(&PAIRS, Path::new(path), Shell::Cmd);
            assert!(value.get("apiKeyHelper").is_none(), "{path}");
            assert_eq!(value["env"]["A_NAME"], "a value");
        }
    }
}
