//! SPEC-20261121-path-root-moai-default slice 2: the sites that spelled the earlier `.moai-cli`
//! folder directly follow the resolvers. The Go settings clean-up writes, shows and probes the
//! Rust launcher under the folder the HOME resolves to (REQ-11, REQ-12), and project detection
//! skips `.moai` as it skips `.moai-cli` (REQ-13). Every case uses temporary folders only.
//! The scan at the end reads every source file, so every source change runs this file.

// check-affected: every-source-change
#![cfg(unix)]

mod common;
use common::CleanEnv;

use moai_cli::go_settings_clean::{
    chosen_launcher, launcher_shown, launcher_state, rust_status_line, LauncherState,
};
use moai_cli::project_detect::detect;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

/// A launcher that runs but is not the Rust build: found, so never `missing`.
fn put_launcher(home: &Path, folder: &str) {
    let path = home.join(folder).join("path/moai-cli");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "#!/bin/sh\necho other\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A HOME that resolves to `.moai`: adopted the way a first launch adopts an empty HOME.
fn new_home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    assert!(moai_cli::home_root::adopt_new(home.path(), "test").unwrap());
    assert_eq!(moai_cli::home_root::dir(home.path()), ".moai");
    home
}

/// A HOME that still has the earlier folder and nothing else; it resolves to the new one
/// (SPEC-20261123-home-state-retire REQ-16).
fn earlier_home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir(home.path().join(".moai-cli")).unwrap();
    assert_eq!(
        moai_cli::home_root::dir(home.path()),
        moai_cli::state_root::MOAI_DIR
    );
    home
}

#[test]
fn launcher_status_line_and_shown_path_name_the_folder_the_home_resolves_to() {
    let empty = tempfile::tempdir().unwrap();
    let cases = [
        (new_home(), "$HOME/.moai/path/moai"),
        (earlier_home(), "$HOME/.moai/path/moai"),
        // A HOME with no state at all resolves to `.moai` too (the first launch adopts it).
        (empty, "$HOME/.moai/path/moai"),
    ];
    for (home, shown) in cases {
        assert_eq!(launcher_shown(home.path()), shown);
        assert_eq!(
            rust_status_line(shown)["command"],
            format!("\"{shown}\" statusline"),
            "{shown}"
        );
        assert_eq!(rust_status_line(shown)["type"], "command");
    }
}

/// A HOME whose only launcher is the earlier `path/moai-cli` still gets that name written,
/// under the folder it resolves to (SPEC-20261121-path-root-moai-default AC-6).
#[test]
fn launcher_earlier_name_is_the_one_chosen_where_it_alone_answers() {
    let project = tempfile::tempdir().unwrap();
    let folder = moai_cli::state_root::MOAI_DIR;
    for home in [new_home(), earlier_home()] {
        let shown = format!("$HOME/{folder}/path/moai-cli");
        let path = home.path().join(folder).join("path/moai-cli");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let body = format!(
            "#!/bin/sh\necho '{}'\n",
            moai_cli::status_line::RUST_HELP_LINE
        );
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            chosen_launcher(project.path(), home.path()),
            (shown, LauncherState::Rust)
        );
    }
}

#[test]
fn launcher_is_looked_for_under_the_folder_the_home_resolves_to() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();

    for home in [new_home(), earlier_home()] {
        put_launcher(home.path(), ".moai-cli");
        assert_eq!(launcher_state(root, home.path()), LauncherState::Missing);
        put_launcher(home.path(), ".moai");
        assert_ne!(launcher_state(root, home.path()), LauncherState::Missing);
    }
}

// ---- SPEC-20261121-project-state-move REQ-10: no new direct spelling of the earlier folder ----

/// The earlier state folder's name and its constant, as product code spells them.
const SPELLINGS: [&str; 2] = ["PROJECT_STATE_DIR", ".moai-cli"];

