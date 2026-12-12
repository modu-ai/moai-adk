//! The docs site header shows the newest MoAI release, not GitHub's `latest` mark (C-1021).
//!
//! The v4 releases are published without the `latest` mark so the v3 update check keeps
//! finding its own release, and `/releases/latest` therefore still answers v3.1.2. The site
//! reads the first page of `/releases` instead and picks the newest release that is not a
//! draft, not a prerelease and whose tag starts with `moai-adk-v`. The site source is
//! TypeScript and the tests of this repository are Rust, so these pins read the source text
//! of `docs-site/src/lib/repo-info.ts` and hold each rule of the criteria to its own line;
//! the card's READY note carries the real `npm run build` of the site.

const SOURCE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/docs-site/src/lib/repo-info.ts"
));

/// The source with its `//` comment lines removed, so a pin never matches a sentence.
fn code() -> String {
    SOURCE
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The body of `export function newestRelease`, up to its closing brace at column 0.
fn selector() -> String {
    let code = code();
    let start = code
        .find("export function newestRelease")
        .expect("repo-info.ts exports newestRelease");
    let rest = &code[start..];
    let end = rest.find("\n}\n").expect("newestRelease ends at column 0");
    rest[..end].to_string()
}

/// AC-1: the release comes from the list of releases, never from `/releases/latest`.
#[test]
fn the_site_reads_the_release_list_not_the_latest_mark() {
    let code = code();
    assert!(
        !code.contains("releases/latest"),
        "the site still reads /releases/latest, which answers v3:\n{code}"
    );
    assert!(
        code.contains("/releases?per_page=30"),
        "the site no longer reads the first page of /releases:\n{code}"
    );
    assert!(
        code.contains("newestRelease(releaseSettled.value)"),
        "the fetched list is not passed through newestRelease:\n{code}"
    );
}

/// AC-2: a draft, a prerelease and a tag that is not `moai-adk-v*` are never picked.
#[test]
fn the_selector_skips_drafts_prereleases_and_foreign_tags() {
    let code = code();
    let body = selector();
    for rule in [
        "item.draft === true",
        "item.prerelease === true",
        "item.tag_name.startsWith(TAG_PREFIX)",
    ] {
        assert!(body.contains(rule), "newestRelease lacks `{rule}`:\n{body}");
    }
    assert!(
        code.contains("const TAG_PREFIX = 'moai-adk-v';"),
        "the tag prefix is not moai-adk-v:\n{code}"
    );
    // The first match wins, because `/releases` lists the newest release first.
    assert!(
        body.contains("return item;"),
        "newestRelease no longer returns the first match:\n{body}"
    );
}

/// AC-3: a failed read, a list that is not a list, or no matching release leaves the logo
/// without a version: the tag starts as null and is set only from a selected release.
#[test]
fn a_failed_read_or_no_match_shows_the_logo_without_a_version() {
    let code = code();
    let body = selector();
    assert!(
        body.contains("if (!Array.isArray(list)) return null;"),
        "a non-list answer is not refused:\n{body}"
    );
    assert!(
        body.trim_end().ends_with("return null;"),
        "newestRelease can end without answering null:\n{body}"
    );
    assert!(
        code.contains("tag: null, releaseHref: `https://github.com/${REPO}`"),
        "the tag no longer starts as null:\n{code}"
    );
    assert!(
        code.contains("if (releaseSettled.status === 'fulfilled') {")
            && code.contains(
                "const release = newestRelease(releaseSettled.value);\n\t\tif (release) {"
            ),
        "the tag is set without a fulfilled read and a selected release:\n{code}"
    );
    assert!(
        code.contains("Promise.allSettled"),
        "the star count and the release no longer fail on their own:\n{code}"
    );
}
