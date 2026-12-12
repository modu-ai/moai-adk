//! SPEC-20261118-home-install-go-retire (card C-50), after the mover commands were removed
//! (SPEC-20261123-home-state-retire, REQ-24): the refusal of an unknown `~/.moai` without a
//! finished Go retire on record, now seen through `ledger-register-plan` and
//! `ledger-register-apply`, which call `registration_blocked`. Temporary HOME folders only: the
//! real HOME is never read or written, every case passes `--home <tempdir>`, secrets are
//! synthetic placeholders.
#![cfg(unix)]

mod common;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;
const RETIRE_NOW: &str = "2026-11-14T12:00:00Z";
const RETIRE_STAMP: &str = "20261114T120000Z";
/// One setup step of a refusal case, and one row of a tree listing.
type Setup = Box<dyn Fn(&Fx)>;
type Row = (String, String, Vec<u8>);
const PERM: &str = "user approved in the fixture";

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

/// A temporary HOME and a temporary git project that carries a project profile (the ledger
/// registration reads its project id).
struct Fx {
    _home: tempfile::TempDir,
    home: PathBuf,
    _project: tempfile::TempDir,
    project: PathBuf,
}

/// This generation's items in `~/.moai-cli`: the vault, a version with its binary, the `path`
/// stub linking into it, and an item that is not in the name table.
fn write_rust_items(home: &Path) {
    for (rel, body) in [
        (".moai-cli/config/launcher.yaml", "a: 1\n"),
        (".moai-cli/state/last-model.txt", "m\n"),
        (
            ".moai-cli/vault/.master.key",
            "PLACEHOLDER-KEY-0123456789-ABCDE",
        ),
        (".moai-cli/vault/anthropic", "PLACEHOLDER-SECRET"),
        (".moai-cli/versions/1.0.0/bin/moai-cli", "bin-1"),
        (".moai-cli/path/moai", "#!/bin/sh\n"),
        (".moai-cli/mystery/m.txt", "x"),
    ] {
        write(home, rel, body);
    }
    // The key store refuses a vault other users can read.
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(
        home.join(".moai-cli/vault"),
        fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    for n in [".master.key", "anthropic"] {
        let k = home.join(".moai-cli/vault").join(n);
        fs::set_permissions(k, fs::Permissions::from_mode(0o600)).unwrap();
    }
    symlink(
        home.join(".moai-cli/versions/1.0.0/bin/moai-cli"),
        home.join(".moai-cli/path/moai-cli"),
    )
    .unwrap();
}

fn fx(go_state: bool) -> Fx {
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    write_rust_items(&home);
    if go_state {
        // Items the retire takes, and items it keeps (user data, unknown owner, unknown name).
        write(&home, ".moai/state/active-sessions.json", "[]");
        write(&home, ".moai/user-assets.json", "{}");
        write(&home, ".moai/cache/a.bin", "x");
        write(&home, ".moai/specs/SPEC-1/spec.md", "# user spec\n");
        write(&home, ".moai/reports/r.md", "# report\n");
        write(&home, ".moai/my notes/n.txt", "kept\n");
    } else {
        // An `~/.moai` the table does not know: unknown, with no Go marker.
        write(&home, ".moai/my notes/n.txt", "mine\n");
        write(&home, ".moai/reports/r.md", "# report\n");
    }
    let pdir = tempfile::tempdir().unwrap();
    let project = fs::canonicalize(pdir.path()).unwrap();
    common::git::git_ok(&project, &["init", "-q"]);
    write(
        &project,
        ".moai-cli/project.yaml",
        "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
    );
    Fx {
        _home: dir,
        home,
        _project: pdir,
        project,
    }
}

fn call(args: &[&str]) -> Value {
    let out = Command::new(BIN)
        .args(args)
        .env_remove("MOAI_HOME")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .envs([crate::common::process_table()])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}

fn result(v: Value) -> Value {
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// The Go retire of the fixture: preview, apply, and the answer.
fn retire(f: &Fx) {
    let h = f.home.to_str().unwrap();
    let p = result(call(&[
        "home-retire-plan",
        "--home",
        h,
        "--now",
        RETIRE_NOW,
    ]));
    assert_eq!(p["action"], json!("retire"), "{p}");
    let a = call(&[
        "home-retire-apply",
        "--home",
        h,
        "--now",
        RETIRE_NOW,
        "--plan-digest",
        p["plan_digest"].as_str().unwrap(),
        "--permission-reference",
        PERM,
    ]);
    let r = result(a);
    assert_eq!(r["journal_state"], json!("committed"), "{r}");
}

fn ledger_plan(f: &Fx) -> Value {
    result(call(&[
        "ledger-register-plan",
        f.project.to_str().unwrap(),
        "--home",
        f.home.to_str().unwrap(),
    ]))
}

/// The refusal `registration_blocked` gives: the action, the problem and a message that names no
/// removed command and the real way out (the other entries leave `~/.moai`). `moai update` and
/// its `--confirm-home` step are no way out: that step is not shown for an `unknown` HOME.
fn assert_blocked(label: &str, p: &Value) {
    assert_eq!(p["action"], json!("blocked"), "{label}: {p}");
    assert_eq!(p["problem"], json!("home_not_ready"), "{label}: {p}");
    let message = p["message"]
        .as_str()
        .unwrap_or_else(|| panic!("{label}: {p}"));
    assert!(
        message.contains("no finished Go retire"),
        "{label}: {message}"
    );
    assert!(
        message.contains("move the other entries out of ~/.moai (keep `projects`)")
            && message.contains("run the command again"),
        "{label}: the message names no way out: {message}"
    );
    assert!(
        message.contains("`git worktree move`") && message.contains("never by hand"),
        "{label}: the refusal lets a git worktree be moved by hand: {message}"
    );
    assert!(
        !message.contains("--confirm-home") && !message.contains("moai update"),
        "{label}: the message names a way out that does not clear the refusal: {message}"
    );
    assert!(
        !message.contains("home-install"),
        "{label}: the message names a removed command: {message}"
    );
}

/// Every entry under `root`: relative path, kind and, for a file, its bytes; links by target.
fn tree(root: &Path) -> Vec<Row> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<Row>) {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        for n in names {
            let p = dir.join(&n);
            let r = format!("{rel}/{}", n.to_string_lossy());
            let m = fs::symlink_metadata(&p).unwrap();
            if m.file_type().is_symlink() {
                let t = fs::read_link(&p).unwrap();
                out.push((r, "link".into(), t.to_string_lossy().as_bytes().to_vec()));
            } else if m.is_dir() {
                out.push((r.clone(), "dir".into(), Vec::new()));
                walk(&p, &r, out);
            } else {
                out.push((r, "file".into(), fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, "", &mut out);
    out
}

fn generation(f: &Fx) -> &'static str {
    moai_cli::state_root::classify_home(&f.home).generation
}

#[test]
fn an_unknown_home_without_a_retire_record_is_still_refused() {
    let manifest = |kind: &str, home: &str| {
        json!({"schema_version": 1, "kind": kind, "stamp": RETIRE_STAMP, "home": home, "items": [], "kept": []})
            .to_string()
    };
    let cases: Vec<(&str, Setup)> = vec![
        ("no record", Box::new(|_f: &Fx| {})),
        (
            "another home",
            Box::new(move |f: &Fx| {
                write(
                    &f.home,
                    &format!(".moai-go-retired/retire-manifest-{RETIRE_STAMP}.json"),
                    &manifest("go-retire", "/somewhere/else"),
                );
            }),
        ),
        (
            "another kind",
            Box::new(move |f: &Fx| {
                write(
                    &f.home,
                    &format!(".moai-go-retired/retire-manifest-{RETIRE_STAMP}.json"),
                    &manifest("home-install", f.home.to_str().unwrap()),
                );
            }),
        ),
        (
            "a link",
            Box::new(move |f: &Fx| {
                let real = f.home.join("elsewhere.json");
                fs::write(&real, manifest("go-retire", f.home.to_str().unwrap())).unwrap();
                fs::create_dir_all(f.home.join(".moai-go-retired")).unwrap();
                symlink(
                    &real,
                    f.home.join(format!(
                        ".moai-go-retired/retire-manifest-{RETIRE_STAMP}.json"
                    )),
                )
                .unwrap();
            }),
        ),
        (
            "not a manifest",
            Box::new(|f: &Fx| {
                write(
                    &f.home,
                    &format!(".moai-go-retired/retire-manifest-{RETIRE_STAMP}.json"),
                    "this is not json",
                );
            }),
        ),
    ];
    for (label, setup) in cases {
        let f = fx(false);
        setup(&f);
        assert_eq!(generation(&f), "unknown", "{label}");
        let before = tree(&f.home);
        let p = ledger_plan(&f);
        assert_blocked(label, &p);
        assert_eq!(tree(&f.home), before, "{label}: the preview wrote");
    }
}

/// The journal of the retire the fixture ran.
fn retire_journal(f: &Fx) -> PathBuf {
    let root = f.home.join(".moai-go-retired");
    fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("move-journal-"))
        })
        .unwrap_or_else(|| panic!("no retire journal in {}", root.display()))
}

