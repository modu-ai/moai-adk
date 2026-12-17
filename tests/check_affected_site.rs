//! SPEC-20261212-site-build-in-card-check (AC-1 to AC-3): `check affected` builds the docs site
//! when the range changes a path under `docs-site/` or an installer script the site serves, and a
//! site that cannot be built, or a host with no Node of the required major, fails the check
//! instead of reading as a PASS. The runs use temporary git repositories, a temporary HOME,
//! temporary slot folders and fake `cargo`, `rustc`, `rustfmt`, `node` and `npm` scripts.
#![cfg(unix)]
mod common;

use common::git::{git, git_ok};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = common::MOAI_BIN;

/// Roomy machine numbers (debug-only seam), so the test machine never decides the outcome.
const ROOMY: &str = "free_gb=1000,swap_pct=0";
const LIMITS: &str = r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#;

const PACKAGE: (&str, &str) = (
    "docs-site/package.json",
    r#"{"name":"docs","engines":{"node":"^24"}}"#,
);
const PAGE: (&str, &str) = ("docs-site/src/page.md", "a\n");
const PAGE_CHANGED: (&str, &str) = ("docs-site/src/page.md", "b\n");
const INSTALL: (&str, &str) = ("install/install.sh", "#!/bin/sh\n# a\n");
const INSTALL_CHANGED: (&str, &str) = ("install/install.sh", "#!/bin/sh\n# b\n");
const LIB: (&str, &str) = ("src/lib.rs", "// a\n");
const LIB_CHANGED: (&str, &str) = ("src/lib.rs", "// b\n");

/// Fake cargo and rustc: every call succeeds.
const FAKE_OK: &str = "#!/bin/sh\nexit 0\n";

/// Fake node: answers the version in `FAKE_NODE`.
const FAKE_NODE: &str = "#!/bin/sh\necho \"$FAKE_NODE\"\n";

/// Fake npm: logs the call and the folder it ran in, and exits `FAKE_NPM_CI` for `ci` and
/// `FAKE_NPM_BUILD` for `run build`.
const FAKE_NPM: &str = r#"#!/bin/sh
echo "$* @ $(basename "$PWD")" >> "$PROBE_NPM"
case "$1" in
  ci) exit "${FAKE_NPM_CI:-0}" ;;
  run) exit "${FAKE_NPM_BUILD:-0}" ;;
esac
exit 9
"#;

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A repository with one commit on top of the base.
struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    base: String,
    head: String,
}

impl Fixture {
    fn new(base_files: &[(&str, &str)], changed: &[(&str, &str)]) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let p = root.as_path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        for (rel, text) in base_files {
            put(p, rel, text);
        }
        put(p, "Cargo.toml", "[package]\nname = \"demo\"\n");
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        for (rel, text) in changed {
            put(p, rel, text);
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
        Fixture {
            _dir: dir,
            root,
            base,
            head,
        }
    }

    /// The tree has the site and the library; the range changes `changed`.
    fn changing(changed: &[(&str, &str)]) -> Fixture {
        Fixture::new(&[PACKAGE, PAGE, INSTALL, LIB], changed)
    }

    fn range(&self) -> String {
        format!("{}..{}", self.base, self.head)
    }
}

/// `dirs`, with each folder that holds a `node` replaced by a folder under `mirrors` that links to
/// every entry of it but `node`, so a child finds no `node` of the host there.
fn without_node(dirs: impl Iterator<Item = PathBuf>, mirrors: &Path) -> Vec<PathBuf> {
    dirs.enumerate()
        .map(|(i, dir)| {
            if !dir.join("node").exists() {
                return dir;
            }
            let mirror = mirrors.join(i.to_string());
            fs::create_dir(&mirror).unwrap();
            for entry in fs::read_dir(&dir).unwrap() {
                let name = entry.unwrap().file_name();
                if name != "node" {
                    std::os::unix::fs::symlink(dir.join(&name), mirror.join(&name)).unwrap();
                }
            }
            mirror
        })
        .collect()
}

