//! SPEC-20261201-docs-harness-v4 REQ-5 to REQ-9: `docs-sync` reports every documentation page as
//! fresh, stale, missing, unstamped or orphaned against its English source, checks the section
//! frame and the language links of the four READMEs, and writes nothing. `docs-stamp` records the
//! blob ID of that source in the front matter of one translation and writes nothing else.
//! Temporary projects and HOMEs only.

mod common;

use common::cli::{tree_state, write_file};
use common::home::TempHome;
use moai_cli::spec_doc::MAX_SPEC_BYTES;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const SITE: &str = "docs-site/src/content/docs";
const LANGS: [&str; 3] = ["ko", "ja", "zh"];
const READMES: [&str; 4] = ["README.md", "README.ko.md", "README.ja.md", "README.zh.md"];
/// The walk limits of `docs-sync`, the same as those of `src/docs_capture.rs`.
const MAX_ENTRIES: usize = 5_000;
const MAX_DEPTH: usize = 8;
/// The most problems one answer lists.
const LISTED: usize = 200;
const LIMIT: usize = MAX_SPEC_BYTES as usize;

/// A README that links to the other three and has the heading levels 1, 2, 3.
fn readme(name: &str) -> String {
    let links: Vec<String> = READMES
        .iter()
        .filter(|other| **other != name)
        .map(|other| format!("[{other}]({other})"))
        .collect();
    format!(
        "**Languages** {}\n\n# Title\n\nText.\n\n## Install\n\n```sh\n# a comment\n```\n\n\
         ### Check\n",
        links.join(" | ")
    )
}

/// A translated page that records `recorded` as the blob ID of its source.
fn page(recorded: &str) -> String {
    format!("---\ntitle: t\nsource_blob: \"{recorded}\"\n---\n\nbody\n")
}

/// `text` followed by filler up to exactly `size` bytes.
fn padded(mut text: String, size: usize) -> String {
    let fill = size - text.len();
    text.push_str(&"x".repeat(fill));
    text
}

struct Project {
    home: TempHome,
    root: PathBuf,
}

impl Project {
    /// A project with an empty content folder and four good READMEs.
    fn new() -> Self {
        let home = TempHome::new();
        let root = home.path().join("proj");
        fs::create_dir_all(root.join(SITE)).unwrap();
        for name in READMES {
            write_file(&root, name, readme(name).as_bytes());
        }
        Self { home, root }
    }

    /// The path below the project of `rel` below the content folder.
    fn at(rel: &str) -> String {
        format!("{SITE}/{rel}")
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(Self::at(rel))
    }

    fn write(&self, rel: &str, text: &str) {
        write_file(&self.root, &Self::at(rel), text.as_bytes());
    }

    fn remove(&self, rel: &str) {
        fs::remove_file(self.path(rel)).unwrap();
    }

    /// The blob ID git gives `bytes` in this project: the expected value of `current`.
    fn blob(&self, bytes: &[u8]) -> String {
        let mut child = common::git::command()
            .args(["hash-object", "--stdin"])
            .current_dir(&self.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        common::feed_stdin(&mut child, bytes);
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "git hash-object");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    /// The three translations of `rel`, each recording `recorded`.
    fn translate(&self, rel: &str, recorded: &str) {
        for lang in LANGS {
            self.write(&format!("{lang}/{rel}"), &page(recorded));
        }
    }

    /// An English source `rel` with three fresh translations. `text` holds no CR.
    fn fresh(&self, rel: &str, text: &str) {
        self.write(rel, text);
        self.translate(rel, &self.blob(text.as_bytes()));
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = self.home.command(args);
        cmd.env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .current_dir(&self.root)
            .stdin(Stdio::null());
        cmd
    }

    /// Runs `cmd`, asserts its exit code and returns the printed envelope.
    fn envelope(mut cmd: Command, code: i32) -> Value {
        let out = cmd.output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            out.status.code(),
            Some(code),
            "stdout: {stdout}\nstderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{e}: {stdout}"))
    }

    fn run(&self, code: i32) -> Value {
        let root = self.root.to_str().unwrap();
        Self::envelope(self.command(&["docs-sync", "--project", root]), code)
    }

    /// The answer of a run that passes: exit 0.
    fn pass(&self) -> Value {
        let v = self.run(0);
        assert_eq!(v["ok"], json!(true), "{v}");
        assert_eq!(v["operation"], json!("docs.sync"), "{v}");
        assert_eq!(v["result"]["result"], json!("PASS"), "{v}");
        v["result"].clone()
    }

    /// The answer of a run that finds a problem: the answer is printed and the exit code is 1.
    fn fail(&self) -> Value {
        let v = self.run(1);
        assert_eq!(v["ok"], json!(true), "{v}");
        assert_eq!(v["operation"], json!("docs.sync"), "{v}");
        assert_eq!(v["result"]["result"], json!("FAIL"), "{v}");
        v["result"].clone()
    }

    /// The error of a refused run: exit 1 and no answer.
    fn refused(&self, kind: &str) -> String {
        let v = self.run(1);
        assert_eq!(v["ok"], json!(false), "{v}");
        assert_eq!(v["error"]["kind"], json!(kind), "{v}");
        v["error"]["message"].as_str().unwrap().to_string()
    }

    /// `docs-stamp PAGE --project <root>`, run from HOME so that only `--project` names the
    /// project.
    fn stamp_command(&self, page: &str) -> Command {
        let root = self.root.to_str().unwrap();
        let mut cmd = self.command(&["docs-stamp", page, "--project", root]);
        cmd.current_dir(self.home.path());
        cmd
    }

    /// The answer of a stamp of the page `rel` that succeeds: exit 0.
    fn stamp(&self, rel: &str) -> Value {
        let v = Self::envelope(self.stamp_command(&Self::at(rel)), 0);
        assert_eq!(v["ok"], json!(true), "{v}");
        assert_eq!(v["operation"], json!("docs.stamp"), "{v}");
        v["result"].clone()
    }

    /// The message of a stamp of `page` that is refused, after checking that nothing below HOME,
    /// the project included, was written.
    fn stamp_refused(&self, page: &str) -> String {
        let before = self.home.snapshot();
        let v = Self::envelope(self.stamp_command(page), 1);
        assert_eq!(v["ok"], json!(false), "{page}: {v}");
        assert_eq!(v["operation"], json!("docs.stamp"), "{page}: {v}");
        assert_eq!(v["error"]["kind"], json!("invalid_input"), "{page}: {v}");
        let message = v["error"]["message"].as_str().unwrap().to_string();
        assert!(
            message.starts_with("docs stamp refused: "),
            "{page}: {message}"
        );
        assert_eq!(self.home.snapshot(), before, "{page}: a refusal wrote");
        message
    }

    /// Every entry below HOME that is not part of the project.
    fn outside(&self) -> Vec<common::home::Entry> {
        let mut entries = self.home.snapshot();
        entries.retain(|e| !std::path::Path::new(&e.path).starts_with("proj"));
        entries
    }

    /// Stamps the page `rel` holding `before` and checks that it then holds `after` and that no
    /// other entry of the project, and nothing else below HOME, changed.
    fn stamps(&self, rel: &str, before: &str, after: &str) -> Value {
        self.write(rel, before);
        let mut want = tree_state(&self.root);
        let outside = self.outside();
        let path = Self::at(rel);
        // `tree_state` spells each path with the platform's separator and `at` with `/`; a `Path`
        // comparison reads both spellings as the same components.
        let entry = want
            .iter_mut()
            .find(|(at, _)| std::path::Path::new(at) == std::path::Path::new(&path))
            .unwrap();
        entry.1 = after.as_bytes().to_vec();
        let result = self.stamp(rel);
        assert_eq!(tree_state(&self.root), want, "{rel}: {result}");
        assert_eq!(self.outside(), outside, "{rel}: HOME changed");
        result
    }
}