#[test]
fn a_retire_that_did_not_finish_does_not_unlock_the_install() {
    // Codex review P2 on #3199: the manifest is written before the first rename, so it is not
    // the proof; the journal beside it must be committed with every item moved.
    // The finished retire itself unlocks the registration, so a block below is the edit's doing.
    let done = fx(true);
    retire(&done);
    assert_eq!(generation(&done), "unknown");
    let ready = ledger_plan(&done);
    assert_eq!(ready["action"], json!("register"), "{ready}");
    for (label, edit) in [
        (
            "pending",
            ("\"state\": \"committed\"", "\"state\": \"pending\""),
        ),
        (
            "reverted",
            ("\"state\": \"committed\"", "\"state\": \"reverted\""),
        ),
        (
            "an item not moved",
            ("\"status\": \"moved\"", "\"status\": \"skipped\""),
        ),
    ] {
        let f = fx(true);
        retire(&f);
        let journal = retire_journal(&f);
        let text = fs::read_to_string(&journal).unwrap();
        assert!(text.contains(edit.0), "{label}: {text}");
        fs::write(&journal, text.replacen(edit.0, edit.1, 1)).unwrap();
        assert_eq!(generation(&f), "unknown", "{label}");
        assert_blocked(label, &ledger_plan(&f));
    }
    // And with the journal gone.
    let f = fx(true);
    retire(&f);
    fs::remove_file(retire_journal(&f)).unwrap();
    assert_blocked("the journal gone", &ledger_plan(&f));
}

