//! SPEC-20261130-forbidden-path-hook: the `forbidden_paths` key of the project profile and the
//! path judgment of `tool-preflight`. Real binary against a temporary project; HOME is set only
//! on the child processes, never on this process.
#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::hook_engine::ENGINE_LOG;
use moai_cli::hook_path_boundary::{
    ANCESTOR_WALK, BAD_LIST, FORBIDDEN_PATH, OUTSIDE_WALK, UNREAD_WALK,
};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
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

/// Every `forbidden_paths` value the profile refuses, with what is wrong about it.
fn bad_lists() -> Vec<(&'static str, Value)> {
    let one = |pattern: &str| json!({"patterns": [pattern]});
    let marked = |tail: &str| one(&format!("{MARKER}{tail}"));
    let sixty_five: Vec<String> = (0..65).map(|i| format!("{MARKER}{i}")).collect();
    let too_long = format!("{MARKER}{}", "x".repeat(513 - MARKER.len()));
    vec![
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
    ]
}

/// SPEC-20261130-forbidden-path-hook AC-2 (REQ-2): both a plan input and a hand-edited file are
/// refused with the key named and no value shown.
#[test]
fn fp_profile_refuses_a_bad_list() {
    for (why, forbidden) in bad_lists() {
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

// ------------------------------------------------------------------ the judgment

const SESSION: &str = "fp-session";

/// The fixture list with `mode`, or with no `mode` at all.
fn list(mode: Option<&str>) -> Value {
    let mut list = json!({ "patterns": PATTERNS });
    if let Some(mode) = mode {
        list["mode"] = json!(mode);
    }
    list
}

fn enforce() -> Value {
    list(Some("enforce"))
}

/// An enforcing list of `patterns`.
fn enforcing(patterns: &[&str]) -> Value {
    json!({"patterns": patterns, "mode": "enforce"})
}

fn write_profile(folder: &Path, forbidden: Option<&Value>) {
    fs::create_dir_all(profile_file(folder).parent().unwrap()).unwrap();
    fs::write(profile_file(folder), profile_with(forbidden).to_string()).unwrap();
}

/// A checkout (a folder with a `.git` entry) at `<home>/<rel>` with a profile.
fn checkout_at(home: &TempHome, rel: &str, forbidden: Option<&Value>) -> PathBuf {
    let dir = home.path().join(rel);
    fs::create_dir_all(dir.join(".git")).unwrap();
    write_profile(&dir, forbidden);
    dir
}

fn call_of(tool: &str, tool_input: Value, cwd: &Path) -> Value {
    json!({"session_id": SESSION, "hook_event_name": "PreToolUse", "tool_name": tool,
           "tool_use_id": "t1", "tool_input": tool_input, "cwd": cwd})
}

fn bash(command: &str, cwd: &Path) -> Value {
    call_of("Bash", json!({ "command": command }), cwd)
}

/// The stdout of one real tool-preflight run in `folder`. The child's environment is the clean
/// one of the temporary HOME plus `env`.
fn preflight_env(home: &TempHome, folder: &Path, input: &Value, env: &[(&str, &str)]) -> String {
    let mut command = home.command(&[
        "hook-dispatch",
        "--host",
        "claude",
        "--event",
        "tool-preflight",
    ]);
    command
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in env {
        command.env(name, value);
    }
    let mut child = command.spawn().unwrap();
    common::feed_stdin(&mut child, input.to_string().as_bytes());
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "the hook failed for {input}: {}",
        said(&out)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn preflight(home: &TempHome, folder: &Path, input: &Value) -> String {
    preflight_env(home, folder, input, &[])
}

/// Whether the answer is the path deny. Silence is an allow; any other answer fails the test.
fn is_path_deny(out: &str, why: &Value) -> bool {
    if out.is_empty() {
        return false;
    }
    let answer: Value = serde_json::from_str(out).unwrap();
    assert_eq!(
        answer,
        json!({"hookSpecificOutput": {"hookEventName": "PreToolUse",
               "permissionDecision": "deny", "permissionDecisionReason": FORBIDDEN_PATH}}),
        "{why}"
    );
    true
}

fn refused(home: &TempHome, folder: &Path, input: &Value) -> bool {
    is_path_deny(&preflight(home, folder, input), input)
}

/// Asserts for each command, run as a Bash call from `folder`, whether it is refused.
fn assert_commands(home: &TempHome, folder: &Path, cases: &[(&str, bool)]) {
    for (command, expected) in cases {
        assert_eq!(
            refused(home, folder, &bash(command, folder)),
            *expected,
            "{command:?}"
        );
    }
}

/// The lines of the observe log of `folder`; none when there is no log.
fn log_lines(folder: &Path) -> Vec<Value> {
    let file = moai_cli::state_root::path(folder, "receipts").join(ENGINE_LOG);
    match fs::read_to_string(&file) {
        Ok(text) => text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => panic!("{}: {e}", file.display()),
    }
}

fn of_kind(folder: &Path, kind: &str) -> usize {
    log_lines(folder)
        .iter()
        .filter(|line| line["kind"] == kind)
        .count()
}

fn session_key() -> String {
    moai_cli::digest(SESSION.as_bytes()).trim_start_matches("sha256:")[..16].to_owned()
}

/// SPEC-20261130-forbidden-path-hook AC-3 (REQ-3, D-11).
#[test]
fn fp_list_comes_from_the_project_folder() {
    let home = TempHome::new();
    let listed = checkout_at(&home, "work/listed", Some(&enforce()));
    let bare = checkout_at(&home, "work/bare", None);
    let other = checkout_at(&home, "work/other", Some(&enforcing(&["elsewhere"])));
    let call = |folder: &Path, cwd: &Path, project_dir: Option<&Path>| {
        let input = bash("cat website-handoff-a", cwd);
        let env: Vec<(&str, &str)> = project_dir
            .iter()
            .map(|dir| ("CLAUDE_PROJECT_DIR", dir.to_str().unwrap()))
            .collect();
        is_path_deny(&preflight_env(&home, folder, &input, &env), &input)
    };
    // The hook's working folder when no project folder is named.
    assert!(call(&listed, &listed, None));
    assert!(!call(&bare, &bare, None));
    assert!(!call(&other, &other, None));
    // The folder `CLAUDE_PROJECT_DIR` names wins over the working folder.
    assert!(call(&bare, &bare, Some(&listed)));
    assert!(!call(&listed, &listed, Some(&bare)));
    assert!(!call(&listed, &listed, Some(&other)));
    // An empty value names no folder.
    let input = bash("cat website-handoff-a", &listed);
    let empty = [("CLAUDE_PROJECT_DIR", "")];
    assert!(is_path_deny(
        &preflight_env(&home, &listed, &input, &empty),
        &input
    ));
    // The input's `cwd` is not where the list is read.
    assert!(!call(&bare, &listed, None));
    assert!(call(&listed, &bare, None));
}

/// SPEC-20261130-forbidden-path-hook AC-4 (REQ-4, D-10).
#[test]
fn fp_unreadable_list_finds_nothing() {
    let home = TempHome::new();
    let call = |folder: &Path| refused(&home, folder, &bash("cat website-handoff-a", folder));
    // The last profile that is read (64 KiB), then one that is not.
    let padded = |length: usize| {
        let mut profile = profile_with(Some(&enforce()));
        profile["padding"] = json!("");
        let used = profile.to_string().len();
        profile["padding"] = json!("x".repeat(length - used));
        profile.to_string()
    };
    let limit = usize::try_from(moai_cli::profile::LIMIT).unwrap();
    let fresh = |name: &str| checkout_at(&home, &format!("work/{name}"), Some(&enforce()));

    let readable = fresh("readable");
    assert!(call(&readable), "the control list is not enforced");
    fs::write(profile_file(&readable), padded(limit)).unwrap();
    assert!(call(&readable), "a profile at the size limit is not read");
    fs::write(profile_file(&readable), padded(limit + 1)).unwrap();
    assert!(!call(&readable), "a profile over the size limit was read");

    let missing = fresh("missing");
    fs::remove_file(profile_file(&missing)).unwrap();
    assert!(!call(&missing), "no profile");

    let folder = fresh("folder");
    fs::remove_file(profile_file(&folder)).unwrap();
    fs::create_dir(profile_file(&folder)).unwrap();
    assert!(!call(&folder), "the profile is a folder");

    let yaml = fresh("yaml");
    fs::write(
        profile_file(&yaml),
        "forbidden_paths:\n  patterns: [website-handoff*]\n  mode: enforce\n",
    )
    .unwrap();
    assert!(!call(&yaml), "the profile is not JSON");

    let closed = fresh("closed");
    let mode = |bits| fs::set_permissions(profile_file(&closed), PermissionsExt::from_mode(bits));
    mode(0o000).unwrap();
    let answered = call(&closed);
    mode(0o644).unwrap();
    assert!(!answered, "the profile cannot be opened");

    // A list that is not valid is no list either, whatever its mode says.
    for (name, bad) in [
        ("mode", json!({"patterns": PATTERNS, "mode": "block"})),
        (
            "field",
            json!({"patterns": PATTERNS, "mode": "enforce", "x": 1}),
        ),
        (
            "pattern",
            json!({"patterns": ["website-handoff*", "/x"], "mode": "enforce"}),
        ),
    ] {
        let project = checkout_at(&home, &format!("work/bad-{name}"), Some(&bad));
        assert!(!call(&project), "{name}");
        // Not even recorded: there is no finding to record.
        assert_eq!(of_kind(&project, "would_block"), 0, "{name}");
    }
}

/// SPEC-20261130-forbidden-path-hook AC-5 (REQ-5): the profile's own refusals are the source of
/// which lists are bad.
#[test]
fn fp_bad_list_logs_config_error() {
    let mut cases = bad_lists();
    // `null` is a present key that holds no list.
    cases.push(("null", Value::Null));
    for (why, bad) in cases {
        let home = TempHome::new();
        let project = checkout_at(&home, "work/demo", Some(&bad));
        if !bad.is_null() {
            assert!(moai_cli::profile::read_profile(&project).is_err(), "{why}");
        }
        // Names what the patterns of the cases would name if one of them were taken.
        let long = format!("{MARKER}{}", "x".repeat(513 - MARKER.len()));
        let command = format!("ls {MARKER} {MARKER}0 {long}");
        assert_eq!(
            preflight(&home, &project, &bash(&command, &project)),
            "",
            "{why}"
        );

        let lines = log_lines(&project);
        assert_eq!(lines.len(), 1, "{why}: {lines:?}");
        let line = &lines[0];
        assert_eq!(line["kind"], "config_error", "{why}: {line}");
        assert_eq!(line["reason"], BAD_LIST, "{why}: {line}");
        assert_eq!(line["host"], "claude", "{why}: {line}");
        assert_eq!(line["session"], session_key(), "{why}: {line}");
        assert!(line["unix_ms"].is_u64(), "{why}: {line}");
        assert!(!line.to_string().contains(MARKER), "{why}: {line}");
    }

    // One line per judged call; a tool the judgment does not read leaves none.
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&json!({"patterns": []})));
    let write = call_of(
        "Write",
        json!({"file_path": project.join("a.txt"), "content": "a"}),
        &project,
    );
    assert_eq!(preflight(&home, &project, &write), "");
    assert_eq!(log_lines(&project).len(), 0);
    for tool in ["Bash", "Read", "Grep", "Glob"] {
        let input = call_of(
            tool,
            json!({"command": "ls", "file_path": "a", "pattern": "a"}),
            &project,
        );
        assert_eq!(preflight(&home, &project, &input), "", "{tool}");
    }
    assert_eq!(of_kind(&project, "config_error"), 4);

    // The last lists that are valid are read as lists, not reported.
    let sixty_four: Vec<String> = (0..64).map(|i| format!("folder{i}")).collect();
    let longest = "\u{e9}".repeat(512);
    let near_misses = [
        "a..b", "..a", "a..", "a/~b", "a!", "*", "?x", "a*/*b", ".env",
    ];
    for (name, patterns, word) in [
        ("sixty-four", json!(sixty_four), "folder63".to_owned()),
        ("longest", json!([longest]), longest.clone()),
        ("near-misses", json!(near_misses), ".env".to_owned()),
    ] {
        let project = checkout_at(
            &home,
            &format!("work/{name}"),
            Some(&json!({ "patterns": patterns })),
        );
        let input = bash(&format!("cat {word}"), &project);
        assert_eq!(preflight(&home, &project, &input), "", "{name}");
        assert_eq!(of_kind(&project, "would_block"), 1, "{name}");
        assert_eq!(of_kind(&project, "config_error"), 0, "{name}");
    }
}

/// SPEC-20261130-forbidden-path-hook AC-6 (REQ-6, D-7).
#[test]
fn fp_pattern_segments() {
    let home = TempHome::new();
    let patterns = [
        "website-handoff*",
        "target/migration-reports",
        "key?.pem",
        "a*b*c",
        "exact",
        "trail/",
        // Holds no segment, so it names nothing.
        ".",
        "caf\u{e9}",
    ];
    let project = checkout_at(&home, "work/demo", Some(&enforcing(&patterns)));
    assert_commands(
        &home,
        &project,
        &[
            // A pattern without `/` matches any one segment; `*` may be empty.
            ("cat website-handoff", true),
            ("cat website-handoff-a", true),
            ("cat WEBSITE-Handoff-A", true),
            ("cat x/y/website-handoff-a/z", true),
            ("cat mywebsite-handoff", false),
            ("cat website", false),
            // A pattern with `/` matches consecutive segments.
            ("cat target/migration-reports", true),
            ("cat a/Target/Migration-Reports/x", true),
            ("cat ./target//./migration-reports/", true),
            ("cat target/x/migration-reports", false),
            ("cat xtarget/migration-reports", false),
            ("cat target/migration-reports2", false),
            ("cat target", false),
            ("cat migration-reports", false),
            // `?` is one character and neither wildcard crosses `/`.
            ("cat key1.pem", true),
            ("cat key\u{e9}.pem", true),
            ("cat key.pem", false),
            ("cat key12.pem", false),
            ("cat key/.pem", false),
            ("cat abc", true),
            ("cat aXXbYYc", true),
            ("cat aXbXbXc", true),
            ("cat a/b/c", false),
            ("cat abcd", false),
            // A whole segment, never a part of one.
            ("cat exact", true),
            ("cat exactly", false),
            ("cat inexact", false),
            ("cat trail", true),
            ("cat .", false),
            // ASCII letter case only.
            ("cat CAF\u{e9}", true),
            ("cat caf\u{c9}", false),
        ],
    );
}

/// SPEC-20261130-forbidden-path-hook AC-7 (REQ-7).
#[test]
fn fp_checkout_relative_match() {
    let home = TempHome::new();
    // The checkout lies under a folder the list names.
    let project = checkout_at(&home, "website-handoff-outer/demo", Some(&enforce()));
    let real = fs::canonicalize(&project).unwrap();
    let read = |folder: &Path, cwd: &Path, file: PathBuf| {
        let input = call_of("Read", json!({ "file_path": file }), cwd);
        refused(&home, folder, &input)
    };
    // As the fixture spells the paths and as the file system resolves them (`/var` on macOS).
    for cwd in [&project, &real] {
        for base in [&project, &real] {
            assert!(!read(&project, cwd, base.join("src/a.rs")), "{base:?}");
            assert!(
                read(&project, cwd, base.join("website-handoff-a/x")),
                "{base:?}"
            );
            assert!(
                read(&project, cwd, base.join("target/migration-reports/r.md")),
                "{base:?}"
            );
            // A path that climbs out is not inside.
            assert!(
                read(&project, cwd, base.join("src/../../other.txt")),
                "{base:?}"
            );
        }
    }
    let outer = home.path().join("website-handoff-outer");
    assert!(read(&project, &project, outer.join("other.txt")));
    assert!(!read(&project, &project, home.path().join("plain.txt")));

    // The nearest `.git` above `cwd` is the checkout, a `.git` file included.
    let nested = project.join("website-handoff-pkg");
    fs::create_dir_all(nested.join("src")).unwrap();
    let inside_nested = nested.join("src/a.rs");
    assert!(read(&project, &project, inside_nested.clone()));
    assert!(read(&project, &nested.join("src"), outer.join("other.txt")));
    fs::write(nested.join(".git"), "gitdir: /nowhere\n").unwrap();
    assert!(!read(&project, &nested.join("src"), inside_nested));

    // With no `.git` above `cwd`, the project folder is the checkout.
    let loose = home.path().join("website-handoff-loose/demo");
    write_profile(&loose, Some(&enforce()));
    assert!(!read(&loose, &loose, loose.join("src/a.rs")));
    assert!(read(&loose, &loose, loose.join("website-handoff-a")));
    assert!(read(
        &loose,
        &loose,
        home.path().join("website-handoff-loose/other.txt")
    ));
}

/// SPEC-20261130-forbidden-path-hook AC-8 (REQ-8, D-7).
#[test]
fn fp_symlink_target_is_matched() {
    let home = TempHome::new();
    let project = checkout_at(&home, "website-handoff-outer/demo", Some(&enforce()));
    fs::create_dir_all(project.join("website-handoff-a")).unwrap();
    fs::write(project.join("website-handoff-a/secret.txt"), "s").unwrap();
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join("src/a.rs"), "a").unwrap();
    symlink("website-handoff-a", project.join("plain")).unwrap();
    symlink("website-handoff-a/secret.txt", project.join("note.txt")).unwrap();
    symlink("src", project.join("inner")).unwrap();
    symlink("website-handoff-gone", project.join("dangling")).unwrap();

    let read = |file: &str| {
        let input = call_of("Read", json!({"file_path": project.join(file)}), &project);
        refused(&home, &project, &input)
    };
    assert!(read("plain"));
    assert!(read("plain/secret.txt"));
    assert!(read("note.txt"));
    // A resolved target inside the checkout is matched below it, as the written path is.
    assert!(!read("inner/a.rs"));
    // What cannot be resolved is matched as written.
    assert!(!read("plain/missing"));
    assert!(!read("dangling"));

    assert_commands(
        &home,
        &project,
        &[
            ("cat note.txt", true),
            ("cat plain/secret.txt", true),
            ("ls plain", true),
            ("cat --file=note.txt", true),
            ("cat < note.txt", true),
            ("cat inner/a.rs", false),
            ("cat dangling", false),
            // A word with an expansion is matched as its literal text only.
            ("cat plain$X", false),
            ("cat \"$X\"note.txt", false),
            ("cat ''", false),
        ],
    );
    // Resolved against the call's `cwd`.
    let from_src = |command: &str| {
        let input = bash(command, &project.join("src"));
        refused(&home, &project, &input)
    };
    assert!(from_src("cat ../note.txt"));
    assert!(!from_src("cat note.txt"));
}

