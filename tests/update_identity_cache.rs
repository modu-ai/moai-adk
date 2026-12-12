//! SPEC-20261202-update-identity-hash-cache: the identity check of one `moai update` run
//! reads and hashes the running executable's whole bytes once, instead of once per
//! comparison — today it is up to three full reads of the same bytes in the installed-like
//! layout (the sibling and the executable in `install::identity_exe`, then the receipt digest
//! in `install::plan_receipt`).
//!
//! The digest values, the refusal codes, the messages and the exits do not change (REQ-5,
//! D-4): the removal is observable only as the NUMBER of full-file reads, and it is observed
//! through a debug-only seam that lives in the binary under test. The seam does not exist on
//! the base this file was written on, so the counting tests fail at their premise there and
//! may only pass together with the GREEN step that adds the seam and the per-run digest
//! reuse.
//!
//! The seam contract the GREEN step implements (both read only in debug builds; a release
//! build never consults them):
//!
//! - `MOAI_TEST_IDENTITY_READS=<absolute path>`: while the identity check of one run hashes
//!   the running executable's own bytes — the sibling-and-self comparison in `identity_exe`
//!   and the receipt digest in `plan_receipt` — every full read-and-hash appends one line to
//!   the file at that path after the read completes: `<digest> <path>`, with the digest in
//!   the product's own `sha256:<64 hex>` form and the path the file that was opened. A
//!   digest served again from the run's in-memory cache appends nothing: the file counts
//!   full-file reads of the identity path, not comparisons, and no other call site counts.
//! - `MOAI_TEST_FAULT=identity_before_reuse`: at the moment the identity path of one run is
//!   about to consult its cached digest again, before its sameness key is compared, the
//!   binary appends one byte `x` to its own executable file, standing in for a writer that
//!   changed the binary between the first hash and a later comparison of the same run (the
//!   same shape as the `go_state_edit_after_plan` seam).
//!
//! The layouts are self-contained temporary worlds: a temporary HOME whose state folder holds
//! one version folder with `bin/moai-cli` (a copy of this build's binary) and the sibling
//! `bin/moai` name beside it, plus a synthetic-minimal `skills/moai` package and `agents`
//! folder, in the shape `tests/update_run_receipt_cli.rs` installs and `moai update` stages
//! from. Every child runs with a clean environment and this temporary HOME; the payloads are
//! FAKE; the real HOME is never read.
//!
// Both seams above are in the binary under test since the GREEN step of this SPEC: the
// counting tests pass together with the per-run digest reuse they observe, and fail at their
// premise only on a base built before the seam landed.
#![cfg(unix)]

mod common;

use common::pty::{Terminal, END_OF_INPUT};
use common::CleanEnv;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::fs::FileTimes;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime};
use tempfile::TempDir;

const EXE: &str = common::MOAI_BIN;
const IDENTITY_READS_ENV: &str = "MOAI_TEST_IDENTITY_READS";
const MUTATION_FAULT: (&str, &str) = ("MOAI_TEST_FAULT", "identity_before_reuse");

/// How the two names of `bin` relate in a world.
enum Sibling {
    /// The installed layout: one file under both names (`moai` a hard link of `moai-cli`).
    Hardlink,
    /// Two files with equal bytes and different inodes.
    Copy,
}

struct World {
    _tmp: TempDir,
    home: PathBuf,
    /// `bin/moai`, the name every child is started through.
    moai: PathBuf,
    /// `bin/moai-cli`, the sibling name the identity check compares against.
    cli: PathBuf,
    /// The staged package's `SKILL.md` inside the version folder.
    staged_skill: PathBuf,
    /// The file the counting seam of this world's children writes to.
    count: PathBuf,
}

/// Moves the modification stamp of the executable at `path` ten seconds into the past. A hard
/// link shares the file, so doing it for both names is harmless.
fn age_executable(path: &Path) {
    let file = fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(10))
        .unwrap();
}

