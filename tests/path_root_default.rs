//! SPEC-20261121-path-root-moai-default (REQ-1..REQ-10): the three state-folder resolvers answer
//! `.moai` for a tree that has no earlier `.moai-cli`, keep `.moai-cli` where it exists, never
//! write a Go folder, and read only. Every case builds its tree in a temporary folder; the real
//! HOME and the real project state are never read or written.
#![cfg(unix)]

mod common;
use common::home::TempHome;
use moai_cli::{clone_root, home_root, state_root};
use std::{fs, os::unix::fs::symlink, path::Path};

const EARLIER: &str = ".moai-cli";
const NOW: &str = ".moai";

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn marker(root: &Path) {
    write(
        root,
        ".moai/moai.json",
        std::str::from_utf8(&state_root::marker_bytes("test", &[])).unwrap(),
    );
}

fn earlier(root: &Path) {
    write(
        root,
        ".moai-cli/project.yaml",
        "{\"schema_version\":2,\"project_id\":\"p\"}\n",
    );
}

fn verdict(root: &Path) -> &'static str {
    state_root::classify(root).generation
}

fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

// ---- project ---------------------------------------------------------------------------------

#[test]
fn project_with_a_marker_resolves_to_moai_even_beside_the_earlier_folder() {
    let t = TempHome::new();
    marker(t.path());
    assert_eq!(verdict(t.path()), "rust");
    assert_eq!(state_root::dir(t.path()), NOW, "marker alone");
    earlier(t.path());
    assert_eq!(state_root::dir(t.path()), NOW, "marker beside .moai-cli");
    assert_eq!(state_root::path(t.path(), "x"), t.path().join(".moai/x"));
    assert_eq!(state_root::rel(t.path(), "x"), ".moai/x");
}

#[test]
fn project_with_only_the_earlier_folder_stays_on_it() {
    let t = TempHome::new();
    earlier(t.path());
    assert_eq!(verdict(t.path()), "none");
    assert_eq!(state_root::dir(t.path()), EARLIER);
    assert_eq!(state_root::rel(t.path(), "x"), ".moai-cli/x");
}

#[test]
fn project_with_both_folders_and_no_marker_stays_on_the_earlier_one() {
    let t = TempHome::new();
    earlier(t.path());
    write(t.path(), ".moai/project.yaml", "tracked\n");
    write(t.path(), ".moai/specs/S/spec.md", "# s\n");
    // SPEC-20261121-project-state-move REQ-1: kept names alone are this generation's tree, no
    // longer `unknown`; every path still stays on the earlier folder until the move.
    assert_eq!(verdict(t.path()), "none");
    assert_eq!(
        state_root::dir(t.path()),
        EARLIER,
        "a legacy tree is unchanged"
    );
    let empty = TempHome::new();
    earlier(empty.path());
    fs::create_dir(empty.path().join(".moai")).unwrap();
    assert_eq!(verdict(empty.path()), "empty");
    assert_eq!(state_root::dir(empty.path()), EARLIER);
}

#[test]
fn project_with_neither_folder_resolves_to_moai() {
    let t = TempHome::new();
    assert_eq!(verdict(t.path()), "none");
    assert_eq!(state_root::dir(t.path()), NOW);
    assert_eq!(state_root::path(t.path(), ""), t.path().join(".moai"));
    assert!(
        !exists(&t.path().join(EARLIER)),
        "a resolver creates nothing"
    );
}

#[test]
fn project_with_a_specs_only_moai_resolves_to_moai() {
    let t = TempHome::new();
    write(t.path(), ".moai/specs/S/spec.md", "# s\n");
    assert_eq!(
        verdict(t.path()),
        "none",
        "a specs-only .moai reads as absent"
    );
    assert_eq!(state_root::dir(t.path()), NOW);
}