/// SPEC-20261130-forbidden-path-hook AC-9 (REQ-9).
#[test]
fn fp_file_tool_fields() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    fs::create_dir_all(project.join("website-handoff-a")).unwrap();
    fs::create_dir_all(project.join("dir")).unwrap();
    symlink("../website-handoff-a", project.join("dir/link")).unwrap();
    for (tool, tool_input, expected) in [
        ("Read", json!({"file_path": "website-handoff-a/x"}), true),
        ("Read", json!({"file_path": "src/a.rs"}), false),
        ("Read", json!({"path": "website-handoff-a"}), false),
        ("Read", json!({"file_path": 7}), false),
        ("Read", json!({}), false),
        (
            "Grep",
            json!({"pattern": "x", "path": "website-handoff-a"}),
            true,
        ),
        (
            "Grep",
            json!({"pattern": "x", "glob": "website-handoff*/*"}),
            true,
        ),
        // What Grep searches for is no path, and an excluding glob opens nothing.
        ("Grep", json!({"pattern": "website-handoff-a"}), false),
        (
            "Grep",
            // The `!` stands in another segment than the closed name.
            json!({"pattern": "x", "glob": "!**/website-handoff-a/**"}),
            false,
        ),
        (
            "Grep",
            json!({"pattern": "x", "path": ["website-handoff-a"]}),
            false,
        ),
        ("Grep", json!({"pattern": "x", "glob": 1}), false),
        ("Glob", json!({"pattern": "**/website-handoff*/**"}), true),
        (
            "Glob",
            json!({"pattern": "*", "path": "website-handoff-a"}),
            true,
        ),
        ("Glob", json!({"pattern": "**/*"}), false),
        ("Glob", json!({"pattern": 1, "path": 1}), false),
        // A relative glob is resolved below the `path` it is searched from.
        ("Glob", json!({"path": "dir", "pattern": "link"}), true),
        (
            "Grep",
            json!({"pattern": "x", "path": "dir", "glob": "link"}),
            true,
        ),
        // Writing tools are not read by this judgment.
        (
            "Write",
            json!({"file_path": "website-handoff-a/x", "content": "a"}),
            false,
        ),
    ] {
        let input = call_of(tool, tool_input, &project);
        assert_eq!(refused(&home, &project, &input), expected, "{input}");
    }
}

