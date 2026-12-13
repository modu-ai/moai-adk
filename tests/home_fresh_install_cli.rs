//! SPEC-20261213-fresh-home-marker: a HOME that a v4 install made but nothing marked yet (the
//! "unmarked v4 install") may register the card ledger and gets the HOME marker; every other HOME
//! answers as before. Temporary HOME folders only: the real HOME is never read or written.

#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::home_root;
use moai_cli::state_root::{classify_home, home_marker_bytes, NEW_MARKER};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

const VERSION: &str = "4.2650.0";

/// `versions/<VERSION>/bin/moai` under this HOME's state folder.
fn version_bin(home: &TempHome) -> PathBuf {
    home.state_dir()
        .join("versions")
        .join(VERSION)
        .join("bin")
        .join(format!("moai{}", std::env::consts::EXE_SUFFIX))
}

fn write(home: &TempHome, rel: &str, body: &[u8]) {
    let p = home.state_dir().join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

/// A version binary that is only looked at, never run.
fn put_version(home: &TempHome) {
    let bin = version_bin(home);
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    fs::write(bin, "#!/bin/sh\n").unwrap();
}

/// What `install.sh` leaves: the version folder's binary (this build, so it can run `update`)
/// and the command link into it, and no marker.
fn installed_home() -> (TempHome, PathBuf) {
    let home = TempHome::new();
    let bin = version_bin(&home);
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    common::copy_executable(Path::new(common::MOAI_BIN), &bin);
    let link_dir = home.state_dir().join("path");
    fs::create_dir_all(&link_dir).unwrap();
    symlink(&bin, link_dir.join("moai")).unwrap();
    (home, bin)
}

/// What a 3.1.x HOME with no `user-assets.json` looks like after a v4 install beside it.
fn add_3_1_items(home: &TempHome) {
    for rel in ["cache/a.bin", "todo/t.json", "db/moai.db"] {
        write(home, rel, b"x");
    }
}

fn run(home: &TempHome, exe: &Path, args: &[&str]) -> Output {
    home.command_for(exe, args)
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .current_dir(exe.parent().unwrap())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn result(out: &Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// The project whose ledger the HOME would register. It is made once, so that the plan itself is
/// the only thing that runs between two snapshots.
fn project(home: &TempHome) -> PathBuf {
    let path = home.path().join("work").join("demo");
    if path.is_dir() {
        path
    } else {
        home.project("demo")
    }
}

fn ledger_plan(home: &TempHome) -> Value {
    let project = project(home);
    let out = home
        .command(&["ledger-register-plan", project.to_str().unwrap()])
        .output()
        .unwrap();
    result(&out)
}

fn verdict(home: &TempHome) -> &'static str {
    classify_home(home.path()).generation
}

fn marker(home: &TempHome) -> PathBuf {
    home.state_dir().join(NEW_MARKER)
}

/// The message of a `blocked` / `home_not_ready` plan.
fn refusal(home: &TempHome) -> String {
    let p = ledger_plan(home);
    assert_eq!(p["action"], json!("blocked"), "{p}");
    assert_eq!(p["problem"], json!("home_not_ready"), "{p}");
    p["message"].as_str().unwrap().to_string()
}

fn assert_marked(home: &TempHome) {
    assert_eq!(verdict(home), "rust");
    let written: Value = serde_json::from_slice(&fs::read(marker(home)).unwrap()).unwrap();
    assert_eq!(written["schema_version"], json!(1), "{written}");
    assert_eq!(written["generation"], json!("moai"), "{written}");
}

/// AC-2.
#[test]
fn update_confirm_marks_an_unmarked_v4_home() {
    let (home, bin) = installed_home();
    assert_eq!(verdict(&home), "unknown", "the installer writes no marker");
    let plan = ledger_plan(&home);
    assert_eq!(plan["action"], json!("register"), "{plan}");

    let preview = result(&run(&home, &bin, &["update"]));
    assert!(preview.get("home_not_ready").is_none(), "{preview}");
    assert!(!marker(&home).exists(), "a preview writes no marker");
    let digest = preview["plan_digest"].as_str().unwrap();
    result(&run(&home, &bin, &["update", "--confirm", digest]));

    assert_marked(&home);
    let plan = ledger_plan(&home);
    assert_eq!(plan["action"], json!("register"), "{plan}");
}

/// AC-3.
#[test]
fn bundle_add_marks_an_unmarked_v4_home() {
    let home = TempHome::new();
    put_version(&home);
    assert_eq!(verdict(&home), "unknown");
    let out = home
        .command(&["bundle", "add", "backend"])
        .output()
        .unwrap();
    result(&out);
    assert_marked(&home);
}

/// The allowed direction of the name rule: every name this version writes, the four names
/// outside the HOME table (in any case) and Finder's file are no bar. No `path/` folder is
/// needed: `--install-dir` puts the command elsewhere.
#[test]
fn the_names_this_version_writes_are_no_bar() {
    let home = TempHome::new();
    put_version(&home);
    for rel in [
        "Archive/a",
        "build/b",
        "Edit-Diagnostics/c",
        "session-names/d",
        "config/language.yaml",
        "reports/r.md",
        "projects/p/x",
    ] {
        write(&home, rel, b"x");
    }
    write(&home, "bundle-assets.json", b"{}");
    write(&home, ".DS_Store", b"x");
    let plan = ledger_plan(&home);
    assert_eq!(plan["action"], json!("register"), "{plan}");
    assert_eq!(home_root::adopt_new(home.path(), "test"), Ok(true));
    assert_marked(&home);
    assert_eq!(home_root::adopt_new(home.path(), "test"), Ok(false), "once");
}

/// One HOME shape, the verdict it has and the ledger plan's answer for it.
struct Shape {
    label: &'static str,
    setup: fn(&TempHome),
    verdict: &'static str,
    action: &'static str,
    problem: Value,
}

fn shapes() -> Vec<Shape> {
    let unknown = |label: &'static str, setup: fn(&TempHome)| Shape {
        label,
        setup,
        verdict: "unknown",
        action: "blocked",
        problem: json!("home_not_ready"),
    };
    let mut all = vec![
        Shape {
            label: "go",
            setup: |h| {
                h.make_go_generation();
                put_version(h);
            },
            verdict: "go",
            action: "blocked",
            problem: json!("home_not_ready"),
        },
        Shape {
            label: "mixed",
            setup: |h| {
                h.make_mixed_generation();
                put_version(h);
            },
            verdict: "mixed",
            action: "blocked",
            problem: json!("home_not_ready"),
        },
        Shape {
            label: "rust",
            setup: |h| {
                h.make_rust_generation();
                put_version(h);
            },
            verdict: "rust",
            action: "register",
            problem: Value::Null,
        },
        Shape {
            label: "rust-first",
            setup: |h| {
                h.make_go_generation();
                put_version(h);
                write(
                    h,
                    NEW_MARKER,
                    &home_marker_bytes("test", "20261114T120000Z"),
                );
            },
            verdict: "rust-first",
            action: "register",
            problem: Value::Null,
        },
    ];
    all.extend([
        unknown("3.1.x", |h| {
            add_3_1_items(h);
            put_version(h);
        }),
        unknown("no version binary", |h| {
            write(h, "config/language.yaml", b"x");
            write(h, "path/moai", b"x");
            write(h, "versions/4.2650.0/bin/other", b"x");
        }),
        unknown("the version binary is a link", |h| {
            write(h, "path/moai", b"x");
            let bin = version_bin(h);
            fs::create_dir_all(bin.parent().unwrap()).unwrap();
            symlink(h.state_dir().join("path/moai"), bin).unwrap();
        }),
        unknown("the version binary is a folder", |h| {
            fs::create_dir_all(version_bin(h)).unwrap();
        }),
        unknown("the bin folder is a link", |h| {
            write(h, "build/bin/moai", b"x");
            let version = h.state_dir().join("versions").join(VERSION);
            fs::create_dir_all(&version).unwrap();
            symlink(h.state_dir().join("build/bin"), version.join("bin")).unwrap();
        }),
        unknown("the versions folder is a link", |h| {
            write(h, "build/4.2650.0/bin/moai", b"x");
            symlink(h.state_dir().join("build"), h.state_dir().join("versions")).unwrap();
        }),
        unknown("a name the table only reads", |h| {
            put_version(h);
            write(h, ".env.glm", b"x");
        }),
        unknown(".DS_Store that is a folder", |h| {
            put_version(h);
            write(h, ".DS_Store/x", b"x");
        }),
        unknown("a name no one knows", |h| {
            put_version(h);
            write(h, "my notes/n.txt", b"mine");
        }),
    ]);
    // APFS refuses a name that is not UTF-8, so this shape exists on Linux only.
    #[cfg(target_os = "linux")]
    all.push(unknown("a name that cannot be read", |h| {
        use std::os::unix::ffi::OsStrExt as _;
        put_version(h);
        fs::write(h.state_dir().join(std::ffi::OsStr::from_bytes(b"\xff")), "").unwrap();
    }));
    all
}

/// AC-4: the verdict and the registration answer stay, and no marker appears.
#[test]
fn other_homes_keep_their_verdict() {
    for s in shapes() {
        let home = TempHome::new();
        (s.setup)(&home);
        project(&home);
        let before = home.snapshot();
        assert_eq!(verdict(&home), s.verdict, "{}", s.label);
        let plan = ledger_plan(&home);
        assert_eq!(plan["action"], json!(s.action), "{}: {plan}", s.label);
        assert_eq!(plan["problem"], s.problem, "{}: {plan}", s.label);
        assert_eq!(
            home_root::adopt_new(home.path(), "test"),
            Ok(false),
            "{}",
            s.label
        );
        assert_eq!(home.snapshot(), before, "{}: the HOME changed", s.label);
    }
}

/// AC-6 and REQ-6.
#[test]
fn a_3_1_home_names_only_its_foreign_entries() {
    let (home, _) = installed_home();
    add_3_1_items(&home);
    let message = refusal(&home);
    assert!(
        message.contains("holds 3 entries this version does not write: `cache`, `db`, `todo`."),
        "{message}"
    );
    assert!(message.contains("no finished Go retire"), "{message}");
    assert!(message.contains("keep what this version made"), "{message}");
    for absent in [
        "versions",
        "path",
        "moai update",
        "--confirm-home",
        "home-install",
    ] {
        assert!(!message.contains(absent), "{absent}: {message}");
    }
}

/// REQ-5: eight names at most, and a name cannot break the line or the JSON the installers read.
#[test]
fn the_refusal_names_at_most_eight_entries() {
    for (count, rest) in [(8, None), (9, Some("and 1 more")), (10, Some("and 2 more"))] {
        let home = TempHome::new();
        put_version(&home);
        for i in 0..count {
            write(&home, &format!("x{i}"), b"x");
        }
        let message = refusal(&home);
        assert!(
            message.contains(&format!("holds {count} entries")),
            "{message}"
        );
        for i in 0..count {
            assert_eq!(
                message.contains(&format!("`x{i}`")),
                i < 8,
                "{count}: x{i}: {message}"
            );
        }
        match rest {
            Some(rest) => assert!(message.contains(rest), "{message}"),
            None => assert!(!message.contains("more"), "{message}"),
        }
    }
    let home = TempHome::new();
    put_version(&home);
    write(&home, "a\"b\\c\nd`e", b"x");
    let message = refusal(&home);
    assert!(message.contains("`a?b?c?d?e`"), "{message}");
    assert!(
        !message.contains(['"', '\\', '\n']),
        "the installers read this from JSON text: {message:?}"
    );
}

/// AC-8: the preview carries the line only for entries this version does not write, and the
/// plan digest is the same with and without it.
#[test]
fn an_update_preview_carries_the_line_only_for_foreign_entries() {
    let (home, bin) = installed_home();
    let ready = result(&run(&home, &bin, &["update"]));
    assert!(ready.get("home_not_ready").is_none(), "{ready}");

    add_3_1_items(&home);
    let blocked = result(&run(&home, &bin, &["update"]));
    assert_eq!(
        blocked["home_not_ready"],
        json!(refusal(&home)),
        "{blocked}"
    );
    assert_eq!(blocked["plan_digest"], ready["plan_digest"]);

    // A marked HOME is not refused, so the same entries say nothing there.
    write(
        &home,
        NEW_MARKER,
        br#"{"schema_version":1,"generation":"moai"}"#,
    );
    let marked = result(&run(&home, &bin, &["update"]));
    assert!(marked.get("home_not_ready").is_none(), "{marked}");
}
