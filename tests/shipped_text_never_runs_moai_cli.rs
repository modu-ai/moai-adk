//! SPEC-20261127-installed-binary-name-moai AC-10 (REQ-10, REQ-11, D-6): the shipped texts name
//! `moai` as the command to run and never `moai-cli`. The scan reads the skill and agent texts,
//! the templates, `install/README.md`, `README*.md`, `src/help.rs` and the help goldens. A line
//! may still spell `moai-cli` where it names the earlier file as history, as an asset name or as
//! a path to report, and each such place is a row of the allow list with its reason. A row names
//! the phrase it allows: the phrase is taken out of the line and any `moai-cli` left over is a
//! finding, so a command added to an allowed line is not hidden by the row. The state folder name
//! is taken out first (it holds the same letters). The checks sit in one test so the verify
//! command of the SPEC counts one passing test.
//!
//! SPEC-20261129-retire-moai-cli-name AC-3 (REQ-2, REQ-3, D-4, D-8): the living guides listed in
//! `GUIDES` are read too, but only for command forms: `moai-cli` followed by a word, a `<…>`
//! placeholder or an option, `--bin moai-cli`, and a built binary under `debug/` or `release/`.
//! Their paths and history keep the old name; a command form that records an earlier run, or the
//! version signature line, is an allow list row.
//!
//! SPEC-20261129-retire-moai-cli-name AC-4 and AC-8: the Cargo manifest and the build tools name
//! `moai` (`cargo_names_are_moai`, `build_tools_name_moai`).

use std::fs;
use std::path::{Path, PathBuf};

const ALLOW: &str = "tests/fixtures/shipped_text_moai_cli/allow.tsv";
const WORD: &str = "moai-cli";

/// One allowed phrase of one file, with the reason it is allowed.
struct Row {
    path: String,
    phrase: String,
    reason: String,
}

fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() != 3 {
            return Err(format!(
                "allow list line {}: want path, phrase, reason",
                n + 1
            ));
        }
        let (path, phrase, reason) = (cols[0].trim(), cols[1], cols[2].trim());
        if !phrase.contains(WORD) {
            return Err(format!(
                "allow list line {}: the phrase must contain the word it allows",
                n + 1
            ));
        }
        if reason.chars().count() < 20 {
            return Err(format!(
                "allow list line {}: the reason is missing or too short to say why",
                n + 1
            ));
        }
        rows.push(Row {
            path: path.to_string(),
            phrase: phrase.to_string(),
            reason: reason.to_string(),
        });
    }
    Ok(rows)
}

/// The guides a person reads and follows today (D-4). The other documents keep the name they were
/// written with.
const GUIDES: [&str; 12] = [
    "SECURITY.md",
    "docs/ci-rc-ci-spec.md",
    "docs/claude-owned-update.md",
    "docs/e2e-matrix.md",
    "docs/hooks-generation.md",
    "docs/local-rc1-kit.md",
    "docs/release-attestation.md",
    "docs/release-checklist.md",
    "docs/release-notes/2026.11.0-rc.1.md",
    "docs/rust-product-path.md",
    "docs/support-matrix.md",
    "docs/user-entry-draft.md",
];

/// The workflows, scripts and scan list that build or run the executable
/// (SPEC-20261129-retire-moai-cli-name AC-8).
const BUILD_TOOLS: [&str; 7] = [
    ".github/workflows/release.yml",
    ".github/workflows/ci.yml",
    "tools/self_check.sh",
    "tools/smoke/run.sh",
    "scripts/benchmark.sh",
    "tools/local-rc1-isolation.sh",
    "tools/repo_scans.json",
];

/// `line` of `path` after each allowed phrase of that file and the state folder name are taken
/// out. `used` marks the rows that matched.
fn remaining(path: &str, line: &str, rows: &[Row], used: &mut [bool]) -> String {
    let mut rest = line.to_string();
    for (i, row) in rows.iter().enumerate() {
        if row.path == path && rest.contains(&row.phrase) {
            rest = rest.replace(&row.phrase, "");
            used[i] = true;
        }
    }
    rest.replace(moai_cli::HOME_STATE_DIR, "")
}