/// SPEC-20261130-forbidden-path-hook AC-10 (REQ-10), with the literal half of REQ-12.
#[test]
fn fp_bash_words() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    assert_commands(
        &home,
        &project,
        &[
            // Words and redirection targets of every command.
            ("cat website-handoff-a/x", true),
            ("true && (cat x; ls website-handoff-a)", true),
            ("ls src | sort website-handoff-a", true),
            ("echo x > website-handoff-a/out", true),
            ("echo x >>website-handoff-a", true),
            ("sort < website-handoff-a/in", true),
            ("make 2> website-handoff-a", true),
            ("cat 'website'-handoff-a", true),
            ("cat website\\-handoff-a", true),
            // After the first `=`.
            ("tool --exclude=website-handoff-a", true),
            ("DIR=website-handoff-a make", true),
            // A literal shell string, also behind another command.
            ("sh -c 'ls website-handoff-a'", true),
            ("sudo bash -lc 'cat x; ls website-handoff-a'", true),
            ("env A=1 timeout 5 zsh -e -c 'ls website-handoff-a'", true),
            ("bash -o pipefail -c 'ls website-handoff-a'", true),
            ("if sh -c 'ls website-handoff-a'; then :; fi", true),
            ("find . -exec sh -c 'ls website-handoff-a' \\;", true),
            ("ls | xargs -n 1 sh -c 'ls website-handoff-a'", true),
            (
                "moai heavy-slot-acquire -- sh -c 'ls website-handoff-a'",
                true,
            ),
            // `eval` and substitutions.
            ("eval 'ls website-handoff-a'", true),
            ("command eval 'ls' 'website-handoff-a;'", true),
            ("echo \"$(ls website-handoff-a)\"", true),
            ("echo `ls website-handoff-a`", true),
            ("diff <(ls website-handoff-a) b", true),
            ("echo x > \"$(cat website-handoff-a)\"", true),
            // A word with an expansion is matched as its literal text.
            ("cat \"$X/website-handoff-a\"", true),
            ("cat $ROOT/target/migration-reports/r.md", true),
            ("cat \"$website\"", false),
            // Not read.
            ("ls", false),
            ("echo website handoff", false),
            ("cat <<'EOF'\nls website-handoff-a\nEOF", false),
            ("cat <<< website-handoff-a", false),
            ("ls # website-handoff-a", false),
            ("echo 'sh -c \"ls website-handoff-a\"'", false),
            ("node -e 'open(\"website-handoff-a\")'", false),
            ("sh script.sh 'ls website-handoff-a'", false),
            ("sh -c \"ls website-handoff-a; echo $X\"", false),
        ],
    );
}

/// SPEC-20261130-forbidden-path-hook AC-11 (REQ-11).
#[test]
fn fp_unsplittable_finds_nothing() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    assert_commands(
        &home,
        &project,
        &[
            ("ls website-handoff-a; echo ok", true),
            ("ls website-handoff-a; echo 'open", false),
            ("ls website-handoff-a ;; true", false),
            // Only the part that cannot be read is dropped.
            ("cat website-handoff-a; sh -c \"echo 'open\"", true),
            ("sh -c \"ls website-handoff-a 'open\"", false),
        ],
    );

    // 256 KiB is the longest command that is read.
    let sized = |length: usize| {
        let head = "ls website-handoff-a #";
        format!("{head}{}", "x".repeat(length - head.len()))
    };
    assert_commands(
        &home,
        &project,
        &[
            (&sized(256 * 1024), true),
            (&sized(256 * 1024 + 1), false),
            ("", false),
        ],
    );

    // Eight levels of substitution are read, the ninth is not.
    let nested = |levels: usize| {
        format!(
            "{}ls website-handoff-a{}",
            "echo $(".repeat(levels),
            ")".repeat(levels)
        )
    };
    let top = format!("ls website-handoff-a; {}", nested(9));
    assert_commands(
        &home,
        &project,
        &[
            (&nested(8), true),
            (&nested(9), false),
            // The levels that were read are still judged.
            (&top, true),
        ],
    );
}

