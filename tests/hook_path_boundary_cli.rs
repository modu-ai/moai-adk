//! SPEC-20261130-forbidden-path-hook: the `forbidden_paths` key of the project profile. Real
//! binary against a temporary project; HOME is set only on the child processes, never on this
//! process.
#![cfg(unix)]

mod common;

use common::home::TempHome;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

/// The fixture patterns of the SPEC's Acceptance section.
const PATTERNS: [&str; 2] = ["website-handoff*", "target/migration-reports"];

/// A word inside every refused value that has room for one: it must never reach an answer.
const MARKER: &str = "fpmarker";

/// A project folder with no profile yet, under the temporary HOME.
fn project(home: &TempHome) -> PathBuf {
    let dir = home.path().join("work").join("demo");
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn profile_file(project: &Path) -> PathBuf {
    project
        .join(moai_cli::state_root::MOAI_DIR)
        .join("project.yaml")
}

fn profile_with(forbidden: Option<&Value>) -> Value {
    let mut profile = common::cli::profile(None);
    if let Some(forbidden) = forbidden {
        profile["forbidden_paths"] = forbidden.clone();
    }
    profile
}

/// Runs `moai ARGS` in `project` with `input` (JSON) on stdin, in a clean environment whose
/// HOME is the temporary one.
fn run(home: &TempHome, project: &Path, args: &[&str], input: &Value) -> Output {
    let mut child = home
        .command(args)
        .current_dir(project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, input.to_string().as_bytes());
    child.wait_with_output().unwrap()
}

fn plan(home: &TempHome, project: &Path, input: &Value) -> Output {
    run(
        home,
        project,
        &["project-plan", project.to_str().unwrap()],
        input,
    )
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn planned(home: &TempHome, project: &Path, input: &Value) -> Value {
    let out = plan(home, project, input);
    assert!(out.status.success(), "plan refused: {}", said(&out));
    common::cli::ok_result(&out)
}

fn apply(home: &TempHome, project: &Path, plan: &Value) {
    let out = run(
        home,
        project,
        &[
            "project-apply",
            project.to_str().unwrap(),
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        plan,
    );
    assert!(out.status.success(), "apply refused: {}", said(&out));
}

fn written(project: &Path) -> Value {
    serde_json::from_slice(&fs::read(profile_file(project)).unwrap()).unwrap()
}

/// SPEC-20261130-forbidden-path-hook AC-1 (REQ-1, and the passing side of the REQ-2 limits).
#[test]
fn fp_profile_accepts_the_key() {
    // A profile without the key plans and writes as before: the key appears nowhere.
    let home = TempHome::new();
    let bare = project(&home);
    let first = planned(&home, &bare, &profile_with(None));
    assert!(!first.to_string().contains("forbidden_paths"), "{first}");
    apply(&home, &bare, &first);
    assert!(written(&bare).get("forbidden_paths").is_none());
    let (read, _) = moai_cli::profile::read_profile(&bare).unwrap();
    assert!(serde_json::to_value(&read)
        .unwrap()
        .get("forbidden_paths")
        .is_none());

    // 64 patterns and a pattern of 512 characters (not bytes) are the last that pass.
    let sixty_four: Vec<String> = (0..64).map(|i| format!("folder{i}")).collect();
    let longest = "\u{e9}".repeat(512);
    // Close to a refused shape without being one.
    let near_misses = [
        "a..b", "..a", "a..", "a/~b", "a!", "*", "?x", "a*/*b", ".env",
    ];
    for forbidden in [
        json!({"patterns": PATTERNS}),
        json!({"patterns": PATTERNS, "mode": "observe"}),
        json!({"patterns": PATTERNS, "mode": "enforce"}),
        json!({"patterns": sixty_four}),
        json!({"patterns": [longest]}),
        json!({"patterns": near_misses}),
    ] {
        let home = TempHome::new();
        let project = project(&home);
        let input = profile_with(Some(&forbidden));

        let first = planned(&home, &project, &input);
        assert_eq!(first["action"], "create", "{first}");
        assert_eq!(first["profile"]["forbidden_paths"], forbidden);
        apply(&home, &project, &first);
        assert_eq!(written(&project)["forbidden_paths"], forbidden);

        let (read, _) = moai_cli::profile::read_profile(&project).unwrap();
        assert_eq!(
            serde_json::to_value(&read).unwrap()["forbidden_paths"],
            forbidden
        );
        let again = planned(&home, &project, &input);
        assert_eq!(again["action"], "unchanged", "{again}");
    }
}

/// SPEC-20261130-forbidden-path-hook AC-2 (REQ-2): both a plan input and a hand-edited file are
/// refused with the key named and no value shown.
#[test]
fn fp_profile_refuses_a_bad_list() {
    let one = |pattern: &str| json!({"patterns": [pattern]});
    let marked = |tail: &str| one(&format!("{MARKER}{tail}"));
    let sixty_five: Vec<String> = (0..65).map(|i| format!("{MARKER}{i}")).collect();
    let too_long = format!("{MARKER}{}", "x".repeat(513 - MARKER.len()));
    let cases = [
        (
            "another field",
            json!({"patterns": [MARKER], "other": MARKER}),
        ),
        ("no patterns field", json!({"mode": "observe"})),
        (
            "another mode word",
            json!({"patterns": [MARKER], "mode": MARKER}),
        ),
        (
            "a mode that is no string",
            json!({"patterns": [MARKER], "mode": 1}),
        ),
        ("patterns that is no list", json!({"patterns": MARKER})),
        ("a pattern that is no string", json!({"patterns": [1]})),
        ("a value that is no object", json!(MARKER)),
        ("an empty list", json!({"patterns": []})),
        ("65 patterns", json!({"patterns": sixty_five})),
        ("an empty pattern", one("")),
        ("513 characters", one(&too_long)),
        ("a leading slash", one(&format!("/{MARKER}"))),
        ("a leading tilde", one(&format!("~{MARKER}"))),
        ("a leading bang", one(&format!("!{MARKER}"))),
        ("a double star segment", marked("/**")),
        ("a double star in a name", marked("**")),
        ("only two dots", one("..")),
        ("a leading parent segment", one(&format!("../{MARKER}"))),
        ("an inner parent segment", marked("/../x")),
        ("a trailing parent segment", marked("/..")),
        ("a newline", marked("\n")),
        ("a tab", marked("\t")),
        ("a NUL", marked("\u{0}")),
        ("a delete character", marked("\u{7f}")),
        (
            "a bad pattern after a good one",
            json!({"patterns": [MARKER, format!("/{MARKER}")]}),
        ),
    ];
    for (why, forbidden) in cases {
        let input = profile_with(Some(&forbidden));

        // The value written by hand is refused on read.
        let edited_home = TempHome::new();
        let edited = project(&edited_home);
        fs::create_dir_all(profile_file(&edited).parent().unwrap()).unwrap();
        fs::write(profile_file(&edited), input.to_string()).unwrap();
        let error = moai_cli::profile::read_profile(&edited)
            .err()
            .unwrap_or_else(|| panic!("{why}: the hand-edited file was read"));
        assert!(
            error.contains("profile field forbidden_paths;"),
            "{why}: the read refusal does not name the key: {error}"
        );
        assert!(!error.contains(MARKER), "{why}: a value is shown: {error}");

        // The same value as a plan input is refused and nothing is written.
        let home = TempHome::new();
        let project = project(&home);
        let out = plan(&home, &project, &input);
        let answer = said(&out);
        assert!(!out.status.success(), "{why}: accepted: {answer}");
        assert!(
            answer.contains("profile field forbidden_paths;"),
            "{why}: the plan refusal does not name the key: {answer}"
        );
        assert!(
            !answer.contains(MARKER),
            "{why}: a value is shown: {answer}"
        );
        assert!(
            !profile_file(&project).exists(),
            "{why}: a refused plan wrote a profile"
        );
    }
}