#[test]
fn project_worktree_without_a_marker_resolves_to_moai() {
    // A fresh worktree of a repository that tracks files under .moai/ and keeps no state.
    let t = TempHome::new();
    write(t.path(), ".moai/project.yaml", "tracked\n");
    write(t.path(), ".moai/evals/e/case.md", "# e\n");
    write(t.path(), ".moai/specs/S/spec.md", "# s\n");
    // REQ-1 of SPEC-20261121-project-state-move: only kept names, so `none` and not `unknown`.
    assert_eq!(verdict(t.path()), "none");
    assert_eq!(state_root::dir(t.path()), NOW);
    assert!(!exists(&t.path().join(EARLIER)));
}

#[test]
fn project_with_go_state_and_no_earlier_folder_stays_on_the_earlier_name() {
    let t = TempHome::new();
    write(t.path(), ".moai/manifest.json", "{}");
    assert_eq!(verdict(t.path()), "go");
    assert_eq!(
        state_root::dir(t.path()),
        EARLIER,
        "Go's folder is never written"
    );
}

/// SPEC-20261121-resurrected-marker REQ-9: a valid Rust marker keeps the project Rust-owned
/// although a Go marker came back beside it. This replaces, for that one case, the earlier
/// answer of SPEC-20261121-path-root-moai-default REQ-4.
#[test]
fn project_with_a_valid_marker_beside_a_go_marker_resolves_to_moai() {
    let mixed = TempHome::new();
    marker(mixed.path());
    write(mixed.path(), ".moai/manifest.json", "{}");
    assert_eq!(verdict(mixed.path()), "mixed");
    assert_eq!(state_root::dir(mixed.path()), NOW, "no earlier folder");
    earlier(mixed.path());
    assert_eq!(verdict(mixed.path()), "mixed");
    assert_eq!(
        state_root::dir(mixed.path()),
        NOW,
        "beside the earlier folder"
    );
}

#[test]
fn project_with_a_stopped_or_refused_moai_and_no_earlier_folder_stays_on_the_earlier_name() {
    let stopped = TempHome::new();
    stopped.make_interrupted_generation();
    assert_eq!(verdict(stopped.path()), "interrupted");
    assert_eq!(state_root::dir(stopped.path()), EARLIER);
    let file = TempHome::new();
    file.make_refused_generation();
    assert_eq!(verdict(file.path()), "refuse");
    assert_eq!(state_root::dir(file.path()), EARLIER);
    let link = TempHome::new();
    let elsewhere = TempHome::new();
    symlink(elsewhere.path(), link.path().join(".moai")).unwrap();
    assert_eq!(verdict(link.path()), "refuse");
    assert_eq!(state_root::dir(link.path()), EARLIER);
}

#[test]
fn project_counts_an_earlier_folder_that_is_a_link_as_present_without_following_it() {
    let t = TempHome::new();
    symlink(t.path().join("nowhere"), t.path().join(EARLIER)).unwrap();
    assert!(!t.path().join(EARLIER).exists(), "the link dangles");
    assert_eq!(state_root::dir(t.path()), EARLIER);
    let target = TempHome::new();
    earlier(target.path());
    let linked = TempHome::new();
    symlink(target.path().join(EARLIER), linked.path().join(EARLIER)).unwrap();
    assert_eq!(state_root::dir(linked.path()), EARLIER);
    assert!(
        fs::symlink_metadata(linked.path().join(EARLIER))
            .unwrap()
            .file_type()
            .is_symlink(),
        "the link is still a link"
    );
}

#[test]
fn project_new_project_still_gets_its_marker_once() {
    let t = TempHome::new();
    assert!(state_root::is_new_project(t.path()));
    assert_eq!(state_root::create_dir(t.path()), NOW);
    assert_eq!(state_root::adopt_new(t.path(), "test"), Ok(true));
    assert_eq!(verdict(t.path()), "rust");
    assert_eq!(state_root::dir(t.path()), NOW);
    assert!(t.path().join(".moai/moai.json").is_file());
    assert_eq!(
        state_root::adopt_new(t.path(), "test"),
        Ok(false),
        "only once"
    );
    let specs = TempHome::new();
    write(specs.path(), ".moai/specs/S/spec.md", "# s\n");
    assert_eq!(state_root::adopt_new(specs.path(), "test"), Ok(true));
    assert!(
        specs.path().join(".moai/specs/S/spec.md").is_file(),
        "specs kept"
    );
    let worktree = TempHome::new();
    // An unlisted name makes the folder `unknown`, so it is no new project (kept names alone
    // are, see `a_new_project_with_only_kept_names_is_adopted_beside_them`).
    write(worktree.path(), ".moai/project.yaml", "tracked\n");
    write(worktree.path(), ".moai/notes.txt", "mine\n");
    assert!(!state_root::is_new_project(worktree.path()));
    assert_eq!(state_root::adopt_new(worktree.path(), "test"), Ok(false));
    assert!(
        !worktree.path().join(".moai/moai.json").exists(),
        "no marker for a non-new project"
    );
}