/// SPEC-20261130-forbidden-path-hook AC-16 (REQ-16, D-6).
#[test]
fn fp_enforce_denies_with_fixed_reason() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    let word = format!("website-handoff-{MARKER}");
    assert!(FORBIDDEN_PATH.starts_with("moai-paths/forbidden-path: "));
    for input in [
        bash(&format!("cat {word}/{MARKER}"), &project),
        bash(&format!("cat target/migration-reports/{MARKER}"), &project),
        call_of("Read", json!({ "file_path": word }), &project),
        call_of("Grep", json!({"pattern": MARKER, "path": word}), &project),
        call_of("Glob", json!({ "pattern": word }), &project),
    ] {
        let out = preflight(&home, &project, &input);
        assert!(is_path_deny(&out, &input), "{input}");
        for part in [MARKER, "website-handoff", "migration-reports", "work/demo"] {
            assert!(!out.contains(part), "{part} is shown: {out}");
        }
    }
    let lines = log_lines(&project);
    assert_eq!(lines.len(), 5, "{lines:?}");
    for line in &lines {
        assert_eq!(line["kind"], "deny", "{line}");
        assert_eq!(line["reason"], FORBIDDEN_PATH, "{line}");
        assert!(!line.to_string().contains(MARKER), "{line}");
    }

    // A call an earlier guard denies keeps that guard's sentence.
    let plain = checkout_at(&home, "work/plain", None);
    let guarded = |folder: &Path, command: &str| preflight(&home, folder, &bash(command, folder));
    let dangerous = "rm -rf / website-handoff-a";
    let before = guarded(&plain, dangerous);
    assert!(before.contains("\"deny\""), "{before}");
    assert_eq!(guarded(&project, dangerous), before);
    // A path deny wins over a confirmation.
    let confirm = "git reset --hard website-handoff-a";
    let before = guarded(&plain, confirm);
    assert!(before.contains("\"ask\""), "{before}");
    assert!(is_path_deny(
        &guarded(&project, confirm),
        &bash(confirm, &project)
    ));
}

/// SPEC-20261130-forbidden-path-hook AC-17 (REQ-17).
#[test]
fn fp_observe_logs_and_allows() {
    for mode in [Some("observe"), None] {
        let home = TempHome::new();
        let project = checkout_at(&home, "work/demo", Some(&list(mode)));
        let word = format!("website-handoff-{MARKER}");
        let calls = [
            bash(&format!("cat {word}"), &project),
            call_of("Read", json!({ "file_path": word }), &project),
        ];
        for input in &calls {
            assert_eq!(preflight(&home, &project, input), "", "{mode:?} {input}");
        }
        let lines = log_lines(&project);
        assert_eq!(lines.len(), 2, "{mode:?}: {lines:?}");
        for (line, tool) in lines.iter().zip(["Bash", "Read"]) {
            assert_eq!(line["kind"], "would_block", "{line}");
            assert_eq!(line["rule"], "forbidden_paths", "{line}");
            assert_eq!(line["class"], "forbidden-path", "{line}");
            assert_eq!(line["tool"], tool, "{line}");
            assert_eq!(line["session"], session_key(), "{line}");
            assert!(line["unix_ms"].is_u64(), "{line}");
            for part in [MARKER, "website-handoff", "work/demo"] {
                assert!(!line.to_string().contains(part), "{part}: {line}");
            }
        }

        // A finding that is only observed is answered as before.
        let confirm = bash("git reset --hard website-handoff-a", &project);
        let out = preflight(&home, &project, &confirm);
        assert!(out.contains("\"ask\""), "{out}");

        // A line that cannot be appended is dropped and nothing is refused.
        let receipts = moai_cli::state_root::path(&project, "receipts");
        fs::remove_dir_all(&receipts).unwrap();
        fs::write(&receipts, "not a folder").unwrap();
        assert_eq!(preflight(&home, &project, &calls[0]), "", "{mode:?}");
        assert_eq!(fs::read_to_string(&receipts).unwrap(), "not a folder");
    }
}

/// SPEC-20261130-forbidden-path-hook AC-18 (REQ-18).
#[test]
fn fp_no_key_changes_nothing() {
    let home = TempHome::new();
    let plain = checkout_at(&home, "work/plain", None);
    let listed = checkout_at(&home, "work/listed", Some(&enforce()));
    let inputs = |folder: &Path| {
        vec![
            bash("cat website-handoff-a", folder),
            call_of("Read", json!({"file_path": "website-handoff-a"}), folder),
            call_of(
                "Grep",
                json!({"pattern": "x", "path": "website-handoff-a"}),
                folder,
            ),
            call_of("Glob", json!({"pattern": "website-handoff*"}), folder),
        ]
    };
    for input in inputs(&plain) {
        assert_eq!(preflight(&home, &plain, &input), "", "{input}");
    }
    assert!(
        log_lines(&plain).is_empty(),
        "a project without the key logs"
    );
    // The same calls are judged once the project lists the paths.
    for input in inputs(&listed) {
        assert!(refused(&home, &listed, &input), "{input}");
    }

    // A call with no finding is answered as in a project without the key.
    let quiet = checkout_at(&home, "work/quiet", Some(&enforce()));
    for command in [
        "ls src",
        "git reset --hard",
        "rm -rf /",
        "git commit --no-verify -m x",
    ] {
        let before = preflight(&home, &plain, &bash(command, &plain));
        let after = preflight(&home, &quiet, &bash(command, &quiet));
        assert_eq!(after, before, "{command}");
    }
    let read = |folder: &Path| call_of("Read", json!({"file_path": "src/a.rs"}), folder);
    assert_eq!(preflight(&home, &quiet, &read(&quiet)), "");
    assert_eq!(of_kind(&quiet, "would_block"), 0);
    assert_eq!(of_kind(&quiet, "config_error"), 0);
}

/// SPEC-20261130-forbidden-path-hook AC-19 (REQ-19).
#[test]
fn fp_every_mode_and_subagent() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    let modes = [
        None,
        Some("default"),
        Some("plan"),
        Some("acceptEdits"),
        Some("auto"),
        Some("dontAsk"),
        Some("bypassPermissions"),
    ];
    for mode in modes {
        for agent in [None, Some("agent-1")] {
            let with = |mut input: Value| {
                if let Some(mode) = mode {
                    input["permission_mode"] = json!(mode);
                }
                if let Some(agent) = agent {
                    input["agent_id"] = json!(agent);
                }
                input
            };
            let named = with(bash("cat website-handoff-a", &project));
            assert!(refused(&home, &project, &named), "{named}");
            let read = with(call_of(
                "Read",
                json!({"file_path": "website-handoff-a"}),
                &project,
            ));
            assert!(refused(&home, &project, &read), "{read}");
            let other = with(bash("ls src", &project));
            assert!(!refused(&home, &project, &other), "{other}");
        }
    }
}

/// SPEC-20261130-forbidden-path-hook AC-20 (REQ-20): no program can be found, so none is started
/// by name.
#[test]
fn fp_decides_with_an_empty_path() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    fs::create_dir_all(project.join("website-handoff-a")).unwrap();
    symlink("website-handoff-a", project.join("plain")).unwrap();
    let no_path = [("PATH", "")];
    for (input, expected) in [
        (bash("cat website-handoff-a", &project), true),
        (bash("ls plain", &project), true),
        (
            call_of("Read", json!({"file_path": "plain/x"}), &project),
            false,
        ),
        (
            call_of("Read", json!({"file_path": "plain"}), &project),
            true,
        ),
        (bash("ls src", &project), false),
    ] {
        let out = preflight_env(&home, &project, &input, &no_path);
        assert_eq!(is_path_deny(&out, &input), expected, "{input}");
    }
}

// ------------------------------------------------------------------ walking commands

const FORBIDDEN: Option<&str> = Some("forbidden-path");
const OUTSIDE: Option<&str> = Some("outside-walk");
const ANCESTOR: Option<&str> = Some("ancestor-walk");
const UNREAD: Option<&str> = Some("unread-walk");

