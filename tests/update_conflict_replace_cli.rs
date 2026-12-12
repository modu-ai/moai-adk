//! SPEC-20261207-update-conflict-replace: the agents layer and the rules layer of `moai update`
//! offer the same confirmed replacement the skill files already have: a token that names the
//! conflicting files, a backup copy first and the package bytes after it.
//!
//! Every case runs in a temporary HOME with a copy of this build's binary; the real HOME, the real
//! Claude folder and both real state folders are never read or written.

#![cfg(unix)]

mod common;
use common::CleanEnv;

#[path = "update_adopt_cli/trees.rs"]
mod trees;
use trees::{copy_tree, names_in, tree};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;
const NEWER: &str = moai_cli::home_root::MOAI_DIR;

/// What an earlier build left at the nested agent file, with no receipt that knows these bytes.
const OLD_IMPL: &str = "an earlier moai-impl written before receipts existed\n";
/// A flat agent file of the earlier layout that is not ours: its nested copy is a flat conflict.
const FLAT_AUDIT: &str = "my own audit agent\n";
const NESTED_AUDIT: &str = "a nested audit agent that differs from the package's\n";
const OLD_RULES: &str = "an earlier rules/moai.md\n";
const OLD_FLOW: &str = "an earlier rules/moai-flow.md\n";

fn package() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai")
}

fn agent_sources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("agents")
}

struct Home {
    _tmp: TempDir,
    home: PathBuf,
}

fn home() -> Home {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    fs::create_dir_all(moai_cli::home_root::path(&home)).unwrap();
    Home { _tmp: tmp, home }
}