// ---- HOME ------------------------------------------------------------------------------------

#[test]
fn home_empty_resolves_to_moai() {
    let h = TempHome::new();
    assert_eq!(home_root::dir(h.path()), NOW);
    assert_eq!(home_root::path(h.path()), h.path().join(".moai"));
    assert!(
        !exists(&h.path().join(EARLIER)),
        "a resolver creates nothing"
    );
}

// SPEC-20261123-home-state-retire REQ-16: every HOME resolves to the new folder, whatever it
// holds. What a writer then does under a Go, mixed, interrupted or refused one is the one write
// check of `home_write`, not the resolver.

fn assert_home_is_moai(h: &TempHome, shape: &str) {
    assert_eq!(home_root::dir(h.path()), NOW, "{shape}");
    assert_eq!(home_root::path(h.path()), h.path().join(NOW), "{shape}");
}

#[test]
fn home_with_only_its_earlier_folder_resolves_to_moai() {
    let h = TempHome::new();
    earlier(h.path());
    assert_home_is_moai(&h, "only the earlier folder");
}

#[test]
fn home_with_both_folders_and_no_marker_resolves_to_moai() {
    let h = TempHome::new();
    earlier(h.path());
    write(h.path(), ".moai/reports/r.md", "# r\n");
    assert_home_is_moai(&h, "both folders");
    let go = TempHome::new();
    earlier(go.path());
    go.make_go_generation();
    assert_home_is_moai(&go, "the earlier folder beside Go files");
}

#[test]
fn home_with_unrecognised_files_in_moai_resolves_to_moai() {
    let h = TempHome::new();
    write(h.path(), ".moai/config.yaml", "generation: go\n");
    write(h.path(), ".moai/cache/blob", "go state bytes");
    assert_eq!(state_root::classify_home(h.path()).generation, "unknown");
    assert_home_is_moai(&h, "unrecognised names");
}

#[test]
fn home_with_only_names_this_generation_writes_in_moai_resolves_to_moai() {
    // A first write on a fresh HOME made .moai before any marker; the next call must find it.
    let h = TempHome::new();
    write(h.path(), ".moai/home-style/receipts/r.json", "{}");
    write(h.path(), ".moai/installations/i.json", "{}");
    write(h.path(), ".moai/projects/p/ledger.db", "x");
    write(h.path(), ".moai/build/b", "x");
    write(h.path(), ".moai/edit-diagnostics/e", "x");
    assert_eq!(state_root::classify_home(h.path()).generation, "unknown");
    assert_home_is_moai(&h, "names this generation writes");
}

#[test]
fn home_with_a_go_mixed_interrupted_or_refused_moai_resolves_to_moai() {
    let go = TempHome::new();
    go.make_go_generation();
    assert_eq!(state_root::classify_home(go.path()).generation, "go");
    assert_home_is_moai(&go, "go");
    let mixed = TempHome::new();
    mixed.make_mixed_generation();
    assert_eq!(state_root::classify_home(mixed.path()).generation, "mixed");
    assert_home_is_moai(&mixed, "schema 1 beside Go files");
    let stopped = TempHome::new();
    stopped.make_interrupted_generation();
    assert_eq!(
        state_root::classify_home(stopped.path()).generation,
        "interrupted"
    );
    assert_home_is_moai(&stopped, "interrupted");
    let file = TempHome::new();
    file.make_refused_generation();
    assert_eq!(state_root::classify_home(file.path()).generation, "refuse");
    assert_home_is_moai(&file, "a file at .moai");
}

