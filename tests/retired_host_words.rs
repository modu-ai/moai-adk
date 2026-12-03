//! SPEC-20261122-remove-codex-shipped-text: what MoAI ships and shows names Claude Code and GLM
//! only. The scan reads named lists of files (no directory walk): the GitHub template manifest's
//! templates, the repository's own issue forms and label files, and the named paths of each landed
//! slice. A retired host word is `codex` anywhere, `omp` or `oh my pi` as a whole word, the Codex
//! entry spelling `$moai` followed by a space or a dash, and the OMP spelling `/skill:moai`. Each
//! later slice adds its own case when its files change.
mod common;
use moai_cli::labels_check::parse_axes;
use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// True when `word` stands alone: no ASCII letter or digit right before or after it.
fn whole_word(lower: &str, word: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut from = 0;
    while let Some(at) = lower[from..].find(word) {
        let start = from + at;
        let end = start + word.len();
        let before = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let after = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if before && after {
            return true;
        }
        from = start + 1;
    }
    false
}

/// True when the line holds a retired host word.
fn names_a_retired_host(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if lower.contains("codex") || whole_word(&lower, "omp") || lower.contains("oh my pi") {
        return true;
    }
    if line.contains("/skill:moai") {
        return true;
    }
    // The Codex entry spelling: `$moai project`, `$moai --mode-agent`. A shell variable such as
    // `$MOAI_LANGUAGE` (another case) or `"$moai"` (a quote follows) is not one.
    let mut from = 0;
    while let Some(at) = line[from..].find("$moai") {
        let end = from + at + "$moai".len();
        if matches!(line.as_bytes().get(end), Some(b' ') | Some(b'-')) {
            return true;
        }
        from = end;
    }
    false
}

/// Every `file:line: text` of `text` that names a retired host, except the lines `allowed` lists
/// for that file.
fn findings(rel: &str, text: &str, allowed: &[&str]) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| names_a_retired_host(line) && !allowed.contains(&line.trim()))
        .map(|(i, line)| format!("{rel}:{}: {}", i + 1, line.trim()))
        .collect()
}

fn scan(paths: &[String], allow: &[(&str, &str)]) -> Vec<String> {
    let mut out = Vec::new();
    for rel in paths {
        let allowed: Vec<&str> = allow
            .iter()
            .filter(|(p, _)| p == rel)
            .map(|(_, line)| *line)
            .collect();
        out.extend(findings(rel, &read(rel), &allowed));
    }
    out
}

/// The GitHub templates the product ships, from the template manifest, and the repository forms
/// they derive from.
fn github_forms() -> Vec<String> {
    let manifest: serde_json::Value =
        serde_json::from_str(&read("templates/github/manifest.json")).unwrap();
    let mut paths = Vec::new();
    for entry in manifest["files"].as_array().unwrap() {
        for key in ["template_path", "derived_from"] {
            if let Some(p) = entry[key].as_str() {
                assert!(root().join(p).is_file(), "the manifest names a missing {p}");
                if !paths.iter().any(|q: &String| q == p) {
                    paths.push(p.to_string());
                }
            }
        }
    }
    assert_eq!(
        paths.len(),
        13,
        "the manifest's templates and their sources: {paths:?}"
    );
    paths
}

/// AC-9: a planted word is reported with its file and line; look-alikes are not.
#[test]
fn a_planted_word_is_reported_with_file_and_line() {
    let text =
        "first line\n    - codex\nrun `$moai project` here\nOh My Pi\nOMP\n/skill:moai update\n";
    assert_eq!(
        findings("x.md", text, &[]),
        [
            "x.md:2: - codex",
            "x.md:3: run `$moai project` here",
            "x.md:4: Oh My Pi",
            "x.md:5: OMP",
            "x.md:6: /skill:moai update",
        ]
    );
    for clean in [
        "compose the prompt",
        "export $MOAI_LANGUAGE",
        "case \"$moai\" in",
        "a promptly omputer",
        "moai cc | moai glm",
    ] {
        assert!(findings("y.md", clean, &[]).is_empty(), "{clean}");
    }
    assert!(findings("z.md", "  - codex  ", &["- codex"]).is_empty());
}

/// AC-4: the issue forms and their product templates offer no Codex choice.
#[test]
fn github_forms_have_no_retired_host_words() {
    let paths = github_forms();
    let found = scan(&paths, &[]);
    assert!(found.is_empty(), "{found:#?}");
}

/// AC-5: `host:codex` is kept as a retired name under `not_used` in this repository's label list,
/// and the product label template offers no `host:codex` label.
#[test]
fn host_codex_is_retired_in_the_label_lists() {
    let axes = parse_axes(&read(".github/moai/labels.yml")).unwrap();
    assert!(axes.not_used.contains("host:codex"), "not_used");
    assert!(!axes.known.contains("host:codex"), "known");
    assert!(axes.known.contains("host:claude"), "host:claude");
    let template = read("templates/github/labels.yml");
    assert!(!template.contains("host:codex"), "template");
    assert!(
        template.contains("- name: host:claude"),
        "template host:claude"
    );
    let readme = read(".github/moai/README.md");
    assert!(findings(".github/moai/README.md", &readme, &[]).is_empty());
}