/// The product source files that spell the earlier folder today, with how many lines each. A
/// file may spell it less often and still pass; a file that is not here, or spells it more
/// often, fails the scan. A spelling that is deliberate (a read of the earlier folder, the
/// resolver, the move) is added here by a card whose scope names this file.
const BASELINE: [(&str, usize); 18] = [
    ("agents.rs", 5),
    ("apply.rs", 1),
    ("bin_names.rs", 1),
    ("check_tree.rs", 1),
    ("forge/report.rs", 1),
    ("go_settings_clean.rs", 1),
    ("go_state.rs", 1),
    ("help.rs", 10),
    ("hook_guards.rs", 4),
    ("home_state_retire.rs", 1),
    ("lib.rs", 15),
    ("main.rs", 1),
    ("ops/star_ask.rs", 1),
    ("project_detect.rs", 3),
    ("project_update.rs", 3),
    ("smoke.rs", 1),
    ("state_root.rs", 6),
    ("update.rs", 1),
];

/// Lines of product code that spell the earlier folder: everything before the first tests
/// module, comment lines skipped.
fn product_spellings(text: &str) -> usize {
    let mut n = 0;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("mod tests")
            || t.starts_with("pub mod tests")
            || t.starts_with("mod test ")
        {
            break;
        }
        if t.starts_with("//") {
            continue;
        }
        if SPELLINGS.iter().any(|s| line.contains(s)) {
            n += 1;
        }
    }
    n
}

/// The files (name relative to `src/`, with `/`) that spell the earlier folder more often than
/// the baseline allows, with the count found.
fn over_baseline(files: &[(String, String)]) -> Vec<(String, usize)> {
    let mut over = Vec::new();
    for (name, text) in files {
        let found = product_spellings(text);
        let allowed = BASELINE
            .iter()
            .find(|(f, _)| f == name)
            .map_or(0, |(_, n)| *n);
        if found > allowed {
            over.push((name.clone(), found));
        }
    }
    over
}

fn rust_files(dir: &Path, base: &Path, out: &mut Vec<(String, String)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rust_files(&p, base, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            let name = p
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push((name, fs::read_to_string(&p).unwrap()));
        }
    }
}

#[test]
fn the_repository_spells_the_earlier_folder_only_where_the_baseline_lists() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &src, &mut files);
    assert!(
        files.len() > 50,
        "the scan found only {} files",
        files.len()
    );
    assert_eq!(over_baseline(&files), Vec::<(String, usize)>::new());
}

#[test]
fn a_new_spelling_outside_the_baseline_fails_the_scan_and_a_lower_count_passes() {
    let base = |name: &str, text: &str| (name.to_string(), text.to_string());
    // A file the baseline does not list.
    let added = [base("new_module.rs", "let d = \".moai-cli\";\n")];
    assert_eq!(over_baseline(&added), [("new_module.rs".to_string(), 1)]);
    // The constant counts too, and a spelling after the tests module or in a comment does not.
    let constant = [base("another.rs", "let d = PROJECT_STATE_DIR;\n")];
    assert_eq!(over_baseline(&constant).len(), 1);
    let quiet = [base(
        "another.rs",
        "// the .moai-cli folder\nfn f() {}\nmod tests {\n    const D: &str = \".moai-cli\";\n}\n",
    )];
    assert!(over_baseline(&quiet).is_empty());
    // A listed file over its count fails; at or under passes.
    let at = "let a = \".moai-cli\";\n".repeat(6);
    assert!(over_baseline(&[base("state_root.rs", &at)]).is_empty());
    let over = "let a = \".moai-cli\";\n".repeat(7);
    assert_eq!(
        over_baseline(&[base("state_root.rs", &over)]),
        [("state_root.rs".to_string(), 7)]
    );
    assert!(over_baseline(&[base("state_root.rs", "fn quiet() {}\n")]).is_empty());
}

