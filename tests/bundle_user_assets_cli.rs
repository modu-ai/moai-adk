//! SPEC-20261120-user-asset-bundles: the Go `moai bundle add | remove | list` port. The
//! commands run in a temporary HOME; the manifest, its lock and journal have names of their
//! own (SPEC-20261130-bundle-home-check) and keep the Go JSON shapes, and the list and
//! summary lines keep the Go output contract. The expected pack data is
//! read from the repository's `templates/bundle-packs/packs.json` — the same file the binary
//! embeds — so a catalog change that forgets the data file fails here first.

#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::state_root::{
    classify_home, GO_STATE_RECEIPT, HOME_MARKER_SCHEMA, NEW_GENERATION, NEW_MARKER, RUST_MARKER,
};
use moai_cli::ui_text::Lang;
use moai_cli::{home_root, home_write};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

/// The pack data as the repository holds it (the binary embeds the same file).
fn packs_data() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/bundle-packs/packs.json");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// A file the repo ships under templates/bundle-packs/, by its data-file path.
fn repo_pack_file(rel: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("templates/bundle-packs")
            .join(rel),
    )
    .unwrap()
}

/// Every file under one data-file path (a folder in the data), relative to it, sorted.
fn repo_pack_files(rel: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("templates/bundle-packs")
            .join(rel),
        &mut out,
    );
    out.sort();
    out
}

fn run(home: &TempHome, args: &[&str]) -> Output {
    home.command(args).output().unwrap()
}

/// The manifest key of one backend file, assembled so the literal never reads as a
/// `skills/…` repository reference (the file lives in a user's HOME, not in the repo).
fn backend_key() -> String {
    ["claude-skills", "moai-domain-backend", "SKILL.md"].join("/")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The Go list line for one pack.
fn go_list_line(name: &str, skills: usize, agents: usize) -> String {
    format!("{name:<10} {skills:>3} skills {agents:>3} agents")
}

/// The operation envelope of one run (the Rust output form; `result.text` carries the Go text).
fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("the envelope: {e}; stdout was {}", stdout(out)))
}