/// The class of the path deny one real run answers; silence is an allow, and any other answer
/// fails the test. The answer is compared whole, so it carries nothing but the fixed reason.
fn class_of(
    home: &TempHome,
    folder: &Path,
    input: &Value,
    env: &[(&str, &str)],
) -> Option<&'static str> {
    let out = preflight_env(home, folder, input, env);
    if out.is_empty() {
        return None;
    }
    let answer: Value = serde_json::from_str(&out).unwrap();
    let reason = answer["hookSpecificOutput"]["permissionDecisionReason"].clone();
    let (class, fixed) = [
        ("forbidden-path", FORBIDDEN_PATH),
        ("outside-walk", OUTSIDE_WALK),
        ("ancestor-walk", ANCESTOR_WALK),
        ("unread-walk", UNREAD_WALK),
    ]
    .into_iter()
    .find(|(_, fixed)| reason == *fixed)
    .unwrap_or_else(|| panic!("not a path deny for {input}: {out}"));
    assert!(
        fixed.starts_with(&format!("moai-paths/{class}: ")),
        "{fixed}"
    );
    assert_eq!(
        answer,
        json!({"hookSpecificOutput": {"hookEventName": "PreToolUse",
               "permissionDecision": "deny", "permissionDecisionReason": fixed}}),
        "{input}"
    );
    Some(class)
}

/// Asserts the class of each command, run as a Bash call whose `cwd` is `cwd`, in the project at
/// `folder`.
fn assert_walks(home: &TempHome, folder: &Path, cwd: &Path, cases: &[(&str, Option<&str>)]) {
    for (command, expected) in cases {
        assert_eq!(
            class_of(home, folder, &bash(command, cwd), &[]),
            *expected,
            "{command:?} in {}",
            cwd.display()
        );
    }
}

/// A checkout that lies under no temporary root, so that "outside" can be told from "temporary":
/// a HOME of a test may itself be a temporary folder. It is in cargo's own temporary folder of
/// this build and is removed with the returned guard. The folder above it is not in the fixture's
/// checkout.
fn lasting_checkout(home: &TempHome, forbidden: &Value) -> (tempfile::TempDir, PathBuf) {
    let base = tempfile::Builder::new()
        .prefix("fp-walk-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    let dir = fs::canonicalize(base.path()).unwrap().join("demo");
    for temporary in ["/tmp", "/private/tmp", "/var", "/private/var"] {
        assert!(
            !dir.starts_with(temporary),
            "the build folder is a temporary folder: {}",
            dir.display()
        );
    }
    let dir = checkout_at(home, dir.to_str().unwrap(), Some(forbidden));
    fs::create_dir_all(dir.join("src")).unwrap();
    (base, dir)
}

/// A finding that is only observed leaves one line with its class and none of the command.
fn assert_observed(command: &str, class: &str) {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&list(Some("observe"))));
    assert_eq!(preflight(&home, &project, &bash(command, &project)), "");
    let lines = log_lines(&project);
    assert_eq!(lines.len(), 1, "{command}: {lines:?}");
    assert_eq!(lines[0]["kind"], "would_block", "{}", lines[0]);
    assert_eq!(lines[0]["rule"], "forbidden_paths", "{}", lines[0]);
    assert_eq!(lines[0]["class"], class, "{}", lines[0]);
    assert!(!lines[0].to_string().contains(command), "{}", lines[0]);
}

/// SPEC-20261130-forbidden-path-hook AC-12 (REQ-12, D-9).
#[test]
fn fp_unread_word() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    assert_walks(
        &home,
        &project,
        &project,
        &[
            // Only the literal text is matched, and a closed name outranks the walk.
            ("cat $X/website-handoff-a", FORBIDDEN),
            ("find \"$D/website-handoff-a\"", FORBIDDEN),
            ("find \"$D\"; ls website-handoff-a", FORBIDDEN),
            // An unread start path of a walking command.
            ("find \"$D\"", UNREAD),
            ("find $D -name x", UNREAD),
            ("find . \"$D\"", UNREAD),
            ("find ./$D", UNREAD),
            ("find /usr/$D", UNREAD),
            ("du -sh $D", UNREAD),
            ("du \"$(pwd)\"", UNREAD),
            ("ls -R `pwd`", UNREAD),
            ("ls --recursive $'a\\nb'", UNREAD),
            ("find ~someone", UNREAD),
            ("sudo du \"$D\"", UNREAD),
            // A `cd` the text does not hold makes no finding by itself: a relative start path
            // is then judged by its text only.
            ("cd \"$D\" && find .", None),
            ("cd \"$D\"; du", None),
            ("cd - && ls -R src", None),
            ("cd \"$D\" && du -sh target", ANCESTOR),
            ("cd \"$D\" && du target/migration-reports", FORBIDDEN),
            ("cd \"$D\" && find /", OUTSIDE),
            ("cd \"$D\" && du $X", UNREAD),
            // Not the start path of a walking command.
            ("cat \"$D\"", None),
            ("ls \"$D\"", None),
            ("find . -name \"$D\"", None),
            ("find . -newer \"$D\"", None),
            ("du --exclude=$D .", None),
            ("du -d $D src", None),
            ("du -X \"$D\" src", None),
            ("echo find $D", None),
        ],
    );
    assert_observed("find \"$D\"", "unread-walk");
}

/// SPEC-20261130-forbidden-path-hook AC-13 (REQ-13, D-8).
#[test]
fn fp_outside_walk() {
    let home = TempHome::new();
    let (_base, project) = lasting_checkout(&home, &enforce());
    symlink("/usr", project.join("out")).unwrap();
    let inside = format!("find {}", project.display());
    let inside_src = format!("du -sh {}/src", project.display());
    assert_walks(
        &home,
        &project,
        &project,
        &[
            ("find /", OUTSIDE),
            ("find /usr -name x", OUTSIDE),
            ("/usr/bin/find /usr", OUTSIDE),
            ("du -sh /etc", OUTSIDE),
            ("du src /usr", OUTSIDE),
            ("ls -R /usr", OUTSIDE),
            ("ls -lR /", OUTSIDE),
            ("ls --recursive /", OUTSIDE),
            ("ls /usr -R", OUTSIDE),
            ("find ..", OUTSIDE),
            ("ls -R src/../..", OUTSIDE),
            ("du out/", OUTSIDE),
            ("find -L /usr", OUTSIDE),
            ("find -E /usr -regex x", OUTSIDE),
            ("find -O3 /usr", OUTSIDE),
            ("find -f /usr -name x", OUTSIDE),
            ("find -- /usr", OUTSIDE),
            ("du -- /usr", OUTSIDE),
            // The first walk found names the class.
            ("du /usr; du $D", OUTSIDE),
            ("du $D; du /usr", UNREAD),
            // Behind a wrapper of the boundary table, and in the texts the commands run.
            ("sudo find /usr", OUTSIDE),
            ("sudo -EH du /usr", OUTSIDE),
            ("timeout 5 du /usr", OUTSIDE),
            ("env A=1 ls -R /usr", OUTSIDE),
            ("nice -n 5 nohup find /usr", OUTSIDE),
            ("command du /usr", OUTSIDE),
            ("moai heavy-slot-acquire -- find /usr", OUTSIDE),
            ("if true; then find /usr; fi", OUTSIDE),
            ("sh -c 'find /usr'", OUTSIDE),
            ("eval 'du /usr'", OUTSIDE),
            ("echo $(find /usr)", OUTSIDE),
            ("find . -exec du /usr \\;", OUTSIDE),
            // Not outside.
            ("find .", None),
            ("find src -type f", None),
            ("du -sh src", None),
            ("ls -R .", None),
            (&inside, None),
            (&inside_src, None),
            // The temporary roots, themselves included.
            ("find /tmp", None),
            ("du /private/tmp/x", None),
            ("ls -R /var/tmp", None),
            ("find /private/var/folders/aa/bb/T/x", None),
            ("find /private/var/folders/aa/bb", OUTSIDE),
            // Not a walking command.
            ("ls /", None),
            ("ls -l /usr", None),
            ("ls -r /usr", None),
            ("cat /etc/hosts", None),
            ("grep -r x /usr", None),
            ("command -v find", None),
            ("echo find /usr", None),
            ("which du", None),
        ],
    );

    // The scratch folder the host names is a temporary root.
    let scratch = |named: bool| {
        let mut input = bash("find /fp-scratch/x", &project);
        if named {
            input["scratchpad_dir"] = json!("/fp-scratch");
        }
        class_of(&home, &project, &input, &[])
    };
    assert_eq!(scratch(true), None);
    assert_eq!(scratch(false), OUTSIDE);

    // Only a Bash command walks.
    let glob = call_of("Glob", json!({"pattern": "*", "path": "/usr"}), &project);
    assert_eq!(class_of(&home, &project, &glob, &[]), None);

    assert_observed("find /usr", "outside-walk");
}