#[test]
fn detect_skips_the_state_folder_of_either_name() {
    for folder in [".moai", ".moai-cli"] {
        let project = tempfile::tempdir().unwrap();
        let dir = project.path().join(folder).join("tools");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("helper.py"), "print(1)\n").unwrap();
        fs::write(dir.join("package.json"), "{}\n").unwrap();
        let d = detect(project.path()).unwrap();
        assert!(d.languages.is_empty(), "{folder}: {:?}", d.languages);
        assert!(d.manifests.is_empty(), "{folder}: {:?}", d.manifests);
        assert_eq!(d.project_kind, "new", "{folder}");

        // The same file beside the state folder counts.
        fs::write(project.path().join("helper.py"), "print(1)\n").unwrap();
        let d = detect(project.path()).unwrap();
        assert_eq!(d.languages, ["python"], "{folder}");
    }
}

// --- SPEC-20261205-plain-state-dir: the first command moves the earlier folder ---------------

/// A project whose state folder is the earlier `.moai-cli`, holding a project.yaml and a state
/// entry — the data a first command must carry into `.moai` (REQ-5).
fn earlier_project() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    fs::create_dir_all(repo.join(".moai-cli/cards")).unwrap();
    fs::write(
        repo.join(".moai-cli/project.yaml"),
        "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
    )
    .unwrap();
    fs::write(repo.join(".moai-cli/cards/one.md"), "# c1\n").unwrap();
    fs::write(repo.join("a.txt"), "a\n").unwrap();
    let init = common::git::git_raw(&repo, &["init", "-q", "-b", "main"]);
    assert!(init.success, "git init");
    (dir, repo)
}

fn run_card_add(repo: &Path) -> std::process::Output {
    let home = repo.parent().unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    moai_cli::ledger::register(&home, "demo").unwrap();
    std::process::Command::new(env!("CARGO_BIN_EXE_moai"))
        .current_dir(repo)
        .env("HOME", home)
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .args(["card", "add", "--title", "first", "--project", "."])
        .output()
        .expect("run moai card add")
}

/// REQ-5: the first command that resolves the project state moves the earlier folder's entries
/// into `.moai` and goes on under the new name.
#[test]
fn the_first_command_moves_the_earlier_folder_into_moai() {
    let (_dir, repo) = earlier_project();
    let out = run_card_add(&repo);
    assert!(
        out.status.success(),
        "the first command goes on: {} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let moved = fs::read_to_string(repo.join(".moai/project.yaml")).expect("moved project.yaml");
    assert!(moved.contains("\"project_id\":\"demo\""), "{moved}");
    assert!(repo.join(".moai/cards/one.md").exists(), "the cards moved");
}

/// REQ-6: an entry that exists on both sides stops the move before anything is overwritten, the
/// already-moved entries go back, and the answer names both folders and the way to go on.
#[test]
fn a_name_on_both_sides_stops_the_move_and_restores_the_earlier_folder() {
    let (_dir, repo) = earlier_project();
    fs::create_dir_all(repo.join(".moai/cards")).unwrap();
    fs::write(repo.join(".moai/cards/one.md"), "# mine, kept\n").unwrap();
    let out = run_card_add(&repo);
    assert!(
        !out.status.success(),
        "the move stops instead of overwriting: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let message = format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        message.contains(".moai"),
        "the answer names the new folder: {message}"
    );
    assert!(
        message.contains(".moai-cli"),
        "the answer names the earlier folder: {message}"
    );
    assert!(
        message.contains("run the same command again"),
        "the answer says how to go on: {message}"
    );
    assert_eq!(
        fs::read_to_string(repo.join(".moai-cli/project.yaml")).expect("restored"),
        "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
        "the earlier folder holds the original state again"
    );
    assert_eq!(
        fs::read_to_string(repo.join(".moai/cards/one.md")).expect("kept"),
        "# mine, kept\n",
        "the file on the new side is never overwritten"
    );
    assert!(
        !repo.join(".moai/project.yaml").exists(),
        "the moved-back entry left the new folder"
    );
}

/// REQ-7: after every entry moved and read back equal, the emptied earlier folder is removed once.
#[test]
fn the_emptied_earlier_folder_is_removed_once_after_the_move() {
    let (_dir, repo) = earlier_project();
    let out = run_card_add(&repo);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !repo.join(".moai-cli").exists(),
        "the emptied earlier folder is removed after the move proved"
    );
    assert!(
        repo.join(".moai/cards/one.md").exists(),
        "the data lives in .moai"
    );
}