/// A self-contained temporary world: a temporary HOME whose state folder holds one version
/// folder `a` with both binary names, plus a synthetic-minimal `skills/moai` package (any
/// file tree with a `SKILL.md` at its root stages) and an `agents` folder with one valid FAKE
/// agent source, so the staged parts of `moai update` all plan.
fn world(sibling: Sibling) -> World {
    let tmp = TempDir::new().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let home = root.join("home");
    let folder = moai_cli::home_root::path(&home).join("versions").join("a");
    let bin = folder.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let suffix = std::env::consts::EXE_SUFFIX;
    let cli = bin.join(format!("moai-cli{suffix}"));
    let moai = bin.join(format!("moai{suffix}"));
    match sibling {
        Sibling::Hardlink => {
            common::copy_executable(Path::new(EXE), &cli);
            fs::hard_link(&cli, &moai).unwrap();
        }
        Sibling::Copy => {
            common::copy_executable(Path::new(EXE), &cli);
            common::copy_executable(Path::new(EXE), &moai);
        }
    }
    // The identity cache trusts a file stamp only when it lies a window behind the hash (a
    // coarse file system clock, Windows: 64 ms), so a fixture copied a moment ago would be
    // hashed afresh on every call. Age both names, well past any window, so the reuse these
    // tests count does not depend on how fast the runner starts the child.
    for exe in [&cli, &moai] {
        age_executable(exe);
    }
    let pkg = folder.join("skills").join("moai");
    fs::create_dir_all(pkg.join("workflows")).unwrap();
    fs::write(
        pkg.join("SKILL.md"),
        "# FAKE skill\n\nSynthetic fixture bytes for the identity hash reuse tests.\n",
    )
    .unwrap();
    fs::write(pkg.join("workflows").join("fixture.md"), "FAKE workflow\n").unwrap();
    let agents = folder.join("agents");
    fs::create_dir_all(&agents).unwrap();
    // The source file name is the role; the frontmatter names it `moai-<role>`.
    fs::write(
        agents.join("fixture.md"),
        "---\nname: moai-fixture\ndescription: FAKE agent fixture for the identity hash reuse \
         tests\nreadonly: true\nisolation: none\nshape: sequential\n---\n\nFAKE agent body \
         for the fixture.\n",
    )
    .unwrap();
    World {
        _tmp: tmp,
        home,
        moai,
        cli,
        staged_skill: pkg.join("SKILL.md"),
        count: root.join("identity-reads.log"),
    }
}

/// Runs this world's binary with the given arguments and environment additions: a clean
/// environment, this HOME, no terminal, nothing on stdin — a preview or a scripted apply.
fn run(world: &World, args: &[&str], extra: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(&world.moai);
    cmd.args(args)
        .clean_env()
        .env("HOME", &world.home)
        .env("USERPROFILE", &world.home)
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .current_dir(&world.home)
        .stdin(Stdio::null());
    for (name, value) in extra {
        cmd.env(name, value);
    }
    cmd.output().unwrap()
}

/// The command's exit code, its JSON envelope and both streams joined.
fn envelope(out: &Output, what: &str) -> (Option<i32>, Value, String) {
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{what}: no envelope on stdout ({e}): {text}"));
    (out.status.code(), v, text)
}

/// The `<digest> <path>` lines the counting seam of this run wrote. The premise is that the
/// binary under test honors the seam at all: on the base, where the GREEN step has not added
/// it yet, this panic IS the expected red of the counting tests.
fn reads(world: &World) -> Vec<(String, String)> {
    let text = fs::read_to_string(&world.count).unwrap_or_else(|e| {
        panic!(
            "the identity-read count file {} was not written ({e}): this build does not honor \
             {IDENTITY_READS_ENV}; the seam and the per-run digest reuse are the GREEN step's \
             work, so the counting tests fail here first",
            world.count.display()
        )
    });
    text.lines()
        .map(|line| {
            let (digest, path) = line.split_once(' ').unwrap_or_else(|| {
                panic!("a count line without the `<digest> <path>` shape: {line:?}")
            });
            (digest.to_string(), path.to_string())
        })
        .collect()
}

/// The sha256 of a file's bytes, in the product's own digest form.
fn sha256_of(path: &Path) -> String {
    format!("sha256:{:x}", Sha256::digest(fs::read(path).unwrap()))
}

fn assert_digest_form(digest: &str, what: &str) {
    let hex = digest.strip_prefix("sha256:").unwrap_or_else(|| {
        panic!("{what}: the digest is not in the product's `sha256:<hex>` form: {digest}")
    });
    assert_eq!(hex.len(), 64, "{what}: {digest}");
    assert!(
        hex.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "{what}: the digest hex is not 64 lowercase hex digits: {digest}"
    );
}