#[test]
fn home_with_an_unreadable_earlier_folder_resolves_to_moai() {
    use std::os::unix::fs::PermissionsExt as _;
    let h = TempHome::new();
    earlier(h.path());
    let old = h.path().join(EARLIER);
    fs::set_permissions(&old, fs::Permissions::from_mode(0o000)).unwrap();
    let answer = (home_root::dir(h.path()), home_root::path(h.path()));
    fs::set_permissions(&old, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(answer, (NOW, h.path().join(NOW)));
}

/// REQ-16 and decision D-8 (a): the earlier folder is neither touched nor recognised, so a HOME
/// that has only it is a new HOME. Without the marker the first write would leave a state folder
/// that reads as `unknown`.
#[test]
fn home_with_only_the_earlier_folder_is_adopted_as_a_new_home() {
    let h = TempHome::new();
    earlier(h.path());
    assert!(home_root::is_new_home(h.path()));
    assert_eq!(home_root::adopt_new(h.path(), "test"), Ok(true));
    assert_eq!(state_root::classify_home(h.path()).generation, "rust");
    assert_eq!(
        fs::read_to_string(h.path().join(".moai-cli/project.yaml")).unwrap(),
        "{\"schema_version\":2,\"project_id\":\"p\"}\n",
        "the earlier folder is left as it was"
    );
    assert_eq!(
        TempHome::names_in(&h.path().join(EARLIER)),
        vec!["project.yaml".to_string()]
    );
}

/// REQ-17: a command that writes HOME state makes no earlier folder.
#[test]
fn home_key_set_in_an_empty_temporary_home_makes_no_earlier_folder() {
    use std::io::Write as _;
    let h = TempHome::new();
    let work = h.path().join("work");
    fs::create_dir(&work).unwrap();
    let mut child = h
        .command_for(env!("CARGO_BIN_EXE_moai"), &["key-set", "glm", "--shared"])
        .current_dir(&work)
        .env("GIT_CEILING_DIRECTORIES", h.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"moai-test-key-synthetic-value")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let json: serde_json::Value = serde_json::from_str(text.trim()).unwrap_or_else(|e| {
        panic!("{e}: {text} {}", String::from_utf8_lossy(&out.stderr));
    });
    assert_eq!(json["result"]["written"], true, "{json}");
    assert!(h.path().join(NOW).join("vault").is_dir(), "{json}");
    assert!(!exists(&h.path().join(EARLIER)));
}

#[test]
fn home_with_a_marker_resolves_to_moai() {
    let h = TempHome::new();
    h.make_rust_generation();
    assert_eq!(home_root::dir(h.path()), NOW);
    earlier(h.path());
    assert_eq!(
        home_root::dir(h.path()),
        NOW,
        "marker beside the earlier folder"
    );
    let v2 = TempHome::new();
    v2.make_go_generation();
    write(
        v2.path(),
        ".moai/moai.json",
        std::str::from_utf8(&state_root::home_marker_bytes("test", "stamp")).unwrap(),
    );
    assert_eq!(home_root::dir(v2.path()), NOW);
    assert_eq!(
        home_root::path(v2.path()),
        moai_cli::home_layout::rust_path(v2.path(), "")
    );
}

#[test]
fn home_link_as_the_earlier_folder_resolves_to_moai() {
    let h = TempHome::new();
    symlink(h.path().join("nowhere"), h.path().join(EARLIER)).unwrap();
    assert_home_is_moai(&h, "a dangling link as the earlier folder");
    let target = TempHome::new();
    earlier(target.path());
    let linked = TempHome::new();
    symlink(target.path().join(EARLIER), linked.path().join(EARLIER)).unwrap();
    assert_home_is_moai(&linked, "a link to an earlier folder");
}

#[test]
fn home_install_inspect_in_an_empty_temporary_home_reports_moai() {
    let h = TempHome::new();
    let out = h
        .command_for(env!("CARGO_BIN_EXE_moai"), &["install-inspect"])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let json: serde_json::Value = serde_json::from_str(
        text.lines()
            .find(|l| l.starts_with('{'))
            .expect("a JSON line"),
    )
    .unwrap();
    let root = json["result"]["home_state_root"]
        .as_str()
        .unwrap_or_else(|| panic!("no home_state_root in {json}"));
    assert!(root.ends_with("/.moai"), "reported {root}");
    assert!(
        !exists(&h.path().join(EARLIER)) && !exists(&h.path().join(NOW)),
        "it only reports"
    );
}

// ---- clone-shared state ----------------------------------------------------------------------

#[test]
fn clone_with_nothing_resolves_to_moai() {
    let c = TempHome::new();
    assert_eq!(clone_root::dir(c.path()), moai_cli::CLONE_STATE_DIR);
    assert_eq!(
        clone_root::path(c.path()),
        c.path().join(moai_cli::CLONE_STATE_DIR)
    );
}

#[test]
fn clone_with_only_the_earlier_folder_stays_on_it() {
    // The clone-shared state keeps its own earlier name (`moai`, the constant): a clone whose
    // claims already live there stays on it until a leader moves them (D-C4-1).
    let c = TempHome::new();
    fs::create_dir_all(c.path().join(moai_cli::CLONE_STATE_DIR).join("claims")).unwrap();
    assert_eq!(clone_root::dir(c.path()), moai_cli::CLONE_STATE_DIR);
}

#[test]
fn clone_with_a_marker_resolves_to_moai() {
    let c = TempHome::new();
    marker(c.path());
    assert_eq!(clone_root::dir(c.path()), NOW);
    fs::create_dir_all(c.path().join(".moai-cli/claims")).unwrap();
    assert_eq!(
        clone_root::dir(c.path()),
        NOW,
        "marker beside the earlier folder"
    );
}

#[test]
fn clone_with_files_in_moai_and_no_marker_and_no_earlier_folder_resolves_to_moai() {
    // The common folder is inside .git: no other tool writes there, and a first write that
    // started on .moai before any marker must be found again by the next call.
    let c = TempHome::new();
    write(c.path(), ".moai/sessions/agent-1.live", "x\n");
    assert_eq!(state_root::classify(c.path()).generation, "unknown");
    assert_eq!(clone_root::dir(c.path()), NOW);
}

#[test]
fn clone_with_an_empty_moai_follows_the_earlier_folder_only_where_it_exists() {
    // The earlier folder of the CLONE state is `moai` (the constant), not the project side's
    // `.moai-cli`: an empty new folder is not ours only while the clone's own earlier folder
    // stands beside it.
    let beside = TempHome::new();
    fs::create_dir_all(beside.path().join(moai_cli::CLONE_STATE_DIR).join("claims")).unwrap();
    fs::create_dir(beside.path().join(".moai")).unwrap();
    assert_eq!(
        clone_root::dir(beside.path()),
        moai_cli::CLONE_STATE_DIR,
        "an empty .moai is not ours"
    );
    let alone = TempHome::new();
    fs::create_dir(alone.path().join(".moai")).unwrap();
    assert_eq!(
        clone_root::dir(alone.path()),
        moai_cli::CLONE_STATE_DIR,
        "an empty .moai alone holds no state"
    );
}

// ---- read only -------------------------------------------------------------------------------

#[test]
fn reads_only_and_never_creates_the_earlier_folder() {
    let trees: Vec<TempHome> = (0..8).map(|_| TempHome::new()).collect();
    earlier(trees[1].path());
    marker(trees[2].path());
    write(trees[3].path(), ".moai/project.yaml", "tracked\n");
    trees[4].make_go_generation();
    trees[5].make_mixed_generation();
    trees[6].make_interrupted_generation();
    symlink(
        trees[7].path().join("nowhere"),
        trees[7].path().join(EARLIER),
    )
    .unwrap();
    for t in &trees {
        let before = t.snapshot();
        let had_earlier = exists(&t.path().join(EARLIER));
        let _ = (
            state_root::dir(t.path()),
            state_root::path(t.path(), "a/b"),
            state_root::rel(t.path(), "a/b"),
            state_root::create_dir(t.path()),
            state_root::is_new_project(t.path()),
            home_root::dir(t.path()),
            home_root::path(t.path()),
            home_root::is_new_home(t.path()),
            clone_root::dir(t.path()),
            clone_root::path(t.path()),
        );
        assert_eq!(
            t.snapshot(),
            before,
            "a resolver call changed {:?}",
            t.path()
        );
        assert_eq!(
            exists(&t.path().join(EARLIER)),
            had_earlier,
            "{:?}",
            t.path()
        );
    }
}

// ---- a `.moai/` that holds only the names the team keeps in git ------------------------------
// SPEC-20261121-project-state-move REQ-1: such a folder is this generation's, not `unknown`.

fn kept_names(root: &Path) {
    write(root, ".moai/project.yaml", "{}\n");
    write(root, ".moai/evals/e/case.json", "{}\n");
    write(root, ".moai/specs/SPEC-20261121-a/spec.md", "# a\n");
}

#[test]
fn only_kept_names_read_like_an_absent_folder_and_a_finder_file_changes_nothing() {
    let t = TempHome::new();
    kept_names(t.path());
    assert_eq!(verdict(t.path()), "none");
    assert_eq!(state_root::dir(t.path()), NOW, "no earlier folder");
    write(t.path(), ".moai/.DS_Store", "x");
    assert_eq!(verdict(t.path()), "none", "Finder's file is no state");
}

#[test]
fn only_kept_names_beside_the_earlier_folder_keep_every_path_until_the_move() {
    let t = TempHome::new();
    kept_names(t.path());
    earlier(t.path());
    assert_eq!(verdict(t.path()), "none");
    assert_eq!(state_root::dir(t.path()), EARLIER);
    assert!(
        !state_root::is_new_project(t.path()),
        "the earlier folder exists"
    );
}

#[test]
fn a_name_outside_the_kept_list_or_a_link_keeps_the_folder_unknown() {
    let t = TempHome::new();
    kept_names(t.path());
    write(t.path(), ".moai/notes.txt", "mine");
    assert_eq!(verdict(t.path()), "unknown", "an unlisted name");

    let t = TempHome::new();
    kept_names(t.path());
    fs::remove_dir_all(t.path().join(".moai/evals")).unwrap();
    fs::create_dir_all(t.path().join("elsewhere")).unwrap();
    symlink(t.path().join("elsewhere"), t.path().join(".moai/evals")).unwrap();
    assert_eq!(verdict(t.path()), "unknown", "a kept name that is a link");
}

#[test]
fn a_go_marker_among_the_kept_names_keeps_the_go_verdict() {
    let t = TempHome::new();
    kept_names(t.path());
    write(t.path(), ".moai/config/config.yaml", "x: 1\n");
    assert_eq!(
        verdict(t.path()),
        "go",
        "`config` is a kept name and a Go marker"
    );

    let t = TempHome::new();
    kept_names(t.path());
    write(t.path(), ".moai/manifest.json", "{}");
    assert_eq!(verdict(t.path()), "go");
}

#[test]
fn a_marker_among_the_kept_names_is_the_rust_verdict_and_an_empty_folder_stays_empty() {
    let t = TempHome::new();
    kept_names(t.path());
    marker(t.path());
    assert_eq!(verdict(t.path()), "rust");

    let t = TempHome::new();
    fs::create_dir(t.path().join(".moai")).unwrap();
    assert_eq!(verdict(t.path()), "empty");
}

#[test]
fn a_new_project_with_only_kept_names_is_adopted_beside_them() {
    let t = TempHome::new();
    kept_names(t.path());
    assert!(state_root::adopt_new(t.path(), "test").unwrap());
    assert_eq!(verdict(t.path()), "rust");
    assert_eq!(
        fs::read_to_string(t.path().join(".moai/project.yaml")).unwrap(),
        "{}\n",
        "the kept names stay as they were"
    );
    assert!(t.path().join(".moai/evals/e/case.json").is_file());
    assert!(!state_root::adopt_new(t.path(), "test").unwrap(), "once");
}