/// Both state files the earlier folder started with are where they were.
fn assert_earlier_untouched(repo: &Path) {
    assert_eq!(
        fs::read_to_string(repo.join(".moai-cli/project.yaml")).expect("project.yaml stays"),
        "{\"schema_version\":2,\"project_id\":\"demo\"}\n"
    );
    assert_eq!(
        fs::read_to_string(repo.join(".moai-cli/cards/one.md")).expect("card stays"),
        "# c1\n"
    );
}

/// A `.moai` that is the Go generation's is never written: nothing moves, and the command goes on
/// with the earlier folder the resolver already reads.
#[test]
fn a_go_owned_moai_is_never_written() {
    let (_dir, repo) = earlier_project();
    fs::create_dir_all(repo.join(".moai")).unwrap();
    fs::write(repo.join(".moai/manifest.json"), "{}\n").unwrap();
    moai_cli::ensure_project_state(&repo).expect("a Go folder is left alone, not an error");
    assert_earlier_untouched(&repo);
    let names: Vec<_> = fs::read_dir(repo.join(".moai"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["manifest.json"], "nothing entered the Go folder");
}

/// A linked `.moai` is never followed: the folder it points at stays empty.
#[test]
fn a_linked_moai_is_never_followed() {
    let (dir, repo) = earlier_project();
    let outside = dir.path().join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, repo.join(".moai")).unwrap();
    moai_cli::ensure_project_state(&repo).expect("a link is left alone, not an error");
    assert_earlier_untouched(&repo);
    assert_eq!(
        fs::read_dir(&outside).unwrap().count(),
        0,
        "nothing left the project"
    );
}

/// An earlier folder that holds Go marker shapes would turn `.moai` into a Go folder: it stays.
#[test]
fn an_earlier_folder_with_go_markers_stays() {
    let (_dir, repo) = earlier_project();
    fs::create_dir_all(repo.join(".moai-cli/config")).unwrap();
    fs::write(repo.join(".moai-cli/config/config.yaml"), "a: 1\n").unwrap();
    moai_cli::ensure_project_state(&repo).expect("left alone, not an error");
    assert_earlier_untouched(&repo);
    assert!(!repo.join(".moai").exists(), "nothing was made");
}

/// REQ-6: a link where the new side should hold a folder is a clash, not a way in.
#[test]
fn a_link_inside_moai_stops_the_move() {
    let (dir, repo) = earlier_project();
    let outside = dir.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::create_dir(repo.join(".moai")).unwrap();
    std::os::unix::fs::symlink(&outside, repo.join(".moai/cards")).unwrap();
    let error = moai_cli::ensure_project_state(&repo).expect_err("the link stops the move");
    assert!(error.contains(".moai-cli"), "{error}");
    assert_earlier_untouched(&repo);
    assert!(!repo.join(".moai/project.yaml").exists(), "moved back");
    assert_eq!(
        fs::read_dir(&outside).unwrap().count(),
        0,
        "nothing left the project"
    );
}

/// REQ-6: any failed step, reading a folder included, puts the moved entries back.
#[test]
fn an_unreadable_folder_midway_moves_everything_back() {
    let (_dir, repo) = earlier_project();
    let locked = repo.join(".moai-cli/locked");
    fs::create_dir(&locked).unwrap();
    fs::create_dir_all(repo.join(".moai/locked")).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let result = moai_cli::ensure_project_state(&repo);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let error = result.expect_err("the unreadable folder stops the move");
    assert!(error.contains(".moai-cli"), "{error}");
    assert_earlier_untouched(&repo);
    assert!(!repo.join(".moai/project.yaml").exists(), "moved back");
}

