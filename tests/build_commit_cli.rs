//! SPEC-20261203-build-commit-metadata: the build names the commit it came from. The five
//! tests run this build's binary (the receipt and install-inspect cases inside a temp-HOME
//! update world): four are EXPECTED_RED on the base — `--version`'s second line, the install
//! receipt's `build_commit` at schema 2, install-inspect's answer, the workflow exports —
//! and one is the PASS-on-base guard for the first line (`-V` stays one line, REQ-4), never
//! expected red. Every case runs in a temporary HOME or reads this worktree only; the real
//! HOME, the real ledger and any installed state are never touched.

mod common;
use common::{git, CleanEnv};

use moai_cli::install::InstallerOwner;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};
use tempfile::TempDir;

const EXE: &str = common::MOAI_BIN;
/// The one host this fixture installs for, the same claude.json the update writes.
const HOST: &str = "claude";

/// Runs this build's binary with `args` inside `home` (a child process with a scrubbed
/// environment; the HOME is always the temporary one).
fn run(exe: &Path, home: &Path, args: &[&str]) -> Output {
    Command::new(exe)
        .args(args)
        .clean_env()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home)
        .env("LC_ALL", "C")
        .current_dir(home)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The JSON envelope of a run's stdout; panics with stderr when stdout is no envelope.
fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}

