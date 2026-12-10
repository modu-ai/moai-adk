//! #2871 U3b (R5): an install id is a hash of the binary's canonical path, so moving the version
//! folders from `~/.moai-cli` to `~/.moai` changes it while the receipts keep the id they were
//! written under. The committed install journal records old id to new id; the readers
//! (`resolve_host_receipt` for the update baseline, `install-inspect` for self) use it. Without
//! a committed journal nothing changes. Every case runs copies of the built binary inside a
//! temporary HOME; the real HOME is never touched and the move is done by the journal module
//! itself, not by a command of this build (the apply step is a later piece).

#![cfg(unix)]

mod common;
use common::CleanEnv;

use moai_cli::install::{plan_receipt, record_receipt, InstallerOwner};
use moai_cli::move_journal::{never_in_use, MoveEnv, PlannedMove};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread::sleep,
    time::Duration,
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;
const HOSTS: [&str; 1] = ["claude"];
const NOW: &str = "2026-11-14T10:00:00Z";

struct Fixture {
    _tmp: TempDir,
    home: PathBuf,
    v1: PathBuf,
    v2: PathBuf,
}

fn skill_md(body: &str) -> String {
    format!("---\nname: moai\ndescription: fixture package\n---\n# MoAI\n{body}\n")
}

fn write_pkg(dir: &Path, files: &[(&str, String)]) {
    for (rel, body) in files {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
}

fn fixture() -> Fixture {
    let tmp = TempDir::new().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let v1 = root.join("stage-v1");
    let v2 = root.join("stage-v2");
    write_pkg(
        &v1,
        &[
            ("SKILL.md", skill_md("body v1")),
            ("workflows/update.md", "# UPDATE\nv1\n".into()),
        ],
    );
    write_pkg(
        &v2,
        &[
            ("SKILL.md", skill_md("body v2")),
            ("workflows/update.md", "# UPDATE\nv2\n".into()),
        ],
    );
    Fixture {
        _tmp: tmp,
        home,
        v1,
        v2,
    }
}

/// A copy of the built binary at `<state>/versions/<version>/bin/moai-cli`.
fn version_exe(state: &Path, version: &str) -> PathBuf {
    let bin = state.join("versions").join(version).join("bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("moai-cli");
    common::copy_executable(Path::new(EXE), &exe);
    exe
}

fn run(exe: &Path, home: &Path, args: &[&str], stdin: Option<&Value>) -> Output {
    let mut child = Command::new(exe)
        .args(args)
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", home)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    if let Some(v) = stdin {
        let _ = pipe.write_all(v.to_string().as_bytes());
    }
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn ok(out: &Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout).expect("envelope JSON on stdout");
    assert_eq!(
        v["ok"],
        json!(true),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    v["result"].clone()
}

fn plan(exe: &Path, home: &Path, stage: &Path) -> Value {
    ok(&run(
        exe,
        home,
        &[
            "update-plan",
            home.to_str().unwrap(),
            stage.to_str().unwrap(),
        ],
        None,
    ))
}

fn install(exe: &Path, home: &Path, stage: &Path) {
    let p = plan(exe, home, stage);
    let digest = p["plan_digest"].as_str().unwrap().to_string();
    let r = ok(&run(
        exe,
        home,
        &[
            "update-apply",
            home.to_str().unwrap(),
            stage.to_str().unwrap(),
            "--plan-digest",
            &digest,
            "--permission-reference",
            "fixture-approved",
        ],
        Some(&p),
    ));
    for h in HOSTS {
        let o = r["hosts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["host"] == h)
            .unwrap();
        assert_eq!(o["status"], json!("applied"), "{r}");
    }
    // Receipts carry second-resolution timestamps; keep the order of installs observable.
    sleep(Duration::from_millis(1100));
}

fn host<'a>(plan: &'a Value, name: &str) -> &'a Value {
    plan["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["host"] == name)
        .unwrap()
}

/// No receipt was lent: the folder is blocked as unmanaged, or its bytes equal the package and
/// it is adopted (`adopt`, no `receipt_from`) instead of owned.
fn blocked_unmanaged(plan: &Value) {
    for h in HOSTS {
        let hp = host(plan, h);
        if hp.get("adopt").is_some() {
            assert_eq!(hp["preflight"], json!("ok"), "{h}: {plan}");
            assert!(hp.get("receipt_from").is_none(), "{h}: {plan}");
            continue;
        }
        assert_eq!(hp["preflight"], json!("blocked"), "{h}: {plan}");
        let reason = hp["blocked_reason"].as_str().unwrap();
        assert!(
            reason.contains("unmanaged existing package"),
            "{h}: {reason}"
        );
    }
}

fn id_of(exe: &Path) -> String {
    format!(
        "{:x}",
        Sha256::digest(fs::canonicalize(exe).unwrap().to_str().unwrap().as_bytes())
    )
}

/// Moves `versions` and `installations` from `~/.moai-cli` to `~/.moai` the way the install
/// step will (one journal, ids recorded in it), writes the schema-2 marker, and returns the
/// journal path. `names` are the version folders; their ids before and after become the aliases.
fn move_home(home: &Path, names: &[&str]) -> PathBuf {
    let old = home.join(".moai-cli");
    let new = home.join(".moai");
    // The earlier layout is built here on purpose. This build's installs wrote their receipts
    // and its marker into the state folder; an earlier build kept the receipts under the earlier
    // folder and left no such marker, so put the receipts there and drop the marker.
    let state = moai_cli::home_root::path(home);
    let receipts = state.join("installations");
    if receipts.is_dir() {
        fs::rename(&receipts, old.join("installations")).unwrap();
    }
    let marker = state.join(moai_cli::state_root::RUST_MARKER);
    if marker.exists() {
        fs::remove_file(marker).unwrap();
    }
    fs::create_dir_all(&new).unwrap();
    fs::write(
        new.join("moai-cli.json"),
        r#"{"schema_version":2,"generation":"moai-cli"}"#,
    )
    .unwrap();
    let aliases: BTreeMap<String, String> = names
        .iter()
        .map(|n| {
            (
                id_of(&old.join("versions").join(n).join("bin/moai-cli")),
                // Canonical form of the destination path: the folder does not exist there yet,
                // so build it from the canonical home.
                format!(
                    "{:x}",
                    Sha256::digest(
                        new.join("versions")
                            .join(n)
                            .join("bin/moai-cli")
                            .to_str()
                            .unwrap()
                            .as_bytes()
                    )
                ),
            )
        })
        .collect();
    let items = [
        PlannedMove {
            from: old.join("versions"),
            to: new.join("versions"),
        },
        PlannedMove {
            from: old.join("installations"),
            to: new.join("installations"),
        },
    ];
    let dir = old.join("home-install");
    fs::create_dir_all(&dir).unwrap();
    let env = MoveEnv::new(&never_in_use);
    let report = moai_cli::move_journal::apply(
        &dir,
        moai_cli::home_install::KIND,
        &items,
        &aliases,
        NOW,
        &env,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(report.state).unwrap(),
        json!("committed")
    );
    PathBuf::from(report.journal)
}

fn set_state(journal: &Path, state: &str) {
    let mut v: Value = serde_json::from_slice(&fs::read(journal).unwrap()).unwrap();
    v["state"] = json!(state);
    fs::write(journal, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
}

// The folder's own receipt: installed under the old id, planned by the same build after it
// moved. The alias table is empty (SPEC-20261123-home-state-retire, REQ-25): the committed
// journal under the earlier folder lends nothing, so the old id means nothing and the
// unmanaged-package protection blocks, whatever state or kind the journal has.
#[test]
fn a_moved_folder_does_not_inherit_its_own_receipt_through_a_committed_journal() {
    let f = fixture();
    let old = f.home.join(".moai-cli");
    let a = version_exe(&old, "a");
    install(&a, &f.home, &f.v1);
    let a_old = id_of(&a);
    let journal = move_home(&f.home, &["a"]);
    let moved = f.home.join(".moai/versions/a/bin/moai-cli");
    assert!(moved.is_file());

    // A committed journal lends nothing.
    blocked_unmanaged(&plan(&moved, &f.home, &f.v1));

    // Neither does a journal in any other state.
    for state in ["pending", "reverted", "revert_partial"] {
        set_state(&journal, state);
        blocked_unmanaged(&plan(&moved, &f.home, &f.v1));
    }
    set_state(&journal, "committed");
    blocked_unmanaged(&plan(&moved, &f.home, &f.v1));

    // Nor a journal of another kind, nor one of the right kind again.
    let mut v: Value = serde_json::from_slice(&fs::read(&journal).unwrap()).unwrap();
    v["kind"] = json!("something-else");
    fs::write(&journal, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    blocked_unmanaged(&plan(&moved, &f.home, &f.v1));
    v["kind"] = json!(moai_cli::home_install::KIND);
    fs::write(&journal, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    blocked_unmanaged(&plan(&moved, &f.home, &f.v1));

    // An old-id receipt that names another installation is not this folder's, journal or not.
    for h in HOSTS {
        let path = f
            .home
            .join(".moai/installations")
            .join(&a_old)
            .join(format!("hosts/moai/{h}.json"));
        let mut r: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        r["install_id"] = json!("0".repeat(64));
        fs::write(&path, serde_json::to_vec_pretty(&r).unwrap()).unwrap();
    }
    blocked_unmanaged(&plan(&moved, &f.home, &f.v1));
}

// Going back and forth across the move: an earlier folder's receipt, written under its old id,
// is not adopted by the build in another folder (the alias table is empty, REQ-25), however new
// the receipt is.
#[test]
fn an_earlier_moved_folders_receipts_are_not_adopted_by_another_folder() {
    let f = fixture();
    let old = f.home.join(".moai-cli");
    let a = version_exe(&old, "a");
    let b = version_exe(&old, "b");
    install(&a, &f.home, &f.v1);
    install(&b, &f.home, &f.v2);
    move_home(&f.home, &["a", "b"]);
    let a2 = f.home.join(".moai/versions/a/bin/moai-cli");
    let b2 = f.home.join(".moai/versions/b/bin/moai-cli");

    // b's receipt is the newest, written under its old id: a does not read b's state from it.
    let p = plan(&a2, &f.home, &f.v2);
    blocked_unmanaged(&p);
    for h in HOSTS {
        assert!(host(&p, h).get("receipt_from").is_none(), "{h}: {p}");
    }
    // b does not find its own old-id receipt either: nothing is lent.
    let own = plan(&b2, &f.home, &f.v2);
    blocked_unmanaged(&own);
    for h in HOSTS {
        assert!(host(&own, h).get("receipt_from").is_none(), "{h}: {own}");
    }
}

// One folder, two receipts: the old-id one written before the move and a newer one the moved
// build wrote under its new id. Only the new-id one stands for the folder (the alias table is
// empty, REQ-25), so another build reads the newer state and never the old-id receipt.
#[test]
fn of_one_folders_old_and_new_receipts_only_the_new_id_one_stands_for_it() {
    let f = fixture();
    let v3 = f.home.parent().unwrap().join("stage-v3");
    write_pkg(
        &v3,
        &[
            ("SKILL.md", skill_md("body v3")),
            ("workflows/update.md", "# UPDATE\nv3\n".into()),
        ],
    );
    let old = f.home.join(".moai-cli");
    let a = version_exe(&old, "a");
    let b = version_exe(&old, "b");
    install(&a, &f.home, &f.v1);
    install(&b, &f.home, &f.v2);
    let b_old = id_of(&b);
    move_home(&f.home, &["a", "b"]);
    let a2 = f.home.join(".moai/versions/a/bin/moai-cli");
    let b2 = f.home.join(".moai/versions/b/bin/moai-cli");

    // b, now at its new place, has no receipt of its own: its old-id one is not lent, so the
    // package on disk (v2, equal to the stage) is adopted. Then it installs v3 under its new id;
    // its old-id receipt (v2) stays where it is.
    blocked_unmanaged(&plan(&b2, &f.home, &f.v2));
    install(&b2, &f.home, &f.v2);
    install(&b2, &f.home, &v3);
    let p = plan(&a2, &f.home, &v3);
    for h in HOSTS {
        let hp = host(&p, h);
        assert_eq!(hp["preflight"], json!("ok"), "{h}: {p}");
        assert_eq!(
            hp["receipt_from"],
            json!(id_of(&b2)),
            "{h}: new b {} old b {} from {}",
            id_of(&b2),
            b_old,
            hp["receipt_from"]
        );
        assert_ne!(hp["receipt_from"], json!(b_old), "{h}: {p}");
        assert!(
            hp["files"]
                .as_array()
                .unwrap()
                .iter()
                .all(|x| x["action"] == "unchanged"),
            "{h}: {p}"
        );
    }
}

// install-inspect: a receipt recorded for the build before the move is not `self` after it, even
// with a committed journal (the alias table is empty, REQ-25): its path is gone and nothing
// lends the old id to the moved build.
#[test]
fn install_inspect_does_not_know_a_receipt_recorded_before_the_move() {
    let f = fixture();
    let old = f.home.join(".moai-cli");
    let a = version_exe(&old, "a");
    let receipt = plan_receipt(&a, &f.home, InstallerOwner::Unknown).unwrap();
    record_receipt(&f.home, &receipt).unwrap();
    let a_old = id_of(&a);
    let journal = move_home(&f.home, &["a"]);
    let moved = f.home.join(".moai/versions/a/bin/moai-cli");

    let with = ok(&run(&moved, &f.home, &["install-inspect", "--json"], None));
    assert_eq!(with["self"]["state"], json!("unrecorded"), "{with}");
    let listed = with["installations"].as_array().unwrap();
    assert_eq!(listed.len(), 1, "{with}");
    assert_eq!(listed[0]["match_state"], json!("foreign"), "{with}");

    // Whatever the receipt's digest says, the old id still lends nothing.
    let file = f
        .home
        .join(".moai/installations")
        .join(format!("{a_old}.json"));
    let original = fs::read(&file).unwrap();
    let mut r: Value = serde_json::from_slice(&original).unwrap();
    r["binary_sha256"] = json!(format!("sha256:{}", "0".repeat(64)));
    fs::write(&file, serde_json::to_vec_pretty(&r).unwrap()).unwrap();
    let stale = ok(&run(&moved, &f.home, &["install-inspect", "--json"], None));
    assert_eq!(stale["self"]["state"], json!("unrecorded"), "{stale}");
    fs::write(&file, original).unwrap();

    set_state(&journal, "reverted");
    let without = ok(&run(&moved, &f.home, &["install-inspect", "--json"], None));
    assert_eq!(without["self"]["state"], json!("unrecorded"), "{without}");
}

/// Replaces the journal's alias table (the file is the user's own state, so a test may write
/// what a hand edit or a bad build could).
fn set_aliases(journal: &Path, pairs: &[(&str, &str)]) {
    let mut v: Value = serde_json::from_slice(&fs::read(journal).unwrap()).unwrap();
    v["id_aliases"] = Value::Object(
        pairs
            .iter()
            .map(|(a, b)| (a.to_string(), json!(b)))
            .collect(),
    );
    fs::write(journal, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
}

/// A host receipt file of installation `id`, as JSON.
fn host_receipt_file(state: &Path, id: &str, host: &str) -> PathBuf {
    state
        .join("installations")
        .join(id)
        .join(format!("hosts/moai/{host}.json"))
}

// Audit B3, flipped by REQ-25: a journal that names two earlier ids for a folder lends neither.
// The older id sorts first and its receipt is an interrupted (pending) write, the newer one a
// finished copy; neither is read, so the plan neither stops on the pending receipt nor takes
// the newer one as its baseline.
#[test]
fn of_two_earlier_ids_of_this_folder_neither_receipt_is_the_baseline() {
    let f = fixture();
    let old = f.home.join(".moai-cli");
    let a = version_exe(&old, "a");
    install(&a, &f.home, &f.v1);
    let a_old = id_of(&a);
    let journal = move_home(&f.home, &["a"]);
    let moved = f.home.join(".moai/versions/a/bin/moai-cli");
    let a_new = id_of(&moved);

    let x2 = "f".repeat(64);
    assert!(a_old < x2, "the older id must be read first");
    let state = f.home.join(".moai");
    for h in HOSTS {
        let src = host_receipt_file(&state, &a_old, h);
        let finished: Value = serde_json::from_slice(&fs::read(&src).unwrap()).unwrap();
        // The newer receipt, under the second id: a copy of the finished one.
        let mut newer = finished.clone();
        newer["install_id"] = json!(x2);
        let dst = host_receipt_file(&state, &x2, h);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::write(&dst, serde_json::to_vec_pretty(&newer).unwrap()).unwrap();
        // The older one, under the first id: an apply that never finished.
        let mut older = finished;
        older["status"] = json!("pending");
        older["finished_at"] = Value::Null;
        older["started_at"] = json!("2000-01-01T00:00:00Z");
        fs::write(&src, serde_json::to_vec_pretty(&older).unwrap()).unwrap();
    }
    set_aliases(&journal, &[(&a_old, &a_new), (&x2, &a_new)]);
    blocked_unmanaged(&plan(&moved, &f.home, &f.v1));
}