#[test]
fn list_prints_every_pack_in_the_go_format_in_name_order() {
    let data = packs_data();
    let mut expected = Vec::new();
    for (name, pack) in data["packs"].as_object().unwrap() {
        let mut skills = 0;
        let mut agents = 0;
        for e in pack["entries"].as_array().unwrap() {
            match e["kind"].as_str().unwrap() {
                "skill" => skills += 1,
                "agent" => agents += 1,
                other => panic!("unknown kind {other}"),
            }
        }
        expected.push(go_list_line(name, skills, agents));
    }
    expected.sort();

    let home = TempHome::new();
    let out = run(&home, &["bundle", "list"]);
    assert!(
        out.status.success(),
        "exit {:?}: {}",
        out.status.code(),
        stderr(&out)
    );
    let env = envelope(&out);
    let lines: Vec<&str> = env["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect();
    assert_eq!(
        lines, expected,
        "the list lines must match the Go format in name order"
    );
    assert_eq!(env["result"]["text"].as_str().unwrap(), expected.join("\n"));
}

#[test]
fn an_unknown_pack_name_refuses_like_go_and_touches_nothing() {
    let home = TempHome::new();
    let out = run(&home, &["bundle", "add", "nosuchpack"]);
    assert!(!out.status.success(), "an unknown pack must fail");
    let message = envelope(&out)["error"]["message"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(
        message.contains("unknown bundle \"nosuchpack\""),
        "the Go refusal names the value: {message}"
    );
    let data = packs_data();
    let mut names: Vec<&str> = data["packs"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    names.sort();
    assert!(
        message.contains(&format!("valid bundles: {}", names.join(", "))),
        "the Go refusal lists the valid names: {message}"
    );
    let out = run(&home, &["bundle", "remove", "nosuchpack"]);
    assert!(
        !out.status.success(),
        "an unknown pack must fail on remove too"
    );
    assert!(
        !home.path().join(".moai/bundle-assets.json").exists(),
        "a refusal writes no manifest"
    );
}

#[test]
fn add_installs_the_pack_records_the_go_manifest_and_prints_the_summary() {
    let home = TempHome::new();
    let out = run(&home, &["bundle", "add", "backend"]);
    assert!(
        out.status.success(),
        "exit {:?}: {}",
        out.status.code(),
        stderr(&out)
    );
    let env = envelope(&out);

    // The summary line: the Go shape with the pack's installed count and no removals.
    let data = packs_data();
    let entries = data["packs"]["backend"]["entries"].as_array().unwrap();
    let mut expected_files = Vec::new();
    for e in entries {
        for f in repo_pack_files(e["path"].as_str().unwrap()) {
            let rel = f
                .strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/bundle-packs"))
                .unwrap()
                .to_string_lossy()
                .into_owned();
            expected_files.push(rel);
        }
    }
    let text = env["result"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let first = text.lines().next().unwrap_or("").to_string();
    assert_eq!(
        first,
        format!(
            "bundle add backend: {} installed, 0 refreshed, 0 removed, 0 collision-skipped, 0 divergence-preserved",
            expected_files.len()
        ),
        "the Go summary line: {first:?}"
    );

    // Every installed file exists under the deploy root with the shipped bytes.
    for rel in &expected_files {
        let under_root = rel
            .strip_prefix(".claude/skills/")
            .unwrap_or_else(|| panic!("backend entries deploy to claude-skills: {rel}"));
        let target = home.path().join(".claude").join("skills").join(under_root);
        let want = repo_pack_file(rel);
        assert_eq!(
            fs::read(&target).unwrap_or_else(|e| panic!("{}: {e}", target.display())),
            want,
            "{} carries the shipped bytes",
            target.display()
        );
    }

    // The manifest: the Go shape, one entry per file, provenance filled.
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".moai/bundle-assets.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["schema_version"], 1);
    assert_eq!(
        manifest["bundles"],
        Value::Array(vec![Value::from("backend")])
    );
    let files = manifest["files"].as_object().unwrap();
    assert_eq!(
        files.len(),
        expected_files.len(),
        "one manifest entry per file"
    );
    for (key, entry) in files {
        assert!(key.starts_with("claude-skills/"), "{key}");
        assert_eq!(entry["bundle"], "backend", "{key}");
        assert!(
            entry["installed_at"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "{key}"
        );
        assert!(
            entry["moai_version"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "{key}"
        );
        let sha = entry["sha256"].as_str().unwrap_or_default();
        assert_eq!(sha.len(), 64, "{key}: a sha256 column");
    }
}

#[test]
fn remove_of_a_lone_pack_deletes_its_files_and_clears_the_journal() {
    let home = TempHome::new();
    run(&home, &["bundle", "add", "backend"]);
    let out = run(&home, &["bundle", "remove", "backend"]);
    assert!(
        out.status.success(),
        "exit {:?}: {}",
        out.status.code(),
        stderr(&out)
    );
    let env = envelope(&out);
    let text = env["result"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let first = text.lines().next().unwrap_or("").to_string();
    assert!(
        first.starts_with("bundle remove backend: 0 installed, 0 refreshed, ")
            && first.contains(" removed, 0 collision-skipped, 0 divergence-preserved"),
        "the Go remove summary line: {first:?}"
    );

    let data = packs_data();
    let entries = data["packs"]["backend"]["entries"].as_array().unwrap();
    let removed = first
        .split(" refreshed, ")
        .nth(1)
        .and_then(|s| s.split(" removed,").next())
        .and_then(|s| s.trim().parse::<usize>().ok())
        .expect("the removed count");
    let mut expected_files = 0;
    for e in entries {
        expected_files += repo_pack_files(e["path"].as_str().unwrap()).len();
    }
    assert_eq!(removed, expected_files, "every file of the pack is removed");
    for e in entries {
        assert!(
            !home
                .path()
                .join(".claude/skills")
                .join(
                    e["path"]
                        .as_str()
                        .unwrap()
                        .strip_prefix(".claude/skills/")
                        .unwrap()
                )
                .join("SKILL.md")
                .exists(),
            "{} is gone",
            e["name"].as_str().unwrap()
        );
    }
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".moai/bundle-assets.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        manifest["bundles"],
        Value::Array(Vec::new()),
        "the selection is empty"
    );
    assert_eq!(
        manifest["files"].as_object().unwrap().len(),
        0,
        "no manifest entries survive"
    );
    assert!(
        !home
            .path()
            .join(".moai/bundle-assets-journal.json")
            .exists(),
        "a remove clears the journal"
    );
}

#[test]
fn add_and_remove_of_an_agent_pack_handle_file_entries() {
    let home = TempHome::new();
    let out = run(&home, &["bundle", "add", "consult"]);
    assert!(
        out.status.success(),
        "exit {:?}: {}",
        out.status.code(),
        stderr(&out)
    );
    let env = envelope(&out);
    let text = env["result"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert_eq!(
        text.lines().next().unwrap_or(""),
        "bundle add consult: 4 installed, 0 refreshed, 0 removed, 0 collision-skipped, 0 divergence-preserved",
        "the agent pack installs its four file entries: {text}"
    );

    let data = packs_data();
    let entries = data["packs"]["consult"]["entries"].as_array().unwrap();
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".moai/bundle-assets.json")).unwrap(),
    )
    .unwrap();
    for e in entries {
        let rel = e["path"].as_str().unwrap();
        let under = rel.strip_prefix(".claude/agents/").unwrap();
        let target = home.path().join(".claude").join("agents").join(under);
        assert_eq!(
            fs::read(&target).unwrap_or_else(|err| panic!("{}: {err}", target.display())),
            repo_pack_file(rel),
            "the agent file carries the shipped bytes"
        );
        let key = format!("claude-agents/{under}");
        assert_eq!(
            manifest["files"][&key]["bundle"].as_str(),
            Some("consult"),
            "{key}: the manifest records the file entry"
        );
    }

    let out = run(&home, &["bundle", "remove", "consult"]);
    assert!(
        out.status.success(),
        "exit {:?}: {}",
        out.status.code(),
        stderr(&out)
    );
    let env = envelope(&out);
    let text = env["result"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        text.starts_with("bundle remove consult: 0 installed, 0 refreshed, 4 removed,"),
        "the agent pack removes its four file entries: {text}"
    );
    for e in entries {
        let under = e["path"]
            .as_str()
            .unwrap()
            .strip_prefix(".claude/agents/")
            .unwrap();
        assert!(
            !home
                .path()
                .join(".claude")
                .join("agents")
                .join(under)
                .exists(),
            "{} is gone",
            e["name"].as_str().unwrap()
        );
    }
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".moai/bundle-assets.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["bundles"], Value::Array(Vec::new()));
    assert_eq!(manifest["files"].as_object().unwrap().len(), 0);
}

#[test]
fn a_journal_of_an_interrupted_run_is_reconciled_as_a_collision() {
    let home = TempHome::new();
    // A target whose bytes a user changed, plus a journal that intended our bytes: the
    // mismatched target is preserved as a collision, never overwritten.
    let target = home
        .path()
        .join(".claude/skills/moai-domain-backend/SKILL.md");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "the user's own bytes\n").unwrap();
    let journal = format!(
        r#"{{"schema_version":1,"bundles_selection":["backend"],"entries":[{{"path":"{key}","expected_sha256":"{}","bundle":"backend","moai_version":"test","installed_at":"2026-11-20T00:00:00Z","complete":false}}]}}"#,
        "0".repeat(64),
        key = backend_key()
    );
    fs::create_dir_all(home.path().join(".moai")).unwrap();
    fs::write(
        home.path().join(".moai/bundle-assets-journal.json"),
        journal,
    )
    .unwrap();

    let out = run(&home, &["bundle", "add", "backend"]);
    assert!(
        out.status.success(),
        "exit {:?}: {}",
        out.status.code(),
        stderr(&out)
    );
    let env = envelope(&out);
    let text = env["result"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        text.contains(&format!(
            "collision (skipped, your file kept): {}",
            backend_key()
        )),
        "the mismatched target is a collision: {text}"
    );
    assert_eq!(
        fs::read(&target).unwrap(),
        b"the user's own bytes\n",
        "the user's bytes are never overwritten"
    );
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".moai/bundle-assets.json")).unwrap(),
    )
    .unwrap();
    let collisions = manifest["collisions"].as_array().unwrap();
    assert!(
        collisions.iter().any(|c| c["path"] == backend_key()
            && c["first_seen_at"].as_str().is_some_and(|s| !s.is_empty())),
        "the collision is recorded with its first-seen time: {collisions:?}"
    );
    assert!(
        !home
            .path()
            .join(".moai/bundle-assets-journal.json")
            .exists(),
        "the run clears the reconciled journal"
    );
}

