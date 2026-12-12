//! SPEC-20261201-install-probe-home: the install probe gives a found program a home of its own.
//! Every folder below is one temporary root. The fixture program logs what it was given (its
//! `HOME`, its working folder, whether its `HOME` was empty, the names of its variables) and writes
//! only inside a folder it knows is a fixture folder, so it can never write to a real home.
#![cfg(unix)]

mod common;

use common::CleanEnv as _;
use moai_cli::state_root::MOAI_DIR;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The script the switch step knows: the preserved copy of the earlier script, read when the test
/// runs (a test runs in the package folder) so that no state folder name is spelled here.
fn known_script() -> Vec<u8> {
    let path = Path::new(MOAI_DIR).join("specs/SPEC-20261119-switch-script-v2/preview/moai.v1");
    fs::read(path).unwrap()
}

/// The variable names a probed program may see: the two the probe sets, and the ones a shell adds.
const ALLOWED_NAMES: [&str; 5] = ["HOME", "PATH", "PWD", "SHLVL", "_"];

struct World {
    _dir: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    project: PathBuf,
    bin: PathBuf,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let (home, project, bin) = (root.join("home"), root.join("project"), root.join("bin"));
    for folder in [&home, &project, &bin, &project.join(MOAI_DIR)] {
        fs::create_dir_all(folder).unwrap();
    }
    World {
        _dir: dir,
        root,
        home,
        project,
        bin,
    }
}

