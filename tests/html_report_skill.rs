//! SPEC-20261207-html-report-in-moai: the html report rules and templates live in one reference
//! of the moai skill (`skills/moai/references/report`), and the separate report skill, its bundle
//! pack copy and the entry text that sends a report request there are pinned here. The first four
//! tests read a fixed list of the eleven package files and walk no folder: the files, their size
//! cap and the withdrawn Go-era text (AC-1), the html head fonts and the mustache braces of the
//! six templates, the artifact page text and the delivery order of `report.md`. The last four
//! tests pin the entry text of `skills/moai/SKILL.md` (AC-2), the removed folders and the one
//! skill left under `skills/` (AC-3) and the bundle pack text (AC-4).

use std::fs;
use std::path::Path;

use moai_cli::home_root::MOAI_DIR;

const DIR: &str = "skills/moai/references/report";
const ENTRY: &str = "report.md";
/// The one cap a package file has (SPEC-20261207-html-report-in-moai REQ-1).
const FILE_CAP: u64 = 65_536;
const REFERENCES: [&str; 4] = [
    "artifact-contract.md",
    "craft-fundamentals.md",
    "design-tokens.md",
    "fonts.md",
];
const TEMPLATES: [&str; 6] = ["status", "incident", "plan", "explainer", "financial", "pr"];

const PRETENDARD: &str = r#"<link rel="stylesheet" href="https://cdn.jsdelivr.net/gh/orioncactus/pretendard@v1.3.9/dist/web/static/pretendard.css">"#;
const MONO: &str = r#"<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500&display=swap">"#;
const MERMAID: &str = "https://cdn.jsdelivr.net/npm/mermaid@11.4.1/dist/mermaid.min.js";

/// The eleven package files, relative to the report reference folder.
fn skill_files() -> Vec<String> {
    let mut files = vec![ENTRY.to_string()];
    files.extend(REFERENCES.iter().map(|r| r.to_string()));
    files.extend(template_files());
    files
}

fn template_files() -> Vec<String> {
    TEMPLATES
        .iter()
        .map(|t| format!("templates/{t}.html.mustache"))
        .collect()
}

fn read(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(DIR).join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{DIR}/{rel}: {e}"))
}

/// The reports folder under the state folder, spelled through the resolver's name.
fn reports_dir() -> String {
    format!("{MOAI_DIR}/reports/")
}

/// Byte offsets of `<state folder>/reports/` that are not the user-level one under `~/`: a
/// report folder inside the project.
fn project_report_paths(text: &str) -> Vec<usize> {
    text.match_indices(reports_dir().as_str())
        .map(|(i, _)| i)
        .filter(|&i| !text[..i].ends_with("~/"))
        .collect()
}

fn is_html_field(name: &str) -> bool {
    name.ends_with("_html") || name == "diagram_svg"
}

/// Every mustache tag whose braces do not fit its field: an HTML field (`*_html`,
/// `diagram_svg`) needs three braces, every other field two. Section tags (`#`, `/`, `^`),
/// comments (`!`) and partials (`>`) are not fields; `{{&x}}` is refused (use three braces).
fn brace_errors(text: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        if let Some(inner) = after.strip_prefix('{') {
            let end = inner
                .find("}}}")
                .unwrap_or_else(|| panic!("unclosed three-brace tag: {inner:.20}"));
            let name = inner[..end].trim();
            if !is_html_field(name) {
                errors.push(format!("three braces on a text field: {name}"));
            }
            rest = &inner[end + 3..];
        } else {
            let end = after
                .find("}}")
                .unwrap_or_else(|| panic!("unclosed tag: {after:.20}"));
            let name = after[..end].trim();
            if name.starts_with('&') {
                errors.push(format!("`&` tag, use three braces: {name}"));
            } else if !name.starts_with(['#', '/', '^', '!', '>']) && is_html_field(name) {
                errors.push(format!("two braces on an HTML field: {name}"));
            }
            rest = &after[end + 2..];
        }
    }
    errors
}

/// The `## Delivery` section of report.md, up to the next `## ` heading.
fn delivery_section(skill: &str) -> &str {
    let start = skill
        .find("\n## Delivery\n")
        .expect("report.md has a `## Delivery` section");
    let body = &skill[start + 1..];
    let end = body[3..].find("\n## ").map_or(body.len(), |i| i + 3);
    &body[..end]
}

