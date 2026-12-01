//! SPEC-20261201-state-folder-mentions: no text names the earlier HOME state folder as the
//! place where state lives.
//!
//! The scan counts, in every tracked file outside the record folders, the spellings of the
//! earlier folder as a HOME path: behind a tilde, behind the HOME variable and behind the word
//! home in angle brackets. [`KEPT`] lists the files that may hold such a mention and how many:
//! a line that names the earlier folder on purpose, a dated record, or a Python file. A file
//! outside the list that holds one, or a listed file that holds more, fails. Counts may fall
//! without touching the list.
//!
//! This file spells no state folder name: the names are built at run time.

mod common;

use std::path::Path;

/// The earlier state folder name (the new name plus `-cli`).
fn earlier() -> String {
    format!(".{}-{}", "moai", "cli")
}

/// The three spellings of the earlier folder as a HOME path.
fn spellings() -> [String; 3] {
    ["~", "$HOME", "<home>"].map(|home| format!("{home}/{}", earlier()))
}

/// The files that may name the earlier folder, with how many mentions each keeps.
const KEPT: &[(&str, usize)] = &[
    // Names the earlier folder on purpose: retire, migration, an accepted install path, a
    // fallback order, a rule that forbids touching it, and the tests of those.
    ("CLAUDE.md", 1),
    ("docs/host-live-session-checklist.md", 1),
    ("docs/rust-product-path.md", 6),
    ("src/bin_names.rs", 1),
    ("src/help.rs", 1),
    ("src/home_root.rs", 4),
    ("src/lib.rs", 1),
    ("src/update.rs", 3),
    ("tests/binary_state_cli.rs", 1),
    ("tests/help_layout.rs", 1),
    ("tests/home_install_go_retire.rs", 1),
    ("tests/home_state_retire_cli.rs", 2),
    ("tests/install_cli.rs", 1),
    ("tests/language_set_cli.rs", 1),
    ("tests/launcher_glm_key_file.rs", 1),
    ("tests/no_moai_on_path.rs", 1),
    ("tests/output_names_moai.rs", 3),
    ("tests/repo_claude_md.rs", 1),
    ("tests/update_backup_replace.rs", 1),
    ("tests/update_cli.rs", 1),
    ("tests/update_keys_cli.rs", 1),
    ("tests/update_moved_receipts.rs", 2),
    ("tools/claude-statusline.sh", 3),
    // Dated records.
    ("docs/2383-statusline-switch-design.md", 13),
    ("docs/claude-md-rule-provenance.md", 3),
    ("docs/github-plan-proposal.md", 2),
    ("docs/home-layout-p09.md", 2),
    ("docs/key-vault-design-2026-11-10.md", 14),
    ("docs/lane-loop-contract.md", 1),
    ("docs/later.md", 1),
    ("docs/product-naming-inventory.md", 1),
    ("docs/session-hub-research-2026-11-08.md", 3),
    ("docs/worktree-strategy-2026-11-10.md", 3),
    ("tests/fixtures/atlas/source_snapshot.json", 13),
    // Python files, which this change does not edit.
    ("tests/claude_statusline_wrapper_test.py", 3),
    ("tests/install_script_test.py", 2),
    ("tests/smoke_harness_test.py", 3),
    ("tools/smoke/smoke.py", 1),
];

/// Record folders and build or host folders, which the scan passes over.
fn passed_over(path: &str) -> bool {
    let state = format!(".{}", "moai");
    let folders = [
        format!("{state}/specs/"),
        format!("{}/", earlier()),
        "docs/design-review/".to_string(),
        "docs/decisions-".to_string(),
        "target/".to_string(),
        ".git/".to_string(),
        ".claude/".to_string(),
    ];
    folders.iter().any(|folder| path.starts_with(folder))
}

fn mentions(text: &str) -> usize {
    spellings()
        .iter()
        .map(|spelling| text.matches(spelling.as_str()).count())
        .sum()
}

/// One line for every file of `files` (path, text) that holds more mentions than [`KEPT`]
/// allows it.
fn over_kept(files: &[(String, String)]) -> Vec<String> {
    let mut over = Vec::new();
    for (path, text) in files {
        if passed_over(path) {
            continue;
        }
        let found = mentions(text);
        let kept = KEPT
            .iter()
            .find(|(file, _)| file == path)
            .map_or(0, |(_, count)| *count);
        if found > kept {
            over.push(format!(
                "{path}: names the earlier HOME folder {found} time(s), the list keeps {kept}"
            ));
        }
    }
    over
}