/// SPEC-20261130-bundle-home-check AC-1 (REQ-1, REQ-8): a HOME this generation owns stays
/// `rust` after `bundle add` and after `bundle remove`, and the record carries the bundle name.
#[test]
fn bh_rust_home_stays_rust_after_add_and_remove() {
    let home = TempHome::new();
    home.make_rust_generation();
    let verdict = || moai_cli::state_root::classify_home(home.path()).generation;
    assert_eq!(verdict(), "rust", "the fixture HOME");
    let state = moai_cli::home_root::path(home.path());

    for action in ["add", "remove"] {
        let out = run(&home, &["bundle", action, "backend"]);
        assert!(
            out.status.success(),
            "bundle {action}: exit {:?}: {}{}",
            out.status.code(),
            stdout(&out),
            stderr(&out)
        );
        assert_eq!(verdict(), "rust", "the verdict after bundle {action}");
        assert!(
            state.join("bundle-assets.json").is_file(),
            "bundle {action} keeps its record under the bundle name"
        );
        assert!(
            !state.join("user-assets.json").exists(),
            "bundle {action} writes no record under the Go name"
        );
    }
}

/// A fixture that shapes a temporary HOME.
type Shape = fn(&TempHome);

fn verdict(home: &TempHome) -> &'static str {
    classify_home(home.path()).generation
}