/// The committed host receipt files under the HOME's installations folder.
fn host_receipts(home: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.file_name().is_some_and(|n| n == "claude.json") {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(
        &moai_cli::home_root::path(home).join("installations"),
        &mut out,
    );
    out.sort();
    out
}

/// Replaces the file at `exe` with `old` plus one appended byte, keeping `mtime`: written to
/// a sibling name first and renamed over, so the hardlink sibling keeps the old inode and the
/// old bytes while the running child waits.
fn rewrite_keeping_mtime(exe: &Path, old: &[u8], mtime: SystemTime) {
    let mut bytes = old.to_vec();
    bytes.push(b'x');
    let staged = exe.with_extension("rewrite-fixture");
    fs::write(&staged, &bytes).unwrap();
    let f = fs::OpenOptions::new().write(true).open(&staged).unwrap();
    f.set_times(FileTimes::new().set_modified(mtime)).unwrap();
    drop(f);
    fs::rename(&staged, exe).unwrap();
}

/// SPEC-20261202-update-identity-hash-cache AC-1 (REQ-1): in the installed-like layout,
/// where today's identity check reads and hashes the same bytes up to three times, one
/// `moai update` run records exactly ONE full-file read, and the digest it records is the
/// real sha256 of the binary's bytes. On the base the binary ignores the counting seam, so
/// this fails at its premise (EXPECTED_RED); only the GREEN step's seam plus per-run reuse
/// can pass it.
#[test]
fn the_identity_digest_stays_the_same_when_the_bytes_are_reused() {
    let world = world(Sibling::Hardlink);
    let out = run(
        &world,
        &["update"],
        &[(IDENTITY_READS_ENV, world.count.to_str().unwrap())],
    );
    let (code, v, text) = envelope(&out, "update");
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["result"]["mode"], "preview", "{v}");

    let reads = reads(&world);
    assert_eq!(
        reads.len(),
        1,
        "one full-file read of the same bytes per run, saw {}: {reads:?}",
        reads.len()
    );
    assert_digest_form(&reads[0].0, "the recorded digest");
    let real = sha256_of(&world.moai);
    assert_eq!(
        reads[0].0, real,
        "the recorded digest is not the binary's real sha256: {reads:?}"
    );
    assert!(
        reads[0].1 == world.moai.to_str().unwrap() || reads[0].1 == world.cli.to_str().unwrap(),
        "the recorded path is not this layout's binary: {}",
        reads[0].1
    );
}

/// SPEC-20261202-update-identity-hash-cache AC-2 (REQ-2, REQ-3): with both seams armed, the
/// bytes change between the first identity hash and the first reuse (the mutation seam
/// appends one byte to the running executable). The run must fall back to the full fresh
/// hash — at least two recorded reads, the last digest the sha256 of the NEW bytes — and
/// answer exactly as a run whose binary never changed: the same exit, envelope truth, mode
/// and preview decision as the control run beside it (no new refusal). On the base neither
/// seam exists, so this fails at its premise (EXPECTED_RED).
///
/// Not run on Linux (C-873): the kernel refuses to open a running executable for writing
/// (`ETXTBSY`), so the seam's append never happens there. The fallback it proves is the same code
/// on every platform; macOS runs it.
#[test]
#[cfg_attr(
    target_os = "linux",
    ignore = "Linux refuses a write to a running executable (ETXTBSY), so the seam cannot rewrite it"
)]
fn a_changed_binary_falls_back_to_the_full_hash_and_refuses_alike() {
    // The control: the same layout and command without the mutation.
    let control = world(Sibling::Hardlink);
    let (control_code, control_v, control_text) =
        envelope(&run(&control, &["update"], &[]), "the control preview");
    assert_eq!(control_code, Some(0), "{control_text}");

    let world = world(Sibling::Hardlink);
    let before = fs::read(&world.moai).unwrap();
    let out = run(
        &world,
        &["update"],
        &[
            (IDENTITY_READS_ENV, world.count.to_str().unwrap()),
            MUTATION_FAULT,
        ],
    );
    let (code, v, text) = envelope(&out, "the mutated preview");
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["result"]["mode"], "preview", "{v}");
    // The change made no refusal: the answer class equals the control's.
    assert_eq!(
        code, control_code,
        "the mutated run answered with another exit than the control"
    );
    assert_eq!(v["ok"], control_v["ok"], "{v} against {control_v}");
    assert_eq!(
        v["result"]["mode"], control_v["result"]["mode"],
        "{v} against {control_v}"
    );
    assert_eq!(
        v["result"]["nothing_to_apply"], control_v["result"]["nothing_to_apply"],
        "the mutated run's preview decision differs from the control's"
    );

    // The mutation seam fired: the executable grew by exactly the one appended byte.
    let after = fs::read(&world.moai).unwrap();
    assert_eq!(
        after.len(),
        before.len() + 1,
        "the mutation seam did not rewrite the executable; MOAI_TEST_FAULT=\
         identity_before_reuse is not honored by this build (GREEN-step work), so the \
         fallback has nothing to fall back on"
    );
    assert_eq!(
        &after[..before.len()],
        &before[..],
        "the mutation changed the existing bytes"
    );

    let reads = reads(&world);
    assert!(
        reads.len() >= 2,
        "no fallback: {} full-file read(s) for a binary that changed mid-run: {reads:?}",
        reads.len()
    );
    let real = sha256_of(&world.moai);
    assert_digest_form(&reads.last().unwrap().0, "the fallback digest");
    assert_eq!(
        reads.last().unwrap().0,
        real,
        "the fallback digest is not the sha256 of the changed bytes: {reads:?}"
    );
}

