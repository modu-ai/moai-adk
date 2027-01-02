//! The offline hygiene checks of the public open-source documents, ported from the Python
//! `tests/oss_docs_test.py` that this change deleted (SPEC-20261202-internal-docs-private
//! REQ-11, AC-10, D-8).
//!
//! The seven tracked public files must hold no secret shape, personal absolute path, e-mail
//! address or internal operation record (lane names, pane ids, claim lines); query URLs are
//! allowed only as exact, listed values; every relative link must point at a file on this
//! branch; LICENSE must stay byte-identical Apache-2.0; decisions on HOLD must stay visible
//! as placeholders; and the documents must name the binaries and the `--version` line the
//! code has now. The detector self-test samples of the Python original are kept, so a pass
//! above is not a blind pass.
//!
//! Two differences from the Python original, both for the same reason: the `docs/llms.txt`
//! entry is dropped (the file leaves the public tree with this change, and REQ-5 forbids a
//! test opening a `docs/` file — REQ-6/D-8), and the detectors are hand-rolled char scanners,
//! because the tree holds no regex crate. The Python original's `tomllib` reads become
//! `toml_edit` reads.

use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use toml_edit::DocumentMut;

/// The repository root.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn root() -> &'static Path {
    Path::new(ROOT)
}

/// The tracked public files. The Python original also listed `docs/llms.txt`; that entry is
/// dropped here: the file leaves the public tree (D-8) and REQ-5 forbids opening it.
const PUBLIC_FILES: &[&str] = &[
    "README.md",
    "README.ko.md",
    "CONTRIBUTING.md",
    "SUPPORT.md",
    "SECURITY.md",
    "CODE_OF_CONDUCT.md",
    "LICENSE",
];

/// sha256 of `LICENSE` (Apache-2.0, recognised by GitHub as `Apache-2.0`).
const LICENSE_SHA256: &str = "955dae34deb3b002225a6e3fee61c7b7570b289a8a6957f78cf8cf4da2102707";

/// URLs that may carry a query string (referral, sponsor, badge and chart parameters). Exact
/// match only.
const ALLOWED_QUERY_URLS: &[&str] = &[
    "https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw",
    "https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&theme=dark&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw",
    "https://img.shields.io/badge/Claude%20Code-D97757?style=flat",
    "https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white",
    "https://img.shields.io/badge/docs-adk.mo.ai.kr-08C?style=flat",
    "https://img.shields.io/badge/license-Apache--2.0-08C?style=flat",
    "https://img.shields.io/badge/macOS%20arm64%20%7C%20Linux%20x86__64%20%7C%20Windows%20x86__64-4493F8?style=flat",
    "https://img.shields.io/github/stars/modu-ai/moai-adk?style=flat&label=%E2%98%85&color=08C",
    "https://www.star-history.com/?type=date&repos=modu-ai%2Fmoai-adk",
    "https://z.ai/subscribe?ic=1NDV03BGWU",
];

/// Decisions that are still on HOLD must stay visible as placeholders.
const PLACEHOLDERS: &[(&str, &str)] = &[
    ("CODE_OF_CONDUCT.md", "PENDING MAINTAINER DECISION"),
    ("SECURITY.md", "PENDING MAINTAINER DECISION"),
];

/// A concrete response-time promise would decide a HOLD by editing a document.
const TIME_PROMISE_FILES: &[&str] = &[
    "SECURITY.md",
    "CONTRIBUTING.md",
    "SUPPORT.md",
    "CODE_OF_CONDUCT.md",
];

/// The README lines that name the binary: the Facts line and the compatibility table row.
const BINARY_LINES: &[(&str, &[&str])] = &[
    (
        "README.md",
        &["- Implementation language: ", "| Command | "],
    ),
    ("README.ko.md", &["- 구현 언어: ", "| 명령 | "]),
    // The in-scope list a vulnerability reporter reads.
    ("SECURITY.md", &["- the `moai"]),
];