/// One run's surroundings: the fake tools first on PATH, and `node` only when the case gives one.
struct Run {
    tools: tempfile::TempDir,
    slots: tempfile::TempDir,
    out: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Run {
    fn new(with_node: bool) -> Run {
        let tools = tempfile::tempdir().unwrap();
        for (name, script) in [("cargo", FAKE_OK), ("rustc", FAKE_OK), ("rustfmt", FAKE_OK)] {
            common::write_executable(&tools.path().join(name), script);
        }
        common::write_executable(&tools.path().join("npm"), FAKE_NPM);
        if with_node {
            common::write_executable(&tools.path().join("node"), FAKE_NODE);
        }
        let slots = tempfile::tempdir().unwrap();
        fs::write(slots.path().join("limits.json"), LIMITS).unwrap();
        Run {
            tools,
            slots,
            out: tempfile::tempdir().unwrap(),
            home: tempfile::tempdir().unwrap(),
        }
    }

    fn npm_log(&self) -> PathBuf {
        self.tools.path().join("npm-calls.log")
    }

    fn npm_calls(&self) -> Vec<String> {
        fs::read_to_string(self.npm_log())
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    /// `moai check affected <range>` with the given fake-tool answers; the program's output.
    fn run(&self, fx: &Fixture, env: &[(&str, &str)], list: bool) -> Output {
        let git_dir = common::git::git_executable()
            .parent()
            .expect("the resolved git executable has a parent directory")
            .to_path_buf();
        // Only the fake-tools folder may give a `node`: the host folders behind it lose theirs.
        let host = common::git::path_env_with(&[&git_dir]);
        let mirrors = tempfile::tempdir().unwrap();
        let tools = std::iter::once(self.tools.path().to_path_buf());
        let path = std::env::join_paths(
            tools.chain(without_node(std::env::split_paths(&host), mirrors.path())),
        )
        .unwrap();
        let mut cmd = Command::new(BIN);
        cmd.args(["check", "affected", &fx.range(), "--dir"])
            .arg(&fx.root)
            .arg("--slot-dir")
            .arg(self.slots.path())
            .arg("--out")
            .arg(self.out.path())
            .env("HOME", self.home.path())
            .env("PATH", path)
            .env("MOAI_TEST_MACHINE", ROOMY)
            .env("PROBE_NPM", self.npm_log())
            .stdin(Stdio::null());
        for name in [
            "MOAI_HOME",
            "XDG_CACHE_HOME",
            "CARGO_TARGET_DIR",
            "MOAI_HEAVY_SLOT_FD",
            "RUST_TEST_THREADS",
            "NEXTEST_TEST_THREADS",
            "NVM_DIR",
            "FAKE_NODE",
            "FAKE_NPM_CI",
            "FAKE_NPM_BUILD",
        ] {
            cmd.env_remove(name);
        }
        for (k, v) in env {
            cmd.env(k, v);
        }
        if list {
            cmd.arg("--list");
        }
        cmd.output().unwrap()
    }
}

/// The `result` of an answer on stdout; a run whose result is FAIL is still an `ok` answer.
fn answer(out: &Output) -> Value {
    let text = String::from_utf8_lossy(&out.stdout);
    let at = text.find('{').unwrap_or(0);
    let v: Value = serde_json::from_str(&text[at..])
        .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], true, "{v}");
    v["result"].clone()
}

fn summary(v: &Value) -> &str {
    v["summary"]
        .as_str()
        .unwrap_or_else(|| panic!("no summary: {v}"))
}

