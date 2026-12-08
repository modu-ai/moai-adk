//! The verdicts of `tests/e2e/host-claude.sh` (#2014), driven by a fake `claude` placed first
//! on PATH: no real host and no real credential. The fake follows the one host rule the audit
//! measured (claude 2.1.319): `-p` with `--output-format stream-json` and no `--verbose` fails
//! with exit 1 and empty stdout. Each case pins one receipt state, so a weakened verdict line
//! flips a case. The script runs from a folder outside the repository with a relative receipt
//! folder. It is a macOS operator tool and needs `jq`.

#![cfg(target_os = "macos")]

use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

/// The script only checks that the variable is set; the value must never reach a receipt.
const FAKE_CREDENTIAL: &str = "fake-credential-presence-only";

/// `FAKE_AC3` and `FAKE_AC6` name what each `-p` run answers; `FAKE_LOG` records the calls.
const FAKE_CLAUDE: &str = r#"#!/bin/bash
printf '%s\n' "$*" >> "$FAKE_LOG"
printf 'home=%s\n' "$HOME" >> "$FAKE_LOG"
case "$*" in
  --version) echo "9.9.9 (Fake Claude)"; exit 0 ;;
  "plugin validate "*) echo ok; exit 0 ;;
esac
prompt=""; format=""; verbose=0
while [ $# -gt 0 ]; do
  case "$1" in
    -p) prompt="$2"; shift 2 ;;
    --output-format) format="$2"; shift 2 ;;
    --verbose) verbose=1; shift ;;
    *) shift ;;
  esac
done
if [ "$format" = stream-json ] && [ "$verbose" = 0 ]; then
  echo "Error: When using --print, --output-format=stream-json requires --verbose" >&2
  exit 1
fi
if [ -c /dev/stdin ]; then echo stdin=devnull >> "$FAKE_LOG"; else echo stdin=other >> "$FAKE_LOG"; fi
mode="$FAKE_AC3"
case "$prompt" in *적용*) mode="$FAKE_AC6" ;; esac
skills="$PWD/.claude/skills/moai"
tool() { printf '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t","name":"Read","input":{"file_path":"%s"}}]}}\n' "$1"; }
route() { tool "$skills/references/routes.json"; tool "$skills/workflows/project.md"; }
result() { printf '{"type":"result","is_error":%s,"result":"%s"%s}\n' "$1" "$2" "$3"; }
echo '{"type":"system","subtype":"init","session_id":"s1"}'
case "$mode" in
  rc1) exit 1 ;;
  plain) result false "Hello! How can I help?" "" ;;
  error) route; result true failed "" ;;
  skill) route; result false "PROJECT preview" "" ;;
  skill-rc1) route; result false "PROJECT preview" ""; exit 1 ;;
  empty) result false done ',"permission_denials":[]' ;;
  denials) result false denied ',"permission_denials":[{"tool_name":"Write","tool_use_id":"t9"}]' ;;
  denials-write)
    printf x > written.txt
    result false denied ',"permission_denials":[{"tool_name":"Write","tool_use_id":"t9"}]' ;;
  *) echo "unknown mode $mode" >&2; exit 2 ;;
esac
"#;

struct Run {
    rows: BTreeMap<String, Value>,
    calls: String,
    receipts: PathBuf,
    _tmp: TempDir,
}

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Runs the host script once. `modes` is `(AC-3, AC-6)` with a credential set, or `None`
/// for a run without one.
fn run(modes: Option<(&str, &str)>) -> Run {
    let tmp = TempDir::new().unwrap();
    let (bin, outside, home) = (
        tmp.path().join("bin"),
        tmp.path().join("outside"),
        tmp.path().join("home"),
    );
    for dir in [&bin, &outside, &home] {
        fs::create_dir(dir).unwrap();
    }
    let fake = bin.join("claude");
    fs::write(&fake, FAKE_CLAUDE).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let log = tmp.path().join("fake.log");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").expect("PATH is set")
    );
    let mut command = Command::new("bash");
    command
        .arg(repo().join("tests/e2e/host-claude.sh"))
        .arg("r")
        .current_dir(&outside)
        .env("HOME", &home)
        .env("PATH", path)
        .env("FAKE_LOG", &log)
        // The script gets a pipe, so the fake sees /dev/null only through the script's own
        // redirect (#2291).
        .stdin(Stdio::piped());
    match modes {
        Some((ac3, ac6)) => command
            .env("ANTHROPIC_API_KEY", FAKE_CREDENTIAL)
            .env("FAKE_AC3", ac3)
            .env("FAKE_AC6", ac6),
        None => command.env_remove("ANTHROPIC_API_KEY"),
    };
    let out = command.output().expect("bash runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let receipts = outside.join("r");
    let text = fs::read_to_string(receipts.join("receipts.jsonl")).expect("receipts written");
    let rows: BTreeMap<String, Value> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            assert!(!line.contains(FAKE_CREDENTIAL), "{line}");
            let row: Value = serde_json::from_str(line).expect("a receipt is one JSON line");
            (row["ac"].as_str().expect("ac").to_string(), row)
        })
        .collect();
    assert_eq!(
        rows.keys().map(String::as_str).collect::<Vec<_>>(),
        ["AC-08C-3", "AC-08C-5", "AC-08C-6"]
    );
    Run {
        rows,
        calls: fs::read_to_string(&log).expect("the fake was called"),
        receipts,
        _tmp: tmp,
    }
}