/// The envelope's `result` of an expected-ok run.
fn result(out: &Output) -> Value {
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// Runs the binary with a `--version`-style flag and returns its stdout text.
fn version_text(flag: &str) -> String {
    let out = Command::new(EXE)
        .arg(flag)
        .clean_env()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The entry names of `dir`, sorted; an absent directory yields none.
fn names_in(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            out.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    out.sort();
    out
}

/// The host receipts the apply wrote: the files under
/// `<state>/installations/<id>/hosts/moai/<HOST>.json` (the helper's shape of
/// tests/update_adopt_cli.rs).
fn host_receipts(home: &Path) -> Vec<Value> {
    let dir = moai_cli::home_root::path(home).join("installations");
    let mut out = Vec::new();
    for id in names_in(&dir) {
        if let Ok(bytes) = fs::read(dir.join(&id).join(format!("hosts/moai/{HOST}.json"))) {
            out.push(serde_json::from_slice(&bytes).unwrap());
        }
    }
    out
}

struct World {
    _tmp: TempDir,
    home: PathBuf,
    /// The installed `bin/moai` (a hard-linked `bin/moai-cli` sibling sits beside it).
    exe: PathBuf,
}

/// The temp-HOME world of the receipt cases: version folder `a` holding this build's binary
/// as `bin/moai` with a hard-linked `bin/moai-cli` sibling, a synthetic-minimal `skills/moai`
/// package and an agents folder with one valid FAKE agent (the frontmatter `agent_defs::parse`
/// accepts). Nothing outside the temporary HOME is read or written.
fn world() -> World {
    let tmp = TempDir::new().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    fs::create_dir_all(moai_cli::home_root::path(&home)).unwrap();
    let folder = moai_cli::home_root::path(&home).join("versions/a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    let moai = folder.join("bin/moai");
    common::copy_executable(Path::new(EXE), &moai);
    fs::hard_link(&moai, folder.join("bin/moai-cli")).unwrap();
    let pkg = folder.join("skills/moai");
    fs::create_dir_all(pkg.join("workflows")).unwrap();
    fs::write(
        pkg.join("SKILL.md"),
        "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody\n",
    )
    .unwrap();
    fs::write(pkg.join("workflows/update.md"), "# UPDATE\nv1\n").unwrap();
    let agents = folder.join("agents");
    fs::create_dir_all(&agents).unwrap();
    // The source file is `<role>.md` and its frontmatter name must be `moai-<role>`
    // (agent_defs source scan); `fake` is the FAKE role this world installs.
    fs::write(
        agents.join("fake.md"),
        "---\nname: moai-fake\ndescription: fake agent fixture for the build-commit world\nreadonly: true\nisolation: none\nshape: sequential\n---\n\nFake agent body.\n",
    )
    .unwrap();
    World {
        _tmp: tmp,
        home,
        exe: moai,
    }
}

/// Previews with `update` and applies with the plan digest, the world's install.
fn apply(w: &World) {
    let p = result(&run(&w.exe, &w.home, &["update"]));
    let digest = p["plan_digest"].as_str().unwrap().to_string();
    result(&run(&w.exe, &w.home, &["update", "--confirm", &digest]));
}

// SPEC-20261203-build-commit-metadata AC-1 (REQ-1, REQ-4), EXPECTED_RED on the base: `--version`
// keeps its first line exactly the version signature (clap renders the command name before it)
// and names the commit this test measures itself (`git rev-parse HEAD` in this worktree,
// through the shared scrubbed git runner) on the second line. The base's second line (the
// build note) carries no commit, so this fails at that assertion until build.rs records one.
#[test]
fn the_version_names_the_build_commit_and_keeps_the_first_line() {
    let text = version_text("--version");
    let mut lines = text.lines();
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("no output: {text:?}"));
    assert_eq!(
        first,
        format!("moai {} (rust)", moai_cli::BUILD_VERSION),
        "{text:?}"
    );
    let second = lines
        .next()
        .unwrap_or_else(|| panic!("--version printed one line: {text:?}"));
    let head = git::git(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &["rev-parse", "HEAD"],
    );
    assert!(
        head.len() == 40
            && head
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "git rev-parse HEAD gave {head:?}"
    );
    assert!(
        second.contains(&head),
        "the second line {second:?} does not name HEAD {head}"
    );
}

// SPEC-20261203-build-commit-metadata AC-2 (REQ-5), EXPECTED_RED on the base: the apply's host
// receipt is written as schema version 2 and carries the binary's build commit — the same cargo
// invocation bakes MOAI_BUILD_COMMIT into the test binary and the product binary. The base
// writes schema version 1 with no field, so this fails at the schema assertion first.
#[test]
fn the_install_receipt_records_the_build_commit() {
    let w = world();
    apply(&w);

    let receipts = host_receipts(&w.home);
    assert_eq!(receipts.len(), 1, "{receipts:?}");
    let receipt = &receipts[0];
    assert_eq!(receipt["schema_version"], json!(2), "{receipt}");
    let Some(expected) = option_env!("MOAI_BUILD_COMMIT") else {
        panic!("MOAI_BUILD_COMMIT is not baked into this test binary; build.rs must record it")
    };
    assert_eq!(receipt["build_commit"], json!(expected), "{receipt}");
}

// SPEC-20261203-build-commit-metadata AC-3 (REQ-7), EXPECTED_RED on the base: the
// install-inspect envelope's receipt entry for the installation carries the build commit; the
// base's receipt has no such key, so the string assertion fails there. The receipt is recorded
// through the library the way tests/update_moved_receipts.rs does, because the update apply
// writes host receipts only.
#[test]
fn install_inspect_names_the_build_commit() {
    let w = world();
    apply(&w);
    let plan = moai_cli::install::plan_receipt(&w.exe, &w.home, InstallerOwner::Unknown).unwrap();
    moai_cli::install::record_receipt(&w.home, &plan).unwrap();

    let v = result(&run(&w.exe, &w.home, &["install-inspect", "--json"]));
    let entry = v["installations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["install_id"] == json!(plan.install_id))
        .unwrap_or_else(|| panic!("no receipt entry for {}: {v}", plan.install_id));
    assert!(
        entry["receipt"]["build_commit"].is_string(),
        "no build_commit in the receipt entry: {entry}"
    );
    let Some(expected) = option_env!("MOAI_BUILD_COMMIT") else {
        panic!("MOAI_BUILD_COMMIT is not baked into this test binary; build.rs must record it")
    };
    assert_eq!(entry["receipt"]["build_commit"], json!(expected), "{entry}");
}

// SPEC-20261203-build-commit-metadata AC-6 (REQ-1), EXPECTED_RED on the base: both workflows
// export MOAI_BUILD_COMMIT bound to github.sha, beside the build number's place (D-6). The base
// names MOAI_BUILD_COMMIT nowhere, so the export assertion fails for each file.
#[test]
fn the_ci_workflows_export_the_build_commit() {
    for name in ["ci.yml", "release.yml"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".github/workflows")
            .join(name);
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            text.contains("MOAI_BUILD_COMMIT: ${{ github.sha }}"),
            "{} exports no MOAI_BUILD_COMMIT bound to github.sha",
            path.display()
        );
    }
}

// SPEC-20261203-build-commit-metadata REQ-1: cargo treats a watched path that does not exist
// as changed and recompiles the package on every build, so each `rerun-if-changed` of this
// build's script must exist; and the git files watched are this work tree's own — in a linked
// worktree `.git` is a file, and the HEAD files sit in the folder it names.
#[test]
fn the_build_script_watches_existing_paths_and_this_work_trees_head() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = concat!(env!("OUT_DIR"), "/../output");
    let text = fs::read_to_string(output).unwrap_or_else(|e| panic!("{output}: {e}"));
    let watched: Vec<PathBuf> = text
        .lines()
        .filter_map(|line| line.strip_prefix("cargo:rerun-if-changed="))
        .map(|path| manifest.join(path))
        .collect();
    assert!(
        watched.contains(&manifest.join("build.rs")),
        "{output} holds no rerun-if-changed line for build.rs: {text:?}"
    );
    for path in &watched {
        assert!(
            path.exists(),
            "the build script watches a path that does not exist: {}",
            path.display()
        );
    }

    let dot_git = manifest.join(".git");
    let expected = if dot_git.is_dir() {
        vec![dot_git.join("HEAD")]
    } else if dot_git.is_file() {
        let pointer = fs::read_to_string(&dot_git).unwrap();
        let gitdir = pointer
            .trim()
            .strip_prefix("gitdir:")
            .unwrap_or_else(|| panic!(".git names no gitdir: {pointer:?}"));
        let gitdir = manifest.join(gitdir.trim());
        let mut files = vec![gitdir.join("HEAD")];
        files.extend(Some(gitdir.join("logs/HEAD")).filter(|log| log.exists()));
        files
    } else {
        Vec::new()
    };
    for path in expected {
        assert!(
            watched.contains(&path),
            "the build script does not watch {}",
            path.display()
        );
    }
}

// Preservation guard for REQ-4 (PASS on the base, never expected red): `-V` keeps exactly one
// line, the first line's signature, unchanged.
#[test]
fn the_version_short_flag_prints_one_line() {
    let text = version_text("-V");
    let mut lines = text.lines();
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("no output: {text:?}"));
    assert_eq!(
        first,
        format!("moai {} (rust)", moai_cli::BUILD_VERSION),
        "{text:?}"
    );
    assert!(
        lines.next().is_none(),
        "-V printed more than one line: {text:?}"
    );
}