#[test]
fn the_moai_skill_carries_the_report_reference_with_no_go_era_text() {
    // The project-folder matcher in both directions.
    let reports = reports_dir();
    assert!(project_report_paths(&format!("in `~/{reports}moai-adk/`")).is_empty());
    assert_eq!(
        project_report_paths(&format!("write `{reports}x.md`")),
        vec![7]
    );
    assert_eq!(project_report_paths(&format!("`$HOME/{reports}`")).len(), 1);

    for rel in skill_files() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(DIR).join(&rel);
        assert!(path.is_file(), "{DIR}/{rel} is missing");
        let size = fs::metadata(&path).expect("metadata").len();
        assert!(
            size <= FILE_CAP,
            "{DIR}/{rel} is {size} bytes, over {FILE_CAP}"
        );
    }

    // The entry is a reference page, not a skill: no frontmatter, a title first.
    let entry = read(ENTRY);
    assert!(
        entry.starts_with("# "),
        "{ENTRY} starts with a title, not frontmatter"
    );
    assert!(
        !entry.contains("user-invocable"),
        "{ENTRY} still talks about being a skill"
    );

    for rel in skill_files() {
        let text = read(&rel);
        for word in [
            "report.yaml",
            "report.format",
            "Codex",
            "skill-routing doctrine",
            "moai-domain-",
        ] {
            assert!(!text.contains(word), "{rel} still names `{word}`");
        }
        assert_eq!(
            project_report_paths(&text),
            Vec::<usize>::new(),
            "{rel} names a report folder inside the project"
        );
    }
}