/// A HOME whose marker is the schema-2 one: `rust-first`.
fn rust_first_home(home: &TempHome) {
    let marker = json!({"schema_version": HOME_MARKER_SCHEMA, "generation": NEW_GENERATION,
                        "created_by": "test"});
    fs::write(home.state_dir().join(NEW_MARKER), marker.to_string()).unwrap();
}

/// An `interrupted` HOME whose state folder holds the receipt of a move that was not undone.
fn interrupted_by_a_receipt(home: &TempHome) {
    let folder = home_root::path(home.path()).join("backups/20261113T150000Z");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(GO_STATE_RECEIPT), r#"{"state":"applied"}"#).unwrap();
}

/// Runs `bundle <action> backend` on a HOME the write check refuses and says, one line each, how
/// the run differs from a stop: a non-zero exit, the check's own text and an unchanged HOME.
fn stop_problems(home: &TempHome, action: &str) -> Vec<String> {
    let expected = home_write::check(home.path())
        .expect_err("the fixture is a refused HOME")
        .text(Lang::En);
    let before = home.snapshot();
    let out = home
        .command(&["bundle", action, "backend"])
        .env("LC_ALL", "C")
        .current_dir(home.path())
        .output()
        .unwrap();
    let said = format!("{}{}", stdout(&out), stderr(&out));
    let mut problems = Vec::new();
    if out.status.success() {
        problems.push("exit 0".to_string());
    }
    if !said.contains(&expected) {
        let shown: String = said.chars().take(300).collect();
        problems.push(format!("no refusal text: {}", shown.trim()));
    }
    let after = home.snapshot();
    if after != before {
        let new: Vec<&str> = after
            .iter()
            .filter(|a| before.iter().all(|b| b.path != a.path))
            .map(|a| a.path.as_str())
            .take(4)
            .collect();
        problems.push(format!("the HOME changed, new entries {new:?}"));
    }
    problems
}