/// Whether `line` of `path` still spells the word.
fn leftover(path: &str, line: &str, rows: &[Row], used: &mut [bool]) -> bool {
    remaining(path, line, rows, used).contains(WORD)
}

/// Whether `text` writes the word as something to run (D-8). A `<…>` placeholder stands for a
/// subcommand, so it counts as an argument too.
fn command_form(text: &str) -> bool {
    text.match_indices(WORD).any(|(at, _)| {
        let before = &text[..at];
        let built = ["--bin ", "--package ", "-p ", "debug/", "release/"]
            .iter()
            .any(|p| before.ends_with(p));
        let argument = text[at + WORD.len()..].strip_prefix(' ').is_some_and(|a| {
            a.starts_with(|c: char| c.is_ascii_lowercase() || c == '-' || c == '<')
        });
        built || argument
    })
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The files the scan reads, as repository-relative paths with `/`.
fn scanned() -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else if let Ok(rel) = path.strip_prefix(base) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let base = root();
    let mut out = Vec::new();
    for dir in ["skills", "agents", "templates"] {
        walk(&base.join(dir), &base, &mut out);
    }
    for file in ["install/README.md", "src/help.rs"] {
        out.push(file.to_string());
    }
    for dir in [".", "tests/fixtures/help"] {
        if let Ok(entries) = fs::read_dir(base.join(dir)) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let wanted = if dir == "." {
                    name.starts_with("README") && name.ends_with(".md")
                } else {
                    name.ends_with(".txt")
                };
                if wanted && entry.path().is_file() {
                    out.push(if dir == "." {
                        name
                    } else {
                        format!("{dir}/{name}")
                    });
                }
            }
        }
    }
    out.sort();
    out
}

