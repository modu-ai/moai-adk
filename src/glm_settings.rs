//! The start-time settings object of a GLM lane (SPEC-20261122-glm-profile REQ-1, REQ-3).
//!
//! Claude Code takes one inline `--settings` JSON object with a higher rank than the user's
//! settings files, and the lane that gets it is the only one that changes: the shared config
//! root and the user's own session stay first-party Claude. The `env` block is the launcher's
//! GLM pair list as given, so the window declaration and every other pair have no second copy;
//! `apiKeyHelper` names the `key-helper` command by absolute path, so the key reaches the lane
//! through the vault and never as a value in this object.

use serde_json::{json, Map, Value};
use std::path::Path;

/// The provider whose key the helper prints for a GLM lane.
pub const PROVIDER: &str = "glm";

/// The object for `--settings`: `env` from `pairs` and `apiKeyHelper` for `exe`. It holds no
/// credential value: the pairs are the launcher's fixed table and the helper is a command line.
pub fn object(pairs: &[(&str, &str)], exe: &Path) -> Value {
    let env: Map<String, Value> = pairs
        .iter()
        .map(|(name, value)| (name.to_string(), Value::String(value.to_string())))
        .collect();
    json!({
        "env": env,
        "apiKeyHelper": helper_command(exe, PROVIDER),
    })
}

/// The one `--settings` argument: the object as compact JSON.
pub fn argument(pairs: &[(&str, &str)], exe: &Path) -> String {
    object(pairs, exe).to_string()
}

/// `<exe> key-helper <provider>` as Claude Code's shell runs it: the absolute path of the running
/// binary, single-quoted only when it holds a character a shell would split or expand.
pub fn helper_command(exe: &Path, provider: &str) -> String {
    format!(
        "{} key-helper {provider}",
        shell_word(&exe.to_string_lossy())
    )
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
        let value = object(&PAIRS, Path::new("/opt/moai/bin/moai-cli"));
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
        let text = argument(&PAIRS, Path::new("/x/moai"));
        assert!(!text.contains('\n'));
        let back: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back, object(&PAIRS, Path::new("/x/moai")));
    }

    #[test]
    fn a_path_a_shell_would_split_is_quoted() {
        assert_eq!(
            helper_command(Path::new("/Users/a b/moai"), "glm"),
            "'/Users/a b/moai' key-helper glm"
        );
        assert_eq!(
            helper_command(Path::new("/tmp/it's/moai"), "glm"),
            r"'/tmp/it'\''s/moai' key-helper glm"
        );
        assert_eq!(
            helper_command(Path::new("/tmp/safe-1.0/moai"), "glm"),
            "/tmp/safe-1.0/moai key-helper glm"
        );
    }
}