/// The current product docs, named one by one (no directory walk).
const PRODUCT_DOCS: [&str; 10] = [
    "docs/support-matrix.md",
    "docs/e2e-matrix.md",
    "docs/host-live-session-checklist.md",
    "docs/user-entry-draft.md",
    "docs/protocol-v1.md",
    "docs/agent-model-effort-inheritance.md",
    "docs/llms.txt",
    "docs/zcode-support.md",
    "docs/lane-loop-contract.md",
    "docs/agents-md-maintenance.md",
];

/// AC-6: the named product docs hold no retired host word outside the allow-list.
#[test]
fn product_docs_have_no_retired_host_words() {
    // (path, line substring): a line that keeps a retired word on purpose.
    const ALLOW: [(&str, &str); 1] = [
        // The verbatim quote of the user's platform decision of 2026-11-17 (dated history); it
        // picks the platforms, not the hosts.
        (
            "docs/support-matrix.md",
            "claude code, codex에서 지원하는 환경으로 동일하게 지원하자.",
        ),
    ];
    for (rel, part) in ALLOW {
        assert!(
            read(rel).contains(part),
            "stale allow-list entry {rel}: {part}"
        );
    }
    let mut found = Vec::new();
    for rel in PRODUCT_DOCS {
        found.extend(
            findings(rel, &read(rel), &[])
                .into_iter()
                .filter(|f| !ALLOW.iter().any(|(p, part)| *p == rel && f.contains(part))),
        );
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// The shipped bundle packs, named one by one (no directory walk): the agent
/// profiles and skill documents embedded into the binary by `build.rs`.
const BUNDLE_PACKS: [&str; 5] = [
    "templates/bundle-packs/.claude/agents/moai/manager-git.md",
    "templates/bundle-packs/.claude/agents/moai/super-advisor.md",
    "templates/bundle-packs/.claude/skills/moai-domain-html-report/SKILL.md",
    "templates/bundle-packs/.claude/skills/moai-domain-html-report/references/artifact-contract.md",
    "templates/bundle-packs/.claude/skills/moai-ref-cross-model-audit/SKILL.md",
];

/// The shipped bundle packs hold no retired host word.
#[test]
fn bundle_packs_have_no_retired_host_words() {
    let mut found = Vec::new();
    for rel in BUNDLE_PACKS {
        found.extend(findings(rel, &read(rel), &[]));
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// AC-7: the files that exist only for Codex or OMP are gone.
#[test]
fn codex_only_files_are_absent() {
    let rel = "docs/codex-adapter-contract.md";
    assert!(
        fs::symlink_metadata(root().join(rel)).is_err(),
        "{rel} still exists"
    );
}

/// AC-11: the error-kind table samples the messages of the hooks commands as they are now: no
/// removed Codex hook file and no retired host in the host message.
#[test]
fn the_error_table_holds_no_removed_hook_adapter_message() {
    let table = read("src/contract.rs");
    for gone in [".codex/hooks.json", "must be claude, codex or omp"] {
        assert!(!table.contains(gone), "src/contract.rs still holds {gone}");
    }
    assert!(table.contains("\"unknown hook host; must be claude\""));
}

/// AC-8: the repository tracks no file under its own `.codex` folder: the committed tree has no
/// `.codex` entry (a tracked file would give it one). A local untracked `.codex` does not count.
/// `ls-tree` answers an absent entry with success and no line, so a git failure fails the test
/// instead of passing it.
#[test]
fn the_repository_tracks_no_codex_folder() {
    let out = common::git::git_raw(&root(), &["ls-tree", "--name-only", "HEAD", "--", ".codex"]);
    if let Err(why) = codex_entry_verdict(out.success, &out.stdout, &out.stderr) {
        panic!("{why}");
    }
}

/// The verdict of the `.codex` check on one `git ls-tree` answer: only a successful run with no
/// line passes. A failed run (a broken repository, a missing `git`) is not "no such entry".
fn codex_entry_verdict(success: bool, stdout: &str, stderr: &str) -> Result<(), String> {
    if !success {
        return Err(format!("git ls-tree failed: {stderr}"));
    }
    if stdout.trim().is_empty() {
        Ok(())
    } else {
        Err(format!("HEAD tracks .codex: {stdout}"))
    }
}

#[test]
fn a_failed_git_run_fails_the_codex_check() {
    let verdict = codex_entry_verdict(false, "", "fatal: not a git repository");
    let why = verdict.expect_err("a failed git run must not pass the check");
    assert!(why.contains("git ls-tree failed"), "{why}");
    assert!(why.contains("not a git repository"), "{why}");
}

#[test]
fn an_empty_successful_answer_passes_and_a_listed_entry_fails_the_codex_check() {
    assert_eq!(codex_entry_verdict(true, "", ""), Ok(()));
    assert_eq!(codex_entry_verdict(true, "\n", ""), Ok(()));
    let why = codex_entry_verdict(true, ".codex\n", "").expect_err("a listed entry fails");
    assert!(why.contains("HEAD tracks .codex"), "{why}");
}