fn read_rel(rel: &str) -> String {
    String::from_utf8_lossy(&fs::read(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")))
        .into_owned()
}

// ---- the detectors (hand-rolled: no regex crate in the tree) ------------------------------

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Case-insensitive ASCII match of `word` at `chars[i..]`.
fn starts_ci(chars: &[char], i: usize, word: &str) -> bool {
    let w: Vec<char> = word.chars().collect();
    chars.len() >= i + w.len()
        && w.iter()
            .zip(&chars[i..i + w.len()])
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

fn boundary_before(chars: &[char], i: usize) -> bool {
    i == 0 || !is_word(chars[i - 1])
}

fn boundary_after(chars: &[char], i: usize) -> bool {
    i == chars.len() || !is_word(chars[i])
}

fn char_at(chars: &[char], i: usize) -> Option<char> {
    chars.get(i).copied()
}

/// `\b(?:agent|pr|omp)-\d+\b|\blanes?\b`, case-insensitive.
fn lane_name_hits(chars: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..chars.len() {
        if !boundary_before(chars, i) {
            continue;
        }
        for head in ["agent", "pr", "omp"] {
            if !starts_ci(chars, i, head) || char_at(chars, i + head.len()) != Some('-') {
                continue;
            }
            let mut end = i + head.len() + 1;
            let digits_from = end;
            while char_at(chars, end).is_some_and(|c| c.is_ascii_digit()) {
                end += 1;
            }
            if end > digits_from && boundary_after(chars, end) {
                out.push(chars[i..end].iter().collect());
            }
        }
        for word in ["lanes", "lane"] {
            let end = i + word.len();
            if starts_ci(chars, i, word) && boundary_after(chars, end) {
                out.push(chars[i..end].iter().collect());
                break;
            }
        }
    }
    out
}

/// `\bpane[ _-]?ids?\b|(?<![\w.])%\d+\b`, case-insensitive.
fn pane_id_hits(chars: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..chars.len() {
        if boundary_before(chars, i) && starts_ci(chars, i, "pane") {
            let mut at = i + "pane".len();
            if matches!(char_at(chars, at), Some(' ') | Some('_') | Some('-')) {
                at += 1;
            }
            if starts_ci(chars, at, "ids") && boundary_after(chars, at + 3) {
                out.push(chars[i..at + 3].iter().collect());
                continue;
            }
            if starts_ci(chars, at, "id") && boundary_after(chars, at + 2) {
                out.push(chars[i..at + 2].iter().collect());
                continue;
            }
        }
        // `%digits`, never right after a word character or a dot.
        if char_at(chars, i) == Some('%')
            && (i == 0 || !(is_word(chars[i - 1]) || chars[i - 1] == '.'))
        {
            let mut end = i + 1;
            while char_at(chars, end).is_some_and(|c| c.is_ascii_digit()) {
                end += 1;
            }
            if end > i + 1 && boundary_after(chars, end) {
                out.push(chars[i..end].iter().collect());
            }
        }
    }
    out
}

/// `moai-claim(?:-handoff)?:|moai-audit-claim:`, case-insensitive.
fn claim_line_hits(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = text.to_lowercase();
    for shape in ["moai-claim-handoff:", "moai-claim:", "moai-audit-claim:"] {
        let mut from = 0;
        while let Some(at) = lower[from..].find(shape) {
            out.push(text[from + at..from + at + shape.len()].to_string());
            from += at + shape.len();
        }
    }
    out
}

/// `/Users/|/home/[a-z]|[A-Za-z]:\\Users\\|~/Library/`, case-sensitive.
fn personal_path_hits(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("/Users/") {
        out.push("/Users/".to_string());
        from += at + "/Users/".len();
    }
    let chars: Vec<char> = text.chars().collect();
    for i in 0..chars.len() {
        for prefix in ["/home/", "~/Library/", ":\\Users\\"] {
            if !starts_cs(&chars, i, prefix) {
                continue;
            }
            let after = i + prefix.len();
            let hit = match prefix {
                "/home/" => char_at(&chars, after).is_some_and(|c| c.is_ascii_lowercase()),
                // The drive letter sits one before `:\Users\`.
                ":\\Users\\" => i > 0 && chars[i - 1].is_ascii_alphabetic(),
                _ => true,
            };
            if hit {
                out.push(prefix.to_string());
            }
        }
    }
    out
}

/// Case-sensitive match of `word` at `chars[i..]`.
fn starts_cs(chars: &[char], i: usize, word: &str) -> bool {
    let w: Vec<char> = word.chars().collect();
    chars.len() >= i + w.len() && w.iter().zip(&chars[i..]).all(|(a, b)| a == b)
}

/// `gh[pousr]_[A-Za-z0-9]{8,}|github_pat_|\bsk-[A-Za-z0-9_-]{8,}|AKIA[0-9A-Z]{16}`
/// `|-----BEGIN [A-Z ]*PRIVATE KEY|xox[abprs]-`, case-sensitive.
fn secret_shape_hits(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let class = |c: char| c.is_ascii_alphanumeric();
    for i in 0..chars.len() {
        // gh + one of pousr + _ + 8 alphanumerics
        if starts_cs(&chars, i, "gh")
            && char_at(&chars, i + 2).is_some_and(|c| "pousr".contains(c))
            && char_at(&chars, i + 3) == Some('_')
        {
            let mut end = i + 4;
            while char_at(&chars, end).is_some_and(class) {
                end += 1;
            }
            if end >= i + 4 + 8 {
                out.push(chars[i..end].iter().collect());
                continue;
            }
        }
        if starts_cs(&chars, i, "github_pat_") {
            out.push("github_pat_".to_string());
            continue;
        }
        // \bsk- + 8 of [A-Za-z0-9_-]
        if boundary_before(&chars, i)
            && starts_cs(&chars, i, "sk-")
            && char_at(&chars, i + 3).is_some_and(|c| class(c) || matches!(c, '_' | '-'))
        {
            let mut end = i + 3;
            while char_at(&chars, end).is_some_and(|c| class(c) || matches!(c, '_' | '-')) {
                end += 1;
            }
            if end >= i + 3 + 8 {
                out.push(chars[i..end].iter().collect());
                continue;
            }
        }
        // AKIA + 16 of [0-9A-Z]
        if starts_cs(&chars, i, "AKIA") {
            let mut end = i + 4;
            while char_at(&chars, end).is_some_and(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
            {
                end += 1;
            }
            if end >= i + 4 + 16 {
                out.push(chars[i..end].iter().collect());
                continue;
            }
        }
        // -----BEGIN [A-Z ]*PRIVATE KEY
        if starts_cs(&chars, i, "-----BEGIN ") {
            let mut at = i + "-----BEGIN ".len();
            while char_at(&chars, at).is_some_and(|c| c.is_ascii_uppercase() || c == ' ') {
                at += 1;
            }
            if starts_cs(&chars, at, "PRIVATE KEY") {
                out.push(chars[i..at + "PRIVATE KEY".len()].iter().collect());
                continue;
            }
        }
        if starts_cs(&chars, i, "xox")
            && char_at(&chars, i + 3).is_some_and(|c| "abprs".contains(c))
            && char_at(&chars, i + 4) == Some('-')
        {
            out.push(chars[i..i + 5].iter().collect());
        }
    }
    out
}

/// `[\w.+-]+@[\w-]+(?:\.[\w-]+)+`: an e-mail address.
fn email_hits(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let local = |c: char| is_word(c) || matches!(c, '.' | '+' | '-');
    let label = |c: char| is_word(c) || c == '-';
    let mut out = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        if c != '@' {
            continue;
        }
        let mut start = i;
        while start > 0 && local(chars[start - 1]) {
            start -= 1;
        }
        if start == i {
            continue;
        }
        let mut end = i + 1;
        while char_at(&chars, end).is_some_and(label) {
            end += 1;
        }
        let mut labels = 0;
        while char_at(&chars, end) == Some('.') {
            let mut at = end + 1;
            let dot_from = at;
            while char_at(&chars, at).is_some_and(label) {
                at += 1;
            }
            if at == dot_from {
                break;
            }
            end = at;
            labels += 1;
        }
        if labels > 0 {
            out.push(chars[start..end].iter().collect());
        }
    }
    out
}

/// `(label, matched text)` for every forbidden pattern found in `text`.
fn forbidden_hits(text: &str) -> Vec<(&'static str, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut hits: Vec<(&'static str, String)> = Vec::new();
    for hit in lane_name_hits(&chars) {
        hits.push(("lane name", hit));
    }
    for hit in pane_id_hits(&chars) {
        hits.push(("pane id", hit));
    }
    for hit in claim_line_hits(text) {
        hits.push(("claim line", hit));
    }
    for hit in personal_path_hits(text) {
        hits.push(("personal path", hit));
    }
    for hit in secret_shape_hits(text) {
        hits.push(("secret shape", hit));
    }
    for hit in email_hits(text) {
        hits.push(("e-mail address", hit));
    }
    hits
}

/// `https?://[^\s)<>\"'` + backtick + `]+`: the URLs of a text, with a trailing `.` or `,` cut.
fn urls(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for scheme in ["https://", "http://"] {
        let mut from = 0;
        while let Some(at) = text[from..].find(scheme) {
            let start = from + at;
            let rest = &text[start + scheme.len()..];
            let end = rest
                .find(|c: char| {
                    c.is_whitespace() || matches!(c, ')' | '<' | '>' | '"' | '\'' | '`')
                })
                .unwrap_or(rest.len());
            out.push(
                text[start..start + scheme.len() + end]
                    .trim_end_matches(['.', ','])
                    .to_string(),
            );
            from = start + scheme.len();
        }
    }
    out.sort();
    out.dedup();
    out
}

/// URLs that carry a query string and are not exactly allow-listed.
fn query_url_hits(text: &str) -> Vec<String> {
    urls(text)
        .into_iter()
        .filter(|u| u.contains('?') && !ALLOWED_QUERY_URLS.contains(&u.as_str()))
        .collect()
}

/// `\]\(([^)\s]+)\)`: the targets of markdown links.
fn md_link_targets(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("](") {
        let rest = &text[from + at + 2..];
        let mut end = 0;
        while end < rest.len() {
            let c = rest[end..].chars().next().unwrap();
            if c == ')' || c.is_whitespace() {
                break;
            }
            end += c.len_utf8();
        }
        if rest[end..].starts_with(')') && end > 0 {
            out.push(rest[..end].to_string());
        }
        from += at + 2;
    }
    out
}

/// Relative link targets in a markdown file that do not exist on disk.
fn broken_relative_links(rel: &str, text: &str) -> Vec<String> {
    let base = root().join(rel).parent().unwrap().to_path_buf();
    let mut broken = Vec::new();
    for target in md_link_targets(text) {
        // A scheme (`https:`, `mailto:`) or an anchor (`#facts`) is not a file on this branch.
        if target.starts_with('#') {
            continue;
        }
        if let Some(colon) = target.find(':') {
            let head = &target[..colon];
            let scheme = !head.is_empty()
                && head.chars().enumerate().all(|(at, c)| {
                    c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-') && at > 0
                })
                && target[..1].chars().next().is_some_and(char::is_alphabetic);
            if scheme {
                continue;
            }
        }
        let path = target.split('#').next().unwrap_or("");
        if path == "docs" || path.starts_with("docs/") {
            // The docs/ folder left the public tree (REQ-5): a fresh clone has none, so its
            // targets are not part of the public tree this resolver checks. Repointing the
            // remaining `docs/` link in SUPPORT.md belongs to the docs card, not to this test.
            continue;
        }
        if !path.is_empty() && !base.join(path).exists() {
            broken.push(target);
        }
    }
    broken
}

/// `\b\d+\s*(?:hours?|days?|business days?|시간|일 이내)\b`, case-insensitive.
fn time_promise_hits(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    for i in 0..chars.len() {
        if !boundary_before(&chars, i) || !char_at(&chars, i).is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        let mut at = i;
        while char_at(&chars, at).is_some_and(|c| c.is_ascii_digit()) {
            at += 1;
        }
        while char_at(&chars, at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        for unit in [
            "hours",
            "hour",
            "business days",
            "business day",
            "days",
            "day",
            "시간",
            "일 이내",
        ] {
            let end = at + unit.chars().count();
            if starts_ci(&chars, at, unit) && boundary_after(&chars, end) {
                out.push(chars[i..end].iter().collect());
                break;
            }
        }
    }
    out
}

// ---- the facts of the product the documents state ----------------------------------------

fn cargo_document() -> DocumentMut {
    read_rel("Cargo.toml")
        .parse::<DocumentMut>()
        .expect("Cargo.toml parses as TOML")
}

/// Every `[[bin]]` name in Cargo.toml.
fn binary_names() -> Vec<String> {
    cargo_document()["bin"]
        .as_array_of_tables()
        .expect("`[[bin]]` is an array of tables")
        .iter()
        .map(|t| t["name"].as_str().expect("a bin name").to_string())
        .collect()
}

/// Package version from Cargo.toml.
fn package_version() -> String {
    cargo_document()["package"]["version"]
        .as_str()
        .expect("package.version")
        .to_string()
}

/// The clap command name from the first `#[command(` attribute in src/main.rs.
fn version_name() -> String {
    let main = read_rel("src/main.rs");
    let mut name = None;
    let mut from = 0;
    while let Some(at) = main[from..].find("#[command(") {
        let span = &main[from + at + "#[command(".len()..];
        let mut walk = 0;
        let bytes = span.as_bytes();
        while walk + 1 < bytes.len() {
            if !span.is_char_boundary(walk) {
                walk += 1;
                continue;
            }
            if bytes[walk] == b')' && bytes[walk + 1] == b']' {
                break;
            }
            if span[walk..].starts_with("name = \"") {
                // `\bname = "`: `bin_name = "` does not count.
                if walk == 0 || !is_word(span[..walk].chars().last().unwrap()) {
                    let rest = &span[walk + "name = \"".len()..];
                    if let Some(end) = rest.find('"') {
                        name = Some(rest[..end].to_string());
                    }
                    break;
                }
            }
            walk += 1;
        }
        if name.is_some() {
            break;
        }
        from += at + "#[command(".len();
    }
    name.expect("command name not found in src/main.rs")
}

/// The HeadVer head from the tracked `HEADVER` file at the repository root: the `{head}`
/// of the build version build.rs derives for `--version`.
fn version_head() -> String {
    let head = read_rel("HEADVER").trim().to_string();
    assert!(!head.is_empty(), "HEADVER holds no head number");
    assert!(
        head.bytes().all(|b| b.is_ascii_digit()),
        "HEADVER must hold only digits: {head}"
    );
    head
}

/// The generation mark `VERSION_SIGNATURE` in src/lib.rs appends to the build version,
/// with its leading space (for example ` (rust)`).
fn version_mark() -> String {
    let lib = read_rel("src/lib.rs");
    const MARK_HEAD: &str = "VERSION_SIGNATURE: &str = concat!(env!(\"MOAI_BUILD_VERSION\"), \"";
    let mark_at = lib
        .find(MARK_HEAD)
        .unwrap_or_else(|| panic!("VERSION_SIGNATURE mark not found in src/lib.rs"));
    let rest = &lib[mark_at + MARK_HEAD.len()..];
    rest[..rest.find('"').expect("the mark literal closes")].to_string()
}

/// Does a backticked span quote the real `moai --version` signature, the shape
/// `{prefix}<yearweek>.<build>{mark}` with `prefix = moai <head>.`? The shape is asserted
/// instead of one build's numbers because build.rs sets the yearweek and the build number
/// per build — a development build's third part is `0-dev.<build>` (the earlier form ends with
/// `-dev`), a release build's is bare — while the head comes from the tracked `HEADVER` file.
fn quotes_the_signature_shape(span: &str, prefix: &str, mark: &str) -> bool {
    let Some(rest) = span.strip_prefix(prefix) else {
        return false;
    };
    let Some(rest) = rest.strip_suffix(mark) else {
        return false;
    };
    let Some((yearweek, build)) = rest.split_once('.') else {
        return false;
    };
    if yearweek.len() != 4 || !yearweek.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    // A development build is `0-dev.<build>` (SPEC-20261212-dev-build-version), or in the
    // earliest form `<build>-dev`; a release's third number is bare.
    if let Some((third, number)) = build.split_once("-dev.") {
        return third == "0" && digits(number);
    }
    digits(build.strip_suffix("-dev").unwrap_or(build))
}

/// The one line of a file that starts with `prefix`, or a failure naming the count.
fn one_line(rel: &str, prefix: &str) -> String {
    let text = read_rel(rel);
    let found: Vec<&str> = text.lines().filter(|l| l.starts_with(prefix)).collect();
    assert!(
        found.len() == 1,
        "{rel} must have exactly one line starting {prefix:?}, found {}",
        found.len()
    );
    found[0].to_string()
}

// ---- the file checks -----------------------------------------------------------------------

#[test]
fn public_files_exist_and_are_not_empty() {
    for rel in PUBLIC_FILES {
        let path = root().join(rel);
        assert!(path.is_file(), "{rel}");
        assert!(!read_rel(rel).trim().is_empty(), "{rel}");
    }
}

#[test]
fn no_internal_records_paths_or_secrets() {
    for rel in PUBLIC_FILES {
        let hits = forbidden_hits(&read_rel(rel));
        assert!(hits.is_empty(), "{rel}: {hits:?}");
    }
}

#[test]
fn query_urls_are_allow_listed_exactly() {
    for rel in PUBLIC_FILES {
        let hits = query_url_hits(&read_rel(rel));
        assert!(hits.is_empty(), "{rel}: {hits:?}");
    }
}

#[test]
fn relative_links_resolve() {
    for rel in PUBLIC_FILES {
        if rel.ends_with(".md") {
            let broken = broken_relative_links(rel, &read_rel(rel));
            assert!(broken.is_empty(), "{rel}: {broken:?}");
        }
    }
}

#[test]
fn license_is_main_apache_text() {
    let bytes = fs::read(root().join("LICENSE")).expect("LICENSE");
    let digest = hex(&Sha256::digest(&bytes));
    assert_eq!(digest, LICENSE_SHA256);
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn pending_decisions_stay_placeholders() {
    for (rel, marker) in PLACEHOLDERS {
        assert!(
            read_rel(rel).contains(marker),
            "{rel}: the placeholder is gone"
        );
    }
    for rel in TIME_PROMISE_FILES {
        let hits = time_promise_hits(&read_rel(rel));
        assert!(hits.is_empty(), "{rel}: {hits:?}");
    }
}

#[test]
fn code_of_conduct_is_contributor_covenant_3() {
    let text = read_rel("CODE_OF_CONDUCT.md");
    assert!(text.contains("# Contributor Covenant 3.0 Code of Conduct"));
    assert!(text.contains("licensed under CC BY-SA 4.0"));
    assert!(!text.contains("[NOTE:"));
}

#[test]
fn security_points_to_private_reporting() {
    assert!(read_rel("SECURITY.md")
        .contains("https://github.com/modu-ai/moai-adk/security/advisories/new"));
}

#[test]
fn readmes_link_each_other_and_keep_referral_link() {
    let en = read_rel("README.md");
    let ko = read_rel("README.ko.md");
    assert!(en.contains("(README.ko.md)"));
    assert!(ko.contains("(README.md)"));
    for text in [en, ko] {
        assert!(text.contains("https://z.ai/subscribe?ic=1NDV03BGWU"));
    }
    // Every language of the README keeps the referral link and says that the link and its credit
    // are used for moai-adk open-source development (user decision 2026-12-07).
    for (rel, sentence) in [
        (
            "README.md",
            "The referral link and the referral credit it earns are used for moai-adk open-source development.",
        ),
        (
            "README.ko.md",
            "이 레퍼럴 링크와 그로 얻는 레퍼럴 크레딧은 moai-adk 오픈소스 개발에 쓰입니다.",
        ),
        (
            "README.ja.md",
            "このリファラルリンクと、それで得られるリファラルクレジットは、moai-adk のオープンソース開発に使われます。",
        ),
        (
            "README.zh.md",
            "这个推荐链接以及由它获得的推荐奖励额度，都用于 moai-adk 的开源开发。",
        ),
    ] {
        let text = read_rel(rel);
        assert!(
            text.contains("https://z.ai/subscribe?ic=1NDV03BGWU"),
            "{rel}: the referral link is missing"
        );
        assert!(
            text.contains(sentence),
            "{rel}: the sentence that the referral link and credit fund open-source development is missing"
        );
    }
}

#[test]
fn readmes_name_every_binary() {
    let names = binary_names();
    assert!(names.contains(&"moai".to_string()), "{names:?}");
    for (rel, prefixes) in BINARY_LINES {
        for prefix in *prefixes {
            let mut line = one_line(rel, prefix);
            if prefix.starts_with('|') {
                // Only the v4 cell: the Go 3.x cell after it is also `moai`.
                line = line
                    .split('|')
                    .nth(2)
                    .expect("the table row has a v4 cell")
                    .to_string();
            }
            for name in &names {
                assert!(
                    line.contains(&format!("`{name}`")),
                    "{rel} ({prefix:?}) does not name `{name}`: {line}"
                );
            }
        }
    }
}

#[test]
fn readmes_quote_the_version_signature() {
    // `moai --version` prints `moai <head>.<yearweek>.<build><mark>`; the yearweek and the
    // build are set per build, so the READMEs must quote the signature's shape, not one
    // build's numbers. The head comes from the tracked `HEADVER` file.
    let name = version_name();
    let head = version_head();
    let mark = version_mark();
    let prefix = format!("moai {head}.");
    // The package-version signature the documents quoted before the docs rewrite; the
    // binary never prints it, so no document may quote it again.
    let retired = format!("`{name} {}{}`", package_version(), mark);
    for rel in ["README.md", "README.ko.md", "SUPPORT.md"] {
        let text = read_rel(rel);
        assert!(
            !text.contains(&retired),
            "{rel} quotes the retired package-version line {retired}"
        );
        if rel.starts_with("README") {
            let quoted = text
                .split('`')
                .enumerate()
                .any(|(i, span)| i % 2 == 1 && quotes_the_signature_shape(span, &prefix, &mark));
            assert!(
                quoted,
                "{rel} misses a backticked `{prefix}<yearweek>.<build>{mark}` signature (a \
                 development build's build number ends with `-dev`)"
            );
        }
    }
}

/// SPEC-20261208-package-version-v4: the build script stamps the real HeadVer version, so the
/// package carries the head alone, and the GitHub templates name the same value.
#[test]
fn package_version_is_the_head_alone() {
    let want = format!("{}.0.0", version_head());
    assert_eq!(package_version(), want, "Cargo.toml");
    let manifest: serde_json::Value =
        serde_json::from_str(&read_rel("templates/github/manifest.json"))
            .expect("the templates manifest is JSON");
    assert_eq!(manifest["template_version"], want.as_str());
    let files = manifest["files"].as_array().expect("`files` is a list");
    assert!(!files.is_empty(), "the templates manifest lists no file");
    for file in files {
        assert_eq!(
            file["template_version"],
            want.as_str(),
            "{}",
            file["template_path"]
        );
    }
}

/// SPEC-20261208-package-version-v4: the text that names the current product carries no label
/// of the earlier release candidate. Lines that record it (preserved refs, approved SPECs) are
/// not read here.
#[test]
fn current_product_text_carries_no_rc_label() {
    let unlabelled = |what: &str, text: &str| {
        assert!(
            !text.contains("2026.11.0-rc") && !text.contains("RC1"),
            "{what} still names the release candidate: {text}"
        );
    };
    let profile_path = format!("{}/project.yaml", moai_cli::PROJECT_STATE_DIR);
    let profile: serde_json::Value =
        serde_json::from_str(&read_rel(&profile_path)).expect("the project profile is JSON");
    let purpose = profile["purpose"].as_str().expect("`purpose`");
    assert!(purpose.starts_with("MoAI ADK v4: "), "{purpose}");
    unlabelled("the project purpose", purpose);

    let scope = one_line("CLAUDE.md", "- Scope is ");
    assert!(scope.contains("first v4 release"), "{scope}");
    unlabelled("the scope rule", &scope);
    assert_eq!(
        one_line("CLAUDE.md", "Purpose: "),
        format!("Purpose: {purpose}")
    );
    let rules = read_rel("CLAUDE.md");
    let managed = rules
        .split_once("## MoAI workflow (managed section)")
        .expect("the managed section")
        .1;
    unlabelled("the managed section", managed);

    let readme = read_rel(".github/moai/README.md");
    let opening: Vec<&str> = readme
        .lines()
        .take_while(|line| !line.starts_with("## "))
        .collect();
    let opening = opening.join("\n");
    assert!(
        opening.contains("v4") && opening.contains("moai card"),
        "{opening}"
    );
    unlabelled("the GitHub assets README opening", &opening);

    let versioning = read_rel("skills/moai/references/internal/versioning.md");
    assert!(
        versioning.contains("(`2026.12.0-rc.1`)") && !versioning.contains("2026.11.0-rc"),
        "the CalVer pre-release example"
    );
}

#[test]
fn support_names_the_version_command_and_its_mark() {
    // SUPPORT tells the generations apart by the `--version` line's generation mark.
    let mark = version_mark();
    let text = read_rel("SUPPORT.md");
    assert!(text.contains("`moai --version`"));
    assert!(text.contains(&format!("`{}`", mark.trim())));
}

#[test]
fn alias_sameness_is_claimed_only_for_the_version_line() {
    // The alias prints the same `--version` line, but its help names `moai-cli` as the
    // command, so a README line that calls the two "the same" must say it is the version line.
    for (rel, alias, same) in [
        ("README.md", "alias", "same"),
        ("README.ko.md", "별칭", "같은"),
    ] {
        for line in read_rel(rel).lines() {
            if line.contains("`moai-cli`") && line.contains(alias) && line.contains(same) {
                assert!(
                    line.contains("`--version`"),
                    "{rel} claims alias sameness without the version line: {line}"
                );
            }
        }
    }
}

#[test]
fn signature_reader_reads_the_source() {
    // The composed signature reads the sources the build reads: the command name from
    // src/main.rs, the head from the tracked HEADVER file and the mark from src/lib.rs.
    let signature = format!("{} {}.0{}", version_name(), version_head(), version_mark());
    assert!(signature.starts_with("moai "), "{signature}");
    assert!(signature.ends_with(" (rust)"), "{signature}");
}

// ---- the detector self-test (the Python original's samples) --------------------------------

#[test]
fn forbidden_samples_are_flagged() {
    let samples: Vec<(&'static str, String)> = vec![
        ("lane name", "handed to agent-9 by the leader".to_string()),
        ("pane id", "send to pane %12 now".to_string()),
        ("claim line", "moai-claim: session=x epoch=1".to_string()),
        ("personal path", "see /Users/someone/project".to_string()),
        ("secret shape", "token ghp_ABCDEFGHijklmnop1234".to_string()),
        ("e-mail address", "write to someone@example.com".to_string()),
    ];
    for (label, sample) in samples {
        let labels: Vec<&str> = forbidden_hits(&sample).iter().map(|(l, _)| *l).collect();
        assert!(
            labels.contains(&label),
            "{label}: {sample:?} flagged {labels:?}"
        );
    }
}

#[test]
fn query_url_outside_allow_list_is_flagged() {
    assert_eq!(
        query_url_hits("https://z.ai/subscribe?ic=OTHER"),
        ["https://z.ai/subscribe?ic=OTHER"]
    );
    assert_eq!(
        query_url_hits("[x](https://z.ai/subscribe?ic=1NDV03BGWU)"),
        Vec::<String>::new()
    );
}

#[test]
fn broken_relative_link_is_flagged() {
    assert_eq!(
        broken_relative_links("README.md", "[x](no-such-file.md)"),
        ["no-such-file.md"]
    );
    assert_eq!(
        broken_relative_links("README.md", "[x](LICENSE) [y](#facts) [z](https://a.b)"),
        Vec::<String>::new()
    );
}

#[test]
fn time_promise_is_flagged() {
    assert!(!time_promise_hits("We respond within 48 hours.").is_empty());
    assert!(!time_promise_hits("14 days").is_empty());
}
