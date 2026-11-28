//! The GLM profile through the real binary (SPEC-20261122-glm-profile, AC-1): `moai glm
//! --dry-run` answers the argv of a GLM lane with one inline `--settings` JSON object that
//! holds the launcher's GLM pair list and the key-helper command, and no credential value. A
//! claude lane gets none. Every case uses a temporary HOME, a temporary working directory and a
//! synthetic key made at run time; the real home and the real vault are never read.
#![cfg(unix)]

mod common;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;

/// A temporary HOME and, inside it, a working directory that is not a git work tree.
fn home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::TempDir::new().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir(home.join("work")).unwrap();
    (dir, home)
}

fn bin(home: &Path) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.current_dir(home.join("work"))
        .env("HOME", home)
        .env("GIT_CEILING_DIRECTORIES", home)
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .env_remove("Z_AI_API_KEY");
    cmd
}

/// Stores `key` in the shared vault folder with the binary's own `key-set`.
fn store(home: &Path, key: &str) {
    let mut child = bin(home)
        .args(["key-set", "glm", "--shared"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(key.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "key-set failed");
}

/// `(stdout JSON, all output)` of `<host> --name settings-test --dry-run`.
fn dry(home: &Path, host: &str, key: &str) -> (Value, String) {
    let out = bin(home)
        .args([host, "--name", "settings-test", "--dry-run"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let text = format!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(!text.contains(key), "key text in the launcher output");
    assert!(out.status.success(), "{host} dry run failed: {text}");
    (serde_json::from_str(&stdout).unwrap(), text)
}

/// Every file under `dir` with its bytes, to compare before and after.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, &mut out);
    out
}

fn argv(answer: &Value) -> Vec<String> {
    answer["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn ac1_a_glm_lane_gets_one_settings_object_with_the_pair_list_and_the_helper() {
    let (_d, home) = home();
    let key = format!("moai-test-key-{}-ac1", std::process::id());
    store(&home, &key);
    let before = snapshot(&home);

    let (answer, text) = dry(&home, "glm", &key);
    let argv = argv(&answer);
    let at: Vec<usize> = argv
        .iter()
        .enumerate()
        .filter(|(_, a)| a.as_str() == "--settings")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(at.len(), 1, "one --settings: {argv:?}");
    let object: Value = serde_json::from_str(&argv[at[0] + 1]).unwrap();
    let object = object.as_object().unwrap();
    let mut names: Vec<&str> = object.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["apiKeyHelper", "env"], "{object:?}");

    // The env block is the launcher's pair list, names and values, and nothing else.
    let env: BTreeMap<String, String> = object["env"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
        .collect();
    let pairs: BTreeMap<String, String> = moai_cli::session::GLM_ENV
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    assert_eq!(env, pairs);

    // The helper is the running binary's absolute path plus `key-helper glm`.
    let helper = object["apiKeyHelper"].as_str().unwrap();
    let path = helper.strip_suffix(" key-helper glm").expect(helper);
    let path = path.trim_matches('\'');
    assert!(Path::new(path).is_absolute(), "{helper}");
    assert_eq!(
        fs::canonicalize(path).unwrap(),
        fs::canonicalize(BIN).unwrap(),
        "{helper}"
    );

    // No credential value anywhere, and the dry run wrote nothing under HOME.
    assert!(!text.contains(&key));
    assert_eq!(snapshot(&home), before, "the dry run changed files");
    assert!(!home.join(".claude").exists(), "a config folder was made");
}

#[test]
fn ac1_a_claude_lane_gets_no_settings_object() {
    let (_d, home) = home();
    let key = format!("moai-test-key-{}-claude", std::process::id());
    let (answer, _) = dry(&home, "cc", &key);
    let argv = argv(&answer);
    assert!(
        !argv.iter().any(|a| a == "--settings"),
        "a claude lane stays first-party: {argv:?}"
    );
}