fn ledger_apply(f: &Fx, digest: &str) -> Value {
    call(&[
        "ledger-register-apply",
        f.project.to_str().unwrap(),
        "--home",
        f.home.to_str().unwrap(),
        "--plan-digest",
        digest,
        "--permission-reference",
        PERM,
    ])
}

#[test]
fn moving_the_other_entries_aside_clears_the_refusal() {
    // The way out the refusal names: every entry but `projects` leaves `~/.moai`, and nothing is
    // deleted. The verdict stays `unknown`, so the move alone is what clears the refusal.
    let f = fx(false);
    write(&f.home, ".moai/projects/other/note.txt", "x\n");
    let blocked = ledger_plan(&f);
    assert_eq!(blocked["action"], json!("blocked"), "{blocked}");
    let aside = f.home.join("aside");
    fs::create_dir(&aside).unwrap();
    let others: Vec<_> = fs::read_dir(f.home.join(".moai"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|n| n != "projects")
        .collect();
    assert!(!others.is_empty(), "the fixture holds nothing to move");
    for n in others {
        fs::rename(f.home.join(".moai").join(&n), aside.join(&n)).unwrap();
    }
    assert_eq!(generation(&f), "unknown");
    let ready = ledger_plan(&f);
    assert_eq!(ready["action"], json!("register"), "{ready}");
}

#[test]
fn a_blocked_registration_digest_cannot_authorize_after_the_home_turns_ready() {
    // Codex review P2 on #3199: the blocked preview advertises no writes, so its digest must
    // not stay valid for the registration once the unknown entries are gone.
    let f = fx(false);
    let l = ledger_plan(&f);
    assert_eq!(l["action"], json!("blocked"), "{l}");
    let digest = l["plan_digest"].as_str().unwrap().to_string();
    fs::remove_dir_all(f.home.join(".moai/my notes")).unwrap();
    fs::remove_dir_all(f.home.join(".moai/reports")).unwrap();
    let a = ledger_apply(&f, &digest);
    assert_eq!(a["ok"], json!(false), "{a}");
    assert!(
        a["error"]["message"].as_str().unwrap().contains("stale"),
        "{a}"
    );
    assert!(!f.home.join(".moai/projects").exists(), "a ledger was made");
}

#[test]
fn the_registration_apply_refuses_a_blocked_home_and_writes_nothing() {
    // Audit N2 (M1) on #3199: the apply itself refuses, not only the stale digest. The digest
    // below is the library's own, taken while the HOME was ready.
    let f = fx(false);
    fs::remove_dir_all(f.home.join(".moai/my notes")).unwrap();
    fs::remove_dir_all(f.home.join(".moai/reports")).unwrap();
    let ready = ledger_plan(&f);
    assert_eq!(ready["action"], json!("register"), "{ready}");
    write(&f.home, ".moai/my notes/n.txt", "mine\n");
    let before = tree(&f.home);
    let a = ledger_apply(&f, ready["plan_digest"].as_str().unwrap());
    assert_eq!(a["ok"], json!(false), "{a}");
    let message = a["error"]["message"].as_str().unwrap();
    assert!(message.contains("no finished Go retire"), "{message}");
    assert_eq!(tree(&f.home), before);
}

#[test]
fn an_existing_ledger_keeps_its_idempotent_registration() {
    // Codex review P2 on #3199: the new readiness guard applies only where the registration
    // would create the ledger.
    let f = fx(false);
    fs::remove_dir_all(f.home.join(".moai/my notes")).unwrap();
    fs::remove_dir_all(f.home.join(".moai/reports")).unwrap();
    // A HOME that holds only a ledger folder of another project is still ready (audit N2, M10).
    write(&f.home, ".moai/projects/other/note.txt", "x\n");
    assert_eq!(generation(&f), "unknown");
    assert_eq!(ledger_plan(&f)["action"], json!("register"));
    let first = ledger_plan(&f);
    assert_eq!(first["action"], json!("register"), "{first}");
    let a = result(ledger_apply(&f, first["plan_digest"].as_str().unwrap()));
    assert!(a.is_object(), "{a}");
    // A HOME that holds only the ledger's own folder is the ledger's doing: still ready.
    assert_eq!(generation(&f), "unknown");
    assert_eq!(ledger_plan(&f)["action"], json!("none"));
    // Another entry appears without a generation marker or a retire record.
    write(&f.home, ".moai/logs/x.log", "x\n");
    assert_eq!(generation(&f), "unknown");
    let again = ledger_plan(&f);
    assert_eq!(again["action"], json!("none"), "{again}");
    let b = result(ledger_apply(&f, again["plan_digest"].as_str().unwrap()));
    assert_eq!(b["state"], json!("unchanged"), "{b}");
}

#[test]
fn a_manifest_that_names_its_home_as_a_relative_path_is_not_evidence() {
    // Audit N4 on #3199: `"home": "."` would match whatever folder the command runs in.
    let f = fx(true);
    retire(&f);
    let root = f.home.join(".moai-go-retired");
    let manifest = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("retire-manifest-"))
        })
        .unwrap();
    let mut v: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    v["home"] = json!(".");
    fs::write(&manifest, serde_json::to_vec(&v).unwrap()).unwrap();
    let out = Command::new(BIN)
        .args([
            "ledger-register-plan",
            f.project.to_str().unwrap(),
            "--home",
            f.home.to_str().unwrap(),
        ])
        .current_dir(&f.home)
        .env_remove("MOAI_HOME")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .envs([crate::common::process_table()])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let p = result(serde_json::from_slice(&out.stdout).unwrap());
    assert_blocked("a relative home in the manifest", &p);
}