#[test]
fn the_html_head_loads_pretendard_and_html_fields_use_three_braces() {
    // The brace checker in both directions.
    assert!(brace_errors("{{{tldr_html}}} {{{diagram_svg}}} {{title}} {{.}}").is_empty());
    assert!(brace_errors("{{#callout_html}}x{{/callout_html}} {{^met}}y{{/met}}").is_empty());
    assert_eq!(brace_errors("<p>{{tldr_html}}</p>").len(), 1);
    assert_eq!(brace_errors("{{diagram_svg}}").len(), 1);
    assert_eq!(brace_errors("<li>{{{.}}}</li>").len(), 1);
    assert_eq!(brace_errors("{{{title}}} {{&body}}").len(), 2);

    for rel in template_files() {
        let text = read(&rel);
        let head = &text[..text
            .find("</head>")
            .unwrap_or_else(|| panic!("{rel}: no </head>"))];
        assert!(head.contains(PRETENDARD), "{rel}: no Pretendard link");
        assert!(head.contains(MONO), "{rel}: no JetBrains Mono link");
        assert!(
            head.contains(r#"<html lang="{{lang}}">"#),
            "{rel}: lang is not filled"
        );
        assert!(
            head.contains("<title>{{title}}</title>"),
            "{rel}: the title is not a name"
        );
        assert!(!text.contains("Noto"), "{rel} names a Noto font");
        assert!(
            !text.contains("artifact:begin"),
            "{rel} keeps the artifact block"
        );
        assert_eq!(brace_errors(&text), Vec::<String>::new(), "{rel}");
    }

    let skill = read(ENTRY);
    assert!(
        skill.contains(MERMAID),
        "report.md names the exact mermaid script"
    );
    assert!(
        skill.contains("mmd-fallback"),
        "report.md names the visible fallback"
    );
    assert!(
        !skill.contains("mermaid@11/"),
        "report.md keeps a version range"
    );
}

#[test]
fn the_artifact_text_names_google_fonts_noto_by_language_and_pre_mermaid() {
    let text = read("artifact-contract.md");
    for name in [
        "fonts.googleapis.com",
        "fonts.gstatic.com",
        "Noto Sans KR",
        "Noto Sans JP",
        "Noto Sans SC",
        "Noto Sans TC",
    ] {
        assert!(
            text.contains(name),
            "artifact-contract.md does not name {name}"
        );
    }
    assert!(
        text.contains(r#"pre class="mermaid""#) || text.contains("pre.mermaid"),
        "artifact-contract.md does not name pre.mermaid"
    );
    assert!(
        !text.contains("cdn.jsdelivr.net/gh/orioncactus"),
        "artifact-contract.md names the Pretendard stylesheet"
    );
    assert!(
        !text.contains("mermaid.min.js"),
        "artifact-contract.md names a mermaid script"
    );
}

#[test]
fn the_delivery_section_follows_the_report_rule() {
    let skill = read(ENTRY);
    let delivery = delivery_section(&skill);
    let steps = [
        "**The md record.**",
        "**The html beside it.**",
        "**The Artifact publish, once.**",
        "**The refusal line.**",
    ];
    let mut last = 0;
    for step in steps {
        let at = delivery
            .find(step)
            .unwrap_or_else(|| panic!("the delivery section does not name {step}"));
        assert!(at >= last, "{step} is out of order");
        last = at;
    }
    assert!(
        delivery.contains(&format!("~/{}", reports_dir())),
        "{delivery}"
    );
    // Every `references/...` file report.md points to ships in the moai skill.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills");
    // A path with a `<placeholder>` is a pattern, not a file.
    let named: Vec<&str> = skill
        .match_indices("`references/")
        .filter_map(|(i, _)| skill[i + 1..].split('`').next())
        .filter(|rel| !rel.contains('<'))
        .collect();
    assert!(
        named.contains(&"references/report/artifact-contract.md"),
        "{named:?}"
    );
    for rel in named {
        let path = root.join("moai").join(rel);
        let ships = if rel.ends_with('/') {
            path.is_dir()
        } else {
            path.is_file()
        };
        assert!(
            ships,
            "report.md points to {rel}, which the moai skill does not hold"
        );
    }
    assert!(
        !skill.contains("xdg-open"),
        "report.md still opens a browser"
    );
}

fn repo(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// The text of `skills/moai/SKILL.md` without its frontmatter, and the frontmatter alone.
fn moai_skill() -> (String, String) {
    let text = fs::read_to_string(repo("skills/moai/SKILL.md")).expect("skills/moai/SKILL.md");
    let end = text[4..].find("\n---\n").expect("frontmatter is closed") + 4;
    (text[4..end].to_string(), text[end + 5..].to_string())
}

#[test]
fn report_entry_the_moai_skill_sends_an_artifact_or_html_report_request_to_the_reference() {
    let (frontmatter, body) = moai_skill();
    let description = frontmatter
        .lines()
        .find(|l| l.starts_with("description:"))
        .expect("the skill has a description");
    for word in ["artifact", "html report"] {
        assert!(
            description.to_lowercase().contains(word),
            "the moai description does not name `{word}`: {description}"
        );
    }
    // The start order names the reference (as `report/report.md` of the references folder, so the
    // body keeps its four start-order paths) and the three words a person types for a report.
    assert!(
        body.contains("`report/report.md`") && body.contains("references folder"),
        "SKILL.md does not name the report reference"
    );
    for word in ["아티팩트", "html 보고서", "HTML report"] {
        assert!(body.contains(word), "SKILL.md does not name `{word}`");
    }
    assert!(
        repo("skills/moai/references/report/report.md").is_file(),
        "the reference SKILL.md names is missing"
    );
    // The report is no route of its own: the entry text sends the request (SPEC D-3).
    let routes = fs::read_to_string(repo("skills/moai/references/routes.json")).expect("routes");
    assert!(
        !routes.to_lowercase().contains("report"),
        "routes.json names a report route"
    );
}

#[test]
fn report_removed_the_separate_skill_and_the_bundle_pack_copy_are_gone() {
    for gone in [
        "skills/moai-html-report",
        "templates/bundle-packs/.claude/skills/moai-domain-html-report",
        "src/update/extra_skill.rs",
    ] {
        assert!(!repo(gone).exists(), "{gone} still exists");
    }
    let packs = fs::read_to_string(repo("templates/bundle-packs/packs.json")).expect("packs.json");
    for name in ["moai-html-report", "moai-domain-html-report"] {
        assert!(!packs.contains(name), "packs.json still names {name}");
    }
}

/// Moved here from the Python dist include check (the user's pick U-1 of the SPEC): everything
/// under `skills/` ships, and it is the moai skill package alone, with its `SKILL.md`.
#[test]
fn report_removed_the_skills_folder_holds_the_moai_skill_package_alone() {
    let mut names: Vec<String> = fs::read_dir(repo("skills"))
        .expect("skills folder")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["moai"], "{names:?}");
    assert!(
        repo("skills/moai/SKILL.md").is_file(),
        "skills/moai/SKILL.md is missing"
    );
}

#[test]
fn report_pack_text_no_pack_file_names_the_removed_skill_and_siblings_name_the_reference() {
    let root = repo("templates/bundle-packs");
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("read_dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(text) = fs::read_to_string(&path) {
                assert!(
                    !text.contains("moai-domain-html-report"),
                    "{} names moai-domain-html-report",
                    path.display()
                );
            }
        }
    }
    for rel in [
        "templates/bundle-packs/.claude/skills/moai-domain-design-dna/SKILL.md",
        "templates/bundle-packs/.claude/skills/moai-domain-svg-infographic/SKILL.md",
    ] {
        let text = fs::read_to_string(repo(rel)).expect(rel);
        assert!(
            text.contains("references/report/report.md"),
            "{rel} does not name the moai report reference"
        );
    }
}