/// SPEC-20261130-forbidden-path-hook AC-14 (REQ-14).
#[test]
fn fp_start_path_resolution() {
    let home = TempHome::new();
    let (_base, project) = lasting_checkout(&home, &enforce());
    fs::create_dir_all(project.join("target")).unwrap();

    // A literal `cd` earlier in the command.
    assert_walks(
        &home,
        &project,
        &project,
        &[
            ("cd /usr && find .", OUTSIDE),
            ("cd /usr; du", OUTSIDE),
            ("cd .. && du", OUTSIDE),
            ("cd src && find ..", None),
            ("cd src && find ../..", OUTSIDE),
            ("cd src && cd .. && find .", None),
            ("cd -P /usr; find .", OUTSIDE),
            ("command cd /usr; find .", OUTSIDE),
            ("cd target && du", ANCESTOR),
            ("cd target && find", ANCESTOR),
            ("cd target; sh -c 'ls -R'", ANCESTOR),
            // A subshell keeps its folder to itself; a group and `eval` do not.
            ("(cd /usr); find .", None),
            ("(cd /usr && find .)", OUTSIDE),
            ("{ cd /usr; }; find .", OUTSIDE),
            ("echo $(cd /usr); find .", None),
            ("sh -c 'cd /usr'; find .", None),
            ("sh -c 'cd /usr; find .'", OUTSIDE),
            ("eval 'cd /usr'; find .", OUTSIDE),
            // Another program's `cd` moves no shell.
            ("env cd /usr; find .", None),
            // An absolute start path needs no folder.
            ("cd \"$D\" && find /usr", OUTSIDE),
            ("cd \"$D\" && cd /usr && find .", OUTSIDE),
            // After a folder the text does not hold, a relative start path is not placed: it is
            // not taken from the folder before, and only its text can lead to a closed path.
            ("cd /us?; find ..", None),
            ("cd - && find ..", None),
            ("pushd /usr; find ..", None),
            ("popd; find ..", None),
            ("cd \"$D\" && find ..", None),
            ("cd \"$D\" && find ../*", None),
            ("cd \"$D\" && du ../target", ANCESTOR),
            ("cd \"$D\" && du target/*", ANCESTOR),
            // A path with a glob is taken by the folders before the first glob segment.
            ("find /*", OUTSIDE),
            ("du /usr/*/x", OUTSIDE),
            ("find ../*", OUTSIDE),
            ("du src/*", None),
            ("find ./*/x", None),
            ("du target/*", ANCESTOR),
            ("ls -R targe?/x", None),
            ("du /tmp/*", None),
            // A quoted glob character is part of the name.
            ("du '/usr/*'", OUTSIDE),
            ("du 'target/*'", None),
        ],
    );

    // 4096 bytes is the longest start path that is judged; a longer one gets no walk finding,
    // and a `cd` to a longer one leaves the folder unknown.
    let longest = format!("find /{}", "x".repeat(4095));
    let over = format!("find /{}", "x".repeat(4096));
    let over_leading = format!("du /{}/target", "x".repeat(4096));
    let over_cd = format!("cd /{}; find ..", "x".repeat(4096));
    assert_walks(
        &home,
        &project,
        &project,
        &[
            (&longest, OUTSIDE),
            (&over, None),
            (&over_leading, None),
            (&over_cd, None),
            ("find ''", None),
        ],
    );

    // A command with no start path walks `.`, here the hook input's `cwd`.
    let usr = Path::new("/usr");
    assert_walks(
        &home,
        &project,
        usr,
        &[
            ("find", OUTSIDE),
            ("find -name x", OUTSIDE),
            ("du -sh", OUTSIDE),
            ("ls -R", OUTSIDE),
            ("ls", None),
        ],
    );
    assert_walks(
        &home,
        &project,
        &project.join("src"),
        &[("find ..", None), ("find ../..", OUTSIDE)],
    );
    // The value of an option is no start path.
    assert_walks(
        &home,
        &project,
        &project.join("target"),
        &[
            ("du -d 1", ANCESTOR),
            ("du -shd 1", ANCESTOR),
            ("du --max-depth 1", ANCESTOR),
            ("du -t 1M ../src", None),
            ("find -D tree", ANCESTOR),
        ],
    );

    // `~` is the HOME of the hook; a bare `cd` goes there.
    let target = project.join("target");
    let at_home = |command: &str, value: &str| {
        let env = [("HOME", value)];
        class_of(&home, &project, &bash(command, &project), &env)
    };
    let own = target.to_str().unwrap();
    for (command, expected) in [
        ("du ~", ANCESTOR),
        ("du ~/", ANCESTOR),
        ("cd ~ && du", ANCESTOR),
        ("cd && du", ANCESTOR),
        ("find ~/..", None),
        ("find ~/../..", OUTSIDE),
        // `~` needs no folder from an earlier `cd`.
        ("cd \"$D\" && du ~", ANCESTOR),
        // A quoted tilde is a name.
        ("du '~'", None),
    ] {
        assert_eq!(at_home(command, own), expected, "{command}");
    }
    assert_eq!(at_home("find ~", "/usr"), OUTSIDE);
    assert_eq!(at_home("find ~", ""), UNREAD);
    assert_eq!(at_home("cd; find .", ""), None);
}

/// SPEC-20261130-forbidden-path-hook AC-15 (REQ-15).
#[test]
fn fp_ancestor_walk() {
    let home = TempHome::new();
    let patterns = ["website-handoff*", "target/migration-reports", "a/b?/c"];
    let (base, project) = lasting_checkout(&home, &enforcing(&patterns));
    fs::create_dir_all(project.join("target")).unwrap();
    symlink("target", project.join("build")).unwrap();
    let absolute = format!("du {}/target", project.display());
    assert_walks(
        &home,
        &project,
        &project,
        &[
            ("du target", ANCESTOR),
            ("du ./target/", ANCESTOR),
            ("du TARGET", ANCESTOR),
            (&absolute, ANCESTOR),
            ("find target -name x", ANCESTOR),
            ("ls -R target", ANCESTOR),
            ("du x/target", ANCESTOR),
            ("du target/x/..", ANCESTOR),
            // Through a link.
            ("du build/", ANCESTOR),
            // A temporary folder is not outside, and still leads there.
            ("du /tmp/x/target", ANCESTOR),
            // Each leading run of a longer pattern, with its wildcards.
            ("du a", ANCESTOR),
            ("du a/b1", ANCESTOR),
            ("du b1", None),
            ("du a/x", None),
            // The whole pattern is a closed path, however the start path is put together.
            ("du target/migration-reports", FORBIDDEN),
            ("cd target && du migration-reports", FORBIDDEN),
            ("cd a && cd b1 && du c", FORBIDDEN),
            // Outside comes first.
            ("du /usr/target", OUTSIDE),
            // No leading run.
            ("find .", None),
            ("du", None),
            ("du src", None),
            ("du targets", None),
            ("du target/debug", None),
            ("du migration-reports", None),
            ("ls target", None),
            ("cat target", None),
        ],
    );

    // A checkout that itself is called `target` is judged below itself.
    let named = checkout_at(
        &home,
        fs::canonicalize(base.path())
            .unwrap()
            .join("target")
            .to_str()
            .unwrap(),
        Some(&enforcing(&patterns)),
    );
    assert_walks(&home, &named, &named, &[("du", None), ("find .", None)]);

    assert_observed("du target", "ancestor-walk");
}

/// SPEC-20261130-forbidden-path-hook AC-30 (REQ-15): the reported `du` incident.
#[test]
fn fp_incident_du_target() {
    let home = TempHome::new();
    let project = checkout_at(
        &home,
        "work/demo",
        Some(&enforcing(&["target/migration-reports"])),
    );
    assert_walks(
        &home,
        &project,
        &project,
        &[
            ("du -sh .next target", ANCESTOR),
            ("du target/", ANCESTOR),
            ("du -sh .next", None),
        ],
    );
    // With names that hold no `/`, nothing leads to a closed path.
    let names = checkout_at(&home, "work/names", Some(&enforcing(&["website-handoff*"])));
    assert_walks(
        &home,
        &names,
        &names,
        &[("du -sh .next target", None), ("du target/", None)],
    );
}