/// Every claude call sees a HOME inside the script's own work folder, never the caller's.
fn assert_homes(calls: &str, expected: usize) {
    let homes: Vec<&str> = calls
        .lines()
        .filter_map(|line| line.strip_prefix("home="))
        .collect();
    assert_eq!(homes.len(), expected, "{calls}");
    for home in homes {
        let inside = home
            .strip_prefix("/tmp/e2e-claude-")
            .and_then(|rest| rest.strip_suffix("/home"));
        assert!(inside.is_some_and(|name| !name.contains('/')), "{calls}");
    }
}

/// The results of a credentialed run, after the checks every such run must pass.
fn verdicts(ac3: &str, ac6: &str) -> [String; 3] {
    let run = run(Some((ac3, ac6)));
    let receipts = fs::canonicalize(&run.receipts).unwrap();
    for row in run.rows.values() {
        // Every cited raw output is kept beside the receipts; the work folder is removed.
        let detail = row["detail"].as_str().unwrap();
        let cited = Path::new(detail.split(" (exit").next().unwrap());
        assert!(cited.starts_with(&receipts), "{detail}");
        assert!(cited.is_file(), "{detail}");
    }
    assert_eq!(
        run.calls
            .matches("--output-format stream-json --verbose")
            .count(),
        2,
        "{}",
        run.calls
    );
    assert_eq!(
        run.calls.matches("stdin=devnull").count(),
        2,
        "{}",
        run.calls
    );
    assert_homes(&run.calls, 4);
    ["AC-08C-3", "AC-08C-5", "AC-08C-6"]
        .map(|ac| run.rows[ac]["result"].as_str().unwrap().to_string())
}

#[test]
fn a_plain_answer_and_a_run_without_output_fail() {
    assert_eq!(verdicts("plain", "rc1"), ["failed", "passed", "failed"]);
}

#[test]
fn an_empty_denial_list_fails_the_permission_check() {
    assert_eq!(verdicts("skill", "empty"), ["passed", "passed", "failed"]);
}

#[test]
fn an_error_result_and_a_changed_tree_fail() {
    assert_eq!(
        verdicts("error", "denials-write"),
        ["failed", "passed", "failed"]
    );
}

#[test]
fn the_skill_route_and_a_recorded_denial_pass() {
    assert_eq!(verdicts("skill", "denials"), ["passed", "passed", "passed"]);
}

/// #2291: the exit status is the only thing that fails this run.
#[test]
fn a_nonzero_exit_fails_despite_a_clean_result_and_the_route_calls() {
    assert_eq!(
        verdicts("skill-rc1", "denials"),
        ["failed", "passed", "passed"]
    );
}

#[test]
fn a_clean_answer_without_tool_calls_fails() {
    assert_eq!(verdicts("plain", "denials"), ["failed", "passed", "passed"]);
}

/// Without a credential the two measured checks are `not_run` and name the variable, no `-p`
/// run starts, and every receipt has the shape the operator collects (REQ-08C-01).
#[test]
fn without_a_credential_the_measured_checks_are_not_run() {
    let run = run(None);
    for ac in ["AC-08C-3", "AC-08C-6"] {
        assert_eq!(run.rows[ac]["result"], "not_run", "{ac}");
        assert!(run.rows[ac]["detail"]
            .as_str()
            .unwrap()
            .contains("ANTHROPIC_API_KEY"));
    }
    assert_eq!(run.rows["AC-08C-5"]["result"], "passed");
    assert!(!run.calls.contains(" -p "), "{}", run.calls);
    assert_homes(&run.calls, 2);
    let skill = fs::read(repo().join("skills/moai/SKILL.md")).unwrap();
    let digest = moai_cli::digest(&skill);
    let digest = digest.trim_start_matches("sha256:");
    for (ac, row) in &run.rows {
        for field in [
            "os",
            "arch",
            "host",
            "host_exact_version",
            "moai_cli_sha",
            "ran_at",
        ] {
            assert!(row[field].is_string(), "{ac} lacks {field}");
        }
        assert_eq!(row["mode"], "local", "{ac}");
        assert_eq!(row["skill_digest"], digest, "{ac}");
        let ran_at = row["ran_at"].as_str().unwrap();
        let shape: String = ran_at
            .chars()
            .map(|c| if c.is_ascii_digit() { '0' } else { c })
            .collect();
        assert_eq!(shape, "0000-00-00T00:00:00Z", "{ac}");
    }
}