/// A `.moai` this generation already owns is what every reader reads: the earlier folder is a
/// leftover, so its entries are never merged into the live state.
#[test]
fn a_leftover_beside_our_own_moai_is_left_alone() {
    let (_dir, repo) = earlier_project();
    fs::create_dir(repo.join(".moai")).unwrap();
    fs::write(
        repo.join(".moai/moai.json"),
        "{\"schema_version\":1,\"generation\":\"moai\"}\n",
    )
    .unwrap();
    moai_cli::ensure_project_state(&repo).expect("a leftover is not an error");
    assert_earlier_untouched(&repo);
    assert!(!repo.join(".moai/cards").exists(), "nothing was merged");
}

/// Renaming a linked worktree breaks its git registration: while the earlier folder holds
/// worktrees nothing moves, and the command goes on with the earlier folder.
#[test]
fn an_earlier_folder_with_worktrees_stays() {
    let (_dir, repo) = earlier_project();
    fs::create_dir_all(repo.join(".moai-cli/worktrees/lane-1")).unwrap();
    fs::write(repo.join(".moai-cli/worktrees/lane-1/.git"), "gitdir: x\n").unwrap();
    moai_cli::ensure_project_state(&repo).expect("left alone, not an error");
    assert_earlier_untouched(&repo);
    assert!(repo.join(".moai-cli/worktrees/lane-1/.git").is_file());
    assert!(!repo.join(".moai").exists(), "nothing was made");
}

/// A temp HOME holding one installed version of this build, so `moai update` has a plan to
/// confirm. Nothing outside the temporary folder is read or written.
fn update_world() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let folder = moai_cli::home_root::path(&home).join("versions/a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    let exe = folder.join("bin/moai");
    common::copy_executable(std::path::Path::new(env!("CARGO_BIN_EXE_moai")), &exe);
    fs::hard_link(&exe, folder.join("bin/moai-cli")).unwrap();
    let skill = folder.join("skills/moai");
    fs::create_dir_all(skill.join("workflows")).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody\n",
    )
    .unwrap();
    fs::write(skill.join("workflows/update.md"), "# UPDATE\nv1\n").unwrap();
    fs::create_dir_all(folder.join("agents")).unwrap();
    fs::write(
        folder.join("agents/fake.md"),
        "---\nname: moai-fake\ndescription: fake agent fixture\nreadonly: true\nisolation: none\nshape: sequential\n---\n\nFake agent body.\n",
    )
    .unwrap();
    (tmp, home, exe)
}

fn run_update(
    exe: &std::path::Path,
    home: &std::path::Path,
    cwd: &std::path::Path,
    extra: &[&str],
) -> serde_json::Value {
    let out = std::process::Command::new(exe)
        .arg("update")
        .args(extra)
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", home)
        .env("LC_ALL", "C")
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run moai update");
    let envelope: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(envelope["ok"], serde_json::json!(true), "{envelope}");
    envelope["result"].clone()
}

/// REQ-5: a confirmed `moai update` moves the earlier folder; its preview does not.
#[test]
fn update_moves_the_earlier_folder_only_after_a_confirmed_apply() {
    let (_tmp, home, exe) = update_world();
    let (_dir, repo) = earlier_project();

    let preview = run_update(&exe, &home, &repo, &[]);
    assert_earlier_untouched(&repo);

    let digest = preview["plan_digest"].as_str().unwrap().to_string();
    let applied = run_update(&exe, &home, &repo, &["--confirm", &digest]);
    assert_eq!(applied["mode"], "applied", "{applied}");
    assert!(
        repo.join(".moai/cards/one.md").is_file(),
        "the entries moved: {applied}"
    );
    assert!(
        !repo.join(".moai-cli").exists(),
        "the emptied folder is gone"
    );
}