/// A version folder with a copy of this build's binary, the package and the agent sources.
fn install(home: &Path) -> PathBuf {
    let folder = moai_cli::home_root::path(home).join("versions").join("a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    let exe = folder.join("bin/moai-cli");
    common::copy_executable(Path::new(EXE), &exe);
    copy_tree(&package(), &folder.join("skills/moai"));
    copy_tree(&agent_sources(), &folder.join("agents"));
    exe
}

fn run_env(exe: &Path, home: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    Command::new(exe)
        .args(args)
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", home)
        .env("LC_ALL", "C")
        .envs(env.iter().copied())
        .current_dir(home)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn run(exe: &Path, home: &Path, args: &[&str]) -> Output {
    run_env(exe, home, args, &[])
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}

fn result(out: &Output) -> Value {
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn sha_of(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn agent_file(home: &Path, name: &str) -> PathBuf {
    home.join(".claude/agents/moai").join(name)
}

fn rules_file(home: &Path, name: &str) -> PathBuf {
    home.join(".claude/rules").join(name)
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A HOME with the old nested agent file, a flat agent file of someone else's, and old rules
/// files; the binary that previews it.
fn conflict_home() -> (Home, PathBuf) {
    let h = home();
    let exe = install(&h.home);
    put(&agent_file(&h.home, "moai-impl.md"), OLD_IMPL);
    put(&h.home.join(".claude/agents/moai-audit.md"), FLAT_AUDIT);
    // The nested copy of the same name exists too and differs: the flat file is what makes it a
    // flat-file conflict, which keeps its own question and is never part of the offer.
    put(&agent_file(&h.home, "moai-audit.md"), NESTED_AUDIT);
    put(&rules_file(&h.home, "moai.md"), OLD_RULES);
    put(&rules_file(&h.home, "moai-flow.md"), OLD_FLOW);
    (h, exe)
}

fn preview(exe: &Path, home: &Path) -> Value {
    result(&run(exe, home, &["update"]))
}

fn digest_of(preview: &Value) -> String {
    preview["plan_digest"].as_str().unwrap().to_string()
}

fn offer<'a>(preview: &'a Value, layer: &str) -> &'a Value {
    &preview[layer]["hosts"][0]["conflict_replace"]
}

fn token_of(preview: &Value, layer: &str) -> String {
    offer(preview, layer)["confirm_token"]
        .as_str()
        .unwrap_or_else(|| panic!("no {layer} offer: {preview}"))
        .to_string()
}

fn offered_paths(offer: &Value) -> Vec<String> {
    offer["files"]
        .as_array()
        .unwrap_or_else(|| panic!("no offer: {offer}"))
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect()
}

fn backup_dirs(home: &Path, suffix: &str) -> Vec<PathBuf> {
    let root = moai_cli::home_root::path(home).join("backups");
    names_in(&root)
        .into_iter()
        .filter(|n| n.ends_with(suffix))
        .map(|n| root.join(n))
        .collect()
}

fn confirm(exe: &Path, home: &Path, digest: &str, tokens: &[&str], env: &[(&str, &str)]) -> Output {
    let mut args = vec!["update", "--confirm", digest];
    for t in tokens {
        args.push("--confirm-conflict-replace");
        args.push(t);
    }
    run_env(exe, home, &args, env)
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

/// AC-1: the nested old copy of an agent file is offered by name; a flat file of someone else's
/// is not; a HOME with no conflict carries no field at all.
#[test]
fn ac1_the_agents_layer_offers_the_replacement_of_a_nested_old_copy() {
    let (h, exe) = conflict_home();
    let p = preview(&exe, &h.home);
    let host = &p["agents"]["hosts"][0];
    let files: Vec<&Value> = host["files"].as_array().unwrap().iter().collect();
    let action = |name: &str| {
        files
            .iter()
            .find(|f| f["file"] == json!(name))
            .map(|f| f["action"].clone())
    };
    assert_eq!(action("moai-impl.md"), Some(json!("conflict")), "{p}");
    assert_eq!(action("moai-audit.md"), Some(json!("conflict")), "{p}");

    let o = offer(&p, "agents");
    assert_eq!(offered_paths(o), vec!["moai-impl.md"], "{o}");
    let flag = o["apply_flag"].as_str().unwrap();
    let token = o["confirm_token"].as_str().unwrap();
    assert_eq!(flag, format!("--confirm-conflict-replace {token}"));
    let tail = token
        .strip_prefix("conflict-replace:agents:claude:")
        .unwrap_or_else(|| panic!("{token}"));
    assert!(
        tail.len() == 16 && tail.bytes().all(|b| b.is_ascii_hexdigit()),
        "{token}"
    );
    assert!(
        o["backup_root"].as_str().unwrap().contains("backups"),
        "{o}"
    );
    assert_eq!(
        o["files"][0]["current_sha256"],
        json!(sha_of(OLD_IMPL.as_bytes()))
    );

    // No conflict: no field, so the plan bytes are what they were.
    let clean = home();
    let exe = install(&clean.home);
    let p = preview(&exe, &clean.home);
    for layer in ["agents", "routing"] {
        let host = p[layer]["hosts"][0].as_object().unwrap();
        assert!(!host.contains_key("conflict_replace"), "{layer}: {p}");
        assert!(!host.contains_key("backup_blocked"), "{layer}: {p}");
    }
}

/// AC-2: a rules file that is not the one moai last wrote is offered by name, and so is its flow
/// file; the token names the routing layer.
#[test]
fn ac2_the_rules_layer_offers_the_replacement_of_a_file_that_is_not_ours() {
    let (h, exe) = conflict_home();
    let p = preview(&exe, &h.home);
    let o = offer(&p, "routing");
    assert_eq!(
        offered_paths(o),
        vec!["rules/moai.md", "rules/moai-flow.md"],
        "{p}"
    );
    assert!(
        o["confirm_token"]
            .as_str()
            .unwrap()
            .starts_with("conflict-replace:routing:claude:"),
        "{o}"
    );
    assert_eq!(
        o["files"][0]["current_sha256"],
        json!(sha_of(OLD_RULES.as_bytes()))
    );
    assert_ne!(
        o["files"][0]["new_sha256"], o["files"][0]["current_sha256"],
        "{o}"
    );
}

/// AC-3: with the tokens the originals are copied first and the new bytes are written; without
/// them every byte stays; the token follows the bytes it was made for.
#[test]
fn ac3_the_tokens_back_the_files_up_and_replace_them_and_nothing_without_them() {
    // Without a token: every conflict stays, no backup folder is made.
    let (h, exe) = conflict_home();
    let p = preview(&exe, &h.home);
    result(&confirm(&exe, &h.home, &digest_of(&p), &[], &[]));
    assert_eq!(read(&agent_file(&h.home, "moai-impl.md")), OLD_IMPL);
    assert_eq!(read(&rules_file(&h.home, "moai.md")), OLD_RULES);
    assert_eq!(read(&rules_file(&h.home, "moai-flow.md")), OLD_FLOW);
    assert!(backup_dirs(&h.home, "-conflict").is_empty());

    // The token follows the bytes: another current file is another token.
    let (h, exe) = conflict_home();
    let before = preview(&exe, &h.home);
    put(&agent_file(&h.home, "moai-impl.md"), "another old copy\n");
    put(&rules_file(&h.home, "moai.md"), "another old rules\n");
    let after = preview(&exe, &h.home);
    for layer in ["agents", "routing"] {
        assert_ne!(
            token_of(&before, layer),
            token_of(&after, layer),
            "{layer}: the token binds the file's bytes"
        );
    }

    // With both tokens: copy first, then the new bytes.
    let (h, exe) = conflict_home();
    let p = preview(&exe, &h.home);
    let agents = token_of(&p, "agents");
    let routing = token_of(&p, "routing");
    let new_impl = offer(&p, "agents")["files"][0]["new_sha256"]
        .as_str()
        .unwrap()
        .to_string();
    let new_rules = offer(&p, "routing")["files"][0]["new_sha256"]
        .as_str()
        .unwrap()
        .to_string();
    let applied = result(&confirm(
        &exe,
        &h.home,
        &digest_of(&p),
        &[&agents, &routing],
        &[],
    ));
    // The flat file of someone else's stays a conflict of its own, so the agents part is
    // `partial` and names it; the nested file is written.
    assert_eq!(
        applied["agents_result"]["state"],
        json!("partial"),
        "{applied}"
    );
    let written = applied["agents_result"]["written"].as_array().unwrap();
    assert!(written.contains(&json!("claude:moai-impl.md")), "{applied}");
    assert!(
        !written.contains(&json!("claude:moai-audit.md")),
        "{applied}"
    );
    assert_eq!(
        applied["agents_result"]["kept"],
        json!(["claude:moai-audit.md"]),
        "{applied}"
    );
    assert_eq!(
        applied["routing_result"]["state"],
        json!("applied"),
        "{applied}"
    );
    assert_eq!(
        sha_of(&fs::read(agent_file(&h.home, "moai-impl.md")).unwrap()),
        new_impl
    );
    assert_eq!(
        sha_of(&fs::read(rules_file(&h.home, "moai.md")).unwrap()),
        new_rules
    );
    assert_ne!(read(&rules_file(&h.home, "moai-flow.md")), "", "flow rule");
    // The flat file of someone else's is still theirs, and its nested namesake is not replaced.
    assert_eq!(
        read(&h.home.join(".claude/agents/moai-audit.md")),
        FLAT_AUDIT
    );
    assert_eq!(read(&agent_file(&h.home, "moai-audit.md")), NESTED_AUDIT);

    let dirs = backup_dirs(&h.home, "-claude-agents-conflict");
    assert_eq!(dirs.len(), 1, "{dirs:?}");
    assert_eq!(read(&dirs[0].join("files/moai-impl.md")), OLD_IMPL);
    let dirs = backup_dirs(&h.home, "-claude-routing-conflict");
    assert_eq!(dirs.len(), 1, "{dirs:?}");
    assert_eq!(read(&dirs[0].join("files/rules/moai.md")), OLD_RULES);
    assert_eq!(read(&dirs[0].join("files/rules/moai-flow.md")), OLD_FLOW);

    // One layer's token replaces that layer only.
    let (h, exe) = conflict_home();
    let p = preview(&exe, &h.home);
    let agents = token_of(&p, "agents");
    result(&confirm(&exe, &h.home, &digest_of(&p), &[&agents], &[]));
    assert_ne!(read(&agent_file(&h.home, "moai-impl.md")), OLD_IMPL);
    assert_eq!(read(&rules_file(&h.home, "moai.md")), OLD_RULES);
    assert!(backup_dirs(&h.home, "-claude-routing-conflict").is_empty());
}

fn block_go(h: &Home) {
    fs::write(h.home.join(NEWER).join("credentials.yaml"), b"x: 1\n").unwrap();
}

fn has_step(list: &Value, step: &str) -> bool {
    list.as_array()
        .is_some_and(|l| l.iter().any(|b| b["step"] == json!(step)))
}

/// AC-4: a token no plan offered stops the update before any write; a HOME that cannot take a
/// backup offers nothing and names the step; a failed backup writes nothing; a file that changed
/// after the preview is a stale plan.
#[test]
fn ac4_a_wrong_token_a_blocked_backup_and_a_changed_file_write_nothing() {
    // An unknown token, alone or beside a valid one: nothing is written anywhere.
    let (h, exe) = conflict_home();
    let p = preview(&exe, &h.home);
    let valid = token_of(&p, "agents");
    let state = tree(&h.home);
    for tokens in [
        vec!["conflict-replace:agents:claude:0000000000000000".to_string()],
        vec![
            valid.clone(),
            "conflict-replace:routing:claude:ffffffffffffffff".into(),
        ],
    ] {
        let refs: Vec<&str> = tokens.iter().map(String::as_str).collect();
        let v = envelope(&confirm(&exe, &h.home, &digest_of(&p), &refs, &[]));
        assert_eq!(v["ok"], json!(false), "{v}");
        let message = v["error"]["message"].as_str().unwrap();
        assert!(message.contains("nothing written"), "{message}");
        assert_eq!(tree(&h.home), state, "nothing was written");
    }

    // A HOME that cannot take a backup: no offer, the undone step is named, bytes stay.
    let (h, exe) = conflict_home();
    block_go(&h);
    let p = preview(&exe, &h.home);
    for layer in ["agents", "routing"] {
        let host = &p[layer]["hosts"][0];
        assert!(host["conflict_replace"].is_null(), "{layer}: {p}");
        assert!(
            has_step(&host["backup_blocked"], "conflict-replace"),
            "{layer}: {p}"
        );
    }
    // A linked state folder blocks both layers' hosts outright, so there is no offer either.
    let (h, exe) = conflict_home();
    let elsewhere = h.home.parent().unwrap().join("elsewhere");
    fs::rename(h.home.join(NEWER), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, h.home.join(NEWER)).unwrap();
    let p = preview(&exe, &h.home);
    for layer in ["agents", "routing"] {
        assert!(offer(&p, layer).is_null(), "{layer}: {p}");
    }

    // A failed backup copy: the agents file stays, no backup folder is left, the result names it.
    let (h, exe) = conflict_home();
    let p = preview(&exe, &h.home);
    let agents = token_of(&p, "agents");
    let applied = result(&confirm(
        &exe,
        &h.home,
        &digest_of(&p),
        &[&agents],
        &[("MOAI_TEST_FAULT", "conflict_backup_copy")],
    ));
    assert_eq!(read(&agent_file(&h.home, "moai-impl.md")), OLD_IMPL);
    assert!(backup_dirs(&h.home, "-conflict").is_empty());
    assert_eq!(
        applied["agents_result"]["state"],
        json!("error"),
        "{applied}"
    );
    assert!(
        applied["agents_result"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("conflict_backup_copy")),
        "{applied}"
    );

    // A file that changed after the preview: the plan is stale, nothing is written.
    let (h, exe) = conflict_home();
    let p = preview(&exe, &h.home);
    let agents = token_of(&p, "agents");
    put(
        &agent_file(&h.home, "moai-impl.md"),
        "changed after the preview\n",
    );
    let state = tree(&h.home);
    let v = envelope(&confirm(&exe, &h.home, &digest_of(&p), &[&agents], &[]));
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("stale or altered plan")),
        "{v}"
    );
    assert_eq!(tree(&h.home), state, "nothing was written");
}

/// AC-6: the plan digest of the whole update covers the offers, and an update with no conflict in
/// these layers still previews no field of them.
#[test]
fn ac6_the_plan_digest_covers_the_offers() {
    let (h, exe) = conflict_home();
    let before = preview(&exe, &h.home);
    put(&agent_file(&h.home, "moai-impl.md"), "another old copy\n");
    let after = preview(&exe, &h.home);
    assert_ne!(digest_of(&before), digest_of(&after));
    // The old digest with the new token is refused.
    let token = token_of(&after, "agents");
    let v = envelope(&confirm(&exe, &h.home, &digest_of(&before), &[&token], &[]));
    assert_eq!(v["ok"], json!(false), "{v}");
}
