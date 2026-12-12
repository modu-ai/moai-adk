//! A translated page of the documentation site links only within its own language.
//!
//! The site serves English at `/` and Korean, Japanese and Simplified Chinese under `/ko/`,
//! `/ja/` and `/zh/`. A site-internal link in a translated page that keeps the English path
//! (`/start/install/`) opens the English page, so a reader who chose a language is thrown out of
//! it by every link. These tests read the checked-in pages and name each link that leaves its
//! language or points at a page that does not exist in it. The checker works on text, so its
//! own fixtures pin both sides of the rule without touching the pages.

use std::fs;
use std::path::{Path, PathBuf};

/// The translated languages of the site and the folder each one lives in.
const LANGUAGES: [&str; 3] = ["ko", "ja", "zh"];

/// The folder that holds every page of the site.
fn content_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("docs-site/src/content/docs")
}

/// Every Markdown page below `dir`, sorted.
fn pages_below(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// The site-internal links of a page, with their 1-based lines: a Markdown inline link, an HTML
/// `href`, and a front matter `link:` (the buttons of a landing page). Fenced code is skipped,
/// and so is a link that does not start with one `/` (an address, an anchor, a relative path to
/// an asset).
fn site_links(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut fenced = false;
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut targets: Vec<&str> = Vec::new();
        for opening in ["](", "href=\"", "href='"] {
            for target in line.split(opening).skip(1) {
                targets.push(target.split([')', '"', '\'', ' ']).next().unwrap_or(""));
            }
        }
        if let Some(value) = line.trim_start().strip_prefix("link:") {
            targets.push(value.trim());
        }
        for target in targets {
            if target.starts_with('/') && !target.starts_with("//") {
                out.push((index + 1, target.to_string()));
            }
        }
    }
    out
}

/// The page file a site link names inside `content`, or `None` when the link is not a page of
/// that folder: the path without its `#fragment` and `?query`, as `<path>.md` or
/// `<path>/index.md`.
fn page_of(content: &Path, link: &str) -> Option<PathBuf> {
    let path = link.split(['#', '?']).next()?.trim_matches('/');
    let direct = content.join(format!("{path}.md"));
    let index = content.join(path).join("index.md");
    [direct, index].into_iter().find(|p| p.is_file())
}

/// What is wrong with the links of one page of `lang`: each link that does not start with
/// `/<lang>/` (or is exactly `/<lang>/`), and each one that starts so but names no page.
fn problems(content: &Path, lang: &str, text: &str) -> Vec<String> {
    let own = format!("/{lang}/");
    site_links(text)
        .into_iter()
        .filter_map(|(line, link)| {
            if !link.starts_with(&own) {
                Some(format!("line {line}: {link} leaves the {lang} pages"))
            } else if page_of(content, &link).is_none() {
                Some(format!("line {line}: {link} names no page"))
            } else {
                None
            }
        })
        .collect()
}

/// A folder with the pages `names` (each `<path>.md`), as the site's content folder would hold.
fn fixture(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().unwrap();
    for name in names {
        let file = dir.path().join(format!("{name}.md"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "page\n").unwrap();
    }
    dir
}

#[test]
fn every_site_link_of_a_translated_page_stays_in_its_language() {
    let content = content_dir();
    let mut bad = Vec::new();
    let mut checked = 0;
    for lang in LANGUAGES {
        for page in pages_below(&content.join(lang)) {
            let text = fs::read_to_string(&page).unwrap();
            checked += site_links(&text).len();
            for problem in problems(&content, lang, &text) {
                bad.push(format!(
                    "{}: {problem}",
                    page.strip_prefix(&content).unwrap().display()
                ));
            }
        }
    }
    assert!(
        checked > 90,
        "the scan finds only {checked} site links: the pages moved?"
    );
    assert!(
        bad.is_empty(),
        "a translated page links outside its language (write the link as /<lang>/…, e.g. \
         /ko/start/install/): {bad:#?}"
    );
}

#[test]
fn a_link_that_keeps_the_english_path_is_named() {
    let dir = fixture(&["ko/start/install", "ko/index", "start/install"]);
    let page = "see [install](/start/install/) and [ok](/ko/start/install/#top)\n\
                and <a href=\"/start/install/\">x</a>\n";
    let bad = problems(dir.path(), "ko", page);
    assert_eq!(
        bad,
        [
            "line 1: /start/install/ leaves the ko pages",
            "line 2: /start/install/ leaves the ko pages",
        ]
    );
}

#[test]
fn another_translated_language_is_a_foreign_path_too() {
    let dir = fixture(&["ko/start/install", "ja/start/install"]);
    let bad = problems(dir.path(), "ko", "[ja](/ja/start/install/)\n");
    assert_eq!(bad, ["line 1: /ja/start/install/ leaves the ko pages"]);
}

#[test]
fn a_link_into_the_language_must_name_a_page() {
    let dir = fixture(&["ko/start/install", "ko/index"]);
    let page = "[a](/ko/start/install/) [b](/ko/) [c](/ko/start/nowhere/)\n";
    assert_eq!(
        problems(dir.path(), "ko", page),
        ["line 1: /ko/start/nowhere/ names no page"]
    );
}

#[test]
fn a_landing_button_link_is_read_from_the_front_matter() {
    let dir = fixture(&["ko/start/install"]);
    let page = "---\nhero:\n  actions:\n    - text: go\n      link: /start/install/\n---\n";
    assert_eq!(
        problems(dir.path(), "ko", page),
        ["line 5: /start/install/ leaves the ko pages"]
    );
}

#[test]
fn addresses_assets_anchors_and_fenced_code_are_not_site_links() {
    let page = "[a](https://adk.mo.ai.kr/start/install/) [b](../../assets/x.png) [c](#top)\n\
                [d](//cdn.example/x)\n```\n[e](/start/install/)\n```\n";
    assert!(site_links(page).is_empty(), "{:?}", site_links(page));
}