fn counts(
    fresh: usize,
    stale: usize,
    missing: usize,
    unstamped: usize,
    orphaned: usize,
    skipped: usize,
) -> Value {
    json!({"fresh": fresh, "stale": stale, "missing": missing, "unstamped": unstamped,
        "orphaned": orphaned, "skipped": skipped})
}

fn pages(sources: usize, translations: usize) -> Value {
    json!({"sources": sources, "translations": translations})
}

/// The listed problem of the page `rel`.
fn problem<'a>(result: &'a Value, rel: &str) -> &'a Value {
    let path = Project::at(rel);
    result["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["path"] == json!(path))
        .unwrap_or_else(|| panic!("no problem for {path}: {result}"))
}

/// The state and the page of every listed problem, sorted by page.
fn states(result: &Value) -> Vec<(String, String)> {
    let below = format!("{SITE}/");
    let mut out: Vec<(String, String)> = result["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let path = p["path"].as_str().unwrap();
            (
                path.strip_prefix(&below).unwrap_or(path).to_string(),
                p["state"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    out.sort();
    out
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

/// The path and the state of every README problem.
fn readme_states(result: &Value) -> Vec<(String, String)> {
    result["readmes"]["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            assert!(
                p["detail"].as_str().is_some_and(|d| !d.is_empty()),
                "no detail: {p}"
            );
            (
                p["path"].as_str().unwrap().to_string(),
                p["state"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// SPEC-20261201-docs-harness-v4 AC-13
#[test]
fn missing_page_in_a_language_fails() {
    let p = Project::new();
    p.fresh("index.md", "# Home\n");
    p.fresh("start/install.mdx", "# Install\n");
    p.remove("ja/start/install.mdx");
    let r = p.fail();
    assert_eq!(r["pages"], pages(2, 5), "{r}");
    assert_eq!(r["counts"], counts(5, 0, 1, 0, 0, 0), "{r}");
    assert_eq!(
        states(&r),
        pairs(&[("ja/start/install.mdx", "missing")]),
        "{r}"
    );
    let one = problem(&r, "ja/start/install.mdx");
    assert_eq!(
        one["source"],
        json!(Project::at("start/install.mdx")),
        "{r}"
    );
    assert!(one["recorded"].is_null() && one["current"].is_null(), "{r}");
    assert_eq!(r["readmes"], json!({"files": 4, "problems": []}), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");

    // A language with no folder at all misses every page.
    fs::remove_dir_all(p.path("zh")).unwrap();
    let r = p.fail();
    assert_eq!(r["counts"], counts(3, 0, 3, 0, 0, 0), "{r}");

    // The list holds at most 200 problems; the counts stay exact.
    let many = Project::new();
    for n in 0..67 {
        many.write(&format!("p{n:02}.md"), "x\n");
    }
    many.write("ko/p00.md", &page(&many.blob(b"x\n")));
    let r = many.fail();
    assert_eq!(r["counts"]["missing"], json!(LISTED), "{r}");
    assert_eq!(r["problems"].as_array().unwrap().len(), LISTED);
    assert_eq!(r["omitted"], json!(0));
    many.remove("ko/p00.md");
    let r = many.fail();
    assert_eq!(r["counts"]["missing"], json!(LISTED + 1), "{r}");
    assert_eq!(r["problems"].as_array().unwrap().len(), LISTED);
    assert_eq!(r["omitted"], json!(1));
}

/// SPEC-20261201-docs-harness-v4 AC-14
#[test]
fn older_translation_is_stale() {
    let p = Project::new();
    p.fresh("guide.md", "old\n");
    p.pass();
    let old = p.blob(b"old\n");
    let new = p.blob(b"new\n");
    p.write("guide.md", "new\n");
    let r = p.fail();
    assert_eq!(r["counts"], counts(0, 3, 0, 0, 0, 0), "{r}");
    for lang in LANGS {
        let one = problem(&r, &format!("{lang}/guide.md"));
        assert_eq!(one["state"], json!("stale"), "{r}");
        assert_eq!(one["source"], json!(Project::at("guide.md")), "{r}");
        assert_eq!(one["recorded"], json!(old), "{r}");
        assert_eq!(one["current"], json!(new), "{r}");
    }
    p.write("ko/guide.md", &page(&new));
    let r = p.fail();
    assert_eq!(r["counts"], counts(1, 2, 0, 0, 0, 0), "{r}");
    // An ID of the longer form is a recorded ID too: another value is stale, not unstamped.
    let long = "a".repeat(64);
    p.write("ja/guide.md", &page(&long));
    let r = p.fail();
    assert_eq!(r["counts"], counts(1, 2, 0, 0, 0, 0), "{r}");
    assert_eq!(problem(&r, "ja/guide.md")["recorded"], json!(long), "{r}");
    p.translate("guide.md", &new);
    p.pass();
}

/// SPEC-20261201-docs-harness-v4 AC-15
#[test]
fn fresh_tree_passes_and_writes_nothing() {
    let p = Project::new();
    // A project with no page has nothing that is not fresh.
    let r = p.pass();
    assert_eq!(r["pages"], pages(0, 0), "{r}");

    p.fresh("index.md", "# Home\n");
    p.fresh("start/install.mdx", "# Install\n");
    // Only the top-level language folders hold translations.
    p.fresh("ko.md", "a page that is named like a folder\n");
    p.fresh(
        "guides/ko/deep.md",
        "an English page in a folder named ko\n",
    );
    // A file that is no page is not looked at.
    p.write("assets/logo.svg", "<svg/>");
    p.write("ko/assets/only-here.svg", "<svg/>");
    // The ID may be written in single quotes or without quotes, in a file with CRLF line ends.
    let id = p.blob(b"# Home\n");
    p.write("ko/index.md", &format!("---\nsource_blob: '{id}'\n---\n"));
    p.write("ja/index.md", &format!("---\nsource_blob: {id}\n---\n"));
    p.write(
        "zh/index.md",
        &format!("---\r\nsource_blob: \"{id}\"\r\n---\r\n\r\nbody\r\n"),
    );
    let tree = tree_state(&p.root);
    let home = p.home.snapshot();
    let r = p.pass();
    assert_eq!(r["pages"], pages(4, 12), "{r}");
    assert_eq!(r["counts"], counts(12, 0, 0, 0, 0, 0), "{r}");
    assert_eq!(r["problems"], json!([]), "{r}");
    assert_eq!(r["omitted"], json!(0), "{r}");
    assert_eq!(r["readmes"], json!({"files": 4, "problems": []}), "{r}");
    assert_eq!(r["writes"], json!(false), "{r}");
    assert_eq!(tree_state(&p.root), tree, "the check changed the project");
    assert_eq!(p.home.snapshot(), home, "the check wrote below HOME");
    // `--project` defaults to the current folder.
    let v = Project::envelope(p.command(&["docs-sync"]), 0);
    assert_eq!(v["result"], r, "{v}");

    // A repository of the longer object format gives IDs of 64 digits.
    let long = Project::new();
    common::git::git_ok(&long.root, &["init", "-q", "--object-format=sha256"]);
    assert_eq!(long.blob(b"x\n").len(), 64);
    long.fresh("index.md", "x\n");
    let r = long.pass();
    assert_eq!(r["counts"], counts(3, 0, 0, 0, 0, 0), "{r}");
}

/// SPEC-20261201-docs-harness-v4 AC-15
#[test]
fn crlf_source_hashes_like_lf() {
    let p = Project::new();
    let lf = p.blob(b"one\ntwo\n");
    let raw = p.blob(b"one\r\ntwo\r\n");
    assert_ne!(lf, raw, "the fixture tells the two apart");
    p.write("index.md", "one\r\ntwo\r\n");
    p.translate("index.md", &lf);
    let r = p.pass();
    assert_eq!(r["counts"], counts(3, 0, 0, 0, 0, 0), "{r}");
    // The ID of the bytes as they are on disk is not the recorded form.
    p.translate("index.md", &raw);
    let r = p.fail();
    assert_eq!(r["counts"], counts(0, 3, 0, 0, 0, 0), "{r}");
    assert_eq!(problem(&r, "ko/index.md")["current"], json!(lf), "{r}");
    // A CR that ends no line stays.
    p.write("index.md", "one\rtwo\n");
    p.translate("index.md", &p.blob(b"one\rtwo\n"));
    p.pass();
    // A git variable of the caller changes nothing.
    let root = p.root.to_str().unwrap();
    let mut cmd = p.command(&["docs-sync", "--project", root]);
    cmd.env("GIT_DIR", p.root.join("no-such-repository"));
    let v = Project::envelope(cmd, 0);
    assert_eq!(v["result"]["result"], json!("PASS"), "{v}");
}

/// SPEC-20261201-docs-harness-v4 AC-16
#[test]
fn unstamped_and_orphaned_pages_fail() {
    let p = Project::new();
    let id = p.blob(b"source\n");
    let field = |value: &str| format!("---\nsource_blob: \"{value}\"\n---\n");
    let cases: [String; 11] = [
        "no front matter\n".to_string(),
        "---\ntitle: t\n---\n".to_string(),
        field(""),
        field(&"a".repeat(39)),
        field(&"a".repeat(41)),
        field(&"a".repeat(63)),
        field(&"a".repeat(65)),
        field(&"g".repeat(40)),
        format!("---\ntitle: t\n---\nsource_blob: \"{id}\"\n"),
        format!("---\nsource_blob: \"{id}\"\n"),
        format!("---\nmeta:\n  source_blob: \"{id}\"\n---\n"),
    ];
    for (n, text) in cases.iter().enumerate() {
        let rel = format!("p{n:02}.md");
        p.fresh(&rel, "source\n");
        p.write(&format!("ko/{rel}"), text);
    }
    let r = p.fail();
    let n = cases.len();
    assert_eq!(r["pages"], pages(n, 3 * n), "{r}");
    assert_eq!(r["counts"], counts(2 * n, 0, 0, n, 0, 0), "{r}");
    for i in 0..n {
        let one = problem(&r, &format!("ko/p{i:02}.md"));
        assert_eq!(one["state"], json!("unstamped"), "case {i}: {r}");
        assert_eq!(one["current"], json!(id), "case {i}: {r}");
        assert!(one["recorded"].is_null(), "case {i}: {r}");
        assert!(one["reason"].is_string(), "case {i}: {r}");
        p.write(&format!("ko/p{i:02}.md"), &page(&id));
    }
    p.pass();

    // A translation with no English source, also in a folder the English side does not have.
    p.write("ko/gone.md", &page(&id));
    p.write("ja/old/page.mdx", "no front matter\n");
    p.write("zh/gone.md", &page(&id));
    p.write("zh/old/image.png", "not a page");
    let r = p.fail();
    assert_eq!(r["counts"], counts(3 * n, 0, 0, 0, 3, 0), "{r}");
    assert_eq!(r["pages"], pages(n, 3 * n), "{r}");
    assert_eq!(
        states(&r),
        pairs(&[
            ("ja/old/page.mdx", "orphaned"),
            ("ko/gone.md", "orphaned"),
            ("zh/gone.md", "orphaned"),
        ]),
        "{r}"
    );
    let one = problem(&r, "ko/gone.md");
    assert!(one["source"].is_null() && one["current"].is_null(), "{r}");

    // A page of a language folder is no source of another translation.
    p.write("ko/ko/p00.md", &page(&id));
    let r = p.fail();
    assert_eq!(r["counts"]["orphaned"], json!(4), "{r}");
    assert_eq!(
        problem(&r, "ko/ko/p00.md")["state"],
        json!("orphaned"),
        "{r}"
    );
}

/// SPEC-20261201-docs-harness-v4 AC-16
#[test]
fn linked_or_oversized_entry_is_not_passed() {
    // A source of exactly the size limit is read; one byte more is not, and its translations
    // cannot be judged.
    let p = Project::new();
    p.fresh("big.md", &"x".repeat(LIMIT));
    p.pass();
    p.write("big.md", &"x".repeat(LIMIT + 1));
    let r = p.fail();
    assert_eq!(r["pages"], pages(1, 3), "{r}");
    assert_eq!(r["counts"], counts(0, 0, 0, 0, 0, 4), "{r}");
    let one = problem(&r, "big.md");
    assert_eq!(one["state"], json!("skipped"), "{r}");
    assert!(one["reason"].is_string(), "{r}");
    assert_eq!(
        problem(&r, "ko/big.md")["source"],
        json!(Project::at("big.md")),
        "{r}"
    );

    // The same limit for a translation.
    let p = Project::new();
    p.fresh("a.md", "a\n");
    let full = page(&p.blob(b"a\n"));
    p.write("ko/a.md", &padded(full.clone(), LIMIT));
    p.pass();
    p.write("ko/a.md", &padded(full, LIMIT + 1));
    let r = p.fail();
    assert_eq!(r["counts"], counts(2, 0, 0, 0, 0, 1), "{r}");
    assert_eq!(states(&r), pairs(&[("ko/a.md", "skipped")]), "{r}");

    // A translation that is not text.
    fs::write(p.path("ko/a.md"), b"---\n\xff\n---\n").unwrap();
    let r = p.fail();
    assert_eq!(states(&r), pairs(&[("ko/a.md", "skipped")]), "{r}");

    // The deepest folder is entered, in a language folder too; one below it is not.
    let p = Project::new();
    let deepest: String = (0..MAX_DEPTH).map(|n| format!("d{n}/")).collect();
    p.fresh(&format!("{deepest}page.md"), "deep\n");
    let r = p.pass();
    assert_eq!(r["counts"], counts(3, 0, 0, 0, 0, 0), "{r}");
    p.write(&format!("{deepest}below/page.md"), "deeper\n");
    p.write(&format!("ko/{deepest}below/page.md"), "deeper\n");
    let r = p.fail();
    assert_eq!(r["counts"], counts(3, 0, 0, 0, 0, 2), "{r}");
    assert_eq!(
        states(&r),
        pairs(&[
            (&format!("{deepest}below"), "skipped"),
            (&format!("ko/{deepest}below"), "skipped"),
        ]),
        "{r}"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        // What lies behind the links would be stale if it were read.
        let other = "e".repeat(40);
        let linked = || {
            let p = Project::new();
            p.fresh("a.md", "a\n");
            let outside = p.home.path().join("outside");
            write_file(&outside, "a.md", page(&other).as_bytes());
            (p, outside)
        };
        let not_followed = |r: &Value| {
            assert_eq!(r["counts"]["stale"], json!(0), "{r}");
            assert!(!r.to_string().contains(&other), "{r}");
        };

        // A linked translation.
        let (p, outside) = linked();
        p.remove("ko/a.md");
        symlink(outside.join("a.md"), p.path("ko/a.md")).unwrap();
        let r = p.fail();
        assert_eq!(r["counts"], counts(2, 0, 0, 0, 0, 1), "{r}");
        assert_eq!(states(&r), pairs(&[("ko/a.md", "skipped")]), "{r}");
        not_followed(&r);

        // A linked source: neither it nor its translations are judged.
        let (p, outside) = linked();
        p.remove("a.md");
        symlink(outside.join("a.md"), p.path("a.md")).unwrap();
        let r = p.fail();
        assert_eq!(r["counts"], counts(0, 0, 0, 0, 0, 4), "{r}");
        not_followed(&r);

        // A linked language folder: its pages are neither read nor called missing.
        let (p, outside) = linked();
        fs::remove_dir_all(p.path("ko")).unwrap();
        symlink(&outside, p.path("ko")).unwrap();
        let r = p.fail();
        assert_eq!(r["counts"], counts(2, 0, 0, 0, 0, 1), "{r}");
        assert_eq!(states(&r), pairs(&[("ko", "skipped")]), "{r}");
        assert_eq!(r["pages"], pages(1, 2), "{r}");
        not_followed(&r);

        // A linked English folder: a translation below it is not called orphaned.
        let (p, outside) = linked();
        symlink(&outside, p.path("start")).unwrap();
        p.write("ko/start/a.md", &page(&other));
        let r = p.fail();
        assert_eq!(r["counts"], counts(3, 0, 0, 0, 0, 2), "{r}");
        assert_eq!(
            states(&r),
            pairs(&[("ko/start/a.md", "skipped"), ("start", "skipped")]),
            "{r}"
        );

        // A link that is no page is an entry that was not read all the same.
        let (p, outside) = linked();
        symlink(outside.join("a.md"), p.path("logo.png")).unwrap();
        let r = p.fail();
        assert_eq!(r["counts"], counts(3, 0, 0, 0, 0, 1), "{r}");

        // A FIFO is never opened, so the run ends.
        let (p, _) = linked();
        p.remove("zh/a.md");
        let made = Command::new("mkfifo")
            .arg(p.path("zh/a.md"))
            .status()
            .unwrap();
        assert!(made.success(), "mkfifo");
        let r = p.fail();
        assert_eq!(r["counts"], counts(2, 0, 0, 0, 0, 1), "{r}");

        // A page and a folder without read permission. A user who may read them anyway (root)
        // cannot build this case.
        let (p, _) = linked();
        p.write("shut/b.md", "b\n");
        let (file, dir) = (p.path("ko/a.md"), p.path("shut"));
        let mode = |at: &PathBuf, bits: u32| {
            fs::set_permissions(at, fs::Permissions::from_mode(bits)).unwrap();
        };
        mode(&file, 0o000);
        mode(&dir, 0o000);
        if fs::read(&file).is_err() {
            let r = p.fail();
            mode(&dir, 0o755);
            assert_eq!(
                states(&r),
                pairs(&[("ko/a.md", "skipped"), ("shut", "skipped")]),
                "{r}"
            );
        }
        mode(&file, 0o644);
        mode(&dir, 0o755);
    }
}

/// SPEC-20261201-docs-harness-v4 AC-17
#[test]
fn absent_or_linked_site_root_is_refused() {
    let p = Project::new();
    let refused = |p: &Project| {
        let before = p.home.snapshot();
        let message = p.refused("invalid_input");
        assert!(message.starts_with("docs sync refused: "), "{message}");
        assert_eq!(p.home.snapshot(), before, "a refusal writes nothing");
        message
    };
    // The content folder, then each folder above it, is absent.
    for rel in [SITE, "docs-site/src/content", "docs-site/src", "docs-site"] {
        fs::remove_dir(p.root.join(rel)).unwrap();
        let message = refused(&p);
        assert!(message.contains("absent"), "{rel}: {message}");
    }
    write_file(&p.root, SITE, b"a file where the folder belongs");
    refused(&p);

    let nowhere = p.root.join("nowhere");
    let args = ["docs-sync", "--project", nowhere.to_str().unwrap()];
    let v = Project::envelope(p.command(&args), 1);
    assert_eq!(v["error"]["kind"], json!("not_found"), "{v}");

    #[cfg(unix)]
    for rel in ["docs-site", "docs-site/src", "docs-site/src/content", SITE] {
        let p = Project::new();
        p.fresh("index.md", "x\n");
        p.pass();
        let moved = p.home.path().join("moved");
        fs::rename(p.root.join(rel), &moved).unwrap();
        std::os::unix::fs::symlink(&moved, p.root.join(rel)).unwrap();
        let message = refused(&p);
        assert!(message.contains("link"), "{rel}: {message}");
    }
}

/// SPEC-20261201-docs-harness-v4 AC-17
#[test]
fn too_many_entries_are_refused() {
    let p = Project::new();
    // A language folder and the files beside it: exactly the most entries.
    fs::create_dir(p.path("ko")).unwrap();
    for n in 0..MAX_ENTRIES - 1 {
        fs::write(p.path(&format!("f{n}")), "").unwrap();
    }
    p.pass();
    // One more, inside the language folder.
    p.write("ko/one-more", "");
    let message = p.refused("invalid_input");
    assert!(
        message.contains(&format!("more than {MAX_ENTRIES}")),
        "{message}"
    );
}

/// SPEC-20261201-docs-harness-v4 AC-23
#[test]
fn readme_frame_and_links_are_checked() {
    let p = Project::new();
    let write = |name: &str, text: &str| write_file(&p.root, name, text.as_bytes());
    let restore = |name: &str| write(name, &readme(name));
    let good = readme("README.ko.md");
    p.pass();

    // Lines that look like headings inside fenced code blocks, or that are no heading, and the
    // other ways to write a link change nothing.
    let other_forms = "<a href=\"README.zh.md\">zh</a> [en](./README.md) \
        [ja](README.ja.md#install)\n\n   # Title\n\n#no-space\n\n    # indented code\n\n\
        ####### seven\n\n## Install ##\n\n~~~\n## in tildes\n~~~\n\n````md\n```\n# still inside\n\
        ```\n````\n\n  ```\n  # in an indented fence\n  ```\n\n### Check\n\n```\n# never closed\n";
    write("README.ko.md", other_forms);
    let r = p.pass();
    assert_eq!(r["readmes"], json!({"files": 4, "problems": []}), "{r}");

    // Another level, one heading more and one heading less.
    for text in [
        good.replace("## Install", "### Install"),
        format!("{good}\n## More\n"),
        good.replace("### Check", "Check"),
    ] {
        write("README.ko.md", &text);
        let r = p.fail();
        assert_eq!(
            readme_states(&r),
            pairs(&[("README.ko.md", "frame")]),
            "{text}: {r}"
        );
        assert_eq!(r["problems"], json!([]), "{r}");
    }

    // A language link that is gone, points elsewhere, or is only shown as text.
    let link = "[README.zh.md](README.zh.md)";
    assert!(good.contains(link));
    for instead in [
        String::new(),
        "[zh](docs/README.zh.md)".to_string(),
        "README.zh.md".to_string(),
        format!("`{link}`"),
        format!("<!--\n{link}\n-->"),
        format!("\n\n```\n{link}\n```\n\n"),
    ] {
        write("README.ko.md", &good.replace(link, &instead));
        let r = p.fail();
        assert_eq!(
            readme_states(&r),
            pairs(&[("README.ko.md", "link")]),
            "{instead}: {r}"
        );
        let detail = r["readmes"]["problems"][0]["detail"].as_str().unwrap();
        assert!(detail.contains("README.zh.md"), "{detail}");
        assert!(!detail.contains("README.ja.md"), "{detail}");
    }
    restore("README.ko.md");

    // A README that is not there.
    fs::remove_file(p.root.join("README.zh.md")).unwrap();
    let r = p.fail();
    assert_eq!(r["readmes"]["files"], json!(3), "{r}");
    assert_eq!(
        readme_states(&r),
        pairs(&[("README.zh.md", "missing")]),
        "{r}"
    );
    restore("README.zh.md");

    // Without README.md there is no frame to compare with.
    fs::remove_file(p.root.join("README.md")).unwrap();
    write("README.ko.md", &format!("{good}\n## More\n"));
    let r = p.fail();
    assert_eq!(readme_states(&r), pairs(&[("README.md", "missing")]), "{r}");
    restore("README.md");
    restore("README.ko.md");

    // The size limit.
    write("README.ja.md", &padded(readme("README.ja.md"), LIMIT));
    p.pass();
    write("README.ja.md", &padded(readme("README.ja.md"), LIMIT + 1));
    let r = p.fail();
    assert_eq!(
        readme_states(&r),
        pairs(&[("README.ja.md", "missing")]),
        "{r}"
    );
    restore("README.ja.md");
    p.pass();

    #[cfg(unix)]
    {
        let outside = p.home.path().join("outside.md");
        fs::write(&outside, readme("README.ja.md")).unwrap();
        fs::remove_file(p.root.join("README.ja.md")).unwrap();
        std::os::unix::fs::symlink(&outside, p.root.join("README.ja.md")).unwrap();
        let r = p.fail();
        assert_eq!(r["readmes"]["files"], json!(3), "{r}");
        assert_eq!(
            readme_states(&r),
            pairs(&[("README.ja.md", "missing")]),
            "{r}"
        );
        let detail = r["readmes"]["problems"][0]["detail"].as_str().unwrap();
        assert!(detail.contains("link"), "{detail}");
    }
}

/// SPEC-20261201-docs-harness-v4 AC-18
#[test]
fn stamp_writes_only_that_page() {
    let p = Project::new();
    p.fresh("index.md", "# Home\n");
    p.fresh("start/install.mdx", "# Install\n");
    // The source changed and has CRLF line ends: the stamp is the ID of its LF form.
    p.write("start/install.mdx", "# Install\r\n\r\nNew.\r\n");
    let old = p.blob(b"# Install\n");
    let new = p.blob(b"# Install\n\nNew.\n");
    let rel = "ja/start/install.mdx";
    let source = Project::at("start/install.mdx");

    // Only the top-level source_blob line of the front matter is rewritten.
    let around = |line: &str| {
        format!(
            "---\ntitle: t\nmeta:\n  source_blob: \"{old}\"\n{line}sidebar:\n  order: 2\n---\n\n\
             source_blob: \"{old}\"\n---\nbody"
        )
    };
    let result = p.stamps(
        rel,
        &around(&format!("source_blob: '{old}'  \n")),
        &around(&format!("source_blob: \"{new}\"\n")),
    );
    assert_eq!(
        result,
        json!({"path": Project::at(rel), "source": source, "blob": new,
            "changed": true, "writes": true}),
    );

    // A page that records the current ID, however it is written, is not written again: not even a
    // folder time below HOME changes.
    for value in [
        format!("\"{new}\""),
        format!("'{new}'"),
        new.clone(),
        new.to_uppercase(),
    ] {
        p.write(rel, &around(&format!("source_blob: {value}\n")));
        let before = p.home.snapshot();
        let result = p.stamp(rel);
        assert_eq!(
            result,
            json!({"path": Project::at(rel), "source": source, "blob": new,
                "changed": false, "writes": false}),
            "{value}"
        );
        assert_eq!(p.home.snapshot(), before, "{value}: the page was written");
    }
    let r = p.fail();
    assert_eq!(r["counts"], counts(4, 2, 0, 0, 0, 0), "{r}");

    // A page without the line gets it just before the closing `---`, with the line end of its
    // front matter; every other byte stays.
    for (before, after) in [
        (
            "---\ntitle: t\n---\n\nbody\r\n".to_string(),
            format!("---\ntitle: t\nsource_blob: \"{new}\"\n---\n\nbody\r\n"),
        ),
        (
            "---\r\ntitle: t\r\n---\r\n\r\nbody\r\n".to_string(),
            format!("---\r\ntitle: t\r\nsource_blob: \"{new}\"\r\n---\r\n\r\nbody\r\n"),
        ),
        (
            "---\r\n---".to_string(),
            format!("---\r\nsource_blob: \"{new}\"\r\n---"),
        ),
        (
            format!("---\r\nsource_blob: {old}\r\ntitle: t\r\n--- \r\nbody"),
            format!("---\r\nsource_blob: \"{new}\"\r\ntitle: t\r\n--- \r\nbody"),
        ),
        (
            "---\nsource_blob:\n---\n".to_string(),
            format!("---\nsource_blob: \"{new}\"\n---\n"),
        ),
    ] {
        let result = p.stamps("ko/start/install.mdx", &before, &after);
        assert_eq!(result["changed"], json!(true), "{before:?}: {result}");
    }
    p.stamps("zh/start/install.mdx", &page(&old), &page(&new));
    // Every stamped page reads fresh.
    let r = p.pass();
    assert_eq!(r["counts"], counts(6, 0, 0, 0, 0, 0), "{r}");

    // `--project` defaults to the current folder, and the answer names the page without a
    // leading `./`.
    let index = Project::at("ko/index.md");
    for arg in [index.clone(), format!("./{index}")] {
        p.write("ko/index.md", "---\n---\n");
        let v = Project::envelope(p.command(&["docs-stamp", &arg]), 0);
        assert_eq!(v["result"]["path"], json!(index), "{v}");
        assert_eq!(v["result"]["changed"], json!(true), "{v}");
    }
    p.pass();

    // The page keeps its permissions.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for bits in [0o640, 0o444] {
            let at = p.path("ko/index.md");
            let _ = fs::remove_file(&at);
            p.write("ko/index.md", "---\n---\n");
            fs::set_permissions(&at, fs::Permissions::from_mode(bits)).unwrap();
            p.stamp("ko/index.md");
            let mode = fs::metadata(&at).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, bits, "{mode:o}");
        }
    }
}

/// SPEC-20261201-docs-harness-v4 AC-19
#[test]
fn stamp_refuses_bad_targets() {
    let old = "e".repeat(40);
    let stale = page(&old);
    // A project whose page `ko/start/a.md` can be stamped.
    let fixture = || {
        let p = Project::new();
        p.fresh("start/a.md", "a\n");
        p.write("ko/start/a.md", &stale);
        p
    };
    let p = fixture();
    let good = Project::at("ko/start/a.md");
    let refused = |page: &str, why: &str| {
        let message = p.stamp_refused(page);
        assert!(message.contains(why), "{page}: {message}");
    };

    // Not a path below the project.
    refused(p.path("ko/start/a.md").to_str().unwrap(), "relative");
    refused(&Project::at("ko/../ko/start/a.md"), "`..`");
    refused(&format!("../proj/{good}"), "`..`");

    // Not a translation page, although there is a stampable file at the path.
    for rel in ["fr/start/a.md", "guides/ko/start/a.md", "ko/start/a.txt"] {
        p.write(rel, &stale);
    }
    for rel in ["copy.md", "ko/start/a.md", "docs-site/src/content/ko/a.md"] {
        write_file(&p.root, rel, stale.as_bytes());
    }
    for path in [
        Project::at("start/a.md"),
        Project::at("fr/start/a.md"),
        Project::at("guides/ko/start/a.md"),
        Project::at("ko/start/a.txt"),
        Project::at("ko"),
        SITE.to_string(),
        "copy.md".to_string(),
        "ko/start/a.md".to_string(),
        "docs-site/src/content/ko/a.md".to_string(),
    ] {
        refused(&path, "not a translation page");
    }

    // No such page, also when only the case of a name differs.
    for rel in ["zh/start/none.md", "ko/start/A.md", "ko/Start/a.md"] {
        refused(&Project::at(rel), "there is no page");
    }
    // A folder named like a page.
    p.write("dir.md", "d\n");
    fs::create_dir(p.path("ko/dir.md")).unwrap();
    refused(&Project::at("ko/dir.md"), "regular file");

    // What the page holds.
    let two = format!("---\nsource_blob: \"{old}\"\nsource_blob: \"{old}\"\n---\n");
    for (text, why) in [
        ("body\n", "no front matter"),
        ("", "no front matter"),
        ("\u{feff}---\n---\n", "no front matter"),
        (" ---\n---\n", "no front matter"),
        ("---", "not closed"),
        ("---\ntitle: t\n", "not closed"),
        ("---\nsource_blob: x\n", "not closed"),
        (two.as_str(), "more than one"),
    ] {
        p.write("ko/start/a.md", text);
        refused(&good, why);
    }
    fs::write(p.path("ko/start/a.md"), b"---\n---\n\xff\n").unwrap();
    refused(&good, "UTF-8");

    // The size limit: of the page, of the page once stamped, and of the source.
    p.write("ko/start/a.md", &padded(stale.clone(), LIMIT + 1));
    refused(&good, "too large");
    p.write("ko/start/a.md", &padded("---\n---\n".to_string(), LIMIT));
    refused(&good, "too large");
    p.write("ko/start/a.md", &stale);
    p.write("start/a.md", &"x".repeat(LIMIT + 1));
    refused(&good, "too large");
    p.write("start/a.md", "a\n");

    // No English source: none at that path, only one spelled differently, only one with another
    // ending, and a page of a language folder, which is never a source.
    p.write("b.md", "b\n");
    p.write("c.md", "c\n");
    for rel in ["ko/only.md", "ko/B.md", "ko/c.mdx", "ko/ko/start/a.md"] {
        p.write(rel, &stale);
        refused(&Project::at(rel), "no English source");
    }
    // A folder where the source belongs.
    fs::create_dir(p.path("folder.md")).unwrap();
    p.write("ko/folder.md", &stale);
    refused(&Project::at("ko/folder.md"), "regular file");

    // A project folder that is not there.
    let nowhere = p.root.join("nowhere");
    let before = p.home.snapshot();
    let args = ["docs-stamp", &good, "--project", nowhere.to_str().unwrap()];
    let v = Project::envelope(p.command(&args), 1);
    assert_eq!(v["error"]["kind"], json!("not_found"), "{v}");
    assert_eq!(p.home.snapshot(), before);

    // After all of that, the page and a page of exactly the size limit are stamped.
    let id = p.blob(b"a\n");
    p.stamps(
        "ko/start/a.md",
        &padded(stale.clone(), LIMIT),
        &padded(page(&id), LIMIT),
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        // A link at each step to the page and to its source, with everything behind it in order.
        for rel in [
            "docs-site".to_string(),
            "docs-site/src".to_string(),
            "docs-site/src/content".to_string(),
            SITE.to_string(),
            Project::at("ko"),
            Project::at("ko/start"),
            Project::at("ko/start/a.md"),
            Project::at("start"),
            Project::at("start/a.md"),
        ] {
            let p = fixture();
            let moved = p.home.path().join("moved");
            fs::rename(p.root.join(&rel), &moved).unwrap();
            symlink(&moved, p.root.join(&rel)).unwrap();
            let message = p.stamp_refused(&good);
            assert!(message.contains("link"), "{rel}: {message}");
        }

        // A FIFO is never opened, so the run ends.
        for rel in ["ko/start/a.md", "start/a.md"] {
            let p = fixture();
            p.remove(rel);
            let before = tree_state(&p.root);
            let made = Command::new("mkfifo").arg(p.path(rel)).status().unwrap();
            assert!(made.success(), "mkfifo");
            let v = Project::envelope(p.stamp_command(&good), 1);
            p.remove(rel);
            let message = v["error"]["message"].as_str().unwrap();
            assert!(message.contains("regular file"), "{rel}: {message}");
            assert_eq!(tree_state(&p.root), before, "{rel}");
        }

        // A folder that takes no new file: nothing is written. A user who may write there
        // anyway (root) cannot build this case.
        let p = fixture();
        let folder = p.path("ko/start");
        let mode = |bits: u32| {
            fs::set_permissions(&folder, fs::Permissions::from_mode(bits)).unwrap();
        };
        mode(0o555);
        if fs::write(folder.join("probe"), "").is_err() {
            let before = p.home.snapshot();
            let out = p.stamp_command(&good).output().unwrap();
            mode(0o755);
            assert_eq!(out.status.code(), Some(1), "{out:?}");
            let v: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(v["error"]["kind"], json!("io"), "{v}");
            let message = v["error"]["message"].as_str().unwrap();
            assert!(message.starts_with("docs stamp: write failed"), "{message}");
            assert_eq!(p.home.snapshot(), before);
        }
        mode(0o755);
    }

    // A page that cannot be replaced: the temporary file is made and then removed again.
    #[cfg(target_os = "macos")]
    {
        let p = fixture();
        let flag = |flag: &str| {
            let done = Command::new("chflags")
                .arg(flag)
                .arg(p.path("ko/start/a.md"))
                .status()
                .unwrap();
            assert!(done.success(), "chflags {flag}");
        };
        let before = tree_state(&p.root);
        flag("uchg");
        let out = p.stamp_command(&good).output();
        flag("nouchg");
        let out = out.unwrap();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let message = v["error"]["message"].as_str().unwrap();
        assert!(message.starts_with("docs stamp: write failed"), "{message}");
        assert_eq!(tree_state(&p.root), before, "a file was left or changed");
    }
}