/// SPEC-20261130-forbidden-path-hook AC-31 (REQ-13): the reported `find` incident.
#[test]
fn fp_incident_find_root() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    assert_walks(
        &home,
        &project,
        &project,
        &[
            ("find / -name core-rules.md 2>/dev/null", OUTSIDE),
            ("find /", OUTSIDE),
            ("find . -name core-rules.md 2>/dev/null", None),
        ],
    );
}

/// SPEC-20261130-forbidden-path-hook AC-28 (REQ-10): the reported `ls` incident.
#[test]
fn fp_incident_ls_by_name() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    fs::create_dir_all(project.join("website-handoff-a")).unwrap();
    assert_commands(
        &home,
        &project,
        &[
            ("ls website-handoff-a", true),
            ("ls", false),
            ("ls ..", false),
        ],
    );
}

/// SPEC-20261130-forbidden-path-hook AC-29 (REQ-10): the reported `grep -v` incident.
#[test]
fn fp_incident_grep_v() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    assert_commands(
        &home,
        &project,
        &[
            ("git ls-files | grep -v 'website-handoff-a'", true),
            ("ls | grep -v website-handoff", true),
            ("grep -rv x .", false),
            ("git ls-files | grep -v x", false),
        ],
    );
}

// ---- the generated hook set (AC-23 to AC-25) ----

const SETTINGS: &str = ".claude/settings.json";

/// A PATH whose first `moai` is this build, which a plan that rewrites an installed set needs.
fn path_with_this_build() -> String {
    let dir = Path::new(common::MOAI_BIN).parent().unwrap();
    format!("{}:/usr/bin:/bin", dir.display())
}

fn hooks_command(home: &TempHome, project: &Path, verb: &str, more: &[&str]) -> Output {
    let mut args = vec![verb, project.to_str().unwrap(), "--host", "claude"];
    args.extend(more);
    home.command(&args)
        .current_dir(project)
        .env("PATH", path_with_this_build())
        .output()
        .unwrap()
}

fn hooks_plan(home: &TempHome, project: &Path) -> Value {
    let out = hooks_command(home, project, "hooks-plan", &[]);
    assert!(out.status.success(), "hooks-plan refused: {}", said(&out));
    common::cli::ok_result(&out)
}

fn hooks_apply(home: &TempHome, project: &Path, plan: &Value) -> Output {
    let digest = plan["plan_digest"].as_str().unwrap();
    let more = [
        "--plan-digest",
        digest,
        "--permission-reference",
        "fixture-approved",
    ];
    hooks_command(home, project, "hooks-apply", &more)
}

fn receipt_file(project: &Path) -> PathBuf {
    moai_cli::state_root::path(project, "manifests").join("claude-settings.json")
}

/// A git project that holds the hook set with the matcher of the releases before this change:
/// the settings `hooks` and the ownership receipt, as such a release left them. The earlier
/// matcher is the one the legacy generator still writes.
fn earlier_install(home: &TempHome) -> PathBuf {
    let project = project(home);
    common::git::git_ok(&project, &["init", "-q"]);
    write_profile(&project, None);
    let set = moai_cli::hooks::current_hooks_in("claude", Some(home.path())).unwrap();
    let mut hooks = Value::Object(set);
    let legacy = moai_cli::hooks::legacy_hooks("claude").unwrap();
    hooks["PreToolUse"][1]["matcher"] = legacy["PreToolUse"][1]["matcher"].clone();
    let settings = serde_json::to_vec_pretty(&json!({ "hooks": hooks })).unwrap();
    let receipt = json!({"schema_version": 1, "settings_path": SETTINGS,
        "owned": {"hooks": hooks}, "settings_sha256": moai_cli::digest(&settings)});
    fs::create_dir_all(project.join(".claude")).unwrap();
    fs::write(project.join(SETTINGS), &settings).unwrap();
    fs::create_dir_all(receipt_file(&project).parent().unwrap()).unwrap();
    fs::write(receipt_file(&project), receipt.to_string()).unwrap();
    project
}

fn installed_matcher(project: &Path) -> Value {
    let settings: Value =
        serde_json::from_slice(&fs::read(project.join(SETTINGS)).unwrap()).unwrap();
    settings["hooks"]["PreToolUse"][1]["matcher"].clone()
}

/// The one host of the hook layer `moai update` previews for `project`.
fn update_layer(home: &TempHome, project: &Path) -> moai_cli::update_hooks::HostPlan {
    let path = path_with_this_build();
    let layer = moai_cli::update_hooks::plan_in(home.path(), project, &path, None).unwrap();
    assert_eq!(layer.hosts.len(), 1, "{layer:?}");
    layer.hosts[0].clone()
}

/// SPEC-20261130-forbidden-path-hook AC-23 (REQ-23): an installed set MoAI owns, with the
/// earlier matcher, is planned as an update by `hooks-plan` and by the hook layer of
/// `moai update`, and the update writes the new matcher.
#[test]
fn fp_update_plans_the_new_matcher() {
    let home = TempHome::new();
    let project = earlier_install(&home);
    let plan = hooks_plan(&home, &project);
    assert_eq!(plan["action"], json!("update"), "{plan}");
    assert_eq!(plan["conflicts"], json!([]), "{plan}");
    let layer = update_layer(&home, &project);
    assert_eq!(layer.action, "update", "{layer:?}");
    assert!(layer.plan_digest.is_some(), "{layer:?}");

    let out = hooks_apply(&home, &project, &plan);
    assert!(out.status.success(), "hooks-apply refused: {}", said(&out));
    let new = json!(moai_cli::hooks::CLAUDE_PREFLIGHT_MATCHER);
    assert_eq!(installed_matcher(&project), new);
    let again = hooks_plan(&home, &project);
    assert_eq!(again["action"], json!("unchanged"), "{again}");
}

/// SPEC-20261130-forbidden-path-hook AC-24 (REQ-24): the same installed set with a `hooks` key
/// the user changed is a conflict, nothing is planned for writing and nothing is written.
#[test]
fn fp_edited_hooks_stay_a_conflict() {
    let home = TempHome::new();
    let project = earlier_install(&home);
    let mut settings: Value =
        serde_json::from_slice(&fs::read(project.join(SETTINGS)).unwrap()).unwrap();
    settings["hooks"]["PreToolUse"][1]["matcher"] = json!("Bash");
    fs::write(project.join(SETTINGS), settings.to_string()).unwrap();
    let files =
        || [project.join(SETTINGS), receipt_file(&project)].map(|file| fs::read(file).unwrap());
    let before = files();

    let plan = hooks_plan(&home, &project);
    assert_eq!(plan["action"], json!("conflict"), "{plan}");
    assert_eq!(plan["conflicts"], json!(["hooks"]), "{plan}");
    assert_eq!(plan["planned_sha256"], Value::Null, "{plan}");
    let layer = update_layer(&home, &project);
    assert_eq!(layer.action, "conflict", "{layer:?}");
    assert_eq!(layer.plan_digest, None, "{layer:?}");

    let out = hooks_apply(&home, &project, &plan);
    assert!(!out.status.success(), "applied a conflict: {}", said(&out));
    assert!(said(&out).contains("conflict in"), "{}", said(&out));
    assert_eq!(files(), before);
}

