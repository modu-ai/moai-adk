//! Measurement for the install probe (SPEC-20261201-install-probe-home): what the probe hands a
//! found program as its home folder today, and what this build writes there when it is the program.
//! Every folder is below one temporary root; the fixture program writes only inside that root.
#![cfg(unix)]

use moai_cli::state_root::MOAI_DIR;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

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
    for folder in [&home, &project, &bin] {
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

/// A program that logs where its `HOME` points and writes there only when that is inside the root,
/// so it can never write to a folder outside the fixture whatever `HOME` it is given.
fn writer(w: &World, at: &Path) {
    let root = w.root.display();
    let text = format!(
        "#!/bin/sh\ncase \"${{HOME-}}\" in\n  \"\") seen=empty ;;\n  \"{root}\"/*) seen=fixture; : > \
         \"$HOME/written-by-probe\" ;;\n  *) seen=outside ;;\nesac\necho \"$seen\" >> \"{root}/seen\"\n\
         echo 'moai 9.9.9 (rust)'\n"
    );
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, text).unwrap();
    fs::set_permissions(at, fs::Permissions::from_mode(0o755)).unwrap();
}

fn seen(w: &World) -> String {
    fs::read_to_string(w.root.join("seen"))
        .unwrap_or_default()
        .replace('\n', " ")
}

#[test]
fn measure_this_build_below_a_temporary_home() {
    for args in [&["--version"][..], &["statusline", "--help"][..]] {
        let w = world();
        let out = Command::new(env!("CARGO_BIN_EXE_moai"))
            .args(args)
            .env_clear()
            .env("HOME", &w.home)
            .env("PATH", "/usr/bin:/bin")
            .current_dir(&w.project)
            .output()
            .unwrap();
        let first = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        let below = |folder: &Path| fs::read_dir(folder).unwrap().count();
        println!(
            "measure own {args:?}: success={} first={first:?} home_entries={} cwd_entries={}",
            out.status.success(),
            below(&w.home),
            below(&w.project),
        );
    }
}

#[test]
fn measure_the_probe_with_a_home() {
    let w = world();
    writer(&w, &w.bin.join("moai"));
    let state = moai_cli::hooks::moai_state(&w.project, w.bin.to_str().unwrap(), Some(&w.home));
    println!(
        "measure moai_state: state={} seen=[{}] wrote_below_home={}",
        state["state"],
        seen(&w),
        w.home.join("written-by-probe").exists()
    );

    let w = world();
    writer(&w, &w.bin.join("moai"));
    let moai = serde_json::json!({"path": w.bin.join("moai").to_str().unwrap()});
    let reach = moai_cli::status_line::reach(&moai, Some(&w.home));
    println!(
        "measure status_line::reach: reach={reach:?} seen=[{}] wrote_below_home={}",
        seen(&w),
        w.home.join("written-by-probe").exists()
    );

    let w = world();
    writer(&w, &w.home.join(MOAI_DIR).join("path").join("moai-cli"));
    let (shown, found) = moai_cli::go_settings_clean::chosen_launcher(&w.project, &w.home);
    println!(
        "measure chosen_launcher: shown={shown} found={} seen=[{}] wrote_below_home={}",
        found.name(),
        seen(&w),
        w.home.join("written-by-probe").exists()
    );
}

#[test]
fn measure_the_probe_without_a_home() {
    let w = world();
    writer(&w, &w.bin.join("moai"));
    let places = moai_cli::install::CandidatePlaces {
        project_dir: None,
        gobin: None,
    };
    let report = moai_cli::install::inspect(&w.home, w.bin.to_str().unwrap(), &places).unwrap();
    println!(
        "measure inspect: generation={} seen=[{}] wrote_below_home={}",
        report["path_first_moai"]["generation"],
        seen(&w),
        w.home.join("written-by-probe").exists()
    );
}