/// Every tracked file under `root`, by relative path, with its bytes read as text.
fn tracked(root: &Path) -> Vec<(String, String)> {
    let out = common::git::command()
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .expect("git ls-files runs");
    assert!(out.status.success(), "git ls-files failed");
    String::from_utf8(out.stdout)
        .expect("tracked paths are UTF-8")
        .split('\0')
        .filter(|path| !path.is_empty())
        // A link, a folder of a nested repository or a file removed from the tree reads as none.
        .filter_map(|path| {
            let full = root.join(path);
            if !std::fs::symlink_metadata(&full).is_ok_and(|m| m.is_file()) {
                return None;
            }
            let bytes = std::fs::read(&full).expect("a tracked file is readable");
            Some((
                path.to_string(),
                String::from_utf8_lossy(&bytes).into_owned(),
            ))
        })
        .collect()
}

#[test]
fn the_repository_names_the_earlier_home_folder_only_where_the_list_keeps_it() {
    let files = tracked(Path::new(env!("CARGO_MANIFEST_DIR")));
    assert!(
        files.len() > 500,
        "the scan found only {} files",
        files.len()
    );
    let over = over_kept(&files);
    assert!(
        over.is_empty(),
        "{} file(s) name the earlier HOME folder beyond the kept list:\n{}\n\nName the folder the \
         code resolves. Only a line that means the earlier folder raises its count in KEPT of \
         tests/state_folder_mentions.rs, in the same change.",
        over.len(),
        over.join("\n")
    );
}

/// The doc comment blocks of `source`, each joined into one text.
fn doc_blocks(source: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut block = String::new();
    for line in source.lines().chain([""]) {
        match line.trim_start().strip_prefix("///") {
            Some(text) => block.push_str(text),
            None if block.is_empty() => {}
            None => blocks.push(std::mem::take(&mut block)),
        }
    }
    blocks
}

/// The help of an argument that takes the user home writes the folder name after those words, so
/// none of the three spellings sees it.
#[test]
fn help_about_the_user_home_does_not_name_the_earlier_folder() {
    let main = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    let source = std::fs::read_to_string(main).expect("the command source is readable");
    let about_home: Vec<String> = doc_blocks(&source)
        .into_iter()
        .filter(|block| block.to_lowercase().contains("user home"))
        .collect();
    assert!(
        about_home.len() >= 3,
        "the scan found only {about_home:?} about the user home"
    );
    let wrong: Vec<&String> = about_home
        .iter()
        .filter(|block| block.contains(&earlier()))
        .collect();
    assert!(wrong.is_empty(), "help names the earlier folder: {wrong:?}");
}

#[test]
fn a_new_mention_outside_the_kept_list_fails() {
    // The name this file builds is the one the code holds.
    assert_eq!(earlier(), moai_cli::HOME_STATE_DIR);
    let file = |path: &str, text: String| (path.to_string(), text);
    // Written out here, apart from [`spellings`], so a spelling dropped or changed there fails.
    for home in ["~", "$HOME", "<home>"] {
        let spelling = format!("{home}/{}", earlier());
        let added = [file("docs/new-page.md", format!("state: {spelling}/vault"))];
        assert_eq!(over_kept(&added).len(), 1, "{spelling}");
        // A listed file passes at its count and fails one above it.
        let (listed, kept) = KEPT[0];
        let at = format!("{spelling}\n").repeat(kept);
        assert!(
            over_kept(&[file(listed, at.clone())]).is_empty(),
            "{spelling}"
        );
        let above = format!("{at}{spelling}\n");
        assert_eq!(over_kept(&[file(listed, above)]).len(), 1, "{spelling}");
        // A record folder or a build folder is passed over.
        let state = format!(".{}", "moai");
        for path in [
            format!("{state}/specs/SPEC-1/spec.md"),
            format!("{}/old.md", earlier()),
            "docs/design-review/a.md".to_string(),
            "docs/decisions-2000-01-01.md".to_string(),
            "target/x.log".to_string(),
        ] {
            assert!(
                over_kept(&[file(&path, spelling.clone())]).is_empty(),
                "{path}"
            );
        }
    }
    // A folder name without a HOME in front of it is no mention.
    assert_eq!(mentions(&format!("the project folder {}/", earlier())), 0);
}