/// SPEC-20261130-forbidden-path-hook AC-25 (REQ-25): the `engine_capabilities` answer of
/// `hooks-plan` adds one sentence for what the path judgment reads and one for what it does not,
/// and keeps the sentences it had.
#[test]
fn fp_capabilities_name_what_is_read() {
    let home = TempHome::new();
    let project = project(&home);
    write_profile(&project, None);
    let plan = hooks_plan(&home, &project);
    let had = moai_cli::hook_engine::capabilities("claude");
    let added = |list: &str| -> String {
        let now = plan["engine_capabilities"]["tool-preflight"][list]
            .as_array()
            .unwrap();
        let before = had["tool-preflight"][list].as_array().unwrap();
        assert_eq!(now.len(), before.len() + 1, "{list}: {now:?}");
        assert_eq!(now[..before.len()], before[..], "{list}");
        now[before.len()].as_str().unwrap().to_string()
    };
    let read = added("guards");
    for part in [
        "forbidden_paths",
        "enforce",
        "observe",
        "Read file_path",
        "Grep path and glob",
        "not a ! glob",
        "Glob pattern and path",
        "every word and redirection target",
        "after the first =",
        "sh -c",
        "eval",
        "substitution",
        "find",
        "du",
        "ls -R",
        "ls --recursive",
        "literal cd",
        "~",
    ] {
        assert!(read.contains(part), "{part}: {read}");
    }
    let open = added("not_guarded");
    for part in [
        "forbidden_paths",
        "expansion",
        "literal text only",
        "glob or brace",
        "here-document",
        "here-string",
        "script files",
        "inside a longer word",
        "MCP and other tools",
        "Write, Edit, MultiEdit and NotebookEdit",
        "xargs",
        "env -C",
        "sudo -D",
        "pushd",
        "popd",
        "cd the text does not hold",
        "cannot be split",
        "no finding",
        "grep -r and rg are not walks",
    ] {
        assert!(open.contains(part), "{part}: {open}");
    }
}

// ---- the gaps left before enforce (SPEC-20261130-forbidden-path-gaps) ----

/// The one host of the hook layer `moai update` previews, as its JSON, and the layer's summary.
fn update_preview(home: &TempHome, project: &Path) -> (Value, String) {
    let path = path_with_this_build();
    let layer = moai_cli::update_hooks::plan_in(home.path(), project, &path, None).unwrap();
    let hosts = layer.to_json()["hosts"].clone();
    assert_eq!(hosts.as_array().unwrap().len(), 1, "{hosts}");
    (hosts[0].clone(), layer.summary())
}

/// [`earlier_install`] with a preflight group that runs the old binary and is not in the legacy
/// set: the current matcher with the legacy command, owned by the receipt like the rest.
fn earlier_install_of_the_old_binary(home: &TempHome) -> PathBuf {
    let project = earlier_install(home);
    let mut settings: Value =
        serde_json::from_slice(&fs::read(project.join(SETTINGS)).unwrap()).unwrap();
    let legacy = moai_cli::hooks::legacy_hooks("claude").unwrap();
    let group = &mut settings["hooks"]["PreToolUse"][1];
    group["matcher"] = json!(moai_cli::hooks::CLAUDE_PREFLIGHT_MATCHER);
    group["hooks"][0]["command"] = legacy["PreToolUse"][1]["hooks"][0]["command"].clone();
    let bytes = serde_json::to_vec_pretty(&settings).unwrap();
    let receipt = json!({"schema_version": 1, "settings_path": SETTINGS,
        "owned": {"hooks": settings["hooks"]}, "settings_sha256": moai_cli::digest(&bytes)});
    fs::write(project.join(SETTINGS), &bytes).unwrap();
    fs::write(receipt_file(&project), receipt.to_string()).unwrap();
    project
}

/// SPEC-20261130-forbidden-path-gaps AC-1 (REQ-1, REQ-2, REQ-8).
#[test]
fn fp_update_summary_counts_cli_entries_only() {
    let old = moai_cli::hooks::LEGACY_BINARY;

    // Only the matcher is earlier: no entry runs the old binary.
    let home = TempHome::new();
    let project = earlier_install(&home);
    let (host, summary) = update_preview(&home, &project);
    assert_eq!(host["action"], json!("update"), "{host}");
    assert!(!summary.contains(old), "{summary}");
    assert!(
        summary.contains("(1 earlier MoAI hook entries are replaced)"),
        "{summary}"
    );
    assert_eq!(host["migration"], json!(0), "{host}");
    assert_eq!(host["replaced"], json!(1), "{host}");

    // A replaced group that runs the old binary is counted with the old-set entries.
    let home = TempHome::new();
    let project = earlier_install_of_the_old_binary(&home);
    let (host, summary) = update_preview(&home, &project);
    assert_eq!(host["action"], json!("update"), "{host}");
    assert!(
        summary.contains(&format!("(1 {old} hook entries become moai)")),
        "{summary}"
    );
    assert!(!summary.contains("earlier MoAI hook entries"), "{summary}");
    assert_eq!(host["migration"], json!(1), "{host}");
    assert_eq!(host["replaced"], json!(0), "{host}");
}

/// SPEC-20261130-forbidden-path-gaps AC-2 (REQ-3, REQ-5).
#[test]
fn fp_link_after_cd() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    for folder in ["website-handoff-a", "sub", "src"] {
        fs::create_dir_all(project.join(folder)).unwrap();
    }
    fs::write(project.join("website-handoff-a/secret.txt"), "s").unwrap();
    fs::write(project.join("src/a.rs"), "a").unwrap();
    symlink("../website-handoff-a/secret.txt", project.join("sub/link")).unwrap();
    symlink("../src/a.rs", project.join("sub/open")).unwrap();
    symlink("website-handoff-a/secret.txt", project.join("top")).unwrap();

    assert_commands(
        &home,
        &project,
        &[
            ("cd sub && cat link", true),
            ("cd sub && cat < link", true),
            ("cd sub && echo x >> link", true),
            ("cd sub && sh -c 'cat link'", true),
            ("sh -c 'cd sub && cat link'", true),
            ("cd sub && eval 'cat link'", true),
            ("eval 'cd sub'; cat link", true),
            ("cd sub && echo \"$(cat link)\"", true),
            ("cd sub && tool --file=link", true),
            // What does not lead to a closed path from either folder.
            ("cd sub && cat open", false),
            ("cd src && cat a.rs", false),
            ("cat link", false),
            ("(cd sub); cat link", false),
            ("sh -c 'cd sub'; cat link", false),
            ("cd sub && cat link$X", false),
            // A link the call's own folder resolves stays judged after a `cd`.
            ("cd sub && cat top", true),
        ],
    );
}

/// SPEC-20261130-forbidden-path-gaps AC-3 (REQ-4).
#[test]
fn fp_split_glob() {
    let home = TempHome::new();
    let project = checkout_at(&home, "work/demo", Some(&enforce()));
    for (tool, tool_input, expected) in [
        (
            "Glob",
            json!({"path": "target", "pattern": "migration-reports/*"}),
            true,
        ),
        (
            "Grep",
            json!({"pattern": "x", "path": "target", "glob": "migration-reports/**"}),
            true,
        ),
        (
            "Glob",
            json!({"pattern": "target/**/migration-reports/*"}),
            true,
        ),
        (
            "Grep",
            json!({"pattern": "x", "glob": "target/**/migration-reports/*.md"}),
            true,
        ),
        (
            "Glob",
            json!({"path": project.join("target"), "pattern": "**/migration-reports/*"}),
            true,
        ),
        (
            "Glob",
            json!({"path": "targets", "pattern": "migration-reports/*"}),
            false,
        ),
        (
            "Glob",
            json!({"path": "target", "pattern": "migration-notes/*"}),
            false,
        ),
        ("Glob", json!({"pattern": "migration-reports/*"}), false),
        (
            "Glob",
            json!({"pattern": "target/**/migration-notes/*"}),
            false,
        ),
        (
            "Glob",
            json!({"pattern": "target/sub/migration-reports/*"}),
            false,
        ),
        (
            "Grep",
            json!({"pattern": "x", "path": "target", "glob": "!migration-reports/**"}),
            false,
        ),
    ] {
        let input = call_of(tool, tool_input, &project);
        assert_eq!(refused(&home, &project, &input), expected, "{input}");
    }
}

/// SPEC-20261130-forbidden-path-gaps AC-6 (REQ-6): the sentence of the path judgment also names
/// the two forms this SPEC adds.
#[test]
fn fp_capabilities_name_the_split_forms() {
    let home = TempHome::new();
    let project = project(&home);
    write_profile(&project, None);
    let plan = hooks_plan(&home, &project);
    let guards = plan["engine_capabilities"]["tool-preflight"]["guards"]
        .as_array()
        .unwrap();
    let read = guards.last().unwrap().as_str().unwrap();
    for part in [
        "forbidden_paths",
        "from the folder a literal cd earlier in the text led to",
        "** segment read as no folder",
        "joined below path",
    ] {
        assert!(read.contains(part), "{part}: {read}");
    }
}