/// SPEC-20261202-update-identity-hash-cache AC-3 (REQ-4): a sibling with equal bytes on
/// another inode cannot be proven the same bytes, so the run hashes the sibling itself: at
/// least two recorded reads, one of each name, every digest the real sha256 of the shared
/// bytes, and the run answers as before (REQ-5). EXPECTED_RED on the base: no seam exists
/// yet.
#[test]
fn a_different_sibling_is_hashed_itself() {
    let world = world(Sibling::Copy);
    let out = run(
        &world,
        &["update"],
        &[(IDENTITY_READS_ENV, world.count.to_str().unwrap())],
    );
    let (code, v, text) = envelope(&out, "update");
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["result"]["mode"], "preview", "{v}");

    let reads = reads(&world);
    assert!(
        reads.len() >= 2,
        "the sibling was not hashed itself: {reads:?}"
    );
    let real = sha256_of(&world.moai);
    let mut saw_exe = false;
    let mut saw_sibling = false;
    for (digest, path) in &reads {
        assert_digest_form(digest, "a recorded digest");
        assert_eq!(
            digest, &real,
            "a recorded digest is not the real sha256 of the shared bytes: {reads:?}"
        );
        if path == world.moai.to_str().unwrap() {
            saw_exe = true;
        }
        if path == world.cli.to_str().unwrap() {
            saw_sibling = true;
        }
    }
    assert!(
        saw_exe && saw_sibling,
        "one of the two names was never hashed itself: {reads:?}"
    );
}