/// The value of one `key=value` word of a summary line.
fn word<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(' ')
        .filter_map(|w| w.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

fn labels(v: &Value) -> Vec<&str> {
    v["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("no steps: {v}"))
        .iter()
        .map(|s| s["label"].as_str().unwrap())
        .collect()
}

/// The text of a step's log, whose file name ends `-<label>.log`.
fn step_log(v: &Value, label: &str) -> String {
    let step = v["steps"]
        .as_array()
        .and_then(|steps| steps.iter().find(|s| s["label"] == label))
        .unwrap_or_else(|| panic!("no {label} step: {v}"));
    let path = step["log"].as_str().unwrap();
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// SPEC-20261213-site-check-no-node-test AC-1 (REQ-1): a PATH folder that holds both `git` and
/// `node` is passed on with `git` and without `node`; a folder with no `node` stays as it is.
#[test]
fn a_path_folder_with_a_node_keeps_git_and_loses_node() {
    let dir = tempfile::tempdir().unwrap();
    let mirrors = tempfile::tempdir().unwrap();
    for rel in ["both/git", "both/node", "plain/git"] {
        put(dir.path(), rel, "");
    }
    let (both, plain) = (dir.path().join("both"), dir.path().join("plain"));
    let got = without_node([both.clone(), plain.clone()].into_iter(), mirrors.path());
    assert_eq!(fs::read_link(got[0].join("git")).unwrap(), both.join("git"));
    assert!(!got[0].join("node").exists(), "{got:?}");
    assert_eq!(got[1], plain);
}

/// AC-1 (REQ-1, REQ-2): each site path plans a heavy `site` step before `test`; a range that
/// changes none of them plans no such step and its summary names no `site` word.
#[test]
fn a_site_path_plans_the_site_step_and_other_paths_do_not() {
    let run = Run::new(true);
    for changed in [PAGE_CHANGED, INSTALL_CHANGED] {
        let fx = Fixture::changing(&[changed]);
        let plan = answer(&run.run(&fx, &[], true));
        let l = labels(&plan);
        let site = l.iter().position(|x| *x == "site");
        let test = l.iter().position(|x| *x == "test");
        assert!(
            site.is_some() && test.is_some() && site < test,
            "{}: {l:?}",
            changed.0
        );
        let step = plan["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["label"] == "site")
            .unwrap();
        assert_eq!(step["heavy"], true, "{}", changed.0);
    }
    let fx = Fixture::changing(&[LIB_CHANGED]);
    let l = labels(&answer(&run.run(&fx, &[], true))).join(",");
    assert!(!l.contains("site"), "{l}");
    assert!(run.npm_calls().is_empty(), "a plan listing runs nothing");
}

/// AC-1, AC-2 (REQ-3): Node of the required major and a passing build give `site=0` and a PASS,
/// with `npm ci` before `npm run build`, both in `docs-site/`.
#[test]
fn a_passing_site_build_reads_as_site_zero_and_a_pass() {
    let run = Run::new(true);
    let fx = Fixture::changing(&[PAGE_CHANGED]);
    let out = run.run(&fx, &[("FAKE_NODE", "v24.2.0")], false);
    let v = answer(&out);
    let line = summary(&v);
    assert_eq!(word(line, "site"), Some("0"), "{line}");
    assert_eq!(word(line, "result"), Some("PASS"), "{line}");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(run.npm_calls(), ["ci @ docs-site", "run build @ docs-site"]);
}

/// AC-2 (REQ-3, AC-5): a failing `npm ci` or `npm run build` fails the check with its own code in
/// `site=`, and a failing `npm ci` starts no build.
#[test]
fn a_failing_site_build_fails_the_check() {
    for (env, code, calls) in [
        (("FAKE_NPM_BUILD", "7"), "7", 2),
        (("FAKE_NPM_CI", "3"), "3", 1),
    ] {
        let run = Run::new(true);
        let fx = Fixture::changing(&[PAGE_CHANGED]);
        let out = run.run(&fx, &[("FAKE_NODE", "v24.0.0"), env], false);
        let v = answer(&out);
        let line = summary(&v);
        assert_eq!(word(line, "site"), Some(code), "{line}");
        assert_eq!(word(line, "result"), Some("FAIL"), "{line}");
        assert!(!out.status.success(), "{out:?}");
        assert_eq!(run.npm_calls().len(), calls, "{env:?}");
    }
}

/// AC-2 (REQ-4): no Node, and Node of another major, fail the check with the reason in the log;
/// neither reads as `not_run` or as a PASS, and no npm call is made.
#[test]
fn no_node_or_the_wrong_node_fails_with_its_reason() {
    let cases: [(bool, &str, &str); 3] = [
        (false, "", "site: Node is not found"),
        (
            true,
            "v22.12.0",
            "site: Node v22.12.0 found, docs-site needs Node 24",
        ),
        (
            true,
            "v25.1.0",
            "site: Node v25.1.0 found, docs-site needs Node 24",
        ),
    ];
    for (with_node, version, reason) in cases {
        let run = Run::new(with_node);
        let fx = Fixture::changing(&[INSTALL_CHANGED]);
        let out = run.run(&fx, &[("FAKE_NODE", version)], false);
        let v = answer(&out);
        let line = summary(&v);
        let code = word(line, "site").unwrap_or_else(|| panic!("no site word: {line}"));
        assert_ne!(code, "0", "{line}");
        assert_ne!(code, "not_run", "{line}");
        assert_eq!(word(line, "result"), Some("FAIL"), "{line}");
        assert!(!out.status.success(), "{out:?}");
        let log = step_log(&v, "site");
        assert!(log.contains(reason), "{reason} not in: {log}");
        assert!(run.npm_calls().is_empty(), "{reason}");
    }
}

/// SPEC-20261215-check-affected-site-node24 AC-4 (REQ-1, REQ-3): behind a PATH Node 22 the check
/// builds with the nvm Node 24 of its HOME and passes; with no such version it fails.
#[test]
fn an_nvm_node_behind_a_wrong_path_node_passes_the_check() {
    for with_nvm in [true, false] {
        let run = Run::new(true);
        if with_nvm {
            let bin = run.home.path().join(".nvm/versions/node/v24.22.1/bin");
            fs::create_dir_all(&bin).unwrap();
            common::write_executable(&bin.join("node"), "#!/bin/sh\necho v24.22.1\n");
            common::write_executable(&bin.join("npm"), FAKE_NPM);
        }
        let fx = Fixture::changing(&[PAGE_CHANGED]);
        let out = run.run(&fx, &[("FAKE_NODE", "v22.14.0")], false);
        let v = answer(&out);
        let line = summary(&v);
        if with_nvm {
            assert_eq!(word(line, "site"), Some("0"), "{line}");
            assert_eq!(word(line, "result"), Some("PASS"), "{line}");
            assert_eq!(run.npm_calls(), ["ci @ docs-site", "run build @ docs-site"]);
        } else {
            assert_eq!(word(line, "result"), Some("FAIL"), "{line}");
            assert!(run.npm_calls().is_empty(), "{line}");
        }
    }
}