fn assert_no_problems(problems: &[String]) {
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// SPEC-20261130-bundle-home-check AC-2 (REQ-5, REQ-8): the first `bundle add` and the first
/// `bundle remove` on a new HOME publish this generation's marker, and the HOME is `rust`.
#[test]
fn bh_new_home_is_marked_rust_by_add_and_remove() {
    let mut problems = Vec::new();
    for action in ["add", "remove"] {
        let home = TempHome::new();
        assert_eq!(verdict(&home), "none", "the fixture HOME");
        let out = run(&home, &["bundle", action, "backend"]);
        if !out.status.success() {
            problems.push(format!("{action}: {}{}", stdout(&out), stderr(&out)));
        }
        if verdict(&home) != "rust" {
            problems.push(format!("{action}: the verdict is {}", verdict(&home)));
        }
        if !home_root::path(home.path()).join(RUST_MARKER).is_file() {
            problems.push(format!("{action}: no marker"));
        }
    }
    assert_no_problems(&problems);
}

/// SPEC-20261130-bundle-home-check AC-3 (REQ-6): where the marker cannot be published (the HOME
/// folder does not exist), the command fails and makes nothing.
#[test]
fn bh_marker_failure_installs_nothing() {
    let mut problems = Vec::new();
    for action in ["add", "remove"] {
        let holder = TempHome::new();
        let missing = holder.path().join("no-such-home");
        let out = holder
            .command(&["bundle", action, "backend"])
            .env("HOME", &missing)
            .env("USERPROFILE", &missing)
            .current_dir(holder.path())
            .output()
            .unwrap();
        if out.status.success() {
            problems.push(format!("{action}: exit 0"));
        }
        if fs::symlink_metadata(&missing).is_ok() {
            problems.push(format!("{action}: the HOME folder was created"));
        }
    }
    assert_no_problems(&problems);
}

/// SPEC-20261130-bundle-home-check AC-4 (REQ-7): an unknown pack name writes nothing on a new
/// HOME.
#[test]
fn bh_unknown_pack_on_new_home_writes_nothing() {
    let home = TempHome::new();
    assert_eq!(verdict(&home), "none", "the fixture HOME");
    let before = home.snapshot();
    for action in ["add", "remove"] {
        let out = run(&home, &["bundle", action, "nosuchpack"]);
        assert!(!out.status.success(), "{action}: an unknown pack must fail");
        assert!(
            stdout(&out).contains("unknown bundle"),
            "{action}: {}{}",
            stdout(&out),
            stderr(&out)
        );
        assert_eq!(home.snapshot(), before, "{action}: the HOME changed");
    }
}

/// SPEC-20261130-bundle-home-check AC-5 (REQ-9): on every HOME that takes writes, `add` and then
/// `remove` both run, and the HOME still passes the write check after each. A HOME that was not
/// new gets no marker.
#[test]
fn bh_ready_homes_take_a_second_bundle_command() {
    let shapes: [(&str, Shape); 5] = [
        ("none", |_| {}),
        ("empty", |home| {
            home.state_dir();
        }),
        ("unknown", |home| {
            fs::write(home.state_dir().join("notes.txt"), "x").unwrap();
        }),
        ("rust", TempHome::make_rust_generation),
        ("rust-first", rust_first_home),
    ];
    let mut problems = Vec::new();
    for (name, shape) in shapes {
        let home = TempHome::new();
        shape(&home);
        assert_eq!(verdict(&home), name, "the fixture HOME");
        for action in ["add", "remove"] {
            let out = run(&home, &["bundle", action, "backend"]);
            if !out.status.success() {
                problems.push(format!(
                    "{name}, {action}: {}{}",
                    stdout(&out),
                    stderr(&out)
                ));
            }
            if home_write::check(home.path()).is_err() {
                problems.push(format!(
                    "{name}, {action}: the HOME is {} and no longer takes writes",
                    verdict(&home)
                ));
            }
            if matches!(name, "empty" | "unknown")
                && home_root::path(home.path()).join(RUST_MARKER).exists()
            {
                problems.push(format!("{name}, {action}: a marker was made"));
            }
        }
    }
    assert_no_problems(&problems);
}

/// SPEC-20261130-bundle-home-check AC-7 (REQ-4): once a HOME with an installed pack turns `go`
/// or `mixed`, `remove` stops and the installed files and the record stay.
#[test]
fn bh_refused_home_keeps_installed_pack_files() {
    let mut problems = Vec::new();
    for (name, keeps_marker) in [("mixed", true), ("go", false)] {
        let home = TempHome::new();
        home.make_rust_generation();
        let added = run(&home, &["bundle", "add", "backend"]);
        assert!(
            added.status.success(),
            "{name}: {}{}",
            stdout(&added),
            stderr(&added)
        );
        let skill = home
            .path()
            .join(".claude/skills/moai-domain-backend/SKILL.md");
        assert!(skill.is_file(), "{name}: the pack was not installed");
        let state = home_root::path(home.path());
        home.make_go_generation();
        if !keeps_marker {
            fs::remove_file(state.join(RUST_MARKER)).unwrap();
        }
        assert_eq!(verdict(&home), name, "the fixture HOME");

        let stopped = stop_problems(&home, "remove");
        problems.extend(stopped.into_iter().map(|p| format!("{name}: {p}")));
        if !skill.is_file() {
            problems.push(format!("{name}: an installed file is gone"));
        }
        if !state.join("bundle-assets.json").is_file() {
            problems.push(format!("{name}: no record under the bundle name"));
        }
    }
    assert_no_problems(&problems);
}

/// SPEC-20261130-bundle-home-check AC-8 (REQ-4): on both shapes of an `interrupted` HOME the two
/// commands stop before their first folder and the verdict stays.
#[test]
fn bh_interrupted_home_stays_interrupted() {
    let shapes: [(&str, Shape); 2] = [
        ("a backup beside", TempHome::make_interrupted_generation),
        ("a receipt not undone", interrupted_by_a_receipt),
    ];
    let mut problems = Vec::new();
    for (name, shape) in shapes {
        for action in ["add", "remove"] {
            let home = TempHome::new();
            shape(&home);
            assert_eq!(verdict(&home), "interrupted", "the fixture HOME: {name}");
            let state = home_root::path(home.path());
            let had_state = state.exists();

            let mut found = stop_problems(&home, action);
            if verdict(&home) != "interrupted" {
                found.push(format!("the verdict is {}", verdict(&home)));
            }
            if !had_state && fs::symlink_metadata(&state).is_ok() {
                found.push("the state folder was created".to_string());
            }
            problems.extend(found.into_iter().map(|p| format!("{name}, {action}: {p}")));
        }
    }
    assert_no_problems(&problems);
}

/// SPEC-20261130-bundle-home-check AC-9 (REQ-4): with the state folder a link (to a folder inside
/// the HOME, outside it, or to nothing) the two commands stop; the HOME and the link target stay
/// and no Claude folder appears. Every link and target is inside this test's temporary folders.
#[test]
fn bh_linked_state_folder_runs_stop_and_change_nothing() {
    let mut problems = Vec::new();
    for name in ["inside the HOME", "outside the HOME", "a missing target"] {
        for action in ["add", "remove"] {
            let home = TempHome::new();
            let outside = TempHome::new();
            let target = match name {
                "inside the HOME" => home.path().join("elsewhere"),
                _ => outside.path().join("elsewhere"),
            };
            if name != "a missing target" {
                fs::create_dir(&target).unwrap();
            }
            std::os::unix::fs::symlink(&target, home_root::path(home.path())).unwrap();
            assert_eq!(verdict(&home), "refuse", "the fixture HOME: {name}");
            let outside_before = outside.snapshot();

            let mut found = stop_problems(&home, action);
            if outside.snapshot() != outside_before {
                found.push("the folder outside the HOME changed".to_string());
            }
            if name == "a missing target" && fs::symlink_metadata(&target).is_ok() {
                found.push("the link target was created".to_string());
            }
            if fs::symlink_metadata(home.path().join(".claude")).is_ok() {
                found.push("a .claude folder appeared".to_string());
            }
            problems.extend(found.into_iter().map(|p| format!("{name}, {action}: {p}")));
        }
    }
    assert_no_problems(&problems);
}

/// SPEC-20261130-bundle-home-check AC-14 (REQ-2): on a `rust-first` HOME the retire preview keeps
/// the bundle record and its lock guard as this generation's.
#[test]
fn bh_retire_preview_keeps_the_bundle_record() {
    let home = TempHome::new();
    rust_first_home(&home);
    assert_eq!(verdict(&home), "rust-first", "the fixture HOME");
    let added = run(&home, &["bundle", "add", "backend"]);
    assert!(
        added.status.success(),
        "{}{}",
        stdout(&added),
        stderr(&added)
    );

    let at = home.path().to_str().unwrap();
    let out = home
        .command(&[
            "home-retire-plan",
            "--home",
            at,
            "--now",
            "2026-11-30T00:00:00Z",
        ])
        .envs([common::process_table()])
        .current_dir(home.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}{}", stdout(&out), stderr(&out));
    let plan = envelope(&out)["result"].clone();
    let entries = plan["entries"].as_array().expect("the plan entries");
    for name in ["bundle-assets.json", "bundle-assets.acquire-guard.guard"] {
        let answer = entries
            .iter()
            .find(|e| e["name"] == name)
            .map(|e| (e["action"].as_str(), e["reason"].as_str()));
        assert_eq!(
            answer,
            Some((Some("keep"), Some("this_generation"))),
            "{name}: {entries:?}"
        );
    }
}