// SPEC-20261129-retire-moai-cli-name AC-4 (REQ-4): one package and one binary, both `moai`.
#[test]
fn cargo_names_are_moai() {
    let manifest: toml_edit::DocumentMut = fs::read_to_string(root().join("Cargo.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let text = |item: Option<&toml_edit::Item>| item.and_then(|i| i.as_str()).map(str::to_string);
    let package = manifest.get("package");
    assert_eq!(
        text(package.and_then(|p| p.get("name"))).as_deref(),
        Some("moai"),
        "the package name"
    );
    let bins: Vec<(Option<String>, Option<String>)> = manifest
        .get("bin")
        .and_then(|b| b.as_array_of_tables())
        .into_iter()
        .flatten()
        .map(|b| (text(b.get("name")), text(b.get("path"))))
        .collect();
    assert_eq!(
        bins,
        [(Some("moai".to_string()), Some("src/main.rs".to_string()))],
        "the one binary target"
    );
    // The library keeps its name until slice C moves the crate path.
    let lib = manifest.get("lib");
    assert_eq!(
        text(lib.and_then(|l| l.get("name"))).as_deref(),
        Some("moai_cli"),
        "the library name"
    );
    // Cargo makes a binary of its own from each file of `src/bin`.
    let extra: Vec<PathBuf> = fs::read_dir(root().join("src/bin"))
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(extra.is_empty(), "src/bin holds {extra:?}");
}

// SPEC-20261129-retire-moai-cli-name AC-8: no build tool builds or runs the earlier name.
#[test]
fn build_tools_name_moai() {
    let mut findings = Vec::new();
    for rel in BUILD_TOOLS {
        let text = fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        for (n, line) in text.lines().enumerate() {
            if command_form(&line.replace(moai_cli::HOME_STATE_DIR, "")) {
                findings.push(format!("{rel}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        findings.is_empty(),
        "a build tool builds or runs `{WORD}`:\n{}",
        findings.join("\n")
    );
}

#[test]
fn shipped_text_never_runs_moai_cli() {
    // The matcher on made-up lines: a command is a finding, an allowed phrase is not, a command
    // beside an allowed phrase still is, and the state folder name alone is not.
    let fake = parse("a.md\tthe earlier `moai-cli` link\tnames the earlier file as history, never as a command\n")
        .unwrap();
    let mut used = vec![false];
    assert!(leftover(
        "a.md",
        "run `moai-cli update` now",
        &fake,
        &mut used
    ));
    assert!(!used[0]);
    assert!(!leftover(
        "a.md",
        "the earlier `moai-cli` link stays",
        &fake,
        &mut used
    ));
    assert!(used[0]);
    assert!(leftover(
        "a.md",
        "run `moai-cli` and the earlier `moai-cli` link stays",
        &fake,
        &mut used
    ));
    assert!(leftover(
        "b.md",
        "the earlier `moai-cli` link stays",
        &fake,
        &mut used
    ));
    let state_line = format!("keeps {}/path", moai_cli::HOME_STATE_DIR);
    assert!(!leftover("a.md", &state_line, &fake, &mut used));
    assert!(parse("a.md\tthe `moai-cli` link\tshort\n").is_err());
    assert!(
        parse("a.md\tno word here\tnames the earlier file as history, never as a command\n")
            .is_err()
    );
    assert!(parse("a.md\tonly two columns\n").is_err());

    // The guide matcher: each command form is found; a path, a test id and a mention are not.
    for found in [
        "run `moai-cli update-plan <H>`",
        "operations answer as `moai-cli <subcommand>`",
        "`moai-cli --version`",
        "cargo build --bin moai-cli",
        "cargo build -p moai-cli",
        "BIN=target/release/moai-cli",
        "${CARGO_TARGET_DIR:-target}/debug/moai-cli",
    ] {
        assert!(command_form(found), "a command form: {found}");
    }
    for free in [
        "the earlier file `moai-cli` stays",
        "`moai-cli` 를 지우지 않아요",
        "path/moai-cli",
        "PASS moai-cli::lib_test",
        "moai-cli 2026.11.0-rc.1",
    ] {
        assert!(!command_form(free), "not a command form: {free}");
    }
    assert!(!command_form(&state_line));

    // The repository.
    let rows = parse(&fs::read_to_string(root().join(ALLOW)).expect("the allow list")).unwrap();
    let mut used = vec![false; rows.len()];
    let mut findings = Vec::new();
    for rel in scanned() {
        let Ok(text) = fs::read_to_string(root().join(&rel)) else {
            continue;
        };
        for (n, line) in text.lines().enumerate() {
            if leftover(&rel, line, &rows, &mut used) {
                findings.push(format!("{rel}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        findings.is_empty(),
        "a shipped text names `{WORD}` outside the allow list ({ALLOW}):\n{}",
        findings.join("\n")
    );
    let mut commands = Vec::new();
    for rel in GUIDES {
        let text = fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        for (n, line) in text.lines().enumerate() {
            if command_form(&remaining(rel, line, &rows, &mut used)) {
                commands.push(format!("{rel}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        commands.is_empty(),
        "a living guide runs `{WORD}` outside the allow list ({ALLOW}):\n{}",
        commands.join("\n")
    );
    let stale: Vec<String> = rows
        .iter()
        .zip(&used)
        .filter(|(_, hit)| !**hit)
        .map(|(row, _)| format!("{}: {}", row.path, row.phrase))
        .collect();
    assert!(
        stale.is_empty(),
        "allow list rows that match no line (remove them):\n{}",
        stale.join("\n")
    );
    assert!(rows.iter().all(|r| !r.reason.is_empty()));

    // D-6: when `moai --version` does not answer with the Rust signature, the skill reports the
    // block and stops; it gives no other command to run.
    let skill = fs::read_to_string(root().join("skills/moai/SKILL.md")).unwrap();
    let line = skill
        .lines()
        .find(|l| l.contains("`moai --version`"))
        .expect("the skill's version check line");
    assert!(
        line.contains("blocked") && line.contains("stop"),
        "the skill reports the block and stops: {line}"
    );
    assert!(
        !line.contains("instead") && !line.contains("use `moai-cli`"),
        "the skill names no other command to run: {line}"
    );
}