/// SPEC-20261202-update-identity-hash-cache AC-2 (REQ-2, REQ-3) — the preservation guard for
/// the coarse-mtime danger the SPEC's risk names: while one run waits at its confirming
/// question, the executable is replaced by new bytes (one byte appended) whose mtime is set
/// back to the original file's exactly, so at any mtime resolution the times read equal and
/// only the size (and the inode) can tell the change. The confirmed apply must still take
/// the fresh hash, see the executable no longer matches its sibling, and refuse the plan:
/// nothing is written and the host receipt stays as it was. The refusal part holds on the
/// base today (every hash is fresh); the fresh-hash assertion below is seam-based
/// (`MOAI_TEST_IDENTITY_READS`) and fails at its premise on a base built before the seam
/// landed.
///
/// Not run on Linux (C-873): the rewrite renames a file over the running executable, and
/// there `current_exe()` then names the path with " (deleted)", so the update ends with
/// `binary metadata unavailable` before it reaches the comparison under test. macOS runs it.
#[test]
#[cfg_attr(
    target_os = "linux",
    ignore = "Linux names a renamed-over running executable '(deleted)', so the rewrite ends the update early"
)]
fn a_same_second_rewrite_still_refuses() {
    let world = world(Sibling::Hardlink);

    // One applied run: the committed host receipt under the sibling's identity and the
    // projection holding the staged bytes.
    let (_, preview, text) = envelope(&run(&world, &["update"], &[]), "the first preview");
    let digest = preview["result"]["plan_digest"]
        .as_str()
        .unwrap_or_else(|| panic!("the first preview named no plan_digest: {text}"))
        .to_string();
    let (_, applied, apply_text) = envelope(
        &run(&world, &["update", "--confirm", &digest], &[]),
        "the first apply",
    );
    assert_eq!(applied["result"]["mode"], "applied", "{text}{apply_text}");
    let projection = world.home.join(".claude/skills/moai/SKILL.md");
    let kept = fs::read(&projection).unwrap();
    assert_eq!(
        kept,
        fs::read(&world.staged_skill).unwrap(),
        "the premise: the apply wrote the staged bytes"
    );
    let receipts = host_receipts(&world.home);
    assert_eq!(
        receipts.len(),
        1,
        "the premise: one host receipt after the apply"
    );
    let receipt_before = fs::read(&receipts[0]).unwrap();

    // A change to apply: the staged package moves ahead of the projection, so the next run
    // plans a write and asks.
    fs::write(
        &world.staged_skill,
        "# FAKE skill v2\n\nChanged synthetic fixture bytes.\n",
    )
    .unwrap();

    // The window: the run waits at its question, the rewrite happens there, and the answer
    // drives the apply, whose fresh plan is the second identity computation of this run.
    let exe_before = fs::read(&world.moai).unwrap();
    let mtime = fs::symlink_metadata(&world.moai)
        .unwrap()
        .modified()
        .unwrap();
    let mutation = world.moai.clone();
    let window_bytes = exe_before.clone();
    let screen = Terminal::new(&world.moai)
        .args(["update"])
        .env("PATH", common::git::path_env())
        .env("HOME", &world.home)
        .env("LC_ALL", "C")
        .env("TERM", "xterm-256color")
        .env("NO_COLOR", "1")
        .env("COLUMNS", "80")
        .env("MOAI_LANG", "en")
        .env(IDENTITY_READS_ENV, world.count.to_str().unwrap())
        .cwd(&world.home)
        .before_answer(move || rewrite_keeping_mtime(&mutation, &window_bytes, mtime))
        .answer(format!("y\n{}", END_OF_INPUT as char))
        .run();
    assert_eq!(screen.code, Some(0), "{}", screen.text);

    // The mutation happened inside the window, with the mtime kept exactly.
    let exe_after = fs::read(&world.moai).unwrap();
    assert_eq!(
        exe_after.len(),
        exe_before.len() + 1,
        "the rewrite did not happen at the question; the window is the test's premise"
    );
    assert_eq!(
        &exe_after[..exe_before.len()],
        &exe_before[..],
        "the rewrite changed the existing bytes"
    );
    let mtime_after = fs::symlink_metadata(&world.moai)
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(
        mtime_after, mtime,
        "the rewrite did not keep the original mtime"
    );
    // The sibling kept the old inode and the old bytes: the identity check must see two files.
    assert_eq!(
        fs::read(&world.cli).unwrap(),
        exe_before,
        "the sibling changed with the executable; the premise of a differing sibling is gone"
    );

    // REQ-3's first clause: the run took the full fresh hash of the changed bytes — the
    // counting seam records a read of the executable whose digest is the sha256 of the NEW
    // bytes. A cache whose sameness key ignored the size would serve the pre-window digest
    // through this same-second rewrite and write no such line.
    let reads = reads(&world);
    assert!(
        reads.iter().any(|(digest, path)| {
            path == world.moai.to_str().unwrap() && digest == &sha256_of(&world.moai)
        }),
        "no full fresh hash of the rewritten executable was recorded: {reads:?}"
    );

    // The refusal: nothing was applied although the answer was yes.
    assert_eq!(
        fs::read(&projection).unwrap(),
        kept,
        "the confirmed apply wrote although the binary changed mid-run: the identity check \
         did not take the fresh hash and refuse"
    );
    assert_eq!(
        fs::read(&receipts[0]).unwrap(),
        receipt_before,
        "the apply rewrote the host receipt although the binary changed mid-run"
    );
}
