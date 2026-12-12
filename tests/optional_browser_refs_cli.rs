//! The two browser bundle references are withdrawn (SPEC-20261204-browser-support): the packs
//! name neither of them and their shipped folders are gone. The checked-in tree is read; no
//! process is started.

use std::{fs, path::Path};

const PACKS: &str = "templates/bundle-packs/packs.json";
const SKILLS: &str = "templates/bundle-packs/.claude/skills";
const WITHDRAWN: [&str; 2] = ["moai-ref-aside-browser", "moai-ref-ego-browser"];

fn repo_bytes(rel: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn the_withdrawn_browser_references_are_gone() {
    let packs = String::from_utf8(repo_bytes(PACKS)).unwrap_or_else(|e| panic!("{PACKS}: {e}"));
    for name in WITHDRAWN {
        assert!(
            !packs.contains(name),
            "{PACKS} still names the withdrawn reference `{name}`"
        );
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(SKILLS)
            .join(name);
        assert!(
            !folder.exists(),
            "the withdrawn reference folder {} still exists",
            folder.display()
        );
    }
}

#[test]
fn the_withdrawn_reference_skills_are_not_shipped_anywhere() {
    // The withdrawal covers the whole pack tree, not only the two known folders.
    for name in WITHDRAWN {
        let needle = format!("{name}/SKILL.md");
        let found = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(SKILLS))
            .expect("the shipped skills folder")
            .filter_map(|e| e.ok())
            .any(|e| e.path().join("SKILL.md").is_file() && e.file_name() == name);
        assert!(!found, "{SKILLS} still ships `{needle}`");
    }
}
