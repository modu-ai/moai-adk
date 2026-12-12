//! SPEC-20261212-public-tree-tidy: the public tree carries no earlier project state folder, no
//! `experiments/` spike folder, no personal home path and no other project's name.
//!
//! Three rules read the git index and the tracked files: no tracked file sits under either
//! folder, `.gitignore` lists both folders whole, and no tracked text holds a personal home
//! path or the name of another project. Each rule has a plain function over its input and a
//! test that feeds it a bad sample, so the rule fails where it should.
//!
//! This file spells none of the names it looks for: they are built at run time, so the scan does
//! not find itself.

mod common;

use std::path::Path;

/// The earlier project state folder: the current name plus `-cli`.
fn earlier_state_folder() -> String {
    format!(".{}-{}", "moai", "cli")
}

/// The two folders that stay out of the public tree.
fn folders() -> [String; 2] {
    [earlier_state_folder(), "experiments".to_string()]
}

/// Strings no tracked text may hold, in any letter case: a personal home path and the names of
/// other projects and repositories (all in lower case, compared with a lowered, normalised line).
fn forbidden() -> [(&'static str, String); 5] {
    [
        ("a personal home path", format!("/{}/{}", "users", "goos")),
        ("another project's name", format!("{}{}", "fin", "pc")),
        (
            "another project's name",
            format!("{}{}", "fortune", "-factory"),
        ),
        ("another project's name", format!("{}{}", "modu", "saju")),
        ("another project's name", format!("{}{}", "moai", "-cowork")),
    ]
}

/// A line in lower case with every run of `/` and `\` turned into one `/`, so `C:\Users\name`,
/// `C:\\Users\\name` (a Rust string) and `C:/Users/name` all read as `c:/users/name`.
fn normalised(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for c in line.to_lowercase().chars() {
        let c = if c == '\\' { '/' } else { c };
        if c == '/' && out.ends_with('/') {
            continue;
        }
        out.push(c);
    }
    out
}

/// Every tracked path under `root`, from the index.
fn tracked_paths(root: &Path) -> Vec<String> {
    let out = common::git::command()
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .expect("git ls-files runs");
    assert!(out.status.success(), "git ls-files failed");
    let paths: Vec<String> = String::from_utf8(out.stdout)
        .expect("tracked paths are UTF-8")
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect();
    // An empty list would pass every rule below without reading anything.
    assert!(!paths.is_empty(), "git ls-files listed no tracked path");
    paths
}

/// The paths that sit under one of the folders.
fn under_folders(paths: &[String]) -> Vec<String> {
    let folders = folders();
    paths
        .iter()
        .filter(|path| {
            folders
                .iter()
                .any(|folder| path.starts_with(&format!("{folder}/")))
        })
        .cloned()
        .collect()
}

/// The folders `.gitignore` does not list as a whole folder at the repository root.
fn not_ignored_whole(gitignore: &str) -> Vec<String> {
    folders()
        .into_iter()
        .filter(|folder| {
            let line = format!("/{folder}/");
            !gitignore.lines().any(|l| l.trim() == line)
        })
        .collect()
}

/// A line of `text` that holds a forbidden string, as `path:line: what`.
fn forbidden_in(path: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let lower = normalised(line);
        for (what, needle) in forbidden() {
            if lower.contains(&needle) {
                found.push(format!("{path}:{}: holds {what}", number + 1));
            }
        }
    }
    found
}

#[test]
fn the_two_folders_are_not_tracked() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tracked = under_folders(&tracked_paths(root));
    assert!(
        tracked.is_empty(),
        "tracked files under a folder that stays out of the public tree: {tracked:?}"
    );
}

#[test]
fn the_two_folders_are_ignored_whole() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let gitignore = std::fs::read_to_string(root.join(".gitignore")).expect(".gitignore is read");
    let missing = not_ignored_whole(&gitignore);
    assert!(
        missing.is_empty(),
        ".gitignore does not list these folders as whole folders: {missing:?}"
    );
}

#[test]
fn no_tracked_text_holds_a_personal_path_or_another_project_name() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for path in tracked_paths(root) {
        let full = root.join(&path);
        // A link, a folder of a nested repository or a file removed from the tree reads as none.
        if !std::fs::symlink_metadata(&full).is_ok_and(|m| m.is_file()) {
            continue;
        }
        let bytes = std::fs::read(&full).expect("a tracked file is readable");
        found.extend(forbidden_in(&path, &String::from_utf8_lossy(&bytes)));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn a_tracked_file_under_either_folder_is_named() {
    let state = earlier_state_folder();
    let paths = vec![
        "src/lib.rs".to_string(),
        format!("{state}/project.yaml"),
        "experiments/rc-cli/src/main.rs".to_string(),
        "experiments_note.md".to_string(),
    ];
    assert_eq!(
        under_folders(&paths),
        vec![
            format!("{state}/project.yaml"),
            "experiments/rc-cli/src/main.rs".to_string()
        ],
        "a name that only starts with the folder name is no file of it"
    );
}

#[test]
fn an_ignore_file_without_a_line_is_named() {
    let state = earlier_state_folder();
    assert_eq!(
        not_ignored_whole("target/\n"),
        vec![state.clone(), "experiments".to_string()]
    );
    assert_eq!(
        not_ignored_whole(&format!("/{state}/\n/experiments/\n")),
        Vec::<String>::new()
    );
    // A single file of the folder, or the folder without its slash, is not the whole folder.
    assert_eq!(
        not_ignored_whole(&format!("/{state}/manifests/a.json\n/experiments\n")),
        vec![state, "experiments".to_string()]
    );
}

#[test]
fn a_text_with_a_personal_path_or_another_project_name_is_named() {
    let home = format!("/{}/{}", "Users", "goos");
    // Upper and mixed case are found too.
    let other = format!("{}{}", "FIN", "PC");
    let repo = format!("{}{}", "Fortune", "-Factory");
    let site = format!("{}{}", "Modu", "Saju.com");
    let cowork = format!("{}{}", "Moai", "-Cowork");
    // The same home path written with backslashes, as a Rust string and with forward slashes.
    let win = format!("C:\\{}\\{}", "Users", "goos");
    let win_escaped = format!("C:\\\\{}\\\\{}", "Users", "goos");
    let win_slash = format!("C:/{}/{}", "Users", "goos");
    let text = format!(
        "clean line\nrun it in {home}/project\nthe {other}-leader session\nrepo {repo}\n\
         site {site}\nin ~/x/{cowork}\n{win}\\bin\n\"{win_escaped}\\\\bin\"\n{win_slash}/bin\n"
    );
    assert_eq!(
        forbidden_in("a.md", &text),
        vec![
            "a.md:2: holds a personal home path".to_string(),
            "a.md:3: holds another project's name".to_string(),
            "a.md:4: holds another project's name".to_string(),
            "a.md:5: holds another project's name".to_string(),
            "a.md:6: holds another project's name".to_string(),
            "a.md:7: holds a personal home path".to_string(),
            "a.md:8: holds a personal home path".to_string(),
            "a.md:9: holds a personal home path".to_string()
        ]
    );
    assert!(forbidden_in("a.md", "/path/to/project and other-project\n").is_empty());
}