/// REQ-5: a read command moves nothing.
#[test]
fn a_read_command_leaves_the_earlier_folder_alone() {
    let (dir, repo) = earlier_project();
    let home = dir.path().join("home");
    fs::create_dir_all(&home).unwrap();
    moai_cli::ledger::register(&home, "demo").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_moai"))
        .current_dir(&repo)
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", &home)
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .args(["card", "list", "--project", "."])
        .output()
        .expect("run moai card list");
    let _ = out;
    assert_earlier_untouched(&repo);
}

/// The HOME is not a project: `~/.moai-cli` is HOME state, retired only by `home-retire`, so a
/// write command run from the HOME moves nothing out of it.
#[test]
fn a_home_given_as_the_project_is_never_moved() {
    let (_tmp, home, exe) = update_world();
    fs::create_dir_all(home.join(".moai-cli/state")).unwrap();
    fs::write(home.join(".moai-cli/state/kept"), "home state\n").unwrap();
    let kept = || {
        assert_eq!(
            fs::read_to_string(home.join(".moai-cli/state/kept"))
                .ok()
                .as_deref(),
            Some("home state\n"),
            "the earlier HOME folder stays where it is"
        );
        assert!(!home.join(".moai/state/kept").exists());
    };

    moai_cli::ledger::register(&home, "demo").unwrap();
    std::process::Command::new(&exe)
        .current_dir(&home)
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", &home)
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .args(["card", "add", "--title", "first", "--project", "."])
        .output()
        .expect("run moai card add");
    kept();

    let preview = run_update(&exe, &home, &home, &[]);
    if let Some(digest) = preview["plan_digest"].as_str() {
        run_update(&exe, &home, &home, &["--confirm", digest]);
    }
    kept();
}

/// Update, the status line and the card commands in a new project and a new HOME never make the
/// earlier folder anywhere.
#[test]
fn a_new_project_and_home_never_gain_the_earlier_folder() {
    use std::io::Write;
    let (tmp, home, exe) = update_world();
    let repo = fs::canonicalize(tmp.path()).unwrap().join("repo");
    let scratch = tmp.path().join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    fs::create_dir_all(repo.join(moai_cli::PROJECT_STATE_DIR)).unwrap();
    fs::write(
        repo.join(moai_cli::project_state!("project.yaml")),
        "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
    )
    .unwrap();
    assert!(
        common::git::git_raw(&repo, &["init", "-q", "-b", "main"]).success,
        "git init"
    );

    let preview = run_update(&exe, &home, &repo, &[]);
    let digest = preview["plan_digest"].as_str().unwrap().to_string();
    run_update(&exe, &home, &repo, &["--confirm", &digest]);

    moai_cli::ledger::register(&home, "demo").unwrap();
    let session = serde_json::json!({
        "cwd": &repo,
        "model": {"display_name": "Opus"},
        "workspace": {"current_dir": &repo, "project_dir": &repo},
    })
    .to_string();
    for args in [
        &["card", "add", "--title", "first", "--project", "."][..],
        &["card", "list", "--project", "."][..],
        &["statusline", "--render-budget-ms", "3600000"][..],
    ] {
        let mut child = std::process::Command::new(&exe)
            .args(args)
            .clean_env()
            .env("PATH", common::git::path_env())
            .env("HOME", &home)
            .env("TMPDIR", &scratch)
            .env("LC_ALL", "C")
            .current_dir(&repo)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        // A command that reads no stdin may close the pipe first; that is not this test's matter.
        let _ = child.stdin.take().unwrap().write_all(session.as_bytes());
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let mut stack = vec![tmp.path().to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            assert_ne!(
                entry.file_name(),
                moai_cli::state_root::EARLIER_PROJECT_DIR,
                "made in {}",
                dir.display()
            );
            if entry.file_type().unwrap().is_dir() {
                stack.push(entry.path());
            }
        }
    }
}