/// The fixture program. It writes below its `HOME` only when that is inside the fixture root or
/// the system temporary folder, and plants a link to `<root>/outside` when `<root>/plant` exists,
/// or waits when `<root>/hang` exists.
const PROGRAM: &str = r#"#!/bin/sh
root='@ROOT@'
here=$(pwd -P)
real=
entries=0
if [ -n "${HOME-}" ]; then
  real=$(cd "$HOME" 2>/dev/null && pwd -P)
  for f in "$HOME"/* "$HOME"/.[!.]* "$HOME"/..?*; do
    if [ -e "$f" ] || [ -L "$f" ]; then entries=$((entries + 1)); fi
  done
fi
names=$(env | cut -d= -f1 | sort | tr '\n' ,)
printf 'home=%s|real=%s|cwd=%s|entries=%s|names=%s\n' "${HOME-}" "$real" "$here" "$entries" "$names" >> "$root/log"
case "${HOME-}" in
  "$root"/*|'@TMP@'/*|'@TMP_REAL@'/*)
    : > "$HOME/written-by-probe"
    if [ -e "$root/plant" ]; then ln -s "$root/outside" "$HOME/link-out"; fi
    ;;
esac
if [ -e "$root/hang" ]; then sleep 30; fi
echo 'moai 9.9.9 (rust)'
"#;

fn program(w: &World, at: &Path) {
    let tmp = std::env::temp_dir();
    let text = PROGRAM
        .replace("@ROOT@", &w.root.display().to_string())
        .replace("@TMP@", &tmp.display().to_string())
        .replace(
            "@TMP_REAL@",
            &fs::canonicalize(&tmp).unwrap().display().to_string(),
        );
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, text).unwrap();
    fs::set_permissions(at, fs::Permissions::from_mode(0o755)).unwrap();
}

/// One run of the fixture program, as it logged itself.
#[derive(Debug)]
struct Seen {
    home: String,
    real: String,
    cwd: String,
    entries: usize,
    names: Vec<String>,
}

fn seen(w: &World) -> Vec<Seen> {
    let text = fs::read_to_string(w.root.join("log")).unwrap_or_default();
    text.lines()
        .map(|line| {
            let field = |key: &str| -> String {
                line.split('|')
                    .find_map(|f| f.strip_prefix(&format!("{key}=")))
                    .unwrap_or_default()
                    .to_string()
            };
            Seen {
                home: field("home"),
                real: field("real"),
                cwd: field("cwd"),
                entries: field("entries").parse().unwrap(),
                names: field("names")
                    .split(',')
                    .filter(|n| !n.is_empty())
                    .map(str::to_string)
                    .collect(),
            }
        })
        .collect()
}

/// Every path below `folder`, relative, without following a link.
fn tree(folder: &Path) -> Vec<String> {
    fn walk(base: &Path, at: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            out.push(path.strip_prefix(base).unwrap().display().to_string());
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                walk(base, &path, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(folder, folder, &mut out);
    out.sort();
    out
}

/// What the program has to have been given, whatever the caller: a `HOME` of its own that was empty
/// when it started and is its working folder, the fixed variables only, and nothing left below the
/// home the caller passed.
fn assert_a_home_of_its_own(label: &str, w: &World, before: &[String]) {
    let runs = seen(w);
    assert!(!runs.is_empty(), "{label}: the program was not run");
    for run in &runs {
        let own = Path::new(&run.home);
        assert!(!run.home.is_empty(), "{label}: HOME was not set: {run:?}");
        assert!(
            own != w.home && !own.starts_with(&w.home),
            "{label}: HOME is the caller's home: {run:?}"
        );
        assert_eq!(run.entries, 0, "{label}: HOME was not empty: {run:?}");
        assert_eq!(run.real, run.cwd, "{label}: cwd is not HOME: {run:?}");
        for name in &run.names {
            assert!(
                ALLOWED_NAMES.contains(&name.as_str()),
                "{label}: unexpected variable {name}: {run:?}"
            );
        }
    }
    assert_eq!(tree(&w.home), before, "{label}: the passed home changed");
}

/// `moai hooks-plan` with a cleared environment, HOME the fixture home and PATH the fixture `bin`;
/// returns the `hook_binary` object.
fn hook_binary(w: &World, extra: &[(&str, &Path)]) -> Value {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_moai"));
    cmd.args([
        "hooks-plan",
        w.project.to_str().unwrap(),
        "--host",
        "claude",
    ])
    .clean_env()
    .env("HOME", &w.home)
    .env("PATH", &w.bin)
    .env("GIT_CONFIG_GLOBAL", "/dev/null")
    .env("GIT_CONFIG_SYSTEM", "/dev/null")
    .current_dir(&w.root)
    .stdin(Stdio::null());
    for (name, value) in extra {
        cmd.env(name, value);
    }
    let out = cmd.output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"]["hook_binary"].clone()
}

#[test]
fn this_build_writes_nothing_below_a_temporary_home() {
    for args in [&["--version"][..], &["statusline", "--help"][..]] {
        let w = world();
        // The working folder is the home itself, as the probe makes it.
        let out = Command::new(env!("CARGO_BIN_EXE_moai"))
            .args(args)
            .clean_env()
            .env("HOME", &w.home)
            .env("PATH", common::git::path_env())
            .current_dir(&w.home)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        assert!(!out.stdout.is_empty(), "{args:?} printed nothing");
        assert_eq!(
            tree(&w.home),
            Vec::<String>::new(),
            "{args:?} wrote below HOME"
        );
    }
}

#[test]
fn a_found_program_gets_a_home_of_its_own_from_every_probe() {
    // The hook install judgement.
    let w = world();
    program(&w, &w.bin.join("moai"));
    let before = tree(&w.home);
    let state = moai_cli::hooks::moai_state(&w.project, w.bin.to_str().unwrap(), Some(&w.home));
    assert_eq!(state["state"], json!("resolved"), "{state}");
    assert_a_home_of_its_own("hook install judgement", &w, &before);

    // The status line judgement.
    let w = world();
    program(&w, &w.bin.join("moai"));
    let before = tree(&w.home);
    let moai = json!({"path": w.bin.join("moai").to_str().unwrap()});
    let _ = moai_cli::status_line::reach(&moai, Some(&w.home));
    assert_a_home_of_its_own("status line judgement", &w, &before);

    // The launcher check of the settings cleanup.
    let w = world();
    program(&w, &w.home.join(MOAI_DIR).join("path").join("moai-cli"));
    let before = tree(&w.home);
    let _ = moai_cli::go_settings_clean::chosen_launcher(&w.project, &w.home);
    assert_a_home_of_its_own("launcher check", &w, &before);

    // The launcher check of the link switch.
    let w = world();
    let state = moai_cli::home_root::path(&w.home);
    let old = state.join("path").join("moai");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fs::write(&old, known_script()).unwrap();
    fs::set_permissions(&old, fs::Permissions::from_mode(0o755)).unwrap();
    let launcher = state.join("versions/a/bin/moai");
    program(&w, &launcher);
    let before = tree(&w.home);
    moai_cli::update::switch::plan_for(&w.home, &launcher).unwrap();
    assert_a_home_of_its_own("link switch", &w, &before);

    // The install listing, which never passed a home at all.
    let w = world();
    program(&w, &w.bin.join("moai"));
    let before = tree(&w.home);
    let places = moai_cli::install::CandidatePlaces {
        project_dir: None,
        gobin: None,
    };
    moai_cli::install::inspect(&w.home, w.bin.to_str().unwrap(), &places).unwrap();
    assert_a_home_of_its_own("install listing", &w, &before);
}

#[test]
fn the_temporary_home_is_removed_after_the_program_ends_or_is_stopped() {
    // The program ends by itself.
    let w = world();
    program(&w, &w.bin.join("moai"));
    let m = hook_binary(&w, &[]);
    assert_eq!(m["state"], json!("resolved"), "{m}");
    let runs = seen(&w);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert!(
        !Path::new(&runs[0].home).exists(),
        "the temporary home is left: {:?}",
        runs[0]
    );

    // The program is stopped at the time limit; its answer stays what it was before.
    let w = world();
    program(&w, &w.bin.join("moai"));
    fs::write(w.root.join("hang"), "").unwrap();
    let m = hook_binary(&w, &[("MOAI_TEST_PROBE_TIMEOUT_MS", Path::new("300"))]);
    assert_eq!(m["state"], json!("wrong_generation"), "{m}");
    assert_eq!(m["generation"], json!("unknown"), "{m}");
    assert_eq!(m["version_line"], json!(null), "{m}");
    let runs = seen(&w);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert!(
        !Path::new(&runs[0].home).exists(),
        "the temporary home is left after the time limit: {:?}",
        runs[0]
    );
}

#[test]
fn a_link_inside_the_temporary_home_is_not_followed_when_it_is_removed() {
    let w = world();
    program(&w, &w.bin.join("moai"));
    fs::create_dir_all(w.root.join("outside")).unwrap();
    fs::write(w.root.join("outside/keep"), "kept").unwrap();
    fs::write(w.root.join("plant"), "").unwrap();
    let m = hook_binary(&w, &[]);
    assert_eq!(m["state"], json!("resolved"), "{m}");
    let runs = seen(&w);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert!(
        !Path::new(&runs[0].home).exists(),
        "the temporary home, with its link, is left: {:?}",
        runs[0]
    );
    assert_eq!(
        fs::read_to_string(w.root.join("outside/keep")).unwrap(),
        "kept",
        "the folder the link points at was emptied"
    );
}

#[test]
fn no_program_starts_when_the_temporary_folder_cannot_be_made() {
    let w = world();
    program(&w, &w.bin.join("moai"));
    let closed = w.root.join("closed");
    fs::create_dir_all(&closed).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o555)).unwrap();
    // A user who may write there anyway (root) cannot make the folder fail: nothing to check.
    let writable = fs::write(closed.join("probe"), "").is_ok();
    let m = hook_binary(&w, &[("TMPDIR", &closed)]);
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    if writable {
        return;
    }
    assert_eq!(m["state"], json!("wrong_generation"), "{m}");
    assert_eq!(m["generation"], json!("unknown"), "{m}");
    assert_eq!(m["version_line"], json!(null), "{m}");
    assert!(seen(&w).is_empty(), "the program was started anyway");
}
